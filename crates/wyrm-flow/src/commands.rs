//! The command blocks `invoke` (the action block) and `set` (ADR 0040 §2, spec 06 0.2.23).
//!
//! What runs a command:
//! - a sample on `in`, as before (`invoke`: every sample that passes `on`; `set`: a value that
//!   passes `on`/`deadband`, while `auto_run` is true);
//! - `trigger`: an event, or a value that differs from the last one on that port;
//! - `auto_run` of `invoke`: a sample on `arg.<name>` that changes the argument;
//! - `interval_ms`: every period, the first time one full period after the node started;
//! - the engine's action `dataflows/<id>/~act/trigger {node}` (internal port `__trigger`).
//!
//! A deploy, a hot swap or a restart never runs a command through `trigger`, `auto_run` or
//! `interval_ms`: a sample that was born at the start ([`Msg::start`]) only gives the field
//! its value. On `in` a sample born at the start still runs the command (a variable wired to
//! `in` writes at deploy, ADR 0038 §6), unless it is made of typed constants
//! ([`Msg::constant`], spec 06 0.2.30): what a pure block with no wired input calculates at
//! the start gives `in` its value and runs nothing. `enabled: false` runs nothing.
//!
//! One block, its behaviour set by its fields (owner decision 2026-11-09): there is no block
//! type per behaviour. `run_on_start: true` is the one sanctioned exception to the rule above,
//! chosen per block: the block runs exactly once, [`START_SETTLE`] after the flow started (a
//! deploy, a hot swap, a reload, a restart), so the start values of its arguments and of `in`
//! are in. The default is false.
//!
//! Outputs: `sent` (an event when the request leaves), `ok` (an event on success), `error`
//! (an event with `code` and `message`), `running`, `last_run`; `invoke` also `result` and the
//! older `out`. In a preview ([`Mode::Preview`]) the node holds no client: it reports what it
//! would send to the probe, fires `sent` and `last_run`, and never `ok`, `error` or `result`.

use crate::def::Map;
use crate::family::{Build, Family, NodeFamily, ReadFields, Runs};
use crate::modes::{InvokeOn, SetOn};
use crate::nodes::{
    b, f, only, pick_of, req_s, truthy, ConfigError, Io, Mode, Msg, Node, Out, Payload, PortType,
    Ports, SinkOp,
};
use crate::trigger::{Fires, Reply};
use crate::watch::Probe;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use tracing::debug;
use wyrm_core::decode::{item, Record};
use wyrm_core::status::StatusCode;
use wyrm_core::{Quality, Status, Value};
use wyrm_link_sdk::now_us;

wyrm_core::name_enum! {
    /// The command blocks.
    pub(crate) enum Kind as "command block" without codec {
        Invoke => "invoke",
        Set => "set",
    }
}

pub(crate) const FAMILY: Family = Family::new::<Kind>();

impl NodeFamily for Kind {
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
        build(self, b.id, b.cfg, b.mode)
    }
    fn fires(self) -> Fires {
        Fires::on(&["trigger"], Reply::NAMES)
    }
    fn reads(self) -> ReadFields {
        &[]
    }
    fn runs(self) -> Option<Runs> {
        Some(Runs::Command)
    }
}

impl Kind {
    /// The key a command of this block acts on, as written (`<path>/~act/<action>`,
    /// `<path>/~set`); `None` when the config does not name it.
    pub(crate) fn target(self, cfg: &Map) -> Option<String> {
        let mut r = Record::of(cfg.clone());
        let mut text = |k: &str| item::<String>("", r.present(k)?).ok();
        let path = text("path")?;
        let path = path.trim_end_matches('/');
        Some(match self {
            Kind::Invoke => format!("{path}/~act/{}", text("action")?),
            Kind::Set => format!("{path}/~set"),
        })
    }
}

