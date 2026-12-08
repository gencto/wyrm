//! HDLC of IEC 62056-46 (DLMS UA Green Book, 8.4): frame format type 3,
//! CRC-16/X.25 header and frame check sequences, client and server
//! addresses, the frames the link sends and takes (SNRM, UA, DM, DISC,
//! I, RR, FRMR) and the SNRM/UA parameter negotiation.
//!
//! ```text
//! 7E | A0 + S + length (11 bits) | dest | src | control | [HCS | info] | FCS | 7E
//! ```

use thiserror::Error;

/// The flag around every frame.
pub const FLAG: u8 = 0x7E;
/// The LLC header of a request (client → server) and of a response.
pub const LLC_REQUEST: [u8; 3] = [0xE6, 0xE6, 0x00];
pub const LLC_RESPONSE: [u8; 3] = [0xE6, 0xE7, 0x00];
/// The information field length when nothing else is agreed.
pub const DEFAULT_INFO: usize = 128;
/// The longest information field the link proposes and takes.
pub const MAX_INFO: usize = 2030;

wyrm_core::wire_enum! {
    /// The unnumbered frames, by their control octet with the poll/final
    /// bit set.
    pub enum UFrame {
        Snrm = 0x93 => "SNRM",
        Ua = 0x73 => "UA",
        Disc = 0x53 => "DISC",
        Dm = 0x1F => "DM",
        Frmr = 0x97 => "FRMR",
        Ui = 0x13 => "UI",
    }
}

impl UFrame {
    /// The control octet of this frame (poll/final bit set).
    pub const fn octet(self) -> u8 {
        self.code()
    }
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum HdlcError {
    #[error("bad frame check sequence")]
    Fcs,
    #[error("bad header check sequence")]
    Hcs,
    #[error("frame format {0:#06x}")]
    Format(u16),
    #[error("frame too short")]
    Short,
    #[error("address of more than 4 octets")]
    Address,
}

/// CRC-16/X.25 (CCITT, reflected, init and final XOR 0xFFFF) as HDLC
/// sends it: low octet first.
pub fn crc16(bytes: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for b in bytes {
        crc ^= u16::from(*b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0x8408
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// An HDLC address of one, two or four octets, as it is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HdlcAddress {
    bytes: [u8; 4],
    len: u8,
}

impl HdlcAddress {
    /// The address of these octets (1 to 4; `None` otherwise).
    pub fn from_slice(b: &[u8]) -> Option<HdlcAddress> {
        let len = u8::try_from(b.len()).ok().filter(|n| (1..=4).contains(n))?;
        let mut bytes = [0u8; 4];
        bytes.get_mut(..b.len())?.copy_from_slice(b);
        Some(HdlcAddress { bytes, len })
    }

    /// The octets as they are sent.
    pub fn as_bytes(&self) -> &[u8] {
        self.bytes.get(..usize::from(self.len)).unwrap_or(&[])
    }
}

/// The client's address (one octet; the link's client SAPs are < 128).
pub fn client_address(addr: u8) -> HdlcAddress {
    HdlcAddress {
        bytes: [((addr & 0x7F) << 1) | 1, 0, 0, 0],
        len: 1,
    }
}

/// A server's address: the logical device (upper) and the physical device
/// (lower, 0 = none). One octet with no lower address, two while both are
/// below 128, four otherwise (14 bits each).
pub fn server_address(upper: u16, lower: u16) -> HdlcAddress {
    let seven = |v: u16, shift: u32| -> u8 { u8::try_from((v >> shift) & 0x7F).unwrap_or(0x7F) };
    if lower == 0 && upper < 0x80 {
        HdlcAddress {
            bytes: [(seven(upper, 0) << 1) | 1, 0, 0, 0],
            len: 1,
        }
    } else if upper < 0x80 && lower < 0x80 {
        HdlcAddress {
            bytes: [seven(upper, 0) << 1, (seven(lower, 0) << 1) | 1, 0, 0],
            len: 2,
        }
    } else {
        HdlcAddress {
            bytes: [
                seven(upper, 7) << 1,
                seven(upper, 0) << 1,
                seven(lower, 7) << 1,
                (seven(lower, 0) << 1) | 1,
            ],
            len: 4,
        }
    }
}

/// One frame (between its flags).
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// The segmentation bit: more of this information follows.
    pub segmented: bool,
    pub dest: HdlcAddress,
    pub src: HdlcAddress,
    pub control: u8,
    pub info: Vec<u8>,
}

/// What a control field says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    I {
        ns: u8,
        nr: u8,
    },
    Rr {
        nr: u8,
    },
    Rnr {
        nr: u8,
    },
    /// An unnumbered frame (SNRM, UA, DISC, DM, FRMR, UI), poll/final bit
    /// set; the raw octet of one the link does not know.
    U(Result<UFrame, u8>),
}

