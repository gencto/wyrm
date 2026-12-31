//! The services every broker runs in process: the flow engine, the broker
//! storage and the embedded apps (scheduler, DQL, alarm).

use super::*;

/// One router runtime with plugins and in-process sessions.
pub struct Broker {
    pub(super) runtime: Runtime,
    pub(super) session: Session,
    pub(super) admin: Option<Attached>,
    pub(super) flows: Option<LinkHandle<Engine>>,
    pub(super) storage: Option<LinkHandle<Storage>>,
    pub(super) scheduler: Option<Box<dyn RunningLink>>,
    pub(super) dql: Option<Box<dyn RunningLink>>,
    pub(super) alarm: Option<Box<dyn RunningLink>>,
    pub(super) gateway: Option<(oneshot::Sender<()>, tokio::task::JoinHandle<()>)>,
    pub(super) rejoin: rejoin::Rejoin,
}

/// One embedded portable app on its link, as something the broker can stop.
#[cfg(any(feature = "scheduler", feature = "dql", feature = "alarm"))]
async fn app<A>(
    session: &Session,
    lcfg: LinkConfig,
    pcfg: wyrm_link_portable::PortableConfig,
) -> Result<Box<dyn RunningLink>, LinkError>
where
    A: wyrm_link_api::App,
    wyrm_link_portable::Portable<A>: Link<Config = wyrm_link_portable::PortableConfig>,
{
    let h = wyrm_link_sdk::spawn::<wyrm_link_portable::Portable<A>>(session.clone(), lcfg, pcfg)
        .await?;
    Ok(Box::new(embedded::Running(h)))
}

/// An app of the broker's own that runs from its package (ADR 0083). Its component is
/// compiled first, so it starts in a task and the broker goes on; one that does not start is
/// logged, with the package that is missing.
#[cfg(not(all(feature = "scheduler", feature = "dql", feature = "alarm")))]
fn app_of_package(
    name: &'static str,
    session: &Session,
    lcfg: LinkConfig,
    pcfg: wyrm_link_portable::PortableConfig,
) -> Box<dyn RunningLink> {
    let pcfg = wyrm_link_portable::PortableConfig {
        component: Some(name.to_owned()),
        ..pcfg
    };
    let session = session.clone();
    Box::new(Starts(tokio::spawn(async move {
        match wyrm_link_wasm::read_package_world(name) {
            Ok(_) => {}
            Err(e) if e.is_absent() => {
                tracing::warn!(
                    package = name,
                    "not started: its package is not installed (a release carries \
                     {name}-<version>.zip beside the binary)"
                );
                return None;
            }
            // installed, and its file is damaged: not the text of a missing package
            Err(e) => {
                tracing::error!(package = name, "not started: {e}");
                return None;
            }
        }
        match wyrm_link_sdk::spawn::<wyrm_link_wasm::App>(session, lcfg, pcfg).await {
            Ok(h) => Some(h),
            Err(e) => {
                tracing::error!(package = name, "not started: {}", e.message);
                None
            }
        }
    })))
}

/// An app that starts in a task: a stop waits for the start, then stops what came up.
#[cfg(not(all(feature = "scheduler", feature = "dql", feature = "alarm")))]
struct Starts(tokio::task::JoinHandle<Option<LinkHandle<wyrm_link_wasm::App>>>);

#[cfg(not(all(feature = "scheduler", feature = "dql", feature = "alarm")))]
impl RunningLink for Starts {
    fn stop(self: Box<Self>) -> wyrm_admin::control::BoxFut<'static, ()> {
        Box::pin(async move {
            if let Ok(Some(h)) = self.0.await {
                h.stop().await;
            }
        })
    }
}

/// What the embedded alarm link may reach (ADR 0034): `read` on this site's `downstream`,
/// `dataflows` and `storage`. It writes nothing. Never `sys`, never other sites (D4 of ADR
/// 0025 left for later).
fn alarm_grants(site: &str) -> Vec<(String, wyrm_core::Perm)> {
    use wyrm_gateway::reach::Section;
    [Section::Downstream, Section::Dataflows, Section::Storage]
        .iter()
        .map(|s| (format!("wy/{site}/{s}"), wyrm_core::Perm::Read))
        .collect()
}

