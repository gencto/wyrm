//! `driver`: a driver of the framework (ADR 0004) whose code is a WebAssembly component of world
//! `wyrm:driver/framework-driver` (ADR 0086). The tree, the polls and the publishing are the
//! framework's own ([`DynFramework`]), as for a native driver; [`shim`] gives it the component as
//! one more [`erased::Erased`] driver.
//!
//! The params are the host's keys (`component`, `net`, `serial`, `memory_mb`, `call_ms`) and the
//! tree of any driver link (`connections`, `poll_unsubscribed`).
//!
//! - [`env`]: what one link has of its component: the compiled code, the driver's constants, and
//!   the *config instance* that checks params (`check`, `convert`).
//! - [`conn`]: the instance of one connection, on an OS thread of its own.
//! - [`net`]: its sockets and its serial port, and what they may reach.
//!
//! # No call of a component on an async worker
//! A call may take `call_ms`, and as many as there are workers would stop the broker. A
//! connection's calls run on its thread. The calls of the config instance run where the framework
//! loads or changes the tree, outside the workers ([`shim`]), and for a device that came on the
//! thread of its connection.
//!
//! # A component is not trusted
//! It says what its nodes, params and actions are, and what its points read. Every name is
//! checked and bounded before it is kept, a reading counts only for a point of its plan, and a
//! component that traps loses its connection, never the link.
//!
//! # A new version of the package
//! The params of a running tree were read with the old component's schema, so the code is not
//! swapped under a running link: [`crate::app::reload_component`] names no such link, and the
//! caller restarts it.

pub mod conn;
pub mod env;
pub mod net;
pub mod shim;

use env::{Env, LinkReach};
use shim::Lease;
use std::sync::Arc;
use std::time::Duration;
use wyrm_core::decode::Record;
use wyrm_core::{hex, Value};
use wyrm_link_api::serial::SerialPorts;
use wyrm_link_portable::io::SerialOpener;
use wyrm_link_sdk::driver::{DynFramework, Tree};
use wyrm_link_sdk::{Caller, FromParams, Link, LinkCtx, LinkError, ReplySink, Result};
use wyrm_wasm_host::{FrameworkWorld, Limits, NetPolicy};

use crate::{component_path, host};

/// Default memory of one instance, MiB. A connection is one instance.
pub const DEFAULT_MEMORY_MB: u32 = 64;
/// Largest `memory_mb`.
pub const MAX_MEMORY_MB: u32 = 512;
/// Default of `call_ms`: how long the component may compute between two calls of the host.
pub const DEFAULT_CALL_MS: u32 = 2000;
/// Bounds of `call_ms`.
pub const CALL_MS: std::ops::RangeInclusive<u32> = 10..=10_000;

/// A tree whose checks had no answer is loaded once more after this long.
const RELOAD: Duration = Duration::from_secs(5);

/// The params of a `driver` link.
#[derive(Debug, Clone, PartialEq)]
pub struct DriverConfig {
    /// The package whose component runs.
    pub component: String,
    pub memory_mb: u32,
    pub call_ms: u32,
    /// Where the driver may send datagrams beside the addresses typed in its connections: a
    /// special address, a broadcast and a local port need an entry (ADR 0086).
    pub net: NetPolicy,
    /// Serial ports that a connection may name though nobody entered them in it: that of an
    /// import. The names in the list say nothing here.
    pub serial: SerialPorts,
    /// How a port is opened. Another one than the system's comes from Rust code only (a test with
    /// a pseudo-terminal).
    pub opener: SerialOpener,
    pub tree: Tree,
}

/// A whole number of the host's params within `within`; absent or `null`: `default`.
fn bounded(
    r: &mut Record,
    name: &'static str,
    default: u32,
    within: std::ops::RangeInclusive<u32>,
) -> Result<u32> {
    let n: u32 = r
        .opt(name)
        .map_err(|e| LinkError::invalid_parameter(format!("params.{e}")))?
        .unwrap_or(default);
    match within.contains(&n) {
        true => Ok(n),
        false => Err(LinkError::invalid_parameter(format!(
            "params.{name}: {} to {}",
            within.start(),
            within.end()
        ))),
    }
}

