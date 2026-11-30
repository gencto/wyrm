//! Sealing the tail into column blocks, and reads over blocks and tail
//! (ADR 0053, "Tail and sealing", "Reads").
//!
//! A day file holds `blocks` and `heads`, both keyed `(series, span_start)`:
//! one block per series and 15-minute span, and a copy of its head. A tail
//! row is a sample not sealed yet; on equal `t` it replaces the block's
//! sample, in reads and when its span is sealed again.

use super::{db, decode_row, journal, Result, Row, SealReport, Store, TAIL};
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
    /// Commits of [`Store::seal`] on this thread.
    pub(super) static SEAL_COMMITS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// Blocks decoded by reads ([`decode_block`]) on this thread.
    pub(super) static BLOCKS_DECODED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Decode a block for a read into `buf` (cleared first).
pub(super) fn decode_block(bytes: &[u8], buf: &mut Vec<Row>) -> Result<()> {
    #[cfg(test)]
    BLOCKS_DECODED.with(|n| n.set(n.get() + 1));
    Ok(block::decode(bytes, buf)?)
}

/// A day-file table keyed `(series, u64)` with bytes as values.
type SpanDef = TableDefinition<'static, (u32, u64), &'static [u8]>;
pub(super) type SpanTable = ReadOnlyTable<(u32, u64), &'static [u8]>;
type SpanRange = redb::Range<'static, (u32, u64), &'static [u8]>;

/// `def` in a read transaction; `None` when the file has no such table.
pub(super) fn open_ro(r: &ReadTransaction, def: SpanDef) -> Result<Option<SpanTable>> {
    match r.open_table(def) {
        Ok(t) => Ok(Some(t)),
        Err(TableError::TableDoesNotExist(_)) => Ok(None),
        Err(e) => Err(db(e)),
    }
}

/// The tail rows of one series in a range that decode, in time order, read
/// one ahead.
pub(super) struct TailRows {
    it: Option<SpanRange>,
    next: Option<Row>,
}

impl TailRows {
    /// The rows of `series` in `[from, to]` of `tail` (none without it).
    pub(super) fn new(
        tail: Option<&SpanTable>,
        series: u32,
        (from, to): (u64, u64),
    ) -> Result<Self> {
        let it = match tail {
            Some(t) => Some(t.range((series, from)..=(series, to)).map_err(db)?),
            None => None,
        };
        let mut rows = Self { it, next: None };
        rows.advance()?;
        Ok(rows)
    }

    /// Read the next row that decodes into `next` (`None` at the end).
    fn advance(&mut self) -> Result<()> {
        self.next = None;
        let Some(it) = &mut self.it else {
            return Ok(());
        };
        for item in it.by_ref() {
            let (k, v) = item.map_err(db)?;
            if let Some(row) = decode_row(k.value().1, v.value()) {
                self.next = Some(row);
                break;
            }
        }
        Ok(())
    }

