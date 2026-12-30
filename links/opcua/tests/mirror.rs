//! Mirror devices of the `opcua` server kind (ADR 0066 amendment of
//! 2026-12-16): a server serves another link's subtree as it is. A small
//! source link runs on the server link's session (`TestHarness`:
//! in-memory Zenoh), and the link's own client reads, monitors and writes
//! the mirror over real OPC UA on loopback.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    reason = "test code: a failed step fails the test"
)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use wyrm_core::meta::Writable;
use wyrm_core::{NodeMeta, Perm, Quality, Status, TypeCode, Value};
use wyrm_link_opcua::Opcua;
use wyrm_link_sdk::driver::Tree;
use wyrm_link_sdk::{
    Caller, LimitedKey, Link, LinkConfig, LinkCtx, LinkHandle, Secret, TestHarness,
};

type H = TestHarness<Opcua>;

const SERVER_NS: &str = "urn:wyrm:opcua:server:data";
const USER: &str = "scada";
const PASSWORD: &str = "scada-password";
const SEED: [u8; 32] = [42; 32];
const SRC: &str = "wy/test/downstream/src";

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dir() -> Dir {
    static N: AtomicU32 = AtomicU32::new(0);
    let d = std::env::temp_dir().join(format!(
        "wyrm-opcua-mirror-test-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    Dir(d)
}

fn free_port() -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    l.local_addr().unwrap().port()
}

// ---------- the source link ----------

/// A link with a writable number `temp`, a folder `line` with a text
/// `name`, and nothing else; a set of `temp` is its value.
struct Src {
    ctx: LinkCtx,
}

impl Link for Src {
    const NAME: &'static str = "src";
    const VERSION: &'static str = "1.0.0";
    type Config = ();

    async fn start(_: (), ctx: LinkCtx) -> wyrm_link_sdk::Result<Self> {
        ctx.declare_node("temp", NodeMeta::number().writable(Writable::Write))
            .await?;
        ctx.declare_node("line", NodeMeta::folder()).await?;
        ctx.declare_node("line/name", NodeMeta::leaf(TypeCode::String))
            .await?;
        let t = wyrm_core::clock::now_us();
        ctx.update("temp", 21.5, Quality::Good, t).await?;
        ctx.update("line/name", "A1", Quality::Good, t).await?;
        Ok(Src { ctx })
    }

    async fn on_set(&mut self, path: &str, v: Value, _who: &Caller) -> wyrm_link_sdk::Result<()> {
        self.ctx
            .update(path, v, Quality::Good, wyrm_core::clock::now_us())
            .await
    }
}

async fn source(h: &H) -> LinkHandle<Src> {
    let key = ed25519_dalek::SigningKey::from_bytes(&SEED);
    let mut cfg = LinkConfig::new("test", "src");
    cfg.limited_keys = vec![LimitedKey {
        key: key.verifying_key(),
        cap: Perm::Write,
        scopes: vec![SRC.to_owned()],
        subject: wyrm_link_sdk::Subject::Is("link:opcua".to_owned()),
    }];
    wyrm_link_sdk::spawn::<Src>(h.session().clone(), cfg, ())
        .await
        .unwrap()
}

// ---------- the server and the client ----------

fn server_tree(port: u16, devices: Value) -> Tree {
    Tree(map(&[
        ("poll_unsubscribed", Value::Bool(true)),
        (
            "connections",
            map(&[(
                "srv",
                map(&[
                    ("kind", "server".into()),
                    ("listen_host", "127.0.0.1".into()),
                    ("listen_port", Value::UInt(port.into())),
                    ("security_mode", "none".into()),
                    ("allow_anonymous", Value::Bool(true)),
                    ("username", USER.into()),
                    ("password", PASSWORD.into()),
                    ("devices", devices),
                ]),
            )]),
        ),
    ]))
}

/// The server link with a grant `grant` on the source.
async fn server(port: u16, devices: Value, data: &Path, grant: Perm) -> H {
    let data = data.to_path_buf();
    H::start_with(server_tree(port, devices), move |c| {
        c.data_dir = Some(data);
        c.grants = vec![(SRC.to_owned(), grant)];
        c.secrets
            .insert(wyrm_link_sdk::REQUESTER_KEY, Secret::new(SEED.to_vec()));
    })
    .await
}

fn pt(key: &str, writable: bool) -> Value {
    map(&[
        ("node_id", Value::from(format!("s={key}"))),
        ("poll_s", Value::Float(0.1)),
        ("writable", Value::Bool(writable)),
    ])
}

/// A client with device `sub` (subscriptions) and `rd` (reads).
async fn client(port: u16, sub: Value, rd: Value, data: &Path) -> H {
    let dev = |points: Value, subscribe: bool| {
        map(&[
            ("namespace_uri", SERVER_NS.into()),
            ("ping_s", Value::Float(0.2)),
            ("subscribe", Value::Bool(subscribe)),
            ("publish_ms", Value::UInt(100)),
            ("points", points),
        ])
    };
    let tree = Tree(map(&[
        ("poll_unsubscribed", Value::Bool(true)),
        (
            "connections",
            map(&[(
                "c1",
                map(&[
                    ("endpoint", format!("opc.tcp://127.0.0.1:{port}/").into()),
                    ("request_timeout_ms", Value::UInt(3000)),
                    ("connect_timeout_ms", Value::UInt(10_000)),
                    ("identity", "username".into()),
                    ("username", USER.into()),
                    ("password", PASSWORD.into()),
                    (
                        "devices",
                        map(&[("sub", dev(sub, true)), ("rd", dev(rd, false))]),
                    ),
                ]),
            )]),
        ),
    ]));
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

fn good(h: &H, path: &str, v: Value) -> bool {
    val(h, path) == Some((v, Quality::Good))
}

async fn wait(what: &str, mut f: impl FnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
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

async fn set(h: &H, path: &str, v: Value) -> Option<Status> {
    status(&h.set(path, v, Some(h.ptok(Perm::Write))).await)
}

async fn mirror_status(h: &H, dev: &str) -> Value {
    let mut r = h
        .invoke(
            dev,
            "mirror_status",
            Value::Map(Default::default()),
            Some(h.ptok(Perm::Read)),
        )
        .await;
    assert_eq!(r.len(), 1);
    let r = r.remove(0);
    assert_eq!(status(&r.att), Some(Status::Ok), "{:?}", r.att.err);
    r.value().unwrap()
}

fn field(v: &Value, k: &str) -> Value {
    match v {
        Value::Map(m) => m.get(k).cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

fn logs() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_test_writer()
        .try_init();
}

// ---------- tests ----------

/// Another link's subtree is served as it is: values by subscription and by
/// reads, the writer's Write as a `~set` within the link's write grant,
/// nodes added and removed with the source.
#[tokio::test(flavor = "multi_thread")]
async fn a_mirror_serves_another_links_subtree() {
    logs();
    let d = dir();
    let port = free_port();
    let devices = map(&[
        (
            "m",
            map(&[
                ("mirror", "wy/{site}/downstream/src/**".into()),
                ("mirror_writable", Value::Bool(true)),
                ("points", map(&[])),
            ]),
        ),
        (
            "nogrant",
            map(&[
                ("mirror", "wy/{site}/downstream/other".into()),
                ("points", map(&[])),
            ]),
        ),
    ]);
    let srv = server(port, devices, &d.0.join("srv"), Perm::Write).await;
    let src = source(&srv).await;
    wait("the mirror device runs", || {
        state(&srv, "srv/m").as_deref() == Some("connected")
    })
    .await;
    // the framework says the state first and the error right after it
    wait("a mirror without a read grant fails and says why", || {
        state(&srv, "srv/nogrant").as_deref() == Some("failed")
            && error(&srv, "srv/nogrant").contains("read grant")
    })
    .await;

    // listed, but nothing followed before a client asks
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    loop {
        let st = mirror_status(&srv, "srv/m").await;
        if matches!(field(&st, "nodes"), Value::UInt(n) if n >= 3) {
            assert_eq!(field(&st, "monitored"), Value::UInt(0), "{st:?}");
            break;
        }
        assert!(tokio::time::Instant::now() < deadline, "listed: {st:?}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let temp = format!("{SRC}/temp");
    let name = format!("{SRC}/line/name");
    let extra = format!("{SRC}/extra");
    let cli = client(
        port,
        map(&[("temp", pt(&temp, true))]),
        map(&[
            ("name", pt(&name, true)),
            ("extra", pt(&extra, false)),
            ("temp", pt(&temp, false)),
        ]),
        &d.0.join("cli"),
    )
    .await;
    wait("values by subscription and by reads", || {
        good(&cli, "c1/sub/temp", Value::Float(21.5))
            && good(&cli, "c1/rd/temp", Value::Float(21.5))
            && good(&cli, "c1/rd/name", Value::Str("A1".into()))
    })
    .await;
    // a node the source does not have
    wait("an unknown node fails", || {
        val(&cli, "c1/rd/extra").is_some_and(|(_, q)| q != Quality::Good)
            || val(&cli, "c1/rd/extra").is_none()
                && state(&cli, "c1/rd").as_deref() == Some("connected")
    })
    .await;

    // the writer's Write goes to the source as a ~set
    assert_eq!(
        set(&cli, "c1/sub/temp", Value::Float(30.0)).await,
        Some(Status::Ok)
    );
    wait("the source took the write", || {
        src.ctx().last("temp").map(|s| s.v) == Some(Value::Float(30.0))
    })
    .await;
    wait("the client sees it back", || {
        good(&cli, "c1/sub/temp", Value::Float(30.0))
            && good(&cli, "c1/rd/temp", Value::Float(30.0))
    })
    .await;
    // a node the source does not let anyone write: refused
    assert_ne!(
        set(&cli, "c1/rd/name", Value::Str("B2".into())).await,
        Some(Status::Ok)
    );
    assert_eq!(
        src.ctx().last("line/name").map(|s| s.v),
        Some(Value::Str("A1".into()))
    );

    // a node added at the source is served
    src.ctx()
        .declare_node("extra", NodeMeta::number())
        .await
        .unwrap();
    src.ctx()
        .update("extra", 5u64, Quality::Good, wyrm_core::clock::now_us())
        .await
        .unwrap();
    wait("an added node shows", || {
        good(&cli, "c1/rd/extra", Value::Float(5.0))
    })
    .await;

    // a source value of bad quality reads bad
    src.ctx()
        .update("extra", 6u64, Quality::Bad, wyrm_core::clock::now_us())
        .await
        .unwrap();
    wait("bad quality shows", || {
        val(&cli, "c1/rd/extra").is_some_and(|(_, q)| q != Quality::Good)
    })
    .await;

    let st = mirror_status(&srv, "srv/m").await;
    assert_eq!(field(&st, "prefix"), Value::Str(SRC.into()));
    assert!(
        matches!(field(&st, "nodes"), Value::UInt(n) if n >= 4),
        "{st:?}"
    );

    // a removed node: the monitoring client is told (BadNodeIdUnknown)
    src.ctx().remove_node("temp").await.unwrap();
    wait("a removed node fails its monitored point", || {
        val(&cli, "c1/sub/temp").is_some_and(|(_, q)| q != Quality::Good)
    })
    .await;
    cli.stop().await;
    src.stop().await;
    srv.stop().await;
}

/// With only a read grant the mirror is served, but the writer's Write is
/// refused and nothing reaches the source.
#[tokio::test(flavor = "multi_thread")]
async fn a_mirror_writes_only_within_a_write_grant() {
    logs();
    let d = dir();
    let port = free_port();
    let devices = map(&[(
        "m",
        map(&[
            ("mirror", "wy/{site}/downstream/src".into()),
            ("mirror_writable", Value::Bool(true)),
            ("points", map(&[])),
        ]),
    )]);
    let srv = server(port, devices, &d.0.join("srv"), Perm::Read).await;
    let src = source(&srv).await;
    let temp = format!("{SRC}/temp");
    let cli = client(
        port,
        map(&[]),
        map(&[("temp", pt(&temp, true))]),
        &d.0.join("cli"),
    )
    .await;
    wait("read through a read grant", || {
        good(&cli, "c1/rd/temp", Value::Float(21.5))
    })
    .await;
    assert_ne!(
        set(&cli, "c1/rd/temp", Value::Float(1.0)).await,
        Some(Status::Ok)
    );
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        src.ctx().last("temp").map(|s| s.v),
        Some(Value::Float(21.5))
    );
    cli.stop().await;
    src.stop().await;
    srv.stop().await;
}

/// Who defines a mirror, or who may log in to a server with one, holds the
/// whole subtree at the level its clients get.
#[tokio::test(flavor = "multi_thread")]
async fn a_mirror_is_defined_within_its_authors_rights() {
    logs();
    let d = dir();
    let devices = map(&[(
        "m",
        map(&[
            ("mirror", SRC.into()),
            ("mirror_writable", Value::Bool(true)),
            ("points", map(&[])),
        ]),
    )]);
    let port = free_port();
    let srv = server(port, devices, &d.0.join("srv"), Perm::Write).await;
    let src = source(&srv).await;
    let all = srv.key("**", "");
    let act = |auth: Option<&[(&str, Perm)]>, path: &'static str, action, args| {
        let mut c = srv.claims(&[(&all, Perm::Config)]);
        c.auth = auth.map(|a| srv.claims(a).grants);
        let tok = srv.sign(&c);
        let srv = &srv;
        async move {
            let r = srv.invoke(path, action, args, Some(tok)).await;
            status(&r[0].att)
        }
    };
    let opcua = "wy/test/downstream/opcua/**";
    let all_src = "wy/test/downstream/src/**";
    let own: &[(&str, Perm)] = &[(opcua, Perm::Config)];
    let reads: &[(&str, Perm)] = &[(opcua, Perm::Config), (all_src, Perm::Read)];
    let writes: &[(&str, Perm)] = &[(opcua, Perm::Config), (all_src, Perm::Write)];
    let part: &[(&str, Perm)] = &[
        ("wy/test/downstream/src/line/**", Perm::None),
        ("wy/test/downstream/**", Perm::Config),
    ];
    let denied = Some(Status::PermissionDenied);
    let add = |name: &str, mirror: &str, writable: bool| {
        map(&[
            ("name", name.into()),
            ("mirror", mirror.into()),
            ("mirror_writable", Value::Bool(writable)),
        ])
    };
    let temp = format!("{SRC}/**");
    assert_eq!(
        act(Some(own), "srv", "add_device", add("a", &temp, false)).await,
        denied
    );
    assert_eq!(
        act(Some(part), "srv", "add_device", add("a", &temp, false)).await,
        denied
    );
    assert_eq!(
        act(Some(reads), "srv", "add_device", add("a", &temp, true)).await,
        denied
    );
    assert!(srv.ctx().meta("srv/a").is_none());
    // no mirror, nothing to hold
    assert_eq!(
        act(Some(own), "srv", "add_device", add("p", "", false)).await,
        Some(Status::Ok)
    );
    let mirror = map(&[("mirror", SRC.into())]);
    assert_eq!(
        act(Some(own), "srv/p", "edit", mirror.clone()).await,
        denied
    );
    assert_eq!(
        act(Some(reads), "srv/p", "edit", mirror).await,
        Some(Status::Ok)
    );
    let write = map(&[
        ("mirror", SRC.into()),
        ("mirror_writable", Value::Bool(true)),
    ]);
    assert_eq!(act(Some(reads), "srv/p", "edit", write).await, denied);

    // who logs in to the server reaches its mirrors
    let login = |user: &str| {
        map(&[
            ("listen_port", Value::UInt(port.into())),
            ("security_mode", "none".into()),
            ("username", user.into()),
            ("password", PASSWORD.into()),
        ])
    };
    assert_eq!(act(Some(own), "srv", "edit", login("a")).await, denied);
    assert_eq!(act(Some(reads), "srv", "edit", login("a")).await, denied);
    let trust = map(&[("thumbprint", "00".repeat(20).into())]);
    assert_eq!(act(Some(own), "srv", "trust_client", trust).await, denied);
    assert_eq!(
        act(Some(writes), "srv", "edit", login("a")).await,
        Some(Status::Ok)
    );
    assert_eq!(act(None, "srv", "edit", login("b")).await, Some(Status::Ok));
    src.stop().await;
    srv.stop().await;
}

/// The value the tree stores of a link that is gone is not served as good,
/// also to a client that asks only then; the link's return serves it again.
#[tokio::test(flavor = "multi_thread")]
async fn a_mirror_of_a_link_that_is_gone_serves_no_stored_value() {
    logs();
    let d = dir();
    let port = free_port();
    let devices = map(&[("m", map(&[("mirror", SRC.into()), ("points", map(&[]))]))]);
    let srv = server(port, devices, &d.0.join("srv"), Perm::Read).await;
    let src = source(&srv).await;
    let temp = format!("{SRC}/temp");
    // the server makes its certificate when it opens; its actions wait
    // until then, longer than an answer may take under load
    wait("the mirror is up", || {
        state(&srv, "srv/m").as_deref() == Some("connected")
    })
    .await;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    while !matches!(field(&mirror_status(&srv, "srv/m").await, "nodes"), Value::UInt(n) if n >= 3) {
        assert!(tokio::time::Instant::now() < deadline, "listed");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    // the broker's storage of `~val`
    let key = format!("{temp}/~val");
    let replies = srv.session().get(&key).await.unwrap();
    let stored = replies.recv_async().await.unwrap().into_result().unwrap();
    let storage = srv.session().declare_queryable(&key).await.unwrap();
    let answers = tokio::spawn(async move {
        while let Ok(q) = storage.recv_async().await {
            q.reply(stored.key_expr().clone(), stored.payload().clone())
                .attachment(stored.attachment().cloned())
                .await
                .unwrap();
        }
    });
    src.stop().await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let cli = client(
        port,
        map(&[]),
        map(&[("temp", pt(&temp, false))]),
        &d.0.join("cli"),
    )
    .await;
    wait("the client polls", || {
        val(&cli, "c1/rd/temp").is_some() || state(&cli, "c1/rd").as_deref() == Some("connected")
    })
    .await;
    for _ in 0..20 {
        assert!(!good(&cli, "c1/rd/temp", Value::Float(21.5)));
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let src = source(&srv).await;
    wait("the link is back", || {
        good(&cli, "c1/rd/temp", Value::Float(21.5))
    })
    .await;
    answers.abort();
    cli.stop().await;
    src.stop().await;
    srv.stop().await;
}
