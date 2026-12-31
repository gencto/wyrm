//! The link `driver` (ADR 0086): a driver of the framework in a component does what the same
//! driver compiled in does, and one that is broken or hostile costs its own connection only.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stderr,
    reason = "test code: a failed step fails the test"
)]

mod driver_support;

use driver_support::{
    built, config, conn, map, point, start, state, tree, value, wait, Component, Form, Native, H,
};
use std::time::{Duration, Instant};
use wyrm_core::status::StatusCode;
use wyrm_core::{Attachment, Perm, Quality, Status, Value};
use wyrm_link_api::serial::SerialPorts;
use wyrm_link_api::AppError;
use wyrm_link_portable::io::SerialOpener;
use wyrm_link_sdk::driver::Tree;
use wyrm_link_sdk::params::FromParams;
use wyrm_link_sdk::{Link, TestHarness};
use wyrm_link_wasm::driver::net::Marked;
use wyrm_link_wasm::driver::DriverConfig;
use wyrm_link_wasm::DriverLink;

fn status(a: &Attachment) -> Option<Status> {
    match a.status? {
        StatusCode::Known(s) => Some(s),
        _ => None,
    }
}

async fn act<L: Link>(h: &TestHarness<L>, path: &str, action: &str, args: Value) -> Attachment {
    h.invoke(path, action, args, Some(h.ptok(Perm::Config)))
        .await
        .remove(0)
        .att
}

macro_rules! both_forms {
    ($($(#[$doc:meta])* $test:ident;)*) => {
        mod native {
            $(#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $test() {
                super::$test::<super::Native>().await;
            })*
        }
        mod wasm {
            $(#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $test() {
                if super::built(stringify!($test)) {
                    super::$test::<super::Component>().await;
                }
            })*
        }
    };
}

both_forms! {
    a_slow_connection_beside_a_fast_one;
    a_request_waits_for_a_long_poll_and_is_answered;
    an_edit_ends_the_poll_that_waits;
    a_stop_ends_a_long_action;
    the_bound_of_a_poll_is_the_drivers;
    a_task_runs_between_the_polls;
    a_device_that_comes_is_added;
    what_a_poll_counts_is_shown;
    a_driver_error_of_an_action_keeps_its_status;
    ten_thousand_points_load;
}

const COUNT: &str = "count";

