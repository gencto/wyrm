//! One open CAN bus: the port (SocketCAN or a cannelloni UDP bridge), the
//! reader task that keeps the last frame of every identifier, the J1939
//! layer (transport sessions, address claim), and the senders.
//!
//! Nobody is asked on CAN: a poll of the framework reads the tables kept
//! here and never waits for the bus.

use crate::canopen::{self, sdo, Emcy, NmtCommand, NmtState};
use crate::frame::{self, err, BusError, Frame, Key, Rx};
use crate::j1939::{self, J1939Id, Name, Tp};
use crate::signal::Layout;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;
use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::Instant;

/// Frames kept for `recent_frames`.
pub const RING: usize = 1000;
/// Identifiers kept at most; frames of more are counted, not kept.
pub const MAX_IDS: usize = 10_000;
/// Multiplexed pages kept per identifier at most.
pub const MAX_PAGES: usize = 256;
/// The wait after our address claim before any other frame of ours.
pub const CLAIM_WAIT: Duration = Duration::from_millis(250);
/// Time between the packets of a BAM we send (J1939-21: 50 to 200 ms).
pub const BAM_GAP: Duration = Duration::from_millis(50);

/// Where the frames come from.
#[derive(Debug, Clone, PartialEq)]
pub enum PortCfg {
    SocketCan {
        interface: String,
        error_frames: bool,
    },
    Udp {
        remote: SocketAddr,
        listen_port: u16,
    },
}

/// The J1939 layer of a connection.
#[derive(Debug, Clone, PartialEq)]
pub struct J1939Cfg {
    /// [`j1939::NULL_ADDRESS`]: listen only.
    pub address: u8,
    pub name: Option<Name>,
    pub tp_timeout: Duration,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusCfg {
    pub port: PortCfg,
    pub fd: bool,
    pub transmit: bool,
    pub j1939: Option<J1939Cfg>,
    /// The CANopen layer (ADR 0072): heartbeats, emergencies and SDO
    /// answers are read into [`CoState`].
    pub canopen: bool,
}

/// What a CANopen node told of itself, kept by the reader.
#[derive(Debug, Clone)]
pub struct CoNode {
    pub state: NmtState,
    /// The last heartbeat, boot-up or guarding answer.
    pub at: Option<Instant>,
    pub boots: u64,
    /// The toggle bit of the last guarding answer.
    toggle: Option<bool>,
    pub toggle_errors: u64,
    pub emcy: VecDeque<Emcy>,
    pub emcy_count: u64,
}

impl CoNode {
    pub fn new() -> CoNode {
        CoNode {
            state: NmtState::Unknown,
            at: None,
            boots: 0,
            toggle: None,
            toggle_errors: 0,
            emcy: VecDeque::new(),
            emcy_count: 0,
        }
    }
}

impl Default for CoNode {
    fn default() -> Self {
        CoNode::new()
    }
}

/// The CANopen part of a bus.
#[derive(Default)]
pub struct CoState {
    pub nodes: BTreeMap<u8, CoNode>,
    /// Nodes whose guarding answers carry a toggle bit.
    guarded: BTreeSet<u8>,
    /// The waiting SDO transfer of each node.
    sdo: BTreeMap<u8, mpsc::Sender<Vec<u8>>>,
    /// The turn of an SDO transfer with each node: one at a time.
    sdo_turns: BTreeMap<u8, Arc<tokio::sync::Mutex<()>>>,
    /// Nodes told to leave the operational state by an NMT command of ours,
    /// with their boot-ups until then: not started by the link before a
    /// start command or the next boot-up.
    held: BTreeMap<u8, u64>,
    /// Nodes heard for the first time, for a connection that adds them.
    arrivals: Option<mpsc::Sender<u8>>,
}

impl CoState {
    fn node(&mut self, n: u8) -> &mut CoNode {
        if !self.nodes.contains_key(&n) {
            if let Some(tx) = &self.arrivals {
                if tx.try_send(n).is_err() {
                    tracing::debug!("CANopen node {n} heard, not added: the queue is full");
                }
            }
        }
        self.nodes.entry(n).or_default()
    }

    /// An NMT command of ours is on the bus.
    fn on_nmt_sent(&mut self, f: &Frame) {
        if f.key != canopen::std_key(canopen::COB_NMT) || f.rtr {
            return;
        }
        let (Some(&cs), Some(&to)) = (f.data.first(), f.data.get(1)) else {
            return;
        };
        let nodes = if to == 0 {
            1..=canopen::MAX_NODE
        } else {
            to..=to
        };
        for n in nodes {
            if cs == NmtCommand::Start.cs() {
                self.held.remove(&n);
            } else if cs == NmtCommand::Stop.cs() || cs == NmtCommand::PreOperational.cs() {
                let boots = self.nodes.get(&n).map_or(0, |c| c.boots);
                self.held.insert(n, boots);
            }
        }
    }

