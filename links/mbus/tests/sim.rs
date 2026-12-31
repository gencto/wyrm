//! The `mbus` driver against its simulator, through the wire format (`TestHarness`: in-memory Zenoh
//! session). Every scenario runs from one body: with the driver compiled in, on a TCP gateway and on
//! a serial line (a pseudo-terminal), and with the driver as a WebAssembly component (ADR 0086) on
//! a serial line. The component is built here; its tests skip when the target
//! wasm32-unknown-unknown is missing.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    reason = "test code: a failed step fails the test"
)]

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use wyrm_core::meta::TextOrCode;
use wyrm_core::{Perm, Quality, Status, Value};
use wyrm_link_mbus::sim::{self, Pace, SerialSim, Shared, Sim};
use wyrm_link_mbus::Mbus;
use wyrm_link_sdk::driver::Tree;
use wyrm_link_sdk::{Link, TestHarness};
use wyrm_link_wasm::driver::DriverConfig;
use wyrm_link_wasm::DriverLink;

#[path = "component/mod.rs"]
mod component;

/// The driver in one of its forms, with the line it runs on.
trait Form {
    type L: Link;
    type Line: Far;
    async fn line(meters: Vec<sim::Meter>) -> Self::Line;
    /// The params of a link with this tree.
    fn config(line: &Self::Line, tree: Tree) -> <Self::L as Link>::Config;
}

type H<F> = TestHarness<<F as Form>::L>;

/// The far end of a line.
trait Far {
    fn line(&self) -> &Shared;
    /// The gateway or the adapter goes away.
    fn stop(&self);
    /// The params of a connection to it.
    fn conn(&self) -> Vec<(&'static str, Value)>;
}

impl Far for Sim {
    fn line(&self) -> &Shared {
        Sim::line(self)
    }
    fn stop(&self) {
        Sim::stop(self);
    }
    fn conn(&self) -> Vec<(&'static str, Value)> {
        vec![
            ("kind", "tcp_connection".into()),
            ("host", "127.0.0.1".into()),
            ("port", Value::UInt(self.addr().port().into())),
        ]
    }
}

/// A serial line, and the device that a person enters for it.
struct Serial(SerialSim, String);

impl Serial {
    fn new(meters: Vec<sim::Meter>) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let sim = sim::spawn_serial(meters, Pace::NONE).unwrap();
        Self(sim, format!("/dev/ttyUSB{n}"))
    }
}

impl Far for Serial {
    fn line(&self) -> &Shared {
        self.0.line()
    }
    fn stop(&self) {
        self.0.stop();
    }
    fn conn(&self) -> Vec<(&'static str, Value)> {
        vec![
            ("kind", "serial_connection".into()),
            ("port", self.1.as_str().into()),
        ]
    }
}

/// The driver compiled in, on a TCP gateway.
struct Tcp;

impl Form for Tcp {
    type L = Mbus;
    type Line = Sim;
    async fn line(meters: Vec<sim::Meter>) -> Sim {
        sim::spawn_with("127.0.0.1:0", meters).await.unwrap()
    }
    fn config(_: &Sim, tree: Tree) -> Tree {
        tree
    }
}

/// The driver compiled in, on a serial line.
struct Native;

impl Form for Native {
    type L = Mbus;
    type Line = Serial;
    async fn line(meters: Vec<sim::Meter>) -> Serial {
        let line = Serial::new(meters);
        wyrm_link_io::stand_in::put(&line.1, line.0.path());
        line
    }
    fn config(_: &Serial, tree: Tree) -> Tree {
        tree
    }
}

/// The driver as a component. The host opens the pseudo-terminal for the path that was entered.
struct Component;

impl Form for Component {
    type L = DriverLink;
    type Line = Serial;
    async fn line(meters: Vec<sim::Meter>) -> Serial {
        Serial::new(meters)
    }
    fn config(line: &Serial, tree: Tree) -> DriverConfig {
        DriverConfig {
            component: component::package().expect("the form runs here").into(),
            opener: component::opener(&line.1, line.0.path()),
            ..component::config(tree)
        }
    }
}

