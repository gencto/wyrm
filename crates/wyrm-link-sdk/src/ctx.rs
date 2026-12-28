//! `LinkCtx`: the driver's only handle to the tree and the bus.

use crate::error::{LinkError, Result};
use crate::keys::{End, Keys, PutKey};
use crate::support::{Metrics, SecretStore};
use crate::tree::{Changed, NodeTree};
use crate::KeyIds;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock, Weak};
use std::time::{Duration, Instant};
use tracing::{debug, info, Instrument};
use wyrm_core::clock::now_us;
use wyrm_core::keyspace::{self, SUFFIX_META, SUFFIX_VAL};
use wyrm_core::meta::ActionMeta;
use wyrm_core::{Attachment, NodeMeta, Quality, Sample, Value};
use zenoh::bytes::ZBytes;
use zenoh::key_expr::KeyExpr;
use zenoh::liveliness::LivelinessToken;
use zenoh::pubsub::Publisher;
use zenoh::qos::{CongestionControl, Priority};
use zenoh::Session;

/// The root attribute that says the responder answers `~act/<a>?check` (spec 05 0.2.33).
pub const CHECK_ATTR: &str = "check";

/// After a parent's `~meta` (its `children`) was put, the next put of that
/// parent waits this many times as long as that put took: the lists of a
/// burst of new children cost at most 1/(1 + `HOLD_FACTOR`) of its time.
const HOLD_FACTOR: u32 = 4;

/// The longest a changed child list waits for its put.
const HOLD_MAX: Duration = Duration::from_millis(500);

/// A put or delete that failed is tried again after this; the pause doubles
/// with each failure in a row, up to [`RETRY_MAX`].
const RETRY: Duration = Duration::from_millis(250);
const RETRY_MAX: Duration = Duration::from_secs(8);

/// Holds kept before the expired ones are dropped ([`Parents::hold_after`]).
const HOLDS_PRUNE: usize = 1024;

/// The longest a `~meta` put or a removal waits for its turn
/// ([`Inner::meta_turn`]); past it the caller gets `timeout`.
///
/// The put itself has no timer of ours: in Zenoh 1.10.1 a put or delete is a
/// synchronous call (`IntoFuture` is `ready(self.wait())`), so it is done
/// before any timer could run. With `CongestionControl::Block` Zenoh bounds
/// it: a transport blocked longer than `wait_before_close` (5 s by default)
/// is closed; an in-process subscriber on Zenoh's default FIFO can still hold
/// it while that FIFO is full (`crate::feed` has the handlers that never
/// wait). What a slow put does is keep the turn; the others wait at most this
/// long.
const TURN_WAIT: Duration = Duration::from_secs(10);

/// A put or removal that held the turn longer than this is logged.
const TURN_SLOW: Duration = Duration::from_secs(1);

/// What waits for [`flush_parents`]: parents whose child list changed and
/// whose `~meta` is not put yet, and removed nodes whose keys are not
/// deleted yet.
///
/// A parent's `~meta` lists every child, so one put per new child makes a
/// burst of n children cost n² (docs/backlog.md §14). The first change of a
/// list is put at once, as it always was; while the hold of that parent that
/// follows lasts, a change is only noted here and one task
/// ([`flush_parents`]) puts it when the hold ends, once, with the list as it
/// is then. A hold is per parent: a burst under one parent never delays the
/// list of another. A set, not a queue: it holds a path once, so it never
/// grows beyond the tree, and nothing is lost when the driver is faster than
/// the puts.
///
/// A parent is noted before its put, also when the put is made at once,
/// and the note goes only when a put that carried that change (or a later
/// one) has succeeded, the node is gone or the link has stopped: a put
/// that failed or was dropped half-way is made again by the task. The
/// deletes of a removal are noted the same way, before the first one, and
/// each note goes when its delete is done.
#[derive(Default)]
struct Parents {
    state: Mutex<ParentsState>,
    /// Wakes [`flush_parents`]: something was noted, or the link has ended.
    wake: tokio::sync::Notify,
    /// Puts of a parent's `~meta` for a changed child list (for tests and
    /// benches: it grows much slower than the children of a burst).
    puts: AtomicU64,
    /// Test hooks ([`Hooks`]).
    #[cfg(feature = "harness")]
    hooks: Mutex<Hooks>,
}

/// Test hooks of the `~meta` puts and the deletes of a link.
#[cfg(feature = "harness")]
#[derive(Default)]
struct Hooks {
    /// The next this many `~meta` puts fail.
    fail_puts: u32,
    /// The next this many removed nodes fail their delete.
    fail_deletes: u32,
    put_gate: Option<MetaGate>,
    delete_gate: Option<MetaGate>,
    /// Instead of [`TURN_WAIT`].
    turn_wait: Option<Duration>,
}

/// Test hook ([`LinkCtx::gate_meta_puts`], [`LinkCtx::gate_deletes`]):
/// every `~meta` put (or delete) of one node stops inside its turn, a put
/// between its read of the tree and the put, until the gate is opened.
#[cfg(feature = "harness")]
#[doc(hidden)]
#[derive(Clone)]
pub struct MetaGate {
    path: Arc<str>,
    /// One permit per put that has stopped at the gate.
    stopped: Arc<tokio::sync::Semaphore>,
    /// Closed = the gate is open.
    open: Arc<tokio::sync::Semaphore>,
}

#[cfg(feature = "harness")]
impl MetaGate {
    fn new(path: &str) -> Self {
        Self {
            path: path.into(),
            stopped: Arc::new(tokio::sync::Semaphore::new(0)),
            open: Arc::new(tokio::sync::Semaphore::new(0)),
        }
    }

    /// Wait until a put of the node has stopped at the gate (each stopped
    /// put is told once).
    pub async fn stopped(&self) {
        if let Ok(p) = self.stopped.acquire().await {
            p.forget();
        }
    }

    /// Open the gate for good: the stopped put and every later one go on.
    pub fn open(&self) {
        self.open.close();
    }

    /// Stop here if `gate` is for `path`, until it is opened.
    async fn pass(gate: Option<MetaGate>, path: &str) {
        if let Some(gate) = gate.filter(|g| &*g.path == path) {
            gate.stopped.add_permits(1);
            // an error = the gate was opened
            if let Ok(p) = gate.open.acquire().await {
                p.forget();
            }
        }
    }
}

#[derive(Default)]
struct ParentsState {
    /// Parent → the number of its last change (`changes`).
    dirty: BTreeMap<String, u64>,
    changes: u64,
    /// Parent → until then a change of its child list is noted, not put.
    /// Kept for parents put lately only ([`HOLDS_PRUNE`]).
    holds: HashMap<String, Instant>,
    /// The size of `holds` at which expired holds are dropped next.
    prune_at: usize,
    /// After a failure: nothing waiting is tried before then.
    retry_until: Option<Instant>,
    /// The pause after the next failure (zero: [`RETRY`]).
    backoff: Duration,
    /// Removed nodes whose `~meta` and `~val` a removal left undeleted
    /// (a failed delete, a dropped call).
    deletes: BTreeSet<String>,
    /// When [`flush_parents`] wakes by itself (`None`: it waits to be
    /// woken). A note due later needs no wake: one task wake per noted child
    /// would cost a burst more than the puts it saves.
    planned: Option<Instant>,
}