    fn on_frame(&mut self, f: &Frame, now: Instant) {
        if f.key.extended {
            return;
        }
        let id = f.key.id;
        if let Some(n) = canopen::node_of(id, canopen::COB_NMT_ERROR) {
            let (Some(&b), false) = (f.data.first(), f.rtr) else {
                return;
            };
            let guarded = self.guarded.contains(&n);
            let node = self.node(n);
            node.state = NmtState::of_byte(b);
            node.at = Some(now);
            if node.state == NmtState::BootUp {
                node.boots = node.boots.saturating_add(1);
                node.toggle = None;
            } else if guarded {
                let t = b & 0x80 != 0;
                if node.toggle == Some(t) {
                    node.toggle_errors = node.toggle_errors.saturating_add(1);
                }
                node.toggle = Some(t);
            }
        } else if let Some(n) = canopen::node_of(id, canopen::COB_EMCY) {
            if f.rtr {
                return;
            }
            let node = self.node(n);
            if node.emcy.len() >= canopen::EMCY_KEPT {
                node.emcy.pop_front();
            }
            node.emcy
                .push_back(Emcy::parse(wyrm_core::clock::now_us(), &f.data));
            node.emcy_count = node.emcy_count.saturating_add(1);
        } else if let Some(n) = canopen::node_of(id, canopen::COB_SDO_TX) {
            if let Some(tx) = self.sdo.get(&n) {
                if tx.try_send(f.data.clone()).is_err() {
                    tracing::debug!("SDO answer of node {n} dropped");
                }
            }
        }
    }
}

wyrm_core::name_enum! {
    /// The controller state, as the error frames tell it.
    pub enum BusState as "bus state" {
        ErrorActive => "error_active",
        ErrorWarning => "error_warning",
        ErrorPassive => "error_passive",
        BusOff => "bus_off",
    }
}

/// The last frame of an identifier (or a page, or a PGN).
#[derive(Debug, Clone)]
pub struct Seen {
    pub data: Vec<u8>,
    pub fd: bool,
    pub at: Instant,
    pub count: u64,
    /// Mean interval between frames (EWMA), seconds.
    interval: f64,
    /// The source address of a J1939 message.
    pub source: u8,
}

impl Seen {
    fn new(data: Vec<u8>, fd: bool, at: Instant, source: u8) -> Seen {
        Seen {
            data,
            fd,
            at,
            count: 1,
            interval: 0.0,
            source,
        }
    }

    fn update(&mut self, data: &[u8], fd: bool, at: Instant, source: u8) {
        let dt = at.duration_since(self.at).as_secs_f64();
        self.interval = if self.count == 1 {
            dt
        } else {
            self.interval * 0.9 + dt * 0.1
        };
        self.data.clear();
        self.data.extend_from_slice(data);
        self.fd = fd;
        self.at = at;
        self.count = self.count.saturating_add(1);
        self.source = source;
    }

    /// An empty entry (for the columns of a table).
    pub fn blank() -> Seen {
        Seen::new(Vec::new(), false, Instant::now(), 0)
    }

    /// Frames per second.
    pub fn rate(&self) -> f64 {
        if self.count < 2 || self.interval <= 0.0 {
            0.0
        } else {
            1.0 / self.interval
        }
    }
}

/// A frame of the ring.
#[derive(Debug, Clone)]
pub struct Logged {
    pub time_us: u64,
    pub sent: bool,
    pub frame: Frame,
}

/// What the reader knows, shared with the driver.
pub struct State {
    pub dead: Option<String>,
    pub bus: BusState,
    pub tx_errors: u8,
    pub rx_errors: u8,
    pub bus_off: u64,
    pub frames: BTreeMap<Key, Seen>,
    pub pages: BTreeMap<(Key, u64), Seen>,
    /// J1939 messages by (PGN, source).
    pub pgns: BTreeMap<(u32, u8), Seen>,
    pub ring: VecDeque<Logged>,
    pub rx: u64,
    pub tx: u64,
    /// Frames of identifiers past [`MAX_IDS`].
    pub dropped: u64,
    /// The layout of the switch of a multiplexed identifier.
    mux: BTreeMap<Key, Layout>,
}

impl State {
    fn new() -> State {
        State {
            dead: None,
            bus: BusState::ErrorActive,
            tx_errors: 0,
            rx_errors: 0,
            bus_off: 0,
            frames: BTreeMap::new(),
            pages: BTreeMap::new(),
            pgns: BTreeMap::new(),
            ring: VecDeque::new(),
            rx: 0,
            tx: 0,
            dropped: 0,
            mux: BTreeMap::new(),
        }
    }