wyrm_core::name_enum! {
    /// The parameters of `invoke`.
    enum InvokeParam as "invoke parameter" without codec {
        Path => "path",
        Action => "action",
        Args => "args",
        On => "on",
        AllowBad => "allow_bad",
        IntervalMs => "interval_ms",
        AutoRun => "auto_run",
        Enabled => "enabled",
        RunOnStart => "run_on_start",
        Step => "step",
    }
}

wyrm_core::name_enum! {
    /// The parameters of `set`.
    enum SetParam as "set parameter" without codec {
        Path => "path",
        On => "on",
        Deadband => "deadband",
        AllowBad => "allow_bad",
        IntervalMs => "interval_ms",
        AutoRun => "auto_run",
        Enabled => "enabled",
        RunOnStart => "run_on_start",
        Step => "step",
    }
}

/// The shortest `interval_ms` above 0.
pub const MIN_INTERVAL_MS: f64 = 100.0;
/// The longest `interval_ms`: one day.
pub const MAX_INTERVAL_MS: f64 = 86_400_000.0;
/// With `run_on_start`: how long after its start a block makes its one run, so the start
/// values of bound fields have arrived.
pub const START_SETTLE: Duration = Duration::from_millis(250);
/// Arguments of one `invoke` at most.
pub const MAX_ARGS: usize = 64;
/// Calls an `invoke` node holds while its caller is busy; more are refused with `busy`.
const COMMAND_QUEUE: usize = 256;

fn interval_ok(x: f64) -> bool {
    x == 0.0 || (MIN_INTERVAL_MS..=MAX_INTERVAL_MS).contains(&x)
}

/// The argument names of an `invoke`: the keys of `args`.
fn arg_names(cfg: &Map) -> Result<Vec<String>, ConfigError> {
    let m = args_of(cfg)?;
    if m.len() > MAX_ARGS {
        return Err(ConfigError::ManyArgs);
    }
    for k in m.keys() {
        if k.is_empty() || k.len() > 128 || k.starts_with("__") {
            return Err(ConfigError::ArgName(k.clone()));
        }
    }
    Ok(m.into_keys().collect())
}

/// `args` of an `invoke`: a map of argument → value, empty when absent.
fn args_of(cfg: &Map) -> Result<Map, ConfigError> {
    match Record::of(cfg.clone()).present("args") {
        None => Ok(Map::new()),
        Some(v) => {
            item::<Map>("args", v).map_err(|e| ConfigError::typed(e, ConfigError::ArgsNotMap))
        }
    }
}

/// The constant argument `name` of an `invoke` when its config gives a map there; `None` for
/// any other value (`"$in"`, a null to fill from the port) or none.
pub(crate) fn arg_map(cfg: &Map, name: &str) -> Option<Map> {
    let v = Record::of(args_of(cfg).ok()?).present(name)?;
    item::<Map>(name, v).ok()
}

/// Whether the block deploys a flow on a site by its full key (`wy/<site>/dataflows`, action
/// `deploy`): the flow it carries (`args.def`) is then a constant of the block (ADR 0075,
/// amendment 2026-12-23). It has no port `arg.def`, so no edge, block input, instance value or
/// repeat column binds it, and a sample that reaches that name changes nothing: what is
/// deployed is what the deploy of this flow checked.
pub(crate) fn places(cfg: &Map) -> bool {
    let mut r = Record::of(cfg.clone());
    let text = |v: Option<Value>| v.and_then(|v| item::<String>("", v).ok());
    let (Some(path), Some(action)) = (text(r.present("path")), text(r.present("action"))) else {
        return false;
    };
    let mut parts = path.trim_matches('/').split('/');
    action == "deploy"
        && parts.next() == Some("wy")
        && parts.next().is_some()
        && parts.next() == Some("dataflows")
        && parts.next().is_none()
}

