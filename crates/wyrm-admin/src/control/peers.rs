//! Peer brokers: their config, certificates, routes and the `sys/upstream`
//! and `downstream/<d>` nodes.

use super::*;

wyrm_core::name_enum! {
    /// The files of a runtime upstream site in `data_dir/pki/peers`, by what follows
    /// `<site>.`: its CA, and our certificate from it with its key.
    pub(super) enum PeerFile as "peer file" without codec {
        Ca => "pem",
        Cert => "cert.pem",
        Key => "key",
    }
}

/// `(path, peer site)` reference nodes of one peer link.
type PeerNodes = Vec<(String, String)>;

/// Router-to-router setup from `wyrmd.json5` (iteration 4, ADR 0015): peer
/// sites and how to reach each upstream site. Peers added at runtime live in
/// the registry.
#[derive(Debug, Clone, Default)]
pub struct PeerConfig {
    pub peers: acl::Peers,
    pub upstream: Vec<UpstreamConf>,
    /// `peers.listen` is set: downstream sites can connect.
    pub listen: bool,
    /// Its port: a link whose local end has it came in on that listener.
    pub listen_port: Option<u16>,
    /// `peers.enroll` is set: the enrollment listener without client
    /// certificates is open (ADR 0015).
    pub enroll: bool,
}

/// How to reach one upstream site: its QUIC endpoint, its CA, and the
/// certificate it issued for this broker (`broker:<site>`) with its key.
#[derive(Debug, Clone)]
pub struct UpstreamConf {
    pub site: String,
    pub endpoint: String,
    pub ca: PathBuf,
    pub cert: PathBuf,
    pub key: PathBuf,
    /// Its users may run `config` actions on our site: `sys`, links,
    /// flows, storage (ADR 0018).
    pub allow_config: bool,
    /// Its dataflows may run `config` actions on our `sys` and `downstream` (ADR 0075); in
    /// force only with `allow_config`.
    pub allow_flow_config: bool,
}

/// Largest accepted CA certificate (PEM).
pub(super) const MAX_CA_PEM: usize = 16 * 1024;

/// The certificate `pki` issues for downstream site `site` (ADR 0015):
/// `<data_dir>/peers/<site>/broker.{pem,key}`, kept once issued.
pub fn broker_cert_in(pki: &Pki, data_dir: &Path, site: &str) -> Result<CertFiles, Error> {
    let dir = data_dir.join("peers").join(site);
    pki.issue(
        &crate::registry::broker_cn(site),
        &[],
        false,
        &dir,
        "broker",
    )
}

/// The secret-store entry of a runtime upstream site: our private key for
/// the certificate it issued (never a link id: those have no `:`).
pub(super) fn peer_secret(site: &str) -> String {
    format!("peer:{site}")
}

