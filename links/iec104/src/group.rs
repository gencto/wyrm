//! A redundancy group of a controlling station (IEC 60870-5-104 edition 2,
//! §10.3; ADR 0064 amendment 2026-12-16): the connection's `host` and its
//! `backup_hosts` are connections to the same controlled station (its
//! redundant interfaces, or two front ends of it). One of them is in data
//! transfer (STARTDT); the others are kept open in STOPDT and alive by
//! TESTFR, ready to take over.
//!
//! * One keeper task per address connects, holds the connection as a
//!   standby and connects again [`RETRY`] after it ends (also after it was
//!   the active one and died).
//! * The driver takes a standby and starts it ([`Group::promote`]): at
//!   open (the first address that is not down, in the order given) and
//!   when the active connection ends. The stations' images move over and
//!   are interrogated again; `switchovers` counts the takeovers. With no
//!   standby left the connection fails as a single one does, and the
//!   framework opens the group again with its back-off.
//! * IEC 104 says a controlled station sends data on the started
//!   connection only, so a standby carries TESTFR alone.

use crate::channel::{self, Chan, Shared};
use crate::Task;
use rustls_pki_types::ServerName;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::sync::{oneshot, Notify};
use tokio::time::Instant;
use tracing::{debug, info};
use wyrm_core::Value;
use wyrm_link_sdk::driver::DriverError;
use wyrm_link_sdk::LinkError;

/// How long a keeper waits before it connects again.
pub const RETRY: Duration = Duration::from_secs(5);
/// How often a keeper looks at its connection.
const LOOK: Duration = Duration::from_millis(100);
/// Diagnostic counter: a standby took over from the active connection.
pub const SWITCHOVERS: &str = "switchovers";
/// Addresses of one group at most (`host` and three backups).
pub const MAX_ADDRS: usize = 4;

/// One address of the group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Addr {
    pub host: String,
    pub port: u16,
}

impl std::fmt::Display for Addr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.host.contains(':') {
            write!(f, "[{}]:{}", self.host, self.port)
        } else {
            write!(f, "{}:{}", self.host, self.port)
        }
    }
}

/// `backup_hosts`: `host[:port]` (an IPv6 address in brackets with a
/// port), separated by commas or white space; `port` where none is
/// given.
pub fn parse_backups(text: &str, port: u16) -> wyrm_link_sdk::Result<Vec<Addr>> {
    parse(text, port).map_err(|e| LinkError::invalid_parameter(format!("backup_hosts: {e}")))
}

fn parse(text: &str, port: u16) -> Result<Vec<Addr>, String> {
    let mut out = Vec::new();
    for item in text
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
    {
        let addr = if let Some(rest) = item.strip_prefix('[') {
            let (host, after) = rest
                .split_once(']')
                .ok_or_else(|| format!("{item:?}: no closing ]"))?;
            let port = match after {
                "" => port,
                p => p
                    .strip_prefix(':')
                    .and_then(|p| p.parse().ok())
                    .ok_or_else(|| format!("{item:?}: not a port after ]"))?,
            };
            Addr {
                host: host.to_owned(),
                port,
            }
        } else {
            match item.split_once(':') {
                Some((host, p)) if !p.contains(':') => Addr {
                    host: host.to_owned(),
                    port: p.parse().map_err(|_e| format!("{item:?}: not a port"))?,
                },
                // a bare IPv6 address
                _ => Addr {
                    host: item.to_owned(),
                    port,
                },
            }
        };
        if addr.host.is_empty() || addr.port == 0 {
            return Err(format!("{item:?}: no host or port 0"));
        }
        out.push(addr);
    }
    if out.len() >= MAX_ADDRS {
        return Err(format!("{} backups; at most {}", out.len(), MAX_ADDRS - 1));
    }
    Ok(out)
}

