//! The controlled station (`tcp_server`, ADR 0064 part 2, ADR 0024): WYRM
//! serves its tree to IEC 104 clients (a dispatch SCADA, a gateway).
//!
//! * Devices are the common addresses served, points the information
//!   objects; two devices with the same common address share it, and an
//!   IOA is served once per common address (the first point by device and
//!   id; another point there gets an error when the tree sets it).
//! * **Monitor points serve the tree's values.** A value the tree sets is
//!   sent spontaneously (COT 3) to every client in data transfer, with a
//!   CP56 time tag when the device has `time_tags`. A station
//!   interrogation answers every monitor value but the integrated totals
//!   (COT 20), a counter interrogation the totals (COT 37), a read one
//!   object (COT 5). A point the tree never set has no value: it is left
//!   out, and a read of it is answered with COT 47 (ADR 0024 P24).
//! * **Command points take the clients' commands** when they have
//!   `writable_by_master`: a select is confirmed, an execute is published
//!   to the tree and then confirmed (ACTCON, ACTTERM). Refused with a
//!   negative confirmation: a point without `writable_by_master` or a
//!   value it cannot show (COT 7), an unknown IOA (47), a type other than
//!   the point's (44), an unknown common address (46), a cause other than
//!   activation or deactivation (45).
//! * Only a client in data transfer (STARTDT) is served: what another one
//!   sends is dropped. A command with the test bit (T) set is checked and
//!   confirmed like any other, and sets nothing.
//! * A clock sync is confirmed and not applied to the host clock; a reset
//!   process is refused; a test command is confirmed. Group
//!   interrogations (21–36) and counter groups (1–4) are confirmed and
//!   answer nothing (points have no groups); a counter freeze is refused.
//! * With `tls` (IEC 62351-3) each client's TLS handshake runs in its own
//!   session task under `timeout_ms`; a client refused there never joins.
//! * **Redundancy groups** (IEC 104 edition 2 §10.3; ADR 0064 amendment
//!   2026-12-16): with `redundancy_groups`, each client belongs to the
//!   group its address falls in (a client in none is closed). One
//!   connection of a group is in data transfer: a STARTDT on another one
//!   stops it (no frame is sent to it; it stays open, alive by TESTFR) and
//!   counts a switchover. Spontaneous data goes to the group's started
//!   connection only; while it has none (or a switchover waits for the
//!   stopped connection to give back what it did not deliver) the data
//!   waits in the group's buffer of `group_buffer` ASDUs, the oldest
//!   dropped and counted (`overflow`) when it is full, and goes to the
//!   next connection started, oldest first. Without groups every client
//!   is independent and gets spontaneous data only while started.

use crate::asdu::{Asdu, Cause, Cot, Double, Element, Object, Quality, TypeId};
use crate::decode::{self, number, state};
use crate::net::{GroupDef, Net};
use crate::points::{PointType, Raw, Sample};
use crate::session::{self, Client, Up};
use crate::time::Cp56;
use crate::{scaled, PointParams};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::{mpsc, Notify, Semaphore};
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::Instant;
use tracing::{debug, info};
use wyrm_core::Value;
use wyrm_link_sdk::driver::{Changed, DriverError, Outcome, PointId, Remote, Served};

/// Requests waiting for the owner task.
const QUEUE: usize = 64;
/// ASDUs waiting to be sent to one client at most; a client that leaves
/// its queue full is closed.
pub const CLIENT_QUEUE: usize = 10_000;
/// Objects of one interrogation ASDU at most.
const PER_ASDU: usize = 20;
/// How long a listener waits for its port (one closed just before).
const BIND_WAIT: Duration = Duration::from_millis(1500);
/// The broadcast common address.
const BROADCAST: u16 = 0xFFFF;

/// Diagnostic counter: spontaneous data a redundancy group's full buffer
/// dropped.
pub const OVERFLOW: &str = "overflow";

/// Session ids, unique in the process.
static NEXT_CLIENT: AtomicU64 = AtomicU64::new(1);

/// What opening a server needs.
#[derive(Debug, Clone)]
pub struct Cfg {
    pub listen_host: String,
    pub listen_port: u16,
    pub allowed: Vec<Net>,
    pub max_clients: usize,
    pub session: session::Cfg,
    /// IEC 62351-3: clients connect over TLS.
    pub tls: Option<Arc<rustls::ServerConfig>>,
    /// The TLS takes only clients with a certificate of `client_ca_pem`.
    pub client_auth: bool,
    /// Redundancy groups; empty: every client is independent.
    pub groups: Vec<GroupDef>,
    /// Spontaneous data a group keeps while no connection of it is
    /// started, at most.
    pub group_buffer: usize,
}

