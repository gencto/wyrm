//! `wyrmd.json5`: the config as read, shown with its secrets masked, and
//! turned into the Zenoh config of the router.

use super::*;

/// `wyrmd.json5`. Unknown fields are rejected.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub site: String,
    /// `prod` (default): loopback sessions are requesters only. `dev`:
    /// loopback may do everything (external mock binary, benchmarks).
    #[serde(default)]
    pub profile: Profile,
    #[serde(default = "default_data_dir")]
    pub data_dir: PathBuf,
    #[serde(default = "default_listen")]
    pub listen: Vec<String>,
    #[serde(default)]
    pub connect: Vec<String>,
    /// SANs of the broker certificate (for `tls/` listeners); `127.0.0.1` and what process
    /// links connect to are always among them.
    #[serde(default = "default_tls_names")]
    pub tls_names: Vec<String>,
    #[serde(default)]
    pub multicast_scouting: bool,
    /// Allow plaintext `tcp/udp/ws` endpoints off loopback (principle 6:
    /// TLS everywhere except loopback/UDS).
    #[serde(default)]
    pub insecure_plaintext: bool,
    /// Admin `ptok` public keys (32 bytes hex): active, then previous.
    #[serde(default)]
    pub admin_keys: Vec<String>,
    /// Certificate CNs of engineering tools with requester rights.
    #[serde(default)]
    pub operators: Vec<String>,
    /// Links started with the broker, by link id.
    #[serde(default)]
    pub links: BTreeMap<String, LinkSection>,
    /// Zenoh REST plugin listen address (`127.0.0.1:8000`). REST cannot
    /// carry a `ptok`, so `set`/`invoke` through it are denied.
    #[serde(default)]
    pub rest: Option<std::net::SocketAddr>,
    #[serde(default = "default_metrics_ms")]
    pub metrics_interval_ms: u64,
    #[serde(default = "default_restarts")]
    pub max_restarts: u32,
    /// Resource limits of process links (see `wyrm_link_sdk::limits`).
    #[serde(default)]
    pub link_limits: LinkLimits,
    /// What holds process links to their own files (ADR 0085).
    #[serde(default)]
    pub link_isolation: crate::isolation::LinkIsolationSection,
    /// The compiled code of WASM components, kept on disk (ADR 0086).
    #[serde(default)]
    pub wasm_cache: crate::code_cache::WasmCacheSection,
    /// WAL head anchors of the control-plane state and the audit journal,
    /// on another medium than `data_dir` (e.g. a separate mount): a WAL cut
    /// at the end or rolled back is refused at start.
    #[serde(default)]
    pub state_anchor_dir: Option<PathBuf>,
    /// `wyrmd init-anchors`: create the anchors from the current heads.
    #[serde(skip)]
    pub init_anchors: bool,
    /// Router-to-router links to other sites (iteration 4), QUIC + mTLS.
    #[serde(default)]
    pub peers: PeersSection,
    /// Link packages installed at runtime (ADR 0011).
    #[serde(default)]
    pub packages: PackagesSection,
    /// User gateway (HTTP + WebSocket, iteration 5). Off when absent.
    #[serde(default)]
    pub gateway: Option<GatewaySection>,
    /// The embedded scheduler at `wy/<site>/downstream/scheduler` (ADR 0022).
    #[serde(default)]
    pub scheduler: SchedulerSection,
    /// The embedded DQL link at `wy/<site>/downstream/dql` (ADR 0025).
    #[serde(default)]
    pub dql: DqlSection,
    /// The embedded alarm link at `wy/<site>/downstream/alarm` (ADR 0034).
    #[serde(default)]
    pub alarm: AlarmSection,
    /// A warm standby pair (ADR 0036): the other broker of this site. With
    /// it, `wyrmd` follows the other broker until it is away, then opens
    /// the daemon on the followed `data_dir`.
    #[serde(default)]
    pub standby: Option<standby::StandbySection>,
    /// Backups made from `sys/backups` and kept in `data_dir/backups`
    /// (ADR 0048).
    #[serde(default)]
    pub backups: BackupsSection,
    /// The broker's own update (ADR 0048 §2): off by default.
    #[serde(default)]
    pub updates: update::UpdatesSection,
    /// The file this configuration was read from (set by `wyrmd`): the
    /// `config` section of a backup copies it.
    #[serde(skip)]
    pub config_file: Option<PathBuf>,
}

