use std::io::Read;

use super::stream::DirectStream;
use super::*;
use crate::services::{CallState, RuntimeServices, SharedCall, MAX_RECV, MAX_SEND};
use crate::store::Store;
use wyrm_link_api::buffer::Services;

const LO: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

struct Bench {
    s: RuntimeServices,
    call: SharedCall,
    ready: mpsc::Receiver<Handle>,
    dropped: Arc<AtomicU64>,
    _rt: tokio::runtime::Runtime,
}

/// The services of a link with this `net` list; `serial` pairs open through `opener`.
fn bench(net: &str, serial: &str, opener: SerialOpener, uses: IoUse) -> Bench {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let call: SharedCall = Arc::new(Mutex::new(CallState {
        deadline: Some(Instant::now() + Duration::from_secs(10)),
        ..CallState::default()
    }));
    let (tx, ready) = mpsc::channel();
    let dropped = Arc::new(AtomicU64::new(0));
    let policy = NetPolicy::parse(net).unwrap();
    let s = {
        let _in = rt.enter();
        RuntimeServices::new(
            Arc::new(Mutex::new(Store::none())),
            Vec::new(),
            policy.clone(),
            call.clone(),
        )
        .with_io(IoSetup {
            policy,
            peers: Vec::new(),
            after: 0,
            serial: SerialPorts::parse(serial).unwrap(),
            opener,
            uses,
            dropped: dropped.clone(),
            ready: Some(Arc::new(move |h| {
                let _ = tx.send(h);
            })),
        })
    };
    Bench {
        s,
        call,
        ready,
        dropped,
        _rt: rt,
    }
}

fn udp(net: &str) -> Bench {
    bench(net, "", SerialOpener::default(), IoUse::ALL)
}

fn peer() -> (UdpSocket, u16) {
    let p = UdpSocket::bind("127.0.0.1:0").unwrap();
    p.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    let port = p.local_addr().unwrap().port();
    (p, port)
}

fn any() -> UdpOptions {
    UdpOptions::default()
}

fn status<T: std::fmt::Debug>(r: Result<T, AppError>) -> Status {
    r.unwrap_err().status
}

#[test]
fn a_datagram_goes_and_comes_back() {
    let (p, port) = peer();
    let mut b = udp(&format!("udp:127.0.0.1:{port}"));
    let s = b.s.udp_bind(&any()).unwrap();
    b.s.udp_send(s, LO, port, b"hello").unwrap();
    let mut buf = [0u8; 16];
    let (n, from) = p.recv_from(&mut buf).unwrap();
    assert_eq!(&buf[..n], b"hello");
    assert_eq!(b.s.udp_local_addr(s).unwrap().1, from.port());
    // nothing there: `None`, not an error; an empty datagram is one
    assert_eq!(b.s.udp_recv(s, 100, 0).unwrap(), None);
    p.send_to(b"", from).unwrap();
    let d = b.s.udp_recv(s, 100, 2000).unwrap().unwrap();
    assert_eq!((d.addr, d.port, d.data.len()), (LO, port, 0));
    // longer than asked for: marked, and the next datagram is whole
    p.send_to(b"0123456789", from).unwrap();
    p.send_to(b"0123", from).unwrap();
    let d = b.s.udp_recv(s, 4, 2000).unwrap().unwrap();
    assert_eq!((d.data.as_slice(), d.truncated), (&b"0123"[..], true));
    let d = b.s.udp_recv(s, 4, 2000).unwrap().unwrap();
    assert_eq!((d.data.as_slice(), d.truncated), (&b"0123"[..], false));
    // a send works after a receive that did not wait
    assert_eq!(b.s.udp_recv(s, 4, 0).unwrap(), None);
    b.s.udp_send(s, LO, port, b"x").unwrap();
    assert_eq!(b.s.udp_route(LO).unwrap(), LO);
    let big = vec![0; MAX_DATAGRAM + 1];
    assert_eq!(
        status(b.s.udp_send(s, LO, port, &big)),
        Status::InvalidParameter
    );
}

#[test]
fn a_tcp_entry_does_not_open_datagrams() {
    let (_p, port) = peer();
    let mut b = udp(&format!("127.0.0.1:{port}"));
    let s = b.s.udp_bind(&any()).unwrap();
    assert_eq!(
        status(b.s.udp_send(s, LO, port, b"x")),
        Status::PermissionDenied
    );
    assert_eq!(status(b.s.udp_route(LO)), Status::PermissionDenied);
    // and the other way round
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let mut b = udp(&format!("udp:127.0.0.1:{port}"));
    assert_eq!(
        status(b.s.tcp_connect("127.0.0.1", port, 500)),
        Status::PermissionDenied
    );
}

#[test]
fn another_port_or_address_is_refused() {
    let (_p, port) = peer();
    let mut b = udp(&format!("udp:127.0.0.1:{port}"));
    let s = b.s.udp_bind(&any()).unwrap();
    assert_eq!(
        status(b.s.udp_send(s, LO, port ^ 1, b"x")),
        Status::PermissionDenied
    );
    let other: IpAddr = "127.0.0.2".parse().unwrap();
    assert_eq!(
        status(b.s.udp_send(s, other, port, b"x")),
        Status::PermissionDenied
    );
}

#[test]
fn a_stranger_is_dropped_and_counted() {
    let (p, _) = peer();
    // the link knows 10.0.0.1 only; the datagram comes from loopback
    let mut b = udp("udp:10.0.0.1:161");
    let s =
        b.s.udp_bind(&UdpOptions {
            addr: Some(LO),
            ..any()
        })
        .unwrap();
    let at = SocketAddr::new(LO, b.s.udp_local_addr(s).unwrap().1);
    for _ in 0..3 {
        p.send_to(b"evil", at).unwrap();
    }
    assert_eq!(b.s.udp_recv(s, 100, 200).unwrap(), None);
    assert_eq!(b.dropped.load(Ordering::Relaxed), 3);
}

