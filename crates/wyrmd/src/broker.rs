//! The services every broker runs in process: the flow engine, the broker
//! storage and the embedded apps (scheduler, DQL, alarm, uplink).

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
    pub(super) uplink: Option<Box<dyn RunningLink>>,
    pub(super) gateway: Option<(oneshot::Sender<()>, tokio::task::JoinHandle<()>)>,
}

/// One embedded portable app on its link, as something the broker can stop.
#[cfg(any(
    feature = "scheduler",
    feature = "dql",
    feature = "alarm",
    feature = "uplink"
))]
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

/// What the embedded alarm link may reach (ADR 0034): `read` on this site's `downstream`,
/// `dataflows` and `storage`. It writes nothing. Never `sys`, never other sites (D4 of ADR
/// 0025 left for later).
#[cfg(feature = "alarm")]
fn alarm_grants(site: &str) -> Vec<(String, wyrm_core::Perm)> {
    ["downstream", "dataflows", "storage"]
        .iter()
        .map(|s| (format!("wy/{site}/{s}"), wyrm_core::Perm::Read))
        .collect()
}

/// What the embedded uplink may reach (ADR 0035): `read` on this site's `downstream`,
/// `dataflows` and `storage` and on the sections of every downstream site this one reads (as
/// the DQL link), and `write` on this site's `downstream` for the commands of Home Assistant
/// upstreams (ADR 0070; each within its author's rights, checked by the link). Never `sys`.
#[cfg(feature = "uplink")]
pub(super) fn uplink_grants(
    site: &str,
    peers: &wyrm_admin::acl::Peers,
) -> Vec<(String, wyrm_core::Perm)> {
    // write first: a request token carries the first grant that covers its key
    dql_grants(site, peers)
        .into_iter()
        .map(|(k, p)| {
            if k == format!("wy/{site}/downstream") {
                (k, p)
            } else {
                (k, wyrm_core::Perm::Read)
            }
        })
        .collect()
}

/// The embedded uplink's params: the site and its own key (never sent), the allowlist as text
/// (an Add refuses a host it does not cover) and the definitions from `wyrmd.json5`.
#[cfg(feature = "uplink")]
pub(super) fn uplink_params(site: &str, section: &UplinkSection) -> Value {
    let mut m = BTreeMap::new();
    m.insert("site".to_owned(), Value::Str(site.to_owned()));
    m.insert(
        "own".to_owned(),
        Value::Str(format!("wy/{site}/downstream/{UPLINK_LINK}")),
    );
    m.insert("net".to_owned(), Value::Str(section.net.clone()));
    if !section.upstreams.is_empty() {
        m.insert(
            "upstreams".to_owned(),
            Value::Array(section.upstreams.iter().map(json_to_value).collect()),
        );
    }
    Value::Map(m)
}

/// What the embedded DQL link may reach (ADR 0025): `read` on this site's `downstream`,
/// `dataflows`, `storage` and `upstream` and on the sections of every downstream site this one
/// reads (ADR 0007, 0018; D4), `write` on this site's `downstream` for its sinks. Never `sys`.
#[cfg(any(feature = "dql", feature = "uplink"))]
pub(super) fn dql_grants(
    site: &str,
    peers: &wyrm_admin::acl::Peers,
) -> Vec<(String, wyrm_core::Perm)> {
    use wyrm_core::Perm;
    // write first: a request token carries the first grant that covers its key
    let mut g = vec![(format!("wy/{site}/downstream"), Perm::Write)];
    g.extend(
        ["dataflows", "storage", "upstream"]
            .iter()
            .map(|s| (format!("wy/{site}/{s}"), Perm::Read)),
    );
    let mut others: Vec<String> = peers.reachable();
    others.sort();
    others.dedup();
    for o in others.iter().filter(|o| *o != site) {
        for s in ["downstream", "dataflows", "storage"] {
            g.push((format!("wy/{o}/{s}"), Perm::Read));
        }
    }
    g
}

/// The zone of schedules added without one (ruling 3): the system's IANA
/// zone when the scheduler knows it, else UTC.
#[cfg(feature = "scheduler")]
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
    pub(super) uplink: Option<Box<dyn RunningLink>>,
}

