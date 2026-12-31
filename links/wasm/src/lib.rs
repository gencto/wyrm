//! `wasm`: a framework driver (ADR 0004) whose points a WebAssembly
//! component reads and writes (`wyrm:link/driver`, ADR 0011, ADR 0012).
//!
//! A connection names its component by package: the admin keeps the entry of
//! each `wasm` package as `<root>/<package>.wasm` ([`set_component_root`]),
//! replacing it in one rename on an upgrade, after which the links of the
//! package restart on the new file. The connection's `net`
//! list is the component's whole network (IP literals and ports); `config`
//! (JSON) goes to the component's `init`, a point's `cfg` (JSON) to its
//! `read`/`write`, both as canonical CBOR.
//!
//! The component's host calls block, so each connection runs its instance on
//! an OS thread of its own; the framework's owner task sends it the reads and
//! writes of a poll over a small channel.
//!
//! `app` ([`app`]): a portable link (ADR 0023) whose component has world
//! `wyrm:app/app`, from the same store. [`package_world`] tells which driver a
//! package's component needs.
//!
//! `driver` ([`driver`]): a driver of the framework (ADR 0004) whose component has world
//! `wyrm:driver/framework-driver` (ADR 0086), from the same store.

pub mod app;
pub mod driver;

pub use app::{App, WasmEngine};
pub use driver::DriverLink;
pub use wyrm_wasm_host::ComponentWorld;

use std::path::PathBuf;
use std::sync::mpsc::{sync_channel, SyncSender, TrySendError};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::oneshot;
use wyrm_core::codec::CodecError;
use wyrm_core::meta::Writable;
use wyrm_core::{DecodeBudget, NodeMeta, TypeCode, Value};
use wyrm_link_sdk::driver::{Driver, DriverError, PointId};
use wyrm_link_sdk::{ParamEnum, Params};
use wyrm_wasm_host::{
    CacheSlot, CodeCache, DriverWorld, Host, Limits, LinkDriver, NetPolicy, Slot,
};

/// Component stores of the brokers in this process (one in `wyrmd`; tests
/// run several).
static ROOTS: std::sync::RwLock<Vec<PathBuf>> = std::sync::RwLock::new(Vec::new());
static HOST: OnceLock<Result<Host, String>> = OnceLock::new();
/// Where that host keeps compiled code on disk.
static DISK: OnceLock<CacheSlot> = OnceLock::new();

/// Where the components are: `<root>/<package>.wasm`. Each broker of the
/// process adds its store.
pub fn set_component_root(root: PathBuf) {
    let mut r = ROOTS.write().unwrap_or_else(|p| p.into_inner());
    if !r.contains(&root) {
        r.push(root);
    }
}

fn disk() -> &'static CacheSlot {
    DISK.get_or_init(CacheSlot::default)
}

/// The compiled code of the components of this process is kept in `cache` from now on
/// (ADR 0086); `None`: nowhere. The caller answers for the directory ([`CodeCache::open`]).
pub fn set_code_cache(cache: Option<Arc<CodeCache>>) {
    disk().set(cache);
}

/// The compiled code of the component with SHA-256 `sha` is not kept in memory any more: its
/// package is removed. A link that runs it goes on.
pub fn forget_component(sha: &str) {
    if let Some(Ok(h)) = HOST.get() {
        h.forget(sha);
    }
}

fn host() -> Result<&'static Host, DriverError> {
    HOST.get_or_init(|| Host::with_cache(disk().clone()).map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| DriverError::Transport(format!("wasm host: {e}")))
}

