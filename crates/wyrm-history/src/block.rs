//! The column block of ADR 0053: all samples of one series in one 15-minute
//! span, stored as columns (times, qualities, values) with a header that
//! carries the span's aggregates.
//!
//! Layout: `[format u8 = 1][head length LEB128][head CBOR][times][quality
//! runs][values]`.
//! - times: delta-of-delta, zigzag LEB128, after `t_first` (in the head);
//! - quality runs: `(code u8, length LEB128)` until the count is reached;
//! - values by the block's [`Kind`]: `Float` = XOR with the previous value,
//!   zero bytes trimmed (control byte `0` = same, else bit 7 set, 3 bits of
//!   leading and 4 bits of trailing zero bytes); `Int` = delta, zigzag LEB128; `Bool` = a bit set;
//!   `Cbor` = each value's canonical CBOR back to back.
//!
//! A block decodes to what the row store returns for the same samples: a
//! value goes through its CBOR form first (`Int(5)` reads back as
//! `UInt(5)`, a NaN as the codec's NaN). Reading never panics: every read is
//! bounds-checked and a bad block is an error.

use crate::rollup::Acc;
use crate::store::Row;
use minicbor::{Decode, Decoder, Encode, Encoder};
use wyrm_core::{codec, Quality, Value};

/// The length of a span in microseconds: 15 minutes of UTC time.
pub const SPAN_US: u64 = 15 * 60 * 1_000_000;

const FORMAT: u8 = 1;

/// The start of the span that holds `t`.
pub fn span_start(t: u64) -> u64 {
    t - t % SPAN_US
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum BlockError {
    #[error("corrupt block: {0}")]
    Corrupt(&'static str),
    #[error("rows cannot make a block: {0}")]
    Input(&'static str),
}

/// How the value column is stored. A disk-format code of this crate (not a
/// wire code): one kind per block, `Cbor` when the values do not share one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Float,
    Int,
    Bool,
    Cbor,
}

impl Kind {
    fn code(self) -> u8 {
        match self {
            Kind::Float => 0,
            Kind::Int => 1,
            Kind::Bool => 2,
            Kind::Cbor => 3,
        }
    }

    fn from_code(code: u8) -> Option<Kind> {
        match code {
            0 => Some(Kind::Float),
            1 => Some(Kind::Int),
            2 => Some(Kind::Bool),
            3 => Some(Kind::Cbor),
            _ => None,
        }
    }
}

impl<C> Encode<C> for Kind {
    fn encode<W: minicbor::encode::Write>(
        &self,
        e: &mut Encoder<W>,
        _ctx: &mut C,
    ) -> Result<(), minicbor::encode::Error<W::Error>> {
        e.u8(self.code())?;
        Ok(())
    }
}

impl<'b, C> Decode<'b, C> for Kind {
    fn decode(d: &mut Decoder<'b>, _ctx: &mut C) -> Result<Self, minicbor::decode::Error> {
        Kind::from_code(d.u8()?)
            .ok_or_else(|| minicbor::decode::Error::message("unknown block kind"))
    }
}

/// What a block says about itself without its columns.
#[derive(Debug, Clone, PartialEq, Encode, Decode)]
#[cbor(array)]
pub struct Head {
    #[n(0)]
    pub n: u32,
    #[n(1)]
    pub t_first: u64,
    #[n(2)]
    pub t_last: u64,
    #[n(3)]
    pub kind: Kind,
    /// The accumulator after adding every non-`bad` sample in time order
    /// from empty: one span.
    #[n(4)]
    pub acc: Acc,
}

// ------------------------------------------------------------- helpers

pub(crate) fn put_varint(out: &mut Vec<u8>, mut x: u64) {
    while x >= 0x80 {
        out.push(x.to_le_bytes()[0] | 0x80);
        x >>= 7;
    }
    out.push(x.to_le_bytes()[0]);
}

pub(crate) fn zz(x: i64) -> u64 {
    u64::from_le_bytes(((x << 1) ^ (x >> 63)).to_le_bytes())
}

pub(crate) fn unzz(x: u64) -> i64 {
    i64::from_le_bytes((x >> 1).to_le_bytes()) ^ -i64::from(x & 1 == 1)
}

/// A bounds-checked cursor over the bytes of a block.
pub(crate) struct Reader<'a> {
    pub(crate) b: &'a [u8],
    pub(crate) p: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn rest(&self) -> &'a [u8] {
        self.b.get(self.p..).unwrap_or_default()
    }

    pub(crate) fn byte(&mut self) -> Result<u8, BlockError> {
        let b = *self
            .b
            .get(self.p)
            .ok_or(BlockError::Corrupt("block ends early"))?;
        self.p += 1;
        Ok(b)
    }

    pub(crate) fn take(&mut self, len: usize) -> Result<&'a [u8], BlockError> {
        let end = self
            .p
            .checked_add(len)
            .ok_or(BlockError::Corrupt("length overflow"))?;
        let s = self
            .b
            .get(self.p..end)
            .ok_or(BlockError::Corrupt("block ends early"))?;
        self.p = end;
        Ok(s)
    }

    pub(crate) fn varint(&mut self) -> Result<u64, BlockError> {
        let (mut x, mut shift) = (0u64, 0u32);
        loop {
            let byte = self.byte()?;
            let low = u64::from(byte & 0x7f);
            // The tenth byte may only carry the top bit.
            if shift == 63 && low > 1 {
                return Err(BlockError::Corrupt("varint too long"));
            }
            x |= low << shift;
            if byte < 0x80 {
                return Ok(x);
            }
            shift += 7;
            if shift > 63 {
                return Err(BlockError::Corrupt("varint too long"));
            }
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.p >= self.b.len()
    }
}

