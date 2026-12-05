//! DNP3 data link layer (IEEE 1815-2012 §9): FT3 frames.
//!
//! ```text
//! 05 64 | LEN | CTRL | DEST lo hi | SRC lo hi | CRC lo hi | data ≤ 16 | CRC | data ≤ 16 | CRC …
//! ```
//!
//! `LEN` counts CTRL, DEST, SRC and the user data (5 + n, n ≤ 250); every
//! block (the header, then each 16 octets of data) carries its CRC-16/DNP,
//! low octet first.

use std::collections::VecDeque;

/// The start octets of every frame.
pub const START: [u8; 2] = [0x05, 0x64];
/// User data octets of one frame at most.
pub const MAX_DATA: usize = 250;
/// Octets of a header block, its CRC included.
const HEADER: usize = 10;
/// Data octets per CRC block.
const BLOCK: usize = 16;
/// Octets kept while looking for a frame at most (a full frame is 292).
const MAX_BUFFER: usize = 4096;

/// Octets of one frame at most: the header, 250 data octets and the CRCs of
/// their 16 blocks.
pub const MAX_FRAME: usize = HEADER + MAX_DATA + 2 * MAX_DATA.div_ceil(BLOCK);

/// The CRC-16/DNP table of the reflected polynomial 0xA6BC, one entry per
/// octet, built at compile time.
const CRC_TABLE: [u16; 256] = crc_table();

const fn crc_table() -> [u16; 256] {
    let mut table = [0u16; 256];
    let mut i: u16 = 0;
    while i < 256 {
        let mut crc = i;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xA6BC
            } else {
                crc >> 1
            };
            bit += 1;
        }
        table[i as usize] = crc;
        i += 1;
    }
    table
}

/// CRC-16/DNP: polynomial 0x3D65 (reflected 0xA6BC), initial 0, the result
/// inverted (the CRC catalogue's `CRC-16/DNP`, check value 0xEA82).
pub fn crc(data: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for &b in data {
        let [low, _] = crc.to_le_bytes();
        crc = (crc >> 8) ^ CRC_TABLE[usize::from(low ^ b)];
    }
    !crc
}

wyrm_core::wire_enum! {
    /// Link function codes of a primary frame (PRM = 1).
    pub enum Primary {
        ResetLinkStates = 0 => "RESET_LINK_STATES",
        TestLinkStates = 2 => "TEST_LINK_STATES",
        ConfirmedUserData = 3 => "CONFIRMED_USER_DATA",
        UnconfirmedUserData = 4 => "UNCONFIRMED_USER_DATA",
        RequestLinkStatus = 9 => "REQUEST_LINK_STATUS",
    }
}

wyrm_core::wire_enum! {
    /// Link function codes of a secondary frame (PRM = 0).
    pub enum Secondary {
        Ack = 0 => "ACK",
        Nack = 1 => "NACK",
        LinkStatus = 11 => "LINK_STATUS",
        NotSupported = 15 => "NOT_SUPPORTED",
    }
}

/// The function of a frame: PRM and the 4-bit function code together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkFunc {
    /// A primary (initiating) frame.
    Primary(Primary),
    /// A secondary (answering) frame.
    Secondary(Secondary),
    /// A code this link does not know.
    Unknown { prm: bool, code: u8 },
}

impl LinkFunc {
    fn from_bits(prm: bool, code: u8) -> Self {
        let known = if prm {
            Primary::try_from(code).map(LinkFunc::Primary)
        } else {
            Secondary::try_from(code).map(LinkFunc::Secondary)
        };
        known.unwrap_or(LinkFunc::Unknown { prm, code })
    }

    /// PRM and the function code.
    fn bits(self) -> (bool, u8) {
        match self {
            LinkFunc::Primary(f) => (true, f.code()),
            LinkFunc::Secondary(f) => (false, f.code()),
            LinkFunc::Unknown { prm, code } => (prm, code & 0x0F),
        }
    }
}

/// The control octet: DIR, PRM, FCB, FCV (DFC on a secondary frame) and
/// the function code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Control {
    /// Sent by a master.
    pub dir: bool,
    pub fcb: bool,
    pub fcv: bool,
    /// PRM and the function code.
    pub func: LinkFunc,
}