#[derive(Debug, Clone, PartialEq, Params)]
pub struct Conn {
    /// The `wasm` package that runs here (set by the install).
    #[param(default = "", display = "Package")]
    pub component: String,
    /// Where the component may connect: `<ip>/<prefix>:<port>` or
    /// `<ip>:<port>`, separated by commas (ADR 0012). Empty: no network.
    #[param(
        default = "",
        dest,
        display = "Network",
        placeholder = "10.0.5.0/24:502"
    )]
    pub net: String,
    /// JSON given to the component's `init`.
    #[param(default = "{}", display = "Config", editor = "textarea")]
    pub config: String,
    /// Time of one component call, network included.
    #[param(default = 2000, min = 10, max = 10000, display = "Call budget (ms)")]
    pub call_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Params)]
pub struct Dev {
    /// Only groups points; the component has no device ping.
    #[param(default = "", display = "Note")]
    pub note: String,
}

/// The type a point shows (and an app sends on `set`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum ValueType {
    Number,
    Bool,
    Text,
    Any,
}

#[derive(Debug, Clone, PartialEq, Params)]
pub struct Point {
    /// The type of the point's value.
    #[param(enum, default = "number", display = "Type")]
    pub value: ValueType,
    /// JSON given to the component's `read` and `write`.
    #[param(default = "{}", display = "Point config", editor = "textarea")]
    pub cfg: String,
    #[param(default = 1.0, min = 0.05, max = 3600.0, display = "Poll rate (s)")]
    pub poll_s: f64,
    #[param(default = false, display = "Writable")]
    pub writable: bool,
    #[param(default = "", display = "Unit")]
    pub unit: String,
}

/// Each point's reading or the component's error.
type Readings = Vec<(PointId, Result<Value, DriverError>)>;

enum Req {
    /// `(point, cfg CBOR)` of one poll.
    Read(Vec<(PointId, Vec<u8>)>, oneshot::Sender<Readings>),
    /// `(cfg, value)` CBOR.
    Write(Vec<u8>, Vec<u8>, oneshot::Sender<Result<(), String>>),
}

/// The connection's instance thread.
pub struct Transport {
    tx: SyncSender<Req>,
}

/// JSON text → canonical CBOR of the matching `Value`.
fn json_cbor(what: &str, text: &str) -> Result<Vec<u8>, DriverError> {
    let j: serde_json::Value =
        serde_json::from_str(if text.trim().is_empty() { "{}" } else { text })
            .map_err(|e| DriverError::Point(format!("{what}: {e}")))?;
    wyrm_core::codec::to_vec(&json_value(&j))
        .map_err(|e| DriverError::Point(format!("{what}: {e}")))
}

fn json_value(j: &serde_json::Value) -> Value {
    match j {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(b) => Value::Bool(*b),
        serde_json::Value::Number(n) => match (n.as_u64(), n.as_i64()) {
            (Some(u), _) => Value::UInt(u),
            (_, Some(i)) => Value::Int(i),
            _ => Value::Float(n.as_f64().unwrap_or(f64::NAN)),
        },
        serde_json::Value::String(s) => Value::Str(s.clone()),
        serde_json::Value::Array(a) => Value::Array(a.iter().map(json_value).collect()),
        serde_json::Value::Object(o) => {
            Value::Map(o.iter().map(|(k, v)| (k.clone(), json_value(v))).collect())
        }
    }
}

/// A reading: the `~val` payload `{0: v, 1: q, 2: t}` (its value), or a
/// bare value. The readings of a poll share `budget`.
fn reading(b: &[u8], budget: &mut DecodeBudget) -> Result<Value, DriverError> {
    match budget.decode::<wyrm_core::Sample>(b) {
        Ok(s) => Ok(s.v),
        Err(e @ CodecError::Budget(_)) => Err(e),
        Err(_) => budget.decode(b),
    }
    .map_err(|e| DriverError::Point(format!("component reading: {e}")))
}

/// One poll: `read` each point by its config.
fn read_all(
    points: Vec<(PointId, Vec<u8>)>,
    mut read: impl FnMut(&[u8]) -> Result<Vec<u8>, wyrm_wasm_host::Error>,
) -> Readings {
    let mut budget = DecodeBudget::answer();
    points
        .into_iter()
        .map(|(id, cfg)| {
            let v = read(&cfg)
                .map_err(|e| DriverError::Point(e.to_string()))
                .and_then(|b| reading(&b, &mut budget));
            (id, v)
        })
        .collect()
}

