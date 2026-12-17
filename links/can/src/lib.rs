//! CAN connector (SocketCAN with CAN FD, or a cannelloni UDP bridge) on
//! the driver framework (ADR 0004, ADR 0063).
//!
//! Tree: `<conn>/<device>/[<folder>/…]<point>`. A connection is one bus
//! ([`Conn`]). A device is one message ([`Dev`]): a CAN identifier, or a
//! J1939 parameter group. A point is one signal of it ([`Point`], the DBC
//! layout of [`signal`]) or a view of the frame (raw bytes, count, rate,
//! age), or a part of a DM1/DM2 message.
//!
//! * **Nobody is asked.** The bus task ([`bus`]) keeps the last frame of
//!   every identifier, page of a multiplexed message and J1939 message; a
//!   poll of the framework reads those tables every [`TICK`] and never
//!   waits for the bus (`STALE_WHILE_WAITING = false`). A message with a
//!   `timeout_ms` that does not come within it is a silent device: its
//!   points go `uncertain/stale`, then `bad/comm_fail`.
//! * **Sending is off** unless the connection's `transmit` is on: then a
//!   `tx` message's signals take `~set` (the payload is kept by the link,
//!   the signal encoded into it, the frame sent; `cycle_ms` also sends it
//!   on its own). The value shown is the one the bus has (the kernel's
//!   echo of our frame, or the bridge's local copy), never optimistic.
//! * **J1939** ([`j1939`]): PGN devices, the transport protocol, the
//!   address claim, requests, DM1/DM2 and the "not available" values.
//! * **DBC** ([`dbc`]): `import_dbc` makes a connection of a database.

#![forbid(unsafe_code)]

pub mod bus;
pub mod canopen;
pub mod dbc;
pub mod frame;
pub mod import;
pub mod j1939;
pub mod signal;
#[cfg(feature = "sim")]
pub mod sim;

use bus::{Bus, BusCfg, BusId, BusState, J1939Cfg, PortCfg, SendError, Task};
use canopen::node::CanopenDev;
use canopen::{CoType, CobId};
use frame::{Frame, Key};
use j1939::{Dm, Lamp, LampState, Name};
use signal::{ByteOrder, Layout, Scale, ValueType};
use std::collections::{BTreeMap, BTreeSet};
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::Instant;
use wyrm_core::meta::{ActionResult, Writable};
use wyrm_core::{ActionMeta, NodeMeta, Perm, Status, TypeCode, Value};
use wyrm_link_sdk::driver::params::ParamSpec;
// Traits (type namespace) beside the derive macros of the same name.
use wyrm_link_sdk::driver::{
    branch, Converted, Driver, DriverError, FolderImport, Framework, Later, Level, ParamEnum,
    Params, PointId, Target,
};
use wyrm_link_sdk::{Args, LinkError, ParamEnum, Params};

/// The `can` link: the framework running [`CanDriver`].
pub type Can = Framework<CanDriver>;

/// How often the framework reads the tables of seen frames.
pub const TICK: Duration = Duration::from_millis(100);
/// How often a device asks whether the bus is still there.
const PING: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Filters {
    /// The kernel passes only the identifiers of the connection's devices.
    Auto,
    /// Every frame comes (`seen_ids` shows the whole bus).
    None,
}

/// One SocketCAN interface (Linux).
#[derive(Debug, Clone, PartialEq, Params)]
pub struct SocketCanParams {
    #[param(
        default = "can0",
        display = "Interface",
        desc = "set up by the system (bit rate, restart-ms); the link only opens it",
        dest
    )]
    pub interface: String,
    #[param(
        default = false,
        display = "CAN FD",
        desc = "take and send CAN FD frames"
    )]
    pub fd: bool,
    #[param(
        default = false,
        display = "Transmit",
        desc = "allow frames to be sent on this bus; off: the link only listens"
    )]
    pub transmit: bool,
    #[param(
        enum,
        default = "auto",
        display = "Filters",
        desc = "auto: the kernel passes only the devices' identifiers"
    )]
    pub filters: Filters,
    #[param(default = true, display = "Error frames")]
    pub error_frames: bool,
    #[param(default = false, display = "J1939")]
    pub j1939: bool,
    #[param(
        default = 254,
        min = 0,
        max = 254,
        display = "J1939 address",
        desc = "254: no address, listen only"
    )]
    pub address: u8,
    #[param(
        default = "",
        display = "J1939 NAME",
        placeholder = "A00000FF00000001",
        desc = "16 hex digits; needed with an address"
    )]
    pub name: String,
    #[param(default = 750, min = 100, max = 10000, display = "TP timeout (ms)")]
    pub tp_timeout_ms: u32,
    #[param(
        default = false,
        display = "CANopen",
        desc = "read heartbeats, emergencies and SDO answers of CANopen nodes"
    )]
    pub canopen: bool,
    #[param(
        default = 0,
        min = 0,
        max = 60_000,
        display = "SYNC every (ms)",
        desc = "CANopen: send SYNC this often (needs transmit); 0: never"
    )]
    pub sync_ms: u32,
    #[param(
        default = false,
        display = "Add CANopen nodes",
        desc = "a node heard (boot-up, heartbeat, emergency) is added as a device"
    )]
    pub add_nodes: bool,
    #[param(
        default = 127,
        min = 1,
        max = 127,
        display = "Nodes at most",
        desc = "nodes added by themselves at most"
    )]
    pub max_nodes: u32,
}

/// CAN frames in UDP datagrams (cannelloni), to a bridge on another host.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct UdpParams {
    #[param(default = "127.0.0.1", display = "Host", dest)]
    pub host: String,
    #[param(default = 20000, min = 1, display = "Port", dest)]
    pub port: u16,
    #[param(default = 20000, min = 0, display = "Listen port", desc = "0: any")]
    pub listen_port: u16,
    #[param(default = false, display = "CAN FD")]
    pub fd: bool,
    #[param(
        default = false,
        display = "Transmit",
        desc = "allow frames to be sent on this bus; off: the link only listens"
    )]
    pub transmit: bool,
    #[param(default = false, display = "J1939")]
    pub j1939: bool,
    #[param(
        default = 254,
        min = 0,
        max = 254,
        display = "J1939 address",
        desc = "254: no address, listen only"
    )]
    pub address: u8,
    #[param(
        default = "",
        display = "J1939 NAME",
        placeholder = "A00000FF00000001",
        desc = "16 hex digits; needed with an address"
    )]
    pub name: String,
    #[param(default = 750, min = 100, max = 10000, display = "TP timeout (ms)")]
    pub tp_timeout_ms: u32,
    #[param(
        default = false,
        display = "CANopen",
        desc = "read heartbeats, emergencies and SDO answers of CANopen nodes"
    )]
    pub canopen: bool,
    #[param(
        default = 0,
        min = 0,
        max = 60_000,
        display = "SYNC every (ms)",
        desc = "CANopen: send SYNC this often (needs transmit); 0: never"
    )]
    pub sync_ms: u32,
    #[param(
        default = false,
        display = "Add CANopen nodes",
        desc = "a node heard (boot-up, heartbeat, emergency) is added as a device"
    )]
    pub add_nodes: bool,
    #[param(
        default = 127,
        min = 1,
        max = 127,
        display = "Nodes at most",
        desc = "nodes added by themselves at most"
    )]
    pub max_nodes: u32,
}

/// The CANopen fields of a connection, checked.
fn canopen_of(
    canopen: bool,
    sync_ms: u32,
    add_nodes: bool,
    transmit: bool,
) -> wyrm_link_sdk::Result<()> {
    if !canopen && (sync_ms > 0 || add_nodes) {
        return Err(LinkError::invalid_parameter(
            "canopen: SYNC and added nodes need the CANopen layer",
        ));
    }
    if sync_ms > 0 && !transmit {
        return Err(LinkError::invalid_parameter(
            "sync_ms: SYNC is sent, so it needs transmit",
        ));
    }
    Ok(())
}

