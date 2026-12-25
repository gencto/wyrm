//! The tunnel's listener (ADR 0080) end to end: a gateway with both listeners, a team that
//! publishes its keys over HTTP on loopback, raw HTTP/1.1.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use wyrm_core::codec::{from_slice, to_vec};
use wyrm_core::Value;
use wyrm_gateway::{AccessConfig, AuditEvent, Gateway, GatewayConfig, TunnelConfig, Via};
use wyrm_link_sdk::harness::{isolated_config, SITE};

const PW: &str = "admin password";
const AUD: &str = "0123456789abcdef";

/// A team of Cloudflare Access: its signing key and the endpoint of its keys.
struct Team {
    url: String,
    key: Vec<u8>,
    reads: Arc<AtomicUsize>,
}

impl Team {
    async fn start() -> Self {
        let rng = wyrm_core::rand::secure_random();
        let alg = &ECDSA_P256_SHA256_FIXED_SIGNING;
        let key = EcdsaKeyPair::generate_pkcs8(alg, &rng).unwrap();
        let pair = EcdsaKeyPair::from_pkcs8(alg, key.as_ref(), &rng).unwrap();
        let p = pair.public_key().as_ref();
        let doc = serde_json::json!({ "keys": [{
            "kty": "EC", "crv": "P-256", "use": "sig", "alg": "ES256", "kid": "k1",
            "x": URL_SAFE_NO_PAD.encode(&p[1..33]), "y": URL_SAFE_NO_PAD.encode(&p[33..65]),
        }]})
        .to_string();
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let reads = Arc::new(AtomicUsize::new(0));
        let seen = reads.clone();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                let mut buf = [0u8; 2048];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]).to_string();
                assert!(head.starts_with("GET /cdn-cgi/access/certs "), "{head}");
                seen.fetch_add(1, Ordering::SeqCst);
                let _ = s
                    .write_all(
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{doc}",
                            doc.len()
                        )
                        .as_bytes(),
                    )
                    .await;
            }
        });
        Self {
            url,
            key: key.as_ref().to_vec(),
            reads,
        }
    }

    fn assertion(&self, aud: &str, kid: &str) -> String {
        let now = wyrm_core::clock::now_s();
        let part = |v: serde_json::Value| URL_SAFE_NO_PAD.encode(v.to_string());
        let signed = format!(
            "{}.{}",
            part(serde_json::json!({ "alg": "ES256", "kid": kid })),
            part(serde_json::json!({
                "iss": self.url, "aud": [aud], "iat": now, "nbf": now, "exp": now + 600,
                "email": "dana@example.com", "type": "app",
            }))
        );
        let rng = wyrm_core::rand::secure_random();
        let pair =
            EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &self.key, &rng).unwrap();
        let sig = pair.sign(&rng, signed.as_bytes()).unwrap();
        format!("{signed}.{}", URL_SAFE_NO_PAD.encode(sig.as_ref()))
    }
}

