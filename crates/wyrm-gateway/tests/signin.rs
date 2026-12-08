//! Company sign-in end to end (ADR 0060, "Consequences"): a gateway on loopback, a mock
//! IdP and a mock LDAP server in the test process, raw HTTP with CBOR bodies.
//!
//! The mock IdP speaks discovery, keys, the code grant with PKCE and the refresh grant;
//! the test is the browser (it reads the authorize URL and calls the gateway's callback).
//! The mock directory speaks LDAPv3 bind and search in BER, with a small filter evaluator
//! and Active Directory's in-chain rule for nested groups.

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
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use wyrm_core::codec::{from_slice, to_vec};
use wyrm_core::Value;
use wyrm_gateway::{AuditEvent, Gateway, GatewayConfig};
use wyrm_link_sdk::harness::{isolated_config, SITE};

const KEY: &[u8] = b"test state key";

/// Generate each fixture's credentials once per integration-test process.
struct Passwords {
    admin: String,
    service: String,
    olena: String,
    boss: String,
    guest: String,
    ops: String,
    local_boss: String,
    wrong: String,
}

static PASSWORDS: LazyLock<Passwords> = LazyLock::new(|| {
    let password = || URL_SAFE_NO_PAD.encode(wyrm_core::rand::bytes::<24>().unwrap());
    Passwords {
        admin: password(),
        service: password(),
        olena: password(),
        boss: password(),
        guest: password(),
        ops: password(),
        local_boss: password(),
        wrong: password(),
    }
});

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("wyrm-signin-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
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

fn text(v: &Value, k: &str) -> String {
    match get(v, k) {
        Value::Str(s) => s.clone(),
        other => panic!("{k}: {other:?} in {v:?}"),
    }
}

fn strs(v: &Value, k: &str) -> Vec<String> {
    match get(v, k) {
        Value::Array(a) => a
            .iter()
            .map(|x| match x {
                Value::Str(s) => s.clone(),
                o => panic!("{o:?}"),
            })
            .collect(),
        other => panic!("{k}: {other:?} in {v:?}"),
    }
}

fn list(items: &[&str]) -> Value {
    Value::Array(items.iter().map(|s| Value::from(*s)).collect())
}

// ---------- the gateway under test ----------

struct Env {
    gw: Arc<Gateway>,
    addr: SocketAddr,
    dir: PathBuf,
    stop: Option<oneshot::Sender<()>>,
    audit: Arc<Mutex<Vec<AuditEvent>>>,
    _session: zenoh::Session,
}

struct Reply {
    status: u16,
    head: String,
    body: Value,
}

impl Reply {
    fn code(&self) -> String {
        match get(&self.body, "code") {
            Value::Str(s) => s.clone(),
            _ => String::new(),
        }
    }

    fn header(&self, name: &str) -> Option<String> {
        self.head.lines().find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.eq_ignore_ascii_case(name).then(|| v.trim().to_owned())
        })
    }
}

impl Env {
    async fn start(name: &str) -> Self {
        Self::start_in(temp_dir(name)).await
    }

    async fn start_in(dir: PathBuf) -> Self {
        let cfg = GatewayConfig::new(SITE, dir.clone(), "127.0.0.1:0".parse().unwrap());
        let gw = Gateway::open(cfg, KEY).unwrap();
        let audit = Arc::new(Mutex::new(Vec::new()));
        let sink = audit.clone();
        gw.set_audit(move |e| sink.lock().unwrap().push(e));
        gw.ensure_admin("root", PASSWORDS.admin.as_str()).unwrap();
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
            dir,
            stop: Some(stop),
            audit,
            _session: session,
        }
    }

    fn stop(&mut self) {
        if let Some(s) = self.stop.take() {
            let _ = s.send(());
        }
    }

    async fn call(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> Reply {
        let body = body.map(|b| to_vec(&b).unwrap()).unwrap_or_default();
        let mut req = format!(
            "{method} {path} HTTP/1.1\r\nHost: gw\r\nConnection: close\r\nContent-Type: application/cbor\r\nContent-Length: {}\r\n",
            body.len()
        );
        if let Some(t) = token {
            req.push_str(&format!("Authorization: Bearer {t}\r\n"));
        }
        req.push_str("\r\n");
        let mut msg = req.into_bytes();
        msg.extend_from_slice(&body);
        let mut s = TcpStream::connect(self.addr).await.unwrap();
        s.write_all(&msg).await.unwrap();
        let mut resp = Vec::new();
        tokio::time::timeout(Duration::from_secs(40), s.read_to_end(&mut resp))
            .await
            .expect("http response in time")
            .unwrap();
        let split = resp
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("header end");
        let head = String::from_utf8_lossy(&resp[..split]).to_string();
        let status: u16 = head.split(' ').nth(1).unwrap().parse().unwrap();
        let raw = &resp[split + 4..];
        let cbor = head.to_ascii_lowercase().contains("application/cbor");
        let body = if raw.is_empty() || !cbor {
            Value::Null
        } else {
            from_slice(raw).expect("CBOR body")
        };
        Reply { status, head, body }
    }

    async fn login(&self, user: &str, password: &str, method: Option<&str>) -> Reply {
        let mut m = BTreeMap::from([
            ("user".to_owned(), Value::from(user)),
            ("password".to_owned(), Value::from(password)),
        ]);
        if let Some(x) = method {
            m.insert("method".into(), Value::from(x));
        }
        self.call("POST", "/api/login", None, Some(Value::Map(m)))
            .await
    }

    async fn admin(&self) -> String {
        let r = self.login("root", PASSWORDS.admin.as_str(), None).await;
        assert_eq!(r.status, 200, "{:?}", r.body);
        text(&r.body, "session")
    }

    async fn ok(&self, method: &str, path: &str, token: &str, body: Value) {
        let r = self.call(method, path, Some(token), Some(body)).await;
        assert_eq!(r.status, 200, "{method} {path}: {:?}", r.body);
    }

    fn audited(&self, f: impl Fn(&AuditEvent) -> bool) -> bool {
        self.audit.lock().unwrap().iter().any(f)
    }
}

// ---------- the mock directory ----------

mod ber {
    #[derive(Debug, Clone)]
    pub struct Tlv {
        pub tag: u8,
        pub val: Vec<u8>,
    }

    impl Tlv {
        pub fn kids(&self) -> Vec<Tlv> {
            let mut out = Vec::new();
            let mut rest = &self.val[..];
            while let Some((t, used)) = parse(rest) {
                out.push(t);
                rest = &rest[used..];
            }
            out
        }

        pub fn text(&self) -> String {
            String::from_utf8_lossy(&self.val).into_owned()
        }

        pub fn int(&self) -> i64 {
            self.val.iter().fold(0, |n, b| (n << 8) | i64::from(*b))
        }
    }

    /// One element at the start of `b` and its whole length, when all of it is there.
    pub fn parse(b: &[u8]) -> Option<(Tlv, usize)> {
        let tag = *b.first()?;
        let l0 = *b.get(1)?;
        let (len, head) = if l0 < 0x80 {
            (usize::from(l0), 2)
        } else {
            let n = usize::from(l0 & 0x7f);
            let mut len = 0usize;
            for i in 0..n {
                len = (len << 8) | usize::from(*b.get(2 + i)?);
            }
            (len, 2 + n)
        };
        let val = b.get(head..head + len)?.to_vec();
        Some((Tlv { tag, val }, head + len))
    }

    pub fn tlv(tag: u8, val: &[u8]) -> Vec<u8> {
        let mut out = vec![tag];
        if val.len() < 0x80 {
            out.push(val.len() as u8);
        } else {
            let bytes = val.len().to_be_bytes();
            let skip = bytes.iter().take_while(|b| **b == 0).count();
            out.push(0x80 | (bytes.len() - skip) as u8);
            out.extend_from_slice(&bytes[skip..]);
        }
        out.extend_from_slice(val);
        out
    }