/// Why package `name` has no component that this host tells the world of. The text names the
/// package, the file and the cause; it holds nothing of a link's params.
#[derive(Debug)]
pub enum NoWorld {
    /// `name` is no name of a package.
    Name { name: String },
    /// No store has `<name>.wasm`; `path` is where the first store would have it.
    Absent { name: String, path: Option<PathBuf> },
    /// The file, or the store it is in, is there and cannot be read (a damaged disk, a
    /// directory in its place, no right to it).
    Unreadable {
        name: String,
        path: PathBuf,
        error: std::io::Error,
    },
    /// The file was read and is no component of a world of this host.
    NotComponent {
        name: String,
        path: PathBuf,
        error: wyrm_wasm_host::Error,
    },
}

impl NoWorld {
    /// No file at all, which is no fault of the disk: the package is not installed here.
    pub fn is_absent(&self) -> bool {
        matches!(self, Self::Absent { .. })
    }
}

impl std::fmt::Display for NoWorld {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Name { name } => write!(f, "package {name:?}: a package name"),
            Self::Absent {
                name,
                path: Some(path),
            } => write!(
                f,
                "package {name}: no WASM component here ({} is absent)",
                path.display()
            ),
            Self::Absent { name, path: None } => write!(
                f,
                "package {name}: no WASM component here (no component store)"
            ),
            Self::Unreadable { name, path, error } => write!(
                f,
                "package {name}: its component {} cannot be read: {error}",
                path.display()
            ),
            Self::NotComponent { name, path, error } => write!(
                f,
                "package {name}: its component {} is not one this broker runs: {error}",
                path.display()
            ),
        }
    }
}

impl std::error::Error for NoWorld {}

/// `<name>.wasm` in the first of `roots` that has it. A store that cannot be asked (any error
/// but "not found") is an answer of its own and never "absent", unless another store has the file.
fn locate_in(roots: &[PathBuf], name: &str) -> Result<PathBuf, NoWorld> {
    let ok = !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    if !ok {
        return Err(NoWorld::Name { name: name.into() });
    }
    let file = format!("{name}.wasm");
    let mut unreadable = None;
    for root in roots {
        let path = root.join(&file);
        let fault = match std::fs::metadata(&path) {
            Ok(m) if m.is_file() => match listed(root, &file) {
                Ok(true) => return Ok(path),
                // a disk that does not tell `A` from `a` opens the file of another name
                Ok(false) => continue,
                Err(error) => (root.clone(), error),
            },
            Ok(_) => (path, std::io::Error::other("not a file")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => (path, error),
        };
        unreadable.get_or_insert(fault);
    }
    Err(match unreadable {
        Some((path, error)) => NoWorld::Unreadable {
            name: name.into(),
            path,
            error,
        },
        None => NoWorld::Absent {
            name: name.into(),
            path: roots.first().map(|r| r.join(&file)),
        },
    })
}

/// `dir` lists an entry of exactly the name `file`.
fn listed(dir: &std::path::Path, file: &str) -> std::io::Result<bool> {
    let mut fault = None;
    for entry in std::fs::read_dir(dir)? {
        match entry {
            Ok(e) if e.file_name() == file => return Ok(true),
            Ok(_) => {}
            Err(e) => fault = Some(e),
        }
    }
    fault.map_or(Ok(false), Err)
}

fn world_in(roots: &[PathBuf], name: &str) -> Result<ComponentWorld, NoWorld> {
    let path = locate_in(roots, name)?;
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(error) => {
            return Err(NoWorld::Unreadable {
                name: name.into(),
                path,
                error,
            })
        }
    };
    wyrm_wasm_host::component_world(&bytes).map_err(|error| NoWorld::NotComponent {
        name: name.into(),
        path,
        error,
    })
}