/// Each scenario in the forms that run here.
macro_rules! forms {
    ($($test:ident,)*) => {
        mod native_tcp {
            $(#[tokio::test(flavor = "multi_thread")]
            async fn $test() {
                super::$test::<super::Tcp>().await;
            })*
        }
        mod native_serial {
            $(#[tokio::test(flavor = "multi_thread")]
            async fn $test() {
                super::$test::<super::Native>().await;
            })*
        }
        mod wasm {
            $(#[tokio::test(flavor = "multi_thread")]
            async fn $test() {
                if super::component::package().is_none() {
                    eprintln!(
                        "SKIP {}: target wasm32-unknown-unknown is not installed \
                         (rustup target add wasm32-unknown-unknown)",
                        stringify!($test)
                    );
                    return;
                }
                super::$test::<super::Component>().await;
            })*
        }
    };
}

forms! {
    values_units_header_and_addressing,
    scan_primary_adds_meters,
    scan_secondary_splits_collisions,
    register_book_creates_points,
    broken_and_silent_meters,
    a_request_ends_on_a_line_that_is_never_quiet,
    connection_drop,
    a_stop_ends_a_scan,
    an_rs485_connection_reads,
}

/// `links/official.json` tells before an install which kinds the component does not have: those that
/// it keeps in the tree with an error, and no other.
#[tokio::test(flavor = "multi_thread")]
async fn the_component_lacks_what_the_manifest_says() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../official.json");
    let all = wyrm_link_sdk::official::parse(&std::fs::read(file).unwrap()).unwrap();
    let own = all.links.iter().find(|l| l.id == "mbus").unwrap();
    assert_eq!(own.wasm_lacks, ["tcp_connection"]);
    if component::package().is_none() {
        eprintln!("SKIP: target wasm32-unknown-unknown is not installed");
        return;
    }
    let line = Component::line(sim::demo()).await;
    let conn = |kind: &str, to: (&'static str, Value)| map(&[("kind", kind.into()), to]);
    let port = || ("port", line.1.as_str().into());
    let conns = map(&[
        ("a", conn("serial_connection", port())),
        ("b", conn("rs485_connection", port())),
        ("c", conn("tcp_connection", ("host", "127.0.0.1".into()))),
    ]);
    let h = start::<Component>(&line, Tree(map(&[("connections", conns)]))).await;
    let mut lacks = Vec::new();
    for (at, kind) in [
        ("a", "serial_connection"),
        ("b", "rs485_connection"),
        ("c", "tcp_connection"),
    ] {
        wait("a state", || {
            matches!(state(&h, at).as_deref(), Some("connected" | "failed"))
        })
        .await;
        let error = val(&h, &format!("{at}/error"));
        if matches!(&error, Some(Value::Str(e)) if e.contains("process package mbus")) {
            lacks.push(kind);
        }
    }
    assert_eq!(lacks, own.wasm_lacks);
    h.stop().await;
}

#[tokio::test]
async fn primary_reads_without_reset_advance_the_frame_count_bit() {
    use wyrm_link_mbus::bus::{Bus, Meter, Start};

    let meter = sim::Meter::new(1, "12345678", 0x2C2D, 0x1B, 0x04)
        .telegram("04 06 01 00 00 00")
        .telegram("04 06 02 00 00 00")
        .telegram("04 06 03 00 00 00");
    let sim = sim::spawn_with("127.0.0.1:0", vec![meter]).await.unwrap();
    let stream = tokio::net::TcpStream::connect(sim.addr()).await.unwrap();
    let mut bus = Bus::new(Box::new(stream), Duration::from_secs(1), 0);
    for _ in 0..2 {
        let cycle = bus
            .cycle(&Meter::Primary(1), Start::Nothing, 3)
            .await
            .unwrap();
        assert_eq!(cycle.telegrams.len(), 3);
        assert!(!cycle.truncated);
    }
}

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

/// A point on `record`, polled every 0.2 s.
fn pt(record: &str, extra: &[(&str, Value)]) -> Value {
    let mut kv = vec![
        ("record", Value::from(record)),
        ("poll_s", Value::Float(0.2)),
    ];
    kv.extend_from_slice(extra);
    map(&kv)
}

fn primary(a: u64, points: Value) -> Value {
    map(&[
        ("addressing", "primary".into()),
        ("primary", Value::UInt(a)),
        ("ping_s", Value::Float(1.0)),
        ("points", points),
    ])
}