/// The ports of `invoke` and `set` that no config changes ([`crate::nodes::fixed_ports`]): the
/// arguments of an `invoke` (`arg.<name>`) come after them.
fn fixed(ty: Kind) -> Ports {
    use PortType::*;
    let inputs = [
        ("in", Any),
        ("trigger", Any),
        ("in.interval_ms", Number),
        ("in.auto_run", Bool),
        ("in.enabled", Bool),
    ];
    let answer = [("out", Any), ("result", Any)];
    let events = [("sent", Map), ("ok", Map), ("error", Map)];
    let state = [("running", Bool), ("last_run", Number)];
    let outputs: Vec<(&str, PortType)> = answer
        .iter()
        .filter(|_| ty == Kind::Invoke)
        .chain(&events)
        .chain(&state)
        .copied()
        .collect();
    Ports::new(&inputs, &outputs)
}

/// Ports and config check of `invoke` and `set`.
fn ports(ty: Kind, cfg: &Map) -> Result<Ports, ConfigError> {
    req_s(cfg, "path")?;
    b(cfg, "allow_bad", false)?;
    b(cfg, "auto_run", ty == Kind::Set)?;
    b(cfg, "enabled", true)?;
    b(cfg, "run_on_start", false)?;
    // ADR 0076: the step it reports into (checked to name a step at compiler step 7b)
    crate::nodes::s(cfg, "step")?;
    if !interval_ok(f(cfg, "interval_ms")?.unwrap_or(0.0)) {
        return Err(ConfigError::Interval);
    }
    let mut p = fixed(ty);
    if ty == Kind::Invoke {
        only(cfg, InvokeParam::NAMES)?;
        req_s(cfg, "action")?;
        pick_of(cfg, "on", InvokeOn::Any)?;
        let fixed_def = places(cfg);
        p.inputs.extend(
            arg_names(cfg)?
                .into_iter()
                .filter(|n| !(fixed_def && n == "def"))
                .map(|n| (format!("arg.{n}"), PortType::Any)),
        );
    } else {
        only(cfg, SetParam::NAMES)?;
        pick_of(cfg, "on", SetOn::Change)?;
        f(cfg, "deadband")?;
    }
    Ok(p)
}

/// Edge detection of `invoke.on`. The last sample is kept as it came: a table stays shared.
fn should_fire(on: InvokeOn, last: &mut Option<Payload>, v: &Payload) -> bool {
    let prev = last.replace(v.clone());
    match on {
        InvokeOn::Rising => truthy(v) && !prev.as_deref().is_some_and(truthy),
        InvokeOn::Falling => !truthy(v) && prev.as_deref().is_some_and(truthy),
        InvokeOn::Change => prev.as_ref() != Some(v),
        InvokeOn::Any => true,
    }
}

pub(crate) use crate::trigger::is_event;

enum What {
    Invoke {
        action: String,
        /// Each argument's value: its constant, then the last sample on `arg.<name>`.
        args: Map,
        on: InvokeOn,
        last_in: Option<Payload>,
        /// The last sample on `in`: what `"$in"` in `args` stands for (shared, as it came).
        input: Payload,
    },
    Set {
        change: bool,
        deadband: f64,
        /// The last value written (what `on: change` compares with).
        written: Option<Payload>,
        /// The last value on `in`: what a trigger or the interval writes (shared, as it came).
        value: Option<Payload>,
    },
}

/// What one run sends.
enum Job {
    Invoke(Map),
    Set(Value),
}

type Call = (u64, bool, Map);
type Write = Option<(u64, bool, Value)>;

enum Sink {
    /// A deployed flow: one writer task per node, in order.
    Live {
        calls: Option<tokio::sync::mpsc::Sender<Call>>,
        writes: Option<tokio::sync::watch::Sender<Write>>,
    },
    /// A preview: no client and no writer; the probe gets what the node would send.
    Capture {
        probe: Arc<Probe>,
        node: String,
        key: String,
    },
}