    /// The last J1939 message of a PGN from `source`, or from any source
    /// (255): the newest.
    pub fn pgn(&self, pgn: u32, source: u8) -> Option<&Seen> {
        if source == j1939::GLOBAL {
            self.pgns
                .range((pgn, 0)..=(pgn, u8::MAX))
                .map(|(_, s)| s)
                .max_by_key(|s| s.at)
        } else {
            self.pgns.get(&(pgn, source))
        }
    }

    fn log(&mut self, f: &Frame, sent: bool) {
        if self.ring.len() >= RING {
            self.ring.pop_front();
        }
        self.ring.push_back(Logged {
            time_us: wyrm_core::clock::now_us(),
            sent,
            frame: f.clone(),
        });
    }

    fn record(&mut self, f: &Frame, now: Instant) {
        self.rx = self.rx.saturating_add(1);
        if f.rtr {
            // a remote frame asks for the message: it carries no data
            return;
        }
        let full = self.frames.len() >= MAX_IDS;
        match self.frames.get_mut(&f.key) {
            Some(s) => s.update(&f.data, f.fd, now, 0),
            None if full => self.dropped = self.dropped.saturating_add(1),
            None => {
                self.frames
                    .insert(f.key, Seen::new(f.data.clone(), f.fd, now, 0));
            }
        }
        if let Some(layout) = self.mux.get(&f.key) {
            if let Ok(page) = layout.extract(&f.data) {
                let pages = self.pages.range((f.key, 0)..=(f.key, u64::MAX)).count();
                match self.pages.get_mut(&(f.key, page)) {
                    Some(s) => s.update(&f.data, f.fd, now, 0),
                    None if pages >= MAX_PAGES => self.dropped = self.dropped.saturating_add(1),
                    None => {
                        self.pages
                            .insert((f.key, page), Seen::new(f.data.clone(), f.fd, now, 0));
                    }
                }
            }
        }
    }

    fn record_pgn(&mut self, m: &j1939::Message, now: Instant) {
        let full = self.pgns.len() >= MAX_IDS;
        match self.pgns.get_mut(&(m.pgn, m.source)) {
            Some(s) => s.update(&m.data, false, now, m.source),
            None if full => self.dropped = self.dropped.saturating_add(1),
            None => {
                self.pgns.insert(
                    (m.pgn, m.source),
                    Seen::new(m.data.clone(), false, now, m.source),
                );
            }
        }
    }

