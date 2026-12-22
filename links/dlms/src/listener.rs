//! Meters that dial in (ADR 0059 part 4, `tcp_listener`): the link listens,
//! a meter (a GPRS modem) opens a TCP session, the link associates with
//! the connection's credentials and reads the meter's identity (its
//! logical device name `0.0.42.0.0.255`, its serial number
//! `0.0.96.1.0.255`, or the peer's address), and reports an [`Arrival`]
//! named `meter_<identity>`. The device's polls go to the session of its
//! `identity`; a second session of the same identity replaces the first.
//! With `system_title` a meter that only pushes is named by the system
//! title of its first ciphered data notification, with no association;
//! what a session was pushed and no poll took outlives the session
//! ([`Listener::pushes_of`]).
//!
//! Peers outside `allowed_peers` (when it is set) are closed at once. A
//! session is identified within `identify_s` or closed; at most
//! [`MAX_PENDING`] sessions wait to be identified.
//!
//! The sessions kept are bounded: one per identity, at most `max_devices`
//! (the least used one is closed for a new one, one no device asked for
//! first). A session whose stream broke is closed when the next one comes
//! or the next request is counted, and so is one that no device asked for
//! within `identify_s` of its coming (a meter without a device: `auto_add`
//! off, a full connection, a stopped device). A device asks for its
//! identity at its first poll or ping; a meter that dials in again under
//! an identity a device asked for before is kept at once.

use crate::acse::Auth;
use crate::axdr::Data;
use crate::convert;
use crate::obis::{ClassId, Obis};
use crate::push::{self, Pushed};
use crate::session::{Framing, Login, Session, SessionError};
use crate::xdlms::{AttrRef, Refusal};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;
use thiserror::Error;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::time::Instant;
use tracing::{debug, info};
use wyrm_core::Value;
use wyrm_link_sdk::driver::{Arrival, DriverError};

/// Sessions identified at once at most; more are closed as they come.
pub const MAX_PENDING: usize = 64;

/// What a meter is known by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, wyrm_link_sdk::ParamEnum)]
pub enum IdentifyBy {
    LogicalDeviceName,
    SerialNumber,
    PeerIp,
    /// The system title of its first ciphered data notification: a meter
    /// that only pushes, no association.
    SystemTitle,
}

#[derive(Debug, Clone, PartialEq, Error)]
#[error("allowed_peers: {0:?} is no IP address or CIDR block")]
pub struct PeerError(pub String);

/// An address or a block of them (`10.0.0.0/8`, `192.168.1.5`, `::1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cidr {
    addr: IpAddr,
    prefix: u8,
}

impl Cidr {
    pub fn parse(text: &str) -> Result<Cidr, PeerError> {
        let bad = || PeerError(text.to_owned());
        let (a, p) = match text.split_once('/') {
            Some((a, p)) => (a, Some(p)),
            None => (text, None),
        };
        let addr: IpAddr = a.trim().parse().map_err(|_e| bad())?;
        let max = if addr.is_ipv4() { 32 } else { 128 };
        let prefix = match p {
            Some(p) => p.trim().parse::<u8>().map_err(|_e| bad())?,
            None => max,
        };
        if prefix > max {
            return Err(bad());
        }
        Ok(Cidr {
            addr: addr.to_canonical(),
            prefix,
        })
    }

    pub fn contains(&self, ip: IpAddr) -> bool {
        match (self.addr, ip.to_canonical()) {
            (IpAddr::V4(net), IpAddr::V4(ip)) => {
                let mask = u32::MAX
                    .checked_shl(32 - u32::from(self.prefix))
                    .unwrap_or(0);
                u32::from(net) & mask == u32::from(ip) & mask
            }
            (IpAddr::V6(net), IpAddr::V6(ip)) => {
                let mask = u128::MAX
                    .checked_shl(128 - u32::from(self.prefix))
                    .unwrap_or(0);
                u128::from(net) & mask == u128::from(ip) & mask
            }
            _ => false,
        }
    }
}

