//! What the driver framework costs per polled sample (ADR 0004).
//! `cargo bench -p wyrm-link-sdk --bench driver`.
//!
//! A driver that answers at once, on a link of the `TestHarness`: one connection with
//! `devices` devices of `points` points each, all polled every `period`. Every poll gives
//! every point a new value, so every reading is published: the path is ticker → owner task
//! → `Driver::poll` → publish, with nothing of a protocol in it.
//!
//! * `driver/poll/<devices>x<points>@<ms>ms`: the samples a subscriber on the link's
//!   `**/~val` counts in [`WINDOW`], against the expected count (`polls` × points); CPU of
//!   the process, `cpu_us_sample` (CPU per sample) and the allocations per sample. The
//!   allocations do not depend on the machine's load; the CPU figures do.
//! * `driver/set/1`: `~set` of one point, one after another (write, then the read-back
//!   poll): latency and allocations per set.
//!
//! One `PERF` line per figure (`tool/perf.sh`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    reason = "a benchmark run by hand: a failed step ends it, figures go to stdout"
)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use wyrm_bench::{Allocs, Lat, Perf, Usage};
use wyrm_core::meta::Writable;
use wyrm_core::status::StatusCode;
use wyrm_core::{NodeMeta, Perm, Status, Value};
use wyrm_link_sdk::driver::{Driver, DriverError, Framework, PointId, Tree};
use wyrm_link_sdk::harness::TestHarness;
use wyrm_link_sdk::Params;

#[global_allocator]
static A: wyrm_bench::Counting = wyrm_bench::Counting;

/// How long one poll figure is measured.
const WINDOW: Duration = Duration::from_secs(5);

/// Polls run by the driver (every device, every group).
static POLLS: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Params)]
struct Conn {}

#[derive(Debug, Clone, PartialEq, Params)]
struct Dev {}

#[derive(Debug, Clone, PartialEq, Params)]
struct Point {
    #[param(default = 100, min = 10, max = 60000)]
    poll_ms: u32,
}

/// The value every point answers next; a write sets it.
struct Counter(u64);

struct Fast;

impl Driver for Fast {
    const NAME: &'static str = "bench";
    const VERSION: &'static str = "0";
    type Conn = Conn;
    type Dev = Dev;
    type Point = Point;
    type Transport = Counter;
    type Plan = Vec<PointId>;

    async fn open(_conn: &Conn) -> Result<Counter, DriverError> {
        Ok(Counter(0))
    }

    async fn ping(_t: &mut Counter, _dev: &Dev) -> Result<(), DriverError> {
        Ok(())
    }

    fn plan(_dev: &Dev, points: &[(PointId, Point)]) -> Self::Plan {
        points.iter().map(|(id, _)| id.clone()).collect()
    }

    async fn poll(
        t: &mut Counter,
        _dev: &Dev,
        plan: &Self::Plan,
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        POLLS.fetch_add(1, Ordering::Relaxed);
        t.0 += 1;
        let v = t.0;
        plan.iter()
            .map(|id| (id.clone(), Ok(Value::UInt(v))))
            .collect()
    }

    async fn write(
        t: &mut Counter,
        _dev: &Dev,
        _id: &str,
        _p: &Point,
        v: &Value,
    ) -> Result<(), DriverError> {
        match v {
            Value::UInt(n) => {
                t.0 = *n;
                Ok(())
            }
            _ => Err(DriverError::Point("expected an unsigned number".into())),
        }
    }

    fn point_meta(_p: &Point) -> NodeMeta {
        NodeMeta::number().writable(Writable::Write)
    }

    fn poll_period(p: &Point) -> Duration {
        Duration::from_millis(p.poll_ms.into())
    }

    fn ping_period(_dev: &Dev) -> Option<Duration> {
        None
    }
}

fn map(kv: impl IntoIterator<Item = (String, Value)>) -> Value {
    Value::Map(kv.into_iter().collect())
}

fn tree(devices: usize, points: usize, poll_ms: u64) -> Tree {
    let point = || map([("poll_ms".to_owned(), Value::UInt(poll_ms))]);
    let dev = || {
        let pts = map((0..points).map(|p| (format!("p{p}"), point())));
        map([("points".to_owned(), pts)])
    };
    let devs = map((0..devices).map(|d| (format!("d{d}"), dev())));
    let conn = map([("devices".to_owned(), devs)]);
    let conns = map([("c".to_owned(), conn)]);
    Tree(map([("connections".to_owned(), conns)]))
}

