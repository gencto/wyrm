//! DNP3 objects (IEEE 1815-2012 §4.4, Annex A): object headers with their
//! qualifiers and ranges, the point groups a master reads, commands it
//! sends, time and attribute objects.
//!
//! Groups and variations taken: g0 (device attributes), g1 v1/v2, g2 v1–v3,
//! g3 v1/v2, g4 v1–v3, g10 v1/v2, g11 v1/v2, g12 v1 (CROB), g20 v1/v2/v5/v6,
//! g21 v1/v2/v5/v6/v9/v10, g22 v1/v2/v5/v6, g23 v1/v2/v5/v6, g30 v1–v6,
//! g32 v1–v8, g40 v1–v4, g41 v1–v4, g42 v1–v8, g43 v1–v8, g50 v1–v4,
//! g51 v1/v2, g52 v1/v2, g80 v1. Qualifiers 0x00, 0x01, 0x06, 0x07, 0x08,
//! 0x17, 0x28 and 0x5B (objects with a size prefix, read as raw octets).

use crate::app::{self, CommandStatus};
use wyrm_link_sdk::ParamEnum;

/// The point types of the link (the point param `type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, ParamEnum)]
pub enum PointType {
    BinaryInput,
    DoubleBitInput,
    BinaryOutput,
    Counter,
    FrozenCounter,
    AnalogInput,
    AnalogOutput,
}

impl PointType {
    pub const ALL: [PointType; 7] = [
        PointType::BinaryInput,
        PointType::DoubleBitInput,
        PointType::BinaryOutput,
        PointType::Counter,
        PointType::FrozenCounter,
        PointType::AnalogInput,
        PointType::AnalogOutput,
    ];

    /// The prefix of a point id made from a book row (`ai` of `ai_7`).
    pub fn prefix(self) -> &'static str {
        match self {
            PointType::BinaryInput => "bi",
            PointType::DoubleBitInput => "dbi",
            PointType::BinaryOutput => "bo",
            PointType::Counter => "cnt",
            PointType::FrozenCounter => "fcnt",
            PointType::AnalogInput => "ai",
            PointType::AnalogOutput => "ao",
        }
    }

    /// The name for people (`Analog input`).
    pub fn display(self) -> &'static str {
        match self {
            PointType::BinaryInput => "Binary input",
            PointType::DoubleBitInput => "Double-bit input",
            PointType::BinaryOutput => "Binary output",
            PointType::Counter => "Counter",
            PointType::FrozenCounter => "Frozen counter",
            PointType::AnalogInput => "Analog input",
            PointType::AnalogOutput => "Analog output",
        }
    }

    /// The group of its static values.
    pub fn static_group(self) -> u8 {
        match self {
            PointType::BinaryInput => 1,
            PointType::DoubleBitInput => 3,
            PointType::BinaryOutput => 10,
            PointType::Counter => 20,
            PointType::FrozenCounter => 21,
            PointType::AnalogInput => 30,
            PointType::AnalogOutput => 40,
        }
    }

    /// Its value is a number that `scale` and `offset` apply to.
    pub fn analog(self) -> bool {
        matches!(
            self,
            PointType::Counter
                | PointType::FrozenCounter
                | PointType::AnalogInput
                | PointType::AnalogOutput
        )
    }

    /// The name of flag bit `bit` (0–7) of this type; `None` for a state
    /// bit of a binary type.
    fn flag_name(self, bit: u8) -> Option<&'static str> {
        let binary = matches!(
            self,
            PointType::BinaryInput | PointType::DoubleBitInput | PointType::BinaryOutput
        );
        let counter = matches!(self, PointType::Counter | PointType::FrozenCounter);
        Some(match bit {
            0 => "ONLINE",
            1 => "RESTART",
            2 => "COMM_LOST",
            3 => "REMOTE_FORCED",
            4 => "LOCAL_FORCED",
            5 if binary => "CHATTER_FILTER",
            5 if counter => "ROLLOVER",
            5 => "OVER_RANGE",
            6 if self == PointType::DoubleBitInput => return None,
            6 if counter => "DISCONTINUITY",
            6 if binary => "RESERVED",
            6 => "REFERENCE_ERR",
            7 if binary => return None,
            _ => "RESERVED",
        })
    }

    /// The flags that are set, by name (`ONLINE,COMM_LOST`); the state bits
    /// of binary types are not flags.
    pub fn flags_text(self, flags: Flags) -> String {
        let mut out = String::new();
        for name in (0..8u8)
            .filter(|b| flags.0 & (1 << b) != 0)
            .filter_map(|b| self.flag_name(b))
        {
            if !out.is_empty() {
                out.push(',');
            }
            out.push_str(name);
        }
        out
    }
}

/// The flags octet of a point object.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Flags(pub u8);

impl Flags {
    pub const ONLINE: Flags = Flags(0x01);
    pub const RESTART: Flags = Flags(0x02);
    pub const COMM_LOST: Flags = Flags(0x04);
    /// The state bit of a binary object (bit 7).
    pub const STATE: u8 = 0x80;

    pub fn bits(self) -> u8 {
        self.0
    }

    pub fn online(self) -> bool {
        self.0 & Self::ONLINE.0 != 0
    }

    pub fn comm_lost(self) -> bool {
        self.0 & Self::COMM_LOST.0 != 0
    }

    /// The flags set, by name for a point of `ty`.
    pub fn text(self, ty: PointType) -> String {
        ty.flags_text(self)
    }
}

