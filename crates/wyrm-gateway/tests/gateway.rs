//! Gateway end to end: mock link + gateway on one isolated Zenoh session,
//! raw HTTP/1.1 over TCP and a WebSocket client, CBOR everywhere.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use futures_util::{SinkExt, StreamExt};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::oneshot;
use tokio_tungstenite::tungstenite::Message;
use wyrm_core::codec::{from_slice, to_vec};
use wyrm_core::{NodeMeta, Perm, Status, Value};
use wyrm_gateway::{AuditEvent, Gateway, GatewayConfig, RoleTable};
use wyrm_link_mock::{Mock, MockConfig};
use wyrm_link_sdk::harness::{isolated_config, SITE};
use wyrm_link_sdk::{LinkConfig, LinkHandle, Secret, SecretStore};

const ROOT: &str = "wy/test/downstream/mock";
const ADMIN_PW: &str = "admin password";

/// Nanoseconds since the Unix epoch (passwords unique to a run).
fn now_ns() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos())
}

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("wyrm-gateway-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

struct Env {
    gw: Arc<Gateway>,
    session: zenoh::Session,
    addr: SocketAddr,
    link: Option<LinkHandle<Mock>>,
    stop: Option<oneshot::Sender<()>>,
    audit: Arc<Mutex<Vec<AuditEvent>>>,
}

impl Env {
    async fn start(name: &str, ttl: Duration) -> Self {
        Self::start_with(name, ttl, wyrm_gateway::DevicePolicy::default()).await
    }

    async fn start_with(name: &str, ttl: Duration, devices: wyrm_gateway::DevicePolicy) -> Self {
        Self::start_opts(name, ttl, devices, true, |_| {}).await
    }

    /// A gateway whose config `tweak` changes first.
    async fn start_cfg(name: &str, tweak: impl FnOnce(&mut GatewayConfig)) -> Self {
        let devices = wyrm_gateway::DevicePolicy::default();
        Self::start_opts(name, wyrm_gateway::SESSION_TTL, devices, true, tweak).await
    }

    /// A gateway with no user yet (a new broker: ADR 0051 §3).
    async fn start_empty(name: &str) -> Self {
        let devices = wyrm_gateway::DevicePolicy::default();
        Self::start_opts(name, wyrm_gateway::SESSION_TTL, devices, false, |_| {}).await
    }

    async fn start_opts(
        name: &str,
        ttl: Duration,
        devices: wyrm_gateway::DevicePolicy,
        admin: bool,
        tweak: impl FnOnce(&mut GatewayConfig),
    ) -> Self {
        let mut roles = RoleTable::default();
        roles.insert(
            "limited",
            vec![
                ("wy/{site}/downstream/mock/g1/**".into(), Perm::None),
                ("wy/{site}/downstream/**".into(), Perm::Read),
            ],
        );
        // config on flows, no rights on devices
        roles.insert(
            "flows_only",
            vec![("wy/{site}/dataflows/**".into(), Perm::Config)],
        );
        // writes on the agent (asks, approves), on one branch of the devices and on flows
        roles.insert(
            "approver",
            vec![
                ("wy/{site}/downstream/agent/**".into(), Perm::Write),
                ("wy/{site}/downstream/mock/g1/**".into(), Perm::Read),
                ("wy/{site}/downstream/mock/**".into(), Perm::Write),
                ("wy/{site}/dataflows/**".into(), Perm::Write),
            ],
        );
        // deploys flows and approves; reads one branch of the devices, writes the other
        roles.insert(
            "deployer",
            vec![
                ("wy/{site}/downstream/agent/**".into(), Perm::Write),
                ("wy/{site}/downstream/mock/g1/**".into(), Perm::Read),
                ("wy/{site}/downstream/mock/**".into(), Perm::Write),
                ("wy/{site}/dataflows/**".into(), Perm::Config),
            ],
        );
        let mut cfg = GatewayConfig::new(SITE, temp_dir(name), "127.0.0.1:0".parse().unwrap());
        cfg.session_ttl = ttl;
        cfg.roles = roles;
        cfg.devices = devices;
        tweak(&mut cfg);
        let gw = Gateway::open(cfg, b"test state key").unwrap();
        let audit = Arc::new(Mutex::new(Vec::new()));
        let sink = audit.clone();
        gw.set_audit(move |e| sink.lock().unwrap().push(e));
        if admin {
            assert!(gw.ensure_admin("root", ADMIN_PW).unwrap());
            assert!(!gw.ensure_admin("root", "other password").unwrap());
        }

        let session = zenoh::open(isolated_config()).await.unwrap();
        let mut lc = LinkConfig::new(SITE, "mock");
        lc.admin_keys = vec![gw.verifying_key()];
        lc.answer_val = true;
        let mock = MockConfig {
            points: 6,
            rate_hz: 20.0,
            depth: 1,
            fanout: 2,
            writable: true,
        };
        let link = wyrm_link_sdk::spawn::<Mock>(session.clone(), lc, mock)
            .await
            .unwrap();
        let (stop, rx) = oneshot::channel::<()>();
        tokio::spawn(gw.clone().serve(session.clone(), async {
            let _ = rx.await;
        }));
        let addr = tokio::time::timeout(Duration::from_secs(5), gw.local_addr())
            .await
            .unwrap();
        Self {
            gw,
            session,
            addr,
            link: Some(link),
            stop: Some(stop),
            audit,
        }
    }

    async fn stop(mut self) {
        if let Some(s) = self.stop.take() {
            let _ = s.send(());
        }
        if let Some(l) = self.link.take() {
            l.stop().await;
        }
    }

    /// Raw HTTP/1.1 request; returns `(status, CBOR body or Null)`.
    /// A request that declares a body of `len` bytes and sends none; the
    /// status of the answer.
    async fn http_head_only(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        len: usize,
    ) -> u16 {
        let mut req = format!(
            "{method} {path} HTTP/1.1\r\nHost: gw\r\nConnection: close\r\nContent-Type: application/cbor\r\nContent-Length: {len}\r\n"
        );
        if let Some(t) = token {
            req.push_str(&format!("Authorization: Bearer {t}\r\n"));
        }
        req.push_str("\r\n");
        let mut s = TcpStream::connect(self.addr).await.unwrap();
        s.write_all(req.as_bytes()).await.unwrap();
        let mut resp = Vec::new();
        tokio::time::timeout(Duration::from_secs(10), s.read_to_end(&mut resp))
            .await
            .expect("http response in time")
            .unwrap();
        let head = String::from_utf8_lossy(&resp);
        head.split(' ').nth(1).unwrap().parse().unwrap()
    }

    async fn http(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> (u16, Value) {
        let body = body.map(|b| to_vec(&b).unwrap()).unwrap_or_default();
        let mut req = format!(
            "{method} {path} HTTP/1.1\r\nHost: gw\r\nConnection: close\r\nContent-Type: application/cbor\r\nContent-Length: {}\r\n",
            body.len()
        );
        if let Some(t) = token {
            req.push_str(&format!("Authorization: Bearer {t}\r\n"));
        }
        req.push_str("\r\n");
        // One write: a request the server refuses before reading its body
        // (401) would otherwise leave the body unread in the socket, and
        // closing it then resets the connection before we read the answer.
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
        let body = &resp[split + 4..];
        let v = if body.is_empty() {
            Value::Null
        } else {
            from_slice(body).expect("CBOR body")
        };
        (status, v)
    }

    async fn login(&self, user: &str, password: &str) -> (u16, Value) {
        self.http(
            "POST",
            "/api/login",
            None,
            Some(map([
                ("user", Value::from(user)),
                ("password", Value::from(password)),
            ])),
        )
        .await
    }

    /// `POST /api/setup {code, user, password}` (ADR 0051 §3).
    async fn setup(&self, code: &str, user: &str, password: &str) -> (u16, Value) {
        self.http(
            "POST",
            "/api/setup",
            None,
            Some(map([
                ("code", Value::from(code)),
                ("user", Value::from(user)),
                ("password", Value::from(password)),
            ])),
        )
        .await
    }

    async fn session(&self, user: &str, password: &str) -> String {
        let (st, v) = self.login(user, password).await;
        assert_eq!(st, 200, "login {user}: {v:?}");
        match get(&v, "session") {
            Value::Str(s) => s.clone(),
            v => panic!("session: {v:?}"),
        }
    }

    async fn add_user(&self, admin: &str, name: &str, roles: &[&str]) -> String {
        let (st, v) = self
            .http(
                "POST",
                "/api/users",
                Some(admin),
                Some(map([
                    ("name", Value::from(name)),
                    ("password", Value::from("user password")),
                    (
                        "roles",
                        Value::Array(roles.iter().map(|r| Value::from(*r)).collect()),
                    ),
                ])),
            )
            .await;
        assert_eq!(st, 200, "add {name}: {v:?}");
        self.session(name, "user password").await
    }

    /// A single-use WebSocket ticket for a session (`None` = refused).
    async fn ticket(&self, token: &str) -> Option<String> {
        let (st, v) = self.http("POST", "/api/ws-ticket", Some(token), None).await;
        match (st, get(&v, "ticket")) {
            (200, Value::Str(t)) => Some(t.clone()),
            _ => None,
        }
    }

    async fn ws(&self, token: &str) -> Ws {
        let t = self.ticket(token).await.expect("ws ticket");
        let url = format!("ws://{}/api/ws?ticket={t}", self.addr);
        let (s, _) = tokio_tungstenite::connect_async(url).await.unwrap();
        Ws { s, next_id: 1 }
    }
}

type WsStream = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>;

struct Ws {
    s: WsStream,
    next_id: u64,
}

impl Ws {
    async fn send(&mut self, op: &str, key: &str, extra: Vec<(&str, Value)>) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let mut m: BTreeMap<String, Value> = BTreeMap::from([
            ("id".to_owned(), Value::UInt(id)),
            ("op".to_owned(), Value::from(op)),
            ("key".to_owned(), Value::from(key)),
        ]);
        for (k, v) in extra {
            m.insert(k.to_owned(), v);
        }
        self.s
            .send(Message::Binary(to_vec(&Value::Map(m)).unwrap().into()))
            .await
            .unwrap();
        id
    }

    async fn frame(&mut self) -> Value {
        loop {
            let m = tokio::time::timeout(Duration::from_secs(5), self.s.next())
                .await
                .expect("frame in time")
                .expect("socket open")
                .unwrap();
            if let Message::Binary(b) = m {
                return from_slice(&b).unwrap();
            }
        }
    }

    /// The final reply (`ok` key) for `id`, skipping everything else.
    async fn reply(&mut self, id: u64) -> Value {
        loop {
            let f = self.frame().await;
            if get(&f, "id") == &Value::UInt(id) && f_has(&f, "ok") {
                return f;
            }
        }
    }

    /// The next event for `id`.
    async fn event(&mut self, id: u64) -> Value {
        loop {
            let f = self.frame().await;
            if get(&f, "id") == &Value::UInt(id) && f_has(&f, "event") {
                return get(&f, "event").clone();
            }
        }
    }

    async fn call(&mut self, op: &str, key: &str, extra: Vec<(&str, Value)>) -> Value {
        let id = self.send(op, key, extra).await;
        self.reply(id).await
    }
}

fn map<const N: usize>(f: [(&str, Value); N]) -> Value {
    Value::Map(f.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

fn get<'a>(v: &'a Value, k: &str) -> &'a Value {
    match v {
        Value::Map(m) => m.get(k).unwrap_or(&Value::Null),
        _ => &Value::Null,
    }
}

fn f_has(v: &Value, k: &str) -> bool {
    matches!(v, Value::Map(m) if m.contains_key(k))
}

fn is_ok(reply: &Value) -> bool {
    get(reply, "ok") == &Value::Bool(true)
}

fn err_status(reply: &Value) -> Option<Status> {
    match get(get(reply, "error"), "status") {
        Value::UInt(c) => Status::try_from(*c as u8).ok(),
        _ => None,
    }
}

fn names(children: &Value) -> Vec<String> {
    let Value::Array(a) = children else {
        panic!("children: {children:?}")
    };
    a.iter()
        .map(|c| match get(c, "name") {
            Value::Str(s) => s.clone(),
            v => panic!("name: {v:?}"),
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn login_bad_password_and_rate_limit() {
    let env = Env::start("login", wyrm_gateway::SESSION_TTL).await;
    let tok = env.session("root", ADMIN_PW).await;
    let (st, me) = env.http("GET", "/api/me", Some(&tok), None).await;
    assert_eq!(st, 200);
    assert_eq!(get(&me, "sub"), &Value::from("root"));
    assert_eq!(get(&me, "max"), &Value::from("config"));
    assert_eq!(env.http("GET", "/api/me", None, None).await.0, 401);

    for _ in 0..wyrm_gateway::LOGIN_FAILURES {
        let (st, v) = env.login("root", "wrong password").await;
        assert_eq!(st, 401);
        assert_eq!(err_status_body(&v), Some(Status::PermissionDenied));
    }
    // Locked for this user and address, even with the right password.
    let (st, v) = env.login("root", ADMIN_PW).await;
    assert_eq!(st, 429);
    assert_eq!(err_status_body(&v), Some(Status::RateLimited));
    // More refused attempts add no audit records (one per window).
    for _ in 0..5 {
        assert_eq!(env.login("root", "wrong password").await.0, 429);
    }
    // Unknown users get the same answer as wrong passwords.
    let (st, v) = env.login("nobody", "whatever pw").await;
    assert_eq!(
        (st, get(&v, "message")),
        (401, &Value::from("invalid credentials"))
    );

    let audit = env.audit.lock().unwrap().clone();
    assert!(audit
        .iter()
        .any(|e| matches!(e, AuditEvent::LoginOk { user, .. } if user == "root")));
    assert_eq!(
        audit
            .iter()
            .filter(
                |e| matches!(e, AuditEvent::LoginFailed { reason, .. } if *reason == "rate_limited")
            )
            .count(),
        1,
        "one record per window"
    );
    assert!(
        !format!("{audit:?}").contains("wrong password"),
        "no passwords in audit"
    );
    env.stop().await;
}

const SETUP_PW: &str = "the first admin's password";

/// The gateway directory of [`Env::start`]`(name)` (not emptied again).
fn gateway_dir(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("wyrm-gateway-{name}-{}", std::process::id()))
}

/// A new setup code imported into `gw`: the code as shown.
fn pending_setup(gw: &Gateway) -> String {
    let (code, hash) = wyrm_gateway::setup::new_code().unwrap();
    assert!(gw.import_setup(&wyrm_core::hex::encode(hash)).unwrap());
    code
}

/// ADR 0051 §3: a pending setup shows in `/api/info`; the right code, however typed, makes
/// the first admin once; a wrong code and a refused password leave the setup pending.
#[tokio::test(flavor = "multi_thread")]
async fn setup_over_http() {
    let env = Env::start_empty("setup-http").await;
    let (st, info) = env.http("GET", "/api/info", None, None).await;
    assert_eq!(st, 200);
    assert!(!f_has(&info, "setup"), "{info:?}");
    let code = pending_setup(&env.gw);
    let (st, info) = env.http("GET", "/api/info", None, None).await;
    assert_eq!(st, 200);
    assert_eq!(get(&info, "setup"), &Value::Bool(true));

    // a wrong code: 403 `setup_code_wrong`
    let (other, _) = wyrm_gateway::setup::new_code().unwrap();
    let (st, v) = env.setup(&other, "first", SETUP_PW).await;
    assert_eq!(st, 403, "{v:?}");
    assert_eq!(get(&v, "code"), &Value::from("setup_code_wrong"));
    assert_eq!(err_status_body(&v), Some(Status::PermissionDenied));
    // a password the gateway refuses: 400 with `add_user`'s text, the setup stays
    let (st, v) = env.setup(&code, "first", "short").await;
    assert_eq!(st, 400, "{v:?}");
    assert_eq!(err_status_body(&v), Some(Status::InvalidParameter));
    assert!(env.gw.setup_pending());

    // the right code, as a person types it: 204, no body
    let typed = code.to_lowercase().replace('-', " ");
    let (st, v) = env.setup(&typed, "first", SETUP_PW).await;
    assert_eq!((st, &v), (204, &Value::Null));
    let tok = env.session("first", SETUP_PW).await;
    let (st, me) = env.http("GET", "/api/me", Some(&tok), None).await;
    assert_eq!(st, 200);
    assert_eq!(get(&me, "roles"), &Value::Array(vec![Value::from("admin")]));
    let (_, info) = env.http("GET", "/api/info", None, None).await;
    assert!(!f_has(&info, "setup"), "{info:?}");

    // used up
    let (st, v) = env.setup(&code, "second", SETUP_PW).await;
    assert_eq!(st, 409, "{v:?}");
    assert_eq!(get(&v, "code"), &Value::from("no_setup"));
    assert!(env.gw.user("second").is_none());

    let audit = env.audit.lock().unwrap().clone();
    assert!(audit.iter().any(|e| matches!(
        e,
        AuditEvent::UserChanged { by, user, change } if by == "setup" && user == "first" && *change == "add"
    )));
    assert!(audit.iter().any(|e| matches!(
        e,
        AuditEvent::LoginFailed { user, reason, .. } if user == "first" && *reason == "setup_code_wrong"
    )));
    let text = format!("{audit:?}");
    assert!(
        !text.contains(&code) && !text.contains(SETUP_PW),
        "no secrets in audit"
    );
    env.stop().await;
}

/// Guessing a setup code spends the `/api/login` budget of the same user and address, and
/// failed logins spend the setup's: one limiter, one `429`.
#[tokio::test(flavor = "multi_thread")]
async fn setup_is_rate_limited_like_login() {
    let env = Env::start_empty("setup-limit").await;
    let code = pending_setup(&env.gw);
    let (other, _) = wyrm_gateway::setup::new_code().unwrap();
    for _ in 0..wyrm_gateway::LOGIN_FAILURES {
        assert_eq!(env.setup(&other, "first", SETUP_PW).await.0, 403);
    }
    // locked, even with the right code
    let (st, v) = env.setup(&code, "first", SETUP_PW).await;
    assert_eq!(st, 429, "{v:?}");
    assert_eq!(err_status_body(&v), Some(Status::RateLimited));
    // the same budget as a login of that user from this address
    assert_eq!(env.login("first", SETUP_PW).await.0, 429);
    // and the other way round: failed logins of a user lock that user's setup
    for _ in 0..wyrm_gateway::LOGIN_FAILURES {
        assert_eq!(env.login("second", "wrong password").await.0, 401);
    }
    assert_eq!(env.setup(&code, "second", SETUP_PW).await.0, 429);
    assert!(env.gw.setup_pending());
    assert!(env.gw.list_users().is_empty());
    env.stop().await;
}

/// Issue #215.8b: wrong codes from one address over many user names spend the address's
/// budget (4 × `LOGIN_FAILURES` = 20 per 60 s): past it, a new user name is refused too,
/// with the right code and at `/api/login`.
#[tokio::test(flavor = "multi_thread")]
async fn setup_is_capped_per_address() {
    let env = Env::start_empty("setup-addr-cap").await;
    let code = pending_setup(&env.gw);
    let (other, _) = wyrm_gateway::setup::new_code().unwrap();
    for i in 0..4 * wyrm_gateway::LOGIN_FAILURES {
        let (st, v) = env.setup(&other, &format!("user{i}"), SETUP_PW).await;
        assert_eq!(st, 403, "attempt {i}: {v:?}");
    }
    let (st, v) = env.setup(&code, "fresh", SETUP_PW).await;
    assert_eq!(st, 429, "{v:?}");
    assert_eq!(err_status_body(&v), Some(Status::RateLimited));
    assert_eq!(env.login("another", SETUP_PW).await.0, 429);
    assert!(env.gw.setup_pending());
    assert!(env.gw.list_users().is_empty());
    env.stop().await;
}

/// A user made after the import (a restored backup, a crash between the admin and the
/// removal of the file) voids the setup: `409 no_setup` at once (no hashing, no file
/// touched), no second admin; the void file goes at the next start.
#[tokio::test(flavor = "multi_thread")]
async fn setup_is_void_once_a_user_exists() {
    let env = Env::start_empty("setup-void").await;
    let code = pending_setup(&env.gw);
    let file = gateway_dir("setup-void").join(wyrm_gateway::setup::FILE);
    assert!(file.exists());
    env.gw
        .add_user("op", SETUP_PW, vec!["admin".into()])
        .unwrap();
    let (_, info) = env.http("GET", "/api/info", None, None).await;
    assert!(!f_has(&info, "setup"), "{info:?}");
    let (st, v) = env.setup(&code, "first", SETUP_PW).await;
    assert_eq!(st, 409, "{v:?}");
    assert_eq!(get(&v, "code"), &Value::from("no_setup"));
    assert!(file.exists(), "the refused request touches no file");
    assert!(env.gw.user("first").is_none());
    // what a start does: the void file is removed
    assert!(!env.gw.settle_setup().unwrap());
    assert!(!file.exists());
    env.stop().await;
}

fn err_status_body(v: &Value) -> Option<Status> {
    match get(v, "status") {
        Value::UInt(c) => Status::try_from(*c as u8).ok(),
        _ => None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn viewer_lists_and_subscribes_but_cannot_set() {
    let env = Env::start("viewer", wyrm_gateway::SESSION_TTL).await;
    let admin = env.session("root", ADMIN_PW).await;
    let tok = env.add_user(&admin, "olena", &["viewer"]).await;
    let mut ws = env.ws(&tok).await;

    let r = ws.call("meta", ROOT, vec![]).await;
    assert!(is_ok(&r), "{r:?}");
    let Value::Bytes(b) = get(&r, "result") else {
        panic!("meta bytes: {r:?}")
    };
    let meta: NodeMeta = from_slice(b).unwrap();
    assert_eq!(meta.children.unwrap(), ["g0", "g1"]);

    let r = ws.call("children", &format!("{ROOT}/g0"), vec![]).await;
    assert_eq!(names(get(&r, "result")), ["p0", "p2", "p4"]);

    let id = ws.send("list", ROOT, vec![]).await;
    assert!(is_ok(&ws.reply(id).await));
    let ev = ws.event(id).await;
    assert_eq!(get(&ev, "type"), &Value::from("refreshed"));
    assert_eq!(names(get(&ev, "children")), ["g0", "g1"]);

    let sid = ws.send("subscribe", &format!("{ROOT}/**"), vec![]).await;
    assert!(is_ok(&ws.reply(sid).await));
    let ev = ws.event(sid).await;
    assert_eq!(get(&ev, "type"), &Value::from("sample"));
    assert!(matches!(get(&ev, "v"), Value::Float(_)));

    let r = ws
        .call(
            "set",
            &format!("{ROOT}/g0/p0"),
            vec![("value", Value::Float(1.0))],
        )
        .await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied), "{r:?}");

    // `count` is a read-level action; `reset` needs write, refused by the link.
    let r = ws
        .call(
            "invoke",
            ROOT,
            vec![
                ("action", Value::from("count")),
                ("args", map([("n", Value::UInt(3))])),
            ],
        )
        .await;
    assert!(is_ok(&r), "{r:?}");
    let r = ws
        .call("invoke", ROOT, vec![("action", Value::from("reset"))])
        .await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied), "{r:?}");

    let r = ws
        .call("unsubscribe", "", vec![("sub", Value::UInt(sid))])
        .await;
    assert!(is_ok(&r));
    // Other sites and suffixed keys never reach Zenoh.
    let r = ws.call("meta", "wy/other/downstream/mock", vec![]).await;
    assert_eq!(err_status(&r), Some(Status::InvalidParameter));
    let r = ws.call("meta", &format!("{ROOT}/~set"), vec![]).await;
    assert_eq!(err_status(&r), Some(Status::InvalidParameter));
    assert!(env.audit.lock().unwrap().iter().any(
        |e| matches!(e, AuditEvent::Denied { op, .. } if *op == wyrm_gateway::DeniedFor::Set)
    ));
    env.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn operator_sets() {
    let env = Env::start("operator", wyrm_gateway::SESSION_TTL).await;
    let admin = env.session("root", ADMIN_PW).await;
    let tok = env.add_user(&admin, "ivan", &["operator"]).await;
    let mut ws = env.ws(&tok).await;
    let key = format!("{ROOT}/g0/p0");
    let r = ws
        .call("set", &key, vec![("value", Value::Float(42.0))])
        .await;
    assert!(is_ok(&r), "{r:?}");
    let r = ws.call("set", &key, vec![]).await;
    assert_eq!(err_status(&r), Some(Status::InvalidParameter));
    let r = ws
        .call("invoke", ROOT, vec![("action", Value::from("reset"))])
        .await;
    assert!(is_ok(&r), "{r:?}");
    env.stop().await;
}

/// ADR 0018: writes reach a downstream site through the WebSocket and
/// `POST /api/invoke`, checked under the own site's roles and signed for
/// that site; the site's links trust the gateway key only at `write` under
/// its `downstream` (as from `sys/signing_keys`).
#[tokio::test(flavor = "multi_thread")]
async fn writes_reach_a_downstream_site() {
    let env = Env::start("downwrite", Duration::from_secs(600)).await;
    let trust = || {
        vec![wyrm_link_sdk::LimitedKey {
            key: env.gw.verifying_key(),
            cap: Perm::Write,
            scopes: vec!["wy/edge/downstream".into()],
            subject: wyrm_link_sdk::Subject::Any,
        }]
    };
    let mut lc = LinkConfig::new("edge", "mock");
    lc.limited_keys = trust();
    let mock = MockConfig {
        points: 2,
        rate_hz: 5.0,
        depth: 1,
        fanout: 1,
        writable: true,
    };
    let m = wyrm_link_sdk::spawn::<Mock>(env.session.clone(), lc, mock)
        .await
        .unwrap();
    let mut lc = LinkConfig::new("edge", "upload");
    lc.limited_keys = trust();
    let up = wyrm_link_sdk::spawn::<Upload>(env.session.clone(), lc, ())
        .await
        .unwrap();
    env.gw.set_downstream_sites(vec!["edge".into()]);
    let admin = env.session("root", ADMIN_PW).await;
    let op = env.add_user(&admin, "olha", &["operator"]).await;
    let viewer = env.add_user(&admin, "petro", &["viewer"]).await;

    let point = "wy/edge/downstream/mock/g0/p0";
    let mut ws = env.ws(&op).await;
    let r = ws
        .call("set", point, vec![("value", Value::Float(7.0))])
        .await;
    assert!(is_ok(&r), "{r:?}");
    let r = ws
        .call(
            "invoke",
            "wy/edge/downstream/mock",
            vec![("action", Value::from("reset"))],
        )
        .await;
    assert!(is_ok(&r), "{r:?}");
    let mut ws = env.ws(&viewer).await;
    let r = ws
        .call("set", point, vec![("value", Value::Float(8.0))])
        .await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied), "{r:?}");

    let put = "/api/invoke?key=wy/edge/downstream/upload&action=put";
    let data = map([("data", Value::Bytes(vec![1; 70 * 1024]))]);
    let (st, v) = env.http("POST", put, Some(&op), Some(data)).await;
    assert_eq!(st, 200, "{v:?}");
    assert_eq!(get(&v, "result"), &Value::UInt(70 * 1024));
    let (st, _) = env
        .http(
            "POST",
            put,
            Some(&viewer),
            Some(map([("data", Value::Bytes(vec![1]))])),
        )
        .await;
    assert_eq!(st, 403);
    up.stop().await;
    m.stop().await;
    env.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn samples_and_children_are_filtered_per_point() {
    let env = Env::start("filter", wyrm_gateway::SESSION_TTL).await;
    let admin = env.session("root", ADMIN_PW).await;
    let tok = env.add_user(&admin, "guest", &["limited"]).await;
    let mut ws = env.ws(&tok).await;

    let sid = ws.send("subscribe", &format!("{ROOT}/**"), vec![]).await;
    assert!(is_ok(&ws.reply(sid).await));
    let mut keys = std::collections::BTreeSet::new();
    for _ in 0..30 {
        let ev = ws.event(sid).await;
        let Value::Str(k) = get(&ev, "key") else {
            panic!("key: {ev:?}")
        };
        keys.insert(k.clone());
    }
    assert!(keys.iter().all(|k| !k.contains("/g1/")), "{keys:?}");
    assert!(keys.iter().any(|k| k.contains("/g0/")), "{keys:?}");

    let r = ws.call("children", ROOT, vec![]).await;
    assert_eq!(names(get(&r, "result")), ["g0"]);
    let r = ws.call("meta", &format!("{ROOT}/g1/p1"), vec![]).await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied));
    // Subscribing only to the hidden branch is refused outright.
    let r = ws.call("subscribe", &format!("{ROOT}/g1/**"), vec![]).await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied));
    env.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn expired_and_tampered_sessions_are_rejected() {
    // Whole-second `iat`: a 2 s session lives for more than 1 s.
    let env = Env::start("expiry", Duration::from_secs(2)).await;
    let tok = env.session("root", ADMIN_PW).await;
    let mut open = env.ws(&tok).await;
    assert_eq!(env.http("GET", "/api/me", Some(&tok), None).await.0, 200);

    let mut bad = tok.clone().into_bytes();
    let i = bad.len() / 2;
    bad[i] = if bad[i] == b'A' { b'B' } else { b'A' };
    let bad = String::from_utf8(bad).unwrap();
    assert_eq!(env.http("GET", "/api/me", Some(&bad), None).await.0, 401);
    assert!(
        env.ticket(&bad).await.is_none(),
        "no ticket for a tampered session"
    );
    // the session itself is never accepted in the URL; a ticket works once
    let url = format!("ws://{}/api/ws?session={tok}", env.addr);
    assert!(tokio_tungstenite::connect_async(url).await.is_err());
    let t = env.ticket(&tok).await.unwrap();
    let url = format!("ws://{}/api/ws?ticket={t}", env.addr);
    assert!(tokio_tungstenite::connect_async(url.clone()).await.is_ok());
    assert!(
        tokio_tungstenite::connect_async(url).await.is_err(),
        "single use"
    );

    // An open socket is closed when the session expires.
    let closed = tokio::time::timeout(Duration::from_secs(4), async {
        loop {
            match open.s.next().await {
                Some(Ok(Message::Close(f))) => return f.map(|f| u16::from(f.code)),
                Some(Ok(_)) => continue,
                other => panic!("expected a close frame, got {other:?}"),
            }
        }
    })
    .await
    .expect("closed at expiry");
    assert_eq!(closed, Some(4001));
    assert_eq!(env.http("GET", "/api/me", Some(&tok), None).await.0, 401);
    assert!(env.ticket(&tok).await.is_none(), "no ticket after expiry");
    env.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn admin_manages_users() {
    let env = Env::start("admin", wyrm_gateway::SESSION_TTL).await;
    let admin = env.session("root", ADMIN_PW).await;
    let viewer = env.add_user(&admin, "olena", &["viewer"]).await;

    // Only `config` on wy/<site>/sys/** may manage users.
    let (st, _) = env.http("GET", "/api/users", Some(&viewer), None).await;
    assert_eq!(st, 403);
    let eng = env.add_user(&admin, "eng", &["engineer"]).await;
    assert_eq!(env.http("GET", "/api/users", Some(&eng), None).await.0, 403);
    let (st, list) = env.http("GET", "/api/users", Some(&admin), None).await;
    assert_eq!(st, 200);
    assert_eq!(names(&list), ["eng", "olena", "root"]);

    let roles = |r: &[&str]| {
        Some(map([(
            "roles",
            Value::Array(r.iter().map(|s| Value::from(*s)).collect()),
        )]))
    };
    let (st, _) = env
        .http(
            "POST",
            "/api/users/olena/roles",
            Some(&admin),
            roles(&["nope"]),
        )
        .await;
    assert_eq!(st, 400, "unknown role");
    let (st, _) = env
        .http(
            "POST",
            "/api/users/olena/roles",
            Some(&admin),
            roles(&["operator"]),
        )
        .await;
    assert_eq!(st, 200);
    // Roles come from the store, so the old session already has them.
    let (_, me) = env.http("GET", "/api/me", Some(&viewer), None).await;
    assert_eq!(
        get(&me, "roles"),
        &Value::Array(vec![Value::from("operator")])
    );

    // An open socket notices a disable on its next request.
    let mut ws = env.ws(&viewer).await;
    assert!(is_ok(&ws.call("meta", ROOT, vec![]).await));
    let (st, _) = env
        .http(
            "POST",
            "/api/users/olena/disabled",
            Some(&admin),
            Some(map([("disabled", Value::Bool(true))])),
        )
        .await;
    assert_eq!(st, 200);
    let r = ws.call("meta", ROOT, vec![]).await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied));
    assert_eq!(env.http("GET", "/api/me", Some(&viewer), None).await.0, 401);
    assert_eq!(env.login("olena", "user password").await.0, 401);
    let (st, _) = env
        .http(
            "POST",
            "/api/users/olena/disabled",
            Some(&admin),
            Some(map([("disabled", Value::Bool(false))])),
        )
        .await;
    assert_eq!(st, 200);

    // A new password ends the sessions issued before it.
    let before = env.session("olena", "user password").await;
    let (st, _) = env
        .http(
            "POST",
            "/api/users/olena/password",
            Some(&admin),
            Some(map([("password", Value::from("new password"))])),
        )
        .await;
    assert_eq!(st, 200);
    assert_eq!(env.http("GET", "/api/me", Some(&before), None).await.0, 401);
    env.session("olena", "new password").await;

    let (st, _) = env
        .http(
            "POST",
            "/api/users/olena/password",
            Some(&admin),
            Some(map([("password", Value::from("short"))])),
        )
        .await;
    assert_eq!(st, 400, "password policy");
    assert_eq!(
        env.http("DELETE", "/api/users/olena", Some(&admin), None)
            .await
            .0,
        200
    );
    let (st, v) = env
        .http("DELETE", "/api/users/olena", Some(&admin), None)
        .await;
    assert_eq!((st, err_status_body(&v)), (404, Some(Status::NotFound)));
    assert!(env.audit.lock().unwrap().iter().any(
        |e| matches!(e, AuditEvent::UserChanged { change, user, .. } if *change == "remove" && user == "olena")
    ));
    env.stop().await;
}

