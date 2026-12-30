//! The readers `load_value` (one read of a point) and `list_children` (the children of a node
//! as a list of rows) (ADR 0040 §4, spec 06 0.2.25), `load_history` (the historian's rows of a
//! point as a table) and `get_node` (a node's summary and its actions) (ADR 0044 §4).
//!
//! Both name what they read in a field that a port can change (`key` / `path`, inside
//! `key_scope` / `path_scope`: [`crate::scope`]). What makes them read:
//! - `auto_run` (default true): at the start, and when the field gets another key;
//! - `trigger`: an event, or a value that differs from the last one;
//! - `interval_ms`: every period.
//!
//! A read is no command: it may run at the start. The latest read wins; an answer of an
//! earlier one is dropped. Outputs: `out`, `ok` and `error` (events), `running`, `last_run`.

use crate::commands::{MAX_INTERVAL_MS, MIN_INTERVAL_MS};
use crate::def::Map;
use crate::family::{Build, Family, NodeFamily, ReadFields, Runs};
use crate::nodes::{
    b, f, only, read_field, truthy, ConfigError, Io, Msg, Node, Out, PortType, Ports, Tasks,
};
use crate::scope;
use crate::sources::{DynKey, Switch};
use crate::trigger::{Answered, Fires};
use std::collections::BTreeMap;
use std::time::Duration;
use tokio::time::Instant;
use wyrm_core::decode::{item, Record};
use wyrm_core::{Quality, Sample, Status, Value};
use wyrm_link_sdk::now_us;

/// Rows of one `list_children` answer at most; a node with more gives an error.
pub const MAX_ROWS: usize = 1000;
/// A read that has no answer after this long is an error; a history read, after the longer.
const READ_TIMEOUT: Duration = Duration::from_secs(5);
const HISTORY_TIMEOUT: Duration = Duration::from_secs(30);
/// Rows of one `load_history` at most (its `limit`).
pub const MAX_HISTORY_ROWS: usize = 10_000;
/// `load_history.rollup`'s choices (spec 01 `agg`), in the order an editor offers them: each
/// a [`wyrm_client::Rollup`], which the checks read; its own order is another.
pub const ROLLUPS: &[&str] = {
    use wyrm_client::Rollup as R;
    &[
        R::None.name(),
        R::Avg.name(),
        R::Min.name(),
        R::Max.name(),
        R::Sum.name(),
        R::Count.name(),
        R::First.name(),
        R::Last.name(),
        R::Delta.name(),
        R::And.name(),
        R::Or.name(),
    ]
};

wyrm_core::name_enum! {
    /// The readers, by what they read.
    enum What as "reader" without codec {
        Value => "load_value",
        Children => "list_children",
        History => "load_history",
        Node => "get_node",
    }
}

impl What {
    /// The read field of the reader and its scope parameter.
    const fn field(self) -> &'static (&'static str, &'static str) {
        match self {
            What::Children => &("path", "path_scope"),
            What::Value | What::History | What::Node => &("key", "key_scope"),
        }
    }
}

pub(crate) const FAMILY: Family = Family::new::<What>();

impl NodeFamily for What {
    fn of(ty: &str) -> Option<Self> {
        Self::from_name(ty)
    }
    fn fixed(self) -> Ports {
        fixed(self)
    }
    fn ports(self, cfg: &Map) -> Result<Ports, ConfigError> {
        ports(self, cfg)
    }
    fn check_script(self, _cfg: &Map) -> Result<(), ConfigError> {
        Ok(())
    }
    fn build(self, b: &Build<'_>) -> Result<Box<dyn Node>, ConfigError> {
        build(self, b.cfg)
    }
    fn fires(self) -> Fires {
        Fires::on(&["trigger"], Answered::NAMES)
    }
    fn reads(self) -> ReadFields {
        std::slice::from_ref(self.field())
    }
    fn runs(self) -> Option<Runs> {
        Some(Runs::Read)
    }
}

wyrm_core::name_enum! {
    /// `load_history`'s parameters beyond the reader's own, each with the port `in.<p>`.
    enum HistoryParam as "history parameter" without codec {
        TimeRange => "time_range",
        Rollup => "rollup",
        Window => "window",
        Limit => "limit",
        TimeZone => "time_zone",
    }
}

