//! DNP3 application layer (IEEE 1815-2012 §4.2): fragment headers,
//! function codes, internal indications.
//!
//! ```text
//! request:  AC | FC | objects…
//! response: AC | FC | IIN1 | IIN2 | objects…
//! AC = FIR | FIN | CON | UNS | SEQ(4)
//! ```

use std::borrow::Cow;
use std::ops::{BitAnd, BitOr, BitOrAssign};

wyrm_core::wire_enum! {
    /// Application function codes.
    pub enum Function {
        Confirm = 0x00 => "CONFIRM",
        Read = 0x01 => "READ",
        Write = 0x02 => "WRITE",
        Select = 0x03 => "SELECT",
        Operate = 0x04 => "OPERATE",
        DirectOperate = 0x05 => "DIRECT_OPERATE",
        DirectOperateNoAck = 0x06 => "DIRECT_OPERATE_NR",
        ImmedFreeze = 0x07 => "IMMED_FREEZE",
        ImmedFreezeNoAck = 0x08 => "IMMED_FREEZE_NR",
        FreezeClear = 0x09 => "FREEZE_CLEAR",
        FreezeClearNoAck = 0x0A => "FREEZE_CLEAR_NR",
        FreezeAtTime = 0x0B => "FREEZE_AT_TIME",
        FreezeAtTimeNoAck = 0x0C => "FREEZE_AT_TIME_NR",
        ColdRestart = 0x0D => "COLD_RESTART",
        WarmRestart = 0x0E => "WARM_RESTART",
        EnableUnsolicited = 0x14 => "ENABLE_UNSOLICITED",
        DisableUnsolicited = 0x15 => "DISABLE_UNSOLICITED",
        DelayMeasure = 0x17 => "DELAY_MEASURE",
        RecordCurrentTime = 0x18 => "RECORD_CURRENT_TIME",
        /// Secure Authentication (IEEE 1815-2012 §7): a master's g120
        /// request (challenge reply, key status request, key change).
        AuthRequest = 0x20 => "AUTH_REQUEST",
        AuthRequestNoAck = 0x21 => "AUTH_REQUEST_NO_ACK",
        Response = 0x81 => "RESPONSE",
        UnsolicitedResponse = 0x82 => "UNSOLICITED_RESPONSE",
        /// Secure Authentication: an outstation's challenge, key status
        /// or error (g120).
        AuthResponse = 0x83 => "AUTH_RESPONSE",
    }
}

wyrm_core::wire_enum! {
    /// Status of a control command (CROB, analog output), IEEE 1815-2012
    /// Table 11-14.
    pub enum CommandStatus {
        Success = 0 => "SUCCESS",
        Timeout = 1 => "TIMEOUT",
        NoSelect = 2 => "NO_SELECT",
        FormatError = 3 => "FORMAT_ERROR",
        NotSupported = 4 => "NOT_SUPPORTED",
        AlreadyActive = 5 => "ALREADY_ACTIVE",
        HardwareError = 6 => "HARDWARE_ERROR",
        Local = 7 => "LOCAL",
        TooManyObjs = 8 => "TOO_MANY_OBJS",
        NotAuthorized = 9 => "NOT_AUTHORIZED",
        AutomationInhibit = 10 => "AUTOMATION_INHIBIT",
        ProcessingLimited = 11 => "PROCESSING_LIMITED",
        OutOfRange = 12 => "OUT_OF_RANGE",
        DownstreamLocal = 13 => "DOWNSTREAM_LOCAL",
        AlreadyComplete = 14 => "ALREADY_COMPLETE",
        Blocked = 15 => "BLOCKED",
        Canceled = 16 => "CANCELLED",
        BlockedOtherMaster = 17 => "BLOCKED_OTHER_MASTER",
        DownstreamFail = 18 => "DOWNSTREAM_FAIL",
        NonParticipating = 126 => "NON_PARTICIPATING",
        Undefined = 127 => "UNDEFINED",
    }
}

/// The name of a command status as an echo carries it (a code this link
/// does not know as `STATUS_<n>`).
pub fn status_name(status: Result<CommandStatus, u8>) -> Cow<'static, str> {
    match status {
        Ok(s) => Cow::Borrowed(s.name()),
        Err(n) => Cow::Owned(format!("STATUS_{n}")),
    }
}

/// The octet of a command status as an echo carries it.
pub fn status_code(status: Result<CommandStatus, u8>) -> u8 {
    match status {
        Ok(s) => s.code(),
        Err(n) => n,
    }
}

/// The application control octet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Control {
    pub fir: bool,
    pub fin: bool,
    pub con: bool,
    pub uns: bool,
    /// 4 bits.
    pub seq: u8,
}

impl Control {
    /// A single-fragment request or confirm.
    pub fn single(seq: u8) -> Self {
        Control {
            fir: true,
            fin: true,
            con: false,
            uns: false,
            seq: seq & 0x0F,
        }
    }