/// The J1939 fields of a connection, checked.
fn j1939_of(
    on: bool,
    address: u8,
    name: &str,
    tp_timeout_ms: u32,
    transmit: bool,
) -> wyrm_link_sdk::Result<Option<J1939Cfg>> {
    if !on {
        return Ok(None);
    }
    let name = match name.trim() {
        "" => None,
        text => Some(
            Name::parse(text).ok_or_else(|| LinkError::invalid_parameter("name: 16 hex digits"))?,
        ),
    };
    if address != j1939::NULL_ADDRESS && transmit && name.is_none() {
        return Err(LinkError::invalid_parameter(
            "name: a connection with a J1939 address claims it with its NAME",
        ));
    }
    Ok(Some(J1939Cfg {
        address,
        name,
        tp_timeout: Duration::from_millis(tp_timeout_ms.into()),
    }))
}

#[derive(Debug, Clone, PartialEq)]
pub struct SocketCanConn {
    pub p: SocketCanParams,
    j1939: Option<J1939Cfg>,
}

impl Params for SocketCanConn {
    fn schema() -> Vec<ParamSpec> {
        SocketCanParams::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let mut p = SocketCanParams::from_map(m)?;
        p.interface = p.interface.trim().to_owned();
        if p.interface.is_empty()
            || p.interface.len() > 15
            || !p
                .interface
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        {
            return Err(LinkError::invalid_parameter(
                "interface: a network interface name (can0, vcan0) of at most 15 characters",
            ));
        }
        let j1939 = j1939_of(p.j1939, p.address, &p.name, p.tp_timeout_ms, p.transmit)?;
        canopen_of(p.canopen, p.sync_ms, p.add_nodes, p.transmit)?;
        Ok(SocketCanConn { p, j1939 })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.p.to_map()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UdpConn {
    pub p: UdpParams,
    remote: SocketAddr,
    j1939: Option<J1939Cfg>,
}

impl Params for UdpConn {
    fn schema() -> Vec<ParamSpec> {
        UdpParams::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let mut p = UdpParams::from_map(m)?;
        p.host = p.host.trim().to_owned();
        let ip: IpAddr = p
            .host
            .parse()
            .map_err(|e| LinkError::invalid_parameter(format!("host: an IP address ({e})")))?;
        let j1939 = j1939_of(p.j1939, p.address, &p.name, p.tp_timeout_ms, p.transmit)?;
        canopen_of(p.canopen, p.sync_ms, p.add_nodes, p.transmit)?;
        Ok(UdpConn {
            remote: SocketAddr::new(ip, p.port),
            p,
            j1939,
        })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.p.to_map()
    }
}

/// A connection: one bus, of one of two kinds.
#[derive(Debug, Clone, PartialEq, Params)]
pub enum Conn {
    #[param(name = "socketcan", display = "SocketCAN interface")]
    SocketCan(SocketCanConn),
    #[param(name = "udp_bridge", display = "UDP bridge (cannelloni)")]
    Udp(UdpConn),
}

impl Conn {
    fn cfg(&self) -> BusCfg {
        match self {
            Conn::SocketCan(c) => BusCfg {
                port: PortCfg::SocketCan {
                    interface: c.p.interface.clone(),
                    error_frames: c.p.error_frames,
                },
                fd: c.p.fd,
                transmit: c.p.transmit,
                j1939: c.j1939.clone(),
                canopen: c.p.canopen,
            },
            Conn::Udp(c) => BusCfg {
                port: PortCfg::Udp {
                    remote: c.remote,
                    listen_port: c.p.listen_port,
                },
                fd: c.p.fd,
                transmit: c.p.transmit,
                j1939: c.j1939.clone(),
                canopen: c.p.canopen,
            },
        }
    }

    /// `(sync_ms, add_nodes, max_nodes)` of the CANopen layer.
    fn canopen(&self) -> (u32, bool, u32) {
        match self {
            Conn::SocketCan(c) => (c.p.sync_ms, c.p.add_nodes, c.p.max_nodes),
            Conn::Udp(c) => (c.p.sync_ms, c.p.add_nodes, c.p.max_nodes),
        }
    }

    fn filters(&self) -> bool {
        match self {
            Conn::SocketCan(c) => c.p.filters == Filters::Auto && c.j1939.is_none() && !c.p.canopen,
            Conn::Udp(_) => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Direction {
    /// Frames others send: the link listens.
    Rx,
    /// Frames the link sends (needs `transmit`).
    Tx,
}

/// A message by its CAN identifier.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct MessageParams {
    #[param(
        display = "Identifier",
        placeholder = "0x123",
        desc = "hex with 0x, or decimal"
    )]
    pub id: String,
    #[param(default = false, display = "Extended (29-bit)")]
    pub extended: bool,
    #[param(default = false, display = "CAN FD")]
    pub fd: bool,
    #[param(default = false, display = "Bit rate switch")]
    pub brs: bool,
    #[param(default = 8, min = 0, max = 64, display = "Length (bytes)")]
    pub length: u8,
    #[param(enum, default = "rx", display = "Direction")]
    pub direction: Direction,
    #[param(
        default = 0,
        min = 0,
        max = 3_600_000,
        display = "Timeout (ms)",
        desc = "no frame for this long: the message is silent; 0: never"
    )]
    pub timeout_ms: u32,
    #[param(
        default = 0,
        min = 0,
        max = 3_600_000,
        display = "Cycle (ms)",
        desc = "tx: send it this often; 0: only on a write"
    )]
    pub cycle_ms: u32,
    #[param(
        default = "",
        display = "Initial data",
        desc = "tx: the payload before any write, hex"
    )]
    pub initial: String,
    #[param(
        default = "",
        display = "Node",
        desc = "the sender in the DBC, for people"
    )]
    pub node: String,
    #[param(
        default = "",
        display = "Multiplexer",
        desc = "the id of the point that is the switch of a multiplexed message"
    )]
    pub mux_signal: String,
}

/// A J1939 parameter group.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct PgnParams {
    #[param(min = 0, max = 262_143, display = "PGN")]
    pub pgn: u32,
    #[param(
        default = 255,
        min = 0,
        max = 255,
        display = "Source",
        desc = "255: any source"
    )]
    pub source: u8,
    #[param(
        default = 255,
        min = 0,
        max = 255,
        display = "Destination",
        desc = "tx and requests of a PDU1 PGN; 255: global"
    )]
    pub destination: u8,
    #[param(default = 6, min = 0, max = 7, display = "Priority")]
    pub priority: u8,
    #[param(enum, default = "rx", display = "Direction")]
    pub direction: Direction,
    #[param(default = 8, min = 0, max = 1785, display = "Length (bytes)")]
    pub length: u16,
    #[param(default = 0, min = 0, max = 3_600_000, display = "Timeout (ms)")]
    pub timeout_ms: u32,
    #[param(default = 0, min = 0, max = 3_600_000, display = "Cycle (ms)")]
    pub cycle_ms: u32,
    #[param(
        default = 0,
        min = 0,
        max = 86_400,
        display = "Request every (s)",
        desc = "send a Request for the PGN this often; 0: never"
    )]
    pub request_s: u32,
    #[param(
        default = "",
        display = "Initial data",
        desc = "tx: the payload before any write, hex"
    )]
    pub initial: String,
    #[param(default = "", display = "Node")]
    pub node: String,
}

/// The parsed identifier of a message.
#[derive(Debug, Clone, PartialEq)]
pub struct MessageDev {
    pub p: MessageParams,
    pub key: Key,
    initial: Vec<u8>,
}

/// Parse `0x1F`, `1Fh` or `31`.
pub fn parse_id(text: &str) -> Option<u32> {
    let t = text.trim();
    if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        return u32::from_str_radix(h, 16).ok();
    }
    if let Some(h) = t.strip_suffix('h').or_else(|| t.strip_suffix('H')) {
        return u32::from_str_radix(h, 16).ok();
    }
    t.parse().ok()
}

fn initial_of(text: &str, length: usize) -> wyrm_link_sdk::Result<Vec<u8>> {
    let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let mut data = if t.is_empty() {
        Vec::new()
    } else {
        wyrm_core::hex::decode(&t)
            .ok_or_else(|| LinkError::invalid_parameter("initial: hex bytes"))?
    };
    if data.len() > length {
        return Err(LinkError::invalid_parameter(format!(
            "initial: {} bytes, the message has {length}",
            data.len()
        )));
    }
    data.resize(length, 0);
    Ok(data)
}

