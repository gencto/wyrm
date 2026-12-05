//! One DNP3 channel: a task that owns a byte stream (a TCP socket or a
//! serial line) and speaks the master's side of it.
//!
//! * Requests come one at a time through a [`Chan`]: the task gives each
//!   the next application sequence number of its outstation, sends it and
//!   waits for the response with that sequence (a multi-fragment response
//!   moves the sequence on per fragment). A response with another sequence
//!   is dropped and counted (`dropped`): a late answer is never taken for
//!   the next request.
//! * Every response it takes and every unsolicited response goes into the
//!   measurement image of its outstation ([`Out`]), which polls read; a
//!   fragment with CON is confirmed.
//! * The outstation's link layer requests (link status, reset, test) are
//!   answered.
//! * On a listening connection the task first identifies the outstation
//!   (the source address of its first frame, or the peer's IP) and
//!   registers itself under that identity; a later session of the same
//!   identity replaces it.

use crate::app::{self, Function, Iin};
use crate::link::{Control, Decoder, Frame, Primary, Secondary};
use crate::objects::{self, Data, Item, ObjError, PointType, PointValue};
use crate::transport::{self, Reassembly, Segment};
use std::collections::{BTreeMap, HashMap};
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::{mpsc, oneshot, Notify};
use tokio::time::Instant;
use tracing::{debug, trace};
use wyrm_link_sdk::driver::{Arrival, Outcome};

/// A byte stream a channel runs on.
/// Diagnostic counter: unsolicited responses taken.
pub const UNSOLICITED: &str = "unsolicited";
/// Diagnostic counter: frames or fragments dropped.
pub const DROPPED: &str = "dropped";

pub trait Io: AsyncRead + AsyncWrite + Unpin + Send + 'static {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send + 'static> Io for T {}

/// Requests waiting for a channel at most.
const QUEUE: usize = 32;
/// Outcomes kept for the diagnostics at most (the oldest go first).
const MAX_OUTCOMES: usize = 1024;
/// The DNP3 broadcast addresses (0xFFFD–0xFFFF): never an outstation's own.
const BROADCAST: u16 = 0xFFFD;

/// A value of the image.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub value: PointValue,
    /// The group and variation it came in.
    pub group: u8,
    pub variation: u8,
}

/// What the link keeps of one outstation (by its address).
#[derive(Debug, Default)]
pub struct Out {
    /// The last value of every point, by type and index.
    pub image: BTreeMap<(PointType, u32), Sample>,
    /// The IIN of its last response.
    pub iin: Iin,
    /// The session the schedule below belongs to.
    pub session: u64,
    /// When the last integrity poll of this session answered.
    pub integrity_at: Option<Instant>,
    /// When the last event read of this session answered.
    pub events_at: Option<Instant>,
    /// The outstation said it has events (IIN CLASS_n_EVENTS).
    pub events_waiting: bool,
    /// Unsolicited responses were enabled or disabled in this session.
    pub unsolicited_set: bool,
    /// The last register book read (rows as the table gives them).
    pub book: Option<Vec<crate::book::Row>>,
}

impl Out {
    fn apply(&mut self, items: &[Item], iin: Iin) {
        for i in items {
            if let Data::Point(v) = &i.data {
                self.image.insert(
                    (v.ty, i.index),
                    Sample {
                        value: *v,
                        group: i.group,
                        variation: i.variation,
                    },
                );
            }
        }
        self.iin = iin;
        if iin.has(Iin::CLASS_EVENTS) {
            self.events_waiting = true;
        }
    }
}

/// How a session of a listening connection is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Identity {
    Address(u16),
    Ip(IpAddr),
}

/// A session of a listening connection, as `sessions` lists it.
#[derive(Debug, Clone)]
pub struct SessionInfo {
    pub id: u64,
    pub chan: Chan,
    pub peer: SocketAddr,
    pub address: u16,
    pub since_us: u64,
    pub frames_in: u64,
    pub frames_out: u64,
    kill: Arc<Notify>,
}

/// What the channels of one connection share with the driver.
#[derive(Debug, Default)]
pub struct State {
    pub outs: HashMap<u16, Out>,
    pub sessions: BTreeMap<Identity, SessionInfo>,
    /// Why the channel of a client connection ended.
    pub dead: Option<String>,
    outcomes: Vec<Outcome>,
}