#[test]
fn plain_http_only_on_loopback() {
    let cfg = GatewayConfig::new(SITE, temp_dir("tls"), "0.0.0.0:0".parse().unwrap());
    assert!(Gateway::open(cfg, b"k").is_err());
}

/// The grants of a user are bounded where they are edited (issue #151): a grant that would
/// make a user's token longer than a responder reads (spec 04, 64 KiB) is refused with a
/// clear message, so is a role given to a user whose grants it would push over; and the last
/// grant accepted still gives the user a token for an action.
#[test]
fn grants_stay_within_a_token() {
    use wyrm_client::TokenSource as _;
    let dir = temp_dir("grant-bound");
    let cfg = GatewayConfig::new(SITE, &dir, "127.0.0.1:0".parse().unwrap());
    let gw = Gateway::open(cfg, b"k").unwrap();
    gw.ensure_admin("root", ADMIN_PW).unwrap();
    gw.set_downstream_sites(vec!["a-downstream-site-of-a-longer-name".into()]);
    gw.add_user("many", "many grants pw", vec!["viewer".into()])
        .unwrap();
    // grants on keys of 100 bytes go to a role the user holds
    let key = |i: usize| format!("wy/{{site}}/downstream/link/{i:0>70}/**");
    gw.set_grant("viewer", &key(0), Perm::Read).unwrap();
    let mut n = 1;
    let refusal = loop {
        match gw.set_grant("viewer", &key(n), Perm::Read) {
            Ok(()) => n += 1,
            Err(e) => break e.to_string(),
        }
        assert!(n < 2000, "no bound");
    };
    assert!(
        refusal.contains("user many") || refusal.contains("role viewer"),
        "{refusal}"
    );
    assert!(refusal.contains("65536"), "{refusal}");
    assert!(n > 300, "only {n} grants of 100 bytes");
    // what was accepted still makes a token for an action, also on the downstream site
    let user = gw.user("many").unwrap();
    let p = wyrm_gateway::Principal {
        name: "many".into(),
        roles: user.roles.clone(),
        rights: gw.grants_of(&user.roles).into(),
        claims: wyrm_gateway::SessionClaims {
            sub: "many".into(),
            roles: user.roles.clone(),
            exp: u64::MAX,
            iat: 0,
            jti: [0; 16],
            gen: 0,
            amr: wyrm_gateway::Amr::Password,
            auth_at: 0,
            dev: None,
        },
    };
    let long = "x".repeat(200);
    let tokens = gw.tokens_for(&p);
    let own = format!("wy/{SITE}/downstream/link/{:0>70}/{long}/~act/run", 0);
    let down = format!(
        "wy/a-downstream-site-of-a-longer-name/downstream/link/{:0>70}/{long}/~act/run",
        0
    );
    for k in [own, down] {
        let tok = tokens.token(&k).expect("a token for an action");
        assert!(
            tok.len() <= wyrm_core::ptok::MAX_PTOK_LEN,
            "{} bytes",
            tok.len()
        );
    }
    // a role that holds them cannot be given to a user who already has others
    gw.set_grant("wide", &key(5000), Perm::Read).unwrap();
    gw.set_grant("wide", "wy/{site}/storage/**", Perm::Read)
        .unwrap();
    gw.add_user("two", "two roles pw", vec!["wide".into()])
        .unwrap();
    let e = gw
        .set_roles("two", vec!["wide".into(), "viewer".into()])
        .unwrap_err();
    assert!(e.to_string().contains("user two"), "{e}");
    let e = gw
        .add_user(
            "three",
            "three roles pw",
            vec!["viewer".into(), "wide".into()],
        )
        .unwrap_err();
    assert!(e.to_string().contains("user three"), "{e}");
    // taking a grant away is never refused
    gw.set_grant("viewer", &key(1), Perm::None).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// `sys` Update Permissions: grants of a role change at runtime, persist,
/// apply to existing users, and never leave the gateway without an admin.
#[test]
fn role_grants_change_persist_and_keep_an_admin() {
    let dir = temp_dir("roles");
    let cfg = GatewayConfig::new(SITE, &dir, "127.0.0.1:0".parse().unwrap());
    let gw = Gateway::open(cfg.clone(), b"k").unwrap();
    gw.ensure_admin("root", ADMIN_PW).unwrap();
    gw.add_user("op", "operator pw", vec!["operator".into()])
        .unwrap();
    let key = format!("wy/{SITE}/downstream/plc1/p/~set");
    let op = || gw.grants_of(&gw.user("op").unwrap().roles);
    assert_eq!(op().perm(&key), Perm::Write);

    // narrower grant goes first, so it is not shadowed by downstream/**
    gw.set_grant("operator", "wy/{site}/downstream/plc1/**", Perm::Read)
        .unwrap();
    assert_eq!(op().perm(&key), Perm::Read);
    assert_eq!(
        op().perm(&format!("wy/{SITE}/downstream/plc2/p/~set")),
        Perm::Write
    );

    // a new role, then a user with it
    gw.set_grant("auditor", "wy/{site}/sys/audit/**", Perm::Read)
        .unwrap();
    gw.add_user("aud", "auditor pw", vec!["auditor".into()])
        .unwrap();

    // lockout: the only admin's grant cannot go
    assert!(gw.set_grant("admin", "wy/**", Perm::Write).is_err());
    assert!(gw.set_grant("admin", "wy/**", Perm::None).is_err());
    assert!(gw.set_grant("operator", "nope/**", Perm::Read).is_err());
    assert!(gw.set_grant("bad role", "wy/**", Perm::Read).is_err());

    // persisted
    drop(gw);
    let gw = Gateway::open(cfg, b"k").unwrap();
    let t = gw.role_table();
    assert_eq!(
        t.get("operator").unwrap()[0],
        ("wy/{site}/downstream/plc1/**".to_string(), Perm::Read)
    );
    assert!(t.contains("auditor"));
    // removing it brings the default back
    gw.set_grant("operator", "wy/{site}/downstream/plc1/**", Perm::None)
        .unwrap();
    assert_eq!(
        gw.role_table().get("operator"),
        RoleTable::default().get("operator")
    );
}

/// A link with one action that takes a file (`editor: file`).
struct Upload;

/// Result of `big`: past the 64 KiB cap on frames the gateway reads.
const BIG: usize = 100 * 1024;

impl wyrm_link_sdk::Link for Upload {
    const NAME: &'static str = "upload";
    const VERSION: &'static str = "0";
    type Config = ();

    async fn start(_: (), ctx: wyrm_link_sdk::LinkCtx) -> wyrm_link_sdk::Result<Self> {
        use wyrm_core::meta::{ActionResult, Editor, ParamMeta};
        use wyrm_core::{ActionMeta, TypeCode};
        ctx.declare_action(
            "",
            "put",
            ActionMeta::new()
                .param(
                    "data",
                    ParamMeta::of(TypeCode::Binary)
                        .editor(Editor::File)
                        .required(true),
                )
                .result(ActionResult::Type(TypeCode::Number))
                .level(Perm::Write),
        )
        .await?;
        // a result larger than an incoming frame may be (an export)
        ctx.declare_action(
            "",
            "big",
            ActionMeta::new()
                .result(ActionResult::Type(TypeCode::String))
                .level(Perm::Write),
        )
        .await?;
        // longer than the 10 s default wait; declares its own
        ctx.declare_action(
            "",
            "slow",
            ActionMeta::new()
                .result(ActionResult::Type(TypeCode::String))
                .timeout_ms(20_000)
                .level(Perm::Write),
        )
        .await?;
        Ok(Upload)
    }

    async fn on_invoke(
        &mut self,
        _path: &str,
        action: &str,
        args: Value,
        _who: &wyrm_link_sdk::Caller,
        out: wyrm_link_sdk::ReplySink,
    ) -> wyrm_link_sdk::Result<()> {
        if action == "slow" {
            tokio::time::sleep(Duration::from_secs(11)).await;
            return out.reply(Value::from("done")).await;
        }
        if action == "big" {
            return out.reply(Value::Str("x".repeat(BIG))).await;
        }
        let n = match &args {
            Value::Map(m) => match m.get("data") {
                Some(Value::Bytes(b)) => b.len(),
                _ => 0,
            },
            _ => 0,
        };
        out.reply(Value::UInt(n as u64)).await
    }
}

/// `POST /api/invoke?key=…&action=…` (ADR 0011): file arguments larger than
/// a WebSocket frame; key, file parameter and the action's level are checked
/// before the body is read; the body's item count is bounded.
#[tokio::test(flavor = "multi_thread")]
async fn http_invoke_takes_large_arguments() {
    let env = Env::start("httpinvoke", Duration::from_secs(600)).await;
    let mut lc = LinkConfig::new(SITE, "upload");
    lc.admin_keys = vec![env.gw.verifying_key()];
    let up = wyrm_link_sdk::spawn::<Upload>(env.session.clone(), lc, ())
        .await
        .unwrap();
    let root = env.session("root", ADMIN_PW).await;
    env.gw
        .add_user("viewer1", "viewer pw 1", vec!["viewer".into()])
        .unwrap();
    let viewer = env.session("viewer1", "viewer pw 1").await;
    let put = format!("/api/invoke?key=wy/{SITE}/downstream/upload&action=put");
    let data = |n: usize| map([("data", Value::Bytes(vec![7u8; n]))]);

    let (st, v) = env
        .http("POST", &put, Some(&root), Some(data(300 * 1024)))
        .await;
    assert_eq!(st, 200, "{v:?}");
    assert_eq!(get(&v, "result"), &Value::UInt(300 * 1024));
    // read rights pass the first check, not the action's level (write)
    let (st, _) = env.http("POST", &put, Some(&viewer), Some(data(10))).await;
    assert_eq!(st, 403);
    assert!(env.audit.lock().unwrap().iter().any(
        |e| matches!(e, AuditEvent::Denied { op, .. } if *op == wyrm_gateway::DeniedFor::Invoke)
    ));
    // an action without a file parameter goes over the WebSocket
    let reset = format!("/api/invoke?key={ROOT}&action=reset");
    let (st, v) = env.http("POST", &reset, Some(&root), Some(map([]))).await;
    assert_eq!(st, 400, "{v:?}");
    // a refusal before a big body is read still reaches a client that writes
    // the whole body first (Dart's HttpClient): the gateway reads it to the
    // end, so the client gets the answer, not a broken pipe
    let blob = |n: usize| map([("blob", Value::Bytes(vec![3u8; n]))]);
    let (st, v) = env
        .http("POST", &reset, Some(&root), Some(blob(4 << 20)))
        .await;
    assert_eq!(st, 400, "{v:?}");
    assert!(
        matches!(get(&v, "message"), Value::Str(m) if m.contains("takes no file")),
        "{v:?}"
    );
    let (st, _) = env
        .http("POST", &put, Some(&viewer), Some(data(4 << 20)))
        .await;
    assert_eq!(st, 403, "the action's level, before 4 MiB are taken");
    // a refused body holds no upload slot: the next upload runs
    let (st, v) = env
        .http("POST", &put, Some(&root), Some(data(4 << 20)))
        .await;
    assert_eq!(st, 200, "{v:?}");
    assert_eq!(get(&v, "result"), &Value::UInt(4 << 20));
    // a body over the limit is refused by its declared length
    let st = env
        .http_head_only("POST", &put, Some(&root), 65 << 20)
        .await;
    assert_eq!(st, 413);
    // a body that would decode to a big tree is refused before decoding
    let many = map([
        ("data", Value::Bytes(vec![1])),
        ("x", Value::Array(vec![Value::UInt(1); 20_000])),
    ]);
    let (st, v) = env.http("POST", &put, Some(&root), Some(many)).await;
    assert_eq!(st, 400, "{v:?}");
    // no session
    let (st, _) = env.http("POST", &put, None, Some(data(10))).await;
    assert_eq!(st, 401);

    // the frame cap is on what the gateway reads, not on what it sends
    let mut ws = env.ws(&root).await;
    let id = ws
        .send(
            "invoke",
            &format!("wy/{SITE}/downstream/upload"),
            vec![("action", Value::from("big"))],
        )
        .await;
    let f = ws.reply(id).await;
    assert!(
        matches!(get(&f, "result"), Value::Str(s) if s.len() == BIG),
        "a large result reaches the client"
    );
    // a WebSocket invoke waits for the action's own timeout_ms (spec 05),
    // not the 10 s default
    let id = ws
        .send(
            "invoke",
            &format!("wy/{SITE}/downstream/upload"),
            vec![("action", Value::from("slow"))],
        )
        .await;
    let f = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let m = ws.s.next().await.expect("socket open").unwrap();
            if let Message::Binary(b) = m {
                let f: Value = from_slice(&b).unwrap();
                if get(&f, "id") == &Value::UInt(id) {
                    return f;
                }
            }
        }
    })
    .await
    .expect("an answer");
    assert_eq!(get(&f, "ok"), &Value::Bool(true), "{f:?}");
    assert_eq!(get(&f, "result"), &Value::from("done"), "{f:?}");
    up.stop().await;
    env.stop().await;
}

