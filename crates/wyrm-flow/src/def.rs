//! `dataflows/<id>/~def` (spec 06): parsing and the compiler checks, in the
//! spec order — schema, node ids, node types and configs, edges and port
//! types, acyclic except through `delay`, rhai, `maxperm`, memory limits.
//! The first error stops; its text starts with the path (`nodes.sum.expr: …`).
//!
//! Custom blocks (ADR 0040 §3, spec 06 0.2.24): a definition may carry `blocks`, and a node
//! of type `block:<name>` is an instance of one. [`parse`] replaces every instance by the
//! block's nodes under the ids `<instance>/<inner>` and rewires the edges, so the checks, the
//! runtime, `watch` and `preview` only ever see plain nodes.

use crate::nodes::{self, ConfigError, PortType, Ports};
use crate::scope::ScopeError;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;
use wyrm_core::args::Fault;
use wyrm_core::decode::{item, list, DecodeError, Record};
use wyrm_core::keyspace::KeyError;
use wyrm_core::value::IntError;
use wyrm_core::{Perm, Value};

/// The end of an edge that names a node: where the edge starts (`from`) or where it goes
/// (`into`), as a refusal says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeEnd {
    From,
    Into,
}

impl std::fmt::Display for EdgeEnd {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            EdgeEnd::From => "from",
            EdgeEnd::Into => "into",
        })
    }
}

/// Why a flow definition is refused: the compiler's steps (spec 06) and the host's own checks
/// of it. Every text starts with the place in the definition (`nodes.sum.expr: …`). A
/// variant that carries the refusal of another check (a node's config, a script, a scope, a
/// key segment, a number) holds it as a typed field `error` and prints it after the place;
/// it is not also the `source()`, so a printer of the error chain does not say it twice.
#[derive(Debug, thiserror::Error)]
pub enum DefError {
    // ----- the shape of a value; `at` is its place -----
    #[error("{at}: expected a map")]
    NotMap { at: String },
    #[error("{at}: expected an array")]
    NotArray { at: String },
    #[error("{at}: expected a string")]
    NotText { at: String },
    #[error("{at}: expected true or false")]
    NotBool { at: String },
    /// A string that is not there or is something else (`id`, a node's `type`).
    #[error("{at}: required string")]
    RequiredText { at: String },
    #[error("{at}: unknown field")]
    UnknownField { at: String },
    #[error("{at}: expected a non-negative integer ({error})")]
    NotUint { at: String, error: IntError },
    /// A permission's name that is none.
    #[error("{at}: unknown permission {name}")]
    UnknownPerm { at: String, name: String },
    /// A permission's code that is none.
    #[error("{at}: permission out of range")]
    PermRange { at: String },
    /// An edge's end or an inner input that is not `<node>.<port>`; holds the text as written.
    #[error("{at}: expected \"<node>.<port>\", got {got:?}")]
    EndpointText { at: String, got: String },
    /// A node id that is not `[A-Za-z0-9_]+` (in every part, for an inner node).
    #[error("{at}: id must be [A-Za-z0-9_]+")]
    NodeId { at: String },
    /// `at` is the node.
    #[error("{at}.placement: only \"local\" is supported")]
    Placement { at: String },
    #[error("{at}: expected two strings")]
    EdgeNotText { at: String },
    #[error("{at}: expected [from, to]")]
    EdgeNotPair { at: String },

    // ----- `layout` -----
    #[error("{at}: {entries} entries > {MAX_LAYOUT}")]
    LayoutEntries { at: String, entries: usize },
    #[error("{at}: a key of {len} bytes > {MAX_LAYOUT_KEY}")]
    LayoutKey { at: String, len: usize },
    #[error("{at}: expected [x, y]")]
    LayoutPoint { at: String },

    // ----- the limits (spec 06 step 8) -----
    #[error("{at}: {count} nodes > {MAX_NODES}")]
    Nodes { at: String, count: usize },
    #[error("{at}: {count} edges > {MAX_EDGES}")]
    Edges { at: String, count: usize },
    #[error("nodes: more than {MAX_NODES} nodes with the custom blocks expanded")]
    ExpandedNodes,
    #[error("edges: more than {MAX_EDGES} edges with the custom blocks expanded")]
    ExpandedEdges,
    #[error("blocks: at most {MAX_BLOCKS}")]
    Blocks,

    // ----- a custom block (`blocks.<name>`) -----
    #[error("{at}: a block's name must be [A-Za-z0-9_]+")]
    BlockName { at: String },
    #[error("{at}: {count} instances of custom blocks > {MAX_BLOCK_INSTANCES}")]
    Instances { at: String, count: usize },
    /// An edge, an input or an output of the block names a node it does not have.
    #[error("{at}: {block} has no inner node {node}")]
    NoInnerNode {
        at: String,
        block: String,
        node: String,
    },
    /// More inputs, or outputs, than [`MAX_BLOCK_PORTS`].
    #[error("{at}: at most {MAX_BLOCK_PORTS}")]
    BlockPorts { at: String },
    /// `at` is the input or output.
    #[error("{at}.name: required, [A-Za-z0-9_]+")]
    PortName { at: String },
    #[error("{at}.name: {name} twice")]
    PortTwice { at: String, name: String },
    /// An item of an input's `to` that is no string.
    #[error("{at}: expected \"<node>.<port>\"")]
    InnerInput { at: String },
    /// An input's `to` that is none, empty or longer than [`MAX_BLOCK_FANOUT`].
    #[error("{at}: required, 1..={MAX_BLOCK_FANOUT} inner inputs \"<node>.<port>\"")]
    InnerInputs { at: String },
    #[error("{at}.name: {name} is an input (an input is an output of its name already)")]
    OutputIsInput { at: String, name: String },
    #[error("{at}.from: required \"<node>.<port>\"")]
    OutputFrom { at: String },
    /// Holds the block and the loop, from the block back to it.
    #[error("blocks.{block}: a custom block may not contain itself ({})", .lap.join(" → "))]
    InItself { block: String, lap: Vec<String> },