/// What the station keeps of one redundancy group.
#[derive(Debug, Default)]
struct Group {
    /// The connection in data transfer.
    active: Option<u64>,
    /// Stopped connections whose undelivered data has not come back yet:
    /// the started one waits for it.
    handover: Vec<u64>,
    /// Spontaneous data for the next started connection, oldest first.
    buffer: VecDeque<Asdu>,
}

/// One information object served.
#[derive(Debug, Clone)]
struct Object104 {
    dev: String,
    id: PointId,
    p: PointParams,
    time_tags: bool,
    /// A monitor point's served element (quality good); `None`: never set.
    value: Option<Element>,
    /// A command point's last value (from the tree or a client).
    last: Option<Value>,
}

/// A running controlled station.
pub struct Server {
    rx: mpsc::Receiver<Up>,
    task: JoinHandle<()>,
    note: Option<String>,
    clients: BTreeMap<u64, Client>,
    groups: Vec<Group>,
    group_buffer: usize,
    pending: Option<(u64, Asdu, Instant)>,
    objects: BTreeMap<(u16, u32), Object104>,
    /// The device of each common address served (the first by name).
    cas: BTreeMap<u16, String>,
    changed: Vec<Changed>,
    outcomes: Vec<Outcome>,
}

impl Drop for Server {
    /// Closes the listener and, with it, every client's session.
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

/// Open the listener of a controlled station.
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
            Err(e) if e.kind() == std::io::ErrorKind::AddrNotAvailable => {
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
        let what = if cfg.tls.is_some() {
            "TLS without client_ca_pem takes any client"
        } else {
            "IEC 104 without IEC 62351 has no authentication"
        };
        format!(
            "listening on {}, not loopback: {what}, any host that reaches this port reads the \
             served values and sends the commands a client may send{}",
            wide.join(", "),
            if cfg.allowed.is_empty() {
                " (allowed_peers is empty)"
            } else {
                ""
            }
        )
    });
    let (tx, rx) = mpsc::channel(QUEUE);
    let groups = cfg.groups.iter().map(|_| Group::default()).collect();
    let group_buffer = cfg.group_buffer.max(1);
    let places = Arc::new(Semaphore::new(cfg.max_clients));
    let task = tokio::spawn(async move {
        let mut set = JoinSet::new();
        for l in listeners {
            set.spawn(accept(l, cfg.clone(), places.clone(), tx.clone()));
        }
        while set.join_next().await.is_some() {}
    });
    Ok(Server {
        rx,
        task,
        note,
        clients: BTreeMap::new(),
        groups,
        group_buffer,
        pending: None,
        objects: BTreeMap::new(),
        cas: BTreeMap::new(),
        changed: Vec::new(),
        outcomes: Vec::new(),
    })
}