impl Control {
    pub fn primary(dir: bool, f: Primary) -> Self {
        Control {
            dir,
            fcb: false,
            fcv: false,
            func: LinkFunc::Primary(f),
        }
    }

    pub fn secondary(dir: bool, f: Secondary) -> Self {
        Control {
            dir,
            fcb: false,
            fcv: false,
            func: LinkFunc::Secondary(f),
        }
    }

    pub fn byte(self) -> u8 {
        let bit = |on: bool, b: u8| if on { b } else { 0 };
        let (prm, code) = self.func.bits();
        bit(self.dir, 0x80) | bit(prm, 0x40) | bit(self.fcb, 0x20) | bit(self.fcv, 0x10) | code
    }

    pub fn from_byte(b: u8) -> Self {
        Control {
            dir: b & 0x80 != 0,
            fcb: b & 0x20 != 0,
            fcv: b & 0x10 != 0,
            func: LinkFunc::from_bits(b & 0x40 != 0, b & 0x0F),
        }
    }

    /// A primary (initiating) frame.
    pub fn prm(self) -> bool {
        self.func.bits().0
    }

    /// The function of a primary frame.
    pub fn primary_func(self) -> Option<Primary> {
        match self.func {
            LinkFunc::Primary(f) => Some(f),
            _ => None,
        }
    }

    /// The function of a secondary frame.
    pub fn secondary_func(self) -> Option<Secondary> {
        match self.func {
            LinkFunc::Secondary(f) => Some(f),
            _ => None,
        }
    }
}

/// One link frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub control: Control,
    pub dest: u16,
    pub src: u16,
    /// The user data (a transport segment), at most [`MAX_DATA`] octets.
    pub data: Vec<u8>,
}

/// Why octets are not a frame.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FrameError {
    #[error("user data of {0} octets, more than 250")]
    TooLong(usize),
    #[error("length octet {0} is below 5")]
    Length(u8),
    #[error("header CRC does not match")]
    HeaderCrc,
    #[error("data block CRC does not match")]
    DataCrc,
}

/// Append the octets of the frame `control`, `dest`, `src`, `data` to
/// `out`; nothing is appended when `data` is too long.
pub fn encode_into(
    out: &mut Vec<u8>,
    control: Control,
    dest: u16,
    src: u16,
    data: &[u8],
) -> Result<(), FrameError> {
    let n = data.len();
    let len = u8::try_from(n + 5)
        .ok()
        .filter(|_| n <= MAX_DATA)
        .ok_or(FrameError::TooLong(n))?;
    out.reserve(HEADER + n + 2 * n.div_ceil(BLOCK));
    let [d0, d1] = dest.to_le_bytes();
    let [s0, s1] = src.to_le_bytes();
    let head = [START[0], START[1], len, control.byte(), d0, d1, s0, s1];
    out.extend_from_slice(&head);
    out.extend_from_slice(&crc(&head).to_le_bytes());
    for block in data.chunks(BLOCK) {
        out.extend_from_slice(block);
        out.extend_from_slice(&crc(block).to_le_bytes());
    }
    Ok(())
}

impl Frame {
    pub fn new(control: Control, dest: u16, src: u16, data: Vec<u8>) -> Self {
        Frame {
            control,
            dest,
            src,
            data,
        }
    }

    /// The frame's octets.
    pub fn encode(&self) -> Result<Vec<u8>, FrameError> {
        let mut out = Vec::new();
        encode_into(&mut out, self.control, self.dest, self.src, &self.data)?;
        Ok(out)
    }
}

/// Where the next frame may start in `buf`: the first `05 64`, else the
/// last octet when it is `05` (its `64` may come next), else the end.
fn next_start(buf: &[u8]) -> usize {
    match buf.windows(2).position(|w| w == START) {
        Some(at) => at,
        None if buf.last() == Some(&START[0]) => buf.len() - 1,
        None => buf.len(),
    }
}