/// The text fields of `wyrmd.json5` that the `config` section of a backup
/// shows (ADR 0048 §3.2), by key path (`*`: any one key): the ones known to
/// hold no secret. Every other text of the file is masked
/// (`wyrm_admin::secrets::mask_config`), so a field that is not here, or a
/// section this list does not know, is never in a backup in clear. A new
/// text field of [`Config`] goes here or into [`CONFIG_MASKED`]: the test
/// `every_text_field_of_the_config_is_shown_or_masked_on_purpose` fails
/// until it is in one of them.
pub(super) const CONFIG_SHOWN: &[&str] = &[
    "site",
    "profile",
    "data_dir",
    "listen",
    "connect",
    "tls_names",
    // public keys
    "admin_keys",
    "operators",
    "rest",
    "state_anchor_dir",
    "links.*.driver",
    "links.*.mode",
    // directories, no secret
    "link_isolation.mode",
    "link_isolation.extra",
    "link_isolation.extra.*",
    "peers.listen",
    "peers.enroll",
    "peers.upstream.site",
    "peers.upstream.endpoint",
    "peers.upstream.ca",
    "peers.upstream.cert",
    "peers.downstream.site",
    "peers.downstream.via",
    "packages.repository",
    "packages.seed_dir",
    "gateway.listen",
    "gateway.tls",
    "gateway.tls_cert",
    "gateway.admin_user",
    "gateway.setup_file",
    "gateway.mcp.public_url",
    "gateway.mcp.redirect_uris",
    "gateway.tls_ca",
    "gateway.tunnel.listen",
    "gateway.tunnel.hostname",
    "gateway.tunnel.access.team_url",
    "gateway.tunnel.access.audiences",
    "gateway.devices.step_up",
    "gateway.devices.origins",
    "gateway.announce.interfaces",
    "gateway.announce.pair",
    // company sign-in (ADR 0060): secrets are files, only their paths are here
    "gateway.public_url",
    "gateway.sign_in.local",
    "gateway.sign_in.methods.id",
    "gateway.sign_in.methods.kind",
    "gateway.sign_in.methods.label",
    "gateway.sign_in.methods.ca_file",
    "gateway.sign_in.methods.issuer",
    "gateway.sign_in.methods.client_id",
    "gateway.sign_in.methods.client_secret_file",
    "gateway.sign_in.methods.scopes",
    "gateway.sign_in.methods.name_claim",
    "gateway.sign_in.methods.groups_claim",
    "gateway.sign_in.methods.urls",
    "gateway.sign_in.methods.tls",
    "gateway.sign_in.methods.bind_dn",
    "gateway.sign_in.methods.bind_password_file",
    "gateway.sign_in.methods.user_base",
    "gateway.sign_in.methods.user_filter",
    "gateway.sign_in.methods.groups",
    "gateway.sign_in.methods.group_base",
    "gateway.sign_in.methods.role_map.group",
    "gateway.sign_in.methods.role_map.role",
    // the attribute mapping (ADR 0061): claim and attribute names, never a value
    "gateway.sign_in.methods.attributes_from",
    "gateway.sign_in.methods.picture_hosts",
    "gateway.sign_in.methods.attributes.name",
    "gateway.sign_in.methods.attributes.from",
    "gateway.sign_in.methods.attributes.kind",
    "gateway.sign_in.methods.attributes.field",
    "gateway.sign_in.methods.attributes.transform",
    "standby.peer",
    "standby.witness",
    "standby.arbiter",
    // the release keys are public keys
    "updates.mode",
    "updates.channel",
    "updates.keys",
    "backups.send_links",
    "backups.send_links.link",
    "backups.send_links.folder",
];

/// The text fields of `wyrmd.json5` that are masked on purpose: where a
/// private key is (a path, and a name that says secret), and what a link
/// is given (a free map: any text may be a secret).
/// Masked is the default; this list is what the test checks a choice by.
#[cfg(test)]
pub(super) const CONFIG_MASKED: &[&str] =
    &["gateway.tls_key", "peers.upstream.key", "links.*.params"];

