//! Responder: one queryable on `wy/<site>/downstream/<link>/**`, routed by suffix.
//!
//! * `~meta` is answered from the shared tree on the query task — it never
//!   waits for the driver.
//! * `~set` / `~act/<a>` are authorized and validated here, then sent to the
//!   driver task (`&mut self`, one call at a time) on a bounded queue.
//! * `~val` is answered from the last value put, with `answer_val` (the default,
//!   ADR 0054: the broker keeps no storage of a link's values).
//!
//! Every `~meta`, `~set` and `~act` reply carries `attachment.status`; errors
//! are normal replies with `status ≥ 0x20`, never `reply_err`.

use crate::auth::{Caller, Denied, Verifier};
use crate::ctx::LinkCtx;
use crate::error::{LinkError, Result};
use crate::link::{kind, Conf, Fut, Kind, Link, ReplySink, Running, SinkItem};
use crate::support::{Metrics, SecretStore};
use ed25519_dalek::VerifyingKey;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::atomic::{self, AtomicU32};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tracing::Instrument;
use tracing::{debug, info, warn};
use wyrm_core::audit::LinkOp;
use wyrm_core::clock::now_s;
use wyrm_core::codec::{from_slice, to_vec};
use wyrm_core::keyspace::{self, SUFFIX_BUSY, SUFFIX_META, SUFFIX_SET, SUFFIX_VAL};
use wyrm_core::meta::{is_code, ActionResult, ParamMeta, Profile, TypeCode, Writable};
use wyrm_core::profile::{self, ProfileDef};
use wyrm_core::{Attachment, NodeMeta, Perm, SetRequest, Status, StatusGroup, Value};
use zenoh::key_expr::{keyexpr, OwnedKeyExpr};
use zenoh::liveliness::LivelinessToken;
use zenoh::query::{Query, Queryable};
use zenoh::Session;

const QUEUE_DEPTH: usize = 256;
/// Queries waiting for the link's queryable task. Zenoh runs the queryable's handler on the
/// requester's thread for an in-process `get` (an embedded link, the broker itself): a handler
/// that blocks there blocks a runtime worker, and enough of them deadlock the process (900
/// lists of the DQL link at once did). So the handler never blocks: past this depth a query is
/// dropped, which ends it at once with no reply, and the requester can try again.
const QUERY_DEPTH: usize = 4096;
const STOP_TIMEOUT: Duration = Duration::from_secs(10);
/// How long `stop` waits for the answers of the requests the driver has finished.
const ANSWER_WAIT: Duration = Duration::from_secs(2);
const LIST_LIMIT_MAX: usize = 1000;

/// Host-side settings of one link instance.
#[derive(Debug, Clone)]
pub struct LinkConfig {
    pub site: String,
    /// Link id = last key segment = certificate CN.
    pub link: String,
    /// Admin `ptok` keys: the active one and optionally the previous one.
    /// Empty → every `set`/`invoke` is denied.
    pub admin_keys: Vec<VerifyingKey>,
    /// More trusted keys, each capped at a permission (the flow engine and
    /// agent keys at `write`): a stolen one cannot mint `config`.
    pub limited_keys: Vec<crate::auth::LimitedKey>,
    /// Bound on each driver call (overridden by `actions.*.timeout_ms`).
    /// Keep below the requester's 10 s `get` timeout.
    pub driver_timeout: Duration,
    /// Answer `get ~val` from the last value put (on by default, ADR 0054): the broker keeps
    /// no storage of a link's values. Off for a host whose values a storage holds (the
    /// admin's `sys`) and in the test harness, whose tests bring their own stand-in storage.
    pub answer_val: bool,
    /// The link runs in a process of its own (default: no), so the router of its session is
    /// not its broker's: it answers the broker's question for the points it puts often
    /// (`~busy`), whose keys the broker then declares.
    pub own_process: bool,
    pub secrets: SecretStore,
    /// Key prefix override (`wy/<site>/sys` for the admin). Default:
    /// `wy/<site>/downstream/<link>`.
    pub root: Option<String>,
    /// Actions that skip the `ptok` check because the driver authenticates
    /// the caller itself (the admin's `hello` checks a link token). Host
    /// config only: a driver cannot open an action through its declarations.
    pub open_actions: Vec<String>,
    /// Liveliness key of the broker (`wy/<site>/sys/broker`): when it comes
    /// back (router restart), re-publish all `~meta` and last values.
    pub republish_on: Option<String>,
    /// Follow the broker's attributes for this link's nodes at
    /// `wy/<site>/sys/overlays/<link>/~val` (ADR 0016). On by default.
    pub overlays: bool,
    /// `set`/`invoke` per caller: `(requests per second, burst)`; `None` = off.
    pub rate_limit: Option<(f64, f64)>,
    /// Put an audit record for every `set`/`invoke` on `wy/<site>/sys/audit/<link>`.
    pub audit: bool,
    /// Reads (`~meta`, documents, `~val`, wildcard fan-in) for the whole
    /// link: `(per second, burst)`; `None` = off. Reads carry no verified
    /// identity, so the budget protects the link's CPU, not fairness.
    pub read_rate_limit: Option<(f64, f64)>,
    /// The seed of the read shards; `None` = random, as every link outside
    /// the [`TestHarness`](crate::TestHarness) has it.
    pub(crate) shard_seed: Option<[u8; 16]>,
    /// Private directory owned by the link (created by the host, mode 0700),
    /// see [`LinkCtx::data_dir`](crate::LinkCtx::data_dir). `None` = no
    /// persistent state.
    pub data_dir: Option<std::path::PathBuf>,
    /// What the broker granted this link as a requester (ADR 0013, 0023):
    /// `(path with the site expanded, permission)`. Empty = none.
    pub grants: Vec<(String, wyrm_core::Perm)>,
}

/// Most replies to one wildcard `get` or `view=keys`.
pub const MAX_READ_ITEMS: usize = 10_000;
const READS: &str = "reads";
/// Reads are first charged to one of these shards by the target path, so a
/// flood on one key fills its own shard before it can drain the link-wide
/// budget; hashing keeps the table bounded however large the tree is.
const READ_SHARDS: u64 = 1024;
/// Per-shard budget as a fraction of the link-wide one.
const SHARD_SHARE: f64 = 0.05;
/// `~val` reads have a budget of their own, this many times the link's read
/// rate and burst (`LinkConfig::read_rate_limit`): a historian's group of
/// watches reads thousands of values at once, and those reads must not use
/// up the budget of `~meta` and list reads.
const VAL_READ_SHARE: f64 = 4.0;

impl LinkConfig {
    pub fn new(site: impl Into<String>, link: impl Into<String>) -> Self {
        Self {
            site: site.into(),
            link: link.into(),
            admin_keys: Vec::new(),
            limited_keys: Vec::new(),
            driver_timeout: Duration::from_secs(5),
            answer_val: true,
            own_process: false,
            secrets: SecretStore::default(),
            root: None,
            open_actions: Vec::new(),
            republish_on: None,
            overlays: true,
            rate_limit: Some((50.0, 100.0)),
            audit: true,
            read_rate_limit: Some((5000.0, 10_000.0)),
            shard_seed: None,
            data_dir: None,
            grants: Vec::new(),
        }
    }
}

/// The `set` and plain `invoke` requests whose answer has not left yet. Each is answered by
/// a task of its own, after the driver: [`LinkHandle::stop`] waits for them, so a host that
/// closes the session next (a router rebuild) does not cut an answer off.
#[derive(Default)]
struct InFlight {
    n: atomic::AtomicUsize,
    idle: tokio::sync::Notify,
}

impl InFlight {
    fn enter(self: &Arc<Self>) -> Answering {
        self.n.fetch_add(1, atomic::Ordering::SeqCst);
        Answering {
            of: self.clone(),
            counted: atomic::AtomicBool::new(true),
        }
    }

    /// Returns when no request waits for its answer.
    async fn idle(&self) {
        loop {
            // registered before the count is read: a request that ends in between wakes it
            let idle = self.idle.notified();
            tokio::pin!(idle);
            idle.as_mut().enable();
            if self.n.load(atomic::Ordering::SeqCst) == 0 {
                return;
            }
            idle.await;
        }
    }
}

/// One request of [`InFlight`], until it is dropped (its answer was sent) or released.
struct Answering {
    of: Arc<InFlight>,
    counted: atomic::AtomicBool,
}

impl Answering {
    /// A stream is not waited for: it ends when its requester or its driver ends it.
    fn release(&self) {
        if self.counted.swap(false, atomic::Ordering::SeqCst)
            && self.of.n.fetch_sub(1, atomic::Ordering::SeqCst) == 1
        {
            self.of.idle.notify_waiters();
        }
    }
}

impl Drop for Answering {
    fn drop(&mut self) {
        self.release();
    }
}

enum Cmd {
    Set {
        path: String,
        value: Value,
        caller: Caller,
        timeout: Duration,
        tx: oneshot::Sender<Result<()>>,
    },
    Invoke {
        path: String,
        action: String,
        args: Value,
        caller: Caller,
        timeout: Duration,
        sink: ReplySink,
    },
    /// `~act/<a>?check`: the driver's own check, nothing done.
    Check {
        path: String,
        action: String,
        args: Value,
        caller: Caller,
        timeout: Duration,
        tx: oneshot::Sender<Result<()>>,
    },
    Reconfigure {
        cfg: Conf,
        tx: oneshot::Sender<Result<()>>,
    },
    Stop {
        tx: oneshot::Sender<()>,
    },
}