async fn harness(devices: usize, points: usize, poll_ms: u64) -> TestHarness<Framework<Fast>> {
    TestHarness::<Framework<Fast>>::start_with(tree(devices, points, poll_ms), |c| {
        c.read_rate_limit = None;
        c.rate_limit = None;
        c.overlays = false;
    })
    .await
}

/// A subscriber on the link's values that counts them (the `status` leaves aside).
async fn counted(h: &TestHarness<Framework<Fast>>) -> (Arc<AtomicU64>, impl Sized) {
    let n = Arc::new(AtomicU64::new(0));
    let n2 = n.clone();
    let sub = h
        .session()
        .declare_subscriber("wy/test/downstream/bench/c/*/*/~val")
        .callback(move |s| {
            if !s.key_expr().as_str().ends_with("/status/~val") {
                n2.fetch_add(1, Ordering::Relaxed);
            }
        })
        .await
        .unwrap();
    (n, sub)
}

async fn poll(devices: usize, points: usize, poll_ms: u64) {
    let h = harness(devices, points, poll_ms).await;
    let (n, _sub) = counted(&h).await;
    let all = (devices * points) as u64;
    // every point published once, then a settled second
    let deadline = Instant::now() + Duration::from_secs(60);
    while n.load(Ordering::Relaxed) < all {
        assert!(Instant::now() < deadline, "the driver does not publish");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    tokio::time::sleep(Duration::from_secs(1)).await;
    let (n0, p0) = (n.load(Ordering::Relaxed), POLLS.load(Ordering::Relaxed));
    let u0 = Usage::read();
    let a0 = Allocs::read();
    tokio::time::sleep(WINDOW).await;
    // all three read at the same moment: the link goes on polling
    let allocs = Allocs::read().since(a0);
    let u1 = Usage::read();
    let got = n.load(Ordering::Relaxed) - n0;
    let polls = POLLS.load(Ordering::Relaxed) - p0;
    let wall = u1.wall_since(&u0).as_secs_f64();
    let cpu = u1.cpu_pct_since(&u0);
    let due = (wall * 1000.0 / poll_ms as f64).round() as u64 * devices as u64;
    println!(
        "{}",
        Perf::new(&format!("driver/poll/{devices}x{points}@{poll_ms}ms"))
            .n(got)
            .per_s(got as f64 / wall)
            .cpu_pct(cpu)
            .rss(u1.rss_bytes)
            .allocs(allocs, got.max(1))
            .num(
                "cpu_us_sample",
                cpu / 100.0 * wall * 1e6 / got.max(1) as f64
            )
            .field("polls", polls)
            .field("polls_due", due)
            .field("expected", polls * points as u64)
            .note("ticker, owner task, Driver::poll, publish; a subscriber counts the samples")
    );
    h.stop().await;
}

async fn set(n: usize) {
    // a slow poll: the sets and their read-backs are what runs
    let h = harness(1, 1, 60_000).await;
    let deadline = Instant::now() + Duration::from_secs(60);
    while h.ctx().last("c/d0/p0").is_none() {
        assert!(Instant::now() < deadline, "the driver does not publish");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let one = |v: u64| {
        // a token is good for one request: a new one for each set
        let token = h.ptok(Perm::Write);
        let h = &h;
        async move {
            let s = Instant::now();
            let att = h.set("c/d0/p0", Value::UInt(v), Some(token)).await;
            let ok = Some(StatusCode::Known(Status::Ok));
            assert_eq!(att.status, ok, "set: {:?}", att.err);
            s.elapsed()
        }
    };
    for i in 0..50u64 {
        one(1_000 + i).await;
    }
    let mut lat = Lat::with_capacity(n);
    let a0 = Allocs::read();
    let t0 = Instant::now();
    for i in 0..n as u64 {
        lat.push(one(10_000 + i).await);
    }
    let wall = t0.elapsed();
    let allocs = Allocs::read().since(a0);
    // the read-back poll counts one up from the value written
    let last = h.ctx().last("c/d0/p0").map(|s| s.v);
    assert_eq!(
        last,
        Some(Value::UInt(10_000 + n as u64)),
        "the read-back of the last set"
    );
    println!(
        "{}",
        Perf::new("driver/set/1")
            .lat(&mut lat)
            .per_s(n as f64 / wall.as_secs_f64())
            .allocs(allocs, n as u64)
            .note(
                "~set of one point: token made and checked, write, read-back poll, publish, reply"
            )
    );
    h.stop().await;
}

fn main() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        poll(10, 1_000, 100).await;
        poll(100, 100, 100).await;
        poll(1, 1_000, 10).await;
        set(2_000).await;
    });
}
