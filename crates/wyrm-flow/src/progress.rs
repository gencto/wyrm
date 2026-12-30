//! Progress steps (ADR 0076, spec 06 0.2.41): the blocks `step`, `step_report` and `run`, the
//! action block's `step` field, and the state the engine publishes as the value
//! `dataflows/<id>/progress/<pipeline>`.
//!
//! Steps do not run anything: the flow's own work (its command blocks) runs, and the blocks
//! report into a step by its id. The engine keeps one [`Progress`] per deployed flow (new at a
//! deploy, `start` and `reload`, kept across a restart after a node panic) and publishes each
//! pipeline's map at once on a change, at most once per [`MIN_GAP`]; the last state always goes
//! out. Only the last run of a pipeline is kept; each change of a step is also a log line
//! (`info`, target `wyrm_flow::progress`).
//!
//! Rules (ADR 0076 §State):
//! - A step's full name is its node's instance prefix and its `id` (`a1/` + `fetch`): two
//!   copies of one custom block are two steps. A reference (`step_report.step`, the `step`
//!   field of `invoke` and `set`) names the nearest step of that name, looked up from the
//!   reporter's own level outwards (`a1/b2/x`, then `a1/x`, then `x`): an inner step hides an
//!   outer one of the same name. A custom block's input that carries `step` reports into a step
//!   of the flow that uses it.
//! - A pipeline's run is open while its state is `running`. A report of a state applies only
//!   to an open run. Without a `run` block, a `running` report that carries no run starts a new
//!   run when none is open (or before the first one), and so does an action block's `error`
//!   (a command refused before it was sent has no `sent`). With a `run` block only its `start` opens
//!   a run, and a report while none is open is dropped. A message applies to the last run.
//! - A run starts with every step `pending` and a new flow-wide number ([`Msg::epoch`]); in a
//!   pipeline with a `run` block, a report that carries an older number than its run is
//!   dropped, one with none belongs to the open run. A pipeline without one reads no number.
//! - A run is `failed` when a step failed and none runs, `done` when every step is `done` or
//!   `cancelled` (a step the flow's logic cancelled counts as finished, not as a failure), and
//!   `running` otherwise: steps never reached stay `pending`.
//! - A sample born at the start reports nothing, unless it is an event (`{event, id}`: the
//!   events of a command block with `run_on_start`).

mod decode;

pub use decode::step_state;

use crate::def::{FlowDef, Map};
use crate::family::{Build, Family, NodeFamily, ReadFields, Runs};
use crate::nodes::{
    only, req_s, s, truthy, ConfigError, Inject, Io, Msg, Node, Out, PortType, Ports,
};
use crate::trigger::{Fires, RunEnd};
use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;
use tracing::{debug, info};
use wyrm_core::{Quality, Value};
use wyrm_link_sdk::now_us;

/// The pipeline of a `step` or a `run` that names none.
pub const DEFAULT_PIPELINE: &str = "main";
/// Characters of a step's message at most, in the published map and in the log.
pub const MAX_MESSAGE: usize = 256;
/// `step.total` at most.
pub const MAX_TOTAL: u64 = 1_000_000_000;
/// The least time between two publications of a flow's progress: at most 10 a second.
pub const MIN_GAP: Duration = Duration::from_millis(100);
/// The internal port on which a step or a run block is told its new state.
const TOLD: &str = "__progress";
/// The log target of every change of a step or a run.
const LOG: &str = "wyrm_flow::progress";

wyrm_core::name_enum! {
    /// The state of one step in its pipeline's last run.
    pub enum StepState as "step state" {
        /// Not reached in this run (or no run yet).
        Pending => "pending",
        Running => "running",
        Done => "done",
        Failed => "failed",
        /// The flow's logic decided not to do the step's work: finished, not failed.
        Cancelled => "cancelled",
    }
}

wyrm_core::name_enum! {
    /// The state of a pipeline's last run.
    pub enum RunState as "run state" {
        /// No run yet.
        Idle => "idle",
        Running => "running",
        Done => "done",
        Failed => "failed",
    }
}

wyrm_core::name_enum! {
    /// The inputs of `step` and `step_report`: four state events and the message.
    pub enum StepInput as "step input" {
        Running => "running",
        Done => "done",
        Failed => "failed",
        Cancelled => "cancelled",
        Message => "message",
    }
}

wyrm_core::name_enum! {
    /// The outputs of `step`.
    pub enum StepOutput as "step output" {
        /// The step's state, as a name.
        State => "state",
        /// An event `{event, id, state, run}` on every change of the state.
        Changed => "changed",
    }
}

wyrm_core::name_enum! {
    /// The outputs of `run`.
    pub enum RunOutput as "run output" {
        /// The run's state, as a name.
        State => "state",
        /// An event when the run ends `done`.
        Done => "done",
        /// An event when the run ends `failed`.
        Failed => "failed",
    }
}

wyrm_core::name_enum! {
    /// The parameters of `step`.
    pub enum StepParam as "step parameter" {
        Id => "id",
        Title => "title",
        Stage => "stage",
        Total => "total",
        Pipeline => "pipeline",
    }
}

wyrm_core::name_enum! {
    /// The node types of this module.
    pub enum Block as "progress block" {
        Step => "step",
        StepReport => "step_report",
        Run => "run",
    }
}

pub(crate) const FAMILY: Family = Family::new::<Block>();

impl NodeFamily for Block {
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
        build(self, b.id, b.cfg)
    }
    fn fires(self) -> Fires {
        const STEP: Fires = Fires::on(&[], &[StepOutput::Changed.name()]);
        match self {
            // the state inputs of a step are no trigger ports: they have a rule of their own
            // (the function `fires` below)
            Block::Step => STEP,
            Block::StepReport => Fires::NONE,
            Block::Run => Fires::waits(&["start"], RunEnd::NAMES),
        }
    }
    fn reads(self) -> ReadFields {
        &[]
    }
    /// `run` starts by its port alone (`~act/trigger {node, port: "start"}`).
    fn runs(self) -> Option<Runs> {
        None
    }
}