impl Params for MessageDev {
    fn schema() -> Vec<ParamSpec> {
        MessageParams::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let p = MessageParams::from_map(m)?;
        let id = parse_id(&p.id)
            .ok_or_else(|| LinkError::invalid_parameter("id: hex with 0x, or decimal"))?;
        let key = Key {
            id,
            extended: p.extended,
        };
        key.check()
            .map_err(|e| LinkError::invalid_parameter(format!("id: {e}")))?;
        let length = usize::from(p.length);
        if !frame::fd_len_ok(length) || (!p.fd && length > frame::CLASSIC_LEN) {
            return Err(LinkError::invalid_parameter(format!(
                "length: {length} is not a {} length",
                if p.fd { "CAN FD" } else { "CAN" }
            )));
        }
        let initial = initial_of(&p.initial, length)?;
        Ok(MessageDev { p, key, initial })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.p.to_map()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PgnDev {
    pub p: PgnParams,
    initial: Vec<u8>,
}

impl Params for PgnDev {
    fn schema() -> Vec<ParamSpec> {
        PgnParams::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let p = PgnParams::from_map(m)?;
        if p.source == j1939::NULL_ADDRESS {
            return Err(LinkError::invalid_parameter(
                "source: 254 is the null address; 255 for any source",
            ));
        }
        if p.direction == Direction::Tx
            && p.length > 8
            && j1939::is_pdu1(p.pgn)
            && p.destination != j1939::GLOBAL
        {
            return Err(LinkError::invalid_parameter(
                "destination: more than 8 bytes go by BAM to global (255) only",
            ));
        }
        let initial = initial_of(&p.initial, usize::from(p.length))?;
        Ok(PgnDev { p, initial })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.p.to_map()
    }
}

/// A device: a message by identifier, or a J1939 parameter group.
#[derive(Debug, Clone, PartialEq, Params)]
pub enum Dev {
    #[param(name = "message", display = "Message")]
    Message(MessageDev),
    #[param(name = "pgn", display = "J1939 PGN")]
    Pgn(PgnDev),
    #[param(name = "canopen_node", display = "CANopen node")]
    Canopen(CanopenDev),
}

impl Dev {
    fn direction(&self) -> Direction {
        match self {
            Dev::Message(d) => d.p.direction,
            Dev::Pgn(d) => d.p.direction,
            // its RPDOs are written point by point (`rpdo`)
            Dev::Canopen(_) => Direction::Rx,
        }
    }

    fn timeout(&self) -> Option<Duration> {
        let ms = match self {
            Dev::Message(d) => d.p.timeout_ms,
            Dev::Pgn(d) => d.p.timeout_ms,
            Dev::Canopen(_) => 0,
        };
        (ms > 0).then(|| Duration::from_millis(ms.into()))
    }

    fn cycle(&self) -> Option<Duration> {
        let ms = match self {
            Dev::Message(d) => d.p.cycle_ms,
            Dev::Pgn(d) => d.p.cycle_ms,
            Dev::Canopen(_) => 0,
        };
        (ms > 0 && self.direction() == Direction::Tx).then(|| Duration::from_millis(ms.into()))
    }

    fn initial(&self) -> &[u8] {
        match self {
            Dev::Message(d) => &d.initial,
            Dev::Pgn(d) => &d.initial,
            Dev::Canopen(_) => &[],
        }
    }

    fn tx_key(&self) -> TxKey {
        match self {
            Dev::Message(d) => TxKey::Raw(d.key),
            Dev::Pgn(d) => TxKey::Pgn(d.p.pgn, d.p.destination),
            // never sent whole: an RPDO's payload is keyed by its COB-ID
            Dev::Canopen(d) => TxKey::Raw(canopen::std_key(
                canopen::COB_SDO_RX + u32::from(d.p.node_id),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum View {
    /// A signal of the payload, as a DBC lays it out.
    Signal,
    /// The payload as hex.
    Raw,
    /// Frames seen.
    Count,
    /// Frames per second.
    Rate,
    /// Milliseconds since the last frame.
    AgeMs,
    /// A lamp of DM1/DM2 (`lamp`).
    DmLamp,
    /// Active (DM1) or previously active (DM2) trouble codes.
    DmCount,
    /// The trouble codes as text.
    DmFaults,
    /// CANopen: an object read (and written) by SDO (`index`, `subindex`,
    /// `data_type`), every `poll_s`.
    Sdo,
    /// CANopen: an object in a TPDO (`pdo`, `cob_id`, `start_bit`,
    /// `length`, `data_type`).
    Tpdo,
    /// CANopen: an object in an RPDO the link sends (writable).
    Rpdo,
    /// CANopen: the node's NMT state.
    NmtState,
    /// CANopen: the error code of the last emergency (0: none or reset).
    EmcyCode,
    /// CANopen: the error register of the last emergency.
    ErrorRegister,
    /// CANopen: the last emergency as text.
    Emcy,
    /// CANopen: emergencies received.
    EmcyCount,
    /// CANopen: boot-ups seen.
    BootCount,
}

impl View {
    /// A view of a CANopen node.
    fn canopen(self) -> bool {
        matches!(
            self,
            View::Sdo
                | View::Tpdo
                | View::Rpdo
                | View::NmtState
                | View::EmcyCode
                | View::ErrorRegister
                | View::Emcy
                | View::EmcyCount
                | View::BootCount
        )
    }
}

wyrm_core::name_enum! {
    /// The lamp of a `dm_lamp` point.
    pub enum LampParam as "lamp" {
        Mil => "mil",
        RedStop => "red_stop",
        AmberWarning => "amber_warning",
        Protect => "protect",
    }
}

/// The fields of a point.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct PointParams {
    #[param(enum, default = "signal", display = "View")]
    pub view: View,
    #[param(default = 0, min = 0, max = 14279, display = "Start bit")]
    pub start_bit: u16,
    #[param(default = 8, min = 1, max = 64, display = "Length (bits)")]
    pub length: u16,
    #[param(
        enum,
        default = "little",
        display = "Byte order",
        desc = "little: Intel (@1); big: Motorola (@0)"
    )]
    pub byte_order: ByteOrder,
    #[param(enum, default = "unsigned", display = "Value type")]
    pub value_type: ValueType,
    #[param(default = 1.0, display = "Factor")]
    pub factor: f64,
    #[param(default = 0.0, display = "Offset")]
    pub offset: f64,
    // Not `min`/`max`: the SDK would take those as the point's range and
    // refuse every write above 0 when they are equal (no range).
    #[param(
        name = "minimum",
        default = 0.0,
        display = "Minimum",
        desc = "minimum = maximum: no range"
    )]
    pub min: f64,
    #[param(name = "maximum", default = 0.0, display = "Maximum")]
    pub max: f64,
    #[param(default = "", display = "Unit")]
    pub unit: String,
    #[param(
        default = -1,
        min = -1,
        display = "Multiplexer value",
        desc = "the switch's value this signal belongs to; -1: every frame"
    )]
    pub mux_value: i64,
    #[param(
        default = "",
        display = "Value names",
        placeholder = "0=Off,1=On",
        desc = "the DBC value table: an enum point"
    )]
    pub values: String,
    #[param(default = false, display = "Writable", desc = "tx messages only")]
    pub writable: bool,
    #[param(
        default = false,
        display = "J1939 not available",
        desc = "all ones is 'not available', all ones minus one 'error'"
    )]
    pub j1939_na: bool,
    #[param(default = 0, min = 0, max = 524_287, display = "SPN")]
    pub spn: u32,
    #[param(
        default = "mil",
        display = "Lamp",
        desc = "dm_lamp: mil, red_stop, amber_warning or protect"
    )]
    pub lamp: String,
    #[param(
        default = "",
        display = "Index",
        placeholder = "0x6000",
        desc = "CANopen sdo: the object's index"
    )]
    pub index: String,
    #[param(default = 0, min = 0, max = 255, display = "Sub-index")]
    pub subindex: u8,
    #[param(
        enum,
        default = "u8",
        display = "Data type",
        desc = "CANopen: the object's type"
    )]
    pub data_type: CoType,
    #[param(
        default = 1,
        min = 1,
        max = 512,
        display = "PDO",
        desc = "CANopen tpdo/rpdo: its number"
    )]
    pub pdo: u16,
    #[param(
        default = "",
        display = "COB-ID",
        placeholder = "$NODEID+0x180",
        desc = "CANopen tpdo/rpdo; empty: the default of PDO 1-4"
    )]
    pub cob_id: String,
    #[param(
        default = 1.0,
        min = 0.05,
        max = 86_400.0,
        display = "Poll every (s)",
        desc = "CANopen sdo: how often it is read"
    )]
    pub poll_s: f64,
}

