//! [`Daemon`]: open the stores, start the router and the control plane,
//! serve until stopped.

use super::*;

pub struct Daemon {
    pub(super) cfg: Config,
    pub(super) ctl: Arc<Control>,
    pub(super) flows: Arc<FlowHost>,
    /// Opened once: every broker build restarts the storage link on it.
    pub(super) storage: Arc<wyrm_storage::Store>,
    pub(super) gateway: Option<Arc<Gateway>>,
    pub(super) reload: tokio::sync::mpsc::UnboundedReceiver<RebuildAsk>,
    /// [`QUIC_PORT_WAIT`]; a test waits less.
    pub(super) quic_port_wait: Duration,
}

/// The control plane's config: its keys (the flow key and the gateway's, at their caps),
/// its places and the sections of `wyrmd.json5` it runs by.
fn control_config(
    cfg: &Config,
    flows: &FlowHost,
    gateway: Option<&Arc<Gateway>>,
    link_exe: PathBuf,
) -> Result<ControlConfig, Error> {
    // The gateway signs one token per user request with that user's
    // grants. Links, the flow engine and the admin trust its key; the
    // grants decide (only the admin role reaches `sys/**`).
    // Caps: flows never get config (spec 06); gateway tokens carry the
    // user's grants, up to config on devices.
    let devices = vec![format!("wy/{}/downstream", cfg.site)];
    let mut link_keys = vec![wyrm_link_sdk::LimitedKey {
        key: flows.verifying_key(),
        cap: wyrm_core::Perm::Write,
        scopes: devices.clone(),
        // the engine signs for its flows alone (`flow:<id>`)
        subject: wyrm_link_sdk::Subject::flows(),
    }];
    link_keys.extend(gateway.map(|g| wyrm_link_sdk::LimitedKey {
        key: g.verifying_key(),
        cap: wyrm_core::Perm::Config,
        scopes: devices.clone(),
        // and the gateway for its users (`user:<name>`)
        subject: wyrm_link_sdk::Subject::users(),
    }));
    let isolation = crate::isolation::of_host(cfg, &link_exe);
    crate::isolation::say(&isolation);
    Ok(ControlConfig {
        isolation,
        site: cfg.site.clone(),
        data_dir: cfg.data_dir.clone(),
        admin_keys: cfg.admin_keys()?,
        control_keys: gateway.map(|g| g.verifying_key()).into_iter().collect(),
        link_keys,
        operators: cfg.operators.clone(),
        dev: cfg.profile == Profile::Dev,
        link_endpoint: cfg.link_endpoint(),
        tls_names: cfg.tls_names.clone(),
        metrics_interval: Duration::from_millis(cfg.metrics_interval_ms.max(100)),
        link_exe,
        max_restarts: cfg.max_restarts,
        per_link_router_rules: cfg.peers.upstream_val_hz.is_some(),
        link_limits: wyrm_link_sdk::limits::Limits {
            memory_mb: cfg.link_limits.memory_mb,
            open_files: cfg.link_limits.open_files,
        },
        anchor_dir: cfg.state_anchor_dir.clone(),
        anchor_init: cfg.init_anchors,
        repository: cfg.packages.index(),
        missing_from: cfg.packages.missing_from(),
        package_apps: cfg.package_apps(),
        // an app of the broker's own runs where its section switches it on: compiled in or
        // from its package (ADR 0083)
        scheduler: cfg.scheduler.enabled,
        dql: cfg.dql.enabled,
        alarm: cfg.alarm.enabled,
        backups: wyrm_admin::BackupConfig {
            keep_days: cfg.backups.keep_days.clamp(1, 3650),
            max_mb: cfg.backups.max_mb,
            export_secrets: cfg.backups.export_secrets,
            send_links: cfg.backups.checked_send_links()?,
            config: cfg.config_file.as_deref().and_then(masked_config),
            schemas: BTreeMap::from([
                (
                    wyrm_admin::stores::ControlStore::Users.name().to_owned(),
                    <wyrm_gateway::users::UserDb as wyrm_state::State>::SCHEMA,
                ),
                (
                    wyrm_admin::stores::ControlStore::Flows.name().to_owned(),
                    <wyrm_flow::store::FlowStore as wyrm_state::State>::SCHEMA,
                ),
            ]),
        },
        keep_previous_days: cfg.packages.keep_previous_days,
        seed_dir: cfg.packages.seed_dir.clone(),
        updates: update::update_config(cfg)?,
    })
}

