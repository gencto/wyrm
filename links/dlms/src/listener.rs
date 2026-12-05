//! Meters that dial in (ADR 0059 part 4, `tcp_listener`): the link listens,
//! a meter (a GPRS modem) opens a TCP session, the link associates with
//! the connection's credentials and reads the meter's identity (its
//! logical device name `0.0.42.0.0.255`, its serial number
//! `0.0.96.1.0.255`, or the peer's address), and reports an [`Arrival`]
//! named `meter_<identity>`. The device's polls go to the session of its
//! `identity`; a second session of the same identity replaces the first.
//!
//! Peers outside `allowed_peers` (when it is set) are closed at once. A
//! session is identified within `identify_s` or closed; at most
//! [`MAX_PENDING`] sessions wait to be identified.

use crate::axdr::Data;
use crate::convert;
use crate::obis::Obis;
use crate::session::{Framing, Login, Session};
use crate::xdlms::AttrRef;
use std::collections::{BTreeMap, HashMap};
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;
use thiserror::Error;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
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
}

/// A meter's session that is identified.
pub struct Dialled {
    pub session: Session,
    pub peer: SocketAddr,
    /// When it came (µs since 1970).
    pub since_us: u64,
}

struct Ready {
    identity: String,
    peer: SocketAddr,
    session: Session,
}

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
    pub sessions: HashMap<String, Dialled>,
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
            note,
            _task: task,
        })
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
            let dialled = Dialled {
                session: r.session,
                peer: r.peer,
                since_us: wyrm_core::clock::now_us(),
            };
            // a second session of the same meter replaces the first
            self.sessions.insert(r.identity.clone(), dialled);
            if !self.cfg.auto_add {
                continue;
            }
            let login = &self.cfg.login;
            let auth = match login.auth {
                crate::acse::Auth::None => "none",
                crate::acse::Auth::Low(_) => "low",
            };
            let params = Value::Map(BTreeMap::from([
                ("identity".to_owned(), Value::Str(r.identity.clone())),
                (
                    "server_address".to_owned(),
                    Value::UInt(u64::from(login.key.server)),
                ),
                (
                    "client_address".to_owned(),
                    Value::UInt(u64::from(login.key.client)),
                ),
                ("auth".to_owned(), Value::from(auth)),
            ]));
            let dev = <crate::Dev as wyrm_link_sdk::driver::Params>::from_value(&params)
                .map_err(|e| DriverError::Device(e.to_string()))?;
            return Ok(Arrival {
                name,
                dev,
                display: Some(r.identity),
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
async fn identify(stream: TcpStream, peer: SocketAddr, cfg: &ListenCfg) -> Result<Ready, String> {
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
        IdentifyBy::LogicalDeviceName => AttrRef::new(1, Obis::LDN, 2),
        IdentifyBy::SerialNumber => AttrRef::new(1, Obis::SERIAL, 2),
    };
    let got = session
        .get(&cfg.login, &what, None)
        .await
        .map_err(|e| e.to_string())?;
    let identity = got
        .map_err(|refusal| format!("{what}: {refusal}"))
        .and_then(|d: Data| {
            convert::identity_text(&d).ok_or_else(|| format!("{what}: no identity in {d:?}"))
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
}
