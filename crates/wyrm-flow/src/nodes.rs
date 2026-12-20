//! Node types of the first iteration (wiki "Типи нод"): sources `subscribe`,
//! `timer`, `const`, `liveliness`; operators `expression`, `scale`,
//! `deadband`, `window`, `alarm`, `latch`, `delay`, `filter`; sinks
//! `publish`, `invoke`, `set`; `wasm` (a `wyrm:flow/node` component from
//! the artifact store, iteration 8). The logic blocks (`add`, `if`, `hub`,
//! `stopwatch`, …) are in [`crate::blocks`].
//!
//! Quality: one-input operators pass `q` through; `expression` uses
//! `quality: worst|ignore|custom`. Time: an operator's `t` is the max `t` of
//! the inputs it used. `invoke`/`set` never act on a `bad` input unless
//! `allow_bad: true`.

use crate::artifacts::Artifacts;
use crate::def::Map;
use crate::modes::{OnBad, QualityMode, Reset, Trigger, WindowFn, WindowKind};
pub use crate::payload::Payload;
use crate::script;
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::time::Duration;
use tracing::debug;
use wyrm_client::WyrmClient;
use wyrm_core::args::Fault;
use wyrm_core::decode::{item, list, DecodeError, Record};
use wyrm_core::{Perm, Quality, Value};
use wyrm_link_sdk::{now_us, LinkCtx};

/// What flows on an edge (spec 06: the `~val` sample plus its source key).
#[derive(Debug, Clone, PartialEq)]
pub struct Msg {
    /// Shared when it is a list or a map: a copy of a `Msg` copies no table ([`Payload`]).
    pub v: Payload,
    pub q: Quality,
    pub t: u64,
    pub key: Option<Arc<str>>,
    /// Born at the start (ADR 0040 §2): what a node sends because the flow started, not
    /// because something happened. A variable's and a `const`'s start value, a parameter
    /// echo's start value, a clock's tick at the start, the first sample of a read (the value
    /// that was already there), and everything a node sends while it handles such a sample
    /// (the runtime carries the mark on). `trigger`, `auto_run` and the event blocks never
    /// act on one, so a deploy, a hot swap or a restart runs no command through them.
    pub start: bool,
    /// Made of typed constants (2026-11-11, spec 06 0.2.30): what a pure block with no wired
    /// input calculates at the start from its constants and parameters, `now`'s start value,
    /// and everything a node sends while it handles such a sample (the runtime carries the
    /// mark on). Always also `start`. Unlike `start`, it holds on `in` of `set` and `invoke`
    /// too: such a sample gives the command its value and runs nothing.
    pub constant: bool,
    /// The progress run it belongs to (ADR 0076): the flow-wide number a `run` block, or a
    /// run that started by itself, began with; 0 for none. A `run` block's outputs and a
    /// step's outputs carry it, the runtime carries it on to everything a node sends while it
    /// handles such a sample, and a command block carries it from the sample that ran it to
    /// its `sent`, `ok` and `error`. A step report with an older number than its pipeline's
    /// open run is dropped; a sample with none belongs to the open run.
    pub epoch: u64,
}

impl Msg {
    pub fn new(v: impl Into<Payload>, q: Quality, t: u64) -> Self {
        Self {
            v: v.into(),
            q,
            t,
            key: None,
            start: false,
            constant: false,
            epoch: 0,
        }
    }

    /// The same sample, born at the start.
    pub fn at_start(mut self) -> Self {
        self.start = true;
        self
    }

    /// The same sample, made of typed constants at the start (and so born at the start).
    pub fn of_constants(mut self) -> Self {
        self.start = true;
        self.constant = true;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortType {
    Number,
    Bool,
    Map,
    Any,
}

impl PortType {
    pub fn fits(self, to: PortType) -> bool {
        self == to || self == PortType::Any || to == PortType::Any
    }

    pub fn name(self) -> &'static str {
        match self {
            PortType::Number => "number",
            PortType::Bool => "bool",
            PortType::Map => "map",
            PortType::Any => "any",
        }
    }
}

/// What an echo output repeats (ADR 0038 §1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EchoOf {
    /// The parameter of the same name: its effective value, at start and on every change.
    Param,
    /// The input of the same name: every sample, before the node handles it.
    Input,
}

/// An output that repeats a field of the node: built only when an edge reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct Echo {
    pub name: String,
    pub ty: PortType,
    pub of: EchoOf,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ports {
    pub inputs: Vec<(String, PortType)>,
    pub outputs: Vec<(String, PortType)>,
    /// The echo outputs (`crate::catalog`), apart from the declared ones.
    pub echoes: Vec<Echo>,
}

impl Ports {
    fn new(inputs: &[(&str, PortType)], outputs: &[(&str, PortType)]) -> Self {
        Self {
            inputs: inputs.iter().map(|(n, t)| ((*n).to_owned(), *t)).collect(),
            outputs: outputs.iter().map(|(n, t)| ((*n).to_owned(), *t)).collect(),
            echoes: Vec::new(),
        }
    }

    /// `out`, `event`, or `out.<name>` for a named output; else an echo output of that name.
    pub fn output(&self, port: &str) -> Option<PortType> {
        let p = port.strip_prefix("out.").unwrap_or(port);
        self.outputs
            .iter()
            .find(|(n, _)| n == port || n == p)
            .map(|(_, t)| *t)
            .or_else(|| self.echo(port).map(|e| e.ty))
    }

    /// The echo output `port`, if the node has one.
    pub fn echo(&self, port: &str) -> Option<&Echo> {
        self.echoes.iter().find(|e| e.name == port)
    }

    pub fn input(&self, port: &str) -> Option<PortType> {
        self.inputs.iter().find(|(n, _)| n == port).map(|(_, t)| *t)
    }

    /// Canonical output name (`out.event` → `event`).
    pub fn canon_output(&self, port: &str) -> String {
        let p = port.strip_prefix("out.").unwrap_or(port);
        if self.outputs.iter().any(|(n, _)| n == p) {
            p.to_owned()
        } else {
            port.to_owned()
        }
    }
}

// ---------- config errors ----------