/// Parse `allowed_peers`: comma-separated addresses or CIDR blocks; empty
/// = any peer.
pub fn parse_peers(text: &str) -> Result<Vec<Cidr>, PeerError> {
    text.split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(Cidr::parse)
        .collect()
}

/// The device name of an identity: `meter_` and the identity in lower
/// case, other characters as `_`.
pub fn device_name(identity: &str) -> String {
    let body: String = identity
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .take(64)
        .collect();
    format!("meter_{body}")
}

/// How a listener works.
#[derive(Debug, Clone)]
pub struct ListenCfg {
    pub host: String,
    pub port: u16,
    pub framing: Framing,
    pub identify_by: IdentifyBy,
    /// The connection's credentials (the association of the
    /// identification).
    pub login: Login,
    pub allowed: Vec<Cidr>,
    pub identify: Duration,
    pub timeout: Duration,
    pub auto_add: bool,
    /// Sessions kept at most (the connection's `max_devices`).
    pub max_sessions: usize,
}

/// A meter's session that is identified.
pub struct Dialled {
    pub session: Session,
    pub peer: SocketAddr,
    /// When it came (µs since 1970).
    pub since_us: u64,
    /// When it came (for the bounds).
    came: Instant,
    /// When a device last routed a request to it; `None` while none did.
    used: Option<Instant>,
}

/// Why a meter that dialled in was not identified.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum IdentifyError {
    #[error(transparent)]
    Session(#[from] SessionError),
    #[error("{what}: {refusal}")]
    Refused { what: AttrRef, refusal: Refusal },
    /// `system_title`: the first notification is not ciphered.
    #[error("system_title: the first data notification is not ciphered")]
    NotCiphered,
    #[error("{what}: no identity in a {}", .tag.name())]
    NoIdentity {
        what: AttrRef,
        tag: crate::axdr::Tag,
    },
}

struct Ready {
    identity: String,
    peer: SocketAddr,
    session: Session,
}

/// Later sessions kept of one meter known by its system title.
const MAX_NEWCOMERS: usize = 4;

/// Aborts the accept task when the listener is dropped (the connection
/// stopped, was rebuilt or broke): every session's socket closes with it.
struct Task(tokio::task::JoinHandle<()>);

impl Drop for Task {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// A listening connection's transport.
pub struct Listener {
    cfg: ListenCfg,
    rx: mpsc::Receiver<Ready>,
    sessions: HashMap<String, Dialled>,
    /// The identities devices asked for (at most `max_sessions`): a
    /// session of one of them is kept from its coming.
    wanted: HashSet<String>,
    /// Notifications of sessions that closed before a poll took them, by
    /// identity (at most `max_sessions` identities).
    left: HashMap<String, Vec<Pushed>>,
    /// Later sessions of a meter known by its system title while its first one
    /// lives: the title is only what the notification says, so none takes the place
    /// before a device opened its notifications ([`Listener::newcomers`]). At most
    /// [`MAX_NEWCOMERS`] per identity, `max_sessions` in all.
    newcomers: HashMap<String, Vec<Dialled>>,
    note: Option<String>,
    _task: Task,
}

impl Listener {
    pub async fn bind(cfg: ListenCfg) -> std::io::Result<Listener> {
        let listener = TcpListener::bind((cfg.host.as_str(), cfg.port)).await?;
        let local = listener.local_addr()?;
        let note = (!local.ip().is_loopback()).then(|| {
            let limit = if cfg.allowed.is_empty() {
                "any host that reaches this port can pose as a meter"
            } else {
                "only the hosts of allowed_peers are taken"
            };
            format!(
                "listening on {local}, not loopback: {limit}; meters dial in without TLS and \
                 a low-level (LLS) password travels in clear"
            )
        });
        let (tx, rx) = mpsc::channel(16);
        let task = Task(tokio::spawn(accept(listener, cfg.clone(), tx)));
        Ok(Listener {
            cfg,
            rx,
            sessions: HashMap::new(),
            wanted: HashSet::new(),
            left: HashMap::new(),
            newcomers: HashMap::new(),
            note,
            _task: task,
        })
    }

