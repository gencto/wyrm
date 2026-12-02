//! Peak heap of one seal of one span, by the recording rate of its point
//! (final review M7: nothing bounds the size of one span, sealed whole),
//! and of one `changes` call of a sink far behind (final review I2).
//!
//! `cargo test --release -p wyrm-history --test seal_peak -- --ignored --nocapture --test-threads 1`

#![allow(
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    unsafe_code,
    reason = "test code: a failed step fails the test; the allocator only counts"
)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use wyrm_core::{Quality, Value};
use wyrm_history::store::{ChangeLimit, NewRow};
use wyrm_history::time::US_PER_DAY;
use wyrm_history::{encode_row, Store};

/// Live heap bytes, and the most there were since the last reset.
struct Peak;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call goes to `System` with the caller's layout; the
// counters only add and subtract its size.
unsafe impl GlobalAlloc for Peak {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        // SAFETY: the caller's layout, as `GlobalAlloc::alloc` requires.
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            let now = LIVE.fetch_add(l.size(), Relaxed) + l.size();
            PEAK.fetch_max(now, Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        // SAFETY: `p` came from `alloc` with this layout.
        unsafe { System.dealloc(p, l) };
        LIVE.fetch_sub(l.size(), Relaxed);
    }
}

#[global_allocator]
static A: Peak = Peak;

const T0: u64 = 20_400 * US_PER_DAY;
const SPAN_US: u64 = 900_000_000;

/// Peak heap of `f` above the live heap when it starts.
fn peak_of<T>(f: impl FnOnce() -> T) -> (T, usize) {
    let base = LIVE.load(Relaxed);
    PEAK.store(base, Relaxed);
    let out = f();
    (out, PEAK.load(Relaxed).saturating_sub(base))
}

fn mib(b: usize) -> f64 {
    b as f64 / f64::from(1u32 << 20)
}

#[test]
#[ignore = "measurement, run by hand"]
fn perf_seal_peak_per_span() {
    for hz in [1u64, 10, 100, 1_000] {
        let dir = std::env::temp_dir().join(format!("wyrm-seal-peak-{hz}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let st = Store::open(&dir).unwrap();
        let n = 900 * hz;
        let step = 1_000_000 / hz;
        // one span of one point, written in 5 s flushes
        let flush = (5 * hz) as usize;
        let rows: Vec<u64> = (0..n).collect();
        for chunk in rows.chunks(flush) {
            let batch: Vec<NewRow> = chunk
                .iter()
                .map(|i| {
                    let v = Value::Float((*i as f64 * 0.01).sin() * 100.0);
                    (1, T0 + i * step, encode_row(&v, Quality::Good))
                })
                .collect();
            st.write(&batch).unwrap();
        }
        let (rep, peak) = peak_of(|| st.seal(T0 + SPAN_US + 61_000_000, usize::MAX).unwrap());
        assert_eq!(rep.rows, n);
        println!(
            "PERF name=history/seal_peak hz={hz} rows={n} peak_mib={:.1} bytes_per_row={:.0}",
            mib(peak),
            peak as f64 / n as f64
        );
        drop(st);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// One `changes` call over 1000 series sealed, time-major: its peak heap
/// (the per-call block cache is capped at 65 536 decoded rows and 8 MiB
/// of block bytes).
#[test]
#[ignore = "measurement, run by hand"]
fn perf_changes_peak() {
    let dir = std::env::temp_dir().join(format!("wyrm-changes-peak-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let st = Store::open(&dir).unwrap();
    let series = 1_000u32;
    let secs = 3_600u64;
    for i0 in (0..secs).step_by(60) {
        let mut batch: Vec<NewRow> = Vec::new();
        for i in i0..i0 + 60 {
            for s in 1..=series {
                let v = Value::Float(f64::from(s) + i as f64 * 0.01);
                batch.push((
                    s,
                    T0 + i * 1_000_000 + u64::from(s),
                    encode_row(&v, Quality::Good),
                ));
            }
        }
        st.write(&batch).unwrap();
    }
    while st.seal(T0 + 2 * US_PER_DAY, usize::MAX).unwrap().more {}
    let limit = ChangeLimit {
        rows: 5_000,
        bytes: 16 << 20,
    };
    let (mut after, mut max_peak, mut calls) = (0u64, 0usize, 0u64);
    loop {
        let (c, peak) = peak_of(|| st.changes(after, limit, |_| true).unwrap());
        max_peak = max_peak.max(peak);
        calls += 1;
        if c.next == after || calls >= 200 {
            break;
        }
        after = c.next;
    }
    println!(
        "PERF name=history/changes_peak series={series} calls={calls} max_peak_mib={:.1}",
        mib(max_peak)
    );
    drop(st);
    let _ = std::fs::remove_dir_all(&dir);
}
