//! The historian on an in-memory Zenoh session: logging types, flush on
//! detach, and a new session after a "rebuild".

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use wyrm_core::{codec, HistRow, Quality, Sample, Value};
use wyrm_history::store::NewRow;
use wyrm_history::time::{parse_iso, US_PER_DAY, US_PER_S};
use wyrm_history::{
    encode_row, parse_selector, Folder, GroupCfg, Historian, Logging, Row, WatchCfg,
};

const P: &str = "wy/s/downstream/mock/p";
const Q: &str = "wy/s/downstream/mock/q";
const R: &str = "wy/s/downstream/mock/r";

fn temp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("wyrm-hist-e-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

async fn session() -> zenoh::Session {
    zenoh::open(wyrm_link_sdk::harness::isolated_config())
        .await
        .unwrap()
}

async fn put(s: &zenoh::Session, key: &str, v: f64, t: u64) {
    let payload = codec::to_vec(&Sample {
        v: Value::Float(v),
        q: Quality::Good,
        t,
    })
    .unwrap();
    s.put(format!("{key}/~val"), payload).await.unwrap();
}

/// The array replies of a `get` (other replies are skipped).
async fn history(s: &zenoh::Session, selector: &str) -> Vec<Vec<HistRow>> {
    let rx = s
        .get(selector)
        .consolidation(zenoh::query::ConsolidationMode::None)
        .timeout(Duration::from_secs(2))
        .await
        .unwrap();
    let mut out = Vec::new();
    while let Ok(r) = rx.recv_async().await {
        if let Ok(smp) = r.result() {
            if let Ok(rows) = codec::from_slice::<Vec<HistRow>>(&smp.payload().to_bytes()) {
                out.push(rows);
            }
        }
    }
    out
}

fn group(name: &str, logging: Logging, keys: &[&str]) -> GroupCfg {
    GroupCfg {
        name: name.into(),
        logging,
        interval_ms: 200,
        flush_ms: 100,
        watches: keys
            .iter()
            .enumerate()
            .map(|(i, k)| WatchCfg {
                id: format!("w{}", i + 1),
                key: (*k).into(),
                enabled: true,
            })
            .collect(),
    }
}

fn stored(h: &Historian, key: &str) -> Vec<Row> {
    let st = h.store();
    let Some(s) = st.series_id(key, false).unwrap() else {
        return Vec::new();
    };
    st.read(s, 0, u64::MAX, 1000).unwrap()
}

fn values(h: &Historian, key: &str) -> Vec<Value> {
    stored(h, key).into_iter().map(|r| r.v).collect()
}

/// A clock the test owns: every read is 1 µs after the one before (so two
/// `Interval` rows never share a time), and the test moves it by a store.
/// No part of the scenario below reads the wall clock, so the days its rows
/// land on are the same at whatever hour it runs (issue #170).
fn ticking(start: u64) -> (Arc<AtomicU64>, wyrm_history::engine::Clock) {
    let at = Arc::new(AtomicU64::new(start));
    let read = at.clone();
    (at, Arc::new(move || read.fetch_add(1, Ordering::Relaxed)))
}

fn day(t: u64) -> i64 {
    (t / US_PER_DAY) as i64
}

async fn eventually(what: &str, mut f: impl FnMut() -> bool) {
    for _ in 0..100 {
        if f() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("{what}");
}

/// The whole scenario inside one UTC day: one day file.
#[tokio::test(flavor = "multi_thread")]
async fn logging_types_and_rebuilds() {
    let noon = parse_iso("2026-03-14T12:00:00Z").unwrap();
    logging_types_and_rebuilds_at("types", noon + US_PER_S, noon, None, &[day(noon)]).await;
}

/// The same scenario across UTC midnight (issue #170): the five samples are
/// three before 00:00:00 and two from it on (a source less than a second
/// ahead of the historian), the clock passes midnight before the rebuild,
/// which goes on from the newest row (in the new day's file), and the
/// `Interval` rows land on the new day. Two day files, the rows of both
/// read as one series, and still none for the implausible times.
#[tokio::test(flavor = "multi_thread")]
async fn logging_types_and_rebuilds_across_utc_midnight() {
    let midnight = parse_iso("2026-03-15T00:00:00Z").unwrap();
    logging_types_and_rebuilds_at(
        "midnight",
        midnight - US_PER_S,
        midnight - 3,
        Some(midnight + US_PER_S),
        &[day(midnight) - 1, day(midnight)],
    )
    .await;
}

/// The scenario on a clock that starts at `start`, with samples from `t0`
/// on; the clock is moved to `later` before the rebuild. `days` are the day
/// files it must leave, and no other.
async fn logging_types_and_rebuilds_at(
    name: &str,
    start: u64,
    t0: u64,
    later: Option<u64>,
    days: &[i64],
) {
    let dir = temp(name);
    let (at, clock) = ticking(start);
    let h = Historian::open_with_clock(&dir, clock).unwrap();
    let s = session().await;
    h.attach(
        s.clone(),
        vec![
            group("all", Logging::AllData, &[P]),
            group("change", Logging::PointChange, &[Q]),
        ],
        vec!["wy/s/downstream/**/~val".into()],
        Some("wy/s/sys/history".into()),
    );
    tokio::time::sleep(Duration::from_millis(300)).await; // subscribers up
    for (i, v) in [1.0, 1.0, 2.0, 2.0, 3.0].into_iter().enumerate() {
        put(&s, P, v, t0 + i as u64).await;
        put(&s, Q, v, t0 + i as u64).await;
    }
    eventually("all data: every update", || values(&h, P).len() == 5).await;
    eventually("point change: changes only", || values(&h, Q).len() == 3).await;
    assert_eq!(
        stored(&h, P).iter().map(|r| r.t).collect::<Vec<_>>(),
        (0..5).map(|i| t0 + i).collect::<Vec<_>>(),
        "every row at its source time, in order, whatever its day file"
    );
    assert_eq!(
        values(&h, Q),
        [Value::Float(1.0), Value::Float(2.0), Value::Float(3.0)]
    );
    assert_eq!(h.last_written(P).unwrap().v, Value::Float(3.0));

    // A rebuild: detach flushes, a new session continues; an old sample
    // again (as storage would replay it) is not stored twice.
    h.detach().await;
    if let Some(later) = later {
        at.store(later, Ordering::Relaxed);
    }
    let s2 = session().await;
    h.attach(
        s2.clone(),
        vec![
            group("all", Logging::AllData, &[P]),
            group("change", Logging::PointChange, &[Q]),
        ],
        vec!["wy/s/downstream/**/~val".into()],
        Some("wy/s/sys/history".into()),
    );
    tokio::time::sleep(Duration::from_millis(300)).await;
    put(&s2, P, 3.0, t0 + 4).await;
    put(&s2, Q, 3.0, t0 + 9).await;
    put(&s2, P, 4.0, t0 + 10).await;
    eventually("new session records", || values(&h, P).len() == 6).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(values(&h, Q).len(), 3, "unchanged after the rebuild");

    // `get <point>/~val?history=…` (spec 03): arrays of rows; a point that
    // is not recorded and a plain `~val` get get no answer from it.
    let rows = history(&s2, &format!("{P}/~val?history=2020-01-01..")).await;
    assert_eq!(rows.len(), 1, "one reply");
    assert_eq!(rows[0].len(), 6);
    assert_eq!(rows[0][5].v, Value::Float(4.0));
    assert!(rows[0].iter().all(|r| r.q == Some(Quality::Good)));
    let agg = history(&s2, &format!("{P}/~val?history=2020-01-01..&agg=max")).await;
    assert_eq!(
        agg[0],
        [HistRow {
            t: agg[0][0].t,
            v: Value::Float(4.0),
            q: None
        }]
    );
    assert!(
        history(&s2, "wy/s/downstream/mock/none/~val?history=2020-01-01..")
            .await
            .is_empty()
    );
    assert!(history(&s2, &format!("{P}/~val")).await.is_empty());
    // At the watch key too (ADR 0020): a downstream site's point is read
    // there; an unknown watch gets no answer.
    let at_watch = history(&s2, "wy/s/sys/history/all/w1/~val?history=2020-01-01..").await;
    assert_eq!(at_watch, rows);
    assert!(
        history(&s2, "wy/s/sys/history/all/w9/~val?history=2020-01-01..")
            .await
            .is_empty()
    );

    // Reconfigure: interval logging samples the last value.
    h.configure(vec![group("all", Logging::Interval, &[P])]);
    tokio::time::sleep(Duration::from_millis(300)).await;
    put(&s2, P, 5.0, t0 + 20).await;
    eventually("interval rows", || {
        values(&h, P)
            .iter()
            .filter(|v| **v == Value::Float(5.0))
            .count()
            >= 2
    })
    .await;
    if let Some(later) = later {
        assert!(
            stored(&h, P)
                .iter()
                .any(|r| r.v == Value::Float(5.0) && r.t >= later),
            "interval rows at the clock's time, after it moved"
        );
    }
    // A source clock far off: neither a day ahead nor a year back is stored.
    let dropped = || {
        h.counters()
            .dropped
            .load(std::sync::atomic::Ordering::Relaxed)
    };
    let before = dropped();
    h.configure(vec![group("all", Logging::AllData, &[P, R])]);
    tokio::time::sleep(Duration::from_millis(300)).await;
    // Sent again until both are counted: on a slow machine the new watches
    // may subscribe after the first samples went by.
    let now = h.now_us();
    for _ in 0..100 {
        put(&s2, P, 6.0, now + US_PER_DAY).await;
        put(&s2, R, 7.0, now - 365 * US_PER_DAY).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        if dropped() >= before + 2 {
            break;
        }
    }
    assert!(dropped() >= before + 2, "implausible times dropped");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!values(&h, P).contains(&Value::Float(6.0)));
    assert!(values(&h, R).is_empty());
    assert_eq!(h.store().days(), days, "no day file for them");
    h.detach().await;
    assert_eq!(
        h.counters()
            .pending
            .load(std::sync::atomic::Ordering::Relaxed),
        0
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// Run `body` on a runtime of `workers` threads (the body itself on the
/// calling thread, as `block_on` does) and fail when `progress` stays still
/// for `stall`: a stalled runtime fires no timer of its own, so the watch is
/// a thread outside it. A slow machine is not a stall: only no progress is.
fn without_stall<F>(
    workers: usize,
    stall: Duration,
    progress: Arc<AtomicUsize>,
    body: impl FnOnce() -> F + Send + 'static,
) where
    F: std::future::Future<Output = ()>,
{
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(workers)
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(body());
        let _ = tx.send(());
    });
    let (mut seen, mut since) = (usize::MAX, std::time::Instant::now());
    loop {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(()) => return,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => panic!("the body failed"),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
        }
        let now = progress.load(Ordering::Relaxed);
        if now != seen {
            (seen, since) = (now, std::time::Instant::now());
        } else if since.elapsed() > stall {
            panic!("no progress in {stall:?} at {now}: the runtime stalled");
        }
    }
}

