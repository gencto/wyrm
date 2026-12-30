//! History queries: raw rows, or one value per interval (DSA `Get History`
//! Interval and Rollup; spec 01 `agg` and `window`).

use crate::store::Row;
use minicbor::{decode, encode, Decode, Decoder, Encode, Encoder};
use wyrm_core::{Quality, Value};

/// How the samples of one interval become one value: one type with the
/// selector parser (spec 01 `agg`).
pub use wyrm_core::history::Rollup;

fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        v => v.as_f64(),
    }
}

fn truthy(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        v => v.as_f64().map(|f| f != 0.0),
    }
}

/// The samples of one interval, folded as they arrive. A block header keeps
/// one for its span (ADR 0053), so it has a CBOR form: an array of its
/// fields in order.
#[derive(Debug, Clone, Default, PartialEq, Encode, Decode)]
#[cbor(array)]
pub struct Acc {
    #[cbor(n(0), with = "opt_value")]
    first: Option<Value>,
    #[cbor(n(1), with = "opt_value")]
    last: Option<Value>,
    #[cbor(n(2), with = "opt_float")]
    first_n: Option<f64>,
    #[cbor(n(3), with = "opt_float")]
    last_n: Option<f64>,
    #[cbor(n(4), with = "opt_float")]
    min: Option<f64>,
    #[cbor(n(5), with = "opt_float")]
    max: Option<f64>,
    /// Sum of the closed spans, in time order (ADR 0053, one order of
    /// addition).
    #[cbor(n(6), with = "float")]
    sum: f64,
    #[n(7)]
    nums: u64,
    #[n(8)]
    count: u64,
    #[n(9)]
    and: Option<bool>,
    #[n(10)]
    or: Option<bool>,
    /// The span (`block::span_start`) the samples of `span_sum` lie in.
    #[n(11)]
    span: Option<u64>,
    /// Sum of the open span so far; it joins `sum` when the span changes.
    #[cbor(n(12), with = "float")]
    span_sum: f64,
}

/// `Option<Value>` as an array of none or one item: `Some(Null)` must not
/// read back as `None`, which is what CBOR `null` would do.
mod opt_value {
    use super::*;

    pub fn encode<C, W: encode::Write>(
        v: &Option<Value>,
        e: &mut Encoder<W>,
        ctx: &mut C,
    ) -> Result<(), encode::Error<W::Error>> {
        match v {
            Some(x) => {
                e.array(1)?;
                x.encode(e, ctx)?;
            }
            None => {
                e.array(0)?;
            }
        }
        Ok(())
    }

    pub fn decode<C>(d: &mut Decoder<'_>, _ctx: &mut C) -> Result<Option<Value>, decode::Error> {
        match d.array()? {
            Some(0) => Ok(None),
            Some(1) => Value::decode(d, &mut ()).map(Some),
            _ => Err(decode::Error::message("an optional value has 0 or 1 items")),
        }
    }
}

/// `f64` in the workspace's shortest lossless form (`codec::encode_float`).
mod float {
    use super::*;

    pub fn encode<C, W: encode::Write>(
        v: &f64,
        e: &mut Encoder<W>,
        _ctx: &mut C,
    ) -> Result<(), encode::Error<W::Error>> {
        wyrm_core::codec::encode_float(e, *v)
    }

    pub fn decode<C>(d: &mut Decoder<'_>, _ctx: &mut C) -> Result<f64, decode::Error> {
        d.f64()
    }
}

/// `Option<f64>`: `null` or a shortest-form float.
mod opt_float {
    use super::*;

    pub fn encode<C, W: encode::Write>(
        v: &Option<f64>,
        e: &mut Encoder<W>,
        _ctx: &mut C,
    ) -> Result<(), encode::Error<W::Error>> {
        match v {
            Some(x) => wyrm_core::codec::encode_float(e, *x),
            None => e.null().map(|_| ()),
        }
    }

    pub fn decode<C>(d: &mut Decoder<'_>, _ctx: &mut C) -> Result<Option<f64>, decode::Error> {
        if d.datatype()? == minicbor::data::Type::Null {
            d.null()?;
            Ok(None)
        } else {
            d.f64().map(Some)
        }
    }
}