    fn on_error(&mut self, e: &BusError) {
        self.tx_errors = e.tx_errors;
        self.rx_errors = e.rx_errors;
        if e.class & err::BUSOFF != 0 {
            if self.bus != BusState::BusOff {
                self.bus_off = self.bus_off.saturating_add(1);
            }
            self.bus = BusState::BusOff;
        } else if e.class & err::RESTARTED != 0 {
            self.bus = BusState::ErrorActive;
        } else if e.class & err::CRTL != 0 {
            let c = e.controller;
            self.bus = if c & (err::CRTL_RX_PASSIVE | err::CRTL_TX_PASSIVE) != 0 {
                BusState::ErrorPassive
            } else if c & (err::CRTL_RX_WARNING | err::CRTL_TX_WARNING) != 0 {
                BusState::ErrorWarning
            } else if c & err::CRTL_ACTIVE != 0 {
                BusState::ErrorActive
            } else {
                self.bus
            };
        }
    }
}

/// Why a frame was not sent.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SendError {
    #[error("transmit is off on this connection")]
    Refused,
    #[error("no J1939 address: the connection listens only")]
    NoAddress,
    #[error("the address claim is not done")]
    Claiming,
    #[error("the bus is off")]
    BusOff,
    #[error("{0}")]
    Frame(#[from] frame::FrameError),
    #[error("send: {0}")]
    Io(String),
    #[error("{0}")]
    Dead(String),
}

enum Port {
    #[cfg(target_os = "linux")]
    Can(socketcan::tokio::CanFdSocket),
    Udp {
        sock: UdpSocket,
        remote: SocketAddr,
        seq: AtomicU8,
    },
}

impl Port {
    async fn open(cfg: &PortCfg) -> io::Result<Port> {
        match cfg {
            #[cfg(target_os = "linux")]
            PortCfg::SocketCan {
                interface,
                error_frames,
            } => linux::open(interface, *error_frames),
            #[cfg(not(target_os = "linux"))]
            PortCfg::SocketCan { .. } => Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "SocketCAN is Linux only: use a udp_bridge connection",
            )),
            PortCfg::Udp {
                remote,
                listen_port,
            } => {
                let local: SocketAddr = if remote.is_ipv4() {
                    (std::net::Ipv4Addr::UNSPECIFIED, *listen_port).into()
                } else {
                    (std::net::Ipv6Addr::UNSPECIFIED, *listen_port).into()
                };
                let sock = UdpSocket::bind(local).await?;
                Ok(Port::Udp {
                    sock,
                    remote: *remote,
                    seq: AtomicU8::new(0),
                })
            }
        }
    }

    /// Whether the port gives our own frames back (SocketCAN loopback).
    fn echoes(&self) -> bool {
        match self {
            #[cfg(target_os = "linux")]
            Port::Can(_) => true,
            Port::Udp { .. } => false,
        }
    }

    async fn recv(&self) -> io::Result<Vec<Rx>> {
        match self {
            #[cfg(target_os = "linux")]
            Port::Can(s) => linux::recv(s).await.map(|rx| vec![rx]),
            Port::Udp { sock, remote, .. } => loop {
                let mut buf = [0u8; 2048];
                let (n, from) = sock.recv_from(&mut buf).await?;
                // a bridge answers from the address we send to; others are not ours
                if from.ip() != remote.ip() {
                    continue;
                }
                let got = buf.get(..n).unwrap_or(&[]);
                match frame::decode_datagram(got) {
                    Ok(frames) => return Ok(frames),
                    Err(e) => tracing::debug!("cannelloni datagram dropped: {e}"),
                }
            },
        }
    }

    async fn send(&self, f: &Frame) -> io::Result<()> {
        match self {
            #[cfg(target_os = "linux")]
            Port::Can(s) => linux::send(s, f).await,
            Port::Udp { sock, remote, seq } => {
                let n = seq.fetch_add(1, Ordering::Relaxed);
                let d = frame::encode_datagram(n, std::slice::from_ref(f));
                sock.send_to(&d, remote).await.map(|_| ())
            }
        }
    }

    fn set_filters(&self, keys: Option<&BTreeSet<Key>>) {
        match self {
            #[cfg(target_os = "linux")]
            Port::Can(s) => linux::set_filters(s, keys),
            Port::Udp { .. } => {
                let _unused = keys;
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::{BTreeSet, Key};
    use crate::frame::{BusError, Frame, Rx};
    use socketcan::id::FdFlags;
    use socketcan::tokio::CanFdSocket;
    use socketcan::{
        CanAnyFrame, CanDataFrame, CanFdFrame, CanFilter, CanRemoteFrame, EmbeddedFrame,
        ExtendedId, Frame as _, Id, SocketOptions, StandardId,
    };
    use std::io;

    const EFF_FLAG: u32 = 0x8000_0000;
    const EFF_MASK: u32 = 0x1FFF_FFFF;
    const RTR_FLAG: u32 = 0x4000_0000;
    /// Most kernel filters set; more ids: none (every frame comes).
    const MAX_FILTERS: usize = 512;

    pub fn open(interface: &str, error_frames: bool) -> io::Result<super::Port> {
        let s = CanFdSocket::open(interface)?;
        s.set_recv_own_msgs(true)?;
        if error_frames {
            s.set_error_filter_accept_all()?;
        } else {
            s.set_error_filter_drop_all()?;
        }
        Ok(super::Port::Can(s))
    }

    fn key(raw: u32, extended: bool) -> Key {
        Key {
            id: raw & if extended { EFF_MASK } else { 0x7FF },
            extended,
        }
    }

    pub async fn recv(s: &CanFdSocket) -> io::Result<Rx> {
        let f = s.read_frame().await?;
        Ok(match f {
            CanAnyFrame::Normal(f) => Rx::Frame(Frame {
                key: key(f.raw_id(), f.is_extended()),
                rtr: false,
                fd: false,
                brs: false,
                esi: false,
                data: f.data().to_vec(),
            }),
            CanAnyFrame::Remote(f) => Rx::Frame(Frame {
                key: key(f.raw_id(), f.is_extended()),
                rtr: true,
                fd: false,
                brs: false,
                esi: false,
                data: vec![0; f.dlc().min(8)],
            }),
            CanAnyFrame::Fd(f) => Rx::Frame(Frame {
                key: key(f.raw_id(), f.is_extended()),
                rtr: false,
                fd: true,
                brs: f.is_brs(),
                esi: f.flags().contains(FdFlags::ESI),
                data: f.data().to_vec(),
            }),
            CanAnyFrame::Error(e) => {
                let d = e.data();
                Rx::Error(BusError {
                    class: e.error_bits(),
                    controller: d.get(1).copied().unwrap_or(0),
                    tx_errors: d.get(6).copied().unwrap_or(0),
                    rx_errors: d.get(7).copied().unwrap_or(0),
                })
            }
        })
    }

    fn id(k: Key) -> io::Result<Id> {
        let bad = || io::Error::new(io::ErrorKind::InvalidInput, format!("identifier {k}"));
        if k.extended {
            ExtendedId::new(k.id).map(Id::Extended).ok_or_else(bad)
        } else {
            u16::try_from(k.id)
                .ok()
                .and_then(StandardId::new)
                .map(Id::Standard)
                .ok_or_else(bad)
        }
    }

    pub async fn send(s: &CanFdSocket, f: &Frame) -> io::Result<()> {
        let bad = || io::Error::new(io::ErrorKind::InvalidInput, "frame");
        let id = id(f.key)?;
        let any: CanAnyFrame = if f.rtr {
            CanRemoteFrame::new_remote(id, f.data.len())
                .ok_or_else(bad)?
                .into()
        } else if f.fd {
            let flags = if f.brs {
                FdFlags::BRS
            } else {
                FdFlags::empty()
            };
            CanFdFrame::with_flags(id, &f.data, flags)
                .ok_or_else(bad)?
                .into()
        } else {
            CanDataFrame::new(id, &f.data).ok_or_else(bad)?.into()
        };
        s.write_frame(&any).await
    }

    pub fn set_filters(s: &CanFdSocket, keys: Option<&BTreeSet<Key>>) {
        let done = match keys {
            Some(keys) if !keys.is_empty() && keys.len() <= MAX_FILTERS => {
                let filters: Vec<CanFilter> = keys
                    .iter()
                    .map(|k| {
                        if k.extended {
                            CanFilter::new(k.id | EFF_FLAG, EFF_FLAG | RTR_FLAG | EFF_MASK)
                        } else {
                            CanFilter::new(k.id, EFF_FLAG | RTR_FLAG | 0x7FF)
                        }
                    })
                    .collect();
                s.set_filters(&filters)
            }
            _ => s.set_filter_accept_all(),
        };
        if let Err(e) = done {
            tracing::warn!("CAN filters not set: {e}");
        }
    }
}

struct Shared {
    port: Port,
    state: Mutex<State>,
    cfg: BusCfg,
    tp: Mutex<Option<Tp>>,
    /// When our address claim went out (J1939 with an address).
    claimed: Mutex<Option<Instant>>,
    co: Mutex<CoState>,
    /// Held by the one BAM that is being sent (J1939-21: a node has one
    /// to global at a time).
    bam: tokio::sync::Mutex<()>,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn co(&self) -> MutexGuard<'_, CoState> {
        self.co.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Our J1939 address and name, when the connection sends J1939 (no
    /// longer once the address is lost or the port is dead).
    fn ours(&self) -> Option<(u8, Name)> {
        let j = self.cfg.j1939.as_ref()?;
        if j.address == j1939::NULL_ADDRESS || !self.cfg.transmit || self.state().dead.is_some() {
            return None;
        }
        Some((j.address, j.name?))
    }

    async fn put(&self, f: &Frame) -> Result<(), SendError> {
        self.port
            .send(f)
            .await
            .map_err(|e| SendError::Io(e.to_string()))?;
        let now = Instant::now();
        {
            let mut st = self.state();
            st.tx = st.tx.saturating_add(1);
            st.log(f, true);
        }
        if self.cfg.canopen {
            self.co().on_nmt_sent(f);
        }
        if !self.port.echoes() {
            // the bridge gives nothing back: the frame is on the bus as sent
            self.on_frame(f, now, true).await;
        }
        Ok(())
    }

    /// A frame from the bus (or our own as the bus has it).
    async fn on_frame(&self, f: &Frame, now: Instant, own: bool) {
        {
            let mut st = self.state();
            st.record(f, now);
            if own {
                // a frame of ours the bridge did not give back: not received
                st.rx = st.rx.saturating_sub(1);
            }
            if !own {
                st.log(f, false);
            }
        }
        if self.cfg.canopen && !own {
            self.co().on_frame(f, now);
        }
        if !f.key.extended || f.rtr || self.cfg.j1939.is_none() {
            return;
        }
        let id = J1939Id::parse(f.key.id);
        let ours = self.ours();
        match id.pgn {
            j1939::PGN_TP_CM | j1939::PGN_TP_DT => {
                let out = {
                    let mut tp = self.tp.lock().unwrap_or_else(|p| p.into_inner());
                    match tp.as_mut() {
                        Some(tp) => tp.on_frame(&id, &f.data, now),
                        None => j1939::TpOut::default(),
                    }
                };
                if let Some(m) = &out.done {
                    self.state().record_pgn(m, now);
                }
                if ours.is_some() && Some(id.source) != ours.map(|o| o.0) {
                    for r in out.reply {
                        if let Err(e) = Box::pin(self.put(&r)).await {
                            tracing::debug!("J1939 transport answer not sent: {e}");
                        }
                    }
                }
            }
            j1939::PGN_ADDRESS_CLAIMED => {
                self.state().record_pgn(&message(&id, f), now);
                let (Some((address, name)), false) = (ours, own) else {
                    return;
                };
                if id.source != address {
                    return;
                }
                let theirs = f
                    .data
                    .get(..8)
                    .and_then(|b| b.try_into().ok())
                    .map(u64::from_le_bytes)
                    .map(Name);
                match theirs {
                    // our own claim as the bus gives it back
                    Some(t) if t == name => {}
                    Some(t) if t < name => {
                        self.state().dead = Some(format!("address {address} lost to NAME {t}"));
                        let cannot = j1939::address_claimed(name, j1939::NULL_ADDRESS);
                        if let Err(e) = Box::pin(self.put(&cannot)).await {
                            tracing::debug!("Cannot Claim not sent: {e}");
                        }
                    }
                    Some(_) => {
                        // ours is the lower NAME: claim again
                        let claim = j1939::address_claimed(name, address);
                        if let Err(e) = Box::pin(self.put(&claim)).await {
                            tracing::debug!("address claim not sent: {e}");
                        }
                    }
                    None => {}
                }
            }
            j1939::PGN_REQUEST => {
                self.state().record_pgn(&message(&id, f), now);
                let Some((address, name)) = ours else {
                    return;
                };
                let to_us = id.destination == address || id.destination == j1939::GLOBAL;
                if !own && to_us && j1939::requested(&f.data) == Some(j1939::PGN_ADDRESS_CLAIMED) {
                    let claim = j1939::address_claimed(name, address);
                    if let Err(e) = Box::pin(self.put(&claim)).await {
                        tracing::debug!("address claim not sent: {e}");
                    }
                }
            }
            _ => self.state().record_pgn(&message(&id, f), now),
        }
    }
}

fn message(id: &J1939Id, f: &Frame) -> j1939::Message {
    j1939::Message {
        pgn: id.pgn,
        source: id.source,
        destination: id.destination,
        priority: id.priority,
        data: f.data.clone(),
    }
}

async fn read_loop(shared: Weak<Shared>) {
    let mut tick = tokio::time::interval(Duration::from_millis(100));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        let Some(s) = shared.upgrade() else {
            return;
        };
        tokio::select! {
            got = s.port.recv() => match got {
                Ok(rx) => {
                    let now = Instant::now();
                    for r in rx {
                        match r {
                            Rx::Frame(f) => s.on_frame(&f, now, false).await,
                            Rx::Error(e) => s.state().on_error(&e),
                        }
                    }
                }
                Err(e) => {
                    s.state().dead = Some(format!("receive: {e}"));
                    return;
                }
            },
            _ = tick.tick() => {
                let aborts = {
                    let mut tp = s.tp.lock().unwrap_or_else(|p| p.into_inner());
                    tp.as_mut().map(|tp| tp.expire(Instant::now())).unwrap_or_default()
                };
                if s.ours().is_some() {
                    for a in aborts {
                        if let Err(e) = s.put(&a).await {
                            tracing::debug!("J1939 abort not sent: {e}");
                        }
                    }
                }
            }
        }
    }
}

/// Frees a node's SDO slot when its transfer ends (or is dropped).
struct SdoSlot<'a> {
    shared: &'a Shared,
    node: u8,
}

impl Drop for SdoSlot<'_> {
    fn drop(&mut self) {
        self.shared.co().sdo.remove(&self.node);
    }
}

