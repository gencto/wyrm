//! WYRM user gateway (wiki "Користувачі — gateway чи mTLS"): HTTP(S) + WS
//! server that holds user sessions, mints a fresh `ptok` per request from
//! the user's roles, proxies list/subscribe/set/invoke into Zenoh and
//! filters every sample and child by the user's grants.
//!
//! Bodies and frames are canonical CBOR (`wyrm_core::Value`), never JSON.
//!
//! * `POST /api/login` `{user, password}` → `{session, exp}`
//! * `GET /api/me` → `{sub, roles, grants, max, exp, site, reach, admin}` (`reach`:
//!   [`reach`], ADR 0062); the WebSocket op `me` streams the same document
//! * `POST /api/ws-ticket` (bearer session) → `{ticket, exp}`: single use,
//!   30 s, so the long-lived session never appears in a URL
//! * `GET /api/ws?ticket=…` (or `Authorization: Bearer`) — binary CBOR
//!   frames (64 KiB each), see [`ws`]; both only for a person's own login
//!   (password or device, [`Amr::is_person`]), else 403 `person_required`
//! * `POST /api/invoke?key=…&action=…` (bearer session), body = CBOR `args`
//!   → `{result}`: one invoke of an action with an `editor: file` parameter
//!   whose arguments do not fit a frame (64 MiB, ADR 0011); key, grant and
//!   the file parameter are checked before the body is read
//! * user management (`config` on `wy/<site>/sys/**`): `GET|POST /api/users`,
//!   `POST /api/users/{name}/password|roles|disabled`, `DELETE /api/users/{name}`
//! * `GET /api/info` (public): what a log-in page needs before a login (ADR 0050 §2.2)
//! * device keys and the step-up (ADR 0050 §1): see [`devices`]

#![forbid(unsafe_code)]

pub mod approve;
mod client;
mod cut;
pub mod devices;
mod http;
mod limit;
#[cfg(feature = "mcp")]
mod mcp;
pub mod oauth;
mod overlay;
mod pages;
pub mod pool;
pub mod reach;
pub mod refusals;
pub mod rng;
pub mod roles;
pub mod session;
pub mod setup;
pub mod signin;
pub mod tunnel;
pub mod users;
pub mod viewers;
pub mod ws;

pub use client::{viewer_request, ClientAddr, Via};
pub use cut::{Cut, Rights};
pub use devices::{DevicePolicy, StepUp};
pub use oauth::McpConfig;
pub use roles::{with_grant, Grants, RoleTable};
pub use session::{Amr, SessionClaims};
pub use setup::SetupError;
pub use signin::store::{LocalMode, Method};
pub use signin::{SeedMethod, SignInConfig};
pub use tunnel::{AccessConfig, TunnelConfig};

use ed25519_dalek::{SigningKey, VerifyingKey};
use session::SessionKey;
use std::future::Future;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tokio::sync::{watch, Semaphore};
use tracing::{info, warn};
use users::{Op, User, UserDb};
use wyrm_core::Perm;
use wyrm_state::Store;
use zeroize::Zeroizing;

/// Lifetime of a minted `ptok` (wiki: 5 min).
pub const PTOK_TTL: Duration = Duration::from_secs(300);
/// Default session lifetime.
pub const SESSION_TTL: Duration = Duration::from_secs(8 * 3600);
/// Failed logins per user and address in [`LOGIN_WINDOW`].
pub const LOGIN_FAILURES: usize = 5;
pub const LOGIN_WINDOW: Duration = Duration::from_secs(60);
/// `GET /api/info` requests per address and minute.
pub const INFO_PER_MIN: u32 = 60;
/// `POST /api/device/challenge` requests per address and minute.
pub const CHALLENGES_PER_MIN: u32 = 30;
/// How often an open socket reads its user again (the default of
/// [`GatewayConfig::recheck`]).
pub const RECHECK: Duration = Duration::from_secs(15);
/// The oldest Studio this gateway serves (`min_studio` of `/api/info`).
pub const MIN_STUDIO: &str = "1.0.0";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("state: {0}")]
    State(#[from] wyrm_state::StateError),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("config: {0}")]
    Config(String),
    #[error("{0}")]
    Rejected(String),
    #[error("{0}")]
    NotFound(String),
    /// A refusal a client acts on by its code (`already_asked`).
    #[error("{0}")]
    Conflict(&'static str),
}

pub type Result<T, E = Error> = core::result::Result<T, E>;

#[derive(Debug, Clone)]
pub struct GatewayConfig {
    pub site: String,
    /// Holds `users/` (WAL + snapshot) and `gateway.key`.
    pub dir: PathBuf,
    pub listen: SocketAddr,
    /// `(certificate chain PEM, private key PEM)`. Required unless `listen`
    /// is a loopback address.
    pub tls: Option<(PathBuf, PathBuf)>,
    pub session_ttl: Duration,
    pub roles: RoleTable,
    /// WAL head anchor of the user store (another medium; see
    /// `wyrm_state::Store::with_anchor`).
    pub anchor: Option<PathBuf>,
    /// Create the anchor from the current head (operator step).
    pub anchor_init: bool,
    /// Downstream sites (peers, ADR 0007) users may reach through this
    /// gateway, under the same roles as the own site (`wy/<d>/x` is checked
    /// as `wy/<site>/x`). Writes carry a token for that site, which it
    /// trusts through its upstream as far as it allows (ADR 0018).
    pub downstream_sites: Vec<String>,
    /// The remote MCP endpoint `/mcp` with its OAuth 2.1 server (ADR 0041
    /// stage B); `None` = off.
    pub mcp: Option<McpConfig>,
    /// Device keys and the step-up (ADR 0050 §1.6).
    pub devices: DevicePolicy,
    /// What `GET /api/info` tells beyond the site (ADR 0050 §2.2).
    pub info: InfoConfig,
    /// Company sign-in (ADR 0060): methods seeded from the file, the public address.
    pub sign_in: SignInConfig,
    /// Whether an HTML page of a view may ask to set values on this site (ADR 0058,
    /// decision 7): `artifact_writes` of `GET /api/info`, which the page's host keeps.
    pub artifact_writes: bool,
    /// How often an open socket reads its user again (revocation, role changes, the
    /// `me` stream): [`RECHECK`].
    pub recheck: Duration,
    /// The second listener, for a tunnel's connector on this host (ADR 0080).
    pub tunnel: Option<TunnelConfig>,
}

/// The parts of `GET /api/info` the broker knows (ADR 0050 §2).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InfoConfig {
    /// DER of the CA the gateway's certificate chains to: `ca` and `ca_fp` (for a client
    /// that pins it after a person compared the code).
    pub ca: Option<Vec<u8>>,
    /// The other broker of a standby pair, `host:port` of its gateway.
    pub pair: Option<String>,
    /// The upstream sites of this broker.
    pub up: Vec<String>,
}

impl GatewayConfig {
    /// Defaults: no TLS, 8 h sessions, the wiki's example roles.
    pub fn new(site: impl Into<String>, dir: impl Into<PathBuf>, listen: SocketAddr) -> Self {
        Self {
            site: site.into(),
            dir: dir.into(),
            listen,
            tls: None,
            session_ttl: SESSION_TTL,
            roles: RoleTable::default(),
            anchor: None,
            anchor_init: false,
            downstream_sites: Vec::new(),
            mcp: None,
            devices: DevicePolicy::default(),
            info: InfoConfig::default(),
            sign_in: SignInConfig::default(),
            artifact_writes: true,
            recheck: RECHECK,
            tunnel: None,
        }
    }
}

/// Room a user's token keeps for the key of its request (its one grant) when the gateway
/// bounds the user's grants ([`Gateway::token_fits`]).
const REQUEST_KEY_ROOM: usize = 4096;

/// Per-request tokens of one user: for the own site, and for a downstream
/// site with the own-site grants rewritten to it (`wy/<site>/…` →
/// `wy/<d>/…`, `wy/**` as it is) and the subject `user:<name>@<site>`
/// (ADR 0018). No token for other sites.
pub struct UserTokens {
    site: String,
    signing: SigningKey,
    sub: String,
    grants: Vec<wyrm_core::ptok::Grant>,
    max: Perm,
    downstream: Vec<String>,
    /// Of a session for one project: a token gives no more than it, and an action token
    /// says that the caller has no right on any other key.
    cut: Option<Arc<Cut>>,
}