/// `f64::min` with one answer for `+0.0` and `-0.0`: std returns either of
/// two equal inputs, so `(a min b) min c` and `a min (b min c)` could differ
/// in the sign of a zero. Here `-0.0` is the smaller zero. NaN keeps std's
/// behaviour (the other operand wins); the numeric path does not meet it.
fn min_of(a: f64, b: f64) -> f64 {
    if a == b {
        if a.is_sign_negative() {
            a
        } else {
            b
        }
    } else {
        a.min(b)
    }
}

/// `f64::max` with `+0.0` as the larger zero; see `min_of`.
fn max_of(a: f64, b: f64) -> f64 {
    if a == b {
        if a.is_sign_positive() {
            a
        } else {
            b
        }
    } else {
        a.max(b)
    }
}

impl Acc {
    /// Add the sample of time `t` (non-`bad`, in time order). Numbers are
    /// summed per span of `block::span_start`, then the span sums in order,
    /// so a header and a row scan give the same bits.
    pub(crate) fn add(&mut self, v: &Value, t: u64) {
        let span = crate::block::span_start(t);
        if self.span != Some(span) {
            self.close_span();
            self.span = Some(span);
        }
        self.count += 1;
        if self.first.is_none() {
            self.first = Some(v.clone());
        }
        self.last = Some(v.clone());
        if let Some(n) = number(v) {
            if self.first_n.is_none() {
                self.first_n = Some(n);
            }
            self.last_n = Some(n);
            self.min = Some(self.min.map_or(n, |m| min_of(m, n)));
            self.max = Some(self.max.map_or(n, |m| max_of(m, n)));
            self.span_sum += n;
            self.nums += 1;
        }
        if let Some(b) = truthy(v) {
            self.and = Some(self.and.unwrap_or(true) && b);
            self.or = Some(self.or.unwrap_or(false) || b);
        }
    }

    fn close_span(&mut self) {
        self.sum += self.span_sum;
        self.span_sum = 0.0;
    }

    fn total(&self) -> f64 {
        self.sum + self.span_sum
    }

    /// Fold in the accumulator of a whole span, as if its samples came next
    /// in time order: the open span closes, then the block's span sum joins
    /// as one closed partial. `block` is the accumulator of one block of one
    /// span (a block header's).
    pub(crate) fn merge_span(&mut self, block: &Acc) {
        if block.count == 0 {
            return;
        }
        self.close_span();
        self.span = None;
        self.sum += block.span_sum;
        self.count += block.count;
        self.nums += block.nums;
        if self.first.is_none() {
            self.first.clone_from(&block.first);
        }
        if block.last.is_some() {
            self.last.clone_from(&block.last);
        }
        if self.first_n.is_none() {
            self.first_n = block.first_n;
        }
        if block.last_n.is_some() {
            self.last_n = block.last_n;
        }
        self.min = match (self.min, block.min) {
            (Some(a), Some(b)) => Some(min_of(a, b)),
            (a, b) => a.or(b),
        };
        self.max = match (self.max, block.max) {
            (Some(a), Some(b)) => Some(max_of(a, b)),
            (a, b) => a.or(b),
        };
        if let Some(b) = block.and {
            self.and = Some(self.and.unwrap_or(true) && b);
        }
        if let Some(b) = block.or {
            self.or = Some(self.or.unwrap_or(false) || b);
        }
    }

    fn value(self, r: Rollup) -> Option<Value> {
        let f = |x: Option<f64>| x.map(Value::Float);
        match r {
            Rollup::None | Rollup::First => self.first,
            Rollup::Last => self.last,
            Rollup::Count => Some(Value::UInt(self.count)),
            Rollup::Sum => (self.nums > 0).then(|| Value::Float(self.total())),
            Rollup::Avg => (self.nums > 0).then(|| Value::Float(self.total() / self.nums as f64)),
            Rollup::Min => f(self.min),
            Rollup::Max => f(self.max),
            Rollup::Delta => f(self.last_n.zip(self.first_n).map(|(l, f)| l - f)),
            Rollup::And => self.and.map(Value::Bool),
            Rollup::Or => self.or.map(Value::Bool),
        }
    }
}

