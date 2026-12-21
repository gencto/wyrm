//! One IEC 104 connection of the controlling station: a task that owns
//! the TCP stream and speaks the APCI (IEC 60870-5-104 §5).
//!
//! * It sends STARTDT act when it starts and takes requests only after
//!   STARTDT con (within `t1`). A standby connection of a redundancy group
//!   (IEC 104 edition 2, `crate::group`) waits for its `go` first: until
//!   then it is open in STOPDT and only kept alive by TESTFR (`t3`, `t1`).
//! * I-frames are numbered N(S)/N(R): a received N(S) out of order, or an
//!   N(R) that acknowledges a frame not sent, ends the connection (the
//!   standard's rule). At most `k` I-frames wait for their
//!   acknowledgement; a received I-frame is acknowledged after `w` of them
//!   or `t2`, by an S-frame or by an own I-frame. A sent I-frame or
//!   TESTFR act not acknowledged within `t1` ends the connection; `t3`
//!   without a frame from the station sends TESTFR act.
//! * Requests come one at a time through a [`Chan`]; each waits for its
//!   confirmations (ACTCON, ACTTERM) by type, common address and IOA, and
//!   for a command also by its select bit and value, which a confirmation
//!   repeats. IEC 104 has no request ids: a late confirmation of an earlier
//!   command that was the same in all of these is taken for the current one.
//! * A request whose caller stopped waiting before it was sent is dropped,
//!   never sent late.
//! * Every process value goes into the image of its station
//!   ([`Station`]), for the stations the link asked for; any other common
//!   address is dropped and counted (`dropped`).

use crate::apci::{self, Decoder, Frame, FrameError, UFunction};
use crate::asdu::{Asdu, AsduError, Cause, Element, Object, TypeId};
use crate::book;
use crate::points::{Family, Sample};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::{mpsc, oneshot, Notify};
use tokio::time::Instant;
use tracing::{debug, trace};
use wyrm_core::Value;
use wyrm_link_sdk::driver::Outcome;

wyrm_core::name_enum! {
    /// The driver's diagnostics counters beside the standard ones.
    pub enum Diag as "iec104 diagnostics counter" without codec {
        /// Spontaneous process values taken.
        Spontaneous => "spontaneous",
        /// ASDUs dropped (unknown, unasked for, unmatched).
        Dropped => "dropped",
        /// A standby took over from the active connection.
        Switchovers => "switchovers",
        /// Spontaneous data a redundancy group's full buffer dropped.
        Overflow => "overflow",
    }
}

/// A byte stream a connection runs on.
pub trait Io: AsyncRead + AsyncWrite + Unpin + Send + 'static {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send + 'static> Io for T {}

/// Requests waiting for a connection at most.
const QUEUE: usize = 32;
/// Outcomes kept for the diagnostics at most.
const MAX_OUTCOMES: usize = 1024;
/// Points of one station's image at most (a register book's rows).
pub const MAX_IMAGE: usize = book::MAX_ROWS;

/// Objects one request keeps for its caller at most.
const MAX_ANSWER: usize = 100_000;
/// A request ends after this many `timeout`s at the latest, however long
/// the station goes on sending values for it.
const MAX_TIMEOUTS: u32 = 30;

/// What the link keeps of one station on this connection.
#[derive(Debug, Default)]
pub struct Station {
    /// The last value of every point, by family and IOA.
    pub image: BTreeMap<(Family, u32), Sample>,
    /// The last value the station confirmed per command IOA.
    pub confirmed: BTreeMap<u32, Value>,
    /// When the last general interrogation ended.
    pub gi_at: Option<Instant>,
    /// When the last counter interrogation ended.
    pub ci_at: Option<Instant>,
    /// When the clock was last set.
    pub clock_at: Option<Instant>,
    /// An end of initialisation came: the station lost what it had.
    pub restarted: bool,
    /// The last register book read.
    pub book: Option<Arc<[book::Row]>>,
    /// IEC 101: the station's link does not answer (why).
    pub link_down: Option<String>,
}