wyrm_core::wire_enum! {
    /// The state of a double-bit input (2 bits).
    pub enum DoubleBit {
        Intermediate = 0 => "intermediate",
        Off = 1 => "off",
        On = 2 => "on",
        Indeterminate = 3 => "indeterminate",
    }
}

impl DoubleBit {
    /// The state in the two low bits of `bits`.
    pub fn from_bits(bits: u8) -> DoubleBit {
        DoubleBit::try_from(bits & 0x03).unwrap_or(DoubleBit::Indeterminate)
    }
}

/// A point's value as the outstation sent it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Raw {
    Bool(bool),
    Double(DoubleBit),
    Count(u32),
    Int(i32),
    Float(f64),
}

impl Raw {
    /// The value as a number (a state as 0/1 or 0–3).
    pub fn number(self) -> f64 {
        match self {
            Raw::Bool(b) => f64::from(u8::from(b)),
            Raw::Double(d) => f64::from(d.code()),
            Raw::Count(c) => f64::from(c),
            Raw::Int(i) => f64::from(i),
            Raw::Float(f) => f,
        }
    }
}

/// A value of a point object (static or event).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointValue {
    pub ty: PointType,
    pub raw: Raw,
    pub flags: Flags,
    /// Milliseconds since 1970 UTC, when the object carries a time.
    pub time: Option<u64>,
}

wyrm_core::wire_enum! {
    /// The operation type of a CROB (control code bits 0–3).
    pub enum OpType {
        Nul = 0 => "NUL",
        PulseOn = 1 => "PULSE_ON",
        PulseOff = 2 => "PULSE_OFF",
        LatchOn = 3 => "LATCH_ON",
        LatchOff = 4 => "LATCH_OFF",
    }
}

wyrm_core::wire_enum! {
    /// The trip-close code of a CROB (control code bits 6–7).
    pub enum TripClose {
        Nul = 0 => "NUL",
        Close = 1 => "CLOSE",
        Trip = 2 => "TRIP",
    }
}

/// A control relay output block (g12 v1). The control code is kept by its
/// parts (`Err`: a code this link does not know, as it came) and made into
/// its octet only by [`Crob::code`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crob {
    pub op: Result<OpType, u8>,
    pub tcc: Result<TripClose, u8>,
    pub queue: bool,
    pub clear: bool,
    pub count: u8,
    pub on_ms: u32,
    pub off_ms: u32,
    pub status: Result<CommandStatus, u8>,
}

impl Crob {
    const QUEUE: u8 = 0x10;
    const CLEAR: u8 = 0x20;

    /// A command of `op` and `tcc`, once, with status SUCCESS.
    pub fn new(op: OpType, tcc: TripClose, on_ms: u32, off_ms: u32) -> Self {
        Crob {
            op: Ok(op),
            tcc: Ok(tcc),
            queue: false,
            clear: false,
            count: 1,
            on_ms,
            off_ms,
            status: Ok(CommandStatus::Success),
        }
    }

    /// The control code octet.
    pub fn code(&self) -> u8 {
        let op = self.op.map_or_else(|c| c & 0x0F, OpType::code);
        let tcc = self.tcc.map_or_else(|c| c & 0x03, TripClose::code);
        let bit = |on: bool, b: u8| if on { b } else { 0 };
        op | bit(self.queue, Self::QUEUE) | bit(self.clear, Self::CLEAR) | (tcc << 6)
    }

    fn from_code(code: u8) -> (Result<OpType, u8>, Result<TripClose, u8>, bool, bool) {
        (
            OpType::try_from(code & 0x0F),
            TripClose::try_from(code >> 6),
            code & Self::QUEUE != 0,
            code & Self::CLEAR != 0,
        )
    }

    fn encode(&self, out: &mut Vec<u8>) {
        out.push(self.code());
        out.push(self.count);
        out.extend_from_slice(&self.on_ms.to_le_bytes());
        out.extend_from_slice(&self.off_ms.to_le_bytes());
        out.push(app::status_code(self.status));
    }
}

/// An analog output command (g41), by variation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AnalogCommand {
    Int32(i32),
    Int16(i16),
    Float32(f32),
    Float64(f64),
}

impl AnalogCommand {
    pub fn variation(self) -> u8 {
        match self {
            AnalogCommand::Int32(_) => 1,
            AnalogCommand::Int16(_) => 2,
            AnalogCommand::Float32(_) => 3,
            AnalogCommand::Float64(_) => 4,
        }
    }

    pub fn number(self) -> f64 {
        match self {
            AnalogCommand::Int32(v) => f64::from(v),
            AnalogCommand::Int16(v) => f64::from(v),
            AnalogCommand::Float32(v) => f64::from(v),
            AnalogCommand::Float64(v) => v,
        }
    }

    fn encode(&self, status: Result<CommandStatus, u8>, out: &mut Vec<u8>) {
        match self {
            AnalogCommand::Int32(v) => out.extend_from_slice(&v.to_le_bytes()),
            AnalogCommand::Int16(v) => out.extend_from_slice(&v.to_le_bytes()),
            AnalogCommand::Float32(v) => out.extend_from_slice(&v.to_le_bytes()),
            AnalogCommand::Float64(v) => out.extend_from_slice(&v.to_le_bytes()),
        }
        out.push(app::status_code(status));
    }
}

/// A device attribute value (g0).
#[derive(Debug, Clone, PartialEq)]
pub enum Attr {
    Text(String),
    UInt(u64),
    Int(i64),
    Float(f64),
    Octets(Vec<u8>),
}

