//! Work on whole day files over blocks and tail (ADR 0053, "Other users
//! of the store"): a purge inside a day, the samples a day holds and day
//! copies.
//!
//! Bad content never stops a deletion: a head that does not decode counts
//! 0, and a block that does not decode is kept when a purge only cuts it
//! (a newer binary may read it, as a tail row that does not decode).

use super::blocks::{open_ro, BLOCKS, HEADS};
use super::journal::JOURNAL;
use super::{db, decode_row, Result, Row, CHANGES, TAIL};
use crate::block::{self, span_start, Head, SPAN_US};
use redb::{
    ReadTransaction, ReadableTable, ReadableTableMetadata, TableDefinition, TableError,
    WriteTransaction,
};
use std::collections::BTreeSet;
use tracing::warn;

/// The samples of a day file as of one read transaction: the `n` of each
/// head plus the tail rows, those that do not decode included. A head that
/// does not decode counts 0 (logged).
pub(super) fn samples_in(r: &ReadTransaction) -> Result<u64> {
    let mut n = 0;
    if let Some(t) = open_ro(r, TAIL)? {
        n += t.len().map_err(db)?;
    }
    if let Some(t) = open_ro(r, HEADS)? {
        for item in t.iter().map_err(db)? {
            let (k, v) = item.map_err(db)?;
            n += head_or_log(k.value(), v.value()).map_or(0, |h| u64::from(h.n));
        }
    }
    Ok(n)
}

/// The rows of a day file as reads see them, as of one read transaction:
/// [`samples_in`] less the block rows that a tail row of the same `t`
/// replaces (a block that does not decode replaces none).
pub(super) fn visible_in(r: &ReadTransaction) -> Result<u64> {
    let n = samples_in(r)?;
    let (Some(tail), Some(blocks)) = (open_ro(r, TAIL)?, open_ro(r, BLOCKS)?) else {
        return Ok(n);
    };
    let mut replaced = 0u64;
    // the block of the span of the last tail row looked at, decoded
    let mut span: Option<(u32, u64)> = None;
    let mut rows = Vec::new();
    for item in tail.iter().map_err(db)? {
        let (k, v) = item.map_err(db)?;
        let (s, t) = k.value();
        if decode_row(t, v.value()).is_none() {
            continue;
        }
        let key = (s, span_start(t));
        if span != Some(key) {
            span = Some(key);
            rows.clear();
            if let Some(b) = blocks.get(key).map_err(db)? {
                if block::decode(b.value(), &mut rows).is_err() {
                    rows.clear();
                }
            }
        }
        if rows.binary_search_by_key(&t, |r: &Row| r.t).is_ok() {
            replaced += 1;
        }
    }
    Ok(n.saturating_sub(replaced))
}

/// The head of the block at `key`, `None` (logged) when it does not decode.
fn head_or_log(key: (u32, u64), bytes: &[u8]) -> Option<Head> {
    match block::decode_head(bytes) {
        Ok(h) => Some(h),
        Err(e) => {
            warn!(
                series = key.0,
                span = key.1,
                "history: a block head that does not decode: {e}"
            );
            None
        }
    }
}

/// Delete the samples of `series` (or of every series) in `[from, to]` of
/// one day file, in the caller's transaction: tail rows (those that do not
/// decode included), then block samples ([`purge_blocks`]). Returns the
/// rows deleted as reads saw them (a tail row that replaces a block row
/// counts once) and the tail rows and blocks left in the file.
pub(super) fn purge_day(
    txn: &WriteTransaction,
    series: Option<u32>,
    range: (u64, u64),
) -> Result<(u64, u64)> {
    let (tail_deleted, replaced, tail_left) = purge_tail(txn, series, range)?;
    let (block_deleted, blocks_left) = purge_blocks(txn, series, range, &replaced)?;
    Ok((tail_deleted + block_deleted, tail_left + blocks_left))
}

/// What [`purge_tail`] did: the rows deleted, the keys of those that
/// decode (they replace a block row of the same `t`) and the rows left.
type TailPurge = (u64, BTreeSet<(u32, u64)>, u64);

