//! What a link has of its component ([`Env`]): the driver's constants ([`Table`]), read once from
//! `describe`, and the config instance that answers `check` and `convert`.

use super::{at_least, short};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use wyrm_core::meta::Editor;
use wyrm_core::{ActionMeta, NodeMeta, TypeCode, Value};
use wyrm_driver_api::wire::{self, Checked, Config, Tier};
use wyrm_link_api::buffer::check_action_name;
use wyrm_link_api::Level as LogLevel;
use wyrm_link_sdk::driver::params::{Kind, ParamSpec};
use wyrm_link_sdk::driver::{Converted, FolderImport, Level};
use wyrm_link_sdk::{LinkError, Result};
use wyrm_wasm_host::{DriverHost, DriverRunner, Error, FrameworkArtifact, Limits, Signal};

/// Names that a component may add to the names of the process, bytes. They stay for the life of
/// the process (the framework takes names as `&'static str`).
const MAX_NAMES: usize = 256 << 10;
/// The names of all components together.
const MAX_ALL_NAMES: usize = 16 << 20;
/// Kinds of one level, params of one kind, choices of one param, actions of one table.
const MAX_KINDS: usize = 64;
const MAX_PARAMS: usize = 256;
const MAX_CHOICES: usize = 1024;
const MAX_ACTIONS: usize = 64;
/// Counters of a driver's own.
const MAX_COUNTERS: usize = 64;
/// After a config call that ran out of its time, no other is made for this long: a load of
/// thousands of points must not wait `call_ms` for each.
const REST: Duration = Duration::from_secs(10);
/// Fastest poll, ping and republish that a component may ask for.
const FASTEST: Duration = Duration::from_millis(10);
const SLOWEST: Duration = Duration::from_secs(365 * 24 * 3600);
/// Largest `io_timeout`.
const LONGEST_IO: Duration = Duration::from_secs(600);
/// Devices a listening connection may bring, whatever the driver says.
const MAX_DEVICES: u64 = 10_000;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

fn refuse(what: impl std::fmt::Display) -> LinkError {
    LinkError::invalid_parameter(format!("describe: {what}"))
}

// ---------- names ----------

#[derive(Default)]
struct Pool {
    names: HashSet<&'static str>,
    lists: HashSet<&'static [&'static str]>,
    bytes: usize,
}

static POOL: Mutex<Option<Pool>> = Mutex::new(None);

/// Names of a component as `&'static str`. The same name is kept once in a process, so a link
/// that starts again adds nothing.
#[derive(Default)]
struct Names {
    used: AtomicUsize,
}

impl Names {
    fn charge(&self, pool: &mut Pool, bytes: usize) -> Result<()> {
        let used = self.used.fetch_add(bytes, Ordering::Relaxed) + bytes;
        pool.bytes += bytes;
        if used > MAX_NAMES || pool.bytes > MAX_ALL_NAMES {
            pool.bytes -= bytes;
            return Err(refuse(format!(
                "more than {MAX_NAMES} bytes of names (all components: {MAX_ALL_NAMES})"
            )));
        }
        Ok(())
    }

    fn text(&self, s: &str) -> Result<&'static str> {
        let mut g = lock(&POOL);
        let pool = g.get_or_insert_default();
        if let Some(have) = pool.names.get(s) {
            return Ok(have);
        }
        self.charge(pool, s.len())?;
        let kept: &'static str = Box::leak(s.to_owned().into_boxed_str());
        pool.names.insert(kept);
        Ok(kept)
    }

    fn list(&self, all: &[String]) -> Result<&'static [&'static str]> {
        let list = all
            .iter()
            .map(|s| self.text(s))
            .collect::<Result<Vec<&'static str>>>()?;
        let mut g = lock(&POOL);
        let pool = g.get_or_insert_default();
        if let Some(have) = pool.lists.get(list.as_slice()) {
            return Ok(have);
        }
        self.charge(pool, std::mem::size_of_val(list.as_slice()))?;
        let kept: &'static [&'static str] = Box::leak(list.into_boxed_slice());
        pool.lists.insert(kept);
        Ok(kept)
    }

    /// A name for people, cut to its bound.
    fn shown(&self, s: String) -> Result<&'static str> {
        self.text(&wire::cut(s, wire::MAX_TEXT))
    }
}

// ---------- the driver's constants ----------

