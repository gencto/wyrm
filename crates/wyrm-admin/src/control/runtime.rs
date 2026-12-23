//! The control plane on a router: bootstrap, the Zenoh config, process
//! specs, rebuilds (quiesce, reopen), attach and shutdown.

use super::*;

pub(super) type Running = Arc<AsyncMutex<HashMap<String, Box<dyn RunningLink>>>>;

wyrm_core::name_enum! {
    /// What changed when the router has to be rebuilt (ADR 0006): an input of its ACL, of a
    /// trust list or of its config.
    pub enum Rebuild as "rebuild reason" without codec {
        /// A link installed, admitted, taken back to quarantine or removed.
        Links => "links",
        /// Grants of a requester link.
        Grants => "grants",
        /// An agent link's key or its `allowed_prefixes`.
        AgentKey => "agent_key",
        /// The signing keys an upstream site publishes.
        UpstreamKeys => "upstream_keys",
        /// An upstream site: its certificate, its switches, its removal.
        Upstream => "upstream",
        /// A downstream broker admitted or taken back to quarantine.
        Downstream => "downstream",
        /// A certificate of this broker that is due.
        Certificate => "certificate",
        /// Nodes a restore added to the broker storage.
        Storage => "storage",
        /// The port of a listener the router started without is free.
        Listener => "listener",
    }
}

/// A request for a rebuild, made when its change was stored.
#[derive(Debug, Clone, Copy)]
pub struct RebuildAsk {
    pub why: Rebuild,
    pub at: std::time::Instant,
}

impl RebuildAsk {
    pub fn new(why: Rebuild) -> Self {
        Self {
            why,
            at: std::time::Instant::now(),
        }
    }
}

/// Admin state bound to one broker instance.
pub struct Attached {
    pub(super) admin: Option<LinkHandle<Admin>>,
    /// `downstream/<d>` and `upstream` reference nodes of peer brokers.
    pub(super) peers: Vec<LinkHandle<crate::peers::PeerRefs>>,
    pub(super) embedded: Running,
    pub(super) tasks: Vec<JoinHandle<()>>,
    pub(super) history: Arc<wyrm_history::Historian>,
    pub(super) ctl: Arc<Control>,
}

impl Attached {
    pub fn ctx(&self) -> Option<&LinkCtx> {
        self.admin.as_ref().map(|a| a.ctx())
    }

    /// Install the seed packages (`packages.seed_dir`, ADR 0051 §1) once:
    /// called when the router listens, so a process package's link reaches
    /// the link endpoint. A task of this router: a rebuild or a stop ends
    /// it, and the next router starts it again ([`seed`] says why that is
    /// safe). Nothing without a seed directory or once `seed.done` is there.
    pub fn start_seed(&mut self) {
        let (Some(dir), Some(admin)) = (self.ctl.cfg.seed_dir.clone(), self.admin.as_ref()) else {
            return;
        };
        let worker = Admin {
            ctx: admin.ctx().clone(),
            ctl: self.ctl.clone(),
            embedded: self.embedded.clone(),
            _broker: None,
        };
        self.tasks
            .push(tokio::spawn(async move { worker.apply_seed(&dir).await }));
    }

    /// Stop watchers, embedded links and the responder. Processes keep running.
    pub async fn stop(mut self) {
        for t in &self.tasks {
            t.abort();
        }
        // Buffered history rows go to disk before the session closes.
        self.history.detach().await;
        let links: Vec<_> = self.embedded.lock().await.drain().collect();
        for (_, l) in links {
            l.stop().await;
        }
        for p in self.peers.drain(..) {
            p.stop().await;
        }
        if let Some(a) = self.admin.take() {
            a.stop().await;
        }
    }
}

pub(super) async fn start_embedded(
    ctl: &Control,
    ctx: &LinkCtx,
    running: &Running,
    def: &LinkDef,
) -> Result<(), LinkError> {
    if running.lock().await.contains_key(&def.id) {
        return Ok(());
    }
    let lcfg = ctl.embedded_link_config(&def.id, ctl.link_grants(def))?;
    let link = ctl
        .host
        .start(
            ctx.client().clone(),
            lcfg,
            def.driver.clone(),
            decode_params(&def.params),
        )
        .await?;
    running.lock().await.insert(def.id.clone(), link);
    Ok(())
}