wyrm_core::name_enum! {
    /// The node types that report into a step named by their `step` field.
    pub enum Reporter as "step reporter" {
        StepReport => "step_report",
        Invoke => "invoke",
        Set => "set",
    }
}

wyrm_core::name_enum! {
    /// The events of a command block that its `step` field reports.
    pub enum CommandEvent as "command event" {
        Sent => "sent",
        Ok => "ok",
        Error => "error",
    }
}

impl StepInput {
    /// The state the input sets; `None` for `message`.
    pub fn state(self) -> Option<StepState> {
        match self {
            StepInput::Running => Some(StepState::Running),
            StepInput::Done => Some(StepState::Done),
            StepInput::Failed => Some(StepState::Failed),
            StepInput::Cancelled => Some(StepState::Cancelled),
            StepInput::Message => None,
        }
    }
}

impl CommandEvent {
    /// `sent → running`, `ok → done`, `error → failed`.
    pub fn state(self) -> StepState {
        match self {
            CommandEvent::Sent => StepState::Running,
            CommandEvent::Ok => StepState::Done,
            CommandEvent::Error => StepState::Failed,
        }
    }
}

/// Why a definition's steps are refused (compiler step 7c).
#[derive(Debug, thiserror::Error)]
pub enum StepError {
    #[error("nodes.{node}.id: {id:?} is no step name ([A-Za-z0-9_]+)")]
    Id { node: String, id: String },
    #[error("nodes.{node}.pipeline: {name:?} is no pipeline name ([A-Za-z0-9_]+)")]
    Pipeline { node: String, name: String },
    #[error(
        "nodes.{node}.id: step {id} is the step of {other} too (a step id is unique in the flow)"
    )]
    Twice {
        node: String,
        id: String,
        other: String,
    },
    #[error("nodes.{node}.step: no step {step} in this flow")]
    NoStep { node: String, step: String },
    /// A reference from outside a repeated block to a step inside it: each row has its own
    /// copy of that step, so the reference names none (ADR 0076 §1).
    #[error(
        "nodes.{node}.step: {step} is a step of every row of {repeat}; only a node inside \
         that repeated block reports into it"
    )]
    IntoRepeat {
        node: String,
        step: String,
        repeat: String,
    },
    #[error("nodes.{node}: pipeline {pipeline} has the run block {other} too (one per pipeline)")]
    RunTwice {
        node: String,
        pipeline: String,
        other: String,
    },
}