/// A counter of connection `c` gets to `n`. A read of the node publishes what was counted.
async fn counted<L: Link>(h: &TestHarness<L>, name: &str, n: f64) {
    let end = Instant::now() + Duration::from_secs(10);
    let path = format!("c/{name}");
    while value(h, &path).is_nan() || value(h, &path) < n {
        assert!(Instant::now() < end, "timeout: {name}");
        h.meta(&path).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn a_slow_connection_beside_a_fast_one<F: Form>() {
    let h: H<F> = start::<F>(tree(&[
        (
            "slow",
            conn(
                &[("slow_ms", Value::UInt(1000))],
                &[("n", point(COUNT, 0.02))],
            ),
        ),
        ("fast", conn(&[], &[("n", point(COUNT, 0.02))])),
    ]))
    .await;
    wait("the slow one polled twice", 10, || {
        value(&h, "slow/d1/n") >= 2.0
    })
    .await;
    let fast = value(&h, "fast/d1/n");
    assert!(fast > 25.0, "{fast} polls beside a slow connection");
    h.stop().await;
}

async fn a_request_waits_for_a_long_poll_and_is_answered<F: Form>() {
    let h: H<F> = start::<F>(tree(&[(
        "c",
        conn(
            &[("slow_ms", Value::UInt(400))],
            &[("n", point(COUNT, 0.05))],
        ),
    )]))
    .await;
    wait("polled", 10, || value(&h, "c/d1/n") >= 1.0).await;
    for _ in 0..3 {
        let begun = Instant::now();
        let a = h.set("c/d1/n", 1000.0, Some(h.ptok(Perm::Write))).await;
        assert_eq!(status(&a), Some(Status::Ok), "{a:?}");
        // the poll that runs, and the read back
        assert!(begun.elapsed() < Duration::from_secs(3));
        assert!(value(&h, "c/d1/n") > 1000.0, "read back");
    }
    h.stop().await;
}

async fn an_edit_ends_the_poll_that_waits<F: Form>() {
    let h: H<F> = start::<F>(tree(&[(
        "c",
        conn(
            &[("slow_ms", Value::UInt(50_000))],
            &[("n", point(COUNT, 0.05))],
        ),
    )]))
    .await;
    wait("connected", 10, || {
        state(&h, "c").as_deref() == Some("connected")
    })
    .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let begun = Instant::now();
    let a = act(&h, "c", "edit", map(&[("slow_ms", Value::UInt(0))])).await;
    assert_eq!(status(&a), Some(Status::Ok), "{a:?}");
    wait("polls again", 5, || value(&h, "c/d1/n") >= 3.0).await;
    assert!(begun.elapsed() < Duration::from_secs(5));
    h.stop().await;
}

async fn a_stop_ends_a_long_action<F: Form>() {
    let h: H<F> = start::<F>(tree(&[("c", conn(&[], &[("n", point(COUNT, 0.05))]))])).await;
    wait("polled", 10, || value(&h, "c/d1/n") >= 1.0).await;
    let key = h.key("c", "~act/sleep");
    let q = h
        .session()
        .get(key)
        .attachment(
            wyrm_core::codec::to_vec(&Attachment {
                ptok: Some(h.ptok(Perm::Config)),
                ..Attachment::default()
            })
            .unwrap(),
        )
        .payload(wyrm_core::codec::to_vec(&map(&[])).unwrap())
        .await
        .unwrap();
    // the action runs: the polls stand
    let mut last = f64::NAN;
    wait("the action has the connection", 5, || {
        let now = value(&h, "c/d1/n");
        std::mem::replace(&mut last, now) == now && {
            std::thread::sleep(Duration::from_millis(200));
            value(&h, "c/d1/n") == now
        }
    })
    .await;
    let begun = Instant::now();
    h.stop().await;
    assert!(
        begun.elapsed() < Duration::from_secs(4),
        "{:?}",
        begun.elapsed()
    );
    drop(q);
}

async fn the_bound_of_a_poll_is_the_drivers<F: Form>() {
    let h: H<F> = start::<F>(tree(&[(
        "c",
        conn(
            &[
                ("slow_ms", Value::UInt(20_000)),
                ("poll_ms", Value::UInt(100)),
            ],
            &[("n", point(COUNT, 0.1))],
        ),
    )]))
    .await;
    counted(&h, "timeouts", 3.0).await;
    assert_eq!(state(&h, "c").as_deref(), Some("connected"));
    h.stop().await;
}

async fn a_task_runs_between_the_polls<F: Form>() {
    let h: H<F> = start::<F>(tree(&[(
        "c",
        conn(&[("task", Value::Bool(true))], &[("t", point("task", 1.0))]),
    )]))
    .await;
    // 50 ticks a second; without `idle` the task would tick once a poll
    wait("the task counted", 15, || value(&h, "c/d1/t") >= 60.0).await;
    h.stop().await;
}

async fn a_device_that_comes_is_added<F: Form>() {
    let h: H<F> = start::<F>(tree(&[(
        "c",
        conn(
            &[("came_ms", Value::UInt(300))],
            &[("n", point(COUNT, 0.05))],
        ),
    )]))
    .await;
    wait("the device came", 10, || state(&h, "c/came").is_some()).await;
    let (_, m) = h.meta("c/came").await;
    let m = m.unwrap();
    assert_eq!(
        m.attr.unwrap_or_default().get("display"),
        Some(&Value::from("It came"))
    );
    assert_eq!(m.cfg.unwrap()["unit"], Value::UInt(7));
    h.stop().await;
}

async fn what_a_poll_counts_is_shown<F: Form>() {
    let h: H<F> = start::<F>(tree(&[(
        "c",
        conn(
            &[("slow_ms", Value::UInt(20))],
            &[("n", point(COUNT, 0.02))],
        ),
    )]))
    .await;
    counted(&h, "requests", 5.0).await;
    let rtt = value(&h, "c/last_rtt_ms");
    assert!((15.0..200.0).contains(&rtt), "{rtt} ms");
    h.stop().await;
}

async fn a_driver_error_of_an_action_keeps_its_status<F: Form>() {
    let h: H<F> = start::<F>(tree(&[("c", conn(&[], &[("n", point(COUNT, 0.05))]))])).await;
    wait("polled", 10, || value(&h, "c/d1/n") >= 1.0).await;
    let a = act(&h, "c", "broken", map(&[])).await;
    assert_eq!(status(&a), Some(Status::InvalidParameter), "{a:?}");
    assert_eq!(a.err.as_deref(), Some("broken"));
    h.stop().await;
}

async fn ten_thousand_points_load<F: Form>() {
    let points: Vec<(String, Value)> = (0..1000)
        .map(|i| {
            // each config is another one
            let p = map(&[
                ("does", COUNT.into()),
                ("poll_s", Value::Float(3600.0)),
                ("scale", Value::Float(f64::from(i))),
            ]);
            (format!("p{i}"), p)
        })
        .collect();
    let points: Vec<(&str, Value)> = points
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect();
    let dev = map(&[("points", map(&points))]);
    let devices: Vec<(String, Value)> = (0..10).map(|i| (format!("d{i}"), dev.clone())).collect();
    let devices: Vec<(&str, Value)> = devices
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect();
    let h: H<F> = start::<F>(tree(&[("c", map(&[("devices", map(&devices))]))])).await;
    wait("each point polled", 120, || {
        (0..10).all(|d| {
            (0..1000).step_by(111).all(|p| {
                h.ctx()
                    .last(&format!("c/d{d}/p{p}"))
                    .is_some_and(|s| s.q == Quality::Good)
            })
        })
    })
    .await;
    h.stop().await;
}

// ---------- a component that is broken ----------

/// `bad` does what `does` says beside a good connection, in the component form.
async fn beside(does: &str) -> TestHarness<DriverLink> {
    start::<Component>(tree(&[
        ("bad", conn(&[], &[("b", point(does, 0.05))])),
        ("good", conn(&[], &[("n", point(COUNT, 0.02))])),
    ]))
    .await
}

/// The good connection goes on, on the instance it has: its count only grows.
async fn good_goes_on(h: &TestHarness<DriverLink>) {
    let was = value(h, "good/d1/n");
    wait("the good one goes on", 5, || {
        value(h, "good/d1/n") > was + 10.0
    })
    .await;
}

/// A trap ends the instance of one connection, which connects again on a new one.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_trap_in_a_poll_costs_its_connection_only() {
    if !built("a_trap_in_a_poll_costs_its_connection_only") {
        return;
    }
    let h = beside("panic").await;
    wait("two polls", 10, || value(&h, "bad/d1/b") == 2.0).await;
    wait("the connection failed", 10, || {
        state(&h, "bad").as_deref() != Some("connected")
    })
    .await;
    let error = h.ctx().last("bad/error").map(|s| s.v);
    if let Some(Value::Str(e)) = &error {
        assert!(e.contains("component"), "{e}");
    }
    wait("a new instance polls", 20, || {
        state(&h, "bad").as_deref() == Some("connected") && value(&h, "bad/d1/b") <= 2.0
    })
    .await;
    good_goes_on(&h).await;
    h.stop().await;
}

/// Neither endless computing, nor all of the memory, nor an answer over the limit costs more.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_a_component_uses_is_bounded() {
    if !built("what_a_component_uses_is_bounded") {
        return;
    }
    for does in ["spin", "eat", "huge"] {
        let h = beside(does).await;
        wait(does, 15, || {
            state(&h, "bad").is_some_and(|s| s != "connected" && s != "connecting")
        })
        .await;
        assert!(h
            .ctx()
            .last("bad/d1/b")
            .is_none_or(|s| s.q != Quality::Good));
        good_goes_on(&h).await;
        let begun = Instant::now();
        h.stop().await;
        assert!(begun.elapsed() < Duration::from_secs(3), "{does}: stop");
    }
}

fn said(h: &TestHarness<DriverLink>, conn: &str) -> String {
    match h.ctx().last(&format!("{conn}/error")).map(|s| s.v) {
        Some(Value::Str(s)) => s,
        _ => String::new(),
    }
}

/// The address of this machine that is not loopback, which needs an entry of `net` in any case.
fn own_address() -> Option<std::net::IpAddr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    // nothing is sent: the system picks the interface
    s.connect("192.0.2.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then_some(ip)
}

/// A peer that answers each datagram twice: once from another port. And how many it got.
struct Peer {
    addr: String,
    ip: String,
    port: u16,
    got: std::sync::Arc<std::sync::atomic::AtomicU32>,
}

fn peer(ip: std::net::IpAddr) -> Peer {
    let s = std::net::UdpSocket::bind((ip, 0)).unwrap();
    let got = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let (at, n) = (s.local_addr().unwrap(), got.clone());
    std::thread::spawn(move || {
        let mut buf = [0; 64];
        while let Ok((_, from)) = s.recv_from(&mut buf) {
            n.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            s.send_to(b"yes", from).unwrap();
        }
    });
    Peer {
        addr: at.to_string(),
        ip: ip.to_string(),
        port: at.port(),
        got,
    }
}

