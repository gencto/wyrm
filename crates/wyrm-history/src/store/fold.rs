//! Rollups over blocks (ADR 0053, "Reads"): [`Store::fold`] answers what
//! [`Store::scan`] and a [`Folder`] answer, bit for bit, and folds a block
//! from its head where it can, without reading its columns.

use super::blocks::{
    merge_block, open_ro, read_block, Skipped, SpanTable, TailRows, BLOCKS, HEADS,
};
use super::{db, Result, Row, Store, TAIL};
use crate::block::{self, span_start, Head, SPAN_US};
use crate::rollup::{Folder, Out, Rollup};
use redb::Database;

/// A fold in progress, over day files in time order.
struct Fold {
    folder: Folder,
    /// Units read so far: samples decoded from blocks, tail rows and heads.
    read: u64,
    max: u64,
    /// `read` passed `max`.
    over: bool,
    /// Blocks and heads passed over.
    skipped: Skipped,
}

impl Fold {
    /// Count `n` units read; `false` once more than `max` were.
    fn count(&mut self, n: usize) -> bool {
        self.read = self
            .read
            .saturating_add(u64::try_from(n).unwrap_or(u64::MAX));
        self.over = self.read > self.max;
        !self.over
    }

    /// Fold one tail row (it counts 1); `false` when the fold stops.
    fn row(&mut self, r: Row) -> bool {
        self.count(1) && self.folder.push(r)
    }

    /// Fold one row of a merged block: a tail row counts 1, a block row was
    /// counted when its block was decoded. `false` when the fold stops.
    fn merged(&mut self, r: Row, from_tail: bool) -> bool {
        if from_tail {
            self.row(r)
        } else {
            self.folder.push(r)
        }
    }

    /// Fold one block from its head (it counts 1); `false` when the fold
    /// stops.
    fn head(&mut self, h: &Head) -> bool {
        self.count(1) && self.folder.push_head(h)
    }
}

impl Store {
    /// The answer of a [`Folder`] `(from, interval, rollup, limit)` over the
    /// rows of `series` in `[from, to]`, as [`scan`](Self::scan) gives them,
    /// bit for bit. A block whose samples all lie in `[from, to]` and in one
    /// window, and whose span has no tail row, is folded from its head;
    /// any other block that meets the range is decoded and merged with the
    /// tail. Raw reads (no interval, rollup `None`) decode every block.
    ///
    /// A block to decode that does not decode or is not there is passed
    /// over (it counts 1), as `scan` passes it over; it is never folded from
    /// its head then. A head that does not decode has its block decoded in
    /// its place. A block folded from its head is not read, so one whose
    /// head decodes and whose columns do not (or are gone) is folded from
    /// its head where `scan` skips it: an accepted difference (ADR 0053),
    /// the head being computed from the samples when they were written.
    ///
    /// `None` when more than `max_scan` units were read: a sample decoded
    /// (each of a decoded block, and each tail row) or a head each count 1.
    pub fn fold(
        &self,
        series: u32,
        (from, to): (u64, u64),
        interval: Option<u64>,
        rollup: Rollup,
        limit: usize,
        max_scan: u64,
    ) -> Result<Option<Vec<Out>>> {
        let mut fold = Fold {
            folder: Folder::new(from, interval, rollup, limit),
            read: 0,
            max: max_scan,
            over: false,
            skipped: Skipped::default(),
        };
        // one decode buffer for every block of the fold
        let mut buf = Vec::new();
        for day in self.days_of(from, to) {
            let Some(h) = self.day(day, false)? else {
                continue;
            };
            if !fold_day(&h, series, (from, to), &mut fold, &mut buf)? {
                break;
            }
        }
        Ok((!fold.over).then(|| fold.folder.finish()))
    }
}