/// What one object holds.
#[derive(Debug, Clone, PartialEq)]
pub enum Data {
    Point(PointValue),
    Crob(Crob),
    Analog {
        command: AnalogCommand,
        status: Result<CommandStatus, u8>,
    },
    /// An analog command event (g43): kept for completeness, not used.
    AnalogEvent {
        status: Result<CommandStatus, u8>,
        value: f64,
    },
    Attr(Attr),
    /// Absolute time (g50, g51), ms since 1970 UTC.
    Time(u64),
    /// A time and an interval in ms (g50 v2, FREEZE_AT_TIME).
    TimeInterval(u64, u32),
    /// A time delay (g52), ms.
    Delay(u32),
    /// One bit of a packed IIN object (g80 v1).
    Bit(bool),
    /// An object behind a size prefix (qualifier 0x5B).
    Raw(Vec<u8>),
}

/// One object of a response, with its header.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub group: u8,
    pub variation: u8,
    pub index: u32,
    pub data: Data,
}

/// Why the objects of a fragment do not parse.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ObjError {
    #[error("objects end in the middle of g{0}v{1}")]
    Truncated(u8, u8),
    #[error("qualifier {0:#04x} is not supported")]
    Qualifier(u8),
    #[error("g{0}v{1} is not supported")]
    Unknown(u8, u8),
    #[error("range {0}..{1} runs backwards")]
    Range(u32, u32),
}

/// What a fragment's objects parse to: the objects up to the first one
/// that does not, and why that one does not.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parsed {
    pub items: Vec<Item>,
    pub error: Option<ObjError>,
}

struct Cursor<'a> {
    b: &'a [u8],
}

impl<'a> Cursor<'a> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.b.split_first_chunk::<N>()?;
        self.b = rest;
        Some(*head)
    }

    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.b.split_at_checked(n)?;
        self.b = rest;
        Some(head)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|[b]| b)
    }

    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_le_bytes)
    }

    fn i16(&mut self) -> Option<i16> {
        self.take().map(i16::from_le_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }

    fn i32(&mut self) -> Option<i32> {
        self.take().map(i32::from_le_bytes)
    }

    fn f32(&mut self) -> Option<f32> {
        self.take().map(f32::from_le_bytes)
    }

    fn f64(&mut self) -> Option<f64> {
        self.take().map(f64::from_le_bytes)
    }

    /// A 48-bit DNP3 time.
    fn time(&mut self) -> Option<u64> {
        let [a, b, c, d, e, f] = self.take()?;
        Some(u64::from_le_bytes([a, b, c, d, e, f, 0, 0]))
    }
}

/// The 6 octets of a DNP3 time (ms since 1970 UTC, low octet first).
pub fn time_octets(ms: u64) -> [u8; 6] {
    let [a, b, c, d, e, f, _, _] = ms.to_le_bytes();
    [a, b, c, d, e, f]
}

/// Point objects with a flags octet before the value, by group.
fn point_type(group: u8) -> Option<PointType> {
    Some(match group {
        1 | 2 => PointType::BinaryInput,
        3 | 4 => PointType::DoubleBitInput,
        10 | 11 => PointType::BinaryOutput,
        20 | 22 => PointType::Counter,
        21 | 23 => PointType::FrozenCounter,
        30 | 32 => PointType::AnalogInput,
        40 | 42 => PointType::AnalogOutput,
        _ => return None,
    })
}

/// The value octets of an analog or counter object after its flags.
#[derive(Clone, Copy)]
enum Num {
    U32,
    U16,
    I32,
    I16,
    F32,
    F64,
}

impl Num {
    fn read(self, c: &mut Cursor<'_>) -> Option<Raw> {
        Some(match self {
            Num::U32 => Raw::Count(c.u32()?),
            Num::U16 => Raw::Count(u32::from(c.u16()?)),
            Num::I32 => Raw::Int(c.i32()?),
            Num::I16 => Raw::Int(i32::from(c.i16()?)),
            Num::F32 => Raw::Float(f64::from(c.f32()?)),
            Num::F64 => Raw::Float(c.f64()?),
        })
    }
}

/// How a point object of `(group, variation)` is laid out: flags?, value,
/// time (absolute, relative to a CTO, none).
#[derive(Clone, Copy)]
enum Layout {
    /// Flags octet, the state in its bits 7 (binary) or 6–7 (double bit).
    State { double: bool, time: Time },
    /// Flags (when `flags`), a number, a time.
    Number { flags: bool, num: Num, time: Time },
}

#[derive(Clone, Copy, PartialEq)]
enum Time {
    None,
    Absolute,
    Relative,
}