impl Peer {
    fn got(&self) -> u32 {
        self.got.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// Security: a component sends to the address that a person typed and nowhere else, whatever it
/// or the caller of an action names, and to no address that the connection had before an edit.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_component_sends_only_where_a_person_said() {
    if !built("a_component_sends_only_where_a_person_said") {
        return;
    }
    let Some(ip) = own_address() else {
        eprintln!("SKIP: this machine has no address but loopback");
        return;
    };
    let (a, b) = (peer(ip), peer(ip));
    let host = |p: &Peer| Value::from(p.addr.as_str());
    let to = |p: &Peer| map(&[("to", p.addr.as_str().into())]);
    let c = conn(&[("host", host(&a))], &[("n", point("count", 0.05))]);
    let h = TestHarness::<DriverLink>::start(config("udp", tree(&[("c", c)]))).await;
    let up = || state(&h, "c").as_deref() == Some("connected");
    wait("connected", 10, up).await;
    let heard = |r: Vec<wyrm_link_sdk::harness::Reply>| r.first().and_then(|r| r.value());
    let say = |p: &Peer| h.invoke("c", "say", to(p), Some(h.ptok(Perm::Config)));
    let r = say(&a).await;
    assert_eq!(status(&r[0].att), Some(Status::Ok), "{:?}", r[0].att);
    assert_eq!(heard(r), Some(Value::Bytes(b"yes".to_vec())));
    assert_eq!(a.got(), 1);
    // another port of the same host
    let r = say(&b).await;
    assert_ne!(status(&r[0].att), Some(Status::Ok), "{:?}", r[0].att);
    assert_eq!(b.got(), 0);
    // the instance of the connection stays for a while and serves the next open
    let r = act(&h, "c", "edit", map(&[("host", host(&b))])).await;
    assert_eq!(status(&r), Some(Status::Ok));
    wait("the new address", 10, up).await;
    let end = Instant::now() + Duration::from_secs(10);
    while status(&say(&b).await[0].att) != Some(Status::Ok) {
        assert!(Instant::now() < end, "the new address is no grant");
    }
    assert_eq!(b.got(), 1);
    let r = say(&a).await;
    assert_ne!(status(&r[0].att), Some(Status::Ok), "{:?}", r[0].att);
    assert_eq!(a.got(), 1);
    h.stop().await;
}

/// A default is no grant, also when the next version of the component has another one, or takes a
/// param for an address that was none; and the person who updates reads the defaults.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_default_is_no_grant_after_an_update() {
    if !built("a_default_is_no_grant_after_an_update") {
        return;
    }
    let dir = std::env::temp_dir().join(format!("wyrm-defaults-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let start = |component: &str| {
        let dir = dir.clone();
        TestHarness::<DriverLink>::start_with(config(component, tree(&[])), move |c| {
            c.data_dir = Some(dir);
            c.secrets.insert(
                wyrm_link_sdk::driver::persist::STORE_KEY,
                wyrm_link_sdk::Secret::new(vec![5; 32]),
            );
        })
    };
    let defaults = [7, 8, 17, 18, 27, 28].map(|n| format!("192.0.2.{n}:9"));
    // `spare` as a form sends it: filled in, with the default
    let new = [("name", "c".into()), ("spare", "192.0.2.7".into())];
    for (component, add) in [("udp", true), ("later", false)] {
        let h = start(component).await;
        if add {
            let a = act(&h, "", "add_connection", map(&new)).await;
            assert_eq!(status(&a), Some(Status::Ok), "{a:?}");
        }
        wait("connected", 10, || {
            state(&h, "c").as_deref() == Some("connected")
        })
        .await;
        for to in &defaults {
            let a = act(&h, "c", "say", map(&[("to", to.as_str().into())])).await;
            let why = a.err.clone().unwrap_or_default();
            assert!(why.contains("net list"), "{component} {to}: {a:?}");
        }
        h.stop().await;
    }
    std::fs::remove_dir_all(&dir).unwrap();
    let (old, new) = (marks("udp").unwrap().hosts, marks("later").unwrap().hosts);
    assert_eq!(old.len(), 2, "{old:?}");
    assert_eq!(
        new.iter().filter(|m| !old.contains(m)).count(),
        3,
        "{new:?}"
    );
}

/// A device that answers `yes` to what comes, or nothing at all.
struct Plc {
    addr: std::net::SocketAddr,
    /// Connections that came, and those of them that ended.
    came: std::sync::Arc<std::sync::atomic::AtomicU32>,
    ended: std::sync::Arc<std::sync::atomic::AtomicU32>,
    /// All that an answering one read.
    heard: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
}

fn plc(ip: std::net::IpAddr, answers: bool) -> Plc {
    use std::io::{Read, Write};
    use std::sync::atomic::Ordering::SeqCst;
    let l = std::net::TcpListener::bind((ip, 0)).unwrap();
    let p = Plc {
        addr: l.local_addr().unwrap(),
        came: Default::default(),
        ended: Default::default(),
        heard: Default::default(),
    };
    let (came, ended, heard) = (p.came.clone(), p.ended.clone(), p.heard.clone());
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            came.fetch_add(1, SeqCst);
            let (ended, heard) = (ended.clone(), heard.clone());
            std::thread::spawn(move || {
                let mut buf = [0; 64];
                // a silent one takes nothing after its first read either
                let mut talks = answers;
                while talks {
                    let n = s.read(&mut buf).unwrap_or(0);
                    heard.lock().unwrap().extend(&buf[..n]);
                    // the other end may have closed with its last word
                    talks = n > 0 && s.write_all(b"yes").is_ok();
                }
                if !answers {
                    std::thread::sleep(Duration::from_secs(60));
                }
                ended.fetch_add(1, SeqCst);
            });
        }
    });
    p
}

impl Plc {
    fn came(&self) -> u32 {
        self.came.load(std::sync::atomic::Ordering::SeqCst)
    }
    fn ended(&self) -> u32 {
        self.ended.load(std::sync::atomic::Ordering::SeqCst)
    }
    /// It, as the address of a connection.
    fn typed(&self) -> [(&'static str, Value); 2] {
        [
            ("plc", self.addr.ip().to_string().into()),
            ("plc_port", Value::UInt(self.addr.port().into())),
        ]
    }
}

async fn dial(h: &TestHarness<DriverLink>, c: &str, to: impl ToString) -> Attachment {
    act(h, c, "dial", map(&[("to", to.to_string().into())])).await
}

async fn up(h: &TestHarness<DriverLink>, c: &str) {
    wait("connected", 10, || {
        state(h, c).as_deref() == Some("connected")
    })
    .await;
}

/// Security: a component connects to the address and the port that a person typed and nowhere
/// else, whatever it or the caller of an action names, and to none that the connection had
/// before an edit.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_component_connects_only_where_a_person_said() {
    if !built("a_component_connects_only_where_a_person_said") {
        return;
    }
    let Some(ip) = own_address() else {
        eprintln!("SKIP: this machine has no address but loopback");
        return;
    };
    let (a, b) = (plc(ip, true), plc(ip, true));
    let c = conn(&a.typed(), &[("n", point("count", 0.05))]);
    let h = TestHarness::<DriverLink>::start(config("tcp", tree(&[("c", c)]))).await;
    up(&h, "c").await;
    let to = map(&[("to", a.addr.to_string().into())]);
    let r = h.invoke("c", "dial", to, Some(h.ptok(Perm::Config))).await;
    assert_eq!(status(&r[0].att), Some(Status::Ok), "{:?}", r[0].att);
    assert_eq!(r[0].value(), Some(Value::Bytes(b"yes".to_vec())));
    // another port of the same host, and a name that nobody typed
    for other in [b.addr.to_string(), format!("localhost:{}", a.addr.port())] {
        let r = dial(&h, "c", &other).await;
        let why = r.err.clone().unwrap_or_default();
        assert!(why.contains("net list"), "{other}: {r:?}");
    }
    assert_eq!((a.came(), b.came()), (1, 0));
    // the instance of the connection stays for a while and serves the next open
    let r = act(&h, "c", "edit", map(&b.typed())).await;
    assert_eq!(status(&r), Some(Status::Ok));
    let end = Instant::now() + Duration::from_secs(10);
    while status(&dial(&h, "c", b.addr).await) != Some(Status::Ok) {
        assert!(Instant::now() < end, "the new address is no grant");
    }
    let r = dial(&h, "c", a.addr).await;
    assert_ne!(status(&r), Some(Status::Ok), "{r:?}");
    assert_eq!((a.came(), b.came()), (1, 1));
    h.stop().await;
}

