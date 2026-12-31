//! A component as an [`Erased`] driver of the framework.

use super::conn::{HostPort, Plan as HostPlan, Worker};
use super::env::{config_wire, Env, Facts};
use super::net::{peers, port_of, Grants};
use std::any::Any;
use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use wyrm_core::{NodeMeta, TypeCode, Value};
use wyrm_driver_api::wire::{self, Tier};
use wyrm_link_sdk::driver::erased::{
    Actions, Aim, Came, Cfg, CfgRef, Drv, Erased, Fut, Known, Lvl, Plan, Port, Refused, ServedDev,
};
use wyrm_link_sdk::driver::framework::params_of;
use wyrm_link_sdk::driver::params::{normalize, Kind, ParamSpec, Reach};
use wyrm_link_sdk::driver::{
    Changed, Converted, DriverError, FolderImport, Later, Level, Outcome, Reading, Remote,
};
use wyrm_link_sdk::{LinkError, Result};

/// The longest operation the host lets run: an action of a driver.
pub const ACTION_CAP: Duration = Duration::from_secs(3600);
/// The longest of any other operation. The driver's own bound (`poll_timeout`, `write_timeout`)
/// is applied by the component.
pub const CAP: Duration = Duration::from_secs(600);

/// The driver object of a link. The framework wants it for the life of the process
/// (`&'static dyn Erased`), so it is made once, and the next link takes it ([`Lease`]). What a
/// component costs is in [`Env`], which goes with its link.
pub struct Shim {
    env: &'static Current,
    conn: &'static HostLvl,
    dev: &'static HostLvl,
    point: &'static HostLvl,
}

type Current = RwLock<Option<Arc<Env>>>;

static FREE: Mutex<Vec<&'static Shim>> = Mutex::new(Vec::new());

/// A [`Shim`] in use.
pub struct Lease {
    shim: &'static Shim,
    stopped: bool,
}

impl Lease {
    pub fn new(env: Arc<Env>) -> Self {
        let lease = Self::take();
        lease.shim.set(Some(env));
        lease
    }

    fn take() -> Self {
        let free = FREE.lock().unwrap_or_else(|p| p.into_inner()).pop();
        let shim = free.unwrap_or_else(|| {
            let env: &'static Current = Box::leak(Box::default());
            let lvl = |tier| -> &'static HostLvl { Box::leak(Box::new(HostLvl { env, tier })) };
            Box::leak(Box::new(Shim {
                env,
                conn: lvl(Tier::Conn),
                dev: lvl(Tier::Dev),
                point: lvl(Tier::Point),
            }))
        });
        Self {
            shim,
            stopped: false,
        }
    }

    pub fn driver(&self) -> Drv {
        self.shim
    }

    /// The framework stopped. `joined`: none of its tasks has the driver any more. When one may,
    /// no other link gets this object.
    pub fn stopped(&mut self, joined: bool) {
        self.stopped = joined;
    }

    pub fn end(mut self) {
        self.stopped = true;
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.shim.set(None);
        // A framework that was dropped and not stopped may still have a task on its way out:
        // that object is not given to another link.
        if self.stopped {
            FREE.lock()
                .unwrap_or_else(|p| p.into_inner())
                .push(self.shim);
        }
    }
}

fn current(env: &Current) -> Option<Arc<Env>> {
    env.read().unwrap_or_else(|p| p.into_inner()).clone()
}

/// What a call answers after its link is gone.
const GONE: &str = "component: the link stopped";

impl Shim {
    fn set(&self, env: Option<Arc<Env>>) {
        *self.env.write().unwrap_or_else(|p| p.into_inner()) = env;
    }

    fn table<T>(&self, f: impl FnOnce(&super::env::Table) -> T, gone: T) -> T {
        match current(self.env) {
            Some(e) => f(&e.table),
            None => gone,
        }
    }
}

// ---------- configs ----------

/// A config that the component has checked.
pub struct HostCfg {
    env: Arc<Env>,
    tier: Tier,
    kind: &'static str,
    /// Every param of the kind, defaults filled in.
    params: BTreeMap<String, Value>,
    /// `kind` and `params` as the component reads them.
    wire: Arc<[u8]>,
    facts: Arc<Facts>,
    /// Of a connection: its instance, kept from one open to the next.
    worker: Mutex<Option<Arc<Worker>>>,
}

impl HostCfg {
    fn schema(&self) -> &[ParamSpec] {
        self.env
            .table
            .kinds(self.tier)
            .iter()
            .find(|k| k.id == self.kind)
            .map(|k| k.schema.as_slice())
            .unwrap_or_default()
    }

