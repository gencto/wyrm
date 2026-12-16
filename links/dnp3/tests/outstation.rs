//! The `dnp3` outstation side (`tcp_server`) against the link's own
//! master (`tcp_client`), both in one link over TCP on loopback
//! (`TestHarness`: in-memory Zenoh session).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

use std::io::{Read, Write};
use std::time::Duration;
use wyrm_core::{Perm, Quality, Status, Value};
use wyrm_link_dnp3::Dnp3;
use wyrm_link_sdk::driver::Tree;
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

fn pt(ty: &str, index: u64, extra: &[(&str, Value)]) -> Value {
    let mut kv = vec![
        ("type", Value::from(ty)),
        ("index", Value::UInt(index)),
        ("poll_s", Value::Float(0.1)),
    ];
    kv.extend_from_slice(extra);
    map(&kv)
}

const BY_MASTER: (&str, Value) = ("writable_by_master", Value::Bool(true));
const WRITABLE: (&str, Value) = ("writable", Value::Bool(true));

fn float() -> (&'static str, Value) {
    ("ao_variation", "float32".into())
}

/// What the outstation serves.
fn served() -> Value {
    map(&[
        ("bi_0", pt("binary_input", 0, &[])),
        ("dbi_0", pt("double_bit_input", 0, &[])),
        ("cnt_0", pt("counter", 0, &[])),
        ("fcnt_0", pt("frozen_counter", 0, &[])),
        ("ai_0", pt("analog_input", 0, &[float()])),
        (
            "ai_1",
            pt(
                "analog_input",
                1,
                &[
                    ("scale", Value::Float(0.1)),
                    ("event_class", Value::UInt(2)),
                ],
            ),
        ),
        ("ai_2", pt("analog_input", 2, &[])),
        ("bo_0", pt("binary_output", 0, &[BY_MASTER])),
        ("bo_1", pt("binary_output", 1, &[])),
        ("ao_0", pt("analog_output", 0, &[BY_MASTER, float()])),
    ])
}

/// What the master reads of it.
fn read() -> Value {
    map(&[
        ("bi_0", pt("binary_input", 0, &[])),
        ("dbi_0", pt("double_bit_input", 0, &[])),
        ("cnt_0", pt("counter", 0, &[])),
        ("fcnt_0", pt("frozen_counter", 0, &[])),
        ("ai_0", pt("analog_input", 0, &[])),
        (
            "ai_1",
            pt("analog_input", 1, &[("scale", Value::Float(0.1))]),
        ),
        ("ai_2", pt("analog_input", 2, &[])),
        ("bo_0", pt("binary_output", 0, &[WRITABLE])),
        ("bo_1", pt("binary_output", 1, &[WRITABLE])),
        ("ao_0", pt("analog_output", 0, &[WRITABLE, float()])),
    ])
}

