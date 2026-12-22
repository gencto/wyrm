//! Viewer servers (ADR 0078) end to end: a gateway on an isolated Zenoh session with a CA of
//! the test's own, raw HTTP/1.1.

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
use rcgen::{CertificateParams, CertificateSigningRequestParams, KeyPair, PublicKeyData};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::oneshot;
use wyrm_core::codec::{from_slice, to_vec};
use wyrm_core::{Status, Value};
use wyrm_gateway::viewers::{Issued, OwnNames, ViewerCa, ViewerCaError};
use wyrm_gateway::{
    viewer_request, AuditEvent, ClientAddr, DevicePolicy, Gateway, GatewayConfig, StepUp,
};
use wyrm_link_sdk::harness::{isolated_config, SITE};

const ADMIN_PW: &str = "admin password";
const USER_PW: &str = "user password";

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("wyrm-gw-viewer-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// A CA that keeps what it was asked for; `own` are the broker's names.
struct TestCa {
    /// `None`: the host does not tell.
    own: Mutex<Option<Vec<String>>>,
    asked: Mutex<Vec<(String, Vec<String>)>>,
}

impl TestCa {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            own: Mutex::new(Some(vec![
                "broker.example".into(),
                "10.0.0.1".into(),
                "*.gw.example".into(),
            ])),
            asked: Mutex::default(),
        })
    }
}

impl ViewerCa for TestCa {
    fn key_of(&self, csr_pem: &str) -> Result<Vec<u8>, ViewerCaError> {
        CertificateSigningRequestParams::from_pem(csr_pem)
            .map(|c| c.public_key.subject_public_key_info())
            .map_err(|e| ViewerCaError::Request(e.to_string()))
    }

    fn issue(&self, id: &str, names: &[String], csr_pem: &str) -> Result<Issued, ViewerCaError> {
        self.key_of(csr_pem)?;
        self.asked
            .lock()
            .unwrap()
            .push((id.to_owned(), names.to_vec()));
        Ok(Issued {
            certificate: format!("certificate of {id}"),
            ca: vec![1, 2, 3],
            not_after: 4_000_000_000,
        })
    }

    fn own_names(&self) -> Result<OwnNames, ViewerCaError> {
        let names = self.own.lock().unwrap().clone();
        names
            .map(|names| OwnNames {
                names,
                hosts: vec!["hall".into()],
            })
            .ok_or_else(|| ViewerCaError::OwnUnknown("the host's addresses".into()))
    }
}

/// The key of a viewer server.
struct ViewerKey(KeyPair);

impl ViewerKey {
    fn new() -> Self {
        Self(KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap())
    }

    fn csr(&self) -> String {
        CertificateParams::new(vec!["asked.example".to_owned()])
            .unwrap()
            .serialize_request(&self.0)
            .unwrap()
            .pem()
            .unwrap()
    }

    /// The headers of a request passed on for `address`.
    fn headers(&self, id: &str, address: &str, method: &str, target: &str) -> Headers {
        self.headers_at(id, address, method, target, wyrm_core::clock::now_s())
    }

    fn headers_at(&self, id: &str, address: &str, method: &str, target: &str, t: u64) -> Headers {
        let rng = wyrm_core::rand::secure_random();
        let alg = &ring::signature::ECDSA_P256_SHA256_ASN1_SIGNING;
        let key =
            ring::signature::EcdsaKeyPair::from_pkcs8(alg, self.0.serialized_der(), &rng).unwrap();
        let msg = viewer_request(SITE, id, t, address, method, target);
        let sig = URL_SAFE_NO_PAD.encode(key.sign(&rng, &msg).unwrap());
        vec![
            ("Wyrm-Viewer", format!("{id}.{t}.{sig}")),
            ("Wyrm-Client", address.to_owned()),
        ]
    }
}

