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

mod accounts;
pub mod approve;
mod audit;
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

pub use audit::{AuditEvent, DeniedFor};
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

use audit::AuditHook;
use ed25519_dalek::{SigningKey, VerifyingKey};
use session::SessionKey;
use std::future::Future;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tokio::sync::{watch, Semaphore};
use tracing::info;
use users::UserDb;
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