/// What a start refuses in the registry: a link under the name of a downstream site, a link
/// under the id of the storage or of an embedded link, an upstream site that was a
/// downstream broker of this one.
fn refuse_taken_names(cfg: &Config, ctl: &Control) -> Result<(), Error> {
    // A link installed at runtime before its name became a downstream
    // site would overlap `downstream/<d>` (ADR 0007): refuse to start.
    if let Some(d) = cfg
        .peers
        .downstream
        .iter()
        .find(|d| ctl.registry().links.contains_key(&d.site))
    {
        return Err(format!(
            "peers.downstream {:?}: a link with that id exists; remove the link first",
            d.site
        )
        .into());
    }
    // The broker storage owns this id since spec 0.2.2 (ADR 0017): a link
    // stored under it would share its audit records, overlays and logs.
    if ctl.registry().has_link(STORAGE_LINK) {
        return Err(format!(
            "a link with id {STORAGE_LINK:?} exists; the id belongs to the broker storage since spec 0.2.2 (ADR 0017): remove the link with the previous wyrmd first"
        )
        .into());
    }
    // The same for the embedded scheduler (ADR 0022): it would also share
    // `downstream/scheduler`.
    if ctl.registry().has_link(SCHEDULER_LINK) {
        return Err(format!(
            "a link with id {SCHEDULER_LINK:?} exists; the id belongs to the embedded scheduler (ADR 0022): remove the link with the previous wyrmd first"
        )
        .into());
    }
    // And for the embedded DQL link (ADR 0025): `downstream/dql`.
    if ctl.registry().has_link(DQL_LINK) {
        return Err(format!(
            "a link with id {DQL_LINK:?} exists; the id belongs to the embedded DQL link (ADR 0025): remove the link with the previous wyrmd first"
        )
        .into());
    }
    // And for the embedded alarm link (ADR 0034): `downstream/alarm`.
    if ctl.registry().has_link(ALARM_LINK) {
        return Err(format!(
            "a link with id {ALARM_LINK:?} exists; the id belongs to the embedded alarm link (ADR 0034): remove the link with the previous wyrmd first"
        )
        .into());
    }
    // A name our CA issued `broker:<site>` for keeps a valid certificate:
    // as an upstream site it would match that site's ACL subject.
    if let Some(u) = cfg
        .peers
        .upstream
        .iter()
        .find(|u| ctl.registry().issued_brokers.contains(&u.site))
    {
        return Err(format!(
            "peers.upstream {:?}: was a downstream broker of this site (ADR 0015)",
            u.site
        )
        .into());
    }
    Ok(())
}

/// A restore applied at this start (`restored`), or one that was not applied: in the log
/// and in the audit.
fn record_restore(
    ctl: &Control,
    data_dir: &std::path::Path,
    restored: Option<wyrm_admin::control::restore_broker::Applied>,
) {
    if let Some(r) = restored {
        tracing::info!(sections = %wyrm_admin::backup::section_names(&r.sections), "restore applied");
        ctl.record(
            &r.by,
            AuditOp::RestoreApplied,
            &r.backup,
            wyrm_core::Status::Ok,
            &format!(
                "sections {}",
                wyrm_admin::backup::section_names(&r.sections)
            ),
        );
    }
    // a restore that was not applied: said once, where people look
    if let Some(f) = wyrm_admin::control::restore_broker::take_failure(data_dir) {
        tracing::error!(
            by = %f.by, backup = %f.backup,
            "the restore was not applied, the state before it is in place: {}", f.error
        );
        ctl.record(
            &f.by,
            AuditOp::RestoreFailed,
            &f.backup,
            wyrm_core::Status::InternalError,
            &format!(
                "sections {}; not applied, the state before it is in place: {}",
                wyrm_admin::backup::section_names(&f.sections),
                f.error
            ),
        );
    }
}