wyrm_core::name_enum! {
    /// The columns of `get_node`'s output `actions`.
    enum ActionColumn as "column" without codec {
        Name => "name",
        Display => "display",
        Group => "group",
        Level => "level",
        Params => "params",
    }
}

/// A `window` of spec 01: `<n>` and one of `s m h d w`, or empty (none).
fn window_ok(w: &str) -> bool {
    w.is_empty()
        || (w.len() <= 12
            && w.ends_with(['s', 'm', 'h', 'd', 'w'])
            && w[..w.len() - 1].parse::<u32>().is_ok_and(|n| n > 0))
}

fn limit_ok(x: usize) -> bool {
    (1..=MAX_HISTORY_ROWS).contains(&x)
}

/// Why `load_history`'s parameters make no history query: at the config check, and at a read
/// when a port brought the parameter (then it is the `error` event's message).
#[derive(Debug, thiserror::Error)]
pub enum QueryError {
    #[error("time_zone: no such zone")]
    Zone,
    /// Holds the text.
    #[error("time_range: {0} is no range")]
    Range(String),
    /// An end of the range, in microseconds, is before the epoch.
    #[error("time_range: {us} is before 1970 ({source})")]
    Before1970 {
        us: i64,
        #[source]
        source: std::num::TryFromIntError,
    },
    /// Holds the text.
    #[error("window: {0} is not <n>s, m, h, d or w")]
    Window(String),
    /// Holds the text.
    #[error("rollup: {0} is no rollup")]
    Rollup(String),
    /// A window the history read itself refuses.
    #[error(transparent)]
    Param(#[from] wyrm_client::HistoryParamError),
}

/// The history query of `load_history`'s parameters at `now`: `None` with the reason when a
/// parameter is no good.
fn history_query(
    p: &BTreeMap<String, Value>,
    now: i64,
) -> Result<wyrm_client::HistoryQuery, QueryError> {
    let mut p = Record::of(p.clone());
    let mut text = |k: &str| {
        let s: Option<String> = p.opt(k).ok().flatten();
        s.map(|s| s.trim().to_owned()).unwrap_or_default()
    };
    let range = text("time_range");
    let rollup = text("rollup");
    let window = text("window");
    let tz = crate::blocks::date::zone(&p.present("time_zone").unwrap_or(Value::Null))
        .ok_or(QueryError::Zone)?;
    let r =
        crate::blocks::date::range(if range.is_empty() { "today" } else { &range }, now, &tz, 0)
            .ok_or_else(|| QueryError::Range(range.clone()))?;
    let at = |us: i64| {
        u64::try_from(us)
            .map(wyrm_client::TimeUs)
            .map_err(|source| QueryError::Before1970 { us, source })
    };
    if !window_ok(&window) {
        return Err(QueryError::Window(window));
    }
    let limit = p
        .opt::<usize>("limit")
        .ok()
        .flatten()
        .filter(|x| limit_ok(*x))
        .unwrap_or(MAX_HISTORY_ROWS);
    Ok(wyrm_client::HistoryQuery {
        from: at(r.start)?,
        to: Some(at(r.end)?),
        rollup: wyrm_client::Rollup::parse(&rollup)
            .ok_or_else(|| QueryError::Rollup(rollup.clone()))?,
        window: wyrm_client::Window::parse(&window)?,
        limit: std::num::NonZeroUsize::new(limit),
    })
}

fn interval_ok(x: f64) -> bool {
    x == 0.0 || (MIN_INTERVAL_MS..=MAX_INTERVAL_MS).contains(&x)
}

/// Ports and config check of a reader.
fn ports(what: What, cfg: &Map) -> Result<Ports, ConfigError> {
    let &(key, key_scope) = what.field();
    let mut known = vec![key, key_scope, "interval_ms", "auto_run", "enabled"];
    if what == What::History {
        known.extend(HistoryParam::NAMES);
    }
    only(cfg, &known)?;
    read_field(cfg, key, key_scope)?;
    if what == What::History {
        let mut r = Record::of(cfg.clone());
        // texts; `null` is refused as any other type
        let mut text = |k: &str| r.present(k).map(|v| item::<String>(k, v)).transpose();
        for k in [
            HistoryParam::TimeRange,
            HistoryParam::Window,
            HistoryParam::TimeZone,
        ] {
            text(k.name())?;
        }
        if let Some(rollup) = text(HistoryParam::Rollup.name())? {
            if wyrm_client::Rollup::from_name(&rollup).is_none() {
                return Err(ConfigError::OneOf {
                    field: "rollup".to_owned(),
                    names: ROLLUPS,
                });
            }
        }
        // a whole number of rows: `2.5` was accepted here and read as 2
        if r.present("limit")
            .is_some_and(|v| !item::<usize>("limit", v).is_ok_and(limit_ok))
        {
            return Err(ConfigError::Limit);
        }
        let p = crate::catalog::effective_params(what.name(), cfg);
        history_query(&p, now_us() as i64)?;
    }
    b(cfg, "auto_run", true)?;
    b(cfg, "enabled", true)?;
    if !interval_ok(f(cfg, "interval_ms")?.unwrap_or(0.0)) {
        return Err(ConfigError::Interval);
    }
    Ok(fixed(what))
}

/// The ports of a reader type ([`crate::nodes::fixed_ports`]): no config changes them.
fn fixed(what: What) -> Ports {
    use PortType::*;
    let &(key, _) = what.field();
    let mut p = Ports::new(
        &[
            ("trigger", Any),
            (&format!("in.{key}"), Any),
            ("in.interval_ms", Number),
            ("in.auto_run", Bool),
            ("in.enabled", Bool),
        ],
        &[("out", Any)],
    );
    match what {
        What::History => {
            p.inputs.extend(HistoryParam::ALL.iter().map(|p| {
                let t = if *p == HistoryParam::Limit {
                    Number
                } else {
                    Any
                };
                (format!("in.{}", p.name()), t)
            }));
        }
        What::Node => p.outputs.push(("actions".into(), Any)),
        _ => {}
    }
    p.outputs.extend([
        ("ok".into(), Map),
        ("error".into(), Map),
        ("running".into(), Bool),
        ("last_run".into(), Number),
    ]);
    p
}

pub(crate) struct Reader {
    what: What,
    field: &'static str,
    /// The key of the config, as written.
    start: Option<String>,
    key: DynKey,
    interval_ms: f64,
    auto_run: bool,
    enabled: bool,
    trigger: crate::trigger::Port,
    /// The number of the read in flight: an answer with another number is dropped.
    seq: u64,
    running: bool,
    /// A query field changed while a read was in flight: read again when it ends (a change
    /// never gives up a read that runs, so a slow history read still answers).
    again: bool,
    last: Option<Instant>,
    events: u64,
    params: BTreeMap<String, Value>,
    rev: u64,
    io: Option<Io>,
    tasks: Tasks,
}

fn build(what: What, cfg: &Map) -> Result<Box<dyn Node>, ConfigError> {
    ports(what, cfg)?;
    let &(key, key_scope) = what.field();
    Ok(Box::new(Reader {
        what,
        field: key,
        start: crate::nodes::text_field(cfg, key),
        key: DynKey::new(cfg, key_scope),
        interval_ms: f(cfg, "interval_ms")?.unwrap_or(0.0),
        auto_run: b(cfg, "auto_run", true)?,
        enabled: b(cfg, "enabled", true)?,
        trigger: crate::trigger::Port::default(),
        seq: 0,
        running: false,
        again: false,
        last: None,
        events: 0,
        params: crate::catalog::effective_params(what.name(), cfg),
        rev: 0,
        io: None,
        tasks: Tasks::default(),
    }))
}

/// One read of a point: its stored sample.
async fn load(io: &Io, full: &str) -> Result<Msg, (Status, String)> {
    let replies = io
        .client
        .session()
        .get(format!("{full}/~val"))
        .timeout(READ_TIMEOUT)
        .await
        .map_err(|e| (Status::Disconnected, e.to_string()))?;
    let Ok(reply) = replies.recv_async().await else {
        return Err((Status::NotFound, "the point has no value".into()));
    };
    let sample = reply
        .result()
        .map_err(|_| (Status::NotFound, "the point has no value".to_owned()))?;
    let s: Sample = wyrm_core::codec::from_slice(&sample.payload().to_bytes())
        .map_err(|e| (Status::InvalidMessage, e.to_string()))?;
    Ok(Msg::new(s.v, s.q, s.t))
}

/// The children of a node, one row each: `{name, path}` and what its summary says.
async fn list(io: &Io, full: &str, written: &str) -> Result<Msg, (Status, String)> {
    let children = io.client.children(full).await.map_err(|e| {
        let status = match e.status {
            wyrm_core::status::StatusCode::Known(s) => s,
            _ => Status::InternalError,
        };
        (status, e.message)
    })?;
    if children.len() > MAX_ROWS {
        return Err((
            Status::ResourceExhausted,
            format!("more than {MAX_ROWS} children"),
        ));
    }
    let rows = children
        .into_iter()
        .map(|c| {
            let mut row = BTreeMap::from([
                (
                    "path".to_owned(),
                    Value::Str(format!("{}/{}", written.trim_end_matches('/'), c.name)),
                ),
                ("name".to_owned(), Value::Str(c.name)),
            ]);
            let m = c.meta;
            if let Some(t) = m.ty {
                row.insert("type".into(), Value::from(t.name()));
            }
            if let Some(d) = m.display {
                row.insert("display".into(), Value::Str(d));
            }
            if let Some(wyrm_core::meta::Profile::Name(is)) = m.is {
                row.insert("is".into(), Value::Str(is));
            }
            if let Some(wyrm_core::meta::TextOrCode::Text(u)) = m.unit {
                row.insert("unit".into(), Value::Str(u));
            }
            row.insert("writable".into(), Value::Bool(m.writable.is_some()));
            row.insert(
                "has_children".into(),
                Value::Bool(m.has_children.unwrap_or(false) || m.has_nodes.unwrap_or(false)),
            );
            Value::Map(row)
        })
        .collect();
    Ok(Msg::new(Value::Array(rows), Quality::Good, now_us()))
}

/// The history of a point as a table `{t, v, q}` (`q` null for a rollup row), and whether the
/// answer reached the limit (there may be more).
async fn history(
    io: &Io,
    full: &str,
    q: wyrm_client::HistoryQuery,
) -> Result<Msg, (Status, String)> {
    let limit = q
        .limit
        .map_or(MAX_HISTORY_ROWS, std::num::NonZeroUsize::get);
    let rows = io.client.history(full, &q).await.map_err(|e| {
        let status = match e.status {
            wyrm_core::status::StatusCode::Known(s) => s,
            _ => Status::InternalError,
        };
        (status, e.message)
    })?;
    let truncated = rows.len() >= limit;
    let mut t = crate::blocks::table::Table::new(vec!["t".into(), "v".into(), "q".into()]);
    for r in rows.into_iter().take(limit) {
        t.rows.push(BTreeMap::from([
            ("t".to_owned(), Value::UInt(r.t)),
            ("v".to_owned(), r.v),
            (
                "q".to_owned(),
                r.q.map_or(Value::Null, |q| Value::UInt(q.code().into())),
            ),
        ]));
    }
    let n = t.rows.len();
    let v = t.to_value().ok_or((
        Status::ResourceExhausted,
        format!("{n} rows are more than a table holds (512 KiB)"),
    ))?;
    let mut m = Msg::new(
        Value::Map(BTreeMap::from([
            ("table".to_owned(), v),
            ("rows".to_owned(), Value::UInt(n as u64)),
            ("truncated".to_owned(), Value::Bool(truncated)),
        ])),
        Quality::Good,
        now_us(),
    );
    m.key = None;
    Ok(m)
}

/// A node's summary and its actions: `{summary, actions}`; `actions` is a table of
/// `{name, display, group, level, params}`, `params` a list of `{name, type, default, required,
/// display, description, unit, enum}`.
async fn node(io: &Io, full: &str) -> Result<Msg, (Status, String)> {
    let m = io.client.meta(full).await.map_err(|e| {
        let status = match e.status {
            wyrm_core::status::StatusCode::Known(s) => s,
            _ => Status::InternalError,
        };
        (status, e.message)
    })?;
    let name = full.rsplit('/').next().unwrap_or(full).to_owned();
    let text = |s: Option<String>| s.map_or(Value::Null, Value::Str);
    let unit = |u: Option<wyrm_core::meta::TextOrCode>| match u {
        Some(wyrm_core::meta::TextOrCode::Text(t)) => Value::Str(t),
        _ => Value::Null,
    };
    let enums = |e: Option<Vec<String>>| {
        e.map_or(Value::Null, |e| {
            Value::Array(e.into_iter().map(Value::Str).collect())
        })
    };
    let summary = BTreeMap::from([
        ("name".to_owned(), Value::Str(name)),
        ("display".to_owned(), text(m.display)),
        (
            "type".to_owned(),
            m.ty.map_or(Value::Null, |t| Value::from(t.name())),
        ),
        ("unit".to_owned(), unit(m.unit)),
        ("enum".to_owned(), enums(m.enum_values)),
        ("writable".to_owned(), Value::Bool(m.writable.is_some())),
        (
            "is".to_owned(),
            match m.is {
                Some(wyrm_core::meta::Profile::Name(n)) => Value::Str(n),
                _ => Value::Null,
            },
        ),
        (
            "has_children".to_owned(),
            Value::Bool(m.has_children.unwrap_or(false) || m.has_nodes.unwrap_or(false)),
        ),
    ]);
    let mut actions = crate::blocks::table::Table::new(
        ActionColumn::NAMES
            .iter()
            .copied()
            .map(String::from)
            .collect(),
    );
    for (a, am) in m.actions.unwrap_or_default().into_iter().take(MAX_ROWS) {
        let params = am
            .params
            .into_iter()
            .map(|(pn, pm)| {
                Value::Map(BTreeMap::from([
                    ("name".to_owned(), Value::Str(pn)),
                    (
                        "type".to_owned(),
                        pm.ty.map_or(Value::Null, |t| Value::from(t.name())),
                    ),
                    ("default".to_owned(), pm.default.unwrap_or(Value::Null)),
                    (
                        "required".to_owned(),
                        Value::Bool(pm.required.unwrap_or(false)),
                    ),
                    ("display".to_owned(), text(pm.display)),
                    ("description".to_owned(), text(pm.description)),
                    ("unit".to_owned(), unit(pm.unit)),
                    ("enum".to_owned(), enums(pm.enum_values)),
                ]))
            })
            .collect();
        actions.rows.push(BTreeMap::from([
            (ActionColumn::Name.name().to_owned(), Value::Str(a)),
            (ActionColumn::Display.name().to_owned(), text(am.display)),
            (ActionColumn::Group.name().to_owned(), text(am.group)),
            (
                ActionColumn::Level.name().to_owned(),
                am.level.map_or(Value::Null, |l| Value::from(l.name())),
            ),
            (ActionColumn::Params.name().to_owned(), Value::Array(params)),
        ]));
    }
    let actions = actions.to_value().ok_or((
        Status::ResourceExhausted,
        "the actions are more than a table holds".to_owned(),
    ))?;
    Ok(Msg::new(
        Value::Map(BTreeMap::from([
            ("summary".to_owned(), Value::Map(summary)),
            ("actions".to_owned(), actions),
        ])),
        Quality::Good,
        now_us(),
    ))
}

impl Reader {
    fn event(&mut self, port: &'static str, more: &[(&str, Value)], out: &mut Out) {
        self.events += 1;
        let mut m = BTreeMap::from([
            ("event".to_owned(), Value::Str(port.to_owned())),
            ("id".to_owned(), Value::UInt(self.events)),
        ]);
        m.extend(more.iter().map(|(k, v)| ((*k).to_owned(), v.clone())));
        out.emit(port, Msg::new(Value::Map(m), Quality::Good, now_us()));
    }