/// Delete the tail rows in the range (see [`TailPurge`]).
fn purge_tail(
    txn: &WriteTransaction,
    series: Option<u32>,
    (from, to): (u64, u64),
) -> Result<TailPurge> {
    let mut t = txn.open_table(TAIL).map_err(db)?;
    let mut n = 0u64;
    let mut replaced = BTreeSet::new();
    let mut hit = |s: u32, ts: u64, v: &[u8]| {
        n += 1;
        if decode_row(ts, v).is_some() {
            replaced.insert((s, ts));
        }
    };
    match series {
        Some(s) => t
            .retain_in((s, from)..=(s, to), |(_, ts), v| {
                hit(s, ts, v);
                false
            })
            .map_err(db)?,
        None => t
            .retain(|(s, ts), v| {
                let gone = ts >= from && ts <= to;
                if gone {
                    hit(s, ts, v);
                }
                !gone
            })
            .map_err(db)?,
    }
    let left = t.len().map_err(db)?;
    Ok((n, replaced, left))
}

/// Delete the block samples of `series` (or of every series) in `[from,
/// to]`, each block with its head, in the caller's transaction:
///
/// - a block whose whole span lies in the range, or whose head says its
///   samples do, goes with its head;
/// - a block the range cuts is decoded (also when its head does not
///   decode), cut and written again with a new head, or removed with its
///   head when emptied; one that does not decode is kept (logged);
/// - a head without its block in a span the range meets goes.
///
/// Block rows whose key is in `replaced` (tail rows just deleted) are not
/// counted again. Returns the rows deleted and the blocks left in the file.
fn purge_blocks(
    txn: &WriteTransaction,
    series: Option<u32>,
    (from, to): (u64, u64),
    replaced: &BTreeSet<(u32, u64)>,
) -> Result<(u64, u64)> {
    let mut blocks = txn.open_table(BLOCKS).map_err(db)?;
    let mut heads = txn.open_table(HEADS).map_err(db)?;
    // the keys of the blocks and heads whose span meets the range, read
    // before any change
    let mut keys = BTreeSet::new();
    let meets = |span: u64| span <= to && span.saturating_add(SPAN_US - 1) >= from;
    let first = span_start(from);
    for table in [&blocks, &heads] {
        let items = match series {
            Some(s) => table.range((s, first)..=(s, to)).map_err(db)?,
            None => table.range::<(u32, u64)>(..).map_err(db)?,
        };
        for item in items {
            let key = item.map_err(db)?.0.value();
            if meets(key.1) {
                keys.insert(key);
            }
        }
    }
    let mut deleted = 0u64;
    let mut rows = Vec::new();
    for key in keys {
        let span = (key.1, key.1.saturating_add(SPAN_US - 1));
        // replaced rows in this span: their block row is not counted
        let overlap = replaced.range((key.0, span.0)..=(key.0, span.1)).count();
        // `Some(None)`: a head that does not decode
        let head = heads
            .get(key)
            .map_err(db)?
            .map(|h| head_or_log(key, h.value()));
        if blocks.get(key).map_err(db)?.is_none() {
            // a head without its block: nothing to read, nothing to keep
            if head.is_some() {
                heads.remove(key).map_err(db)?;
            }
            continue;
        }
        let head = head.flatten();
        if head
            .as_ref()
            .is_some_and(|h| h.t_last < from || h.t_first > to)
        {
            continue;
        }
        let whole = (span.0 >= from && span.1 <= to)
            || head
                .as_ref()
                .is_some_and(|h| h.t_first >= from && h.t_last <= to);
        // gone whole, unread: its head's count, none without one
        let head_n = head.map_or(0, |h| u64::from(h.n));
        if whole && overlap == 0 {
            deleted += head_n;
            blocks.remove(key).map_err(db)?;
            heads.remove(key).map_err(db)?;
            continue;
        }
        rows.clear();
        let decoded = match blocks.get(key).map_err(db)? {
            Some(bytes) => block::decode(bytes.value(), &mut rows),
            None => continue,
        };
        if let Err(e) = decoded {
            if whole {
                deleted += head_n;
                blocks.remove(key).map_err(db)?;
                heads.remove(key).map_err(db)?;
            } else {
                warn!(
                    series = key.0,
                    span = key.1,
                    "history purge: a block that does not decode is kept: {e}"
                );
            }
            continue;
        }
        let before = rows.len();
        let mut counted = 0u64;
        rows.retain(|r: &Row| {
            let gone = r.t >= from && r.t <= to;
            if gone && (overlap == 0 || !replaced.contains(&(key.0, r.t))) {
                counted += 1;
            }
            !gone
        });
        if rows.len() == before {
            continue;
        }
        deleted += counted;
        if rows.is_empty() {
            blocks.remove(key).map_err(db)?;
            heads.remove(key).map_err(db)?;
        } else {
            let (bytes, head) = block::encode(&rows)?;
            blocks.insert(key, bytes.as_slice()).map_err(db)?;
            heads
                .insert(key, block::encode_head(&head)?.as_slice())
                .map_err(db)?;
        }
    }
    let left = blocks.len().map_err(db)?;
    Ok((deleted, left))
}