fn secondary(s: &str, points: Value) -> Value {
    map(&[
        ("addressing", "secondary".into()),
        ("secondary", s.into()),
        ("ping_s", Value::Float(1.0)),
        ("points", points),
    ])
}

/// Connection `c1` to the simulator with `devices`.
fn tree(line: &impl Far, timeout_ms: u64, devices: Value) -> Tree {
    let mut conn = line.conn();
    conn.extend([
        ("timeout_ms", Value::UInt(timeout_ms)),
        ("retries", Value::UInt(2)),
        ("devices", devices),
    ]);
    Tree(map(&[("connections", map(&[("c1", map(&conn))]))]))
}

async fn start<F: Form>(line: &F::Line, tree: Tree) -> H<F> {
    H::<F>::start(F::config(line, tree)).await
}

fn state<L: Link>(h: &TestHarness<L>, base: &str) -> Option<String> {
    match h.ctx().last(&format!("{base}/status"))?.v {
        Value::UInt(i) => wyrm_link_sdk::driver::NodeState::NAMES
            .get(usize::try_from(i).unwrap())
            .map(|s| (*s).to_owned()),
        _ => None,
    }
}

async fn wait(what: &str, mut f: impl FnMut() -> bool) {
    // Generous: the workspace suite runs many sessions in parallel.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while !f() {
        assert!(tokio::time::Instant::now() < deadline, "timeout: {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn wait_async(what: &str, mut f: impl AsyncFnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while !f().await {
        assert!(tokio::time::Instant::now() < deadline, "timeout: {what}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn val<L: Link>(h: &TestHarness<L>, p: &str) -> Option<Value> {
    // CBOR has one form for a whole number of 0 or more
    h.ctx().last(p).map(|s| match s.v {
        Value::UInt(n) => i64::try_from(n).map_or(Value::UInt(n), Value::Int),
        v => v,
    })
}

/// Wait until `path` has the value `want`. The points of one poll are
/// published one after another, so the value of one says nothing about the
/// next.
async fn wait_val<L: Link>(h: &TestHarness<L>, path: &str, want: Value) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        let got = val(h, path);
        if got.as_ref() == Some(&want) {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "timeout: {path} is {got:?}, not {want:?}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn qual<L: Link>(h: &TestHarness<L>, p: &str) -> Option<Quality> {
    h.ctx().last(p).map(|s| s.q)
}

fn status(a: &wyrm_core::Attachment) -> Option<Status> {
    match a.status? {
        wyrm_core::status::StatusCode::Known(s) => Some(s),
        _ => None,
    }
}

/// Invoke `action` on `path` with a token of `perm`: status, value, error.
async fn act<L: Link>(
    h: &TestHarness<L>,
    path: &str,
    action: &str,
    args: Value,
    perm: Perm,
) -> (Option<Status>, Option<Value>, String) {
    let mut r = h.invoke(path, action, args, Some(h.ptok(perm))).await;
    assert_eq!(r.len(), 1, "{path} {action}: one reply");
    let r = r.remove(0);
    let msg = r.att.err.clone().unwrap_or_default();
    (status(&r.att), r.value(), msg)
}

fn field<'a>(v: &'a Value, k: &str) -> &'a Value {
    match v {
        Value::Map(m) => m.get(k).unwrap_or_else(|| panic!("no {k} in {m:?}")),
        other => panic!("not a map: {other:?}"),
    }
}

fn rows(v: &Value) -> Vec<Value> {
    match field(v, "rows") {
        Value::Array(a) => a.clone(),
        other => panic!("not a list: {other:?}"),
    }
}

fn ids(v: &Value) -> Vec<String> {
    rows(v)
        .iter()
        .map(|r| match field(r, "id") {
            Value::Str(s) => s.clone(),
            other => panic!("{other:?}"),
        })
        .collect()
}

async fn exists<L: Link>(h: &TestHarness<L>, path: &str) -> bool {
    h.meta(path).await.1.is_some()
}