/// What refuses a `links` section of `wyrmd.json5`: asked by every start of the broker before
/// it touches the registry, and by `wyrmd check`. `remote`: there is a `tls/` listener for
/// process links.
pub fn check_config_links(
    host: &dyn EmbeddedHost,
    links: &[ConfigLink],
    remote: bool,
) -> Result<(), Error> {
    for l in links {
        encode_params(&l.params)?;
        if l.mode == Mode::Process && !remote {
            return Err(format!("{}: process mode needs a tls/ listener", l.id).into());
        }
        if l.driver == AGENT_DRIVER && l.mode == Mode::External {
            return Err(format!("{}: agent links cannot be external", l.id).into());
        }
        if !host.drivers().contains(&l.driver.as_str()) && l.mode != Mode::External {
            return Err(format!("{}: driver {} is not compiled in", l.id, l.driver).into());
        }
        crate::secrets::lint_params(&l.params, &format!("links.{}.params", l.id))?;
        if l.mode != Mode::External {
            host.validate(&l.driver, &l.params)
                .map_err(|e| format!("links.{}: {e}", l.id))?;
        }
    }
    Ok(())
}

/// How many embedded links start at a time: a WASM link compiles its component, seconds of
/// one core on a small board, and one core stays free for the router.
fn starts_at_a_time() -> usize {
    std::thread::available_parallelism()
        .map_or(1, |n| n.get().saturating_sub(1))
        .clamp(1, 8)
}

/// Start the embedded links `defs`, several at a time; returns when each has started or
/// failed (which is logged: a link that does not start holds no other).
async fn start_all_embedded(
    ctl: &Arc<Control>,
    ctx: &LinkCtx,
    running: &Running,
    defs: Vec<LinkDef>,
) {
    let turns = Arc::new(tokio::sync::Semaphore::new(starts_at_a_time()));
    let mut starts = tokio::task::JoinSet::new();
    for def in defs {
        let (ctl, ctx, running) = (ctl.clone(), ctx.clone(), running.clone());
        let turns = turns.clone();
        starts.spawn(async move {
            // the semaphore is never closed
            let _turn = turns.acquire_owned().await;
            if let Err(e) = start_embedded(&ctl, &ctx, &running, &def).await {
                warn!(link = %def.id, "embedded start failed: {e}");
            }
        });
    }
    while let Some(done) = starts.join_next().await {
        if let Err(e) = done {
            warn!("embedded start: {e}");
        }
    }
}

pub struct AdminStart {
    pub(super) ctl: Arc<Control>,
    pub(super) embedded: Running,
}

impl Control {
    /// Ask the daemon that owns this control plane to stop cleanly; its
    /// supervisor starts it again (`Restart=always`).
    pub fn request_stop(&self) {
        self.stop.notify_one();
    }

    /// Resolves when [`request_stop`](Self::request_stop) was called.
    pub async fn stop_requested(&self) {
        self.stop.notified().await;
    }