/// The configuration file `path` as JSON, for the `config` section of a
/// backup: masked by default, [`CONFIG_SHOWN`] in clear. `None` when it
/// cannot be read.
pub(super) fn masked_config(path: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut v: serde_json::Value = json5::from_str(&text).ok()?;
    wyrm_admin::secrets::mask_config(&mut v, CONFIG_SHOWN);
    serde_json::to_string_pretty(&v).ok()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    #[default]
    Prod,
    Dev,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkSection {
    pub driver: String,
    /// By name; `None`: embedded. Another name refuses the file.
    #[serde(default, with = "wyrm_core::named::serde_opt")]
    pub mode: Option<Mode>,
    #[serde(default)]
    pub params: serde_json::Value,
}

/// Loopback ports for process links where `listen` has no `tls/` endpoint: below the ports a
/// system gives to outgoing connections, so one stays free between two routers.
const LINK_PORTS: std::ops::Range<u16> = 17447..27447;

fn default_listen() -> Vec<String> {
    vec!["tcp/127.0.0.1:7447".into()]
}

fn default_data_dir() -> PathBuf {
    "./data".into()
}

fn default_tls_names() -> Vec<String> {
    vec!["127.0.0.1".into(), "localhost".into()]
}

fn default_metrics_ms() -> u64 {
    10_000
}

fn default_restarts() -> u32 {
    10
}

/// `link_limits` in `wyrmd.json5`; 0 = no limit. Core dumps are always off.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkLimits {
    /// Heap and private mappings per link process (Linux only).
    #[serde(default = "default_link_memory_mb")]
    pub memory_mb: u64,
    #[serde(default = "default_link_open_files")]
    pub open_files: u64,
}

impl Default for LinkLimits {
    fn default() -> Self {
        Self {
            memory_mb: default_link_memory_mb(),
            open_files: default_link_open_files(),
        }
    }
}

fn default_link_memory_mb() -> u64 {
    1024
}

fn default_link_open_files() -> u64 {
    4096
}

/// Egress downsampling of `~val` towards peer brokers (`quic/`): one rule,
/// and so one budget of `hz` samples/s, per link. Zenoh keeps one timer
/// per rule and picks one matching rule per key, so the rules must not
/// overlap; keys of a link not in the registry (`dev` profile only) are not
/// limited. The router is rebuilt when links change (ADR 0006).
pub fn upstream_downsampling(site: &str, links: &[String], hz: f64) -> Option<serde_json::Value> {
    let rules: Vec<serde_json::Value> = links
        .iter()
        .map(|l| serde_json::json!({ "key_expr": format!("wy/{site}/downstream/{l}/**/~val"), "freq": hz }))
        .collect();
    (!rules.is_empty()).then(|| {
        serde_json::json!([{
            "id": "upstream-val",
            "link_protocols": ["quic"],
            "flows": ["egress"],
            "messages": ["put"],
            "rules": rules,
        }])
    })
}

/// JSON (from json5) → wire `Value`. Integral numbers stay integers.
pub fn json_to_value(j: &serde_json::Value) -> Value {
    match j {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(b) => Value::Bool(*b),
        serde_json::Value::Number(n) => {
            if let Some(u) = n.as_u64() {
                Value::UInt(u)
            } else if let Some(i) = n.as_i64() {
                Value::Int(i)
            } else {
                Value::Float(n.as_f64().unwrap_or(f64::NAN))
            }
        }
        serde_json::Value::String(s) => Value::Str(s.clone()),
        serde_json::Value::Array(a) => Value::Array(a.iter().map(json_to_value).collect()),
        serde_json::Value::Object(o) => Value::Map(
            o.iter()
                .map(|(k, v)| (k.clone(), json_to_value(v)))
                .collect(),
        ),
    }
}

pub(super) fn json<T: serde::Serialize>(v: &T) -> Result<String, serde_json::Error> {
    serde_json::to_string(v)
}

