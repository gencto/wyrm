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
//! * Frames are taken only from the outstations the link sent a request
//!   to on this channel, and from the one a listened session was
//!   identified with; any other source address is dropped and counted
//!   (`dropped`), so a stranger on the line makes no state. Each image holds
//!   [`MAX_IMAGE`] points at most and is emptied when a new session of its
//!   outstation starts; a listened session's image goes when it ends.
//! * On a listening connection the task first identifies the outstation
//!   (the source address of its first frame, or the peer's IP) and
//!   registers itself under that identity; a later session of the same
//!   identity replaces it.

use crate::app::{self, Function, Iin};
use crate::link::{self, Control, Decoder, FrameError, Primary, Secondary};
use crate::objects::{self, Data, Item, ObjError, PointType, PointValue};
use crate::sav5::{self, SaError};
use crate::transport::{self, Reassembly, Segment};
use crate::IdentifyBy;
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::{mpsc, oneshot, Notify};
use tokio::time::Instant;
use tracing::{debug, trace};
use wyrm_link_sdk::driver::{Arrival, Outcome};

wyrm_core::name_enum! {
    /// The driver's diagnostics counters beside the standard ones.
    pub enum Diag as "dnp3 diagnostics counter" without codec {
        /// Unsolicited responses taken.
        Unsolicited => "unsolicited",
        /// Frames or fragments dropped.
        Dropped => "dropped",
        /// Challenges answered (master) or sent (outstation).
        AuthChallenges => "auth_challenges",
        /// Session keys changed.
        AuthKeyChanges => "auth_key_changes",
        /// Aggressive mode requests sent or taken.
        AuthAggressive => "auth_aggressive",
        /// Authentications refused or failed.
        AuthFailures => "auth_failures",
    }
}

/// A byte stream a channel runs on.
pub trait Io: AsyncRead + AsyncWrite + Unpin + Send + 'static {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send + 'static> Io for T {}

/// Requests waiting for a channel at most.
const QUEUE: usize = 32;
/// Outcomes kept for the diagnostics at most (the oldest go first).
const MAX_OUTCOMES: usize = 1024;
/// The DNP3 broadcast addresses (0xFFFD–0xFFFF): never an outstation's own.
const BROADCAST: u16 = 0xFFFD;
/// Points of one outstation's image at most: as many as a register book
/// has rows. A point beyond it is not kept (its value is counted out in
/// the log); the points already in it are still updated.
pub const MAX_IMAGE: usize = crate::book::MAX_ROWS;

/// Events of one point kept between two polls at most: an older one goes
/// when a newer one comes (the image keeps the last value all the same).
pub const MAX_PENDING: usize = 32;

/// A value of the image.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub value: PointValue,
    /// The group and variation it came in.
    pub group: u8,
    pub variation: u8,
}

/// What the link keeps of one outstation in one session.
#[derive(Debug, Default)]
pub struct Out {
    /// The last value of every point, by type and index, at most
    /// [`MAX_IMAGE`].
    pub image: BTreeMap<(PointType, u32), Sample>,
    /// The IIN of its last response.
    pub iin: Iin,
    /// The session all of this belongs to.
    pub session: u64,
    /// When the last integrity poll of this session answered.
    pub integrity_at: Option<Instant>,
    /// When the last event read of this session answered.
    pub events_at: Option<Instant>,
    /// The outstation said it has events (IIN CLASS_n_EVENTS).
    pub events_waiting: bool,
    /// Unsolicited responses were enabled or disabled in this session.
    pub unsolicited_set: bool,
    /// The last register book read.
    pub book: Option<Arc<[crate::book::Row]>>,
    /// The points polls read: only their events are kept in `pending`.
    pub wanted: HashSet<(PointType, u32)>,
    /// The events of wanted points since the poll that read them last, in
    /// the order they came, at most [`MAX_PENDING`] per point.
    pub pending: HashMap<(PointType, u32), VecDeque<Sample>>,
    /// When the last periodic freeze was sent (or the session's schedule
    /// of freezes started).
    pub freeze_at: Option<Instant>,
}

impl Out {
    /// Take one object into the image; `false`: a point the image has no
    /// room for, not kept.
    fn take(&mut self, i: &Item) -> bool {
        let Data::Point(v) = &i.data else {
            return true;
        };
        let sample = Sample {
            value: *v,
            group: i.group,
            variation: i.variation,
        };
        let key = (v.ty, i.index);
        if objects::is_event(i.group) && self.wanted.contains(&key) {
            let queue = self.pending.entry(key).or_default();
            if queue.len() >= MAX_PENDING {
                queue.pop_front();
                debug!(
                    index = i.index,
                    "events of a point not polled yet: the oldest goes"
                );
            }
            queue.push_back(sample.clone());
        }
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

    fn note_iin(&mut self, iin: Iin) {
        self.iin = iin;
        if iin.intersects(Iin::CLASS_EVENTS) {
            self.events_waiting = true;
        }
    }
}

/// Who an outstation is: by its link address (a client or serial channel,
/// a listener that identifies by link address), or by the peer's IP (a
/// listener that identifies by peer IP).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Identity {
    Address(u16),
    Ip(IpAddr),
}

/// Frames of a session, counted without a lock.
#[derive(Debug, Default)]
pub struct Counters {
    frames_in: AtomicU64,
    frames_out: AtomicU64,
}

