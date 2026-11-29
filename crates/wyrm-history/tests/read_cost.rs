//! The measurement behind ADR 0053: what a history read costs in the row
//! store, and what a column-block layout with per-block aggregates costs on
//! the same data (a prototype codec kept here, not the product's). The
//! "before" of ADR 0053; its build adds the product's blocks beside it.
//!
//! `cargo test --release -p wyrm-history --test read_cost -- --ignored --nocapture`
//!
//! Data: `SERIES` series at 1 Hz for `DAYS` days, written as the historian
//! writes them (one `Store::write` per `BATCH_S` seconds of every series).
//! Values look like a scaled sensor: a daily sine, noise, two decimals;
//! timestamps carry a poll jitter of up to 5 ms; one minute a day is `bad`.
//!
//! Row store = `Store::scan` + `Folder`, exactly the body of
//! `Historian::query` without its task and permit.
//! Column blocks = one redb row per series and UTC hour: a fixed header
//! (count, count of non-bad samples, first/last time, first/last/min/max/sum
//! of the non-bad values), timestamps as delta-of-delta varints, values as
//! XOR with the previous one (zero bytes trimmed), qualities as runs. A
//! rollup whose window covers a block whole reads only the header.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    reason = "test code: a failed step fails the test"
)]

use redb::{Database, ReadableDatabase, ReadableTableMetadata, TableDefinition};
use std::path::{Path, PathBuf};
use std::time::Instant;
use wyrm_bench::{Allocs, Lat};
use wyrm_core::{Quality, Value};
use wyrm_history::store::NewRow;
use wyrm_history::time::US_PER_DAY;
use wyrm_history::{encode_row, Folder, Rollup, Store};

#[global_allocator]
static A: wyrm_bench::Counting = wyrm_bench::Counting;

const SERIES: u32 = 10;
const DAYS: u64 = 30;
const BATCH_S: u64 = 600;
const US_S: u64 = 1_000_000;
const US_H: u64 = 3600 * US_S;
const T0: u64 = 20_400 * US_PER_DAY;
/// The series every query reads.
const Q_SERIES: usize = 3;

const BLOCKS: TableDefinition<(u32, u64), &[u8]> = TableDefinition::new("blocks");
/// Variant "summaries beside rows": only the 64-byte header per series and hour.
const SUMMARY: TableDefinition<(u32, u64), &[u8]> = TableDefinition::new("summary");
/// The row store's own tables, read for their sizes.
const ROWS: TableDefinition<(u32, u64), &[u8]> = TableDefinition::new("rows");
const CHANGES: TableDefinition<u64, (u32, u64)> = TableDefinition::new("changes");

// ---------------------------------------------------------------- data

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
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn sample(rng: &mut Rng, s: u32, i: u64) -> (u64, f64, Quality) {
    let t = T0 + i * US_S + rng.next() % 5000;
    let phase = (i % 86_400) as f64 / 86_400.0 * std::f64::consts::TAU;
    let raw = 20.0 + f64::from(s) + 5.0 * phase.sin() + (rng.unit() - 0.5) * 0.4;
    let v = (raw * 100.0).round() / 100.0;
    let q = if (40_000..40_060).contains(&(i % 86_400)) {
        Quality::Bad
    } else {
        Quality::Good
    };
    (t, v, q)
}

/// All samples, per series, in time order.
fn data() -> Vec<Vec<(u64, f64, Quality)>> {
    let n = DAYS * 86_400;
    (0..SERIES)
        .map(|s| {
            let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ (u64::from(s) + 1));
            (0..n).map(|i| sample(&mut rng, s, i)).collect()
        })
        .collect()
}

// ------------------------------------------------------------ the codec

fn put_varint(out: &mut Vec<u8>, mut x: u64) {
    while x >= 0x80 {
        out.push((x as u8) | 0x80);
        x >>= 7;
    }
    out.push(x as u8);
}

fn get_varint(b: &[u8], p: &mut usize) -> u64 {
    let (mut x, mut shift) = (0u64, 0);
    loop {
        let byte = b[*p];
        *p += 1;
        x |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return x;
        }
        shift += 7;
    }
}

fn zz(x: i64) -> u64 {
    ((x << 1) ^ (x >> 63)) as u64
}
fn unzz(x: u64) -> i64 {
    ((x >> 1) as i64) ^ -((x & 1) as i64)
}

const HEADER: usize = 64;