/// The Rust client (`wyrm-gateway-client`) sends arguments over a frame by
/// `POST /api/invoke` with `Expect: 100-continue` (ADR 0028 amendment): a part
/// reaches the link, the gateway's refusal comes back typed with its text
/// before the body is sent, a size over the limit is refused before anything
/// goes, and no frame over 64 KiB ever closes the socket.
#[tokio::test(flavor = "multi_thread")]
async fn rust_client_sends_large_arguments_by_http() {
    use wyrm_gateway_client::{Error, MAX_FRAME_ARGS, MAX_INVOKE_BODY};
    let env = Env::start("rustbulk", Duration::from_secs(600)).await;
    let mut lc = LinkConfig::new(SITE, "upload");
    lc.admin_keys = vec![env.gw.verifying_key()];
    let up = wyrm_link_sdk::spawn::<Upload>(env.session.clone(), lc, ())
        .await
        .unwrap();
    // passwords unique to the run
    let pw = |u: &str| format!("{u}-{:x}-{:x}", std::process::id(), now_ns());
    let (viewer_pw, op_pw) = (pw("viewer2"), pw("op2"));
    env.gw
        .add_user("viewer2", &viewer_pw, vec!["viewer".into()])
        .unwrap();
    env.gw
        .add_user("op2", &op_pw, vec!["operator".into()])
        .unwrap();
    let url = format!("http://127.0.0.1:{}", env.addr.port());
    let login = |u: &'static str, pw: String| {
        let url = url.clone();
        async move {
            wyrm_gateway_client::Gateway::login(&url, u, &pw)
                .await
                .unwrap()
                .connect()
                .await
                .unwrap()
        }
    };
    let root = login("root", ADMIN_PW.to_owned()).await;
    let node = format!("wy/{SITE}/downstream/upload");
    let data = |n: usize| map([("data", Value::Bytes(vec![7u8; n]))]);

    // small: a frame; large: POST /api/invoke, the same result
    let r = root.invoke(&node, "put", data(10)).await.unwrap();
    assert_eq!(r, Some(Value::UInt(10)));
    for n in [MAX_FRAME_ARGS, 300 << 10, 4 << 20] {
        let r = root.invoke(&node, "put", data(n)).await.unwrap();
        assert_eq!(r, Some(Value::UInt(n as u64)), "{n} bytes");
    }

    // an action without a file parameter: the gateway's text, before 4 MiB go
    let blob = map([("blob", Value::Bytes(vec![3u8; 4 << 20]))]);
    let t0 = std::time::Instant::now();
    let e = root.invoke(ROOT, "reset", blob).await.unwrap_err();
    match &e {
        Error::Refused {
            status,
            message,
            http,
        } => {
            assert_eq!(*http, Some(400), "{e}");
            assert_eq!(*status, Status::InvalidParameter.into(), "{e}");
            assert!(message.contains("takes no file"), "{e}");
            assert!(message.contains("editor: file"), "says what to do: {e}");
        }
        e => panic!("a typed refusal: {e:?}"),
    }
    assert!(t0.elapsed() < Duration::from_secs(5), "{:?}", t0.elapsed());
    // the action's level: a viewer is refused before the body goes
    let viewer = login("viewer2", viewer_pw).await;
    let e = viewer
        .invoke(&node, "put", data(1 << 20))
        .await
        .unwrap_err();
    assert!(e.is(Status::PermissionDenied), "{e}");
    assert!(
        matches!(
            e,
            Error::Refused {
                http: Some(403),
                ..
            }
        ),
        "{e:?}"
    );

    // over the gateway's limit: refused here, nothing sent
    let e = root
        .invoke(&node, "put", data(MAX_INVOKE_BODY + 1))
        .await
        .unwrap_err();
    assert!(
        matches!(e, Error::TooLarge { limit, .. } if limit == MAX_INVOKE_BODY),
        "{e:?}"
    );
    // a `set` or a `check` over a frame: refused here; the socket stays open
    let e = root
        .set(&format!("{ROOT}/p0"), Value::Str("x".repeat(70 << 10)))
        .await
        .unwrap_err();
    assert!(e.is_too_large(), "{e:?}");
    let e = root.check(&node, "put", data(70 << 10)).await.unwrap_err();
    assert!(e.is_too_large(), "{e:?}");
    assert!(!root.is_closed(), "no frame over 64 KiB was sent");
    assert_eq!(
        root.invoke(&node, "put", data(5)).await.unwrap(),
        Some(Value::UInt(5))
    );

    // a session that ended: 401 comes back, not a reset while the body goes
    let op = login("op2", op_pw).await;
    assert_eq!(
        op.invoke(&node, "put", data(200 << 10)).await.unwrap(),
        Some(Value::UInt(200 << 10))
    );
    env.gw.set_disabled("op2", true).unwrap();
    let e = op.invoke(&node, "put", data(4 << 20)).await.unwrap_err();
    match &e {
        Error::Refused { http, message, .. } => {
            assert_eq!(*http, Some(401), "{e}");
            assert!(message.contains("log in again"), "{e}");
        }
        e => panic!("a typed refusal: {e:?}"),
    }
    up.stop().await;
    env.stop().await;
}