impl State {
    /// The outstation `addr` as seen by session `session`: a new session
    /// starts its schedule again (integrity poll first).
    pub fn out(&mut self, addr: u16, session: u64) -> &mut Out {
        let out = self.outs.entry(addr).or_default();
        if out.session != session {
            out.session = session;
            out.integrity_at = None;
            out.events_at = None;
            out.unsolicited_set = false;
        }
        out
    }

    pub fn record(&mut self, o: Outcome) {
        if self.outcomes.len() >= MAX_OUTCOMES {
            self.outcomes.remove(0);
        }
        self.outcomes.push(o);
    }

    pub fn take_outcomes(&mut self) -> Vec<Outcome> {
        std::mem::take(&mut self.outcomes)
    }

    fn session_mut(&mut self, identity: Option<Identity>, id: u64) -> Option<&mut SessionInfo> {
        self.sessions.get_mut(&identity?).filter(|s| s.id == id)
    }
}

#[derive(Debug, Default)]
pub struct Shared {
    state: Mutex<State>,
}

impl Shared {
    pub fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// What a request got back.
#[derive(Debug, Clone, Default)]
pub struct Answer {
    /// The IIN of every fragment, or-ed.
    pub iin: Iin,
    pub items: Vec<Item>,
    /// Why the objects stopped parsing, if they did.
    pub error: Option<ObjError>,
    /// When the request's last octet was written (µs since 1970).
    pub sent_us: u64,
    /// When the response's first fragment came (µs since 1970).
    pub recv_us: u64,
}

/// Why a request got no answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChanError {
    /// The session is gone.
    #[error("{0}")]
    Closed(String),
    #[error("no answer from outstation {0} in time")]
    Timeout(u16),
    #[error("too many requests wait for the channel")]
    Full,
}

enum Cmd {
    App {
        dest: u16,
        function: Function,
        objects: Vec<u8>,
        reply: oneshot::Sender<Result<Answer, ChanError>>,
    },
    LinkStatus {
        dest: u16,
        reply: oneshot::Sender<Result<(), ChanError>>,
    },
}

/// The handle of a channel: requests go to its task.
#[derive(Debug, Clone)]
pub struct Chan {
    tx: mpsc::Sender<Cmd>,
    /// The session it is (a new one starts the outstation's schedule again).
    pub session: u64,
    timeout: Duration,
}

impl std::fmt::Debug for Cmd {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Cmd::App { dest, function, .. } => write!(f, "{} to {dest}", function.name()),
            Cmd::LinkStatus { dest, .. } => write!(f, "REQUEST_LINK_STATUS to {dest}"),
        }
    }
}

impl Chan {
    /// The bound on waiting for an answer: the channel's own timeout runs
    /// per fragment, this only guards against a task that is gone.
    fn guard(&self) -> Duration {
        self.timeout * 8 + Duration::from_secs(2)
    }

    async fn queue(&self, cmd: Cmd) -> Result<(), ChanError> {
        match tokio::time::timeout(self.timeout, self.tx.send(cmd)).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(_closed)) => Err(ChanError::Closed("the session ended".into())),
            Err(_elapsed) => Err(ChanError::Full),
        }
    }

    /// Send a request to outstation `dest` and wait for its response.
    pub async fn request(
        &self,
        dest: u16,
        function: Function,
        objects: Vec<u8>,
    ) -> Result<Answer, ChanError> {
        let (reply, rx) = oneshot::channel();
        self.queue(Cmd::App {
            dest,
            function,
            objects,
            reply,
        })
        .await?;
        match tokio::time::timeout(self.guard(), rx).await {
            Ok(Ok(r)) => r,
            Ok(Err(_dropped)) => Err(ChanError::Closed("the session ended".into())),
            Err(_elapsed) => Err(ChanError::Timeout(dest)),
        }
    }

    /// REQUEST_LINK_STATUS to `dest`: is it there?
    pub async fn link_status(&self, dest: u16) -> Result<(), ChanError> {
        let (reply, rx) = oneshot::channel();
        self.queue(Cmd::LinkStatus { dest, reply }).await?;
        match tokio::time::timeout(self.guard(), rx).await {
            Ok(Ok(r)) => r,
            Ok(Err(_dropped)) => Err(ChanError::Closed("the session ended".into())),
            Err(_elapsed) => Err(ChanError::Timeout(dest)),
        }
    }
}