/// One output row: `(t, v, q)`; rolled-up rows carry the interval start
/// and `good`.
pub type Out = (u64, Value, Quality);

/// Fold rows (oldest first) into the answer of a query from `from`:
/// - no interval, no rollup: the rows themselves (bad ones too);
/// - an interval: one row per interval `[from + k·i, from + (k+1)·i)` that
///   has samples, by `rollup` (`none` = the first sample, as DSA);
/// - a rollup without an interval: one row for the whole range.
///
/// Rollups skip `bad` samples. At most `limit` rows.
pub struct Folder {
    from: u64,
    interval: Option<u64>,
    rollup: Rollup,
    limit: usize,
    window: Option<(u64, Acc)>,
    pub out: Vec<Out>,
}

impl Folder {
    pub fn new(from: u64, interval: Option<u64>, rollup: Rollup, limit: usize) -> Self {
        Self {
            from,
            interval,
            rollup,
            limit,
            window: None,
            out: Vec::new(),
        }
    }

    fn raw(&self) -> bool {
        self.interval.is_none() && self.rollup == Rollup::None
    }

    /// The start of the window that holds time `t` (`t >= from`).
    fn window_of(&self, t: u64) -> u64 {
        match self.interval {
            Some(i) => self.from + (t.saturating_sub(self.from) / i) * i,
            None => self.from,
        }
    }

    /// Whether [`push_head`](Self::push_head) may fold `head` for a range
    /// that ends at `to`: not raw, every sample of the block inside
    /// `[from, to]` and in one window. The caller still owes the other half
    /// of its precondition (no other row of the span reaches this folder).
    pub(crate) fn takes_head(&self, head: &crate::block::Head, to: u64) -> bool {
        !self.raw()
            && head.t_first >= self.from
            && head.t_last <= to
            && self.window_of(head.t_first) == self.window_of(head.t_last)
    }

    /// Add one row; `false` when the answer is full.
    pub fn push(&mut self, r: Row) -> bool {
        if self.raw() {
            self.out.push((r.t, r.v, r.q));
            return self.out.len() < self.limit;
        }
        if r.q == Quality::Bad {
            return true;
        }
        let start = self.window_of(r.t);
        if self.window.as_ref().is_some_and(|(s, _)| *s != start) {
            self.close();
            if self.out.len() >= self.limit {
                return false;
            }
        }
        self.window
            .get_or_insert_with(|| (start, Acc::default()))
            .1
            .add(&r.v, r.t);
        true
    }

    /// Fold a whole block from its header. The caller guarantees that:
    /// - every sample of the block lies in one window of this folder and
    ///   inside its range;
    /// - no other row of the block's span reaches this folder (the block
    ///   holds its whole span, so the span sum is one partial).
    ///
    /// The answer is then the one `push` gives for the block's rows. `false`
    /// when the answer is full. A header with no non-`bad` sample changes
    /// nothing, as its rows would. In raw mode (no interval, rollup `None`)
    /// the caller must push the rows: a header has none, so `push_head` does
    /// nothing there.
    pub fn push_head(&mut self, head: &crate::block::Head) -> bool {
        if self.raw() {
            return true;
        }
        if head.acc.count == 0 {
            return true;
        }
        let start = self.window_of(head.t_first);
        if self.window.as_ref().is_some_and(|(s, _)| *s != start) {
            self.close();
            if self.out.len() >= self.limit {
                return false;
            }
        }
        self.window
            .get_or_insert_with(|| (start, Acc::default()))
            .1
            .merge_span(&head.acc);
        true
    }

    fn close(&mut self) {
        if let Some((start, acc)) = self.window.take() {
            if let Some(v) = acc.value(self.rollup) {
                self.out.push((start, v, Quality::Good));
            }
        }
    }

