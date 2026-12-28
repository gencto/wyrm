//! Watch groups (as DSA's historian): each group follows its watch paths on
//! the broker's in-process session and records them into the [`Store`] by
//! its logging type, buffered and written every `flush` interval.
//!
//! The historian outlives router rebuilds: [`Historian::attach`] binds it to
//! each new session, [`Historian::detach`] flushes and lets go of the old one.
//!
//! A group follows its points on sessions of its own when the broker gives
//! a way to open them ([`Historian::open_sessions_with`]), at most
//! [`FOLLOWS_PER_SESSION`] points on each: Zenoh 1.10 adds a resource to a
//! session for each subscriber of a plain key and checks every new
//! subscriber against all of them, so 10 000 subscribers on one session
//! cost 50 million key comparisons (57 s on a Cortex-A72; docs/backlog.md
//! §14).

use crate::store::{encode_row, NewRow, Row, SealReport, Store};
use std::collections::HashMap;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use tokio::task::{JoinHandle, JoinSet};
use tracing::{debug, warn};
use wyrm_client::{ValEvent, WyrmClient};
use wyrm_core::clock::now_us;
use wyrm_core::{Quality, Sample};
use zenoh::Session;

wyrm_core::wire_enum! {
    /// What a group records (DSA `Logging Type`). The code is what the
    /// registry stores (`PutWatchGroup.logging`); the name is the DSA name,
    /// the one form the `logging_type` parameter lists, shows and takes.
    pub enum Logging {
        /// Nothing (the group is paused).
        None = 0 => "None",
        /// The last value of each point every `interval`, changed or not.
        Interval = 1 => "Interval",
        /// Every update.
        AllData = 2 => "All Data",
        /// Updates whose value or quality differ from the last one recorded.
        PointChange = 3 => "Point Change",
    }
}

/// One watch group as configured (stored by the admin's registry).
#[derive(Debug, Clone, PartialEq)]
pub struct GroupCfg {
    pub name: String,
    pub logging: Logging,
    /// `Interval` logging: how often (ms).
    pub interval_ms: u64,
    /// How often the buffer goes to disk (ms; DSA `Buffer Flush Time`).
    pub flush_ms: u64,
    pub watches: Vec<WatchCfg>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WatchCfg {
    /// Node id under the group (`w1`, `w2`, …).
    pub id: String,
    /// Point key, `wy/<site>/downstream/…`.
    pub key: String,
    pub enabled: bool,
}

/// Opens one more session on the broker's router runtime (in process). The
/// historian closes what it opened when its group stops.
pub type SessionOpener =
    Arc<dyn Fn() -> Pin<Box<dyn Future<Output = zenoh::Result<Session>> + Send>> + Send + Sync>;

/// Points a group follows on one session of its own (see the module
/// documentation): 10 000 points take 40 sessions of about 80 KiB each.
pub const FOLLOWS_PER_SESSION: usize = 256;

/// Stored-value reads of the follows of all groups in flight at once.
pub const FOLLOW_READS: usize = 64;
/// Of those, the reads of one owner's points (a link, or a site section
/// that is no link's): a link that holds its reads to their timeout holds
/// this many turns and leaves the rest to the others.
pub const FOLLOW_READS_PER_OWNER: usize = 16;

/// The turns of the follows' stored reads: one window for all, one per
/// owner. Only the stored read of a point waits here, never its subscriber.
pub(crate) struct FollowReads {
    all: Arc<tokio::sync::Semaphore>,
    /// One entry per owner ever followed (links and sections: few).
    owners: Mutex<HashMap<String, Arc<tokio::sync::Semaphore>>>,
}

impl FollowReads {
    fn new() -> Self {
        Self {
            all: Arc::new(tokio::sync::Semaphore::new(FOLLOW_READS)),
            owners: Mutex::default(),
        }
    }

    /// `wy/<site>/downstream/<link>` of a link's point, else
    /// `wy/<site>/<section>`.
    fn owner(key: &str) -> String {
        wyrm_client::owner_key(key)
            .unwrap_or_else(|| key.splitn(4, '/').take(3).collect::<Vec<_>>().join("/"))
    }