impl Daemon {
    /// Open state and CA, apply `wyrmd.json5` links. `link_exe` hosts
    /// process links (`<link_exe> link <driver>`), normally this binary.
    pub fn open(cfg: Config, link_exe: PathBuf) -> Result<Self, Error> {
        use wyrm_admin::control::restore_broker as restore;
        // named: the bare `io::Error` printed as `Error: Os { code: 13, … }`
        std::fs::create_dir_all(&cfg.data_dir).map_err(|e| OpenError::new("data_dir", e))?;
        // A restore staged by `sys/backups/~act/restore_apply {mode: replace}`
        // (ADR 0048 §3.6): put in place before any store opens, all of it or
        // nothing. A plan that cannot be applied leaves the state as it was
        // (`Ok(None)`) and this start goes on with it.
        let data_dir = cfg.data_dir.clone();
        let restored = restore::apply_pending(&data_dir).map_err(|e| {
            format!("restore.pending: {e}. The state before the restore could not be put back")
        })?;
        let applied = restored.is_some();
        match Self::open_stores(cfg, link_exe, restored) {
            Ok(d) => {
                // the stores opened on it: what the restore replaced goes
                if applied {
                    restore::commit_pending(&data_dir);
                }
                Ok(d)
            }
            // The stores did not open on what the restore put in place:
            // everything goes back, and the next start (the supervisor's)
            // runs on the state before it and reports the failure.
            //
            // The error is text and `e` is not its source, on purpose: `e` is
            // about the restored state, which `undo_pending` has just taken
            // away, so it is no longer true of this `data_dir`. A caller that
            // opens again while `store_held` says so would start on the state
            // before the restore and never show this report; with a text it
            // gives the report to the operator, who starts again.
            Err(e) if applied => match restore::undo_pending(&data_dir, &e.to_string()) {
                Ok(()) => Err(format!(
                    "the restore was not applied ({e}): the state before it is back in place, \
                     start again"
                )
                .into()),
                Err(u) => Err(format!(
                    "the restore was not applied ({e}) and the state before it could not be \
                     put back ({u}): see restore.pending"
                )
                .into()),
            },
            Err(e) => Err(e),
        }
    }