/// When a link goes, grants that widen a role on its branch are revoked;
/// neutral and restrictive ones stay (ADR 0006).
#[test]
fn revoke_widening_keeps_restrictive_grants() {
    let cfg = GatewayConfig::new(SITE, temp_dir("revoke"), "127.0.0.1:0".parse().unwrap());
    let gw = Gateway::open(cfg, b"k").unwrap();
    gw.ensure_admin("root", ADMIN_PW).unwrap();
    let key = "wy/{site}/downstream/d1/**".to_string();
    gw.set_grant("viewer", &key, Perm::Write).unwrap(); // widens read
    gw.set_grant("operator", &key, Perm::List).unwrap(); // restricts write
    gw.set_grant("engineer", &key, Perm::Config).unwrap(); // neutral
    let gone = gw
        .revoke_widening(
            &[key.clone(), format!("wy/{SITE}/downstream/d1/**")],
            &format!("wy/{SITE}/downstream/d1/~val"),
        )
        .unwrap();
    assert_eq!(gone, vec![("viewer".to_string(), key.clone(), Perm::Write)]);
    let t = gw.role_table();
    assert!(!t.get("viewer").unwrap().iter().any(|(k, _)| *k == key));
    assert!(t
        .get("operator")
        .unwrap()
        .contains(&(key.clone(), Perm::List)));
    assert!(t.get("engineer").unwrap().contains(&(key, Perm::Config)));
}

#[test]
fn signing_key_persists() {
    let dir = temp_dir("key");
    let cfg = GatewayConfig::new(SITE, &dir, "127.0.0.1:0".parse().unwrap());
    let a = Gateway::open(cfg.clone(), b"k").unwrap().verifying_key();
    let b = Gateway::open(cfg, b"k").unwrap().verifying_key();
    assert_eq!(a, b);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.join("gateway.key"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

/// One user holds at most 8 live tickets: a 9th replaces the oldest, so a
/// single user cannot fill the table for everyone.
#[tokio::test(flavor = "multi_thread")]
async fn tickets_are_capped_per_user() {
    let env = Env::start("tickets", wyrm_gateway::SESSION_TTL).await;
    let admin = env.session("root", ADMIN_PW).await;
    let mut ts = Vec::new();
    for _ in 0..9 {
        ts.push(env.ticket(&admin).await.expect("ticket"));
    }
    let ok = |t: &String| {
        let url = format!("ws://{}/api/ws?ticket={t}", env.addr);
        async move { tokio_tungstenite::connect_async(url).await.is_ok() }
    };
    let mut live = 0;
    for t in &ts {
        if ok(t).await {
            live += 1;
        }
    }
    assert_eq!(live, 8, "one ticket was evicted");
    assert!(!ok(&ts[8]).await, "spent");
    // another user still gets a ticket
    let other = env.add_user(&admin, "olha", &["viewer"]).await;
    assert!(env.ticket(&other).await.is_some());
    env.stop().await;
}

/// A WebSocket is for a person's own login (ADR 0049): a session token made by OAuth (as
/// only `/mcp` makes its claims) gets no ticket and no socket, even signed with the session
/// key; a password session of the same user gets both.
#[tokio::test(flavor = "multi_thread")]
async fn a_socket_is_only_for_a_persons_login() {
    use wyrm_core::clock::now_s;
    use wyrm_gateway::session::{new_jti, SessionKey};
    let env = Env::start("ws-person", wyrm_gateway::SESSION_TTL).await;
    let now = now_s();
    let oauth = SessionKey::derive(b"test state key").mint(&wyrm_gateway::SessionClaims {
        sub: "root".into(),
        roles: vec!["admin".into()],
        exp: now + 600,
        iat: now,
        jti: new_jti().unwrap(),
        gen: env.gw.user("root").unwrap().gen,
        amr: wyrm_gateway::Amr::OAuth,
        auth_at: now,
        dev: None,
    });
    // the token is good: the session key verifies it and the user is as at login
    assert!(env.gw.authenticate(&oauth).is_some());
    // nor a session for one project (ADR 0078)
    let (st, v) = env.cut(&oauth, &[ROOT], false).await;
    assert_eq!((st, text(&v, "code").as_str()), (403, "person_required"));
    // no ticket: 403 with the gateway's error shape, a refusal (≥ 0x20)
    let (st, v) = env.http("POST", "/api/ws-ticket", Some(&oauth), None).await;
    assert_eq!(st, 403, "{v:?}");
    assert_eq!(err_status_body(&v), Some(Status::PermissionDenied));
    assert_eq!(get(&v, "code"), &Value::from("person_required"));
    assert!(
        env.gw.ws_ticket(&oauth).is_none(),
        "nor through the library"
    );
    // no socket with the token as a bearer
    let mut req = tokio_tungstenite::tungstenite::client::IntoClientRequest::into_client_request(
        format!("ws://{}/api/ws", env.addr),
    )
    .unwrap();
    req.headers_mut()
        .insert("authorization", format!("Bearer {oauth}").parse().unwrap());
    match tokio_tungstenite::connect_async(req).await {
        Err(tokio_tungstenite::tungstenite::Error::Http(r)) => assert_eq!(r.status(), 403),
        other => panic!("refused with 403, got {:?}", other.map(|_| ())),
    }
    // a password session of the same user: a ticket, a socket, and with a bearer too
    let pw = env.session("root", ADMIN_PW).await;
    let mut ws = env.ws(&pw).await;
    assert!(is_ok(&ws.call("meta", ROOT, vec![]).await));
    let mut req = tokio_tungstenite::tungstenite::client::IntoClientRequest::into_client_request(
        format!("ws://{}/api/ws", env.addr),
    )
    .unwrap();
    req.headers_mut()
        .insert("authorization", format!("Bearer {pw}").parse().unwrap());
    assert!(tokio_tungstenite::connect_async(req).await.is_ok());
    env.stop().await;
}

/// A flow deploy through the gateway carries the user's own per-target
/// proofs (ADR 0008): an engineer deploys; a user with `config` on flows but
/// no rights on the target device is refused.
#[tokio::test(flavor = "multi_thread")]
async fn flow_deploy_proofs_come_from_the_user() {
    let env = Env::start("dataflows", wyrm_gateway::SESSION_TTL).await;
    let dir = temp_dir("flows-engine");
    let host = wyrm_flow::FlowHost::open(&dir, b"flow-test-hmac-key", SITE).unwrap();
    let mut lc = LinkConfig::new(SITE, "dataflows");
    lc.root = Some(format!("wy/{SITE}/dataflows"));
    lc.admin_keys = vec![env.gw.verifying_key()];
    let engine = wyrm_link_sdk::spawn::<wyrm_flow::Engine>(
        env.session.clone(),
        lc,
        wyrm_flow::EngineStart {
            host,
            admin_keys: vec![env.gw.verifying_key()],
            proof_keys: Vec::new(),
        },
    )
    .await
    .unwrap();
    let def = map([
        ("id", Value::from("shed")),
        (
            "nodes",
            map([
                (
                    "a",
                    map([
                        ("type", Value::from("subscribe")),
                        ("key", Value::from("downstream/mock/g0/p0")),
                    ]),
                ),
                (
                    "cmd",
                    map([
                        ("type", Value::from("invoke")),
                        ("path", Value::from("downstream/mock")),
                        ("action", Value::from("reset")),
                    ]),
                ),
            ]),
        ),
        (
            "edges",
            Value::Array(vec![Value::Array(vec![
                Value::from("a.out"),
                Value::from("cmd.in"),
            ])]),
        ),
        ("permissions", map([("maxperm", Value::from("write"))])),
    ]);
    let flows = format!("wy/{SITE}/dataflows");
    let admin = env.session("root", ADMIN_PW).await;

    let eng = env.add_user(&admin, "eng", &["engineer"]).await;
    let mut ws = env.ws(&eng).await;
    // a forged proof from the client is replaced by the gateway's
    let r = ws
        .call(
            "invoke",
            &flows,
            vec![
                ("action", Value::from("deploy")),
                (
                    "args",
                    map([
                        ("def", def.clone()),
                        ("proofs", Value::Map(BTreeMap::new())),
                    ]),
                ),
            ],
        )
        .await;
    assert!(is_ok(&r), "engineer deploys: {r:?}");

    let fo = env.add_user(&admin, "fo", &["flows_only"]).await;
    let mut ws = env.ws(&fo).await;
    let r = ws
        .call(
            "invoke",
            &flows,
            vec![
                ("action", Value::from("deploy")),
                ("args", map([("def", def)])),
            ],
        )
        .await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied), "{r:?}");
    engine.stop().await;
    env.stop().await;
}

