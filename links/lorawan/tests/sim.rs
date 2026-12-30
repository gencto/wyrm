//! The `lorawan` driver against the network server simulator: a real MQTT
//! broker (rumqttd) on loopback with ChirpStack's or The Things Stack's
//! integration on it, through the wire format (`TestHarness`: in-memory
//! Zenoh session).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use serde_json::json;
use std::time::Duration;
use wyrm_core::{Perm, Quality, Status, Value};
use wyrm_link_lorawan::sim::{Device, Flavor, Sim, Up};
use wyrm_link_lorawan::Lorawan;
use wyrm_link_sdk::driver::Tree;
use wyrm_link_sdk::TestHarness;

type H = TestHarness<Lorawan>;

const USER: &str = "wyrm";
const PASS: &str = "s3cret";

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

fn sensor() -> Device {
    Device::new("0101010101010101", "sensor-1", "Sensor 1")
}

fn other() -> Device {
    Device::new("0303030303030303", "other-1", "Other 1")
}

fn chirpstack() -> Flavor {
    Flavor::ChirpStack {
        application: "app1".into(),
    }
}

fn ttn() -> Flavor {
    Flavor::Ttn {
        user: "app1@ttn".into(),
    }
}

/// A connection `c1` to `sim` of its kind, `extra` over the defaults, with
/// `devices`.
fn tree(sim: &Sim, flavor: &Flavor, extra: &[(&str, Value)], devices: Value) -> Tree {
    let mut c: Vec<(&str, Value)> = vec![
        ("host", "127.0.0.1".into()),
        ("port", Value::UInt(sim.port().into())),
        ("tls", Value::Bool(false)),
        ("password", PASS.into()),
        ("timeout_ms", Value::UInt(3000)),
    ];
    match flavor {
        Flavor::ChirpStack { application } => {
            c.push(("kind", "chirpstack_connection".into()));
            c.push(("username", USER.into()));
            c.push(("application_id", application.as_str().into()));
        }
        Flavor::Ttn { user } => {
            c.push(("kind", "ttn_connection".into()));
            c.push(("username", user.as_str().into()));
        }
        Flavor::Helium => {
            c.push(("kind", "helium_connection".into()));
            c.push(("username", USER.into()));
        }
        Flavor::ThingPark => {
            c.push(("kind", "thingpark_connection".into()));
            c.push(("username", USER.into()));
        }
        Flavor::Loriot => {
            c.retain(|(n, _)| *n != "password");
            c.push(("kind", "loriot_connection".into()));
            c.push(("token", PASS.into()));
        }
    }
    for (k, v) in extra {
        c.retain(|(n, _)| n != k);
        c.push((k, v.clone()));
    }
    c.push(("devices", devices));
    Tree(map(&[("connections", map(&[("c1", map(&c))]))]))
}

/// One device `d1` named `device` with `points`.
fn d1(device: &str, extra: &[(&str, Value)], points: Value) -> Value {
    let mut d = vec![("device", Value::from(device)), ("points", points)];
    d.extend_from_slice(extra);
    map(&[("d1", map(&d))])
}

