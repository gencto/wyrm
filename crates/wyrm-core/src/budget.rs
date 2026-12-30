//! A decode charged against a budget: how much memory, how many items and how deep a nesting
//! one input may cost, whatever its encoded size.
//!
//! The size of an encoding says little of the memory its value takes, so a decode is charged for
//! the memory. Data from a party that is trusted less than the broker (the component of a WASM link or of a
//! flow node) is decoded through a [`DecodeBudget`]. Everything else is decoded with
//! [`from_slice`](crate::codec::from_slice), which counts nothing and costs nothing more.
//!
//! There is one decoder for both. The budget is the context of minicbor, and the types that make
//! lists and maps ask their context ([`Charge`]) before each allocation; the context `()` says yes
//! at no cost. Before that, [`DecodeBudget::walk`] reads the input once without an allocation:
//!
//! * it counts every item, also one that the decoder will skip;
//! * it charges every text and byte string, so a plain `String` field needs nothing of its own;
//! * it bounds the nesting, also of what is skipped.
//!
//! A type with a list or a map of its own must take the room for it from [`Charge::room`] or
//! [`Charge::entry`]. minicbor's `Decode` of `Vec<T>` and of `BTreeMap<K, V>` does not.

use crate::codec::{CodecError, Result};
use minicbor::data::Type;
use minicbor::{decode, Decode, Decoder};
use std::fmt;
use std::mem::size_of;

/// Most memory that one decoded answer may take, bytes.
pub const MAX_DECODED_BYTES: usize = 32 << 20;
/// Most items (numbers, texts, lists, maps, ends of lists) of one answer.
pub const MAX_DECODED_ITEMS: usize = 512 << 10;
/// Deepest nesting of one answer: a [`Value`](crate::Value) as deep as it may be, and the types
/// around it.
pub const MAX_DECODED_DEPTH: usize = crate::value::MAX_DEPTH + 8;

/// What the allocator may add to a small block, bytes.
const BLOCK: usize = 16;
/// Entries that a node of a `BTreeMap` has room for.
const NODE_ROOM: usize = 11;
/// Entries that a node of a `BTreeMap` holds at least, but for the root.
const NODE_LEAST: usize = 5;

const STRAY_BREAK: &str = "a break in the place of an item";

/// Which part of a [`DecodeBudget`] an input was over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Spent {
    #[error("more than {0} bytes when decoded")]
    Bytes(usize),
    #[error("more than {0} items")]
    Items(usize),
    #[error("nesting deeper than {0}")]
    Depth(usize),
}

/// What decoded data may still cost. Decodes that share one budget share its limits; one that
/// fails gives back what it took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeBudget {
    limit_bytes: usize,
    limit_items: usize,
    depth: usize,
    bytes: usize,
    items: usize,
    spent: Option<Spent>,
}

impl DecodeBudget {
    pub const fn new(bytes: usize, items: usize, depth: usize) -> Self {
        Self {
            limit_bytes: bytes,
            limit_items: items,
            depth,
            bytes,
            items,
            spent: None,
        }
    }

    /// The budget of one answer of a component: [`MAX_DECODED_BYTES`], [`MAX_DECODED_ITEMS`],
    /// [`MAX_DECODED_DEPTH`].
    pub const fn answer() -> Self {
        Self::new(MAX_DECODED_BYTES, MAX_DECODED_ITEMS, MAX_DECODED_DEPTH)
    }

    /// Bytes that are left.
    pub fn bytes_left(&self) -> usize {
        self.bytes
    }

    /// Decode one `T`. As [`from_slice`](crate::codec::from_slice), it does not look at what
    /// comes after it.
    pub fn decode<'b, T: Decode<'b, Self>>(&mut self, input: &'b [u8]) -> Result<T> {
        self.read(input, |d, budget| T::decode(d, budget))
    }

    /// [`walk`](Self::walk) the first item of `input`, then read it with `f`.
    pub fn read<'b, T>(
        &mut self,
        input: &'b [u8],
        f: impl FnOnce(&mut Decoder<'b>, &mut Self) -> core::result::Result<T, decode::Error>,
    ) -> Result<T> {
        self.charged(|budget| {
            let depth = budget.depth;
            budget.item(&mut Decoder::new(input), depth)?;
            f(&mut Decoder::new(input), budget)
        })
    }

