//! The tunnel task (`bus::Bus::tunnel`) against an interface played by the
//! test on a real UDP socket on loopback: sequence counters, a lost
//! acknowledge, datagrams from a foreign address, damaged datagrams, and a
//! telegram whose caller stopped waiting.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "test code: a failed step fails the test"
)]

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::time::Duration;
use tokio::net::UdpSocket;
use wyrm_link_knx::addr::{GroupAddr, IndividualAddr};
use wyrm_link_knx::bus::{Bus, TunnelCfg};
use wyrm_link_knx::cemi::{Apci, Data, LData, MessageCode};
use wyrm_link_knx::proto::{Frame, Hpai};

const CHANNEL: u8 = 7;
const GA: GroupAddr = GroupAddr(0x0A03);

/// The interface's side of one tunnel.
struct Iface {
    sock: UdpSocket,
    /// The tunnel's socket.
    peer: SocketAddr,
    /// The counter of our next tunnelling request.
    seq: u8,
}

impl Iface {
    async fn send(&self, frame: &Frame) {
        self.sock
            .send_to(&frame.encode().unwrap(), self.peer)
            .await
            .unwrap();
    }

    /// The next frame of the tunnel, `None` after `ms` without one.
    async fn next(&self, ms: u64) -> Option<Frame> {
        let mut buf = vec![0u8; 512];
        let got = tokio::time::timeout(Duration::from_millis(ms), self.sock.recv_from(&mut buf));
        let (n, _) = got.await.ok()?.unwrap();
        Some(Frame::decode(&buf[..n]).unwrap())
    }

    /// A tunnelling request with `seq` carrying `cemi`.
    async fn request(&self, seq: u8, cemi: Vec<u8>) {
        let frame = Frame::TunnellingRequest {
            channel: CHANNEL,
            seq,
            cemi,
        };
        self.send(&frame).await;
    }

    /// Our next request (counter in order) and its acknowledge.
    async fn indicate(&mut self, cemi: Vec<u8>) {
        let seq = self.seq;
        self.request(seq, cemi).await;
        self.seq = seq.wrapping_add(1);
        assert_eq!(self.next(1000).await, Some(ack(seq)));
    }

    async fn ack(&self, seq: u8) {
        self.send(&ack(seq)).await;
    }
}

fn ack(seq: u8) -> Frame {
    Frame::TunnellingAck {
        channel: CHANNEL,
        seq,
        status: 0,
    }
}

/// An L_Data.ind of a GroupValue_Write of `v` to [`GA`].
fn ind(v: u8) -> Vec<u8> {
    LData::group(
        MessageCode::DataInd,
        IndividualAddr(0x1105),
        GA,
        Apci::Write,
        Data::short(v),
    )
    .encode()
    .unwrap()
}

/// The last value the bus saw for [`GA`] and its change counter.
fn seen(bus: &Bus) -> Option<(Data, u64)> {
    bus.state()
        .values
        .get(&GA.0)
        .map(|s| (s.data.clone(), s.seq))
}

/// A tunnel to an interface on `127.0.0.1`, connected.
async fn open() -> (Bus, Iface) {
    let sock = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = sock.local_addr().unwrap().port();
    let cfg = TunnelCfg {
        host: "127.0.0.1".into(),
        port,
        nat: false,
        timeout: Duration::from_secs(2),
        heartbeat: Duration::from_secs(600),
        rate_per_s: 1000,
    };
    let accept = async {
        let mut buf = vec![0u8; 512];
        let (n, from) = sock.recv_from(&mut buf).await.unwrap();
        assert!(matches!(
            Frame::decode(&buf[..n]),
            Ok(Frame::ConnectRequest { .. })
        ));
        let local = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
        let answer = Frame::ConnectResponse {
            channel: CHANNEL,
            status: 0,
            address: Some(IndividualAddr(0x11FF)),
            data: Some(Hpai(local)),
        };
        sock.send_to(&answer.encode().unwrap(), from).await.unwrap();
        from
    };
    let (bus, peer) = tokio::join!(Bus::tunnel(cfg), accept);
    let iface = Iface { sock, peer, seq: 0 };
    (bus.unwrap(), iface)
}

/// The expected counter is taken; the one before is a repeat: acknowledged
/// again, not taken twice; any other counter is neither acknowledged nor
/// taken.
#[tokio::test]
async fn a_repeated_or_foreign_sequence_number_is_not_taken() {
    let (bus, mut iface) = open().await;
    iface.indicate(ind(1)).await;
    assert_eq!(seen(&bus), Some((Data::short(1), 1)));

    // the same counter again (our acknowledge was lost): acknowledged, dropped
    iface.request(0, ind(2)).await;
    assert_eq!(iface.next(1000).await, Some(ack(0)));
    // a counter out of order: no acknowledge, dropped
    iface.request(9, ind(3)).await;
    assert_eq!(iface.next(300).await, None);
    assert_eq!(seen(&bus), Some((Data::short(1), 1)));

    // the expected one is taken
    iface.indicate(ind(4)).await;
    assert_eq!(seen(&bus), Some((Data::short(4), 2)));
    assert_eq!(bus.dead(), None);
}