    /// The window of `key`'s owner.
    fn of(&self, key: &str) -> Arc<tokio::sync::Semaphore> {
        self.owners
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .entry(Self::owner(key))
            .or_insert_with(|| Arc::new(tokio::sync::Semaphore::new(FOLLOW_READS_PER_OWNER)))
            .clone()
    }
}

/// Shortest flush and logging intervals.
pub const MIN_FLUSH_MS: u64 = 100;
pub const MIN_INTERVAL_MS: u64 = 100;
/// Rows waiting for a flush, all groups together; more are dropped
/// (counted). About 10–20 MiB of memory.
pub const MAX_PENDING: u64 = 200_000;
/// A sample's time comes from its source. One further ahead than this, or
/// further back than [`MAX_BEHIND_US`], is dropped (counted): it would make
/// a day file that retention and Auto Purge never reach (ADR 0014).
pub const MAX_AHEAD_US: u64 = 5 * 60 * 1_000_000;
/// Late samples (a device that buffered while offline) are kept up to 31
/// days back.
pub const MAX_BEHIND_US: u64 = 31 * 86_400 * 1_000_000;

/// Tail rows sealed plus journal entries packed by one [`Store::seal`] of
/// the historian (ADR 0053): a flush that leaves more seals again at the
/// next flush.
pub const SEAL_BUDGET: usize = 200_000;
/// The historian also seals this often, whether groups flush or not
/// (rows a restore or a standby wrote, a broker with no group).
pub const SEAL_EVERY: Duration = Duration::from_secs(60);

/// The seals of one historian: one at a time, and whether the last one
/// left work.
#[derive(Default)]
struct Sealing {
    /// Held by the seal that runs; another caller leaves it to that one.
    busy: Mutex<()>,
    /// The last seal stopped at its budget, or met a seal that ran: the
    /// next flush seals even with no rows to write.
    more: AtomicBool,
}

impl Sealing {
    /// Seal what is due at `now` (blocking). Failures are logged only: the
    /// rows stay in the tail, where every read finds them, and the next
    /// seal tries again. A panic of the seal is caught and logged too: it
    /// never reaches the write it follows.
    fn run(&self, store: &Store, counters: &Counters, now: impl FnOnce() -> u64) {
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.seal(store, now)));
        if ran.is_err() {
            self.more.store(false, Ordering::Relaxed);
            warn!("history seal: it panicked; the rows stay in the tail");
        }
        counters.seals.fetch_add(1, Ordering::Relaxed);
    }

    fn seal(&self, store: &Store, now: impl FnOnce() -> u64) -> Option<SealReport> {
        let _held = match self.busy.try_lock() {
            Ok(g) => g,
            Err(std::sync::TryLockError::Poisoned(p)) => p.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => {
                self.more.store(true, Ordering::Relaxed);
                return None;
            }
        };
        match store.seal(now(), SEAL_BUDGET) {
            Ok(r) => {
                self.more.store(r.more, Ordering::Relaxed);
                Some(r)
            }
            Err(e) => {
                self.more.store(false, Ordering::Relaxed);
                warn!("history seal: {e}");
                None
            }
        }
    }
}

/// The clock of one historian: µs since the Unix epoch. The broker's is
/// [`now_us`]; a test gives its own to place a run on the days it wants.
pub type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;

/// `t` is close enough to `now` to be stored.
pub fn plausible(t: u64, now: u64) -> bool {
    t <= now.saturating_add(MAX_AHEAD_US) && t >= now.saturating_sub(MAX_BEHIND_US)
}

/// Counters for `sys/history`.
#[derive(Debug, Default)]
pub struct Counters {
    /// Rows written since start.
    pub rows_written: AtomicU64,
    /// Rows dropped: buffer full or a failed write.
    pub dropped: AtomicU64,
    /// Rows waiting for a flush.
    pub pending: AtomicU64,
    /// Duration of the last flush (µs).
    pub last_flush_us: AtomicU64,
    pub write_errors: AtomicU64,
    /// Seals run to their end since start (after flushes and on the
    /// minute; ADR 0053), failed ones included.
    pub seals: AtomicU64,
    last_error: Mutex<Option<String>>,
}

impl Counters {
    pub fn last_error(&self) -> Option<String> {
        self.last_error
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }
}