#[test]
fn a_flood_of_strangers_does_not_hold_the_call() {
    let mut b = udp("udp:10.0.0.1:161");
    let s =
        b.s.udp_bind(&UdpOptions {
            addr: Some(LO),
            ..any()
        })
        .unwrap();
    let at = SocketAddr::new(LO, b.s.udp_local_addr(s).unwrap().1);
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let end = stop.clone();
    let flood = std::thread::spawn(move || {
        let (p, _) = peer();
        while !end.load(Ordering::Relaxed) {
            let _ = p.send_to(b"evil", at);
        }
    });
    std::thread::sleep(Duration::from_millis(50));
    let t = Instant::now();
    assert_eq!(b.s.udp_recv(s, 100, 300).unwrap(), None);
    assert_eq!(b.s.udp_recv(s, 100, 0).unwrap(), None);
    assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
    stop.store(true, Ordering::Relaxed);
    flood.join().unwrap();
}

#[test]
fn bind_broadcast_and_group_need_their_entries() {
    let (_, free) = peer();
    let at = |port| UdpOptions { port, ..any() };
    let casts = UdpOptions {
        broadcast: true,
        ..any()
    };
    let all: IpAddr = Ipv4Addr::BROADCAST.into();
    let group: IpAddr = "239.255.77.77".parse().unwrap();

    let mut b = udp("udp:127.0.0.1:9 udp:224.0.0.0/4:9");
    assert_eq!(status(b.s.udp_bind(&at(free))), Status::PermissionDenied);
    assert_eq!(status(b.s.udp_bind(&casts)), Status::PermissionDenied);
    let s = b.s.udp_bind(&any()).unwrap();
    assert_eq!(
        status(b.s.udp_send(s, all, 9, b"x")),
        Status::PermissionDenied
    );
    // a network of groups is no permission to join one
    assert_eq!(
        status(b.s.udp_join(s, group, None)),
        Status::PermissionDenied
    );

    let mut b = udp(&format!(
        "udp:bind:{free} udp:broadcast:9 udp:239.255.77.77:9"
    ));
    let s = b.s.udp_bind(&at(free)).unwrap();
    // the entry alone is not enough: the socket did not ask for it
    assert_eq!(
        status(b.s.udp_send(s, all, 9, b"x")),
        Status::PermissionDenied
    );
    b.s.udp_join(s, group, Some(LO)).unwrap();
    b.s.udp_leave(s, group, Some(LO)).unwrap();
    // a closed socket has given its port back
    b.s.udp_close(s);
    let s = b.s.udp_bind(&at(free)).unwrap();
    b.s.udp_close(s);
    let s = b.s.udp_bind(&casts).unwrap();
    // another port than the entry's
    assert_eq!(
        status(b.s.udp_send(s, all, 10, b"x")),
        Status::PermissionDenied
    );
    // the entry's port: whatever the network says, it is not our refusal
    if let Err(e) = b.s.udp_send(s, all, 9, b"x") {
        assert_ne!(e.status, Status::PermissionDenied, "{e}");
    }
}

/// The kernel is the second barrier: the option is on only while a granted port is sent to.
#[test]
fn the_broadcast_option_is_off_for_other_ports() {
    let mut t = IoTable::new(IoSetup::of(
        NetPolicy::parse("udp:127.0.0.1:9 udp:broadcast:10 udp:127.0.0.1:10").unwrap(),
    ));
    let o = UdpOptions {
        broadcast: true,
        ..any()
    };
    let s = t.udp_bind(&o, 0).unwrap();
    let left = Duration::from_secs(1);
    let on = |t: &IoTable| t.socks[&s.0].s.broadcast().unwrap();
    t.udp_send(s, LO, 10, b"x", left).unwrap();
    assert!(on(&t));
    t.udp_send(s, LO, 9, b"x", left).unwrap();
    assert!(!on(&t));
}

#[test]
fn a_name_opens_public_addresses_only() {
    let mut t = IoTable::new(IoSetup::of(
        NetPolicy::parse("udp:agent.example.com:161 udp:10.0.5.0/24:162").unwrap(),
    ));
    let ip = |s: &str| s.parse::<IpAddr>().unwrap();
    let left = Duration::from_secs(1);
    assert_eq!(
        status(t.udp_resolve("localhost", 100, left)),
        Status::PermissionDenied
    );
    for lan in ["127.0.0.1", "10.0.0.7", "169.254.169.254", "fd00::1"] {
        let r = t.admit("agent.example.com", &[161], &[], [ip(lan)].into_iter());
        assert_eq!(status(r), Status::PermissionDenied, "{lan}");
        assert!(!t.may_send(ip(lan), 161), "{lan}");
    }
    let found = [ip("203.0.113.7"), ip("10.0.0.7"), ip("10.0.5.7")];
    let got = t
        .admit("agent.example.com", &[161], &[], found.into_iter())
        .unwrap();
    assert_eq!(got, [ip("203.0.113.7"), ip("10.0.5.7")]);
    assert!(t.may_send(ip("203.0.113.7"), 161));
    assert!(!t.may_send(ip("203.0.113.7"), 162), "the entry's port only");
    assert!(!t.may_send(ip("10.0.5.7"), 161), "its own entry says 162");
    assert!(t.known(ip("203.0.113.7")));
    // the answers are bounded, and go with the instance
    let many = (0..200u8).map(|i| IpAddr::from([203, 0, 113, i]));
    let _ = t.admit("agent.example.com", &[161], &[], many);
    assert!(t.answers.len() <= MAX_ANSWERS);
    t.clear();
    assert!(!t.known(ip("203.0.113.7")));
}

#[test]
fn a_wait_ends_with_the_call_and_a_dead_peer_is_no_error() {
    let (p, port) = peer();
    let mut b = udp(&format!("udp:127.0.0.1:{port}"));
    let s = b.s.udp_bind(&any()).unwrap();
    drop(p);
    // "port unreachable" comes back for the first one
    for _ in 0..3 {
        b.s.udp_send(s, LO, port, b"x").unwrap();
    }
    lock(&b.call).deadline = Some(Instant::now() + Duration::from_millis(200));
    let t = Instant::now();
    assert_eq!(b.s.udp_recv(s, 10, 5000).unwrap(), None);
    assert!(t.elapsed() < Duration::from_millis(1500));
}

#[test]
fn handles_are_bounded_and_never_used_again() {
    let mut b = udp("");
    let mut all: Vec<SockId> = (0..MAX_CONNS)
        .map(|_| b.s.udp_bind(&any()).unwrap())
        .collect();
    assert_eq!(status(b.s.udp_bind(&any())), Status::ResourceExhausted);
    let first = all.remove(0);
    b.s.udp_close(first);
    let next = b.s.udp_bind(&any()).unwrap();
    assert_ne!(next, first);
    assert_eq!(status(b.s.udp_local_addr(first)), Status::NotFound);
    // the instance is gone: so are its sockets
    lock(&b.call).reset = true;
    assert_eq!(status(b.s.udp_local_addr(next)), Status::NotFound);
}