/// A session of a listening connection, as `sessions` lists it.
#[derive(Debug, Clone)]
pub struct SessionInfo {
    pub id: u64,
    pub chan: Chan,
    pub peer: SocketAddr,
    pub address: u16,
    pub since_us: u64,
    counters: Arc<Counters>,
    kill: Arc<Notify>,
}

impl SessionInfo {
    pub fn frames_in(&self) -> u64 {
        self.counters.frames_in.load(Ordering::Relaxed)
    }

    pub fn frames_out(&self) -> u64 {
        self.counters.frames_out.load(Ordering::Relaxed)
    }
}

/// What the channels of one connection share with the driver.
#[derive(Debug, Default)]
pub struct State {
    /// Per outstation, by identity. A listened session's entry goes when
    /// the session ends.
    pub outs: HashMap<Identity, Out>,
    pub sessions: BTreeMap<Identity, SessionInfo>,
    /// Why the channel of a client connection ended.
    pub dead: Option<End>,
    outcomes: VecDeque<Outcome>,
}

impl State {
    /// The outstation `key` as seen by session `session`: a newer session
    /// starts it again (an empty image, the integrity poll first); an
    /// older one changes nothing.
    pub fn out(&mut self, key: Identity, session: u64) -> &mut Out {
        let out = self.outs.entry(key).or_default();
        if session > out.session {
            *out = Out {
                session,
                ..Out::default()
            };
        }
        out
    }

    /// [`State::out`], unless a newer session has it.
    fn live_out(&mut self, key: Identity, session: u64) -> Option<&mut Out> {
        let out = self.out(key, session);
        if out.session == session {
            Some(out)
        } else {
            None
        }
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

/// What a request keeps of its response's objects (the image takes them
/// either way).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    /// Every object, in [`Answer::items`].
    Items,
    /// None: the caller reads the image.
    Nothing,
}

/// What a request got back.
#[derive(Debug, Clone, Default)]
pub struct Answer {
    /// The IIN of every fragment, or-ed.
    pub iin: Iin,
    /// The objects, with [`Keep::Items`].
    pub items: Vec<Item>,
    /// Why the objects stopped parsing, if they did.
    pub error: Option<ObjError>,
    /// When the request's last octet was written (µs since 1970).
    pub sent_us: u64,
    /// When the response's first fragment came (µs since 1970).
    pub recv_us: u64,
}

/// Why a channel ended.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum End {
    #[error("closed by the far side")]
    FarSide,
    #[error("read: {0}")]
    Read(std::io::ErrorKind),
    #[error("write: {0}")]
    Write(std::io::ErrorKind),
    #[error("write: timed out")]
    WriteTimeout,
    #[error("{0}")]
    Frame(FrameError),
    #[error("the link let the channel go")]
    Released,
    #[error("replaced by a new session of the same outstation")]
    Replaced,
    #[error("no frame from the outstation to identify it")]
    NotIdentified,
    #[error("the listener has no room for another outstation")]
    ListenerFull,
    /// Seen by a caller whose channel is gone without a word.
    #[error("the session ended")]
    Gone,
}

/// Why a request got no answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChanError {
    /// The session is gone.
    #[error("{0}")]
    Closed(End),
    #[error("no answer from outstation {0} in time")]
    Timeout(u16),
    #[error("too many requests wait for the channel")]
    Full,
    /// Secure Authentication refused or failed (SAv5).
    #[error("outstation {0}: {1}")]
    Auth(u16, SaError),
}

enum Cmd {
    App {
        dest: u16,
        function: Function,
        objects: Cow<'static, [u8]>,
        keep: Keep,
        sa: Option<Arc<sav5::MasterCfg>>,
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
            Ok(Err(_closed)) => Err(ChanError::Closed(End::Gone)),
            Err(_elapsed) => Err(ChanError::Full),
        }
    }

    /// Send a request to outstation `dest` and wait for its response.
    pub async fn request(
        &self,
        dest: u16,
        function: Function,
        objects: impl Into<Cow<'static, [u8]>>,
        keep: Keep,
    ) -> Result<Answer, ChanError> {
        self.request_with(dest, function, objects, keep, None).await
    }

    /// [`Chan::request`] with Secure Authentication (`sa`): session keys
    /// are changed first when due, a challenge is answered.
    pub async fn request_with(
        &self,
        dest: u16,
        function: Function,
        objects: impl Into<Cow<'static, [u8]>>,
        keep: Keep,
        sa: Option<Arc<sav5::MasterCfg>>,
    ) -> Result<Answer, ChanError> {
        let (reply, rx) = oneshot::channel();
        self.queue(Cmd::App {
            dest,
            function,
            objects: objects.into(),
            keep,
            sa,
            reply,
        })
        .await?;
        match tokio::time::timeout(self.guard(), rx).await {
            Ok(Ok(r)) => r,
            Ok(Err(_dropped)) => Err(ChanError::Closed(End::Gone)),
            Err(_elapsed) => Err(ChanError::Timeout(dest)),
        }
    }

    /// REQUEST_LINK_STATUS to `dest`: is it there?
    pub async fn link_status(&self, dest: u16) -> Result<(), ChanError> {
        let (reply, rx) = oneshot::channel();
        self.queue(Cmd::LinkStatus { dest, reply }).await?;
        match tokio::time::timeout(self.guard(), rx).await {
            Ok(Ok(r)) => r,
            Ok(Err(_dropped)) => Err(ChanError::Closed(End::Gone)),
            Err(_elapsed) => Err(ChanError::Timeout(dest)),
        }
    }
}

