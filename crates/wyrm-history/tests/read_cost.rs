//! What a history read, a write and the disk cost in the product store
//! (column blocks, ADR 0053). The "before" of the ADR (the row store, a
//! spike measured 2026-11-29) is its Context table; the spike's code (the
//! row store and a prototype codec) is in commit `89653d4f`, in this file.
//! This test measures the built store on the same data.
//!
//! `cargo test --release -p wyrm-history --test read_cost -- --ignored --nocapture --test-threads 1`
//! (one at a time: the tests share stores and the machine)
//! (`tool/perf.sh history`; one `PERF` line per figure).
//!
//! Data: `SERIES` series at 1 Hz for `DAYS` days, written as the historian
//! writes them (one `Store::write` per `BATCH_S` seconds of every series,
//! then `Store::seal` with the engine's budget). Values look like a scaled
//! sensor: a daily sine, noise, two decimals; timestamps carry a poll jitter
//! of up to 5 ms; one minute a day is `bad`. A second store holds one series
//! for `LONG_DAYS` days.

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

use redb::{ReadableDatabase, ReadableTableMetadata, TableDefinition};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Instant;
use wyrm_bench::{Allocs, Lat, Perf};
use wyrm_core::{Quality, Value};
use wyrm_history::engine::SEAL_BUDGET;
use wyrm_history::query::MAX_SCAN;
use wyrm_history::store::{ChangeLimit, NewRow};
use wyrm_history::time::US_PER_DAY;
use wyrm_history::{encode_row, Rollup, Store};

#[global_allocator]
static A: wyrm_bench::Counting = wyrm_bench::Counting;

const SERIES: u32 = 10;
const DAYS: u64 = 30;
const LONG_DAYS: u64 = 365;
const BATCH_S: u64 = 600;
const US_S: u64 = 1_000_000;
const US_H: u64 = 3600 * US_S;
const T0: u64 = 20_400 * US_PER_DAY;
/// The series every query reads.
const Q_SERIES: u32 = 3;

type Pair = TableDefinition<'static, (u32, u64), &'static [u8]>;
const BLOCKS: Pair = TableDefinition::new("blocks");
const HEADS: Pair = TableDefinition::new("heads");
const TAIL: Pair = TableDefinition::new("tail");
const JOURNAL: TableDefinition<u64, &[u8]> = TableDefinition::new("journal");
const CHANGES: TableDefinition<u64, (u32, u64)> = TableDefinition::new("changes");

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

fn fresh_dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Allocated bytes of a directory tree (`blocks() * 512`, as `du` counts).
fn allocated(p: &Path) -> u64 {
    let mut total = 0;
    for e in std::fs::read_dir(p).unwrap() {
        let e = e.unwrap();
        let m = e.metadata().unwrap();
        total += if m.is_dir() {
            allocated(&e.path())
        } else {
            m.blocks() * 512
        };
    }
    total
}

/// `READ_COST_REUSE=1`: read the stores a former run built (it kept them
/// in the target directory) instead of writing them again; `MAX_OPEN` and
/// the cache are constants, so each setting is one run over the same data.
/// `READ_COST_REUSE_LONG=1` does it for the 365-day store alone (its build
/// takes a quarter of an hour).
fn reuse() -> bool {
    std::env::var_os("READ_COST_REUSE").is_some()
}

fn reuse_long() -> bool {
    reuse() || std::env::var_os("READ_COST_REUSE_LONG").is_some()
}

/// The ids of the first `series` series of an existing store.
fn existing_ids(store: &Store, series: u32) -> Vec<u32> {
    (0..series)
        .map(|s| {
            store
                .series_id(&format!("wy/perf/downstream/mock/p{s}/~val"), false)
                .unwrap()
                .unwrap()
        })
        .collect()
}

struct Built {
    store: Store,
    ids: Vec<u32>,
    rows: u64,
    write_s: f64,
    seal_s: f64,
    /// Longest `seal` call of the run.
    seal_max_ms: f64,
}