pub(crate) struct Command {
    what: What,
    path: String,
    interval_ms: f64,
    auto_run: bool,
    enabled: bool,
    allow_bad: bool,
    /// The block deploys a flow on a site ([`places`]): its `def` never changes.
    fixed_def: bool,
    /// The port `trigger` ([`crate::trigger`]).
    trigger: crate::trigger::Port,
    /// The number of the last run sent to the writer.
    seq: u64,
    running: bool,
    events: u64,
    params: BTreeMap<String, Value>,
    rev: u64,
    sink: Sink,
    /// For the interval's runs: a tick has no `Io` of its own.
    io: Option<Io>,
    /// `run_on_start`: the one run at the start is still to make.
    start_run: bool,
    /// The progress run of the sample being handled (ADR 0076, [`Msg::epoch`]): a run made
    /// for it carries it on to its `sent`, `ok` and `error`.
    cause: u64,
    /// The progress run of each run in flight, by its number (only those that carry one).
    epochs: BTreeMap<u64, u64>,
    /// The progress run of the answer being handled: its events carry it.
    answer_epoch: u64,
}

/// An `invoke` or `set` node (config checked by [`ports`]), for a deployed flow or a preview.
fn build(kind: Kind, id: &str, cfg: &Map, mode: &Mode) -> Result<Box<dyn Node>, ConfigError> {
    ports(kind, cfg)?;
    let what = if kind == Kind::Invoke {
        What::Invoke {
            action: req_s(cfg, "action")?.to_owned(),
            args: args_of(cfg)?,
            on: pick_of(cfg, "on", InvokeOn::Any)?,
            last_in: None,
            input: Payload::default(),
        }
    } else {
        What::Set {
            change: pick_of(cfg, "on", SetOn::Change)? == SetOn::Change,
            deadband: f(cfg, "deadband")?.unwrap_or(0.0),
            written: None,
            value: None,
        }
    };
    let sink = match mode {
        Mode::Live => Sink::Live {
            calls: None,
            writes: None,
        },
        Mode::Preview(sb) => Sink::Capture {
            probe: sb.probe.clone(),
            node: id.to_owned(),
            key: sb.full_key(
                &kind
                    .target(cfg)
                    .ok_or_else(|| ConfigError::required("path"))?,
            ),
        },
    };
    Ok(Box::new(Command {
        what,
        path: req_s(cfg, "path")?.to_owned(),
        interval_ms: f(cfg, "interval_ms")?.unwrap_or(0.0),
        auto_run: b(cfg, "auto_run", kind == Kind::Set)?,
        enabled: b(cfg, "enabled", true)?,
        allow_bad: b(cfg, "allow_bad", false)?,
        fixed_def: kind == Kind::Invoke && places(cfg),
        trigger: crate::trigger::Port::default(),
        seq: 0,
        running: false,
        events: 0,
        params: crate::catalog::effective_params(kind.name(), cfg),
        rev: 0,
        sink,
        io: None,
        start_run: b(cfg, "run_on_start", false)?,
        cause: 0,
        epochs: BTreeMap::new(),
        answer_epoch: 0,
    }))
}

impl Command {
    /// An event on `port`: always sent, as `{event, id}` plus `more`.
    fn event(&mut self, port: &'static str, more: &[(&str, Value)], start: bool, out: &mut Out) {
        self.events += 1;
        let mut m = BTreeMap::from([
            ("event".to_owned(), Value::Str(port.to_owned())),
            ("id".to_owned(), Value::UInt(self.events)),
        ]);
        m.extend(more.iter().map(|(k, v)| ((*k).to_owned(), v.clone())));
        let mut msg = Msg::new(Value::Map(m), Quality::Good, now_us());
        msg.start = start;
        msg.epoch = self.answer_epoch;
        out.emit(port, msg);
    }

