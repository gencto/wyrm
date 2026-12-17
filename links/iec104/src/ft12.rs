//! FT1.2 frames of IEC 60870-5-1/-2 (the link layer of IEC 60870-5-101):
//! the single character 0xE5, frames of fixed length
//! (`10 C A… CS 16`) and of variable length
//! (`68 L L 68 C A… ASDU… CS 16`), the checksum being the sum of the
//! octets from C to the end of the user data, modulo 256. The link
//! address has 0, 1 or 2 octets (a system parameter).
//!
//! The decoder skips octets that start no frame and a frame whose
//! checksum, end octet or repeated length is wrong (each counted as an
//! error for the caller): on a serial line noise must not end the link.

/// The single control character: an acknowledgement, or "no data".
pub const ACK: u8 = 0xE5;
const FIXED: u8 = 0x10;
const VARIABLE: u8 = 0x68;
const END: u8 = 0x16;
/// The largest L of a frame of variable length.
pub const MAX_L: usize = 255;

/// Function codes of a primary (`PRM = 1`) frame.
pub mod primary {
    pub const RESET_LINK: u8 = 0;
    pub const RESET_PROCESS: u8 = 1;
    pub const TEST: u8 = 2;
    pub const USER_DATA: u8 = 3;
    pub const USER_DATA_NO_REPLY: u8 = 4;
    pub const ACCESS_DEMAND: u8 = 8;
    pub const LINK_STATUS: u8 = 9;
    pub const CLASS_1: u8 = 10;
    pub const CLASS_2: u8 = 11;
}

/// Function codes of a secondary (`PRM = 0`) frame.
pub mod secondary {
    pub const ACK: u8 = 0;
    pub const NACK: u8 = 1;
    pub const USER_DATA: u8 = 8;
    pub const NO_DATA: u8 = 9;
    pub const STATUS: u8 = 11;
    pub const NOT_FUNCTIONING: u8 = 14;
    pub const NOT_IMPLEMENTED: u8 = 15;
}

/// A control field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ctrl {
    /// DIR of balanced transmission (1 from the controlling station);
    /// 0 in unbalanced transmission.
    pub dir: bool,
    /// From a primary station.
    pub prm: bool,
    /// FCB of a primary frame, ACD (class 1 data waits) of a secondary one
    /// in unbalanced transmission.
    pub fcb_acd: bool,
    /// FCV of a primary frame, DFC (no more data now) of a secondary one.
    pub fcv_dfc: bool,
    pub func: u8,
}

impl Ctrl {
    pub fn primary(func: u8, fcb: bool, fcv: bool, dir: bool) -> Ctrl {
        Ctrl {
            dir,
            prm: true,
            fcb_acd: fcb,
            fcv_dfc: fcv,
            func,
        }
    }

    pub fn secondary(func: u8, acd: bool, dir: bool) -> Ctrl {
        Ctrl {
            dir,
            prm: false,
            fcb_acd: acd,
            fcv_dfc: false,
            func,
        }
    }

    pub fn octet(self) -> u8 {
        u8::from(self.dir) << 7
            | u8::from(self.prm) << 6
            | u8::from(self.fcb_acd) << 5
            | u8::from(self.fcv_dfc) << 4
            | (self.func & 0x0F)
    }

    pub fn of(c: u8) -> Ctrl {
        Ctrl {
            dir: c & 0x80 != 0,
            prm: c & 0x40 != 0,
            fcb_acd: c & 0x20 != 0,
            fcv_dfc: c & 0x10 != 0,
            func: c & 0x0F,
        }
    }
}

/// One FT1.2 frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    /// The single character 0xE5.
    Ack,
    Fixed {
        c: Ctrl,
        addr: u16,
    },
    Variable {
        c: Ctrl,
        addr: u16,
        asdu: Vec<u8>,
    },
}

impl Frame {
    pub fn ctrl(&self) -> Option<Ctrl> {
        match self {
            Frame::Ack => None,
            Frame::Fixed { c, .. } | Frame::Variable { c, .. } => Some(*c),
        }
    }

    pub fn addr(&self) -> Option<u16> {
        match self {
            Frame::Ack => None,
            Frame::Fixed { addr, .. } | Frame::Variable { addr, .. } => Some(*addr),
        }
    }
}

/// Why a frame is not sent or was skipped.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Ft12Error {
    #[error("link address {0} does not fit in {1} octets")]
    Addr(u16, u8),
    #[error("user data of {0} octets: the frame holds at most {1}")]
    TooLong(usize, usize),
    #[error("checksum")]
    Checksum,
    #[error("no end octet")]
    End,
    #[error("the two lengths differ")]
    Length,
    #[error("{0} octets that start no frame")]
    Noise(usize),
}

