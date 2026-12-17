//! IEC 60870-5-104 framing (APCI, IEC 60870-5-104 §5): every APDU starts
//! with 0x68 and a length, then four control octets.
//!
//! ```text
//! I-frame: 68 L | N(S)<<1 (2 octets LE) | N(R)<<1 (2 octets LE) | ASDU
//! S-frame: 68 04 | 01 00 | N(R)<<1 (2 octets LE)
//! U-frame: 68 04 | function | 00 00 00
//! ```
//!
//! Sequence numbers count modulo 2^15.

/// The start octet of every APDU.
pub const START: u8 = 0x68;
/// The largest APDU length (the four control octets and the ASDU).
pub const MAX_LENGTH: usize = 253;
/// The largest ASDU an I-frame carries.
pub const MAX_ASDU: usize = MAX_LENGTH - 4;
/// Sequence numbers count modulo this.
pub const MODULO: u16 = 1 << 15;

wyrm_core::wire_enum! {
    /// The functions of a U-frame (its first control octet).
    pub enum UFunction {
        StartDtAct = 0x07 => "STARTDT act",
        StartDtCon = 0x0B => "STARTDT con",
        StopDtAct = 0x13 => "STOPDT act",
        StopDtCon = 0x23 => "STOPDT con",
        TestFrAct = 0x43 => "TESTFR act",
        TestFrCon = 0x83 => "TESTFR con",
    }
}

/// One APDU.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    /// Numbered information transfer: one ASDU.
    I { ns: u16, nr: u16, asdu: Vec<u8> },
    /// Numbered supervisory: an acknowledgement.
    S { nr: u16 },
    /// Unnumbered control.
    U(UFunction),
}

/// Why octets are no APDU. Any of them ends the connection.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FrameError {
    #[error("APDU starts with {0:#04x}, not 0x68")]
    Start(u8),
    #[error("APDU length {0} (4..=253)")]
    Length(usize),
    #[error("U-frame function {0:#04x}")]
    UFunction(u8),
    #[error("{0}-frame with length {1}")]
    Short(char, usize),
    #[error("ASDU of {0} octets (at most 249)")]
    TooLong(usize),
}

fn seq(lo: u8, hi: u8) -> u16 {
    u16::from_le_bytes([lo, hi]) >> 1
}

fn seq_octets(n: u16) -> [u8; 2] {
    ((n % MODULO) << 1).to_le_bytes()
}

/// The next sequence number after `n`.
pub fn next(n: u16) -> u16 {
    (n + 1) % MODULO
}

/// How many numbers lie from `from` up to `to` (modulo 2^15).
pub fn distance(from: u16, to: u16) -> u16 {
    (to + MODULO - from % MODULO) % MODULO
}

