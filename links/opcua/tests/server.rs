//! The `opcua` link's server kind (ADR 0066) and the client's subscriptions:
//! a link serves its tree over OPC UA, and the link's own client (another
//! link instance, by subscription or by reads) reads and writes it over
//! real OPC UA on loopback. Both run through the real wire format
//! (`TestHarness`: in-memory Zenoh session).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use opcua::crypto::{ApplicationCertificateKind, CertificateStore, X509Data};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use wyrm_core::{Perm, Quality, Status, Value};
use wyrm_link_opcua::sim::{self, Options, NS};
use wyrm_link_opcua::Opcua;
use wyrm_link_sdk::driver::Tree;
use wyrm_link_sdk::TestHarness;

type H = TestHarness<Opcua>;

const SERVER_NS: &str = "urn:wyrm:opcua:server:data";
const USER: &str = "scada";
const PASSWORD: &str = "scada-password";

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

/// A directory removed at the end of the test.
struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dir() -> Dir {
    static N: AtomicU32 = AtomicU32::new(0);
    let d = std::env::temp_dir().join(format!(
        "wyrm-opcua-server-test-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    Dir(d)
}

/// A port nobody listens on (bound, then freed).
fn free_port() -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    l.local_addr().unwrap().port()
}

/// A certificate (PEM) and key (PEM) for `uri`.
fn keypair(uri: &str) -> (String, String) {
    keypair_for(uri, 30)
}

/// [`keypair`], valid for `days` from now.
fn keypair_for(uri: &str, days: u32) -> (String, String) {
    let d = std::env::temp_dir().join(format!(
        "wyrm-opcua-server-kp-{}-{}",
        std::process::id(),
        uri.replace(':', "_")
    ));
    let cert = d.join("cert.der");
    let key = d.join("key.pem");
    let alt = X509Data::alt_host_names(uri, Some(vec!["localhost".into()]), false, false, false);
    let data = X509Data {
        key_size: 2048,
        common_name: uri.into(),
        organization: "test".into(),
        organizational_unit: String::new(),
        country: String::new(),
        state: String::new(),
        alt_host_names: alt,
        certificate_duration_days: days,
    };
    CertificateStore::create_certificate_and_key(
        ApplicationCertificateKind::RSA,
        &data,
        true,
        &cert,
        &key,
    )
    .unwrap();
    let pem = sim::pem("CERTIFICATE", &std::fs::read(&cert).unwrap());
    let key = std::fs::read_to_string(&key).unwrap();
    let _ = std::fs::remove_dir_all(&d);
    (pem, key)
}

// ---------- trees ----------

fn served(node: &str, extra: &[(&str, Value)]) -> Value {
    let mut kv = vec![("node_id", Value::from(node))];
    kv.extend_from_slice(extra);
    map(&kv)
}

/// A server connection `srv` with devices `devs` (name → points).
fn server_tree(port: u16, conn: &[(&str, Value)], devs: &[(&str, Value)]) -> Tree {
    let devices = map(&devs
        .iter()
        .map(|(n, pts)| (*n, map(&[("points", pts.clone())])))
        .collect::<Vec<_>>());
    let mut c = vec![
        ("kind", Value::from("server")),
        ("listen_host", Value::from("127.0.0.1")),
        ("listen_port", Value::UInt(port.into())),
        ("devices", devices),
    ];
    c.extend_from_slice(conn);
    Tree(map(&[
        ("poll_unsubscribed", Value::Bool(true)),
        ("connections", map(&[("srv", map(&c))])),
    ]))
}

/// A plain server for the loopback: no security, the writer and anonymous
/// readers.
fn plain() -> Vec<(&'static str, Value)> {
    vec![
        ("security_mode", Value::from("none")),
        ("allow_anonymous", Value::Bool(true)),
        ("username", Value::from(USER)),
        ("password", Value::from(PASSWORD)),
    ]
}

fn pt(node: &str, extra: &[(&str, Value)]) -> Value {
    let mut kv = vec![
        ("node_id", Value::from(node)),
        ("poll_s", Value::Float(0.1)),
    ];
    kv.extend_from_slice(extra);
    map(&kv)
}

/// A client connection `c1/d1` to `url` with `points`.
fn client_tree(url: &str, conn: &[(&str, Value)], dev: &[(&str, Value)], points: Value) -> Tree {
    let mut d = vec![("ping_s", Value::Float(0.2)), ("points", points)];
    d.extend_from_slice(dev);
    let mut c = vec![
        ("endpoint", Value::from(url)),
        ("request_timeout_ms", Value::UInt(1000)),
        ("connect_timeout_ms", Value::UInt(10_000)),
        ("devices", map(&[("d1", map(&d))])),
    ];
    c.extend_from_slice(conn);
    Tree(map(&[
        ("poll_unsubscribed", Value::Bool(true)),
        ("connections", map(&[("c1", map(&c))])),
    ]))
}

fn writer() -> Vec<(&'static str, Value)> {
    vec![
        ("identity", Value::from("username")),
        ("username", Value::from(USER)),
        ("password", Value::from(PASSWORD)),
    ]
}

async fn start_in(tree: Tree, data: &Path) -> H {
    let data = data.to_path_buf();
    H::start_with(tree, move |c| c.data_dir = Some(data)).await
}

// ---------- observing ----------

fn state(h: &H, base: &str) -> Option<String> {
    match h.ctx().last(&format!("{base}/status"))?.v {
        Value::UInt(i) => wyrm_link_sdk::driver::NodeState::NAMES
            .get(i as usize)
            .map(|s| (*s).to_owned()),
        _ => None,
    }
}

fn error(h: &H, base: &str) -> String {
    match h.ctx().last(&format!("{base}/error")).map(|s| s.v) {
        Some(Value::Str(s)) => s,
        _ => String::new(),
    }
}

fn val(h: &H, path: &str) -> Option<(Value, Quality)> {
    h.ctx().last(path).map(|s| (s.v, s.q))
}

async fn wait(what: &str, mut f: impl FnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    while !f() {
        assert!(tokio::time::Instant::now() < deadline, "timeout: {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn wait_state(h: &H, base: &str, want: &str) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    while state(h, base).as_deref() != Some(want) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "timeout: {base} {want}; is {:?}: {} (connection: {})",
            state(h, base),
            error(h, base),
            {
                let c = base.split('/').next().unwrap_or_default();
                format!("{:?} {}", state(h, c), error(h, c))
            }
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn status(a: &wyrm_core::Attachment) -> Option<Status> {
    match a.status? {
        wyrm_core::status::StatusCode::Known(s) => Some(s),
        _ => None,
    }
}

async fn set(h: &H, path: &str, v: Value) -> Option<Status> {
    status(&h.set(path, v, Some(h.ptok(Perm::Write))).await)
}

async fn act(h: &H, path: &str, action: &str, args: Value) -> (Option<Status>, Option<Value>) {
    let mut r = h
        .invoke(path, action, args, Some(h.ptok(Perm::Config)))
        .await;
    assert_eq!(r.len(), 1, "{path} {action}: one reply");
    let r = r.remove(0);
    (status(&r.att), r.value())
}

fn good(h: &H, path: &str, v: Value) -> bool {
    val(h, path) == Some((v, Quality::Good))
}

// ---------- tests ----------

/// The tree's values are served; a client reads them (by subscription and
/// by reads), writes those marked writable as the writer, and its write
/// comes back to the tree. A point never set has no value; types and
/// scaling hold both ways.
#[tokio::test(flavor = "multi_thread")]
async fn a_server_serves_the_tree_and_takes_the_writers_writes() {
    logs();
    let d = dir();
    let port = free_port();
    let w = Value::Bool(true);
    let points = map(&[
        (
            "temp",
            served("s=Line.Temp", &[("data_type", "Double".into())]),
        ),
        (
            "sp",
            served(
                "s=Line.Sp",
                &[("data_type", "Double".into()), ("writable", w.clone())],
            ),
        ),
        ("auto", served("s=Line.Auto", &[])),
        (
            "count",
            served(
                "s=Line.Count",
                &[
                    ("data_type", "Int16".into()),
                    ("scale", 0.1.into()),
                    ("writable", w.clone()),
                ],
            ),
        ),
        ("never", served("s=Line.Never", &[])),
    ]);
    let srv = start_in(
        server_tree(port, &plain(), &[("d1", points)]),
        &d.0.join("srv"),
    )
    .await;
    wait_state(&srv, "srv/d1", "connected").await;
    assert_eq!(
        set(&srv, "srv/d1/temp", Value::Float(21.5)).await,
        Some(Status::Ok)
    );
    assert_eq!(
        set(&srv, "srv/d1/auto", Value::Bool(true)).await,
        Some(Status::Ok)
    );
    assert_eq!(
        set(&srv, "srv/d1/count", Value::Float(1.2)).await,
        Some(Status::Ok)
    );
    wait("served values published", || {
        good(&srv, "srv/d1/temp", Value::Float(21.5))
            && good(&srv, "srv/d1/auto", Value::Bool(true))
    })
    .await;
    // 1.2 / 0.1 = 12 in an Int16, read back as 12 × 0.1
    assert_eq!(
        val(&srv, "srv/d1/count").map(|(v, _)| v),
        Some(Value::Float(12.0 * 0.1))
    );
    // a value that does not fit the variable's type is refused
    assert_ne!(
        set(&srv, "srv/d1/count", Value::Float(99_999.0)).await,
        Some(Status::Ok)
    );
    assert_ne!(
        set(&srv, "srv/d1/temp", Value::Str("warm".into())).await,
        Some(Status::Ok)
    );

    // The link's own client, by subscription, as the writer.
    let url = format!("opc.tcp://127.0.0.1:{port}/");
    let cpoints = map(&[
        ("temp", pt("s=Line.Temp", &[])),
        ("sp", pt("s=Line.Sp", &[("writable", w.clone())])),
        ("auto", pt("s=Line.Auto", &[])),
        ("count", pt("s=Line.Count", &[("writable", w.clone())])),
        ("never", pt("s=Line.Never", &[])),
        ("locked", pt("s=Line.Temp", &[("writable", w.clone())])),
    ]);
    let cli = start_in(
        client_tree(
            &url,
            &writer(),
            &[
                ("namespace_uri", SERVER_NS.into()),
                ("subscribe", Value::Bool(true)),
                ("publish_ms", Value::UInt(100)),
            ],
            cpoints,
        ),
        &d.0.join("cli"),
    )
    .await;
    wait_state(&cli, "c1/d1", "connected").await;
    wait("client sees the served values", || {
        good(&cli, "c1/d1/temp", Value::Float(21.5))
            && good(&cli, "c1/d1/auto", Value::Bool(true))
            && good(&cli, "c1/d1/count", Value::UInt(12))
    })
    .await;
    wait("a point never set has no value", || {
        val(&cli, "c1/d1/never").is_some_and(|(_, q)| q != Quality::Good)
    })
    .await;
    // a change in the tree reaches the subscriber
    assert_eq!(
        set(&srv, "srv/d1/temp", Value::Float(22.0)).await,
        Some(Status::Ok)
    );
    wait("subscription brings the change", || {
        good(&cli, "c1/d1/temp", Value::Float(22.0))
    })
    .await;
    // the writer writes a writable point: it lands in the server's tree
    assert_eq!(
        set(&cli, "c1/d1/sp", Value::Float(7.5)).await,
        Some(Status::Ok)
    );
    wait("client write reaches the tree", || {
        good(&srv, "srv/d1/sp", Value::Float(7.5))
    })
    .await;
    wait("and is read back", || {
        good(&cli, "c1/d1/sp", Value::Float(7.5))
    })
    .await;
    // raw 215 into the scaled Int16: the tree sees 21.5
    assert_eq!(
        set(&cli, "c1/d1/count", Value::UInt(215)).await,
        Some(Status::Ok)
    );
    wait("raw write scaled", || {
        val(&srv, "srv/d1/count")
            .is_some_and(|(v, _)| v.as_f64().is_some_and(|x| (x - 21.5).abs() < 1e-9))
    })
    .await;
    // a point the server does not mark writable refuses the client
    assert_ne!(
        set(&cli, "c1/d1/locked", Value::Float(1.0)).await,
        Some(Status::Ok)
    );
    assert!(good(&srv, "srv/d1/temp", Value::Float(22.0)));
    cli.stop().await;

    // An anonymous client reads, never writes.
    let anon = start_in(
        client_tree(
            &url,
            &[],
            &[("namespace_uri", SERVER_NS.into())],
            map(&[("sp", pt("s=Line.Sp", &[("writable", w.clone())]))]),
        ),
        &d.0.join("anon"),
    )
    .await;
    wait_state(&anon, "c1/d1", "connected").await;
    wait("anonymous reads", || {
        good(&anon, "c1/d1/sp", Value::Float(7.5))
    })
    .await;
    assert_ne!(
        set(&anon, "c1/d1/sp", Value::Float(1.0)).await,
        Some(Status::Ok)
    );
    assert!(good(&srv, "srv/d1/sp", Value::Float(7.5)));
    anon.stop().await;

    // A wrong password opens no session.
    let bad = start_in(
        client_tree(
            &url,
            &[
                ("identity", Value::from("username")),
                ("username", Value::from(USER)),
                ("password", Value::from("guess")),
            ],
            &[("namespace_uri", SERVER_NS.into())],
            map(&[("sp", pt("s=Line.Sp", &[]))]),
        ),
        &d.0.join("bad"),
    )
    .await;
    wait("wrong password fails", || {
        state(&bad, "c1").as_deref() == Some("failed")
    })
    .await;
    bad.stop().await;
    srv.stop().await;
}

/// A device whose node ids the server cannot serve is refused whole, the
/// others run; an edit that fixes it serves it.
#[tokio::test(flavor = "multi_thread")]
async fn a_device_with_foreign_or_taken_node_ids_is_refused() {
    logs();
    let d = dir();
    let port = free_port();
    let srv = start_in(
        server_tree(
            port,
            &plain(),
            &[
                ("ok", map(&[("a", served("s=A", &[]))])),
                ("foreign", map(&[("b", served("ns=3;s=B", &[]))])),
                ("taken", map(&[("c", served("s=A", &[]))])),
            ],
        ),
        &d.0,
    )
    .await;
    wait_state(&srv, "srv/ok", "connected").await;
    wait("the foreign device is refused", || {
        state(&srv, "srv/foreign").as_deref() == Some("failed")
            && error(&srv, "srv/foreign").contains("ns=")
    })
    .await;
    // under load the first open may fail the whole connection: wait for
    // the device's own refusal
    wait("the taken device is refused", || {
        state(&srv, "srv/taken").as_deref() == Some("failed")
            && error(&srv, "srv/taken").contains("another point")
    })
    .await;
    // a served node id of the server's namespace by URI is fine
    let (st, _) = act(
        &srv,
        "srv/foreign/b",
        "edit",
        map(&[("node_id", format!("nsu={SERVER_NS};s=B").into())]),
    )
    .await;
    assert_eq!(st, Some(Status::Ok));
    wait_state(&srv, "srv/foreign", "connected").await;
    srv.stop().await;
}

/// Secured endpoints only: an unknown client certificate is refused and
/// kept; the operator lists it and trusts it, then the client connects. A
/// server params check refuses a plain endpoint off the loopback.
#[tokio::test(flavor = "multi_thread")]
async fn secured_server_trusts_clients_by_the_operator() {
    let d = dir();
    let port = free_port();
    let srv = start_in(
        server_tree(
            port,
            &[
                ("username", Value::from(USER)),
                ("password", Value::from(PASSWORD)),
            ],
            &[(
                "d1",
                map(&[("v", served("s=V", &[("data_type", "Double".into())]))]),
            )],
        ),
        &d.0.join("srv"),
    )
    .await;
    wait_state(&srv, "srv/d1", "connected").await;
    assert_eq!(
        set(&srv, "srv/d1/v", Value::Float(3.0)).await,
        Some(Status::Ok)
    );
    let (cert, key) = keypair("urn:wyrm:opcua:client");
    let url = format!("opc.tcp://127.0.0.1:{port}/");
    let conn = [
        ("security_policy", Value::from("Basic256Sha256")),
        ("security_mode", Value::from("sign_and_encrypt")),
        ("cert_pem", Value::from(cert.as_str())),
        ("key_pem", Value::from(key.as_str())),
        ("trust_on_first_use", Value::Bool(true)),
        ("identity", Value::from("username")),
        ("username", Value::from(USER)),
        ("password", Value::from(PASSWORD)),
    ];
    let cli = start_in(
        client_tree(
            &url,
            &conn,
            &[("namespace_uri", SERVER_NS.into())],
            map(&[("v", pt("s=V", &[]))]),
        ),
        &d.0.join("cli"),
    )
    .await;
    // refused: the server does not know the client's certificate
    let mut listed = Vec::new();
    wait("the server keeps the refused certificate", || {
        listed = futures_block(act(&srv, "srv", "rejected_clients", map(&[])));
        !listed.is_empty()
    })
    .await;
    assert_ne!(state(&cli, "c1/d1").as_deref(), Some("connected"));
    let thumb = listed[0].clone();
    let (st, _) = act(
        &srv,
        "srv",
        "trust_client",
        map(&[("thumbprint", Value::Str(thumb))]),
    )
    .await;
    assert_eq!(st, Some(Status::Ok));
    wait("trusted client reads", || {
        good(&cli, "c1/d1/v", Value::Float(3.0))
    })
    .await;
    // a plain endpoint off the loopback is refused at once
    let (st, _) = act(
        &srv,
        "",
        "add_server",
        map(&[
            ("name", "open".into()),
            ("listen_host", "0.0.0.0".into()),
            ("security_mode", "none".into()),
            ("allow_anonymous", Value::Bool(true)),
        ]),
    )
    .await;
    assert_eq!(st, Some(Status::InvalidParameter));
    cli.stop().await;
    srv.stop().await;
}

/// The thumbprints `rejected_clients` lists (blocking on the reply).
fn futures_block(
    f: impl std::future::Future<Output = (Option<Status>, Option<Value>)>,
) -> Vec<String> {
    let (st, v) = tokio::task::block_in_place(|| tokio::runtime::Handle::current().block_on(f));
    assert_eq!(st, Some(Status::Ok));
    match v {
        Some(Value::Array(items)) => items
            .into_iter()
            .filter_map(|i| match i {
                Value::Map(m) => match m.get("thumbprint") {
                    Some(Value::Str(s)) => Some(s.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The client's subscriptions against the simulator: a changing node
/// keeps coming, a set on the server shows without a read, a deadband
/// holds small changes back, a node in error fails its point only.
#[tokio::test(flavor = "multi_thread")]
async fn subscriptions_follow_the_server() {
    let d = dir();
    let pki = d.0.join("server-pki");
    sim::ensure_server_cert(&pki).unwrap();
    let s = sim::spawn(Options {
        pki_dir: pki,
        ..Default::default()
    })
    .await
    .unwrap();
    let line = |n: &str| format!("s=Line1.{n}");
    let points = map(&[
        ("dbl", pt(&line("Double"), &[])),
        ("sp", pt(&line("Setpoint"), &[])),
        (
            "banded",
            pt(&line("Setpoint"), &[("deadband", 10.0.into())]),
        ),
        ("bad", pt(&line("Bad"), &[])),
        ("gone", pt(&line("Int32"), &[])),
    ]);
    let h = start_in(
        client_tree(
            &s.url(),
            &[],
            &[
                ("namespace_uri", NS.into()),
                ("subscribe", Value::Bool(true)),
                ("publish_ms", Value::UInt(100)),
            ],
            points,
        ),
        &d.0.join("cli"),
    )
    .await;
    wait_state(&h, "c1/d1", "connected").await;
    let num = |p: &str| {
        val(&h, p)
            .filter(|(_, q)| *q == Quality::Good)
            .and_then(|(v, _)| v.as_f64())
    };
    wait("first value", || num("c1/d1/dbl").is_some()).await;
    let first = num("c1/d1/dbl").unwrap();
    wait("the counter goes on", || {
        num("c1/d1/dbl").is_some_and(|x| x >= first + 3.0)
    })
    .await;
    wait("the bad node fails", || {
        val(&h, "c1/d1/bad").is_some_and(|(_, q)| q != Quality::Good)
    })
    .await;
    assert_eq!(num("c1/d1/gone"), Some(42.0));
    s.set("Setpoint", 4.0f64);
    wait("a set on the server shows", || num("c1/d1/sp") == Some(4.0)).await;
    // within the deadband of the first value (0): held back
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(num("c1/d1/banded"), Some(0.0));
    s.set("Setpoint", 15.0f64);
    wait("beyond the deadband", || num("c1/d1/banded") == Some(15.0)).await;
    h.stop().await;
}

fn logs() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_test_writer()
        .try_init();
}

/// A node deleted on a server that does not tell its monitored items (the
/// simulator's in-memory node manager): the node check finds it, and the
/// point fails with why instead of keeping its last value as good.
#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_node_fails_its_subscribed_point() {
    logs();
    let d = dir();
    let pki = d.0.join("server-pki");
    sim::ensure_server_cert(&pki).unwrap();
    let s = sim::spawn(Options {
        pki_dir: pki,
        ..Default::default()
    })
    .await
    .unwrap();
    let points = map(&[
        ("gone", pt("s=Line1.Double", &[])),
        ("stays", pt("s=Line1.Setpoint", &[])),
    ]);
    let h = start_in(
        client_tree(
            &s.url(),
            &[],
            &[
                ("namespace_uri", NS.into()),
                ("subscribe", Value::Bool(true)),
                ("publish_ms", Value::UInt(100)),
                ("node_check_s", Value::Float(0.3)),
            ],
            points,
        ),
        &d.0.join("cli"),
    )
    .await;
    wait_state(&h, "c1/d1", "connected").await;
    // the counter's notifications: the point's value is the last one
    let num = |h: &H| {
        val(h, "c1/d1/gone")
            .filter(|(_, q)| *q == Quality::Good)
            .and_then(|(v, _)| v.as_f64())
    };
    wait("first value", || num(&h).is_some()).await;
    let first = num(&h).unwrap();
    wait("notifications", || {
        num(&h).is_some_and(|x| x >= first + 2.0)
    })
    .await;
    s.remove("Double");
    wait("the deleted node fails its point", || {
        val(&h, "c1/d1/gone").is_some_and(|(_, q)| q != Quality::Good)
    })
    .await;
    assert!(
        val(&h, "c1/d1/stays").is_some_and(|(_, q)| q == Quality::Good),
        "the other point stays good"
    );
    h.stop().await;
}

/// X.509 user tokens: a client that proves the key of a certificate in
/// `user_certs_pem` logs in with the writer's rights; another certificate
/// opens no session.
#[tokio::test(flavor = "multi_thread")]
async fn x509_users_log_in_as_the_writer() {
    logs();
    let d = dir();
    let port = free_port();
    let (cert, key) = keypair("urn:test:user:alice");
    let (other, other_key) = keypair("urn:test:user:mallory");
    // its last valid moment is when it was made
    let (old, old_key) = keypair_for("urn:test:user:old", 0);
    let points = map(&[(
        "sp",
        served(
            "s=Line.Sp",
            &[
                ("data_type", "Double".into()),
                ("writable", Value::Bool(true)),
            ],
        ),
    )]);
    let srv = start_in(
        server_tree(
            port,
            &[
                ("security_mode", Value::from("none")),
                ("user_certs_pem", Value::from(format!("{cert}\n{old}"))),
            ],
            &[("d1", points)],
        ),
        &d.0.join("srv"),
    )
    .await;
    wait_state(&srv, "srv/d1", "connected").await;
    assert_eq!(
        set(&srv, "srv/d1/sp", Value::Float(1.0)).await,
        Some(Status::Ok)
    );
    let url = format!("opc.tcp://127.0.0.1:{port}/");
    let as_user = |c: &str, k: &str| {
        vec![
            ("identity", Value::from("certificate")),
            ("user_cert_pem", Value::from(c)),
            ("user_key_pem", Value::from(k)),
        ]
    };
    let cli = start_in(
        client_tree(
            &url,
            &as_user(&cert, &key),
            &[("namespace_uri", SERVER_NS.into())],
            map(&[("sp", pt("s=Line.Sp", &[("writable", Value::Bool(true))]))]),
        ),
        &d.0.join("cli"),
    )
    .await;
    wait_state(&cli, "c1/d1", "connected").await;
    wait("the user reads", || {
        good(&cli, "c1/d1/sp", Value::Float(1.0))
    })
    .await;
    assert_eq!(
        set(&cli, "c1/d1/sp", Value::Float(2.5)).await,
        Some(Status::Ok)
    );
    wait("the user's write reaches the tree", || {
        good(&srv, "srv/d1/sp", Value::Float(2.5))
    })
    .await;
    cli.stop().await;

    // longer than the server's one second before a refusal
    for (who, c, k) in [("unknown", &other, &other_key), ("expired", &old, &old_key)] {
        let mut wrong = as_user(c, k);
        wrong.push(("request_timeout_ms", Value::UInt(5000)));
        let bad = start_in(
            client_tree(
                &url,
                &wrong,
                &[("namespace_uri", SERVER_NS.into())],
                map(&[("sp", pt("s=Line.Sp", &[]))]),
            ),
            &d.0.join(who),
        )
        .await;
        wait(&format!("an {who} user certificate fails"), || {
            assert_ne!(state(&bad, "c1/d1").as_deref(), Some("connected"), "{who}");
            error(&bad, "c1").contains("IdentityToken")
        })
        .await;
        bad.stop().await;
    }
    srv.stop().await;
}