fn int_of(v: &Value) -> Option<i64> {
    match v {
        Value::Int(i) => Some(*i),
        Value::UInt(u) => i64::try_from(*u).ok(),
        _ => None,
    }
}

fn kind_of(rows: &[Row]) -> Kind {
    if rows.iter().all(|r| matches!(r.v, Value::Float(_))) {
        Kind::Float
    } else if rows.iter().all(|r| int_of(&r.v).is_some()) {
        Kind::Int
    } else if rows.iter().all(|r| matches!(r.v, Value::Bool(_))) {
        Kind::Bool
    } else {
        Kind::Cbor
    }
}

/// The value as the row store would return it: through its CBOR form.
fn reference(v: &Value) -> Result<Value, BlockError> {
    codec::from_slice(&codec::value_to_vec(v))
        .map_err(|_e| BlockError::Input("a value does not survive its CBOR form"))
}

/// `reference`, with a shortcut for the values that read back as they are.
fn normalize(kind: Kind, v: &Value) -> Result<Value, BlockError> {
    match (kind, v) {
        (Kind::Float, Value::Float(f)) if f.is_finite() => Ok(v.clone()),
        (Kind::Int, Value::Int(i)) => Ok(match u64::try_from(*i) {
            Ok(u) => Value::UInt(u),
            Err(_) => Value::Int(*i),
        }),
        (Kind::Int, Value::UInt(_)) | (Kind::Bool, Value::Bool(_)) => Ok(v.clone()),
        _ => reference(v),
    }
}

// -------------------------------------------------------------- encode

/// Encode `rows` (time order, distinct `t`, all in one span, not empty) into
/// a block and its head.
pub fn encode(rows: &[Row]) -> Result<(Vec<u8>, Head), BlockError> {
    let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
        return Err(BlockError::Input("no rows"));
    };
    let n = u32::try_from(rows.len()).map_err(|_e| BlockError::Input("too many rows"))?;
    let span = span_start(first.t);
    let mut prev_t = first.t;
    for r in rows.iter().skip(1) {
        if r.t <= prev_t {
            return Err(BlockError::Input("times are not strictly increasing"));
        }
        prev_t = r.t;
    }
    if span_start(last.t) != span {
        return Err(BlockError::Input("rows are not in one span"));
    }

    let kind = kind_of(rows);
    let vals = rows
        .iter()
        .map(|r| normalize(kind, &r.v))
        .collect::<Result<Vec<Value>, BlockError>>()?;
    let mut acc = Acc::default();
    for (r, v) in rows.iter().zip(&vals) {
        if r.q != Quality::Bad {
            acc.add(v, r.t);
        }
    }
    let head = Head {
        n,
        t_first: first.t,
        t_last: last.t,
        kind,
        acc,
    };
    let head_bytes = encode_head(&head)?;

    let mut out = Vec::with_capacity(head_bytes.len() + rows.len() * 4 + 16);
    out.push(FORMAT);
    put_varint(
        &mut out,
        u64::try_from(head_bytes.len()).map_err(|_e| BlockError::Input("head too long"))?,
    );
    out.extend_from_slice(&head_bytes);
    put_times(&mut out, rows)?;
    put_qualities(&mut out, rows)?;
    match kind {
        Kind::Float => put_floats(&mut out, &vals)?,
        Kind::Int => put_ints(&mut out, &vals)?,
        Kind::Bool => put_bools(&mut out, &vals)?,
        Kind::Cbor => {
            for v in &vals {
                out.extend_from_slice(&codec::value_to_vec(v));
            }
        }
    }
    Ok((out, head))
}