    /// Give `f` the rows up to `last` (inclusive); `false` when `f` asked
    /// to stop.
    pub(super) fn upto(&mut self, last: u64, f: &mut impl FnMut(Row) -> bool) -> Result<bool> {
        while let Some(tr) = self.next.take_if(|tr| tr.t <= last) {
            self.advance()?;
            if !f(tr) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// Give `f` the rows of a decoded block (`rows`, time order, drained) that
/// lie in `[from, to]`, with the tail rows laid in up to each: a tail row
/// replaces the block row of the same `t`. `f` is told whether a row comes
/// from the tail (`true`) or the block. `false` when `f` asked to stop.
pub(super) fn merge_block(
    rows: &mut Vec<Row>,
    (from, to): (u64, u64),
    tail: &mut TailRows,
    f: &mut impl FnMut(Row, bool) -> bool,
) -> Result<bool> {
    'rows: for row in rows.drain(..) {
        if row.t < from || row.t > to {
            continue;
        }
        while let Some(tr) = tail.next.take_if(|tr| tr.t <= row.t) {
            let same = tr.t == row.t;
            tail.advance()?;
            if !f(tr, true) {
                return Ok(false);
            }
            if same {
                continue 'rows;
            }
        }
        if !f(row, false) {
            return Ok(false);
        }
    }
    Ok(true)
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
    /// transaction per day file. A tail row that does not decode stays in
    /// the tail (no read returns it; a newer broker may) and is not sealable.
    ///
    /// The same transaction packs the day file's change journal, after its
    /// spans: the lowest 4096 `changes` entries into one journal block while
    /// that many are left, and the rest as one block once the day is older
    /// than `now`'s day.
    ///
    /// `budget` bounds the tail rows sealed plus the journal entries packed:
    /// a call stops before the next span or journal block once the budget is
    /// spent and reports `more`. A span and a journal block are done whole,
    /// so the last one may pass the budget, and the first one is done
    /// whatever it is.
    pub fn seal(&self, now: u64, budget: usize) -> Result<SealReport> {
        let mut report = SealReport::default();
        let Some(last) = now.checked_sub(SPAN_US + SEAL_GRACE_US) else {
            return Ok(report);
        };
        // rows below `cut` are in spans that may be sealed
        let cut = span_start(last) + SPAN_US;
        // days before this one have ended: their journal is packed whole
        let today = now / US_PER_DAY;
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
            let ended = start / US_PER_DAY < today;
            if !has_sealable(&h, cut)? && !journal::has_work(&h, ended)? {
                continue;
            }
            // the budget is spent: no write transaction for this day
            if spent(&report, budget) {
                report.more = true;
                break;
            }
            if seal_day(&h, (cut, ended), budget, &mut report, &mut buf)? {
                report.more = true;
                break;
            }
        }
        Ok(report)
    }
}

/// Whether a call has spent its budget: work done (tail rows sealed plus
/// journal entries packed) and at least `budget` of it.
pub(super) fn spent(report: &SealReport, budget: u64) -> bool {
    let done = report.rows.saturating_add(report.entries);
    done > 0 && done >= budget
}

/// The first tail key from `at` on of a row that can be sealed: below
/// `cut`, and decoding. A row that does not decode stays in the tail (a
/// newer broker may read it) and is passed over.
fn next_sealable(
    tail: &impl ReadableTable<(u32, u64), &'static [u8]>,
    mut at: (u32, u64),
    cut: u64,
) -> Result<Option<(u32, u64)>> {
    'series: loop {
        for item in tail.range(at..).map_err(db)? {
            let (k, v) = item.map_err(db)?;
            let (series, t) = k.value();
            if t >= cut {
                // the rest of this series cannot be sealed yet
                let Some(next) = series.checked_add(1) else {
                    return Ok(None);
                };
                at = (next, 0);
                continue 'series;
            }
            if decode_row(t, v.value()).is_some() {
                return Ok(Some((series, t)));
            }
        }
        return Ok(None);
    }
}

/// Whether the tail of a day file has a row to seal below `cut`, read
/// without a write transaction (a seal that finds nothing commits nothing).
fn has_sealable(h: &Database, cut: u64) -> Result<bool> {
    use redb::ReadableDatabase;
    let r = h.begin_read().map_err(db)?;
    let Some(tail) = open_ro(&r, TAIL)? else {
        return Ok(false);
    };
    Ok(next_sealable(&tail, (0, 0), cut)?.is_some())
}

