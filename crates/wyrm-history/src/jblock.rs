//! The journal block of ADR 0053: up to 4096 change-journal entries of one
//! day file, `seq → (series, t)`, packed small.
//!
//! Layout: `[format u8 = 1][count LEB128][first seq u64 LE][last seq u64 LE]`
//! (another format byte is refused as corrupt: a newer broker's block),
//! then for each
//! entry the `seq` as a LEB128 delta from the previous entry (the first entry
//! is the header's `first seq` and has no delta), the series as LEB128 and `t`
//! as a zigzag LEB128 delta from the previous entry's `t` (the first from 0).
//! Reading never panics and never reserves more than the bytes can hold.

use crate::block::{put_varint, unzz, zz, BlockError, Reader};

/// The most entries of one journal block.
pub(crate) const JOURNAL_BLOCK: usize = 4096;

/// The format byte this code writes and reads, first in every block.
const FORMAT: u8 = 1;

/// The fewest bytes one entry takes: a series and a `t` delta, one byte each.
const MIN_ENTRY: usize = 2;

/// Packs `(seq, series, t)` entries, `seq` strictly increasing.
pub(crate) fn encode(entries: &[(u64, u32, u64)]) -> Result<Vec<u8>, BlockError> {
    let (Some(first), Some(last)) = (entries.first(), entries.last()) else {
        return Err(BlockError::Input("a journal block needs an entry"));
    };
    if entries.len() > JOURNAL_BLOCK {
        return Err(BlockError::Input("too many journal entries"));
    }
    let mut out = Vec::with_capacity(entries.len() * 5 + 25);
    out.push(FORMAT);
    put_varint(&mut out, u64::try_from(entries.len()).unwrap_or(u64::MAX));
    out.extend_from_slice(&first.0.to_le_bytes());
    out.extend_from_slice(&last.0.to_le_bytes());
    let (mut prev_seq, mut prev_t) = (first.0, 0u64);
    for (i, &(seq, series, t)) in entries.iter().enumerate() {
        if i > 0 {
            if seq <= prev_seq {
                return Err(BlockError::Input("journal seq must increase"));
            }
            put_varint(&mut out, seq - prev_seq);
            prev_seq = seq;
        }
        put_varint(&mut out, u64::from(series));
        put_varint(&mut out, zz(delta(t, prev_t)));
        prev_t = t;
    }
    Ok(out)
}

/// `a - b` as the signed distance on the wrapping `u64` circle.
fn delta(a: u64, b: u64) -> i64 {
    i64::from_le_bytes(a.wrapping_sub(b).to_le_bytes())
}

fn header(r: &mut Reader<'_>) -> Result<(usize, u64, u64), BlockError> {
    if r.byte()? != FORMAT {
        return Err(BlockError::Corrupt("unknown journal block format"));
    }
    let Ok(count) = usize::try_from(r.varint()?) else {
        return Err(BlockError::Corrupt("bad count"));
    };
    if count == 0 || count > JOURNAL_BLOCK {
        return Err(BlockError::Corrupt("bad entry count"));
    }
    let mut u = [0u8; 8];
    u.copy_from_slice(r.take(8)?);
    let first = u64::from_le_bytes(u);
    u.copy_from_slice(r.take(8)?);
    let last = u64::from_le_bytes(u);
    if first > last || (count == 1 && first != last) {
        return Err(BlockError::Corrupt("bad seq range"));
    }
    Ok((count, first, last))
}

/// Appends the block's entries to `out`.
pub(crate) fn decode(bytes: &[u8], out: &mut Vec<(u64, u32, u64)>) -> Result<(), BlockError> {
    let mut r = Reader { b: bytes, p: 0 };
    let (count, first, last) = header(&mut r)?;
    if r.rest().len() < count.saturating_mul(MIN_ENTRY) {
        return Err(BlockError::Corrupt("block ends early"));
    }
    let start = out.len();
    out.reserve(count);
    let (mut seq, mut t) = (first, 0u64);
    let mut read = || -> Result<(), BlockError> {
        for i in 0..count {
            if i > 0 {
                let step = r.varint()?;
                if step == 0 {
                    return Err(BlockError::Corrupt("journal seq does not increase"));
                }
                seq = seq
                    .checked_add(step)
                    .ok_or(BlockError::Corrupt("seq overflow"))?;
            }
            let Ok(series) = u32::try_from(r.varint()?) else {
                return Err(BlockError::Corrupt("series out of range"));
            };
            t = t.wrapping_add_signed(unzz(r.varint()?));
            out.push((seq, series, t));
        }
        if seq != last || !r.is_empty() {
            return Err(BlockError::Corrupt(
                "journal block does not match its header",
            ));
        }
        Ok(())
    };
    let res = read();
    if res.is_err() {
        out.truncate(start);
    }
    res
}