impl Station {
    /// Take one process object; `false`: no room for a new point.
    fn take(&mut self, ty: TypeId, o: &Object) -> bool {
        let Some(sample) = Sample::of(ty, &o.element) else {
            return true;
        };
        let key = (sample.family, o.ioa);
        let full = self.image.len() >= MAX_IMAGE;
        match self.image.get_mut(&key) {
            Some(s) => *s = sample,
            None if full => return false,
            None => {
                self.image.insert(key, sample);
            }
        }
        true
    }
}

/// What a connection shares with the driver.
#[derive(Debug, Default)]
pub struct State {
    pub stations: HashMap<u16, Station>,
    /// The common addresses the link asked for.
    pub wanted: HashSet<u16>,
    /// IEC 101: the link address of each station asked for.
    pub links: BTreeMap<u16, u16>,
    /// Why the connection ended.
    pub dead: Option<End>,
    outcomes: VecDeque<Outcome>,
}

impl State {
    pub fn station(&mut self, ca: u16) -> &mut Station {
        self.wanted.insert(ca);
        self.stations.entry(ca).or_default()
    }

    pub fn record(&mut self, o: Outcome) {
        if self.outcomes.len() >= MAX_OUTCOMES {
            self.outcomes.pop_front();
        }
        self.outcomes.push_back(o);
    }

    pub fn take_outcomes(&mut self) -> Vec<Outcome> {
        Vec::from(std::mem::take(&mut self.outcomes))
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

/// What a request waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want {
    /// ACTCON (a select, an execute, a clock sync, a reset).
    Con,
    /// ACTCON, then ACTTERM (an interrogation).
    ConTerm,
    /// The object asked for, sent with cause "request" (a read).
    Read,
}

/// What a request keeps of the process values it brings (the image takes
/// them either way).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    Items,
    Nothing,
}

/// What a request got back.
#[derive(Debug, Clone, Default)]
pub struct Answer {
    /// The process objects it brought, with [`Keep::Items`].
    pub objects: Vec<(TypeId, Object)>,
    /// When the request was written (µs since 1970).
    pub sent_us: u64,
}

/// Why a connection ended.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum End {
    #[error("closed by the station")]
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
    #[error("no STARTDT confirmation in t1")]
    NoStart,
    #[error("no acknowledgement of a sent frame in t1")]
    T1,
    #[error("received N(S) {got}, expected {want}")]
    Sequence { got: u16, want: u16 },
    #[error("received N(R) {0} acknowledges a frame not sent")]
    Ack(u16),
    #[error("the station stopped data transfer")]
    Stopped,
    #[error("the link let the connection go")]
    Released,
    /// Seen by a caller whose connection is gone without a word.
    #[error("the connection ended")]
    Gone,
}

/// Why a request got no answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChanError {
    #[error("{0}")]
    Closed(End),
    #[error("no {stage} from station {ca} in time")]
    Timeout { ca: u16, stage: &'static str },
    #[error("too many requests wait for the connection")]
    Full,
    #[error("station {ca}: more than {MAX_ANSWER} objects in one answer")]
    TooMany { ca: u16 },
    /// IEC 101: the station's link did not take the request.
    #[error("station {ca}: {why}")]
    Link { ca: u16, why: String },
    /// A negative confirmation, or COT 44–47.
    #[error("{ty} refused by station {ca}: {}", .cause.name())]
    Refused {
        ty: &'static str,
        ca: u16,
        cause: Cause,
    },
}

pub(crate) struct Cmd {
    pub(crate) asdu: Asdu,
    want: Want,
    keep: Keep,
    reply: oneshot::Sender<Result<Answer, ChanError>>,
}

impl Cmd {
    /// Its caller stopped waiting (and reported a failure): not to be sent.
    pub(crate) fn abandoned(&self) -> bool {
        self.reply.is_closed()
    }
}

/// The handle of a connection: requests go to its task.
#[derive(Debug, Clone)]
pub struct Chan {
    tx: mpsc::Sender<Cmd>,
    timeout: Duration,
}

impl Chan {
    /// A handle and the receiver of its requests, for a connection task.
    pub(crate) fn pair(timeout: Duration) -> (Chan, mpsc::Receiver<Cmd>) {
        let (tx, rx) = mpsc::channel(QUEUE);
        (Chan { tx, timeout }, rx)
    }
}