/// Why the config of a node was refused, or why the node was not built. The compiler puts the
/// node before it (`nodes.<id>: …`, `nodes.<id>.…`); every text is the one the refusal had as
/// a `String` (audit T7, `tests/refusal_texts.rs`).
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    // ----- a field of any type; each holds the field -----
    #[error("{0}: expected a finite number")]
    Number(String),
    #[error("{0}: expected a string")]
    Text(String),
    #[error("{0}: required")]
    Required(String),
    #[error("{0}: expected true or false")]
    Bool(String),
    #[error("{0}: unknown field")]
    UnknownField(String),
    /// The value is not a name of the field's set.
    #[error("{field}: one of {names:?}")]
    OneOf {
        field: String,
        names: &'static [&'static str],
    },
    /// The whole number is outside `lo..=hi`.
    #[error("{field}: integer {lo}..={hi}")]
    Integer { field: String, lo: u64, hi: u64 },
    // ----- the node types of this module -----
    #[error("inputs: names must be [A-Za-z0-9_]+")]
    InputNames,
    #[error("columns: a map {{<block input>: <column>}} of non-empty texts")]
    RepeatColumns,
    #[error("values: a map {{<block input>: <constant>}}")]
    RepeatValues,
    #[error("columns: a list of at most 64 unique names [A-Za-z0-9_]+")]
    MapColumns,
    #[error("inputs: required non-empty array")]
    NoInputs,
    #[error("max_samples: integer 1..=100000")]
    MaxSamples,
    /// A read field (`key`, `path`) and its scope are both left out.
    #[error("{field}: required (or {scope}, with in.{field} wired)")]
    NoReadField { field: String, scope: String },
    #[error("period_ms: at least 10")]
    ShortPeriod,
    #[error("abs or pct: required")]
    NoAbsOrPct,
    #[error("size_s: must be > 0")]
    NoSize,
    #[error("high or low: required")]
    NoHighOrLow,
    /// `publish.node` is no key segment.
    #[error("node: {0}")]
    PublishNode(#[source] wyrm_core::keyspace::KeyError),
    /// Holds the type.
    #[error("type: unknown node type {0}")]
    UnknownType(String),
    /// At build: no type `ty` for the node `id`.
    #[error("{id}: unknown node type {ty}")]
    UnknownNodeType { id: String, ty: String },
    /// `expr` does not compile (the compiler's script step).
    #[error("expr: {0}")]
    Expr(#[source] script::CompileError),
    /// A script does not compile, at build: the script's own text, no field before it.
    #[error(transparent)]
    Script(#[from] script::CompileError),
    // ----- wasm -----
    #[error("wasm: no artifact store")]
    NoArtifactStore,
    /// Holds the field (`inputs`, `outputs`).
    #[error("{0}: unique names [A-Za-z0-9_]+")]
    PortNames(String),
    /// Holds the field (`inputs`, `outputs`).
    #[error("{0}: 1..=16 port names")]
    PortCount(String),
    #[error("artifact: 64 lowercase hex characters (SHA-256)")]
    ArtifactName,
    /// The artifact store did not give the component.
    #[error(transparent)]
    Artifact(#[from] crate::artifacts::ArtifactError),
    /// `config` does not encode for the guest.
    #[error("config: {0}")]
    WasmConfig(#[source] wyrm_core::codec::CodecError),
    /// The component did not start, or its `init` failed.
    #[error("artifact: {0}")]
    WasmStart(#[source] wyrm_wasm_host::Error),
    // ----- logic blocks (`crate::blocks`) -----
    #[error("inputs: at most {}", crate::blocks::MAX_ITEMS)]
    ManyInputs,
    /// Holds the name.
    #[error("inputs: {0} twice")]
    InputTwice(String),
    /// Holds the name.
    #[error("inputs: {0} is the name of a parameter")]
    InputIsParam(String),
    #[error("values: expected a map {{<input>: <value>}}")]
    ValuesNotMap,
    /// A constant for a port that is no operand of the block type.
    #[error("values.{port}: not an operand input of {block} (in, in.<inputs>)")]
    NotOperand { port: String, block: &'static str },
    #[error(
        "interval_ms: 0 (only on in) or {}..={}",
        crate::commands::MIN_INTERVAL_MS,
        crate::commands::MAX_INTERVAL_MS
    )]
    NowInterval,
    #[error("op: expected a string")]
    OpNotText,
    #[error(transparent)]
    Op(#[from] crate::blocks::NotAnOp),
    #[error(transparent)]
    Table(#[from] crate::blocks::TableConfigError),
    // ----- commands and readers -----
    #[error("args: at most {}", crate::commands::MAX_ARGS)]
    ManyArgs,
    /// Holds the name.
    #[error("args.{0}: a name of 1..=128 bytes, not __…")]
    ArgName(String),
    #[error("args: expected a map {{<argument>: <value>}}")]
    ArgsNotMap,
    #[error(
        "interval_ms: 0 (off) or {}..={}",
        crate::commands::MIN_INTERVAL_MS,
        crate::commands::MAX_INTERVAL_MS
    )]
    Interval,
    #[error("limit: 1..={}", crate::readers::MAX_HISTORY_ROWS)]
    Limit,
    #[error(transparent)]
    Query(#[from] crate::readers::QueryError),
    // ----- progress steps (`crate::progress`) -----
    #[error("total: a whole number 1..={}", crate::progress::MAX_TOTAL)]
    Total,
    /// A field refused by its typed decoder ([`wyrm_core::decode::Record`]) with its path
    /// (`meta.type: expected text`), where no variant above says it.
    #[error(transparent)]
    Field(DecodeError),
}

impl ConfigError {
    /// `wrong` for a value of another type ([`crate::decode::wrong_type`]); any other fault
    /// of the decoder as it is.
    pub(crate) fn typed(e: DecodeError, wrong: Self) -> Self {
        if crate::decode::wrong_type(&e) {
            wrong
        } else {
            Self::Field(e)
        }
    }

    pub(crate) fn required(field: &str) -> Self {
        Self::Required(field.to_owned())
    }
}

/// A field refused by a typed decoder, as the variant that has said it so far: the same text
/// whether a node reads its config through a struct or did by hand.
impl From<DecodeError> for ConfigError {
    fn from(e: DecodeError) -> Self {
        match e.fault {
            Fault::Missing => Self::Required(e.path),
            Fault::Type("text") => Self::Text(e.path),
            Fault::Type("true or false") => Self::Bool(e.path),
            Fault::Type("a number") | Fault::NotFinite => Self::Number(e.path),
            _ => Self::Field(e),
        }
    }
}

/// The config of a `publish` node, decoded once: the node it publishes under
/// `dataflows/<id>/nodes/` and the meta that node is declared with.
#[derive(Debug, Clone, PartialEq)]
pub struct PublishCfg {
    pub node: String,
    pub meta: PublishMeta,
}

/// `publish.meta`: what the published node declares (`type`, `is`, `unit`, `attr`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PublishMeta {
    pub ty: Option<String>,
    pub is: Option<String>,
    pub unit: Option<String>,
    pub attr: Option<Map>,
}

impl PublishCfg {
    pub fn of(cfg: &Map) -> Result<Self, ConfigError> {
        only(cfg, &["node", "meta"])?;
        let mut r = Record::of(cfg.clone());
        let node: String = r.req("node")?;
        wyrm_core::keyspace::validate_segment(&node).map_err(ConfigError::PublishNode)?;
        let meta = r
            .opt_record("meta", |mut m| {
                Ok(PublishMeta {
                    ty: m.opt("type")?,
                    is: m.opt("is")?,
                    unit: m.opt("unit")?,
                    attr: m.opt("attr")?,
                })
            })?
            .unwrap_or_default();
        Ok(Self { node, meta })
    }
}

// ---------- config helpers ----------

pub(crate) fn f(cfg: &Map, k: &str) -> Result<Option<f64>, ConfigError> {
    match cfg.get(k) {
        None => Ok(None),
        Some(v) => v
            .as_f64()
            .filter(|x| x.is_finite())
            .map(Some)
            .ok_or_else(|| ConfigError::Number(k.to_owned())),
    }
}

/// The text of the field `k` of a node's config; `None` when there is none or it is of
/// another type (the config check refused that before any node is built).
pub(crate) fn text_field(cfg: &Map, k: &str) -> Option<String> {
    cfg.get(k).cloned().and_then(|v| item::<String>(k, v).ok())
}

/// The text field `k` of a config; another type, `null` too, is refused with its name.
pub(crate) fn s(cfg: &Map, k: &str) -> Result<Option<String>, ConfigError> {
    match cfg.get(k).cloned() {
        None => Ok(None),
        Some(v) => Ok(Some(item::<String>(k, v)?)),
    }
}

/// [`s`] of a field that must be there.
pub(crate) fn req_s(cfg: &Map, k: &str) -> Result<String, ConfigError> {
    s(cfg, k)?.ok_or_else(|| ConfigError::required(k))
}

/// The true-or-false field `k` of a config, `default` when absent; another type, `null`
/// too, is refused with its name.
pub(crate) fn b(cfg: &Map, k: &str, default: bool) -> Result<bool, ConfigError> {
    match cfg.get(k).cloned() {
        None => Ok(default),
        Some(v) => Ok(item::<bool>(k, v)?),
    }
}

pub(crate) fn only(cfg: &Map, known: &[&str]) -> Result<(), ConfigError> {
    match cfg.keys().find(|k| !known.contains(&k.as_str())) {
        Some(k) => Err(ConfigError::UnknownField(k.clone())),
        None => Ok(()),
    }
}

/// The parameter `k` as a value of the set `T` (`default` when it is left out). Another
/// name, or a value that is not text, is refused; the error lists the names of `T`.
pub(crate) fn pick_of<T: wyrm_core::named::Named>(
    cfg: &Map,
    k: &str,
    default: T,
) -> Result<T, ConfigError> {
    match s(cfg, k)? {
        None => Ok(default),
        Some(v) => T::from_name(&v).ok_or_else(|| ConfigError::OneOf {
            field: k.to_owned(),
            names: T::NAMES,
        }),
    }
}

/// `inputs`: a list of one or more names `[A-Za-z0-9_]+`.
pub(crate) fn names(cfg: &Map) -> Result<Vec<String>, ConfigError> {
    given_names(cfg)?.ok_or(ConfigError::NoInputs)
}

/// [`names`] when `inputs` is there; `None` when it is not.
pub(crate) fn given_names(cfg: &Map) -> Result<Option<Vec<String>>, ConfigError> {
    let ok = |n: &String| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let Some(v) = Record::of(cfg.clone()).present("inputs") else {
        return Ok(None);
    };
    match item::<Vec<String>>("inputs", v) {
        Ok(all) if all.is_empty() => Err(ConfigError::NoInputs),
        Ok(all) if all.iter().all(ok) => Ok(Some(all)),
        Ok(_)
        | Err(DecodeError {
            fault: Fault::Item { .. },
            ..
        }) => Err(ConfigError::InputNames),
        Err(_) => Err(ConfigError::NoInputs),
    }
}

/// `window.max_samples`: an integer 1..=100 000, default 10 000. One parser
/// for the node and for the compiler's memory check.
pub fn max_samples(cfg: &Map) -> Result<u64, ConfigError> {
    match Record::of(cfg.clone()).present("max_samples") {
        None => Ok(10_000),
        Some(v) => item::<u64>("max_samples", v)
            .ok()
            .filter(|u| (1..=100_000).contains(u))
            .ok_or(ConfigError::MaxSamples),
    }
}

/// The key a command sink acts on (`<path>/~act/<action>`, `<path>/~set`),
/// relative or absolute as written; `None` for other node types.
pub fn command_target(ty: &str, cfg: &Map) -> Option<String> {
    let mut r = Record::of(cfg.clone());
    let path = text_of(r.present("path")?)?;
    let path = path.trim_end_matches('/');
    match ty {
        "invoke" => Some(format!("{path}/~act/{}", text_of(r.present("action")?)?)),
        "set" => Some(format!("{path}/~set")),
        _ => None,
    }
}

/// `v` as a text; `None` for any other value.
fn text_of(v: Value) -> Option<String> {
    item::<String>("", v).ok()
}

/// `const.value` as it is there, `null` too.
fn const_value(cfg: &Map) -> Option<Value> {
    Record::of(cfg.clone()).present("value")
}

/// The fields of a node type that name what it reads, each with the parameter that holds its
/// scope: `(field, scope)`. The field is a config key and the port `in.<field>`; a value from
/// the port is read only inside the scope (ADR 0040 §1, [`crate::scope`]).
pub fn read_fields(ty: &str) -> &'static [(&'static str, &'static str)] {
    match ty {
        "subscribe" | "liveliness" | "load_value" | "load_history" | "get_node" => {
            &[("key", "key_scope")]
        }
        "list_children" => &[("path", "path_scope")],
        _ => &[],
    }
}

/// Config check of a read field: the key is a text, the scope is a text, and one of them is
/// given (a node with a scope alone reads nothing until its port brings a key).
pub(crate) fn read_field(cfg: &Map, field: &str, scope: &str) -> Result<(), ConfigError> {
    let key = s(cfg, field)?;
    if s(cfg, scope)?.is_none() && key.is_none() {
        return Err(ConfigError::NoReadField {
            field: field.to_owned(),
            scope: scope.to_owned(),
        });
    }
    Ok(())
}

/// `scale`'s range parameters: given (in the config or on their ports), `in` is mapped from
/// `input_min`…`input_max` to `output_min`…`output_max` (defaults 0, 1, 0, 100) before
/// `k × · + b`.
const SCALE_RANGE: &[&str] = &["input_min", "input_max", "output_min", "output_max"];

/// `alarm`'s parameters with a port `in.<p>` (spec 06 0.2.17).
const ALARM_PORTS: &[&str] = &["high", "low", "hysteresis", "delay_s", "return_delay_s"];

/// A sample on a parameter's port `in.<p>` (spec 06 0.2.17, ADR 0032 §2 style: the config
/// gives the start, the last good sample wins): a finite number that `ok` accepts, else
/// `None` (ignored, the last good value stays).
fn param_sample(m: &Msg, ok: impl Fn(f64) -> bool) -> Option<f64> {
    m.v.as_f64().filter(|x| x.is_finite() && ok(*x))
}

/// The effective parameters of a node with parameter ports, and their change counter.
struct Live {
    params: BTreeMap<String, Value>,
    rev: u64,
}

impl Live {
    fn new(ty: &str, cfg: &Map) -> Self {
        Self {
            params: crate::catalog::effective_params(ty, cfg),
            rev: 0,
        }
    }

    fn set(&mut self, p: &str, x: f64) {
        self.params.insert(p.to_owned(), Value::Float(x));
        self.rev += 1;
    }

    fn get(&self) -> Option<(u64, &BTreeMap<String, Value>)> {
        Some((self.rev, &self.params))
    }
}

/// Ports and config validation of a node type (compiler step 3), with the echo outputs of its
/// fields (ADR 0038 §1).
pub fn ports(ty: &str, cfg: &Map) -> Result<Ports, ConfigError> {
    let mut p = declared_ports(ty, cfg)?;
    p.echoes = crate::catalog::echoes(ty, &p);
    Ok(p)
}

/// The ports of a type that its own module declares (blocks, progress steps, `repeat`).
fn module_ports(ty: &str, cfg: &Map) -> Option<Result<Ports, ConfigError>> {
    crate::blocks::ports(ty, cfg)
        .or_else(|| crate::progress::ports_of(ty, cfg))
        .or_else(|| crate::repeat::ports_of(ty, cfg))
        .or_else(|| crate::repeat::map::ports_of(ty, cfg))
}

fn declared_ports(ty: &str, cfg: &Map) -> Result<Ports, ConfigError> {
    use PortType::*;
    if let Some(r) = module_ports(ty, cfg) {
        return r;
    }
    Ok(match ty {
        "subscribe" | "liveliness" => {
            only(cfg, &["key", "key_scope"])?;
            read_field(cfg, "key", "key_scope")?;
            let out = if ty == "liveliness" { Bool } else { Any };
            Ports::new(&[("in.key", Any)], &[("out", out), ("error", Any)])
        }
        "timer" => {
            only(cfg, &["period_ms"])?;
            let p = f(cfg, "period_ms")?.ok_or_else(|| ConfigError::required("period_ms"))?;
            if p < 10.0 {
                return Err(ConfigError::ShortPeriod);
            }
            Ports::new(&[("in.period_ms", Number)], &[("out", Number)])
        }
        "const" => {
            only(cfg, &["value"])?;
            const_value(cfg).ok_or_else(|| ConfigError::required("value"))?;
            Ports::new(&[], &[("out", Any)])
        }
        "expression" => {
            only(cfg, &["inputs", "expr", "trigger", "quality"])?;
            req_s(cfg, "expr")?;
            pick_of(cfg, "trigger", Trigger::Any)?;
            pick_of(cfg, "quality", QualityMode::Worst)?;
            let ins: Vec<String> = names(cfg)?.into_iter().map(|n| format!("in.{n}")).collect();
            Ports {
                inputs: ins.into_iter().map(|n| (n, Any)).collect(),
                outputs: vec![("out".into(), Any)],
                echoes: Vec::new(),
            }
        }
        "scale" => {
            only(
                cfg,
                &["k", "b"]
                    .iter()
                    .chain(SCALE_RANGE)
                    .copied()
                    .collect::<Vec<_>>(),
            )?;
            for k in ["k", "b"].iter().chain(SCALE_RANGE) {
                f(cfg, k)?;
            }
            let mut ins = vec![("in".to_owned(), Number)];
            ins.extend(
                ["k", "b"]
                    .iter()
                    .chain(SCALE_RANGE)
                    .map(|r| (format!("in.{r}"), Number)),
            );
            Ports {
                inputs: ins,
                outputs: vec![("out".into(), Number), ("input_out_of_range".into(), Bool)],
                echoes: Vec::new(),
            }
        }
        "deadband" => {
            only(cfg, &["abs", "pct"])?;
            if f(cfg, "abs")?.is_none() && f(cfg, "pct")?.is_none() {
                return Err(ConfigError::NoAbsOrPct);
            }
            Ports::new(
                &[("in", Number), ("in.abs", Number), ("in.pct", Number)],
                &[("out", Number)],
            )
        }
        "window" => {
            only(cfg, &["kind", "size_s", "fn", "max_samples"])?;
            pick_of(cfg, "kind", WindowKind::Tumbling)?;
            pick_of(cfg, "fn", WindowFn::Avg)?;
            max_samples(cfg)?;
            let size = f(cfg, "size_s")?.ok_or_else(|| ConfigError::required("size_s"))?;
            if size <= 0.0 {
                return Err(ConfigError::NoSize);
            }
            Ports::new(&[("in", Number), ("in.size_s", Number)], &[("out", Number)])
        }
        "alarm" => {
            only(
                cfg,
                &[
                    "high",
                    "low",
                    "hysteresis",
                    "delay_s",
                    "return_delay_s",
                    "on_bad",
                ],
            )?;
            if f(cfg, "high")?.is_none() && f(cfg, "low")?.is_none() {
                return Err(ConfigError::NoHighOrLow);
            }
            f(cfg, "hysteresis")?;
            f(cfg, "delay_s")?;
            f(cfg, "return_delay_s")?;
            pick_of(cfg, "on_bad", OnBad::Hold)?;
            let mut ins = vec![("in".to_owned(), Number)];
            ins.extend(ALARM_PORTS.iter().map(|p| (format!("in.{p}"), Number)));
            Ports {
                inputs: ins,
                outputs: vec![("out".into(), Bool), ("event".into(), Map)],
                echoes: Vec::new(),
            }
        }
        "latch" => {
            only(cfg, &["reset"])?;
            pick_of(cfg, "reset", Reset::Manual)?;
            Ports::new(&[("in", Bool), ("reset", Bool)], &[("out", Bool)])
        }
        "delay" => {
            only(cfg, &["ms"])?;
            f(cfg, "ms")?.ok_or_else(|| ConfigError::required("ms"))?;
            Ports::new(&[("in", Any), ("in.ms", Number)], &[("out", Any)])
        }
        "filter" => {
            only(cfg, &["expr"])?;
            req_s(cfg, "expr")?;
            Ports::new(&[("in", Any)], &[("out", Any)])
        }
        "publish" => {
            PublishCfg::of(cfg)?;
            Ports::new(&[("in", Any)], &[])
        }
        "invoke" | "set" => crate::commands::ports(ty, cfg)?,
        "load_value" | "list_children" | "load_history" | "get_node" => {
            crate::readers::ports(ty, cfg)?
        }
        "wasm" => {
            let w = WasmCfg::parse(cfg)?;
            Ports {
                inputs: w.inputs.into_iter().map(|n| (n, Any)).collect(),
                outputs: w.outputs.into_iter().map(|n| (n, Any)).collect(),
                echoes: Vec::new(),
            }
        }
        other => return Err(ConfigError::UnknownType(other.to_owned())),
    })
}

/// Compiler step 6: rhai compiles with only the declared names.
pub fn check_script(ty: &str, cfg: &Map) -> Result<(), ConfigError> {
    // an engine only for the types that have a script: one per node of a 1000-node
    // definition was most of its compile time (ADR 0040 §3)
    if !matches!(ty, "expression" | "filter") {
        // the per-row scripts of the table blocks (ADR 0044 §2) compile with the block
        return crate::blocks::check_scripts(ty, cfg);
    }
    let e = script::engine();
    match ty {
        "expression" => {
            let n = names(cfg)?;
            let refs: Vec<&str> = n.iter().map(String::as_str).collect();
            script::compile(&e, &req_s(cfg, "expr")?, &refs)
                .map(|_| ())
                .map_err(ConfigError::Expr)
        }
        "filter" => filter_script(&e, &req_s(cfg, "expr")?)
            .map(|_| ())
            .map_err(ConfigError::Expr),
        _ => Ok(()),
    }
}

/// Whether a node of type `ty` runs on `dataflows/<id>/~act/trigger {node}` (ADR 0040 §2).
pub fn triggerable(ty: &str) -> bool {
    matches!(
        ty,
        "invoke" | "set" | "load_value" | "list_children" | "load_history" | "get_node"
    )
}

/// Whether a node of type `ty` is a reader: `~act/trigger` asks the caller to read what it
/// reads, not to hold a command's level (ADR 0044 §4).
pub fn is_reader(ty: &str) -> bool {
    matches!(
        ty,
        "load_value" | "list_children" | "load_history" | "get_node"
    )
}

/// Minimum flow permission a node needs (compiler step 7).
pub fn needs_perm(ty: &str) -> Option<Perm> {
    matches!(ty, "invoke" | "set").then_some(Perm::Write)
}

// ---------- runtime interface ----------

/// The name of an output a sample goes out on. A node names its outputs in its code, so a
/// name is borrowed as it stands there; only a name made while the flow runs is owned.
pub type PortName = std::borrow::Cow<'static, str>;

/// Emitted samples of one call.
#[derive(Default)]
pub struct Out(pub Vec<(PortName, Msg)>);

impl Out {
    pub fn emit(&mut self, port: impl Into<PortName>, m: Msg) {
        self.0.push((port.into(), m));
    }
}

/// Feeds a sample into a node's own inbox on an internal port.
pub type Inject = Arc<dyn Fn(&str, Msg) + Send + Sync>;

/// The check a command of a flow passes just before it is sent (ADR 0075 §5): `true` sends
/// it. Given the full target key (`…/~act/<a>`, `…/~set`). A flow with config targets on
/// sites below gets one that asks whether its deployer still holds `config` there (and counts
/// a refusal); a command on the flow's own site always passes.
pub type CommandGuard = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// Side-effect handle of a node (I/O happens in spawned tasks; results
/// come back through `inject` as inputs on internal ports `__*`).
#[derive(Clone)]
pub struct Io {
    pub client: WyrmClient,
    pub ctx: LinkCtx,
    pub site: String,
    pub flow: String,
    pub inject: Inject,
    /// [`CommandGuard`] of the flow's commands; `None` sends every one.
    pub guard: Option<CommandGuard>,
}

impl Io {
    /// `downstream/x` → `wy/<site>/downstream/x`; absolute `wy/...` kept.
    pub fn full_key(&self, k: &str) -> String {
        if k.starts_with("wy/") {
            k.to_owned()
        } else {
            format!("wy/{}/{}", self.site, k.trim_start_matches('/'))
        }
    }
}

pub trait Node: Send {
    /// Sources start their I/O here.
    fn start(&mut self, _io: &Io) {}
    fn input(&mut self, port: &str, m: Msg, io: &Io, out: &mut Out);
    fn tick_every(&self) -> Option<Duration> {
        None
    }
    fn tick(&mut self, _now: u64, _out: &mut Out) {}
    /// Whether the node's clock ticks once at the start (as a `timer` does) or first after
    /// one full period (a command's `interval_ms`: a deploy never runs a command).
    fn first_tick_now(&self) -> bool {
        true
    }
    fn state(&self) -> Option<Value> {
        None
    }
    fn restore(&mut self, _state: &Value) {}
    /// The effective value of each parameter, for a node whose parameters change while it runs
    /// (a sample on `in.<p>`, or the node itself), with a counter that grows on every change
    /// (ADR 0038). `None`: the parameters are the config ([`crate::catalog::effective_params`]).
    fn live_params(&self) -> Option<(u64, &BTreeMap<String, Value>)> {
        None
    }
    /// The inputs' constants (config `values`, spec 06 0.2.19) as `(port, value)`: each is the
    /// input's value until a sample replaces it. They calculate nothing by themselves (a pure
    /// block with no wired input calculates from them once at start, [`Node::unwired`], spec 06
    /// 0.2.30); `watch` shows them as
    /// the inputs' values from the start.
    fn seeds(&self) -> Vec<(String, Value)> {
        Vec::new()
    }
    /// Called before [`Node::start`] when no edge leads into the node: a pure block then
    /// calculates once at the start from its constants (spec 06 0.2.30).
    fn unwired(&mut self) {}
    /// Called before [`Node::start`] with the flow's progress (ADR 0076): the progress blocks
    /// (`step`, `step_report`, `run`) keep it; every other node ignores it.
    fn progress(&mut self, _progress: &Arc<crate::progress::Progress>) {}
    /// Called before [`Node::start`] on a `repeat` with its block and the way to start its
    /// instances (ADR 0076 §1); every other node is never given one.
    fn instances(&mut self, _host: crate::runtime::RepeatHost) {}
    /// Called before [`Node::start`] on each node of an instance of a repeated block (ADR 0076
    /// §1): a `map` block then takes its row from the repeat; every other node ignores it.
    fn in_repeat(&mut self) {}
}

/// `map[key] = v`; the key is copied only when the map does not have it yet.
pub(crate) fn put<V>(map: &mut BTreeMap<String, V>, key: &str, v: V) {
    match map.get_mut(key) {
        Some(slot) => *slot = v,
        None => {
            map.insert(key.to_owned(), v);
        }
    }
}

pub(crate) fn truthy(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        v => v.as_f64().is_some_and(|x| x != 0.0),
    }
}

// ---------- sources ----------

/// The I/O tasks a source started: they end with the node (a stop, a hot swap, the end of a
/// preview), not later.
#[derive(Default)]
pub(crate) struct Tasks(pub(crate) Vec<tokio::task::JoinHandle<()>>);

impl Drop for Tasks {
    fn drop(&mut self) {
        for t in &self.0 {
            t.abort();
        }
    }
}

struct Timer {
    period: Duration,
    n: u64,
    live: Live,
}

impl Node for Timer {
    fn input(&mut self, p: &str, m: Msg, _io: &Io, _out: &mut Out) {
        if p == "in.period_ms" {
            if let Some(x) = param_sample(&m, |x| x >= 10.0) {
                self.period = Duration::from_secs_f64(x / 1000.0);
                self.live.set("period_ms", x);
            }
        }
    }
    fn tick_every(&self) -> Option<Duration> {
        Some(self.period)
    }
    fn tick(&mut self, now: u64, out: &mut Out) {
        self.n += 1;
        out.emit("out", Msg::new(Value::UInt(self.n), Quality::Good, now));
    }
    fn live_params(&self) -> Option<(u64, &BTreeMap<String, Value>)> {
        self.live.get()
    }
}

struct Const(Value);

impl Node for Const {
    fn start(&mut self, io: &Io) {
        (io.inject)(
            "__src",
            Msg::new(self.0.clone(), Quality::Good, now_us()).at_start(),
        );
    }
    fn input(&mut self, port: &str, m: Msg, _io: &Io, out: &mut Out) {
        if port == "__src" {
            out.emit("out", m);
        }
    }
}

// ---------- operators ----------

struct Expression {
    engine: rhai::Engine,
    ast: rhai::AST,
    inputs: Vec<String>,
    last: BTreeMap<String, Msg>,
    fresh: BTreeMap<String, bool>,
    all: bool,
    quality: QualityMode,
    /// The script's variables, one per input in the order of `inputs`, and its `state`.
    vars: script::Vars,
    errors: u64,
}

impl Expression {
    fn worst(&self) -> Quality {
        self.last
            .values()
            .map(|m| m.q)
            .max_by_key(|q| q.code())
            .unwrap_or(Quality::Good)
    }
}

impl Node for Expression {
    fn input(&mut self, port: &str, m: Msg, _io: &Io, out: &mut Out) {
        let Some(name) = port.strip_prefix("in.") else {
            return;
        };
        put(&mut self.last, name, m);
        put(&mut self.fresh, name, true);
        // Every input must have been seen; `all` also needs a fresh one each.
        if self.inputs.iter().any(|n| !self.last.contains_key(n)) {
            return;
        }
        if self.all
            && self
                .inputs
                .iter()
                .any(|n| !self.fresh.get(n).copied().unwrap_or(false))
        {
            return;
        }
        for v in self.fresh.values_mut() {
            *v = false;
        }
        let now = now_us();
        // every input's variable anew, in the map the call before left there; what a script
        // sees of one input, in the order of a map's keys
        let keys = ["age_ms", "q", "t", "v"];
        for (i, n) in self.inputs.iter().enumerate() {
            let (Some(m), Some(var)) = (self.last.get(n), self.vars.var(i)) else {
                continue;
            };
            let values = [
                rhai::Dynamic::from_int((now.saturating_sub(m.t) / 1000) as i64),
                rhai::Dynamic::from_int(i64::from(m.q.code())),
                rhai::Dynamic::from_int(m.t as i64),
                script::to_dynamic(&m.v),
            ];
            script::set_map(var, keys.into_iter(), values.into_iter());
        }
        let t = self.last.values().map(|m| m.t).max().unwrap_or(now);
        let r = match script::eval(&self.engine, &self.ast, &mut self.vars) {
            Ok(r) => r,
            Err(e) => {
                self.errors += 1;
                debug!("expression error: {e}");
                return;
            }
        };
        if r.is_unit() {
            return;
        }
        let v = script::from_dynamic(&r);
        let (v, q) = match self.quality {
            QualityMode::Ignore => (v, Quality::Good),
            // the script sets the quality: `{v, q}` with `q` a code or a name; a result
            // without a valid one is `bad`, never `good` (docs/flow-blocks.md)
            QualityMode::Custom => match v {
                Value::Map(m) => {
                    let mut r = Record::of(m);
                    match r.present("v") {
                        Some(v) => (v, crate::codes::quality_of(r.present("q").as_ref())),
                        None => (Value::Map(r.rest()), Quality::Bad),
                    }
                }
                v => (v, Quality::Bad),
            },
            QualityMode::Worst => (v, self.worst()),
        };
        out.emit("out", Msg::new(v, q, t));
    }

    fn state(&self) -> Option<Value> {
        self.vars.state()
    }

    fn restore(&mut self, st: &Value) {
        if let Some(m) = script::to_dynamic(st).try_cast::<rhai::Map>() {
            self.vars.set_state(m);
        }
    }
}

/// One sample of a window's state, `[t, x, q]`; `None` when it does not decode.
fn window_sample(v: Value) -> Option<(u64, f64, Quality)> {
    let mut a = list("", v, |_, v| Ok(v)).ok()?.into_iter();
    let t = item::<u64>("", a.next()?).ok()?;
    let x = item::<f64>("", a.next()?).ok()?;
    let q = a.next()?;
    Some((t, x, crate::codes::quality_of(Some(&q))))
}

struct Scale {
    k: f64,
    b: f64,
    /// `[input_min, input_max, output_min, output_max]` once one is given.
    range: Option<[f64; 4]>,
    /// The effective parameters (ADR 0038): the config, then the samples on the range ports.
    params: BTreeMap<String, Value>,
    rev: u64,
}

impl Scale {
    fn range_from(cfg: &Map) -> Option<[f64; 4]> {
        let mut r = Record::of(cfg.clone());
        let given: Vec<Option<f64>> = SCALE_RANGE
            .iter()
            .map(|k| r.opt::<f64>(k).ok().flatten())
            .collect();
        given.iter().any(Option::is_some).then(|| {
            let d = [0.0, 1.0, 0.0, 100.0];
            std::array::from_fn(|i| given[i].unwrap_or(d[i]))
        })
    }
}

impl Node for Scale {
    fn input(&mut self, port: &str, m: Msg, _io: &Io, out: &mut Out) {
        if let Some(p @ ("k" | "b")) = port.strip_prefix("in.") {
            if let Some(x) = param_sample(&m, |_| true) {
                if p == "k" {
                    self.k = x;
                } else {
                    self.b = x;
                }
                self.params.insert(p.to_owned(), Value::Float(x));
                self.rev += 1;
            }
            return;
        }
        if let Some(i) = port
            .strip_prefix("in.")
            .and_then(|r| SCALE_RANGE.iter().position(|x| *x == r))
        {
            if let Some(x) = m.v.as_f64().filter(|x| x.is_finite()) {
                let r = self.range.get_or_insert([0.0, 1.0, 0.0, 100.0]);
                r[i] = x;
                self.params
                    .insert(SCALE_RANGE[i].to_owned(), Value::Float(x));
                self.rev += 1;
            }
            return;
        }
        let Some(x) = m.v.as_f64() else { return };
        let x = match self.range {
            None => x,
            Some([i0, i1, o0, o1]) => {
                if i1 == i0 {
                    return;
                }
                let outside = x < i0.min(i1) || x > i0.max(i1);
                out.emit(
                    "input_out_of_range",
                    Msg::new(Value::Bool(outside), m.q, m.t),
                );
                o0 + (x - i0) * (o1 - o0) / (i1 - i0)
            }
        };
        let y = x * self.k + self.b;
        if y.is_finite() {
            out.emit("out", Msg::new(Value::Float(y), m.q, m.t));
        }
    }

    fn live_params(&self) -> Option<(u64, &BTreeMap<String, Value>)> {
        Some((self.rev, &self.params))
    }
}

struct Deadband {
    abs: Option<f64>,
    pct: Option<f64>,
    last: Option<(f64, Quality)>,
    live: Live,
}

impl Node for Deadband {
    fn input(&mut self, p: &str, m: Msg, _io: &Io, out: &mut Out) {
        if let Some(name @ ("abs" | "pct")) = p.strip_prefix("in.") {
            if let Some(x) = param_sample(&m, |_| true) {
                if name == "abs" {
                    self.abs = Some(x);
                } else {
                    self.pct = Some(x);
                }
                self.live.set(name, x);
            }
            return;
        }
        let Some(x) = m.v.as_f64() else { return };
        let pass = match self.last {
            None => true,
            Some((l, q)) => {
                q != m.q
                    || self.abs.is_some_and(|a| (x - l).abs() >= a)
                    || self
                        .pct
                        .is_some_and(|p| (x - l).abs() >= l.abs() * p / 100.0)
            }
        };
        if pass {
            self.last = Some((x, m.q));
            out.emit("out", m);
        }
    }
    fn state(&self) -> Option<Value> {
        self.last
            .map(|(x, q)| Value::Array(vec![Value::Float(x), Value::UInt(u64::from(q.code()))]))
    }
    fn restore(&mut self, st: &Value) {
        // `[x, q]`, as `state` writes it
        let mut a = list("state", st.clone(), |_, v| Ok(v))
            .unwrap_or_default()
            .into_iter();
        if let (Some(x), Some(q)) = (a.next().and_then(|v| item::<f64>("", v).ok()), a.next()) {
            self.last = Some((x, crate::codes::quality_of(Some(&q))));
        }
    }
    fn live_params(&self) -> Option<(u64, &BTreeMap<String, Value>)> {
        self.live.get()
    }
}

struct Window {
    tumbling: bool,
    size_us: u64,
    func: WindowFn,
    max: usize,
    buf: VecDeque<(u64, f64, Quality)>,
    start: Option<u64>,
    live: Live,
}

impl Window {
    fn compute(&self, end: u64) -> Option<Msg> {
        if self.buf.is_empty() {
            return None;
        }
        let xs: Vec<f64> = self.buf.iter().map(|(_, x, _)| *x).collect();
        let v = match self.func {
            WindowFn::Min => xs.iter().copied().fold(f64::INFINITY, f64::min),
            WindowFn::Max => xs.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            WindowFn::Sum => xs.iter().sum(),
            WindowFn::Count => xs.len() as f64,
            WindowFn::Rate => {
                let (t0, x0, _) = self.buf.front()?;
                let (t1, x1, _) = self.buf.back()?;
                if t1 <= t0 {
                    return None;
                }
                (x1 - x0) / ((t1 - t0) as f64 / 1e6)
            }
            WindowFn::Avg => xs.iter().sum::<f64>() / xs.len() as f64,
        };
        let good = self
            .buf
            .iter()
            .filter(|(_, _, q)| *q == Quality::Good)
            .count();
        let q = if good * 2 < self.buf.len() {
            Quality::Uncertain
        } else {
            Quality::Good
        };
        Some(Msg::new(Value::Float(v), q, end))
    }
}

impl Node for Window {
    fn input(&mut self, p: &str, m: Msg, _io: &Io, out: &mut Out) {
        if p == "in.size_s" {
            if let Some(x) = param_sample(&m, |x| x > 0.0) {
                self.size_us = ((x * 1e6) as u64).max(1);
                self.live.set("size_s", x);
            }
            return;
        }
        let Some(x) = m.v.as_f64() else { return };
        if m.q == Quality::Bad {
            return;
        }
        self.start.get_or_insert(m.t);
        self.buf.push_back((m.t, x, m.q));
        while self.buf.len() > self.max {
            self.buf.pop_front();
        }
        if !self.tumbling {
            let from = m.t.saturating_sub(self.size_us);
            while self.buf.front().is_some_and(|(t, _, _)| *t < from) {
                self.buf.pop_front();
            }
            if let Some(r) = self.compute(m.t) {
                out.emit("out", r);
            }
        }
    }
    fn tick_every(&self) -> Option<Duration> {
        self.tumbling
            .then(|| Duration::from_micros(self.size_us.clamp(10_000, 1_000_000)))
    }
    fn tick(&mut self, now: u64, out: &mut Out) {
        let Some(start) = self.start else { return };
        if now >= start + self.size_us {
            let end = start + self.size_us;
            if let Some(r) = self.compute(end) {
                out.emit("out", r);
            }
            self.buf.clear();
            self.start = Some(end.max(now - (now - end) % self.size_us.max(1)));
        }
    }
    fn state(&self) -> Option<Value> {
        let items = self
            .buf
            .iter()
            .map(|(t, x, q)| {
                Value::Array(vec![
                    Value::UInt(*t),
                    Value::Float(*x),
                    Value::UInt(u64::from(q.code())),
                ])
            })
            .collect();
        Some(Value::Map(BTreeMap::from([
            ("buf".into(), Value::Array(items)),
            (
                "start".into(),
                self.start.map(Value::UInt).unwrap_or(Value::Null),
            ),
        ])))
    }
    fn restore(&mut self, st: &Value) {
        // `{start, buf: [[t, x, q], …]}`, as `state` writes it; a sample that does not
        // decode is left out, the others are kept
        let Ok(mut r) = Record::new(st.clone()) else {
            return;
        };
        if let Ok(Some(s)) = r.opt::<u64>("start") {
            self.start = Some(s);
        }
        let samples = r
            .opt_list("buf", |_, it| Ok(window_sample(it)))
            .ok()
            .flatten()
            .unwrap_or_default();
        self.buf.extend(samples.into_iter().flatten());
    }
    fn live_params(&self) -> Option<(u64, &BTreeMap<String, Value>)> {
        self.live.get()
    }
}

struct Alarm {
    high: Option<f64>,
    low: Option<f64>,
    hyst: f64,
    delay_us: u64,
    ret_us: u64,
    on_bad: OnBad,
    active: bool,
    pending: Option<(bool, u64, f64)>,
    live: Live,
}

impl Alarm {
    fn set(&mut self, on: bool, v: f64, t: u64, out: &mut Out) {
        if self.active == on {
            return;
        }
        self.active = on;
        out.emit("out", Msg::new(Value::Bool(on), Quality::Good, t));
        let mut ev = BTreeMap::new();
        ev.insert(
            "edge".into(),
            Value::Str(if on { "rising" } else { "falling" }.into()),
        );
        ev.insert("value".into(), Value::Float(v));
        ev.insert("t".into(), Value::UInt(t));
        out.emit("event", Msg::new(Value::Map(ev), Quality::Good, t));
    }
}

impl Node for Alarm {
    fn input(&mut self, p: &str, m: Msg, _io: &Io, out: &mut Out) {
        if let Some(name) = p
            .strip_prefix("in.")
            .and_then(|n| ALARM_PORTS.iter().find(|x| **x == n))
        {
            let delay = name.ends_with("delay_s");
            if let Some(x) = param_sample(&m, |x| !delay || x >= 0.0) {
                match *name {
                    "high" => self.high = Some(x),
                    "low" => self.low = Some(x),
                    "hysteresis" => self.hyst = x,
                    "delay_s" => self.delay_us = (x * 1e6) as u64,
                    _ => self.ret_us = (x * 1e6) as u64,
                }
                self.live.set(name, x);
            }
            return;
        }
        if m.q == Quality::Bad {
            // Lost data must not raise false alarms or clear real ones.
            match self.on_bad {
                OnBad::Clear => self.set(false, f64::NAN, m.t, out),
                OnBad::Raise => self.set(true, f64::NAN, m.t, out),
                OnBad::Hold => {}
            }
            self.pending = None;
            return;
        }
        let Some(x) = m.v.as_f64() else { return };
        let on = self.high.is_some_and(|h| x > h) || self.low.is_some_and(|l| x < l);
        let off = self.high.is_none_or(|h| x < h - self.hyst)
            && self.low.is_none_or(|l| x > l + self.hyst);
        if !self.active && on {
            if self.delay_us == 0 {
                self.set(true, x, m.t, out);
            } else if !matches!(self.pending, Some((true, _, _))) {
                self.pending = Some((true, m.t + self.delay_us, x));
            }
        } else if self.active && off {
            if self.ret_us == 0 {
                self.set(false, x, m.t, out);
            } else if !matches!(self.pending, Some((false, _, _))) {
                self.pending = Some((false, m.t + self.ret_us, x));
            }
        } else if !self.active && !on || self.active && !off {
            self.pending = None;
        }
    }
    fn tick_every(&self) -> Option<Duration> {
        (self.delay_us > 0 || self.ret_us > 0).then(|| Duration::from_millis(50))
    }
    fn tick(&mut self, now: u64, out: &mut Out) {
        if let Some((target, due, x)) = self.pending {
            if now >= due {
                self.pending = None;
                self.set(target, x, now, out);
            }
        }
    }
    fn state(&self) -> Option<Value> {
        Some(Value::Bool(self.active))
    }
    fn restore(&mut self, st: &Value) {
        if let Ok(b) = item::<bool>("state", st.clone()) {
            self.active = b;
        }
    }
    fn live_params(&self) -> Option<(u64, &BTreeMap<String, Value>)> {
        self.live.get()
    }
}

struct Latch {
    auto: bool,
    on: bool,
}

impl Node for Latch {
    fn input(&mut self, port: &str, m: Msg, _io: &Io, out: &mut Out) {
        let v = truthy(&m.v);
        let next = match port {
            "reset" if v => false,
            "in" if v => true,
            "in" if self.auto => false,
            _ => self.on,
        };
        if next != self.on {
            self.on = next;
            out.emit("out", Msg::new(Value::Bool(next), m.q, m.t));
        }
    }
    fn state(&self) -> Option<Value> {
        Some(Value::Bool(self.on))
    }
    fn restore(&mut self, st: &Value) {
        if let Ok(b) = item::<bool>("state", st.clone()) {
            self.on = b;
        }
    }
}

struct Delay {
    us: u64,
    queue: VecDeque<(u64, Msg)>,
    live: Live,
}

impl Node for Delay {
    fn live_params(&self) -> Option<(u64, &BTreeMap<String, Value>)> {
        self.live.get()
    }

    fn input(&mut self, p: &str, m: Msg, _io: &Io, _out: &mut Out) {
        if p == "in.ms" {
            // a sample already waiting keeps its time
            if let Some(x) = param_sample(&m, |x| x >= 0.0) {
                self.us = (x * 1000.0) as u64;
                self.live.set("ms", x);
            }
            return;
        }
        self.queue.push_back((now_us() + self.us, m));
        while self.queue.len() > 10_000 {
            self.queue.pop_front();
        }
    }
    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_micros(self.us.clamp(1_000, 100_000)))
    }
    fn tick(&mut self, now: u64, out: &mut Out) {
        while self.queue.front().is_some_and(|(due, _)| *due <= now) {
            if let Some((_, m)) = self.queue.pop_front() {
                out.emit("out", m);
            }
        }
    }
}