#[test]
fn a_check_and_an_app_that_did_not_say_so_get_nothing() {
    let mut b = udp("udp:127.0.0.1:9");
    let s = b.s.udp_bind(&any()).unwrap();
    lock(&b.call).check = true;
    assert_eq!(status(b.s.udp_bind(&any())), Status::NotSupported);
    assert_eq!(status(b.s.udp_send(s, LO, 9, b"x")), Status::NotSupported);
    assert_eq!(
        status(b.s.tcp_connect("127.0.0.1", 9, 10)),
        Status::NotSupported
    );
    b.s.udp_close(s);
    lock(&b.call).check = false;
    assert!(b.s.udp_local_addr(s).is_ok(), "a check closes nothing");

    let none = IoUse {
        udp: false,
        serial: false,
    };
    let mut b = bench("udp:127.0.0.1:9", "", SerialOpener::default(), none);
    assert_eq!(status(b.s.udp_bind(&any())), Status::NotSupported);
    assert_eq!(
        status(b.s.serial_open("m", &SerialSettings::default())),
        Status::NotSupported
    );
}

#[test]
fn watch_tells_once_for_data_that_was_there_or_comes() {
    let (p, port) = peer();
    let mut b = udp(&format!("udp:127.0.0.1:{port}"));
    let s = b.s.udp_bind(&any()).unwrap();
    let at = SocketAddr::new(LO, b.s.udp_local_addr(s).unwrap().1);
    let wait = Duration::from_secs(3);
    b.s.watch(s.into()).unwrap();
    assert!(b.ready.recv_timeout(Duration::from_millis(100)).is_err());
    for _ in 0..500 {
        p.send_to(b"x", at).unwrap();
    }
    assert_eq!(b.ready.recv_timeout(wait).unwrap(), s.into());
    // one notice, however many datagrams
    assert!(b.ready.recv_timeout(Duration::from_millis(100)).is_err());
    assert!(b.s.take_ready(s.into()));
    assert!(!b.s.take_ready(s.into()), "used up");
    // data that waits already
    b.s.watch(s.into()).unwrap();
    assert_eq!(b.ready.recv_timeout(wait).unwrap(), s.into());
    // the original still blocks for its time after a watch
    while b.s.udp_recv(s, 10, 0).unwrap().is_some() {}
    let t = Instant::now();
    assert_eq!(b.s.udp_recv(s, 10, 150).unwrap(), None);
    assert!(t.elapsed() >= Duration::from_millis(100));
    // taken back, or closed: a late notice is nothing to the app
    b.s.watch(s.into()).unwrap();
    b.s.unwatch(s.into());
    assert!(!b.s.take_ready(s.into()));
    b.s.watch(s.into()).unwrap();
    b.s.udp_close(s);
    assert!(!b.s.take_ready(s.into()));
    assert_eq!(status(b.s.watch(s.into())), Status::NotFound);
}

#[test]
fn watch_sees_the_end_of_a_connection() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let mut b = udp(&format!("127.0.0.1:{port}"));
    let c = b.s.tcp_connect("127.0.0.1", port, 1000).unwrap();
    let (mut far, _) = l.accept().unwrap();
    b.s.watch(c.into()).unwrap();
    std::io::Write::write_all(&mut far, b"hi").unwrap();
    let wait = Duration::from_secs(3);
    assert_eq!(b.ready.recv_timeout(wait).unwrap(), c.into());
    assert!(b.s.take_ready(c.into()));
    assert_eq!(b.s.tcp_recv(c, 10, 1000).unwrap(), b"hi");
    b.s.watch(c.into()).unwrap();
    drop(far);
    assert_eq!(b.ready.recv_timeout(wait).unwrap(), c.into());
    assert!(b.s.tcp_recv(c, 10, 1000).unwrap().is_empty());
}

// ---------- serial ----------

/// A pseudo-terminal: its far end, and an opener that takes it for every granted path. It has no
/// baud rate on macOS (0 leaves it alone); on Linux it has the usual one.
fn pty() -> (TTYPort, SerialOpener) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = lock(&ONE);
    let (far, near) = TTYPort::pair().unwrap();
    let name = near.name().unwrap();
    // held open, so the far end does not see an end when the link closes its side
    let near = Mutex::new(near);
    let opener = SerialOpener::new(move |_, s| {
        let _held = &near;
        let b = builder(&name, s);
        let b = if cfg!(target_os = "macos") {
            b.baud_rate(0)
        } else {
            b
        };
        TTYPort::open(&b).map_err(|e| serial_error("pty", &e))
    });
    (far, opener)
}

fn fast() -> SerialSettings {
    SerialSettings {
        baud: 115_200,
        ..SerialSettings::default()
    }
}

fn port_bench() -> (Bench, TTYPort) {
    let (mut far, opener) = pty();
    SerialPort::set_timeout(&mut far, Duration::from_secs(3)).unwrap();
    let b = bench("", "meter=/dev/ttyUSB0", opener, IoUse::ALL);
    (b, far)
}

#[test]
fn a_port_opens_by_its_granted_name_for_one() {
    let (mut b, mut far) = port_bench();
    assert_eq!(b.s.serial_names(), ["meter"]);
    for name in ["other", "/dev/ttyUSB0", ""] {
        assert_eq!(
            status(b.s.serial_open(name, &fast())),
            Status::PermissionDenied,
            "{name}"
        );
    }
    let p = b.s.serial_open("meter", &fast()).unwrap();
    let e = b.s.serial_open("meter", &fast()).unwrap_err();
    assert_eq!(e.status, Status::Busy);
    assert!(!e.msg.contains("/dev/"), "the app never learns a path: {e}");
    // a pseudo-terminal holds the bytes as not sent until the far end reads them, so it reads
    // beside the write; it stays open, because its end would end the port
    let reader = std::thread::spawn(move || {
        let mut buf = [0u8; 4];
        far.read_exact(&mut buf).unwrap();
        (buf, far)
    });
    b.s.serial_write(p, b"ping", 3000).unwrap();
    let (buf, _far) = reader.join().unwrap();
    assert_eq!(&buf, b"ping");
    // closed is free at once
    b.s.serial_close(p);
    assert_eq!(status(b.s.serial_write(p, b"x", 100)), Status::NotFound);
    let p = b.s.serial_open("meter", &fast()).unwrap();
    // and so after the instance
    b.s.close_all();
    assert_eq!(status(b.s.serial_write(p, b"x", 100)), Status::NotFound);
    b.s.serial_open("meter", &fast()).unwrap();
}