/// What the embedded DQL link may reach (ADR 0025): `read` on this site's `downstream`,
/// `dataflows`, `storage` and `upstream` and on the sections of every downstream site this one
/// reads (ADR 0007, 0018; D4), `write` on this site's `downstream` for its sinks. Never `sys`.
pub(super) fn dql_grants(
    site: &str,
    peers: &wyrm_admin::acl::Peers,
) -> Vec<(String, wyrm_core::Perm)> {
    use wyrm_core::Perm;
    use wyrm_gateway::reach::Section;
    // write first: a request token carries the first grant that covers its key
    let mut g = vec![(format!("wy/{site}/{}", Section::Downstream), Perm::Write)];
    g.extend(
        [Section::Dataflows, Section::Storage, Section::Upstream]
            .iter()
            .map(|s| (format!("wy/{site}/{s}"), Perm::Read)),
    );
    let mut others: Vec<String> = peers.reachable();
    others.sort();
    others.dedup();
    for o in others.iter().filter(|o| *o != site) {
        for s in [Section::Downstream, Section::Dataflows, Section::Storage] {
            g.push((format!("wy/{o}/{s}"), Perm::Read));
        }
    }
    g
}

/// The zone of schedules added without one (ruling 3): the system's IANA
/// zone when the scheduler knows it, else UTC.
fn system_zone() -> String {
    jiff::tz::TimeZone::system()
        .iana_name()
        .filter(|n| jiff::tz::TimeZone::get(n).is_ok())
        .unwrap_or("UTC")
        .to_owned()
}

/// What every embedded link of one router build starts from: the in-process session, the
/// config, the control plane and the gateway.
struct Embed<'a> {
    pub(super) session: &'a Session,
    pub(super) cfg: &'a Config,
    pub(super) ctl: &'a Arc<Control>,
    pub(super) gateway: Option<&'a Arc<Gateway>>,
}

/// The embedded portable links of one router build, each one only where its section
/// switches it on.
struct Portables {
    pub(super) scheduler: Option<Box<dyn RunningLink>>,
    pub(super) dql: Option<Box<dyn RunningLink>>,
    pub(super) alarm: Option<Box<dyn RunningLink>>,
}

