//! Sealing the tail into column blocks, and reads over blocks and tail
//! (ADR 0053, "Tail and sealing", "Reads").
//!
//! A day file holds `blocks` and `heads`, both keyed `(series, span_start)`:
//! one block per series and 15-minute span, and a copy of its head. A tail
//! row is a sample not sealed yet; on equal `t` it replaces the block's
//! sample, in reads and when its span is sealed again.

use super::{db, decode_row, journal, lock, Due, Result, Row, SealReport, Store, DUE, TAIL};
use crate::block::{self, span_start, BlockError, SPAN_US};
use crate::time::{day_name, US_PER_DAY};
use redb::{Database, ReadOnlyTable, ReadTransaction, ReadableTable, TableDefinition, TableError};
use tracing::warn;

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
    /// Days of the set of days with work that [`Store::seal`] looked at
    /// on this thread.
    pub(super) static DAYS_VISITED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// Makes the seal of this day fail on this thread (a day file that
    /// does not read).
    pub(super) static FAIL_DAY: std::cell::Cell<Option<i64>> = const { std::cell::Cell::new(None) };
    /// Run once by the next [`Store::leave`] on this thread, before it
    /// looks at the set: what other threads do in that moment.
    #[allow(clippy::type_complexity, reason = "a test hook")]
    pub(super) static BEFORE_LEAVE: std::cell::RefCell<Option<Box<dyn FnOnce(&Store)>>> =
        const { std::cell::RefCell::new(None) };
    /// Blocks decoded by reads ([`decode_block`]) on this thread.
    pub(super) static BLOCKS_DECODED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// Warnings [`Skipped`] logged on this thread.
    pub(super) static SKIP_WARNINGS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// What one read passed over: a block or a head that does not decode, a
/// head without its block. Such content is kept on disk (a newer broker
/// may read it) and skipped by reads (ADR 0053); one warning per read.
#[derive(Default)]
pub(super) struct Skipped {
    warned: bool,
}

impl Skipped {
    /// Note content of `key` passed over: logged on the read's first.
    pub(super) fn note(&mut self, key: (u32, u64), e: &BlockError) {
        if self.warned {
            return;
        }
        self.warned = true;
        #[cfg(test)]
        SKIP_WARNINGS.with(|n| n.set(n.get() + 1));
        warn!(
            series = key.0,
            span = key.1,
            "history read: passed over content that does not read (kept on disk): {e}"
        );
    }
}

/// Decode the block of `key` for a read into `buf`: `false`, with `buf`
/// empty, when it does not decode (noted in `skipped`).
pub(super) fn decode_block(
    bytes: &[u8],
    key: (u32, u64),
    buf: &mut Vec<Row>,
    skipped: &mut Skipped,
) -> bool {
    #[cfg(test)]
    BLOCKS_DECODED.with(|n| n.set(n.get() + 1));
    match block::decode(bytes, buf) {
        Ok(()) => true,
        Err(e) => {
            // a block that fails part way leaves the rows read up to there
            buf.clear();
            skipped.note(key, &e);
            false
        }
    }
}