    pub fn seq(tag: u8, parts: &[Vec<u8>]) -> Vec<u8> {
        tlv(tag, &parts.concat())
    }
}

const IN_CHAIN: &str = "1.2.840.113556.1.4.1941";
const SVC_DN: &str = "cn=svc,dc=corp,dc=example";
const USERS: &str = "ou=people,dc=corp,dc=example";

#[derive(Clone, Default)]
struct Entry {
    dn: String,
    attrs: Vec<(String, Vec<String>)>,
    /// A person's password.
    password: Option<String>,
}

impl Entry {
    fn values(&self, name: &str) -> Vec<String> {
        self.attrs
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case(name))
            .flat_map(|(_, v)| v.clone())
            .collect()
    }
}

#[derive(Default)]
struct Dir {
    entries: Vec<Entry>,
    /// `(dn, password was empty)` of every bind that reached the server.
    binds: Vec<(String, bool)>,
    /// The assertion values of every equality match searched.
    asserted: Vec<String>,
    /// As OpenLDAP: `LDAP_MATCHING_RULE_IN_CHAIN` matches nothing.
    no_chain: bool,
}

impl Dir {
    fn person(&mut self, uid: &str, password: &str, member_of: &[&str]) {
        self.entries.push(Entry {
            dn: format!("uid={uid},{USERS}"),
            attrs: vec![
                ("objectClass".into(), vec!["person".into()]),
                ("uid".into(), vec![uid.into()]),
                ("entryUUID".into(), vec![format!("uuid-{uid}")]),
                (
                    "memberOf".into(),
                    member_of.iter().map(|g| (*g).to_owned()).collect(),
                ),
            ],
            password: Some(password.into()),
        });
    }

    fn group(&mut self, cn: &str, members: &[&str]) -> String {
        let dn = format!("cn={cn},ou=groups,dc=corp,dc=example");
        self.entries.push(Entry {
            dn: dn.clone(),
            attrs: vec![
                ("objectClass".into(), vec!["groupOfNames".into()]),
                ("cn".into(), vec![cn.into()]),
                (
                    "member".into(),
                    members.iter().map(|m| (*m).to_owned()).collect(),
                ),
            ],
            password: None,
        });
        dn
    }

    /// Is `dn` a member of the group `g`, directly or through groups in it?
    fn in_chain(&self, g: &Entry, dn: &str, depth: usize) -> bool {
        depth < 8
            && g.values("member").iter().any(|m| {
                m.eq_ignore_ascii_case(dn)
                    || self
                        .entries
                        .iter()
                        .find(|e| e.dn.eq_ignore_ascii_case(m))
                        .is_some_and(|inner| self.in_chain(inner, dn, depth + 1))
            })
    }

    fn matches(&mut self, f: &ber::Tlv, e: &Entry) -> bool {
        match f.tag {
            0xA0 => f.kids().iter().all(|k| self.matches(k, e)),
            0xA1 => f.kids().iter().any(|k| self.matches(k, e)),
            0xA2 => f.kids().first().is_some_and(|k| !self.matches(k, e)),
            0xA3 => {
                let k = f.kids();
                let (attr, want) = (k[0].text(), k[1].text());
                self.asserted.push(want.clone());
                e.values(&attr)
                    .iter()
                    .any(|v| v.eq_ignore_ascii_case(&want))
            }
            0x87 => !e.values(&f.text()).is_empty(),
            0xA9 => {
                let k = f.kids();
                let part = |tag: u8| k.iter().find(|x| x.tag == tag).map(ber::Tlv::text);
                !self.no_chain
                    && part(0x81).as_deref() == Some(IN_CHAIN)
                    && part(0x82).as_deref() == Some("member")
                    && part(0x83).is_some_and(|dn| self.in_chain(e, &dn, 0))
            }
            _ => false,
        }
    }
}

fn ldap_result(tag: u8, rc: u8, text: &str) -> Vec<u8> {
    ber::seq(
        tag,
        &[
            ber::tlv(0x0A, &[rc]),
            ber::tlv(0x04, b""),
            ber::tlv(0x04, text.as_bytes()),
        ],
    )
}

fn ldap_message(id: i64, op: Vec<u8>) -> Vec<u8> {
    ber::seq(0x30, &[ber::tlv(0x02, &[id as u8]), op])
}

async fn ldap_conn(mut s: TcpStream, dir: Arc<Mutex<Dir>>) {
    let mut buf = Vec::new();
    let mut bound = false;
    loop {
        let msg = loop {
            if let Some((t, used)) = ber::parse(&buf) {
                buf.drain(..used);
                break t;
            }
            let mut chunk = [0u8; 4096];
            match s.read(&mut chunk).await {
                Ok(0) | Err(_) => return,
                Ok(n) => buf.extend_from_slice(&chunk[..n]),
            }
        };
        let parts = msg.kids();
        let (id, op) = (parts[0].int(), &parts[1]);
        let mut out = Vec::new();
        match op.tag {
            // bind
            0x60 => {
                let k = op.kids();
                let (dn, pw) = (k[1].text(), k[2].text());
                let mut d = dir.lock().unwrap();
                d.binds.push((dn.clone(), pw.is_empty()));
                let ok = (dn == SVC_DN && pw == PASSWORDS.service.as_str())
                    || (!pw.is_empty()
                        && d.entries.iter().any(|e| {
                            e.dn.eq_ignore_ascii_case(&dn) && e.password.as_deref() == Some(&pw)
                        }));
                bound = ok && dn == SVC_DN;
                let rc = if ok { 0 } else { 49 };
                out = ldap_message(id, ldap_result(0x61, rc, ""));
            }
            // search: only for the service account
            0x63 => {
                let k = op.kids();
                let base = k[0].text().to_lowercase();
                let filter = &k[6];
                let mut d = dir.lock().unwrap();
                let all = d.entries.clone();
                for e in all
                    .iter()
                    .filter(|e| bound && e.dn.to_lowercase().ends_with(&base))
                {
                    if !d.matches(filter, e) {
                        continue;
                    }
                    let attrs: Vec<Vec<u8>> = e
                        .attrs
                        .iter()
                        .map(|(name, vals)| {
                            let vals: Vec<Vec<u8>> =
                                vals.iter().map(|v| ber::tlv(0x04, v.as_bytes())).collect();
                            ber::seq(
                                0x30,
                                &[ber::tlv(0x04, name.as_bytes()), ber::seq(0x31, &vals)],
                            )
                        })
                        .collect();
                    let entry = ber::seq(
                        0x64,
                        &[ber::tlv(0x04, e.dn.as_bytes()), ber::seq(0x30, &attrs)],
                    );
                    out.extend(ldap_message(id, entry));
                }
                let rc = if bound { 0 } else { 50 };
                out.extend(ldap_message(id, ldap_result(0x65, rc, "")));
            }
            // unbind
            0x42 => return,
            _ => out = ldap_message(id, ldap_result(0x65, 2, "not spoken here")),
        }
        if s.write_all(&out).await.is_err() {
            return;
        }
    }
}

/// A directory on a loopback port; aborting the task takes the server down.
async fn directory(dir: Arc<Mutex<Dir>>) -> (u16, tokio::task::JoinHandle<()>) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    let task = tokio::spawn(async move {
        loop {
            let Ok((s, _)) = l.accept().await else { return };
            tokio::spawn(ldap_conn(s, dir.clone()));
        }
    });
    (port, task)
}