impl FromParams for DriverConfig {
    fn from_params(v: &Value) -> Result<Self> {
        let mut r = Record::new(v.clone())
            .map_err(|_not_a_map| LinkError::invalid_parameter("params must be a map"))?;
        let bad =
            |e: wyrm_core::decode::DecodeError| LinkError::invalid_parameter(format!("params.{e}"));
        let component = r.opt::<String>("component").map_err(bad)?.ok_or_else(|| {
            LinkError::invalid_parameter("params.component: the driver's package")
        })?;
        // A TCP entry opens nothing yet: the host gives a driver none (ADR 0086).
        let net = r.opt::<String>("net").map_err(bad)?.unwrap_or_default();
        let net = NetPolicy::parse(&net)
            .map_err(|e| LinkError::invalid_parameter(format!("params.net: {e}")))?;
        let serial = r.opt::<String>("serial").map_err(bad)?.unwrap_or_default();
        let serial = SerialPorts::parse(&serial)
            .map_err(|e| LinkError::invalid_parameter(format!("params.serial: {e}")))?;
        let memory_mb = bounded(&mut r, "memory_mb", DEFAULT_MEMORY_MB, 1..=MAX_MEMORY_MB)?;
        let call_ms = bounded(&mut r, "call_ms", DEFAULT_CALL_MS, CALL_MS)?;
        Ok(Self {
            component,
            memory_mb,
            call_ms,
            net,
            serial,
            opener: SerialOpener::default(),
            tree: Tree(Value::Map(r.rest())),
        })
    }
}

impl DriverConfig {
    /// The component, compiled and asked for its constants. It blocks: seconds on a small board.
    fn load(&self, link: &str) -> Result<Arc<Env>> {
        let name = &self.component;
        let path = component_path(name).map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
        let bytes = std::fs::read(&path)
            .map_err(|e| LinkError::internal(format!("component {name}: {e}")))?;
        self.load_bytes(&bytes, link)
    }

    fn load_bytes(&self, bytes: &[u8], link: &str) -> Result<Arc<Env>> {
        let name = &self.component;
        let art = host()
            .map_err(|e| LinkError::internal(e.to_string()))?
            .load::<FrameworkWorld>(bytes)
            .map_err(|e| LinkError::invalid_parameter(format!("component {name}: {e}")))?;
        let limits = Limits::app(self.memory_mb, self.call_ms);
        let reach = LinkReach {
            net: self.net.clone(),
            serial: self.serial.clone(),
            opener: self.opener.clone(),
        };
        Env::new(art, limits, name, link, reach)
            .map_err(|e| LinkError::new(e.status, format!("component {name}: {}", e.message)))
    }
}

/// The [`Link`] of a driver component.
pub struct DriverLink {
    fw: DynFramework,
    /// After `fw`: the driver object goes back when the framework is gone.
    lease: Lease,
    /// Shows [`UDP_DROPPED`].
    shows: tokio::task::JoinHandle<()>,
}

/// The attribute of the link's root with the datagrams dropped because of their sender, as an app
/// has it.
const UDP_DROPPED: &str = "udp_dropped";
/// It is shown at most this often.
const UDP_DROPPED_EVERY: Duration = Duration::from_secs(10);

async fn show_dropped(ctx: LinkCtx, env: std::sync::Weak<Env>) {
    loop {
        tokio::time::sleep(UDP_DROPPED_EVERY).await;
        let Some(n) = env
            .upgrade()
            .map(|e| e.dropped.load(std::sync::atomic::Ordering::Relaxed))
        else {
            return;
        };
        // the framework may have declared the root again
        let Some(mut m) = ctx.meta("").filter(|_| n > 0) else {
            continue;
        };
        let attr = m.attr.get_or_insert_with(Default::default);
        let now = Value::UInt(n);
        if attr.insert(UDP_DROPPED.into(), now.clone()).as_ref() == Some(&now) {
            continue;
        }
        if let Err(e) = ctx.declare_node("", m).await {
            tracing::debug!("root udp_dropped: {e}");
        }
    }
}

