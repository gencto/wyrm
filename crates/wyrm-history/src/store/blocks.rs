//! Sealing the tail into column blocks, and reads over blocks and tail
//! (ADR 0053, "Tail and sealing", "Reads").
//!
//! A day file holds `blocks` and `heads`, both keyed `(series, span_start)`:
//! one block per series and 15-minute span, and a copy of its head. A tail
//! row is a sample not sealed yet; on equal `t` it replaces the block's
//! sample, in reads and when its span is sealed again.

use super::{db, decode_row, Result, Row, SealReport, Store, TAIL};
use crate::block::{self, span_start, BlockError, SPAN_US};
use crate::time::US_PER_DAY;
use redb::{Database, ReadOnlyTable, ReadTransaction, ReadableTable, TableDefinition, TableError};

/// Day file: sealed samples, `(series, span_start)` → encoded block.
pub(super) const BLOCKS: TableDefinition<(u32, u64), &[u8]> = TableDefinition::new("blocks");
/// Day file: the head of each block, `(series, span_start)` → CBOR head.
pub(super) const HEADS: TableDefinition<(u32, u64), &[u8]> = TableDefinition::new("heads");

/// A span is sealed this long after its end, so that rows of its last
/// seconds still on their way (`Buffer Flush Time`) go into its block.
pub const SEAL_GRACE_US: u64 = 60_000_000;