/// How a session of a listening connection identifies its outstation.
#[derive(Debug, Clone)]
pub struct Listened {
    pub peer: SocketAddr,
    pub identify_by: IdentifyBy,
    /// Wait for the first frame this long.
    pub identify: Duration,
    /// The outstation address of a session identified by IP that sent no
    /// frame in time.
    pub default_address: u16,
    pub max_sessions: usize,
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
    let (rd, wr) = tokio::io::split(io);
    let task = Task {
        wr,
        cfg,
        shared,
        role,
        chan: Some(chan.clone()),
        decoder: Decoder::default(),
        reasm: HashMap::new(),
        tseq: HashMap::new(),
        aseq: HashMap::new(),
        addressed: HashSet::new(),
        sa: HashMap::new(),
        pending: None,
        identity: None,
        counters: Arc::new(Counters::default()),
        kill: Arc::new(Notify::new()),
        out: Vec::with_capacity(link::MAX_FRAME),
        apdu: Vec::new(),
    };
    (chan, task.run(rd, rx))
}

/// Where a request is in Secure Authentication.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// The key status request (g120v4) is out.
    KeyStatus,
    /// The key change (g120v6) is out.
    KeyChange,
    /// The request itself is out.
    Request,
}

/// An application request waiting for its response.
struct AppReq {
    dest: u16,
    /// The sequence the next fragment must carry.
    seq: u8,
    keep: Keep,
    reply: oneshot::Sender<Result<Answer, ChanError>>,
    deadline: Instant,
    sent: Instant,
    answer: Answer,
    started: bool,
    function: Function,
    objects: Cow<'static, [u8]>,
    phase: Phase,
    /// The last fragment sent for it, as sent (MACs are made over it).
    apdu: Vec<u8>,
    /// A challenge was answered.
    challenged: bool,
}

enum Pending {
    App(Box<AppReq>),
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
            Pending::App(a) => a.deadline,
            Pending::Link { deadline, .. } => *deadline,
        }
    }
}

type Reader = tokio::io::ReadHalf<Box<dyn Io>>;
type Writer = tokio::io::WriteHalf<Box<dyn Io>>;

struct Task {
    wr: Writer,
    cfg: Cfg,
    shared: Arc<Shared>,
    role: Role,
    /// Kept until the session is registered (a listener's), then dropped:
    /// the task ends when the last handle does.
    chan: Option<Chan>,
    decoder: Decoder,
    /// Segments being joined, per accepted source.
    reasm: HashMap<u16, Reassembly>,
    /// Transport sequence per destination.
    tseq: HashMap<u16, u8>,
    /// Application sequence per destination.
    aseq: HashMap<u16, u8>,
    /// The outstations the link sent a request to on this channel: frames
    /// from them are taken (and from the identified one of a listened
    /// session), any other source is dropped.
    addressed: HashSet<u16>,
    /// Secure Authentication per outstation (SAv5): its session keys live
    /// as long as this channel.
    sa: HashMap<u16, sav5::Master>,
    pending: Option<Pending>,
    /// A listened session's identity and the outstation address it was
    /// identified with.
    identity: Option<(Identity, u16)>,
    counters: Arc<Counters>,
    kill: Arc<Notify>,
    /// The octets of one write (every frame of a fragment), reused.
    out: Vec<u8>,
    /// The fragment being sent, reused.
    apdu: Vec<u8>,
}