#[derive(Debug, Clone, Copy)]
struct Head {
    n: u32,
    nb: u32,
    t_first: u64,
    t_last: u64,
    first: f64,
    last: f64,
    min: f64,
    max: f64,
    sum: f64,
}

fn encode_block(rows: &[(u64, f64, Quality)]) -> Vec<u8> {
    let mut h = Head {
        n: rows.len() as u32,
        nb: 0,
        t_first: rows[0].0,
        t_last: rows[rows.len() - 1].0,
        first: f64::NAN,
        last: f64::NAN,
        min: f64::INFINITY,
        max: f64::NEG_INFINITY,
        sum: 0.0,
    };
    for &(_, v, q) in rows {
        if q == Quality::Bad {
            continue;
        }
        if h.nb == 0 {
            h.first = v;
        }
        h.last = v;
        h.min = h.min.min(v);
        h.max = h.max.max(v);
        h.sum += v;
        h.nb += 1;
    }
    let mut out = Vec::with_capacity(HEADER + rows.len() * 4);
    out.extend_from_slice(&h.n.to_le_bytes());
    out.extend_from_slice(&h.nb.to_le_bytes());
    for x in [h.t_first, h.t_last] {
        out.extend_from_slice(&x.to_le_bytes());
    }
    for x in [h.first, h.last, h.min, h.max, h.sum] {
        out.extend_from_slice(&x.to_le_bytes());
    }
    // timestamps: delta of delta
    let (mut prev, mut prev_d) = (h.t_first, 0i64);
    for &(t, _, _) in &rows[1..] {
        let d = (t - prev) as i64;
        put_varint(&mut out, zz(d - prev_d));
        prev = t;
        prev_d = d;
    }
    // values: XOR with the previous, zero bytes trimmed on both ends
    let mut pb = 0u64;
    for (i, &(_, v, _)) in rows.iter().enumerate() {
        let bits = v.to_bits();
        if i == 0 {
            out.extend_from_slice(&bits.to_le_bytes());
        } else {
            let x = bits ^ pb;
            if x == 0 {
                out.push(0);
            } else {
                let lz = (x.leading_zeros() / 8) as u8;
                let tz = (x.trailing_zeros() / 8) as u8;
                out.push((lz << 4) | tz);
                let len = 8 - lz - tz;
                let le = (x >> (u32::from(tz) * 8)).to_le_bytes();
                out.extend_from_slice(&le[..len as usize]);
            }
        }
        pb = bits;
    }
    // qualities: runs
    let mut i = 0;
    while i < rows.len() {
        let q = rows[i].2;
        let mut j = i;
        while j < rows.len() && rows[j].2 == q {
            j += 1;
        }
        out.push(q.code());
        put_varint(&mut out, (j - i) as u64);
        i = j;
    }
    out
}

fn head(b: &[u8]) -> Head {
    let u32_at = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let u64_at = |o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap());
    let f64_at = |o: usize| f64::from_bits(u64_at(o));
    Head {
        n: u32_at(0),
        nb: u32_at(4),
        t_first: u64_at(8),
        t_last: u64_at(16),
        first: f64_at(24),
        last: f64_at(32),
        min: f64_at(40),
        max: f64_at(48),
        sum: f64_at(56),
    }
}

/// Decode a whole block into `ts`, `vs`, `qs` (cleared first).
fn decode_block(b: &[u8], ts: &mut Vec<u64>, vs: &mut Vec<f64>, qs: &mut Vec<u8>) {
    let h = head(b);
    let n = h.n as usize;
    ts.clear();
    vs.clear();
    qs.clear();
    let mut p = HEADER;
    let (mut t, mut d) = (h.t_first, 0i64);
    ts.push(t);
    for _ in 1..n {
        d += unzz(get_varint(b, &mut p));
        t = (t as i64 + d) as u64;
        ts.push(t);
    }
    let mut bits = u64::from_le_bytes(b[p..p + 8].try_into().unwrap());
    p += 8;
    vs.push(f64::from_bits(bits));
    for _ in 1..n {
        let c = b[p];
        p += 1;
        if c != 0 {
            let (lz, tz) = (c >> 4, c & 0x0f);
            let len = (8 - lz - tz) as usize;
            let mut le = [0u8; 8];
            le[..len].copy_from_slice(&b[p..p + len]);
            p += len;
            bits ^= u64::from_le_bytes(le) << (u32::from(tz) * 8);
        }
        vs.push(f64::from_bits(bits));
    }
    while qs.len() < n {
        let q = b[p];
        p += 1;
        let run = get_varint(b, &mut p) as usize;
        qs.extend(std::iter::repeat_n(q, run));
    }
}