struct Filter {
    engine: rhai::Engine,
    ast: rhai::AST,
    /// The script's variables: `v`, `q`, `t`.
    vars: script::Vars,
}

/// A `filter` script compiled over its variables `v`, `q`, `t`, and those variables in
/// that order.
fn filter_script(
    engine: &rhai::Engine,
    expr: &str,
) -> Result<(rhai::AST, script::Vars), script::CompileError> {
    let names = ["v", "q", "t"];
    let ast = script::compile(engine, expr, &names)?;
    Ok((ast, script::Vars::new(&names)))
}

impl Node for Filter {
    fn input(&mut self, _p: &str, m: Msg, _io: &Io, out: &mut Out) {
        let values = [
            script::to_dynamic(&m.v),
            rhai::Dynamic::from_int(i64::from(m.q.code())),
            rhai::Dynamic::from_int(m.t as i64),
        ];
        for (i, v) in values.into_iter().enumerate() {
            if let Some(var) = self.vars.var(i) {
                *var = v;
            }
        }
        // a filter keeps nothing from one sample to the next
        self.vars.clear_state();
        if let Ok(r) = script::eval(&self.engine, &self.ast, &mut self.vars) {
            if r.as_bool().unwrap_or(false) {
                out.emit("out", m);
            }
        }
    }
}

