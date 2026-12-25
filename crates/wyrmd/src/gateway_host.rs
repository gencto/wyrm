//! The user gateway in `wyrmd`: users, the first admin, role grants and
//! the audit of gateway events.

use super::*;
use wyrm_gateway::viewers::{Issued, OwnNames, ViewerCaError};

/// Gateway user management from the command line (`wyrmd user …`). The
/// stores are locked while wyrmd runs, so this works on a stopped broker;
/// a running one is managed through the gateway's HTTP API.
pub struct UserAdmin {
    pub(super) gw: Arc<Gateway>,
    /// The broker's audit journal: its store, its anchor in `state_anchor_dir`
    /// and its writer, as the broker opens them.
    pub(super) audit: wyrm_admin::audit::AuditJournal,
}

impl UserAdmin {
    pub fn open(cfg: &Config) -> Result<Self, Error> {
        let g = cfg
            .gateway
            .as_ref()
            .ok_or("no gateway section in the config")?;
        // the stores of a running broker: say what to do instead
        let in_use = |e: Error| -> Error {
            if store_held(&*e) {
                format!("{e} (stop wyrmd, or use the gateway HTTP API)").into()
            } else {
                // text, as before the typed errors: `wyrmd user` prints the
                // Debug of what it returns, and nobody reads the type further
                e.to_string().into()
            }
        };
        let gw = open_gateway(cfg, g, false).map_err(in_use)?;
        let key = wyrm_admin::secret::load_or_create_key(&cfg.data_dir.join("state.key"))?;
        let audit = wyrm_admin::audit::AuditJournal::open(
            &cfg.data_dir,
            &key,
            cfg.state_anchor_dir.as_deref(),
        )
        .map_err(|e| in_use(OpenError::named(e).into()))?;
        Ok(Self { gw, audit })
    }

    pub fn gateway(&self) -> &Gateway {
        &self.gw
    }

    /// An audit record for a change made here (`sub` = `local:cli`).
    pub fn record(&self, op: AuditOp, user: &str, detail: &str) -> Result<(), Error> {
        let rec = wyrm_admin::audit::AuditRecord {
            t: wyrm_link_sdk::now_us(),
            sub: "local:cli".into(),
            op: op.into(),
            key: user.into(),
            status: wyrm_core::Status::Ok.code(),
            detail: detail.into(),
        };
        self.audit.record(rec)?;
        Ok(())
    }
}

/// The certificate or key of `gateway.tls: "site_ca"` is not there yet.
fn site_ca_files_missing(cfg: &Config) -> bool {
    let (cert, key) = gateway_tls::files(&cfg.data_dir);
    !(cert.is_file() && key.is_file())
}