/// Whether `tail` holds a row of `series` in the span from `span`, whether
/// it decodes or not.
fn tail_in_span(tail: Option<&SpanTable>, series: u32, span: u64) -> Result<bool> {
    let Some(t) = tail else {
        return Ok(false);
    };
    let last = span.saturating_add(SPAN_US - 1);
    Ok(t.range((series, span)..=(series, last))
        .map_err(db)?
        .next()
        .is_some())
}

/// Fold the rows of `series` in `[from, to]` of one day file into `fold`,
/// in time order, in one read transaction: heads first, a block read and
/// decoded only when its head cannot stand for it. `false` when the fold
/// stopped (its answer is full, or it read too much).
fn fold_day(
    h: &Database,
    series: u32,
    (from, to): (u64, u64),
    fold: &mut Fold,
    buf: &mut Vec<Row>,
) -> Result<bool> {
    use redb::ReadableDatabase;
    let r = h.begin_read().map_err(db)?;
    let tail = open_ro(&r, TAIL)?;
    let heads = open_ro(&r, HEADS)?;
    let blocks = open_ro(&r, BLOCKS)?;
    let mut tail_rows = TailRows::new(tail.as_ref(), series, (from, to))?;
    if let Some(heads) = &heads {
        // a block keyed before `from` can hold rows from `from` on
        for item in heads
            .range((series, span_start(from))..=(series, to))
            .map_err(db)?
        {
            let (k, v) = item.map_err(db)?;
            let key = k.value();
            let span = key.1;
            let head = match block::decode_head(v.value()) {
                Ok(head) => Some(head),
                Err(e) => {
                    // its block is decoded in its place
                    fold.skipped.note(key, &e);
                    None
                }
            };
            if head
                .as_ref()
                .is_some_and(|h| h.t_last < from || h.t_first > to)
            {
                // no sample of the block in the range
                continue;
            }
            let by_head = match &head {
                Some(h) => {
                    fold.folder.takes_head(h, to) && !tail_in_span(tail.as_ref(), series, span)?
                }
                None => false,
            };
            let go = match head.filter(|_| by_head) {
                // the head stands for its block, which is not read: a block
                // that would not decode (or is gone) is folded from its head
                // all the same (ADR 0053, an accepted difference from `scan`)
                Some(head) => {
                    // the tail rows before the span come first; none is in it
                    let before = match span.checked_sub(1) {
                        Some(last) => tail_rows.upto(last, &mut |r| fold.row(r))?,
                        None => true,
                    };
                    before && fold.head(&head)
                }
                None => {
                    if read_block(blocks.as_ref(), key, buf, &mut fold.skipped)? {
                        // every sample decoded counts, also those outside the range
                        fold.count(buf.len())
                            && merge_block(buf, (from, to), &mut tail_rows, &mut |r, t| {
                                fold.merged(r, t)
                            })?
                    } else {
                        // passed over (never folded from its head); its
                        // tail rows come at the next block or at the end
                        fold.count(1)
                    }
                }
            };
            if !go {
                return Ok(false);
            }
        }
    }
    tail_rows.upto(u64::MAX, &mut |r| fold.row(r))
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_possible_truncation,
    reason = "test code: a failed step fails the test"
)]
pub(super) mod tests {
    use super::super::blocks::tests::{t_of, write_every, FAR, SEC};
    use super::super::blocks::{BLOCKS_DECODED, SEAL_GRACE_US};
    use super::super::tests::temp;
    use crate::block::tests::BASE;
    use crate::block::SPAN_US;
    use crate::rollup::{Folder, Out, Rollup};
    use crate::store::{encode_row, Row, Store};
    use crate::time::US_PER_DAY;
    use std::cell::Cell;
    use wyrm_core::{codec, Quality, Value};

    const MIN: u64 = 60 * SEC;
    const HOUR: u64 = 60 * MIN;
    const DAY: u64 = US_PER_DAY;

    /// Output rows as `(t, canonical CBOR of v, q)`: equal bits, NaN and
    /// -0.0 included (`Value`'s `PartialEq` is not).
    type Bits = Vec<(u64, Vec<u8>, Quality)>;