impl UserTokens {
    fn for_site(&self, site: &str) -> wyrm_client::SigningTokens {
        let tokens = wyrm_client::SigningTokens::new(self.signing.clone(), site)
            .max(self.max)
            .ttl(PTOK_TTL);
        if site == self.site {
            return tokens.subject(&self.sub).grants(self.grants.clone());
        }
        let grants = self
            .grants
            .iter()
            .map(|g| wyrm_core::ptok::Grant {
                k: wyrm_core::ptok::grant_for_site(&g.k, &self.site, site),
                p: g.p,
            })
            .collect();
        tokens
            .subject(format!("{}@{}", self.sub, self.site))
            .grants(grants)
    }
}

impl UserTokens {
    /// A human approval of one step of an agent's plan (ADR 0049): a token for exactly the
    /// request `key`, capped at the `level` the step needs, good only for the request body
    /// that hashes to `body` (claim `args`, spec 04) and for [`approve::APPROVAL_TTL`].
    /// `None`: the site is out of reach or no grant of the user covers the key. The caller
    /// has checked that the user's level on `key` reaches `level`; a grant below it makes a
    /// token the responder refuses, never one that gives more.
    pub fn approval(&self, key: &str, level: Perm, body: [u8; 32]) -> Option<Vec<u8>> {
        use wyrm_client::TokenSource as _;
        let site = key.strip_prefix("wy/")?.split('/').next()?;
        if site != self.site && !self.downstream.iter().any(|d| d == site) {
            return None;
        }
        // a session for one project approves nothing
        if self.cut.is_some() {
            return None;
        }
        self.for_site(site)
            .max(level.min(self.max))
            .ttl(approve::APPROVAL_TTL)
            .bound_to(body)
            .token(key)
    }
}

/// A request the gateway refuses itself: a spec-04 status (≥ `0x20`) and a message.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Refusal {
    pub status: wyrm_core::Status,
    pub message: String,
}

impl Refusal {
    pub(crate) fn new(status: wyrm_core::Status, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }
}

impl wyrm_client::TokenSource for UserTokens {
    fn token(&self, key: &str) -> Option<Vec<u8>> {
        let site = key.strip_prefix("wy/")?.split('/').next()?;
        if site != self.site && !self.downstream.iter().any(|d| d == site) {
            return None;
        }
        let tokens = self.for_site(site);
        let Some(cut) = &self.cut else {
            return tokens.token(key);
        };
        match cut.level(key) {
            Perm::None => None,
            level => tokens.max(self.max.min(level)).auth(Vec::new()).token(key),
        }
    }
}

wyrm_core::name_enum! {
    /// What a request the gateway refused (`AuditEvent::Denied`) was: a WebSocket op
    /// (`ws::op::OpName`, the same names), the approval of an agent's plan, or a
    /// config-level change without its step-up. Its name is the audit record's `op`.
    pub enum DeniedFor as "refused gateway request" without codec {
        Meta => "meta",
        Children => "children",
        List => "list",
        Subscribe => "subscribe",
        Unsubscribe => "unsubscribe",
        Set => "set",
        Invoke => "invoke",
        Check => "check",
        History => "history",
        Doc => "doc",
        Me => "me",
        Approve => "approve",
        ConfirmRequired => "confirm_required",
    }
}

/// Security events for the audit trail. Never carries passwords or tokens.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum AuditEvent {
    LoginOk {
        user: String,
        ip: ClientAddr,
    },
    /// `reason`: `bad_credentials`, `disabled`, `rate_limited` or `setup_code_wrong` (a
    /// wrong code on `/api/setup`, ADR 0051 §3).
    LoginFailed {
        user: String,
        ip: ClientAddr,
        reason: &'static str,
    },
    /// `change`: `add`, `password`, `roles`, `disabled`, `enabled`, `remove`. `by` is
    /// `user:<name>`, or `setup` for the first admin of a setup code (ADR 0051 §3).
    UserChanged {
        by: String,
        user: String,
        change: &'static str,
    },
    /// Refused by the gateway's own grant check (before Zenoh). `repeats` is 0 for a
    /// refusal as it happened; above 0, the record counts the same refusals (user, op,
    /// key) after the first one of a window ([`refusals`], ADR 0062). `key` is
    /// [`refusals::OTHER_KEYS`] for the keys past a user's bound.
    Denied {
        user: String,
        op: DeniedFor,
        key: String,
        repeats: u64,
    },
    /// The user signed an MCP client in (ADR 0041): its name as it registered
    /// and what the person allowed.
    McpGranted {
        user: String,
        client: String,
        write: bool,
        config: bool,
    },
    /// The gateway signed approvals of an agent's plan for the user (ADR 0049): the task
    /// and the request keys of the steps, `skipped` those left out.
    Approved {
        user: String,
        task: String,
        steps: Vec<String>,
        skipped: usize,
    },
    /// A device key was registered (ADR 0050): its id, name and platform, never the key.
    DeviceAdded {
        user: String,
        device: String,
        name: String,
        platform: devices::Platform,
        ip: ClientAddr,
    },
    DeviceLogin {
        user: String,
        device: String,
        ip: ClientAddr,
    },
    /// A device request refused: `code` is the refusal code, or for a bare refusal what was
    /// wrong (`unknown_device`, `bad_signature`, `bad_nonce`, `bad_registration`,
    /// `rate_limited`; `origin_not_allowed` is both). `user` when the device is known.
    DeviceRefused {
        user: Option<String>,
        device: String,
        ip: ClientAddr,
        code: &'static str,
    },
    /// A session confirmed with `method` `device` or `password`; `request` the hex hash the
    /// device signed (empty for the password).
    StepUp {
        user: String,
        method: &'static str,
        request: String,
    },
    DeviceRemoved {
        user: String,
        device: String,
        by: String,
    },
    /// The sign-in methods or the local mode changed (ADR 0060): `change` is `add`,
    /// `edit`, `remove`, `secret`, `local`, `test`; `method` the method's id (the mode's
    /// name for `local`). Never a secret.
    SignInChanged {
        by: String,
        method: String,
        change: &'static str,
    },
    /// A method's attribute mapping changed (ADR 0061): the names it maps now, never a
    /// value (empty: it maps nothing any more).
    SignInAttributes {
        by: String,
        method: String,
        names: Vec<String>,
    },
    /// A person without a role asked for access.
    AccessRequested {
        user: String,
    },
    /// An admin gave a role by hand (answering a request or on the user's page).
    AccessGiven {
        user: String,
        role: String,
        until: Option<u64>,
        by: String,
    },
    AccessDeclined {
        user: String,
        by: String,
    },
    /// A company user's sessions ended: `why` is `recheck_refused` (the IdP refused the
    /// refresh), `not_in_directory`, `disabled_in_directory`, `no_role_left`,
    /// `hand_role_ended`, `admin` (signed out by an admin) or `method_off` (its sign-in
    /// method was turned off).
    SessionsEnded {
        user: String,
        why: &'static str,
    },
    /// A viewer server's record (ADR 0078) changed. `by`: `user:<admin>`, or `viewer:<id>`
    /// for a renewal; `change`: `add`, `enabled`, `disabled`, `remove`, `certificate`.
    ViewerChanged {
        by: String,
        viewer: String,
        change: &'static str,
    },
    /// A session for one project (ADR 0078) was `created` or `ended` by its tab.
    ViewerSession {
        user: String,
        project: String,
        keys: usize,
        write: bool,
        change: &'static str,
        ip: ClientAddr,
    },
}

type AuditHook = Arc<dyn Fn(AuditEvent) + Send + Sync>;

/// An authenticated user, resolved against the store on every request.
#[derive(Debug, Clone)]
pub struct Principal {
    pub name: String,
    pub roles: Vec<String>,
    /// What the session may do: the roles' grants, narrowed for a session of one project.
    pub rights: Rights,
    pub claims: SessionClaims,
}

impl Principal {
    /// The session is a person's own login ([`Amr::is_person`]).
    pub fn is_person(&self) -> bool {
        self.claims.amr.is_person()
    }
}