/// ADR 0007: a downstream site in `downstream_sites` is checked under the own
/// site's roles; a token for it names that site, the user with our site,
/// and the own-site grants rewritten to it (ADR 0018); other sites stay out
/// of reach.
#[test]
fn downstream_sites_map_to_own_roles() {
    use wyrm_client::TokenSource;
    let mut cfg = GatewayConfig::new(SITE, temp_dir("readsites"), "127.0.0.1:0".parse().unwrap());
    cfg.downstream_sites = vec!["edge".into()];
    let gw = Gateway::open(cfg, b"k").unwrap();
    assert_eq!(
        gw.downstream_site_of("wy/edge/downstream/m/p").as_deref(),
        Some("edge")
    );
    assert_eq!(gw.downstream_site_of("wy/edgex/downstream"), None);
    assert_eq!(gw.downstream_site_of("wy/other/downstream"), None);
    assert_eq!(
        gw.as_own("wy/edge/downstream/m/p"),
        format!("wy/{SITE}/downstream/m/p")
    );
    assert_eq!(gw.as_own("wy/edge"), format!("wy/{SITE}"));
    assert_eq!(gw.as_own("wy/other/downstream"), "wy/other/downstream");
    let p = wyrm_gateway::Principal {
        name: "op".into(),
        roles: vec!["admin".into()],
        rights: RoleTable::default().grants(SITE, &["admin".into()]).into(),
        claims: wyrm_gateway::SessionClaims {
            sub: "op".into(),
            roles: vec!["admin".into()],
            exp: u64::MAX,
            iat: 0,
            jti: [0; 16],
            gen: 0,
            amr: wyrm_gateway::Amr::Password,
            auth_at: 0,
            dev: None,
        },
    };
    let mut p = p;
    p.rights = RoleTable::default()
        .grants(SITE, &["operator".into()])
        .into();
    let t = gw.tokens_for(&p);
    let claims = |tok: Vec<u8>| -> wyrm_core::PtokClaims {
        let parts = wyrm_core::ptok::split(&tok).unwrap();
        from_slice(parts.claims).unwrap()
    };
    let own = claims(t.token(&format!("wy/{SITE}/downstream/m/p/~set")).unwrap());
    assert_eq!((own.site.as_str(), own.sub.as_str()), (SITE, "user:op"));
    let down = claims(t.token("wy/edge/downstream/m/p/~set").unwrap());
    assert_eq!(down.site, "edge");
    assert_eq!(down.sub, format!("user:op@{SITE}"));
    // one grant, on the key, at the level of the rewritten operator grant
    assert_eq!(down.grants.len(), 1);
    assert_eq!(
        (down.grants[0].k.as_str(), down.grants[0].p),
        ("wy/edge/downstream/m/p/~set", Perm::Write)
    );
    assert!(
        t.token("wy/edge/sys/~act/install").is_none(),
        "no operator grant on sys"
    );
    assert!(t.token(&format!("wy/{SITE}x/downstream/~meta")).is_none());
    assert!(t.token("wy/other/downstream/m/p/~set").is_none());
    // downstream brokers installed or removed at runtime change the list
    gw.set_downstream_sites(vec!["plant".into()]);
    assert_eq!(
        gw.downstream_site_of("wy/plant/downstream").as_deref(),
        Some("plant")
    );
    assert_eq!(gw.downstream_site_of("wy/edge/downstream/m/p"), None);
}

/// `history` (spec 01 `~val?history=`) needs read on the point itself:
/// a user without read on a branch gets none of its history.
#[tokio::test(flavor = "multi_thread")]
async fn history_follows_point_grants() {
    use wyrm_history::{GroupCfg, Historian, Logging, WatchCfg};
    let env = Env::start("history", wyrm_gateway::SESSION_TTL).await;
    let dir = temp_dir("history-store");
    let h = Historian::open(&dir).unwrap();
    let watch = |id: &str, key: String| WatchCfg {
        id: id.into(),
        key,
        enabled: true,
    };
    h.attach(
        env.session.clone(),
        vec![GroupCfg {
            name: "g".into(),
            logging: Logging::AllData,
            interval_ms: 1000,
            flush_ms: 100,
            watches: vec![
                watch("w1", format!("{ROOT}/g0/p0")),
                watch("w2", format!("{ROOT}/g1/p1")),
            ],
        }],
        vec![format!("{ROOT}/**/~val")],
        Some(format!("wy/{SITE}/sys/history")),
    );
    let admin = env.session("root", ADMIN_PW).await;
    let tok = env.add_user(&admin, "guest", &["limited"]).await;
    let mut ws = env.ws(&tok).await;
    let args = || vec![("args", map([("from", Value::from("2020-01-01"))]))];
    let mut rows = Vec::new();
    for _ in 0..50 {
        let r = ws.call("history", &format!("{ROOT}/g0/p0"), args()).await;
        assert!(is_ok(&r), "{r:?}");
        if let Value::Array(a) = get(&r, "result") {
            if a.len() >= 3 {
                rows = a.clone();
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(rows.len() >= 3, "rows recorded: {rows:?}");
    assert!(
        matches!(&rows[0], Value::Array(r) if r.len() == 3 && matches!(r[0], Value::UInt(_))),
        "[t, v, q]: {:?}",
        rows[0]
    );
    let agg = ws
        .call(
            "history",
            &format!("{ROOT}/g0/p0"),
            vec![(
                "args",
                map([
                    ("from", Value::from("2020-01-01")),
                    ("agg", Value::from("count")),
                ]),
            )],
        )
        .await;
    assert!(
        matches!(get(&agg, "result"), Value::Array(a) if a.len() == 1),
        "{agg:?}"
    );
    // no read on g1: refused before the query leaves the gateway
    let r = ws.call("history", &format!("{ROOT}/g1/p1"), args()).await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied));
    // bad arguments are refused by the gateway before any selector is made (review S2)
    let r = ws
        .call(
            "history",
            &format!("{ROOT}/g0/p0"),
            vec![("args", map([("from", Value::from("yesterday"))]))],
        )
        .await;
    assert_eq!(err_status(&r), Some(Status::InvalidParameter), "{r:?}");

    // ADR 0020: the site lays its stores on points it records for others
    // (`sys/overlays/.sites`); here the mock stands for such points.
    let w1 = format!("wy/{SITE}/sys/history/g/w1");
    let w2 = format!("wy/{SITE}/sys/history/g/w2");
    let hist = |w: &str| map([("history", Value::Array(vec![Value::from(w)]))]);
    let put_sites = |v: Value| {
        let session = env.session.clone();
        async move {
            let payload = to_vec(&wyrm_core::Sample {
                v,
                q: wyrm_core::Quality::Good,
                t: wyrm_core::clock::now_us(),
            })
            .unwrap();
            session
                .put(format!("wy/{SITE}/sys/overlays/.sites/~val"), payload)
                .await
                .unwrap();
        }
    };
    let id = ws.send("list", &format!("{ROOT}/g0"), vec![]).await;
    assert!(is_ok(&ws.reply(id).await));
    assert_eq!(get(&ws.event(id).await, "type"), &Value::from("refreshed"));
    let sites = Value::Map(
        [
            (format!("{ROOT}/g0/p0"), hist(&w1)),
            (format!("{ROOT}/g1/p1"), hist(&w2)),
        ]
        .into(),
    );
    put_sites(sites).await;
    // the open list gets p0 again, marked, without asking
    let ev = ws.event(id).await;
    assert_eq!(get(&ev, "type"), &Value::from("changed"), "{ev:?}");
    assert_eq!(get(&ev, "name"), &Value::from("p0"));
    let Value::Bytes(b) = get(&ev, "meta") else {
        panic!("{ev:?}")
    };
    let m: wyrm_core::NodeMeta = from_slice(b).unwrap();
    assert_eq!(m.has_history, Some(true));
    assert_eq!(
        m.attr.unwrap()["history"],
        Value::Array(vec![Value::from(w1.as_str())])
    );
    // meta too
    let r = ws.call("meta", &format!("{ROOT}/g0/p0"), vec![]).await;
    let Value::Bytes(b) = get(&r, "result") else {
        panic!("{r:?}")
    };
    let m: wyrm_core::NodeMeta = from_slice(b).unwrap();
    assert_eq!(m.has_history, Some(true));
    // the store at the watch key: rights of the point it records
    let r = ws.call("history", &w1, args()).await;
    assert!(
        matches!(get(&r, "result"), Value::Array(a) if a.len() >= rows.len()),
        "{r:?}"
    );
    let r = ws.call("history", &w2, args()).await;
    assert_eq!(
        err_status(&r),
        Some(Status::PermissionDenied),
        "no read on g1"
    );
    let r = ws
        .call("history", &format!("wy/{SITE}/sys/history/g/w9"), args())
        .await;
    assert_eq!(
        err_status(&r),
        Some(Status::PermissionDenied),
        "a watch not laid on anything: as its Get History (config)"
    );
    // ADR 0078: a session for one project needs the watch and the point in its keys
    let p0 = format!("{ROOT}/g0/p0");
    for (keys, ok) in [
        (vec![p0.as_str()], false),
        (vec![w1.as_str()], false),
        (vec![p0.as_str(), w1.as_str()], true),
    ] {
        let mut cut = env.ws(&env.cut_session(&admin, &keys, false).await).await;
        let r = cut.call("history", &w1, args()).await;
        assert_eq!(is_ok(&r), ok, "{keys:?}: {r:?}");
        if !ok {
            assert_eq!(err_status(&r), Some(Status::PermissionDenied), "{r:?}");
        }
    }
    // the overlay goes: p0 again, without the mark
    put_sites(Value::Map(BTreeMap::new())).await;
    let ev = ws.event(id).await;
    assert_eq!(get(&ev, "name"), &Value::from("p0"));
    let Value::Bytes(b) = get(&ev, "meta") else {
        panic!("{ev:?}")
    };
    let m: wyrm_core::NodeMeta = from_slice(b).unwrap();
    assert_eq!(m.has_history, None);

    h.detach().await;
    env.stop().await;
    let _ = std::fs::remove_dir_all(dir);
}

/// Security review GW-2: one user holds at most `SOCKETS_PER_USER` WebSockets; closing one
/// frees its place.
#[tokio::test(flavor = "multi_thread")]
async fn sockets_per_user_are_bounded() {
    let env = Env::start("sockets", wyrm_gateway::SESSION_TTL).await;
    let tok = env.session("root", ADMIN_PW).await;
    let mut open = Vec::new();
    for _ in 0..wyrm_gateway::SOCKETS_PER_USER {
        open.push(env.ws(&tok).await);
    }
    let t = env.ticket(&tok).await.unwrap();
    let url = format!("ws://{}/api/ws?ticket={t}", env.addr);
    assert!(
        tokio_tungstenite::connect_async(url).await.is_err(),
        "one more is refused"
    );
    drop(open.pop());
    let mut again = None;
    for _ in 0..50 {
        let t = env.ticket(&tok).await.unwrap();
        let url = format!("ws://{}/api/ws?ticket={t}", env.addr);
        if let Ok((s, _)) = tokio_tungstenite::connect_async(url).await {
            again = Some(s);
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(again.is_some(), "a closed socket frees its place");
}

/// A model that answers from a script (no network).
struct ScriptedLlm(Mutex<std::collections::VecDeque<serde_json::Value>>);

impl wyrm_link_agent::llm::LlmClient for ScriptedLlm {
    fn messages(&self, _body: serde_json::Value) -> wyrm_link_agent::llm::LlmFuture<'_> {
        let r = self
            .0
            .lock()
            .unwrap()
            .pop_front()
            .ok_or_else(|| "script exhausted".to_owned());
        Box::pin(async move { r })
    }
}

const AGENT: &str = "wy/test/downstream/agent";

const AGENT_SEED: [u8; 32] = [9; 32];

/// The flow engine as the broker starts it: the gateway's key whole, the agent's at `read`.
async fn spawn_engine(env: &Env, dir: &str) -> LinkHandle<wyrm_flow::Engine> {
    let host = wyrm_flow::FlowHost::open(&temp_dir(dir), b"flow-test-hmac-key", SITE).unwrap();
    let root = format!("wy/{SITE}/dataflows");
    let mut lc = LinkConfig::new(SITE, "dataflows");
    lc.admin_keys = vec![env.gw.verifying_key()];
    lc.limited_keys = vec![wyrm_link_sdk::LimitedKey {
        key: ed25519_dalek::SigningKey::from_bytes(&AGENT_SEED).verifying_key(),
        cap: Perm::Read,
        scopes: vec![root.clone()],
        subject: wyrm_link_sdk::Subject::Is("ai:agent".into()),
    }];
    lc.root = Some(root);
    wyrm_link_sdk::spawn::<wyrm_flow::Engine>(
        env.session.clone(),
        lc,
        wyrm_flow::EngineStart {
            host,
            admin_keys: vec![env.gw.verifying_key()],
            proof_keys: Vec::new(),
        },
    )
    .await
    .unwrap()
}

/// An agent link whose model proposes: `g0/p0 := 42` (write), `g1/p1 := 7` (write) and a
/// flow deploy (config), then a proof of each point.
async fn spawn_agent(env: &Env) -> LinkHandle<wyrm_link_agent::Agent> {
    use serde_json::json;
    let propose = |id: &str, input: serde_json::Value| json!({"type": "tool_use", "id": id, "name": "propose", "input": input});
    let def = json!({"id": "shed", "nodes": {"a": {"type": "subscribe", "key": "downstream/mock/g0/p0"}}, "edges": []});
    let script = vec![
        json!({"content": [
            propose("t1", json!({"op": "set", "path": "downstream/mock/g0/p0", "value": 42.5, "reason": "asked"})),
            propose("t2", json!({"op": "set", "path": "downstream/mock/g1/p1", "value": 7, "reason": "asked"})),
            propose("t3", json!({"op": "deploy", "def": def, "reason": "asked"})),
            propose("t4", json!({"op": "expect", "path": "downstream/mock/g0/p0", "equals": 42.5, "timeout_s": 5})),
            propose("t5", json!({"op": "expect", "path": "downstream/mock/g1/p1", "equals": 7, "timeout_s": 5})),
        ], "stop_reason": "tool_use", "usage": {"input_tokens": 10, "output_tokens": 10}}),
        json!({"content": [{"type": "text", "text": "Plan: three steps."}], "stop_reason": "end_turn", "usage": {"input_tokens": 10, "output_tokens": 10}}),
    ];
    spawn_agent_with(env, script).await
}

/// An agent link whose model answers from `script`.
async fn spawn_agent_with(
    env: &Env,
    script: Vec<serde_json::Value>,
) -> LinkHandle<wyrm_link_agent::Agent> {
    env.gw.set_agent_links(vec!["agent".into()]);
    let mut lc = LinkConfig::new(SITE, "agent");
    lc.admin_keys = vec![env.gw.verifying_key()];
    lc.answer_val = true;
    lc.secrets = SecretStore::from_iter([("agent_key", Secret::new(AGENT_SEED.to_vec()))]);
    let params = wyrm_link_agent::AgentParams {
        allowed_prefixes: vec!["downstream/mock".into(), "dataflows".into()],
        ..Default::default()
    };
    wyrm_link_sdk::spawn::<wyrm_link_agent::Agent>(
        env.session.clone(),
        lc,
        wyrm_link_agent::AgentConfig {
            params,
            llm: Some(Arc::new(ScriptedLlm(Mutex::new(script.into())))),
        },
    )
    .await
    .unwrap()
}

fn text(v: &Value, k: &str) -> String {
    match get(v, k) {
        Value::Str(s) => s.clone(),
        other => panic!("{k}: {other:?} in {v:?}"),
    }
}

fn err_message(reply: &Value) -> String {
    text(get(reply, "error"), "message")
}

fn approve_args(steps: &[u64], plan: &str) -> Vec<(&'static str, Value)> {
    vec![
        ("action", Value::from("approve")),
        (
            "args",
            map([
                (
                    "steps",
                    Value::Array(steps.iter().map(|s| Value::UInt(*s)).collect()),
                ),
                ("plan", Value::from(plan)),
            ]),
        ),
    ]
}

/// ADR 0049 §1–4 (docs/studio.md §10 items 1, 6 and 11): a user reads a task's record with
/// `doc` and approves the steps they tick; the gateway signs those steps only, within the
/// user's grants, for the plan the link stores; `write` on the task is enough to approve.
#[tokio::test(flavor = "multi_thread")]
async fn a_user_reads_a_plan_and_approves_the_ticked_steps() {
    let env = Env::start("approve", wyrm_gateway::SESSION_TTL).await;
    let engine = spawn_engine(&env, "approve-flows").await;
    let agent = spawn_agent(&env).await;
    let admin = env.session("root", ADMIN_PW).await;
    let mut root = env.ws(&admin).await;

    // Ask: the stream ends with the task and its state
    let r = root
        .call(
            "invoke",
            AGENT,
            vec![
                ("action", Value::from("ask")),
                ("args", map([("task", Value::from("set two points"))])),
            ],
        )
        .await;
    assert!(is_ok(&r), "{r:?}");
    let id = text(get(&r, "result"), "task");
    assert_eq!(text(get(&r, "result"), "state"), "awaiting_approval");
    let task = format!("{AGENT}/tasks/{id}");

    // §1: the record through `doc`
    let state = vec![("suffix", Value::from("~state"))];
    let r = root.call("doc", &task, state.clone()).await;
    assert!(is_ok(&r), "{r:?}");
    let rec = get(&r, "result").clone();
    assert_eq!(text(&rec, "state"), "awaiting_approval");
    assert_eq!(text(&rec, "ask"), "set two points");
    let Value::Array(plan) = get(&rec, "plan") else {
        panic!("plan: {rec:?}")
    };
    assert_eq!(plan.len(), 5, "{plan:?}");
    // the hash a client makes from the plan it shows is the link's
    let hash = wyrm_gateway::approve::plan_hash(plan).unwrap();
    assert_eq!(text(&rec, "plan_hash"), hash);
    let (k0, k1) = (format!("{ROOT}/g0/p0/~set"), format!("{ROOT}/g1/p1/~set"));
    let k2 = format!("wy/{SITE}/dataflows/~act/deploy");
    assert_eq!(text(&plan[0], "set"), format!("{ROOT}/g0/p0"));
    assert_eq!(get(&plan[0], "value"), &Value::Float(42.5));
    assert_eq!(text(&plan[0], "level"), "write");
    assert_eq!(get(&plan[0], "approval"), &Value::Bool(true));
    assert_eq!(text(&plan[2], "deploy"), format!("wy/{SITE}/dataflows"));
    assert_eq!(text(&plan[2], "level"), "config");
    assert_eq!(text(&plan[3], "expect"), format!("{ROOT}/g0/p0"));

    // a closed set of documents; a node without one; a user without `list` on the node
    for bad in [None, Some("~meta"), Some("~val"), Some("state")] {
        let extra = bad.map(|s| vec![("suffix", Value::from(s))]);
        let r = root.call("doc", &task, extra.unwrap_or_default()).await;
        assert_eq!(err_status(&r), Some(Status::InvalidParameter), "{bad:?}");
    }
    let r = root
        .call("doc", &format!("{ROOT}/g0/p0"), state.clone())
        .await;
    assert_eq!(err_status(&r), Some(Status::NotSupported), "{r:?}");
    let fo = env.add_user(&admin, "fo", &["flows_only"]).await;
    let mut fo = env.ws(&fo).await;
    let r = fo.call("doc", &task, state.clone()).await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied), "{r:?}");
    let r = fo.call("invoke", &task, approve_args(&[1], &hash)).await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied), "{r:?}");

    // only a task of a link the broker calls an agent: while the gateway does not know
    // this link as one, whatever it serves gets no token of the user
    env.gw.set_agent_links(Vec::new());
    let r = root.call("invoke", &task, approve_args(&[1], &hash)).await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied), "{r:?}");
    assert!(err_message(&r).contains("agent link"), "{r:?}");
    env.gw.set_agent_links(vec!["mock".into()]);
    let r = root.call("invoke", &task, approve_args(&[1], &hash)).await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied), "{r:?}");
    env.gw.set_agent_links(vec!["agent".into()]);
    // a key that is not a task node of it
    for key in [
        AGENT.to_owned(),
        format!("{task}/x"),
        format!("{ROOT}/tasks/{id}"),
    ] {
        let r = root.call("invoke", &key, approve_args(&[1], &hash)).await;
        assert_eq!(
            err_status(&r),
            Some(Status::PermissionDenied),
            "{key}: {r:?}"
        );
    }

    // the client names steps of the stored plan and nothing else
    for (steps, plan_hash, want) in [
        (vec![9], hash.as_str(), "no step 9"),
        (vec![4], hash.as_str(), "sends nothing"),
        (vec![1], "0000", "read it again"),
        (vec![], hash.as_str(), "no step"),
    ] {
        let r = root
            .call("invoke", &task, approve_args(&steps, plan_hash))
            .await;
        assert_eq!(err_status(&r), Some(Status::InvalidParameter), "{r:?}");
        assert!(err_message(&r).contains(want), "{r:?}");
    }
    // a token of the client's own making goes to the link as it is, and the link refuses it
    let forged = vec![
        ("action", Value::from("approve")),
        (
            "args",
            map([
                ("steps", Value::Array(vec![Value::UInt(1)])),
                ("plan", Value::from(hash.as_str())),
                ("approvals", map([("1", Value::Bytes(vec![1; 80]))])),
            ]),
        ),
    ];
    let r = root.call("invoke", &task, forged).await;
    assert!(!is_ok(&r), "{r:?}");

    // ADR 0078: a session for one project approves nothing, whoever's it is and whatever
    // its keys
    let all = format!("{task}/**");
    let mut cut = env.ws(&env.cut_session(&admin, &[&all], true).await).await;
    let r = cut.call("invoke", &task, approve_args(&[1], &hash)).await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied), "{r:?}");

    // §2: a step outside the user's grants, and a config step for a user with write:
    // refused whole before anything is sent, the step and the missing right named
    let ap = env.add_user(&admin, "ap", &["approver"]).await;
    let mut ap = env.ws(&ap).await;
    let r = ap.call("invoke", &task, approve_args(&[1, 2], &hash)).await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied), "{r:?}");
    assert_eq!(
        err_message(&r),
        format!("step 2 needs write on {k1}; you have read")
    );
    let r = ap.call("invoke", &task, approve_args(&[1, 3], &hash)).await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied), "{r:?}");
    assert_eq!(
        err_message(&r),
        format!("step 3 needs config on {k2}; you have write")
    );
    assert!(env.audit.lock().unwrap().iter().any(
        |e| matches!(e, AuditEvent::Denied { op, user, .. } if *op == wyrm_gateway::DeniedFor::Approve && user == "ap")
    ));
    let r = ap.call("doc", &task, state.clone()).await;
    assert_eq!(text(get(&r, "result"), "state"), "awaiting_approval");
    let p0 = || {
        let v = env.link.as_ref().unwrap().ctx().last("g0/p0").unwrap().v;
        v.as_f64().unwrap()
    };
    assert_ne!(p0(), 42.5);

    // §3 and §4: `write` on the task is enough; the one ticked step runs with the user's
    // rights, the others are skipped, and so is the proof that needs one of them
    let r = ap.call("invoke", &task, approve_args(&[1], &hash)).await;
    assert!(is_ok(&r), "{r:?}");
    assert_eq!(text(get(&r, "result"), "state"), "running");
    let mut rec = Value::Null;
    for _ in 0..400 {
        let r = ap.call("doc", &task, state.clone()).await;
        rec = get(&r, "result").clone();
        if text(&rec, "state") != "running" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(text(&rec, "state"), "done", "{rec:?}");
    assert_eq!(p0(), 42.5);
    let Value::Array(plan) = get(&rec, "plan") else {
        panic!("plan: {rec:?}")
    };
    let result = |i: usize| {
        let r = get(&plan[i], "result");
        (text(r, "status"), text(r, "message"))
    };
    assert_eq!(result(0).0, "ok");
    assert_eq!(result(1), ("skipped".into(), "skipped by user:ap".into()));
    assert_eq!(result(2), ("skipped".into(), "skipped by user:ap".into()));
    assert_eq!(result(3).0, "ok", "the proof of step 1: {:?}", result(3));
    assert_eq!(
        result(4),
        ("skipped".into(), "skipped: needs step 2".into())
    );
    let Value::Array(log) = get(&rec, "log") else {
        panic!("log: {rec:?}")
    };
    assert!(
        log.iter()
            .any(|l| matches!(l, Value::Str(s) if s.contains("approved by user:ap"))),
        "{log:?}"
    );
    assert!(env.audit.lock().unwrap().iter().any(|e| matches!(
        e,
        AuditEvent::Approved { user, steps, skipped, .. }
            if user == "ap" && steps == std::slice::from_ref(&k0) && *skipped == 2
    )));
    // a second approve finds a task that no longer waits
    let r = ap.call("invoke", &task, approve_args(&[1], &hash)).await;
    assert_eq!(err_status(&r), Some(Status::InvalidParameter), "{r:?}");

    agent.stop().await;
    engine.stop().await;
    env.stop().await;
}