impl Control {
    pub fn of(c: u8) -> Control {
        if c & 1 == 0 {
            Control::I {
                ns: (c >> 1) & 7,
                nr: c >> 5,
            }
        } else if c & 0x0F == 0x01 {
            Control::Rr { nr: c >> 5 }
        } else if c & 0x0F == 0x05 {
            Control::Rnr { nr: c >> 5 }
        } else {
            Control::U(UFrame::try_from(c | 0x10))
        }
    }

    /// The control octet, poll/final bit set.
    pub fn octet(self) -> u8 {
        match self {
            Control::I { ns, nr } => ((nr & 7) << 5) | 0x10 | ((ns & 7) << 1),
            Control::Rr { nr } => ((nr & 7) << 5) | 0x11,
            Control::Rnr { nr } => ((nr & 7) << 5) | 0x15,
            Control::U(Ok(f)) => f.octet(),
            Control::U(Err(c)) => c | 0x10,
        }
    }
}

impl Frame {
    /// The frame with its flags.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        encode_into(
            &mut out,
            self.segmented,
            self.dest,
            self.src,
            self.control,
            &[&self.info],
        );
        out
    }

    /// One frame from its bytes between the flags (format to FCS).
    pub fn decode(body: &[u8]) -> Result<Frame, HdlcError> {
        let (head, fcs) = body.split_last_chunk::<2>().ok_or(HdlcError::Short)?;
        if crc16(head) != u16::from_le_bytes(*fcs) {
            return Err(HdlcError::Fcs);
        }
        let [f0, f1, rest @ ..] = head else {
            return Err(HdlcError::Short);
        };
        let format = u16::from_be_bytes([*f0, *f1]);
        if format >> 12 != 0xA {
            return Err(HdlcError::Format(format));
        }
        let (dest, rest) = address(rest)?;
        let (src, rest) = address(rest)?;
        let [control, rest @ ..] = rest else {
            return Err(HdlcError::Short);
        };
        let info = if rest.is_empty() {
            Vec::new()
        } else {
            let header_len = head.len() - rest.len();
            let [h0, h1, info @ ..] = rest else {
                return Err(HdlcError::Short);
            };
            let covered = head.get(..header_len).ok_or(HdlcError::Short)?;
            if crc16(covered) != u16::from_le_bytes([*h0, *h1]) {
                return Err(HdlcError::Hcs);
            }
            info.to_vec()
        };
        Ok(Frame {
            segmented: format & 0x0800 != 0,
            dest: HdlcAddress::from_slice(dest).ok_or(HdlcError::Address)?,
            src: HdlcAddress::from_slice(src).ok_or(HdlcError::Address)?,
            control: *control,
            info,
        })
    }
}

/// Append one frame with its flags to `out`: the information field is the
/// pieces of `info` one after the other (none: a frame without one), so a
/// segment is sent from the slices it is cut of, without a copy first.
pub fn encode_into(
    out: &mut Vec<u8>,
    segmented: bool,
    dest: HdlcAddress,
    src: HdlcAddress,
    control: u8,
    info: &[&[u8]],
) {
    let info_len: usize = info.iter().map(|p| p.len()).sum();
    let header = 2 + dest.as_bytes().len() + src.as_bytes().len() + 1;
    let len = if info_len == 0 {
        header + 2
    } else {
        header + 2 + info_len + 2
    };
    let len = u16::try_from(len).unwrap_or(0x7FF) & 0x7FF;
    let format = 0xA000 | if segmented { 0x0800 } else { 0 } | len;
    out.reserve(usize::from(len) + 2);
    out.push(FLAG);
    let start = out.len();
    out.extend_from_slice(&format.to_be_bytes());
    out.extend_from_slice(dest.as_bytes());
    out.extend_from_slice(src.as_bytes());
    out.push(control);
    if info_len > 0 {
        let hcs = crc16(out.get(start..).unwrap_or(&[]));
        out.extend_from_slice(&hcs.to_le_bytes());
        for piece in info {
            out.extend_from_slice(piece);
        }
    }
    let fcs = crc16(out.get(start..).unwrap_or(&[]));
    out.extend_from_slice(&fcs.to_le_bytes());
    out.push(FLAG);
}

/// An address: octets up to the first whose low bit is set (≤ 4).
fn address(b: &[u8]) -> Result<(&[u8], &[u8]), HdlcError> {
    let end = b.iter().position(|o| o & 1 == 1).ok_or(HdlcError::Short)?;
    if end >= 4 {
        return Err(HdlcError::Address);
    }
    Ok(b.split_at(end + 1))
}

/// Collects frames from the bytes of a stream, across reads and with
/// shared or repeated flags. A broken frame is skipped up to the next flag
/// and reported once.
#[derive(Debug, Default)]
pub struct FrameReader {
    buf: Vec<u8>,
}