/// The CANopen part of a point, checked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoPoint {
    pub index: u16,
    pub sub: u8,
    pub ty: CoType,
    pub cob: Option<CobId>,
}

/// One point, checked: its layout, scale and value names.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub p: PointParams,
    layout: Layout,
    scale: Scale,
    /// Value names by raw value, for an enum point: indices `0..n`.
    names: Vec<(i64, String)>,
    lamp: Lamp,
    co: Option<CoPoint>,
}

fn value_names(text: &str) -> wyrm_link_sdk::Result<Vec<(i64, String)>> {
    let mut out: Vec<(i64, String)> = Vec::new();
    for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let Some((n, name)) = part.split_once('=') else {
            return Err(LinkError::invalid_parameter(format!(
                "values: {part:?} is not <number>=<name>"
            )));
        };
        let n: i64 = n.trim().parse().map_err(|e| {
            LinkError::invalid_parameter(format!("values: {n:?} is not a whole number ({e})"))
        })?;
        if out.iter().any(|(m, _)| *m == n) {
            return Err(LinkError::invalid_parameter(format!("values: {n} twice")));
        }
        out.push((n, name.trim().to_owned()));
    }
    out.sort_by_key(|(n, _)| *n);
    Ok(out)
}

impl Params for Point {
    fn schema() -> Vec<ParamSpec> {
        PointParams::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let p = PointParams::from_map(m)?;
        let layout = Layout {
            start: p.start_bit,
            len: p.length,
            order: p.byte_order,
        };
        if p.view == View::Signal {
            layout
                .check(p.value_type)
                .map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
            if !p.factor.is_finite() || p.factor == 0.0 || !p.offset.is_finite() {
                return Err(LinkError::invalid_parameter(
                    "factor: a finite number other than 0, offset finite",
                ));
            }
        }
        let (layout, value_type, co) = canopen::node::point_of(&p, layout)?;
        let names = value_names(&p.values)?;
        let lamp = match LampParam::from_name(p.lamp.trim()) {
            Some(LampParam::Mil) => Lamp::Mil,
            Some(LampParam::RedStop) => Lamp::RedStop,
            Some(LampParam::AmberWarning) => Lamp::AmberWarning,
            Some(LampParam::Protect) => Lamp::Protect,
            None => {
                return Err(LinkError::invalid_parameter(
                    "lamp: mil, red_stop, amber_warning or protect",
                ))
            }
        };
        Ok(Point {
            scale: Scale {
                ty: value_type,
                factor: p.factor,
                offset: p.offset,
            },
            layout,
            names,
            lamp,
            co,
            p,
        })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.p.to_map()
    }
}

impl Point {
    /// The value of the point in `data`.
    fn decode(&self, data: &[u8]) -> Result<Value, DriverError> {
        let raw = self
            .layout
            .extract(data)
            .map_err(|e| DriverError::Point(e.to_string()))?;
        if self.p.j1939_na {
            if let Some(why) = j1939::not_a_value(raw, self.layout.len) {
                return Err(DriverError::Point(why.into()));
            }
        }
        if !self.names.is_empty() {
            let n = match self.scale.ty {
                ValueType::Signed => signal::sign_extend(raw, self.layout.len),
                _ => i64::try_from(raw).unwrap_or(i64::MAX),
            };
            return match self.names.iter().position(|(m, _)| *m == n) {
                Some(i) => Ok(Value::UInt(u64::try_from(i).unwrap_or(0))),
                None => Err(DriverError::Point(format!("raw value {n} has no name"))),
            };
        }
        Ok(self.scale.decode(raw, self.layout.len))
    }

    /// The raw bits of `v`.
    fn encode(&self, v: &Value) -> Result<u64, DriverError> {
        if !self.names.is_empty() {
            let i = match v {
                Value::Str(s) => self.names.iter().position(|(_, n)| n == s),
                other => other
                    .to_int::<usize>()
                    .ok()
                    .filter(|i| *i < self.names.len()),
            };
            let Some((n, _)) = i.and_then(|i| self.names.get(i)) else {
                return Err(DriverError::Point("not one of the value names".into()));
            };
            let plain = Scale {
                ty: self.scale.ty,
                factor: 1.0,
                offset: 0.0,
            };
            return plain
                .encode(&Value::Int(*n), self.layout.len)
                .map_err(|e| DriverError::Point(e.to_string()));
        }
        if self.p.min < self.p.max {
            if let Some(x) = v.as_f64() {
                if x < self.p.min || x > self.p.max {
                    return Err(DriverError::Point(format!(
                        "{x} is out of [{}, {}]",
                        self.p.min, self.p.max
                    )));
                }
            }
        }
        self.scale
            .encode(v, self.layout.len)
            .map_err(|e| DriverError::Point(e.to_string()))
    }
}

/// The payload a tx device sends, by what it is sent to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TxKey {
    Raw(Key),
    Pgn(u32, u8),
}

type Payloads = Arc<Mutex<BTreeMap<TxKey, Vec<u8>>>>;

/// The tasks a plan started on a bus: they end with the plan, or with the
/// bus they run on. A plan outlives a reconnect, so it only names its bus:
/// a handle would keep the old port bound.
struct Running {
    bus: BusId,
    _tasks: Vec<Task>,
}

/// The points of one device and what it started.
pub struct Plan {
    points: Vec<(PointId, Point)>,
    running: Mutex<Option<Running>>,
    /// The layout of the multiplexer switch, when the device has one.
    mux: Option<Layout>,
    /// How long a poll may wait for SDO answers.
    budget: Duration,
}

/// The open bus as the driver holds it.
pub struct Transport {
    bus: Bus,
    opened: Instant,
    payloads: Payloads,
    filters: bool,
    /// The identifiers polled since the last filter update.
    keys: BTreeSet<Key>,
    filtered: Option<BTreeSet<Key>>,
    note: Option<String>,
    /// CANopen: the last NMT start the link sent to each node on its own.
    started: BTreeMap<u8, canopen::node::Started>,
    /// CANopen: nodes heard first, for a connection that adds them.
    arrivals: Option<tokio::sync::mpsc::Receiver<u8>>,
    _sync: Option<Task>,
}

fn send_error(e: SendError) -> DriverError {
    match e {
        SendError::Dead(why) => DriverError::Transport(why),
        SendError::BusOff | SendError::Io(_) | SendError::Claiming => {
            DriverError::Device(e.to_string())
        }
        e @ (SendError::Refused | SendError::NoAddress | SendError::Frame(_)) => {
            DriverError::Point(e.to_string())
        }
    }
}

fn action_error(e: SendError) -> LinkError {
    match e {
        SendError::Refused | SendError::NoAddress => {
            LinkError::new(Status::PermissionDenied, e.to_string())
        }
        SendError::Dead(m) => LinkError::new(Status::Disconnected, m),
        SendError::Claiming | SendError::BusOff => LinkError::new(Status::Busy, e.to_string()),
        SendError::Frame(_) => LinkError::invalid_parameter(e.to_string()),
        SendError::Io(m) => LinkError::internal(m),
    }
}

impl Drop for Transport {
    fn drop(&mut self) {
        self.bus.close();
    }
}

