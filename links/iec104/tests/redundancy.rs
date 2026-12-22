//! A redundancy group of the `iec104` client (IEC 104 edition 2): one
//! client, two controlled stations of the link on loopback that serve the
//! same common address. The first is started, the second held in STOPDT;
//! when the started one goes, the other takes over, and back
//! (`TestHarness`: in-memory Zenoh session).
//!
//! The client `c1` of every test is declared stopped (`enabled: false`)
//! and started once its stations listen. A group opens on the first
//! address that is not down and stays there, so a client that dials while
//! a station of the same link still binds its port would open on the
//! other one, and the test would wait for a value that never comes.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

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

const TIMERS: [(&str, Value); 4] = [
    ("t1_s", Value::Float(2.0)),
    ("t2_s", Value::Float(0.5)),
    ("t3_s", Value::Float(1.0)),
    ("timeout_ms", Value::UInt(2000)),
];

fn station() -> Value {
    map(&[(
        "st",
        map(&[
            ("common_address", Value::UInt(7)),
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

fn server(port: u16) -> Value {
    let mut s = vec![
        ("kind", Value::from("tcp_server")),
        ("listen_host", Value::from("127.0.0.1")),
        ("listen_port", Value::UInt(port.into())),
        ("devices", station()),
    ];
    s.extend_from_slice(&TIMERS);
    map(&s)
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
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    while !f() {
        assert!(tokio::time::Instant::now() < deadline, "timeout: {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn val(h: &H, p: &str) -> Option<Value> {
    h.ctx().last(p).map(|s| s.v)
}

async fn act(h: &H, path: &str, action: &str, perm: Perm) -> Option<Value> {
    let mut r = h.invoke(path, action, map(&[]), Some(h.ptok(perm))).await;
    assert_eq!(r.len(), 1, "{path} {action}: one reply");
    let r = r.remove(0);
    assert!(
        matches!(
            r.att.status,
            Some(wyrm_core::status::StatusCode::Known(Status::Ok))
        ),
        "{path} {action}: {:?}",
        r.att
    );
    r.value()
}

/// Address → role, from the `redundancy` action.
async fn roles(h: &H) -> Vec<(String, String)> {
    let v = act(h, "c1", "redundancy", Perm::Read).await.unwrap();
    let Value::Map(m) = v else { panic!("{v:?}") };
    let Some(Value::Array(rows)) = m.get("connections") else {
        panic!("{m:?}")
    };
    rows.iter()
        .map(|r| {
            let Value::Map(r) = r else { panic!("{r:?}") };
            let s = |k: &str| match r.get(k) {
                Some(Value::Str(s)) => s.clone(),
                other => panic!("{k}: {other:?}"),
            };
            (s("address"), s("role"))
        })
        .collect()
}

async fn set(h: &H, path: &str, v: f64) {
    let att = h.set(path, v, Some(h.ptok(Perm::Write))).await;
    assert!(
        matches!(
            att.status,
            Some(wyrm_core::status::StatusCode::Known(Status::Ok))
        ),
        "{path}: {att:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_standby_takes_over_when_the_started_connection_ends() {
    let (p1, p2) = (free_port(), free_port());
    let mut c = vec![
        ("kind", Value::from("tcp_client")),
        ("host", Value::from("127.0.0.1")),
        ("port", Value::UInt(p1.into())),
        ("backup_hosts", Value::Str(format!("127.0.0.1:{p2}"))),
        ("t0_s", Value::Float(2.0)),
        ("enabled", Value::Bool(false)),
        ("devices", station()),
    ];
    c.extend_from_slice(&TIMERS);
    let h = H::start(Tree(map(&[(
        "connections",
        map(&[("a", server(p1)), ("b", server(p2)), ("c1", map(&c))]),
    )])))
    .await;
    for s in ["a", "b"] {
        wait(&format!("{s} up"), || {
            state(&h, s).as_deref() == Some("connected")
        })
        .await;
    }
    set(&h, "a/st/temp", 1.0).await;
    set(&h, "b/st/temp", 2.0).await;
    act(&h, "c1", "start", Perm::Config).await;
    // the first address is started, the backup held as a standby
    wait("c1 reads a", || {
        val(&h, "c1/st/temp") == Some(Value::Float(1.0))
    })
    .await;
    let (a, b) = (format!("127.0.0.1:{p1}"), format!("127.0.0.1:{p2}"));
    let mut want = vec![
        (a.clone(), "active".to_owned()),
        (b.clone(), "standby".to_owned()),
    ];
    let mut seen = Vec::new();
    for _ in 0..50 {
        seen = roles(&h).await;
        if seen == want {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(seen, want);
    // a standby gets no data: a change on b stays unseen
    set(&h, "b/st/temp", 3.0).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(val(&h, "c1/st/temp"), Some(Value::Float(1.0)));
    // a goes: b takes over and is interrogated
    act(&h, "a", "stop", Perm::Config).await;
    wait("c1 reads b", || {
        val(&h, "c1/st/temp") == Some(Value::Float(3.0))
    })
    .await;
    wait("switchover counted", || {
        matches!(val(&h, "c1/switchovers"), Some(Value::UInt(1)))
    })
    .await;
    assert_eq!(state(&h, "c1").as_deref(), Some("connected"));
    // a comes back as the standby, and takes over when b goes
    act(&h, "a", "start", Perm::Config).await;
    want = vec![(a, "standby".to_owned()), (b, "active".to_owned())];
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        seen = roles(&h).await;
        if seen == want {
            break;
        }
        assert!(tokio::time::Instant::now() < deadline, "{seen:?}");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    set(&h, "a/st/temp", 4.0).await;
    act(&h, "b", "stop", Perm::Config).await;
    wait("c1 reads a again", || {
        val(&h, "c1/st/temp") == Some(Value::Float(4.0))
    })
    .await;
    wait("second switchover", || {
        matches!(val(&h, "c1/switchovers"), Some(Value::UInt(2)))
    })
    .await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_group_opens_on_a_backup_when_the_first_host_is_down() {
    let (down, p2) = (free_port(), free_port());
    let mut c = vec![
        ("kind", Value::from("tcp_client")),
        ("host", Value::from("127.0.0.1")),
        ("port", Value::UInt(down.into())),
        ("backup_hosts", Value::Str(format!("127.0.0.1:{p2}"))),
        ("t0_s", Value::Float(2.0)),
        ("enabled", Value::Bool(false)),
        ("devices", station()),
    ];
    c.extend_from_slice(&TIMERS);
    let h = H::start(Tree(map(&[(
        "connections",
        map(&[("b", server(p2)), ("c1", map(&c))]),
    )])))
    .await;
    wait("b up", || state(&h, "b").as_deref() == Some("connected")).await;
    set(&h, "b/st/temp", 5.0).await;
    act(&h, "c1", "start", Perm::Config).await;
    wait("c1 reads b", || {
        val(&h, "c1/st/temp") == Some(Value::Float(5.0))
    })
    .await;
    let roles = roles(&h).await;
    assert_eq!(
        roles.first().map(|r| r.1.as_str()),
        Some("down"),
        "{roles:?}"
    );
    h.stop().await;
}

/// A first host that takes the connection and never confirms STARTDT: the
/// backup is started after `t1`, also when that is longer than
/// `timeout_ms`.
#[tokio::test(flavor = "multi_thread")]
async fn a_group_opens_on_a_backup_when_the_first_host_is_silent() {
    let silent = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let p1 = silent.local_addr().unwrap().port();
    let hold = tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((s, _)) = silent.accept().await {
            held.push(s);
        }
    });
    let p2 = free_port();
    let mut c = vec![
        ("kind", Value::from("tcp_client")),
        ("host", Value::from("127.0.0.1")),
        ("port", Value::UInt(p1.into())),
        ("backup_hosts", Value::Str(format!("127.0.0.1:{p2}"))),
        ("t0_s", Value::Float(2.0)),
        ("enabled", Value::Bool(false)),
        ("devices", station()),
    ];
    c.extend_from_slice(&TIMERS);
    c.retain(|(k, _)| *k != "timeout_ms");
    c.push(("timeout_ms", Value::UInt(500)));
    let h = H::start(Tree(map(&[(
        "connections",
        map(&[("b", server(p2)), ("c1", map(&c))]),
    )])))
    .await;
    wait("b up", || state(&h, "b").as_deref() == Some("connected")).await;
    set(&h, "b/st/temp", 5.0).await;
    act(&h, "c1", "start", Perm::Config).await;
    wait("c1 reads b", || {
        val(&h, "c1/st/temp") == Some(Value::Float(5.0))
    })
    .await;
    h.stop().await;
    hold.abort();
}
