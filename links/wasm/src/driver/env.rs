//! What a link has of its component ([`Env`]): the driver's constants ([`Table`]), read once from
//! `describe`, and the config instance that answers `check` and `convert`.

use super::net::{Grants, Sockets};
use super::{at_least, short};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use wyrm_core::meta::Editor;
use wyrm_core::{ActionMeta, DecodeBudget, NodeMeta, TypeCode, Value};
use wyrm_driver_api::wire::{self, Checked, Config, Tier};
use wyrm_link_api::buffer::check_action_name;
use wyrm_link_api::serial::SerialPorts;
use wyrm_link_api::Level as LogLevel;
use wyrm_link_portable::io::{IoSetup, Peer, SerialOpener};
use wyrm_link_sdk::driver::erased::Refused;
use wyrm_link_sdk::driver::params::{Kind, ParamSpec, Reach, ReachPort, Transport};
use wyrm_link_sdk::driver::{branch, Converted, FolderImport, Level};
use wyrm_link_sdk::{LinkError, Result};
use wyrm_wasm_host::{
    DriverHost, DriverRunner, Error, FrameworkArtifact, Limits, NetPolicy, Signal,
};

/// Names that one package may add to the names of the process, bytes, over all its loads and
/// versions. The framework takes names as `&'static str`, so they stay for the life of the
/// process. There is no bound over all packages: with one, a package could use it up and the
/// others would not load.
const MAX_NAMES: usize = 256 << 10;
/// The defaults of the params of one kind, bytes: each node has them.
const MAX_DEFAULTS: usize = 4 << 10;
/// The time that config calls of one link may lose, in `call_ms`: by calls that failed, and by the
/// others what they took over their share, `call_ms` for [`wire::MAX_CHECK`] configs. Beyond it
/// there is no answer until a part of it is given back, one second for each [`GIVEN_BACK`]. So a
/// load of thousands of points does not wait `call_ms` for each, however the component spreads it.
const LOST: u32 = 30;
/// And never more than this: a start that waits holds a turn of the broker, and a stop waits for it.
const MOST_LOST: Duration = Duration::from_secs(60);
const GIVEN_BACK: u32 = 10;
/// A config whose check ran out of time alone is asked for again after the others, and after each
/// of these pauses: the machine may have been busy.
const AGAIN: [Duration; 2] = [Duration::from_millis(500), Duration::from_millis(1500)];
/// Log lines of the instances of one link in each [`LOG_WINDOW`].
const MAX_LOG_LINES: u32 = 100;
const LOG_WINDOW: Duration = Duration::from_secs(10);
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
    /// Bytes that each package has added.
    used: HashMap<String, usize>,
}

impl Pool {
    /// Keep all of `words` and `lists` for `package`, or none of them.
    fn keep(&mut self, package: &str, words: &[&str], lists: &[&[String]]) -> Result<()> {
        let new: HashSet<&str> = words
            .iter()
            .copied()
            .chain(lists.iter().copied().flatten().map(String::as_str))
            .filter(|w| !self.names.contains(w))
            .collect();
        let mut bytes: usize = new.iter().map(|w| w.len()).sum();
        let new_lists: HashSet<Vec<&str>> = lists
            .iter()
            .map(|l| l.iter().map(String::as_str).collect::<Vec<_>>())
            .filter(|l| !self.lists.contains(l.as_slice()))
            .collect();
        bytes += new_lists
            .iter()
            .map(|l| std::mem::size_of_val(l.as_slice()))
            .sum::<usize>();
        let used = self.used.get(package).copied().unwrap_or(0) + bytes;
        if used > MAX_NAMES {
            return Err(refuse(format!(
                "the package has more than {MAX_NAMES} bytes of names since the broker started"
            )));
        }
        if bytes > 0 {
            self.used.insert(package.to_owned(), used);
        }
        for w in new {
            self.names.insert(Box::leak(w.to_owned().into_boxed_str()));
        }
        for l in new_lists {
            let l: Vec<&'static str> = l
                .into_iter()
                .filter_map(|w| self.names.get(w).copied())
                .collect();
            self.lists.insert(Box::leak(l.into_boxed_slice()));
        }
        Ok(())
    }
}

static POOL: Mutex<Option<Pool>> = Mutex::new(None);

/// Names of a package as `&'static str`. The same name is kept once in a process, so a link
/// that starts again adds nothing.
struct Names {
    package: String,
}

impl Names {
    fn keep(&self, words: &[&str], lists: &[&[String]]) -> Result<()> {
        lock(&POOL)
            .get_or_insert_default()
            .keep(&self.package, words, lists)
    }