#[cfg(test)]
thread_local! {
    /// Makes [`Store::seal`] fail after a day's transaction is built and
    /// before it commits.
    pub(super) static FAIL_BEFORE_COMMIT: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

/// A day-file table keyed `(series, u64)` with bytes as values.
type SpanDef = TableDefinition<'static, (u32, u64), &'static [u8]>;
type SpanTable = ReadOnlyTable<(u32, u64), &'static [u8]>;
type SpanRange = redb::Range<'static, (u32, u64), &'static [u8]>;

/// `def` in a read transaction; `None` when the file has no such table.
fn open_ro(r: &ReadTransaction, def: SpanDef) -> Result<Option<SpanTable>> {
    match r.open_table(def) {
        Ok(t) => Ok(Some(t)),
        Err(TableError::TableDoesNotExist(_)) => Ok(None),
        Err(e) => Err(db(e)),
    }
}

/// The next row of a tail range that decodes (`None` at its end).
fn next_tail(it: &mut Option<SpanRange>) -> Result<Option<Row>> {
    let Some(it) = it else {
        return Ok(None);
    };
    for item in it.by_ref() {
        let (k, v) = item.map_err(db)?;
        if let Some(row) = decode_row(k.value().1, v.value()) {
            return Ok(Some(row));
        }
    }
    Ok(None)
}

/// The `block` rows (time order, drained) with the `tail` rows (time order)
/// laid over them, in time order: a tail row replaces the block row of the
/// same `t`.
fn overlay(block: &mut Vec<Row>, tail: Vec<Row>) -> Vec<Row> {
    let mut out = Vec::with_capacity(block.len() + tail.len());
    let mut tail = tail.into_iter().peekable();
    for row in block.drain(..) {
        while let Some(tr) = tail.next_if(|tr| tr.t < row.t) {
            out.push(tr);
        }
        match tail.next_if(|tr| tr.t == row.t) {
            Some(tr) => out.push(tr),
            None => out.push(row),
        }
    }
    out.extend(tail);
    out
}

impl Store {
    /// Seal the tail rows of every span that ended at least
    /// [`SEAL_GRACE_US`] before `now` (`span_start + SPAN_US +
    /// SEAL_GRACE_US <= now`) into blocks, oldest day first: each span's
    /// rows are laid over its block (a new one when it has none), the block
    /// is written with its head and the rows leave the tail, in one
    /// transaction per day file. A call stops before the next span once
    /// `budget` tail rows are sealed and reports `more`; a span is sealed
    /// whole, so the last one may pass the budget, and the first one is
    /// sealed whatever it is. A tail row that does not decode (no read
    /// returns it) is removed.
    pub fn seal(&self, now: u64, budget: usize) -> Result<SealReport> {
        let mut report = SealReport::default();
        let Some(last) = now.checked_sub(SPAN_US + SEAL_GRACE_US) else {
            return Ok(report);
        };
        // rows below `cut` are in spans that may be sealed
        let cut = span_start(last) + SPAN_US;
        let budget = u64::try_from(budget).unwrap_or(u64::MAX);
        let mut buf = Vec::new();
        for day in self.days() {
            let Some(start) = u64::try_from(day)
                .ok()
                .and_then(|d| d.checked_mul(US_PER_DAY))
            else {
                continue;
            };
            if start >= cut {
                break;
            }
            let Some(h) = self.day(day, false)? else {
                continue;
            };
            if !has_sealable(&h, cut)? {
                continue;
            }
            if seal_day(&h, cut, budget, &mut report, &mut buf)? {
                report.more = true;
                break;
            }
        }
        Ok(report)
    }
}

/// Whether the tail of a day file has a row below `cut`, read without a
/// write transaction (a seal that finds nothing commits nothing).
fn has_sealable(h: &Database, cut: u64) -> Result<bool> {
    use redb::ReadableDatabase;
    let r = h.begin_read().map_err(db)?;
    let Some(tail) = open_ro(&r, TAIL)? else {
        return Ok(false);
    };
    let mut at = (0u32, 0u64);
    while let Some(item) = tail.range(at..).map_err(db)?.next() {
        let (series, t) = item.map_err(db)?.0.value();
        if t < cut {
            return Ok(true);
        }
        match series.checked_add(1) {
            Some(next) => at = (next, 0),
            None => break,
        }
    }
    Ok(false)
}

/// Seal the spans below `cut` of one day file in one transaction; `true`
/// when the budget stopped it before a span that is left.
fn seal_day(
    h: &Database,
    cut: u64,
    budget: u64,
    report: &mut SealReport,
    buf: &mut Vec<Row>,
) -> Result<bool> {
    let txn = h.begin_write().map_err(db)?;
    let mut stopped = false;
    {
        let mut tail = txn.open_table(TAIL).map_err(db)?;
        let mut blocks = txn.open_table(BLOCKS).map_err(db)?;
        let mut heads = txn.open_table(HEADS).map_err(db)?;
        // the first tail key not looked at yet
        let mut at = (0u32, 0u64);
        loop {
            let (series, t) = match tail.range(at..).map_err(db)?.next() {
                Some(item) => item.map_err(db)?.0.value(),
                None => break,
            };
            if t >= cut {
                // the rest of this series cannot be sealed yet
                match series.checked_add(1) {
                    Some(next) => at = (next, 0),
                    None => break,
                }
                continue;
            }
            if report.spans > 0 && report.rows >= budget {
                stopped = true;
                break;
            }
            let span = span_start(t);
            let end = span + SPAN_US;
            let mut rows = Vec::new();
            let mut times = Vec::new();
            for item in tail.range((series, span)..(series, end)).map_err(db)? {
                let (k, v) = item.map_err(db)?;
                let ts = k.value().1;
                times.push(ts);
                if let Some(row) = decode_row(ts, v.value()) {
                    rows.push(row);
                }
            }
            buf.clear();
            if let Some(old) = blocks.get((series, span)).map_err(db)? {
                block::decode(old.value(), buf)?;
            }
            let merged = overlay(buf, rows);
            if !merged.is_empty() {
                let (bytes, head) = block::encode(&merged)?;
                blocks
                    .insert((series, span), bytes.as_slice())
                    .map_err(db)?;
                heads
                    .insert((series, span), block::encode_head(&head)?.as_slice())
                    .map_err(db)?;
            }
            // one `remove` per row: redb's `retain_in` copies a page per
            // removal (it does not change the tree it walks)
            for ts in &times {
                tail.remove((series, *ts)).map_err(db)?;
            }
            report.spans += 1;
            report.rows += u64::try_from(times.len()).unwrap_or(u64::MAX);
            at = (series, end);
        }
    }
    #[cfg(test)]
    if FAIL_BEFORE_COMMIT.with(std::cell::Cell::get) {
        return Err(super::Error::Db(
            "test: the seal stopped before its commit".into(),
        ));
    }
    txn.commit().map_err(db)?;
    Ok(stopped)
}

/// Call `f` for each row of `series` in `[from, to]` of one day file, in
/// time order: its blocks decoded into `buf` (one buffer for a whole scan)
/// and its tail rows merged in, a tail row winning on equal `t`. `false`
/// when `f` asked to stop.
pub(super) fn scan_day(
    h: &Database,
    series: u32,
    (from, to): (u64, u64),
    buf: &mut Vec<Row>,
    f: &mut impl FnMut(Row) -> bool,
) -> Result<bool> {
    use redb::ReadableDatabase;
    let r = h.begin_read().map_err(db)?;
    let tail = open_ro(&r, TAIL)?;
    let blocks = open_ro(&r, BLOCKS)?;
    let mut tail_rows = match &tail {
        Some(t) => Some(t.range((series, from)..=(series, to)).map_err(db)?),
        None => None,
    };
    let mut next = next_tail(&mut tail_rows)?;
    if let Some(b) = &blocks {
        // a block keyed before `from` can hold rows from `from` on
        for item in b
            .range((series, span_start(from))..=(series, to))
            .map_err(db)?
        {
            let (_, v) = item.map_err(db)?;
            block::decode(v.value(), buf)?;
            'rows: for row in buf.drain(..) {
                if row.t < from || row.t > to {
                    continue;
                }
                while let Some(tr) = next.take_if(|tr| tr.t <= row.t) {
                    let same = tr.t == row.t;
                    next = next_tail(&mut tail_rows)?;
                    if !f(tr) {
                        return Ok(false);
                    }
                    if same {
                        continue 'rows;
                    }
                }
                if !f(row) {
                    return Ok(false);
                }
            }
        }
    }
    while let Some(tr) = next.take() {
        if !f(tr) {
            return Ok(false);
        }
        next = next_tail(&mut tail_rows)?;
    }
    Ok(true)
}