    /// Read with `f`, which charges what it makes: data that is not CBOR, with
    /// [`count`](Self::count), [`text`](Self::text) and [`Charge`]. When it fails, the budget
    /// gets back what `f` took, and the error says so if the budget was the reason.
    pub fn charged<T, E: fmt::Display>(
        &mut self,
        f: impl FnOnce(&mut Self) -> core::result::Result<T, E>,
    ) -> Result<T> {
        let before = self.clone();
        f(self).map_err(|e| {
            let e = self.why(&e);
            *self = before;
            e
        })
    }

    /// Charge the items and the texts of the first item of `input`, and check its nesting.
    /// Nothing is allocated for it.
    pub fn walk(&mut self, input: &[u8]) -> Result<()> {
        let depth = self.depth;
        self.item(&mut Decoder::new(input), depth)
            .map_err(|e| self.why(&e))
    }

    fn why(&mut self, e: &impl fmt::Display) -> CodecError {
        match self.spent.take() {
            Some(s) => CodecError::Budget(s),
            None => CodecError::Decode(e.to_string()),
        }
    }

    fn over(&mut self, s: Spent) -> decode::Error {
        self.spent = Some(s);
        decode::Error::message(s)
    }

    fn take(&mut self, bytes: usize) -> core::result::Result<(), decode::Error> {
        match self.bytes.checked_sub(bytes) {
            Some(left) => {
                self.bytes = left;
                Ok(())
            }
            None => Err(self.over(Spent::Bytes(self.limit_bytes))),
        }
    }

    /// Charge a text or byte string of `len` bytes.
    pub fn text(&mut self, len: usize) -> core::result::Result<(), decode::Error> {
        self.take(len.saturating_add(BLOCK))
    }

    /// Charge one item.
    pub fn count(&mut self) -> core::result::Result<(), decode::Error> {
        match self.items.checked_sub(1) {
            Some(left) => {
                self.items = left;
                Ok(())
            }
            None => Err(self.over(Spent::Items(self.limit_items))),
        }
    }

    /// One item with all that is in it; it may hold `depth` levels.
    fn item(
        &mut self,
        d: &mut Decoder<'_>,
        depth: usize,
    ) -> core::result::Result<(), decode::Error> {
        self.count()?;
        let kind = d.datatype()?;
        let inner = match kind {
            Type::Array | Type::ArrayIndef | Type::Map | Type::MapIndef | Type::Tag => depth
                .checked_sub(1)
                .ok_or_else(|| self.over(Spent::Depth(self.depth)))?,
            _ => depth,
        };
        match kind {
            Type::Array | Type::ArrayIndef => {
                let n = d.array()?;
                self.items_of(d, n, inner)
            }
            Type::Map | Type::MapIndef => {
                let n = d.map()?;
                self.items_of(d, n.map(|n| n.saturating_mul(2)), inner)
            }
            Type::Tag => {
                d.tag()?;
                self.item(d, inner)
            }
            Type::StringIndef | Type::BytesIndef => self.parts(d, kind),
            // not CBOR, and `skip` would end such an item at another place than this walk
            Type::Break => Err(decode::Error::message(STRAY_BREAK)),
            Type::String | Type::Bytes => {
                let start = d.position();
                d.skip()?;
                self.text(d.position() - start)
            }
            _ => d.skip(),
        }
    }

    /// `n` items, or those up to the end of the list.
    fn items_of(
        &mut self,
        d: &mut Decoder<'_>,
        n: Option<u64>,
        depth: usize,
    ) -> core::result::Result<(), decode::Error> {
        match n {
            // a count that is not true ends with the input
            Some(n) => (0..n).try_for_each(|_| self.item(d, depth)),
            None => {
                while d.datatype()? != Type::Break {
                    self.item(d, depth)?;
                }
                self.count()?;
                d.skip()
            }
        }
    }

    /// A text or byte string in parts: it grows as they come, so for a moment there are two.
    fn parts(
        &mut self,
        d: &mut Decoder<'_>,
        kind: Type,
    ) -> core::result::Result<(), decode::Error> {
        let mut part = |len: usize| {
            self.count()?;
            self.take(len.saturating_mul(3).saturating_add(BLOCK))
        };
        if kind == Type::StringIndef {
            for s in d.str_iter()? {
                part(s?.len())?;
            }
        } else {
            for b in d.bytes_iter()? {
                part(b?.len())?;
            }
        }
        self.count()
    }
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for () {}
    impl Sealed for super::DecodeBudget {}
}