fn layout(g: u8, v: u8) -> Option<Layout> {
    use Layout::{Number as N, State as S};
    use Num::*;
    use Time::{Absolute as A, None as O, Relative as R};
    let n = |flags, num, time| N { flags, num, time };
    Some(match (g, v) {
        (1, 2) | (2, 1) | (10, 2) | (11, 1) => S {
            double: false,
            time: O,
        },
        (2, 2) | (11, 2) => S {
            double: false,
            time: A,
        },
        (2, 3) => S {
            double: false,
            time: R,
        },
        (3, 2) | (4, 1) => S {
            double: true,
            time: O,
        },
        (4, 2) => S {
            double: true,
            time: A,
        },
        (4, 3) => S {
            double: true,
            time: R,
        },
        (20..=23, 1) => n(true, U32, O),
        (20..=23, 2) => n(true, U16, O),
        (20, 5) | (21, 9) => n(false, U32, O),
        (20, 6) | (21, 10) => n(false, U16, O),
        (21..=23, 5) => n(true, U32, A),
        (21..=23, 6) => n(true, U16, A),
        (30 | 32 | 40 | 42, 1) => n(true, I32, O),
        (30 | 32 | 40 | 42, 2) => n(true, I16, O),
        (30, 3) => n(false, I32, O),
        (30, 4) => n(false, I16, O),
        (30, 5) | (32 | 42, 5) | (40, 3) => n(true, F32, O),
        (30, 6) | (32 | 42, 6) | (40, 4) => n(true, F64, O),
        (32 | 42, 3) => n(true, I32, A),
        (32 | 42, 4) => n(true, I16, A),
        (32 | 42, 7) => n(true, F32, A),
        (32 | 42, 8) => n(true, F64, A),
        _ => return None,
    })
}

fn read_time(c: &mut Cursor<'_>, t: Time, cto: Option<u64>) -> Option<Option<u64>> {
    Some(match t {
        Time::None => None,
        Time::Absolute => Some(c.time()?),
        Time::Relative => {
            let rel = u64::from(c.u16()?);
            cto.map(|base| base + rel)
        }
    })
}

fn point(ty: PointType, l: Layout, c: &mut Cursor<'_>, cto: Option<u64>) -> Option<PointValue> {
    let (flags, raw, time) = match l {
        Layout::State { double, time } => {
            let flags = c.u8()?;
            let raw = if double {
                Raw::Double(DoubleBit::from_bits(flags >> 6))
            } else {
                Raw::Bool(flags & Flags::STATE != 0)
            };
            (Flags(flags), raw, time)
        }
        Layout::Number { flags, num, time } => {
            let f = if flags { Flags(c.u8()?) } else { Flags::ONLINE };
            (f, num.read(c)?, time)
        }
    };
    let time = read_time(c, time, cto)?;
    Some(PointValue {
        ty,
        raw,
        flags,
        time,
    })
}

fn crob_object(c: &mut Cursor<'_>) -> Option<Data> {
    let (op, tcc, queue, clear) = Crob::from_code(c.u8()?);
    Some(Data::Crob(Crob {
        op,
        tcc,
        queue,
        clear,
        count: c.u8()?,
        on_ms: c.u32()?,
        off_ms: c.u32()?,
        status: CommandStatus::try_from(c.u8()?),
    }))
}

fn analog_command_object(v: u8, c: &mut Cursor<'_>) -> Option<Data> {
    let command = match v {
        1 => AnalogCommand::Int32(c.i32()?),
        2 => AnalogCommand::Int16(c.i16()?),
        3 => AnalogCommand::Float32(c.f32()?),
        _ => AnalogCommand::Float64(c.f64()?),
    };
    Some(Data::Analog {
        command,
        status: CommandStatus::try_from(c.u8()?),
    })
}

fn analog_event_object(v: u8, c: &mut Cursor<'_>) -> Option<Data> {
    let status = CommandStatus::try_from(c.u8()?);
    let value = match v {
        1 | 3 => f64::from(c.i32()?),
        2 | 4 => f64::from(c.i16()?),
        5 | 7 => f64::from(c.f32()?),
        _ => c.f64()?,
    };
    if matches!(v, 3 | 4 | 7 | 8) {
        c.time()?;
    }
    Some(Data::AnalogEvent { status, value })
}

fn time_and_interval(c: &mut Cursor<'_>) -> Option<Data> {
    let t = c.time()?;
    c.bytes(5)?; // interval count and units
    Some(Data::Time(t))
}

/// g50 v2: a time and an interval in ms.
fn time_and_interval_ms(c: &mut Cursor<'_>) -> Option<Data> {
    let t = c.time()?;
    let interval = c.u32()?;
    Some(Data::TimeInterval(t, interval))
}

/// One object of `(g, v)` that is not packed. `None`: the octets end.
fn object(g: u8, v: u8, c: &mut Cursor<'_>, cto: Option<u64>) -> Result<Option<Data>, ObjError> {
    if let (Some(ty), Some(l)) = (point_type(g), layout(g, v)) {
        return Ok(point(ty, l, c, cto).map(Data::Point));
    }
    let data = match (g, v) {
        (12, 1) => crob_object(c),
        (41, 1..=4) => analog_command_object(v, c),
        (43, 1..=8) => analog_event_object(v, c),
        (50, 1 | 3) | (51, 1 | 2) => c.time().map(Data::Time),
        (50, 2) => time_and_interval_ms(c),
        (50, 4) => time_and_interval(c),
        (52, 1) => c.u16().map(|s| Data::Delay(u32::from(s) * 1000)),
        (52, 2) => c.u16().map(|ms| Data::Delay(u32::from(ms))),
        (0, _) => attribute(c),
        _ => return Err(ObjError::Unknown(g, v)),
    };
    Ok(data)
}