impl ParentsState {
    /// The earliest time something waiting is due, if anything waits.
    fn due(&self, now: Instant) -> Option<Instant> {
        let parents = self
            .dirty
            .keys()
            .map(|p| self.holds.get(p).copied().unwrap_or(now))
            .min();
        let deletes = (!self.deletes.is_empty()).then_some(now);
        let first = parents.into_iter().chain(deletes).min()?;
        Some(self.retry_until.map_or(first, |r| first.max(r)))
    }

    /// When a noted change of `parent` is due.
    fn due_of(&self, parent: &str, now: Instant) -> Instant {
        let hold = self.holds.get(parent).copied().unwrap_or(now);
        self.retry_until.map_or(hold, |r| hold.max(r))
    }

    /// The hold of `parent` (or a retry after a failure) lasts at `now`.
    fn held(&self, parent: &str, now: Instant) -> bool {
        self.retry_until.is_some_and(|r| now < r)
            || self.holds.get(parent).is_some_and(|until| now < *until)
    }

    /// Note a change of `parent`'s child list.
    fn note(&mut self, parent: &str) {
        self.changes += 1;
        let change = self.changes;
        match self.dirty.get_mut(parent) {
            Some(c) => *c = change,
            None => {
                self.dirty.insert(parent.to_owned(), change);
            }
        }
    }
}

/// Until disarmed: the put or the deletes of a noted path did not succeed
/// (an error, or its future was dropped). The note stays; the task tries
/// again after the pause of a failure.
struct Unfinished<'a> {
    parents: &'a Parents,
    armed: bool,
}

impl Drop for Unfinished<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.parents.failed();
        }
    }
}

/// Until disarmed: a `~meta` put of `path` did not succeed (no turn in
/// time, an error, or its future was dropped). `path` is noted, as a changed
/// parent is, and the task puts it after the pause of a failure with the
/// tree as it is then: no change of a node's `~meta` is lost because one put
/// of it failed (a driver that declares the same meta again puts nothing).
struct Retry<'a> {
    parents: &'a Parents,
    path: &'a str,
    armed: bool,
}

impl Drop for Retry<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.parents.state().note(self.path);
            self.parents.failed();
        }
    }
}

/// The deletes of a removal: what is not done when it goes (a failed
/// delete, a dropped call) is left to [`flush_parents`], after the pause of a
/// failure. Only what is left is shared: the task never waits for the turn of
/// a removal that is still under way.
struct Deletes<'a> {
    parents: &'a Parents,
    paths: Vec<String>,
    done: usize,
}

impl Drop for Deletes<'_> {
    fn drop(&mut self) {
        let left = self.paths.get(self.done..).unwrap_or_default();
        if !left.is_empty() {
            self.parents.state().deletes.extend(left.iter().cloned());
            self.parents.failed();
        }
    }
}

impl Parents {
    fn state(&self) -> std::sync::MutexGuard<'_, ParentsState> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Hold `parent` after its put, which took `took`.
    fn hold_after(&self, parent: &str, took: Duration) {
        let now = Instant::now();
        let until = now + took.saturating_mul(HOLD_FACTOR).min(HOLD_MAX);
        let mut st = self.state();
        // amortized: after a prune the next one waits until the map doubled
        if st.holds.len() >= st.prune_at.max(HOLDS_PRUNE) {
            st.holds.retain(|_, u| now < *u);
            st.prune_at = st.holds.len().saturating_mul(2);
        }
        match st.holds.get_mut(parent) {
            Some(u) => *u = until,
            None => {
                st.holds.insert(parent.to_owned(), until);
            }
        }
    }

    /// A put or delete failed (or was dropped): try again after a pause that
    /// grows with each failure in a row.
    fn failed(&self) {
        let mut st = self.state();
        let pause = if st.backoff.is_zero() {
            RETRY
        } else {
            st.backoff
        };
        let retry = Instant::now() + pause;
        if st.retry_until.is_none_or(|until| until < retry) {
            st.retry_until = Some(retry);
        }
        st.backoff = pause.saturating_mul(2).min(RETRY_MAX);
        drop(st);
        self.wake.notify_one();
    }

    /// A put or delete succeeded: the next failure pauses [`RETRY`] again.
    fn succeeded(&self) {
        let mut st = self.state();
        st.backoff = Duration::ZERO;
        st.retry_until = None;
    }

    /// The number of the noted change of `path`, if one waits.
    fn noted(&self, path: &str) -> Option<u64> {
        self.state().dirty.get(path).copied()
    }

    /// Drop the note of `path` unless it changed again after `change`.
    fn done(&self, path: &str, change: u64) {
        let mut st = self.state();
        if st.dirty.get(path) == Some(&change) {
            st.dirty.remove(path);
        }
    }
}

pub(crate) struct Inner {
    pub session: Session,
    pub site: String,
    pub link: String,
    /// `wy/<site>/downstream/<link>`
    pub prefix: String,
    pub tree: RwLock<NodeTree>,
    tokens: Mutex<HashMap<String, LivelinessToken>>,
    /// One `~meta` put at a time, each with the tree as it is when its turn
    /// comes: the last put of a node always carries its newest meta, also
    /// when the driver's tasks and [`flush_parents`] put the same node.
    /// Waited for at most [`TURN_WAIT`].
    meta_turn: tokio::sync::Mutex<()>,
    /// Shared by the answers to `~meta` reads (built and sent under it);
    /// a removal takes it alone for a moment before its deletes
    /// ([`LinkCtx::answers_barrier`]): an answer built before a removal is
    /// sent before its deletes, never after them.
    answers: tokio::sync::RwLock<()>,
    /// Removals so far, counted after the nodes left the tree: a `~val` put
    /// that sees it move may have followed the delete of its node's `~val`
    /// ([`LinkCtx::after_val_put`]).
    removals: AtomicU64,
    parents: Arc<Parents>,
    /// The declared keys of busy folders.
    keys: Mutex<Keys>,
    /// [`crate::LinkConfig::own_process`].
    own_process: bool,
    /// That the broker does not hear of every busy point was logged.
    told_cut: AtomicBool,
    #[cfg(feature = "advanced")]
    reliable: Mutex<HashMap<String, Arc<zenoh_ext::AdvancedPublisher<'static>>>>,
    /// Set by `LinkHandle::stop`/drop; every mutation then fails with `closed`.
    closed: AtomicBool,
    pub secrets: SecretStore,
    pub metrics: Metrics,
    pub data_dir: Option<PathBuf>,
    pub grants: Vec<(String, wyrm_core::Perm)>,
    pub driver_timeout: std::time::Duration,
    /// Paths whose `~meta` or `~val` a requester read ([`LinkCtx::reads`]).
    reads: tokio::sync::broadcast::Sender<String>,
    /// The link task's inbox of its own events ([`LinkCtx::post`]), set by
    /// the runtime once the link task exists.
    events: std::sync::OnceLock<tokio::sync::mpsc::Sender<LinkEvent>>,
}

/// An event a link's own tasks post to its link task ([`LinkCtx::post`]),
/// handled by [`crate::Link::on_event`] in order with sets and invokes.
pub type LinkEvent = Box<dyn std::any::Any + Send>;