/// Who pays for the lists and maps of a decode: the context of `Decode`. `()` pays for all.
pub trait Charge: sealed::Sealed {
    /// `list` gets one more item: called before each `push`.
    fn room<T>(&mut self, list: &mut Vec<T>) -> core::result::Result<(), decode::Error>;

    /// A `BTreeMap<K, V>` of `len` entries gets one more.
    fn entry<K, V>(&mut self, len: usize) -> core::result::Result<(), decode::Error>;
}

impl Charge for () {
    #[inline(always)]
    fn room<T>(&mut self, _list: &mut Vec<T>) -> core::result::Result<(), decode::Error> {
        Ok(())
    }

    #[inline(always)]
    fn entry<K, V>(&mut self, _len: usize) -> core::result::Result<(), decode::Error> {
        Ok(())
    }
}

impl Charge for DecodeBudget {
    fn room<T>(&mut self, list: &mut Vec<T>) -> core::result::Result<(), decode::Error> {
        let (len, room) = (list.len(), list.capacity());
        if len == room {
            // the new block is there before the old one goes
            let more = room.saturating_mul(2).max(4);
            self.take(more.saturating_mul(size_of::<T>()).saturating_add(BLOCK))?;
            list.reserve_exact(more - len);
            if room > 0 {
                self.bytes += room * size_of::<T>() + BLOCK;
            }
        }
        Ok(())
    }

