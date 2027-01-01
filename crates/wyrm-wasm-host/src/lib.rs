//! WYRM WASM host (iteration 8): runs WebAssembly components on `wasmtime`
//! with hard limits and no ambient capabilities.
//!
//! # Worlds (WIT under `wit/`)
//! - `wyrm:flow/node` (`wit/flow/node.wit`): a flow node.
//!   `init(config) -> result`, `process(port, sample, state) ->
//!   result<tuple<emits, state>, string>`. Samples are the canonical CBOR
//!   `~val` payload `{0: v, 1: q, 2: t}`; `emits` is a CBOR array of
//!   `[port, sample]`. State is a blob owned by the host.
//! - `wyrm:link/point` (`wit/link/point.wit`): the read/write surface of a
//!   driver point. `init(config)`, `read(point) -> sample`,
//!   `write(point, value)`. All arguments are canonical CBOR.
//! - `wyrm:link/driver` (same file, ADR 0012): `point` plus the one import
//!   the host defines, `wyrm:link/tcp`, limited by the instance's
//!   [`NetPolicy`].
//! - `wyrm:app/app` (`wit/app/app.wit`, ADR 0023): a portable link. Its one
//!   import, `wyrm:app/host`, records the app's effects in a
//!   [`BufferHost`] that the caller lends the instance for each call
//!   ([`AppRunner`]). [`component_world`] tells the worlds apart by their
//!   exports. Three versions run side by side: `0.1.0` (`wit/app`, frozen),
//!   `0.2.0` (`wit/app2`, frozen; `list` / `on-list`, ADR 0025) and `0.3.0`
//!   (`wit/app3`; `tls-connect`, `tls-upgrade`, `random-bytes`, ADR 0030);
//!   [`app_version`] tells which.
//!
//! - `wyrm:driver/framework-driver` (`wit/driver/driver.wit`, ADR 0086): a driver of the
//!   framework. It imports interfaces of `wyrm:io`; the host serves clock, random, log and poll
//!   ([`DriverRunner`]).
//!
//! # Sandbox
//! - **No imports** but `wyrm:link/tcp` for the `driver` world and
//!   `wyrm:app/host` for the `app` world (whose clock, TLS and random bytes
//!   are the host's, under the link's grants). The linker defines nothing
//!   else: no WASI, no files. A component that imports anything else is
//!   rejected at load with [`Error::Denied`] naming the import.
//! - **Features**: a guest may use the WebAssembly features of [`GUEST_FEATURES`] and no
//!   other; the engine's defaults decide nothing. Anything else is [`Error::Invalid`] at load.
//! - **Fuel** ([`Limits::fuel`]): the store gets a fresh budget before each
//!   call; exhaustion is [`Error::Fuel`].
//! - **Memory** ([`Limits::memory_bytes`]): a resource limiter turns any
//!   growth above the limit into a trap, [`Error::Memory`]. Instances,
//!   memories and tables per store are capped too.
//! - **Time** ([`Limits::time`]): epoch interruption (one thread per
//!   [`Host`], `deadline.rs`), at most [`TICK`] late; [`Error::Time`].
//!
//! A trap poisons a component instance, so after any trap the host drops
//! the store and instantiates the component again (with `init`) on the next
//! call. Host-owned state makes this lossless for flow nodes.
//!
//! # Hot reload
//! An instance runs the artifact in its [`Slot`]. [`Slot::swap`] replaces the
//! artifact atomically; every runner on that slot re-instantiates on its
//! next call. No process restart, no lost state blob.

#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use wasmtime::component::{Component, Linker};
use wasmtime::{Config, Engine, ResourceLimiter, Store, Trap, UpdateDeadline, WasmFeatures};

mod deadline;

use deadline::{Deadline, Metered};
/// Lowercase hex SHA-256 of `bytes`: the artifact id (an id is 64 lowercase hex
/// characters, `wyrm_core::hex::is_lower_hex(id, 32)`).
use wyrm_core::codec::CodecError;
use wyrm_core::hex::sha256_hex;
use wyrm_core::DecodeBudget;
use wyrm_link_api::buffer::{BufferHost, Counts, Services};
use wyrm_link_api::{AppError, ConnId, Handle};
pub use wyrm_wasm_cache::{CacheSlot, CodeCache};

mod flow_world {
    wasmtime::component::bindgen!({ path: "wit/flow", world: "node" });
}

mod link_world {
    wasmtime::component::bindgen!({ path: "wit/link", world: "point" });
}

mod driver_world {
    wasmtime::component::bindgen!({ path: "wit/link", world: "driver" });
}

mod app_world {
    // A malformed CBOR argument traps the call: the import functions return `wasmtime::Result`.
    wasmtime::component::bindgen!({
        path: "wit/app",
        world: "app",
        imports: { default: trappable },
    });
}

/// `wyrm:app@0.2.0` (ADR 0025): 0.1.0 plus `list` / `on-list`.
mod app2_world {
    wasmtime::component::bindgen!({
        path: "wit/app2",
        world: "app",
        imports: { default: trappable },
    });
}

/// `wyrm:app@0.3.0` (ADR 0030): 0.2.0 plus `tls-connect`, `tls-upgrade` and `random-bytes`.
mod app3_world {
    wasmtime::component::bindgen!({
        path: "wit/app3",
        world: "app",
        imports: { default: trappable },
    });
}

/// `wyrm:app@0.4.0` (ADR 0086): 0.3.0 plus datagrams and serial ports (`wyrm:io`), `watch`,
/// `on-check` and `on-values`.
mod app4_world {
    wasmtime::component::bindgen!({
        path: "wit/app4",
        world: "wyrm:app/app",
        imports: { default: trappable },
    });
}

/// Every WebAssembly feature a guest may use, by name: WebAssembly 2.0 (mutable globals,
/// sign extension, saturating conversions, multi-value, bulk memory, reference types with
/// `funcref` only, SIMD), multi-memory, relaxed SIMD, tail calls, extended constants, 64-bit
/// memories and the component model. It is the set the host has run since its first version.
///
/// [`Host::new`] turns these on and **every other feature off**, so the engine's defaults
/// decide nothing and an engine upgrade cannot widen the set. Off by name, among others:
/// `GC` and `FUNCTION_REFERENCES` (typed function references, subtypes, casts, `i31`),
/// `GC_TYPES` (`externref`, `anyref`), `EXCEPTIONS`, `THREADS`, `WIDE_ARITHMETIC`,
/// `STACK_SWITCHING`, `CUSTOM_PAGE_SIZES`, `COMPACT_IMPORTS` and every component-model
/// extension (async, `map`, `implements`, …). A defect in the engine's code for one of them
/// can abort the process (RUSTSEC-2026-0567, -0570, -0573), and an abort is no trap: it ends
/// the broker with every link. A feature is added here only with a guest that needs it, a
/// test that pins it and a line in ADR 0010.
pub const GUEST_FEATURES: WasmFeatures = WasmFeatures::WASM2
    .difference(WasmFeatures::GC_TYPES)
    .union(WasmFeatures::MULTI_MEMORY)
    .union(WasmFeatures::RELAXED_SIMD)
    .union(WasmFeatures::TAIL_CALL)
    .union(WasmFeatures::EXTENDED_CONST)
    .union(WasmFeatures::MEMORY64)
    .union(WasmFeatures::COMPONENT_MODEL);

pub use deadline::TICK;

/// Maximum size of a component binary the host compiles.
pub const MAX_ARTIFACT_BYTES: usize = 16 << 20;

/// Handle-table slots one instance's store may hold (`Store::set_max_component_handles`;
/// wasmtime's default is 100 000). No world of the host has a resource, so a guest needs a
/// handle only for a resource it defines itself; past this bound `resource.new` traps.
pub const MAX_COMPONENT_HANDLES: usize = 64;

/// Per-call limits of one instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Fuel per call (roughly one unit per wasm instruction).
    pub fuel: u64,
    /// Linear memory per instance, bytes.
    pub memory_bytes: usize,
    /// Wall time per call (granularity [`TICK`]).
    pub time: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            fuel: 10_000_000,
            memory_bytes: 16 << 20,
            time: Duration::from_millis(100),
        }
    }
}

impl Limits {
    /// Upper bounds a configuration may ask for.
    pub const MAX: Limits = Limits {
        fuel: 1_000_000_000,
        memory_bytes: 256 << 20,
        time: Duration::from_secs(1),
    };

    /// Default of a link driver call (`wyrm:link/driver`, ADR 0012): the
    /// time includes host network I/O.
    pub const LINK: Limits = Limits {
        fuel: 100_000_000,
        memory_bytes: 16 << 20,
        time: Duration::from_secs(2),
    };

    /// Upper bounds of a link driver call.
    pub const LINK_MAX: Limits = Limits {
        fuel: 1_000_000_000,
        memory_bytes: 64 << 20,
        time: Duration::from_secs(10),
    };

    /// Default of an `app` call (ADR 0023): 64 MiB, 2 s, host calls included.
    pub const APP: Limits = Limits::app(64, 2000);

    /// Upper bounds of an `app` call: 512 MiB, 10 s.
    pub const APP_MAX: Limits = Limits::app(512, 10_000);