    /// The session of `identity` and the connection's credentials, for a
    /// device's request; the identity is remembered as wanted.
    pub fn route(&mut self, identity: &str) -> Option<(&mut Session, &Auth)> {
        if !self.wanted.contains(identity) && self.wanted.len() < self.cfg.max_sessions.max(1) {
            self.wanted.insert(identity.to_owned());
        }
        let d = self.sessions.get_mut(identity)?;
        d.used = Some(Instant::now());
        Some((&mut d.session, &self.cfg.login.auth))
    }

    /// Close the session of `identity` (its stream broke).
    pub fn end(&mut self, identity: &str) {
        if let Some(d) = self.sessions.remove(identity) {
            self.keep_left(identity, d.session);
        }
        self.promote();
    }

    /// The later sessions of `identity`, each with what it was sent (read now): the
    /// caller opens the notifications with the meter's keys and gives a session that is
    /// the meter's to [`Listener::replace`]; dropped, it is closed.
    pub async fn newcomers(&mut self, identity: &str) -> Vec<(Dialled, Vec<Pushed>)> {
        let mut out = Vec::new();
        for mut d in self.newcomers.remove(identity).unwrap_or_default() {
            d.session.drain().await;
            let pushes = d.session.take_pushes(|_| true);
            out.push((d, pushes));
        }
        out
    }

    /// `d` is the session of `identity` from now on; the one before it is closed.
    pub fn replace(&mut self, identity: &str, mut d: Dialled) {
        d.used = Some(Instant::now());
        if let Some(old) = self.sessions.insert(identity.to_owned(), d) {
            self.keep_left(identity, old.session);
        }
    }

    /// The first newcomer of every identity without a session takes its place.
    fn promote(&mut self) {
        for (identity, waiting) in &mut self.newcomers {
            if !waiting.is_empty() && !self.sessions.contains_key(identity) {
                self.sessions.insert(identity.clone(), waiting.remove(0));
            }
        }
        self.newcomers.retain(|_, waiting| !waiting.is_empty());
    }

    /// Keep what a closing session of `identity` was sent and no poll took.
    fn keep_left(&mut self, identity: &str, mut session: Session) {
        let pushes = session.take_pushes(|_| true);
        keep_left(&mut self.left, self.cfg.max_sessions, identity, pushes);
    }

    /// Everything `identity` pushed since the last call: what its session
    /// was sent (read now, without waiting) and what closed sessions of it
    /// left. The identity is remembered as wanted, and its session as used.
    pub async fn pushes_of(&mut self, identity: &str) -> Vec<Pushed> {
        if !self.wanted.contains(identity) && self.wanted.len() < self.cfg.max_sessions.max(1) {
            self.wanted.insert(identity.to_owned());
        }
        let mut out = self.left.remove(identity).unwrap_or_default();
        if let Some(d) = self.sessions.get_mut(identity) {
            d.used = Some(Instant::now());
            d.session.drain().await;
            out.extend(d.session.take_pushes(|_| true));
        }
        out
    }

    /// Whether a meter is known by the system title of its notifications.
    pub fn by_title(&self) -> bool {
        self.cfg.identify_by == IdentifyBy::SystemTitle
    }

    /// Every session kept.
    pub fn sessions_mut(&mut self) -> impl Iterator<Item = &mut Session> {
        self.sessions.values_mut().map(|d| &mut d.session)
    }

    /// Sessions kept.
    pub fn len(&self) -> usize {
        self.sessions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sessions.is_empty()
    }

    /// Close the sessions whose stream broke and those no device asked
    /// for within `identify` of their coming.
    pub fn prune(&mut self) {
        let now = Instant::now();
        let within = self.cfg.identify;
        let (max, left) = (self.cfg.max_sessions, &mut self.left);
        self.sessions.retain(|identity, d| {
            let keep = d.session.dead().is_none()
                && (d.used.is_some() || now.saturating_duration_since(d.came) < within);
            if !keep {
                debug!(%identity, peer = %d.peer, "meter session closed");
                keep_left(left, max, identity, d.session.take_pushes(|_| true));
            }
            keep
        });
        for (identity, waiting) in &mut self.newcomers {
            waiting.retain_mut(|d| {
                let keep =
                    d.session.dead().is_none() && now.saturating_duration_since(d.came) < within;
                if !keep {
                    debug!(%identity, peer = %d.peer, "later meter session closed");
                    keep_left(left, max, identity, d.session.take_pushes(|_| true));
                }
                keep
            });
        }
        self.promote();
    }

