//! The `dlms` driver against its simulator over real TCP on loopback,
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
use wyrm_core::meta::TextOrCode;
use wyrm_core::{Perm, Quality, Status, Value};
use wyrm_link_dlms::axdr::Data;
use wyrm_link_dlms::obis::Obis;
use wyrm_link_dlms::session::Framing;
use wyrm_link_dlms::sim::{self, Meter, Sim};
use wyrm_link_dlms::Dlms;
use wyrm_link_sdk::driver::Tree;
use wyrm_link_sdk::TestHarness;

type H = TestHarness<Dlms>;

const VOLTAGE: &str = "1.0.32.7.0.255";
const CURRENT: &str = "1.0.31.7.0.255";
const ENERGY: &str = "1.0.1.8.0.255";
const TARIFF: &str = "0.0.96.14.0.255";
const SERIAL: &str = "0.0.96.1.0.255";

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

fn obis(text: &str) -> Obis {
    Obis::parse(text).unwrap()
}

/// A point on `obis` of class `class_id`, polled every 200 ms.
fn pt(obis: &str, class_id: u64, extra: &[(&str, Value)]) -> Value {
    let mut kv = vec![
        ("obis", Value::from(obis)),
        ("class_id", Value::UInt(class_id)),
        ("poll_s", Value::Float(0.2)),
    ];
    kv.extend_from_slice(extra);
    map(&kv)
}

/// The usual points of the tests.
fn points() -> Value {
    map(&[
        ("voltage", pt(VOLTAGE, 3, &[("unit", "V".into())])),
        ("current", pt(CURRENT, 3, &[])),
        ("energy", pt(ENERGY, 3, &[])),
        ("serial", pt(SERIAL, 1, &[])),
        ("tariff", pt(TARIFF, 1, &[("writable", Value::Bool(true))])),
        ("missing", pt("1.0.99.99.0.255", 3, &[])),
    ])
}

