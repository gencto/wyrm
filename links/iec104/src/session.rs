//! One client of the controlled station (ADR 0064 part 2): a task that
//! owns the client's TCP stream and speaks the APCI from the station's
//! side (IEC 60870-5-104 §5).
//!
//! * STARTDT act and STOPDT act are confirmed at once; I-frames go out
//!   only while data transfer is started.
//! * N(S)/N(R) as in [`crate::channel`]: a received N(S) out of order, or
//!   an N(R) that acknowledges a frame not sent, ends the session; at most
//!   `k` sent I-frames wait for their acknowledgement; received ones are
//!   acknowledged after `w` or `t2`; a sent I-frame or TESTFR act not
//!   acknowledged in `t1` ends it; `t3` without a frame sends TESTFR act.
//! * An ASDU received while data transfer is not started is acknowledged
//!   and dropped: not handed on, not answered (nothing may be sent then).
//! * Every other ASDU goes to the owner task as an [`Up::Ask`]; what
//!   the station sends (answers and spontaneous data) comes back through
//!   the session's queue.
//! * Redundancy groups (IEC 104 edition 2): STARTDT is told to the owner
//!   ([`Up::Started`]), which stops the group's other connection
//!   ([`Client::stop`]). A session that stops data transfer (STOPDT from
//!   the client, or stopped by the owner) or ends hands the spontaneous
//!   data it has not sent, and the sent ones not yet acknowledged, back
//!   to the owner ([`Up::Stopped`], [`Up::Leave`]) for the group's next
//!   started connection: at least once, a value may come twice. An ASDU of a type the link does not know is
//!   mirrored at once with COT 44 (unknown type), one with a cause it does
//!   not know with COT 45, both negative.

use crate::apci::{self, Decoder, Frame, FrameError, UFunction};
use crate::asdu::{Asdu, AsduError, Cause};
use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::{mpsc, Notify};
use tokio::time::Instant;
use tracing::{debug, trace};

/// Settings of a session.
#[derive(Debug, Clone, Copy)]
pub struct Cfg {
    pub k: u16,
    pub w: u16,
    pub t1: Duration,
    pub t2: Duration,
    pub t3: Duration,
    /// Bound on each write, and on handing a request to the owner task.
    pub timeout: Duration,
}

/// One ASDU the station sends to a client.
#[derive(Debug)]
pub struct Out {
    pub asdu: Asdu,
    /// Spontaneous data (given back to a redundancy group when not
    /// delivered), not an answer.
    pub event: bool,
}

/// The owner task's handle of a session.
#[derive(Debug, Clone)]
pub struct Client {
    pub id: u64,
    pub peer: SocketAddr,
    /// The redundancy group the client belongs to (its index).
    pub group: Option<usize>,
    /// What the station sends to this client.
    pub tx: mpsc::Sender<Out>,
    /// Data transfer is started (STARTDT): spontaneous data goes to it.
    pub started: Arc<AtomicBool>,
    /// Ends the session (its queue overflowed).
    pub kill: Arc<Notify>,
    /// Stops data transfer: another connection of the group started.
    pub stop: Arc<Notify>,
}

impl Client {
    pub fn is_started(&self) -> bool {
        self.started.load(Ordering::Relaxed)
    }

    /// Queue an answer for the client; `false`: the session is gone, or
    /// its queue is full and it is told to end.
    pub fn send(&self, a: Asdu) -> bool {
        self.offer(a, false).is_ok()
    }

    /// Queue spontaneous data; `Err` gives it back when the session is
    /// gone or its queue is full (and it is told to end).
    pub fn event(&self, a: Asdu) -> Result<(), Asdu> {
        self.offer(a, true)
    }

    fn offer(&self, asdu: Asdu, event: bool) -> Result<(), Asdu> {
        match self.tx.try_send(Out { asdu, event }) {
            Ok(()) => Ok(()),
            Err(mpsc::error::TrySendError::Full(o)) => {
                debug!(peer = %self.peer, "client's queue is full: closed");
                self.kill.notify_one();
                Err(o.asdu)
            }
            Err(mpsc::error::TrySendError::Closed(o)) => Err(o.asdu),
        }
    }

    /// Stop the client's data transfer (the group started another).
    pub fn stop(&self) {
        self.started.store(false, Ordering::Relaxed);
        self.stop.notify_one();
    }
}