/// `via` given as a list or as `a, b` text.
/// The site names of a `Via` field: `plant, cell`.
pub(super) fn via_names(text: &str) -> Vec<String> {
    text.split([',', ' '])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The host of `quic/<host>:<port>` (`[v6]` kept).
pub(super) fn host_of(endpoint: &str) -> Option<&str> {
    let addr = endpoint.strip_prefix("quic/")?;
    Some(addr.rsplit_once(':')?.0)
}

/// `peers` without the sites `config` already names (either direction).
pub(super) fn unshadowed(
    config: &acl::Peers,
    peers: impl Iterator<Item = PeerDef>,
) -> Vec<PeerDef> {
    let named = |s: &str| {
        config
            .upstream
            .iter()
            .chain(&config.downstream)
            .any(|x| x == s)
    };
    peers.filter(|d| !named(&d.site)).collect()
}

/// One CA certificate in PEM: parsed, with the CA basic constraint.
pub(super) fn check_ca_pem(pem: &str) -> Result<(), CaPemError> {
    if pem.len() > MAX_CA_PEM {
        return Err(CaPemError::TooLarge);
    }
    let (rest, block) =
        x509_parser::pem::parse_x509_pem(pem.trim().as_bytes()).map_err(CaPemError::Pem)?;
    if block.label != "CERTIFICATE" || !rest.iter().all(u8::is_ascii_whitespace) {
        return Err(CaPemError::NotOne);
    }
    let cert = block.parse_x509().map_err(CaPemError::Parse)?;
    if !cert.is_ca() {
        return Err(CaPemError::NotCa);
    }
    Ok(())
}

/// The certificate an upstream site sent: for `broker:<own site>` and for
/// our key (SHA-256 of its public key).
pub(super) fn check_issued_cert(pem: &str, own: &str, key_sha256: &str) -> Result<(), EnrollError> {
    let (_, block) =
        x509_parser::pem::parse_x509_pem(pem.trim().as_bytes()).map_err(EnrollError::CertPem)?;
    let cert = block.parse_x509().map_err(EnrollError::CertParse)?;
    let want = crate::registry::broker_cn(own);
    let cn = cert
        .subject()
        .iter_common_name()
        .next()
        .and_then(|a| a.as_str().ok());
    if cn != Some(want.as_str()) {
        return Err(EnrollError::CertFor(cn.unwrap_or("?").to_owned()));
    }
    if wyrm_core::hex::sha256_hex(cert.public_key().raw) != key_sha256 {
        return Err(EnrollError::CertKey);
    }
    Ok(())
}

/// `<CN>, valid until <date>` of a PEM certificate, for people.
pub(super) fn cert_summary(pem: &str) -> String {
    let parsed = x509_parser::pem::parse_x509_pem(pem.trim().as_bytes()).ok();
    let Some(cert) = parsed.as_ref().and_then(|(_, b)| b.parse_x509().ok()) else {
        return "unreadable".into();
    };
    let cn = cert
        .subject()
        .iter_common_name()
        .next()
        .and_then(|a| a.as_str().ok())
        .unwrap_or("?");
    format!(
        "{cn}, valid until {}",
        cert.validity().not_after.to_datetime().date()
    )
}

/// `sys/upstream`: the brokers this one connects to, as DSA's
/// `/sys/upstream` (ADR 0015). Downstream brokers have no section here: they
/// add us themselves and come in through a token, `allow_all_links` or
/// quarantine. Peers from `wyrmd.json5` are shown read-only.
pub(super) async fn declare_peers(ctx: &LinkCtx, ctl: &Control) -> wyrm_link_sdk::Result<()> {
    declare_upstream_node(ctx, ctl).await?;
    ctx.declare_action(
        "upstream",
        "add",
        AddUpstream::action()
            .display("Add upstream connection")
            .group(GROUP_NEW)
            .level(Perm::Config),
    )
    .await?;

    for u in &ctl.config_peers().upstream {
        let pem = |p: &PathBuf| std::fs::read_to_string(p).unwrap_or_default();
        let shown = Upstream {
            site: &u.site,
            url: &u.endpoint,
            ca_pem: &pem(&u.ca),
            cert_pem: &pem(&u.cert),
            key_sha256: "",
            enabled: true,
            allow_config: u.allow_config,
            allow_flow_config: u.allow_flow_config,
        };
        declare_upstream(ctx, &shown, false).await?;
    }
    for d in &ctl.runtime_peers() {
        if d.dir == PeerDir::Upstream {
            declare_upstream(ctx, &Upstream::of(d), true).await?;
        }
    }
    Ok(())
}

/// `sys/upstream` with `attr.outputs` (ADR 0056): the brokers above are its
/// children; the links whose data leaves the site are the rows of the attribute.
/// Declared again whenever `sys/links` is (a link, a package or the index changed);
/// the node's actions stay.
pub(super) async fn declare_upstream_node(
    ctx: &LinkCtx,
    ctl: &Control,
) -> wyrm_link_sdk::Result<()> {
    let reg = ctl.registry();
    let links: Vec<crate::official::Output<'_>> = reg
        .links
        .values()
        .map(|d| crate::official::Output {
            link: &d.id,
            driver: &d.driver,
        })
        .collect();
    let repo = ctl.repo_entries();
    let outputs = crate::official::outputs(&links, &repo);
    ctx.declare_node("upstream", NodeMeta::folder().attr("outputs", outputs))
        .await?;
    // the choices follow the drivers and the index
    let drivers: Vec<String> = ctl
        .host
        .drivers()
        .into_iter()
        .filter(|d| crate::official::direction_of(d, &repo).is_output())
        .map(str::to_owned)
        .collect();
    let packages: Vec<String> = repo
        .iter()
        .filter(|e| wyrm_link_sdk::official::Direction::of(e.category.as_ref()).is_output())
        .map(|e| e.name.clone())
        .collect();
    ctx.declare_action(
        "upstream",
        "add_output",
        AddOutput::action()
            .display("Add output")
            .group(GROUP_NEW)
            .shown("driver", |p| p.choices(drivers))
            .shown("package", |p| p.choices(packages))
            .result(ActionResult::Type(TypeCode::Map))
            .level(Perm::Config),
    )
    .await?;
    Ok(())
}

pub(super) fn origin(runtime: bool) -> &'static str {
    if runtime {
        "runtime"
    } else {
        "config"
    }
}

