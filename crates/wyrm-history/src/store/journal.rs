//! The change journal packed into journal blocks, and the feed's reads over
//! blocks and the `changes` table (ADR 0053, "Journal").
//!
//! [`Store::seal`](super::Store::seal) packs the lowest `changes` entries of
//! a day file into journal blocks of [`JOURNAL_BLOCK`] entries, keyed by
//! their first `seq`, while that many are left, and the rest once the day
//! has ended. Numbers only grow and a pack moves its entries in one
//! transaction, so in one day file every packed number is below every number
//! left in `changes`: a day's entries in `seq` order are its blocks in key
//! order, then its `changes`.

use super::blocks::{spent, BLOCKS};
use super::{db, decode_row, encode_row, Result, Row, SealReport, CHANGES, TAIL};
use crate::block::{self, span_start};
use crate::jblock::{self, JOURNAL_BLOCK};
use redb::{
    Database, ReadOnlyTable, ReadTransaction, ReadableDatabase, ReadableTable,
    ReadableTableMetadata, TableDefinition, TableError, WriteTransaction,
};
use std::collections::HashMap;
use tracing::warn;

/// Day file: journal blocks, first `seq` → [`jblock`](crate::jblock) bytes.
pub(super) const JOURNAL: TableDefinition<u64, &[u8]> = TableDefinition::new("journal");

/// `def` in a read transaction; `None` when the file has no such table.
fn open<K: redb::Key + 'static, V: redb::Value + 'static>(
    r: &ReadTransaction,
    def: TableDefinition<'static, K, V>,
) -> Result<Option<ReadOnlyTable<K, V>>> {
    match r.open_table(def) {
        Ok(t) => Ok(Some(t)),
        Err(TableError::TableDoesNotExist(_)) => Ok(None),
        Err(e) => Err(db(e)),
    }
}

/// Whether `n` entries left in `changes` are to be packed: a block's worth,
/// or any once the day has `ended`.
fn to_pack(n: u64, ended: bool) -> bool {
    n > 0 && (ended || usize::try_from(n).map_or(true, |n| n >= JOURNAL_BLOCK))
}

/// Whether a day file has entries to pack, read without a write
/// transaction.
pub(super) fn has_work(h: &Database, ended: bool) -> Result<bool> {
    let r = h.begin_read().map_err(db)?;
    let Some(c) = open(&r, CHANGES)? else {
        return Ok(false);
    };
    Ok(to_pack(c.len().map_err(db)?, ended))
}

/// Pack the lowest `changes` entries of a day file into journal blocks in
/// the caller's transaction: [`JOURNAL_BLOCK`] at a time while that many are
/// left, then the rest when the day has `ended`. Each entry packed counts
/// in `report.entries`; packing stops before a block once the call's budget
/// is spent (see [`spent`]): `true` then, with entries left to pack.
pub(super) fn pack(
    txn: &WriteTransaction,
    ended: bool,
    budget: u64,
    report: &mut SealReport,
) -> Result<bool> {
    let mut changes = txn.open_table(CHANGES).map_err(db)?;
    if !to_pack(changes.len().map_err(db)?, ended) {
        return Ok(false);
    }
    let mut journal = txn.open_table(JOURNAL).map_err(db)?;
    let mut entries = Vec::new();
    loop {
        if spent(report, budget) {
            return Ok(true);
        }
        entries.clear();
        for item in changes.iter().map_err(db)?.take(JOURNAL_BLOCK) {
            let (k, v) = item.map_err(db)?;
            let (series, t) = v.value();
            entries.push((k.value(), series, t));
        }
        let Some(&(first, ..)) = entries.first() else {
            return Ok(false);
        };
        journal
            .insert(first, jblock::encode(&entries)?.as_slice())
            .map_err(db)?;
        // one `remove` per entry, as the seal of the tail does
        for (seq, ..) in &entries {
            changes.remove(*seq).map_err(db)?;
        }
        report.entries = report
            .entries
            .saturating_add(u64::try_from(entries.len()).unwrap_or(u64::MAX));
        if !to_pack(changes.len().map_err(db)?, ended) {
            return Ok(false);
        }
    }
}