fn sum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |s, b| s.wrapping_add(*b))
}

/// The link address in `size` octets.
fn put_addr(out: &mut Vec<u8>, addr: u16, size: u8) -> Result<(), Ft12Error> {
    match size {
        0 => {}
        1 => out.push(u8::try_from(addr).map_err(|_e| Ft12Error::Addr(addr, 1))?),
        _ => out.extend_from_slice(&addr.to_le_bytes()),
    }
    Ok(())
}

/// The user data a frame of variable length holds at most.
pub fn max_user_data(addr_size: u8) -> usize {
    MAX_L - 1 - usize::from(addr_size)
}

impl Frame {
    pub fn encode(&self, addr_size: u8) -> Result<Vec<u8>, Ft12Error> {
        let mut out = Vec::with_capacity(16);
        match self {
            Frame::Ack => out.push(ACK),
            Frame::Fixed { c, addr } => {
                out.push(FIXED);
                out.push(c.octet());
                put_addr(&mut out, *addr, addr_size)?;
                let cs = sum(out.get(1..).unwrap_or_default());
                out.push(cs);
                out.push(END);
            }
            Frame::Variable { c, addr, asdu } => {
                let max = max_user_data(addr_size);
                if asdu.len() > max {
                    return Err(Ft12Error::TooLong(asdu.len(), max));
                }
                let l = 1 + usize::from(addr_size) + asdu.len();
                let l = u8::try_from(l).map_err(|_e| Ft12Error::TooLong(asdu.len(), max))?;
                out.extend_from_slice(&[VARIABLE, l, l, VARIABLE, c.octet()]);
                put_addr(&mut out, *addr, addr_size)?;
                out.extend_from_slice(asdu);
                let cs = sum(out.get(4..).unwrap_or_default());
                out.push(cs);
                out.push(END);
            }
        }
        Ok(out)
    }
}

/// Frames out of a byte stream.
#[derive(Debug)]
pub struct Decoder {
    buf: Vec<u8>,
    addr_size: u8,
}