/// Copy every table of a day file, as of the read transaction `r`, into
/// the write transaction `w` of a new file: the tail, the blocks and their
/// heads, the change journal and the journal blocks.
pub(super) fn copy_tables(r: &ReadTransaction, w: &WriteTransaction) -> Result<()> {
    copy(r, w, TAIL)?;
    copy(r, w, BLOCKS)?;
    copy(r, w, HEADS)?;
    copy(r, w, CHANGES)?;
    copy(r, w, JOURNAL)
}

/// Copy the table `def` from `r` into `w`; nothing when `r` has none.
fn copy<K: redb::Key + 'static, V: redb::Value + 'static>(
    r: &ReadTransaction,
    w: &WriteTransaction,
    def: TableDefinition<'static, K, V>,
) -> Result<()> {
    let src = match r.open_table(def) {
        Ok(t) => t,
        Err(TableError::TableDoesNotExist(_)) => return Ok(()),
        Err(e) => return Err(db(e)),
    };
    let mut out = w.open_table(def).map_err(db)?;
    for item in src.iter().map_err(db)? {
        let (k, v) = item.map_err(db)?;
        out.insert(k.value(), v.value()).map_err(db)?;
    }
    Ok(())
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
    use super::super::blocks::tests::{fp, t_of, write_every, Rows, FAR, SEC};
    use super::super::blocks::{BLOCKS, HEADS, SEAL_GRACE_US};
    use super::super::fold::tests::fold_matches;
    use super::super::journal::{tests::count, JOURNAL};
    use super::super::tests::temp;
    use super::super::{CHANGES, TAIL};
    use crate::block::tests::BASE;
    use crate::rollup::Rollup;
    use crate::store::{encode_row, ChangeBatch, ChangeLimit, NewRow, Store};
    use crate::time::{day_name, US_PER_DAY};
    use redb::TableDefinition;
    use wyrm_core::{codec, Quality, Value};

    const MIN: u64 = 60 * SEC;
    const HOUR: u64 = 60 * MIN;
    const DAY: u64 = US_PER_DAY;

    fn scan(st: &Store, s: u32, from: u64, to: u64) -> Rows {
        let mut out = Vec::new();
        st.scan(s, from, to, |r| {
            out.push(r);
            true
        })
        .unwrap();
        fp(&out)
    }

    /// Bytes that do not decode as a row (a CBOR break).
    fn garbage(s: u32, t: u64) -> NewRow {
        (s, t, vec![0xff])
    }

    fn int(s: u32, t: u64, v: i64) -> NewRow {
        (s, t, encode_row(&Value::Int(v), Quality::Good))
    }

    /// Every entry of the feed of the series `want` accepts, in one read.
    fn changes(st: &Store, want: fn(u32) -> bool) -> ChangeBatch {
        let all = ChangeLimit {
            rows: usize::MAX,
            bytes: usize::MAX,
        };
        st.changes(0, all, want).unwrap()
    }

    /// The feed's entries as `(seq, series)` and rows as stored bytes (NaN
    /// and -0.0 compared by their bits), without its `next`.
    fn feed(st: &Store, want: fn(u32) -> bool) -> (Vec<(u64, u32)>, Rows) {
        let b = changes(st, want);
        let ids = b.rows.iter().map(|c| (c.seq, c.series)).collect();
        (
            ids,
            fp(&b.rows.into_iter().map(|c| c.row).collect::<Vec<_>>()),
        )
    }

    /// The fold of `s` over `[from, to]` under every rollup, per hour and
    /// per day, as `(t, canonical CBOR of v, q)`.
    fn folds(st: &Store, s: u32, (from, to): (u64, u64)) -> Vec<Vec<(u64, Vec<u8>, Quality)>> {
        let mut out = Vec::new();
        for interval in [None, Some(HOUR), Some(DAY)] {
            for &rollup in Rollup::ALL {
                let got = st
                    .fold(s, (from, to), interval, rollup, 100_000, u64::MAX)
                    .unwrap()
                    .expect("no bound");
                out.push(
                    got.iter()
                        .map(|(t, v, q)| (*t, codec::value_to_vec(v), *q))
                        .collect(),
                );
            }
        }
        out
    }

    /// The rows of `rows` outside `[from, to]`.
    fn outside(rows: &Rows, from: u64, to: u64) -> Rows {
        rows.iter()
            .filter(|(t, _)| *t < from || *t > to)
            .cloned()
            .collect()
    }

    /// One hour of series 1..=3 at 1 Hz, sealed (4 spans each). Cut the
    /// middle 5 min of the first span of series 1 (with a late row and a row
    /// that does not decode in the tail there), then a whole span of it,
    /// then 10 min of every series across a span edge: `scan` loses exactly
    /// those rows, the count is exact, `fold` agrees (a cut block read from
    /// its rebuilt head too), and an emptied block goes with its head.
    #[test]
    fn purge_inside_a_block() {
        let dir = temp("purge-block");
        let st = Store::open(&dir).unwrap();
        write_every(&st, &[1, 2, 3], BASE, (3_600, 1), 600);
        st.seal(FAR, usize::MAX).unwrap();
        assert_eq!((st.count(BLOCKS), st.count(HEADS)), (12, 12));
        // a late row at a new `t` and one that does not decode, in the cut
        st.write(&[
            int(1, BASE + 7 * MIN + 500_000, -7),
            garbage(1, BASE + 8 * MIN + 600_000),
        ])
        .unwrap();
        let all = (0, u64::MAX);
        let before: Vec<Rows> = (1..=3).map(|s| scan(&st, s, all.0, all.1)).collect();
        let (from, to) = (BASE + 5 * MIN, BASE + 10 * MIN - 1);
        let gone = before[0].len() - outside(&before[0], from, to).len();
        assert_eq!(gone, 301, "300 sealed rows and the late one");
        // the row that does not decode counts too
        assert_eq!(st.purge(Some(1), from, to).unwrap(), gone as u64 + 1);
        assert!(scan(&st, 1, all.0, all.1) == outside(&before[0], from, to));
        assert!(scan(&st, 2, all.0, all.1) == before[1]);
        assert!(scan(&st, 3, all.0, all.1) == before[2]);
        assert_eq!(st.count(TAIL), 0);
        assert_eq!((st.count(BLOCKS), st.count(HEADS)), (12, 12));
        let ranges = [(BASE, HOUR), (BASE + 3 * MIN, 9 * MIN), (BASE, DAY)];
        fold_matches(&st, "a block cut in the middle", &ranges);
        let first = st.edge(1, false).unwrap().unwrap();
        assert_eq!(fp(&[first])[..], before[0][..1]);

        // a whole span: the block and its head go
        let before1 = scan(&st, 1, all.0, all.1);
        let (from, to) = (BASE + 15 * MIN, BASE + 30 * MIN - 1);
        assert_eq!(st.purge(Some(1), from, to).unwrap(), 900);
        assert!(scan(&st, 1, all.0, all.1) == outside(&before1, from, to));
        assert_eq!((st.count(BLOCKS), st.count(HEADS)), (11, 11));
        fold_matches(&st, "a span of series 1 purged", &ranges);

        // every series, across the edge of two spans
        let before: Vec<Rows> = (1..=3).map(|s| scan(&st, s, all.0, all.1)).collect();
        let (from, to) = (BASE + 40 * MIN + 300, BASE + 50 * MIN - 1);
        let gone: usize = before
            .iter()
            .map(|rows| rows.len() - outside(rows, from, to).len())
            .sum();
        assert_eq!(gone, 3 * 600);
        assert_eq!(st.purge(None, from, to).unwrap(), gone as u64);
        for s in 1..=3u32 {
            let want = outside(&before[s as usize - 1], from, to);
            assert!(scan(&st, s, all.0, all.1) == want, "series {s}");
        }
        assert_eq!((st.count(BLOCKS), st.count(HEADS)), (11, 11));
        fold_matches(&st, "10 min of every series purged", &ranges);
        let last = st.edge(1, true).unwrap().unwrap();
        assert_eq!(fp(&[last])[..], before[0][before[0].len() - 1..]);
        assert_eq!(st.days().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The last 2 h of one day and the first 2 h of the next, series 1..=3
    /// every 10 s, sealed (journals packed), a few rows in the tail. Purge
    /// series 1 from the first day: the file stays and series 2 and 3 read
    /// the same (`scan`, `fold`, `changes`); purge series 2 and 3 there too:
    /// the file goes, journal blocks and all. Every series of the second
    /// day whole: the file goes and the count is its samples.
    #[test]
    fn purge_a_whole_series_of_a_day() {
        let dir = temp("purge-series");
        let st = Store::open(&dir).unwrap();
        let start = BASE + DAY - 2 * HOUR;
        write_every(&st, &[1, 2, 3], start, (1_440, 10), 600);
        st.seal(FAR, usize::MAX).unwrap();
        // tail rows at new `t`s: series 1 and 2 on the first day
        st.write(&[
            int(1, BASE + DAY - HOUR + 3, 1),
            int(2, BASE + DAY - HOUR + 3, 2),
        ])
        .unwrap();
        assert!(count(&st, JOURNAL) > 0);
        assert_eq!(st.days().len(), 2);
        let day0 = (BASE, BASE + DAY - 1);
        let day1 = (BASE + DAY, BASE + 2 * DAY - 1);
        let all = (0, u64::MAX);
        let others = |st: &Store| {
            let mut out = Vec::new();
            for s in 2..=3 {
                out.push((scan(st, s, all.0, all.1), folds(st, s, (start, day1.1))));
            }
            (out, feed(st, |s| s != 1), changes(st, |s| s != 1).next)
        };
        let before = others(&st);
        let series1 = scan(&st, 1, all.0, all.1);
        let in_day0 = series1.iter().filter(|(t, _)| *t <= day0.1).count();
        assert_eq!(in_day0, 721, "720 sealed rows and the tail one");

        assert_eq!(st.purge(Some(1), day0.0, day0.1).unwrap(), 721);
        assert_eq!(st.days().len(), 2, "the other series keep the day file");
        assert!(scan(&st, 1, all.0, all.1) == outside(&series1, day0.0, day0.1));
        let after = others(&st);
        assert!(after.0 == before.0, "series 2 and 3 read the same");
        assert!(after.1 == before.1, "and their feed is the same");
        assert_eq!(after.2, before.2);
        // series 1's entries of the first day are skipped, not lost for the rest
        let feed1 = changes(&st, |s| s == 1);
        assert_eq!(feed1.rows.len(), 720);
        assert!(feed1.rows.iter().all(|c| c.row.t >= day1.0));
        fold_matches(&st, "series 1 purged from a day", &[(start, 4 * HOUR)]);

        // the last series of the day: the file goes with its journal
        assert_eq!(st.purge(Some(2), day0.0, day0.1).unwrap(), 721);
        assert_eq!(st.days().len(), 2);
        assert_eq!(st.purge(Some(3), day0.0, day0.1).unwrap(), 720);
        assert_eq!(st.days(), vec![(day1.0 / DAY) as i64]);

        // every series of a whole day: blocks and tail rows counted
        st.write(&[int(3, day1.0 + HOUR + 1, 3)]).unwrap();
        assert_eq!(st.purge(None, day1.0, day1.1).unwrap(), 3 * 720 + 1);
        assert!(st.days().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A day sealed in part, with tail rows (one does not decode) beside
    /// its blocks: `drop_oldest_day` counts every sample of it.
    #[test]
    fn drop_oldest_day_counts_samples() {
        let dir = temp("drop-oldest");
        let st = Store::open(&dir).unwrap();
        let start = BASE + DAY - HOUR;
        write_every(&st, &[1, 2, 3], start, (720, 10), 600);
        // the first 30 min sealed: 2 spans of each series
        st.seal(start + 30 * MIN + SEAL_GRACE_US, usize::MAX)
            .unwrap();
        assert_eq!(st.count(BLOCKS), 6);
        st.write(&[int(1, start + 3, 1), garbage(2, start + 4)])
            .unwrap();
        assert_eq!(
            st.drop_oldest_day().unwrap(),
            Some(((BASE / DAY) as i64, 3 * 360 + 2))
        );
        assert_eq!(
            st.drop_oldest_day().unwrap(),
            Some(((BASE / DAY) as i64 + 1, 3 * 360))
        );
        assert_eq!(st.drop_oldest_day().unwrap(), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Two days with blocks, heads, journal blocks, tail rows and `changes`
    /// entries, copied day by day and the index last into a second store:
    /// it reads like the source (`scan`, `fold`, `changes`), and each copy
    /// counts its day's samples.
    #[test]
    fn copy_day_opens_and_scans_like_the_source() {
        let dir = temp("copy-blocks");
        let st = Store::open(&dir).unwrap();
        let start = BASE + DAY - HOUR;
        write_every(&st, &[1, 2, 3], start, (720, 10), 600);
        st.seal(FAR, usize::MAX).unwrap();
        // tail rows and `changes` entries on both days, one does not decode
        st.write(&[
            int(1, start + 3, 1),
            garbage(2, start + 4),
            int(3, BASE + DAY + 5, 3),
        ])
        .unwrap();
        for (name, n) in [
            ("blocks", st.count(BLOCKS)),
            ("heads", st.count(HEADS)),
            ("tail", st.count(TAIL)),
            ("changes", count(&st, CHANGES)),
            ("journal", count(&st, JOURNAL)),
        ] {
            assert!(n > 0, "the source has no {name}");
        }
        let root = temp("copy-blocks-out");
        let out = root.join("v2");
        std::fs::create_dir_all(out.join("days")).unwrap();
        let mut copied = Vec::new();
        for day in st.days() {
            let dest = out.join("days").join(format!("{}.redb", day_name(day)));
            copied.push(st.copy_day(day, &dest).unwrap());
        }
        assert_eq!(copied, vec![Some(3 * 360 + 2), Some(3 * 360 + 1)]);
        st.copy_index(&out.join("index.redb")).unwrap();
        let copy = Store::open(&root).unwrap();
        for s in 1..=3 {
            assert!(scan(&copy, s, 0, u64::MAX) == scan(&st, s, 0, u64::MAX));
            let range = (start, start + 2 * HOUR);
            assert!(folds(&copy, s, range) == folds(&st, s, range));
        }
        // a store opened again starts its numbers at the reserved end, so
        // its `next` is not the source's: its entries are
        assert!(feed(&copy, |_| true) == feed(&st, |_| true));
        assert_eq!(copy.count(BLOCKS), st.count(BLOCKS));
        assert_eq!(copy.count(HEADS), st.count(HEADS));
        assert_eq!(count(&copy, JOURNAL), count(&st, JOURNAL));
        drop(copy);
        let _ = std::fs::remove_dir_all(root);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Set (`Some`) or remove (`None`) the entry `key` of `def` in the file
    /// of its day.
    fn put_raw(
        st: &Store,
        def: TableDefinition<'static, (u32, u64), &'static [u8]>,
        key: (u32, u64),
        bytes: Option<&[u8]>,
    ) {
        let h = st.day((key.1 / DAY) as i64, false).unwrap().unwrap();
        let w = h.begin_write().unwrap();
        {
            let mut t = w.open_table(def).unwrap();
            match bytes {
                Some(b) => drop(t.insert(key, b).unwrap()),
                None => drop(t.remove(key).unwrap()),
            }
        }
        w.commit().unwrap();
    }

    /// Series 1 at 1 Hz for an hour, sealed: a `Some` purge from inside
    /// span 0 to inside span 2 cuts two blocks and removes one, exactly.
    #[test]
    fn purge_across_two_span_edges() {
        let dir = temp("purge-edges");
        let st = Store::open(&dir).unwrap();
        write_every(&st, &[1, 2, 3], BASE, (3_600, 1), 600);
        st.seal(FAR, usize::MAX).unwrap();
        let before = scan(&st, 1, 0, u64::MAX);
        let (from, to) = (BASE + 10 * MIN, BASE + 35 * MIN - 1);
        assert_eq!(st.purge(Some(1), from, to).unwrap(), 300 + 900 + 300);
        assert!(scan(&st, 1, 0, u64::MAX) == outside(&before, from, to));
        assert_eq!((st.count(BLOCKS), st.count(HEADS)), (11, 11));
        fold_matches(&st, "a purge across two span edges", &[(BASE, HOUR)]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Heads that do not decode count 0 and never stop a copy, a cut, a
    /// whole-span purge, `drop_oldest_day` or a whole-day purge: a cut
    /// block is decoded and gets a new head; a whole span goes unread.
    #[test]
    fn undecodable_heads_never_block_a_deletion() {
        let dir = temp("purge-bad-head");
        let st = Store::open(&dir).unwrap();
        write_every(&st, &[1, 2, 3], BASE, (3_600, 1), 600);
        write_every(&st, &[1, 2, 3], BASE + DAY, (3_600, 1), 600);
        st.seal(FAR, usize::MAX).unwrap();
        put_raw(&st, HEADS, (1, BASE), Some(&[0xff]));
        put_raw(&st, HEADS, (1, BASE + DAY), Some(&[0xff]));
        let day0 = (BASE / DAY) as i64;
        let out = temp("purge-bad-head-copy");
        std::fs::create_dir_all(&out).unwrap();
        let copied = st.copy_day(day0, &out.join("day.redb")).unwrap();
        assert_eq!(copied, Some(3 * 3_600 - 900));
        // a cut: the block decoded, cut and given a good head
        assert_eq!(
            st.purge(Some(1), BASE + 5 * MIN, BASE + 10 * MIN - 1)
                .unwrap(),
            300
        );
        fold_matches(&st, "a cut block with a bad head", &[(BASE, HOUR)]);
        // a whole span: gone unread, counted 0
        put_raw(&st, HEADS, (2, BASE + 15 * MIN), Some(&[0xff]));
        assert_eq!(
            st.purge(Some(2), BASE + 15 * MIN, BASE + 30 * MIN - 1)
                .unwrap(),
            0
        );
        assert_eq!((st.count(BLOCKS), st.count(HEADS)), (23, 23));
        assert_eq!(scan(&st, 2, BASE, BASE + DAY - 1).len(), 2_700);
        assert_eq!(
            st.drop_oldest_day().unwrap(),
            Some((day0, 3_300 + 2_700 + 3_600))
        );
        assert_eq!(
            st.purge(None, BASE + DAY, BASE + 2 * DAY - 1).unwrap(),
            3 * 3_600 - 900
        );
        assert!(st.days().is_empty());
        let _ = std::fs::remove_dir_all(out);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A block that does not decode and that a purge only cuts is kept,
    /// bytes and head, uncounted, and the purge goes on with the other
    /// blocks and days; a purge of its whole span removes it.
    #[test]
    fn a_cut_block_that_does_not_decode_is_kept() {
        let dir = temp("purge-bad-block");
        let st = Store::open(&dir).unwrap();
        write_every(&st, &[1], BASE, (3_600, 1), 600);
        write_every(&st, &[1], BASE + DAY, (3_600, 1), 600);
        st.seal(FAR, usize::MAX).unwrap();
        put_raw(&st, BLOCKS, (1, BASE), Some(&[0xff, 0x00]));
        let (from, to) = (BASE + 5 * MIN, BASE + DAY + 10 * MIN - 1);
        assert_eq!(st.purge(Some(1), from, to).unwrap(), 3 * 900 + 600);
        assert_eq!(st.days().len(), 2, "the kept block keeps its day");
        assert_eq!((st.count(BLOCKS), st.count(HEADS)), (5, 5));
        assert!(st
            .dump()
            .iter()
            .any(|(_, k, b)| *k == (1, BASE) && b[..] == [0xff, 0x00]));
        assert_eq!(scan(&st, 1, BASE + DAY, u64::MAX).len(), 3_000);
        // its whole span: removed, counted by its head
        assert_eq!(st.purge(Some(1), BASE, BASE + 15 * MIN - 1).unwrap(), 900);
        assert_eq!(st.days().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A head without its block in a span the purge meets goes; one outside
    /// it does not keep a day with no block and no tail row.
    #[test]
    fn lone_heads_go_with_the_purge() {
        let dir = temp("purge-lone-head");
        let st = Store::open(&dir).unwrap();
        write_every(&st, &[1, 2], BASE, (2_700, 1), 900);
        st.seal(FAR, usize::MAX).unwrap();
        put_raw(&st, BLOCKS, (1, BASE + 15 * MIN), None);
        put_raw(&st, BLOCKS, (1, BASE + 30 * MIN), None);
        assert_eq!((st.count(BLOCKS), st.count(HEADS)), (4, 6));
        assert_eq!(st.purge(Some(1), BASE, BASE + 20 * MIN - 1).unwrap(), 900);
        assert_eq!(st.days().len(), 1);
        // series 2's three, and series 1's lone head outside the range
        assert_eq!((st.count(BLOCKS), st.count(HEADS)), (3, 4));
        assert_eq!(st.purge(Some(2), BASE, BASE + DAY - 1).unwrap(), 2_700);
        assert!(st.days().is_empty(), "a lone head keeps no day");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The count is the rows reads lose: a tail row that replaces a block
    /// row counts once, in a cut, a whole span and a whole day; a tail row
    /// that does not decode counts as a row deleted.
    #[test]
    fn a_tail_row_that_replaces_a_block_row_counts_once() {
        let dir = temp("purge-replaced");
        let st = Store::open(&dir).unwrap();
        write_every(&st, &[1, 2, 3], BASE, (3_600, 1), 600);
        st.seal(FAR, usize::MAX).unwrap();
        st.write(&[
            // replaces block rows: in the cut, in a whole span, series 2
            int(1, t_of(BASE, 400, 1), -1),
            int(1, t_of(BASE, 1_000, 1), -2),
            int(2, t_of(BASE, 2_000, 1), -3),
            // a new `t` in the cut, and a row that does not decode
            int(1, t_of(BASE, 401, 1) + 1, -4),
            garbage(1, t_of(BASE, 402, 1)),
        ])
        .unwrap();
        let before = scan(&st, 1, 0, u64::MAX);
        assert_eq!(before.len(), 3_601);
        let (from, to) = (BASE + 5 * MIN, BASE + 10 * MIN - 1);
        let lost = before.len() - outside(&before, from, to).len();
        assert_eq!(lost, 301);
        assert_eq!(st.purge(Some(1), from, to).unwrap(), 301 + 1);
        let (from, to) = (BASE + 15 * MIN, BASE + 30 * MIN - 1);
        assert_eq!(st.purge(Some(1), from, to).unwrap(), 900);
        let rows: usize = (1..=3).map(|s| scan(&st, s, 0, u64::MAX).len()).sum();
        assert_eq!(rows, 3 * 3_600 - 300 - 900);
        assert_eq!(st.purge(None, BASE, BASE + DAY - 1).unwrap(), rows as u64);
        assert!(st.days().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