/// Decoded rows of the blocks one feed read looked up, by `(series, span)`
/// (day files are whole spans, so the key is unique across them), with no
/// rows for a block that is not there (counted as one row, so that the caps
/// bound the keys of purged spans too). The entries of one flush are of many
/// series at almost one `t`, so the rows of one block are seldom next to
/// each other in `seq` order: keeping only the last block would decode a
/// block per row.
#[derive(Default)]
pub(super) struct BlockCache {
    blocks: HashMap<(u32, u64), Vec<Row>>,
    /// Decoded rows kept, and the stored bytes of their blocks.
    rows: usize,
    bytes: usize,
    /// A block that does not decode was reported in this read.
    warned: bool,
}

/// The most decoded rows a [`BlockCache`] keeps (about 73 blocks of 1 Hz)
/// and the most stored bytes of their blocks (large values: strings,
/// tables): a block that would pass either starts the cache again empty.
const CACHE_ROWS: usize = 1 << 16;
const CACHE_BLOCK_BYTES: usize = 8 << 20;

/// One day file's journal and rows, all read in one read transaction (a
/// seal that commits between two reads cannot move an entry or a row out
/// of sight).
pub(super) struct DayJournal {
    journal: Option<ReadOnlyTable<u64, &'static [u8]>>,
    changes: Option<ReadOnlyTable<u64, (u32, u64)>>,
    tail: Option<ReadOnlyTable<(u32, u64), &'static [u8]>>,
    blocks: Option<ReadOnlyTable<(u32, u64), &'static [u8]>>,
}

impl DayJournal {
    pub(super) fn open(h: &Database) -> Result<Self> {
        let r = h.begin_read().map_err(db)?;
        Ok(Self {
            journal: open(&r, JOURNAL)?,
            changes: open(&r, CHANGES)?,
            tail: open(&r, TAIL)?,
            blocks: open(&r, BLOCKS)?,
        })
    }