/// A task that ends when its handle is dropped.
pub struct Task(JoinHandle<()>);

impl Drop for Task {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// The open bus. A clone is another handle on the same bus.
#[derive(Clone)]
pub struct Bus {
    shared: Arc<Shared>,
    _reader: Arc<Task>,
}

/// A bus by identity ([`Bus::id`]): it does not keep the port open.
pub struct BusId(Weak<Shared>);

impl BusId {
    pub fn is(&self, bus: &Bus) -> bool {
        std::ptr::eq(self.0.as_ptr(), Arc::as_ptr(&bus.shared))
    }
}

impl Bus {
    /// Open the port, start the reader, claim our J1939 address.
    pub async fn open(cfg: BusCfg) -> Result<Bus, SendError> {
        let port = Port::open(&cfg.port)
            .await
            .map_err(|e| SendError::Dead(e.to_string()))?;
        let tp = cfg.j1939.as_ref().map(|j| Tp::new(j.address, j.tp_timeout));
        let shared = Arc::new(Shared {
            port,
            state: Mutex::new(State::new()),
            cfg,
            tp: Mutex::new(tp),
            claimed: Mutex::new(None),
            co: Mutex::new(CoState::default()),
            bam: tokio::sync::Mutex::new(()),
        });
        let reader = Task(tokio::spawn(read_loop(Arc::downgrade(&shared))));
        let bus = Bus {
            shared,
            _reader: Arc::new(reader),
        };
        if let Some((address, name)) = bus.shared.ours() {
            bus.shared
                .put(&j1939::address_claimed(name, address))
                .await?;
            *bus.shared.claimed.lock().unwrap_or_else(|p| p.into_inner()) = Some(Instant::now());
        }
        Ok(bus)
    }

