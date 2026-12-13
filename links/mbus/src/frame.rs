//! M-Bus link layer frames (EN 13757-2, FT 1.2 of IEC 60870-5-1/-2):
//!
//! ```text
//! E5                                   single character (acknowledge)
//! 10 C A CS 16                         short frame
//! 68 L L 68 C A CI CS 16               control frame (L = 3)
//! 68 L L 68 C A CI data… CS 16         long frame
//! ```
//!
//! `CS` is the sum of the bytes from `C` to the last data byte, modulo 256;
//! `L` counts the bytes from `C` to the last data byte. [`parse`] reads one
//! frame from the start of a buffer and says how many bytes it took, so a
//! reader skips garbage before a start byte and waits for the rest of a
//! frame that came in parts.

/// The single character: the acknowledge of a slave.
pub const ACK: u8 = 0xE5;
pub const START_SHORT: u8 = 0x10;
pub const START_LONG: u8 = 0x68;
pub const STOP: u8 = 0x16;

/// The address of the network layer: the slave selected by its secondary
/// address answers it.
pub const ADDR_NETWORK: u8 = 0xFD;
/// Primary addresses a slave may have (251–255 are reserved).
pub const MAX_PRIMARY: u8 = 250;

/// The frame count bit of a request's C field.
const FCB: u8 = 0x20;
/// The access demand bit of a RSP_UD's C field.
const ACD: u8 = 0x20;
/// The data flow control bit of a RSP_UD's C field.
const DFC: u8 = 0x10;

/// The C field of a frame: what it asks or answers. Coded only at the
/// frame's edge ([`Control::of`], [`Control::code`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// `SND_NKE` (40): initialise the slave (reset its FCB and telegram
    /// counter).
    SndNke,
    /// `SND_UD` (53, 73 with the FCB): send user data to the slave.
    SndUd { fcb: bool },
    /// `REQ_UD2` (5B, 7B with the FCB): request class 2 data (the meter's
    /// readout).
    ReqUd2 { fcb: bool },
    /// `RSP_UD` (08): the slave's answer with user data, with its access
    /// demand and data flow control bits.
    RspUd { acd: bool, dfc: bool },
    /// Any other C field, as on the wire.
    Other(u8),
}

impl Control {
    const SND_NKE: u8 = 0x40;
    const SND_UD: u8 = 0x53;
    const REQ_UD2: u8 = 0x5B;
    const RSP_UD: u8 = 0x08;

    /// The C field of `c`.
    pub fn of(c: u8) -> Control {
        let fcb = c & FCB != 0;
        match c {
            Self::SND_NKE => Control::SndNke,
            _ if c & !FCB == Self::SND_UD => Control::SndUd { fcb },
            _ if c & !FCB == Self::REQ_UD2 => Control::ReqUd2 { fcb },
            _ if c & !(ACD | DFC) == Self::RSP_UD => Control::RspUd {
                acd: c & ACD != 0,
                dfc: c & DFC != 0,
            },
            _ => Control::Other(c),
        }
    }

    /// The byte on the wire.
    pub fn code(self) -> u8 {
        let bit = |on: bool, b: u8| if on { b } else { 0 };
        match self {
            Control::SndNke => Self::SND_NKE,
            Control::SndUd { fcb } => Self::SND_UD | bit(fcb, FCB),
            Control::ReqUd2 { fcb } => Self::REQ_UD2 | bit(fcb, FCB),
            Control::RspUd { acd, dfc } => Self::RSP_UD | bit(acd, ACD) | bit(dfc, DFC),
            Control::Other(c) => c,
        }
    }
}

/// The CI field of a long frame: what its data are. Coded only at the
/// frame's edge ([`Ci::of`], [`Ci::code`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ci {
    /// SND_UD 50: application reset.
    Reset,
    /// SND_UD 51: data send (a record to write; set primary address).
    Data,
    /// SND_UD 52: select by secondary address.
    Select,
    /// RSP_UD 72 / 76: variable data with the long header (12 bytes);
    /// `msb`: numbers most significant byte first (76).
    Long { msb: bool },
    /// RSP_UD 7A: variable data with the short header (4 bytes).
    Short,
    /// Any other CI, as on the wire.
    Other(u8),
}