    /// Fuel of an `app` call per millisecond of its time. Time is the bound an app is given;
    /// fuel only stops a guest that the epoch would stop too, so it is set well above what a
    /// call can burn in its time.
    pub const APP_FUEL_PER_MS: u64 = 1_000_000;

    /// The limits of an `app` call from the link's `memory_mb` and `call_ms` (clamped to
    /// 1..=512 MiB and 1..=10 000 ms).
    pub const fn app(memory_mb: u32, call_ms: u32) -> Limits {
        let mb = if memory_mb == 0 {
            1
        } else if memory_mb > 512 {
            512
        } else {
            memory_mb
        };
        let ms = if call_ms == 0 {
            1
        } else if call_ms > 10_000 {
            10_000
        } else {
            call_ms
        };
        Limits {
            fuel: Self::APP_FUEL_PER_MS * ms as u64,
            memory_bytes: (mb as usize) << 20,
            time: Duration::from_millis(ms as u64),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("invalid component: {0}")]
    Invalid(String),
    #[error("import {0} denied: only wyrm:link/tcp for link drivers, wyrm:app/host and wyrm:io/clock, udp and serial for apps, wyrm:io/clock, random, log, poll, tcp, udp and serial for framework drivers")]
    Denied(String),
    #[error("fuel limit of {0} exhausted")]
    Fuel(u64),
    #[error("memory limit of {0} bytes exceeded")]
    Memory(usize),
    #[error("time limit of {0:?} exceeded")]
    Time(Duration),
    #[error("trap: {0}")]
    Trap(String),
    /// The guest returned `err(msg)`.
    #[error("{0}")]
    Guest(String),
}

// ---------- store data and limiter ----------

#[doc(hidden)]
pub struct Ctx {
    memory_bytes: usize,
    memory_hit: bool,
    /// Linear memory of the instance now: the sum of its memories' sizes.
    memory_used: usize,
    net: Net,
    /// What the guest's arguments may still cost in this call when they are decoded.
    budget: DecodeBudget,
    /// `app` world: the caller's buffer during a call, a placeholder between calls.
    app: Option<BufferHost>,
    /// `framework-driver` world: its host and the call that runs.
    #[cfg(unix)]
    driver: Option<driver::DriverCtx>,
    /// The end of the time of the guest that runs. [`new_store`] gives it.
    deadline: Deadline,
}

impl Ctx {
    fn new(memory_bytes: usize) -> Self {
        Self {
            memory_bytes,
            memory_hit: false,
            memory_used: 0,
            net: Net::default(),
            budget: DecodeBudget::answer(),
            app: None,
            #[cfg(unix)]
            driver: None,
            deadline: Deadline::none(),
        }
    }
}

// ---------- network (ADR 0012) ----------

/// Open connections per instance.
pub const MAX_CONNS: usize = 4;
/// Largest `recv`.
pub const MAX_RECV: u32 = 64 << 10;
/// Largest `send`: a guest sends more in pieces, each within the call.
pub const MAX_SEND: usize = 64 << 10;

pub use wyrm_link_api::net::NetPolicy;

/// Network state of one instance: its policy, open connections and the
/// wall-clock end of the current call.
#[derive(Default)]
struct Net {
    policy: NetPolicy,
    conns: HashMap<u32, TcpStream>,
    next: u32,
    deadline: Option<Instant>,
}

impl Net {
    /// `ms` capped at the time left in the call; an error when none is left.
    fn budget(&self, ms: u32) -> Result<Duration, String> {
        let left = self
            .deadline
            .map(|d| d.saturating_duration_since(Instant::now()))
            .unwrap_or(Duration::ZERO);
        if left < Duration::from_millis(1) {
            return Err("no time left in this call".into());
        }
        Ok(Duration::from_millis(ms.max(1).into()).min(left))
    }

    fn conn(&mut self, h: u32) -> Result<&mut TcpStream, String> {
        self.conns
            .get_mut(&h)
            .ok_or_else(|| format!("no connection {h}"))
    }
}

impl driver_world::wyrm::link::tcp::Host for Ctx {
    fn connect(&mut self, addr: String, port: u16, timeout_ms: u32) -> Result<u32, String> {
        let ip: IpAddr = addr.parse().map_err(|_| format!("{addr}: an IP literal"))?;
        if !self.net.policy.allows(ip, port) {
            return Err(format!("{addr}:{port} is not in the link's net list"));
        }
        if self.net.conns.len() >= MAX_CONNS {
            return Err(format!("at most {MAX_CONNS} connections"));
        }
        let t = self.net.budget(timeout_ms)?;
        let s = TcpStream::connect_timeout(&SocketAddr::new(ip, port), t)
            .map_err(|e| format!("connect {addr}:{port}: {e}"))?;
        let _ = s.set_nodelay(true);
        self.net.next = self.net.next.wrapping_add(1);
        let h = self.net.next;
        self.net.conns.insert(h, s);
        Ok(h)
    }

    fn send(&mut self, conn: u32, data: Vec<u8>) -> Result<(), String> {
        if data.len() > MAX_SEND {
            return Err(format!("send: at most {MAX_SEND} bytes at a time"));
        }
        let mut off = 0;
        while off < data.len() {
            // the time left, again before every piece
            let t = self.net.budget(u32::MAX)?;
            let s = self.net.conn(conn)?;
            s.set_write_timeout(Some(t)).map_err(|e| e.to_string())?;
            match s.write(&data[off..]) {
                Ok(0) => return Err("send: connection closed".into()),
                Ok(n) => off += n,
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    return Err("send: timeout".into())
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => return Err(format!("send: {e}")),
            }
        }
        Ok(())
    }

    fn recv(&mut self, conn: u32, max: u32, timeout_ms: u32) -> Result<Vec<u8>, String> {
        let t = self.net.budget(timeout_ms)?;
        let s = self.net.conn(conn)?;
        s.set_read_timeout(Some(t)).map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; max.min(MAX_RECV) as usize];
        match s.read(&mut buf) {
            Ok(n) => {
                buf.truncate(n);
                Ok(buf)
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                Err("recv: timeout".into())
            }
            Err(e) => Err(format!("recv: {e}")),
        }
    }

    fn close(&mut self, conn: u32) {
        self.net.conns.remove(&conn);
    }
}

impl ResourceLimiter for Ctx {
    fn memory_growing(
        &mut self,
        current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        // the limit is the instance's: all its memories together
        let used = self
            .memory_used
            .saturating_add(desired.saturating_sub(current));
        if used > self.memory_bytes {
            self.memory_hit = true;
            return Err(wasmtime::Error::msg(format!(
                "memory limit of {} bytes exceeded",
                self.memory_bytes
            )));
        }
        self.memory_used = used;
        Ok(true)
    }

    fn table_growing(
        &mut self,
        _current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        Ok(desired <= 10_000)
    }

    fn instances(&self) -> usize {
        16
    }

    fn tables(&self) -> usize {
        16
    }

    fn memories(&self) -> usize {
        4
    }
}

// ---------- worlds ----------

mod sealed {
    pub trait Sealed {}
}

wyrm_core::name_enum! {
    /// The interfaces a component may import from this host, by their full names. Any other
    /// import is denied.
    pub enum Import as "host import" without codec {
        Tcp => "wyrm:link/tcp@0.1.0",
        AppHost1 => "wyrm:app/host@0.1.0",
        AppHost2 => "wyrm:app/host@0.2.0",
        AppHost3 => "wyrm:app/host@0.3.0",
        AppHost4 => "wyrm:app/host@0.4.0",
        IoClock => "wyrm:io/clock@0.1.0",
        IoUdp => "wyrm:io/udp@0.1.0",
        IoSerial => "wyrm:io/serial@0.1.0",
        IoRandom => "wyrm:io/random@0.1.0",
        IoLog => "wyrm:io/log@0.1.0",
        IoPoll => "wyrm:io/poll@0.1.0",
        IoTcp => "wyrm:io/tcp@0.1.0",
    }
}

/// A WIT world the host can run: [`NodeWorld`], [`PointWorld`],
/// [`DriverWorld`] and [`AppWorld`].
pub trait World: sealed::Sealed + Sized + 'static {
    #[doc(hidden)]
    type Pre: Clone + Send + Sync;
    /// The imports this world may have (`wyrm:link/tcp` for `driver`, one `wyrm:app/host`
    /// version for `app`).
    #[doc(hidden)]
    const IMPORTS: &'static [Import] = &[];
    /// The linker with exactly the imports of this world.
    #[doc(hidden)]
    fn linker(engine: &Engine) -> wasmtime::Result<Linker<Ctx>> {
        Ok(Linker::new(engine))
    }
    #[doc(hidden)]
    fn pre(linker: &Linker<Ctx>, c: &Component) -> wasmtime::Result<Self::Pre>;
    #[doc(hidden)]
    fn instantiate(pre: &Self::Pre, store: &mut Store<Ctx>) -> wasmtime::Result<Self>;
    #[doc(hidden)]
    fn init(&self, store: &mut Store<Ctx>, config: &[u8]) -> wasmtime::Result<Result<(), String>>;
}

/// `wyrm:flow/node`.
pub struct NodeWorld(flow_world::Node);

/// `wyrm:link/point`.
pub struct PointWorld(link_world::Point);

/// `wyrm:link/driver`: `point` plus `wyrm:link/tcp` (ADR 0012).
pub struct DriverWorld(driver_world::Driver);