fn pt(field: &str, extra: &[(&str, Value)]) -> Value {
    let mut kv = vec![("field", Value::from(field))];
    kv.extend_from_slice(extra);
    map(&kv)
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

fn qual(h: &H, p: &str) -> Option<Quality> {
    h.ctx().last(p).map(|s| s.q)
}

fn num(v: Option<Value>) -> Option<f64> {
    match v? {
        Value::Int(i) => Some(i as f64),
        Value::UInt(u) => Some(u as f64),
        Value::Float(f) => Some(f),
        _ => None,
    }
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

fn rows(v: Option<Value>) -> Vec<Value> {
    match v {
        Some(Value::Array(a)) => a,
        other => panic!("not a list: {other:?}"),
    }
}

/// The sensor's uplink: 21.5 °C as `i16` hundredths and 55 % as `u8`,
/// decoded too.
fn reading(f_cnt: u64, centi: i16, humidity: u8) -> Up {
    let mut data = centi.to_be_bytes().to_vec();
    data.push(humidity);
    Up {
        f_port: 2,
        f_cnt,
        data,
        decoded: Some(json!({
            "temperature": f64::from(centi) / 100.0,
            "humidity": humidity,
            "flags": [true, false]
        })),
        rssi: -70.0,
        snr: 7.5,
    }
}

/// Send `up` from `d` every 200 ms until `f` holds (the session subscribes
/// when it opens; nothing is retained).
async fn uplink_until(sim: &Sim, d: &Device, up: &Up, what: &str, mut f: impl FnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    while !f() {
        assert!(tokio::time::Instant::now() < deadline, "timeout: {what}");
        sim.uplink(d, up).await.unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

fn sensor_points() -> Value {
    map(&[
        ("temp", pt("decoded.temperature", &[("unit", "°C".into())])),
        ("flag", pt("decoded.flags.1", &[])),
        (
            "temp_raw",
            pt(
                "bytes",
                &[
                    ("dtype", "i16".into()),
                    ("scale", Value::Float(0.01)),
                    ("f_port", Value::UInt(2)),
                ],
            ),
        ),
        (
            "humidity",
            pt(
                "bytes",
                &[("byte", Value::UInt(2)), ("f_port", Value::UInt(2))],
            ),
        ),
        (
            "other_port",
            pt("decoded.temperature", &[("f_port", Value::UInt(3))]),
        ),
        ("rssi", pt("rssi", &[])),
        ("snr", pt("snr", &[])),
        ("gateways", pt("gateways", &[])),
        ("f_cnt", pt("f_cnt", &[])),
        ("payload", pt("payload", &[])),
        ("battery", pt("battery", &[])),
        ("last_error", pt("last_error", &[])),
        ("cmd", pt("downlink", &[("f_port", Value::UInt(10))])),
        (
            "interval",
            pt(
                "downlink",
                &[
                    ("f_port", Value::UInt(11)),
                    ("format", "number".into()),
                    ("dtype", "u16".into()),
                    ("confirmed", Value::Bool(true)),
                ],
            ),
        ),
        ("downlink_state", pt("downlink_state", &[])),
    ])
}

#[tokio::test(flavor = "multi_thread")]
async fn chirpstack_uplinks_become_points() {
    let sim = Sim::start(chirpstack(), Some((USER, PASS))).await.unwrap();
    let flavor = chirpstack();
    let h = H::start(tree(
        &sim,
        &flavor,
        &[],
        d1("01-01-01-01-01-01-01-01", &[], sensor_points()),
    ))
    .await;
    wait("connected", || {
        state(&h, "c1").as_deref() == Some("connected")
    })
    .await;
    uplink_until(&sim, &sensor(), &reading(7, 2150, 55), "temp", || {
        val(&h, "c1/d1/temp").is_some()
    })
    .await;
    assert_eq!(val(&h, "c1/d1/temp"), Some(Value::Float(21.5)));
    assert_eq!(qual(&h, "c1/d1/temp"), Some(Quality::Good));
    assert_eq!(val(&h, "c1/d1/flag"), Some(Value::Bool(false)));
    assert_eq!(num(val(&h, "c1/d1/temp_raw")), Some(21.5));
    assert_eq!(num(val(&h, "c1/d1/humidity")), Some(55.0));
    assert_eq!(num(val(&h, "c1/d1/rssi")), Some(-70.0), "the best gateway");
    assert_eq!(num(val(&h, "c1/d1/snr")), Some(7.5));
    assert_eq!(num(val(&h, "c1/d1/gateways")), Some(2.0));
    assert_eq!(num(val(&h, "c1/d1/f_cnt")), Some(7.0));
    assert_eq!(
        val(&h, "c1/d1/payload"),
        Some(Value::Bytes(vec![0x08, 0x66, 55]))
    );
    assert_eq!(val(&h, "c1/d1/other_port"), None, "only uplinks on port 3");
    assert_eq!(state(&h, "c1/d1").as_deref(), Some("connected"));
    // a new uplink moves the values; another device's moves nothing
    sim.uplink(&other(), &reading(1, -500, 10)).await.unwrap();
    uplink_until(&sim, &sensor(), &reading(8, -125, 60), "next", || {
        num(val(&h, "c1/d1/temp_raw")) == Some(-1.25)
    })
    .await;
    assert_eq!(val(&h, "c1/d1/temp"), Some(Value::Float(-1.25)));
    assert_eq!(num(val(&h, "c1/d1/f_cnt")), Some(8.0));
    // the device's status and the server's logs
    sim.status(&sensor(), 87.5, 9).await.unwrap();
    wait("battery", || num(val(&h, "c1/d1/battery")) == Some(87.5)).await;
    sim.log(&sensor(), "INFO", "UPLINK", "fine").await.unwrap();
    sim.log(&sensor(), "ERROR", "UPLINK_CODEC", "the codec threw")
        .await
        .unwrap();
    wait(
        "last_error",
        || matches!(val(&h, "c1/d1/last_error"), Some(Value::Str(s)) if s.contains("UPLINK_CODEC")),
    )
    .await;
    // a field the payload does not hold is the point's error alone
    let mut short = reading(9, 1, 1);
    short.data.truncate(1);
    uplink_until(&sim, &sensor(), &short, "short frame", || {
        qual(&h, "c1/d1/humidity") == Some(Quality::Bad)
    })
    .await;
    assert_eq!(qual(&h, "c1/d1/temp"), Some(Quality::Good));
    assert_eq!(state(&h, "c1/d1").as_deref(), Some("connected"));
    // an unreadable message is counted and shown, nothing breaks
    sim.raw(&sim.topic(&sensor(), "up"), b"{not json")
        .await
        .unwrap();
    wait_async("unreadable", async || {
        let (st, v, _) = act(&h, "c1", "connection_info", map(&[]), Perm::Read).await;
        st == Some(Status::Ok) && v.is_some_and(|v| field(&v, "unreadable") == &Value::UInt(1))
    })
    .await;
    let (st, v, msg) = act(
        &h,
        "c1",
        "recent_events",
        map(&[("max", Value::UInt(5))]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let recent = rows(v);
    assert!(recent
        .iter()
        .any(|r| matches!(r, Value::Map(m) if m.contains_key("error"))));
    let (st, _, _) = act(&h, "c1", "recent_events", map(&[]), Perm::Read).await;
    assert_ne!(st, Some(Status::Ok), "the whole application: config");
    let (st, v, msg) = act(&h, "c1", "seen_devices", map(&[]), Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let seen = rows(v);
    assert_eq!(seen.len(), 2, "the sensor and the other device");
    let (st, v, msg) = act(&h, "c1/d1", "last_uplink", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert_eq!(field(&v.unwrap(), "f_port"), &Value::UInt(2));
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn downlinks_are_writes_and_their_states_follow() {
    let sim = Sim::start(chirpstack(), Some((USER, PASS))).await.unwrap();
    let flavor = chirpstack();
    let h = H::start(tree(
        &sim,
        &flavor,
        &[],
        d1("0101010101010101", &[], sensor_points()),
    ))
    .await;
    wait("connected", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    let tok = || Some(h.ptok(Perm::Write));
    // hex bytes to port 10
    let a = h.set("c1/d1/cmd", "01 ff", tok()).await;
    assert_eq!(status(&a), Some(Status::Ok), "{:?}", a.err);
    wait("cmd shows", || {
        val(&h, "c1/d1/cmd") == Some(Value::from("01 ff"))
    })
    .await;
    wait("sim got it", || !sim.downlinks().is_empty()).await;
    let d = sim.downlinks().remove(0);
    assert_eq!(
        d.topic,
        "application/app1/device/0101010101010101/command/down"
    );
    assert_eq!(
        (d.f_port, d.data.clone(), d.confirmed),
        (10, vec![1, 0xff], false)
    );
    // the server's txack: sent (index 1 of the downlink states)
    wait("sent", || {
        val(&h, "c1/d1/downlink_state") == Some(Value::UInt(1))
    })
    .await;
    // a number in u16, confirmed: acknowledged (index 2)
    let a = h.set("c1/d1/interval", 600u64, tok()).await;
    assert_eq!(status(&a), Some(Status::Ok), "{:?}", a.err);
    wait("second", || sim.downlinks().len() == 2).await;
    let d = sim.downlinks().remove(1);
    assert_eq!(
        (d.f_port, d.data.clone(), d.confirmed),
        (11, vec![0x02, 0x58], true)
    );
    wait("acknowledged", || {
        val(&h, "c1/d1/downlink_state") == Some(Value::UInt(2))
    })
    .await;
    // refused: a value that does not fit, a read-only point, bad hex
    let a = h.set("c1/d1/interval", 70_000u64, tok()).await;
    assert_ne!(status(&a), Some(Status::Ok));
    let a = h.set("c1/d1/temp", 1.0, tok()).await;
    assert_ne!(status(&a), Some(Status::Ok));
    let a = h.set("c1/d1/cmd", "zz", tok()).await;
    assert_ne!(status(&a), Some(Status::Ok));
    assert_eq!(sim.downlinks().len(), 2, "nothing sent for them");
    // the device action: an object for the server's codec
    let args = map(&[
        ("f_port", Value::UInt(5)),
        ("json", r#"{"interval": 900}"#.into()),
    ]);
    let (st, _, msg) = act(&h, "c1/d1", "send_downlink", args.clone(), Perm::Read).await;
    assert_ne!(st, Some(Status::Ok), "a downlink is a write: {msg}");
    let (st, v, msg) = act(&h, "c1/d1", "send_downlink", args, Perm::Write).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert_eq!(field(&v.unwrap(), "state"), &Value::from("queued"));
    wait("third", || sim.downlinks().len() == 3).await;
    let d = sim.downlinks().remove(2);
    assert_eq!(d.object, Some(json!({"interval": 900})));
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_things_stack_by_device_id_and_by_eui() {
    let sim = Sim::start(ttn(), Some(("app1@ttn", PASS))).await.unwrap();
    let flavor = ttn();
    let devices = map(&[
        (
            "by_id",
            map(&[
                ("device", "sensor-1".into()),
                (
                    "points",
                    map(&[
                        ("temp", pt("decoded.temperature", &[])),
                        ("cmd", pt("downlink", &[("f_port", Value::UInt(10))])),
                    ]),
                ),
            ]),
        ),
        (
            "by_eui",
            map(&[
                ("device", "0303030303030303".into()),
                (
                    "points",
                    map(&[
                        ("snr", pt("snr", &[])),
                        ("cmd", pt("downlink", &[("f_port", Value::UInt(10))])),
                    ]),
                ),
            ]),
        ),
    ]);
    let h = H::start(tree(&sim, &flavor, &[], devices)).await;
    wait("connected", || {
        state(&h, "c1").as_deref() == Some("connected")
    })
    .await;
    // the EUI device's id is not known before its first uplink
    let a = h
        .set("c1/by_eui/cmd", "01", Some(h.ptok(Perm::Write)))
        .await;
    assert_ne!(status(&a), Some(Status::Ok));
    uplink_until(&sim, &sensor(), &reading(1, 2000, 50), "by id", || {
        val(&h, "c1/by_id/temp") == Some(Value::Float(20.0))
    })
    .await;
    uplink_until(&sim, &other(), &reading(1, 2000, 50), "by eui", || {
        num(val(&h, "c1/by_eui/snr")) == Some(7.5)
    })
    .await;
    let a = h
        .set("c1/by_eui/cmd", "beef", Some(h.ptok(Perm::Write)))
        .await;
    assert_eq!(status(&a), Some(Status::Ok), "{:?}", a.err);
    let a = h.set("c1/by_id/cmd", "01", Some(h.ptok(Perm::Write))).await;
    assert_eq!(status(&a), Some(Status::Ok), "{:?}", a.err);
    wait("two downlinks", || sim.downlinks().len() == 2).await;
    let d = sim.downlinks();
    assert_eq!(d[0].topic, "v3/app1@ttn/devices/other-1/down/push");
    assert_eq!(d[0].data, vec![0xbe, 0xef]);
    assert_eq!(d[1].topic, "v3/app1@ttn/devices/sensor-1/down/push");
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_silent_device_goes_stale_then_bad_and_comes_back() {
    let sim = Sim::start(chirpstack(), Some((USER, PASS))).await.unwrap();
    let flavor = chirpstack();
    let points = map(&[("temp", pt("decoded.temperature", &[]))]);
    let h = H::start(tree(
        &sim,
        &flavor,
        &[],
        d1("0101010101010101", &[("expect_s", Value::UInt(2))], points),
    ))
    .await;
    uplink_until(&sim, &sensor(), &reading(1, 2000, 50), "temp", || {
        val(&h, "c1/d1/temp").is_some()
    })
    .await;
    wait("stale", || {
        qual(&h, "c1/d1/temp") == Some(Quality::Uncertain)
    })
    .await;
    assert_eq!(
        val(&h, "c1/d1/temp"),
        Some(Value::Float(20.0)),
        "the value kept"
    );
    wait("bad", || qual(&h, "c1/d1/temp") == Some(Quality::Bad)).await;
    wait("failed", || state(&h, "c1/d1").as_deref() == Some("failed")).await;
    let err = val(&h, "c1/d1/error");
    assert!(
        matches!(&err, Some(Value::Str(e)) if e.contains("no uplink")),
        "{err:?}"
    );
    assert_eq!(
        state(&h, "c1").as_deref(),
        Some("connected"),
        "the session stays"
    );
    uplink_until(&sim, &sensor(), &reading(2, 2100, 50), "back", || {
        qual(&h, "c1/d1/temp") == Some(Quality::Good)
    })
    .await;
    assert_eq!(val(&h, "c1/d1/temp"), Some(Value::Float(21.0)));
    wait("connected", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn devices_add_themselves_and_make_their_points() {
    let sim = Sim::start(chirpstack(), Some((USER, PASS))).await.unwrap();
    let flavor = chirpstack();
    let points = map(&[("temp", pt("decoded.temperature", &[]))]);
    let h = H::start(tree(
        &sim,
        &flavor,
        &[("add_devices", Value::Bool(true))],
        d1("0101010101010101", &[], points),
    ))
    .await;
    wait("connected", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    // the device of the tree is not added again under its EUI
    uplink_until(&sim, &sensor(), &reading(1, 2000, 50), "temp", || {
        val(&h, "c1/d1/temp").is_some()
    })
    .await;
    // a new one is
    let new = "c1/eui-0303030303030303";
    sim.uplink(&other(), &reading(1, 1800, 40)).await.unwrap();
    wait_async("added", async || {
        sim.uplink(&other(), &reading(2, 1800, 40)).await.unwrap();
        h.meta(new).await.1.is_some()
    })
    .await;
    assert!(
        h.meta("c1/eui-0101010101010101").await.1.is_none(),
        "not twice"
    );
    wait("new connected", || {
        state(&h, new).as_deref() == Some("connected")
    })
    .await;
    // its points from its last uplink
    let (st, v, msg) = act(&h, new, "create_points", map(&[]), Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    assert_eq!(field(&v, "name"), &Value::from("uplink"));
    wait("created temperature", || {
        val(&h, &format!("{new}/uplink/temperature")) == Some(Value::Float(18.0))
    })
    .await;
    wait("created rssi", || {
        num(val(&h, &format!("{new}/uplink/rssi"))) == Some(-70.0)
    })
    .await;
    assert_eq!(
        val(&h, &format!("{new}/uplink/flags_0")),
        Some(Value::Bool(true))
    );
    // a second run fills: nothing new
    let (st, v, msg) = act(&h, new, "create_points", map(&[]), Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert!(matches!(field(&v.unwrap(), "skipped"), Value::Array(a) if !a.is_empty()));
    // a device that never spoke has no uplink to make points of
    let (st, _, _) = act(
        &h,
        "c1/d1",
        "create_points",
        map(&[("f_port", Value::UInt(9))]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::NotFound));
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_password_fails_the_connection() {
    let sim = Sim::start(chirpstack(), Some((USER, PASS))).await.unwrap();
    let flavor = chirpstack();
    let points = map(&[("temp", pt("decoded.temperature", &[]))]);
    let h = H::start(tree(
        &sim,
        &flavor,
        &[("password", "wrong".into())],
        d1("0101010101010101", &[], points),
    ))
    .await;
    wait("failed", || state(&h, "c1").as_deref() == Some("failed")).await;
    wait("error", || val(&h, "c1/error").is_some()).await;
    let err = val(&h, "c1/error");
    assert!(
        matches!(&err, Some(Value::Str(e)) if e.contains("connect")),
        "{err:?}"
    );
    // the device's state follows its connection's
    wait("the device is stopped by its parent", || {
        state(&h, "c1/d1").as_deref() == Some("stopped_by_parent")
    })
    .await;
    h.stop().await;
}

#[test]
fn a_password_never_goes_in_plaintext_off_loopback() {
    use wyrm_link_sdk::driver::Params;
    let c = map(&[
        ("host", "lns.example.com".into()),
        ("username", "u".into()),
        ("password", "p".into()),
        ("tls", Value::Bool(false)),
    ]);
    assert!(wyrm_link_lorawan::Conn::from_kind_value("chirpstack_connection", &c).is_err());
    let c = map(&[
        ("host", "eu1.cloud.thethings.network".into()),
        ("username", "a/b".into()),
    ]);
    assert!(wyrm_link_lorawan::Conn::from_kind_value("ttn_connection", &c).is_err());
}

/// Helium, ThingPark and Loriot: the same pipeline over their formats
/// (Loriot over its WebSocket).
#[tokio::test(flavor = "multi_thread")]
async fn helium_thingpark_and_loriot_uplinks_and_downlinks() {
    for flavor in [Flavor::Helium, Flavor::ThingPark, Flavor::Loriot] {
        let auth = if flavor == Flavor::Loriot {
            ("", PASS)
        } else {
            (USER, PASS)
        };
        let sim = Sim::start(flavor.clone(), Some(auth)).await.unwrap();
        let points = map(&[
            ("temp", pt("decoded.temperature", &[])),
            (
                "temp_raw",
                pt(
                    "bytes",
                    &[("dtype", "i16".into()), ("scale", Value::Float(0.01))],
                ),
            ),
            ("rssi", pt("rssi", &[])),
            ("snr", pt("snr", &[])),
            ("frequency", pt("frequency", &[])),
            ("sf", pt("spreading_factor", &[])),
            ("f_cnt", pt("f_cnt", &[])),
            ("battery", pt("battery", &[])),
            ("cmd", pt("downlink", &[("f_port", Value::UInt(10))])),
            (
                "obj",
                pt(
                    "downlink",
                    &[("f_port", Value::UInt(11)), ("format", "json".into())],
                ),
            ),
            ("downlink_state", pt("downlink_state", &[])),
        ]);
        let h = H::start(tree(
            &sim,
            &flavor,
            &[],
            d1("0101010101010101", &[], points),
        ))
        .await;
        wait(&format!("{flavor:?} connected"), || {
            state(&h, "c1").as_deref() == Some("connected")
        })
        .await;
        uplink_until(&sim, &sensor(), &reading(7, 2150, 55), "temp", || {
            val(&h, "c1/d1/temp").is_some()
        })
        .await;
        assert_eq!(
            val(&h, "c1/d1/temp"),
            Some(Value::Float(21.5)),
            "{flavor:?}"
        );
        assert_eq!(num(val(&h, "c1/d1/temp_raw")), Some(21.5), "{flavor:?}");
        assert_eq!(
            num(val(&h, "c1/d1/rssi")),
            Some(-70.0),
            "{flavor:?}: the best"
        );
        assert_eq!(num(val(&h, "c1/d1/snr")), Some(7.5), "{flavor:?}");
        assert_eq!(
            num(val(&h, "c1/d1/frequency")),
            Some(868_100_000.0),
            "{flavor:?}"
        );
        assert_eq!(num(val(&h, "c1/d1/sf")), Some(7.0), "{flavor:?}");
        assert_eq!(num(val(&h, "c1/d1/f_cnt")), Some(7.0), "{flavor:?}");
        match flavor {
            Flavor::ThingPark => assert_eq!(num(val(&h, "c1/d1/battery")), Some(90.0)),
            Flavor::Loriot => assert_eq!(num(val(&h, "c1/d1/battery")), Some(100.0)),
            _ => assert_eq!(val(&h, "c1/d1/battery"), None),
        }
        let tok = || Some(h.ptok(Perm::Write));
        let a = h.set("c1/d1/cmd", "01 ff", tok()).await;
        assert_eq!(status(&a), Some(Status::Ok), "{flavor:?}: {:?}", a.err);
        wait("sim got it", || !sim.downlinks().is_empty()).await;
        let d = sim.downlinks().remove(0);
        assert_eq!(
            (d.f_port, d.data.clone()),
            (10, vec![1, 0xff]),
            "{flavor:?}"
        );
        match flavor {
            Flavor::Helium => assert_eq!(d.topic, "helium/sensor-1/tx", "the id from the uplink"),
            Flavor::ThingPark => assert_eq!(d.topic, "mqtt/things/0101010101010101/downlink"),
            _ => {}
        }
        if flavor != Flavor::Helium {
            wait(&format!("{flavor:?} sent"), || {
                val(&h, "c1/d1/downlink_state") == Some(Value::UInt(1))
            })
            .await;
        }
        // an object for a codec: ThingPark's driver takes it, the others
        // have none
        let a = h.set("c1/d1/obj", r#"{"interval": 600}"#, tok()).await;
        if flavor == Flavor::ThingPark {
            assert_eq!(status(&a), Some(Status::Ok), "{:?}", a.err);
            wait("object", || sim.downlinks().len() == 2).await;
            assert_eq!(
                sim.downlinks().remove(1).object,
                Some(json!({"interval": 600}))
            );
        } else {
            assert_ne!(status(&a), Some(Status::Ok), "{flavor:?}: no codec");
        }
        h.stop().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_loriot_token_fails_the_connection() {
    let sim = Sim::start(Flavor::Loriot, Some(("", PASS))).await.unwrap();
    let h = H::start(tree(
        &sim,
        &Flavor::Loriot,
        &[("token", "wrong".into())],
        d1("0101010101010101", &[], map(&[("rssi", pt("rssi", &[]))])),
    ))
    .await;
    wait("failed", || state(&h, "c1").as_deref() == Some("failed")).await;
    let err = val(&h, "c1/error");
    assert!(
        matches!(&err, Some(Value::Str(e)) if e.contains("401") && !e.contains("wrong")),
        "{err:?}"
    );
    h.stop().await;
}

/// ChirpStack with `marshaler = "protobuf"`: the same points, downlinks
/// and states.
#[tokio::test(flavor = "multi_thread")]
async fn chirpstack_in_protobuf() {
    let sim = Sim::start(chirpstack(), Some((USER, PASS))).await.unwrap();
    sim.set_protobuf(true);
    let flavor = chirpstack();
    let h = H::start(tree(
        &sim,
        &flavor,
        &[("marshaler", "protobuf".into())],
        d1("0101010101010101", &[], sensor_points()),
    ))
    .await;
    wait("connected", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    uplink_until(&sim, &sensor(), &reading(7, 2150, 55), "temp", || {
        val(&h, "c1/d1/temp").is_some()
    })
    .await;
    assert_eq!(val(&h, "c1/d1/temp"), Some(Value::Float(21.5)));
    assert_eq!(val(&h, "c1/d1/flag"), Some(Value::Bool(false)));
    assert_eq!(num(val(&h, "c1/d1/temp_raw")), Some(21.5));
    assert_eq!(num(val(&h, "c1/d1/rssi")), Some(-70.0));
    assert_eq!(num(val(&h, "c1/d1/snr")), Some(7.5));
    assert_eq!(num(val(&h, "c1/d1/f_cnt")), Some(7.0));
    let tok = || Some(h.ptok(Perm::Write));
    let a = h.set("c1/d1/interval", 600u64, tok()).await;
    assert_eq!(status(&a), Some(Status::Ok), "{:?}", a.err);
    wait("sim got it", || !sim.downlinks().is_empty()).await;
    let d = sim.downlinks().remove(0);
    assert_eq!(
        (d.f_port, d.data.clone(), d.confirmed),
        (11, vec![0x02, 0x58], true)
    );
    wait("acknowledged", || {
        val(&h, "c1/d1/downlink_state") == Some(Value::UInt(2))
    })
    .await;
    // a JSON body on a protobuf connection is unreadable, not a crash
    sim.raw(&sim.topic(&sensor(), "up"), b"{\"fPort\": 1}")
        .await
        .unwrap();
    wait_async("unreadable", async || {
        let (st, v, _) = act(&h, "c1", "connection_info", map(&[]), Perm::Read).await;
        st == Some(Status::Ok) && v.is_some_and(|v| field(&v, "unreadable") != &Value::UInt(0))
    })
    .await;
    h.stop().await;
}

const API_KEY: &str = "NNSXS.SIMKEY";

fn cfg_of(m: &Option<wyrm_core::NodeMeta>, k: &str) -> Option<Value> {
    m.as_ref()?.cfg.as_ref()?.get(k).cloned()
}

/// ChirpStack's REST API: list the application's devices, add those the
/// tree lacks, create one on the server (with its key) and in the tree.
#[tokio::test(flavor = "multi_thread")]
async fn chirpstack_devices_from_its_api() {
    use wyrm_link_lorawan::sim_api::{ApiDevice, ApiSim};
    let sim = Sim::start(chirpstack(), Some((USER, PASS))).await.unwrap();
    let api = ApiSim::start(
        API_KEY,
        vec![
            ApiDevice::new("0101010101010101", "", "Sensor 1", "app1"),
            ApiDevice::new("0202020202020202", "", "Sensor 2", "app1"),
            ApiDevice::new("0303030303030303", "", "Sensor 3", "app1"),
            ApiDevice::new("0909090909090909", "", "Elsewhere", "app2"),
        ],
    )
    .await
    .unwrap();
    let flavor = chirpstack();
    let points = map(&[("temp", pt("decoded.temperature", &[]))]);
    let h = H::start(tree(
        &sim,
        &flavor,
        &[("api_url", api.url().into()), ("api_key", API_KEY.into())],
        d1("0101010101010101", &[], points),
    ))
    .await;
    wait("connected", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    // the device of the tree claims its EUI on its polls
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let (st, v, msg) = act(&h, "c1", "lns_devices", map(&[]), Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let list = rows(v);
    assert_eq!(list.len(), 3, "{list:?}");
    assert_eq!(field(&list[1], "eui"), &Value::from("0202020202020202"));
    assert_eq!(field(&list[1], "name"), &Value::from("Sensor 2"));
    // read is not enough: the whole application
    let (st, _, _) = act(&h, "c1", "lns_devices", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::PermissionDenied));
    // another application by its id
    let (st, v, msg) = act(
        &h,
        "c1",
        "lns_devices",
        map(&[("application_id", "app2".into())]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert_eq!(rows(v).len(), 1);

    let (st, v, msg) = act(
        &h,
        "c1",
        "import_devices",
        map(&[("expect_s", Value::UInt(600))]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    assert_eq!(field(&v, "found"), &Value::UInt(3));
    assert_eq!(field(&v, "queued"), &Value::UInt(2));
    assert_eq!(field(&v, "skipped"), &Value::UInt(1));
    let new = "c1/eui-0202020202020202";
    wait_async("imported", async || h.meta(new).await.1.is_some()).await;
    wait_async("imported too", async || {
        h.meta("c1/eui-0303030303030303").await.1.is_some()
    })
    .await;
    let m = h.meta(new).await.1;
    let attr = m.as_ref().and_then(|m| m.attr.clone()).unwrap_or_default();
    assert_eq!(
        attr.get("display"),
        Some(&Value::from("Sensor 2")),
        "{attr:?}"
    );
    assert_eq!(cfg_of(&m, "device"), Some(Value::from("0202020202020202")));
    assert_eq!(cfg_of(&m, "expect_s"), Some(Value::UInt(600)));
    assert!(
        h.meta("c1/eui-0101010101010101").await.1.is_none(),
        "not twice"
    );
    // its uplinks reach it
    uplink_until(
        &sim,
        &Device::new("0202020202020202", "s2", "Sensor 2"),
        &reading(1, 2000, 50),
        "imported device's uplink",
        || state(&h, new).as_deref() == Some("connected"),
    )
    .await;

    // a device made on the server, its key passed on, and here
    let key = "000102030405060708090a0b0c0d0e0f";
    let args = map(&[
        ("dev_eui", "0A0A0A0A0A0A0A0A".into()),
        ("name", "Made here".into()),
        ("device_profile_id", "profile-9".into()),
        ("app_key", key.into()),
    ]);
    let (st, v, msg) = act(&h, "c1", "create_lns_device", args.clone(), Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert_eq!(field(&v.unwrap(), "added"), &Value::Bool(true));
    let made = api.devices();
    let d = made.iter().find(|d| d.eui == "0a0a0a0a0a0a0a0a").unwrap();
    assert_eq!(
        (d.application.as_str(), d.profile.as_str()),
        ("app1", "profile-9")
    );
    assert_eq!(
        api.keys().get("0a0a0a0a0a0a0a0a").map(String::as_str),
        Some(key)
    );
    wait_async("created", async || {
        h.meta("c1/eui-0a0a0a0a0a0a0a0a").await.1.is_some()
    })
    .await;
    // the key is in no node and no answer
    let m = h.meta("c1/eui-0a0a0a0a0a0a0a0a").await.1;
    assert!(!format!("{m:?}").contains(key));
    // a second time: the server has it
    let (st, _, msg) = act(&h, "c1", "create_lns_device", args, Perm::Config).await;
    assert_ne!(st, Some(Status::Ok));
    assert!(msg.contains("409") && !msg.contains(key), "{msg}");
    // a bad key is refused before anything is sent
    let before = api.requests().len();
    let (st, _, _) = act(
        &h,
        "c1",
        "create_lns_device",
        map(&[
            ("dev_eui", "0B0B0B0B0B0B0B0B".into()),
            ("name", "x".into()),
            ("device_profile_id", "p".into()),
            ("app_key", "12".into()),
        ]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::InvalidParameter));
    assert_eq!(api.requests().len(), before);
    assert_eq!(api.refused(), 0);
    h.stop().await;
}

/// The Things Stack's API: pages of 100, devices named by their ids.
#[tokio::test(flavor = "multi_thread")]
async fn the_things_stack_devices_from_its_api() {
    use wyrm_link_lorawan::sim_api::{ApiDevice, ApiSim};
    let sim = Sim::start(ttn(), Some(("app1@ttn", PASS))).await.unwrap();
    let devices = (0..120u32)
        .map(|i| {
            ApiDevice::new(
                &format!("{i:016x}"),
                &format!("dev-{i}"),
                &format!("Device {i}"),
                "app1",
            )
        })
        .collect();
    let api = ApiSim::start(API_KEY, devices).await.unwrap();
    let h = H::start(tree(
        &sim,
        &ttn(),
        &[("api_url", api.url().into()), ("api_key", API_KEY.into())],
        // a device of the tree claims its id by polling: it has a point
        d1("dev-0", &[], map(&[("rssi", pt("rssi", &[]))])),
    ))
    .await;
    wait("connected", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let (st, v, msg) = act(&h, "c1", "lns_devices", map(&[]), Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let list = rows(v);
    assert_eq!(list.len(), 120);
    assert_eq!(field(&list[119], "device_id"), &Value::from("dev-119"));
    let pages: Vec<String> = api
        .requests()
        .into_iter()
        .filter(|r| r.starts_with("GET /api/v3/applications/app1/devices?"))
        .collect();
    assert_eq!(pages.len(), 2, "{pages:?}");
    let (st, v, msg) = act(&h, "c1", "import_devices", map(&[]), Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    assert_eq!(field(&v, "queued"), &Value::UInt(119));
    wait_async("imported", async || h.meta("c1/dev-7").await.1.is_some()).await;
    let m = h.meta("c1/dev-7").await.1;
    assert_eq!(cfg_of(&m, "device"), Some(Value::from("dev-7")));
    assert!(h.meta("c1/dev-0").await.1.is_none(), "d1 has dev-0");
    // creating is ChirpStack's only
    let actions = h.meta("c1").await.1.and_then(|m| m.actions).unwrap();
    assert!(actions.contains_key("lns_devices"));
    assert!(!actions.contains_key("create_lns_device"));
    h.stop().await;
}

/// A wrong API key: refused, and the key in no error.
#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_api_key_is_refused() {
    use wyrm_link_lorawan::sim_api::ApiSim;
    let sim = Sim::start(chirpstack(), Some((USER, PASS))).await.unwrap();
    let api = ApiSim::start(API_KEY, Vec::new()).await.unwrap();
    let h = H::start(tree(
        &sim,
        &chirpstack(),
        &[
            ("api_url", api.url().into()),
            ("api_key", "WRONG.KEY".into()),
        ],
        map(&[]),
    ))
    .await;
    wait("connected", || {
        state(&h, "c1").as_deref() == Some("connected")
    })
    .await;
    let (st, _, msg) = act(&h, "c1", "lns_devices", map(&[]), Perm::Config).await;
    assert_eq!(st, Some(Status::PermissionDenied), "{msg}");
    assert!(msg.contains("401") && !msg.contains("WRONG"), "{msg}");
    assert_eq!(api.refused(), 1);
    h.stop().await;
}

#[test]
fn an_api_key_never_goes_in_plaintext_off_loopback() {
    use wyrm_link_sdk::driver::Params;
    let base = |extra: &[(&str, Value)]| {
        let mut kv = vec![
            ("host", Value::from("127.0.0.1")),
            ("username", "u".into()),
            ("tls", Value::Bool(false)),
        ];
        kv.extend_from_slice(extra);
        map(&kv)
    };
    let kind = "chirpstack_connection";
    let ok = |c: &Value| wyrm_link_lorawan::Conn::from_kind_value(kind, c).is_ok();
    assert!(ok(&base(&[])));
    assert!(ok(&base(&[
        ("api_url", "https://lns.example.com:8090".into()),
        ("api_key", "k".into()),
    ])));
    assert!(!ok(&base(&[
        ("api_url", "http://lns.example.com:8090".into()),
        ("api_key", "k".into()),
    ])));
    assert!(!ok(&base(&[("api_url", "https://lns.example.com".into())])));
    assert!(!ok(&base(&[("api_key", "k".into())])));
    assert!(!ok(&base(&[
        ("api_url", "https://lns.example.com/?x=1".into()),
        ("api_key", "k".into()),
    ])));
}
