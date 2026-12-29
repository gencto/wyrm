//! The sections of `wyrmd.json5`: backups, the embedded apps, the gateway,
//! peers and packages, with their defaults.

use super::*;

/// `backups` in `wyrmd.json5`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupsSection {
    /// Days a backup stays on the broker (1 to 3650).
    #[serde(default = "default_backup_days")]
    pub keep_days: u32,
    /// Most MiB of backups kept; the oldest are removed first, the newest
    /// one never.
    #[serde(default = "default_backup_mb")]
    pub max_mb: u64,
    /// Secrets may leave this broker in a backup sealed with a passphrase
    /// the caller picks: the `keys` section (the site CA, `state.key`,
    /// `secrets.key`, the gateway keys, `secrets.bin`, link tokens) and link
    /// secrets that open on any broker. Off by default: whoever has
    /// `config` on `sys` would else turn a session into the site's
    /// identity. Set it on the host, for the time it is needed.
    #[serde(default)]
    pub export_secrets: bool,
    /// The file-store links (S3, WebDAV, Google Drive, a local directory)
    /// the broker may send a kept backup through (`sys/backups/<id>` ▸
    /// `send`), each with the folder backups land in: `{link, folder}`, or
    /// a link id alone for the folder `backups`. Empty (the default):
    /// `send` is refused. Only these links trust the broker's backup sender
    /// key, and a send writes below that folder only.
    #[serde(default)]
    pub send_links: Vec<SendLinkEntry>,
}

/// One entry of `backups.send_links`.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum SendLinkEntry {
    /// A link id: the folder is `backups`.
    Link(String),
    Folder {
        link: String,
        #[serde(default = "default_send_folder")]
        folder: String,
    },
}

fn default_send_folder() -> String {
    "backups".to_owned()
}

/// Why `backups.send_links` is refused when the configuration is read.
#[derive(thiserror::Error)]
pub enum SendLinksError {
    /// An entry's link is no link id.
    #[error("backups.send_links: {0}")]
    Link(#[source] wyrm_admin::registry::LinkIdError),
    /// The folder of `link` is no plain relative path.
    #[error("backups.send_links: link {link}: {source}")]
    Folder {
        link: String,
        #[source]
        source: wyrm_admin::control::send::FolderError,
    },
    /// The link is listed twice.
    #[error("backups.send_links: link {0} twice (one folder a link)")]
    Twice(String),
}

debug_as_text!(SendLinksError);

impl SendLinkEntry {
    pub(super) fn checked(&self) -> Result<wyrm_admin::SendLink, SendLinksError> {
        let (link, folder) = match self {
            Self::Link(link) => (link.clone(), default_send_folder()),
            Self::Folder { link, folder } => (link.clone(), folder.trim_matches('/').to_owned()),
        };
        wyrm_admin::registry::validate_link_id(&link).map_err(SendLinksError::Link)?;
        if let Err(source) = wyrm_admin::control::send::check_folder(&folder) {
            return Err(SendLinksError::Folder { link, source });
        }
        Ok(wyrm_admin::SendLink { link, folder })
    }
}

fn default_backup_days() -> u32 {
    7
}

fn default_backup_mb() -> u64 {
    2048
}

impl BackupsSection {
    /// `send_links` checked: link ids, plain relative folders, one folder
    /// a link.
    pub fn checked_send_links(&self) -> Result<Vec<wyrm_admin::SendLink>, SendLinksError> {
        let mut out: Vec<wyrm_admin::SendLink> = Vec::new();
        for e in &self.send_links {
            let entry = e.checked()?;
            if out.iter().any(|o| o.link == entry.link) {
                return Err(SendLinksError::Twice(entry.link));
            }
            out.push(entry);
        }
        Ok(out)
    }
}

impl Default for BackupsSection {
    fn default() -> Self {
        Self {
            keep_days: default_backup_days(),
            max_mb: default_backup_mb(),
            export_secrets: false,
            send_links: Vec::new(),
        }
    }
}

/// `alarm` in `wyrmd.json5`: on by default.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlarmSection {
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Size of its store (classes, records, the journal) in MiB.
    #[serde(default = "default_alarm_store_mb")]
    pub store_mb: u32,
    /// Closed records older than this are purged (by whole pages).
    #[serde(default = "default_alarm_retention_days")]
    pub retention_days: u64,
    /// Records kept at most; the oldest closed ones go beyond it.
    #[serde(default = "default_alarm_max_records")]
    pub max_records: u64,
}

impl Default for AlarmSection {
    fn default() -> Self {
        Self {
            enabled: true,
            store_mb: default_alarm_store_mb(),
            retention_days: default_alarm_retention_days(),
            max_records: default_alarm_max_records(),
        }
    }
}

