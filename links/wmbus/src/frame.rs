//! The data link layer of wireless M-Bus (EN 13757-4 §12): the CRCs of
//! frame formats A and B, and the first block of a frame (L, C, M, A).
//!
//! A receiver stick checks the CRCs and hands the frame over without them
//! (iM871A, AMB8465); a software radio may hand it over with them
//! (`rtl_wmbus`). [`without_crcs`] takes either: a frame whose L field
//! counts its bytes as they are is taken as is, unless it is a format B
//! frame whose CRCs check; a longer one must be a format A frame whose
//! CRCs all check.

use wyrm_link_mbus::records::{Id, Ident};
use wyrm_link_mbus::units::{Manufacturer, Medium};

/// The polynomial of the frame CRC (EN 13757-4 §12.4).
const CRC_POLY: u16 = 0x3D65;

/// Bytes of the first block: L, C, M (2), A (6).
pub const FIRST_BLOCK: usize = 10;
/// Data bytes of a further block of format A.
const BLOCK_A: usize = 16;
/// Data bytes of the second block of format B (with its CRC: 118 bytes).
const BLOCK_B2: usize = 116;

/// The C field of a frame from a meter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// `SND_NR` 44: a meter's periodic data.
    SndNr,
    /// `SND_IR` 46: a meter in installation mode.
    SndIr,
    /// `ACC_NR` 47: no data, an offer to talk.
    AccNr,
    /// `ACC_DMD` 48: an access demand (an alarm).
    AccDmd,
    /// `RSP_UD` 08 (with or without FCB, 18/28/38): an answer to a request.
    RspUd,
    /// Any other C field, as on the wire.
    Other(u8),
}

impl Control {
    const SND_NR: u8 = 0x44;
    const SND_IR: u8 = 0x46;
    const ACC_NR: u8 = 0x47;
    const ACC_DMD: u8 = 0x48;
    const RSP_UD: u8 = 0x08;

    pub fn of(c: u8) -> Control {
        match c {
            Self::SND_NR => Control::SndNr,
            Self::SND_IR => Control::SndIr,
            Self::ACC_NR => Control::AccNr,
            Self::ACC_DMD => Control::AccDmd,
            c if c & 0xCF == Self::RSP_UD => Control::RspUd,
            c => Control::Other(c),
        }
    }

    /// A frame a meter sends (what a receiver may expect to hear).
    pub fn from_meter(self) -> bool {
        !matches!(self, Control::Other(_))
    }
}

/// CRC-16 of EN 13757-4 over `bytes`.
pub fn crc(bytes: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for &b in bytes {
        crc ^= u16::from(b) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ CRC_POLY
            } else {
                crc << 1
            };
        }
    }
    !crc
}

/// A frame that cannot be taken.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FrameError {
    #[error("a frame of {0} bytes is shorter than its first block")]
    Short(usize),
    #[error("the L field says {said} bytes, the frame has {has}")]
    Length { said: usize, has: usize },
    #[error("CRC of block {0} does not check")]
    Crc(usize),
}

/// `bytes` with the CRC of its end checked and cut: the data before it.
fn block(bytes: &[u8]) -> Option<&[u8]> {
    let (data, c) = bytes.split_at_checked(bytes.len().checked_sub(2)?)?;
    let [hi, lo] = <[u8; 2]>::try_from(c).ok()?;
    (crc(data) == u16::from_be_bytes([hi, lo])).then_some(data)
}

/// A format A frame without its CRCs: the first block and each block of
/// 16 bytes carry their own.
fn strip_a(raw: &[u8]) -> Result<Vec<u8>, FrameError> {
    let first = raw
        .get(..FIRST_BLOCK + 2)
        .ok_or(FrameError::Short(raw.len()))?;
    let mut out = block(first).ok_or(FrameError::Crc(1))?.to_vec();
    let rest = raw.get(FIRST_BLOCK + 2..).unwrap_or_default();
    for (n, b) in rest.chunks(BLOCK_A + 2).enumerate() {
        out.extend_from_slice(block(b).ok_or(FrameError::Crc(n + 2))?);
    }
    Ok(out)
}

/// A format B frame without its CRCs: the second block's CRC covers the
/// first two blocks, a third block carries its own.
fn strip_b(raw: &[u8]) -> Option<Vec<u8>> {
    let two = raw.len().min(FIRST_BLOCK + BLOCK_B2 + 2);
    let mut out = block(raw.get(..two)?)?.to_vec();
    if raw.len() > two {
        out.extend_from_slice(block(raw.get(two..)?)?);
    }
    Some(out)
}

/// `raw` with the L field set to `out`'s length after it.
fn with_l(mut out: Vec<u8>) -> Vec<u8> {
    let l = out.len().saturating_sub(1);
    if let (Some(first), Ok(l)) = (out.first_mut(), u8::try_from(l)) {
        *first = l;
    }
    out
}

/// The frame without its link layer CRCs, the L field counting what is
/// left (see the module).
pub fn without_crcs(raw: &[u8]) -> Result<Vec<u8>, FrameError> {
    let l = usize::from(*raw.first().ok_or(FrameError::Short(0))?);
    if raw.len() < FIRST_BLOCK + 1 {
        return Err(FrameError::Short(raw.len()));
    }
    if raw.len() == l + 1 {
        return Ok(strip_b(raw).map_or_else(|| raw.to_vec(), with_l));
    }
    // Format A: L counts the data, not the CRCs.
    let data = l + 1;
    let blocks = 1 + data.saturating_sub(FIRST_BLOCK).div_ceil(BLOCK_A);
    if raw.len() != data + 2 * blocks {
        return Err(FrameError::Length {
            said: data,
            has: raw.len(),
        });
    }
    strip_a(raw)
}

