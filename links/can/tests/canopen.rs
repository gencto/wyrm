//! The `can` driver's CANopen part (ADR 0072) against the simulator's
//! CANopen nodes: a `udp_bridge` connection over cannelloni on loopback,
//! through the wire format (`TestHarness`: in-memory Zenoh session).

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
use wyrm_core::{Perm, Quality, Status, Value};
use wyrm_link_can::frame::{err, BusError};
use wyrm_link_can::sim::{self, Sim};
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

fn node(n: u64, extra: &[(&str, Value)], points: Value) -> Value {
    let mut kv = vec![
        ("kind", Value::from("canopen_node")),
        ("node_id", Value::UInt(n)),
    ];
    kv.extend_from_slice(extra);
    kv.push(("points", points));
    map(&kv)
}

fn pt(view: &str, extra: &[(&str, Value)]) -> Value {
    let mut kv = vec![("view", Value::from(view))];
    kv.extend_from_slice(extra);
    map(&kv)
}

fn canopen_on(transmit: bool) -> Vec<(&'static str, Value)> {
    vec![
        ("canopen", Value::Bool(true)),
        ("transmit", Value::Bool(transmit)),
    ]
}

/// An IO module: device type, name, two inputs in TPDO 1, a setpoint,
/// the TPDO's own settings.
fn io_node(s: &Sim, n: u8) {
    s.canopen(
        n,
        &[
            ((0x1000, 0), vec![0x91, 0x01, 0x0F, 0x00]),
            ((0x1008, 0), b"WYRM IO module".to_vec()),
            ((0x1018, 1), vec![0x78, 0x56, 0x34, 0x12]),
            ((0x1018, 2), vec![2, 0, 0, 0]),
            ((0x1018, 3), vec![1, 0, 0, 0]),
            ((0x1018, 4), vec![9, 0, 0, 0]),
            ((0x1800, 1), (0x180 + u32::from(n)).to_le_bytes().to_vec()),
            ((0x1A00, 0), vec![2]),
            ((0x1A00, 1), 0x6000_0108u32.to_le_bytes().to_vec()),
            ((0x1A00, 2), 0x6401_0110u32.to_le_bytes().to_vec()),
            ((0x1400, 1), 0x8000_0200u32.to_le_bytes().to_vec()),
            ((0x6000, 1), vec![0x5A]),
            ((0x6401, 1), (-300i16).to_le_bytes().to_vec()),
            ((0x2000, 0), vec![0, 0]),
        ],
    );
    s.read_only(n, 0x1000, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_node_is_started_read_by_pdo_and_sdo_and_written() {
    let (s, port) = sim_bus().await;
    io_node(&s, 5);
    s.heartbeat(5, Duration::from_millis(100));
    s.tpdo(
        5,
        0x185,
        Duration::from_millis(50),
        &[(0x6000, 1), (0x6401, 1)],
    );
    let points = map(&[
        ("state", pt("nmt_state", &[])),
        ("boots", pt("boot_count", &[])),
        (
            "inputs",
            pt(
                "tpdo",
                &[
                    ("start_bit", Value::UInt(0)),
                    ("length", Value::UInt(8)),
                    ("data_type", "u8".into()),
                ],
            ),
        ),
        (
            "analog",
            pt(
                "tpdo",
                &[
                    ("start_bit", Value::UInt(8)),
                    ("length", Value::UInt(16)),
                    ("data_type", "i16".into()),
                    ("factor", Value::Float(0.5)),
                    ("unit", "°C".into()),
                ],
            ),
        ),
        (
            "name",
            pt(
                "sdo",
                &[
                    ("index", "0x1008".into()),
                    ("data_type", "visible_string".into()),
                    ("poll_s", Value::Float(0.2)),
                ],
            ),
        ),
        (
            "setpoint",
            pt(
                "sdo",
                &[
                    ("index", "0x2000".into()),
                    ("data_type", "u16".into()),
                    ("writable", Value::Bool(true)),
                    ("poll_s", Value::Float(0.2)),
                ],
            ),
        ),
        (
            "device_type",
            pt(
                "sdo",
                &[
                    ("index", "0x1000".into()),
                    ("data_type", "u32".into()),
                    ("writable", Value::Bool(true)),
                    ("poll_s", Value::Float(0.2)),
                ],
            ),
        ),
    ]);
    let h = H::start(tree(
        &s,
        port,
        &canopen_on(true),
        map(&[(
            "io",
            node(
                5,
                &[
                    ("heartbeat_ms", Value::UInt(500)),
                    ("start_node", Value::Bool(true)),
                ],
                points,
            ),
        )]),
    ))
    .await;
    connected(&h).await;
    wait("started", || s.nmt_state(5) == Some(0x05)).await;
    wait("operational", || {
        val(&h, "io/state") == Some(Value::UInt(3))
    })
    .await;
    wait("inputs", || val(&h, "io/inputs") == Some(Value::UInt(0x5A))).await;
    wait("analog", || {
        val(&h, "io/analog") == Some(Value::Float(-150.0))
    })
    .await;
    wait("name", || {
        val(&h, "io/name") == Some(Value::from("WYRM IO module"))
    })
    .await;
    wait("device type", || {
        val(&h, "io/device_type") == Some(Value::UInt(0x000F_0191))
    })
    .await;
    // a reset: the node boots, and is started again
    let (st, _, msg) = act(
        &h,
        "c1/io",
        "nmt",
        map(&[("command", "reset_node".into())]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    wait(
        "boot seen",
        || matches!(val(&h, "io/boots"), Some(Value::UInt(n)) if n >= 1),
    )
    .await;
    wait("started again", || s.nmt_state(5) == Some(0x05)).await;
    // a write by SDO download, read back by the next upload
    let tok = || Some(h.ptok(Perm::Write));
    assert_eq!(
        status(&h.set("c1/io/setpoint", 1234u64, tok()).await),
        Some(Status::Ok)
    );
    assert_eq!(s.object(5, 0x2000, 0), Some(vec![0xD2, 0x04]));
    wait("setpoint", || {
        val(&h, "io/setpoint") == Some(Value::UInt(1234))
    })
    .await;
    // the node refuses: the abort is the write's error, nothing changes
    assert_ne!(
        status(&h.set("c1/io/device_type", 1u64, tok()).await),
        Some(Status::Ok)
    );
    assert_eq!(s.object(5, 0x1000, 0), Some(vec![0x91, 0x01, 0x0F, 0x00]));
    // a new value of the PDO
    s.set_object(5, 0x6000, 1, vec![0x0F]);
    wait("inputs again", || {
        val(&h, "io/inputs") == Some(Value::UInt(0x0F))
    })
    .await;
    // the node goes silent: no heartbeat, the device fails
    s.silence(5, true);
    wait("silent", || {
        error(&h, "c1/io").is_some_and(|e| e.contains("no heartbeat"))
    })
    .await;
    wait("bad", || {
        qual(&h, "io/inputs").is_some_and(|q| q != Quality::Good)
    })
    .await;
    s.silence(5, false);
    wait("back", || qual(&h, "io/inputs") == Some(Quality::Good)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn rpdo_emergencies_nmt_and_sdo_actions() {
    let (s, port) = sim_bus().await;
    io_node(&s, 7);
    let points = map(&[
        (
            "out_word",
            pt(
                "rpdo",
                &[
                    ("length", Value::UInt(16)),
                    ("data_type", "u16".into()),
                    ("writable", Value::Bool(true)),
                ],
            ),
        ),
        (
            "out_byte",
            pt(
                "rpdo",
                &[
                    ("start_bit", Value::UInt(16)),
                    ("length", Value::UInt(8)),
                    ("data_type", "u8".into()),
                    ("writable", Value::Bool(true)),
                ],
            ),
        ),
        ("emcy_code", pt("emcy_code", &[])),
        ("register", pt("error_register", &[])),
        ("emcy", pt("emcy", &[])),
        ("emcy_count", pt("emcy_count", &[])),
    ]);
    let h = H::start(tree(
        &s,
        port,
        &canopen_on(true),
        map(&[("io", node(7, &[], points))]),
    ))
    .await;
    connected(&h).await;
    let tok = || Some(h.ptok(Perm::Write));
    let r = h.set("c1/io/out_word", 0x1234u64, tok()).await;
    assert_eq!(status(&r), Some(Status::Ok), "{:?}", r.err);
    let sent = s.received();
    let rpdo = sent.iter().rev().find(|f| f.key.id == 0x207).unwrap();
    assert_eq!(
        rpdo.data,
        vec![0x34, 0x12, 0x00],
        "the whole RPDO, sized from its entries"
    );
    assert_eq!(
        status(&h.set("c1/io/out_byte", 9u64, tok()).await),
        Some(Status::Ok)
    );
    wait("read back", || {
        val(&h, "io/out_byte") == Some(Value::UInt(9))
    })
    .await;
    assert_eq!(val(&h, "io/out_word"), Some(Value::UInt(0x1234)));
    // an emergency
    s.emcy(7, 0x8130, 0x11, [1, 2, 3, 4, 5]).await;
    wait("emcy", || {
        val(&h, "io/emcy_code") == Some(Value::UInt(0x8130))
    })
    .await;
    wait("count", || val(&h, "io/emcy_count") == Some(Value::UInt(1))).await;
    assert_eq!(val(&h, "io/register"), Some(Value::UInt(0x11)));
    assert!(format!("{:?}", val(&h, "io/emcy")).contains("heartbeat error"));
    let (st, v, msg) = act(&h, "c1/io", "emergencies", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let r = rows(&v.unwrap());
    assert_eq!(r.len(), 1);
    assert_eq!(field(&r[0], "code"), &Value::from("0x8130"));
    // NMT
    let (st, _, msg) = act(
        &h,
        "c1/io",
        "nmt",
        map(&[("command", "stop".into())]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    wait("stopped", || s.nmt_state(7) == Some(0x04)).await;
    let (st, _, msg) = act(
        &h,
        "c1",
        "nmt_all",
        map(&[("command", "start".into())]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    wait("started", || s.nmt_state(7) == Some(0x05)).await;
    // SDO by hand
    let (st, v, msg) = act(
        &h,
        "c1/io",
        "sdo_read",
        map(&[("index", "0x1018".into()), ("subindex", Value::UInt(1))]),
        Perm::Read,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    assert_eq!(field(&v, "unsigned"), &Value::UInt(0x1234_5678));
    let (_, v, _) = act(
        &h,
        "c1/io",
        "sdo_read",
        map(&[("index", "0x1008".into())]),
        Perm::Read,
    )
    .await;
    assert_eq!(
        field(&v.unwrap(), "text"),
        &Value::from("WYRM IO module"),
        "segmented"
    );
    let (st, _, msg) = act(
        &h,
        "c1/io",
        "sdo_write",
        map(&[("index", "0x1000".into()), ("data", "01020304".into())]),
        Perm::Config,
    )
    .await;
    assert_ne!(st, Some(Status::Ok));
    assert!(msg.contains("read only"), "{msg}");
    let (st, _, msg) = act(
        &h,
        "c1/io",
        "sdo_read",
        map(&[("index", "0x5555".into())]),
        Perm::Read,
    )
    .await;
    assert_ne!(st, Some(Status::Ok));
    assert!(msg.contains("does not exist"), "{msg}");
    // the bus's nodes and a scan
    let (st, v, msg) = act(&h, "c1", "canopen_nodes", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert!(rows(&v.unwrap())
        .iter()
        .any(|r| field(r, "node") == &Value::UInt(7)));
    let (st, v, msg) = act(
        &h,
        "c1",
        "scan_nodes",
        map(&[
            ("first", Value::UInt(5)),
            ("last", Value::UInt(8)),
            ("timeout_ms", Value::UInt(50)),
        ]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let r = rows(&v.unwrap());
    assert_eq!(r.len(), 1, "{r:?}");
    assert_eq!(field(&r[0], "vendor_id"), &Value::from("0x12345678"));
    assert_eq!(field(&r[0], "device_name"), &Value::from("WYRM IO module"));
}

#[tokio::test(flavor = "multi_thread")]
async fn without_transmit_only_listening() {
    let (s, port) = sim_bus().await;
    io_node(&s, 3);
    s.heartbeat(3, Duration::from_millis(100));
    let points = map(&[
        ("state", pt("nmt_state", &[])),
        (
            "name",
            pt(
                "sdo",
                &[
                    ("index", "0x1008".into()),
                    ("data_type", "visible_string".into()),
                ],
            ),
        ),
    ]);
    let h = H::start(tree(
        &s,
        port,
        &canopen_on(false),
        map(&[("io", node(3, &[("start_node", Value::Bool(true))], points))]),
    ))
    .await;
    connected(&h).await;
    wait("pre-operational", || {
        val(&h, "io/state") == Some(Value::UInt(4))
    })
    .await;
    let (st, _, _) = act(
        &h,
        "c1/io",
        "sdo_read",
        map(&[("index", "0x1000".into())]),
        Perm::Read,
    )
    .await;
    assert_eq!(st, Some(Status::PermissionDenied));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(s.received().is_empty(), "nothing left: {:?}", s.received());
    assert_eq!(s.nmt_state(3), Some(0x7F), "not started");
}

#[tokio::test(flavor = "multi_thread")]
async fn node_guarding_watches_a_node() {
    let (s, port) = sim_bus().await;
    io_node(&s, 4);
    let h = H::start(tree(
        &s,
        port,
        &canopen_on(true),
        map(&[(
            "io",
            node(
                4,
                &[("guard_ms", Value::UInt(100))],
                map(&[("state", pt("nmt_state", &[]))]),
            ),
        )]),
    ))
    .await;
    connected(&h).await;
    wait("answered", || val(&h, "io/state") == Some(Value::UInt(4))).await;
    assert!(s.received().iter().any(|f| f.key.id == 0x704 && f.rtr));
    s.silence(4, true);
    wait("silent", || {
        error(&h, "c1/io").is_some_and(|e| e.contains("node guarding"))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn nodes_heard_are_added() {
    let (s, port) = sim_bus().await;
    let h = H::start(tree(
        &s,
        port,
        &[
            ("canopen", Value::Bool(true)),
            ("add_nodes", Value::Bool(true)),
        ],
        map(&[]),
    ))
    .await;
    connected(&h).await;
    io_node(&s, 9);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while h.meta("c1/node_9").await.1.is_none() {
        assert!(tokio::time::Instant::now() < deadline, "node 9 not added");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

const EDS: &str = include_str!("vectors/io8.eds");

#[tokio::test(flavor = "multi_thread")]
async fn eds_and_the_nodes_own_mapping_make_points() {
    let (s, port) = sim_bus().await;
    io_node(&s, 5);
    s.heartbeat(5, Duration::from_millis(100));
    s.tpdo(
        5,
        0x185,
        Duration::from_millis(50),
        &[(0x6000, 1), (0x6401, 1)],
    );
    let h = H::start(tree(
        &s,
        port,
        &canopen_on(true),
        map(&[(
            "io",
            node(5, &[("start_node", Value::Bool(true))], map(&[])),
        )]),
    ))
    .await;
    connected(&h).await;
    let (st, v, msg) = act(
        &h,
        "c1/io",
        "import_eds",
        map(&[
            ("eds", EDS.into()),
            ("objects", "0x1008,0x2*".into()),
            ("writable", Value::Bool(true)),
            ("poll_s", Value::Float(0.2)),
        ]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    println!("{v:?}");
    wait("eds pdo", || {
        val(&h, "io/eds/tpdo1/read_input_8_bit_input_1_8") == Some(Value::UInt(0x5A))
    })
    .await;
    wait("eds pdo i16", || {
        val(&h, "io/eds/tpdo1/read_analog_input_16_bit_analog_input_1") == Some(Value::Int(-300))
    })
    .await;
    wait("eds sdo", || {
        val(&h, "io/eds/sdo/manufacturer_device_name") == Some(Value::from("WYRM IO module"))
    })
    .await;
    // the RPDO of the EDS takes writes
    assert_eq!(
        status(
            &h.set(
                "c1/io/eds/rpdo1/write_output_8_bit_output_1_8",
                3u64,
                Some(h.ptok(Perm::Write))
            )
            .await
        ),
        Some(Status::Ok)
    );
    assert!(s
        .received()
        .iter()
        .any(|f| f.key.id == 0x205 && f.data == [3]));
    // the node's own mapping, read by SDO
    let (st, v, msg) = act(&h, "c1/io", "read_pdo_mapping", map(&[]), Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    println!("{v:?}");
    wait("mapped", || {
        val(&h, "io/pdo/tpdo1/tpdo1_6401_01") == Some(Value::UInt(0xFED4))
    })
    .await;
}

fn bus_event(class: u32) -> BusError {
    BusError {
        class,
        controller: 0,
        tx_errors: 0,
        rx_errors: 0,
    }
}

fn input() -> Value {
    pt(
        "tpdo",
        &[("length", Value::UInt(8)), ("data_type", "u8".into())],
    )
}

async fn nmt(h: &H, command: &str) {
    let (st, _, msg) = act(
        h,
        "c1/io",
        "nmt",
        map(&[("command", command.into())]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
}

#[tokio::test(flavor = "multi_thread")]
async fn bus_off_fails_a_node() {
    let (s, port) = sim_bus().await;
    let points = map(&[
        ("in", input()),
        (
            "out",
            pt(
                "rpdo",
                &[
                    ("length", Value::UInt(8)),
                    ("data_type", "u8".into()),
                    ("writable", Value::Bool(true)),
                ],
            ),
        ),
        (
            "out2",
            pt(
                "rpdo",
                &[
                    ("start_bit", Value::UInt(8)),
                    ("length", Value::UInt(8)),
                    ("data_type", "u8".into()),
                    ("writable", Value::Bool(true)),
                ],
            ),
        ),
    ]);
    let h = H::start(tree(
        &s,
        port,
        &canopen_on(true),
        map(&[("io", node(5, &[("start_node", Value::Bool(true))], points))]),
    ))
    .await;
    connected(&h).await;
    io_node(&s, 5);
    s.tpdo(5, 0x185, Duration::from_millis(20), &[(0x6000, 1)]);
    wait("value", || qual(&h, "io/in") == Some(Quality::Good)).await;
    s.error(bus_event(err::BUSOFF)).await;
    wait("failed", || {
        error(&h, "c1/io").is_some_and(|e| e.contains("bus off"))
    })
    .await;
    wait("bad", || qual(&h, "io/in") == Some(Quality::Bad)).await;
    // a write refused meanwhile is not part of a later one
    let tok = || Some(h.ptok(Perm::Write));
    assert_ne!(
        status(&h.set("c1/io/out", 99u64, tok()).await),
        Some(Status::Ok)
    );
    s.error(bus_event(err::RESTARTED)).await;
    wait("back", || qual(&h, "io/in") == Some(Quality::Good)).await;
    assert_eq!(
        status(&h.set("c1/io/out2", 2u64, tok()).await),
        Some(Status::Ok)
    );
    let sent = s.received();
    let rpdo = sent.iter().rev().find(|f| f.key.id == 0x205).unwrap();
    assert_eq!(rpdo.data, vec![0, 2]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_commanded_stop_holds_until_a_start_or_a_boot_up() {
    // a node without a heartbeat, and one whose heartbeat says
    // pre-operational after the command
    for (heartbeat, command, state) in [(false, "stop", 0x04), (true, "pre_operational", 0x7F)] {
        let (s, port) = sim_bus().await;
        let points = map(&[("boots", pt("boot_count", &[]))]);
        let h = H::start(tree(
            &s,
            port,
            &canopen_on(true),
            map(&[("io", node(5, &[("start_node", Value::Bool(true))], points))]),
        ))
        .await;
        connected(&h).await;
        // the one boot-up of a node without a heartbeat: the link listens
        io_node(&s, 5);
        if heartbeat {
            s.heartbeat(5, Duration::from_millis(50));
        }
        wait("started", || s.nmt_state(5) == Some(0x05)).await;
        nmt(&h, command).await;
        wait("commanded", || s.nmt_state(5) == Some(state)).await;
        // longer than the link's wait between two starts
        tokio::time::sleep(Duration::from_millis(2600)).await;
        assert_eq!(s.nmt_state(5), Some(state), "{command} holds");
        nmt(&h, "start").await;
        wait("started by hand", || s.nmt_state(5) == Some(0x05)).await;
        nmt(&h, command).await;
        wait("commanded again", || s.nmt_state(5) == Some(state)).await;
        nmt(&h, "reset_node").await;
        wait("started after its boot-up", || s.nmt_state(5) == Some(0x05)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn values_go_on_during_a_scan() {
    let (s, port) = sim_bus().await;
    let points = map(&[
        ("in", input()),
        (
            "setpoint",
            pt(
                "sdo",
                &[
                    ("index", "0x2000".into()),
                    ("data_type", "u16".into()),
                    ("poll_s", Value::Float(0.1)),
                ],
            ),
        ),
    ]);
    let h = H::start(tree(
        &s,
        port,
        &canopen_on(true),
        map(&[("io", node(5, &[("start_node", Value::Bool(true))], points))]),
    ))
    .await;
    connected(&h).await;
    io_node(&s, 5);
    s.tpdo(5, 0x185, Duration::from_millis(20), &[(0x6000, 1)]);
    wait("value", || val(&h, "io/in") == Some(Value::UInt(0x5A))).await;
    // 20 silent nodes, 200 ms each
    let scan = act(
        &h,
        "c1",
        "scan_nodes",
        map(&[
            ("first", Value::UInt(10)),
            ("last", Value::UInt(29)),
            ("timeout_ms", Value::UInt(200)),
        ]),
        Perm::Config,
    );
    let watch = async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        s.set_object(5, 0x6000, 1, vec![0x33]);
        s.set_object(5, 0x2000, 0, vec![7, 0]);
        let from = tokio::time::Instant::now();
        wait("new values", || {
            val(&h, "io/in") == Some(Value::UInt(0x33))
                && val(&h, "io/setpoint") == Some(Value::UInt(7))
        })
        .await;
        from.elapsed()
    };
    let ((st, v, msg), took) = tokio::join!(scan, watch);
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert!(rows(&v.unwrap()).is_empty());
    assert!(took < Duration::from_secs(2), "{took:?}");
}