/// `series` series for `days` days, written in `BATCH_S` batches, each
/// followed by the engine's seal.
fn build(dir: &Path, series: u32, days: u64) -> Built {
    let store = Store::open(dir).unwrap();
    let ids: Vec<u32> = (0..series)
        .map(|s| {
            store
                .series_id(&format!("wy/perf/downstream/mock/p{s}/~val"), true)
                .unwrap()
                .unwrap()
        })
        .collect();
    let mut rngs: Vec<Rng> = (0..series)
        .map(|s| Rng(0x9E37_79B9_7F4A_7C15 ^ (u64::from(s) + 1)))
        .collect();
    let per_series = days * 86_400;
    let mut batch: Vec<NewRow> = Vec::with_capacity((BATCH_S * u64::from(series)) as usize);
    let (mut write, mut seal) = (0.0, 0.0);
    let mut seal_max = 0.0f64;
    for i0 in (0..per_series).step_by(BATCH_S as usize) {
        batch.clear();
        for (s, rng) in rngs.iter_mut().enumerate() {
            for i in i0..(i0 + BATCH_S).min(per_series) {
                let (t, v, q) = sample(rng, s as u32, i);
                batch.push((ids[s], t, encode_row(&Value::Float(v), q)));
            }
        }
        let t = Instant::now();
        store.write(&batch).unwrap();
        write += t.elapsed().as_secs_f64();
        let now = T0 + (i0 + BATCH_S) * US_S;
        loop {
            let t = Instant::now();
            let r = store.seal(now, SEAL_BUDGET).unwrap();
            let e = t.elapsed().as_secs_f64();
            seal += e;
            seal_max = seal_max.max(e * 1000.0);
            if !r.more {
                break;
            }
        }
    }
    Built {
        store,
        ids,
        rows: per_series * u64::from(series),
        write_s: write,
        seal_s: seal,
        seal_max_ms: seal_max,
    }
}

/// Stored bytes of each table, summed over the day files.
#[derive(Default)]
struct Tables {
    blocks: u64,
    heads: u64,
    tail: u64,
    journal: u64,
    changes: u64,
}

fn tables(dir: &Path) -> Tables {
    let mut t = Tables::default();
    for e in std::fs::read_dir(dir.join("v2/days")).unwrap() {
        let db = redb::Builder::new().open(e.unwrap().path()).unwrap();
        let r = db.begin_read().unwrap();
        let sum = |s: redb::TableStats| s.stored_bytes() + s.metadata_bytes();
        t.blocks += sum(r.open_table(BLOCKS).unwrap().stats().unwrap());
        t.heads += sum(r.open_table(HEADS).unwrap().stats().unwrap());
        t.tail += sum(r.open_table(TAIL).unwrap().stats().unwrap());
        t.journal += sum(r.open_table(JOURNAL).unwrap().stats().unwrap());
        t.changes += sum(r.open_table(CHANGES).unwrap().stats().unwrap());
    }
    t
}

struct Q {
    name: &'static str,
    from: u64,
    to: u64,
    interval: Option<u64>,
    rollup: Rollup,
    reps: usize,
}

fn query(store: &Store, s: u32, q: &Q) -> usize {
    store
        .fold(s, (q.from, q.to), q.interval, q.rollup, 100_000, MAX_SCAN)
        .unwrap()
        .expect("under MAX_SCAN")
        .len()
}

fn run_queries(store: &Store, s: u32, qs: &[Q], tag: &str) {
    for q in qs {
        let mut lat = Lat::new();
        let a0 = Allocs::read();
        let mut n = 0;
        for _ in 0..q.reps {
            let t = Instant::now();
            n = query(store, s, q);
            lat.push(t.elapsed());
        }
        let a = Allocs::read().since(a0);
        let p50 = lat.pct(50.0);
        println!(
            "{}",
            Perf::new(&format!("history/read/{tag}/{}", q.name))
                .lat(&mut lat)
                .allocs_op(a.calls_per(q.reps as u64), a.bytes_per(q.reps as u64))
                .field("out_rows", n)
                .note(&format!("p50 {:.3} ms", p50 / 1000.0))
        );
    }
}

