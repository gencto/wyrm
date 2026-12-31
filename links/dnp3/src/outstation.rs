//! The outstation side (`tcp_server`, ADR 0059 amendment 2026-12-16, ADR
//! 0024): WYRM serves its tree to DNP3 masters (a SCADA, a gateway).
//!
//! * Devices are the outstation addresses served, points the objects by
//!   type and index. Two devices with one address: the first by name
//!   serves it, the other fails. Within a device a `(type, index)` is
//!   served once (the first point by id; another one gets an error when
//!   the tree sets it).
//! * **Static values come from the tree** (ADR 0024): a value set on a
//!   point is what a master reads, encoded in the point's variation
//!   (`ao_variation` for analog inputs and outputs: g30/g40 v1, v2, v5/v3,
//!   v6/v4). A point the tree never set is reported with the RESTART flag
//!   and without ONLINE (value 0): a master shows it as not valid.
//! * **Events**: a change of a point with `event_class` 1–3 is an event of
//!   that class with the host's time, kept per master session (at most
//!   `event_buffer`, the oldest dropped with IIN2.3), sent on a class read
//!   or unsolicited when the master enabled that class, and dropped once
//!   the fragment that carried it is confirmed.
//! * **Commands**: CROB (g12 v1) on binary outputs, g41 v1–v4 on analog
//!   outputs with `writable_by_master`, by SELECT/OPERATE (same objects,
//!   next sequence, within `select_s`), DIRECT_OPERATE or
//!   DIRECT_OPERATE_NR. The value is published to the tree and only then
//!   answered (echo with status SUCCESS). Refused: NOT_SUPPORTED for a
//!   point that is not there or not `writable_by_master`, NO_SELECT for an
//!   OPERATE without its SELECT, TIMEOUT for one after `select_s`,
//!   FORMAT_ERROR for a value the point's variation cannot hold. A request
//!   with one object refused changes nothing: its other objects are
//!   answered NON_PARTICIPATING.
//! * Also answered: integrity and class reads, reads of one type (v0 or
//!   any variation: the point's own is sent), IMMED_FREEZE(_NR) (frozen
//!   counters take the counters' values of the same index), WRITE of
//!   IIN1.7 (clears DEVICE_RESTART) and of the time (confirmed, not
//!   applied to the host clock), RECORD_CURRENT_TIME, DELAY_MEASURE (0),
//!   ENABLE/DISABLE_UNSOLICITED by class. Other functions get
//!   NO_FUNC_CODE_SUPPORT (restarts, FREEZE_CLEAR, FREEZE_AT_TIME), other
//!   objects OBJECT_UNKNOWN (device attributes, g80 reads).
//! * A session starts with a null unsolicited response (IIN1.7 set) when
//!   `unsolicited` is on.
//! * With `sav5` each session challenges a master's critical requests
//!   before they reach this owner ([`crate::sav5`], in `session.rs`).

use crate::app::{self, CommandStatus, Function, Iin, IinBit};
use crate::listener::Net;
use crate::objects::{self, time_octets, Data, DoubleBit, Flags, PointType, Qualifier, Raw};
use crate::session::{self, Down, Fragment, Served as ServedAddrs, Up};
use crate::{decode, AoVariation, Dnp3Driver, Point};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::{mpsc, Semaphore};
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::Instant;
use tracing::{debug, info};
use wyrm_core::Value;
use wyrm_link_sdk::driver::{Changed, DriverError, Outcome, Outcomes, PointId, Remote, Served};

/// Requests waiting for the owner task.
const QUEUE: usize = 64;
/// The largest application fragment sent (IEEE 1815 default).
const MAX_FRAGMENT: usize = 2048;
/// Application header of a response: control, function, IIN.
const RESPONSE_HEADER: usize = 4;
/// Static objects under one header at most.
const PER_HEADER: usize = 64;
/// How long a listener waits for its port (one closed just before).
const BIND_WAIT: Duration = Duration::from_millis(1500);

/// Session ids, unique in the process.
static NEXT_CLIENT: AtomicU64 = AtomicU64::new(1);

/// What opening a server needs.
#[derive(Debug, Clone)]
pub struct Cfg {
    pub listen_host: String,
    pub listen_port: u16,
    pub allowed: Vec<Net>,
    pub max_clients: usize,
    pub master: u16,
    pub timeout: Duration,
    /// A quiet master is asked for its link status after this time.
    pub keep_alive: Option<Duration>,
    pub select: Duration,
    pub unsolicited: bool,
    pub max_events: usize,
    /// IEC 62351-3: masters connect over TLS.
    pub tls: Option<Arc<rustls::ServerConfig>>,
    /// The TLS takes only masters with a certificate of `client_ca_pem`.
    pub client_auth: bool,
    /// Secure Authentication (SAv5) of masters, when it is on.
    pub sav5: Option<Arc<crate::sav5::OutstationCfg>>,
}

/// One object served.
#[derive(Debug, Clone)]
struct Obj {
    id: PointId,
    p: Point,
    /// The value served; `None`: the tree never set it.
    raw: Option<Raw>,
}

/// One outstation address served.
#[derive(Debug, Clone)]
struct Station {
    dev: String,
    /// By `(static group, index)`.
    objs: BTreeMap<(u8, u16), Obj>,
}

/// One event waiting for a master.
#[derive(Debug, Clone)]
struct Event {
    id: u64,
    class: u8,
    group: u8,
    bytes: Vec<u8>,
}

/// A SELECT waiting for its OPERATE.
struct Selected {
    seq: u8,
    objects: Vec<u8>,
    at: Instant,
}

/// One master session's state of one outstation address.
struct PerStation {
    restart: bool,
    /// Unsolicited responses enabled, classes 1–3.
    enabled: [bool; 3],
    useq: u8,
    /// An unsolicited response waits for its confirm.
    in_flight: bool,
    events: VecDeque<Event>,
    overflow: bool,
    selected: Option<Selected>,
}

impl PerStation {
    fn new() -> Self {
        PerStation {
            restart: true,
            enabled: [false; 3],
            useq: 0,
            in_flight: false,
            events: VecDeque::new(),
            overflow: false,
            selected: None,
        }
    }