/// Values with the unit and scale of their VIF, integers and BCD, a real,
/// dates, header fields, a record of the second telegram, primary and
/// secondary addressing; a set is refused.
async fn values_units_header_and_addressing<F: Form>() {
    let line = F::line(sim::demo()).await;
    let heat = primary(
        1,
        map(&[
            ("energy", pt("0406", &[])),
            ("flow_t", pt("025A", &[])),
            ("when", pt("046D", &[])),
            ("tariff1", pt("841006", &[])),
            ("tariff1_t1", pt("841006", &[("telegram", Value::UInt(1))])),
            ("fab", pt("0C78", &[])),
            ("id", pt("hdr.id", &[])),
            ("man", pt("hdr.manufacturer", &[])),
            ("medium", pt("hdr.medium", &[])),
            (
                "kwh",
                pt(
                    "0406",
                    &[("scale", Value::Float(0.001)), ("unit", "kWh".into())],
                ),
            ),
        ]),
    );
    let water = primary(
        2,
        map(&[("volume", pt("0C13", &[])), ("day", pt("426C", &[]))]),
    );
    let elec = secondary(
        "87654321",
        map(&[
            ("voltage", pt("02FD48", &[])),
            ("energy", pt("0403", &[])),
            ("power", pt("052B", &[])),
        ]),
    );
    let h = start::<F>(
        &line,
        tree(
            &line,
            300,
            map(&[("heat", heat), ("water", water), ("elec", elec)]),
        ),
    )
    .await;
    wait_val(&h, "c1/heat/energy", Value::Int(12_345_000)).await;
    assert_eq!(qual(&h, "c1/heat/energy"), Some(Quality::Good));
    let m = h.meta("c1/heat/energy").await.1.unwrap();
    assert_eq!(m.unit, Some(TextOrCode::Text("Wh".into())));
    wait_val(&h, "c1/heat/flow_t", Value::Float(65.2)).await;
    let m = h.meta("c1/heat/flow_t").await.1.unwrap();
    assert_eq!(m.unit, Some(TextOrCode::Text("°C".into())));
    wait_val(&h, "c1/heat/when", Value::Str("2026-12-05T13:45".into())).await;
    wait_val(&h, "c1/heat/tariff1", Value::Int(1_000_000)).await;
    wait_val(&h, "c1/heat/fab", Value::Int(12_345_678)).await;
    wait_val(&h, "c1/heat/id", Value::Str("12345678".into())).await;
    wait_val(&h, "c1/heat/man", Value::Str("KAM".into())).await;
    wait_val(&h, "c1/heat/medium", Value::Str("Heat (outlet)".into())).await;
    wait_val(&h, "c1/heat/kwh", Value::Float(12_345.0)).await;
    let m = h.meta("c1/heat/kwh").await.1.unwrap();
    assert_eq!(m.unit, Some(TextOrCode::Text("kWh".into())));
    // the tariff record is in telegram 2, not 1
    wait("tariff1 in telegram 1: bad", || {
        qual(&h, "c1/heat/tariff1_t1") == Some(Quality::Bad)
    })
    .await;
    // the state follows the values of the poll
    wait("heat connected", || {
        state(&h, "c1/heat").as_deref() == Some("connected")
    })
    .await;
    // BCD and a date of storage 1 on the water meter
    wait_val(&h, "c1/water/volume", Value::Float(12.565)).await;
    wait_val(&h, "c1/water/day", Value::Str("2026-11-30".into())).await;
    // secondary addressing: the electricity meter shares primary 0
    wait_val(&h, "c1/elec/voltage", Value::Float(230.1)).await;
    wait_val(&h, "c1/elec/energy", Value::Int(123_456)).await;
    wait_val(&h, "c1/elec/power", Value::Float(2300.5)).await;
    // read only
    let att = h
        .set("c1/heat/energy", 1.0, Some(h.ptok(Perm::Write)))
        .await;
    assert_ne!(status(&att), Some(Status::Ok));
    h.stop().await;
}