impl Transport {
    /// Send the payload of a tx device: `next`, which becomes the payload
    /// once it is sent (a refused write leaves the one before), or the one
    /// it has.
    async fn send_payload(
        bus: &Bus,
        dev: &Dev,
        payloads: &Payloads,
        next: Option<Vec<u8>>,
    ) -> Result<(), SendError> {
        // the payload is taken in turn: one that waited sends the newest
        let _turn = match dev {
            Dev::Pgn(d) if usize::from(d.p.length) > frame::CLASSIC_LEN => {
                Some(bus.bam_turn().await)
            }
            _ => None,
        };
        let data = next.clone().unwrap_or_else(|| payload(payloads, dev));
        Self::send_data(bus, dev, data).await?;
        if let Some(next) = next {
            let mut map = payloads.lock().unwrap_or_else(|p| p.into_inner());
            map.insert(dev.tx_key(), next);
        }
        Ok(())
    }

    /// The frame (or frames) a tx device sends with `data`.
    async fn send_data(bus: &Bus, dev: &Dev, data: Vec<u8>) -> Result<(), SendError> {
        match dev {
            Dev::Message(d) => {
                let f = Frame::data(d.key, d.p.fd, d.p.brs, data)?;
                bus.send(&f).await
            }
            Dev::Pgn(d) => {
                bus.send_j1939(d.p.pgn, d.p.priority, d.p.destination, &data)
                    .await
            }
            Dev::Canopen(_) => Err(SendError::Refused),
        }
    }
}

/// Start what a device runs on its own: the cycle of a tx message and the
/// requests of a PGN.
fn start_tasks(t: &Transport, dev: &Dev) -> Vec<Task> {
    if let Dev::Canopen(d) = dev {
        return canopen::node::start_tasks(&t.bus, d);
    }
    let mut tasks = Vec::new();
    if let Some(period) = dev.cycle() {
        let payloads = Arc::clone(&t.payloads);
        let dev = dev.clone();
        tasks.push(t.bus.every(period, move |bus| {
            let payloads = Arc::clone(&payloads);
            let dev = dev.clone();
            async move {
                if let Err(e) = Transport::send_payload(&bus, &dev, &payloads, None).await {
                    tracing::debug!("cyclic frame not sent: {e}");
                }
            }
        }));
    }
    if let Dev::Pgn(d) = dev {
        if d.p.request_s > 0 && d.p.direction == Direction::Rx {
            let (pgn, to) = (d.p.pgn, d.p.source);
            tasks.push(t.bus.every(
                Duration::from_secs(d.p.request_s.into()),
                move |bus| async move {
                    if let Err(e) = bus.request(pgn, to).await {
                        tracing::debug!("J1939 request not sent: {e}");
                    }
                },
            ));
        }
    }
    tasks
}

/// The payload a tx device sends now.
fn payload(payloads: &Payloads, dev: &Dev) -> Vec<u8> {
    let map = payloads.lock().unwrap_or_else(|p| p.into_inner());
    map.get(&dev.tx_key())
        .cloned()
        .unwrap_or_else(|| dev.initial().to_vec())
}

/// The last data of a device and when it came.
fn last_of(
    state: &bus::State,
    dev: &Dev,
    page: Option<u64>,
) -> Option<(Vec<u8>, Instant, f64, u64)> {
    let seen = match dev {
        Dev::Message(d) => match page {
            Some(p) => state.pages.get(&(d.key, p)),
            None => state.frames.get(&d.key),
        },
        Dev::Pgn(d) => state.pgn(d.p.pgn, d.p.source),
        Dev::Canopen(_) => None,
    }?;
    Some((seen.data.clone(), seen.at, seen.rate(), seen.count))
}

fn view_value(
    p: &Point,
    data: &[u8],
    at: Instant,
    rate: f64,
    count: u64,
    now: Instant,
) -> Result<Value, DriverError> {
    match p.p.view {
        View::Signal => p.decode(data),
        View::Raw => Ok(Value::Str(wyrm_core::hex::encode_upper(data))),
        View::Count => Ok(Value::UInt(count)),
        View::Rate => Ok(Value::Float((rate * 100.0).round() / 100.0)),
        View::AgeMs => Ok(Value::UInt(
            u64::try_from(now.duration_since(at).as_millis()).unwrap_or(u64::MAX),
        )),
        View::DmLamp | View::DmCount | View::DmFaults => {
            let dm = Dm::parse(data)
                .ok_or_else(|| DriverError::Point("not a DM1/DM2 payload".into()))?;
            Ok(match p.p.view {
                View::DmLamp => Value::UInt(dm.lamp(p.lamp).index()),
                View::DmCount => Value::UInt(u64::try_from(dm.codes.len()).unwrap_or(0)),
                _ => Value::Str(dm.text()),
            })
        }
        View::Sdo
        | View::Tpdo
        | View::Rpdo
        | View::NmtState
        | View::EmcyCode
        | View::ErrorRegister
        | View::Emcy
        | View::EmcyCount
        | View::BootCount => Err(DriverError::Point(
            "a CANopen view: the device must be a canopen_node".into(),
        )),
    }
}

/// `recent_frames`.
#[derive(Args)]
struct RecentFrames {
    #[param(display = "Frames at most", default = 100, min = 1, max = 1000)]
    max: u64,
    #[param(display = "Identifier", default = String::new(), desc = "only this identifier; empty: all")]
    id: String,
}

/// `seen_ids`.
#[derive(Args)]
struct SeenIds {
    #[param(display = "Rows at most", default = 1000, min = 1, max = 10_000)]
    max: u64,
}

/// `send_frame`.
#[derive(Args)]
struct SendFrame {
    #[param(display = "Identifier", placeholder = "0x123")]
    id: String,
    #[param(display = "Extended (29-bit)", default = false)]
    extended: bool,
    #[param(display = "Data (hex)", default = String::new(), placeholder = "0102AABB")]
    data: String,
    #[param(display = "CAN FD", default = false)]
    fd: bool,
    #[param(display = "Bit rate switch", default = false)]
    brs: bool,
}

/// `create_raw_points`.
#[derive(Args)]
struct CreateRaw {
    #[param(display = "Folder", default = String::from("frame"))]
    folder: String,
}