/// How a session of a listening connection identifies its outstation.
#[derive(Debug, Clone)]
pub struct Listened {
    pub peer: SocketAddr,
    /// Identify by the peer's IP (else by the first frame's source).
    pub by_ip: bool,
    /// Wait for the first frame this long.
    pub identify: Duration,
    /// The outstation address of a session identified by IP that sent no
    /// frame in time.
    pub default_address: u16,
    /// Where the identified outstations go (`None`: `auto_add` is off).
    pub arrivals: Option<mpsc::Sender<Arrival<crate::Dev>>>,
}

/// Who a channel serves.
#[derive(Debug, Clone)]
pub enum Role {
    /// The one channel of a client or serial connection.
    Client,
    /// A session of a listening connection.
    Listened(Listened),
}

/// Settings of a channel.
#[derive(Debug, Clone, Copy)]
pub struct Cfg {
    pub master: u16,
    /// Bound on each fragment's answer and each write.
    pub timeout: Duration,
    pub id: u64,
}

/// The task of a channel on `io`, for the caller to spawn. It ends when
/// the stream does, when every [`Chan`] is dropped, or when it is aborted.
pub fn start(
    io: Box<dyn Io>,
    cfg: Cfg,
    shared: Arc<Shared>,
    role: Role,
) -> (Chan, impl std::future::Future<Output = ()> + Send + 'static) {
    let (tx, rx) = mpsc::channel(QUEUE);
    let chan = Chan {
        tx,
        session: cfg.id,
        timeout: cfg.timeout,
    };
    let task = Task {
        wr: None,
        cfg,
        shared,
        role,
        chan: Some(chan.clone()),
        decoder: Decoder::default(),
        reasm: HashMap::new(),
        tseq: HashMap::new(),
        aseq: HashMap::new(),
        pending: None,
        identity: None,
        kill: Arc::new(Notify::new()),
    };
    (chan, task.run(io, rx))
}

enum Pending {
    App {
        dest: u16,
        /// The sequence the next fragment must carry.
        seq: u8,
        reply: oneshot::Sender<Result<Answer, ChanError>>,
        deadline: Instant,
        sent: Instant,
        answer: Answer,
        started: bool,
    },
    Link {
        dest: u16,
        reply: oneshot::Sender<Result<(), ChanError>>,
        deadline: Instant,
        sent: Instant,
    },
}

impl Pending {
    fn deadline(&self) -> Instant {
        match self {
            Pending::App { deadline, .. } | Pending::Link { deadline, .. } => *deadline,
        }
    }
}

type Writer = tokio::io::WriteHalf<Box<dyn Io>>;

struct Task {
    wr: Option<Writer>,
    cfg: Cfg,
    shared: Arc<Shared>,
    role: Role,
    /// Kept until the session is registered (a listener's), then dropped:
    /// the task ends when the last handle does.
    chan: Option<Chan>,
    decoder: Decoder,
    reasm: HashMap<u16, Reassembly>,
    /// Transport sequence per destination.
    tseq: HashMap<u16, u8>,
    /// Application sequence per destination.
    aseq: HashMap<u16, u8>,
    pending: Option<Pending>,
    identity: Option<Identity>,
    kill: Arc<Notify>,
}