fn component_path(name: &str) -> Result<PathBuf, DriverError> {
    let roots = ROOTS.read().unwrap_or_else(|p| p.into_inner());
    locate_in(&roots, name).map_err(|e| match e {
        NoWorld::Absent { .. } => {
            DriverError::Transport(format!("no component for package {name}"))
        }
        e => DriverError::Transport(e.to_string()),
    })
}

/// The world of package `name`'s component, or why it has none: the file is not there, it cannot
/// be read, or it is no component of this host. It reads the file: not on an async worker.
pub fn read_package_world(name: &str) -> Result<ComponentWorld, NoWorld> {
    let roots = ROOTS.read().unwrap_or_else(|p| p.into_inner()).clone();
    world_in(&roots, name)
}

/// The world of package `name`'s component: `App` runs as driver `app`, `Driver` and `Point` as
/// driver `wasm`. `None` when there is no such component or it is none of these; a caller that
/// must tell "absent" from "cannot be read" takes [`read_package_world`].
pub fn package_world(name: &str) -> Option<ComponentWorld> {
    read_package_world(name).ok()
}

/// Run the instance: init, then reads and writes until the transport drops.
fn serve(
    mut d: LinkDriver,
    rx: std::sync::mpsc::Receiver<Req>,
    started: oneshot::Sender<Result<(), String>>,
) {
    if let Err(e) = d.start() {
        let _ = started.send(Err(e.to_string()));
        return;
    }
    let _ = started.send(Ok(()));
    while let Ok(req) = rx.recv() {
        match req {
            Req::Read(points, reply) => {
                let _ = reply.send(read_all(points, |cfg| d.read(cfg)));
            }
            Req::Write(cfg, value, reply) => {
                let _ = reply.send(d.write(&cfg, &value).map_err(|e| e.to_string()));
            }
        }
    }
}

impl Transport {
    fn send(&self, req: Req) -> Result<(), DriverError> {
        self.tx.try_send(req).map_err(|e| match e {
            TrySendError::Full(_) => DriverError::Device("component busy".into()),
            TrySendError::Disconnected(_) => DriverError::Transport("component stopped".into()),
        })
    }
}

pub struct Wasm;

impl Driver for Wasm {
    const NAME: &'static str = "wasm";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    type Conn = Conn;
    type Dev = Dev;
    type Point = Point;
    type Transport = Transport;
    type Plan = Vec<(PointId, Point)>;

    async fn open(conn: &Conn) -> Result<Transport, DriverError> {
        let net = NetPolicy::parse(&conn.net).map_err(|e| DriverError::Transport(e.to_string()))?;
        let config =
            json_cbor("config", &conn.config).map_err(|e| DriverError::Transport(e.to_string()))?;
        let path = component_path(&conn.component)?;
        let bytes = std::fs::read(&path)
            .map_err(|e| DriverError::Transport(format!("component {}: {e}", conn.component)))?;
        let art = host()?
            .load::<DriverWorld>(&bytes)
            .map_err(|e| DriverError::Transport(e.to_string()))?;
        let call = Duration::from_millis(conn.call_ms.clamp(10, 10_000).into());
        let limits = Limits {
            time: call,
            ..Limits::LINK
        };
        let driver = LinkDriver::new(Slot::new(art), config, limits, net);
        let (tx, rx) = sync_channel(4);
        let (started, ready) = oneshot::channel();
        std::thread::Builder::new()
            .name("wyrm-wasm-link".into())
            .spawn(move || serve(driver, rx, started))
            .map_err(|e| DriverError::Transport(format!("thread: {e}")))?;
        match tokio::time::timeout(call + Duration::from_secs(1), ready).await {
            Ok(Ok(Ok(()))) => Ok(Transport { tx }),
            Ok(Ok(Err(e))) => Err(DriverError::Transport(format!("component init: {e}"))),
            _ => Err(DriverError::Transport("component init: no answer".into())),
        }
    }