impl Embed<'_> {
    /// The flow engine at `dataflows`.
    pub(super) async fn engine(
        &self,
        host: &Arc<FlowHost>,
    ) -> Result<LinkHandle<Engine>, LinkError> {
        let (cfg, ctl) = (self.cfg, self.ctl);
        // The engine trusts admin keys and the gateway's (user requests), never this site's
        // flow key: its own flow tokens do not command flows.
        let mut engine_keys = ctl.config().admin_keys.clone();
        engine_keys.extend(self.gateway.map(|g| g.verifying_key()));
        let mut lcfg = LinkConfig::new(cfg.site.clone(), wyrm_admin::control::FLOWS_LINK);
        lcfg.root = Some(format!("wy/{}/dataflows", cfg.site));
        lcfg.admin_keys = engine_keys.clone();
        // upstream sites at write (ADR 0018); deploys need config. Their keys are also known
        // with the scopes the links and storage give them: a request here is still only
        // within `dataflows`, but a deployer's rights (`auth`) on the flow's sources and
        // targets are kept as far as those sections trust the key (ADR 0033).
        // The flow keys of upstream sites with `allow_flow_config` (ADR 0075, amendment
        // 2026-12-21) at config on `dataflows` alone: they start, stop, reload and remove flows
        // here (the engine refuses them every other action), and they are never proof keys, so
        // no flow from above deploys a flow or gives one its rights.
        lcfg.limited_keys = [
            ctl.upstream_trust("dataflows"),
            ctl.upstream_trust("downstream"),
            ctl.upstream_trust("storage"),
            ctl.upstream_flow_trust("dataflows"),
            // an agent reads the flows of its own prefixes here, with the block catalog and
            // the check of a definition, nothing above `read` (ADR 0049, amendment 3); it is
            // no proof key
            ctl.agent_flow_keys(),
        ]
        .concat();
        wyrm_link_sdk::spawn::<Engine>(
            self.session.clone(),
            lcfg,
            EngineStart {
                host: host.clone(),
                admin_keys: engine_keys,
                // a target is a link's or storage's: trusted as they trust upstream keys
                proof_keys: [
                    ctl.upstream_trust("downstream"),
                    ctl.upstream_trust("storage"),
                ]
                .concat(),
            },
        )
        .await
    }

    /// The broker storage at `storage` (ADR 0017), on `store`.
    pub(super) async fn storage(
        &self,
        store: &Arc<wyrm_storage::Store>,
        flow_key: VerifyingKey,
    ) -> Result<LinkHandle<Storage>, LinkError> {
        let (cfg, ctl) = (self.cfg, self.ctl);
        // Storage (ADR 0017): the admin keys, users through the gateway and
        // flows at write, each only under `storage`; upstream sites at
        // write (ADR 0018) and their flows where this site allows them (ADR 0075); a link
        // with a grant under `storage` within it (ADR 0046; a grant change rebuilds the
        // router, and this with it).
        let root = format!("wy/{}/storage", cfg.site);
        let mut lcfg = LinkConfig::new(cfg.site.clone(), STORAGE_LINK);
        lcfg.root = Some(root.clone());
        lcfg.admin_keys = ctl.config().admin_keys.clone();
        // each key only for the subjects it signs: the engine for its flows, the gateway
        // for its users
        lcfg.limited_keys = std::iter::once((
            flow_key,
            wyrm_core::Perm::Write,
            wyrm_link_sdk::Subject::flows(),
        ))
        .chain(self.gateway.map(|g| {
            (
                g.verifying_key(),
                wyrm_core::Perm::Config,
                wyrm_link_sdk::Subject::users(),
            )
        }))
        .map(|(key, cap, subject)| wyrm_link_sdk::LimitedKey {
            key,
            cap,
            scopes: vec![root.clone()],
            subject,
        })
        .chain(ctl.upstream_trust("storage"))
        // the flow keys of upstream sites with `allow_flow_config`, at config (ADR 0075,
        // amendment 2026-12-21)
        .chain(ctl.upstream_flow_trust("storage"))
        .chain(ctl.requester_keys_under(&root))
        .collect();
        wyrm_link_sdk::spawn::<Storage>(
            self.session.clone(),
            lcfg,
            StorageStart {
                store: store.clone(),
                limits: Default::default(),
            },
        )
        .await
    }

    /// The scheduler (ADR 0022): trusted as every embedded link; it signs
    /// its writes with its own key, which links trust at write on
    /// `downstream` (made by the admin at attach; without it the broker
    /// runs without the scheduler, R22).
    pub(super) async fn scheduler(&self) -> Result<Box<dyn RunningLink>, LinkError> {
        let (cfg, ctl) = (self.cfg, self.ctl);
        let site_down = format!("wy/{}/downstream", cfg.site);
        match ctl.embedded_link_config(SCHEDULER_LINK, vec![(site_down, wyrm_core::Perm::Write)]) {
            Ok(lcfg) => {
                let mut params = BTreeMap::new();
                params.insert("default_tz".to_owned(), Value::Str(system_zone()));
                let pcfg = wyrm_link_portable::PortableConfig {
                    params,
                    store_mb: cfg.scheduler.store_mb,
                    ..wyrm_link_portable::PortableConfig::default()
                };
                #[cfg(feature = "scheduler")]
                let up = app::<wyrm_link_scheduler::Scheduler>(self.session, lcfg, pcfg).await;
                #[cfg(not(feature = "scheduler"))]
                let up = Ok(app_of_package("scheduler", self.session, lcfg, pcfg));
                up
            }
            Err(e) => Err(e),
        }
    }

    /// The DQL link (ADR 0025): as the scheduler. It reads this site's sections and the
    /// sections other sites let this one read (ADR 0018, D4), and writes only its sinks,
    /// signed with its own key, which links trust at write on `downstream`.
    pub(super) async fn dql(&self) -> Result<Box<dyn RunningLink>, LinkError> {
        let (cfg, ctl) = (self.cfg, self.ctl);
        match ctl.embedded_link_config(DQL_LINK, dql_grants(&cfg.site, &ctl.peers())) {
            Ok(lcfg) => {
                let pcfg = wyrm_link_portable::PortableConfig {
                    store_mb: cfg.dql.store_mb,
                    ..wyrm_link_portable::PortableConfig::default()
                };
                #[cfg(feature = "dql")]
                let up = app::<wyrm_link_dql::Dql>(self.session, lcfg, pcfg).await;
                #[cfg(not(feature = "dql"))]
                let up = Ok(app_of_package("dql", self.session, lcfg, pcfg));
                up
            }
            Err(e) => Err(e),
        }
    }

    /// The alarm link (ADR 0034): as the scheduler; it only reads, so its key is trusted
    /// by nobody.
    pub(super) async fn alarm(&self) -> Result<Box<dyn RunningLink>, LinkError> {
        let (cfg, ctl) = (self.cfg, self.ctl);
        match ctl.embedded_link_config(ALARM_LINK, alarm_grants(&cfg.site)) {
            Ok(lcfg) => {
                let mut params = BTreeMap::new();
                params.insert(
                    "retention_days".to_owned(),
                    Value::UInt(cfg.alarm.retention_days),
                );
                params.insert("max_records".to_owned(), Value::UInt(cfg.alarm.max_records));
                let pcfg = wyrm_link_portable::PortableConfig {
                    params,
                    store_mb: cfg.alarm.store_mb,
                    ..wyrm_link_portable::PortableConfig::default()
                };
                #[cfg(feature = "alarm")]
                let up = app::<wyrm_link_alarm::Alarm>(self.session, lcfg, pcfg).await;
                #[cfg(not(feature = "alarm"))]
                let up = Ok(app_of_package("alarm", self.session, lcfg, pcfg));
                up
            }
            Err(e) => Err(e),
        }
    }

    /// The scheduler, the DQL link and the alarm link, in this order, each one where its
    /// section switches it on. When one does not start, the ones started before it
    /// are stopped, last first, and its error is returned.
    async fn portables(&self) -> Result<Portables, Error> {
        let ctl = self.ctl;
        let scheduler = if ctl.scheduler_runs() {
            match self.scheduler().await {
                Ok(h) => Some(h),
                Err(e) => return Err(format!("scheduler: {e}").into()),
            }
        } else {
            None
        };
        let dql = if ctl.dql_runs() {
            match self.dql().await {
                Ok(h) => Some(h),
                Err(e) => {
                    if let Some(s) = scheduler {
                        s.stop().await;
                    }
                    return Err(format!("dql: {e}").into());
                }
            }
        } else {
            None
        };
        let alarm = if ctl.alarm_runs() {
            match self.alarm().await {
                Ok(h) => Some(h),
                Err(e) => {
                    if let Some(d) = dql {
                        d.stop().await;
                    }
                    if let Some(s) = scheduler {
                        s.stop().await;
                    }
                    return Err(format!("alarm: {e}").into());
                }
            }
        } else {
            None
        };
        Ok(Portables {
            scheduler,
            dql,
            alarm,
        })
    }
}