    /// The thread of the connection, a new one when the last has ended.
    fn worker(&self) -> std::result::Result<Arc<Worker>, DriverError> {
        let mut w = self.worker.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(w) = w.as_ref().filter(|w| w.is_alive()) {
            return Ok(w.clone());
        }
        let new = Worker::start(self.env.clone())?;
        *w = Some(new.clone());
        Ok(new)
    }
}

impl Cfg for HostCfg {
    fn kind(&self) -> &'static str {
        self.kind
    }

    fn to_value(&self) -> Value {
        Value::Map(self.params.clone())
    }

    fn public_map(&self) -> BTreeMap<String, Value> {
        let mut m = self.params.clone();
        for s in self.schema().iter().filter(|s| s.secret) {
            m.remove(s.name);
        }
        m
    }

    fn same(&self, other: &dyn Cfg) -> bool {
        cast(other)
            .is_some_and(|o| self.tier == o.tier && self.kind == o.kind && self.params == o.params)
    }
}

fn cast(c: &dyn Cfg) -> Option<&HostCfg> {
    let c: &dyn Any = c;
    c.downcast_ref()
}

struct HostLvl {
    env: &'static Current,
    tier: Tier,
}

impl HostLvl {
    fn env(&self) -> Result<Arc<Env>> {
        current(self.env).ok_or_else(|| LinkError::internal(GONE))
    }
}

/// `v` for a node of `kind` (`""`: the first): the kind, and its params with the defaults.
fn normal(
    env: &Env,
    tier: Tier,
    kind: &str,
    v: &Value,
) -> Result<(&'static str, BTreeMap<String, Value>)> {
    normal_in(env.table.kinds(tier), kind, v).map(|(k, params)| (k.id, params))
}

/// [`normal`] for one of `kinds`.
pub(super) fn normal_in<'a>(
    kinds: &'a [Kind],
    kind: &str,
    v: &Value,
) -> Result<(&'a Kind, BTreeMap<String, Value>)> {
    let k = match kind {
        "" => kinds.first(),
        _ => kinds.iter().find(|k| k.id == kind),
    }
    .ok_or_else(|| LinkError::invalid_parameter(format!("kind: unknown {kind:?}")))?;
    Ok((k, normalize(&k.schema, v)?))
}

/// Run `f`, which calls the component and blocks, from a task of the framework: the other tasks of
/// this worker go to another one first. A runtime of one thread (a test) has no other.
fn off_worker<R>(f: impl FnOnce() -> R) -> R {
    use tokio::runtime::{Handle, RuntimeFlavor};
    match Handle::try_current().map(|h| h.runtime_flavor()) {
        Ok(RuntimeFlavor::MultiThread) => tokio::task::block_in_place(f),
        _ => f(),
    }
}

/// The config of a node. It may call the component: not on an async worker.
pub(super) fn parse(
    env: Arc<Env>,
    tier: Tier,
    kind: &str,
    v: &Value,
) -> std::result::Result<CfgRef, Refused> {
    let (kind, params) = normal(&env, tier, kind, v)?;
    let wire = config_wire(kind, &params);
    let facts = match env.prepared(tier, &wire) {
        Some(v) => v?,
        None => off_worker(|| env.check(tier, &wire))?,
    };
    Ok(Arc::new(HostCfg {
        env,
        tier,
        kind,
        params,
        wire: wire.into(),
        facts,
        worker: Mutex::new(None),
    }))
}

impl Lvl for HostLvl {
    fn kinds(&self) -> Vec<Kind> {
        self.env()
            .map(|e| e.table.kinds(self.tier).to_vec())
            .unwrap_or_default()
    }

    fn kind_schema(&self, kind: &str) -> Result<Vec<ParamSpec>> {
        let env = self.env()?;
        let kinds = env.table.kinds(self.tier);
        match kind {
            "" => Ok(kinds.first().map(|k| k.schema.clone()).unwrap_or_default()),
            _ => kinds
                .iter()
                .find(|k| k.id == kind)
                .map(|k| k.schema.clone())
                .ok_or_else(|| LinkError::invalid_parameter(format!("kind: unknown {kind:?}"))),
        }
    }

    fn parse(&self, kind: &str, v: &Value) -> std::result::Result<CfgRef, Refused> {
        parse(self.env()?, self.tier, kind, v)
    }