/// docs/backlog.md §14: a group of many new watches opens one `get ~val` per
/// point, and the historian's own `~val?history=` queryable matches every
/// one. Its handler was a FIFO of 256 drained by a task of the same runtime:
/// a follow that found it full blocked its worker in the send, and once
/// every worker did, the task that drains it never ran again. Before the
/// fix this stalled 5 runs of 5 (4 workers, 3000 watches, every worker in
/// `flume::Sender<Query>::send`); after it the group starts in seconds.
#[test]
fn many_new_watches_do_not_stall_the_runtime() {
    let n = 3000;
    let recorded = Arc::new(AtomicUsize::new(0));
    let seen = recorded.clone();
    without_stall(4, Duration::from_secs(30), recorded, move || async move {
        let dir = temp("many");
        let h = Historian::open(&dir).unwrap();
        let s = session().await;
        let keys: Vec<String> = (0..n).map(|i| format!("wy/s/downstream/m/p{i}")).collect();
        let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
        h.attach(
            s.clone(),
            vec![group("many", Logging::AllData, &refs)],
            vec!["wy/s/downstream/**/~val".into()],
            Some("wy/s/sys/history".into()),
        );
        // every point followed: a put on each is recorded
        let started = std::time::Instant::now();
        let mut t = wyrm_history::engine::now_us();
        loop {
            t += 1;
            for k in &keys {
                put(&s, k, 1.0, t).await;
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
            let count = keys.iter().filter(|k| !values(&h, k).is_empty()).count();
            seen.store(count, Ordering::Relaxed);
            if count == n {
                break;
            }
        }
        println!("{n} watches recorded in {:?}", started.elapsed());
        h.detach().await;
        let _ = std::fs::remove_dir_all(dir);
    });
}

/// How one history query ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ended {
    /// One or more arrays of rows.
    Rows,
    /// Refused with `busy`.
    Busy,
    /// Another refusal.
    Other,
    /// No reply at all.
    None,
}

