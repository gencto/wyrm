//! IEC 60870-5-101 (`serial_101`) against the simulator's IEC 101 station
//! on a TCP stream (`tcp://`, as a terminal server): unbalanced and
//! balanced links, other field sizes, a silent station (`TestHarness`:
//! in-memory Zenoh session).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    reason = "test code: a failed step fails the test"
)]

use std::time::Duration;
use wyrm_core::{Perm, Quality, Status, Value};
use wyrm_link_iec104::asdu::Sizes;
use wyrm_link_iec104::points::Family;
use wyrm_link_iec104::sim::{self, Config, Proto, Sim};
use wyrm_link_iec104::sim101::Slave;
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

/// `c1` as an IEC 101 line to `sim` with `devices` (short timers).
fn line_tree(sim: &Sim, extra: &[(&str, Value)], devices: Value) -> Tree {
    let addr = sim.addr().unwrap();
    let mut kv = vec![
        ("kind", Value::from("serial_101")),
        ("serial_port", Value::Str(format!("tcp://{addr}"))),
        ("timeout_ms", Value::UInt(2000)),
        ("link_timeout_ms", Value::UInt(300)),
        ("poll_ms", Value::UInt(100)),
        ("devices", devices),
    ];
    for (k, v) in extra {
        kv.retain(|(n, _)| n != k);
        kv.push((k, v.clone()));
    }
    Tree(map(&[("connections", map(&[("c1", map(&kv))]))]))
}

async fn station(slave: Slave) -> Sim {
    sim::listen_with("127.0.0.1:0", Config::default(), Proto::Iec101(slave))
        .await
        .unwrap()
}

