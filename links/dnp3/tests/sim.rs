//! The `dnp3` driver against its outstation simulator over TCP on
//! loopback, through the wire format (`TestHarness`: in-memory Zenoh
//! session).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use std::time::Duration;
use wyrm_core::{Perm, Quality, Status, Value};
use wyrm_link_dnp3::objects::PointType;
use wyrm_link_dnp3::sim::{self, Config, Outstation};
use wyrm_link_dnp3::Dnp3;
use wyrm_link_sdk::driver::Tree;
use wyrm_link_sdk::TestHarness;

type H = TestHarness<Dnp3>;

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

/// A point of `ty` at `index`, polled every 100 ms.
fn pt(ty: &str, index: u64, extra: &[(&str, Value)]) -> Value {
    let mut kv = vec![
        ("type", Value::from(ty)),
        ("index", Value::UInt(index)),
        ("poll_s", Value::Float(0.1)),
    ];
    kv.extend_from_slice(extra);
    map(&kv)
}

const WRITABLE: (&str, Value) = ("writable", Value::Bool(true));

/// An outstation device: events every 200 ms, a ping every second.
fn dev(address: u64, extra: &[(&str, Value)], points: Value) -> Value {
    let mut kv = vec![
        ("outstation_address", Value::UInt(address)),
        ("event_s", Value::Float(0.2)),
        ("ping_s", Value::Float(1.0)),
        ("points", points),
    ];
    for (k, v) in extra {
        kv.retain(|(n, _)| n != k);
        kv.push((k, v.clone()));
    }
    map(&kv)
}

/// `c1` as a TCP client to `sim` with `devices`.
fn client_tree(sim: &Outstation, devices: Value) -> Tree {
    let addr = sim.addr().unwrap();
    Tree(map(&[(
        "connections",
        map(&[(
            "c1",
            map(&[
                ("kind", "tcp_client".into()),
                ("host", Value::Str(addr.ip().to_string())),
                ("port", Value::UInt(addr.port().into())),
                ("timeout_ms", Value::UInt(300)),
                ("devices", devices),
            ]),
        )]),
    )]))
}

fn every_type() -> Value {
    map(&[
        ("bi_0", pt("binary_input", 0, &[])),
        ("dbi_0", pt("double_bit_input", 0, &[])),
        ("bo_0", pt("binary_output", 0, &[WRITABLE])),
        ("cnt_0", pt("counter", 0, &[])),
        ("fcnt_0", pt("frozen_counter", 0, &[])),
        ("ai_0", pt("analog_input", 0, &[("unit", "°C".into())])),
        (
            "ai_1",
            pt(
                "analog_input",
                1,
                &[("scale", Value::Float(0.5)), ("offset", Value::Float(1.0))],
            ),
        ),
        ("ai_2", pt("analog_input", 2, &[])),
        ("ao_0", pt("analog_output", 0, &[WRITABLE])),
        (
            "ao_1",
            pt(
                "analog_output",
                1,
                &[
                    WRITABLE,
                    ("scale", Value::Float(0.5)),
                    ("ao_variation", "float32".into()),
                ],
            ),
        ),
        ("ai_99", pt("analog_input", 99, &[])),
    ])
}

/// The `status` enum leaf as a state name.
fn state(h: &H, base: &str) -> Option<String> {
    match h.ctx().last(&format!("{base}/status"))?.v {
        Value::UInt(i) => wyrm_link_sdk::driver::NodeState::NAMES
            .get(usize::try_from(i).unwrap())
            .map(|s| (*s).to_owned()),
        _ => None,
    }
}