/// A running link. Dropping it aborts the tasks; prefer [`stop`](Self::stop).
pub struct LinkHandle<L: Link> {
    h: Handle,
    link: PhantomData<fn() -> L>,
}

impl<L: Link> LinkHandle<L> {
    pub fn ctx(&self) -> &LinkCtx {
        self.h.ctx()
    }

    /// Replace the keys this link trusts (process links: after a new
    /// `hello`, e.g. when the broker comes back with another trust list).
    pub fn set_trust(&self, admin_keys: Vec<VerifyingKey>, limited: Vec<crate::auth::LimitedKey>) {
        self.h.set_trust(admin_keys, limited);
    }

    /// Trust no key until the next [`set_trust`](Self::set_trust): a request with a token is
    /// refused `busy` meanwhile, whatever the token (a process link while its broker is away
    /// and until the `hello` after it). Requests without a token are served as ever.
    pub fn withhold_trust(&self) {
        self.h.withhold_trust();
    }

    pub async fn reconfigure(&self, cfg: L::Config) -> Result<()> {
        self.h.reconfigure(Box::new(cfg)).await
    }

    /// Stop taking requests, run `Link::stop` (≤ 10 s), drop liveliness. When it returns,
    /// the queryable is undeclared and the driver value is dropped (whatever it owned is
    /// released): a link started again at once on the same key is the only one that answers.
    /// The requests the driver has finished are answered by then (streams apart), so the
    /// session may be closed next.
    pub async fn stop(self) {
        let stopped: Fut<'static, ()> = Box::pin(self.h.stop());
        stopped.await;
    }
}

/// A running link of any type: what a [`LinkHandle`] holds. Dropping it
/// aborts the tasks.
pub(crate) struct Handle {
    ctx: LinkCtx,
    verifier: Arc<Verifier>,
    cmd: mpsc::Sender<Cmd>,
    in_flight: Arc<InFlight>,
    query_task: JoinHandle<()>,
    actor: JoinHandle<()>,
    watcher: Option<JoinHandle<()>>,
    token: Option<LivelinessToken>,
}

impl Handle {
    pub(crate) fn ctx(&self) -> &LinkCtx {
        &self.ctx
    }

    /// [`LinkHandle::set_trust`].
    pub(crate) fn set_trust(
        &self,
        admin_keys: Vec<VerifyingKey>,
        limited: Vec<crate::auth::LimitedKey>,
    ) {
        self.verifier.set_trust(admin_keys, limited);
    }

    /// [`LinkHandle::withhold_trust`].
    pub(crate) fn withhold_trust(&self) {
        self.verifier.withhold();
    }

    async fn reconfigure(&self, cfg: Conf) -> Result<()> {
        let (tx, rx) = oneshot::channel();
        self.cmd
            .send(Cmd::Reconfigure { cfg, tx })
            .await
            .map_err(|_| LinkError::new(Status::Closed, "link stopped"))?;
        rx.await
            .map_err(|_| LinkError::new(Status::Closed, "link stopped"))?
    }

    /// [`LinkHandle::stop`].
    pub(crate) async fn stop(mut self) {
        self.query_task.abort();
        self.ctx.close();
        // An abort only asks: the task is dropped when a worker gets to it, and one in
        // the middle of a poll runs on to its next wait. Until then its queryable is
        // declared: a request sent after `stop` returned would reach it beside the new
        // link's, be held (its copy in the old queue) or be refused with `driver stopped`.
        // So wait for the task's end (at most the rest of one poll).
        if tokio::time::timeout(STOP_TIMEOUT, &mut self.query_task)
            .await
            .is_err()
        {
            warn!("the link's query task did not end");
        }
        let (tx, rx) = oneshot::channel();
        if self.cmd.send(Cmd::Stop { tx }).await.is_ok() {
            let _ = rx.await;
        }
        // The driver is gone: every request it took has its result (or none), and the task
        // of each sends the answer. They run beside the driver's, so one may not have got
        // to it yet (a worker held by the driver's next request kept it waiting).
        if tokio::time::timeout(ANSWER_WAIT, self.in_flight.idle())
            .await
            .is_err()
        {
            warn!("the link stopped with requests not answered");
        }
        self.token.take();
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.ctx.close();
        self.query_task.abort();
        self.actor.abort();
        if let Some(w) = &self.watcher {
            w.abort();
        }
    }
}

/// Start a link on `session`: tree + queryable, then `L::start`, then the
/// driver task and the liveliness token `wy/<site>/downstream/<link>`.
pub async fn spawn<L: Link>(
    session: Session,
    cfg: LinkConfig,
    link_cfg: L::Config,
) -> Result<LinkHandle<L>> {
    let started: Fut<'static, Result<Handle>> =
        Box::pin(spawn_kind(session, cfg, kind::<L>(), Box::new(link_cfg)));
    Ok(LinkHandle {
        h: started.await?,
        link: PhantomData,
    })
}

/// [`spawn`] of a link type behind its [`Kind`], with the config of that
/// type: the one copy of the runtime's start.
pub(crate) async fn spawn_kind(
    session: Session,
    mut cfg: LinkConfig,
    kind: &'static dyn Kind,
    link_cfg: Conf,
) -> Result<Handle> {
    if let Some(floor) = kind.call_timeout(&*link_cfg) {
        cfg.driver_timeout = cfg.driver_timeout.max(floor);
    }
    keyspace::validate_segment(&cfg.site)?;
    keyspace::validate_segment(&cfg.link)?;
    // Every task of the link runs in this span: its log lines carry the link
    // id, and the broker can set this link's level alone (wyrm-admin `logs`).
    // Error level: the span exists whatever the log level, so a link level
    // set later still finds it.
    let span = tracing::error_span!("link", id = %cfg.link);
    let root = NodeMeta {
        is: Some(Profile::Code(is_code::LINK)),
        ..Default::default()
    }
    .attr("driver", kind.name())
    .attr("version", kind.version())
    .attr(crate::ctx::CHECK_ATTR, true);
    let prefix = match &cfg.root {
        Some(r) => r.clone(),
        None => format!("{}/{}/downstream/{}", keyspace::ROOT, cfg.site, cfg.link),
    };
    let ctx = LinkCtx::new(
        session.clone(),
        &cfg.site,
        &cfg.link,
        prefix,
        root,
        crate::ctx::HostState {
            secrets: cfg.secrets,
            data_dir: cfg.data_dir,
            grants: cfg.grants,
            driver_timeout: cfg.driver_timeout,
            own_process: cfg.own_process,
        },
    );
    let (qtx, qrx) = mpsc::channel::<Query>(QUERY_DEPTH);
    crate::KeyIds::of(&session).take();
    let queryable = session
        .declare_queryable(format!("{}/**", ctx.0.prefix))
        .callback(move |q| {
            if let Err(mpsc::error::TrySendError::Full(q)) = qtx.try_send(q) {
                debug!(key = %q.key_expr(), "the link's query queue is full: query dropped");
            }
        })
        .await?;
    ctx.publish_meta("").await?;

    let (tx, rx) = mpsc::channel(QUEUE_DEPTH);
    let verifier =
        Arc::new(Verifier::new(cfg.admin_keys, cfg.site.clone()).with_limited(cfg.limited_keys));
    let shared = Arc::new(Shared {
        ctx: ctx.clone(),
        verifier: verifier.clone(),
        cmd: tx.clone(),
        driver_timeout: cfg.driver_timeout,
        answer_val: cfg.answer_val,
        open_actions: cfg.open_actions,
        limiter: cfg
            .rate_limit
            .map(|(r, b)| crate::guard::RateLimiter::new(r, b)),
        anon_limiter: cfg
            .rate_limit
            .map(|(r, b)| crate::guard::RateLimiter::new(r, b)),
        profiles: Default::default(),
        read_limiter: cfg
            .read_rate_limit
            .map(|(r, b)| crate::guard::RateLimiter::new(r, b)),
        val_limiter: cfg
            .read_rate_limit
            .map(|(r, b)| crate::guard::RateLimiter::new(r * VAL_READ_SHARE, b * VAL_READ_SHARE)),
        shard_limiter: cfg.read_rate_limit.map(|(r, b)| {
            crate::guard::RateLimiter::new(r * SHARD_SHARE, (b * SHARD_SHARE).max(2.0))
        }),
        shard_seed: match cfg.shard_seed {
            Some(seed) => seed,
            None => wyrm_core::rand::bytes()
                .map_err(|e| LinkError::internal(format!("read limiter: {e}")))?,
        },
        audit_key: cfg
            .audit
            .then(|| format!("{}/{}/sys/audit/{}", keyspace::ROOT, cfg.site, cfg.link)),
        audit_suppressed: Default::default(),
        next_rid: AtomicU32::new(1),
        in_flight: Default::default(),
        fan_in_meta: OwnedKeyExpr::try_from(format!("{}/**/{SUFFIX_META}", ctx.0.prefix)).ok(),
        fan_in_val: OwnedKeyExpr::try_from(format!("{}/**/{SUFFIX_VAL}", ctx.0.prefix)).ok(),
    });
    let in_flight = shared.in_flight.clone();
    let profiles = shared.profiles.clone();
    let (psession, psite) = (session.clone(), cfg.site.clone());
    // Declared here, before the link starts: a broker's put made once the
    // link is up is never missed, even where no storage answers the read
    // that follows (the follower's task may run later).
    let overlays = if cfg.overlays {
        let key = format!(
            "{}/{}/sys/overlays/{}/~val",
            keyspace::ROOT,
            cfg.site,
            cfg.link
        );
        overlay_subscriber(&session, &key)
            .await
            .map(|sub| (ctx.clone(), key, sub))
    } else {
        None
    };
    // One task: aborting it stops the queryable and the followers.
    let query_task = tokio::spawn(
        async move {
            tokio::join!(
                serve(shared, queryable, qrx),
                follow_profiles(psession, psite, profiles),
                async move {
                    if let Some((ctx, key, sub)) = overlays {
                        follow_overlays(ctx, key, sub).await;
                    }
                }
            );
        }
        .instrument(span.clone()),
    );
    let link = match guarded(kind.start(link_cfg, ctx.clone()))
        .instrument(span.clone())
        .await
    {
        Ok(Ok(l)) => l,
        Ok(Err(e)) => {
            query_task.abort();
            return Err(e);
        }
        Err(()) => {
            query_task.abort();
            ctx.close();
            tracing::error!(link = %ctx.link(), "driver panicked in start");
            return Err(LinkError::internal("driver panicked in start"));
        }
    };
    let (etx, erx) = mpsc::channel(crate::ctx::EVENT_DEPTH);
    ctx.set_events(etx);
    let actor = tokio::spawn(run_driver(ctx.clone(), link, rx, erx).instrument(span.clone()));
    let token = session
        .liveliness()
        .declare_token(ctx.0.prefix.clone())
        .await?;
    let watcher = cfg
        .republish_on
        .map(|key| tokio::spawn(republish_on(ctx.clone(), key).instrument(span)));
    Ok(Handle {
        ctx,
        verifier,
        cmd: tx,
        in_flight,
        query_task,
        actor,
        watcher,
        token: Some(token),
    })
}