    fn failed(&mut self, code: Status, message: &str, out: &mut Out) {
        self.event(
            "error",
            &[
                ("code", Value::UInt(u64::from(code.code()))),
                ("message", Value::Str(message.to_owned())),
            ],
            out,
        );
    }

    fn set_running(&mut self, on: bool, out: &mut Out) {
        if self.running != on {
            self.running = on;
            out.emit(
                "running",
                Msg::new(Value::Bool(on), Quality::Good, now_us()),
            );
        }
    }

    fn set_param(&mut self, name: &str, v: Value) {
        self.params.insert(name.to_owned(), v);
        self.rev += 1;
    }

    /// Read the key in use now. The read before it, if it has no answer yet, is given up.
    fn read(&mut self, io: &Io, out: &mut Out) {
        if !self.enabled {
            return;
        }
        let Some(full) = self.key.current().map(str::to_owned) else {
            return;
        };
        let written =
            crate::nodes::text_field(&self.params, self.field).unwrap_or_else(|| full.clone());
        let query = if self.what == What::History {
            match history_query(&self.params, now_us() as i64) {
                Ok(q) => Some(q),
                Err(why) => {
                    self.failed(Status::InvalidParameter, &why.to_string(), out);
                    return;
                }
            }
        } else {
            None
        };
        self.seq += 1;
        self.last = Some(Instant::now());
        let (seq, what, io2) = (self.seq, self.what, io.clone());
        self.tasks = Tasks::default();
        self.tasks.0.push(tokio::spawn(async move {
            let work = async {
                match (what, query) {
                    (What::Children, _) => self::list(&io2, &full, &written).await,
                    (What::History, Some(q)) => history(&io2, &full, q).await,
                    (What::Node, _) => node(&io2, &full).await,
                    _ => load(&io2, &full).await,
                }
            };
            let timeout = if what == What::History {
                HISTORY_TIMEOUT
            } else {
                READ_TIMEOUT
            };
            let r = match tokio::time::timeout(timeout, work).await {
                Ok(r) => r,
                Err(_) => Err((Status::Timeout, "no answer".to_owned())),
            };
            let (v, q, t) = match r {
                Ok(m) => (
                    BTreeMap::from([
                        ("v".to_owned(), m.v.into_value()),
                        ("q".to_owned(), Value::UInt(u64::from(m.q.code()))),
                    ]),
                    Quality::Good,
                    m.t,
                ),
                Err((code, message)) => (
                    BTreeMap::from([
                        ("code".to_owned(), Value::UInt(u64::from(code.code()))),
                        ("message".to_owned(), Value::Str(message)),
                    ]),
                    Quality::Bad,
                    now_us(),
                ),
            };
            (io2.inject)(&format!("__result.{seq}"), Msg::new(Value::Map(v), q, t));
        }));
        out.emit(
            "last_run",
            Msg::new(Value::UInt(now_us()), Quality::Good, now_us()),
        );
        self.set_running(true, out);
    }

