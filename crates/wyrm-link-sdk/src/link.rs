//! The driver contract. A driver does protocol I/O, declares nodes, publishes
//! values and handles `on_set`/`on_invoke`; everything else is the SDK.

use crate::auth::Caller;
use crate::ctx::LinkCtx;
use crate::error::{LinkError, Result};
use std::any::Any;
use std::future::Future;
use std::marker::PhantomData;
use std::pin::Pin;
use std::time::Duration;
use tokio::sync::mpsc;
use wyrm_core::Value;

/// One connector driver. All methods run on a single task (`&mut self`), so
/// calls never overlap. Long-running work (streams, polling) belongs in tasks
/// the driver spawns itself.
///
/// The SDK checks `ptok`, `writable`/`invokable`, `cfg.min/max` and `enum`
/// before calling `on_set`/`on_invoke`, and applies `LinkConfig::driver_timeout`
/// (or `actions.*.timeout_ms`) to each call: a call that runs over is dropped
/// and the requester gets `timeout`.
pub trait Link: Send + Sized + 'static {
    /// Connector type name: `"modbus"`, `"mock"`. Goes to the root `~meta`.
    const NAME: &'static str;
    /// Driver semver. Goes to the root `~meta`.
    const VERSION: &'static str;
    type Config: Send + 'static;

    /// Connect to the device(s) and declare the subtree (profiles first, then
    /// nodes). The queryable is already up; liveliness is set after this
    /// returns `Ok`.
    fn start(cfg: Self::Config, ctx: LinkCtx) -> impl Future<Output = Result<Self>> + Send;

    /// Apply a new config without a restart. `Err` → the host restarts the link.
    fn reconfigure(&mut self, _cfg: Self::Config) -> impl Future<Output = Result<()>> + Send {
        async { Err(LinkError::not_supported("reconfigure")) }
    }

    /// Write `value` to the point at `path`. Already validated and authorized.
    fn on_set(
        &mut self,
        _path: &str,
        _value: Value,
        _who: &Caller,
    ) -> impl Future<Output = Result<()>> + Send {
        async { Err(LinkError::not_supported("set")) }
    }

    /// Run `action` on `path`. Reply through `out`: once for a plain action,
    /// any number of times then [`ReplySink::done`] for a stream. Returning
    /// without a reply answers `ok` with an empty payload.
    fn on_invoke(
        &mut self,
        _path: &str,
        _action: &str,
        _args: Value,
        _who: &Caller,
        _out: ReplySink,
    ) -> impl Future<Output = Result<()>> + Send {
        async { Err(LinkError::not_supported("invoke")) }
    }

    /// Check `action` on `path` as [`Self::on_invoke`] would take it, and do nothing (spec 05
    /// 0.2.33, `~act/<a>?check`): parse the arguments the way the action does and refuse what it
    /// would refuse. Token, level and the arguments against `~meta` are checked by the SDK
    /// already. The default accepts: the SDK's checks are all there is.
    fn on_check(
        &mut self,
        _path: &str,
        _action: &str,
        _args: Value,
        _who: &Caller,
    ) -> impl Future<Output = Result<()>> + Send {
        async { Ok(()) }
    }

    /// The shortest bound on one driver call this link needs with `cfg`. The SDK raises
    /// `LinkConfig::driver_timeout` to it, so a driver whose own calls may take this long is not
    /// answered `timeout` while the call still runs (a portable link: its `call_ms` + 1 s).
    fn call_timeout(_cfg: &Self::Config) -> Option<std::time::Duration> {
        None
    }

    /// An event one of the link's own tasks posted ([`LinkCtx::post`]), run
    /// on the link task in order with sets and invokes, bounded like them by
    /// `LinkConfig::driver_timeout`. The default drops it.
    fn on_event(&mut self, _ev: crate::ctx::LinkEvent) -> impl Future<Output = ()> + Send {
        async {}
    }

    /// The events that waited together in the link task's inbox, in the
    /// order they were posted (at most [`crate::ctx::EVENT_DEPTH`]); the
    /// runtime hands them in one call so a link can do once what a burst
    /// asks of it (one re-plan for many devices). The default runs
    /// [`Link::on_event`] on each.
    fn on_events(&mut self, evs: Vec<crate::ctx::LinkEvent>) -> impl Future<Output = ()> + Send {
        async move {
            for ev in evs {
                self.on_event(ev).await;
            }
        }
    }

    /// Graceful stop: close device connections. Bounded to 10 s by the SDK.
    fn stop(&mut self) -> impl Future<Output = ()> + Send {
        async {}
    }
}

/// A boxed future: whoever awaits it does not know its type.
pub(crate) type Fut<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A link's config with its type erased ([`Link::Config`]).
pub(crate) type Conf = Box<dyn Any + Send>;

/// What a call answers that got the config of another link type. The
/// runtime hands a link only the config its own start took, so no caller
/// sees this.
fn foreign() -> LinkError {
    LinkError::internal("internal: the config of another link type")
}

/// A link type as the runtime takes it: one object. The runtime (the
/// responder, the link task, process mode) is so compiled once for every
/// link, not once per [`Link`] (ADR 0004, amendment 2026-12-19).
pub(crate) trait Kind: Send + Sync + 'static {
    /// [`Link::NAME`].
    fn name(&self) -> &'static str;
    /// [`Link::VERSION`].
    fn version(&self) -> &'static str;
    /// [`Link::call_timeout`].
    fn call_timeout(&self, cfg: &(dyn Any + Send)) -> Option<Duration>;
    /// [`Link::start`].
    fn start(&self, cfg: Conf, ctx: LinkCtx) -> Fut<'static, Result<Box<dyn Running>>>;
}