// ------------------------------------------------------- column queries

#[derive(Default, Clone, Copy)]
struct Acc {
    n: u64,
    first: f64,
    last: f64,
    min: f64,
    max: f64,
    sum: f64,
}
impl Acc {
    fn add(&mut self, v: f64) {
        if self.n == 0 {
            self.first = v;
            self.min = v;
            self.max = v;
        }
        self.last = v;
        self.min = self.min.min(v);
        self.max = self.max.max(v);
        self.sum += v;
        self.n += 1;
    }
    fn add_head(&mut self, h: &Head) {
        if h.nb == 0 {
            return;
        }
        if self.n == 0 {
            self.first = h.first;
            self.min = h.min;
            self.max = h.max;
        }
        self.last = h.last;
        self.min = self.min.min(h.min);
        self.max = self.max.max(h.max);
        self.sum += h.sum;
        self.n += u64::from(h.nb);
    }
    fn value(&self, r: Rollup) -> f64 {
        match r {
            Rollup::Avg => self.sum / self.n as f64,
            Rollup::Min => self.min,
            Rollup::Max => self.max,
            Rollup::Sum => self.sum,
            Rollup::Count => self.n as f64,
            Rollup::First => self.first,
            Rollup::Last => self.last,
            other => panic!("not in the spike: {other:?}"),
        }
    }
}

#[derive(Default)]
struct ColStats {
    blocks: u64,
    decoded: u64,
}

/// Raw rows of `[from, to]` from column blocks, through the same `Folder`.
fn col_raw(db: &Database, s: u32, from: u64, to: u64, limit: usize) -> (usize, ColStats) {
    let r = db.begin_read().unwrap();
    let t = r.open_table(BLOCKS).unwrap();
    let mut f = Folder::new(from, None, Rollup::None, limit);
    let mut st = ColStats::default();
    let (mut ts, mut vs, mut qs) = (Vec::new(), Vec::new(), Vec::new());
    'outer: for item in t.range((s, from - from % US_H)..=(s, to)).unwrap() {
        let (_, v) = item.unwrap();
        let b = v.value();
        st.blocks += 1;
        st.decoded += 1;
        decode_block(b, &mut ts, &mut vs, &mut qs);
        for i in 0..ts.len() {
            if ts[i] < from || ts[i] > to {
                continue;
            }
            let row = wyrm_history::Row {
                t: ts[i],
                v: Value::Float(vs[i]),
                q: Quality::try_from(qs[i]).unwrap(),
            };
            if !f.push(row) {
                break 'outer;
            }
        }
    }
    (f.finish().len(), st)
}

/// One value per interval (or one for the range), as `Folder` folds it.
fn col_rollup(
    db: &Database,
    table: TableDefinition<(u32, u64), &[u8]>,
    s: u32,
    from: u64,
    to: u64,
    interval: Option<u64>,
    rollup: Rollup,
) -> (Vec<(u64, f64)>, ColStats) {
    let r = db.begin_read().unwrap();
    let t = r.open_table(table).unwrap();
    let start_of = |ts: u64| match interval {
        Some(i) => from + (ts.saturating_sub(from) / i) * i,
        None => from,
    };
    let mut out = Vec::new();
    let mut win: Option<(u64, Acc)> = None;
    let mut st = ColStats::default();
    let (mut ts, mut vs, mut qs) = (Vec::new(), Vec::new(), Vec::new());
    let mut push = |win: &mut Option<(u64, Acc)>, start: u64, f: &dyn Fn(&mut Acc)| {
        if let Some((s0, acc)) = win {
            if *s0 != start {
                if acc.n > 0 {
                    out.push((*s0, acc.value(rollup)));
                }
                *win = None;
            }
        }
        let w = win.get_or_insert((start, Acc::default()));
        f(&mut w.1);
    };
    for item in t.range((s, from - from % US_H)..=(s, to)).unwrap() {
        let (_, v) = item.unwrap();
        let b = v.value();
        st.blocks += 1;
        let h = head(b);
        let whole =
            h.t_first >= from && h.t_last <= to && start_of(h.t_first) == start_of(h.t_last);
        if whole {
            push(&mut win, start_of(h.t_first), &|a| a.add_head(&h));
            continue;
        }
        st.decoded += 1;
        assert!(
            b.len() > HEADER,
            "a summary alone cannot answer a partial window"
        );
        decode_block(b, &mut ts, &mut vs, &mut qs);
        for i in 0..ts.len() {
            if ts[i] < from || ts[i] > to || qs[i] == Quality::Bad.code() {
                continue;
            }
            let v = vs[i];
            push(&mut win, start_of(ts[i]), &|a| a.add(v));
        }
    }
    if let Some((s0, acc)) = win {
        if acc.n > 0 {
            out.push((s0, acc.value(rollup)));
        }
    }
    (out, st)
}