impl Ci {
    const RESET: u8 = 0x50;
    const DATA: u8 = 0x51;
    const SELECT: u8 = 0x52;
    const LONG: u8 = 0x72;
    const LONG_MSB: u8 = 0x76;
    const SHORT: u8 = 0x7A;

    /// The CI of `ci`.
    pub fn of(ci: u8) -> Ci {
        match ci {
            Self::RESET => Ci::Reset,
            Self::DATA => Ci::Data,
            Self::SELECT => Ci::Select,
            Self::LONG => Ci::Long { msb: false },
            Self::LONG_MSB => Ci::Long { msb: true },
            Self::SHORT => Ci::Short,
            other => Ci::Other(other),
        }
    }

    /// The byte on the wire.
    pub fn code(self) -> u8 {
        match self {
            Ci::Reset => Self::RESET,
            Ci::Data => Self::DATA,
            Ci::Select => Self::SELECT,
            Ci::Long { msb: false } => Self::LONG,
            Ci::Long { msb: true } => Self::LONG_MSB,
            Ci::Short => Self::SHORT,
            Ci::Other(ci) => ci,
        }
    }
}

/// Largest `L` of a long frame.
pub const MAX_LEN: usize = 255;

/// One frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    /// `E5`.
    Ack,
    /// `10 C A CS 16`.
    Short { c: Control, a: u8 },
    /// `68 L L 68 C A CI data CS 16`; a control frame has no data.
    Long {
        c: Control,
        a: u8,
        ci: Ci,
        data: Vec<u8>,
    },
}

/// What a frame is, for an error that names one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameKind {
    Ack,
    Short,
    Long,
    RspUd,
}

impl std::fmt::Display for FrameKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            FrameKind::Ack => "an acknowledge",
            FrameKind::Short => "a short frame",
            FrameKind::Long => "a long frame",
            FrameKind::RspUd => "RSP_UD",
        })
    }
}

/// Why bytes at the start of a buffer are no frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FrameError {
    #[error("no start byte")]
    Garbage,
    #[error("the two lengths of a long frame differ")]
    Length,
    #[error("wrong checksum")]
    Checksum,
    #[error("no stop byte")]
    Stop,
    #[error("the frame ended early")]
    Truncated,
}

/// What the start of a buffer holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parsed {
    /// A frame and the bytes it took.
    Frame(Frame, usize),
    /// The start of a frame: at least this many bytes in all are needed.
    Need(usize),
    /// No frame: drop this many bytes and look again.
    Bad(FrameError, usize),
}

/// The checksum of `bytes`.
pub fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |s, b| s.wrapping_add(*b))
}

impl Frame {
    /// A short frame.
    pub fn short(c: Control, a: u8) -> Frame {
        Frame::Short { c, a }
    }

    /// What the frame is.
    pub fn kind(&self) -> FrameKind {
        match self {
            Frame::Ack => FrameKind::Ack,
            Frame::Short { .. } => FrameKind::Short,
            Frame::Long {
                c: Control::RspUd { .. },
                ..
            } => FrameKind::RspUd,
            Frame::Long { .. } => FrameKind::Long,
        }
    }

    /// The frame's bytes. `None` for a long frame whose data is too long.
    pub fn encode(&self) -> Option<Vec<u8>> {
        match self {
            Frame::Ack => Some(vec![ACK]),
            Frame::Short { c, a } => {
                let c = c.code();
                Some(vec![START_SHORT, c, *a, checksum(&[c, *a]), STOP])
            }
            Frame::Long { c, a, ci, data } => {
                let len = u8::try_from(data.len().checked_add(3)?).ok()?;
                let mut out = Vec::with_capacity(data.len() + 9);
                out.extend_from_slice(&[START_LONG, len, len, START_LONG, c.code(), *a, ci.code()]);
                out.extend_from_slice(data);
                let cs = checksum(out.get(4..)?);
                out.extend_from_slice(&[cs, STOP]);
                Some(out)
            }
        }
    }
}