    async fn ping(_t: &mut Transport, _dev: &Dev) -> Result<(), DriverError> {
        Ok(())
    }

    fn plan(_dev: &Dev, points: &[(PointId, Point)]) -> Self::Plan {
        points.to_vec()
    }

    async fn poll(
        t: &mut Transport,
        _dev: &Dev,
        plan: &Self::Plan,
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        let mut out = Vec::new();
        let mut ask = Vec::new();
        for (id, p) in plan {
            match json_cbor("cfg", &p.cfg) {
                Ok(cfg) => ask.push((id.clone(), cfg)),
                Err(e) => out.push((id.clone(), Err(e))),
            }
        }
        let (reply, answer) = oneshot::channel();
        if let Err(e) = t.send(Req::Read(ask.clone(), reply)) {
            out.extend(ask.into_iter().map(|(id, _)| (id, Err(e.clone()))));
            return out;
        }
        match answer.await {
            Ok(results) => out.extend(results),
            Err(_) => {
                let e = DriverError::Transport("component stopped".into());
                out.extend(ask.into_iter().map(|(id, _)| (id, Err(e.clone()))));
            }
        }
        out
    }

    async fn write(
        t: &mut Transport,
        _dev: &Dev,
        _id: &str,
        point: &Point,
        v: &Value,
    ) -> Result<(), DriverError> {
        let cfg = json_cbor("cfg", &point.cfg)?;
        let value = wyrm_core::codec::to_vec(v).map_err(|e| DriverError::Point(e.to_string()))?;
        let (reply, answer) = oneshot::channel();
        t.send(Req::Write(cfg, value, reply))?;
        answer
            .await
            .map_err(|_| DriverError::Transport("component stopped".into()))?
            .map_err(DriverError::Point)
    }

    fn point_meta(p: &Point) -> NodeMeta {
        let ty = match p.value {
            ValueType::Number => TypeCode::Number,
            ValueType::Bool => TypeCode::Bool,
            ValueType::Text => TypeCode::String,
            ValueType::Any => TypeCode::Dynamic,
        };
        let mut m = NodeMeta::leaf(ty).writable(if p.writable {
            Writable::Write
        } else {
            Writable::Never
        });
        if !p.unit.is_empty() {
            m = m.unit(p.unit.clone());
        }
        m
    }

    fn poll_period(p: &Point) -> Duration {
        Duration::from_secs_f64(p.poll_s)
    }

    fn ping_period(_dev: &Dev) -> Option<Duration> {
        None
    }