pub(super) fn open_gateway(
    cfg: &Config,
    g: &GatewaySection,
    bootstrap: bool,
) -> Result<Arc<Gateway>, Error> {
    let dir = cfg.data_dir.join("gateway");
    std::fs::create_dir_all(&dir)?;
    let hmac = wyrm_admin::secret::load_or_create_key(&dir.join("hmac.key"))?;
    if g.tls == Some(GatewayTls::SiteCa) && (bootstrap || site_ca_files_missing(cfg)) {
        // before `gateway_ca` and `Gateway::open` read the files; the CA is the one
        // `Control::open` opens later (made here on a first start). `wyrmd user …`
        // (no bootstrap) issues only when there is nothing to read: a running broker's
        // watch owns the files, and the lock of one issue holds in one process only
        let names = gateway_tls::names_now(cfg, g.listen);
        gateway_tls::issue(cfg, &names)?;
        tracing::info!(?names, "gateway: certificate from the site CA");
    }
    let mut gc = GatewayConfig::new(cfg.site.clone(), dir, g.listen);
    // every site below this one, also through a chain
    gc.downstream_sites = cfg.peers.peer_config().peers.reachable();
    gc.anchor = cfg.state_anchor_dir.as_ref().map(|d| d.join("users.head"));
    gc.anchor_init = cfg.init_anchors;
    gc.tls = g.tls_files(&cfg.data_dir);
    if let Some(s) = g.session_ttl_s {
        gc.session_ttl = Duration::from_secs(s.clamp(60, 7 * 86_400));
    }
    if let Some(m) = &g.mcp {
        let mut mc = wyrm_gateway::McpConfig::new(m.public_url.clone());
        if let Some(r) = &m.redirect_uris {
            mc.redirect_uris = r.clone();
        }
        if let Some(s) = m.access_ttl_s {
            mc.access_ttl = Duration::from_secs(s.clamp(60, 3600));
        }
        if let Some(d) = m.refresh_days {
            mc.refresh_ttl = Duration::from_secs(d.clamp(1, 365) * 86_400);
        }
        gc.mcp = Some(mc);
    }
    if let Some(d) = &g.devices {
        gc.devices = d.policy()?;
    }
    gc.tunnel = g.tunnel.as_ref().map(|t| t.config()).transpose()?;
    gc.sign_in = g.sign_in_config()?;
    gc.artifact_writes = g.artifacts.writes;
    gc.info = wyrm_gateway::InfoConfig {
        ca: gateway_ca(cfg),
        pair: announce::pair_of(cfg),
        up: cfg.peers.upstream.iter().map(|u| u.site.clone()).collect(),
    };
    let gw = Gateway::open(gc, &hmac).map_err(|e| OpenError::new("gateway", e))?;
    if !bootstrap {
        return Ok(gw);
    }
    if let Ok(pw) = std::env::var(GATEWAY_ADMIN_PASSWORD_ENV) {
        let pw = zeroize::Zeroizing::new(pw);
        // Child processes get a cleared environment as well (supervisor).
        std::env::remove_var(GATEWAY_ADMIN_PASSWORD_ENV);
        if gw
            .ensure_admin(&g.admin_user, &pw)
            .map_err(|e| format!("gateway admin: {e}"))?
        {
            tracing::info!(user = %g.admin_user, "gateway: first admin created");
        }
    }
    setup_needs_a_ca(cfg, g, &gw)?;
    if let Some(f) = &g.setup_file {
        import_setup_file(&gw, f);
    }
    // a setup file beside a user is void (a restored backup, a crash before its
    // removal); a damaged one is told here, once, as `/api/info` shows no `setup`
    match gw.settle_setup() {
        Ok(true) => tracing::info!("gateway: waiting for the first admin from the setup code"),
        Ok(false) => {}
        Err(e) => tracing::error!(
            path = %pending_setup_path(cfg).display(),
            error = %e,
            "gateway: the pending setup cannot be read, so no setup code is taken; \
             start again with a good gateway.setup_file (docs/operations.md)"
        ),
    }
    Ok(gw)
}

/// A setup client checks `setup_proof`, made for the CA it pins, before it sends the code
/// (ADR 0051 §3): operator TLS with no CA known to the gateway (`tls_cert` one certificate
/// and no `tls_ca`, or one of them unreadable) gives no proof, so no setup could finish.
/// Refused at start while a setup can still happen: a pending `setup.hash`, or a
/// `setup_file` that is there while no user exists. Once the setup is over (a user, no
/// hash, the file gone) a `setup_file` left in `wyrmd.json5` is only a warning: a board
/// image keeps it after its first admin (issue #215). `tls: "site_ca"` issues its
/// certificate from the site CA; plain HTTP on loopback has no TLS to prove.
fn setup_needs_a_ca(cfg: &Config, g: &GatewaySection, gw: &Gateway) -> Result<(), Error> {
    if g.tls_files(&cfg.data_dir).is_none() || gateway_ca(cfg).is_some() {
        return Ok(());
    }
    let file_waits = g
        .setup_file
        .as_deref()
        .is_some_and(|f| f.symlink_metadata().is_ok())
        && gw.list_users().is_empty();
    if gw.setup_pending() || file_waits {
        return Err(format!(
            "gateway.setup_file: the gateway's TLS names no CA a setup client can pin \
             (tls_cert is one certificate and no tls_ca is set, or one of them cannot be \
             read), so /api/info gives no setup_proof and no setup can finish; set \
             gateway.tls_ca to the CA that issued tls_cert, put the chain into tls_cert, use \
             tls: \"site_ca\", or remove setup_file and {}",
            pending_setup_path(cfg).display()
        )
        .into());
    }
    if g.setup_file.is_some() {
        tracing::warn!(
            "gateway.setup_file is set, but the gateway's TLS names no CA a setup client can \
             pin: a new setup code would not be taken (no setup_proof); the setup is over, so \
             the broker starts"
        );
    }
    Ok(())
}