/// Seal the spans below `cut` of one day file and pack its journal (the
/// rest of it too when the day has `ended`) in one transaction; `true` when
/// the budget stopped it before a span or a journal block that is left.
fn seal_day(
    h: &Database,
    (cut, ended): (u64, bool),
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
        while let Some((series, t)) = next_sealable(&tail, at, cut)? {
            if spent(report, budget) {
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
                // a row that does not decode stays in the tail
                if let Some(row) = decode_row(ts, v.value()) {
                    times.push(ts);
                    rows.push(row);
                }
            }
            buf.clear();
            if let Some(old) = blocks.get((series, span)).map_err(db)? {
                block::decode(old.value(), buf)?;
            }
            // never empty: the span has a row that decodes
            let merged = overlay(buf, rows);
            let (bytes, head) = block::encode(&merged)?;
            blocks
                .insert((series, span), bytes.as_slice())
                .map_err(db)?;
            heads
                .insert((series, span), block::encode_head(&head)?.as_slice())
                .map_err(db)?;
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
    stopped |= journal::pack(&txn, ended, budget, report)?;
    #[cfg(test)]
    if FAIL_BEFORE_COMMIT.with(std::cell::Cell::get) {
        return Err(super::Error::Db(
            "test: the seal stopped before its commit".into(),
        ));
    }
    #[cfg(test)]
    SEAL_COMMITS.with(|n| n.set(n.get() + 1));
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
    let mut tail_rows = TailRows::new(tail.as_ref(), series, (from, to))?;
    if let Some(b) = &blocks {
        // a block keyed before `from` can hold rows from `from` on
        for item in b
            .range((series, span_start(from))..=(series, to))
            .map_err(db)?
        {
            let (_, v) = item.map_err(db)?;
            decode_block(v.value(), buf)?;
            if !merge_block(buf, (from, to), &mut tail_rows, &mut |r, _| f(r))? {
                return Ok(false);
            }
        }
    }
    tail_rows.upto(u64::MAX, f)
}

/// The first (`newest: false`) or last row of `series` in one day file:
/// from its first or last block (by the head's time) or from its tail,
/// whichever lies further out, the tail on equal `t`. Tail rows that do not
/// decode are passed over, as in [`scan_day`].
pub(super) fn edge_day(
    h: &Database,
    series: u32,
    newest: bool,
    buf: &mut Vec<Row>,
) -> Result<Option<Row>> {
    use redb::ReadableDatabase;
    let r = h.begin_read().map_err(db)?;
    let all = (series, 0)..=(series, u64::MAX);
    // the outermost tail row that decodes, as `scan` reads the tail
    let mut tail_edge = None;
    if let Some(t) = open_ro(&r, TAIL)? {
        let mut range = t.range(all.clone()).map_err(db)?;
        while let Some(item) = if newest {
            range.next_back()
        } else {
            range.next()
        } {
            let (k, v) = item.map_err(db)?;
            tail_edge = decode_row(k.value().1, v.value());
            if tail_edge.is_some() {
                break;
            }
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
        (Some((span, bt)), Some(tr)) if (newest && bt > tr.t) || (!newest && bt < tr.t) => span,
        _ => return Ok(tail_edge),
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
pub(crate) mod tests {
    use super::super::journal::{self, JOURNAL};
    use super::super::tests::temp;
    use super::super::CHANGES;
    use crate::block::tests::{sets, BASE};
    use crate::block::SPAN_US;
    use crate::store::{encode_row, NewRow, Row, Store};
    use crate::time::US_PER_DAY;
    use wyrm_core::{Quality, Value};

    /// `now` of a seal that seals every span.
    pub(crate) const FAR: u64 = u64::MAX;
    pub(crate) const SEC: u64 = 1_000_000;

    pub(crate) type Rows = Vec<(u64, Vec<u8>)>;

    /// Rows as `(t, stored bytes)`: equal bytes are equal values, NaN and
    /// -0.0 included (`Value`'s `PartialEq` is not).
    pub(crate) fn fp(rows: &[Row]) -> Rows {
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
    pub(crate) fn write_secs(st: &Store, start: u64, secs: usize) {
        write_every(st, &[1, 2, 3], start, (secs, 1), 600);
    }

    /// The time of sample `i` of [`write_every`].
    pub(crate) fn t_of(start: u64, i: usize, step_s: u64) -> u64 {
        start + i as u64 * step_s * SEC + (i as u64 * 7919) % 5000
    }

    /// `n` samples every `step_s` seconds from `start` of each of `series`
    /// (of 1..=3: floats, ints, strings and mixed), `batch` samples per
    /// write, each `t` a little off the second ([`t_of`]).
    pub(crate) fn write_every(
        st: &Store,
        series: &[u32],
        start: u64,
        (n, step_s): (usize, u64),
        batch: usize,
    ) {
        let vals = values();
        for first in (0..n).step_by(batch) {
            let mut rows: Vec<NewRow> = Vec::new();
            for i in first..(first + batch).min(n) {
                let t = t_of(start, i, step_s);
                for &s in series {
                    let v = &vals[s as usize - 1];
                    rows.push((s, t, encode_row(&v[i % v.len()], quality(i))));
                }
            }
            st.write(&rows).unwrap();
        }
    }

    /// `secs` seconds of series 1..=3 from `start` (aligned to a span, `secs`
    /// whole spans) read the same before and after a seal: scans of
    /// everything, of ranges that start and end inside spans and across the
    /// day boundary at `BASE + US_PER_DAY`, `read` with a limit and `edge`.
    fn seal_keeps_reads(name: &str, start: u64, secs: usize) {
        let dir = temp(name);
        let st = Store::open(&dir).unwrap();
        write_secs(&st, start, secs);
        let n = secs as u64;
        let end = start + n * SEC;
        let ranges = [
            (0, u64::MAX),
            // from and to in the middle of spans
            (start + 1_000 * SEC + 500_000, end - 7 * SEC - 300_000),
            // across a day boundary
            (BASE + US_PER_DAY - 30 * SEC, BASE + US_PER_DAY + 30 * SEC),
            // one row
            (start + 5 * SEC, start + 5 * SEC + 4_999),
            // none
            (start + 5 * SEC + 5_000, start + 6 * SEC - 1),
        ];
        let look = |st: &Store| {
            let mut out = Vec::new();
            for s in 1..=3 {
                for (from, to) in ranges {
                    out.push(scan_all(st, s, from, to));
                }
                out.push(fp(&st.read(s, start + 77 * SEC, u64::MAX, 1000).unwrap()));
                let (a, b) = edges(st, s);
                out.push(a);
                out.push(b);
            }
            out
        };
        let before = look(&st);
        assert_eq!(before[0].len(), secs);
        assert_eq!(before[2].len(), 60, "both sides of the day boundary");
        let spans = 3 * n / 900;
        let rep = st.seal(FAR, usize::MAX).unwrap();
        assert_eq!(rep.rows, 3 * n);
        assert_eq!(rep.spans, spans);
        assert!(!rep.more);
        assert_eq!(st.count(super::TAIL), 0);
        assert_eq!(st.count(super::BLOCKS), spans);
        assert_eq!(st.count(super::HEADS), spans);
        let after = look(&st);
        assert_eq!(before.len(), after.len());
        for (i, (b, a)) in before.iter().zip(&after).enumerate() {
            assert!(b == a, "look {i} differs after the seal");
        }
        // half sealed, half in the tail: a scan across both
        st.write(&[(1, end + SEC, encode_row(&Value::Int(1), Quality::Good))])
            .unwrap();
        let all = scan_all(&st, 1, 0, u64::MAX);
        assert_eq!(all.len(), secs + 1);
        assert_eq!(all[..secs], before[0][..]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The last 2 h of one day and the first 2 h of the next, at 1 Hz.
    #[test]
    fn scan_after_seal_equals_scan_before() {
        seal_keeps_reads("seal-scan", BASE + US_PER_DAY - 2 * 3_600 * SEC, 4 * 3_600);
    }

    /// Three whole days at 1 Hz (777 600 rows, about 50 s in a debug build).
    #[test]
    #[ignore = "large: run by hand"]
    fn scan_after_seal_equals_scan_before_three_days() {
        seal_keeps_reads("seal-scan-3d", BASE, 3 * 86_400);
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
        let pending = |st: &Store| journal::tests::count(st, CHANGES);
        let mut calls = 0;
        loop {
            let rep = a.seal(FAR, 1000).unwrap();
            calls += 1;
            // journal packing counts in the budget too (the day has ended)
            assert!(rep.spans >= 1 || rep.entries > 0, "every call does work");
            // a span or a journal block is done whole: the budget is exceeded
            // by one of them at most
            assert!(rep.rows < 1000 + 900, "{rep:?}");
            assert!(rep.rows + rep.entries < 1000 + 4096, "{rep:?}");
            if !rep.more {
                break;
            }
            assert!(a.count(super::TAIL) + pending(&a) > 0);
        }
        assert!(calls > 5, "{calls} calls");
        assert_eq!(a.count(super::TAIL) + pending(&a), 0);
        let rep = b.seal(FAR, usize::MAX).unwrap();
        assert!(!rep.more);
        assert_eq!((rep.rows, rep.entries), (3 * 3334, 3 * 3334));
        assert_eq!(a.dump(), b.dump());
        assert_eq!(
            journal::tests::count(&a, JOURNAL),
            journal::tests::count(&b, JOURNAL)
        );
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
    /// Bytes that do not decode as a row (a CBOR break).
    fn garbage(s: u32, t: u64) -> NewRow {
        (s, t, vec![0xff])
    }

    fn float(s: u32, t: u64, v: f64) -> NewRow {
        (s, t, encode_row(&Value::Float(v), Quality::Good))
    }

    #[test]
    fn rows_that_do_not_decode_stay_in_the_tail() {
        let dir = temp("seal-garbage");
        let st = Store::open(&dir).unwrap();
        let mut rows: Vec<NewRow> = (1..=10).map(|i| float(1, BASE + i * SEC, 0.5)).collect();
        // one beside good rows, one alone in its span
        rows.push(garbage(1, BASE + 5 * SEC + 1));
        rows.push(garbage(1, BASE + SPAN_US + SEC));
        st.write(&rows).unwrap();
        let before = scan_all(&st, 1, 0, u64::MAX);
        assert_eq!(before.len(), 10);
        let rep = st.seal(FAR, usize::MAX).unwrap();
        assert_eq!((rep.spans, rep.rows, rep.more), (1, 10, false));
        assert_eq!(st.count(super::TAIL), 2);
        assert_eq!(st.count(super::BLOCKS), 1);
        assert!(scan_all(&st, 1, 0, u64::MAX) == before);
        // nothing left to seal: no write transaction
        let h = st.day(st.days()[0], false).unwrap().unwrap();
        assert!(!super::has_sealable(&h, u64::MAX).unwrap());
        let commits = super::SEAL_COMMITS.with(std::cell::Cell::get);
        let rep = st.seal(FAR, usize::MAX).unwrap();
        assert_eq!((rep.spans, rep.rows, rep.more), (0, 0, false));
        assert_eq!(super::SEAL_COMMITS.with(std::cell::Cell::get), commits);
        assert_eq!(st.count(super::TAIL), 2);
        // a late good row in the span is sealed; the bad one beside it stays
        st.write(&[float(1, BASE + 11 * SEC, 1.5)]).unwrap();
        let rep = st.seal(FAR, usize::MAX).unwrap();
        assert_eq!((rep.spans, rep.rows), (1, 1));
        assert_eq!(st.count(super::TAIL), 2);
        assert_eq!(scan_all(&st, 1, 0, u64::MAX).len(), 11);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_spent_budget_opens_no_transaction_on_the_next_day() {
        let dir = temp("seal-budget-day");
        let st = Store::open(&dir).unwrap();
        // the last span of one day and the first of the next, 900 rows each
        let day2 = BASE + US_PER_DAY;
        let rows: Vec<NewRow> = (0..900)
            .flat_map(|i| {
                [
                    float(1, day2 - SPAN_US + i * SEC, 1.0),
                    float(1, day2 + i * SEC, 2.0),
                ]
            })
            .collect();
        st.write(&rows).unwrap();
        let commits = super::SEAL_COMMITS.with(std::cell::Cell::get);
        // the budget holds 900 rows or entries: each call does one day's
        // span or one day's journal (packed entries count too) in one commit
        let want = [
            (1, 900, 0, true),
            (0, 0, 900, true),
            (1, 900, 0, true),
            (0, 0, 900, false),
        ];
        for (i, w) in want.into_iter().enumerate() {
            let rep = st.seal(FAR, 900).unwrap();
            assert_eq!((rep.spans, rep.rows, rep.entries, rep.more), w, "call {i}");
            assert_eq!(
                super::SEAL_COMMITS.with(std::cell::Cell::get),
                commits + i as u64 + 1
            );
        }
        assert_eq!(st.count(super::TAIL), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn edge_passes_over_tail_rows_that_do_not_decode() {
        let dir = temp("seal-edge-garbage");
        let st = Store::open(&dir).unwrap();
        // series 1: a block, with bad tail rows outside it on both sides
        st.write(
            &(1..=10)
                .map(|i| float(1, BASE + i * SEC, i as f64))
                .collect::<Vec<_>>(),
        )
        .unwrap();
        st.seal(FAR, usize::MAX).unwrap();
        st.write(&[garbage(1, BASE + 500_000), garbage(1, BASE + 20 * SEC)])
            .unwrap();
        // series 2: tail only, bad rows at both ends
        st.write(&[
            garbage(2, BASE + SEC),
            float(2, BASE + 2 * SEC, 2.0),
            float(2, BASE + 3 * SEC, 3.0),
            garbage(2, BASE + 4 * SEC),
        ])
        .unwrap();
        // series 3: the newest day holds only a bad row
        st.write(&[
            float(3, BASE + SEC, 7.0),
            garbage(3, BASE + US_PER_DAY + SEC),
        ])
        .unwrap();
        let edge = |s, newest| st.edge(s, newest).unwrap().map(|r| r.t);
        assert_eq!(edge(1, false), Some(BASE + SEC));
        assert_eq!(edge(1, true), Some(BASE + 10 * SEC));
        assert_eq!(edge(2, false), Some(BASE + 2 * SEC));
        assert_eq!(edge(2, true), Some(BASE + 3 * SEC));
        assert_eq!(edge(3, false), Some(BASE + SEC));
        assert_eq!(edge(3, true), Some(BASE + SEC));
        // the edges are the ends of a scan
        for s in 1..=3 {
            let all = scan_all(&st, s, 0, u64::MAX);
            let (first, last) = edges(&st, s);
            assert!(
                first[..] == all[..1] && last[..] == all[all.len() - 1..],
                "series {s}"
            );
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn edge_finds_a_tail_row_older_than_the_first_block() {
        let dir = temp("seal-edge-older");
        let st = Store::open(&dir).unwrap();
        let hour = BASE + 3_600 * SEC;
        st.write(
            &(1..=10)
                .map(|i| float(1, hour + i * SEC, 1.0))
                .collect::<Vec<_>>(),
        )
        .unwrap();
        st.seal(FAR, usize::MAX).unwrap();
        st.write(&[float(1, BASE + 10 * SEC, -1.0)]).unwrap();
        let first = st.edge(1, false).unwrap().unwrap();
        assert_eq!((first.t, first.v), (BASE + 10 * SEC, Value::Float(-1.0)));
        assert_eq!(st.edge(1, true).unwrap().unwrap().t, hour + 10 * SEC);
        let _ = std::fs::remove_dir_all(dir);
    }
}