    /// IIN of what waits: the restart, event classes not in `sent`, an
    /// overflow.
    fn iin(&self, sent: &HashSet<u64>) -> Iin {
        let mut iin = Iin::NONE;
        if self.restart {
            iin.insert(IinBit::DeviceRestart);
        }
        for e in self.events.iter().filter(|e| !sent.contains(&e.id)) {
            iin.insert(match e.class {
                1 => IinBit::Class1Events,
                2 => IinBit::Class2Events,
                _ => IinBit::Class3Events,
            });
        }
        if self.overflow {
            iin.insert(IinBit::EventBufferOverflow);
        }
        iin
    }
}

struct Client {
    peer: SocketAddr,
    tx: mpsc::Sender<Down>,
    at: BTreeMap<u16, PerStation>,
}

/// A running outstation side.
pub struct Server {
    cfg: Cfg,
    rx: mpsc::Receiver<Up>,
    task: JoinHandle<()>,
    note: Option<String>,
    served: Arc<RwLock<ServedAddrs>>,
    stations: BTreeMap<u16, Station>,
    clients: BTreeMap<u64, Client>,
    pending: Option<(u64, u16, Instant, Vec<u8>)>,
    changed: Vec<Changed>,
    /// Fragments to send once the values are published.
    outbox: Vec<(mpsc::Sender<Down>, Down)>,
    next_event: u64,
    /// SAv5 counters of every session.
    sav5_stats: Arc<crate::sav5::Stats>,
}

