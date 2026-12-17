//! IEC 62351-3 TLS of the `iec104` link: its own `tcp_client` reads a
//! `tcp_server` over mutual TLS on loopback; a client without a
//! certificate and a client that trusts another CA get nothing
//! (`TestHarness`: in-memory Zenoh session).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair};
use std::time::Duration;
use wyrm_core::{Perm, Status, Value};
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

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// A CA: its PEM and what signs with it.
struct Ca {
    pem: String,
    issuer: Issuer<'static, KeyPair>,
}

fn ca() -> Ca {
    let key = KeyPair::generate().unwrap();
    let mut p = CertificateParams::new(Vec::<String>::new()).unwrap();
    p.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let cert = p.self_signed(&key).unwrap();
    Ca {
        pem: cert.pem(),
        issuer: Issuer::new(p, key),
    }
}

/// A certificate for `name` signed by `ca`, and its key, as PEM.
fn leaf(ca: &Ca, name: &str) -> (String, String) {
    let key = KeyPair::generate().unwrap();
    let cert = CertificateParams::new(vec![name.to_owned()])
        .unwrap()
        .signed_by(&key, &ca.issuer)
        .unwrap();
    (cert.pem(), key.serialize_pem())
}

const TIMERS: [(&str, Value); 4] = [
    ("t1_s", Value::Float(2.0)),
    ("t2_s", Value::Float(0.5)),
    ("t3_s", Value::Float(1.0)),
    ("timeout_ms", Value::UInt(2000)),
];

fn station(ca: u64) -> Value {
    map(&[(
        "st",
        map(&[
            ("common_address", Value::UInt(ca)),
            (
                "points",
                map(&[(
                    "temp",
                    map(&[
                        ("type", Value::from("float")),
                        ("ioa", Value::UInt(100)),
                        ("poll_s", Value::Float(0.1)),
                    ]),
                )]),
            ),
        ]),
    )])
}

fn client(port: u16, extra: &[(&str, Value)]) -> Value {
    let mut c = vec![
        ("kind", Value::from("tcp_client")),
        ("host", Value::from("127.0.0.1")),
        ("port", Value::UInt(port.into())),
        ("t0_s", Value::Float(2.0)),
        ("devices", station(7)),
    ];
    c.extend_from_slice(&TIMERS);
    c.extend_from_slice(extra);
    map(&c)
}

fn state(h: &H, base: &str) -> Option<String> {
    match h.ctx().last(&format!("{base}/status"))?.v {
        Value::UInt(i) => wyrm_link_sdk::driver::NodeState::NAMES
            .get(usize::try_from(i).unwrap())
            .map(|s| (*s).to_owned()),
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
    h.ctx().last(p).map(|s| s.v)
}

#[tokio::test(flavor = "multi_thread")]
async fn mutual_tls_lets_only_the_clients_of_the_ca_in() {
    let site = ca();
    let other = ca();
    let (server_cert, server_key) = leaf(&site, "localhost");
    let (client_cert, client_key) = leaf(&site, "scada");
    let (stranger_cert, stranger_key) = leaf(&other, "stranger");
    let port = free_port();
    let mut s = vec![
        ("kind", Value::from("tcp_server")),
        ("listen_host", Value::from("127.0.0.1")),
        ("listen_port", Value::UInt(port.into())),
        ("max_clients", Value::UInt(4)),
        ("tls", Value::Bool(true)),
        ("cert_pem", Value::from(server_cert.as_str())),
        ("key_pem", Value::from(server_key.as_str())),
        ("client_ca_pem", Value::from(site.pem.as_str())),
        ("devices", station(7)),
    ];
    s.extend_from_slice(&TIMERS);
    let tls = |cert: &str, key: &str, trust: &str| {
        vec![
            ("tls", Value::Bool(true)),
            ("ca_pem", Value::from(trust)),
            ("server_name", Value::from("localhost")),
            ("cert_pem", Value::from(cert)),
            ("key_pem", Value::from(key)),
        ]
    };
    // the key as a one-line form field leaves it: line ends dropped
    let one_line = client_key.replace('\n', "");
    let tree = Tree(map(&[(
        "connections",
        map(&[
            ("s1", map(&s)),
            (
                "good",
                client(port, &tls(&client_cert, &one_line, &site.pem)),
            ),
            ("bare", client(port, &tls("", "", &site.pem))),
            (
                "stranger",
                client(port, &tls(&stranger_cert, &stranger_key, &site.pem)),
            ),
            (
                "trusts_other",
                client(port, &tls(&client_cert, &client_key, &other.pem)),
            ),
        ]),
    )]));
    let h = H::start(tree).await;
    wait("s1 connected", || {
        state(&h, "s1").as_deref() == Some("connected")
    })
    .await;
    let att = h.set("s1/st/temp", 21.5, Some(h.ptok(Perm::Write))).await;
    assert!(
        matches!(
            att.status,
            Some(wyrm_core::status::StatusCode::Known(Status::Ok))
        ),
        "{att:?}"
    );
    wait("good reads over TLS", || {
        val(&h, "good/st/temp") == Some(Value::Float(21.5))
    })
    .await;
    assert_eq!(state(&h, "good").as_deref(), Some("connected"));
    // the server shows no warning: TLS with client certificates
    let (_, m) = h.meta("s1/status").await;
    assert!(!format!("{m:?}").contains("authentication"), "{m:?}");
    for c in ["bare", "stranger", "trusts_other"] {
        wait(&format!("{c} failed"), || {
            state(&h, c).as_deref() == Some("failed")
        })
        .await;
        assert_eq!(val(&h, &format!("{c}/st/temp")), None, "{c}");
    }
    let err = |c: &str| match val(&h, &format!("{c}/error")) {
        Some(Value::Str(s)) => s,
        other => panic!("{c} error: {other:?}"),
    };
    assert!(
        err("trusts_other").contains("TLS"),
        "{}",
        err("trusts_other")
    );
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tls_server_without_client_cas_beyond_loopback_warns() {
    let site = ca();
    let (cert, key) = leaf(&site, "localhost");
    let mut s = vec![
        ("kind", Value::from("tcp_server")),
        ("listen_host", Value::from("0.0.0.0")),
        ("listen_port", Value::UInt(free_port().into())),
        ("tls", Value::Bool(true)),
        ("cert_pem", Value::from(cert.as_str())),
        ("key_pem", Value::from(key.as_str())),
        ("devices", map(&[])),
    ];
    s.extend_from_slice(&TIMERS);
    let h = H::start(Tree(map(&[("connections", map(&[("s1", map(&s))]))]))).await;
    wait("s1 connected", || {
        state(&h, "s1").as_deref() == Some("connected")
    })
    .await;
    let (_, m) = h.meta("s1/status").await;
    assert!(format!("{m:?}").contains("takes any client"), "{m:?}");
    h.stop().await;
}