/// `scan_primary` finds the meters by address (and the two on address 0
/// as an error); with `add` they become devices by themselves and are
/// polled.
async fn scan_primary_adds_meters<F: Form>() {
    let line = F::line(sim::demo()).await;
    let h = start::<F>(&line, tree(&line, 100, map(&[]))).await;
    wait("connected", || {
        state(&h, "c1").as_deref() == Some("connected")
    })
    .await;
    let args = map(&[
        ("from", Value::UInt(0)),
        ("to", Value::UInt(4)),
        ("add", Value::Bool(true)),
    ]);
    let (st, v, msg) = act(&h, "c1", "scan_primary", args, Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    let found = rows(&v);
    assert_eq!(found.len(), 3, "{found:?}");
    assert_eq!(field(&found[0], "address"), &Value::Str("0".into()));
    assert!(matches!(field(&found[0], "error"), Value::Str(_)));
    assert_eq!(field(&found[1], "id"), &Value::Str("12345678".into()));
    assert_eq!(field(&found[2], "name"), &Value::Str("meter_p2".into()));
    assert_eq!(
        field(&v, "adding"),
        &Value::Array(vec!["meter_p1".into(), "meter_p2".into()])
    );
    wait_async("meter_p2 added", async || exists(&h, "c1/meter_p2").await).await;
    assert!(exists(&h, "c1/meter_p1").await);
    assert!(!exists(&h, "c1/meter_p0").await);
    // an added meter reads its book and makes points of it
    let args = map(&[("select", "volume_*".into()), ("poll_s", Value::Float(0.2))]);
    let (st, _, msg) = act(&h, "c1/meter_p2", "create_from_book", args, Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    wait("volume polled", || {
        val(&h, "c1/meter_p2/book/volume_m3") == Some(Value::Float(12.565))
    })
    .await;
    h.stop().await;
}

/// `scan_secondary` splits collisions digit by digit and finds all four
/// meters; with `add` they become devices named by their identification.
async fn scan_secondary_splits_collisions<F: Form>() {
    let line = F::line(sim::demo()).await;
    let h = start::<F>(&line, tree(&line, 50, map(&[]))).await;
    wait("connected", || {
        state(&h, "c1").as_deref() == Some("connected")
    })
    .await;
    let args = map(&[("add", Value::Bool(true))]);
    let (st, v, msg) = act(&h, "c1", "scan_secondary", args, Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    let found: Vec<Value> = rows(&v).iter().map(|r| field(r, "id").clone()).collect();
    assert_eq!(
        found,
        ["12345611", "12345678", "12345699", "87654321"].map(Value::from)
    );
    assert_eq!(
        field(&rows(&v)[3], "address"),
        &Value::Str("87654321.0442.02.02".into())
    );
    assert!(
        line.line().lock().unwrap().selections > 10,
        "collisions were split"
    );
    for name in [
        "meter_12345611",
        "meter_12345678",
        "meter_12345699",
        "meter_87654321",
    ] {
        let path = format!("c1/{name}");
        wait_async(&path, async || exists(&h, &path).await).await;
    }
    // the cold water meter, reached by its secondary address
    let args = map(&[("poll_s", Value::Float(0.2))]);
    let (st, _, msg) = act(
        &h,
        "c1/meter_12345611",
        "create_from_book",
        args,
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    wait("cold water volume", || {
        val(&h, "c1/meter_12345611/book/volume_m3") == Some(Value::Float(5.0))
    })
    .await;
    h.stop().await;
}

/// The register book of the heat meter (two telegrams), then points made
/// of it live; a second `create_from_book` with merge adds only new ids.
async fn register_book_creates_points<F: Form>() {
    let line = F::line(sim::demo()).await;
    let heat = primary(1, map(&[("energy", pt("0406", &[]))]));
    let h = start::<F>(&line, tree(&line, 300, map(&[("heat", heat)]))).await;
    wait("energy", || val(&h, "c1/heat/energy").is_some()).await;
    let (st, v, msg) = act(&h, "c1/heat", "read_register_book", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let book = v.unwrap();
    let ids = ids(&book);
    for id in [
        "hdr_id",
        "hdr_status",
        "energy_wh",
        "volume_m3",
        "flow_temperature_c",
        "return_temperature_c",
        "temperature_difference_k",
        "power_w",
        "volume_flow_m3_h",
        "date_and_time",
        "energy_wh_s1",
        "energy_wh_t1",
        "energy_wh_t2",
        "fabrication_number",
        "manufacturer_data",
    ] {
        assert!(ids.contains(&id.to_owned()), "{id} in {ids:?}");
    }
    let t1 = rows(&book)
        .into_iter()
        .find(|r| field(r, "id") == &Value::from("energy_wh_t1"))
        .unwrap();
    assert_eq!(field(&t1, "address"), &Value::from("841006"));
    assert_eq!(field(&t1, "telegram"), &Value::UInt(2));
    assert_eq!(field(&t1, "unit"), &Value::from("Wh"));
    // over the wire a positive integer is unsigned
    assert_eq!(field(&t1, "value"), &Value::UInt(1_000_000));
    assert!(!exists(&h, "c1/heat/book").await, "a read creates nothing");

    let args = map(&[
        ("select", "energy_*, flow_*".into()),
        ("poll_s", Value::Float(0.2)),
    ]);
    let (st, v, msg) = act(&h, "c1/heat", "create_from_book", args, Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    assert_eq!(field(&v, "name"), &Value::from("book"));
    wait_val(&h, "c1/heat/book/energy_wh_t2", Value::Int(2_000_000)).await;
    wait_val(&h, "c1/heat/book/flow_temperature_c", Value::Float(65.2)).await;
    wait_val(&h, "c1/heat/book/energy_wh", Value::Int(12_345_000)).await;
    // merge: the ids there are kept, the new ones added
    let args = map(&[("select", "*".into()), ("poll_s", Value::Float(0.2))]);
    let (st, v, msg) = act(&h, "c1/heat", "create_from_book", args, Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    let Value::Array(skipped) = field(&v, "skipped") else {
        panic!("{v:?}")
    };
    assert!(
        skipped.contains(&Value::from("energy_wh_t1")),
        "{skipped:?}"
    );
    assert!(skipped.contains(&Value::from("flow_temperature_c")));
    wait("hdr_id polled", || {
        val(&h, "c1/heat/book/hdr_id") == Some(Value::from("12345678"))
    })
    .await;
    assert!(!exists(&h, "c1/heat/book/manufacturer_data").await);
    // a selection that matches nothing
    let args = map(&[("select", "nothing_here".into())]);
    let (st, _, _) = act(&h, "c1/heat", "create_from_book", args, Perm::Config).await;
    assert_eq!(st, Some(Status::InvalidParameter));
    // the connection never reconnected
    assert_eq!(state(&h, "c1").as_deref(), Some("connected"));
    h.stop().await;
}

/// One broken checksum is asked for again; a meter that stays broken or
/// silent fails: `uncertain/stale`, then `bad/comm_fail`.
async fn broken_and_silent_meters<F: Form>() {
    let line = F::line(sim::demo()).await;
    let heat = primary(1, map(&[("energy", pt("0406", &[]))]));
    let water = primary(2, map(&[("volume", pt("0C13", &[]))]));
    let h = start::<F>(
        &line,
        tree(&line, 200, map(&[("heat", heat), ("water", water)])),
    )
    .await;
    wait("good", || {
        qual(&h, "c1/water/volume") == Some(Quality::Good)
    })
    .await;
    line.line().lock().unwrap().meters[1].broken = 1;
    let mut heat_reads = None;
    wait("the broken answer sent, then the other meter read", || {
        let line = line.line().lock().unwrap();
        if line.meters[1].broken > 0 {
            return false;
        }
        // the line serves one poll at a time: when the heat meter answers
        // again, the poll that met the broken answer is over and published
        let now = line.meters[0].access;
        *heat_reads.get_or_insert(now) != now
    })
    .await;
    assert_eq!(qual(&h, "c1/water/volume"), Some(Quality::Good));
    // silent heat meter
    line.line().lock().unwrap().meters[0].silent = true;
    wait("uncertain", || {
        qual(&h, "c1/heat/energy") == Some(Quality::Uncertain)
    })
    .await;
    wait("bad", || qual(&h, "c1/heat/energy") == Some(Quality::Bad)).await;
    // the other meter is still read; its poll may have waited long enough
    // behind the silent one to be stale for a moment
    wait("water good", || {
        qual(&h, "c1/water/volume") == Some(Quality::Good)
    })
    .await;
    // a meter whose every answer is broken
    line.line().lock().unwrap().meters[1].broken = u32::MAX;
    wait("water bad", || {
        qual(&h, "c1/water/volume") == Some(Quality::Bad)
    })
    .await;
    h.stop().await;
}

/// The tests with a line that never stops take turns: one is enough for the machine.
static FLOODS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// A request ends at its own bound while the line keeps sending: the meter has the error of its
/// request (a broken answer, a selection that several answer), not of a call that was cut, and the
/// connection is not opened again. The meter is read again once the line is quiet.
async fn a_request_ends_on_a_line_that_is_never_quiet<F: Form>() {
    let _alone = FLOODS.lock().await;
    let points = || map(&[("energy", pt("0406", &[]))]);
    for (meter, why) in [
        (primary(1, points()), "broken answer"),
        (secondary("12345678", points()), "several meters answered"),
    ] {
        let line = F::line(sim::demo()).await;
        let h = start::<F>(&line, tree(&line, 200, map(&[("heat", meter)]))).await;
        wait("good", || qual(&h, "c1/heat/energy") == Some(Quality::Good)).await;
        line.line().lock().unwrap().noise = true;
        let error = |h: &H<F>| match val(h, "c1/heat/error") {
            Some(Value::Str(e)) => Some(e),
            _ => None,
        };
        wait(&format!("{why}: an error"), || error(&h).is_some()).await;
        // several requests more
        let t = std::time::Instant::now();
        while t.elapsed() < Duration::from_secs(3) {
            if let Some(e) = error(&h) {
                assert!(e.contains(why), "{e}");
            }
            assert_eq!(state(&h, "c1").as_deref(), Some("connected"), "{why}");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        line.line().lock().unwrap().noise = false;
        wait(&format!("{why}: good again"), || {
            qual(&h, "c1/heat/energy") == Some(Quality::Good)
        })
        .await;
        h.stop().await;
    }
}

/// The gateway goes away: the connection fails, its meters are stopped
/// by their parent.
async fn a_stop_ends_a_scan<F: Form>() {
    let line = F::line(Vec::new()).await;
    // 250 silent addresses of 2 s each
    let h = start::<F>(&line, tree(&line, 2000, map(&[]))).await;
    wait("connected", || {
        state(&h, "c1").as_deref() == Some("connected")
    })
    .await;
    let token = Some(h.ptok(Perm::Config));
    let scan = h.invoke("c1", "scan_primary", map(&[]), token);
    let begun = tokio::time::timeout(Duration::from_millis(500), scan).await;
    assert!(begun.is_err(), "the scan runs");
    let t = std::time::Instant::now();
    h.stop().await;
    assert!(t.elapsed() < Duration::from_secs(5), "{:?}", t.elapsed());
}

/// The same meters behind an RS-485 adapter that turns the line by itself, 8E1 and 8N1.
async fn an_rs485_connection_reads<F: Form>() {
    for parity in ["even", "none"] {
        let line = F::line(sim::demo()).await;
        let heat = primary(1, map(&[("energy", pt("0406", &[]))]));
        let mut tree = tree(&line, 300, map(&[("heat", heat)]));
        // the gateway has no such kind
        rs485(&mut tree.0, parity);
        let h = start::<F>(&line, tree).await;
        wait("good", || qual(&h, "c1/heat/energy") == Some(Quality::Good)).await;
        h.stop().await;
    }
}

fn rs485(tree: &mut Value, parity: &str) {
    let Value::Map(m) = tree else { panic!("a map") };
    let Some(Value::Map(all)) = m.get_mut("connections") else {
        panic!("connections")
    };
    let Some(Value::Map(c)) = all.get_mut("c1") else {
        panic!("c1")
    };
    if c["kind"] == Value::from("serial_connection") {
        c.insert("kind".into(), "rs485_connection".into());
        c.insert("parity".into(), parity.into());
    }
}

async fn connection_drop<F: Form>() {
    let line = F::line(sim::demo()).await;
    let heat = primary(1, map(&[("energy", pt("0406", &[]))]));
    let h = start::<F>(&line, tree(&line, 300, map(&[("heat", heat)]))).await;
    wait("good", || qual(&h, "c1/heat/energy") == Some(Quality::Good)).await;
    line.stop();
    wait("failed", || state(&h, "c1").as_deref() == Some("failed")).await;
    wait("stopped by parent", || {
        state(&h, "c1/heat").as_deref() == Some("stopped_by_parent")
    })
    .await;
    assert!(h.ctx().last("c1/error").is_some());
    h.stop().await;
}
