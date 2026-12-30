//! The `iec104` driver against its controlled station simulator over TCP
//! on loopback, through the wire format (`TestHarness`: in-memory Zenoh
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
use wyrm_link_iec104::asdu::{Element, Quality as Q, TypeId};
use wyrm_link_iec104::points::Family;
use wyrm_link_iec104::sim::{self, Config, Sim};
use wyrm_link_iec104::Iec104;
use wyrm_link_sdk::driver::Tree;
use wyrm_link_sdk::TestHarness;

type H = TestHarness<Iec104>;

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

/// A point of `ty` at `ioa`, polled every 100 ms.
fn pt(ty: &str, ioa: u64, extra: &[(&str, Value)]) -> Value {
    let mut kv = vec![
        ("type", Value::from(ty)),
        ("ioa", Value::UInt(ioa)),
        ("poll_s", Value::Float(0.1)),
    ];
    kv.extend_from_slice(extra);
    map(&kv)
}

const WRITABLE: (&str, Value) = ("writable", Value::Bool(true));

/// A station device.
fn dev(ca: u64, extra: &[(&str, Value)], points: Value) -> Value {
    let mut kv = vec![("common_address", Value::UInt(ca)), ("points", points)];
    for (k, v) in extra {
        kv.retain(|(n, _)| n != k);
        kv.push((k, v.clone()));
    }
    map(&kv)
}

/// `c1` as a TCP client to `sim` with `devices` (short timers).
fn client_tree(sim: &Sim, extra: &[(&str, Value)], devices: Value) -> Tree {
    let addr = sim.addr().unwrap();
    let mut kv = vec![
        ("host", Value::Str(addr.ip().to_string())),
        ("port", Value::UInt(addr.port().into())),
        ("timeout_ms", Value::UInt(2000)),
        ("t1_s", Value::Float(2.0)),
        ("t2_s", Value::Float(0.5)),
        ("t3_s", Value::Float(1.0)),
        ("devices", devices),
    ];
    for (k, v) in extra {
        kv.retain(|(n, _)| n != k);
        kv.push((k, v.clone()));
    }
    Tree(map(&[("connections", map(&[("c1", map(&kv))]))]))
}