    fn all_secret_names(&self) -> Vec<&'static str> {
        let mut names: Vec<&'static str> = self
            .kinds()
            .into_iter()
            .flat_map(|k| k.schema)
            .filter(|s| s.secret)
            .map(|s| s.name)
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    }

    fn prepare(&self, raw: &mut dyn Iterator<Item = &Value>) {
        let Ok(env) = self.env() else {
            return;
        };
        // One that does not fit the schema is refused when it is parsed.
        let wires: HashSet<Vec<u8>> = raw
            .filter_map(|v| {
                let (_, kind, params) = params_of(self, v);
                let (kind, params) = normal(&env, self.tier, &kind, &params).ok()?;
                Some(config_wire(kind, &params))
            })
            .collect();
        if !wires.is_empty() {
            off_worker(|| env.prepare(self.tier, wires));
        }
    }

    fn settle(&self) {
        if let Ok(env) = self.env() {
            env.settle();
        }
    }
}

// ---------- the driver ----------

/// What a call answers that got a config of another driver.
fn foreign() -> DriverError {
    DriverError::Transport("internal: a value of another driver".into())
}

fn ready<'a, T: Send + 'a>(v: T) -> Fut<'a, T> {
    Box::pin(std::future::ready(v))
}

fn port(t: &mut Port) -> Option<&mut HostPort> {
    t.downcast_mut()
}

/// What the params of a connection grant it beside the lists of its link. `imported`: nobody typed
/// them: the text of an import did, or the component itself.
fn grants(
    env: &Env,
    schema: &[ParamSpec],
    params: &BTreeMap<String, Value>,
    imported: bool,
) -> std::result::Result<Grants, DriverError> {
    let mut peers = peers(schema, params);
    let no = |what: &str, address: &str, list| {
        DriverError::Transport(format!(
            "{what} came with an import: enter the {address} with edit, or add it to the link's \
             {list}"
        ))
    };
    if imported {
        if let Some(p) = peers.iter().find(|p| !env.may_reach(p)) {
            return Err(no(&p.to_string(), "address", "net"));
        }
        peers.clear();
    }
    let port = match port_of(schema, params) {
        Some((path, entered)) if !env.has_port(&path) => match (imported, entered) {
            (true, _) => return Err(no(&path, "path", "serial")),
            // a default: the component is refused when it opens the port
            (false, false) => None,
            (false, true) => Some(path),
        },
        listed => listed.map(|(path, _)| path),
    };
    Ok(Grants { peers, port })
}

fn wire_of(c: &dyn Cfg) -> Option<Arc<[u8]>> {
    cast(c).map(|c| c.wire.clone())
}