    /// Keep a session that came: it replaces one of the same identity (one known by its
    /// system title waits until its notifications are opened), and
    /// beyond `max_sessions` the least used other one is closed (one no
    /// device asked for first).
    fn admit(&mut self, r: Ready) {
        self.prune();
        let now = Instant::now();
        let used = self.wanted.contains(&r.identity).then_some(now);
        let dialled = Dialled {
            session: r.session,
            peer: r.peer,
            since_us: wyrm_core::clock::now_us(),
            came: now,
            used,
        };
        if self.by_title() && used.is_some() && self.sessions.contains_key(&r.identity) {
            let all: usize = self.newcomers.values().map(Vec::len).sum();
            let waiting = self.newcomers.entry(r.identity).or_default();
            if waiting.len() < MAX_NEWCOMERS && all < self.cfg.max_sessions.max(1) {
                waiting.push(dialled);
            } else {
                debug!(peer = %dialled.peer, "too many later sessions of a meter: closed");
            }
            return;
        }
        // a second session of the same meter replaces the first
        if let Some(old) = self.sessions.insert(r.identity.clone(), dialled) {
            self.keep_left(&r.identity, old.session);
        }
        while self.sessions.len() > self.cfg.max_sessions.max(1) {
            let victim = self
                .sessions
                .iter()
                .filter(|(identity, _)| **identity != r.identity)
                .min_by_key(|(_, d)| (d.used.is_some(), d.used.unwrap_or(d.came)))
                .map(|(identity, _)| identity.clone());
            let Some(victim) = victim else { break };
            debug!(identity = %victim, "too many meter sessions: the least used one closed");
            if let Some(d) = self.sessions.remove(&victim) {
                self.keep_left(&victim, d.session);
            }
        }
    }

    /// The warning of a listener beyond loopback.
    pub fn note(&self) -> Option<String> {
        self.note.clone()
    }

    pub fn login(&self) -> &Login {
        &self.cfg.login
    }

    /// The next meter that came (cancel-safe: only the receipt is
    /// awaited). Its session is kept; with `auto_add` it is reported.
    pub async fn arrival(&mut self) -> Result<Arrival<crate::Dev>, DriverError> {
        loop {
            let Some(r) = self.rx.recv().await else {
                return Err(DriverError::Transport("the listener stopped".to_owned()));
            };
            let name = device_name(&r.identity);
            info!(meter = %name, peer = %r.peer, "a meter dialled in");
            let identity = r.identity.clone();
            self.admit(r);
            if !self.cfg.auto_add {
                continue;
            }
            let login = &self.cfg.login;
            let auth = match login.auth {
                crate::acse::Auth::None => "none",
                crate::acse::Auth::Low(_) => "low",
                crate::acse::Auth::HlsGmac(_) => "hls_gmac",
            };
            let mut params = BTreeMap::from([
                ("identity".to_owned(), Value::Str(identity.clone())),
                (
                    "server_address".to_owned(),
                    Value::UInt(u64::from(login.key.server)),
                ),
                (
                    "client_address".to_owned(),
                    Value::UInt(u64::from(login.key.client)),
                ),
                ("auth".to_owned(), Value::from(auth)),
            ]);
            if self.cfg.identify_by == IdentifyBy::SystemTitle {
                // a meter that only pushes takes no ping
                params.insert("ping_s".to_owned(), Value::Float(0.0));
            }
            let params = Value::Map(params);
            let dev = <crate::Dev as wyrm_link_sdk::driver::Params>::from_value(&params)
                .map_err(|e| DriverError::Device(e.to_string()))?;
            return Ok(Arrival {
                name,
                dev,
                display: Some(identity),
            });
        }
    }