impl Drop for Server {
    /// Closes the listener and, with it, every master's session.
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Bind `addr`, waiting up to [`BIND_WAIT`] while the port is in use.
async fn bind(addr: SocketAddr) -> std::io::Result<TcpListener> {
    let deadline = Instant::now() + BIND_WAIT;
    loop {
        match TcpListener::bind(addr).await {
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse && Instant::now() < deadline => {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            r => return r,
        }
    }
}

/// Open the listener of the outstation side.
pub async fn open(cfg: Cfg) -> Result<Server, DriverError> {
    let target = format!("{}:{}", cfg.listen_host.trim(), cfg.listen_port);
    let mut addrs: Vec<SocketAddr> = tokio::net::lookup_host(&target)
        .await
        .map_err(|e| DriverError::Transport(format!("resolve {target}: {e}")))?
        .collect();
    addrs.sort_unstable();
    addrs.dedup();
    let mut listeners = Vec::new();
    let mut missing = None;
    for addr in addrs {
        match bind(addr).await {
            Ok(l) => listeners.push(l),
            // `localhost` on a host without IPv6: `::1` is left out
            Err(e)
                if e.kind() == std::io::ErrorKind::AddrNotAvailable
                    || e.raw_os_error() == Some(EAFNOSUPPORT) =>
            {
                debug!(%addr, "not listening there: {e}");
                missing.get_or_insert(format!("listen on {addr}: {e}"));
            }
            Err(e) => return Err(DriverError::Transport(format!("listen on {addr}: {e}"))),
        }
    }
    if listeners.is_empty() {
        return Err(DriverError::Transport(
            missing.unwrap_or_else(|| format!("resolve {target}: no address")),
        ));
    }
    let wide: Vec<String> = listeners
        .iter()
        .filter_map(|l| l.local_addr().ok())
        .filter(|a| !a.ip().is_loopback())
        .map(|a| a.to_string())
        .collect();
    let note = (!wide.is_empty() && !(cfg.tls.is_some() && cfg.client_auth)).then(|| {
        let what = match (cfg.tls.is_some(), cfg.sav5.is_some()) {
            (true, _) => "TLS without client_ca_pem takes any master",
            (false, true) => "DNP3 without TLS has no authentication of reads",
            (false, false) => "DNP3 without Secure Authentication or TLS has no authentication",
        };
        let does = if cfg.sav5.is_some() {
            "reads the served values (commands need SAv5)"
        } else {
            "reads the served values and sends the commands a master may send"
        };
        format!(
            "listening on {}, not loopback: {what}, any host that reaches this port {does}{}",
            wide.join(", "),
            if cfg.allowed.is_empty() {
                " (allowed_peers is empty)"
            } else {
                ""
            }
        )
    });
    let (tx, rx) = mpsc::channel(QUEUE);
    let served = Arc::new(RwLock::new(ServedAddrs::default()));
    let places = Arc::new(Semaphore::new(cfg.max_clients));
    let sav5_stats = Arc::new(crate::sav5::Stats::default());
    let scfg = session::Cfg {
        master: cfg.master,
        timeout: cfg.timeout,
        keep_alive: cfg.keep_alive,
        served: served.clone(),
        sav5: cfg.sav5.clone(),
        sav5_stats: sav5_stats.clone(),
    };
    let (acfg, ascfg) = (cfg.clone(), scfg);
    let task = tokio::spawn(async move {
        let mut set = JoinSet::new();
        for l in listeners {
            set.spawn(accept(
                l,
                acfg.clone(),
                ascfg.clone(),
                places.clone(),
                tx.clone(),
            ));
        }
        while set.join_next().await.is_some() {}
    });
    Ok(Server {
        cfg,
        rx,
        task,
        note,
        served,
        stations: BTreeMap::new(),
        clients: BTreeMap::new(),
        pending: None,
        changed: Vec::new(),
        outbox: Vec::new(),
        sav5_stats,
        next_event: 1,
    })
}

/// `EAFNOSUPPORT` on Linux, macOS and the BSDs (a host without IPv6).
#[cfg(target_os = "linux")]
const EAFNOSUPPORT: i32 = 97;
#[cfg(not(target_os = "linux"))]
const EAFNOSUPPORT: i32 = 47;

/// Accept the masters of one listener until it fails (or the task is
/// aborted: the sessions end with it).
async fn accept(
    listener: TcpListener,
    cfg: Cfg,
    scfg: session::Cfg,
    places: Arc<Semaphore>,
    up: mpsc::Sender<Up>,
) {
    let mut sessions = JoinSet::new();
    let why = loop {
        tokio::select! {
            r = listener.accept() => match r {
                Ok((stream, peer)) => {
                    if !cfg.allowed.is_empty() && !cfg.allowed.iter().any(|n| n.contains(peer.ip())) {
                        info!(%peer, "master refused: not in allowed_peers");
                        continue;
                    }
                    let Ok(place) = places.clone().try_acquire_owned() else {
                        info!(%peer, "master refused: {} connected", cfg.max_clients);
                        continue;
                    };
                    if let Err(e) = stream.set_nodelay(true) {
                        debug!("nodelay: {e}");
                    }
                    let client = NEXT_CLIENT.fetch_add(1, Ordering::Relaxed);
                    let (up, scfg, tls, timeout) =
                        (up.clone(), scfg.clone(), cfg.tls.clone(), cfg.timeout);
                    sessions.spawn(async move {
                        match tls {
                            None => session::run(stream, scfg, client, peer, up).await,
                            Some(tls) => {
                                let accept = tokio_rustls::TlsAcceptor::from(tls).accept(stream);
                                match tokio::time::timeout(timeout, accept).await {
                                    Ok(Ok(stream)) => {
                                        session::run(stream, scfg, client, peer, up).await;
                                    }
                                    Ok(Err(e)) => info!(%peer, "master refused: TLS: {e}"),
                                    Err(_elapsed) => {
                                        info!(%peer, "master refused: TLS handshake timed out");
                                    }
                                }
                            }
                        }
                        drop(place);
                    });
                }
                Err(e) => break format!("accept: {e}"),
            },
            Some(_) = sessions.join_next(), if !sessions.is_empty() => {}
        }
    };
    if up.send(Up::Down(why)).await.is_err() {
        debug!("the owner is gone");
    }
}

// ---------------------------------------------------------------- values

/// The static `(group, variation)` a point is served in.
fn static_gv(p: &Point) -> (u8, u8) {
    let g = p.ty.static_group();
    let v = match p.ty {
        PointType::BinaryInput | PointType::BinaryOutput | PointType::DoubleBitInput => 2,
        PointType::Counter | PointType::FrozenCounter => 1,
        PointType::AnalogInput => match p.ao_variation {
            AoVariation::Int32 => 1,
            AoVariation::Int16 => 2,
            AoVariation::Float32 => 5,
            AoVariation::Float64 => 6,
        },
        PointType::AnalogOutput => match p.ao_variation {
            AoVariation::Int32 => 1,
            AoVariation::Int16 => 2,
            AoVariation::Float32 => 3,
            AoVariation::Float64 => 4,
        },
    };
    (g, v)
}

/// The event `(group, variation)` of a point: with the absolute time.
fn event_gv(p: &Point) -> (u8, u8) {
    let v = |a: AoVariation| match a {
        AoVariation::Int32 => 3,
        AoVariation::Int16 => 4,
        AoVariation::Float32 => 7,
        AoVariation::Float64 => 8,
    };
    match p.ty {
        PointType::BinaryInput => (2, 2),
        PointType::DoubleBitInput => (4, 2),
        PointType::BinaryOutput => (11, 2),
        PointType::Counter => (22, 5),
        PointType::FrozenCounter => (23, 5),
        PointType::AnalogInput => (32, v(p.ao_variation)),
        PointType::AnalogOutput => (42, v(p.ao_variation)),
    }
}

fn point_err(m: impl Into<String>) -> DriverError {
    DriverError::Point(m.into())
}

/// The raw value of `(v − offset) / scale` in the point's variation.
fn scaled_raw(p: &Point, v: &Value) -> Result<f64, DriverError> {
    let x = decode::number(v).ok_or_else(|| point_err("expected a number"))?;
    if p.scale == 0.0 {
        return Err(point_err("scale 0: no raw value gives this"));
    }
    Ok((x - p.offset) / p.scale)
}

fn whole(raw: f64) -> Result<i64, DriverError> {
    wyrm_core::value::whole(raw.round()).map_err(|e| point_err(format!("{raw}: {e}")))
}

/// What a value set in the tree serves.
fn raw_of(p: &Point, v: &Value) -> Result<Raw, DriverError> {
    let out_of = |raw: f64| point_err(format!("{raw} is out of the variation's range"));
    Ok(match p.ty {
        PointType::BinaryInput | PointType::BinaryOutput => {
            Raw::Bool(decode::state(v).ok_or_else(|| point_err("expected true or false"))?)
        }
        PointType::DoubleBitInput => {
            let d = match v {
                Value::Str(s) => DoubleBit::from_name(s),
                other => decode::number(other)
                    .and_then(|n| wyrm_core::value::whole(n).ok())
                    .and_then(|n| u8::try_from(n).ok())
                    .and_then(|n| DoubleBit::try_from(n).ok()),
            };
            Raw::Double(d.ok_or_else(|| {
                point_err(
                    "expected a double-bit state (0-3 or intermediate, off, on, indeterminate)",
                )
            })?)
        }
        PointType::Counter | PointType::FrozenCounter => {
            let raw = scaled_raw(p, v)?;
            Raw::Count(u32::try_from(whole(raw)?).map_err(|_e| out_of(raw))?)
        }
        PointType::AnalogInput | PointType::AnalogOutput => {
            let raw = scaled_raw(p, v)?;
            match p.ao_variation {
                AoVariation::Int32 => {
                    Raw::Int(i32::try_from(whole(raw)?).map_err(|_e| out_of(raw))?)
                }
                AoVariation::Int16 => Raw::Int(i32::from(
                    i16::try_from(whole(raw)?).map_err(|_e| out_of(raw))?,
                )),
                AoVariation::Float32 => {
                    Raw::Float(f64::from(objects::single(raw).ok_or_else(|| out_of(raw))?))
                }
                AoVariation::Float64 if raw.is_finite() => Raw::Float(raw),
                AoVariation::Float64 => return Err(out_of(raw)),
            }
        }
    })
}

/// The flags and value octets of a point object (after its index).
fn encode(p: &Point, raw: Option<Raw>, out: &mut Vec<u8>) {
    let flags = if raw.is_some() {
        Flags::ONLINE.bits()
    } else {
        Flags::RESTART.bits()
    };
    let raw = raw.unwrap_or(match p.ty {
        PointType::BinaryInput | PointType::BinaryOutput => Raw::Bool(false),
        PointType::DoubleBitInput => Raw::Double(DoubleBit::Intermediate),
        PointType::Counter | PointType::FrozenCounter => Raw::Count(0),
        _ => Raw::Int(0),
    });
    match raw {
        Raw::Bool(on) => out.push(flags | if on { Flags::STATE } else { 0 }),
        Raw::Double(d) => out.push(flags | (d.code() << 6)),
        Raw::Count(c) => {
            out.push(flags);
            out.extend_from_slice(&c.to_le_bytes());
        }
        Raw::Int(_) | Raw::Float(_) => {
            out.push(flags);
            // the point's variation decides the number (static and event)
            let x = raw.number();
            match p.ao_variation {
                AoVariation::Int32 => out.extend_from_slice(&clamp_i32(x).to_le_bytes()),
                AoVariation::Int16 => out.extend_from_slice(&clamp_i16(x).to_le_bytes()),
                AoVariation::Float32 => {
                    out.extend_from_slice(&objects::single(x).unwrap_or(f32::NAN).to_le_bytes());
                }
                AoVariation::Float64 => out.extend_from_slice(&x.to_le_bytes()),
            }
        }
    }
}

fn clamp_i32(x: f64) -> i32 {
    wyrm_core::value::whole(x.round())
        .ok()
        .and_then(|w| i32::try_from(w).ok())
        .unwrap_or(0)
}

fn clamp_i16(x: f64) -> i16 {
    wyrm_core::value::whole(x.round())
        .ok()
        .and_then(|w| i16::try_from(w).ok())
        .unwrap_or(0)
}

// ---------------------------------------------------------------- requests

/// Which objects of a header a request names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sel {
    All,
    Range(u16, u16),
    /// At most this many (qualifier 0x07, 0x08).
    Count(u16),
}

/// An object header without objects.
type Header = (u8, u8, Sel);

/// The headers of a request without objects (a READ, a freeze, enabling
/// unsolicited); `None` when one does not parse.
fn headers(req: &[u8]) -> Option<Vec<Header>> {
    let mut out = Vec::new();
    let mut rest = req;
    while let [g, v, q, tail @ ..] = rest {
        let (sel, tail) = match (Qualifier::try_from(*q), tail) {
            (Ok(Qualifier::All), t) => (Sel::All, t),
            (Ok(Qualifier::Range8), [a, b, t @ ..]) => {
                (Sel::Range(u16::from(*a), u16::from(*b)), t)
            }
            (Ok(Qualifier::Range16), [a0, a1, b0, b1, t @ ..]) => (
                Sel::Range(
                    u16::from_le_bytes([*a0, *a1]),
                    u16::from_le_bytes([*b0, *b1]),
                ),
                t,
            ),
            (Ok(Qualifier::Count8), [n, t @ ..]) => (Sel::Count(u16::from(*n)), t),
            (Ok(Qualifier::Count16), [n0, n1, t @ ..]) => {
                (Sel::Count(u16::from_le_bytes([*n0, *n1])), t)
            }
            _ => return None,
        };
        out.push((*g, *v, sel));
        rest = tail;
    }
    rest.is_empty().then_some(out)
}

/// The command objects of a request: for each, the offset of its status
/// octet (to echo the request with the status set) and its index.
fn command_slots(req: &[u8]) -> Option<Vec<(usize, u16)>> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < req.len() {
        let g = *req.get(at)?;
        let v = *req.get(at + 1)?;
        let q = Qualifier::try_from(*req.get(at + 2)?).ok()?;
        let body = match (g, v) {
            (12, 1) => 11,
            (41, 1) => 5,
            (41, 2) => 3,
            (41, 3) => 5,
            (41, 4) => 9,
            _ => return None,
        };
        let (count, wide) = match q {
            Qualifier::Prefix8 => (usize::from(*req.get(at + 3)?), false),
            Qualifier::Prefix16 => (
                usize::from(u16::from_le_bytes([*req.get(at + 3)?, *req.get(at + 4)?])),
                true,
            ),
            _ => return None,
        };
        at += if wide { 5 } else { 4 };
        for _ in 0..count {
            let index = if wide {
                let i = u16::from_le_bytes([*req.get(at)?, *req.get(at + 1)?]);
                at += 2;
                i
            } else {
                let i = u16::from(*req.get(at)?);
                at += 1;
                i
            };
            at += body;
            // the status is the last octet of the object
            req.get(at - 1)?;
            out.push((at - 1, index));
        }
    }
    Some(out)
}

