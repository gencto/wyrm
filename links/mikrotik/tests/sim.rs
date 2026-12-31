//! The MikroTik driver against its in-process RouterOS API server, through
//! the real wire format (`TestHarness`: in-memory Zenoh session, TCP and
//! TLS on loopback).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

use std::sync::Arc;
use std::time::Duration;
use wyrm_core::{Perm, Quality, Status, Value};
use wyrm_link_mikrotik::{sim, template, Mikrotik};
use wyrm_link_sdk::driver::{NodeState, Tree};
use wyrm_link_sdk::TestHarness;

type H = TestHarness<Mikrotik>;

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

/// A point polled every 100 ms.
fn pt(property: &str, extra: &[(&str, Value)]) -> Value {
    let mut kv = vec![
        ("property", Value::from(property)),
        ("poll_s", Value::Float(0.1)),
    ];
    for (k, v) in extra {
        kv.retain(|(n, _)| n != k);
        kv.push((k, v.clone()));
    }
    map(&kv)
}

/// Plain API on loopback, user `wyrm`.
fn conn(port: u16, extra: &[(&str, Value)]) -> Vec<(&'static str, Value)> {
    let mut c: Vec<(&'static str, Value)> = vec![
        ("host", "127.0.0.1".into()),
        ("port", Value::UInt(port.into())),
        ("tls", Value::Bool(false)),
        ("user", "wyrm".into()),
        ("password", "wyrm-pass".into()),
        ("timeout_ms", Value::UInt(500)),
    ];
    for (k, v) in extra {
        c.retain(|(n, _)| n != k);
        let k: &'static str = match *k {
            "tls" => "tls",
            "fingerprint" => "fingerprint",
            "password" => "password",
            "insecure_skip_verify" => "insecure_skip_verify",
            "server_name" => "server_name",
            other => panic!("conn param {other}"),
        };
        c.push((k, v.clone()));
    }
    c
}

/// `c1` with `devices` (name → (menu, filter, points)).
fn tree(conn: &[(&str, Value)], devices: &[(&str, &str, &str, Value)]) -> Tree {
    let devs: Vec<(&str, Value)> = devices
        .iter()
        .map(|(name, menu, filter, points)| {
            (
                *name,
                map(&[
                    ("menu", (*menu).into()),
                    ("filter", (*filter).into()),
                    ("ping_s", Value::Float(0.2)),
                    ("points", points.clone()),
                ]),
            )
        })
        .collect();
    let mut c = conn.to_vec();
    c.push(("devices", map(&devs)));
    Tree(map(&[
        ("poll_unsubscribed", Value::Bool(true)),
        ("connections", map(&[("c1", map(&c))])),
    ]))
}

fn state(h: &H, base: &str) -> Option<String> {
    match h.ctx().last(&format!("{base}/status"))?.v {
        Value::UInt(i) => NodeState::NAMES.get(i as usize).map(|s| (*s).to_owned()),
        _ => None,
    }
}

fn error(h: &H, base: &str) -> Option<String> {
    match h.ctx().last(&format!("{base}/error"))?.v {
        Value::Str(s) => Some(s),
        _ => None,
    }
}

fn val(h: &H, p: &str) -> Option<Value> {
    h.ctx()
        .last(&format!("c1/{p}"))
        .filter(|s| s.q == Quality::Good)
        .map(|s| s.v)
}

fn qual(h: &H, p: &str) -> Option<Quality> {
    h.ctx().last(&format!("c1/{p}")).map(|s| s.q)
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

async fn act(h: &H, path: &str, action: &str, args: Value) -> (Option<Status>, Option<Value>) {
    let mut r = h
        .invoke(path, action, args, Some(h.ptok(Perm::Config)))
        .await;
    assert_eq!(r.len(), 1, "{path} {action}: one reply");
    let r = r.remove(0);
    (status(&r.att), r.value())
}

fn field<'a>(v: &'a Value, k: &str) -> &'a Value {
    match v {
        Value::Map(m) => m.get(k).unwrap_or_else(|| panic!("no {k} in {v:?}")),
        _ => panic!("not a map: {v:?}"),
    }
}

