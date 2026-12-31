//! The `wmbus` driver against its simulator (an iM871A, an AMB8465 or a
//! server of hex lines on loopback, with meters that send), through the
//! wire format (`TestHarness`: in-memory Zenoh session).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    reason = "test code: a failed step fails the test"
)]

use std::time::Duration;
use wyrm_core::meta::TextOrCode;
use wyrm_core::{Perm, Quality, Status, Value};
use wyrm_link_sdk::driver::Tree;
use wyrm_link_sdk::TestHarness;
use wyrm_link_wmbus::sim::{self, Meter, Proto, Sim};
use wyrm_link_wmbus::telegram::Security;
use wyrm_link_wmbus::Wmbus;

type H = TestHarness<Wmbus>;

const WATER_KEY: &str = "000102030405060708090A0B0C0D0E0F";
const HEAT_KEY: &str = "F0E0D0C0B0A090807060504030201000";
/// A real Kamstrup Multical 21 telegram (ELL AES-CTR) and its key, from
/// wmbusmeters' `tests/test_aes.sh`: 6.408 m³.
const KAMSTRUP: &str =
    "2A442D2C998734761B168D2091D37CAC21E1D68CDAFFCD3DC452BD802913FF7B1706CA9E355D6C2701CC24";
const KAMSTRUP_KEY: &str = "28F64A24988064A079AA2C807D6102AE";

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

/// A point on `record`, read every 0.2 s.
fn pt(record: &str) -> Value {
    map(&[("record", record.into()), ("poll_s", Value::Float(0.2))])
}

fn meter(id: &str, key: Option<&str>, points: Value) -> Value {
    let mut kv = vec![("id", Value::from(id)), ("points", points)];
    if let Some(k) = key {
        kv.push(("key", k.into()));
    }
    map(&kv)
}

fn meters() -> Vec<Meter> {
    vec![
        // water: 12.345 m³, flow temperature 1.6 °C; mode 5
        Meter::new("11223344", "ABC", 1, 0x07, "0413 39300000 025A 1000")
            .encrypted(Security::Mode5, WATER_KEY),
        // heat: 1000 Wh; mode 7 with the KDF and an AFL MAC
        Meter::new("55667788", "DEF", 2, 0x04, "0406 01000000")
            .encrypted(Security::Mode7, HEAT_KEY),
        // electricity in plain: 5 Wh
        Meter::new("99000011", "GHI", 3, 0x02, "0403 05000000"),
    ]
}

fn tree(kind: &str, sim: &Sim, auto_add: bool, devices: Value) -> Tree {
    let mut c = vec![
        ("kind", Value::from(kind)),
        ("auto_add", Value::Bool(auto_add)),
        ("timeout_ms", Value::UInt(2000)),
        ("devices", devices),
    ];
    let bridge = format!("tcp://{}", sim.addr());
    if kind == "hex_tcp_connection" {
        c.push(("host", "127.0.0.1".into()));
        c.push(("port", Value::UInt(sim.addr().port().into())));
    } else {
        c.push(("serial_port", bridge.into()));
    }
    Tree(map(&[("connections", map(&[("c1", map(&c))]))]))
}

