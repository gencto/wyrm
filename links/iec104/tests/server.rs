//! The `iec104` controlled station (`tcp_server`, ADR 0064 part 2): its own
//! `tcp_client` reads and commands it over TCP on loopback, and a raw
//! client checks the refusals (`TestHarness`: in-memory Zenoh session).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use std::time::Duration;
use wyrm_core::{Perm, Quality, Status, Value};
use wyrm_link_iec104::Iec104;
use wyrm_link_sdk::driver::Tree;
use wyrm_link_sdk::TestHarness;

type H = TestHarness<Iec104>;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use wyrm_link_iec104::apci::{Decoder, Frame, UFunction};
use wyrm_link_iec104::asdu::{Asdu, Cause, Cot, Element, Object, TypeId};

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

fn pt(ty: &str, ioa: u64, extra: &[(&str, Value)]) -> Value {
    let mut kv = vec![
        ("type", Value::from(ty)),
        ("ioa", Value::UInt(ioa)),
        ("poll_s", Value::Float(0.1)),
    ];
    kv.extend_from_slice(extra);
    map(&kv)
}

fn dev(ca: u64, extra: &[(&str, Value)], points: Value) -> Value {
    let mut kv = vec![("common_address", Value::UInt(ca)), ("points", points)];
    kv.extend_from_slice(extra);
    map(&kv)
}

/// A port free a moment ago.
fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

const BY_CLIENT: (&str, Value) = ("writable_by_master", Value::Bool(true));
const WRITABLE: (&str, Value) = ("writable", Value::Bool(true));

const TIMERS: [(&str, Value); 4] = [
    ("t1_s", Value::Float(2.0)),
    ("t2_s", Value::Float(0.5)),
    ("t3_s", Value::Float(1.0)),
    ("timeout_ms", Value::UInt(2000)),
];