    fn bits(out: &[Out]) -> Bits {
        out.iter()
            .map(|(t, v, q)| (*t, codec::value_to_vec(v), *q))
            .collect()
    }

    fn scan_rows(st: &Store, s: u32, from: u64, to: u64) -> Vec<Row> {
        let mut out = Vec::new();
        st.scan(s, from, to, |r| {
            out.push(r);
            true
        })
        .unwrap();
        out
    }

    /// `scan` + `Folder`: the answer `fold` must give.
    fn reference(rows: &[Row], from: u64, i: Option<u64>, r: Rollup, limit: usize) -> Bits {
        let mut f = Folder::new(from, i, r, limit);
        for row in rows {
            if !f.push(row.clone()) {
                break;
            }
        }
        bits(&f.finish())
    }

    fn reset_decoded() {
        BLOCKS_DECODED.with(|n| n.set(0));
    }

    fn decoded() -> u64 {
        BLOCKS_DECODED.with(Cell::get)
    }

    /// Every rollup × interval × limit of `fold` over `ranges` equals `scan`
    /// + `Folder`, bit for bit, for series 1..=3.
    pub(in crate::store) fn fold_matches(st: &Store, state: &str, ranges: &[(u64, u64)]) {
        fold_matches_of(st, state, ranges, &[1, 2, 3]);
    }

    /// [`fold_matches`] for the series of `series`.
    fn fold_matches_of(st: &Store, state: &str, ranges: &[(u64, u64)], series: &[u32]) {
        // the brief's intervals; 1 h also with `from` off the span grid
        let intervals = [
            (None, 0),
            (Some(MIN), 0),
            (Some(15 * MIN), 0),
            (Some(HOUR), 0),
            (Some(HOUR), 17 * MIN + 23 * SEC),
            (Some(DAY), 0),
        ];
        for &s in series {
            for &(start, len) in ranges {
                for (interval, off) in intervals {
                    let (from, to) = (start + off, start + off + len - 1);
                    let rows = scan_rows(st, s, from, to);
                    for &rollup in Rollup::ALL {
                        for limit in [100_000, 3] {
                            let want = reference(&rows, from, interval, rollup, limit);
                            let got = st
                                .fold(s, (from, to), interval, rollup, limit, u64::MAX)
                                .unwrap()
                                .expect("no bound");
                            assert!(
                                bits(&got) == want,
                                "{state}: series {s}, [{from}, {to}], {interval:?}, \
                                 {rollup:?}, limit {limit}: {} rows, want {}",
                                got.len(),
                                want.len()
                            );
                        }
                    }
                }
            }
        }
    }