/// A step name or a pipeline name: `[A-Za-z0-9_]+`.
fn name_ok(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The full name of the step `id` of node `node`: the node's instance prefix and the id.
pub fn full_name(node: &str, id: &str) -> String {
    match node.rsplit_once('/') {
        Some((prefix, _)) => format!("{prefix}/{id}"),
        None => id.to_owned(),
    }
}

/// The step a reference of node `node` names: the nearest one, from the node's own level
/// outwards; `None` when no level has it.
pub fn resolve_in(has: impl Fn(&str) -> bool, node: &str, step: &str) -> Option<String> {
    let mut level = node.rsplit_once('/').map(|(p, _)| p);
    loop {
        let full = match level {
            Some(p) => format!("{p}/{step}"),
            None => step.to_owned(),
        };
        if has(&full) {
            return Some(full);
        }
        level = level?.rsplit_once('/').map(|(p, _)| p);
    }
}

/// Compiler step 7c (ADR 0076): step ids are names and unique, every reference names a step,
/// pipeline names are names, and a pipeline has one `run` block at most.
pub fn check(def: &FlowDef) -> Result<(), StepError> {
    let mut steps: BTreeMap<String, &str> = BTreeMap::new();
    let mut runs: BTreeMap<&str, &str> = BTreeMap::new();
    for (node, n) in &def.nodes {
        let block = Block::from_name(&n.ty);
        if matches!(block, Some(Block::Step | Block::Run)) {
            let p = decode::pipeline(&n.cfg);
            if !name_ok(p) {
                return Err(StepError::Pipeline {
                    node: node.clone(),
                    name: p.to_owned(),
                });
            }
        }
        match block {
            Some(Block::Step) => {
                let id = decode::step_id(&n.cfg).unwrap_or_default();
                if !name_ok(id) {
                    return Err(StepError::Id {
                        node: node.clone(),
                        id: id.to_owned(),
                    });
                }
                let full = full_name(node, id);
                if let Some(other) = steps.insert(full.clone(), node) {
                    return Err(StepError::Twice {
                        node: node.clone(),
                        id: full,
                        other: other.to_owned(),
                    });
                }
            }
            Some(Block::Run) => {
                if let Some(other) = runs.insert(decode::pipeline(&n.cfg), node) {
                    return Err(StepError::RunTwice {
                        node: node.clone(),
                        pipeline: decode::pipeline(&n.cfg).to_owned(),
                        other: other.to_owned(),
                    });
                }
            }
            _ => {}
        }
    }
    for (node, n) in &def.nodes {
        if Reporter::from_name(&n.ty).is_none() {
            continue;
        }
        let Some(step) = decode::step_ref(&n.cfg) else {
            continue;
        };
        let Some(full) = resolve_in(|f| steps.contains_key(f), node, step) else {
            return Err(StepError::NoStep {
                node: node.clone(),
                step: step.to_owned(),
            });
        };
        if let Some(r) = def.repeat_of(&full) {
            if def.repeat_of(node) != Some(r) {
                return Err(StepError::IntoRepeat {
                    node: node.clone(),
                    step: full,
                    repeat: r.to_owned(),
                });
            }
        }
    }
    Ok(())
}

/// The suffix of the second node a `step` or `run` block is in the cycle check: what its
/// progress tells it (`~` is in no node id).
const TOLD_HALF: &str = "~told";
/// The suffix of the second node a `repeat` is in the cycle check: what its instances send
/// back (its outputs).
const OUT_HALF: &str = "~out";

/// A node of the cycle check as the error shows it: a block's half under its own id.
pub fn shown(node: &str) -> &str {
    let node = crate::edits::shown(node);
    node.strip_suffix(TOLD_HALF)
        .or_else(|| node.strip_suffix(OUT_HALF))
        .unwrap_or(node)
}

/// The links of the compiler's cycle check (step 5) with what step references add (ADR 0076).
///
/// A `step` or `run` block is two nodes there: `<node>` takes its inputs and sends its other
/// outputs (a `run`'s echo of `start`), `<node>~told` sends what the progress tells it (a
/// step's `state`/`changed`, a run's `state`/`done`/`failed`). A report changes a step and
/// its run: a reporter (`step_report`, an action block with `step`, a `step` block by its own
/// inputs) links to its step's and its pipeline's run's told node; a `run` (its `start`) links
/// to its own and to every step of its pipeline. A reference that names no step makes no link
/// (step 7c refuses it). Wired edges come first, as `(from, to)` node names.
///
/// A `repeat` is two nodes too (ADR 0076 §1): `<node>` takes its inputs and feeds the inputs of
/// its model and its `map` blocks, `<node>~out` takes what the model's outputs send and sends
/// the repeat's outputs.
///
/// A table editor is two nodes as well (ADR 0077 §1, [`crate::edits::cycle_links`]): `<node>`
/// takes `trigger` and links to the table variable it changes, `<node>~passive` takes its
/// data inputs.
pub fn cycle_links(def: &FlowDef) -> Vec<(String, String)> {
    let told = |node: &str, port: &str| {
        let ty = def
            .nodes
            .get(node)
            .map(|n| n.ty.as_str())
            .unwrap_or_default();
        if ty == crate::def::REPEAT {
            return format!("{node}{OUT_HALF}");
        }
        let yes = match Block::from_name(ty) {
            Some(Block::Step) => StepOutput::from_name(port).is_some(),
            Some(Block::Run) => RunOutput::from_name(port).is_some(),
            _ => false,
        };
        if yes {
            format!("{node}{TOLD_HALF}")
        } else {
            node.to_owned()
        }
    };
    let mut links: Vec<(String, String)> = def
        .edges
        .iter()
        .map(|e| (told(&e.from.node, &e.from.port), e.to.node.clone()))
        .collect();
    // a table editor is two nodes too, and reaches its variable (ADR 0077 §1)
    crate::edits::cycle_links(def, &mut links);
    for (r, rd) in &def.repeats {
        links.push((r.clone(), format!("{r}{OUT_HALF}")));
        for t in rd.inputs.values().flatten() {
            links.push((r.clone(), format!("{r}/{}", t.node)));
        }
        // the row goes into the model's `map` blocks too
        for n in &rd.nodes {
            let id = format!("{r}/{n}");
            if def
                .nodes
                .get(&id)
                .is_some_and(|x| x.ty == crate::repeat::map::TYPE)
            {
                links.push((r.clone(), id));
            }
        }
        for (_, from) in &rd.outputs {
            links.push((
                told(&format!("{r}/{}", from.node), &from.port),
                format!("{r}{OUT_HALF}"),
            ));
        }
    }
    let mut steps: BTreeMap<String, (&str, &str)> = BTreeMap::new();
    let mut runs: BTreeMap<&str, &str> = BTreeMap::new();
    for (node, n) in &def.nodes {
        match Block::from_name(&n.ty) {
            Some(Block::Step) => {
                if let Some(id) = decode::step_id(&n.cfg) {
                    steps.insert(full_name(node, id), (node, decode::pipeline(&n.cfg)));
                }
            }
            Some(Block::Run) => {
                runs.insert(decode::pipeline(&n.cfg), node);
            }
            _ => {}
        }
    }
    let mut report = |from: &str, step: &str, pipeline: &str| {
        links.push((from.to_owned(), format!("{step}{TOLD_HALF}")));
        if let Some(run) = runs.get(pipeline) {
            links.push((from.to_owned(), format!("{run}{TOLD_HALF}")));
        }
    };
    for (node, pipeline) in steps.values() {
        report(node, node, pipeline);
    }
    for (node, n) in &def.nodes {
        if Reporter::from_name(&n.ty).is_none() {
            continue;
        }
        let Some(full) = decode::step_ref(&n.cfg)
            .and_then(|step| resolve_in(|f| steps.contains_key(f), node, step))
        else {
            continue;
        };
        if let Some((target, pipeline)) = steps.get(&full) {
            report(node, target, pipeline);
        }
    }
    for (pipeline, run) in &runs {
        links.push(((*run).to_owned(), format!("{run}{TOLD_HALF}")));
        for (node, p) in steps.values() {
            if p == pipeline {
                links.push(((*run).to_owned(), format!("{node}{TOLD_HALF}")));
            }
        }
    }
    links
}

/// The ports of a progress block ([`crate::nodes::fixed_ports`]): no config changes them.
fn fixed(block: Block) -> Ports {
    let inputs = || -> Vec<(&str, PortType)> {
        StepInput::NAMES
            .iter()
            .map(|n| (*n, PortType::Any))
            .collect()
    };
    match block {
        Block::Step => Ports::new(
            &inputs(),
            &[
                (StepOutput::State.name(), PortType::Any),
                (StepOutput::Changed.name(), PortType::Map),
            ],
        ),
        Block::StepReport => Ports::new(&inputs(), &[]),
        Block::Run => Ports::new(
            &[("start", PortType::Any)],
            &[
                (RunOutput::State.name(), PortType::Any),
                (RunOutput::Done.name(), PortType::Map),
                (RunOutput::Failed.name(), PortType::Map),
            ],
        ),
    }
}

/// Ports and config check of `step`, `step_report` and `run` (compiler step 3). The names are
/// checked at step 7c ([`check`]).
fn ports(block: Block, cfg: &Map) -> Result<Ports, ConfigError> {
    match block {
        Block::Step => {
            only(cfg, StepParam::NAMES)?;
            req_s(cfg, StepParam::Id.name())?;
            s(cfg, StepParam::Title.name())?;
            s(cfg, StepParam::Stage.name())?;
            s(cfg, StepParam::Pipeline.name())?;
            decode::total(cfg)?;
        }
        Block::StepReport => {
            only(cfg, &["step"])?;
            req_s(cfg, "step")?;
        }
        Block::Run => {
            only(cfg, &["pipeline"])?;
            s(cfg, "pipeline")?;
        }
    }
    Ok(fixed(block))
}

/// A node of `step`, `step_report` or `run` (config checked by [`ports`]).
fn build(block: Block, id: &str, cfg: &Map) -> Result<Box<dyn Node>, ConfigError> {
    ports(block, cfg)?;
    Ok(match block {
        Block::Step => Box::new(Reporting {
            node: id.to_owned(),
            wanted: full_name(id, decode::step_id(cfg).unwrap_or_default()),
            own: true,
            step: None,
            progress: None,
            events: 0,
        }),
        Block::StepReport => Box::new(Reporting {
            node: id.to_owned(),
            wanted: decode::step_ref(cfg).unwrap_or_default().to_owned(),
            own: false,
            step: None,
            progress: None,
            events: 0,
        }),
        Block::Run => Box::new(RunBlock {
            pipeline: decode::pipeline(cfg).to_owned(),
            progress: None,
            events: 0,
            start: crate::trigger::Port::default(),
        }),
    })
}

/// Whether a sample on a state input of a step reports: an event, or a truthy value that
/// was not born at the start. `null` never does. (`run.start` is a trigger port: the one rule
/// of [`crate::trigger`], ADR 0077 §2.)
fn fires(m: &Msg) -> bool {
    if *m.v == Value::Null {
        return false;
    }
    crate::commands::is_event(&m.v) || (!m.start && truthy(&m.v))
}

/// An event `{event, id}` plus `more`, on `port`.
fn event(port: &'static str, id: u64, more: &[(&str, Value)], t: u64) -> (&'static str, Msg) {
    let mut m = Map::from([
        ("event".to_owned(), Value::from(port)),
        ("id".to_owned(), Value::UInt(id)),
    ]);
    m.extend(more.iter().map(|(k, v)| ((*k).to_owned(), v.clone())));
    (port, Msg::new(Value::Map(m), Quality::Good, t))
}

/// `step` (its own step, with outputs) or `step_report` (a step found by its reference).
struct Reporting {
    node: String,
    /// `step`: the full name; `step_report`: the reference as written.
    wanted: String,
    /// A `step` block: it is told its step's changes and sends `state` and `changed`.
    own: bool,
    /// The full name of the step it reports into, once the progress is known.
    step: Option<String>,
    progress: Option<Arc<Progress>>,
    events: u64,
}

impl Node for Reporting {
    fn progress(&mut self, progress: &Arc<Progress>) {
        self.step = if self.own {
            Some(self.wanted.clone())
        } else {
            progress.resolve(&self.node, &self.wanted)
        };
        self.progress = Some(progress.clone());
    }

    fn start(&mut self, io: &Io) {
        if let (true, Some(p), Some(step)) = (self.own, &self.progress, &self.step) {
            p.attach_step(step, io.inject.clone());
        }
    }

    fn input(&mut self, port: &str, m: Msg, _io: &Io, out: &mut Out) {
        let (Some(p), Some(step)) = (&self.progress, &self.step) else {
            return;
        };
        if port == TOLD {
            let Some((state, run)) = decode::told(&m.v) else {
                return;
            };
            let state = Value::from(state);
            out.emit(
                StepOutput::State.name(),
                Msg::new(state.clone(), Quality::Good, m.t),
            );
            if !m.start {
                self.events += 1;
                let (port, ev) = event(
                    StepOutput::Changed.name(),
                    self.events,
                    &[("state", state), ("run", Value::UInt(run))],
                    m.t,
                );
                out.emit(port, ev);
            }
            return;
        }
        let Some(input) = StepInput::from_name(port) else {
            return;
        };
        match input.state() {
            None => {
                // a start value of a variable gives no message
                if m.start && !crate::commands::is_event(&m.v) {
                    return;
                }
                if let Some(text) = decode::message(&m.v) {
                    p.report(step, None, Some(text), m.epoch);
                }
            }
            Some(state) => {
                if fires(&m) {
                    p.report(step, Some(state), decode::event_message(&m.v), m.epoch);
                }
            }
        }
    }
}

/// `run`: starts a pipeline's run and tells how it ends.
struct RunBlock {
    pipeline: String,
    progress: Option<Arc<Progress>>,
    events: u64,
    /// The port `start` ([`crate::trigger`]).
    start: crate::trigger::Port,
}

impl Node for RunBlock {
    fn progress(&mut self, progress: &Arc<Progress>) {
        self.progress = Some(progress.clone());
    }

    fn start(&mut self, io: &Io) {
        if let Some(p) = &self.progress {
            p.attach_run(&self.pipeline, io.inject.clone());
        }
    }

    fn input(&mut self, port: &str, m: Msg, _io: &Io, out: &mut Out) {
        let Some(p) = &self.progress else { return };
        if port == TOLD {
            let Some((state, run)) = decode::told(&m.v) else {
                return;
            };
            out.emit(
                RunOutput::State.name(),
                Msg::new(Value::from(state), Quality::Good, m.t),
            );
            let end = match RunState::from_name(state) {
                Some(RunState::Done) => Some(RunOutput::Done),
                Some(RunState::Failed) => Some(RunOutput::Failed),
                _ => None,
            };
            if let (Some(end), false) = (end, m.start) {
                self.events += 1;
                let (port, ev) = event(end.name(), self.events, &[("run", Value::UInt(run))], m.t);
                out.emit(port, ev);
            }
            return;
        }
        if port == "start" && self.start.take(&m) {
            let epoch = p.start_run(&self.pipeline);
            // the echo of `start` is already out: work wired from it carries the new run
            for (_, o) in &mut out.0 {
                o.epoch = epoch;
            }
        }
    }
}

/// One step in its pipeline's last run.
struct Step {
    total: Option<u64>,
    state: StepState,
    message: Option<String>,
    start: Option<u64>,
    end: Option<u64>,
    count: u64,
    /// The `step` block of this step, told every change of its state.
    block: Option<Inject>,
}

impl Step {
    fn new(total: Option<u64>) -> Self {
        Self {
            total,
            state: StepState::Pending,
            message: None,
            start: None,
            end: None,
            count: 0,
            block: None,
        }
    }

    /// Back to `pending` for a new run.
    fn reset(&mut self) {
        self.state = StepState::Pending;
        self.message = None;
        self.start = None;
        self.end = None;
        self.count = 0;
    }

    fn finish(&mut self, state: StepState, now: u64) {
        if self.state != state {
            self.state = state;
            self.start.get_or_insert(now);
            self.end = Some(now);
        }
    }

    fn running(&mut self, now: u64) {
        if self.state != StepState::Running {
            self.state = StepState::Running;
            self.start = Some(now);
            self.end = None;
        }
    }

    /// A reported state: a step with `total` counts `done` events and is done at the total.
    fn set(&mut self, state: StepState, now: u64) {
        match state {
            StepState::Pending => {}
            StepState::Running => self.running(now),
            StepState::Done => match self.total {
                Some(_) if self.state == StepState::Done => {}
                Some(total) => {
                    self.count = self.count.saturating_add(1);
                    if self.count >= total {
                        self.finish(StepState::Done, now);
                    } else if self.state != StepState::Running {
                        self.state = StepState::Running;
                        self.start.get_or_insert(now);
                        self.end = None;
                    }
                }
                None => self.finish(StepState::Done, now),
            },
            StepState::Failed | StepState::Cancelled => self.finish(state, now),
        }
    }

    fn value(&self) -> Value {
        let mut m = Map::from([("state".to_owned(), Value::from(self.state.name()))]);
        if let Some(x) = &self.message {
            m.insert("message".into(), Value::from(x.as_str()));
        }
        if let Some(t) = self.start {
            m.insert("start".into(), Value::UInt(t));
        }
        if let Some(t) = self.end {
            m.insert("end".into(), Value::UInt(t));
        }
        if let Some(total) = self.total {
            m.insert("count".into(), Value::UInt(self.count));
            m.insert("total".into(), Value::UInt(total));
        }
        Value::Map(m)
    }
}

/// One pipeline: its last run and its steps.
struct Pipeline {
    run: u64,
    /// The pipeline has a `run` block: only its `start` opens a run.
    explicit: bool,
    /// The flow-wide number its last run started with.
    epoch: u64,
    state: RunState,
    start: Option<u64>,
    end: Option<u64>,
    steps: BTreeMap<String, Step>,
    /// The steps inside a repeated block (ADR 0076 §1), by their model's name
    /// (`<repeat>/<id>`): each instance's row number, its step's full name
    /// (`<repeat>/<row>/<id>`, also in `steps`) and its label.
    repeated: BTreeMap<String, BTreeMap<u64, Instance>>,
    /// The `run` block of this pipeline, told every change of the run's state.
    block: Option<Inject>,
}

impl Pipeline {
    /// The state of an open run from its steps.
    fn derived(&self) -> RunState {
        let any = |s: StepState| self.steps.values().any(|x| x.state == s);
        if any(StepState::Running) {
            RunState::Running
        } else if any(StepState::Failed) {
            RunState::Failed
        } else if self
            .steps
            .values()
            .all(|x| matches!(x.state, StepState::Done | StepState::Cancelled))
        {
            RunState::Done
        } else {
            RunState::Running
        }
    }

    /// The aggregate of one repeated step over its instances: `{state, instances, done, failed,
    /// running, rows}`, `rows` = `[{row, step, label?}]` in row order. Its state is `running` while one runs, `failed` when one failed, `done`
    /// when every one is done or cancelled, else `pending` (none yet, or none reached).
    fn aggregate(&self, rows: &BTreeMap<u64, Instance>) -> Value {
        let states: Vec<StepState> = rows
            .values()
            .filter_map(|i| self.steps.get(&i.step).map(|s| s.state))
            .collect();
        let count = |s: StepState| states.iter().filter(|x| **x == s).count() as u64;
        let finished = states
            .iter()
            .filter(|x| matches!(x, StepState::Done | StepState::Cancelled))
            .count();
        let state = if count(StepState::Running) > 0 {
            StepState::Running
        } else if count(StepState::Failed) > 0 {
            StepState::Failed
        } else if !states.is_empty() && finished == states.len() {
            StepState::Done
        } else if finished > 0 {
            StepState::Running
        } else {
            StepState::Pending
        };
        Value::Map(Map::from([
            ("state".to_owned(), Value::from(state.name())),
            ("instances".to_owned(), Value::UInt(states.len() as u64)),
            ("done".to_owned(), Value::UInt(count(StepState::Done))),
            ("failed".to_owned(), Value::UInt(count(StepState::Failed))),
            ("running".to_owned(), Value::UInt(count(StepState::Running))),
            (
                "rows".to_owned(),
                Value::Array(
                    rows.iter()
                        .map(|(row, i)| {
                            let mut m = Map::from([
                                ("row".to_owned(), Value::UInt(*row)),
                                ("step".to_owned(), Value::from(i.step.as_str())),
                            ]);
                            if let Some(l) = &i.label {
                                m.insert("label".into(), Value::from(l.as_str()));
                            }
                            Value::Map(m)
                        })
                        .collect(),
                ),
            ),
        ]))
    }

    fn value(&self, name: &str) -> Value {
        let mut m = Map::from([
            ("pipeline".to_owned(), Value::from(name)),
            ("run".to_owned(), Value::UInt(self.run)),
            ("state".to_owned(), Value::from(self.state.name())),
            (
                "steps".to_owned(),
                Value::Map(
                    self.steps
                        .iter()
                        .map(|(id, s)| (id.clone(), s.value()))
                        .collect(),
                ),
            ),
        ]);
        if let Some(t) = self.start {
            m.insert("start".into(), Value::UInt(t));
        }
        if let Some(t) = self.end {
            m.insert("end".into(), Value::UInt(t));
        }
        if !self.repeated.is_empty() {
            let r = self
                .repeated
                .iter()
                .map(|(model, keys)| (model.clone(), self.aggregate(keys)))
                .collect();
            m.insert("repeated".into(), Value::Map(r));
        }
        Value::Map(m)
    }
}

/// One instance's step of a repeated step: its full name and the instance's label.
#[derive(Clone)]
struct Instance {
    step: String,
    label: Option<String>,
}

/// A step inside a repeated block: its name below the repeat (`<id>`, `b1/<id>`), its
/// pipeline and its `total`; each instance gets one.
#[derive(Clone)]
struct ModelStep {
    rest: String,
    pipeline: String,
    total: Option<u64>,
}

/// One report into a step ([`Progress::report`]) at `now`.
struct Report {
    state: Option<StepState>,
    message: Option<Option<String>>,
    epoch: u64,
    now: u64,
    /// Opens a run when none is open, as an untagged `running` does (a command's `error`).
    opens: bool,
}

/// What a change tells the blocks: sent after the lock is let go.
type Tell = Vec<(Inject, Msg)>;

struct Inner {
    /// The flow-wide number of the last run started in any pipeline.
    epoch: u64,
    pipelines: BTreeMap<String, Pipeline>,
    /// Each step's pipeline.
    owner: BTreeMap<String, String>,
    /// The steps of each repeat's model (ADR 0076 §1).
    models: BTreeMap<String, Vec<ModelStep>>,
    /// The pipelines changed since the last publication.
    dirty: BTreeSet<String>,
}

/// The progress of one deployed flow: each pipeline's last run (ADR 0076).
pub struct Progress {
    flow: String,
    /// Log every change (a deployed flow); a preview's draft logs nothing.
    log: bool,
    inner: Mutex<Inner>,
    changed: Notify,
}

fn told(state: &str, run: u64, epoch: u64, start: bool) -> Msg {
    let mut m = Msg::new(decode::telling(state, run), Quality::Good, now_us());
    m.epoch = epoch;
    m.start = start;
    m
}

impl Progress {
    /// The progress of a deployed flow: every step `pending`, no run yet. Each change is logged.
    pub fn new(def: &FlowDef) -> Arc<Self> {
        Self::build(def, true)
    }

    /// The progress of a preview's draft: kept for its blocks, never logged (and the engine
    /// publishes nothing of a preview).
    pub fn quiet(def: &FlowDef) -> Arc<Self> {
        Self::build(def, false)
    }

    fn build(def: &FlowDef, log: bool) -> Arc<Self> {
        let mut pipelines: BTreeMap<String, Pipeline> = BTreeMap::new();
        let mut owner = BTreeMap::new();
        let pipeline = |pipelines: &mut BTreeMap<String, Pipeline>, name: &str| {
            pipelines
                .entry(name.to_owned())
                .or_insert_with(|| Pipeline {
                    run: 0,
                    explicit: false,
                    epoch: 0,
                    state: RunState::Idle,
                    start: None,
                    end: None,
                    steps: BTreeMap::new(),
                    repeated: BTreeMap::new(),
                    block: None,
                });
        };
        let mut models: BTreeMap<String, Vec<ModelStep>> = BTreeMap::new();
        for (node, n) in &def.nodes {
            let name = decode::pipeline(&n.cfg);
            match Block::from_name(&n.ty) {
                Some(Block::Step) => {
                    let Some(id) = decode::step_id(&n.cfg) else {
                        continue;
                    };
                    let full = full_name(node, id);
                    pipeline(&mut pipelines, name);
                    let total = decode::total(&n.cfg).ok().flatten();
                    // a step of a repeat's model is a step of each instance, none of its own
                    if let Some(r) = def.repeat_of(&full) {
                        let rest = full.get(r.len() + 1..).unwrap_or_default().to_owned();
                        if let Some(p) = pipelines.get_mut(name) {
                            p.repeated.insert(full.clone(), BTreeMap::new());
                        }
                        models.entry(r.to_owned()).or_default().push(ModelStep {
                            rest,
                            pipeline: name.to_owned(),
                            total,
                        });
                        continue;
                    }
                    if let Some(p) = pipelines.get_mut(name) {
                        p.steps.insert(full.clone(), Step::new(total));
                        owner.insert(full, name.to_owned());
                    }
                }
                Some(Block::Run) => {
                    pipeline(&mut pipelines, name);
                    if let Some(p) = pipelines.get_mut(name) {
                        p.explicit = true;
                    }
                }
                _ => {}
            }
        }
        let dirty = pipelines.keys().cloned().collect();
        Arc::new(Self {
            flow: def.id.clone(),
            log,
            inner: Mutex::new(Inner {
                epoch: 0,
                pipelines,
                owner,
                models,
                dirty,
            }),
            changed: Notify::new(),
        })
    }

    /// The pipelines of a definition: the `progress/<pipeline>` nodes the engine declares.
    pub fn pipelines(def: &FlowDef) -> BTreeSet<String> {
        def.nodes
            .values()
            .filter(|n| matches!(Block::from_name(&n.ty), Some(Block::Step | Block::Run)))
            .map(|n| decode::pipeline(&n.cfg).to_owned())
            .filter(|p| name_ok(p))
            .collect()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The full name of the step a reference of node `node` names ([`resolve_in`]).
    pub fn resolve(&self, node: &str, step: &str) -> Option<String> {
        let inner = self.lock();
        resolve_in(|f| inner.owner.contains_key(f), node, step)
    }

    /// The step a command block's `step` field names, if it has one.
    pub(crate) fn command_step(&self, node: &str, cfg: &Map) -> Option<String> {
        self.resolve(node, decode::step_ref(cfg)?)
    }

    /// The `step` block of `step` is told every change of the step's state, from now on its
    /// present state (as born at the start: it runs nothing).
    pub(crate) fn attach_step(&self, step: &str, inject: Inject) {
        let now = {
            let mut inner = self.lock();
            let Some(name) = inner.owner.get(step).cloned() else {
                return;
            };
            let Some(p) = inner.pipelines.get_mut(&name) else {
                return;
            };
            let (run, epoch) = (p.run, p.epoch);
            let Some(s) = p.steps.get_mut(step) else {
                return;
            };
            s.block = Some(inject.clone());
            told(s.state.name(), run, epoch, true)
        };
        inject(TOLD, now);
    }

    /// The `run` block of `pipeline` is told every change of the run's state, from now on its
    /// present state (as born at the start).
    pub(crate) fn attach_run(&self, pipeline: &str, inject: Inject) {
        let now = {
            let mut inner = self.lock();
            let Some(p) = inner.pipelines.get_mut(pipeline) else {
                return;
            };
            p.block = Some(inject.clone());
            told(p.state.name(), p.run, p.epoch, true)
        };
        inject(TOLD, now);
    }

    /// A new run of `pipeline`: every step `pending`, the next flow-wide number, which it
    /// returns (0: no such pipeline).
    pub fn start_run(&self, pipeline: &str) -> u64 {
        let mut tell = Tell::new();
        let epoch = {
            let mut inner = self.lock();
            self.open(&mut inner, pipeline, now_us(), &mut tell)
        };
        self.send(tell);
        epoch
    }

    /// A report into `step`: a state (`None`: none), a message (`None`: as it is, `Some(None)`:
    /// cleared) and the run it carries (0: none). Dropped by the rules of the module.
    pub fn report(
        &self,
        step: &str,
        state: Option<StepState>,
        message: Option<Option<String>>,
        epoch: u64,
    ) {
        self.apply_one(
            step,
            Report {
                state,
                message,
                epoch,
                now: now_us(),
                opens: false,
            },
        );
    }

    /// An event of a command block with a `step` field: it reports into the step (an error
    /// with its message). An `error` opens a run as `running` does: a command refused before
    /// it was sent (`busy`, a guard) has no `sent`.
    pub(crate) fn command(&self, step: &str, ev: CommandEvent, m: &Msg) {
        self.apply_one(
            step,
            Report {
                state: Some(ev.state()),
                message: decode::event_message(&m.v),
                epoch: m.epoch,
                now: now_us(),
                opens: ev == CommandEvent::Error,
            },
        );
    }

    fn apply_one(&self, step: &str, report: Report) {
        let mut tell = Tell::new();
        {
            let mut inner = self.lock();
            self.apply(&mut inner, step, report, &mut tell);
        }
        self.send(tell);
    }

    fn send(&self, tell: Tell) {
        for (inject, m) in tell {
            inject(TOLD, m);
        }
    }

    /// Opens a new run of `name` (the lock held); the run's number, 0 when there is no such
    /// pipeline.
    fn open(&self, inner: &mut Inner, name: &str, now: u64, tell: &mut Tell) -> u64 {
        let epoch = inner.epoch + 1;
        let Some(p) = inner.pipelines.get_mut(name) else {
            return 0;
        };
        p.run += 1;
        p.epoch = epoch;
        p.start = Some(now);
        p.end = None;
        for s in p.steps.values_mut() {
            let was = s.state;
            s.reset();
            if let (true, Some(b)) = (was != StepState::Pending, &s.block) {
                tell.push((
                    b.clone(),
                    told(StepState::Pending.name(), p.run, epoch, false),
                ));
            }
        }
        p.state = p.derived();
        if p.state != RunState::Running {
            p.end = Some(now);
        }
        if let Some(b) = &p.block {
            tell.push((b.clone(), told(p.state.name(), p.run, epoch, false)));
        }
        if self.log {
            info!(target: LOG, flow = %self.flow, pipeline = %name, run = p.run, state = p.state.name(), "run started");
        }
        let run = p.run;
        inner.epoch = epoch;
        inner.dirty.insert(name.to_owned());
        self.changed.notify_one();
        debug!(flow = %self.flow, pipeline = %name, run, "progress: run opened");
        epoch
    }

    fn apply(&self, inner: &mut Inner, step: &str, report: Report, tell: &mut Tell) {
        let Report {
            state,
            message,
            epoch,
            now,
            opens,
        } = report;
        let Some(name) = inner.owner.get(step).cloned() else {
            return;
        };
        let Some(p) = inner.pipelines.get(&name) else {
            return;
        };
        // only a `run` block tags its pipeline's runs: a pipeline without one reads no tag
        // (a tag there is another pipeline's)
        let epoch = if p.explicit { epoch } else { 0 };
        if epoch != 0 && epoch < p.epoch {
            debug!(flow = %self.flow, step, epoch, run_epoch = p.epoch, "progress: a report of an older run dropped");
            return;
        }
        let (open, explicit, run) = (p.state == RunState::Running, p.explicit, p.run);
        match state {
            Some(st) if !open => {
                if (st == StepState::Running || opens) && epoch == 0 && !explicit {
                    self.open(inner, &name, now, tell);
                } else {
                    debug!(flow = %self.flow, step, "progress: a report while no run is open dropped");
                    return;
                }
            }
            None if run == 0 => return,
            _ => {}
        }
        let Some(p) = inner.pipelines.get_mut(&name) else {
            return;
        };
        let Some(s) = p.steps.get_mut(step) else {
            return;
        };
        let before = (s.state, s.message.clone(), s.count);
        if let Some(m) = message {
            s.message = m;
        }
        if let Some(st) = state {
            s.set(st, now);
        }
        if (s.state, &s.message, s.count) == (before.0, &before.1, before.2) {
            return;
        }
        let (run, run_epoch) = (p.run, p.epoch);
        if self.log && (s.state != before.0 || s.message != before.1) {
            info!(
                target: LOG,
                flow = %self.flow,
                pipeline = %name,
                run,
                step,
                state = s.state.name(),
                message = s.message.as_deref().unwrap_or(""),
                "step"
            );
        }
        if let (true, Some(b)) = (s.state != before.0, &s.block) {
            tell.push((b.clone(), told(s.state.name(), run, run_epoch, false)));
        }
        self.rederive(&name, p, now, tell);
        inner.dirty.insert(name);
        self.changed.notify_one();
    }

    /// The run's state from its steps again, told and logged when it changed.
    fn rederive(&self, name: &str, p: &mut Pipeline, now: u64, tell: &mut Tell) {
        let derived = p.derived();
        if p.state == derived {
            return;
        }
        let run = p.run;
        p.state = derived;
        p.end = (derived != RunState::Running).then_some(now);
        if let Some(b) = &p.block {
            tell.push((b.clone(), told(derived.name(), run, p.epoch, false)));
        }
        if self.log {
            info!(target: LOG, flow = %self.flow, pipeline = %name, run, state = derived.name(), "run");
        }
    }

    /// The steps of a new instance of `repeat` at row `row`, labelled `label` (ADR 0076 §1):
    /// one `pending` step per step of the model, `<repeat>/<row>/<id>`. An open run stays
    /// open; a finished one is not opened again (the rules of a report hold). Called before the
    /// instance's nodes are built, so they find their steps.
    pub fn add_instance(&self, repeat: &str, row: u64, label: Option<&str>) {
        let mut inner = self.lock();
        let Some(model) = inner.models.get(repeat).cloned() else {
            return;
        };
        for m in model {
            let full = format!("{repeat}/{row}/{}", m.rest);
            let Some(p) = inner.pipelines.get_mut(&m.pipeline) else {
                continue;
            };
            p.steps
                .entry(full.clone())
                .or_insert_with(|| Step::new(m.total));
            p.repeated
                .entry(format!("{repeat}/{}", m.rest))
                .or_default()
                .insert(
                    row,
                    Instance {
                        step: full.clone(),
                        label: label.map(str::to_owned),
                    },
                );
            inner.owner.insert(full, m.pipeline.clone());
            inner.dirty.insert(m.pipeline);
        }
        drop(inner);
        self.changed.notify_one();
    }

    /// The instance of `repeat` at row `row` has a new label (its `key` cell changed).
    pub fn set_label(&self, repeat: &str, row: u64, label: Option<&str>) {
        let mut inner = self.lock();
        let Some(model) = inner.models.get(repeat).cloned() else {
            return;
        };
        for m in model {
            let Some(p) = inner.pipelines.get_mut(&m.pipeline) else {
                continue;
            };
            if let Some(i) = p
                .repeated
                .get_mut(&format!("{repeat}/{}", m.rest))
                .and_then(|rows| rows.get_mut(&row))
            {
                i.label = label.map(str::to_owned);
                inner.dirty.insert(m.pipeline);
            }
        }
        drop(inner);
        self.changed.notify_one();
    }

    /// The instance of `repeat` at row `row` stopped (the table has fewer rows): its steps
    /// leave the map. An open run may end by it: the rest decides.
    pub fn remove_instance(&self, repeat: &str, row: u64) {
        let mut tell = Tell::new();
        {
            let mut inner = self.lock();
            let Some(model) = inner.models.get(repeat).cloned() else {
                return;
            };
            let now = now_us();
            let mut touched = BTreeSet::new();
            for m in model {
                let full = format!("{repeat}/{row}/{}", m.rest);
                inner.owner.remove(&full);
                let Some(p) = inner.pipelines.get_mut(&m.pipeline) else {
                    continue;
                };
                if p.steps.remove(&full).is_none() {
                    continue;
                }
                if let Some(rows) = p.repeated.get_mut(&format!("{repeat}/{}", m.rest)) {
                    rows.remove(&row);
                }
                touched.insert(m.pipeline);
            }
            for name in &touched {
                if let Some(p) = inner.pipelines.get_mut(name) {
                    if p.state == RunState::Running {
                        self.rederive(name, p, now, &mut tell);
                    }
                }
            }
            if touched.is_empty() {
                return;
            }
            inner.dirty.extend(touched);
        }
        self.changed.notify_one();
        self.send(tell);
    }

    /// The rows of the instances of `repeat` the progress holds now.
    pub fn instances(&self, repeat: &str) -> BTreeSet<u64> {
        let inner = self.lock();
        let below = format!("{repeat}/");
        inner
            .owner
            .keys()
            .filter_map(|f| f.strip_prefix(&below)?.split_once('/'))
            .filter_map(|(row, _)| row.parse().ok())
            .collect()
    }

    /// The map of `pipeline` as published (spec 06 0.2.41); `None`: no such pipeline.
    pub fn snapshot(&self, pipeline: &str) -> Option<Value> {
        self.lock()
            .pipelines
            .get(pipeline)
            .map(|p| p.value(pipeline))
    }

    /// The maps of the pipelines changed since the last call.
    pub fn take_changed(&self) -> Vec<(String, Value)> {
        let mut inner = self.lock();
        let dirty = std::mem::take(&mut inner.dirty);
        dirty
            .into_iter()
            .filter_map(|n| {
                let v = inner.pipelines.get(&n)?.value(&n);
                Some((n, v))
            })
            .collect()
    }

    /// Waits for the next change (one that came since the last wait counts at once).
    pub async fn changed(&self) {
        self.changed.notified().await;
    }
}

/// Publishes `progress` through `put` until the task is cut: every pipeline at once, then each
/// change at once, but never two publications within [`MIN_GAP`]; changes meanwhile go out
/// together, as their last state.
pub async fn publish<F, Fut>(progress: Arc<Progress>, mut put: F)
where
    F: FnMut(String, Value) -> Fut,
    Fut: Future<Output = ()>,
{
    loop {
        for (pipeline, v) in progress.take_changed() {
            put(pipeline, v).await;
        }
        tokio::time::sleep(MIN_GAP).await;
        progress.changed().await;
    }
}

#[cfg(test)]
mod tests;