/// The gateway's pending setup (`data_dir/gateway/setup.hash`).
fn pending_setup_path(cfg: &Config) -> PathBuf {
    cfg.data_dir.join("gateway").join(wyrm_gateway::setup::FILE)
}

/// `gateway.setup_file` at start (ADR 0051 §3): its hash becomes the pending setup and
/// the file goes. A file that is not 64 hex digits (white space around them aside) stays
/// and is logged with its path; so does one the gateway could not store, for the next
/// start. Never logs the content.
fn import_setup_file(gw: &Gateway, path: &std::path::Path) {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => zeroize::Zeroizing::new(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
        Err(e) => {
            tracing::warn!(path = %path.display(), error = %e, "gateway: setup file not read");
            return;
        }
    };
    let hex = text.trim();
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        tracing::warn!(
            path = %path.display(),
            "gateway: setup file is not 64 hex digits (wyrmd setup-code): not taken"
        );
        return;
    }
    match gw.import_setup(hex) {
        Ok(true) => tracing::info!(path = %path.display(), "gateway: setup code taken in"),
        Ok(false) => tracing::info!(
            path = %path.display(),
            "gateway: setup file ignored: a user exists"
        ),
        Err(e) => {
            tracing::error!(path = %path.display(), error = %e, "gateway: setup file not taken");
            return;
        }
    }
    if let Err(e) = std::fs::remove_file(path) {
        tracing::warn!(
            path = %path.display(),
            error = %e,
            "gateway: setup file not removed (void once a user exists)"
        );
    }
}

/// The gateway's roles behind `sys` Get/Update Permissions.
/// Weak: the gateway's audit hook holds the control plane, which holds this; a strong
/// handle here would keep both, and the gateway's users store locked, after the daemon
/// ends, so a second daemon in the same process could not open it.
pub(super) struct GatewayRoles(pub(super) std::sync::Weak<Gateway>);

/// A role change asked of a gateway that has already closed (only while the broker stops).
#[derive(Debug, thiserror::Error)]
#[error("the gateway has closed")]
struct GatewayClosed;

impl GatewayRoles {
    pub(super) fn gateway(&self) -> Result<Arc<Gateway>, wyrm_admin::control::RoleGrantsError> {
        self.0
            .upgrade()
            .ok_or_else(|| wyrm_admin::control::RoleGrantsError(Box::new(GatewayClosed)))
    }
}

impl wyrm_admin::control::RoleGrants for GatewayRoles {
    fn grants(&self) -> Vec<(String, String, wyrm_core::Perm)> {
        let Some(gw) = self.0.upgrade() else {
            return Vec::new();
        };
        gw.role_table()
            .iter()
            .flat_map(|(role, grants)| {
                grants
                    .iter()
                    .map(move |(k, p)| (role.to_owned(), k.clone(), *p))
            })
            .collect()
    }

    fn set_grant(
        &self,
        role: &str,
        key: &str,
        level: wyrm_core::Perm,
    ) -> Result<(), wyrm_admin::control::RoleGrantsError> {
        self.gateway()?
            .set_grant(role, key, level)
            .map_err(|e| wyrm_admin::control::RoleGrantsError(Box::new(e)))
    }

    fn revoke_widening(
        &self,
        keys: &[String],
        probe: &str,
    ) -> Result<Vec<(String, String, wyrm_core::Perm)>, wyrm_admin::control::RoleGrantsError> {
        self.gateway()?
            .revoke_widening(keys, probe)
            .map_err(|e| wyrm_admin::control::RoleGrantsError(Box::new(e)))
    }
}

/// The audit op of a request the gateway refused: the same name, in the journal's set.
fn denied_op(op: wyrm_gateway::DeniedFor) -> AuditOp {
    use wyrm_gateway::DeniedFor as D;
    match op {
        D::Meta => AuditOp::Meta,
        D::Children => AuditOp::Children,
        D::List => AuditOp::List,
        D::Subscribe => AuditOp::Subscribe,
        D::Unsubscribe => AuditOp::Unsubscribe,
        D::Set => AuditOp::Set,
        D::Invoke => AuditOp::Invoke,
        D::Check => AuditOp::Check,
        D::History => AuditOp::History,
        D::Doc => AuditOp::Doc,
        D::Me => AuditOp::Me,
        D::Approve => AuditOp::Approve,
        D::ConfirmRequired => AuditOp::ConfirmRequired,
    }
}