fn put_times(out: &mut Vec<u8>, rows: &[Row]) -> Result<(), BlockError> {
    let (mut prev, mut prev_d) = (rows.first().map_or(0, |r| r.t), 0i64);
    for r in rows.iter().skip(1) {
        let d = i64::try_from(r.t - prev).map_err(|_e| BlockError::Input("span too long"))?;
        put_varint(out, zz(d - prev_d));
        prev = r.t;
        prev_d = d;
    }
    Ok(())
}

fn put_qualities(out: &mut Vec<u8>, rows: &[Row]) -> Result<(), BlockError> {
    let mut rest = rows;
    while let Some(first) = rest.first() {
        let run = rest.iter().take_while(|r| r.q == first.q).count();
        out.push(first.q.code());
        put_varint(
            out,
            u64::try_from(run).map_err(|_e| BlockError::Input("quality run"))?,
        );
        rest = rest.get(run..).unwrap_or_default();
    }
    Ok(())
}

fn put_floats(out: &mut Vec<u8>, vals: &[Value]) -> Result<(), BlockError> {
    let mut prev = 0u64;
    for (i, v) in vals.iter().enumerate() {
        let bits = match v {
            Value::Float(f) => f.to_bits(),
            _ => return Err(BlockError::Input("a value does not fit its kind")),
        };
        if i == 0 {
            out.extend_from_slice(&bits.to_le_bytes());
        } else {
            let x = bits ^ prev;
            if x == 0 {
                out.push(0);
            } else {
                // x != 0: both counts are at most 7.
                let lz = u8::try_from(x.leading_zeros() / 8)
                    .map_err(|_e| BlockError::Input("float bits"))?;
                let tz = u8::try_from(x.trailing_zeros() / 8)
                    .map_err(|_e| BlockError::Input("float bits"))?;
                // Bit 7 marks "not equal", so a control byte is 0 only for x == 0.
                out.push(0x80 | (lz << 4) | tz);
                let len = usize::from(8 - lz - tz);
                let le = (x >> (u32::from(tz) * 8)).to_le_bytes();
                out.extend(le.iter().take(len));
            }
        }
        prev = bits;
    }
    Ok(())
}

fn put_ints(out: &mut Vec<u8>, vals: &[Value]) -> Result<(), BlockError> {
    let mut prev = 0i64;
    for v in vals {
        let i = int_of(v).ok_or(BlockError::Input("a value does not fit its kind"))?;
        put_varint(out, zz(i.wrapping_sub(prev)));
        prev = i;
    }
    Ok(())
}

fn put_bools(out: &mut Vec<u8>, vals: &[Value]) -> Result<(), BlockError> {
    for chunk in vals.chunks(8) {
        let mut byte = 0u8;
        for (j, v) in chunk.iter().enumerate() {
            match v {
                Value::Bool(true) => byte |= 1 << j,
                Value::Bool(false) => {}
                _ => return Err(BlockError::Input("a value does not fit its kind")),
            }
        }
        out.push(byte);
    }
    Ok(())
}

/// The head as canonical CBOR (an array).
pub fn encode_head(h: &Head) -> Result<Vec<u8>, BlockError> {
    codec::to_vec(h).map_err(|_e| BlockError::Input("head does not encode"))
}

/// The head of `bytes` (exactly the CBOR of [`encode_head`]).
pub fn decode_head(bytes: &[u8]) -> Result<Head, BlockError> {
    let mut d = Decoder::new(bytes);
    let h = Head::decode(&mut d, &mut ()).map_err(|_e| BlockError::Corrupt("bad head"))?;
    if d.position() != bytes.len() {
        return Err(BlockError::Corrupt("bytes after the head"));
    }
    Ok(h)
}

// -------------------------------------------------------------- decode