    /// Bring the registry in line with `wyrmd.json5` (config-origin links).
    pub fn bootstrap(&self, links: &[ConfigLink]) -> Result<(), Error> {
        check_config_links(&*self.host, links, self.cfg.link_endpoint.is_some())?;
        let reg = self.registry();
        for l in links {
            let params = encode_params(&l.params)?;
            match reg.links.get(&l.id) {
                None => {
                    // A new link never inherits secrets of an earlier one.
                    self.secrets.drop_link(&l.id)?;
                    let (token_hash, _) = self.new_token_for(&l.id, l.mode)?;
                    self.apply(Op::Install(LinkDef {
                        id: l.id.clone(),
                        driver: l.driver.clone(),
                        mode: l.mode,
                        params,
                        token_hash,
                        rev: 1,
                        origin: Origin::Config,
                        created: now_s(),
                        display: None,
                        granted: None,
                        log_level: None,
                        grants: Vec::new(),
                    }))?;
                    if l.mode.is_remote() {
                        self.link_cert(&l.id)?;
                    }
                    self.record("system", AuditOp::Install, &l.id, Status::Ok, "wyrmd.json5");
                }
                Some(d)
                    if d.origin == Origin::Config && (d.mode != l.mode || d.params != params) =>
                {
                    if l.mode.is_remote() && d.token_hash.is_empty() {
                        let (hash, _) = self.new_token_for(&l.id, l.mode)?;
                        self.apply(Op::SetTokenHash {
                            id: l.id.clone(),
                            hash,
                        })?;
                        self.link_cert(&l.id)?;
                    }
                    if d.driver == AGENT_DRIVER {
                        // review AI-3 for every change of an agent's params, the file too
                        self.drop_agent_key_on_new_base(
                            &l.id,
                            &decode_params(&d.params),
                            &decode_params(&params),
                            "system",
                        )?;
                    }
                    self.apply(Op::Update {
                        id: l.id.clone(),
                        mode: l.mode,
                        params,
                    })?;
                    self.record("system", AuditOp::Update, &l.id, Status::Ok, "wyrmd.json5");
                }
                Some(d) if d.origin == Origin::Runtime => {
                    warn!(link = %l.id, "installed at runtime; wyrmd.json5 entry ignored");
                }
                Some(_) => {}
            }
        }
        let wanted: HashSet<&str> = links.iter().map(|l| l.id.as_str()).collect();
        for d in reg.links.values() {
            if d.origin == Origin::Config && !wanted.contains(d.id.as_str()) {
                self.secrets.drop_link(&d.id)?;
                self.apply(Op::Remove(d.id.clone()))?;
                if let Ok(dir) = self.link_dir(&d.id) {
                    self.remove_left("system", AuditOp::Remove, &d.id, &dir);
                }
                self.record(
                    "system",
                    AuditOp::Remove,
                    &d.id,
                    Status::Ok,
                    "gone from wyrmd.json5",
                );
            }
        }
        Ok(())
    }

    /// Where link packages are unpacked (ADR 0011).
    pub fn packages_root(&self) -> PathBuf {
        self.cfg.data_dir.join("packages")
    }

    /// The components of `wasm` packages, `<package>.wasm`, as the `wasm`
    /// driver reads them (ADR 0012).
    pub fn component_store(&self) -> PathBuf {
        self.packages_root().join(".wasm")
    }

    /// Put a `wasm` package's entry into the component store, in one rename.
    pub(super) fn publish_component(&self, def: &PackageDef) -> Result<(), ComponentError> {
        let src = packages::dir(&self.packages_root(), def).join(&def.entry);
        let bytes = std::fs::read(&src)
            .map_err(|e| ComponentError::Read(backups::FileError::new(&src, e)))?;
        let store = self.component_store();
        std::fs::create_dir_all(&store).map_err(ComponentError::Store)?;
        let tmp = store.join(format!(".{}.tmp", def.name));
        std::fs::write(&tmp, bytes).map_err(ComponentError::Store)?;
        std::fs::rename(&tmp, store.join(format!("{}.wasm", def.name)))
            .map_err(ComponentError::Store)
    }