/// What answering one request makes.
struct Answer {
    blocks: Vec<Block>,
    errors: Iin,
    /// No response (a _NR function).
    quiet: bool,
}

impl Answer {
    fn error(bit: IinBit) -> Self {
        Answer {
            blocks: Vec::new(),
            errors: bit.into(),
            quiet: false,
        }
    }

    fn empty() -> Self {
        Answer {
            blocks: Vec::new(),
            errors: Iin::NONE,
            quiet: false,
        }
    }
}

/// Objects under one header; `event` when it is one event.
struct Block {
    bytes: Vec<u8>,
    event: Option<u64>,
}

/// Pack blocks into the fragments of one response (or unsolicited
/// response) starting at `seq`. Every fragment but the last, and every
/// fragment with events, asks for a confirm.
fn fragments(blocks: Vec<Block>, seq: u8, uns: bool, iin: Iin) -> Vec<Fragment> {
    let room = MAX_FRAGMENT - RESPONSE_HEADER;
    let mut parts: Vec<(Vec<u8>, Vec<u64>)> = vec![(Vec::new(), Vec::new())];
    for b in blocks {
        if b.bytes.len() > room {
            debug!("an object block of {} octets is not sent", b.bytes.len());
            continue;
        }
        let fits = parts
            .last()
            .is_some_and(|(o, _)| o.len() + b.bytes.len() <= room);
        if !fits {
            parts.push((Vec::new(), Vec::new()));
        }
        if let Some((o, e)) = parts.last_mut() {
            o.extend_from_slice(&b.bytes);
            e.extend(b.event);
        }
    }
    let n = parts.len();
    let func = if uns {
        Function::UnsolicitedResponse
    } else {
        Function::Response
    };
    parts
        .into_iter()
        .enumerate()
        .map(|(i, (objects, events))| {
            let seq = (seq.wrapping_add(u8::try_from(i).unwrap_or(0))) & 0x0F;
            let fin = i + 1 == n;
            let con = uns || !fin || !events.is_empty();
            let c = app::Control {
                fir: i == 0,
                fin,
                con,
                uns,
                seq,
            };
            Fragment {
                apdu: app::response(c, func, iin, &objects),
                seq,
                con,
                uns,
                events,
            }
        })
        .collect()
}