/// What `sys/upstream/<site>` shows of one upstream site.
pub(super) struct Upstream<'a> {
    pub(super) site: &'a str,
    /// Its enrollment endpoint (added at runtime) or its peer endpoint.
    pub(super) url: &'a str,
    pub(super) ca_pem: &'a str,
    pub(super) cert_pem: &'a str,
    pub(super) key_sha256: &'a str,
    pub(super) enabled: bool,
    pub(super) allow_config: bool,
    pub(super) allow_flow_config: bool,
}

impl<'a> Upstream<'a> {
    pub(super) fn of(d: &'a PeerDef) -> Self {
        Self {
            site: &d.site,
            url: if d.enroll.is_empty() {
                &d.endpoint
            } else {
                &d.enroll
            },
            ca_pem: &d.ca_pem,
            cert_pem: &d.cert_pem,
            key_sha256: &d.key_sha256,
            enabled: d.enabled,
            allow_config: d.allow_config,
            allow_flow_config: d.allow_flow_config,
        }
    }
}

/// `upstream/<site>`: the parameters it was added with (`url`, `enabled`,
/// writable when added at runtime; `ca` and `certificate` as subject and
/// expiry; `key` as the SHA-256 of our public key, never the key; never the
/// token), the enrollment `status`, and `remove`.
pub(super) async fn declare_upstream(
    ctx: &LinkCtx,
    u: &Upstream<'_>,
    runtime: bool,
) -> wyrm_link_sdk::Result<()> {
    let p = format!("upstream/{}", u.site);
    ctx.declare_node(&p, NodeMeta::folder().attr("origin", origin(runtime)))
        .await?;
    let t = now_us();
    let status = match (runtime, u.cert_pem.is_empty()) {
        (false, _) => "configured in wyrmd.json5",
        (true, true) => "waiting",
        (true, false) => "issued",
    };
    let certificate = if u.cert_pem.is_empty() {
        String::new()
    } else {
        cert_summary(u.cert_pem)
    };
    for (key, v) in [
        ("url", u.url.to_owned()),
        ("ca", cert_summary(u.ca_pem)),
        ("certificate", certificate),
        ("key", u.key_sha256.to_owned()),
        ("status", status.to_owned()),
    ] {
        let k = format!("{p}/{key}");
        ctx.declare_node(&k, NodeMeta::leaf(TypeCode::String))
            .await?;
        ctx.update(&k, Value::Str(v), Quality::Good, t).await?;
    }
    let mut on = NodeMeta::leaf(TypeCode::Bool);
    if runtime {
        on = on.writable(Writable::Config);
    }
    let en = format!("{p}/enabled");
    ctx.declare_node(&en, on.clone()).await?;
    ctx.update(&en, Value::Bool(u.enabled), Quality::Good, t)
        .await?;
    // what its requests may do here (ADR 0018)
    let ac = format!("{p}/allow_config");
    ctx.declare_node(
        &ac,
        on.attr(
            "description",
            "Its users may run config actions here (sys); write on devices, flows and storage they always have",
        ),
    )
    .await?;
    ctx.update(&ac, Value::Bool(u.allow_config), Quality::Good, t)
        .await?;
    // what its dataflows may do here (ADR 0075)
    let afc = format!("{p}/allow_flow_config");
    let mut flow_on = NodeMeta::leaf(TypeCode::Bool);
    if runtime {
        flow_on = flow_on.writable(Writable::Config);
    }
    ctx.declare_node(
        &afc,
        flow_on.attr(
            "description",
            "Its dataflows may run config actions here (sys and links); only with allow_config",
        ),
    )
    .await?;
    ctx.update(&afc, Value::Bool(u.allow_flow_config), Quality::Good, t)
        .await?;
    if runtime {
        declare_remove(ctx, &p).await?;
    }
    Ok(())
}