    pub fn finish(mut self) -> Vec<Out> {
        if self.out.len() < self.limit {
            self.close();
        }
        self.out.truncate(self.limit);
        self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(vals: &[(u64, f64, Quality)]) -> Vec<Row> {
        vals.iter()
            .map(|(t, v, q)| Row {
                t: *t,
                v: Value::Float(*v),
                q: *q,
            })
            .collect()
    }

    fn fold(rs: &[Row], from: u64, i: Option<u64>, r: Rollup) -> Vec<(u64, Value)> {
        let mut f = Folder::new(from, i, r, 100);
        for row in rs {
            if !f.push(row.clone()) {
                break;
            }
        }
        f.finish().into_iter().map(|(t, v, _)| (t, v)).collect()
    }

    #[test]
    fn rollups_per_interval() {
        use Quality::*;
        let rs = rows(&[
            (10, 1.0, Good),
            (15, 3.0, Good),
            (18, 100.0, Bad),
            (25, 5.0, Uncertain),
            (47, 2.0, Good),
        ]);
        assert_eq!(
            fold(&rs, 10, None, Rollup::None).len(),
            5,
            "raw keeps bad rows"
        );
        let f = |t, v| (t, Value::Float(v));
        assert_eq!(
            fold(&rs, 10, Some(10), Rollup::Avg),
            [f(10, 2.0), f(20, 5.0), f(40, 2.0)]
        );
        assert_eq!(fold(&rs, 10, Some(10), Rollup::Max)[0], f(10, 3.0));
        assert_eq!(fold(&rs, 10, Some(10), Rollup::None)[0], f(10, 1.0));
        assert_eq!(fold(&rs, 10, Some(10), Rollup::Delta)[0], f(10, 2.0));
        assert_eq!(
            fold(&rs, 10, None, Rollup::Count),
            [(10, Value::UInt(4))],
            "bad skipped"
        );
        assert_eq!(fold(&rs, 10, None, Rollup::Sum), [f(10, 11.0)]);
        assert_eq!(fold(&rs, 10, None, Rollup::Last), [f(10, 2.0)]);
        assert_eq!(fold(&rs, 10, None, Rollup::And), [(10, Value::Bool(true))]);
        let mut capped = Folder::new(10, Some(10), Rollup::Avg, 2);
        for r in &rs {
            if !capped.push(r.clone()) {
                break;
            }
        }
        assert_eq!(capped.finish().len(), 2);
        assert_eq!(Rollup::parse("avg"), Some(Rollup::Avg));
        assert_eq!(Rollup::parse(""), Some(Rollup::None));
        assert_eq!(Rollup::parse("median"), None);
    }

    const SPAN: u64 = crate::block::SPAN_US;

    /// Sequential sum of the numbers, as one span's `Acc` does it.
    fn seq(xs: &[f64]) -> f64 {
        xs.iter().fold(0.0, |a, x| a + x)
    }

    #[test]
    fn sum_is_per_span_then_in_order() {
        let base = crate::block::tests::BASE;
        let spans: [&[f64]; 3] = [
            &[0.1, 0.2, 0.3, 1e16, 1.0],
            &[0.7, -1e16, 0.05],
            &[3.3, 0.1, 0.1],
        ];
        let mut rs = Vec::new();
        for (k, xs) in spans.iter().enumerate() {
            for (j, x) in xs.iter().enumerate() {
                rs.push(Row {
                    t: base + k as u64 * SPAN + j as u64 * 1000,
                    v: Value::Float(*x),
                    q: Quality::Good,
                });
            }
        }
        let want = ((seq(spans[0])) + seq(spans[1])) + seq(spans[2]);
        let flat = seq(&spans.concat());
        assert_ne!(
            want.to_bits(),
            flat.to_bits(),
            "data must tell the orders apart"
        );
        let mut f = Folder::new(base, None, Rollup::Sum, 10);
        for r in rs {
            assert!(f.push(r));
        }
        assert_eq!(f.finish(), [(base, Value::Float(want), Quality::Good)]);
    }

    /// Rows of the sets at three spacings, cut into blocks by span.
    fn blocks_of(name_vals: Vec<Value>, step: u64) -> Vec<(crate::block::Head, Vec<Row>)> {
        let mut rows = crate::block::tests::rows_of(name_vals);
        let base = crate::block::tests::BASE;
        for (i, r) in rows.iter_mut().enumerate() {
            r.t = base + 3_000_000 + i as u64 * step;
        }
        let mut out = Vec::new();
        let mut at = 0;
        while at < rows.len() {
            let span = crate::block::span_start(rows[at].t);
            let end = rows[at..]
                .iter()
                .position(|r| crate::block::span_start(r.t) != span)
                .map_or(rows.len(), |n| at + n);
            let (bytes, head) = crate::block::encode(&rows[at..end]).unwrap();
            let mut dec = Vec::new();
            crate::block::decode(&bytes, &mut dec).unwrap();
            out.push((head, dec));
            at = end;
        }
        out
    }

    #[test]
    fn push_head_equals_pushing_its_rows() {
        use Rollup::*;
        let base = crate::block::tests::BASE;
        let all = [First, Last, Count, Sum, Avg, Min, Max, Delta, And, Or, None];
        let mut heads_used = 0;
        // Zeros of both signs, across several spans: min and max must not
        // depend on the grouping.
        let zeros: Vec<Value> = (0..40)
            .map(|i| Value::Float(if (i * 7 + i / 3) % 3 == 0 { 0.0 } else { -0.0 }))
            .collect();
        let mut data = crate::block::tests::sets();
        data.push(("zeros", zeros));
        for (name, vals) in data {
            // Infinities are left out: inf - inf is NaN on both paths and
            // NaN != NaN, so no comparison could pass.
            let vals: Vec<Value> = vals
                .into_iter()
                .filter(|v| !matches!(v, Value::Float(f) if !f.is_finite()))
                .collect();
            for step in [5_000_000, 400_000_000, 2_000_000_000] {
                let blocks = blocks_of(vals.clone(), step);
                for (from, interval) in [
                    (base, Some(3600 * 1_000_000)),
                    (base + 17_000_000, Some(SPAN)),
                    (base + 5, Some(SPAN * 4)),
                    (base, Some(60 * 1_000_000)),
                    (base, Option::None),
                ] {
                    for r in all {
                        for limit in [1000, 2] {
                            let mut a = Folder::new(from, interval, r, limit);
                            let mut b = Folder::new(from, interval, r, limit);
                            let mut a_full = false;
                            for (head, rows) in &blocks {
                                let w = |t: u64| interval.map(|i| t.saturating_sub(from) / i);
                                let whole = w(head.t_first) == w(head.t_last)
                                    && head.t_first >= from
                                    && interval.is_some_and(|i| i >= SPAN || head.n == 1);
                                if !(interval.is_none() && r == None)
                                    && (whole || interval.is_none() && head.t_first >= from)
                                {
                                    heads_used += 1;
                                    if !a.push_head(head) {
                                        a_full = true;
                                    }
                                } else {
                                    for row in rows {
                                        if !a.push(row.clone()) {
                                            a_full = true;
                                            break;
                                        }
                                    }
                                }
                                if a_full {
                                    break;
                                }
                            }
                            let mut b_full = false;
                            for (_, rows) in &blocks {
                                for row in rows {
                                    if !b.push(row.clone()) {
                                        b_full = true;
                                        break;
                                    }
                                }
                                if b_full {
                                    break;
                                }
                            }
                            // Compare bits: `Value` equality reads -0.0 == 0.0.
                            let bits = |o: Vec<Out>| -> Vec<(u64, Vec<u8>, String)> {
                                o.into_iter()
                                    .map(|(t, v, q)| {
                                        (t, wyrm_core::codec::value_to_vec(&v), format!("{q:?}"))
                                    })
                                    .collect()
                            };
                            assert_eq!(
                                bits(a.finish()),
                                bits(b.finish()),
                                "set {name} step {step} from {from} interval {interval:?} {r:?} limit {limit}"
                            );
                        }
                    }
                }
            }
        }
        assert!(heads_used > 100, "the header path ran {heads_used} times");
    }

    #[test]
    fn an_all_bad_head_opens_no_window() {
        let base = crate::block::tests::BASE;
        let rs: Vec<Row> = (0..3)
            .map(|i| Row {
                t: base + i * 1000,
                v: Value::Float(1.0),
                q: Quality::Bad,
            })
            .collect();
        let (_, head) = crate::block::encode(&rs).unwrap();
        let mut f = Folder::new(base, Some(SPAN), Rollup::Sum, 10);
        assert!(f.push_head(&head));
        assert!(f.finish().is_empty());
        let mut raw = Folder::new(base, None, Rollup::None, 10);
        assert!(raw.push_head(&head));
        assert!(raw.finish().is_empty());
    }
}