/// A device attribute: data type, length, value.
fn attribute(c: &mut Cursor<'_>) -> Option<Data> {
    let ty = c.u8()?;
    let len = usize::from(c.u8()?);
    let b = c.bytes(len)?;
    let le = |b: &[u8]| -> u64 {
        let mut x = [0u8; 8];
        for (d, s) in x.iter_mut().zip(b) {
            *d = *s;
        }
        u64::from_le_bytes(x)
    };
    let attr = match ty {
        1 => Attr::Text(String::from_utf8_lossy(b).into_owned()),
        2 if len <= 8 => Attr::UInt(le(b)),
        3 if (1..=8).contains(&len) => {
            // sign-extend from the length given
            let shift = 64 - 8 * u32::try_from(len).ok()?;
            Attr::Int(i64::from_le_bytes(le(b).to_le_bytes()) << shift >> shift)
        }
        4 => match b {
            [a, b2, c2, d] => Attr::Float(f64::from(f32::from_le_bytes([*a, *b2, *c2, *d]))),
            _ => Attr::Float(f64::from_le_bytes(b.try_into().ok()?)),
        },
        _ => Attr::Octets(b.to_vec()),
    };
    Some(Data::Attr(attr))
}

/// Packed objects: bits per point, by `(g, v)`.
fn packed(g: u8, v: u8) -> Option<u8> {
    match (g, v) {
        (1, 1) | (10, 1) | (80, 1) => Some(1),
        (3, 1) => Some(2),
        _ => None,
    }
}

fn packed_data(g: u8, bits: u8) -> Option<Data> {
    let state = if bits != 0 { Flags::STATE } else { 0 };
    Some(match g {
        1 => Data::Point(PointValue {
            ty: PointType::BinaryInput,
            raw: Raw::Bool(bits != 0),
            flags: Flags(Flags::ONLINE.0 | state),
            time: None,
        }),
        10 => Data::Point(PointValue {
            ty: PointType::BinaryOutput,
            raw: Raw::Bool(bits != 0),
            flags: Flags(Flags::ONLINE.0 | state),
            time: None,
        }),
        3 => Data::Point(PointValue {
            ty: PointType::DoubleBitInput,
            raw: Raw::Double(DoubleBit::from_bits(bits)),
            flags: Flags(Flags::ONLINE.0 | (bits << 6)),
            time: None,
        }),
        80 => Data::Bit(bits != 0),
        _ => return None,
    })
}

wyrm_core::wire_enum! {
    /// The qualifier codes of an object header this link takes and sends.
    pub enum Qualifier {
        Range8 = 0x00 => "UINT8_START_STOP",
        Range16 = 0x01 => "UINT16_START_STOP",
        All = 0x06 => "ALL_OBJECTS",
        Count8 = 0x07 => "UINT8_COUNT",
        Count16 = 0x08 => "UINT16_COUNT",
        Prefix8 = 0x17 => "UINT8_COUNT_UINT8_INDEX",
        Prefix16 = 0x28 => "UINT16_COUNT_UINT16_INDEX",
        FreeFormat = 0x5B => "UINT16_FREE_FORMAT",
    }
}

/// How the objects of a header are numbered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Index {
    /// From `first` on, one by one.
    Range { first: u32 },
    /// Each object behind a one-octet index.
    Prefix1,
    /// Each object behind a two-octet index.
    Prefix2,
}

/// The objects of a response fragment.
pub fn parse(objects: &[u8]) -> Parsed {
    let mut items = Vec::new();
    let error = parse_each(objects, |i| items.push(i));
    Parsed { items, error }
}

/// The objects of a response fragment, each handed to `each` as it is
/// read; why the objects stopped parsing, if they did.
pub fn parse_each(objects: &[u8], mut each: impl FnMut(Item)) -> Option<ObjError> {
    let mut c = Cursor { b: objects };
    let mut cto = None;
    while !c.b.is_empty() {
        if let Err(e) = header(&mut c, &mut cto, &mut each) {
            return Some(e);
        }
    }
    None
}

/// One object header and its objects.
fn header(
    c: &mut Cursor<'_>,
    cto: &mut Option<u64>,
    each: &mut impl FnMut(Item),
) -> Result<(), ObjError> {
    let (Some(g), Some(v), Some(q)) = (c.u8(), c.u8(), c.u8()) else {
        return Err(ObjError::Truncated(0, 0));
    };
    let short = ObjError::Truncated(g, v);
    let qualifier = Qualifier::try_from(q).map_err(ObjError::Qualifier)?;
    let (index, count) = match qualifier {
        Qualifier::Range8 => {
            let (a, b) = (c.u8().ok_or(short.clone())?, c.u8().ok_or(short.clone())?);
            range(u32::from(a), u32::from(b))?
        }
        Qualifier::Range16 => {
            let (a, b) = (c.u16().ok_or(short.clone())?, c.u16().ok_or(short.clone())?);
            range(u32::from(a), u32::from(b))?
        }
        Qualifier::All => return Ok(()),
        Qualifier::Count8 => (
            Index::Range { first: 0 },
            u32::from(c.u8().ok_or(short.clone())?),
        ),
        Qualifier::Count16 => (
            Index::Range { first: 0 },
            u32::from(c.u16().ok_or(short.clone())?),
        ),
        Qualifier::Prefix8 => (Index::Prefix1, u32::from(c.u8().ok_or(short.clone())?)),
        Qualifier::Prefix16 => (Index::Prefix2, u32::from(c.u16().ok_or(short.clone())?)),
        Qualifier::FreeFormat => {
            let n = c.u8().ok_or(short.clone())?;
            for i in 0..n {
                let size = usize::from(c.u16().ok_or(short.clone())?);
                let b = c.bytes(size).ok_or(short.clone())?;
                each(Item {
                    group: g,
                    variation: v,
                    index: u32::from(i),
                    data: Data::Raw(b.to_vec()),
                });
            }
            return Ok(());
        }
    };
    if let Some(bits) = packed(g, v) {
        let Index::Range { first } = index else {
            return Err(ObjError::Qualifier(q));
        };
        let n = usize::try_from(count).map_err(|_e| short.clone())?;
        let octets = (n * usize::from(bits)).div_ceil(8);
        let b = c.bytes(octets).ok_or(short.clone())?;
        let mask = if bits == 1 { 0x01 } else { 0x03 };
        for i in 0..n {
            let bit = i * usize::from(bits);
            let octet = b.get(bit / 8).copied().ok_or(short.clone())?;
            let shift = u32::try_from(bit % 8).map_err(|_e| short.clone())?;
            let value = (octet >> shift) & mask;
            let Some(data) = packed_data(g, value) else {
                return Err(ObjError::Unknown(g, v));
            };
            let at = u32::try_from(i).map_err(|_e| short.clone())?;
            each(Item {
                group: g,
                variation: v,
                index: first + at,
                data,
            });
        }
        return Ok(());
    }
    for i in 0..count {
        let index = match index {
            Index::Prefix1 => u32::from(c.u8().ok_or(short.clone())?),
            Index::Prefix2 => u32::from(c.u16().ok_or(short.clone())?),
            Index::Range { first } => first + i,
        };
        let data = object(g, v, c, *cto)?.ok_or(short.clone())?;
        if let (51, Data::Time(t)) = (g, &data) {
            *cto = Some(*t);
        }
        each(Item {
            group: g,
            variation: v,
            index,
            data,
        });
    }
    Ok(())
}