type Headers = Vec<(&'static str, String)>;

struct Env {
    gw: Arc<Gateway>,
    addr: SocketAddr,
    session: zenoh::Session,
    stop: Option<oneshot::Sender<()>>,
    audit: Arc<Mutex<Vec<AuditEvent>>>,
    ca: Arc<TestCa>,
}

impl Env {
    async fn start(dir: &Path, tweak: impl FnOnce(&mut GatewayConfig)) -> Self {
        let mut cfg = GatewayConfig::new(SITE, dir, "127.0.0.1:0".parse().unwrap());
        cfg.sign_in.public_url = Some("https://plant.example:8445".into());
        tweak(&mut cfg);
        let gw = Gateway::open(cfg, b"test state key").unwrap();
        let audit = Arc::new(Mutex::new(Vec::new()));
        let sink = audit.clone();
        gw.set_audit(move |e| sink.lock().unwrap().push(e));
        let ca = TestCa::new();
        gw.set_viewer_ca(ca.clone());
        gw.ensure_admin("root", ADMIN_PW).unwrap();
        let session = zenoh::open(isolated_config()).await.unwrap();
        let (stop, rx) = oneshot::channel::<()>();
        tokio::spawn(gw.clone().serve(session.clone(), async {
            let _ = rx.await;
        }));
        let addr = tokio::time::timeout(Duration::from_secs(5), gw.local_addr())
            .await
            .unwrap();
        Self {
            gw,
            addr,
            session,
            stop: Some(stop),
            audit,
            ca,
        }
    }

    async fn stop(mut self) {
        if let Some(s) = self.stop.take() {
            let _ = s.send(());
        }
        let _ = self.session.close().await;
        // the store's lock goes with the gateway
        for _ in 0..100 {
            if Arc::strong_count(&self.gw) == 1 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    async fn http(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> (u16, Value) {
        self.http_with(method, path, token, body, &[]).await
    }

    async fn http_with(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<Value>,
        headers: &[(&'static str, String)],
    ) -> (u16, Value) {
        let body = body.map(|b| to_vec(&b).unwrap()).unwrap_or_default();
        let mut req = format!(
            "{method} {path} HTTP/1.1\r\nHost: gw\r\nConnection: close\r\nContent-Type: application/cbor\r\nContent-Length: {}\r\n",
            body.len()
        );
        if let Some(t) = token {
            req.push_str(&format!("Authorization: Bearer {t}\r\n"));
        }
        for (k, v) in headers {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
        req.push_str("\r\n");
        let mut msg = req.into_bytes();
        msg.extend_from_slice(&body);
        let mut s = TcpStream::connect(self.addr).await.unwrap();
        s.write_all(&msg).await.unwrap();
        let mut resp = Vec::new();
        tokio::time::timeout(Duration::from_secs(10), s.read_to_end(&mut resp))
            .await
            .expect("http response in time")
            .unwrap();
        let split = resp
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("header end");
        let head = String::from_utf8_lossy(&resp[..split]).to_string();
        let status: u16 = head.split(' ').nth(1).unwrap().parse().unwrap();
        (
            status,
            from_slice(&resp[split + 4..]).unwrap_or(Value::Null),
        )
    }

    async fn session(&self, user: &str, password: &str) -> String {
        let (st, v) = self
            .http(
                "POST",
                "/api/login",
                None,
                Some(obj(vec![
                    ("user", Value::from(user)),
                    ("password", Value::from(password)),
                ])),
            )
            .await;
        assert_eq!(st, 200, "login {user}: {v:?}");
        text(&v, "session")
    }

    async fn add_user(&self, admin: &str, name: &str, roles: &[&str]) {
        let (st, v) = self
            .http(
                "POST",
                "/api/users",
                Some(admin),
                Some(obj(vec![
                    ("name", Value::from(name)),
                    ("password", Value::from(USER_PW)),
                    ("roles", strs(roles)),
                ])),
            )
            .await;
        assert_eq!(st, 200, "add {name}: {v:?}");
    }

    async fn add_viewer(&self, admin: &str, key: &ViewerKey, names: &[&str]) -> (u16, Value) {
        self.http(
            "POST",
            "/api/viewers",
            Some(admin),
            Some(viewer(key, names)),
        )
        .await
    }

    async fn viewer_id(&self, admin: &str, key: &ViewerKey) -> String {
        let (st, v) = self.add_viewer(admin, key, &["desk.example"]).await;
        assert_eq!(st, 200, "{v:?}");
        text(get(&v, "viewer"), "id")
    }

    /// A log-in that fails without a password check (no such method), and the address it
    /// was counted at.
    async fn failed_login(
        &self,
        user: &str,
        headers: &[(&'static str, String)],
    ) -> (u16, ClientAddr) {
        let body = obj(vec![
            ("user", Value::from(user)),
            ("password", Value::from("x")),
            ("method", Value::from("none")),
        ]);
        let (st, _) = self
            .http_with("POST", "/api/login", None, Some(body), headers)
            .await;
        let from = self.audit().into_iter().rev().find_map(|e| match e {
            AuditEvent::LoginFailed { ip, .. } => Some(ip),
            _ => None,
        });
        (st, from.expect("audited"))
    }

    fn audit(&self) -> Vec<AuditEvent> {
        self.audit.lock().unwrap().clone()
    }
}

fn viewer(key: &ViewerKey, names: &[&str]) -> Value {
    obj(vec![
        ("name", Value::from("Desk")),
        ("names", strs(names)),
        ("port", Value::UInt(8447)),
        ("csr", Value::Str(key.csr())),
    ])
}

fn obj(f: Vec<(&str, Value)>) -> Value {
    Value::Map(f.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

fn strs(v: &[&str]) -> Value {
    Value::Array(v.iter().map(|s| Value::from(*s)).collect())
}

fn get<'a>(v: &'a Value, k: &str) -> &'a Value {
    match v {
        Value::Map(m) => m.get(k).unwrap_or(&Value::Null),
        _ => &Value::Null,
    }
}

fn text(v: &Value, k: &str) -> String {
    match get(v, k) {
        Value::Str(s) => s.clone(),
        o => panic!("{k}: {o:?} in {v:?}"),
    }
}

fn code(v: &Value) -> Option<String> {
    match get(v, "code") {
        Value::Str(s) => Some(s.clone()),
        _ => None,
    }
}

fn status(v: &Value) -> Option<Status> {
    match get(v, "status") {
        Value::UInt(c) => Status::try_from(*c as u8).ok(),
        _ => None,
    }
}

/// Decision 1 and 2: an administrator adds, lists, disables and removes a viewer server; it
/// gets a certificate for its normalised names and renews it with its key.
#[tokio::test(flavor = "multi_thread")]
async fn a_viewer_server_is_added_listed_and_renewed() {
    let dir = temp_dir("records");
    let env = Env::start(&dir, |_| ()).await;
    let admin = env.session("root", ADMIN_PW).await;
    let (_, info) = env.http("GET", "/api/info", None, None).await;
    assert_eq!(
        get(get(&info, "features"), "viewers"),
        &Value::Bool(true),
        "{info:?}"
    );
    let key = ViewerKey::new();
    let (st, v) = env
        .add_viewer(
            &admin,
            &key,
            &["Desk.Example.", "desk.example", "::ffff:10.0.0.7"],
        )
        .await;
    assert_eq!(st, 200, "{v:?}");
    let row = get(&v, "viewer").clone();
    let id = text(&row, "id");
    assert_eq!(id.len(), 32);
    assert_eq!(get(&row, "names"), &strs(&["desk.example", "10.0.0.7"]));
    assert_eq!(text(&row, "by"), "user:root");
    assert_eq!(get(&row, "enabled"), &Value::Bool(true));
    assert_eq!(
        text(&row, "key_sha256"),
        wyrm_core::hex::sha256_hex(key.0.subject_public_key_info())
    );
    assert_eq!(text(&v, "certificate"), format!("certificate of {id}"));
    assert_eq!(get(&v, "ca"), &Value::Bytes(vec![1, 2, 3]));
    assert_eq!(get(&v, "not_after"), &Value::UInt(4_000_000_000));
    let (st, list) = env.http("GET", "/api/viewers", Some(&admin), None).await;
    assert_eq!((st, &list), (200, &Value::Array(vec![row])));

    // the server renews by itself, for the names of the record
    let path = format!("/api/viewers/{id}/certificate");
    let csr = |k: &ViewerKey| Some(obj(vec![("csr", Value::Str(k.csr()))]));
    let (st, v) = env.http("POST", &path, None, csr(&key)).await;
    assert_eq!(st, 200, "{v:?}");
    let asked = env.ca.asked.lock().unwrap().clone();
    let names = vec!["desk.example".to_owned(), "10.0.0.7".to_owned()];
    assert_eq!(asked, vec![(id.clone(), names); 2]);
    // another key, an unknown record, a disabled one, an id that is none: one answer
    let refused =
        |r: (u16, Value)| assert_eq!((r.0, code(&r.1).as_deref()), (403, Some("viewer_refused")));
    refused(env.http("POST", &path, None, csr(&ViewerKey::new())).await);
    for other in ["0".repeat(32), "x".into(), "0".repeat(400)] {
        let p = format!("/api/viewers/{other}/certificate");
        refused(env.http("POST", &p, None, csr(&key)).await);
    }
    let enabled = format!("/api/viewers/{id}/enabled");
    let set = |on| Some(obj(vec![("enabled", Value::Bool(on))]));
    assert_eq!(
        env.http("POST", &enabled, Some(&admin), set(false)).await.0,
        200
    );
    refused(env.http("POST", &path, None, csr(&key)).await);
    assert_eq!(
        env.http("POST", &enabled, Some(&admin), set(true)).await.0,
        200
    );
    assert_eq!(env.http("POST", &path, None, csr(&key)).await.0, 200);
    // a name the broker has taken since: no further certificate for it
    let taken =
        |names: Option<Vec<String>>| std::mem::replace(&mut *env.ca.own.lock().unwrap(), names);
    let before = taken(Some(vec!["desk.example".into()]));
    let (st, v) = env.http("POST", &path, None, csr(&key)).await;
    assert_eq!((st, code(&v).as_deref()), (400, Some("name_refused")));
    // the host does not tell its own names: nothing is issued, new or renewed
    taken(None);
    let issued = env.ca.asked.lock().unwrap().len();
    for (st, v) in [
        env.http("POST", &path, None, csr(&key)).await,
        env.add_viewer(&admin, &ViewerKey::new(), &["new.example"])
            .await,
    ] {
        assert_eq!((st, code(&v).as_deref()), (503, Some("own_names_unknown")));
    }
    assert_eq!(env.ca.asked.lock().unwrap().len(), issued);
    let (_, all) = env.http("GET", "/api/viewers", Some(&admin), None).await;
    assert!(matches!(&all, Value::Array(a) if a.len() == 1), "{all:?}");
    taken(before);

    let one = format!("/api/viewers/{id}");
    assert_eq!(env.http("DELETE", &one, Some(&admin), None).await.0, 200);
    let (st, v) = env.http("DELETE", &one, Some(&admin), None).await;
    assert_eq!((st, status(&v)), (404, Some(Status::NotFound)));
    assert_eq!(
        env.http("POST", &enabled, Some(&admin), set(true)).await.0,
        404
    );
    refused(env.http("POST", &path, None, csr(&key)).await);
    let changes: Vec<_> = env
        .audit()
        .into_iter()
        .filter_map(|e| match e {
            AuditEvent::ViewerChanged { by, viewer, change } if viewer == id => Some((by, change)),
            _ => None,
        })
        .collect();
    let (root, own) = ("user:root".to_owned(), format!("viewer:{id}"));
    assert_eq!(
        changes,
        [
            (root.clone(), "add"),
            (own.clone(), "certificate"),
            (root.clone(), "disabled"),
            (root.clone(), "enabled"),
            (own, "certificate"),
            (root, "remove"),
        ]
    );
    env.stop().await;
}

/// The refusals of `POST /api/viewers`: who asks, what it names, which key.
#[tokio::test(flavor = "multi_thread")]
async fn a_viewer_server_is_refused() {
    let dir = temp_dir("refusals");
    let env = Env::start(&dir, |_| ()).await;
    let admin = env.session("root", ADMIN_PW).await;
    env.add_user(&admin, "olena", &["engineer"]).await;
    let olena = env.session("olena", USER_PW).await;
    let key = ViewerKey::new();
    // no session, not an administrator
    for (token, want) in [(None, 401), (Some(olena.as_str()), 403)] {
        let body = || Some(viewer(&key, &["desk.example"]));
        assert_eq!(
            env.http("POST", "/api/viewers", token, body()).await.0,
            want
        );
        assert_eq!(env.http("GET", "/api/viewers", token, None).await.0, want);
        let p = format!("/api/viewers/{}", "0".repeat(32));
        assert_eq!(env.http("DELETE", &p, token, None).await.0, want);
        let p = format!("{p}/enabled");
        let on = Some(obj(vec![("enabled", Value::Bool(true))]));
        assert_eq!(env.http("POST", &p, token, on).await.0, want);
    }
    // names of the gateway and its host, this computer, groups of hosts
    for name in [
        "plant.example",
        "PLANT.example.",
        "broker.example",
        "10.0.0.1",
        "::ffff:10.0.0.1",
        "a.gw.example",
        "hall",
        "HALL.local.",
        "hall.any.example",
        "*.example",
        "localhost",
        "127.0.0.1",
        "::1",
        "0.0.0.0",
        "224.0.0.1",
        "desk.example:8447",
    ] {
        let (st, v) = env.add_viewer(&admin, &key, &["desk.example", name]).await;
        assert_eq!(
            (st, code(&v).as_deref()),
            (400, Some("name_refused")),
            "{name}: {v:?}"
        );
        assert_ne!(text(&v, "name"), "desk.example");
    }
    // not a request, a broken signature, a key that is not P-256, too large
    let mut broken = key.csr();
    let mid = broken.len() / 2;
    broken.replace_range(mid..mid + 4, "AAAA");
    let p384 = ViewerKey(KeyPair::generate_for(&rcgen::PKCS_ECDSA_P384_SHA384).unwrap());
    for csr in [
        "x".to_owned(),
        broken,
        p384.csr(),
        format!("{}{}", key.csr(), "\n".repeat(17_000)),
    ] {
        let mut v = viewer(&key, &["desk.example"]);
        if let Value::Map(m) = &mut v {
            m.insert("csr".into(), Value::Str(csr));
        }
        let (st, v) = env
            .http("POST", "/api/viewers", Some(&admin), Some(v))
            .await;
        assert_eq!(
            (st, code(&v).as_deref()),
            (400, Some("csr_refused")),
            "{v:?}"
        );
    }
    for (field, bad) in [
        ("name", Value::from("")),
        ("name", Value::Str("x".repeat(65))),
        ("name", Value::from("a\nb")),
        ("names", strs(&[])),
        ("names", strs(&["a.example"; 17])),
        ("port", Value::UInt(0)),
        ("port", Value::UInt(65_536)),
        ("port", Value::Null),
    ] {
        let mut v = viewer(&key, &["desk.example"]);
        if let Value::Map(m) = &mut v {
            m.insert(field.into(), bad.clone());
        }
        let (st, _) = env
            .http("POST", "/api/viewers", Some(&admin), Some(v))
            .await;
        assert_eq!(st, 400, "{field} {bad:?}");
    }
    assert!(env.ca.asked.lock().unwrap().is_empty(), "no certificate");
    // one record per key, 32 in all
    env.viewer_id(&admin, &key).await;
    let (st, v) = env.add_viewer(&admin, &key, &["other.example"]).await;
    assert_eq!((st, code(&v).as_deref()), (409, Some("viewer_exists")));
    for _ in 1..32 {
        env.viewer_id(&admin, &ViewerKey::new()).await;
    }
    let (st, v) = env
        .add_viewer(&admin, &ViewerKey::new(), &["desk.example"])
        .await;
    assert_eq!((st, code(&v).as_deref()), (409, Some("too_many_viewers")));
    env.stop().await;
}

/// With `step_up: config` each change needs a confirmed session; a gateway without the
/// site's CA has no viewer servers.
#[tokio::test(flavor = "multi_thread")]
async fn a_change_needs_the_step_up_and_a_ca() {
    let dir = temp_dir("stepup");
    let env = Env::start(&dir, |c| {
        c.devices = DevicePolicy {
            step_up: StepUp::Config,
            fresh_s: 5,
            ..DevicePolicy::default()
        };
    })
    .await;
    let admin = env.session("root", ADMIN_PW).await;
    // a log-in counts as confirmed for that long
    tokio::time::sleep(Duration::from_secs(6)).await;
    let key = ViewerKey::new();
    let p = format!("/api/viewers/{}", "0".repeat(32));
    let on = Some(obj(vec![("enabled", Value::Bool(true))]));
    let refused = |(st, v): (u16, Value)| {
        assert_eq!((st, code(&v).as_deref()), (403, Some("confirm_required")));
    };
    refused(env.add_viewer(&admin, &key, &["desk.example"]).await);
    refused(env.http("DELETE", &p, Some(&admin), None).await);
    refused(
        env.http("POST", &format!("{p}/enabled"), Some(&admin), on)
            .await,
    );
    let pw = Some(obj(vec![("password", Value::from(ADMIN_PW))]));
    let (st, v) = env.http("POST", "/api/confirm", Some(&admin), pw).await;
    assert_eq!(st, 200, "{v:?}");
    env.viewer_id(&admin, &key).await;
    env.stop().await;

    let cfg = GatewayConfig::new(SITE, temp_dir("no-ca"), "127.0.0.1:0".parse().unwrap());
    let gw = Gateway::open(cfg, b"test state key").unwrap();
    let info = format!("{:?}", gw.info());
    assert!(info.contains(r#""viewers": Bool(false)"#), "{info}");
}

/// Decision 3: a request counts at the address a known viewer server signs for it; a pair of
/// headers that does not hold is as absent, never an error.
#[tokio::test(flavor = "multi_thread")]
async fn a_signed_header_names_the_browser() {
    let dir = temp_dir("headers");
    let env = Env::start(&dir, |_| ()).await;
    let admin = env.session("root", ADMIN_PW).await;
    let key = ViewerKey::new();
    let id = env.viewer_id(&admin, &key).await;
    let raw = wyrm_core::hex::decode_array::<16>(&id).unwrap();
    let login = |address: &str| key.headers(&id, address, "POST", "/api/login");
    let ip = |s: &str| s.parse::<std::net::IpAddr>().unwrap();

    let good = login("10.0.0.7");
    // the same pair again within its window counts once more at the same address
    for user in ["a", "b"] {
        let (st, from) = env.failed_login(user, &good).await;
        assert_eq!(
            (st, from.ip(), from.viewer()),
            (401, ip("10.0.0.7"), Some(raw))
        );
    }
    let detail = env
        .audit()
        .into_iter()
        .rev()
        .find_map(|e| match e {
            AuditEvent::LoginFailed { ip, reason, .. } => Some(ip.detail(reason)),
            _ => None,
        })
        .unwrap();
    assert_eq!(detail, format!("10.0.0.7 bad_credentials via=viewer:{id}"));
    // IPv6, an IPv4-mapped one; a browser on the server's own computer
    for (named, want) in [
        ("2001:db8::7", "2001:db8::7"),
        ("::ffff:10.0.0.9", "10.0.0.9"),
        ("127.0.0.1", "127.0.0.1"),
        ("::1", "127.0.0.1"),
        ("0.0.0.0", "127.0.0.1"),
    ] {
        let (st, from) = env.failed_login(named, &login(named)).await;
        assert_eq!((st, from.ip(), from.viewer()), (401, ip(want), Some(raw)));
    }

    let now = wyrm_core::clock::now_s();
    let at = |t| key.headers_at(&id, "10.0.0.7", "POST", "/api/login", t);
    let with = |k: &'static str, v: &str| {
        let mut h = login("10.0.0.7");
        h.iter_mut().find(|x| x.0 == k).unwrap().1 = v.to_owned();
        h
    };
    let twice = |k: &'static str| {
        let mut h = login("10.0.0.7");
        let again = h.iter().find(|x| x.0 == k).unwrap().clone();
        h.push(again);
        h
    };
    let mut bad: Vec<(&str, Headers)> = vec![
        (
            "another key",
            ViewerKey::new().headers(&id, "10.0.0.7", "POST", "/api/login"),
        ),
        (
            "no such record",
            key.headers(&"0".repeat(32), "10.0.0.7", "POST", "/api/login"),
        ),
        ("too old", at(now - 65)),
        ("too new", at(now + 65)),
        ("another address", with("Wyrm-Client", "10.0.0.8")),
        (
            "the address in another form",
            with("Wyrm-Client", "::ffff:10.0.0.7"),
        ),
        ("no address", login("desk.example")),
        ("an address with a port", login("10.0.0.7:80")),
        (
            "another method",
            key.headers(&id, "10.0.0.7", "GET", "/api/login"),
        ),
        (
            "another path",
            key.headers(&id, "10.0.0.7", "POST", "/api/me"),
        ),
        (
            "a query",
            key.headers(&id, "10.0.0.7", "POST", "/api/login?x=1"),
        ),
        ("the viewer twice", twice("Wyrm-Viewer")),
        ("the client twice", twice("Wyrm-Client")),
        ("no signature", with("Wyrm-Viewer", &format!("{id}.{now}."))),
        ("not a header", with("Wyrm-Viewer", "x")),
        ("one alone", login("10.0.0.7").split_off(1)),
        ("the other alone", login("10.0.0.7")[..1].to_vec()),
        (
            "headers of a proxy",
            vec![
                ("X-Forwarded-For", "10.0.0.7".into()),
                ("Forwarded", "for=10.0.0.7".into()),
            ],
        ),
    ];
    let direct = |r: (u16, ClientAddr), what: &str| {
        assert_eq!(
            (r.0, r.1.ip(), r.1.viewer()),
            (401, ip("127.0.0.1"), None),
            "{what}"
        );
    };
    // each on its own user: the bound of an address over all users is 20
    let more = bad.split_off(9);
    for (what, h) in bad {
        direct(env.failed_login(what, &h).await, what);
    }
    env.stop().await;

    let env = Env::start(&dir, |_| ()).await;
    for (what, h) in more {
        direct(env.failed_login(what, &h).await, what);
    }
    env.stop().await;

    // disabled, enabled again, removed
    let env = Env::start(&dir, |_| ()).await;
    let admin = env.session("root", ADMIN_PW).await;
    let enabled = format!("/api/viewers/{id}/enabled");
    let set = |on| Some(obj(vec![("enabled", Value::Bool(on))]));
    env.http("POST", &enabled, Some(&admin), set(false)).await;
    direct(
        env.failed_login("off", &login("10.0.0.7")).await,
        "disabled",
    );
    env.http("POST", &enabled, Some(&admin), set(true)).await;
    let (_, from) = env.failed_login("on", &login("10.0.0.7")).await;
    assert_eq!(from.viewer(), Some(raw));
    env.http("DELETE", &format!("/api/viewers/{id}"), Some(&admin), None)
        .await;
    direct(
        env.failed_login("gone", &login("10.0.0.7")).await,
        "removed",
    );
    env.stop().await;
}

/// Decision 3: a viewer server that invents an address for each request is held by the count
/// of its record, and only it.
#[tokio::test(flavor = "multi_thread")]
async fn invented_addresses_are_held_by_the_record() {
    let dir = temp_dir("invented");
    let env = Env::start(&dir, |_| ()).await;
    let admin = env.session("root", ADMIN_PW).await;
    let (key, other) = (ViewerKey::new(), ViewerKey::new());
    let id = env.viewer_id(&admin, &key).await;
    let other_id = env.viewer_id(&admin, &other).await;
    for i in 0..160 {
        let h = key.headers(&id, &format!("10.1.0.{i}"), "POST", "/api/login");
        let (st, _) = env.failed_login("olena", &h).await;
        assert_eq!(st, 401, "{i}");
    }
    let h = key.headers(&id, "10.2.0.1", "POST", "/api/login");
    assert_eq!(env.failed_login("olena", &h).await.0, 429, "a new address");
    let h = other.headers(&other_id, "10.2.0.1", "POST", "/api/login");
    assert_eq!(env.failed_login("olena", &h).await.0, 401, "another server");
    assert_eq!(env.failed_login("olena", &[]).await.0, 401, "no server");
    env.stop().await;
}