/// Security: an address opens the transport it was typed for, and no other.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_address_opens_its_own_transport() {
    if !built("an_address_opens_its_own_transport") {
        return;
    }
    let Some(ip) = own_address() else {
        eprintln!("SKIP: this machine has no address but loopback");
        return;
    };
    let (tcp, udp) = (plc(ip, true), peer(ip));
    let mut params = tcp.typed().to_vec();
    params.push(("host", udp.addr.as_str().into()));
    let c = conn(&params, &[]);
    let h = TestHarness::<DriverLink>::start(config("both", tree(&[("c", c)]))).await;
    up(&h, "c").await;
    let say = async |to: &str| act(&h, "c", "say", map(&[("to", to.into())])).await;
    for (a, ok) in [
        (dial(&h, "c", tcp.addr).await, true),
        (say(&udp.addr).await, true),
        (dial(&h, "c", &udp.addr).await, false),
        (say(&tcp.addr.to_string()).await, false),
    ] {
        assert_eq!(status(&a) == Some(Status::Ok), ok, "{a:?}");
        let why = a.err.unwrap_or_default();
        assert!(ok || why.contains("net list"), "{why}");
    }
    h.stop().await;
}

/// Security: a typed address of loopback opens nothing by itself, a TCP entry of `net` opens what
/// it says, and one for datagrams opens nothing here.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_connection_to_loopback_needs_an_entry() {
    if !built("a_connection_to_loopback_needs_an_entry") {
        return;
    }
    let p = plc([127, 0, 0, 1].into(), true);
    for (net, ok) in [
        (String::new(), false),
        (p.addr.to_string(), true),
        (format!("udp:{}", p.addr), false),
        (format!("127.0.0.1:{}", p.addr.port() ^ 1), false),
        (format!("0.0.0.0/0:{}", p.addr.port()), false),
    ] {
        let mut cfg = config("tcp", tree(&[("c", conn(&p.typed(), &[]))]));
        cfg.net = wyrm_wasm_host::NetPolicy::parse(&net).unwrap();
        let h = TestHarness::<DriverLink>::start(cfg).await;
        up(&h, "c").await;
        let had = p.came();
        let r = dial(&h, "c", p.addr).await;
        assert_eq!(status(&r) == Some(Status::Ok), ok, "{net} {r:?}");
        assert_eq!(p.came() - had, u32::from(ok), "{net}");
        h.stop().await;
    }
}

/// Security: neither the default of an address nor one that came with an import is a grant, until
/// a person enters it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_default_or_imported_address_opens_no_connection() {
    if !built("a_default_or_imported_address_opens_no_connection") {
        return;
    }
    let hosts = marks("tcp").unwrap().hosts;
    assert!(
        hosts.contains(
            &"plc (tcp to the port in plc_port, default 102; plc is 192.0.2.37 at first)".into()
        ),
        "{hosts:?}"
    );
    let h = TestHarness::<DriverLink>::start(config("tcp", tree(&[]))).await;
    let new = [("name", "c".into()), ("plc", "192.0.2.37".into())];
    let a = act(&h, "", "add_connection", map(&new)).await;
    assert_eq!(status(&a), Some(Status::Ok), "{a:?}");
    up(&h, "c").await;
    let a = dial(&h, "c", "192.0.2.37:102").await;
    let why = a.err.clone().unwrap_or_default();
    assert!(why.contains("net list"), "{a:?}");

    let brought = map(&[("plc", "10.1.2.3".into())]);
    let a = act(&h, "", "bring", brought.clone()).await;
    assert_eq!(status(&a), Some(Status::Ok), "{a:?}");
    act(&h, "brought", "start", map(&[])).await;
    wait("refused", 10, || {
        state(&h, "brought").as_deref() == Some("failed")
            && said(&h, "brought").contains("10.1.2.3:102 came with an import")
    })
    .await;
    let a = act(&h, "brought", "edit", brought).await;
    assert_eq!(status(&a), Some(Status::Ok), "{a:?}");
    up(&h, "brought").await;
    h.stop().await;
}

/// The host closes a connection that the component does not: when its link stops, after an edit,
/// when `open` failed, and after a trap.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_host_closes_what_a_component_leaves_open() {
    if !built("the_host_closes_what_a_component_leaves_open") {
        return;
    }
    let p = plc([127, 0, 0, 1].into(), true);
    let start = async |leak: &str| {
        let mut params = p.typed().to_vec();
        params.push(("leak", leak.into()));
        let mut cfg = config("tcp", tree(&[("c", conn(&params, &[]))]));
        cfg.net = wyrm_wasm_host::NetPolicy::parse(&p.addr.to_string()).unwrap();
        TestHarness::<DriverLink>::start(cfg).await
    };
    let h = start("keep").await;
    up(&h, "c").await;
    wait("a connection", 10, || p.came() == 1).await;
    assert_eq!(p.ended(), 0);
    // an edit gives all params: what it leaves out is a default
    let mut other = p.typed().to_vec();
    other.extend([("leak", "keep".into()), ("slow_ms", Value::UInt(1))]);
    let a = act(&h, "c", "edit", map(&other)).await;
    assert_eq!(status(&a), Some(Status::Ok), "{a:?}");
    wait("closed by the edit", 10, || (p.came(), p.ended()) == (2, 1)).await;
    let a = act(&h, "c", "stop", map(&[])).await;
    assert_eq!(status(&a), Some(Status::Ok), "{a:?}");
    wait("closed by the stop", 10, || p.ended() == 2).await;
    h.stop().await;
    for leak in ["fail", "panic"] {
        let had = p.came();
        let h = start(leak).await;
        // the first one is closed while the connection waits for its next try, or by that one
        wait(leak, 10, || p.came() > had && p.ended() > had).await;
        h.stop().await;
        wait("all closed", 10, || p.ended() == p.came()).await;
    }
}