    fn set_param(&mut self, name: &str, v: Value) {
        self.params.insert(name.to_owned(), v);
        self.rev += 1;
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

    /// What a run sends now; `None` when there is nothing to send (a `set` without a value).
    fn job(&mut self) -> Option<Job> {
        match &mut self.what {
            What::Invoke { args, input, .. } => Some(Job::Invoke(
                // `"$in"` stands for the last value on `in`
                args.iter()
                    .map(|(k, v)| {
                        let v = match v {
                            Value::Str(s) if s == "$in" => input.get().clone(),
                            v => v.clone(),
                        };
                        (k.clone(), v)
                    })
                    .collect(),
            )),
            What::Set { value, written, .. } => {
                let v = value.clone()?;
                let job = Job::Set(v.get().clone());
                *written = Some(v);
                Some(job)
            }
        }
    }

    /// Run the command once. `start`: the cause was born at the start (only a sample on `in`
    /// can be: the older behaviour); the answers carry the mark on.
    fn run(&mut self, start: bool, io: &Io, out: &mut Out) {
        if !self.enabled {
            return;
        }
        let Some(job) = self.job() else { return };
        let seq = self.seq + 1;
        if self.cause != 0 {
            self.epochs.insert(seq, self.cause);
        } else {
            self.epochs.remove(&seq);
        }
        match &mut self.sink {
            Sink::Capture { probe, node, key } => {
                let (op, value) = match job {
                    Job::Invoke(args) => (SinkOp::Invoke, Value::Map(args)),
                    Job::Set(v) => (SinkOp::Set, v),
                };
                probe.sink(node, op, key, value);
                self.seq = seq;
                self.event("sent", &[], start, out);
                out.emit(
                    "last_run",
                    Msg::new(Value::UInt(now_us()), Quality::Good, now_us()),
                );
            }
            Sink::Live { calls, writes } => match job {
                Job::Invoke(args) => {
                    let What::Invoke { action, .. } = &self.what else {
                        return;
                    };
                    // one caller task, in order: a task per call could run a later call first
                    let tx = calls.get_or_insert_with(|| {
                        let (tx, mut rx) = tokio::sync::mpsc::channel::<Call>(COMMAND_QUEUE);
                        let (io2, node, action) =
                            (io.clone(), io.full_key(&self.path), action.clone());
                        tokio::spawn(async move {
                            let target = format!("{node}/~act/{action}");
                            while let Some((seq, start, args)) = rx.recv().await {
                                if let Some(r) = guarded(&io2, &target) {
                                    (io2.inject)("__result", internal(seq, start, Some(r)));
                                    continue;
                                }
                                (io2.inject)("__sent", internal(seq, start, None));
                                let r = io2
                                    .client
                                    .invoke_one(&node, &action, Value::Map(args))
                                    .await
                                    .map(|v| v.unwrap_or(Value::Null));
                                (io2.inject)("__result", internal(seq, start, Some(r)));
                            }
                        });
                        tx
                    });
                    if tx.try_send((seq, start, args)).is_ok() {
                        self.seq = seq;
                        self.set_running(true, out);
                    } else {
                        debug!(path = %self.path, "invoke: calls queued to the limit, call refused");
                        self.failed(Status::Busy.into(), "calls queued to the limit", out);
                    }
                }
                Job::Set(v) => {
                    // one writer task writes the newest value, in order (a task per sample
                    // could write an older value last)
                    let tx = writes.get_or_insert_with(|| {
                        let (tx, mut rx) = tokio::sync::watch::channel::<Write>(None);
                        let (io2, node) = (io.clone(), io.full_key(&self.path));
                        tokio::spawn(async move {
                            let target = format!("{node}/~set");
                            while rx.changed().await.is_ok() {
                                let Some((seq, start, v)) = rx.borrow_and_update().clone() else {
                                    continue;
                                };
                                if let Some(r) = guarded(&io2, &target) {
                                    (io2.inject)("__result", internal(seq, start, Some(r)));
                                    continue;
                                }
                                (io2.inject)("__sent", internal(seq, start, None));
                                let r = io2.client.set(&node, v).await.map(|()| Value::Null);
                                if let Err(e) = &r {
                                    debug!("flow set {node}: {e}");
                                }
                                (io2.inject)("__result", internal(seq, start, Some(r)));
                            }
                        });
                        tx
                    });
                    tx.send_replace(Some((seq, start, v)));
                    self.seq = seq;
                    self.set_running(true, out);
                }
            },
        }
    }

    /// The `error` event, and for `invoke` the older `out` (the message, quality `bad`).
    fn failed(&mut self, code: StatusCode, message: &str, out: &mut Out) {
        self.event(
            "error",
            &[
                ("code", Value::UInt(u64::from(code.code()))),
                ("message", Value::Str(message.to_owned())),
            ],
            false,
            out,
        );
        if matches!(self.what, What::Invoke { .. }) {
            out.emit(
                "out",
                Msg::new(Value::Str(message.to_owned()), Quality::Bad, now_us()),
            );
        }
    }

    /// The progress run (ADR 0076) of the run `seq` of this block; 0: none.
    fn epoch_of(&self, seq: Option<u64>) -> u64 {
        seq.and_then(|s| self.epochs.get(&s).copied()).unwrap_or(0)
    }

    /// A sample on `trigger` by the one rule of the trigger ports ([`crate::trigger::fires`]):
    /// an event runs the command, and so does a value that differs from the last one there;
    /// `null`, a sample born at the start and a sample of quality `bad` run nothing; with
    /// `allow_bad` a bad sample runs the command as a good one does.
    fn triggered(&mut self, m: &Msg) -> bool {
        if self.allow_bad {
            self.trigger.take_any(m)
        } else {
            self.trigger.take(m)
        }
    }
}

/// The refusal of a command its flow's guard stops before it is sent ([`Io::guard`], ADR 0075
/// §5): its deployer no longer holds `config` on the target. `None` sends it.
fn guarded(io: &Io, target: &str) -> Option<Result<Value, wyrm_client::ClientError>> {
    let guard = io.guard.as_ref()?;
    (!guard(target)).then(|| {
        Err(wyrm_client::ClientError::new(
            Status::PermissionDenied,
            format!("{target}: the flow's deployer no longer holds config on it (ADR 0075)"),
        ))
    })
}

/// A message of the writer task to its node: `__sent` (`r` none) or `__result`.
fn internal(seq: u64, start: bool, r: Option<Result<Value, wyrm_client::ClientError>>) -> Msg {
    let mut m = BTreeMap::from([("seq".to_owned(), Value::UInt(seq))]);
    let q = match r {
        None => Quality::Good,
        Some(Ok(v)) => {
            m.insert("v".into(), v);
            Quality::Good
        }
        Some(Err(e)) => {
            m.insert("code".into(), Value::UInt(u64::from(e.status.code())));
            m.insert("message".into(), Value::Str(e.to_string()));
            Quality::Bad
        }
    };
    let mut msg = Msg::new(Value::Map(m), q, now_us());
    msg.start = start;
    msg
}

impl Node for Command {
    fn start(&mut self, io: &Io) {
        self.io = Some(io.clone());
    }