/// Static objects of `objs` (sorted by group and index): runs of one
/// variation and contiguous indices, at most [`PER_HEADER`] per header.
fn static_blocks<'a>(objs: impl Iterator<Item = &'a Obj>, out: &mut Vec<Block>) {
    let mut run: Vec<&Obj> = Vec::new();
    let flush = |run: &mut Vec<&Obj>, out: &mut Vec<Block>| {
        let (Some(first), Some(last)) = (run.first(), run.last()) else {
            return;
        };
        let (g, v) = static_gv(&first.p);
        let mut bytes = objects::range_header(g, v, first.p.index, last.p.index);
        for o in run.iter() {
            encode(&o.p, o.raw, &mut bytes);
        }
        out.push(Block { bytes, event: None });
        run.clear();
    };
    for o in objs {
        let joins = run.last().is_some_and(|l| {
            static_gv(&l.p) == static_gv(&o.p)
                && l.p.index.checked_add(1) == Some(o.p.index)
                && run.len() < PER_HEADER
        });
        if !joins {
            flush(&mut run, out);
        }
        run.push(o);
    }
    flush(&mut run, out);
}

/// The bytes of one event (qualifier 0x28, one object).
fn event_bytes(p: &Point, raw: Raw, time_ms: u64) -> (u8, Vec<u8>) {
    let (g, v) = event_gv(p);
    let mut out = vec![g, v, Qualifier::Prefix16.code(), 1, 0];
    out.extend_from_slice(&p.index.to_le_bytes());
    encode(p, Some(raw), &mut out);
    out.extend_from_slice(&time_octets(time_ms));
    (g, out)
}

/// The group a static read names a point type by.
fn static_type(g: u8) -> Option<PointType> {
    PointType::ALL
        .iter()
        .copied()
        .find(|t| t.static_group() == g)
}

impl Server {
    pub fn note(&self) -> Option<String> {
        self.note.clone()
    }

    /// The SAv5 counters' increases since the last call, as diagnostics.
    pub fn take_outcomes(&self) -> Outcomes {
        let mut out = Outcomes::default();
        for (name, n) in self.sav5_stats.take() {
            if n > 0 {
                let n = u32::try_from(n).unwrap_or(u32::MAX);
                out.push(Outcome::count_n(name, n));
            }
        }
        out
    }

    /// The sessions: peer and the addresses each has state of.
    pub fn sessions(&self) -> Vec<(u64, SocketAddr)> {
        self.clients.iter().map(|(id, c)| (*id, c.peer)).collect()
    }

    /// The changes since the last call, each point once with its last
    /// value.
    pub fn take_changed(&mut self) -> Vec<Changed> {
        let mut seen = HashSet::new();
        let mut last: Vec<Changed> = std::mem::take(&mut self.changed)
            .into_iter()
            .rev()
            .filter(|(dev, id, _)| seen.insert((dev.clone(), id.clone())))
            .collect();
        last.reverse();
        last
    }