/// What sessions and the listener tell the owner task.
#[derive(Debug)]
pub enum Up {
    /// A client's ASDU, received then.
    Ask {
        client: u64,
        asdu: Asdu,
        at: Instant,
    },
    Join(Client),
    /// The client started data transfer (STARTDT).
    Started(u64),
    /// The client's data transfer stopped: the spontaneous data it did
    /// not deliver, oldest first.
    Stopped {
        client: u64,
        back: Vec<Asdu>,
    },
    /// The session ended, with the data it did not deliver.
    Leave {
        client: u64,
        back: Vec<Asdu>,
    },
    /// The listener stopped (why).
    Down(String),
}

/// Why a session ended.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum End {
    #[error("closed by the client")]
    FarSide,
    #[error("read: {0}")]
    Read(std::io::ErrorKind),
    #[error("write: {0}")]
    Write(std::io::ErrorKind),
    #[error("write: timed out")]
    WriteTimeout,
    #[error("{0}")]
    Frame(FrameError),
    #[error("{0}")]
    Encode(AsduError),
    #[error("no acknowledgement of a sent frame in t1")]
    T1,
    #[error("received N(S) {got}, expected {want}")]
    Sequence { got: u16, want: u16 },
    #[error("received N(R) {0} acknowledges a frame not sent")]
    Ack(u16),
    #[error("its queue overflowed")]
    Overflow,
    #[error("the station stopped")]
    Released,
}

/// Run one client's session until it ends; the owner hears of it by
/// [`Up::Join`] first and [`Up::Leave`] last.
pub async fn run<S>(
    stream: S,
    cfg: Cfg,
    client: Client,
    rx: mpsc::Receiver<Out>,
    up: mpsc::Sender<Up>,
) where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let id = client.id;
    let peer = client.peer;
    let started = client.started.clone();
    let kill = client.kill.clone();
    let stop = client.stop.clone();
    if up.send(Up::Join(client)).await.is_err() {
        return;
    }
    let (rd, wr) = tokio::io::split(stream);
    let mut s = Session {
        wr,
        cfg,
        id,
        up: up.clone(),
        started,
        decoder: Decoder::default(),
        vs: 0,
        vr: 0,
        unacked: VecDeque::new(),
        owed: 0,
        owed_at: None,
        heard_at: Instant::now(),
        test_at: None,
        out: Vec::with_capacity(apci::MAX_LENGTH + 2),
        stopped: false,
    };
    let mut rx = rx;
    let why = s.run(rd, &mut rx, kill, stop).await;
    debug!(%peer, "client session ends: {why}");
    let back = s.give_back(&mut rx);
    if up.send(Up::Leave { client: id, back }).await.is_err() {
        trace!("the owner does not hear of the leave");
    }
}

struct Session<W> {
    wr: W,
    cfg: Cfg,
    id: u64,
    up: mpsc::Sender<Up>,
    started: Arc<AtomicBool>,
    decoder: Decoder,
    vs: u16,
    vr: u16,
    /// N(S), send time and, for spontaneous data, the ASDU of the sent
    /// I-frames not yet acknowledged.
    unacked: VecDeque<(u16, Instant, Option<Asdu>)>,
    owed: u16,
    owed_at: Option<Instant>,
    heard_at: Instant,
    test_at: Option<Instant>,
    out: Vec<u8>,
    /// Data transfer stopped since the owner last heard.
    stopped: bool,
}