/// ADR 0049, amendment 2026-12-23: a user approves a flow the agent proposed; the gateway
/// signs the deploy and a proof for each command target with the user's rights, and the
/// engine takes them. A user who may deploy but not command a target approves nothing.
#[tokio::test(flavor = "multi_thread")]
async fn a_user_approves_a_flow_with_the_proofs_the_gateway_signs() {
    use serde_json::json;
    let env = Env::start("approve-deploy", wyrm_gateway::SESSION_TTL).await;
    let engine = spawn_engine(&env, "deploy-flows").await;
    let def = json!({
        "id": "copy",
        "permissions": {"maxperm": "write"},
        "nodes": {
            "src": {"type": "subscribe", "key": "downstream/mock/g0/p0"},
            "a": {"type": "set", "path": "downstream/mock/g1/p1"},
            "b": {"type": "set", "path": "downstream/mock/g0/p1"},
        },
        "edges": [["src.out", "a.in"], ["src.out", "b.in"]],
    });
    let usage = json!({"input_tokens": 10, "output_tokens": 10});
    let script = vec![
        json!({"content": [{"type": "tool_use", "id": "d", "name": "propose", "input": {"op": "deploy", "def": def}}], "stop_reason": "tool_use", "usage": usage}),
        json!({"content": [{"type": "text", "text": "Plan."}], "stop_reason": "end_turn", "usage": usage}),
    ];
    let agent = spawn_agent_with(&env, script).await;
    let admin = env.session("root", ADMIN_PW).await;
    let mut root = env.ws(&admin).await;
    let ask = vec![
        ("action", Value::from("ask")),
        ("args", map([("task", Value::from("copy p0"))])),
    ];
    let r = root.call("invoke", AGENT, ask).await;
    assert!(is_ok(&r), "{r:?}");
    let task = format!("{AGENT}/tasks/{}", text(get(&r, "result"), "task"));
    let state = vec![("suffix", Value::from("~state"))];
    let r = root.call("doc", &task, state.clone()).await;
    let rec = get(&r, "result").clone();
    let Value::Array(plan) = get(&rec, "plan") else {
        panic!("plan: {rec:?}")
    };
    let hash = wyrm_gateway::approve::plan_hash(plan).unwrap();

    // config on flows, read on one branch of the devices
    let de = env.add_user(&admin, "de", &["deployer"]).await;
    let mut de = env.ws(&de).await;
    let r = de.call("invoke", &task, approve_args(&[1], &hash)).await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied), "{r:?}");
    assert_eq!(
        err_message(&r),
        format!("step 1 needs write on {ROOT}/g1/p1/~set; you have read")
    );

    let r = root.call("invoke", &task, approve_args(&[1], &hash)).await;
    assert!(is_ok(&r), "{r:?}");
    let mut rec = Value::Null;
    for _ in 0..400 {
        let r = root.call("doc", &task, state.clone()).await;
        rec = get(&r, "result").clone();
        if text(&rec, "state") != "running" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(text(&rec, "state"), "done", "{rec:?}");
    // no token of the user stays in the record
    assert!(!format!("{rec:?}").contains("proofs"), "{rec:?}");
    let flow = format!("wy/{SITE}/dataflows/copy");
    let r = root
        .call("doc", &flow, vec![("suffix", Value::from("~def"))])
        .await;
    assert_eq!(get(get(&r, "result"), "version"), &Value::UInt(1), "{r:?}");
    agent.stop().await;
    engine.stop().await;
    env.stop().await;
}

