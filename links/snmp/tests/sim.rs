//! The SNMP driver against its in-process agent, through the real wire
//! format (`TestHarness`: in-memory Zenoh session, UDP on loopback). Every test runs with the
//! driver compiled in and with the driver as a WebAssembly component (ADR 0086), from one body.
//! The component is built here; its tests skip when the target wasm32-unknown-unknown is missing.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use std::sync::{Arc, Mutex};
use std::time::Duration;
use wyrm_core::{Perm, Quality, Sample, Status, TypeCode, Value};
use wyrm_link_sdk::driver::{NodeState, Tree};
use wyrm_link_sdk::{Link, Secret, TestHarness};
use wyrm_link_snmp::ber::{Oid, SnmpValue};
use wyrm_link_snmp::sim::Forge;
use wyrm_link_snmp::{sim, Snmp};
use wyrm_link_wasm::driver::DriverConfig;
use wyrm_link_wasm::DriverLink;
use wyrm_wasm_host::NetPolicy;

#[path = "component/mod.rs"]
mod component;

/// The driver in one of its forms.
trait Form {
    type L: Link;
    /// ICMP "port unreachable" ends a connection of this form (`ConnectionRefused`). The host
    /// tells a component nothing of it: the agent is silent.
    const REFUSED: bool;
    /// The params of a link with this tree, whose agents are on `ports` of loopback; `None`: the
    /// form cannot run here.
    fn config(tree: Tree, ports: &[u16]) -> Option<<Self::L as Link>::Config>;
}

type H<F> = TestHarness<<F as Form>::L>;

/// The driver compiled in.
struct Native;

impl Form for Native {
    type L = Snmp;
    const REFUSED: bool = true;
    fn config(tree: Tree, _ports: &[u16]) -> Option<Tree> {
        Some(tree)
    }
}

/// The driver as a component.
struct Component;

impl Form for Component {
    type L = DriverLink;
    const REFUSED: bool = false;
    fn config(tree: Tree, ports: &[u16]) -> Option<DriverConfig> {
        // loopback needs an entry of `net` beside the typed address
        let of = |p: &u16| [format!("udp:127.0.0.1:{p}"), format!("udp:[::1]:{p}")];
        let net: Vec<String> = ports.iter().flat_map(of).collect();
        component::package().map(|p| DriverConfig {
            component: p.into(),
            memory_mb: 16,
            call_ms: 2000,
            net: NetPolicy::parse(&net.join(",")).expect("net"),
            serial: Default::default(),
            opener: Default::default(),
            tree,
        })
    }
}