#[test]
#[ignore = "measurement, run by hand"]
fn perf_history_read() {
    let total = DAYS * 86_400 * u64::from(SERIES);
    println!("data: {SERIES} series × {DAYS} days at 1 Hz = {total} rows");

    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("hist-blocks");
    let (ids, store) = if reuse() {
        let store = Store::open(&dir).unwrap();
        (existing_ids(&store, SERIES), store)
    } else {
        // --- write with sealing as the engine does it
        let dir = fresh_dir("hist-blocks");
        let b = build(&dir, SERIES, DAYS);
        println!(
            "{}",
            Perf::new("history/write")
                .n(b.rows)
                .per_s(b.rows as f64 / (b.write_s + b.seal_s))
                .field("write_s", format!("{:.1}", b.write_s))
                .field("seal_s", format!("{:.1}", b.seal_s))
                .field(
                    "write_only_per_s",
                    format!("{:.0}", b.rows as f64 / b.write_s)
                )
                .field("seal_call_max_ms", format!("{:.1}", b.seal_max_ms))
                .note("write batches of 10 min + seal(now, SEAL_BUDGET) as the engine")
        );
        // --- disk, as the engine leaves it (the tail of the last minutes still in)
        drop(b.store);
        let steady = allocated(&dir);
        let t = tables(&dir);
        let per = |x: u64| x as f64 / total as f64;
        println!(
            "{}",
            Perf::new("history/disk/steady")
                .n(total)
                .field("alloc_B_per_sample", format!("{:.2}", per(steady)))
                .field("blocks", format!("{:.2}", per(t.blocks)))
                .field("heads", format!("{:.3}", per(t.heads)))
                .field("tail", format!("{:.3}", per(t.tail)))
                .field("journal", format!("{:.2}", per(t.journal)))
                .field("changes", format!("{:.3}", per(t.changes)))
                .note("B/sample, allocated bytes (blocks*512) and stored+btree per table")
        );
        // what compaction gives back (free pages of the tail and journal
        // entries that were written and then sealed)
        for e in std::fs::read_dir(dir.join("v2/days")).unwrap() {
            let mut db = redb::Builder::new().open(e.unwrap().path()).unwrap();
            db.compact().unwrap();
        }
        println!(
            "{}",
            Perf::new("history/disk/compacted")
                .n(total)
                .field("alloc_B_per_sample", format!("{:.2}", per(allocated(&dir))))
                .note("B/sample after redb compaction of every day file")
        );
        (b.ids, Store::open(&dir).unwrap())
    };
    let s = ids[Q_SERIES as usize];

    // --- reads, warm, `MAX_OPEN` as built
    let day = |d: u64| T0 + d * US_PER_DAY;
    let end = |d: u64| T0 + d * US_PER_DAY - 1;
    let avg_h = |name, d0, d1, reps| Q {
        name,
        from: day(d0),
        to: end(d1),
        interval: Some(US_H),
        rollup: Rollup::Avg,
        reps,
    };
    let qs = [
        Q {
            name: "raw_1h",
            from: day(10),
            to: day(10) + US_H - 1,
            interval: None,
            rollup: Rollup::None,
            reps: 50,
        },
        Q {
            name: "raw_1day",
            from: day(10),
            to: end(11),
            interval: None,
            rollup: Rollup::None,
            reps: 20,
        },
        Q {
            name: "avg_1min_1day",
            from: day(10),
            to: end(11),
            interval: Some(60 * US_S),
            rollup: Rollup::Avg,
            reps: 20,
        },
        avg_h("avg_1h_7days", 10, 17, 20),
        avg_h("avg_1h_30days", 0, DAYS, 20),
        Q {
            name: "max_1day_30days",
            from: day(0),
            to: end(DAYS),
            interval: Some(US_PER_DAY),
            rollup: Rollup::Max,
            reps: 20,
        },
    ];
    run_queries(&store, s, &qs, "30d");

    // --- first query after open
    drop(store);
    let t0 = Instant::now();
    let store = Store::open(&dir).unwrap();
    let open_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    let n = query(&store, s, &qs[4]);
    println!(
        "{}",
        Perf::new("history/read/30d/first_after_open_avg_1h_30days")
            .n(1)
            .field("p50_us", format!("{:.0}", t.elapsed().as_secs_f64() * 1e6))
            .field("out_rows", n)
            .field("open_ms", format!("{open_ms:.1}"))
            .note("Store::open with 30 day files, then the first 30-day query")
    );

    // --- a sink far behind: changes over sealed data, 5 000-row batches
    let limit = ChangeLimit {
        rows: 5_000,
        bytes: 16 << 20,
    };
    let (mut after, mut got) = (0u64, 0u64);
    let t = Instant::now();
    for _ in 0..200 {
        let c = store.changes(after, limit, |_| true).unwrap();
        got += c.rows.len() as u64;
        if c.next == after {
            break;
        }
        after = c.next;
    }
    let el = t.elapsed().as_secs_f64();
    println!(
        "{}",
        Perf::new("history/changes_sealed")
            .n(got)
            .per_s(got as f64 / el)
            .note("rows/s, 5 000-row batches over sealed blocks and journal blocks")
    );
    drop(store);

    // --- one seal of the full budget (catch-up: a day written, never sealed)
    if !reuse() {
        let d2 = fresh_dir("hist-seal");
        let st = Store::open(&d2).unwrap();
        let ids: Vec<u32> = (0..SERIES)
            .map(|s| {
                st.series_id(&format!("wy/perf/downstream/mock/p{s}/~val"), true)
                    .unwrap()
                    .unwrap()
            })
            .collect();
        let mut rngs: Vec<Rng> = (0..SERIES).map(|s| Rng(7 + u64::from(s))).collect();
        for i0 in (0..86_400u64).step_by(BATCH_S as usize) {
            let mut batch: Vec<NewRow> = Vec::new();
            for (s, rng) in rngs.iter_mut().enumerate() {
                for i in i0..i0 + BATCH_S {
                    let (t, v, q) = sample(rng, s as u32, i);
                    batch.push((ids[s], t, encode_row(&Value::Float(v), q)));
                }
            }
            st.write(&batch).unwrap();
        }
        let now = T0 + 2 * US_PER_DAY;
        let mut lat = Lat::new();
        let (mut calls, mut rows) = (0u64, 0u64);
        loop {
            let t = Instant::now();
            let r = st.seal(now, SEAL_BUDGET).unwrap();
            lat.push(t.elapsed());
            calls += 1;
            rows += r.rows;
            if !r.more {
                break;
            }
        }
        println!(
            "{}",
            Perf::new("history/seal_budget")
                .lat(&mut lat)
                .field("calls", calls)
                .field("rows", rows)
                .field("budget", SEAL_BUDGET)
                .note("catch-up seal of one unsealed day, each call up to SEAL_BUDGET rows")
        );
    }

    // --- 365 days of one series at 1 Hz
    let ldir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("hist-long");
    let (ls, lstore) = if reuse_long() {
        let st = Store::open(&ldir).unwrap();
        (existing_ids(&st, 1)[0], st)
    } else {
        let ldir = fresh_dir("hist-long");
        let lb = build(&ldir, 1, LONG_DAYS);
        println!(
            "{}",
            Perf::new("history/write_long")
                .n(lb.rows)
                .per_s(lb.rows as f64 / (lb.write_s + lb.seal_s))
        );
        (lb.ids[0], lb.store)
    };
    let long = [
        avg_h("avg_1h_365days", 0, LONG_DAYS, 10),
        avg_h("avg_1h_30days", 100, 130, 10),
    ];
    run_queries(&lstore, ls, &long, "365d");
    drop(lstore);
    let lt = Instant::now();
    let lstore = Store::open(&ldir).unwrap();
    let open_ms = lt.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    let n = query(&lstore, ls, &long[0]);
    println!(
        "{}",
        Perf::new("history/read/365d/first_after_open_avg_1h_365days")
            .n(1)
            .field("p50_us", format!("{:.0}", t.elapsed().as_secs_f64() * 1e6))
            .field("out_rows", n)
            .field("open_ms", format!("{open_ms:.1}"))
    );
    println!(
        "limit MAX_SCAN = {MAX_SCAN}: at 1 Hz one raw query reaches {:.0} days",
        MAX_SCAN as f64 / 86_400.0
    );
}