    /// Another key from the port: the read in flight is given up, `out` is `null` and
    /// `uncertain` until the new key was read.
    fn switch(&mut self, sw: Switch, io: &Io, out: &mut Out) {
        self.tasks = Tasks::default();
        self.seq += 1;
        self.set_running(false, out);
        out.emit("out", Msg::new(Value::Null, Quality::Uncertain, now_us()));
        match sw {
            Switch::To { written, .. } => {
                self.set_param(self.field, Value::Str(written));
                if self.auto_run {
                    self.read(io, out);
                }
            }
            Switch::Off => self.set_param(self.field, Value::Null),
            Switch::Refused(why) => {
                self.set_param(self.field, Value::Null);
                self.failed(Status::InvalidParameter, &why, out);
            }
        }
    }
}

impl Node for Reader {
    fn start(&mut self, io: &Io) {
        self.io = Some(io.clone());
        if let Some(k) = &self.start {
            self.key.started(scope::full_key(&io.site, k));
            if self.auto_run {
                // the first read goes through the inbox, so its outputs are routed
                (io.inject)(
                    "__read",
                    Msg::new(Value::Null, Quality::Good, now_us()).at_start(),
                );
            }
        }
    }

    fn input(&mut self, port: &str, m: Msg, io: &Io, out: &mut Out) {
        if self.io.is_none() {
            self.io = Some(io.clone());
        }
        if let Some(seq) = port.strip_prefix("__result.") {
            if seq.parse::<u64>().ok() != Some(self.seq) {
                return; // an answer of a read that was given up
            }
            let t = m.t;
            let Some(a) = crate::decode::Answer::of(m.v.into_value(), m.q == Quality::Bad) else {
                return;
            };
            if let Some(f) = a.failure {
                // a failure never reads as a success: no valid error code is `internal_error`
                self.failed(f.status(), &f.message, out);
            } else {
                let q = a.q;
                let field = |r: &mut Record, k: &str| r.present(k).unwrap_or(Value::Null);
                match (self.what, a.v) {
                    (What::History, Value::Map(h)) => {
                        let mut h = Record::of(h);
                        out.emit("out", Msg::new(field(&mut h, "table"), q, t));
                        // a full answer may hold more: the event says so, the table is not cut
                        let more = [
                            ("rows", field(&mut h, "rows")),
                            ("truncated", field(&mut h, "truncated")),
                        ];
                        self.event("ok", &more, out);
                    }
                    (What::Node, Value::Map(n)) => {
                        let mut n = Record::of(n);
                        out.emit("out", Msg::new(field(&mut n, "summary"), q, t));
                        out.emit("actions", Msg::new(field(&mut n, "actions"), q, t));
                        self.event("ok", &[], out);
                    }
                    (_, v) => {
                        out.emit("out", Msg::new(v, q, t));
                        self.event("ok", &[], out);
                    }
                }
            }
            self.set_running(false, out);
            if std::mem::take(&mut self.again) {
                self.read(io, out);
            }
            return;
        }
        match port {
            "__read" => self.read(io, out),
            // `dataflows/<id>/~act/trigger {node}` (ADR 0044 §4): one read now
            "__trigger" => self.read(io, out),
            "trigger" => {
                if self.trigger.take(&m) {
                    self.read(io, out);
                }
            }
            "in.interval_ms" => {
                if let Some(x) = m.v.as_f64().filter(|x| x.is_finite() && interval_ok(*x)) {
                    self.interval_ms = x;
                    self.set_param("interval_ms", Value::Float(x));
                }
            }
            "in.auto_run" => {
                self.auto_run = truthy(&m.v);
                self.set_param("auto_run", Value::Bool(self.auto_run));
            }
            "in.enabled" => {
                self.enabled = truthy(&m.v);
                self.set_param("enabled", Value::Bool(self.enabled));
            }
            p if self.what == What::History
                && p.strip_prefix("in.")
                    .is_some_and(|n| HistoryParam::from_name(n).is_some()) =>
            {
                let name = &p[3..];
                let ok = match (HistoryParam::from_name(name), &*m.v) {
                    (Some(HistoryParam::Limit), v) => v.to_int::<usize>().is_ok_and(limit_ok),
                    (Some(HistoryParam::Rollup), Value::Str(r)) => {
                        wyrm_client::Rollup::from_name(r).is_some()
                    }
                    (_, Value::Str(_) | Value::Null) => true,
                    _ => false,
                };
                if ok && self.params.get(name) != Some(m.v.get()) {
                    self.set_param(name, m.v.into_value());
                    // a read is no command: a field born at the start reads too
                    if self.auto_run {
                        if self.running {
                            self.again = true;
                        } else {
                            self.read(io, out);
                        }
                    }
                }
            }
            p if p.strip_prefix("in.") == Some(self.field) => {
                if let Some(sw) = self.key.offer(m.v.into_value(), &io.site) {
                    self.switch(sw, io, out);
                }
            }
            _ => {}
        }
    }