    // ----- an instance of a custom block; `node` is its id (`a1`, `a1/inner`) -----
    #[error("nodes.{node}.type: unknown custom block {block} (define it in blocks)")]
    UnknownBlock { node: String, block: String },
    #[error(
        "nodes.{node}: custom blocks nest at most {MAX_BLOCK_DEPTH} deep \
         (does {block} contain itself?)"
    )]
    TooDeep { node: String, block: String },
    #[error(
        "nodes.{node}.{field}: unknown field (an instance of a custom block takes values and each)"
    )]
    InstanceField { node: String, field: String },
    #[error("nodes.{node}.values: expected a map {{<input>: <value>}}")]
    InstanceValues { node: String },
    #[error("nodes.{node}.values.{input}: {block} has no input {input}")]
    NoBlockInput {
        node: String,
        block: String,
        input: String,
    },
    /// The constant of the input does not go into an inner input.
    #[error("nodes.{node}.values.{input}: {error}")]
    Constant {
        node: String,
        input: String,
        error: ConstantError,
    },
    /// An edge from an instance's output it does not have; `at` is the edge.
    #[error("{at}: {node} ({block}) has no output {port}")]
    InstanceOutput {
        at: String,
        node: String,
        block: String,
        port: String,
    },
    /// An edge into an instance's input it does not have; `at` is the edge.
    #[error("{at}: {node} ({block}) has no input {port}")]
    InstanceInput {
        at: String,
        node: String,
        block: String,
        port: String,
    },
    /// The walk from an instance's output to a plain one went past its bound.
    #[error("{at}: custom blocks nest too deep")]
    Walk { at: String },
    /// A value from outside into a read-only input of a custom block (ADR 0076 §1): only the
    /// block itself gives it one (an inner wire, a `map` block, its `default`). `at` is the
    /// edge, the instance's or repeat's field, or the outer block input that forwards into it.
    #[error(
        "{at}: {block}.{input} is read-only: only the block itself gives it a value \
         (from inside), never a wire, a column or a constant from outside"
    )]
    ReadOnlyInput {
        at: String,
        block: String,
        input: String,
    },

    // ----- an instance with `each` (ADR 0076 amendment 2026-12-21); `node` is its id -----
    #[error("nodes.{node}.each{error}")]
    Each {
        node: String,
        error: crate::each::EachError,
    },
    /// An edge from an instance with `each`: its copies have one output each.
    #[error(
        "{at}: {node} is made once per item of each: wire the output of one copy \
         ({node}/<n>.{port}), or follow the copies by their steps"
    )]
    EachOutput {
        at: String,
        node: String,
        port: String,
    },
    /// A command path that still holds `{item}` after the expansion: outside a copy, or not a
    /// whole segment.
    #[error(
        "nodes.{node}.path: {target}: {{item}} stands for a whole segment, and only inside an \
         instance with each"
    )]
    Unexpanded { node: String, target: String },

    // ----- a `repeat` (ADR 0076 §1); `node` is its id -----
    #[error("nodes.{node}.block: required, the name of a custom block in blocks")]
    RepeatBlock { node: String },
    #[error("nodes.{node}.columns.{input}: {block} has no input {input}")]
    RepeatColumn {
        node: String,
        block: String,
        input: String,
    },
    /// A node that cannot run once per row inside a repeated block: a `run` (one per pipeline),
    /// a `publish` (one name per flow), a `wasm` (its artifact is loaded at deploy) or another
    /// `repeat`.
    #[error(
        "nodes.{inner}: a {ty} cannot be inside the block that {node} repeats \
         (no run, publish, wasm or repeat runs once per row)"
    )]
    InRepeat {
        node: String,
        inner: String,
        ty: String,
    },

    // ----- the fields of `~def` -----
    #[error("id: {error}")]
    Id { error: KeyError },
    #[error("enabled: expected true or false")]
    Enabled,
    #[error("{at}: drop_oldest | drop_newest | block")]
    Overflow { at: String },
    #[error("{at}: 1..=65536")]
    Queue { at: String },
    /// `permissions.maxperm` `config` with no command target on a site below this broker
    /// (spec 06 step 7, ADR 0075: a flow never does config on the broker that runs it).
    #[error("permissions.maxperm: config only for actions on sites below this broker (ADR 0075)")]
    MaxPermConfig,
    /// A command target on another site that the rules of ADR 0075 refuse.
    #[error("{target}: {error}")]
    Below { target: String, error: BelowError },
    /// A block that deploys a flow on a site below, with a `def` the rules refuse; `why` is
    /// written out.
    #[error("nodes.{node}.args.def: {why}")]
    Placed { node: String, why: String },

    // ----- the checks of the expanded definition (steps 2–8) -----
    #[error("nodes.{node}: a node and a custom block share the id")]
    SharedId { node: String },
    /// A node's config is refused (step 3).
    #[error("nodes.{node}: {error}")]
    Node { node: String, error: ConfigError },
    /// `at` is the edge; `end` says whether the node is where the edge starts or ends.
    #[error("{at}: {end} an unknown node {node}")]
    UnknownNode {
        at: String,
        end: EdgeEnd,
        node: String,
    },
    #[error("{at}: {node} has no output {port}")]
    NoOutput {
        at: String,
        node: String,
        port: String,
    },
    #[error("{at}: {node} has no input {port}")]
    NoInput {
        at: String,
        node: String,
        port: String,
    },
    /// The types of an edge's two ends do not fit.
    #[error(
        "{at}: {}.{} ({}) does not fit {}.{} ({})",
        .from.node, .from.port, .from_type.name(), .to.node, .to.port, .to_type.name()
    )]
    NoFit {
        at: String,
        from: Endpoint,
        from_type: PortType,
        to: Endpoint,
        to_type: PortType,
    },
    /// A read field driven by a port without its scope (ADR 0040 §1).
    #[error(
        "nodes.{node}.{scope}: required when in.{field} is wired (the keys it may \
         read, as downstream/<link>/**)"
    )]
    NoScope {
        node: String,
        field: &'static str,
        scope: &'static str,
    },
    /// Holds the loop, from a node back to it (step 5).
    #[error("edges: cycle {} (only a delay node may close a loop)", .cycle.join(" → "))]
    Cycle { cycle: Vec<String> },
    /// A node's script does not compile (step 6); the error names its field.
    #[error("nodes.{node}.{error}")]
    Script { node: String, error: ConfigError },
    /// `maxperm` below what a command sink needs (step 7): the code and the name, as a code
    /// read as a name (2 for write) misleads.
    #[error(
        "permissions.maxperm: {} ({}) < {} ({}) needed by nodes.{node} ({ty}); \
         the codes are 0 none, 1 list, 2 read, 3 write, or give the name",
        .maxperm.code(), .maxperm.name(), .need.code(), .need.name()
    )]
    MaxPerm {
        maxperm: Perm,
        need: Perm,
        node: String,
        ty: String,
    },
    /// A `publish` inside a custom block used more than once (ADR 0040 §3).
    #[error(
        "nodes.{node}.node: {name} is published by {other} too (a custom block \
         with a publish can be used once)"
    )]
    PublishedTwice {
        node: String,
        name: String,
        other: String,
    },
    #[error("nodes: window.max_samples total {total} > {MAX_WINDOW_SAMPLES}")]
    WindowSamples { total: u64 },

    // ----- the host's checks (`engine`) -----
    /// A `wasm` node's config, or its artifact, is refused; the error names its field.
    #[error("nodes.{node}.{error}")]
    Wasm { node: String, error: ConfigError },
    /// A source's scope is none; `param` is the config key (`key_scope`, …).
    #[error("nodes.{node}.{param}: {error}")]
    Scope {
        node: String,
        param: &'static str,
        error: ScopeError,
    },
    /// A source names a key outside this site's sections (security review FLOW-1) and outside
    /// those and `sys` of another site (ADR 0075, amendment 2026-12-23).
    #[error(
        "nodes.{node}.{param}: a source reads this site's downstream, dataflows or storage \
         (wy/{site}/downstream/…), or those or sys of a site below, not {full}"
    )]
    SourceOutside {
        node: String,
        param: &'static str,
        site: String,
        full: String,
    },
    /// A source names a site that is not below this broker; holds the full key.
    #[error("nodes.{node}.{param}: {full} is not on this site or a site below this broker")]
    SourceNotBelow {
        node: String,
        param: &'static str,
        full: String,
    },

    // ----- progress steps (ADR 0076) -----
    /// A step's id or pipeline, a reference to a step, or a second `run` of a pipeline.
    #[error(transparent)]
    Steps(#[from] crate::progress::StepError),

    // ----- table editors (ADR 0077) -----
    /// A table editor's `table` names no table variable it may change.
    #[error(transparent)]
    Edits(#[from] crate::edits::EditError),

    /// A field refused by its typed decoder ([`Record`]) where no variant above says it.
    #[error(transparent)]
    Field(DecodeError),
}

/// A field refused by a typed decoder, as the variant that has said it so far: the texts of
/// the hand reads stay (`nodes: expected a map`, `version: expected a non-negative integer
/// (…)`).
impl DefError {
    /// `wrong` for a value of another type ([`crate::decode::wrong_type`]); any other fault
    /// of the decoder as it is.
    fn typed(e: DecodeError, wrong: Self) -> Self {
        if crate::decode::wrong_type(&e) {
            wrong
        } else {
            Self::Field(e)
        }
    }
}

impl From<DecodeError> for DefError {
    fn from(e: DecodeError) -> Self {
        let at = e.path.clone();
        match e.fault {
            Fault::Type("a map") => Self::NotMap { at },
            Fault::Type("a list") => Self::NotArray { at },
            Fault::Type("text") => Self::NotText { at },
            Fault::Missing => Self::RequiredText { at },
            Fault::Int(error) => Self::NotUint { at, error },
            Fault::Type("a number") => Self::NotUint {
                at,
                error: IntError::NotANumber,
            },
            _ => Self::Field(e),
        }
    }
}

/// Why a command target on another site is refused (spec 06 step 7, ADR 0075).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BelowError {
    /// The flow's `maxperm` is below `config`: only a config flow reaches a site below.
    #[error("a target on another site needs permissions.maxperm config (ADR 0075)")]
    NeedsConfig,
    /// The site is not one this broker reaches below it (or it is no site at all).
    #[error("not a site below this broker")]
    NotBelow,
    /// Not an exact `wy/<site>/{sys,downstream,storage}/…/~act/<a>` or `…/~set`, and not an
    /// action in `dataflows`.
    #[error(
        "on a site below, only an action or a set of sys, downstream or storage \
         (wy/<site>/<section>/…/~act/<a>, …/~set) or an action of dataflows, as an exact key"
    )]
    NotAnAction,
    /// A target in `dataflows` of a site below that is not `deploy` (amendment 2026-12-23) or
    /// `start`, `stop`, `reload` or `remove` of one flow (amendment 2026-12-21).
    #[error(
        "on a site below, a flow only deploys a flow (wy/<site>/dataflows/~act/deploy) or \
         starts, stops, reloads or removes one (wy/<site>/dataflows/<id>/~act/<a>); it never \
         rolls back or triggers one"
    )]
    NotAFlowAction,
}

pub type Result<T> = core::result::Result<T, DefError>;

impl DefError {
    fn not_map(at: impl Into<String>) -> Self {
        Self::NotMap { at: at.into() }
    }

    fn not_bool(at: impl Into<String>) -> Self {
        Self::NotBool { at: at.into() }
    }

    fn required_text(at: impl Into<String>) -> Self {
        Self::RequiredText { at: at.into() }
    }

    fn unknown_field(at: impl Into<String>) -> Self {
        Self::UnknownField { at: at.into() }
    }

    fn node_id(at: impl Into<String>) -> Self {
        Self::NodeId { at: at.into() }
    }

    fn too_many_nodes(at: impl Into<String>, count: usize) -> Self {
        Self::Nodes {
            at: at.into(),
            count,
        }
    }

    fn too_many_edges(at: impl Into<String>, count: usize) -> Self {
        Self::Edges {
            at: at.into(),
            count,
        }
    }
}

pub type Map = BTreeMap<String, Value>;