/// The detail of a gateway refusal: `gateway`, or for the count of the same refusals
/// after the first in one window (ADR 0062) `gateway repeats=<n> window_s=<s>`.
fn denied_detail(repeats: u64) -> String {
    if repeats == 0 {
        "gateway".to_owned()
    } else {
        format!(
            "gateway repeats={repeats} window_s={}",
            wyrm_gateway::refusals::WINDOW.as_secs()
        )
    }
}

/// Gateway events into the admin journal (no passwords or tokens in them).
pub(super) fn gateway_audit(ctl: &Control, e: AuditEvent) {
    use wyrm_core::Status;
    match e {
        AuditEvent::LoginOk { user, ip } => ctl.record(
            &format!("user:{user}"),
            AuditOp::Login,
            "",
            Status::Ok,
            &ip.detail(""),
        ),
        AuditEvent::LoginFailed { user, ip, reason } => ctl.record(
            &format!("user:{user}"),
            AuditOp::Login,
            "",
            Status::PermissionDenied,
            &ip.detail(reason),
        ),
        AuditEvent::UserChanged { by, user, change } => {
            ctl.record(&by, AuditOp::User, &user, Status::Ok, change)
        }
        AuditEvent::Denied {
            user,
            op,
            key,
            repeats,
        } => ctl.record(
            &format!("user:{user}"),
            denied_op(op),
            &key,
            Status::PermissionDenied,
            &denied_detail(repeats),
        ),
        AuditEvent::McpGranted {
            user,
            client,
            write,
            config,
        } => ctl.record(
            &format!("user:{user}"),
            AuditOp::McpSignIn,
            &client,
            Status::Ok,
            &format!("write={write} config={config}"),
        ),
        AuditEvent::Approved {
            user,
            task,
            steps,
            skipped,
        } => ctl.record(
            &format!("user:{user}"),
            AuditOp::Approve,
            &task,
            Status::Ok,
            &format!("signed={} skipped={skipped}", steps.join(",")),
        ),
        // device keys (ADR 0050): ids, names and codes, never a key, nonce or signature
        AuditEvent::DeviceAdded {
            user,
            device,
            name,
            platform,
            ip,
        } => ctl.record(
            &format!("user:{user}"),
            AuditOp::DeviceAdded,
            &device,
            Status::Ok,
            // the user chose the name
            &ip.detail(&format!("{platform} name={name:?}")),
        ),
        AuditEvent::DeviceLogin { user, device, ip } => ctl.record(
            &format!("user:{user}"),
            AuditOp::DeviceLogin,
            &device,
            Status::Ok,
            &ip.detail(""),
        ),
        AuditEvent::DeviceRefused {
            user,
            device,
            ip,
            code,
        } => ctl.record(
            &user.map_or_else(|| "gateway".to_owned(), |u| format!("user:{u}")),
            AuditOp::DeviceRefused,
            &device,
            Status::PermissionDenied,
            &ip.detail(code),
        ),
        AuditEvent::StepUp {
            user,
            method,
            request,
        } => ctl.record(
            &format!("user:{user}"),
            AuditOp::StepUp,
            &request,
            Status::Ok,
            method,
        ),
        AuditEvent::DeviceRemoved { user, device, by } => ctl.record(
            &by,
            AuditOp::DeviceRemoved,
            &device,
            Status::Ok,
            &format!("user:{user}"),
        ),
        e => access_audit(ctl, e),
    }
}