/// Where the next byte that may start a frame is in `buf`, from `from`;
/// the end of `buf` when there is none.
fn next_start(buf: &[u8], from: usize) -> usize {
    buf.get(from..)
        .and_then(|rest| {
            rest.iter()
                .position(|b| matches!(*b, ACK | START_SHORT | START_LONG))
        })
        .map_or(buf.len(), |at| from + at)
}

/// Read one frame from the start of `buf`. Bytes that start no frame are
/// dropped up to the next possible start byte at once.
pub fn parse(buf: &[u8]) -> Parsed {
    let Some(&first) = buf.first() else {
        return Parsed::Need(1);
    };
    match first {
        ACK => Parsed::Frame(Frame::Ack, 1),
        START_SHORT => short(buf),
        START_LONG => long(buf),
        _ => Parsed::Bad(FrameError::Garbage, next_start(buf, 1)),
    }
}

fn short(buf: &[u8]) -> Parsed {
    let Some(&[_, c, a, cs, stop]) = buf.get(..5).and_then(|b| <&[u8; 5]>::try_from(b).ok()) else {
        return Parsed::Need(5);
    };
    if checksum(&[c, a]) != cs {
        return Parsed::Bad(FrameError::Checksum, 5);
    }
    if stop != STOP {
        return Parsed::Bad(FrameError::Stop, 5);
    }
    Parsed::Frame(
        Frame::Short {
            c: Control::of(c),
            a,
        },
        5,
    )
}