wyrm_core::name_enum! {
    /// What a full queue does with the next sample (`policy.overflow`).
    pub enum Overflow as "overflow" {
        DropOldest => "drop_oldest",
        DropNewest => "drop_newest",
        Block => "block",
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Policy {
    pub overflow: Overflow,
    pub queue: usize,
    pub state_flush: Duration,
    pub backoff_max: Duration,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            overflow: Overflow::DropOldest,
            queue: 64,
            state_flush: Duration::from_secs(30),
            backoff_max: Duration::from_secs(60),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeDef {
    pub ty: String,
    /// The node's own keys (without `type`/`placement`).
    pub cfg: Map,
    /// CRC32C of `type` + canonical CBOR of `cfg`: unchanged nodes keep state.
    pub hash: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub node: String,
    pub port: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edge {
    pub from: Endpoint,
    pub to: Endpoint,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlowDef {
    pub id: String,
    pub version: u64,
    pub enabled: bool,
    pub description: Option<String>,
    /// The nodes that run: the instances of custom blocks are replaced by their inner nodes
    /// (`<instance>/<inner>`).
    pub nodes: BTreeMap<String, NodeDef>,
    pub edges: Vec<Edge>,
    /// Where each edge of `edges` was written, for the compiler's messages (`edges[3]`,
    /// `blocks.avg.edges[0] in a1`).
    pub edge_at: Vec<String>,
    /// The instances of custom blocks: instance id (`a1`, `a1/inner`) → block name.
    pub instances: BTreeMap<String, String>,
    /// The `repeat` nodes (ADR 0076 §1): each one's inner block, placed once in `nodes` and
    /// `edges` as a model under `<repeat>/`, so every check of the compiler (and the deploy
    /// proofs) covers it. The model never runs: the runtime starts one copy per row.
    pub repeats: BTreeMap<String, RepeatDef>,
    pub policy: Policy,
    pub maxperm: Perm,
    /// As received (CBOR map), for `~def` and storage.
    pub raw: Value,
}

/// The inner block of a `repeat` node, as its model sits in [`FlowDef::nodes`] (ADR 0076 §1).
/// Ids and endpoints are relative to the repeat (`<inner>`, `b1/<inner>`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RepeatDef {
    /// The custom block it repeats.
    pub block: String,
    /// The model's nodes.
    pub nodes: Vec<String>,
    /// The model's edges.
    pub edges: Vec<Edge>,
    /// Each input of the block a repeat may give (a read-only one is none): the plain inner
    /// inputs it feeds.
    pub inputs: BTreeMap<String, Vec<Endpoint>>,
    /// Each output of the block: the plain inner output it repeats, in the block's order.
    pub outputs: Vec<(String, Endpoint)>,
    /// The inputs a column of the row gives: input → column. Every other input is shared by
    /// all instances (`shared.<input>` on the repeat).
    pub columns: BTreeMap<String, String>,
}

impl FlowDef {
    /// Each `publish` node with its decoded config ([`nodes::PublishCfg`]); a node whose config
    /// does not decode is left out (the compiler refused it at step 3).
    pub fn publishes(&self) -> impl Iterator<Item = (&String, nodes::PublishCfg)> {
        self.nodes
            .iter()
            .filter(|(_, n)| n.ty == "publish")
            .filter_map(|(id, n)| Some((id, nodes::PublishCfg::of(&n.cfg).ok()?)))
    }

    /// The repeat whose model holds `node` (a node id or a step's full name), if any.
    pub fn repeat_of(&self, node: &str) -> Option<&str> {
        self.repeats
            .keys()
            .find(|r| {
                node.strip_prefix(r.as_str())
                    .is_some_and(|x| x.starts_with('/'))
            })
            .map(String::as_str)
    }

    /// The nodes a run starts at once: every node but the models of the repeats.
    pub fn running(&self) -> impl Iterator<Item = (&String, &NodeDef)> {
        self.nodes
            .iter()
            .filter(|(id, _)| self.repeat_of(id).is_none())
    }
}

/// The node type that runs one copy of a custom block per row of a table (ADR 0076 §1).
pub const REPEAT: &str = crate::repeat::TYPE;

/// The type prefix of an instance of a custom block: `block:<name>`.
pub const BLOCK_PREFIX: &str = "block:";
/// Custom blocks of one definition at most.
pub const MAX_BLOCKS: usize = 64;
/// Inputs, and outputs, of one custom block at most.
pub const MAX_BLOCK_PORTS: usize = 64;
/// Inner inputs one input of a custom block feeds at most.
pub const MAX_BLOCK_FANOUT: usize = 16;
/// A custom block inside a custom block inside …: this deep at most.
pub const MAX_BLOCK_DEPTH: usize = 4;
/// Instances of other custom blocks inside one custom block at most.
pub const MAX_BLOCK_INSTANCES: usize = 64;
/// Edges of one flow at most, with the custom blocks expanded (spec 06 step 8). A definition
/// is compiled for `validate` and `preview` at level `read`, so the whole expansion is charged
/// against [`MAX_NODES`] and this limit while it is made: a block that multiplies (instances in
/// instances, an input that fans out at every level) is refused after bounded work.
pub const MAX_EDGES: usize = 4 * MAX_NODES;

/// A node as written: its type and its own keys.
type RawNode = (String, Map);

/// One input of a custom block: a field of every instance.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockInput {
    pub name: String,
    /// The inner inputs it feeds.
    pub to: Vec<Endpoint>,
    /// Its constant when an instance gives none.
    pub default: Option<Value>,
    /// Read-only (`read_only: true`, ADR 0076 §1): only the block itself gives the inner
    /// inputs it names a value (inner wires, a `map` block, `default`); a wire, a repeat's
    /// column, a shared input or an instance's constant from outside is refused.
    pub read_only: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockOutput {
    pub name: String,
    /// The inner output it repeats.
    pub from: Endpoint,
}

/// A custom block: a sub-flow with named inputs and outputs.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockDef {
    pub description: Option<String>,
    pub inputs: Vec<BlockInput>,
    pub outputs: Vec<BlockOutput>,
    nodes: BTreeMap<String, RawNode>,
    edges: Vec<Edge>,
}

/// Total `window.max_samples` allowed per flow.
pub const MAX_WINDOW_SAMPLES: u64 = 100_000;
/// Nodes of one flow at most (spec 06 step 8): each is a task and an inbox at run time, in a
/// deployed flow and in a preview alike (ADR 0038 §5).
pub const MAX_NODES: usize = 1000;

fn as_map<'a>(v: &'a Value, path: &str) -> Result<&'a Map> {
    match v {
        Value::Map(m) => Ok(m),
        _ => Err(DefError::not_map(path)),
    }
}

fn uint(v: &Value, path: &str) -> Result<u64> {
    match v.to_int() {
        Ok(n) => Ok(n),
        Err(error) => Err(DefError::NotUint {
            at: path.into(),
            error,
        }),
    }
}

fn perm(v: &Value, path: &str) -> Result<Perm> {
    match v {
        Value::Str(s) => Perm::from_name(s).ok_or_else(|| DefError::UnknownPerm {
            at: path.into(),
            name: s.clone(),
        }),
        v => Perm::try_from(u8::try_from(uint(v, path)?).unwrap_or(u8::MAX))
            .map_err(|_| DefError::PermRange { at: path.into() }),
    }
}

fn node_id_ok(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn endpoint(s: &str, path: &str) -> Result<Endpoint> {
    match s.split_once('.') {
        Some((node, port)) if !node.is_empty() && !port.is_empty() => Ok(Endpoint {
            node: node.to_owned(),
            port: port.to_owned(),
        }),
        _ => Err(DefError::EndpointText {
            at: path.into(),
            got: s.into(),
        }),
    }
}

/// `nodes`: `{<id>: {type, …config}}`. A node's config is what its map holds but `type` and
/// `placement`, as it is (its hash keeps a node's state on a hot swap).
fn parse_nodes(v: Option<Value>, at: &str) -> Result<BTreeMap<String, RawNode>> {
    let mut nodes = BTreeMap::new();
    let Some(v) = v else { return Ok(nodes) };
    for (nid, nv) in Record::at(at, v)?.rest() {
        let path = format!("{at}.{nid}");
        if nid.contains('/') {
            return Err(DefError::node_id(path));
        }
        let mut r = Record::at(path.clone(), nv)?;
        let ty = r
            .present("type")
            .and_then(|t| item::<String>("", t).ok())
            .ok_or_else(|| DefError::required_text(format!("{path}.type")))?;
        if let Some(p) = r.present("placement") {
            if item::<String>("", p).ok().as_deref() != Some("local") {
                return Err(DefError::Placement { at: path });
            }
        }
        nodes.insert(nid, (ty, r.rest()));
    }
    Ok(nodes)
}

/// `edges`: `[[from, to], …]`; more than [`MAX_EDGES`] are refused before one is read.
fn parse_edges(v: Option<Value>, at: &str) -> Result<Vec<Edge>> {
    let Some(ev) = v else { return Ok(Vec::new()) };
    let count = list_len(&ev);
    if count > MAX_EDGES {
        return Err(DefError::too_many_edges(at, count));
    }
    let items = list(at, ev, |path, e| Ok((path, e)))?;
    let mut edges = Vec::with_capacity(items.len());
    for (path, e) in items {
        // `[from, to]`: two ends, each a text
        let ends: Option<[Value; 2]> = match e {
            Value::Array(pair) => pair.try_into().ok(),
            _ => None,
        };
        let Some(ends) = ends else {
            return Err(DefError::EdgeNotPair { at: path });
        };
        let [Some(a), Some(b)] = ends.map(item_text) else {
            return Err(DefError::EdgeNotText { at: path });
        };
        edges.push(Edge {
            from: endpoint(&a, &path)?,
            to: endpoint(&b, &path)?,
        });
    }
    Ok(edges)
}

/// Entries of one `layout` at most (spec 06 0.2.26).
pub const MAX_LAYOUT: usize = 16_384;
/// The longest key of a `layout`, bytes.
pub const MAX_LAYOUT_KEY: usize = 256;

/// `layout`: `{<key>: [a, b]}` (spec 06 0.2.5, 0.2.26). A key is a node id, or an editor's
/// own key `<node>~<name>~<rest>` (`~` cannot be in a node id; the Studio editor keeps a
/// block's pin choices as `<node>~pin~<field>`). The engine reads none of it: a key need not
/// name a node the flow has. It is bounded, as it is stored with every version.
fn check_layout(v: Option<Value>, at: &str) -> Result<()> {
    let Some(l) = v else { return Ok(()) };
    let l = Record::at(at, l)?.rest();
    if l.len() > MAX_LAYOUT {
        return Err(DefError::LayoutEntries {
            at: at.into(),
            entries: l.len(),
        });
    }
    for (n, xy) in &l {
        if n.len() > MAX_LAYOUT_KEY {
            return Err(DefError::LayoutKey {
                at: at.into(),
                len: n.len(),
            });
        }
        match xy {
            Value::Array(a)
                if a.len() == 2 && a.iter().all(|v| v.as_f64().is_some_and(f64::is_finite)) => {}
            _ => {
                return Err(DefError::LayoutPoint {
                    at: format!("{at}.{n}"),
                })
            }
        }
    }
    Ok(())
}

/// An optional text field as it is there (`null` is no text).
fn text(v: Option<Value>, at: &str) -> Result<Option<String>> {
    Ok(v.map(|v| item::<String>(at, v)).transpose()?)
}

/// One custom block of `blocks` (ADR 0040 §3): its shape, and that its inputs, outputs and
/// edges name inner nodes it has. The inner nodes' types and ports are checked where the
/// block is used.
pub fn parse_block(name: &str, v: &Value) -> Result<BlockDef> {
    block_of(name, v.clone())
}

wyrm_core::name_enum! {
    /// The fields of a definition (`~def`); another name is refused.
    enum DefField as "definition field" without codec {
        Id => "id",
        Version => "version",
        Enabled => "enabled",
        Description => "description",
        Nodes => "nodes",
        Edges => "edges",
        Policy => "policy",
        Permissions => "permissions",
        Layout => "layout",
        Blocks => "blocks",
    }
}

wyrm_core::name_enum! {
    /// The fields of a custom block (`blocks.<name>`).
    enum BlockField as "block field" without codec {
        Description => "description",
        Inputs => "inputs",
        Outputs => "outputs",
        Nodes => "nodes",
        Edges => "edges",
        Layout => "layout",
    }
}

wyrm_core::name_enum! {
    /// The fields of one input of a custom block.
    enum BlockInputField as "block input field" without codec {
        Name => "name",
        To => "to",
        Default => "default",
        Description => "description",
        ReadOnly => "read_only",
    }
}

wyrm_core::name_enum! {
    /// The fields of one output of a custom block.
    enum BlockOutputField as "block output field" without codec {
        Name => "name",
        From => "from",
        Description => "description",
    }
}

/// [`parse_block`] of a block taken out of its definition.
fn block_of(name: &str, v: Value) -> Result<BlockDef> {
    let at = format!("blocks.{name}");
    if !node_id_ok(name) {
        return Err(DefError::BlockName { at });
    }
    let m = as_map(&v, &at)?;
    if let Some(k) = m.keys().find(|k| BlockField::from_name(k).is_none()) {
        return Err(DefError::unknown_field(format!("{at}.{k}")));
    }
    let mut r = Record::at(at.clone(), v)?;
    let nodes = parse_nodes(r.present("nodes"), &format!("{at}.nodes"))?;
    for id in nodes.keys() {
        if !node_id_ok(id) {
            return Err(DefError::node_id(format!("{at}.nodes.{id}")));
        }
    }
    if nodes.len() > MAX_NODES {
        return Err(DefError::too_many_nodes(format!("{at}.nodes"), nodes.len()));
    }
    let uses = nodes
        .values()
        .filter(|(ty, _)| ty.starts_with(BLOCK_PREFIX))
        .count();
    if uses > MAX_BLOCK_INSTANCES {
        return Err(DefError::Instances {
            at: format!("{at}.nodes"),
            count: uses,
        });
    }
    let edges = parse_edges(r.present("edges"), &format!("{at}.edges"))?;
    if edges.len() > MAX_EDGES {
        return Err(DefError::too_many_edges(format!("{at}.edges"), edges.len()));
    }
    check_layout(r.present("layout"), &format!("{at}.layout"))?;
    let block = BlockShape {
        name,
        at: &at,
        nodes: &nodes,
    };
    for (i, e) in edges.iter().enumerate() {
        block.inner(&e.from, &format!("{at}.edges[{i}]"))?;
        block.inner(&e.to, &format!("{at}.edges[{i}]"))?;
    }
    let inputs = block.block_inputs(r.present("inputs"))?;
    let outputs = block.block_outputs(r.present("outputs"), &inputs)?;
    Ok(BlockDef {
        description: text(r.present("description"), &format!("{at}.description"))?,
        inputs,
        outputs,
        nodes,
        edges,
    })
}

/// A custom block being read: its name, its path in `~def` and its inner nodes.
struct BlockShape<'a> {
    name: &'a str,
    at: &'a str,
    nodes: &'a BTreeMap<String, RawNode>,
}

impl<'a> BlockShape<'a> {
    /// That an endpoint names an inner node of the block.
    fn inner(&self, e: &Endpoint, path: &str) -> Result<()> {
        if self.nodes.contains_key(&e.node) {
            Ok(())
        } else {
            Err(DefError::NoInnerNode {
                at: path.into(),
                block: self.name.into(),
                node: e.node.clone(),
            })
        }
    }

    /// `inputs` or `outputs` (`key`, the list `v`): lists, so an editor draws them in their
    /// order. Each item with its name, the rest of its fields and its path; a field it does
    /// not take (`known`) is refused.
    fn ports(
        &self,
        key: &str,
        v: Option<Value>,
        known: &[&str],
    ) -> Result<Vec<(String, Record, String)>> {
        let at = self.at;
        let Some(v) = v else { return Ok(Vec::new()) };
        let items = list(&format!("{at}.{key}"), v, |path, item| Ok((path, item)))?;
        if items.len() > MAX_BLOCK_PORTS {
            return Err(DefError::BlockPorts {
                at: format!("{at}.{key}"),
            });
        }
        let mut out: Vec<(String, Record, String)> = Vec::new();
        for (path, item) in items {
            if let Some(k) = as_map(&item, &path)?
                .keys()
                .find(|k| !known.contains(&k.as_str()))
            {
                return Err(DefError::unknown_field(format!("{path}.{k}")));
            }
            let mut pm = Record::at(path.clone(), item)?;
            let pname = pm
                .present("name")
                .and_then(|n| item_text(n).filter(|n| node_id_ok(n)))
                .ok_or_else(|| DefError::PortName { at: path.clone() })?;
            if out.iter().any(|(n, _, _)| *n == pname) {
                return Err(DefError::PortTwice {
                    at: path,
                    name: pname,
                });
            }
            text(pm.present("description"), &format!("{path}.description"))?;
            out.push((pname, pm, path));
        }
        Ok(out)
    }

    /// `inputs`: each one's name, the inner inputs it feeds and its default.
    fn block_inputs(&self, v: Option<Value>) -> Result<Vec<BlockInput>> {
        let mut inputs = Vec::new();
        for (pname, mut pm, path) in self.ports("inputs", v, BlockInputField::NAMES)? {
            let to_at = format!("{path}.to");
            let many = |n: usize| n > 0 && n <= MAX_BLOCK_FANOUT;
            // one inner input as text, or a list of them
            let to: Vec<String> = match pm.present("to") {
                None => return Err(DefError::InnerInputs { at: to_at }),
                Some(v) => match item::<String>("", v.clone()) {
                    Ok(one) => vec![one],
                    Err(_) => match item::<Vec<String>>("", v) {
                        Ok(all) if many(all.len()) => all,
                        Err(DecodeError {
                            fault: Fault::Item { .. },
                            ..
                        }) => return Err(DefError::InnerInput { at: to_at }),
                        _ => return Err(DefError::InnerInputs { at: to_at }),
                    },
                },
            };
            let to = to
                .iter()
                .map(|x| endpoint(x, &to_at))
                .collect::<Result<Vec<_>>>()?;
            for t in &to {
                self.inner(t, &to_at)?;
            }
            // read-only (ADR 0076 §1): absent or `null` is false
            let read_only_at = format!("{path}.read_only");
            let read_only = match pm.any("read_only") {
                None => false,
                Some(b) => item::<bool>(&read_only_at, b)
                    .map_err(|e| DefError::typed(e, DefError::not_bool(read_only_at.clone())))?,
            };
            inputs.push(BlockInput {
                name: pname,
                to,
                default: pm.any("default"),
                read_only,
            });
        }
        Ok(inputs)
    }

    /// `outputs`: each one's name and the inner output it comes from; no name of an input.
    fn block_outputs(&self, v: Option<Value>, inputs: &[BlockInput]) -> Result<Vec<BlockOutput>> {
        let mut outputs = Vec::new();
        for (pname, mut pm, path) in self.ports("outputs", v, BlockOutputField::NAMES)? {
            if inputs.iter().any(|i| i.name == pname) {
                return Err(DefError::OutputIsInput {
                    at: path,
                    name: pname,
                });
            }
            let from_at = format!("{path}.from");
            let from = pm
                .present("from")
                .and_then(item_text)
                .ok_or(DefError::OutputFrom { at: path })?;
            let from = endpoint(&from, &from_at)?;
            self.inner(&from, &from_at)?;
            outputs.push(BlockOutput { name: pname, from });
        }
        Ok(outputs)
    }
}

/// How many items the list `v` holds; 0 for any other value.
fn list_len(v: &Value) -> usize {
    match v {
        Value::Array(a) => a.len(),
        _ => 0,
    }
}

/// `v` as a text; `None` for any other value.
fn item_text(v: Value) -> Option<String> {
    item::<String>("", v).ok()
}

impl BlockDef {
    /// Whether its input `input` is read-only (ADR 0076 §1).
    pub fn read_only(&self, input: &str) -> bool {
        self.inputs.iter().any(|i| i.read_only && i.name == input)
    }

    /// The names of the custom blocks its inner nodes are instances of.
    pub fn uses(&self) -> BTreeSet<String> {
        self.nodes
            .values()
            .filter_map(|(ty, _)| ty.strip_prefix(BLOCK_PREFIX))
            .map(str::to_owned)
            .collect()
    }
}

/// An instance of a custom block, while the definition is expanded.
struct Instance {
    block: String,
    inputs: BTreeMap<String, Vec<Endpoint>>,
    outputs: BTreeMap<String, Endpoint>,
    /// Its block's read-only inputs: no edge from outside feeds them (ADR 0076 §1).
    read_only: BTreeSet<String>,
    /// Made once per item (`each`): its inputs feed every copy `<instance>/<n>`, and no edge
    /// reads from it (each copy has outputs of its own).
    each: bool,
}

/// Replaces the instances of custom blocks by their inner nodes.
struct Expander<'a> {
    blocks: &'a BTreeMap<String, BlockDef>,
    nodes: BTreeMap<String, RawNode>,
    /// The `repeat` nodes met, with full ids: their endpoints resolved after the expansion.
    repeats: Vec<(String, RepeatDef)>,
    /// Every edge as written, with full node ids, and where it was written.
    edges: Vec<(Edge, String)>,
    instances: BTreeMap<String, Instance>,
    /// The `repeat`s whose models the expansion is inside: an instance there takes no `each`.
    in_repeat: Vec<String>,
    /// What one instance of a block places, by block ([`Expander::charge`]).
    charges: BTreeMap<String, usize>,
    /// The work done: one step per node or instance placed, per edge written, per edge
    /// resolved, per step of a walk to a plain output and per call of the walk to plain
    /// inputs. The limits bound it; the tests check that a refusal stays within them
    /// (`a_refused_expansion_takes_bounded_steps`), which a wall clock cannot.
    steps: std::cell::Cell<u64>,
}