/// Series of [`perf_changes_many_series`].
const MANY: u32 = 1_000;
/// Hours of it, at 1 Hz.
const MANY_HOURS: u64 = 2;
/// Seconds of every series per write: rows go in time order, every
/// series of a second before the next second, as the engine's flushes
/// write them.
const MANY_FLUSH_S: u64 = 60;

/// A sink far behind over many series (final review I2): `MANY` series
/// at 1 Hz, written time-major, sealed and packed whole, read from 0 in
/// 5 000-row batches. Ingest of these series is `MANY` rows/s.
#[test]
#[ignore = "measurement, run by hand"]
fn perf_changes_many_series() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("hist-many");
    let store = if reuse() {
        Store::open(&dir).unwrap()
    } else {
        let dir = fresh_dir("hist-many");
        let st = Store::open(&dir).unwrap();
        let ids: Vec<u32> = (0..MANY)
            .map(|s| {
                st.series_id(&format!("wy/perf/downstream/mock/p{s}/~val"), true)
                    .unwrap()
                    .unwrap()
            })
            .collect();
        let mut rngs: Vec<Rng> = (0..MANY).map(|s| Rng(11 + u64::from(s))).collect();
        let secs = MANY_HOURS * 3_600;
        let mut batch: Vec<NewRow> = Vec::new();
        for i0 in (0..secs).step_by(MANY_FLUSH_S as usize) {
            batch.clear();
            for i in i0..i0 + MANY_FLUSH_S {
                for (s, rng) in rngs.iter_mut().enumerate() {
                    let (t, v, q) = sample(rng, s as u32, i);
                    batch.push((ids[s], t, encode_row(&Value::Float(v), q)));
                }
            }
            st.write(&batch).unwrap();
        }
        // sealed and packed whole: the day has ended
        while st.seal(T0 + 2 * US_PER_DAY, usize::MAX).unwrap().more {}
        st
    };
    println!(
        "data: {MANY} series × {MANY_HOURS} h at 1 Hz, last seq {}; size_of::<Row>() = {} B",
        store.last_seq(),
        std::mem::size_of::<wyrm_history::store::Row>()
    );
    let limit = ChangeLimit {
        rows: 5_000,
        bytes: 16 << 20,
    };
    let (mut after, mut got, mut calls) = (0u64, 0u64, 0u64);
    let a0 = Allocs::read();
    let t = Instant::now();
    loop {
        let c = store.changes(after, limit, |_| true).unwrap();
        got += c.rows.len() as u64;
        calls += 1;
        if c.next == after {
            break;
        }
        after = c.next;
    }
    let el = t.elapsed().as_secs_f64();
    let a = Allocs::read().since(a0);
    println!(
        "{}",
        Perf::new("history/changes_many_series")
            .n(got)
            .per_s(got as f64 / el)
            .allocs_op(a.calls_per(calls), a.bytes_per(calls))
            .field("calls", calls)
            .field("ingest_rows_per_s", MANY)
            .note("a sink from 0, 5 000-row batches, time-major journal over sealed blocks")
    );
}