/// The first (`newest: false`) or last row of `series` in one day file:
/// from its first or last block (by the head's time) or from its tail,
/// whichever lies further out, the tail on equal `t`. A tail row that does
/// not decode is no row.
pub(super) fn edge_day(
    h: &Database,
    series: u32,
    newest: bool,
    buf: &mut Vec<Row>,
) -> Result<Option<Row>> {
    use redb::ReadableDatabase;
    let r = h.begin_read().map_err(db)?;
    let all = (series, 0)..=(series, u64::MAX);
    let mut tail_edge = None;
    if let Some(t) = open_ro(&r, TAIL)? {
        let mut range = t.range(all.clone()).map_err(db)?;
        let item = if newest {
            range.next_back()
        } else {
            range.next()
        };
        if let Some(item) = item {
            let (k, v) = item.map_err(db)?;
            let ts = k.value().1;
            tail_edge = Some((ts, decode_row(ts, v.value())));
        }
    }
    let mut block_edge = None;
    if let Some(t) = open_ro(&r, HEADS)? {
        let mut range = t.range(all).map_err(db)?;
        let item = if newest {
            range.next_back()
        } else {
            range.next()
        };
        if let Some(item) = item {
            let (k, v) = item.map_err(db)?;
            let head = block::decode_head(v.value())?;
            let bt = if newest { head.t_last } else { head.t_first };
            block_edge = Some((k.value().1, bt));
        }
    }
    let span = match (block_edge, &tail_edge) {
        (Some((span, _)), None) => span,
        (Some((span, bt)), Some((tt, _))) if (newest && bt > *tt) || (!newest && bt < *tt) => span,
        _ => return Ok(tail_edge.and_then(|(_, row)| row)),
    };
    let bytes = match open_ro(&r, BLOCKS)? {
        Some(b) => b.get((series, span)).map_err(db)?,
        None => None,
    };
    let Some(bytes) = bytes else {
        return Err(BlockError::Corrupt("a head without its block").into());
    };
    block::decode(bytes.value(), buf)?;
    Ok(if newest {
        buf.pop()
    } else {
        buf.drain(..).next()
    })
}

#[cfg(test)]
impl Store {
    /// Entries of `def` in every day file.
    pub(super) fn count(&self, def: SpanDef) -> u64 {
        use redb::{ReadableDatabase, ReadableTableMetadata};
        let mut n = 0;
        for day in self.days() {
            let h = self.day(day, false).unwrap().unwrap();
            let r = h.begin_read().unwrap();
            if let Some(t) = open_ro(&r, def).unwrap() {
                n += t.len().unwrap();
            }
        }
        n
    }