    pub fn cfg(&self) -> &BusCfg {
        &self.shared.cfg
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        self.shared.state()
    }

    pub fn dead(&self) -> Option<String> {
        self.state().dead.clone()
    }

    /// Our J1939 address, once claimed. It reads the state: not for a caller
    /// that holds [`Bus::state`].
    pub fn address(&self) -> Option<u8> {
        self.shared.ours().map(|o| o.0)
    }

    pub fn tp_sessions(&self) -> (usize, u64) {
        let tp = self.shared.tp.lock().unwrap_or_else(|p| p.into_inner());
        tp.as_ref().map_or((0, 0), |t| (t.sessions(), t.dropped))
    }

    /// Keep the frames of `key` also per value of its switch.
    pub fn watch_mux(&self, key: Key, layout: Layout) {
        let mut st = self.state();
        if st.mux.get(&key) != Some(&layout) {
            st.mux.insert(key, layout);
            st.pages.retain(|(k, _), _| *k != key);
        }
    }

    /// The kernel filters: only these identifiers come (`None`: all).
    pub fn set_filters(&self, keys: Option<&BTreeSet<Key>>) {
        self.shared.port.set_filters(keys);
    }

    fn may_send(&self) -> Result<(), SendError> {
        if !self.shared.cfg.transmit {
            return Err(SendError::Refused);
        }
        let st = self.state();
        if let Some(why) = &st.dead {
            return Err(SendError::Dead(why.clone()));
        }
        if st.bus == BusState::BusOff {
            return Err(SendError::BusOff);
        }
        Ok(())
    }