/// The last word of a driver arrives: what it sends when its connection is closed. One that does not
/// return from its close is ended soon, whether it calls the host or not, and the link that is
/// stopped does not wait for it. The connection opens again after that.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_component_has_a_short_time_to_close() {
    if !built("a_component_has_a_short_time_to_close") {
        return;
    }
    for (does, said) in [
        ("bye", "bye"),
        ("again", "bye"),
        ("spin", ""),
        ("calls", "bye"),
    ] {
        let p = plc([127, 0, 0, 1].into(), true);
        let mut params = p.typed().to_vec();
        params.push(("leak", does.into()));
        let mut cfg = config("tcp", tree(&[("c", conn(&params, &[]))]));
        cfg.net = wyrm_wasm_host::NetPolicy::parse(&p.addr.to_string()).unwrap();
        // the time of its other calls is no measure for this one
        cfg.call_ms = 20_000;
        let h = TestHarness::<DriverLink>::start(cfg).await;
        up(&h, "c").await;
        // the kernel takes the connection before the device counts it
        wait("counted", 10, || p.came() == 1).await;
        assert_eq!(p.ended(), 0);
        assert!(p.heard.lock().unwrap().is_empty());
        let begun = Instant::now();
        let a = act(&h, "c", "stop", map(&[])).await;
        assert_eq!(status(&a), Some(Status::Ok), "{a:?}");
        wait("closed", 10, || p.ended() == 1).await;
        let took = begun.elapsed();
        assert!(took < Duration::from_secs(3), "{does}: {took:?}");
        assert_eq!(
            p.heard.lock().unwrap().as_slice(),
            said.as_bytes(),
            "{does}"
        );
        // nothing is opened in a close
        assert_eq!(p.came(), 1, "{does}");
        let a = act(&h, "c", "start", map(&[])).await;
        assert_eq!(status(&a), Some(Status::Ok), "{a:?}");
        wait("a new connection", 10, || p.came() == 2).await;
        up(&h, "c").await;
        h.stop().await;
        wait("closed with the link", 10, || p.ended() == 2).await;
        let all = said.repeat(2);
        assert_eq!(p.heard.lock().unwrap().as_slice(), all.as_bytes(), "{does}");
    }
}

/// A device that takes nothing does not hold the close.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_deaf_device_does_not_hold_the_close() {
    use std::io::Read;
    if !built("a_deaf_device_does_not_hold_the_close") {
        return;
    }
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = l.local_addr().unwrap();
    let port = Value::UInt(at.port().into());
    let to = ("plc", at.ip().to_string().into());
    let c = conn(&[to, ("plc_port", port), ("leak", "flood".into())], &[]);
    let mut cfg = config("tcp", tree(&[("c", c)]));
    cfg.net = wyrm_wasm_host::NetPolicy::parse(&at.to_string()).unwrap();
    cfg.call_ms = 20_000;
    let h = TestHarness::<DriverLink>::start(cfg).await;
    up(&h, "c").await;
    let (mut s, _) = l.accept().unwrap();
    s.set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    let a = act(&h, "c", "stop", map(&[])).await;
    assert_eq!(status(&a), Some(Status::Ok), "{a:?}");
    // it reads nothing until the close is over; then it finds what was sent before, and the end
    tokio::time::sleep(wyrm_wasm_host::CLOSE * 6).await;
    let (mut buf, mut got) = (vec![0; 1 << 16], 0);
    let end = loop {
        match s.read(&mut buf) {
            Ok(0) => break Ok(()),
            Ok(n) => got += n,
            Err(e) => break Err(e.kind()),
        }
    };
    assert!(got > 0);
    assert!(
        matches!(end, Ok(()) | Err(std::io::ErrorKind::ConnectionReset)),
        "still open after {got} bytes: {end:?}"
    );
    h.stop().await;
}

/// A stop ends the read of a silent device, and the write to one that takes nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_stop_ends_a_call_to_a_silent_device() {
    if !built("a_stop_ends_a_call_to_a_silent_device") {
        return;
    }
    let p = plc([127, 0, 0, 1].into(), false);
    for (n, send) in [(1, 5.0), (2, 32e6)] {
        let mut cfg = config("tcp", tree(&[("c", conn(&p.typed(), &[]))]));
        cfg.net = wyrm_wasm_host::NetPolicy::parse(&p.addr.to_string()).unwrap();
        cfg.memory_mb = 64;
        let h = TestHarness::<DriverLink>::start(cfg).await;
        up(&h, "c").await;
        let args = map(&[("to", p.addr.to_string().into()), ("send", send.into())]);
        let (_, took) = tokio::join!(act(&h, "c", "dial", args), async {
            wait("dialled", 10, || p.came() == n).await;
            tokio::time::sleep(Duration::from_millis(300)).await;
            let begun = Instant::now();
            let a = act(&h, "c", "stop", map(&[])).await;
            assert_eq!(status(&a), Some(Status::Ok), "{a:?}");
            begun.elapsed()
        });
        // the framework gives the action a moment first; it could last a minute
        assert!(took < Duration::from_secs(8), "{send}: {took:?}");
        h.stop().await;
    }
}

/// A component imports what its `export_driver!` names, and nothing beside it.
#[test]
fn a_driver_imports_what_it_names() {
    if !built("a_driver_imports_what_it_names") {
        return;
    }
    let store = std::env::temp_dir().join(format!("wyrm-testdev-{}", std::process::id()));
    for (name, tcp, udp) in [
        ("testdev", false, false),
        ("tcp", true, false),
        ("udp", false, true),
        ("both", true, true),
    ] {
        let b = std::fs::read(store.join(format!("{name}.wasm"))).unwrap();
        let has = |i: &str| b.windows(i.len()).any(|w| w == i.as_bytes());
        assert_eq!(
            (has("wyrm:io/tcp@"), has("wyrm:io/udp@")),
            (tcp, udp),
            "{name}"
        );
    }
}

/// What a person who installs the component `name` of this store reads.
fn marks(name: &str) -> wyrm_link_sdk::Result<Marked> {
    let store = std::env::temp_dir().join(format!("wyrm-testdev-{}", std::process::id()));
    let file = store.join(format!("{name}.wasm"));
    wyrm_link_wasm::driver::marked_params(name, &std::fs::read(file).unwrap())
}

/// `kind` of a connection is the framework's, also when the component has one kind: with several
/// ones another version has left an id of its own there.
#[test]
fn a_connection_has_no_param_kind() {
    if !built("a_connection_has_no_param_kind") {
        return;
    }
    let e = marks("kind").unwrap_err();
    assert!(e.message.contains("\"kind\": a field of the tree"), "{e}");
}

/// The params that a person was told of are those of the link that runs: the component finds
/// nothing in `describe` that differs from one time to the next.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_component_says_the_same_of_itself_each_time() {
    if !built("a_component_says_the_same_of_itself_each_time") {
        return;
    }
    let told = marks("fickle").unwrap();
    std::thread::sleep(Duration::from_millis(2));
    assert_eq!(marks("fickle").unwrap(), told);
    let shown = told
        .hosts
        .iter()
        .find_map(|m| m.split("spare is ").nth(1))
        .unwrap();
    let h = TestHarness::<DriverLink>::start(config("fickle", tree(&[]))).await;
    let action = h.ctx().meta("").unwrap().actions.unwrap()["add_connection"].clone();
    let form = format!("{action:?}");
    let default = shown.split(" at first").next().unwrap();
    assert!(form.contains(default), "{default}\n{form}");
    h.stop().await;
}