    /// Every block of every day file: `(day, key, bytes)`.
    pub(super) fn dump(&self) -> Vec<(i64, (u32, u64), Vec<u8>)> {
        use redb::ReadableDatabase;
        let mut out = Vec::new();
        for day in self.days() {
            let h = self.day(day, false).unwrap().unwrap();
            let r = h.begin_read().unwrap();
            if let Some(t) = open_ro(&r, BLOCKS).unwrap() {
                for item in t.iter().unwrap() {
                    let (k, v) = item.unwrap();
                    out.push((day, k.value(), v.value().to_vec()));
                }
            }
        }
        out
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_possible_truncation,
    reason = "test code: a failed step fails the test"
)]
mod tests {
    use super::super::tests::temp;
    use crate::block::tests::{sets, BASE};
    use crate::block::SPAN_US;
    use crate::store::{encode_row, NewRow, Row, Store};
    use crate::time::US_PER_DAY;
    use wyrm_core::{Quality, Value};

    /// `now` of a seal that seals every span.
    const FAR: u64 = u64::MAX;
    const SEC: u64 = 1_000_000;

    type Rows = Vec<(u64, Vec<u8>)>;

    /// Rows as `(t, stored bytes)`: equal bytes are equal values, NaN and
    /// -0.0 included (`Value`'s `PartialEq` is not).
    fn fp(rows: &[Row]) -> Rows {
        rows.iter().map(|r| (r.t, encode_row(&r.v, r.q))).collect()
    }

    fn scan_all(st: &Store, s: u32, from: u64, to: u64) -> Rows {
        let mut out = Vec::new();
        st.scan(s, from, to, |r| {
            out.push(r);
            true
        })
        .unwrap();
        fp(&out)
    }

    fn edges(st: &Store, s: u32) -> (Rows, Rows) {
        let e = |newest| fp(&st.edge(s, newest).unwrap().into_iter().collect::<Vec<_>>());
        (e(false), e(true))
    }

    fn quality(i: usize) -> Quality {
        match (i / 7) % 5 {
            3 => Quality::Uncertain,
            4 => Quality::Bad,
            _ => Quality::Good,
        }
    }

