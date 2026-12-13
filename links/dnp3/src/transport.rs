//! DNP3 transport function (IEEE 1815-2012 §8): an application fragment cut
//! into segments of at most 249 octets, each behind one header octet
//! `FIN | FIR | SEQ(6)`, one segment per link frame.

/// Application octets of one segment at most (a link frame's 250 less the
/// header octet).
pub const MAX_SEGMENT: usize = 249;
/// The largest fragment a master takes (well beyond the usual 2048).
pub const MAX_FRAGMENT: usize = 8192;

const FIN: u8 = 0x80;
const FIR: u8 = 0x40;

/// Hand each segment of `apdu` (its header octet and data) to `each`, in
/// order, numbered from `seq` (which moves on). The segments are made in
/// one buffer on the stack: nothing is allocated.
pub fn each_segment<E>(
    apdu: &[u8],
    seq: &mut u8,
    mut each: impl FnMut(&[u8]) -> Result<(), E>,
) -> Result<(), E> {
    let mut seg = [0u8; MAX_SEGMENT + 1];
    let mut chunks = apdu.chunks(MAX_SEGMENT).peekable();
    let mut first = true;
    loop {
        let chunk = match chunks.next() {
            Some(c) => c,
            // an empty fragment is one empty segment
            None if first => &[],
            None => return Ok(()),
        };
        let last = chunks.peek().is_none();
        let mut head = *seq & 0x3F;
        if first {
            head |= FIR;
        }
        if last {
            head |= FIN;
        }
        *seq = (*seq + 1) & 0x3F;
        let (h, data) = seg.split_at_mut(1);
        h.fill(head);
        let n = chunk.len();
        if let Some(d) = data.get_mut(..n) {
            d.copy_from_slice(chunk);
        }
        each(seg.get(..=n).unwrap_or_default())?;
        if last {
            return Ok(());
        }
        first = false;
    }
}

/// The segments of `apdu`, numbered from `seq` (which moves on).
pub fn segments(apdu: &[u8], seq: &mut u8) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let done: Result<(), std::convert::Infallible> = each_segment(apdu, seq, |s| {
        out.push(s.to_vec());
        Ok(())
    });
    match done {
        Ok(()) => out,
        Err(never) => match never {},
    }
}

/// Joins the segments of one source into fragments. A segment out of
/// sequence or without a first one drops what was gathered.
#[derive(Debug, Default)]
pub struct Reassembly {
    buf: Vec<u8>,
    /// The sequence the next segment must carry; `None`: wait for FIR.
    next: Option<u8>,
}

/// What a segment did.
#[derive(Debug, PartialEq, Eq)]
pub enum Segment {
    /// The fragment is complete.
    Done(Vec<u8>),
    /// More segments follow.
    More,
    /// The segment was dropped (out of sequence, no first segment, too
    /// long).
    Dropped,
}

impl Reassembly {
    pub fn push(&mut self, tpdu: &[u8]) -> Segment {
        let Some((&head, data)) = tpdu.split_first() else {
            return Segment::Dropped;
        };
        let seq = head & 0x3F;
        if head & FIR != 0 {
            self.buf.clear();
        } else if self.next != Some(seq) {
            self.buf.clear();
            self.next = None;
            return Segment::Dropped;
        }
        if self.buf.len() + data.len() > MAX_FRAGMENT {
            self.buf.clear();
            self.next = None;
            return Segment::Dropped;
        }
        self.buf.extend_from_slice(data);
        if head & FIN != 0 {
            self.next = None;
            return Segment::Done(std::mem::take(&mut self.buf));
        }
        self.next = Some((seq + 1) & 0x3F);
        Segment::More
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_segment() {
        let mut seq = 5;
        let s = segments(&[0xC0, 0x01], &mut seq);
        assert_eq!(s, vec![vec![0xC5, 0xC0, 0x01]]);
        assert_eq!(seq, 6);
        // an empty fragment is one segment of its header alone
        assert_eq!(segments(&[], &mut seq), vec![vec![0xC6]]);
        assert_eq!(seq, 7);
        let mut r = Reassembly::default();
        assert_eq!(r.push(&s[0]), Segment::Done(vec![0xC0, 0x01]));
    }

    #[test]
    fn many_segments_wrap_and_join() {
        let apdu: Vec<u8> = (0..600u32)
            .map(|i| u8::try_from(i % 251).unwrap())
            .collect();
        let mut seq = 63;
        let s = segments(&apdu, &mut seq);
        assert_eq!(s.len(), 3);
        assert_eq!(s[0][0], FIR | 63);
        assert_eq!(s[1][0], 0);
        assert_eq!(s[2][0], FIN | 1);
        let mut r = Reassembly::default();
        assert_eq!(r.push(&s[0]), Segment::More);
        assert_eq!(r.push(&s[1]), Segment::More);
        assert_eq!(r.push(&s[2]), Segment::Done(apdu.clone()));
        // a segment out of order is dropped
        assert_eq!(r.push(&s[0]), Segment::More);
        assert_eq!(r.push(&s[2]), Segment::Dropped);
        assert_eq!(r.push(&s[1]), Segment::Dropped);
    }
}