    fn open_stores(
        mut cfg: Config,
        link_exe: PathBuf,
        restored: Option<wyrm_admin::control::restore_broker::Applied>,
    ) -> Result<Self, Error> {
        tracing::info!("{}", crate::embedded::BUILD);
        cfg.listen_for_links();
        let hmac = wyrm_admin::secret::load_or_create_key(&cfg.data_dir.join("flows.key"))?;
        let anchor = |name: &str| cfg.state_anchor_dir.as_ref().map(|d| d.join(name));
        if let Some(d) = &cfg.state_anchor_dir {
            // Not created here: it belongs on another medium the operator mounts.
            if !d.is_dir() {
                return Err(format!(
                    "state_anchor_dir {}: not a directory (mount it, then run `wyrmd init-anchors`)",
                    d.display()
                )
                .into());
            }
        }
        let flows_anchor = anchor("flows.head");
        let flows = FlowHost::open_anchored(
            &cfg.data_dir.join("flows"),
            &hmac,
            &cfg.site,
            flows_anchor.as_deref().map(|a| (a, cfg.init_anchors)),
        )
        // named: the texts of `HostError::Io` and of the store's own I/O
        // say no store (`File exists (os error 17)`)
        .map_err(|e| OpenError::new("flows", e))?;
        // flow counters in `~val.stats` at the pace of `sys` metrics, never faster than
        // every 5 s: gateway and historian watchers of `dataflows/**` see each one (ADR 0045)
        flows.set_stats_every(Duration::from_millis(cfg.metrics_interval_ms.max(5_000)));
        let storage = Arc::new(
            wyrm_storage::Store::open(&cfg.data_dir.join("storage")).map_err(OpenError::named)?,
        );
        let gateway = match &cfg.gateway {
            None => None,
            Some(g) => Some(open_gateway(&cfg, g, true)?),
        };
        let ctl_cfg = control_config(&cfg, &flows, gateway.as_ref(), link_exe)?;
        let drivers = Drivers {
            code: Arc::new(crate::code_cache::Code::new(&cfg.data_dir)),
        };
        let code = drivers.code.clone();
        let (ctl, reload) =
            Control::open(ctl_cfg, Arc::new(drivers)).map_err(control_open_error)?;
        wyrm_link_wasm::set_component_root(ctl.component_store());
        code.open(&cfg.wasm_cache, &ctl.config().isolation);
        flows.set_code_cache(code.slot.get());
        ctl.set_storage(&storage);
        ctl.set_peers(cfg.peers.peer_config());
        // a site now in wyrmd.json5 and still in the registry: json5 wins
        ctl.drop_shadowed_peers();
        // watches stored with a tree route before routes resolved
        ctl.resolve_watch_routes();
        refuse_taken_names(&cfg, &ctl)?;
        ctl.issue_broker_certs()?;
        if let Some(gw) = &gateway {
            let audit = ctl.clone();
            gw.set_audit(move |e| gateway_audit(&audit, e));
            ctl.set_role_grants(Arc::new(GatewayRoles(Arc::downgrade(gw))));
            gw.set_viewer_ca(Arc::new(SiteViewerCa {
                ctl: Arc::downgrade(&ctl),
                cfg: Arc::new(cfg.clone()),
            }));
        }
        // flows that run config actions on sites below (ADR 0075): the engine asks this broker
        // which sites are below and whether a deployer still holds config there; the flow key
        // is published to them while such a flow is deployed
        flows.set_below(Arc::new(BrokerBelow {
            ctl: Arc::downgrade(&ctl),
            gateway: gateway.as_ref().map(Arc::downgrade),
        }));
        let host = Arc::downgrade(&flows);
        ctl.set_flow_config_key(Arc::new(move || host.upgrade()?.config_key()));
        // drivers this build does not have run from packages (ADR 0083)
        let links = ctl.provide_packages(cfg.config_links());
        ctl.bootstrap(&links)?;
        record_restore(&ctl, &cfg.data_dir, restored);
        // an update the guard took back is recorded by the version it
        // went back to (ADR 0048 §2.6)
        ctl.update_started();
        Ok(Self {
            cfg,
            ctl,
            flows,
            storage,
            gateway,
            reload,
            quic_port_wait: QUIC_PORT_WAIT,
        })
    }

    /// The self-check of the router `broker` (it serves until the check is dropped).
    fn self_check(&self, broker: &Broker) -> Option<selfcheck::SelfCheck> {
        let ctl = self.ctl.clone();
        #[cfg(not(feature = "test-next"))]
        let pace = selfcheck::PACE;
        #[cfg(feature = "test-next")]
        let pace = selfcheck::Stall::arm();
        selfcheck::SelfCheck::start(
            pace,
            selfcheck::read_version(broker.session(), &self.cfg.site),
            move || ctl.is_replacing(),
            selfcheck::end_process,
        )
        .map_err(|e| tracing::error!(error = %e, "no self-check of this router"))
        .ok()
    }

    pub fn control(&self) -> Arc<Control> {
        self.ctl.clone()
    }

    pub fn gateway(&self) -> Option<Arc<Gateway>> {
        self.gateway.clone()
    }