/// The block of `key` in `blocks` decoded for a read into `buf`: `false`,
/// with `buf` empty, when it is not there (a head without its block) or
/// does not decode (both noted in `skipped`).
pub(super) fn read_block(
    blocks: Option<&SpanTable>,
    key: (u32, u64),
    buf: &mut Vec<Row>,
    skipped: &mut Skipped,
) -> Result<bool> {
    let bytes = match blocks {
        Some(b) => b.get(key).map_err(db)?,
        None => None,
    };
    let Some(bytes) = bytes else {
        buf.clear();
        skipped.note(key, &BlockError::Corrupt("a head without its block"));
        return Ok(false);
    };
    Ok(decode_block(bytes.value(), key, buf, skipped))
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
        // the first failure of a day: later days are sealed all the same
        let mut failed = None;
        // only the days that may have work (`Store::due`), oldest first
        let days: Vec<i64> = lock(&self.due).keys().copied().collect();
        for day in days {
            let Some(start) = u64::try_from(day)
                .ok()
                .and_then(|d| d.checked_mul(US_PER_DAY))
            else {
                continue;
            };
            if start >= cut {
                break;
            }
            // what the day was before this seal; the bound moves to `cut`
            // now, so that a row written while the seal runs lowers it again
            let Some(was) = self.claim(day, cut) else {
                continue;
            };
            #[cfg(test)]
            DAYS_VISITED.with(|n| n.set(n.get() + 1));
            let ended = start / US_PER_DAY < today;
            let done = self.seal_due_day(day, was, (cut, ended), budget, &mut report, &mut buf);
            match done {
                Ok(DayDone::Done) => {}
                Ok(DayDone::Stopped) => {
                    // rows below `cut` are left: the day keeps its bound
                    self.unclaim(day, was.from);
                    report.more = true;
                    break;
                }
                Err(e) => {
                    // the day keeps its bound and is tried again; one bad
                    // day file does not hold the seal of the others
                    self.unclaim(day, was.from);
                    failed.get_or_insert(e);
                }
            }
        }
        match failed {
            Some(e) => Err(e),
            None => Ok(report),
        }
    }

    /// Take `day` of the set for a seal at `cut`: its entry as it was, the
    /// bound raised to `cut`. `None` when it left the set meanwhile.
    fn claim(&self, day: i64, cut: u64) -> Option<Due> {
        let mut due = lock(&self.due);
        let d = due.get_mut(&day)?;
        let was = *d;
        d.from = d.from.max(cut);
        Some(was)
    }

    /// Put back the bound `from` of a day whose seal did not end.
    fn unclaim(&self, day: i64, from: u64) {
        if let Some(d) = lock(&self.due).get_mut(&day) {
            d.from = d.from.min(from);
        }
    }

    /// Seal and pack one day of the set (see [`seal`](Self::seal)); a day
    /// left with nothing to seal or pack leaves the set.
    fn seal_due_day(
        &self,
        day: i64,
        was: Due,
        (cut, ended): (u64, bool),
        budget: u64,
        report: &mut SealReport,
        buf: &mut Vec<Row>,
    ) -> Result<DayDone> {
        let h = match self.day(day, false) {
            Ok(Some(h)) => h,
            Ok(None) => {
                // the file is gone (purged): nothing to do there
                self.leave(day, was, false)?;
                return Ok(DayDone::Done);
            }
            Err(e) => {
                // tried again once the cut has moved on, or the day is written
                warn!(day = %day_name(day), "history seal: the day file does not open: {e}");
                return Ok(DayDone::Done);
            }
        };
        #[cfg(test)]
        if FAIL_DAY.with(std::cell::Cell::get) == Some(day) {
            return Err(super::Error::Db("test: this day fails".into()));
        }
        let tail_work = was.from < cut && has_sealable(&h, cut)?;
        if tail_work || journal::has_work(&h, ended)? {
            // the budget is spent: no write transaction for this day
            if spent(report, budget) || seal_day(&h, (cut, ended), budget, report, buf)? {
                return Ok(DayDone::Stopped);
            }
        }
        if !has_rows_or_entries(&h)? {
            // tail rows that do not decode keep the day in the index, so
            // that each open hands them to a seal once (a newer broker may
            // read them)
            let keep = super::has_any_row_or_entry(&h)?;
            self.leave(day, was, keep)?;
        }
        Ok(DayDone::Done)
    }

    /// Take `day` out of the set, and out of the index's `due` table unless
    /// `keep_in_index`, unless a write came since `was`. The day's seal has
    /// committed before: a crash before this leaves the day due with nothing
    /// to do. Under the journal lock, so that no write is between its index
    /// commit (which records the day due) and its day commit: a write before
    /// it has marked the day (another number than `was`), one after it
    /// records the day again. When the index does not commit, the day stays
    /// in both.
    fn leave(&self, day: i64, was: Due, keep_in_index: bool) -> Result<()> {
        #[cfg(test)]
        if let Some(f) = BEFORE_LEAVE.with(std::cell::RefCell::take) {
            f(self);
        }
        let _journal = lock(&self.journal);
        let mut due = lock(&self.due);
        if due.get(&day).is_some_and(|d| d.writes == was.writes) {
            if !keep_in_index {
                let txn = self.index.begin_write().map_err(db)?;
                txn.open_table(DUE).map_err(db)?.remove(day).map_err(db)?;
                txn.commit().map_err(db)?;
            }
            due.remove(&day);
        }
        Ok(())
    }

    /// The days in the set of days with work, oldest first.
    #[cfg(test)]
    pub(super) fn due_days(&self) -> Vec<i64> {
        lock(&self.due).keys().copied().collect()
    }
}

/// How the seal of one day of the set ended.
enum DayDone {
    /// Everything due there was done.
    Done,
    /// The budget stopped it before work that is left.
    Stopped,
}

/// Whether a day file has a tail row that decodes (one that will be sealed
/// some time) or an entry left in `changes` (to be packed), read without a
/// write transaction.
fn has_rows_or_entries(h: &Database) -> Result<bool> {
    use redb::{ReadableDatabase, ReadableTableMetadata};
    if has_sealable(h, u64::MAX)? {
        return Ok(true);
    }
    let r = h.begin_read().map_err(db)?;
    match r.open_table(super::CHANGES) {
        Ok(c) => Ok(c.len().map_err(db)? > 0),
        Err(TableError::TableDoesNotExist(_)) => Ok(false),
        Err(e) => Err(db(e)),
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
    let before = (report.spans, report.entries);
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
                if let Err(e) = block::decode(old.value(), buf) {
                    // a newer broker may read it: the block and the span's
                    // tail rows stay as they are, the rest goes on
                    warn!(
                        series,
                        span,
                        "history seal: a block does not decode, its span stays in the tail: {e}"
                    );
                    at = (series, end);
                    continue;
                }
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
    if (report.spans, report.entries) == before {
        // nothing sealed or packed (every span found was left): no commit
        txn.abort().map_err(db)?;
        return Ok(stopped);
    }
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
/// and its tail rows merged in, a tail row winning on equal `t`. A block
/// that does not decode is passed over (noted in `skipped`); the tail rows
/// of its span still come, in their place. `false` when `f` asked to stop.
pub(super) fn scan_day(
    h: &Database,
    series: u32,
    (from, to): (u64, u64),
    (buf, skipped): (&mut Vec<Row>, &mut Skipped),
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
            let (k, v) = item.map_err(db)?;
            if !decode_block(v.value(), k.value(), buf, skipped) {
                continue;
            }
            if !merge_block(buf, (from, to), &mut tail_rows, &mut |r, _| f(r))? {
                return Ok(false);
            }
        }
    }
    tail_rows.upto(u64::MAX, f)
}