/// Decode a whole block into `out` (cleared first).
pub fn decode(bytes: &[u8], out: &mut Vec<Row>) -> Result<(), BlockError> {
    out.clear();
    let mut r = Reader { b: bytes, p: 0 };
    if r.byte()? != FORMAT {
        return Err(BlockError::Corrupt("unknown block format"));
    }
    let head_len = usize::try_from(r.varint()?).map_err(|_e| BlockError::Corrupt("head length"))?;
    let head = decode_head(r.take(head_len)?)?;
    let n = usize::try_from(head.n).map_err(|_e| BlockError::Corrupt("count"))?;
    if n == 0 {
        return Err(BlockError::Corrupt("a block without rows"));
    }
    // Every row after the first has a byte in the time column.
    if n - 1 > r.rest().len() {
        return Err(BlockError::Corrupt("count exceeds the block"));
    }
    out.reserve(n);
    out.push(Row {
        t: head.t_first,
        v: Value::Null,
        q: Quality::Good,
    });
    let (mut t, mut d) = (head.t_first, 0i64);
    for _ in 1..n {
        d = d
            .checked_add(unzz(r.varint()?))
            .ok_or(BlockError::Corrupt("time step"))?;
        if d <= 0 {
            return Err(BlockError::Corrupt("times do not increase"));
        }
        t = t
            .checked_add_signed(d)
            .ok_or(BlockError::Corrupt("time overflow"))?;
        out.push(Row {
            t,
            v: Value::Null,
            q: Quality::Good,
        });
    }
    if t != head.t_last {
        return Err(BlockError::Corrupt("last time differs from the head"));
    }
    get_qualities(&mut r, out)?;
    match head.kind {
        Kind::Float => get_floats(&mut r, out)?,
        Kind::Int => get_ints(&mut r, out)?,
        Kind::Bool => get_bools(&mut r, out)?,
        Kind::Cbor => get_cbor(&mut r, out)?,
    }
    if !r.is_empty() {
        return Err(BlockError::Corrupt("bytes after the values"));
    }
    Ok(())
}

fn get_qualities(r: &mut Reader<'_>, out: &mut [Row]) -> Result<(), BlockError> {
    let n = out.len();
    let mut at = 0usize;
    while at < n {
        let q = Quality::try_from(r.byte()?).map_err(|_e| BlockError::Corrupt("quality code"))?;
        let run = usize::try_from(r.varint()?).map_err(|_e| BlockError::Corrupt("quality run"))?;
        if run == 0 || run > n - at {
            return Err(BlockError::Corrupt("quality run length"));
        }
        for row in out.iter_mut().skip(at).take(run) {
            row.q = q;
        }
        at += run;
    }
    Ok(())
}

fn get_floats(r: &mut Reader<'_>, out: &mut [Row]) -> Result<(), BlockError> {
    let mut bits = 0u64;
    for (i, row) in out.iter_mut().enumerate() {
        if i == 0 {
            let first: [u8; 8] = r
                .take(8)?
                .try_into()
                .map_err(|_e| BlockError::Corrupt("first float"))?;
            bits = u64::from_le_bytes(first);
        } else {
            let c = r.byte()?;
            if c != 0 {
                let (lz, tz) = ((c >> 4) & 0x07, c & 0x0f);
                if c & 0x80 == 0 || lz + tz > 7 {
                    return Err(BlockError::Corrupt("float control byte"));
                }
                let len = usize::from(8 - lz - tz);
                let mut le = [0u8; 8];
                for (dst, src) in le.iter_mut().zip(r.take(len)?) {
                    *dst = *src;
                }
                bits ^= u64::from_le_bytes(le) << (u32::from(tz) * 8);
            }
        }
        row.v = Value::Float(f64::from_bits(bits));
    }
    Ok(())
}

fn get_ints(r: &mut Reader<'_>, out: &mut [Row]) -> Result<(), BlockError> {
    let mut prev = 0i64;
    for row in out.iter_mut() {
        prev = prev.wrapping_add(unzz(r.varint()?));
        row.v = match u64::try_from(prev) {
            Ok(u) => Value::UInt(u),
            Err(_) => Value::Int(prev),
        };
    }
    Ok(())
}

fn get_bools(r: &mut Reader<'_>, out: &mut [Row]) -> Result<(), BlockError> {
    let bytes = r.take(out.len().div_ceil(8))?;
    for (chunk, byte) in out.chunks_mut(8).zip(bytes) {
        for (j, row) in chunk.iter_mut().enumerate() {
            row.v = Value::Bool(byte >> j & 1 == 1);
        }
    }
    Ok(())
}