/// Events waiting for the link task at most; [`LinkCtx::post`] beyond is refused.
pub const EVENT_DEPTH: usize = 64;

/// Why [`LinkCtx::post`] refused an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostErrorKind {
    /// The inbox holds [`EVENT_DEPTH`] events: the link is busy.
    Full,
    /// The link task ended: the link stopped.
    Closed,
    /// The link has no link task yet (during `start`).
    NotStarted,
}

/// An event [`LinkCtx::post`] refused, given back with the reason.
pub struct PostError<E> {
    pub kind: PostErrorKind,
    pub event: E,
}

impl<E> std::fmt::Debug for PostError<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PostError")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

impl<E> std::fmt::Display for PostError<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.kind {
            PostErrorKind::Full => "the link is busy",
            PostErrorKind::Closed => "the link stopped",
            PostErrorKind::NotStarted => "the link has not started yet",
        })
    }
}

impl<E> std::error::Error for PostError<E> {}

/// What the host hands to a new [`LinkCtx`] besides its address.
pub(crate) struct HostState {
    pub secrets: SecretStore,
    pub data_dir: Option<PathBuf>,
    pub grants: Vec<(String, wyrm_core::Perm)>,
    pub driver_timeout: std::time::Duration,
    /// [`crate::LinkConfig::own_process`].
    pub own_process: bool,
}

/// Cheap to clone; all clones share one tree.
#[derive(Clone)]
pub struct LinkCtx(pub(crate) Arc<Inner>);

impl std::fmt::Debug for LinkCtx {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LinkCtx")
            .field("prefix", &self.0.prefix)
            .finish_non_exhaustive()
    }
}

fn encode<T: minicbor::Encode<()>>(v: &T) -> Result<Vec<u8>> {
    wyrm_core::codec::to_vec(v).map_err(|e| LinkError::internal(e.to_string()))
}

impl LinkCtx {
    pub(crate) fn new(
        session: Session,
        site: &str,
        link: &str,
        prefix: String,
        root: NodeMeta,
        host: HostState,
    ) -> Self {
        let parents = Arc::new(Parents::default());
        let keys = Mutex::new(Keys::new(KeyIds::of(&session)));
        let ctx = Self(Arc::new(Inner {
            session,
            site: site.to_owned(),
            link: link.to_owned(),
            prefix,
            tree: RwLock::new(NodeTree::new(root)),
            tokens: Mutex::new(HashMap::new()),
            meta_turn: tokio::sync::Mutex::new(()),
            answers: tokio::sync::RwLock::new(()),
            removals: AtomicU64::new(0),
            parents: parents.clone(),
            keys,
            own_process: host.own_process,
            told_cut: AtomicBool::new(false),
            #[cfg(feature = "advanced")]
            reliable: Mutex::new(HashMap::new()),
            closed: AtomicBool::new(false),
            secrets: host.secrets,
            metrics: Metrics::default(),
            data_dir: host.data_dir,
            grants: host.grants,
            driver_timeout: host.driver_timeout,
            reads: tokio::sync::broadcast::channel(64).0,
            events: std::sync::OnceLock::new(),
        }));
        // in a `link{id}` span of its own, so that the link's log filter takes its lines
        let span = tracing::error_span!("link", id = %link);
        tokio::spawn(flush_parents(Arc::downgrade(&ctx.0), parents).instrument(span));
        ctx
    }