impl sealed::Sealed for NodeWorld {}
impl sealed::Sealed for PointWorld {}
impl sealed::Sealed for DriverWorld {}
impl sealed::Sealed for AppWorld {}

impl World for DriverWorld {
    type Pre = driver_world::DriverPre<Ctx>;
    const IMPORTS: &'static [Import] = &[Import::Tcp];
    fn linker(engine: &Engine) -> wasmtime::Result<Linker<Ctx>> {
        let mut l = Linker::new(engine);
        driver_world::wyrm::link::tcp::add_to_linker::<Ctx, wasmtime::component::HasSelf<Ctx>>(
            &mut l,
            |c| c,
        )?;
        Ok(l)
    }
    fn pre(linker: &Linker<Ctx>, c: &Component) -> wasmtime::Result<Self::Pre> {
        driver_world::DriverPre::new(linker.instantiate_pre(c)?)
    }
    fn instantiate(pre: &Self::Pre, store: &mut Store<Ctx>) -> wasmtime::Result<Self> {
        pre.instantiate(store).map(DriverWorld)
    }
    fn init(&self, store: &mut Store<Ctx>, config: &[u8]) -> wasmtime::Result<Result<(), String>> {
        self.0.call_init(store, config)
    }
}

impl World for NodeWorld {
    type Pre = flow_world::NodePre<Ctx>;
    fn pre(linker: &Linker<Ctx>, c: &Component) -> wasmtime::Result<Self::Pre> {
        flow_world::NodePre::new(linker.instantiate_pre(c)?)
    }
    fn instantiate(pre: &Self::Pre, store: &mut Store<Ctx>) -> wasmtime::Result<Self> {
        pre.instantiate(store).map(NodeWorld)
    }
    fn init(&self, store: &mut Store<Ctx>, config: &[u8]) -> wasmtime::Result<Result<(), String>> {
        self.0.call_init(store, config)
    }
}

impl World for PointWorld {
    type Pre = link_world::PointPre<Ctx>;
    fn pre(linker: &Linker<Ctx>, c: &Component) -> wasmtime::Result<Self::Pre> {
        link_world::PointPre::new(linker.instantiate_pre(c)?)
    }
    fn instantiate(pre: &Self::Pre, store: &mut Store<Ctx>) -> wasmtime::Result<Self> {
        pre.instantiate(store).map(PointWorld)
    }
    fn init(&self, store: &mut Store<Ctx>, config: &[u8]) -> wasmtime::Result<Result<(), String>> {
        self.0.call_init(store, config)
    }
}

// ---------- host and artifacts ----------

/// One `wasmtime` engine (fuel and epoch interruption on), a cache of
/// compiled components by SHA-256, and the thread that ends its guests. Cheap to
/// clone; the thread stops when the last clone and the last store are dropped.
#[derive(Clone)]
pub struct Host {
    engine: Metered,
    compiled: Arc<Mutex<HashMap<String, Component>>>,
    /// One load of a component at a time, by its SHA-256.
    loading: Arc<Mutex<HashMap<String, Arc<Mutex<()>>>>>,
    /// How many components this host compiled.
    compiles: Arc<std::sync::atomic::AtomicUsize>,
    /// Compiled code on disk, when the embedder has a safe place for it (ADR 0086).
    disk: CacheSlot,
}

impl Host {
    /// A host that compiles each component once in its life.
    pub fn new() -> Result<Self, Error> {
        Self::with_cache(CacheSlot::default())
    }

    /// A host that takes the code of a component from the cache in `disk`, when there is one,
    /// and keeps there what it compiles.
    pub fn with_cache(disk: CacheSlot) -> Result<Self, Error> {
        let mut cfg = Config::new();
        cfg.consume_fuel(true)
            .epoch_interruption(true)
            // exactly [`GUEST_FEATURES`]: explicit settings win over the engine's defaults
            .wasm_features(GUEST_FEATURES, true)
            .wasm_features(GUEST_FEATURES.complement(), false);
        let engine = Engine::new(&cfg).map_err(|e| Error::Invalid(format!("engine: {e:#}")))?;
        let engine =
            Metered::new(engine).map_err(|e| Error::Invalid(format!("epoch thread: {e}")))?;
        Ok(Self {
            engine,
            compiled: Arc::new(Mutex::new(HashMap::new())),
            loading: Arc::default(),
            compiles: Arc::default(),
            disk,
        })
    }

    /// Compile (or take from the cache, in memory or on disk), reject any import, check the
    /// exports against world `W`.
    pub fn load<W: World>(&self, bytes: &[u8]) -> Result<Artifact<W>, Error> {
        if bytes.len() > MAX_ARTIFACT_BYTES {
            return Err(Error::Invalid(format!(
                "{} bytes, at most {MAX_ARTIFACT_BYTES}",
                bytes.len()
            )));
        }
        let sha = sha256_hex(bytes);
        // Links of one package that start together: the first compiles, the others wait for
        // it and take its component, where each would else compile its own (seconds of a
        // core and tens of megabytes each on a small board).
        let turn = self.turn(&sha);
        let _turn = turn.lock().unwrap_or_else(|p| p.into_inner());
        let cached = self.cache().get(&sha).cloned();
        let known = cached.is_some();
        let kept = cached.or_else(|| self.disk.load(&self.engine.engine, &sha));
        let component = match &kept {
            Some(c) => c.clone(),
            None => {
                self.compiles
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let made = Component::new(&self.engine.engine, bytes);
                // the compiler freed megabytes of small buffers, which glibc would keep
                wyrm_malloc::return_free_pages();
                made.map_err(|e| Error::Invalid(format!("{e:#}")))?
            }
        };
        if let Some((name, _)) = component
            .component_type()
            .imports(&self.engine.engine)
            .find(|(name, _)| !Import::from_name(name).is_some_and(|i| W::IMPORTS.contains(&i)))
        {
            return Err(Error::Denied(name.to_owned()));
        }
        let linker =
            W::linker(&self.engine.engine).map_err(|e| Error::Invalid(format!("{e:#}")))?;
        let pre = W::pre(&linker, &component).map_err(|e| Error::Invalid(format!("{e:#}")))?;
        // Only components that passed every check stay compiled.
        if kept.is_none() {
            self.disk.store(&self.engine.engine, &sha, &component);
        }
        if !known {
            self.cache().insert(sha.clone(), component);
        }
        Ok(Artifact {
            sha,
            pre,
            engine: self.engine.clone(),
        })
    }

    /// Drop a compiled component from the cache in memory. Its code on disk is the affair of
    /// [`CodeCache::forget`].
    pub fn forget(&self, sha: &str) {
        self.cache().remove(sha);
    }

    /// How many components this host compiled, the refused ones too.
    pub fn compiles(&self) -> usize {
        self.compiles.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The turn of the component `sha` in [`load`](Self::load). The table keeps only the
    /// turns somebody holds or waits for.
    fn turn(&self, sha: &str) -> Arc<Mutex<()>> {
        let mut all = self.loading.lock().unwrap_or_else(|p| p.into_inner());
        all.retain(|_, turn| Arc::strong_count(turn) > 1);
        all.entry(sha.to_owned()).or_default().clone()
    }

    fn cache(&self) -> std::sync::MutexGuard<'_, HashMap<String, Component>> {
        self.compiled.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// A compiled component checked against world `W`.
pub struct Artifact<W: World> {
    sha: String,
    pre: W::Pre,
    engine: Metered,
}

impl<W: World> Clone for Artifact<W> {
    fn clone(&self) -> Self {
        Self {
            sha: self.sha.clone(),
            pre: self.pre.clone(),
            engine: self.engine.clone(),
        }
    }
}

impl Artifact<AppWorld> {
    /// The `wyrm:app` version the component was built for: `"0.1.0"`, `"0.2.0"` (ADR 0025) or
    /// `"0.3.0"` (ADR 0030), as [`app_version`] tells it.
    pub fn app_version(&self) -> &'static str {
        match self.pre {
            AppPre::V1(_) => "0.1.0",
            AppPre::V2(_) => "0.2.0",
            AppPre::V3(_) => "0.3.0",
            AppPre::V4(_) => "0.4.0",
        }
    }
}

impl<W: World> Artifact<W> {
    /// Hex SHA-256 of the component binary.
    pub fn sha256(&self) -> &str {
        &self.sha
    }
}

pub type NodeArtifact = Artifact<NodeWorld>;
pub type PointArtifact = Artifact<PointWorld>;
pub type DriverArtifact = Artifact<DriverWorld>;
pub type AppArtifact = Artifact<AppWorld>;

/// The artifact runners use; [`Slot::swap`] is the hot reload.
pub struct Slot<W: World>(Arc<RwLock<(u64, Artifact<W>)>>);

impl<W: World> Clone for Slot<W> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<W: World> Slot<W> {
    pub fn new(a: Artifact<W>) -> Self {
        Self(Arc::new(RwLock::new((0, a))))
    }

    /// Replace the artifact; runners switch on their next call. Returns the
    /// previous one.
    pub fn swap(&self, a: Artifact<W>) -> Artifact<W> {
        let mut g = self.0.write().unwrap_or_else(|p| p.into_inner());
        g.0 += 1;
        std::mem::replace(&mut g.1, a)
    }

    pub fn sha256(&self) -> String {
        self.current().1.sha
    }

