//! A CAN bus simulator for tests and demos: the far end of a `udp_bridge`
//! connection, speaking cannelloni over UDP. It sends frames once or on a
//! cycle, error frames, J1939 messages (BAM for more than 8 bytes),
//! answers J1939 requests, can contend for the link's J1939 address, and
//! records every frame the link sends.

use crate::canopen::{self, sdo};
use crate::frame::{self, BusError, Frame, Key, Rx};
use crate::j1939::{self, J1939Id, Name};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::net::UdpSocket;
use tokio::time::Instant;

/// How often the simulator looks at its cycles.
const STEP: Duration = Duration::from_millis(5);

struct Cyclic {
    frame: Frame,
    period: Duration,
    next: Instant,
}

#[derive(Default)]
struct Inner {
    cyclic: BTreeMap<Key, Cyclic>,
    received: Vec<Frame>,
    /// PGN → (source, data): answered when the link requests it.
    answers: BTreeMap<u32, (u8, Vec<u8>)>,
    /// A node that claims the same address with this NAME.
    contender: Option<(Name, u8)>,
    seq: u8,
    /// CANopen nodes by id.
    nodes: BTreeMap<u8, CoNode>,
}

/// A TPDO a simulated node sends: COB-ID, period, mapped objects.
struct SimTpdo {
    cob: u32,
    period: Duration,
    next: Instant,
    map: Vec<(u16, u8)>,
}

/// A simulated CANopen node: an object dictionary behind an SDO server,
/// NMT, heartbeat, node guarding and TPDOs (sent while operational).
struct CoNode {
    od: BTreeMap<(u16, u8), Vec<u8>>,
    read_only: BTreeSet<(u16, u8)>,
    state: u8,
    heartbeat: Option<(Duration, Instant)>,
    boot: bool,
    toggle: bool,
    silent: bool,
    server: sdo::Server,
    tpdos: Vec<SimTpdo>,
}

impl CoNode {
    /// The frames this node answers `f` with.
    fn on_frame(&mut self, n: u8, f: &Frame) -> Vec<Frame> {
        if f.key.extended || self.silent {
            return Vec::new();
        }
        let id = f.key.id;
        if id == canopen::COB_NMT {
            let (Some(&cs), Some(&to)) = (f.data.first(), f.data.get(1)) else {
                return Vec::new();
            };
            if to != 0 && to != n {
                return Vec::new();
            }
            match cs {
                0x01 => self.state = 0x05,
                0x02 => self.state = 0x04,
                0x80 => self.state = 0x7F,
                0x81 | 0x82 => {
                    self.state = 0x7F;
                    return vec![canopen::plain(
                        canopen::COB_NMT_ERROR + u32::from(n),
                        vec![0],
                    )];
                }
                _ => {}
            }
            return Vec::new();
        }
        if id == canopen::COB_NMT_ERROR + u32::from(n) && f.rtr {
            let b = self.state | if self.toggle { 0x80 } else { 0 };
            self.toggle = !self.toggle;
            return vec![canopen::plain(id, vec![b])];
        }
        if id == canopen::COB_SDO_RX + u32::from(n) {
            let od = &self.od;
            let ro = &self.read_only;
            let served = self.server.on_request(
                &f.data,
                |i, s| od.get(&(i, s)).cloned().ok_or(0x0602_0000),
                |i, s| {
                    if ro.contains(&(i, s)) {
                        Err(0x0601_0002)
                    } else {
                        Ok(())
                    }
                },
            );
            let answer = match served {
                None => return Vec::new(),
                Some(sdo::Served::Answer(a)) => a,
                Some(sdo::Served::Stored {
                    index,
                    sub,
                    data,
                    answer,
                }) => {
                    self.od.insert((index, sub), data);
                    answer
                }
            };
            return vec![canopen::plain(
                canopen::COB_SDO_TX + u32::from(n),
                answer.to_vec(),
            )];
        }
        Vec::new()
    }