/// `describe`, checked.
pub struct Table {
    pub name: &'static str,
    pub rescan: Option<&'static str>,
    pub diagnostics: bool,
    pub diag_extra: &'static [&'static str],
    pub folders: bool,
    pub stale_while_waiting: bool,
    pub stale_misses: u32,
    conn: Vec<Kind>,
    dev: Vec<Kind>,
    point: Vec<Kind>,
    actions: Vec<(Level, String, Actions)>,
    pub root_imports: Actions,
    pub device_imports: Actions,
    pub reads_folder: Vec<String>,
}

type Actions = Vec<(&'static str, ActionMeta)>;

/// A name that becomes a segment of a key.
fn segment(what: &str, s: &str) -> Result<()> {
    if s.len() > wire::MAX_NAME {
        return Err(refuse(format!("{what}: at most {} bytes", wire::MAX_NAME)));
    }
    wyrm_core::keyspace::validate_segment(s).map_err(|e| refuse(format!("{what}: {e}")))
}

fn at_most<T>(what: &str, v: &[T], n: usize) -> Result<()> {
    match v.len() > n {
        true => Err(refuse(format!("{what}: {}, at most {n}", v.len()))),
        false => Ok(()),
    }
}

/// The fields of a node of the tree that are the framework's: no param of the level has such a
/// name. `kind` is one only where a level has several.
fn structural(tier: Tier) -> &'static [&'static str] {
    match tier {
        Tier::Conn => &["name", "display", "enabled", "devices"],
        Tier::Dev => &["name", "display", "enabled", "points", "folders"],
        Tier::Point => &["name", "display"],
    }
}

fn param(names: &Names, tier: Tier, many: bool, p: wire::ParamDef) -> Result<ParamSpec> {
    segment("param", &p.name)?;
    if structural(tier).contains(&p.name.as_str()) || (many && p.name == "kind") {
        return Err(refuse(format!("param {:?}: a field of the tree", p.name)));
    }
    at_most("choices", &p.enum_values, MAX_CHOICES)?;
    if p.enum_values.iter().any(|v| v.len() > wire::MAX_NAME) {
        return Err(refuse(format!("param {:?}: a choice is too long", p.name)));
    }
    let ty = TypeCode::try_from(p.ty)
        .map_err(|_| refuse(format!("param {:?}: unknown type {}", p.name, p.ty)))?;
    let spec = ParamSpec {
        name: names.text(&p.name)?,
        ty,
        default: p.default,
        enum_values: names.list(&p.enum_values)?,
        min: p.min,
        max: p.max,
        secret: p.secret,
        dest: p.dest,
        desc: names.shown(p.desc)?,
        display: names.shown(p.display)?,
        placeholder: names.shown(p.placeholder)?,
        editor: p.editor.as_deref().and_then(Editor::from_name),
    };
    Ok(spec)
}

fn kinds(names: &Names, tier: Tier, all: Vec<wire::KindDef>) -> Result<Vec<Kind>> {
    let level = tier.name();
    at_most(level, &all, MAX_KINDS)?;
    let many = all.len() > 1;
    if all.is_empty() {
        return Err(refuse(format!("{level}: no kind")));
    }
    let mut out: Vec<Kind> = Vec::with_capacity(all.len());
    for k in all {
        // the one kind of a level may have no name
        if many || !k.id.is_empty() {
            segment(level, &k.id)?;
        }
        if out.iter().any(|o| o.id == k.id) {
            return Err(refuse(format!("{level}: the kind {:?} twice", k.id)));
        }
        at_most("params", &k.params, MAX_PARAMS)?;
        let schema = k
            .params
            .into_iter()
            .map(|p| param(names, tier, many, p))
            .collect::<Result<Vec<_>>>()?;
        let mut seen = HashSet::new();
        if let Some(p) = schema.iter().find(|p| !seen.insert(p.name)) {
            return Err(refuse(format!("{level}: the param {:?} twice", p.name)));
        }
        out.push(Kind {
            id: names.text(&k.id)?,
            display: names.shown(k.display)?,
            schema,
        });
    }
    Ok(out)
}

fn actions(names: &Names, all: Vec<wire::ActionDef>) -> Result<Actions> {
    at_most("actions", &all, MAX_ACTIONS)?;
    all.into_iter()
        .map(|a| {
            check_action_name(&a.name).map_err(|e| refuse(e.msg))?;
            Ok((names.text(&a.name)?, a.meta))
        })
        .collect()
}