impl std::fmt::Debug for Cmd {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} to {}", self.asdu.ty.name(), self.asdu.ca)
    }
}

impl Chan {
    /// The bound on waiting for an answer: the task's own bound restarts
    /// with each part of it, this one guards against a task that is gone.
    fn guard(&self) -> Duration {
        self.timeout * MAX_TIMEOUTS + Duration::from_secs(5)
    }

    /// Send `asdu` and wait for what `want` says.
    pub async fn request(&self, asdu: Asdu, want: Want, keep: Keep) -> Result<Answer, ChanError> {
        let ca = asdu.ca;
        let (reply, rx) = oneshot::channel();
        let cmd = Cmd {
            asdu,
            want,
            keep,
            reply,
        };
        match tokio::time::timeout(self.timeout, self.tx.send(cmd)).await {
            Ok(Ok(())) => {}
            Ok(Err(_closed)) => return Err(ChanError::Closed(End::Gone)),
            Err(_elapsed) => return Err(ChanError::Full),
        }
        match tokio::time::timeout(self.guard(), rx).await {
            Ok(Ok(r)) => r,
            Ok(Err(_dropped)) => Err(ChanError::Closed(End::Gone)),
            Err(_elapsed) => Err(ChanError::Timeout {
                ca,
                stage: "answer",
            }),
        }
    }
}

/// Settings of a connection.
#[derive(Debug, Clone, Copy)]
pub struct Cfg {
    pub originator: u8,
    pub k: u16,
    pub w: u16,
    pub t1: Duration,
    pub t2: Duration,
    pub t3: Duration,
    /// Bound on each confirmation (and on each burst of an
    /// interrogation's values), and on each write.
    pub timeout: Duration,
}

/// The task of a connection on `io`, for the caller to spawn, and what
/// says that data transfer started (or why not). The task ends when the
/// stream does, when every [`Chan`] is dropped, or when it is aborted.
/// With `go`, STARTDT waits until it is notified (a standby connection).
pub fn start(
    io: Box<dyn Io>,
    cfg: Cfg,
    shared: Arc<Shared>,
    go: Option<Arc<Notify>>,
) -> (
    Chan,
    oneshot::Receiver<Result<(), End>>,
    impl std::future::Future<Output = ()> + Send + 'static,
) {
    let (chan, rx) = Chan::pair(cfg.timeout);
    let (ready, started) = oneshot::channel();
    let (rd, wr) = tokio::io::split(io);
    let task = Task {
        wr,
        cfg,
        req: Requests::new(shared, cfg.timeout, cfg.originator),
        decoder: Decoder::default(),
        vs: 0,
        vr: 0,
        unacked: VecDeque::new(),
        owed: 0,
        owed_at: None,
        heard_at: Instant::now(),
        test_at: None,
        ready: Some(ready),
        go,
        start_at: None,
        out: Vec::with_capacity(apci::MAX_LENGTH + 2),
    };
    (chan, started, task.run(rd, rx))
}

struct Pending {
    ty: TypeId,
    ca: u16,
    ioa: u32,
    /// The element sent: a command's confirmation repeats it.
    element: Option<Element>,
    want: Want,
    keep: Keep,
    /// ACTCON came (for [`Want::ConTerm`]).
    confirmed: bool,
    reply: oneshot::Sender<Result<Answer, ChanError>>,
    deadline: Instant,
    /// No part of the answer moves `deadline` beyond this.
    last: Instant,
    sent: Instant,
    answer: Answer,
}

impl Pending {
    /// A part of the answer came: the next one has `timeout` again.
    fn extend(&mut self, timeout: Duration) {
        self.deadline = (Instant::now() + timeout).min(self.last);
    }

    /// `a` confirms this request: its type and addresses, and for a command
    /// the select bit and the value.
    fn confirmed_by(&self, a: &Asdu) -> bool {
        self.ca == a.ca
            && self.ty == a.ty
            && a.objects.first().is_none_or(|o| {
                o.ioa == self.ioa
                    && self
                        .element
                        .as_ref()
                        .is_none_or(|e| e.same_command(&o.element))
            })
    }

