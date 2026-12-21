//! The `can` driver against its simulator: a `udp_bridge` connection over
//! cannelloni on loopback, through the wire format (`TestHarness`:
//! in-memory Zenoh session).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use std::net::SocketAddr;
use std::time::Duration;
use wyrm_core::meta::TextOrCode;
use wyrm_core::{Perm, Quality, Status, TypeCode, Value};
use wyrm_link_can::frame::{err, BusError, Key};
use wyrm_link_can::j1939::{self, J1939Id, Name};
use wyrm_link_can::sim::{self, data_frame, Sim};
use wyrm_link_can::Can;
use wyrm_link_sdk::driver::Tree;
use wyrm_link_sdk::TestHarness;

type H = TestHarness<Can>;

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

fn free_port() -> u16 {
    let s = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    s.local_addr().unwrap().port()
}

/// A simulator and the link's listen port.
async fn sim_bus() -> (Sim, u16) {
    let port = free_port();
    let peer: SocketAddr = format!("127.0.0.1:{port}").parse().unwrap();
    (sim::spawn("127.0.0.1:0", peer).await.unwrap(), port)
}

/// Connection `c1` (udp_bridge to `s`) with `conn` over the defaults and
/// the devices `devices`.
fn tree(s: &Sim, port: u16, conn: &[(&str, Value)], devices: Value) -> Tree {
    let mut c: Vec<(&str, Value)> = vec![
        ("kind", "udp_bridge".into()),
        ("host", "127.0.0.1".into()),
        ("port", Value::UInt(s.addr().unwrap().port().into())),
        ("listen_port", Value::UInt(port.into())),
    ];
    for (k, v) in conn {
        c.retain(|(n, _)| n != k);
        c.push((k, v.clone()));
    }
    c.push(("devices", devices));
    Tree(map(&[("connections", map(&[("c1", map(&c))]))]))
}

fn message(id: &str, extra: &[(&str, Value)], points: Value) -> Value {
    let mut kv = vec![("kind", Value::from("message")), ("id", Value::from(id))];
    kv.extend_from_slice(extra);
    kv.push(("points", points));
    map(&kv)
}

fn pgn(pgn: u32, extra: &[(&str, Value)], points: Value) -> Value {
    let mut kv = vec![
        ("kind", Value::from("pgn")),
        ("pgn", Value::UInt(pgn.into())),
    ];
    kv.extend_from_slice(extra);
    kv.push(("points", points));
    map(&kv)
}

fn sig(start: u64, len: u64, extra: &[(&str, Value)]) -> Value {
    let mut kv = vec![
        ("start_bit", Value::UInt(start)),
        ("length", Value::UInt(len)),
    ];
    kv.extend_from_slice(extra);
    map(&kv)
}

fn state(h: &H, base: &str) -> Option<String> {
    match h.ctx().last(&format!("{base}/status"))?.v {
        Value::UInt(i) => wyrm_link_sdk::driver::NodeState::NAMES
            .get(usize::try_from(i).unwrap())
            .map(|s| (*s).to_owned()),
        _ => None,
    }
}

fn error(h: &H, base: &str) -> Option<String> {
    match h.ctx().last(&format!("{base}/error"))?.v {
        Value::Str(s) => Some(s),
        _ => None,
    }
}