/// The subscriber of [`follow_overlays`]. Each sample is the whole state, so
/// the newest wins and the handler never waits (`crate::feed`).
type OverlaySub =
    zenoh::pubsub::Subscriber<zenoh::handlers::RingChannelHandler<zenoh::sample::Sample>>;

/// The subscriber on the overlays' `key`; `None` (told) when it cannot be
/// declared: the link runs without the broker's attributes.
async fn overlay_subscriber(session: &Session, key: &str) -> Option<OverlaySub> {
    match session
        .declare_subscriber(key)
        .with(zenoh::handlers::RingChannel::new(1))
        .await
    {
        Ok(s) => Some(s),
        Err(e) => {
            debug!("cannot follow {key}: {e}");
            None
        }
    }
}

/// The broker's attributes for this link's nodes (ADR 0016): a sample of
/// `{<path>: {<name>: value}}` on `key`, the last one first (storage), then
/// every change. An unreadable sample is ignored. `sub` is declared before
/// the get, so no update is lost between the two.
async fn follow_overlays(ctx: LinkCtx, key: String, sub: OverlaySub) {
    let session = ctx.client().clone();
    let apply = |payload: Vec<u8>| {
        let ctx = ctx.clone();
        async move {
            let Some(o) = decode_overlays(&payload) else {
                debug!("overlay sample unreadable: ignored");
                return true;
            };
            // only a stopped link ends the follower: a failed put is made later
            if let Err(e) = ctx.apply_overlays(o).await {
                debug!("overlays not applied: {e}");
            }
            !ctx.is_closed()
        }
    };
    if let Ok(replies) = session
        .get(&key)
        .consolidation(zenoh::query::ConsolidationMode::Latest)
        .timeout(Duration::from_secs(3))
        .await
    {
        while let Ok(r) = replies.recv_async().await {
            if let Ok(s) = r.result() {
                if !apply(s.payload().to_bytes().to_vec()).await {
                    return; // link stopped
                }
            }
        }
    }
    while let Ok(s) = sub.recv_async().await {
        let payload = match s.kind() {
            zenoh::sample::SampleKind::Put => s.payload().to_bytes().to_vec(),
            // deleted: no overlays
            zenoh::sample::SampleKind::Delete => Vec::new(),
        };
        let ok = if payload.is_empty() {
            if let Err(e) = ctx.apply_overlays(Default::default()).await {
                debug!("overlays not cleared: {e}");
            }
            !ctx.is_closed()
        } else {
            apply(payload).await
        };
        if !ok {
            return;
        }
    }
}

/// A `~val` sample whose value is `{<path>: {<name>: value}}`.
fn decode_overlays(payload: &[u8]) -> Option<crate::tree::Overlays> {
    let sample: wyrm_core::Sample = wyrm_core::codec::from_slice(payload).ok()?;
    let Value::Map(paths) = sample.v else {
        return None;
    };
    Some(
        paths
            .into_iter()
            .filter_map(|(path, attrs)| match attrs {
                Value::Map(a) => Some((path, a)),
                _ => None,
            })
            .collect(),
    )
}

/// Re-publish whenever the broker's liveliness token re-appears.
async fn republish_on(ctx: LinkCtx, key: String) {
    // the newest presence of one token wins; the handler never waits (`crate::feed`)
    let sub = match ctx
        .client()
        .liveliness()
        .declare_subscriber(&key)
        .with(zenoh::handlers::RingChannel::new(1))
        .await
    {
        Ok(s) => s,
        Err(e) => {
            warn!("cannot watch {key}: {e}");
            return;
        }
    };
    while let Ok(s) = sub.recv_async().await {
        if s.kind() == zenoh::sample::SampleKind::Put {
            debug!("broker back: re-publishing");
            if ctx.republish().await.is_err() {
                return; // link stopped
            }
        }
    }
}

/// A driver call that may panic: `Err(())` if it did.
async fn guarded<F: std::future::Future>(f: F) -> std::result::Result<F::Output, ()> {
    use futures_util::FutureExt;
    std::panic::AssertUnwindSafe(f)
        .catch_unwind()
        .await
        .map_err(|_| ())
}

fn panicked() -> LinkError {
    LinkError::internal("driver panicked; the link stopped")
}

async fn run_driver(
    ctx: LinkCtx,
    mut link: Box<dyn Running>,
    mut rx: mpsc::Receiver<Cmd>,
    mut events: mpsc::Receiver<crate::ctx::LinkEvent>,
) {
    // A panic leaves the driver in an unknown state: answer, mark every
    // value bad, close the link (no new requests) and stop the actor.
    let fail = |what: &str| {
        tracing::error!(link = %ctx.link(), "driver panicked in {what}; link stopped");
        let ctx = ctx.clone();
        async move {
            let _ = ctx
                .mark_all(wyrm_core::Quality::Bad, Some("bad/driver_panic"))
                .await;
            ctx.close();
        }
    };
    loop {
        let cmd = tokio::select! {
            c = rx.recv() => match c {
                Some(c) => c,
                None => return,
            },
            Some(ev) = events.recv() => {
                // with the events that wait behind it, each with its own bound
                let mut batch = vec![ev];
                while batch.len() < crate::ctx::EVENT_DEPTH {
                    match events.try_recv() {
                        Ok(ev) => batch.push(ev),
                        Err(_) => break,
                    }
                }
                let n = u32::try_from(batch.len()).unwrap_or(u32::MAX);
                let bound = ctx.driver_timeout().saturating_mul(n);
                match guarded(tokio::time::timeout(bound, link.on_events(batch))).await {
                    Ok(Ok(())) => {}
                    Ok(Err(_)) => warn!("link event not handled in time"),
                    Err(()) => {
                        fail("on_event").await;
                        return;
                    }
                }
                continue;
            }
        };
        match cmd {
            Cmd::Set {
                path,
                value,
                caller,
                timeout,
                tx,
            } => {
                let r = guarded(tokio::time::timeout(
                    timeout,
                    link.on_set(&path, value, &caller),
                ))
                .await;
                let Ok(r) = r else {
                    let _ = tx.send(Err(panicked()));
                    fail("on_set").await;
                    return;
                };
                let _ =
                    tx.send(r.unwrap_or_else(|_| Err(LinkError::timeout("driver did not answer"))));
            }
            Cmd::Invoke {
                path,
                action,
                args,
                caller,
                timeout,
                sink,
            } => {
                let errs = sink.clone();
                let r = guarded(tokio::time::timeout(
                    timeout,
                    link.on_invoke(&path, &action, args, &caller, sink),
                ))
                .await;
                let Ok(r) = r else {
                    let _ = errs.error(panicked()).await;
                    fail("on_invoke").await;
                    return;
                };
                if let Err(e) =
                    r.unwrap_or_else(|_| Err(LinkError::timeout("driver did not answer")))
                {
                    let _ = errs.error(e).await;
                }
            }
            Cmd::Check {
                path,
                action,
                args,
                caller,
                timeout,
                tx,
            } => {
                let r = guarded(tokio::time::timeout(
                    timeout,
                    link.on_check(&path, &action, args, &caller),
                ))
                .await;
                let Ok(r) = r else {
                    let _ = tx.send(Err(panicked()));
                    fail("on_check").await;
                    return;
                };
                let _ =
                    tx.send(r.unwrap_or_else(|_| Err(LinkError::timeout("driver did not answer"))));
            }
            Cmd::Reconfigure { cfg, tx } => match guarded(link.reconfigure(cfg)).await {
                Ok(r) => {
                    let _ = tx.send(r);
                }
                Err(()) => {
                    let _ = tx.send(Err(panicked()));
                    fail("reconfigure").await;
                    return;
                }
            },
            Cmd::Stop { tx } => {
                match guarded(tokio::time::timeout(STOP_TIMEOUT, link.stop())).await {
                    Ok(Ok(())) => {}
                    Ok(Err(_)) => warn!("link stop timed out"),
                    Err(()) => warn!("link stop panicked"),
                }
                // The driver goes before the answer: what it owns (a store and its lock, a
                // port, a socket) is released when `LinkHandle::stop` returns, so a link
                // started again at once can open it (ADR 0036 restarts).
                drop(link);
                let _ = tx.send(());
                return;
            }
        }
    }
}