impl Control {
    /// Set peer brokers from `wyrmd.json5` (takes effect on the next broker
    /// build).
    pub fn set_peers(&self, p: PeerConfig) {
        *self.peers.lock().unwrap_or_else(|e| e.into_inner()) = p;
    }

    pub(super) fn config_peers(&self) -> PeerConfig {
        self.peers.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Runtime peers whose site `wyrmd.json5` does not also name: the
    /// config wins, as for links (a site twice would repeat ACL rule ids,
    /// and Zenoh refuses such a config).
    pub(super) fn runtime_peers(&self) -> Vec<PeerDef> {
        unshadowed(
            &self.config_peers().peers,
            self.registry().peers.into_values(),
        )
    }

    /// History watches stored with a tree route (`wy/central/downstream/edge/
    /// downstream/…`, pasted before routes resolved) get the key of the site
    /// the route ends in. At start, after the peers are known. Returns how
    /// many changed.
    pub fn resolve_watch_routes(&self) -> usize {
        let below = self.peers().reachable();
        let reg = self.registry();
        let mut n = 0;
        for (group, g) in &reg.historian.groups {
            for (id, w) in &g.watches {
                let key = wyrm_core::keyspace::route_key(&w.key, |s| below.iter().any(|d| d == s));
                if key == w.key {
                    continue;
                }
                match self.apply(Op::SetWatchKey {
                    group: group.clone(),
                    id: id.clone(),
                    key: key.clone(),
                }) {
                    Ok(()) => {
                        self.record(
                            "system",
                            AuditOp::WatchKey,
                            &format!("{group}/{id}"),
                            Status::Ok,
                            &key,
                        );
                        info!(watch = %format!("{group}/{id}"), %key, "a watched route is now its key");
                        n += 1;
                    }
                    Err(e) => warn!(watch = %format!("{group}/{id}"), "route {}: {e}", w.key),
                }
            }
        }
        n
    }

    /// Remove runtime peers that `wyrmd.json5` now defines (at start, after
    /// [`Control::set_peers`]). Returns their sites.
    pub fn drop_shadowed_peers(&self) -> Vec<String> {
        let keep: HashSet<String> = self.runtime_peers().into_iter().map(|d| d.site).collect();
        let gone: Vec<String> = self
            .registry()
            .peers
            .into_keys()
            .filter(|s| !keep.contains(s))
            .collect();
        for site in &gone {
            match self.apply(Op::RemovePeer(site.clone())) {
                Ok(()) => {
                    self.remove_left(
                        "system",
                        AuditOp::PeerRemove,
                        site,
                        &self.peer_ca_path(site),
                    );
                    self.record(
                        "system",
                        AuditOp::PeerRemove,
                        site,
                        Status::Ok,
                        "now in wyrmd.json5",
                    );
                    warn!(site = %site, "peer {site} is in wyrmd.json5: the runtime entry is removed");
                }
                Err(e) => {
                    // both entries stay; the merged view takes the file's (`Control::peers`)
                    error!(site = %site, error = %e, "peer {site} is in wyrmd.json5, but its runtime entry is not removed");
                    self.record(
                        "system",
                        AuditOp::PeerRemove,
                        site,
                        Status::InternalError,
                        &format!("now in wyrmd.json5; the runtime entry stays: {e}"),
                    );
                }
            }
        }
        gone
    }

    /// Every peer site in force: `wyrmd.json5` plus runtime ones (enabled
    /// upstream sites only). The ACL, the peer nodes, the router endpoints
    /// and the link-id checks all use this list.
    pub fn peers(&self) -> acl::Peers {
        let cfg = self.config_peers();
        let mut p = cfg.peers;
        p.enroll = cfg.enroll;
        p.standby = cfg.listen;
        for d in &self.runtime_peers() {
            match d.dir {
                PeerDir::Upstream if d.enabled => {
                    p.upstream.push(d.site.clone());
                    if d.allow_config {
                        p.config_from.push(d.site.clone());
                        if d.allow_flow_config {
                            p.flow_config_from.push(d.site.clone());
                        }
                    }
                }
                PeerDir::Upstream => {}
                PeerDir::Downstream => {
                    p.downstream.push(d.site.clone());
                    if !d.via.is_empty() {
                        p.via.insert(d.site.clone(), d.via.clone());
                    }
                }
            }
        }
        p
    }

    /// A file of a runtime upstream site (written from the registry and the
    /// secret store at each broker build): `<site>.<ext>`.
    pub(super) fn peer_file(&self, site: &str, ext: PeerFile) -> PathBuf {
        self.cfg
            .data_dir
            .join("pki")
            .join("peers")
            .join(format!("{site}.{ext}"))
    }

    pub(super) fn peer_ca_path(&self, site: &str) -> PathBuf {
        self.peer_file(site, PeerFile::Ca)
    }

    /// The certificate this broker issued for downstream site `site`
    /// (`broker:<site>`, ADR 0015), issued on first use, under
    /// `data_dir/peers/<site>/broker.{pem,key}` for the operator to copy.
    pub fn broker_cert(&self, site: &str) -> Result<CertFiles, Error> {
        broker_cert_in(&self.pki, &self.cfg.data_dir, site)
    }

    /// Issue `broker:<d>` for every downstream site (kept once issued) and
    /// record the names (ADR 0015): at open, so the files exist before the
    /// downstream starts, and at each broker build.
    pub fn issue_broker_certs(&self) -> Result<(), Error> {
        for site in &self.peers().downstream {
            if !self.registry().issued_brokers.contains(site) {
                self.apply(Op::IssueBroker(site.clone()))
                    .map_err(|e| e.to_string())?;
            }
            self.broker_cert(site)?;
        }
        Ok(())
    }

    /// Issue again every certificate of this broker that ends within 30 days (security review
    /// D-1): its listener and client certificates, process links' and downstream brokers' files.
    /// The first name renewed, if any: the broker must rebuild to use them (a process link reads
    /// its files when it starts).
    pub fn due_certificate(&self) -> Option<String> {
        let due = |p: &Path| std::fs::read_to_string(p).is_ok_and(|pem| secret::cert_due(&pem));
        let pki_dir = self.cfg.data_dir.join("pki");
        let cn = format!("broker:{}", self.cfg.site);
        let mut renewed = None;
        let mut note = |name: String, r: Result<CertFiles, Error>| match r {
            Ok(_) => {
                renewed.get_or_insert(name);
            }
            Err(e) => warn!(cert = %name, "renewing: {e}"),
        };
        if due(&pki_dir.join("broker-server.pem")) {
            let r = self
                .pki
                .issue(&cn, &self.cfg.tls_names, true, &pki_dir, "broker-server");
            note("broker-server".into(), r);
        }
        if due(&pki_dir.join("broker-client.pem")) {
            let r = self.pki.issue(&cn, &[], false, &pki_dir, "broker-client");
            note("broker-client".into(), r);
        }
        for (id, l) in self.registry().links {
            if l.mode.is_remote()
                && due(&self.cfg.data_dir.join("links").join(&id).join("link.pem"))
            {
                note(format!("link {id}"), self.link_cert(&id));
            }
        }
        for site in &self.peers().downstream {
            if due(&self
                .cfg
                .data_dir
                .join("peers")
                .join(site)
                .join("broker.pem"))
            {
                note(format!("broker:{site}"), self.broker_cert(site));
            }
        }
        renewed
    }

    /// Every upstream site to connect to: `wyrmd.json5` and enabled runtime
    /// ones.
    pub fn upstream_endpoints(&self) -> Vec<UpstreamConf> {
        let mut out = self.config_peers().upstream;
        for d in &self.runtime_peers() {
            if d.dir == PeerDir::Upstream && d.enabled {
                // added before ADR 0015: no certificate from that site
                if d.cert_pem.is_empty()
                    || !self
                        .secrets
                        .names(&peer_secret(&d.site))
                        .iter()
                        .any(|n| n == PEER_KEY)
                {
                    warn!(site = %d.site, "upstream without our certificate from it: not connected; add it again");
                    continue;
                }
                out.push(UpstreamConf {
                    site: d.site.clone(),
                    endpoint: d.endpoint.clone(),
                    ca: self.peer_ca_path(&d.site),
                    cert: self.peer_file(&d.site, PeerFile::Cert),
                    key: self.peer_file(&d.site, PeerFile::Key),
                    allow_config: d.allow_config,
                    allow_flow_config: d.allow_flow_config,
                });
            }
        }
        out
    }

    /// The router needs broker certificates for peer links (and for the
    /// QUIC listener, open whenever `peers.listen` is set).
    pub fn has_peers(&self) -> bool {
        let p = self.peers();
        !p.upstream.is_empty() || !p.downstream.is_empty() || self.config_peers().listen
    }

    /// Reference nodes of the peer brokers: one link `downstream/<d>` per
    /// downstream site, one link `upstream` with a node per upstream site.
    pub(super) async fn start_peers(
        &self,
        session: &Session,
    ) -> Vec<LinkHandle<crate::peers::PeerRefs>> {
        use crate::peers::{PeerRefs, PeerRefsConfig};
        let peers = self.peers();
        let site = &self.cfg.site;
        // (link id, root key, reference nodes)
        let mut plan: Vec<(String, String, PeerNodes)> = peers
            .downstream
            .iter()
            .map(|d| {
                (
                    d.clone(),
                    format!("wy/{site}/downstream/{d}"),
                    vec![(String::new(), d.clone())],
                )
            })
            .collect();
        // `upstream` always, empty without upstream sites: a client opening a
        // site finds its four sections (down, flows, sys, up).
        let nodes = peers
            .upstream
            .iter()
            .map(|u| (u.clone(), u.clone()))
            .collect();
        plan.push(("upstream".into(), format!("wy/{site}/upstream"), nodes));
        let mut out = Vec::new();
        for (id, root, nodes) in plan {
            let mut lcfg = LinkConfig::new(site.clone(), id.clone());
            lcfg.root = Some(root.clone());
            lcfg.admin_keys = self.cfg.admin_keys.clone();
            lcfg.audit = false;
            match wyrm_link_sdk::spawn::<PeerRefs>(session.clone(), lcfg, PeerRefsConfig { nodes })
                .await
            {
                Ok(h) => out.push(h),
                Err(e) => warn!(%root, "peer nodes: {e}"),
            }
        }
        out
    }
}