fn default_alarm_store_mb() -> u32 {
    64
}

/// The alarm link's own defaults. A build without the link (ADR 0073) still reads the
/// section, so it carries the same numbers (test `alarm_defaults_are_the_links`).
pub(super) const ALARM_RETENTION_DAYS: u64 = 365;
pub(super) const ALARM_MAX_RECORDS: u64 = 100_000;

fn default_alarm_retention_days() -> u64 {
    ALARM_RETENTION_DAYS
}

fn default_alarm_max_records() -> u64 {
    ALARM_MAX_RECORDS
}

/// `dql` in `wyrmd.json5`: on by default.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DqlSection {
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Size of its store (the query definitions) in MiB.
    #[serde(default = "default_dql_store_mb")]
    pub store_mb: u32,
}

impl Default for DqlSection {
    fn default() -> Self {
        Self {
            enabled: true,
            store_mb: default_dql_store_mb(),
        }
    }
}

fn default_dql_store_mb() -> u32 {
    16
}

/// `scheduler` in `wyrmd.json5`: on by default.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchedulerSection {
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Size of its store (definitions and last outcomes) in MiB.
    #[serde(default = "default_scheduler_store_mb")]
    pub store_mb: u32,
}

impl Default for SchedulerSection {
    fn default() -> Self {
        Self {
            enabled: true,
            store_mb: default_scheduler_store_mb(),
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_scheduler_store_mb() -> u32 {
    64
}

/// The first admin's password comes from `WYRM_GATEWAY_ADMIN_PASSWORD` at
/// start (only if the user does not exist yet), never from this file; or the
/// first admin comes from a setup code whose hash `setup_file` holds (ADR 0051 §3).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GatewaySection {
    pub listen: std::net::SocketAddr,
    /// `"site_ca"`: the broker issues the gateway's certificate from its own site CA into
    /// `data_dir/gateway/tls.{pem,key}` (ADR 0051 §3); excludes `tls_cert` and `tls_key`.
    #[serde(default)]
    pub tls: Option<GatewayTls>,
    /// Certificate chain and key (PEM); required off loopback unless `tls` is set.
    #[serde(default)]
    pub tls_cert: Option<PathBuf>,
    #[serde(default)]
    pub tls_key: Option<PathBuf>,
    #[serde(default)]
    pub session_ttl_s: Option<u64>,
    /// Name of the first admin user.
    #[serde(default = "default_gateway_admin")]
    pub admin_user: String,
    /// A file with the hash of a one-time setup code (64 hex digits, `wyrmd setup-code`;
    /// ADR 0051 §3). Read at start while no user exists: the hash becomes the pending
    /// setup and the file is removed. Absent or missing: no setup from a file.
    #[serde(default)]
    pub setup_file: Option<PathBuf>,
    /// The remote MCP endpoint `/mcp` for Claude's connectors, with its
    /// OAuth 2.1 server (ADR 0041 stage B). Absent = off.
    #[serde(default)]
    pub mcp: Option<GatewayMcpSection>,
    /// The CA certificate (PEM) the gateway's certificate chains to, whose code the Trust
    /// screen compares (ADR 0050 §2). Default: the last certificate of `tls_cert` when it
    /// holds a chain, else the site CA when it issued the gateway's certificate.
    #[serde(default)]
    pub tls_ca: Option<PathBuf>,
    /// Device keys and the step-up (ADR 0050 §1.6). Absent: the defaults.
    #[serde(default)]
    pub devices: Option<GatewayDevicesSection>,
    /// The DNS-SD announce (ADR 0050 §2.1). Absent: on when the gateway listens off
    /// loopback.
    #[serde(default)]
    pub announce: Option<GatewayAnnounceSection>,
    /// The address people's browsers reach the gateway at (`https://plant.example:8445`):
    /// the base of the redirect URI of an OIDC sign-in method (ADR 0060 §1). Default:
    /// `mcp.public_url`.
    #[serde(default)]
    pub public_url: Option<String>,
    /// Company sign-in seeded from this file (ADR 0060 §6). The methods live in the users
    /// store; one named here is applied when the file adds or changes it.
    #[serde(default)]
    pub sign_in: Option<GatewaySignInSection>,
    /// A second listener for a tunnel's connector on this host (ADR 0080). Absent: none.
    #[serde(default)]
    pub tunnel: Option<GatewayTunnelSection>,
    /// The HTML pages of Studio's views (ADR 0058). Absent: the defaults.
    #[serde(default)]
    pub artifacts: GatewayArtifactsSection,
}

/// `gateway.tunnel` (ADR 0080): plain HTTP on a loopback address for `cloudflared`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GatewayTunnelSection {
    /// Default `127.0.0.1:8446`.
    #[serde(default = "default_tunnel_listen")]
    pub listen: std::net::SocketAddr,
    /// The public name people reach the tunnel at (`plant.example.com`).
    pub hostname: String,
    /// The Cloudflare Access application in front of that name.
    #[serde(default)]
    pub access: Option<GatewayTunnelAccessSection>,
    /// `true`: no Access, on purpose: anyone on the internet reaches the log-in. Needed
    /// when `access` is absent, so that nobody gets there by leaving it out.
    #[serde(default)]
    pub without_access: bool,
}

/// `gateway.tunnel.access`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GatewayTunnelAccessSection {
    /// `https://<team>.cloudflareaccess.com`.
    pub team_url: String,
    /// The AUD tags of the applications that may let a request through.
    pub audiences: Vec<String>,
    /// `true`: Claude's cloud connector (`gateway.mcp`) works through the tunnel. What its
    /// servers call passes without Access; the sign-in page stays behind it.
    #[serde(default)]
    pub mcp_without_access: bool,
}