impl FrameReader {
    pub fn push(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
        // a peer that sends garbage without flags cannot grow this forever
        if self.buf.len() > 4 * MAX_INFO {
            let cut = self.buf.len() - 2 * MAX_INFO;
            self.buf.drain(..cut);
        }
    }

    /// The next complete frame, `None` until one is complete.
    pub fn next_frame(&mut self) -> Option<Result<Frame, HdlcError>> {
        loop {
            let start = self.buf.iter().position(|b| *b == FLAG);
            match start {
                None => {
                    self.buf.clear();
                    return None;
                }
                Some(i) => {
                    self.buf.drain(..i);
                }
            }
            let [_, f0, f1, ..] = self.buf[..] else {
                return None;
            };
            if f0 == FLAG {
                // idle flags: the second one may start the frame
                self.buf.remove(0);
                continue;
            }
            let format = u16::from_be_bytes([f0, f1]);
            if format >> 12 != 0xA {
                self.buf.remove(0);
                return Some(Err(HdlcError::Format(format)));
            }
            let len = usize::from(format & 0x7FF);
            let end = len + 1;
            match self.buf.get(end) {
                None => return None,
                Some(&FLAG) => {}
                Some(_) => {
                    self.buf.remove(0);
                    return Some(Err(HdlcError::Fcs));
                }
            }
            let frame = Frame::decode(self.buf.get(1..end).unwrap_or(&[]));
            // the closing flag may open the next frame
            self.buf.drain(..end);
            return Some(frame);
        }
    }
}

/// The negotiated sizes of a link (IEC 62056-46 6.4.4.4.3.2): what each
/// side may send in one information field, and its window (always 1 here).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sizes {
    /// Longest information field the client sends.
    pub tx: usize,
    /// Longest information field the client takes.
    pub rx: usize,
}

impl Default for Sizes {
    fn default() -> Self {
        Sizes {
            tx: DEFAULT_INFO,
            rx: DEFAULT_INFO,
        }
    }
}

fn size_param(id: u8, v: usize, out: &mut Vec<u8>) {
    out.push(id);
    match u8::try_from(v) {
        Ok(b) => out.extend_from_slice(&[1, b]),
        Err(_) => {
            let w = u16::try_from(v).unwrap_or(u16::MAX).to_be_bytes();
            out.extend_from_slice(&[2, w[0], w[1]]);
        }
    }
}

/// The information field of an SNRM (the client's view: 05 what it sends,
/// 06 what it takes, 07/08 windows of 1) or of a UA (the server's view).
pub fn negotiation(tx: usize, rx: usize) -> Vec<u8> {
    let mut p = Vec::new();
    size_param(0x05, tx, &mut p);
    size_param(0x06, rx, &mut p);
    p.extend_from_slice(&[0x07, 0x04, 0, 0, 0, 1, 0x08, 0x04, 0, 0, 0, 1]);
    let mut out = vec![0x81, 0x80, u8::try_from(p.len()).unwrap_or(0x7F)];
    out.extend_from_slice(&p);
    out
}

/// The `(transmit, receive)` sizes a negotiation field gives, as the
/// sender of the field sees them; `None` for a size not given.
pub fn read_negotiation(info: &[u8]) -> (Option<usize>, Option<usize>) {
    let mut tx = None;
    let mut rx = None;
    let Some(rest) = info.strip_prefix(&[0x81, 0x80]) else {
        return (None, None);
    };
    let Some((len, mut p)) = rest.split_first() else {
        return (None, None);
    };
    p = p.get(..usize::from(*len)).unwrap_or(p);
    while let [id, n, tail @ ..] = p {
        let n = usize::from(*n);
        let Some(value) = tail.get(..n) else { break };
        let v = value.iter().fold(0usize, |a, b| (a << 8) | usize::from(*b));
        match id {
            0x05 => tx = Some(v),
            0x06 => rx = Some(v),
            _ => {}
        }
        p = tail.get(n..).unwrap_or(&[]);
    }
    (tx, rx)
}