pub struct Gateway {
    cfg: GatewayConfig,
    users: Mutex<Store<UserDb>>,
    session_key: SessionKey,
    pub(crate) oauth: Option<oauth::OAuth>,
    signing: SigningKey,
    limiter: limit::LoginLimiter,
    /// Bounds concurrent argon2 runs (CPU and ~19 MiB each).
    pub(crate) hashing: Semaphore,
    /// Bounds concurrent `POST /api/invoke` bodies (up to 64 MiB each).
    bulk: Semaphore,
    /// Bounds refused `POST /api/invoke` bodies read to their end (see
    /// `http::refuse`).
    drains: Semaphore,
    /// Users with a `POST /api/invoke` in progress: one each (see
    /// [`Gateway::upload_slot`]).
    uploading: Mutex<std::collections::HashSet<String>>,
    audit: RwLock<Option<AuditHook>>,
    /// Identical refusals counted in a window ([`refusals`]).
    refusals: Mutex<refusals::Refusals>,
    addr: watch::Sender<Option<SocketAddr>>,
    /// Where the tunnel's listener is bound while the gateway serves.
    tunnel_addr: watch::Sender<Option<SocketAddr>>,
    /// The keys of Cloudflare Access (ADR 0080).
    pub(crate) tunnel: tunnel::State,
    /// WebSocket tickets: hex(16 random bytes) → ticket.
    tickets: Mutex<std::collections::HashMap<String, Ticket>>,
    /// Downstream sites reached through this gateway (starts as
    /// `cfg.downstream_sites`; peers added at runtime change it).
    downstream_sites: RwLock<Vec<String>>,
    /// Counts the changes of `downstream_sites` (bumped under its write lock): a value
    /// let through before a change is checked again before it goes out (`ws`).
    sites_gen: AtomicU64,
    /// Other sites' points this site records (ADR 0020), followed while
    /// the gateway serves.
    sites: Arc<watch::Sender<Arc<overlay::Sites>>>,
    /// The ids of this site's agent links (driver `agent`), told by the broker
    /// ([`Gateway::set_agent_links`]): the only links whose tasks the gateway signs
    /// approvals for.
    agent_links: RwLock<Vec<String>>,
    /// Open WebSockets and the request bucket of each user (review GW-2).
    per_user: Mutex<std::collections::HashMap<String, UserUse>>,
    /// Device challenges and step-up hashes (ADR 0050).
    pub(crate) nonces: devices::Nonces,
    /// Step-ups and password checks of sessions after their login.
    pub(crate) fresh: devices::Fresh,
    pub(crate) challenge_limit: limit::RequestLimiter,
    pub(crate) info_limit: limit::RequestLimiter,
    /// The TLS settings every serve takes (`None`: plain HTTP on loopback); a reload
    /// ([`Gateway::reload_tls`]) swaps them for the next connection.
    tls: Option<axum_server::tls_rustls::RustlsConfig>,
    /// What the gateway reads from its certificate: its names (default device origins,
    /// `/api/info` `names`) and its end; swapped with `tls`.
    served: RwLock<Served>,
    /// Upstream sites for `/api/info` (starts as `cfg.info.up`).
    up_sites: RwLock<Vec<String>>,
    /// Held through each setup step ([`Gateway::import_setup`],
    /// [`Gateway::complete_setup`], [`Gateway::settle_setup`]): two right codes at once
    /// make one admin. See [`Gateway::complete_setup`] for why the users store's own lock
    /// is not needed beside it.
    setup: Mutex<()>,
    /// The setup file could not be read at the last look: told once, not at every
    /// `/api/info`, until it is read again.
    setup_unreadable: AtomicBool,
    /// Company sign-in (ADR 0060): the key of its sealed secrets, IdP documents, browser
    /// sign-ins in progress.
    pub(crate) signin: signin::State,
    /// The site's CA for viewer servers (ADR 0078), given by the broker.
    viewer_ca: RwLock<Option<Arc<dyn viewers::ViewerCa>>>,
    /// The sessions for one project (ADR 0078).
    cuts: cut::Cuts,
}

/// What the gateway reads from the certificate it serves.
#[derive(Debug, Clone, Default)]
struct Served {
    /// DNS and IP subject alternative names, lower case.
    names: Vec<String>,
    /// `not_after`, Unix seconds; `None` when it does not parse.
    not_after: Option<i64>,
}

impl Served {
    fn of(pem: &[u8]) -> Self {
        let not_after = x509_parser::pem::parse_x509_pem(pem)
            .ok()
            .and_then(|(_, block)| {
                block
                    .parse_x509()
                    .ok()
                    .map(|c| c.validity().not_after.timestamp())
            });
        Self {
            names: devices::cert_names(pem),
            not_after,
        }
    }
}

/// What one user holds over all their sockets.
struct UserUse {
    sockets: usize,
    tokens: f64,
    at: std::time::Instant,
}

/// WebSockets one user may hold open (review GW-2: tickets bounded only the live ones).
pub const SOCKETS_PER_USER: usize = 8;
/// Requests (one-shots and stream opens) per second over all of a user's sockets, and the
/// burst.
pub const REQUESTS_PER_S: f64 = 100.0;
pub const REQUEST_BURST: f64 = 200.0;
/// Rows one `history` request through the gateway may ask for (review GW-2).
pub const HISTORY_LIMIT: std::num::NonZeroUsize = std::num::NonZeroUsize::MIN.saturating_add(9_999);

/// `q` with its `limit` at most [`HISTORY_LIMIT`] (none asked: the cap). The
/// cap is set on the typed value that alone makes the selector, so no text of
/// the request can raise it (review S2).
pub fn capped_history(mut q: wyrm_client::HistoryQuery) -> wyrm_client::HistoryQuery {
    q.limit = Some(q.limit.map_or(HISTORY_LIMIT, |l| l.min(HISTORY_LIMIT)));
    q
}

/// One of a user's open WebSockets; dropping it frees the place.
pub(crate) struct SocketSlot {
    gw: Arc<Gateway>,
    user: String,
}

impl Drop for SocketSlot {
    fn drop(&mut self) {
        // the request bucket stays: a new socket must not start with a full burst (automated
        // review of aa55e96); idle entries go once their bucket would be full again
        let mut m = self.gw.per_user.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(u) = m.get_mut(&self.user) {
            u.sockets = u.sockets.saturating_sub(1);
        }
    }
}

/// Seconds an empty bucket takes to fill.
const REFILL_S: f64 = REQUEST_BURST / REQUESTS_PER_S;

pub(crate) struct UploadSlot<'a> {
    gw: &'a Gateway,
    user: String,
}

impl Drop for UploadSlot<'_> {
    fn drop(&mut self) {
        self.gw
            .uploading
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&self.user);
    }
}

struct Ticket {
    session: Zeroizing<String>,
    user: String,
    exp: u64,
}

const TICKET_TTL_S: u64 = 30;
/// Live tickets per user; a new one replaces that user's oldest.
const TICKETS_PER_USER: usize = 8;

impl Gateway {
    /// Open the user store and the signing key (`<dir>/gateway.key`, 0600,
    /// created on first start). `hmac_key` keys the WAL chain; the session
    /// MAC key is derived from it.
    pub fn open(cfg: GatewayConfig, hmac_key: &[u8]) -> Result<Arc<Self>> {
        wyrm_core::keyspace::validate_segment(&cfg.site)
            .map_err(|e| Error::Config(format!("site: {e}")))?;
        cfg.roles
            .validate(&cfg.site)
            .map_err(|e| Error::Config(e.to_string()))?;
        if cfg.tls.is_none() && !cfg.listen.ip().is_loopback() {
            return Err(Error::Config(format!(
                "gateway on {} needs TLS (plain HTTP only on loopback)",
                cfg.listen
            )));
        }
        if let Some(t) = &cfg.tunnel {
            t.validate()?;
        }
        let mut users = Store::<UserDb>::open(cfg.dir.join("users"), hmac_key)?;
        if let Some(a) = &cfg.anchor {
            users = if cfg.anchor_init {
                users.init_anchor(a)?
            } else {
                users.with_anchor(a)?
            };
        }
        if cfg.mcp.is_some() && !cfg!(feature = "mcp") {
            return Err(Error::Config(
                "gateway.mcp: this build has no MCP endpoint (feature `mcp`)".into(),
            ));
        }
        let signing = load_or_create_key(&cfg.dir.join("gateway.key"))?;
        let (tls, served) = match &cfg.tls {
            Some((cert, key)) => {
                let read = |p: &Path| {
                    std::fs::read(p).map_err(|e| Error::Config(format!("tls {}: {e}", p.display())))
                };
                let pem = read(cert)?;
                let key = Zeroizing::new(read(key)?);
                let c = http::tls_config(&pem, &key)?;
                (
                    Some(axum_server::tls_rustls::RustlsConfig::from_config(
                        Arc::new(c),
                    )),
                    Served::of(&pem),
                )
            }
            None => (None, Served::default()),
        };
        let gw = Arc::new(Self {
            signin: signin::State::new(hmac_key)?,
            session_key: SessionKey::derive(hmac_key),
            oauth: match &cfg.mcp {
                Some(m) => Some(
                    oauth::OAuth::new(m.clone(), hmac_key)
                        .map_err(|e| Error::Config(e.to_string()))?,
                ),
                None => None,
            },
            signing,
            users: Mutex::new(users),
            limiter: limit::LoginLimiter::new(LOGIN_FAILURES, LOGIN_WINDOW),
            hashing: Semaphore::new(4),
            bulk: Semaphore::new(2),
            drains: Semaphore::new(http::MAX_DRAINS),
            uploading: Mutex::new(Default::default()),
            audit: RwLock::new(None),
            refusals: Mutex::new(Default::default()),
            addr: watch::channel(None).0,
            tunnel_addr: watch::channel(None).0,
            tunnel: tunnel::State::default(),
            tickets: Mutex::new(Default::default()),
            downstream_sites: RwLock::new(cfg.downstream_sites.clone()),
            sites_gen: AtomicU64::new(0),
            sites: Arc::new(watch::channel(Arc::default()).0),
            agent_links: RwLock::new(Vec::new()),
            per_user: Mutex::new(Default::default()),
            nonces: devices::Nonces::new().map_err(|e| Error::Config(e.to_string()))?,
            fresh: Default::default(),
            challenge_limit: limit::RequestLimiter::new(CHALLENGES_PER_MIN, LOGIN_WINDOW),
            info_limit: limit::RequestLimiter::new(INFO_PER_MIN, LOGIN_WINDOW),
            tls,
            served: RwLock::new(served),
            up_sites: RwLock::new(cfg.info.up.clone()),
            setup: Mutex::new(()),
            setup_unreadable: AtomicBool::new(false),
            viewer_ca: RwLock::new(None),
            cuts: cut::Cuts::default(),
            cfg,
        });
        gw.seed_sign_in()?;
        Ok(gw)
    }