/// No custom block holds itself, directly or through others: checked on the definitions,
/// before anything is expanded. The error names the loop.
fn check_no_recursion(blocks: &BTreeMap<String, BlockDef>) -> Result<()> {
    fn visit<'a>(
        name: &'a str,
        blocks: &'a BTreeMap<String, BlockDef>,
        path: &mut Vec<&'a str>,
        done: &mut BTreeSet<&'a str>,
    ) -> Result<()> {
        if done.contains(name) {
            return Ok(());
        }
        if let Some(pos) = path.iter().position(|p| *p == name) {
            let mut lap: Vec<String> = path[pos..].iter().map(|p| (*p).to_owned()).collect();
            lap.push(name.to_owned());
            return Err(DefError::InItself {
                block: name.to_owned(),
                lap,
            });
        }
        let Some(def) = blocks.get(name) else {
            return Ok(()); // an unknown block is reported where it is used
        };
        path.push(name);
        for (ty, _) in def.nodes.values() {
            if let Some(used) = ty.strip_prefix(BLOCK_PREFIX) {
                if let Some((used, _)) = blocks.get_key_value(used) {
                    visit(used, blocks, path, done)?;
                }
            }
        }
        path.pop();
        done.insert(name);
        Ok(())
    }
    let mut done = BTreeSet::new();
    for name in blocks.keys() {
        visit(name, blocks, &mut Vec::new(), &mut done)?;
    }
    Ok(())
}