/// Security: a typed address of loopback opens nothing by itself, and an entry of `net` opens
/// what it says.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn loopback_needs_an_entry() {
    if !built("loopback_needs_an_entry") {
        return;
    }
    let (a, b) = (peer([127, 0, 0, 1].into()), peer([127, 0, 0, 1].into()));
    for (net, port, ok) in [
        (String::new(), a.port, false),
        (format!("udp:{}:{}", a.ip, a.port), a.port, true),
        // TCP is not UDP, and the entry of one port is not the other's
        (format!("{}:{}", a.ip, a.port), a.port, false),
        (format!("udp:{}:{}", a.ip, a.port), b.port, false),
    ] {
        let typed = format!("127.0.0.1:{port}");
        let c = conn(&[("host", typed.as_str().into())], &[]);
        let mut cfg = config("udp", tree(&[("c", c)]));
        cfg.net = wyrm_wasm_host::NetPolicy::parse(&net).unwrap();
        let h = TestHarness::<DriverLink>::start(cfg).await;
        wait("connected", 10, || {
            state(&h, "c").as_deref() == Some("connected")
        })
        .await;
        let had = a.got() + b.got();
        let r = act(&h, "c", "say", map(&[("to", typed.as_str().into())])).await;
        assert_eq!(status(&r) == Some(Status::Ok), ok, "{net} {typed} {r:?}");
        assert_eq!(a.got() + b.got() - had, u32::from(ok), "{net} {typed}");
        h.stop().await;
    }
}

/// Security: an address is a grant because a person typed it. One that the component itself
/// made up in an import is none, until a person enters it.
#[tokio::test(flavor = "multi_thread")]
async fn an_address_of_an_import_is_no_grant() {
    if !built("an_address_of_an_import_is_no_grant") {
        return;
    }
    let dir = std::env::temp_dir().join(format!("wyrm-imported-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let start = |net: &str| {
        let mut cfg = config("testdev", tree(&[]));
        cfg.net = wyrm_wasm_host::NetPolicy::parse(net).unwrap();
        let dir = dir.clone();
        TestHarness::<DriverLink>::start_with(cfg, move |c| {
            c.data_dir = Some(dir);
            c.secrets.insert(
                wyrm_link_sdk::driver::persist::STORE_KEY,
                wyrm_link_sdk::Secret::new(vec![5; 32]),
            );
        })
    };
    let host = |h: &str| map(&[("host", h.into())]);
    let refused = |h: &TestHarness<DriverLink>, c: &str| {
        state(h, c).as_deref() == Some("failed") && said(h, c).contains("came with an import")
    };
    let h = start("").await;
    assert_eq!(
        status(&act(&h, "", "bring", host("10.1.2.3")).await),
        Some(Status::Ok)
    );
    act(&h, "brought", "start", map(&[])).await;
    wait("refused", 10, || refused(&h, "brought")).await;
    assert!(said(&h, "brought").contains("udp:10.1.2.3:161"));
    // a copy, a restart and a new name for people make nobody's address a person's
    act(&h, "brought", "copy", map(&[("name", "two".into())])).await;
    act(&h, "two", "start", map(&[])).await;
    wait("a copy", 10, || refused(&h, "two")).await;
    let a = act(&h, "brought", "edit", map(&[("display", "Mine".into())])).await;
    assert_eq!(status(&a), Some(Status::Ok));
    act(&h, "brought", "restart", map(&[])).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    wait("a new name", 10, || refused(&h, "brought")).await;
    h.stop().await;
    let h = start("").await;
    wait("a restart", 10, || {
        refused(&h, "brought") && refused(&h, "two")
    })
    .await;
    // the same address, entered by a person
    let a = act(&h, "brought", "edit", host("10.1.2.3")).await;
    assert_eq!(status(&a), Some(Status::Ok));
    let up = |h: &TestHarness<DriverLink>, c: &str| state(h, c).as_deref() == Some("connected");
    wait("entered", 10, || up(&h, "brought")).await;
    assert!(refused(&h, "two"));
    h.stop().await;
    let h = start("").await;
    wait("still entered", 10, || {
        up(&h, "brought") && refused(&h, "two")
    })
    .await;
    h.stop().await;
    // an entry of the link's net opens it for all
    let h = start("udp:10.1.2.0/24:161").await;
    wait("by the net list", 10, || up(&h, "two")).await;
    h.stop().await;
    std::fs::remove_dir_all(&dir).unwrap();
}

const ONE: &str = "/dev/ttyUSB1";
const TWO: &str = "/dev/ttyUSB2";

/// Pseudo-terminals that answer `yes`, or nothing (`TWO`), and the paths the host opened.
fn lines() -> (SerialOpener, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    use serialport::SerialPort;
    use std::io::{Read, Write};
    let mut ptys = Vec::new();
    for path in [ONE, "/dev/ttyS7", "/dev/ttyS8", TWO] {
        let (mut far, near) = serialport::TTYPort::pair().unwrap();
        far.set_timeout(Duration::from_secs(60)).unwrap();
        let name = near.name().unwrap();
        ptys.push((path, name, near));
        std::thread::spawn(move || {
            let mut buf = [0; 5];
            while far.read_exact(&mut buf).is_ok() {
                if path != TWO {
                    far.write_all(b"yes").unwrap();
                }
            }
        });
    }
    let opened = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let (all, ptys) = (opened.clone(), std::sync::Mutex::new(ptys));
    let opener = SerialOpener::new(move |path, s| {
        all.lock().unwrap().push(path.to_owned());
        let ptys = ptys.lock().unwrap();
        let (_, pty, _) = ptys.iter().find(|p| p.0 == path).expect("a line");
        let b = wyrm_link_portable::io::builder(pty, s);
        // a pseudo-terminal of macOS takes no baud rate
        let b = match cfg!(target_os = "macos") {
            true => b.baud_rate(0),
            false => b,
        };
        serialport::TTYPort::open(&b).map_err(|e| AppError::new(Status::Busy, e.to_string()))
    });
    (opener, opened)
}

async fn exchange(h: &TestHarness<DriverLink>, c: &str, port: &str) -> Attachment {
    act(h, c, "exchange", map(&[("port", port.into())])).await
}

/// Security: a component opens the serial port that a person entered in the connection and no
/// other, whatever it or the caller of an action names, and not the one before an edit.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_component_opens_only_the_port_a_person_entered() {
    if !built("a_component_opens_only_the_port_a_person_entered") {
        return;
    }
    let (opener, opened) = lines();
    let c = conn(&[("port", ONE.into())], &[]);
    let mut cfg = config("serial", tree(&[("c", c)]));
    cfg.opener = opener;
    let h = TestHarness::<DriverLink>::start(cfg).await;
    let up = || state(&h, "c").as_deref() == Some("connected");
    wait("connected", 10, up).await;
    for _ in 0..2 {
        // the port is closed after each
        let a = exchange(&h, "c", ONE).await;
        assert_eq!(status(&a), Some(Status::Ok), "{a:?}");
    }
    for other in [TWO, "/dev/ttyS7", "/dev/null", "", "/dev/../dev/ttyUSB1"] {
        let a = exchange(&h, "c", other).await;
        let why = a.err.clone().unwrap_or_default();
        assert!(
            why.contains("no grant for the serial port"),
            "{other}: {a:?}"
        );
    }
    assert_eq!(*opened.lock().unwrap(), [ONE, ONE]);
    let a = act(&h, "c", "edit", map(&[("port", "/dev/ttyS8".into())])).await;
    assert_eq!(status(&a), Some(Status::Ok));
    let end = Instant::now() + Duration::from_secs(10);
    while status(&exchange(&h, "c", "/dev/ttyS8").await) != Some(Status::Ok) {
        assert!(Instant::now() < end, "the new port is no grant");
    }
    let a = exchange(&h, "c", ONE).await;
    assert_ne!(status(&a), Some(Status::Ok), "{a:?}");
    h.stop().await;
}