    /// Serve until `shutdown` completes; rebuild the broker on reload requests.
    pub async fn run_until(mut self, shutdown: impl Future<Output = ()>) -> Result<(), Error> {
        tokio::pin!(shutdown);
        let r = self.serve(shutdown).await;
        // the gateway writes its open refusal counts when it stops serving; once more
        // here (it writes nothing twice) while the journal still takes records
        if let Some(gw) = &self.gateway {
            gw.flush_refusals();
        }
        // Also on errors: supervised link processes must not outlive us.
        self.ctl.shutdown().await;
        r
    }

    pub(super) async fn serve(
        &mut self,
        mut shutdown: std::pin::Pin<&mut impl Future<Output = ()>>,
    ) -> Result<(), Error> {
        // Long actions are closed by this loop alone, before a rebuild, and
        // opened again by it once the next broker is up. A first start opens
        // nothing: the listeners answer before `Broker::start` returns (by
        // Zenoh's `scouting/delay`, 500 ms), so an unasked `reopen` there
        // would undo a `quiesce` taken meanwhile.
        let mut closed = false;
        // the peer listeners the last router had to do without
        let mut missing: Vec<String> = Vec::new();
        let mut check_port = PORT_CHECK_FIRST;
        loop {
            // Every QUIC listener (the peers', the enrollment's and those of
            // `listen`) under one deadline: `STANDBY_HOLD` counts on a single
            // wait.
            let peers = &self.cfg.peers;
            let ports: Vec<&str> = [peers.listen.as_deref(), peers.enroll.as_deref()]
                .into_iter()
                .flatten()
                .chain(self.cfg.listen.iter().map(String::as_str))
                .collect();
            let asked = std::time::Instant::now();
            let busy = wait_udp_free(&ports, self.quic_port_wait).await;
            let waited = asked.elapsed();
            if waited > PORT_WAIT_TOLD {
                tracing::info!(
                    site = %self.cfg.site,
                    ms = waited.as_millis(),
                    "waited for the QUIC ports of the router before"
                );
            }
            // A `listen` endpoint in use stays Zenoh's start error. So does the peer
            // listener of a standby pair: the other host hears this one only there, and
            // would take over beside a broker that goes on without it.
            let without: Vec<String> = [
                peers.listen.as_ref().filter(|_| self.cfg.standby.is_none()),
                peers.enroll.as_ref(),
            ]
            .into_iter()
            .flatten()
            .filter(|ep| busy.contains(&ep.as_str()))
            .cloned()
            .collect();
            for ep in without.iter().filter(|ep| !missing.contains(ep)) {
                tracing::warn!(
                    endpoint = %ep,
                    "QUIC port in use: downstream brokers cannot use this listener until the port \
                     is free (it is opened then)"
                );
            }
            // what is stored by now is in this router
            let built = std::time::Instant::now();
            let broker = Broker::start(
                &self.cfg,
                &self.ctl,
                &self.flows,
                &self.storage,
                self.gateway.as_ref(),
                &without,
            )
            .await?;
            for ep in missing.iter().filter(|ep| !without.contains(ep)) {
                tracing::info!(site = %self.cfg.site, endpoint = %ep, "the QUIC listener is open again");
            }
            if without.is_empty() {
                check_port = PORT_CHECK_FIRST;
            }
            missing = without;
            if std::mem::take(&mut closed) {
                self.ctl.reopen();
            }
            self.ctl.release_standby();
            tracing::info!(site = %self.cfg.site, locators = ?broker.locators(), "broker up");
            let check = self.self_check(&broker);
            let reload = tokio::select! {
                _ = shutdown.as_mut() => false,
                // a restore staged in `restore.pending` (ADR 0048 §3.6):
                // stop cleanly, the supervisor starts the broker again
                _ = self.ctl.stop_requested() => {
                    tracing::info!("stop requested from sys: stopping for a restart");
                    false
                }
                r = rebuild_after(&mut self.reload, built, &self.cfg.site) => r.is_some(),
                () = port_freed(&missing, &mut check_port, &self.cfg.site) => true,
            };
            // before anything of this router stops: from here on no probe counts
            drop(check);
            if reload {
                // A standby (ADR 0036) must not take the closed listeners
                // for an absence: it waits until the router is back (or the
                // hold runs out). It reads the hold with its next poll.
                self.ctl.hold_standby(STANDBY_HOLD);
                if self.ctl.standby_recent(Duration::from_secs(5)) {
                    tokio::time::sleep(STANDBY_HOLD_READ).await;
                }
                // A package install in flight finishes on this broker; new
                // ones answer `busy` until the next broker is up.
                closed = true;
                self.ctl.quiesce(Duration::from_secs(180)).await;
                // Fail closed: an old runtime that did not close may keep
                // sessions under the old ACL, so the daemon ends and its
                // supervisor starts it clean.
                broker.stop().await?;
            } else if let Err(e) = broker.stop().await {
                // At exit a close that times out (a busy peer link) is only
                // reported: nothing runs after it.
                tracing::warn!("closing the broker at exit: {e}");
            }
            if !reload {
                break;
            }
            // the peers see this broker leave before they see it come back
            tokio::time::sleep(REJOIN_GAP).await;
            tracing::info!(site = %self.cfg.site, "rebuilding the router runtime");
        }
        Ok(())
    }
}