    fn text(&self, s: &str) -> Result<&'static str> {
        let mut g = lock(&POOL);
        let pool = g.get_or_insert_default();
        pool.keep(&self.package, &[s], &[])?;
        pool.names
            .get(s)
            .copied()
            .ok_or_else(|| refuse("a name is not kept"))
    }

    fn list(&self, all: &[String]) -> Result<&'static [&'static str]> {
        let mut g = lock(&POOL);
        let pool = g.get_or_insert_default();
        pool.keep(&self.package, &[], &[all])?;
        let l: Vec<&'static str> = all
            .iter()
            .filter_map(|w| pool.names.get(w.as_str()).copied())
            .collect();
        pool.lists
            .get(l.as_slice())
            .copied()
            .ok_or_else(|| refuse("a list is not kept"))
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

wyrm_core::name_enum! {
    /// The fields of a node of the tree that are the framework's.
    enum Field as "field of the tree" without codec {
        Kind => "kind",
        Name => "name",
        Display => "display",
        Enabled => "enabled",
        Devices => "devices",
        Points => "points",
        Folders => "folders",
        Imported => "imported",
    }
}

/// No param of level `tier` has the name of a field that the framework reads there. `many`: the
/// level has several kinds, and `kind` picks one. A connection never has a param `kind`: another
/// version may have several kinds, and then the stored tree has the id of one there.
fn is_taken(tier: Tier, many: bool, name: &str) -> bool {
    Field::from_name(name).is_some_and(|f| match f {
        Field::Name | Field::Display => true,
        Field::Enabled => tier != Tier::Point,
        Field::Devices | Field::Imported => tier == Tier::Conn,
        Field::Points | Field::Folders => tier == Tier::Dev,
        Field::Kind => many || tier == Tier::Conn,
    })
}

fn check_param(tier: Tier, many: bool, p: &mut wire::ParamDef) -> Result<()> {
    segment("param", &p.name)?;
    if is_taken(tier, many, &p.name) {
        return Err(refuse(format!("param {:?}: a field of the tree", p.name)));
    }
    if p.enum_values.iter().any(|v| v.len() > wire::MAX_NAME) {
        return Err(refuse(format!("param {:?}: a choice is too long", p.name)));
    }
    if [p.min, p.max].into_iter().flatten().any(f64::is_nan) {
        return Err(refuse(format!("param {:?}: a bound is no number", p.name)));
    }
    check_default(p)?;
    for text in [&mut p.desc, &mut p.display, &mut p.placeholder] {
        *text = wire::cut(std::mem::take(text), wire::MAX_TEXT);
    }
    Ok(())
}

/// The default is a plain value of its param: [`normalize`] copies it into each node.
///
/// [`normalize`]: wyrm_link_sdk::driver::params::normalize
fn check_default(p: &wire::ParamDef) -> Result<()> {
    let (ty, Some(v)) = (type_of(p)?, &p.default) else {
        return Ok(());
    };
    let fits = match (ty, v) {
        (TypeCode::Number, v) => v.as_f64().is_some_and(|x| {
            x.is_finite() && p.min.is_none_or(|m| x >= m) && p.max.is_none_or(|m| x <= m)
        }),
        (TypeCode::Bool, Value::Bool(_)) => true,
        (TypeCode::String, Value::Str(s)) => s.len() <= wire::MAX_TEXT,
        (TypeCode::Enum, Value::Str(s)) => p.enum_values.contains(s),
        _ => false,
    };
    match fits {
        true => Ok(()),
        false => Err(refuse(format!(
            "param {:?}: the default does not fit it",
            p.name
        ))),
    }
}

/// The mark of an address ([`Reach`]) is on a text of a connection that people see, and its port
/// is there. A device has none yet: the host opens the sockets for a connection. A kind of
/// connection has one serial port.
fn check_reach(tier: Tier, p: &wire::ParamDef, all: &[wire::ParamDef]) -> Result<()> {
    let Some(r) = &p.reach else {
        return Ok(());
    };
    let bad = |why: &str| Err(refuse(format!("param {:?}: reach: {why}", p.name)));
    let Some(over) = Transport::from_name(&r.over) else {
        return bad("only tcp, udp and serial");
    };
    if tier != Tier::Conn {
        return bad("only on a connection");
    }
    if p.secret || type_of(p)? != TypeCode::String {
        return bad("the address is a text that is no secret");
    }
    if over == Transport::Serial {
        let ports = all.iter().filter_map(|p| p.reach.as_ref());
        let ports = ports.filter(|r| r.over == Transport::Serial.name()).count();
        return match (&r.param, r.default_port) {
            (None, None) if ports == 1 => Ok(()),
            (None, None) => bad("a connection has one serial port"),
            _ => bad("a serial port has no port number"),
        };
    }
    match (&r.param, r.default_port) {
        (None, Some(_)) => Ok(()),
        (Some(port), None) => match all.iter().find(|o| o.name == *port) {
            Some(o) if !o.secret && type_of(o)? == TypeCode::Number => Ok(()),
            _ => bad("its port is no number param"),
        },
        _ => bad("one of param and default_port"),
    }
}

/// A mark that [`check_reach`] let pass.
fn reach(names: &Names, r: wire::ReachDef) -> Result<Reach> {
    let port = |r: wire::ReachDef| {
        Ok::<_, LinkError>(match (r.param, r.default_port) {
            (Some(p), _) => ReachPort::Param(names.text(&p)?),
            (None, p) => ReachPort::Default(p.unwrap_or(0)),
        })
    };
    Ok(match Transport::from_name(&r.over) {
        Some(Transport::Tcp) => Reach::Tcp(port(r)?),
        Some(Transport::Udp) => Reach::Udp(port(r)?),
        Some(Transport::Serial) => Reach::Serial,
        None => return Err(refuse("reach: only tcp, udp and serial")),
    })
}

fn text_len(v: &Value) -> usize {
    match v {
        Value::Str(s) => s.len(),
        _ => 0,
    }
}

fn type_of(p: &wire::ParamDef) -> Result<TypeCode> {
    TypeCode::try_from(p.ty)
        .map_err(|_unknown| refuse(format!("param {:?}: unknown type {}", p.name, p.ty)))
}

fn check_kinds(tier: Tier, all: &mut [wire::KindDef]) -> Result<()> {
    let level = tier.name();
    let many = all.len() > 1;
    if all.is_empty() {
        return Err(refuse(format!("{level}: no kind")));
    }
    let mut ids = HashSet::new();
    for k in all {
        // the one kind of a level may have no name
        if many || !k.id.is_empty() {
            segment(level, &k.id)?;
        }
        if !ids.insert(k.id.clone()) {
            return Err(refuse(format!("{level}: the kind {:?} twice", k.id)));
        }
        k.display = wire::cut(std::mem::take(&mut k.display), wire::MAX_TEXT);
        let defaults = k.params.iter().filter_map(|p| p.default.as_ref());
        if defaults.map(text_len).sum::<usize>() > MAX_DEFAULTS {
            return Err(refuse(format!(
                "{level}: more than {MAX_DEFAULTS} bytes of defaults"
            )));
        }
        for p in &k.params {
            check_reach(tier, p, &k.params)?;
        }
        let mut seen = HashSet::new();
        for p in &mut k.params {
            check_param(tier, many, p)?;
            if !seen.insert(p.name.as_str()) {
                return Err(refuse(format!("{level}: the param {:?} twice", p.name)));
            }
        }
    }
    Ok(())
}

/// One table: each node of its kind has a copy.
fn check_actions(all: &[wire::ActionDef]) -> Result<()> {
    at_most("actions", all, wire::MAX_ACTIONS)?;
    // the bounds of a point's table: each node keeps its own copy
    wire::decode_of_point::<wire::Actions>("actions", &wire::encode(&all))?;
    all.iter()
        .try_for_each(|a| check_action_name(&a.name).map_err(|e| refuse(e.msg)))
}

fn read_describe(bytes: &[u8]) -> Result<wire::Describe> {
    wire::decode("describe", bytes, wire::MAX_DESCRIBE)
}

/// Everything of `d` within its bounds; texts for people are cut to theirs.
fn check(d: &mut wire::Describe) -> Result<()> {
    segment("name", &d.name)?;
    // the name for people of the root action `rescan`, not the name of an action
    if let Some(r) = &mut d.rescan {
        *r = wire::cut(std::mem::take(r), wire::MAX_TEXT);
    }
    for c in &d.diag_extra {
        segment("counter", c)?;
    }
    for a in &d.reads_folder {
        check_action_name(a).map_err(|e| refuse(e.msg))?;
    }
    check_kinds(Tier::Conn, &mut d.conn)?;
    check_kinds(Tier::Dev, &mut d.dev)?;
    check_kinds(Tier::Point, &mut d.point)?;
    d.actions
        .iter()
        .try_for_each(|t| match t.kind.len() > wire::MAX_NAME {
            true => Err(refuse("actions: a kind is too long")),
            false => check_actions(&t.actions),
        })?;
    check_actions(&d.root_imports)?;
    check_actions(&d.device_imports)
}

/// Keep every name of a checked `d`, or none: a component that is refused leaves nothing.
fn keep_names(names: &Names, d: &wire::Describe) -> Result<()> {
    let mut words: Vec<&str> = vec![&d.name];
    let mut lists: Vec<&[String]> = vec![&d.diag_extra];
    words.extend(d.rescan.as_deref());
    for k in d.conn.iter().chain(&d.dev).chain(&d.point) {
        words.extend([k.id.as_str(), k.display.as_str()]);
        for p in &k.params {
            words.extend([&p.name, &p.desc, &p.display, &p.placeholder].map(String::as_str));
            lists.push(&p.enum_values);
        }
    }
    let actions = d.actions.iter().flat_map(|t| &t.actions);
    let imports = d.root_imports.iter().chain(&d.device_imports);
    words.extend(actions.chain(imports).map(|a| a.name.as_str()));
    names.keep(&words, &lists)
}

fn param(names: &Names, p: wire::ParamDef) -> Result<ParamSpec> {
    Ok(ParamSpec {
        name: names.text(&p.name)?,
        ty: type_of(&p)?,
        default: p.default,
        enum_values: names.list(&p.enum_values)?,
        min: p.min,
        max: p.max,
        secret: p.secret,
        dest: p.dest,
        desc: names.text(&p.desc)?,
        display: names.text(&p.display)?,
        placeholder: names.text(&p.placeholder)?,
        editor: p.editor.as_deref().and_then(Editor::from_name),
        reach: p.reach.map(|r| reach(names, r)).transpose()?,
    })
}

fn kinds(names: &Names, all: Vec<wire::KindDef>) -> Result<Vec<Kind>> {
    all.into_iter()
        .map(|k| {
            Ok(Kind {
                id: names.text(&k.id)?,
                display: names.text(&k.display)?,
                schema: k
                    .params
                    .into_iter()
                    .map(|p| param(names, p))
                    .collect::<Result<_>>()?,
            })
        })
        .collect()
}

fn actions(names: &Names, all: Vec<wire::ActionDef>) -> Result<Actions> {
    check_actions(&all)?;
    let words: Vec<&str> = all.iter().map(|a| a.name.as_str()).collect();
    names.keep(&words, &[])?;
    all.into_iter()
        .map(|a| Ok((names.text(&a.name)?, a.meta)))
        .collect()
}

impl Table {
    fn read(names: &Names, mut d: wire::Describe) -> Result<Self> {
        check(&mut d)?;
        keep_names(names, &d)?;
        Ok(Self {
            name: names.text(&d.name)?,
            rescan: d.rescan.as_deref().map(|r| names.text(r)).transpose()?,
            diagnostics: d.diagnostics,
            diag_extra: names.list(&d.diag_extra)?,
            folders: d.folders,
            stale_while_waiting: d.stale_while_waiting,
            stale_misses: d.stale_misses.max(1),
            conn: kinds(names, d.conn)?,
            dev: kinds(names, d.dev)?,
            point: kinds(names, d.point)?,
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

/// A checked config, or why there is none.
pub type Verdict = std::result::Result<Arc<Facts>, Refused>;

/// The meta of a point as a driver may give it: what the framework and the broker write of a node
/// is theirs.
fn point_meta(bytes: &[u8]) -> Result<Vec<u8>> {
    let m: NodeMeta = wire::decode_of_point("meta", bytes)?;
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
        return Err(LinkError::from(f).into());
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
                    wire::decode_of_point::<wire::Actions>("actions", &p.actions)?.0,
                )?,
            },
        },
        _ => return Err(refuse("a check answered for another level").into()),
    }))
}