/// ADR 0049, amendment of 2026-11-14: a user reads what the model offers (a fix for a
/// step's warning, rows for "the same for more") through `doc`; a follow-up ask replaces
/// the plan that waits, and the gateway signs nothing of a replaced plan.
#[tokio::test(flavor = "multi_thread")]
async fn a_replaced_plan_is_not_signed_and_suggestions_are_read_through_doc() {
    use serde_json::json;
    let env = Env::start("replaced", wyrm_gateway::SESSION_TTL).await;
    let call = |id: &str, name: &str, input: serde_json::Value| json!({"type": "tool_use", "id": id, "name": name, "input": input});
    let usage = json!({"input_tokens": 10, "output_tokens": 10});
    let end = json!({"content": [{"type": "text", "text": "Plan."}], "stop_reason": "end_turn", "usage": usage});
    let script = vec![
        json!({"content": [
            call("t1", "propose", json!({"op": "set", "path": "downstream/mock/g0/p0", "value": 42.5, "warn": "g0 is in use"})),
            call("s1", "suggest", json!({"label": "Use g1 instead", "detail": "g1 is free", "changes": 1, "step": 1})),
            call("s2", "suggest", json!({"label": "Same for more", "changes": 1, "rows": [
                {"path": "downstream/mock/g1/p1", "label": "p1"},
            ]})),
        ], "stop_reason": "tool_use", "usage": usage}),
        end.clone(),
        json!({"content": [
            call("t1", "propose", json!({"op": "set", "path": "downstream/mock/g1/p1", "value": 7})),
        ], "stop_reason": "tool_use", "usage": usage}),
        end,
    ];
    let agent = spawn_agent_with(&env, script).await;
    let admin = env.session("root", ADMIN_PW).await;
    let mut root = env.ws(&admin).await;
    let ask = vec![
        ("action", Value::from("ask")),
        ("args", map([("task", Value::from("set a point"))])),
    ];
    let r = root.call("invoke", AGENT, ask).await;
    assert!(is_ok(&r), "{r:?}");
    let old = text(get(&r, "result"), "task");
    let old_task = format!("{AGENT}/tasks/{old}");
    let state = vec![("suffix", Value::from("~state"))];
    let r = root.call("doc", &old_task, state.clone()).await;
    let rec = get(&r, "result").clone();
    let Value::Array(plan) = get(&rec, "plan") else {
        panic!("plan: {rec:?}")
    };
    assert_eq!(text(&plan[0], "model_warn"), "g0 is in use");
    let Value::Array(offered) = get(&rec, "suggestions") else {
        panic!("suggestions: {rec:?}")
    };
    assert_eq!(offered.len(), 2, "{offered:?}");
    assert_eq!(get(&offered[0], "step"), &Value::UInt(1));
    assert_eq!(text(&offered[0], "label"), "Use g1 instead");
    let Value::Array(rows) = get(&offered[1], "rows") else {
        panic!("rows: {offered:?}")
    };
    assert_eq!(text(&rows[0], "key"), format!("{ROOT}/g1/p1"));
    let hash = wyrm_gateway::approve::plan_hash(plan).unwrap();

    // the person picks the fix: a follow-up ask with the fix as its text
    let pick = format!(
        "{}. {}",
        text(&offered[0], "label"),
        text(&offered[0], "detail")
    );
    let follow = vec![
        ("action", Value::from("ask")),
        (
            "args",
            map([
                ("task", Value::from(pick.as_str())),
                ("parent", Value::from(old.as_str())),
            ]),
        ),
    ];
    let r = root.call("invoke", AGENT, follow).await;
    assert!(is_ok(&r), "{r:?}");
    let new = text(get(&r, "result"), "task");
    assert_eq!(text(get(&r, "result"), "state"), "awaiting_approval");
    let new_task = format!("{AGENT}/tasks/{new}");

    // the old plan: replaced in the record, and nothing of it is signed
    let r = root.call("doc", &old_task, state.clone()).await;
    let rec = get(&r, "result").clone();
    assert_eq!(text(&rec, "state"), "failed");
    assert_eq!(text(&rec, "replaced_by"), new);
    let r = root
        .call("invoke", &old_task, approve_args(&[1], &hash))
        .await;
    assert_eq!(err_status(&r), Some(Status::InvalidParameter), "{r:?}");
    assert!(
        err_message(&r).contains(&format!("replaced by {new}")),
        "{r:?}"
    );
    assert!(
        !env.audit
            .lock()
            .unwrap()
            .iter()
            .any(|e| matches!(e, AuditEvent::Approved { .. })),
        "no token was made for the replaced plan"
    );
    let p0 = env.link.as_ref().unwrap().ctx().last("g0/p0").unwrap().v;
    assert_ne!(p0.as_f64(), Some(42.5));

    // the new plan is approved as any plan
    let r = root.call("doc", &new_task, state.clone()).await;
    let rec = get(&r, "result").clone();
    assert_eq!(text(&rec, "parent"), old);
    let Value::Array(plan) = get(&rec, "plan") else {
        panic!("plan: {rec:?}")
    };
    let hash = wyrm_gateway::approve::plan_hash(plan).unwrap();
    let r = root
        .call("invoke", &new_task, approve_args(&[1], &hash))
        .await;
    assert!(is_ok(&r), "{r:?}");
    let mut rec = Value::Null;
    for _ in 0..400 {
        let r = root.call("doc", &new_task, state.clone()).await;
        rec = get(&r, "result").clone();
        if text(&rec, "state") != "running" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(text(&rec, "state"), "done", "{rec:?}");
    let p1 = env.link.as_ref().unwrap().ctx().last("g1/p1").unwrap().v;
    assert_eq!(p1.as_f64(), Some(7.0));

    agent.stop().await;
    env.stop().await;
}

/// ADR 0049 rule 5: an approval is a token for exactly one request key, capped at the level
/// the step needs, bound to its request body, short-lived, the user as its subject.
#[test]
fn an_approval_token_is_for_one_step_and_one_body() {
    let mut cfg = GatewayConfig::new(
        SITE,
        temp_dir("approval-token"),
        "127.0.0.1:0".parse().unwrap(),
    );
    cfg.downstream_sites = vec!["edge".into()];
    let gw = Gateway::open(cfg, b"k").unwrap();
    let p = wyrm_gateway::Principal {
        name: "eng".into(),
        roles: vec!["engineer".into()],
        rights: RoleTable::default()
            .grants(SITE, &["engineer".into()])
            .into(),
        claims: wyrm_gateway::SessionClaims {
            sub: "eng".into(),
            roles: vec!["engineer".into()],
            exp: u64::MAX,
            iat: 0,
            jti: [0; 16],
            gen: 0,
            amr: wyrm_gateway::Amr::Password,
            auth_at: 0,
            dev: None,
        },
    };
    let claims = |tok: Vec<u8>| -> wyrm_core::PtokClaims {
        let parts = wyrm_core::ptok::split(&tok).unwrap();
        from_slice(parts.claims).unwrap()
    };
    let t = gw.tokens_for(&p);
    let key = format!("wy/{SITE}/downstream/m/p/~set");
    let a = claims(t.approval(&key, Perm::Write, [7; 32]).unwrap());
    assert_eq!(a.sub, "user:eng");
    assert_eq!(a.site, SITE);
    assert_eq!(a.grants.len(), 1);
    assert_eq!(a.grants[0].k, key);
    // an engineer has config there; the approval carries the step's level and no more
    assert_eq!(a.max, Perm::Write);
    assert_eq!(a.args, Some([7; 32]));
    assert_eq!(a.auth, None, "a `~set` token names no further rights");
    assert_eq!(a.exp - a.iat, wyrm_gateway::approve::APPROVAL_TTL.as_secs());
    let b = claims(t.approval(&key, Perm::Write, [7; 32]).unwrap());
    assert_ne!(a.jti, b.jti, "single use: a new jti each");
    // a site below: its own name, the user with ours
    let d = claims(
        t.approval("wy/edge/downstream/m/p/~act/go", Perm::Config, [1; 32])
            .unwrap(),
    );
    assert_eq!((d.site.as_str(), d.max), ("edge", Perm::Config));
    assert_eq!(d.sub, format!("user:eng@{SITE}"));
    assert_eq!(d.grants[0].k, "wy/edge/downstream/m/p/~act/go");
    // out of the user's grants or out of reach: no token at all
    assert!(t
        .approval(&format!("wy/{SITE}/sys/~act/x"), Perm::Config, [0; 32])
        .is_none());
    assert!(t
        .approval("wy/other/downstream/m/p/~set", Perm::Write, [0; 32])
        .is_none());
    // a viewer: the token cannot give more than the user's own level
    let mut v = p.clone();
    v.rights = RoleTable::default().grants(SITE, &["viewer".into()]).into();
    let c = claims(
        gw.tokens_for(&v)
            .approval(&key, Perm::Config, [0; 32])
            .unwrap(),
    );
    assert_eq!(c.grants[0].p.min(c.max), Perm::Read);
}

/// Security review of PR 86, item 1: with `step_up: config`, an approval that would sign a
/// token for a `config` step (a flow deploy) asks for the step-up before anything is signed,
/// as a direct `config` invoke does; a direct deploy is asked too. After the confirm it
/// goes through.
#[tokio::test(flavor = "multi_thread")]
async fn approving_a_config_step_needs_the_step_up() {
    let policy = wyrm_gateway::DevicePolicy {
        step_up: wyrm_gateway::StepUp::Config,
        fresh_s: 3,
        ..Default::default()
    };
    let env = Env::start_with("approve-stepup", wyrm_gateway::SESSION_TTL, policy).await;
    let engine = spawn_engine(&env, "approve-stepup-flows").await;
    let agent = spawn_agent(&env).await;
    let admin = env.session("root", ADMIN_PW).await;
    let mut root = env.ws(&admin).await;
    let r = root
        .call(
            "invoke",
            AGENT,
            vec![
                ("action", Value::from("ask")),
                ("args", map([("task", Value::from("set two points"))])),
            ],
        )
        .await;
    assert!(is_ok(&r), "{r:?}");
    let task = format!("{AGENT}/tasks/{}", text(get(&r, "result"), "task"));
    let r = root
        .call("doc", &task, vec![("suffix", Value::from("~state"))])
        .await;
    let rec = get(&r, "result").clone();
    let Value::Array(plan) = get(&rec, "plan") else {
        panic!("plan: {rec:?}")
    };
    assert_eq!(text(&plan[2], "level"), "config");
    let hash = wyrm_gateway::approve::plan_hash(plan).unwrap();
    // the session's login is older than the step-up window
    tokio::time::sleep(Duration::from_secs(4)).await;
    let r = root
        .call("invoke", &task, approve_args(&[1, 3], &hash))
        .await;
    let err = get(&r, "error");
    assert_eq!(get(err, "code"), &Value::from("confirm_required"), "{r:?}");
    assert!(matches!(get(err, "nonce"), Value::Bytes(_)), "{r:?}");
    // nothing was signed or sent: the task still waits
    let r = root
        .call("doc", &task, vec![("suffix", Value::from("~state"))])
        .await;
    assert_eq!(text(get(&r, "result"), "state"), "awaiting_approval");
    // a deploy sent directly is asked too (its proofs are signed by the gateway)
    let r = root
        .call(
            "invoke",
            &format!("wy/{SITE}/dataflows"),
            vec![("action", Value::from("deploy")), ("args", map([]))],
        )
        .await;
    assert_eq!(
        get(get(&r, "error"), "code"),
        &Value::from("confirm_required"),
        "{r:?}"
    );
    // confirmed with the password: the same approval goes through
    let (st, _) = env
        .http(
            "POST",
            "/api/confirm",
            Some(&admin),
            Some(map([("password", Value::from(ADMIN_PW))])),
        )
        .await;
    assert_eq!(st, 200);
    let r = root
        .call("invoke", &task, approve_args(&[1, 3], &hash))
        .await;
    assert!(is_ok(&r), "{r:?}");
    // a deploy by a user whose grant is below config is asked too: only the deploy rule
    // catches it (the action's level alone would leave it to the engine)
    let ap = env.add_user(&admin, "ap", &["approver"]).await;
    tokio::time::sleep(Duration::from_secs(4)).await;
    let mut ap = env.ws(&ap).await;
    let r = ap
        .call(
            "invoke",
            &format!("wy/{SITE}/dataflows"),
            vec![("action", Value::from("deploy")), ("args", map([]))],
        )
        .await;
    assert_eq!(
        get(get(&r, "error"), "code"),
        &Value::from("confirm_required"),
        "{r:?}"
    );
    agent.stop().await;
    engine.stop().await;
    env.stop().await;
}

/// The level name of `reach.<section>.<which>` in a `/api/me` document.
fn reach_of(me: &Value, section: &str, which: &str) -> String {
    match get(get(get(me, "reach"), section), which) {
        Value::Str(s) => s.clone(),
        v => panic!("reach.{section}.{which}: {v:?} in {me:?}"),
    }
}

const SECTIONS: [&str; 6] = [
    "downstream",
    "dataflows",
    "storage",
    "upstream",
    "pub",
    "sys",
];

/// ADR 0062: `reach` in `GET /api/me` is the proxy's own answer. For every section and
/// for the own site and a downstream site, `any` is above `none` exactly when a
/// `children` of the section's root is not refused by the gateway.
#[tokio::test(flavor = "multi_thread")]
async fn reach_in_me_agrees_with_the_proxy() {
    let env = Env::start_cfg("reach", |cfg| {
        cfg.downstream_sites = vec!["edge".into()];
        // a grant written with the downstream site's name: the proxy checks a key of
        // that site as the own site's, so it reaches nothing
        cfg.roles.insert(
            "edge_only",
            vec![("wy/edge/downstream/**".into(), Perm::Read)],
        );
        // read on all of sys: no admin, but the system screens are readable
        cfg.roles.insert(
            "sys_reader",
            vec![
                ("wy/{site}/sys/**".into(), Perm::Read),
                ("wy/{site}/downstream/**".into(), Perm::Read),
            ],
        );
    })
    .await;
    let admin = env.session("root", ADMIN_PW).await;
    let cases = [
        ("vera", "viewer"),
        ("oleh", "operator"),
        ("ed", "edge_only"),
        ("sam", "sys_reader"),
    ];
    let mut docs = BTreeMap::new();
    for (user, role) in cases {
        let tok = env.add_user(&admin, user, &[role]).await;
        let (st, me) = env.http("GET", "/api/me", Some(&tok), None).await;
        assert_eq!(st, 200, "{me:?}");
        let mut ws = env.ws(&tok).await;
        for section in SECTIONS {
            let any = reach_of(&me, section, "any");
            for site in [SITE, "edge"] {
                let r = ws
                    .call("children", &format!("wy/{site}/{section}"), vec![])
                    .await;
                let refused = err_status(&r) == Some(Status::PermissionDenied);
                assert_eq!(
                    refused,
                    any == "none",
                    "{role}: {section} on {site}: reach {any}, reply {r:?}"
                );
            }
        }
        let admin_flag = get(&me, "admin") == &Value::Bool(true);
        let (users, _) = env.http("GET", "/api/users", Some(&tok), None).await;
        assert_eq!(admin_flag, users == 200, "{role}");
        docs.insert(user, me);
    }
    // the cases by name
    for section in SECTIONS {
        assert_eq!(reach_of(&docs["ed"], section, "any"), "none", "{section}");
    }
    let sam = &docs["sam"];
    assert_eq!(reach_of(sam, "sys", "any"), "read");
    assert_eq!(reach_of(sam, "sys", "all"), "read");
    assert_eq!(get(sam, "admin"), &Value::Bool(false));
    let vera = &docs["vera"];
    assert_eq!(reach_of(vera, "downstream", "all"), "read");
    assert_eq!(reach_of(vera, "dataflows", "any"), "none");
    let (_, root) = env.http("GET", "/api/me", Some(&admin), None).await;
    assert_eq!(reach_of(&root, "sys", "all"), "config");
    assert_eq!(get(&root, "admin"), &Value::Bool(true));
    env.stop().await;
}

/// ADR 0062: the WebSocket `me` stream sends the document at once, nothing while it is
/// the same, and the new one within one recheck of a role change.
#[tokio::test(flavor = "multi_thread")]
async fn the_me_stream_follows_a_role_change_within_one_recheck() {
    let recheck = Duration::from_millis(300);
    let env = Env::start_cfg("me-stream", |cfg| cfg.recheck = recheck).await;
    let admin = env.session("root", ADMIN_PW).await;
    let tok = env.add_user(&admin, "olena", &["viewer"]).await;
    let mut ws = env.ws(&tok).await;
    let id = ws.send("me", "", vec![]).await;
    let ev = ws.event(id).await;
    assert_eq!(get(&ev, "type"), &Value::from("me"));
    let me = get(&ev, "me").clone();
    assert_eq!(
        get(&me, "roles"),
        &Value::Array(vec![Value::from("viewer")])
    );
    assert_eq!(reach_of(&me, "dataflows", "any"), "none");
    // the same as `GET /api/me`, which adds a person's identity attributes (ADR 0061)
    let (_, doc) = env.http("GET", "/api/me", Some(&tok), None).await;
    let Value::Map(mut doc) = doc else {
        panic!("/api/me is a map")
    };
    for k in ["attrs", "attrs_at", "attrs_state"] {
        assert!(doc.remove(k).is_some(), "/api/me has {k}");
    }
    assert_eq!(me, Value::Map(doc));
    // several rechecks with no change: nothing on the stream
    let quiet = tokio::time::timeout(recheck * 4, ws.frame()).await;
    assert!(quiet.is_err(), "no frame while nothing changed: {quiet:?}");
    // a role given now shows within one recheck
    let (st, v) = env
        .http(
            "POST",
            "/api/users/olena/roles",
            Some(&admin),
            Some(map([(
                "roles",
                Value::Array(vec![Value::from("viewer"), Value::from("operator")]),
            )])),
        )
        .await;
    assert_eq!(st, 200, "{v:?}");
    let given = std::time::Instant::now();
    let ev = ws.event(id).await;
    assert!(given.elapsed() < recheck * 3, "{:?}", given.elapsed());
    let me = get(&ev, "me");
    assert_eq!(reach_of(me, "dataflows", "any"), "read");
    assert_eq!(
        get(me, "roles"),
        &Value::Array(vec![Value::from("viewer"), Value::from("operator")])
    );
    // the stream ends like any other
    let r = ws
        .call("unsubscribe", "", vec![("sub", Value::UInt(id))])
        .await;
    assert!(is_ok(&r), "{r:?}");
    // a stream needs an id the client reads
    ws.next_id = 0;
    let r = ws.call("me", "", vec![]).await;
    assert_eq!(err_status(&r), Some(Status::InvalidParameter), "{r:?}");
    env.stop().await;
}

/// ADR 0062: the public `/api/info` names what a client may ask for, and nothing of a
/// user.
#[tokio::test(flavor = "multi_thread")]
async fn info_names_the_me_stream() {
    let env = Env::start("info-features", wyrm_gateway::SESSION_TTL).await;
    let (st, info) = env.http("GET", "/api/info", None, None).await;
    assert_eq!(st, 200);
    assert_eq!(
        get(&info, "features"),
        // no CA for viewer servers was given to this gateway
        &map([
            ("me_stream", Value::Bool(true)),
            ("viewers", Value::Bool(false)),
            ("viewer_session", Value::Bool(true)),
        ])
    );
    assert_eq!(get(&info, "reach"), &Value::Null);
    env.stop().await;
}

// ADR 0078 §4: a session for one project.

fn cut_body(keys: &[&str], write: bool) -> Value {
    map([
        ("project", Value::from("hall-1")),
        (
            "keys",
            Value::Array(keys.iter().map(|k| Value::from(*k)).collect()),
        ),
        ("write", Value::Bool(write)),
    ])
}

impl Env {
    async fn cut(&self, token: &str, keys: &[&str], write: bool) -> (u16, Value) {
        self.http(
            "POST",
            "/api/viewer-session",
            Some(token),
            Some(cut_body(keys, write)),
        )
        .await
    }

    async fn cut_session(&self, token: &str, keys: &[&str], write: bool) -> String {
        let (st, v) = self.cut(token, keys, write).await;
        assert_eq!(st, 200, "{v:?}");
        text(&v, "session")
    }
}

/// The socket is closed by the gateway with 4001 within `wait`.
async fn closed_4001(ws: &mut Ws, wait: Duration) {
    let code = tokio::time::timeout(wait, async {
        loop {
            match ws.s.next().await {
                Some(Ok(Message::Close(c))) => break c.map(|c| u16::from(c.code)),
                Some(Ok(_)) => {}
                other => panic!("no close frame: {other:?}"),
            }
        }
    })
    .await
    .expect("closed in time");
    assert_eq!(code, Some(4001));
}

/// What the cut leaves out is out of reach over the WebSocket too: a wider list, subscribe
/// or read, a `config` right of the person, another site.
#[tokio::test(flavor = "multi_thread")]
async fn a_cut_session_reaches_its_keys_alone() {
    let env = Env::start("cut-ws", wyrm_gateway::SESSION_TTL).await;
    let root = env.session("root", ADMIN_PW).await;
    let g0 = format!("{ROOT}/g0/**");
    let one = format!("{ROOT}/g1/p1");
    let read = env.cut_session(&root, &[&g0, &one], false).await;

    let (st, me) = env.http("GET", "/api/me", Some(&read), None).await;
    assert_eq!(st, 200, "{me:?}");
    assert_eq!(text(&me, "sub"), "root");
    assert_eq!(text(&me, "max"), "read");
    assert_eq!(get(&me, "admin"), &Value::Bool(false));
    assert_eq!(
        get(&me, "viewer"),
        &map([
            ("project", Value::from("hall-1")),
            ("write", Value::Bool(false))
        ])
    );
    assert_eq!(
        get(&me, "grants"),
        &Value::Array(
            [&g0, &one]
                .iter()
                .map(|k| map([("k", Value::from(k.as_str())), ("p", Value::from("read"))]))
                .collect()
        )
    );
    assert_eq!(reach_of(&me, "downstream", "any"), "read");
    assert_eq!(reach_of(&me, "downstream", "all"), "none");
    assert_eq!(reach_of(&me, "sys", "any"), "none");

    let mut ws = env.ws(&read).await;
    assert!(is_ok(
        &ws.call("meta", &format!("{ROOT}/g0/p0"), vec![]).await
    ));
    assert!(is_ok(&ws.call("meta", &one, vec![]).await));
    for (op, key) in [
        ("meta", format!("{ROOT}/g1/p3")),
        ("meta", format!("wy/{SITE}/sys")),
        ("subscribe", format!("{ROOT}/g1/p3")),
        ("subscribe", format!("wy/{SITE}/storage/**")),
        ("history", format!("{ROOT}/g1/p3")),
        ("list", format!("wy/{SITE}/sys/users")),
    ] {
        let r = ws.call(op, &key, vec![]).await;
        assert_eq!(
            err_status(&r),
            Some(Status::PermissionDenied),
            "{op} {key}: {r:?}"
        );
    }
    let r = ws.call("children", &format!("{ROOT}/g0"), vec![]).await;
    assert_eq!(names(get(&r, "result")), ["p0", "p2", "p4"]);
    // a subscribe wider than the cut gives the values of the cut alone
    let sid = ws.send("subscribe", &format!("{ROOT}/**"), vec![]).await;
    assert!(is_ok(&ws.reply(sid).await));
    let mut keys = std::collections::BTreeSet::new();
    for _ in 0..40 {
        keys.insert(text(&ws.event(sid).await, "key"));
    }
    assert!(
        keys.iter()
            .all(|k| *k == one || k.starts_with(&format!("{ROOT}/g0/"))),
        "{keys:?}"
    );
    assert!(keys.contains(&one), "{keys:?}");

    // read only: neither a value nor a writing action, though the person may
    let p0 = format!("{ROOT}/g0/p0");
    let set = || vec![("value", Value::Float(4.0))];
    let r = ws.call("set", &p0, set()).await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied), "{r:?}");

    // with `write`: its keys, and no action of a node above them
    let write = env.cut_session(&root, &[&g0], true).await;
    let mut ws = env.ws(&write).await;
    let r = ws.call("set", &p0, set()).await;
    assert!(is_ok(&r), "{r:?}");
    let r = ws.call("set", &one, set()).await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied), "{r:?}");
    let r = ws
        .call("invoke", ROOT, vec![("action", Value::from("reset"))])
        .await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied), "{r:?}");
    env.stop().await;
}