fn as_f64(v: &Value) -> f64 {
    match v {
        Value::Float(f) => *f,
        Value::UInt(u) => *u as f64,
        Value::Int(i) => *i as f64,
        other => panic!("not a number: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn values_aggregates_and_rates() {
    let (addr, _r, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let h = H::start(tree(
        &conn(addr.port(), &[]),
        &[
            (
                "system",
                "/system/resource",
                "",
                map(&[
                    ("cpu", pt("cpu-load", &[("conv", "number".into())])),
                    ("version", pt("version", &[])),
                    ("uptime", pt("uptime", &[("conv", "duration_s".into())])),
                    (
                        "free_mib",
                        pt("free-memory", &[("scale", Value::Float(1.0 / 1_048_576.0))]),
                    ),
                ]),
            ),
            (
                "ether1",
                "/interface",
                "name=ether1",
                map(&[
                    ("running", pt("running", &[("conv", "bool".into())])),
                    ("comment", pt("comment", &[("conv", "text".into())])),
                    (
                        "rx_bps",
                        pt(
                            "rx-byte",
                            &[("conv", "rate_per_s".into()), ("scale", Value::Float(8.0))],
                        ),
                    ),
                ]),
            ),
            (
                "running",
                "/interface",
                "running=true",
                map(&[("n", pt("", &[("aggregate", "count".into())]))]),
            ),
            (
                "leases",
                "/ip/dhcp-server/lease",
                "status=bound",
                map(&[("bound", pt("", &[("aggregate", "count".into())]))]),
            ),
            (
                "wifi",
                "/interface/wireless/registration-table",
                "",
                map(&[
                    ("clients", pt("", &[("aggregate", "count".into())])),
                    (
                        "avg_signal",
                        pt("signal-strength", &[("aggregate", "avg".into())]),
                    ),
                    (
                        "min_signal",
                        pt("signal-strength", &[("aggregate", "min".into())]),
                    ),
                ]),
            ),
        ],
    ))
    .await;
    wait("connected", || {
        state(&h, "c1").as_deref() == Some("connected")
    })
    .await;
    wait("values", || {
        val(&h, "system/cpu").is_some()
            && val(&h, "wifi/min_signal").is_some()
            && val(&h, "ether1/rx_bps").is_some()
    })
    .await;
    assert_eq!(val(&h, "system/cpu"), Some(Value::UInt(3)));
    assert_eq!(
        val(&h, "system/version"),
        Some(Value::Str("7.16.2 (stable)".into()))
    );
    let free = as_f64(&val(&h, "system/free_mib").unwrap());
    assert!((free - 54_177_792.0 / 1_048_576.0).abs() < 1e-6, "{free}");
    assert_eq!(val(&h, "ether1/running"), Some(Value::Bool(true)));
    // an empty comment the router leaves out reads as empty text
    assert_eq!(val(&h, "ether1/comment"), Some(Value::Str(String::new())));
    assert_eq!(val(&h, "running/n"), Some(Value::UInt(3)));
    assert_eq!(val(&h, "leases/bound"), Some(Value::UInt(2)));
    assert_eq!(val(&h, "wifi/clients"), Some(Value::UInt(2)));
    assert_eq!(val(&h, "wifi/avg_signal"), Some(Value::Float(-65.5)));
    assert_eq!(val(&h, "wifi/min_signal"), Some(Value::Float(-70.0)));
    // 125 000 bytes every 100 ms: 10 Mbit/s, measured between two polls
    let rate = as_f64(&val(&h, "ether1/rx_bps").unwrap());
    assert!((5e6..=20e6).contains(&rate), "{rate}");
    // the uptime grows (a duration in seconds)
    let up = as_f64(&val(&h, "system/uptime").unwrap());
    wait("uptime grows", || {
        val(&h, "system/uptime").is_some_and(|v| as_f64(&v) > up)
    })
    .await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn writes_go_to_one_item_and_read_back() {
    let (addr, r, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let h = H::start(tree(
        &conn(addr.port(), &[]),
        &[
            (
                "identity",
                "/system/identity",
                "",
                map(&[(
                    "name",
                    pt(
                        "name",
                        &[("conv", "text".into()), ("writable", Value::Bool(true))],
                    ),
                )]),
            ),
            (
                "ether3",
                "/interface",
                "name=ether3",
                map(&[
                    (
                        "comment",
                        pt(
                            "comment",
                            &[("conv", "text".into()), ("writable", Value::Bool(true))],
                        ),
                    ),
                    ("rx", pt("rx-byte", &[])),
                ]),
            ),
            (
                "ethers",
                "/interface",
                "type=ether",
                map(&[(
                    "comment",
                    pt(
                        "comment",
                        &[("conv", "text".into()), ("writable", Value::Bool(true))],
                    ),
                )]),
            ),
        ],
    ))
    .await;
    wait("identity read", || val(&h, "identity/name").is_some()).await;
    let att = h
        .set(
            "c1/identity/name",
            "plant-router",
            Some(h.ptok(Perm::Write)),
        )
        .await;
    assert_eq!(status(&att), Some(Status::Ok), "{:?}", att.err);
    assert_eq!(
        r.lock().unwrap().menus["/system/identity"].items[0]["name"],
        "plant-router"
    );
    wait("identity read back", || {
        val(&h, "identity/name") == Some(Value::Str("plant-router".into()))
    })
    .await;
    // an item of a list menu is set by its `.id`
    let att = h
        .set("c1/ether3/comment", "spare port", Some(h.ptok(Perm::Write)))
        .await;
    assert_eq!(status(&att), Some(Status::Ok), "{:?}", att.err);
    assert_eq!(
        r.lock().unwrap().item_mut("/interface", "ether3").unwrap()["comment"],
        "spare port"
    );
    assert!(r.lock().unwrap().log.iter().any(|c| c == "/interface/set"));
    // a filter that keeps five items is refused, nothing changes
    let att = h
        .set("c1/ethers/comment", "all", Some(h.ptok(Perm::Write)))
        .await;
    assert_ne!(status(&att), Some(Status::Ok));
    assert_eq!(
        r.lock().unwrap().item_mut("/interface", "ether1").unwrap()["comment"],
        ""
    );
    // a read-only point
    let att = h.set("c1/ether3/rx", 1.0, Some(h.ptok(Perm::Write))).await;
    assert_ne!(status(&att), Some(Status::Ok));
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_menu_fails_its_points_only() {
    let (addr, r, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    r.lock()
        .unwrap()
        .trap_menus
        .insert("/ip/dhcp-server/lease".into());
    let h = H::start(tree(
        &conn(addr.port(), &[]),
        &[
            (
                "system",
                "/system/resource",
                "",
                map(&[
                    ("cpu", pt("cpu-load", &[])),
                    ("nope", pt("no-such-property", &[])),
                ]),
            ),
            (
                "leases",
                "/ip/dhcp-server/lease",
                "",
                map(&[("n", pt("", &[("aggregate", "count".into())]))]),
            ),
            ("missing", "/no/such/menu", "", map(&[("x", pt("x", &[]))])),
        ],
    ))
    .await;
    wait("bad points", || {
        qual(&h, "leases/n") == Some(Quality::Bad)
            && qual(&h, "missing/x") == Some(Quality::Bad)
            && qual(&h, "system/nope") == Some(Quality::Bad)
    })
    .await;
    assert_eq!(val(&h, "system/cpu"), Some(Value::UInt(3)));
    assert_eq!(state(&h, "c1/leases").as_deref(), Some("connected"));
    assert_eq!(state(&h, "c1").as_deref(), Some("connected"));
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn logins_that_fail_say_why() {
    let (addr, r, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let one = |extra: &[(&str, Value)]| {
        tree(
            &conn(addr.port(), extra),
            &[(
                "system",
                "/system/resource",
                "",
                map(&[("cpu", pt("cpu-load", &[]))]),
            )],
        )
    };
    let h = H::start(one(&[("password", "wrong".into())])).await;
    wait("refused", || {
        error(&h, "c1").is_some_and(|e| e.contains("login refused"))
    })
    .await;
    assert_eq!(state(&h, "c1").as_deref(), Some("failed"));
    h.stop().await;
    r.lock().unwrap().legacy_login = true;
    let h = H::start(one(&[])).await;
    wait("legacy refused", || {
        error(&h, "c1").is_some_and(|e| e.contains("6.43"))
    })
    .await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn silence_degrades_and_a_dropped_connection_comes_back() {
    let (addr, r, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let h = H::start(tree(
        &conn(addr.port(), &[]),
        &[(
            "system",
            "/system/resource",
            "",
            map(&[("uptime", pt("uptime", &[("conv", "duration_s".into())]))]),
        )],
    ))
    .await;
    wait("good", || val(&h, "system/uptime").is_some()).await;
    let logins = r.lock().unwrap().logins;
    r.lock().unwrap().close_all();
    wait("logged in again", || r.lock().unwrap().logins > logins).await;
    let up = as_f64(&h.ctx().last("c1/system/uptime").unwrap().v);
    wait("values again", || {
        val(&h, "system/uptime").is_some_and(|v| as_f64(&v) > up)
    })
    .await;
    r.lock().unwrap().silent = true;
    wait("bad after silence", || {
        qual(&h, "system/uptime") == Some(Quality::Bad)
    })
    .await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn late_answers_are_never_taken_for_the_next() {
    let (addr, r, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let h = H::start(tree(
        &conn(addr.port(), &[]),
        &[(
            "system",
            "/system/resource",
            "",
            map(&[("cpu", pt("cpu-load", &[]))]),
        )],
    ))
    .await;
    wait("good", || val(&h, "system/cpu").is_some()).await;
    // answers come after the 500 ms timeout, then on time again
    r.lock().unwrap().delay_ms = 700;
    wait("not good", || qual(&h, "system/cpu") != Some(Quality::Good)).await;
    r.lock().unwrap().delay_ms = 0;
    r.lock()
        .unwrap()
        .menus
        .get_mut("/system/resource")
        .unwrap()
        .items[0]
        .insert("cpu-load".into(), "42".into());
    wait("good again, the new value", || {
        val(&h, "system/cpu") == Some(Value::UInt(42))
    })
    .await;
    // a read of the connection's meta publishes its diagnostics at once
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        h.meta("c1").await;
        let late = h.ctx().last("c1/late_answers").map(|s| s.v);
        if matches!(late, Some(Value::UInt(n)) if n > 0) {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "late answers counted: {late:?}"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    h.stop().await;
}

/// The flood tests take turns: one flood is enough for the machine.
static FLOODS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// A connection to the simulator without the driver, 300 ms for a command, logged in with a
/// password of this run.
async fn logged_in(addr: std::net::SocketAddr, r: &sim::Shared) -> wyrm_link_mikrotik::api::Api {
    let password = format!("port-{}", addr.port());
    r.lock().unwrap().password.clone_from(&password);
    let io = tokio::net::TcpStream::connect(addr).await.unwrap();
    let mut api = wyrm_link_mikrotik::api::Api::new(Box::new(io), Duration::from_millis(300));
    api.login("wyrm", &password).await.unwrap();
    api
}

/// A command ends at its timeout while the router keeps sending, whatever it sends, and the
/// connection answers again once the router stops.
#[tokio::test(flavor = "multi_thread")]
async fn a_command_ends_while_the_router_keeps_sending() {
    use wyrm_link_mikrotik::api::ApiError;
    use wyrm_link_sdk::driver::Outcome;

    let _alone = FLOODS.lock().await;
    for what in [sim::Flood::OtherTag, sim::Flood::Rows, sim::Flood::Empty] {
        let (addr, r, task) = sim::spawn("127.0.0.1:0").await.unwrap();
        let mut api = logged_in(addr, &r).await;
        r.lock().unwrap().flood = Some(what);
        api.take_outcomes();
        // on a task of its own: the bound holds whatever the command does
        let asked = tokio::spawn(async move {
            let got = api.command(&["/system/resource/print"], 4).await;
            (got, api)
        });
        let ended = tokio::time::timeout(Duration::from_secs(10), asked).await;
        r.lock().unwrap().flood = None;
        let (got, mut api) = ended
            .unwrap_or_else(|_| panic!("{what:?}: the command goes on"))
            .unwrap();
        assert_eq!(got, Err(ApiError::Timeout), "{what:?}");
        let timeouts = api
            .take_outcomes()
            .into_iter()
            .filter(|o| matches!(o, Outcome::Timeout))
            .count();
        assert_eq!(timeouts, 1, "{what:?}");
        // what was sent before the end is read, and the next answer is found behind it
        let again = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                match api.command(&["/system/resource/print"], 4).await {
                    Ok(a) => return a,
                    Err(e) => assert_eq!(e, ApiError::Timeout, "{what:?}"),
                }
            }
        });
        assert_eq!(again.await.unwrap().rows.len(), 1, "{what:?}");
        task.abort();
    }
}

/// A command that the driver ends itself is cancelled at its bound, and answers what it has
/// although the router keeps sending.
#[tokio::test(flavor = "multi_thread")]
async fn a_stream_is_cut_while_the_router_keeps_sending() {
    let _alone = FLOODS.lock().await;
    let (addr, r, task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let mut api = logged_in(addr, &r).await;
    r.lock().unwrap().flood = Some(sim::Flood::Rows);
    let asked = tokio::spawn(async move {
        let words = ["/interface/monitor-traffic", "=interface=ether1"];
        api.command_within(&words, 4, Duration::from_millis(300), true)
            .await
    });
    let ended = tokio::time::timeout(Duration::from_secs(12), asked).await;
    r.lock().unwrap().flood = None;
    let got = ended.expect("the command goes on").unwrap().unwrap();
    assert!(got.cut && got.truncated);
    assert_eq!(got.rows.len(), 4);
    task.abort();
}

fn tls_config() -> (Arc<rustls::ServerConfig>, String) {
    let ck = rcgen::generate_simple_self_signed(vec!["router.local".into()]).unwrap();
    let der = ck.cert.der().clone();
    let hex = wyrm_core::hex::encode(wyrm_core::hex::sha256(der.as_ref()));
    let key = rustls_pki_types::PrivateKeyDer::Pkcs8(ck.signing_key.serialize_der().into());
    let cfg = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_no_client_auth()
    .with_single_cert(vec![der], key)
    .unwrap();
    (Arc::new(cfg), hex)
}

#[tokio::test(flavor = "multi_thread")]
async fn api_ssl_trusts_the_pinned_fingerprint_only() {
    let (cfg, fp) = tls_config();
    let (addr, _r, _task) = sim::spawn_tls("127.0.0.1:0", cfg).await.unwrap();
    let devs = [(
        "system",
        "/system/resource",
        "",
        map(&[("cpu", pt("cpu-load", &[]))]),
    )];
    // no trust given: refused, and the error names the fingerprint
    let h = H::start(tree(
        &conn(addr.port(), &[("tls", Value::Bool(true))]),
        &devs,
    ))
    .await;
    wait("refused with the fingerprint", || {
        error(&h, "c1").is_some_and(|e| e.to_lowercase().replace(':', "").contains(&fp))
    })
    .await;
    h.stop().await;
    // a wrong pin
    let wrong = "00".repeat(32);
    let h = H::start(tree(
        &conn(
            addr.port(),
            &[("tls", Value::Bool(true)), ("fingerprint", wrong.into())],
        ),
        &devs,
    ))
    .await;
    wait("wrong pin refused", || {
        error(&h, "c1").is_some_and(|e| e.contains("not the one pinned"))
    })
    .await;
    h.stop().await;
    // the right pin
    let h = H::start(tree(
        &conn(
            addr.port(),
            &[("tls", Value::Bool(true)), ("fingerprint", fp.into())],
        ),
        &devs,
    ))
    .await;
    wait("connected over TLS", || val(&h, "system/cpu").is_some()).await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn actions_run_commands_and_browse() {
    let (addr, r, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let h = H::start(tree(
        &conn(addr.port(), &[]),
        &[(
            "system",
            "/system/resource",
            "",
            map(&[("cpu", pt("cpu-load", &[]))]),
        )],
    ))
    .await;
    wait("connected", || val(&h, "system/cpu").is_some()).await;
    let (st, v) = act(
        &h,
        "c1",
        "browse",
        map(&[
            ("menu", "/interface".into()),
            ("filter", "type=ether".into()),
        ]),
    )
    .await;
    assert_eq!(st, Some(Status::Ok));
    let v = v.unwrap();
    let Value::Array(rows) = field(&v, "rows") else {
        panic!()
    };
    assert_eq!(rows.len(), 5);
    assert_eq!(field(&rows[0], "name"), &Value::Str("ether1".into()));
    // a stream is cancelled at max_rows
    let (st, v) = act(
        &h,
        "c1",
        "run_command",
        map(&[
            ("command", "/interface/monitor-traffic".into()),
            ("attributes", "interface=ether1".into()),
            ("max_rows", Value::UInt(3)),
        ]),
    )
    .await;
    assert_eq!(st, Some(Status::Ok));
    let v = v.unwrap();
    assert_eq!(field(&v, "cut"), &Value::Bool(true));
    let Value::Array(rows) = field(&v, "rows") else {
        panic!()
    };
    assert_eq!(rows.len(), 3);
    assert_eq!(
        field(&rows[0], "rx-bits-per-second"),
        &Value::Str("10000000".into())
    );
    assert!(r.lock().unwrap().log.iter().any(|c| c == "/cancel"));
    // the connection goes on after the stream
    let (st, _) = act(
        &h,
        "c1",
        "run_command",
        map(&[
            ("command", "/interface/monitor-traffic".into()),
            ("attributes", "interface=ether2\nonce".into()),
        ]),
    )
    .await;
    assert_eq!(st, Some(Status::Ok));
    // a refused command is an error with the router's message
    let (st, _) = act(
        &h,
        "c1",
        "run_command",
        map(&[("command", "/no/such/thing".into())]),
    )
    .await;
    assert_ne!(st, Some(Status::Ok));
    // write level is not enough
    let mut r2 = h
        .invoke(
            "c1",
            "browse",
            map(&[("menu", "/interface".into())]),
            Some(h.ptok(Perm::Write)),
        )
        .await;
    assert_ne!(status(&r2.remove(0).att), Some(Status::Ok));
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn new_router_builds_the_usual_tree() {
    let h = H::start(Tree(map(&[("poll_unsubscribed", Value::Bool(true))]))).await;
    let (st, v) = act(
        &h,
        "",
        template::ACTION,
        map(&[
            ("name", "hap".into()),
            ("host", "192.0.2.1".into()),
            ("interfaces", "ether1, wlan1".into()),
            (
                "wireless_menu",
                "/interface/wireless/registration-table".into(),
            ),
        ]),
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{v:?}");
    let v = v.unwrap();
    let Value::Array(created) = field(&v, "created") else {
        panic!("{v:?}")
    };
    let created: Vec<String> = created
        .iter()
        .map(|c| match c {
            Value::Str(s) => s.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    for k in [
        "hap",
        "hap/system/uptime",
        "hap/identity/name",
        "hap/if_ether1/rx_bps",
        "hap/if_wlan1/running",
        "hap/dhcp/bound_leases",
        "hap/wireless/clients",
    ] {
        assert!(created.iter().any(|c| c.ends_with(k)), "{k} in {created:?}");
    }
    h.stop().await;
}
