//! Driver actions (`Driver::actions` / `Driver::invoke`, ruling 13) and
//! diagnostics counters (`Driver::DIAGNOSTICS`, ruling 12), through a small
//! test driver.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use wyrm_core::meta::{ActionResult, ParamMeta, Writable};
use wyrm_core::status::StatusCode;
use wyrm_core::{ActionMeta, NodeMeta, Perm, Status, TypeCode, Value};
use wyrm_link_sdk::driver::{
    Counters, Driver, DriverError, Framework, Level, Outcome, Outcomes, PointId, Target, Tree,
};
use wyrm_link_sdk::{LinkError, Params, TestHarness};

/// What one test's driver instances saw (by the connection's `tag`).
#[derive(Default)]
struct Seen {
    busy: AtomicBool,
    /// An operation started while another was running.
    overlaps: AtomicU32,
    opens: AtomicU32,
    /// `poll` and `invoke:<action>`, in order.
    log: Mutex<Vec<String>>,
}

static SEEN: LazyLock<Mutex<HashMap<u32, Arc<Seen>>>> = LazyLock::new(Default::default);

fn seen(tag: u32) -> Arc<Seen> {
    SEEN.lock().unwrap().entry(tag).or_default().clone()
}

#[derive(Debug, Clone, PartialEq, Params)]
struct Conn {
    #[param(default = 0)]
    tag: u32,
    /// Time one poll takes.
    #[param(default = 20)]
    poll_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Params)]
struct Dev {
    #[param(default = 1)]
    unit: u32,
}

#[derive(Debug, Clone, PartialEq, Params)]
struct Point {
    #[param(default = 0.02)]
    poll_s: f64,
}

struct Transport {
    seen: Arc<Seen>,
    poll: Duration,
    /// Requests sent so far.
    n: u64,
    outcomes: Outcomes,
}