    fn stage(&self) -> &'static str {
        match (self.want, self.confirmed) {
            (Want::Read, _) => "answer",
            (_, false) => "activation confirmation",
            (_, true) => "activation termination",
        }
    }

    fn finish(self, r: Result<Answer, ChanError>) {
        if self.reply.send(r).is_err() {
            trace!("the caller left");
        }
    }
}

type Reader = tokio::io::ReadHalf<Box<dyn Io>>;
type Writer = tokio::io::WriteHalf<Box<dyn Io>>;

struct Task {
    wr: Writer,
    cfg: Cfg,
    decoder: Decoder,
    /// N(S) of the next I-frame sent.
    vs: u16,
    /// N(S) the next received I-frame must carry.
    vr: u16,
    /// N(S) and time of the sent I-frames not yet acknowledged.
    unacked: VecDeque<(u16, Instant)>,
    /// Received I-frames not yet acknowledged, and since when.
    owed: u16,
    owed_at: Option<Instant>,
    /// When the last frame from the station came.
    heard_at: Instant,
    /// A TESTFR act waits for its con since then.
    test_at: Option<Instant>,
    /// Told once data transfer starts (or cannot).
    ready: Option<oneshot::Sender<Result<(), End>>>,
    /// A standby waits for this before STARTDT; `None` once sent.
    go: Option<Arc<Notify>>,
    /// STARTDT act was sent then; `None` once confirmed.
    start_at: Option<Instant>,
    req: Requests,
    out: Vec<u8>,
}

/// Until `go` is notified; never without one.
async fn notified(go: Option<Arc<Notify>>) {
    match go {
        Some(go) => go.notified().await,
        None => std::future::pending().await,
    }
}