    #[cfg(feature = "harness")]
    fn hooks(&self) -> std::sync::MutexGuard<'_, Hooks> {
        self.0
            .parents
            .hooks
            .lock()
            .unwrap_or_else(|p| p.into_inner())
    }

    /// Test hook: the next `n` puts of a `~meta` fail.
    #[cfg(feature = "harness")]
    #[doc(hidden)]
    pub fn fail_meta_puts(&self, n: u32) {
        self.hooks().fail_puts = n;
    }

    /// Test hook: the deletes of the next `n` removed nodes fail.
    #[cfg(feature = "harness")]
    #[doc(hidden)]
    pub fn fail_deletes(&self, n: u32) {
        self.hooks().fail_deletes = n;
    }

    /// Test hook: every `~meta` put of `path` stops between reading the
    /// tree and the put until the returned gate is opened.
    #[cfg(feature = "harness")]
    #[doc(hidden)]
    pub fn gate_meta_puts(&self, path: &str) -> MetaGate {
        let gate = MetaGate::new(path);
        self.hooks().put_gate = Some(gate.clone());
        gate
    }

    /// Test hook: the deletes of a removed `path` stop before they are made
    /// until the returned gate is opened.
    #[cfg(feature = "harness")]
    #[doc(hidden)]
    pub fn gate_deletes(&self, path: &str) -> MetaGate {
        let gate = MetaGate::new(path);
        self.hooks().delete_gate = Some(gate.clone());
        gate
    }

    /// Test hook: wait at most `d` for the turn of the `~meta` puts.
    #[cfg(feature = "harness")]
    #[doc(hidden)]
    pub fn set_turn_wait(&self, d: Duration) {
        self.hooks().turn_wait = Some(d);
    }

    /// How many times a parent's `~meta` was put because its child list
    /// changed (a child declared or removed).
    #[cfg(feature = "harness")]
    #[doc(hidden)]
    pub fn parent_puts(&self) -> u64 {
        self.0.parents.puts.load(Ordering::Relaxed)
    }

    /// Paths of this link whose `~meta` or `~val` a requester read, as they
    /// come (lossy: a slow receiver gets `Lagged`). For a driver that
    /// publishes something at once when it is looked at.
    pub fn reads(&self) -> tokio::sync::broadcast::Receiver<String> {
        self.0.reads.subscribe()
    }

    /// Tell [`LinkCtx::reads`] receivers, if any, that `path` was read.
    pub(crate) fn note_read(&self, path: &str) {
        if self.0.reads.receiver_count() > 0 {
            let _ = self.0.reads.send(path.to_owned());
        }
    }

    pub fn site(&self) -> &str {
        &self.0.site
    }

    pub fn link(&self) -> &str {
        &self.0.link
    }

    /// Full key of `path` with `suffix` (`"~meta"`, `"~val"`, …). Empty
    /// `suffix` gives the node key itself.
    pub fn key(&self, path: &str, suffix: &str) -> String {
        let mut k = self.0.prefix.clone();
        for part in [path, suffix] {
            if !part.is_empty() {
                k.push('/');
                k.push_str(part);
            }
        }
        k
    }

    /// Mark the link stopped and drop per-node liveliness, even while driver
    /// tasks still hold clones of this context.
    pub(crate) fn close(&self) {
        self.0.closed.store(true, Ordering::Release);
        self.0
            .tokens
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clear();
        #[cfg(feature = "advanced")]
        self.reliable().clear();
        // taken out under the lock, dropped after it
        let keys = self.keys().clear();
        drop(keys);
        // a stopped link puts and deletes nothing more: the flusher ends
        {
            let mut st = self.0.parents.state();
            st.dirty.clear();
            st.deletes.clear();
            st.holds.clear();
        }
        self.0.parents.wake.notify_one();
    }

    /// `true` after the link was stopped; driver tasks should exit.
    pub fn is_closed(&self) -> bool {
        self.0.closed.load(Ordering::Acquire)
    }

    fn ensure_open(&self) -> Result<()> {
        if self.is_closed() {
            Err(LinkError::new(wyrm_core::Status::Closed, "link stopped"))
        } else {
            Ok(())
        }
    }

    pub(crate) fn tree(&self) -> std::sync::RwLockReadGuard<'_, NodeTree> {
        self.0.tree.read().unwrap_or_else(|p| p.into_inner())
    }

    fn tree_mut(&self) -> std::sync::RwLockWriteGuard<'_, NodeTree> {
        self.0.tree.write().unwrap_or_else(|p| p.into_inner())
    }

    /// Snapshot of a node's full `~meta`, if declared.
    pub fn meta(&self, path: &str) -> Option<NodeMeta> {
        self.tree().get(path).map(|n| n.full())
    }

    /// Serve `doc` (CBOR) at `<path>/<suffix>` (`~def`, `~state`); `None` removes it.
    pub fn set_doc(&self, path: &str, suffix: &str, doc: Option<Vec<u8>>) -> Result<()> {
        let suffix = crate::tree::DocSuffix::from_name(suffix).ok_or_else(|| {
            LinkError::invalid_parameter(format!("{suffix} is not a document suffix"))
        })?;
        self.tree_mut().set_doc(path, suffix, doc)
    }

    /// Last value published for `path`.
    pub fn last(&self, path: &str) -> Option<Sample> {
        self.tree().get(path).and_then(|n| n.last.clone())
    }

    /// Declare or replace a node; the parent must already exist. Publishes the
    /// node's `~meta` and, for a new node, the parent's (new `children`): at
    /// once, or, in a burst of new children, a moment later and once for the
    /// children declared meanwhile (`Parents`).
    pub async fn declare_node(&self, path: &str, meta: NodeMeta) -> Result<()> {
        self.ensure_open()?;
        let meta = if path.is_empty() {
            // spec 05 0.2.33: this responder checks `~act/<a>?check` without acting; a client
            // sends `?check` only where the root says so (an older one would run the action)
            meta.attr(CHECK_ATTR, true)
        } else {
            keyspace::validate_path(path)?;
            meta
        };
        let changed = self.tree_mut().declare(path, meta)?;
        #[cfg(feature = "advanced")]
        self.sync_reliable(path).await?;
        self.publish_changed(path, changed).await
    }

    /// Keep the AdvancedPublisher of `path` in line with its `cfg.qos`.
    #[cfg(feature = "advanced")]
    async fn sync_reliable(&self, path: &str) -> Result<()> {
        use zenoh_ext::{AdvancedPublisherBuilderExt, CacheConfig, MissDetectionConfig};
        let want = self
            .tree()
            .get(path)
            .filter(|n| n.is_leaf())
            .map(|n| (qos_level(&n.meta), cfg_uint(&n.meta, "qos_cache")));
        let has = self.reliable().contains_key(path);
        match want {
            Some((q, cache)) if q >= 2 && !has => {
                let p = self
                    .0
                    .session
                    .declare_publisher(self.key(path, SUFFIX_VAL))
                    .priority(Priority::Data)
                    .congestion_control(CongestionControl::Block)
                    .advanced()
                    .cache(CacheConfig::default().max_samples(cache.unwrap_or(100) as usize))
                    .sample_miss_detection(
                        MissDetectionConfig::default()
                            .heartbeat(std::time::Duration::from_millis(500)),
                    )
                    .publisher_detection()
                    .await?;
                self.reliable().insert(path.to_owned(), Arc::new(p));
            }
            Some((q, _)) if q < 2 && has => {
                self.reliable().remove(path);
            }
            None if has => {
                self.reliable().remove(path);
            }
            _ => {}
        }
        Ok(())
    }

    #[cfg(feature = "advanced")]
    fn reliable(
        &self,
    ) -> std::sync::MutexGuard<'_, HashMap<String, Arc<zenoh_ext::AdvancedPublisher<'static>>>>
    {
        self.0.reliable.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Add or replace one action on a node and publish its `~meta`.
    pub async fn declare_action(&self, path: &str, name: &str, action: ActionMeta) -> Result<()> {
        self.ensure_open()?;
        keyspace::validate_segment(name)?;
        let changed = self.tree_mut().declare_action(path, name, action)?;
        self.publish_changed(
            path,
            Changed {
                node: changed,
                parent: None,
            },
        )
        .await
    }

    /// Remove one action of a node (and publish its `~meta`); `false` if it
    /// had no such action.
    pub async fn remove_action(&self, path: &str, name: &str) -> Result<bool> {
        self.ensure_open()?;
        let removed = self.tree_mut().remove_action(path, name)?;
        if removed {
            self.publish_changed(
                path,
                Changed {
                    node: true,
                    parent: None,
                },
            )
            .await?;
        }
        Ok(removed)
    }

    /// Whether `path` is a declared node.
    pub fn has_node(&self, path: &str) -> bool {
        self.tree().get(path).is_some()
    }

    /// Remove a node with its subtree: deletes `~meta`/`~val` of every removed
    /// node, drops their liveliness tokens, republishes the parent's `~meta`.
    ///
    /// The parent's change is noted before the first delete: a delete that
    /// fails, or a call that is dropped half-way, leaves the deletes not made
    /// and the parent's put to the link's task, which makes them after the
    /// pause of a failure (never for a path that was declared again
    /// meanwhile).
    pub async fn remove_node(&self, path: &str) -> Result<()> {
        self.ensure_open()?;
        let parents = &*self.0.parents;
        let mut unfinished = Unfinished {
            parents,
            armed: false,
        };
        let (parent, deleted) = {
            // The removal and its deletes take a turn of the `~meta` puts: a
            // put of a removed node is either out before its delete or finds
            // no node any more, and a node declared again after the removal
            // puts its `~meta` after the delete.
            let turn = self.turn().await?;
            let (removed, parent) = self.tree_mut().remove(path)?;
            // after the nodes left the tree: a `~val` put that sees this did
            // not find its node, or may have followed its delete
            self.0.removals.fetch_add(1, Ordering::SeqCst);
            {
                let mut tokens = self.0.tokens.lock().unwrap_or_else(|p| p.into_inner());
                for p in &removed {
                    tokens.remove(p);
                }
            }
            #[cfg(feature = "advanced")]
            {
                let mut rel = self.reliable();
                for p in &removed {
                    rel.remove(p);
                }
            }
            // taken out under the lock, dropped after it
            let keys = self.keys().removed(&removed);
            drop(keys);
            {
                let mut st = parents.state();
                for p in &removed {
                    st.dirty.remove(p);
                    st.holds.remove(p);
                }
                // the parent's list changed: put below, or by the task if
                // this call does not get there
                st.note(&parent);
            }
            unfinished.armed = true;
            // what is not deleted when this goes (an error, a dropped call)
            // is left to the task
            let mut deletes = Deletes {
                parents,
                paths: removed,
                done: 0,
            };
            self.answers_barrier().await;
            let deleted = self.delete_keys(&mut deletes).await;
            drop(deletes);
            Self::slow_turn(turn, "removal");
            (parent, deleted)
        };
        // also after a failed delete: the parent's list has changed
        let put = self.publish_parent(&parent).await;
        // what is left of the deletes and of the parent's put has its own note
        unfinished.armed = false;
        deleted.and(put)
    }

    /// `delete` the `~meta` and `~val` of every node of `d` not done yet,
    /// each in the lane of its puts (`~meta` DataHigh, `~val` Data), so that
    /// no put sent before it can overtake it.
    ///
    /// Not for a path declared again meanwhile, checked just before its
    /// deletes: its value may be put already (a `~val` put takes no turn),
    /// and its own `~meta` put comes after this turn.
    async fn delete_keys(&self, d: &mut Deletes<'_>) -> Result<()> {
        while let Some(p) = d.paths.get(d.done) {
            #[cfg(feature = "harness")]
            self.delete_hooks(p).await?;
            if self.has_node(p) {
                d.done += 1;
                continue;
            }
            for (suffix, priority) in [
                (SUFFIX_META, Priority::DataHigh),
                (SUFFIX_VAL, Priority::Data),
            ] {
                self.0
                    .session
                    .delete(self.key(p, suffix))
                    .priority(priority)
                    .congestion_control(CongestionControl::Block)
                    .await?;
            }
            d.done += 1;
        }
        Ok(())
    }

    /// The deletes of a removed node left in [`Parents`], made again by
    /// [`flush_parents`]: not if they were made meanwhile, and not for a
    /// node declared again ([`Self::delete_keys`] checks that last).
    async fn redo_deletes(&self, path: &str) -> Result<()> {
        let turn = self.turn().await?;
        self.ensure_open()?;
        if !self.0.parents.state().deletes.remove(path) {
            return Ok(());
        }
        let mut deletes = Deletes {
            parents: &self.0.parents,
            paths: vec![path.to_owned()],
            done: 0,
        };
        self.answers_barrier().await;
        let r = self.delete_keys(&mut deletes).await;
        drop(deletes);
        Self::slow_turn(turn, "delete");
        r
    }

    /// Wait until every `~meta` answer under way is sent ([`Inner::answers`]),
    /// at most [`TURN_WAIT`]. Called after the nodes left the tree and before
    /// their deletes: an answer built from the old tree is out before them,
    /// and one begun later reads the new tree. Only a barrier: holding it over
    /// the deletes would hold every answer behind a delete that an in-process
    /// subscriber's full queue blocks, and that subscriber's reader may wait
    /// for an answer.
    async fn answers_barrier(&self) {
        if self.0.answers.try_write().is_ok() {
            return;
        }
        if tokio::time::timeout(TURN_WAIT, self.0.answers.write())
            .await
            .is_err()
        {
            tracing::warn!("a ~meta answer of this link takes too long: deleting anyway");
        }
    }

    /// The turn of the `~meta` puts ([`Inner::meta_turn`]), waited for at
    /// most [`TURN_WAIT`].
    async fn turn(&self) -> Result<Turn<'_>> {
        // free (the common case): no timer
        let guard = match self.0.meta_turn.try_lock() {
            Ok(g) => g,
            Err(_) => {
                #[cfg(feature = "harness")]
                let wait = self.hooks().turn_wait.unwrap_or(TURN_WAIT);
                #[cfg(not(feature = "harness"))]
                let wait = TURN_WAIT;
                tokio::time::timeout(wait, self.0.meta_turn.lock())
                    .await
                    .map_err(|e| {
                        LinkError::timeout(format!(
                            "another ~meta put or removal of this link takes too long ({e})"
                        ))
                    })?
            }
        };
        Ok(Turn {
            _guard: guard,
            since: Instant::now(),
        })
    }

    /// Held while a `~meta` answer is built and sent ([`Inner::answers`]).
    pub(crate) async fn answering(&self) -> tokio::sync::RwLockReadGuard<'_, ()> {
        self.0.answers.read().await
    }

    /// Log a turn held longer than [`TURN_SLOW`].
    fn slow_turn(turn: Turn<'_>, what: &str) {
        let held = turn.since.elapsed();
        if held > TURN_SLOW {
            tracing::warn!(?held, "a {what} held the turn of the ~meta puts");
        }
    }

    /// Per-node liveliness at `downstream/<link>/<path>` for nodes that come and go
    /// (devices on a bus). `alive = false` drops the token.
    pub async fn set_dynamic(&self, path: &str, alive: bool) -> Result<()> {
        if self.tree().get(path).is_none() {
            return Err(LinkError::not_found(path.to_owned()));
        }
        if alive {
            self.ensure_open()?;
            let has = self
                .0
                .tokens
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .contains_key(path);
            if !has {
                let token = self
                    .0
                    .session
                    .liveliness()
                    .declare_token(self.key(path, ""))
                    .await?;
                let mut tokens = self.0.tokens.lock().unwrap_or_else(|p| p.into_inner());
                // `close` may have run while the token was being declared.
                self.ensure_open()?;
                // And `remove_node`: it takes the node out of the tree before
                // it drops tokens, so a node still there now has its token
                // dropped by a removal that comes later.
                if self.tree().get(path).is_none() {
                    return Err(LinkError::not_found(path.to_owned()));
                }
                tokens.insert(path.to_owned(), token);
            }
        } else {
            self.0
                .tokens
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .remove(path);
        }
        Ok(())
    }

    /// Publish a value: `put ~val {v,q,t}`. `t` is the measurement time in µs.
    pub async fn update(&self, path: &str, v: impl Into<Value>, q: Quality, t: u64) -> Result<()> {
        self.update_sample(path, Sample { v: v.into(), q, t }, None)
            .await
    }

    /// Like [`update`](Self::update) with an extended quality code in the
    /// attachment (`bad/comm_fail`, `uncertain/stale`, …).
    pub async fn update_sample(&self, path: &str, s: Sample, qual: Option<&str>) -> Result<()> {
        self.ensure_open()?;
        let payload = encode(&s)?;
        let removals = self.0.removals.load(Ordering::SeqCst);
        self.tree_mut().set_last(path, s)?;
        #[cfg(feature = "advanced")]
        {
            let rel = self.reliable().get(path).cloned();
            if let Some(p) = rel {
                let mut put = p.put(payload);
                if let Some(qual) = qual {
                    put = put.attachment(qual_attachment(qual)?);
                }
                put.await?;
                Metrics::inc(&self.0.metrics.samples_out);
                self.after_val_put(path, removals).await;
                return Ok(());
            }
        }
        let key = match self.declared_key(path).await {
            Some(k) => k,
            None => KeyExpr::try_from(self.key(path, SUFFIX_VAL))?,
        };
        let mut put = self
            .0
            .session
            .put(key, payload)
            .priority(Priority::Data)
            .congestion_control(CongestionControl::Drop);
        // TODO(zenoh-unstable): Reliability per `cfg.qos` (default BestEffort).
        if let Some(qual) = qual {
            put = put.attachment(qual_attachment(qual)?);
        }
        put.await?;
        Metrics::inc(&self.0.metrics.samples_out);
        self.after_val_put(path, removals).await;
        Ok(())
    }

    fn keys(&self) -> std::sync::MutexGuard<'_, Keys> {
        self.0.keys.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The declared key of `path`'s `~val` when its folder is busy ([`crate::keys`]); this put
    /// may be the one that declares it.
    async fn declared_key(&self, path: &str) -> Option<KeyExpr<'static>> {
        match self.count_put(path, false) {
            PutKey::Declared(k) => return Some(k),
            PutKey::Text => return None,
            PutKey::Tell(keys) => {
                self.tell(path, keys);
                return None;
            }
            PutKey::Declare => {}
        }
        let key = self
            .0
            .session
            .declare_keyexpr(self.key(path, SUFFIX_VAL))
            .await
            .inspect_err(|e| debug!(%path, "the point's key is not declared: {e}"))
            .ok();
        self.keep_key(path, key.clone().map_or(End::None, End::Key));
        key
    }

    fn count_put(&self, path: &str, publisher: bool) -> PutKey {
        let children = |f: &str| self.tree().get(f).map_or(0, |n| n.children.len());
        self.keys()
            .for_put(path, publisher, Instant::now(), children)
    }

    /// `path` is busy and put by text; `keys` are those of its folder, which has none from now
    /// on.
    fn tell(&self, path: &str, keys: Vec<KeyExpr<'static>>) {
        self.keep_key(path, End::Text);
        if !keys.is_empty() {
            info!(%path, "the session has no more numbers for declared keys: put by text");
            // each goes through the router; the put does not wait for up to 2 000
            // and other links have their turn between two
            tokio::spawn(async move {
                for k in keys {
                    drop(k);
                    tokio::time::sleep(std::time::Duration::from_millis(1)).await;
                }
            });
        }
    }

    /// The declaration of `path`'s key ended.
    fn keep_key(&self, path: &str, end: End) {
        // `close` and `remove_node` take the keys after they closed the link or took the node
        // out of the tree: a key kept here while both still stand is seen by them
        let old = {
            let mut keys = self.keys();
            let there = !self.is_closed() && self.has_node(path);
            match (there, end) {
                (true, end) => keys.declared(path, end),
                (false, End::Key(k)) => keys.declared(path, End::None).or(Some(k)),
                (false, _) => keys.declared(path, End::None),
            }
        };
        drop(old);
    }

    /// What `~busy` answers the broker of a link in a process of its own: the points it puts
    /// often, as a sample whose `t` is the number of this state; `None`: nothing changed since
    /// `seen`. A restricted node is not named.
    pub(crate) fn busy_points(&self, seen: u64) -> Option<Sample> {
        let (rev, mut paths) = self.keys().told(seen)?;
        let tree = self.tree();
        paths.retain(|p| !tree.restricted(p));
        drop(tree);
        let (paths, cut) = crate::keys::fitting(paths);
        if cut && !self.0.told_cut.swap(true, Ordering::Relaxed) {
            info!("too many busy points for the broker: it hears of the first folders by name");
        }
        Some(Sample {
            v: Value::Array(paths.into_iter().map(Value::Str).collect()),
            q: Quality::Good,
            t: rev,
        })
    }

    pub(crate) fn own_process(&self) -> bool {
        self.0.own_process
    }

    /// The count that this link takes its declarations from ([`KeyIds::of`] its session).
    #[doc(hidden)]
    pub fn key_ids(&self) -> KeyIds {
        self.keys().ids()
    }

    /// How many points have a declared key ([`crate::keys`]).
    #[cfg(feature = "harness")]
    #[doc(hidden)]
    pub fn declared_keys(&self) -> usize {
        self.keys().len()
    }

    /// After a `~val` put of `path` made when `removals` removals were
    /// counted: if a removal came meanwhile and took the node, the put may
    /// have followed the delete of its `~val`, so it is deleted again.
    ///
    /// The hot path pays two loads of one counter that only removals write;
    /// a `~val` put takes no turn. Left open: a node removed, declared again
    /// and given a value between the check and this delete loses that value
    /// until its next put.
    async fn after_val_put(&self, path: &str, removals: u64) {
        if self.0.removals.load(Ordering::SeqCst) == removals || self.has_node(path) {
            return;
        }
        if let Err(e) = self
            .0
            .session
            .delete(self.key(path, SUFFIX_VAL))
            .priority(Priority::Data)
            .congestion_control(CongestionControl::Block)
            .await
        {
            debug!(%path, "delete of a removed node's ~val after a late put: {e}");
        }
    }

    /// A declared publisher for a high-rate point (skips per-put key resolution).
    pub async fn publisher(&self, path: &str) -> Result<PointPublisher> {
        self.ensure_open()?;
        match self.tree().get(path) {
            Some(n) if n.is_leaf() => {}
            Some(_) => {
                return Err(LinkError::invalid_parameter(format!(
                    "{path} is a container"
                )))
            }
            None => return Err(LinkError::not_found(path.to_owned())),
        }
        #[cfg(feature = "advanced")]
        if let Some(p) = self.reliable().get(path).cloned() {
            return Ok(PointPublisher {
                ctx: self.clone(),
                path: path.to_owned(),
                inner: PubInner::Reliable(p),
            });
        }
        let publisher = self
            .0
            .session
            .declare_publisher(self.key(path, SUFFIX_VAL))
            .priority(Priority::Data)
            .congestion_control(CongestionControl::Drop)
            .await?;
        Ok(PointPublisher {
            ctx: self.clone(),
            path: path.to_owned(),
            inner: PubInner::Plain(publisher),
        })
    }

    /// Republish every last value with quality `q` (e.g. `Bad` +
    /// `bad/comm_fail` when the bus is lost). Values are kept; `t` = now.
    pub async fn mark_all(&self, q: Quality, qual: Option<&str>) -> Result<()> {
        let t = now_us();
        let samples: Vec<(String, Sample)> = self
            .tree()
            .iter()
            .filter_map(|(p, n)| {
                n.last.as_ref().map(|s| {
                    (
                        p.clone(),
                        Sample {
                            v: s.v.clone(),
                            q,
                            t,
                        },
                    )
                })
            })
            .collect();
        for (p, s) in samples {
            self.update_sample(&p, s, qual).await?;
        }
        Ok(())
    }

    /// Re-publish every `~meta` and last `~val` (after a router restart the
    /// memory storage is empty and list subscribers missed nothing they need).
    pub async fn republish(&self) -> Result<()> {
        let (paths, samples): (Vec<String>, Vec<(String, Sample)>) = {
            let tree = self.tree();
            (
                tree.iter().map(|(p, _)| p.clone()).collect(),
                tree.iter()
                    .filter_map(|(p, n)| n.last.clone().map(|s| (p.clone(), s)))
                    .collect(),
            )
        };
        for p in paths {
            self.publish_meta(&p).await?;
        }
        for (p, s) in samples {
            self.update_sample(&p, s, None).await?;
        }
        Ok(())
    }

    /// Raw Zenoh session for reading other branches (gateways, aggregators).
    /// Will become `&WyrmClient` once `wyrm-client` exists.
    pub fn client(&self) -> &Session {
        &self.0.session
    }

    pub fn secrets(&self) -> &SecretStore {
        &self.0.secrets
    }

    /// This link's requester key, when the broker gave it grants (secret
    /// [`crate::REQUESTER_KEY`]). Sign each request's `ptok` with it, with
    /// subject `link:<id>` (for example `wyrm_client::SigningTokens`).
    pub fn requester_key(&self) -> Option<ed25519_dalek::SigningKey> {
        let raw = self.0.secrets.get(crate::REQUESTER_KEY)?;
        let seed: [u8; 32] = raw.expose().try_into().ok()?;
        Some(ed25519_dalek::SigningKey::from_bytes(&seed))
    }

    pub fn metrics(&self) -> &Metrics {
        &self.0.metrics
    }

    /// Private directory owned by this link (state the connector keeps across
    /// restarts), or `None` when the host gives it none (tests, external
    /// links): the driver then keeps its state in memory.
    pub fn data_dir(&self) -> Option<&Path> {
        self.0.data_dir.as_deref()
    }

    /// What the broker granted this link as a requester: `(path, permission)`
    /// with the site already in the path. A request outside these cannot
    /// pass the router ACL, so a runtime may refuse it before it leaves.
    pub fn grants(&self) -> &[(String, wyrm_core::Perm)] {
        &self.0.grants
    }

    /// How long the SDK waits for one `on_set`/`on_invoke` before it answers
    /// the caller `timeout` (`LinkConfig::driver_timeout`, raised to
    /// [`Link::call_timeout`](crate::Link::call_timeout)).
    pub fn driver_timeout(&self) -> std::time::Duration {
        self.0.driver_timeout
    }

    /// Hand `ev` to the link task, which runs [`crate::Link::on_event`] with
    /// it between its sets and invokes (a task of the link asks the link for
    /// a change of its tree: a device that dialled in). Never waits: refused
    /// with the event given back when the inbox is full ([`EVENT_DEPTH`]),
    /// the link stopped or it has no link task yet (during `start`).
    pub fn post<E: std::any::Any + Send>(&self, ev: E) -> std::result::Result<(), PostError<E>> {
        let Some(tx) = self.0.events.get() else {
            return Err(PostError {
                kind: PostErrorKind::NotStarted,
                event: ev,
            });
        };
        // Room first, so that a refused event comes back as it was.
        match tx.try_reserve() {
            Ok(permit) => {
                permit.send(Box::new(ev));
                Ok(())
            }
            Err(tokio::sync::mpsc::error::TrySendError::Full(())) => Err(PostError {
                kind: PostErrorKind::Full,
                event: ev,
            }),
            Err(tokio::sync::mpsc::error::TrySendError::Closed(())) => Err(PostError {
                kind: PostErrorKind::Closed,
                event: ev,
            }),
        }
    }

    /// The runtime's inbox for [`LinkCtx::post`].
    pub(crate) fn set_events(&self, tx: tokio::sync::mpsc::Sender<LinkEvent>) {
        if self.0.events.set(tx).is_err() {
            tracing::debug!("the link's event inbox was set already");
        }
    }

    /// Lay the broker's overlays over the tree (ADR 0016) and publish the
    /// `~meta` of every node they changed (and of its parent).
    ///
    /// Only a stopped link is an error: the tree has the overlays at once,
    /// and a put that fails is noted and made by the link's task (`Retry`).
    /// After the first failure the rest is noted without a put, so a turn
    /// that does not come costs one wait, not one per path.
    pub(crate) async fn apply_overlays(&self, overlays: crate::tree::Overlays) -> Result<()> {
        let paths = self.tree_mut().set_overlays(overlays);
        let mut paths = paths.into_iter();
        for p in paths.by_ref() {
            let put = self.publish_meta(&p).await;
            self.ensure_open()?;
            if let Err(e) = put {
                debug!(path = %p, "overlay ~meta put left to the link's task: {e}");
                break;
            }
        }
        let rest: Vec<String> = paths.collect();
        if !rest.is_empty() {
            let parents = &self.0.parents;
            {
                let mut st = parents.state();
                for p in &rest {
                    st.note(p);
                }
            }
            parents.failed();
        }
        Ok(())
    }

    async fn publish_changed(&self, path: &str, changed: Changed) -> Result<()> {
        if changed.node {
            if let Err(e) = self.publish_meta(path).await {
                // the node's put is noted (`Retry`); so is the parent's
                // changed list, for the same task, without a second wait
                if let Some(parent) = changed.parent {
                    self.0.parents.state().note(&parent);
                }
                return Err(e);
            }
        }
        if let Some(parent) = changed.parent {
            self.publish_parent(&parent).await?;
        }
        Ok(())
    }

    /// `put ~meta` of a parent whose child list changed: now, or, while the
    /// hold of that parent after its last such put lasts (or the pause after
    /// a failure), by [`flush_parents`] when it ends. The change is noted
    /// first and the note goes with the put that carried it.
    async fn publish_parent(&self, parent: &str) -> Result<()> {
        let parents = &*self.0.parents;
        {
            let mut st = parents.state();
            st.note(parent);
            let now = Instant::now();
            if st.held(parent, now) {
                let due = st.due_of(parent, now);
                let wake = st.planned.is_none_or(|p| due < p);
                drop(st);
                if wake {
                    parents.wake.notify_one();
                }
                return Ok(());
            }
        }
        let start = Instant::now();
        // a put that fails or is dropped, also while it waits for its turn,
        // leaves the note and wakes the task (`Retry` in `put_meta`)
        let done = self.put_meta(parent, false).await;
        if done.is_ok() {
            parents.hold_after(parent, start.elapsed());
        }
        done
    }

    /// `put ~meta` with the full meta of `path` (DataHigh + Block).
    pub(crate) async fn publish_meta(&self, path: &str) -> Result<()> {
        self.put_meta(path, false).await
    }

    /// [`publish_meta`](Self::publish_meta); with `noted_only`, nothing when
    /// no change of `path`'s child list waits (another put carried it).
    async fn put_meta(&self, path: &str, noted_only: bool) -> Result<()> {
        let parents = &*self.0.parents;
        // from here on, a put that does not succeed is made again by the task
        let mut retry = Retry {
            parents,
            path,
            armed: true,
        };
        // One put at a time, the tree read inside the turn: a put never
        // carries an older meta than the put before it, and none follows the
        // delete of a removed node (`remove_node` takes the same turn).
        let turn = self.turn().await?;
        // a stopped link puts nothing more (its next start may already declare)
        if let Err(e) = self.ensure_open() {
            retry.armed = false;
            return Err(e);
        }
        let noted = parents.noted(path);
        if noted_only && noted.is_none() {
            retry.armed = false;
            return Ok(());
        }
        // Restricted nodes are never broadcast: `~meta` only on an authorized get.
        let meta = {
            let tree = self.tree();
            (!tree.restricted(path))
                .then(|| tree.full(path, false))
                .flatten()
        };
        if let Some(meta) = meta {
            #[cfg(feature = "harness")]
            self.meta_put_hooks(path).await?;
            // a `NodeMeta` always encodes (`EncodesInto`): no failure that a
            // retry could not mend
            self.0
                .session
                .put(
                    self.key(path, SUFFIX_META),
                    wyrm_core::codec::encode_to_vec(&meta),
                )
                .priority(Priority::DataHigh)
                .congestion_control(CongestionControl::Block)
                .await?;
            if noted.is_some() {
                parents.puts.fetch_add(1, Ordering::Relaxed);
            }
        }
        // put, or nothing to put (restricted, or the node is gone): this
        // change needs no put any more
        if let Some(change) = noted {
            parents.done(path, change);
        }
        retry.armed = false;
        Self::slow_turn(turn, "~meta put");
        Ok(())
    }

    #[cfg(feature = "harness")]
    async fn meta_put_hooks(&self, path: &str) -> Result<()> {
        let (fail, gate) = {
            let mut h = self.hooks();
            let fail = h.fail_puts > 0;
            h.fail_puts = h.fail_puts.saturating_sub(1);
            (fail, h.put_gate.clone())
        };
        MetaGate::pass(gate, path).await;
        if fail {
            return Err(LinkError::internal("test: this ~meta put fails"));
        }
        Ok(())
    }

    #[cfg(feature = "harness")]
    async fn delete_hooks(&self, path: &str) -> Result<()> {
        let (fail, gate) = {
            let mut h = self.hooks();
            let fail = h.fail_deletes > 0;
            h.fail_deletes = h.fail_deletes.saturating_sub(1);
            (fail, h.delete_gate.clone())
        };
        MetaGate::pass(gate, path).await;
        if fail {
            return Err(LinkError::internal("test: this delete fails"));
        }
        Ok(())
    }
}