// ---------- sinks ----------

struct Publish {
    path: String,
    /// One writer task, in order: a task per sample could write an older value last.
    tx: Option<tokio::sync::mpsc::Sender<Msg>>,
}

/// Samples a `publish` node holds while its writer is busy; more are dropped (the newest is
/// what matters, and the next sample brings it).
const PUBLISH_QUEUE: usize = 256;

impl Node for Publish {
    fn start(&mut self, io: &Io) {
        let (tx, mut rx) = tokio::sync::mpsc::channel::<Msg>(PUBLISH_QUEUE);
        let (ctx, path) = (io.ctx.clone(), self.path.clone());
        tokio::spawn(async move {
            while let Some(m) = rx.recv().await {
                let _ = ctx.update(&path, m.v, m.q, m.t).await;
            }
        });
        self.tx = Some(tx);
    }

    fn input(&mut self, _p: &str, m: Msg, _io: &Io, _out: &mut Out) {
        if let Some(tx) = &self.tx {
            if tx.try_send(m).is_err() {
                debug!(path = %self.path, "publish: writer busy, sample dropped");
            }
        }
    }
}

// ---------- preview ----------

/// How nodes are built: for a deployed flow, or for a preview of a draft (ADR 0038 §5).
#[derive(Clone)]
pub enum Mode {
    /// A deployed flow: sinks write.
    Live,
    /// A preview: `set`, `invoke` and `publish` become capture nodes, which hold no client
    /// and no writer and only report what they would do to the probe.
    Preview(Sandbox),
}