fn corp() -> (Arc<Mutex<Dir>>, String) {
    let mut d = Dir::default();
    let olena = format!("uid=olena.k,{USERS}");
    // olena is in the shift group, which is inside the operators group (nested)
    let shift = d.group("shift-a", &[&olena]);
    let operators = d.group("OT-Operators", &[&shift]);
    let admins = d.group("OT-Admins", &[&format!("uid=boss,{USERS}")]);
    d.person("olena.k", PASSWORDS.olena.as_str(), &[&shift]);
    d.person("boss", PASSWORDS.boss.as_str(), &[&admins]);
    d.person("guest", PASSWORDS.guest.as_str(), &[]);
    (Arc::new(Mutex::new(d)), operators)
}

fn ldap_method(port: u16, operators: &str) -> Value {
    map([
        ("id", Value::from("corp")),
        ("kind", Value::from("ldap")),
        ("label", Value::from("CORP")),
        ("urls", list(&[&format!("ldap://127.0.0.1:{port}")])),
        ("tls", Value::from("plain")),
        ("bind_dn", Value::from(SVC_DN)),
        ("secret", Value::from(PASSWORDS.service.as_str())),
        ("user_base", Value::from(USERS)),
        ("group_base", Value::from("ou=groups,dc=corp,dc=example")),
        ("nested", Value::Bool(true)),
        ("timeout_s", Value::UInt(2)),
        (
            "role_map",
            Value::Array(vec![
                map([
                    ("group", Value::from(operators)),
                    ("role", Value::from("operator")),
                ]),
                // by the first RDN value
                map([
                    ("group", Value::from("ot-admins")),
                    ("role", Value::from("admin")),
                ]),
            ]),
        ),
    ])
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ldap_signs_people_in_by_their_groups() {
    let mut env = Env::start("ldap").await;
    let (dir, operators) = corp();
    let (port, server) = directory(dir.clone()).await;
    let admin = env.admin().await;
    env.ok(
        "POST",
        "/api/sign-in/methods",
        &admin,
        ldap_method(port, &operators),
    )
    .await;

    // what a client is told before login: a button, the mode, no server address
    let info = env.call("GET", "/api/info", None, None).await.body;
    let Value::Array(rows) = get(&info, "sign_in") else {
        panic!()
    };
    assert_eq!(rows.len(), 1);
    assert_eq!(text(&rows[0], "icon"), "directory");
    assert_eq!(text(&rows[0], "label"), "CORP");
    assert!(!format!("{info:?}").contains("127.0.0.1:"), "{info:?}");
    // a method exists: local accounts are for administrators by default
    assert_eq!(text(&info, "local"), "admins_only");

    // the secret is never returned, only when it was set
    let listed = env
        .call("GET", "/api/sign-in/methods", Some(&admin), None)
        .await
        .body;
    assert!(!format!("{listed:?}").contains(PASSWORDS.service.as_str()));
    let Value::Array(ms) = get(&listed, "methods") else {
        panic!()
    };
    assert_eq!(get(&ms[0], "secret_set"), &Value::Bool(true));

    // nested groups: shift-a is inside OT-Operators
    let r = env.login("olena.k", PASSWORDS.olena.as_str(), None).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let session = text(&r.body, "session");
    let me = env.call("GET", "/api/me", Some(&session), None).await.body;
    assert_eq!(strs(&me, "roles"), ["operator"]);
    // where the roles come from: the method, the groups, no role by hand
    assert_eq!(text(&me, "source"), "corp");
    assert_eq!(text(&me, "source_label"), "CORP");
    assert_eq!(strs(&me, "group_roles"), ["operator"]);
    assert!(!strs(&me, "groups").is_empty());
    assert_eq!(get(&me, "by_hand"), &Value::Array(vec![]));
    // both forms of the name are one account
    let r = env
        .login(
            "olena.k@corp.example",
            PASSWORDS.olena.as_str(),
            Some("corp"),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(
        env.gw
            .list_users()
            .iter()
            .filter(|u| u.0 == "olena.k")
            .count(),
        1
    );

    // a wrong password and an unknown name answer the same
    let wrong = env.login("olena.k", PASSWORDS.wrong.as_str(), None).await;
    let unknown = env.login("nobody", PASSWORDS.wrong.as_str(), None).await;
    assert_eq!((wrong.status, wrong.code()), (401, String::new()));
    assert_eq!((unknown.status, unknown.code()), (401, String::new()));

    // the empty password never reaches the directory (an unauthenticated bind would pass)
    let r = env
        .login("olena.k", String::new().as_str(), Some("corp"))
        .await;
    assert_ne!(r.status, 200);
    assert!(dir.lock().unwrap().binds.iter().all(|(_, empty)| !empty));

    // a name that is a filter stays a value (RFC 4515): nobody is found
    let r = env
        .login("*)(uid=*", PASSWORDS.olena.as_str(), Some("corp"))
        .await;
    assert_eq!(r.status, 401);
    assert!(
        dir.lock().unwrap().asserted.iter().any(|v| v == "*)(uid=*"),
        "the name reached the server as one assertion value"
    );
    let r = env
        .login("olena.k)(|(uid=*", PASSWORDS.olena.as_str(), Some("corp"))
        .await;
    assert_eq!(r.status, 401);

    // a company account has no password here: `local` never signs it in
    let r = env
        .login("olena.k", PASSWORDS.olena.as_str(), Some("local"))
        .await;
    assert_eq!(r.status, 401);
    // and its roles are not edited as a local user's
    let r = env
        .call(
            "POST",
            "/api/users/olena.k/roles",
            Some(&admin),
            Some(map([("roles", list(&["admin"]))])),
        )
        .await;
    assert_eq!(r.status, 400, "{:?}", r.body);

    // the test of the method: every step with its time, the person and their roles
    let t = env
        .call(
            "POST",
            "/api/sign-in/methods/corp/test",
            Some(&admin),
            Some(map([("user", Value::from("boss"))])),
        )
        .await;
    assert_eq!(t.status, 200, "{:?}", t.body);
    let Value::Array(steps) = get(&t.body, "steps") else {
        panic!()
    };
    assert!(
        steps.iter().all(|s| text(s, "state") != "failed"),
        "{steps:?}"
    );
    assert_eq!(strs(get(&t.body, "found"), "roles"), ["admin"]);

    // the server down: nothing was checked, and the answer says so
    server.abort();
    let _ = server.await;
    let r = env.login("olena.k", PASSWORDS.olena.as_str(), None).await;
    assert_eq!(
        (r.status, r.code().as_str()),
        (503, "directory_unreachable"),
        "{:?}",
        r.body
    );
    assert_eq!(text(&r.body, "label"), "CORP");
    assert!(matches!(&r.body, Value::Map(fields) if !fields.contains_key("hosts")));
    // the open session stays: LDAP has no re-check
    let me = env.call("GET", "/api/me", Some(&session), None).await;
    assert_eq!(me.status, 200);
    // a local administrator still gets in
    assert_eq!(
        env.login("root", PASSWORDS.admin.as_str(), None)
            .await
            .status,
        200
    );
    assert!(env.audited(|e| matches!(e, AuditEvent::SignInChanged { change: "add", .. })));
    env.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn local_modes_keep_local_accounts_out() {
    let mut env = Env::start("local-modes").await;
    let (dir, operators) = corp();
    let (port, _server) = directory(dir).await;
    let admin = env.admin().await;
    env.gw
        .add_user("ops", PASSWORDS.ops.as_str(), vec!["operator".into()])
        .unwrap();
    assert_eq!(
        env.login("ops", PASSWORDS.ops.as_str(), None).await.status,
        200
    );

    // off without a directory would lock everyone out with the internet
    let off = map([("mode", Value::from("off"))]);
    let r = env
        .call("PUT", "/api/sign-in/local", Some(&admin), Some(off.clone()))
        .await;
    assert_eq!(r.status, 400, "{:?}", r.body);

    env.ok(
        "POST",
        "/api/sign-in/methods",
        &admin,
        ldap_method(port, &operators),
    )
    .await;
    let ops_session = {
        // the mode by rule is admins_only now; an explicit `on` lets the operator in
        env.ok(
            "PUT",
            "/api/sign-in/local",
            &admin,
            map([("mode", Value::from("on"))]),
        )
        .await;
        let r = env.login("ops", PASSWORDS.ops.as_str(), None).await;
        assert_eq!(r.status, 200);
        text(&r.body, "session")
    };
    env.ok(
        "PUT",
        "/api/sign-in/local",
        &admin,
        map([("mode", Value::from("admins_only"))]),
    )
    .await;
    // the right password, and the answer says why; a wrong one says nothing
    let r = env.login("ops", PASSWORDS.ops.as_str(), None).await;
    assert_eq!((r.status, r.code().as_str()), (403, "local_not_allowed"));
    let r = env.login("ops", PASSWORDS.wrong.as_str(), None).await;
    assert_eq!((r.status, r.code()), (401, String::new()));
    // the session made before the mode ends with it
    let r = env.call("GET", "/api/me", Some(&ops_session), None).await;
    assert_eq!(r.status, 401);
    // the administrator stays
    assert_eq!(
        env.call("GET", "/api/me", Some(&admin), None).await.status,
        200
    );

    // off: with an LDAP method that reaches an administrator role
    env.ok("PUT", "/api/sign-in/local", &admin, off).await;
    assert_eq!(
        env.login("root", PASSWORDS.admin.as_str(), None)
            .await
            .code(),
        "local_not_allowed"
    );
    assert_eq!(
        env.call("GET", "/api/me", Some(&admin), None).await.status,
        401
    );
    let boss = env.login("boss", PASSWORDS.boss.as_str(), None).await;
    assert_eq!(boss.status, 200, "{:?}", boss.body);
    let boss = text(&boss.body, "session");
    // the method that carries `off` cannot be removed under it
    let r = env
        .call("DELETE", "/api/sign-in/methods/corp", Some(&boss), None)
        .await;
    assert_eq!(r.status, 400, "{:?}", r.body);
    env.ok(
        "PUT",
        "/api/sign-in/local",
        &boss,
        map([("mode", Value::from("on"))]),
    )
    .await;
    assert_eq!(
        env.login("root", PASSWORDS.admin.as_str(), None)
            .await
            .status,
        200
    );
    env.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_person_without_a_role_can_only_ask() {
    let mut env = Env::start("no-role").await;
    let (dir, operators) = corp();
    let (port, _server) = directory(dir).await;
    let admin = env.admin().await;
    env.ok(
        "POST",
        "/api/sign-in/methods",
        &admin,
        ldap_method(port, &operators),
    )
    .await;

    let r = env.login("guest", PASSWORDS.guest.as_str(), None).await;
    assert_eq!(
        (r.status, r.code().as_str()),
        (200, "no_role"),
        "{:?}",
        r.body
    );
    let guest = text(&r.body, "session");
    // it can look at itself and ask; nothing else
    assert_eq!(
        env.call("GET", "/api/me", Some(&guest), None).await.status,
        200
    );
    let r = env.call("GET", "/api/devices", Some(&guest), None).await;
    assert_eq!((r.status, r.code().as_str()), (403, "no_role"));
    let r = env.call("GET", "/api/users", Some(&guest), None).await;
    assert_eq!(r.status, 403);
    let r = env.call("POST", "/api/ws-ticket", Some(&guest), None).await;
    assert_ne!(r.status, 200, "no socket for a session without a role");

    let long = "x".repeat(501);
    let r = env
        .call(
            "POST",
            "/api/access-request",
            Some(&guest),
            Some(map([("message", Value::from(long.as_str()))])),
        )
        .await;
    assert_eq!(r.status, 400);
    let ask = map([("message", Value::from("night shift, line 2"))]);
    let r = env
        .call(
            "POST",
            "/api/access-request",
            Some(&guest),
            Some(ask.clone()),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let id = text(&r.body, "id");
    // one at a time
    let r = env
        .call("POST", "/api/access-request", Some(&guest), Some(ask))
        .await;
    assert_eq!((r.status, r.code().as_str()), (409, "already_asked"));
    // someone with a role has nothing to ask
    let r = env
        .call(
            "POST",
            "/api/access-request",
            Some(&admin),
            Some(map([("message", Value::from("hi"))])),
        )
        .await;
    assert_eq!(r.status, 400);

    let rows = env
        .call("GET", "/api/access-requests", Some(&admin), None)
        .await
        .body;
    let Value::Array(rows) = rows else { panic!() };
    assert_eq!(text(&rows[0], "user"), "guest");
    assert_eq!(text(&rows[0], "state"), "open");
    assert_eq!(text(&rows[0], "source"), "corp");
    // not for the person themselves
    assert_eq!(
        env.call("GET", "/api/access-requests", Some(&guest), None)
            .await
            .status,
        403
    );

    // the waiting screen holds a call; the admin's answer wakes it
    let waiting = {
        let (addr, guest) = (env.addr, guest.clone());
        tokio::spawn(async move {
            let req = format!(
                "GET /api/access-request?wait=20&have=open HTTP/1.1\r\nHost: gw\r\nConnection: close\r\nAuthorization: Bearer {guest}\r\n\r\n"
            );
            let mut s = TcpStream::connect(addr).await.unwrap();
            s.write_all(req.as_bytes()).await.unwrap();
            let mut resp = Vec::new();
            s.read_to_end(&mut resp).await.unwrap();
            let split = resp.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
            from_slice::<Value>(&resp[split + 4..]).unwrap()
        })
    };
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!waiting.is_finished(), "held while the request is open");
    let until = wyrm_core::clock::now_s() + 3600;
    env.ok(
        "POST",
        &format!("/api/access-requests/{id}/give"),
        &admin,
        map([
            ("role", Value::from("viewer")),
            ("until", Value::UInt(until)),
        ]),
    )
    .await;
    let told = tokio::time::timeout(Duration::from_secs(5), waiting)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(text(&told, "state"), "given");
    assert_eq!(strs(&told, "roles"), ["viewer"]);
    // the same session is in, without signing in again
    let me = env.call("GET", "/api/me", Some(&guest), None).await;
    assert_eq!(strs(&me.body, "roles"), ["viewer"]);
    assert_eq!(
        env.call("GET", "/api/devices", Some(&guest), None)
            .await
            .status,
        200
    );

    let detail = env
        .call("GET", "/api/users/guest", Some(&admin), None)
        .await
        .body;
    assert_eq!(text(&detail, "source"), "corp");
    let Value::Array(hand) = get(&detail, "by_hand") else {
        panic!()
    };
    assert_eq!(text(&hand[0], "role"), "viewer");
    assert_eq!(get(&hand[0], "until"), &Value::UInt(until));

    // the role by hand reaches its end: the session ends with it
    env.gw.recheck_company_after(7200).await;
    assert_eq!(
        env.call("GET", "/api/me", Some(&guest), None).await.status,
        401
    );

    assert!(env.audited(|e| matches!(e, AuditEvent::AccessRequested { user } if user == "guest")));
    assert!(env.audited(
        |e| matches!(e, AuditEvent::AccessGiven { user, role, .. } if user == "guest" && role == "viewer")
    ));
    assert!(env.audited(|e| matches!(
        e,
        AuditEvent::SessionsEnded {
            why: "hand_role_ended",
            ..
        }
    )));

    // a declined request: the screen is told, the session stays without a role
    let r = env.login("guest", PASSWORDS.guest.as_str(), None).await;
    let guest = text(&r.body, "session");
    let r = env
        .call(
            "POST",
            "/api/access-request",
            Some(&guest),
            Some(map([("message", Value::from("again"))])),
        )
        .await;
    let id = text(&r.body, "id");
    let r = env
        .call(
            "POST",
            &format!("/api/access-requests/{id}/decline"),
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(r.status, 200);
    let mine = env
        .call("GET", "/api/access-request", Some(&guest), None)
        .await
        .body;
    assert_eq!(text(&mine, "state"), "declined");
    assert!(env.audited(|e| matches!(e, AuditEvent::AccessDeclined { .. })));

    // disabled here keeps them out whatever the directory says, and says so only after
    // the password was right
    env.gw.set_disabled("guest", true).unwrap();
    let r = env.login("guest", PASSWORDS.guest.as_str(), None).await;
    assert_eq!((r.status, r.code().as_str()), (403, "account_disabled"));
    assert_eq!(
        env.login("guest", PASSWORDS.wrong.as_str(), None)
            .await
            .code(),
        ""
    );

    // a local account of the same name as a directory person: refused, with the name
    env.gw
        .add_user("boss", PASSWORDS.local_boss.as_str(), vec!["viewer".into()])
        .unwrap();
    let r = env
        .login("boss", PASSWORDS.boss.as_str(), Some("corp"))
        .await;
    assert_eq!(
        (r.status, r.code().as_str()),
        (409, "name_clash"),
        "{:?}",
        r.body
    );
    env.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_standby_takes_company_sign_in() {
    let mut env = Env::start("standby-a").await;
    let (dir, operators) = corp();
    let (port, _server) = directory(dir).await;
    let admin = env.admin().await;
    env.ok(
        "POST",
        "/api/sign-in/methods",
        &admin,
        ldap_method(port, &operators),
    )
    .await;
    let r = env.login("olena.k", PASSWORDS.olena.as_str(), None).await;
    assert_eq!(r.status, 200);
    env.stop();

    // the standby follows the users store (WAL records) and holds the same state key
    let copy = temp_dir("standby-b");
    copy_dir(&env.dir, &copy);
    let mut standby = Env::start_in(copy).await;
    let info = standby.call("GET", "/api/info", None, None).await.body;
    let Value::Array(rows) = get(&info, "sign_in") else {
        panic!()
    };
    assert_eq!(rows.len(), 1, "the methods are replicated");
    // the sealed service password opens with the same key: a sign-in goes through
    let r = standby
        .login("olena.k", PASSWORDS.olena.as_str(), None)
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let me = standby
        .call("GET", "/api/me", Some(&text(&r.body, "session")), None)
        .await;
    assert_eq!(strs(&me.body, "roles"), ["operator"]);
    standby.stop();

    // another state key: the secret does not open, and nothing is checked
    let other = temp_dir("standby-c");
    copy_dir(&env.dir, &other);
    let cfg = GatewayConfig::new(SITE, other, "127.0.0.1:0".parse().unwrap());
    assert!(
        Gateway::open(cfg, b"another key").is_err(),
        "the WAL chain is keyed"
    );
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dst = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &dst);
        } else {
            std::fs::copy(e.path(), dst).unwrap();
        }
    }
}

// ---------- the mock IdP ----------

struct IdpKey {
    kid: String,
    pkcs8: Vec<u8>,
    jwk: serde_json::Value,
}

fn idp_key(kid: &str) -> IdpKey {
    use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};
    let rng = wyrm_core::rand::secure_random();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).unwrap();
    let pair =
        EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8.as_ref(), &rng).unwrap();
    let p = pair.public_key().as_ref();
    IdpKey {
        kid: kid.into(),
        jwk: serde_json::json!({
            "kty": "EC", "crv": "P-256", "use": "sig", "alg": "ES256", "kid": kid,
            "x": URL_SAFE_NO_PAD.encode(&p[1..33]),
            "y": URL_SAFE_NO_PAD.encode(&p[33..65]),
        }),
        pkcs8: pkcs8.as_ref().to_vec(),
    }
}