/// Counters of one history sink since start (ADR 0026).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct SinkStats {
    /// Rows handed out in batches.
    pub rows_sent: u64,
    /// Rows of its groups deleted before it confirmed them.
    pub dropped_unsent: u64,
    /// Time of its last batch request (µs), 0 = none.
    pub last_request_us: u64,
}

struct Running {
    cfg: GroupCfg,
    stop: watch::Sender<bool>,
    task: JoinHandle<()>,
}

#[derive(Default)]
struct Run {
    session: Option<Session>,
    /// More sessions on the same runtime, for the follows of big groups.
    opener: Option<SessionOpener>,
    groups: HashMap<String, Running>,
    /// The `~val?history=` queryables of this session.
    serve: Option<JoinHandle<()>>,
    /// The seal of every [`SEAL_EVERY`].
    sealer: Option<JoinHandle<()>>,
}

pub struct Historian {
    store: Arc<Store>,
    counters: Arc<Counters>,
    /// Last row written per point key.
    last: Arc<Mutex<HashMap<String, Row>>>,
    run: Mutex<Run>,
    /// Reads at the same time ([`crate::query::MAX_QUERIES`]).
    pub(crate) reads: tokio::sync::Semaphore,
    /// Stored-value reads of every group's follows ([`FOLLOW_READS`]).
    follow_reads: Arc<FollowReads>,
    sinks: Mutex<HashMap<String, SinkStats>>,
    /// Every "now" of this historian: the plausibility of a sample's time,
    /// the time of an `Interval` row, the open end of a history range, the
    /// `now` of a seal.
    clock: Clock,
    sealing: Arc<Sealing>,
}

impl Historian {
    pub fn open(dir: &Path) -> crate::store::Result<Arc<Self>> {
        Self::open_on(dir, Arc::new(now_us))
    }

    /// [`Historian::open`] on `clock` instead of the wall clock: time is an
    /// input, so a test runs on fixed days (a run across UTC midnight
    /// included) whatever the hour it is run at (feature `testkit`).
    #[cfg(feature = "testkit")]
    pub fn open_with_clock(dir: &Path, clock: Clock) -> crate::store::Result<Arc<Self>> {
        Self::open_on(dir, clock)
    }

    fn open_on(dir: &Path, clock: Clock) -> crate::store::Result<Arc<Self>> {
        Ok(Arc::new(Self {
            store: Arc::new(Store::open(dir)?),
            counters: Arc::default(),
            last: Arc::default(),
            run: Mutex::default(),
            reads: tokio::sync::Semaphore::new(crate::query::MAX_QUERIES),
            follow_reads: Arc::new(FollowReads::new()),
            sinks: Mutex::default(),
            clock,
            sealing: Arc::default(),
        }))
    }

    /// Seal what is due now into blocks (blocking), as after a flush: for
    /// rows written past the groups (a restore). A failure is logged; when
    /// another seal runs, that one goes on at the next flush.
    pub fn seal(&self) {
        self.sealing
            .run(&self.store, &self.counters, || self.now_us());
    }

    /// This historian's time (µs since the Unix epoch).
    pub fn now_us(&self) -> u64 {
        (self.clock)()
    }

    /// Change the counters of sink `name` (created at zero).
    pub fn sink_stats<T>(&self, name: &str, f: impl FnOnce(&mut SinkStats) -> T) -> T {
        let mut m = self.sinks.lock().unwrap_or_else(|p| p.into_inner());
        f(m.entry(name.to_owned()).or_default())
    }

    /// Forget the counters of a removed sink.
    pub fn forget_sink(&self, name: &str) {
        self.sinks
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(name);
    }

    pub fn store(&self) -> &Arc<Store> {
        &self.store
    }

    pub fn counters(&self) -> &Counters {
        &self.counters
    }

    /// The last row written for `key` since start.
    pub fn last_written(&self, key: &str) -> Option<Row> {
        self.last
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(key)
            .cloned()
    }

    /// Forget what was written for `key` (after a purge).
    pub fn forget(&self, key: &str) {
        self.last
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(key);
    }