impl Broker {
    /// `without`: the peer endpoints whose port is in use, not listened on.
    pub async fn start(
        cfg: &Config,
        ctl: &Arc<Control>,
        flows: &Arc<FlowHost>,
        storage: &Arc<wyrm_storage::Store>,
        gateway: Option<&Arc<Gateway>>,
        without: &[String],
    ) -> Result<Self, Error> {
        let mut plugins = PluginsManager::static_plugins_only();
        plugins.declare_static_plugin::<StoragesPlugin, &str>("storage_manager", true);
        if cfg.rest.is_some() {
            plugins.declare_static_plugin::<RestPlugin, &str>("rest", true);
        }
        // issues the broker's certificates when due (key generation, fsync, the
        // process-wide issue lock): off the runtime's threads
        let zenoh_cfg = {
            let (mut cfg, ctl) = (cfg.clone(), Arc::clone(ctl));
            for ep in [&mut cfg.peers.listen, &mut cfg.peers.enroll] {
                ep.take_if(|ep| without.contains(ep));
            }
            tokio::task::spawn_blocking(move || cfg.zenoh_config(&ctl)).await??
        };
        let mut runtime = RuntimeBuilder::new(zenoh_cfg)
            .plugins_manager(plugins)
            .build()
            .await?;
        // Admin and embedded links come up before the listeners open, so the
        // first remote query already finds their queryables and tokens.
        // Every publisher (a declared one per point of each embedded link)
        // sends the router an interest in the subscribers of its key, and
        // Zenoh 1.10 checks each new subscriber against every interest of
        // every face: 10 000 points made 10 000 subscribers cost 10^8
        // checks. Publishers of this site share one interest; values go as
        // before (the router routes each put by its own tables, and a
        // publisher's matching status reads them too). docs/backlog.md §14.
        let site_all: zenoh::key_expr::OwnedKeyExpr = format!("wy/{}/**", cfg.site).try_into()?;
        let session = zenoh::session::init(runtime.clone().into())
            .aggregated_publishers(vec![site_all])
            .await?;
        // a big watch group follows its points on sessions of its own
        // (`wyrm_history::FOLLOWS_PER_SESSION`), and the gateway's streams go to sessions
        // of the gateway's own (`wyrm_gateway::pool::STREAMS_PER_SESSION`): a put by key
        // string checks every subscriber of its session (docs/backlog.md §14)
        let rt = runtime.clone();
        let opener: wyrm_history::SessionOpener = Arc::new(move || {
            let rt = rt.clone();
            Box::pin(async move { zenoh::session::init(rt.into()).await })
        });
        ctl.open_history_sessions_with(Some(opener.clone()));
        storages_ready(&session, cfg, ctl).await;
        let mut admin = ctl.attach(session.clone()).await?;
        if let Some(g) = gateway {
            // downstream sites may have changed at runtime (install, quarantine)
            g.set_downstream_sites(ctl.peers().reachable());
            g.set_upstream_sites(ctl.peers().upstream.clone());
            // which links are agents is the registry's word, never a link's own (ADR 0049)
            g.set_agent_links(
                ctl.registry()
                    .links
                    .values()
                    .filter(|l| l.driver == "agent")
                    .map(|l| l.id.clone())
                    .collect(),
            );
        }
        let embed = Embed {
            session: &session,
            cfg,
            ctl,
            gateway,
        };
        let flow_key = flows.verifying_key();
        let flows = match embed.engine(flows).await {
            Ok(h) => h,
            Err(e) => {
                admin.stop().await;
                return Err(format!("flow engine: {e}").into());
            }
        };
        let storage = match embed.storage(storage, flow_key).await {
            Ok(h) => h,
            Err(e) => {
                flows.stop().await;
                admin.stop().await;
                return Err(format!("storage: {e}").into());
            }
        };
        let portables = match embed.portables().await {
            Ok(p) => p,
            Err(e) => {
                storage.stop().await;
                flows.stop().await;
                admin.stop().await;
                return Err(e);
            }
        };
        let peers = rejoin::note(&runtime);
        runtime.start().await?;
        let of = Arc::clone(ctl);
        let sites = move || {
            let p = of.peers();
            p.upstream.into_iter().chain(p.downstream).collect()
        };
        let rejoin = peers.watch(session.clone(), sites, rejoin::PACE);
        // seed packages on the first start (ADR 0051 §1), once the link
        // endpoint listens
        admin.start_seed();
        // a site-CA certificate follows the host's addresses while the gateway serves
        let site_ca = cfg
            .gateway
            .as_ref()
            .filter(|g| g.tls == Some(GatewayTls::SiteCa))
            .map(|_| Arc::new(cfg.clone()));
        let gateway = gateway.map(|gw| {
            let (tx, rx) = oneshot::channel::<()>();
            let (gw, s, open) = (gw.clone(), session.clone(), opener.clone());
            let task = tokio::spawn(async move {
                let serve = gw.clone().serve_with_sessions(s, open, async {
                    let _ = rx.await;
                });
                let follow = async {
                    if let Some(cfg) = site_ca {
                        gateway_tls::watch(cfg, gw.clone(), gateway_tls::WATCH_EVERY).await;
                    }
                    std::future::pending::<()>().await;
                };
                // the watch ends with the serve (dropped), never the other way round
                let r = tokio::select! {
                    r = serve => r,
                    () = follow => Ok(()),
                };
                if let Err(e) = r {
                    tracing::error!("gateway: {e}");
                }
            });
            (tx, task)
        });
        Ok(Self {
            runtime,
            session,
            admin: Some(admin),
            flows: Some(flows),
            storage: Some(storage),
            scheduler: portables.scheduler,
            dql: portables.dql,
            alarm: portables.alarm,
            gateway,
            rejoin,
        })
    }