fn sign(key: &IdpKey, claims: &serde_json::Value) -> String {
    use ring::signature::{EcdsaKeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};
    let rng = wyrm_core::rand::secure_random();
    let pair =
        EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &key.pkcs8, &rng).unwrap();
    let header = serde_json::json!({ "alg": "ES256", "kid": key.kid });
    let signed = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(header.to_string()),
        URL_SAFE_NO_PAD.encode(claims.to_string())
    );
    let sig = pair.sign(&rng, signed.as_bytes()).unwrap();
    format!("{signed}.{}", URL_SAFE_NO_PAD.encode(sig.as_ref()))
}

const CLIENT_ID: &str = "wyrm-plant";
const CLIENT_SECRET: &str = "idp client secret";

struct Idp {
    issuer: String,
    key: IdpKey,
    /// code → (PKCE challenge, nonce, redirect URI) of its authorize request.
    codes: HashMap<String, (String, String, String)>,
    sub: String,
    name: String,
    groups: Vec<String>,
    refuse_refresh: bool,
    /// Sign the next ID token with this nonce instead of the request's (a replay).
    force_nonce: Option<String>,
    refreshes: u32,
    key_reads: u32,
}

type Shared = Arc<Mutex<Idp>>;

fn id_token(idp: &Idp, nonce: Option<&str>) -> String {
    let now = wyrm_core::clock::now_s();
    let mut claims = serde_json::json!({
        "iss": idp.issuer, "aud": CLIENT_ID, "sub": idp.sub,
        "exp": now + 300, "iat": now, "auth_time": now,
        "preferred_username": idp.name, "groups": idp.groups,
    });
    if let Some(n) = nonce {
        claims["nonce"] = serde_json::Value::from(n);
    }
    sign(&idp.key, &claims)
}