fn every_family() -> Value {
    map(&[
        ("sp_1001", pt("single", 1001, &[])),
        ("dp_2001", pt("double", 2001, &[])),
        ("st_3001", pt("step", 3001, &[])),
        ("bo_3501", pt("bitstring", 3501, &[])),
        ("nva_4001", pt("normalized", 4001, &[])),
        (
            "sva_4101",
            pt("scaled", 4101, &[("scale", Value::Float(0.1))]),
        ),
        ("flt_4201", pt("float", 4201, &[("unit", "°C".into())])),
        ("it_5001", pt("integrated_total", 5001, &[])),
        ("flt_9999", pt("float", 9999, &[])),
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

fn val(h: &H, p: &str) -> Option<Value> {
    h.ctx().last(p).map(|s| s.v)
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

#[tokio::test(flavor = "multi_thread")]
async fn values_of_every_family_spontaneous_data_and_quality() {
    let sim = sim::listen("127.0.0.1:0", Config::default()).await.unwrap();
    sim.set(Family::Single, 1001, 1.0);
    sim.set(Family::Double, 2001, 2.0);
    sim.set(Family::Step, 3001, -5.0);
    sim.set(Family::Bits, 3501, 255.0);
    sim.set(Family::Normalized, 4001, 0.5);
    sim.set(Family::Scaled, 4101, 215.0);
    sim.set(Family::Float, 4201, 21.5);
    sim.set(Family::Total, 5001, 42.0);
    let d = dev(1, &[("ci_s", Value::Float(0.5))], every_family());
    let h = H::start(client_tree(&sim, &[], map(&[("d1", d)]))).await;
    wait("d1 connected", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    wait("flt_4201", || {
        val(&h, "c1/d1/flt_4201") == Some(Value::Float(21.5))
    })
    .await;
    assert_eq!(val(&h, "c1/d1/sp_1001"), Some(Value::Bool(true)));
    assert_eq!(val(&h, "c1/d1/dp_2001"), Some(Value::UInt(2)));
    assert_eq!(val(&h, "c1/d1/st_3001"), Some(Value::Int(-5)));
    assert_eq!(val(&h, "c1/d1/bo_3501"), Some(Value::UInt(255)));
    assert_eq!(val(&h, "c1/d1/nva_4001"), Some(Value::Float(0.5)));
    assert_eq!(qual(&h, "c1/d1/flt_4201"), Some(Quality::Good));
    match val(&h, "c1/d1/sva_4101") {
        Some(Value::Float(f)) => assert!((f - 21.5).abs() < 1e-9, "215 × 0.1: {f}"),
        other => panic!("sva_4101: {other:?}"),
    }
    wait("it_5001 by counter interrogation", || {
        val(&h, "c1/d1/it_5001") == Some(Value::Int(42))
    })
    .await;
    // the meta: unit, enum of a double point
    let (_, m) = h.meta("c1/d1/flt_4201").await;
    assert!(format!("{m:?}").contains("°C"), "{m:?}");
    // an IOA the station lacks fails that point only
    wait("flt_9999 bad", || {
        qual(&h, "c1/d1/flt_9999") == Some(Quality::Bad)
    })
    .await;
    assert_eq!(state(&h, "c1/d1").as_deref(), Some("connected"));
    // spontaneous data (a float with a time tag) reaches the tree
    sim.set(Family::Float, 4201, 30.25);
    sim.set(Family::Single, 1001, 0.0);
    wait("flt_4201 spontaneous", || {
        val(&h, "c1/d1/flt_4201") == Some(Value::Float(30.25))
    })
    .await;
    wait("sp_1001 spontaneous", || {
        val(&h, "c1/d1/sp_1001") == Some(Value::Bool(false))
    })
    .await;
    // IV makes the point bad, its value kept; a good value again lifts it
    sim.set_with(Family::Float, 4201, 99.0, Q::IV);
    wait("flt_4201 bad", || {
        qual(&h, "c1/d1/flt_4201") == Some(Quality::Bad)
    })
    .await;
    assert_eq!(val(&h, "c1/d1/flt_4201"), Some(Value::Float(30.25)));
    sim.set(Family::Float, 4201, 31.0);
    wait("flt_4201 good", || {
        qual(&h, "c1/d1/flt_4201") == Some(Quality::Good)
    })
    .await;
    // diagnostics count the requests and the spontaneous values
    wait(
        "spontaneous counted",
        || matches!(val(&h, "c1/spontaneous"), Some(Value::UInt(n)) if n > 0),
    )
    .await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn commands_with_select_feedback_and_refusals() {
    let sim = sim::listen("127.0.0.1:0", Config::default()).await.unwrap();
    let points = map(&[
        (
            "breaker",
            pt(
                "single_command",
                6001,
                &[WRITABLE, ("feedback_ioa", Value::UInt(1001))],
            ),
        ),
        (
            "switch",
            pt(
                "double_command",
                6101,
                &[WRITABLE, ("feedback_ioa", Value::UInt(2001))],
            ),
        ),
        (
            "power",
            pt(
                "setpoint_float",
                7201,
                &[WRITABLE, ("feedback_ioa", Value::UInt(4201))],
            ),
        ),
        (
            "limit",
            pt(
                "setpoint_scaled",
                7101,
                &[WRITABLE, ("scale", Value::Float(0.1))],
            ),
        ),
        ("locked", pt("single_command", 6002, &[])),
        ("nowhere", pt("single_command", 6999, &[WRITABLE])),
    ]);
    let devices = map(&[
        ("d1", dev(1, &[], points)),
        (
            "d2",
            dev(
                1,
                &[
                    ("select_before_execute", Value::Bool(false)),
                    ("time_tags", Value::Bool(true)),
                ],
                map(&[(
                    "step",
                    pt(
                        "regulating_step",
                        6201,
                        &[WRITABLE, ("feedback_ioa", Value::UInt(3001))],
                    ),
                )]),
            ),
        ),
    ]);
    let h = H::start(client_tree(&sim, &[], devices)).await;
    wait("breaker feedback", || {
        val(&h, "c1/d1/breaker") == Some(Value::Bool(false))
    })
    .await;
    // select, then execute; the feedback point shows it
    let att = h
        .set("c1/d1/breaker", true, Some(h.ptok(Perm::Write)))
        .await;
    assert_eq!(status(&att), Some(Status::Ok), "{:?}", att.err);
    let taken = sim.state().taken.last().cloned().unwrap();
    assert_eq!(taken.ty, TypeId::CScNa1);
    assert_eq!(taken.ioa, 6001);
    assert!(taken.selected, "selected first");
    wait("breaker read back", || {
        val(&h, "c1/d1/breaker") == Some(Value::Bool(true))
    })
    .await;
    let att = h.set("c1/d1/switch", true, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&att), Some(Status::Ok), "{:?}", att.err);
    wait("switch read back", || {
        val(&h, "c1/d1/switch") == Some(Value::Bool(true))
    })
    .await;
    let att = h.set("c1/d1/power", 49.5, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&att), Some(Status::Ok), "{:?}", att.err);
    wait("power read back", || {
        val(&h, "c1/d1/power") == Some(Value::Float(49.5))
    })
    .await;
    // without feedback: the value the station confirmed; scale 0.1: raw 500
    let att = h.set("c1/d1/limit", 50.0, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&att), Some(Status::Ok), "{:?}", att.err);
    let taken = sim.state().taken.last().cloned().unwrap();
    assert!(matches!(taken.element, Element::SetScaled { raw: 500, .. }));
    wait("limit read back", || {
        val(&h, "c1/d1/limit") == Some(Value::Float(50.0))
    })
    .await;
    // direct execute with a time tag: the step goes up by one
    wait("d2", || state(&h, "c1/d2").as_deref() == Some("connected")).await;
    let att = h.set("c1/d2/step", true, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&att), Some(Status::Ok), "{:?}", att.err);
    let taken = sim.state().taken.last().cloned().unwrap();
    assert_eq!(taken.ty, TypeId::CRcTa1);
    assert!(!taken.selected);
    wait("step read back", || {
        val(&h, "c1/d2/step") == Some(Value::Int(1))
    })
    .await;
    // a station that refuses: the write fails with the cause
    sim.set_refuse(true);
    let att = h
        .set("c1/d1/breaker", false, Some(h.ptok(Perm::Write)))
        .await;
    assert_ne!(status(&att), Some(Status::Ok));
    assert!(
        att.err.clone().unwrap_or_default().contains("refused"),
        "{:?}",
        att.err
    );
    sim.set_refuse(false);
    // an IOA the station does not know: COT 47
    let att = h
        .set("c1/d1/nowhere", true, Some(h.ptok(Perm::Write)))
        .await;
    assert_ne!(status(&att), Some(Status::Ok));
    assert!(
        att.err
            .clone()
            .unwrap_or_default()
            .contains("unknown information object address"),
        "{:?}",
        att.err
    );
    // a command point without `writable` takes no set
    let att = h.set("c1/d1/locked", true, Some(h.ptok(Perm::Write))).await;
    assert_ne!(status(&att), Some(Status::Ok));
    assert_eq!(state(&h, "c1/d1").as_deref(), Some("connected"));
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn register_book_and_station_actions() {
    let sim = sim::listen("127.0.0.1:0", Config::default()).await.unwrap();
    sim.set(Family::Float, 4201, 12.5);
    let h = H::start(client_tree(
        &sim,
        &[],
        map(&[("d1", dev(1, &[], map(&[])))]),
    ))
    .await;
    wait("d1 connected", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    let (st, v, msg) = act(
        &h,
        "c1/d1",
        "read_register_book",
        map(&[("counters", Value::Bool(true))]),
        Perm::Read,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    let rows = list(field(&v, "rows"));
    // 4 objects of 8 families
    assert_eq!(rows.len(), 32, "{rows:?}");
    let flt = rows
        .iter()
        .find(|r| field(r, "id") == &Value::Str("flt_4201".into()))
        .unwrap();
    assert_eq!(field(flt, "address"), &Value::Str("M_ME_NC_1:4201".into()));
    assert_eq!(field(flt, "value"), &Value::Float(12.5));
    // points from the book: picked rows only, polled at once
    let (st, v, msg) = act(
        &h,
        "c1/d1",
        "create_from_book",
        map(&[("select", "flt_*, sp_1001".into())]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert_eq!(field(&v.unwrap(), "rows"), &Value::UInt(5));
    wait("book/flt_4201", || {
        val(&h, "c1/d1/book/flt_4201") == Some(Value::Float(12.5))
    })
    .await;
    // a second merge adds nothing new
    let (st, v, msg) = act(
        &h,
        "c1/d1",
        "create_from_book",
        map(&[("select", "flt_4201".into())]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert!(format!("{v:?}").contains("skipped"), "{v:?}");
    // interrogations as actions
    let (st, v, msg) = act(&h, "c1/d1", "general_interrogation", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert_eq!(field(&v.unwrap(), "objects"), &Value::UInt(28));
    let (st, v, msg) = act(&h, "c1/d1", "counter_interrogation", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert_eq!(
        field(field(&v.unwrap(), "counts"), "M_IT_NA_1"),
        &Value::UInt(4)
    );
    // a read of one object, and of one the station lacks
    let (st, v, msg) = act(
        &h,
        "c1/d1",
        "read_object",
        map(&[("ioa", Value::UInt(4201))]),
        Perm::Read,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert_eq!(field(&v.unwrap(), "value"), &Value::Float(12.5));
    let (st, _, msg) = act(
        &h,
        "c1/d1",
        "read_object",
        map(&[("ioa", Value::UInt(9999))]),
        Perm::Read,
    )
    .await;
    assert_ne!(st, Some(Status::Ok));
    assert!(msg.contains("refused"), "{msg}");
    // clock sync and reset process
    let (st, _, msg) = act(&h, "c1/d1", "clock_sync", map(&[]), Perm::Write).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let t = sim.state().clock.unwrap().to_unix_ms().unwrap();
    assert!(wyrm_core::clock::now_ms().abs_diff(t) < 10_000);
    let (st, _, msg) = act(&h, "c1/d1", "reset_process", map(&[]), Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert_eq!(sim.state().resets, 1);
    // write-level actions need write
    let (st, _, _) = act(&h, "c1/d1", "clock_sync", map(&[]), Perm::Read).await;
    assert_ne!(st, Some(Status::Ok));
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_silent_station_ends_the_connection_and_a_restart_brings_a_new_interrogation() {
    let sim = sim::listen("127.0.0.1:0", Config::default()).await.unwrap();
    sim.set(Family::Float, 4201, 1.0);
    let points = map(&[("flt_4201", pt("float", 4201, &[]))]);
    let d = dev(1, &[("gi_s", Value::Float(0.0))], points);
    let h = H::start(client_tree(&sim, &[], map(&[("d1", d)]))).await;
    wait("flt_4201", || {
        val(&h, "c1/d1/flt_4201") == Some(Value::Float(1.0))
    })
    .await;
    let gis = sim.state().interrogations;
    assert_eq!(gis, 1, "gi_s 0: only at the start");
    // an end of initialisation: interrogated again
    sim.end_of_init();
    wait("interrogated again", || sim.state().interrogations > gis).await;
    // silence: t3 sends TESTFR, t1 runs out, the connection fails
    sim.set_silent(true);
    wait("c1 failed", || state(&h, "c1").as_deref() == Some("failed")).await;
    wait("flt_4201 bad", || {
        qual(&h, "c1/d1/flt_4201") == Some(Quality::Bad)
    })
    .await;
    // the station answers again: reconnected, interrogated, good
    sim.set_silent(false);
    sim.drop_sessions();
    sim.set(Family::Float, 4201, 2.0);
    wait("c1 connected again", || {
        state(&h, "c1").as_deref() == Some("connected")
    })
    .await;
    wait("flt_4201 again", || {
        val(&h, "c1/d1/flt_4201") == Some(Value::Float(2.0))
            && qual(&h, "c1/d1/flt_4201") == Some(Quality::Good)
    })
    .await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_station_of_another_common_address_is_refused() {
    let sim = sim::listen(
        "127.0.0.1:0",
        Config {
            ca: 7,
            ..Config::default()
        },
    )
    .await
    .unwrap();
    let points = map(&[("flt_4201", pt("float", 4201, &[]))]);
    let h = H::start(client_tree(&sim, &[], map(&[("d1", dev(1, &[], points))]))).await;
    wait("d1 failed", || {
        state(&h, "c1/d1").as_deref() == Some("failed")
    })
    .await;
    let err = val(&h, "c1/d1/error");
    assert!(
        format!("{err:?}").contains("unknown common address"),
        "{err:?}"
    );
    assert_eq!(state(&h, "c1").as_deref(), Some("connected"));
    h.stop().await;
}