impl Task {
    async fn run(mut self, io: Box<dyn Io>, mut rx: mpsc::Receiver<Cmd>) {
        let (mut rd, wr) = tokio::io::split(io);
        self.wr = Some(wr);
        if matches!(self.role, Role::Client) {
            // nothing to identify: the client's handle is the driver's
            self.chan = None;
        }
        let started = Instant::now();
        let kill = self.kill.clone();
        let mut buf = [0u8; 1024];
        let why = loop {
            let identify_at = match &self.role {
                Role::Listened(l) if self.identity.is_none() => Some(started + l.identify),
                _ => None,
            };
            let deadline = self
                .pending
                .as_ref()
                .map(Pending::deadline)
                .into_iter()
                .chain(identify_at)
                .min();
            let idle = self.pending.is_none();
            let r = tokio::select! {
                r = rd.read(&mut buf) => match r {
                    Ok(0) => Err("closed by the far side".to_owned()),
                    Ok(n) => match buf.get(..n) {
                        Some(bytes) => self.on_bytes(bytes).await,
                        None => Ok(()),
                    },
                    Err(e) => Err(format!("read: {e}")),
                },
                cmd = rx.recv(), if idle => match cmd {
                    Some(cmd) => self.start(cmd).await,
                    None => Err("the link let the channel go".to_owned()),
                },
                () = sleep_until(deadline) => self.on_deadline(identify_at).await,
                () = kill.notified() => Err("replaced by a new session of the same outstation".to_owned()),
            };
            if let Err(why) = r {
                break why;
            }
        };
        self.end(why);
    }

    fn end(&mut self, why: String) {
        debug!(session = self.cfg.id, "channel ends: {why}");
        match self.pending.take() {
            Some(Pending::App { reply, .. }) => {
                if reply.send(Err(ChanError::Closed(why.clone()))).is_err() {
                    trace!("the caller left");
                }
            }
            Some(Pending::Link { reply, .. }) => {
                if reply.send(Err(ChanError::Closed(why.clone()))).is_err() {
                    trace!("the caller left");
                }
            }
            None => {}
        }
        let mut st = self.shared.lock();
        match &self.role {
            Role::Client => st.dead = Some(why),
            Role::Listened(_) => {
                if let Some(identity) = self.identity {
                    if st
                        .sessions
                        .get(&identity)
                        .is_some_and(|s| s.id == self.cfg.id)
                    {
                        st.sessions.remove(&identity);
                    }
                }
            }
        }
    }