    /// A place for one more WebSocket of `user`; `None` at [`SOCKETS_PER_USER`].
    pub(crate) fn socket_slot(self: &Arc<Self>, user: &str) -> Option<SocketSlot> {
        let mut m = self.per_user.lock().unwrap_or_else(|p| p.into_inner());
        if m.len() >= 1024 {
            m.retain(|_, u| u.sockets > 0 || u.at.elapsed().as_secs_f64() < REFILL_S);
        }
        let u = m.entry(user.to_owned()).or_insert(UserUse {
            sockets: 0,
            tokens: REQUEST_BURST,
            at: std::time::Instant::now(),
        });
        if u.sockets >= SOCKETS_PER_USER {
            return None;
        }
        u.sockets += 1;
        Some(SocketSlot {
            gw: self.clone(),
            user: user.to_owned(),
        })
    }

    /// One request of `user` (over all their sockets): `false` past [`REQUESTS_PER_S`].
    pub(crate) fn request_allowed(&self, user: &str) -> bool {
        let mut m = self.per_user.lock().unwrap_or_else(|p| p.into_inner());
        let Some(u) = m.get_mut(user) else {
            return true; // no socket: not a WebSocket request
        };
        if u.sockets == 0 {
            return true;
        }
        let now = std::time::Instant::now();
        u.tokens =
            (u.tokens + now.duration_since(u.at).as_secs_f64() * REQUESTS_PER_S).min(REQUEST_BURST);
        u.at = now;
        if u.tokens < 1.0 {
            return false;
        }
        u.tokens -= 1.0;
        true
    }

    /// A single-use WebSocket ticket for a valid `session` token of a person's own login
    /// ([`Principal::is_person`]); `None` for any other.
    pub fn ws_ticket(&self, session: &str) -> Option<(String, u64)> {
        let p = self.authenticate(session)?;
        self.ticket_for(p, session)
    }

    /// A ticket for `p`, the principal of `session`; `None` unless `p` opens a socket.
    pub(crate) fn ticket_for(&self, p: Principal, session: &str) -> Option<(String, u64)> {
        if !p.opens_socket() {
            return None;
        }
        let now = wyrm_core::clock::now_s();
        let raw: [u8; 16] = crate::rng::bytes().ok()?;
        let ticket = wyrm_core::hex::encode(raw);
        let exp = now + TICKET_TTL_S;
        let mut t = self.tickets.lock().unwrap_or_else(|p| p.into_inner());
        // Live tickets are bounded by users × TICKETS_PER_USER: one user
        // cannot crowd out the others.
        t.retain(|_, k| k.exp > now);
        let mut mine: Vec<(u64, String)> = t
            .iter()
            .filter(|(_, k)| k.user == p.name)
            .map(|(id, k)| (k.exp, id.clone()))
            .collect();
        if mine.len() >= TICKETS_PER_USER {
            mine.sort();
            for (_, id) in &mine[..=mine.len() - TICKETS_PER_USER] {
                t.remove(id);
            }
        }
        t.insert(
            ticket.clone(),
            Ticket {
                session: Zeroizing::new(session.to_owned()),
                user: p.name,
                exp,
            },
        );
        Some((ticket, exp))
    }

    /// Spend a ticket: the principal of its session, checked again now.
    pub fn redeem_ticket(&self, ticket: &str) -> Option<Principal> {
        let k = self
            .tickets
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(ticket)?;
        if wyrm_core::clock::now_s() >= k.exp {
            return None;
        }
        self.authenticate_any(&k.session)
            .filter(Principal::opens_socket)
    }

    pub fn site(&self) -> &str {
        &self.cfg.site
    }

    /// The downstream site `key` belongs to, if it is one of `downstream_sites`.
    pub fn downstream_site_of(&self, key: &str) -> Option<String> {
        let rest = key.strip_prefix("wy/")?;
        let site = rest.split('/').next()?;
        self.downstream_sites
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .find(|s| s.as_str() == site)
            .cloned()
    }