async fn sleep_until(at: Option<Instant>) {
    match at {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

impl<W: AsyncWrite + Unpin> Session<W> {
    async fn run<R: AsyncRead + Unpin>(
        &mut self,
        mut rd: R,
        rx: &mut mpsc::Receiver<Out>,
        kill: Arc<Notify>,
        stop: Arc<Notify>,
    ) -> End {
        let mut buf = [0u8; 2048];
        loop {
            let open = self.started.load(Ordering::Relaxed)
                && self.unacked.len() < usize::from(self.cfg.k);
            let r = tokio::select! {
                r = rd.read(&mut buf) => match r {
                    Ok(0) => Err(End::FarSide),
                    Ok(n) => match buf.get(..n) {
                        Some(bytes) => self.on_bytes(bytes).await,
                        None => Ok(()),
                    },
                    Err(e) => Err(End::Read(e.kind())),
                },
                a = rx.recv(), if open => match a {
                    Some(a) => self.send_asdu(a).await,
                    None => Err(End::Released),
                },
                () = sleep_until(self.next_deadline()) => self.on_deadline().await,
                () = kill.notified() => Err(End::Overflow),
                () = stop.notified() => {
                    debug!("data transfer stopped: another connection of the group started");
                    self.started.store(false, Ordering::Relaxed);
                    self.stopped = true;
                    Ok(())
                }
            };
            if let Err(why) = r {
                return why;
            }
            if std::mem::take(&mut self.stopped) {
                let back = self.give_back(rx);
                let up = Up::Stopped {
                    client: self.id,
                    back,
                };
                if self.up.send(up).await.is_err() {
                    return End::Released;
                }
            }
        }
    }

    /// The spontaneous data not delivered: the sent ones not yet
    /// acknowledged, then the queued ones (answers queued are dropped).
    fn give_back(&mut self, rx: &mut mpsc::Receiver<Out>) -> Vec<Asdu> {
        let mut back: Vec<Asdu> = self
            .unacked
            .iter_mut()
            .filter_map(|(_, _, a)| a.take())
            .collect();
        let mut answers = 0usize;
        while let Ok(o) = rx.try_recv() {
            if o.event {
                back.push(o.asdu);
            } else {
                answers += 1;
            }
        }
        if answers > 0 {
            debug!("{answers} answers not sent: data transfer stopped");
        }
        back
    }

    fn next_deadline(&self) -> Option<Instant> {
        let t1 = self.cfg.t1;
        [
            self.unacked.front().map(|(_, at, _)| *at + t1),
            self.test_at.map(|at| at + t1),
            self.owed_at.map(|at| at + self.cfg.t2),
            self.test_at
                .is_none()
                .then_some(self.heard_at + self.cfg.t3),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    async fn on_deadline(&mut self) -> Result<(), End> {
        let now = Instant::now();
        let t1 = self.cfg.t1;
        if self
            .unacked
            .front()
            .is_some_and(|(_, at, _)| *at + t1 <= now)
            || self.test_at.is_some_and(|at| at + t1 <= now)
        {
            return Err(End::T1);
        }
        if self.owed_at.is_some_and(|at| at + self.cfg.t2 <= now) {
            self.send_s().await?;
        }
        if self.test_at.is_none() && self.heard_at + self.cfg.t3 <= now {
            self.send_u(UFunction::TestFrAct).await?;
            self.test_at = Some(now);
        }
        Ok(())
    }

    async fn flush(&mut self) -> Result<(), End> {
        match tokio::time::timeout(self.cfg.timeout, self.wr.write_all(&self.out)).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(e)) => Err(End::Write(e.kind())),
            Err(_elapsed) => Err(End::WriteTimeout),
        }
    }

    async fn send_u(&mut self, f: UFunction) -> Result<(), End> {
        self.out.clear();
        Frame::U(f).encode_into(&mut self.out).map_err(End::Frame)?;
        trace!("send {}", f.name());
        self.flush().await
    }

    async fn send_s(&mut self) -> Result<(), End> {
        self.out.clear();
        Frame::S { nr: self.vr }
            .encode_into(&mut self.out)
            .map_err(End::Frame)?;
        self.owed = 0;
        self.owed_at = None;
        self.flush().await
    }

    async fn send_asdu(&mut self, o: Out) -> Result<(), End> {
        let a = &o.asdu;
        trace!(
            "send {} cause {} to {}",
            a.ty.name(),
            a.cot.cause.name(),
            a.ca
        );
        let bytes = a.encode().map_err(End::Encode)?;
        self.send_i(bytes, o.event.then_some(o.asdu)).await
    }

    async fn send_i(&mut self, asdu: Vec<u8>, event: Option<Asdu>) -> Result<(), End> {
        self.out.clear();
        Frame::I {
            ns: self.vs,
            nr: self.vr,
            asdu,
        }
        .encode_into(&mut self.out)
        .map_err(End::Frame)?;
        self.flush().await?;
        self.unacked.push_back((self.vs, Instant::now(), event));
        self.vs = apci::next(self.vs);
        self.owed = 0;
        self.owed_at = None;
        Ok(())
    }

    async fn on_bytes(&mut self, bytes: &[u8]) -> Result<(), End> {
        self.decoder.feed(bytes);
        while let Some(frame) = self.decoder.next_frame() {
            let frame = frame.map_err(End::Frame)?;
            self.heard_at = Instant::now();
            self.on_frame(frame).await?;
        }
        Ok(())
    }

    fn acknowledged(&mut self, nr: u16) -> Result<(), End> {
        let len = self.unacked.len();
        let base = self.unacked.front().map_or(self.vs, |(ns, _, _)| *ns);
        let n = usize::from(apci::distance(base, nr));
        if n > len {
            return Err(End::Ack(nr));
        }
        self.unacked.drain(..n);
        Ok(())
    }

    async fn on_frame(&mut self, frame: Frame) -> Result<(), End> {
        match frame {
            Frame::U(f) => match f {
                UFunction::StartDtAct => {
                    // the owner hears first: it stops the group's other
                    // connection before any data goes out here
                    let up = Up::Started(self.id);
                    if self.up.send(up).await.is_err() {
                        return Err(End::Released);
                    }
                    self.started.store(true, Ordering::Relaxed);
                    self.send_u(UFunction::StartDtCon).await?;
                }
                UFunction::StopDtAct => {
                    if self.started.swap(false, Ordering::Relaxed) {
                        self.stopped = true;
                    }
                    self.send_u(UFunction::StopDtCon).await?;
                }
                UFunction::TestFrAct => self.send_u(UFunction::TestFrCon).await?,
                UFunction::TestFrCon => self.test_at = None,
                other => debug!("{} from a client: ignored", other.name()),
            },
            Frame::S { nr } => self.acknowledged(nr)?,
            Frame::I { ns, nr, asdu } => {
                if ns != self.vr {
                    return Err(End::Sequence {
                        got: ns,
                        want: self.vr,
                    });
                }
                self.vr = apci::next(self.vr);
                self.acknowledged(nr)?;
                self.owed += 1;
                if self.owed_at.is_none() {
                    self.owed_at = Some(Instant::now());
                }
                match Asdu::decode(&asdu) {
                    // STOPDT: no answer could go out, so nothing is done
                    _ if !self.started.load(Ordering::Relaxed) => {
                        debug!("ASDU dropped: data transfer is not started");
                    }
                    Ok(a) => self.ask(a).await,
                    Err(e @ (AsduError::UnknownType(_) | AsduError::UnknownCause(_))) => {
                        debug!("ASDU refused: {e}");
                        let cause = match e {
                            AsduError::UnknownType(_) => Cause::UnknownType,
                            _ => Cause::UnknownCause,
                        };
                        if let Some(m) = mirror(asdu, cause) {
                            self.send_i(m, None).await?;
                        }
                    }
                    Err(e) => debug!("ASDU dropped: {e}"),
                }
                if self.owed >= self.cfg.w {
                    self.send_s().await?;
                }
            }
        }
        Ok(())
    }

    /// Hand an ASDU to the owner task; one it cannot take in time is
    /// dropped (the client's own timeout tells it).
    async fn ask(&mut self, asdu: Asdu) {
        let ask = Up::Ask {
            client: self.id,
            asdu,
            at: Instant::now(),
        };
        match tokio::time::timeout(self.cfg.timeout, self.up.send(ask)).await {
            Ok(Ok(())) => {}
            Ok(Err(_closed)) => trace!("the owner is gone"),
            Err(_elapsed) => debug!("request dropped: the station is busy"),
        }
    }
}

/// The octets of an ASDU sent back negative with `cause` (P/N set, T
/// kept); `None` when it is too short to have a cause.
pub fn mirror(mut asdu: Vec<u8>, cause: Cause) -> Option<Vec<u8>> {
    let cot = asdu.get_mut(2)?;
    *cot = (*cot & 0x80) | 0x40 | cause.code();
    Some(asdu)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirrored_octets() {
        // type 200, one object, cause 6 with T set, originator 3, CA 1
        let m = mirror(vec![200, 1, 0x86, 3, 1, 0, 1, 0, 0], Cause::UnknownType).unwrap();
        assert_eq!(m, vec![200, 1, 0x80 | 0x40 | 44, 3, 1, 0, 1, 0, 0]);
        assert!(mirror(vec![200, 1], Cause::UnknownType).is_none());
    }
}