impl Embed<'_> {
    /// The flow engine at `dataflows`.
    pub(super) async fn engine(
        &self,
        host: &Arc<FlowHost>,
    ) -> Result<LinkHandle<Engine>, LinkError> {
        let (cfg, ctl) = (self.cfg, self.ctl);
        // The engine trusts admin keys and the gateway's (user requests),
        // never the flow key: flow tokens do not command flows.
        let mut engine_keys = ctl.config().admin_keys.clone();
        engine_keys.extend(self.gateway.map(|g| g.verifying_key()));
        let mut lcfg = LinkConfig::new(cfg.site.clone(), wyrm_admin::control::FLOWS_LINK);
        lcfg.root = Some(format!("wy/{}/dataflows", cfg.site));
        lcfg.admin_keys = engine_keys.clone();
        // upstream sites at write (ADR 0018); deploys need config. Their keys are also known
        // with the scopes the links and storage give them: a request here is still only
        // within `dataflows`, but a deployer's rights (`auth`) on the flow's sources and
        // targets are kept as far as those sections trust the key (ADR 0033).
        lcfg.limited_keys = [
            ctl.upstream_trust("dataflows"),
            ctl.upstream_trust("downstream"),
            ctl.upstream_trust("storage"),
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
        // write (ADR 0018); a link with a grant under `storage` within it
        // (ADR 0046; a grant change rebuilds the router, and this with it).
        let root = format!("wy/{}/storage", cfg.site);
        let mut lcfg = LinkConfig::new(cfg.site.clone(), STORAGE_LINK);
        lcfg.root = Some(root.clone());
        lcfg.admin_keys = ctl.config().admin_keys.clone();
        lcfg.limited_keys = std::iter::once((flow_key, wyrm_core::Perm::Write))
            .chain(
                self.gateway
                    .map(|g| (g.verifying_key(), wyrm_core::Perm::Config)),
            )
            .map(|(key, cap)| wyrm_link_sdk::LimitedKey {
                key,
                cap,
                scopes: vec![root.clone()],
                subject: None,
            })
            .chain(ctl.upstream_trust("storage"))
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
    #[cfg(feature = "scheduler")]
    pub(super) async fn scheduler(&self) -> Result<Box<dyn RunningLink>, LinkError> {
        let (cfg, ctl) = (self.cfg, self.ctl);
        let site_down = format!("wy/{}/downstream", cfg.site);
        match ctl.embedded_link_config(SCHEDULER_LINK, vec![(site_down, wyrm_core::Perm::Write)]) {
            Ok(lcfg) => {
                let mut params = BTreeMap::new();
                params.insert("default_tz".to_owned(), Value::Str(system_zone()));
                let pcfg = wyrm_link_portable::PortableConfig {
                    params: Value::Map(params),
                    store_mb: cfg.scheduler.store_mb,
                    ..wyrm_link_portable::PortableConfig::default()
                };
                app::<wyrm_link_scheduler::Scheduler>(self.session, lcfg, pcfg).await
            }
            Err(e) => Err(e),
        }
    }

    /// The DQL link (ADR 0025): as the scheduler. It reads this site's sections and the
    /// sections other sites let this one read (ADR 0018, D4), and writes only its sinks,
    /// signed with its own key, which links trust at write on `downstream`.
    #[cfg(feature = "dql")]
    pub(super) async fn dql(&self) -> Result<Box<dyn RunningLink>, LinkError> {
        let (cfg, ctl) = (self.cfg, self.ctl);
        match ctl.embedded_link_config(DQL_LINK, dql_grants(&cfg.site, &ctl.peers())) {
            Ok(lcfg) => {
                let pcfg = wyrm_link_portable::PortableConfig {
                    store_mb: cfg.dql.store_mb,
                    ..wyrm_link_portable::PortableConfig::default()
                };
                app::<wyrm_link_dql::Dql>(self.session, lcfg, pcfg).await
            }
            Err(e) => Err(e),
        }
    }

    /// The alarm link (ADR 0034): as the scheduler; it only reads, so its key is trusted
    /// by nobody.
    #[cfg(feature = "alarm")]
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
                    params: Value::Map(params),
                    store_mb: cfg.alarm.store_mb,
                    ..wyrm_link_portable::PortableConfig::default()
                };
                app::<wyrm_link_alarm::Alarm>(self.session, lcfg, pcfg).await
            }
            Err(e) => Err(e),
        }
    }

    /// The uplink (ADR 0035): as the DQL link; it writes only the commands of Home Assistant
    /// upstreams (ADR 0070), signed with its own key; its network is `uplink.net`.
    #[cfg(feature = "uplink")]
    pub(super) async fn uplink(&self) -> Result<Box<dyn RunningLink>, LinkError> {
        let (cfg, ctl) = (self.cfg, self.ctl);
        match ctl.embedded_link_config(UPLINK_LINK, uplink_grants(&cfg.site, &ctl.peers())) {
            Ok(lcfg) => {
                let net = wyrm_link_api::net::NetPolicy::parse(&cfg.uplink.net)
                    .map_err(|e| format!("uplink.net: {e}"));
                match net {
                    Ok(net) => {
                        let pcfg = wyrm_link_portable::PortableConfig {
                            params: uplink_params(&cfg.site, &cfg.uplink),
                            net,
                            store_mb: cfg.uplink.store_mb,
                            call_ms: 5_000,
                            ..wyrm_link_portable::PortableConfig::default()
                        };
                        app::<wyrm_link_uplink::Uplink>(self.session, lcfg, pcfg).await
                    }
                    Err(e) => Err(LinkError::invalid_parameter(e)),
                }
            }
            Err(e) => Err(e),
        }
    }

    /// An embedded app this build was made without (ADR 0073): the daemon never switches it
    /// on, so this is only what a caller reads if it asks all the same.
    #[cfg(not(all(
        feature = "scheduler",
        feature = "dql",
        feature = "alarm",
        feature = "uplink"
    )))]
    fn not_built(name: &str) -> LinkError {
        LinkError::invalid_parameter(format!("{name}: not in this build of wyrmd"))
    }

    #[cfg(not(feature = "scheduler"))]
    pub(super) async fn scheduler(&self) -> Result<Box<dyn RunningLink>, LinkError> {
        Err(Self::not_built("scheduler"))
    }

    #[cfg(not(feature = "dql"))]
    pub(super) async fn dql(&self) -> Result<Box<dyn RunningLink>, LinkError> {
        Err(Self::not_built("dql"))
    }

    #[cfg(not(feature = "alarm"))]
    pub(super) async fn alarm(&self) -> Result<Box<dyn RunningLink>, LinkError> {
        Err(Self::not_built("alarm"))
    }

    #[cfg(not(feature = "uplink"))]
    pub(super) async fn uplink(&self) -> Result<Box<dyn RunningLink>, LinkError> {
        Err(Self::not_built("uplink"))
    }

    /// The scheduler, the DQL link, the alarm link and the uplink, in this order, each one
    /// where its section switches it on. When one does not start, the ones started before it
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
        let uplink = if ctl.uplink_runs() {
            match self.uplink().await {
                Ok(h) => Some(h),
                Err(e) => {
                    if let Some(a) = alarm {
                        a.stop().await;
                    }
                    if let Some(d) = dql {
                        d.stop().await;
                    }
                    if let Some(s) = scheduler {
                        s.stop().await;
                    }
                    return Err(format!("uplink: {e}").into());
                }
            }
        } else {
            None
        };
        Ok(Portables {
            scheduler,
            dql,
            alarm,
            uplink,
        })
    }
}

