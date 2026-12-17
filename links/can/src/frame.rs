//! A CAN frame as the link holds it, whatever port it came through, and
//! the cannelloni datagram format of the `udp_bridge` kind.

use std::fmt;

/// Largest standard (11-bit) identifier.
pub const MAX_STD_ID: u32 = 0x7FF;
/// Largest extended (29-bit) identifier.
pub const MAX_EXT_ID: u32 = 0x1FFF_FFFF;
/// Largest payload of a classic frame.
pub const CLASSIC_LEN: usize = 8;
/// Largest payload of a CAN FD frame.
pub const FD_LEN: usize = 64;

/// The identifier of a message: the id and its format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key {
    pub id: u32,
    pub extended: bool,
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.extended {
            write!(f, "{:08X}", self.id)
        } else {
            write!(f, "{:03X}", self.id)
        }
    }
}

/// A data or remote frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub key: Key,
    /// A remote request: no data, `data.len()` is the requested length.
    pub rtr: bool,
    /// CAN FD.
    pub fd: bool,
    /// CAN FD bit rate switch.
    pub brs: bool,
    /// CAN FD error state indicator.
    pub esi: bool,
    pub data: Vec<u8>,
}

/// Why a frame cannot be built or read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FrameError {
    #[error("identifier {id:#X} is over {max:#X}")]
    Id { id: u32, max: u32 },
    #[error(
        "{0} bytes is not a CAN length (0 to 8) nor a CAN FD length (12, 16, 20, 24, 32, 48, 64)"
    )]
    Len(usize),
    #[error("{0} bytes in a classic frame: CAN FD only")]
    NotFd(usize),
    #[error("datagram: {0}")]
    Datagram(String),
}

/// Whether `n` is a CAN FD payload length.
pub fn fd_len_ok(n: usize) -> bool {
    matches!(n, 0..=8 | 12 | 16 | 20 | 24 | 32 | 48 | 64)
}

/// The CAN FD length a payload of `n` bytes is padded to, if any.
pub fn fd_len_for(n: usize) -> Option<usize> {
    [0usize, 1, 2, 3, 4, 5, 6, 7, 8, 12, 16, 20, 24, 32, 48, 64]
        .into_iter()
        .find(|l| *l >= n)
}

impl Key {
    /// Check the id against its format.
    pub fn check(&self) -> Result<(), FrameError> {
        let max = if self.extended {
            MAX_EXT_ID
        } else {
            MAX_STD_ID
        };
        if self.id > max {
            return Err(FrameError::Id { id: self.id, max });
        }
        Ok(())
    }
}

impl Frame {
    /// A data frame, checked.
    pub fn data(key: Key, fd: bool, brs: bool, data: Vec<u8>) -> Result<Frame, FrameError> {
        key.check()?;
        if !fd_len_ok(data.len()) {
            return Err(FrameError::Len(data.len()));
        }
        if !fd && data.len() > CLASSIC_LEN {
            return Err(FrameError::NotFd(data.len()));
        }
        Ok(Frame {
            key,
            rtr: false,
            fd,
            brs: fd && brs,
            esi: false,
            data,
        })
    }
}

/// A controller event of the bus (an error frame).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BusError {
    /// The error class bits of the error frame's id (`CAN_ERR_*`).
    pub class: u32,
    /// The controller status byte (`data[1]`).
    pub controller: u8,
    pub tx_errors: u8,
    pub rx_errors: u8,
}

/// `linux/can/error.h`.
pub mod err {
    pub const TX_TIMEOUT: u32 = 0x0001;
    pub const LOSTARB: u32 = 0x0002;
    pub const CRTL: u32 = 0x0004;
    pub const PROT: u32 = 0x0008;
    pub const TRX: u32 = 0x0010;
    pub const ACK: u32 = 0x0020;
    pub const BUSOFF: u32 = 0x0040;
    pub const BUSERROR: u32 = 0x0080;
    pub const RESTARTED: u32 = 0x0100;
    pub const CNT: u32 = 0x0200;
    /// Controller status bits of `data[1]`.
    pub const CRTL_RX_WARNING: u8 = 0x04;
    pub const CRTL_TX_WARNING: u8 = 0x08;
    pub const CRTL_RX_PASSIVE: u8 = 0x10;
    pub const CRTL_TX_PASSIVE: u8 = 0x20;
    pub const CRTL_ACTIVE: u8 = 0x40;
}

/// What came off the bus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rx {
    Frame(Frame),
    Error(BusError),
}

/// The flags of a cannelloni `can_id` (those of `linux/can.h`).
const EFF: u32 = 0x8000_0000;
const RTR: u32 = 0x4000_0000;
const ERR: u32 = 0x2000_0000;
/// The bit of the length byte that says a CAN FD flags byte follows.
const FD_FRAME: u8 = 0x80;
const FD_BRS: u8 = 0x01;
const FD_ESI: u8 = 0x02;
/// cannelloni's protocol version and its data op code.
const VERSION: u8 = 2;
const OP_DATA: u8 = 0;
/// Header: version, op, sequence, count (u16 BE).
const HEADER: usize = 5;