/// What a preview's capture nodes need: where they report, and the keys they name.
#[derive(Clone)]
pub struct Sandbox {
    pub probe: Arc<crate::watch::Probe>,
    pub site: String,
    /// The draft's id: a `publish` node reports the key it would write once deployed.
    pub flow: String,
}

impl Sandbox {
    pub(crate) fn full_key(&self, k: &str) -> String {
        if k.starts_with("wy/") {
            k.to_owned()
        } else {
            format!("wy/{}/{}", self.site, k.trim_start_matches('/'))
        }
    }
}

/// What a sink would do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SinkOp {
    Set,
    Invoke,
    Publish,
}

impl SinkOp {
    pub fn name(self) -> &'static str {
        match self {
            SinkOp::Set => "set",
            SinkOp::Invoke => "invoke",
            SinkOp::Publish => "publish",
        }
    }
}

/// A `publish` in a preview: what it would publish goes to the probe only. It has no `ctx`
/// and never reads `io`: it cannot write by construction. (`set` and `invoke` in a preview are
/// [`crate::commands`] nodes without a client.)
struct Capture {
    node: String,
    key: String,
    probe: Arc<crate::watch::Probe>,
}

impl Node for Capture {
    fn input(&mut self, port: &str, m: Msg, _io: &Io, _out: &mut Out) {
        if port.starts_with("__") {
            return;
        }
        self.probe
            .sink(&self.node, SinkOp::Publish, &self.key, m.v.into_value());
    }
}