impl Erased for Shim {
    fn name(&self) -> &'static str {
        self.table(|t| t.name, "driver")
    }

    fn rescan(&self) -> Option<&'static str> {
        self.table(|t| t.rescan, None)
    }

    fn diagnostics(&self) -> bool {
        self.table(|t| t.diagnostics, false)
    }

    fn diag_extra(&self) -> &'static [&'static str] {
        self.table(|t| t.diag_extra, &[])
    }

    /// A later version may mark another param as an address.
    fn stores_defaults(&self) -> bool {
        false
    }

    /// An imported address is no grant ([`Self::open`]).
    fn reads_imported(&self) -> bool {
        true
    }

    fn folders(&self) -> bool {
        self.table(|t| t.folders, false)
    }

    fn stale_while_waiting(&self) -> bool {
        self.table(|t| t.stale_while_waiting, false)
    }

    fn stale_misses(&self) -> u32 {
        self.table(|t| t.stale_misses, 1)
    }

    fn conn(&self) -> &'static dyn Lvl {
        self.conn
    }

    fn dev(&self) -> &'static dyn Lvl {
        self.dev
    }

    fn point(&self) -> &'static dyn Lvl {
        self.point
    }

    /// The world has no call for it. The host lists its own serial ports, for a name that is a
    /// serial port in each kind of connection that has it.
    fn choices(&self, param: &str) -> Vec<String> {
        let serial = self.table(
            |t| {
                let kinds = t.kinds(Tier::Conn).iter().flat_map(|k| &k.schema);
                let mut named = kinds.filter(|s| s.name == param).peekable();
                named.peek().is_some() && named.all(|s| s.reach == Some(Reach::Serial))
            },
            false,
        );
        match serial {
            true => wyrm_link_portable::io::serial_devices(),
            false => Vec::new(),
        }
    }

    fn actions(&self, level: Level, kind: &str) -> Actions {
        self.table(|t| t.actions(level, kind), Vec::new())
    }

    fn server_actions(&self, _level: Level, _kind: &str) -> Actions {
        Vec::new()
    }

    fn point_actions(&self, point: &dyn Cfg) -> Actions {
        match cast(point).map(|c| &*c.facts) {
            Some(Facts::Point { actions, .. }) => actions.clone(),
            _ => Vec::new(),
        }
    }

    fn root_imports(&self) -> Actions {
        self.table(|t| t.root_imports.clone(), Vec::new())
    }

    fn convert(&self, action: &str, args: &Value) -> Result<Converted> {
        let env = current(self.env).ok_or_else(|| LinkError::internal(GONE))?;
        off_worker(|| env.convert(action, args))
    }

    fn device_imports(&self) -> Actions {
        self.table(|t| t.device_imports.clone(), Vec::new())
    }

    fn convert_folder(&self, action: &str, args: &Value) -> Result<FolderImport> {
        let env = current(self.env).ok_or_else(|| LinkError::internal(GONE))?;
        off_worker(|| env.convert_folder(action, args))
    }

    fn reads_folder(&self, action: &str) -> bool {
        self.table(|t| t.reads_folder.iter().any(|a| a == action), false)
    }

    fn point_meta(&self, point: &dyn Cfg) -> NodeMeta {
        match cast(point).map(|c| &*c.facts) {
            Some(Facts::Point { meta, .. }) => wyrm_core::codec::from_slice(meta).ok(),
            _ => None,
        }
        .unwrap_or_else(|| NodeMeta::leaf(TypeCode::Dynamic))
    }

    fn poll_period(&self, point: &dyn Cfg) -> Duration {
        match cast(point).map(|c| &*c.facts) {
            Some(Facts::Point { poll, .. }) => *poll,
            _ => Duration::from_secs(1),
        }
    }

    fn ping_period(&self, dev: &dyn Cfg) -> Option<Duration> {
        match cast(dev).map(|c| &*c.facts) {
            Some(Facts::Dev { ping, .. }) => *ping,
            _ => None,
        }
    }

    fn io_timeout(&self, conn: &dyn Cfg) -> Duration {
        match cast(conn).map(|c| &*c.facts) {
            Some(Facts::Conn { io_timeout, .. }) => *io_timeout,
            _ => Duration::from_secs(2),
        }
    }

    fn poll_timeout(&self, _conn: &dyn Cfg, _plan: &Plan) -> Duration {
        CAP
    }

    fn write_timeout(&self, _conn: &dyn Cfg, _point: &dyn Cfg) -> Duration {
        CAP
    }

    fn read_back_on_error(&self, dev: &dyn Cfg) -> bool {
        matches!(
            cast(dev).map(|c| &*c.facts),
            Some(Facts::Dev {
                read_back_on_error: true,
                ..
            })
        )
    }

    fn republish(&self, dev: &dyn Cfg) -> Option<Duration> {
        match cast(dev).map(|c| &*c.facts) {
            Some(Facts::Dev { republish, .. }) => *republish,
            _ => None,
        }
    }

    /// `check` refuses the kinds that are servers.
    fn is_server(&self, _conn: &dyn Cfg) -> bool {
        false
    }

    fn listens(&self, conn: &dyn Cfg) -> bool {
        matches!(
            cast(conn).map(|c| &*c.facts),
            Some(Facts::Conn { listens: true, .. })
        )
    }

    fn max_devices(&self, conn: &dyn Cfg) -> usize {
        match cast(conn).map(|c| &*c.facts) {
            Some(Facts::Conn { max_devices, .. }) => *max_devices,
            _ => 0,
        }
    }

    fn plan(&self, dev: &dyn Cfg, points: &[(&str, &dyn Cfg)]) -> Arc<Plan> {
        let Some(dev) = cast(dev) else {
            return Arc::new(());
        };
        let points: Vec<(&str, Arc<[u8]>)> = points
            .iter()
            .filter_map(|(id, p)| Some((*id, wire_of(*p)?)))
            .collect();
        Arc::new(HostPlan::new(dev.env.next_plan(), dev.wire.clone(), points))
    }

    fn open<'a>(
        &self,
        conn: &'a dyn Cfg,
        imported: bool,
    ) -> Fut<'a, std::result::Result<Box<Port>, DriverError>> {
        let Some(cfg) = cast(conn) else {
            return ready(Err(foreign()));
        };
        let listens = self.listens(conn);
        Box::pin(async move {
            let grants = grants(&cfg.env, cfg.schema(), &cfg.params, imported)?;
            let port = HostPort::open(cfg.worker()?, cfg.wire.clone(), grants, listens).await?;
            let port: Box<Port> = Box::new(port);
            Ok(port)
        })
    }

    fn ping<'a>(
        &self,
        t: &'a mut Port,
        dev: &'a dyn Cfg,
    ) -> Fut<'a, std::result::Result<(), DriverError>> {
        match (port(t), wire_of(dev)) {
            (Some(t), Some(dev)) => Box::pin(t.ping(dev)),
            _ => ready(Err(foreign())),
        }
    }

    fn poll_readings<'a>(
        &self,
        t: &'a mut Port,
        _dev: &'a dyn Cfg,
        plan: &'a Plan,
    ) -> Fut<'a, Vec<Reading>> {
        match (port(t), plan.downcast_ref::<HostPlan>()) {
            (Some(t), Some(plan)) => Box::pin(t.poll(plan)),
            _ => ready(vec![Reading::untimed(String::new(), Err(foreign()))]),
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
        match (port(t), wire_of(dev), wire_of(point)) {
            (Some(t), Some(dev), Some(point)) => {
                Box::pin(t.write(dev, id, point, wyrm_core::codec::value_to_vec(v)))
            }
            _ => ready(Err(foreign())),
        }
    }

    fn invoke<'a>(
        &self,
        t: &'a mut Port,
        _conn: &'a dyn Cfg,
        target: Aim<'a>,
        action: &'a str,
        args: &'a Value,
    ) -> Fut<'a, Result<Value>> {
        let node = |id: &str, c: &dyn Cfg| {
            let c = cast(c)?;
            Some(wire::PlanPoint {
                id: id.to_owned(),
                config: wire::Config {
                    kind: c.kind.to_owned(),
                    params: c.to_value(),
                },
            })
        };
        let aim = match target {
            Aim::Connection => wire::Aim {
                dev: None,
                point: None,
            },
            Aim::Device { id, dev } => wire::Aim {
                dev: node(id, dev),
                point: None,
            },
            Aim::Point {
                device,
                dev,
                id,
                point,
            } => wire::Aim {
                dev: node(device, dev),
                point: node(id, point),
            },
        };
        match port(t) {
            Some(t) => Box::pin(t.invoke(
                wire::encode(&aim),
                action,
                wyrm_core::codec::value_to_vec(args),
            )),
            None => ready(Err(LinkError::internal("internal: no such connection"))),
        }
    }

    /// An action of a component runs in turn: its answer that comes later is waited for in the
    /// instance, and polls wait for it.
    fn invoke_later(
        &self,
        _t: &mut Port,
        _conn: &dyn Cfg,
        _target: Aim<'_>,
        _action: &str,
        _args: &Value,
    ) -> Option<Later> {
        None
    }

    fn remote<'a>(&self, _t: &'a mut Port) -> Fut<'a, std::result::Result<(), DriverError>> {
        Box::pin(std::future::pending())
    }

    fn arrivals<'a>(
        &self,
        t: &'a mut Port,
        known: Known<'a>,
    ) -> Fut<'a, std::result::Result<Came, DriverError>> {
        match port(t) {
            Some(t) => Box::pin(t.arrival(known)),
            None => ready(Err(foreign())),
        }
    }

    fn apply_remote(&self, _t: &mut Port, _since: tokio::time::Instant) -> Remote {
        Remote {
            dev: None,
            done: None,
        }
    }

    fn take_changed(&self, _t: &mut Port) -> Vec<Changed> {
        Vec::new()
    }

    fn take_outcomes(&self, t: &mut Port) -> Vec<Outcome> {
        port(t).map(HostPort::take_outcomes).unwrap_or_default()
    }

    fn serve(&self, _t: &mut Port, _devs: &[ServedDev<'_>]) -> Vec<(String, String)> {
        Vec::new()
    }

    fn status_note(&self, t: &Port) -> Option<String> {
        t.downcast_ref::<HostPort>().and_then(|t| t.note.clone())
    }

    fn has_background(&self, t: &Port) -> bool {
        t.downcast_ref::<HostPort>()
            .is_some_and(HostPort::has_tasks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Security: an object that a task may still have is not given to another link.
    #[test]
    fn a_driver_object_that_is_not_free_is_not_used_again() {
        let at = |l: &Lease| std::ptr::from_ref(l.shim);
        let is_free = |p| {
            let free = FREE.lock().unwrap_or_else(|p| p.into_inner());
            free.iter().any(|s| std::ptr::eq(*s, p))
        };
        for (joined, again) in [(true, true), (false, false)] {
            let mut l = Lease::take();
            let p = at(&l);
            l.stopped(joined);
            drop(l);
            assert_eq!(is_free(p), again);
        }
        // a link that did not start
        let l = Lease::take();
        let p = at(&l);
        l.end();
        assert!(is_free(p));
    }
}