    /// The devices and points to serve. A point that stays as it was (same
    /// device, id and params) keeps what it serves; any other has no value
    /// until the tree sets one.
    pub fn serve(&mut self, devs: &[Served<'_, Dnp3Driver>]) -> Vec<(String, String)> {
        let mut before = std::mem::take(&mut self.stations);
        let mut refused = Vec::new();
        for d in devs {
            let addr = d.dev.p.outstation_address;
            if let Some(s) = self.stations.get(&addr) {
                refused.push((
                    d.name.to_owned(),
                    format!("outstation address {addr} is served by {}", s.dev),
                ));
                continue;
            }
            let old = before.remove(&addr).filter(|s| s.dev == d.name);
            let mut st = Station {
                dev: d.name.to_owned(),
                objs: BTreeMap::new(),
            };
            for (id, p) in d.points {
                let key = (p.ty.static_group(), p.index);
                if let Some(o) = st.objs.get(&key) {
                    debug!(
                        "{}/{id}: {} {} is served by {}",
                        d.name,
                        p.ty.display(),
                        p.index,
                        o.id
                    );
                    continue;
                }
                let kept = old
                    .as_ref()
                    .and_then(|s| s.objs.get(&key))
                    .filter(|o| o.id == *id && o.p == *p)
                    .and_then(|o| o.raw);
                if let Some(raw) = kept {
                    self.changed
                        .push((d.name.to_owned(), id.clone(), crate::scaled(p, raw)));
                }
                st.objs.insert(
                    key,
                    Obj {
                        id: id.clone(),
                        p: p.clone(),
                        raw: kept,
                    },
                );
            }
            self.stations.insert(addr, st);
        }
        match self.served.write() {
            Ok(mut s) => s.addresses = self.stations.keys().copied().collect(),
            Err(p) => p.into_inner().addresses = self.stations.keys().copied().collect(),
        }
        refused
    }

    /// A value set in the tree on the point `id` of outstation `addr`.
    pub fn set(&mut self, addr: u16, id: &str, p: &Point, v: &Value) -> Result<(), DriverError> {
        let raw = raw_of(p, v)?;
        let key = (p.ty.static_group(), p.index);
        let st = self
            .stations
            .get(&addr)
            .ok_or_else(|| point_err(format!("outstation address {addr} is not served")))?;
        match st.objs.get(&key) {
            Some(o) if o.id == id && o.p == *p => {}
            Some(o) => {
                return Err(point_err(format!(
                    "{} {} is served by {}",
                    p.ty.display(),
                    p.index,
                    o.id
                )))
            }
            None => return Err(point_err("not served yet")),
        }
        self.put(addr, key, raw);
        self.pump();
        self.flush();
        Ok(())
    }

    /// Serve `raw` on an object: the change is published, and is an event
    /// of its class for every session.
    fn put(&mut self, addr: u16, key: (u8, u16), raw: Raw) {
        let Some(st) = self.stations.get_mut(&addr) else {
            return;
        };
        let Some(o) = st.objs.get_mut(&key) else {
            return;
        };
        self.changed
            .push((st.dev.clone(), o.id.clone(), crate::scaled(&o.p, raw)));
        if o.raw == Some(raw) {
            return;
        }
        o.raw = Some(raw);
        let class = o.p.event_class;
        if class == 0 {
            return;
        }
        let (group, bytes) = event_bytes(&o.p, raw, wyrm_core::clock::now_ms());
        let max = self.cfg.max_events;
        for c in self.clients.values_mut() {
            let ps = c.at.entry(addr).or_insert_with(PerStation::new);
            if ps.events.len() >= max {
                ps.events.pop_front();
                ps.overflow = true;
            }
            ps.events.push_back(Event {
                id: self.next_event,
                class,
                group,
                bytes: bytes.clone(),
            });
            self.next_event += 1;
        }
    }

    /// Send what is due unsolicited: the events of enabled classes to each
    /// session that has no unsolicited response in flight.
    fn pump(&mut self) {
        if !self.cfg.unsolicited {
            return;
        }
        for c in self.clients.values_mut() {
            for (addr, ps) in &mut c.at {
                if ps.in_flight {
                    continue;
                }
                let blocks: Vec<Block> = ps
                    .events
                    .iter()
                    .filter(|e| {
                        ps.enabled
                            .get(usize::from(e.class) - 1)
                            .copied()
                            .unwrap_or(false)
                    })
                    .map(|e| Block {
                        bytes: e.bytes.clone(),
                        event: Some(e.id),
                    })
                    .collect();
                if blocks.is_empty() {
                    continue;
                }
                let mut frags = fragments(blocks, ps.useq, true, Iin::NONE);
                frags.truncate(1);
                let sent: HashSet<u64> = frags
                    .iter()
                    .flat_map(|f| f.events.iter().copied())
                    .collect();
                let iin = ps.iin(&sent);
                for f in &mut frags {
                    set_iin(&mut f.apdu, iin);
                }
                ps.useq = (ps.useq + 1) & 0x0F;
                ps.in_flight = true;
                self.outbox
                    .push((c.tx.clone(), Down::Send { addr: *addr, frags }));
            }
        }
    }

    fn flush(&mut self) {
        for (tx, d) in self.outbox.drain(..) {
            if tx.try_send(d).is_err() {
                debug!("a session's queue is full or gone");
            }
        }
    }

    fn joined(&mut self, client: u64, peer: SocketAddr, tx: mpsc::Sender<Down>) {
        info!(%peer, "master connected");
        let mut c = Client {
            peer,
            tx,
            at: BTreeMap::new(),
        };
        for addr in self.stations.keys() {
            let mut ps = PerStation::new();
            if self.cfg.unsolicited {
                // the null unsolicited response of a start
                let mut frags = fragments(Vec::new(), ps.useq, true, ps.iin(&HashSet::new()));
                frags.truncate(1);
                ps.useq = (ps.useq + 1) & 0x0F;
                ps.in_flight = true;
                self.outbox
                    .push((c.tx.clone(), Down::Send { addr: *addr, frags }));
            }
            c.at.insert(*addr, ps);
        }
        self.clients.insert(client, c);
        self.flush();
    }

    fn confirmed(&mut self, client: u64, addr: u16, events: &[u64], uns: bool) {
        let Some(ps) = self
            .clients
            .get_mut(&client)
            .and_then(|c| c.at.get_mut(&addr))
        else {
            return;
        };
        if !events.is_empty() {
            let gone: HashSet<u64> = events.iter().copied().collect();
            ps.events.retain(|e| !gone.contains(&e.id));
            ps.overflow = false;
        }
        if uns {
            ps.in_flight = false;
        }
        self.pump();
        self.flush();
    }

    /// Wait for the next request of a master; sessions joining, leaving
    /// and confirming are handled here.
    pub async fn remote(&mut self) -> Result<(), DriverError> {
        loop {
            if self.pending.is_some() {
                return Ok(());
            }
            let Some(up) = self.rx.recv().await else {
                return Err(DriverError::Transport("the listener stopped".into()));
            };
            match up {
                Up::Request {
                    client,
                    addr,
                    at,
                    apdu,
                } => self.pending = Some((client, addr, at, apdu)),
                Up::Joined { client, peer, tx } => self.joined(client, peer, tx),
                Up::Left { client } => {
                    if let Some(c) = self.clients.remove(&client) {
                        info!(peer = %c.peer, "master left");
                    }
                }
                Up::Confirmed {
                    client,
                    addr,
                    events,
                    uns,
                } => self.confirmed(client, addr, &events, uns),
                Up::Down(why) => return Err(DriverError::Transport(why)),
            }
        }
    }

    /// Answer the request [`Server::remote`] took.
    pub fn apply_remote(&mut self, since: Instant) -> Remote {
        let Some((client, addr, at, apdu)) = self.pending.take() else {
            return Remote {
                dev: None,
                done: None,
            };
        };
        let dev = self.stations.get(&addr).map(|s| s.dev.clone());
        let Some(tx) = self.clients.get(&client).map(|c| c.tx.clone()) else {
            return Remote { dev, done: None };
        };
        let Ok(req) = app::parse_request(&apdu) else {
            return Remote { dev, done: None };
        };
        let seq = req.control.seq;
        let answer = if at < since {
            // asked of an older plan: busy, nothing applied (ADR 0024)
            Answer::error(IinBit::AlreadyExecuting)
        } else {
            match req.function {
                Ok(f) => self.answer(client, addr, seq, f, req.objects),
                Err(_) => Answer::error(IinBit::NoFuncCodeSupport),
            }
        };
        if !answer.quiet {
            let errors = answer.errors;
            let mut frags = fragments(answer.blocks, seq, false, Iin::NONE);
            let sent: HashSet<u64> = frags
                .iter()
                .flat_map(|f| f.events.iter().copied())
                .collect();
            let iin = self
                .clients
                .get(&client)
                .and_then(|c| c.at.get(&addr))
                .map_or(Iin::NONE, |ps| ps.iin(&sent))
                | errors;
            for f in &mut frags {
                set_iin(&mut f.apdu, iin);
            }
            self.outbox.push((tx, Down::Send { addr, frags }));
        }
        self.pump();
        let out = std::mem::take(&mut self.outbox);
        Remote {
            dev,
            done: Some(Box::new(move || {
                for (tx, d) in out {
                    if tx.try_send(d).is_err() {
                        debug!("a session's queue is full or gone");
                    }
                }
            })),
        }
    }

    fn per(&mut self, client: u64, addr: u16) -> Option<&mut PerStation> {
        self.clients
            .get_mut(&client)
            .map(|c| c.at.entry(addr).or_insert_with(PerStation::new))
    }

    fn answer(&mut self, client: u64, addr: u16, seq: u8, f: Function, objs: &[u8]) -> Answer {
        match f {
            Function::Read => self.read(client, addr, objs),
            Function::Write => self.write(client, addr, objs),
            Function::Select
            | Function::Operate
            | Function::DirectOperate
            | Function::DirectOperateNoAck => self.command(client, addr, seq, f, objs),
            Function::ImmedFreeze | Function::ImmedFreezeNoAck => {
                let mut a = self.freeze(addr, objs);
                a.quiet = f == Function::ImmedFreezeNoAck;
                a
            }
            Function::EnableUnsolicited | Function::DisableUnsolicited => {
                if !self.cfg.unsolicited {
                    return Answer::error(IinBit::NoFuncCodeSupport);
                }
                let on = f == Function::EnableUnsolicited;
                let Some(hs) = headers(objs) else {
                    return Answer::error(IinBit::ParameterError);
                };
                let mut a = Answer::empty();
                let Some(ps) = self.per(client, addr) else {
                    return a;
                };
                for (g, v, _) in hs {
                    match (g, v) {
                        (60, 2..=4) => {
                            if let Some(e) = ps.enabled.get_mut(usize::from(v) - 2) {
                                *e = on;
                            }
                        }
                        _ => a.errors.insert(IinBit::ObjectUnknown),
                    }
                }
                a
            }
            Function::DelayMeasure => Answer {
                blocks: vec![Block {
                    bytes: vec![52, 2, Qualifier::Count8.code(), 1, 0, 0],
                    event: None,
                }],
                errors: Iin::NONE,
                quiet: false,
            },
            Function::RecordCurrentTime => Answer::empty(),
            Function::Confirm => Answer {
                quiet: true,
                ..Answer::empty()
            },
            _ => Answer::error(IinBit::NoFuncCodeSupport),
        }
    }

    fn read(&mut self, client: u64, addr: u16, objs: &[u8]) -> Answer {
        let Some(hs) = headers(objs) else {
            return Answer::error(IinBit::ParameterError);
        };
        let mut a = Answer::empty();
        let st = self.stations.get(&addr).cloned();
        let events: Vec<Event> = self
            .per(client, addr)
            .map(|ps| ps.events.iter().cloned().collect())
            .unwrap_or_default();
        let mut taken: HashSet<u64> = HashSet::new();
        let mut push_events = |a: &mut Answer, f: &dyn Fn(&Event) -> bool, limit: Option<u16>| {
            let mut n = 0u16;
            for e in &events {
                if limit.is_some_and(|l| n >= l) {
                    break;
                }
                if taken.contains(&e.id) || !f(e) {
                    continue;
                }
                taken.insert(e.id);
                n += 1;
                a.blocks.push(Block {
                    bytes: e.bytes.clone(),
                    event: Some(e.id),
                });
            }
        };
        for (g, v, sel) in hs {
            let limit = match sel {
                Sel::Count(n) => Some(n),
                _ => None,
            };
            match (g, v) {
                (60, 1) => {
                    if let Some(st) = &st {
                        static_blocks(st.objs.values(), &mut a.blocks);
                    }
                }
                (60, 2..=4) => {
                    let class = v - 1;
                    push_events(&mut a, &|e: &Event| e.class == class, limit);
                }
                (g, _) if objects::is_event(g) => {
                    push_events(&mut a, &|e: &Event| e.group == g, limit);
                }
                (g, _) if static_type(g).is_some() => {
                    let Some(st) = &st else { continue };
                    let in_sel = |i: u16| match sel {
                        Sel::Range(start, stop) => (start..=stop).contains(&i),
                        Sel::All | Sel::Count(_) => true,
                    };
                    static_blocks(
                        st.objs
                            .values()
                            .filter(|o| o.p.ty.static_group() == g && in_sel(o.p.index)),
                        &mut a.blocks,
                    );
                }
                _ => a.errors.insert(IinBit::ObjectUnknown),
            }
        }
        a
    }

    /// WRITE of IIN1.7 (g80 v1, index 7, 0) or of the time (g50 v1, v3).
    fn write(&mut self, client: u64, addr: u16, objs: &[u8]) -> Answer {
        let p = objects::parse(objs);
        let mut a = Answer::empty();
        if p.error.is_some() {
            a.errors.insert(IinBit::ParameterError);
        }
        for i in p.items {
            match (i.group, i.data) {
                (80, Data::Bit(false)) if i.index == 7 => {
                    if let Some(ps) = self.per(client, addr) {
                        ps.restart = false;
                    }
                }
                (50, Data::Time(_)) => {
                    debug!(outstation = addr, "a master wrote the time: not applied");
                }
                _ => a.errors.insert(IinBit::ObjectUnknown),
            }
        }
        a
    }

    /// IMMED_FREEZE of counters (g20 v0, every one or a range): the frozen
    /// counter of each index takes its counter's value.
    fn freeze(&mut self, addr: u16, objs: &[u8]) -> Answer {
        let Some(hs) = headers(objs) else {
            return Answer::error(IinBit::ParameterError);
        };
        let mut a = Answer::empty();
        let counter = PointType::Counter.static_group();
        let frozen = PointType::FrozenCounter.static_group();
        for (g, _, sel) in hs {
            if g != counter {
                a.errors.insert(IinBit::ObjectUnknown);
                continue;
            }
            let Some(st) = self.stations.get(&addr) else {
                continue;
            };
            let copies: Vec<(u16, Raw)> = st
                .objs
                .iter()
                .filter(|((g, i), _)| {
                    *g == counter
                        && match sel {
                            Sel::Range(start, stop) => (start..=stop).contains(i),
                            Sel::All | Sel::Count(_) => true,
                        }
                })
                .filter_map(|((_, i), o)| o.raw.map(|r| (*i, r)))
                .filter(|(i, _)| st.objs.contains_key(&(frozen, *i)))
                .collect();
            for (i, raw) in copies {
                self.put(addr, (frozen, i), raw);
            }
        }
        a
    }

    /// SELECT, OPERATE, DIRECT_OPERATE(_NR) of CROBs and analog output
    /// commands: the request echoed with each object's status.
    fn command(&mut self, client: u64, addr: u16, seq: u8, f: Function, objs: &[u8]) -> Answer {
        let parsed = objects::parse(objs);
        let slots = command_slots(objs);
        let (Some(slots), None) = (slots, parsed.error) else {
            return Answer::error(IinBit::ParameterError);
        };
        if slots.len() != parsed.items.len() {
            return Answer::error(IinBit::ParameterError);
        }
        let select = self.cfg.select;
        // an OPERATE needs the same objects SELECTed with the sequence before
        let operate_status = if f == Function::Operate {
            let sel = self.per(client, addr).and_then(|ps| ps.selected.take());
            match sel {
                Some(s) if s.objects == objs && s.seq.wrapping_add(1) & 0x0F == seq => {
                    (s.at.elapsed() > select).then_some(CommandStatus::Timeout)
                }
                _ => Some(CommandStatus::NoSelect),
            }
        } else {
            None
        };
        let mut echo = objs.to_vec();
        let mut applied: Vec<((u8, u16), Raw)> = Vec::new();
        // each object's status octet and status
        let mut statuses = Vec::with_capacity(slots.len());
        for ((at, index), item) in slots.into_iter().zip(parsed.items) {
            let (ty, value) = match item.data {
                Data::Crob(c) => (PointType::BinaryOutput, Value::Bool(crate::crob_on(&c))),
                Data::Analog { command, .. } => {
                    (PointType::AnalogOutput, Value::Float(command.number()))
                }
                _ => (PointType::BinaryOutput, Value::Null),
            };
            let key = (ty.static_group(), index);
            let o = self
                .stations
                .get(&addr)
                .and_then(|s| s.objs.get(&key))
                .filter(|o| o.p.writable_by_master);
            let status = match (o, operate_status) {
                (None, _) => CommandStatus::NotSupported,
                (Some(_), Some(s)) => s,
                (Some(o), None) => {
                    // the command's value is the raw value: shown scaled
                    let shown = match value {
                        Value::Float(x) => Value::Float(x * o.p.scale + o.p.offset),
                        v => v,
                    };
                    match raw_of(&o.p, &shown) {
                        Ok(raw) => {
                            applied.push((key, raw));
                            CommandStatus::Success
                        }
                        Err(_) => CommandStatus::FormatError,
                    }
                }
            };
            statuses.push((at, status));
        }
        let all_ok = statuses.iter().all(|(_, s)| *s == CommandStatus::Success);
        for (at, status) in statuses {
            // one object refused: no other is selected or operated, and its
            // status says so
            let status = match status {
                CommandStatus::Success if !all_ok => CommandStatus::NonParticipating,
                s => s,
            };
            if let Some(b) = echo.get_mut(at) {
                *b = status.code();
            }
        }
        if f == Function::Select {
            if let Some(ps) = self.per(client, addr) {
                ps.selected = all_ok.then(|| Selected {
                    seq,
                    objects: objs.to_vec(),
                    at: Instant::now(),
                });
            }
        } else if all_ok {
            for (key, raw) in applied {
                info!(outstation = addr, "a master operated {:?} {}", key.0, key.1);
                self.put(addr, key, raw);
            }
        }
        Answer {
            blocks: vec![Block {
                bytes: echo,
                event: None,
            }],
            errors: Iin::NONE,
            quiet: f == Function::DirectOperateNoAck,
        }
    }
}

/// Put `iin` into a response APDU (octets 2 and 3).
fn set_iin(apdu: &mut [u8], iin: Iin) {
    let [a, b] = iin.octets();
    if let Some(x) = apdu.get_mut(2) {
        *x = a;
    }
    if let Some(x) = apdu.get_mut(3) {
        *x = b;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_slots_find_each_status() {
        // CROB, qualifier 0x28, index 3
        let mut req = vec![12, 1, 0x28, 1, 0, 3, 0];
        req.extend_from_slice(&[0x03, 1, 0xE8, 3, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(command_slots(&req), Some(vec![(req.len() - 1, 3)]));
        // g41 v3, qualifier 0x17, index 1
        let req = vec![41, 3, 0x17, 1, 1, 0, 0, 0x48, 0x41, 0];
        assert_eq!(command_slots(&req), Some(vec![(9, 1)]));
        assert_eq!(command_slots(&[41, 3, 0x17, 1, 1, 0]), None);
    }

    #[test]
    fn a_long_response_is_cut_into_confirmed_fragments() {
        let blocks = (0..10)
            .map(|_| Block {
                bytes: vec![0; 500],
                event: None,
            })
            .collect();
        let f = fragments(blocks, 15, false, Iin::NONE);
        assert_eq!(f.len(), 3);
        assert_eq!(f.iter().map(|f| f.seq).collect::<Vec<_>>(), [15, 0, 1]);
        assert_eq!(
            f.iter().map(|f| f.con).collect::<Vec<_>>(),
            [true, true, false]
        );
        assert!(f.iter().all(|f| f.apdu.len() <= MAX_FRAGMENT));
    }
}