/// The next request for a rebuild that the router built from `built` on does not have yet;
/// `None` when nobody can ask any more. A change is stored before its request is made, so a
/// router whose build began after the request has it: the second of two changes in a burst,
/// or one made while the old router stopped, whose request comes 300 ms later.
pub(super) async fn rebuild_after(
    asks: &mut tokio::sync::mpsc::UnboundedReceiver<RebuildAsk>,
    built: std::time::Instant,
    site: &str,
) -> Option<RebuildAsk> {
    loop {
        let ask = asks.recv().await?;
        let reason = ask.why.name();
        if ask.at >= built {
            tracing::info!(site, reason, "the router has to be rebuilt");
            return Some(ask);
        }
        tracing::info!(site, reason, "no rebuild: this router has the change");
    }
}

/// The first check of a port in use; doubled per check up to [`PORT_CHECK_MAX`].
const PORT_CHECK_FIRST: Duration = Duration::from_secs(1);
const PORT_CHECK_MAX: Duration = Duration::from_secs(60);

/// Ends when the port of one of `missing` is free: the router is rebuilt then, since Zenoh
/// 1.10 opens listeners only at its start. Never with none missing. The port can be taken
/// again before the new router has it: `pause` goes on from where it was, so a port that
/// comes and goes costs a rebuild a minute at most.
async fn port_freed(missing: &[String], pause: &mut Duration, site: &str) {
    if missing.is_empty() {
        return std::future::pending().await;
    }
    loop {
        tokio::time::sleep(*pause).await;
        *pause = (*pause * 2).min(PORT_CHECK_MAX);
        for ep in missing {
            if wait_udp_free(&[ep], Duration::ZERO).await.is_empty() {
                let reason = Rebuild::Listener.name();
                tracing::info!(site, reason, endpoint = %ep, "the router has to be rebuilt");
                return;
            }
        }
    }
}

/// How long a rebuild keeps the broker away from its peers after the old runtime closed.
/// A Zenoh 1.10.2 router sends what its routers declared (queryables, subscribers,
/// liveliness tokens) to the routers that are new in its routing trees, told by their place
/// in its graph, and computes the trees at most once per 100 ms. A router that leaves and
/// one that joins between two computations can share a place: the new one is not new, gets
/// nothing, and its queries to that peer find no queryable until the trees change again
/// (the peer still reads this broker). Three computations apart, the old runtime is out of
/// the peers' trees before the new one is in them. Measured on a loaded machine, e2e
/// `flows_configure_brokers_below`: 4 of 79 runs had a broker that never read its
/// upstream's signing keys, none of 72 with the gap. Two brokers that rebuild at once can
/// still trade places: `rejoin` cures that one.
const REJOIN_GAP: Duration = Duration::from_millis(300);

/// How long a broker start waits for an old runtime (a rebuild, or a
/// restart in the same process) to let the QUIC peer ports go: one
/// deadline for all of them.
const QUIC_PORT_WAIT: Duration = Duration::from_secs(30);