    /// Grows by one with every [`Slot::swap`].
    pub fn generation(&self) -> u64 {
        self.0.read().unwrap_or_else(|p| p.into_inner()).0
    }

    fn current(&self) -> (u64, Artifact<W>) {
        let g = self.0.read().unwrap_or_else(|p| p.into_inner());
        (g.0, g.1.clone())
    }
}

// ---------- runner ----------

/// A store of one instance. `passed`: what one call from the guest may make the host allocate for
/// its arguments, and one answer of the guest. The engine counts host-side sizes; for the `string`
/// and `list<u8>` of the worlds here that is one unit per byte the guest holds.
fn new_store(engine: &Metered, mut ctx: Ctx, passed: usize) -> Store<Ctx> {
    ctx.deadline = engine.deadline();
    let mut store = Store::new(&engine.engine, ctx);
    // the epoch rises for the deadline of any store
    store.epoch_deadline_callback(|c| {
        Ok(match c.data().deadline.expired() {
            true => UpdateDeadline::Interrupt,
            false => UpdateDeadline::Continue(1),
        })
    });
    store.limiter(|c| c);
    store.set_hostcall_fuel(passed);
    store.set_max_component_handles(MAX_COMPONENT_HANDLES);
    store
}

/// A fresh budget before a call: fuel, epoch deadline, the end of host I/O, decoded arguments.
fn arm(store: &mut Store<Ctx>, limits: &Limits) -> Result<(), Error> {
    store.data_mut().memory_hit = false;
    store.data_mut().budget = DecodeBudget::answer();
    // Host I/O timeouts end with the call (ADR 0012).
    store.data_mut().net.deadline = Some(Instant::now() + limits.time);
    store
        .set_fuel(limits.fuel)
        .map_err(|e| Error::Trap(format!("fuel: {e:#}")))?;
    store.set_epoch_deadline(1);
    store.data_mut().deadline.set(limits.time);
    Ok(())
}

/// Which limit a failed call ran into.
fn classify(limits: &Limits, e: wasmtime::Error, ctx: &Ctx) -> Error {
    if ctx.memory_hit {
        return Error::Memory(limits.memory_bytes);
    }
    match e.downcast_ref::<Trap>() {
        Some(Trap::OutOfFuel) => Error::Fuel(limits.fuel),
        Some(Trap::Interrupt) => Error::Time(limits.time),
        _ => Error::Trap(format!("{e:#}")),
    }
}

struct Live<W> {
    store: Store<Ctx>,
    world: W,
    generation: u64,
}

/// One instance of a component with limits, re-instantiated after a trap
/// or a slot swap.
struct Runner<W: World> {
    slot: Slot<W>,
    config: Vec<u8>,
    limits: Limits,
    net: NetPolicy,
    live: Option<Live<W>>,
    fuel_used: u64,
}

impl<W: World> Runner<W> {
    fn new(slot: Slot<W>, config: Vec<u8>, limits: Limits) -> Self {
        Self {
            slot,
            config,
            limits,
            net: NetPolicy::default(),
            live: None,
            fuel_used: 0,
        }
    }

    fn arm(store: &mut Store<Ctx>, limits: &Limits) -> Result<(), Error> {
        arm(store, limits)
    }

    fn classify(&self, e: wasmtime::Error, ctx: &Ctx) -> Error {
        classify(&self.limits, e, ctx)
    }

    /// Instantiate (with `init`) if there is no live instance or the slot
    /// changed.
    fn ensure(&mut self) -> Result<(), Error> {
        let (generation, art) = self.slot.current();
        if self
            .live
            .as_ref()
            .is_some_and(|l| l.generation == generation)
        {
            return Ok(());
        }
        self.live = None;
        let ctx = Ctx {
            net: Net {
                policy: self.net.clone(),
                ..Net::default()
            },
            ..Ctx::new(self.limits.memory_bytes)
        };
        let mut store = new_store(&art.engine, ctx, self.limits.memory_bytes);
        Self::arm(&mut store, &self.limits)?;
        let world = match W::instantiate(&art.pre, &mut store) {
            Ok(w) => w,
            Err(e) => return Err(self.classify(e, store.data())),
        };
        Self::arm(&mut store, &self.limits)?;
        match world.init(&mut store, &self.config) {
            Ok(Ok(())) => {}
            Ok(Err(m)) => return Err(Error::Guest(format!("init: {m}"))),
            Err(e) => return Err(self.classify(e, store.data())),
        }
        // the first call may be far away
        store.data_mut().deadline.rest();
        self.live = Some(Live {
            store,
            world,
            generation,
        });
        Ok(())
    }

    fn call<R>(
        &mut self,
        f: impl FnOnce(&W, &mut Store<Ctx>) -> wasmtime::Result<Result<R, String>>,
    ) -> Result<R, Error> {
        self.ensure()?;
        let Some(live) = self.live.as_mut() else {
            return Err(Error::Trap("no instance".into()));
        };
        Self::arm(&mut live.store, &self.limits)?;
        let r = f(&live.world, &mut live.store);
        live.store.data_mut().deadline.rest();
        self.fuel_used = self
            .limits
            .fuel
            .saturating_sub(live.store.get_fuel().unwrap_or(0));
        match r {
            Ok(Ok(v)) => Ok(v),
            Ok(Err(m)) => Err(Error::Guest(m)),
            Err(e) => {
                // A trapped instance cannot be entered again.
                Err(match self.live.take() {
                    Some(live) => self.classify(e, live.store.data()),
                    None => Error::Trap(e.to_string()),
                })
            }
        }
    }
}

/// A flow node instance (`wyrm:flow/node`).
pub struct FlowNode(Runner<NodeWorld>);

impl FlowNode {
    /// `config`: the node's config value as canonical CBOR.
    pub fn new(slot: Slot<NodeWorld>, config: Vec<u8>, limits: Limits) -> Self {
        Self(Runner::new(slot, config, limits))
    }

    /// Instantiate and `init` now (deploy-time check); otherwise the first
    /// call does it.
    pub fn start(&mut self) -> Result<(), Error> {
        self.0.ensure()
    }

    /// `process(port, sample, state)` → `(emits, new_state)`.
    pub fn process(
        &mut self,
        port: &str,
        sample: &[u8],
        state: &[u8],
    ) -> Result<(Vec<u8>, Vec<u8>), Error> {
        self.0.call(|w, s| w.0.call_process(s, port, sample, state))
    }

    /// Fuel the last call consumed.
    pub fn fuel_used(&self) -> u64 {
        self.0.fuel_used
    }

    pub fn slot(&self) -> &Slot<NodeWorld> {
        &self.0.slot
    }
}

/// A point driver instance (`wyrm:link/point`).
pub struct PointDriver(Runner<PointWorld>);

impl PointDriver {
    pub fn new(slot: Slot<PointWorld>, config: Vec<u8>, limits: Limits) -> Self {
        Self(Runner::new(slot, config, limits))
    }

    pub fn start(&mut self) -> Result<(), Error> {
        self.0.ensure()
    }

    /// `read(point)` → the `~val` payload as canonical CBOR.
    pub fn read(&mut self, point: &[u8]) -> Result<Vec<u8>, Error> {
        self.0.call(|w, s| w.0.call_read(s, point))
    }

    pub fn write(&mut self, point: &[u8], value: &[u8]) -> Result<(), Error> {
        self.0.call(|w, s| w.0.call_write(s, point, value))
    }

    pub fn fuel_used(&self) -> u64 {
        self.0.fuel_used
    }

    pub fn slot(&self) -> &Slot<PointWorld> {
        &self.0.slot
    }
}

/// A link point driver with network access (`wyrm:link/driver`, ADR 0012).
/// Host I/O blocks: run it on a thread of its own, not on an async worker.
pub struct LinkDriver(Runner<DriverWorld>);

impl LinkDriver {
    /// `limits.time` is the budget of one call, host I/O included.
    pub fn new(slot: Slot<DriverWorld>, config: Vec<u8>, limits: Limits, net: NetPolicy) -> Self {
        let mut r = Runner::new(slot, config, limits);
        r.net = net;
        Self(r)
    }

    pub fn start(&mut self) -> Result<(), Error> {
        self.0.ensure()
    }

    /// `read(point)` → the reading as canonical CBOR.
    pub fn read(&mut self, point: &[u8]) -> Result<Vec<u8>, Error> {
        self.0.call(|w, s| w.0.call_read(s, point))
    }

    pub fn write(&mut self, point: &[u8], value: &[u8]) -> Result<(), Error> {
        self.0.call(|w, s| w.0.call_write(s, point, value))
    }