/// The first (`newest: false`) or last row of `series` in one day file:
/// from its outermost block that reads or from its tail, whichever lies
/// further out, the tail on equal `t`. Tail rows that do not decode are
/// passed over, as in [`scan_day`]; so is a block that does not decode or
/// is not there (the next block inward is read). A head that does not
/// decode has its block read in its place.
pub(super) fn edge_day(
    h: &Database,
    series: u32,
    newest: bool,
    (buf, skipped): (&mut Vec<Row>, &mut Skipped),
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
    // whether a block row at `bt` lies further out than the tail row `tr`
    let further = |bt: u64, tr: &Row| if newest { bt > tr.t } else { bt < tr.t };
    let blocks = open_ro(&r, BLOCKS)?;
    if let Some(t) = open_ro(&r, HEADS)? {
        // spans do not overlap: the first block that reads, from the edge
        // inward, holds the outermost block row
        let mut range = t.range(all).map_err(db)?;
        while let Some(item) = if newest {
            range.next_back()
        } else {
            range.next()
        } {
            let (k, v) = item.map_err(db)?;
            let key = k.value();
            match block::decode_head(v.value()) {
                Ok(head) => {
                    let bt = if newest { head.t_last } else { head.t_first };
                    if tail_edge.as_ref().is_some_and(|tr| !further(bt, tr)) {
                        // the tail lies further out (or equal): no block is read
                        return Ok(tail_edge);
                    }
                }
                Err(e) => skipped.note(key, &e),
            }
            if !read_block(blocks.as_ref(), key, buf, skipped)? {
                continue;
            }
            let row = if newest {
                buf.pop()
            } else {
                buf.drain(..).next()
            };
            let Some(row) = row else {
                continue;
            };
            return Ok(match &tail_edge {
                Some(tr) if !further(row.t, tr) => tail_edge,
                _ => Some(row),
            });
        }
    }
    Ok(tail_edge)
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

    /// The days the index records as due, oldest first.
    pub(super) fn persisted_due(&self) -> Vec<i64> {
        use redb::ReadableDatabase;
        let r = self.index.begin_read().unwrap();
        match r.open_table(DUE) {
            Ok(t) => t.iter().unwrap().map(|i| i.unwrap().0.value()).collect(),
            Err(TableError::TableDoesNotExist(_)) => Vec::new(),
            Err(e) => panic!("{e}"),
        }
    }

    /// The days whose file has a tail row to seal or a journal entry to
    /// pack, oldest first.
    pub(super) fn days_with_work(&self) -> Vec<i64> {
        self.days()
            .into_iter()
            .filter(|d| has_rows_or_entries(&self.day(*d, false).unwrap().unwrap()).unwrap())
            .collect()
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

    /// Write bytes that do not decode over the block `key` in the file of `day`.
    pub(crate) fn spoil_block(st: &Store, day: i64, key: (u32, u64)) {
        use redb::ReadableTable;
        let h = st.day(day, false).unwrap().unwrap();
        let w = h.begin_write().unwrap();
        {
            let mut t = w.open_table(super::BLOCKS).unwrap();
            assert!(t.get(key).unwrap().is_some(), "a block at {key:?}");
            t.insert(key, &[0xffu8, 0x00, 0x13][..]).unwrap();
        }
        w.commit().unwrap();
    }

    /// Write bytes that do not decode over the head `key` in the file of `day`.
    pub(crate) fn spoil_head(st: &Store, day: i64, key: (u32, u64)) {
        use redb::ReadableTable;
        let h = st.day(day, false).unwrap().unwrap();
        let w = h.begin_write().unwrap();
        {
            let mut t = w.open_table(super::HEADS).unwrap();
            assert!(t.get(key).unwrap().is_some(), "a head at {key:?}");
            t.insert(key, &[0xffu8][..]).unwrap();
        }
        w.commit().unwrap();
    }

    /// Remove the block `key` of the file of `day`, its head left.
    pub(crate) fn remove_block(st: &Store, day: i64, key: (u32, u64)) {
        let h = st.day(day, false).unwrap().unwrap();
        let w = h.begin_write().unwrap();
        assert!(w
            .open_table(super::BLOCKS)
            .unwrap()
            .remove(key)
            .unwrap()
            .is_some());
        w.commit().unwrap();
    }

    pub(crate) fn warnings() -> u64 {
        super::SKIP_WARNINGS.with(std::cell::Cell::get)
    }

    fn visited() -> u64 {
        super::DAYS_VISITED.with(std::cell::Cell::get)
    }

    /// Ruling 1 (Task 9): a seal opens only the day files that may have
    /// work. A day stays in the set while it has rows not due yet or
    /// journal entries to pack later; it leaves once nothing is left; a
    /// write puts it back; a reopened store finds the set again in the index
    /// (a day whose tail rows do not decode stays there for each open).
    #[test]
    fn seal_visits_only_days_with_work() {
        let dir = temp("seal-due");
        let st = Store::open(&dir).unwrap();
        // three days, a few rows each, an hour into each day
        let days: Vec<u64> = (0..3).map(|d| BASE + d * US_PER_DAY).collect();
        let hour = 3_600 * SEC;
        for d in &days {
            st.write(
                &(1..=5)
                    .map(|i| float(1, d + hour + i * SEC, 1.0))
                    .collect::<Vec<_>>(),
            )
            .unwrap();
        }
        let day = |t: u64| (t / US_PER_DAY) as i64;
        assert_eq!(
            st.due_days(),
            days.iter().map(|t| day(*t)).collect::<Vec<_>>()
        );
        // not due yet on the last day: nothing sealed there, the day stays
        let now = days[2] + hour + 60 * SEC;
        let rep = st.seal(now, usize::MAX).unwrap();
        assert_eq!(rep.spans, 2, "the first two days");
        assert_eq!(st.due_days(), [day(days[2])], "rows not due keep the day");
        // the next seal opens that day alone and seals nothing; one before
        // the day's first cut opens no file
        let v = visited();
        assert_eq!(st.seal(now, usize::MAX).unwrap(), Default::default());
        assert_eq!(visited() - v, 1);
        assert_eq!(
            st.seal(days[2] + 60 * SEC, usize::MAX).unwrap(),
            Default::default()
        );
        assert_eq!(visited() - v, 1);
        assert_eq!(st.due_days(), [day(days[2])]);
        // 17 minutes on: its span is sealed; its journal waits for the day's end
        let rep = st.seal(now + 16 * 60 * SEC, usize::MAX).unwrap();
        assert_eq!((rep.spans, rep.rows), (1, 5));
        assert_eq!(
            st.due_days(),
            [day(days[2])],
            "entries to pack keep the day"
        );
        // the next day: everything is done; a further seal opens no file
        let rep = st.seal(days[2] + US_PER_DAY, usize::MAX).unwrap();
        assert_eq!((rep.spans, rep.entries), (0, 5));
        assert!(st.due_days().is_empty());
        let v = visited();
        assert_eq!(st.seal(FAR, usize::MAX).unwrap(), Default::default());
        assert_eq!(visited(), v, "no day visited");
        // a late row puts its day back, and it is sealed
        st.write(&[float(1, days[0] + hour + 30 * SEC, 2.0)])
            .unwrap();
        assert_eq!(st.due_days(), [day(days[0])]);
        let rep = st.seal(FAR, usize::MAX).unwrap();
        assert_eq!((rep.spans, rep.rows), (1, 1));
        assert!(st.due_days().is_empty());
        // a day of rows that do not decode leaves the set at its first seal
        st.write(&[garbage(1, days[1] + hour + 40 * SEC)]).unwrap();
        let rep = st.seal(FAR, usize::MAX).unwrap();
        assert_eq!((rep.spans, rep.rows, rep.entries), (0, 0, 1));
        assert!(st.due_days().is_empty());
        // reopened: the set is read from the index (Task 11), with the day
        // of the row that does not decode, which stays there (once per open)
        st.write(&[float(1, days[2] + 2 * hour, 3.0)]).unwrap();
        drop(st);
        let st = Store::open(&dir).unwrap();
        assert_eq!(st.due_days(), [day(days[1]), day(days[2])]);
        st.seal(FAR, usize::MAX).unwrap();
        assert!(st.due_days().is_empty());
        drop(st);
        let st = Store::open(&dir).unwrap();
        assert_eq!(
            st.due_days(),
            [day(days[1])],
            "the row that does not decode"
        );
        let v = visited();
        st.seal(FAR, usize::MAX).unwrap();
        assert_eq!(visited() - v, 1);
        assert!(st.due_days().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    fn opened() -> u64 {
        super::super::DAY_FILES_OPENED.with(std::cell::Cell::get)
    }

    /// Task 11: the set of days with work lives in the index; a store opens
    /// without opening a day file, and finds the set as it was.
    #[test]
    fn open_reads_no_day_file() {
        let dir = temp("due-open");
        let st = Store::open(&dir).unwrap();
        let days: Vec<u64> = (0..3).map(|d| BASE + d * US_PER_DAY).collect();
        for d in &days {
            st.write(&[float(1, d + SEC, 1.0)]).unwrap();
        }
        // the first day sealed and packed whole: it leaves the set
        st.seal(days[1], usize::MAX).unwrap();
        let day = |t: u64| (t / US_PER_DAY) as i64;
        let want = [day(days[1]), day(days[2])];
        assert_eq!(st.due_days(), want);
        drop(st);
        let n = opened();
        let st = Store::open(&dir).unwrap();
        assert_eq!(opened() - n, 0, "open reads no day file");
        assert_eq!(st.due_days(), want);
        assert_eq!(st.persisted_due(), want);
        // sealed whole: the index forgets them, and so does the next open
        st.seal(FAR, usize::MAX).unwrap();
        assert!(st.persisted_due().is_empty());
        drop(st);
        let n = opened();
        let st = Store::open(&dir).unwrap();
        assert_eq!(opened() - n, 0);
        assert!(st.due_days().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Task 11: a crash after the index commit of a write and before its
    /// day commits leaves the day due (a day due with nothing to do is
    /// dropped by the next seal).
    #[test]
    fn a_crash_between_the_index_and_the_day_leaves_the_day_due() {
        let dir = temp("due-crash");
        let st = Store::open(&dir).unwrap();
        st.write(&[float(1, BASE + SEC, 1.0)]).unwrap();
        st.seal(FAR, usize::MAX).unwrap();
        assert!(st.due_days().is_empty());
        super::super::FAIL_AFTER_INDEX.with(|f| f.set(true));
        let r = st.write(&[
            float(1, BASE + 2 * SEC, 2.0),
            float(1, BASE + US_PER_DAY + SEC, 3.0),
        ]);
        super::super::FAIL_AFTER_INDEX.with(|f| f.set(false));
        assert!(r.is_err(), "{r:?}");
        drop(st);
        let st = Store::open(&dir).unwrap();
        let d0 = (BASE / US_PER_DAY) as i64;
        assert_eq!(st.due_days(), [d0, d0 + 1]);
        assert_eq!(st.persisted_due(), [d0, d0 + 1]);
        let rep = st.seal(FAR, usize::MAX).unwrap();
        assert_eq!((rep.spans, rep.rows), (0, 0), "nothing was written");
        assert!(st.due_days().is_empty());
        assert!(st.persisted_due().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Task 11: a day with work is never missing from the index, after a
    /// write, a seal, a purge or the removal of a day; a removed day leaves
    /// it.
    #[test]
    fn days_with_work_are_never_missing_from_the_index() {
        let dir = temp("due-invariant");
        let st = Store::open(&dir).unwrap();
        let check = |st: &Store, what: &str| {
            let due = st.persisted_due();
            for d in st.days_with_work() {
                assert!(due.contains(&d), "{what}: day {d} has work, due {due:?}");
            }
            for d in st.due_days() {
                assert!(due.contains(&d), "{what}: day {d} due in memory, {due:?}");
            }
        };
        let hour = 3_600 * SEC;
        let days: Vec<u64> = (0..4).map(|d| BASE + d * US_PER_DAY).collect();
        let d0 = (BASE / US_PER_DAY) as i64;
        for d in &days {
            st.write(&[float(1, d + SEC, 1.0), float(2, d + hour, 2.0)])
                .unwrap();
        }
        check(&st, "write");
        // the first two days sealed, the third one in part
        st.seal(days[2] + SEC + 20 * 60 * SEC, usize::MAX).unwrap();
        check(&st, "seal");
        assert_eq!(st.persisted_due(), [d0 + 2, d0 + 3]);
        // series 1 of the third day purged: series 2 is left there
        st.purge(Some(1), days[2], days[2] + 2 * SEC).unwrap();
        check(&st, "purge of a series");
        assert_eq!(st.persisted_due(), [d0 + 2, d0 + 3]);
        // the fourth day purged whole: its file and its record go
        st.purge(None, days[3], days[3] + US_PER_DAY - 1).unwrap();
        check(&st, "purge of a day");
        assert_eq!(st.persisted_due(), [d0 + 2]);
        // a late row into the first day, then the oldest day dropped
        st.write(&[float(1, days[0] + 2 * SEC, 3.0)]).unwrap();
        check(&st, "late row");
        assert_eq!(st.persisted_due(), [d0, d0 + 2]);
        assert_eq!(st.drop_oldest_day().unwrap().map(|x| x.0), Some(d0));
        check(&st, "oldest day dropped");
        assert_eq!(st.persisted_due(), [d0 + 2]);
        st.seal(FAR, usize::MAX).unwrap();
        check(&st, "seal of everything");
        assert!(st.persisted_due().is_empty());
        drop(st);
        let st = Store::open(&dir).unwrap();
        assert!(st.due_days().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Task 11: a store of format 2 written before the set was kept in the
    /// index (or an index restored from a backup, which does not carry it)
    /// finds the set in the day files once and records it.
    #[test]
    fn a_store_without_the_table_is_scanned_once() {
        let dir = temp("due-fallback");
        let st = Store::open(&dir).unwrap();
        let days: Vec<u64> = (0..3).map(|d| BASE + d * US_PER_DAY).collect();
        for d in &days {
            st.write(&[float(1, d + SEC, 1.0)]).unwrap();
        }
        st.seal(days[1], usize::MAX).unwrap();
        drop(st);
        {
            const DUE: redb::TableDefinition<i64, ()> = redb::TableDefinition::new("due");
            let index = redb::Database::create(dir.join("v2/index.redb")).unwrap();
            let w = index.begin_write().unwrap();
            w.delete_table(DUE).unwrap();
            w.commit().unwrap();
        }
        let d0 = (BASE / US_PER_DAY) as i64;
        // a day file that does not open: recorded as due, never left out
        let bad = d0 + 5;
        let name = crate::time::day_name(bad);
        std::fs::write(
            dir.join("v2/days").join(format!("{name}.redb")),
            b"not a redb file",
        )
        .unwrap();
        let n = opened();
        let st = Store::open(&dir).unwrap();
        assert_eq!(opened() - n, 3, "each day file that opens looked at once");
        assert_eq!(st.due_days(), [d0 + 1, d0 + 2, bad]);
        assert_eq!(st.persisted_due(), [d0 + 1, d0 + 2, bad]);
        drop(st);
        let n = opened();
        let st = Store::open(&dir).unwrap();
        assert_eq!(opened() - n, 0, "the second open reads the index alone");
        assert_eq!(st.due_days(), [d0 + 1, d0 + 2, bad]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Task 11 fix: a day whose file is not removed (an error other than
    /// "not found") stays in the set and in the index alike.
    #[cfg(unix)]
    #[test]
    fn a_day_whose_file_is_not_removed_stays_due() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp("due-remove-fails");
        let st = Store::open(&dir).unwrap();
        st.write(&[float(1, BASE + SEC, 1.0)]).unwrap();
        let d0 = (BASE / US_PER_DAY) as i64;
        let days = dir.join("v2/days");
        let mode = |m| std::fs::set_permissions(&days, std::fs::Permissions::from_mode(m));
        mode(0o555).unwrap();
        let r = st.purge(None, BASE, BASE + US_PER_DAY - 1);
        mode(0o755).unwrap();
        assert!(r.is_err(), "{r:?}");
        assert_eq!(st.due_days(), [d0]);
        assert_eq!(st.persisted_due(), [d0]);
        st.purge(None, BASE, BASE + US_PER_DAY - 1).unwrap();
        assert!(st.due_days().is_empty());
        assert!(st.persisted_due().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Task 11: a seal that finds a day empty while a write into it has
    /// committed the index and not yet the day does not take the day out of
    /// the index (the write's rows would be missing from it after a crash).
    #[test]
    fn a_seal_between_the_commits_of_a_write_keeps_the_day_in_the_index() {
        use std::sync::{mpsc, Arc};
        let dir = temp("due-race");
        let st = Store::open(&dir).unwrap();
        let d0 = (BASE / US_PER_DAY) as i64;
        // the day recorded due without a file (a crash after the index commit)
        super::super::FAIL_AFTER_INDEX.with(|f| f.set(true));
        assert!(st.write(&[float(1, BASE + SEC, 1.0)]).is_err());
        super::super::FAIL_AFTER_INDEX.with(|f| f.set(false));
        drop(st);
        let st = Arc::new(Store::open(&dir).unwrap());
        assert_eq!(st.due_days(), [d0]);
        let (at_index, wait_index) = mpsc::channel();
        let (go, wait_go) = mpsc::channel::<()>();
        let writer = {
            let st = st.clone();
            std::thread::spawn(move || {
                super::super::AFTER_INDEX.with(|h| {
                    *h.borrow_mut() = Some(Box::new(move |_: &Store| {
                        at_index.send(()).unwrap();
                        wait_go.recv().unwrap();
                    }));
                });
                st.write(&[float(1, BASE + 2 * SEC, 2.0)]).unwrap();
            })
        };
        wait_index.recv().unwrap();
        // the seal finds no file for the day while the write waits, and
        // reaches `leave` (which waits for the journal the write holds)
        // before the write goes on: no sleep, the order is fixed
        let (at_leave, wait_leave) = mpsc::channel();
        let sealer = {
            let st = st.clone();
            std::thread::spawn(move || {
                super::BEFORE_LEAVE.with(|h| {
                    *h.borrow_mut() = Some(Box::new(move |_: &Store| {
                        at_leave.send(()).unwrap();
                    }));
                });
                st.seal(FAR, usize::MAX).unwrap();
                super::BEFORE_LEAVE.with(|h| h.borrow().is_none())
            })
        };
        wait_leave.recv().unwrap();
        go.send(()).unwrap();
        writer.join().unwrap();
        assert!(sealer.join().unwrap(), "the seal reached `leave`");
        assert_eq!(st.persisted_due(), [d0], "the write's day stays recorded");
        assert_eq!(st.due_days(), [d0]);
        drop(st);
        let st = Store::open(&dir).unwrap();
        assert_eq!(st.due_days(), [d0]);
        let rep = st.seal(FAR, usize::MAX).unwrap();
        assert_eq!((rep.spans, rep.rows), (1, 1));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Task 9 fix (a): one day whose seal fails does not stop the seal of
    /// later days; the call answers the failure, the day keeps its rows and
    /// is sealed by a later call.
    #[test]
    fn a_day_that_fails_does_not_stop_later_days() {
        let dir = temp("seal-day-fails");
        let st = Store::open(&dir).unwrap();
        let day2 = BASE + US_PER_DAY;
        st.write(&[float(1, BASE + SEC, 1.0), float(1, day2 + SEC, 2.0)])
            .unwrap();
        let d1 = (BASE / US_PER_DAY) as i64;
        super::FAIL_DAY.with(|f| f.set(Some(d1)));
        let r = st.seal(FAR, usize::MAX);
        super::FAIL_DAY.with(|f| f.set(None));
        assert!(r.is_err(), "{r:?}");
        let blocks: Vec<i64> = st.dump().into_iter().map(|b| b.0).collect();
        assert_eq!(blocks, [d1 + 1], "the later day sealed");
        assert_eq!(st.due_days(), [d1], "the day that failed stays");
        let rep = st.seal(FAR, usize::MAX).unwrap();
        assert_eq!((rep.spans, rep.rows), (1, 1));
        assert!(st.due_days().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Task 9 fix (g): a day purged and written again while a seal looks
    /// at it is not taken out of the set by that seal (the new write has
    /// another number than the one the seal saw: no ABA).
    #[test]
    fn a_day_written_again_while_a_seal_looks_stays_in_the_set() {
        let dir = temp("seal-aba");
        let st = Store::open(&dir).unwrap();
        st.write(&[float(1, BASE + SEC, 1.0)]).unwrap();
        let d1 = (BASE / US_PER_DAY) as i64;
        // the day is sealed and packed whole, so the seal takes it out; in
        // that moment another thread purges it and writes it again
        super::BEFORE_LEAVE.with(|h| {
            *h.borrow_mut() = Some(Box::new(|st: &Store| {
                st.purge(None, 0, u64::MAX).unwrap();
                st.write(&[float(1, BASE + 2 * SEC, 2.0)]).unwrap();
            }));
        });
        let rep = st.seal(FAR, usize::MAX).unwrap();
        assert_eq!((rep.spans, rep.rows), (1, 1));
        assert!(super::BEFORE_LEAVE.with(|h| h.borrow().is_none()), "it ran");
        assert_eq!(st.due_days(), [d1], "the new write keeps the day");
        let rep = st.seal(FAR, usize::MAX).unwrap();
        assert_eq!((rep.spans, rep.rows), (1, 1));
        assert_eq!(scan_all(&st, 1, 0, FAR).len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Ruling 2 (Task 9): a block that does not decode (a newer broker's,
    /// or a damaged one) stops neither the seal of its day nor that of later
    /// days: its span stays as it is, its late tail rows stay in the tail.
    #[test]
    fn a_block_that_does_not_decode_is_passed_over() {
        let dir = temp("seal-bad-block");
        let st = Store::open(&dir).unwrap();
        let day2 = BASE + US_PER_DAY;
        let rows: Vec<NewRow> = (1..=5)
            .flat_map(|i| [float(1, BASE + i * SEC, 1.0), float(2, BASE + i * SEC, 2.0)])
            .collect();
        st.write(&rows).unwrap();
        assert_eq!(st.seal(FAR, usize::MAX).unwrap().spans, 2);
        let d1 = (BASE / US_PER_DAY) as i64;
        spoil_block(&st, d1, (1, BASE));
        let blocks = st.dump();
        // late rows into both spans, and rows of the next day
        st.write(&[
            float(1, BASE + 30 * SEC, 9.0),
            float(2, BASE + 30 * SEC, 9.0),
            float(1, day2 + SEC, 3.0),
        ])
        .unwrap();
        let rep = st.seal(FAR, usize::MAX).unwrap();
        assert_eq!((rep.spans, rep.rows), (2, 2), "series 2 and the next day");
        assert_eq!(st.count(super::TAIL), 1, "the late row of the bad span");
        let kept: Vec<_> = st.dump().into_iter().filter(|b| b.1 == (1, BASE)).collect();
        assert_eq!(kept, blocks[..1].to_vec(), "the bad block as it was");
        assert_eq!(scan_all(&st, 2, BASE, BASE + SPAN_US).len(), 6);
        assert_eq!(scan_all(&st, 1, day2, FAR).len(), 1);
        // and again: nothing to commit, no error
        let commits = super::SEAL_COMMITS.with(std::cell::Cell::get);
        let rep = st.seal(FAR, usize::MAX).unwrap();
        assert_eq!((rep.spans, rep.rows), (0, 0));
        assert_eq!(super::SEAL_COMMITS.with(std::cell::Cell::get), commits);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The rows of `series` 1 Hz from `start` for `secs` seconds, as
    /// `(t, value)`, written and sealed.
    fn sealed_secs(st: &Store, series: u32, start: u64, secs: u64) {
        st.write(
            &(0..secs)
                .map(|i| float(series, start + i * SEC, i as f64))
                .collect::<Vec<_>>(),
        )
        .unwrap();
        st.seal(FAR, usize::MAX).unwrap();
    }

    /// Final review C1: a block that does not decode is passed over by
    /// `scan` (one warning per call) and the tail rows of its span still
    /// come in their place; a head that does not decode changes nothing for
    /// `scan` (it reads blocks); a head without its block is passed over.
    #[test]
    fn scan_passes_over_blocks_that_do_not_read() {
        let dir = temp("read-bad-scan");
        let st = Store::open(&dir).unwrap();
        let d = (BASE / US_PER_DAY) as i64;
        // four spans of series 1
        sealed_secs(&st, 1, BASE, 4 * 900);
        let all = scan_all(&st, 1, 0, FAR);
        assert_eq!(all.len(), 3600);
        // late tail rows in the second span, at new times
        let late: Vec<NewRow> = [100, 500]
            .iter()
            .map(|i| float(1, BASE + SPAN_US + i * SEC + 1, -1.0))
            .collect();
        st.write(&late).unwrap();
        spoil_block(&st, d, (1, BASE + SPAN_US));
        spoil_head(&st, d, (1, BASE + 2 * SPAN_US));
        remove_block(&st, d, (1, BASE + 3 * SPAN_US));
        let in_span = |t: u64, k: u64| t >= BASE + k * SPAN_US && t < BASE + (k + 1) * SPAN_US;
        let mut want: Rows = all
            .iter()
            .filter(|(t, _)| !in_span(*t, 1) && !in_span(*t, 3))
            .cloned()
            .collect();
        want.extend(late.iter().map(|r| (r.1, r.2.clone())));
        want.sort_by_key(|r| r.0);
        let w = warnings();
        let got = scan_all(&st, 1, 0, FAR);
        assert_eq!(warnings() - w, 1, "one warning per call");
        assert_eq!(got.len(), 1800 + 2);
        assert!(got == want, "the late rows in their place, in time order");
        // a range inside the bad span: its tail rows alone
        let inner = scan_all(&st, 1, BASE + SPAN_US, BASE + 2 * SPAN_US - 1);
        assert_eq!(
            inner.iter().map(|r| r.0).collect::<Vec<_>>(),
            [late[0].1, late[1].1]
        );
        // the blocks are kept as they were
        assert_eq!(st.count(super::BLOCKS), 3);
        assert_eq!(st.count(super::HEADS), 4);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Final review C1: `edge` reads the next block inward, the tail or the
    /// next day when the outermost block does not decode, is gone, or has
    /// a head that does not decode (its block is read then); the edges are
    /// the ends of a scan.
    #[test]
    fn edge_passes_over_blocks_that_do_not_read() {
        let dir = temp("read-bad-edge");
        let st = Store::open(&dir).unwrap();
        let d = (BASE / US_PER_DAY) as i64;
        let day2 = BASE + US_PER_DAY;
        let ends = |st: &Store, s: u32| {
            let all = scan_all(st, s, 0, FAR);
            let (first, last) = edges(st, s);
            assert!(
                first[..] == all[..1] && last[..] == all[all.len() - 1..],
                "series {s}: edges are the ends of a scan"
            );
            (first[0].0, last[0].0)
        };
        // series 1: three spans; the first does not decode, the last is gone
        sealed_secs(&st, 1, BASE, 3 * 900);
        spoil_block(&st, d, (1, BASE));
        remove_block(&st, d, (1, BASE + 2 * SPAN_US));
        let w = warnings();
        assert_eq!(st.edge(1, false).unwrap().unwrap().t, BASE + SPAN_US);
        assert_eq!(warnings() - w, 1);
        assert_eq!(
            st.edge(1, true).unwrap().unwrap().t,
            BASE + 2 * SPAN_US - SEC
        );
        assert_eq!(ends(&st, 1), (BASE + SPAN_US, BASE + 2 * SPAN_US - SEC));
        // series 2: the outer heads do not decode, their blocks answer
        sealed_secs(&st, 2, BASE, 3 * 900);
        spoil_head(&st, d, (2, BASE));
        spoil_head(&st, d, (2, BASE + 2 * SPAN_US));
        assert_eq!(ends(&st, 2), (BASE, BASE + 3 * SPAN_US - SEC));
        // a tail row further out than the block of a bad head wins
        st.write(&[float(2, BASE + 3 * SPAN_US + SEC, 5.0)])
            .unwrap();
        assert_eq!(ends(&st, 2).1, BASE + 3 * SPAN_US + SEC);
        // series 3: only a bad block in its newest day, a tail row inside
        // it; and a day before with good blocks
        sealed_secs(&st, 3, BASE, 900);
        sealed_secs(&st, 3, day2, 900);
        spoil_block(&st, d + 1, (3, day2));
        st.write(&[float(3, day2 + 10 * SEC + 1, 1.0)]).unwrap();
        assert_eq!(ends(&st, 3), (BASE, day2 + 10 * SEC + 1));
        // the tail row gone: the newest day has nothing that reads, the day
        // before answers
        st.purge(Some(3), day2 + 10 * SEC + 1, day2 + 10 * SEC + 1)
            .unwrap();
        // series 1: 2, series 2: 3 and its late row's span, series 3: 2
        assert_eq!(st.count(super::BLOCKS), 2 + 4 + 2, "the bad block is kept");
        assert_eq!(ends(&st, 3), (BASE, BASE + SPAN_US - SEC));
        // a series whose only block is gone: no edge, no error
        sealed_secs(&st, 4, BASE, 10);
        remove_block(&st, d, (4, BASE));
        assert_eq!(st.edge(4, true).unwrap(), None);
        assert_eq!(st.edge(4, false).unwrap(), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