async fn sleep_until(at: Option<Instant>) {
    match at {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

impl Task {
    async fn run(mut self, mut rd: Reader, mut rx: mpsc::Receiver<Cmd>) {
        let mut buf = [0u8; 2048];
        let first = match self.go {
            Some(_) => Ok(()),
            None => self.begin().await,
        };
        let why = match first {
            Err(why) => why,
            Ok(()) => loop {
                let open = self.ready.is_none()
                    && self.req.idle()
                    && self.unacked.len() < usize::from(self.cfg.k);
                let go = self.go.clone();
                let r = tokio::select! {
                    r = rd.read(&mut buf) => match r {
                        Ok(0) => Err(End::FarSide),
                        Ok(n) => match buf.get(..n) {
                            Some(bytes) => self.on_bytes(bytes).await,
                            None => Ok(()),
                        },
                        Err(e) => Err(End::Read(e.kind())),
                    },
                    cmd = rx.recv(), if open => match cmd {
                        Some(cmd) => self.start(cmd).await,
                        None => Err(End::Released),
                    },
                    () = notified(go) => {
                        self.go = None;
                        self.begin().await
                    }
                    () = sleep_until(self.next_deadline()) => self.on_deadline().await,
                };
                if let Err(why) = r {
                    break why;
                }
            },
        };
        self.end(why);
    }

    /// STARTDT act; its con is awaited within `t1`.
    async fn begin(&mut self) -> Result<(), End> {
        self.send_u(UFunction::StartDtAct).await?;
        self.start_at = Some(Instant::now());
        Ok(())
    }

    fn next_deadline(&self) -> Option<Instant> {
        let t1 = self.cfg.t1;
        [
            self.start_at.map(|at| at + t1),
            self.unacked.front().map(|(_, at)| *at + t1),
            self.test_at.map(|at| at + t1),
            self.owed_at.map(|at| at + self.cfg.t2),
            self.test_at
                .is_none()
                .then_some(self.heard_at + self.cfg.t3),
            self.req.deadline(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn end(&mut self, why: End) {
        debug!("connection ends: {why}");
        if let Some(ready) = self.ready.take() {
            if ready.send(Err(why.clone())).is_err() {
                trace!("the opener left");
            }
        }
        self.req.end(why);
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

    async fn send_i(&mut self, asdu: &Asdu) -> Result<(), End> {
        let bytes = asdu.encode().map_err(End::Encode)?;
        self.out.clear();
        Frame::I {
            ns: self.vs,
            nr: self.vr,
            asdu: bytes,
        }
        .encode_into(&mut self.out)
        .map_err(End::Frame)?;
        self.flush().await?;
        self.unacked.push_back((self.vs, Instant::now()));
        self.vs = apci::next(self.vs);
        // an I-frame acknowledges what was received
        self.owed = 0;
        self.owed_at = None;
        Ok(())
    }

    async fn start(&mut self, cmd: Cmd) -> Result<(), End> {
        if cmd.abandoned() {
            debug!("{cmd:?} not sent: its caller stopped waiting");
            return Ok(());
        }
        trace!("send {cmd:?}");
        let asdu = self.req.open(cmd);
        self.send_i(&asdu).await
    }

    async fn on_deadline(&mut self) -> Result<(), End> {
        let now = Instant::now();
        let t1 = self.cfg.t1;
        if self.start_at.is_some_and(|at| at + t1 <= now) {
            return Err(End::NoStart);
        }
        if self.unacked.front().is_some_and(|(_, at)| *at + t1 <= now)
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
        self.req.expire(now);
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

    /// Take the acknowledgement `nr`: the sent frames before it.
    fn acknowledged(&mut self, nr: u16) -> Result<(), End> {
        let len = self.unacked.len();
        let base = self.unacked.front().map_or(self.vs, |(ns, _)| *ns);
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
                UFunction::StartDtCon if self.start_at.is_some() => {
                    self.start_at = None;
                    if let Some(ready) = self.ready.take() {
                        if ready.send(Ok(())).is_err() {
                            trace!("the opener left");
                        }
                    }
                }
                UFunction::TestFrAct => self.send_u(UFunction::TestFrCon).await?,
                UFunction::TestFrCon => self.test_at = None,
                UFunction::StopDtCon => return Err(End::Stopped),
                other => debug!("{} from the station: ignored", other.name()),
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
                self.req.on_octets(&asdu, crate::asdu::Sizes::IEC104);
                if self.owed >= self.cfg.w {
                    self.send_s().await?;
                }
            }
        }
        Ok(())
    }
}

/// The requests of a connection, one at a time, and what the station
/// sends: the ASDU side of a connection task, whatever the framing
/// (IEC 104 APCI, IEC 101 FT1.2).
pub(crate) struct Requests {
    shared: Arc<Shared>,
    timeout: Duration,
    originator: u8,
    pending: Option<Pending>,
}

impl Requests {
    pub(crate) fn new(shared: Arc<Shared>, timeout: Duration, originator: u8) -> Requests {
        Requests {
            shared,
            timeout,
            originator,
            pending: None,
        }
    }

    /// No request waits for its answer.
    pub(crate) fn idle(&self) -> bool {
        self.pending.is_none()
    }

    /// The caller of the request in flight stopped waiting for it.
    pub(crate) fn given_up(&self) -> bool {
        self.pending.as_ref().is_some_and(|p| p.reply.is_closed())
    }

    /// The common address the request in flight is for.
    pub(crate) fn pending_ca(&self) -> Option<u16> {
        self.pending.as_ref().map(|p| p.ca)
    }

    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.pending.as_ref().map(|p| p.deadline)
    }

    /// Take `cmd` as the request in flight: its ASDU, to send now.
    pub(crate) fn open(&mut self, cmd: Cmd) -> Asdu {
        let Cmd {
            mut asdu,
            want,
            keep,
            reply,
        } = cmd;
        asdu.cot.originator = self.originator;
        let now = Instant::now();
        self.pending = Some(Pending {
            ty: asdu.ty,
            ca: asdu.ca,
            ioa: asdu.objects.first().map_or(0, |o| o.ioa),
            element: asdu.objects.first().map(|o| o.element.clone()),
            want,
            keep,
            confirmed: false,
            reply,
            deadline: now + self.timeout,
            last: now + self.timeout * MAX_TIMEOUTS,
            sent: now,
            answer: Answer {
                objects: Vec::new(),
                sent_us: wyrm_core::clock::now_us(),
            },
        });
        asdu
    }

    /// The request in flight fails with `e`.
    pub(crate) fn fail(&mut self, e: ChanError) {
        if let Some(p) = self.pending.take() {
            p.finish(Err(e));
        }
    }

    /// A request past its deadline fails.
    pub(crate) fn expire(&mut self, now: Instant) {
        if let Some(p) = self.pending.take_if(|p| p.deadline <= now) {
            self.shared.lock().record(Outcome::Timeout);
            let (ca, stage) = (p.ca, p.stage());
            p.finish(Err(ChanError::Timeout { ca, stage }));
        }
    }

    /// The connection ended: the request in flight fails, and the driver
    /// sees why.
    pub(crate) fn end(&mut self, why: End) {
        if let Some(p) = self.pending.take() {
            p.finish(Err(ChanError::Closed(why.clone())));
        }
        self.shared.lock().dead = Some(why);
    }

    /// The octets of an ASDU from the station, with the sizes `z`.
    pub(crate) fn on_octets(&mut self, octets: &[u8], z: crate::asdu::Sizes) {
        match Asdu::decode_with(octets, z) {
            Ok(a) => self.on_asdu(a),
            Err(e) => {
                debug!("ASDU dropped: {e}");
                self.shared.lock().record(Outcome::count(Diag::Dropped));
            }
        }
    }

    fn on_asdu(&mut self, a: Asdu) {
        trace!("{} cause {} from {}", a.ty.name(), a.cot.cause.name(), a.ca);
        if a.ty.monitor() {
            self.on_values(a);
        } else if a.ty == TypeId::MEiNa1 {
            let mut st = self.shared.lock();
            if st.wanted.contains(&a.ca) {
                debug!(station = a.ca, "end of initialisation");
                let s = st.station(a.ca);
                s.restarted = true;
                s.image.clear();
                s.confirmed.clear();
            } else {
                st.record(Outcome::count(Diag::Dropped));
            }
        } else {
            self.on_confirmation(a);
        }
    }

    /// Process values: into the image, and to the request they answer.
    fn on_values(&mut self, a: Asdu) {
        let mut st = self.shared.lock();
        if !st.wanted.contains(&a.ca) {
            st.record(Outcome::count(Diag::Dropped));
            return;
        }
        if a.cot.cause == Cause::Spontaneous {
            st.record(Outcome::count(Diag::Spontaneous));
        }
        let station = st.station(a.ca);
        let mut full = 0usize;
        for o in &a.objects {
            if !station.take(a.ty, o) {
                full += 1;
            }
        }
        if full > 0 {
            debug!(station = a.ca, "image full: {full} new points not kept");
        }
        drop(st);
        let Some(p) = self.pending.as_mut().filter(|p| p.ca == a.ca) else {
            return;
        };
        match p.want {
            Want::ConTerm if a.cot.cause.interrogated() => {
                p.extend(self.timeout);
                if p.reply.is_closed() {
                    // nobody reads them; the request still holds its turn
                    // until the station ends the interrogation
                    p.answer.objects = Vec::new();
                } else if p.keep == Keep::Items {
                    if p.answer.objects.len() + a.objects.len() > MAX_ANSWER {
                        self.fail(ChanError::TooMany { ca: a.ca });
                        return;
                    }
                    p.answer
                        .objects
                        .extend(a.objects.iter().map(|o| (a.ty, o.clone())));
                }
            }
            Want::Read
                if a.cot.cause == Cause::Request && a.objects.iter().any(|o| o.ioa == p.ioa) =>
            {
                if let Some(mut p) = self.pending.take() {
                    p.answer
                        .objects
                        .extend(a.objects.into_iter().map(|o| (a.ty, o)));
                    self.reply(p);
                }
            }
            _ => {}
        }
    }

    fn reply(&mut self, p: Pending) {
        self.shared.lock().record(Outcome::Reply(p.sent.elapsed()));
        let answer = p.answer.clone();
        p.finish(Ok(answer));
    }

    fn on_confirmation(&mut self, a: Asdu) {
        let matches = self.pending.as_ref().is_some_and(|p| p.confirmed_by(&a));
        if !matches {
            if a.cot.cause != Cause::ActivationTerm {
                debug!(
                    "{} cause {} from {}: no request waits for it",
                    a.ty.name(),
                    a.cot.cause.name(),
                    a.ca
                );
                self.shared.lock().record(Outcome::count(Diag::Dropped));
            }
            return;
        }
        let Some(mut p) = self.pending.take() else {
            return;
        };
        let cause = a.cot.cause;
        if a.cot.negative || cause.unknown() {
            self.shared
                .lock()
                .record(Outcome::Exception(p.sent.elapsed()));
            let (ty, ca) = (p.ty.name(), p.ca);
            p.finish(Err(ChanError::Refused { ty, ca, cause }));
            return;
        }
        match (cause, p.want) {
            (Cause::ActivationCon, Want::Con) => self.reply(p),
            (Cause::ActivationCon, Want::ConTerm) => {
                p.confirmed = true;
                p.extend(self.timeout);
                self.pending = Some(p);
            }
            (Cause::ActivationTerm, Want::ConTerm) => self.reply(p),
            _ => {
                trace!("{} cause {}: not awaited", a.ty.name(), cause.name());
                self.pending = Some(p);
            }
        }
    }
}

/// The element of a command or system request.
pub fn object(ioa: u32, element: Element) -> Object {
    Object {
        ioa,
        element,
        time: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asdu::{Cot, Quality, Sizes};
    use crate::time::Cp56;

    const CA: u16 = 3;

    fn single(select: bool, on: bool) -> Asdu {
        Asdu::single(
            TypeId::CScNa1,
            Cot::new(Cause::Activation, 0),
            CA,
            object(200, Element::SingleCmd { on, qu: 0, select }),
        )
    }

    fn gi() -> Asdu {
        Asdu::single(
            TypeId::CIcNa1,
            Cot::new(Cause::Activation, 0),
            CA,
            object(0, Element::Interrogation { qoi: 20 }),
        )
    }

    /// The station's answer to `a`.
    fn echo(a: &Asdu, cause: Cause, negative: bool) -> Vec<u8> {
        let mut e = a.clone();
        e.cot.cause = cause;
        e.cot.negative = negative;
        e.encode().unwrap()
    }

    type Reply = oneshot::Receiver<Result<Answer, ChanError>>;

    fn requests(timeout: Duration) -> Requests {
        let shared = Arc::new(Shared::default());
        shared.lock().station(CA);
        Requests::new(shared, timeout, 0)
    }

    fn open(r: &mut Requests, asdu: Asdu, want: Want) -> Reply {
        let (reply, rx) = oneshot::channel();
        r.open(Cmd {
            asdu,
            want,
            keep: Keep::Items,
            reply,
        });
        rx
    }

    /// 120 interrogated single points from IOA 1.
    fn burst() -> Vec<u8> {
        let objects = (1..=120)
            .map(|ioa| {
                object(
                    ioa,
                    Element::Single {
                        on: true,
                        q: Quality::GOOD,
                    },
                )
            })
            .collect();
        Asdu {
            ty: TypeId::MSpNa1,
            cot: Cot::new(Cause::Interrogated, 0),
            ca: CA,
            sequence: true,
            objects,
        }
        .encode()
        .unwrap()
    }

    #[tokio::test]
    async fn a_late_confirmation_of_a_select_does_not_confirm_the_execute() {
        let mut r = requests(Duration::from_secs(5));
        let mut rx = open(&mut r, single(false, true), Want::Con);
        // the confirmation of a select, and of the opposite command
        for late in [single(true, true), single(false, false)] {
            r.on_octets(&echo(&late, Cause::ActivationCon, false), Sizes::IEC104);
            assert!(rx.try_recv().is_err(), "still waits");
        }
        // its own, negative
        let own = echo(&single(false, true), Cause::ActivationCon, true);
        r.on_octets(&own, Sizes::IEC104);
        assert!(matches!(rx.try_recv(), Ok(Err(ChanError::Refused { .. }))));
        // a confirmation that repeats the value with another qualifier is taken
        let mut rx = open(&mut r, single(false, true), Want::Con);
        let mut own = single(false, true);
        if let Some(o) = own.objects.first_mut() {
            o.element = Element::SingleCmd {
                on: true,
                qu: 1,
                select: false,
            };
            o.time = Some(Cp56::default());
        }
        r.on_octets(&echo(&own, Cause::ActivationCon, false), Sizes::IEC104);
        assert!(matches!(rx.try_recv(), Ok(Ok(_))));
    }

    #[tokio::test]
    async fn an_answer_without_an_end_is_bounded() {
        let mut r = requests(Duration::from_secs(5));
        let mut rx = open(&mut r, gi(), Want::ConTerm);
        let b = burst();
        for _ in 0..=MAX_ANSWER / 120 {
            r.on_octets(&b, Sizes::IEC104);
        }
        assert!(matches!(
            rx.try_recv(),
            Ok(Err(ChanError::TooMany { ca: CA }))
        ));
        assert!(r.idle());
        // nothing is kept for a caller that left
        drop(open(&mut r, gi(), Want::ConTerm));
        r.on_octets(&b, Sizes::IEC104);
        assert!(r.pending.as_ref().unwrap().answer.objects.is_empty());
    }

    #[tokio::test]
    async fn values_do_not_keep_a_request_open_for_ever() {
        let timeout = Duration::from_secs(60);
        let mut r = requests(timeout);
        let mut rx = open(&mut r, gi(), Want::ConTerm);
        let p = r.pending.as_mut().unwrap();
        assert_eq!(p.last, p.sent + timeout * MAX_TIMEOUTS);
        // the last moment comes while the station still sends values
        p.last = Instant::now();
        r.on_octets(&burst(), Sizes::IEC104);
        r.expire(Instant::now());
        assert!(matches!(rx.try_recv(), Ok(Err(ChanError::Timeout { .. }))));
        assert!(r.idle());
    }

    #[tokio::test]
    async fn a_request_given_up_in_the_queue_is_not_sent() {
        let ms = Duration::from_millis;
        let (ours, mut far) = tokio::io::duplex(4096);
        let cfg = Cfg {
            originator: 0,
            k: 12,
            w: 8,
            t1: Duration::from_secs(20),
            t2: Duration::from_secs(10),
            t3: Duration::from_secs(20),
            timeout: ms(400),
        };
        let (chan, started, task) =
            super::start(Box::new(ours), cfg, Arc::new(Shared::default()), None);
        let task = tokio::spawn(task);
        // a station that starts data transfer, acknowledges and says no more
        let (seen_tx, mut seen) = mpsc::unbounded_channel();
        let station = tokio::spawn(async move {
            let mut d = Decoder::default();
            let mut buf = [0u8; 512];
            loop {
                let n = far.read(&mut buf).await.unwrap();
                if n == 0 {
                    return;
                }
                d.feed(&buf[..n]);
                while let Some(f) = d.next_frame() {
                    let answer = match f.unwrap() {
                        Frame::U(UFunction::StartDtAct) => Frame::U(UFunction::StartDtCon),
                        Frame::I { ns, asdu, .. } => {
                            seen_tx.send(Asdu::decode(&asdu).unwrap()).unwrap();
                            Frame::S { nr: apci::next(ns) }
                        }
                        _ => continue,
                    };
                    far.write_all(&answer.encode().unwrap()).await.unwrap();
                }
            }
        });
        started.await.unwrap().unwrap();
        let busy = tokio::spawn({
            let chan = chan.clone();
            async move { chan.request(gi(), Want::ConTerm, Keep::Nothing).await }
        });
        assert_eq!(seen.recv().await.unwrap().ty, TypeId::CIcNa1);
        // queued behind the interrogation, and given up there
        let r = chan.request(single(false, true), Want::Con, Keep::Nothing);
        assert!(tokio::time::timeout(ms(100), r).await.is_err());
        assert!(busy.await.unwrap().is_err(), "no confirmation");
        // the next request is the next one sent
        let r = chan.request(single(false, false), Want::Con, Keep::Nothing);
        assert!(r.await.is_err());
        let next = seen.recv().await.unwrap();
        assert_eq!(next.objects, single(false, false).objects);
        assert!(seen.try_recv().is_err());
        task.abort();
        station.abort();
    }
}