/// No input of a custom block forwards into a read-only input of a custom block inside it
/// (ADR 0076 §1): that would give the inner block a value from outside it. Checked on the
/// definitions, so a block that no flow places yet is refused too. An edge into one is refused
/// where it is resolved ([`Expander::targets`]).
fn check_read_only(blocks: &BTreeMap<String, BlockDef>) -> Result<()> {
    for (name, b) in blocks {
        for i in &b.inputs {
            for t in &i.to {
                let Some(inner) = b
                    .nodes
                    .get(&t.node)
                    .and_then(|(ty, _)| ty.strip_prefix(BLOCK_PREFIX))
                else {
                    continue;
                };
                if blocks.get(inner).is_some_and(|d| d.read_only(&t.port)) {
                    return Err(DefError::ReadOnlyInput {
                        at: format!("blocks.{name}.inputs.{}.to", i.name),
                        block: inner.to_owned(),
                        input: t.port.clone(),
                    });
                }
            }
        }
    }
    Ok(())
}

impl<'a> Expander<'a> {
    fn new(blocks: &'a BTreeMap<String, BlockDef>) -> Self {
        Self {
            blocks,
            nodes: BTreeMap::new(),
            repeats: Vec::new(),
            edges: Vec::new(),
            instances: BTreeMap::new(),
            in_repeat: Vec::new(),
            charges: BTreeMap::new(),
            steps: std::cell::Cell::new(0),
        }
    }

    fn step(&self) {
        self.steps.set(self.steps.get().saturating_add(1));
    }

    /// The definition's nodes and edges with every instance replaced by its inner nodes:
    /// the plain edges, and where each was written.
    fn run(
        &mut self,
        top: BTreeMap<String, RawNode>,
        top_edges: &[Edge],
    ) -> Result<(Vec<Edge>, Vec<String>)> {
        self.graph("", top, top_edges, "edges", 0, None)?;
        let (mut edges, mut edge_at) = (Vec::new(), Vec::new());
        for (e, at) in &self.edges {
            self.step();
            let from = self.source(&e.from, at)?;
            let mut to = Vec::new();
            self.targets(&e.to, at, &mut to, MAX_EDGES - edges.len())?;
            for to in to {
                edges.push(Edge {
                    from: from.clone(),
                    to,
                });
                edge_at.push(at.clone());
            }
        }
        self.resolve_repeats()?;
        Ok((edges, edge_at))
    }

    /// The endpoints of each repeat's inputs and outputs as plain inner ones, relative to the
    /// repeat (a custom block inside the repeated block is inlined like any other).
    fn resolve_repeats(&mut self) -> Result<()> {
        let mut repeats = std::mem::take(&mut self.repeats);
        for (path, r) in &mut repeats {
            let at = format!("nodes.{path}");
            let inside = format!("{path}/");
            let rel = |e: Endpoint| Endpoint {
                node: e.node.strip_prefix(&inside).unwrap_or(&e.node).to_owned(),
                port: e.port,
            };
            for to in r.inputs.values_mut() {
                let mut plain = Vec::new();
                for t in std::mem::take(to) {
                    self.targets(&t, &at, &mut plain, MAX_EDGES)?;
                }
                *to = plain.into_iter().map(rel).collect();
            }
            for (_, from) in &mut r.outputs {
                *from = rel(self.source(from, &at)?);
            }
        }
        self.repeats = repeats;
        Ok(())
    }

    /// The nodes and edges of one level: the definition itself (`prefix` empty) or the
    /// inside of the instance `prefix` (`a1/`).
    fn graph(
        &mut self,
        prefix: &str,
        nodes: BTreeMap<String, RawNode>,
        edges: &[Edge],
        edges_at: &str,
        depth: usize,
        copy_of: Option<&str>,
    ) -> Result<()> {
        let within = |e: &Endpoint| Endpoint {
            node: format!("{prefix}{}", e.node),
            port: e.port.clone(),
        };
        for (id, (ty, mut cfg)) in nodes {
            self.step();
            let path = format!("{prefix}{id}");
            // every node and every instance, at every depth, is charged against the limit
            // while the definition is expanded: a block that multiplies stops here
            if self.nodes.len() + self.instances.len() >= MAX_NODES {
                return Err(DefError::ExpandedNodes);
            }
            if ty == REPEAT {
                self.repeat(path, cfg, depth, copy_of)?;
                continue;
            }
            let Some(name) = ty.strip_prefix(BLOCK_PREFIX) else {
                // inside a copy of an instance with `each`: its item fills the command path
                if let Some(it) = copy_of {
                    crate::each::decode::fill(&ty, &mut cfg, it);
                }
                self.nodes.insert(path, (ty, cfg));
                continue;
            };
            let blocks = self.blocks;
            let def = blocks.get(name).ok_or_else(|| DefError::UnknownBlock {
                node: path.clone(),
                block: name.to_owned(),
            })?;
            if depth >= MAX_BLOCK_DEPTH {
                return Err(DefError::TooDeep {
                    node: path,
                    block: name.to_owned(),
                });
            }
            if let Some(k) = cfg
                .keys()
                .find(|k| *k != "values" && *k != crate::each::KEY)
            {
                return Err(DefError::InstanceField {
                    node: path,
                    field: k.clone(),
                });
            }
            let mut rec = Record::of(cfg);
            let values = match rec.present("values") {
                None => Map::new(),
                Some(v) => item::<Map>("", v).map_err(|e| {
                    DefError::typed(e, DefError::InstanceValues { node: path.clone() })
                })?,
            };
            match rec.present(crate::each::KEY) {
                None => self.instance(&path, name, def, values, depth, copy_of)?,
                Some(each) => {
                    let refuse = |error| DefError::Each {
                        node: path.clone(),
                        error,
                    };
                    let each = crate::each::decode::parse(&each).map_err(refuse)?;
                    // `{item}` inside a copy names its item: a second list would name two
                    if copy_of.is_some() {
                        return Err(refuse(crate::each::EachError::Nested));
                    }
                    self.each(&path, name, def, values, each, depth)?;
                }
            }
        }
        if self.edges.len() + edges.len() > MAX_EDGES {
            return Err(DefError::ExpandedEdges);
        }
        for (i, e) in edges.iter().enumerate() {
            self.step();
            let at = if prefix.is_empty() {
                format!("{edges_at}[{i}]")
            } else {
                format!("{edges_at}[{i}] in {}", prefix.trim_end_matches('/'))
            };
            self.edges.push((
                Edge {
                    from: within(&e.from),
                    to: within(&e.to),
                },
                at,
            ));
        }
        Ok(())
    }

    /// One instance of the custom block `name` at `path` with the constants `values`: its
    /// inner nodes under `<path>/`, inside a copy of `each` when `copy_of` (its item) is there.
    fn instance(
        &mut self,
        path: &str,
        name: &str,
        def: &'a BlockDef,
        values: Map,
        depth: usize,
        copy_of: Option<&str>,
    ) -> Result<()> {
        let path = path.to_owned();
        check_values(&path, name, def, &values)?;
        // an input's constant becomes the constant of every inner input it feeds
        let mut inner = def.nodes.clone();
        for input in &def.inputs {
            let constant = values
                .get(&input.name)
                .filter(|v| **v != Value::Null)
                .or(input.default.as_ref());
            let Some(v) = constant else { continue };
            for t in &input.to {
                constant_into(&mut inner, t, v).map_err(|error| DefError::Constant {
                    node: path.clone(),
                    input: input.name.clone(),
                    error,
                })?;
            }
        }
        let inside = format!("{path}/");
        let full = |e: &Endpoint| Endpoint {
            node: format!("{inside}{}", e.node),
            port: e.port.clone(),
        };
        self.instances.insert(
            path.clone(),
            Instance {
                block: name.to_owned(),
                inputs: def
                    .inputs
                    .iter()
                    .map(|i| (i.name.clone(), i.to.iter().map(full).collect()))
                    .collect(),
                outputs: def
                    .outputs
                    .iter()
                    .map(|o| (o.name.clone(), full(&o.from)))
                    .collect(),
                read_only: def
                    .inputs
                    .iter()
                    .filter(|i| i.read_only)
                    .map(|i| i.name.clone())
                    .collect(),
                each: false,
            },
        );
        self.graph(
            &inside,
            inner,
            &def.edges,
            &format!("blocks.{name}.edges"),
            depth + 1,
            copy_of,
        )
    }

    /// An instance with `each` (ADR 0076 amendment 2026-12-21): one copy `<path>/<n>` per
    /// item, each an instance with the constants `values` (and the item for `each.input`),
    /// whose command paths the item fills. `<path>` itself is an instance whose inputs feed
    /// every copy; nothing reads from it.
    fn each(
        &mut self,
        path: &str,
        name: &str,
        def: &'a BlockDef,
        values: Map,
        each: crate::each::Each,
        depth: usize,
    ) -> Result<()> {
        use crate::each::EachError;
        let refuse = |error| DefError::Each {
            node: path.to_owned(),
            error,
        };
        // the constants as written are checked once, under the instance's own id
        check_values(path, name, def, &values)?;
        // a list whose copies cannot fit in step 8's node bound is refused before any is made
        let need = each.items.len().saturating_mul(self.charge(name));
        if (self.nodes.len() + self.instances.len())
            .saturating_add(need)
            .saturating_add(1)
            > MAX_NODES
        {
            return Err(DefError::ExpandedNodes);
        }
        if let Some(repeat) = self.in_repeat.last() {
            return Err(refuse(EachError::InRepeat {
                repeat: repeat.clone(),
            }));
        }
        if let Some(input) = &each.input {
            let block = name.to_owned();
            if def.inputs.iter().all(|i| i.name != *input) {
                return Err(refuse(EachError::NoInput {
                    block,
                    input: input.clone(),
                }));
            }
            if def.read_only(input) {
                return Err(refuse(EachError::ReadOnly {
                    block,
                    input: input.clone(),
                }));
            }
            if values.contains_key(input) {
                return Err(refuse(EachError::InValues {
                    input: input.clone(),
                }));
            }
        }
        let copies: Vec<String> = (0..each.items.len())
            .map(|n| format!("{path}/{n}"))
            .collect();
        self.instances.insert(
            path.to_owned(),
            Instance {
                block: name.to_owned(),
                inputs: def
                    .inputs
                    .iter()
                    .map(|i| {
                        let to = copies
                            .iter()
                            .map(|c| Endpoint {
                                node: c.clone(),
                                port: i.name.clone(),
                            })
                            .collect();
                        (i.name.clone(), to)
                    })
                    .collect(),
                outputs: BTreeMap::new(),
                read_only: def
                    .inputs
                    .iter()
                    .filter(|i| i.read_only)
                    .map(|i| i.name.clone())
                    .collect(),
                each: true,
            },
        );
        for (copy, it) in copies.iter().zip(&each.items) {
            self.step();
            // every copy is charged against the node bound, as every instance is
            if self.nodes.len() + self.instances.len() >= MAX_NODES {
                return Err(DefError::ExpandedNodes);
            }
            let mut values = values.clone();
            if let Some(input) = &each.input {
                values.insert(input.clone(), Value::Str(it.clone()));
            }
            self.instance(copy, name, def, values, depth, Some(it))?;
        }
        Ok(())
    }