/// The capture node of a `publish` in a preview; `None` for every other type.
fn capture(
    ty: &str,
    id: &str,
    cfg: &Map,
    sb: &Sandbox,
) -> Result<Option<Box<dyn Node>>, ConfigError> {
    if ty != "publish" {
        return Ok(None);
    }
    Ok(Some(Box::new(Capture {
        node: id.to_owned(),
        key: format!(
            "wy/{}/dataflows/{}/nodes/{}",
            sb.site,
            sb.flow,
            PublishCfg::of(cfg)?.node
        ),
        probe: sb.probe.clone(),
    })))
}

/// Build a node of a deployed flow (config already checked by [`ports`]).
pub fn build(ty: &str, flow: &str, id: &str, cfg: &Map) -> Result<Box<dyn Node>, ConfigError> {
    build_with(ty, flow, id, cfg, None, &Mode::Live)
}

/// [`build`] with the artifact store that `wasm` nodes load from, for a deployed flow or a
/// preview ([`Mode`]).
pub fn build_with(
    ty: &str,
    flow: &str,
    id: &str,
    cfg: &Map,
    artifacts: Option<&Artifacts>,
    mode: &Mode,
) -> Result<Box<dyn Node>, ConfigError> {
    if let Mode::Preview(sb) = mode {
        if let Some(c) = capture(ty, id, cfg, sb)? {
            return Ok(c);
        }
    }
    if let Some(b) = crate::blocks::build(ty, flow, id, cfg) {
        return b;
    }
    let num = |k: &str, d: f64| f(cfg, k).map(|x| x.unwrap_or(d));
    Ok(match ty {
        "subscribe" | "liveliness" => Box::new(crate::sources::Source::new(ty, cfg)),
        "timer" => Box::new(Timer {
            period: Duration::from_secs_f64(num("period_ms", 1000.0)? / 1000.0),
            n: 0,
            live: Live::new("timer", cfg),
        }),
        "const" => Box::new(Const(const_value(cfg).unwrap_or(Value::Null))),
        "expression" => {
            let inputs = names(cfg)?;
            let engine = script::engine();
            let refs: Vec<&str> = inputs.iter().map(String::as_str).collect();
            let ast = script::compile(&engine, &req_s(cfg, "expr")?, &refs)?;
            let vars = script::Vars::new(&refs);
            Box::new(Expression {
                engine,
                ast,
                inputs,
                last: BTreeMap::new(),
                fresh: BTreeMap::new(),
                all: pick_of(cfg, "trigger", Trigger::Any)? == Trigger::All,
                quality: pick_of(cfg, "quality", QualityMode::Worst)?,
                vars,
                errors: 0,
            })
        }
        "scale" => Box::new(Scale {
            k: num("k", 1.0)?,
            b: num("b", 0.0)?,
            range: Scale::range_from(cfg),
            params: crate::catalog::effective_params("scale", cfg),
            rev: 0,
        }),
        "deadband" => Box::new(Deadband {
            abs: f(cfg, "abs")?,
            pct: f(cfg, "pct")?,
            last: None,
            live: Live::new("deadband", cfg),
        }),
        "window" => Box::new(Window {
            tumbling: pick_of(cfg, "kind", WindowKind::Tumbling)? == WindowKind::Tumbling,
            size_us: (num("size_s", 60.0)? * 1e6) as u64,
            func: pick_of(cfg, "fn", WindowFn::Avg)?,
            max: max_samples(cfg)? as usize,
            buf: VecDeque::new(),
            start: None,
            live: Live::new("window", cfg),
        }),
        "alarm" => Box::new(Alarm {
            high: f(cfg, "high")?,
            low: f(cfg, "low")?,
            hyst: num("hysteresis", 0.0)?,
            delay_us: (num("delay_s", 0.0)? * 1e6) as u64,
            ret_us: (num("return_delay_s", 0.0)? * 1e6) as u64,
            on_bad: pick_of(cfg, "on_bad", OnBad::Hold)?,
            active: false,
            pending: None,
            live: Live::new("alarm", cfg),
        }),
        "latch" => Box::new(Latch {
            auto: pick_of(cfg, "reset", Reset::Manual)? == Reset::Auto,
            on: false,
        }),
        "delay" => Box::new(Delay {
            us: (num("ms", 0.0)? * 1000.0) as u64,
            queue: VecDeque::new(),
            live: Live::new("delay", cfg),
        }),
        "filter" => {
            let engine = script::engine();
            let (ast, vars) = filter_script(&engine, &req_s(cfg, "expr")?)?;
            Box::new(Filter { engine, ast, vars })
        }
        "publish" => Box::new(Publish {
            path: format!("{flow}/nodes/{}", PublishCfg::of(cfg)?.node),
            tx: None,
        }),
        "invoke" | "set" => crate::commands::build(ty, id, cfg, mode)?,
        "load_value" | "list_children" | "load_history" | "get_node" => {
            crate::readers::build(ty, cfg)?
        }
        "step" | "step_report" | "run" => crate::progress::build(ty, id, cfg)?,
        crate::repeat::TYPE => crate::repeat::build(id, cfg)?,
        crate::repeat::map::TYPE => crate::repeat::map::build(cfg)?,
        "wasm" => {
            let store = artifacts.ok_or(ConfigError::NoArtifactStore)?;
            Box::new(Wasm::new(WasmCfg::parse(cfg)?, store)?)
        }
        other => {
            return Err(ConfigError::UnknownNodeType {
                id: id.to_owned(),
                ty: other.to_owned(),
            })
        }
    })
}

