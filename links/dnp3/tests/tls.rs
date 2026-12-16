//! DNP3 over TLS (IEC 62351-3) against the outstation simulator on
//! loopback: a `tcp_client` with mutual TLS reads it, one without a
//! certificate or trusting another CA reads nothing; outstations dial in
//! to a `tcp_listener` over mutual TLS, and one without a certificate is
//! never a session (`TestHarness`: in-memory Zenoh session).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use wyrm_core::{Perm, Value};
use wyrm_link_dnp3::objects::PointType;
use wyrm_link_dnp3::sim::{self, Config};
use wyrm_link_dnp3::{tls, Dnp3};
use wyrm_link_sdk::driver::{Params, Tree};
use wyrm_link_sdk::TestHarness;

type H = TestHarness<Dnp3>;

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

fn new_ca() -> Ca {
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

fn key(pem: &str) -> tls::Key {
    tls::Key::of(&BTreeMap::from([(tls::KEY.to_owned(), Value::from(pem))])).unwrap()
}

/// The outstation's TLS server: its certificate, masters `ca` signed.
fn outstation_tls(ca: &Ca) -> Arc<rustls::ServerConfig> {
    let (cert, k) = leaf(ca, "outstation.test");
    tls::server_config(&cert, &key(&k), &ca.pem).unwrap()
}

fn point() -> Value {
    map(&[(
        "ai_0",
        map(&[
            ("type", Value::from("analog_input")),
            ("index", Value::UInt(0)),
            ("poll_s", Value::Float(0.1)),
        ]),
    )])
}

fn client(port: u16, extra: &[(&str, Value)]) -> Tree {
    let mut c = vec![
        ("kind", Value::from("tcp_client")),
        ("host", Value::from("127.0.0.1")),
        ("port", Value::UInt(port.into())),
        ("timeout_ms", Value::UInt(1000)),
        ("tls", Value::Bool(true)),
        ("server_name", Value::from("outstation.test")),
        (
            "devices",
            map(&[(
                "d1",
                map(&[
                    ("outstation_address", Value::UInt(1024)),
                    ("event_s", Value::Float(0.2)),
                    ("points", point()),
                ]),
            )]),
        ),
    ];
    c.extend_from_slice(extra);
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

fn val(h: &H, p: &str) -> Option<Value> {
    h.ctx().last(p).map(|s| s.v)
}

async fn wait(what: &str, mut f: impl FnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    while !f() {
        assert!(tokio::time::Instant::now() < deadline, "timeout: {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn error_text(h: &H, p: &str) -> String {
    match val(h, &format!("{p}/error")) {
        Some(Value::Str(e)) => e,
        _ => String::new(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_reads_an_outstation_over_mutual_tls() {
    let ca = new_ca();
    let sim = sim::listen_tls("127.0.0.1:0", Config::default(), outstation_tls(&ca))
        .await
        .unwrap();
    sim.set(PointType::AnalogInput, 0, 21.5);
    let port = sim.addr().unwrap().port();
    let (cert, k) = leaf(&ca, "master.test");
    let h = H::start(client(
        port,
        &[
            ("ca_pem", Value::from(ca.pem.as_str())),
            ("cert_pem", Value::from(cert.as_str())),
            ("key_pem", Value::from(k.as_str())),
        ],
    ))
    .await;
    wait("ai_0", || val(&h, "c1/d1/ai_0") == Some(Value::Float(21.5))).await;
    // the key is never shown
    let (_, m) = h.meta("c1").await;
    assert!(!format!("{m:?}").contains("PRIVATE KEY"));
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_without_a_certificate_or_the_ca_reads_nothing() {
    let ca = new_ca();
    let sim = sim::listen_tls("127.0.0.1:0", Config::default(), outstation_tls(&ca))
        .await
        .unwrap();
    let port = sim.addr().unwrap().port();
    // no certificate: the outstation refuses the handshake
    let h = H::start(client(port, &[("ca_pem", Value::from(ca.pem.as_str()))])).await;
    // (TLS 1.3: the client's handshake ends before the outstation checks
    // its certificate, so the refusal comes as the first read fails)
    wait("refused", || !error_text(&h, "c1").is_empty()).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(val(&h, "c1/d1/ai_0").is_none(), "{}", error_text(&h, "c1"));
    h.stop().await;
    // a master that trusts another CA refuses the outstation
    let other = new_ca();
    let (cert, k) = leaf(&other, "master.test");
    let h = H::start(client(
        port,
        &[
            ("ca_pem", Value::from(other.pem.as_str())),
            ("cert_pem", Value::from(cert.as_str())),
            ("key_pem", Value::from(k.as_str())),
        ],
    ))
    .await;
    wait("TLS error", || error_text(&h, "c1").contains("TLS")).await;
    assert!(val(&h, "c1/d1/ai_0").is_none());
    h.stop().await;
}

fn listener(port: u16, ca: &Ca) -> Tree {
    let (cert, k) = leaf(ca, "master.test");
    Tree(map(&[(
        "connections",
        map(&[(
            "c1",
            map(&[
                ("kind", "tcp_listener".into()),
                ("listen_port", Value::UInt(port.into())),
                ("timeout_ms", Value::UInt(1000)),
                ("tls", Value::Bool(true)),
                ("cert_pem", Value::from(cert.as_str())),
                ("key_pem", Value::from(k.as_str())),
                ("client_ca_pem", Value::from(ca.pem.as_str())),
            ]),
        )]),
    )]))
}

/// An outstation's TLS client: trusts `ca` for the master's name, shows
/// its own certificate when `cert` is given.
fn dialer_tls(ca: &Ca, cert: Option<&Ca>) -> Arc<rustls::ClientConfig> {
    match cert {
        Some(signer) => {
            let (c, k) = leaf(signer, "outstation.test");
            tls::client_config(&ca.pem, &c, &key(&k)).unwrap()
        }
        None => tls::client_config(&ca.pem, "", &key("")).unwrap(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn outstations_dial_in_over_mutual_tls() {
    let ca = new_ca();
    let port = free_port();
    let h = H::start(listener(port, &ca)).await;
    wait("listening", || {
        state(&h, "c1").as_deref() == Some("connected")
    })
    .await;
    let to = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let name = tls::server_name("master.test").unwrap();
    // without a certificate: never a session
    let stranger = sim::dial_tls(
        to,
        Config {
            address: 66,
            ..Config::default()
        },
        dialer_tls(&ca, None),
        name.clone(),
    );
    // a certificate of another CA: never a session either
    let foreign = new_ca();
    let forger = sim::dial_tls(
        to,
        Config {
            address: 67,
            ..Config::default()
        },
        dialer_tls(&ca, Some(&foreign)),
        name.clone(),
    );
    let good = sim::dial_tls(
        to,
        Config {
            address: 77,
            ..Config::default()
        },
        dialer_tls(&ca, Some(&ca)),
        name,
    );
    good.set(PointType::AnalogInput, 0, 5.0);
    wait("outstation_77 connected", || {
        state(&h, "c1/outstation_77").as_deref() == Some("connected")
    })
    .await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(h.meta("c1/outstation_66").await.1.is_none());
    assert!(h.meta("c1/outstation_67").await.1.is_none());
    stranger.stop();
    forger.stop();
    good.stop();
    h.stop().await;
}

#[test]
fn tls_params_are_checked_and_the_key_is_never_shown() {
    let parse = |kv: &[(&str, Value)]| {
        let mut all = vec![("host", Value::from("h"))];
        all.extend_from_slice(kv);
        let m = wyrm_link_sdk::driver::params::normalize(
            &wyrm_link_dnp3::TcpClient::schema(),
            &map(&all),
        )?;
        wyrm_link_dnp3::TcpClient::from_map(&m)
    };
    parse(&[]).unwrap();
    assert!(parse(&[("tls", Value::Bool(true))]).is_err(), "no ca_pem");
    assert!(parse(&[("cert_pem", Value::from("x"))]).is_err(), "no tls");
    let ca = new_ca();
    let tls = [
        ("tls", Value::Bool(true)),
        ("ca_pem", Value::from(ca.pem.as_str())),
    ];
    let c = parse(&tls).unwrap();
    assert!(format!("{:?}", c.key).contains("***"));
    let mut bad = tls.to_vec();
    let (cert, _) = leaf(&ca, "master.test");
    bad.push(("cert_pem", Value::from(cert.as_str())));
    bad.push(("key_pem", Value::from("SECRET-NOT-PEM")));
    let e = parse(&bad).unwrap_err().to_string();
    assert!(!e.contains("SECRET"), "{e}");
}

/// The outstation side (`tcp_server`) over mutual TLS: the link's own
/// master reads it, a master without the CA's certificate does not.
#[tokio::test(flavor = "multi_thread")]
async fn the_outstation_side_serves_over_mutual_tls() {
    let ca = new_ca();
    let (scert, skey) = leaf(&ca, "outstation.test");
    let port = free_port();
    let server = map(&[
        ("kind", Value::from("tcp_server")),
        ("listen_port", Value::UInt(port.into())),
        ("tls", Value::Bool(true)),
        ("cert_pem", Value::from(scert.as_str())),
        ("key_pem", Value::from(skey.as_str())),
        ("client_ca_pem", Value::from(ca.pem.as_str())),
        (
            "devices",
            map(&[(
                "o1",
                map(&[
                    ("outstation_address", Value::UInt(1024)),
                    ("points", point()),
                ]),
            )]),
        ),
    ]);
    let (mcert, mkey) = leaf(&ca, "master.test");
    let Tree(Value::Map(mut conns)) = client(
        port,
        &[
            ("ca_pem", Value::from(ca.pem.as_str())),
            ("cert_pem", Value::from(mcert.as_str())),
            ("key_pem", Value::from(mkey.as_str())),
        ],
    ) else {
        panic!("a map")
    };
    if let Some(Value::Map(c)) = conns.get_mut("connections") {
        c.insert("srv".into(), server);
    }
    let h = H::start(Tree(Value::Map(conns))).await;
    let a = h.set("srv/o1/ai_0", 21.5, Some(h.ptok(Perm::Write))).await;
    assert!(a.err.is_none(), "{:?}", a.err);
    // served as g30 v1 (int32): 22
    wait("ai_0", || val(&h, "c1/d1/ai_0") == Some(Value::Float(22.0))).await;
    // no warning: TLS with client CAs on loopback
    assert!(error_text(&h, "srv").is_empty());
    // a master without a certificate gets nothing
    let other = H::start(client(port, &[("ca_pem", Value::from(ca.pem.as_str()))])).await;
    wait("refused", || !error_text(&other, "c1").is_empty()).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(val(&other, "c1/d1/ai_0").is_none());
    other.stop().await;
    h.stop().await;
}