/// Finds frames in a byte stream: octets in, frames out. A block whose
/// CRC does not match is reported and skipped; the decoder then goes on at
/// the next `05 64`.
#[derive(Debug, Default)]
pub struct Decoder {
    buf: VecDeque<u8>,
}

impl Decoder {
    pub fn push(&mut self, bytes: &[u8]) {
        self.buf.extend(bytes);
        // Never grow without bound on a line that sends no frame.
        let excess = self.buf.len().saturating_sub(MAX_BUFFER);
        self.buf.drain(..excess);
    }

    /// The next whole frame, an error for a broken one, `None` when more
    /// octets are needed.
    pub fn next_frame(&mut self) -> Option<Result<Frame, FrameError>> {
        let skip = next_start(self.buf.make_contiguous());
        self.buf.drain(..skip);
        let (step, r) = Self::frame_at(self.buf.make_contiguous())?;
        self.buf.drain(..step);
        Some(r)
    }

    /// The frame at the start of `buf` and the octets it takes; a broken
    /// one takes the octets up to the next start octets.
    fn frame_at(buf: &[u8]) -> Option<(usize, Result<Frame, FrameError>)> {
        let &[_, _, len, ctrl, d0, d1, s0, s1, c0, c1] = buf.first_chunk::<HEADER>()?;
        let broken = |e: FrameError| {
            let rest = buf.get(1..).unwrap_or_default();
            Some((1 + next_start(rest), Err(e)))
        };
        if crc(buf.get(..8)?) != u16::from_le_bytes([c0, c1]) {
            return broken(FrameError::HeaderCrc);
        }
        if len < 5 {
            return broken(FrameError::Length(len));
        }
        let n = usize::from(len) - 5;
        let total = HEADER + n + 2 * n.div_ceil(BLOCK);
        let body = buf.get(HEADER..total)?;
        let mut data = Vec::with_capacity(n);
        for block in body.chunks(BLOCK + 2) {
            match block.split_last_chunk::<2>() {
                Some((block, sum)) if crc(block) == u16::from_le_bytes(*sum) => {
                    data.extend_from_slice(block);
                }
                _ => return broken(FrameError::DataCrc),
            }
        }
        let frame = Frame {
            control: Control::from_byte(ctrl),
            dest: u16::from_le_bytes([d0, d1]),
            src: u16::from_le_bytes([s0, s1]),
            data,
        };
        Some((total, Ok(frame)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The check value of `CRC-16/DNP` in the Catalogue of parametrised CRC
    /// algorithms (Greg Cook, reveng): CRC of the ASCII text "123456789".
    #[test]
    fn crc_check_value() {
        assert_eq!(crc(b"123456789"), 0xEA82);
    }

    /// RESET_LINK_STATES from master 1024 to outstation 1, as in the link
    /// layer tests of opendnp3 (`05 64 05 C0 01 00 00 04 E9 21`).
    #[test]
    fn reset_link_states_frame() {
        let f = Frame::new(
            Control::primary(true, Primary::ResetLinkStates),
            1,
            1024,
            Vec::new(),
        );
        let bytes = f.encode().unwrap();
        assert_eq!(
            bytes,
            [0x05, 0x64, 0x05, 0xC0, 0x01, 0x00, 0x00, 0x04, 0xE9, 0x21]
        );
        let mut d = Decoder::default();
        d.push(&bytes);
        assert_eq!(d.next_frame(), Some(Ok(f)));
        assert_eq!(d.next_frame(), None);
    }

    #[test]
    fn frames_with_data_round_trip_and_resync() {
        let data: Vec<u8> = (0..40).collect();
        let f = Frame::new(
            Control::primary(true, Primary::UnconfirmedUserData),
            1024,
            1,
            data,
        );
        let bytes = f.encode().unwrap();
        // 10 header + 40 data + 3 block CRCs
        assert_eq!(bytes.len(), 10 + 40 + 6);
        assert_eq!(bytes[2], 45);
        let mut d = Decoder::default();
        // noise before, a frame split in two pushes
        d.push(&[0x00, 0x05, 0x11]);
        d.push(&bytes[..20]);
        assert_eq!(d.next_frame(), None);
        d.push(&bytes[20..]);
        assert_eq!(d.next_frame(), Some(Ok(f.clone())));
        // a broken data block is reported, the next frame still found
        let mut broken = bytes.clone();
        broken[15] ^= 0xFF;
        d.push(&broken);
        d.push(&bytes);
        assert_eq!(d.next_frame(), Some(Err(FrameError::DataCrc)));
        assert_eq!(d.next_frame(), Some(Ok(f)));
    }

    /// The table gives what the bitwise algorithm gives.
    #[test]
    fn crc_table_matches_the_bitwise_crc() {
        fn bitwise(data: &[u8]) -> u16 {
            let mut crc: u16 = 0;
            for &b in data {
                crc ^= u16::from(b);
                for _ in 0..8 {
                    crc = if crc & 1 != 0 {
                        (crc >> 1) ^ 0xA6BC
                    } else {
                        crc >> 1
                    };
                }
            }
            !crc
        }
        let data: Vec<u8> = (0..=255u8).chain((0..=255u8).rev()).collect();
        for n in [0, 1, 2, 8, 16, 255, 512] {
            assert_eq!(crc(&data[..n]), bitwise(&data[..n]), "{n} octets");
        }
    }

    /// A broken header is skipped to the next start octets in one step;
    /// octets beyond the buffer bound are dropped from the front.
    #[test]
    fn a_broken_header_skips_to_the_next_start() {
        let f = Frame::new(
            Control::primary(true, Primary::UnconfirmedUserData),
            1024,
            1,
            vec![1, 2, 3],
        );
        let good = f.encode().unwrap();
        let mut broken = good.clone();
        broken[8] ^= 0xFF; // header CRC
        let mut d = Decoder::default();
        d.push(&broken);
        d.push(&[0x00, 0x05]);
        d.push(&good);
        assert_eq!(d.next_frame(), Some(Err(FrameError::HeaderCrc)));
        assert_eq!(d.next_frame(), Some(Ok(f.clone())));
        assert_eq!(d.next_frame(), None);
        // a lone 05 at the end waits for its 64
        d.push(&[0x05]);
        assert_eq!(d.next_frame(), None);
        d.push(&good[1..]);
        assert_eq!(d.next_frame(), Some(Ok(f)));
        d.push(&vec![0u8; MAX_BUFFER + 10]);
        assert_eq!(d.buf.len(), MAX_BUFFER);
        assert_eq!(d.next_frame(), None);
        assert!(d.buf.is_empty());
    }

    #[test]
    fn several_frames_in_one_buffer() {
        let mut out = Vec::new();
        let c = Control::primary(true, Primary::UnconfirmedUserData);
        encode_into(&mut out, c, 1, 2, &[9; 20]).unwrap();
        encode_into(&mut out, c, 1, 2, &[]).unwrap();
        assert_eq!(
            encode_into(&mut out, c, 1, 2, &[0; 251]),
            Err(FrameError::TooLong(251))
        );
        assert_eq!(out.len(), (10 + 20 + 4) + 10);
        let mut d = Decoder::default();
        d.push(&out);
        assert_eq!(d.next_frame().unwrap().unwrap().data, vec![9; 20]);
        assert!(d.next_frame().unwrap().unwrap().data.is_empty());
        assert_eq!(
            Control::from_byte(0x4E).func,
            LinkFunc::Unknown {
                prm: true,
                code: 14
            }
        );
        assert_eq!(Control::from_byte(0x4E).byte(), 0x4E);
        assert_eq!(MAX_FRAME, 292);
    }

    #[test]
    fn control_octet() {
        let c = Control::from_byte(0xC4);
        assert!(c.dir && c.prm());
        assert_eq!(c.primary_func(), Some(Primary::UnconfirmedUserData));
        assert_eq!(c.byte(), 0xC4);
        let s = Control::secondary(false, Secondary::LinkStatus);
        assert_eq!(s.byte(), 0x0B);
        assert_eq!(
            Control::from_byte(0x0B).secondary_func(),
            Some(Secondary::LinkStatus)
        );
    }
}