struct Shared {
    ctx: LinkCtx,
    verifier: Arc<Verifier>,
    cmd: mpsc::Sender<Cmd>,
    driver_timeout: Duration,
    answer_val: bool,
    open_actions: Vec<String>,
    /// Verified subjects, and separately everyone else: unverified traffic
    /// can never use up the table or buckets of verified callers.
    limiter: Option<crate::guard::RateLimiter>,
    anon_limiter: Option<crate::guard::RateLimiter>,
    read_limiter: Option<crate::guard::RateLimiter>,
    /// The budget of `~val` reads, apart from `read_limiter` ([`VAL_READ_SHARE`]).
    val_limiter: Option<crate::guard::RateLimiter>,
    /// `pub/**` profiles of the site, followed live (spec 02 inheritance).
    profiles: Profiles,
    shard_limiter: Option<crate::guard::RateLimiter>,
    /// Random per link, from the one random source: a caller cannot pick keys that
    /// share a shard (the shard of a key is a keyed hash under it).
    shard_seed: [u8; 16],
    audit_key: Option<String>,
    audit_suppressed: std::sync::atomic::AtomicU64,
    next_rid: AtomicU32,
    in_flight: Arc<InFlight>,
    /// `<prefix>/**/~meta` and `<prefix>/**/~val`: every key a fan-in can answer
    /// ([`Shared::fan_in`]); `None` if one does not parse (nothing is ruled out then).
    fan_in_meta: Option<OwnedKeyExpr>,
    fan_in_val: Option<OwnedKeyExpr>,
}

/// `queryable` stays declared as long as this runs.
async fn serve(sh: Arc<Shared>, queryable: Queryable<()>, mut queries: mpsc::Receiver<Query>) {
    let _declared = queryable;
    while let Some(q) = queries.recv().await {
        sh.route(q).await;
    }
}

type Profiles = Arc<std::sync::RwLock<HashMap<String, ProfileDef>>>;

/// Profile samples queued for [`follow_profiles`]; past them the follower reads all again.
const PROFILE_FEED: usize = 1024;
/// The first pause before profiles are read again when none came; it doubles up to
/// [`PROFILE_READ_MAX`].
const PROFILE_READ_FIRST: Duration = Duration::from_secs(1);
const PROFILE_READ_MAX: Duration = Duration::from_secs(60);

/// Keep `cache` equal to `wy/<site>/pub/*/~meta`: subscribe first, then
/// read everything once (no lost-update window).
///
/// The broker always answers its built-in profiles, so a read that brings none
/// did not reach it (a link started before the admin's queryable, or a full
/// queue there): it is made again, with a growing pause, until a profile comes
/// by a read or by the subscriber. When the subscriber's queue was full
/// ([`crate::feed`]), everything is read again and replaces the cache.
async fn follow_profiles(session: Session, site: String, cache: Profiles) {
    let prefix = format!("{}/{site}/pub/", keyspace::ROOT);
    let name_of = |k: &str| {
        k.strip_prefix(prefix.as_str())
            .and_then(|r| r.strip_suffix("/~meta"))
            .map(str::to_owned)
    };
    let (handler, mut feed) = crate::feed::bounded(PROFILE_FEED);
    crate::KeyIds::of(&session).take();
    let Ok(_sub) = session
        .declare_subscriber(format!("{prefix}*/~meta"))
        .callback(handler)
        .await
    else {
        return;
    };
    let write = || cache.write().unwrap_or_else(|p| p.into_inner());
    // when the next full read is due, and whether it replaces the cache
    let mut read: Option<(Duration, bool)> = Some((Duration::ZERO, false));
    let mut pause = PROFILE_READ_FIRST;
    // a sample came from the subscriber: an empty cache is the state then
    let mut heard = false;
    loop {
        let event = match read {
            None => feed.next().await,
            Some((after, replace)) => tokio::select! {
                e = feed.next() => e,
                () = tokio::time::sleep(after) => {
                    let all = read_profiles(&session, &prefix, &name_of).await;
                    // nothing came: no answer, unless the subscriber has shown the state
                    let again = all.is_empty() && (replace || (write().is_empty() && !heard));
                    if !all.is_empty() {
                        let mut c = write();
                        if replace {
                            c.clear();
                        }
                        c.extend(all);
                        pause = PROFILE_READ_FIRST;
                    }
                    read = again.then(|| {
                        let next = pause;
                        pause = (pause * 2).min(PROFILE_READ_MAX);
                        (next, replace)
                    });
                    continue;
                }
            },
        };
        match event {
            None => return,
            Some(Err(crate::feed::Lost)) => {
                debug!("profile samples were dropped: reading all again");
                read = Some((Duration::ZERO, true));
            }
            Some(Ok(s)) => {
                heard = true;
                let Some(n) = name_of(s.key_expr().as_str()) else {
                    continue;
                };
                let mut c = write();
                match s.kind() {
                    zenoh::sample::SampleKind::Delete => {
                        c.remove(&n);
                    }
                    zenoh::sample::SampleKind::Put => {
                        if let Ok(p) = from_slice::<ProfileDef>(&s.payload().to_bytes()) {
                            c.insert(n, p);
                        }
                    }
                }
            }
        }
    }
}

/// Every profile `wy/<site>/pub/*/~meta` answers now (none on no answer).
async fn read_profiles(
    session: &Session,
    prefix: &str,
    name_of: &impl Fn(&str) -> Option<String>,
) -> HashMap<String, ProfileDef> {
    let mut out = HashMap::new();
    if let Ok(replies) = session
        .get(format!("{prefix}*/~meta"))
        .timeout(Duration::from_secs(5))
        .await
    {
        while let Ok(r) = replies.recv_async().await {
            let Ok(s) = r.result() else { continue };
            if let (Some(n), Ok(p)) = (
                name_of(s.key_expr().as_str()),
                from_slice::<ProfileDef>(&s.payload().to_bytes()),
            ) {
                out.insert(n, p);
            }
        }
    }
    out
}

/// Spec 04: `origin` is trusted only with a valid token. It must be the
/// token's subject or a sub-identity of it (`<sub>/...`, e.g. a gateway
/// session acting for `user:x`); anything else is replaced by the subject.
fn bound_origin(claimed: Option<&str>, sub: &str) -> String {
    match claimed {
        Some(o) if o == sub || o.strip_prefix(sub).is_some_and(|r| r.starts_with('/')) => {
            o.to_owned()
        }
        _ => sub.to_owned(),
    }
}

/// The read shard of `target` under `seed`: the first 8 bytes of
/// `HMAC-SHA-256(seed, target)`, modulo [`READ_SHARDS`].
fn shard_of(seed: &[u8; 16], target: &str) -> u64 {
    let mac = wyrm_core::mac::hmac_sha256_of(seed, target.as_bytes());
    let mut first = [0u8; 8];
    for (o, b) in first.iter_mut().zip(mac) {
        *o = b;
    }
    u64::from_le_bytes(first) % READ_SHARDS
}

fn is_wild(key: &str) -> bool {
    key.contains('*')
}

/// Selector parameter per spec 01 (`key?a=1&b=2`). Parsed from the raw
/// string because Zenoh 1.x `Parameters` split on `;`, which spec 01 uses
/// inside `match=`. A bare `name` yields `""`.
fn param<'a>(q: &'a Query, name: &str) -> Option<&'a str> {
    q.parameters()
        .as_str()
        .split('&')
        .find_map(|kv| match kv.split_once('=') {
            Some((k, v)) if k == name => Some(v),
            None if kv == name => Some(""),
            _ => None,
        })
}