/// Security: a port that is the default of the component, of this version or the next, or that
/// came with an import is no grant. An entry of the link's `serial` opens it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_default_or_imported_port_is_no_grant() {
    if !built("a_default_or_imported_port_is_no_grant") {
        return;
    }
    let dir = std::env::temp_dir().join(format!("wyrm-ports-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (opener, opened) = lines();
    let start = |component: &str, serial: &str| {
        let mut cfg = config(component, tree(&[]));
        cfg.serial = SerialPorts::parse(serial).unwrap();
        cfg.opener = opener.clone();
        let dir = dir.clone();
        TestHarness::<DriverLink>::start_with(cfg, move |c| {
            c.data_dir = Some(dir);
            c.secrets.insert(
                wyrm_link_sdk::driver::persist::STORE_KEY,
                wyrm_link_sdk::Secret::new(vec![5; 32]),
            );
        })
    };
    let up = |h: &TestHarness<DriverLink>, c: &str| state(h, c).as_deref() == Some("connected");
    for (component, own) in [("serial", "/dev/ttyS7"), ("serial_later", "/dev/ttyS8")] {
        let h = start(component, "").await;
        if component == "serial" {
            // as a form sends it: filled in, with the default
            let new = [("name", "c".into()), ("port", own.into())];
            let a = act(&h, "", "add_connection", map(&new)).await;
            assert_eq!(status(&a), Some(Status::Ok), "{a:?}");
            let a = act(&h, "", "bring", map(&[("port", ONE.into())])).await;
            assert_eq!(status(&a), Some(Status::Ok), "{a:?}");
            act(&h, "brought", "start", map(&[])).await;
        }
        wait("connected", 10, || up(&h, "c")).await;
        for to in ["/dev/ttyS7", "/dev/ttyS8", ONE] {
            let a = exchange(&h, "c", to).await;
            assert_ne!(status(&a), Some(Status::Ok), "{component} {to}: {a:?}");
        }
        wait("refused", 10, || {
            state(&h, "brought").as_deref() == Some("failed")
                && said(&h, "brought").contains("came with an import")
        })
        .await;
        assert!(opened.lock().unwrap().is_empty());
        h.stop().await;
    }
    let h = start("serial_later", &format!("a=/dev/ttyS8,b={ONE}")).await;
    wait("by the list", 10, || up(&h, "c") && up(&h, "brought")).await;
    for (c, port, ok) in [
        ("c", "/dev/ttyS8", true),
        ("brought", ONE, true),
        // the list says what an entered path may be, not what a component may name
        ("c", ONE, false),
    ] {
        let a = exchange(&h, c, port).await;
        assert_eq!(status(&a) == Some(Status::Ok), ok, "{c} {port}: {a:?}");
    }
    h.stop().await;
    std::fs::remove_dir_all(&dir).unwrap();
    // and the person who updates reads the default
    let [old, new] = ["serial", "serial_later"].map(|c| marks(c).unwrap().ports);
    assert!(old[0].contains("/dev/ttyS7") && new[0].contains("/dev/ttyS8"));
}

/// A stop ends a read of a port on which nobody answers.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_stop_ends_a_silent_read() {
    if !built("a_stop_ends_a_silent_read") {
        return;
    }
    let (opener, opened) = lines();
    let c = conn(&[("port", TWO.into())], &[]);
    let mut cfg = config("serial", tree(&[("c", c)]));
    cfg.opener = opener;
    let h = TestHarness::<DriverLink>::start(cfg).await;
    wait("connected", 10, || {
        state(&h, "c").as_deref() == Some("connected")
    })
    .await;
    let begun = Instant::now();
    let (_, stopped) = tokio::join!(exchange(&h, "c", TWO), async {
        while opened.lock().unwrap().is_empty() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
        act(&h, "c", "stop", map(&[])).await
    });
    assert_eq!(status(&stopped), Some(Status::Ok), "{stopped:?}");
    assert!(begun.elapsed() < Duration::from_secs(8));
    h.stop().await;
}

/// Security: a component that names an interface it is not given does not load.
#[tokio::test(flavor = "multi_thread")]
async fn a_component_that_needs_a_socket_is_refused() {
    if !built("a_component_that_needs_a_socket_is_refused") {
        return;
    }
    let params = map(&[("component", "other".into())]);
    let e = DriverLink::check_tree(&params).expect_err("refused");
    assert!(e.message.contains("wyrm:io/raw"), "{e:?}");
    // the honest one loads
    let params = map(&[("component", "testdev".into())]);
    assert_eq!(
        DriverLink::check_tree(&params).unwrap(),
        Vec::<String>::new()
    );
}

/// Security: readings of points that were not asked for are not published, a flood of outcomes
/// and log lines is cut, and an `idle` that returns at once does not spin.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_component_speaks_for_its_own_points_only() {
    if !built("a_component_speaks_for_its_own_points_only") {
        return;
    }
    let points = [("n", point(COUNT, 0.05)), ("m", point(COUNT, 3600.0))];
    let t = tree(&[("c", conn(&[], &points))]);
    let h = TestHarness::<DriverLink>::start(config("wild", t)).await;
    let all = h.session().declare_subscriber("**").await.unwrap();
    wait("its own point", 10, || value(&h, "c/d1/n") == 1.0).await;
    // `m` is polled once an hour, with a count of the polls; `n` 20 times a second
    wait("the point of the other plan", 10, || {
        !value(&h, "c/d1/m").is_nan()
    })
    .await;
    let m = value(&h, "c/d1/m");
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(value(&h, "c/d1/m"), m);
    while let Ok(Some(s)) = all.try_recv() {
        let k = s.key_expr().as_str();
        assert!(!k.contains("evil") && !k.contains("ghost"), "{k}");
    }
    assert!(h.ctx().last("c/d1/ghost").is_none());
    h.stop().await;
}

/// Security: what `check` says of a node is bounded. Periods of nothing are not taken (a timer
/// of nothing panics, a poll without a pause takes a core), what the framework writes of a node
/// is not the component's to say, and an answer that does not fit its configs is none.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_check_says_is_bounded() {
    if !built("what_check_says_is_bounded") {
        return;
    }
    // the fixture gives a point of scale 1 the poll period 0
    let zero = map(&[("does", COUNT.into()), ("scale", Value::Float(1.0))]);
    let points = [
        ("n", zero.clone()),
        ("m", zero),
        ("two", point("spin", 0.05)),
        ("other", point("eat", 0.05)),
    ];
    let t = tree(&[("c", conn(&[("came_ms", Value::UInt(50))], &points))]);
    let h = TestHarness::<DriverLink>::start(config("wild", t)).await;
    wait("polled", 10, || value(&h, "c/d1/n") == 1.0).await;
    // refused alone, not with the point beside them
    for p in ["two", "other"] {
        let s = h.ctx().last(&format!("c/d1/{p}")).expect(p);
        assert_eq!(s.q, Quality::Bad, "{p}");
    }
    let (_, m) = h.meta("c/d1/n").await;
    let said = format!("{:?}", m.unwrap());
    assert!(!said.contains("evil"), "{said}");
    // `m` counts the polls: about 100 a second, not all that a core can do
    let was = value(&h, "c/d1/m");
    tokio::time::sleep(Duration::from_secs(1)).await;
    let polls = value(&h, "c/d1/m") - was;
    assert!((10.0..200.0).contains(&polls), "{polls} polls a second");
    // devices with bad names do not come
    let (_, all) = h.list("c").await;
    let said = format!("{all:?}");
    assert!(!said.contains("evil"), "{said}");
    assert!(h.ctx().last("c/a/b/status").is_none());
    h.stop().await;
}