    pub fn fuel_used(&self) -> u64 {
        self.0.fuel_used
    }
}

// ---------- world `wyrm:app/app` (ADR 0023) ----------

/// `wyrm:app/app`: a portable link, of world `wyrm:app@0.1.0`, `@0.2.0` (ADR 0025), `@0.3.0`
/// (ADR 0030) or `@0.4.0` (ADR 0086). Its imports delegate to the [`BufferHost`] the caller lends the
/// instance for a call.
pub enum AppWorld {
    V1(app_world::App),
    V2(app2_world::App),
    V3(app3_world::App),
    V4(app4_world::App),
}

#[doc(hidden)]
#[derive(Clone)]
pub enum AppPre {
    V1(app_world::AppPre<Ctx>),
    V2(app2_world::AppPre<Ctx>),
    V3(app3_world::AppPre<Ctx>),
    V4(app4_world::AppPre<Ctx>),
}

/// The same call on any world version (the generated types differ, the calls do not).
macro_rules! on_world {
    ($w:expr, $s:expr, |$x:ident| $call:expr) => {
        match $w {
            AppWorld::V1($x) => $call,
            AppWorld::V2($x) => $call,
            AppWorld::V3($x) => $call,
            AppWorld::V4($x) => $call,
        }
    };
}

impl World for AppWorld {
    type Pre = AppPre;
    const IMPORTS: &'static [Import] = &[
        Import::AppHost1,
        Import::AppHost2,
        Import::AppHost3,
        Import::AppHost4,
        Import::IoClock,
        Import::IoUdp,
        Import::IoSerial,
    ];
    fn linker(engine: &Engine) -> wasmtime::Result<Linker<Ctx>> {
        let mut l = Linker::new(engine);
        app_world::wyrm::app::host::add_to_linker::<Ctx, wasmtime::component::HasSelf<Ctx>>(
            &mut l,
            |c| c,
        )?;
        app2_world::wyrm::app::host::add_to_linker::<Ctx, wasmtime::component::HasSelf<Ctx>>(
            &mut l,
            |c| c,
        )?;
        app3_world::wyrm::app::host::add_to_linker::<Ctx, wasmtime::component::HasSelf<Ctx>>(
            &mut l,
            |c| c,
        )?;
        app4_world::App::add_to_linker::<Ctx, wasmtime::component::HasSelf<Ctx>>(&mut l, |c| c)?;
        Ok(l)
    }
    /// 0.4.0 is told by its `on-ready` or its host import. 0.3.0 has the exports of 0.2.0, so
    /// the imports come first: a component that imports
    /// `wyrm:app/host@0.3.0` is a 0.3.0 one; else one that exports `on-list` is 0.2.0; anything
    /// else must be 0.1.0 (the rule of [`app_version`]).
    fn pre(linker: &Linker<Ctx>, c: &Component) -> wasmtime::Result<Self::Pre> {
        let v3 = c
            .component_type()
            .imports(linker.engine())
            .any(|(name, _)| Import::from_name(name) == Some(Import::AppHost3));
        let ty = c.component_type();
        let v4 = ty
            .imports(linker.engine())
            .any(|(name, _)| Import::from_name(name) == Some(Import::AppHost4))
            || ty
                .exports(linker.engine())
                .any(|(name, _)| name == ON_READY);
        let ipre = linker.instantiate_pre(c)?;
        if v4 {
            return app4_world::AppPre::new(ipre).map(AppPre::V4);
        }
        if v3 {
            return app3_world::AppPre::new(ipre).map(AppPre::V3);
        }
        match app2_world::AppPre::new(ipre.clone()) {
            Ok(p) => Ok(AppPre::V2(p)),
            Err(_) => app_world::AppPre::new(ipre).map(AppPre::V1),
        }
    }
    fn instantiate(pre: &Self::Pre, store: &mut Store<Ctx>) -> wasmtime::Result<Self> {
        match pre {
            AppPre::V1(p) => p.instantiate(store).map(AppWorld::V1),
            AppPre::V2(p) => p.instantiate(store).map(AppWorld::V2),
            AppPre::V3(p) => p.instantiate(store).map(AppWorld::V3),
            AppPre::V4(p) => p.instantiate(store).map(AppWorld::V4),
        }
    }
    /// Apps start through [`AppRunner::start`], with a buffer for their effects.
    fn init(
        &self,
        _store: &mut Store<Ctx>,
        _config: &[u8],
    ) -> wasmtime::Result<Result<(), String>> {
        Ok(Err("an app starts through AppRunner".into()))
    }
}

/// The error of an app.
fn app_error(bytes: &[u8]) -> AppError {
    AppError::from_cbor_within(bytes, &mut DecodeBudget::answer())
}

impl Ctx {
    /// A CBOR argument from the guest, charged against the budget of the call. A malformed one
    /// traps. One that costs more than is left fails the event, as too many bytes of commands do
    /// ([`BufferHost::fail`]): the inner error, for a function that returns one.
    fn decode<T>(&mut self, what: &str, b: &[u8]) -> wasmtime::Result<Result<T, AppError>>
    where
        T: for<'b> minicbor::Decode<'b, DecodeBudget>,
    {
        match self.budget.decode(b) {
            Ok(v) => Ok(Ok(v)),
            Err(e @ CodecError::Budget(_)) => {
                let e = AppError::new(
                    wyrm_core::Status::ResourceExhausted,
                    format!("{what}: too much in one event: {e}"),
                );
                self.app()?.fail(e.clone());
                Ok(Err(e))
            }
            Err(e) => Err(wasmtime::Error::msg(format!(
                "{what}: not the CBOR expected: {e}"
            ))),
        }
    }

    fn app(&mut self) -> wasmtime::Result<&mut BufferHost> {
        self.app
            .as_mut()
            .ok_or_else(|| wasmtime::Error::msg("wyrm:app/host outside an app call"))
    }
}

/// The import functions of every world version; `$extra` adds those of the newer ones.
macro_rules! app_host_impl {
    ($tr:path, { $($extra:tt)* }) => {
        impl $tr for Ctx {
    fn declare_node(&mut self, path: String, meta: Vec<u8>) -> wasmtime::Result<()> {
        let Ok(meta) = self.decode("declare-node meta", &meta)? else {
            return Ok(());
        };
        wyrm_link_api::Host::declare_node(self.app()?, &path, meta);
        Ok(())
    }

    fn declare_action(
        &mut self,
        path: String,
        name: String,
        action: Vec<u8>,
    ) -> wasmtime::Result<()> {
        let Ok(action) = self.decode("declare-action meta", &action)? else {
            return Ok(());
        };
        wyrm_link_api::Host::declare_action(self.app()?, &path, &name, action);
        Ok(())
    }

    fn remove_node(&mut self, path: String) -> wasmtime::Result<()> {
        wyrm_link_api::Host::remove_node(self.app()?, &path);
        Ok(())
    }

    fn update(&mut self, path: String, sample: Vec<u8>) -> wasmtime::Result<()> {
        let Ok(sample) = self.decode("update sample", &sample)? else {
            return Ok(());
        };
        wyrm_link_api::Host::update(self.app()?, &path, sample);
        Ok(())
    }

    fn now_us(&mut self) -> wasmtime::Result<u64> {
        Ok(wyrm_link_api::Host::now_us(self.app()?))
    }

    fn cancel_timer(&mut self, id: u64) -> wasmtime::Result<()> {
        wyrm_link_api::Host::cancel_timer(self.app()?, wyrm_link_api::TimerId(id));
        Ok(())
    }

    fn store_get(&mut self, key: String) -> wasmtime::Result<Option<Vec<u8>>> {
        Ok(wyrm_link_api::Host::store_get(self.app()?, &key))
    }

    fn set_timer(&mut self, after_ms: u64) -> wasmtime::Result<Result<u64, Vec<u8>>> {
        Ok(wyrm_link_api::Host::set_timer(self.app()?, after_ms)
            .map(|t| t.0)
            .map_err(|e| e.to_cbor()))
    }

    fn store_put(&mut self, key: String, value: Vec<u8>) -> wasmtime::Result<Result<(), Vec<u8>>> {
        Ok(wyrm_link_api::Host::store_put(self.app()?, &key, &value).map_err(|e| e.to_cbor()))
    }

    fn store_delete(&mut self, key: String) -> wasmtime::Result<()> {
        wyrm_link_api::Host::store_delete(self.app()?, &key);
        Ok(())
    }

    fn subscribe(&mut self, key: String) -> wasmtime::Result<Result<u64, Vec<u8>>> {
        Ok(wyrm_link_api::Host::subscribe(self.app()?, &key)
            .map(|s| s.0)
            .map_err(|e| e.to_cbor()))
    }

    fn unsubscribe(&mut self, id: u64) -> wasmtime::Result<()> {
        wyrm_link_api::Host::unsubscribe(self.app()?, wyrm_link_api::SubId(id));
        Ok(())
    }

    fn set(&mut self, key: String, value: Vec<u8>) -> wasmtime::Result<Result<u64, Vec<u8>>> {
        let value = match self.decode("set value", &value)? {
            Ok(v) => v,
            Err(e) => return Ok(Err(e.to_cbor())),
        };
        Ok(wyrm_link_api::Host::set(self.app()?, &key, value)
            .map(|r| r.0)
            .map_err(|e| e.to_cbor()))
    }

    fn invoke(
        &mut self,
        key: String,
        action: String,
        args: Vec<u8>,
    ) -> wasmtime::Result<Result<u64, Vec<u8>>> {
        let args = match self.decode("invoke args", &args)? {
            Ok(v) => v,
            Err(e) => return Ok(Err(e.to_cbor())),
        };
        Ok(
            wyrm_link_api::Host::invoke(self.app()?, &key, &action, args)
                .map(|r| r.0)
                .map_err(|e| e.to_cbor()),
        )
    }

    fn tcp_connect(
        &mut self,
        addr: String,
        port: u16,
        timeout_ms: u32,
    ) -> wasmtime::Result<Result<u32, Vec<u8>>> {
        Ok(
            wyrm_link_api::Host::tcp_connect(self.app()?, &addr, port, timeout_ms)
                .map(|c| c.0)
                .map_err(|e| e.to_cbor()),
        )
    }

    fn tcp_send(&mut self, conn: u32, data: Vec<u8>) -> wasmtime::Result<Result<(), Vec<u8>>> {
        Ok(
            wyrm_link_api::Host::tcp_send(self.app()?, ConnId(conn), &data)
                .map_err(|e| e.to_cbor()),
        )
    }

    fn tcp_recv(
        &mut self,
        conn: u32,
        max: u32,
        timeout_ms: u32,
    ) -> wasmtime::Result<Result<Vec<u8>, Vec<u8>>> {
        Ok(
            wyrm_link_api::Host::tcp_recv(self.app()?, ConnId(conn), max, timeout_ms)
                .map_err(|e| e.to_cbor()),
        )
    }

    fn tcp_close(&mut self, conn: u32) -> wasmtime::Result<()> {
        wyrm_link_api::Host::tcp_close(self.app()?, ConnId(conn));
        Ok(())
    }

    fn log(&mut self, level: u8, msg: String) -> wasmtime::Result<()> {
        wyrm_link_api::Host::log(self.app()?, wyrm_link_api::Level::from_code(level), &msg);
        Ok(())
    }
            $($extra)*
        }
    };
}