/// A refusal for want of rights, saying what was needed (spec 04: a refusal
/// names its reason). `what` is the node or `node ▸ action`; the caller's
/// level is that of its token (or `none` without one), capped by the key
/// that signed it.
fn denied(need: Perm, have: Perm, what: &str) -> LinkError {
    LinkError::quiet(
        Status::PermissionDenied,
        format!(
            "{what}: needs {} (the caller has {})",
            need.name(),
            have.name()
        ),
    )
}

fn status_att(status: Status) -> Attachment {
    Attachment::with_status(status)
}

/// The status a refusal leaves with. Spec 04 puts every code below 0x20 in
/// the success or closed groups, and requesters read those as success: a
/// refusal that carries one (`not_available` from a driver, `closed` from a
/// stopped link through `?`) would look done. It leaves as an error instead
/// (docs/links.md, "A refusal is an error").
fn refusal(e: &LinkError) -> Status {
    match e.status.group() {
        StatusGroup::Error => e.status,
        StatusGroup::Closed => Status::Disconnected,
        StatusGroup::Progress => {
            warn!(status = ?e.status, "a refusal with a success status, sent as internal_error");
            Status::InternalError
        }
    }
}

/// The status and, unless it is the SDK's own refusal of the token or the
/// level (spec 04, [`LinkError::is_quiet`]), the message: a driver that
/// refuses by its own rule says why (`values: <key> is outside the link's
/// grants`), so the person who asked can act on it.
fn err_att(e: &LinkError) -> Attachment {
    let mut a = status_att(refusal(e));
    if !e.message.is_empty() && !e.is_quiet() {
        a.err = Some(e.message.clone());
    }
    a
}

fn encode<T: minicbor::Encode<()>>(v: &T) -> Result<Vec<u8>> {
    to_vec(v).map_err(|e| LinkError::internal(e.to_string()))
}

async fn reply(q: &Query, key: &str, payload: Vec<u8>, att: Option<Attachment>, express: bool) {
    let mut b = q.reply(key, payload).express(express);
    if let Some(att) = att {
        match to_vec(&att) {
            Ok(a) => b = b.attachment(a),
            Err(e) => warn!("attachment encode: {e}"),
        }
    }
    if let Err(e) = b.await {
        debug!("reply on {key} failed: {e}");
    }
}

async fn reply_here(q: &Query, payload: Vec<u8>, att: Attachment, express: bool) {
    let key = q.key_expr().as_str().to_owned();
    reply(q, &key, payload, Some(att), express).await;
}

impl Shared {
    /// `target`: the node path, or the wildcard key of a fan-in.
    /// A profile from the followed cache, else a built-in one.
    fn profile(&self, name: &str) -> Option<ProfileDef> {
        if let Some(p) = self
            .profiles
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .get(name)
        {
            return Some(p.clone());
        }
        profile::builtins()
            .into_iter()
            .find(|(n, _)| *n == name)
            .map(|(_, p)| p)
    }

    fn read_allowed(&self, target: &str) -> bool {
        let shard_ok = self.shard_limiter.as_ref().is_none_or(|l| {
            let shard = shard_of(&self.shard_seed, target);
            l.allow(&format!("s{shard}"))
        });
        shard_ok && self.read_limiter.as_ref().is_none_or(|l| l.allow(READS))
    }

    async fn route(self: &Arc<Self>, q: Query) {
        let key = q.key_expr().as_str();
        if is_wild(key) {
            if self.read_allowed(key) {
                self.fan_in(&q).await;
            }
            return;
        }
        let Some(rest) = key
            .strip_prefix(self.ctx.0.prefix.as_str())
            .and_then(|r| r.strip_prefix('/'))
        else {
            return;
        };
        let (path, suffix) = if rest.starts_with('~') {
            ("", rest)
        } else {
            match keyspace::split_suffix(rest) {
                Some(x) => x,
                None => return,
            }
        };
        let (path, suffix) = (path.to_owned(), suffix.to_owned());
        // `~val` reads have a budget of their own (`VAL_READ_SHARE`); past
        // it a read gets no reply (the reader goes on with live samples, as
        // after a read that timed out) and reaches nothing of the driver.
        // Other reads share the read budget.
        if suffix == SUFFIX_VAL {
            if self.val_limiter.as_ref().is_none_or(|l| l.allow(READS)) {
                if self.answer_val {
                    let last = self.ctx.last(&path);
                    if let Some(Ok(p)) = last.as_ref().map(encode) {
                        let key = q.key_expr().as_str().to_owned();
                        reply(&q, &key, p, None, false).await;
                    }
                }
                self.ctx.note_read(&path);
            }
            return;
        }
        let is_read = suffix != SUFFIX_SET && !suffix.starts_with("~act/");
        if is_read && !self.read_allowed(&path) {
            let e = LinkError::new(Status::RateLimited, "too many reads");
            reply_here(&q, Vec::new(), err_att(&e), false).await;
            return;
        }
        match suffix.as_str() {
            SUFFIX_META => {
                // built and sent before the deletes of a removal that comes meanwhile
                let answering = self.ctx.answering().await;
                let (payload, att) = match self.meta(&q, &path) {
                    Ok(x) => x,
                    Err(e) => (Vec::new(), err_att(&e)),
                };
                reply_here(&q, payload, att, false).await;
                drop(answering);
                self.ctx.note_read(&path);
            }
            SUFFIX_SET => {
                let sh = self.clone();
                let answering = self.in_flight.enter();
                tokio::spawn(
                    async move {
                        let _answering = answering;
                        let att = match sh.set(&q, &path).await {
                            Ok(()) => status_att(Status::Ok),
                            Err(e) => sh.fail(e),
                        };
                        reply_here(&q, Vec::new(), att, true).await;
                    }
                    .in_current_span(),
                );
            }
            SUFFIX_BUSY if path.is_empty() && self.ctx.own_process() => {
                let seen = param(&q, "rev").and_then(|r| r.parse().ok()).unwrap_or(0);
                let (payload, att) = match self.ctx.busy_points(seen).as_ref().map(encode) {
                    None => (Vec::new(), status_att(Status::Ok)),
                    Some(Ok(p)) => (p, status_att(Status::Ok)),
                    Some(Err(e)) => (Vec::new(), err_att(&e)),
                };
                reply_here(&q, payload, att, false).await;
            }
            s => match s.strip_prefix("~act/") {
                Some(action) => {
                    let sh = self.clone();
                    let action = action.to_owned();
                    let answering = self.in_flight.enter();
                    tokio::spawn(
                        async move {
                            if let Err(e) = sh.invoke(&q, &path, &action, &answering).await {
                                let att = sh.fail(e);
                                reply_here(&q, Vec::new(), att, true).await;
                            }
                        }
                        .in_current_span(),
                    );
                }
                None => {
                    let (payload, att) = match self.doc(&q, &path, s) {
                        Ok(d) => (d, status_att(Status::Ok)),
                        Err(e) => (Vec::new(), err_att(&e)),
                    };
                    reply_here(&q, payload, att, false).await;
                }
            },
        }
    }

    fn fail(&self, e: LinkError) -> Attachment {
        if e.status == Status::PermissionDenied {
            Metrics::inc(&self.ctx.0.metrics.denied);
            // in the link's own log (get_log), whether or not the caller hears why
            info!("refused: {}", e.message);
        } else {
            Metrics::inc(&self.ctx.0.metrics.errors);
        }
        err_att(&e)
    }

    /// Wildcard `get` (fan-in): full `~meta` of every non-restricted node
    /// whose key intersects, plus `~val` with `answer_val`. Selector
    /// parameters are ignored here.
    ///
    /// Every key this answers is `<prefix>[/<path>]/~meta` or `…/~val`, and a
    /// path has plain segments only (`keyspace::validate_segment`). So the
    /// pattern is first tried against `<prefix>/**/<suffix>`, once per
    /// suffix: a pattern that meets neither (the stored read of a
    /// subscriber, `…/**/~val`, at a link whose values a storage answers)
    /// ends here, without the tree's lock and without a key built. Each
    /// such read walked the whole tree before, with two keys per node.
    ///
    /// A pattern below the link's own key (`<prefix>/…`) also steers the walk
    /// ([`NodeTree::candidates`](crate::tree::NodeTree::candidates)): `*/p17/~meta` looks
    /// `p17` up under each child of the root instead of trying every node.
    async fn fan_in(&self, q: &Query) {
        let qk = q.key_expr();
        let prefix = self.ctx.0.prefix.as_str();
        // a pattern of ours that does not parse rules nothing out: the walk decides
        let may = |all: &Option<OwnedKeyExpr>| all.as_ref().is_none_or(|k| k.intersects(qk));
        let (meta, val) = (
            may(&self.fan_in_meta),
            self.answer_val && may(&self.fan_in_val),
        );
        if !meta && !val {
            return;
        }
        let hits = |k: &str| keyexpr::new(k).is_ok_and(|k| k.intersects(qk));
        // one buffer for the keys that are tried: a key is copied only when it is answered
        let mut k = String::with_capacity(prefix.len() + 64);
        let mut key = |path: &str, suffix: &str| -> bool {
            k.clear();
            k.push_str(prefix);
            for part in [path, suffix] {
                if !part.is_empty() {
                    k.push('/');
                    k.push_str(part);
                }
            }
            hits(&k)
        };
        // built and sent before the deletes of a removal that comes meanwhile
        let _answering = self.ctx.answering().await;
        let mut out: Vec<(String, Vec<u8>, Option<Attachment>)> = Vec::new();
        {
            let tree = self.ctx.tree();
            let mut visit = |path: &str, node: &crate::tree::Node| {
                if meta && !tree.restricted(path) && key(path, SUFFIX_META) {
                    if let Ok(p) = encode(&tree.full(path, false).unwrap_or_default()) {
                        let mut att = status_att(Status::Ok);
                        att.rev = Some(node.rev);
                        out.push((self.ctx.key(path, SUFFIX_META), p, Some(att)));
                    }
                }
                if val {
                    if let Some(last) = &node.last {
                        if key(path, SUFFIX_VAL) {
                            if let Ok(p) = encode(last) {
                                out.push((self.ctx.key(path, SUFFIX_VAL), p, None));
                            }
                        }
                    }
                }
            };
            match qk
                .as_str()
                .strip_prefix(prefix)
                .and_then(|r| r.strip_prefix('/'))
            {
                Some(below) => tree.candidates(below, &mut visit),
                // a pattern from above the link (`wy/*/downstream/<link>/…`): every node
                None => {
                    for (path, node) in tree.iter() {
                        visit(path, node);
                    }
                }
            }
        }
        if out.len() > MAX_READ_ITEMS {
            debug!(key = %qk, n = out.len(), "fan-in truncated");
            out.truncate(MAX_READ_ITEMS);
        }
        for (k, p, att) in out {
            reply(q, &k, p, att, false).await;
        }
    }