impl Sizes {
    /// The sizes of a link after the server's UA: the client sends what the
    /// server takes, and takes what the server sends, each at most what
    /// the client proposed.
    pub fn agreed(proposed: Sizes, ua: &[u8]) -> Sizes {
        let (server_tx, server_rx) = read_negotiation(ua);
        Sizes {
            tx: server_rx.unwrap_or(DEFAULT_INFO).clamp(16, proposed.tx),
            rx: server_tx.unwrap_or(DEFAULT_INFO).clamp(16, proposed.rx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The check value of CRC-16/X-25 (catalogue of parametrised CRC
    /// algorithms, "123456789" → 0x906E).
    #[test]
    fn crc_check_value() {
        assert_eq!(crc16(b"123456789"), 0x906E);
    }

    /// The SNRM of a client 16 to server 1 without parameters, as in the
    /// Gurux DLMS traces and the Green Book examples:
    /// `7E A0 07 03 21 93 0F 01 7E`.
    #[test]
    fn snrm_vector() {
        let f = Frame {
            segmented: false,
            dest: server_address(1, 0),
            src: client_address(16),
            control: UFrame::Snrm.octet(),
            info: Vec::new(),
        };
        let bytes = f.encode();
        assert_eq!(
            bytes,
            [0x7E, 0xA0, 0x07, 0x03, 0x21, 0x93, 0x0F, 0x01, 0x7E]
        );
        let mut r = FrameReader::default();
        r.push(&bytes);
        assert_eq!(r.next_frame(), Some(Ok(f)));
        assert_eq!(r.next_frame(), None);
    }

    #[test]
    fn addresses() {
        assert_eq!(server_address(1, 0).as_bytes(), [0x03]);
        // logical 1, physical 17: Green Book two-octet form
        assert_eq!(server_address(1, 17).as_bytes(), [0x02, 0x23]);
        // physical 0x3FFF (broadcast in four octets)
        assert_eq!(
            server_address(1, 0x3FFF).as_bytes(),
            [0x00, 0x02, 0xFE, 0xFF]
        );
        assert_eq!(client_address(1).as_bytes(), [0x03]);
        assert_eq!(HdlcAddress::from_slice(&[0x03]), Some(client_address(1)));
        assert_eq!(HdlcAddress::from_slice(&[]), None);
        assert_eq!(HdlcAddress::from_slice(&[0, 0, 0, 0, 1]), None);
    }

    #[test]
    fn i_frame_and_reader() {
        let f = Frame {
            segmented: true,
            dest: server_address(1, 17),
            src: client_address(16),
            control: Control::I { ns: 3, nr: 5 }.octet(),
            info: [LLC_REQUEST.as_slice(), &[0xC0, 0x01, 0xC1]].concat(),
        };
        assert_eq!(Control::of(f.control), Control::I { ns: 3, nr: 5 });
        assert_eq!(Control::of(0x93), Control::U(Ok(UFrame::Snrm)));
        assert_eq!(Control::of(0x83), Control::U(Ok(UFrame::Snrm)));
        assert_eq!(Control::of(0xE3), Control::U(Err(0xF3)));
        assert_eq!(Control::U(Ok(UFrame::Dm)).octet(), 0x1F);
        // a segment encoded from its pieces is the frame of the joined field
        let mut pieces = Vec::new();
        encode_into(
            &mut pieces,
            f.segmented,
            f.dest,
            f.src,
            f.control,
            &[&LLC_REQUEST, &[0xC0, 0x01, 0xC1]],
        );
        assert_eq!(pieces, f.encode());
        let bytes = f.encode();
        // two frames back to back sharing one flag, split across reads,
        // with garbage and idle flags before
        let mut stream = vec![0x00, 0x11, FLAG, FLAG];
        stream.extend_from_slice(&bytes);
        stream.extend_from_slice(bytes.get(1..).unwrap());
        let mut r = FrameReader::default();
        r.push(&stream[..9]);
        assert_eq!(r.next_frame(), None);
        r.push(&stream[9..]);
        assert_eq!(r.next_frame(), Some(Ok(f.clone())));
        assert_eq!(r.next_frame(), Some(Ok(f)));
        assert_eq!(r.next_frame(), None);
        // a broken FCS is reported, the next frame still read
        let mut broken = bytes.clone();
        let at = broken.len() - 2;
        broken[at] ^= 0xFF;
        broken.extend_from_slice(&bytes);
        let mut r = FrameReader::default();
        r.push(&broken);
        assert_eq!(r.next_frame(), Some(Err(HdlcError::Fcs)));
        assert!(matches!(r.next_frame(), Some(Ok(_))));
    }

    #[test]
    fn negotiation_round_trip() {
        let info = negotiation(1024, 512);
        assert_eq!(
            info,
            [
                0x81, 0x80, 0x14, 0x05, 0x02, 0x04, 0x00, 0x06, 0x02, 0x02, 0x00, 0x07, 0x04, 0, 0,
                0, 1, 0x08, 0x04, 0, 0, 0, 1
            ]
        );
        assert_eq!(read_negotiation(&info), (Some(1024), Some(512)));
        // the server sends 1024 and takes 512: the client sends 512
        let s = Sizes::agreed(Sizes { tx: 2030, rx: 2030 }, &info);
        assert_eq!(s, Sizes { tx: 512, rx: 1024 });
        assert_eq!(Sizes::agreed(Sizes::default(), &[]), Sizes::default());
    }
}