fn row<const N: usize>(fields: [(&'static str, Value); N]) -> Value {
    Value::Map(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

/// A table value of `rows`, its columns those of `blank` (and `more`).
fn table<const N: usize>(
    blank: &[(&'static str, Value); N],
    more: &[&'static str],
    rows: Vec<Value>,
) -> Value {
    let columns = blank
        .iter()
        .map(|(k, _)| *k)
        .chain(more.iter().copied())
        .map(|c| Value::Str(c.to_owned()))
        .collect();
    Value::Map(BTreeMap::from([
        ("columns".to_owned(), Value::Array(columns)),
        ("rows".to_owned(), Value::Array(rows)),
    ]))
}

fn frame_cells(l: &bus::Logged) -> [(&'static str, Value); 7] {
    [
        ("time", Value::UInt(l.time_us)),
        ("sent", Value::Bool(l.sent)),
        ("id", Value::Str(l.frame.key.to_string())),
        ("extended", Value::Bool(l.frame.key.extended)),
        ("fd", Value::Bool(l.frame.fd)),
        ("rtr", Value::Bool(l.frame.rtr)),
        (
            "data",
            Value::Str(wyrm_core::hex::encode_upper(&l.frame.data)),
        ),
    ]
}

fn blank_frame() -> Frame {
    Frame {
        key: Key {
            id: 0,
            extended: false,
        },
        rtr: false,
        fd: false,
        brs: false,
        esi: false,
        data: Vec::new(),
    }
}

fn recent_frames(t: &Transport, a: &RecentFrames) -> Result<Value, LinkError> {
    let only = match a.id.trim() {
        "" => None,
        text => Some(
            parse_id(text)
                .ok_or_else(|| LinkError::invalid_parameter("id: hex with 0x, or decimal"))?,
        ),
    };
    let max = usize::try_from(a.max).unwrap_or(bus::RING);
    let rows = t
        .bus
        .recent(bus::RING)
        .into_iter()
        .filter(|l| only.is_none_or(|id| l.frame.key.id == id))
        .collect::<Vec<_>>();
    let skip = rows.len().saturating_sub(max);
    let rows = rows
        .iter()
        .skip(skip)
        .map(|l| row(frame_cells(l)))
        .collect();
    let blank = bus::Logged {
        time_us: 0,
        sent: false,
        frame: blank_frame(),
    };
    Ok(table(&frame_cells(&blank), &[], rows))
}

fn seen_cells(k: &Key, s: &bus::Seen, now: Instant) -> [(&'static str, Value); 8] {
    [
        ("id", Value::Str(k.to_string())),
        ("extended", Value::Bool(k.extended)),
        ("fd", Value::Bool(s.fd)),
        (
            "length",
            Value::UInt(u64::try_from(s.data.len()).unwrap_or(0)),
        ),
        ("count", Value::UInt(s.count)),
        (
            "rate_per_s",
            Value::Float((s.rate() * 100.0).round() / 100.0),
        ),
        (
            "age_ms",
            Value::UInt(u64::try_from(now.duration_since(s.at).as_millis()).unwrap_or(u64::MAX)),
        ),
        (
            "last_data",
            Value::Str(wyrm_core::hex::encode_upper(&s.data)),
        ),
    ]
}

fn j1939_cells(id: &j1939::J1939Id) -> [(&'static str, Value); 4] {
    [
        ("pgn", Value::UInt(id.pgn.into())),
        ("source", Value::UInt(id.source.into())),
        ("destination", Value::UInt(id.destination.into())),
        ("priority", Value::UInt(id.priority.into())),
    ]
}

fn seen_ids(t: &Transport, a: &SeenIds) -> Value {
    let now = Instant::now();
    let j1939 = t.bus.cfg().j1939.is_some();
    let st = t.bus.state();
    let max = usize::try_from(a.max).unwrap_or(usize::MAX);
    let rows = st
        .frames
        .iter()
        .take(max)
        .map(|(k, s)| {
            let mut m: BTreeMap<String, Value> = seen_cells(k, s, now)
                .into_iter()
                .map(|(c, v)| (c.to_owned(), v))
                .collect();
            if j1939 && k.extended {
                let id = j1939::J1939Id::parse(k.id);
                m.extend(j1939_cells(&id).into_iter().map(|(c, v)| (c.to_owned(), v)));
            }
            Value::Map(m)
        })
        .collect();
    let blank_key = Key {
        id: 0,
        extended: false,
    };
    let more: Vec<&'static str> = if j1939 {
        j1939_cells(&j1939::J1939Id::parse(0))
            .iter()
            .map(|(c, _)| *c)
            .collect()
    } else {
        Vec::new()
    };
    let blank = bus::Seen::blank();
    table(&seen_cells(&blank_key, &blank, now), &more, rows)
}

fn bus_info(t: &Transport) -> Value {
    let (sessions, tp_dropped) = t.bus.tp_sessions();
    let address = t.bus.address();
    let st = t.bus.state();
    row([
        ("bus_state", Value::Str(st.bus.name().to_owned())),
        ("rx_frames", Value::UInt(st.rx)),
        ("tx_frames", Value::UInt(st.tx)),
        ("tx_errors", Value::UInt(st.tx_errors.into())),
        ("rx_errors", Value::UInt(st.rx_errors.into())),
        ("bus_off_count", Value::UInt(st.bus_off)),
        (
            "identifiers",
            Value::UInt(u64::try_from(st.frames.len()).unwrap_or(0)),
        ),
        ("identifiers_dropped", Value::UInt(st.dropped)),
        (
            "tp_sessions",
            Value::UInt(u64::try_from(sessions).unwrap_or(0)),
        ),
        ("tp_dropped", Value::UInt(tp_dropped)),
        (
            "j1939_address",
            address.map_or(Value::Null, |a| Value::UInt(a.into())),
        ),
    ])
}

async fn send_frame(t: &Transport, a: SendFrame) -> Result<Value, LinkError> {
    let id = parse_id(&a.id)
        .ok_or_else(|| LinkError::invalid_parameter("id: hex with 0x, or decimal"))?;
    let text: String = a.data.chars().filter(|c| !c.is_whitespace()).collect();
    let data = wyrm_core::hex::decode(&text)
        .ok_or_else(|| LinkError::invalid_parameter("data: hex bytes"))?;
    let f = Frame::data(
        Key {
            id,
            extended: a.extended,
        },
        a.fd,
        a.brs,
        data,
    )
    .map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
    t.bus.send(&f).await.map_err(action_error)?;
    Ok(row([
        ("id", Value::Str(f.key.to_string())),
        ("data", Value::Str(wyrm_core::hex::encode_upper(&f.data))),
    ]))
}

fn faults(t: &Transport, dev: &Dev) -> Result<Value, LinkError> {
    let Dev::Pgn(d) = dev else {
        return Err(LinkError::not_supported("faults: a J1939 PGN device only"));
    };
    if d.p.pgn != j1939::PGN_DM1 && d.p.pgn != j1939::PGN_DM2 {
        return Err(LinkError::not_supported(
            "faults: PGN 65226 (DM1) or 65227 (DM2) only",
        ));
    }
    let st = t.bus.state();
    let Some(seen) = st.pgn(d.p.pgn, d.p.source) else {
        return Err(LinkError::new(Status::NotFound, "no DM message seen yet"));
    };
    let dm = Dm::parse(&seen.data)
        .ok_or_else(|| LinkError::new(Status::InvalidMessage, "not a DM payload"))?;
    let lamps = [Lamp::Mil, Lamp::RedStop, Lamp::AmberWarning, Lamp::Protect]
        .into_iter()
        .map(|l| {
            (
                l.name().to_owned(),
                Value::Str(dm.lamp(l).name().to_owned()),
            )
        })
        .collect();
    Ok(row([
        ("source", Value::UInt(seen.source.into())),
        ("lamps", Value::Map(lamps)),
        (
            "faults",
            table(
                &Dm::cells(
                    &j1939::Dtc {
                        spn: 0,
                        fmi: 0,
                        oc: 0,
                    },
                    &BTreeMap::new(),
                ),
                &[],
                dm.codes
                    .iter()
                    .map(|c| row(Dm::cells(c, &BTreeMap::new())))
                    .collect(),
            ),
        ),
    ]))
}

/// `create_raw_points`: points that show the frame (raw, count, rate, age).
fn create_raw(a: CreateRaw) -> Result<FolderImport, LinkError> {
    wyrm_core::keyspace::validate_segment(&a.folder)
        .map_err(|e| LinkError::invalid_parameter(format!("folder: {e}")))?;
    let point = |id: &str, view: View| branch::Node {
        level: branch::Level::Point,
        name: id.to_owned(),
        params: BTreeMap::from([("view".to_owned(), Value::Str(view.name().to_owned()))]),
        enabled: true,
        children: Vec::new(),
    };
    Ok(FolderImport {
        folder: branch::Node {
            level: branch::Level::Folder,
            name: a.folder,
            params: BTreeMap::new(),
            enabled: true,
            children: vec![
                point("raw", View::Raw),
                point("count", View::Count),
                point("rate", View::Rate),
                point("age_ms", View::AgeMs),
            ],
        },
        overwrite: false,
        merge: true,
        report: BTreeMap::new(),
    })
}

wyrm_core::name_enum! {
    /// The device actions whose answer is a folder of points.
    pub enum FolderAction as "folder action" {
        CreateRawPoints => "create_raw_points",
        ReadPdoMapping => "read_pdo_mapping",
        ImportEds => "import_eds",
    }
}

pub struct CanDriver;

impl Driver for CanDriver {
    const NAME: &'static str = "can";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    type Conn = Conn;
    type Dev = Dev;
    type Point = Point;
    type Transport = Transport;
    type Plan = Plan;

    const FOLDERS: bool = true;
    /// A poll reads what the bus task received: one that waits behind a
    /// write loses nothing.
    const STALE_WHILE_WAITING: bool = false;

    async fn open(conn: &Conn) -> Result<Transport, DriverError> {
        let cfg = conn.cfg();
        let note = match &cfg.port {
            PortCfg::Udp { remote, .. } if !remote.ip().is_loopback() => Some(
                "cannelloni over UDP has no authentication or encryption: keep it on a trusted network"
                    .to_owned(),
            ),
            _ => None,
        };
        let bus = Bus::open(cfg)
            .await
            .map_err(|e| DriverError::Transport(e.to_string()))?;
        let (sync_ms, add_nodes, _) = conn.canopen();
        let arrivals = add_nodes.then(|| bus.arrivals());
        let sync = (sync_ms > 0).then(|| {
            bus.every(Duration::from_millis(sync_ms.into()), |bus| async move {
                let f = canopen::plain(canopen::COB_SYNC, Vec::new());
                if let Err(e) = bus.send(&f).await {
                    tracing::debug!("SYNC not sent: {e}");
                }
            })
        });
        Ok(Transport {
            bus,
            opened: Instant::now(),
            payloads: Arc::new(Mutex::new(BTreeMap::new())),
            filters: conn.filters(),
            keys: BTreeSet::new(),
            filtered: None,
            note,
            started: BTreeMap::new(),
            arrivals,
            _sync: sync,
        })
    }

    async fn ping(t: &mut Transport, _dev: &Dev) -> Result<(), DriverError> {
        if let Some(why) = t.bus.dead() {
            return Err(DriverError::Transport(why));
        }
        if t.bus.state().bus == BusState::BusOff {
            return Err(DriverError::Device("bus off".into()));
        }
        Ok(())
    }

    fn plan(dev: &Dev, points: &[(PointId, Point)]) -> Plan {
        let mux = match dev {
            Dev::Message(d) if !d.p.mux_signal.is_empty() => points
                .iter()
                .find(|(id, _)| *id == d.p.mux_signal)
                .map(|(_, p)| p.layout),
            _ => None,
        };
        Plan {
            points: points.to_vec(),
            running: Mutex::new(None),
            mux,
            budget: canopen::node::poll_budget(dev, points),
        }
    }

    async fn poll(
        t: &mut Transport,
        dev: &Dev,
        plan: &Plan,
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        if let Some(why) = t.bus.dead() {
            let broken = DriverError::Transport(why);
            return plan
                .points
                .iter()
                .map(|(id, _)| (id.clone(), Err(broken.clone())))
                .collect();
        }
        {
            let mut running = plan.running.lock().unwrap_or_else(|p| p.into_inner());
            if running.as_ref().is_none_or(|r| !r.bus.is(&t.bus)) {
                *running = Some(Running {
                    bus: t.bus.id(),
                    _tasks: start_tasks(t, dev),
                });
            }
        }
        if let Dev::Canopen(d) = dev {
            canopen::node::size_rpdos(t, d, plan);
            return canopen::node::poll(t, d, plan).await;
        }
        if let (Dev::Message(d), Some(layout)) = (dev, plan.mux) {
            t.bus.watch_mux(d.key, layout);
        }
        if let Dev::Message(d) = dev {
            if t.filters && t.keys.insert(d.key) {
                // the filter list grows as devices are polled
                if t.filtered.as_ref() != Some(&t.keys) {
                    t.bus.set_filters(Some(&t.keys));
                    t.filtered = Some(t.keys.clone());
                }
            }
        }
        let now = Instant::now();
        let st = t.bus.state();
        if st.bus == BusState::BusOff {
            return plan
                .points
                .iter()
                .map(|(id, _)| (id.clone(), Err(DriverError::Device("bus off".into()))))
                .collect();
        }
        let whole = last_of(&st, dev, None);
        let timeout = dev.timeout().filter(|_| dev.direction() == Direction::Rx);
        let silent = |at: Instant| timeout.is_some_and(|to| now.duration_since(at) > to);
        if let Some(to) = timeout {
            let since = whole.as_ref().map_or(t.opened, |w| w.1);
            if now.duration_since(since) > to {
                return plan
                    .points
                    .iter()
                    .map(|(id, _)| {
                        (
                            id.clone(),
                            Err(DriverError::Device(format!(
                                "no frame for {} ms",
                                now.duration_since(since).as_millis()
                            ))),
                        )
                    })
                    .collect();
            }
        }
        let mut out = Vec::new();
        for (id, p) in &plan.points {
            let page = u64::try_from(p.p.mux_value)
                .ok()
                .filter(|_| plan.mux.is_some());
            let got = match page {
                Some(pg) => last_of(&st, dev, Some(pg)),
                None => whole.clone(),
            };
            let Some((data, at, rate, count)) = got else {
                continue;
            };
            if page.is_some() && silent(at) {
                out.push((
                    id.clone(),
                    Err(DriverError::Device("no frame of this page".into())),
                ));
                continue;
            }
            out.push((id.clone(), view_value(p, &data, at, rate, count, now)));
        }
        out
    }

    async fn write(
        t: &mut Transport,
        dev: &Dev,
        _id: &str,
        p: &Point,
        v: &Value,
    ) -> Result<(), DriverError> {
        if let Dev::Canopen(d) = dev {
            return canopen::node::write(t, d, p, v).await;
        }
        if !p.p.writable || p.p.view != View::Signal {
            return Err(DriverError::Point("point is read-only".into()));
        }
        if dev.direction() != Direction::Tx {
            return Err(DriverError::Point(
                "a signal of an rx message: the link does not send it".into(),
            ));
        }
        let raw = p.encode(v)?;
        let mut next = payload(&t.payloads, dev);
        p.layout
            .insert(&mut next, raw)
            .map_err(|e| DriverError::Point(e.to_string()))?;
        Transport::send_payload(&t.bus, dev, &t.payloads, Some(next))
            .await
            .map_err(send_error)
    }

    fn point_meta(p: &Point) -> NodeMeta {
        let decoded = matches!(p.p.view, View::Signal | View::Sdo | View::Tpdo | View::Rpdo);
        let text =
            p.co.is_some_and(|c| matches!(c.ty, CoType::VisibleString | CoType::OctetString));
        let ty = match p.p.view {
            _ if decoded && text && p.p.view == View::Sdo => TypeCode::String,
            _ if decoded && !p.names.is_empty() => TypeCode::Enum,
            _ if decoded => match p.scale.ty {
                ValueType::Bool => TypeCode::Bool,
                _ => TypeCode::Number,
            },
            View::Raw | View::DmFaults | View::Emcy => TypeCode::String,
            View::DmLamp | View::NmtState => TypeCode::Enum,
            _ => TypeCode::Number,
        };
        let mut m = NodeMeta::leaf(ty);
        if ty == TypeCode::Enum && decoded {
            m = m.enum_values(p.names.iter().map(|(_, n)| n.as_str()));
        }
        if p.p.view == View::DmLamp {
            m = m.enum_values(LampState::NAMES.iter().copied());
        }
        if p.p.view == View::NmtState {
            m = m.enum_values(canopen::NmtState::NAMES.iter().copied());
        }
        let unit = match p.p.view {
            _ if decoded => p.p.unit.as_str(),
            View::Rate => "1/s",
            View::AgeMs => "ms",
            _ => "",
        };
        if !unit.is_empty() {
            m = m.unit(unit);
        }
        let writable = p.p.writable && matches!(p.p.view, View::Signal | View::Sdo | View::Rpdo);
        m.writable(if writable {
            Writable::Write
        } else {
            Writable::Never
        })
    }

    fn poll_period(p: &Point) -> Duration {
        if p.p.view == View::Sdo {
            Duration::from_secs_f64(p.p.poll_s.max(0.05))
        } else {
            TICK
        }
    }

    fn poll_timeout(conn: &Conn, plan: &Plan) -> Duration {
        Self::io_timeout(conn) + plan.budget
    }

    fn ping_period(_dev: &Dev) -> Option<Duration> {
        Some(PING)
    }

    fn io_timeout(_conn: &Conn) -> Duration {
        Duration::from_secs(3)
    }

    /// A BAM of 255 packets takes 12.75 s, and it may wait for another one.
    fn write_timeout(_conn: &Conn, _p: &Point) -> Duration {
        Duration::from_secs(29)
    }

    fn actions(level: Level, kind: &str) -> Vec<(&'static str, ActionMeta)> {
        let map = ActionResult::Type(TypeCode::Map);
        match level {
            Level::Connection => vec![
                (
                    "bus_info",
                    <()>::action()
                        .level(Perm::Read)
                        .display("Bus info")
                        .result(map.clone()),
                ),
                (
                    "seen_ids",
                    // every identifier of the bus
                    SeenIds::action()
                        .level(Perm::Config)
                        .display("Seen identifiers")
                        .result(map.clone()),
                ),
                (
                    "recent_frames",
                    RecentFrames::action()
                        .level(Perm::Config)
                        .display("Recent frames")
                        .result(map.clone()),
                ),
                (
                    "send_frame",
                    // any identifier, past every device
                    SendFrame::action()
                        .level(Perm::Config)
                        .display("Send frame")
                        .result(map),
                ),
            ]
            .into_iter()
            .chain(canopen::node::conn_actions())
            .collect(),
            Level::Device if kind == "canopen_node" => canopen::node::node_actions(),
            Level::Device => {
                let mut v = vec![(
                    "create_raw_points",
                    CreateRaw::action()
                        .level(Perm::Config)
                        .display("Create raw points")
                        .result(map.clone()),
                )];
                if kind == "pgn" {
                    v.push((
                        "request",
                        <()>::action()
                            .level(Perm::Write)
                            .display("Request now")
                            .result(map.clone()),
                    ));
                    v.push((
                        "faults",
                        <()>::action()
                            .level(Perm::Read)
                            .display("Trouble codes")
                            .result(map),
                    ));
                }
                v
            }
        }
    }

    fn reads_folder(action: &str) -> bool {
        FolderAction::from_name(action).is_some()
    }

    fn convert_folder(action: &str, args: &Value) -> Result<FolderImport, LinkError> {
        match action {
            "create_raw_points" => create_raw(CreateRaw::decode(args.clone())?),
            "read_pdo_mapping" => {
                canopen::node::convert_mapping(canopen::node::MappingAnswer::decode(args.clone())?)
            }
            "import_eds" => {
                canopen::node::import_eds(canopen::node::ImportEds::decode(args.clone())?)
            }
            _ => Err(LinkError::not_supported(format!("action {action}"))),
        }
    }

    async fn invoke(
        t: &mut Transport,
        _conn: &Conn,
        target: Target<'_, Self>,
        action: &str,
        args: &Value,
    ) -> Result<Value, LinkError> {
        if let Some(why) = t.bus.dead() {
            return Err(LinkError::new(Status::Disconnected, why));
        }
        let args = args.clone();
        match (target, action) {
            (Target::Connection, "bus_info") => {
                <()>::decode(args)?;
                Ok(bus_info(t))
            }
            (Target::Connection, "seen_ids") => Ok(seen_ids(t, &SeenIds::decode(args)?)),
            (Target::Connection, "recent_frames") => recent_frames(t, &RecentFrames::decode(args)?),
            (Target::Connection, "send_frame") => send_frame(t, SendFrame::decode(args)?).await,
            (Target::Device { .. }, "create_raw_points") => {
                let a = CreateRaw::decode(args)?;
                Ok(row([("folder", Value::Str(a.folder))]))
            }
            (Target::Device { dev, .. }, "request") => {
                <()>::decode(args)?;
                let Dev::Pgn(d) = dev else {
                    return Err(LinkError::not_supported("request: a J1939 PGN device only"));
                };
                t.bus
                    .request(d.p.pgn, d.p.source)
                    .await
                    .map_err(action_error)?;
                Ok(row([("pgn", Value::UInt(d.p.pgn.into()))]))
            }
            (Target::Device { dev, .. }, "faults") => {
                <()>::decode(args)?;
                faults(t, dev)
            }
            (Target::Connection, a) if canopen::node::is_conn_action(a) => {
                if !t.bus.cfg().canopen {
                    return Err(LinkError::not_supported("the connection's CANopen is off"));
                }
                match a {
                    "canopen_nodes" => {
                        <()>::decode(args)?;
                        Ok(canopen::node::nodes(t))
                    }
                    "nmt_all" => canopen::node::nmt(t, 0, canopen::node::Nmt::decode(args)?).await,
                    // `scan_nodes`: `invoke_later`
                    _ => Err(LinkError::not_supported(format!("action {action}"))),
                }
            }
            (
                Target::Device {
                    dev: Dev::Canopen(d),
                    ..
                },
                a,
            ) => {
                if !t.bus.cfg().canopen {
                    return Err(LinkError::not_supported("the connection's CANopen is off"));
                }
                match a {
                    "nmt" => {
                        canopen::node::nmt(t, d.p.node_id, canopen::node::Nmt::decode(args)?).await
                    }
                    "emergencies" => {
                        <()>::decode(args)?;
                        Ok(canopen::node::emergencies(t, d))
                    }
                    // `sdo_read`, `sdo_write`, `read_pdo_mapping`: `invoke_later`
                    // the file is read by `convert_folder`, on the link task
                    "import_eds" => Ok(args),
                    _ => Err(LinkError::not_supported(format!("action {action}"))),
                }
            }
            _ => Err(LinkError::not_supported(format!("action {action}"))),
        }
    }

    /// The SDO actions: answered off the owner task, so polls and writes
    /// go on (each transfer takes its turn with the polls of its node).
    fn invoke_later(
        t: &mut Transport,
        _conn: &Conn,
        target: Target<'_, Self>,
        action: &str,
        args: &Value,
    ) -> Option<Later> {
        let node = match (target, action) {
            (Target::Connection, "scan_nodes") => None,
            (
                Target::Device {
                    dev: Dev::Canopen(d),
                    ..
                },
                "sdo_read" | "sdo_write" | "read_pdo_mapping",
            ) => Some(d.clone()),
            _ => return None,
        };
        let bus = t.bus.clone();
        let action = action.to_owned();
        let args = args.clone();
        Some(Box::pin(async move {
            if let Some(why) = bus.dead() {
                return Err(LinkError::new(Status::Disconnected, why));
            }
            if !bus.cfg().canopen {
                return Err(LinkError::not_supported("the connection's CANopen is off"));
            }
            match node {
                None => canopen::node::scan(bus, canopen::node::ScanNodes::decode(args)?).await,
                Some(d) => match action.as_str() {
                    "sdo_read" => {
                        canopen::node::sdo_read(bus, d, canopen::node::SdoRead::decode(args)?).await
                    }
                    "sdo_write" => {
                        canopen::node::sdo_write(bus, d, canopen::node::SdoWrite::decode(args)?)
                            .await
                    }
                    _ => {
                        let a = canopen::node::ReadMapping::decode(args)?;
                        canopen::node::read_mapping(bus, d, a).await
                    }
                },
            }
        }))
    }

    fn root_imports() -> Vec<(&'static str, ActionMeta)> {
        vec![(
            "import_dbc",
            import::ImportDbc::action()
                .level(Perm::Config)
                .display("Import DBC")
                .result(ActionResult::Type(TypeCode::Map)),
        )]
    }

    fn convert(action: &str, args: &Value) -> Result<Converted, LinkError> {
        match action {
            "import_dbc" => import::convert(import::ImportDbc::decode(args.clone())?),
            _ => Err(LinkError::not_supported(format!("action {action}"))),
        }
    }

    fn status_note(t: &Transport) -> Option<String> {
        t.note.clone()
    }

    fn listens(conn: &Conn) -> bool {
        conn.canopen().1
    }

    async fn arrivals(
        t: &mut Transport,
    ) -> Result<wyrm_link_sdk::driver::Arrival<Dev>, DriverError> {
        match t.arrivals.as_mut() {
            Some(rx) => match rx.recv().await {
                Some(n) => canopen::node::arrival(n),
                None => Err(DriverError::Transport("the bus stopped".into())),
            },
            None => std::future::pending().await,
        }
    }

    fn max_devices(conn: &Conn) -> usize {
        usize::try_from(conn.canopen().2).unwrap_or(127)
    }
}