/// The addresses that `connections` of a link on package `name` open to its component; `None` when this process has not loaded that component.
pub fn typed_addresses(name: &str, connections: &Value) -> Option<net::Opened> {
    net::typed(
        &std::fs::read(component_path(name).ok()?).ok()?,
        connections,
    )
}

/// The params in which an address is a grant, in words, of the driver component `bytes` of
/// package `name`. It compiles the component: not on an async worker.
pub fn marked_params(name: &str, bytes: &[u8]) -> Result<net::Marked> {
    let mut cfg = DriverConfig::from_params(&Value::Map(
        [("component".to_owned(), Value::from(name))].into(),
    ))?;
    cfg.call_ms = *CALL_MS.end();
    let env = cfg.load_bytes(bytes, "install")?;
    Ok(net::marks(
        env.table.kinds(wyrm_driver_api::wire::Tier::Conn),
    ))
}

impl DriverLink {
    /// What is wrong in the params of a link of this kind, without starting it
    /// ([`DynFramework::check_tree`]). It compiles the component: not on an async worker.
    pub fn check_tree(params: &Value) -> Result<Vec<String>> {
        let cfg = DriverConfig::from_params(params)?;
        let lease = Lease::new(cfg.load("check")?);
        let wrong = DynFramework::check_tree(lease.driver(), &cfg.tree.0);
        lease.end();
        wrong
    }
}

impl Link for DriverLink {
    const NAME: &'static str = "driver";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    type Config = DriverConfig;

    async fn start(cfg: DriverConfig, ctx: LinkCtx) -> Result<Self> {
        let link = ctx.link().to_owned();
        let (env, tree) = tokio::task::spawn_blocking(move || {
            let env = cfg.load(&link)?;
            Ok::<_, LinkError>((env, cfg.tree))
        })
        .await
        .map_err(|e| LinkError::internal(format!("component: {e}")))??;
        let lease = Lease::new(env.clone());
        let shows = tokio::spawn(show_dropped(ctx.clone(), Arc::downgrade(&env)));
        let mut started = DynFramework::start(lease.driver(), tree.clone(), ctx.clone()).await;
        if started.is_err() && env.retry() {
            // the machine was busy, not the tree wrong: one more load, and then the start fails
            tokio::time::sleep(RELOAD).await;
            started = DynFramework::start(lease.driver(), tree, ctx).await;
        }
        match started {
            Ok(fw) => Ok(Self { fw, lease, shows }),
            Err(e) => {
                shows.abort();
                lease.end();
                Err(e)
            }
        }
    }

    async fn on_set(&mut self, path: &str, value: Value, _who: &Caller) -> Result<()> {
        self.fw.on_set(path, value).await
    }

    async fn on_invoke(
        &mut self,
        path: &str,
        action: &str,
        args: Value,
        _who: &Caller,
        out: ReplySink,
    ) -> Result<()> {
        self.fw.on_invoke(path, action, args, out).await
    }

    async fn on_event(&mut self, ev: wyrm_link_sdk::ctx::LinkEvent) {
        self.fw.on_events(vec![ev]).await;
    }

    async fn on_events(&mut self, evs: Vec<wyrm_link_sdk::ctx::LinkEvent>) {
        self.fw.on_events(evs).await;
    }

    async fn stop(&mut self) {
        self.shows.abort();
        let joined = self.fw.stop().await;
        self.lease.stopped(joined);
    }
}

/// `t` as microseconds of the wire, at least `least`.
fn at_least(us: u64, least: Duration, most: Duration) -> Duration {
    Duration::from_micros(us).clamp(least, most)
}

/// The first characters of a component's hash, for logs.
fn short(sha: &str) -> &str {
    debug_assert!(hex::is_lower_hex(sha, 32));
    sha.get(..12).unwrap_or(sha)
}