// ---------- the link's component ----------

/// The instance that checks params. It is made when it is needed and has no I/O.
struct ConfigSide {
    runner: Option<DriverRunner>,
    /// Of [`LOST`], as of `since`.
    lost: Duration,
    since: Instant,
    /// Configs in the next `check`: fewer after one that was slow, more after a fast one.
    batch: usize,
}

impl ConfigSide {
    fn new(runner: DriverRunner) -> Self {
        Self {
            runner: Some(runner),
            lost: Duration::ZERO,
            since: Instant::now(),
            batch: wire::MAX_CHECK,
        }
    }

    /// The time lost is within [`LOST`].
    fn may_call(&mut self, call: Duration) -> bool {
        let now = Instant::now();
        let back = now.saturating_duration_since(self.since) / GIVEN_BACK;
        self.lost = self.lost.saturating_sub(back);
        self.since = now;
        self.lost < (call * LOST).min(MOST_LOST)
    }

    /// A call for `n` configs took `took` of `most`.
    fn took(&mut self, n: usize, took: Duration, most: Duration, failed: bool) {
        let share = match failed {
            true => Duration::ZERO,
            false => most.mul_f64(n as f64 / wire::MAX_CHECK as f64),
        };
        self.lost += took.saturating_sub(share);
        if took > most / 2 {
            self.batch = (n / 2).max(1);
        } else if !failed && took < most / 8 {
            self.batch = (self.batch * 2).min(wire::MAX_CHECK);
        }
    }
}