    pub fn configure_zenoh(&self, c: &mut zenoh::Config, tls: bool) -> Result<(), Error> {
        for d in &self.runtime_peers() {
            if d.dir != PeerDir::Upstream {
                continue;
            }
            // `pki/peers` below `data_dir`, never through a symlink (as `keys import`)
            let root = &self.cfg.data_dir;
            let rel = |ext: PeerFile| {
                Path::new("pki")
                    .join("peers")
                    .join(format!("{}.{ext}", d.site))
            };
            secret::write_private_under(root, &rel(PeerFile::Ca), d.ca_pem.as_bytes())?;
            secret::write_private_under(root, &rel(PeerFile::Cert), d.cert_pem.as_bytes())?;
            if let Some(k) = self.secrets.own(OwnSecret::PeerKey(&d.site)) {
                secret::write_private_under(root, &rel(PeerFile::Key), &k)?;
            }
        }
        if tls {
            let pki_dir = self.cfg.data_dir.join("pki");
            let cn = format!("broker:{}", self.cfg.site);
            // Server side (listeners) and client side (outbound to upstreams).
            let server =
                self.pki
                    .issue(&cn, &self.cfg.tls_names, true, &pki_dir, "broker-server")?;
            let client = self.pki.issue(&cn, &[], false, &pki_dir, "broker-client")?;
            // Every listener, the QUIC broker listener too, trusts our own CA
            // alone (ADR 0015): downstream brokers hold certificates from it.
            let old_trust = pki_dir.join("peer-trust.pem");
            std::fs::remove_file(&old_trust)
                .or_else(wyrm_core::files::gone_ok)
                .map_err(|e| format!("{}: {e}", old_trust.display()))?;
            self.issue_broker_certs()?;
            c.insert_json5(
                "transport/link/tls",
                &serde_json::json!({
                    "root_ca_certificate": self.pki.ca_path(),
                    "listen_certificate": server.cert,
                    "listen_private_key": server.key,
                    "connect_certificate": client.cert,
                    "connect_private_key": client.key,
                    "enable_mtls": true,
                })
                .to_string(),
            )?;
        }
        c.insert_json5(
            "adminspace",
            r#"{ enabled: true, permissions: { read: true, write: false } }"#,
        )?;
        c.insert_json5("access_control", &self.acl().to_string())?;
        Ok(())
    }

    /// [`Control::proc_spec`] from the runtime: on a blocking thread, as it may issue the
    /// link's certificate (key generation, fsync, the process-wide issue lock).
    pub(super) async fn proc_spec_off(self: &Arc<Self>, def: &LinkDef) -> Option<ProcSpec> {
        let (ctl, def) = (Arc::clone(self), def.clone());
        tokio::task::spawn_blocking(move || ctl.proc_spec(&def))
            .await
            .unwrap_or_else(|e| {
                warn!(error = %e, "the link's process spec task ended");
                None
            })
    }

    pub(super) fn proc_spec(&self, def: &LinkDef) -> Option<ProcSpec> {
        let endpoint = self.cfg.link_endpoint.clone()?;
        let dir = self.link_dir(&def.id).ok()?;
        let data = match self.link_data_dir(&def.id) {
            Ok(d) => d,
            Err(e) => {
                warn!(link = %def.id, "data dir: {e}");
                return None;
            }
        };
        let cert = self.link_cert(&def.id).ok()?;
        // A package link runs the package's entry with its args (ADR 0011);
        // a built-in driver runs as `<wyrmd> link <driver>`.
        let (exe, argv) = match def.driver.strip_prefix(packages::DRIVER_PREFIX) {
            Some(name) => {
                let p = self.registry().packages.get(name).cloned()?;
                let dir = packages::dir(&self.packages_root(), &p);
                (dir.join(&p.entry), p.args.clone())
            }
            None => (
                self.cfg.link_exe.clone(),
                vec!["link".into(), def.driver.clone()],
            ),
        };
        Some(ProcSpec {
            id: def.id.clone(),
            exe,
            args: argv,
            env: vec![
                ("WYRM_SITE".into(), self.cfg.site.clone()),
                // see wyrm_link_sdk::process::PARENT_PID_ENV
                ("WYRM_PARENT_PID".into(), std::process::id().to_string()),
                ("WYRM_LINK_ID".into(), def.id.clone()),
                ("WYRM_ENDPOINT".into(), endpoint),
                ("WYRM_CA".into(), self.pki.ca_path().display().to_string()),
                ("WYRM_CERT".into(), cert.cert.display().to_string()),
                ("WYRM_KEY".into(), cert.key.display().to_string()),
                (
                    "WYRM_TOKEN_FILE".into(),
                    dir.join("token").display().to_string(),
                ),
                ("WYRM_DATA_DIR".into(), data.display().to_string()),
            ]
            .into_iter()
            .chain(
                def.log_level
                    .map(|l| ("RUST_LOG".to_owned(), crate::logs::env_directive(l))),
            )
            .chain(self.cfg.link_limits.to_env())
            .collect(),
            max_restarts: self.cfg.max_restarts,
        })
    }