    /// How many nodes and instances one instance of the block `name` places, itself included:
    /// what it is charged against step 8's node bound. Remembered per block, so a block used
    /// many times is walked once; a block holds no loop ([`check_no_recursion`]), and an
    /// unknown block counts 1 (it is refused where it is placed).
    fn charge(&mut self, name: &str) -> usize {
        if let Some(n) = self.charges.get(name) {
            return *n;
        }
        let blocks = self.blocks;
        let Some(def) = blocks.get(name) else {
            return 1;
        };
        let mut n: usize = 1;
        for (ty, cfg) in def.nodes.values() {
            self.step();
            let one = if let Some(inner) = ty.strip_prefix(BLOCK_PREFIX) {
                self.charge(inner)
            } else if ty == REPEAT {
                // the repeat node and its model, which is the block's inside
                crate::repeat::decode::block(cfg).map_or(1, |b| self.charge(b))
            } else {
                1
            };
            n = n.saturating_add(one);
        }
        self.charges.insert(name.to_owned(), n);
        n
    }

    /// A `repeat` node at `path`: the node itself, and its block once as the model under
    /// `<path>/`, with the constants of its `values` (ADR 0076 §1).
    /// Inside a copy of `each`, its item (`copy_of`) fills the model's command paths too.
    fn repeat(
        &mut self,
        path: String,
        cfg: Map,
        depth: usize,
        copy_of: Option<&str>,
    ) -> Result<()> {
        use crate::repeat::decode;
        let blocks = self.blocks;
        let name = decode::block(&cfg)
            .ok_or_else(|| DefError::RepeatBlock { node: path.clone() })?
            .to_owned();
        let def = blocks.get(&name).ok_or_else(|| DefError::UnknownBlock {
            node: path.clone(),
            block: name.clone(),
        })?;
        if depth >= MAX_BLOCK_DEPTH {
            return Err(DefError::TooDeep {
                node: path,
                block: name,
            });
        }
        // a field of the wrong type is refused at step 3 with the node's other fields
        let columns = decode::columns(&cfg).unwrap_or_default();
        if let Some(k) = columns
            .keys()
            .find(|k| def.inputs.iter().all(|i| i.name != **k))
        {
            return Err(DefError::RepeatColumn {
                node: path,
                block: name,
                input: k.clone(),
            });
        }
        if let Some(k) = columns.keys().find(|k| def.read_only(k)) {
            return Err(DefError::ReadOnlyInput {
                at: format!("nodes.{path}.columns.{k}"),
                block: name,
                input: k.clone(),
            });
        }
        let values = decode::values(&cfg)
            .ok()
            .flatten()
            .cloned()
            .unwrap_or_default();
        if let Some(k) = values
            .keys()
            .find(|k| def.inputs.iter().all(|i| i.name != **k))
        {
            return Err(DefError::NoBlockInput {
                node: path,
                block: name,
                input: k.clone(),
            });
        }
        if let Some(k) = values.keys().find(|k| def.read_only(k)) {
            return Err(DefError::ReadOnlyInput {
                at: format!("nodes.{path}.values.{k}"),
                block: name,
                input: k.clone(),
            });
        }
        let mut inner = def.nodes.clone();
        for input in &def.inputs {
            let constant = values
                .get(&input.name)
                .filter(|v| **v != Value::Null)
                .or(input.default.as_ref());
            let Some(v) = constant else { continue };
            for t in &input.to {
                constant_into(&mut inner, t, v).map_err(|error| DefError::Constant {
                    node: path.clone(),
                    input: input.name.clone(),
                    error,
                })?;
            }
        }
        let inside = format!("{path}/");
        let full = |e: &Endpoint| Endpoint {
            node: format!("{inside}{}", e.node),
            port: e.port.clone(),
        };
        self.repeats.push((
            path.clone(),
            RepeatDef {
                block: name.clone(),
                nodes: Vec::new(),
                edges: Vec::new(),
                // a read-only input takes nothing from the repeat: no column, no shared input
                inputs: def
                    .inputs
                    .iter()
                    .filter(|i| !i.read_only)
                    .map(|i| (i.name.clone(), i.to.iter().map(full).collect()))
                    .collect(),
                outputs: def
                    .outputs
                    .iter()
                    .map(|o| (o.name.clone(), full(&o.from)))
                    .collect(),
                columns,
            },
        ));
        self.nodes.insert(path.clone(), (REPEAT.to_owned(), cfg));
        self.in_repeat.push(path);
        let placed = self.graph(
            &inside,
            inner,
            &def.edges,
            &format!("blocks.{name}.edges"),
            depth + 1,
            copy_of,
        );
        self.in_repeat.pop();
        placed
    }

    /// The plain output an edge from `e` reads: an instance's output is the inner output
    /// it repeats; an instance's input is the echo of the first inner input it feeds.
    fn source(&self, e: &Endpoint, at: &str) -> Result<Endpoint> {
        let mut e = e.clone();
        // every step goes one level in: the depth bounds the walk
        for _ in 0..=2 * MAX_BLOCK_DEPTH {
            self.step();
            let Some(inst) = self.instances.get(&e.node) else {
                return Ok(e);
            };
            // each copy has its outputs: an edge reads one copy's (`<instance>/<n>.<port>`)
            if inst.each {
                return Err(DefError::EachOutput {
                    at: at.into(),
                    node: e.node,
                    port: e.port,
                });
            }
            if let Some(o) = inst.outputs.get(&e.port) {
                e = o.clone();
            } else if let Some(t) = inst.inputs.get(&e.port).and_then(|to| to.first()) {
                if self.instances.contains_key(&t.node) {
                    e = t.clone();
                } else {
                    let ty = self.nodes.get(&t.node).map_or("", |(ty, _)| ty.as_str());
                    return Ok(Endpoint {
                        node: t.node.clone(),
                        port: crate::catalog::echo_of(ty, &t.port),
                    });
                }
            } else {
                return Err(DefError::InstanceOutput {
                    at: at.into(),
                    node: e.node,
                    block: inst.block.clone(),
                    port: e.port,
                });
            }
        }
        Err(DefError::Walk { at: at.into() })
    }

    /// The plain inputs an edge into `e` feeds, added to `out`. `room`: how many edges the
    /// flow may still get; an input that fans out at every level stops when it is used up.
    fn targets(&self, e: &Endpoint, at: &str, out: &mut Vec<Endpoint>, room: usize) -> Result<()> {
        self.step();
        let Some(inst) = self.instances.get(&e.node) else {
            if out.len() >= room {
                return Err(DefError::ExpandedEdges);
            }
            out.push(e.clone());
            return Ok(());
        };
        let to = inst
            .inputs
            .get(&e.port)
            .ok_or_else(|| DefError::InstanceInput {
                at: at.into(),
                node: e.node.clone(),
                block: inst.block.clone(),
                port: e.port.clone(),
            })?;
        // an edge into an instance's input is written outside the instance
        if inst.read_only.contains(&e.port) {
            return Err(DefError::ReadOnlyInput {
                at: at.into(),
                block: inst.block.clone(),
                input: e.port.clone(),
            });
        }
        for t in to {
            self.targets(t, at, out, room)?;
        }
        Ok(())
    }
}

/// The constants `values` of the instance `path` of block `name`: each one an input of the
/// block, none a read-only one.
fn check_values(path: &str, name: &str, def: &BlockDef, values: &Map) -> Result<()> {
    if let Some(k) = values
        .keys()
        .find(|k| def.inputs.iter().all(|i| i.name != **k))
    {
        return Err(DefError::NoBlockInput {
            node: path.to_owned(),
            block: name.to_owned(),
            input: k.clone(),
        });
    }
    if let Some(k) = values.keys().find(|k| def.read_only(k)) {
        return Err(DefError::ReadOnlyInput {
            at: format!("nodes.{path}.values.{k}"),
            block: name.to_owned(),
            input: k.clone(),
        });
    }
    Ok(())
}

/// Why a constant of a custom block's input does not go into an inner input.
#[derive(Debug, thiserror::Error)]
pub enum ConstantError {
    /// Holds the inner node.
    #[error("no inner node {0}")]
    NoInner(String),
    /// The inner node's `key` (`values`, `args`) is there and is no map.
    #[error("{node}.{key}: expected a map")]
    NotMap { node: String, key: String },
    #[error("{node}.{port} takes no constant: wire the input instead")]
    TakesNone { node: String, port: String },
}

/// Gives the inner input `t` the constant `v`: an instance's own constant (`values`), a
/// parameter's config, an operand's constant (`values`, spec 06 0.2.19), an argument of an
/// `invoke`, a variable's `value`.
fn constant_into(
    inner: &mut BTreeMap<String, RawNode>,
    t: &Endpoint,
    v: &Value,
) -> core::result::Result<(), ConstantError> {
    use crate::catalog::ConstAt;
    let Some((ty, cfg)) = inner.get_mut(&t.node) else {
        return Err(ConstantError::NoInner(t.node.clone()));
    };
    let mut put = |key: &str, name: &str| match cfg
        .entry(key.to_owned())
        .or_insert_with(|| Value::Map(Map::new()))
    {
        Value::Map(m) => {
            m.insert(name.to_owned(), v.clone());
            Ok(())
        }
        _ => Err(ConstantError::NotMap {
            node: t.node.clone(),
            key: key.to_owned(),
        }),
    };
    if ty.starts_with(BLOCK_PREFIX) {
        return put("values", &t.port);
    }
    match crate::catalog::const_at(ty, &t.port) {
        Some(ConstAt::Param(p)) => {
            cfg.insert(p.to_owned(), v.clone());
            Ok(())
        }
        Some(ConstAt::Operand) => put("values", &t.port),
        Some(ConstAt::Arg(a)) => put("args", &a),
        None => Err(ConstantError::TakesNone {
            node: t.node.clone(),
            port: t.port.clone(),
        }),
    }
}

/// What a definition says of itself before it is parsed: the flow it is for and its version.
/// A field of the wrong type is `None` here; [`parse`] refuses it.
#[derive(Debug, Default)]
pub struct Head {
    pub id: Option<String>,
    pub version: Option<u64>,
}

