//! CANopen (CiA 301) on the frames of a connection: the predefined
//! connection set, NMT, heartbeat and node guarding, emergency messages,
//! the data types of the object dictionary and the COB-ID of a PDO.
//! Pure: no I/O, no clock. The SDO client is [`sdo`], the EDS/DCF reader
//! [`eds`], the driver's part [`node`] (ADR 0072).

pub mod eds;
pub mod node;
pub mod sdo;

use crate::frame::{Frame, Key};
use crate::signal::ValueType;
use std::fmt;
use wyrm_link_sdk::ParamEnum;

/// Highest node id.
pub const MAX_NODE: u8 = 127;
/// COB-ID of NMT commands (from the master to every node).
pub const COB_NMT: u32 = 0x000;
/// COB-ID of SYNC.
pub const COB_SYNC: u32 = 0x080;
/// Base of a node's emergency COB-ID (`0x80 + node`).
pub const COB_EMCY: u32 = 0x080;
/// Base of the TPDO 1 COB-ID; TPDO `n` (1–4) is `0x180 + (n−1)·0x100 + node`.
pub const COB_TPDO1: u32 = 0x180;
/// Base of the RPDO 1 COB-ID; RPDO `n` (1–4) is `0x200 + (n−1)·0x100 + node`.
pub const COB_RPDO1: u32 = 0x200;
/// Base of SDO answers from a node (server → client).
pub const COB_SDO_TX: u32 = 0x580;
/// Base of SDO requests to a node (client → server).
pub const COB_SDO_RX: u32 = 0x600;
/// Base of heartbeat, boot-up and node guarding (`0x700 + node`).
pub const COB_NMT_ERROR: u32 = 0x700;
/// Emergency messages kept per node.
pub const EMCY_KEPT: usize = 16;

/// A standard (11-bit) identifier.
pub fn std_key(id: u32) -> Key {
    Key {
        id,
        extended: false,
    }
}

/// The node of `id` when it is `base + node` with a node id of 1–127.
pub fn node_of(id: u32, base: u32) -> Option<u8> {
    let n = id.checked_sub(base)?;
    u8::try_from(n).ok().filter(|n| (1..=MAX_NODE).contains(n))
}

wyrm_core::name_enum! {
    /// An NMT command (CiA 301 §7.2.8.3.1).
    pub enum NmtCommand as "nmt command" {
        Start => "start",
        Stop => "stop",
        PreOperational => "pre_operational",
        ResetNode => "reset_node",
        ResetCommunication => "reset_communication",
    }
}

impl NmtCommand {
    /// The command specifier.
    pub fn cs(self) -> u8 {
        match self {
            NmtCommand::Start => 0x01,
            NmtCommand::Stop => 0x02,
            NmtCommand::PreOperational => 0x80,
            NmtCommand::ResetNode => 0x81,
            NmtCommand::ResetCommunication => 0x82,
        }
    }
}

/// The NMT frame of `cmd` to `node` (0: every node).
pub fn nmt_frame(cmd: NmtCommand, node: u8) -> Frame {
    plain(COB_NMT, vec![cmd.cs(), node])
}

/// A classic data frame on a standard identifier.
pub fn plain(id: u32, data: Vec<u8>) -> Frame {
    Frame {
        key: std_key(id),
        rtr: false,
        fd: false,
        brs: false,
        esi: false,
        data,
    }
}

/// The remote frame of node guarding to `node`.
pub fn guard_frame(node: u8) -> Frame {
    Frame {
        key: std_key(COB_NMT_ERROR + u32::from(node)),
        rtr: true,
        fd: false,
        brs: false,
        esi: false,
        data: vec![0],
    }
}

wyrm_core::name_enum! {
    /// The NMT state of a node, as its heartbeat, boot-up or guarding
    /// answer tells it (`unknown` before any).
    pub enum NmtState as "nmt state" {
        Unknown => "unknown",
        BootUp => "boot_up",
        Stopped => "stopped",
        Operational => "operational",
        PreOperational => "pre_operational",
    }
}

impl NmtState {
    /// The state in the low 7 bits of a heartbeat or guarding byte.
    pub fn of_byte(b: u8) -> NmtState {
        match b & 0x7F {
            0x00 => NmtState::BootUp,
            0x04 => NmtState::Stopped,
            0x05 => NmtState::Operational,
            0x7F => NmtState::PreOperational,
            _ => NmtState::Unknown,
        }
    }

    /// The index of the state in [`NmtState::NAMES`] (an enum point).
    pub fn index(self) -> u64 {
        NmtState::ALL
            .iter()
            .position(|s| *s == self)
            .and_then(|i| u64::try_from(i).ok())
            .unwrap_or(0)
    }
}

/// One emergency message (CiA 301 §7.2.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Emcy {
    /// Wall time, µs.
    pub time_us: u64,
    pub code: u16,
    /// Object 0x1001 at the time of the error.
    pub register: u8,
    /// The manufacturer-specific bytes.
    pub data: [u8; 5],
}