fn long(buf: &[u8]) -> Parsed {
    let Some(&[_, l1, l2, start2]) = buf.get(..4).and_then(|b| <&[u8; 4]>::try_from(b).ok()) else {
        return Parsed::Need(4);
    };
    if l1 != l2 || start2 != START_LONG || usize::from(l1) < 3 {
        // not a frame: look for the next start byte after this one
        return Parsed::Bad(FrameError::Length, next_start(buf, 1));
    }
    let len = usize::from(l1);
    let total = len + 6;
    let Some(frame) = buf.get(..total) else {
        return Parsed::Need(total);
    };
    let (Some(body), Some(&cs), Some(&stop)) = (
        frame.get(4..4 + len),
        frame.get(4 + len),
        frame.get(5 + len),
    ) else {
        return Parsed::Need(total);
    };
    if checksum(body) != cs {
        return Parsed::Bad(FrameError::Checksum, total);
    }
    if stop != STOP {
        return Parsed::Bad(FrameError::Stop, total);
    }
    let [c, a, ci, data @ ..] = body else {
        return Parsed::Bad(FrameError::Length, total);
    };
    Parsed::Frame(
        Frame::Long {
            c: Control::of(*c),
            a: *a,
            ci: Ci::of(*ci),
            // the one copy of the data: the telegram's records take it over
            data: data.to_vec(),
        },
        total,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        wyrm_core::hex::decode(&s.replace(' ', "")).unwrap()
    }

    /// REQ_UD2 to primary address 1 with and without FCB, SND_NKE to 1:
    /// the short frames of EN 13757-2 (and of every M-Bus master trace).
    #[test]
    fn short_frames() {
        assert_eq!(
            Frame::short(Control::ReqUd2 { fcb: false }, 1)
                .encode()
                .unwrap(),
            hex("10 5B 01 5C 16")
        );
        assert_eq!(
            Frame::short(Control::ReqUd2 { fcb: true }, 1)
                .encode()
                .unwrap(),
            hex("10 7B 01 7C 16")
        );
        assert_eq!(
            Frame::short(Control::SndNke, 1).encode().unwrap(),
            hex("10 40 01 41 16")
        );
        assert_eq!(
            parse(&hex("10 7B FD 78 16")),
            Parsed::Frame(Frame::short(Control::ReqUd2 { fcb: true }, 0xFD), 5)
        );
    }

    /// The RSP_UD example of the M-Bus documentation (m-bus.com, "Variable
    /// Data Structure", the example of EN 1434-3 / EN 13757-3): address 2,
    /// identification 12345678, three records.
    #[test]
    fn long_frame_of_the_documentation() {
        let bytes = hex("68 1F 1F 68 08 02 72 78 56 34 12 24 40 01 07 55 00 00 00 \
             03 13 15 31 00 DA 02 3B 13 01 8B 60 04 37 18 02 18 16");
        let Parsed::Frame(Frame::Long { c, a, ci, data }, used) = parse(&bytes) else {
            panic!("{:?}", parse(&bytes))
        };
        assert_eq!(
            (c, a, ci, used),
            (
                Control::RspUd {
                    acd: false,
                    dfc: false
                },
                0x02,
                Ci::Long { msb: false },
                bytes.len()
            )
        );
        assert_eq!(data.len(), 28);
        let again = Frame::Long { c, a, ci, data }.encode().unwrap();
        assert_eq!(again, bytes);
    }

    /// The selection frame of a secondary address (EN 13757-3 §11.4):
    /// SND_UD to 253, CI 52, identification 12345678, wildcards elsewhere.
    #[test]
    fn selection_frame() {
        let f = Frame::Long {
            c: Control::SndUd { fcb: false },
            a: ADDR_NETWORK,
            ci: Ci::Select,
            data: hex("78 56 34 12 FF FF FF FF"),
        };
        assert_eq!(
            f.encode().unwrap(),
            hex("68 0B 0B 68 53 FD 52 78 56 34 12 FF FF FF FF B2 16")
        );
    }

    #[test]
    fn partial_garbage_and_broken_frames() {
        let bytes = hex("68 1F 1F 68 08 02 72 78");
        assert_eq!(parse(&bytes), Parsed::Need(0x1F + 6));
        assert_eq!(parse(&hex("10 5B")), Parsed::Need(5));
        assert_eq!(parse(&[]), Parsed::Need(1));
        assert_eq!(parse(&hex("00 E5")), Parsed::Bad(FrameError::Garbage, 1));
        // a run of noise goes in one step, up to the next possible start
        assert_eq!(
            parse(&hex("00 FF 7E 13 00 37 10 5B")),
            Parsed::Bad(FrameError::Garbage, 6)
        );
        assert_eq!(
            parse(&hex("00 FF 7E 13")),
            Parsed::Bad(FrameError::Garbage, 4)
        );
        assert_eq!(
            parse(&hex("10 5B 01 5D 16")),
            Parsed::Bad(FrameError::Checksum, 5)
        );
        assert_eq!(
            parse(&hex("10 5B 01 5C 17")),
            Parsed::Bad(FrameError::Stop, 5)
        );
        assert_eq!(
            parse(&hex("68 04 05 68")),
            Parsed::Bad(FrameError::Length, 3)
        );
        assert_eq!(
            parse(&hex("68 03 03 68 53 FD 50 A1 16")),
            Parsed::Bad(FrameError::Checksum, 9)
        );
        assert_eq!(
            parse(&hex("68 03 03 68 53 FD 50 A0 16")),
            Parsed::Frame(
                Frame::Long {
                    c: Control::SndUd { fcb: false },
                    a: 0xFD,
                    ci: Ci::Reset,
                    data: vec![]
                },
                9
            )
        );
        assert!(matches!(Control::of(0x08), Control::RspUd { .. }));
        assert_eq!(
            Control::of(0x38),
            Control::RspUd {
                acd: true,
                dfc: true
            }
        );
        assert_eq!(Control::of(0x7B), Control::ReqUd2 { fcb: true });
        assert_eq!(Control::of(0x73), Control::SndUd { fcb: true });
        assert_eq!(Control::of(0x5A), Control::Other(0x5A));
        // every C field and CI comes back as the same byte
        for b in 0..=u8::MAX {
            assert_eq!(Control::of(b).code(), b);
            assert_eq!(Ci::of(b).code(), b);
        }
        assert_eq!(Ci::of(0x76), Ci::Long { msb: true });
    }
}