impl Head {
    /// The head of `v`: of a draft that does not compile (its error is shown on the flow it
    /// names), of a stored version.
    pub fn of(v: &Value) -> Self {
        let Ok(mut r) = Record::new(v.clone()) else {
            return Self::default();
        };
        Self {
            id: r.opt("id").ok().flatten(),
            version: r.opt("version").ok().flatten(),
        }
    }
}

/// The definition `v` as version `version`; `None` when it is no map.
pub fn with_version(v: Value, version: u64) -> Option<Value> {
    let mut m = Record::new(v).ok()?.rest();
    m.insert("version".into(), Value::UInt(version));
    Some(Value::Map(m))
}

/// Step 1: schema. Returns the typed definition, with its custom blocks expanded.
pub fn parse(v: &Value) -> Result<FlowDef> {
    let m = as_map(v, "~def")?;
    if let Some(k) = m.keys().find(|k| DefField::from_name(k).is_none()) {
        return Err(DefError::unknown_field(k));
    }
    // each field as it is there: a `null` is a value of the wrong type, as before
    let mut r = Record::of(m.clone());
    let id = r
        .present("id")
        .and_then(item_text)
        .ok_or_else(|| DefError::required_text("id"))?;
    wyrm_core::keyspace::validate_segment(&id).map_err(|error| DefError::Id { error })?;
    let version = match r.present("version") {
        None => 0,
        Some(v) => item::<u64>("version", v)?,
    };
    let enabled = match r.present("enabled") {
        None => true,
        Some(v) => item::<bool>("enabled", v).map_err(|e| DefError::typed(e, DefError::Enabled))?,
    };
    let description = text(r.present("description"), "description")?;
    // Where an editor draws each node (spec 06 0.2.5): `{<node>: [x, y]}`.
    // Not part of a node, so moving one keeps its state on a hot swap.
    check_layout(r.present("layout"), "layout")?;
    let mut blocks = BTreeMap::new();
    if let Some(bv) = r.present("blocks") {
        let bm = Record::at("blocks", bv)?.rest();
        if bm.len() > MAX_BLOCKS {
            return Err(DefError::Blocks);
        }
        for (name, def) in bm {
            let block = block_of(&name, def)?;
            blocks.insert(name, block);
        }
    }
    check_no_recursion(&blocks)?;
    check_read_only(&blocks)?;
    let top = parse_nodes(r.present("nodes"), "nodes")?;
    // step 8's limits, taken here already: nothing is expanded beyond them
    if top.len() > MAX_NODES {
        return Err(DefError::too_many_nodes("nodes", top.len()));
    }
    let top_edges = parse_edges(r.present("edges"), "edges")?;
    if top_edges.len() > MAX_EDGES {
        return Err(DefError::too_many_edges("edges", top_edges.len()));
    }
    let mut x = Expander::new(&blocks);
    let (edges, edge_at) = x.run(top, &top_edges)?;
    // `{item}` is filled inside the copies of `each`; one left anywhere is refused
    for (id, (ty, cfg)) in &x.nodes {
        if let Some(target) = nodes::command_target(ty, cfg) {
            if target.contains(crate::each::ITEM) {
                return Err(DefError::Unexpanded {
                    node: id.clone(),
                    target,
                });
            }
        }
    }
    let repeats = models(std::mem::take(&mut x.repeats), &x.nodes, &edges)?;
    let instances = x
        .instances
        .iter()
        .map(|(id, i)| (id.clone(), i.block.clone()))
        .collect();
    let nodes = x
        .nodes
        .into_iter()
        .map(|(nid, (ty, cfg))| {
            let mut bytes = ty.as_bytes().to_vec();
            bytes.extend(wyrm_core::codec::value_to_vec(&Value::Map(cfg.clone())));
            let hash = crc32c::crc32c(&bytes);
            (nid, NodeDef { ty, cfg, hash })
        })
        .collect();
    let policy = parse_policy(r.present("policy"))?;
    let maxperm = parse_permissions(r.present("permissions"))?;
    Ok(FlowDef {
        id,
        version,
        enabled,
        description,
        nodes,
        edges,
        edge_at,
        instances,
        repeats,
        policy,
        maxperm,
        raw: v.clone(),
    })
}

/// Each repeat with its model's nodes and edges (relative to it); a node that cannot run once
/// per row inside a model is refused.
fn models(
    found: Vec<(String, RepeatDef)>,
    nodes: &BTreeMap<String, RawNode>,
    edges: &[Edge],
) -> Result<BTreeMap<String, RepeatDef>> {
    let mut out = BTreeMap::new();
    for (path, mut r) in found {
        let inside = format!("{path}/");
        for (id, (ty, _)) in nodes.range(inside.clone()..) {
            let Some(rel) = id.strip_prefix(&inside) else {
                break;
            };
            if crate::repeat::NotRepeated::from_name(ty).is_some() {
                return Err(DefError::InRepeat {
                    node: path.clone(),
                    inner: id.clone(),
                    ty: ty.clone(),
                });
            }
            r.nodes.push(rel.to_owned());
        }
        r.edges = edges
            .iter()
            .filter_map(|e| {
                Some(Edge {
                    from: Endpoint {
                        node: e.from.node.strip_prefix(&inside)?.to_owned(),
                        port: e.from.port.clone(),
                    },
                    to: Endpoint {
                        node: e.to.node.strip_prefix(&inside)?.to_owned(),
                        port: e.to.port.clone(),
                    },
                })
            })
            .collect();
        out.insert(path, r);
    }
    Ok(out)
}

/// `policy` (spec 06): how a flow queues samples, flushes its state and restarts.
fn parse_policy(v: Option<Value>) -> Result<Policy> {
    let mut policy = Policy::default();
    let Some(pv) = v else { return Ok(policy) };
    let mut r = Record::at("policy", pv)?;
    if let Some(v) = r.present("overflow") {
        policy.overflow = item_text(v)
            .and_then(|s| Overflow::from_name(&s))
            .ok_or_else(|| DefError::Overflow {
                at: "policy.overflow".into(),
            })?;
    }
    if let Some(v) = r.present("queue") {
        let q = item::<usize>("policy.queue", v)?;
        if !(1..=65_536).contains(&q) {
            return Err(DefError::Queue {
                at: "policy.queue".into(),
            });
        }
        policy.queue = q;
    }
    if let Some(v) = r.present("state_flush_s") {
        policy.state_flush = Duration::from_secs(item::<u64>("policy.state_flush_s", v)?.max(1));
    }
    if let Some(v) = r.present("restart") {
        let mut restart = Record::at("policy.restart", v)?;
        if let Some(b) = restart.present("backoff_max_s") {
            policy.backoff_max =
                Duration::from_secs(item::<u64>("policy.restart.backoff_max_s", b)?.max(1));
        }
    }
    no_rest(r, "policy")?;
    Ok(policy)
}

/// A name of the map at `at` that no field took is refused.
fn no_rest(r: Record, at: &str) -> Result<()> {
    match r.rest().into_keys().next() {
        Some(k) => Err(DefError::unknown_field(format!("{at}.{k}"))),
        None => Ok(()),
    }
}

/// `permissions` (spec 06): the most a flow may do. `config` only for actions on sites below
/// the broker that runs it, which the engine checks with the sites it reaches (ADR 0075).
fn parse_permissions(v: Option<Value>) -> Result<Perm> {
    let Some(pv) = v else { return Ok(Perm::Read) };
    let mut r = Record::at("permissions", pv)?;
    let maxperm = match r.present("maxperm") {
        None => Perm::Read,
        Some(v) => perm(&v, "permissions.maxperm")?,
    };
    // a `token` of an older definition is left, never read
    r.present("token");
    no_rest(r, "permissions")?;
    Ok(maxperm)
}