impl Table {
    fn read(names: &Names, d: wire::Describe) -> Result<Self> {
        segment("name", &d.name)?;
        if let Some(r) = &d.rescan {
            check_action_name(r).map_err(|e| refuse(e.msg))?;
        }
        at_most("counters", &d.diag_extra, MAX_COUNTERS)?;
        for c in &d.diag_extra {
            segment("counter", c)?;
        }
        at_most("action tables", &d.actions, 2 * MAX_KINDS)?;
        at_most("reads_folder", &d.reads_folder, MAX_ACTIONS)?;
        Ok(Self {
            name: names.text(&d.name)?,
            rescan: d.rescan.as_deref().map(|r| names.text(r)).transpose()?,
            diagnostics: d.diagnostics,
            diag_extra: names.list(&d.diag_extra)?,
            folders: d.folders,
            stale_while_waiting: d.stale_while_waiting,
            stale_misses: d.stale_misses.max(1),
            conn: kinds(names, Tier::Conn, d.conn)?,
            dev: kinds(names, Tier::Dev, d.dev)?,
            point: kinds(names, Tier::Point, d.point)?,
            actions: d
                .actions
                .into_iter()
                .map(|t| Ok((t.level(), t.kind, actions(names, t.actions)?)))
                .collect::<Result<_>>()?,
            root_imports: actions(names, d.root_imports)?,
            device_imports: actions(names, d.device_imports)?,
            reads_folder: d.reads_folder,
        })
    }

    pub fn kinds(&self, tier: Tier) -> &[Kind] {
        match tier {
            Tier::Conn => &self.conn,
            Tier::Dev => &self.dev,
            Tier::Point => &self.point,
        }
    }

    pub fn actions(&self, level: Level, kind: &str) -> Actions {
        self.actions
            .iter()
            .find(|(l, k, _)| *l == level && k == kind)
            .map(|(_, _, a)| a.clone())
            .unwrap_or_default()
    }
}

// ---------- the answers of `check` ----------

/// What the framework asks of a node with some config, in its own types.
pub enum Facts {
    Conn {
        io_timeout: Duration,
        listens: bool,
        max_devices: usize,
    },
    Dev {
        ping: Option<Duration>,
        read_back_on_error: bool,
        republish: Option<Duration>,
    },
    Point {
        poll: Duration,
        /// CBOR of the meta: thousands of points have one each.
        meta: Vec<u8>,
        actions: Actions,
    },
}

/// A checked config, or why it is refused.
pub type Verdict = std::result::Result<Arc<Facts>, LinkError>;

/// The meta of a point as a driver may give it: what the framework and the broker write of a node
/// is theirs.
fn point_meta(bytes: &[u8]) -> Result<Vec<u8>> {
    let m: NodeMeta = wire::decode("meta", bytes, wire::MAX_POINT_META)?;
    if m.ty.is_none() {
        return Err(refuse("a point without a type"));
    }
    let kept = NodeMeta {
        is: m.is,
        ty: m.ty,
        unit: m.unit,
        enum_values: m.enum_values,
        writable: m.writable,
        attr: m.attr,
        display: m.display,
        ..NodeMeta::default()
    };
    Ok(wyrm_core::codec::encode_to_vec(&kept))
}

fn facts(names: &Names, tier: Tier, c: Checked) -> Verdict {
    if let Some(f) = c.refused {
        return Err(f.into());
    }
    let period = |us| at_least(us, FASTEST, SLOWEST);
    Ok(Arc::new(match (tier, c.conn, c.dev, c.point) {
        (Tier::Conn, Some(c), None, None) => Facts::Conn {
            io_timeout: at_least(c.io_timeout_us, FASTEST, LONGEST_IO),
            listens: c.listens,
            max_devices: usize::try_from(c.max_devices.min(MAX_DEVICES)).unwrap_or(0),
        },
        (Tier::Dev, None, Some(d), None) => Facts::Dev {
            ping: d.ping_us.map(period),
            read_back_on_error: d.read_back_on_error,
            republish: d.republish_us.map(period),
        },
        (Tier::Point, None, None, Some(p)) => Facts::Point {
            poll: period(p.poll_us),
            meta: point_meta(&p.meta)?,
            actions: match p.actions.is_empty() {
                true => Vec::new(),
                false => actions(
                    names,
                    wire::decode("actions", &p.actions, wire::MAX_POINT_META)?,
                )?,
            },
        },
        _ => return Err(refuse("a check answered for another level")),
    }))
}