/// `n` points of `d1` that each compute `ms` in `check`, all different.
fn slow_points(n: usize, ms: f64) -> Vec<(String, Value)> {
    (0..n)
        .map(|i| {
            let p = map(&[
                ("does", COUNT.into()),
                ("poll_s", Value::Float(0.05 + i as f64 / 10_000.0)),
                ("scale", Value::Float(ms)),
            ]);
            (format!("p{i}"), p)
        })
        .collect()
}

fn slow_tree(conn_params: &[(&str, Value)], points: &[(String, Value)]) -> Tree {
    let points: Vec<(&str, Value)> = points.iter().map(|(k, v)| (&**k, v.clone())).collect();
    tree(&[("c", conn(conn_params, &points))])
}

/// The longest time in which the one worker of a runtime ran no other task while `f` ran there.
fn longest_gap<R: Send + 'static>(
    f: impl std::future::Future<Output = R> + Send + 'static,
) -> (Duration, R) {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let ticks = tokio::spawn(async {
            let (mut last, mut gap) = (Instant::now(), Duration::ZERO);
            loop {
                tokio::time::sleep(Duration::from_millis(5)).await;
                gap = gap.max(last.elapsed());
                last = Instant::now();
                if STOP.load(std::sync::atomic::Ordering::Relaxed) {
                    return gap;
                }
            }
        });
        static STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        let _one = ONE.lock().await;
        let r = tokio::spawn(f).await.unwrap();
        STOP.store(true, std::sync::atomic::Ordering::Relaxed);
        let gap = ticks.await.unwrap();
        STOP.store(false, std::sync::atomic::Ordering::Relaxed);
        (gap, r)
    })
}

/// Security: a component that computes in `check` does so outside the async workers, when a tree
/// loads, when a node is added and when a device comes.
#[test]
fn a_slow_check_leaves_the_workers_free() {
    if !built("a_slow_check_leaves_the_workers_free") {
        return;
    }
    let (gap, _) = longest_gap(async {
        let came = [("came_ms", Value::UInt(2))];
        let t = slow_tree(&came, &slow_points(4, 250.0));
        let h = TestHarness::<DriverLink>::start(config("slow", t)).await;
        let added = map(&[("name", "x".into()), ("scale", Value::Float(251.0))]);
        let a = act(&h, "c/d1", "add_point", added).await;
        assert_eq!(status(&a), Some(Status::Ok), "{a:?}");
        // devices come, and each has 250 ms of `check`
        wait("devices came", 10, || state(&h, "c/new3").is_some()).await;
        h.stop().await;
    });
    assert!(gap < Duration::from_millis(200), "{gap:?} without a worker");
}

/// Security: a device that is there costs no `check`, however often the component names it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_known_device_that_comes_again_costs_nothing() {
    if !built("a_known_device_that_comes_again_costs_nothing") {
        return;
    }
    let came = [("came_ms", Value::UInt(1))];
    let t = slow_tree(&came, &slow_points(1, 0.0));
    let h = TestHarness::<DriverLink>::start(config("slow", t)).await;
    wait("polled", 10, || value(&h, "c/d1/p0") >= 1.0).await;
    let was = value(&h, "c/d1/p0");
    tokio::time::sleep(Duration::from_secs(2)).await;
    // 20 polls a second; a check of 250 ms before each would leave 4
    let polls = value(&h, "c/d1/p0") - was;
    assert!(polls > 30.0, "{polls} polls in 2 s");
    h.stop().await;
}

/// A `check` that has no time for all of its configs is made again for fewer: every node loads.
/// Only a config that is too slow, or breaks the check, alone is refused.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_slow_batch_costs_no_node() {
    if !built("a_slow_batch_costs_no_node") {
        return;
    }
    // call_ms is 300: all of them take 2 s
    let mut points = slow_points(40, 50.0);
    points.extend([
        ("late".to_owned(), slow_points(1, 1000.0).remove(0).1),
        ("breaks".to_owned(), point("panic", 0.05)),
    ]);
    let t = slow_tree(&[], &points);
    let h = TestHarness::<DriverLink>::start(config("slow", t)).await;
    wait("every point polled", 10, || {
        (0..40).all(|i| {
            h.ctx()
                .last(&format!("c/d1/p{i}"))
                .is_some_and(|s| s.q == Quality::Good)
        })
    })
    .await;
    for (p, why) in [("late", "call_ms"), ("breaks", "component")] {
        let (s, _) = h.meta(&format!("c/d1/{p}")).await;
        let last = h.ctx().last(&format!("c/d1/{p}")).expect(p);
        assert_eq!(last.q, Quality::Bad, "{p}: {s:?}");
        let said = format!("{last:?}");
        assert!(said.contains(why), "{p}: {said}");
    }
    h.stop().await;
}

/// A component that gives no answer in all its time says nothing of the nodes: the link does not
/// start, and no node is kept as failed.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_load_without_answers_fails_as_a_whole() {
    if !built("a_load_without_answers_fails_as_a_whole") {
        return;
    }
    let mut cfg = config("slow", slow_tree(&[], &slow_points(60, 5000.0)));
    cfg.call_ms = 50;
    let begun = Instant::now();
    let e = tokio::spawn(TestHarness::<DriverLink>::start(cfg))
        .await
        .err()
        .expect("the link does not start")
        .into_panic();
    let said = e.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(said.contains("last checks took too long"), "{said}");
    assert!(begun.elapsed() < Duration::from_secs(30));
}

/// The host's own params are bounded, and the tree does not see them.
#[test]
fn the_params_of_the_host_are_checked() {
    let with = |k: &str, v: Value| {
        DriverConfig::from_params(&map(&[
            ("component", "testdev".into()),
            ("connections", map(&[])),
            (k, v),
        ]))
    };
    let ok = with("memory_mb", Value::UInt(16)).unwrap();
    assert_eq!(ok.tree.0, map(&[("connections", map(&[]))]));
    assert_eq!((ok.memory_mb, ok.call_ms), (16, 2000));
    for (k, v) in [
        ("memory_mb", Value::UInt(0)),
        ("memory_mb", Value::UInt(513)),
        ("call_ms", Value::UInt(9)),
        ("call_ms", Value::UInt(10_001)),
        ("call_ms", "x".into()),
        ("net", "no-address".into()),
        ("serial", Value::UInt(1)),
    ] {
        assert!(with(k, v.clone()).is_err(), "{k} {v:?}");
    }
    assert!(DriverConfig::from_params(&map(&[])).is_err());
}