/// The turn of the `~meta` puts, and since when it is held.
struct Turn<'a> {
    _guard: tokio::sync::MutexGuard<'a, ()>,
    since: Instant,
}

/// The one task that makes what waits in [`Parents`]: the deletes of
/// removed nodes, and the `~meta` puts of the parents whose hold has ended.
/// It ends with the link (`close`, or its last context dropped).
async fn flush_parents(inner: Weak<Inner>, parents: Arc<Parents>) {
    // the first failure in a row is a warning, the next ones are not
    let mut warned = false;
    loop {
        match inner.upgrade() {
            Some(i) if !i.closed.load(Ordering::Acquire) => {}
            _ => return,
        }
        let now = Instant::now();
        let due = {
            let mut st = parents.state();
            let due = st.due(now);
            st.planned = due.filter(|at| *at > now);
            due
        };
        match due {
            None => {
                parents.wake.notified().await;
                continue;
            }
            Some(at) if at > now => {
                tokio::select! {
                    () = tokio::time::sleep_until(at.into()) => {}
                    () = parents.wake.notified() => {}
                }
                continue;
            }
            Some(_) => {}
        }
        let Some(ctx) = inner.upgrade().map(LinkCtx) else {
            return;
        };
        let (deletes, batch): (Vec<String>, Vec<String>) = {
            let mut st = parents.state();
            let now = Instant::now();
            let batch: Vec<String> = st
                .dirty
                .keys()
                .filter(|p| st.holds.get(*p).is_none_or(|until| *until <= now))
                .cloned()
                .collect();
            // children declared while this batch is put wait for the next one
            for p in &batch {
                st.holds.insert(p.clone(), now + HOLD_MAX);
            }
            (st.deletes.iter().cloned().collect(), batch)
        };
        let mut failed: Option<LinkError> = None;
        for path in &deletes {
            if ctx.is_closed() {
                return;
            }
            // a failure has paused the retries itself (`Deletes`)
            if let Err(e) = ctx.redo_deletes(path).await {
                failed.get_or_insert(e);
            }
        }
        for parent in &batch {
            if ctx.is_closed() {
                return;
            }
            let start = Instant::now();
            // the note stays when the put fails
            match ctx.put_meta(parent, true).await {
                Ok(()) => parents.hold_after(parent, start.elapsed()),
                Err(e) => {
                    failed.get_or_insert(e);
                }
            }
        }
        match failed {
            Some(e) => {
                if warned {
                    tracing::debug!("a ~meta put or delete failed again: {e}");
                } else {
                    tracing::warn!("a ~meta put or delete failed, tried again later: {e}");
                    warned = true;
                }
            }
            None => {
                warned = false;
                parents.succeeded();
            }
        }
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        // the flusher holds no context: wake it so that it ends
        self.parents.wake.notify_one();
    }
}