/// `s1`, a controlled station on `port` serving `served`, and `c1`, a
/// client of it with `read` (both optional).
fn tree(port: u16, server: &[(&str, Value)], served: Value, read: Option<Value>) -> Tree {
    let mut s = vec![
        ("kind", Value::from("tcp_server")),
        ("listen_host", Value::from("127.0.0.1")),
        ("listen_port", Value::UInt(port.into())),
        ("devices", served),
    ];
    s.extend_from_slice(&TIMERS);
    for (k, v) in server {
        s.retain(|(n, _)| n != k);
        s.push((k, v.clone()));
    }
    let mut conns = vec![("s1", map(&s))];
    if let Some(devices) = read {
        let mut c = vec![
            ("kind", Value::from("tcp_client")),
            ("host", Value::from("127.0.0.1")),
            ("port", Value::UInt(port.into())),
            ("devices", devices),
        ];
        c.extend_from_slice(&TIMERS);
        conns.push(("c1", map(&c)));
    }
    Tree(map(&[("connections", map(&conns))]))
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

async fn set(h: &H, path: &str, v: impl Into<Value>) -> (Option<Status>, String) {
    let att = h.set(path, v, Some(h.ptok(Perm::Write))).await;
    (status(&att), att.err.clone().unwrap_or_default())
}

#[tokio::test(flavor = "multi_thread")]
async fn served_values_reach_a_client_by_interrogation_and_spontaneously() {
    let port = free_port();
    let served = map(&[(
        "d1",
        dev(
            7,
            &[],
            map(&[
                ("temp", pt("float", 100, &[("unit", "°C".into())])),
                ("alarm", pt("single", 101, &[])),
                ("breaker", pt("double", 102, &[])),
                (
                    "load",
                    pt("normalized", 103, &[("scale", Value::Float(100.0))]),
                ),
                ("energy", pt("integrated_total", 104, &[])),
                ("tap", pt("step", 105, &[])),
                ("never", pt("float", 106, &[])),
            ]),
        ),
    )]);
    let read = map(&[(
        "st",
        dev(
            7,
            &[("ci_s", Value::Float(0.5))],
            map(&[
                ("temp", pt("float", 100, &[])),
                ("alarm", pt("single", 101, &[])),
                ("breaker", pt("double", 102, &[])),
                (
                    "load",
                    pt("normalized", 103, &[("scale", Value::Float(100.0))]),
                ),
                ("energy", pt("integrated_total", 104, &[])),
                ("tap", pt("step", 105, &[])),
                ("never", pt("float", 106, &[])),
            ]),
        ),
    )]);
    let h = H::start(tree(port, &[], served, Some(read))).await;
    wait("s1 connected", || {
        state(&h, "s1/d1").as_deref() == Some("connected")
    })
    .await;
    // values set before the client connects come by interrogation
    assert_eq!(set(&h, "s1/d1/temp", 21.5).await.0, Some(Status::Ok));
    assert_eq!(set(&h, "s1/d1/alarm", true).await.0, Some(Status::Ok));
    assert_eq!(set(&h, "s1/d1/breaker", 2u64).await.0, Some(Status::Ok));
    assert_eq!(set(&h, "s1/d1/load", 50.0).await.0, Some(Status::Ok));
    assert_eq!(set(&h, "s1/d1/energy", 1234u64).await.0, Some(Status::Ok));
    assert_eq!(set(&h, "s1/d1/tap", -3i64).await.0, Some(Status::Ok));
    // the server shows what it serves
    wait("s1 temp", || {
        val(&h, "s1/d1/temp") == Some(Value::Float(21.5))
    })
    .await;
    assert_eq!(val(&h, "s1/d1/breaker"), Some(Value::UInt(2)));
    // a value the point cannot hold is refused
    let (st, err) = set(&h, "s1/d1/tap", 99i64).await;
    assert_ne!(st, Some(Status::Ok), "{err}");
    wait("c1 temp", || {
        val(&h, "c1/st/temp") == Some(Value::Float(21.5))
    })
    .await;
    wait("c1 alarm", || {
        val(&h, "c1/st/alarm") == Some(Value::Bool(true))
    })
    .await;
    assert_eq!(val(&h, "c1/st/breaker"), Some(Value::UInt(2)));
    assert_eq!(val(&h, "c1/st/tap"), Some(Value::Int(-3)));
    match val(&h, "c1/st/load") {
        Some(Value::Float(f)) => assert!((f - 50.0).abs() < 0.01, "load {f}"),
        other => panic!("load: {other:?}"),
    }
    // totals come by the counter interrogation only
    wait("c1 energy", || {
        val(&h, "c1/st/energy") == Some(Value::Int(1234))
    })
    .await;
    // a point the tree never set is left out of the interrogation
    wait("c1 never bad", || {
        qual(&h, "c1/st/never") == Some(Quality::Bad)
    })
    .await;
    // a change goes out spontaneously
    assert_eq!(set(&h, "s1/d1/temp", 30.25).await.0, Some(Status::Ok));
    assert_eq!(set(&h, "s1/d1/alarm", false).await.0, Some(Status::Ok));
    wait("c1 temp spontaneous", || {
        val(&h, "c1/st/temp") == Some(Value::Float(30.25))
    })
    .await;
    wait("c1 alarm spontaneous", || {
        val(&h, "c1/st/alarm") == Some(Value::Bool(false))
    })
    .await;
    wait(
        "spontaneous counted on the server",
        || matches!(val(&h, "s1/spontaneous"), Some(Value::UInt(n)) if n > 0),
    )
    .await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_commands_the_points_it_may_write() {
    let port = free_port();
    let served = map(&[(
        "d1",
        dev(
            3,
            &[],
            map(&[
                ("breaker", pt("single_command", 200, &[BY_CLIENT])),
                ("locked", pt("single_command", 201, &[])),
                (
                    "power",
                    pt(
                        "setpoint_float",
                        202,
                        &[BY_CLIENT, ("scale", Value::Float(2.0))],
                    ),
                ),
                ("switch", pt("double_command", 203, &[BY_CLIENT])),
                ("limit", pt("setpoint_scaled", 204, &[BY_CLIENT])),
            ]),
        ),
    )]);
    let read = map(&[(
        "st",
        dev(
            3,
            &[],
            map(&[
                ("breaker", pt("single_command", 200, &[WRITABLE])),
                ("locked", pt("single_command", 201, &[WRITABLE])),
                ("power", pt("setpoint_float", 202, &[WRITABLE])),
                ("switch", pt("double_command", 203, &[WRITABLE])),
                ("limit", pt("setpoint_float", 204, &[WRITABLE])),
                ("nowhere", pt("single_command", 299, &[WRITABLE])),
            ]),
        ),
    )]);
    let h = H::start(tree(port, &[], served, Some(read))).await;
    wait("c1 connected", || {
        state(&h, "c1/st").as_deref() == Some("connected")
    })
    .await;
    // select, then execute: the server's point takes the value
    let (st, err) = set(&h, "c1/st/breaker", true).await;
    assert_eq!(st, Some(Status::Ok), "{err}");
    wait("s1 breaker", || {
        val(&h, "s1/d1/breaker") == Some(Value::Bool(true))
    })
    .await;
    wait("c1 breaker", || {
        val(&h, "c1/st/breaker") == Some(Value::Bool(true))
    })
    .await;
    let (st, err) = set(&h, "c1/st/switch", false).await;
    assert_eq!(st, Some(Status::Ok), "{err}");
    wait("s1 switch", || {
        val(&h, "s1/d1/switch") == Some(Value::Bool(false))
    })
    .await;
    // the raw value 10 shows × 2 on the server
    let (st, err) = set(&h, "c1/st/power", 10.0).await;
    assert_eq!(st, Some(Status::Ok), "{err}");
    wait("s1 power", || {
        val(&h, "s1/d1/power") == Some(Value::Float(20.0))
    })
    .await;
    // a point without writable_by_master: refused, nothing set
    let (st, err) = set(&h, "c1/st/locked", true).await;
    assert_ne!(st, Some(Status::Ok));
    assert!(err.contains("activation confirmation"), "{err}");
    assert_eq!(val(&h, "s1/d1/locked"), None);
    // an IOA not served
    let (st, err) = set(&h, "c1/st/nowhere", true).await;
    assert_ne!(st, Some(Status::Ok));
    assert!(err.contains("unknown information object address"), "{err}");
    // another type than the served point's
    let (st, err) = set(&h, "c1/st/limit", 5.0).await;
    assert_ne!(st, Some(Status::Ok));
    assert!(err.contains("unknown type identification"), "{err}");
    // the tree may set a command point too: it serves that as its value
    assert_eq!(set(&h, "s1/d1/breaker", false).await.0, Some(Status::Ok));
    wait("s1 breaker from the tree", || {
        val(&h, "s1/d1/breaker") == Some(Value::Bool(false))
    })
    .await;
    h.stop().await;
}

/// A raw client: STARTDT, then I-frames.
struct Raw {
    s: TcpStream,
    d: Decoder,
    vs: u16,
    vr: u16,
}

impl Raw {
    async fn connect(port: u16) -> Raw {
        let s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        Raw {
            s,
            d: Decoder::default(),
            vs: 0,
            vr: 0,
        }
    }

    async fn frame(&mut self) -> Option<Frame> {
        let mut buf = [0u8; 512];
        loop {
            if let Some(f) = self.d.next_frame() {
                let f = f.unwrap();
                if let Frame::I { ns, .. } = &f {
                    self.vr = ns.wrapping_add(1) & 0x7FFF;
                }
                return Some(f);
            }
            let n = tokio::time::timeout(Duration::from_secs(5), self.s.read(&mut buf))
                .await
                .expect("a frame in time")
                .ok()?;
            if n == 0 {
                return None;
            }
            self.d.feed(&buf[..n]);
        }
    }

    async fn start(&mut self) {
        let f = Frame::U(UFunction::StartDtAct).encode().unwrap();
        self.s.write_all(&f).await.unwrap();
        assert_eq!(self.frame().await, Some(Frame::U(UFunction::StartDtCon)));
    }

    async fn send_raw(&mut self, asdu: Vec<u8>) {
        let f = Frame::I {
            ns: self.vs,
            nr: self.vr,
            asdu,
        }
        .encode()
        .unwrap();
        self.vs += 1;
        self.s.write_all(&f).await.unwrap();
    }

    async fn send(&mut self, a: &Asdu) {
        self.send_raw(a.encode().unwrap()).await;
    }

    /// The next ASDU (S-frames and test frames skipped).
    async fn asdu(&mut self) -> Asdu {
        loop {
            match self.frame().await.expect("an ASDU") {
                Frame::I { asdu, .. } => return Asdu::decode(&asdu).unwrap(),
                Frame::U(UFunction::TestFrAct) => {
                    let f = Frame::U(UFunction::TestFrCon).encode().unwrap();
                    self.s.write_all(&f).await.unwrap();
                }
                _ => {}
            }
        }
    }
}

fn gi(ca: u16) -> Asdu {
    Asdu::single(
        TypeId::CIcNa1,
        Cot::new(Cause::Activation, 0),
        ca,
        Object {
            ioa: 0,
            element: Element::Interrogation { qoi: 20 },
            time: None,
        },
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn a_raw_client_is_refused_what_the_station_does_not_serve() {
    let port = free_port();
    let served = map(&[("d1", dev(5, &[], map(&[("temp", pt("float", 100, &[]))])))]);
    let h = H::start(tree(port, &[], served, None)).await;
    wait("s1 connected", || {
        state(&h, "s1/d1").as_deref() == Some("connected")
    })
    .await;
    assert_eq!(set(&h, "s1/d1/temp", 1.5).await.0, Some(Status::Ok));
    let mut c = Raw::connect(port).await;
    c.start().await;
    // a common address not served
    c.send(&gi(9)).await;
    let a = c.asdu().await;
    assert_eq!((a.cot.cause, a.cot.negative), (Cause::UnknownCa, true));
    // a station interrogation: ACTCON, the value, ACTTERM
    c.send(&gi(5)).await;
    assert_eq!(c.asdu().await.cot.cause, Cause::ActivationCon);
    let v = c.asdu().await;
    assert_eq!((v.ty, v.cot.cause), (TypeId::MMeNc1, Cause::Interrogated));
    assert_eq!(v.objects[0].ioa, 100);
    assert_eq!(c.asdu().await.cot.cause, Cause::ActivationTerm);
    // a read of an object not served
    let rd = Asdu::single(
        TypeId::CRdNa1,
        Cot::new(Cause::Request, 0),
        5,
        Object {
            ioa: 999,
            element: Element::Read,
            time: None,
        },
    );
    c.send(&rd).await;
    let a = c.asdu().await;
    assert_eq!((a.cot.cause, a.cot.negative), (Cause::UnknownIoa, true));
    // a type the link does not know is mirrored with COT 44
    c.send_raw(vec![200, 1, 6, 0, 5, 0, 1, 0, 0, 0]).await;
    let m = loop {
        match c.frame().await.expect("the mirror") {
            Frame::I { asdu, .. } => break asdu,
            _ => continue,
        }
    };
    assert_eq!(m[0], 200);
    assert_eq!(m[2], 0x40 | 44);
    // a second client is closed at once (max_clients 1)
    let mut other = Raw::connect(port).await;
    assert_eq!(other.frame().await, None);
    // a reset process is refused
    let rp = Asdu::single(
        TypeId::CRpNa1,
        Cot::new(Cause::Activation, 0),
        5,
        Object {
            ioa: 0,
            element: Element::ResetProcess { qrp: 1 },
            time: None,
        },
    );
    c.send(&rp).await;
    let a = c.asdu().await;
    assert_eq!((a.cot.cause, a.cot.negative), (Cause::ActivationCon, true));
    // requests are counted on the device served
    wait(
        "requests counted",
        || matches!(val(&h, "s1/d1/requests"), Some(Value::UInt(n)) if n > 0),
    )
    .await;
    h.stop().await;
}

/// An execute of the single command 200 of station 5.
fn execute(on: bool, test: bool) -> Asdu {
    let mut cot = Cot::new(Cause::Activation, 0);
    cot.test = test;
    Asdu::single(
        TypeId::CScNa1,
        cot,
        5,
        Object {
            ioa: 200,
            element: Element::SingleCmd {
                on,
                qu: 0,
                select: false,
            },
            time: None,
        },
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_started_client_commands_and_a_test_command_sets_nothing() {
    let port = free_port();
    let points = map(&[("breaker", pt("single_command", 200, &[BY_CLIENT]))]);
    let served = map(&[("d1", dev(5, &[], points))]);
    let h = H::start(tree(port, &[], served, None)).await;
    wait("s1 connected", || {
        state(&h, "s1/d1").as_deref() == Some("connected")
    })
    .await;
    let mut c = Raw::connect(port).await;
    // before STARTDT: nothing is set, and no answer comes after it
    c.send(&execute(true, false)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(val(&h, "s1/d1/breaker"), None);
    c.start().await;
    // with the test bit: confirmed with it, nothing set
    c.send(&execute(true, true)).await;
    for cause in [Cause::ActivationCon, Cause::ActivationTerm] {
        let a = c.asdu().await;
        assert_eq!((a.cot.cause, a.cot.negative), (cause, false));
        assert!(a.cot.test, "{a:?}");
    }
    assert_eq!(val(&h, "s1/d1/breaker"), None);
    // a command in data transfer
    c.send(&execute(true, false)).await;
    let a = c.asdu().await;
    assert_eq!((a.cot.cause, a.cot.test), (Cause::ActivationCon, false));
    assert_eq!(val(&h, "s1/d1/breaker"), Some(Value::Bool(true)));
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_beyond_loopback_warns() {
    let port = free_port();
    let h = H::start(tree(
        port,
        &[("listen_host", Value::from("0.0.0.0"))],
        map(&[]),
        None,
    ))
    .await;
    wait("s1 connected", || {
        state(&h, "s1").as_deref() == Some("connected")
    })
    .await;
    let (_, m) = h.meta("s1/status").await;
    assert!(format!("{m:?}").contains("no authentication"), "{m:?}");
    h.stop().await;
}
