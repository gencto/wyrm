//! The driver as the framework sees it: one object, no type parameter.
//!
//! The framework is compiled once for every driver. Its tree, tasks and
//! actions take the driver as [`Erased`], a node's config as [`Cfg`], the
//! open connection as [`Port`] and a poll plan as [`Plan`]. Only [`Shim`]
//! knows the driver's types: each of its functions casts what it got and
//! calls the [`Driver`] function of that name. A build with twenty drivers
//! so has one framework and twenty shims (ADR 0004, amendment 2026-12-19).
//!
//! A driver's futures are boxed here, one per operation (an open, a ping,
//! a poll of a group, a write, an action): never one per sample.
//!
//! A framework hands its driver only what that driver parsed, opened or
//! planned, so a cast in [`Shim`] always finds its type. Were a value of
//! another driver to get there, the call answers as a driver that knows
//! nothing of the node: an error, or what the hook answers by default.
//!
//! [`Shim`] is one way to be an [`Erased`]. The other is a driver that runs
//! in a WebAssembly component (ADR 0086, `links/wasm`): it implements
//! [`Erased`] itself and runs on [`DynFramework`]. This module is public for
//! it alone; a driver implements [`Driver`].

use super::*;
use std::any::Any;
use std::marker::PhantomData;

/// A driver's future, boxed: the framework does not know its type.
pub use crate::link::Fut;

/// The open connection ([`Driver::Transport`]).
pub type Port = dyn Any + Send;

/// A poll plan ([`Driver::Plan`]).
pub type Plan = dyn Any + Send + Sync;

/// The driver of a framework.
pub type Drv = &'static dyn Erased;

/// A valid config of one node: a [`Driver::Conn`], [`Driver::Dev`] or
/// [`Driver::Point`].
pub trait Cfg: Any + Send + Sync {
    /// [`Params::kind`].
    fn kind(&self) -> &'static str;
    /// [`Params::to_value`].
    fn to_value(&self) -> Value;
    /// [`Params::public_map`].
    fn public_map(&self) -> Map;
    /// `other` has the same type and is equal.
    fn same(&self, other: &dyn Cfg) -> bool;
}

/// A config as the tree and a running plan share it.
pub type CfgRef = Arc<dyn Cfg>;

impl<P: Params> Cfg for P {
    fn kind(&self) -> &'static str {
        Params::kind(self)
    }

    fn to_value(&self) -> Value {
        Params::to_value(self)
    }

    fn public_map(&self) -> Map {
        Params::public_map(self)
    }

    fn same(&self, other: &dyn Cfg) -> bool {
        cast::<P>(other) == Some(self)
    }
}

/// `c` as the params type `T` it was parsed into.
fn cast<T: 'static>(c: &dyn Cfg) -> Option<&T> {
    let c: &dyn Any = c;
    c.downcast_ref()
}

/// Why [`Lvl::parse`] gives no config.
#[derive(Debug, Clone)]
pub enum Refused {
    /// The config is wrong: a stored node with it is shown as failed.
    Config(LinkError),
    /// The driver (a component) did not answer. It says nothing of the
    /// config, so it is never kept as a node's error: the load or the action
    /// fails as a whole.
    NoAnswer(LinkError),
}

impl From<LinkError> for Refused {
    fn from(e: LinkError) -> Self {
        Self::Config(e)
    }
}

impl From<Refused> for LinkError {
    fn from(r: Refused) -> Self {
        match r {
            Refused::Config(e) | Refused::NoAnswer(e) => e,
        }
    }
}

/// The params type of one level, without its values: what the framework
/// asks of [`Driver::Conn`], [`Driver::Dev`] and [`Driver::Point`].
pub trait Lvl: Send + Sync + 'static {
    /// [`Params::kinds`].
    fn kinds(&self) -> Vec<Kind>;
    /// [`Params::kind_schema`].
    fn kind_schema(&self, kind: &str) -> Result<Vec<ParamSpec>>;
    /// [`Params::from_kind_value`].
    fn parse(&self, kind: &str, v: &Value) -> std::result::Result<CfgRef, Refused>;
    /// [`all_secret_names`].
    fn all_secret_names(&self) -> Vec<&'static str>;
    /// The nodes with these stored params ([`params_of`]) are parsed next,
    /// each with [`Lvl::parse`], and then [`Lvl::settle`] is called. A level
    /// for which a check costs a call of a component makes them in one here.
    fn prepare(&self, _raw: &mut dyn Iterator<Item = &Value>) {}
    /// The nodes of [`Lvl::prepare`] are parsed.
    fn settle(&self) {}
}