// ---------- wasm ----------

/// `wasm` node config: `artifact` (hex SHA-256 in the artifact store),
/// `inputs`/`outputs` (port names, default `["in"]`/`["out"]`), `config`
/// (any value, given to the guest's `init` as CBOR), `fuel` (per call),
/// `memory_mb`.
#[derive(Clone)]
pub struct WasmCfg {
    pub artifact: String,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub config: Value,
    pub limits: wyrm_wasm_host::Limits,
}

/// The port names of `k` (`v`): 1..=16 unique names `[A-Za-z0-9_]+`, not `__…`; `default`
/// alone when absent.
fn port_names(v: Option<Value>, k: &str, default: &str) -> Result<Vec<String>, ConfigError> {
    let ok = |n: &str| {
        !n.is_empty()
            && !n.starts_with("__")
            && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    let Some(v) = v else {
        return Ok(vec![default.to_owned()]);
    };
    let count = match &v {
        Value::Array(a) => a.len(),
        _ => 0,
    };
    if count == 0 || count > 16 {
        return Err(ConfigError::PortCount(k.to_owned()));
    }
    let all = item::<Vec<String>>(k, v)
        .map_err(|e| ConfigError::typed(e, ConfigError::PortNames(k.to_owned())))?;
    let mut out: Vec<String> = Vec::with_capacity(all.len());
    for n in all {
        if !ok(&n) || out.contains(&n) {
            return Err(ConfigError::PortNames(k.to_owned()));
        }
        out.push(n);
    }
    Ok(out)
}

fn uint_in(v: Option<Value>, k: &str, lo: u64, hi: u64, default: u64) -> Result<u64, ConfigError> {
    match v {
        None => Ok(default),
        Some(v) => item::<u64>(k, v)
            .ok()
            .filter(|u| (lo..=hi).contains(u))
            .ok_or_else(|| ConfigError::Integer {
                field: k.to_owned(),
                lo,
                hi,
            }),
    }
}

impl WasmCfg {
    pub fn parse(cfg: &Map) -> Result<Self, ConfigError> {
        use wyrm_wasm_host::Limits;
        only(
            cfg,
            &[
                "artifact",
                "inputs",
                "outputs",
                "config",
                "fuel",
                "memory_mb",
            ],
        )?;
        let mut r = Record::of(cfg.clone());
        let artifact = match r.present("artifact") {
            None => return Err(ConfigError::required("artifact")),
            Some(v) => item::<String>("artifact", v)?,
        };
        if !wyrm_core::hex::is_lower_hex(&artifact, 32) {
            return Err(ConfigError::ArtifactName);
        }
        let d = Limits::default();
        let fuel = uint_in(r.present("fuel"), "fuel", 1_000, Limits::MAX.fuel, d.fuel)?;
        let mb = uint_in(
            r.present("memory_mb"),
            "memory_mb",
            1,
            (Limits::MAX.memory_bytes >> 20) as u64,
            (d.memory_bytes >> 20) as u64,
        )?;
        Ok(Self {
            artifact,
            inputs: port_names(r.present("inputs"), "inputs", "in")?,
            outputs: port_names(r.present("outputs"), "outputs", "out")?,
            config: r.present("config").unwrap_or(Value::Null),
            limits: Limits {
                fuel,
                memory_bytes: (mb as usize) << 20,
                ..d
            },
        })
    }

    /// Load the artifact, instantiate and run the guest's `init` (deploy
    /// check).
    pub fn check(&self, artifacts: &Artifacts) -> Result<(), ConfigError> {
        Wasm::new(self.clone(), artifacts).map(|_| ())
    }
}

/// Most samples one `process` call may emit.
const WASM_MAX_EMITS: u64 = 256;

struct Wasm {
    node: wyrm_wasm_host::FlowNode,
    outputs: Vec<String>,
    state: Vec<u8>,
    errors: u64,
}

impl Wasm {
    fn new(cfg: WasmCfg, artifacts: &Artifacts) -> Result<Self, ConfigError> {
        let art = artifacts.get(&cfg.artifact)?;
        let config = wyrm_core::codec::to_vec(&cfg.config).map_err(ConfigError::WasmConfig)?;
        let mut node =
            wyrm_wasm_host::FlowNode::new(wyrm_wasm_host::Slot::new(art), config, cfg.limits);
        node.start().map_err(ConfigError::WasmStart)?;
        Ok(Self {
            node,
            outputs: cfg.outputs,
            state: Vec::new(),
            errors: 0,
        })
    }
}

/// Why the emits of a guest's call were not taken.
#[derive(Debug, thiserror::Error)]
enum EmitsError {
    #[error("emits: indefinite array")]
    Indefinite,
    #[error("emits: more than {}", WASM_MAX_EMITS)]
    Many,
    #[error("emits: expected [port, sample]")]
    NotPair,
    #[error("emits: trailing bytes")]
    Trailing,
    #[error(transparent)]
    Decode(#[from] minicbor::decode::Error),
}

/// Why a call of a `wasm` node gave no samples.
#[derive(Debug, thiserror::Error)]
enum WasmCallError {
    #[error(transparent)]
    Host(#[from] wyrm_wasm_host::Error),
    #[error(transparent)]
    Emits(#[from] EmitsError),
}

/// `[[port, sample], …]` from the guest.
fn decode_emits(b: &[u8]) -> Result<Vec<(String, wyrm_core::Sample)>, EmitsError> {
    let mut d = minicbor::Decoder::new(b);
    let n = d.array()?.ok_or(EmitsError::Indefinite)?;
    if n > WASM_MAX_EMITS {
        return Err(EmitsError::Many);
    }
    let mut out = Vec::new();
    for _ in 0..n {
        if d.array()? != Some(2) {
            return Err(EmitsError::NotPair);
        }
        let port = d.str()?.to_owned();
        let s: wyrm_core::Sample = d.decode()?;
        out.push((port, s));
    }
    if d.position() != b.len() {
        return Err(EmitsError::Trailing);
    }
    Ok(out)
}

impl Node for Wasm {
    fn input(&mut self, port: &str, m: Msg, _io: &Io, out: &mut Out) {
        if port.starts_with("__") {
            return;
        }
        let sample = wyrm_core::Sample {
            v: m.v.into_value(),
            q: m.q,
            t: m.t,
        };
        let Ok(bytes) = wyrm_core::codec::to_vec(&sample) else {
            self.errors += 1;
            return;
        };
        let r = self
            .node
            .process(port, &bytes, &self.state)
            .map_err(WasmCallError::Host)
            .and_then(|(emits, state)| Ok((decode_emits(&emits)?, state)));
        match r {
            Ok((emits, state)) => {
                self.state = state;
                for (p, s) in emits {
                    if self.outputs.contains(&p) {
                        out.emit(p, Msg::new(s.v, s.q, s.t));
                    } else {
                        self.errors += 1;
                        debug!("wasm: emit on undeclared port {p}");
                    }
                }
            }
            Err(e) => {
                // Like `expression`: no sample, no panic, the flow keeps running.
                self.errors += 1;
                debug!(errors = self.errors, "wasm node error: {e}");
            }
        }
    }

    fn state(&self) -> Option<Value> {
        (!self.state.is_empty()).then(|| Value::Bytes(self.state.clone()))
    }

    fn restore(&mut self, state: &Value) {
        if let Ok(b) = item::<Vec<u8>>("state", state.clone()) {
            self.state = b;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a `wasm` node's log says of the emits it does not take (audit T7: the texts these
    /// errors had as a `String`).
    #[test]
    fn refused_emits_keep_their_texts() {
        let said = |b: &[u8]| match decode_emits(b) {
            Ok(_) => panic!("{b:02x?}: taken"),
            Err(e) => e.to_string(),
        };
        // an array with no length
        assert_eq!(said(&[0x9f, 0xff]), "emits: indefinite array");
        // 257 items
        assert_eq!(said(&[0x99, 0x01, 0x01]), "emits: more than 256");
        // an item that is no pair
        assert_eq!(
            said(&[0x81, 0x01]),
            "unexpected type u8 at position 1: expected array"
        );
        assert_eq!(said(&[0x81, 0x81, 0x01]), "emits: expected [port, sample]");
        // a port that is no text, a sample that is none
        assert_eq!(
            said(&[0x81, 0x82, 0x01, 0x01]),
            "unexpected type u8 at position 2: expected text (definite length)"
        );
        assert_eq!(
            said(&[0x81, 0x82, 0x61, 0x61, 0x01]),
            "unexpected type u8 at position 4: expected map"
        );
        // no array at all, and nothing
        assert_eq!(
            said(&[0x01]),
            "unexpected type u8 at position 0: expected array"
        );
        assert_eq!(said(&[]), "end of input bytes");
        // bytes after the array
        assert_eq!(said(&[0x80, 0x00]), "emits: trailing bytes");
    }
}