    fn attachment(&self, q: &Query) -> Result<Attachment> {
        match q.attachment() {
            None => Ok(Attachment::default()),
            Some(z) => from_slice(&z.to_bytes())
                .map_err(|_| LinkError::new(Status::InvalidMessage, "bad attachment")),
        }
    }

    /// No token → anonymous caller (`perm = none`). Invalid token → denied.
    /// With a token, `origin` is bound to its subject (see [`bound_origin`]).
    fn authorize(&self, q: &Query, att: &Attachment) -> Result<Caller> {
        let Some(tok) = att.ptok.as_deref() else {
            return Ok(Caller::default());
        };
        match self
            .verifier
            .verify_signed(tok, q.key_expr(), att.maxperm, now_s())
        {
            Ok((claims, perm, signer)) => Ok(Caller {
                origin: Some(bound_origin(att.origin.as_deref(), &claims.sub)),
                perm,
                claims: Some(claims),
                signer,
            }),
            // no verdict on the token: the caller is told to try again
            Err(reason @ Denied::Away) => Err(LinkError::new(reason.status(), reason.reason())),
            Err(reason) => {
                debug!(?reason, key = %q.key_expr(), "ptok rejected");
                Err(LinkError::quiet(
                    reason.status(),
                    format!("{}: {}", q.key_expr(), reason.reason()),
                ))
            }
        }
    }

    /// A document set with `LinkCtx::set_doc` (`~def`, `~state`); restricted
    /// nodes need `list` like `~meta`.
    fn doc(&self, q: &Query, path: &str, suffix: &str) -> Result<Vec<u8>> {
        let (doc, restricted) = {
            let tree = self.ctx.tree();
            let node = tree
                .get(path)
                .ok_or_else(|| LinkError::not_found(path.to_owned()))?;
            (node.doc(suffix).cloned(), tree.restricted(path))
        };
        let doc = doc.ok_or_else(|| LinkError::not_supported(format!("suffix {suffix}")))?;
        if restricted {
            let att = self.attachment(q)?;
            let have = self.authorize(q, &att)?.perm;
            if have < Perm::List {
                return Err(denied(Perm::List, have, path));
            }
        }
        Ok(doc)
    }

    fn meta(&self, q: &Query, path: &str) -> Result<(Vec<u8>, Attachment)> {
        let parse = |name: &str| -> Result<Option<usize>> {
            param(q, name)
                .map(|v| {
                    v.parse()
                        .map_err(|_| LinkError::invalid_parameter(format!("bad {name}")))
                })
                .transpose()
        };
        let restricted = {
            let tree = self.ctx.tree();
            tree.get(path)
                .ok_or_else(|| LinkError::not_found(path.to_owned()))?;
            tree.restricted(path)
        };
        // Restricted nodes (inherited) need `list`; for open nodes a valid
        // token only reveals restricted children.
        let att = self.attachment(q)?;
        let authorized = if restricted || att.ptok.is_some() {
            let have = self.authorize(q, &att)?.perm;
            let ok = have >= Perm::List;
            if restricted && !ok {
                return Err(denied(Perm::List, have, path));
            }
            ok
        } else {
            false
        };
        let tree = self.ctx.tree();
        let node = tree
            .get(path)
            .ok_or_else(|| LinkError::not_found(path.to_owned()))?;
        let mut att = status_att(Status::Ok);
        att.rev = Some(node.rev);
        if parse("rev")? == Some(node.rev as usize) {
            return Ok((Vec::new(), att));
        }
        let payload = match param(q, "view").unwrap_or("full") {
            "full" => {
                let m = tree.full(path, authorized).unwrap_or_default();
                if param(q, "expand") == Some("true") {
                    encode(&profile::expand(&m, |n| self.profile(n)))?
                } else {
                    encode(&m)?
                }
            }
            "list" => {
                let from = parse("from")?.unwrap_or(0);
                let limit = parse("limit")?
                    .unwrap_or(LIST_LIMIT_MAX)
                    .min(LIST_LIMIT_MAX);
                let overrides = |m: &NodeMeta| match &m.is {
                    Some(Profile::Name(n)) => {
                        profile::overrides(m, &profile::resolved(n, |x| self.profile(x)))
                    }
                    _ => false,
                };
                encode(
                    &tree
                        .list_with(path, from, limit, authorized, overrides)
                        .unwrap_or_default(),
                )?
            }
            "keys" => {
                let filter = crate::tree::KeyFilter::parse(param(q, "match").unwrap_or(""))?;
                let depth = parse("depth")?.unwrap_or(usize::MAX);
                let keys = tree
                    .keys(path, &filter, depth, authorized)
                    .unwrap_or_default();
                if keys.len() > MAX_READ_ITEMS {
                    return Err(LinkError::new(
                        Status::Busy,
                        format!("more than {MAX_READ_ITEMS} keys; narrow match or depth"),
                    ));
                }
                encode(&keyspace::compress_keys(keys))?
            }
            v => return Err(LinkError::invalid_parameter(format!("bad view {v}"))),
        };
        Ok((payload, att))
    }

    /// Over the budget → `rate_limited`. A verified token is its own bucket.
    /// Anonymous and unauthenticated callers have no verified identity in
    /// the SDK; they use a separate limiter, one bucket per *declared* path
    /// (the router ACL binds paths to transport identities, e.g.
    /// `links/<id>/~act/hello` only for CN `<id>`) and one shared bucket for
    /// any other path, so made-up paths cannot grow the table.
    fn limit(&self, caller: Option<&Caller>, path: &str) -> Result<()> {
        let allowed = match caller {
            Some(Caller {
                claims: Some(c), ..
            }) => self.limiter.as_ref().is_none_or(|l| l.allow(&c.sub)),
            _ => self.anon_limiter.as_ref().is_none_or(|l| {
                let declared = self.ctx.tree().get(path).is_some();
                let tag = if caller.is_some() { "anon" } else { "unauth" };
                l.allow(&format!("{tag}:{}", if declared { path } else { "*" }))
            }),
        };
        if allowed {
            Ok(())
        } else {
            Err(LinkError::new(Status::RateLimited, "too many requests"))
        }
    }

    /// Audit record of one `set`/`invoke` (args as SHA-256, never the values).
    async fn audit(&self, q: &Query, op: LinkOp, sub: &str, args: &[u8], r: &Result<()>) {
        let Some(key) = &self.audit_key else {
            return;
        };
        let status = match r {
            Ok(()) => Status::Ok,
            Err(e) => e.status,
        };
        // A flood must not become an audit flood: rejected-by-limit requests
        // are counted and reported in the next record.
        if status == Status::RateLimited {
            self.audit_suppressed
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return;
        }
        let mut m = std::collections::BTreeMap::new();
        let suppressed = self
            .audit_suppressed
            .swap(0, std::sync::atomic::Ordering::Relaxed);
        if suppressed > 0 {
            m.insert("suppressed".to_owned(), Value::UInt(suppressed));
        }
        m.insert("t".to_owned(), Value::UInt(wyrm_core::clock::now_us()));
        m.insert("sub".to_owned(), Value::Str(sub.to_owned()));
        m.insert("op".to_owned(), Value::Str(op.name().to_owned()));
        m.insert(
            "key".to_owned(),
            Value::Str(q.key_expr().as_str().to_owned()),
        );
        m.insert(
            "args_hash".to_owned(),
            Value::Bytes(wyrm_core::hex::sha256(args).to_vec()),
        );
        m.insert("status".to_owned(), Value::UInt(status.code().into()));
        if let Ok(p) = encode(&Value::Map(m)) {
            let _ = self
                .ctx
                .client()
                .put(key, p)
                .priority(zenoh::qos::Priority::Background)
                .congestion_control(zenoh::qos::CongestionControl::Block)
                .await;
        }
    }