    /// Ask the host for a rebuild of the router: `why`, and the link, site or package
    /// (`what`) it is for. Called when the change is stored.
    pub(super) fn schedule_reload(&self, why: Rebuild, what: &str) {
        info!(site = %self.cfg.site, reason = why.name(), what, "router rebuild asked for");
        let (tx, ask) = (self.reload.clone(), RebuildAsk::new(why));
        tokio::spawn(async move {
            // Let the current reply leave first.
            tokio::time::sleep(Duration::from_millis(300)).await;
            let _ = tx.send(ask);
        });
    }

    /// Count a long admin action; refused while the broker is closing for
    /// a rebuild (the caller tries again on the new one).
    pub(super) fn busy(&self) -> Result<Busy<'_>, LinkError> {
        use std::sync::atomic::Ordering::SeqCst;
        // Count first, then look: either `quiesce` sees this action and
        // waits for it, or the action sees the flag and backs off.
        self.inflight.fetch_add(1, SeqCst);
        let b = Busy(self);
        if self.closing.load(SeqCst) {
            return Err(LinkError::new(
                Status::Busy,
                "the broker is restarting; try again",
            ));
        }
        Ok(b)
    }

    /// Before the broker stops for a rebuild: refuse new long actions and
    /// wait (at most `max`) for those in flight, so an install finishes on
    /// the broker that started it.
    pub async fn quiesce(&self, max: Duration) {
        use std::sync::atomic::Ordering::SeqCst;
        self.closing.store(true, SeqCst);
        let until = tokio::time::Instant::now() + max;
        while self.inflight.load(SeqCst) > 0 && tokio::time::Instant::now() < until {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// The new broker is up: long actions run again.
    pub fn reopen(&self) {
        self.closing
            .store(false, std::sync::atomic::Ordering::SeqCst);
    }

    /// Stop all supervised processes (broker exit).
    pub async fn shutdown(&self) {
        self.supervisor.stop_all().await;
        // every audit record still queued is on disk before the process ends
        if let Err(e) = self.audit.flush().await {
            warn!("audit journal not flushed: {e}");
        }
    }

    /// Run the admin responder, embedded links, process links and watchers
    /// on `session` (an in-process session of the router runtime).
    pub async fn attach(self: &Arc<Self>, session: Session) -> Result<Attached, Error> {
        // The scheduler's key before the admin answers any `hello`: a process
        // link trusts only the keys its `hello` reply carried.
        self.prepare_scheduler();
        self.prepare_dql();
        self.prepare_alarm();
        // Agent keys first: every link started below trusts them.
        for def in self.registry().links.values() {
            if let Err(e) = self.ensure_agent_key(def) {
                warn!(link = %def.id, "agent key: {e}");
            }
            if let Err(e) = self.ensure_store_key(&def.id) {
                warn!(link = %def.id, "store key: {e}");
            }
            if let Err(e) = self.ensure_requester_key(def) {
                warn!(link = %def.id, "requester key: {e}");
            }
        }
        // Saved log levels: the broker's and each embedded link's.
        if let Some(lc) = crate::logs::global() {
            let reg = self.registry();
            if let Some(l) = reg.log_level {
                if let Err(e) = lc.set_level(l) {
                    warn!("log level {l}: {e}");
                }
            }
            for def in reg.links.values().filter(|d| d.mode == Mode::Embedded) {
                if let Err(e) = lc.set_link_level(&def.id, def.log_level) {
                    warn!(link = %def.id, "log level: {e}");
                }
            }
        }
        let embedded: Running = Arc::new(AsyncMutex::new(HashMap::new()));
        let mut lcfg = LinkConfig::new(self.cfg.site.clone(), "admin");
        lcfg.root = Some(format!("wy/{}/sys", self.cfg.site));
        lcfg.admin_keys = self.cfg.admin_keys.clone();
        lcfg.admin_keys
            .extend(self.cfg.control_keys.iter().copied());
        // upstream sites with `allow_config` (ADR 0018)
        lcfg.limited_keys = self.upstream_trust("sys");
        // the flow keys of upstream sites with `allow_flow_config` (ADR 0075)
        lcfg.limited_keys.extend(self.upstream_flow_trust("sys"));
        // each history sink's link, on its sink's node alone (ADR 0026)
        lcfg.limited_keys.extend(self.sink_limited_keys());
        lcfg.open_actions = vec!["hello".into(), "enroll".into()];
        // the admin publishes overlays; it lays none over itself
        lcfg.overlays = false;
        // the `sys` storage holds its values (and the overlays, raw puts): ADR 0054
        lcfg.answer_val = false;
        lcfg.audit = false; // the admin writes its own journal directly
        let admin = wyrm_link_sdk::spawn::<Admin>(
            session.clone(),
            lcfg,
            AdminStart {
                ctl: self.clone(),
                embedded: embedded.clone(),
            },
        )
        .await?;
        let ctx = admin.ctx().clone();
        let reg = self.registry();
        let mut in_process = Vec::new();
        for def in reg.links.values() {
            if reg.stopped.contains(&def.id) {
                info!(link = %def.id, "not started: stopped by an operator");
                continue;
            }
            if let Some(why) = self.link_hold(&def.id) {
                warn!(link = %def.id, "not started: {why}");
                continue;
            }
            match def.mode {
                Mode::Embedded => in_process.push(def.clone()),
                Mode::Process => match self.proc_spec_off(def).await {
                    Some(spec) => self.supervisor.start(spec),
                    None => {
                        warn!(link = %def.id, "process mode unavailable (no tls listener or link files)")
                    }
                },
                Mode::External => {}
            }
        }
        drop(reg);
        start_all_embedded(self, &ctx, &embedded, in_process).await;
        // `~val?history=` of this site's points; a downstream site's broker
        // answers for its own.
        let site = &self.cfg.site;
        self.history.attach(
            session.clone(),
            crate::history::groups(&self.registry()),
            vec![
                format!("wy/{site}/downstream/**/~val"),
                format!("wy/{site}/dataflows/**/~val"),
                format!("wy/{site}/storage/**/~val"),
            ],
            // a downstream site's point is read at its watch (ADR 0020)
            Some(format!("wy/{site}/sys/history")),
        );
        let tasks = vec![
            tokio::spawn(crate::history::watch(self.clone(), ctx.clone())),
            tokio::spawn(watch_states(self.clone(), ctx.clone(), embedded.clone())),
            tokio::spawn(watch_quarantine(self.clone(), ctx.clone())),
            tokio::spawn(watch_metrics(self.clone(), ctx.clone())),
            tokio::spawn(watch_audit(self.clone(), ctx.clone())),
            tokio::spawn(serve_profiles(self.clone(), session.clone())),
            tokio::spawn(load_repository(self.clone(), ctx.clone())),
            tokio::spawn(updates::keep(self.clone(), ctx.clone())),
            tokio::spawn(updates::resume(self.clone(), ctx.clone(), embedded.clone())),
            tokio::spawn(enroll_upstreams(self.clone(), ctx.clone())),
            tokio::spawn(expire_enrollments(self.clone(), ctx.clone())),
            tokio::spawn(signers::follow_signers(self.clone(), ctx.clone())),
            tokio::spawn(signers::serve_signing_keys(self.clone(), session.clone())),
            tokio::spawn(replication::serve_replication(
                self.clone(),
                session.clone(),
            )),
            tokio::spawn(backups::watch_backups(self.clone(), ctx.clone())),
            tokio::spawn(broker_update::watch(self.clone(), ctx.clone())),
        ];
        info!(site = %self.cfg.site, "admin attached");
        let peers = self.start_peers(&session).await;
        Ok(Attached {
            admin: Some(admin),
            peers,
            embedded,
            tasks,
            history: self.history.clone(),
            ctl: self.clone(),
        })
    }
}