impl Broker {
    pub async fn start(
        cfg: &Config,
        ctl: &Arc<Control>,
        flows: &Arc<FlowHost>,
        storage: &Arc<wyrm_storage::Store>,
        gateway: Option<&Arc<Gateway>>,
    ) -> Result<Self, Error> {
        let mut plugins = PluginsManager::static_plugins_only();
        plugins.declare_static_plugin::<StoragesPlugin, &str>("storage_manager", true);
        if cfg.rest.is_some() {
            plugins.declare_static_plugin::<RestPlugin, &str>("rest", true);
        }
        // issues the broker's certificates when due (key generation, fsync, the
        // process-wide issue lock): off the runtime's threads
        let zenoh_cfg = {
            let (cfg, ctl) = (cfg.clone(), Arc::clone(ctl));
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
        // (`wyrm_history::FOLLOWS_PER_SESSION`, docs/backlog.md §14)
        let rt = runtime.clone();
        let opener: wyrm_history::SessionOpener = Arc::new(move || {
            let rt = rt.clone();
            Box::pin(async move { zenoh::session::init(rt.into()).await })
        });
        ctl.open_history_sessions_with(Some(opener));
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
        runtime.start().await?;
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
            let (gw, s) = (gw.clone(), session.clone());
            let task = tokio::spawn(async move {
                let serve = gw.clone().serve(s, async {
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
            uplink: portables.uplink,
            gateway,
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
        if let Some((tx, task)) = self.gateway.take() {
            let _ = tx.send(());
            let _ = task.await;
        }
        // first: they send requests to the other links
        if let Some(a) = self.alarm.take() {
            a.stop().await;
        }
        if let Some(u) = self.uplink.take() {
            u.stop().await;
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
        self.runtime.close().await?;
        Ok(())
    }
}