impl Emcy {
    /// An emergency frame's payload (8 bytes; fewer are padded with 0).
    pub fn parse(time_us: u64, d: &[u8]) -> Emcy {
        let b = |i: usize| d.get(i).copied().unwrap_or(0);
        Emcy {
            time_us,
            code: u16::from_le_bytes([b(0), b(1)]),
            register: b(2),
            data: [b(3), b(4), b(5), b(6), b(7)],
        }
    }

    /// Whether it says the errors are over ("error reset or no error").
    pub fn is_reset(&self) -> bool {
        self.code == 0
    }
}

impl fmt::Display for Emcy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "0x{:04X} {}; register 0x{}; data {}",
            self.code,
            emcy_text(self.code),
            wyrm_core::hex::encode_upper([self.register]),
            wyrm_core::hex::encode_upper(self.data)
        )
    }
}

/// What an emergency error code means (CiA 301 table 21 and the
/// communication codes).
pub fn emcy_text(code: u16) -> &'static str {
    match code {
        0x0000 => "error reset or no error",
        0x8110 => "CAN overrun (objects lost)",
        0x8120 => "CAN in error passive mode",
        0x8130 => "life guard error or heartbeat error",
        0x8140 => "recovered from bus off",
        0x8150 => "CAN-ID collision",
        0x8210 => "PDO not processed due to length error",
        0x8220 => "PDO length exceeded",
        0x8230 => "DAM MPDO not processed, destination object not available",
        0x8240 => "unexpected SYNC data length",
        0x8250 => "RPDO timeout",
        _ => match code >> 8 {
            0x10 => "generic error",
            0x20..=0x23 => "current",
            0x30..=0x33 => "voltage",
            0x40..=0x42 => "temperature",
            0x50 => "device hardware",
            0x60..=0x63 => "device software",
            0x70 => "additional modules",
            0x80..=0x82 => "monitoring",
            0x90 => "external error",
            0xF0 => "additional functions",
            0xFF => "device specific",
            _ => "unknown",
        },
    }
}

/// A data type of the object dictionary that the link reads and writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum CoType {
    Bool,
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
    F32,
    F64,
    /// VISIBLE_STRING: text.
    VisibleString,
    /// OCTET_STRING or DOMAIN: bytes, shown as hex.
    OctetString,
}

impl CoType {
    /// Bits of a number; `None` for strings.
    pub fn bits(self) -> Option<u16> {
        Some(match self {
            CoType::Bool | CoType::I8 | CoType::U8 => 8,
            CoType::I16 | CoType::U16 => 16,
            CoType::I32 | CoType::U32 | CoType::F32 => 32,
            CoType::I64 | CoType::U64 | CoType::F64 => 64,
            CoType::VisibleString | CoType::OctetString => return None,
        })
    }

    /// How the bits of a number are read.
    pub fn value_type(self) -> ValueType {
        match self {
            CoType::Bool => ValueType::Bool,
            CoType::I8 | CoType::I16 | CoType::I32 | CoType::I64 => ValueType::Signed,
            CoType::F32 => ValueType::Float32,
            CoType::F64 => ValueType::Float64,
            CoType::U8
            | CoType::U16
            | CoType::U32
            | CoType::U64
            | CoType::VisibleString
            | CoType::OctetString => ValueType::Unsigned,
        }
    }

    /// The type of an EDS `DataType` (CiA 306), when the link takes it.
    pub fn of_eds(code: u32) -> Option<CoType> {
        Some(match code {
            0x0001 => CoType::Bool,
            0x0002 => CoType::I8,
            0x0003 => CoType::I16,
            0x0004 => CoType::I32,
            0x0005 => CoType::U8,
            0x0006 => CoType::U16,
            0x0007 => CoType::U32,
            0x0008 => CoType::F32,
            0x0009 => CoType::VisibleString,
            0x000A | 0x000F => CoType::OctetString,
            0x0011 => CoType::F64,
            0x0015 => CoType::I64,
            0x001B => CoType::U64,
            _ => return None,
        })
    }

    /// An unsigned type of `bits` (a PDO entry read from a node, which
    /// tells only its length).
    pub fn unsigned_of(bits: u16) -> CoType {
        match bits {
            1 => CoType::Bool,
            0..=8 => CoType::U8,
            9..=16 => CoType::U16,
            17..=32 => CoType::U32,
            _ => CoType::U64,
        }
    }
}

/// The COB-ID of a PDO as an EDS writes it: a number, or `$NODEID` plus
/// one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CobId {
    pub base: u32,
    pub plus_node: bool,
    pub extended: bool,
}

/// Bit 31 of a PDO COB-ID: the PDO does not exist or is not valid.
pub const COB_INVALID: u32 = 0x8000_0000;
/// Bit 29 of a PDO COB-ID: a 29-bit identifier.
pub const COB_FRAME_EXT: u32 = 0x2000_0000;

/// A number as CiA 306 writes it: `0x` hex, a leading `0` octal, decimal.
pub fn parse_number(text: &str) -> Option<u64> {
    let t = text.trim();
    if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        return u64::from_str_radix(h, 16).ok();
    }
    if t.len() > 1 && t.starts_with('0') && t.bytes().all(|b| b.is_ascii_digit()) {
        return u64::from_str_radix(t.get(1..)?, 8).ok();
    }
    t.parse().ok()
}