    /// Three days of series 1..=3 every 60 s, read sealed in steps: up to
    /// 10:00 of the second day (a day file with blocks and tail spans, and
    /// the last day all in the tail), then all; then late rows into sealed
    /// spans (one on an equal `t`, one on a new `t`, one that does not
    /// decode, a span made all `bad`), before and after they are sealed
    /// again. A span that keeps a row that does not decode is decoded,
    /// never folded from its head.
    #[test]
    fn fold_equals_scan_and_folder() {
        let dir = temp("fold-eq");
        let st = Store::open(&dir).unwrap();
        let step = 60;
        let n = (3 * 86_400 / step) as usize;
        write_every(&st, &[1, 2, 3], BASE, (n, step), 600);
        let ranges = [
            // 1 h across the day boundary
            (BASE + DAY - 30 * MIN, HOUR),
            (BASE + 12 * HOUR, DAY),
            (BASE, 3 * DAY),
            // a day that starts and ends inside spans
            (BASE + 6 * HOUR + 7 * MIN + 3 * SEC + 123, DAY - 11 * SEC),
        ];
        // the spans before `end` sealed, the rest in the tail
        let sealed_to = |end: u64| end + SPAN_US + SEAL_GRACE_US - 1;
        st.seal(sealed_to(BASE + DAY + 10 * HOUR), usize::MAX)
            .unwrap();
        fold_matches(&st, "sealed to day 2 10:00", &ranges);
        st.seal(FAR, usize::MAX).unwrap();
        fold_matches(&st, "all sealed", &ranges);

        let i_of = |t: u64| ((t - BASE) / (step * SEC)) as usize;
        let at = |t: u64| t_of(BASE, i_of(t), step);
        let mut late = Vec::new();
        for s in 1..=3 {
            // an equal `t`, a value of another kind
            late.push((
                s,
                at(BASE + DAY + 5 * HOUR),
                encode_row(&Value::Float(-0.0), Quality::Good),
            ));
            // a new `t` in a sealed span
            late.push((
                s,
                at(BASE + DAY + 5 * HOUR + 2 * MIN) + 11 * SEC,
                encode_row(&Value::Int(-7), Quality::Uncertain),
            ));
            // a row that does not decode
            late.push((s, BASE + DAY + 7 * HOUR + 3 * SEC, vec![0xff]));
            // a whole span made `bad`
            let span = BASE + DAY + 9 * HOUR;
            for i in i_of(span)..i_of(span + SPAN_US) {
                late.push((
                    s,
                    t_of(BASE, i, step),
                    encode_row(&Value::Float(1.0), Quality::Bad),
                ));
            }
            // a row on a 1 h window edge of the unaligned windows
            late.push((
                s,
                BASE + DAY + 2 * HOUR + 17 * MIN + 23 * SEC,
                encode_row(&Value::UInt(5), Quality::Good),
            ));
        }
        st.write(&late).unwrap();
        fold_matches(&st, "late rows in the tail", &ranges);
        st.seal(FAR, usize::MAX).unwrap();
        fold_matches(&st, "late rows sealed", &ranges);
        let decodes = |span: u64| {
            reset_decoded();
            let to = span + SPAN_US - 1;
            st.fold(1, (span, to), None, Rollup::Avg, 10, u64::MAX)
                .unwrap()
                .unwrap();
            decoded()
        };
        let kept = BASE + DAY + 7 * HOUR;
        assert_eq!(decodes(kept), 1, "the tail keeps a row of this span");
        assert_eq!(decodes(kept + SPAN_US), 0, "its neighbour has none");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// 30 days of one series every `step_s` seconds, sealed: `avg` per hour
    /// over all of it reads 2 880 heads, within a bound of 5 000 that the
    /// rows themselves pass, and decodes no block.
    fn headers_only(name: &str, step_s: u64) {
        let dir = temp(name);
        let st = Store::open(&dir).unwrap();
        // one write: one commit per day file
        let n = (30 * 86_400 / step_s) as usize;
        write_every(&st, &[1], BASE, (n, step_s), n);
        st.seal(FAR, usize::MAX).unwrap();
        let (from, to) = (BASE, BASE + 30 * DAY - 1);
        let rows = scan_rows(&st, 1, from, to);
        assert!(rows.len() > 5_000, "the rows pass the bound");
        reset_decoded();
        let got = st
            .fold(1, (from, to), Some(HOUR), Rollup::Avg, 100_000, 5_000)
            .unwrap()
            .expect("heads only: within 5 000");
        assert_eq!(decoded(), 0, "no block decoded");
        assert_eq!(got.len(), 30 * 24);
        assert!(bits(&got) == reference(&rows, from, Some(HOUR), Rollup::Avg, 100_000));
        // one head more than the bound is too many
        assert_eq!(
            st.fold(
                1,
                (from, to),
                Some(HOUR),
                Rollup::Avg,
                100_000,
                30 * 24 * 4 - 1
            )
            .unwrap(),
            None
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn long_aligned_rollup_reads_headers_only() {
        headers_only("fold-30d", 120);
    }

    /// The brief's data: 30 days at 1 Hz (2.59 M rows).
    #[test]
    #[ignore = "large: run by hand"]
    fn long_aligned_rollup_reads_headers_only_1hz() {
        headers_only("fold-30d-1hz", 1);
    }

    /// Late rows into a span with no block (a gap), right before sealed
    /// spans folded from their heads, in the same window: the tail rows go
    /// to the folder before the heads, so the answer is `scan` + `Folder`'s.
    #[test]
    fn tail_rows_before_a_head_folded_span_come_first() {
        let dir = temp("fold-gap");
        let st = Store::open(&dir).unwrap();
        // 00:00–01:00 and 01:15–03:00 every 60 s; the span 01:00 is a gap
        write_every(&st, &[1], BASE, (60, 60), 600);
        write_every(&st, &[1], BASE + HOUR + SPAN_US, (105, 60), 600);
        st.seal(FAR, usize::MAX).unwrap();
        let late: Vec<_> = [(5, 2.5), (10, -4.0)]
            .into_iter()
            .map(|(m, v)| {
                let t = BASE + HOUR + m * MIN + 1;
                (1, t, encode_row(&Value::Float(v), Quality::Good))
            })
            .collect();
        st.write(&late).unwrap();
        let (from, to) = (BASE, BASE + 3 * HOUR - 1);
        let rows = scan_rows(&st, 1, from, to);
        for interval in [Some(HOUR), Some(2 * HOUR), None] {
            for &rollup in Rollup::ALL {
                let raw = interval.is_none() && rollup == Rollup::None;
                reset_decoded();
                let got = st
                    .fold(1, (from, to), interval, rollup, 100_000, u64::MAX)
                    .unwrap()
                    .unwrap();
                if !raw {
                    assert_eq!(decoded(), 0, "{interval:?} {rollup:?}: heads only");
                }
                assert!(
                    bits(&got) == reference(&rows, from, interval, rollup, 100_000),
                    "{interval:?} {rollup:?}: as scan + Folder"
                );
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// 1 h windows from 00:17:23 over a day of sealed 10 s samples: each
    /// window covers three whole blocks and shares a cut one with the next,
    /// so a fold decodes at most two blocks per window.
    #[test]
    fn unaligned_hour_windows_decode_only_edges() {
        let dir = temp("fold-edges");
        let st = Store::open(&dir).unwrap();
        write_every(&st, &[1, 2], BASE, (2 * 8_640, 10), 600);
        st.seal(FAR, usize::MAX).unwrap();
        let from = BASE + 17 * MIN + 23 * SEC;
        let to = from + DAY - 1;
        for s in [1, 2] {
            let rows = scan_rows(&st, s, from, to);
            for rollup in [Rollup::Avg, Rollup::First, Rollup::Delta, Rollup::Count] {
                reset_decoded();
                let got = st
                    .fold(s, (from, to), Some(HOUR), rollup, 100_000, u64::MAX)
                    .unwrap()
                    .unwrap();
                let n = decoded();
                assert!(n <= 2 * 24, "{rollup:?}: {n} blocks decoded for 24 windows");
                assert!(n >= 24, "{rollup:?}: each cut block is decoded ({n})");
                assert!(bits(&got) == reference(&rows, from, Some(HOUR), rollup, 100_000));
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Final review C1: `fold` passes over a block to decode that does not
    /// decode or is gone (it counts 1, as `scan` passes it over: raw reads
    /// and windows that cut such spans answer what `scan` + `Folder`
    /// answer), decodes the block of a head that does not decode, and folds
    /// a span from a head that decodes when the head can stand for it,
    /// without reading the block (ADR 0053: an accepted difference from
    /// `scan`).
    #[test]
    fn fold_passes_over_blocks_that_do_not_read() {
        use super::super::blocks::tests::{remove_block, spoil_block, spoil_head, warnings};
        let dir = temp("fold-bad");
        let st = Store::open(&dir).unwrap();
        let d = (BASE / DAY) as i64;
        // series 1..=3 (floats, ints, strings and mixed) and 4, 5 (plain
        // floats), 4 h every 10 s: 16 spans each
        write_every(&st, &[1, 2, 3], BASE, (4 * 360, 10), 600);
        st.write(
            &(0..4 * 360u64)
                .flat_map(|i| {
                    let t = BASE + i * 10 * SEC;
                    [4, 5].map(|s| (s, t, encode_row(&Value::Float(i as f64), Quality::Good)))
                })
                .collect::<Vec<_>>(),
        )
        .unwrap();
        st.seal(FAR, usize::MAX).unwrap();
        let (from, to) = (BASE, BASE + 4 * HOUR - 1);
        let hours = |s| {
            bits(
                &st.fold(s, (from, to), Some(HOUR), Rollup::Avg, 100, u64::MAX)
                    .unwrap()
                    .unwrap(),
            )
        };
        let before: Vec<Bits> = (1..=5).map(hours).collect();
        // series 1 and 4: a block that does not decode with a late tail row
        // in its span, and one without; series 2: a head that does not
        // decode; series 3 and 5: a head without its block
        let late = BASE + HOUR + 33 * SEC + 1;
        for s in [1, 4] {
            spoil_block(&st, d, (s, BASE + HOUR));
            spoil_block(&st, d, (s, BASE + 2 * HOUR));
            st.write(&[(s, late, encode_row(&Value::Float(-3.0), Quality::Good))])
                .unwrap();
        }
        spoil_head(&st, d, (2, BASE + HOUR));
        for s in [3, 5] {
            remove_block(&st, d, (s, BASE + 2 * HOUR));
        }
        // raw reads and windows that cut the bad spans (hours from 00:07:23)
        // decode them: the answer is scan + Folder's
        let cut = 7 * MIN + 23 * SEC;
        for s in 1..=5 {
            for (a, b, interval, rollup) in [
                (from, to, None, Rollup::None),
                (from + cut, to, Some(HOUR), Rollup::Avg),
                (from + cut, to, Some(HOUR), Rollup::Max),
                (
                    BASE + HOUR + 5 * MIN,
                    BASE + 2 * HOUR + 20 * MIN,
                    Some(MIN),
                    Rollup::Count,
                ),
            ] {
                let rows = scan_rows(&st, s, a, b);
                let w = warnings();
                let got = st
                    .fold(s, (a, b), interval, rollup, 100_000, u64::MAX)
                    .unwrap()
                    .unwrap();
                assert!(warnings() - w <= 1, "one warning per call");
                assert!(
                    bits(&got) == reference(&rows, a, interval, rollup, 100_000),
                    "series {s} [{a}, {b}] {interval:?} {rollup:?}"
                );
            }
        }
        // a head that does not decode: every read is scan + Folder's
        fold_matches_of(
            &st,
            "a head that does not decode",
            &[(BASE, 4 * HOUR)],
            &[2],
        );
        // aligned hours: a span with a tail row is decoded and passed over
        // (its tail row stays); a bad block without one, and a head without
        // its block, are folded from their heads: the data as written
        let s4 = hours(4);
        assert!(s4[2] == before[3][2], "the bad block's hour, from its head");
        assert!(
            s4[1] != before[3][1],
            "the hour with a tail row was decoded"
        );
        let rows = scan_rows(&st, 4, BASE + HOUR, BASE + 2 * HOUR - 1);
        assert!(
            s4[1..2] == reference(&rows, BASE + HOUR, Some(HOUR), Rollup::Avg, 100)[..],
            "that hour as scan + Folder: its tail row and three heads"
        );
        assert!(
            hours(5) == before[4],
            "a head without its block, from the head"
        );
        // 15 heads, the block passed over (1) and its tail row (1)
        let bound = |max| {
            st.fold(4, (from, to), Some(HOUR), Rollup::Avg, 100, max)
                .unwrap()
        };
        assert!(bound(17).is_some());
        assert!(bound(16).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