app_host_impl!(app_world::wyrm::app::host::Host, {});
app_host_impl!(app2_world::wyrm::app::host::Host, {
    fn list(&mut self, key: String, full: bool) -> wasmtime::Result<Result<u64, Vec<u8>>> {
        Ok(wyrm_link_api::Host::list(self.app()?, &key, full)
            .map(|s| s.0)
            .map_err(|e| e.to_cbor()))
    }
});
// 0.3.0 (ADR 0030): TLS and random bytes go to the same services as the native host, so the
// `net` allowlist, the call's time budget and the bound on `n` are the same in every mode.
macro_rules! app_host_tls_impl {
    ($tr:path, { $($extra:tt)* }) => {
app_host_impl!($tr, {
    fn list(&mut self, key: String, full: bool) -> wasmtime::Result<Result<u64, Vec<u8>>> {
        Ok(wyrm_link_api::Host::list(self.app()?, &key, full)
            .map(|s| s.0)
            .map_err(|e| e.to_cbor()))
    }

    fn tls_connect(
        &mut self,
        host: String,
        port: u16,
        timeout_ms: u32,
        ca_pem: Option<String>,
    ) -> wasmtime::Result<Result<u32, Vec<u8>>> {
        Ok(wyrm_link_api::Host::tls_connect(
            self.app()?,
            &host,
            port,
            timeout_ms,
            ca_pem.as_deref(),
        )
        .map(|c| c.0)
        .map_err(|e| e.to_cbor()))
    }

    fn tls_upgrade(
        &mut self,
        conn: u32,
        host: String,
        timeout_ms: u32,
        ca_pem: Option<String>,
    ) -> wasmtime::Result<Result<(), Vec<u8>>> {
        Ok(wyrm_link_api::Host::tls_upgrade(
            self.app()?,
            ConnId(conn),
            &host,
            timeout_ms,
            ca_pem.as_deref(),
        )
        .map_err(|e| e.to_cbor()))
    }

    fn random_bytes(&mut self, n: u32) -> wasmtime::Result<Result<Vec<u8>, Vec<u8>>> {
        Ok(wyrm_link_api::Host::random_bytes(self.app()?, n).map_err(|e| e.to_cbor()))
    }
    $($extra)*
});
    };
}

app_host_tls_impl!(app3_world::wyrm::app::host::Host, {});
app_host_tls_impl!(app4_world::wyrm::app::host::Host, {
    fn watch(&mut self, handle: u32) -> wasmtime::Result<Result<(), Vec<u8>>> {
        Ok(wyrm_link_api::Host::watch(self.app()?, Handle(handle)).map_err(|e| e.to_cbor()))
    }

    fn unwatch(&mut self, handle: u32) -> wasmtime::Result<()> {
        wyrm_link_api::Host::unwatch(self.app()?, Handle(handle));
        Ok(())
    }
});

// The world of framework drivers (ADR 0086) waits for its sockets with `poll` over descriptors and
// a pair of local sockets (`driver/wake.rs`), so it is there on unix only. The broker and its links
// are not built for Windows: only `wyrm-mcp` is (the Claude Desktop package), which gets this crate
// through `wyrm-flow` and runs no driver. On Windows the module, its types and
// `check_framework_imports` do not exist; nothing stands in for them.
#[cfg(unix)]
mod driver;
mod io;
#[cfg(unix)]
pub use driver::*;

/// What a placeholder buffer serves: nothing. It only holds the place of the caller's buffer
/// in a store between calls.
struct NoServices;

impl Services for NoServices {
    fn now_us(&self) -> u64 {
        0
    }
    fn store_get(&self, _key: &str) -> Option<Vec<u8>> {
        None
    }
    fn store_used(&self) -> u64 {
        0
    }
    fn store_keys(&self) -> usize {
        0
    }
    fn store_ready(&self) -> Result<(), AppError> {
        Err(no_call())
    }
    fn may(&self, _key: &str, _perm: wyrm_core::Perm) -> bool {
        false
    }
    fn tcp_connect(&mut self, _a: &str, _p: u16, _t: u32) -> Result<ConnId, AppError> {
        Err(no_call())
    }
    fn tcp_send(&mut self, _c: ConnId, _d: &[u8]) -> Result<(), AppError> {
        Err(no_call())
    }
    fn tcp_recv(&mut self, _c: ConnId, _m: u32, _t: u32) -> Result<Vec<u8>, AppError> {
        Err(no_call())
    }
    fn tcp_close(&mut self, _c: ConnId) {}
}

fn no_call() -> AppError {
    AppError::new(wyrm_core::Status::InternalError, "no app call")
}

fn placeholder() -> BufferHost {
    BufferHost::new(
        Box::new(NoServices),
        wyrm_link_api::buffer::Limits::default(),
        Counts::default(),
        0,
        String::new(),
    )
}

/// One instance of an `app` component (ADR 0023). Each call takes the caller's
/// [`BufferHost`]: it lives in the store for the call (the imports record into it) and goes
/// back to the caller afterwards, on every path, a trap included. Host I/O blocks, so run it on
/// a thread of its own.
///
/// A call that returns an `Err` (trap, fuel, memory, time) drops the instance: a trapped
/// instance cannot be entered again. An app's own error is the inner `Err` and keeps it.
/// [`AppRunner::start`] makes a new instance from the slot's current artifact, which is how a
/// [`Slot::swap`] takes effect; [`AppRunner::replaced`] tells the caller that the slot moved on.
pub struct AppRunner {
    slot: Slot<AppWorld>,
    limits: Limits,
    live: Option<Live<AppWorld>>,
    max_values: usize,
    live_sha: Option<String>,
    fuel_used: u64,
}

/// A call's result as the guest gives it: an app error is CBOR `{status, msg}`.
pub type AppResult<T> = Result<T, AppError>;

impl AppRunner {
    pub fn new(slot: Slot<AppWorld>, limits: Limits) -> Self {
        Self {
            slot,
            limits,
            live: None,
            max_values: 1,
            live_sha: None,
            fuel_used: 0,
        }
    }

    pub fn slot(&self) -> &Slot<AppWorld> {
        &self.slot
    }

    /// An instance is alive.
    pub fn is_live(&self) -> bool {
        self.live.is_some()
    }

    /// The live instance runs another artifact than the slot holds now.
    pub fn replaced(&self) -> bool {
        self.live
            .as_ref()
            .is_some_and(|l| l.generation != self.slot.generation())
    }

    /// Drop the instance.
    pub fn reset(&mut self) {
        self.live = None;
    }

    /// Fuel the last call consumed.
    pub fn fuel_used(&self) -> u64 {
        self.fuel_used
    }

    /// Linear memory of the live instance in bytes (what its memories have grown to).
    pub fn memory_used(&self) -> Option<usize> {
        self.live.as_ref().map(|l| l.store.data().memory_used)
    }

    /// A new instance of the slot's current artifact, then its `start(config)`.
    pub fn start(&mut self, host: &mut BufferHost, config: &[u8]) -> Result<AppResult<()>, Error> {
        self.live = None;
        let (generation, art) = self.slot.current();
        let ctx = Ctx {
            app: Some(placeholder()),
            ..Ctx::new(self.limits.memory_bytes)
        };
        let mut store = new_store(&art.engine, ctx, self.limits.memory_bytes);
        arm(&mut store, &self.limits)?;
        let world = match AppWorld::instantiate(&art.pre, &mut store) {
            Ok(w) => w,
            Err(e) => return Err(classify(&self.limits, e, store.data())),
        };
        self.live = Some(Live {
            store,
            world,
            generation,
        });
        self.live_sha = Some(art.sha.clone());
        self.max_values = 1;
        if self.is_v4() {
            let n = self.call(host, |w, s| match w {
                AppWorld::V4(x) => x.call_max_values(s),
                _ => Ok(1),
            })?;
            self.max_values = usize::try_from(n)
                .unwrap_or(usize::MAX)
                .clamp(1, wyrm_link_api::MAX_VALUES);
        }
        let r = self.call(host, |w, s| on_world!(w, s, |x| x.call_start(s, config)))?;
        Ok(r.map_err(|e| app_error(&e)))
    }