    /// In-process session on the router runtime (no ACL, no serialization).
    pub fn session(&self) -> &Session {
        &self.session
    }

    pub fn locators(&self) -> Vec<String> {
        self.runtime
            .get_locators()
            .iter()
            .map(|l| l.to_string())
            .collect()
    }

    /// Stop admin and embedded links, then close sessions before the runtime.
    pub async fn stop(mut self) -> Result<(), Error> {
        // no link is dialled again for a router that goes
        drop(self.rejoin);
        if let Some((tx, task)) = self.gateway.take() {
            let _ = tx.send(());
            let _ = task.await;
        }
        // first: they send requests to the other links
        if let Some(a) = self.alarm.take() {
            a.stop().await;
        }
        if let Some(d) = self.dql.take() {
            d.stop().await;
        }
        if let Some(s) = self.scheduler.take() {
            s.stop().await;
        }
        if let Some(f) = self.flows.take() {
            f.stop().await;
        }
        if let Some(s) = self.storage.take() {
            s.stop().await;
        }
        if let Some(a) = self.admin.take() {
            a.stop().await;
        }
        self.session.close().await?;
        wyrm_link_sdk::KeyIds::forget_closed();
        self.runtime.close().await?;
        close_left_transports(&self.runtime).await;
        Ok(())
    }
}