/// A started link as the runtime holds it: the calls of [`Link`], each
/// future boxed. That is one box per request (a set, an invoke, a batch of
/// events), none per value a link publishes.
pub(crate) trait Running: Send + 'static {
    /// [`Link::reconfigure`].
    fn reconfigure(&mut self, cfg: Conf) -> Fut<'_, Result<()>>;
    /// [`Link::on_set`].
    fn on_set<'a>(
        &'a mut self,
        path: &'a str,
        value: Value,
        who: &'a Caller,
    ) -> Fut<'a, Result<()>>;
    /// [`Link::on_invoke`].
    fn on_invoke<'a>(
        &'a mut self,
        path: &'a str,
        action: &'a str,
        args: Value,
        who: &'a Caller,
        out: ReplySink,
    ) -> Fut<'a, Result<()>>;
    /// [`Link::on_check`].
    fn on_check<'a>(
        &'a mut self,
        path: &'a str,
        action: &'a str,
        args: Value,
        who: &'a Caller,
    ) -> Fut<'a, Result<()>>;
    /// [`Link::on_events`].
    fn on_events(&mut self, evs: Vec<crate::ctx::LinkEvent>) -> Fut<'_, ()>;
    /// [`Link::stop`].
    fn stop(&mut self) -> Fut<'_, ()>;
}

/// The [`Kind`] of link `L`.
pub(crate) fn kind<L: Link>() -> &'static dyn Kind {
    &KindOf::<L>::IT
}

struct KindOf<L>(PhantomData<fn() -> L>);

impl<L: Link> KindOf<L> {
    const IT: Self = KindOf(PhantomData);
}

impl<L: Link> Kind for KindOf<L> {
    fn name(&self) -> &'static str {
        L::NAME
    }

    fn version(&self) -> &'static str {
        L::VERSION
    }

    fn call_timeout(&self, cfg: &(dyn Any + Send)) -> Option<Duration> {
        cfg.downcast_ref::<L::Config>().and_then(L::call_timeout)
    }

    fn start(&self, cfg: Conf, ctx: LinkCtx) -> Fut<'static, Result<Box<dyn Running>>> {
        Box::pin(async move {
            let Ok(cfg) = cfg.downcast::<L::Config>() else {
                return Err(foreign());
            };
            let link: Box<dyn Running> = Box::new(Started(L::start(*cfg, ctx).await?));
            Ok(link)
        })
    }
}

/// Link `L` as a [`Running`].
struct Started<L>(L);

impl<L: Link> Running for Started<L> {
    fn reconfigure(&mut self, cfg: Conf) -> Fut<'_, Result<()>> {
        match cfg.downcast::<L::Config>() {
            Ok(cfg) => Box::pin(self.0.reconfigure(*cfg)),
            Err(_) => Box::pin(std::future::ready(Err(foreign()))),
        }
    }

    fn on_set<'a>(
        &'a mut self,
        path: &'a str,
        value: Value,
        who: &'a Caller,
    ) -> Fut<'a, Result<()>> {
        Box::pin(self.0.on_set(path, value, who))
    }

    fn on_invoke<'a>(
        &'a mut self,
        path: &'a str,
        action: &'a str,
        args: Value,
        who: &'a Caller,
        out: ReplySink,
    ) -> Fut<'a, Result<()>> {
        Box::pin(self.0.on_invoke(path, action, args, who, out))
    }

    fn on_check<'a>(
        &'a mut self,
        path: &'a str,
        action: &'a str,
        args: Value,
        who: &'a Caller,
    ) -> Fut<'a, Result<()>> {
        Box::pin(self.0.on_check(path, action, args, who))
    }

    fn on_events(&mut self, evs: Vec<crate::ctx::LinkEvent>) -> Fut<'_, ()> {
        Box::pin(self.0.on_events(evs))
    }

    fn stop(&mut self) -> Fut<'_, ()> {
        Box::pin(self.0.stop())
    }
}

#[derive(Debug)]
pub(crate) enum SinkItem {
    Value(Value),
    Done(Option<Value>),
    Error(LinkError),
}

/// Reply channel of one `invoke`. Cheap to clone and `Send + 'static`, so a
/// driver can move it into a task for streaming actions.
#[derive(Debug, Clone)]
pub struct ReplySink {
    tx: mpsc::Sender<SinkItem>,
    since: tokio::time::Instant,
}

impl ReplySink {
    pub(crate) fn new(capacity: usize) -> (Self, mpsc::Receiver<SinkItem>) {
        let (tx, rx) = mpsc::channel(capacity);
        let since = tokio::time::Instant::now();
        (Self { tx, since }, rx)
    }

    /// When the SDK took the request: its bound on the call (`timeout_ms` or
    /// `LinkConfig::driver_timeout`) counts from here, the wait in the
    /// driver's queue included.
    pub fn since(&self) -> tokio::time::Instant {
        self.since
    }

    /// Send one result (plain action) or one stream element. Waits when the
    /// requester is slow; `Err` when the request is gone (stop streaming).
    pub async fn reply(&self, v: impl Into<Value>) -> Result<()> {
        self.send(SinkItem::Value(v.into())).await
    }

    /// End a stream, optionally with a final element.
    pub async fn done(self, last: Option<Value>) -> Result<()> {
        self.send(SinkItem::Done(last)).await
    }

    /// End the request with an error status.
    pub async fn error(self, e: LinkError) -> Result<()> {
        self.send(SinkItem::Error(e)).await
    }

    /// `true` once the requester side is gone.
    pub fn is_closed(&self) -> bool {
        self.tx.is_closed()
    }

    async fn send(&self, item: SinkItem) -> Result<()> {
        self.tx
            .send(item)
            .await
            .map_err(|_| LinkError::new(wyrm_core::Status::Closed, "request closed"))
    }
}