    /// The frames due now: boot-up, heartbeat, TPDOs.
    fn due(&mut self, n: u8, now: Instant) -> Vec<Frame> {
        let mut out = Vec::new();
        if self.silent {
            return out;
        }
        let hb = canopen::COB_NMT_ERROR + u32::from(n);
        if self.boot {
            self.boot = false;
            self.state = 0x7F;
            out.push(canopen::plain(hb, vec![0]));
        }
        if let Some((period, next)) = &mut self.heartbeat {
            if *next <= now {
                *next = now + *period;
                out.push(canopen::plain(hb, vec![self.state]));
            }
        }
        if self.state == 0x05 {
            for t in &mut self.tpdos {
                if t.next <= now {
                    t.next = now + t.period;
                    let data: Vec<u8> = t
                        .map
                        .iter()
                        .flat_map(|k| self.od.get(k).cloned().unwrap_or_default())
                        .take(8)
                        .collect();
                    out.push(canopen::plain(t.cob, data));
                }
            }
        }
        out
    }
}

/// A running simulator; it stops when dropped.
pub struct Sim {
    sock: Arc<UdpSocket>,
    peer: SocketAddr,
    inner: Arc<Mutex<Inner>>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Sim {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Start a simulator on `listen` that sends to the link at `peer`.
pub async fn spawn(listen: &str, peer: SocketAddr) -> io::Result<Sim> {
    let sock = Arc::new(UdpSocket::bind(listen).await?);
    let inner = Arc::new(Mutex::new(Inner::default()));
    let task = tokio::spawn(run(Arc::clone(&sock), peer, Arc::clone(&inner)));
    Ok(Sim {
        sock,
        peer,
        inner,
        task,
    })
}

fn lock(inner: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    inner.lock().unwrap_or_else(|p| p.into_inner())
}

async fn put(sock: &UdpSocket, peer: SocketAddr, inner: &Mutex<Inner>, frames: &[Frame]) {
    let seq = {
        let mut i = lock(inner);
        i.seq = i.seq.wrapping_add(1);
        i.seq
    };
    let d = frame::encode_datagram(seq, frames);
    if let Err(e) = sock.send_to(&d, peer).await {
        tracing::debug!("sim: send: {e}");
    }
}

async fn j1939_frames(
    sock: &UdpSocket,
    peer: SocketAddr,
    inner: &Mutex<Inner>,
    id: J1939Id,
    data: &[u8],
) {
    for (i, f) in j1939::message_frames(id, data).into_iter().enumerate() {
        if i > 1 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        put(sock, peer, inner, std::slice::from_ref(&f)).await;
    }
}

async fn run(sock: Arc<UdpSocket>, peer: SocketAddr, inner: Arc<Mutex<Inner>>) {
    let mut tick = tokio::time::interval(STEP);
    let mut buf = vec![0u8; 2048];
    loop {
        tokio::select! {
            got = sock.recv_from(&mut buf) => {
                let Ok((n, _from)) = got else { return };
                let Ok(rx) = frame::decode_datagram(buf.get(..n).unwrap_or(&[])) else {
                    continue;
                };
                for r in rx {
                    let Rx::Frame(f) = r else { continue };
                    let answers: Vec<Frame> = {
                        let mut i = lock(&inner);
                        i.received.push(f.clone());
                        i.nodes
                            .iter_mut()
                            .flat_map(|(n, node)| node.on_frame(*n, &f))
                            .collect()
                    };
                    for a in answers {
                        put(&sock, peer, &inner, &[a]).await;
                    }
                    if !f.key.extended {
                        continue;
                    }
                    let id = J1939Id::parse(f.key.id);
                    let (answer, contender) = {
                        let i = lock(&inner);
                        let answer = match id.pgn {
                            j1939::PGN_REQUEST => j1939::requested(&f.data)
                                .and_then(|pgn| i.answers.get(&pgn).map(|a| (pgn, a.clone()))),
                            _ => None,
                        };
                        (answer, i.contender)
                    };
                    if let Some((pgn, (source, data))) = answer {
                        let to = J1939Id { priority: 6, pgn, source, destination: id.source };
                        j1939_frames(&sock, peer, &inner, to, &data).await;
                    }
                    if let Some((name, address)) = contender {
                        if id.pgn == j1939::PGN_ADDRESS_CLAIMED && id.source == address {
                            let claim = j1939::address_claimed(name, address);
                            put(&sock, peer, &inner, &[claim]).await;
                        }
                    }
                }
            }
            _ = tick.tick() => {
                let now = Instant::now();
                let due: Vec<Frame> = {
                    let mut i = lock(&inner);
                    let mut due: Vec<Frame> = i
                        .cyclic
                        .values_mut()
                        .filter(|c| c.next <= now)
                        .map(|c| {
                            c.next = now + c.period;
                            c.frame.clone()
                        })
                        .collect();
                    for (n, node) in &mut i.nodes {
                        due.extend(node.due(*n, now));
                    }
                    due
                };
                if !due.is_empty() {
                    put(&sock, peer, &inner, &due).await;
                }
            }
        }
    }
}

impl Sim {
    pub fn addr(&self) -> io::Result<SocketAddr> {
        self.sock.local_addr()
    }

    /// Send `f` every `period` (replacing a cycle of the same identifier).
    pub fn cyclic(&self, f: Frame, period: Duration) {
        lock(&self.inner).cyclic.insert(
            f.key,
            Cyclic {
                frame: f,
                period,
                next: Instant::now(),
            },
        );
    }

    /// Stop the cycle of `key`: the message goes silent.
    pub fn stop(&self, key: Key) {
        lock(&self.inner).cyclic.remove(&key);
    }

    /// Send frames once, in one datagram.
    pub async fn send(&self, frames: &[Frame]) {
        put(&self.sock, self.peer, &self.inner, frames).await;
    }

    /// Send a J1939 message: one frame, or a BAM.
    pub async fn send_j1939(&self, pgn: u32, source: u8, destination: u8, data: &[u8]) {
        let id = J1939Id {
            priority: 6,
            pgn,
            source,
            destination,
        };
        j1939_frames(&self.sock, self.peer, &self.inner, id, data).await;
    }

    /// Send the frames of a CMDT session (RTS and every packet) from
    /// `source` to `destination` without waiting for a CTS: what a passive
    /// reader sees of a session between two other nodes.
    pub async fn send_cmdt(&self, pgn: u32, source: u8, destination: u8, data: &[u8]) {
        let size = u16::try_from(data.len()).unwrap_or(0).to_le_bytes();
        let packets = u8::try_from(data.len().div_ceil(7)).unwrap_or(0);
        let [p0, p1, p2, _] = pgn.to_le_bytes();
        let cm = J1939Id {
            priority: 7,
            pgn: j1939::PGN_TP_CM,
            source,
            destination,
        };
        let dt = J1939Id {
            pgn: j1939::PGN_TP_DT,
            ..cm
        };
        let mk = |id: J1939Id, data: Vec<u8>| Frame {
            key: id.key(),
            rtr: false,
            fd: false,
            brs: false,
            esi: false,
            data,
        };
        let mut frames = vec![mk(
            cm,
            vec![16, size[0], size[1], packets, 0xFF, p0, p1, p2],
        )];
        // the receiver's CTS, as it would be on the bus
        frames.push(mk(
            J1939Id {
                source: destination,
                destination: source,
                ..cm
            },
            vec![17, packets, 1, 0xFF, 0xFF, p0, p1, p2],
        ));
        for (i, chunk) in data.chunks(7).enumerate() {
            let mut d = vec![u8::try_from(i + 1).unwrap_or(0)];
            d.extend_from_slice(chunk);
            d.resize(8, 0xFF);
            frames.push(mk(dt, d));
        }
        for f in frames {
            put(&self.sock, self.peer, &self.inner, &[f]).await;
        }
    }

    /// Send an error frame.
    pub async fn error(&self, e: BusError) {
        let seq = {
            let mut i = lock(&self.inner);
            i.seq = i.seq.wrapping_add(1);
            i.seq
        };
        let d = frame::encode_error(seq, &e);
        if let Err(e) = self.sock.send_to(&d, self.peer).await {
            tracing::debug!("sim: send: {e}");
        }
    }

    /// Answer a request for `pgn` with `data` from `source`.
    pub fn answer(&self, pgn: u32, source: u8, data: Vec<u8>) {
        lock(&self.inner).answers.insert(pgn, (source, data));
    }

    /// Claim `address` with `name` whenever the link claims it.
    pub fn contend(&self, name: Name, address: u8) {
        lock(&self.inner).contender = Some((name, address));
    }

    /// The frames the link sent.
    pub fn received(&self) -> Vec<Frame> {
        lock(&self.inner).received.clone()
    }
}

impl Sim {
    /// Add CANopen node `n` with the object dictionary `od`; it boots
    /// (boot-up, then pre-operational) on the next step.
    pub fn canopen(&self, n: u8, od: &[((u16, u8), Vec<u8>)]) {
        lock(&self.inner).nodes.insert(
            n,
            CoNode {
                od: od.iter().cloned().collect(),
                read_only: BTreeSet::new(),
                state: 0x7F,
                heartbeat: None,
                boot: true,
                toggle: false,
                silent: false,
                server: sdo::Server::default(),
                tpdos: Vec::new(),
            },
        );
    }

    fn node<R>(&self, n: u8, f: impl FnOnce(&mut CoNode) -> R) -> Option<R> {
        lock(&self.inner).nodes.get_mut(&n).map(f)
    }

    /// Send a heartbeat of node `n` every `period`.
    pub fn heartbeat(&self, n: u8, period: Duration) {
        self.node(n, |c| c.heartbeat = Some((period, Instant::now())));
    }

    /// Send a TPDO of node `n` on `cob` every `period` while operational:
    /// the bytes of the `map`ped objects, in order.
    pub fn tpdo(&self, n: u8, cob: u32, period: Duration, map: &[(u16, u8)]) {
        self.node(n, |c| {
            c.tpdos.push(SimTpdo {
                cob,
                period,
                next: Instant::now(),
                map: map.to_vec(),
            });
        });
    }

    /// Set an object of node `n`.
    pub fn set_object(&self, n: u8, index: u16, sub: u8, data: Vec<u8>) {
        self.node(n, |c| c.od.insert((index, sub), data));
    }

    /// An object of node `n`.
    pub fn object(&self, n: u8, index: u16, sub: u8) -> Option<Vec<u8>> {
        self.node(n, |c| c.od.get(&(index, sub)).cloned()).flatten()
    }

    /// Refuse SDO writes of an object of node `n`.
    pub fn read_only(&self, n: u8, index: u16, sub: u8) {
        self.node(n, |c| c.read_only.insert((index, sub)));
    }

    /// Node `n` stops (or starts again) sending and answering.
    pub fn silence(&self, n: u8, silent: bool) {
        self.node(n, |c| c.silent = silent);
    }

    /// The NMT state byte of node `n`.
    pub fn nmt_state(&self, n: u8) -> Option<u8> {
        self.node(n, |c| c.state)
    }

    /// Send an emergency of node `n`.
    pub async fn emcy(&self, n: u8, code: u16, register: u8, data: [u8; 5]) {
        let [lo, hi] = code.to_le_bytes();
        let mut d = vec![lo, hi, register];
        d.extend_from_slice(&data);
        let f = canopen::plain(canopen::COB_EMCY + u32::from(n), d);
        put(&self.sock, self.peer, &self.inner, &[f]).await;
    }
}

/// A classic data frame (for tests and the demo).
pub fn data_frame(id: u32, extended: bool, data: &[u8]) -> Frame {
    Frame {
        key: Key { id, extended },
        rtr: false,
        fd: data.len() > 8,
        brs: false,
        esi: false,
        data: data.to_vec(),
    }
}
