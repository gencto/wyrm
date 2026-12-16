//! Opt-in interop with open62541 (another OPC UA stack, C), skipped unless
//! its environment variable is set (built by `tool/opcua-interop/build.sh`,
//! docs/opcua.md section 8):
//!
//! - `OPCUA_INTEROP_SERVER=opc.tcp://127.0.0.1:4840/`: the link's client
//!   (by reads and by subscription) reads and writes `ns=1;s=the.answer`
//!   of open62541's `tutorial_server_variable`.
//! - `OPCUA_INTEROP_CLIENT=<path of ua_client>`: open62541's client reads,
//!   writes and browses the link's server over Basic256Sha256
//!   SignAndEncrypt. (Over security None open62541 ≥ 1.5 refuses the
//!   session: async-opcua answers ActivateSession with an empty nonce.)

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use wyrm_core::{Perm, Quality, Status, Value};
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

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dir() -> Dir {
    static N: AtomicU32 = AtomicU32::new(0);
    let d = std::env::temp_dir().join(format!(
        "wyrm-opcua-interop-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    Dir(d)
}

fn val(h: &H, path: &str) -> Option<(Value, Quality)> {
    h.ctx().last(path).map(|s| (s.v, s.q))
}

fn num(h: &H, path: &str) -> Option<f64> {
    val(h, path)
        .filter(|(_, q)| *q == Quality::Good)
        .and_then(|(v, _)| v.as_f64())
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

async fn start(tree: Tree, d: &Dir) -> H {
    let data = d.0.clone();
    H::start_with(tree, move |c| c.data_dir = Some(data)).await
}

/// The link's client against open62541's tutorial server.
#[tokio::test(flavor = "multi_thread")]
async fn the_client_reads_and_writes_open62541() {
    let Ok(url) = std::env::var("OPCUA_INTEROP_SERVER") else {
        println!("skipped: set OPCUA_INTEROP_SERVER (tool/opcua-interop/build.sh)");
        return;
    };
    let d = dir();
    let answer = || {
        map(&[
            ("node_id", "ns=1;s=the.answer".into()),
            ("poll_s", Value::Float(0.2)),
            ("writable", Value::Bool(true)),
        ])
    };
    let dev = |subscribe: bool| {
        map(&[
            ("subscribe", Value::Bool(subscribe)),
            ("publish_ms", Value::UInt(100)),
            ("ping_s", Value::Float(1.0)),
            ("points", map(&[("answer", answer())])),
        ])
    };
    let tree = Tree(map(&[
        ("poll_unsubscribed", Value::Bool(true)),
        (
            "connections",
            map(&[(
                "c1",
                map(&[
                    ("endpoint", url.as_str().into()),
                    ("connect_timeout_ms", Value::UInt(10_000)),
                    ("devices", map(&[("rd", dev(false)), ("sub", dev(true))])),
                ]),
            )]),
        ),
    ]));
    let h = start(tree, &d).await;
    wait("read and monitored", || {
        num(&h, "c1/rd/answer").is_some() && num(&h, "c1/sub/answer").is_some()
    })
    .await;
    let first = num(&h, "c1/rd/answer").unwrap();
    println!("the.answer = {first}");
    let next = first + 1.0;
    assert_eq!(
        set(&h, "c1/rd/answer", Value::Float(next)).await,
        Some(Status::Ok)
    );
    wait("the write is read back and notified", || {
        num(&h, "c1/rd/answer") == Some(next) && num(&h, "c1/sub/answer") == Some(next)
    })
    .await;
    // a value that does not fit the server's Int32 is refused before it leaves
    assert_ne!(
        set(&h, "c1/rd/answer", Value::Float(0.5)).await,
        Some(Status::Ok)
    );
    h.stop().await;
}

/// open62541's client against the link's server.
#[tokio::test(flavor = "multi_thread")]
async fn open62541_reads_writes_and_browses_the_server() {
    let Ok(bin) = std::env::var("OPCUA_INTEROP_CLIENT") else {
        println!("skipped: set OPCUA_INTEROP_CLIENT (tool/opcua-interop/build.sh)");
        return;
    };
    let d = dir();
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let point = map(&[
        ("node_id", "s=Line.Sp".into()),
        ("data_type", "Double".into()),
        ("writable", Value::Bool(true)),
    ]);
    let tree = Tree(map(&[
        ("poll_unsubscribed", Value::Bool(true)),
        (
            "connections",
            map(&[(
                "srv",
                map(&[
                    ("kind", "server".into()),
                    ("listen_host", "127.0.0.1".into()),
                    ("listen_port", Value::UInt(port.into())),
                    // the client's certificate is made for the run
                    ("trust_all_clients", Value::Bool(true)),
                    ("username", USER.into()),
                    ("password", PASSWORD.into()),
                    (
                        "devices",
                        map(&[("d1", map(&[("points", map(&[("sp", point)]))]))]),
                    ),
                ]),
            )]),
        ),
    ]));
    let h = start(tree, &d).await;
    wait("the server runs", || {
        h.ctx()
            .last("srv/d1/status")
            .is_some_and(|s| s.v == Value::UInt(2))
    })
    .await;
    assert_eq!(
        set(&h, "srv/d1/sp", Value::Float(1.5)).await,
        Some(Status::Ok)
    );
    let url = format!("opc.tcp://127.0.0.1:{port}/");
    let run = tokio::task::spawn_blocking(move || {
        std::process::Command::new(bin)
            .args([
                url.as_str(),
                USER,
                PASSWORD,
                SERVER_NS,
                "Line.Sp",
                "7.25",
                "secure",
            ])
            .output()
    });
    let out = tokio::time::timeout(Duration::from_secs(60), run)
        .await
        .expect("ua_client ends")
        .unwrap()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    println!("{text}");
    assert!(out.status.success(), "{text}");
    assert!(text.contains("read 1.5"), "{text}");
    assert!(text.contains("write Good"), "{text}");
    assert!(text.contains("reread 7.25"), "{text}");
    assert!(text.contains("WYRM"), "the root folder is browsed: {text}");
    wait("open62541's write reaches the tree", || {
        num(&h, "srv/d1/sp") == Some(7.25)
    })
    .await;
    h.stop().await;
}