    async fn set(&self, q: &Query, path: &str) -> Result<()> {
        Metrics::inc(&self.ctx.0.metrics.sets_in);
        let args = q
            .payload()
            .map(|p| p.to_bytes().to_vec())
            .unwrap_or_default();
        let (sub, r) = match self.attachment(q).and_then(|att| self.authorize(q, &att)) {
            Err(e) => (
                "unauthenticated".to_owned(),
                self.limit(None, path).and(Err(e)),
            ),
            Ok(caller) => {
                // The bound origin (`sub` or `<sub>/...`) names who acted.
                let sub = caller
                    .origin
                    .clone()
                    .or_else(|| caller.claims.as_ref().map(|c| c.sub.clone()))
                    .unwrap_or_else(|| "anonymous".into());
                let r = match self
                    .limit(Some(&caller), path)
                    .and_then(|()| bound_args(&caller, &args))
                {
                    Ok(()) => self.set_authorized(q, path, caller).await,
                    Err(e) => Err(e),
                };
                (sub, r)
            }
        };
        self.audit(q, LinkOp::Set, &sub, &args, &r).await;
        r
    }

    async fn set_authorized(&self, q: &Query, path: &str, caller: Caller) -> Result<()> {
        let meta = self
            .ctx
            .tree()
            .get(path)
            .map(|n| n.meta.clone())
            .ok_or_else(|| LinkError::not_found(path.to_owned()))?;
        if param(q, "field").is_some() {
            if caller.perm < Perm::Config {
                return Err(denied(Perm::Config, caller.perm, path));
            }
            // TODO: cfg/attr overrides need broker-owned persistence (ADR 0003).
            return Err(LinkError::not_supported("field writes"));
        }
        if meta.ty.is_none() {
            return Err(LinkError::not_supported("containers have no value"));
        }
        let required = match meta.writable.unwrap_or_default() {
            Writable::Never => return Err(LinkError::not_supported("not writable")),
            Writable::Config => Perm::Config,
            Writable::Write => Perm::Write,
        };
        if caller.perm < required {
            return Err(denied(required, caller.perm, path));
        }
        let bytes = q.payload().map(|p| p.to_bytes()).unwrap_or_default();
        let req: SetRequest = from_slice(&bytes)
            .map_err(|_| LinkError::new(Status::InvalidMessage, "expected {0: v}"))?;
        validate_value(&meta, &req.v)?;
        let (tx, rx) = oneshot::channel();
        self.submit(Cmd::Set {
            path: path.to_owned(),
            value: req.v,
            caller,
            timeout: self.driver_timeout,
            tx,
        })?;
        rx.await
            .map_err(|_| LinkError::new(Status::Disconnected, "driver stopped"))?
    }

    /// Replies itself on success; `Err` → the caller sends one error reply.
    async fn invoke(
        &self,
        q: &Query,
        path: &str,
        action: &str,
        answering: &Answering,
    ) -> Result<()> {
        Metrics::inc(&self.ctx.0.metrics.invokes_in);
        let args = q
            .payload()
            .map(|p| p.to_bytes().to_vec())
            .unwrap_or_default();
        let (sub, r) = match self
            .attachment(q)
            .and_then(|att| self.authorize(q, &att).map(|c| (att, c)))
        {
            Err(e) => (
                "unauthenticated".to_owned(),
                self.limit(None, path).and(Err(e)),
            ),
            Ok((att, caller)) => {
                // The bound origin (`sub` or `<sub>/...`) names who acted.
                let sub = caller
                    .origin
                    .clone()
                    .or_else(|| caller.claims.as_ref().map(|c| c.sub.clone()))
                    .unwrap_or_else(|| "anonymous".into());
                let r = match self
                    .limit(Some(&caller), path)
                    .and_then(|()| bound_args(&caller, &args))
                {
                    Ok(()) => {
                        self.invoke_authorized(q, path, action, att, caller, answering)
                            .await
                    }
                    Err(e) => Err(e),
                };
                (sub, r)
            }
        };
        let op = if param(q, "check").is_some() {
            LinkOp::Check
        } else {
            LinkOp::Invoke
        };
        self.audit(q, op, &sub, &args, &r).await;
        r
    }

    async fn invoke_authorized(
        &self,
        q: &Query,
        path: &str,
        action: &str,
        att: Attachment,
        caller: Caller,
        answering: &Answering,
    ) -> Result<()> {
        let (act, invokable) = {
            let tree = self.ctx.tree();
            let node = tree
                .get(path)
                .ok_or_else(|| LinkError::not_found(path.to_owned()))?;
            let act = node
                .meta
                .actions
                .as_ref()
                .and_then(|a| a.get(action))
                .cloned()
                .ok_or_else(|| LinkError::not_found(format!("action {action}")))?;
            (act, node.meta.invokable)
        };
        if param(q, "close").is_some() {
            return Err(LinkError::not_supported("close"));
        }
        // Open actions (host config) authenticate in the driver.
        if !self.open_actions.iter().any(|a| a == action) {
            let required = act
                .level
                .or(invokable)
                .filter(|p| *p != Perm::None)
                .ok_or_else(|| LinkError::not_supported("not invokable"))?;
            if caller.perm < required {
                return Err(denied(required, caller.perm, &format!("{path} ▸ {action}")));
            }
        }
        let args = match q.payload().map(|p| p.to_bytes()) {
            Some(b) if !b.is_empty() => from_slice::<Value>(&b)
                .map_err(|_| LinkError::new(Status::InvalidMessage, "bad args"))?,
            _ => Value::Map(Default::default()),
        };
        let Value::Map(given) = &args else {
            return Err(LinkError::new(Status::InvalidMessage, "args must be a map"));
        };
        validate_args(&act.params, given)?;
        if param(q, "check").is_some() {
            // spec 05 0.2.33: everything the action would check, then nothing done
            let (tx, rx) = oneshot::channel();
            self.submit(Cmd::Check {
                path: path.to_owned(),
                action: action.to_owned(),
                args,
                caller,
                timeout: self.driver_timeout,
                tx,
            })?;
            rx.await
                .map_err(|_| LinkError::new(Status::Disconnected, "driver stopped"))??;
            reply_here(q, Vec::new(), status_att(Status::Ok), true).await;
            return Ok(());
        }
        let stream = act.stream == Some(true) || act.result == Some(ActionResult::Stream);
        if stream {
            answering.release();
        }
        let timeout = act
            .timeout_ms
            .map(|ms| Duration::from_millis(ms.into()))
            .unwrap_or(self.driver_timeout);
        let rid = att
            .rid
            .unwrap_or_else(|| self.next_rid.fetch_add(1, atomic::Ordering::Relaxed));
        let (sink, rx) = ReplySink::new(16);
        self.submit(Cmd::Invoke {
            path: path.to_owned(),
            action: action.to_owned(),
            args,
            caller,
            timeout,
            sink,
        })?;
        drain(q, rx, stream, rid, timeout).await;
        Ok(())
    }

    fn submit(&self, cmd: Cmd) -> Result<()> {
        self.cmd.try_send(cmd).map_err(|e| match e {
            mpsc::error::TrySendError::Full(_) => LinkError::new(Status::Busy, "driver queue full"),
            mpsc::error::TrySendError::Closed(_) => {
                LinkError::new(Status::Disconnected, "driver stopped")
            }
        })
    }
}

/// Forward driver replies to the query. Plain action: first item ends it.
/// Stream: `rid` fixed, `seq` from 0, `last = true` on the final reply.
async fn drain(
    q: &Query,
    mut rx: mpsc::Receiver<SinkItem>,
    stream: bool,
    rid: u32,
    timeout: Duration,
) {
    let mut seq = 0u32;
    let att = |status: Status, seq: u32, last: bool| {
        let mut a = status_att(status);
        if stream {
            a.rid = Some(rid);
            a.seq = Some(seq);
            a.last = Some(last);
        }
        a
    };
    loop {
        let item = match tokio::time::timeout(timeout, rx.recv()).await {
            Err(_) => SinkItem::Error(LinkError::timeout("driver did not answer")),
            Ok(None) => SinkItem::Done(None),
            Ok(Some(i)) => i,
        };
        let (payload, a, end) = match item {
            SinkItem::Value(v) => (encode(&v), att(Status::Ok, seq, !stream), !stream),
            SinkItem::Done(v) => (
                v.as_ref().map(encode).unwrap_or(Ok(Vec::new())),
                att(Status::Ok, seq, true),
                true,
            ),
            SinkItem::Error(e) => {
                let mut a = att(refusal(&e), seq, true);
                a.err = err_att(&e).err;
                (Ok(Vec::new()), a, true)
            }
        };
        match payload {
            Ok(p) => reply_here(q, p, a, true).await,
            Err(e) => {
                reply_here(q, Vec::new(), err_att(&e), true).await;
                return;
            }
        }
        if end {
            return;
        }
        seq += 1;
    }
}