/// The part of [`gateway_audit`] about company sign-in, access requests and viewer servers.
fn access_audit(ctl: &Control, e: AuditEvent) {
    use wyrm_core::Status;
    match e {
        // company sign-in (ADR 0060): never a secret in these
        AuditEvent::SignInChanged { by, method, change } => {
            ctl.record(&by, AuditOp::SignIn, &method, Status::Ok, change)
        }
        // the names a method maps (ADR 0061), never a value
        AuditEvent::SignInAttributes { by, method, names } => ctl.record(
            &by,
            AuditOp::SignIn,
            &method,
            Status::Ok,
            &format!("attributes: {}", names.join(", ")),
        ),
        AuditEvent::AccessRequested { user } => ctl.record(
            &format!("user:{user}"),
            AuditOp::AccessRequested,
            "",
            Status::Ok,
            "",
        ),
        AuditEvent::AccessGiven {
            user,
            role,
            until,
            by,
        } => ctl.record(
            &by,
            AuditOp::AccessGiven,
            &user,
            Status::Ok,
            &match until {
                Some(u) => format!("{role} until {u}"),
                None => role,
            },
        ),
        AuditEvent::AccessDeclined { user, by } => {
            ctl.record(&by, AuditOp::AccessDeclined, &user, Status::Ok, "")
        }
        AuditEvent::SessionsEnded { user, why } => {
            ctl.record("gateway", AuditOp::SessionsEnded, &user, Status::Ok, why)
        }
        AuditEvent::ViewerChanged { by, viewer, change } => {
            ctl.record(&by, AuditOp::ViewerServer, &viewer, Status::Ok, change)
        }
        AuditEvent::ViewerSession {
            user,
            project,
            keys,
            write,
            change,
            ip,
        } => {
            let level = if write { "write" } else { "read" };
            ctl.record(
                "gateway",
                AuditOp::ViewerSession,
                &user,
                Status::Ok,
                &ip.detail(&format!("{change} {level} keys={keys} project={project:?}")),
            )
        }
        e => ctl.record("gateway", AuditOp::Event, "", Status::Ok, &format!("{e:?}")),
    }
}

/// What the flow engine asks about the sites below this broker (ADR 0075): which they are, and
/// whether a flow's deployer still holds `config` on a key there before each config command.
/// Weak handles for the same reason as [`GatewayRoles`]; a closed control plane or gateway
/// holds nothing (every command below is refused while the broker stops).
pub(super) struct BrokerBelow {
    pub(super) ctl: std::sync::Weak<wyrm_admin::Control>,
    pub(super) gateway: Option<std::sync::Weak<Gateway>>,
}

impl wyrm_flow::Below for BrokerBelow {
    fn sites(&self) -> Vec<String> {
        self.ctl
            .upgrade()
            .map(|c| c.peers().reachable())
            .unwrap_or_default()
    }

    fn holds_config(&self, subject: &str, signer: &wyrm_link_sdk::VerifyingKey, key: &str) -> bool {
        // proofs the gateway signed: the user of this site, as the gateway knows them now
        if let Some(gw) = self.gateway.as_ref().and_then(std::sync::Weak::upgrade) {
            if gw.verifying_key() == *signer {
                return subject
                    .strip_prefix("user:")
                    .filter(|n| !n.contains('@'))
                    .is_some_and(|n| gw.level_now(n, key) >= wyrm_core::Perm::Config);
            }
        }
        // proofs an admin key signed: as long as this broker still has that key
        self.ctl
            .upgrade()
            .is_some_and(|c| c.config().admin_keys.contains(signer))
    }

    fn auth_now(
        &self,
        subject: &str,
        signer: &wyrm_link_sdk::VerifyingKey,
    ) -> Option<Vec<wyrm_core::ptok::Grant>> {
        use wyrm_core::ptok::Grant;
        if let Some(gw) = self.gateway.as_ref().and_then(std::sync::Weak::upgrade) {
            if gw.verifying_key() == *signer {
                let name = subject.strip_prefix("user:").filter(|n| !n.contains('@'))?;
                let grants = gw.grants_now(name)?;
                return Some(
                    grants
                        .list
                        .iter()
                        .map(|g| Grant {
                            k: g.k.clone(),
                            p: g.p.min(grants.max),
                        })
                        .collect(),
                );
            }
        }
        // an admin key holds everything, as long as this broker still has it
        let ctl = self.ctl.upgrade()?;
        ctl.config().admin_keys.contains(signer).then(|| {
            vec![Grant {
                k: "wy/**".into(),
                p: wyrm_core::Perm::Config,
            }]
        })
    }
}

/// The site's CA for the gateway's viewer servers (ADR 0078 §2). A weak handle, as
/// [`BrokerBelow`]: a closed control plane signs nothing.
pub(super) struct SiteViewerCa {
    pub(super) ctl: std::sync::Weak<Control>,
    pub(super) cfg: Arc<Config>,
}