/// One cannelloni datagram of `frames`, with sequence number `seq`.
pub fn encode_datagram(seq: u8, frames: &[Frame]) -> Vec<u8> {
    let count = u16::try_from(frames.len()).unwrap_or(u16::MAX);
    let mut out = vec![VERSION, OP_DATA, seq];
    out.extend_from_slice(&count.to_be_bytes());
    for f in frames.iter().take(usize::from(count)) {
        let mut id = f.key.id;
        if f.key.extended {
            id |= EFF;
        }
        if f.rtr {
            id |= RTR;
        }
        out.extend_from_slice(&id.to_be_bytes());
        let len = u8::try_from(f.data.len()).unwrap_or(0) & 0x7F;
        if f.fd {
            out.push(len | FD_FRAME);
            let mut flags = 0;
            if f.brs {
                flags |= FD_BRS;
            }
            if f.esi {
                flags |= FD_ESI;
            }
            out.push(flags);
        } else {
            out.push(len);
        }
        if !f.rtr {
            out.extend_from_slice(&f.data);
        }
    }
    out
}

/// The frames of a cannelloni datagram.
pub fn decode_datagram(b: &[u8]) -> Result<Vec<Rx>, FrameError> {
    let bad = |why: &str| FrameError::Datagram(why.to_owned());
    let head = b
        .get(..HEADER)
        .ok_or_else(|| bad("shorter than its header"))?;
    let [version, op, _seq, c0, c1] = head else {
        return Err(bad("shorter than its header"));
    };
    if *version != VERSION {
        return Err(FrameError::Datagram(format!("version {version}, not 2")));
    }
    if *op != OP_DATA {
        return Ok(Vec::new());
    }
    let count = u16::from_be_bytes([*c0, *c1]);
    let mut at = HEADER;
    let mut out = Vec::new();
    for _ in 0..count {
        let id_bytes: [u8; 4] = b
            .get(at..at + 4)
            .and_then(|s| s.try_into().ok())
            .ok_or_else(|| bad("frame cut short"))?;
        at += 4;
        let raw = u32::from_be_bytes(id_bytes);
        let len_byte = *b.get(at).ok_or_else(|| bad("frame cut short"))?;
        at += 1;
        let fd = len_byte & FD_FRAME != 0;
        let len = usize::from(len_byte & 0x7F);
        let mut flags = 0;
        if fd {
            flags = *b.get(at).ok_or_else(|| bad("frame cut short"))?;
            at += 1;
        }
        let rtr = raw & RTR != 0;
        let data = if rtr {
            vec![0; len.min(CLASSIC_LEN)]
        } else {
            let d = b.get(at..at + len).ok_or_else(|| bad("frame cut short"))?;
            at += len;
            d.to_vec()
        };
        if raw & ERR != 0 {
            out.push(Rx::Error(BusError {
                class: raw & MAX_EXT_ID,
                controller: data.get(1).copied().unwrap_or(0),
                tx_errors: data.get(6).copied().unwrap_or(0),
                rx_errors: data.get(7).copied().unwrap_or(0),
            }));
            continue;
        }
        let extended = raw & EFF != 0;
        let key = Key {
            id: raw & if extended { MAX_EXT_ID } else { MAX_STD_ID },
            extended,
        };
        if (!fd && len > CLASSIC_LEN) || (fd && !fd_len_ok(len)) {
            return Err(FrameError::Len(len));
        }
        out.push(Rx::Frame(Frame {
            key,
            rtr,
            fd,
            brs: flags & FD_BRS != 0,
            esi: flags & FD_ESI != 0,
            data,
        }));
    }
    Ok(out)
}

/// The error frame of a cannelloni datagram (the simulator sends them).
pub fn encode_error(seq: u8, e: &BusError) -> Vec<u8> {
    let mut out = vec![VERSION, OP_DATA, seq, 0, 1];
    out.extend_from_slice(&((e.class & MAX_EXT_ID) | ERR).to_be_bytes());
    out.push(8);
    out.extend_from_slice(&[0, e.controller, 0, 0, 0, 0, e.tx_errors, e.rx_errors]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn datagrams_round_trip() {
        let frames = vec![
            Frame::data(
                Key {
                    id: 0x123,
                    extended: false,
                },
                false,
                false,
                vec![1, 2, 3],
            )
            .unwrap(),
            Frame::data(
                Key {
                    id: 0x18FE_F100,
                    extended: true,
                },
                true,
                true,
                vec![7; 12],
            )
            .unwrap(),
        ];
        let d = encode_datagram(9, &frames);
        let back = decode_datagram(&d).unwrap();
        assert_eq!(back, frames.into_iter().map(Rx::Frame).collect::<Vec<_>>());
    }

    #[test]
    fn error_frames_and_bad_input() {
        let e = BusError {
            class: err::BUSOFF,
            controller: 0,
            tx_errors: 255,
            rx_errors: 0,
        };
        assert_eq!(
            decode_datagram(&encode_error(0, &e)).unwrap(),
            vec![Rx::Error(e)]
        );
        assert!(decode_datagram(&[2, 0]).is_err());
        assert!(decode_datagram(&[1, 0, 0, 0, 0]).is_err());
        assert!(decode_datagram(&[2, 0, 0, 0, 1, 0, 0, 1, 0x23, 9]).is_err());
    }

    #[test]
    fn lengths() {
        let k = Key {
            id: 1,
            extended: false,
        };
        assert!(Frame::data(k, false, false, vec![0; 9]).is_err());
        assert!(Frame::data(k, true, false, vec![0; 9]).is_err());
        assert!(Frame::data(k, true, false, vec![0; 12]).is_ok());
        assert!(Frame::data(
            Key {
                id: 0x800,
                extended: false
            },
            false,
            false,
            vec![]
        )
        .is_err());
        assert_eq!(fd_len_for(9), Some(12));
        assert_eq!(fd_len_for(65), None);
    }
}