/// A tunnelling request whose acknowledge is lost is sent once more with
/// the same counter; acknowledged then, and confirmed, the telegram is on
/// the bus and the next one carries the next counter.
#[tokio::test]
async fn a_lost_acknowledge_is_healed_by_the_repeat() {
    let (bus, mut iface) = open().await;
    let sender = bus.clone();
    let sent = tokio::spawn(async move { sender.send(GA, Apci::Write, Data::short(1)).await });
    let Some(Frame::TunnellingRequest { seq: 0, cemi, .. }) = iface.next(1000).await else {
        panic!("the first request");
    };
    // no acknowledge: the request comes again after 1 s, unchanged
    let Some(Frame::TunnellingRequest {
        seq: 0,
        cemi: again,
        ..
    }) = iface.next(2000).await
    else {
        panic!("the repeat");
    };
    assert_eq!(again, cemi);
    iface.ack(0).await;
    // the confirmation from the bus
    let con = LData::decode(&cemi)
        .unwrap()
        .with_code(MessageCode::DataCon)
        .encode()
        .unwrap();
    iface.indicate(con).await;
    assert_eq!(sent.await.unwrap(), Ok(()));
    assert_eq!(bus.dead(), None);

    // the next telegram: the next counter
    let sender = bus.clone();
    let _second = tokio::spawn(async move { sender.send(GA, Apci::Write, Data::short(2)).await });
    let Some(Frame::TunnellingRequest { seq, .. }) = iface.next(1000).await else {
        panic!("the second request");
    };
    assert_eq!(seq, 1);
}

/// A socket of this host on another address than 127.0.0.1: another
/// loopback address (Linux routes all of 127/8), else the address of the
/// default route (macOS has only 127.0.0.1 on loopback).
async fn foreign() -> Option<UdpSocket> {
    if let Ok(s) = UdpSocket::bind((Ipv4Addr::new(127, 0, 0, 2), 0)).await {
        return Some(s);
    }
    let probe = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await.ok()?;
    probe.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).await.ok()?;
    let ip = match probe.local_addr().ok()? {
        SocketAddr::V4(a) if !a.ip().is_loopback() && !a.ip().is_unspecified() => *a.ip(),
        _ => return None,
    };
    UdpSocket::bind((ip, 0)).await.ok()
}

/// Datagrams from another host than the interface are ignored: not
/// acknowledged, not taken, and the counter does not move.
#[tokio::test]
async fn a_datagram_from_a_foreign_address_is_ignored() {
    let (bus, mut iface) = open().await;
    let Some(foreign) = foreign().await else {
        eprintln!("skipped: no address of this host but 127.0.0.1");
        return;
    };
    let frame = Frame::TunnellingRequest {
        channel: CHANNEL,
        seq: 0,
        cemi: ind(5),
    };
    foreign
        .send_to(&frame.encode().unwrap(), iface.peer)
        .await
        .unwrap();
    let mut buf = vec![0u8; 512];
    let answer = tokio::time::timeout(Duration::from_millis(300), foreign.recv_from(&mut buf));
    assert!(answer.await.is_err(), "no acknowledge to a stranger");
    assert_eq!(iface.next(100).await, None);
    assert_eq!(seen(&bus), None);
    // the interface's own request with the same counter is still expected
    iface.indicate(ind(6)).await;
    assert_eq!(seen(&bus), Some((Data::short(6), 1)));
}

/// A damaged datagram is dropped and the tunnel goes on: bytes that are no
/// frame are not acknowledged; a tunnelling request whose cEMI frame is
/// damaged is acknowledged (its counter is used up) and its telegram
/// dropped.
#[tokio::test]
async fn a_damaged_datagram_is_dropped() {
    let (bus, mut iface) = open().await;
    // no KNXnet/IP header
    iface
        .sock
        .send_to(&[0xDE, 0xAD, 0xBE, 0xEF], iface.peer)
        .await
        .unwrap();
    // a tunnelling request cut short
    let mut cut = Frame::TunnellingRequest {
        channel: CHANNEL,
        seq: 0,
        cemi: ind(1),
    }
    .encode()
    .unwrap();
    cut.truncate(cut.len() - 3);
    iface.sock.send_to(&cut, iface.peer).await.unwrap();
    assert_eq!(iface.next(300).await, None);
    assert_eq!(bus.dead(), None);

    // a whole frame with a damaged cEMI frame: acknowledged, not taken
    iface.indicate(vec![0x29, 0x00, 0xBC]).await;
    assert_eq!(seen(&bus), None);
    // the next counter is the expected one
    iface.indicate(ind(7)).await;
    assert_eq!(seen(&bus), Some((Data::short(7), 1)));
    assert_eq!(bus.dead(), None);
}