fn default_tunnel_listen() -> std::net::SocketAddr {
    std::net::SocketAddr::from(([127, 0, 0, 1], 8446))
}

impl GatewayTunnelSection {
    /// As the gateway takes it, checked.
    pub fn config(&self) -> Result<wyrm_gateway::TunnelConfig, Error> {
        if self.access.is_some() == self.without_access {
            return Err(
                "gateway.tunnel: set access (Cloudflare Access), or without_access: true to let \
                 anyone on the internet reach the log-in"
                    .into(),
            );
        }
        let cfg = wyrm_gateway::TunnelConfig {
            listen: self.listen,
            hostname: self.hostname.clone(),
            access: self.access.as_ref().map(|a| wyrm_gateway::AccessConfig {
                team_url: a.team_url.clone(),
                audiences: a.audiences.clone(),
                mcp_without_access: a.mcp_without_access,
            }),
        };
        cfg.validate().map_err(|e| format!("gateway: {e}"))?;
        Ok(cfg)
    }
}

/// `gateway.artifacts` (ADR 0058, decision 7).
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GatewayArtifactsSection {
    /// `false`: Studio lets no HTML page of a view set a value or run an action on this
    /// site, whatever the page's project allows (default true). Announced as
    /// `artifact_writes` of `GET /api/info`; the rights of the person hold either way.
    pub writes: bool,
}

impl Default for GatewayArtifactsSection {
    fn default() -> Self {
        Self { writes: true }
    }
}

/// `gateway.sign_in` (ADR 0060 §6).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GatewaySignInSection {
    #[serde(default)]
    pub methods: Vec<SignInMethodSection>,
    /// `"on"`, `"admins_only"` or `"off"`. Absent: on, and admins_only once a method
    /// exists.
    #[serde(default)]
    pub local: Option<String>,
}

/// One of `gateway.sign_in.methods`. `kind` `"oidc"` reads `issuer`, `client_id`,
/// `client_secret_file`, `scopes`, `name_claim`, `groups_claim`, `recheck_h`; `"ldap"`
/// reads `urls`, `tls`, `bind_dn`, `bind_password_file`, `user_base`, `user_filter`,
/// `groups`, `group_base`, `nested`, `timeout_s`. A secret is only ever a file.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignInMethodSection {
    pub id: String,
    pub kind: String,
    pub label: String,
    #[serde(default)]
    pub reauth_days: Option<u32>,
    #[serde(default)]
    pub role_map: Vec<SignInRoleSection>,
    /// Roots of a private CA (PEM file) for the IdP or the directory.
    #[serde(default)]
    pub ca_file: Option<PathBuf>,
    #[serde(default)]
    pub issuer: Option<String>,
    #[serde(default)]
    pub client_id: Option<String>,
    #[serde(default)]
    pub client_secret_file: Option<PathBuf>,
    #[serde(default)]
    pub scopes: Option<Vec<String>>,
    #[serde(default)]
    pub name_claim: Option<String>,
    #[serde(default)]
    pub groups_claim: Option<String>,
    #[serde(default)]
    pub recheck_h: Option<u32>,
    #[serde(default)]
    pub urls: Option<Vec<String>>,
    #[serde(default)]
    pub tls: Option<String>,
    #[serde(default)]
    pub bind_dn: Option<String>,
    #[serde(default)]
    pub bind_password_file: Option<PathBuf>,
    #[serde(default)]
    pub user_base: Option<String>,
    #[serde(default)]
    pub user_filter: Option<String>,
    #[serde(default)]
    pub groups: Option<String>,
    #[serde(default)]
    pub group_base: Option<String>,
    #[serde(default)]
    pub nested: Option<bool>,
    #[serde(default)]
    pub timeout_s: Option<u32>,
    /// `false`: kept, offered to nobody (ADR 0060 §2.6); absent: on.
    #[serde(default)]
    pub enabled: Option<bool>,
    /// The identity attributes the method reads (ADR 0061); absent: none.
    #[serde(default)]
    pub attributes: Vec<SignInAttrSection>,
    /// OIDC: where the mapped claims are read (ADR 0061); absent: the ID token.
    #[serde(default)]
    pub attributes_from: Option<String>,
    /// OIDC: the hosts a picture URL may be fetched from; absent: none, no fetch.
    #[serde(default)]
    pub picture_hosts: Vec<String>,
}