    /// The values of series 1 (floats), 2 (ints) and 3 (strings and mixed).
    fn values() -> Vec<Vec<Value>> {
        let sets = sets();
        let pick = |name: &str| {
            sets.iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.clone())
                .unwrap()
        };
        vec![
            pick("floats"),
            pick("ints"),
            [pick("str"), pick("mixed")].concat(),
        ]
    }

    /// `secs` seconds of series 1..=3 at 1 Hz from `start`, in 10-minute
    /// batches, each `t` a little off the second.
    fn write_secs(st: &Store, start: u64, secs: usize) {
        let vals = values();
        for batch in (0..secs).step_by(600) {
            let mut rows: Vec<NewRow> = Vec::new();
            for i in batch..(batch + 600).min(secs) {
                let t = start + i as u64 * SEC + (i as u64 * 7919) % 5000;
                for (s, v) in vals.iter().enumerate() {
                    rows.push((s as u32 + 1, t, encode_row(&v[i % v.len()], quality(i))));
                }
            }
            st.write(&rows).unwrap();
        }
    }

    #[test]
    fn scan_after_seal_equals_scan_before() {
        let dir = temp("seal-scan");
        let st = Store::open(&dir).unwrap();
        write_secs(&st, BASE, 3 * 86_400);
        let ranges = [
            (0, u64::MAX),
            // from and to in the middle of spans
            (
                BASE + 1_000 * SEC + 500_000,
                BASE + 2 * US_PER_DAY + 7 * SEC,
            ),
            // across a day boundary
            (BASE + US_PER_DAY - 30 * SEC, BASE + US_PER_DAY + 30 * SEC),
            // one row
            (BASE + 5 * SEC, BASE + 5 * SEC + 4_999),
            // none
            (BASE + 5 * SEC + 5_000, BASE + 6 * SEC - 1),
        ];
        let look = |st: &Store| {
            let mut out = Vec::new();
            for s in 1..=3 {
                for (from, to) in ranges {
                    out.push(scan_all(st, s, from, to));
                }
                out.push(fp(&st.read(s, BASE + 77 * SEC, u64::MAX, 1000).unwrap()));
                let (a, b) = edges(st, s);
                out.push(a);
                out.push(b);
            }
            out
        };
        let before = look(&st);
        assert_eq!(before[0].len(), 3 * 86_400);
        let rep = st.seal(FAR, usize::MAX).unwrap();
        assert_eq!(rep.rows, 3 * 3 * 86_400);
        assert_eq!(rep.spans, 3 * 3 * 96);
        assert!(!rep.more);
        assert_eq!(st.count(super::TAIL), 0);
        assert_eq!(st.count(super::BLOCKS), 3 * 3 * 96);
        assert_eq!(st.count(super::HEADS), 3 * 3 * 96);
        let after = look(&st);
        assert_eq!(before.len(), after.len());
        for (i, (b, a)) in before.iter().zip(&after).enumerate() {
            assert!(b == a, "look {i} differs after the seal");
        }
        // half sealed, half in the tail: a scan across both
        st.write(&[(
            1,
            BASE + 3 * US_PER_DAY + SEC,
            encode_row(&Value::Int(1), Quality::Good),
        )])
        .unwrap();
        let all = scan_all(&st, 1, 0, u64::MAX);
        assert_eq!(all.len(), 3 * 86_400 + 1);
        assert_eq!(all[..3 * 86_400], before[0][..]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn seal_respects_grace() {
        let dir = temp("seal-grace");
        let st = Store::open(&dir).unwrap();
        // the span [BASE, BASE + 15 min) and one row of the next span
        write_secs(&st, BASE, 900);
        st.write(&[(
            1,
            BASE + SPAN_US + SEC,
            encode_row(&Value::Int(1), Quality::Good),
        )])
        .unwrap();
        let end = BASE + SPAN_US;
        let rep = st.seal(end + 30 * SEC, usize::MAX).unwrap();
        assert_eq!((rep.spans, rep.rows, rep.more), (0, 0, false));
        let rep = st.seal(end + 59 * SEC, usize::MAX).unwrap();
        assert_eq!(rep.spans, 0);
        assert_eq!(st.count(super::TAIL), 3 * 900 + 1);
        let rep = st.seal(end + 61 * SEC, usize::MAX).unwrap();
        assert_eq!((rep.spans, rep.rows, rep.more), (3, 3 * 900, false));
        assert_eq!(st.count(super::TAIL), 1);
        assert_eq!(st.count(super::BLOCKS), 3);
        // the rule is `span_start + SPAN_US + SEAL_GRACE_US <= now`
        assert_eq!(
            st.seal(end + SPAN_US + 60 * SEC - 1, usize::MAX)
                .unwrap()
                .spans,
            0
        );
        assert_eq!(
            st.seal(end + SPAN_US + 60 * SEC, usize::MAX).unwrap().spans,
            1
        );
        assert_eq!(super::SEAL_GRACE_US, 60 * SEC);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn seal_respects_budget() {
        let dir_a = temp("seal-budget-a");
        let dir_b = temp("seal-budget-b");
        let (a, b) = (Store::open(&dir_a).unwrap(), Store::open(&dir_b).unwrap());
        // 3 series × 3334 s ≈ 10 000 tail rows
        write_secs(&a, BASE + 77 * SEC, 3334);
        write_secs(&b, BASE + 77 * SEC, 3334);
        assert_eq!(a.count(super::TAIL), 3 * 3334);
        let mut calls = 0;
        loop {
            let rep = a.seal(FAR, 1000).unwrap();
            calls += 1;
            assert!(rep.spans >= 1, "every call seals a span");
            // a span is sealed whole: the budget is exceeded by one span at most
            assert!(rep.rows < 1000 + 900, "{rep:?}");
            if !rep.more {
                break;
            }
            assert!(a.count(super::TAIL) > 0);
        }
        assert!(calls > 5, "{calls} calls");
        assert_eq!(a.count(super::TAIL), 0);
        let rep = b.seal(FAR, usize::MAX).unwrap();
        assert!(!rep.more);
        assert_eq!(rep.rows, 3 * 3334);
        assert_eq!(a.dump(), b.dump());
        for s in 1..=3 {
            assert!(scan_all(&a, s, 0, u64::MAX) == scan_all(&b, s, 0, u64::MAX));
        }
        assert_eq!(a.seal(FAR, 1000).unwrap().spans, 0);
        let _ = std::fs::remove_dir_all(dir_a);
        let _ = std::fs::remove_dir_all(dir_b);
    }

    #[test]
    fn late_row_rewrites_its_block() {
        let dir = temp("seal-late");
        let st = Store::open(&dir).unwrap();
        let start = BASE + 10 * 3_600 * SEC;
        write_secs(&st, start, 4 * 3_600);
        st.seal(FAR, usize::MAX).unwrap();
        let blocks = st.count(super::BLOCKS);
        assert_eq!(blocks, 3 * 16);
        let mut want = st.read(1, 0, u64::MAX, usize::MAX).unwrap();
        // 2 h back: one row at a new time, one at a time that is there
        let new_t = start + 2 * 3_600 * SEC + 500_000;
        let old = want
            .iter()
            .position(|r| r.t > start + 2 * 3_600 * SEC + 10 * SEC)
            .unwrap();
        let old_t = want[old].t;
        st.write(&[
            (
                1,
                new_t,
                encode_row(&Value::Str("late".into()), Quality::Good),
            ),
            (
                1,
                old_t,
                encode_row(&Value::Float(-1.0), Quality::Uncertain),
            ),
        ])
        .unwrap();
        want[old] = Row {
            t: old_t,
            v: Value::Float(-1.0),
            q: Quality::Uncertain,
        };
        let at = want.iter().position(|r| r.t > new_t).unwrap();
        want.insert(
            at,
            Row {
                t: new_t,
                v: Value::Str("late".into()),
                q: Quality::Good,
            },
        );
        let want = fp(&want);
        assert!(scan_all(&st, 1, 0, u64::MAX) == want, "before the seal");
        let rep = st.seal(FAR, usize::MAX).unwrap();
        assert_eq!((rep.spans, rep.rows), (1, 2));
        assert_eq!(st.count(super::BLOCKS), blocks);
        assert_eq!(st.count(super::TAIL), 0);
        assert!(scan_all(&st, 1, 0, u64::MAX) == want, "after the seal");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn tail_wins_over_block_on_equal_t() {
        let dir = temp("seal-tail-wins");
        let st = Store::open(&dir).unwrap();
        let t = [BASE + SEC, BASE + 2 * SEC, BASE + 3 * SEC];
        let f = |v: f64| encode_row(&Value::Float(v), Quality::Good);
        st.write(&[(1, t[0], f(1.0)), (1, t[1], f(2.0)), (1, t[2], f(3.0))])
            .unwrap();
        st.seal(FAR, usize::MAX).unwrap();
        st.write(&[
            (1, t[0], encode_row(&Value::Str("new".into()), Quality::Bad)),
            (1, t[2], encode_row(&Value::Int(7), Quality::Good)),
        ])
        .unwrap();
        let want = vec![
            (t[0], encode_row(&Value::Str("new".into()), Quality::Bad)),
            (t[1], f(2.0)),
            (t[2], encode_row(&Value::UInt(7), Quality::Good)),
        ];
        for sealed in [false, true] {
            assert!(scan_all(&st, 1, 0, u64::MAX) == want, "sealed {sealed}");
            assert!(scan_all(&st, 1, t[2], t[2]) == want[2..], "sealed {sealed}");
            assert!(fp(&st.read(1, 0, u64::MAX, 1).unwrap()) == want[..1]);
            let (first, last) = edges(&st, 1);
            assert!(first == want[..1] && last == want[2..], "sealed {sealed}");
            st.seal(FAR, usize::MAX).unwrap();
        }
        assert_eq!(st.count(super::BLOCKS), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_seal_that_does_not_commit_changes_nothing() {
        let dir = temp("seal-no-commit");
        let st = Store::open(&dir).unwrap();
        write_secs(&st, BASE, 7_200);
        st.seal(BASE + 3_600 * SEC, usize::MAX).unwrap();
        // a late row into a sealed span, and rows still in the tail
        st.write(&[(
            2,
            BASE + 30 * SEC + 1,
            encode_row(&Value::Int(-9), Quality::Good),
        )])
        .unwrap();
        let look = |st: &Store| {
            (
                (1..=3)
                    .map(|s| scan_all(st, s, 0, u64::MAX))
                    .collect::<Vec<_>>(),
                st.dump(),
                st.count(super::TAIL),
            )
        };
        let before = look(&st);
        assert!(before.2 > 0 && !before.1.is_empty());
        super::FAIL_BEFORE_COMMIT.with(|f| f.set(true));
        let e = st.seal(FAR, usize::MAX);
        super::FAIL_BEFORE_COMMIT.with(|f| f.set(false));
        assert!(e.is_err(), "{e:?}");
        assert!(look(&st) == before, "an open store");
        drop(st);
        let st = Store::open(&dir).unwrap();
        assert!(look(&st) == before, "reopened");
        st.seal(FAR, usize::MAX).unwrap();
        let after = look(&st);
        assert!(after.0 == before.0 && after.2 == 0);
        let _ = std::fs::remove_dir_all(dir);
    }
}