    /// Send one frame (raw).
    pub async fn send(&self, f: &Frame) -> Result<(), SendError> {
        self.may_send()?;
        if f.fd && !self.shared.cfg.fd {
            return Err(SendError::Io(
                "a CAN FD frame on a classic connection".into(),
            ));
        }
        self.shared.put(f).await
    }

    /// Our J1939 source address, once the claim had its wait.
    fn j1939_source(&self) -> Result<u8, SendError> {
        let (address, _) = self.shared.ours().ok_or(SendError::NoAddress)?;
        let claimed = *self
            .shared
            .claimed
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        match claimed {
            Some(at) if at.elapsed() >= CLAIM_WAIT => Ok(address),
            _ => Err(SendError::Claiming),
        }
    }

    /// The turn of a J1939 message of more than 8 bytes: hold it over
    /// [`Bus::send_j1939`], so the packets of two BAMs never mix.
    pub async fn bam_turn(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.shared.bam.lock().await
    }

    /// Send a J1939 message from our address: one frame, or a BAM (to
    /// global only) with its packets [`BAM_GAP`] apart, in the caller's
    /// [`Bus::bam_turn`].
    pub async fn send_j1939(
        &self,
        pgn: u32,
        priority: u8,
        destination: u8,
        data: &[u8],
    ) -> Result<(), SendError> {
        self.may_send()?;
        let source = self.j1939_source()?;
        let id = J1939Id {
            priority,
            pgn,
            source,
            destination: if j1939::is_pdu1(pgn) {
                destination
            } else {
                j1939::GLOBAL
            },
        };
        for (i, f) in j1939::message_frames(id, data).into_iter().enumerate() {
            if i > 1 {
                tokio::time::sleep(BAM_GAP).await;
                // the bus may have gone meanwhile
                self.may_send()?;
            }
            self.shared.put(&f).await?;
        }
        Ok(())
    }

    /// Send a Request for `pgn` to `destination`.
    pub async fn request(&self, pgn: u32, destination: u8) -> Result<(), SendError> {
        self.may_send()?;
        let source = self.j1939_source()?;
        self.shared
            .put(&j1939::request(pgn, source, destination))
            .await
    }