fn tree(port: u16, server: &[(&str, Value)], client: &[(&str, Value)]) -> Tree {
    let mut s = vec![
        ("kind", Value::from("tcp_server")),
        ("listen_port", Value::UInt(port.into())),
        ("timeout_ms", Value::UInt(500)),
        (
            "devices",
            map(&[(
                "o1",
                map(&[
                    ("outstation_address", Value::UInt(1024)),
                    ("points", served()),
                ]),
            )]),
        ),
    ];
    s.extend_from_slice(server);
    let mut c = vec![
        ("kind", Value::from("tcp_client")),
        ("host", Value::from("127.0.0.1")),
        ("port", Value::UInt(port.into())),
        ("timeout_ms", Value::UInt(1000)),
        (
            "devices",
            map(&[(
                "d1",
                map(&[
                    ("outstation_address", Value::UInt(1024)),
                    ("event_s", Value::Float(0.2)),
                    ("unsolicited", Value::Bool(true)),
                    ("points", read()),
                ]),
            )]),
        ),
    ];
    c.extend_from_slice(client);
    Tree(map(&[(
        "connections",
        map(&[("srv", map(&s)), ("c1", map(&c))]),
    )]))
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

fn qual(h: &H, p: &str) -> Option<Quality> {
    h.ctx().last(p).map(|s| s.q)
}

fn status(a: &wyrm_core::Attachment) -> Option<Status> {
    match a.status? {
        wyrm_core::status::StatusCode::Known(s) => Some(s),
        _ => None,
    }
}

async fn act(
    h: &H,
    path: &str,
    action: &str,
    perm: Perm,
) -> (Option<Status>, Option<Value>, String) {
    let mut r = h.invoke(path, action, map(&[]), Some(h.ptok(perm))).await;
    let r = r.remove(0);
    let msg = r.att.err.clone().unwrap_or_default();
    (status(&r.att), r.value(), msg)
}

async fn set(h: &H, p: &str, v: impl Into<Value>) -> (Option<Status>, String) {
    let a = h.set(p, v, Some(h.ptok(Perm::Write))).await;
    (status(&a), a.err.unwrap_or_default())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_master_reads_and_commands_what_the_tree_serves() {
    let port = free_port();
    let h = H::start(tree(port, &[], &[])).await;
    // nothing set yet: served without ONLINE, so the master shows it bad
    wait("ai_0 not valid", || {
        qual(&h, "c1/d1/ai_0").is_some_and(|q| q != Quality::Good)
    })
    .await;
    // values set in the tree are what the master reads
    for (p, v) in [
        ("bi_0", Value::Bool(true)),
        ("dbi_0", Value::UInt(2)),
        ("cnt_0", Value::UInt(42)),
        ("ai_0", Value::Float(21.5)),
        ("ai_1", Value::Float(3.7)),
        ("ai_2", Value::Float(7.4)),
        ("bo_1", Value::Bool(false)),
    ] {
        assert_eq!(
            set(&h, &format!("srv/o1/{p}"), v).await,
            (Some(Status::Ok), String::new()),
            "{p}"
        );
    }
    // int32 serves 7.4 as 7, and the tree shows what is served
    wait("ai_2 served", || {
        val(&h, "srv/o1/ai_2") == Some(Value::Float(7.0))
    })
    .await;
    wait("bi_0", || val(&h, "c1/d1/bi_0") == Some(Value::Bool(true))).await;
    wait("dbi_0", || val(&h, "c1/d1/dbi_0") == Some(Value::UInt(2))).await;
    wait("cnt_0", || val(&h, "c1/d1/cnt_0") == Some(Value::UInt(42))).await;
    wait("ai_0", || val(&h, "c1/d1/ai_0") == Some(Value::Float(21.5))).await;
    wait(
        "ai_1",
        || matches!(val(&h, "c1/d1/ai_1"), Some(Value::Float(x)) if (x - 3.7).abs() < 1e-9),
    )
    .await;
    wait("ai_2", || val(&h, "c1/d1/ai_2") == Some(Value::Float(7.0))).await;
    // a burst of changes: each one an event the master shows as a sample
    let sub = h
        .session()
        .declare_subscriber(h.key("c1/d1/ai_0", "~val"))
        .await
        .unwrap();
    for v in [1.0, 2.0, 3.0] {
        set(&h, "srv/o1/ai_0", v).await;
    }
    let mut seen = Vec::new();
    while seen.last() != Some(&Value::Float(3.0)) {
        let s = tokio::time::timeout(Duration::from_secs(10), sub.recv_async())
            .await
            .expect("samples")
            .unwrap();
        let s: wyrm_core::Sample = wyrm_core::codec::from_slice(&s.payload().to_bytes()).unwrap();
        seen.push(s.v);
    }
    assert!(
        seen.ends_with(&[Value::Float(1.0), Value::Float(2.0), Value::Float(3.0)]),
        "{seen:?}"
    );
    // a master's commands set the tree
    assert_eq!(set(&h, "c1/d1/bo_0", true).await.0, Some(Status::Ok));
    wait("bo_0 in the tree", || {
        val(&h, "srv/o1/bo_0") == Some(Value::Bool(true))
    })
    .await;
    wait("bo_0 read back", || {
        val(&h, "c1/d1/bo_0") == Some(Value::Bool(true))
    })
    .await;
    assert_eq!(set(&h, "c1/d1/ao_0", 12.5).await.0, Some(Status::Ok));
    wait("ao_0 in the tree", || {
        val(&h, "srv/o1/ao_0") == Some(Value::Float(12.5))
    })
    .await;
    // an output a master may not command
    let (st, msg) = set(&h, "c1/d1/bo_1", true).await;
    assert_ne!(st, Some(Status::Ok));
    assert!(msg.contains("NOT_SUPPORTED"), "{msg}");
    assert_eq!(val(&h, "srv/o1/bo_1"), Some(Value::Bool(false)));
    // a freeze: the frozen counter takes the counter's value
    let (st, _, msg) = act(&h, "c1/d1", "freeze", Perm::Write).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    wait("fcnt_0 in the tree", || {
        val(&h, "srv/o1/fcnt_0") == Some(Value::UInt(42))
    })
    .await;
    wait("fcnt_0 read", || {
        val(&h, "c1/d1/fcnt_0") == Some(Value::UInt(42))
    })
    .await;
    // what it does not do
    let (st, _, msg) = act(&h, "c1/d1", "cold_restart", Perm::Config).await;
    assert_ne!(st, Some(Status::Ok));
    assert!(msg.contains("NO_FUNC_CODE_SUPPORT"), "{msg}");
    let (st, _, msg) = act(&h, "c1/d1", "read_attributes", Perm::Read).await;
    assert_ne!(st, Some(Status::Ok));
    assert!(msg.contains("OBJECT_UNKNOWN"), "{msg}");
    let (st, v, msg) = act(&h, "c1/d1", "integrity_poll", Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    println!("{v:?}");
    let (st, v, msg) = act(&h, "srv", "sessions", Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert!(matches!(v, Some(Value::Array(a)) if a.len() == 1));
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tree_value_that_does_not_fit_is_refused() {
    let port = free_port();
    let h = H::start(tree(port, &[], &[])).await;
    let (st, msg) = set(&h, "srv/o1/cnt_0", Value::Int(-1)).await;
    assert_ne!(st, Some(Status::Ok));
    assert!(msg.contains("out of"), "{msg}");
    let (st, msg) = set(&h, "srv/o1/ai_2", 1e12).await;
    assert_ne!(st, Some(Status::Ok));
    assert!(msg.contains("out of"), "{msg}");
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn other_masters_and_strangers_are_dropped() {
    let port = free_port();
    // only a master with address 7 is answered; c1 is master 1
    let h = H::start(tree(port, &[("master_address", Value::UInt(7))], &[])).await;
    set(&h, "srv/o1/ai_0", 5.0).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_ne!(val(&h, "c1/d1/ai_0"), Some(Value::Float(5.0)));
    // a second master past max_clients is closed at once
    let mut extra = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    extra
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    extra.write_all(&[0x05, 0x64]).unwrap();
    let mut b = [0u8; 16];
    assert!(matches!(extra.read(&mut b), Ok(0) | Err(_)));
    h.stop().await;
}

/// An integrity poll larger than one fragment (2048 octets): the response
/// goes out in confirmed fragments.
#[tokio::test(flavor = "multi_thread")]
async fn a_large_integrity_poll_comes_in_fragments() {
    let port = free_port();
    let f64v = ("ao_variation", Value::from("float64"));
    let served: Vec<(String, Value)> = (0..300u64)
        .map(|i| {
            (
                format!("ai_{i}"),
                pt("analog_input", i, std::slice::from_ref(&f64v)),
            )
        })
        .collect();
    let served: Vec<(&str, Value)> = served
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect();
    let tree = Tree(map(&[(
        "connections",
        map(&[
            (
                "srv",
                map(&[
                    ("kind", "tcp_server".into()),
                    ("listen_port", Value::UInt(port.into())),
                    (
                        "devices",
                        map(&[(
                            "o1",
                            map(&[
                                ("outstation_address", Value::UInt(1024)),
                                ("points", map(&served)),
                            ]),
                        )]),
                    ),
                ]),
            ),
            (
                "c1",
                map(&[
                    ("kind", "tcp_client".into()),
                    ("host", "127.0.0.1".into()),
                    ("port", Value::UInt(port.into())),
                    (
                        "devices",
                        map(&[(
                            "d1",
                            map(&[
                                ("outstation_address", Value::UInt(1024)),
                                ("integrity_s", Value::Float(0.5)),
                                (
                                    "points",
                                    map(&[
                                        ("ai_0", pt("analog_input", 0, &[])),
                                        ("ai_299", pt("analog_input", 299, &[])),
                                    ]),
                                ),
                            ]),
                        )]),
                    ),
                ]),
            ),
        ]),
    )]));
    let h = H::start(tree).await;
    set(&h, "srv/o1/ai_0", 1.25).await;
    set(&h, "srv/o1/ai_299", 299.5).await;
    wait("ai_299", || {
        val(&h, "c1/d1/ai_299") == Some(Value::Float(299.5))
    })
    .await;
    wait("ai_0", || val(&h, "c1/d1/ai_0") == Some(Value::Float(1.25))).await;
    let (st, v, msg) = act(&h, "c1/d1", "integrity_poll", Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let Some(Value::Map(m)) = v else {
        panic!("{v:?}")
    };
    assert_eq!(m.get("objects"), Some(&Value::UInt(300)), "{m:?}");
    h.stop().await;
}