/// A telegram whose caller stopped waiting before the task took it from
/// the queue (an action dropped with its stopped connection) is never sent.
#[tokio::test]
async fn a_withdrawn_telegram_is_not_sent() {
    let (bus, mut iface) = open().await;
    let sender = bus.clone();
    let first = tokio::spawn(async move { sender.send(GA, Apci::Write, Data::short(1)).await });
    let Some(Frame::TunnellingRequest { seq: 0, cemi, .. }) = iface.next(1000).await else {
        panic!("the first request");
    };
    // while it is in flight, one telegram is queued and withdrawn, one kept
    let withdrawn = bus.queue(GA, Apci::Write, Data::short(2)).unwrap();
    let kept = bus.queue(GA, Apci::Write, Data::short(3)).unwrap();
    drop(withdrawn);
    iface.ack(0).await;
    let con = LData::decode(&cemi)
        .unwrap()
        .with_code(MessageCode::DataCon)
        .encode()
        .unwrap();
    iface.indicate(con).await;
    assert_eq!(first.await.unwrap(), Ok(()));

    let Some(Frame::TunnellingRequest { seq: 1, cemi, .. }) = iface.next(1000).await else {
        panic!("the kept request");
    };
    let telegram = LData::decode(&cemi).unwrap();
    assert_eq!(
        telegram.as_group(),
        Some((GA, Apci::Write, &Data::short(3))),
        "the withdrawn telegram was skipped"
    );
    iface.ack(1).await;
    let con = telegram.with_code(MessageCode::DataCon).encode().unwrap();
    iface.indicate(con).await;
    assert_eq!(kept.sent().await, Ok(()));
    assert_eq!(iface.next(300).await, None, "nothing else");
}

/// The tests with an interface that never stops sending take turns: one is enough for the machine.
static FLOODS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Datagrams to whoever sends the first one to its address, without end, until it is dropped.
struct Flood {
    addr: SocketAddrV4,
    _alive: std::sync::Arc<()>,
}

impl Flood {
    fn new(frame: &Frame) -> Flood {
        let sock = std::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let SocketAddr::V4(addr) = sock.local_addr().unwrap() else {
            panic!("IPv4");
        };
        let alive = std::sync::Arc::new(());
        let on = std::sync::Arc::downgrade(&alive);
        let bytes = frame.encode().unwrap();
        std::thread::spawn(move || {
            sock.set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            let Ok((_, peer)) = sock.recv_from(&mut [0u8; 512]) else {
                return;
            };
            // several senders, each with a socket of its own: the queue of the peer must never
            // be empty
            std::thread::scope(|s| {
                for _ in 0..6 {
                    s.spawn(|| {
                        let sock = std::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                        while on.strong_count() > 0 {
                            // a full queue is no reason to stop
                            sock.send_to(&bytes, peer).ok();
                        }
                    });
                }
            });
        });
        Flood {
            addr,
            _alive: alive,
        }
    }
}

/// The connect ends at its timeout while the interface sends other datagrams.
#[tokio::test(flavor = "multi_thread")]
async fn a_connect_ends_while_the_interface_keeps_sending() {
    use wyrm_link_knx::bus::OpenError;

    let _alone = FLOODS.lock().await;
    let flood = Flood::new(&ack(0));
    let cfg = TunnelCfg {
        host: "127.0.0.1".into(),
        port: flood.addr.port(),
        nat: false,
        timeout: Duration::from_millis(300),
        heartbeat: Duration::from_secs(600),
        rate_per_s: 1000,
    };
    // on a task of its own: the bound holds whatever the connect does
    let opened = tokio::spawn(async move { Bus::tunnel(cfg).await.map(|_| ()) });
    let ended = tokio::time::timeout(Duration::from_secs(10), opened).await;
    drop(flood);
    let opened = ended.expect("the connect goes on").unwrap();
    assert!(matches!(opened, Err(OpenError::Timeout(300))), "{opened:?}");
}

/// A search ends at its time while one interface answers without end, and has that one.
#[tokio::test(flavor = "multi_thread")]
async fn a_search_ends_while_an_interface_keeps_answering() {
    use wyrm_link_knx::proto::DeviceInfo;

    let _alone = FLOODS.lock().await;
    let flood = Flood::new(&Frame::SearchResponse {
        control: Hpai(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 3671)),
        device: DeviceInfo {
            medium: 0x02,
            address: IndividualAddr(0x1100),
            serial: [0; 6],
            mac: [0; 6],
            name: "one".into(),
        },
    });
    let to = flood.addr;
    let search = tokio::spawn(async move {
        wyrm_link_knx::bus::search(to, Ipv4Addr::LOCALHOST, Duration::from_millis(300)).await
    });
    let ended = tokio::time::timeout(Duration::from_secs(10), search).await;
    drop(flood);
    let found = ended.expect("the search goes on").unwrap().unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].device.name, "one");
}