struct Env {
    lan: SocketAddr,
    tunnel: SocketAddr,
    session: zenoh::Session,
    stop: Option<oneshot::Sender<()>>,
    audit: Arc<Mutex<Vec<AuditEvent>>>,
}

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("wyrm-gw-tunnel-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

impl Env {
    async fn start(name: &str, access: Option<AccessConfig>) -> Self {
        let mut cfg = GatewayConfig::new(SITE, temp_dir(name), "127.0.0.1:0".parse().unwrap());
        cfg.tunnel = Some(TunnelConfig {
            listen: "127.0.0.1:0".parse().unwrap(),
            hostname: "plant.example.com".into(),
            access,
        });
        let gw = Gateway::open(cfg, b"test state key").unwrap();
        let audit = Arc::new(Mutex::new(Vec::new()));
        let sink = audit.clone();
        gw.set_audit(move |e| sink.lock().unwrap().push(e));
        gw.ensure_admin("root", PW).unwrap();
        let session = zenoh::open(isolated_config()).await.unwrap();
        let (stop, rx) = oneshot::channel::<()>();
        tokio::spawn(gw.clone().serve(session.clone(), async {
            let _ = rx.await;
        }));
        let lan = tokio::time::timeout(Duration::from_secs(5), gw.local_addr())
            .await
            .unwrap();
        let tunnel = gw.tunnel_addr().expect("bound before the gateway tells");
        Self {
            lan,
            tunnel,
            session,
            stop: Some(stop),
            audit,
        }
    }

    async fn stop(mut self) {
        let _ = self.stop.take().unwrap().send(());
        let _ = self.session.close().await;
        // both listeners go
        for _ in 0..500 {
            if TcpStream::connect(self.tunnel).await.is_err()
                && TcpStream::connect(self.lan).await.is_err()
            {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("a listener is still there");
    }

    fn last_failure(&self) -> (String, Option<Via>) {
        let a = self.audit.lock().unwrap();
        a.iter()
            .rev()
            .find_map(|e| match e {
                AuditEvent::LoginFailed { ip, .. } => Some((ip.to_string(), ip.via())),
                _ => None,
            })
            .expect("audited")
    }
}

async fn http(
    at: SocketAddr,
    method: &str,
    path: &str,
    body: Option<Value>,
    headers: &[(&str, &str)],
) -> (u16, Value) {
    let body = body.map(|b| to_vec(&b).unwrap()).unwrap_or_default();
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: plant.example.com\r\nConnection: close\r\nContent-Type: application/cbor\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("\r\n");
    let mut msg = req.into_bytes();
    msg.extend_from_slice(&body);
    let mut s = TcpStream::connect(at).await.unwrap();
    s.write_all(&msg).await.unwrap();
    let mut resp = Vec::new();
    tokio::time::timeout(Duration::from_secs(15), s.read_to_end(&mut resp))
        .await
        .expect("an answer in time")
        .unwrap();
    let split = resp.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&resp[..split]).to_string();
    (
        head.split(' ').nth(1).unwrap().parse().unwrap(),
        from_slice(&resp[split + 4..]).unwrap_or(Value::Null),
    )
}

fn login(user: &str, password: &str) -> Option<Value> {
    Some(Value::Map(
        [("user", user), ("password", password)]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), Value::from(v)))
            .collect(),
    ))
}

fn field<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    match v {
        Value::Map(m) => m.get(k),
        _ => None,
    }
}

fn code(v: &Value) -> Option<&Value> {
    field(v, "code")
}