// ---------- the link's component ----------

/// The instance that checks params. It is made when it is needed and has no I/O.
#[derive(Default)]
struct ConfigSide {
    runner: Option<DriverRunner>,
    rest: Option<Instant>,
}

/// The component of one link.
pub struct Env {
    pub art: FrameworkArtifact,
    pub limits: Limits,
    pub host: Arc<Host>,
    pub table: Table,
    names: Names,
    config: Mutex<ConfigSide>,
    /// Answers for the configs that are parsed next, by level and CBOR. It is empty but during
    /// the load of a branch: a config may hold a secret.
    prepared: Mutex<HashMap<(Tier, Vec<u8>), Verdict>>,
    plans: AtomicU32,
}

/// The broker as an instance sees it.
pub struct Host {
    package: String,
    link: String,
}

impl DriverHost for Host {
    fn log(&self, level: LogLevel, msg: &str) {
        let (package, link) = (&self.package, &self.link);
        match level {
            LogLevel::Debug => tracing::debug!(%link, %package, "{msg}"),
            LogLevel::Info => tracing::info!(%link, %package, "{msg}"),
            LogLevel::Warn => tracing::warn!(%link, %package, "{msg}"),
            LogLevel::Error => tracing::error!(%link, %package, "{msg}"),
        }
    }

    fn random(&self, out: &mut [u8]) -> bool {
        wyrm_core::rand::fill(out).is_ok()
    }
}

/// The text of a trap, for a status or an answer.
pub fn trap(e: &Error) -> String {
    wire::cut(format!("component: {e}"), wire::MAX_TEXT)
}

impl Env {
    pub fn new(
        art: FrameworkArtifact,
        limits: Limits,
        package: &str,
        link: &str,
    ) -> Result<Arc<Self>> {
        let host = Arc::new(Host {
            package: package.to_owned(),
            link: link.to_owned(),
        });
        let mut runner = DriverRunner::new(&art, limits, host.clone(), Signal::default())
            .map_err(|e| LinkError::internal(trap(&e)))?;
        let told = runner
            .describe()
            .map_err(|e| LinkError::internal(trap(&e)))?;
        let told: wire::Describe = wire::decode("describe", &told, wire::MAX_REPLY)?;
        let names = Names::default();
        let version = wire::cut(told.version.clone(), 64);
        let table = Table::read(&names, told)?;
        tracing::info!(
            %link, %package, driver = table.name, %version, sha256 = short(art.sha256()),
            "driver component loaded"
        );
        Ok(Arc::new(Self {
            art,
            limits,
            host,
            table,
            names,
            config: Mutex::new(ConfigSide {
                runner: Some(runner),
                rest: None,
            }),
            prepared: Mutex::default(),
            plans: AtomicU32::new(1),
        }))
    }

    /// A new instance, for a connection.
    pub fn instance(&self, signal: Signal) -> std::result::Result<DriverRunner, Error> {
        DriverRunner::new(&self.art, self.limits, self.host.clone(), signal)
    }

    pub fn next_plan(&self) -> u32 {
        self.plans.fetch_add(1, Ordering::Relaxed)
    }

    /// One call of the config instance. A trap makes a new instance for the next call; a call
    /// that ran out of time also stops the calls for [`REST`].
    fn config<R>(
        &self,
        f: impl FnOnce(&mut DriverRunner) -> std::result::Result<R, Error>,
    ) -> Result<R> {
        let mut c = lock(&self.config);
        if c.rest.is_some_and(|t| t > Instant::now()) {
            return Err(LinkError::new(
                wyrm_core::Status::Busy,
                "component: its last check took too long, try again later",
            ));
        }
        c.rest = None;
        let mut runner = match c.runner.take() {
            Some(r) => r,
            None => self
                .instance(Signal::default())
                .map_err(|e| LinkError::internal(trap(&e)))?,
        };
        match f(&mut runner) {
            Ok(r) => {
                c.runner = Some(runner);
                Ok(r)
            }
            Err(e) => {
                if matches!(e, Error::Time(_) | Error::Fuel(_)) {
                    c.rest = Some(Instant::now() + REST);
                }
                Err(LinkError::internal(trap(&e)))
            }
        }
    }