// ---------------------------------------------------------- row queries

fn row_query(
    store: &Store,
    s: u32,
    from: u64,
    to: u64,
    interval: Option<u64>,
    rollup: Rollup,
    limit: usize,
) -> (Vec<(u64, Value, Quality)>, u64) {
    let mut f = Folder::new(from, interval, rollup, limit);
    let mut scanned = 0u64;
    store
        .scan(s, from, to, |r| {
            scanned += 1;
            f.push(r)
        })
        .unwrap();
    (f.finish(), scanned)
}

// --------------------------------------------------------------- build

fn dir_size(p: &Path) -> u64 {
    let mut total = 0;
    for e in std::fs::read_dir(p).unwrap() {
        let e = e.unwrap();
        let m = e.metadata().unwrap();
        total += if m.is_dir() {
            dir_size(&e.path())
        } else {
            m.len()
        };
    }
    total
}

fn fresh_dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

// ---------------------------------------------------------------- test

struct Q {
    name: &'static str,
    from: u64,
    to: u64,
    interval: Option<u64>,
    rollup: Rollup,
    reps: usize,
}

fn ms(us: f64) -> String {
    format!("{:.2}", us / 1000.0)
}

#[test]
#[ignore = "measurement, run by hand"]
fn perf_history_read() {
    let data = data();
    let per_series = data[0].len() as u64;
    let total = per_series * u64::from(SERIES);
    println!(
        "data: {SERIES} series × {DAYS} days at 1 Hz = {total} rows ({per_series} per series)"
    );

    // --- row store, written as the historian writes
    let rdir = fresh_dir("hist-rows");
    let store = Store::open(&rdir).unwrap();
    let ids: Vec<u32> = (0..SERIES)
        .map(|s| {
            store
                .series_id(&format!("wy/perf/downstream/mock/p{s}/~val"), true)
                .unwrap()
                .unwrap()
        })
        .collect();
    let t = Instant::now();
    let mut batch: Vec<NewRow> = Vec::with_capacity((BATCH_S * u64::from(SERIES)) as usize);
    for chunk in (0..per_series).step_by(BATCH_S as usize) {
        batch.clear();
        for (s, rows) in data.iter().enumerate() {
            for &(ts, v, q) in &rows[chunk as usize..((chunk + BATCH_S).min(per_series)) as usize] {
                batch.push((ids[s], ts, encode_row(&Value::Float(v), q)));
            }
        }
        store.write(&batch).unwrap();
    }
    let row_write = t.elapsed();
    drop(store);
    let row_bytes = dir_size(&rdir);

    // --- column blocks, one per series and hour
    let cdir = fresh_dir("hist-cols");
    let cpath = cdir.join("cols.redb");
    let mut b = redb::Builder::new();
    b.set_cache_size(8 << 20);
    let cdb = b.create(&cpath).unwrap();
    let t = Instant::now();
    let mut body_bytes = 0u64;
    for day in 0..DAYS {
        let txn = cdb.begin_write().unwrap();
        {
            let mut tab = txn.open_table(BLOCKS).unwrap();
            let mut sum = txn.open_table(SUMMARY).unwrap();
            for (s, rows) in data.iter().enumerate() {
                for h in 0..24 {
                    let i0 = ((day * 24 + h) * 3600) as usize;
                    let blk = encode_block(&rows[i0..i0 + 3600]);
                    body_bytes += blk.len() as u64;
                    let k = (ids[s], T0 + (day * 24 + h) * US_H);
                    tab.insert(k, blk.as_slice()).unwrap();
                    sum.insert(k, &blk[..HEADER]).unwrap();
                }
            }
        }
        txn.commit().unwrap();
    }
    let col_write = t.elapsed();
    drop(cdb);
    let col_bytes = dir_size(&cdir);

    println!(
        "row store: write {:.1} s ({:.0} rows/s), {:.1} MiB on disk, {:.1} B/row",
        row_write.as_secs_f64(),
        total as f64 / row_write.as_secs_f64(),
        row_bytes as f64 / 1048576.0,
        row_bytes as f64 / total as f64
    );
    println!(
        "col blocks: bulk build {:.2} s, {:.1} MiB on disk, {:.2} B/row (encoded blocks {:.2} B/row)",
        col_write.as_secs_f64(),
        col_bytes as f64 / 1048576.0,
        col_bytes as f64 / total as f64,
        body_bytes as f64 / total as f64
    );

    // --- check: the codec round-trips one block exactly
    {
        let blk = encode_block(&data[0][..3600]);
        let (mut ts, mut vs, mut qs) = (Vec::new(), Vec::new(), Vec::new());
        decode_block(&blk, &mut ts, &mut vs, &mut qs);
        for (i, &(t0, v0, q0)) in data[0][..3600].iter().enumerate() {
            assert_eq!(
                (ts[i], vs[i].to_bits(), qs[i]),
                (t0, v0.to_bits(), q0.code())
            );
        }
    }

    let store = Store::open(&rdir).unwrap();
    let cdb = b.open(&cpath).unwrap();
    let s = ids[Q_SERIES];
    let day = |d: u64| T0 + d * US_PER_DAY;
    let end = |d: u64| T0 + d * US_PER_DAY - 1;
    let qs = [
        Q {
            name: "raw 1 h",
            from: day(10),
            to: day(10) + US_H - 1,
            interval: None,
            rollup: Rollup::None,
            reps: 50,
        },
        Q {
            name: "raw 1 day",
            from: day(10),
            to: end(11),
            interval: None,
            rollup: Rollup::None,
            reps: 10,
        },
        Q {
            name: "avg/1 min, 1 day",
            from: day(10),
            to: end(11),
            interval: Some(60 * US_S),
            rollup: Rollup::Avg,
            reps: 10,
        },
        Q {
            name: "avg/1 h, 7 days",
            from: day(10),
            to: end(17),
            interval: Some(US_H),
            rollup: Rollup::Avg,
            reps: 5,
        },
        Q {
            name: "max/1 day, 30 days",
            from: day(0),
            to: end(DAYS),
            interval: Some(US_PER_DAY),
            rollup: Rollup::Max,
            reps: 3,
        },
        Q {
            name: "avg/1 h, 30 days",
            from: day(0),
            to: end(DAYS),
            interval: Some(US_H),
            rollup: Rollup::Avg,
            reps: 3,
        },
        Q {
            name: "avg, 30 days",
            from: day(0),
            to: end(DAYS),
            interval: None,
            rollup: Rollup::Avg,
            reps: 3,
        },
    ];

    println!();
    println!(
        "| query | rows read | row store p50 ms | allocs/query | col blocks p50 ms | allocs/query | blocks (decoded) | speed-up | summaries only p50 ms |"
    );
    println!("|---|---|---|---|---|---|---|---|---|");
    for q in &qs {
        // row store
        let mut lat = Lat::new();
        let (mut out_r, mut scanned) = (Vec::new(), 0);
        let a0 = Allocs::read();
        for _ in 0..q.reps {
            let t = Instant::now();
            let (o, n) = row_query(&store, s, q.from, q.to, q.interval, q.rollup, 100_000);
            lat.push(t.elapsed());
            out_r = o;
            scanned = n;
        }
        let ar = Allocs::read().since(a0).calls_per(q.reps as u64);
        let r50 = lat.pct(50.0);

        // column blocks
        let mut lat = Lat::new();
        let mut st = ColStats::default();
        let a0 = Allocs::read();
        let mut out_c: Vec<(u64, f64)> = Vec::new();
        let mut raw_len = 0;
        for _ in 0..q.reps {
            let t = Instant::now();
            if q.interval.is_none() && q.rollup == Rollup::None {
                let (n, s2) = col_raw(&cdb, s, q.from, q.to, 100_000);
                raw_len = n;
                st = s2;
            } else {
                let (o, s2) = col_rollup(&cdb, BLOCKS, s, q.from, q.to, q.interval, q.rollup);
                out_c = o;
                st = s2;
            }
            lat.push(t.elapsed());
        }
        let ac = Allocs::read().since(a0).calls_per(q.reps as u64);
        let c50 = lat.pct(50.0);

        // summaries beside the rows: only for windows of whole hours
        let s50 = if q.interval.is_some_and(|i| i >= US_H)
            || (q.interval.is_none() && q.rollup != Rollup::None)
        {
            let mut lat = Lat::new();
            for _ in 0..q.reps.max(20) {
                let t = Instant::now();
                let (o, _) = col_rollup(&cdb, SUMMARY, s, q.from, q.to, q.interval, q.rollup);
                lat.push(t.elapsed());
                assert_eq!(o.len(), out_c.len());
            }
            ms(lat.pct(50.0))
        } else {
            "-".into()
        };

        // the two answers agree
        if q.interval.is_none() && q.rollup == Rollup::None {
            assert_eq!(raw_len, out_r.len(), "{}", q.name);
        } else {
            assert_eq!(out_c.len(), out_r.len(), "{}", q.name);
            for ((tc, vc), (tr, vr, _)) in out_c.iter().zip(&out_r) {
                let vr = vr.as_f64().unwrap();
                assert_eq!(tc, tr, "{}", q.name);
                assert!(
                    (vc - vr).abs() <= 1e-9 * vr.abs().max(1.0),
                    "{}: {vc} vs {vr}",
                    q.name
                );
            }
        }
        println!(
            "| {} | {} | {} | {:.0} | {} | {:.0} | {} ({}) | {:.1}× | {} |",
            q.name,
            scanned,
            ms(r50),
            ar,
            ms(c50),
            ac,
            st.blocks,
            st.decoded,
            r50 / c50,
            s50
        );
    }

    // --- first query after open (redb cache empty, OS page cache warm)
    drop(store);
    drop(cdb);
    let store = Store::open(&rdir).unwrap();
    let t = Instant::now();
    let (_, n) = row_query(
        &store,
        s,
        day(0),
        end(DAYS),
        Some(US_H),
        Rollup::Avg,
        100_000,
    );
    let r_first = t.elapsed();
    let cdb = b.open(&cpath).unwrap();
    let t = Instant::now();
    let _ = col_rollup(&cdb, BLOCKS, s, day(0), end(DAYS), Some(US_H), Rollup::Avg);
    let c_first = t.elapsed();
    println!();
    println!(
        "first query after open, avg/1 h over 30 days ({n} rows): row store {:.1} ms, col blocks {:.2} ms",
        r_first.as_secs_f64() * 1000.0,
        c_first.as_secs_f64() * 1000.0
    );
    drop(store);
    drop(cdb);

    // --- what the row store's bytes are, and what compaction gives back
    let (mut rows_st, mut rows_meta, mut ch_st, mut ch_meta, mut frag) =
        (0u64, 0u64, 0u64, 0u64, 0u64);
    let days_dir = rdir.join("v2/days");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&days_dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    for f in &files {
        let mut db = redb::Builder::new().open(f).unwrap();
        {
            let r = db.begin_read().unwrap();
            let rt = r.open_table(ROWS).unwrap().stats().unwrap();
            let ct = r.open_table(CHANGES).unwrap().stats().unwrap();
            rows_st += rt.stored_bytes();
            rows_meta += rt.metadata_bytes();
            ch_st += ct.stored_bytes();
            ch_meta += ct.metadata_bytes();
            frag += rt.fragmented_bytes() + ct.fragmented_bytes();
        }
        db.compact().unwrap();
    }
    let row_compacted = dir_size(&rdir);
    let mut cdb2 = b.open(&cpath).unwrap();
    let (bst, sst) = {
        let r = cdb2.begin_read().unwrap();
        let bt = r.open_table(BLOCKS).unwrap().stats().unwrap();
        let st = r.open_table(SUMMARY).unwrap().stats().unwrap();
        (
            bt.stored_bytes() + bt.metadata_bytes(),
            st.stored_bytes() + st.metadata_bytes(),
        )
    };
    cdb2.compact().unwrap();
    drop(cdb2);
    let col_compacted = dir_size(&cdir);
    let per = |x: u64| x as f64 / total as f64;
    println!();
    println!(
        "row store, B/row: rows stored {:.1} + rows B-tree {:.1}, journal stored {:.1} + journal B-tree {:.1}, fragmented {:.1}; files {:.1} before, {:.1} after compaction",
        per(rows_st), per(rows_meta), per(ch_st), per(ch_meta), per(frag), per(row_bytes), per(row_compacted)
    );
    println!(
        "col file, B/row: blocks {:.2}, summaries {:.3}; file {:.2} before, {:.2} after compaction",
        per(bst),
        per(sst),
        per(col_bytes),
        per(col_compacted)
    );
    println!(
        "today's limit MAX_SCAN = {} rows: at 1 Hz one query reaches {:.0} days",
        wyrm_history::query::MAX_SCAN,
        wyrm_history::query::MAX_SCAN as f64 / 86_400.0
    );
}