/// Why a config call has no answer.
enum Failed {
    /// It ran out of its time.
    Time,
    /// It is not made: [`LOST`].
    Spent,
    /// It trapped, or answered what is no answer.
    Broken(LinkError),
}

impl Failed {
    fn into_error(self, call: Duration) -> LinkError {
        match self {
            Self::Time => LinkError::timeout(format!(
                "component: more than {} ms, the call_ms of the link",
                call.as_millis()
            )),
            Self::Spent => LinkError::new(
                wyrm_core::Status::Busy,
                "component: its last checks took too long, try again later",
            ),
            Self::Broken(e) => e,
        }
    }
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
    /// A config had no answer ([`LOST`]) since [`Env::retry`].
    unanswered: AtomicBool,
    /// The link's `net` list.
    net: NetPolicy,
    serial: SerialPorts,
    opener: SerialOpener,
    /// Datagrams dropped because of their sender, of all connections.
    pub dropped: Arc<AtomicU64>,
}

/// The broker as an instance sees it.
pub struct Host {
    package: String,
    link: String,
    logged: Mutex<Logged>,
}

impl Host {
    fn new(package: &str, link: &str) -> Self {
        Self {
            package: package.to_owned(),
            link: link.to_owned(),
            logged: Mutex::new(Logged {
                since: Instant::now(),
                lines: 0,
            }),
        }
    }
}

/// The lines of one [`LOG_WINDOW`].
struct Logged {
    since: Instant,
    lines: u32,
}

impl Logged {
    /// A line now: is it written, and how many of the last window were not.
    fn line(&mut self, now: Instant) -> (bool, u32) {
        let mut dropped = 0;
        if now.saturating_duration_since(self.since) >= LOG_WINDOW {
            dropped = self.lines.saturating_sub(MAX_LOG_LINES);
            *self = Self {
                since: now,
                lines: 0,
            };
        }
        self.lines = self.lines.saturating_add(1);
        (self.lines <= MAX_LOG_LINES, dropped)
    }
}