fn json(status: axum::http::StatusCode, v: serde_json::Value) -> axum::response::Response {
    use axum::response::IntoResponse;
    (
        status,
        [(axum::http::header::CONTENT_TYPE, "application/json")],
        v.to_string(),
    )
        .into_response()
}

async fn idp_token(
    axum::extract::State(idp): axum::extract::State<Shared>,
    headers: axum::http::HeaderMap,
    axum::extract::Form(f): axum::extract::Form<HashMap<String, String>>,
) -> axum::response::Response {
    use axum::http::StatusCode;
    let refuse = |e: &str| json(StatusCode::BAD_REQUEST, serde_json::json!({ "error": e }));
    // a confidential client: the secret by basic auth, both parts form-encoded
    // (RFC 6749 §2.3.1)
    let sent = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Basic "))
        .and_then(|v| base64::engine::general_purpose::STANDARD.decode(v).ok())
        .map(|v| percent_decode(&String::from_utf8_lossy(&v)));
    if sent.as_deref() != Some(&format!("{CLIENT_ID}:{CLIENT_SECRET}")) {
        return json(
            StatusCode::UNAUTHORIZED,
            serde_json::json!({ "error": "invalid_client" }),
        );
    }
    let mut idp = idp.lock().unwrap();
    let field = |k: &str| f.get(k).cloned().unwrap_or_default();
    match field("grant_type").as_str() {
        "authorization_code" => {
            // single use
            let Some((challenge, nonce, redirect)) = idp.codes.remove(&field("code")) else {
                return refuse("invalid_grant");
            };
            let verifier = field("code_verifier");
            if URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes())) != challenge
                || field("redirect_uri") != redirect
            {
                return refuse("invalid_grant");
            }
            let nonce = idp.force_nonce.take().unwrap_or(nonce);
            let token = id_token(&idp, Some(&nonce));
            json(
                StatusCode::OK,
                serde_json::json!({
                    "access_token": "at", "token_type": "Bearer",
                    "id_token": token, "refresh_token": "rt-1",
                }),
            )
        }
        "refresh_token" => {
            idp.refreshes += 1;
            if idp.refuse_refresh || !field("refresh_token").starts_with("rt-") {
                return refuse("invalid_grant");
            }
            let token = id_token(&idp, None);
            json(
                StatusCode::OK,
                serde_json::json!({
                    "access_token": "at", "token_type": "Bearer", "id_token": token,
                    "refresh_token": format!("rt-{}", idp.refreshes + 1),
                }),
            )
        }
        _ => refuse("unsupported_grant_type"),
    }
}