/// Each test in both forms.
macro_rules! both_forms {
    ($($test:ident,)*) => {
        mod native {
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

both_forms! {
    conversions_of_every_type,
    batches_of_max_varbinds_and_getbulk_columns,
    point_errors_are_isolated,
    a_malformed_value_fails_its_point_only,
    a_request_without_an_answer_fails_its_points_only,
    writes_and_read_back,
    rates_wrap_and_start_again,
    silent_agent_degrades_quality,
    a_late_reply_is_never_taken,
    the_bookkeeping_of_dropped_replies_is_bounded,
    a_flood_does_not_hold_the_discovery,
    strangers_do_not_hold_a_request,
    unreachable_agent_then_reconnect,
    localhost_reaches_an_ipv4_agent,
    an_ipv6_only_agent_is_reached_after_ipv4,
    wrong_community_is_silence,
    device_community_override,
    authorization_error_fails_the_device,
    v3_users_read_and_write,
    v3_refusals_are_clear,
    a_stale_v3_reply_is_never_taken,
    a_v3_reply_with_a_bad_mac_is_never_taken,
    an_unauthenticated_v3_reply_is_never_taken,
    a_v3_reply_without_privacy_to_an_authpriv_request_is_never_taken,
    a_plain_v3_reply_flagged_private_is_never_taken,
    a_v3_reply_from_another_engine_is_never_taken,
    a_late_v3_reply_is_never_taken,
    a_replay_after_a_forced_reconnect_is_refused,
    an_agent_without_the_time_check_still_opens,
    a_pinned_engine_id_refuses_any_other,
    reset_engine_clock_after_the_agent_lost_its_boots,
    rediscovery_is_rate_limited,
    an_unknown_engine_report_for_the_known_engine_keeps_the_connection,
    an_unknown_v3_context_is_named,
    v3_time_window_resync,
    walk_action,
    add_bounds_and_secrets,
}

/// The ports of the connections in `tree`.
fn ports(tree: &Tree) -> Vec<u16> {
    let Value::Map(top) = &tree.0 else {
        return Vec::new();
    };
    let Some(Value::Map(conns)) = top.get("connections") else {
        return Vec::new();
    };
    let port = |c: &Value| match c {
        Value::Map(c) => u16::try_from(c.get("port")?.as_f64()? as u64).ok(),
        _ => None,
    };
    conns.values().filter_map(port).collect()
}

async fn start<F: Form>(tree: Tree) -> H<F> {
    let ports = ports(&tree);
    H::<F>::start(F::config(tree, &ports).expect("the form runs here")).await
}

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

fn with(base: &[(&str, Value)], extra: &[(&str, Value)]) -> Value {
    let mut kv: Vec<(&str, Value)> = base.to_vec();
    for (k, v) in extra {
        kv.retain(|(n, _)| n != k);
        kv.push((k, v.clone()));
    }
    map(&kv)
}

/// A scalar point polled every 50 ms.
fn scalar(oid: &str, extra: &[(&str, Value)]) -> Value {
    with(
        &[("oid", oid.into()), ("poll_s", Value::Float(0.05))],
        extra,
    )
}

/// A table cell polled every 50 ms.
fn cell(column: &str, index: &str, extra: &[(&str, Value)]) -> Value {
    with(
        &[
            ("oid", column.into()),
            ("kind", "table_column".into()),
            ("index", index.into()),
            ("poll_s", Value::Float(0.05)),
        ],
        extra,
    )
}

const IF_DESCR: &str = "1.3.6.1.2.1.2.2.1.2";
const IF_SPEED: &str = "1.3.6.1.2.1.2.2.1.5";
const IF_PHYS: &str = "1.3.6.1.2.1.2.2.1.6";
const IF_IN: &str = "1.3.6.1.2.1.2.2.1.10";
const IF_HC_IN: &str = "1.3.6.1.2.1.31.1.1.1.6";
const SYS_DESCR: &str = "1.3.6.1.2.1.1.1.0";
const SYS_OBJECT_ID: &str = "1.3.6.1.2.1.1.2.0";
const SYS_UPTIME: &str = "1.3.6.1.2.1.1.3.0";
const SYS_CONTACT: &str = "1.3.6.1.2.1.1.4.0";
const SYS_NAME: &str = "1.3.6.1.2.1.1.5.0";

fn t(n: u32) -> String {
    format!("1.3.6.1.4.1.64999.1.{n}.0")
}

/// v2c connection params on the agent at `port`.
fn v2c(port: u16, extra: &[(&'static str, Value)]) -> Vec<(&'static str, Value)> {
    let mut c = vec![
        ("kind", Value::from("snmp_v2c")),
        ("host", "127.0.0.1".into()),
        ("port", Value::UInt(port.into())),
        ("community", "public".into()),
        ("timeout_ms", Value::UInt(200)),
        ("retries", Value::UInt(0)),
    ];
    for (k, v) in extra {
        c.retain(|(n, _)| n != k);
        c.push((k, v.clone()));
    }
    c
}

/// v3 connection params for `user` (passphrases `<user>-pass`).
fn v3(port: u16, user: &str, auth: &str, privp: &str) -> Vec<(&'static str, Value)> {
    let pass = format!("{user}-pass");
    vec![
        ("kind", Value::from("snmp_v3")),
        ("host", "127.0.0.1".into()),
        ("port", Value::UInt(port.into())),
        ("user", user.into()),
        ("auth_protocol", auth.into()),
        ("auth_passphrase", pass.clone().into()),
        ("priv_protocol", privp.into()),
        ("priv_passphrase", pass.into()),
        ("timeout_ms", Value::UInt(500)),
        ("retries", Value::UInt(0)),
    ]
}

/// `c1/d1` with connection params `conn`, device params `dev` and `points`.
fn tree(conn: &[(&str, Value)], dev: &[(&str, Value)], points: Value) -> Tree {
    let mut d: Vec<(&str, Value)> = vec![("ping_s", Value::Float(0.1))];
    d.extend_from_slice(dev);
    d.push(("points", points));
    let mut c = conn.to_vec();
    c.push(("devices", map(&[("d1", map(&d))])));
    Tree(map(&[("connections", map(&[("c1", map(&c))]))]))
}

fn state<L: Link>(h: &TestHarness<L>, base: &str) -> Option<String> {
    match h.ctx().last(&format!("{base}/status"))?.v {
        Value::UInt(i) => NodeState::NAMES.get(i as usize).map(|s| (*s).to_owned()),
        _ => None,
    }
}

fn error<L: Link>(h: &TestHarness<L>, base: &str) -> Option<String> {
    match h.ctx().last(&format!("{base}/error"))?.v {
        Value::Str(s) => Some(s),
        _ => None,
    }
}

fn val<L: Link>(h: &TestHarness<L>, p: &str) -> Option<Value> {
    h.ctx().last(&format!("c1/d1/{p}")).map(|s| s.v)
}

fn qual<L: Link>(h: &TestHarness<L>, p: &str) -> Option<Quality> {
    h.ctx().last(&format!("c1/d1/{p}")).map(|s| s.q)
}

async fn wait(what: &str, mut f: impl FnMut() -> bool) {
    // Generous: the workspace suite runs many sessions in parallel.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while !f() {
        assert!(tokio::time::Instant::now() < deadline, "timeout: {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn status(a: &wyrm_core::Attachment) -> Option<Status> {
    match a.status? {
        wyrm_core::status::StatusCode::Known(s) => Some(s),
        _ => None,
    }
}

/// Every `~val` sample published for `path`, in order.
async fn samples<L: Link>(h: &TestHarness<L>, path: &str) -> Arc<Mutex<Vec<Sample>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s = seen.clone();
    h.session()
        .declare_subscriber(h.key(path, "~val"))
        .callback(move |sample| {
            if let Ok(v) = wyrm_core::codec::from_slice(&sample.payload().to_bytes()) {
                s.lock().unwrap().push(v);
            }
        })
        .background()
        .await
        .expect("subscriber");
    seen
}

/// Invoke `action` on `path` with a token of `perm`.
async fn act<L: Link>(
    h: &TestHarness<L>,
    path: &str,
    action: &str,
    args: Value,
    perm: Perm,
) -> (Option<Status>, Option<Value>) {
    let mut r = h.invoke(path, action, args, Some(h.ptok(perm))).await;
    assert_eq!(r.len(), 1, "{path} {action}: one reply");
    let r = r.remove(0);
    (status(&r.att), r.value())
}

async fn conversions_of_every_type<F: Form>() {
    let (addr, _agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let points = map(&[
        ("descr", scalar(SYS_DESCR, &[])),
        ("objid", scalar(SYS_OBJECT_ID, &[("conv", "string".into())])),
        (
            "uptime",
            scalar(SYS_UPTIME, &[("conv", "timeticks_s".into())]),
        ),
        (
            "temp",
            scalar(
                &t(1),
                &[
                    ("conv", "gauge".into()),
                    ("scale", Value::Float(0.5)),
                    ("offset", Value::Float(10.0)),
                    ("unit", "°C".into()),
                ],
            ),
        ),
        ("gauge", scalar(&t(2), &[("conv", "gauge".into())])),
        ("ip", scalar(&t(3), &[("conv", "ip".into())])),
        ("ticks", scalar(&t(4), &[("conv", "timeticks_s".into())])),
        ("opaque", scalar(&t(5), &[])),
        ("c64", scalar(&t(6), &[("conv", "counter64".into())])),
        ("hex", scalar(&t(7), &[])),
        ("ifdescr", cell(IF_DESCR, "2", &[])),
        ("speed", cell(IF_SPEED, "1", &[("conv", "gauge".into())])),
        ("mac", cell(IF_PHYS, "3", &[("conv", "mac".into())])),
        ("in2", cell(IF_IN, "2", &[("conv", "counter32".into())])),
        ("hcin", cell(IF_HC_IN, "2", &[("conv", "counter64".into())])),
    ]);
    let h = start::<F>(tree(&v2c(addr.port(), &[]), &[], points)).await;
    wait("all values", || {
        ["descr", "uptime", "c64", "hcin", "mac", "opaque"]
            .iter()
            .all(|p| val(&h, p).is_some())
    })
    .await;
    assert_eq!(val(&h, "descr"), Some(Value::from("WYRM SNMP simulator")));
    assert_eq!(val(&h, "objid"), Some(Value::from("1.3.6.1.4.1.64999")));
    assert!(matches!(val(&h, "uptime"), Some(Value::Float(s)) if (0.0..60.0).contains(&s)));
    assert_eq!(val(&h, "temp"), Some(Value::Float(-10.0)));
    assert_eq!(val(&h, "gauge"), Some(Value::UInt(650)));
    assert_eq!(val(&h, "ip"), Some(Value::from("192.0.2.1")));
    assert_eq!(val(&h, "ticks"), Some(Value::Float(123.45)));
    assert_eq!(val(&h, "opaque"), Some(Value::Bytes(vec![1, 2])));
    assert_eq!(val(&h, "c64"), Some(Value::UInt(u64::MAX - 1)));
    assert_eq!(val(&h, "hex"), Some(Value::from("de:ad:be:ef")));
    assert_eq!(val(&h, "ifdescr"), Some(Value::from("eth1")));
    assert_eq!(val(&h, "speed"), Some(Value::UInt(1_000_000_000)));
    assert_eq!(val(&h, "mac"), Some(Value::from("02:00:00:00:00:03")));
    assert_eq!(val(&h, "in2"), Some(Value::UInt(2000)));
    assert_eq!(val(&h, "hcin"), Some(Value::UInt(20_000_000_000)));
    let (_, m) = h.meta("c1/d1/temp").await;
    let m = m.unwrap();
    assert_eq!(m.ty, Some(TypeCode::Number));
    assert!(format!("{:?}", m.unit).contains("°C"));
    let (_, m) = h.meta("c1/d1/descr").await;
    assert_eq!(m.unwrap().ty, Some(TypeCode::Dynamic));
    let (_, m) = h.meta("c1/d1/mac").await;
    assert_eq!(m.unwrap().ty, Some(TypeCode::String));
    h.stop().await;
}

/// Scalars go in GETs of at most `max_varbinds`; table cells by GETBULK.
async fn batches_of_max_varbinds_and_getbulk_columns<F: Form>() {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let slow = [("poll_s", Value::Float(0.3))];
    let mut pts: Vec<(String, Value)> = (1..=7)
        .map(|n| (format!("t{n}"), scalar(&t(n), &slow)))
        .collect();
    for row in 1..=4 {
        pts.push((format!("d{row}"), cell(IF_DESCR, &row.to_string(), &slow)));
    }
    let refs: Vec<(&str, Value)> = pts.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    let h = start::<F>(tree(
        &v2c(addr.port(), &[]),
        &[
            ("ping", Value::Bool(false)),
            ("max_varbinds", Value::UInt(3)),
            ("max_repetitions", Value::UInt(10)),
        ],
        map(&refs),
    ))
    .await;
    wait("all polled", || {
        (1..=7).all(|n| val(&h, &format!("t{n}")).is_some())
            && (1..=4).all(|r| val(&h, &format!("d{r}")).is_some())
    })
    .await;
    assert_eq!(val(&h, "d4"), Some(Value::from("eth3")));
    let gets = agent.lock().unwrap().gets.clone();
    // the open probe (1 varbind), then per poll: GETs of 3, 3, 1 and one GETBULK
    assert_eq!(gets[0], 1, "probe");
    let per_poll = &gets[1..5];
    assert_eq!(per_poll, [3, 3, 1, -1], "{gets:?}");
    assert!(gets.iter().all(|n| *n <= 3), "{gets:?}");
    h.stop().await;
}

/// `noSuchObject`, `noSuchInstance`, a missing row, `genErr` on one OID and
/// a conversion that does not fit fail their point only; `tooBig` splits.
async fn point_errors_are_isolated<F: Form>() {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    {
        let mut a = agent.lock().unwrap();
        a.gen_err = Some(Oid::parse(&t(4)).unwrap());
        a.max_varbinds = Some(2);
    }
    let points = map(&[
        ("ok", scalar(SYS_NAME, &[])),
        ("ok2", scalar(&t(2), &[])),
        ("ok3", scalar(&t(3), &[])),
        ("noobj", scalar("1.3.6.1.2.1.99.1.0", &[])),
        ("noinst", scalar("1.3.6.1.2.1.1.4.7", &[])),
        ("generr", scalar(&t(4), &[])),
        ("wrongconv", scalar(SYS_NAME, &[("conv", "mac".into())])),
        ("norow", cell(IF_DESCR, "9", &[])),
        ("row1", cell(IF_DESCR, "1", &[])),
    ]);
    let h = start::<F>(tree(&v2c(addr.port(), &[]), &[], points)).await;
    wait("good values", || {
        val(&h, "ok") == Some(Value::from("sim"))
            && val(&h, "ok2").is_some()
            && val(&h, "ok3").is_some()
            && val(&h, "row1") == Some(Value::from("eth0"))
    })
    .await;
    for p in ["noobj", "noinst", "generr", "wrongconv", "norow"] {
        wait(p, || qual(&h, p) == Some(Quality::Bad)).await;
    }
    for p in ["ok", "ok2", "ok3", "row1"] {
        assert_eq!(qual(&h, p), Some(Quality::Good), "{p}");
    }
    assert_eq!(state(&h, "c1/d1").as_deref(), Some("connected"));
    h.stop().await;
}

/// A diagnostics counter of `c1` (published when `~meta` is read).
async fn diag<L: Link>(h: &TestHarness<L>, name: &str) -> u64 {
    h.meta("c1").await;
    match h.ctx().last(&format!("c1/{name}")).map(|s| s.v) {
        Some(Value::UInt(x)) => x,
        _ => 0,
    }
}

/// `attr.warning` of the connection's `status` leaf.
async fn warning<L: Link>(h: &TestHarness<L>, conn: &str) -> Option<String> {
    let (_, meta) = h.meta(&format!("{conn}/status")).await;
    match meta.and_then(|m| m.attr_value("warning").cloned()) {
        Some(Value::Str(s)) => Some(s),
        _ => None,
    }
}

/// Wait until the diagnostics counter `name` of `c1` is at least `n`.
async fn wait_diag<L: Link>(h: &TestHarness<L>, name: &str, n: u64) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while diag(h, name).await < n {
        assert!(tokio::time::Instant::now() < deadline, "{name} >= {n}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// One varbind whose value does not fit its type (an INTEGER of no
/// octets) fails that point only: the other points of the same GET keep
/// their values, the device stays connected, and nothing is counted as a
/// late or undecodable reply.
async fn a_malformed_value_fails_its_point_only<F: Form>() {
    let (addr, _agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let points = map(&[
        ("a", scalar(SYS_NAME, &[])),
        ("broken", scalar(&t(9), &[])),
        ("c", scalar(&t(2), &[])),
    ]);
    let h = start::<F>(tree(&v2c(addr.port(), &[]), &[], points)).await;
    wait("good values", || {
        val(&h, "a") == Some(Value::from("sim")) && val(&h, "c") == Some(Value::UInt(650))
    })
    .await;
    wait("broken is bad", || qual(&h, "broken") == Some(Quality::Bad)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    for p in ["a", "c"] {
        assert_eq!(qual(&h, p), Some(Quality::Good), "{p}");
    }
    assert_eq!(state(&h, "c1/d1").as_deref(), Some("connected"));
    assert_eq!(diag(&h, "late_replies").await, 0, "no late reply");
    assert_eq!(
        diag(&h, "undecodable_replies").await,
        0,
        "nothing undecodable"
    );
    h.stop().await;
}

/// An agent that never answers a request for one OID (a hung MIB handler)
/// while it answers the others: that point goes `uncertain/stale`, then
/// `bad/comm_fail`; the points of the other requests stay good, and the
/// device stays connected.
async fn a_request_without_an_answer_fails_its_points_only<F: Form>() {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let points = map(&[
        ("p1", scalar(&t(1), &[])),
        ("p2", scalar(&t(2), &[])),
        ("p3", scalar(&t(3), &[])),
    ]);
    let h = start::<F>(tree(
        &v2c(addr.port(), &[]),
        &[
            ("max_varbinds", Value::UInt(1)),
            ("ping", Value::Bool(false)),
        ],
        points,
    ))
    .await;
    wait("good", || {
        ["p1", "p2", "p3"]
            .iter()
            .all(|p| qual(&h, p) == Some(Quality::Good))
    })
    .await;
    let p2 = samples(&h, "c1/d1/p2").await;
    let p3 = samples(&h, "c1/d1/p3").await;
    for hung in [t(1), t(2)] {
        agent.lock().unwrap().hang = Some(Oid::parse(&hung).unwrap());
        let p = if hung == t(1) { "p1" } else { "p2" };
        wait("hung point bad", || qual(&h, p) == Some(Quality::Bad)).await;
        assert_eq!(state(&h, "c1/d1").as_deref(), Some("connected"));
        agent.lock().unwrap().hang = None;
        wait("hung point good again", || {
            qual(&h, p) == Some(Quality::Good)
        })
        .await;
        if hung == t(1) {
            assert!(
                p2.lock().unwrap().iter().all(|s| s.q == Quality::Good),
                "p2 stayed good"
            );
        }
        assert!(
            p3.lock().unwrap().iter().all(|s| s.q == Quality::Good),
            "p3 stayed good"
        );
    }
    h.stop().await;
}

/// SET is a request/response; the value comes from the read-back.
async fn writes_and_read_back<F: Form>() {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let wr = ("writable", Value::Bool(true));
    let points = map(&[
        (
            "contact",
            scalar(
                SYS_CONTACT,
                &[
                    wr.clone(),
                    ("conv", "string".into()),
                    ("set_type", "octet_string".into()),
                ],
            ),
        ),
        (
            "temp",
            scalar(
                &t(1),
                &[
                    wr.clone(),
                    ("conv", "gauge".into()),
                    ("scale", Value::Float(0.5)),
                    ("offset", Value::Float(10.0)),
                ],
            ),
        ),
        (
            "limit",
            scalar(&t(2), &[wr.clone(), ("set_type", "gauge32".into())]),
        ),
        // the agent's sysName is read-only: notWritable
        (
            "name",
            scalar(SYS_NAME, &[wr.clone(), ("set_type", "octet_string".into())]),
        ),
        // an INTEGER object written as Gauge32: wrongType
        (
            "wrongtype",
            scalar(&t(1), &[wr.clone(), ("set_type", "gauge32".into())]),
        ),
        ("ro", scalar(SYS_DESCR, &[])),
    ]);
    let h = start::<F>(tree(&v2c(addr.port(), &[]), &[], points)).await;
    wait("polled", || {
        val(&h, "contact").is_some() && val(&h, "limit").is_some()
    })
    .await;
    let w = || Some(h.ptok(Perm::Write));
    let att = h.set("c1/d1/contact", "noc@example.net", w()).await;
    assert_eq!(status(&att), Some(Status::Ok));
    wait("contact read back", || {
        val(&h, "contact") == Some(Value::from("noc@example.net"))
    })
    .await;
    // 30 °C = (30 - 10) / 0.5 = 40 on the wire
    let att = h.set("c1/d1/temp", 30.0, w()).await;
    assert_eq!(status(&att), Some(Status::Ok));
    assert_eq!(
        agent.lock().unwrap().get(&Oid::parse(&t(1)).unwrap().0),
        Some(SnmpValue::Integer(40))
    );
    wait("temp read back", || {
        val(&h, "temp") == Some(Value::Float(30.0))
    })
    .await;
    let att = h.set("c1/d1/limit", 700u64, w()).await;
    assert_eq!(status(&att), Some(Status::Ok));
    wait("limit", || val(&h, "limit") == Some(Value::UInt(700))).await;
    // refused by the agent, or by the link
    let n = agent.lock().unwrap().sets.len();
    for (p, v) in [
        ("name", Value::from("x")),
        ("wrongtype", Value::UInt(1)),
        ("ro", Value::from("x")),
        ("limit", Value::Int(-1)),
    ] {
        let att = h.set(&format!("c1/d1/{p}"), v, w()).await;
        assert_ne!(status(&att), Some(Status::Ok), "{p}");
    }
    assert_eq!(agent.lock().unwrap().sets.len(), n, "nothing applied");
    assert_eq!(val(&h, "name"), Some(Value::from("sim")));
    h.stop().await;
}

/// `rate_per_s`: no value from the first sample; a Counter32 that wraps
/// gives the true rate, not 4 G/s.
async fn rates_wrap_and_start_again<F: Form>() {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let rate = |extra: &[(&'static str, Value)]| {
        let mut e = vec![
            ("conv", Value::from("rate_per_s")),
            ("poll_s", Value::Float(0.2)),
        ];
        e.extend_from_slice(extra);
        e
    };
    let points = map(&[
        // row 1 starts just below the Counter32 wrap
        ("in1", cell(IF_IN, "1", &rate(&[]))),
        (
            "hc1_bits",
            cell(IF_HC_IN, "1", &rate(&[("scale", Value::Float(8.0))])),
        ),
    ]);
    let h = start::<F>(tree(&v2c(addr.port(), &[]), &[], points)).await;
    let seen = samples(&h, "c1/d1/in1").await;
    // 1000 octets per tick for row 1, a tick every 100 ms: about 10 000 /s
    let ticker = {
        let agent = agent.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(100)).await;
                agent.lock().unwrap().tick(1);
            }
        })
    };
    wait("wrapped", || {
        matches!(
            agent.lock().unwrap().get(&[1, 3, 6, 1, 2, 1, 2, 2, 1, 10, 1]),
            Some(SnmpValue::Counter32(x)) if x < 1_000_000
        )
    })
    .await;
    wait("rates", || {
        seen.lock().unwrap().len() >= 5 && val(&h, "hc1_bits").is_some()
    })
    .await;
    // No spike from the wrap (a wrong wrap is about 4e9 / 0.2 s); a loaded
    // host may miss a tick in one poll window, so only one sample has to
    // be in range.
    let rates: Vec<f64> = seen
        .lock()
        .unwrap()
        .iter()
        .map(|s| match s.v {
            Value::Float(r) => r,
            ref v => panic!("rate {v:?}"),
        })
        .collect();
    assert!(
        rates.iter().all(|r| (0.0..=40_000.0).contains(r)),
        "{rates:?}"
    );
    assert!(
        rates.iter().any(|r| (1000.0..=40_000.0).contains(r)),
        "{rates:?}"
    );
    let Some(Value::Float(bits)) = val(&h, "hc1_bits") else {
        panic!("bits")
    };
    assert!((8000.0..=320_000.0).contains(&bits), "bits {bits}");
    // the agent restarts (sysUpTime goes down): no spike, rates go on
    agent.lock().unwrap().restart();
    let before = seen.lock().unwrap().len();
    wait("rates after restart", || {
        seen.lock().unwrap().len() >= before + 3
    })
    .await;
    for s in seen.lock().unwrap().iter() {
        assert!(matches!(s.v, Value::Float(r) if r <= 40_000.0), "{s:?}");
    }
    ticker.abort();
    h.stop().await;
}

/// No answer: `uncertain/stale`, then `bad/comm_fail` and the device fails.
async fn silent_agent_degrades_quality<F: Form>() {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let points = map(&[("name", scalar(SYS_NAME, &[]))]);
    let h = start::<F>(tree(&v2c(addr.port(), &[]), &[], points)).await;
    wait("good", || qual(&h, "name") == Some(Quality::Good)).await;
    let seen = samples(&h, "c1/d1/name").await;
    agent.lock().unwrap().silent = true;
    wait("bad", || qual(&h, "name") == Some(Quality::Bad)).await;
    assert!(
        seen.lock()
            .unwrap()
            .iter()
            .any(|s| s.q == Quality::Uncertain),
        "uncertain/stale first"
    );
    assert_eq!(val(&h, "name"), Some(Value::from("sim")), "value kept");
    wait("device failed", || {
        state(&h, "c1/d1").as_deref() == Some("failed")
    })
    .await;
    // back again
    agent.lock().unwrap().silent = false;
    wait("good again", || qual(&h, "name") == Some(Quality::Good)).await;
    h.stop().await;
}

/// Held by a test whose simulator sends without end: such tests take turns, because each keeps
/// several cores busy.
static FLOODS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The number in the diagnostics leaf `name` of the connection.
fn count<L: Link>(h: &TestHarness<L>, name: &str) -> u64 {
    match h.ctx().last(&format!("c1/{name}")).map(|s| s.v) {
        Some(Value::UInt(n)) => n,
        _ => 0,
    }
}

/// The diagnostics have a timeout and, in `name`, every message that was dropped for it: more
/// than one operation of a component may tell one by one.
async fn all_drops_are_counted<L: Link>(h: &TestHarness<L>, name: &str) {
    // the leaves are published every 10 s, one after another
    let t0 = std::time::Instant::now();
    while (count(h, "timeouts") == 0 || count(h, name) == 0)
        && t0.elapsed() < Duration::from_secs(15)
    {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let (timeouts, dropped) = (count(h, "timeouts"), count(h, name));
    assert!(
        timeouts > 0,
        "the timeout is counted beside {dropped} {name}"
    );
    let one_by_one = wyrm_driver_api::wire::MAX_OUTCOMES as u64;
    assert!(
        dropped > one_by_one * (timeouts + 1),
        "{dropped} {name}, {timeouts} timeouts"
    );
}

/// Dropped datagrams are counted, not kept, for a timeout of seconds, and the request ends at its
/// own time: the connection stays, and the diagnostics have them all.
async fn the_bookkeeping_of_dropped_replies_is_bounded<F: Form>() {
    let _alone = FLOODS.lock().await;
    for (flood, leaf) in [
        (sim::Flood::Late, "late_replies"),
        (sim::Flood::Garbage, "undecodable_replies"),
    ] {
        let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
        let points = map(&[("name", scalar(SYS_NAME, &[]))]);
        let conn = v2c(addr.port(), &[("timeout_ms", Value::UInt(3000))]);
        let h = start::<F>(tree(&conn, &[], points)).await;
        wait("good", || qual(&h, "name") == Some(Quality::Good)).await;
        agent.lock().unwrap().flood = Some(flood);
        let mut left = false;
        wait("a request timed out", || {
            left |= state(&h, "c1").as_deref() != Some("connected");
            qual(&h, "name").is_some_and(|q| q != Quality::Good)
        })
        .await;
        agent.lock().unwrap().flood = None;
        wait("good again", || {
            left |= state(&h, "c1").as_deref() != Some("connected");
            qual(&h, "name") == Some(Quality::Good)
        })
        .await;
        assert!(!left, "{flood:?}: the connection stays");
        all_drops_are_counted(&h, leaf).await;
        h.stop().await;
    }
}

/// What one operation tells of thousands of dropped replies is a few entries, not one for each.
#[tokio::test(flavor = "multi_thread")]
async fn an_operation_tells_few_outcomes() {
    let _alone = FLOODS.lock().await;
    use wyrm_driver_api::{Driver, DriverError, Outcome, Params};
    use wyrm_link_snmp::SnmpDriver;
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let mut params = v2c(addr.port(), &[("timeout_ms", Value::UInt(2000))]);
    params.retain(|(k, _)| *k != "kind");
    let schema = <SnmpDriver as Driver>::Conn::kind_schema("snmp_v2c").unwrap();
    let params = wyrm_driver_api::params::normalize(&schema, &map(&params)).unwrap();
    let conn = Params::from_kind_map("snmp_v2c", &params).unwrap();
    let mut t = SnmpDriver::open(&conn).await.unwrap();
    SnmpDriver::take_outcomes(&mut t);
    agent.lock().unwrap().flood = Some(sim::Flood::Late);
    let dev = Params::from_value(&map(&[])).unwrap();
    let r = SnmpDriver::ping(&mut t, &dev).await;
    assert!(matches!(r, Err(DriverError::Device(_))), "{r:?}");
    let all: Vec<Outcome> = SnmpDriver::take_outcomes(&mut t).into_iter().collect();
    let [Outcome::Count(_, dropped), Outcome::Timeout] = all[..] else {
        panic!("{} outcomes", all.len());
    };
    assert!(dropped > 4096, "{dropped}");
}

/// What others send to the port of the connection is not looked at, and a request ends at its own
/// time while it does not stop.
async fn strangers_do_not_hold_a_request<F: Form>() {
    let _alone = FLOODS.lock().await;
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let points = map(&[("name", scalar(SYS_NAME, &[]))]);
    let h = start::<F>(tree(&v2c(addr.port(), &[]), &[], points)).await;
    wait("good", || qual(&h, "name") == Some(Quality::Good)).await;
    agent.lock().unwrap().flood = Some(sim::Flood::Strangers);
    let mut left = false;
    wait("the device failed", || {
        left |= state(&h, "c1").as_deref() != Some("connected");
        state(&h, "c1/d1").as_deref() == Some("failed")
    })
    .await;
    agent.lock().unwrap().flood = None;
    wait("good again", || {
        left |= state(&h, "c1").as_deref() != Some("connected");
        qual(&h, "name") == Some(Quality::Good)
    })
    .await;
    assert!(!left, "the connection stays");
    assert_eq!(count(&h, "undecodable_replies"), 0);
    h.stop().await;
}

/// The discovery of the engine ends at its own time as well: the connection fails for the want of
/// an answer, and opens when the agent answers.
async fn a_flood_does_not_hold_the_discovery<F: Form>() {
    let _alone = FLOODS.lock().await;
    for flood in [sim::Flood::Late, sim::Flood::Garbage] {
        let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
        agent.lock().unwrap().flood = Some(flood);
        let points = map(&[("name", scalar(SYS_NAME, &[]))]);
        let mut conn = v3(addr.port(), "sha256user", "sha256", "aes128");
        conn.retain(|(k, _)| *k != "timeout_ms");
        conn.push(("timeout_ms", Value::UInt(3000)));
        let h = start::<F>(tree(&conn, &[], points)).await;
        wait(&format!("{flood:?}: failed"), || {
            state(&h, "c1").as_deref() == Some("failed")
        })
        .await;
        let said = error(&h, "c1").unwrap_or_default();
        assert!(said.contains("no answer"), "{flood:?}: {said}");
        agent.lock().unwrap().flood = None;
        wait("good", || qual(&h, "name") == Some(Quality::Good)).await;
        h.stop().await;
    }
}

/// A reply after its timeout is dropped (request ids), counted, and its
/// values are never published.
async fn a_late_reply_is_never_taken<F: Form>() {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let points = map(&[("name", scalar(SYS_NAME, &[("poll_s", Value::Float(0.1))]))]);
    let h = start::<F>(tree(
        &v2c(addr.port(), &[]),
        &[("ping", Value::Bool(false))],
        points,
    ))
    .await;
    let seen = samples(&h, "c1/d1/name").await;
    wait("good", || qual(&h, "name") == Some(Quality::Good)).await;
    let marker = SnmpValue::OctetString(b"LATE".to_vec());
    agent.lock().unwrap().late_next = Some((Duration::from_millis(300), marker));
    // Diagnostics are published when read.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        h.meta("c1").await;
        let late = h.ctx().last("c1/late_replies").map(|s| s.v);
        if matches!(late, Some(Value::UInt(x)) if x >= 1) {
            break;
        }
        assert!(tokio::time::Instant::now() < deadline, "late reply counted");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    wait("good after", || {
        let s = seen.lock().unwrap();
        s.last().is_some_and(|s| s.q == Quality::Good)
    })
    .await;
    assert!(
        !seen
            .lock()
            .unwrap()
            .iter()
            .any(|s| s.v == Value::from("LATE")),
        "the late value was published"
    );
    h.stop().await;
}

/// Nothing listens: `open` fails (connection `failed` with `error`, the
/// device `stopped_by_parent`); an agent that comes up is connected.
async fn unreachable_agent_then_reconnect<F: Form>() {
    let port = {
        let s = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        s.local_addr().unwrap().port()
    };
    let points = map(&[("name", scalar(SYS_NAME, &[]))]);
    let h = start::<F>(tree(&v2c(port, &[]), &[], points)).await;
    wait("connection failed", || {
        state(&h, "c1").as_deref() == Some("failed") && error(&h, "c1").is_some()
    })
    .await;
    wait("device stopped by parent", || {
        state(&h, "c1/d1").as_deref() == Some("stopped_by_parent")
    })
    .await;
    let e = error(&h, "c1").unwrap();
    assert!(e.starts_with("transport:"), "{e}");
    let agent = sim::Shared::new(Mutex::new(sim::Agent::new()));
    let (_, task) = sim::spawn_with(&format!("127.0.0.1:{port}"), agent)
        .await
        .unwrap();
    wait("reconnected", || {
        state(&h, "c1").as_deref() == Some("connected") && qual(&h, "name") == Some(Quality::Good)
    })
    .await;
    agent_gone::<F>(&h, &task).await;
    wait("device stopped by parent again", || {
        state(&h, "c1/d1").as_deref() == Some("stopped_by_parent")
    })
    .await;
    wait("bad", || qual(&h, "name") == Some(Quality::Bad)).await;
    h.stop().await;
}

/// `localhost` resolves to `::1` first on some hosts (macOS); an agent on
/// IPv4 only (net-snmp's default) is still reached.
async fn localhost_reaches_an_ipv4_agent<F: Form>() {
    let (addr, _agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let points = map(&[("name", scalar(SYS_NAME, &[]))]);
    let h = start::<F>(tree(
        &v2c(addr.port(), &[("host", "localhost".into())]),
        &[],
        points,
    ))
    .await;
    wait("good", || qual(&h, "name") == Some(Quality::Good)).await;
    h.stop().await;
}

/// A name with IPv4 and IPv6 addresses whose agent serves only IPv6: the
/// link tries the IPv4 address first, then the IPv6 one. Skipped where
/// `::1` cannot be bound or `localhost` has no IPv6 address.
async fn an_ipv6_only_agent_is_reached_after_ipv4<F: Form>() {
    let Ok((addr, _agent, _task)) = sim::spawn("[::1]:0").await else {
        eprintln!("no IPv6 loopback: skipped");
        return;
    };
    let resolved: Vec<std::net::SocketAddr> =
        match tokio::net::lookup_host(("localhost", addr.port())).await {
            Ok(a) => a.collect(),
            Err(_) => Vec::new(),
        };
    if !resolved.iter().any(|a| a.is_ipv6()) || !resolved.iter().any(|a| a.is_ipv4()) {
        eprintln!("localhost has not both an IPv4 and an IPv6 address: skipped");
        return;
    }
    let points = map(&[("name", scalar(SYS_NAME, &[]))]);
    let h = start::<F>(tree(
        &v2c(addr.port(), &[("host", "localhost".into())]),
        &[],
        points,
    ))
    .await;
    wait("good over IPv6", || qual(&h, "name") == Some(Quality::Good)).await;
    h.stop().await;
}

/// A wrong community gets no answer (agents drop such requests).
async fn wrong_community_is_silence<F: Form>() {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let points = map(&[("name", scalar(SYS_NAME, &[]))]);
    let h = start::<F>(tree(
        &v2c(addr.port(), &[("community", "wrong".into())]),
        &[],
        points,
    ))
    .await;
    wait("failed", || {
        error(&h, "c1").is_some_and(|e| e.contains("no answer"))
    })
    .await;
    assert!(agent.lock().unwrap().bad_community >= 1);
    let e = error(&h, "c1").unwrap();
    assert!(
        !e.contains("wrong"),
        "the community is not in the error: {e}"
    );
    h.stop().await;
}

/// A device's community override (an agent view of its own).
async fn device_community_override<F: Form>() {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    agent.lock().unwrap().communities.push("vlan10".into());
    let pts = || map(&[("name", scalar(SYS_NAME, &[]))]);
    let mut c = v2c(addr.port(), &[]);
    c.push((
        "devices",
        map(&[
            (
                "own",
                map(&[("community", "vlan10".into()), ("points", pts())]),
            ),
            (
                "bogus",
                map(&[
                    ("community", "nope".into()),
                    ("ping_s", Value::Float(0.1)),
                    ("points", pts()),
                ]),
            ),
        ]),
    ));
    let h = start::<F>(Tree(map(&[("connections", map(&[("c1", map(&c))]))]))).await;
    wait("own community", || {
        h.ctx()
            .last("c1/own/name")
            .is_some_and(|s| s.q == Quality::Good)
    })
    .await;
    wait("bogus community fails", || {
        state(&h, "c1/bogus").as_deref() == Some("failed")
    })
    .await;
    let (_, m) = h.meta("c1/own").await;
    assert!(!format!("{m:?}").contains("vlan10"), "override hidden");
    h.stop().await;
}

async fn authorization_error_fails_the_device<F: Form>() {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let points = map(&[("name", scalar(SYS_NAME, &[]))]);
    let h = start::<F>(tree(&v2c(addr.port(), &[]), &[], points)).await;
    wait("good", || qual(&h, "name") == Some(Quality::Good)).await;
    agent.lock().unwrap().auth_error = true;
    wait("device failed", || {
        state(&h, "c1/d1").as_deref() == Some("failed")
            && error(&h, "c1/d1").is_some_and(|e| e.contains("authorizationError"))
    })
    .await;
    wait("bad", || qual(&h, "name") == Some(Quality::Bad)).await;
    h.stop().await;
}

/// SHA-1 and SHA-256 with AES-128, and authNoPriv.
async fn v3_users_read_and_write<F: Form>() {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    for (user, auth, privp) in [
        ("sha1user", "sha1", "aes128"),
        ("sha256user", "sha256", "aes128"),
        ("authonly", "sha256", "none"),
    ] {
        let points = map(&[
            ("name", scalar(SYS_NAME, &[])),
            ("hcin", cell(IF_HC_IN, "3", &[])),
            (
                "contact",
                scalar(
                    SYS_CONTACT,
                    &[
                        ("writable", Value::Bool(true)),
                        ("set_type", "octet_string".into()),
                    ],
                ),
            ),
        ]);
        let h = start::<F>(tree(
            &v3(addr.port(), user, auth, privp),
            &[("context", "ctx1".into())],
            points,
        ))
        .await;
        wait(user, || {
            val(&h, "name") == Some(Value::from("sim"))
                && val(&h, "hcin") == Some(Value::UInt(30_000_000_000))
        })
        .await;
        let att = h
            .set("c1/d1/contact", user, Some(h.ptok(Perm::Write)))
            .await;
        assert_eq!(status(&att), Some(Status::Ok), "{user}");
        wait("read back", || {
            val(&h, "contact") == Some(Value::from(user))
        })
        .await;
        let (_, m) = h.meta("c1").await;
        let shown = format!("{m:?}");
        assert!(!shown.contains(&format!("{user}-pass")), "{shown}");
        h.stop().await;
    }
    assert_eq!(agent.lock().unwrap().sets.len(), 3);
}

/// Wrong credentials fail the connection with a clear message (and no
/// secret in it).
async fn v3_refusals_are_clear<F: Form>() {
    let (addr, _agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let mut wrong_auth = v3(addr.port(), "sha1user", "sha1", "aes128");
    wrong_auth.retain(|(k, _)| *k != "auth_passphrase");
    wrong_auth.push(("auth_passphrase", "not-the-pass".into()));
    let mut wrong_proto = v3(addr.port(), "sha1user", "sha256", "aes128");
    wrong_proto.retain(|(k, _)| *k != "timeout_ms");
    wrong_proto.push(("timeout_ms", Value::UInt(300)));
    let cases = [
        (wrong_auth, "usmStatsWrongDigests"),
        (wrong_proto, "usmStatsWrongDigests"),
        (
            v3(addr.port(), "nobody", "sha1", "aes128"),
            "usmStatsUnknownUserNames",
        ),
        (
            v3(addr.port(), "authonly", "sha256", "aes128"),
            "usmStatsUnsupportedSecLevels",
        ),
    ];
    for (conn, want) in cases {
        let h = start::<F>(tree(&conn, &[], map(&[]))).await;
        wait(want, || error(&h, "c1").is_some_and(|e| e.contains(want))).await;
        let e = error(&h, "c1").unwrap();
        assert!(!e.contains("-pass") && !e.contains("not-the"), "{e}");
        h.stop().await;
    }
}

/// A v3 response forged as `forge` (every other part right, the request's
/// msgID) is never taken: its marker values are never published, it is
/// counted in `rejected_replies` (not as a late reply), the point goes
/// stale, and it comes back when the agent answers rightly. Returns the
/// device's error while the forged responses came. The user is
/// `sha256user` (authPriv), or `authonly` (authNoPriv) with `no_priv`.
async fn forged_reply<F: Form>(forge: Forge, no_priv: bool) -> String {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    // an agent that has run a while (a time 1000 s back is still > 0)
    agent.lock().unwrap().clock_offset = 10_000;
    let points = map(&[("name", scalar(SYS_NAME, &[("poll_s", Value::Float(0.1))]))]);
    let conn = if no_priv {
        v3(addr.port(), "authonly", "sha256", "none")
    } else {
        v3(addr.port(), "sha256user", "sha256", "aes128")
    };
    let h = start::<F>(tree(&conn, &[("ping", Value::Bool(false))], points)).await;
    wait("good", || qual(&h, "name") == Some(Quality::Good)).await;
    let seen = samples(&h, "c1/d1/name").await;
    let late = diag(&h, "late_replies").await;
    let marker = Value::from("FORGED");
    agent.lock().unwrap().forge = Some((forge, SnmpValue::OctetString(b"FORGED".to_vec())));
    wait_diag(&h, "rejected_replies", 1).await;
    // The framework publishes `status` first and declares and sets the
    // `error` leaf after it: wait for both, not for `failed` alone.
    let mut err = None;
    wait("device failed with its error", || {
        err = (state(&h, "c1/d1").as_deref() == Some("failed"))
            .then(|| error(&h, "c1/d1"))
            .flatten();
        err.is_some()
    })
    .await;
    wait("bad", || qual(&h, "name") == Some(Quality::Bad)).await;
    agent.lock().unwrap().forge = None;
    wait("good again", || qual(&h, "name") == Some(Quality::Good)).await;
    assert!(
        !seen.lock().unwrap().iter().any(|s| s.v == marker),
        "{forge:?}: the forged value was published"
    );
    assert_eq!(diag(&h, "late_replies").await, late, "{forge:?}: not late");
    h.stop().await;
    err.unwrap_or_default()
}

/// RFC 3414 §3.2 7b: an authenticated response with lower boots, or with
/// the same boots and a time more than 150 s behind the link's notion of
/// the agent's clock, is a replay: dropped, never taken, and the clock is
/// not moved back.
async fn a_stale_v3_reply_is_never_taken<F: Form>() {
    for forge in [Forge::StaleBoots, Forge::StaleTime] {
        let e = forged_reply::<F>(forge, false).await;
        assert!(e.contains("time window"), "{forge:?}: {e}");
    }
}

/// A response whose MAC does not verify.
async fn a_v3_reply_with_a_bad_mac_is_never_taken<F: Form>() {
    forged_reply::<F>(Forge::CorruptMac, false).await;
}

/// A response without `FLAG_AUTH` (no MAC, not encrypted): a downgrade,
/// to an authNoPriv and to an authPriv request.
async fn an_unauthenticated_v3_reply_is_never_taken<F: Form>() {
    forged_reply::<F>(Forge::NoAuth, true).await;
    forged_reply::<F>(Forge::NoAuth, false).await;
}

/// An authenticated but unencrypted response to an authPriv request.
async fn a_v3_reply_without_privacy_to_an_authpriv_request_is_never_taken<F: Form>() {
    forged_reply::<F>(Forge::NoPriv, false).await;
}

/// Review LNK-3: an authenticated response that says `FLAG_PRIV` but
/// carries a plain scopedPDU, to an authPriv request.
async fn a_plain_v3_reply_flagged_private_is_never_taken<F: Form>() {
    forged_reply::<F>(Forge::PlainUnderPrivFlag, false).await;
}

/// A response from another authoritative engine id.
async fn a_v3_reply_from_another_engine_is_never_taken<F: Form>() {
    forged_reply::<F>(Forge::WrongEngine, false).await;
}

/// A v3 reply after its timeout (an old msgID) is dropped, counted as late
/// and its values are never published.
async fn a_late_v3_reply_is_never_taken<F: Form>() {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let points = map(&[("name", scalar(SYS_NAME, &[("poll_s", Value::Float(0.1))]))]);
    let h = start::<F>(tree(
        &v3(addr.port(), "sha256user", "sha256", "aes128"),
        &[("ping", Value::Bool(false))],
        points,
    ))
    .await;
    let seen = samples(&h, "c1/d1/name").await;
    wait("good", || qual(&h, "name") == Some(Quality::Good)).await;
    let rejected = diag(&h, "rejected_replies").await;
    let marker = SnmpValue::OctetString(b"LATE".to_vec());
    // the v3 timeout is 500 ms
    agent.lock().unwrap().late_next = Some((Duration::from_millis(800), marker));
    wait_diag(&h, "late_replies", 1).await;
    wait("good after", || {
        let s = seen.lock().unwrap();
        s.last().is_some_and(|s| s.q == Quality::Good)
    })
    .await;
    assert!(
        !seen
            .lock()
            .unwrap()
            .iter()
            .any(|s| s.v == Value::from("LATE")),
        "the late value was published"
    );
    assert_eq!(
        diag(&h, "rejected_replies").await,
        rejected,
        "late, not rejected"
    );
    h.stop().await;
}

/// The agent goes away, and the connection with it. Compiled in, the driver gets ICMP "port
/// unreachable" from the connected socket, which drops the connection; it reopens and fails
/// (nothing answers). A component sees a silent agent: its device fails, the connection stays, and
/// a restart by a person is what opens it again.
async fn agent_gone<F: Form>(h: &H<F>, task: &tokio::task::JoinHandle<()>) {
    task.abort();
    if !F::REFUSED {
        wait("device failed", || {
            state(h, "c1/d1").as_deref() == Some("failed")
        })
        .await;
        assert_eq!(state(h, "c1").as_deref(), Some("connected"));
        let (s, _) = act(h, "c1", "restart", map(&[]), Perm::Config).await;
        assert_eq!(s, Some(Status::Ok));
    }
    wait("connection down", || {
        state(h, "c1").as_deref() != Some("connected")
    })
    .await;
}

/// Run `agent` on `port` again (after a task abort the port may take a
/// moment to be free).
async fn respawn(port: u16, agent: sim::Shared) -> tokio::task::JoinHandle<()> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        match sim::spawn_with(&format!("127.0.0.1:{port}"), agent.clone()).await {
            Ok((_, task)) => return task,
            Err(e) => {
                assert!(tokio::time::Instant::now() < deadline, "rebind: {e}");
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }
    }
}

/// An on-path attacker replays recorded old responses (valid MAC, the
/// request's msgID, 1000 s old) before every answer of the agent, and
/// forces a reconnect (the agent's port is unreachable for a moment). The
/// link keeps the agent's clock across the reconnect, so the probe of the
/// new connection needs no resync, and no replayed value is ever
/// published.
async fn a_replay_after_a_forced_reconnect_is_refused<F: Form>() {
    let (addr, agent, task) = sim::spawn("127.0.0.1:0").await.unwrap();
    agent.lock().unwrap().clock_offset = 10_000;
    let points = map(&[("name", scalar(SYS_NAME, &[("poll_s", Value::Float(0.1))]))]);
    let h = start::<F>(tree(
        &v3(addr.port(), "sha256user", "sha256", "aes128"),
        &[("ping", Value::Bool(false))],
        points,
    ))
    .await;
    wait("good", || qual(&h, "name") == Some(Quality::Good)).await;
    let seen = samples(&h, "c1/d1/name").await;
    let marker = SnmpValue::OctetString(b"REPLAYED".to_vec());
    agent.lock().unwrap().replay_first = Some(marker);
    wait_diag(&h, "rejected_replies", 1).await;
    let resyncs = agent.lock().unwrap().time_reports;
    // a forced reconnect
    agent_gone::<F>(&h, &task).await;
    let _task = respawn(addr.port(), agent.clone()).await;
    wait("connected again", || {
        state(&h, "c1").as_deref() == Some("connected")
    })
    .await;
    wait("good again", || {
        let s = seen.lock().unwrap();
        s.last()
            .is_some_and(|s| s.q == Quality::Good && s.v == Value::from("sim"))
    })
    .await;
    // several polls with replays first
    tokio::time::sleep(Duration::from_millis(800)).await;
    assert!(
        !seen
            .lock()
            .unwrap()
            .iter()
            .any(|s| s.v == Value::from("REPLAYED")),
        "a replayed value was published"
    );
    assert_eq!(
        agent.lock().unwrap().time_reports,
        resyncs,
        "the clock survived the reconnect: no resync"
    );
    h.stop().await;
}

/// An agent that answers a request outside its time window (the first
/// one, at 0/0) with a response instead of a `notInTimeWindow` report: the
/// link learns the clock from that response, does not use its values, and
/// sends the request again.
async fn an_agent_without_the_time_check_still_opens<F: Form>() {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    agent.lock().unwrap().skips_time_check = true;
    let points = map(&[("name", scalar(SYS_NAME, &[]))]);
    let h = start::<F>(tree(
        &v3(addr.port(), "sha256user", "sha256", "aes128"),
        &[],
        points,
    ))
    .await;
    wait("good", || qual(&h, "name") == Some(Quality::Good)).await;
    assert_eq!(agent.lock().unwrap().time_reports, 0, "no report was sent");
    h.stop().await;
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// `engine_id` pins the agent's engine (as net-snmp `-e`): discovery of
/// another one fails the connection, a report that names another one does
/// not start a rediscovery, and a malformed value is refused at add time.
async fn a_pinned_engine_id_refuses_any_other<F: Form>() {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let with = |id: String| {
        let mut c = v3(addr.port(), "sha256user", "sha256", "aes128");
        c.push(("engine_id", id.into()));
        c
    };
    let points = || map(&[("name", scalar(SYS_NAME, &[("poll_s", Value::Float(0.1))]))]);
    // the agent's own id, in net-snmp's 0x form
    let h = start::<F>(tree(
        &with(format!("0x{}", hex(sim::ENGINE_ID))),
        &[("ping", Value::Bool(false))],
        points(),
    ))
    .await;
    wait("good", || qual(&h, "name") == Some(Quality::Good)).await;
    let status = samples(&h, "c1/status").await;
    agent.lock().unwrap().forge = Some((Forge::OtherEngineReport, SnmpValue::Null));
    wait("device failed", || {
        state(&h, "c1/d1").as_deref() == Some("failed")
            && error(&h, "c1/d1").is_some_and(|e| e.contains("engine_id"))
    })
    .await;
    assert!(status.lock().unwrap().is_empty(), "no rediscovery");
    agent.lock().unwrap().forge = None;
    h.stop().await;
    // another id
    let h = start::<F>(tree(&with(hex(sim::OTHER_ENGINE_ID)), &[], points())).await;
    wait("connection refused", || {
        state(&h, "c1").as_deref() == Some("failed")
            && error(&h, "c1").is_some_and(|e| e.contains("engine_id"))
    })
    .await;
    h.stop().await;
    // malformed values
    let h = start::<F>(tree(&[], &[], map(&[]))).await;
    for bad in ["zz00112233", "80001", "80:00:11", &"ab".repeat(33)] {
        let args = map(&[
            ("name", "c9".into()),
            ("host", "127.0.0.1".into()),
            ("user", "sha256user".into()),
            ("auth_passphrase", "sha256user-pass".into()),
            ("priv_passphrase", "sha256user-pass".into()),
            ("engine_id", bad.into()),
        ]);
        let (s, _) = act(&h, "", "add_snmp_v3", args, Perm::Config).await;
        assert_eq!(s, Some(Status::InvalidParameter), "{bad}");
    }
    h.stop().await;
}

/// An agent that lost its boots counter (boots went down) is refused: the
/// link keeps the agent's clock, so its answers are outside the time
/// window. Reset Engine Clock (config, v3 connections only) forgets it and
/// the agent's own clock is learned again.
async fn reset_engine_clock_after_the_agent_lost_its_boots<F: Form>() {
    let (addr, agent, task) = sim::spawn("127.0.0.1:0").await.unwrap();
    agent.lock().unwrap().boots = 7;
    let points = map(&[("name", scalar(SYS_NAME, &[("poll_s", Value::Float(0.1))]))]);
    let h = start::<F>(tree(
        &v3(addr.port(), "sha256user", "sha256", "aes128"),
        &[("ping", Value::Bool(false))],
        points,
    ))
    .await;
    wait("good", || qual(&h, "name") == Some(Quality::Good)).await;
    let (_, m) = h.meta("c1").await;
    let acts = m.unwrap().actions.unwrap();
    assert_eq!(acts["reset_engine_clock"].level, Some(Perm::Config));
    {
        let mut a = agent.lock().unwrap();
        a.restart();
        a.boots = 2;
    }
    wait("device refused", || {
        state(&h, "c1/d1").as_deref() == Some("failed")
            && error(&h, "c1/d1").is_some_and(|e| e.contains("Reset engine clock"))
    })
    .await;
    // a reconnect does not forget it: the connection opens, the device
    // stays refused
    agent_gone::<F>(&h, &task).await;
    let _task = respawn(addr.port(), agent.clone()).await;
    wait("connected again", || {
        state(&h, "c1").as_deref() == Some("connected")
    })
    .await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_ne!(qual(&h, "name"), Some(Quality::Good), "still refused");
    let w = warning(&h, "c1").await;
    assert!(
        w.as_deref()
            .is_some_and(|w| w.contains("Reset engine clock")),
        "{w:?}"
    );
    let (s, _) = act(&h, "c1", "reset_engine_clock", map(&[]), Perm::Write).await;
    assert_eq!(s, Some(Status::PermissionDenied));
    let (s, _) = act(&h, "c1", "reset_engine_clock", map(&[]), Perm::Config).await;
    assert_eq!(s, Some(Status::Ok));
    wait("good again", || qual(&h, "name") == Some(Quality::Good)).await;
    // the connection reopened after the reset: the warning is gone
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while warning(&h, "c1").await.is_some() {
        assert!(tokio::time::Instant::now() < deadline, "warning cleared");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    h.stop().await;
    // v2c has no engine clock: no action
    let h = start::<F>(tree(&v2c(addr.port(), &[]), &[], map(&[]))).await;
    wait("v2c connected", || {
        state(&h, "c1").as_deref() == Some("connected")
    })
    .await;
    let (_, m) = h.meta("c1").await;
    let acts = m.unwrap().actions.unwrap_or_default();
    assert!(!acts.contains_key("reset_engine_clock"));
    h.stop().await;
}

/// An unauthenticated `usmStatsUnknownEngineIDs` report that names another
/// engine id reopens the connection (a replaced device), but not again
/// soon after: then the device fails and the connection stays.
async fn rediscovery_is_rate_limited<F: Form>() {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let points = map(&[("name", scalar(SYS_NAME, &[("poll_s", Value::Float(0.1))]))]);
    let h = start::<F>(tree(
        &v3(addr.port(), "sha256user", "sha256", "aes128"),
        &[("ping", Value::Bool(false))],
        points,
    ))
    .await;
    wait("good", || qual(&h, "name") == Some(Quality::Good)).await;
    let status = samples(&h, "c1/status").await;
    agent.lock().unwrap().forge = Some((Forge::OtherEngineReport, SnmpValue::Null));
    wait("reopened", || !status.lock().unwrap().is_empty()).await;
    agent.lock().unwrap().forge = None;
    wait("good again", || {
        state(&h, "c1").as_deref() == Some("connected") && qual(&h, "name") == Some(Quality::Good)
    })
    .await;
    let n = status.lock().unwrap().len();
    agent.lock().unwrap().forge = Some((Forge::OtherEngineReport, SnmpValue::Null));
    wait("device failed", || {
        state(&h, "c1/d1").as_deref() == Some("failed")
            && error(&h, "c1/d1").is_some_and(|e| e.contains("not discovering it again"))
    })
    .await;
    assert_eq!(state(&h, "c1").as_deref(), Some("connected"));
    assert_eq!(status.lock().unwrap().len(), n, "no second reopen");
    h.stop().await;
}

/// An unauthenticated `usmStatsUnknownEngineIDs` report for the engine id
/// the link has is not a reason to reopen (anyone on the path can send
/// one): the device fails with it, the connection stays connected.
async fn an_unknown_engine_report_for_the_known_engine_keeps_the_connection<F: Form>() {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let points = map(&[("name", scalar(SYS_NAME, &[("poll_s", Value::Float(0.1))]))]);
    let h = start::<F>(tree(
        &v3(addr.port(), "sha256user", "sha256", "aes128"),
        &[("ping", Value::Bool(false))],
        points,
    ))
    .await;
    wait("good", || qual(&h, "name") == Some(Quality::Good)).await;
    let seen = samples(&h, "c1/status").await;
    agent.lock().unwrap().forge = Some((Forge::UnknownEngine, SnmpValue::Null));
    wait("device failed", || {
        state(&h, "c1/d1").as_deref() == Some("failed")
            && error(&h, "c1/d1").is_some_and(|e| e.contains("forged"))
    })
    .await;
    assert_eq!(state(&h, "c1").as_deref(), Some("connected"));
    assert!(
        seen.lock().unwrap().is_empty(),
        "the connection never changed state"
    );
    agent.lock().unwrap().forge = None;
    wait("good again", || qual(&h, "name") == Some(Quality::Good)).await;
    h.stop().await;
}

/// A v3 context the agent does not know: the device fails with a message
/// that names `snmpUnknownContexts` (the connection, in the default
/// context, stays connected).
async fn an_unknown_v3_context_is_named<F: Form>() {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    agent.lock().unwrap().contexts = Some(vec![String::new(), "ctx1".into()]);
    let points = map(&[("name", scalar(SYS_NAME, &[]))]);
    let h = start::<F>(tree(
        &v3(addr.port(), "sha256user", "sha256", "aes128"),
        &[("context", "nope".into())],
        points,
    ))
    .await;
    wait("device failed", || {
        state(&h, "c1/d1").as_deref() == Some("failed")
            && error(&h, "c1/d1").is_some_and(|e| e.contains("snmpUnknownContexts"))
    })
    .await;
    assert_eq!(state(&h, "c1").as_deref(), Some("connected"));
    h.stop().await;
}

/// An agent restart (new boots) is a `notInTimeWindow` report: the link
/// takes the new clock and sends again; values stay good.
async fn v3_time_window_resync<F: Form>() {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let points = map(&[("name", scalar(SYS_NAME, &[("poll_s", Value::Float(0.1))]))]);
    let h = start::<F>(tree(
        &v3(addr.port(), "sha256user", "sha256", "aes128"),
        &[],
        points,
    ))
    .await;
    wait("good", || qual(&h, "name") == Some(Quality::Good)).await;
    let seen = samples(&h, "c1/d1/name").await;
    agent.lock().unwrap().restart();
    agent.lock().unwrap().set(
        &Oid::parse(SYS_NAME).unwrap().0,
        SnmpValue::OctetString(b"after".to_vec()),
    );
    wait("after restart", || {
        val(&h, "name") == Some(Value::from("after"))
    })
    .await;
    assert!(
        seen.lock().unwrap().iter().all(|s| s.q == Quality::Good),
        "no miss"
    );
    assert_eq!(state(&h, "c1").as_deref(), Some("connected"));
    h.stop().await;
}

async fn walk_action<F: Form>() {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    for conn in [
        v2c(addr.port(), &[]),
        v3(addr.port(), "sha1user", "sha1", "aes128"),
    ] {
        let h = start::<F>(tree(
            &conn,
            &[("max_repetitions", Value::UInt(3))],
            map(&[]),
        ))
        .await;
        wait("connected", || {
            state(&h, "c1/d1").as_deref() == Some("connected")
        })
        .await;
        let (_, m) = h.meta("c1/d1").await;
        let acts = m.unwrap().actions.unwrap();
        assert_eq!(acts["walk"].level, Some(Perm::Config));
        // a reader or writer may not walk the agent with the link's credentials
        let requests = agent.lock().unwrap().requests;
        for perm in [Perm::Read, Perm::Write] {
            let (s, v) = act(&h, "c1/d1", "walk", map(&[("oid", "1.3.6.1".into())]), perm).await;
            assert_eq!(s, Some(Status::PermissionDenied), "{perm:?}");
            assert_eq!(v, None);
        }
        assert!(
            agent.lock().unwrap().requests <= requests + 20,
            "a refused walk sends nothing (a full walk would be ~170 requests; pings aside)"
        );
        let (s, v) = act(
            &h,
            "c1/d1",
            "walk",
            map(&[("oid", IF_DESCR.into())]),
            Perm::Config,
        )
        .await;
        assert_eq!(s, Some(Status::Ok));
        let Some(Value::Array(rows)) = v else {
            panic!("rows")
        };
        assert_eq!(rows.len(), 4);
        let Value::Map(first) = &rows[0] else {
            panic!("row")
        };
        assert_eq!(first["oid"], Value::from("1.3.6.1.2.1.2.2.1.2.1"));
        assert_eq!(first["type"], Value::from("octet_string"));
        assert_eq!(first["value"], Value::from("eth0"));
        // `max` stops it; the whole interfaces table
        let (_, v) = act(
            &h,
            "c1/d1",
            "walk",
            map(&[("oid", "1.3.6.1.2.1.2".into()), ("max", Value::UInt(10))]),
            Perm::Config,
        )
        .await;
        assert!(matches!(v, Some(Value::Array(r)) if r.len() == 10));
        let (s, _) = act(
            &h,
            "c1/d1",
            "walk",
            map(&[("oid", "nope".into())]),
            Perm::Config,
        )
        .await;
        assert_eq!(s, Some(Status::InvalidParameter));
        h.stop().await;
    }
}

/// Params are checked when added; secrets never show in `~meta`, `export`
/// or the sealed tree file.
async fn add_bounds_and_secrets<F: Form>() {
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    agent
        .lock()
        .unwrap()
        .communities
        .push("s3cret-community".into());
    let dir = std::env::temp_dir().join(format!(
        "wyrm-snmp-secrets-{}-{}",
        std::process::id(),
        addr.port()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let start = || {
        let d = dir.clone();
        let cfg = F::config(Tree(map(&[("connections", map(&[]))])), &[addr.port()]);
        H::<F>::start_with(cfg.expect("the form runs here"), move |c| {
            c.data_dir = Some(d);
            c.secrets.insert(
                wyrm_link_sdk::driver::persist::STORE_KEY,
                Secret::new(vec![5u8; 32]),
            );
        })
    };
    let h = start().await;
    let cfg = Perm::Config;
    let base = |kv: &[(&str, Value)]| {
        let mut m = vec![
            ("name", Value::from("c1")),
            ("host", "127.0.0.1".into()),
            ("port", Value::UInt(addr.port().into())),
            ("community", "s3cret-community".into()),
        ];
        for (k, v) in kv {
            m.retain(|(n, _)| n != k);
            m.push((k, v.clone()));
        }
        map(&m)
    };
    for bad in [
        base(&[("port", Value::UInt(0))]),
        base(&[("timeout_ms", Value::UInt(50))]),
        base(&[("retries", Value::UInt(9))]),
        base(&[("bogus", Value::UInt(1))]),
    ] {
        let (s, _) = act(&h, "", "add_snmp_v2c", bad, cfg).await;
        assert_eq!(s, Some(Status::InvalidParameter));
    }
    let short = map(&[
        ("name", "c3".into()),
        ("host", "127.0.0.1".into()),
        ("user", "u".into()),
        ("auth_passphrase", "short".into()),
        ("priv_passphrase", "long-enough-1".into()),
    ]);
    let (s, _) = act(&h, "", "add_snmp_v3", short, cfg).await;
    assert_eq!(s, Some(Status::InvalidParameter));
    let (s, _) = act(&h, "", "add_snmp_v2c", base(&[]), cfg).await;
    assert_eq!(s, Some(Status::Ok));
    wait("connected", || {
        state(&h, "c1").as_deref() == Some("connected")
    })
    .await;
    let v3add = map(&[
        ("name", "c2".into()),
        ("host", "127.0.0.1".into()),
        ("port", Value::UInt(addr.port().into())),
        ("user", "sha1user".into()),
        ("auth_protocol", "sha1".into()),
        ("auth_passphrase", "sha1user-pass".into()),
        ("priv_passphrase", "sha1user-pass".into()),
    ]);
    let (s, _) = act(&h, "", "add_snmp_v3", v3add, cfg).await;
    assert_eq!(s, Some(Status::Ok));
    wait("v3 connected", || {
        state(&h, "c2").as_deref() == Some("connected")
    })
    .await;
    // a device and a table cell (the point param `kind` is the driver's)
    for c in ["c1", "c2"] {
        let (s, _) = act(&h, c, "add_device", map(&[("name", "d1".into())]), cfg).await;
        assert_eq!(s, Some(Status::Ok));
        let mut p = match cell(IF_DESCR, "2", &[]) {
            Value::Map(m) => m,
            _ => unreachable!(),
        };
        p.insert("name".into(), "if2".into());
        let (s, _) = act(&h, &format!("{c}/d1"), "add_point", Value::Map(p), cfg).await;
        assert_eq!(s, Some(Status::Ok));
    }
    let cell_good = |h: &TestHarness<F::L>, c: &str| {
        h.ctx()
            .last(&format!("{c}/d1/if2"))
            .is_some_and(|s| s.q == Quality::Good && s.v == Value::from("eth1"))
    };
    wait("cells", || cell_good(&h, "c1") && cell_good(&h, "c2")).await;
    for node in ["c1", "c2"] {
        let (_, m) = h.meta(node).await;
        let shown = format!("{m:?}");
        assert!(!shown.contains("s3cret-community") && !shown.contains("sha1user-pass"));
    }
    let (_, export) = act(&h, "", "export", map(&[]), cfg).await;
    let exported = format!("{export:?}");
    assert!(
        !exported.contains("s3cret-community") && !exported.contains("sha1user-pass"),
        "{exported}"
    );
    h.stop().await;
    let sealed = std::fs::read(dir.join("framework.tree")).unwrap();
    for secret in [&b"s3cret-community"[..], b"sha1user-pass"] {
        assert!(!sealed.windows(secret.len()).any(|w| w == secret));
    }
    // a restart: connections, their sealed secrets and the cells come back
    let h = start().await;
    wait("back after restart", || {
        cell_good(&h, "c1") && cell_good(&h, "c2")
    })
    .await;
    let (_, m) = h.meta("c1/d1/if2").await;
    assert!(format!("{:?}", m.unwrap().cfg).contains("table_column"));
    h.stop().await;
    let _ = std::fs::remove_dir_all(&dir);
}