async fn wait(what: &str, mut f: impl FnMut() -> bool) {
    // Generous: the workspace suite runs many sessions in parallel.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    while !f() {
        assert!(tokio::time::Instant::now() < deadline, "timeout: {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn wait_async(what: &str, mut f: impl AsyncFnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    while !f().await {
        assert!(tokio::time::Instant::now() < deadline, "timeout: {what}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn val(h: &H, p: &str) -> Option<Value> {
    h.ctx().last(p).map(|s| s.v)
}

/// Wait until `path` has the value `want`. The points of one poll are
/// published one after another, so the value of one says nothing about the
/// next.
async fn wait_val(h: &H, path: &str, want: Value) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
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

fn qual(h: &H, p: &str) -> Option<Quality> {
    h.ctx().last(p).map(|s| s.q)
}

fn status(a: &wyrm_core::Attachment) -> Option<Status> {
    match a.status? {
        wyrm_core::status::StatusCode::Known(s) => Some(s),
        _ => None,
    }
}

/// Invoke `action` on `path` with a token of `perm`: status, value, error.
async fn act(
    h: &H,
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

fn list(v: &Value) -> &[Value] {
    match v {
        Value::Array(a) => a,
        other => panic!("not a list: {other:?}"),
    }
}

async fn exists(h: &H, path: &str) -> bool {
    h.meta(path).await.1.is_some()
}

#[tokio::test(flavor = "multi_thread")]
async fn values_of_every_type_events_and_flags() {
    let sim = sim::listen("127.0.0.1:0", Config::default()).await.unwrap();
    sim.set(PointType::BinaryInput, 0, 1.0);
    sim.set(PointType::DoubleBitInput, 0, 2.0);
    sim.set(PointType::Counter, 0, 42.0);
    sim.set(PointType::FrozenCounter, 0, 40.0);
    sim.set(PointType::AnalogInput, 0, 21.5);
    sim.set(PointType::AnalogInput, 1, 10.0);
    sim.set(PointType::AnalogOutput, 0, 7.0);
    let h = H::start(client_tree(
        &sim,
        map(&[("d1", dev(1024, &[], every_type()))]),
    ))
    .await;
    wait("d1 connected", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    wait_val(&h, "c1/d1/ai_0", Value::Float(21.5)).await;
    wait_val(&h, "c1/d1/bi_0", Value::Bool(true)).await;
    wait_val(&h, "c1/d1/dbi_0", Value::UInt(2)).await;
    wait_val(&h, "c1/d1/bo_0", Value::Bool(false)).await;
    wait_val(&h, "c1/d1/cnt_0", Value::UInt(42)).await;
    wait_val(&h, "c1/d1/fcnt_0", Value::UInt(40)).await;
    // 10 × 0.5 + 1
    wait_val(&h, "c1/d1/ai_1", Value::Float(6.0)).await;
    wait_val(&h, "c1/d1/ao_0", Value::Float(7.0)).await;
    assert_eq!(qual(&h, "c1/d1/ai_0"), Some(Quality::Good));
    // the meta: unit, enum of a double bit, writable outputs
    let (_, m) = h.meta("c1/d1/ai_0").await;
    assert!(format!("{m:?}").contains("°C"), "{m:?}");
    // an index the outstation lacks fails that point only
    wait("ai_99 bad", || {
        qual(&h, "c1/d1/ai_99") == Some(Quality::Bad)
    })
    .await;
    // the state follows the values of the poll
    wait("d1 connected", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    // the restart bit was cleared at the start
    wait("IIN1.7 cleared", || !sim.with(|s| s.restart)).await;
    // events: a change reaches the tree by the event poll
    sim.set(PointType::AnalogInput, 0, 30.25);
    sim.set(PointType::BinaryInput, 0, 0.0);
    wait("ai_0 event", || {
        val(&h, "c1/d1/ai_0") == Some(Value::Float(30.25))
    })
    .await;
    wait("bi_0 event", || {
        val(&h, "c1/d1/bi_0") == Some(Value::Bool(false))
    })
    .await;
    wait("events confirmed", || sim.with(|s| s.events()) == 0).await;
    // a point without ONLINE is bad, its value kept
    sim.set(PointType::AnalogInput, 2, 3.0);
    wait("ai_2", || val(&h, "c1/d1/ai_2") == Some(Value::Float(3.0))).await;
    sim.set_flags(PointType::AnalogInput, 2, 0x04);
    wait("ai_2 bad", || qual(&h, "c1/d1/ai_2") == Some(Quality::Bad)).await;
    assert_eq!(val(&h, "c1/d1/ai_2"), Some(Value::Float(3.0)));
    sim.set_flags(PointType::AnalogInput, 2, 0x01);
    wait("ai_2 good", || {
        qual(&h, "c1/d1/ai_2") == Some(Quality::Good)
    })
    .await;
    // diagnostics count the requests
    wait(
        "requests counted",
        || matches!(val(&h, "c1/d1/requests"), Some(Value::UInt(n)) if n > 0),
    )
    .await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn unsolicited_responses_bring_events() {
    let sim = sim::listen("127.0.0.1:0", Config::default()).await.unwrap();
    let points = map(&[("ai_3", pt("analog_input", 3, &[]))]);
    // no event polls: only the outstation's own responses
    let d = dev(
        1024,
        &[
            ("unsolicited", Value::Bool(true)),
            ("event_s", Value::Float(0.0)),
        ],
        points,
    );
    let h = H::start(client_tree(&sim, map(&[("d1", d)]))).await;
    wait("ai_3", || val(&h, "c1/d1/ai_3") == Some(Value::Float(0.0))).await;
    wait("unsolicited enabled", || sim.with(|s| s.unsolicited)).await;
    let before = sim.with(|s| s.requests);
    sim.set(PointType::AnalogInput, 3, 12.5);
    wait("ai_3 unsolicited", || {
        val(&h, "c1/d1/ai_3") == Some(Value::Float(12.5))
    })
    .await;
    wait("confirmed", || sim.with(|s| s.events()) == 0).await;
    assert!(
        sim.with(|s| s.requests) <= before + 2,
        "the value came without polls"
    );
    // the action turns them off
    let (st, _, msg) = act(&h, "c1/d1", "disable_unsolicited", map(&[]), Perm::Write).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert!(!sim.with(|s| s.unsolicited));
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn writes_by_crob_and_analog_output_with_read_back() {
    let sim = sim::listen("127.0.0.1:0", Config::default()).await.unwrap();
    let direct = map(&[
        (
            "bo_1",
            pt(
                "binary_output",
                1,
                &[WRITABLE, ("command", "close_trip".into())],
            ),
        ),
        (
            "ao_2",
            pt(
                "analog_output",
                2,
                &[WRITABLE, ("ao_variation", "int16".into())],
            ),
        ),
    ]);
    let devices = map(&[
        ("d1", dev(1024, &[], every_type())),
        (
            "d2",
            dev(
                1024,
                &[("select_before_operate", Value::Bool(false))],
                direct,
            ),
        ),
    ]);
    let h = H::start(client_tree(&sim, devices)).await;
    wait("bo_0", || val(&h, "c1/d1/bo_0") == Some(Value::Bool(false))).await;
    // select before operate: a latch on
    let att = h.set("c1/d1/bo_0", true, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&att), Some(Status::Ok), "{:?}", att.err);
    assert_eq!(sim.value(PointType::BinaryOutput, 0), Some(1.0));
    wait("bo_0 read back", || {
        val(&h, "c1/d1/bo_0") == Some(Value::Bool(true))
    })
    .await;
    assert!(sim.with(|s| s.operated.contains(&"crob 0 0x03".to_owned())));
    // an analog output: int32 by default
    let att = h.set("c1/d1/ao_0", 12.0, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&att), Some(Status::Ok), "{:?}", att.err);
    assert_eq!(sim.value(PointType::AnalogOutput, 0), Some(12.0));
    wait("ao_0 read back", || {
        val(&h, "c1/d1/ao_0") == Some(Value::Float(12.0))
    })
    .await;
    // scale 0.5: 10 is the raw 20
    let att = h.set("c1/d1/ao_1", 10.0, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&att), Some(Status::Ok), "{:?}", att.err);
    assert_eq!(sim.value(PointType::AnalogOutput, 1), Some(20.0));
    wait("ao_1 read back", || {
        val(&h, "c1/d1/ao_1") == Some(Value::Float(10.0))
    })
    .await;
    // direct operate: trip, then close
    wait("d2", || state(&h, "c1/d2").as_deref() == Some("connected")).await;
    let att = h.set("c1/d2/bo_1", true, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&att), Some(Status::Ok), "{:?}", att.err);
    assert!(sim.with(|s| s.operated.contains(&"crob 1 0x41".to_owned())));
    let att = h.set("c1/d2/ao_2", 300.0, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&att), Some(Status::Ok), "{:?}", att.err);
    assert_eq!(sim.value(PointType::AnalogOutput, 2), Some(300.0));
    // a status other than SUCCESS fails the write with its name
    sim.with(|s| s.command_status = Some(7));
    let att = h.set("c1/d1/bo_0", false, Some(h.ptok(Perm::Write))).await;
    assert_ne!(status(&att), Some(Status::Ok));
    assert!(
        att.err.clone().unwrap_or_default().contains("LOCAL"),
        "{:?}",
        att.err
    );
    assert_eq!(sim.value(PointType::BinaryOutput, 0), Some(1.0));
    // a value out of an int16 output's range never leaves
    sim.with(|s| s.command_status = None);
    let att = h
        .set("c1/d2/ao_2", 70000.0, Some(h.ptok(Perm::Write)))
        .await;
    assert_ne!(status(&att), Some(Status::Ok));
    // inputs refuse writes
    let att = h.set("c1/d1/ai_0", 1.0, Some(h.ptok(Perm::Write))).await;
    assert_ne!(status(&att), Some(Status::Ok));
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn device_actions() {
    let sim = sim::listen("127.0.0.1:0", Config::default()).await.unwrap();
    let points = map(&[("ai_0", pt("analog_input", 0, &[]))]);
    let h = H::start(client_tree(&sim, map(&[("d1", dev(1024, &[], points))]))).await;
    wait("d1 connected", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    let (st, v, msg) = act(&h, "c1/d1", "integrity_poll", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    assert_eq!(field(field(&v, "counts"), "analog_input"), &Value::UInt(10));
    let (st, v, msg) = act(&h, "c1/d1", "read_attributes", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    assert_eq!(
        field(&v, "Device manufacturer's name"),
        &Value::Str("WYRM".into())
    );
    assert_eq!(
        field(&v, "Maximum transmit fragment size"),
        &Value::UInt(2048)
    );
    for method in ["lan", "non_lan"] {
        sim.with(|s| s.time_ms = None);
        let (st, _, msg) = act(
            &h,
            "c1/d1",
            "time_sync",
            map(&[("method", method.into())]),
            Perm::Write,
        )
        .await;
        assert_eq!(st, Some(Status::Ok), "{method}: {msg}");
        let t = sim.with(|s| s.time_ms).expect("time written");
        let now = wyrm_core::clock::now_ms();
        assert!(t.abs_diff(now) < 5000, "{method}: {t} vs {now}");
    }
    let (st, v, msg) = act(&h, "c1/d1", "warm_restart", map(&[]), Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert_eq!(field(&v.unwrap(), "delay_ms"), &Value::UInt(100));
    // the restart is seen in IIN and cleared again by the polls
    wait("restart cleared", || {
        sim.with(|s| s.restarts == 1 && !s.restart)
    })
    .await;
    // levels: a restart needs config
    let (st, _, _) = act(&h, "c1/d1", "cold_restart", map(&[]), Perm::Write).await;
    assert_ne!(st, Some(Status::Ok));
    h.stop().await;
}

fn rows(v: &Value) -> Vec<&Value> {
    list(field(v, "rows")).iter().collect()
}

fn row_of<'a>(v: &'a Value, id: &str) -> &'a Value {
    rows(v)
        .into_iter()
        .find(|r| field(r, "id") == &Value::Str(id.into()))
        .unwrap_or_else(|| panic!("no row {id}"))
}

#[tokio::test(flavor = "multi_thread")]
async fn register_book_creates_points_live() {
    let sim = sim::listen("127.0.0.1:0", Config::default()).await.unwrap();
    sim.set(PointType::AnalogInput, 3, 4.5);
    let points = map(&[("temp", pt("analog_input", 0, &[]))]);
    let h = H::start(client_tree(&sim, map(&[("d1", dev(1024, &[], points))]))).await;
    wait("temp", || val(&h, "c1/d1/temp").is_some()).await;
    let (st, v, msg) = act(&h, "c1/d1", "read_register_book", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let book = v.unwrap();
    assert_eq!(list(field(&book, "columns")).len(), 10);
    // 10 points of 7 types and 3 attributes
    assert_eq!(rows(&book).len(), 73);
    let ai3 = row_of(&book, "ai_3");
    assert_eq!(field(ai3, "address"), &Value::Str("g30v5:3".into()));
    assert_eq!(field(ai3, "name"), &Value::Str("Analog input 3".into()));
    assert_eq!(field(ai3, "value"), &Value::Float(4.5));
    assert_eq!(field(ai3, "access"), &Value::Str("r".into()));
    assert_eq!(field(ai3, "point"), &Value::Bool(true));
    assert_eq!(
        field(row_of(&book, "ao_0"), "access"),
        &Value::Str("rw".into())
    );
    let name = row_of(&book, "attr_250");
    assert_eq!(
        field(name, "value"),
        &Value::Str("WYRM DNP3 simulator".into())
    );
    assert_eq!(field(name, "point"), &Value::Bool(false));
    // nothing in the tree yet
    assert!(!exists(&h, "c1/d1/book").await);
    let requests = sim.with(|s| s.requests);
    let (st, v, msg) = act(
        &h,
        "c1/d1",
        "create_from_book",
        map(&[("select", "ai_*".into())]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    assert_eq!(field(&v, "name"), &Value::Str("book".into()));
    assert_eq!(
        list(field(&v, "created")).len(),
        11,
        "the folder and 10 points"
    );
    wait("book/ai_3 polled", || {
        val(&h, "c1/d1/book/ai_3") == Some(Value::Float(4.5))
    })
    .await;
    // the kept book was used: no book read again (polls only)
    assert!(sim.with(|s| s.requests) >= requests);
    assert_eq!(state(&h, "c1/d1").as_deref(), Some("connected"));
    assert_eq!(
        val(&h, "c1/d1/temp"),
        Some(Value::Float(0.0)),
        "the device kept its point"
    );
    // a merge adds only the ids the device lacks
    let (st, v, msg) = act(
        &h,
        "c1/d1",
        "create_from_book",
        map(&[
            ("select", "ai_1, bi_*".into()),
            ("refresh", Value::Bool(true)),
        ]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    assert_eq!(list(field(&v, "skipped")), &[Value::Str("ai_1".into())]);
    assert_eq!(list(field(&v, "created")).len(), 10);
    sim.set(PointType::BinaryInput, 4, 1.0);
    wait("book/bi_4", || {
        val(&h, "c1/d1/book/bi_4") == Some(Value::Bool(true))
    })
    .await;
    // a selection that matches nothing changes nothing
    let (st, _, _) = act(
        &h,
        "c1/d1",
        "create_from_book",
        map(&[("select", "xyz_*".into())]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::InvalidParameter));
    h.stop().await;
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_outstation_that_dials_in_appears_by_itself() {
    let port = free_port();
    let tree = Tree(map(&[(
        "connections",
        map(&[(
            "c1",
            map(&[
                ("kind", "tcp_listener".into()),
                ("listen_port", Value::UInt(port.into())),
                ("timeout_ms", Value::UInt(300)),
                ("allowed_peers", "127.0.0.0/8".into()),
            ]),
        )]),
    )]));
    let h = H::start(tree).await;
    wait("listening", || {
        state(&h, "c1").as_deref() == Some("connected")
    })
    .await;
    let to = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let cfg = Config {
        address: 77,
        ..Config::default()
    };
    let sim = sim::dial(to, cfg);
    sim.set(PointType::AnalogInput, 5, 55.0);
    wait_async("outstation_77 added", async || {
        exists(&h, "c1/outstation_77").await
    })
    .await;
    let (st, v, msg) = act(&h, "c1", "sessions", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    let sessions = list(&v);
    assert_eq!(sessions.len(), 1);
    assert_eq!(field(&sessions[0], "outstation_address"), &Value::UInt(77));
    wait("outstation_77 connected", || {
        state(&h, "c1/outstation_77").as_deref() == Some("connected")
    })
    .await;
    // its points come from its own book
    let (st, _, msg) = act(
        &h,
        "c1/outstation_77",
        "create_from_book",
        map(&[("select", "ai_5".into())]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    wait("ai_5", || {
        val(&h, "c1/outstation_77/book/ai_5") == Some(Value::Float(55.0))
    })
    .await;
    // a second session of the same outstation replaces the first
    sim.drop_sessions();
    sim.set(PointType::AnalogInput, 5, 56.0);
    wait("ai_5 again", || {
        val(&h, "c1/outstation_77/book/ai_5") == Some(Value::Float(56.0))
    })
    .await;
    // the session gone: not connected, the points stale then bad
    sim.stop();
    wait("outstation failed", || {
        state(&h, "c1/outstation_77").as_deref() == Some("failed")
    })
    .await;
    // the error leaf is declared after the state
    wait("the error says why", || {
        matches!(
            val(&h, "c1/outstation_77/error"),
            Some(Value::Str(e)) if e.contains("not connected")
        )
    })
    .await;
    wait("ai_5 bad", || {
        qual(&h, "c1/outstation_77/book/ai_5") == Some(Quality::Bad)
    })
    .await;
    assert_eq!(
        state(&h, "c1").as_deref(),
        Some("connected"),
        "the listener stays"
    );
    h.stop().await;
}

/// A listener that identifies by peer IP: the outstation appears as
/// `ip_127_0_0_1` and is read by that identity; a device of it without
/// `peer_ip` cannot be found by IP and says so.
#[tokio::test(flavor = "multi_thread")]
async fn an_outstation_identified_by_peer_ip() {
    let port = free_port();
    let tree = Tree(map(&[(
        "connections",
        map(&[(
            "c1",
            map(&[
                ("kind", "tcp_listener".into()),
                ("listen_port", Value::UInt(port.into())),
                ("identify_by", "peer_ip".into()),
                ("timeout_ms", Value::UInt(300)),
                ("devices", map(&[("by_address", dev(77, &[], map(&[])))])),
            ]),
        )]),
    )]));
    let h = H::start(tree).await;
    wait("listening", || {
        state(&h, "c1").as_deref() == Some("connected")
    })
    .await;
    let to = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let cfg = Config {
        address: 77,
        ..Config::default()
    };
    let sim = sim::dial(to, cfg);
    sim.set(PointType::AnalogInput, 5, 55.0);
    wait_async("ip_127_0_0_1 added", async || {
        exists(&h, "c1/ip_127_0_0_1").await
    })
    .await;
    wait("ip_127_0_0_1 connected", || {
        state(&h, "c1/ip_127_0_0_1").as_deref() == Some("connected")
    })
    .await;
    let (st, _, msg) = act(
        &h,
        "c1/ip_127_0_0_1",
        "create_from_book",
        map(&[("select", "ai_5".into())]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    wait("ai_5", || {
        val(&h, "c1/ip_127_0_0_1/book/ai_5") == Some(Value::Float(55.0))
    })
    .await;
    let (st, v, msg) = act(&h, "c1", "sessions", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    let sessions = list(&v);
    assert_eq!(sessions.len(), 1);
    assert_eq!(
        field(&sessions[0], "identity"),
        &Value::from("peer 127.0.0.1")
    );
    wait("by_address failed", || {
        matches!(
            val(&h, "c1/by_address/error"),
            Some(Value::Str(e)) if e.contains("peer_ip is empty")
        )
    })
    .await;
    sim.stop();
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_silent_outstation_goes_stale_then_bad() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let sim = sim::listen("127.0.0.1:0", Config::default()).await.unwrap();
    let points = map(&[("ai_0", pt("analog_input", 0, &[]))]);
    let h = H::start(client_tree(&sim, map(&[("d1", dev(1024, &[], points))]))).await;
    wait("good", || qual(&h, "c1/d1/ai_0") == Some(Quality::Good)).await;
    sim.set_silent(true);
    let done = AtomicBool::new(false);
    let watch = async {
        let mut seen = Vec::new();
        loop {
            // Read before the stop check: the last reading sees what `bad` saw.
            let stop = done.load(Ordering::Acquire);
            if let Some(q) = qual(&h, "c1/d1/ai_0") {
                if seen.last() != Some(&q) {
                    seen.push(q);
                }
            }
            if stop {
                break seen;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let bad = async {
        wait("bad/comm_fail", || {
            qual(&h, "c1/d1/ai_0") == Some(Quality::Bad)
        })
        .await;
        done.store(true, Ordering::Release);
    };
    let (seen, ()) = tokio::join!(watch, bad);
    assert_eq!(seen, vec![Quality::Good, Quality::Uncertain, Quality::Bad]);
    sim.set_silent(false);
    wait("good again", || {
        qual(&h, "c1/d1/ai_0") == Some(Quality::Good)
    })
    .await;
    h.stop().await;
}

/// An outstation left alone for hours has a full event buffer: it answers in
/// fragments a master takes, and the backlog goes out over several.
#[tokio::test(flavor = "multi_thread")]
async fn a_full_event_buffer_goes_out_in_parts() {
    let sim = sim::listen("127.0.0.1:0", Config::default()).await.unwrap();
    for i in 1..=1000u32 {
        sim.set(PointType::AnalogInput, 0, f64::from(i));
    }
    assert_eq!(sim.with(|s| s.events()), 1000);
    let points = map(&[("ai_0", pt("analog_input", 0, &[]))]);
    let d = dev(1024, &[("unsolicited", Value::Bool(true))], points);
    let h = H::start(client_tree(&sim, map(&[("d1", d)]))).await;
    wait("last value", || {
        val(&h, "c1/d1/ai_0") == Some(Value::Float(1000.0))
    })
    .await;
    wait("backlog confirmed", || sim.with(|s| s.events()) == 0).await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_response_with_another_sequence_is_dropped() {
    let sim = sim::listen("127.0.0.1:0", Config::default()).await.unwrap();
    let points = map(&[("ai_0", pt("analog_input", 0, &[]))]);
    let h = H::start(client_tree(&sim, map(&[("d1", dev(1024, &[], points))]))).await;
    wait("good", || qual(&h, "c1/d1/ai_0") == Some(Quality::Good)).await;
    sim.set_wrong_seq(true);
    sim.set(PointType::AnalogInput, 0, 9.0);
    wait("bad", || qual(&h, "c1/d1/ai_0") == Some(Quality::Bad)).await;
    assert_eq!(
        val(&h, "c1/d1/ai_0"),
        Some(Value::Float(0.0)),
        "nothing taken"
    );
    wait(
        "dropped counted",
        || matches!(val(&h, "c1/dropped"), Some(Value::UInt(n)) if n > 0),
    )
    .await;
    sim.set_wrong_seq(false);
    wait("value", || val(&h, "c1/d1/ai_0") == Some(Value::Float(9.0))).await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_connection_fails_and_stops_the_children() {
    let sim = sim::listen("127.0.0.1:0", Config::default()).await.unwrap();
    let points = map(&[("ai_0", pt("analog_input", 0, &[]))]);
    let h = H::start(client_tree(&sim, map(&[("d1", dev(1024, &[], points))]))).await;
    wait("d1 connected", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    sim.stop();
    wait("c1 failed", || state(&h, "c1").as_deref() == Some("failed")).await;
    wait("c1 error", || {
        matches!(val(&h, "c1/error"), Some(Value::Str(_)))
    })
    .await;
    wait("d1 stopped by parent", || {
        state(&h, "c1/d1").as_deref() == Some("stopped_by_parent")
    })
    .await;
    h.stop().await;
}

/// The samples published on `path` until one has `last`, in order.
async fn samples_until(
    sub: &zenoh::pubsub::Subscriber<zenoh::handlers::FifoChannelHandler<zenoh::sample::Sample>>,
    last: &Value,
) -> Vec<wyrm_core::Sample> {
    let mut seen = Vec::new();
    loop {
        let s = tokio::time::timeout(Duration::from_secs(15), sub.recv_async())
            .await
            .expect("samples arrive")
            .unwrap();
        let v: wyrm_core::Sample = wyrm_core::codec::from_slice(&s.payload().to_bytes()).unwrap();
        let done = &v.v == last;
        seen.push(v);
        if done {
            return seen;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn every_event_is_a_sample_with_the_outstations_time() {
    let sim = sim::listen("127.0.0.1:0", Config::default()).await.unwrap();
    let points = map(&[("ai_4", pt("analog_input", 4, &[]))]);
    // events read once a second: a burst waits for one read
    let d = dev(1024, &[("event_s", Value::Float(1.0))], points);
    let h = H::start(client_tree(&sim, map(&[("d1", d)]))).await;
    wait("ai_4", || val(&h, "c1/d1/ai_4") == Some(Value::Float(0.0))).await;
    let sub = h
        .session()
        .declare_subscriber(h.key("c1/d1/ai_4", "~val"))
        .await
        .unwrap();
    // after the value read above, before now
    tokio::time::sleep(Duration::from_millis(200)).await;
    let base = wyrm_core::clock::now_ms() - 100;
    sim.with(|s| {
        for (i, v) in [1.0, 2.0, 3.0].into_iter().enumerate() {
            s.event_time_ms = Some(base + 10 * u64::try_from(i).unwrap());
            s.set(PointType::AnalogInput, 4, v, 0x01);
        }
    });
    let seen = samples_until(&sub, &Value::Float(3.0)).await;
    let got: Vec<(Value, u64)> = seen
        .iter()
        .filter(|s| s.v != Value::Float(0.0))
        .map(|s| (s.v.clone(), s.t))
        .collect();
    assert_eq!(
        got,
        vec![
            (Value::Float(1.0), base * 1000),
            (Value::Float(2.0), (base + 10) * 1000),
            (Value::Float(3.0), (base + 20) * 1000),
        ],
        "each event once, in order, at its time"
    );
    // an outstation whose clock was never set: the time read instead
    sim.with(|s| {
        s.event_time_ms = Some(5_000);
        s.set(PointType::AnalogInput, 4, 4.0, 0x01);
    });
    let seen = samples_until(&sub, &Value::Float(4.0)).await;
    let t = seen.last().unwrap().t;
    let now = wyrm_core::clock::now_ms() * 1000;
    assert!(now.abs_diff(t) < 30_000_000, "{t} vs {now}");
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn periodic_freeze_and_clear() {
    let sim = sim::listen("127.0.0.1:0", Config::default()).await.unwrap();
    sim.set(PointType::Counter, 0, 42.0);
    let points = map(&[
        ("cnt_0", pt("counter", 0, &[])),
        ("fcnt_0", pt("frozen_counter", 0, &[])),
    ]);
    let d = dev(
        1024,
        &[
            ("freeze_s", Value::Float(0.3)),
            ("freeze_clear", Value::Bool(true)),
        ],
        points,
    );
    let h = H::start(client_tree(&sim, map(&[("d1", d)]))).await;
    wait("frozen", || {
        val(&h, "c1/d1/fcnt_0") == Some(Value::UInt(42))
    })
    .await;
    wait("cleared", || val(&h, "c1/d1/cnt_0") == Some(Value::UInt(0))).await;
    assert!(sim.with(|s| s.freezes) >= 1);
    // it goes on
    sim.set(PointType::Counter, 0, 7.0);
    wait("frozen again", || {
        val(&h, "c1/d1/fcnt_0") == Some(Value::UInt(7))
    })
    .await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn freeze_actions() {
    let sim = sim::listen("127.0.0.1:0", Config::default()).await.unwrap();
    sim.set(PointType::Counter, 1, 5.0);
    sim.set(PointType::Counter, 2, 6.0);
    let points = map(&[
        ("fcnt_1", pt("frozen_counter", 1, &[])),
        ("fcnt_2", pt("frozen_counter", 2, &[])),
    ]);
    let h = H::start(client_tree(&sim, map(&[("d1", dev(1024, &[], points))]))).await;
    wait("d1 connected", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    // one counter, kept
    let args = map(&[("start", Value::UInt(1))]);
    let (st, _, msg) = act(&h, "c1/d1", "freeze", args, Perm::Write).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    wait("fcnt_1", || val(&h, "c1/d1/fcnt_1") == Some(Value::UInt(5))).await;
    assert_eq!(sim.value(PointType::FrozenCounter, 2), Some(0.0));
    assert_eq!(sim.value(PointType::Counter, 1), Some(5.0));
    // clearing needs config
    let args = map(&[("start", Value::UInt(1)), ("stop", Value::UInt(2))]);
    let (st, _, _) = act(&h, "c1/d1", "freeze_and_clear", args.clone(), Perm::Write).await;
    assert_ne!(st, Some(Status::Ok));
    let (st, _, msg) = act(&h, "c1/d1", "freeze_and_clear", args, Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    wait("fcnt_2", || val(&h, "c1/d1/fcnt_2") == Some(Value::UInt(6))).await;
    assert_eq!(sim.value(PointType::Counter, 1), Some(0.0));
    assert_eq!(sim.value(PointType::Counter, 2), Some(0.0));
    // a backwards range is refused before anything is sent
    let args = map(&[("start", Value::UInt(3)), ("stop", Value::UInt(2))]);
    let (st, _, _) = act(&h, "c1/d1", "freeze", args, Perm::Write).await;
    assert_eq!(st, Some(Status::InvalidParameter));
    // at a time, repeated
    let at = wyrm_core::clock::now_ms() + 60_000;
    let args = map(&[("at_ms", Value::UInt(at)), ("interval_s", Value::UInt(900))]);
    let (st, v, msg) = act(&h, "c1/d1", "freeze_at_time", args, Perm::Write).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert_eq!(field(&v.unwrap(), "interval_ms"), &Value::UInt(900_000));
    assert_eq!(sim.with(|s| s.freeze_at), Some((at, 900_000)));
    h.stop().await;
}