#[test]
fn a_frame_ends_with_the_silence_after_it() {
    let (mut b, mut far) = port_bench();
    let p = b.s.serial_open("meter", &fast()).unwrap();
    assert!(b.s.serial_recv(p, 100, 0, 0).unwrap().is_empty());
    let writer = std::thread::spawn(move || {
        far.write_all(b"abc").unwrap();
        std::thread::sleep(Duration::from_millis(30));
        far.write_all(b"def").unwrap();
        std::thread::sleep(Duration::from_millis(600));
        far.write_all(b"next").unwrap();
        far
    });
    let got = b.s.serial_recv(p, 100, 2000, 300_000).unwrap();
    assert_eq!(got, b"abcdef");
    // `max` bytes end it too; the rest stays
    assert_eq!(b.s.serial_recv(p, 2, 2000, 300_000).unwrap(), b"ne");
    let far = writer.join().unwrap();
    std::thread::sleep(Duration::from_millis(50));
    b.s.serial_clear(p, true, false).unwrap();
    assert!(b.s.serial_recv(p, 100, 0, 0).unwrap().is_empty());
    // the device is pulled out: watched, then an error
    b.s.watch(p.into()).unwrap();
    drop(far);
    let h = b.ready.recv_timeout(Duration::from_secs(3)).unwrap();
    assert_eq!(h, p.into());
    assert_eq!(status(b.s.serial_recv(p, 10, 100, 0)), Status::Disconnected);
}

#[test]
fn unread_input_is_bounded() {
    let mut r = Rx::default();
    let now = Instant::now();
    assert!(r.take_in(&vec![0; MAX_SERIAL_BYTES], now));
    assert!(!r.take_in(&[0], now));
    // parts of an echo that turn out to be none count too
    let mut r = Rx::default();
    let part = vec![7; 1_000];
    let mut request = part.clone();
    request.push(8);
    let mut taken = 0;
    loop {
        r.expect(&request);
        let ok = r.take_in(&part, now);
        r.no_echo();
        assert!(r.buf.len() <= MAX_SERIAL_BYTES);
        if !ok {
            break;
        }
        taken += 1;
    }
    assert_eq!(taken, MAX_SERIAL_BYTES / 1_000);
}

#[test]
fn the_echo_of_our_own_bytes_goes() {
    let now = Instant::now();
    let mut r = Rx::default();
    r.expect(b"req");
    assert!(r.take_in(b"re", now) && r.take_in(b"qanswer", now));
    assert_eq!(r.buf.make_contiguous(), b"answer");
    // no echo comes: the answer is whole
    let mut r = Rx::default();
    r.expect(b"req");
    assert!(r.take_in(b"answer", now));
    assert_eq!(r.buf.make_contiguous(), b"answer");
    // nor when the answer begins as the request did (Modbus: the address and the function)
    let mut r = Rx::default();
    r.expect(b"\x01\x03\x00\x10");
    assert!(r.take_in(b"\x01\x03", now));
    assert!(!r.something(), "not decided yet");
    assert!(r.take_in(b"\x02\x00\x10", now));
    assert_eq!(r.buf.make_contiguous(), b"\x01\x03\x02\x00\x10");
}

/// An answer that is no more than the head of the request: silence ends the wait for the rest.
#[test]
fn a_part_of_an_echo_is_an_answer() {
    let (mut b, mut far) = port_bench();
    let mut s = fast();
    s.rs485 = Some(Rs485 {
        echo: true,
        ..Rs485::default()
    });
    let p = b.s.serial_open("meter", &s).unwrap();
    let far = std::thread::spawn(move || {
        let mut buf = [0u8; 4];
        far.read_exact(&mut buf).unwrap();
        far.write_all(b"re").unwrap();
        far
    });
    b.s.serial_write(p, b"req!", 3000).unwrap();
    assert_eq!(b.s.serial_recv(p, 10, 3000, 0).unwrap(), b"re");
    drop(far.join().unwrap());
}

/// Review of PR 301: a change that failed half way leaves the device with some of the new
/// settings, so the next one sets all of them.
#[test]
fn after_a_failed_change_all_settings_are_set() {
    let (mut b, _far) = port_bench();
    let p = b.s.serial_open("meter", &fast()).unwrap();
    let port = |b: &mut Bench| b.s.io_mut().ports.get(&p.0).map(|p| (p.known, p.settings));
    // a pseudo-terminal has no RTS: the last step fails, after the parity was set
    let mut s = fast();
    s.parity = Parity::Even;
    s.rs485 = Some(Rs485 {
        rts_when_sending: Some(true),
        ..Rs485::default()
    });
    assert!(b.s.serial_configure(p, &s).is_err());
    assert_eq!(port(&mut b), Some((false, fast())));
}

/// Review of PR 301: a guest that watches a ready handle in a loop fills nothing: one notice is
/// under way for all of a link, and a handle waits for its turn once.
#[test]
fn notices_do_not_pile_up() {
    let (p, port) = peer();
    let mut b = udp(&format!("udp:127.0.0.1:{port}"));
    let wait = Duration::from_secs(3);
    let quiet = Duration::from_millis(100);
    let ready = |b: &mut Bench| {
        let s = b.s.udp_bind(&any()).unwrap();
        let at = SocketAddr::new(LO, b.s.udp_local_addr(s).unwrap().1);
        p.send_to(b"x", at).unwrap();
        s
    };
    let one = ready(&mut b);
    for n in 0..2_000 {
        b.s.watch(one.into()).unwrap();
        if n % 2 == 0 {
            b.s.unwatch(one.into());
        }
    }
    assert_eq!(b.ready.recv_timeout(wait).unwrap(), one.into());
    // sockets that come and go: what waits goes with them
    for _ in 0..200 {
        let s = ready(&mut b);
        b.s.watch(s.into()).unwrap();
        std::thread::sleep(Duration::from_micros(200));
        b.s.udp_close(s);
    }
    let two = ready(&mut b);
    b.s.watch(two.into()).unwrap();
    assert!(b.ready.recv_timeout(quiet).is_err(), "one at a time");
    assert_eq!(b.s.io_mut().waiting(), 1);
    // delivered to nobody (`unwatch`), it still makes room for the next
    b.s.unwatch(one.into());
    assert!(!b.s.take_ready(one.into()));
    assert_eq!(b.ready.recv_timeout(wait).unwrap(), two.into());
    assert!(b.s.take_ready(two.into()));
    assert!(b.ready.recv_timeout(quiet).is_err());
    // a notice the runtime dropped with the instance does not hold up the next instance's
    b.s.watch(two.into()).unwrap();
    assert_eq!(b.ready.recv_timeout(wait).unwrap(), two.into());
    b.s.close_all();
    let three = ready(&mut b);
    b.s.watch(three.into()).unwrap();
    assert_eq!(b.ready.recv_timeout(wait).unwrap(), three.into());
}

