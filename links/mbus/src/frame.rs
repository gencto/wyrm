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

/// C field: initialise the slave (reset its FCB and telegram counter).
pub const SND_NKE: u8 = 0x40;
/// C field: send user data to the slave.
pub const SND_UD: u8 = 0x53;
/// C field: request class 2 data (the meter's readout).
pub const REQ_UD2: u8 = 0x5B;
/// C field: the slave's answer with user data (without ACD/DFC).
pub const RSP_UD: u8 = 0x08;
/// The frame count bit of a request.
pub const FCB: u8 = 0x20;

/// CI of a SND_UD: application reset.
pub const CI_RESET: u8 = 0x50;
/// CI of a SND_UD: data send (a record to write; set primary address).
pub const CI_DATA: u8 = 0x51;
/// CI of a SND_UD: select by secondary address.
pub const CI_SELECT: u8 = 0x52;
/// CI of a RSP_UD: variable data, long header (12 bytes).
pub const CI_LONG: u8 = 0x72;
/// CI of a RSP_UD: variable data, long header, numbers most significant
/// byte first.
pub const CI_LONG_MSB: u8 = 0x76;
/// CI of a RSP_UD: variable data, short header (4 bytes).
pub const CI_SHORT: u8 = 0x7A;

/// Largest `L` of a long frame.
pub const MAX_LEN: usize = 255;

/// One frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    /// `E5`.
    Ack,
    /// `10 C A CS 16`.
    Short { c: u8, a: u8 },
    /// `68 L L 68 C A CI data CS 16`; a control frame has no data.
    Long { c: u8, a: u8, ci: u8, data: Vec<u8> },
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
    pub fn short(c: u8, a: u8) -> Frame {
        Frame::Short { c, a }
    }

    /// The frame's bytes. `None` for a long frame whose data is too long.
    pub fn encode(&self) -> Option<Vec<u8>> {
        match self {
            Frame::Ack => Some(vec![ACK]),
            Frame::Short { c, a } => Some(vec![START_SHORT, *c, *a, checksum(&[*c, *a]), STOP]),
            Frame::Long { c, a, ci, data } => {
                let len = u8::try_from(data.len().checked_add(3)?).ok()?;
                let mut out = Vec::with_capacity(data.len() + 9);
                out.extend_from_slice(&[START_LONG, len, len, START_LONG, *c, *a, *ci]);
                out.extend_from_slice(data);
                let cs = checksum(out.get(4..)?);
                out.extend_from_slice(&[cs, STOP]);
                Some(out)
            }
        }
    }
}

/// Read one frame from the start of `buf`.
pub fn parse(buf: &[u8]) -> Parsed {
    let Some(&first) = buf.first() else {
        return Parsed::Need(1);
    };
    match first {
        ACK => Parsed::Frame(Frame::Ack, 1),
        START_SHORT => short(buf),
        START_LONG => long(buf),
        _ => Parsed::Bad(FrameError::Garbage, 1),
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
    Parsed::Frame(Frame::Short { c, a }, 5)
}

fn long(buf: &[u8]) -> Parsed {
    let Some(&[_, l1, l2, start2]) = buf.get(..4).and_then(|b| <&[u8; 4]>::try_from(b).ok()) else {
        return Parsed::Need(4);
    };
    if l1 != l2 || start2 != START_LONG {
        // not a frame: look for the next start byte after this one
        return Parsed::Bad(FrameError::Length, 1);
    }
    let len = usize::from(l1);
    if len < 3 {
        return Parsed::Bad(FrameError::Length, 1);
    }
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
            c: *c,
            a: *a,
            ci: *ci,
            data: data.to_vec(),
        },
        total,
    )
}

/// A RSP_UD C field (the ACD and DFC bits may be set).
pub fn is_rsp_ud(c: u8) -> bool {
    c & 0xCF == RSP_UD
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
            Frame::short(REQ_UD2, 1).encode().unwrap(),
            hex("10 5B 01 5C 16")
        );
        assert_eq!(
            Frame::short(REQ_UD2 | FCB, 1).encode().unwrap(),
            hex("10 7B 01 7C 16")
        );
        assert_eq!(
            Frame::short(SND_NKE, 1).encode().unwrap(),
            hex("10 40 01 41 16")
        );
        assert_eq!(
            parse(&hex("10 7B FD 78 16")),
            Parsed::Frame(Frame::short(0x7B, 0xFD), 5)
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
        assert_eq!((c, a, ci, used), (0x08, 0x02, CI_LONG, bytes.len()));
        assert_eq!(data.len(), 28);
        let again = Frame::Long { c, a, ci, data }.encode().unwrap();
        assert_eq!(again, bytes);
    }

    /// The selection frame of a secondary address (EN 13757-3 §11.4):
    /// SND_UD to 253, CI 52, identification 12345678, wildcards elsewhere.
    #[test]
    fn selection_frame() {
        let f = Frame::Long {
            c: SND_UD,
            a: ADDR_NETWORK,
            ci: CI_SELECT,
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
            Parsed::Bad(FrameError::Length, 1)
        );
        assert_eq!(
            parse(&hex("68 03 03 68 53 FD 50 A1 16")),
            Parsed::Bad(FrameError::Checksum, 9)
        );
        assert_eq!(
            parse(&hex("68 03 03 68 53 FD 50 A0 16")),
            Parsed::Frame(
                Frame::Long {
                    c: 0x53,
                    a: 0xFD,
                    ci: 0x50,
                    data: vec![]
                },
                9
            )
        );
        assert!(is_rsp_ud(0x08) && is_rsp_ud(0x28) && is_rsp_ud(0x18) && !is_rsp_ud(0x5B));
    }
}