/// Accept the clients of one listener until it fails (or the task is
/// aborted: the sessions end with it).
async fn accept(listener: TcpListener, cfg: Cfg, places: Arc<Semaphore>, up: mpsc::Sender<Up>) {
    let mut sessions = JoinSet::new();
    let why = loop {
        tokio::select! {
            r = listener.accept() => match r {
                Ok((stream, peer)) => {
                    if !cfg.allowed.is_empty() && !cfg.allowed.iter().any(|n| n.contains(peer.ip())) {
                        debug!(%peer, "client refused: not in allowed_peers");
                        continue;
                    }
                    let group = crate::net::group_of(&cfg.groups, peer.ip());
                    if !cfg.groups.is_empty() && group.is_none() {
                        debug!(%peer, "client refused: in no redundancy group");
                        continue;
                    }
                    let Ok(place) = places.clone().try_acquire_owned() else {
                        debug!(%peer, "client refused: {} clients connected", cfg.max_clients);
                        continue;
                    };
                    if let Err(e) = stream.set_nodelay(true) {
                        debug!("nodelay: {e}");
                    }
                    let (tx, rx) = mpsc::channel(CLIENT_QUEUE);
                    let client = Client {
                        id: NEXT_CLIENT.fetch_add(1, Ordering::Relaxed),
                        peer,
                        group,
                        tx,
                        started: Arc::new(AtomicBool::new(false)),
                        kill: Arc::new(Notify::new()),
                        stop: Arc::new(Notify::new()),
                    };
                    info!(%peer, "client connected");
                    let up = up.clone();
                    let scfg = cfg.session;
                    let tls = cfg.tls.clone();
                    sessions.spawn(async move {
                        match tls {
                            None => session::run(stream, scfg, client, rx, up).await,
                            Some(tls) => {
                                let accept = tokio_rustls::TlsAcceptor::from(tls).accept(stream);
                                match tokio::time::timeout(scfg.timeout, accept).await {
                                    Ok(Ok(stream)) => {
                                        session::run(stream, scfg, client, rx, up).await;
                                    }
                                    Ok(Err(e)) => info!(%peer, "client refused: TLS: {e}"),
                                    Err(_elapsed) => {
                                        info!(%peer, "client refused: TLS handshake timed out");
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

/// The monitor type of a point: plain for interrogations and reads, with
/// a CP56 time tag for spontaneous data with `time_tags`.
fn monitor_type(ty: PointType, timed: bool) -> Option<TypeId> {
    Some(match (ty, timed) {
        (PointType::Single, false) => TypeId::MSpNa1,
        (PointType::Single, true) => TypeId::MSpTb1,
        (PointType::Double, false) => TypeId::MDpNa1,
        (PointType::Double, true) => TypeId::MDpTb1,
        (PointType::Step, false) => TypeId::MStNa1,
        (PointType::Step, true) => TypeId::MStTb1,
        (PointType::Bitstring, false) => TypeId::MBoNa1,
        (PointType::Bitstring, true) => TypeId::MBoTb1,
        (PointType::Normalized, false) => TypeId::MMeNa1,
        (PointType::Normalized, true) => TypeId::MMeTd1,
        (PointType::Scaled, false) => TypeId::MMeNb1,
        (PointType::Scaled, true) => TypeId::MMeTe1,
        (PointType::Float, false) => TypeId::MMeNc1,
        (PointType::Float, true) => TypeId::MMeTf1,
        (PointType::IntegratedTotal, false) => TypeId::MItNa1,
        (PointType::IntegratedTotal, true) => TypeId::MItTb1,
        _ => return None,
    })
}

/// The raw number of a value set on a point: `(v − offset) / scale`.
fn raw_of(p: &PointParams, v: &Value) -> Result<f64, DriverError> {
    let x = number(v).ok_or_else(|| DriverError::Point("expected a number".into()))?;
    if p.scale == 0.0 {
        return Err(DriverError::Point(
            "scale 0: no raw value gives this".into(),
        ));
    }
    Ok((x - p.offset) / p.scale)
}

fn whole<T: TryFrom<i64>>(raw: f64) -> Result<T, DriverError> {
    let w = wyrm_core::value::whole(raw.round())
        .map_err(|e| DriverError::Point(format!("{raw}: {e}")))?;
    T::try_from(w).map_err(|_e| DriverError::Point(format!("{raw} is out of the type's range")))
}

/// The element a value set in the tree makes on a monitor point.
fn monitor_element(p: &PointParams, v: &Value) -> Result<Element, DriverError> {
    let q = Quality::GOOD;
    let bool_of = || state(v).ok_or_else(|| DriverError::Point("expected true or false".into()));
    Ok(match p.ty {
        PointType::Single => Element::Single { on: bool_of()?, q },
        PointType::Double => {
            // the enum index is the DPI (indeterminate_0, off, on, indeterminate_3)
            let n = number(v).ok_or_else(|| DriverError::Point("expected a state 0-3".into()))?;
            let bits = whole::<u8>(n)
                .ok()
                .filter(|b| *b <= 3)
                .ok_or_else(|| DriverError::Point(format!("{n} is no double state (0-3)")))?;
            Element::Double {
                state: Double::from_bits(bits),
                q,
            }
        }
        PointType::Step => {
            let value: i8 = whole(raw_of(p, v)?)?;
            if !(-64..=63).contains(&value) {
                return Err(DriverError::Point(format!("{value} is out of -64..63")));
            }
            Element::Step {
                value,
                transient: false,
                q,
            }
        }
        PointType::Bitstring => Element::Bits {
            bits: whole(raw_of(p, v)?)?,
            q,
        },
        PointType::Normalized => {
            let r = raw_of(p, v)?;
            if !(-1.0..1.0).contains(&r) {
                return Err(DriverError::Point(format!("{r} is out of -1..1")));
            }
            Element::Normalized {
                raw: whole(r * 32768.0)?,
                q,
            }
        }
        PointType::Scaled => Element::Scaled {
            raw: whole(raw_of(p, v)?)?,
            q,
        },
        PointType::Float => {
            let r = raw_of(p, v)?;
            Element::Float {
                value: decode::single(r)
                    .ok_or_else(|| DriverError::Point(format!("{r} is out of the type's range")))?,
                q,
            }
        }
        PointType::IntegratedTotal => Element::Total {
            count: whole(raw_of(p, v)?)?,
            seq: 0,
            q,
        },
        _ => return Err(DriverError::Point("not a monitor point".into())),
    })
}

/// The value a served element shows in the tree.
fn shown(p: &PointParams, ty: TypeId, e: &Element) -> Option<Value> {
    Sample::of(ty, e).map(|s| scaled(p, s.raw))
}

/// The value a client's command sets on a command point.
fn command_value(p: &PointParams, e: &Element) -> Result<Value, String> {
    let on_off = |d: Double, what: &str| match d {
        Double::On => Ok(Value::Bool(true)),
        Double::Off => Ok(Value::Bool(false)),
        other => Err(format!("{what} {} is not a command", other.name())),
    };
    match (p.ty, e) {
        (PointType::SingleCommand, Element::SingleCmd { on, .. }) => Ok(Value::Bool(*on)),
        (PointType::DoubleCommand, Element::DoubleCmd { state, .. }) => on_off(*state, "state"),
        (PointType::RegulatingStep, Element::StepCmd { state, .. }) => on_off(*state, "step"),
        (PointType::SetpointNormalized, Element::SetNormalized { raw, .. }) => {
            Ok(scaled(p, Raw::Normalized(f64::from(*raw) / 32768.0)))
        }
        (PointType::SetpointScaled, Element::SetScaled { raw, .. }) => {
            Ok(scaled(p, Raw::Int(i64::from(*raw))))
        }
        (PointType::SetpointFloat, Element::SetFloat { value, .. }) => {
            Ok(scaled(p, Raw::Float(f64::from(*value))))
        }
        (PointType::BitstringCommand, Element::BitsCmd { bits }) => Ok(scaled(p, Raw::Bits(*bits))),
        _ => Err("the element does not fit the point".into()),
    }
}

/// A command type (45–51, or 58–64 with its time tag).
fn is_command(ty: TypeId) -> bool {
    (45..=51).contains(&ty.without_time().code())
}

fn selects(e: &Element) -> bool {
    match e {
        Element::SingleCmd { select, .. }
        | Element::DoubleCmd { select, .. }
        | Element::StepCmd { select, .. }
        | Element::SetNormalized { select, .. }
        | Element::SetScaled { select, .. }
        | Element::SetFloat { select, .. } => *select,
        _ => false,
    }
}

fn now_cp56() -> Option<Cp56> {
    Cp56::from_unix_ms(wyrm_core::clock::now_ms()).ok()
}

/// What answering one request did.
struct Answered {
    asdus: Vec<Asdu>,
    refused: bool,
}

impl Answered {
    fn refuse(a: &Asdu, cause: Cause) -> Answered {
        Answered {
            asdus: vec![echo(a, cause, true)],
            refused: true,
        }
    }
}

fn echo(a: &Asdu, cause: Cause, negative: bool) -> Asdu {
    let mut e = a.clone();
    e.cot.cause = cause;
    e.cot.negative = negative;
    e
}

impl Server {
    pub fn note(&self) -> Option<String> {
        self.note.clone()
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

    pub fn take_outcomes(&mut self) -> Vec<Outcome> {
        std::mem::take(&mut self.outcomes)
    }

    /// The devices and points to serve. A point that stays as it was (same
    /// device, id, params and common address) keeps what it serves; any
    /// other has no value until the tree sets one.
    pub fn serve(&mut self, devs: &[Served<'_, crate::Iec104Driver>]) -> Vec<(String, String)> {
        let mut before = std::mem::take(&mut self.objects);
        self.cas.clear();
        for d in devs {
            let ca = d.dev.p.common_address;
            self.cas.entry(ca).or_insert_with(|| d.name.to_owned());
            for (id, p) in d.points {
                let key = (ca, p.p.ioa);
                if let Some(o) = self.objects.get(&key) {
                    debug!(
                        "{}/{id}: IOA {} of common address {ca} is served by {}/{}",
                        d.name, p.p.ioa, o.dev, o.id
                    );
                    continue;
                }
                let kept = before
                    .remove(&key)
                    .filter(|o| o.dev == d.name && o.id == *id && o.p == p.p);
                let mut o = Object104 {
                    dev: d.name.to_owned(),
                    id: id.clone(),
                    p: p.p.clone(),
                    time_tags: d.dev.p.time_tags,
                    value: None,
                    last: None,
                };
                if let Some(k) = kept {
                    o.value = k.value;
                    o.last = k.last;
                    if let Some(v) = self.shown_of(&o) {
                        self.changed.push((o.dev.clone(), o.id.clone(), v));
                    }
                }
                self.objects.insert(key, o);
            }
        }
        Vec::new()
    }

    fn shown_of(&self, o: &Object104) -> Option<Value> {
        match (&o.value, monitor_type(o.p.ty, false)) {
            (Some(e), Some(ty)) => shown(&o.p, ty, e),
            _ => o.last.clone(),
        }
    }

    /// A value set in the tree. A monitor value goes out spontaneously to
    /// every client in data transfer.
    pub fn set(
        &mut self,
        ca: u16,
        id: &str,
        p: &PointParams,
        v: &Value,
    ) -> Result<(), DriverError> {
        let key = (ca, p.ioa);
        let o = match self.objects.get_mut(&key) {
            Some(o) if o.id == id && o.p == *p => o,
            Some(o) => {
                return Err(DriverError::Point(format!(
                    "IOA {} of common address {ca} is served by {}/{}",
                    p.ioa, o.dev, o.id
                )))
            }
            None => return Err(DriverError::Point("not served".into())),
        };
        let Some(ty) = monitor_type(p.ty, false) else {
            o.last = Some(v.clone());
            let change = (o.dev.clone(), o.id.clone(), v.clone());
            self.changed.push(change);
            return Ok(());
        };
        let element = monitor_element(p, v)?;
        o.value = Some(element.clone());
        if let Some(shown) = shown(p, ty, &element) {
            self.changed.push((o.dev.clone(), o.id.clone(), shown));
        }
        let timed = o.time_tags;
        let ty = monitor_type(p.ty, timed).unwrap_or(ty);
        let asdu = Asdu::single(
            ty,
            Cot::new(Cause::Spontaneous, 0),
            ca,
            Object {
                ioa: p.ioa,
                element,
                time: if timed { now_cp56() } else { None },
            },
        );
        if self.groups.is_empty() {
            let mut sent = 0usize;
            self.clients.retain(|_, c| {
                if !c.is_started() {
                    return true;
                }
                let ok = c.event(asdu.clone()).is_ok();
                sent += usize::from(ok);
                ok
            });
            self.count(crate::channel::SPONTANEOUS, sent);
        } else {
            for g in 0..self.groups.len() {
                self.deliver(g, asdu.clone());
            }
        }
        Ok(())
    }

    fn count(&mut self, what: &'static str, n: usize) {
        self.outcomes
            .extend(std::iter::repeat_n(Outcome::Count(what), n));
    }

    /// Spontaneous data for group `g`: to its started connection, else
    /// into its buffer.
    fn deliver(&mut self, g: usize, asdu: Asdu) {
        let Some(group) = self.groups.get(g) else {
            return;
        };
        let to = group
            .active
            .filter(|_| group.handover.is_empty())
            .and_then(|id| self.clients.get(&id));
        let back = match to {
            Some(c) => match c.event(asdu) {
                Ok(()) => {
                    self.count(crate::channel::SPONTANEOUS, 1);
                    return;
                }
                Err(a) => a,
            },
            None => asdu,
        };
        self.buffer(g, vec![back], false);
    }

    /// Put `asdus` into group `g`'s buffer, at its end or (data given back,
    /// older than what waits) at its front; the oldest beyond the bound
    /// are dropped and counted.
    fn buffer(&mut self, g: usize, asdus: Vec<Asdu>, front: bool) {
        let cap = self.group_buffer;
        let Some(group) = self.groups.get_mut(g) else {
            return;
        };
        if front {
            for a in asdus.into_iter().rev() {
                group.buffer.push_front(a);
            }
        } else {
            group.buffer.extend(asdus);
        }
        let over = group.buffer.len().saturating_sub(cap);
        group.buffer.drain(..over);
        if over > 0 {
            debug!(group = g, "redundancy group's buffer full: {over} dropped");
        }
        self.count(OVERFLOW, over);
    }

    /// Send group `g`'s buffer to its started connection, unless a
    /// switchover still waits for data to come back.
    fn flush(&mut self, g: usize) {
        let Some(group) = self.groups.get_mut(g) else {
            return;
        };
        let Some(c) = group
            .active
            .filter(|_| group.handover.is_empty())
            .and_then(|id| self.clients.get(&id))
        else {
            return;
        };
        let mut sent = 0usize;
        while let Some(a) = group.buffer.pop_front() {
            if let Err(a) = c.event(a) {
                group.buffer.push_front(a);
                break;
            }
            sent += 1;
        }
        self.count(crate::channel::SPONTANEOUS, sent);
    }

    /// A client started data transfer: in a group, it becomes the one
    /// started and the group's other connection is stopped.
    fn started(&mut self, id: u64) {
        let Some(g) = self.clients.get(&id).and_then(|c| c.group) else {
            return;
        };
        let Some(group) = self.groups.get_mut(g) else {
            return;
        };
        if let Some(prev) = group.active.filter(|prev| *prev != id) {
            if let Some(c) = self.clients.get(&prev) {
                info!(from = %c.peer, "redundancy group {}: switchover", g + 1);
                c.stop();
                group.handover.push(prev);
            }
            self.outcomes
                .push(Outcome::Count(crate::group::SWITCHOVERS));
        }
        group.active = Some(id);
        self.flush(g);
    }

    /// A client's data transfer stopped (or its session ended) with the
    /// data it did not deliver.
    fn stopped(&mut self, id: u64, group: Option<usize>, back: Vec<Asdu>) {
        let Some(g) = group else {
            return;
        };
        let Some(group) = self.groups.get_mut(g) else {
            return;
        };
        group.handover.retain(|h| *h != id);
        if group.active == Some(id) {
            group.active = None;
        }
        self.buffer(g, back, true);
        self.flush(g);
    }

    /// The clients, for the `clients` action.
    pub fn clients_view(&self) -> Value {
        let rows = self
            .clients
            .values()
            .map(|c| {
                let role = match c.group.and_then(|g| self.groups.get(g)) {
                    Some(g) if g.active == Some(c.id) => "active",
                    Some(_) => "standby",
                    None if c.is_started() => "started",
                    None => "stopped",
                };
                let group = c.group.map_or(0, |g| g + 1);
                Value::Map(BTreeMap::from([
                    ("peer".to_owned(), Value::Str(c.peer.to_string())),
                    (
                        "group".to_owned(),
                        Value::UInt(u64::try_from(group).unwrap_or(0)),
                    ),
                    ("role".to_owned(), Value::from(role)),
                ]))
            })
            .collect();
        let buffered = self
            .groups
            .iter()
            .map(|g| Value::UInt(u64::try_from(g.buffer.len()).unwrap_or(u64::MAX)))
            .collect();
        Value::Map(BTreeMap::from([
            ("clients".to_owned(), Value::Array(rows)),
            ("buffered".to_owned(), Value::Array(buffered)),
        ]))
    }

    /// Wait for the next request of a client (cancel-safe: only receipts
    /// are awaited; clients that join or leave are taken on the way).
    pub async fn remote(&mut self) -> Result<(), DriverError> {
        if self.pending.is_some() {
            return Ok(());
        }
        loop {
            match self.rx.recv().await {
                Some(Up::Ask { client, asdu, at }) => {
                    // a connection stopped while its request waited here
                    // (its group started another) is not served any more
                    if self.clients.get(&client).is_some_and(Client::is_started) {
                        self.pending = Some((client, asdu, at));
                        return Ok(());
                    }
                }
                Some(Up::Join(c)) => {
                    self.clients.insert(c.id, c);
                }
                Some(Up::Started(id)) => self.started(id),
                Some(Up::Stopped { client, back }) => {
                    let group = self.clients.get(&client).and_then(|c| c.group);
                    self.stopped(client, group, back);
                }
                Some(Up::Leave { client, back }) => {
                    let group = self.clients.remove(&client).and_then(|c| c.group);
                    self.stopped(client, group, back);
                }
                Some(Up::Down(why)) => return Err(DriverError::Transport(why)),
                None => return Err(DriverError::Transport("server stopped".into())),
            }
        }
    }

    /// Answer the request [`Server::remote`] took. One received before
    /// `since` (the start of the plan in force) is refused with a negative
    /// confirmation, nothing applied. The answer goes out in
    /// [`Remote::done`].
    pub fn apply_remote(&mut self, since: Instant) -> Remote {
        let idle = Remote {
            dev: None,
            done: None,
        };
        let Some((id, a, at)) = self.pending.take() else {
            return idle;
        };
        let Some(client) = self.clients.get(&id).cloned() else {
            return idle;
        };
        let dev = self.cas.get(&a.ca).cloned();
        let answered = if at < since {
            debug!("request of an older plan: refused");
            Answered::refuse(&a, Cause::ActivationCon)
        } else {
            self.answer(&a)
        };
        self.outcomes.push(if answered.refused {
            Outcome::Exception(at.elapsed())
        } else {
            Outcome::Reply(at.elapsed())
        });
        Remote {
            dev,
            done: Some(Box::new(move || {
                for asdu in answered.asdus {
                    if !client.send(asdu) {
                        break;
                    }
                }
            })),
        }
    }

    /// The common addresses a request is for: the one served, or every
    /// one (broadcast, where `broadcast` allows it).
    fn targets(&self, ca: u16, broadcast: bool) -> Vec<u16> {
        if ca == BROADCAST && broadcast {
            self.cas.keys().copied().collect()
        } else if self.cas.contains_key(&ca) {
            vec![ca]
        } else {
            Vec::new()
        }
    }

    fn answer(&mut self, a: &Asdu) -> Answered {
        let broadcast = matches!(a.ty, TypeId::CIcNa1 | TypeId::CCiNa1 | TypeId::CCsNa1);
        let cas = self.targets(a.ca, broadcast);
        if cas.is_empty() {
            return Answered::refuse(a, Cause::UnknownCa);
        }
        let want = if a.ty == TypeId::CRdNa1 {
            Cause::Request
        } else {
            Cause::Activation
        };
        let deactivates = a.cot.cause == Cause::Deactivation && is_command(a.ty);
        if a.cot.cause != want && !deactivates {
            return Answered::refuse(a, Cause::UnknownCause);
        }
        let Some(first) = a.objects.first() else {
            return Answered::refuse(a, Cause::UnknownIoa);
        };
        let ok = |asdus| Answered {
            asdus,
            refused: false,
        };
        match (a.ty, &first.element) {
            (TypeId::CIcNa1, Element::Interrogation { qoi }) => {
                let qoi = *qoi;
                let Some(cause) = Cause::try_from(qoi)
                    .ok()
                    .filter(|_| (20..=36).contains(&qoi))
                else {
                    return Answered::refuse(a, Cause::ActivationCon);
                };
                let station = qoi == 20;
                ok(self.interrogation(a, &cas, cause, |ty| {
                    station && ty != PointType::IntegratedTotal
                }))
            }
            (TypeId::CCiNa1, Element::CounterInterrogation { qcc }) => {
                let (rqt, frz) = (qcc & 0x3F, qcc >> 6);
                let cause = match rqt {
                    1 => Cause::Counter1,
                    2 => Cause::Counter2,
                    3 => Cause::Counter3,
                    4 => Cause::Counter4,
                    5 => Cause::CounterGeneral,
                    _ => return Answered::refuse(a, Cause::ActivationCon),
                };
                if frz != 0 {
                    // the served totals are the tree's: nothing to freeze
                    return Answered::refuse(a, Cause::ActivationCon);
                }
                ok(self.interrogation(a, &cas, cause, |ty| {
                    rqt == 5 && ty == PointType::IntegratedTotal
                }))
            }
            (TypeId::CRdNa1, Element::Read) => {
                let found = self.objects.get(&(a.ca, first.ioa)).and_then(|o| {
                    let ty = monitor_type(o.p.ty, false)?;
                    let element = o.value.clone()?;
                    Some(Asdu::single(
                        ty,
                        Cot::new(Cause::Request, a.cot.originator),
                        a.ca,
                        Object {
                            ioa: first.ioa,
                            element,
                            time: None,
                        },
                    ))
                });
                match found {
                    Some(r) => ok(vec![r]),
                    None => Answered::refuse(a, Cause::UnknownIoa),
                }
            }
            (TypeId::CCsNa1, Element::ClockSync) => {
                info!("clock sync from a client: confirmed, not applied to the host clock");
                ok(cas
                    .iter()
                    .map(|ca| {
                        let mut e = echo(a, Cause::ActivationCon, false);
                        e.ca = *ca;
                        e
                    })
                    .collect())
            }
            (TypeId::CTsTa1, _) => ok(vec![echo(a, Cause::ActivationCon, false)]),
            (TypeId::CRpNa1, _) => Answered::refuse(a, Cause::ActivationCon),
            (ty, element) if is_command(ty) => {
                self.command(a, ty.without_time(), first.ioa, element)
            }
            _ => Answered::refuse(a, Cause::UnknownType),
        }
    }

    /// ACTCON, the values of the points `pick` takes of every common
    /// address in `cas` with `cause`, ACTTERM; per common address.
    fn interrogation(
        &self,
        a: &Asdu,
        cas: &[u16],
        cause: Cause,
        pick: impl Fn(PointType) -> bool,
    ) -> Vec<Asdu> {
        let mut out = Vec::new();
        for ca in cas {
            let at_ca = |mut e: Asdu| {
                e.ca = *ca;
                e
            };
            out.push(at_ca(echo(a, Cause::ActivationCon, false)));
            let mut by_type: BTreeMap<u8, (TypeId, Vec<Object>)> = BTreeMap::new();
            for ((_, ioa), o) in self.objects.range((*ca, 0)..=(*ca, u32::MAX)) {
                if !pick(o.p.ty) {
                    continue;
                }
                let (Some(ty), Some(element)) = (monitor_type(o.p.ty, false), o.value.clone())
                else {
                    continue;
                };
                by_type
                    .entry(ty.code())
                    .or_insert_with(|| (ty, Vec::new()))
                    .1
                    .push(Object {
                        ioa: *ioa,
                        element,
                        time: None,
                    });
            }
            for (ty, objects) in by_type.into_values() {
                for chunk in objects.chunks(PER_ASDU) {
                    out.push(Asdu {
                        ty,
                        cot: Cot::new(cause, a.cot.originator),
                        ca: *ca,
                        sequence: false,
                        objects: chunk.to_vec(),
                    });
                }
            }
            out.push(at_ca(echo(a, Cause::ActivationTerm, false)));
        }
        out
    }

    fn command(&mut self, a: &Asdu, plain: TypeId, ioa: u32, element: &Element) -> Answered {
        let Some(o) = self.objects.get_mut(&(a.ca, ioa)) else {
            return Answered::refuse(a, Cause::UnknownIoa);
        };
        if o.p.ty.command() != Some(plain) {
            return Answered::refuse(a, Cause::UnknownType);
        }
        if !o.p.writable_by_master {
            debug!(dev = %o.dev, point = %o.id, "command refused: not writable_by_master");
            return Answered::refuse(a, Cause::ActivationCon);
        }
        if a.cot.cause == Cause::Deactivation {
            return Answered {
                asdus: vec![echo(a, Cause::DeactivationCon, false)],
                refused: false,
            };
        }
        if selects(element) {
            return Answered {
                asdus: vec![echo(a, Cause::ActivationCon, false)],
                refused: false,
            };
        }
        let v = match command_value(&o.p, element) {
            Ok(v) => v,
            Err(why) => {
                debug!(dev = %o.dev, point = %o.id, "command refused: {why}");
                return Answered::refuse(a, Cause::ActivationCon);
            }
        };
        if a.cot.test {
            debug!(dev = %o.dev, point = %o.id, "test command: confirmed, not applied");
        } else {
            info!(dev = %o.dev, point = %o.id, "command from a client");
            o.last = Some(v.clone());
            self.changed.push((o.dev.clone(), o.id.clone(), v));
        }
        Answered {
            asdus: vec![
                echo(a, Cause::ActivationCon, false),
                echo(a, Cause::ActivationTerm, false),
            ],
            refused: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Qualifier;

    fn params(ty: PointType, scale: f64) -> PointParams {
        PointParams {
            ty,
            ioa: 1,
            poll_s: 1.0,
            scale,
            offset: 0.0,
            unit: String::new(),
            writable: false,
            qualifier: Qualifier::Default,
            feedback_ioa: 0,
            writable_by_master: true,
        }
    }

    #[test]
    fn tree_values_as_served_elements() {
        let q = Quality::GOOD;
        let el = |ty, scale, v: Value| monitor_element(&params(ty, scale), &v);
        assert_eq!(
            el(PointType::Double, 1.0, Value::UInt(2)).unwrap(),
            Element::Double {
                state: Double::On,
                q
            }
        );
        assert!(el(PointType::Double, 1.0, Value::UInt(4)).is_err());
        assert_eq!(
            el(PointType::Normalized, 100.0, Value::Float(-50.0)).unwrap(),
            Element::Normalized { raw: -16384, q }
        );
        assert!(el(PointType::Normalized, 1.0, Value::Float(1.0)).is_err());
        assert_eq!(
            el(PointType::Scaled, 0.1, Value::Float(21.5)).unwrap(),
            Element::Scaled { raw: 215, q }
        );
        assert!(el(PointType::Scaled, 1.0, Value::Float(40000.0)).is_err());
        assert!(el(PointType::Step, 1.0, Value::Int(64)).is_err());
        assert!(el(PointType::Float, 0.0, Value::Float(1.0)).is_err());
        assert!(el(PointType::SingleCommand, 1.0, Value::Bool(true)).is_err());
        // what the tree shows of it
        let p = params(PointType::Scaled, 0.1);
        let shown = shown(&p, TypeId::MMeNb1, &Element::Scaled { raw: 215, q }).unwrap();
        assert!(matches!(shown, Value::Float(f) if (f - 21.5).abs() < 1e-9));
    }

    #[test]
    fn commands_as_tree_values() {
        let cv = |ty, e: Element| command_value(&params(ty, 2.0), &e);
        assert_eq!(
            cv(
                PointType::SingleCommand,
                Element::SingleCmd {
                    on: true,
                    qu: 0,
                    select: false
                }
            ),
            Ok(Value::Bool(true))
        );
        assert!(cv(
            PointType::DoubleCommand,
            Element::DoubleCmd {
                state: Double::Indeterminate3,
                qu: 0,
                select: false
            }
        )
        .is_err());
        assert_eq!(
            cv(
                PointType::SetpointFloat,
                Element::SetFloat {
                    value: 10.0,
                    ql: 0,
                    select: false
                }
            ),
            Ok(Value::Float(20.0))
        );
        assert!(cv(PointType::SetpointFloat, Element::BitsCmd { bits: 1 }).is_err());
        assert!(is_command(TypeId::CSeTc1));
        assert!(!is_command(TypeId::CIcNa1));
    }
}