    /// Bind to `session` (a new router runtime), run `groups`, and answer
    /// `get <point>/~val?history=…` on `serve` (key expressions such as
    /// `wy/<site>/downstream/**/~val`) and, with `watches` (the
    /// `wy/<site>/sys/history` node), at each watch's key (ADR 0020).
    pub fn attach(
        self: &Arc<Self>,
        session: Session,
        groups: Vec<GroupCfg>,
        serve: Vec<String>,
        watches: Option<String>,
    ) {
        {
            let mut run = self.run.lock().unwrap_or_else(|p| p.into_inner());
            run.session = Some(session.clone());
            if let Some(old) = run.serve.take() {
                old.abort();
            }
            if !serve.is_empty() || watches.is_some() {
                run.serve = Some(tokio::spawn(crate::query::serve(
                    self.clone(),
                    session,
                    serve,
                    watches,
                )));
            }
            if let Some(old) = run.sealer.take() {
                old.abort();
            }
            run.sealer = Some(tokio::spawn(seal_every(
                self.store.clone(),
                self.sealing.clone(),
                self.counters.clone(),
                self.clock.clone(),
            )));
        }
        self.configure(groups);
    }

    /// How a group opens sessions of its own on the runtime of the next
    /// [`attach`](Self::attach) (`None`: every follow on the attached
    /// session). Set before `attach`; [`detach`](Self::detach) forgets it.
    pub fn open_sessions_with(&self, opener: Option<SessionOpener>) {
        self.run.lock().unwrap_or_else(|p| p.into_inner()).opener = opener;
    }

    /// What [`open_sessions_with`](Self::open_sessions_with) set.
    pub fn opener(&self) -> Option<SessionOpener> {
        self.run
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .opener
            .clone()
    }

    /// Flush and stop every group; the session goes away.
    pub async fn detach(&self) {
        let groups: Vec<Running> = {
            let mut run = self.run.lock().unwrap_or_else(|p| p.into_inner());
            run.session = None;
            run.opener = None;
            if let Some(serve) = run.serve.take() {
                serve.abort();
            }
            if let Some(sealer) = run.sealer.take() {
                sealer.abort();
            }
            run.groups.drain().map(|(_, r)| r).collect()
        };
        for r in groups {
            stop(r).await;
        }
    }

    /// Run `groups` now: a group whose settings changed restarts, a group
    /// gone stops (both after a flush).
    /// The point a watch records: `group`/`id` as under `sys/history`.
    pub(crate) fn watch_point(&self, group: &str, id: &str) -> Option<String> {
        let run = self.run.lock().unwrap_or_else(|p| p.into_inner());
        let g = run.groups.get(group)?;
        g.cfg
            .watches
            .iter()
            .find(|w| w.id == id)
            .map(|w| w.key.clone())
    }

    pub fn configure(&self, groups: Vec<GroupCfg>) {
        let mut run = self.run.lock().unwrap_or_else(|p| p.into_inner());
        let Some(session) = run.session.clone() else {
            return;
        };
        let wanted: HashMap<String, GroupCfg> =
            groups.into_iter().map(|g| (g.name.clone(), g)).collect();
        let stale: Vec<String> = run
            .groups
            .iter()
            .filter(|(name, r)| wanted.get(*name) != Some(&r.cfg))
            .map(|(name, _)| name.clone())
            .collect();
        for name in stale {
            if let Some(r) = run.groups.remove(&name) {
                tokio::spawn(stop(r));
            }
        }
        for (name, cfg) in wanted {
            if run.groups.contains_key(&name) {
                continue;
            }
            let (tx, rx) = watch::channel(false);
            let task = tokio::spawn(run_group(
                self.follow_reads.clone(),
                (self.store.clone(), self.clock.clone(), self.sealing.clone()),
                self.counters.clone(),
                self.last.clone(),
                (session.clone(), run.opener.clone()),
                cfg.clone(),
                rx,
            ));
            run.groups.insert(
                name,
                Running {
                    cfg,
                    stop: tx,
                    task,
                },
            );
        }
    }
}

async fn stop(r: Running) {
    let _ = r.stop.send(true);
    let abort = r.task.abort_handle();
    if tokio::time::timeout(Duration::from_secs(10), r.task)
        .await
        .is_err()
    {
        warn!(group = %r.cfg.name, "history group did not stop in time");
        abort.abort();
    }
}

/// One watch while its group runs.
struct Point {
    key: String,
    series: u32,
    /// Last row on disk: in the store at the start, or written by a flush.
    stored: Option<Row>,
    /// Last row put in the buffer since the last flush. A write that fails
    /// drops it, and `stored` stays what is on disk. Duplicates and
    /// unchanged values are skipped against this one, else `stored`.
    pushed: Option<Row>,
    /// Last sample seen (`Interval` logging).
    seen: Option<Sample>,
}