async fn wait(what: &str, mut f: impl FnMut() -> bool) {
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

fn state(h: &H, base: &str) -> Option<String> {
    match h.ctx().last(&format!("{base}/status"))?.v {
        Value::UInt(i) => wyrm_link_sdk::driver::NodeState::NAMES
            .get(usize::try_from(i).unwrap())
            .map(|s| (*s).to_owned()),
        _ => None,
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

async fn exists(h: &H, path: &str) -> bool {
    h.meta(path).await.1.is_some()
}

/// Keep the simulator sending (every 100 ms) while a test waits.
async fn sim(proto: Proto) -> Sim {
    let s = sim::spawn("127.0.0.1:0", proto, meters(), Duration::from_millis(100))
        .await
        .unwrap();
    s.inject(KAMSTRUP);
    s
}

/// Whether `c1/kam/volume` has a value. The simulator sends an injected telegram once, and a
/// receiver still being set up drops what it hears, so the telegram is given again until
/// the value is there (a real meter sends it again by itself).
fn heard_again(sim: &Sim, h: &H) -> bool {
    let there = val(h, "c1/kam/volume").is_some();
    if !there {
        sim.inject(KAMSTRUP);
    }
    there
}

/// Mode 5 and mode 7 meters, a plain one and a real Kamstrup (ELL CTR)
/// through an iM871A: values with their units, the radio's RSSI, a value
/// that changes, a wrong key told as such; a set is refused.
#[tokio::test(flavor = "multi_thread")]
async fn encrypted_meters_through_an_im871a() {
    let sim = sim(Proto::Im871a).await;
    let devices = map(&[
        (
            "water",
            meter(
                "11223344",
                Some(WATER_KEY),
                map(&[
                    ("volume", pt("0413")),
                    ("flow_t", pt("025A")),
                    ("rssi", pt("radio.rssi")),
                    ("id", pt("hdr.id")),
                    ("man", pt("hdr.manufacturer")),
                ]),
            ),
        ),
        (
            "heat",
            meter("55667788", Some(HEAT_KEY), map(&[("energy", pt("0406"))])),
        ),
        (
            "elec",
            meter("99000011", None, map(&[("energy", pt("0403"))])),
        ),
        (
            "kam",
            meter(
                "76348799",
                Some(KAMSTRUP_KEY),
                map(&[("volume", pt("0413"))]),
            ),
        ),
        (
            "wrong",
            meter("55667788", Some(WATER_KEY), map(&[("energy", pt("0406"))])),
        ),
        (
            "nokey",
            meter("11223344", None, map(&[("volume", pt("0413"))])),
        ),
    ]);
    let h = H::start(tree("im871a_connection", &sim, false, devices)).await;
    wait("water volume", || val(&h, "c1/water/volume").is_some()).await;
    assert_eq!(val(&h, "c1/water/volume"), Some(Value::Float(12.345)));
    assert_eq!(qual(&h, "c1/water/volume"), Some(Quality::Good));
    let m = h.meta("c1/water/volume").await.1.unwrap();
    assert_eq!(m.unit, Some(TextOrCode::Text("m³".into())));
    wait("water values", || val(&h, "c1/water/man").is_some()).await;
    assert_eq!(val(&h, "c1/water/flow_t"), Some(Value::Float(1.6)));
    // the simulator's RSSI byte 200 → −23 dBm on the iM871A's line
    assert_eq!(val(&h, "c1/water/rssi"), Some(Value::Int(-23)));
    assert_eq!(val(&h, "c1/water/id"), Some(Value::from("11223344")));
    assert_eq!(val(&h, "c1/water/man"), Some(Value::from("ABC")));
    wait("heat energy", || val(&h, "c1/heat/energy").is_some()).await;
    assert_eq!(val(&h, "c1/heat/energy"), Some(Value::Int(1000)));
    wait("elec energy", || val(&h, "c1/elec/energy").is_some()).await;
    assert_eq!(val(&h, "c1/elec/energy"), Some(Value::Int(5)));
    wait("kamstrup volume", || heard_again(&sim, &h)).await;
    assert_eq!(val(&h, "c1/kam/volume"), Some(Value::Float(6.408)));

    // a value changes on the air
    sim.state().meters[0].set(2, &[0x3A, 0x30, 0x00, 0x00]);
    sim.send_now();
    wait("new volume", || {
        val(&h, "c1/water/volume") == Some(Value::Float(12.346))
    })
    .await;

    // a wrong key or none: bad, and the device says why
    wait("wrong key failed", || {
        state(&h, "c1/wrong").as_deref() == Some("failed")
    })
    .await;
    let Some(Value::Str(e)) = val(&h, "c1/wrong/error") else {
        panic!("no error")
    };
    assert!(e.contains("MAC"), "{e}");
    wait("no key failed", || {
        state(&h, "c1/nokey").as_deref() == Some("failed")
    })
    .await;
    let Some(Value::Str(e)) = val(&h, "c1/nokey/error") else {
        panic!("no error")
    };
    assert!(e.contains("no key"), "{e}");
    assert_eq!(state(&h, "c1/water").as_deref(), Some("connected"));
    let (st, v, msg) = act(&h, "c1/wrong", "last_telegram", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    assert_eq!(field(&v, "security"), &Value::from("mode_7"));
    let Value::Str(e) = field(&v, "error") else {
        panic!("{v:?}")
    };
    assert!(e.contains("MAC"), "{e}");

    // points are read only
    let r = h
        .set(
            "c1/water/volume",
            Value::Float(1.0),
            Some(h.ptok(Perm::Write)),
        )
        .await;
    assert_ne!(status(&r), Some(Status::Ok));

    // the stick was set up as its manual says: ping, device info, config
    let req = sim.state().requests.clone();
    assert_eq!(&req[..3], &[0x01, 0x0F, 0x03], "{req:?}");
}

/// A meter with a key sends a telegram in plain: the device keeps the values of the
/// encrypted ones and says why it left the other out; `accept_plain` takes both.
#[tokio::test(flavor = "multi_thread")]
async fn a_plain_telegram_of_a_meter_with_a_key() {
    let sim = sim(Proto::Im871a).await;
    let points = || map(&[("volume", pt("0413"))]);
    let mut both = meter("11223344", Some(WATER_KEY), points());
    if let Value::Map(m) = &mut both {
        m.insert("accept_plain".into(), Value::Bool(true));
    }
    let devices = map(&[
        ("water", meter("11223344", Some(WATER_KEY), points())),
        ("both", both),
    ]);
    let h = H::start(tree("im871a_connection", &sim, false, devices)).await;
    wait("values", || {
        qual(&h, "c1/water/volume") == Some(Quality::Good)
            && qual(&h, "c1/both/volume") == Some(Quality::Good)
    })
    .await;
    let before = val(&h, "c1/water/volume");
    assert_eq!(before, val(&h, "c1/both/volume"));
    sim.state().meters[0] = Meter::new("11223344", "ABC", 1, 0x07, "0413 01000000");
    wait("the plain value", || val(&h, "c1/both/volume") != before).await;
    // several polls later
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(val(&h, "c1/water/volume"), before);
    assert_eq!(qual(&h, "c1/water/volume"), Some(Quality::Good));
    let (st, v, msg) = act(&h, "c1/water", "last_telegram", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    let Value::Str(e) = field(&v, "error") else {
        panic!("no error: {v:?}")
    };
    assert!(e.contains("not encrypted"), "{e}");
    h.stop().await;
}

/// Values last `stale_s` from the telegram they came in, though the meter
/// is heard all along: with telegrams that cannot be read any more the
/// device fails with the reason, a record no longer sent goes bad alone.
#[tokio::test(flavor = "multi_thread")]
async fn values_age_from_their_own_telegram() {
    let sim = sim(Proto::Im871a).await;
    let with_stale = |v: Value| match v {
        Value::Map(mut m) => {
            m.insert("stale_s".into(), Value::Float(10.0));
            Value::Map(m)
        }
        other => other,
    };
    let devices = map(&[
        (
            "water",
            with_stale(meter(
                "11223344",
                Some(WATER_KEY),
                map(&[("volume", pt("0413"))]),
            )),
        ),
        (
            "elec",
            with_stale(meter(
                "99000011",
                None,
                map(&[("old", pt("0403")), ("new", pt("0413"))]),
            )),
        ),
    ]);
    let h = H::start(tree("im871a_connection", &sim, false, devices)).await;
    wait("values", || {
        qual(&h, "c1/water/volume") == Some(Quality::Good)
            && qual(&h, "c1/elec/old") == Some(Quality::Good)
    })
    .await;
    {
        let mut st = sim.state();
        // another key in the meter; another kind of telegram
        st.meters[0] = Meter::new("11223344", "ABC", 1, 0x07, "0413 39300000")
            .encrypted(Security::Mode5, HEAT_KEY);
        st.meters[2] = Meter::new("99000011", "GHI", 3, 0x02, "0413 05000000");
    }
    let changed = tokio::time::Instant::now();
    wait("the new kind", || {
        qual(&h, "c1/elec/new") == Some(Quality::Good)
    })
    .await;
    assert_eq!(qual(&h, "c1/water/volume"), Some(Quality::Good));
    assert_eq!(qual(&h, "c1/elec/old"), Some(Quality::Good));
    tokio::time::sleep_until(changed + Duration::from_secs(10)).await;
    wait("the old values go", || {
        state(&h, "c1/water").as_deref() == Some("failed")
            && qual(&h, "c1/water/volume") == Some(Quality::Bad)
            && qual(&h, "c1/elec/old") == Some(Quality::Bad)
    })
    .await;
    let Some(Value::Str(e)) = val(&h, "c1/water/error") else {
        panic!("no error")
    };
    assert!(e.contains("key"), "{e}");
    assert_eq!(state(&h, "c1/elec").as_deref(), Some("connected"));
    assert_eq!(qual(&h, "c1/elec/new"), Some(Quality::Good));
    h.stop().await;
}

/// The AMB8465 and hex lines (with format A CRCs) read the same meters.
#[tokio::test(flavor = "multi_thread")]
async fn amb8465_and_hex_lines() {
    for (proto, kind) in [
        (Proto::Amb8465, "amb8465_connection"),
        (Proto::Hex, "hex_tcp_connection"),
    ] {
        let sim = sim(proto).await;
        let devices = map(&[
            (
                "water",
                meter(
                    "11223344",
                    Some(WATER_KEY),
                    map(&[("volume", pt("0413")), ("rssi", pt("radio.rssi"))]),
                ),
            ),
            (
                "kam",
                meter(
                    "76348799",
                    Some(KAMSTRUP_KEY),
                    map(&[("volume", pt("0413"))]),
                ),
            ),
        ]);
        let h = H::start(tree(kind, &sim, false, devices)).await;
        wait(kind, || val(&h, "c1/water/volume").is_some()).await;
        assert_eq!(
            val(&h, "c1/water/volume"),
            Some(Value::Float(12.345)),
            "{kind}"
        );
        wait(&format!("{kind}: kam"), || heard_again(&sim, &h)).await;
        assert_eq!(
            val(&h, "c1/kam/volume"),
            Some(Value::Float(6.408)),
            "{kind}"
        );
        if proto == Proto::Amb8465 {
            // RSSI byte 200 (−56 as a signed byte) → −102 dBm
            wait("amb rssi", || val(&h, "c1/water/rssi").is_some()).await;
            assert_eq!(val(&h, "c1/water/rssi"), Some(Value::Int(-102)));
            assert_eq!(&sim.state().requests[..2], &[0x0A, 0x04]);
        } else {
            // rtl_wmbus lines carry no RSSI in dBm
            wait("hex rssi bad", || {
                qual(&h, "c1/water/rssi") == Some(Quality::Bad)
            })
            .await;
        }
        h.stop().await;
    }
}

/// Meters heard are listed and added with a key, then a register book
/// makes their points, live.
#[tokio::test(flavor = "multi_thread")]
async fn heard_meters_add_heard_and_book() {
    let sim = sim(Proto::Hex).await;
    let h = H::start(tree("hex_tcp_connection", &sim, false, map(&[]))).await;
    let mut heard = Vec::new();
    wait_async("four meters heard", async || {
        let (_, v, msg) = act(&h, "c1", "heard_meters", map(&[]), Perm::Read).await;
        let Some(v) = v else {
            eprintln!("heard_meters: {msg}");
            return false;
        };
        heard = rows(&v);
        heard.len() == 4
    })
    .await;
    let kam = heard
        .iter()
        .find(|r| field(r, "id") == &Value::from("76348799"))
        .unwrap();
    assert_eq!(field(kam, "manufacturer"), &Value::from("KAM"));
    assert_eq!(field(kam, "security"), &Value::from("ell_ctr"));
    assert_eq!(field(kam, "known"), &Value::Bool(false));

    // a key that is no key is refused before anything is added
    let (st, _, msg) = act(
        &h,
        "c1",
        "take_heard",
        map(&[("select", "76348799".into()), ("key", "12".into())]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::InvalidParameter), "{msg}");
    // reading is not enough to add
    let (st, _, _) = act(
        &h,
        "c1",
        "take_heard",
        map(&[("select", "76348799".into())]),
        Perm::Read,
    )
    .await;
    assert_ne!(st, Some(Status::Ok));

    let (st, v, msg) = act(
        &h,
        "c1",
        "take_heard",
        map(&[("select", "76348799".into()), ("key", KAMSTRUP_KEY.into())]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert_eq!(
        field(&v.unwrap(), "adding"),
        &Value::Array(vec!["meter_76348799".into()])
    );
    wait_async("kamstrup added", async || {
        exists(&h, "c1/meter_76348799").await
    })
    .await;
    // its manufacturer and key are in its params (the key as a secret)
    let (_, b, msg) = act(
        &h,
        "c1/meter_76348799",
        "read_register_book",
        map(&[]),
        Perm::Read,
    )
    .await;
    let b = b.unwrap_or_else(|| panic!("{msg}"));
    let row = rows(&b)
        .into_iter()
        .find(|r| field(r, "address") == &Value::from("0413"))
        .unwrap();
    assert_eq!(field(&row, "value"), &Value::Float(6.408));
    let id = match field(&row, "id") {
        Value::Str(s) => s.clone(),
        other => panic!("{other:?}"),
    };
    let (st, _, msg) = act(
        &h,
        "c1/meter_76348799",
        "create_from_book",
        map(&[
            ("select", Value::Str(id.clone())),
            ("poll_s", Value::Float(0.2)),
        ]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let p = format!("c1/meter_76348799/book/{id}");
    wait("book point", || val(&h, &p) == Some(Value::Float(6.408))).await;

    // the meter is known now; the others are not
    let (_, v, _) = act(
        &h,
        "c1",
        "heard_meters",
        map(&[("only_new", Value::Bool(true))]),
        Perm::Read,
    )
    .await;
    assert_eq!(rows(&v.unwrap()).len(), 3);
}

/// With `auto_add`, every meter heard becomes a device by itself.
#[tokio::test(flavor = "multi_thread")]
async fn auto_add_takes_every_meter_heard() {
    let sim = sim(Proto::Im871a).await;
    let h = H::start(tree("im871a_connection", &sim, true, map(&[]))).await;
    for id in ["11223344", "55667788", "99000011", "76348799"] {
        let p = format!("c1/meter_{id}");
        wait_async(&p.clone(), async || exists(&h, &p).await).await;
    }
    // a plain meter added without a key reads at once from a book
    let (_, b, msg) = act(
        &h,
        "c1/meter_99000011",
        "read_register_book",
        map(&[]),
        Perm::Read,
    )
    .await;
    let b = b.unwrap_or_else(|| panic!("{msg}"));
    assert!(rows(&b)
        .iter()
        .any(|r| field(r, "address") == &Value::from("0403")));
    // an encrypted one says it has no key
    let (st, _, msg) = act(
        &h,
        "c1/meter_11223344",
        "read_register_book",
        map(&[]),
        Perm::Read,
    )
    .await;
    assert_ne!(st, Some(Status::Ok));
    assert!(msg.contains("no key"), "{msg}");
}

/// A receiver that answers other requests without end is not opened, after the timeout, as one
/// that says nothing.
#[tokio::test(flavor = "multi_thread")]
async fn opening_ends_while_the_receiver_keeps_sending() {
    use wyrm_link_wmbus::radio::{self, OpenError};
    use wyrm_link_wmbus::stick::{Kind, LinkMode};

    for (proto, kind) in [
        (Proto::Im871a, Kind::Im871a),
        (Proto::Amb8465, Kind::Amb8465 { rssi: false }),
    ] {
        let sim = sim(proto).await;
        sim.state().other_answers = true;
        let io = tokio::net::TcpStream::connect(sim.addr()).await.unwrap();
        let wait = Duration::from_millis(300);
        // on a task of its own: the bound holds whatever the open does
        let opened = tokio::spawn(async move {
            let opened = radio::open(Box::new(io), kind, LinkMode::T1, wait, false).await;
            opened.map(|_| ())
        });
        let ended = tokio::time::timeout(Duration::from_secs(10), opened).await;
        sim.state().other_answers = false;
        let opened = ended.expect("the open goes on").unwrap();
        assert!(matches!(opened, Err(OpenError::NoAnswer(_))), "{opened:?}");
    }
}