    /// The `sessions` table.
    pub fn table(&self) -> Value {
        let mut rows: Vec<(&String, &Dialled)> = self.sessions.iter().collect();
        rows.sort_by(|a, b| a.0.cmp(b.0));
        let rows = rows
            .into_iter()
            .map(|(identity, d)| {
                Value::Map(
                    SessionColumn::ALL
                        .iter()
                        .map(|c| (c.name().to_owned(), cell(*c, identity, d)))
                        .collect(),
                )
            })
            .collect();
        crate::book::table_value(
            SessionColumn::NAMES
                .iter()
                .map(|n| (*n).to_owned())
                .collect(),
            rows,
        )
    }
}

wyrm_core::name_enum! {
    /// The columns of the `sessions` table.
    pub enum SessionColumn as "session column" without codec {
        Identity => "identity",
        Device => "device",
        Peer => "peer",
        Since => "since",
        FramesIn => "frames_in",
        FramesOut => "frames_out",
        Connected => "connected",
    }
}

fn cell(c: SessionColumn, identity: &str, d: &Dialled) -> Value {
    match c {
        SessionColumn::Identity => Value::from(identity),
        SessionColumn::Device => Value::Str(device_name(identity)),
        SessionColumn::Peer => Value::Str(d.peer.to_string()),
        SessionColumn::Since => Value::UInt(d.since_us),
        SessionColumn::FramesIn => Value::UInt(d.session.stats.frames_in),
        SessionColumn::FramesOut => Value::UInt(d.session.stats.frames_out),
        SessionColumn::Connected => Value::Bool(d.session.dead().is_none()),
    }
}

/// Keep `pushes` of `identity` until a poll takes them: at most
/// `max` identities, each at most [`push::MAX_KEPT`] (the oldest go).
fn keep_left(
    left: &mut HashMap<String, Vec<Pushed>>,
    max: usize,
    identity: &str,
    pushes: Vec<Pushed>,
) {
    if pushes.is_empty() {
        return;
    }
    if !left.contains_key(identity) && left.len() >= max.max(1) {
        debug!(%identity, "notifications of a closed session dropped: too many meters");
        return;
    }
    let kept = left.entry(identity.to_owned()).or_default();
    kept.extend(pushes);
    let over = kept.len().saturating_sub(push::MAX_KEPT);
    kept.drain(..over);
}

/// Accept sessions, close those of peers that are not allowed, identify
/// the others on tasks of their own.
async fn accept(listener: TcpListener, cfg: ListenCfg, tx: mpsc::Sender<Ready>) {
    let mut pending = tokio::task::JoinSet::new();
    loop {
        tokio::select! {
            got = listener.accept() => {
                let (stream, peer) = match got {
                    Ok(s) => s,
                    Err(e) => {
                        debug!("accept: {e}");
                        tokio::time::sleep(Duration::from_millis(100)).await;
                        continue;
                    }
                };
                if !cfg.allowed.is_empty() && !cfg.allowed.iter().any(|c| c.contains(peer.ip())) {
                    debug!(%peer, "not in allowed_peers: closed");
                    continue;
                }
                if pending.len() >= MAX_PENDING {
                    debug!(%peer, "too many sessions waiting to be identified: closed");
                    continue;
                }
                let (cfg, tx) = (cfg.clone(), tx.clone());
                pending.spawn(async move {
                    match tokio::time::timeout(cfg.identify, identify(stream, peer, &cfg)).await {
                        Ok(Ok(ready)) => {
                            if tx.send(ready).await.is_err() {
                                debug!(%peer, "the listener stopped before the meter was taken");
                            }
                        }
                        Ok(Err(e)) => debug!(%peer, "meter not identified: {e}"),
                        Err(_elapsed) => debug!(%peer, "meter not identified within {:?}", cfg.identify),
                    }
                });
            }
            Some(done) = pending.join_next(), if !pending.is_empty() => {
                if let Err(e) = done {
                    debug!("identification task: {e}");
                }
            }
        }
    }
}

/// Associate and read the identity.
async fn identify(
    stream: TcpStream,
    peer: SocketAddr,
    cfg: &ListenCfg,
) -> Result<Ready, IdentifyError> {
    if let Err(e) = stream.set_nodelay(true) {
        debug!(%peer, "nodelay: {e}");
    }
    let mut session = Session::new(Box::new(stream), cfg.framing, cfg.timeout);
    let what = match cfg.identify_by {
        IdentifyBy::PeerIp => {
            return Ok(Ready {
                identity: peer.ip().to_canonical().to_string(),
                peer,
                session,
            })
        }
        IdentifyBy::SystemTitle => {
            let first = session.wait_push().await?;
            let title = push::title_of(&first.apdu).ok_or(IdentifyError::NotCiphered)?;
            return Ok(Ready {
                identity: wyrm_core::hex::encode_upper(title),
                peer,
                session,
            });
        }
        IdentifyBy::LogicalDeviceName => AttrRef::new(ClassId::DATA, Obis::LDN, 2),
        IdentifyBy::SerialNumber => AttrRef::new(ClassId::DATA, Obis::SERIAL, 2),
    };
    let got = session.get(&cfg.login, &what, None).await?;
    let identity = got
        .map_err(|refusal| IdentifyError::Refused { what, refusal })
        .and_then(|d: Data| {
            convert::identity_text(&d)
                .ok_or_else(|| IdentifyError::NoIdentity { what, tag: d.tag() })
        })?;
    Ok(Ready {
        identity,
        peer,
        session,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peers_and_names() {
        let p = parse_peers("10.0.0.0/8, 192.168.1.5 ,::1, 2001:db8::/32").unwrap();
        assert!(p[0].contains("10.1.2.3".parse().unwrap()));
        assert!(!p[0].contains("11.1.2.3".parse().unwrap()));
        assert!(p[1].contains("::ffff:192.168.1.5".parse().unwrap()));
        assert!(p[2].contains("::1".parse().unwrap()));
        assert!(p[3].contains("2001:db8:1::5".parse().unwrap()));
        assert!(Cidr::parse("0.0.0.0/0")
            .unwrap()
            .contains("8.8.8.8".parse().unwrap()));
        assert!(parse_peers("10.0.0.0/33").is_err());
        assert!(parse_peers("host").is_err());
        assert!(parse_peers("").unwrap().is_empty());
        assert_eq!(device_name("LGZ0012345678"), "meter_lgz0012345678");
        assert_eq!(device_name("10.0.0.1"), "meter_10_0_0_1");
    }

    async fn listener(max_sessions: usize) -> Listener {
        listener_by(max_sessions, IdentifyBy::PeerIp).await
    }

    async fn listener_by(max_sessions: usize, identify_by: IdentifyBy) -> Listener {
        Listener::bind(ListenCfg {
            host: "127.0.0.1".into(),
            port: 0,
            framing: Framing::Wrapper,
            identify_by,
            login: Login {
                key: crate::session::Key {
                    client: 16,
                    server: 1,
                    physical: 0,
                },
                auth: Auth::None,
                max_pdu: 1024,
            },
            allowed: Vec::new(),
            identify: Duration::from_secs(30),
            timeout: Duration::from_millis(100),
            auto_add: false,
            max_sessions,
        })
        .await
        .unwrap()
    }

    /// A session over an in-memory stream; the other end is returned (drop
    /// it to hang up).
    fn ready(identity: &str) -> (Ready, tokio::io::DuplexStream) {
        let (a, b) = tokio::io::duplex(64);
        let session = Session::new(Box::new(a), Framing::Wrapper, Duration::from_millis(100));
        let r = Ready {
            identity: identity.to_owned(),
            peer: "127.0.0.1:4059".parse().unwrap(),
            session,
        };
        (r, b)
    }

    fn kept(l: &Listener) -> Vec<String> {
        let mut v: Vec<String> = l.sessions.keys().cloned().collect();
        v.sort();
        v
    }

    /// Sessions no device asks for are closed after `identify`; one a
    /// device routed to, or whose identity a device asked for before it
    /// came, is kept.
    #[tokio::test(start_paused = true)]
    async fn sessions_without_a_device_are_closed() {
        let mut l = listener(10).await;
        let (a, _a) = ready("a");
        let (b, _b) = ready("b");
        l.admit(a);
        l.admit(b);
        assert!(l.route("a").is_some());
        // a device of "c" asked before its meter came
        assert!(l.route("c").is_none());
        tokio::time::advance(Duration::from_secs(31)).await;
        let (c, _c) = ready("c");
        l.admit(c);
        assert_eq!(kept(&l), ["a", "c"]);
        tokio::time::advance(Duration::from_secs(31)).await;
        l.prune();
        assert_eq!(kept(&l), ["a", "c"]);
    }

    /// A later session with the title of a meter that is there waits until its device
    /// looked at it, or until the first one ended.
    #[tokio::test(start_paused = true)]
    async fn a_later_session_of_a_title_waits() {
        let mut l = listener_by(4, IdentifyBy::SystemTitle).await;
        let from = |l: &Listener| l.sessions["a"].peer.port();
        let mut far = Vec::new();
        let mut come = |l: &mut Listener, port: u16| {
            let (mut r, f) = ready("a");
            r.peer.set_port(port);
            far.push(f);
            l.admit(r);
        };
        // no device asked for it yet: nothing to prove it with
        come(&mut l, 1);
        come(&mut l, 2);
        assert_eq!(from(&l), 2);
        assert!(l.route("a").is_some());
        for port in 3..10 {
            come(&mut l, port);
        }
        assert_eq!((from(&l), l.len()), (2, 1));
        let mut later = l.newcomers("a").await;
        assert_eq!(later.len(), MAX_NEWCOMERS);
        l.replace("a", later.remove(1).0);
        assert_eq!(from(&l), 4);
        come(&mut l, 10);
        l.end("a");
        assert_eq!(from(&l), 10);
        // one nobody looks at goes after `identify`
        assert!(l.route("a").is_some());
        come(&mut l, 11);
        tokio::time::advance(Duration::from_secs(31)).await;
        l.prune();
        assert_eq!((from(&l), l.newcomers.len()), (10, 0));
    }

    /// A session whose stream broke is closed at the next prune.
    #[tokio::test(start_paused = true)]
    async fn broken_sessions_are_closed() {
        let mut l = listener(10).await;
        let (a, far) = ready("a");
        l.admit(a);
        drop(far);
        let (s, auth) = l.route("a").unwrap();
        let login = Login {
            key: crate::session::Key {
                client: 16,
                server: 1,
                physical: 0,
            },
            auth: auth.clone(),
            max_pdu: 1024,
        };
        let what = AttrRef::new(ClassId::CLOCK, Obis::CLOCK, 2);
        assert!(matches!(
            s.get(&login, &what, None).await,
            Err(SessionError::Broken(_))
        ));
        l.prune();
        assert!(l.is_empty());
    }

    /// At most `max_sessions`: the session no device asked for goes first,
    /// then the least recently used one; the one that came stays.
    #[tokio::test(start_paused = true)]
    async fn sessions_are_bounded() {
        let mut l = listener(2).await;
        let mut far = Vec::new();
        for id in ["a", "b"] {
            let (r, f) = ready(id);
            far.push(f);
            l.admit(r);
        }
        assert!(l.route("a").is_some());
        let (c, f) = ready("c");
        far.push(f);
        l.admit(c);
        assert_eq!(kept(&l), ["a", "c"]);
        tokio::time::advance(Duration::from_secs(1)).await;
        assert!(l.route("c").is_some());
        tokio::time::advance(Duration::from_secs(1)).await;
        let (d, f) = ready("d");
        far.push(f);
        l.admit(d);
        assert_eq!(kept(&l), ["c", "d"]);
        // a meter that dials in again replaces its session, nothing else
        let (d2, f) = ready("d");
        far.push(f);
        l.admit(d2);
        assert_eq!(l.len(), 2);
        // the identities wanted are bounded too
        for i in 0..10 {
            l.route(&format!("x{i}"));
        }
        assert!(l.wanted.len() <= 2);
    }
}