/// Seal every [`SEAL_EVERY`] while the historian is attached.
async fn seal_every(
    store: Arc<Store>,
    sealing: Arc<Sealing>,
    counters: Arc<Counters>,
    clock: Clock,
) {
    let mut tick = tokio::time::interval(SEAL_EVERY);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tick.tick().await;
        let (st, s, n, c) = (
            store.clone(),
            sealing.clone(),
            counters.clone(),
            clock.clone(),
        );
        if let Err(e) = tokio::task::spawn_blocking(move || s.run(&st, &n, || c())).await {
            warn!("history seal: the task ended without an answer: {e}");
        }
    }
}

async fn run_group(
    follow_reads: Arc<FollowReads>,
    (store, clock, sealing): (Arc<Store>, Clock, Arc<Sealing>),
    counters: Arc<Counters>,
    last: Arc<Mutex<HashMap<String, Row>>>,
    (session, opener): (Session, Option<SessionOpener>),
    cfg: GroupCfg,
    mut stop: watch::Receiver<bool>,
) {
    if cfg.logging == Logging::None {
        return;
    }
    let keys: Vec<String> = cfg
        .watches
        .iter()
        .filter(|w| w.enabled)
        .map(|w| w.key.clone())
        .collect();
    let st = store.clone();
    let points = tokio::task::spawn_blocking(move || {
        let ids = st.series_ids(&keys)?;
        keys.into_iter()
            .zip(ids)
            .map(|(key, series)| {
                let stored = st.edge(series, true)?;
                Ok(Point {
                    key,
                    series,
                    stored,
                    pushed: None,
                    seen: None,
                })
            })
            .collect::<crate::store::Result<Vec<Point>>>()
    })
    .await;
    let mut points = match points {
        Ok(Ok(p)) => p,
        Ok(Err(e)) => {
            warn!(group = %cfg.name, "history group not started: {e}");
            return;
        }
        Err(_) => return,
    };
    let (tx, mut rx) = mpsc::channel::<(usize, Sample)>(4096);
    let mut subs = JoinSet::new();
    // A group of 10 000 new watches is 10 000 `subscribe`s, each a stored
    // read of the `~val` storage, whose queue holds 256: one window for all
    // groups, well below that, keeps the historian from ever filling it
    // (docs/backlog.md §14). Every subscriber is declared at once; only the
    // stored read waits for its turn, first among its owner's points, so a
    // link that answers no read delays the stored values of its own points
    // alone.
    let own = own_sessions(opener.as_ref(), points.len(), &cfg.name).await;
    let mut clients: HashMap<(usize, String), WyrmClient> = HashMap::new();
    for (i, p) in points.iter().enumerate() {
        let on = i / FOLLOWS_PER_SESSION;
        let client = clients
            .entry((on, FollowReads::owner(&p.key)))
            .or_insert_with(|| {
                WyrmClient::new(own.get(on).unwrap_or(&session).clone())
                    .with_stored_reads(follow_reads.of(&p.key))
                    .with_stored_reads(follow_reads.all.clone())
            })
            .clone();
        let (key, tx) = (p.key.clone(), tx.clone());
        subs.spawn(follow(client, key, i, tx));
    }
    drop(tx);
    let mut buffer: Vec<NewRow> = Vec::new();
    let mut flush = tokio::time::interval(Duration::from_millis(cfg.flush_ms.max(MIN_FLUSH_MS)));
    let mut sample_tick =
        tokio::time::interval(Duration::from_millis(cfg.interval_ms.max(MIN_INTERVAL_MS)));
    sample_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let interval = cfg.logging == Logging::Interval;
    debug!(group = %cfg.name, points = points.len(), sessions = own.len(), "history group running");
    loop {
        tokio::select! {
            m = rx.recv() => {
                let Some((i, s)) = m else { break };
                if !plausible(s.t, clock()) {
                    counters.dropped.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                let p = &mut points[i];
                if cfg.logging == Logging::Interval {
                    p.seen = Some(s);
                } else if wanted(cfg.logging, p, &s) {
                    push(&mut buffer, &counters, p, s.t, s.v, s.q);
                }
            }
            _ = sample_tick.tick(), if interval => {
                let t = clock();
                for p in points.iter_mut() {
                    if let Some(s) = p.seen.clone() {
                        push(&mut buffer, &counters, p, t, s.v, s.q);
                    }
                }
            }
            _ = flush.tick() => {
                let to = Flush { store: &store, sealing: &sealing, clock: &clock, seal: true };
                write(to, &counters, &last, &mut points, &mut buffer).await;
            }
            _ = stop.changed() => break,
        }
    }
    subs.shutdown().await;
    drop(clients);
    for s in own {
        if let Err(e) = s.close().await {
            debug!(group = %cfg.name, "history session close: {e}");
        }
    }
    // no seal here: a group stops at every router rebuild, and the minute's
    // seal and the next flush do it
    let to = Flush {
        store: &store,
        sealing: &sealing,
        clock: &clock,
        seal: false,
    };
    write(to, &counters, &last, &mut points, &mut buffer).await;
    debug!(group = %cfg.name, "history group stopped");
}

/// The sessions of a group of `points` follows: one per
/// [`FOLLOWS_PER_SESSION`], none for a small group or without `opener`. A
/// session that does not open leaves its points on the attached session, as
/// before (logged).
async fn own_sessions(opener: Option<&SessionOpener>, points: usize, group: &str) -> Vec<Session> {
    let Some(open) = opener.filter(|_| points > FOLLOWS_PER_SESSION) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(points.div_ceil(FOLLOWS_PER_SESSION));
    for _ in 0..points.div_ceil(FOLLOWS_PER_SESSION) {
        match open().await {
            Ok(s) => out.push(s),
            Err(e) => {
                warn!(%group, "history session: {e}; the rest follow on the broker's session");
                break;
            }
        }
    }
    out
}

/// Follow one point (stored value first, then live), retrying while the
/// router comes up.
async fn follow(client: WyrmClient, key: String, i: usize, tx: mpsc::Sender<(usize, Sample)>) {
    loop {
        match client.subscribe(&key).await {
            Ok(mut events) => {
                while let Some(ev) = events.next().await {
                    if let ValEvent::Sample { sample, .. } = ev {
                        if tx.send((i, sample)).await.is_err() {
                            return;
                        }
                    }
                }
                return;
            }
            Err(e) => {
                debug!(%key, "history subscribe: {e}");
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }
    }
}

/// Is sample `s` a row to record under `logging` (`All Data`, `Point
/// Change`)? Against the newest row of `p`: the one in the buffer, else the
/// one on disk.
fn wanted(logging: Logging, p: &Point, s: &Sample) -> bool {
    let newest = p.pushed.as_ref().or(p.stored.as_ref());
    match logging {
        Logging::AllData => newest.is_none_or(|r| s.t > r.t),
        Logging::PointChange => newest.is_none_or(|r| s.t > r.t && (r.v != s.v || r.q != s.q)),
        Logging::Interval | Logging::None => false,
    }
}

fn push(
    buffer: &mut Vec<NewRow>,
    counters: &Counters,
    p: &mut Point,
    t: u64,
    v: wyrm_core::Value,
    q: Quality,
) {
    if counters.pending.load(Ordering::Relaxed) >= MAX_PENDING {
        counters.dropped.fetch_add(1, Ordering::Relaxed);
        return;
    }
    buffer.push((p.series, t, encode_row(&v, q)));
    counters.pending.fetch_add(1, Ordering::Relaxed);
    p.pushed = Some(Row { t, v, q });
}

/// Where a flush writes: the store, and the seal that follows each write.
#[derive(Clone, Copy)]
struct Flush<'a> {
    store: &'a Arc<Store>,
    sealing: &'a Arc<Sealing>,
    clock: &'a Clock,
    /// Seal after the write (not on the last flush of a group that stops).
    seal: bool,
}

/// Write the buffer, then seal what is due, in one blocking task. The
/// write is counted (`pending`, `rows_written`) as soon as it is on disk,
/// before the seal: a long seal does not hold the room of new samples, and
/// the seal's outcome never changes the write's. With nothing to write,
/// seal only when the last seal left work. A point's buffered row becomes
/// its stored row only once the write is on disk; a failed write drops it.
async fn write(
    to: Flush<'_>,
    counters: &Arc<Counters>,
    last: &Arc<Mutex<HashMap<String, Row>>>,
    points: &mut [Point],
    buffer: &mut Vec<NewRow>,
) {
    let (st, sealing, clock) = (to.store.clone(), to.sealing.clone(), to.clock.clone());
    let n_counters = counters.clone();
    if buffer.is_empty() {
        if to.seal && sealing.more.load(Ordering::Relaxed) {
            let sealed =
                tokio::task::spawn_blocking(move || sealing.run(&st, &n_counters, || clock()));
            if let Err(e) = sealed.await {
                warn!("history seal: the task ended without an answer: {e}");
            }
        }
        return;
    }
    let rows = std::mem::take(buffer);
    let n = rows.len() as u64;
    let seal = to.seal;
    let r = tokio::task::spawn_blocking(move || {
        let started = std::time::Instant::now();
        let r = st.write(&rows);
        let took = started.elapsed();
        n_counters.pending.fetch_sub(n, Ordering::Relaxed);
        if r.is_ok() {
            n_counters.rows_written.fetch_add(n, Ordering::Relaxed);
            if seal {
                sealing.run(&st, &n_counters, || clock());
            }
        }
        (r, took)
    })
    .await;
    let r = r.map(|(r, took)| {
        counters
            .last_flush_us
            .store(took.as_micros() as u64, Ordering::Relaxed);
        r
    });
    match r {
        Ok(Ok(_)) => {
            let mut last = last.lock().unwrap_or_else(|p| p.into_inner());
            for p in points.iter_mut() {
                if let Some(r) = p.pushed.take() {
                    p.stored = Some(r);
                }
                if let Some(r) = &p.stored {
                    last.insert(p.key.clone(), r.clone());
                }
            }
            return;
        }
        Ok(Err(e)) => {
            counters.write_errors.fetch_add(1, Ordering::Relaxed);
            counters.dropped.fetch_add(n, Ordering::Relaxed);
            warn!("history write: {e}");
            *counters
                .last_error
                .lock()
                .unwrap_or_else(|p| p.into_inner()) = Some(e.to_string());
        }
        Err(e) => {
            // the write panicked before it was counted
            counters.pending.fetch_sub(n, Ordering::Relaxed);
            counters.dropped.fetch_add(n, Ordering::Relaxed);
            warn!("history write: the task ended without an answer: {e}");
        }
    }
    // not on disk: the next sample is judged against what is
    for p in points.iter_mut() {
        p.pushed = None;
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]
mod tests {
    use super::{push, wanted, write, Counters, Flush, Logging, Point, Sealing};
    use crate::store::{encode_row, Store};
    use crate::time::US_PER_DAY;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};
    use wyrm_core::{Quality, Sample, Value};

    /// Task 9 fixes (c), (d): a flush counts its write as soon as it is on
    /// disk, before the seal (`pending` is back to 0 when the seal starts),
    /// and a seal that fails, here one that panics, never turns the written
    /// rows into dropped ones nor skips the last-written values.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_seal_that_panics_leaves_the_write_as_it_was() {
        let dir = std::env::temp_dir().join(format!("wyrm-hist-flush-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Arc::new(Store::open(&dir).unwrap());
        let counters = Arc::new(Counters::default());
        let sealing = Arc::new(Sealing::default());
        let seen = Arc::new(AtomicU64::new(u64::MAX));
        let (c, s) = (counters.clone(), seen.clone());
        // the seal's clock: what `pending` is when the seal starts, then a panic
        let clock: super::Clock = Arc::new(move || {
            s.store(c.pending.load(Ordering::Relaxed), Ordering::Relaxed);
            panic!("the seal fails");
        });
        let series = store
            .series_id("wy/s/downstream/a/p", true)
            .unwrap()
            .unwrap();
        let row = crate::store::Row {
            t: 1_000_000,
            v: Value::Float(1.0),
            q: Quality::Good,
        };
        let mut points = [Point {
            key: "wy/s/downstream/a/p".into(),
            series,
            stored: None,
            pushed: Some(row.clone()),
            seen: None,
        }];
        let mut buffer = vec![(series, row.t, encode_row(&row.v, row.q))];
        counters.pending.store(1, Ordering::Relaxed);
        let last = Arc::new(Mutex::new(HashMap::new()));
        let to = Flush {
            store: &store,
            sealing: &sealing,
            clock: &clock,
            seal: true,
        };
        write(to, &counters, &last, &mut points, &mut buffer).await;
        assert_eq!(seen.load(Ordering::Relaxed), 0, "counted before the seal");
        let n = |a: &AtomicU64| a.load(Ordering::Relaxed);
        assert_eq!(n(&counters.rows_written), 1);
        assert_eq!(n(&counters.dropped), 0);
        assert_eq!(n(&counters.pending), 0);
        assert_eq!(n(&counters.seals), 1, "the seal ran and failed");
        assert_eq!(
            last.lock().unwrap().get("wy/s/downstream/a/p"),
            Some(&row),
            "the last written value"
        );
        assert_eq!(store.read(series, 0, u64::MAX, 10).unwrap().len(), 1);
        assert_eq!(points[0].stored, Some(row), "on disk: stored");
        assert_eq!(points[0].pushed, None);
        drop(store);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// #179: a write that fails leaves the point's stored row as it is on
    /// disk. Before, `push` moved it at once, so after a failed write Point
    /// Change logging skipped the next sample equal to the lost one, and that
    /// value never reached the store.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_failed_write_keeps_the_stored_row_of_the_disk() {
        let dir = std::env::temp_dir().join(format!("wyrm-hist-lost-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Arc::new(Store::open(&dir).unwrap());
        let counters = Arc::new(Counters::default());
        let sealing = Arc::new(Sealing::default());
        let clock: super::Clock = Arc::new(|| 0);
        let key = "wy/s/downstream/a/p";
        let series = store.series_id(key, true).unwrap().unwrap();
        let mut points = [Point {
            key: key.into(),
            series,
            stored: None,
            pushed: None,
            seen: None,
        }];
        let last = Arc::new(Mutex::new(HashMap::new()));
        let to = Flush {
            store: &store,
            sealing: &sealing,
            clock: &clock,
            seal: false,
        };
        let sample = |t: u64, v: f64| Sample {
            v: Value::Float(v),
            q: Quality::Good,
            t,
        };
        let mut buffer = Vec::new();
        // a change that each step records once, the way the group loop does
        let offer = |points: &mut [Point], buffer: &mut Vec<_>, s: Sample| {
            let p = &mut points[0];
            let w = wanted(Logging::PointChange, p, &s);
            if w {
                push(buffer, &counters, p, s.t, s.v, s.q);
            }
            w
        };
        // day 1: 1.0 is written
        let day = 20_000 * US_PER_DAY;
        assert!(offer(&mut points, &mut buffer, sample(day + 1, 1.0)));
        assert!(
            !offer(&mut points, &mut buffer, sample(day + 2, 1.0)),
            "the same value in one flush"
        );
        write(to, &counters, &last, &mut points, &mut buffer).await;
        assert_eq!(counters.rows_written.load(Ordering::Relaxed), 1);
        // day 2: 2.0, and its day file cannot be made
        let next = day + US_PER_DAY;
        assert!(offer(&mut points, &mut buffer, sample(next + 1, 2.0)));
        let (days, away) = (store.dir().join("days"), store.dir().join("days.away"));
        std::fs::rename(&days, &away).unwrap();
        write(to, &counters, &last, &mut points, &mut buffer).await;
        assert_eq!(counters.write_errors.load(Ordering::Relaxed), 1);
        assert_eq!(points[0].stored.as_ref().map(|r| r.t), Some(day + 1));
        // 2.0 again: not on disk, so recorded
        assert!(
            offer(&mut points, &mut buffer, sample(next + 2, 2.0)),
            "the lost value is recorded again"
        );
        std::fs::rename(&away, &days).unwrap();
        write(to, &counters, &last, &mut points, &mut buffer).await;
        let rows = store.read(series, 0, u64::MAX, 10).unwrap();
        let got: Vec<(u64, Value)> = rows.into_iter().map(|r| (r.t, r.v)).collect();
        assert_eq!(
            got,
            [(day + 1, Value::Float(1.0)), (next + 2, Value::Float(2.0))]
        );
        drop(store);
        let _ = std::fs::remove_dir_all(dir);
    }
}
