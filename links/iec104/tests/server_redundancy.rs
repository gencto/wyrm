//! Redundancy groups of the controlled station (`tcp_server`, IEC 104
//! edition 2 §10.3): raw clients of one group take data transfer from
//! each other, spontaneous data waits in the group's buffer while none is
//! started, and the link's own client redundancy group switches over
//! against its own server (`TestHarness`: in-memory Zenoh session).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;
use wyrm_core::{Perm, Status, Value};
use wyrm_link_iec104::apci::{Decoder, Frame, UFunction};
use wyrm_link_iec104::asdu::{Asdu, Cause, Element};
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

fn server(port: u16, extra: &[(&str, Value)]) -> Value {
    let mut s = vec![
        ("kind", Value::from("tcp_server")),
        ("listen_host", Value::from("127.0.0.1")),
        ("listen_port", Value::UInt(port.into())),
        ("devices", station()),
    ];
    s.extend_from_slice(&TIMERS);
    s.extend_from_slice(extra);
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

/// Peer → role, from the server's `clients` action.
async fn clients(h: &H, path: &str) -> Vec<String> {
    let mut r = h
        .invoke(path, "clients", map(&[]), Some(h.ptok(Perm::Read)))
        .await;
    assert_eq!(r.len(), 1);
    let v = r.remove(0).value().unwrap();
    let Value::Map(m) = v else { panic!("{v:?}") };
    let Some(Value::Array(rows)) = m.get("clients") else {
        panic!("{m:?}")
    };
    let mut roles: Vec<String> = rows
        .iter()
        .map(|r| {
            let Value::Map(r) = r else { panic!("{r:?}") };
            match r.get("role") {
                Some(Value::Str(s)) => s.clone(),
                other => panic!("{other:?}"),
            }
        })
        .collect();
    roles.sort();
    roles
}

/// A raw client: STARTDT, S-frames for what it gets, TESTFR answered.
struct Raw {
    s: TcpStream,
    d: Decoder,
    vr: u16,
}

impl Raw {
    async fn connect(port: u16) -> Raw {
        Raw {
            s: TcpStream::connect(("127.0.0.1", port)).await.unwrap(),
            d: Decoder::default(),
            vr: 0,
        }
    }

    async fn write(&mut self, f: Frame) {
        let bytes = f.encode().unwrap();
        self.s.write_all(&bytes).await.unwrap();
    }

    /// The next frame within `within`; `None` when none came.
    async fn frame(&mut self, within: Duration) -> Option<Frame> {
        let deadline = tokio::time::Instant::now() + within;
        let mut buf = [0u8; 512];
        loop {
            if let Some(f) = self.d.next_frame() {
                return Some(f.unwrap());
            }
            let n = tokio::time::timeout_at(deadline, self.s.read(&mut buf))
                .await
                .ok()?
                .unwrap();
            assert!(n > 0, "closed by the station");
            self.d.feed(&buf[..n]);
        }
    }

    async fn start(&mut self) {
        self.write(Frame::U(UFunction::StartDtAct)).await;
        loop {
            match self.frame(Duration::from_secs(5)).await {
                Some(Frame::U(UFunction::StartDtCon)) => return,
                Some(Frame::U(UFunction::TestFrAct)) => {
                    self.write(Frame::U(UFunction::TestFrCon)).await;
                }
                other => panic!("{other:?}"),
            }
        }
    }

    /// The next ASDU within `within` (acknowledged at once); `None`: none.
    async fn asdu(&mut self, within: Duration) -> Option<Asdu> {
        let deadline = tokio::time::Instant::now() + within;
        loop {
            let left = deadline.saturating_duration_since(tokio::time::Instant::now());
            match self.frame(left).await? {
                Frame::I { ns, asdu, .. } => {
                    self.vr = (ns + 1) & 0x7FFF;
                    self.write(Frame::S { nr: self.vr }).await;
                    return Some(Asdu::decode(&asdu).unwrap());
                }
                Frame::U(UFunction::TestFrAct) => {
                    self.write(Frame::U(UFunction::TestFrCon)).await;
                }
                _ => {}
            }
        }
    }

    /// The float value of a spontaneous ASDU of IOA 100.
    async fn value(&mut self) -> f32 {
        let a = self.asdu(Duration::from_secs(5)).await.expect("a value");
        assert_eq!(a.cot.cause, Cause::Spontaneous, "{a:?}");
        match a.objects.first().map(|o| (&o.element, o.ioa)) {
            Some((Element::Float { value, .. }, 100)) => *value,
            other => panic!("{other:?}"),
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn one_connection_of_a_group_gets_the_data_and_none_is_lost_between() {
    let port = free_port();
    let s = server(
        port,
        &[
            ("redundancy_groups", Value::from("127.0.0.1")),
            ("max_clients", Value::UInt(2)),
            ("group_buffer", Value::UInt(2)),
            // the raw clients answer test frames only while they read
            ("t3_s", Value::Float(60.0)),
        ],
    );
    let h = H::start(Tree(map(&[("connections", map(&[("s1", s)]))]))).await;
    wait("s1 up", || {
        state(&h, "s1/st").as_deref() == Some("connected")
    })
    .await;
    let mut a = Raw::connect(port).await;
    a.start().await;
    let mut b = Raw::connect(port).await;
    set(&h, "s1/st/temp", 1.0).await;
    assert_eq!(a.value().await, 1.0);
    // b connected but in STOPDT: a standby, no data
    assert!(b.asdu(Duration::from_millis(300)).await.is_none());
    assert_eq!(clients(&h, "s1").await, ["active", "standby"]);
    // STARTDT on b: a is stopped without a word, b gets the data
    b.start().await;
    set(&h, "s1/st/temp", 2.0).await;
    assert_eq!(b.value().await, 2.0);
    assert!(a.asdu(Duration::from_millis(300)).await.is_none());
    wait("switchover counted", || {
        val(&h, "s1/switchovers") == Some(Value::UInt(1))
    })
    .await;
    // b goes: nothing started, the data waits (2 kept, the oldest dropped)
    drop(b);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while clients(&h, "s1").await != ["standby"] {
        assert!(
            tokio::time::Instant::now() < deadline,
            "b still there: {:?}",
            clients(&h, "s1").await
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    for v in [3.0, 4.0, 5.0] {
        set(&h, "s1/st/temp", v).await;
    }
    wait("overflow counted", || {
        val(&h, "s1/overflow") == Some(Value::UInt(1))
    })
    .await;
    assert!(a.asdu(Duration::from_millis(300)).await.is_none());
    // a starts again: the kept data comes, oldest first
    a.start().await;
    assert_eq!(a.value().await, 4.0);
    assert_eq!(a.value().await, 5.0);
    assert!(a.asdu(Duration::from_millis(300)).await.is_none());
    // not a switchover: no connection was started
    assert_eq!(val(&h, "s1/switchovers"), Some(Value::UInt(1)));
    set(&h, "s1/st/temp", 6.0).await;
    assert_eq!(a.value().await, 6.0);
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_outside_every_group_is_closed() {
    let port = free_port();
    let s = server(port, &[("redundancy_groups", Value::from("10.9.9.9"))]);
    let h = H::start(Tree(map(&[("connections", map(&[("s1", s)]))]))).await;
    wait("s1 up", || {
        state(&h, "s1/st").as_deref() == Some("connected")
    })
    .await;
    let mut a = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let mut buf = [0u8; 16];
    let n = tokio::time::timeout(Duration::from_secs(5), a.read(&mut buf))
        .await
        .expect("closed in time");
    assert!(matches!(n, Ok(0) | Err(_)), "{n:?}");
    h.stop().await;
}

/// A TCP relay to `to` on a port of its own, closed with every
/// connection through it when dropped.
struct Relay {
    port: u16,
    _tasks: JoinSet<()>,
}

async fn relay(to: u16) -> Relay {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    let mut tasks = JoinSet::new();
    tasks.spawn(async move {
        let mut conns = JoinSet::new();
        while let Ok((mut a, _)) = l.accept().await {
            conns.spawn(async move {
                if let Ok(mut b) = TcpStream::connect(("127.0.0.1", to)).await {
                    let _copied = tokio::io::copy_bidirectional(&mut a, &mut b).await;
                }
            });
        }
    });
    Relay {
        port,
        _tasks: tasks,
    }
}

/// The link's client redundancy group against its own server group: two
/// connections of `c1` to `s1`, one through a relay; when the relay goes,
/// the client starts the other and the server follows.
#[tokio::test(flavor = "multi_thread")]
async fn the_link_switches_over_against_its_own_server() {
    let port = free_port();
    let r = relay(port).await;
    let s = server(
        port,
        &[
            ("redundancy_groups", Value::from("*")),
            ("max_clients", Value::UInt(2)),
        ],
    );
    let mut c = vec![
        ("kind", Value::from("tcp_client")),
        ("host", Value::from("127.0.0.1")),
        ("port", Value::UInt(r.port.into())),
        ("backup_hosts", Value::Str(format!("127.0.0.1:{port}"))),
        ("t0_s", Value::Float(2.0)),
        ("devices", station()),
    ];
    c.extend_from_slice(&TIMERS);
    let h = H::start(Tree(map(&[(
        "connections",
        map(&[("s1", s), ("c1", map(&c))]),
    )])))
    .await;
    wait("s1 up", || {
        state(&h, "s1/st").as_deref() == Some("connected")
    })
    .await;
    set(&h, "s1/st/temp", 1.0).await;
    wait("c1 reads", || {
        val(&h, "c1/st/temp") == Some(Value::Float(1.0))
    })
    .await;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    while clients(&h, "s1").await != ["active", "standby"] {
        assert!(tokio::time::Instant::now() < deadline, "no standby");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    set(&h, "s1/st/temp", 2.0).await;
    wait("c1 reads a change", || {
        val(&h, "c1/st/temp") == Some(Value::Float(2.0))
    })
    .await;
    // the relay goes with the started connection
    drop(r);
    set(&h, "s1/st/temp", 3.0).await;
    wait("c1 switched over", || {
        val(&h, "c1/switchovers") == Some(Value::UInt(1))
    })
    .await;
    wait("c1 reads on the backup", || {
        val(&h, "c1/st/temp") == Some(Value::Float(3.0))
    })
    .await;
    set(&h, "s1/st/temp", 4.0).await;
    wait("c1 reads a change on the backup", || {
        val(&h, "c1/st/temp") == Some(Value::Float(4.0))
    })
    .await;
    assert_eq!(clients(&h, "s1").await, ["active"]);
    h.stop().await;
}