#[tokio::test(flavor = "multi_thread")]
async fn access_vouches_for_every_request_on_the_tunnel_only() {
    let team = Team::start().await;
    let env = Env::start(
        "access",
        Some(AccessConfig {
            team_url: team.url.clone(),
            audiences: vec![AUD.into()],
        }),
    )
    .await;
    let refused = Value::from("access_required");
    // nothing goes in without the assertion, not even what is public on the plant network
    for path in ["/api/info", "/api/me", "/api/ws", "/nowhere"] {
        let (st, v) = http(env.tunnel, "GET", path, None, &[]).await;
        assert_eq!((st, code(&v)), (403, Some(&refused)), "{path}: {v:?}");
    }
    assert_eq!(team.reads.load(Ordering::SeqCst), 0, "no token, no read");
    let (st, _) = http(env.lan, "GET", "/api/info", None, &[]).await;
    assert_eq!(st, 200, "the other listener asks for nothing");

    let good = team.assertion(AUD, "k1");
    let h = |t: &str| [("Cf-Access-Jwt-Assertion", t.to_owned())];
    let get = |path: &'static str, t: String| async move {
        let h = h(&t);
        let h: Vec<(&str, &str)> = h.iter().map(|(k, v)| (*k, v.as_str())).collect();
        http(env.tunnel, "GET", path, None, &h).await
    };
    let (st, v) = get("/api/info", good.clone()).await;
    assert_eq!(st, 200, "{v:?}");
    assert_eq!(field(&v, "tls"), Some(&Value::Bool(true)));
    // it opens the door and is no login
    let (st, v) = get("/api/me", good.clone()).await;
    assert_eq!((st, code(&v)), (401, None), "{v:?}");
    // another application of the same team, a changed token, an unknown key
    let (st, _) = get("/api/info", team.assertion("other", "k1")).await;
    assert_eq!(st, 403);
    let (st, _) = get("/api/info", format!("{}A", &good[..good.len() - 2])).await;
    assert_eq!(st, 403);
    for _ in 0..20 {
        let (st, _) = get("/api/info", team.assertion(AUD, "k2")).await;
        assert_eq!(st, 403);
    }
    assert_eq!(
        team.reads.load(Ordering::SeqCst),
        1,
        "unknown keys do not make the gateway ask the team again and again"
    );
    let (st, _) = http(
        env.tunnel,
        "POST",
        "/api/login",
        login("root", PW),
        &[
            ("Cf-Access-Jwt-Assertion", &good),
            ("Cf-Connecting-IP", "203.0.113.7"),
        ],
    )
    .await;
    assert_eq!(st, 200);
    env.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_team_that_does_not_answer_lets_nobody_in() {
    // a port nobody listens on
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    drop(l);
    let team = Team::start().await;
    let env = Env::start(
        "away",
        Some(AccessConfig {
            team_url: url,
            audiences: vec![AUD.into()],
        }),
    )
    .await;
    let t = team.assertion(AUD, "k1");
    let (st, v) = http(
        env.tunnel,
        "GET",
        "/api/info",
        None,
        &[("Cf-Access-Jwt-Assertion", &t)],
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (503, Some(&Value::from("access_unreachable"))),
        "{v:?}"
    );
    env.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_counts_at_the_address_cloudflare_names() {
    let env = Env::start("address", None).await;
    let fail = |at: SocketAddr, user: String, ip: String| async move {
        let h = [("Cf-Connecting-IP", ip.as_str())];
        http(at, "POST", "/api/login", login(&user, "x"), &h)
            .await
            .0
    };
    assert_eq!(
        fail(env.tunnel, "a".into(), "203.0.113.7".into()).await,
        401
    );
    assert_eq!(
        env.last_failure(),
        ("203.0.113.7 via=tunnel".into(), Some(Via::Tunnel))
    );
    // the header means nothing on the plant network's listener
    assert_eq!(fail(env.lan, "a".into(), "203.0.113.7".into()).await, 401);
    assert_eq!(env.last_failure(), ("127.0.0.1".into(), None));
    // one client past its bound leaves another alone
    for _ in 0..4 {
        fail(env.tunnel, "a".into(), "203.0.113.7".into()).await;
    }
    assert_eq!(
        fail(env.tunnel, "a".into(), "203.0.113.7".into()).await,
        429
    );
    assert_eq!(
        fail(env.tunnel, "a".into(), "203.0.113.8".into()).await,
        401
    );
    // no first admin from the internet
    let (st, v) = http(env.tunnel, "POST", "/api/setup", login("x", "y"), &[]).await;
    assert_eq!(
        (st, code(&v)),
        (403, Some(&Value::from("setup_local_only"))),
        "{v:?}"
    );
    env.stop().await;
}

#[test]
fn a_tunnel_off_loopback_is_refused_at_open() {
    let mut cfg = GatewayConfig::new(SITE, temp_dir("bad"), "127.0.0.1:0".parse().unwrap());
    cfg.tunnel = Some(TunnelConfig {
        listen: "0.0.0.0:8446".parse().unwrap(),
        hostname: "plant.example.com".into(),
        access: None,
    });
    let e = Gateway::open(cfg, b"k").err().expect("refused").to_string();
    assert!(e.contains("loopback"), "{e}");
}