/// A wait for the QUIC ports longer than this is in the log.
const PORT_WAIT_TOLD: Duration = Duration::from_secs(1);

/// How long a standby waits for a rebuild (ADR 0036): the QUIC port wait
/// and the router build, with room to spare. Released as soon as the
/// router is up.
pub(super) const STANDBY_HOLD: Duration = Duration::from_secs(60);

/// How long the rebuild waits for a connected standby to read the hold (it
/// polls once a second).
const STANDBY_HOLD_READ: Duration = Duration::from_millis(2500);

/// Wait until the UDP ports of the `quic/<host>:<port>` endpoints are free,
/// all under one deadline `max` from now; returns the endpoints whose port is
/// still in use. A host name is resolved and every address it gives is waited
/// for (Zenoh listens on each); each socket address is waited for once,
/// whichever endpoints name it. Other protocols, and an endpoint that does not
/// parse or resolve, are not waited for: the router reports those. The old
/// runtime's QUIC endpoint keeps a port while its connections drain; Zenoh
/// 1.10 tries a listener once (`listen/timeout_ms` 0) and a busy port fails the
/// router's start, so the peer listeners still busy are left out ([`port_freed`]).
pub(super) async fn wait_udp_free<'a>(endpoints: &[&'a str], max: Duration) -> Vec<&'a str> {
    // only a port in use is waited for: an address the host cannot bind at all (IPv6
    // off, for `localhost`'s `::1`) is the router's to report, at once
    let bind = |a| match std::net::UdpSocket::bind(a) {
        Ok(_) => true,
        Err(e) => e.kind() != std::io::ErrorKind::AddrInUse,
    };
    wait_udp_free_with(endpoints, max, bind).await
}

/// [`wait_udp_free`] with the bind try `bind` (tests count the tries).
pub(super) async fn wait_udp_free_with<'a>(
    endpoints: &[&'a str],
    max: Duration,
    bind: impl Fn(std::net::SocketAddr) -> bool,
) -> Vec<&'a str> {
    let deadline = std::time::Instant::now() + max;
    let mut done: Vec<(std::net::SocketAddr, bool)> = Vec::new();
    let mut busy = Vec::new();
    for &ep in endpoints {
        let mut free = true;
        for addr in quic_addrs(ep).await {
            let ok = match done.iter().find(|(a, _)| *a == addr) {
                Some(&(_, ok)) => ok,
                None => {
                    let ok = wait_addr_free(addr, deadline, &bind).await;
                    done.push((addr, ok));
                    ok
                }
            };
            free &= ok;
        }
        if !free {
            busy.push(ep);
        }
    }
    busy
}

/// The socket addresses of a `quic/<host>:<port>` endpoint (its `?` metadata
/// and `#` config aside): every address its host resolves to. Empty for
/// another protocol or an endpoint that does not parse or resolve.
async fn quic_addrs(endpoint: &str) -> Vec<std::net::SocketAddr> {
    let Ok(ep) = endpoint.parse::<zenoh::config::EndPoint>() else {
        return Vec::new();
    };
    if ep.protocol().as_str() != "quic" {
        return Vec::new();
    }
    let mut out: Vec<std::net::SocketAddr> = match tokio::net::lookup_host(ep.address().as_str())
        .await
    {
        Ok(addrs) => addrs.collect(),
        Err(e) => {
            tracing::debug!(endpoint, error = %e, "QUIC endpoint not resolved: its port is not waited for");
            Vec::new()
        }
    };
    out.sort_unstable();
    out.dedup();
    out
}

/// Wait until `bind(addr)` succeeds, at least one try even past `deadline`.
async fn wait_addr_free(
    addr: std::net::SocketAddr,
    deadline: std::time::Instant,
    bind: &impl Fn(std::net::SocketAddr) -> bool,
) -> bool {
    loop {
        if bind(addr) {
            return true;
        }
        if std::time::Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}