/// One history query, waiting longer than a query waits for its read
/// ([`wyrm_history::query::QUEUE_WAIT`]): a query the historian keeps is
/// answered before this gives up.
async fn history_ended(s: &zenoh::Session, selector: &str) -> Ended {
    let wait = wyrm_history::query::QUEUE_WAIT + Duration::from_secs(5);
    let rx = s
        .get(selector)
        .consolidation(zenoh::query::ConsolidationMode::None)
        .timeout(wait)
        .await
        .unwrap();
    let mut ended = Ended::None;
    while let Ok(r) = rx.recv_async().await {
        let Ok(smp) = r.result() else {
            ended = Ended::Other;
            continue;
        };
        let status = smp
            .attachment()
            .and_then(|a| codec::from_slice::<wyrm_core::Attachment>(&a.to_bytes()).ok())
            .and_then(|a| a.status);
        if status == Some(wyrm_core::Status::Busy.into()) {
            ended = Ended::Busy;
        } else if codec::from_slice::<Vec<HistRow>>(&smp.payload().to_bytes()).is_ok() {
            ended = Ended::Rows;
        } else {
            ended = Ended::Other;
        }
    }
    ended
}

/// Many more history queries at once than the historian takes
/// (`QUERY_QUEUE` waiting, `MAX_ANSWERS` with a task, `MAX_QUERIES`
/// reading): every one ends with rows, with a refusal or with nothing, none
/// holds a worker, and the historian answers the next one as before. A
/// query that found room in the queue is answered (rows, or `busy` after
/// `QUEUE_WAIT`); one that found the queue full is answered `busy` while
/// the `busy` queue has room, else dropped.
#[test]
fn a_flood_of_history_queries_ends() {
    use wyrm_history::query::{BUSY_QUEUE, QUERY_QUEUE};
    let n = 3000;
    let ended = Arc::new(AtomicUsize::new(0));
    let seen = ended.clone();
    without_stall(2, Duration::from_secs(30), ended, move || async move {
        let dir = temp("flood");
        let h = Historian::open(&dir).unwrap();
        let s = session().await;
        h.attach(
            s.clone(),
            vec![group("all", Logging::AllData, &[P])],
            vec!["wy/s/downstream/**/~val".into()],
            Some("wy/s/sys/history".into()),
        );
        let mut t = wyrm_history::engine::now_us();
        while values(&h, P).is_empty() {
            t += 1;
            put(&s, P, 1.0, t).await;
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let selector = format!("{P}/~val?history=2020-01-01..");
        let mut gets = tokio::task::JoinSet::new();
        for _ in 0..n {
            let (s, selector, seen) = (s.clone(), selector.clone(), seen.clone());
            gets.spawn(async move {
                let e = history_ended(&s, &selector).await;
                seen.fetch_add(1, Ordering::Relaxed);
                e
            });
        }
        let mut count = std::collections::BTreeMap::<&str, usize>::new();
        while let Some(r) = gets.join_next().await {
            let name = match r.unwrap() {
                Ended::Rows => "rows",
                Ended::Busy => "busy",
                Ended::Other => "other",
                Ended::None => "none",
            };
            *count.entry(name).or_default() += 1;
        }
        let of = |k: &str| count.get(k).copied().unwrap_or(0);
        let (rows, busy, none) = (of("rows"), of("busy"), of("none"));
        println!("{n} history queries: {rows} with rows, {busy} busy, {none} without an answer");
        assert_eq!(rows + busy + none, n, "every one ends: {count:?}");
        assert_eq!(of("other"), 0, "no other answer: {count:?}");
        // the first ones find the queue empty: each is answered, with rows
        // (their reads are short, well inside `QUEUE_WAIT`)
        assert!(rows >= QUERY_QUEUE, "{count:?}");
        // far more than the queue and the tasks hold come at once
        assert!(busy > 0, "{count:?}");
        // a query is dropped only while the `busy` queue is full, and each
        // query in it then gets its answer
        assert!(none == 0 || busy >= BUSY_QUEUE, "{count:?}");
        // the flood left nothing behind: one more read is answered
        let mut rows = Vec::new();
        for _ in 0..50 {
            rows = history(&s, &selector).await;
            if !rows.is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        assert!(!rows.is_empty(), "no answer after the flood");
        h.detach().await;
        let _ = std::fs::remove_dir_all(dir);
    });
}

/// One link holds every read of its points open (a hung link process), and
/// its watches come first in the group. The points of another link are
/// followed all the same, at once: their stored values are recorded, then
/// their live ones. Before, a follow waited for a turn of the one window
/// before it declared its subscriber, the hung link's reads held every turn
/// to their timeout (64 per 10 s), and the other link's points had no
/// subscriber and no stored value for all that time.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_link_that_answers_no_read_delays_no_other_point() {
    let n = 400;
    let dir = temp("hung");
    let h = Historian::open(&dir).unwrap();
    let s = session().await;
    // the hung link: every query kept, none answered
    let held = Arc::new(std::sync::Mutex::new(Vec::new()));
    let keep = held.clone();
    let _hung = s
        .declare_queryable("wy/s/downstream/hung/**")
        .callback(move |q| keep.lock().unwrap().push(q))
        .await
        .unwrap();
    // the storage of the healthy link's points: a stored value of each
    let stored = codec::to_vec(&Sample {
        v: Value::Float(42.0),
        q: Quality::Good,
        t: wyrm_history::engine::now_us(),
    })
    .unwrap();
    let _storage = s
        .declare_queryable("wy/s/downstream/ok/*/~val")
        .callback(move |q| {
            if q.parameters().as_str().is_empty() {
                let _ = zenoh::Wait::wait(q.reply(q.key_expr(), stored.clone()));
            }
        })
        .await
        .unwrap();
    let hung: Vec<String> = (0..n)
        .map(|i| format!("wy/s/downstream/hung/p{i}"))
        .collect();
    let ok: Vec<String> = (0..n).map(|i| format!("wy/s/downstream/ok/p{i}")).collect();
    let refs: Vec<&str> = hung.iter().chain(&ok).map(String::as_str).collect();
    h.attach(
        s.clone(),
        vec![group("mixed", Logging::AllData, &refs)],
        vec!["wy/s/downstream/**/~val".into()],
        Some("wy/s/sys/history".into()),
    );
    // Each step well inside the 10 s a hung read holds its turn. First the
    // stored values, with no live value sent: the reads of the healthy
    // link's points do not wait behind the hung link's.
    let started = std::time::Instant::now();
    loop {
        tokio::time::sleep(Duration::from_millis(200)).await;
        let got = ok
            .iter()
            .filter(|k| values(&h, k) == vec![Value::Float(42.0)])
            .count();
        if got == n {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(8),
            "the stored value of {got} of {n} points recorded"
        );
    }
    // Then a live value of each.
    let started = std::time::Instant::now();
    let mut t = wyrm_history::engine::now_us();
    loop {
        t += 1;
        for k in &ok {
            put(&s, k, 1.0, t).await;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
        let got = ok.iter().filter(|k| values(&h, k).len() > 1).count();
        if got == n {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(8),
            "a live value of {got} of {n} points recorded"
        );
    }
    assert!(!held.lock().unwrap().is_empty(), "the hung link got reads");
    h.detach().await;
    let _ = std::fs::remove_dir_all(dir);
}

/// ADR 0053: `~val?history=…&agg=avg&window=1h` over a range sealed into
/// blocks (its whole spans read from their heads) answers the rows the
/// same range answered from the tail, bit for bit, and those of `scan` +
/// `Folder`: windows on the span grid and windows cut through spans.
#[tokio::test(flavor = "multi_thread")]
async fn an_hourly_average_reads_the_same_after_a_seal() {
    let dir = temp("sealed-avg");
    let day0 = parse_iso("2026-03-14T00:00:00Z").unwrap();
    // the historian's clock before the rows: its own seals (at attach, then
    // every minute) find nothing due, the test seals them itself
    let (_at, clock) = ticking(day0);
    let h = Historian::open_with_clock(&dir, clock).unwrap();
    let st = h.store().clone();
    let sid = st.series_id(P, true).unwrap().unwrap();
    // 3 h at 1 Hz, each `t` a little off the second, some `bad`
    let rows: Vec<NewRow> = (0..3 * 3_600u64)
        .map(|i| {
            let q = if i % 97 == 5 {
                Quality::Bad
            } else {
                Quality::Good
            };
            let v = Value::Float((i as f64 * 0.37).sin() * 100.0);
            (
                sid,
                day0 + i * US_PER_S + (i * 7_919) % 5_000,
                encode_row(&v, q),
            )
        })
        .collect();
    st.write(&rows).unwrap();
    let s = session().await;
    h.attach(
        s.clone(),
        vec![group("all", Logging::AllData, &[P])],
        vec!["wy/s/downstream/**/~val".into()],
        Some("wy/s/sys/history".into()),
    );
    tokio::time::sleep(Duration::from_millis(300)).await;
    let params = [
        "history=2026-03-14T00:00:00Z..2026-03-14T02:59:59Z&agg=avg&window=1h",
        "history=2026-03-14T00:17:23Z..2026-03-14T02:59:59Z&agg=avg&window=1h",
    ];
    let mut before = Vec::new();
    for p in params {
        let got = history(&s, &format!("{P}/~val?{p}")).await;
        assert_eq!(got.len(), 1, "one reply");
        assert_eq!(got[0].len(), 3, "{p}: three windows");
        before.push(codec::to_vec(&got).unwrap());
    }
    let sealed = st.seal(u64::MAX, usize::MAX).unwrap();
    assert_eq!(sealed.spans, 12, "every span sealed");
    for (p, before) in params.into_iter().zip(before) {
        let after = history(&s, &format!("{P}/~val?{p}")).await;
        assert_eq!(codec::to_vec(&after).unwrap(), before, "{p}: the same bits");
        // and what `scan` + `Folder` answer
        let q = parse_selector(p, h.now_us()).unwrap().unwrap();
        let mut f = Folder::new(q.from, q.interval, q.rollup, q.limit);
        st.scan(sid, q.from, q.to, |r| f.push(r)).unwrap();
        let want: Vec<HistRow> = f
            .finish()
            .into_iter()
            .map(|(t, v, _)| HistRow { t, v, q: None })
            .collect();
        assert_eq!(
            codec::to_vec(&vec![want]).unwrap(),
            before,
            "{p}: as scan + Folder"
        );
    }
    h.detach().await;
    let _ = std::fs::remove_dir_all(dir);
}

/// ADR 0053, Task 9: the engine seals what its groups record. After a
/// flush 16 minutes (span + grace) past a span, the span is in a block: a
/// seal at the same time finds nothing left to do. The history read
/// answers the same rows before and after.
#[tokio::test(flavor = "multi_thread")]
async fn a_group_seals_what_it_recorded() {
    let dir = temp("group-seals");
    let span = parse_iso("2026-03-14T10:00:00Z").unwrap();
    let (at, clock) = ticking(span + 10 * US_PER_S);
    let h = Historian::open_with_clock(&dir, clock).unwrap();
    let s = session().await;
    h.attach(
        s.clone(),
        vec![group("all", Logging::AllData, &[P])],
        vec!["wy/s/downstream/**/~val".into()],
        Some("wy/s/sys/history".into()),
    );
    tokio::time::sleep(Duration::from_millis(300)).await; // subscribers up
    for i in 1..=5u64 {
        put(&s, P, i as f64, span + i * US_PER_S).await;
    }
    eventually("five rows", || values(&h, P).len() == 5).await;
    let written = || h.counters().rows_written.load(Ordering::Relaxed);
    eventually("counted", || written() == 5).await;
    let selector = format!("{P}/~val?history=2026-03-14T00:00:00Z..2026-03-14T23:59:59Z");
    let raw = history(&s, &selector).await;
    // the first span alone, averaged: from its head once it is sealed
    let first =
        format!("{P}/~val?history=2026-03-14T10:00:00Z..2026-03-14T10:14:59Z&agg=avg&window=15m");
    let avg = history(&s, &first).await;
    assert_eq!(avg[0].len(), 1);
    assert_eq!(raw[0].len(), 5);
    // 16 minutes on, one more sample: its flush writes it and seals the span
    let later = span + 16 * 60 * US_PER_S + 10 * US_PER_S;
    let seals = || h.counters().seals.load(Ordering::Relaxed);
    let before = seals();
    at.store(later, Ordering::Relaxed);
    put(&s, P, 6.0, later).await;
    // the write is counted when it is on disk, the seal after it
    eventually("the sixth row flushed and sealed", || {
        written() == 6 && seals() > before
    })
    .await;
    let st = h.store();
    let rep = st.seal(h.now_us(), usize::MAX).unwrap();
    assert_eq!(rep.spans, 0, "the engine sealed the span: {rep:?}");
    let raw_after = history(&s, &selector).await;
    assert_eq!(raw_after[0][..5], raw[0][..]);
    assert_eq!(raw_after[0].len(), 6);
    let avg_after = history(&s, &first).await;
    assert_eq!(
        codec::to_vec(&avg_after).unwrap(),
        codec::to_vec(&avg).unwrap()
    );
    h.detach().await;
    let _ = std::fs::remove_dir_all(dir);
}