/// Steps 2–8. Returns the port map of every node.
pub fn check(def: &FlowDef) -> Result<BTreeMap<String, Ports>> {
    // 2. ids
    // an inner node of a custom block has the id `<instance>/<inner>`
    for id in def.nodes.keys().chain(def.instances.keys()) {
        if !id.split('/').all(node_id_ok) {
            return Err(DefError::node_id(format!("nodes.{id}")));
        }
    }
    if let Some(id) = def.instances.keys().find(|i| def.nodes.contains_key(*i)) {
        return Err(DefError::SharedId { node: id.clone() });
    }
    // 3. types and configs
    let mut ports = BTreeMap::new();
    for (id, n) in &def.nodes {
        let mut p = nodes::ports(&n.ty, &n.cfg).map_err(|error| DefError::Node {
            node: id.clone(),
            error,
        })?;
        if let Some(r) = def.repeats.get(id) {
            p.inputs.extend(crate::repeat::shared_inputs(r));
        }
        ports.insert(id.clone(), p);
    }
    // 4. edges → existing ports, compatible types
    for (i, e) in def.edges.iter().enumerate() {
        let path = def
            .edge_at
            .get(i)
            .cloned()
            .unwrap_or_else(|| format!("edges[{i}]"));
        let from = ports
            .get(&e.from.node)
            .ok_or_else(|| DefError::UnknownNode {
                at: path.clone(),
                end: EdgeEnd::From,
                node: e.from.node.clone(),
            })?;
        let to = ports.get(&e.to.node).ok_or_else(|| DefError::UnknownNode {
            at: path.clone(),
            end: EdgeEnd::Into,
            node: e.to.node.clone(),
        })?;
        let ft = from
            .output(&e.from.port)
            .ok_or_else(|| DefError::NoOutput {
                at: path.clone(),
                node: e.from.node.clone(),
                port: e.from.port.clone(),
            })?;
        let tt = to.input(&e.to.port).ok_or_else(|| DefError::NoInput {
            at: path.clone(),
            node: e.to.node.clone(),
            port: e.to.port.clone(),
        })?;
        if !ft.fits(tt) {
            return Err(DefError::NoFit {
                at: path,
                from: e.from.clone(),
                from_type: ft,
                to: e.to.clone(),
                to_type: tt,
            });
        }
    }
    // 4a. a read field that a port drives needs its scope (ADR 0040 §1)
    for e in &def.edges {
        let Some(n) = def.nodes.get(&e.to.node) else {
            continue;
        };
        for &(field, scope) in nodes::read_fields(&n.ty) {
            if e.to.port == format!("in.{field}") && !n.cfg.contains_key(scope) {
                return Err(DefError::NoScope {
                    node: e.to.node.clone(),
                    field,
                    scope,
                });
            }
        }
    }
    // 5. acyclic, except through `delay`; a step reference links too (ADR 0076)
    let links = crate::progress::cycle_links(def);
    let mut adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (from, to) in &links {
        if def.nodes.get(to).is_some_and(|n| n.ty == "delay") {
            continue;
        }
        adj.entry(from.as_str()).or_default().push(to.as_str());
    }
    let mut done = BTreeSet::new();
    for start in adj.keys() {
        let mut path = Vec::new();
        if let Some(cycle) = find_cycle(start, &adj, &mut path, &mut done) {
            let cycle = cycle
                .iter()
                .map(|n| crate::progress::shown(n).to_owned())
                .collect();
            return Err(DefError::Cycle { cycle });
        }
    }
    // 6. rhai compiles (expression, filter)
    for (id, n) in &def.nodes {
        nodes::check_script(&n.ty, &n.cfg).map_err(|error| DefError::Script {
            node: id.clone(),
            error,
        })?;
    }
    // 7. maxperm covers every command sink
    for (id, n) in &def.nodes {
        if let Some(need) = nodes::needs_perm(&n.ty) {
            if def.maxperm < need {
                return Err(DefError::MaxPerm {
                    maxperm: def.maxperm,
                    need,
                    node: id.clone(),
                    ty: n.ty.clone(),
                });
            }
        }
    }
    // 7b. `config` only for actions on sites below the broker (ADR 0075): such a target is
    // named by its full key; the engine checks its site, its shape and that it is below
    if def.maxperm >= Perm::Config
        && !def
            .nodes
            .values()
            .filter_map(|n| nodes::command_target(&n.ty, &n.cfg))
            .any(|k| k.starts_with("wy/"))
    {
        return Err(DefError::MaxPermConfig);
    }
    // 7a. a `publish` inside a custom block has one name in every instance (ADR 0040 §3)
    let mut published: BTreeMap<String, &str> = BTreeMap::new();
    for (id, p) in def.publishes() {
        if let Some(other) = published.insert(p.node.clone(), id) {
            if id.contains('/') || other.contains('/') {
                return Err(DefError::PublishedTwice {
                    node: id.clone(),
                    name: p.node,
                    other: other.to_owned(),
                });
            }
        }
    }
    // 7c. progress steps: unique names, references to steps, one `run` per pipeline (ADR 0076)
    crate::progress::check(def)?;
    // 7d. table editors: each names a table variable of the flow (ADR 0077)
    crate::edits::check(def)?;
    // 8. memory limits
    if def.nodes.len() > MAX_NODES {
        return Err(DefError::too_many_nodes("nodes", def.nodes.len()));
    }
    let samples: u64 = def
        .nodes
        .values()
        .filter(|n| n.ty == "window")
        .map(|n| nodes::max_samples(&n.cfg).unwrap_or(u64::MAX))
        .fold(0u64, u64::saturating_add);
    if samples > MAX_WINDOW_SAMPLES {
        return Err(DefError::WindowSamples { total: samples });
    }
    let _ = PortType::Any;
    Ok(ports)
}

fn find_cycle<'a>(
    n: &'a str,
    adj: &BTreeMap<&'a str, Vec<&'a str>>,
    path: &mut Vec<&'a str>,
    done: &mut BTreeSet<&'a str>,
) -> Option<Vec<String>> {
    if done.contains(n) {
        return None;
    }
    if let Some(pos) = path.iter().position(|p| *p == n) {
        let mut c: Vec<String> = path[pos..].iter().map(|s| (*s).to_owned()).collect();
        c.push(n.to_owned());
        return Some(c);
    }
    path.push(n);
    for next in adj.get(n).map(Vec::as_slice).unwrap_or_default() {
        if let Some(c) = find_cycle(next, adj, path, done) {
            return Some(c);
        }
    }
    path.pop();
    done.insert(n);
    None
}

/// Parse and check in one step.
pub fn compile(v: &Value) -> Result<(FlowDef, BTreeMap<String, Ports>)> {
    let def = parse(v)?;
    let ports = check(&def)?;
    Ok((def, ports))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A constant for an inner node that is not there (the compiler checks the node first, so
    /// only this function says it). Audit T7: the text it had as a `String`.
    #[test]
    fn a_constant_for_no_inner_node_keeps_its_text() {
        let mut inner = BTreeMap::new();
        let to = Endpoint {
            node: "gone".into(),
            port: "in".into(),
        };
        let e = constant_into(&mut inner, &to, &Value::UInt(1)).map_err(|e| e.to_string());
        assert_eq!(e, Err("no inner node gone".to_owned()));
    }

    fn map_of(kv: Vec<(String, Value)>) -> Value {
        Value::Map(kv.into_iter().collect())
    }

    fn node_of(ty: &str) -> Value {
        map_of(vec![("type".into(), Value::from(ty))])
    }

    /// `blocks` and the top nodes and edges expanded as `parse` does, and the steps it took.
    fn expand_counted(
        blocks: Vec<(String, Value)>,
        top: Vec<(String, Value)>,
        edges: Vec<(String, String)>,
    ) -> (Result<usize>, u64) {
        let blocks: BTreeMap<String, BlockDef> = blocks
            .iter()
            .map(|(n, b)| (n.clone(), parse_block(n, b).unwrap()))
            .collect();
        let top = parse_nodes(Some(map_of(top)), "nodes").unwrap();
        let edges = Value::Array(
            edges
                .into_iter()
                .map(|(a, b)| Value::Array(vec![Value::Str(a), Value::Str(b)]))
                .collect(),
        );
        let edges = parse_edges(Some(edges.clone()), "edges").unwrap();
        let mut x = Expander::new(&blocks);
        let r = x.run(top, &edges).map(|(e, _)| e.len());
        (r, x.steps.get())
    }

    /// Issue #160: a refusal is judged by the steps of the expansion, not by a wall clock (a
    /// loop of the compiler that allocated nothing would be bounded by no other check). The
    /// largest definition the limits allow takes `unit` steps; a block that multiplies, by
    /// its nodes (64⁴) or by an input that fans out at every level (16⁴ edges per wire), is
    /// refused within a few units, never after its expansion.
    #[test]
    fn a_refused_expansion_takes_bounded_steps() {
        // the unit: 4 instances of a chain of 240 `not` (960 nodes, 956 edges)
        let chain = map_of(vec![
            (
                "nodes".into(),
                map_of(
                    (0..240)
                        .map(|k| (format!("n{k}"), node_of("not")))
                        .collect(),
                ),
            ),
            (
                "edges".into(),
                Value::Array(
                    (0..239)
                        .map(|k| {
                            Value::Array(vec![
                                Value::Str(format!("n{k}.out")),
                                Value::Str(format!("n{}.in", k + 1)),
                            ])
                        })
                        .collect(),
                ),
            ),
        ]);
        let uses = (0..4)
            .map(|k| (format!("u{k}"), node_of("block:big")))
            .collect();
        let (r, unit) = expand_counted(vec![("big".into(), chain)], uses, vec![]);
        assert_eq!(r.unwrap(), 956);
        assert!(unit > 1900, "{unit}");
        let bound = 2 * unit;
        // instances in instances: each block holds 64 of the one below
        let mut blocks = vec![(
            "b1".to_owned(),
            map_of(vec![(
                "nodes".into(),
                map_of(vec![("n".into(), node_of("not"))]),
            )]),
        )];
        for i in 2..=4 {
            let inner = (0..64)
                .map(|k| (format!("i{k}"), node_of(&format!("block:b{}", i - 1))))
                .collect();
            blocks.push((
                format!("b{i}"),
                map_of(vec![("nodes".into(), map_of(inner))]),
            ));
        }
        let (r, steps) = expand_counted(blocks, vec![("u".into(), node_of("block:b4"))], vec![]);
        assert!(matches!(r, Err(DefError::ExpandedNodes)), "{r:?}");
        assert!(
            steps < bound,
            "instances in instances: {steps} steps, unit {unit}"
        );
        // an input that fans out at every level: 16 inner inputs, 4 levels deep
        let to16 =
            |f: &dyn Fn(usize) -> String| Value::Array((0..16).map(|k| Value::Str(f(k))).collect());
        let input = |to: Value| {
            Value::Array(vec![map_of(vec![
                ("name".into(), Value::from("x")),
                ("to".into(), to),
            ])])
        };
        let hub = map_of(vec![
            ("type".into(), Value::from("hub")),
            (
                "inputs".into(),
                Value::Array((0..16).map(|k| Value::Str(format!("p{k}"))).collect()),
            ),
        ]);
        let mut fan = vec![(
            "e1".to_owned(),
            map_of(vec![
                ("nodes".into(), map_of(vec![("h".into(), hub)])),
                ("inputs".into(), input(to16(&|k| format!("h.in.p{k}")))),
            ]),
        )];
        for i in 2..=4 {
            fan.push((
                format!("e{i}"),
                map_of(vec![
                    (
                        "nodes".into(),
                        map_of(vec![("i".into(), node_of(&format!("block:e{}", i - 1)))]),
                    ),
                    ("inputs".into(), input(to16(&|_| "i.x".to_owned()))),
                ]),
            ));
        }
        let (r, steps) = expand_counted(
            fan,
            vec![
                ("v".into(), node_of("number")),
                ("u".into(), node_of("block:e4")),
            ],
            vec![("v.out".into(), "u.x".into())],
        );
        assert!(matches!(r, Err(DefError::ExpandedEdges)), "{r:?}");
        assert!(
            steps < bound,
            "an input that fans out: {steps} steps, unit {unit}"
        );
    }

    /// An edge from an instance's output that leads back to itself: the walk of
    /// [`Expander::source`] stops after its bound. The checks before it (the depth of the
    /// blocks, no block in itself) keep every definition from getting here, so only this test
    /// says it. Audit T7: the text it had as a `String`.
    #[test]
    fn a_walk_past_the_depth_keeps_its_text() {
        let blocks = BTreeMap::new();
        let a = Endpoint {
            node: "a".into(),
            port: "o".into(),
        };
        let mut x = Expander::new(&blocks);
        x.instances = BTreeMap::from([(
            "a".to_owned(),
            Instance {
                block: "b".into(),
                inputs: BTreeMap::new(),
                outputs: BTreeMap::from([("o".to_owned(), a.clone())]),
                read_only: BTreeSet::new(),
                each: false,
            },
        )]);
        let e = x.source(&a, "edges[0]").map_err(|e| e.to_string());
        assert_eq!(e, Err("edges[0]: custom blocks nest too deep".to_owned()));
    }
}