impl DriverHost for Host {
    fn log(&self, level: LogLevel, msg: &str) {
        let (package, link) = (&self.package, &self.link);
        let (written, dropped) = lock(&self.logged).line(Instant::now());
        if dropped > 0 {
            tracing::warn!(%link, %package, "{dropped} more log lines of the component");
        }
        if !written {
            return;
        }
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

/// What the params of a link let all of its connections reach.
pub struct LinkReach {
    pub net: NetPolicy,
    /// Ports that a connection may name though nobody entered them in it.
    pub serial: SerialPorts,
    pub opener: SerialOpener,
}

impl Env {
    pub fn new(
        art: FrameworkArtifact,
        limits: Limits,
        package: &str,
        link: &str,
        reach: LinkReach,
    ) -> Result<Arc<Self>> {
        let host = Arc::new(Host::new(package, link));
        let ask = || {
            let mut r = DriverRunner::new(&art, limits, host.clone(), Signal::default())?;
            let told = r.describe()?;
            Ok::<_, Error>((r, told))
        };
        let mut told = ask();
        for pause in AGAIN {
            if !matches!(told, Err(Error::Time(_) | Error::Fuel(_))) {
                break;
            }
            std::thread::sleep(pause);
            told = ask();
        }
        let (runner, told) = told.map_err(|e| LinkError::internal(trap(&e)))?;
        let told = read_describe(&told)?;
        let names = Names {
            package: package.to_owned(),
        };
        let version = wire::cut(told.version.clone(), 64);
        let table = Table::read(&names, told)?;
        tracing::info!(
            %link, %package, driver = table.name, %version, sha256 = short(art.sha256()),
            "driver component loaded"
        );
        super::net::loaded(art.sha256(), table.kinds(Tier::Conn));
        Ok(Arc::new(Self {
            art,
            limits,
            host,
            table,
            names,
            config: Mutex::new(ConfigSide::new(runner)),
            prepared: Mutex::default(),
            plans: AtomicU32::new(1),
            unanswered: AtomicBool::new(false),
            net: reach.net,
            serial: reach.serial,
            opener: reach.opener,
            dropped: Arc::default(),
        }))
    }

    /// A new instance, for a connection.
    pub fn instance(&self, signal: Signal) -> std::result::Result<DriverRunner, Error> {
        DriverRunner::new(&self.art, self.limits, self.host.clone(), signal)
    }

    /// The link's `net` list lets it send to `p`.
    pub fn may_reach(&self, p: &Peer) -> bool {
        p.within(&self.net)
    }

    /// The link's `serial` list has the port `path`.
    pub fn has_port(&self, path: &str) -> bool {
        self.serial
            .names()
            .any(|n| self.serial.path(n) == Some(path))
    }

    /// What a connection that is opened now has: sockets within the link's `net` list and its
    /// grants, and the serial port of its grants.
    /// `handles`: the last handle of the thread so far.
    pub fn sockets(&self, grants: Grants, handles: &Arc<AtomicU32>) -> Sockets {
        let setup = IoSetup {
            peers: grants.peers,
            after: handles.load(Ordering::Relaxed),
            dropped: self.dropped.clone(),
            ..IoSetup::of(self.net.clone())
        };
        Sockets::new(setup, grants.port, self.opener.clone(), handles.clone())
    }

    pub fn next_plan(&self) -> u32 {
        self.plans.fetch_add(1, Ordering::Relaxed)
    }

    /// One call of the config instance, for `n` configs. It blocks its thread, up to `call_ms` of
    /// each caller before it: not for an async worker. A trap makes a new instance for the next
    /// call.
    fn config<R>(
        &self,
        n: usize,
        f: impl FnOnce(&mut DriverRunner) -> std::result::Result<R, Error>,
    ) -> std::result::Result<R, Failed> {
        let mut c = lock(&self.config);
        if !c.may_call(self.limits.time) {
            return Err(Failed::Spent);
        }
        let begun = Instant::now();
        let mut runner = match c.runner.take() {
            Some(r) => r,
            // it says nothing of the configs
            None => self.instance(Signal::default()).map_err(|e| {
                tracing::warn!(link = %self.host.link, "no instance: {}", trap(&e));
                Failed::Spent
            })?,
        };
        let r = f(&mut runner);
        c.took(n, begun.elapsed(), self.limits.time, r.is_err());
        match r {
            Ok(r) => {
                c.runner = Some(runner);
                Ok(r)
            }
            Err(Error::Time(_) | Error::Fuel(_)) => Err(Failed::Time),
            Err(e) => Err(Failed::Broken(LinkError::internal(trap(&e)))),
        }
    }

    /// One `check` for the configs `wires` (CBOR each) of one level: as many verdicts.
    fn ask(&self, tier: Tier, wires: &[&[u8]]) -> std::result::Result<Vec<Verdict>, Failed> {
        let mut list = minicbor::Encoder::new(Vec::new());
        // Writing to a `Vec` does not fail.
        list.array(wires.len() as u64)
            .map_err(|e| Failed::Broken(LinkError::internal(e.to_string())))?;
        let mut list = list.into_writer();
        wires.iter().for_each(|w| list.extend_from_slice(w));
        let answer = self
            .config(wires.len(), |r| r.check(tier.code(), &list))?
            .map_err(|e| Failed::Broken(wire::fault(&e)))?;
        let all: Vec<Checked> = wire::decode_list("check", &answer, wire::MAX_REPLY, wires.len())
            .map_err(Failed::Broken)?;
        Ok(all
            .into_iter()
            .map(|c| facts(&self.names, tier, c))
            .collect())
    }

    /// The verdicts on `wires`, in their order. A call that fails says nothing of its configs: they
    /// are asked for again in halves, so a config that breaks the check, or takes too long, is
    /// refused alone. When the time for that is spent, the rest has no answer.
    fn verdicts(&self, tier: Tier, wires: &[&[u8]]) -> Vec<Verdict> {
        let mut out: Vec<Option<Verdict>> = vec![None; wires.len()];
        let mut todo: Vec<_> = std::iter::once(0..wires.len()).collect();
        let mut late = Vec::new();
        while let Some(part) = todo.pop() {
            let most = lock(&self.config).batch;
            if part.len() > most {
                todo.push(part.start + most..part.end);
                todo.push(part.start..part.start + most);
                continue;
            }
            match self.ask(tier, &wires[part.clone()]) {
                Ok(all) => out[part]
                    .iter_mut()
                    .zip(all)
                    .for_each(|(o, v)| *o = Some(v)),
                Err(Failed::Spent) => return self.answered(out),
                Err(Failed::Time) if part.len() == 1 => late.push(part.start),
                Err(Failed::Broken(e)) if part.len() == 1 => {
                    out[part.start] = Some(Err(e.into()));
                }
                Err(Failed::Time | Failed::Broken(_)) => {
                    let half = part.start + part.len() / 2;
                    todo.push(half..part.end);
                    todo.push(part.start..half);
                }
            }
        }
        for pause in AGAIN {
            if late.is_empty() {
                break;
            }
            std::thread::sleep(pause);
            for i in std::mem::take(&mut late) {
                match self.ask(tier, &wires[i..=i]) {
                    Ok(mut one) => out[i] = one.pop(),
                    Err(Failed::Spent) => return self.answered(out),
                    Err(Failed::Time) => late.push(i),
                    Err(Failed::Broken(e)) => out[i] = Some(Err(e.into())),
                }
            }
        }
        for i in late {
            let e = Failed::Time.into_error(self.limits.time);
            out[i] = Some(Err(LinkError::new(
                e.status,
                format!("check: {}", e.message),
            )
            .into()));
        }
        self.answered(out)
    }

    /// `all`, where one that is not there had no answer.
    fn answered(&self, all: Vec<Option<Verdict>>) -> Vec<Verdict> {
        let none = || {
            self.unanswered.store(true, Ordering::Relaxed);
            Refused::NoAnswer(Failed::Spent.into_error(self.limits.time))
        };
        all.into_iter()
            .map(|v| v.unwrap_or_else(|| Err(none())))
            .collect()
    }

    /// `true`: a config had no answer. From here on the time lost is forgotten, for one more load.
    pub fn retry(&self) -> bool {
        let again = self.unanswered.swap(false, Ordering::Relaxed);
        if again {
            lock(&self.config).lost = Duration::ZERO;
        }
        again
    }

    /// Ask for all of `wires` now, [`wire::MAX_CHECK`] in a call.
    pub fn prepare(&self, tier: Tier, wires: HashSet<Vec<u8>>) {
        let wires: Vec<Vec<u8>> = wires.into_iter().collect();
        let refs: Vec<&[u8]> = wires.iter().map(Vec::as_slice).collect();
        let verdicts = self.verdicts(tier, &refs);
        let mut p = lock(&self.prepared);
        p.extend(wires.into_iter().map(|w| (tier, w)).zip(verdicts));
    }

    pub fn settle(&self) {
        *lock(&self.prepared) = HashMap::new();
    }

    /// The verdict on one config that [`Env::prepare`] has.
    pub fn prepared(&self, tier: Tier, w: &[u8]) -> Option<Verdict> {
        let p = lock(&self.prepared);
        // the key is built only when there is something to find
        (!p.is_empty())
            .then(|| p.get(&(tier, w.to_vec())).cloned())
            .flatten()
    }

    /// The verdict on one config. It blocks as [`Env::config`] does.
    pub fn check(&self, tier: Tier, w: &[u8]) -> Verdict {
        self.verdicts(tier, &[w])
            .pop()
            .unwrap_or_else(|| Err(refuse("no answer").into()))
    }

    fn build(&self, action: &str, args: &Value, folder: bool) -> Result<wire::Built> {
        let args = wyrm_core::codec::value_to_vec(args);
        let b = self
            .config(1, |r| r.convert(action, &args, folder))
            .map_err(|e| e.into_error(self.limits.time))?
            .map_err(|e| wire::fault(&e))?;
        let b: wire::Built = wire::decode("convert", &b, wire::MAX_REPLY)?;
        Ok(b)
    }

    fn report(v: Value) -> BTreeMap<String, Value> {
        match v {
            Value::Map(m) => m,
            _ => BTreeMap::new(),
        }
    }

    fn branches(&self, texts: &[String], top: branch::Level) -> Result<Vec<branch::Node>> {
        read_branches(texts, self.table.name, self.table.folders, top)
    }

    pub fn convert(&self, action: &str, args: &Value) -> Result<Converted> {
        let b = self.build(action, args, false)?;
        Ok(Converted {
            connections: self.branches(&b.branches, branch::Level::Connection)?,
            report: Self::report(b.report),
        })
    }

    pub fn convert_folder(&self, action: &str, args: &Value) -> Result<FolderImport> {
        let b = self.build(action, args, true)?;
        let one = || LinkError::internal("component: convert: one folder");
        if b.branches.len() != 1 {
            return Err(one());
        }
        let mut all = self.branches(&b.branches, branch::Level::Folder)?;
        let folder = all.pop().ok_or_else(one)?;
        Ok(FolderImport {
            folder,
            overwrite: b.overwrite,
            merge: b.merge,
            report: Self::report(b.report),
        })
    }
}

/// The branches of one `convert`: together within the budget of one answer.
fn read_branches(
    texts: &[String],
    driver: &str,
    folders: bool,
    top: branch::Level,
) -> Result<Vec<branch::Node>> {
    let mut budget = DecodeBudget::answer();
    texts
        .iter()
        .map(|t| branch::parse_within(t, driver, folders, &[top], &mut budget))
        .collect()
}

/// A config of the tree as it goes to the component.
pub fn config_wire(kind: &str, params: &BTreeMap<String, Value>) -> Vec<u8> {
    wire::encode(&Config {
        kind: kind.to_owned(),
        params: Value::Map(params.clone()),
    })
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]
mod tests {
    use super::*;

    fn described(kinds: Vec<wire::KindDef>) -> wire::Describe {
        let one = |id: &str| wire::KindDef {
            id: id.into(),
            display: String::new(),
            params: Vec::new(),
        };
        wire::Describe {
            name: "names-test".into(),
            version: "1".into(),
            rescan: None,
            diagnostics: false,
            diag_extra: Vec::new(),
            folders: false,
            stale_while_waiting: false,
            stale_misses: 1,
            conn: vec![one("")],
            dev: vec![one("")],
            point: kinds,
            actions: Vec::new(),
            root_imports: Vec::new(),
            device_imports: Vec::new(),
            reads_folder: Vec::new(),
        }
    }

    /// 60 kinds whose texts are of round `n` only: about 30 KiB.
    fn round(n: usize) -> Vec<wire::KindDef> {
        (0..60)
            .map(|i| wire::KindDef {
                id: format!("k{i}"),
                display: format!("{n}-{i}-").repeat(60),
                params: Vec::new(),
            })
            .collect()
    }

    fn used(package: &str) -> usize {
        lock(&POOL)
            .as_ref()
            .and_then(|p| p.used.get(package).copied())
            .unwrap_or(0)
    }

    fn load(package: &str, d: wire::Describe) -> Result<Table> {
        let names = Names {
            package: package.into(),
        };
        Table::read(&names, d)
    }

    #[test]
    fn a_package_that_loads_again_has_one_budget_and_leaves_the_others_theirs() {
        // the same names again cost nothing
        load("names-same", described(round(0))).unwrap();
        let once = used("names-same");
        assert!(once > 0);
        load("names-same", described(round(0))).unwrap();
        assert_eq!(used("names-same"), once);

        // new names at each load: the package runs into its own bound
        let refused = (1..1000)
            .find_map(|n| load("names-greedy", described(round(n))).err())
            .expect("the package is refused in the end");
        assert!(refused.message.contains("bytes of names"), "{refused:?}");
        assert!(used("names-greedy") <= MAX_NAMES);

        // and only its own
        load("names-other", described(round(5000))).unwrap();
    }

    #[test]
    fn a_refused_component_leaves_no_name() {
        let mut kinds = round(6000);
        // the last kind is wrong
        kinds.push(wire::KindDef {
            id: "k0".into(),
            display: String::new(),
            params: Vec::new(),
        });
        assert!(load("names-refused", described(kinds)).is_err());
        assert_eq!(used("names-refused"), 0);

        // too much in one answer: not a part of it is kept
        let mut d = described(round(6001));
        d.conn = round(6002);
        d.dev = round(6003);
        let texts = |n: usize| wire::ParamDef {
            reach: None,
            name: format!("p{n}"),
            ty: TypeCode::String.code(),
            default: None,
            enum_values: Vec::new(),
            min: None,
            max: None,
            secret: false,
            dest: false,
            desc: format!("{n}+").repeat(200),
            display: format!("{n}*").repeat(200),
            placeholder: format!("{n}=").repeat(200),
            editor: None,
        };
        d.conn[0].params = (100..164).map(texts).collect();
        d.dev[0].params = (200..264).map(texts).collect();
        assert!(load("names-refused", d).is_err());
        assert_eq!(used("names-refused"), 0);
    }

    fn text(name: &str, default: Option<Value>) -> wire::ParamDef {
        wire::ParamDef {
            reach: None,
            name: name.into(),
            ty: TypeCode::String.code(),
            default,
            enum_values: Vec::new(),
            min: None,
            max: None,
            secret: false,
            dest: false,
            desc: String::new(),
            display: String::new(),
            placeholder: String::new(),
            editor: None,
        }
    }

    /// The mark that makes an address a grant: where it may be, and what it must name.
    #[test]
    fn the_mark_of_an_address() {
        let mark = |param: Option<&str>, default_port| wire::ReachDef {
            over: "udp".into(),
            param: param.map(Into::into),
            default_port,
        };
        let port = || wire::ParamDef {
            ty: TypeCode::Number.code(),
            ..text("port", None)
        };
        let host = |reach| wire::ParamDef {
            reach: Some(reach),
            ..text("host", None)
        };
        let with = |params: Vec<wire::ParamDef>| {
            let mut d = described(round(7100));
            d.conn[0].params = params;
            load("names-reach", d).map(|_| ())
        };
        with(vec![host(mark(Some("port"), None)), port()]).unwrap();
        with(vec![host(mark(None, Some(161)))]).unwrap();
        let over = |over: &str| wire::ReachDef {
            over: over.into(),
            ..mark(None, Some(1))
        };
        with(vec![host(over("tcp"))]).unwrap();
        with(vec![host(wire::ReachDef {
            over: "tcp".into(),
            ..mark(None, None)
        })])
        .unwrap_err();
        let secret = wire::ParamDef {
            secret: true,
            ..host(mark(None, Some(1)))
        };
        for bad in [
            vec![host(mark(Some("port"), None))],
            vec![host(mark(Some("port"), None)), text("port", None)],
            vec![host(mark(Some("port"), Some(1))), port()],
            vec![host(mark(None, None))],
            vec![host(over("tls"))],
            vec![secret],
        ] {
            assert!(with(bad.clone()).is_err(), "{bad:?}");
        }
        // a serial port is a text, has no port and no secret, and a kind has one
        let serial = || wire::ReachDef {
            over: "serial".into(),
            ..mark(None, None)
        };
        let dev = |name: &str, reach| wire::ParamDef {
            reach: Some(reach),
            ..text(name, None)
        };
        with(vec![dev("a", serial())]).unwrap();
        with(vec![dev("a", serial()), host(mark(None, Some(161)))]).unwrap();
        let with_port = |param: Option<&str>, default_port| wire::ReachDef {
            over: "serial".into(),
            ..mark(param, default_port)
        };
        for bad in [
            vec![dev("a", serial()), dev("b", serial())],
            vec![dev("a", with_port(Some("port"), None)), port()],
            vec![dev("a", with_port(None, Some(1)))],
            vec![wire::ParamDef {
                secret: true,
                ..dev("a", serial())
            }],
            vec![wire::ParamDef {
                ty: TypeCode::Number.code(),
                ..dev("a", serial())
            }],
        ] {
            assert!(with(bad.clone()).is_err(), "{bad:?}");
        }
        // the sockets are the connection's: a device has no address of its own
        let mut d = described(round(7200));
        d.dev[0].params = vec![host(mark(None, Some(1)))];
        assert!(load("names-reach", d).is_err());
    }

    /// `Driver::RESCAN` is what a person reads on the root action `rescan`: words, cut as the
    /// other texts for people.
    #[test]
    fn the_name_of_a_rescan_is_a_text_for_people() {
        let mut d = described(round(7300));
        d.rescan = Some("Rescan for serial ports".into());
        assert_eq!(
            load("names-rescan", d).unwrap().rescan,
            Some("Rescan for serial ports")
        );
        let mut d = described(round(7300));
        d.rescan = Some("x".repeat(wire::MAX_TEXT + 1));
        let kept = load("names-rescan", d).unwrap().rescan.unwrap();
        assert_eq!(kept.len(), wire::MAX_TEXT);
        // The key of the action is the framework's own `rescan`: the text is shown and names
        // nothing, so what would be another key or a pattern in a name is only a text here. It
        // is kept as the name of a kind is, the other text that a component gives for people.
        for odd in ["Rescan a/b", "~act/../*", "Rescan\u{7}\nports"] {
            let mut d = described(round(7300));
            d.rescan = Some(odd.into());
            d.point[0].display = odd.into();
            let t = load("names-rescan", d).unwrap();
            assert_eq!(t.rescan, Some(odd));
            assert_eq!(t.kinds(Tier::Point)[0].display, odd);
        }
    }

    /// Security: what each node gets a copy of is small.
    #[test]
    fn defaults_and_action_tables_are_bounded() {
        let with = |params: Vec<wire::ParamDef>| {
            let mut d = described(round(7000));
            d.point[0].params = params;
            load("names-defaults", d).map(|_| ())
        };
        let str = |n: usize| Some(Value::Str("x".repeat(n)));
        assert!(with(vec![text("p", str(wire::MAX_TEXT))]).is_ok());
        assert!(with(vec![text("p", str(wire::MAX_TEXT + 1))]).is_err());
        // each is short, all of them are not
        let many = |n: usize| (0..n).map(|i| text(&format!("p{i}"), str(500))).collect();
        assert!(with(many(8)).is_ok());
        assert!(with(many(9)).is_err());
        for (ty, v, fits) in [
            (
                TypeCode::String,
                Value::Array(vec![Value::Null; 1000]),
                false,
            ),
            (TypeCode::Number, Value::Float(5.0), true),
            (TypeCode::Number, Value::Float(11.0), false),
            (TypeCode::Number, Value::Float(f64::NAN), false),
            (TypeCode::Number, "5".into(), false),
            (TypeCode::Bool, Value::Bool(true), true),
            (TypeCode::Enum, "a".into(), true),
            (TypeCode::Enum, "z".into(), false),
        ] {
            let mut p = text("p", Some(v.clone()));
            p.ty = ty.code();
            p.enum_values = vec!["a".into()];
            (p.min, p.max) = (Some(0.0), Some(10.0));
            assert_eq!(with(vec![p]).is_ok(), fits, "{ty:?} {v:?}");
        }
        let mut p = text("p", None);
        p.min = Some(f64::NAN);
        assert!(with(vec![p]).is_err());

        let action = |n: usize| wire::ActionDef {
            name: "scan".into(),
            meta: ActionMeta::new().display("x".repeat(n)),
        };
        type Put = fn(&mut wire::Describe, wire::ActionDef);
        let places: [Put; 3] = [
            |d, a| {
                d.actions = vec![wire::ActionTable {
                    device: true,
                    kind: String::new(),
                    actions: vec![a],
                }];
            },
            |d, a| d.root_imports = vec![a],
            |d, a| d.device_imports = vec![a],
        ];
        for put in places {
            for (n, fits) in [(1000, true), (wire::MAX_POINT_META, false)] {
                let mut d = described(round(7000));
                put(&mut d, action(n));
                assert_eq!(load("names-defaults", d).is_ok(), fits, "{n}");
            }
        }
    }

    /// What a point says fits its encoded size here and is over its budget in memory.
    #[test]
    fn a_point_is_read_within_its_budget() {
        let one = Value::Map([(String::new(), Value::Null)].into());
        let meta = |n| NodeMeta::number().attr("a", Value::Array(vec![one.clone(); n]));
        let table = |params: usize| {
            let mut a = ActionMeta::new();
            for i in 0..params {
                a = a.param(format!("{i}"), Default::default());
            }
            [("a", a)]
        };
        let ask = |maps, params| {
            let point =
                wire::PointFacts::new(Duration::from_secs(1), &meta(maps), table(params).into());
            assert!(point.meta.len().max(point.actions.len()) <= wire::MAX_POINT_META);
            let c = Checked {
                point: Some(point),
                ..Checked::default()
            };
            facts(
                &Names {
                    package: "budget-of-a-point".into(),
                },
                Tier::Point,
                c,
            )
        };
        assert!(ask(500, 100).is_ok());
        assert!(ask(1000, 1).is_err());
        assert!(ask(1, 2000).is_err());
    }

    /// A table of `describe` has the bounds of a point's, and the branches of one `convert` share
    /// one budget.
    #[test]
    fn tables_and_branches_are_read_within_a_budget() {
        let table = |params: usize| {
            let a = (0..params).fold(ActionMeta::new(), |a, i| {
                a.param(format!("{i}"), Default::default())
            });
            let table = wire::PointFacts::new(
                Duration::from_secs(1),
                &NodeMeta::number(),
                [("a", a)].into(),
            )
            .actions;
            assert!(table.len() <= wire::MAX_POINT_META);
            wire::decode_own::<wire::Actions>("actions", &table)
                .unwrap()
                .0
        };
        assert!(check_actions(&table(100)).is_ok());
        let e = check_actions(&table(2000)).unwrap_err().message;
        assert!(e.contains("bytes when decoded"), "{e}");

        // each takes a good part of an answer
        let maps = vec![r#"{"":0}"#; 20_000].join(",");
        let text = format!(
            r#"{{"format":"wyrm-driver-branch/1","driver":"x","kind":"connection","name":"c","params":{{"a":[{maps}]}}}}"#
        );
        let read = |n| read_branches(&vec![text.clone(); n], "x", true, branch::Level::Connection);
        assert_eq!(read(2).unwrap().len(), 2);
        let e = read(6).unwrap_err().message;
        assert!(e.contains("bytes when decoded"), "{e}");
    }

    /// Security: the time of all calls together is bounded by the number of configs, also when each
    /// call stays within every bound of its own.
    #[test]
    fn slow_calls_are_charged_what_they_take_over_their_share() {
        let call = Duration::from_secs(2);
        let side = || ConfigSide {
            runner: None,
            lost: Duration::ZERO,
            since: Instant::now(),
            batch: wire::MAX_CHECK,
        };
        let calls = |n: usize, took: Duration| {
            let mut s = side();
            (0..10_000)
                .take_while(|_| {
                    let may = s.may_call(call);
                    s.took(n, took, call, false);
                    may
                })
                .count()
        };
        // one config in a little less than half, or an eighth, of the time
        for part in [2, 8] {
            let took = call / part - Duration::from_millis(1);
            let n = calls(1, took);
            assert!(
                took * n as u32 <= call * (LOST + 1) * 2,
                "{n} calls of {took:?}"
            );
        }
        // a long `call_ms` does not give more than a minute
        let mut s = side();
        s.lost = MOST_LOST + Duration::from_secs(1);
        assert!(!s.may_call(Duration::from_secs(10)));
        // full batches within the time of a call, or one config that is fast
        assert_eq!(calls(wire::MAX_CHECK, call), 10_000);
        assert_eq!(calls(1, Duration::from_millis(5)), 10_000);
    }

    /// Security: `describe` as a whole is far smaller than another answer.
    #[test]
    fn a_long_describe_is_refused() {
        let with = |n: usize| {
            let mut d = described(round(0));
            d.version = String::new();
            let len = wire::encode(&d).len();
            // the length of a text of this size takes 4 bytes more
            d.version = "x".repeat(n - len - 4);
            let bytes = wire::encode(&d);
            assert_eq!(bytes.len(), n);
            read_describe(&bytes)
        };
        assert!(with(wire::MAX_DESCRIBE).is_ok());
        let e = with(wire::MAX_DESCRIBE + 1).unwrap_err();
        assert!(e.message.contains("at most"), "{e:?}");
    }

    #[test]
    fn log_lines_have_a_rate() {
        let t = Instant::now();
        let mut l = Logged { since: t, lines: 0 };
        let written = (0..1000).filter(|_| l.line(t).0).count();
        assert_eq!(written, MAX_LOG_LINES as usize);
        assert_eq!(l.line(t + LOG_WINDOW), (true, 1000 - MAX_LOG_LINES));
    }
}