impl Decoder {
    pub fn new(addr_size: u8) -> Decoder {
        Decoder {
            buf: Vec::new(),
            addr_size,
        }
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    /// Forget what is buffered (a new exchange after a timeout).
    pub fn clear(&mut self) {
        self.buf.clear();
    }

    fn addr(&self, at: usize) -> u16 {
        match self.addr_size {
            0 => 0,
            1 => self.buf.get(at).copied().map_or(0, u16::from),
            _ => {
                let lo = self.buf.get(at).copied().unwrap_or(0);
                let hi = self.buf.get(at + 1).copied().unwrap_or(0);
                u16::from_le_bytes([lo, hi])
            }
        }
    }

    /// The next frame, an error for octets skipped, or `None` when more
    /// octets are needed.
    pub fn next_frame(&mut self) -> Option<Result<Frame, Ft12Error>> {
        let start = self
            .buf
            .iter()
            .position(|b| matches!(*b, ACK | FIXED | VARIABLE));
        match start {
            None if self.buf.is_empty() => return None,
            None => {
                let n = self.buf.len();
                self.buf.clear();
                return Some(Err(Ft12Error::Noise(n)));
            }
            Some(0) => {}
            Some(n) => {
                self.buf.drain(..n);
                return Some(Err(Ft12Error::Noise(n)));
            }
        }
        let a = usize::from(self.addr_size);
        let first = self.buf.first().copied()?;
        match first {
            ACK => {
                self.buf.drain(..1);
                Some(Ok(Frame::Ack))
            }
            FIXED => {
                let len = 4 + a;
                if self.buf.len() < len {
                    return None;
                }
                let ok_end = self.buf.get(len - 1) == Some(&END);
                let cs = self.buf.get(len - 2).copied();
                let body = self.buf.get(1..len - 2).unwrap_or_default();
                if !ok_end || Some(sum(body)) != cs {
                    self.buf.drain(..1);
                    return Some(Err(if ok_end {
                        Ft12Error::Checksum
                    } else {
                        Ft12Error::End
                    }));
                }
                let c = Ctrl::of(self.buf.get(1).copied().unwrap_or(0));
                let addr = self.addr(2);
                self.buf.drain(..len);
                Some(Ok(Frame::Fixed { c, addr }))
            }
            _ => {
                if self.buf.len() < 4 {
                    return None;
                }
                let l1 = self.buf.get(1).copied().unwrap_or(0);
                let l2 = self.buf.get(2).copied().unwrap_or(0);
                let l = usize::from(l1);
                if l1 != l2 || self.buf.get(3) != Some(&VARIABLE) || l < 1 + a {
                    self.buf.drain(..1);
                    return Some(Err(Ft12Error::Length));
                }
                let len = 4 + l + 2;
                if self.buf.len() < len {
                    return None;
                }
                let ok_end = self.buf.get(len - 1) == Some(&END);
                let cs = self.buf.get(len - 2).copied();
                let body = self.buf.get(4..4 + l).unwrap_or_default();
                if !ok_end || Some(sum(body)) != cs {
                    self.buf.drain(..1);
                    return Some(Err(if ok_end {
                        Ft12Error::Checksum
                    } else {
                        Ft12Error::End
                    }));
                }
                let c = Ctrl::of(self.buf.get(4).copied().unwrap_or(0));
                let addr = self.addr(5);
                let asdu = self.buf.get(5 + a..4 + l).unwrap_or_default().to_vec();
                self.buf.drain(..len);
                Some(Ok(Frame::Variable { c, addr, asdu }))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_and_variable_frames() {
        // request status of link to address 1: 10 49 01 4A 16
        let f = Frame::Fixed {
            c: Ctrl::primary(primary::LINK_STATUS, false, false, false),
            addr: 1,
        };
        let bytes = f.encode(1).unwrap();
        assert_eq!(bytes, [0x10, 0x49, 0x01, 0x4A, 0x16]);
        // class 2 request with FCB: 10 7B 01 7C 16
        let c2 = Frame::Fixed {
            c: Ctrl::primary(primary::CLASS_2, true, true, false),
            addr: 1,
        };
        assert_eq!(c2.encode(1).unwrap(), [0x10, 0x7B, 0x01, 0x7C, 0x16]);
        // user data: a station interrogation to CA 1, COT 1, CA 1, IOA 2
        let v = Frame::Variable {
            c: Ctrl::primary(primary::USER_DATA, true, true, false),
            addr: 1,
            asdu: vec![0x64, 0x01, 0x06, 0x01, 0x00, 0x00, 0x14],
        };
        let vb = v.encode(1).unwrap();
        assert_eq!(
            vb,
            [
                0x68, 0x09, 0x09, 0x68, 0x73, 0x01, 0x64, 0x01, 0x06, 0x01, 0x00, 0x00, 0x14, 0xF4,
                0x16
            ]
        );
        let mut d = Decoder::new(1);
        d.feed(&[0x00, 0xFF]);
        d.feed(&bytes);
        d.feed(&[ACK]);
        d.feed(&vb[..7]);
        assert_eq!(d.next_frame(), Some(Err(Ft12Error::Noise(2))));
        assert_eq!(d.next_frame(), Some(Ok(f)));
        assert_eq!(d.next_frame(), Some(Ok(Frame::Ack)));
        assert_eq!(d.next_frame(), None);
        d.feed(&vb[7..]);
        assert_eq!(d.next_frame(), Some(Ok(v)));
        assert_eq!(d.next_frame(), None);
    }

    #[test]
    fn bad_frames_are_skipped() {
        let mut d = Decoder::new(2);
        let good = Frame::Fixed {
            c: Ctrl::secondary(secondary::STATUS, true, false),
            addr: 0x0102,
        };
        let mut bad = good.encode(2).unwrap();
        bad[4] ^= 1;
        d.feed(&bad);
        d.feed(&good.encode(2).unwrap());
        let mut got = Vec::new();
        while let Some(f) = d.next_frame() {
            got.push(f);
        }
        assert_eq!(got.first(), Some(&Err(Ft12Error::Checksum)));
        assert_eq!(got.last(), Some(&Ok(good)));
        // no address
        let f = Frame::Fixed {
            c: Ctrl::primary(primary::TEST, true, true, true),
            addr: 0,
        };
        let b = f.encode(0).unwrap();
        assert_eq!(b, [0x10, 0xF2, 0xF2, 0x16]);
        let mut d = Decoder::new(0);
        d.feed(&b);
        assert_eq!(d.next_frame(), Some(Ok(f)));
        // an address that does not fit
        let f = Frame::Fixed {
            c: Ctrl::primary(primary::TEST, true, true, true),
            addr: 300,
        };
        assert!(f.encode(1).is_err());
        let long = Frame::Variable {
            c: Ctrl::primary(primary::USER_DATA, true, true, false),
            addr: 1,
            asdu: vec![0; 254],
        };
        assert!(long.encode(1).is_err());
    }
}