/// The first start after a restore (final review M4): a copy of the
/// 365-day store (`copy_day` of each day, then `copy_index`, as a backup
/// makes it) opens reading no day file, and its first seal visits every
/// day the copied index records as due. Reads the 365-day store of
/// [`perf_history_read`] when a former run left it; else builds one of its
/// own (`hist-long-own`), never touching that one.
#[test]
#[ignore = "measurement, run by hand"]
fn perf_first_seal_after_restore() {
    let ldir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("hist-long");
    let own = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("hist-long-own");
    let src = if ldir.join("v2/index.redb").is_file() {
        Store::open(&ldir).unwrap()
    } else if own.join("v2/index.redb").is_file() {
        Store::open(&own).unwrap()
    } else {
        build(&fresh_dir("hist-long-own"), 1, LONG_DAYS).store
    };
    let out = fresh_dir("hist-restored");
    let v2 = out.join("v2");
    std::fs::create_dir_all(v2.join("days")).unwrap();
    for day in src.days() {
        let name = format!("{}.redb", wyrm_history::time::day_name(day));
        src.copy_day(day, &v2.join("days").join(name)).unwrap();
    }
    src.copy_index(&v2.join("index.redb")).unwrap();
    let days = src.days().len();
    drop(src);
    let t = Instant::now();
    let st = Store::open(&out).unwrap();
    let open_ms = t.elapsed().as_secs_f64() * 1000.0;
    let now = T0 + (LONG_DAYS + 2) * US_PER_DAY;
    let t = Instant::now();
    let mut calls = 0;
    while st.seal(now, SEAL_BUDGET).unwrap().more {
        calls += 1;
    }
    let seal_ms = t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    st.seal(now, SEAL_BUDGET).unwrap();
    let again_ms = t.elapsed().as_secs_f64() * 1000.0;
    println!(
        "PERF name=history/first_seal_after_restore days={days} open_ms={open_ms:.1} first_seal_ms={seal_ms:.0} calls={} next_seal_ms={again_ms:.2}",
        calls + 1
    );
}