fn get_cbor(r: &mut Reader<'_>, out: &mut [Row]) -> Result<(), BlockError> {
    let mut d = Decoder::new(r.rest());
    for row in out.iter_mut() {
        row.v = Value::decode(&mut d, &mut ()).map_err(|_e| BlockError::Corrupt("value"))?;
    }
    r.take(d.position())?;
    Ok(())
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "test code: a failed step fails the test"
)]
pub(crate) mod tests {
    use super::*;
    use std::collections::BTreeMap;

    pub(crate) const BASE: u64 = 20_400 * 86_400 * 1_000_000;

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            x
        }
    }

    fn quality(i: usize) -> Quality {
        match (i / 7) % 5 {
            3 => Quality::Uncertain,
            4 => Quality::Bad,
            _ => Quality::Good,
        }
    }

    pub(crate) fn rows_of(vals: Vec<Value>) -> Vec<Row> {
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        vals.into_iter()
            .enumerate()
            .map(|(i, v)| Row {
                t: BASE + i as u64 * 1_000_000 + rng.next() % 5000,
                v,
                q: quality(i),
            })
            .collect()
    }

    fn sensor(i: usize, rng: &mut Rng) -> f64 {
        let phase = (i % 86_400) as f64 / 86_400.0 * std::f64::consts::TAU;
        let noise = (rng.next() >> 11) as f64 / (1u64 << 53) as f64 - 0.5;
        ((23.0 + 5.0 * phase.sin() + noise * 0.4) * 100.0).round() / 100.0
    }

    pub(crate) fn sets() -> Vec<(&'static str, Vec<Value>)> {
        let mut rng = Rng(7);
        let mut floats: Vec<Value> = (0..60).map(|i| Value::Float(sensor(i, &mut rng))).collect();
        floats[3] = Value::Float(-0.0);
        floats[10] = Value::Float(f64::NAN);
        floats[11] = Value::Float(f64::INFINITY);
        floats[12] = Value::Float(f64::NEG_INFINITY);
        floats[20] = Value::Float(1e300);
        let mut map = BTreeMap::new();
        map.insert("a".to_owned(), Value::Int(-3));
        map.insert("b".to_owned(), Value::Array(vec![Value::Float(0.5)]));
        vec![
            ("floats", floats),
            (
                "ints",
                [-5i64, 0, 7, i64::MIN, 3, i64::MAX, 3]
                    .into_iter()
                    .map(Value::Int)
                    .collect(),
            ),
            (
                "uint max",
                vec![Value::UInt(u64::MAX), Value::UInt(1), Value::Int(-1)],
            ),
            ("bools", (0..21).map(|i| Value::Bool(i % 3 == 0)).collect()),
            (
                "str",
                vec![Value::Str("a".into()), Value::Str(String::new())],
            ),
            (
                "bytes",
                vec![Value::Bytes(vec![1, 2, 3]), Value::Bytes(vec![])],
            ),
            (
                "array",
                vec![
                    Value::Array(vec![Value::Int(1), Value::Null]),
                    Value::Array(vec![]),
                ],
            ),
            ("map", vec![Value::Map(map), Value::Map(BTreeMap::new())]),
            ("null", vec![Value::Null, Value::Null, Value::Null]),
            (
                "mixed",
                vec![
                    Value::Float(1.5),
                    Value::Str("x".into()),
                    Value::Bool(true),
                    Value::Int(-2),
                ],
            ),
            ("single", vec![Value::Float(2.5)]),
        ]
    }

    fn reference_of(v: &Value) -> Value {
        codec::from_slice(&codec::value_to_vec(v)).unwrap()
    }

    fn acc_bytes(a: &Acc) -> Vec<u8> {
        minicbor::to_vec(a).unwrap()
    }

    #[test]
    fn every_kind_round_trips_like_cbor() {
        for (name, vals) in sets() {
            let rows = rows_of(vals);
            let (bytes, head) = encode(&rows).unwrap();
            let mut out = vec![Row {
                t: 1,
                v: Value::Null,
                q: Quality::Bad,
            }];
            decode(&bytes, &mut out).unwrap();
            let want: Vec<Row> = rows
                .iter()
                .map(|r| Row {
                    t: r.t,
                    v: reference_of(&r.v),
                    q: r.q,
                })
                .collect();
            assert_eq!(format!("{out:?}"), format!("{want:?}"), "set {name}");
            assert_eq!(head.n as usize, rows.len(), "set {name}");
        }
    }

    #[test]
    fn kind_is_chosen_per_block() {
        let kind = |vals: Vec<Value>| encode(&rows_of(vals)).unwrap().1.kind;
        assert_eq!(
            kind(vec![Value::Float(1.0), Value::Float(2.0)]),
            Kind::Float
        );
        assert_eq!(
            kind(vec![Value::Int(-1), Value::UInt(5), Value::Int(3)]),
            Kind::Int
        );
        assert_eq!(
            kind(vec![Value::Int(-1), Value::UInt(u64::MAX)]),
            Kind::Cbor
        );
        assert_eq!(
            kind(vec![Value::Bool(true), Value::Bool(false)]),
            Kind::Bool
        );
        assert_eq!(kind(vec![Value::Float(1.0), Value::Bool(true)]), Kind::Cbor);
        assert_eq!(kind(vec![Value::Float(1.0), Value::Int(1)]), Kind::Cbor);
    }

    #[test]
    fn head_matches_folder() {
        for (name, vals) in sets() {
            let rows = rows_of(vals);
            let (bytes, head) = encode(&rows).unwrap();
            let mut out = Vec::new();
            decode(&bytes, &mut out).unwrap();
            let mut acc = Acc::default();
            for r in out.iter().filter(|r| r.q != Quality::Bad) {
                acc.add(&r.v, r.t);
            }
            assert_eq!(acc_bytes(&head.acc), acc_bytes(&acc), "set {name}");
            assert_eq!(head.t_first, rows[0].t, "set {name}");
            assert_eq!(head.t_last, rows[rows.len() - 1].t, "set {name}");
            let back = decode_head(&encode_head(&head).unwrap()).unwrap();
            assert_eq!(acc_bytes(&back.acc), acc_bytes(&head.acc), "set {name}");
            assert_eq!(
                (back.n, back.t_first, back.t_last, back.kind),
                (head.n, head.t_first, head.t_last, head.kind),
                "set {name}"
            );
        }
    }

    #[test]
    fn some_null_survives_the_head() {
        let acc = {
            let mut a = Acc::default();
            a.add(&Value::Null, BASE);
            a
        };
        let back: Acc = minicbor::decode(&acc_bytes(&acc)).unwrap();
        assert_eq!(back, acc);
    }

    #[test]
    fn a_float_block_is_small() {
        let mut rng = Rng(11);
        let vals: Vec<Value> = (0..900)
            .map(|i| Value::Float(sensor(i, &mut rng)))
            .collect();
        let mut rows = rows_of(vals);
        for r in &mut rows {
            r.q = Quality::Good;
        }
        let len = encode(&rows).unwrap().0.len();
        assert!(len / 900 <= 10, "{len} bytes for 900 rows");
    }

    #[test]
    fn corrupt_bytes_are_an_error_not_a_panic() {
        for (name, vals) in sets() {
            let (bytes, head) = encode(&rows_of(vals)).unwrap();
            let mut out = Vec::new();
            for len in 0..bytes.len() {
                assert!(decode(&bytes[..len], &mut out).is_err(), "{name}: {len}");
            }
            // Flip the kind byte to a code that is no kind.
            let hb = encode_head(&head).unwrap();
            let start = 1 + {
                let mut r = Reader { b: &bytes, p: 1 };
                r.varint().unwrap();
                r.p - 1
            };
            let mut d = Decoder::new(&hb);
            d.array().unwrap();
            d.u32().unwrap();
            d.u64().unwrap();
            d.u64().unwrap();
            let at = start + d.position();
            let mut bad = bytes.clone();
            bad[at] = 0x09;
            assert!(decode(&bad, &mut out).is_err(), "{name}: kind");
            // Any other single flipped byte must not panic.
            for i in 0..bytes.len() {
                let mut b = bytes.clone();
                b[i] ^= 0xff;
                let _ = decode(&b, &mut out);
            }
        }
    }

    #[test]
    fn bad_input_is_refused() {
        let row = |t: u64| Row {
            t,
            v: Value::Float(1.0),
            q: Quality::Good,
        };
        assert!(encode(&[]).is_err());
        assert!(encode(&[row(BASE + 2), row(BASE + 1)]).is_err());
        assert!(encode(&[row(BASE + 1), row(BASE + 1)]).is_err());
        assert!(encode(&[row(BASE + 1), row(BASE + SPAN_US)]).is_err());
        assert_eq!(span_start(BASE + 5), BASE);
    }
}