    pub fn on_set(
        &mut self,
        host: &mut BufferHost,
        path: &str,
        value: &[u8],
        who: &[u8],
    ) -> Result<AppResult<()>, Error> {
        let r = self.call(host, |w, s| {
            on_world!(w, s, |x| x.call_on_set(s, path, value, who))
        })?;
        Ok(r.map_err(|e| app_error(&e)))
    }

    /// The answer is the CBOR of a `Value`.
    pub fn on_invoke(
        &mut self,
        host: &mut BufferHost,
        path: &str,
        action: &str,
        args: &[u8],
        who: &[u8],
    ) -> Result<AppResult<Vec<u8>>, Error> {
        let r = self.call(host, |w, s| {
            on_world!(w, s, |x| x.call_on_invoke(s, path, action, args, who))
        })?;
        Ok(r.map_err(|e| app_error(&e)))
    }

    pub fn on_timer(&mut self, host: &mut BufferHost, id: u64) -> Result<(), Error> {
        self.call(host, |w, s| on_world!(w, s, |x| x.call_on_timer(s, id)))
    }

    /// `~act/<a>?check`: refuses as `on_invoke` would. A component older than 0.4.0 has no such
    /// call: its checks end at the action's meta, which the caller has checked.
    pub fn on_check(
        &mut self,
        host: &mut BufferHost,
        path: &str,
        action: &str,
        args: &[u8],
        who: &[u8],
    ) -> Result<AppResult<()>, Error> {
        if !self.is_v4() {
            return Ok(Ok(()));
        }
        let r = self.call(host, |w, s| match w {
            AppWorld::V4(x) => x.call_on_check(s, path, action, args, who),
            _ => Ok(Ok(())),
        })?;
        Ok(r.map_err(|e| app_error(&e)))
    }

    /// Values: subscription, key, sample. A component older than 0.4.0 gets one call for each,
    /// with the limits of a call for each.
    pub fn on_values(
        &mut self,
        host: &mut BufferHost,
        values: &[(u64, String, Vec<u8>)],
    ) -> Result<(), Error> {
        if self.is_v4() {
            return self.call(host, |w, s| match w {
                AppWorld::V4(x) => x.call_on_values(s, values),
                _ => Ok(()),
            });
        }
        for (sub, key, sample) in values {
            self.call(host, |w, s| match w {
                AppWorld::V1(x) => x.call_on_value(s, *sub, key, sample),
                AppWorld::V2(x) => x.call_on_value(s, *sub, key, sample),
                AppWorld::V3(x) => x.call_on_value(s, *sub, key, sample),
                AppWorld::V4(_) => Ok(()),
            })?;
        }
        Ok(())
    }

    /// Something is there on a watched handle. Only 0.4.0 can watch one.
    pub fn on_ready(&mut self, host: &mut BufferHost, handle: Handle) -> Result<(), Error> {
        if !self.is_v4() {
            return Ok(());
        }
        self.call(host, |w, s| match w {
            AppWorld::V4(x) => x.call_on_ready(s, handle.0),
            _ => Ok(()),
        })
    }

    /// Values one call takes, as the instance said: 1 before 0.4.0.
    pub fn max_values(&self) -> usize {
        self.max_values
    }

    fn is_v4(&self) -> bool {
        matches!(self.live.as_ref().map(|l| &l.world), Some(AppWorld::V4(_)))
    }

    /// `change`: the CBOR of a `ListChange`. A 0.1.0 component has no lists (it cannot make
    /// one), so there it is a no-op.
    pub fn on_list(
        &mut self,
        host: &mut BufferHost,
        sub: u64,
        key: &str,
        change: &[u8],
    ) -> Result<(), Error> {
        if matches!(self.live.as_ref().map(|l| &l.world), Some(AppWorld::V1(_))) {
            return Ok(());
        }
        self.call(host, |w, s| match w {
            AppWorld::V2(x) => x.call_on_list(s, sub, key, change),
            AppWorld::V3(x) => x.call_on_list(s, sub, key, change),
            AppWorld::V4(x) => x.call_on_list(s, sub, key, change),
            AppWorld::V1(_) => Ok(()),
        })
    }

    /// The world version of the live instance: `"0.1.0"`, `"0.2.0"`, `"0.3.0"` or
    /// `"0.4.0"`.
    pub fn world_version(&self) -> Option<&'static str> {
        self.live.as_ref().map(|l| match l.world {
            AppWorld::V1(_) => "0.1.0",
            AppWorld::V2(_) => "0.2.0",
            AppWorld::V3(_) => "0.3.0",
            AppWorld::V4(_) => "0.4.0",
        })
    }

    /// `result`: the CBOR of the `Value` answered, or of the `AppError`.
    pub fn on_reply(
        &mut self,
        host: &mut BufferHost,
        req: u64,
        result: Result<&[u8], &[u8]>,
    ) -> Result<(), Error> {
        self.call(host, |w, s| {
            on_world!(w, s, |x| x.call_on_reply(s, req, result))
        })
    }

    /// `stop` runs at most [`AppRunner::STOP_TIME`] (or the call time, if shorter).
    pub fn stop(&mut self, host: &mut BufferHost) -> Result<(), Error> {
        let limits = self.limits;
        self.limits.time = limits.time.min(Self::STOP_TIME);
        let r = self.call(host, |w, s| on_world!(w, s, |x| x.call_stop(s)));
        self.limits = limits;
        r
    }

    /// The bound of `stop` (ADR 0023: the old instance's `stop` before a hot start, 2 s).
    pub const STOP_TIME: Duration = Duration::from_secs(2);

    /// Hex SHA-256 of the artifact the live instance runs.
    pub fn live_sha256(&self) -> Option<&str> {
        self.live_sha.as_deref()
    }

    /// One call with the caller's buffer in the store. A failed call drops the instance.
    fn call<R>(
        &mut self,
        host: &mut BufferHost,
        f: impl FnOnce(&AppWorld, &mut Store<Ctx>) -> wasmtime::Result<R>,
    ) -> Result<R, Error> {
        let Some(live) = self.live.as_mut() else {
            return Err(Error::Trap("no instance".into()));
        };
        arm(&mut live.store, &self.limits)?;
        let Some(slot) = live.store.data_mut().app.as_mut() else {
            return Err(Error::Trap("no buffer in the store".into()));
        };
        std::mem::swap(host, slot);
        let r = f(&live.world, &mut live.store);
        live.store.data_mut().deadline.rest();
        // the caller's buffer comes back first, whatever happened
        if let Some(slot) = live.store.data_mut().app.as_mut() {
            std::mem::swap(host, slot);
        }
        self.fuel_used = self
            .limits
            .fuel
            .saturating_sub(live.store.get_fuel().unwrap_or(0));
        match r {
            Ok(v) => Ok(v),
            Err(e) => Err(match self.live.take() {
                Some(live) => classify(&self.limits, e, live.store.data()),
                None => Error::Trap(e.to_string()),
            }),
        }
    }
}

// ---------- telling worlds apart ----------

/// The world a component was built for, told by its exports and imports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComponentWorld {
    /// `wyrm:app/app` (ADR 0023).
    App,
    /// `wyrm:link/driver` (ADR 0012): `point` plus `wyrm:link/tcp`.
    Driver,
    /// `wyrm:link/point`.
    Point,
    /// `wyrm:driver/framework-driver` (ADR 0086): a driver of the framework.
    FrameworkDriver,
}

impl ComponentWorld {
    /// The name a package manifest gives the world (`world`, ADR 0023): `app`, `driver` or
    /// `point`.
    pub fn name(self) -> &'static str {
        match self {
            ComponentWorld::App => "app",
            ComponentWorld::Driver => "driver",
            ComponentWorld::Point => "point",
            ComponentWorld::FrameworkDriver => "framework-driver",
        }
    }
}

wyrm_core::name_enum! {
    /// The functions every app component exports (`wyrm:app/app`), beside [`ON_VALUE`] or
    /// [`ON_VALUES`].
    enum AppExport as "app export" without codec {
        Start => "start",
        OnSet => "on-set",
        OnInvoke => "on-invoke",
        OnTimer => "on-timer",
        OnReply => "on-reply",
        Stop => "stop",
    }
}

wyrm_core::name_enum! {
    /// The functions every framework driver exports (`wyrm:driver/framework-driver`).
    enum FrameworkExport as "framework driver export" without codec {
        Describe => "describe",
        Check => "check",
        Convert => "convert",
        Open => "open",
        SetPlan => "set-plan",
        DropPlan => "drop-plan",
        Ping => "ping",
        Poll => "poll",
        Write => "write",
        Invoke => "invoke",
        Idle => "idle",
        Close => "close",
    }
}

/// What an app before 0.4.0 exports for values, and what 0.4.0 has in its place.
const ON_VALUE: &str = "on-value";
const ON_VALUES: &str = "on-values";
/// Tells an app of 0.4.0 that imports no host function.
const ON_READY: &str = "on-ready";