/// A start-stop range: the numbering from its first index, and the count.
fn range(start: u32, stop: u32) -> Result<(Index, u32), ObjError> {
    if stop < start {
        return Err(ObjError::Range(start, stop));
    }
    Ok((Index::Range { first: start }, stop - start + 1))
}

// ---------------------------------------------------------------- requests

/// A header for every object of `(g, v)` (qualifier 0x06).
pub fn all(g: u8, v: u8) -> Vec<u8> {
    vec![g, v, Qualifier::All.code()]
}

/// A header for the indices `start..=stop` (qualifier 0x00 or 0x01).
pub fn range_header(g: u8, v: u8, start: u16, stop: u16) -> Vec<u8> {
    match (u8::try_from(start), u8::try_from(stop)) {
        (Ok(a), Ok(b)) => vec![g, v, Qualifier::Range8.code(), a, b],
        _ => {
            let mut h = vec![g, v, Qualifier::Range16.code()];
            h.extend_from_slice(&start.to_le_bytes());
            h.extend_from_slice(&stop.to_le_bytes());
            h
        }
    }
}

const ALL: u8 = Qualifier::All.code();

/// The integrity poll: a read of event classes 1–3 (g60 v2–v4) and class
/// 0 (g60 v1) last, `C0 01 3C 02 06 3C 03 06 3C 04 06 3C 01 06` of most
/// masters.
pub const INTEGRITY: &[u8] = &[60, 2, ALL, 60, 3, ALL, 60, 4, ALL, 60, 1, ALL];

/// The headers of event classes 1–3: an event read, and the objects of
/// enabling or disabling unsolicited responses.
pub const EVENT_CLASSES: &[u8] = &[60, 2, ALL, 60, 3, ALL, 60, 4, ALL];

/// A read of event classes 1–3 and, with `static_too`, class 0.
pub fn class_read(static_too: bool) -> &'static [u8] {
    if static_too {
        INTEGRITY
    } else {
        EVENT_CLASSES
    }
}

/// One object of `(g, v)` at `index`, with a one- or two-octet index
/// prefix (qualifier 0x17 or 0x28).
fn indexed(g: u8, v: u8, index: u16, body: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut out = vec![g, v];
    match u8::try_from(index) {
        Ok(i) => out.extend_from_slice(&[Qualifier::Prefix8.code(), 1, i]),
        Err(_) => {
            out.extend_from_slice(&[Qualifier::Prefix16.code(), 1, 0]);
            out.extend_from_slice(&index.to_le_bytes());
        }
    }
    body(&mut out);
    out
}

/// A CROB for one output (g12 v1).
pub fn crob(index: u16, c: &Crob) -> Vec<u8> {
    indexed(12, 1, index, |out| c.encode(out))
}

/// An analog output command for one output (g41).
pub fn analog_command(index: u16, a: AnalogCommand) -> Vec<u8> {
    indexed(41, a.variation(), index, |out| {
        a.encode(Ok(CommandStatus::Success), out)
    })
}

/// The echo of an analog output command with its status (outstation
/// side).
pub fn analog_echo(index: u16, a: AnalogCommand, status: Result<CommandStatus, u8>) -> Vec<u8> {
    indexed(41, a.variation(), index, |out| a.encode(status, out))
}

/// A time object (g50 v1, or v3 for the LAN procedure), one object
/// (qualifier 0x07).
pub fn time_write(variation: u8, ms: u64) -> Vec<u8> {
    let mut out = vec![50, variation, Qualifier::Count8.code(), 1];
    out.extend_from_slice(&time_octets(ms));
    out
}

/// The counters a freeze takes: every one (g20 v0, qualifier 0x06), or
/// the indices `start..=stop`.
pub fn counters(range: Option<(u16, u16)>) -> Vec<u8> {
    match range {
        None => all(20, 0),
        Some((start, stop)) => range_header(20, 0, start, stop),
    }
}