    pub fn byte(self) -> u8 {
        let bit = |on: bool, b: u8| if on { b } else { 0 };
        bit(self.fir, 0x80)
            | bit(self.fin, 0x40)
            | bit(self.con, 0x20)
            | bit(self.uns, 0x10)
            | (self.seq & 0x0F)
    }

    pub fn from_byte(b: u8) -> Self {
        Control {
            fir: b & 0x80 != 0,
            fin: b & 0x40 != 0,
            con: b & 0x20 != 0,
            uns: b & 0x10 != 0,
            seq: b & 0x0F,
        }
    }
}

/// Internal indications: IIN1 in the low octet, IIN2 in the high one. A
/// set of [`IinBit`]s.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Iin(u16);

wyrm_core::wire_enum! {
    /// The IIN bits by their number (IIN1.0 is 0, IIN2.0 is 8).
    pub enum IinBit {
        Broadcast = 0 => "BROADCAST",
        Class1Events = 1 => "CLASS_1_EVENTS",
        Class2Events = 2 => "CLASS_2_EVENTS",
        Class3Events = 3 => "CLASS_3_EVENTS",
        NeedTime = 4 => "NEED_TIME",
        LocalControl = 5 => "LOCAL_CONTROL",
        DeviceTrouble = 6 => "DEVICE_TROUBLE",
        DeviceRestart = 7 => "DEVICE_RESTART",
        NoFuncCodeSupport = 8 => "NO_FUNC_CODE_SUPPORT",
        ObjectUnknown = 9 => "OBJECT_UNKNOWN",
        ParameterError = 10 => "PARAMETER_ERROR",
        EventBufferOverflow = 11 => "EVENT_BUFFER_OVERFLOW",
        AlreadyExecuting = 12 => "ALREADY_EXECUTING",
        ConfigCorrupt = 13 => "CONFIG_CORRUPT",
        Reserved2 = 14 => "RESERVED_2",
        Reserved1 = 15 => "RESERVED_1",
    }
}

impl Iin {
    /// No bit set.
    pub const NONE: Iin = Iin(0);
    /// Events of class 1, 2 or 3 wait.
    pub const CLASS_EVENTS: Iin = Iin::of(&[
        IinBit::Class1Events,
        IinBit::Class2Events,
        IinBit::Class3Events,
    ]);
    /// The bits that say a request was not done as asked.
    pub const ERRORS: Iin = Iin::of(&[
        IinBit::NoFuncCodeSupport,
        IinBit::ObjectUnknown,
        IinBit::ParameterError,
    ]);

    /// The set of `bits`.
    pub const fn of(bits: &[IinBit]) -> Iin {
        let mut set = 0u16;
        let mut i = 0;
        while i < bits.len() {
            set |= 1 << bits[i].code();
            i += 1;
        }
        Iin(set)
    }

    pub fn from_octets(iin1: u8, iin2: u8) -> Self {
        Iin(u16::from_le_bytes([iin1, iin2]))
    }

    pub fn octets(self) -> [u8; 2] {
        self.0.to_le_bytes()
    }

    pub fn contains(self, bit: IinBit) -> bool {
        self.0 & (1 << bit.code()) != 0
    }

    /// Any bit of `bits` is set.
    pub fn intersects(self, bits: Iin) -> bool {
        self.0 & bits.0 != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn insert(&mut self, bit: IinBit) {
        *self |= Iin::from(bit);
    }

    pub fn remove(&mut self, bits: Iin) {
        self.0 &= !bits.0;
    }

    /// The bits that are set.
    pub fn bits(self) -> impl Iterator<Item = IinBit> {
        IinBit::ALL
            .iter()
            .copied()
            .filter(move |b| self.contains(*b))
    }

    /// The names of the bits that are set.
    pub fn names(self) -> Vec<&'static str> {
        self.bits().map(IinBit::name).collect()
    }
}

impl From<IinBit> for Iin {
    fn from(bit: IinBit) -> Iin {
        Iin::of(&[bit])
    }
}

impl BitOr for Iin {
    type Output = Iin;
    fn bitor(self, other: Iin) -> Iin {
        Iin(self.0 | other.0)
    }
}

impl BitOr<IinBit> for Iin {
    type Output = Iin;
    fn bitor(self, bit: IinBit) -> Iin {
        self | Iin::from(bit)
    }
}

impl BitOrAssign for Iin {
    fn bitor_assign(&mut self, other: Iin) {
        self.0 |= other.0;
    }
}

impl BitAnd for Iin {
    type Output = Iin;
    fn bitand(self, other: Iin) -> Iin {
        Iin(self.0 & other.0)
    }
}

/// A request fragment: control, function, objects.
pub fn request(seq: u8, f: Function, objects: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(objects.len() + 2);
    write_request(&mut out, seq, f, objects);
    out
}