    /// Call `f` with each entry `(seq, series, t)` with `after < seq <=
    /// bound`, in `seq` order, until it returns `false`: `false` then.
    /// `buf` holds a decoded journal block.
    pub(super) fn entries(
        &self,
        after: u64,
        bound: u64,
        buf: &mut Vec<(u64, u32, u64)>,
        mut f: impl FnMut(u64, u32, u64) -> Result<bool>,
    ) -> Result<bool> {
        let Some(from) = after.checked_add(1).filter(|from| *from <= bound) else {
            return Ok(true);
        };
        if let Some(j) = &self.journal {
            // the last block that starts at or below `after` may hold numbers above it
            let mut start = from;
            if let Some(item) = j.range(..=after).map_err(db)?.next_back() {
                let (k, v) = item.map_err(db)?;
                if jblock::last_seq(v.value())? > after {
                    start = k.value();
                }
            }
            for item in j.range(start..=bound).map_err(db)? {
                let (_, v) = item.map_err(db)?;
                buf.clear();
                jblock::decode(v.value(), buf)?;
                for &(seq, series, t) in buf.iter() {
                    if seq > after && seq <= bound && !f(seq, series, t)? {
                        return Ok(false);
                    }
                }
            }
        }
        if let Some(c) = &self.changes {
            for item in c.range(from..=bound).map_err(db)? {
                let (k, v) = item.map_err(db)?;
                let (series, t) = v.value();
                if !f(k.value(), series, t)? {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    /// The current row of `(series, t)` with its stored bytes (canonical
    /// CBOR `[v, q]`): from the tail when it holds the key (`None` when that
    /// row does not decode, as before blocks), else from the block of its
    /// span; `None` when it is in neither (purged) or its block does not
    /// decode (a warning, once per read).
    pub(super) fn row(
        &self,
        series: u32,
        t: u64,
        cache: &mut BlockCache,
    ) -> Result<Option<(Row, usize)>> {
        if let Some(tail) = &self.tail {
            if let Some(bytes) = tail.get((series, t)).map_err(db)? {
                let bytes = bytes.value();
                return Ok(decode_row(t, bytes).map(|row| (row, bytes.len())));
            }
        }
        let key = (series, span_start(t));
        if !cache.blocks.contains_key(&key) {
            let (mut rows, mut size) = (Vec::new(), 0);
            if let Some(blocks) = &self.blocks {
                if let Some(bytes) = blocks.get(key).map_err(db)? {
                    size = bytes.value().len();
                    if let Err(e) = block::decode(bytes.value(), &mut rows) {
                        // its rows are read as missing (as purged ones): the
                        // feed goes on past them; once per read in the log
                        rows.clear();
                        if !cache.warned {
                            cache.warned = true;
                            warn!(series, span = key.1, "history feed: a block does not decode, its rows are passed over: {e}");
                        }
                    }
                }
            }
            let weight = rows.len().max(1);
            if cache.rows + weight > CACHE_ROWS || cache.bytes + size > CACHE_BLOCK_BYTES {
                cache.blocks.clear();
                (cache.rows, cache.bytes) = (0, 0);
            }
            cache.rows += weight;
            cache.bytes += size;
            cache.blocks.insert(key, rows);
        }
        let Some(rows) = cache.blocks.get(&key) else {
            return Ok(None);
        };
        Ok(rows
            .binary_search_by_key(&t, |r| r.t)
            .ok()
            .and_then(|i| rows.get(i))
            .map(|row| (row.clone(), encode_row(&row.v, row.q).len())))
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
    use super::super::blocks::tests::{write_secs, FAR, SEC};
    use super::super::tests::temp;
    use super::super::CHANGES;
    use super::{BlockCache, DayJournal, CACHE_ROWS, JOURNAL};
    use crate::block::tests::BASE;
    use crate::store::{encode_row, ChangeLimit, NewRow, Store};
    use crate::time::US_PER_DAY;
    use redb::{ReadableDatabase, ReadableTableMetadata, TableDefinition, TableError};
    use wyrm_core::{Quality, Value};

    /// One row of the feed: `seq`, series, `t` and the row's stored bytes
    /// (equal bytes are equal values, NaN and -0.0 included).
    type Entry = (u64, u32, u64, Vec<u8>);
    /// A feed read batch after batch: its rows and every `next`.
    type Feed = (Vec<Entry>, Vec<u64>);

    /// The feed from `from`, following `next`, at most `batches` reads.
    fn feed(
        st: &Store,
        from: u64,
        limit: ChangeLimit,
        want: fn(u32) -> bool,
        batches: usize,
    ) -> Feed {
        let (mut rows, mut nexts) = (Vec::new(), Vec::new());
        let mut after = from;
        for _ in 0..batches {
            let b = st.changes(after, limit, want).unwrap();
            nexts.push(b.next);
            rows.extend(
                b.rows
                    .into_iter()
                    .map(|c| (c.seq, c.series, c.row.t, encode_row(&c.row.v, c.row.q))),
            );
            if b.next == after {
                break;
            }
            after = b.next;
        }
        (rows, nexts)
    }

    /// The feeds of `st` under several bounds, filters and cursors.
    fn feeds(st: &Store) -> Vec<Feed> {
        let mid = st.last_seq() / 2 + 17;
        let big = ChangeLimit {
            rows: 500,
            bytes: 64 << 10,
        };
        let tiny = ChangeLimit { rows: 50, bytes: 1 };
        let seven = ChangeLimit {
            rows: 7,
            bytes: usize::MAX,
        };
        vec![
            feed(st, 0, big, |_| true, usize::MAX),
            feed(st, 0, big, |s| s == 2, usize::MAX),
            feed(st, mid, big, |s| s != 1, usize::MAX),
            feed(st, 0, tiny, |_| true, 300),
            feed(st, mid, tiny, |s| s == 3, 300),
            feed(st, 4_090, seven, |_| true, 200),
        ]
    }

    fn same(before: &[Feed], after: &[Feed]) {
        assert_eq!(before.len(), after.len());
        for (i, (b, a)) in before.iter().zip(after).enumerate() {
            assert!(b.1 == a.1, "feed {i}: the cursors differ");
            assert_eq!(b.0.len(), a.0.len(), "feed {i}");
            assert!(b.0 == a.0, "feed {i}: the rows differ");
        }
    }

    /// Entries of a `u64`-keyed table in every day file.
    pub(crate) fn count<V: redb::Value + 'static>(
        st: &Store,
        def: TableDefinition<'static, u64, V>,
    ) -> u64 {
        st.days()
            .into_iter()
            .map(|day| {
                let h = st.day(day, false).unwrap().unwrap();
                let r = h.begin_read().unwrap();
                match r.open_table(def) {
                    Ok(t) => t.len().unwrap(),
                    Err(TableError::TableDoesNotExist(_)) => 0,
                    Err(e) => panic!("{e}"),
                }
            })
            .sum()
    }

    fn float(s: u32, t: u64, v: f64) -> NewRow {
        (s, t, encode_row(&Value::Float(v), Quality::Good))
    }

    #[test]
    fn changes_are_the_same_before_and_after_seal() {
        let dir = temp("journal-feed");
        let st = Store::open(&dir).unwrap();
        let day2 = BASE + US_PER_DAY;
        // the last 2 h of one day and the first 2 h of the next, 3 series at
        // 1 Hz: numbers 1..=21 600 in the first day, the rest in the second
        write_secs(&st, day2 - 2 * 3_600 * SEC, 4 * 3_600);
        assert_eq!(st.last_seq(), 43_200);
        let before = feeds(&st);
        assert_eq!(before[0].0.len(), 43_200);
        // a seal inside the second day: the first day is packed whole (the
        // last block short), the second in whole blocks only
        let rep = st.seal(day2 + 3_600 * SEC, usize::MAX).unwrap();
        assert!(rep.spans > 0 && rep.rows > 0, "{rep:?}");
        assert_eq!(count(&st, JOURNAL), 6 + 5);
        assert_eq!(count(&st, CHANGES), 21_600 - 5 * 4_096);
        same(&before, &feeds(&st));
        // late rows into sealed spans of both days (one at a time that is
        // there), one into a span still in the tail, new rows of the second day
        let there = st.read(1, day2 - 3_600 * SEC, u64::MAX, 1).unwrap()[0].t;
        let mut rows = vec![
            (
                1,
                there,
                encode_row(&Value::Str("late".into()), Quality::Bad),
            ),
            float(2, day2 - 3_600 * SEC + 500_000, -2.5),
            float(3, day2 + 90 * 60 * SEC + 500_000, 3.5),
            float(1, day2 + 3 * 3_600 * SEC - SEC, 9.0),
        ];
        rows.extend((0..5_000).map(|i| float(2, day2 + 2 * 3_600 * SEC + i * SEC, 1.0)));
        st.write(&rows).unwrap();
        let before = feeds(&st);
        assert_eq!(before[0].0.len(), 43_200 + 5_004);
        st.seal(FAR, usize::MAX).unwrap();
        assert_eq!(count(&st, CHANGES), 0);
        same(&before, &feeds(&st));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_late_row_after_sealing_comes_again_in_the_feed() {
        let dir = temp("journal-late");
        let st = Store::open(&dir).unwrap();
        let rows: Vec<NewRow> = (1..=10)
            .map(|i| float(1, BASE + i * SEC, i as f64))
            .collect();
        st.write(&rows).unwrap();
        st.seal(FAR, usize::MAX).unwrap();
        assert_eq!((count(&st, JOURNAL), count(&st, CHANGES)), (1, 0));
        let cursor = st.last_seq();
        assert_eq!(cursor, 10);
        // one late row at a time that is there (that of number 3), one at a new time
        let new = encode_row(&Value::Str("late".into()), Quality::Uncertain);
        let other = encode_row(&Value::Int(-4), Quality::Good);
        st.write(&[
            (1, BASE + 3 * SEC, new.clone()),
            (1, BASE + 3 * SEC + 1, other.clone()),
        ])
        .unwrap();
        let all = ChangeLimit {
            rows: 100,
            bytes: usize::MAX,
        };
        for sealed in [false, true] {
            let (got, next) = feed(&st, cursor, all, |_| true, 10);
            assert_eq!(
                got,
                [
                    (11, 1, BASE + 3 * SEC, new.clone()),
                    (12, 1, BASE + 3 * SEC + 1, other.clone()),
                ],
                "sealed {sealed}"
            );
            assert_eq!(next.last(), Some(&12));
            // the old number answers with the current value
            let (from0, _) = feed(&st, 0, all, |_| true, 10);
            assert_eq!(from0.len(), 12, "sealed {sealed}");
            assert_eq!(from0[2], (3, 1, BASE + 3 * SEC, new.clone()));
            assert_eq!(
                from0[0],
                (
                    1,
                    1,
                    BASE + SEC,
                    encode_row(&Value::Float(1.0), Quality::Good)
                )
            );
            // a cursor inside the first journal block
            let (mid, _) = feed(&st, 5, all, |_| true, 10);
            assert_eq!(
                mid.iter().map(|e| e.0).collect::<Vec<_>>(),
                [6, 7, 8, 9, 10, 11, 12]
            );
            st.seal(FAR, usize::MAX).unwrap();
        }
        // the late numbers went into a block of their own in the old day
        assert_eq!((count(&st, JOURNAL), count(&st, CHANGES)), (2, 0));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn count_changes_is_the_same_before_and_after_seal() {
        let dir = temp("journal-count");
        let st = Store::open(&dir).unwrap();
        let day2 = BASE + US_PER_DAY;
        write_secs(&st, day2 - 2 * 3_600 * SEC, 4 * 3_600);
        // a late row into the first day after the second day's rows
        st.write(&[float(3, day2 - 7 * SEC + 1, 0.5)]).unwrap();
        let counts = |st: &Store| {
            let mut out = Vec::new();
            for day in st.days() {
                for after in [
                    0,
                    1,
                    4_095,
                    4_096,
                    10_000,
                    21_599,
                    21_600,
                    30_000,
                    43_200,
                    43_201,
                    u64::MAX,
                ] {
                    out.push(st.count_changes(day, after, |_| true).unwrap());
                    out.push(st.count_changes(day, after, |s| s == 2).unwrap());
                }
            }
            out
        };
        let before = counts(&st);
        assert_eq!(before[0], 21_601, "the first day from 0");
        st.seal(day2 + 3_600 * SEC, usize::MAX).unwrap();
        assert!(count(&st, JOURNAL) > 0 && count(&st, CHANGES) > 0);
        assert_eq!(counts(&st), before);
        st.seal(FAR, usize::MAX).unwrap();
        assert_eq!(count(&st, CHANGES), 0);
        assert_eq!(counts(&st), before);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A day whose only work is a full journal block gets its transaction;
    /// one that does not commit packs nothing; a short rest of a day that
    /// has not ended opens none.
    #[test]
    fn journal_only_work_is_packed_in_one_commit() {
        use super::super::blocks::{FAIL_BEFORE_COMMIT, SEAL_COMMITS};
        let dir = temp("journal-only");
        let st = Store::open(&dir).unwrap();
        // 5000 series at one instant: their span cannot be sealed four minutes later
        let rows: Vec<NewRow> = (1..=5_000)
            .map(|s| float(s, BASE + 16 * 60 * SEC, 1.0))
            .collect();
        st.write(&rows).unwrap();
        let now = BASE + 20 * 60 * SEC;
        let all = ChangeLimit {
            rows: 10_000,
            bytes: usize::MAX,
        };
        let before = feed(&st, 0, all, |_| true, 10);
        assert_eq!(before.0.len(), 5_000);
        FAIL_BEFORE_COMMIT.with(|f| f.set(true));
        let e = st.seal(now, usize::MAX);
        FAIL_BEFORE_COMMIT.with(|f| f.set(false));
        assert!(e.is_err(), "{e:?}");
        assert_eq!((count(&st, JOURNAL), count(&st, CHANGES)), (0, 5_000));
        let commits = SEAL_COMMITS.with(std::cell::Cell::get);
        let rep = st.seal(now, usize::MAX).unwrap();
        assert_eq!((rep.spans, rep.rows, rep.more), (0, 0, false));
        assert_eq!(SEAL_COMMITS.with(std::cell::Cell::get), commits + 1);
        assert_eq!((count(&st, JOURNAL), count(&st, CHANGES)), (1, 904));
        assert!(feed(&st, 0, all, |_| true, 10) == before);
        st.seal(now, usize::MAX).unwrap();
        assert_eq!(SEAL_COMMITS.with(std::cell::Cell::get), commits + 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Packing counts in the budget: a day of 20 000 entries is packed over
    /// several calls, `more` until the last, and the feed is that of one
    /// unlimited seal.
    #[test]
    fn packing_counts_in_the_budget() {
        let (dir_a, dir_b) = (temp("journal-budget-a"), temp("journal-budget-b"));
        let (a, b) = (Store::open(&dir_a).unwrap(), Store::open(&dir_b).unwrap());
        // 20 series × 1000 s, in batches of 100 s
        for st in [&a, &b] {
            for batch in 0..10u64 {
                let rows: Vec<NewRow> = (batch * 100..(batch + 1) * 100)
                    .flat_map(|i| {
                        let t = BASE + 3_600 * SEC + i * SEC;
                        (1..=20).map(move |s| float(s, t, i as f64))
                    })
                    .collect();
                st.write(&rows).unwrap();
            }
        }
        assert_eq!(a.last_seq(), 20_000);
        let before = feeds(&a);
        let full = b.seal(FAR, usize::MAX).unwrap();
        assert_eq!(
            (full.rows, full.entries, full.more),
            (20_000, 20_000, false)
        );
        let (mut calls, mut packed, mut packing_calls) = (0, 0, 0);
        loop {
            let rep = a.seal(FAR, 3_000).unwrap();
            calls += 1;
            assert!(rep.rows + rep.entries > 0, "every call does work: {rep:?}");
            // a journal block is packed whole, and only while the budget is not spent
            assert!(rep.entries <= 4_096, "{rep:?}");
            packed += rep.entries;
            packing_calls += u64::from(rep.entries > 0);
            if !rep.more {
                break;
            }
            assert!(count(&a, CHANGES) > 0 || a.count(super::super::TAIL) > 0);
        }
        assert_eq!(packed, 20_000);
        // four whole blocks and the rest of the ended day: one call each
        assert_eq!(packing_calls, 5);
        assert!(calls > packing_calls, "{calls} calls");
        assert_eq!(count(&a, CHANGES), 0);
        assert_eq!(count(&a, JOURNAL), count(&b, JOURNAL));
        let after = feeds(&a);
        same(&before, &after);
        same(&feeds(&b), &after);
        let _ = std::fs::remove_dir_all(dir_a);
        let _ = std::fs::remove_dir_all(dir_b);
    }

    /// A span with no block (its rows purged) counts as one row in the
    /// cache's caps, so the keys a read looks up stay bounded.
    #[test]
    fn missing_blocks_count_in_the_cache() {
        let dir = temp("journal-cache");
        let st = Store::open(&dir).unwrap();
        st.write(&[float(1, BASE, 1.0)]).unwrap();
        let h = st.day(st.days()[0], false).unwrap().unwrap();
        let dj = DayJournal::open(&h).unwrap();
        let mut cache = BlockCache::default();
        for s in 2..(CACHE_ROWS as u32 + 100) {
            assert!(dj.row(s, BASE, &mut cache).unwrap().is_none());
            assert!(cache.blocks.len() <= CACHE_ROWS, "series {s}");
        }
        assert!(dj.row(1, BASE, &mut cache).unwrap().is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Ruling 3 (Task 9): the row of a data block that does not decode is
    /// read as a missing (purged) one: the feed passes over it and goes on;
    /// a journal block that does not decode stays an error.
    #[test]
    fn a_data_block_that_does_not_decode_is_read_as_missing() {
        let dir = temp("journal-bad-block");
        let st = Store::open(&dir).unwrap();
        let rows: Vec<NewRow> = (1..=5)
            .flat_map(|i| [float(1, BASE + i * SEC, 1.0), float(2, BASE + i * SEC, 2.0)])
            .collect();
        st.write(&rows).unwrap();
        st.seal(FAR, usize::MAX).unwrap();
        let d1 = (BASE / US_PER_DAY) as i64;
        super::super::blocks::tests::spoil_block(&st, d1, (1, BASE));
        let all = ChangeLimit {
            rows: 100,
            bytes: usize::MAX,
        };
        let b = st.changes(0, all, |_| true).unwrap();
        assert_eq!(b.rows.len(), 5);
        assert!(b.rows.iter().all(|c| c.series == 2));
        assert_eq!(b.next, 10, "past every entry");
        // a journal block that does not decode: its entries are unknown
        let h = st.day(d1, false).unwrap().unwrap();
        let w = h.begin_write().unwrap();
        w.open_table(JOURNAL)
            .unwrap()
            .insert(1, &[0xffu8][..])
            .unwrap();
        w.commit().unwrap();
        assert!(st.changes(0, all, |_| true).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