impl Frame {
    /// The APDU's octets, appended to `out`.
    pub fn encode_into(&self, out: &mut Vec<u8>) -> Result<(), FrameError> {
        match self {
            Frame::I { ns, nr, asdu } => {
                if asdu.len() > MAX_ASDU {
                    return Err(FrameError::TooLong(asdu.len()));
                }
                let len =
                    u8::try_from(4 + asdu.len()).map_err(|_e| FrameError::TooLong(asdu.len()))?;
                out.extend_from_slice(&[START, len]);
                out.extend_from_slice(&seq_octets(*ns));
                out.extend_from_slice(&seq_octets(*nr));
                out.extend_from_slice(asdu);
            }
            Frame::S { nr } => {
                out.extend_from_slice(&[START, 4, 0x01, 0x00]);
                out.extend_from_slice(&seq_octets(*nr));
            }
            Frame::U(f) => out.extend_from_slice(&[START, 4, f.code(), 0, 0, 0]),
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, FrameError> {
        let mut out = Vec::with_capacity(6);
        self.encode_into(&mut out)?;
        Ok(out)
    }

    /// One APDU from its length octet on (`body` = the four control
    /// octets and the ASDU).
    fn decode_body(body: &[u8]) -> Result<Frame, FrameError> {
        let &[c1, c2, c3, c4, ref asdu @ ..] = body else {
            return Err(FrameError::Length(body.len()));
        };
        if c1 & 0x01 == 0 {
            if asdu.is_empty() {
                return Err(FrameError::Short('I', body.len()));
            }
            return Ok(Frame::I {
                ns: seq(c1, c2),
                nr: seq(c3, c4),
                asdu: asdu.to_vec(),
            });
        }
        if body.len() != 4 {
            let kind = if c1 & 0x03 == 0x01 { 'S' } else { 'U' };
            return Err(FrameError::Short(kind, body.len()));
        }
        if c1 & 0x03 == 0x01 {
            return Ok(Frame::S { nr: seq(c3, c4) });
        }
        UFunction::try_from(c1)
            .map(Frame::U)
            .map_err(|_e| FrameError::UFunction(c1))
    }
}

/// Splits a byte stream into APDUs.
#[derive(Debug, Default)]
pub struct Decoder {
    buf: Vec<u8>,
}

impl Decoder {
    pub fn feed(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    /// The next whole APDU, if the stream holds one.
    pub fn next_frame(&mut self) -> Option<Result<Frame, FrameError>> {
        let (&start, rest) = self.buf.split_first()?;
        if start != START {
            return Some(Err(FrameError::Start(start)));
        }
        let &len = rest.first()?;
        let len = usize::from(len);
        if !(4..=MAX_LENGTH).contains(&len) {
            return Some(Err(FrameError::Length(len)));
        }
        let body = self.buf.get(2..2 + len)?;
        let frame = Frame::decode_body(body);
        self.buf.drain(..2 + len);
        Some(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn u_frames() {
        assert_eq!(
            Frame::U(UFunction::StartDtAct).encode().unwrap(),
            [0x68, 4, 0x07, 0, 0, 0]
        );
        let mut d = Decoder::default();
        d.feed(&[0x68, 4, 0x0B, 0, 0, 0, 0x68, 4, 0x43]);
        assert_eq!(d.next_frame(), Some(Ok(Frame::U(UFunction::StartDtCon))));
        assert_eq!(d.next_frame(), None, "half a frame waits");
        d.feed(&[0, 0, 0]);
        assert_eq!(d.next_frame(), Some(Ok(Frame::U(UFunction::TestFrAct))));
    }

    #[test]
    fn numbered_frames() {
        // the I-frame of a general interrogation, N(S) 0, N(R) 0
        let gi = [0x64, 0x01, 0x06, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x14];
        let f = Frame::I {
            ns: 0,
            nr: 0,
            asdu: gi.to_vec(),
        };
        let bytes = f.encode().unwrap();
        assert_eq!(&bytes[..6], &[0x68, 0x0E, 0, 0, 0, 0]);
        let f = Frame::I {
            ns: 32767,
            nr: 5,
            asdu: gi.to_vec(),
        };
        let bytes = f.encode().unwrap();
        assert_eq!(&bytes[2..6], &[0xFE, 0xFF, 0x0A, 0x00]);
        let mut d = Decoder::default();
        d.feed(&bytes);
        assert_eq!(d.next_frame(), Some(Ok(f)));
        assert_eq!(
            Frame::S { nr: 300 }.encode().unwrap(),
            [0x68, 4, 0x01, 0, 0x58, 0x02]
        );
        d.feed(&[0x68, 4, 0x01, 0, 0x58, 0x02]);
        assert_eq!(d.next_frame(), Some(Ok(Frame::S { nr: 300 })));
    }

    #[test]
    fn bad_frames() {
        let mut d = Decoder::default();
        d.feed(&[0x10, 4]);
        assert_eq!(d.next_frame(), Some(Err(FrameError::Start(0x10))));
        let mut d = Decoder::default();
        d.feed(&[0x68, 2, 0, 0]);
        assert_eq!(d.next_frame(), Some(Err(FrameError::Length(2))));
        let mut d = Decoder::default();
        d.feed(&[0x68, 4, 0x33, 0, 0, 0]);
        assert_eq!(d.next_frame(), Some(Err(FrameError::UFunction(0x33))));
        let mut d = Decoder::default();
        d.feed(&[0x68, 4, 0x00, 0, 0, 0]);
        assert_eq!(d.next_frame(), Some(Err(FrameError::Short('I', 4))));
        let long = Frame::I {
            ns: 0,
            nr: 0,
            asdu: vec![0; 250],
        };
        assert_eq!(long.encode(), Err(FrameError::TooLong(250)));
    }

    #[test]
    fn sequence_arithmetic() {
        assert_eq!(next(32767), 0);
        assert_eq!(distance(32760, 4), 12);
        assert_eq!(distance(4, 4), 0);
    }
}