    fn input(&mut self, port: &str, m: Msg, io: &Io, out: &mut Out) {
        if self.io.is_none() {
            self.io = Some(io.clone());
        }
        // the progress run of a command is the one of what ran it (ADR 0076): a run notes the
        // sample's (an answer runs nothing), the events of its answers carry it
        self.cause = m.epoch;
        self.answer_epoch = 0;
        match port {
            "__sent" => {
                self.answer_epoch = self.epoch_of(crate::decode::seq_in(&m.v));
                self.event("sent", &[], m.start, out);
                out.emit("last_run", Msg::new(Value::UInt(m.t), Quality::Good, m.t));
            }
            "__result" => {
                let (t, start) = (m.t, m.start);
                let Some(a) = crate::decode::Answer::of(m.v.into_value(), m.q == Quality::Bad)
                else {
                    return;
                };
                let seq = a.seq;
                self.answer_epoch = self.epoch_of(seq);
                if let Some(f) = a.failure {
                    // a failure never reads as a success: no valid error code is
                    // `internal_error`; a user-defined code travels as it is
                    self.failed(f.code, &f.message, out);
                } else {
                    if matches!(self.what, What::Invoke { .. }) {
                        out.emit("result", Msg::new(a.v.clone(), Quality::Good, t));
                        out.emit("out", Msg::new(a.v, Quality::Good, t));
                    }
                    self.event("ok", &[], start, out);
                }
                // the writer is idle once the last run it was given has answered
                if seq == Some(self.seq) {
                    self.set_running(false, out);
                }
                if let Some(seq) = seq {
                    self.epochs.retain(|s, _| *s > seq);
                }
            }
            // the engine's `trigger` action: a person or a tool asked for a run
            "__trigger" => self.run(false, io, out),
            "trigger" => {
                if self.triggered(&m) {
                    self.run(false, io, out);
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
            "in" => {
                let bad = m.q == Quality::Bad && !self.allow_bad;
                let fire = match &mut self.what {
                    What::Invoke {
                        on, last_in, input, ..
                    } => {
                        // never act on bad data
                        !bad && {
                            *input = m.v.clone();
                            should_fire(*on, last_in, &m.v)
                        }
                    }
                    What::Set {
                        change,
                        deadband,
                        written,
                        value,
                    } => {
                        !bad && {
                            *value = Some(m.v.clone());
                            let within = *change
                                && match (written.as_deref().and_then(Value::as_f64), m.v.as_f64())
                                {
                                    (Some(a), Some(b)) => (a - b).abs() <= *deadband,
                                    _ => written.as_ref() == Some(&m.v),
                                };
                            self.auto_run && !within
                        }
                    }
                };
                // a value made of typed constants (spec 06 0.2.30) only gives `in` its value
                if fire && !m.constant {
                    self.run(m.start, io, out);
                }
            }
            p => {
                let Some(name) = p.strip_prefix("arg.") else {
                    return;
                };
                if self.fixed_def && name == "def" {
                    return;
                }
                let auto = self.auto_run;
                let What::Invoke { args, .. } = &mut self.what else {
                    return;
                };
                let Some(slot) = args.get_mut(name) else {
                    return;
                };
                let changed = m.v != *slot;
                *slot = m.v.get().clone();
                let live = Value::Map(args.clone());
                self.set_param("args", live);
                // a value born at the start gives the argument its value and runs nothing
                let bad = m.q == Quality::Bad && !self.allow_bad;
                if auto && changed && !m.start && !bad {
                    self.run(false, io, out);
                }
            }
        }
    }

    fn tick_every(&self) -> Option<Duration> {
        if self.start_run {
            return Some(START_SETTLE);
        }
        (self.enabled && self.interval_ms >= MIN_INTERVAL_MS)
            .then(|| Duration::from_secs_f64(self.interval_ms / 1000.0))
    }

    /// The interval's first run is one full period after the start, never at it.
    fn first_tick_now(&self) -> bool {
        false
    }

    fn tick(&mut self, _now: u64, out: &mut Out) {
        // a run of the clock belongs to no progress run (ADR 0076)
        self.cause = 0;
        self.answer_epoch = 0;
        // `run_on_start`: exactly one run, born at the start (its answers carry the mark, so
        // they run no other command through a trigger). A disabled block makes none.
        if std::mem::take(&mut self.start_run) {
            // a `set` that already wrote its start value (`auto_run`) does not write it twice
            let wrote = matches!(
                &self.what,
                What::Set {
                    written: Some(_),
                    ..
                }
            );
            if let Some(io) = self.io.clone().filter(|_| !wrote) {
                self.run(true, &io, out);
            }
            return;
        }
        // a period is skipped while the run before it has not answered
        if self.running {
            return;
        }
        if let Some(io) = self.io.clone() {
            self.run(false, &io, out);
        }
    }

    fn live_params(&self) -> Option<(u64, &BTreeMap<String, Value>)> {
        Some((self.rev, &self.params))
    }

    fn seeds(&self) -> Vec<(String, Value)> {
        match &self.what {
            What::Invoke { args, .. } => args
                .iter()
                .filter(|(_, v)| **v != Value::Null)
                .map(|(k, v)| (format!("arg.{k}"), v.clone()))
                .collect(),
            What::Set { .. } => Vec::new(),
        }
    }
}