    /// `check` for the configs `wires` (CBOR each) of one level: as many verdicts.
    fn ask(&self, tier: Tier, wires: &[&[u8]]) -> Result<Vec<Verdict>> {
        let mut list = minicbor::Encoder::new(Vec::new());
        // Writing to a `Vec` does not fail.
        list.array(wires.len() as u64)
            .map_err(|e| LinkError::internal(e.to_string()))?;
        let mut list = list.into_writer();
        wires.iter().for_each(|w| list.extend_from_slice(w));
        let answer = self
            .config(|r| r.check(tier.code(), &list))?
            .map_err(|e| wire::fault(&e))?;
        let all: Vec<Checked> = wire::decode("check", &answer, wire::MAX_REPLY)?;
        if all.len() != wires.len() {
            return Err(LinkError::internal(format!(
                "component: check answered {} of {} configs",
                all.len(),
                wires.len()
            )));
        }
        Ok(all
            .into_iter()
            .map(|c| facts(&self.names, tier, c))
            .collect())
    }

    /// Ask for all of `wires` now, [`wire::MAX_CHECK`] in a call. A call that fails leaves its
    /// configs to [`Env::check`], which says why.
    pub fn prepare(&self, tier: Tier, wires: HashSet<Vec<u8>>) {
        let wires: Vec<Vec<u8>> = wires.into_iter().collect();
        for part in wires.chunks(wire::MAX_CHECK) {
            let refs: Vec<&[u8]> = part.iter().map(Vec::as_slice).collect();
            let verdicts = match self.ask(tier, &refs) {
                Ok(v) => v,
                Err(e) => {
                    tracing::debug!("check of {} configs: {}", part.len(), e.message);
                    continue;
                }
            };
            let mut p = lock(&self.prepared);
            for (w, v) in part.iter().zip(verdicts) {
                p.insert((tier, w.clone()), v);
            }
        }
    }

    pub fn settle(&self) {
        *lock(&self.prepared) = HashMap::new();
    }

    /// The verdict on one config.
    pub fn check(&self, tier: Tier, w: &[u8]) -> Verdict {
        {
            let p = lock(&self.prepared);
            // the key is built only when there is something to find
            if let Some(v) = (!p.is_empty())
                .then(|| p.get(&(tier, w.to_vec())))
                .flatten()
            {
                return v.clone();
            }
        }
        self.ask(tier, &[w])?
            .pop()
            .unwrap_or_else(|| Err(refuse("no answer")))
    }

    fn build(&self, action: &str, args: &Value, folder: bool) -> Result<wire::Built> {
        let args = wyrm_core::codec::value_to_vec(args);
        let b = self
            .config(|r| r.convert(action, &args, folder))?
            .map_err(|e| wire::fault(&e))?;
        let b: wire::Built = wire::decode("convert", &b, wire::MAX_REPLY)?;
        at_most("branches", &b.branches, wire::MAX_BRANCHES)?;
        Ok(b)
    }

    fn report(v: Value) -> BTreeMap<String, Value> {
        match v {
            Value::Map(m) => m,
            _ => BTreeMap::new(),
        }
    }

    pub fn convert(&self, action: &str, args: &Value) -> Result<Converted> {
        use wyrm_link_sdk::driver::branch;
        let b = self.build(action, args, false)?;
        let parse = |t: &String| {
            branch::parse(
                t,
                self.table.name,
                self.table.folders,
                &[branch::Level::Connection],
            )
        };
        Ok(Converted {
            connections: b.branches.iter().map(parse).collect::<Result<_>>()?,
            report: Self::report(b.report),
        })
    }

    pub fn convert_folder(&self, action: &str, args: &Value) -> Result<FolderImport> {
        use wyrm_link_sdk::driver::branch;
        let b = self.build(action, args, true)?;
        let [text] = b.branches.as_slice() else {
            return Err(LinkError::internal("component: convert: one folder"));
        };
        let folder = branch::parse(
            text,
            self.table.name,
            self.table.folders,
            &[branch::Level::Folder],
        )?;
        Ok(FolderImport {
            folder,
            overwrite: b.overwrite,
            merge: b.merge,
            report: Self::report(b.report),
        })
    }
}

/// A config of the tree as it goes to the component.
pub fn config_wire(kind: &str, params: &BTreeMap<String, Value>) -> Vec<u8> {
    wire::encode(&Config {
        kind: kind.to_owned(),
        params: Value::Map(params.clone()),
    })
}
