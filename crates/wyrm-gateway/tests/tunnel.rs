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
use wyrm_gateway::{
    AccessConfig, AuditEvent, Gateway, GatewayConfig, McpConfig, TunnelConfig, Via,
};
use wyrm_gateway_client::{AccessToken, Endpoint};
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
        Self::start_with(name, access, None).await
    }

    async fn start_with(name: &str, access: Option<AccessConfig>, mcp: Option<McpConfig>) -> Self {
        let mut cfg = GatewayConfig::new(SITE, temp_dir(name), "127.0.0.1:0".parse().unwrap());
        cfg.tunnel = Some(TunnelConfig {
            listen: "127.0.0.1:0".parse().unwrap(),
            hostname: "plant.example.com".into(),
            access,
        });
        cfg.mcp = mcp;
        Self::run(cfg).await
    }

    async fn run(cfg: GatewayConfig) -> Self {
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
            mcp_without_access: false,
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

/// Studio learns that two addresses are one gateway from a session, and from nothing else: an
/// answer anybody can give would let a stranger's address into a known broker (ADR 0080,
/// amendment 2026-12-27).
#[tokio::test(flavor = "multi_thread")]
async fn only_a_logged_in_person_learns_the_tunnels_address() {
    let env = Env::start("own-address", None).await;
    let (st, v) = http(env.lan, "GET", "/api/info", None, &[]).await;
    assert_eq!((st, field(&v, "tunnel")), (200, None), "{v:?}");
    for at in [env.lan, env.tunnel] {
        let (st, v) = http(at, "POST", "/api/login", login("root", PW), &[]).await;
        assert_eq!((st, field(&v, "tunnel")), (200, None), "{v:?}");
        let Some(Value::Str(session)) = field(&v, "session") else {
            panic!("no session: {v:?}");
        };
        let bearer = format!("Bearer {session}");
        // the session is good at the other address too: that is how Studio tells one gateway
        // at two addresses from a stranger's name
        for me in [env.lan, env.tunnel] {
            let (st, v) = http(me, "GET", "/api/me", None, &[("Authorization", &bearer)]).await;
            assert_eq!(st, 200, "{v:?}");
            assert_eq!(
                field(&v, "tunnel"),
                Some(&Value::from("https://plant.example.com"))
            );
        }
    }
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
            mcp_without_access: false,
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

/// The code of the CA a client pinned for the main address, through the tunnel: to a logged-in
/// person only (`/api/info` there leaves the CA out).
#[tokio::test(flavor = "multi_thread")]
async fn a_logged_in_person_learns_the_ca_through_the_tunnel() {
    let dir = temp_dir("ca");
    std::fs::create_dir_all(&dir).unwrap();
    let ck = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    let (cert, key) = (dir.join("gw.crt"), dir.join("gw.key"));
    std::fs::write(&cert, ck.cert.pem()).unwrap();
    std::fs::write(&key, ck.signing_key.serialize_pem()).unwrap();
    let mut cfg = GatewayConfig::new(SITE, dir.join("state"), "127.0.0.1:0".parse().unwrap());
    cfg.tls = Some((cert, key));
    cfg.info.ca = Some(ck.cert.der().to_vec());
    cfg.tunnel = Some(TunnelConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        hostname: "plant.example.com".into(),
        access: None,
    });
    let env = Env::run(cfg).await;
    let (st, v) = http(env.tunnel, "GET", "/api/info", None, &[]).await;
    assert_eq!((st, field(&v, "ca_fp")), (200, None), "{v:?}");
    let (st, v) = http(env.tunnel, "POST", "/api/login", login("root", PW), &[]).await;
    assert_eq!((st, field(&v, "ca_fp")), (200, None), "{v:?}");
    let Some(Value::Str(session)) = field(&v, "session") else {
        panic!("no session: {v:?}");
    };
    let bearer = format!("Bearer {session}");
    let auth = [("Authorization", bearer.as_str())];
    let (st, v) = http(env.tunnel, "GET", "/api/me", None, &auth).await;
    let code = wyrm_gateway::devices::ca_fingerprint(ck.cert.der());
    assert_eq!(
        (st, field(&v, "ca_fp")),
        (200, Some(&Value::from(code.as_str()))),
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

/// Cloudflare in front of the tunnel for one service token: it ends TLS, lets only the
/// token through and vouches for it with the team's assertion; anyone else is sent to the
/// log-in page.
async fn edge(tunnel: SocketAddr, assertion: String) -> (SocketAddr, PathBuf) {
    let ck = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    let ca = std::env::temp_dir().join(format!("wyrm-gw-edge-{}.pem", std::process::id()));
    std::fs::write(&ca, ck.cert.pem()).unwrap();
    let key = rustls::pki_types::PrivateKeyDer::try_from(ck.signing_key.serialize_der()).unwrap();
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let tls = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![ck.cert.der().clone()], key)
        .unwrap();
    let tls = tokio_rustls::TlsAcceptor::from(Arc::new(tls));
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = l.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((s, _)) = l.accept().await {
            let (tls, assertion) = (tls.clone(), assertion.clone());
            tokio::spawn(async move {
                let mut s = tls.accept(s).await.unwrap();
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    head.push(s.read_u8().await.unwrap());
                }
                let head = String::from_utf8(head).unwrap();
                let has = |h: &str| head.to_lowercase().contains(&format!("\r\n{h}\r\n"));
                if !has("cf-access-client-id: id.access") || !has("cf-access-client-secret: s3") {
                    let no = "HTTP/1.1 302 Found\r\nLocation: https://acme.cloudflareaccess.com/cdn-cgi/access/login/x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                    s.write_all(no.as_bytes()).await.unwrap();
                    let _ = s.shutdown().await;
                    return;
                }
                let head = format!(
                    "{}\r\nCf-Access-Jwt-Assertion: {assertion}\r\n\r\n",
                    head.trim_end()
                );
                let mut t = TcpStream::connect(tunnel).await.unwrap();
                t.write_all(head.as_bytes()).await.unwrap();
                let _ = tokio::io::copy_bidirectional(&mut s, &mut t).await;
                let _ = s.shutdown().await;
            });
        }
    });
    (at, ca)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_passes_access_with_a_service_token() {
    let team = Team::start().await;
    let env = Env::start(
        "service-token",
        Some(AccessConfig {
            team_url: team.url.clone(),
            audiences: vec![AUD.into()],
            mcp_without_access: false,
        }),
    )
    .await;
    let (at, ca) = edge(env.tunnel, team.assertion(AUD, "k1")).await;
    let ep = |token: Option<(&str, &str)>| {
        Endpoint::parse(&format!("https://localhost:{}", at.port()), Some(&ca))
            .unwrap()
            .with_access(token.map(|(id, secret)| AccessToken::new(id, secret).unwrap()))
    };
    let login = |ep| wyrm_gateway_client::Gateway::login_at(ep, "root", PW);
    let why = |r: wyrm_gateway_client::Result<_>| r.err().expect("refused").to_string();
    // not "wrong user or password"
    let e = why(login(ep(None)).await);
    assert!(e.contains("WYR_ACCESS_ID"), "{e}");
    let e = why(login(ep(Some(("id.access", "other")))).await);
    assert!(e.contains("refused the service token"), "{e}");
    assert!(!e.contains("other"), "the secret is in no message: {e}");

    // the login, a GET, the WebSocket and the HTTP route of a large invoke
    let gw = login(ep(Some(("id.access", "s3")))).await.unwrap();
    assert_eq!(gw.me().await.unwrap().sub, "root");
    let conn = gw.connect().await.unwrap();
    let key = format!("wy/{SITE}/downstream/none");
    let big = Value::Map([("data".to_owned(), Value::Bytes(vec![0; 100_000]))].into());
    for args in [Value::Null, big] {
        let e = conn.invoke(&key, "put", args).await.unwrap_err();
        assert!(!e.to_string().contains("Access"), "{e}");
        assert!(
            matches!(e, wyrm_gateway_client::Error::Refused { .. }),
            "the gateway answered: {e}"
        );
    }
    let _ = std::fs::remove_file(ca);
    env.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn claudes_connector_passes_without_access_and_nothing_else_does() {
    let team = Team::start().await;
    let access = |mcp_without_access| {
        Some(AccessConfig {
            team_url: team.url.clone(),
            audiences: vec![AUD.into()],
            mcp_without_access,
        })
    };
    let mcp = || Some(McpConfig::new("https://plant.example.com"));
    let machine = [
        ("GET", "/.well-known/oauth-protected-resource"),
        ("GET", "/.well-known/oauth-protected-resource/mcp"),
        ("GET", "/.well-known/oauth-authorization-server"),
        ("POST", "/oauth/register"),
        ("POST", "/oauth/token"),
        ("POST", "/mcp"),
    ];
    let refused = Value::from("access_required");
    let env = Env::start_with("mcp-closed", access(false), mcp()).await;
    for (method, path) in machine {
        let (_, v) = http(env.tunnel, method, path, None, &[]).await;
        assert_eq!(code(&v), Some(&refused), "{path}");
    }
    env.stop().await;

    let env = Env::start_with("mcp-open", access(true), mcp()).await;
    for (method, path) in machine {
        let (st, v) = http(env.tunnel, method, path, None, &[]).await;
        assert_ne!(code(&v), Some(&refused), "{path}");
        assert_ne!(st, 404, "{path}");
    }
    // the endpoint asks for its own bearer
    let (st, _) = http(env.tunnel, "POST", "/mcp", None, &[]).await;
    assert_eq!(st, 401);
    // the person's sign-in page and everything else stay behind Access
    for path in [
        "/oauth/authorize",
        "/oauth/sso/x",
        "/api/login",
        "/api/me",
        "/mcp/../api/me",
        "/mcpx",
        "/.well-known/x",
    ] {
        for method in ["GET", "POST"] {
            let (st, v) = http(env.tunnel, method, path, None, &[]).await;
            assert_eq!((st, code(&v)), (403, Some(&refused)), "{method} {path}");
        }
    }
    env.stop().await;
}