    /// A poll asks the component for each point in turn, each within the
    /// call time.
    fn io_timeout(conn: &Conn) -> Duration {
        Duration::from_millis(conn.call_ms.clamp(10, 10_000).into()) * 16 + Duration::from_secs(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readings_and_json() {
        let reading = |b: &[u8]| reading(b, &mut DecodeBudget::answer());
        assert_eq!(reading(&[0xa3, 0, 7, 1, 0, 2, 0]).unwrap(), Value::UInt(7));
        assert_eq!(reading(&[0x05]).unwrap(), Value::UInt(5));
        assert!(reading(&[0xff]).is_err());
        let b = json_cbor("cfg", r#"{"reg": 3, "name": "t"}"#).unwrap();
        let v: Value = wyrm_core::codec::from_slice(&b).unwrap();
        assert!(matches!(v, Value::Map(m) if m["reg"] == Value::UInt(3)));
        assert!(json_cbor("cfg", "{bad").is_err());
        assert!(component_path("../x").is_err());
        assert!(component_path("").is_err());
    }

    /// A store of its own for one test, empty.
    fn store(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("wyrm-wasm-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A component file that is not there, one that cannot be read and one that is no component
    /// are three answers, each with the package and the file in its text.
    #[test]
    fn a_component_that_cannot_be_read_is_not_an_absent_one() {
        let dir = store("world");
        let roots = [dir.clone()];
        // absent
        let e = world_in(&roots, "gone").unwrap_err();
        assert!(e.is_absent(), "{e}");
        let text = e.to_string();
        assert!(
            text.starts_with("package gone: no WASM component here"),
            "{text}"
        );
        assert!(
            text.contains(&dir.join("gone.wasm").display().to_string()),
            "{text}"
        );
        assert!(world_in(&[], "gone").unwrap_err().is_absent());
        // a store that is not there is an absent file, too
        assert!(world_in(&[dir.join("no-store")], "gone")
            .unwrap_err()
            .is_absent());
        // a directory in place of the file
        std::fs::create_dir(dir.join("folder.wasm")).unwrap();
        let e = world_in(&roots, "folder").unwrap_err();
        assert!(matches!(e, NoWorld::Unreadable { .. }), "{e}");
        assert!(
            e.to_string()
                .contains("folder.wasm cannot be read: not a file"),
            "{e}"
        );
        // the store is a file: stat answers ENOTDIR, which is not "not found"
        std::fs::write(dir.join("plain"), b"x").unwrap();
        let e = world_in(&[dir.join("plain")], "under").unwrap_err();
        let NoWorld::Unreadable { path, error, .. } = &e else {
            panic!("{e}")
        };
        assert_eq!(path, &dir.join("plain").join("under.wasm"));
        assert_ne!(error.kind(), std::io::ErrorKind::NotFound);
        assert!(
            e.to_string().starts_with("package under: its component "),
            "{e}"
        );
        // another store that has the file answers for it
        std::fs::write(dir.join("under.wasm"), b"not wasm").unwrap();
        let e = world_in(&[dir.join("plain"), dir.clone()], "under").unwrap_err();
        // garbage bytes
        assert!(matches!(e, NoWorld::NotComponent { .. }), "{e}");
        let text = e.to_string();
        assert!(
            text.contains("under.wasm is not one this broker runs: "),
            "{text}"
        );
        // a name is refused before any file is asked for
        let e = world_in(&roots, "../x").unwrap_err();
        assert!(matches!(e, NoWorld::Name { .. }), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file that is there and that this user may not open (not as root, who may).
    #[cfg(unix)]
    #[test]
    fn a_component_without_the_right_to_read_it_says_so() {
        use std::os::unix::fs::PermissionsExt;
        let dir = store("mode");
        let file = dir.join("closed.wasm");
        std::fs::write(&file, b"x").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read(&file).is_ok() {
            // root reads it all the same
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        let e = world_in(std::slice::from_ref(&dir), "closed").unwrap_err();
        let NoWorld::Unreadable { path, error, .. } = &e else {
            panic!("{e}")
        };
        assert_eq!(path, &file);
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_readings_of_a_poll_share_a_budget() {
        // `n` maps of one entry, bare or as a sample
        let maps = |n: u16, sample: bool| {
            let mut b = if sample { vec![0xa1, 0] } else { Vec::new() };
            b.push(0x99);
            b.extend(n.to_be_bytes());
            b.extend([0xa1, 0x60, 0xf6].repeat(n.into()));
            b
        };
        for sample in [false, true] {
            let poll = |sizes: &[u16]| {
                let points = sizes.iter().map(|n| (n.to_string(), Vec::new()));
                let mut n = sizes.iter();
                read_all(points.collect(), |_| Ok(maps(*n.next().unwrap(), sample)))
            };
            let over = |v: &Result<Value, DriverError>| matches!(v, Err(DriverError::Point(m)) if m.contains("bytes when decoded"));
            assert!(over(&poll(&[60_000])[0].1));
            // the third is too much after two; a small one still fits
            let all = poll(&[20_000, 20_000, 20_000, 1]);
            let refused: Vec<bool> = all.iter().map(|(_, v)| over(v)).collect();
            assert_eq!(refused, [false, false, true, false]);
            assert!(all[3].1.is_ok());
        }
    }
}