/// Closes of a runtime that still holds transports, after its own close.
const CLOSE_AGAIN: usize = 3;

/// Zenoh 1.10.2 closes a runtime's transports once: one whose handshake ends while the
/// runtime closes is put into the transport manager after that and stays. It holds its QUIC
/// endpoint, so the next runtime cannot bind the peer listener's port, and its peer (a
/// downstream broker) goes on holding a connection to a router that routes nothing and does
/// not dial again. The tasks that make transports have ended when a close returns, so
/// another close finds every transport left.
async fn close_left_transports(runtime: &Runtime) {
    for _ in 0..CLOSE_AGAIN {
        let rt = DynamicRuntime::from(runtime.clone());
        // the count blocks on Zenoh's own threads
        let left = tokio::task::spawn_blocking(move || rt.get_transports_blocking().len())
            .await
            .unwrap_or(0);
        if left == 0 {
            return;
        }
        tracing::warn!(
            left,
            "transports left in a closed router runtime: closed again"
        );
        let rt = runtime.clone();
        // a task of its own: a close of a runtime whose tables a Zenoh panic poisoned panics
        match tokio::spawn(async move { rt.close().await }).await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => tracing::warn!(error = %e, "the second close of the router runtime"),
            Err(e) => tracing::warn!(error = %e, "the second close of the router runtime ended"),
        }
    }
}

/// How long a start waits for the router's `~val` storages.
const STORAGES_WAIT: Duration = Duration::from_secs(10);

/// Wait until every `~val` storage of the router takes samples. Zenoh's storage manager
/// (1.10.2) starts each storage on a task of its own, and the admin puts a value when it
/// changes: one put before the storage's subscriber is there is in no storage, and a `get`
/// of it has no answer, until it changes again. A storage that is not there in time is
/// reported and the start goes on.
async fn storages_ready(session: &Session, cfg: &Config, ctl: &Control) {
    let external: Vec<String> = ctl
        .registry()
        .links
        .into_iter()
        .filter(|(_, l)| l.mode == Mode::External)
        .map(|(id, _)| id)
        .collect();
    let deadline = tokio::time::Instant::now() + STORAGES_WAIT;
    for (name, key) in config::val_storage_keys(&cfg.site, &external) {
        let Ok(probe) = session.declare_publisher(key).await else {
            continue;
        };
        loop {
            if matches!(probe.matching_status().await, Ok(m) if m.matching()) {
                break;
            }
            if tokio::time::Instant::now() >= deadline {
                tracing::warn!(storage = %name, "the router's storage takes no samples yet");
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}