/// A subscribe and a list of a node above the cut show its children in the cut alone; a
/// person with less than the cut asks for keeps what the roles give.
#[tokio::test(flavor = "multi_thread")]
async fn a_cut_session_is_no_more_than_the_roles() {
    let env = Env::start("cut-roles", wyrm_gateway::SESSION_TTL).await;
    let root = env.session("root", ADMIN_PW).await;
    let guest = env.add_user(&root, "guest", &["limited"]).await;
    let tree = format!("{ROOT}/**");
    let tok = env.cut_session(&guest, &[&tree], true).await;
    let (_, me) = env.http("GET", "/api/me", Some(&tok), None).await;
    assert_eq!(text(&me, "max"), "read", "{me:?}");
    let mut ws = env.ws(&tok).await;
    let r = ws.call("children", ROOT, vec![]).await;
    assert_eq!(names(get(&r, "result")), ["g0"], "g1 is `none` to them");
    let r = ws.call("meta", &format!("{ROOT}/g1/p1"), vec![]).await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied));
    let r = ws
        .call(
            "set",
            &format!("{ROOT}/g0/p0"),
            vec![("value", Value::Float(1.0))],
        )
        .await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied));
    env.stop().await;
}

/// No route but its own takes a cut session, whatever the person may do; it makes no
/// further session, and its keys are checked.
#[tokio::test(flavor = "multi_thread")]
async fn a_cut_session_opens_no_other_route() {
    let env = Env::start("cut-routes", wyrm_gateway::SESSION_TTL).await;
    let root = env.session("root", ADMIN_PW).await;
    let tree = format!("{ROOT}/**");
    let cut = env.cut_session(&root, &[&tree], true).await;
    let invoke = format!("/api/invoke?key={ROOT}&action=reset");
    for (method, path) in [
        ("POST", "/api/viewer-session"),
        ("POST", invoke.as_str()),
        ("GET", "/api/users"),
        ("POST", "/api/users"),
        ("GET", "/api/users/root"),
        ("GET", "/api/viewers"),
        ("POST", "/api/viewers"),
        ("GET", "/api/devices"),
        ("POST", "/api/devices"),
        ("POST", "/api/me/password"),
        ("POST", "/api/confirm"),
        ("GET", "/api/access-request"),
        ("GET", "/api/sign-in/methods"),
        ("POST", "/api/sso/entra/start"),
        ("GET", "/oauth/authorize"),
        ("POST", "/oauth/token"),
        ("POST", "/mcp"),
        ("GET", "/mcp"),
        ("GET", "/api/me/"),
        ("GET", "/api/no-such-route"),
    ] {
        let (st, v) = env.http(method, path, Some(&cut), None).await;
        assert_eq!(st, 403, "{method} {path}: {v:?}");
        assert_eq!(get(&v, "code"), &Value::from("viewer_session"), "{path}");
    }
    // the library's own door for a full session does not take it either
    assert!(env.gw.authenticate(&cut).is_none());
    // and a signed token that claims to be one is nobody's
    let forged = wyrm_gateway::session::SessionKey::derive(b"test state key").mint(
        &wyrm_gateway::SessionClaims {
            sub: "root".into(),
            roles: vec!["admin".into()],
            exp: wyrm_core::clock::now_s() + 600,
            iat: wyrm_core::clock::now_s(),
            jti: [9; 16],
            gen: env.gw.user("root").unwrap().gen,
            amr: wyrm_gateway::Amr::Viewer,
            auth_at: 0,
            dev: None,
        },
    );
    assert_eq!(env.http("GET", "/api/me", Some(&forged), None).await.0, 401);

    // who makes one, and of what
    assert_eq!(
        env.http(
            "POST",
            "/api/viewer-session",
            None,
            Some(cut_body(&[&tree], false))
        )
        .await
        .0,
        401
    );
    for keys in [
        vec![],
        vec!["wy/**"],
        vec!["wy/test/**"],
        vec!["wy/*/downstream/mock"],
        vec!["wy/other/downstream/mock"],
        vec!["wy/test/downstream/mock/~act/reset"],
    ] {
        let (st, v) = env.cut(&root, &keys, false).await;
        assert_eq!(st, 400, "{keys:?}: {v:?}");
    }
    let many: Vec<String> = (0..513).map(|i| format!("{ROOT}/x{i}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert_eq!(env.cut(&root, &many, false).await.0, 400);
    assert_eq!(env.cut(&root, &many[..512], false).await.0, 200);
    env.stop().await;
}

/// It ends by itself, with its parent, and with the ninth of a person; its sign-out leaves
/// the parent and the other ones alone.
#[tokio::test(flavor = "multi_thread")]
async fn a_cut_session_ends_with_its_parent() {
    let recheck = Duration::from_millis(200);
    let env = Env::start_cfg("cut-end", |cfg| cfg.recheck = recheck).await;
    let root = env.session("root", ADMIN_PW).await;
    let guest = env.add_user(&root, "guest", &["operator"]).await;
    let tree = format!("{ROOT}/**");
    let status = |t: String| {
        let env = &env;
        async move { env.http("GET", "/api/me", Some(&t), None).await.0 }
    };
    let (st, v) = env.cut(&guest, &[&tree], false).await;
    assert_eq!(st, 200);
    let (_, parent) = env.http("GET", "/api/me", Some(&guest), None).await;
    let (Value::UInt(exp), Value::UInt(end)) = (get(&v, "exp"), get(&parent, "exp")) else {
        panic!("{v:?} {parent:?}")
    };
    assert!(exp <= end && *exp <= wyrm_core::clock::now_s() + 12 * 3600);

    // sign-out of one
    let (a, b) = (
        text(&v, "session"),
        env.cut_session(&guest, &[&tree], false).await,
    );
    let mut ws = env.ws(&a).await;
    let (st, _) = env.http("POST", "/api/me/sign-out", Some(&a), None).await;
    assert_eq!(st, 200);
    closed_4001(&mut ws, Duration::from_secs(5)).await;
    assert_eq!(status(a).await, 401);
    assert_eq!(status(b.clone()).await, 200);
    assert_eq!(status(guest.clone()).await, 200);

    // the oldest of nine goes
    let mut all = vec![b];
    for _ in 0..8 {
        all.push(env.cut_session(&guest, &[&tree], false).await);
    }
    assert_eq!(status(all[0].clone()).await, 401);
    assert_eq!(status(all[1].clone()).await, 200);

    // a role taken away narrows an open socket, all of them end it
    let live = all.pop().unwrap();
    let mut ws = env.ws(&live).await;
    assert!(is_ok(&ws.call("meta", ROOT, vec![]).await));
    let sid = ws.send("subscribe", &tree, vec![]).await;
    assert!(is_ok(&ws.reply(sid).await));
    env.gw
        .set_roles("guest", vec!["flows_only".into()])
        .unwrap();
    let r = ws.call("meta", ROOT, vec![]).await;
    assert_eq!(err_status(&r), Some(Status::PermissionDenied), "{r:?}");

    // the parent ends: a disabled account, with no frame sent
    env.gw.set_disabled("guest", true).unwrap();
    closed_4001(&mut ws, Duration::from_secs(5)).await;
    assert_eq!(status(live.clone()).await, 401);
    env.gw.set_disabled("guest", false).unwrap();

    // sign-out of the person ends every one
    let again = env.session("guest", "user password").await;
    let cut = env
        .cut_session(&again, &[&format!("wy/{SITE}/dataflows/**")], false)
        .await;
    assert_eq!(status(cut.clone()).await, 200);
    let mut ws = env.ws(&cut).await;
    env.http("POST", "/api/me/sign-out", Some(&again), None)
        .await;
    closed_4001(&mut ws, Duration::from_secs(5)).await;
    assert_eq!(status(cut).await, 401);

    let audit = env.audit.lock().unwrap().clone();
    let count = |c: &str| {
        audit
            .iter()
            .filter(|e| matches!(e, AuditEvent::ViewerSession { user, change, .. } if user == "guest" && *change == c))
            .count()
    };
    assert_eq!((count("created"), count("ended")), (11, 1));
    env.stop().await;
}

/// The end of the parent's own time is the end of the cut session, on an open socket too.
#[tokio::test(flavor = "multi_thread")]
async fn a_cut_session_does_not_outlive_its_parent() {
    let env = Env::start("cut-ttl", Duration::from_secs(3)).await;
    let root = env.session("root", ADMIN_PW).await;
    let cut = env
        .cut_session(&root, &[&format!("{ROOT}/**")], false)
        .await;
    let mut ws = env.ws(&cut).await;
    closed_4001(&mut ws, Duration::from_secs(6)).await;
    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert_eq!(env.http("GET", "/api/me", Some(&cut), None).await.0, 401);
    env.stop().await;
}

/// The token a cut session's request carries: its own key at the cut's level, never
/// `config`, and "no right on another key" said to the link.
#[tokio::test(flavor = "multi_thread")]
async fn the_tokens_of_a_cut_session_say_no_more_than_it() {
    use wyrm_client::TokenSource;
    let env = Env::start("cut-tokens", wyrm_gateway::SESSION_TTL).await;
    env.gw.set_downstream_sites(vec!["edge".into()]);
    let root = env.session("root", ADMIN_PW).await;
    let keys = [
        format!("{ROOT}/**"),
        "wy/edge/downstream/plc/**".to_owned(),
        format!("wy/{SITE}/sys/links/**"),
    ];
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    let cut = env.cut_session(&root, &keys, true).await;
    let ticket = env.ticket(&cut).await.unwrap();
    let p = env.gw.redeem_ticket(&ticket).unwrap();
    assert!(!p.is_person() && !env.gw.is_admin(&p));
    let t = env.gw.tokens_for(&p);
    let claims = |key: &str| -> Option<wyrm_core::PtokClaims> {
        let tok = t.token(key)?;
        Some(from_slice(wyrm_core::ptok::split(&tok).unwrap().claims).unwrap())
    };
    for key in [
        format!("{ROOT}/~act/reset"),
        "wy/edge/downstream/plc/~act/reset".to_owned(),
    ] {
        let c = claims(&key).unwrap();
        assert_eq!(c.auth, Some(Vec::new()), "{key}");
        assert_eq!(c.max, Perm::Write);
        assert_eq!(c.grants.len(), 1);
        assert_eq!(c.grants[0].k, key);
    }
    // the broker's own section: read at most
    let c = claims(&format!("wy/{SITE}/sys/links/~act/grant")).unwrap();
    assert_eq!(c.max, Perm::Read);
    for key in [
        format!("wy/{SITE}/downstream/other/~act/reset"),
        format!("wy/{SITE}/downstream/plc/~act/reset"),
        "wy/edge/downstream/mock/~val".to_owned(),
        format!("wy/{SITE}/dataflows/~act/deploy"),
    ] {
        assert!(claims(&key).is_none(), "{key}");
    }
    assert!(
        t.approval(&format!("{ROOT}/~act/reset"), Perm::Write, [0; 32])
            .is_none(),
        "it approves nothing"
    );
    env.stop().await;
}
