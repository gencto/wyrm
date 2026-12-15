//! A CAN bus simulator for tests and demos: the far end of a `udp_bridge`
//! connection, speaking cannelloni over UDP. It sends frames once or on a
//! cycle, error frames, J1939 messages (BAM for more than 8 bytes),
//! answers J1939 requests, can contend for the link's J1939 address, and
//! records every frame the link sends.

use crate::frame::{self, BusError, Frame, Key, Rx};
use crate::j1939::{self, J1939Id, Name};
use std::collections::BTreeMap;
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
                    lock(&inner).received.push(f.clone());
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
                    i.cyclic
                        .values_mut()
                        .filter(|c| c.next <= now)
                        .map(|c| {
                            c.next = now + c.period;
                            c.frame.clone()
                        })
                        .collect()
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