/// The last `seq` of a block, from its header alone.
pub(crate) fn last_seq(bytes: &[u8]) -> Result<u64, BlockError> {
    let mut r = Reader { b: bytes, p: 0 };
    header(&mut r).map(|h| h.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
    }

    /// Flushes of 10 series; `seq` leaves gaps (rows of other days), the
    /// `t` of a flush is one instant, one late row jumps back a day.
    fn entries(n: usize) -> Vec<(u64, u32, u64)> {
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
        let (mut seq, mut t) = (1_000_000u64, 1_800_000_000_000_000u64);
        let mut v = Vec::new();
        while v.len() < n {
            t += 5_000_000;
            for s in 0..10u32 {
                seq += 1 + u64::from(rng.next().is_multiple_of(40)) * (1 + rng.next() % 30);
                let row_t = if v.len() == 2000 {
                    t - 86_400_000_000
                } else {
                    t + rng.next() % 3
                };
                v.push((seq, s, row_t));
            }
        }
        v.truncate(n);
        v
    }

    #[test]
    fn round_trip() {
        let e = entries(JOURNAL_BLOCK);
        let bytes = encode(&e).unwrap();
        let mut out = vec![(7, 7, 7)];
        decode(&bytes, &mut out).unwrap();
        assert_eq!(out[0], (7, 7, 7));
        assert_eq!(&out[1..], &e[..]);
        for n in [1usize, 2, 3] {
            let bytes = encode(&e[..n]).unwrap();
            let mut out = Vec::new();
            decode(&bytes, &mut out).unwrap();
            assert_eq!(out, &e[..n]);
        }
        let extremes = [(0, 0, 0), (1, u32::MAX, u64::MAX), (u64::MAX, 3, 0)];
        let mut out = Vec::new();
        decode(&encode(&extremes).unwrap(), &mut out).unwrap();
        assert_eq!(out, extremes);
    }

    #[test]
    fn small_entries() {
        let e = entries(JOURNAL_BLOCK);
        let bytes = encode(&e).unwrap();
        assert!(bytes.len() <= 5 * e.len(), "{} B", bytes.len());
    }

    #[test]
    fn last_seq_without_decoding() {
        let e = entries(100);
        let bytes = encode(&e).unwrap();
        let want = e.last().unwrap().0;
        assert_eq!(last_seq(&bytes).unwrap(), want);
        // The header alone is enough.
        let head = &bytes[..bytes.len().min(1 + 3 + 16)];
        assert_eq!(last_seq(head).unwrap(), want);
    }

    #[test]
    fn corrupt_is_an_error() {
        let e = entries(300);
        let bytes = encode(&e).unwrap();
        for cut in 0..bytes.len() {
            let mut out = Vec::new();
            assert!(decode(&bytes[..cut], &mut out).is_err(), "cut {cut}");
            assert!(out.is_empty());
        }
        let mut long = bytes.clone();
        long.push(0);
        assert!(decode(&long, &mut Vec::new()).is_err());
        // A huge count with no bytes behind it reserves nothing.
        let mut huge = vec![FORMAT];
        put_varint(&mut huge, u64::MAX);
        assert!(decode(&huge, &mut Vec::new()).is_err());
        let mut big = vec![FORMAT];
        put_varint(&mut big, 4096);
        big.extend_from_slice(&[0; 16]);
        assert!(decode(&big, &mut Vec::new()).is_err());
        // Another format byte: a newer broker's block, refused.
        for f in [0u8, 2, 0xff] {
            let mut b = bytes.clone();
            b[0] = f;
            assert!(matches!(
                decode(&b, &mut Vec::new()),
                Err(BlockError::Corrupt(_))
            ));
            assert!(last_seq(&b).is_err());
        }
        assert_eq!(bytes[0], FORMAT);
        // Flipped bytes never panic.
        for i in 0..bytes.len() {
            let mut b = bytes.clone();
            b[i] ^= 0xff;
            let _ = decode(&b, &mut Vec::new());
            let _ = last_seq(&b);
        }
    }

    #[test]
    fn bad_input_is_refused() {
        assert!(encode(&[]).is_err());
        assert!(encode(&[(2, 0, 0), (2, 0, 0)]).is_err());
        assert!(encode(&[(3, 0, 0), (2, 0, 0)]).is_err());
        let many: Vec<_> = (0..=4096u64).map(|i| (i, 0, 0)).collect();
        assert!(encode(&many).is_err());
    }
}