async fn idp() -> (Shared, tokio::task::JoinHandle<()>) {
    use axum::extract::State;
    use axum::routing::{get, post};
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let issuer = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
    let shared: Shared = Arc::new(Mutex::new(Idp {
        issuer: issuer.clone(),
        key: idp_key("k1"),
        codes: HashMap::new(),
        sub: "sub-olena".into(),
        name: "Olena.K@corp.example".into(),
        groups: vec!["ot-operators".into()],
        refuse_refresh: false,
        force_nonce: None,
        refreshes: 0,
        key_reads: 0,
    }));
    let app = axum::Router::new()
        .route(
            "/.well-known/openid-configuration",
            get(|State(idp): State<Shared>| async move {
                let i = idp.lock().unwrap().issuer.clone();
                json(
                    axum::http::StatusCode::OK,
                    serde_json::json!({
                        "issuer": i,
                        "authorization_endpoint": format!("{i}/authorize"),
                        "token_endpoint": format!("{i}/token"),
                        "jwks_uri": format!("{i}/keys"),
                    }),
                )
            }),
        )
        .route(
            "/keys",
            get(|State(idp): State<Shared>| async move {
                let mut idp = idp.lock().unwrap();
                idp.key_reads += 1;
                json(
                    axum::http::StatusCode::OK,
                    serde_json::json!({ "keys": [idp.key.jwk] }),
                )
            }),
        )
        .route("/token", post(idp_token))
        .with_state(shared.clone());
    let task = tokio::spawn(async move {
        axum::serve(l, app).await.unwrap();
    });
    (shared, task)
}

fn query(url: &str) -> HashMap<String, String> {
    let q = url.split_once('?').map_or("", |(_, q)| q);
    q.split('&')
        .filter_map(|p| p.split_once('='))
        .map(|(k, v)| (k.to_owned(), percent_decode(v)))
        .collect()
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                let hex = std::str::from_utf8(&b[i + 1..i + 3]).unwrap();
                out.push(u8::from_str_radix(hex, 16).unwrap());
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap()
}

fn s256(v: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(v.as_bytes()))
}

fn oidc_method(issuer: &str) -> Value {
    map([
        ("id", Value::from("entra")),
        ("kind", Value::from("oidc")),
        ("label", Value::from("Microsoft")),
        ("issuer", Value::from(issuer)),
        ("client_id", Value::from(CLIENT_ID)),
        ("secret", Value::from(CLIENT_SECRET)),
        ("recheck_h", Value::UInt(1)),
        (
            "role_map",
            Value::Array(vec![map([
                ("group", Value::from("ot-operators")),
                ("role", Value::from("operator")),
            ])]),
        ),
    ])
}

const RETURN: &str = "http://127.0.0.1:47123/sso";