impl wyrm_gateway::viewers::ViewerCa for SiteViewerCa {
    fn key_of(&self, csr_pem: &str) -> Result<Vec<u8>, ViewerCaError> {
        wyrm_admin::secret::viewer_csr_key(csr_pem).map_err(viewer_refusal)
    }

    fn issue(&self, id: &str, names: &[String], csr_pem: &str) -> Result<Issued, ViewerCaError> {
        let ctl = self
            .ctl
            .upgrade()
            .ok_or_else(|| ViewerCaError::Failed("the broker is stopping".into()))?;
        let c = ctl
            .sign_viewer_csr(id, names, csr_pem)
            .map_err(viewer_refusal)?;
        Ok(Issued {
            certificate: c.pem,
            ca: c.ca,
            not_after: c.not_after,
        })
    }

    fn own_names(&self) -> Result<OwnNames, ViewerCaError> {
        own_names(&self.cfg, HostSelf::read())
    }
}

fn viewer_refusal(e: wyrm_admin::secret::ViewerCsrError) -> ViewerCaError {
    use wyrm_admin::secret::ViewerCsrError as E;
    match e {
        E::Request(why) => ViewerCaError::Request(why),
        E::Issue(why) => ViewerCaError::Failed(why),
    }
}

/// What the host tells of itself: its name and the addresses of its interfaces.
pub(super) struct HostSelf {
    pub(super) name: Option<String>,
    pub(super) addrs: std::io::Result<Vec<std::net::IpAddr>>,
}

impl HostSelf {
    pub(super) fn read() -> Self {
        Self {
            // no `uname` off Unix: the name Windows gives every process
            name: gateway_tls::hostname().or_else(|| std::env::var("COMPUTERNAME").ok()),
            addrs: gateway_tls::own_addrs(),
        }
    }
}

/// Every name and address this broker's host (and its standby's) is reached at, as far as
/// the configuration and the host tell: a certificate for one of them would pass as the
/// broker's own. An error when the host does not tell: the list would miss names unnoticed.
pub(super) fn own_names(cfg: &Config, host: HostSelf) -> Result<OwnNames, ViewerCaError> {
    let unknown = |why: String| ViewerCaError::OwnUnknown(why);
    let addrs = host
        .addrs
        .map_err(|e| unknown(format!("the host's addresses: {e}")))?;
    let name = host
        .name
        .filter(|n| !n.trim().is_empty())
        .ok_or_else(|| unknown("the host's name".into()))?;
    let short = name.trim().split('.').next().unwrap_or_default().to_owned();
    // as it is, and as the DNS label the gateway's certificate has
    let label = announce::host_label(&short);
    let hosts: Vec<String> = [short, label]
        .into_iter()
        .filter(|l| !l.is_empty())
        .collect();
    if hosts.is_empty() {
        return Err(unknown("the host's name".into()));
    }
    let mut out = cfg.tls_names.clone();
    out.push(name);
    out.extend(addrs.iter().map(ToString::to_string));
    out.push(format!("{}.local", announce::site_host(&cfg.site)));
    if let Some(g) = &cfg.gateway {
        // the names `tls: "site_ca"` gives the gateway, `<hostname>.local` among them
        out.extend(gateway_tls::names_now(cfg, g.listen));
    }
    let peers = [cfg.peers.listen.as_deref(), cfg.peers.enroll.as_deref()];
    let pair = announce::pair_of(cfg);
    let endpoints = cfg
        .listen
        .iter()
        .map(String::as_str)
        .chain(peers.into_iter().flatten())
        .chain(cfg.standby.as_ref().map(|s| s.peer.as_str()))
        .chain(pair.as_deref());
    out.extend(endpoints.filter_map(endpoint_host));
    Ok(OwnNames { names: out, hosts })
}

/// The host of `quic/<host>:<port>?…`, `<host>:<port>` or `<host>`, IPv6 without brackets.
pub(super) fn endpoint_host(endpoint: &str) -> Option<String> {
    let rest = endpoint.split_once('/').map_or(endpoint, |(_, r)| r);
    let rest = rest.split(['#', '?']).next()?;
    let host = match rest.rsplit_once(':') {
        Some((h, p)) if p.parse::<u16>().is_ok() => h,
        _ => rest,
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    (!host.is_empty()).then(|| host.to_owned())
}