/// The first block of a frame, without its CRC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dll {
    pub c: Control,
    /// The M field as on the wire (little endian).
    pub m: [u8; 2],
    /// The A field as on the wire: identification (4, BCD, little
    /// endian), version, device type.
    pub a: [u8; 6],
}

impl Dll {
    pub fn manufacturer(&self) -> Manufacturer {
        Manufacturer(u16::from_le_bytes(self.m))
    }

    /// The identification number, most significant digits first.
    pub fn id(&self) -> Id {
        let [a0, a1, a2, a3, ..] = self.a;
        Id([a3, a2, a1, a0])
    }

    pub fn version(&self) -> u8 {
        self.a[4]
    }

    pub fn medium(&self) -> Medium {
        Medium(self.a[5])
    }

    pub fn ident(&self) -> Ident {
        Ident {
            id: self.id(),
            manufacturer: self.manufacturer(),
            version: self.version(),
            medium: self.medium(),
        }
    }
}

/// A frame (CRCs cut) as its link layer and the rest, from the CI field.
pub fn parse(frame: &[u8]) -> Result<(Dll, &[u8]), FrameError> {
    let l = usize::from(*frame.first().ok_or(FrameError::Short(0))?);
    if frame.len() != l + 1 {
        return Err(FrameError::Length {
            said: l + 1,
            has: frame.len(),
        });
    }
    let (head, rest) = frame
        .split_at_checked(FIRST_BLOCK)
        .ok_or(FrameError::Short(frame.len()))?;
    let [_, c, m0, m1, a0, a1, a2, a3, a4, a5] =
        <[u8; FIRST_BLOCK]>::try_from(head).map_err(|_e| FrameError::Short(frame.len()))?;
    Ok((
        Dll {
            c: Control::of(c),
            m: [m0, m1],
            a: [a0, a1, a2, a3, a4, a5],
        },
        rest,
    ))
}

/// Append the CRCs of format A to a frame without them (the simulator).
pub fn with_crcs_a(frame: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(frame.len() + 2 * (frame.len() / BLOCK_A + 2));
    let (first, rest) = frame.split_at(FIRST_BLOCK.min(frame.len()));
    out.extend_from_slice(first);
    out.extend_from_slice(&crc(first).to_be_bytes());
    for b in rest.chunks(BLOCK_A) {
        out.extend_from_slice(b);
        out.extend_from_slice(&crc(b).to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        wyrm_core::hex::decode(&s.replace(' ', "")).unwrap()
    }

    /// A Kamstrup frame (wmbusmeters `simulation_c1.txt`): format B as a
    /// C1 receiver hands it over (`efr32_dongle.sh`), CRCs included.
    const KAMSTRUP_B: &str = "2C442D2C998734761B168D2091D37CAC21576C7802FF207100041308190000441308190000615B7F616713FD65";

    #[test]
    fn format_b_crc_is_cut_and_l_follows() {
        let raw = hex(KAMSTRUP_B);
        let f = without_crcs(&raw).unwrap();
        assert_eq!(f.len(), raw.len() - 2);
        assert_eq!(f[0], 0x2A);
        assert_eq!(&f[1..], &raw[1..raw.len() - 2]);
    }

    #[test]
    fn a_frame_without_crcs_is_taken_as_it_is() {
        let raw = hex("2A442D2C998734761B168D2091D37CAC21E1D68CDAFFCD3DC452BD802913FF7B1706CA9E355D6C2701CC24");
        assert_eq!(without_crcs(&raw).unwrap(), raw);
    }

    #[test]
    fn format_a_round_trip_and_a_broken_block() {
        let plain = hex("2A442D2C998734761B168D2091D37CAC21E1D68CDAFFCD3DC452BD802913FF7B1706CA9E355D6C2701CC24");
        let mut raw = with_crcs_a(&plain);
        assert_eq!(raw.len(), plain.len() + 2 * 4);
        assert_eq!(without_crcs(&raw).unwrap(), plain);
        raw[20] ^= 1;
        assert_eq!(without_crcs(&raw), Err(FrameError::Crc(2)));
        assert!(matches!(
            without_crcs(&raw[..raw.len() - 1]),
            Err(FrameError::Length { .. })
        ));
    }

    #[test]
    fn the_first_block_names_the_meter() {
        let raw = hex("2A442D2C998734761B168D2091D37CAC21E1D68CDAFFCD3DC452BD802913FF7B1706CA9E355D6C2701CC24");
        let (dll, rest) = parse(&raw).unwrap();
        assert_eq!(dll.c, Control::SndNr);
        assert_eq!(dll.manufacturer().to_string(), "KAM");
        assert_eq!(dll.id().to_string(), "76348799");
        assert_eq!(dll.version(), 0x1B);
        assert_eq!(dll.medium().0, 0x16);
        assert_eq!(rest[0], 0x8D);
        assert!(parse(&raw[..raw.len() - 1]).is_err());
    }
}