/// One row of a method's `attributes` (ADR 0061 §2.1).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignInAttrSection {
    pub name: String,
    pub from: String,
    /// The type's name; absent: text.
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub field: Option<String>,
    #[serde(default)]
    pub transform: Option<String>,
}

impl SignInMethodSection {
    /// The attribute mapping of the file's method; `None` when it maps nothing.
    fn mapping(&self, at: &str) -> Result<Option<wyrm_gateway::signin::attrs::AttrMapping>, Error> {
        use wyrm_gateway::signin::attrs as a;
        let rows = self
            .attributes
            .iter()
            .map(|r| {
                let kind = match r.kind.as_deref() {
                    None => a::AttrType::Text,
                    Some(t) => wyrm_core::named::parse(t)
                        .map_err(|e| format!("{at}: attributes {}: type: {e}", r.name))?,
                };
                let transform = match r.transform.as_deref() {
                    None => None,
                    Some(t) => Some(
                        wyrm_core::named::parse(t)
                            .map_err(|e| format!("{at}: attributes {}: transform: {e}", r.name))?,
                    ),
                };
                Ok(a::AttrRow {
                    name: r.name.clone(),
                    from: r.from.clone(),
                    kind,
                    field: r.field.clone(),
                    transform,
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let from = match self.attributes_from.as_deref() {
            None => a::AttrSource::IdToken,
            Some(f) => {
                wyrm_core::named::parse(f).map_err(|e| format!("{at}: attributes_from: {e}"))?
            }
        };
        Ok(a::AttrMapping {
            rows,
            from,
            picture_hosts: self.picture_hosts.clone(),
        }
        .normalized())
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignInRoleSection {
    pub group: String,
    pub role: String,
}

/// A secret file of a sign-in method: one line, at most 1024 bytes; never printed.
fn sign_in_secret(
    what: &str,
    path: &std::path::Path,
) -> Result<wyrm_gateway::signin::Secret, Error> {
    let raw = zeroize::Zeroizing::new(
        std::fs::read_to_string(path).map_err(|e| format!("{what} {}: {e}", path.display()))?,
    );
    let secret = raw.trim_end_matches(['\r', '\n']);
    if secret.is_empty() || secret.len() > 1024 {
        return Err(format!("{what} {}: 1 to 1024 bytes", path.display()).into());
    }
    Ok(wyrm_gateway::signin::Secret(zeroize::Zeroizing::new(
        secret.to_owned(),
    )))
}

impl SignInMethodSection {
    fn seed(&self) -> Result<wyrm_gateway::SeedMethod, Error> {
        use wyrm_gateway::signin::store as st;
        let at = format!("gateway.sign_in.methods {}", self.id);
        let need =
            |v: &Option<String>, k: &str| v.clone().ok_or_else(|| format!("{at}: {k} is required"));
        let ca_pem = match &self.ca_file {
            Some(p) => Some(
                std::fs::read_to_string(p)
                    .map_err(|e| format!("{at}: ca_file {}: {e}", p.display()))?,
            ),
            None => None,
        };
        let role_map = self
            .role_map
            .iter()
            .map(|r| st::RoleMap {
                group: r.group.clone(),
                role: r.role.clone(),
            })
            .collect();
        let reauth_days = self.reauth_days.unwrap_or(st::DEFAULT_REAUTH_DAYS);
        let secret_of = |file: &Option<PathBuf>, k: &str| match file {
            Some(p) => sign_in_secret(&format!("{at}: {k}"), p).map(Some),
            None => Ok(None),
        };
        let (method, secret) = match self.kind.as_str() {
            "oidc" => (
                st::Method::Oidc(st::Oidc {
                    id: self.id.clone(),
                    label: self.label.clone(),
                    issuer: need(&self.issuer, "issuer")?,
                    client_id: need(&self.client_id, "client_id")?,
                    secret: Vec::new(),
                    secret_at: 0,
                    scopes: self.scopes.clone().unwrap_or_else(st::default_scopes),
                    name_claim: self
                        .name_claim
                        .clone()
                        .unwrap_or_else(|| st::DEFAULT_NAME_CLAIM.into()),
                    groups_claim: self
                        .groups_claim
                        .clone()
                        .unwrap_or_else(|| st::DEFAULT_GROUPS_CLAIM.into()),
                    recheck_h: self.recheck_h.unwrap_or(st::DEFAULT_RECHECK_H),
                    reauth_days,
                    role_map,
                    ca_pem,
                    seed: None,
                    off: !self.enabled.unwrap_or(true),
                    attributes: self.mapping(&at)?.map(Box::new),
                }),
                secret_of(&self.client_secret_file, "client_secret_file")?,
            ),
            "ldap" => (
                st::Method::Ldap(st::Ldap {
                    id: self.id.clone(),
                    label: self.label.clone(),
                    urls: self.urls.clone().unwrap_or_default(),
                    tls: match self.tls.as_deref() {
                        None => st::LdapTls::Ldaps,
                        Some(t) => {
                            wyrm_core::named::parse(t).map_err(|e| format!("{at}: tls: {e}"))?
                        }
                    },
                    ca_pem,
                    bind_dn: need(&self.bind_dn, "bind_dn")?,
                    secret: Vec::new(),
                    secret_at: 0,
                    user_base: need(&self.user_base, "user_base")?,
                    user_filter: self
                        .user_filter
                        .clone()
                        .unwrap_or_else(|| st::DEFAULT_USER_FILTER.into()),
                    groups: match self.groups.as_deref() {
                        None => st::GroupsBy::MemberOf,
                        Some(g) => {
                            wyrm_core::named::parse(g).map_err(|e| format!("{at}: groups: {e}"))?
                        }
                    },
                    nested: self.nested.unwrap_or(true),
                    timeout_s: self.timeout_s.unwrap_or(st::DEFAULT_TIMEOUT_S),
                    reauth_days,
                    role_map,
                    seed: None,
                    group_base: self.group_base.clone(),
                    off: !self.enabled.unwrap_or(true),
                    attributes: self.mapping(&at)?.map(Box::new),
                }),
                secret_of(&self.bind_password_file, "bind_password_file")?,
            ),
            other => return Err(format!("{at}: kind {other:?} is not oidc or ldap").into()),
        };
        method.check().map_err(|e| format!("{at}: {e}"))?;
        Ok(wyrm_gateway::SeedMethod { method, secret })
    }
}

impl GatewaySection {
    /// `gateway.public_url` and `gateway.sign_in` as the gateway takes them; the secret
    /// files are read here, once per start.
    pub fn sign_in_config(&self) -> Result<wyrm_gateway::SignInConfig, Error> {
        let s = self.sign_in.clone().unwrap_or_default();
        Ok(wyrm_gateway::SignInConfig {
            public_url: self.public_url.clone(),
            methods: s
                .methods
                .iter()
                .map(SignInMethodSection::seed)
                .collect::<Result<_, _>>()?,
            local: match s.local.as_deref() {
                None => None,
                Some(m) => Some(
                    wyrm_core::named::parse(m)
                        .map_err(|e| format!("gateway.sign_in.local: {e}"))?,
                ),
            },
        })
    }
}

/// `gateway.tls`: where the gateway's certificate comes from when no files are named.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GatewayTls {
    /// Issued by the broker from its own site CA (ADR 0051 §3).
    SiteCa,
}

impl GatewaySection {
    /// The certificate chain and key the gateway serves (PEM): `tls_cert` and `tls_key`
    /// when both are set, `data_dir/gateway/tls.{pem,key}` for `tls: "site_ca"`, else
    /// `None` (plain HTTP on loopback). The one place every reader takes them from.
    pub fn tls_files(&self, data_dir: &std::path::Path) -> Option<(PathBuf, PathBuf)> {
        match (&self.tls_cert, &self.tls_key, self.tls) {
            (Some(c), Some(k), _) => Some((c.clone(), k.clone())),
            (_, _, Some(GatewayTls::SiteCa)) => Some(gateway_tls::files(data_dir)),
            _ => None,
        }
    }
}

/// `gateway.devices` (ADR 0050 §1.6).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GatewayDevicesSection {
    /// `false` refuses device logins and keeps the records (default true).
    #[serde(default)]
    pub enabled: Option<bool>,
    /// Devices that can log in, per user, 1 … 20 (default 5).
    #[serde(default)]
    pub max_per_user: Option<u32>,
    /// A device sees the password at least this often, 1 … 365 days (default 30).
    #[serde(default)]
    pub password_every_days: Option<u32>,
    /// Studio's idle lock may be set up to this, 1 … 1440 minutes (default 30).
    #[serde(default)]
    pub idle_lock_max_min: Option<u32>,
    /// `"config"`: every request at `config` level needs a session confirmed in the last
    /// 5 minutes; `"none"` (default).
    #[serde(default)]
    pub step_up: Option<String>,
    /// A screen PIN or a computer's login password may stand in for biometrics (default
    /// false).
    #[serde(default)]
    pub allow_device_credential: Option<bool>,
    /// Origins a device key may sign for (`https://host[:port]`); default the names of
    /// the gateway's certificate on its port. List the standby's too when it has its own.
    #[serde(default)]
    pub origins: Vec<String>,
}

/// `gateway.announce` (ADR 0050 §2.1).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GatewayAnnounceSection {
    /// Default true; hardened sites turn it off.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Interface names to announce on (default: those the gateway listens on).
    #[serde(default)]
    pub interfaces: Vec<String>,
    /// The other gateway of a standby pair, `host:port` (default: the host of
    /// `standby.peer` with this gateway's port).
    #[serde(default)]
    pub pair: Option<String>,
}

impl GatewayDevicesSection {
    /// The policy the gateway runs with, bounds checked.
    pub fn policy(&self) -> Result<wyrm_gateway::DevicePolicy, Error> {
        let d = wyrm_gateway::DevicePolicy::default();
        let within = |what: &str, v: Option<u32>, lo: u32, hi: u32, def: u64| match v {
            None => Ok(def),
            Some(v) if (lo..=hi).contains(&v) => Ok(v.into()),
            Some(v) => Err(format!("gateway.devices.{what}: {v} is not in {lo} … {hi}")),
        };
        let step_up = match self.step_up.as_deref() {
            None | Some("none") => wyrm_gateway::StepUp::None,
            Some("config") => wyrm_gateway::StepUp::Config,
            Some(o) => {
                return Err(format!("gateway.devices.step_up: {o:?} is not config or none").into())
            }
        };
        for o in &self.origins {
            if wyrm_gateway::devices::parse_origin(o).is_none() {
                return Err(
                    format!("gateway.devices.origins: {o:?} is not scheme://host[:port]").into(),
                );
            }
        }
        Ok(wyrm_gateway::DevicePolicy {
            enabled: self.enabled.unwrap_or(d.enabled),
            max_per_user: within(
                "max_per_user",
                self.max_per_user,
                1,
                20,
                d.max_per_user as u64,
            )? as usize,
            password_every_days: within(
                "password_every_days",
                self.password_every_days,
                1,
                365,
                d.password_every_days,
            )?,
            idle_lock_max_min: within(
                "idle_lock_max_min",
                self.idle_lock_max_min,
                1,
                1440,
                d.idle_lock_max_min,
            )?,
            step_up,
            allow_device_credential: self.allow_device_credential.unwrap_or(false),
            origins: self.origins.clone(),
            ..d
        })
    }
}

/// The DER of the CA the gateway's certificate chains to (ADR 0050 §2): `tls_ca`, else the
/// last certificate of `tls_cert` when it holds a chain, else the site CA when it issued the
/// gateway's certificate. `None` without TLS or when none of these is known. Never creates
/// a CA. The one source of `ca_fp` (`/api/info`), the `fp` TXT key and `wyrmd ca
/// fingerprint`.
pub fn gateway_ca(cfg: &Config) -> Option<Vec<u8>> {
    use rustls_pki_types::pem::PemObject;
    use rustls_pki_types::CertificateDer;
    let g = cfg.gateway.as_ref()?;
    let certs = |path: &std::path::Path| -> Vec<Vec<u8>> {
        CertificateDer::pem_file_iter(path)
            .map(|it| it.filter_map(Result::ok).map(|c| c.to_vec()).collect())
            .unwrap_or_default()
    };
    if let Some(ca) = &g.tls_ca {
        return certs(ca).into_iter().next();
    }
    let (cert, _) = g.tls_files(&cfg.data_dir)?;
    let chain = certs(&cert);
    if chain.len() > 1 {
        return chain.last().cloned();
    }
    let leaf = chain.first()?;
    let site = certs(&cfg.data_dir.join("pki").join("ca.pem"))
        .into_iter()
        .next()?;
    let (_, l) = x509_parser::parse_x509_certificate(leaf).ok()?;
    let (_, c) = x509_parser::parse_x509_certificate(&site).ok()?;
    (l.issuer().as_raw() == c.subject().as_raw()
        && l.verify_signature(Some(c.public_key())).is_ok())
    .then_some(site)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GatewayMcpSection {
    /// The gateway as Claude reaches it: `https://broker.example[:port]`.
    pub public_url: String,
    /// Redirect URIs a client may register; default Claude's callbacks and
    /// `"loopback"` (MCP clients on the person's computer).
    #[serde(default)]
    pub redirect_uris: Option<Vec<String>>,
    /// Access token lifetime, 60 … 3600 s (default 3600).
    #[serde(default)]
    pub access_ttl_s: Option<u64>,
    /// Refresh token lifetime in days, 1 … 365 (default 30).
    #[serde(default)]
    pub refresh_days: Option<u64>,
}

fn default_gateway_admin() -> String {
    "admin".into()
}

pub const GATEWAY_ADMIN_PASSWORD_ENV: &str = "WYRM_GATEWAY_ADMIN_PASSWORD";

/// Brokers of other sites. Each side trusts the other's CA only on the QUIC
/// broker link; the generated ACL lets an upstream site read our
/// `downstream/**` and `dataflows/**` (no `~set`/`~act` queries: the ACL drops them)
/// and lets a downstream site serve its own `wy/<site>/**` (ADR 0007).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeersSection {
    /// QUIC listener for downstream brokers (`quic/0.0.0.0:7448`); it
    /// trusts this broker's CA alone (ADR 0015).
    #[serde(default)]
    pub listen: Option<String>,
    /// QUIC listener without client certificates where a downstream broker
    /// asks for its certificate (`quic/0.0.0.0:7450`, ADR 0015); needs
    /// `listen`.
    #[serde(default)]
    pub enroll: Option<String>,
    /// Sites this broker connects to.
    #[serde(default)]
    pub upstream: Vec<UpstreamPeer>,
    /// Sites that connect to this broker.
    #[serde(default)]
    pub downstream: Vec<DownstreamPeer>,
    /// Max rate of `~val` samples sent over QUIC (Hz); none = all. Zenoh
    /// 1.10 keeps one budget per rule and connection, so all points share it.
    #[serde(default)]
    pub upstream_val_hz: Option<f64>,
}

/// Link packages (ADR 0011).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackagesSection {
    /// Index for "Install Link ▸ from Repository", JSON
    /// `[{name, version, description, url, sha256}]` (as DSA's
    /// `linkRepositoryUrl`); https, or http to loopback. `"official"`: the
    /// index of this project's link releases (ADR 0043). Unset: the
    /// official one, as a released broker has no links of its own (ADR 0083); a
    /// build that carries links reads it only for the package of a link that
    /// is here already and whose driver it lacks. Empty (`""`): the broker
    /// never fetches one.
    #[serde(default)]
    pub repository: Option<String>,
    /// Days a replaced package version and the restore points of its links
    /// are kept for a rollback (ADR 0048); 1 to 365.
    #[serde(default = "default_keep_previous_days")]
    pub keep_previous_days: u32,
    /// A read-only directory with `seed.json` and link packages (ADR 0051
    /// §1): on its first start the broker installs each listed package as
    /// `install_zip` does and writes `data_dir/seed.done`. Unset: no seed.
    #[serde(default)]
    pub seed_dir: Option<PathBuf>,
}

impl PackagesSection {
    /// The index whose packages `sys/links` offers.
    pub(super) fn index(&self) -> Option<String> {
        match &self.repository {
            None if embedded::carries_links() => None,
            _ => self.missing_from(),
        }
    }

    /// Where the package of a link comes from whose driver this build does not have.
    pub(super) fn missing_from(&self) -> Option<String> {
        let set = self.repository.as_deref();
        wyrm_admin::official::repository_url(Some(set.unwrap_or(wyrm_link_sdk::official::KEYWORD)))
    }
}

fn default_keep_previous_days() -> u32 {
    7
}

impl Default for PackagesSection {
    fn default() -> Self {
        Self {
            repository: None,
            keep_previous_days: default_keep_previous_days(),
            seed_dir: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpstreamPeer {
    pub site: String,
    /// `quic/<host>:<port>`; the host must be a SAN of its broker certificate.
    pub endpoint: String,
    /// CA certificate (PEM) of that site.
    pub ca: PathBuf,
    /// The certificate that site issued for this broker (its
    /// `data_dir/peers/<this site>/broker.pem`) and its key (`broker.key`).
    pub cert: PathBuf,
    pub key: PathBuf,
    /// Its users may run `config` actions on our site: `sys`, links, flows
    /// and storage (ADR 0018); `write` on links, flows and storage they
    /// always have.
    #[serde(default)]
    pub allow_config: bool,
    /// Its dataflows may run `config` actions on our `sys` and `downstream` (ADR 0075): this
    /// broker trusts its flow key there. In force only with `allow_config`.
    #[serde(default)]
    pub allow_flow_config: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DownstreamPeer {
    /// Its certificate (`broker:<site>`) is issued into
    /// `data_dir/peers/<site>/` at start (ADR 0015).
    pub site: String,
    /// Sites that broker relays from further down (a chain `plant → edge →
    /// here`: edge has `via: ["plant"]`). It may serve their keys, and this
    /// broker's upstream may read them.
    #[serde(default)]
    pub via: Vec<String>,
}

impl PeersSection {
    pub(super) fn is_empty(&self) -> bool {
        self.upstream.is_empty() && self.downstream.is_empty()
    }

    pub(super) fn validate(&self, own_site: &str) -> Result<(), Error> {
        let quic = |what: &str, ep: &str| -> Result<(), Error> {
            if !ep.starts_with("quic/") || ep.contains(['#', '?']) {
                return Err(format!("{what} {ep}: expected quic/<host>:<port>").into());
            }
            Ok(())
        };
        let path = |what: &str, p: &std::path::Path| -> Result<(), Error> {
            // Endpoint parameters are `;`-separated.
            if p.to_str().is_none_or(|s| s.contains([';', '#', '?'])) {
                return Err(
                    format!("{what} {}: path must be UTF-8 without ; # ?", p.display()).into(),
                );
            }
            Ok(())
        };
        let mut seen = std::collections::HashSet::new();
        for (site, kind) in self
            .upstream
            .iter()
            .map(|u| (&u.site, "upstream"))
            .chain(self.downstream.iter().map(|d| (&d.site, "downstream")))
        {
            wyrm_core::keyspace::validate_segment(site)
                .map_err(|e| format!("peers.{kind} site: {e}"))?;
            if site == own_site || !seen.insert(site.clone()) {
                return Err(format!("peers.{kind}: site {site} repeated or own").into());
            }
        }
        for u in &self.upstream {
            quic("peers.upstream endpoint", &u.endpoint)?;
            path("peers.upstream ca", &u.ca)?;
            path("peers.upstream cert", &u.cert)?;
            path("peers.upstream key", &u.key)?;
            // ADR 0075: a flow's requests to `sys` are those `allow_config` lets in
            if u.allow_flow_config && !u.allow_config {
                return Err(format!(
                    "peers.upstream {}: allow_flow_config needs allow_config",
                    u.site
                )
                .into());
            }
        }
        for d in &self.downstream {
            for v in &d.via {
                wyrm_core::keyspace::validate_segment(v)
                    .map_err(|e| format!("peers.downstream {} via: {e}", d.site))?;
                if v == own_site || !seen.insert(v.clone()) {
                    return Err(format!(
                        "peers.downstream {} via: site {v} repeated, own or a peer",
                        d.site
                    )
                    .into());
                }
            }
        }
        if let Some(ep) = &self.enroll {
            quic("peers.enroll", ep)?;
            if self.listen.is_none() {
                return Err("peers.enroll needs peers.listen".into());
            }
        }
        match (&self.listen, self.downstream.is_empty()) {
            (Some(ep), _) => quic("peers.listen", ep)?,
            (None, false) => return Err("peers.downstream needs peers.listen".into()),
            (None, true) => {}
        }
        if let Some(hz) = self.upstream_val_hz {
            if !(hz.is_finite() && hz > 0.0) {
                return Err("peers.upstream_val_hz: expected > 0".into());
            }
        }
        Ok(())
    }

    pub(super) fn peer_config(&self) -> PeerConfig {
        PeerConfig {
            peers: wyrm_admin::acl::Peers {
                upstream: self.upstream.iter().map(|u| u.site.clone()).collect(),
                downstream: self.downstream.iter().map(|d| d.site.clone()).collect(),
                via: self
                    .downstream
                    .iter()
                    .filter(|d| !d.via.is_empty())
                    .map(|d| (d.site.clone(), d.via.clone()))
                    .collect(),
                enroll: self.enroll.is_some(),
                standby: self.listen.is_some(),
                config_from: self
                    .upstream
                    .iter()
                    .filter(|u| u.allow_config)
                    .map(|u| u.site.clone())
                    .collect(),
                flow_config_from: self
                    .upstream
                    .iter()
                    .filter(|u| u.allow_config && u.allow_flow_config)
                    .map(|u| u.site.clone())
                    .collect(),
            },
            upstream: self
                .upstream
                .iter()
                .map(|u| UpstreamConf {
                    site: u.site.clone(),
                    endpoint: u.endpoint.clone(),
                    ca: u.ca.clone(),
                    cert: u.cert.clone(),
                    key: u.key.clone(),
                    allow_config: u.allow_config,
                    allow_flow_config: u.allow_flow_config,
                })
                .collect(),
            listen: self.listen.is_some(),
            listen_port: self
                .listen
                .as_deref()
                .and_then(|ep| ep.rsplit_once(':'))
                .and_then(|(_, p)| p.parse().ok()),
            enroll: self.enroll.is_some(),
        }
    }
}