wyrm_core::name_enum! {
    /// The functions every point driver exports (`wyrm:link/point`).
    enum PointExport as "point export" without codec {
        Init => "init",
        Read => "read",
        Write => "write",
    }
}

wyrm_core::name_enum! {
    /// The `wyrm:app` versions this host runs (ADR 0023, 0025, 0030, 0086).
    pub enum AppVersion as "wyrm:app version" without codec {
        V1 => "0.1.0",
        V2 => "0.2.0",
        V3 => "0.3.0",
        V4 => "0.4.0",
    }
}

/// Reads the component's top-level exports and imports (no compilation): an `app` exports
/// `start`, `on-set`, `on-invoke`, `on-timer`, `on-reply`, `stop` and `on-value` (or `on-values`); a `point`
/// `init`, `read` and `write`; a `driver` is a `point` that imports `wyrm:link/tcp@0.1.0`; a
/// framework driver exports all of [`FrameworkExport`], `describe` and `set-plan` among them.
/// Anything else is [`Error::Invalid`].
pub fn component_world(bytes: &[u8]) -> Result<ComponentWorld, Error> {
    let (exports, imports) = top_level(bytes)?;
    world_of(&exports, &imports)
}

/// The `wyrm:app` version of an app component, by the rule the host loads it with: one that
/// imports `wyrm:app/host@<v>` is of `<v>`; one that imports no host function (wit-component
/// leaves out an interface the module never calls) is `0.4.0` when it exports `on-ready`, `0.2.0`
/// when it exports `on-list`, else `0.1.0` (it runs the same either way). A `wyrm:app/host` version this host does not run, and
/// a component that is not an app, are [`Error::Invalid`].
pub fn app_version(bytes: &[u8]) -> Result<&'static str, Error> {
    let (exports, imports) = top_level(bytes)?;
    if world_of(&exports, &imports)? != ComponentWorld::App {
        return Err(Error::Invalid("not an app (wyrm:app/app)".into()));
    }
    let mut hosts = imports
        .iter()
        .filter_map(|i| i.strip_prefix("wyrm:app/host@"));
    match (hosts.next(), hosts.next()) {
        (Some(v), None) => AppVersion::from_name(v)
            .map(AppVersion::name)
            .ok_or_else(|| {
                Error::Invalid(format!(
                    "world wyrm:app@{v}: this host runs {:?}",
                    AppVersion::NAMES
                ))
            }),
        (Some(_), Some(_)) => Err(Error::Invalid(
            "imports more than one wyrm:app/host version".into(),
        )),
        (None, _) if exports.contains(ON_READY) => Ok(AppVersion::V4.name()),
        (None, _) if exports.contains("on-list") => Ok(AppVersion::V2.name()),
        (None, _) => Ok(AppVersion::V1.name()),
    }
}

/// Interfaces of the host that the component imports. An app shows by them what its package has
/// to ask for: a toolchain leaves out an interface that the code never calls.
pub fn component_imports(bytes: &[u8]) -> Result<Vec<Import>, Error> {
    let (_, imports) = top_level(bytes)?;
    Ok(imports
        .iter()
        .filter_map(|i| Import::from_name(i))
        .collect())
}

/// What a load of a framework driver refuses by its imports ([`Error::Denied`]), without
/// compiling it: an install says it, not the first start. On unix only, as the world itself.
#[cfg(unix)]
pub fn check_framework_imports(bytes: &[u8]) -> Result<(), Error> {
    let (_, imports) = top_level(bytes)?;
    match imports.iter().find(|i| {
        !Import::from_name(i).is_some_and(|i| <FrameworkWorld as World>::IMPORTS.contains(&i))
    }) {
        Some(i) => Err(Error::Denied(i.clone())),
        None => Ok(()),
    }
}

/// The component's top-level export and import names.
fn top_level(bytes: &[u8]) -> Result<(HashSet<String>, HashSet<String>), Error> {
    use wasmparser::{Encoding, Parser, Payload};
    if bytes.len() > MAX_ARTIFACT_BYTES {
        return Err(Error::Invalid(format!(
            "{} bytes, at most {MAX_ARTIFACT_BYTES}",
            bytes.len()
        )));
    }
    let bad = |e: wasmparser::BinaryReaderError| Error::Invalid(e.to_string());
    let (mut exports, mut imports) = (HashSet::new(), HashSet::new());
    // nested modules and components come in the same stream, each between its own
    // `Version` and `End`
    let mut depth = 0usize;
    for payload in Parser::new(0).parse_all(bytes) {
        match payload.map_err(bad)? {
            Payload::Version { encoding, .. } => {
                if depth == 0 && encoding != Encoding::Component {
                    return Err(Error::Invalid("a core module, not a component".into()));
                }
                depth += 1;
            }
            Payload::End(_) => depth = depth.saturating_sub(1),
            Payload::ComponentExportSection(r) if depth == 1 => {
                for e in r {
                    exports.insert(e.map_err(bad)?.name.full_name().into_owned());
                }
            }
            Payload::ComponentImportSection(r) if depth == 1 => {
                for i in r {
                    imports.insert(i.map_err(bad)?.name.full_name().into_owned());
                }
            }
            _ => {}
        }
    }
    Ok((exports, imports))
}

fn world_of(exports: &HashSet<String>, imports: &HashSet<String>) -> Result<ComponentWorld, Error> {
    let has = |names: &[&str]| names.iter().all(|n| exports.contains(*n));
    if has(AppExport::NAMES) && (has(&[ON_VALUE]) || has(&[ON_VALUES])) {
        Ok(ComponentWorld::App)
    } else if has(FrameworkExport::NAMES) {
        Ok(ComponentWorld::FrameworkDriver)
    } else if has(PointExport::NAMES) {
        Ok(if imports.contains(Import::Tcp.name()) {
            ComponentWorld::Driver
        } else {
            ComponentWorld::Point
        })
    } else {
        Err(Error::Invalid(
            "neither an app (wyrm:app/app) nor a driver (wyrm:driver/framework-driver, \
             wyrm:link/point, driver)"
                .into(),
        ))
    }
}

#[cfg(test)]
#[path = "../tests/guests/mod.rs"]
mod guests;

#[cfg(test)]
mod tests {
    use super::*;

    /// A node that waits for its first sample has no deadline: with one that passed, the epoch
    /// thread would wake a hundred times a second.
    #[test]
    fn a_node_that_waits_has_no_deadline() {
        let host = Host::new().unwrap();
        let art = host.load::<NodeWorld>(&guests::add(1)).unwrap();
        let mut n = FlowNode::new(Slot::new(art), vec![0xf6], Limits::default());
        n.start().unwrap();
        assert_eq!(host.engine.running(), 0);
        // the same after a call: value 1, good
        let sample = [0xa3, 0, 1, 1, 0, 2, 1];
        n.process("in", &sample, &[]).unwrap();
        assert_eq!(host.engine.running(), 0);
    }

    #[test]
    fn the_arguments_of_a_call_share_a_budget() {
        let maps = |n: u16| {
            let mut b = vec![0x99];
            b.extend(n.to_be_bytes());
            b.extend([0xa1, 0x60, 0xf6].repeat(n.into()));
            b
        };
        let mut c = Ctx::new(1 << 20);
        c.app = Some(placeholder());
        let read = |c: &mut Ctx, n| c.decode::<wyrm_core::Value>("set value", &maps(n)).unwrap();
        assert!(read(&mut c, 20_000).is_ok() && read(&mut c, 20_000).is_ok());
        let e = read(&mut c, 20_000).unwrap_err();
        assert_eq!(e.status, wyrm_core::Status::ResourceExhausted);
        assert!(e.msg.contains("bytes when decoded"), "{e}");
        assert!(read(&mut c, 1).is_ok());
        // the event has failed, whatever comes after
        assert_eq!(c.app().unwrap().finish().unwrap_err(), e);
        // what is no CBOR traps
        assert!(c.decode::<wyrm_core::Value>("x", &[0xff]).is_err());

        let host = Host::new().unwrap();
        let mut store = new_store(&host.engine, c, 1 << 20);
        arm(&mut store, &Limits::APP).unwrap();
        assert!(read(store.data_mut(), 20_000).is_ok());

        // an error of an app that nests what nobody reads
        let mut deep = vec![0xa3, 0x61, b'x'];
        deep.extend([0x81; 1000]);
        deep.push(0xf6);
        let e = AppError::new(wyrm_core::Status::Busy, "b");
        deep.extend_from_slice(&e.to_cbor()[1..]);
        assert_eq!(app_error(&deep).status, wyrm_core::Status::InternalError);
        assert_eq!(app_error(&e.to_cbor()), e);
    }

    /// M2: the memory limit holds for the instance, all its memories together.
    #[test]
    fn the_memory_limit_is_the_sum_of_all_memories() {
        let mut c = Ctx::new(64 << 20);
        // a first memory of 40 MiB, then a second one of 40 MiB: 80 MiB in all
        assert!(c.memory_growing(0, 40 << 20, None).unwrap());
        assert!(c.memory_growing(0, 40 << 20, None).is_err());
        assert!(c.memory_hit);
        // the first one grows to the limit; one byte more does not fit
        assert!(c.memory_growing(40 << 20, 64 << 20, None).unwrap());
        assert!(c.memory_growing(0, 1, None).is_err());
        assert_eq!(c.memory_used, 64 << 20);
    }
}