async fn wait(what: &str, mut f: impl FnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    while !f() {
        assert!(tokio::time::Instant::now() < deadline, "timeout: {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn val(h: &H, p: &str) -> Option<Value> {
    h.ctx().last(&format!("c1/{p}")).map(|s| s.v)
}

fn qual(h: &H, p: &str) -> Option<Quality> {
    h.ctx().last(&format!("c1/{p}")).map(|s| s.q)
}

fn status(a: &wyrm_core::Attachment) -> Option<Status> {
    match a.status? {
        wyrm_core::status::StatusCode::Known(s) => Some(s),
        _ => None,
    }
}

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

fn rows(v: &Value) -> Vec<Value> {
    match field(v, "rows") {
        Value::Array(a) => a.clone(),
        other => panic!("not a list: {other:?}"),
    }
}

async fn connected(h: &H) {
    wait("connected", || {
        state(h, "c1").as_deref() == Some("connected")
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn signals_arrive_from_frames() {
    let (s, port) = sim_bus().await;
    let points = map(&[
        (
            "speed",
            sig(
                0,
                16,
                &[("factor", Value::Float(0.01)), ("unit", "km/h".into())],
            ),
        ),
        (
            "temp",
            sig(
                16,
                8,
                &[
                    ("value_type", "signed".into()),
                    ("offset", Value::Float(-40.0)),
                ],
            ),
        ),
        (
            "gear",
            sig(24, 4, &[("values", "0=Neutral,1=First,2=Second".into())]),
        ),
        ("ok", sig(28, 1, &[("value_type", "bool".into())])),
        (
            "pressure",
            sig(
                39,
                16,
                &[("byte_order", "big".into()), ("factor", Value::Float(0.1))],
            ),
        ),
        ("raw", map(&[("view", "raw".into())])),
        ("count", map(&[("view", "count".into())])),
    ]);
    let h = H::start(tree(
        &s,
        port,
        &[],
        map(&[("engine", message("0x123", &[], points))]),
    ))
    .await;
    connected(&h).await;
    // speed 123.45 km/h, temp -10 °C (raw 30 as i8 → 30 - 40), gear 1, ok, pressure 0x1234 * 0.1
    s.cyclic(
        data_frame(0x123, false, &[0x39, 0x30, 30, 0x11, 0x12, 0x34, 0, 0]),
        Duration::from_millis(20),
    );
    wait("values", || {
        [
            "engine/speed",
            "engine/temp",
            "engine/gear",
            "engine/ok",
            "engine/pressure",
            "engine/raw",
        ]
        .iter()
        .all(|p| qual(&h, p) == Some(Quality::Good))
    })
    .await;
    assert_eq!(val(&h, "engine/speed"), Some(Value::Float(123.45)));
    assert_eq!(val(&h, "engine/temp"), Some(Value::Float(-10.0)));
    assert_eq!(val(&h, "engine/gear"), Some(Value::UInt(1)));
    assert_eq!(val(&h, "engine/ok"), Some(Value::Bool(true)));
    let Some(Value::Float(p)) = val(&h, "engine/pressure") else {
        panic!("pressure")
    };
    assert!((p - 466.0).abs() < 1e-9, "{p}");
    assert_eq!(val(&h, "engine/raw"), Some(Value::from("39301E1112340000")));
    let m = h.meta("c1/engine/speed").await.1.unwrap();
    assert_eq!(m.ty, Some(TypeCode::Number));
    assert_eq!(m.unit, Some(TextOrCode::Text("km/h".into())));
    let m = h.meta("c1/engine/gear").await.1.unwrap();
    assert_eq!(m.ty, Some(TypeCode::Enum));
    assert_eq!(m.enum_values.unwrap()[1], "First");
    // a change is a new value
    s.cyclic(
        data_frame(0x123, false, &[0x10, 0x27, 30, 0x12, 0x12, 0x34, 0, 0]),
        Duration::from_millis(20),
    );
    wait("speed changed", || {
        val(&h, "engine/speed") == Some(Value::Float(100.0))
    })
    .await;
    assert_eq!(val(&h, "engine/gear"), Some(Value::UInt(2)));
    // the link only listened
    assert!(s.received().is_empty(), "{:?}", s.received());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_silent_message_goes_stale_then_bad() {
    let (s, port) = sim_bus().await;
    let points = map(&[("v", sig(0, 8, &[]))]);
    let h = H::start(tree(
        &s,
        port,
        &[],
        map(&[(
            "m",
            message("0x10", &[("timeout_ms", Value::UInt(300))], points),
        )]),
    ))
    .await;
    connected(&h).await;
    s.cyclic(data_frame(0x10, false, &[7]), Duration::from_millis(50));
    wait("value", || qual(&h, "m/v") == Some(Quality::Good)).await;
    s.stop(Key {
        id: 0x10,
        extended: false,
    });
    wait(
        "bad",
        || matches!(qual(&h, "m/v"), Some(q) if q != Quality::Good && q != Quality::Uncertain),
    )
    .await;
    assert_eq!(val(&h, "m/v"), Some(Value::UInt(7)), "value kept");
    wait("device failed", || {
        state(&h, "c1/m").as_deref() == Some("failed")
    })
    .await;
    assert!(
        error(&h, "c1/m").unwrap().contains("no frame"),
        "{:?}",
        error(&h, "c1/m")
    );
    // back
    s.cyclic(data_frame(0x10, false, &[8]), Duration::from_millis(50));
    wait("good again", || {
        val(&h, "m/v") == Some(Value::UInt(8)) && qual(&h, "m/v") == Some(Quality::Good)
    })
    .await;
    assert_eq!(state(&h, "c1").as_deref(), Some("connected"));
}

#[tokio::test(flavor = "multi_thread")]
async fn tx_signals_are_sent_and_read_back() {
    let (s, port) = sim_bus().await;
    let points = map(&[
        (
            "setpoint",
            sig(
                0,
                16,
                &[
                    ("factor", Value::Float(0.5)),
                    ("writable", Value::Bool(true)),
                    ("maximum", Value::Float(1000.0)),
                ],
            ),
        ),
        (
            "mode",
            sig(
                16,
                2,
                &[
                    ("values", "0=Off,1=Auto,2=Manual".into()),
                    ("writable", Value::Bool(true)),
                ],
            ),
        ),
    ]);
    let rx_points = map(&[("v", sig(0, 8, &[("writable", Value::Bool(true))]))]);
    let h = H::start(tree(
        &s,
        port,
        &[("transmit", Value::Bool(true))],
        map(&[
            (
                "cmd",
                message(
                    "0x200",
                    &[
                        ("direction", "tx".into()),
                        ("length", Value::UInt(4)),
                        ("initial", "00000003".into()),
                        ("cycle_ms", Value::UInt(100)),
                    ],
                    points,
                ),
            ),
            ("feedback", message("0x201", &[], rx_points)),
        ]),
    ))
    .await;
    connected(&h).await;
    let tok = || Some(h.ptok(Perm::Write));
    assert_eq!(
        status(&h.set("c1/cmd/setpoint", 21.5, tok()).await),
        Some(Status::Ok)
    );
    assert_eq!(
        val(&h, "cmd/setpoint"),
        Some(Value::Float(21.5)),
        "read back from the bus"
    );
    assert_eq!(
        status(&h.set("c1/cmd/mode", 2u64, tok()).await),
        Some(Status::Ok)
    );
    let sent = s.received();
    let last = sent.iter().rev().find(|f| f.key.id == 0x200).unwrap();
    assert_eq!(
        last.data,
        vec![43, 0, 2, 3],
        "setpoint 43 × 0.5, mode 2, the initial byte kept"
    );
    // out of range and an rx message are refused, nothing sent
    let before = s.received().len();
    assert_ne!(
        status(&h.set("c1/cmd/setpoint", 5000.0, tok()).await),
        Some(Status::Ok)
    );
    assert_ne!(
        status(&h.set("c1/feedback/v", 1u64, tok()).await),
        Some(Status::Ok)
    );
    assert!(s.received().len() <= before + 1, "at most a cyclic frame");
    // the cycle keeps sending the last payload
    let n = s.received().iter().filter(|f| f.key.id == 0x200).count();
    tokio::time::sleep(Duration::from_millis(450)).await;
    let later: Vec<_> = s
        .received()
        .into_iter()
        .filter(|f| f.key.id == 0x200)
        .collect();
    assert!(later.len() >= n + 3, "{} then {}", n, later.len());
    assert_eq!(later.last().unwrap().data, vec![43, 0, 2, 3]);
    // send_frame: any frame, at config
    let (st, _, msg) = act(
        &h,
        "c1",
        "send_frame",
        map(&[("id", "0x7DF".into()), ("data", "0201".into())]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    wait("sent", || {
        s.received()
            .iter()
            .any(|f| f.key.id == 0x7DF && f.data == [2, 1])
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn without_transmit_nothing_leaves() {
    let (s, port) = sim_bus().await;
    let points = map(&[("v", sig(0, 8, &[("writable", Value::Bool(true))]))]);
    let h = H::start(tree(
        &s,
        port,
        &[],
        map(&[(
            "cmd",
            message(
                "0x300",
                &[("direction", "tx".into()), ("cycle_ms", Value::UInt(50))],
                points,
            ),
        )]),
    ))
    .await;
    connected(&h).await;
    assert_ne!(
        status(&h.set("c1/cmd/v", 1u64, Some(h.ptok(Perm::Write))).await),
        Some(Status::Ok)
    );
    let (st, _, _) = act(
        &h,
        "c1",
        "send_frame",
        map(&[("id", "0x1".into())]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::PermissionDenied));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(s.received().is_empty(), "{:?}", s.received());
}

#[tokio::test(flavor = "multi_thread")]
async fn multiplexed_pages_keep_their_own_values() {
    let (s, port) = sim_bus().await;
    let points = map(&[
        ("page", sig(0, 8, &[])),
        ("a", sig(8, 16, &[("mux_value", Value::UInt(0))])),
        ("b", sig(8, 16, &[("mux_value", Value::UInt(1))])),
    ]);
    let h = H::start(tree(
        &s,
        port,
        &[],
        map(&[(
            "mux",
            message("0x400", &[("mux_signal", "page".into())], points),
        )]),
    ))
    .await;
    connected(&h).await;
    wait("polled", || {
        state(&h, "c1/mux").as_deref() == Some("connected")
    })
    .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    s.send(&[data_frame(0x400, false, &[0, 0x34, 0x12])]).await;
    s.send(&[data_frame(0x400, false, &[1, 0x78, 0x56])]).await;
    wait("both pages", || {
        val(&h, "mux/a") == Some(Value::UInt(0x1234))
            && val(&h, "mux/b") == Some(Value::UInt(0x5678))
    })
    .await;
    s.send(&[data_frame(0x400, false, &[1, 1, 0])]).await;
    wait("page 1 changed", || {
        val(&h, "mux/b") == Some(Value::UInt(1))
    })
    .await;
    assert_eq!(val(&h, "mux/a"), Some(Value::UInt(0x1234)));
}

const OUR_NAME: &str = "A00000FF00000080";

#[tokio::test(flavor = "multi_thread")]
async fn j1939_messages_dm1_and_not_available() {
    let (s, port) = sim_bus().await;
    let eec1 = map(&[
        (
            "rpm",
            sig(
                24,
                16,
                &[
                    ("factor", Value::Float(0.125)),
                    ("j1939_na", Value::Bool(true)),
                    ("unit", "rpm".into()),
                ],
            ),
        ),
        (
            "torque",
            sig(
                16,
                8,
                &[
                    ("offset", Value::Float(-125.0)),
                    ("j1939_na", Value::Bool(true)),
                ],
            ),
        ),
    ]);
    let dm1 = map(&[
        (
            "mil",
            map(&[("view", "dm_lamp".into()), ("lamp", "mil".into())]),
        ),
        (
            "amber",
            map(&[("view", "dm_lamp".into()), ("lamp", "amber_warning".into())]),
        ),
        ("count", map(&[("view", "dm_count".into())])),
        ("faults", map(&[("view", "dm_faults".into())])),
    ]);
    let h = H::start(tree(
        &s,
        port,
        &[("j1939", Value::Bool(true))],
        map(&[
            ("eec1", pgn(61444, &[("source", Value::UInt(0))], eec1)),
            (
                "dm1",
                pgn(j1939::PGN_DM1, &[("source", Value::UInt(0))], dm1),
            ),
            (
                "vin",
                pgn(
                    65260,
                    &[("length", Value::UInt(17))],
                    map(&[("raw", map(&[("view", "raw".into())]))]),
                ),
            ),
        ]),
    ))
    .await;
    connected(&h).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    // EEC1 from 0: torque byte 0xFF (not available), rpm 1500
    s.send_j1939(
        61444,
        0,
        255,
        &[0xF0, 0x7D, 0xFF, 0xE0, 0x2E, 0, 0xFF, 0xFF],
    )
    .await;
    // and from another source: not ours
    s.send_j1939(
        61444,
        3,
        255,
        &[0xF0, 0x7D, 0xFF, 0x00, 0x00, 0, 0xFF, 0xFF],
    )
    .await;
    wait("rpm", || val(&h, "eec1/rpm") == Some(Value::Float(1500.0))).await;
    wait(
        "torque bad",
        || matches!(qual(&h, "eec1/torque"), Some(q) if q != Quality::Good),
    )
    .await;
    // DM1 by BAM: MIL on, amber slow flash, two codes
    s.send_j1939(
        j1939::PGN_DM1,
        0,
        255,
        &[0x44, 0x00, 100, 0, 1, 3, 0x6E, 0x00, 0x04, 0x01, 0xFF, 0xFF],
    )
    .await;
    // the points of one message are published one by one: wait for all of them, then check
    wait("dm1", || {
        val(&h, "dm1/count") == Some(Value::UInt(2))
            && ["dm1/mil", "dm1/amber", "dm1/faults"]
                .iter()
                .all(|p| val(&h, p).is_some())
    })
    .await;
    assert_eq!(val(&h, "dm1/mil"), Some(Value::UInt(2)), "slow flash");
    assert_eq!(val(&h, "dm1/amber"), Some(Value::UInt(2)));
    assert_eq!(
        val(&h, "dm1/faults"),
        Some(Value::from("SPN 100 FMI 1 OC 3; SPN 110 FMI 4 OC 1"))
    );
    let (st, v, msg) = act(&h, "c1/dm1", "faults", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    assert_eq!(rows(field(&v, "faults")).len(), 2);
    // a CMDT between two other nodes is read too
    s.send_cmdt(65260, 0, 0x21, b"WYRMVIN0123456789").await;
    wait("vin", || {
        val(&h, "vin/raw")
            == Some(Value::from(wyrm_core::hex::encode_upper(
                b"WYRMVIN0123456789",
            )))
    })
    .await;
    let (st, v, _) = act(&h, "c1", "seen_ids", map(&[]), Perm::Config).await;
    assert_eq!(st, Some(Status::Ok));
    let v = v.unwrap();
    assert!(rows(&v)
        .iter()
        .any(|r| field(r, "pgn") == &Value::UInt(61444)));
}

#[tokio::test(flavor = "multi_thread")]
async fn j1939_requests_and_the_address_claim() {
    let (s, port) = sim_bus().await;
    s.answer(65260, 0, b"WYRMVIN0123456789".to_vec());
    let vin = map(&[("raw", map(&[("view", "raw".into())]))]);
    let h = H::start(tree(
        &s,
        port,
        &[
            ("j1939", Value::Bool(true)),
            ("transmit", Value::Bool(true)),
            ("address", Value::UInt(0x80)),
            ("name", OUR_NAME.into()),
        ],
        map(&[(
            "vin",
            pgn(
                65260,
                &[
                    ("source", Value::UInt(0)),
                    ("length", Value::UInt(17)),
                    ("request_s", Value::UInt(1)),
                ],
                vin,
            ),
        )]),
    ))
    .await;
    connected(&h).await;
    wait("vin", || {
        val(&h, "vin/raw")
            == Some(Value::from(wyrm_core::hex::encode_upper(
                b"WYRMVIN0123456789",
            )))
    })
    .await;
    let sent = s.received();
    let claim = sent
        .iter()
        .find(|f| J1939Id::parse(f.key.id).pgn == j1939::PGN_ADDRESS_CLAIMED)
        .unwrap();
    assert_eq!(J1939Id::parse(claim.key.id).source, 0x80);
    assert_eq!(claim.data, Name::parse(OUR_NAME).unwrap().0.to_le_bytes());
    assert!(sent.iter().any(|f| {
        let id = J1939Id::parse(f.key.id);
        id.pgn == j1939::PGN_REQUEST && id.destination == 0 && f.data == [0xEC, 0xFE, 0]
    }));
    let (st, v, _) = act(&h, "c1", "bus_info", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok));
    assert_eq!(field(&v.unwrap(), "j1939_address"), &Value::UInt(0x80));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lower_name_takes_our_address() {
    let (s, port) = sim_bus().await;
    s.contend(Name(1), 0x80);
    let h = H::start(tree(
        &s,
        port,
        &[
            ("j1939", Value::Bool(true)),
            ("transmit", Value::Bool(true)),
            ("address", Value::UInt(0x80)),
            ("name", OUR_NAME.into()),
        ],
        map(&[("m", message("0x1", &[], map(&[("v", sig(0, 8, &[]))])))]),
    ))
    .await;
    wait("lost", || {
        error(&h, "c1").is_some_and(|e| e.contains("lost to NAME"))
    })
    .await;
    let cannot = s.received().into_iter().any(|f| {
        let id = J1939Id::parse(f.key.id);
        id.pgn == j1939::PGN_ADDRESS_CLAIMED && id.source == j1939::NULL_ADDRESS
    });
    assert!(cannot, "Cannot Claim sent");
}

#[tokio::test(flavor = "multi_thread")]
async fn bus_off_fails_the_devices_and_actions_show_the_bus() {
    let (s, port) = sim_bus().await;
    let h = H::start(tree(
        &s,
        port,
        &[],
        map(&[("m", message("0x55", &[], map(&[("v", sig(0, 8, &[]))])))]),
    ))
    .await;
    connected(&h).await;
    s.cyclic(data_frame(0x55, false, &[1]), Duration::from_millis(20));
    s.send(&[data_frame(0x56, false, &[9, 9])]).await;
    wait("value", || qual(&h, "m/v") == Some(Quality::Good)).await;
    let (st, v, _) = act(
        &h,
        "c1",
        "recent_frames",
        map(&[("id", "0x56".into())]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok));
    assert_eq!(field(&rows(&v.unwrap())[0], "data"), &Value::from("0909"));
    let (_, v, _) = act(&h, "c1", "seen_ids", map(&[]), Perm::Config).await;
    let ids: Vec<Value> = rows(&v.unwrap())
        .iter()
        .map(|r| field(r, "id").clone())
        .collect();
    assert_eq!(ids, vec![Value::from("055"), Value::from("056")]);
    // seen_ids and recent_frames show the whole bus: config only
    let (st, _, _) = act(&h, "c1", "seen_ids", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::PermissionDenied));
    s.error(BusError {
        class: err::BUSOFF,
        controller: 0,
        tx_errors: 255,
        rx_errors: 0,
    })
    .await;
    wait("device failed", || {
        error(&h, "c1/m").is_some_and(|e| e.contains("bus off"))
    })
    .await;
    let (_, v, _) = act(&h, "c1", "bus_info", map(&[]), Perm::Read).await;
    assert_eq!(field(&v.unwrap(), "bus_state"), &Value::from("bus_off"));
    s.error(BusError {
        class: err::RESTARTED,
        controller: 0,
        tx_errors: 0,
        rx_errors: 0,
    })
    .await;
    wait("back", || state(&h, "c1/m").as_deref() == Some("connected")).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn create_raw_points_fills_a_device() {
    let (s, port) = sim_bus().await;
    let h = H::start(tree(
        &s,
        port,
        &[],
        map(&[("m", message("0x77", &[], map(&[])))]),
    ))
    .await;
    connected(&h).await;
    let (st, v, msg) = act(&h, "c1/m", "create_raw_points", map(&[]), Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert!(format!("{v:?}").contains("frame"), "{v:?}");
    s.cyclic(data_frame(0x77, false, &[0xAB]), Duration::from_millis(20));
    wait("raw", || val(&h, "m/frame/raw") == Some(Value::from("AB"))).await;
    wait(
        "rate",
        || matches!(val(&h, "m/frame/rate"), Some(Value::Float(r)) if r > 10.0),
    )
    .await;
}

const DBC: &str = r#"VERSION ""
BU_: ECU1
BO_ 291 EngineData: 8 ECU1
 SG_ Speed : 0|16@1+ (0.01,0) [0|655.35] "km/h" Vector__XXX
 SG_ Gear : 24|4@1+ (1,0) [0|15] "" Vector__XXX
BO_ 2364540158 EEC1: 8 ECU1
 SG_ EngineSpeed : 24|16@1+ (0.125,0) [0|8031.875] "rpm" Vector__XXX
BA_DEF_ BO_ "GenMsgCycleTime" INT 0 10000;
BA_DEF_ BO_ "VFrameFormat" ENUM "StandardCAN","ExtendedCAN","reserved","J1939PG";
BA_ "GenMsgCycleTime" BO_ 291 100;
BA_ "VFrameFormat" BO_ 2364540158 3;
VAL_ 291 Gear 0 "Neutral" 1 "First" ;
"#;

#[tokio::test(flavor = "multi_thread")]
async fn import_dbc_makes_a_connection() {
    let (s, port) = sim_bus().await;
    let h = H::start(Tree(map(&[("connections", map(&[]))]))).await;
    let mut r = h
        .invoke(
            "",
            "import_dbc",
            map(&[
                ("dbc", DBC.into()),
                ("name", "truck".into()),
                ("kind", "udp_bridge".into()),
                ("port", Value::UInt(s.addr().unwrap().port().into())),
                ("listen_port", Value::UInt(port.into())),
            ]),
            Some(h.ptok(Perm::Config)),
        )
        .await;
    let r = r.remove(0);
    assert_eq!(status(&r.att), Some(Status::Ok), "{:?}", r.att.err);
    let v = r.value().unwrap();
    assert_eq!(field(&v, "messages"), &Value::UInt(2));
    assert_eq!(field(&v, "j1939_devices"), &Value::UInt(1));
    // an imported connection starts stopped
    wait("stopped", || {
        state(&h, "truck").as_deref() == Some("stopped")
    })
    .await;
    let (st, _, msg) = act(&h, "truck", "start", map(&[]), Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    wait("connected", || {
        state(&h, "truck").as_deref() == Some("connected")
    })
    .await;
    s.cyclic(
        data_frame(0x123, false, &[0x39, 0x30, 0, 1, 0, 0, 0, 0]),
        Duration::from_millis(20),
    );
    s.send_j1939(61444, 0x00, 255, &[0, 0, 0, 0xE0, 0x2E, 0, 0, 0])
        .await;
    wait("imported values", || {
        h.ctx().last("truck/engine_data/speed").map(|s| s.v) == Some(Value::Float(123.45))
            && h.ctx().last("truck/eec1/engine_speed").map(|s| s.v) == Some(Value::Float(1500.0))
    })
    .await;
    let m = h.meta("truck/engine_data/gear").await.1.unwrap();
    assert_eq!(m.ty, Some(TypeCode::Enum));
    let m = h.meta("truck/eec1/engine_speed").await.1.unwrap();
    assert_eq!(m.unit, Some(TextOrCode::Text("rpm".into())));
}

fn j1939_on() -> [(&'static str, Value); 4] {
    [
        ("j1939", Value::Bool(true)),
        ("transmit", Value::Bool(true)),
        ("address", Value::UInt(0x80)),
        ("name", OUR_NAME.into()),
    ]
}

fn bus_event(class: u32) -> BusError {
    BusError {
        class,
        controller: 0,
        tx_errors: 0,
        rx_errors: 0,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_point_without_a_range_takes_writes() {
    let (s, port) = sim_bus().await;
    let points = map(&[("v", sig(0, 16, &[("writable", Value::Bool(true))]))]);
    let h = H::start(tree(
        &s,
        port,
        &[("transmit", Value::Bool(true))],
        map(&[(
            "cmd",
            message("0x200", &[("direction", "tx".into())], points),
        )]),
    ))
    .await;
    connected(&h).await;
    let r = h.set("c1/cmd/v", 300u64, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&r), Some(Status::Ok), "{:?}", r.err);
    assert_eq!(val(&h, "cmd/v"), Some(Value::UInt(300)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_remote_frame_is_not_a_value() {
    let (s, port) = sim_bus().await;
    let points = map(&[
        ("v", sig(0, 8, &[])),
        ("count", map(&[("view", "count".into())])),
    ]);
    let h = H::start(tree(
        &s,
        port,
        &[],
        map(&[
            ("m", message("0x55", &[], points)),
            ("mark", message("0x56", &[], map(&[("v", sig(0, 8, &[]))]))),
        ]),
    ))
    .await;
    connected(&h).await;
    let mut ask = data_frame(0x55, false, &[0; 8]);
    ask.rtr = true;
    s.send(&[
        data_frame(0x55, false, &[7]),
        ask,
        data_frame(0x56, false, &[1]),
    ])
    .await;
    wait("mark", || val(&h, "mark/v") == Some(Value::UInt(1))).await;
    wait("value", || val(&h, "m/v").is_some()).await;
    assert_eq!(val(&h, "m/v"), Some(Value::UInt(7)));
    assert_eq!(val(&h, "m/count"), Some(Value::UInt(1)));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_bridge_port_is_opened_again_after_the_address_was_lost() {
    let (s, port) = sim_bus().await;
    let h = H::start(tree(
        &s,
        port,
        &j1939_on(),
        map(&[("m", message("0x1", &[], map(&[("v", sig(0, 8, &[]))])))]),
    ))
    .await;
    connected(&h).await;
    // polled on the first bus, so its plan is in use
    s.send(&[data_frame(0x1, false, &[1])]).await;
    wait("polled", || val(&h, "m/v") == Some(Value::UInt(1))).await;
    s.send(&[j1939::address_claimed(Name(1), 0x80)]).await;
    wait("lost", || {
        error(&h, "c1").is_some_and(|e| e.contains("lost to NAME"))
    })
    .await;
    connected(&h).await;
    s.cyclic(data_frame(0x1, false, &[2]), Duration::from_millis(50));
    wait("values again", || {
        val(&h, "m/v") == Some(Value::UInt(2)) && qual(&h, "m/v") == Some(Quality::Good)
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_write_is_not_sent_later() {
    let (s, port) = sim_bus().await;
    let points = map(&[
        ("a", sig(0, 8, &[("writable", Value::Bool(true))])),
        ("b", sig(8, 8, &[("writable", Value::Bool(true))])),
    ]);
    let h = H::start(tree(
        &s,
        port,
        &[("transmit", Value::Bool(true))],
        map(&[(
            "cmd",
            message(
                "0x200",
                &[
                    ("direction", "tx".into()),
                    ("length", Value::UInt(2)),
                    ("cycle_ms", Value::UInt(50)),
                ],
                points,
            ),
        )]),
    ))
    .await;
    connected(&h).await;
    let tok = || Some(h.ptok(Perm::Write));
    assert_eq!(
        status(&h.set("c1/cmd/a", 1u64, tok()).await),
        Some(Status::Ok)
    );
    s.error(bus_event(err::BUSOFF)).await;
    wait("bus off", || {
        error(&h, "c1/cmd").is_some_and(|e| e.contains("bus off"))
    })
    .await;
    assert_ne!(
        status(&h.set("c1/cmd/a", 99u64, tok()).await),
        Some(Status::Ok)
    );
    s.error(bus_event(err::RESTARTED)).await;
    wait("back", || {
        state(&h, "c1/cmd").as_deref() == Some("connected")
    })
    .await;
    assert_eq!(
        status(&h.set("c1/cmd/b", 2u64, tok()).await),
        Some(Status::Ok)
    );
    tokio::time::sleep(Duration::from_millis(200)).await;
    let sent: Vec<Vec<u8>> = s
        .received()
        .into_iter()
        .filter(|f| f.key.id == 0x200)
        .map(|f| f.data)
        .collect();
    assert!(sent.iter().all(|d| d[0] != 99), "{sent:?}");
    assert_eq!(sent.last(), Some(&vec![1, 2]));
}

#[tokio::test(flavor = "multi_thread")]
async fn long_messages_go_one_after_the_other() {
    let (s, port) = sim_bus().await;
    let long = |n: u32| {
        pgn(
            n,
            &[
                ("direction", "tx".into()),
                ("length", Value::UInt(28)),
                ("cycle_ms", Value::UInt(250)),
            ],
            map(&[("v", sig(0, 8, &[("writable", Value::Bool(true))]))]),
        )
    };
    let h = H::start(tree(
        &s,
        port,
        &j1939_on(),
        map(&[("a", long(65280)), ("b", long(65281))]),
    ))
    .await;
    connected(&h).await;
    tokio::time::sleep(Duration::from_millis(2500)).await;
    // every announcement is followed by its own four packets
    let tp: Vec<(u32, u8)> = s
        .received()
        .iter()
        .map(|f| (J1939Id::parse(f.key.id).pgn, f.data[0]))
        .filter(|(p, _)| [j1939::PGN_TP_CM, j1939::PGN_TP_DT].contains(p))
        .collect();
    assert!(tp.len() >= 15, "{tp:?}");
    for (i, (p, first)) in tp.iter().enumerate() {
        let want = match i % 5 {
            0 => (j1939::PGN_TP_CM, 32),
            k => (j1939::PGN_TP_DT, u8::try_from(k).unwrap()),
        };
        assert_eq!((*p, *first), want, "frame {i} of {tp:?}");
    }
}