struct LvlOf<P>(PhantomData<fn() -> P>);

impl<P: Params> LvlOf<P> {
    const IT: Self = LvlOf(PhantomData);
}

impl<P: Params> Lvl for LvlOf<P> {
    fn kinds(&self) -> Vec<Kind> {
        P::kinds()
    }

    fn kind_schema(&self, kind: &str) -> Result<Vec<ParamSpec>> {
        P::kind_schema(kind)
    }

    fn parse(&self, kind: &str, v: &Value) -> std::result::Result<CfgRef, Refused> {
        let cfg: CfgRef = Arc::new(P::from_kind_value(kind, v)?);
        Ok(cfg)
    }

    fn all_secret_names(&self) -> Vec<&'static str> {
        all_secret_names::<P>()
    }
}

/// [`Target`] with the configs as the framework holds them.
#[derive(Clone, Copy)]
pub enum Aim<'a> {
    Connection,
    Device {
        id: &'a str,
        dev: &'a dyn Cfg,
    },
    Point {
        device: &'a str,
        dev: &'a dyn Cfg,
        id: &'a str,
        point: &'a dyn Cfg,
    },
}

/// [`Served`] with the configs as the framework holds them.
pub struct ServedDev<'a> {
    pub name: &'a str,
    pub dev: &'a dyn Cfg,
    pub points: &'a BTreeMap<PointId, CfgRef>,
}

/// A device that came ([`Driver::arrivals`]).
pub type Came = super::super::Arrival<CfgRef>;

/// Whether a connection has a device of a name.
pub type Known<'a> = &'a (dyn Fn(&str) -> bool + Send + Sync);