impl Transport {
    fn enter(&self) {
        if self.seen.busy.swap(true, Ordering::AcqRel) {
            self.seen.overlaps.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn leave(&self, what: String) {
        self.seen.log.lock().unwrap().push(what);
        self.seen.busy.store(false, Ordering::Release);
    }
}

/// One request per poll, in a cycle of five: answered after 10 ms, after
/// 30 ms, an exception after 20 ms, a timeout, an I/O error; and one
/// driver event `retries` per poll.
struct Diag;

const MS: fn(u64) -> Duration = Duration::from_millis;

wyrm_core::name_enum! {
    /// The test driver's own counter.
    enum Extra as "test counter" without codec {
        Retries => "retries",
    }
}

impl Driver for Diag {
    const NAME: &'static str = "diag";
    const VERSION: &'static str = "0.1.0";
    type Conn = Conn;
    type Dev = Dev;
    type Point = Point;
    type Transport = Transport;
    type Plan = Vec<PointId>;

    const DIAGNOSTICS: bool = true;
    const DIAG_EXTRA: Counters = Counters::of::<Extra>();

    fn take_outcomes(t: &mut Transport) -> Outcomes {
        std::mem::take(&mut t.outcomes)
    }

    async fn open(conn: &Conn) -> Result<Transport, DriverError> {
        let seen = seen(conn.tag);
        seen.opens.fetch_add(1, Ordering::Relaxed);
        Ok(Transport {
            seen,
            poll: MS(conn.poll_ms.into()),
            n: 0,
            outcomes: Outcomes::default(),
        })
    }

    async fn ping(_t: &mut Transport, _dev: &Dev) -> Result<(), DriverError> {
        Ok(())
    }

    fn plan(_dev: &Dev, points: &[(PointId, Point)]) -> Self::Plan {
        points.iter().map(|(id, _)| id.clone()).collect()
    }

    async fn poll(
        t: &mut Transport,
        _dev: &Dev,
        plan: &Self::Plan,
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        t.enter();
        tokio::time::sleep(t.poll).await;
        let o = match t.n % 5 {
            0 => Outcome::Reply(MS(10)),
            1 => Outcome::Reply(MS(30)),
            2 => Outcome::Exception(MS(20)),
            3 => Outcome::Timeout,
            _ => Outcome::Error,
        };
        t.n += 1;
        t.outcomes.push(o);
        t.outcomes.push(Outcome::count(Extra::Retries));
        t.leave("poll".into());
        plan.iter()
            .map(|id| (id.clone(), Ok(Value::Float(1.0))))
            .collect()
    }

    async fn write(
        _t: &mut Transport,
        _dev: &Dev,
        _id: &str,
        _p: &Point,
        _v: &Value,
    ) -> Result<(), DriverError> {
        Err(DriverError::Point("read only".into()))
    }

    fn point_meta(_p: &Point) -> NodeMeta {
        NodeMeta::number().writable(Writable::Never)
    }

    fn poll_period(p: &Point) -> Duration {
        Duration::from_secs_f64(p.poll_s)
    }

    fn ping_period(_dev: &Dev) -> Option<Duration> {
        None
    }

    fn actions(level: Level, _kind: &str) -> Vec<(&'static str, ActionMeta)> {
        let read = || ActionMeta::new().level(Perm::Read);
        match level {
            Level::Connection => vec![(
                "scan",
                ActionMeta::new()
                    .level(Perm::Config)
                    .display("Scan")
                    .result(ActionResult::Type(TypeCode::Map)),
            )],
            Level::Device => vec![
                (
                    "echo",
                    read().param("x", ParamMeta::of(TypeCode::Number).required(true)),
                ),
                ("fail", read()),
                ("break", read()),
                (
                    "later",
                    read()
                        .timeout_ms(400)
                        .param("ms", ParamMeta::of(TypeCode::Number).required(true)),
                ),
                ("hold", read().timeout_ms(30_000)),
                // Framework names: never declared.
                ("edit", read()),
                ("add_thing", read()),
            ],
        }
    }

    /// `later {ms}` on a device: started on the owner task (logged
    /// `start:later`), answered `ms` later off it. `hold`: never answered;
    /// its future logs `drop:hold` when it is dropped.
    fn invoke_later(
        t: &mut Transport,
        _conn: &Conn,
        target: Target<'_, Self>,
        action: &str,
        args: &Value,
    ) -> Option<wyrm_link_sdk::driver::Later> {
        let Target::Device { id, .. } = target else {
            return None;
        };
        if action == "hold" {
            t.seen.log.lock().unwrap().push("start:hold".into());
            let guard = Logged(t.seen.clone(), "drop:hold");
            return Some(Box::pin(async move {
                let _guard = guard;
                std::future::pending::<()>().await;
                Ok(Value::Null)
            }));
        }
        if action != "later" {
            return None;
        }
        let ms = match args {
            Value::Map(m) => m
                .get("ms")
                .and_then(|v| v.to_int::<u64>().ok())
                .unwrap_or(0),
            _ => 0,
        };
        t.seen.log.lock().unwrap().push("start:later".into());
        let (seen, id) = (t.seen.clone(), id.to_owned());
        Some(Box::pin(async move {
            tokio::time::sleep(MS(ms)).await;
            seen.log.lock().unwrap().push("end:later".into());
            Ok(Value::Str(id))
        }))
    }

    /// `peek` on every point; `remove` is a framework name: never declared.
    fn point_actions(_p: &Point) -> Vec<(&'static str, ActionMeta)> {
        vec![
            ("peek", ActionMeta::new().level(Perm::Read)),
            ("remove", ActionMeta::new().level(Perm::Read)),
        ]
    }

    async fn invoke(
        t: &mut Transport,
        conn: &Conn,
        target: Target<'_, Self>,
        action: &str,
        args: &Value,
    ) -> Result<Value, LinkError> {
        t.enter();
        tokio::time::sleep(MS(30)).await;
        let r = match (target, action) {
            (Target::Connection, "scan") => Ok(map(&[("tag", Value::UInt(conn.tag.into()))])),
            (Target::Device { id, dev }, "echo") => {
                t.outcomes.push(Outcome::Reply(MS(5)));
                let x = match args {
                    Value::Map(m) => m.get("x").cloned().unwrap_or(Value::Null),
                    _ => Value::Null,
                };
                Ok(map(&[
                    ("id", id.into()),
                    ("unit", Value::UInt(dev.unit.into())),
                    ("x", x),
                ]))
            }
            (
                Target::Point {
                    device,
                    dev,
                    id,
                    point,
                },
                "peek",
            ) => Ok(map(&[
                ("device", device.into()),
                ("unit", Value::UInt(dev.unit.into())),
                ("id", id.into()),
                ("poll_s", Value::Float(point.poll_s)),
            ])),
            (Target::Device { .. }, "fail") => {
                t.outcomes.push(Outcome::Exception(MS(5)));
                Err(LinkError::invalid_parameter("illegal address"))
            }
            (Target::Device { .. }, "break") => {
                Err(LinkError::new(Status::Disconnected, "transport lost"))
            }
            (_, a) => Err(LinkError::not_supported(a.to_owned())),
        };
        t.leave(format!("invoke:{action}"));
        r
    }
}

/// Logs its line when dropped.
struct Logged(Arc<Seen>, &'static str);

impl Drop for Logged {
    fn drop(&mut self) {
        self.0.log.lock().unwrap().push(self.1.into());
    }
}

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

/// `c1` (`tag`) with `d1` (points `p`, `q`) and `d2` (no points).
fn tree(tag: u32, d1_points: Value) -> Tree {
    let devs = map(&[
        ("d1", map(&[("points", d1_points)])),
        ("d2", map(&[("unit", Value::UInt(2)), ("points", map(&[]))])),
    ]);
    let c1 = map(&[("tag", Value::UInt(tag.into())), ("devices", devs)]);
    Tree(map(&[("connections", map(&[("c1", c1)]))]))
}

fn two_points() -> Value {
    map(&[("p", map(&[])), ("q", map(&[]))])
}

type H = TestHarness<Framework<Diag>>;

/// `within` stays well under the 10 s period ("at once" vs "periodic"),
/// with room for a loaded machine.
async fn wait(what: &str, within: Duration, mut f: impl FnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + within;
    while !f() {
        assert!(tokio::time::Instant::now() < deadline, "timeout: {what}");
        tokio::time::sleep(MS(20)).await;
    }
}

fn status(r: &[wyrm_link_sdk::harness::Reply]) -> Option<Status> {
    match r.first()?.att.status? {
        StatusCode::Known(s) => Some(s),
        _ => None,
    }
}

fn actions(h: &H, path: &str) -> BTreeMap<String, ActionMeta> {
    h.ctx()
        .meta(path)
        .and_then(|m| m.actions)
        .unwrap_or_default()
}

/// Ruling 13 (hook): driver actions appear on their nodes with their
/// level; they run on the owner task between polls, never during one; the
/// driver's error status reaches the caller; `disconnected` reconnects.
#[tokio::test(flavor = "multi_thread")]
async fn driver_actions_are_declared_and_run_on_the_owner_task() {
    let s = seen(1);
    let h = H::start(tree(1, two_points())).await;
    wait("polling", Duration::from_secs(5), || {
        s.log.lock().unwrap().len() > 3
    })
    .await;

    let conn = actions(&h, "c1");
    assert_eq!(conn["scan"].level, Some(Perm::Config));
    assert_eq!(conn["scan"].display.as_deref(), Some("Scan"));
    let dev = actions(&h, "c1/d1");
    assert_eq!(dev["echo"].level, Some(Perm::Read));
    assert_eq!(dev["fail"].level, Some(Perm::Read));
    assert!(!dev.contains_key("add_thing"), "framework name refused");
    assert_eq!(dev["edit"].level, Some(Perm::Config), "framework edit kept");
    assert_eq!(dev["edit"].display.as_deref(), Some("Edit"));
    assert!(
        !actions(&h, "c1/d1/p").contains_key("echo"),
        "not on points"
    );

    // Ten actions while the device is polled every 20 ms.
    for i in 0..10u64 {
        let r = h
            .invoke(
                "c1/d1",
                "echo",
                map(&[("x", Value::UInt(i))]),
                Some(h.ptok(Perm::Read)),
            )
            .await;
        assert_eq!(status(&r), Some(Status::Ok));
        assert_eq!(
            r[0].value(),
            Some(map(&[
                ("id", "d1".into()),
                ("unit", Value::UInt(1)),
                ("x", Value::UInt(i)),
            ]))
        );
    }
    assert_eq!(s.overlaps.load(Ordering::Relaxed), 0, "never during a poll");
    let log = s.log.lock().unwrap().clone();
    let first = log.iter().position(|e| e == "invoke:echo").unwrap();
    let last = log.iter().rposition(|e| e == "invoke:echo").unwrap();
    let between = log[first..last].iter().filter(|e| *e == "poll").count();
    assert!(between > 0, "polls go on between actions: {log:?}");

    // The device's own params; the connection's on a connection action.
    let r = h
        .invoke(
            "c1/d2",
            "echo",
            map(&[("x", Value::UInt(7))]),
            Some(h.ptok(Perm::Read)),
        )
        .await;
    assert_eq!(
        r[0].value(),
        Some(map(&[
            ("id", "d2".into()),
            ("unit", Value::UInt(2)),
            ("x", Value::UInt(7))
        ]))
    );
    let r = h
        .invoke("c1", "scan", map(&[]), Some(h.ptok(Perm::Config)))
        .await;
    assert_eq!(r[0].value(), Some(map(&[("tag", Value::UInt(1))])));
    // The declared level is enforced.
    let r = h
        .invoke("c1", "scan", map(&[]), Some(h.ptok(Perm::Read)))
        .await;
    assert_eq!(status(&r), Some(Status::PermissionDenied));

    // The driver's error status reaches the caller.
    let r = h
        .invoke("c1/d1", "fail", map(&[]), Some(h.ptok(Perm::Read)))
        .await;
    assert_eq!(status(&r), Some(Status::InvalidParameter));
    // `disconnected` = the transport broke: the framework reconnects.
    let r = h
        .invoke("c1/d1", "break", map(&[]), Some(h.ptok(Perm::Read)))
        .await;
    assert_eq!(status(&r), Some(Status::Disconnected));
    wait("reconnected", Duration::from_secs(5), || {
        s.opens.load(Ordering::Relaxed) == 2
    })
    .await;

    // A stopped device takes no action.
    let r = h
        .invoke("c1/d1", "stop", map(&[]), Some(h.ptok(Perm::Config)))
        .await;
    assert_eq!(status(&r), Some(Status::Ok));
    let r = h
        .invoke(
            "c1/d1",
            "echo",
            map(&[("x", Value::UInt(1))]),
            Some(h.ptok(Perm::Read)),
        )
        .await;
    assert_eq!(status(&r), Some(Status::Disconnected));
    assert_eq!(s.overlaps.load(Ordering::Relaxed), 0);
    h.stop().await;
}

fn val(h: &H, path: &str) -> Option<Value> {
    h.ctx().last(path).map(|s| s.v)
}

fn t_of(h: &H, path: &str) -> Option<u64> {
    h.ctx().last(path).map(|s| s.t)
}

fn uint(h: &H, path: &str) -> u64 {
    match val(h, path) {
        Some(Value::UInt(n)) => n,
        v => panic!("{path}: {v:?}"),
    }
}

fn float(h: &H, path: &str) -> f64 {
    match val(h, path) {
        Some(Value::Float(n)) => n,
        v => panic!("{path}: {v:?}"),
    }
}

/// Ruling 12: counters grow with requests; RTT values move; a changed
/// value is published at most once every 10 s, at once on a read of the
/// node, never when unchanged; counters reset on a restart.
#[tokio::test(flavor = "multi_thread")]
async fn diagnostics_are_published_on_change_at_most_every_10_s() {
    let h = H::start(tree(2, two_points())).await;
    let started = Instant::now();
    let leaves = [
        "requests",
        "errors",
        "timeouts",
        "exceptions",
        "retries",
        "last_rtt_ms",
        "avg_rtt_ms",
    ];
    // Leaves on the connection and every device, published at the start.
    wait("first values", Duration::from_secs(5), || {
        ["c1", "c1/d1", "c1/d2"].iter().all(|n| {
            leaves
                .iter()
                .all(|l| val(&h, &format!("{n}/{l}")).is_some())
        })
    })
    .await;
    let meta = h.ctx().meta("c1/d1/avg_rtt_ms").unwrap();
    assert_eq!(meta.ty, Some(TypeCode::Number));
    assert!(h.ctx().meta("c1/d1/p/requests").is_none(), "not on points");
    let conn_t0 = t_of(&h, "c1/requests").unwrap();
    let d1_t0 = t_of(&h, "c1/d1/requests").unwrap();
    // A flush publishes the leaves in order; `avg_rtt_ms` comes last.
    let d1_last_t0 = t_of(&h, "c1/d1/avg_rtt_ms");
    let d2_t0 = t_of(&h, "c1/d2/requests").unwrap();

    // Polls every 20 ms change the counters, but nothing is published.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(
        t_of(&h, "c1/d1/requests"),
        Some(d1_t0),
        "not on every change"
    );

    // A read of the device publishes its counters at once.
    h.meta("c1/d1").await;
    wait("published on a read", Duration::from_secs(3), || {
        t_of(&h, "c1/d1/avg_rtt_ms") != d1_last_t0
    })
    .await;
    assert_ne!(t_of(&h, "c1/d1/requests"), Some(d1_t0));
    let requests = uint(&h, "c1/d1/requests");
    assert!(requests >= 20, "{requests} requests in 1.5 s");
    let failed: u64 = ["errors", "timeouts", "exceptions"]
        .iter()
        .map(|l| uint(&h, &format!("c1/d1/{l}")))
        .sum();
    for l in ["errors", "timeouts", "exceptions", "retries"] {
        assert!(uint(&h, &format!("c1/d1/{l}")) > 0, "{l}");
    }
    assert!(requests >= failed, "{requests} ≥ {failed}");
    let last = float(&h, "c1/d1/last_rtt_ms");
    assert!([10.0, 20.0, 30.0].contains(&last), "last_rtt_ms {last}");
    let avg = float(&h, "c1/d1/avg_rtt_ms");
    assert!(avg > 10.0 && avg < 30.0, "avg_rtt_ms {avg}");
    // The connection (not read) still shows its first values.
    assert_eq!(t_of(&h, "c1/requests"), Some(conn_t0));

    // Unchanged (no requests): a read publishes nothing.
    h.meta("c1/d2").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(t_of(&h, "c1/d2/requests"), Some(d2_t0), "unchanged");

    // RTT values move with new requests; a read of a leaf is a read too.
    tokio::time::sleep(Duration::from_millis(300)).await;
    let t1 = t_of(&h, "c1/d1/avg_rtt_ms");
    h.meta("c1/d1/avg_rtt_ms").await;
    wait("published on a leaf read", Duration::from_secs(3), || {
        t_of(&h, "c1/d1/avg_rtt_ms") != t1
    })
    .await;
    assert_ne!(float(&h, "c1/d1/avg_rtt_ms"), avg, "avg_rtt_ms moves");

    // The connection's changed counters come with the 10 s period.
    wait("the 10 s publish", Duration::from_secs(12), || {
        t_of(&h, "c1/requests") != Some(conn_t0)
    })
    .await;
    let gap = t_of(&h, "c1/requests").unwrap() - conn_t0;
    assert!(gap >= 9_500_000, "published again after {gap} µs");
    assert!(started.elapsed() >= Duration::from_millis(9_500));
    assert!(uint(&h, "c1/requests") >= uint(&h, "c1/d1/requests"));
    assert_eq!(t_of(&h, "c1/d2/requests"), Some(d2_t0), "d2 never changed");

    // A device restart resets its counters (published at once).
    h.meta("c1/d1").await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let before = uint(&h, "c1/d1/requests");
    let conn_before = uint(&h, "c1/requests");
    let r = h
        .invoke("c1/d1", "restart", map(&[]), Some(h.ptok(Perm::Config)))
        .await;
    assert_eq!(status(&r), Some(Status::Ok));
    wait("device reset", Duration::from_secs(3), || {
        uint(&h, "c1/d1/requests") < before.min(10)
    })
    .await;
    // A connection restart resets the connection's.
    h.meta("c1").await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let conn_now = uint(&h, "c1/requests");
    assert!(
        conn_now >= conn_before,
        "a device restart keeps the connection's"
    );
    let r = h
        .invoke("c1", "restart", map(&[]), Some(h.ptok(Perm::Config)))
        .await;
    assert_eq!(status(&r), Some(Status::Ok));
    wait("connection reset", Duration::from_secs(3), || {
        uint(&h, "c1/requests") < conn_now.min(10)
    })
    .await;
    h.stop().await;
}

/// A stored device or point named like a diagnostics leaf keeps its node
/// (the leaf is left out); a new one may not take the name.
#[tokio::test(flavor = "multi_thread")]
async fn a_child_named_like_a_diagnostics_leaf_keeps_its_node() {
    let points = map(&[("errors", map(&[])), ("p", map(&[]))]);
    let h = H::start(tree(3, points)).await;
    wait("polled", Duration::from_secs(5), || {
        val(&h, "c1/d1/errors") == Some(Value::Float(1.0))
    })
    .await;
    wait("other leaves", Duration::from_secs(5), || {
        val(&h, "c1/d1/requests").is_some()
    })
    .await;
    // Still the point (a value of its own, not a counter), after a read.
    h.meta("c1/d1").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(val(&h, "c1/d1/errors"), Some(Value::Float(1.0)));
    for (path, action) in [("c1/d1", "add_point"), ("c1", "add_device")] {
        let r = h
            .invoke(
                path,
                action,
                map(&[("name", "timeouts".into())]),
                Some(h.ptok(Perm::Config)),
            )
            .await;
        assert_eq!(status(&r), Some(Status::InvalidParameter), "{action}");
    }
    h.stop().await;
}

fn display_of(h: &H, path: &str) -> Option<String> {
    match h.ctx().meta(path)?.attr_value("display") {
        Some(Value::Str(s)) => Some(s.clone()),
        _ => None,
    }
}

/// ADR 0042: `add_*` and `edit` take an optional `display` for the node;
/// it is `attr.display` (key 12 in `view=list`), never a param in `cfg`,
/// kept by an edit that leaves it out, and a name-only edit does not
/// reconnect. Every action and parameter has a name in the house style.
#[tokio::test(flavor = "multi_thread")]
async fn nodes_take_a_name_people_read() {
    let s = seen(7);
    let h = H::start(tree(7, two_points())).await;
    let cfg = || Some(h.ptok(Perm::Config));
    wait("polling", Duration::from_secs(5), || {
        s.opens.load(Ordering::Relaxed) > 0
    })
    .await;

    // the forms: a display field, and names derived or written in style
    let root = actions(&h, "");
    assert!(root["add_connection"].params.contains_key("display"));
    assert_eq!(
        root["add_connection"].display.as_deref(),
        Some("Add connection")
    );
    for path in ["", "c1", "c1/d1", "c1/d1/p"] {
        for (name, a) in actions(&h, path) {
            let found = wyrm_core::display::lint(&name, &a);
            assert!(found.is_empty(), "{path}: {found:?}");
            assert!(a.display.is_some(), "{path}/{name}");
            assert!(
                a.params.values().all(|p| p.display.is_some()),
                "{path}/{name}"
            );
        }
    }
    let dev = actions(&h, "c1/d1");
    assert!(dev["edit"].params.contains_key("display"));

    // add a point with a name
    let r = h
        .invoke(
            "c1/d1",
            "add_point",
            map(&[
                ("name", "t1".into()),
                ("display", "Supply temperature".into()),
            ]),
            cfg(),
        )
        .await;
    assert_eq!(status(&r), Some(Status::Ok), "{r:?}");
    assert_eq!(
        display_of(&h, "c1/d1/t1").as_deref(),
        Some("Supply temperature")
    );
    let (_, rows) = h.list("c1/d1").await;
    assert!(
        rows.iter()
            .any(|m| m.display.as_deref() == Some("Supply temperature")),
        "view=list carries key 12"
    );
    let m = h.ctx().meta("c1/d1/t1").unwrap();
    assert!(
        !m.cfg.unwrap_or_default().contains_key("display"),
        "not a param"
    );
    let edit = &actions(&h, "c1/d1/t1")["edit"];
    assert_eq!(
        edit.params["display"].default,
        Some(Value::Str("Supply temperature".into())),
        "edit shows the name"
    );

    // an edit of `display` alone renames: `tag` (7, default 0) stays and
    // the connection does not reconnect
    let opens = s.opens.load(Ordering::Relaxed);
    let r = h
        .invoke(
            "c1",
            "edit",
            map(&[("display", "Line 1 PLC".into())]),
            cfg(),
        )
        .await;
    assert_eq!(status(&r), Some(Status::Ok), "{r:?}");
    assert_eq!(display_of(&h, "c1").as_deref(), Some("Line 1 PLC"));
    let cfg_of = |p: &str, k: &str| h.ctx().meta(p).and_then(|m| m.cfg_value(k).cloned());
    assert_eq!(cfg_of("c1", "tag"), Some(Value::UInt(7)), "params kept");
    tokio::time::sleep(MS(200)).await;
    assert_eq!(s.opens.load(Ordering::Relaxed), opens, "no reconnect");
    // the full form with the same params and a new name: no reconnect either
    let r = h
        .invoke(
            "c1",
            "edit",
            map(&[("tag", Value::UInt(7)), ("display", "Line 1".into())]),
            cfg(),
        )
        .await;
    assert_eq!(status(&r), Some(Status::Ok), "{r:?}");
    assert_eq!(display_of(&h, "c1").as_deref(), Some("Line 1"));
    tokio::time::sleep(MS(200)).await;
    assert_eq!(s.opens.load(Ordering::Relaxed), opens, "no reconnect");

    // an edit that leaves `display` out keeps it; "" clears it
    let r = h
        .invoke(
            "c1/d1/t1",
            "edit",
            map(&[("poll_s", Value::Float(0.05))]),
            cfg(),
        )
        .await;
    assert_eq!(status(&r), Some(Status::Ok), "{r:?}");
    assert_eq!(
        display_of(&h, "c1/d1/t1").as_deref(),
        Some("Supply temperature")
    );
    let r = h
        .invoke("c1/d1/t1", "edit", map(&[("display", "".into())]), cfg())
        .await;
    assert_eq!(status(&r), Some(Status::Ok), "{r:?}");
    assert_eq!(display_of(&h, "c1/d1/t1"), None);
    assert_eq!(
        cfg_of("c1/d1/t1", "poll_s"),
        Some(Value::Float(0.05)),
        "clearing the name keeps the params"
    );

    // export carries the names
    let r = h.invoke("", "export", map(&[]), cfg()).await;
    let Some(Value::Map(tree)) = r.first().and_then(|r| r.value()) else {
        panic!("{r:?}")
    };
    let Some(Value::Map(conns)) = tree.get("connections") else {
        panic!("{tree:?}")
    };
    let Some(Value::Map(c1)) = conns.get("c1") else {
        panic!("{conns:?}")
    };
    assert_eq!(c1.get("display"), Some(&Value::Str("Line 1".into())));
    // too long a name is refused
    let r = h
        .invoke(
            "c1",
            "edit",
            map(&[("display", "x".repeat(200).into())]),
            cfg(),
        )
        .await;
    assert_eq!(status(&r), Some(Status::InvalidParameter), "{r:?}");
    h.stop().await;
}

/// Point actions (`Driver::point_actions`): declared on points with their
/// level, run on the owner task with the point and its device, never under
/// a framework name; a point that is gone or stopped takes none.
#[tokio::test(flavor = "multi_thread")]
async fn point_actions_are_declared_and_run_with_their_point() {
    let s = seen(21);
    let h = H::start(tree(21, two_points())).await;
    wait("polling", Duration::from_secs(5), || {
        s.log.lock().unwrap().len() > 3
    })
    .await;
    let point = actions(&h, "c1/d1/p");
    assert_eq!(point["peek"].level, Some(Perm::Read));
    assert_eq!(point["peek"].display.as_deref(), Some("Peek"));
    assert_eq!(
        point["remove"].level,
        Some(Perm::Config),
        "the framework's remove, not the driver's"
    );
    assert!(!actions(&h, "c1/d1").contains_key("peek"), "not on devices");
    let peek = |path: &'static str, perm: Perm| {
        let h = &h;
        async move { h.invoke(path, "peek", map(&[]), Some(h.ptok(perm))).await }
    };
    let r = peek("c1/d1/q", Perm::Read).await;
    assert_eq!(status(&r), Some(Status::Ok));
    assert_eq!(
        r[0].value(),
        Some(map(&[
            ("device", "d1".into()),
            ("unit", Value::UInt(1)),
            ("id", "q".into()),
            ("poll_s", Value::Float(0.02)),
        ]))
    );
    assert!(s.log.lock().unwrap().iter().any(|e| e == "invoke:peek"));
    assert_eq!(s.overlaps.load(Ordering::Relaxed), 0, "never during a poll");
    // The declared level is enforced.
    let r = peek("c1/d1/q", Perm::List).await;
    assert_eq!(status(&r), Some(Status::PermissionDenied));
    // No such point; and a point of a stopped device.
    let r = peek("c1/d1/nope", Perm::Read).await;
    assert!(
        matches!(status(&r), Some(Status::NotFound | Status::NotSupported)),
        "{:?}",
        status(&r)
    );
    let r = h
        .invoke("c1/d1", "stop", map(&[]), Some(h.ptok(Perm::Config)))
        .await;
    assert_eq!(status(&r), Some(Status::Ok));
    let r = peek("c1/d1/q", Perm::Read).await;
    assert_eq!(status(&r), Some(Status::Disconnected));
    h.stop().await;
}

/// `Driver::invoke_later`: the action starts on the owner task and is
/// waited for off it, so polls go on meanwhile; it keeps the action slot
/// until it answers and is bounded by its `timeout_ms`.
#[tokio::test(flavor = "multi_thread")]
async fn an_action_answered_later_does_not_hold_the_polls() {
    let s = seen(22);
    let h = H::start(tree(22, two_points())).await;
    wait("polling", Duration::from_secs(5), || {
        s.log.lock().unwrap().len() > 3
    })
    .await;
    let later = |ms: u64| {
        let h = &h;
        async move {
            h.invoke(
                "c1/d1",
                "later",
                map(&[("ms", Value::UInt(ms))]),
                Some(h.ptok(Perm::Read)),
            )
            .await
        }
    };
    // a second action while the first waits: the slot is taken
    let (first, second) = tokio::join!(later(300), async {
        tokio::time::sleep(MS(100)).await;
        later(0).await
    });
    assert_eq!(status(&first), Some(Status::Ok));
    assert_eq!(first[0].value(), Some(Value::from("d1")));
    assert_eq!(status(&second), Some(Status::Busy));
    let log = s.log.lock().unwrap().clone();
    let start = log.iter().position(|e| e == "start:later").unwrap();
    let end = log.iter().position(|e| e == "end:later").unwrap();
    let polls = log[start..end].iter().filter(|e| *e == "poll").count();
    assert!(polls >= 3, "polls ran while the action waited: {log:?}");
    assert_eq!(s.overlaps.load(Ordering::Relaxed), 0);
    // no point went stale behind it
    assert_eq!(
        h.ctx().last("c1/d1/p").map(|s| s.q),
        Some(wyrm_core::Quality::Good)
    );
    // the slot is free again; the bound of the action holds off the owner too
    let r = later(0).await;
    assert_eq!(status(&r), Some(Status::Ok));
    let r = later(5000).await;
    assert_eq!(status(&r), Some(Status::Timeout));
    let r = later(0).await;
    assert_eq!(status(&r), Some(Status::Ok), "the slot was freed");
    h.stop().await;
}

/// An action answered later ends with its connection (issue #220): a stop
/// drops the future that waits for the answer, so it keeps no handle of the
/// old transport, and its caller gets `disconnected` at once, not at the
/// action's bound.
#[tokio::test(flavor = "multi_thread")]
async fn an_action_answered_later_ends_with_its_connection() {
    let s = seen(23);
    let h = H::start(tree(23, two_points())).await;
    wait("polling", Duration::from_secs(5), || {
        s.log.lock().unwrap().len() > 3
    })
    .await;
    let logged = |what: &str| s.log.lock().unwrap().iter().any(|e| e == what);
    let asked = Instant::now();
    let (held, ()) = tokio::join!(
        h.invoke("c1/d2", "hold", map(&[]), Some(h.ptok(Perm::Read))),
        async {
            wait("started", Duration::from_secs(5), || logged("start:hold")).await;
            assert!(!logged("drop:hold"));
            let r = h
                .invoke("c1", "stop", map(&[]), Some(h.ptok(Perm::Config)))
                .await;
            assert_eq!(status(&r), Some(Status::Ok));
            assert!(logged("drop:hold"), "dropped by the time the stop answers");
        }
    );
    assert_eq!(status(&held), Some(Status::Disconnected));
    assert!(
        asked.elapsed() < Duration::from_secs(10),
        "not at its bound"
    );
    h.stop().await;
}

/// The requests of an action answered later are counted (ruling 12): one
/// cut by its bound counts one timeout on its device.
#[tokio::test(flavor = "multi_thread")]
async fn an_action_answered_later_is_counted_in_the_diagnostics() {
    let h = H::start(tree(24, two_points())).await;
    wait("first values", Duration::from_secs(5), || {
        val(&h, "c1/d2/timeouts").is_some()
    })
    .await;
    assert_eq!(uint(&h, "c1/d2/timeouts"), 0);
    let r = h
        .invoke(
            "c1/d2",
            "later",
            map(&[("ms", Value::UInt(5000))]),
            Some(h.ptok(Perm::Read)),
        )
        .await;
    assert_eq!(status(&r), Some(Status::Timeout));
    // A read of the device publishes its counters at once.
    let deadline = Instant::now() + Duration::from_secs(5);
    while uint(&h, "c1/d2/timeouts") == 0 {
        assert!(Instant::now() < deadline, "timeout: counted");
        h.meta("c1/d2").await;
        tokio::time::sleep(MS(50)).await;
    }
    assert_eq!(uint(&h, "c1/d2/timeouts"), 1);
    assert_eq!(uint(&h, "c1/d2/requests"), 1);
    h.stop().await;
}