    fn tick_every(&self) -> Option<Duration> {
        if self.key.waiting() {
            return Some(scope::RESUBSCRIBE);
        }
        (self.enabled && self.interval_ms >= MIN_INTERVAL_MS)
            .then(|| Duration::from_secs_f64(self.interval_ms / 1000.0))
    }

    fn first_tick_now(&self) -> bool {
        false
    }

    fn tick(&mut self, _now: u64, out: &mut Out) {
        let Some(io) = self.io.clone() else { return };
        if let Some(sw) = self.key.due(&io.site) {
            self.switch(sw, &io, out);
            return;
        }
        if self.key.waiting() || self.running || self.interval_ms < MIN_INTERVAL_MS {
            return;
        }
        // the clock may be the key's 100 ms: a period is counted from the last read
        let period = Duration::from_secs_f64(self.interval_ms / 1000.0);
        if self
            .last
            .is_none_or(|t| t.elapsed() + Duration::from_millis(5) >= period)
        {
            self.read(&io, out);
        }
    }

    fn live_params(&self) -> Option<(u64, &BTreeMap<String, Value>)> {
        Some((self.rev, &self.params))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The catalog's choices of `rollup` are the names the checks read, in another order.
    #[test]
    fn the_offered_rollups_are_the_rollups() {
        let mut offered = ROLLUPS.to_vec();
        let mut known = wyrm_client::Rollup::NAMES.to_vec();
        offered.sort_unstable();
        known.sort_unstable();
        assert_eq!(offered, known);
    }

    fn params(kv: &[(&str, Value)]) -> BTreeMap<String, Value> {
        let cfg: BTreeMap<String, Value> = kv
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .chain([("key".to_owned(), Value::from("downstream/l/t"))])
            .collect();
        crate::catalog::effective_params("load_history", &cfg)
    }

    /// 2026-10-29T13:00:00Z
    const T: i64 = 1_793_278_800_000_000;

    #[test]
    fn history_queries() {
        let us = |s: &str| wyrm_client::TimeUs::parse(s).unwrap();
        let q = history_query(&params(&[]), T).unwrap();
        assert_eq!(
            (q.from, q.to),
            (
                us("2026-10-29T00:00:00Z"),
                Some(us("2026-10-29T23:59:59.999999Z"))
            )
        );
        assert_eq!(
            (q.rollup, q.window, q.limit),
            (
                wyrm_client::Rollup::None,
                None,
                std::num::NonZeroUsize::new(MAX_HISTORY_ROWS)
            )
        );
        let q = history_query(
            &params(&[
                ("time_range", "yesterday".into()),
                ("time_zone", "Europe/Kyiv".into()),
                ("rollup", "max".into()),
                ("window", "1h".into()),
                ("limit", Value::UInt(24)),
            ]),
            T,
        )
        .unwrap();
        assert_eq!(q.from, us("2026-10-27T22:00:00Z"));
        assert_eq!(
            q.params(),
            "history=2026-10-27T22:00:00.000000Z..2026-10-28T21:59:59.999999Z&agg=max&window=3600s&limit=24"
        );
        // a range from date_range's this_range, in the zone
        let q = history_query(
            &params(&[(
                "time_range",
                "2026-10-01T00:00:00/2026-10-31T23:59:59".into(),
            )]),
            T,
        )
        .unwrap();
        assert_eq!(q.to, Some(us("2026-10-31T23:59:59.999999Z")));
        for bad in [
            ("time_range", Value::from("soon")),
            ("window", Value::from("5x")),
            ("window", Value::from("0m")),
            ("time_zone", Value::from("Nowhere/City")),
        ] {
            assert!(
                history_query(&params(std::slice::from_ref(&bad)), T).is_err(),
                "{bad:?}"
            );
        }
        // what only the query says (the config check and the port refuse these before it):
        // the texts these errors had as a `String` (audit T7)
        let said = |k: &str, v: &str| {
            history_query(&params(&[(k, v.into())]), T)
                .map(|_| ())
                .map_err(|e| e.to_string())
        };
        assert_eq!(
            said("rollup", "median"),
            Err("rollup: median is no rollup".to_owned())
        );
        assert_eq!(
            said("window", "4000000000w"),
            Err("history: window is <n>s, m, h, d or w, more than zero".to_owned())
        );
        // the config check gives the reason at compile time
        let cfg = |kv: &[(&str, Value)]| -> Map {
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .chain([("key".to_owned(), Value::from("downstream/l/t"))])
                .collect()
        };
        assert!(ports(What::History, &cfg(&[("window", "5x".into())])).is_err());
        assert!(ports(What::History, &cfg(&[("rollup", "median".into())])).is_err());
        assert!(ports(What::History, &cfg(&[("limit", Value::UInt(10_001))])).is_err());
        let p = ports(What::History, &cfg(&[])).unwrap();
        assert!(p.inputs.iter().any(|(n, _)| n == "in.time_range"));
        let p = ports(What::Node, &cfg(&[])).unwrap();
        assert_eq!(p.outputs[1].0, "actions");
    }
}