/// The actions a driver declares somewhere.
pub type Actions = Vec<(&'static str, ActionMeta)>;

/// A [`Driver`] behind one object: every function and constant of the
/// trait, the configs, transport and plan with their types erased.
pub trait Erased: Send + Sync + 'static {
    /// [`Driver::NAME`].
    fn name(&self) -> &'static str;
    /// [`Driver::RESCAN`].
    fn rescan(&self) -> Option<&'static str>;
    /// [`Driver::DIAGNOSTICS`].
    fn diagnostics(&self) -> bool;
    /// [`Driver::DIAG_EXTRA`].
    fn diag_extra(&self) -> &'static [&'static str];
    /// [`Driver::FOLDERS`].
    fn folders(&self) -> bool;
    /// The stored tree has a text of a connection also where it is the default of its param. Else
    /// it is left out, and is the default of the version that loads the tree. An address marked
    /// with `reach` is always left out: a default is no address that a person entered, also after
    /// an update.
    fn stores_defaults(&self) -> bool {
        true
    }
    /// [`Erased::open`] does not open the address of a connection whose params came with an
    /// import. Then an `edit` that enters them opens the connection again, also when nothing
    /// changed. A native driver opens what its params say, so such an edit restarts nothing.
    fn reads_imported(&self) -> bool {
        false
    }
    /// [`Driver::STALE_WHILE_WAITING`].
    fn stale_while_waiting(&self) -> bool;
    fn stale_misses(&self) -> u32;
    /// [`Driver::Conn`].
    fn conn(&self) -> &'static dyn Lvl;
    /// [`Driver::Dev`].
    fn dev(&self) -> &'static dyn Lvl;
    /// [`Driver::Point`].
    fn point(&self) -> &'static dyn Lvl;

    fn choices(&self, param: &str) -> Vec<String>;
    fn actions(&self, level: Level, kind: &str) -> Actions;
    fn server_actions(&self, level: Level, kind: &str) -> Actions;
    fn point_actions(&self, point: &dyn Cfg) -> Actions;
    fn root_imports(&self) -> Actions;
    fn convert(&self, action: &str, args: &Value) -> Result<Converted>;
    fn device_imports(&self) -> Actions;
    fn convert_folder(&self, action: &str, args: &Value) -> Result<FolderImport>;
    fn reads_folder(&self, action: &str) -> bool;

    fn point_meta(&self, point: &dyn Cfg) -> NodeMeta;
    fn poll_period(&self, point: &dyn Cfg) -> Duration;
    fn ping_period(&self, dev: &dyn Cfg) -> Option<Duration>;
    fn io_timeout(&self, conn: &dyn Cfg) -> Duration;
    fn poll_timeout(&self, conn: &dyn Cfg, plan: &Plan) -> Duration;
    fn write_timeout(&self, conn: &dyn Cfg, point: &dyn Cfg) -> Duration;
    fn read_back_on_error(&self, dev: &dyn Cfg) -> bool;
    fn republish(&self, dev: &dyn Cfg) -> Option<Duration>;
    fn is_server(&self, conn: &dyn Cfg) -> bool;
    fn listens(&self, conn: &dyn Cfg) -> bool;
    fn max_devices(&self, conn: &dyn Cfg) -> usize;

    /// [`Driver::plan`] for the points `(id, config)`.
    fn plan(&self, dev: &dyn Cfg, points: &[(&str, &dyn Cfg)]) -> Arc<Plan>;
    /// `imported`: the params came with an import, and nobody has entered them since. An address
    /// in them grants nothing to a driver that is not trusted. A native driver is.
    fn open<'a>(
        &self,
        conn: &'a dyn Cfg,
        imported: bool,
    ) -> Fut<'a, std::result::Result<Box<Port>, DriverError>>;
    fn ping<'a>(
        &self,
        t: &'a mut Port,
        dev: &'a dyn Cfg,
    ) -> Fut<'a, std::result::Result<(), DriverError>>;
    fn poll_readings<'a>(
        &self,
        t: &'a mut Port,
        dev: &'a dyn Cfg,
        plan: &'a Plan,
    ) -> Fut<'a, Vec<Reading>>;
    fn write<'a>(
        &self,
        t: &'a mut Port,
        dev: &'a dyn Cfg,
        id: &'a str,
        point: &'a dyn Cfg,
        v: &'a Value,
    ) -> Fut<'a, std::result::Result<(), DriverError>>;
    fn invoke<'a>(
        &self,
        t: &'a mut Port,
        conn: &'a dyn Cfg,
        target: Aim<'a>,
        action: &'a str,
        args: &'a Value,
    ) -> Fut<'a, Result<Value>>;
    fn invoke_later(
        &self,
        t: &mut Port,
        conn: &dyn Cfg,
        target: Aim<'_>,
        action: &str,
        args: &Value,
    ) -> Option<Later>;
    fn remote<'a>(&self, t: &'a mut Port) -> Fut<'a, std::result::Result<(), DriverError>>;
    /// `known`: a device of that name is there already. A driver whose
    /// config of a device costs a call does not read it for such a one.
    fn arrivals<'a>(
        &self,
        t: &'a mut Port,
        known: Known<'a>,
    ) -> Fut<'a, std::result::Result<Came, DriverError>>;
    fn apply_remote(&self, t: &mut Port, since: tokio::time::Instant) -> Remote;
    fn take_changed(&self, t: &mut Port) -> Vec<Changed>;
    fn take_outcomes(&self, t: &mut Port) -> Vec<Outcome>;
    fn serve(&self, t: &mut Port, devs: &[ServedDev<'_>]) -> Vec<(String, String)>;
    fn status_note(&self, t: &Port) -> Option<String>;
    /// The driver has work on `t` between two operations that runs only
    /// while [`Erased::arrivals`] is waited for, on a connection that does
    /// not listen too: the tasks of a component. A native driver's run on
    /// their own.
    fn has_background(&self, _t: &Port) -> bool {
        false
    }
}

/// The [`Erased`] of driver `D`.
pub(super) fn erased<D: Driver>() -> Drv {
    &Shim::<D>::IT
}

/// What a call answers that got a value of another driver (see the module).
const FOREIGN: &str = "internal: a value of another driver";

fn foreign() -> DriverError {
    DriverError::Transport(FOREIGN.into())
}

/// A future that is ready with `v`.
fn ready<'a, T: Send + 'a>(v: T) -> Fut<'a, T> {
    Box::pin(std::future::ready(v))
}

pub(super) struct Shim<D>(PhantomData<fn() -> D>);

impl<D: Driver> Shim<D> {
    const IT: Self = Shim(PhantomData);

    fn port(t: &mut Port) -> Option<&mut D::Transport> {
        t.downcast_mut()
    }

    fn target<'a>(aim: Aim<'a>) -> Option<Target<'a, D>> {
        Some(match aim {
            Aim::Connection => Target::Connection,
            Aim::Device { id, dev } => Target::Device {
                id,
                dev: cast(dev)?,
            },
            Aim::Point {
                device,
                dev,
                id,
                point,
            } => Target::Point {
                device,
                dev: cast(dev)?,
                id,
                point: cast(point)?,
            },
        })
    }
}

/// A device of a server with its points typed: what a [`Served`] borrows.
struct Typed<'a, D: Driver> {
    name: &'a str,
    dev: &'a D::Dev,
    points: BTreeMap<PointId, D::Point>,
}

