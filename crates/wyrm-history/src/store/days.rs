//! Work on whole day files over blocks and tail (ADR 0053, "Other users
//! of the store"): the block part of a purge, the samples a day holds and
//! day copies.

use super::blocks::{open_ro, BLOCKS, HEADS};
use super::journal::JOURNAL;
use super::{db, Result, CHANGES, TAIL};
use crate::block::{self, span_start, SPAN_US};
use redb::{
    ReadTransaction, ReadableTable, ReadableTableMetadata, TableDefinition, TableError,
    WriteTransaction,
};

/// The samples of a day file as of one read transaction: the `n` of each
/// head plus the tail rows, those that do not decode included.
pub(super) fn samples_in(r: &ReadTransaction) -> Result<u64> {
    let mut n = 0;
    if let Some(t) = open_ro(r, TAIL)? {
        n += t.len().map_err(db)?;
    }
    if let Some(t) = open_ro(r, HEADS)? {
        for item in t.iter().map_err(db)? {
            let (_, v) = item.map_err(db)?;
            n += u64::from(block::decode_head(v.value())?.n);
        }
    }
    Ok(n)
}

/// Delete the block samples of `series` (or of every series) in `[from,
/// to]` in the caller's transaction. A block that lies wholly in the range
/// goes with its head, unread; a block the range cuts is decoded, cut and
/// written again with a new head, or removed with its head when no sample
/// is left. Returns the samples deleted and the blocks and heads left in
/// the file.
pub(super) fn purge_blocks(
    txn: &WriteTransaction,
    series: Option<u32>,
    (from, to): (u64, u64),
) -> Result<(u64, u64)> {
    let mut blocks = txn.open_table(BLOCKS).map_err(db)?;
    let mut heads = txn.open_table(HEADS).map_err(db)?;
    // the keys of the blocks that meet the range, read before any change
    let mut keys = Vec::new();
    match series {
        Some(s) => {
            for item in blocks.range((s, span_start(from))..=(s, to)).map_err(db)? {
                keys.push(item.map_err(db)?.0.value());
            }
        }
        None => {
            for item in blocks.iter().map_err(db)? {
                let key = item.map_err(db)?.0.value();
                if key.1 <= to && key.1.saturating_add(SPAN_US - 1) >= from {
                    keys.push(key);
                }
            }
        }
    }
    let mut deleted = 0u64;
    let mut rows = Vec::new();
    for key in keys {
        let head = match heads.get(key).map_err(db)? {
            Some(h) => Some(block::decode_head(h.value())?),
            None => None,
        };
        if let Some(head) = head {
            if head.t_last < from || head.t_first > to {
                continue;
            }
            if head.t_first >= from && head.t_last <= to {
                blocks.remove(key).map_err(db)?;
                heads.remove(key).map_err(db)?;
                deleted += u64::from(head.n);
                continue;
            }
        }
        rows.clear();
        match blocks.get(key).map_err(db)? {
            Some(bytes) => block::decode(bytes.value(), &mut rows)?,
            None => continue,
        }
        let before = rows.len();
        rows.retain(|r| r.t < from || r.t > to);
        let cut = before - rows.len();
        if cut == 0 {
            continue;
        }
        deleted += u64::try_from(cut).unwrap_or(u64::MAX);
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
    let left = blocks.len().map_err(db)? + heads.len().map_err(db)?;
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
    use super::super::blocks::tests::{fp, write_every, Rows, FAR, SEC};
    use super::super::blocks::{BLOCKS, HEADS, SEAL_GRACE_US};
    use super::super::fold::tests::fold_matches;
    use super::super::journal::{tests::count, JOURNAL};
    use super::super::tests::temp;
    use super::super::{CHANGES, TAIL};
    use crate::block::tests::BASE;
    use crate::rollup::Rollup;
    use crate::store::{encode_row, ChangeBatch, ChangeLimit, NewRow, Store};
    use crate::time::{day_name, US_PER_DAY};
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
        assert_eq!(count(&copy, JOURNAL), count(&st, JOURNAL));
        drop(copy);
        let _ = std::fs::remove_dir_all(root);
        let _ = std::fs::remove_dir_all(dir);
    }
}