/// The same for a port with bytes that nobody reads.
#[test]
fn a_port_with_unread_bytes_tells_once() {
    let (mut b, mut far) = port_bench();
    let p = b.s.serial_open("meter", &fast()).unwrap();
    b.s.watch(p.into()).unwrap();
    far.write_all(b"unread").unwrap();
    assert_eq!(
        b.ready.recv_timeout(Duration::from_secs(3)).unwrap(),
        p.into()
    );
    for _ in 0..2_000 {
        b.s.watch(p.into()).unwrap();
        b.s.unwatch(p.into());
        b.s.watch(p.into()).unwrap();
    }
    assert!(b.ready.try_recv().is_err());
    assert_eq!(b.s.io_mut().waiting(), 0);
    assert!(b.s.take_ready(p.into()));
    b.s.watch(p.into()).unwrap();
    assert_eq!(
        b.ready.recv_timeout(Duration::from_secs(3)).unwrap(),
        p.into()
    );
}

#[test]
fn settings_out_of_range_are_refused() {
    let (mut b, _far) = port_bench();
    let ok = fast();
    for bad in [
        SerialSettings { baud: 0, ..ok },
        SerialSettings { data_bits: 9, ..ok },
        SerialSettings { stop_bits: 3, ..ok },
        SerialSettings {
            quiet_us: MAX_LINE_US + 1,
            ..ok
        },
    ] {
        assert_eq!(
            status(b.s.serial_open("meter", &bad)),
            Status::InvalidParameter
        );
    }
}

#[test]
fn the_system_opens_serial_devices_only() {
    let opener = SerialOpener::default();
    assert_eq!(
        status(opener.open("/dev/null", &fast())),
        Status::PermissionDenied
    );
}

/// The steps of a write, in order.
#[derive(Default)]
struct FakeLine {
    steps: Vec<String>,
    fail: bool,
}

impl Line for FakeLine {
    fn set_rts(&mut self, level: bool) -> Result<(), AppError> {
        self.steps.push(format!("rts {level}"));
        Ok(())
    }
    fn put(&mut self, data: &[u8], _: Instant) -> Result<(), AppError> {
        self.steps.push(format!("put {}", data.len()));
        if self.fail {
            return Err(err(Status::Disconnected, "gone"));
        }
        Ok(())
    }
    fn waiting(&self) -> usize {
        0
    }
    fn give_up(&mut self) {
        self.steps.push("give up".into());
    }
}

#[test]
fn rts_turns_the_line_around_a_write_and_back_after_a_failure() {
    let s = SerialSettings {
        rs485: Some(Rs485 {
            rts_when_sending: Some(true),
            before_us: 2_000,
            after_us: 2_000,
            echo: false,
        }),
        ..SerialSettings::default()
    };
    let far = Instant::now() + Duration::from_secs(5);
    let mut l = FakeLine::default();
    let t = Instant::now();
    send_on(&mut l, &s, &[0; 10], far).unwrap();
    // 10 characters of 10 bits at 9 600 baud, and both pauses
    assert!(t.elapsed() >= Duration::from_micros(10_416 + 4_000));
    assert_eq!(l.steps, ["rts true", "put 10", "rts false"]);
    let mut l = FakeLine {
        fail: true,
        ..FakeLine::default()
    };
    assert!(send_on(&mut l, &s, &[0; 10], far).is_err());
    assert_eq!(l.steps, ["rts true", "put 10", "give up", "rts false"]);
    // no time for the characters: a timeout, and the line listens again
    let mut l = FakeLine::default();
    let soon = Instant::now() + Duration::from_millis(5);
    assert_eq!(
        status(send_on(&mut l, &s, &[0; 100], soon)),
        Status::Timeout
    );
    assert_eq!(l.steps.last().unwrap(), "rts false");
}

/// A connection that ends in a failed upgrade leaves nothing behind: its watch held a copy of
/// the socket and a task, which no bound counted.
#[test]
fn a_failed_upgrade_takes_its_watch_along() {
    // it accepts and says nothing
    let silent = std::net::TcpListener::bind((LO, 0)).unwrap();
    let port = silent.local_addr().unwrap().port();
    let mut b = udp(&format!("127.0.0.1:{port}"));
    for _ in 0..MAX_CONNS + 2 {
        let c = b.s.tcp_connect("127.0.0.1", port, 1_000).unwrap();
        let (mut far, _) = silent.accept().unwrap();
        b.s.watch(c.into()).unwrap();
        assert_eq!(b.s.io_mut().watches(), 1);
        let e = b.s.tls_upgrade(c, "localhost", 1, None).unwrap_err();
        assert_eq!(e.status, Status::Timeout, "{e}");
        assert_eq!(b.s.io_mut().watches(), 0);
        // no copy of the socket is left: the peer sees the end (after the first TLS record)
        far.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let mut rest = Vec::new();
        far.read_to_end(&mut rest).unwrap();
    }
}

/// The wait for the rest of one echo does not end the next one.
#[test]
fn the_wait_for_an_echo_is_of_that_echo() {
    let now = Instant::now();
    let mut r = Rx::default();
    r.expect(b"abc");
    assert!(r.take_in(b"a", now));
    let part = r.part();
    r.no_echo();
    r.expect(b"xyz");
    r.rest_missing(part);
    assert!(r.take_in(b"xyz", now));
    assert_eq!(r.buf, b"a", "the echo of the second write is gone");
    r.expect(b"abc");
    assert!(r.take_in(b"ab", now));
    r.rest_missing(r.part());
    assert_eq!(r.buf, b"aab");
}