    /// The one `POST /api/invoke` slot of `user`; `None` while another of
    /// theirs runs. Freed when the guard drops.
    pub(crate) fn upload_slot(&self, user: &str) -> Option<UploadSlot<'_>> {
        let mut u = self.uploading.lock().unwrap_or_else(|p| p.into_inner());
        u.insert(user.to_owned()).then(|| UploadSlot {
            gw: self,
            user: user.to_owned(),
        })
    }

    /// The upstream sites `/api/info` names (the broker's peers above).
    pub fn set_upstream_sites(&self, sites: Vec<String>) {
        *self.up_sites.write().unwrap_or_else(|p| p.into_inner()) = sites;
    }

    /// `GET /api/info` (ADR 0050 §2.2): no user, no key, nothing a session would tell.
    pub fn info(&self) -> wyrm_core::Value {
        self.info_for(false)
    }

    /// The same as a client behind the tunnel gets it (`on_tunnel`, ADR 0080 §4): the
    /// certificate it sees is Cloudflare's, so nothing of this gateway's, and no pending
    /// setup.
    pub(crate) fn info_for(&self, on_tunnel: bool) -> wyrm_core::Value {
        use wyrm_core::Value;
        let tls = self.cfg.tls.is_some();
        let mut m = std::collections::BTreeMap::from([
            ("site".to_owned(), Value::from(self.cfg.site.as_str())),
            ("version".to_owned(), Value::from(env!("CARGO_PKG_VERSION"))),
            ("tls".to_owned(), Value::Bool(tls || on_tunnel)),
            ("role".to_owned(), Value::from("active")),
            ("devices".to_owned(), self.cfg.devices.to_value()),
            ("min_studio".to_owned(), Value::from(MIN_STUDIO)),
            (
                "artifact_writes".to_owned(),
                Value::Bool(self.cfg.artifact_writes),
            ),
            // what this gateway serves that a client asks for only when told (ADR 0062)
            (
                "features".to_owned(),
                Value::Map(std::collections::BTreeMap::from([
                    ("me_stream".to_owned(), Value::Bool(true)),
                    ("viewers".to_owned(), Value::Bool(self.viewers_on())),
                    ("viewer_session".to_owned(), Value::Bool(true)),
                ])),
            ),
            (
                "up".to_owned(),
                Value::Array(
                    self.up_sites
                        .read()
                        .unwrap_or_else(|p| p.into_inner())
                        .iter()
                        .map(|s| Value::from(s.as_str()))
                        .collect(),
                ),
            ),
        ]);
        let ca = self.presented_ca().filter(|_| !on_tunnel);
        if let Some(ca) = ca {
            m.insert("ca_fp".into(), Value::Str(devices::ca_fingerprint(ca)));
            m.insert("ca".into(), Value::Bytes(ca.to_vec()));
        }
        if let Some(p) = &self.cfg.info.pair {
            m.insert("pair".into(), Value::from(p.as_str()));
        }
        // the names of the certificate (public in it anyway): a client that found the
        // gateway by its address checks the certificate against one of them
        if tls && !on_tunnel {
            m.insert(
                "names".into(),
                Value::Array(
                    self.tls_names()
                        .iter()
                        .map(|n| Value::from(n.as_str()))
                        .collect(),
                ),
            );
        }
        if !on_tunnel {
            self.insert_setup(&mut m, ca);
        }
        self.insert_sign_in(&mut m);
        Value::Map(m)
    }

    /// A new broker waits for its first admin (ADR 0051 §3): `setup: true`, and with the CA
    /// it presents as `ca` the proof that the server holds the setup hash
    /// ([`setup::setup_proof`] over the same bytes): a client checks it before it sends
    /// the code.
    fn insert_setup(
        &self,
        m: &mut std::collections::BTreeMap<String, wyrm_core::Value>,
        ca: Option<&[u8]>,
    ) {
        use wyrm_core::Value;
        let Some(hash) = self.pending_now() else {
            return;
        };
        m.insert("setup".into(), Value::Bool(true));
        if let Some(ca) = ca {
            let proof = setup::setup_proof(&hash, ca);
            m.insert("setup_proof".into(), Value::Bytes(proof.to_vec()));
        }
    }

    /// The DER of the CA `/api/info` presents as `ca`, and whose code `/api/me` tells with the
    /// tunnel's address: the broker's, while TLS is on.
    pub(crate) fn presented_ca(&self) -> Option<&[u8]> {
        self.cfg
            .info
            .ca
            .as_deref()
            .filter(|_| self.cfg.tls.is_some())
    }

    /// The DNS and IP names of the certificate the gateway serves now (lower case); empty
    /// for plain HTTP.
    pub fn tls_names(&self) -> Vec<String> {
        self.served
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .names
            .clone()
    }

    /// The end (`not_after`, Unix seconds) of the certificate the gateway serves now;
    /// `None` for plain HTTP or a certificate whose end does not parse.
    pub fn tls_not_after(&self) -> Option<i64> {
        self.served
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .not_after
    }

    /// Serve `cert_pem` (chain) with `key_pem` from the next TLS connection on, without a
    /// restart, and read the names of the device origins and `/api/info` from it. A pair
    /// that does not make TLS settings changes nothing. `Error::Config` when the gateway
    /// serves plain HTTP.
    pub fn reload_tls(&self, cert_pem: Vec<u8>, key_pem: Vec<u8>) -> Result<()> {
        let key_pem = Zeroizing::new(key_pem);
        let Some(tls) = &self.tls else {
            return Err(Error::Config(
                "the gateway serves plain HTTP: no certificate to reload".into(),
            ));
        };
        let c = http::tls_config(&cert_pem, &key_pem)?;
        let served = Served::of(&cert_pem);
        // under the lock of what is read from it: a reader sees the certificate served
        let mut held = self.served.write().unwrap_or_else(|p| p.into_inner());
        tls.reload_from_config(Arc::new(c));
        *held = served;
        Ok(())
    }

    /// Downstream sites reached through the gateway (the broker's peers).
    pub fn set_downstream_sites(&self, sites: Vec<String>) {
        let mut cur = self
            .downstream_sites
            .write()
            .unwrap_or_else(|p| p.into_inner());
        if *cur != sites {
            *cur = sites;
            self.sites_gen.fetch_add(1, Ordering::AcqRel);
        }
    }

    /// How many times the downstream sites have changed: [`Gateway::as_own`] of a key
    /// can differ only across a change of this number.
    pub(crate) fn sites_gen(&self) -> u64 {
        self.sites_gen.load(Ordering::Acquire)
    }

    /// The agent links of this site (their link ids), from the broker's registry. The
    /// gateway signs approvals only for tasks of these links (ADR 0049): a link cannot make
    /// itself one, whatever it serves under its own subtree.
    pub fn set_agent_links(&self, links: Vec<String>) {
        *self.agent_links.write().unwrap_or_else(|p| p.into_inner()) = links;
    }

    /// The task id when `key` is `wy/<this site>/downstream/<agent link>/tasks/<id>`.
    pub(crate) fn agent_task(&self, key: &str) -> Option<String> {
        let rest = key.strip_prefix(&format!("wy/{}/downstream/", self.cfg.site))?;
        let mut parts = rest.split('/');
        let (link, tasks, id) = (parts.next()?, parts.next()?, parts.next()?);
        let known = self
            .agent_links
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .any(|l| l == link);
        (known && tasks == "tasks" && parts.next().is_none()).then(|| id.to_owned())
    }

    /// `key` with a downstream site's prefix replaced by the own site's (roles
    /// are written for the own site); other keys unchanged.
    pub fn as_own(&self, key: &str) -> String {
        let mut own = String::with_capacity(key.len() + self.cfg.site.len());
        self.as_own_into(key, &mut own);
        own
    }

    /// [`Gateway::as_own`] of `key` added to the end of `out`, with no allocation but the
    /// growth of `out` (the value path checks every sample with it).
    pub fn as_own_into(&self, key: &str, out: &mut String) {
        if let Some(rest) = key.strip_prefix("wy/") {
            let site = rest.split('/').next().unwrap_or(rest);
            let below = rest.strip_prefix(site).unwrap_or_default();
            let downstream = self
                .downstream_sites
                .read()
                .unwrap_or_else(|p| p.into_inner())
                .iter()
                .any(|s| s == site);
            if downstream {
                out.push_str("wy/");
                out.push_str(&self.cfg.site);
                out.push_str(below);
                return;
            }
        }
        out.push_str(key);
    }

    /// Key that links must trust (`LinkConfig::admin_keys`) for gateway ptoks.
    pub fn verifying_key(&self) -> VerifyingKey {
        self.signing.verifying_key()
    }

    pub fn set_audit(&self, hook: impl Fn(AuditEvent) + Send + Sync + 'static) {
        *self.audit.write().unwrap_or_else(|p| p.into_inner()) = Some(Arc::new(hook));
    }

    pub(crate) fn audit(&self, ev: AuditEvent) {
        // the sessions of a person ended: their attributes go at once (ADR 0061 §2.4)
        if let AuditEvent::SessionsEnded { user, .. } = &ev {
            self.drop_attrs(user);
        }
        let ev = match ev {
            AuditEvent::Denied {
                user,
                op,
                key,
                repeats: 0,
            } => {
                let same = refusals::Same { user, op, key };
                let noted = self.refusals_lock().note(same, std::time::Instant::now());
                if let Some(c) = noted.ended {
                    self.write_audit(counted(c));
                }
                let Some(same) = noted.write else {
                    return;
                };
                AuditEvent::Denied {
                    user: same.user,
                    op: same.op,
                    key: same.key,
                    repeats: 0,
                }
            }
            ev => ev,
        };
        self.write_audit(ev);
    }

    fn write_audit(&self, ev: AuditEvent) {
        let hook = self.audit.read().unwrap_or_else(|p| p.into_inner()).clone();
        if let Some(h) = hook {
            h(ev);
        }
    }

    fn refusals_lock(&self) -> std::sync::MutexGuard<'_, refusals::Refusals> {
        self.refusals.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Write the counts of the refusal windows that have ended ([`refusals`]); the
    /// server calls it every [`refusals::SWEEP`].
    pub fn flush_due_refusals(&self) {
        let due = self.refusals_lock().due(std::time::Instant::now());
        for c in due {
            self.write_audit(counted(c));
        }
    }

    /// Close every refusal window now and write its count: the server calls it when it
    /// stops, so no refusal is left uncounted. Calling it again writes nothing more.
    pub fn flush_refusals(&self) {
        let all = self.refusals_lock().drain();
        for c in all {
            self.write_audit(counted(c));
        }
    }

    /// Address the server is bound to, once [`Gateway::serve`] has bound it.
    pub fn bound_addr(&self) -> Option<SocketAddr> {
        *self.addr.borrow()
    }

    /// Wait until [`Gateway::serve`] has bound its listener.
    pub async fn local_addr(&self) -> SocketAddr {
        let mut rx = self.addr.subscribe();
        loop {
            if let Some(a) = *rx.borrow_and_update() {
                return a;
            }
            if rx.changed().await.is_err() {
                std::future::pending::<()>().await;
            }
        }
    }

    /// Where the tunnel's listener is bound; `None` without one or before the gateway
    /// serves.
    pub fn tunnel_addr(&self) -> Option<SocketAddr> {
        *self.tunnel_addr.borrow()
    }

    pub(crate) fn store(&self) -> std::sync::MutexGuard<'_, Store<UserDb>> {
        self.users.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn user(&self, name: &str) -> Option<User> {
        self.store().state().users.get(name).cloned()
    }

    /// `(name, roles, disabled)` of every user.
    pub fn list_users(&self) -> Vec<(String, Vec<String>, bool)> {
        let now = wyrm_core::clock::now_s();
        self.store()
            .state()
            .users
            .iter()
            .map(|(n, u)| (n.clone(), u.roles_at(now), u.disabled))
            .collect()
    }

    /// Bootstrap: create `name` with the `admin` role if no such user exists.
    /// Returns `true` if it was created. Blocking (argon2).
    pub fn ensure_admin(&self, name: &str, password: &str) -> Result<bool> {
        if self.user(name).is_some() {
            return Ok(false);
        }
        if !self.role_table().contains("admin") {
            return Err(Error::Config("no `admin` role in the role table".into()));
        }
        self.add_user(name, password, vec!["admin".into()])?;
        info!(user = name, "gateway: bootstrap admin created");
        Ok(true)
    }

    fn check_roles(&self, roles: &[String]) -> Result<()> {
        let table = self.role_table();
        match roles.iter().find(|r| !table.contains(r)) {
            Some(r) => Err(Error::Rejected(format!("unknown role {r}"))),
            None => Ok(()),
        }
    }

    /// The longest token a user `name` with `grants` gets fits the length every responder
    /// reads (spec 04 0.2.36, [`wyrm_core::ptok::MAX_PTOK_LEN`]). A token of an action
    /// carries all the user's grants (claim `auth`), for this site or rewritten for the
    /// downstream site of the longest name, and keeps [`REQUEST_KEY_ROOM`] bytes for the
    /// key of its request. An edit that would make it longer is refused where it is made,
    /// not at the user's first action (issue #151).
    fn token_fits(&self, who: &str, name: &str, grants: &Grants) -> Result<()> {
        let own = self.cfg.site.as_str();
        let longest = self
            .downstream_sites
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .max_by_key(|s| s.len())
            .filter(|s| s.len() > own.len())
            .cloned();
        let site = longest.as_deref().unwrap_or(own);
        let auth = grants
            .list
            .iter()
            .map(|g| wyrm_core::ptok::Grant {
                k: wyrm_core::ptok::grant_for_site(&g.k, own, site),
                p: g.p,
            })
            .collect();
        let claims = wyrm_core::PtokClaims {
            sub: format!("user:{name}@{own}"),
            grants: vec![wyrm_core::ptok::Grant {
                k: String::new(),
                p: Perm::Config,
            }],
            max: Perm::Config,
            iat: u64::MAX,
            exp: u64::MAX,
            site: site.to_owned(),
            auth: Some(auth),
            args: Some([0; 32]),
            ..Default::default()
        };
        let len = 1
            + wyrm_core::codec::encode_to_vec(&claims).len()
            + wyrm_core::ptok::SIG_LEN
            + REQUEST_KEY_ROOM;
        if len > wyrm_core::ptok::MAX_PTOK_LEN {
            return Err(Error::Rejected(format!(
                "{who}: {} grants make a token of {len} bytes with room for its \
                 request key, more than the {} a responder reads; use fewer, wider grants",
                grants.list.len(),
                wyrm_core::ptok::MAX_PTOK_LEN
            )));
        }
        Ok(())
    }

    /// Store the hash of a setup code (64 hex digits) as the pending setup
    /// (ADR 0051 §3), in place of one pending before: `false`, and nothing
    /// written, when a user exists.
    pub fn import_setup(&self, hash_hex: &str) -> Result<bool, SetupError> {
        let Some(hash) = setup::read_hash(hash_hex) else {
            return Err(SetupError::Rejected(
                "setup hash: expected 64 hex digits".into(),
            ));
        };
        let _held = self.setup.lock().unwrap_or_else(|p| p.into_inner());
        if self.any_user() {
            return Ok(false);
        }
        write_private(&self.setup_file(), wyrm_core::hex::encode(hash).as_bytes())
            .map_err(Error::Io)?;
        info!("gateway: setup code imported");
        Ok(true)
    }

    /// A setup is pending: its file holds a hash and no user exists. A file that cannot be
    /// read is logged with its path (never its content), once until it is read again, and
    /// is no setup; a damaged one is [`Gateway::settle_setup`]'s to report, once at start.
    pub fn setup_pending(&self) -> bool {
        self.pending_now().is_some()
    }

    /// The pending hash as [`Gateway::setup_pending`] sees it.
    fn pending_now(&self) -> Option<Zeroizing<[u8; 32]>> {
        if self.any_user() {
            return None;
        }
        match self.pending_setup() {
            Ok(p) => {
                self.setup_unreadable.store(false, Ordering::Relaxed);
                p.map(Zeroizing::new)
            }
            Err(SetupError::Store(Error::Io(e))) => {
                if !self.setup_unreadable.swap(true, Ordering::Relaxed) {
                    warn!(
                        path = %self.setup_file().display(),
                        error = %e,
                        "gateway: the setup file cannot be read (told once until it is read again)"
                    );
                }
                None
            }
            // the file was read: a damaged one is `settle_setup`'s to report, and the next
            // read error is told again
            Err(_) => {
                self.setup_unreadable.store(false, Ordering::Relaxed);
                None
            }
        }
    }

    /// At start, before the gateway serves (ADR 0051 §3): `true` when a setup is pending.
    /// A setup file beside a user (a restored backup, a crash between the admin and the
    /// removal of the file) is void and removed, whatever it holds. With no user, a file
    /// that is not a setup hash, or cannot be read, is the error, naming the file and
    /// never its content: the broker logs it, and the file stays for the operator.
    pub fn settle_setup(&self) -> Result<bool, SetupError> {
        let _held = self.setup.lock().unwrap_or_else(|p| p.into_inner());
        if self.any_user() {
            self.drop_setup("a user exists");
            return Ok(false);
        }
        Ok(self.pending_setup()?.is_some())
    }

    /// `POST /api/setup` from `ip`: [`Gateway::complete_setup`] within the budget of
    /// `/api/login` for `user` and `ip` (one limiter: a wrong code is a failed login, and
    /// failed logins lock the setup). Audited: a wrong code as a failed login
    /// (`setup_code_wrong`), the first admin as a user added by `setup`. Blocking (argon2).
    pub(crate) fn setup_from(
        &self,
        code: &str,
        user: &str,
        password: &str,
        ip: ClientAddr,
    ) -> Result<(), SetupRefused> {
        // again on this thread: requests in flight at once all passed the handler's check
        self.check_limit(user, ip).map_err(SetupRefused::Login)?;
        match self.complete_setup(code, user, password) {
            Ok(()) => {
                self.limiter.succeeded(user, ip);
                self.audit(AuditEvent::UserChanged {
                    by: "setup".into(),
                    user: user.into(),
                    change: "add",
                });
                Ok(())
            }
            Err(SetupError::WrongCode) => {
                self.limiter.failed(user, ip);
                self.audit(AuditEvent::LoginFailed {
                    user: user.into(),
                    ip,
                    reason: "setup_code_wrong",
                });
                Err(SetupRefused::Setup(SetupError::WrongCode))
            }
            Err(e) => Err(SetupRefused::Setup(e)),
        }
    }

    /// Make the first admin `user` with `password` when `code` is the pending
    /// setup code, and use the code up (ADR 0051 §3). A refused user name or
    /// password leaves the setup pending. Blocking (argon2).
    ///
    /// The check "no user yet" and the new admin are under the `setup` lock only, not
    /// under the users store's lock. That is safe because no other path makes a user
    /// without an admin while the gateway serves: the HTTP `add_user` needs an admin's
    /// session (so a user exists, and this answers `NoSetup`), `ensure_admin` runs at
    /// bootstrap before the gateway serves, `wyrmd user add` runs in another process that
    /// cannot open the store this gateway holds, and a broker restore replaces the users
    /// store only at the next start, before any store opens. A new path that makes a user
    /// with no admin before it must take the `setup` lock.
    pub fn complete_setup(&self, code: &str, user: &str, password: &str) -> Result<(), SetupError> {
        let _held = self.setup.lock().unwrap_or_else(|p| p.into_inner());
        if self.any_user() {
            // a restored backup, or a crash between the admin and the removal: void,
            // whatever the file holds
            self.drop_setup("a user exists");
            return Err(SetupError::NoSetup);
        }
        let Some(pending) = self.pending_setup()? else {
            return Err(SetupError::NoSetup);
        };
        let Some(given) = setup::code_hash(code) else {
            return Err(SetupError::WrongCode);
        };
        if !setup::same(&given, &pending) {
            return Err(SetupError::WrongCode);
        }
        self.add_user(user, password, vec!["admin".into()])
            .map_err(|e| match e {
                Error::Rejected(m) | Error::State(wyrm_state::StateError::Rejected(m)) => {
                    SetupError::Rejected(m)
                }
                e => SetupError::Store(e),
            })?;
        info!(user, "gateway: first admin made with the setup code");
        self.drop_setup("the code is used");
        Ok(())
    }

    fn any_user(&self) -> bool {
        !self.store().state().users.is_empty()
    }

    fn setup_file(&self) -> PathBuf {
        self.cfg.dir.join(setup::FILE)
    }

    /// The hash of the setup file; `None` without one.
    fn pending_setup(&self) -> Result<Option<[u8; 32]>, SetupError> {
        let path = self.setup_file();
        match std::fs::read_to_string(&path) {
            Ok(text) => setup::read_hash(&text).map(Some).ok_or_else(|| {
                SetupError::Store(Error::Config(format!(
                    "{}: not a setup hash",
                    path.display()
                )))
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(SetupError::Store(Error::Io(e))),
        }
    }

    /// Remove the setup file. A file left is logged: it is void while a user
    /// exists, and the next setup step removes it again.
    fn drop_setup(&self, why: &str) {
        let path = self.setup_file();
        match std::fs::remove_file(&path) {
            Ok(()) => info!(why, "gateway: setup removed"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => tracing::error!(
                path = %path.display(),
                error = %e,
                why,
                "gateway: the setup file stays (void while a user exists)"
            ),
        }
    }

    /// Blocking (argon2).
    pub fn add_user(&self, name: &str, password: &str, roles: Vec<String>) -> Result<()> {
        if !users::valid_name(name) {
            return Err(Error::Rejected(format!("invalid user name {name:?}")));
        }
        users::check_password(password).map_err(|e| Error::Rejected(e.to_string()))?;
        self.check_roles(&roles)?;
        self.token_fits(&format!("user {name}"), name, &self.grants_of(&roles))?;
        let hash = users::hash_password(password).map_err(|e| Error::Rejected(e.to_string()))?;
        self.store().apply(Op::AddUser {
            name: name.into(),
            hash,
            roles,
        })?;
        Ok(())
    }

    /// Blocking (argon2). Ends the user's sessions.
    pub fn set_password(&self, name: &str, password: &str) -> Result<()> {
        users::check_password(password).map_err(|e| Error::Rejected(e.to_string()))?;
        let hash = users::hash_password(password).map_err(|e| Error::Rejected(e.to_string()))?;
        self.store().apply(Op::SetPassword {
            name: name.into(),
            hash,
        })?;
        Ok(())
    }

    pub fn set_roles(&self, name: &str, roles: Vec<String>) -> Result<()> {
        self.check_roles(&roles)?;
        self.token_fits(&format!("user {name}"), name, &self.grants_of(&roles))?;
        self.store().apply(Op::SetRoles {
            name: name.into(),
            roles,
        })?;
        Ok(())
    }

    /// Disabling ends the user's sessions.
    pub fn set_disabled(&self, name: &str, disabled: bool) -> Result<()> {
        self.store().apply(Op::Disable {
            name: name.into(),
            disabled,
        })?;
        Ok(())
    }

    pub fn remove_user(&self, name: &str) -> Result<()> {
        self.store().apply(Op::RemoveUser(name.into()))?;
        self.drop_attrs(name);
        Ok(())
    }

    /// The level user `name` holds now on `key` (a key of this site or of a site below, read
    /// as the user's own-site grants rewritten there): what a flow the user deployed may still
    /// do there (ADR 0075 §5). `Perm::None` for a user that does not exist, is disabled, or
    /// whose account no longer holds (a company account's method and re-check, ADR 0060). Roles
    /// by hand count until their end; no session is needed.
    pub fn level_now(&self, name: &str, key: &str) -> Perm {
        self.grants_now(name)
            .map_or(Perm::None, |g| g.perm(&self.as_own(key)))
    }

    /// The grants user `name` holds now, as keys of this site: what [`Gateway::level_now`]
    /// reads. `None` for a user that does not exist, is disabled, or whose account no longer
    /// holds.
    pub fn grants_now(&self, name: &str) -> Option<Grants> {
        let now = wyrm_core::clock::now_s();
        let roles = {
            let store = self.store();
            let db = store.state();
            let u = db.users.get(name)?;
            if u.disabled || !self.account_holds(db, u, now) {
                return None;
            }
            u.roles_at(now)
        };
        Some(self.grants_of(&roles))
    }

    pub fn grants_of(&self, roles: &[String]) -> Grants {
        self.role_table().grants(&self.cfg.site, roles)
    }

    /// The configured roles with the runtime changes from the store on top.
    pub fn role_table(&self) -> RoleTable {
        self.table_of(self.store().state())
    }

    fn table_of(&self, db: &UserDb) -> RoleTable {
        let mut t = self.cfg.roles.clone();
        for (role, grants) in &db.roles {
            // typed in the store: an unknown code never loads (review T4)
            let grants = grants.iter().map(|g| (g.key.clone(), g.perm)).collect();
            t.insert(role.clone(), grants);
        }
        t
    }

    /// Remove each grant on exactly one of `keys` that gives its role more
    /// on `probe` than the role's other grants would (it widens access);
    /// restrictive and neutral grants stay. Returns `(role, key, level)` of
    /// each removed grant. Used when a link goes away (ADR 0006).
    pub fn revoke_widening(
        &self,
        keys: &[String],
        probe: &str,
    ) -> Result<Vec<(String, String, Perm)>> {
        let mut out = Vec::new();
        for (role, grants) in self.role_table().iter() {
            for (k, p) in grants.iter().filter(|(k, _)| keys.contains(k)) {
                let rest: Vec<(String, Perm)> =
                    grants.iter().filter(|(k2, _)| k2 != k).cloned().collect();
                let mut alone = RoleTable::empty();
                alone.insert(role, rest);
                let without = alone.grants(&self.cfg.site, &[role.to_owned()]).perm(probe);
                if *p > without {
                    out.push((role.to_owned(), k.clone(), *p));
                }
            }
        }
        for (role, k, _) in &out {
            self.set_grant(role, k, Perm::None)?;
        }
        Ok(out)
    }

    /// Add, change or (at `none`) remove the grant on `key` of `role`; a new
    /// role starts empty. Refused when no enabled user would keep `config`
    /// on `wy/<site>/sys/**` (user management needs one), and when a user of
    /// the role would get a token longer than a responder reads (spec 04 0.2.36).
    /// Sessions see the change on their next request.
    pub fn set_grant(&self, role: &str, key: &str, level: Perm) -> Result<()> {
        if !users::valid_name(role) {
            return Err(Error::Rejected(format!("invalid role name {role:?}")));
        }
        let concrete = key.replace("{site}", &self.cfg.site);
        if !concrete.starts_with("wy/") {
            return Err(Error::Rejected(format!("{key}: grants are on wy/**")));
        }
        zenoh::key_expr::keyexpr::new(&concrete)
            .map_err(|e| Error::Rejected(format!("{key}: {e}")))?;
        let mut store = self.store();
        let mut table = self.table_of(store.state());
        let grants = roles::with_grant(table.get(role).unwrap_or_default(), key, level)
            .map_err(|e| Error::Rejected(e.to_string()))?;
        table.insert(role, grants.clone());
        if level != Perm::None {
            // the role alone (a user given it later), and every user who holds it now
            let site = self.cfg.site.as_str();
            let alone = table.grants(site, &[role.to_owned()]);
            self.token_fits(&format!("role {role}"), "", &alone)?;
            for (name, u) in &store.state().users {
                if u.roles.iter().any(|r| r == role) {
                    let all = table.grants(site, &u.roles);
                    self.token_fits(&format!("user {name}"), name, &all)?;
                }
            }
        }
        let sys = format!("wy/{}/sys/**", self.cfg.site);
        let admin_left = store.state().users.values().any(|u| {
            !u.disabled
                && table
                    .grants(&self.cfg.site, &u.roles)
                    .covers(&sys, Perm::Config)
        });
        if !admin_left {
            return Err(Error::Rejected(
                "no enabled user would keep config on sys/** (user management)".into(),
            ));
        }
        store.apply(Op::SetRole {
            role: role.into(),
            grants: grants
                .iter()
                .map(|(k, p)| users::RoleGrant {
                    key: k.clone(),
                    perm: *p,
                })
                .collect(),
        })?;
        Ok(())
    }

    /// Verify a session token and resolve it against the store: the user
    /// must exist, be enabled and have the same generation as at login.
    /// Grants come from the roles in the store now, not from the token.
    pub fn authenticate(&self, token: &str) -> Option<Principal> {
        let claims = self.session_key.verify(token, wyrm_core::clock::now_s())?;
        self.resolve(claims)
    }

    pub(crate) fn resolve(&self, claims: SessionClaims) -> Option<Principal> {
        // never the claims of a full session (ADR 0078)
        if claims.amr == Amr::Viewer {
            return None;
        }
        let now = wyrm_core::clock::now_s();
        let u = {
            let store = self.store();
            let db = store.state();
            let u = db.users.get(&claims.sub)?;
            // the local mode and a company account's method and re-check (ADR 0060)
            if !self.account_holds(db, u, now) {
                return None;
            }
            u.clone()
        };
        if u.disabled || u.gen != claims.gen || now >= claims.exp {
            return None;
        }
        // a device login ends with its device (removed, forgotten, signed out)
        if let Some(id) = &claims.dev {
            let store = self.store();
            let db = store.state();
            let d = db.devices.get(id)?;
            if d.user != claims.sub || !db.device_active(d) {
                return None;
            }
        }
        // roles by hand count until their end (ADR 0060 §3.2)
        let roles = u.roles_at(now);
        Some(Principal {
            name: claims.sub.clone(),
            rights: self.grants_of(&roles).into(),
            roles,
            claims,
        })
    }

    /// Refuse a locked `(user, ip)` before any hashing: callers check it
    /// before they wait for a hashing permit (review GW-7). The refusal is
    /// audited once per window, not per attempt (GW-1).
    pub(crate) fn check_limit(&self, user: &str, ip: ClientAddr) -> Result<(), LoginError> {
        if self.limiter.allowed(user, ip) {
            return Ok(());
        }
        if self.limiter.note_refusal(user, ip) {
            self.audit(AuditEvent::LoginFailed {
                user: user.into(),
                ip,
                reason: "rate_limited",
            });
        }
        Err(LoginError::RateLimited)
    }

    /// Check `user`/`password` (rate limited per user and address, audited);
    /// the user's roles and generation. On a blocking thread.
    pub(crate) fn verify_login(
        &self,
        user: &str,
        password: Zeroizing<String>,
        ip: ClientAddr,
    ) -> Result<(Vec<String>, u64), LoginError> {
        self.check_limit(user, ip)?;
        let rec = self.user(user);
        let ok = users::verify_password(&password, rec.as_ref().map(|u| u.hash.as_str()));
        let rec = match rec {
            Some(u) if ok && !u.disabled => u,
            other => {
                self.limiter.failed(user, ip);
                let reason = match other {
                    Some(u) if ok && u.disabled => "disabled",
                    _ => "bad_credentials",
                };
                self.audit(AuditEvent::LoginFailed {
                    user: user.into(),
                    ip,
                    reason,
                });
                return Err(LoginError::Invalid);
            }
        };
        self.limiter.succeeded(user, ip);
        self.audit(AuditEvent::LoginOk {
            user: user.into(),
            ip,
        });
        Ok((rec.roles.clone(), rec.gen))
    }

    /// A ptok source for `p`: subject `user:<name>`, the user's grants and
    /// max, 5 min lifetime, one token per request scoped to its key.
    ///
    /// With `step_up: "config"`, a session that is not confirmed gets tokens capped at
    /// `write` (security review of PR 86, M1): a responder that does more for a `config`
    /// token (a sink query of an action at `write`, say) gets none from it.
    pub fn tokens_for(&self, p: &Principal) -> UserTokens {
        let max = if self.step_up_on() && !self.confirmed(p) {
            p.rights.max().min(Perm::Write)
        } else {
            p.rights.max()
        };
        UserTokens {
            site: self.cfg.site.clone(),
            signing: self.signing.clone(),
            sub: format!("user:{}", p.name),
            grants: p.rights.role_grants().list.clone(),
            max,
            downstream: self
                .downstream_sites
                .read()
                .unwrap_or_else(|p| p.into_inner())
                .clone(),
            cut: p.rights.cut().cloned(),
        }
    }

    /// May `p` manage users: `config` on all of `wy/<site>/sys/**`.
    pub fn is_admin(&self, p: &Principal) -> bool {
        p.rights
            .covers(self, &format!("wy/{}/sys/**", self.cfg.site), Perm::Config)
    }

    /// Serve until `shutdown` resolves. Binds `cfg.listen` (see
    /// [`Gateway::local_addr`]); TLS uses rustls with the ring provider.
    pub async fn serve(
        self: Arc<Self>,
        session: zenoh::Session,
        shutdown: impl Future + Send,
    ) -> Result<()> {
        http::serve(self, session, None, shutdown).await
    }

    /// As [`serve`](Self::serve), with the `list` and `subscribe` streams on sessions of
    /// the gateway's own that `opener` opens on the broker's runtime, at most
    /// [`pool::STREAMS_PER_SESSION`] on each ([`pool`]); closed when this ends.
    pub async fn serve_with_sessions(
        self: Arc<Self>,
        session: zenoh::Session,
        opener: pool::SessionOpener,
        shutdown: impl Future + Send,
    ) -> Result<()> {
        http::serve(self, session, Some(opener), shutdown).await
    }
}

/// The record of a refusal window that ended with repeats.
fn counted(c: refusals::Counted) -> AuditEvent {
    AuditEvent::Denied {
        user: c.same.user,
        op: c.same.op,
        key: c.same.key,
        repeats: c.repeats,
    }
}

/// Why `POST /api/setup` was refused: the login limiter, or the setup step itself.
#[derive(Debug)]
pub(crate) enum SetupRefused {
    /// The limiter of `/api/login` (`RateLimited`).
    Login(LoginError),
    Setup(SetupError),
}

#[derive(Debug)]
pub(crate) enum LoginError {
    Invalid,
    RateLimited,
    /// No randomness for the session id, or the user store refused a write.
    Unavailable,
    /// The password was right, and local accounts are off for this one (ADR 0060 §5).
    LocalNotAllowed,
    /// No server of the directory did the search: nothing was checked.
    DirectoryUnreachable {
        label: String,
        timeout_s: u32,
    },
    /// The IdP did not answer (discovery, the token endpoint).
    IdpUnreachable {
        label: String,
    },
    /// The person proved who they are; an admin disabled the record here.
    AccountDisabled,
    /// The name the directory or the IdP gives belongs to another account here.
    NameClash(String),
    /// No such OIDC method.
    NoMethod,
    /// The person closed the IdP's page or it refused them (`error` of the callback).
    SsoCancelled(String),
    /// The IdP's answer did not pass a check.
    SsoRefused(String),
}

impl From<rng::NoRandomness> for LoginError {
    fn from(_: rng::NoRandomness) -> Self {
        // logged where it happened (`rng::fill`)
        LoginError::Unavailable
    }
}

/// Read the 32-byte Ed25519 seed, or create it (0600) if the file is absent.
/// An unreadable or malformed file is an error: a silent new key would break
/// trust with every link.
fn load_or_create_key(path: &Path) -> Result<SigningKey> {
    match std::fs::read(path) {
        Ok(raw) => {
            let raw = Zeroizing::new(raw);
            let seed: [u8; 32] = raw
                .as_slice()
                .try_into()
                .map_err(|_| Error::Config(format!("{}: expected 32 bytes", path.display())))?;
            Ok(SigningKey::from_bytes(&seed))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let mut seed = Zeroizing::new([0u8; 32]);
            crate::rng::fill(seed.as_mut()).map_err(|e| Error::Config(e.to_string()))?;
            write_private(path, seed.as_ref())?;
            info!(path = %path.display(), "gateway: new signing key");
            Ok(SigningKey::from_bytes(&seed))
        }
        Err(e) => Err(e.into()),
    }
}

/// Write a file readable by the owner only (created fresh, 0600 on unix).
fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    wyrm_core::files::discard(&tmp);
    {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}
