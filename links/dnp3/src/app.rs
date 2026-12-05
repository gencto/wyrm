//! DNP3 application layer (IEEE 1815-2012 §4.2): fragment headers,
//! function codes, internal indications.
//!
//! ```text
//! request:  AC | FC | objects…
//! response: AC | FC | IIN1 | IIN2 | objects…
//! AC = FIR | FIN | CON | UNS | SEQ(4)
//! ```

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
        ColdRestart = 0x0D => "COLD_RESTART",
        WarmRestart = 0x0E => "WARM_RESTART",
        EnableUnsolicited = 0x14 => "ENABLE_UNSOLICITED",
        DisableUnsolicited = 0x15 => "DISABLE_UNSOLICITED",
        DelayMeasure = 0x17 => "DELAY_MEASURE",
        RecordCurrentTime = 0x18 => "RECORD_CURRENT_TIME",
        Response = 0x81 => "RESPONSE",
        UnsolicitedResponse = 0x82 => "UNSOLICITED_RESPONSE",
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

/// The name of a command status code (one this link does not know as
/// `STATUS_<n>`).
pub fn status_name(code: u8) -> String {
    match CommandStatus::try_from(code) {
        Ok(s) => s.name().to_owned(),
        Err(n) => format!("STATUS_{n}"),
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

/// Internal indications: IIN1 in the low octet, IIN2 in the high one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Iin(pub u16);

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
    pub const CLASS_EVENTS: u16 = 0x000E;
    pub const NEED_TIME: u16 = 0x0010;
    pub const DEVICE_RESTART: u16 = 0x0080;
    pub const NO_FUNC_CODE_SUPPORT: u16 = 0x0100;
    pub const OBJECT_UNKNOWN: u16 = 0x0200;
    pub const PARAMETER_ERROR: u16 = 0x0400;
    /// The bits that say a request was not done as asked.
    pub const ERRORS: u16 =
        Self::NO_FUNC_CODE_SUPPORT | Self::OBJECT_UNKNOWN | Self::PARAMETER_ERROR;

    pub fn from_octets(iin1: u8, iin2: u8) -> Self {
        Iin(u16::from_le_bytes([iin1, iin2]))
    }

    pub fn octets(self) -> [u8; 2] {
        self.0.to_le_bytes()
    }

    pub fn has(self, bits: u16) -> bool {
        self.0 & bits != 0
    }

    /// The names of the bits that are set.
    pub fn names(self) -> Vec<&'static str> {
        IinBit::ALL
            .iter()
            .filter(|b| self.0 & (1u16 << b.code()) != 0)
            .map(|b| b.name())
            .collect()
    }
}

/// A request fragment: control, function, objects.
pub fn request(seq: u8, f: Function, objects: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(objects.len() + 2);
    out.push(Control::single(seq).byte());
    out.push(f.code());
    out.extend_from_slice(objects);
    out
}

/// A confirm of a response (`uns` for an unsolicited one).
pub fn confirm(seq: u8, uns: bool) -> Vec<u8> {
    let mut c = Control::single(seq);
    c.uns = uns;
    vec![c.byte(), Function::Confirm.code()]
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
        Ok(f @ (Function::Response | Function::UnsolicitedResponse)) => f,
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
    /// The function code (one this link may not know).
    pub function: u8,
    pub objects: &'a [u8],
}

pub fn parse_request(apdu: &[u8]) -> Result<Request<'_>, FragmentError> {
    let [ac, fc, objects @ ..] = apdu else {
        return Err(FragmentError::Short(apdu.len()));
    };
    Ok(Request {
        control: Control::from_byte(*ac),
        function: *fc,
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
        assert!(r.iin.has(Iin::DEVICE_RESTART));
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
        assert_eq!(status_name(0), "SUCCESS");
        assert_eq!(status_name(4), "NOT_SUPPORTED");
        assert_eq!(status_name(99), "STATUS_99");
    }
}