/// How the group reaches an address.
#[derive(Clone)]
pub struct Dial {
    pub t0: Duration,
    pub cfg: channel::Cfg,
    /// TLS, and the name checked (`None`: the address's host).
    pub tls: Option<(Arc<rustls::ClientConfig>, Option<ServerName<'static>>)>,
}

/// A TCP (and TLS) connection to `addr` within `t0`.
pub async fn connect(addr: &Addr, dial: &Dial) -> Result<Box<dyn channel::Io>, DriverError> {
    let connect = TcpStream::connect((addr.host.trim(), addr.port));
    let stream = tokio::time::timeout(dial.t0, connect)
        .await
        .map_err(|_elapsed| DriverError::Transport("connect: timed out (t0)".into()))?
        .map_err(|e| DriverError::Transport(format!("connect: {e}")))?;
    if let Err(e) = stream.set_nodelay(true) {
        debug!("nodelay: {e}");
    }
    let Some((config, name)) = &dial.tls else {
        return Ok(Box::new(stream));
    };
    let name = match name {
        Some(name) => name.clone(),
        None => crate::tls::server_name(&addr.host)
            .map_err(|e| DriverError::Transport(format!("TLS: {e}")))?,
    };
    let handshake = tokio_rustls::TlsConnector::from(config.clone()).connect(name, stream);
    Ok(Box::new(
        tokio::time::timeout(dial.t0, handshake)
            .await
            .map_err(|_elapsed| DriverError::Transport("TLS: timed out (t0)".into()))?
            .map_err(|e| DriverError::Transport(format!("TLS: {e}")))?,
    ))
}

/// A connection in data transfer.
pub struct Active {
    pub shared: Arc<Shared>,
    pub chan: Chan,
    pub(crate) _task: Task,
    pub addr: String,
}

/// A connection held in STOPDT.
struct Standby {
    shared: Arc<Shared>,
    chan: Chan,
    task: Task,
    go: Arc<Notify>,
    started: oneshot::Receiver<Result<(), channel::End>>,
}

/// What an address is doing.
enum Role {
    Connecting,
    Standby(Standby),
    /// Taken by the driver; the keeper waits for it to end.
    Active(Arc<Shared>),
    Down(String),
}

impl Role {
    fn name(&self) -> &'static str {
        match self {
            Role::Connecting => "connecting",
            Role::Standby(_) => "standby",
            Role::Active(_) => "active",
            Role::Down(_) => "down",
        }
    }
}

struct Slot {
    addr: Addr,
    role: Role,
}

type Slots = Arc<Mutex<Vec<Slot>>>;

fn lock(slots: &Slots) -> MutexGuard<'_, Vec<Slot>> {
    slots.lock().unwrap_or_else(|p| p.into_inner())
}

/// What a device action shows of the group.
#[derive(Clone)]
pub struct View(Slots);

impl View {
    /// One row per address: `address`, `role`, `error`.
    pub fn rows(&self) -> Vec<Value> {
        lock(&self.0)
            .iter()
            .map(|s| {
                let error = match &s.role {
                    Role::Down(why) => why.clone(),
                    _ => String::new(),
                };
                Value::Map(
                    [
                        ("address".to_owned(), Value::Str(s.addr.to_string())),
                        ("role".to_owned(), Value::from(s.role.name())),
                        ("error".to_owned(), Value::Str(error)),
                    ]
                    .into_iter()
                    .collect(),
                )
            })
            .collect()
    }
}

/// The keepers of a group; they stop when it is dropped.
pub struct Group {
    slots: Slots,
    t1: Duration,
    _keepers: Vec<Task>,
}

impl Group {
    pub fn start(addrs: Vec<Addr>, dial: Dial) -> Group {
        let slots: Slots = Arc::new(Mutex::new(
            addrs
                .into_iter()
                .map(|addr| Slot {
                    addr,
                    role: Role::Connecting,
                })
                .collect(),
        ));
        let n = lock(&slots).len();
        let keepers = (0..n)
            .map(|i| Task(tokio::spawn(keep(slots.clone(), i, dial.clone()))))
            .collect();
        Group {
            slots,
            t1: dial.cfg.t1,
            _keepers: keepers,
        }
    }

    pub fn view(&self) -> View {
        View(self.slots.clone())
    }

    /// Why no address is in data transfer, for an error.
    fn reasons(&self) -> String {
        let reasons: Vec<String> = lock(&self.slots)
            .iter()
            .map(|s| match &s.role {
                Role::Down(why) => format!("{}: {why}", s.addr),
                r => format!("{}: {}", s.addr, r.name()),
            })
            .collect();
        reasons.join("; ")
    }

    /// The first address in order that is not down, once it is a standby.
    /// With `skip`, an address still connecting is passed over.
    fn first_ready(&self, skip: bool) -> Option<Result<(usize, Standby), ()>> {
        let mut slots = lock(&self.slots);
        for (i, s) in slots.iter_mut().enumerate() {
            match &s.role {
                Role::Down(_) | Role::Active(_) => continue,
                Role::Connecting if skip => continue,
                Role::Connecting => return None,
                Role::Standby(st) if st.shared.lock().dead.is_some() => continue,
                Role::Standby(_) => {
                    let Role::Standby(st) = std::mem::replace(&mut s.role, Role::Connecting) else {
                        return None;
                    };
                    s.role = Role::Active(st.shared.clone());
                    return Some(Ok((i, st)));
                }
            }
        }
        Some(Err(()))
    }