// ---------- the port of a driver component ----------

use super::direct::{DirectPort, Take};

fn direct(s: &SerialSettings) -> (DirectPort, TTYPort) {
    let (mut far, opener) = pty();
    SerialPort::set_timeout(&mut far, Duration::from_secs(3)).unwrap();
    let port = DirectPort::open(&opener, "/dev/ttyUSB0", s, &mut |_| false).unwrap();
    (port, far)
}

/// Bytes, waiting as the host does.
fn taken(p: &mut DirectPort, max: u32, gap_us: u32) -> Vec<u8> {
    let end = Instant::now() + Duration::from_secs(3);
    loop {
        match p.take(max, gap_us).unwrap() {
            Take::Bytes(b) => return b,
            Take::Wait { at_most, .. } => {
                assert!(Instant::now() < end, "nothing came");
                let step = Duration::from_millis(5);
                std::thread::sleep(at_most.unwrap_or(step).min(step));
            }
        }
    }
}

#[test]
fn a_direct_port_gives_what_came() {
    let (mut p, mut far) = direct(&fast());
    let nothing = Take::Wait {
        begun: false,
        at_most: None,
    };
    assert_eq!(p.take(100, 0).unwrap(), nothing);
    far.write_all(b"abc").unwrap();
    // at most `max`, the rest stays; with a gap a frame is whole
    assert_eq!(taken(&mut p, 2, 0), b"ab");
    assert!(p.holds() || p.take(100, 0).unwrap() == Take::Bytes(b"c".to_vec()));
    p.clear(true, false).unwrap();
    far.write_all(b"def").unwrap();
    assert_eq!(taken(&mut p, 100, 50_000), b"def");
    assert!(p.take(1, MAX_LINE_US + 1).is_err());
    drop(far);
    let end = Instant::now() + Duration::from_secs(3);
    let gone = loop {
        match p.take(10, 0) {
            Err(e) => break e,
            Ok(got) => assert_eq!(got, nothing),
        }
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(gone.status, Status::Disconnected);
}

/// Every wait of the port is the caller's, so its `false` (a cut) ends the operation: before a
/// frame, at a device that takes nothing more, and at one that somebody else has.
#[test]
fn a_cut_ends_each_wait_of_a_direct_port() {
    let quiet = SerialSettings {
        quiet_us: MAX_LINE_US,
        ..fast()
    };
    let (mut p, mut far) = direct(&quiet);
    far.write_all(b"noise").unwrap();
    taken(&mut p, 100, 0);
    let long = || Instant::now() + Duration::from_secs(600);
    let begun = Instant::now();
    let mut asked = 0;
    let cut = p.write(b"x", long(), &mut |_| {
        asked += 1;
        false
    });
    assert!(cut.is_err() && asked == 1, "{cut:?} {asked}");
    // nobody reads the far end: the kernel's buffer is full at some point
    let (mut p, _far) = direct(&fast());
    let mut asked = 0;
    let cut = p.write(&vec![0; MAX_SERIAL_BYTES], long(), &mut |_| {
        asked += 1;
        asked < 3
    });
    assert!(cut.is_err() && asked == 3, "{cut:?} {asked}");
    let end = Instant::now() + Duration::from_millis(100);
    let late = p.write(&vec![0; MAX_SERIAL_BYTES], end, &mut |_| true);
    assert_eq!(status(late), Status::Timeout);
    let more = p.write(&vec![0; MAX_SERIAL_BYTES + 1], end, &mut |_| true);
    assert_eq!(status(more), Status::InvalidParameter);
    let busy = SerialOpener::new(|_, _| Err(err(Status::Busy, "/dev/ttyUSB0: taken")));
    let mut asked = 0;
    let e = DirectPort::open(&busy, "/dev/ttyUSB0", &fast(), &mut |_| {
        asked += 1;
        asked < 3
    })
    .map(|_| ())
    .unwrap_err();
    assert_eq!((e.status, asked), (Status::Busy, 3));
    // what the component is told has no path
    assert!(!super::direct::refusal(e.status).msg.contains("/dev/"));
    assert!(begun.elapsed() < Duration::from_secs(10));
}

/// A device that takes nothing, with an error or without one, is asked again after a pause, and a
/// cut ends it.
#[test]
fn a_write_that_takes_nothing_pauses() {
    let long = Instant::now() + Duration::from_secs(600);
    for full in [
        || Ok(0),
        || Err(std::io::Error::from(std::io::ErrorKind::TimedOut)),
    ] {
        // (writes, pauses); after two pauses there is room for one byte at a time
        let write = |n: &mut (u32, u32), part: &[u8], _: Duration| {
            assert!(!part.is_empty());
            n.0 += 1;
            match n.1 < 2 {
                true => full(),
                false => Ok(1),
            }
        };
        let pause = |goes_on: u32| {
            move |n: &mut (u32, u32)| {
                n.1 += 1;
                n.1 <= goes_on
            }
        };
        let mut n = (0, 0);
        super::direct::put_all(&mut n, b"abc", long, write, pause(9)).unwrap();
        assert_eq!(n, (5, 2));
        let mut n = (0, 0);
        let cut = super::direct::put_all(&mut n, b"abc", long, write, pause(0));
        assert_eq!((status(cut), n), (Status::Timeout, (1, 1)));
    }
}

/// An echo longer than what the caller takes at a time is awaited whole.
#[test]
fn a_direct_port_drops_an_echo_longer_than_one_read() {
    let mut s = fast();
    s.rs485 = Some(Rs485 {
        echo: true,
        ..Rs485::default()
    });
    let (mut p, mut far) = direct(&s);
    let (written, after) = std::sync::mpsc::channel::<()>();
    // the write ends once the far end has read it, and only then the echo comes
    let far = std::thread::spawn(move || {
        let mut buf = [0u8; 60];
        far.read_exact(&mut buf).unwrap();
        after.recv().unwrap();
        far.write_all(&buf).unwrap();
        far.write_all(b"answer").unwrap();
        far
    });
    let data: Vec<u8> = (0..60).collect();
    let end = Instant::now() + Duration::from_secs(5);
    p.write(&data, end, &mut |d| {
        std::thread::sleep(d);
        true
    })
    .unwrap();
    written.send(()).unwrap();
    assert_eq!(taken(&mut p, 10, 50_000), b"answer");
    drop(far.join().unwrap());
}

/// The echo of a write that is longer than the kernel's buffer is taken in while it is sent, and
/// none of it is an answer.
#[test]
fn a_direct_port_drops_the_echo_of_a_long_write() {
    let mut s = fast();
    s.rs485 = Some(Rs485 {
        echo: true,
        ..Rs485::default()
    });
    let (mut p, mut far) = direct(&s);
    let far = std::thread::spawn(move || {
        let mut buf = [0u8; 256];
        for _ in 0..40 {
            far.read_exact(&mut buf).unwrap();
            far.write_all(&buf).unwrap();
        }
        far.write_all(b"answer").unwrap();
        far
    });
    let data: Vec<u8> = (0..40 * 256u32).map(|i| (i % 251) as u8).collect();
    let end = Instant::now() + Duration::from_secs(10);
    p.write(&data, end, &mut |d| {
        std::thread::sleep(d);
        true
    })
    .unwrap();
    assert_eq!(taken(&mut p, 100, 50_000), b"answer");
    drop(far.join().unwrap());
}

// ---------- the TCP connections of a driver ----------

fn table(net: &str, peers: Vec<Peer>) -> IoTable {
    IoTable::new(IoSetup {
        peers,
        ..IoSetup::of(NetPolicy::parse(net).unwrap())
    })
}

fn soon(ms: u64) -> Instant {
    Instant::now() + Duration::from_millis(ms)
}

/// Security: what may be dialled. A name that nobody granted for this port is refused before
/// anybody asks DNS.
#[test]
fn a_connection_goes_to_granted_addresses_only() {
    let t = table(
        "10.0.5.0/24:502 db.example.com:5432 udp:10.0.6.1:502 udp:agent.example.com:502",
        vec![
            Peer::new(Over::Tcp, "192.168.1.9", 102),
            Peer::new(Over::Udp, "192.168.1.8", 102),
            Peer::new(Over::Tcp, "127.0.0.1", 102),
            Peer::new(Over::Tcp, "169.254.169.254", 80),
            Peer::new(Over::Tcp, "PLC.example.com.", 102),
        ],
    );
    let ask = |host: &str, port: u16| {
        let mut asked = 0;
        let r = t.tcp_addresses(host, port, soon(0), &mut |_| {
            asked += 1;
            true
        });
        (r.map_err(|e| e.status), asked)
    };
    for (host, port) in [
        ("10.0.5.7", 502),
        ("::ffff:10.0.5.7", 502),
        ("192.168.1.9", 102),
    ] {
        let ip: IpAddr = host.parse().unwrap();
        let to = SocketAddr::new(ip.to_canonical(), port);
        assert_eq!(ask(host, port).0, Ok(vec![to]), "{host}");
    }
    for (host, port) in [
        ("10.0.5.7", 503),
        ("10.0.6.1", 502),
        ("192.168.1.9", 502),
        ("192.168.1.8", 102),
        ("127.0.0.1", 102),
        ("169.254.169.254", 80),
        ("localhost", 102),
        ("plc.example.com", 502),
        ("db.example.com", 102),
        ("agent.example.com", 502),
        ("", 102),
    ] {
        assert_eq!(
            ask(host, port),
            (Err(Status::PermissionDenied), 0),
            "{host}"
        );
    }
    // a granted name is looked up: there is no time for it here
    for (host, port) in [("plc.example.com", 102), ("DB.example.com", 5432)] {
        assert_eq!(ask(host, port).0, Err(Status::Timeout), "{host}");
    }
}

/// Security: whoever answers for a name in DNS opens neither this host nor, for a name of the
/// `net` list, its LAN.
#[test]
fn the_addresses_of_a_name_are_checked() {
    let t = table("10.0.5.0/24:102 127.0.0.2:102", Vec::new());
    let found = [
        "203.0.113.7",
        "10.0.0.7",
        "10.0.5.7",
        "127.0.0.1",
        "127.0.0.2",
        "169.254.169.254",
        "::1",
        "::ffff:127.0.0.1",
        "203.0.113.7",
    ];
    let of = |listed, typed, found: &[&str]| {
        let found: Vec<IpAddr> = found.iter().map(|s| s.parse().unwrap()).collect();
        let r = t.admit_tcp("plc", 102, listed, typed, found.into_iter());
        r.map(|a| a.iter().map(ToString::to_string).collect::<Vec<_>>())
            .map_err(|e| e.status)
    };
    let all = |a: &[&str]| Ok(a.iter().map(|s| format!("{s}:102")).collect::<Vec<_>>());
    assert_eq!(
        of(true, false, &found),
        all(&["203.0.113.7", "10.0.5.7", "127.0.0.2"])
    );
    assert_eq!(
        of(false, true, &found),
        all(&["203.0.113.7", "10.0.0.7", "10.0.5.7", "127.0.0.2"])
    );
    assert_eq!(
        of(true, false, &["10.0.0.7"]),
        Err(Status::PermissionDenied)
    );
    assert_eq!(
        of(true, true, &["127.0.0.1"]),
        Err(Status::PermissionDenied)
    );
}

/// Security: the address of a TCP connection lets no datagram out or in.
#[test]
fn a_tcp_peer_is_no_udp_peer() {
    let ip = |s: &str| s.parse::<IpAddr>().unwrap();
    let mut t = table(
        "",
        vec![
            Peer::new(Over::Tcp, "192.168.1.9", 102),
            Peer::new(Over::Tcp, "plc.example.com", 102),
        ],
    );
    assert!(!t.may_send(ip("192.168.1.9"), 102) && !t.known(ip("192.168.1.9")));
    let r = t.udp_resolve("plc.example.com", 100, Duration::from_secs(1));
    assert_eq!(status(r), Status::PermissionDenied);
    let net = NetPolicy::parse("10.0.0.1:102 a.example.com:102").unwrap();
    for (host, tcp, udp) in [
        ("10.0.0.1", "10.0.0.1:102", "udp:10.0.0.1:102"),
        (
            "a.example.com",
            "a.example.com:102",
            "udp:a.example.com:102",
        ),
        ("[fd00::1]", "[fd00::1]:102", "udp:[fd00::1]:102"),
    ] {
        let [t, u] = [Over::Tcp, Over::Udp].map(|o| Peer::new(o, host, 102));
        assert_eq!((t.to_string(), u.to_string()), (tcp.into(), udp.into()));
        assert_eq!(t.within(&net), !host.starts_with('['), "{host}");
        assert!(!u.within(&net), "{host}");
        // what is shown is an entry that opens it
        assert!(t.within(&NetPolicy::parse(tcp).unwrap()));
    }
}

fn dialled() -> (DirectStream, TcpStream) {
    let l = std::net::TcpListener::bind((LO, 0)).unwrap();
    let to = l.local_addr().unwrap();
    let s = DirectStream::connect(&[to], soon(5_000), &mut |_| true).unwrap();
    (s, l.accept().unwrap().0)
}

#[test]
fn a_stream_tells_silence_from_the_end() {
    let (mut s, mut far) = dialled();
    assert!(s.s.nodelay().unwrap());
    let next = |s: &mut DirectStream, max: u32| {
        let end = soon(5_000);
        loop {
            match s.recv(max).unwrap() {
                Some(b) => return b,
                None => assert!(Instant::now() < end),
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    assert_eq!(s.recv(10).unwrap(), None);
    far.write_all(b"hello").unwrap();
    assert_eq!(next(&mut s, 0), b"h", "none would say that it ended");
    assert_eq!(next(&mut s, 100), b"ello");
    s.send(b"abc", soon(1_000), &mut |_| true).unwrap();
    let mut got = [0; 3];
    far.read_exact(&mut got).unwrap();
    assert_eq!(&got, b"abc");
    let long = vec![0; MAX_SEND + 1];
    let r = s.send(&long, soon(1_000), &mut |_| true);
    assert_eq!(status(r), Status::InvalidParameter);
    far.write_all(&vec![5; 200_000]).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    assert!(next(&mut s, u32::MAX).len() <= MAX_RECV as usize);
    drop(far);
    while !next(&mut s, u32::MAX).is_empty() {}
}

/// A peer that takes nothing holds a send until its time is over, or until the call is; then the
/// stream sends no more, because a part of it went out.
#[test]
fn a_blocked_send_ends() {
    for cut in [false, true] {
        let (mut s, _far) = dialled();
        let data = vec![1; MAX_SEND];
        let begun = Instant::now();
        let mut end = soon(300);
        if cut {
            end = soon(60_000);
        }
        let mut asked = 0;
        let mut go = |d: Duration| {
            assert!(d.is_zero());
            asked += 1;
            !cut || begun.elapsed() < Duration::from_millis(200)
        };
        let e = loop {
            if let Err(e) = s.send(&data, end, &mut go) {
                break e;
            }
        };
        assert_eq!(e.status, Status::Timeout, "{e:?}");
        assert!(begun.elapsed() < Duration::from_secs(20) && asked > 0);
        let again = s.send(b"x", soon(1_000), &mut |_| true);
        assert_eq!(status(again), Status::Disconnected);
    }
}

/// A listener whose queue is full: the next one to connect waits.
fn deaf() -> (socket2::Socket, SocketAddr, Vec<TcpStream>) {
    let l = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None).unwrap();
    l.bind(&SocketAddr::new(LO, 0).into()).unwrap();
    l.listen(1).unwrap();
    let to = l.local_addr().unwrap().as_socket().unwrap();
    let mut held = Vec::new();
    while let Ok(s) = TcpStream::connect_timeout(&to, Duration::from_millis(300)) {
        held.push(s);
        assert!(held.len() < 2_000, "the queue has no end");
    }
    (l, to, held)
}

#[test]
fn a_connect_ends_with_its_time_and_with_its_call() {
    let (_l, to, _held) = deaf();
    let begun = Instant::now();
    let r = DirectStream::connect(&[to], soon(300), &mut |_| true);
    assert_eq!(status(r), Status::Timeout);
    assert!(begun.elapsed() >= Duration::from_millis(290));
    let begun = Instant::now();
    let mut asked = 0;
    let r = DirectStream::connect(&[to, to], soon(60_000), &mut |_| {
        asked += 1;
        asked < 3
    });
    assert_eq!(status(r), Status::Timeout);
    assert!(begun.elapsed() < Duration::from_secs(20), "{asked}");
}

/// Of the addresses of a name a silent one takes its part of the time, and the next one is dialled.
#[test]
fn a_silent_address_leaves_time_for_the_next() {
    let (_l, silent, _held) = deaf();
    let l = std::net::TcpListener::bind((LO, 0)).unwrap();
    let to = l.local_addr().unwrap();
    let begun = Instant::now();
    let s = DirectStream::connect(&[silent, silent, to], soon(900), &mut |_| true).unwrap();
    assert_eq!(s.s.peer_addr().unwrap(), to);
    assert!(begun.elapsed() >= Duration::from_millis(550));
}

/// The next address is tried after one that refuses, and nothing but the addresses given.
#[test]
fn a_refused_address_is_passed_over() {
    let l = std::net::TcpListener::bind((LO, 0)).unwrap();
    let gone = std::net::TcpListener::bind((LO, 0)).unwrap();
    let (to, no) = (l.local_addr().unwrap(), gone.local_addr().unwrap());
    drop(gone);
    let r = DirectStream::connect(&[no], soon(5_000), &mut |_| true);
    assert_eq!(status(r), Status::Disconnected);
    let s = DirectStream::connect(&[no, to], soon(5_000), &mut |_| true).unwrap();
    assert_eq!(s.s.peer_addr().unwrap(), to);
}

/// A resolver that does not answer is not waited for after the call.
#[test]
fn a_cut_ends_a_lookup() {
    let ask = |ms: u64, pause: direct::Pause<'_>| {
        crate::services::resolve_until("x", 1, soon(ms), (), |_, left| {
            // nobody will send, and the sender lives
            let (_tx, rx) = mpsc::channel();
            stream::answer(&rx, left, pause)
        })
    };
    let begun = Instant::now();
    assert_eq!(status(ask(60_000, &mut |_| false)), Status::Timeout);
    assert!(begun.elapsed() < Duration::from_secs(20));
    let begun = Instant::now();
    assert_eq!(status(ask(200, &mut |_| true)), Status::Timeout);
    assert!(begun.elapsed() >= Duration::from_millis(190));
}