/// Numeric order: exact for integer pairs, `f64` otherwise; `None` for NaN.
fn num_cmp(a: &Value, b: &Value) -> Option<Ordering> {
    let int = |v: &Value| match v {
        Value::Int(i) => Some(*i as i128),
        Value::UInt(u) => Some(*u as i128),
        _ => None,
    };
    match (int(a), int(b)) {
        (Some(x), Some(y)) => Some(x.cmp(&y)),
        _ => a.as_f64()?.partial_cmp(&b.as_f64()?),
    }
}

fn num_str(v: &Value) -> String {
    match v {
        Value::Int(i) => i.to_string(),
        Value::UInt(u) => u.to_string(),
        other => other.as_f64().map(|f| f.to_string()).unwrap_or_default(),
    }
}

/// Action arguments: no unknown names, every `required` present, each value
/// checked like a `~set` value against its `ParamMeta` (type, `enum`, finite).
fn validate_args(
    params: &std::collections::BTreeMap<String, ParamMeta>,
    given: &std::collections::BTreeMap<String, Value>,
) -> Result<()> {
    for (name, v) in given {
        let p = params
            .get(name)
            // the caller's text: at most 64 bytes of it go into the answer
            .ok_or_else(|| {
                LinkError::invalid_parameter(format!(
                    "unknown param {}",
                    wyrm_core::named::shown(name)
                ))
            })?;
        // spec 05 0.2.38: a `null` of an optional parameter is no value to
        // type-check; the action reads it ("cleared" for an `edit` field that
        // can be cleared, "not given" everywhere else). A required one is
        // checked as before (a required `dynamic` takes `null` as a value).
        if p.required != Some(true) && matches!(v, Value::Null) {
            continue;
        }
        let as_meta = NodeMeta {
            ty: p.ty,
            enum_values: p.enum_values.clone(),
            ..Default::default()
        };
        validate_value(&as_meta, v)
            .map_err(|e| LinkError::new(e.status, format!("{name}: {}", e.message)))?;
    }
    for (name, p) in params {
        if p.required == Some(true) && !given.contains_key(name) {
            return Err(LinkError::invalid_parameter(format!("missing {name}")));
        }
    }
    Ok(())
}

/// Type, `enum` and `cfg.min/max` checks before the driver sees a value.
fn validate_value(meta: &NodeMeta, v: &Value) -> Result<()> {
    let ok = match meta.ty {
        Some(TypeCode::Number) => {
            let x = v
                .as_f64()
                .ok_or_else(|| LinkError::invalid_parameter("expected number"))?;
            // NaN compares false both ways: reject non-finite values outright.
            if !x.is_finite() {
                return Err(LinkError::new(Status::OutOfRange, "value must be finite"));
            }
            if let Some(min) = meta.cfg_value("min").filter(|m| m.as_f64().is_some()) {
                // `None` (incomparable) fails closed.
                if num_cmp(v, min).is_none_or(|o| o == Ordering::Less) {
                    return Err(LinkError::new(
                        Status::OutOfRange,
                        format!("value {} < min {}", num_str(v), num_str(min)),
                    ));
                }
            }
            if let Some(max) = meta.cfg_value("max").filter(|m| m.as_f64().is_some()) {
                if num_cmp(v, max).is_none_or(|o| o == Ordering::Greater) {
                    return Err(LinkError::new(
                        Status::OutOfRange,
                        format!("value {} > max {}", num_str(v), num_str(max)),
                    ));
                }
            }
            true
        }
        Some(TypeCode::Enum) => {
            let Value::UInt(i) = v else {
                return Err(LinkError::invalid_parameter("expected enum index"));
            };
            if let Some(values) = &meta.enum_values {
                if *i as usize >= values.len() {
                    return Err(LinkError::new(
                        Status::OutOfRange,
                        "enum index out of range",
                    ));
                }
            }
            true
        }
        Some(TypeCode::String) => matches!(v, Value::Str(_)),
        Some(TypeCode::Bool) => matches!(v, Value::Bool(_)),
        Some(TypeCode::Binary) => matches!(v, Value::Bytes(_)),
        Some(TypeCode::Map) => matches!(v, Value::Map(_)),
        Some(TypeCode::Array) => matches!(v, Value::Array(_)),
        Some(TypeCode::Null) => matches!(v, Value::Null),
        Some(TypeCode::Dynamic) | None => true,
    };
    if ok {
        Ok(())
    } else {
        Err(LinkError::invalid_parameter(
            "value type does not match ~meta.type",
        ))
    }
}

/// A token bound to arguments (claim `args`, spec 04 0.2.14) is good only for the payload whose
/// SHA-256 it names: a human approved those exact arguments (security review AI-1).
fn bound_args(caller: &Caller, payload: &[u8]) -> Result<()> {
    match caller.claims.as_ref().and_then(|c| c.args) {
        Some(h) if h[..] != wyrm_core::hex::sha256(payload)[..] => Err(LinkError::quiet(
            Status::PermissionDenied,
            "the token is bound to other arguments",
        )),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two paths may share a shard. Under the harness's seed these do not:
    /// `read_flood_on_one_key_spares_others` (tests/guards.rs) builds on it.
    #[test]
    fn the_harness_seed_keeps_the_tested_paths_apart() {
        let shard = |path| shard_of(&crate::harness::TEST_SHARD_SEED, path);
        assert_ne!(shard("p"), shard(""));
    }

    #[test]
    fn number_range() {
        let m = NodeMeta::number().cfg("min", -40.0).cfg("max", 120.0);
        assert!(validate_value(&m, &Value::Float(21.0)).is_ok());
        assert!(validate_value(&m, &Value::UInt(21)).is_ok());
        let e = validate_value(&m, &Value::UInt(150)).unwrap_err();
        assert_eq!(e.status, Status::OutOfRange);
        assert_eq!(e.message, "value 150 > max 120");
        assert_eq!(
            validate_value(&m, &Value::Str("x".into()))
                .unwrap_err()
                .status,
            Status::InvalidParameter
        );
    }

    #[test]
    fn non_finite_and_exact_integer_bounds() {
        let m = NodeMeta::number().cfg("min", -40.0).cfg("max", 120.0);
        for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(
                validate_value(&m, &Value::Float(x)).unwrap_err().status,
                Status::OutOfRange
            );
        }
        // NaN bound fails closed
        let m = NodeMeta::number().cfg("max", f64::NAN);
        assert!(validate_value(&m, &Value::Float(1.0)).is_err());
        // 2^53 + 1 is not representable in f64; integer compare stays exact
        let m = NodeMeta::number().cfg("max", Value::UInt(1 << 53));
        assert!(validate_value(&m, &Value::UInt(1 << 53)).is_ok());
        assert_eq!(
            validate_value(&m, &Value::UInt((1 << 53) + 1))
                .unwrap_err()
                .status,
            Status::OutOfRange
        );
    }

    #[test]
    fn action_args() {
        let params: std::collections::BTreeMap<_, _> = [
            (
                "mode".to_owned(),
                ParamMeta::of(TypeCode::Enum)
                    .enum_values(["soft", "hard"])
                    .required(true),
            ),
            ("delay".to_owned(), ParamMeta::of(TypeCode::Number)),
        ]
        .into();
        let args = |kv: &[(&str, Value)]| -> std::collections::BTreeMap<String, Value> {
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect()
        };
        assert!(validate_args(&params, &args(&[("mode", Value::UInt(1))])).is_ok());
        // an unknown name is the caller's text: the refusal repeats 64 bytes of it at most
        let long = "k".repeat(50_000);
        let e = validate_args(
            &params,
            &args(&[("mode", Value::UInt(1)), (long.as_str(), Value::UInt(1))]),
        )
        .unwrap_err();
        assert_eq!(e.message, format!("unknown param {}", "k".repeat(64)));
        let err = |kv: &[(&str, Value)]| validate_args(&params, &args(kv)).unwrap_err().status;
        assert_eq!(err(&[]), Status::InvalidParameter); // missing required
        assert_eq!(err(&[("mode", Value::UInt(2))]), Status::OutOfRange);
        assert_eq!(
            err(&[("mode", Value::from("soft"))]),
            Status::InvalidParameter
        );
        assert_eq!(
            err(&[("mode", Value::UInt(0)), ("delay", Value::Float(f64::NAN))]),
            Status::OutOfRange
        );
        assert_eq!(
            err(&[("mode", Value::UInt(0)), ("extra", Value::Null)]),
            Status::InvalidParameter
        );
        // spec 05 0.2.38: a `null` of an optional parameter passes untyped; a
        // required one is still checked as its type
        assert!(validate_args(
            &params,
            &args(&[("mode", Value::UInt(0)), ("delay", Value::Null)])
        )
        .is_ok());
        let e = validate_args(&params, &args(&[("mode", Value::Null)])).unwrap_err();
        assert_eq!(
            (e.status, e.message.as_str()),
            (Status::InvalidParameter, "mode: expected enum index")
        );
    }

    #[test]
    fn enum_index() {
        let m = NodeMeta::leaf(TypeCode::Enum).enum_values(["a", "b"]);
        assert!(validate_value(&m, &Value::UInt(1)).is_ok());
        assert_eq!(
            validate_value(&m, &Value::UInt(2)).unwrap_err().status,
            Status::OutOfRange
        );
    }
}