    /// Run `f` every `period` on a task of its own, while the handle lives.
    pub fn every<F, Fut>(&self, period: Duration, f: F) -> Task
    where
        F: Fn(Bus) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = ()> + Send,
    {
        let weak = Arc::downgrade(&self.shared);
        let reader = Arc::downgrade(&self._reader);
        Task(tokio::spawn(async move {
            let mut tick = tokio::time::interval(period);
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                tick.tick().await;
                let (Some(shared), Some(reader)) = (weak.upgrade(), reader.upgrade()) else {
                    return;
                };
                f(Bus {
                    shared,
                    _reader: reader,
                })
                .await;
            }
        }))
    }

    /// The last `max` frames, newest last.
    pub fn recent(&self, max: usize) -> Vec<Logged> {
        let st = self.state();
        let skip = st.ring.len().saturating_sub(max);
        st.ring.iter().skip(skip).cloned().collect()
    }

    /// Nodes heard for the first time from now on (a connection that adds
    /// them as devices).
    pub fn arrivals(&self) -> mpsc::Receiver<u8> {
        let (tx, rx) = mpsc::channel(128);
        self.shared.co().arrivals = Some(tx);
        rx
    }

    /// What CANopen node `n` told so far.
    pub fn co_node(&self, n: u8) -> Option<CoNode> {
        self.shared.co().nodes.get(&n).cloned()
    }

    /// Whether an NMT command of ours keeps node `n` from being started by
    /// the link: a stop (or pre-operational) since its last boot-up, with
    /// no start after it.
    pub fn nmt_held(&self, n: u8) -> bool {
        let co = self.shared.co();
        let boots = co.nodes.get(&n).map_or(0, |c| c.boots);
        co.held.get(&n) == Some(&boots)
    }

    /// Every CANopen node heard.
    pub fn co_nodes(&self) -> BTreeMap<u8, CoNode> {
        self.shared.co().nodes.clone()
    }

    /// Check the toggle bit of `n`'s guarding answers.
    pub fn guard(&self, n: u8) {
        self.shared.co().guarded.insert(n);
    }

    /// Send an NMT command to `node` (0: every node).
    pub async fn nmt(&self, cmd: NmtCommand, node: u8) -> Result<(), SendError> {
        self.send(&canopen::nmt_frame(cmd, node)).await
    }

    /// One SDO transfer with node `n`, each answer within `timeout`. It
    /// waits as long for its turn when another one is under way.
    pub async fn sdo(
        &self,
        n: u8,
        mut client: sdo::Client,
        timeout: Duration,
    ) -> Result<Vec<u8>, sdo::SdoError> {
        let send_err = |e: SendError| sdo::SdoError::Send(e.to_string());
        self.may_send().map_err(send_err)?;
        let turns = Arc::clone(self.shared.co().sdo_turns.entry(n).or_default());
        let Ok(_turn) = tokio::time::timeout(timeout, turns.lock()).await else {
            return Err(sdo::SdoError::Busy(n));
        };
        let (tx, mut rx) = mpsc::channel(4);
        self.shared.co().sdo.insert(n, tx);
        let _done = SdoSlot {
            shared: &self.shared,
            node: n,
        };
        let to = canopen::COB_SDO_RX + u32::from(n);
        let (index, sub) = (client.index(), client.sub());
        let abort = |code: u32| canopen::plain(to, sdo::abort(index, sub, code).to_vec());
        let mut req = client.start();
        loop {
            self.shared
                .put(&canopen::plain(to, req.to_vec()))
                .await
                .map_err(send_err)?;
            let answer = match tokio::time::timeout(timeout, rx.recv()).await {
                Ok(Some(a)) => a,
                Ok(None) | Err(_) => {
                    if let Err(e) = self.shared.put(&abort(sdo::ABORT_TIMEOUT)).await {
                        tracing::debug!("SDO abort not sent: {e}");
                    }
                    return Err(sdo::SdoError::Timeout(n));
                }
            };
            match client.on_answer(&answer) {
                Ok(sdo::Step::Send(next)) => req = next,
                Ok(sdo::Step::Done(data)) => return Ok(data),
                Err(e) => {
                    if let sdo::SdoError::Protocol { code, .. } = &e {
                        if let Err(e) = self.shared.put(&abort(*code)).await {
                            tracing::debug!("SDO abort not sent: {e}");
                        }
                    }
                    return Err(e);
                }
            }
        }
    }

    /// Which bus this is, without keeping it open.
    pub fn id(&self) -> BusId {
        BusId(Arc::downgrade(&self.shared))
    }

    /// Nothing is sent from now on: what still holds a handle for a moment
    /// (a cyclic task) ends.
    pub fn close(&self) {
        let mut st = self.state();
        if st.dead.is_none() {
            st.dead = Some("closed".into());
        }
    }
}