    /// Start a standby: the first address in order that is not down,
    /// waiting up to `wait` for one that still connects before it (at
    /// open); after `wait`, the first standby.
    pub async fn promote(&self, wait: Duration) -> Result<Active, DriverError> {
        let deadline = Instant::now() + wait;
        loop {
            match self.first_ready(Instant::now() >= deadline) {
                Some(Ok((i, st))) => match self.begin(i, st).await {
                    Ok(active) => return Ok(active),
                    Err(why) => debug!("standby did not start: {why}"),
                },
                Some(Err(())) => {
                    return Err(DriverError::Transport(format!(
                        "no connection of the redundancy group is up ({})",
                        self.reasons()
                    )));
                }
                None => tokio::time::sleep(LOOK).await,
            }
        }
    }

    /// STARTDT on standby `i`.
    async fn begin(&self, i: usize, st: Standby) -> Result<Active, String> {
        st.go.notify_one();
        let why = match tokio::time::timeout(self.t1 + LOOK, st.started).await {
            Ok(Ok(Ok(()))) => {
                let addr = lock(&self.slots)
                    .get(i)
                    .map(|s| s.addr.to_string())
                    .unwrap_or_default();
                info!(%addr, "connection in data transfer");
                return Ok(Active {
                    shared: st.shared,
                    chan: st.chan,
                    _task: st.task,
                    addr,
                });
            }
            Ok(Ok(Err(why))) => why.to_string(),
            Ok(Err(_gone)) => "the connection ended".to_owned(),
            Err(_elapsed) => "no STARTDT confirmation".to_owned(),
        };
        if let Some(s) = lock(&self.slots).get_mut(i) {
            s.role = Role::Down(why.clone());
        }
        // the keeper sees its dead connection and connects again
        st.shared.lock().dead.get_or_insert(channel::End::NoStart);
        Err(why)
    }
}

/// The keeper of address `i`.
async fn keep(slots: Slots, i: usize, dial: Dial) {
    let Some(addr) = lock(&slots).get(i).map(|s| s.addr.clone()) else {
        return;
    };
    loop {
        set(&slots, i, Role::Connecting);
        match connect(&addr, &dial).await {
            Err(e) => {
                debug!(%addr, "standby: {e}");
                set(&slots, i, Role::Down(e.to_string()));
            }
            Ok(io) => {
                let shared = Arc::new(Shared::default());
                let go = Arc::new(Notify::new());
                let (chan, started, task) =
                    channel::start(io, dial.cfg, shared.clone(), Some(go.clone()));
                let task = Task(tokio::spawn(task));
                set(
                    &slots,
                    i,
                    Role::Standby(Standby {
                        shared: shared.clone(),
                        chan,
                        task,
                        go,
                        started,
                    }),
                );
                let why = watch(&slots, i, &shared).await;
                debug!(%addr, "connection ended: {why}");
                set(&slots, i, Role::Down(why));
            }
        }
        tokio::time::sleep(RETRY).await;
    }
}

/// Until the connection of `shared` ends (as a standby or after the
/// driver took it): why.
async fn watch(slots: &Slots, i: usize, shared: &Arc<Shared>) -> String {
    loop {
        tokio::time::sleep(LOOK).await;
        if let Some(why) = &shared.lock().dead {
            return why.to_string();
        }
        let gone = lock(slots).get(i).is_none_or(|s| match &s.role {
            Role::Standby(st) => !Arc::ptr_eq(&st.shared, shared),
            Role::Active(a) => !Arc::ptr_eq(a, shared),
            Role::Connecting | Role::Down(_) => true,
        });
        if gone {
            return "replaced".to_owned();
        }
    }
}

fn set(slots: &Slots, i: usize, role: Role) {
    if let Some(s) = lock(slots).get_mut(i) {
        s.role = role;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backups_parse_with_and_without_ports() {
        let a = parse_backups("10.0.0.2, rtu-b:2405 [fe80::1]:19998", 2404).unwrap();
        let shown: Vec<String> = a.iter().map(ToString::to_string).collect();
        assert_eq!(shown, ["10.0.0.2:2404", "rtu-b:2405", "[fe80::1]:19998",]);
        assert!(parse_backups("", 2404).unwrap().is_empty());
        assert!(parse_backups("a:x", 2404).is_err());
        assert!(parse_backups("[::1", 2404).is_err());
        assert!(parse_backups("a:0", 2404).is_err());
        assert!(parse_backups("a b c d", 2404).is_err());
    }
}