impl<D: Driver> Erased for Shim<D> {
    fn name(&self) -> &'static str {
        D::NAME
    }

    fn rescan(&self) -> Option<&'static str> {
        D::RESCAN
    }

    fn diagnostics(&self) -> bool {
        D::DIAGNOSTICS
    }

    fn diag_extra(&self) -> &'static [&'static str] {
        D::DIAG_EXTRA.names()
    }

    fn folders(&self) -> bool {
        D::FOLDERS
    }

    fn stale_while_waiting(&self) -> bool {
        D::STALE_WHILE_WAITING
    }

    fn stale_misses(&self) -> u32 {
        D::stale_misses()
    }

    fn conn(&self) -> &'static dyn Lvl {
        &LvlOf::<D::Conn>::IT
    }

    fn dev(&self) -> &'static dyn Lvl {
        &LvlOf::<D::Dev>::IT
    }

    fn point(&self) -> &'static dyn Lvl {
        &LvlOf::<D::Point>::IT
    }

    fn choices(&self, param: &str) -> Vec<String> {
        D::choices(param)
    }

    fn actions(&self, level: Level, kind: &str) -> Actions {
        D::actions(level, kind)
    }

    fn server_actions(&self, level: Level, kind: &str) -> Actions {
        D::server_actions(level, kind)
    }

    fn point_actions(&self, point: &dyn Cfg) -> Actions {
        cast(point).map(D::point_actions).unwrap_or_default()
    }

    fn root_imports(&self) -> Actions {
        D::root_imports()
    }

    fn convert(&self, action: &str, args: &Value) -> Result<Converted> {
        D::convert(action, args)
    }

    fn device_imports(&self) -> Actions {
        D::device_imports()
    }

    fn convert_folder(&self, action: &str, args: &Value) -> Result<FolderImport> {
        D::convert_folder(action, args)
    }

    fn reads_folder(&self, action: &str) -> bool {
        D::reads_folder(action)
    }

    fn point_meta(&self, point: &dyn Cfg) -> NodeMeta {
        match cast(point) {
            Some(p) => D::point_meta(p),
            None => NodeMeta::leaf(TypeCode::Dynamic),
        }
    }

    fn poll_period(&self, point: &dyn Cfg) -> Duration {
        cast(point).map_or(Duration::from_secs(1), D::poll_period)
    }

    fn ping_period(&self, dev: &dyn Cfg) -> Option<Duration> {
        cast(dev).and_then(D::ping_period)
    }

    fn io_timeout(&self, conn: &dyn Cfg) -> Duration {
        cast(conn).map_or(Duration::from_secs(2), D::io_timeout)
    }

    fn poll_timeout(&self, conn: &dyn Cfg, plan: &Plan) -> Duration {
        match (cast(conn), plan.downcast_ref()) {
            (Some(c), Some(p)) => D::poll_timeout(c, p),
            _ => Duration::from_secs(2),
        }
    }

    fn write_timeout(&self, conn: &dyn Cfg, point: &dyn Cfg) -> Duration {
        match (cast(conn), cast(point)) {
            (Some(c), Some(p)) => D::write_timeout(c, p),
            _ => Duration::from_secs(2),
        }
    }

    fn read_back_on_error(&self, dev: &dyn Cfg) -> bool {
        cast(dev).is_some_and(D::read_back_on_error)
    }

    fn republish(&self, dev: &dyn Cfg) -> Option<Duration> {
        cast(dev).and_then(D::republish)
    }

    fn is_server(&self, conn: &dyn Cfg) -> bool {
        cast(conn).is_some_and(D::is_server)
    }

    fn listens(&self, conn: &dyn Cfg) -> bool {
        cast(conn).is_some_and(D::listens)
    }

    fn max_devices(&self, conn: &dyn Cfg) -> usize {
        cast(conn).map_or(0, D::max_devices)
    }

    fn plan(&self, dev: &dyn Cfg, points: &[(&str, &dyn Cfg)]) -> Arc<Plan> {
        let Some(dev) = cast(dev) else {
            return Arc::new(());
        };
        let points: Vec<(PointId, D::Point)> = points
            .iter()
            .filter_map(|(id, p)| Some(((*id).to_owned(), cast::<D::Point>(*p)?.clone())))
            .collect();
        Arc::new(D::plan(dev, &points))
    }

    fn open<'a>(
        &self,
        conn: &'a dyn Cfg,
        _imported: bool,
    ) -> Fut<'a, std::result::Result<Box<Port>, DriverError>> {
        let Some(conn) = cast::<D::Conn>(conn) else {
            return ready(Err(foreign()));
        };
        Box::pin(async move {
            let t: Box<Port> = Box::new(D::open(conn).await?);
            Ok(t)
        })
    }

    fn ping<'a>(
        &self,
        t: &'a mut Port,
        dev: &'a dyn Cfg,
    ) -> Fut<'a, std::result::Result<(), DriverError>> {
        match (Self::port(t), cast(dev)) {
            (Some(t), Some(dev)) => Box::pin(D::ping(t, dev)),
            _ => ready(Err(foreign())),
        }
    }

    fn poll_readings<'a>(
        &self,
        t: &'a mut Port,
        dev: &'a dyn Cfg,
        plan: &'a Plan,
    ) -> Fut<'a, Vec<Reading>> {
        match (Self::port(t), cast(dev), plan.downcast_ref()) {
            (Some(t), Some(dev), Some(plan)) => Box::pin(D::poll_readings(t, dev, plan)),
            _ => ready(vec![Reading::untimed(PointId::new(), Err(foreign()))]),
        }
    }

    fn write<'a>(
        &self,
        t: &'a mut Port,
        dev: &'a dyn Cfg,
        id: &'a str,
        point: &'a dyn Cfg,
        v: &'a Value,
    ) -> Fut<'a, std::result::Result<(), DriverError>> {
        match (Self::port(t), cast(dev), cast(point)) {
            (Some(t), Some(dev), Some(point)) => Box::pin(D::write(t, dev, id, point, v)),
            _ => ready(Err(foreign())),
        }
    }

    fn invoke<'a>(
        &self,
        t: &'a mut Port,
        conn: &'a dyn Cfg,
        target: Aim<'a>,
        action: &'a str,
        args: &'a Value,
    ) -> Fut<'a, Result<Value>> {
        match (Self::port(t), cast(conn), Self::target(target)) {
            (Some(t), Some(conn), Some(target)) => {
                Box::pin(D::invoke(t, conn, target, action, args))
            }
            _ => ready(Err(LinkError::internal(FOREIGN))),
        }
    }

    fn invoke_later(
        &self,
        t: &mut Port,
        conn: &dyn Cfg,
        target: Aim<'_>,
        action: &str,
        args: &Value,
    ) -> Option<Later> {
        D::invoke_later(
            Self::port(t)?,
            cast(conn)?,
            Self::target(target)?,
            action,
            args,
        )
    }

    fn remote<'a>(&self, t: &'a mut Port) -> Fut<'a, std::result::Result<(), DriverError>> {
        match Self::port(t) {
            Some(t) => Box::pin(D::remote(t)),
            None => ready(Err(foreign())),
        }
    }

    fn arrivals<'a>(
        &self,
        t: &'a mut Port,
        _known: Known<'a>,
    ) -> Fut<'a, std::result::Result<Came, DriverError>> {
        let Some(t) = Self::port(t) else {
            return ready(Err(foreign()));
        };
        Box::pin(async move {
            let a = D::arrivals(t).await?;
            let dev: CfgRef = Arc::new(a.dev);
            Ok(Came {
                name: a.name,
                dev,
                display: a.display,
            })
        })
    }

    fn apply_remote(&self, t: &mut Port, since: tokio::time::Instant) -> Remote {
        match Self::port(t) {
            Some(t) => D::apply_remote(t, since),
            None => Remote {
                dev: None,
                done: None,
            },
        }
    }

    fn take_changed(&self, t: &mut Port) -> Vec<Changed> {
        Self::port(t).map(D::take_changed).unwrap_or_default()
    }

    fn take_outcomes(&self, t: &mut Port) -> Vec<Outcome> {
        Self::port(t).map(D::take_outcomes).unwrap_or_default()
    }

    fn serve(&self, t: &mut Port, devs: &[ServedDev<'_>]) -> Vec<(String, String)> {
        let Some(t) = Self::port(t) else {
            return Vec::new();
        };
        // The points of each device with their type, as `Served` shows them.
        let typed: Vec<Typed<'_, D>> = devs
            .iter()
            .filter_map(|d| {
                let points = d
                    .points
                    .iter()
                    .filter_map(|(id, p)| Some((id.clone(), cast::<D::Point>(&**p)?.clone())))
                    .collect();
                Some(Typed {
                    name: d.name,
                    dev: cast(d.dev)?,
                    points,
                })
            })
            .collect();
        let served: Vec<Served<'_, D>> = typed
            .iter()
            .map(|d| Served {
                name: d.name,
                dev: d.dev,
                points: &d.points,
            })
            .collect();
        D::serve(t, &served)
    }

    fn status_note(&self, t: &Port) -> Option<String> {
        t.downcast_ref().and_then(D::status_note)
    }
}