fn qual_attachment(qual: &str) -> Result<ZBytes> {
    Ok(ZBytes::from(encode(&Attachment {
        qual: Some(qual.to_owned()),
        ..Default::default()
    })?))
}

/// Publisher bound to one point's `~val`.
pub struct PointPublisher {
    ctx: LinkCtx,
    path: String,
    inner: PubInner,
}

enum PubInner {
    Plain(Publisher<'static>),
    #[cfg(feature = "advanced")]
    Reliable(Arc<zenoh_ext::AdvancedPublisher<'static>>),
}

impl PointPublisher {
    /// Whether any subscriber matches this point's `~val` (a `~val` storage
    /// counts). Advanced publishers always report `true`.
    pub async fn has_subscribers(&self) -> bool {
        match &self.inner {
            PubInner::Plain(p) => p
                .matching_status()
                .await
                .map(|s| s.matching())
                .unwrap_or(true),
            #[cfg(feature = "advanced")]
            PubInner::Reliable(_) => true,
        }
    }

    pub async fn put(&self, v: impl Into<Value>, q: Quality, t: u64) -> Result<()> {
        self.ctx.ensure_open()?;
        let s = Sample { v: v.into(), q, t };
        let payload = encode(&s)?;
        let removals = self.ctx.0.removals.load(Ordering::SeqCst);
        self.ctx.tree_mut().set_last(&self.path, s)?;
        match &self.inner {
            PubInner::Plain(p) => {
                // the broker is to hear of it; the publisher puts by its own key
                if self.ctx.own_process() {
                    if let PutKey::Tell(keys) = self.ctx.count_put(&self.path, true) {
                        self.ctx.tell(&self.path, keys);
                    }
                }
                p.put(payload).await?;
            }
            #[cfg(feature = "advanced")]
            PubInner::Reliable(p) => p.put(payload).await?,
        }
        Metrics::inc(&self.ctx.0.metrics.samples_out);
        self.ctx.after_val_put(&self.path, removals).await;
        Ok(())
    }
}

/// `cfg.qos` (DSA QoS 0..=3); absent = 0.
pub fn qos_level(meta: &NodeMeta) -> u64 {
    cfg_uint(meta, "qos").unwrap_or(0)
}

/// A whole number of `cfg` (`Value::to_int`): `qos: 1.5` is no QoS level
/// (absent, 0), not a truncated 1.
fn cfg_uint(meta: &NodeMeta, key: &str) -> Option<u64> {
    meta.cfg_value(key)?.to_int().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `cfg.qos` is a whole level: `1.5` was read as 1 (an advanced
    /// publisher); now it is no level, so the plain default 0 holds.
    #[test]
    fn qos_level_is_whole() {
        let qos = |v: Value| qos_level(&NodeMeta::number().cfg("qos", v));
        assert_eq!(qos(Value::UInt(2)), 2);
        assert_eq!(qos(Value::Float(2.0)), 2);
        assert_eq!(qos(Value::Float(1.5)), 0);
        assert_eq!(qos(Value::Float(2.9)), 0);
        assert_eq!(qos(Value::Float(f64::INFINITY)), 0);
        assert_eq!(qos_level(&NodeMeta::number()), 0);
    }
}