impl Task {
    async fn run(mut self, mut rd: Reader, mut rx: mpsc::Receiver<Cmd>) {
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
                    Ok(0) => Err(End::FarSide),
                    Ok(n) => match buf.get(..n) {
                        Some(bytes) => self.on_bytes(bytes).await,
                        None => Ok(()),
                    },
                    Err(e) => Err(End::Read(e.kind())),
                },
                cmd = rx.recv(), if idle => match cmd {
                    Some(cmd) => self.start(cmd).await,
                    None => Err(End::Released),
                },
                () = sleep_until(deadline) => self.on_deadline(identify_at).await,
                () = kill.notified() => Err(End::Replaced),
            };
            if let Err(why) = r {
                break why;
            }
        };
        self.end(why);
    }

    fn end(&mut self, why: End) {
        debug!(session = self.cfg.id, "channel ends: {why}");
        match self.pending.take() {
            Some(Pending::App(a)) => {
                if a.reply.send(Err(ChanError::Closed(why.clone()))).is_err() {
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
                if let Some((identity, _)) = self.identity {
                    let id = self.cfg.id;
                    if st.sessions.get(&identity).is_some_and(|s| s.id == id) {
                        st.sessions.remove(&identity);
                    }
                    // what the session read goes with it
                    if st.outs.get(&identity).is_some_and(|o| o.session == id) {
                        st.outs.remove(&identity);
                    }
                }
            }
        }
    }

    /// Write the frames in `out` (`frames` of them) at once.
    async fn flush(&mut self, frames: u64) -> Result<(), End> {
        match tokio::time::timeout(self.cfg.timeout, self.wr.write_all(&self.out)).await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => return Err(End::Write(e.kind())),
            Err(_elapsed) => return Err(End::WriteTimeout),
        }
        self.counters
            .frames_out
            .fetch_add(frames, Ordering::Relaxed);
        Ok(())
    }

    /// A link frame without data to `dest`.
    async fn write_link(&mut self, control: Control, dest: u16) -> Result<(), End> {
        self.out.clear();
        link::encode_into(&mut self.out, control, dest, self.cfg.master, &[])
            .map_err(End::Frame)?;
        self.flush(1).await
    }

    /// An application fragment that `build` writes, to `dest`, in as many
    /// link frames as it takes (unconfirmed user data), in one write.
    async fn send_apdu(&mut self, dest: u16, build: impl FnOnce(&mut Vec<u8>)) -> Result<(), End> {
        let mut apdu = std::mem::take(&mut self.apdu);
        apdu.clear();
        build(&mut apdu);
        self.out.clear();
        let control = Control::primary(true, Primary::UnconfirmedUserData);
        let master = self.cfg.master;
        let seq = self.tseq.entry(dest).or_default();
        let out = &mut self.out;
        let mut frames = 0u64;
        let encoded = transport::each_segment(&apdu, seq, |segment| {
            frames += 1;
            link::encode_into(out, control, dest, master, segment)
        });
        self.apdu = apdu;
        encoded.map_err(End::Frame)?;
        self.flush(frames).await
    }

    async fn start(&mut self, cmd: Cmd) -> Result<(), End> {
        trace!(session = self.cfg.id, "send {cmd:?}");
        let now = Instant::now();
        let deadline = now + self.cfg.timeout;
        match cmd {
            Cmd::App {
                dest,
                function,
                objects,
                keep,
                sa,
                reply,
            } => {
                self.addressed.insert(dest);
                let phase = match sa {
                    Some(cfg) => {
                        let m = self
                            .sa
                            .entry(dest)
                            .or_insert_with(|| sav5::Master::new(cfg.clone()));
                        if **m.cfg() != *cfg {
                            *m = sav5::Master::new(cfg);
                        }
                        if m.needs_keys(now, function) {
                            Phase::KeyStatus
                        } else {
                            Phase::Request
                        }
                    }
                    None => {
                        self.sa.remove(&dest);
                        Phase::Request
                    }
                };
                let mut a = Box::new(AppReq {
                    dest,
                    seq: 0,
                    keep,
                    reply,
                    deadline,
                    sent: now,
                    answer: Answer::default(),
                    started: false,
                    function,
                    objects,
                    phase,
                    apdu: Vec::new(),
                    challenged: false,
                });
                match phase {
                    Phase::KeyStatus => {
                        let objects = self
                            .sa
                            .get(&dest)
                            .map(sav5::Master::status_request)
                            .unwrap_or_default();
                        self.send_step(&mut a, Function::AuthRequest, &objects)
                            .await?;
                    }
                    _ => self.send_request(&mut a).await?,
                }
                self.pending = Some(Pending::App(a));
            }
            Cmd::LinkStatus { dest, reply } => {
                self.addressed.insert(dest);
                let c = Control::primary(true, Primary::RequestLinkStatus);
                self.write_link(c, dest).await?;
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

    /// The next application sequence to `dest`.
    fn next_seq(&mut self, dest: u16) -> u8 {
        let next = self.aseq.entry(dest).or_default();
        let seq = *next;
        *next = (seq + 1) & 0x0F;
        seq
    }

    /// Send `apdu` for request `a`, which now waits for its answer.
    async fn send_fragment(&mut self, a: &mut AppReq, seq: u8, apdu: Vec<u8>) -> Result<(), End> {
        self.send_apdu(a.dest, |out| out.extend_from_slice(&apdu))
            .await?;
        a.seq = seq;
        a.apdu = apdu;
        a.deadline = Instant::now() + self.cfg.timeout;
        Ok(())
    }

    /// One authentication step of `a` (a new sequence).
    async fn send_step(&mut self, a: &mut AppReq, f: Function, objects: &[u8]) -> Result<(), End> {
        let seq = self.next_seq(a.dest);
        self.send_fragment(a, seq, app::request(seq, f, objects))
            .await
    }

    /// The request of `a` itself (in aggressive mode when that is on).
    async fn send_request(&mut self, a: &mut AppReq) -> Result<(), End> {
        let seq = self.next_seq(a.dest);
        let aggressive = self
            .sa
            .get_mut(&a.dest)
            .and_then(|m| m.aggressive(seq, a.function, &a.objects));
        if aggressive.is_some() {
            self.shared
                .lock()
                .record(Outcome::count(Diag::AuthAggressive));
        }
        let apdu = aggressive.unwrap_or_else(|| app::request(seq, a.function, &a.objects));
        a.phase = Phase::Request;
        self.send_fragment(a, seq, apdu).await?;
        a.sent = Instant::now();
        a.answer.sent_us = wyrm_core::clock::now_us();
        Ok(())
    }

    /// End request `a` with authentication error `e`; the outstation's
    /// session keys go (the next request changes them first).
    fn auth_failed(&mut self, a: AppReq, e: SaError) {
        debug!(
            session = self.cfg.id,
            outstation = a.dest,
            "authentication: {e}"
        );
        if let Some(m) = self.sa.get_mut(&a.dest) {
            m.drop_keys();
        }
        self.shared
            .lock()
            .record(Outcome::count(Diag::AuthFailures));
        if a.reply.send(Err(ChanError::Auth(a.dest, e))).is_err() {
            trace!("the caller left");
        }
    }

    /// An AUTH_RESPONSE from `src` (`apdu` whole, `objects` after its
    /// header) for the request waiting.
    async fn on_auth(&mut self, src: u16, seq: u8, apdu: &[u8], objects: &[u8]) -> Result<(), End> {
        let mut a = match self.pending.take() {
            Some(Pending::App(a)) if a.dest == src && a.seq == seq => a,
            other => {
                self.pending = other;
                debug!(
                    session = self.cfg.id,
                    "AUTH_RESPONSE from {src} dropped: nothing asked"
                );
                self.shared.lock().record(Outcome::count(Diag::Dropped));
                return Ok(());
            }
        };
        let now = Instant::now();
        let Some(m) = self.sa.get_mut(&src) else {
            self.auth_failed(*a, SaError::Off);
            return Ok(());
        };
        match a.phase {
            Phase::KeyStatus => match m.key_change(objects) {
                Ok(change) => {
                    a.phase = Phase::KeyChange;
                    self.send_step(&mut a, Function::AuthRequest, &change)
                        .await?;
                }
                Err(e) => {
                    self.auth_failed(*a, e);
                    return Ok(());
                }
            },
            Phase::KeyChange => match m.confirm(&a.apdu, objects, now) {
                Ok(()) => {
                    self.shared
                        .lock()
                        .record(Outcome::count(Diag::AuthKeyChanges));
                    self.send_request(&mut a).await?;
                }
                Err(e) => {
                    self.auth_failed(*a, e);
                    return Ok(());
                }
            },
            Phase::Request => {
                if let Some(e) = sav5::Master::refused(objects) {
                    self.auth_failed(*a, e);
                    return Ok(());
                }
                if a.challenged {
                    self.auth_failed(*a, SaError::Twice);
                    return Ok(());
                }
                match m.reply(apdu, objects, &a.apdu) {
                    Ok(reply) => {
                        self.shared
                            .lock()
                            .record(Outcome::count(Diag::AuthChallenges));
                        a.challenged = true;
                        // the reply keeps the challenged request's sequence
                        let request = std::mem::take(&mut a.apdu);
                        self.send_fragment(
                            &mut a,
                            seq,
                            app::request(seq, Function::AuthRequest, &reply),
                        )
                        .await?;
                        a.apdu = request;
                    }
                    Err(e) => {
                        self.auth_failed(*a, e);
                        return Ok(());
                    }
                }
            }
        }
        self.pending = Some(Pending::App(a));
        Ok(())
    }

    async fn on_deadline(&mut self, identify_at: Option<Instant>) -> Result<(), End> {
        let now = Instant::now();
        if let Some(p) = self.pending.take_if(|p| p.deadline() <= now) {
            self.shared.lock().record(Outcome::Timeout);
            match p {
                Pending::App(a) => {
                    if a.reply.send(Err(ChanError::Timeout(a.dest))).is_err() {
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
                Role::Listened(l) if l.identify_by == IdentifyBy::PeerIp => {
                    let address = l.default_address;
                    self.identify(address)?;
                }
                _ => return Err(End::NotIdentified),
            }
        }
        Ok(())
    }

    /// Register the session under its identity and report the outstation.
    fn identify(&mut self, address: u16) -> Result<(), End> {
        let Role::Listened(l) = &self.role else {
            return Ok(());
        };
        let identity = match l.identify_by {
            IdentifyBy::PeerIp => Identity::Ip(l.peer.ip()),
            IdentifyBy::LinkAddress => Identity::Address(address),
        };
        let Some(chan) = self.chan.take() else {
            return Ok(());
        };
        let info = SessionInfo {
            id: self.cfg.id,
            chan,
            peer: l.peer,
            address,
            since_us: wyrm_core::clock::now_us(),
            counters: self.counters.clone(),
            kill: self.kill.clone(),
        };
        let old = {
            let mut state = self.shared.lock();
            if state.sessions.len() >= l.max_sessions && !state.sessions.contains_key(&identity) {
                return Err(End::ListenerFull);
            }
            state.sessions.insert(identity, info)
        };
        self.identity = Some((identity, address));
        if let Some(old) = old {
            debug!(peer = %l.peer, "a new session of {identity:?} replaces session {}", old.id);
            old.kill.notify_one();
        }
        let (name, ip) = match identity {
            Identity::Address(a) => (format!("outstation_{a}"), String::new()),
            Identity::Ip(ip) => (ip_name(ip), ip.to_string()),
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
                    return Ok(());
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
        Ok(())
    }

    /// A source this channel takes frames from: an outstation the link
    /// addressed, or the one the session was identified with.
    fn accepts(&self, src: u16) -> bool {
        self.addressed.contains(&src) || matches!(self.identity, Some((_, a)) if a == src)
    }

    /// The image a fragment from `src` goes to: the session's identity on
    /// a listener, the address on a client or serial channel.
    fn key(&self, src: u16) -> Identity {
        match self.identity {
            Some((identity, _)) => identity,
            None => Identity::Address(src),
        }
    }

    async fn on_bytes(&mut self, bytes: &[u8]) -> Result<(), End> {
        self.decoder.push(bytes);
        while let Some(f) = self.decoder.next_frame() {
            match f {
                Ok(frame) => self.on_frame(frame).await?,
                Err(e) => {
                    debug!(session = self.cfg.id, "frame dropped: {e}");
                    self.shared.lock().record(Outcome::count(Diag::Dropped));
                }
            }
        }
        Ok(())
    }

    async fn on_frame(&mut self, frame: link::Frame) -> Result<(), End> {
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
            self.identify(frame.src)?;
        }
        if !self.accepts(frame.src) {
            debug!(
                session = self.cfg.id,
                "frame from {} dropped: no outstation of this channel", frame.src
            );
            self.shared.lock().record(Outcome::count(Diag::Dropped));
            return Ok(());
        }
        self.counters.frames_in.fetch_add(1, Ordering::Relaxed);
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
                self.write_link(Control::secondary(true, a), frame.src)
                    .await?;
            }
            if matches!(f, Primary::ConfirmedUserData | Primary::UnconfirmedUserData) {
                let r = self.reasm.entry(frame.src).or_default();
                match r.push(&frame.data) {
                    Segment::Done(apdu) => self.on_apdu(frame.src, &apdu).await?,
                    Segment::More => {}
                    Segment::Dropped => {
                        self.reasm.remove(&frame.src);
                        debug!(
                            session = self.cfg.id,
                            "segment from {} dropped: out of sequence or too long", frame.src
                        );
                        self.shared.lock().record(Outcome::count(Diag::Dropped));
                    }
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

    async fn on_apdu(&mut self, src: u16, apdu: &[u8]) -> Result<(), End> {
        let r = match app::parse_response(apdu) {
            Ok(r) => r,
            Err(e) => {
                debug!(session = self.cfg.id, "fragment from {src} dropped: {e}");
                self.shared.lock().record(Outcome::count(Diag::Dropped));
                return Ok(());
            }
        };
        if r.function == Function::AuthResponse {
            return self.on_auth(src, r.control.seq, apdu, r.objects).await;
        }
        let unsolicited = r.function == Function::UnsolicitedResponse || r.control.uns;
        if !unsolicited {
            // a plain response to an authentication step: no SAv5 there
            let step = match self.pending.take() {
                Some(Pending::App(a))
                    if a.dest == src && a.seq == r.control.seq && a.phase != Phase::Request =>
                {
                    Some(a)
                }
                other => {
                    self.pending = other;
                    None
                }
            };
            if let Some(a) = step {
                let why = if r.iin.intersects(Iin::ERRORS) {
                    (r.iin & Iin::ERRORS).names().join(", ")
                } else {
                    "a plain response".to_owned()
                };
                self.auth_failed(*a, SaError::NotSupported(why));
                return Ok(());
            }
        }
        let keep = match &self.pending {
            _ if unsolicited => Keep::Nothing,
            Some(Pending::App(a))
                if a.dest == src && a.seq == r.control.seq && (a.started || r.control.fir) =>
            {
                a.keep
            }
            _ => {
                debug!(
                    session = self.cfg.id,
                    "response from {src} with sequence {} dropped", r.control.seq
                );
                self.shared.lock().record(Outcome::count(Diag::Dropped));
                return Ok(());
            }
        };
        // the objects go into the image as they are read; only a request
        // that keeps them collects them
        let mut kept = Vec::new();
        let mut lost = 0usize;
        let error = {
            let mut st = self.shared.lock();
            let error = match st.live_out(self.key(src), self.cfg.id) {
                Some(out) => {
                    let error = objects::parse_each(r.objects, |item| {
                        if !out.take(&item) {
                            lost += 1;
                        }
                        if keep == Keep::Items {
                            kept.push(item);
                        }
                    });
                    out.note_iin(r.iin);
                    error
                }
                None => objects::parse_each(r.objects, |item| {
                    if keep == Keep::Items {
                        kept.push(item);
                    }
                }),
            };
            if unsolicited {
                st.record(Outcome::count(Diag::Unsolicited));
            }
            error
        };
        if let Some(e) = &error {
            debug!(session = self.cfg.id, "objects from {src}: {e}");
        }
        if lost > 0 {
            debug!(
                session = self.cfg.id,
                "{lost} points of outstation {src} not kept: the image holds {MAX_IMAGE} at most"
            );
        }
        if r.control.con {
            let (seq, uns) = (r.control.seq, unsolicited);
            self.send_apdu(src, |apdu| app::write_confirm(apdu, seq, uns))
                .await?;
        }
        if unsolicited {
            return Ok(());
        }
        let timeout = self.cfg.timeout;
        let Some(Pending::App(a)) = self.pending.as_mut() else {
            return Ok(());
        };
        if !a.started {
            a.answer.recv_us = wyrm_core::clock::now_us();
            a.started = true;
        }
        a.answer.iin |= r.iin;
        a.answer.items.extend(kept);
        if a.answer.error.is_none() {
            a.answer.error = error;
        }
        if !r.control.fin {
            a.seq = (a.seq + 1) & 0x0F;
            a.deadline = Instant::now() + timeout;
            return Ok(());
        }
        if let Some(Pending::App(a)) = self.pending.take() {
            let AppReq {
                reply,
                sent,
                answer,
                ..
            } = *a;
            let rtt = sent.elapsed();
            let o = if answer.iin.intersects(Iin::ERRORS) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::Frame;
    use crate::objects::{Flags, Raw};
    use tokio::io::DuplexStream;

    const MASTER: u16 = 1;

    /// One analog input g30 v1 at `index` with `value`.
    fn ai(index: u8, value: i32) -> Vec<u8> {
        let mut o = vec![30, 1, 0x00, index, index, 0x01];
        o.extend_from_slice(&value.to_le_bytes());
        o
    }

    /// The frames of a fragment an outstation `src` sends.
    fn frames(src: u16, function: Function, seq: u8, objects: &[u8]) -> Vec<u8> {
        let uns = function == Function::UnsolicitedResponse;
        let c = app::Control {
            fir: true,
            fin: true,
            con: false,
            uns,
            seq,
        };
        let apdu = app::response(c, function, Iin::NONE, objects);
        let mut tseq = 0;
        let mut out = Vec::new();
        for seg in transport::segments(&apdu, &mut tseq) {
            let c = Control::primary(false, Primary::UnconfirmedUserData);
            out.extend(Frame::new(c, MASTER, src, seg).encode().unwrap());
        }
        out
    }

    /// The application sequence of the request the master sent.
    async fn request_seq(io: &mut DuplexStream) -> u8 {
        let mut d = Decoder::default();
        let mut r = Reassembly::default();
        let mut buf = [0u8; 512];
        loop {
            let n = io.read(&mut buf).await.unwrap();
            d.push(&buf[..n]);
            while let Some(f) = d.next_frame() {
                if let Segment::Done(apdu) = r.push(&f.unwrap().data) {
                    return app::parse_request(&apdu).unwrap().control.seq;
                }
            }
        }
    }

    async fn until(what: &str, f: impl Fn() -> bool) {
        for _ in 0..500 {
            if f() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("{what}");
    }

    fn value(st: &State, key: Identity, index: u32) -> Option<Raw> {
        let out = st.outs.get(&key)?;
        Some(out.image.get(&(PointType::AnalogInput, index))?.value.raw)
    }

    fn cfg(id: u64) -> Cfg {
        Cfg {
            master: MASTER,
            timeout: Duration::from_secs(2),
            id,
        }
    }

    /// Frames of an outstation the link never addressed are dropped and
    /// counted; they make no image. The addressed one is answered.
    #[tokio::test]
    async fn a_client_channel_takes_only_the_outstations_it_addressed() {
        let (io, mut far) = tokio::io::duplex(4096);
        let shared = Arc::new(Shared::default());
        let (chan, task) = start(Box::new(io), cfg(7), shared.clone(), Role::Client);
        let task = tokio::spawn(task);
        far.write_all(&frames(77, Function::UnsolicitedResponse, 0, &ai(0, 5)))
            .await
            .unwrap();
        until("the stranger counted", || {
            shared
                .lock()
                .outcomes
                .iter()
                .any(|o| o.counts(Diag::Dropped))
        })
        .await;
        assert!(shared.lock().outs.is_empty(), "no image for a stranger");
        let asker = chan.clone();
        let ask = tokio::spawn(async move {
            asker
                .request(1024, Function::Read, objects::INTEGRITY, Keep::Items)
                .await
        });
        let seq = request_seq(&mut far).await;
        far.write_all(&frames(1024, Function::Response, seq, &ai(3, 42)))
            .await
            .unwrap();
        let a = ask.await.unwrap().unwrap();
        assert_eq!(a.items.len(), 1);
        // addressed now: its unsolicited responses are taken too
        far.write_all(&frames(1024, Function::UnsolicitedResponse, 0, &ai(4, 9)))
            .await
            .unwrap();
        until("the unsolicited value", || {
            value(&shared.lock(), Identity::Address(1024), 4).is_some()
        })
        .await;
        let st = shared.lock();
        assert_eq!(value(&st, Identity::Address(1024), 3), Some(Raw::Int(42)));
        assert_eq!(st.outs.len(), 1);
        drop(st);
        drop(chan);
        task.abort();
    }

    fn listened(peer: &str) -> Role {
        Role::Listened(Listened {
            peer: peer.parse().unwrap(),
            identify_by: IdentifyBy::PeerIp,
            identify: Duration::from_secs(5),
            default_address: 1024,
            max_sessions: 2,
            arrivals: None,
        })
    }

    /// Two outstations with the same link address behind two IPs: a
    /// listener by peer IP keeps two sessions and two images; a source
    /// other than the identified one is dropped; the image goes with its
    /// session.
    #[tokio::test]
    async fn a_listener_by_peer_ip_keeps_outstations_of_one_address_apart() {
        let shared = Arc::new(Shared::default());
        let mut fars = Vec::new();
        let mut tasks = Vec::new();
        for (id, peer, v) in [(11, "10.0.0.1:2000", 1), (12, "10.0.0.2:2000", 2)] {
            let (io, mut far) = tokio::io::duplex(4096);
            let (_chan, task) = start(Box::new(io), cfg(id), shared.clone(), listened(peer));
            tasks.push(tokio::spawn(task));
            far.write_all(&frames(1024, Function::UnsolicitedResponse, 0, &ai(0, v)))
                .await
                .unwrap();
            fars.push(far);
        }
        let a: Identity = Identity::Ip("10.0.0.1".parse().unwrap());
        let b: Identity = Identity::Ip("10.0.0.2".parse().unwrap());
        until("both images", || {
            let st = shared.lock();
            value(&st, a, 0).is_some() && value(&st, b, 0).is_some()
        })
        .await;
        {
            let st = shared.lock();
            assert_eq!(st.sessions.len(), 2);
            assert_eq!(value(&st, a, 0), Some(Raw::Int(1)));
            assert_eq!(value(&st, b, 0), Some(Raw::Int(2)));
        }
        // another source on the first session: dropped
        fars[0]
            .write_all(&frames(5, Function::UnsolicitedResponse, 1, &ai(1, 3)))
            .await
            .unwrap();
        until("the stranger counted", || {
            shared
                .lock()
                .outcomes
                .iter()
                .any(|o| o.counts(Diag::Dropped))
        })
        .await;
        assert_eq!(value(&shared.lock(), a, 1), None);
        // A new identity cannot take a full listener's slot.
        let (io, mut far) = tokio::io::duplex(4096);
        let (_chan, task) = start(
            Box::new(io),
            cfg(13),
            shared.clone(),
            listened("10.0.0.3:2000"),
        );
        let rejected = tokio::spawn(task);
        far.write_all(&frames(1024, Function::UnsolicitedResponse, 0, &ai(0, 3)))
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(2), rejected)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(shared.lock().sessions.len(), 2);

        // A reconnect of an existing identity can replace it at capacity.
        let (io, mut far) = tokio::io::duplex(4096);
        let (_chan, task) = start(
            Box::new(io),
            cfg(14),
            shared.clone(),
            listened("10.0.0.1:2001"),
        );
        tasks.push(tokio::spawn(task));
        far.write_all(&frames(1024, Function::UnsolicitedResponse, 0, &ai(0, 4)))
            .await
            .unwrap();
        until("replacement image", || {
            let state = shared.lock();
            state
                .sessions
                .get(&a)
                .is_some_and(|session| session.id == 14)
                && value(&state, a, 0) == Some(Raw::Int(4))
        })
        .await;

        // the replacement ends: its image goes, the other stays
        drop(far);
        until("the image gone", || !shared.lock().outs.contains_key(&a)).await;
        assert!(shared.lock().outs.contains_key(&b));
        for t in tasks {
            t.abort();
        }
    }

    fn point(index: u32) -> Item {
        Item {
            group: 30,
            variation: 1,
            index,
            data: Data::Point(PointValue {
                ty: PointType::AnalogInput,
                raw: Raw::Int(1),
                flags: Flags::ONLINE,
                time: None,
            }),
        }
    }

    #[test]
    fn the_image_is_bounded_and_starts_again_with_a_session() {
        let mut st = State::default();
        let key = Identity::Address(1024);
        let out = st.out(key, 1);
        let limit = u32::try_from(MAX_IMAGE).unwrap();
        for i in 0..limit {
            assert!(out.take(&point(i)));
        }
        // a new point beyond the bound is not kept; a known one is updated
        assert!(!out.take(&point(limit)));
        assert!(out.take(&point(0)));
        assert_eq!(out.image.len(), MAX_IMAGE);
        out.integrity_at = Some(Instant::now());
        // an older session changes nothing, a newer one starts again
        assert_eq!(st.out(key, 0).image.len(), MAX_IMAGE);
        assert!(st.live_out(key, 0).is_none());
        let out = st.out(key, 2);
        assert!(out.image.is_empty());
        assert!(out.integrity_at.is_none());
    }

    fn event(index: u32, value: i32) -> Item {
        let mut i = point(index);
        i.group = 32;
        if let Data::Point(v) = &mut i.data {
            v.raw = Raw::Int(value);
        }
        i
    }

    #[test]
    fn events_of_wanted_points_wait_for_the_poll() {
        let mut st = State::default();
        let out = st.out(Identity::Address(1024), 1);
        // not wanted yet: only the image
        assert!(out.take(&event(0, 1)));
        assert!(out.pending.is_empty());
        out.wanted.insert((PointType::AnalogInput, 0));
        // a static value is no event
        assert!(out.take(&point(0)));
        assert!(out.pending.is_empty());
        let n = i32::try_from(MAX_PENDING).unwrap();
        for v in 0..=n {
            assert!(out.take(&event(0, v)));
        }
        let queue = &out.pending[&(PointType::AnalogInput, 0)];
        assert_eq!(queue.len(), MAX_PENDING);
        // the oldest went, the newest is last, and in the image
        assert_eq!(queue.front().unwrap().value.raw, Raw::Int(1));
        assert_eq!(queue.back().unwrap().value.raw, Raw::Int(n));
        assert_eq!(
            out.image[&(PointType::AnalogInput, 0)].value.raw,
            Raw::Int(n)
        );
    }

    #[test]
    fn outcomes_keep_the_newest() {
        let mut st = State::default();
        for _ in 0..MAX_OUTCOMES {
            st.record(Outcome::Timeout);
        }
        st.record(Outcome::count(Diag::Dropped));
        let all = st.take_outcomes();
        assert_eq!(all.len(), MAX_OUTCOMES);
        assert!(all.last().is_some_and(|o| o.counts(Diag::Dropped)));
        assert!(st.take_outcomes().is_empty());
    }
}