/// Append a request fragment to `out`.
pub fn write_request(out: &mut Vec<u8>, seq: u8, f: Function, objects: &[u8]) {
    out.push(Control::single(seq).byte());
    out.push(f.code());
    out.extend_from_slice(objects);
}

/// A confirm of a response (`uns` for an unsolicited one).
pub fn confirm(seq: u8, uns: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(2);
    write_confirm(&mut out, seq, uns);
    out
}

/// Append a confirm of a response to `out`.
pub fn write_confirm(out: &mut Vec<u8>, seq: u8, uns: bool) {
    let mut c = Control::single(seq);
    c.uns = uns;
    out.extend_from_slice(&[c.byte(), Function::Confirm.code()]);
}

/// A response fragment as received.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response<'a> {
    pub control: Control,
    pub function: Function,
    pub iin: Iin,
    pub objects: &'a [u8],
}

/// Why a fragment is no response this master takes.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FragmentError {
    #[error("fragment of {0} octets is too short")]
    Short(usize),
    #[error("function {0:#04x} is no response")]
    NotResponse(u8),
}

/// Read a response or unsolicited response header.
pub fn parse_response(apdu: &[u8]) -> Result<Response<'_>, FragmentError> {
    let [ac, fc, iin1, iin2, objects @ ..] = apdu else {
        return Err(FragmentError::Short(apdu.len()));
    };
    let function = match Function::try_from(*fc) {
        Ok(f @ (Function::Response | Function::UnsolicitedResponse | Function::AuthResponse)) => f,
        _ => return Err(FragmentError::NotResponse(*fc)),
    };
    Ok(Response {
        control: Control::from_byte(*ac),
        function,
        iin: Iin::from_octets(*iin1, *iin2),
        objects,
    })
}

/// A request fragment as an outstation receives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request<'a> {
    pub control: Control,
    /// The function (`Err`: a code this link does not know).
    pub function: Result<Function, u8>,
    pub objects: &'a [u8],
}

pub fn parse_request(apdu: &[u8]) -> Result<Request<'_>, FragmentError> {
    let [ac, fc, objects @ ..] = apdu else {
        return Err(FragmentError::Short(apdu.len()));
    };
    Ok(Request {
        control: Control::from_byte(*ac),
        function: Function::try_from(*fc),
        objects,
    })
}

/// A response header (outstation side).
pub fn response(control: Control, f: Function, iin: Iin, objects: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(objects.len() + 4);
    out.push(control.byte());
    out.push(f.code());
    out.extend_from_slice(&iin.octets());
    out.extend_from_slice(objects);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_octets() {
        assert_eq!(Control::single(3).byte(), 0xC3);
        let c = Control::from_byte(0xF5);
        assert!(c.fir && c.fin && c.con && c.uns);
        assert_eq!(c.seq, 5);
        assert_eq!(confirm(5, true), vec![0xD5, 0x00]);
    }

    /// A null unsolicited response with DEVICE_RESTART, as an outstation
    /// sends it at start (IEEE 1815-2012 §5.1.1.1.1): `F0 82 80 00`.
    #[test]
    fn null_unsolicited_response() {
        let r = parse_response(&[0xF0, 0x82, 0x80, 0x00]).unwrap();
        assert_eq!(r.function, Function::UnsolicitedResponse);
        assert!(r.control.con && r.control.uns);
        assert!(r.iin.contains(IinBit::DeviceRestart));
        assert!(!r.iin.intersects(Iin::ERRORS));
        assert_eq!(r.iin.names(), vec!["DEVICE_RESTART"]);
        assert!(r.objects.is_empty());
        assert_eq!(parse_response(&[0xC0, 0x01]), Err(FragmentError::Short(2)));
        assert_eq!(
            parse_response(&[0xC0, 0x01, 0, 0]),
            Err(FragmentError::NotResponse(1))
        );
    }

    #[test]
    fn status_names() {
        assert_eq!(status_name(CommandStatus::try_from(0)), "SUCCESS");
        assert_eq!(status_name(CommandStatus::try_from(4)), "NOT_SUPPORTED");
        assert_eq!(status_name(CommandStatus::try_from(99)), "STATUS_99");
        assert_eq!(status_code(CommandStatus::try_from(99)), 99);
    }

    #[test]
    fn iin_sets() {
        let mut iin = Iin::from_octets(0x82, 0x04);
        assert!(iin.contains(IinBit::DeviceRestart));
        assert!(iin.contains(IinBit::Class1Events));
        assert!(iin.intersects(Iin::CLASS_EVENTS));
        assert_eq!((iin & Iin::ERRORS).names(), vec!["PARAMETER_ERROR"]);
        iin.remove(IinBit::DeviceRestart.into());
        assert_eq!(iin.octets(), [0x02, 0x04]);
        assert_eq!(
            (Iin::NONE | IinBit::NeedTime).octets(),
            [0x10, 0x00],
            "IIN1.4"
        );
        assert_eq!(Iin::ERRORS.octets(), [0x00, 0x07]);
    }
}