/// What Studio and the browser do: start, the IdP's code, the callback, the redirect.
/// The attempt, the one-time code and the answer of the callback.
async fn browser(env: &Env, idp: &Shared, verifier: &str) -> (String, Option<String>, Reply) {
    let r = env
        .call(
            "POST",
            "/api/sso/entra/start",
            None,
            Some(map([
                ("client", Value::from("studio")),
                ("return", Value::from(RETURN)),
                ("challenge", Value::from(s256(verifier).as_str())),
            ])),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let (url, attempt) = (text(&r.body, "url"), text(&r.body, "attempt"));
    let q = query(&url);
    assert_eq!(q["response_type"], "code");
    assert_eq!(q["client_id"], CLIENT_ID);
    assert_eq!(q["code_challenge_method"], "S256");
    assert!(
        q["redirect_uri"].ends_with("/api/sso/entra/callback"),
        "{q:?}"
    );
    assert!(q["scope"].split(' ').any(|s| s == "openid"));
    // the IdP signs the person in and returns a code
    let code = format!("code-{}", q["state"]);
    idp.lock().unwrap().codes.insert(
        code.clone(),
        (
            q["code_challenge"].clone(),
            q["nonce"].clone(),
            q["redirect_uri"].clone(),
        ),
    );
    let back = env
        .call(
            "GET",
            &format!("/api/sso/entra/callback?state={}&code={code}", q["state"]),
            None,
            None,
        )
        .await;
    let one_time = back.header("location").map(|l| {
        assert!(l.starts_with(&format!("{RETURN}?")), "{l}");
        let q = query(&l);
        assert_eq!(q["attempt"], attempt);
        q["code"].clone()
    });
    (attempt, one_time, back)
}

async fn exchange(env: &Env, attempt: &str, code: &str, verifier: &str) -> Reply {
    env.call(
        "POST",
        "/api/sso/exchange",
        None,
        Some(map([
            ("attempt", Value::from(attempt)),
            ("code", Value::from(code)),
            ("verifier", Value::from(verifier)),
        ])),
    )
    .await
}

const VERIFIER: &str = "studio-verifier-0123456789-0123456789-0123456789";

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn oidc_signs_in_through_the_browser() {
    let mut env = Env::start("oidc").await;
    let (idp, server) = idp().await;
    let issuer = idp.lock().unwrap().issuer.clone();
    let admin = env.admin().await;
    env.ok("POST", "/api/sign-in/methods", &admin, oidc_method(&issuer))
        .await;

    // before login: the button, never the issuer or the client id
    let info = env.call("GET", "/api/info", None, None).await.body;
    let shown = format!("{info:?}");
    assert!(
        !shown.contains(&issuer) && !shown.contains(CLIENT_ID),
        "{shown}"
    );
    // the admin sees the redirect URI to register, never the secret
    let listed = env
        .call("GET", "/api/sign-in/methods", Some(&admin), None)
        .await
        .body;
    assert!(!format!("{listed:?}").contains(CLIENT_SECRET));
    let Value::Array(ms) = get(&listed, "methods") else {
        panic!()
    };
    assert!(text(&ms[0], "redirect_uri").ends_with("/api/sso/entra/callback"));

    // only the two return forms of a native client (open redirect)
    for bad in [
        "https://evil.example/sso",
        "http://127.0.0.1:47123/other",
        "http://localhost:47123/sso",
        "http://127.0.0.1:47123/sso?x=1",
        "http://127.0.0.1@evil.example:47123/sso",
        "wyrm-studio://sso/x",
    ] {
        let r = env
            .call(
                "POST",
                "/api/sso/entra/start",
                None,
                Some(map([
                    ("return", Value::from(bad)),
                    ("challenge", Value::from(s256(VERIFIER).as_str())),
                ])),
            )
            .await;
        assert_eq!(r.status, 400, "{bad}");
    }

    // the whole flow
    let (attempt, code, back) = browser(&env, &idp, VERIFIER).await;
    assert_eq!(back.status, 303, "{}", back.head);
    let code = code.unwrap();
    // another client's verifier does not redeem the code, and the try spends nothing
    // it could use: the code is bound to Studio's PKCE verifier
    let r = exchange(
        &env,
        &attempt,
        &code,
        "another-verifier-0123456789-0123456789-01234567",
    )
    .await;
    assert_eq!(r.status, 401, "{:?}", r.body);
    let r = exchange(&env, &attempt, &code, VERIFIER).await;
    assert_eq!(
        r.status, 401,
        "a failed exchange ends the attempt: {:?}",
        r.body
    );

    let (attempt, code, _) = browser(&env, &idp, VERIFIER).await;
    let code = code.unwrap();
    let r = exchange(&env, &attempt, &code, VERIFIER).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let session = text(&r.body, "session");
    let me = env.call("GET", "/api/me", Some(&session), None).await.body;
    assert_eq!(text(&me, "sub"), "olena.k");
    assert_eq!(strs(&me, "roles"), ["operator"]);
    assert_eq!(text(&me, "source"), "entra");
    assert_eq!(strs(&me, "groups"), ["ot-operators"]);
    // the one-time code is single use
    let r = exchange(&env, &attempt, &code, VERIFIER).await;
    assert_eq!(r.status, 401);
    // and the IdP's code never left the gateway: the state is single use too
    let again = env
        .call(
            "GET",
            "/api/sso/entra/callback?state=unknown&code=x",
            None,
            None,
        )
        .await;
    assert_eq!(again.status, 400);
    assert!(again.header("location").is_none());

    // an ID token with another sign-in's nonce is refused (replay)
    idp.lock().unwrap().force_nonce = Some("nonce-of-another-sign-in".into());
    let (attempt, code, _) = browser(&env, &idp, VERIFIER).await;
    let r = exchange(&env, &attempt, &code.unwrap(), VERIFIER).await;
    assert_eq!(
        (r.status, r.code().as_str()),
        (403, "sso_refused"),
        "{:?}",
        r.body
    );

    // an answer that names another issuer is refused (mix-up, RFC 9207)
    let r = env
        .call(
            "POST",
            "/api/sso/entra/start",
            None,
            Some(map([
                ("return", Value::from(RETURN)),
                ("challenge", Value::from(s256(VERIFIER).as_str())),
            ])),
        )
        .await;
    let (url, attempt) = (text(&r.body, "url"), text(&r.body, "attempt"));
    let state = query(&url)["state"].clone();
    let back = env
        .call(
            "GET",
            &format!("/api/sso/entra/callback?state={state}&code=c&iss=https%3A%2F%2Fevil.example"),
            None,
            None,
        )
        .await;
    let code = query(&back.header("location").unwrap())["code"].clone();
    let r = exchange(&env, &attempt, &code, VERIFIER).await;
    assert_eq!(r.code(), "sso_refused", "{:?}", r.body);

    // the person closed the IdP's page
    let r = env
        .call(
            "POST",
            "/api/sso/entra/start",
            None,
            Some(map([
                ("return", Value::from(RETURN)),
                ("challenge", Value::from(s256(VERIFIER).as_str())),
            ])),
        )
        .await;
    let (url, attempt) = (text(&r.body, "url"), text(&r.body, "attempt"));
    let state = query(&url)["state"].clone();
    let back = env
        .call(
            "GET",
            &format!("/api/sso/entra/callback?state={state}&error=access_denied"),
            None,
            None,
        )
        .await;
    let code = query(&back.header("location").unwrap())["code"].clone();
    let r = exchange(&env, &attempt, &code, VERIFIER).await;
    assert_eq!(r.code(), "sso_cancelled");

    // key rotation: a token under a key the gateway has not seen makes it read the keys
    let reads = {
        let mut i = idp.lock().unwrap();
        i.key = idp_key("k2");
        i.key_reads
    };
    let (attempt, code, _) = browser(&env, &idp, VERIFIER).await;
    let r = exchange(&env, &attempt, &code.unwrap(), VERIFIER).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(idp.lock().unwrap().key_reads, reads + 1);
    let session = text(&r.body, "session");

    // the re-check: the groups as now
    idp.lock().unwrap().groups = vec!["ot-operators".into(), "other".into()];
    env.gw.recheck_company_after(2 * 3600).await;
    assert_eq!(idp.lock().unwrap().refreshes, 1);
    assert_eq!(
        env.call("GET", "/api/me", Some(&session), None)
            .await
            .status,
        200
    );
    // the IdP refuses the refresh (the person left): the sessions end
    idp.lock().unwrap().refuse_refresh = true;
    env.gw.recheck_company_after(2 * 3600).await;
    assert_eq!(
        env.call("GET", "/api/me", Some(&session), None)
            .await
            .status,
        401
    );
    assert!(env.audited(
        |e| matches!(e, AuditEvent::SessionsEnded { user, why: "recheck_refused" } if user == "olena.k")
    ));

    // *Sign in as you to test*: the claims and the roles they give, no session
    let admin = env.admin().await;
    let r = env
        .call(
            "POST",
            "/api/sso/entra/start",
            Some(&admin),
            Some(map([
                ("return", Value::from(RETURN)),
                ("challenge", Value::from(s256(VERIFIER).as_str())),
                ("purpose", Value::from("test")),
            ])),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let (url, attempt) = (text(&r.body, "url"), text(&r.body, "attempt"));
    let q = query(&url);
    idp.lock().unwrap().codes.insert(
        "test-code".into(),
        (
            q["code_challenge"].clone(),
            q["nonce"].clone(),
            q["redirect_uri"].clone(),
        ),
    );
    let back = env
        .call(
            "GET",
            &format!(
                "/api/sso/entra/callback?state={}&code=test-code",
                q["state"]
            ),
            None,
            None,
        )
        .await;
    let code = query(&back.header("location").unwrap())["code"].clone();
    let r = exchange(&env, &attempt, &code, VERIFIER).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let t = get(&r.body, "test");
    assert_eq!(strs(t, "roles"), ["operator"]);
    assert_eq!(text(t, "subject"), "sub-olena");
    assert!(matches!(get(&r.body, "session"), Value::Null));
    // a test needs an administrator
    let r = env
        .call(
            "POST",
            "/api/sso/entra/start",
            None,
            Some(map([
                ("return", Value::from(RETURN)),
                ("challenge", Value::from(s256(VERIFIER).as_str())),
                ("purpose", Value::from("test")),
            ])),
        )
        .await;
    assert_eq!(r.status, 401);

    // the method's own test: discovery, keys, the secret
    let t = env
        .call(
            "POST",
            "/api/sign-in/methods/entra/test",
            Some(&admin),
            Some(map([])),
        )
        .await;
    assert_eq!(t.status, 200, "{:?}", t.body);
    let Value::Array(steps) = get(&t.body, "steps") else {
        panic!()
    };
    assert!(
        !steps.is_empty() && steps.iter().all(|s| text(s, "state") != "failed"),
        "{steps:?}"
    );

    // the IdP down: said as such, with nothing checked
    server.abort();
    let _ = server.await;
    env.ok(
        "PUT",
        "/api/sign-in/methods/entra",
        &admin,
        oidc_method(&issuer),
    )
    .await;
    let r = env
        .call(
            "POST",
            "/api/sso/entra/start",
            None,
            Some(map([
                ("return", Value::from(RETURN)),
                ("challenge", Value::from(s256(VERIFIER).as_str())),
            ])),
        )
        .await;
    assert_eq!(
        (r.status, r.code().as_str()),
        (503, "idp_unreachable"),
        "{:?}",
        r.body
    );
    assert!(matches!(&r.body, Value::Map(fields) if !fields.contains_key("host")));
    env.stop();
}

/// `v` (a method's body) with `k` set to `val`.
fn with(v: Value, k: &str, val: Value) -> Value {
    let Value::Map(mut m) = v else { panic!() };
    m.insert(k.to_owned(), val);
    Value::Map(m)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_method_turned_off_is_offered_to_nobody() {
    let mut env = Env::start("method-off").await;
    let (dir, operators) = corp();
    let (port, server) = directory(dir.clone()).await;
    let (idp, idp_server) = idp().await;
    let issuer = idp.lock().unwrap().issuer.clone();
    let admin = env.admin().await;
    let ldap = ldap_method(port, &operators);
    env.ok("POST", "/api/sign-in/methods", &admin, ldap.clone())
        .await;
    env.ok("POST", "/api/sign-in/methods", &admin, oidc_method(&issuer))
        .await;
    let r = env.login("olena.k", PASSWORDS.olena.as_str(), None).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let olena = text(&r.body, "session");
    let listed = env
        .call("GET", "/api/sign-in/methods", Some(&admin), None)
        .await
        .body;
    let Value::Array(ms) = get(&listed, "methods") else {
        panic!()
    };
    assert!(ms.iter().all(|m| get(m, "enabled") == &Value::Bool(true)));

    // a boss of the directory cannot turn off the method of their own session
    let r = env
        .login("boss", PASSWORDS.boss.as_str(), Some("corp"))
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let boss = text(&r.body, "session");
    let off = with(ldap.clone(), "enabled", Value::Bool(false));
    let r = env
        .call(
            "PUT",
            "/api/sign-in/methods/corp",
            Some(&boss),
            Some(off.clone()),
        )
        .await;
    assert!(
        format!("{:?}", r.body).contains("you signed in with CORP"),
        "{} {:?}",
        r.status,
        r.body
    );

    // off: kept, offered to nobody, its sessions ended
    env.ok("PUT", "/api/sign-in/methods/corp", &admin, off.clone())
        .await;
    let info = env.call("GET", "/api/info", None, None).await.body;
    let Value::Array(rows) = get(&info, "sign_in") else {
        panic!()
    };
    assert_eq!(
        rows.iter().map(|r| text(r, "id")).collect::<Vec<_>>(),
        ["entra"]
    );
    let me = env.call("GET", "/api/me", Some(&olena), None).await;
    assert_eq!(me.status, 401);
    assert!(env.audited(
        |e| matches!(e, AuditEvent::SessionsEnded { user, why: "method_off" } if user == "olena.k")
    ));
    assert!(env.audited(
        |e| matches!(e, AuditEvent::SignInChanged { method, change: "off", .. } if method == "corp")
    ));
    for m in [Some("corp"), None] {
        let r = env.login("olena.k", PASSWORDS.olena.as_str(), m).await;
        assert_eq!(r.status, 401, "{m:?}: {:?}", r.body);
    }
    // the administrator still tests it, to turn it on when it works
    let r = env
        .call(
            "POST",
            "/api/sign-in/methods/corp/test",
            Some(&admin),
            Some(map([
                ("user", Value::from("olena.k")),
                ("password", Value::from(PASSWORDS.olena.as_str())),
            ])),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert!(format!("{:?}", r.body).contains("operator"), "{:?}", r.body);

    // an edit without `enabled` keeps it off
    let relabelled = with(ldap.clone(), "label", Value::from("CORP AD"));
    env.ok("PUT", "/api/sign-in/methods/corp", &admin, relabelled)
        .await;
    let info = env.call("GET", "/api/info", None, None).await.body;
    assert!(!format!("{info:?}").contains("CORP AD"), "{info:?}");

    // every method off: local accounts follow the rule of a gateway with none
    let oidc_off = with(oidc_method(&issuer), "enabled", Value::Bool(false));
    env.ok("PUT", "/api/sign-in/methods/entra", &admin, oidc_off)
        .await;
    let info = env.call("GET", "/api/info", None, None).await.body;
    assert_eq!(get(&info, "sign_in"), &Value::Array(vec![]));
    assert_eq!(text(&info, "local"), "on");
    let start = |purpose: Option<&str>| {
        let mut m = BTreeMap::from([
            ("return".to_owned(), Value::from(RETURN)),
            ("challenge".to_owned(), Value::from(s256(VERIFIER).as_str())),
        ]);
        if let Some(p) = purpose {
            m.insert("purpose".into(), Value::from(p));
        }
        Value::Map(m)
    };
    let r = env
        .call("POST", "/api/sso/entra/start", None, Some(start(None)))
        .await;
    assert_ne!(r.status, 200, "a sign-in through a method that is off");
    let r = env
        .call(
            "POST",
            "/api/sso/entra/start",
            Some(&admin),
            Some(start(Some("test"))),
        )
        .await;
    assert_eq!(r.status, 200, "an administrator's test: {:?}", r.body);

    let on = with(ldap.clone(), "enabled", Value::Bool(true));
    env.ok("PUT", "/api/sign-in/methods/corp", &admin, on).await;
    let info = env.call("GET", "/api/info", None, None).await.body;
    assert_eq!(text(&info, "local"), "admins_only");

    // on again: offered, but the sessions it had stay ended
    let me = env.call("GET", "/api/me", Some(&olena), None).await;
    assert_eq!(me.status, 401);
    let r = env.login("olena.k", PASSWORDS.olena.as_str(), None).await;
    assert_eq!(r.status, 200, "{:?}", r.body);

    server.abort();
    idp_server.abort();
    env.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_directory_without_nested_groups_is_read_directly() {
    let mut env = Env::start("ldap-flat").await;
    let mut d = Dir {
        no_chain: true,
        ..Dir::default()
    };
    let olena = format!("uid=olena.k,{USERS}");
    let operators = d.group("OT-Operators", &[&olena]);
    d.person("olena.k", PASSWORDS.olena.as_str(), &[]);
    let dir = Arc::new(Mutex::new(d));
    let (port, server) = directory(dir.clone()).await;
    let admin = env.admin().await;
    // nested on (the default), groups by member: OpenLDAP's groupOfNames
    let m = with(
        ldap_method(port, &operators),
        "groups",
        Value::from("member"),
    );
    env.ok("POST", "/api/sign-in/methods", &admin, m).await;

    // the sign-in still finds the group, read directly
    let r = env.login("olena.k", PASSWORDS.olena.as_str(), None).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let me = env
        .call("GET", "/api/me", Some(&text(&r.body, "session")), None)
        .await
        .body;
    assert_eq!(strs(&me, "roles"), ["operator"]);

    // the test says so: groups found, but read directly
    let step_of = |body: &Value, name: &str| {
        let Value::Array(steps) = get(body, "steps") else {
            panic!()
        };
        steps
            .iter()
            .find(|s| text(s, "step") == name)
            .map(|s| (text(s, "state"), text(s, "detail")))
            .unwrap_or_default()
    };
    let t = env
        .call(
            "POST",
            "/api/sign-in/methods/corp/test",
            Some(&admin),
            Some(map([("user", Value::from("olena.k"))])),
        )
        .await;
    assert_eq!(t.status, 200, "{:?}", t.body);
    let (state, detail) = step_of(&t.body, "groups");
    assert_eq!(state, "warning", "{detail}");
    assert!(detail.contains("turn nested groups off"), "{detail}");
    assert_eq!(strs(get(&t.body, "found"), "roles"), ["operator"]);

    // the connection alone: the person's steps are skipped, not failed
    let t = env
        .call(
            "POST",
            "/api/sign-in/methods/corp/test",
            Some(&admin),
            Some(map([])),
        )
        .await;
    assert_eq!(t.status, 200, "{:?}", t.body);
    assert_eq!(step_of(&t.body, "find").0, "skipped");
    assert_eq!(step_of(&t.body, "groups").0, "skipped");
    let Value::Array(steps) = get(&t.body, "steps") else {
        panic!()
    };
    assert!(
        steps.iter().all(|s| text(s, "state") != "failed"),
        "{steps:?}"
    );

    // a person in no group: a warning, not a pass
    dir.lock()
        .unwrap()
        .person("guest", PASSWORDS.guest.as_str(), &[]);
    let t = env
        .call(
            "POST",
            "/api/sign-in/methods/corp/test",
            Some(&admin),
            Some(map([("user", Value::from("guest"))])),
        )
        .await;
    assert_eq!(step_of(&t.body, "groups").0, "warning");

    server.abort();
    env.stop();
}