impl CobId {
    /// `0x181`, `385`, `$NODEID+0x180`, `0x180+$NODEID`. `None` when it
    /// is not one, or when bit 31 says the PDO is not valid.
    pub fn parse(text: &str) -> Option<CobId> {
        let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let upper = t.to_ascii_uppercase();
        let (number, plus_node) = if let Some(rest) = upper.strip_prefix("$NODEID+") {
            (rest.to_owned(), true)
        } else if let Some(rest) = upper.strip_suffix("+$NODEID") {
            (rest.to_owned(), true)
        } else if upper == "$NODEID" {
            ("0".to_owned(), true)
        } else {
            (upper, false)
        };
        let n = u32::try_from(parse_number(&number.to_ascii_lowercase())?).ok()?;
        if n & COB_INVALID != 0 {
            return None;
        }
        let extended = n & COB_FRAME_EXT != 0;
        let base = n & if extended { 0x1FFF_FFFF } else { 0x7FF };
        Some(CobId {
            base,
            plus_node,
            extended,
        })
    }

    /// The default COB-ID of TPDO (or RPDO) `pdo` 1–4.
    pub fn default_of(pdo: u16, rpdo: bool) -> Option<CobId> {
        let n = u32::from(pdo).checked_sub(1).filter(|n| *n < 4)?;
        let base = if rpdo { COB_RPDO1 } else { COB_TPDO1 };
        Some(CobId {
            base: base + n * 0x100,
            plus_node: true,
            extended: false,
        })
    }

    /// The identifier on the bus of the PDO of `node`.
    pub fn key(&self, node: u8) -> Key {
        let id = if self.plus_node {
            self.base.wrapping_add(u32::from(node))
        } else {
            self.base
        };
        Key {
            id: id & if self.extended { 0x1FFF_FFFF } else { 0x7FF },
            extended: self.extended,
        }
    }
}

impl fmt::Display for CobId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ext = if self.extended { COB_FRAME_EXT } else { 0 };
        if self.plus_node {
            write!(f, "$NODEID+0x{:X}", self.base | ext)
        } else {
            write!(f, "0x{:X}", self.base | ext)
        }
    }
}

/// One entry of a PDO mapping (objects 0x1600–0x17FF, 0x1A00–0x1BFF):
/// index, sub-index and length in bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapEntry {
    pub index: u16,
    pub sub: u8,
    pub bits: u8,
}

impl MapEntry {
    pub fn of(v: u32) -> MapEntry {
        let [bits, sub, lo, hi] = v.to_le_bytes();
        MapEntry {
            index: u16::from_le_bytes([lo, hi]),
            sub,
            bits,
        }
    }

    /// A dummy entry (index 0x0001–0x0007: a data type), which only takes
    /// room in the PDO.
    pub fn is_dummy(&self) -> bool {
        (0x0001..=0x0007).contains(&self.index)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;

    #[test]
    fn cob_ids_of_an_eds() {
        let c = CobId::parse("$NODEID+0x180").unwrap();
        assert_eq!(c.key(5), std_key(0x185));
        assert_eq!(
            CobId::parse("0x280 + $NODEID").unwrap().key(1),
            std_key(0x281)
        );
        assert_eq!(CobId::parse("385").unwrap().key(9), std_key(0x181));
        assert_eq!(CobId::parse("0x80000181"), None, "bit 31: not valid");
        let e = CobId::parse("0x20000181").unwrap();
        assert!(e.extended);
        assert_eq!(e.to_string(), "0x20000181");
        assert_eq!(CobId::default_of(2, true).unwrap().key(3), std_key(0x303));
        assert_eq!(CobId::default_of(5, false), None);
        assert_eq!(parse_number("010"), Some(8));
        assert_eq!(parse_number("0"), Some(0));
    }

    #[test]
    fn frames_states_and_emergencies() {
        assert_eq!(nmt_frame(NmtCommand::Start, 5).data, vec![1, 5]);
        assert_eq!(NmtState::of_byte(0x85), NmtState::Operational);
        assert_eq!(NmtState::of_byte(0x7F), NmtState::PreOperational);
        assert_eq!(NmtState::Operational.index(), 3);
        let e = Emcy::parse(0, &[0x30, 0x81, 0x11, 1, 2, 3, 4, 5]);
        assert_eq!(e.code, 0x8130);
        assert_eq!(
            e.to_string(),
            "0x8130 life guard error or heartbeat error; register 0x11; data 0102030405"
        );
        assert_eq!(emcy_text(0x4210), "temperature");
        assert_eq!(node_of(0x705, COB_NMT_ERROR), Some(5));
        assert_eq!(node_of(0x700, COB_NMT_ERROR), None);
        assert_eq!(node_of(0x780, COB_NMT_ERROR), None);
        let m = MapEntry::of(0x6000_0108);
        assert_eq!((m.index, m.sub, m.bits), (0x6000, 1, 8));
    }
}