/// `c1/d1`: a TCP connection to `sim`, `dev` over the device's defaults.
fn tree(sim: &Sim, framing: &str, dev: &[(&str, Value)], points: Value) -> Tree {
    let mut d: Vec<(&str, Value)> = vec![("ping_s", Value::Float(0.5)), ("points", points)];
    d.extend_from_slice(dev);
    Tree(map(&[(
        "connections",
        map(&[(
            "c1",
            map(&[
                ("kind", "tcp_connection".into()),
                ("host", "127.0.0.1".into()),
                ("port", Value::UInt(sim.addr().port().into())),
                ("framing", framing.into()),
                ("timeout_ms", Value::UInt(400)),
                ("devices", map(&[("d1", map(&d))])),
            ]),
        )]),
    )]))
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
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while !f() {
        assert!(tokio::time::Instant::now() < deadline, "timeout: {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn val(h: &H, p: &str) -> Option<Value> {
    h.ctx().last(&format!("c1/d1/{p}")).map(|s| s.v)
}

fn qual(h: &H, p: &str) -> Option<Quality> {
    h.ctx().last(&format!("c1/d1/{p}")).map(|s| s.q)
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

fn array(v: &Value) -> &[Value] {
    match v {
        Value::Array(a) => a,
        other => panic!("not an array: {other:?}"),
    }
}

async fn start(meter: Meter, framing: Framing) -> Sim {
    sim::spawn("127.0.0.1:0", framing, meter).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn values_with_scaler_and_unit_in_lists_and_a_write() {
    let sim = start(Meter::standard(), Framing::Wrapper).await;
    let h = H::start(tree(&sim, "wrapper", &[], points())).await;
    wait("voltage", || {
        val(&h, "voltage") == Some(Value::Float(230.1))
    })
    .await;
    assert_eq!(val(&h, "current"), Some(Value::Float(5.12)));
    assert_eq!(val(&h, "energy"), Some(Value::UInt(1_234_567)));
    assert_eq!(val(&h, "serial"), Some(Value::from("12345678")));
    assert_eq!(val(&h, "tariff"), Some(Value::UInt(1)));
    assert_eq!(qual(&h, "voltage"), Some(Quality::Good));
    // an object the meter does not have fails its point only
    wait("missing bad", || qual(&h, "missing") == Some(Quality::Bad)).await;
    assert_eq!(state(&h, "c1/d1").as_deref(), Some("connected"));
    let (_, m) = h.meta("c1/d1/voltage").await;
    assert_eq!(m.unwrap().unit, Some(TextOrCode::Text("V".into())));
    // the points and their scalers go in lists, one association
    {
        let m = sim.meter();
        assert!(m.list_requests >= 2, "{}", m.list_requests);
        assert_eq!(m.associations, 1);
    }
    // a write: the type of the value read, then read back
    let a = h.set("c1/d1/tariff", 2u64, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&a), Some(Status::Ok), "{:?}", a.err);
    assert_eq!(sim.meter().value(obis(TARIFF), 2), Some(&Data::Unsigned(2)));
    wait("read back", || val(&h, "tariff") == Some(Value::UInt(2))).await;
    // a point that is not writable
    let a = h.set("c1/d1/voltage", 1.0, Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&a), Some(Status::NotSupported));
    // a new value of the meter
    sim.meter().set(obis(VOLTAGE), 2, Data::LongUnsigned(2299));
    wait("new voltage", || {
        val(&h, "voltage") == Some(Value::Float(229.9))
    })
    .await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_meter_that_refuses_lists_is_asked_one_by_one() {
    let mut meter = Meter::standard();
    meter.refuse_lists = true;
    let sim = start(meter, Framing::Wrapper).await;
    let h = H::start(tree(&sim, "wrapper", &[], points())).await;
    wait("voltage", || {
        val(&h, "voltage") == Some(Value::Float(230.1))
    })
    .await;
    wait("energy again", || {
        sim.meter().requests > 30 && qual(&h, "energy") == Some(Quality::Good)
    })
    .await;
    assert_eq!(sim.meter().list_requests, 1, "asked once, then one by one");
    h.stop().await;

    // a meter that does not offer lists is never asked for one
    let mut meter = Meter::standard();
    meter.lists = false;
    let sim = start(meter, Framing::Wrapper).await;
    let h = H::start(tree(&sim, "wrapper", &[], points())).await;
    wait("voltage", || {
        val(&h, "voltage") == Some(Value::Float(230.1))
    })
    .await;
    assert_eq!(sim.meter().list_requests, 0);
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_register_book_over_hdlc_in_blocks_and_segments() {
    let mut meter = Meter::standard();
    meter.max_pdu = 256;
    let sim = start(meter, Framing::Hdlc).await;
    let h = H::start(tree(&sim, "hdlc", &[], map(&[]))).await;
    wait("device", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    let (st, v, msg) = act(&h, "c1/d1", "read_register_book", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    let rows = array(field(&v, "rows"));
    assert_eq!(rows.len(), sim.meter().objects.len());
    let voltage = rows
        .iter()
        .find(|r| field(r, "id") == &Value::from(VOLTAGE))
        .unwrap();
    assert_eq!(field(voltage, "value"), &Value::Float(230.1));
    assert_eq!(field(voltage, "unit"), &Value::from("V"));
    assert_eq!(
        field(voltage, "address"),
        &Value::from("3/1.0.32.7.0.255/2")
    );
    assert_eq!(field(voltage, "point"), &Value::Bool(true));
    let tariff = rows
        .iter()
        .find(|r| field(r, "id") == &Value::from(TARIFF))
        .unwrap();
    assert_eq!(field(tariff, "access"), &Value::from("rw"));
    // the object list did not fit in one PDU
    assert!(sim.meter().next_requests > 0);
    // a kept book is answered without asking the meter again
    let before = sim.meter().requests;
    let (st, _, msg) = act(&h, "c1/d1", "read_register_book", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert!(sim.meter().requests <= before + 2, "only pings in between");
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_book_makes_points_and_a_merge_adds_only_new_ones() {
    let sim = start(Meter::standard(), Framing::Wrapper).await;
    let h = H::start(tree(&sim, "wrapper", &[], map(&[]))).await;
    wait("device", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    let pick = |select: &str| map(&[("select", select.into()), ("poll_s", Value::Float(0.2))]);
    let (st, v, msg) = act(
        &h,
        "c1/d1",
        "create_from_book",
        pick("1.0.1.8.*, 1.0.32.7.0.255"),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    assert_eq!(field(&v, "name"), &Value::from("book"));
    assert_eq!(field(&v, "selected"), &Value::UInt(4));
    let voltage = format!("book/{VOLTAGE}");
    wait("voltage polled", || {
        val(&h, &voltage) == Some(Value::Float(230.1))
    })
    .await;
    let (_, m) = h.meta(&format!("c1/d1/{voltage}")).await;
    assert_eq!(m.unwrap().unit, Some(TextOrCode::Text("V".into())));
    assert_eq!(
        val(&h, &format!("book/{ENERGY}")),
        Some(Value::UInt(1_234_567))
    );
    // a merge of everything keeps the points that are there
    let (st, v, msg) = act(&h, "c1/d1", "create_from_book", pick("*"), Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    let skipped = array(field(&v, "skipped"));
    assert_eq!(skipped.len(), 4, "{skipped:?}");
    assert!(skipped.contains(&Value::from(VOLTAGE)));
    let created = array(field(&v, "created"));
    assert!(created.contains(&Value::from(format!("c1/d1/book/{CURRENT}"))));
    assert!(!created.contains(&Value::from(format!("c1/d1/book/{VOLTAGE}"))));
    wait("current polled", || {
        val(&h, &format!("book/{CURRENT}")) == Some(Value::Float(5.12))
    })
    .await;
    // the profile and the association are not points
    assert!(h
        .meta(&format!("c1/d1/book/{}", sim::PROFILE))
        .await
        .1
        .is_none());
    // a selection that picks nothing changes nothing
    let (st, _, msg) = act(&h, "c1/d1", "create_from_book", pick("9.9.*"), Perm::Config).await;
    assert_eq!(st, Some(Status::InvalidParameter), "{msg}");
    // config only
    let (st, _, _) = act(&h, "c1/d1", "create_from_book", pick("*"), Perm::Write).await;
    assert_eq!(st, Some(Status::PermissionDenied));
    h.stop().await;
}

fn test_passwords() -> (String, String) {
    let password = wyrm_core::hex::encode_upper(wyrm_core::rand::bytes::<4>().unwrap());
    let wrong = format!("X{}", password.get(1..).unwrap());
    (password, wrong)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_password_fails_the_device() {
    let (password, wrong) = test_passwords();
    let sim = start(Meter::standard().with_password(&password), Framing::Wrapper).await;
    let dev = [
        ("auth", Value::from("low")),
        ("password", Value::from(wrong.as_str())),
    ];
    let h = H::start(tree(&sim, "wrapper", &dev, points())).await;
    wait("device failed", || {
        state(&h, "c1/d1").as_deref() == Some("failed")
    })
    .await;
    let error = h.ctx().last("c1/d1/error").map(|s| s.v);
    let Some(Value::Str(error)) = error else {
        panic!("no error: {error:?}")
    };
    assert!(error.contains("authentication-failure"), "{error}");
    assert!(sim.meter().refused > 0);
    assert_eq!(val(&h, "voltage"), None);
    h.stop().await;

    // the right one
    let dev = [
        ("auth", Value::from("low")),
        ("password", Value::from(password.as_str())),
    ];
    let h = H::start(tree(&sim, "wrapper", &dev, points())).await;
    wait("voltage", || {
        val(&h, "voltage") == Some(Value::Float(230.1))
    })
    .await;
    h.stop().await;
}

#[tokio::test]
async fn changing_credentials_reopens_the_association() {
    use wyrm_link_dlms::acse::Auth;
    use wyrm_link_dlms::session::{Key, Login, Session};

    let (password, wrong) = test_passwords();
    let sim = start(Meter::standard().with_password(&password), Framing::Wrapper).await;
    let stream = tokio::net::TcpStream::connect(sim.addr()).await.unwrap();
    let mut session = Session::new(Box::new(stream), Framing::Wrapper, Duration::from_secs(2));
    let login = Login {
        key: Key {
            client: 16,
            server: 1,
            physical: 0,
        },
        auth: Auth::low(password.into_bytes()),
        max_pdu: 1024,
    };
    session.associate(&login).await.unwrap();
    let wrong = Login {
        auth: Auth::low(wrong.into_bytes()),
        ..login.clone()
    };
    let err = session.associate(&wrong).await.unwrap_err();
    assert!(err.to_string().contains("authentication-failure"), "{err}");
    session.associate(&login).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn object_clock_and_profile_actions() {
    let sim = start(Meter::standard(), Framing::Hdlc).await;
    let h = H::start(tree(&sim, "hdlc", &[], map(&[]))).await;
    wait("device", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    let object = |o: &str, class: u64, attr: u64| {
        vec![
            ("obis", Value::from(o)),
            ("class_id", Value::UInt(class)),
            ("attribute", Value::UInt(attr)),
        ]
    };
    // read_object: a value, an element of a structure
    let (st, v, msg) = act(
        &h,
        "c1/d1",
        "read_object",
        map(&object(SERIAL, 1, 2)),
        Perm::Read,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert_eq!(field(&v.unwrap(), "value"), &Value::from("12345678"));
    let mut a = object(VOLTAGE, 3, 3);
    a.push(("element", "0".into()));
    let (st, v, msg) = act(&h, "c1/d1", "read_object", map(&a), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    assert_eq!(field(&v, "value"), &Value::Int(-1));
    assert_eq!(field(&v, "type"), &Value::from("integer"));
    let (st, _, msg) = act(
        &h,
        "c1/d1",
        "read_object",
        map(&object("1.2.3.4.5.6", 3, 2)),
        Perm::Read,
    )
    .await;
    assert_eq!(st, Some(Status::NotFound), "{msg}");
    assert!(msg.contains("object-undefined"), "{msg}");
    // write_object: config, with the type of what is there
    let mut a = object(TARIFF, 1, 2);
    a.push(("value", Value::UInt(3)));
    let (st, _, _) = act(&h, "c1/d1", "write_object", map(&a), Perm::Write).await;
    assert_eq!(st, Some(Status::PermissionDenied));
    let (st, _, msg) = act(&h, "c1/d1", "write_object", map(&a), Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert_eq!(sim.meter().value(obis(TARIFF), 2), Some(&Data::Unsigned(3)));
    // a read-only attribute
    let mut a = object(VOLTAGE, 3, 2);
    a.push(("value", Value::UInt(3)));
    let (st, _, msg) = act(&h, "c1/d1", "write_object", map(&a), Perm::Config).await;
    assert_eq!(st, Some(Status::NotSupported), "{msg}");
    assert!(msg.contains("read-write-denied"), "{msg}");
    // invoke_method: remote disconnect
    let a = map(&[
        ("obis", "0.0.96.3.10.255".into()),
        ("class_id", Value::UInt(70)),
        ("method", Value::UInt(1)),
        ("args", Value::Int(0)),
    ]);
    let (st, _, msg) = act(&h, "c1/d1", "invoke_method", a, Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert_eq!(
        sim.meter().value(obis("0.0.96.3.10.255"), 2),
        Some(&Data::Bool(false))
    );
    // the clock: one hour off, then set
    sim.meter().clock_offset = 3600;
    let (st, v, msg) = act(&h, "c1/d1", "read_clock", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    assert_eq!(
        field(&v, "deviation"),
        &Value::Int(i64::from(sim::DEVIATION))
    );
    assert!(matches!(field(&v, "time"), Value::Str(t) if t.ends_with('Z')));
    let (st, _, _) = act(&h, "c1/d1", "set_clock", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::PermissionDenied));
    let (st, _, msg) = act(&h, "c1/d1", "set_clock", map(&[]), Perm::Write).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert!(
        sim.meter().clock_offset.abs() <= 2,
        "{}",
        sim.meter().clock_offset
    );
    // the load profile: a range in UTC, and in the meter's wall time
    let a = map(&[
        ("obis", Value::from(sim::PROFILE.to_string())),
        ("from", "2026-12-01T01:00:00Z".into()),
        ("to", "2026-12-01T02:00:00Z".into()),
    ]);
    let (st, v, msg) = act(&h, "c1/d1", "read_profile", a, Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    assert_eq!(
        array(field(&v, "columns")),
        &[Value::from("0.0.1.0.0.255"), Value::from(ENERGY)]
    );
    let rows = array(field(&v, "rows"));
    assert_eq!(rows.len(), 5);
    assert_eq!(
        field(&rows[0], "0.0.1.0.0.255"),
        &Value::from("2026-12-01T01:00:00Z")
    );
    assert_eq!(field(&rows[0], ENERGY), &Value::UInt(1_001_000));
    assert_eq!(field(&v, "truncated"), &Value::Bool(false));
    // the whole buffer is longer than a PDU; at most max_rows of it
    let a = map(&[
        ("obis", Value::from(sim::PROFILE.to_string())),
        ("max_rows", Value::UInt(10)),
    ]);
    let (st, v, msg) = act(&h, "c1/d1", "read_profile", a, Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    assert_eq!(array(field(&v, "rows")).len(), 10);
    assert_eq!(field(&v, "truncated"), &Value::Bool(true));
    let (st, _, msg) = act(
        &h,
        "c1/d1",
        "read_profile",
        map(&[
            ("obis", "1.0.99.1.0.255".into()),
            ("from", "yesterday".into()),
        ]),
        Perm::Read,
    )
    .await;
    assert_eq!(st, Some(Status::InvalidParameter), "{msg}");
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_silent_meter_goes_stale_then_bad() {
    let sim = start(Meter::standard(), Framing::Wrapper).await;
    let h = H::start(tree(&sim, "wrapper", &[], points())).await;
    wait("voltage", || qual(&h, "voltage") == Some(Quality::Good)).await;
    sim.meter().silent = true;
    let mut seen_uncertain = false;
    wait("uncertain/stale then bad/comm_fail", || {
        let q = qual(&h, "voltage");
        seen_uncertain |= q == Some(Quality::Uncertain);
        q == Some(Quality::Bad)
    })
    .await;
    assert!(seen_uncertain, "stale before bad");
    sim.meter().silent = false;
    wait("good again", || qual(&h, "voltage") == Some(Quality::Good)).await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_connection_fails_and_stops_its_meters() {
    let mut sim = start(Meter::standard(), Framing::Wrapper).await;
    let h = H::start(tree(&sim, "wrapper", &[], points())).await;
    wait("voltage", || qual(&h, "voltage") == Some(Quality::Good)).await;
    sim.stop();
    wait("failed, stopped by parent", || {
        state(&h, "c1").as_deref() == Some("failed")
            && state(&h, "c1/d1").as_deref() == Some("stopped_by_parent")
    })
    .await;
    wait("bad", || qual(&h, "voltage") == Some(Quality::Bad)).await;
    h.stop().await;
}

/// A port on loopback that was free a moment ago.
async fn free_port() -> u16 {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    l.local_addr().unwrap().port()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_meter_that_dials_in_becomes_a_device() {
    let port = free_port().await;
    let h = H::start(Tree(map(&[(
        "connections",
        map(&[(
            "c1",
            map(&[
                ("kind", "tcp_listener".into()),
                ("listen_host", "127.0.0.1".into()),
                ("listen_port", Value::UInt(port.into())),
                ("timeout_ms", Value::UInt(1000)),
            ]),
        )]),
    )])))
    .await;
    wait("listening", || {
        state(&h, "c1").as_deref() == Some("connected")
    })
    .await;
    let target = SocketAddr::from(([127, 0, 0, 1], port));
    let _meter = sim::dial(target, Framing::Wrapper, Meter::standard())
        .await
        .unwrap();
    let name = "c1/meter_wyr0012345678";
    wait("meter added", || {
        state(&h, name).as_deref() == Some("connected")
    })
    .await;
    let (_, m) = h.meta(name).await;
    assert!(m.is_some());
    // the device works like any other
    let (st, v, msg) = act(&h, name, "read_clock", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert!(matches!(field(&v.unwrap(), "time"), Value::Str(_)));
    let (st, v, msg) = act(&h, "c1", "sessions", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let rows = array(field(&v.unwrap(), "rows")).to_vec();
    assert_eq!(rows.len(), 1);
    assert_eq!(field(&rows[0], "identity"), &Value::from(sim::LDN));
    h.stop().await;
}

/// Fresh keys for one test (EK, AK) and their hex text.
fn test_keys() -> ([u8; 16], [u8; 16], String, String) {
    let ek = wyrm_core::rand::bytes::<16>().unwrap();
    let ak = wyrm_core::rand::bytes::<16>().unwrap();
    let (ek_hex, ak_hex) = (
        wyrm_core::hex::encode_upper(ek),
        wyrm_core::hex::encode_upper(ak),
    );
    (ek, ak, ek_hex, ak_hex)
}

/// A meter's params for `hls_gmac` with these keys (management client 1).
fn hls_dev(ek: &str, ak: &str) -> Vec<(&'static str, Value)> {
    vec![
        ("auth", Value::from("hls_gmac")),
        ("client_address", Value::UInt(1)),
        ("block_key", Value::from(ek)),
        ("auth_key", Value::from(ak)),
    ]
}

#[tokio::test(flavor = "multi_thread")]
async fn hls_gmac_reads_and_writes_ciphered_over_wrapper_and_hdlc() {
    for (framing, name) in [(Framing::Wrapper, "wrapper"), (Framing::Hdlc, "hdlc")] {
        let (ek, ak, ek_hex, ak_hex) = test_keys();
        let sim = start(Meter::standard().with_hls(ek, ak), framing).await;
        let dir = std::env::temp_dir().join(format!("wyrm-dlms-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let kept = dir.clone();
        let tree = tree(&sim, name, &hls_dev(&ek_hex, &ak_hex), points());
        let h = H::start_with(tree, move |c| c.data_dir = Some(kept)).await;
        wait("voltage", || {
            val(&h, "voltage") == Some(Value::Float(230.1))
        })
        .await;
        // the link told the driver its directory: the counters are there
        let text = std::fs::read_to_string(dir.join("dlms.counters")).unwrap();
        assert!(!text.to_uppercase().contains(&ek_hex), "no key in it");
        assert_eq!(val(&h, "serial"), Some(Value::from("12345678")), "{name}");
        assert_eq!(val(&h, "energy"), Some(Value::UInt(1_234_567)), "{name}");
        // a ciphered write, read back
        let a = h.set("c1/d1/tariff", 3u64, Some(h.ptok(Perm::Write))).await;
        assert_eq!(status(&a), Some(Status::Ok), "{name}: {:?}", a.err);
        assert_eq!(sim.meter().value(obis(TARIFF), 2), Some(&Data::Unsigned(3)));
        wait("read back", || val(&h, "tariff") == Some(Value::UInt(3))).await;
        {
            let m = sim.meter();
            // pass 3 passed, the counter was read and grew with each request
            assert!(m.authenticated >= 1, "{name}");
            assert!(m.client_ic > 3, "{name}: {}", m.client_ic);
            assert_eq!(m.refused, 0, "{name}");
        }
        // the register book (a long answer in blocks) over the cipher
        let (st, v, msg) = act(&h, "c1/d1", "read_register_book", map(&[]), Perm::Read).await;
        assert_eq!(st, Some(Status::Ok), "{name}: {msg}");
        assert!(array(field(&v.unwrap(), "rows")).len() > 10, "{name}");
        h.stop().await;
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn hls_gmac_with_wrong_keys_fails_the_device() {
    let (ek, ak, ek_hex, _) = test_keys();
    let (_, _, _, other) = test_keys();
    let sim = start(Meter::standard().with_hls(ek, ak), Framing::Wrapper).await;
    let h = H::start(tree(&sim, "wrapper", &hls_dev(&ek_hex, &other), points())).await;
    wait("device failed", || {
        state(&h, "c1/d1").as_deref() == Some("failed")
    })
    .await;
    let Some(Value::Str(error)) = h.ctx().last("c1/d1/error").map(|s| s.v) else {
        panic!("no error")
    };
    assert!(error.contains("authentication-failure"), "{error}");
    assert_eq!(val(&h, "voltage"), None);
    assert_eq!(sim.meter().authenticated, 0);
    h.stop().await;

    // a meter whose answer to our challenge does not match is not trusted
    let (ek, ak, ek_hex, ak_hex) = test_keys();
    let mut meter = Meter::standard().with_hls(ek, ak);
    meter.forge_hls_answer = true;
    let forger = start(meter, Framing::Wrapper).await;
    let h = H::start(tree(
        &forger,
        "wrapper",
        &hls_dev(&ek_hex, &ak_hex),
        points(),
    ))
    .await;
    wait("device failed", || {
        state(&h, "c1/d1").as_deref() == Some("failed")
    })
    .await;
    let Some(Value::Str(error)) = h.ctx().last("c1/d1/error").map(|s| s.v) else {
        panic!("no error")
    };
    assert!(error.contains("does not match"), "{error}");
    assert_eq!(val(&h, "voltage"), None);
    h.stop().await;

    // keys that are not 32 hex digits are refused at add
    let bad = hls_dev("00112233", &other);
    let tree = tree(&sim, "wrapper", &bad, points());
    let h = H::start(tree).await;
    wait("device failed", || {
        state(&h, "c1/d1").as_deref() == Some("failed")
    })
    .await;
    let Some(Value::Str(error)) = h.ctx().last("c1/d1/error").map(|s| s.v) else {
        panic!("no error")
    };
    assert!(error.contains("block_key"), "{error}");
    h.stop().await;
}

#[tokio::test]
async fn hls_gmac_counters_and_security_policies() {
    use std::sync::Arc;
    use wyrm_link_dlms::acse::{Auth, Counter, Hls};
    use wyrm_link_dlms::cipher::{Keys, Protection};
    use wyrm_link_dlms::session::{Key, Login, Session};

    let (ek, ak, _, _) = test_keys();
    let sim = start(Meter::standard().with_hls(ek, ak), Framing::Wrapper).await;
    let login = |protection, counter| Login {
        key: Key {
            client: 1,
            server: 1,
            physical: 0,
        },
        auth: Auth::HlsGmac(Arc::new(Hls {
            keys: Keys::new(ek, ak),
            title: [0x57, 0x59, 0x52, 0x4D, 0, 0, 0, 1],
            protection,
            counter,
        })),
        max_pdu: 1024,
    };
    let clock =
        wyrm_link_dlms::xdlms::AttrRef::new(wyrm_link_dlms::obis::ClassId::CLOCK, Obis::CLOCK, 2);
    let read = Counter::Read(sim::INVOCATION_COUNTER);
    for protection in [
        Protection::AuthenticatedEncrypted,
        Protection::Authenticated,
        Protection::Encrypted,
    ] {
        let stream = tokio::net::TcpStream::connect(sim.addr()).await.unwrap();
        let mut s = Session::new(Box::new(stream), Framing::Wrapper, Duration::from_secs(2));
        let l = login(protection, read.clone());
        let r = s.get(&l, &clock, None).await.unwrap();
        assert!(r.is_ok(), "{protection:?}: {r:?}");
    }
    let before = sim.meter().client_ic;
    assert!(before >= 6, "{before}");

    // A counter kept by the link follows the clock and goes on from one
    // stream to the next: it never starts again, so the meter (which
    // takes no counter twice) takes every stream.
    let floor = wyrm_link_dlms::cipher::kept_counter(wyrm_core::clock::now_s()).unwrap();
    assert!(floor > before, "{floor}");
    let mut last = before;
    for stream in 0..3 {
        let io = tokio::net::TcpStream::connect(sim.addr()).await.unwrap();
        let mut s = Session::new(Box::new(io), Framing::Wrapper, Duration::from_secs(2));
        let l = login(Protection::AuthenticatedEncrypted, Counter::Kept);
        let r = s.get(&l, &clock, None).await.unwrap();
        assert!(r.is_ok(), "stream {stream}: {r:?}");
        let now = sim.meter().client_ic;
        // the initiate, the pass 3 action and the Get, each above the last
        assert!(now >= last + 3 && now >= floor, "stream {stream}: {now}");
        last = now;
    }
    assert_eq!(sim.meter().refused, 0);
    let before = last;

    // the public client of an HLS meter reads the counter, nothing else
    let public = Login {
        key: Key {
            client: 16,
            server: 1,
            physical: 0,
        },
        auth: Auth::None,
        max_pdu: 1024,
    };
    let stream = tokio::net::TcpStream::connect(sim.addr()).await.unwrap();
    let mut s = Session::new(Box::new(stream), Framing::Wrapper, Duration::from_secs(2));
    assert!(s.get(&public, &clock, None).await.unwrap().is_err());
    let counter = wyrm_link_dlms::xdlms::AttrRef::new(
        wyrm_link_dlms::obis::ClassId::DATA,
        sim::INVOCATION_COUNTER,
        2,
    );
    assert_eq!(
        s.get(&public, &counter, None).await.unwrap(),
        Ok(Data::DoubleLongUnsigned(before))
    );

    // a meter whose counter is above the clock's refuses a kept counter
    // (an old one), and one at the end of the range has no counter left
    sim.meter().client_ic = u32::MAX - 1;
    let stream = tokio::net::TcpStream::connect(sim.addr()).await.unwrap();
    let mut s = Session::new(Box::new(stream), Framing::Wrapper, Duration::from_secs(2));
    let err = s
        .associate(&login(Protection::AuthenticatedEncrypted, Counter::Kept))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("authentication-failure"), "{err}");
    let err = s
        .associate(&login(Protection::AuthenticatedEncrypted, read.clone()))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("takes at most"), "{err}");
    assert_eq!(sim.meter().client_ic, u32::MAX - 1);
    // the refusal used nothing: the counter the meter has goes on
    sim.meter().client_ic = before;
    let l = login(Protection::AuthenticatedEncrypted, read);
    assert!(s.get(&l, &clock, None).await.unwrap().is_ok());
    assert!(sim.meter().client_ic < before + 100);
}

/// What is not the meter's answer is refused by the client, whatever the
/// simulator's own checks: a replayed counter, a plain answer, another
/// protection, a changed tag, and a challenge that is the client's own.
#[tokio::test]
async fn hls_gmac_refuses_an_answer_that_is_not_the_meters() {
    use std::sync::Arc;
    use wyrm_link_dlms::acse::{Auth, Counter, Hls};
    use wyrm_link_dlms::cipher::{Keys, Protection};
    use wyrm_link_dlms::session::{Key, Login, Session};
    use wyrm_link_dlms::sim::HlsFault;

    let (ek, ak, _, _) = test_keys();
    let sim = start(Meter::standard().with_hls(ek, ak), Framing::Wrapper).await;
    let login = |protection| Login {
        key: Key {
            client: 1,
            server: 1,
            physical: 0,
        },
        auth: Auth::HlsGmac(Arc::new(Hls {
            keys: Keys::new(ek, ak),
            title: [0x57, 0x59, 0x52, 0x4D, 0, 0, 0, 1],
            protection,
            counter: Counter::Read(sim::INVOCATION_COUNTER),
        })),
        max_pdu: 1024,
    };
    let clock =
        wyrm_link_dlms::xdlms::AttrRef::new(wyrm_link_dlms::obis::ClassId::CLOCK, Obis::CLOCK, 2);
    let cases = [
        (
            HlsFault::OldCounter,
            Protection::AuthenticatedEncrypted,
            "not above",
        ),
        (HlsFault::OldCounter, Protection::Encrypted, "not above"),
        (
            HlsFault::Plain,
            Protection::AuthenticatedEncrypted,
            "on a ciphered association",
        ),
        (
            HlsFault::OtherProtection,
            Protection::AuthenticatedEncrypted,
            "was agreed",
        ),
        (
            HlsFault::OtherProtection,
            Protection::Authenticated,
            "was agreed",
        ),
        (
            HlsFault::BadTag,
            Protection::AuthenticatedEncrypted,
            "tag does not match",
        ),
        (
            HlsFault::BadTag,
            Protection::Authenticated,
            "tag does not match",
        ),
    ];
    for (fault, protection, want) in cases {
        let stream = tokio::net::TcpStream::connect(sim.addr()).await.unwrap();
        let mut s = Session::new(Box::new(stream), Framing::Wrapper, Duration::from_secs(2));
        let l = login(protection);
        let r = s.get(&l, &clock, None).await.unwrap();
        assert!(r.is_ok(), "{fault:?} {protection:?}: {r:?}");
        sim.meter().hls_fault = Some(fault);
        let err = s.get(&l, &clock, None).await.unwrap_err();
        assert!(
            err.to_string().contains(want),
            "{fault:?} {protection:?}: {err}"
        );
        // the association is gone; the next request opens a new one
        sim.meter().hls_fault = None;
        let r = s.get(&l, &clock, None).await.unwrap();
        assert!(r.is_ok(), "{fault:?} {protection:?} after: {r:?}");
    }

    // the faults also at the association: the InitiateResponse is checked
    // like every answer, and a challenge that is our own is not answered
    for (fault, want) in [
        (HlsFault::OtherProtection, "was agreed"),
        (HlsFault::BadTag, "tag does not match"),
        (HlsFault::EchoChallenge, "challenge back"),
        (HlsFault::OldAnswerCounter, "not above"),
    ] {
        sim.meter().hls_fault = Some(fault);
        let passed = sim.meter().authenticated;
        let stream = tokio::net::TcpStream::connect(sim.addr()).await.unwrap();
        let mut s = Session::new(Box::new(stream), Framing::Wrapper, Duration::from_secs(2));
        let err = s
            .associate(&login(Protection::AuthenticatedEncrypted))
            .await
            .unwrap_err();
        assert!(err.to_string().contains(want), "{fault:?}: {err}");
        // the meter took the client's answer before the client refused its own
        let took = u64::from(fault == HlsFault::OldAnswerCounter);
        assert_eq!(sim.meter().authenticated, passed + took, "{fault:?}");
    }
}

/// An HLS login of the management client (1) with these keys.
fn hls_login(
    ek: [u8; 16],
    ak: [u8; 16],
    protection: wyrm_link_dlms::cipher::Protection,
) -> wyrm_link_dlms::session::Login {
    use wyrm_link_dlms::acse::{Auth, Counter, Hls};
    use wyrm_link_dlms::session::{Key, Login};
    Login {
        key: Key {
            client: 1,
            server: 1,
            physical: 0,
        },
        auth: Auth::HlsGmac(std::sync::Arc::new(Hls {
            keys: wyrm_link_dlms::cipher::Keys::new(ek, ak),
            title: [0x57, 0x59, 0x52, 0x4D, 0, 0, 0, 1],
            protection,
            counter: Counter::Read(sim::INVOCATION_COUNTER),
        })),
        max_pdu: 1024,
    }
}

/// The public client (16) of the management logical device.
fn public_login() -> wyrm_link_dlms::session::Login {
    wyrm_link_dlms::session::Login {
        key: wyrm_link_dlms::session::Key {
            client: 16,
            server: 1,
            physical: 0,
        },
        auth: wyrm_link_dlms::acse::Auth::None,
        max_pdu: 1024,
    }
}

async fn session(sim: &Sim, framing: Framing) -> wyrm_link_dlms::session::Session {
    let stream = tokio::net::TcpStream::connect(sim.addr()).await.unwrap();
    wyrm_link_dlms::session::Session::new(Box::new(stream), framing, Duration::from_secs(2))
}

fn clock_attr() -> wyrm_link_dlms::xdlms::AttrRef {
    wyrm_link_dlms::xdlms::AttrRef::new(wyrm_link_dlms::obis::ClassId::CLOCK, Obis::CLOCK, 2)
}

/// The release of a ciphered association is protected (its RLRQ carries
/// the ciphered InitiateRequest): a meter that takes no other release
/// takes it, over the wrapper and, before the DISC, over HDLC. The RLRE
/// is checked like every answer. A plain association is released as it
/// was.
#[tokio::test]
async fn a_ciphered_association_is_released_with_a_protected_rlrq() {
    use wyrm_link_dlms::cipher::Protection;
    use wyrm_link_dlms::sim::HlsFault;

    for framing in [Framing::Wrapper, Framing::Hdlc] {
        for protection in [
            Protection::AuthenticatedEncrypted,
            Protection::Authenticated,
            Protection::Encrypted,
        ] {
            let (ek, ak, _, _) = test_keys();
            let mut meter = Meter::standard().with_hls(ek, ak);
            meter.strict_release = true;
            let sim = start(meter, framing).await;
            let mut s = session(&sim, framing).await;
            let l = hls_login(ek, ak, protection);
            let what = format!("{framing:?} {protection:?}");
            for round in 1..=2u64 {
                assert!(s.get(&l, &clock_attr(), None).await.unwrap().is_ok());
                let disconnects = sim.meter().disconnects;
                s.release(&l.key).await.unwrap();
                assert!(!s.associated(&l.key), "{what}");
                let m = sim.meter();
                assert_eq!(m.protected_releases, round, "{what}");
                assert_eq!(m.releases_refused, 0, "{what}");
                // the ciphered one and, over the wrapper, the public
                // client's (over HDLC that one ends with its link)
                let by_rlrq = 1 + u64::from(framing == Framing::Wrapper);
                assert_eq!(m.releases, by_rlrq * round, "{what}");
                // nothing was left open for the next AARQ to find
                assert_eq!(m.reassociations, 0, "{what}");
                if framing == Framing::Hdlc {
                    assert_eq!(m.disconnects, disconnects + 1, "{what}");
                }
            }
            // a second release has nothing to release
            s.release(&l.key).await.unwrap();
            assert_eq!(sim.meter().protected_releases, 2, "{what}");
        }
    }

    // the RLRE is the meter's or the release fails (the association is
    // forgotten either way, and the next request opens a new one)
    let (ek, ak, _, _) = test_keys();
    let sim = start(Meter::standard().with_hls(ek, ak), Framing::Wrapper).await;
    let l = hls_login(ek, ak, Protection::AuthenticatedEncrypted);
    let mut s = session(&sim, Framing::Wrapper).await;
    for (fault, want) in [
        (HlsFault::BadTag, "tag does not match"),
        (HlsFault::OldCounter, "not above"),
        (HlsFault::OtherProtection, "was agreed"),
        (HlsFault::Plain, "on a ciphered association"),
    ] {
        assert!(s.get(&l, &clock_attr(), None).await.unwrap().is_ok());
        sim.meter().hls_fault = Some(fault);
        let err = s.release(&l.key).await.unwrap_err();
        assert!(err.to_string().contains(want), "{fault:?}: {err}");
        assert!(!s.associated(&l.key), "{fault:?}");
        sim.meter().hls_fault = None;
    }
    assert!(s.get(&l, &clock_attr(), None).await.unwrap().is_ok());

    // without ciphering: the five octets, as before
    for framing in [Framing::Wrapper, Framing::Hdlc] {
        let mut meter = Meter::standard();
        meter.strict_release = true;
        let sim = start(meter, framing).await;
        let mut s = session(&sim, framing).await;
        let l = public_login();
        assert!(s.get(&l, &clock_attr(), None).await.unwrap().is_ok());
        s.release(&l.key).await.unwrap();
        let m = sim.meter();
        let by_rlrq = u64::from(framing == Framing::Wrapper);
        assert_eq!((m.releases, m.protected_releases), (by_rlrq, 0));
        assert_eq!(m.disconnects, 1 - by_rlrq, "{framing:?}");
    }
}

/// One wrapper frame from `io`: its APDU, or `None` when none came in
/// 300 ms.
async fn wrapper_frame(io: &mut tokio::net::TcpStream) -> Option<Vec<u8>> {
    use tokio::io::AsyncReadExt;
    let mut head = [0u8; wyrm_link_dlms::wrapper::HEADER];
    let read = tokio::time::timeout(Duration::from_millis(300), io.read_exact(&mut head)).await;
    read.ok()?.unwrap();
    let h = wyrm_link_dlms::wrapper::Header::parse(&head).unwrap();
    let mut apdu = vec![0u8; usize::from(h.len)];
    io.read_exact(&mut apdu).await.unwrap();
    Some(apdu)
}

/// The simulator's side of the release, without the link's client: a
/// strict meter discards a plain RLRQ of a ciphered association and one
/// whose InitiateRequest is not the client's (an old counter), and keeps
/// the association; a meter that is not strict takes the plain one.
#[tokio::test]
async fn a_strict_meter_discards_a_plain_release_of_a_ciphered_association() {
    use tokio::io::AsyncWriteExt;
    use wyrm_link_dlms::cipher::{self, GloTag, Protection};
    use wyrm_link_dlms::{acse, wrapper};

    for strict in [true, false] {
        let (ek, ak, _, _) = test_keys();
        let mut meter = Meter::standard().with_hls(ek, ak);
        meter.strict_release = strict;
        let sim = start(meter, Framing::Wrapper).await;
        let keys = cipher::Keys::new(ek, ak);
        let title = [0x57, 0x59, 0x52, 0x4D, 0, 0, 0, 1];
        let p = Protection::AuthenticatedEncrypted;
        let initiate = |ic: u32| {
            let init = acse::initiate_request(acse::PROPOSED, 1024);
            let sealed = cipher::seal(&keys, p, &title, ic, &init).unwrap();
            cipher::wrap(GloTag::InitiateRequest, &sealed)
        };
        let mut io = tokio::net::TcpStream::connect(sim.addr()).await.unwrap();
        let aarq = acse::aarq_hls(&title, b"0123456789ABCDEF", &initiate(1));
        io.write_all(&wrapper::wrap(1, 1, &aarq).unwrap())
            .await
            .unwrap();
        let aare = acse::read_aare(&wrapper_frame(&mut io).await.unwrap()).unwrap();
        assert!(aare.accepted());

        io.write_all(&wrapper::wrap(1, 1, &acse::RLRQ).unwrap())
            .await
            .unwrap();
        let answer = wrapper_frame(&mut io).await;
        if !strict {
            assert_eq!(answer.as_deref(), Some(&acse::RLRE[..]));
            assert_eq!(sim.meter().releases, 1);
            continue;
        }
        assert_eq!(answer, None, "a plain RLRQ is discarded");
        // a protected one with a counter the meter has seen
        let old = acse::rlrq(Some(&initiate(1)));
        io.write_all(&wrapper::wrap(1, 1, &old).unwrap())
            .await
            .unwrap();
        assert_eq!(wrapper_frame(&mut io).await, None, "an old counter");
        {
            let m = sim.meter();
            assert_eq!((m.releases, m.releases_refused), (0, 2));
        }
        // the association is still there: the protected RLRQ releases it
        let rlrq = acse::rlrq(Some(&initiate(2)));
        io.write_all(&wrapper::wrap(1, 1, &rlrq).unwrap())
            .await
            .unwrap();
        let rlre = acse::read_rlre(&wrapper_frame(&mut io).await.unwrap()).unwrap();
        let (tag, protected) = cipher::unwrap(rlre.user_info.as_deref().unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(tag, GloTag::InitiateResponse);
        let opened = cipher::open(&keys, &sim::SYSTEM_TITLE, protected).unwrap();
        assert_eq!(opened.protection, p);
        let m = sim.meter();
        assert_eq!((m.releases, m.protected_releases), (1, 1));
    }
}

/// An HLS association that fails after the meter accepted its AARQ (pass
/// 3, pass 4, a reflected challenge, an AARE the client cannot open) is
/// released: the meter holds no pending association, and the next
/// attempt opens a new one on a meter that holds none.
#[tokio::test]
async fn a_failed_hls_authentication_releases_the_pending_association() {
    use wyrm_link_dlms::cipher::Protection;
    use wyrm_link_dlms::sim::HlsFault;

    for framing in [Framing::Wrapper, Framing::Hdlc] {
        let (ek, ak, _, _) = test_keys();
        let (_, other_ak, _, _) = test_keys();
        let mut meter = Meter::standard().with_hls(ek, ak);
        meter.strict_release = true;
        let sim = start(meter, framing).await;
        let mut s = session(&sim, framing).await;
        let good = hls_login(ek, ak, Protection::Encrypted);

        // pass 3: another authentication key (the AARQ, encrypted only,
        // passes; the answer to the meter's challenge does not)
        let wrong = hls_login(ek, other_ak, Protection::Encrypted);
        let disconnects = sim.meter().disconnects;
        let err = s.associate(&wrong).await.unwrap_err();
        assert!(
            err.to_string().contains("refused the answer"),
            "{framing:?}: {err}"
        );
        assert!(!s.associated(&wrong.key), "{framing:?}");
        {
            let m = sim.meter();
            assert_eq!(m.authenticated, 0, "{framing:?}");
            assert_eq!(m.protected_releases, 1, "{framing:?}");
            assert_eq!(m.releases_refused, 0, "{framing:?}");
            if framing == Framing::Hdlc {
                // the public client's link and the failed association's
                assert_eq!(m.disconnects, disconnects + 2, "{framing:?}");
            }
        }
        // the next attempt, with the meter's keys, starts clean
        assert!(s.get(&good, &clock_attr(), None).await.unwrap().is_ok());
        assert_eq!(sim.meter().reassociations, 0, "{framing:?}");
        s.release(&good.key).await.unwrap();
        assert_eq!(sim.meter().protected_releases, 2, "{framing:?}");

        // pass 4: a meter whose answer to our challenge does not match
        // holds an association it takes for open
        sim.meter().forge_hls_answer = true;
        let err = s.associate(&good).await.unwrap_err();
        assert!(err.to_string().contains("does not match"), "{err}");
        assert_eq!(sim.meter().protected_releases, 3, "{framing:?}");
        sim.meter().forge_hls_answer = false;

        // a challenge that is our own is not answered, and an AARE whose
        // InitiateResponse is not the meter's is not taken: both released
        let good = hls_login(ek, ak, Protection::AuthenticatedEncrypted);
        for (n, (fault, want)) in [
            (HlsFault::EchoChallenge, "challenge back"),
            (HlsFault::BadTag, "tag does not match"),
        ]
        .into_iter()
        .enumerate()
        {
            sim.meter().hls_fault = Some(fault);
            let err = s.associate(&good).await.unwrap_err();
            assert!(err.to_string().contains(want), "{fault:?}: {err}");
            sim.meter().hls_fault = None;
            let released = 4 + u64::try_from(n).unwrap();
            assert_eq!(sim.meter().protected_releases, released, "{fault:?}");
        }
        assert!(s.get(&good, &clock_attr(), None).await.unwrap().is_ok());
        let m = sim.meter();
        assert_eq!(m.reassociations, 0, "{framing:?}");
        assert_eq!(m.releases_refused, 0, "{framing:?}");
    }

    // a meter that refuses the AARQ holds nothing: no release is sent
    let (ek, ak, _, _) = test_keys();
    let (other_ek, _, _, _) = test_keys();
    let sim = start(Meter::standard().with_hls(ek, ak), Framing::Wrapper).await;
    let mut s = session(&sim, Framing::Wrapper).await;
    let wrong = hls_login(other_ek, ak, Protection::AuthenticatedEncrypted);
    let err = s.associate(&wrong).await.unwrap_err();
    assert!(err.to_string().contains("authentication-failure"), "{err}");
    let m = sim.meter();
    assert_eq!((m.protected_releases, m.releases_refused), (0, 0));
}

/// The public client that reads the invocation counter is shared with
/// the meters of the stream: an association of it that is open is used
/// and left open; only one the read opened is released.
#[tokio::test]
async fn the_counter_is_read_through_an_open_public_association() {
    use wyrm_link_dlms::cipher::Protection;

    let counter = wyrm_link_dlms::xdlms::AttrRef::new(
        wyrm_link_dlms::obis::ClassId::DATA,
        sim::INVOCATION_COUNTER,
        2,
    );
    for framing in [Framing::Wrapper, Framing::Hdlc] {
        let (ek, ak, _, _) = test_keys();
        let mut meter = Meter::standard().with_hls(ek, ak);
        meter.strict_release = true;
        let sim = start(meter, framing).await;
        let mut s = session(&sim, framing).await;
        let (public, hls) = (
            public_login(),
            hls_login(ek, ak, Protection::AuthenticatedEncrypted),
        );
        // a meter of the connection holds the public client's association
        assert!(s.get(&public, &counter, None).await.unwrap().is_ok());
        for round in 1..=3u64 {
            assert!(s.get(&hls, &clock_attr(), None).await.unwrap().is_ok());
            s.release(&hls.key).await.unwrap();
            assert!(s.associated(&public.key), "{framing:?} round {round}");
            let m = sim.meter();
            // no AARQ on the open association, and no release of it
            assert_eq!(m.reassociations, 0, "{framing:?} round {round}");
            assert_eq!(m.releases, m.protected_releases, "{framing:?}");
            assert_eq!(m.authenticated, round, "{framing:?}");
            // the public one, and one ciphered association a round
            assert_eq!(m.associations, 1 + round, "{framing:?}");
        }
        // the other meter still reads through it
        assert!(s.get(&public, &counter, None).await.unwrap().is_ok());
        assert_eq!(sim.meter().associations, 4, "{framing:?}");

        // nobody holds it: the read opens it and releases it
        s.release(&public.key).await.unwrap();
        let before = sim.meter().associations;
        assert!(s.get(&hls, &clock_attr(), None).await.unwrap().is_ok());
        assert!(!s.associated(&public.key), "{framing:?}");
        let m = sim.meter();
        assert_eq!(m.associations, before + 2, "{framing:?}");
        assert_eq!(m.reassociations, 0, "{framing:?}");
    }

    // a shared association the meter no longer holds (it restarted) is
    // opened again for the read
    let (ek, ak, _, _) = test_keys();
    let sim = start(Meter::standard().with_hls(ek, ak), Framing::Wrapper).await;
    let mut s = session(&sim, Framing::Wrapper).await;
    let (public, hls) = (
        public_login(),
        hls_login(ek, ak, Protection::AuthenticatedEncrypted),
    );
    assert!(s.get(&public, &counter, None).await.unwrap().is_ok());
    // the meter's side of it goes (a plain RLRQ behind the session's back)
    {
        use tokio::io::AsyncWriteExt;
        let mut io = tokio::net::TcpStream::connect(sim.addr()).await.unwrap();
        let frame = wyrm_link_dlms::wrapper::wrap(16, 1, &wyrm_link_dlms::acse::RLRQ).unwrap();
        io.write_all(&frame).await.unwrap();
        assert!(wrapper_frame(&mut io).await.is_some());
    }
    assert!(s.get(&hls, &clock_attr(), None).await.unwrap().is_ok());
}

/// Two meters of one connection, one on the public client and one with
/// HLS that associates for every poll: the counter reads of the second
/// never open or close the association the first holds.
///
/// Until the first meter's first request the stream has no association of
/// the public client, so every counter read opens and releases one of its
/// own; how many come first (the second meter's ping, its poll) is the
/// owner task's order of the devices and not bounded here. The counts
/// are compared from the first meter's first good value on: from then on
/// its association is open.
#[tokio::test(flavor = "multi_thread")]
async fn two_meters_of_a_connection_share_the_public_client() {
    for (framing, name) in [(Framing::Wrapper, "wrapper"), (Framing::Hdlc, "hdlc")] {
        let (ek, ak, ek_hex, ak_hex) = test_keys();
        let mut meter = Meter::standard().with_hls(ek, ak);
        meter.strict_release = true;
        let sim = start(meter, framing).await;
        let mut public = vec![
            ("ping_s", Value::Float(0.5)),
            ("points", map(&[("counter", pt("0.0.43.1.0.255", 1, &[]))])),
        ];
        public.push(("client_address", Value::UInt(16)));
        let mut ciphered = hls_dev(&ek_hex, &ak_hex);
        ciphered.extend([
            ("ping_s", Value::Float(0.5)),
            ("keep_open", Value::Bool(false)),
            ("points", map(&[("voltage", pt(VOLTAGE, 3, &[]))])),
        ]);
        let h = H::start(Tree(map(&[(
            "connections",
            map(&[(
                "c1",
                map(&[
                    ("kind", "tcp_connection".into()),
                    ("host", "127.0.0.1".into()),
                    ("port", Value::UInt(sim.addr().port().into())),
                    ("framing", name.into()),
                    ("timeout_ms", Value::UInt(400)),
                    (
                        "devices",
                        map(&[("d1", map(&public)), ("d2", map(&ciphered))]),
                    ),
                ]),
            )]),
        )])))
        .await;
        let last = |p: &str| h.ctx().last(p).map(|s| (s.v, s.q));
        wait("the public meter polled", || {
            matches!(last("c1/d1/counter"), Some((Value::UInt(_), Quality::Good)))
        })
        .await;
        // (associations, HLS associations, plain releases, link closes,
        // protected releases), read under one lock
        let counts = || {
            let m = sim.meter();
            (
                m.associations,
                m.authenticated,
                m.releases - m.protected_releases,
                m.disconnects,
                m.protected_releases,
            )
        };
        let before = counts();
        wait("several ciphered associations", || {
            sim.meter().authenticated >= before.1 + 5
        })
        .await;
        let after = counts();
        assert_eq!(
            last("c1/d2/voltage"),
            Some((Value::Float(230.1), Quality::Good)),
            "{name}"
        );
        assert!(
            matches!(last("c1/d1/counter"), Some((Value::UInt(_), Quality::Good))),
            "{name}: {:?}",
            last("c1/d1/counter")
        );
        // no association but the ciphered meter's own was opened (one of
        // its AAREs may fall outside the two counts of pass 3) …
        assert!(
            after.0 - before.0 <= after.1 - before.1 + 1,
            "{name}: {before:?} {after:?}"
        );
        // … none was released by a plain RLRQ, and no link closed (HDLC)
        // but the ciphered meter's after its protected release
        assert_eq!(after.2, before.2, "{name}: a plain release");
        assert!(
            after.3 - before.3 <= after.4 - before.4 + 1,
            "{name}: {before:?} {after:?}"
        );
        {
            let m = sim.meter();
            assert_eq!(m.reassociations, 0, "{name}");
            assert_eq!(m.releases_refused, 0, "{name}");
            assert_eq!(m.refused, 0, "{name}");
        }
        h.stop().await;
    }
}

/// The logical device name as a point shows an octet string.
fn ldn_text() -> Value {
    Value::Str(wyrm_core::hex::encode(sim::LDN.as_bytes()))
}

/// Points that take the meter's pushes: the energy, the voltage (scaled
/// by the scaler read through the association) and the logical device
/// name, by their place in the push object list.
fn push_points() -> Value {
    let push = |i: u64| {
        [
            ("source", Value::from("push")),
            ("push_index", Value::UInt(i)),
        ]
    };
    map(&[
        ("ldn", pt("0.0.42.0.0.255", 1, &push(1))),
        ("e_push", pt(ENERGY, 3, &push(2))),
        (
            "v_push",
            pt(
                VOLTAGE,
                3,
                &[
                    push(3)[0].clone(),
                    push(3)[1].clone(),
                    ("push_setup", Value::from("0.0.25.9.0.255")),
                ],
            ),
        ),
        ("voltage", pt(VOLTAGE, 3, &[])),
    ])
}

#[tokio::test(flavor = "multi_thread")]
async fn pushed_values_over_wrapper_and_hdlc() {
    for (framing, name) in [(Framing::Wrapper, "wrapper"), (Framing::Hdlc, "hdlc")] {
        let sim = start(Meter::standard(), framing).await;
        let h = H::start(tree(&sim, name, &[], push_points())).await;
        // polled points are read; points of pushes wait for one
        wait("voltage", || {
            val(&h, "voltage") == Some(Value::Float(230.1))
        })
        .await;
        assert!(
            matches!(val(&h, "e_push"), None | Some(Value::Null)),
            "{name}"
        );
        let requests = sim.meter().requests;
        sim.push();
        wait("pushed", || {
            val(&h, "e_push") == Some(Value::UInt(1_234_567))
                && val(&h, "v_push") == Some(Value::Float(230.1))
        })
        .await;
        assert_eq!(val(&h, "ldn"), Some(ldn_text()), "{name}");
        // the meter measures something else and pushes it
        sim.meter()
            .set(obis(ENERGY), 2, Data::DoubleLongUnsigned(2_000_000));
        sim.push();
        wait("pushed again", || {
            val(&h, "e_push") == Some(Value::UInt(2_000_000))
        })
        .await;
        assert_eq!(qual(&h, "e_push"), Some(Quality::Good), "{name}");
        {
            let m = sim.meter();
            assert_eq!(m.pushes, 2, "{name}");
            // a push point asks nothing of the meter but its scaler once
            assert!(m.requests > requests, "{name}");
        }
        let (st, v, msg) = act(&h, "c1/d1", "recent_pushes", map(&[]), Perm::Read).await;
        assert_eq!(st, Some(Status::Ok), "{name}: {msg}");
        let v = v.unwrap();
        assert_eq!(field(&v, "received"), &Value::UInt(2), "{name}");
        assert_eq!(field(&v, "refused"), &Value::UInt(0), "{name}");
        let rows = array(field(&v, "rows")).to_vec();
        assert_eq!(rows.len(), 5, "{name}");
        assert_eq!(field(&rows[0], "setup"), &Value::from("0.0.25.9.0.255"));
        assert_eq!(field(&rows[2], "value"), &Value::UInt(2_000_000));
        assert!(matches!(field(&rows[0], "time"), Value::Str(_)));
        h.stop().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn pushes_go_bad_after_the_push_timeout() {
    let sim = start(Meter::standard(), Framing::Wrapper).await;
    let dev = [("push_timeout_s", Value::Float(1.0))];
    let h = H::start(tree(&sim, "wrapper", &dev, push_points())).await;
    wait("voltage", || val(&h, "voltage").is_some()).await;
    sim.push();
    wait("pushed", || {
        val(&h, "e_push") == Some(Value::UInt(1_234_567))
    })
    .await;
    wait("stale", || qual(&h, "e_push") == Some(Quality::Bad)).await;
    // the polled point is still read
    assert_eq!(qual(&h, "voltage"), Some(Quality::Good));
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn ciphered_pushes_take_the_meters_keys() {
    let (ek, ak, ek_hex, ak_hex) = test_keys();
    let sim = start(Meter::standard().with_hls(ek, ak), Framing::Wrapper).await;
    let h = H::start(tree(
        &sim,
        "wrapper",
        &hls_dev(&ek_hex, &ak_hex),
        push_points(),
    ))
    .await;
    wait("voltage", || {
        val(&h, "voltage") == Some(Value::Float(230.1))
    })
    .await;
    sim.push();
    wait("pushed", || {
        val(&h, "e_push") == Some(Value::UInt(1_234_567))
    })
    .await;
    // a notification in the clear is refused from a meter with keys
    sim.meter().push_protection = None;
    sim.meter()
        .set(obis(ENERGY), 2, Data::DoubleLongUnsigned(9));
    sim.push();
    let refused = || async {
        let (_, v, _) = act(&h, "c1/d1", "recent_pushes", map(&[]), Perm::Read).await;
        v.unwrap()
    };
    let mut v = refused().await;
    for _ in 0..100 {
        if field(&v, "refused") == &Value::UInt(1) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        v = refused().await;
    }
    assert_eq!(field(&v, "refused"), &Value::UInt(1));
    let Value::Str(e) = field(&v, "last_error") else {
        panic!("no error")
    };
    assert!(e.contains("in the clear"), "{e}");
    assert_eq!(val(&h, "e_push"), Some(Value::UInt(1_234_567)));
    h.stop().await;

    // a meter whose pushes are ciphered with other keys: refused
    let (_, other, _, other_hex) = test_keys();
    let sim = start(Meter::standard().with_hls(ek, other), Framing::Wrapper).await;
    let dev = [
        ("block_key", Value::from(ek_hex.as_str())),
        ("auth_key", Value::from(ak_hex.as_str())),
    ];
    let h = H::start(tree(&sim, "wrapper", &dev, push_points())).await;
    wait("voltage", || val(&h, "voltage").is_some()).await;
    sim.push();
    let (_, v, _) = loop {
        let r = act(&h, "c1/d1", "recent_pushes", map(&[]), Perm::Read).await;
        if r.1
            .as_ref()
            .is_some_and(|v| field(v, "refused") == &Value::UInt(1))
        {
            break r;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    let v = v.unwrap();
    let Value::Str(e) = field(&v, "last_error") else {
        panic!("no error")
    };
    assert!(e.contains("does not match"), "{e}");
    assert!(matches!(val(&h, "e_push"), None | Some(Value::Null)));
    drop(other_hex);
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_push_setup_makes_points() {
    let sim = start(Meter::standard(), Framing::Hdlc).await;
    let h = H::start(tree(&sim, "hdlc", &[], map(&[]))).await;
    wait("connected", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    let (st, v, msg) = act(&h, "c1/d1", "read_push_setup", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let rows = array(field(&v.unwrap(), "rows")).to_vec();
    assert_eq!(rows.len(), 5);
    assert_eq!(field(&rows[2], "obis"), &Value::from(ENERGY));
    assert_eq!(field(&rows[2], "index"), &Value::UInt(2));
    let args = map(&[("poll_s", Value::Float(0.2))]);
    let (st, _, msg) = act(&h, "c1/d1", "create_from_push", args, Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    sim.push();
    let e = format!("push/{ENERGY}");
    wait("pushed point", || {
        val(&h, &e) == Some(Value::UInt(1_234_567))
    })
    .await;
    wait("voltage", || {
        val(&h, &format!("push/{VOLTAGE}")) == Some(Value::Float(230.1))
    })
    .await;
    // the units of the registers were read
    let (_, m) = h.meta(&format!("c1/d1/push/{VOLTAGE}")).await;
    assert_eq!(m.unwrap().unit, Some(TextOrCode::Text("V".into())));
    // the push setup's own name makes no point
    let (_, m) = h.meta("c1/d1/push/0.0.25.9.0.255").await;
    assert!(m.is_none());
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_meter_that_only_pushes_dials_in_by_its_system_title() {
    let (ek, ak, ek_hex, ak_hex) = test_keys();
    let port = free_port().await;
    let h = H::start(Tree(map(&[(
        "connections",
        map(&[(
            "c1",
            map(&[
                ("kind", "tcp_listener".into()),
                ("listen_host", "127.0.0.1".into()),
                ("listen_port", Value::UInt(port.into())),
                ("identify_by", "system_title".into()),
                ("timeout_ms", Value::UInt(1000)),
            ]),
        )]),
    )])))
    .await;
    wait("listening", || {
        state(&h, "c1").as_deref() == Some("connected")
    })
    .await;
    let target = SocketAddr::from(([127, 0, 0, 1], port));
    let meter = std::sync::Mutex::new(Meter::standard().with_hls(ek, ak));
    sim::push_once(target, Framing::Wrapper, &meter)
        .await
        .unwrap();
    let title = wyrm_core::hex::encode_upper(sim::SYSTEM_TITLE);
    let name = format!("c1/meter_{}", title.to_lowercase());
    wait("meter added", || state(&h, &name).is_some()).await;
    // its keys and points are given by hand: it takes no association
    let edit = map(&[
        ("identity", Value::from(title.as_str())),
        ("ping_s", Value::Float(0.0)),
        ("block_key", Value::from(ek_hex.as_str())),
        ("auth_key", Value::from(ak_hex.as_str())),
    ]);
    let (st, _, msg) = act(&h, &name, "edit", edit, Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    for (point, index, scaler) in [("energy", 2u64, "none"), ("ldn", 1, "none")] {
        let obis = if point == "energy" {
            ENERGY
        } else {
            "0.0.42.0.0.255"
        };
        let class = if point == "energy" { 3u64 } else { 1 };
        let p = map(&[
            ("name", Value::from(point)),
            ("obis", Value::from(obis)),
            ("class_id", Value::UInt(class)),
            ("scaler", Value::from(scaler)),
            ("source", Value::from("push")),
            ("push_index", Value::UInt(index)),
            ("poll_s", Value::Float(0.2)),
        ]);
        let (st, _, msg) = act(&h, &name, "add_point", p, Perm::Config).await;
        assert_eq!(st, Some(Status::Ok), "{point}: {msg}");
    }
    // the first push (kept while the session closed) feeds the points
    let energy = format!("{name}/energy");
    wait("pushed", || {
        h.ctx().last(&energy).map(|s| s.v) == Some(Value::UInt(1_234_567))
    })
    .await;
    // the next session pushes and hangs up again
    meter
        .lock()
        .unwrap()
        .set(obis(ENERGY), 2, Data::DoubleLongUnsigned(1_300_000));
    sim::push_once(target, Framing::Wrapper, &meter)
        .await
        .unwrap();
    wait("pushed again", || {
        h.ctx().last(&energy).map(|s| s.v) == Some(Value::UInt(1_300_000))
    })
    .await;
    assert_eq!(
        h.ctx().last(&format!("{name}/ldn")).map(|s| s.v),
        Some(ldn_text())
    );
    // after a ciphered notification one in the clear on the same stream,
    // which is refused
    let frames = {
        let mut m = meter.lock().unwrap();
        m.set(obis(ENERGY), 2, Data::DoubleLongUnsigned(1_400_000));
        let ciphered = m.notification();
        m.push_protection = None;
        m.set(obis(ENERGY), 2, Data::DoubleLongUnsigned(9));
        [ciphered, m.notification()].map(|apdu| {
            let mut f = vec![0, 1, 0, 1, 0, 102];
            f.extend(u16::try_from(apdu.len()).unwrap().to_be_bytes());
            f.extend(apdu);
            f
        })
    };
    let mut stream = tokio::net::TcpStream::connect(target).await.unwrap();
    tokio::io::AsyncWriteExt::write_all(&mut stream, &frames.concat())
        .await
        .unwrap();
    let refused = || async {
        let (_, v, _) = act(&h, &name, "recent_pushes", map(&[]), Perm::Read).await;
        field(&v.unwrap(), "refused") == &Value::UInt(1)
    };
    let mut seen = false;
    for _ in 0..100 {
        seen = refused().await;
        if seen {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(seen, "the notification in the clear was not refused");
    wait("the ciphered value", || {
        h.ctx().last(&energy).map(|s| s.v) == Some(Value::UInt(1_400_000))
    })
    .await;
    // another session with this title and other keys does not take the place of the
    // meter's own, which is still there
    let other = std::sync::Mutex::new(Meter::standard().with_hls([9; 16], [8; 16]));
    sim::push_once(target, Framing::Wrapper, &other)
        .await
        .unwrap();
    let count = |n: u64| {
        let (h, name) = (&h, &name);
        async move {
            let (_, v, _) = act(h, name, "recent_pushes", map(&[]), Perm::Read).await;
            field(&v.unwrap(), "refused") == &Value::UInt(n)
        }
    };
    for _ in 0..100 {
        seen = count(2).await;
        if seen {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        seen,
        "the notification of the other session was not refused"
    );
    let frame = {
        let mut m = meter.lock().unwrap();
        m.push_protection = Some(wyrm_link_dlms::cipher::Protection::AuthenticatedEncrypted);
        m.set(obis(ENERGY), 2, Data::DoubleLongUnsigned(1_500_000));
        let apdu = m.notification();
        let mut f = vec![0, 1, 0, 1, 0, 102];
        f.extend(u16::try_from(apdu.len()).unwrap().to_be_bytes());
        f.extend(apdu);
        f
    };
    tokio::io::AsyncWriteExt::write_all(&mut stream, &frame)
        .await
        .unwrap();
    wait("pushed on the stream that stayed", || {
        h.ctx().last(&energy).map(|s| s.v) == Some(Value::UInt(1_500_000))
    })
    .await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_meter_with_keys_must_cipher_its_pushes_whatever_its_auth() {
    let (_, _, ek_hex, ak_hex) = test_keys();
    let sim = start(Meter::standard(), Framing::Wrapper).await;
    let dev = [
        ("block_key", Value::from(ek_hex.as_str())),
        ("auth_key", Value::from(ak_hex.as_str())),
    ];
    let h = H::start(tree(&sim, "wrapper", &dev, push_points())).await;
    wait("voltage", || val(&h, "voltage").is_some()).await;
    sim.push();
    let mut refused = false;
    for _ in 0..100 {
        let (_, v, _) = act(&h, "c1/d1", "recent_pushes", map(&[]), Perm::Read).await;
        refused = field(&v.unwrap(), "refused") == &Value::UInt(1);
        if refused {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(refused);
    assert!(matches!(val(&h, "e_push"), None | Some(Value::Null)));
    h.stop().await;
}

/// A value of `n` octets 0, 1, 2, … as an action takes it.
fn blob(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i % 251) as u8).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn long_sets_and_actions_go_in_blocks() {
    let blob_obis = "0.0.128.0.0.255";
    for (framing, name) in [(Framing::Wrapper, "wrapper"), (Framing::Hdlc, "hdlc")] {
        for hls in [false, true] {
            let (ek, ak, ek_hex, ak_hex) = test_keys();
            let mut meter = Meter::standard();
            if hls {
                meter = meter.with_hls(ek, ak);
            }
            let sim = start(meter, framing).await;
            let dev = if hls {
                hls_dev(&ek_hex, &ak_hex)
            } else {
                Vec::new()
            };
            let h = H::start(tree(&sim, name, &dev, map(&[]))).await;
            wait("connected", || {
                state(&h, "c1/d1").as_deref() == Some("connected")
            })
            .await;
            let what = format!("{name}, hls {hls}");
            // 1500 octets: three times the meter's PDU (512)
            let value = blob(1500);
            let args = map(&[
                ("obis", Value::from(blob_obis)),
                ("class_id", Value::UInt(1)),
                ("value", Value::Bytes(value.clone())),
            ]);
            let (st, _, msg) = act(&h, "c1/d1", "write_object", args, Perm::Config).await;
            assert_eq!(st, Some(Status::Ok), "{what}: {msg}");
            assert_eq!(
                sim.meter().value(obis(blob_obis), 2),
                Some(&Data::OctetString(value)),
                "{what}"
            );
            let taken = sim.meter().blocks_in;
            assert!(taken >= 3, "{what}: {taken}");
            // an Action whose argument is long, the same way
            let arg = blob(2000);
            let args = map(&[
                ("obis", Value::from(blob_obis)),
                ("class_id", Value::UInt(1)),
                ("method", Value::UInt(1)),
                ("args", Value::Bytes(arg.clone())),
                ("args_type", Value::from("octet-string")),
            ]);
            let (st, v, msg) = act(&h, "c1/d1", "invoke_method", args, Perm::Config).await;
            assert_eq!(st, Some(Status::Ok), "{what}: {msg}");
            assert_eq!(field(&v.unwrap(), "result"), &Value::from("success"));
            assert_eq!(
                sim.meter().value(obis(blob_obis), 2),
                Some(&Data::OctetString(arg)),
                "{what}"
            );
            assert!(sim.meter().blocks_in >= taken + 4, "{what}");
            // nothing was longer than the meter takes
            assert_eq!(sim.meter().too_long, 0, "{what}");
            // short ones stay normal requests
            let before = sim.meter().blocks_in;
            let args = map(&[
                ("obis", Value::from(blob_obis)),
                ("class_id", Value::UInt(1)),
                ("value", Value::Bytes(blob(10))),
            ]);
            let (st, _, msg) = act(&h, "c1/d1", "write_object", args, Perm::Config).await;
            assert_eq!(st, Some(Status::Ok), "{what}: {msg}");
            assert_eq!(sim.meter().blocks_in, before, "{what}");
            h.stop().await;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_meter_without_long_sets_refuses_a_long_value() {
    let blob_obis = "0.0.128.0.0.255";
    let mut meter = Meter::standard();
    meter.blocks = false;
    let sim = start(meter, Framing::Wrapper).await;
    let h = H::start(tree(&sim, "wrapper", &[], map(&[]))).await;
    wait("connected", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    let args = map(&[
        ("obis", Value::from(blob_obis)),
        ("class_id", Value::UInt(1)),
        ("value", Value::Bytes(blob(1500))),
    ]);
    let (st, _, msg) = act(&h, "c1/d1", "write_object", args, Perm::Config).await;
    assert_ne!(st, Some(Status::Ok));
    assert!(msg.contains("longer than the meter takes"), "{msg}");
    // not sent at all
    let sent = {
        let m = sim.meter();
        (m.too_long, m.blocks_in)
    };
    assert_eq!(sent, (0, 0));
    h.stop().await;
}

/// The timeout of the sessions whose requests go unanswered.
const SHORT: Duration = Duration::from_millis(300);

async fn short_session(sim: &Sim, framing: Framing) -> wyrm_link_dlms::session::Session {
    let stream = tokio::net::TcpStream::connect(sim.addr()).await.unwrap();
    wyrm_link_dlms::session::Session::new(Box::new(stream), framing, SHORT)
}

/// A login of the management client (1) with an LLS password.
fn lls_login(password: &str) -> wyrm_link_dlms::session::Login {
    wyrm_link_dlms::session::Login {
        key: wyrm_link_dlms::session::Key {
            client: 1,
            server: 1,
            physical: 0,
        },
        auth: wyrm_link_dlms::acse::Auth::low(password.as_bytes().to_vec()),
        max_pdu: 1024,
    }
}

fn timed_out(r: &Result<impl std::fmt::Debug, wyrm_link_dlms::session::SessionError>) -> bool {
    matches!(r, Err(wyrm_link_dlms::session::SessionError::Timeout(_)))
}

/// A request that goes unanswered leaves its association in doubt: the
/// meter may still hold it. Over the wrapper nothing else ends it, so the
/// link releases it (one try, protected for a ciphered one) before it
/// forgets it, and the next request's AARQ finds no association open.
/// Over HDLC the next SNRM resets the link, as before.
#[tokio::test]
async fn an_unanswered_request_releases_its_association() {
    use wyrm_link_dlms::cipher::Protection;

    let (ek, ak, _, _) = test_keys();
    let (password, _) = test_passwords();
    let cases = [
        ("none", Meter::standard(), public_login()),
        (
            "lls",
            Meter::standard().with_password(&password),
            lls_login(&password),
        ),
        (
            "hls",
            Meter::standard().with_hls(ek, ak),
            hls_login(ek, ak, Protection::AuthenticatedEncrypted),
        ),
    ];
    for (name, mut meter, l) in cases {
        let ciphered = meter.hls.is_some();
        meter.strict_release = true;
        let sim = start(meter, Framing::Wrapper).await;
        let mut s = short_session(&sim, Framing::Wrapper).await;
        assert!(s.get(&l, &clock_attr(), None).await.unwrap().is_ok());
        for round in 1..=2u64 {
            let (releases, protected) = {
                let m = sim.meter();
                (m.releases, m.protected_releases)
            };
            sim.meter().lose_answers = 1;
            let r = s.get(&l, &clock_attr(), None).await;
            assert!(timed_out(&r), "{name}: {r:?}");
            assert!(!s.associated(&l.key), "{name}");
            assert!(s.dead().is_none(), "{name}: the stream stays");
            {
                let m = sim.meter();
                assert_eq!(m.releases, releases + 1, "{name}");
                assert_eq!(
                    m.protected_releases,
                    protected + u64::from(ciphered),
                    "{name}"
                );
                assert_eq!(m.releases_refused, 0, "{name}");
            }
            assert_eq!(s.stats.doubt_releases, round, "{name}");
            assert!(s.get(&l, &clock_attr(), None).await.unwrap().is_ok());
            assert_eq!(sim.meter().reassociations, 0, "{name} round {round}");
        }
    }

    // HDLC: the SNRM of the next request ends what the meter held
    for (mut meter, l) in [
        (Meter::standard(), public_login()),
        (
            Meter::standard().with_hls(ek, ak),
            hls_login(ek, ak, Protection::AuthenticatedEncrypted),
        ),
    ] {
        meter.strict_release = true;
        let sim = start(meter, Framing::Hdlc).await;
        let mut s = short_session(&sim, Framing::Hdlc).await;
        assert!(s.get(&l, &clock_attr(), None).await.unwrap().is_ok());
        sim.meter().lose_answers = 1;
        let r = s.get(&l, &clock_attr(), None).await;
        assert!(timed_out(&r), "{r:?}");
        assert_eq!(s.stats.doubt_releases, 0);
        assert!(s.get(&l, &clock_attr(), None).await.unwrap().is_ok());
        assert_eq!(sim.meter().reassociations, 0);
    }
}

/// The answer of the request that timed out comes late, while the link
/// releases the association: it is not the RLRE, not the AARE of the next
/// association and not the answer to the next request.
#[tokio::test]
async fn a_late_answer_is_not_the_answer_to_the_release() {
    use wyrm_link_dlms::cipher::Protection;

    let (ek, ak, _, _) = test_keys();
    for (name, mut meter, l) in [
        ("none", Meter::standard(), public_login()),
        (
            "hls",
            Meter::standard().with_hls(ek, ak),
            hls_login(ek, ak, Protection::AuthenticatedEncrypted),
        ),
    ] {
        meter.strict_release = true;
        let sim = start(meter, Framing::Wrapper).await;
        let mut s = short_session(&sim, Framing::Wrapper).await;
        assert!(s.get(&l, &clock_attr(), None).await.unwrap().is_ok());
        let releases = sim.meter().releases;
        sim.meter().hold_answers = 1;
        let late = s.stats.late;
        let r = s.get(&l, &clock_attr(), None).await;
        assert!(timed_out(&r), "{name}: {r:?}");
        // the held answer came before the RLRE and was skipped
        assert_eq!(s.stats.late, late + 1, "{name}");
        assert_eq!(sim.meter().releases, releases + 1, "{name}");
        // the next request reads the serial number, not the late clock
        let serial = wyrm_link_dlms::xdlms::AttrRef::new(
            wyrm_link_dlms::obis::ClassId::DATA,
            obis(SERIAL),
            2,
        );
        let got = s.get(&l, &serial, None).await.unwrap().unwrap();
        assert_eq!(Some(&got), sim.meter().value(obis(SERIAL), 2), "{name}");
        assert_eq!(sim.meter().reassociations, 0, "{name}");
    }
}

/// The public client's association that reads the invocation counter is
/// in doubt like any other when its read goes unanswered: one the read
/// opened for itself and one a meter of the connection holds are both
/// released, and the next read opens one the meter does not hold.
#[tokio::test]
async fn an_unanswered_counter_read_releases_the_public_association() {
    use wyrm_link_dlms::cipher::Protection;

    let counter = wyrm_link_dlms::xdlms::AttrRef::new(
        wyrm_link_dlms::obis::ClassId::DATA,
        sim::INVOCATION_COUNTER,
        2,
    );
    for shared in [false, true] {
        let (ek, ak, _, _) = test_keys();
        let mut meter = Meter::standard().with_hls(ek, ak);
        meter.strict_release = true;
        let sim = start(meter, Framing::Wrapper).await;
        let mut s = short_session(&sim, Framing::Wrapper).await;
        let (public, hls) = (
            public_login(),
            hls_login(ek, ak, Protection::AuthenticatedEncrypted),
        );
        if shared {
            assert!(s.get(&public, &counter, None).await.unwrap().is_ok());
        }
        sim.meter().lose_answers = 1;
        let r = s.get(&hls, &clock_attr(), None).await;
        assert!(timed_out(&r), "shared {shared}: {r:?}");
        assert!(!s.associated(&public.key), "shared {shared}");
        {
            let m = sim.meter();
            assert_eq!(m.releases, 1, "shared {shared}");
            assert_eq!(m.authenticated, 0, "shared {shared}");
        }
        assert_eq!(s.stats.doubt_releases, 1, "shared {shared}");
        assert!(s.get(&hls, &clock_attr(), None).await.unwrap().is_ok());
        if shared {
            assert!(s.get(&public, &counter, None).await.unwrap().is_ok());
        }
        assert_eq!(sim.meter().reassociations, 0, "shared {shared}");
    }
}

/// An answer that does not fit (here: a ciphered answer whose tag does
/// not match) leaves the association in doubt as a timeout does.
#[tokio::test]
async fn a_protocol_error_releases_the_association() {
    use wyrm_link_dlms::cipher::Protection;
    use wyrm_link_dlms::sim::HlsFault;

    let (ek, ak, _, _) = test_keys();
    let mut meter = Meter::standard().with_hls(ek, ak);
    meter.strict_release = true;
    let sim = start(meter, Framing::Wrapper).await;
    let mut s = short_session(&sim, Framing::Wrapper).await;
    let l = hls_login(ek, ak, Protection::AuthenticatedEncrypted);
    assert!(s.get(&l, &clock_attr(), None).await.unwrap().is_ok());
    sim.meter().hls_fault = Some(HlsFault::BadTag);
    let err = s.get(&l, &clock_attr(), None).await.unwrap_err();
    assert!(err.to_string().contains("tag does not match"), "{err}");
    sim.meter().hls_fault = None;
    // the meter took the protected RLRQ (its RLRE was as broken as the
    // answer: that is logged, the first error is the request's)
    assert_eq!(sim.meter().protected_releases, 1);
    assert_eq!(s.stats.doubt_releases, 1);
    assert!(s.get(&l, &clock_attr(), None).await.unwrap().is_ok());
    assert_eq!(sim.meter().reassociations, 0);
}

/// A meter that answers neither the request nor the release: one try
/// within the timeout, then the association is forgotten and the stream
/// stays open for the other meters of the connection. The meter still
/// holds the association, so the next AARQ finds it.
#[tokio::test]
async fn a_release_that_goes_unanswered_keeps_the_stream() {
    let sim = start(Meter::standard(), Framing::Wrapper).await;
    let mut s = short_session(&sim, Framing::Wrapper).await;
    let l = public_login();
    assert!(s.get(&l, &clock_attr(), None).await.unwrap().is_ok());
    sim.meter().silent = true;
    let started = tokio::time::Instant::now();
    let r = s.get(&l, &clock_attr(), None).await;
    let took = started.elapsed();
    assert!(timed_out(&r), "{r:?}");
    // the request and one release, each within the timeout
    assert!(took >= SHORT * 2 && took < SHORT * 3, "{took:?}");
    assert!(s.dead().is_none());
    assert!(!s.associated(&l.key));
    assert_eq!(s.stats.doubt_releases, 1);
    // a meter that stays silent is not asked to release again: the AARQ
    // is not an association in doubt
    let started = tokio::time::Instant::now();
    assert!(timed_out(&s.get(&l, &clock_attr(), None).await));
    assert!(started.elapsed() < SHORT * 2);
    assert_eq!(s.stats.doubt_releases, 1);
    sim.meter().silent = false;
    assert!(s.get(&l, &clock_attr(), None).await.unwrap().is_ok());
    assert_eq!(sim.meter().reassociations, 1);
}

/// Pass 3 of an HLS association goes unanswered: the meter holds the
/// association as pending, and the link releases it once (not a second
/// time as a failed authentication).
#[tokio::test]
async fn an_unanswered_pass_3_releases_the_pending_association_once() {
    use wyrm_link_dlms::acse::{Auth, Counter, Hls};
    use wyrm_link_dlms::cipher::Protection;

    let (ek, ak, _, _) = test_keys();
    let mut meter = Meter::standard().with_hls(ek, ak);
    meter.strict_release = true;
    let sim = start(meter, Framing::Wrapper).await;
    let mut s = short_session(&sim, Framing::Wrapper).await;
    // a kept counter: the first request of the association is pass 3
    let mut l = hls_login(ek, ak, Protection::AuthenticatedEncrypted);
    if let Auth::HlsGmac(hls) = &l.auth {
        l.auth = Auth::HlsGmac(std::sync::Arc::new(Hls {
            keys: hls.keys.clone(),
            title: hls.title,
            protection: hls.protection,
            counter: Counter::Kept,
        }));
    }
    sim.meter().lose_answers = 1;
    let r = s.get(&l, &clock_attr(), None).await;
    assert!(timed_out(&r), "{r:?}");
    {
        let m = sim.meter();
        assert_eq!((m.protected_releases, m.releases_refused), (1, 0));
    }
    assert_eq!(s.stats.doubt_releases, 1);
    assert!(s.get(&l, &clock_attr(), None).await.unwrap().is_ok());
    let m = sim.meter();
    assert_eq!((m.protected_releases, m.reassociations), (1, 0));
}

/// A meter that answers an AARQ with something that is no AARE (and sends
/// no AARE within the timeout) is not a silent meter: the error names
/// what it sent.
#[tokio::test]
async fn an_aarq_answered_by_something_else_is_not_a_timeout() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let meter = tokio::spawn(async move {
        let (mut io, _) = listener.accept().await.unwrap();
        let mut buf = [0u8; 256];
        let _aarq = io.read(&mut buf).await.unwrap();
        // an exception response from the meter's port to the client's
        let frame = wyrm_link_dlms::wrapper::wrap(1, 16, &[0xD8, 0x01, 0x01]).unwrap();
        io.write_all(&frame).await.unwrap();
        // the stream stays open until the client is done
        let _ = io.read(&mut buf).await;
    });
    let stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    let mut s = wyrm_link_dlms::session::Session::new(Box::new(stream), Framing::Wrapper, SHORT);
    let err = s
        .get(&public_login(), &clock_attr(), None)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("not an AARE (tag 0xd8)"), "{err}");
    assert_eq!(s.stats.late, 1);
    drop(s);
    meter.await.unwrap();
}

/// What a meter pushed is read in a bounded time although it pushes without end: the newest
/// notifications are there, the session lives, and the next call reads on.
#[tokio::test(flavor = "multi_thread")]
async fn pushes_are_taken_while_the_meter_keeps_sending() {
    for framing in [Framing::Wrapper, Framing::Hdlc] {
        let sim = start(Meter::standard(), framing).await;
        let mut s = session(&sim, framing).await;
        sim.meter().push_on = true;
        // the simulator has the connection once this push came
        let t = std::time::Instant::now();
        while s.take_pushes(|_| true).is_empty() {
            assert!(t.elapsed() < Duration::from_secs(10), "no push");
            sim.push();
            tokio::time::sleep(Duration::from_millis(20)).await;
            s = bounded_drain(s).await;
        }
        for _ in 0..3 {
            s = bounded_drain(s).await;
            let kept = s.take_pushes(|_| true).len();
            assert!(
                (1..=wyrm_link_dlms::push::MAX_KEPT).contains(&kept),
                "{kept}"
            );
        }
        sim.meter().push_on = false;
    }
}

/// [`Session::drain`](wyrm_link_dlms::session::Session::drain) on a task of its own, so that the
/// bound holds whatever it does.
async fn bounded_drain(
    mut s: wyrm_link_dlms::session::Session,
) -> wyrm_link_dlms::session::Session {
    let drained = tokio::spawn(async move {
        s.drain().await;
        s
    });
    let drained = tokio::time::timeout(Duration::from_secs(10), drained).await;
    drained.expect("the read goes on").unwrap()
}