    /// A node for every [`NODE_LEAST`] entries: there are never more, in whatever order they come.
    fn entry<K, V>(&mut self, len: usize) -> core::result::Result<(), decode::Error> {
        if !len.is_multiple_of(NODE_LEAST) {
            return Ok(());
        }
        let node = NODE_ROOM * (size_of::<K>() + size_of::<V>()) + 2 * BLOCK;
        // a node that is not the first may be one with children
        let children = (NODE_ROOM + 1) * size_of::<usize>();
        self.take(if len == 0 { node } else { node + children })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{from_slice, to_vec};
    use crate::meta::MetaPatch;
    use crate::{HistRow, NodeMeta, Sample, SetRequest, Value};

    /// `n` lists of one item, one in the other, by the head of each.
    fn nested(heads: &[u8], n: usize) -> Vec<u8> {
        let mut b: Vec<u8> = heads.iter().copied().cycle().take(n).collect();
        b.push(0xf6);
        b
    }

    fn list(n: u32, item: &[u8]) -> Vec<u8> {
        let mut b = vec![0x9a];
        b.extend(n.to_be_bytes());
        b.extend(item.repeat(n as usize));
        b
    }

    #[test]
    fn each_part_of_the_budget_is_a_limit() {
        let spent = |mut b: DecodeBudget, input: &[u8]| match b.decode::<Value>(input) {
            Err(CodecError::Budget(s)) => {
                assert!(b.spent.is_none());
                Some(s)
            }
            Ok(_) => None,
            Err(e) => panic!("{e}"),
        };
        // the list and its items; the end of a list is an item
        let nulls = list(9, &[0xf6]);
        assert_eq!(spent(DecodeBudget::new(4096, 10, 1), &nulls), None);
        let nine = DecodeBudget::new(4096, 9, 1);
        assert_eq!(spent(nine.clone(), &nulls), Some(Spent::Items(9)));
        let open = [&[0x9f][..], &[0xf6; 8], &[0xff]].concat();
        assert_eq!(spent(nine, &open), Some(Spent::Items(9)));
        // bytes: a text by its length, a list by its room, a map by its node
        for (input, bytes) in [
            (to_vec(&Value::Str("x".repeat(500))).unwrap(), 500),
            (nulls, 9 * size_of::<Value>()),
            (vec![0xa1, 0x60, 0xf6], NODE_ROOM * size_of::<Value>()),
        ] {
            let small = DecodeBudget::new(bytes, 100, 9);
            assert_eq!(spent(small, &input), Some(Spent::Bytes(bytes)));
            assert_eq!(spent(DecodeBudget::new(4 * bytes, 100, 9), &input), None);
        }
        // depth, whatever makes it
        for head in [0x81, 0xc1] {
            let deep = |n| nested(&[head], n);
            assert_eq!(spent(DecodeBudget::new(9999, 99, 5), &deep(5)), None);
            let six = spent(DecodeBudget::new(9999, 99, 5), &deep(6));
            assert_eq!(six, Some(Spent::Depth(5)));
        }
        // a value as deep as may be, with the types around it
        let deep = nested(&[0x81], crate::value::MAX_DEPTH);
        assert_eq!(spent(DecodeBudget::answer(), &deep), None);
    }

    #[test]
    fn what_is_skipped_is_counted_too() {
        // {99: [[…]]}: a key that no `NodeMeta` has
        let unknown = |inner: &[u8]| [&[0xa1, 0x18, 99][..], inner].concat();
        let read = |b: &[u8]| DecodeBudget::answer().decode::<NodeMeta>(b);
        assert!(read(&unknown(&nested(&[0x81], 9))).is_ok());
        let deep = unknown(&nested(&[0x82, 0x9f], 100_000));
        assert!(matches!(
            read(&deep),
            Err(CodecError::Budget(Spent::Depth(MAX_DECODED_DEPTH)))
        ));
        let many = u32::try_from(MAX_DECODED_ITEMS).unwrap();
        assert!(matches!(
            read(&unknown(&list(many, &[0]))),
            Err(CodecError::Budget(Spent::Items(MAX_DECODED_ITEMS)))
        ));
    }

    #[test]
    fn decodes_share_a_budget_and_a_failed_one_gives_back() {
        let one = to_vec(&Value::Str("x".repeat(400))).unwrap();
        let mut b = DecodeBudget::new(1000, 100, 9);
        b.decode::<Value>(&one).unwrap();
        // no text at its end
        let left = b.clone();
        assert!(matches!(
            b.decode::<Value>(&[0x82, 0x61, b'a', 0xff]),
            Err(CodecError::Decode(_))
        ));
        assert_eq!(b, left);
        b.decode::<Value>(&one).unwrap();
        assert!(b.decode::<Value>(&one).is_err());
        assert!(b.decode::<Value>(&[0xf6]).is_ok());
    }

    /// The most rows that a DQL query publishes, twice in one event.
    #[test]
    fn two_wide_tables_fit_an_answer() {
        let row = |r: u32| {
            let cell = |c: u32| (format!("column{c:02}"), Value::Str(format!("{r}/{c}")));
            Value::Map((0..12).map(cell).collect())
        };
        let table = to_vec(&Value::Array((0..5_000).map(row).collect())).unwrap();
        let mut b = DecodeBudget::answer();
        b.decode::<Value>(&table).unwrap();
        b.decode::<Value>(&table).unwrap();
    }

    #[test]
    fn a_count_that_is_not_true_takes_nothing() {
        for head in [0x9b, 0xbb] {
            let mut b = vec![head];
            b.extend((1u64 << 40).to_be_bytes());
            let e = DecodeBudget::answer().decode::<Value>(&b).unwrap_err();
            assert!(matches!(e, CodecError::Decode(_)), "{e}");
        }
    }

    struct Rng(u64);

    impl Rng {
        fn below(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            ((self.0 >> 11) % n as u64) as usize
        }
    }

    /// One CBOR item of any kind, also of those that the encoder does not write.
    fn any(r: &mut Rng, depth: usize, out: &mut Vec<u8>) {
        let n = r.below(5) as u8;
        match r.below(if depth == 0 { 8 } else { 13 }) {
            0 => out.push(n),
            1 => out.push(0x20 + n),
            2 => out.push(0xf4 + n % 4),
            3 => out.extend([0xf9, 0x3e, n]),
            4 => out.extend([0x18, 0x20 + n]),
            5 | 6 => {
                out.push(0x60 + n);
                out.extend(b"abcde".iter().cycle().skip(r.below(5)).take(n.into()));
            }
            7 => {
                // in parts
                out.extend([
                    0x7f, 0x61, b'p', 0x62, b'q', b'r', 0xff, 0x5f, 0x41, 7, 0xff,
                ]);
                out.truncate(out.len() - if r.below(2) == 0 { 4 } else { 0 });
            }
            8 | 9 => {
                out.push(0x80 + n);
                (0..n).for_each(|_| any(r, depth - 1, out));
            }
            10 => {
                out.push(0x9f);
                (0..n).for_each(|_| any(r, depth - 1, out));
                out.push(0xff);
            }
            11 => {
                out.push(0xa0 + n);
                for _ in 0..n {
                    // text and number keys, some twice
                    match r.below(2) {
                        0 => out.extend([0x61, b'a' + r.below(6) as u8]),
                        _ => out.push(r.below(18) as u8),
                    }
                    any(r, depth - 1, out);
                }
            }
            _ => {
                out.push(0xc1);
                any(r, depth - 1, out);
            }
        }
    }

    fn agree<T>(input: &[u8], budget: &DecodeBudget) -> bool
    where
        T: for<'b> Decode<'b, ()> + for<'b> Decode<'b, DecodeBudget> + minicbor::Encode<()>,
    {
        let free = from_slice::<T>(input);
        match (budget.clone().decode::<T>(input), free) {
            // by their bytes: a NaN is not equal to itself
            (Ok(a), Ok(b)) => assert_eq!(to_vec(&a).unwrap(), to_vec(&b).unwrap()),
            (Err(CodecError::Budget(_)), _) => {}
            (Err(_), Err(_)) => return false,
            // minicbor skips over it
            (Err(CodecError::Decode(e)), Ok(_)) if e.ends_with(STRAY_BREAK) => return false,
            (a, b) => panic!("{input:02x?}: {:?}, {:?}", a.err(), b.err()),
        }
        true
    }

    /// minicbor ends the skipped item one byte before its end here: what the walk charged and
    /// what the decoder reads would be two different things.
    #[test]
    fn a_break_in_the_place_of_an_item_is_refused() {
        let mut d = Decoder::new(&[0x9f, 0x82, 0x01, 0xff, 0xff]);
        d.skip().unwrap();
        assert_eq!(d.position(), 4);
        // under a key that no `NodeMeta` has
        for item in [
            &[0x9f, 0x82, 0x01, 0xff, 0xff][..],
            &[0x82, 0x01, 0xff],
            &[0xa1, 0x01, 0xff],
            &[0xff],
        ] {
            let b = [&[0xa1, 0x18, 99][..], item].concat();
            let e = DecodeBudget::answer().decode::<NodeMeta>(&b).unwrap_err();
            assert!(
                matches!(&e, CodecError::Decode(e) if e.ends_with(STRAY_BREAK)),
                "{e}"
            );
            for budget in [DecodeBudget::answer(), DecodeBudget::new(900, 12, 3)] {
                agree::<NodeMeta>(&b, &budget);
                agree::<Sample>(&b, &budget);
                agree::<MetaPatch>(&b, &budget);
            }
        }
    }

    /// What the budget admits reads as without one, and what it refuses for another reason than
    /// itself is refused without it, but for a break that minicbor skips over.
    #[test]
    fn with_and_without_a_budget_the_same_is_read() {
        let mut r = Rng(0x9e37_79b9_7f4a_7c15);
        let budgets = [DecodeBudget::answer(), DecodeBudget::new(900, 12, 3)];
        let mut read = [0usize; 6];
        for round in 0..60_000 {
            let mut b = Vec::new();
            match round % 4 {
                // a sample, a row and a meta come from chance alone too rarely
                0 => {
                    b.extend([0xa3, 0]);
                    any(&mut r, 4, &mut b);
                    b.extend([1, r.below(3) as u8, 2, 9]);
                }
                1 => {
                    b.extend([0x83, 7]);
                    any(&mut r, 4, &mut b);
                    b.push(r.below(3) as u8);
                }
                2 => {
                    b.extend([0xa3, 1, 1, [6, 7, 40][r.below(3)], 0xa1, 0x61, b'k']);
                    any(&mut r, 3, &mut b);
                    b.extend([8, 0xa1, 0x61, b'x', 0xa1, 0x66]);
                    b.extend(b"params");
                    b.extend([0xa1, 0x61, b'y', 0xa1, 0x67]);
                    b.extend(b"default");
                    any(&mut r, 3, &mut b);
                }
                _ => any(&mut r, 5, &mut b),
            }
            // some are cut, some have a byte changed, some have one more
            match r.below(6) {
                0 => b.truncate(r.below(b.len() + 1)),
                1 => {
                    let at = r.below(b.len());
                    b[at] = r.below(256) as u8;
                }
                2 => b.push(r.below(256) as u8),
                _ => {}
            }
            for budget in &budgets {
                read[0] += usize::from(agree::<Value>(&b, budget));
                read[1] += usize::from(agree::<Sample>(&b, budget));
                read[2] += usize::from(agree::<HistRow>(&b, budget));
                read[3] += usize::from(agree::<NodeMeta>(&b, budget));
                read[4] += usize::from(agree::<SetRequest>(&b, budget));
                read[5] += usize::from(agree::<MetaPatch>(&b, budget));
            }
        }
        // the test is about nothing if chance makes no input that is read
        assert!(read[..5].iter().all(|n| *n > 5_000), "{read:?}");
    }
}