/// Values by interrogation and spontaneously, a command with select and
/// feedback: the same checks on every line shape.
async fn reads_and_commands(slave: Slave, extra: &[(&str, Value)], ca: u64) {
    let sim = sim::listen_with(
        "127.0.0.1:0",
        Config {
            ca: u16::try_from(ca).unwrap(),
            points: 4,
        },
        Proto::Iec101(slave),
    )
    .await
    .unwrap();
    sim.set(Family::Double, 2001, 2.0);
    sim.set(Family::Scaled, 4101, 215.0);
    sim.set(Family::Float, 4201, 21.5);
    let mut points = every_family();
    if let Value::Map(m) = &mut points {
        m.insert(
            "breaker".into(),
            pt(
                "single_command",
                6001,
                &[WRITABLE, ("feedback_ioa", Value::UInt(1001))],
            ),
        );
    }
    let d = dev(
        ca,
        &[
            ("ci_s", Value::Float(0.5)),
            ("link_address", Value::UInt(slave.link_address.into())),
        ],
        points,
    );
    let h = H::start(line_tree(&sim, extra, map(&[("d1", d)]))).await;
    wait("d1 connected", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    wait("flt_4201", || {
        val(&h, "c1/d1/flt_4201") == Some(Value::Float(21.5))
    })
    .await;
    assert_eq!(val(&h, "c1/d1/dp_2001"), Some(Value::UInt(2)));
    match val(&h, "c1/d1/sva_4101") {
        Some(Value::Float(f)) => assert!((f - 21.5).abs() < 1e-9, "215 × 0.1: {f}"),
        other => panic!("sva_4101: {other:?}"),
    }
    wait("flt_9999 bad", || {
        qual(&h, "c1/d1/flt_9999") == Some(Quality::Bad)
    })
    .await;
    // spontaneous data
    sim.set(Family::Float, 4201, 30.25);
    wait("flt_4201 spontaneous", || {
        val(&h, "c1/d1/flt_4201") == Some(Value::Float(30.25))
    })
    .await;
    // a command: select, execute, the feedback
    let att = h
        .set("c1/d1/breaker", true, Some(h.ptok(Perm::Write)))
        .await;
    assert_eq!(status(&att), Some(Status::Ok), "{att:?}");
    wait("breaker feedback", || {
        val(&h, "c1/d1/breaker") == Some(Value::Bool(true))
    })
    .await;
    {
        let st = sim.state();
        let taken = st.taken.last().expect("a command taken");
        assert_eq!(taken.ioa, 6001);
        assert!(taken.selected, "selected first");
    }
    // a device action through the line
    let (st, v, msg) = act(
        &h,
        "c1/d1",
        "read_object",
        map(&[("ioa", Value::UInt(4101))]),
        Perm::Read,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert_eq!(
        field(&v.unwrap(), "address"),
        &Value::from("M_ME_NB_1:4101")
    );
    wait("it_5001 by counter interrogation", || {
        val(&h, "c1/d1/it_5001").is_some()
    })
    .await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unbalanced_line_polls_its_station() {
    reads_and_commands(Slave::default(), &[], 1).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unbalanced_line_with_wide_fields() {
    let slave = Slave {
        link_address: 0x0203,
        addr_size: 2,
        sizes: Sizes::IEC104,
        balanced: false,
    };
    let extra = [
        ("link_address_size", Value::UInt(2)),
        ("cot_size", Value::UInt(2)),
        ("ca_size", Value::UInt(2)),
        ("ioa_size", Value::UInt(3)),
        ("originator", Value::UInt(5)),
    ];
    reads_and_commands(slave, &extra, 300).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_balanced_line() {
    let slave = Slave {
        balanced: true,
        ..Slave::default()
    };
    reads_and_commands(slave, &[("link_mode", Value::from("balanced"))], 1).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_station_that_stops_answering_fails_and_comes_back() {
    let sim = station(Slave::default()).await;
    sim.set(Family::Float, 4201, 21.5);
    let d = dev(1, &[], map(&[("flt_4201", pt("float", 4201, &[]))]));
    let h = H::start(line_tree(&sim, &[], map(&[("d1", d)]))).await;
    wait("flt_4201", || {
        val(&h, "c1/d1/flt_4201") == Some(Value::Float(21.5))
    })
    .await;
    sim.set_silent(true);
    wait("flt_4201 bad", || {
        qual(&h, "c1/d1/flt_4201") == Some(Quality::Bad)
    })
    .await;
    // the line itself stays up: only the station's link is down
    assert_eq!(state(&h, "c1").as_deref(), Some("connected"));
    let interrogations = sim.state().interrogations;
    sim.set_silent(false);
    sim.set(Family::Float, 4201, 22.0);
    wait("flt_4201 good again", || {
        qual(&h, "c1/d1/flt_4201") == Some(Quality::Good)
            && val(&h, "c1/d1/flt_4201") == Some(Value::Float(22.0))
    })
    .await;
    // the station was interrogated again after its link came back
    wait("interrogated again", || {
        sim.state().interrogations > interrogations
    })
    .await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn line_params_are_checked() {
    use wyrm_link_iec104::Serial101;
    use wyrm_link_sdk::driver::Params;
    let parse = |kv: &[(&str, Value)]| {
        let v = map(kv);
        let m = wyrm_link_sdk::driver::params::normalize(&Serial101::schema(), &v)?;
        Serial101::from_map(&m)
    };
    let port = ("serial_port", Value::from("/dev/ttyS0"));
    parse(std::slice::from_ref(&port)).unwrap();
    parse(&[("serial_port", Value::from("tcp://10.0.0.5:4001"))]).unwrap();
    assert!(parse(&[("serial_port", Value::from("tcp://10.0.0.5"))]).is_err());
    assert!(parse(&[port.clone(), ("link_address_size", Value::UInt(0))]).is_err());
    parse(&[
        port.clone(),
        ("link_address_size", Value::UInt(0)),
        ("link_mode", Value::from("balanced")),
    ])
    .unwrap();
    assert!(parse(&[port.clone(), ("originator", Value::UInt(3))]).is_err());
    assert!(parse(&[port, ("ioa_size", Value::UInt(4))]).is_err());
}