    async fn write_frame(&mut self, frame: Frame) -> Result<(), String> {
        let bytes = frame.encode().map_err(|e| e.to_string())?;
        let Some(wr) = self.wr.as_mut() else {
            return Err("no writer".into());
        };
        match tokio::time::timeout(self.cfg.timeout, wr.write_all(&bytes)).await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => return Err(format!("write: {e}")),
            Err(_elapsed) => return Err("write: timed out".into()),
        }
        let mut st = self.shared.lock();
        if let Some(s) = st.session_mut(self.identity, self.cfg.id) {
            s.frames_out += 1;
        }
        Ok(())
    }

    /// An application fragment to `dest`, in as many link frames as it
    /// takes (unconfirmed user data).
    async fn send_apdu(&mut self, dest: u16, apdu: &[u8]) -> Result<(), String> {
        let seq = self.tseq.entry(dest).or_default();
        let segments = transport::segments(apdu, seq);
        for s in segments {
            let c = Control::primary(true, Primary::UnconfirmedUserData);
            self.write_frame(Frame::new(c, dest, self.cfg.master, s))
                .await?;
        }
        Ok(())
    }

    async fn start(&mut self, cmd: Cmd) -> Result<(), String> {
        trace!(session = self.cfg.id, "send {cmd:?}");
        let now = Instant::now();
        let deadline = now + self.cfg.timeout;
        match cmd {
            Cmd::App {
                dest,
                function,
                objects,
                reply,
            } => {
                let next = self.aseq.entry(dest).or_default();
                let seq = *next;
                *next = (seq + 1) & 0x0F;
                self.send_apdu(dest, &app::request(seq, function, &objects))
                    .await?;
                self.pending = Some(Pending::App {
                    dest,
                    seq,
                    reply,
                    deadline,
                    sent: Instant::now(),
                    answer: Answer {
                        sent_us: wyrm_core::clock::now_us(),
                        ..Answer::default()
                    },
                    started: false,
                });
            }
            Cmd::LinkStatus { dest, reply } => {
                let c = Control::primary(true, Primary::RequestLinkStatus);
                self.write_frame(Frame::new(c, dest, self.cfg.master, Vec::new()))
                    .await?;
                self.pending = Some(Pending::Link {
                    dest,
                    reply,
                    deadline,
                    sent: now,
                });
            }
        }
        Ok(())
    }

    async fn on_deadline(&mut self, identify_at: Option<Instant>) -> Result<(), String> {
        let now = Instant::now();
        if let Some(p) = self.pending.take_if(|p| p.deadline() <= now) {
            self.shared.lock().record(Outcome::Timeout);
            match p {
                Pending::App { dest, reply, .. } => {
                    if reply.send(Err(ChanError::Timeout(dest))).is_err() {
                        trace!("the caller left");
                    }
                }
                Pending::Link { dest, reply, .. } => {
                    if reply.send(Err(ChanError::Timeout(dest))).is_err() {
                        trace!("the caller left");
                    }
                }
            }
        }
        if identify_at.is_some_and(|at| at <= now) && self.identity.is_none() {
            match &self.role {
                Role::Listened(l) if l.by_ip => {
                    let address = l.default_address;
                    self.identify(address);
                }
                _ => return Err("no frame from the outstation to identify it".into()),
            }
        }
        Ok(())
    }

    /// Register the session under its identity and report the outstation.
    fn identify(&mut self, address: u16) {
        let Role::Listened(l) = &self.role else {
            return;
        };
        let identity = if l.by_ip {
            Identity::Ip(l.peer.ip())
        } else {
            Identity::Address(address)
        };
        self.identity = Some(identity);
        let Some(chan) = self.chan.take() else {
            return;
        };
        let info = SessionInfo {
            id: self.cfg.id,
            chan,
            peer: l.peer,
            address,
            since_us: wyrm_core::clock::now_us(),
            frames_in: 1,
            frames_out: 0,
            kill: self.kill.clone(),
        };
        let old = self.shared.lock().sessions.insert(identity, info);
        if let Some(old) = old {
            debug!(peer = %l.peer, "a new session of {identity:?} replaces session {}", old.id);
            old.kill.notify_one();
        }
        let ip = if l.by_ip {
            l.peer.ip().to_string()
        } else {
            String::new()
        };
        let name = match identity {
            Identity::Address(a) => format!("outstation_{a}"),
            Identity::Ip(ip) => ip_name(ip),
        };
        if let Some(tx) = &l.arrivals {
            let params = wyrm_core::Value::Map(BTreeMap::from([
                (
                    "outstation_address".to_owned(),
                    wyrm_core::Value::UInt(u64::from(address)),
                ),
                ("peer_ip".to_owned(), wyrm_core::Value::Str(ip)),
            ]));
            let dev = match <crate::Dev as wyrm_link_sdk::driver::Params>::from_value(&params) {
                Ok(dev) => dev,
                Err(e) => {
                    debug!(peer = %l.peer, "arrival not reported: {e}");
                    return;
                }
            };
            let arrival = Arrival {
                name,
                dev,
                display: Some(format!("Outstation {address}")),
            };
            if tx.try_send(arrival).is_err() {
                debug!(peer = %l.peer, "arrival not reported: the queue is full");
            }
        }
    }

    async fn on_bytes(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.decoder.push(bytes);
        while let Some(f) = self.decoder.next_frame() {
            match f {
                Ok(frame) => self.on_frame(frame).await?,
                Err(e) => {
                    debug!(session = self.cfg.id, "frame dropped: {e}");
                    self.shared.lock().record(Outcome::Count(DROPPED));
                }
            }
        }
        Ok(())
    }

    async fn on_frame(&mut self, frame: Frame) -> Result<(), String> {
        if frame.dest != self.cfg.master || frame.src >= BROADCAST || frame.control.dir {
            trace!(
                session = self.cfg.id,
                "frame from {} to {} not for this master",
                frame.src,
                frame.dest
            );
            return Ok(());
        }
        if self.identity.is_none() && matches!(self.role, Role::Listened(_)) {
            self.identify(frame.src);
        } else {
            let mut st = self.shared.lock();
            if let Some(s) = st.session_mut(self.identity, self.cfg.id) {
                s.frames_in += 1;
            }
        }
        let c = frame.control;
        if let Some(f) = c.primary_func() {
            let answer = match f {
                Primary::RequestLinkStatus => Some(Secondary::LinkStatus),
                Primary::ResetLinkStates | Primary::TestLinkStates | Primary::ConfirmedUserData => {
                    Some(Secondary::Ack)
                }
                Primary::UnconfirmedUserData => None,
            };
            if let Some(a) = answer {
                let back = Frame::new(
                    Control::secondary(true, a),
                    frame.src,
                    self.cfg.master,
                    Vec::new(),
                );
                self.write_frame(back).await?;
            }
            if matches!(f, Primary::ConfirmedUserData | Primary::UnconfirmedUserData) {
                let r = self.reasm.entry(frame.src).or_default();
                if let Segment::Done(apdu) = r.push(&frame.data) {
                    self.on_apdu(frame.src, &apdu).await?;
                }
            }
            return Ok(());
        }
        if c.secondary_func() == Some(Secondary::LinkStatus) {
            if let Some(Pending::Link { reply, sent, .. }) = self
                .pending
                .take_if(|p| matches!(p, Pending::Link { dest, .. } if *dest == frame.src))
            {
                self.shared.lock().record(Outcome::Reply(sent.elapsed()));
                if reply.send(Ok(())).is_err() {
                    trace!("the caller left");
                }
            }
        }
        Ok(())
    }

    async fn on_apdu(&mut self, src: u16, apdu: &[u8]) -> Result<(), String> {
        let r = match app::parse_response(apdu) {
            Ok(r) => r,
            Err(e) => {
                debug!(session = self.cfg.id, "fragment from {src} dropped: {e}");
                self.shared.lock().record(Outcome::Count(DROPPED));
                return Ok(());
            }
        };
        let parsed = objects::parse(r.objects);
        if let Some(e) = &parsed.error {
            debug!(session = self.cfg.id, "objects from {src}: {e}");
        }
        if r.function == Function::UnsolicitedResponse || r.control.uns {
            {
                let mut st = self.shared.lock();
                st.out(src, self.cfg.id).apply(&parsed.items, r.iin);
                st.record(Outcome::Count(UNSOLICITED));
            }
            if r.control.con {
                self.send_apdu(src, &app::confirm(r.control.seq, true))
                    .await?;
            }
            return Ok(());
        }
        let matches = matches!(
            &self.pending,
            Some(Pending::App { dest, seq, started, .. })
                if *dest == src && *seq == r.control.seq && (*started || r.control.fir)
        );
        if !matches {
            debug!(
                session = self.cfg.id,
                "response from {src} with sequence {} dropped", r.control.seq
            );
            self.shared.lock().record(Outcome::Count(DROPPED));
            return Ok(());
        }
        self.shared
            .lock()
            .out(src, self.cfg.id)
            .apply(&parsed.items, r.iin);
        if r.control.con {
            self.send_apdu(src, &app::confirm(r.control.seq, false))
                .await?;
        }
        let timeout = self.cfg.timeout;
        let Some(Pending::App {
            seq,
            deadline,
            answer,
            started,
            ..
        }) = self.pending.as_mut()
        else {
            return Ok(());
        };
        if !*started {
            answer.recv_us = wyrm_core::clock::now_us();
            *started = true;
        }
        answer.iin = Iin(answer.iin.0 | r.iin.0);
        answer.items.extend(parsed.items);
        if answer.error.is_none() {
            answer.error = parsed.error;
        }
        if !r.control.fin {
            *seq = (*seq + 1) & 0x0F;
            *deadline = Instant::now() + timeout;
            return Ok(());
        }
        if let Some(Pending::App {
            reply,
            sent,
            answer,
            ..
        }) = self.pending.take()
        {
            let rtt = sent.elapsed();
            let o = if answer.iin.has(Iin::ERRORS) {
                Outcome::Exception(rtt)
            } else {
                Outcome::Reply(rtt)
            };
            self.shared.lock().record(o);
            if reply.send(Ok(answer)).is_err() {
                trace!("the caller left");
            }
        }
        Ok(())
    }
}

/// The device name of an outstation known by its IP (`ip_10_0_0_7`).
pub fn ip_name(ip: IpAddr) -> String {
    let text: String = ip
        .to_string()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("ip_{text}")
}

async fn sleep_until(at: Option<Instant>) {
    match at {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}