/// The objects of FREEZE_AT_TIME: the time of the first freeze and the
/// interval of the next ones in ms, 0 = once (g50 v2, one object), then
/// the counters.
pub fn freeze_at_time(at_ms: u64, interval_ms: u32, range: Option<(u16, u16)>) -> Vec<u8> {
    let mut out = vec![50, 2, Qualifier::Count8.code(), 1];
    out.extend_from_slice(&time_octets(at_ms));
    out.extend_from_slice(&interval_ms.to_le_bytes());
    out.extend(counters(range));
    out
}

/// An event object (it carries a change, not a present value): g2, g4,
/// g11, g22, g23, g32, g42.
pub fn is_event(group: u8) -> bool {
    matches!(group, 2 | 4 | 11 | 22 | 23 | 32 | 42)
}

/// Clear IIN1.7 DEVICE_RESTART: g80 v1, index 7, value 0.
pub fn clear_restart() -> Vec<u8> {
    vec![80, 1, Qualifier::Range8.code(), 7, 7, 0x00]
}

/// `x` as the nearest single-precision float; `None` when out of its
/// range (or not a number).
#[allow(
    clippy::cast_possible_truncation,
    reason = "rounding to the nearest f32 is the conversion; out of range is refused below"
)]
pub fn single(x: f64) -> Option<f32> {
    let f = x as f32;
    f.is_finite().then_some(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The integrity poll most masters send (opendnp3's startup integrity
    /// poll; IEEE 1815-2012 §5.1.1.1.2): `3C 02 06 3C 03 06 3C 04 06 3C 01 06`.
    #[test]
    fn integrity_read_objects() {
        assert_eq!(
            class_read(true).to_vec(),
            [0x3C, 0x02, 0x06, 0x3C, 0x03, 0x06, 0x3C, 0x04, 0x06, 0x3C, 0x01, 0x06]
        );
    }

    /// Static analog inputs g30 v1 with flags, qualifier 0x00, indices 0–1,
    /// laid out after IEEE 1815-2012 A.18.1: `1E 01 00 00 01` then
    /// `01 | 39 30 00 00` (12345) and `01 | FF FF FF FF` (−1).
    #[test]
    fn analog_inputs_with_flags() {
        let p = parse(&[
            0x1E, 0x01, 0x00, 0x00, 0x01, 0x01, 0x39, 0x30, 0x00, 0x00, 0x01, 0xFF, 0xFF, 0xFF,
            0xFF,
        ]);
        assert_eq!(p.error, None);
        assert_eq!(p.items.len(), 2);
        assert_eq!(p.items[0].index, 0);
        assert_eq!(
            p.items[0].data,
            Data::Point(PointValue {
                ty: PointType::AnalogInput,
                raw: Raw::Int(12345),
                flags: Flags::ONLINE,
                time: None
            })
        );
        let Data::Point(v) = &p.items[1].data else {
            panic!()
        };
        assert_eq!(v.raw, Raw::Int(-1));
    }

    /// Packed binary inputs g1 v1 (IEEE 1815-2012 A.2.1), indices 3–12 in
    /// two octets: `01 01 00 03 0C | 05 02`: points 3 and 5 on, then 12.
    #[test]
    fn packed_binary_inputs() {
        let p = parse(&[0x01, 0x01, 0x00, 0x03, 0x0C, 0x05, 0x02]);
        assert_eq!(p.error, None);
        assert_eq!(p.items.len(), 10);
        let on: Vec<u32> = p
            .items
            .iter()
            .filter(|i| {
                matches!(
                    i.data,
                    Data::Point(PointValue {
                        raw: Raw::Bool(true),
                        ..
                    })
                )
            })
            .map(|i| i.index)
            .collect();
        assert_eq!(on, vec![3, 5, 12]);
    }

    /// Packed double-bit inputs g3 v1: four points per octet, `0x1B` =
    /// states 3, 2, 1, 0 for indices 0–3.
    #[test]
    fn packed_double_bits() {
        let p = parse(&[0x03, 0x01, 0x00, 0x00, 0x03, 0x1B]);
        let states: Vec<Raw> = p
            .items
            .iter()
            .filter_map(|i| match i.data {
                Data::Point(v) => Some(v.raw),
                _ => None,
            })
            .collect();
        assert_eq!(
            states,
            vec![
                Raw::Double(DoubleBit::Indeterminate),
                Raw::Double(DoubleBit::On),
                Raw::Double(DoubleBit::Off),
                Raw::Double(DoubleBit::Intermediate)
            ]
        );
    }

    /// An analog input event with time, g32 v7 (float, flags, time),
    /// qualifier 0x17, index 9 (IEEE 1815-2012 A.20.7), and a binary input
    /// event g2 v3 relative to a CTO g51 v1 (A.3.3, A.42.1).
    #[test]
    fn events_with_absolute_and_relative_time() {
        let mut b = vec![0x20, 0x07, 0x17, 0x01, 0x09, 0x01];
        b.extend_from_slice(&21.5f32.to_le_bytes());
        b.extend_from_slice(&time_octets(1_700_000_000_123));
        b.extend_from_slice(&[0x33, 0x01, 0x07, 0x01]);
        b.extend_from_slice(&time_octets(1_000_000));
        b.extend_from_slice(&[0x02, 0x03, 0x17, 0x01, 0x04, 0x81, 0x10, 0x00]);
        let p = parse(&b);
        assert_eq!(p.error, None);
        assert_eq!(
            p.items[0].data,
            Data::Point(PointValue {
                ty: PointType::AnalogInput,
                raw: Raw::Float(21.5),
                flags: Flags::ONLINE,
                time: Some(1_700_000_000_123)
            })
        );
        assert_eq!(p.items[0].index, 9);
        assert_eq!(
            p.items[2].data,
            Data::Point(PointValue {
                ty: PointType::BinaryInput,
                raw: Raw::Bool(true),
                flags: Flags(0x81),
                time: Some(1_000_016)
            })
        );
    }

    /// A CROB LATCH_ON for output 3 (IEEE 1815-2012 A.12.1), and its echo
    /// with status NOT_SUPPORTED (4).
    #[test]
    fn crob_and_its_echo() {
        let c = Crob::new(OpType::LatchOn, TripClose::Nul, 100, 0);
        let b = crob(3, &c);
        assert_eq!(
            b,
            [0x0C, 0x01, 0x17, 0x01, 0x03, 0x03, 0x01, 0x64, 0, 0, 0, 0, 0, 0, 0, 0x00]
        );
        let mut echo = b.clone();
        if let Some(last) = echo.last_mut() {
            *last = 4;
        }
        let p = parse(&echo);
        assert_eq!(
            p.items[0].data,
            Data::Crob(Crob {
                status: Ok(CommandStatus::NotSupported),
                ..c
            })
        );
        // CLOSE + PULSE_ON, queue: 0x51; an unknown op type is kept as it came
        let close = Crob {
            queue: true,
            ..Crob::new(OpType::PulseOn, TripClose::Close, 0, 0)
        };
        assert_eq!(close.code(), 0x51);
        let mut odd = crob(1, &close);
        odd[5] = 0x8F;
        odd[15] = 200;
        let Data::Crob(back) = parse(&odd).items[0].data else {
            panic!()
        };
        assert_eq!(back.op, Err(0x0F));
        assert_eq!(back.tcc, Ok(TripClose::Trip));
        assert!(!back.queue);
        assert_eq!(back.status, Err(200));
        assert_eq!(back.code(), 0x8F);
        // a two-octet index
        assert_eq!(
            &crob(300, &c)[..7],
            &[0x0C, 0x01, 0x28, 0x01, 0x00, 0x2C, 0x01]
        );
    }

    #[test]
    fn analog_command_round_trip() {
        let b = analog_command(2, AnalogCommand::Float32(12.5));
        let p = parse(&b);
        assert_eq!(
            p.items[0].data,
            Data::Analog {
                command: AnalogCommand::Float32(12.5),
                status: Ok(CommandStatus::Success)
            }
        );
        assert_eq!(p.items[0].index, 2);
    }

    /// Device attributes g0: v250 product name (visible string) and v240
    /// maximum transmit fragment size (unsigned, 2 octets), each qualifier
    /// 0x00 range 0–0 (IEEE 1815-2012 A.1).
    #[test]
    fn device_attributes() {
        let mut b = vec![0x00, 0xFA, 0x00, 0x00, 0x00, 0x01, 0x03];
        b.extend_from_slice(b"Sim");
        b.extend_from_slice(&[0x00, 0xF0, 0x00, 0x00, 0x00, 0x02, 0x02, 0x00, 0x08]);
        let p = parse(&b);
        assert_eq!(p.error, None);
        assert_eq!(p.items[0].data, Data::Attr(Attr::Text("Sim".into())));
        assert_eq!(p.items[0].variation, 250);
        assert_eq!(p.items[1].data, Data::Attr(Attr::UInt(2048)));
    }

    #[test]
    fn errors_keep_what_parsed() {
        let p = parse(&[
            0x1E, 0x04, 0x00, 0x00, 0x00, 0x05, 0x00, 0x63, 0x09, 0x00, 0x00, 0x00,
        ]);
        assert_eq!(p.items.len(), 1);
        assert_eq!(p.error, Some(ObjError::Unknown(0x63, 0x09)));
        let p = parse(&[0x1E, 0x01, 0x00, 0x00, 0x01, 0x01]);
        assert_eq!(p.error, Some(ObjError::Truncated(0x1E, 0x01)));
        let p = parse(&[0x1E, 0x01, 0x00, 0x05, 0x01]);
        assert_eq!(p.error, Some(ObjError::Range(5, 1)));
        let p = parse(&[0x1E, 0x01, 0x42]);
        assert_eq!(p.error, Some(ObjError::Qualifier(0x42)));
    }

    #[test]
    fn requests() {
        assert_eq!(range_header(10, 0, 3, 3), [10, 0, 0x00, 3, 3]);
        assert_eq!(
            range_header(40, 0, 300, 300),
            [40, 0, 0x01, 0x2C, 0x01, 0x2C, 0x01]
        );
        assert_eq!(clear_restart(), [0x50, 0x01, 0x00, 0x07, 0x07, 0x00]);
        let t = time_write(1, 0x0102_0304_0506);
        assert_eq!(
            t,
            [0x32, 0x01, 0x07, 0x01, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01]
        );
        assert_eq!(parse(&t).items[0].data, Data::Time(0x0102_0304_0506));
    }

    #[test]
    fn flags_text() {
        assert_eq!(Flags(0x05).text(PointType::AnalogInput), "ONLINE,COMM_LOST");
        assert_eq!(Flags(0x81).text(PointType::BinaryInput), "ONLINE");
        assert_eq!(Flags(0x21).text(PointType::Counter), "ONLINE,ROLLOVER");
        assert_eq!(Flags(0).text(PointType::Counter), "");
        assert!(Flags(0x05).online() && Flags(0x05).comm_lost());
        assert!(!Flags(0x80).online());
    }
}