impl Config {
    pub fn from_json5(text: &str) -> Result<Self, Error> {
        let cfg: Config = json5::from_str(text).map_err(|e| format!("wyrmd.json5: {e}"))?;
        wyrm_core::keyspace::validate_segment(&cfg.site).map_err(|e| format!("site: {e}"))?;
        cfg.backups.checked_send_links()?;
        cfg.updates.validate()?;
        cfg.link_isolation.validate()?;
        cfg.wasm_cache.validate()?;
        // `downstream/<d>` is the broker node of downstream site d (ADR 0007).
        for d in &cfg.peers.downstream {
            if cfg.links.contains_key(&d.site) {
                return Err(format!("links.{}: the name of a downstream site", d.site).into());
            }
            // `downstream/scheduler`, `downstream/dql` and `downstream/alarm` are built-in
            // links (ADR 0022, 0025, 0034)
            if [SCHEDULER_LINK, DQL_LINK, ALARM_LINK].contains(&d.site.as_str()) {
                return Err(
                    format!("peers.downstream {}: the id belongs to the broker", d.site).into(),
                );
            }
        }
        for (name, mb) in [
            ("scheduler", cfg.scheduler.store_mb),
            ("dql", cfg.dql.store_mb),
            ("alarm", cfg.alarm.store_mb),
        ] {
            if !(1..=wyrm_link_portable::MAX_STORE_MB).contains(&mb) {
                return Err(format!(
                    "{name}.store_mb {mb}: expected 1 to {}",
                    wyrm_link_portable::MAX_STORE_MB
                )
                .into());
            }
        }
        if let Some(addr) = cfg.rest {
            // The REST plugin runs inside the router: the ACL never sees its
            // requests, so it could put into `downstream/**` and `sys/**`.
            if cfg.profile != Profile::Dev {
                return Err(format!(
                    "rest {addr}: the REST plugin bypasses the ACL; only in profile dev"
                )
                .into());
            }
            if !addr.ip().is_loopback() && !cfg.insecure_plaintext {
                return Err(format!(
                    "rest {addr}: HTTP without auth off loopback (set insecure_plaintext: true to allow)"
                )
                .into());
            }
        }
        for ep in cfg.listen.iter().chain(&cfg.connect) {
            if plaintext_off_loopback(ep) {
                if !cfg.insecure_plaintext {
                    return Err(format!(
                        "{ep}: plaintext endpoint off loopback; use tls/quic or a loopback/unixsock endpoint \
                         (or set insecure_plaintext: true)"
                    )
                    .into());
                }
                tracing::warn!(endpoint = %ep, "plaintext endpoint off loopback (insecure_plaintext)");
            }
        }
        cfg.peers.validate(&cfg.site)?;
        if let Some(s) = &cfg.standby {
            s.validate(cfg.peers.listen.is_some())?;
        }
        if let Some(a) = &cfg.state_anchor_dir {
            if a.starts_with(&cfg.data_dir) {
                return Err(format!(
                    "state_anchor_dir {}: must be outside data_dir (another medium)",
                    a.display()
                )
                .into());
            }
        }
        if let Some(g) = &cfg.gateway {
            match (&g.tls_cert, &g.tls_key, g.tls) {
                (None, None, Some(GatewayTls::SiteCa)) => {}
                (_, _, Some(GatewayTls::SiteCa)) => {
                    return Err(r#"gateway: tls "site_ca" excludes tls_cert and tls_key"#.into())
                }
                (Some(_), Some(_), None) => {}
                (None, None, None) if g.listen.ip().is_loopback() => {}
                (None, None, None) => {
                    return Err(format!(
                        "gateway {}: TLS (tls_cert, tls_key) is required off loopback",
                        g.listen
                    )
                    .into())
                }
                _ => return Err("gateway: set both tls_cert and tls_key".into()),
            }
            if let Some(d) = &g.devices {
                d.policy()?;
            }
            if let Some(t) = &g.tunnel {
                let t = t.config()?;
                if g.mcp.is_none() && t.access.is_some_and(|a| a.mcp_without_access) {
                    return Err(
                        "gateway.tunnel.access.mcp_without_access: needs gateway.mcp".into(),
                    );
                }
            }
        }
        for id in cfg.links.keys() {
            wyrm_core::keyspace::validate_segment(id).map_err(|e| format!("links.{id}: {e}"))?;
            // ids of the broker's own links (ADR 0017, 0022, 0025, 0034)
            if [STORAGE_LINK, SCHEDULER_LINK, DQL_LINK, ALARM_LINK].contains(&id.as_str()) {
                return Err(format!("links.{id}: the id belongs to the broker").into());
            }
        }
        Ok(cfg)
    }

    pub fn admin_keys(&self) -> Result<Vec<VerifyingKey>, Error> {
        self.admin_keys
            .iter()
            .map(|k| {
                let bytes: [u8; 32] = hex::decode(k)?
                    .try_into()
                    .map_err(|_| "admin key must be 32 bytes")?;
                Ok(VerifyingKey::from_bytes(&bytes)?)
            })
            .collect()
    }

    /// Broker certificates are needed for `tls/`/`quic/` listeners and peers.
    fn has_tls(&self) -> bool {
        !self.peers.is_empty()
            || self
                .listen
                .iter()
                .any(|e| e.starts_with("tls/") || e.starts_with("quic/"))
    }

    /// Endpoint for process links: the first `tls/` listener, on loopback. Not one with a
    /// certificate of its own (`#listen_certificate…`): a link trusts the site CA alone, whose
    /// certificate every other listener has.
    pub fn link_endpoint(&self) -> Option<String> {
        let own = |e: &str| {
            e.split_once('#')
                .is_some_and(|(_, c)| c.contains("listen_certificate"))
        };
        let ep = self
            .listen
            .iter()
            .find(|e| e.starts_with("tls/") && !own(e))?;
        Some(
            ep.replace("/0.0.0.0:", "/127.0.0.1:")
                .replace("/[::]:", "/127.0.0.1:"),
        )
    }

    /// Process links connect to a `tls/` listener. A config without one for them
    /// ([`Config::link_endpoint`]) gets it on loopback,
    /// on a free port of [`LINK_PORTS`], for as long as the broker runs (ADR 0083).
    /// With none free the config stays as it is: such links do not start and say so.
    pub(super) fn listen_for_links(&mut self) {
        if self.link_endpoint().is_some() {
            return;
        }
        // from a random one, so brokers of one host that start together do not meet
        let mut at = [0u8; 2];
        if let Err(e) = wyrm_core::rand::fill(&mut at) {
            tracing::debug!("no random port to start from: {e}");
        }
        let n = LINK_PORTS.len();
        let from = usize::from(u16::from_le_bytes(at)) % n;
        let free = LINK_PORTS.cycle().skip(from).take(n).find(|p| {
            // of the listeners of this very config, too
            let taken = format!(":{p}");
            !self
                .listen
                .iter()
                .filter_map(|e| e.split(['?', '#']).next())
                .any(|e| e.ends_with(&taken))
                && std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, *p)).is_ok()
        });
        match free {
            Some(p) => self.listen.push(format!("tls/127.0.0.1:{p}")),
            None => tracing::warn!("no free port for process links: add a tls/ listener"),
        }
    }

    /// The apps of the broker's own that are switched on and run from their packages: this
    /// build does not have them compiled in.
    pub(super) fn package_apps(&self) -> Vec<&'static str> {
        let on = |app: &&str| match *app {
            "scheduler" => self.scheduler.enabled,
            "dql" => self.dql.enabled,
            _ => self.alarm.enabled,
        };
        Self::unbuilt_apps().into_iter().filter(on).collect()
    }

    /// Every app of the broker's own that this build runs from its package.
    pub(super) fn unbuilt_apps() -> Vec<&'static str> {
        [
            ("scheduler", cfg!(feature = "scheduler")),
            ("dql", cfg!(feature = "dql")),
            ("alarm", cfg!(feature = "alarm")),
        ]
        .into_iter()
        .filter_map(|(name, built_in)| (!built_in).then_some(name))
        .collect()
    }

    pub(super) fn config_links(&self) -> Vec<ConfigLink> {
        self.links
            .iter()
            .map(|(id, l)| ConfigLink {
                id: id.clone(),
                driver: l.driver.clone(),
                mode: l.mode.unwrap_or(Mode::Embedded),
                params: match &l.params {
                    serde_json::Value::Null => Value::Map(Default::default()),
                    p => json_to_value(p),
                },
            })
            .collect()
    }

    /// The router config, built in code (never from a user zenoh file).
    pub(super) fn zenoh_config(&self, ctl: &Control) -> Result<zenoh::Config, Error> {
        let mut c = zenoh::Config::default();
        c.insert_json5("mode", r#""router""#)?;
        // The QUIC broker listener trusts our own CA, as the others do
        // (ADR 0015): downstream brokers hold certificates from it. It opens
        // whenever it is configured, so an unknown broker reaches quarantine.
        let mut listen = self.listen.clone();
        listen.extend(self.peers.listen.clone());
        // Server-auth TLS only: a downstream broker without a certificate
        // yet asks for one there (the ACL lets it reach one key).
        if let Some(ep) = &self.peers.enroll {
            listen.push(format!("{ep}#enable_mtls=false"));
        }
        // An upstream site's CA and the certificate it issued for us, on
        // its endpoint alone; certificate and key always together, as files
        // (Zenoh logs endpoint strings).
        let mut connect = self.connect.clone();
        for u in ctl.upstream_endpoints() {
            connect.push(format!(
                "{}#root_ca_certificate_file={};connect_certificate_file={};connect_private_key_file={}",
                u.endpoint,
                u.ca.display(),
                u.cert.display(),
                u.key.display()
            ));
        }
        let listen: Vec<String> = listen.iter().map(|e| single_stream(e)).collect();
        let connect: Vec<String> = connect.iter().map(|e| single_stream(e)).collect();
        c.insert_json5("listen/endpoints", &json(&listen)?)?;
        c.insert_json5("connect/endpoints", &json(&connect)?)?;
        if let Some(hz) = self.peers.upstream_val_hz {
            let links: Vec<String> = ctl.registry().links.into_keys().collect();
            if let Some(d) = upstream_downsampling(&self.site, &links, hz) {
                c.insert_json5("downsampling", &d.to_string())?;
            }
        }
        c.insert_json5(
            "scouting/multicast/enabled",
            &json(&self.multicast_scouting)?,
        )?;
        // Storages require timestamps.
        c.insert_json5(
            "timestamping/enabled",
            r#"{ router: true, peer: true, client: true }"#,
        )?;
        // `~val` only, in memory: the broker keeps its own state with
        // wyrm-state (ADR 0029, decision 4); rocksdb is a dynamic `.so`.
        // Only for the values no SDK host answers itself (ADR 0054).
        let external: Vec<String> = ctl
            .registry()
            .links
            .into_iter()
            .filter(|(_, l)| l.mode == Mode::External)
            .map(|(id, _)| id)
            .collect();
        c.insert_json5(
            "plugins/storage_manager",
            &val_storages(&self.site, &external),
        )?;
        if let Some(addr) = self.rest {
            c.insert_json5("plugins/rest", &format!(r#"{{ http_port: "{addr}" }}"#))?;
        }
        ctl.configure_zenoh(&mut c, self.has_tls() || ctl.has_peers())?;
        Ok(c)
    }
}

/// A `quic/` endpoint on one QUIC stream (`?multistream=0`). With Zenoh 1.10's default
/// (`auto`) each priority has a stream of its own, and the order between them is lost: a
/// request (`DataHigh`) can reach the peer before the declaration (`Control`) of the key
/// expression it names, sent just before it (a `list` across a peer: the subscriber's key
/// first, then the query on its prefix). The peer cannot resolve that scope and drops the
/// request (its ACL interceptor does), and the query ends with no reply. One stream keeps the order, as TCP does; the
/// transmit queues still send by priority, so what is given up is only that a lost packet
/// holds up every priority, as on TCP. Either end that offers only one stream decides it
/// (ALPN), so a peer of an older broker agrees. Other endpoints, and one with metadata of its
/// own, are left as they are.
pub fn single_stream(endpoint: &str) -> String {
    let (addr, conf) = match endpoint.split_once('#') {
        Some((a, c)) => (a, Some(c)),
        None => (endpoint, None),
    };
    if !addr.starts_with("quic/") || addr.contains('?') {
        return endpoint.to_owned();
    }
    match conf {
        Some(c) => format!("{addr}?multistream=0#{c}"),
        None => format!("{addr}?multistream=0"),
    }
}

/// The `~val` storages of the router (ADR 0054). Every SDK host answers a `get` of its own
/// values from the last one it put (`LinkConfig::answer_val`), so a storage that took every
/// sample of every link would only cost (on a Raspberry Pi 4 it took 108 % of a core at
/// 50 000 samples/s). It stays for the values a raw put makes, which nothing else holds:
/// the broker's `sys` (the admin's values and the overlays), each flow's own state
/// (`dataflows/<id>/~val`, not its nodes) and each external link (a responder of spec 05
/// need not answer `~val`).
pub(crate) fn val_storages(site: &str, external: &[String]) -> String {
    let storages: serde_json::Map<String, serde_json::Value> = val_storage_keys(site, external)
        .into_iter()
        .map(|(name, key_expr)| {
            (
                name,
                serde_json::json!({ "key_expr": key_expr, "volume": "memory" }),
            )
        })
        .collect();
    serde_json::json!({ "storages": storages }).to_string()
}

/// Each storage of [`val_storages`]: its name and its key expression.
pub(crate) fn val_storage_keys(site: &str, external: &[String]) -> Vec<(String, String)> {
    let mut keys = vec![
        ("sys".to_owned(), format!("wy/{site}/sys/**/~val")),
        ("flows".to_owned(), format!("wy/{site}/dataflows/*/~val")),
    ];
    for (i, id) in external.iter().enumerate() {
        keys.push((
            format!("ext{i}"),
            format!("wy/{site}/downstream/{id}/**/~val"),
        ));
    }
    keys
}
