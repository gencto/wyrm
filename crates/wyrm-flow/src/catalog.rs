//! The node types an editor offers (`dataflows/~act/node_types`): for
//! each, its category, ports and parameters, as [`crate::nodes::ports`]
//! checks them. A test keeps the two in step.
//!
//! ADR 0038: every field is also an output. A parameter `p` has an echo output `p` (its
//! effective value), an input `x` that is not a parameter's port an echo output `x` (every
//! sample it gets). A declared output keeps its name; an input's echo comes before a
//! parameter's (`latch`: input `reset` and parameter `reset`), so that parameter has none.

use crate::modes::{InvokeOn, ParamTy, QualityMode, Reset, SetOn, Trigger, WindowFn, WindowKind};
use crate::nodes::{Echo, EchoOf, PortType, Ports};
use std::collections::BTreeMap;
use wyrm_core::meta::Editor;
use wyrm_core::Value;

/// A parameter's default, typed (ADR 0038 §2): a number stays a number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Def {
    None,
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(&'static str),
    /// A list of names (`inputs`, `outputs`).
    Names(&'static [&'static str]),
}

impl Def {
    pub fn value(self) -> Option<Value> {
        Some(match self {
            Def::None => return None,
            Def::Int(i) => u64::try_from(i).map_or(Value::Int(i), Value::UInt),
            Def::Float(x) => Value::Float(x),
            Def::Bool(b) => Value::Bool(b),
            Def::Str(s) => Value::from(s),
            Def::Names(n) => texts(n),
        })
    }
}

/// One parameter of a node type.
pub struct Param {
    pub name: &'static str,
    pub ty: ParamTy,
    pub required: bool,
    pub choices: &'static [&'static str],
    pub default: Def,
    pub description: &'static str,
    /// UI hint (spec 02 `editor`).
    pub editor: Option<Editor>,
    /// The parameter that holds this field's scope (ADR 0040 §1): the field names what the
    /// node reads, and a value from its port is read only inside that scope.
    pub scope: Option<&'static str>,
    /// The label an editor shows, where the one derived from the name would be wrong (ADR
    /// 0044: `x` of `atan`, `in` of a table block).
    pub display: Option<&'static str>,
    /// What the field names, for an editor that offers the choices (ADR 0077 §5).
    pub hint: Option<Hint>,
    /// The fields of each item of a list parameter (`conditions`, `aggregates`, `rename`).
    pub items: &'static [Item],
    /// What the keys of a map parameter name (`cells`: columns).
    pub keys: Option<Hint>,
    /// What the values of a map parameter name (`repeat.columns`: columns).
    pub cells: Option<Hint>,
    /// Usual values an editor offers; any other value is taken too (`rollup.interval`).
    pub suggestions: &'static [&'static str],
}

/// What a field names (ADR 0077 §5): a hint for an editor, never a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hint {
    /// One column of the table on `of`: an input port of the block, or its parameter that
    /// names a table variable (the columns of that node's `out`).
    Column { of: &'static str },
    /// Several columns of the table on `of` (a list, or names with commas between).
    Columns { of: &'static str },
    /// A node of the same flow, of type `of_type`.
    NodeRef { of_type: &'static str },
}

impl Hint {
    /// The catalog's fields for the hint, put into `m`.
    fn put(self, m: &mut BTreeMap<String, Value>) {
        let (editor, field, v) = match self {
            Hint::Column { of } => ("column", "of", of),
            Hint::Columns { of } => ("columns", "of", of),
            Hint::NodeRef { of_type } => ("node_ref", "of_type", of_type),
        };
        m.insert("editor".into(), Value::from(editor));
        m.insert(field.into(), Value::from(v));
    }

    fn value(self) -> Value {
        let mut m = BTreeMap::new();
        self.put(&mut m);
        Value::Map(m)
    }
}

/// One field of an item of a list parameter.
pub struct Item {
    pub key: &'static str,
    pub ty: ParamTy,
    pub required: bool,
    pub hint: Option<Hint>,
    pub choices: &'static [&'static str],
    /// The item is a condition's operator: the catalog adds `groups` (the choices by the
    /// kind of value they suit) and `no_value` (those that read no `value`).
    pub operator: bool,
    pub description: &'static str,
}

pub(crate) const fn item(key: &'static str, ty: ParamTy, description: &'static str) -> Item {
    Item {
        key,
        ty,
        required: false,
        hint: None,
        choices: &[],
        operator: false,
        description,
    }
}

impl Item {
    pub(crate) const fn required(mut self) -> Self {
        self.required = true;
        self
    }

    pub(crate) const fn hint(mut self, h: Hint) -> Self {
        self.hint = Some(h);
        self
    }

    pub(crate) const fn choices(mut self, c: &'static [&'static str]) -> Self {
        self.choices = c;
        self
    }

    pub(crate) const fn operator(mut self) -> Self {
        self.operator = true;
        self
    }

    fn value(&self) -> Value {
        let mut m = BTreeMap::from([
            ("key".to_owned(), Value::from(self.key)),
            ("type".to_owned(), Value::from(self.ty.name())),
            ("required".to_owned(), Value::Bool(self.required)),
            ("description".to_owned(), Value::from(self.description)),
        ]);
        if let Some(h) = self.hint {
            h.put(&mut m);
        }
        if !self.choices.is_empty() {
            m.insert("choices".into(), texts(self.choices));
        }
        if self.operator {
            use crate::blocks::cond::{CondOp, Suits};
            let names = |keep: &dyn Fn(CondOp) -> bool| {
                Value::Array(
                    CondOp::ALL
                        .iter()
                        .filter(|op| keep(**op))
                        .map(|op| Value::from(op.name()))
                        .collect(),
                )
            };
            m.insert("no_value".into(), names(&|op| !op.takes_value()));
            m.insert(
                "groups".into(),
                Value::Map(
                    Suits::ALL
                        .iter()
                        .map(|s| (s.name().to_owned(), names(&|op| op.suits() == *s)))
                        .collect(),
                ),
            );
        }
        Value::Map(m)
    }
}

/// Ports named by a parameter (`expression` inputs `in.<name>`, `wasm`
/// ports): the parameter, the prefix of each port, the ports without it.
pub struct DynPorts {
    pub param: &'static str,
    pub prefix: &'static str,
    pub default: &'static [&'static str],
    /// The parameter is a map and its keys name the ports (`invoke.args`: each argument is a
    /// key, its value the argument's constant); else it is a list of names.
    pub keys: bool,
    /// The parameter is a list of conditions and each has the port `<prefix><n>`, `n` its
    /// place from 0 counted through the list, a group's conditions in place (ADR 0077 §3).
    pub index: bool,
}

pub struct NodeType {
    pub ty: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub inputs: &'static [&'static str],
    pub outputs: &'static [&'static str],
    pub dyn_inputs: Option<DynPorts>,
    pub dyn_outputs: Option<DynPorts>,
    pub params: &'static [Param],
}

impl NodeType {
    /// The ports of the type's conditions (`value.<n>`), where it has them beside
    /// `dyn_inputs`: a table editor with `cells` (ADR 0077 §1).
    pub fn more_inputs(&self) -> Option<DynPorts> {
        (self.ty == "table_edit_rows").then_some(CONDITION_PORTS)
    }
}

/// The ports of `conditions`: `value.<n>`.
pub(crate) const CONDITION_PORTS: DynPorts = DynPorts {
    param: "conditions",
    prefix: crate::blocks::cond::VALUE_PORT,
    default: &[],
    keys: false,
    index: true,
};

pub(crate) const fn p(name: &'static str, ty: ParamTy, description: &'static str) -> Param {
    Param {
        name,
        ty,
        required: false,
        choices: &[],
        default: Def::None,
        description,
        editor: None,
        scope: None,
        display: None,
        hint: None,
        items: &[],
        keys: None,
        cells: None,
        suggestions: &[],
    }
}

/// A parameter that names one column of the table on `of`.
pub(crate) const fn col(mut x: Param, of: &'static str) -> Param {
    x.hint = Some(Hint::Column { of });
    x
}

/// A parameter that names several columns of the table on `of`.
pub(crate) const fn cols(mut x: Param, of: &'static str) -> Param {
    x.hint = Some(Hint::Columns { of });
    x
}

/// A parameter that names a node of the flow, of type `of_type`.
pub(crate) const fn node_ref(mut x: Param, of_type: &'static str) -> Param {
    x.hint = Some(Hint::NodeRef { of_type });
    x
}

/// A list parameter with the fields of its items.
pub(crate) const fn items(mut x: Param, items: &'static [Item]) -> Param {
    x.items = items;
    x
}

/// A map parameter whose keys name what `h` says.
pub(crate) const fn keyed(mut x: Param, h: Hint) -> Param {
    x.keys = Some(h);
    x
}

/// A map parameter whose values name what `h` says.
pub(crate) const fn celled(mut x: Param, h: Hint) -> Param {
    x.cells = Some(h);
    x
}

/// A parameter with usual values to offer.
pub(crate) const fn suggest(mut x: Param, s: &'static [&'static str]) -> Param {
    x.suggestions = s;
    x
}

/// A parameter with the label an editor shows.
pub(crate) const fn dp(mut x: Param, display: &'static str) -> Param {
    x.display = Some(display);
    x
}

pub(crate) const fn sc(mut x: Param, scope: &'static str) -> Param {
    x.scope = Some(scope);
    x
}

pub(crate) const fn req(mut x: Param) -> Param {
    x.required = true;
    x
}

pub(crate) const fn pick(
    mut x: Param,
    choices: &'static [&'static str],
    default: &'static str,
) -> Param {
    x.choices = choices;
    x.default = Def::Str(default);
    x
}

pub(crate) const fn ed(mut x: Param, editor: Editor) -> Param {
    x.editor = Some(editor);
    x
}

pub(crate) const fn di(mut x: Param, d: i64) -> Param {
    x.default = Def::Int(d);
    x
}

pub(crate) const fn df(mut x: Param, d: f64) -> Param {
    x.default = Def::Float(d);
    x
}

pub(crate) const fn db(mut x: Param, d: bool) -> Param {
    x.default = Def::Bool(d);
    x
}

pub(crate) const fn ds(mut x: Param, d: &'static str) -> Param {
    x.default = Def::Str(d);
    x
}

pub(crate) const fn dl(mut x: Param, d: &'static [&'static str]) -> Param {
    x.default = Def::Names(d);
    x
}

pub(crate) const KEY: Param = sc(
    req(p(
        "key",
        ParamTy::String,
        "A point of this site: downstream/<link>/…, storage/… or wy/<site>/… (may be absent when in.key brings it).",
    )),
    "key_scope",
);

/// The key of `liveliness`: a node whose presence it reads, not a point whose value it reads.
const LIVELINESS_KEY: Param = sc(
    req(p(
        "key",
        ParamTy::String,
        "A node of this site whose presence is read (its liveliness token): downstream/<link>/…, dataflows/… or wy/<site>/… (may be absent when in.key brings it).",
    )),
    "key_scope",
);

pub(crate) const KEY_SCOPE: Param = p(
    "key_scope",
    ParamTy::String,
    "The keys in.key may name, a key expression: downstream/<link>/** (required when in.key is wired; the deployer must read all of it).",
);

/// Every node type, in the palette's order: the first sets, then the third set (ADR 0044).
pub fn types() -> impl Iterator<Item = &'static NodeType> {
    TYPES.iter().chain(crate::catalog3::TYPES.iter())
}

/// The node types of the first two sets.
pub const TYPES: &[NodeType] = &[
    NodeType {
        ty: "subscribe",
        category: "Sources",
        description: "The value of a point (its ~val) as it changes: numbers, text, any value the point has. To know whether a node is there at all, use liveliness. in.key names another point inside key_scope.",
        inputs: &["in.key"],
        outputs: &["out", "error"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[KEY, KEY_SCOPE],
    },
    NodeType {
        ty: "timer",
        category: "Sources",
        description: "A count every period.",
        inputs: &["in.period_ms"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[req(p("period_ms", ParamTy::Number, "Milliseconds between two ticks (at least 10)."))],
    },
    NodeType {
        ty: "const",
        category: "Sources",
        description: "One value, once at start.",
        inputs: &[],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[req(p("value", ParamTy::Dynamic, "The value."))],
    },
    NodeType {
        ty: "liveliness",
        category: "Sources",
        description: "Whether a node is there, not its value: true while its liveliness token is present (a link, a device or a broker that is up), false when the token goes. To read the value, use subscribe. in.key names another node inside key_scope.",
        inputs: &["in.key"],
        outputs: &["out", "error"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[LIVELINESS_KEY, KEY_SCOPE],
    },
    NodeType {
        ty: "expression",
        category: "Logic",
        description: "A rhai expression over named inputs (in.<name>).",
        inputs: &[],
        outputs: &["out"],
        dyn_inputs: Some(DynPorts {
            param: "inputs",
            prefix: "in.",
            default: &[],
            keys: false,
            index: false,
        }),
        dyn_outputs: None,
        params: &[
            req(p("inputs", ParamTy::Array, "Input names, [A-Za-z0-9_]+; each is a port in.<name> and a variable.")),
            ed(req(p("expr", ParamTy::String, "rhai, over the input names: a + b * 2")), Editor::Textarea),
            pick(p("trigger", ParamTy::String, "Calculate on any input, or once all have a value."), Trigger::NAMES, Trigger::Any.name()),
            pick(
                p("quality", ParamTy::String, "Quality of the result: the worst input's, good, or set by the script."),
                QualityMode::NAMES,
                QualityMode::Worst.name(),
            ),
        ],
    },
    NodeType {
        ty: "filter",
        category: "Logic",
        description: "Passes the samples a rhai condition over v, q, t accepts.",
        inputs: &["in"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[ed(req(p("expr", ParamTy::String, "rhai over v (value), q (quality), t (time): v > 10")), Editor::Textarea)],
    },
    NodeType {
        ty: "latch",
        category: "Logic",
        description: "Holds true after in was true, until reset.",
        inputs: &["in", "reset"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[pick(p("reset", ParamTy::String, "manual: only the reset input clears it; auto: also in going false."), Reset::NAMES, Reset::Manual.name())],
    },
    NodeType {
        ty: "delay",
        category: "Logic",
        description: "Every sample, later (also breaks a cycle).",
        inputs: &["in", "in.ms"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[req(p("ms", ParamTy::Number, "Milliseconds."))],
    },
    NodeType {
        ty: "scale",
        category: "Math",
        description: "out = k × in + b; with a range, in is first mapped from input_min…input_max to output_min…output_max.",
        inputs: &["in", "in.k", "in.b", "in.input_min", "in.input_max", "in.output_min", "in.output_max"],
        outputs: &["out", "input_out_of_range"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[
            di(p("k", ParamTy::Number, "Factor (default 1)."), 1),
            di(p("b", ParamTy::Number, "Offset (default 0)."), 0),
            di(p("input_min", ParamTy::Number, "Range from (default 0 once a range parameter is given)."), 0),
            di(p("input_max", ParamTy::Number, "Range to (default 1)."), 1),
            di(p("output_min", ParamTy::Number, "Mapped from (default 0)."), 0),
            di(p("output_max", ParamTy::Number, "Mapped to (default 100)."), 100),
        ],
    },
    NodeType {
        ty: "deadband",
        category: "Math",
        description: "Passes a value that moved by abs or pct or more (or whose quality changed).",
        inputs: &["in", "in.abs", "in.pct"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[
            p("abs", ParamTy::Number, "Absolute change (abs or pct required)."),
            p("pct", ParamTy::Number, "Change in percent of the last value passed."),
        ],
    },
    NodeType {
        ty: "window",
        category: "Math",
        description: "One value per window of time: avg, min, max, sum, count or rate.",
        inputs: &["in", "in.size_s"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[
            ed(req(p("size_s", ParamTy::Number, "Window length in seconds.")), Editor::Duration),
            pick(p("kind", ParamTy::String, "tumbling: back to back; sliding: the last size_s at each sample."), WindowKind::NAMES, WindowKind::Tumbling.name()),
            pick(p("fn", ParamTy::String, "What the window gives."), WindowFn::NAMES, WindowFn::Avg.name()),
            di(p("max_samples", ParamTy::Number, "Most samples kept, 1..100 000 (default 10 000)."), 10_000),
        ],
    },
    NodeType {
        ty: "publish",
        category: "Outputs",
        description: "Publishes in as a value of this flow: dataflows/<id>/nodes/<node>.",
        inputs: &["in"],
        outputs: &[],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[
            req(p("node", ParamTy::String, "Name of the value under the flow's nodes.")),
            p("meta", ParamTy::Map, "Its ~meta fields (unit, …)."),
        ],
    },
    NodeType {
        ty: "set",
        category: "Outputs",
        description: "Writes in to a point: when in changes (auto_run), on trigger, every interval_ms (a command: the deployer proves the right, ADR 0008).",
        inputs: &["in", "trigger", "in.interval_ms", "in.auto_run", "in.enabled"],
        outputs: &["sent", "ok", "error", "running", "last_run"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[
            req(p("path", ParamTy::String, "The point: downstream/<link>/… or storage/…")),
            pick(p("on", ParamTy::String, "With auto_run: every sample, or a changed value only."), SetOn::NAMES, SetOn::Change.name()),
            di(p("deadband", ParamTy::Number, "With on change: a smaller change is not written."), 0),
            db(p("allow_bad", ParamTy::Bool, "Write values of bad quality too."), false),
            INTERVAL_MS,
            db(p("auto_run", ParamTy::Bool, "Write when in brings a value (default true); false: only on trigger and interval_ms."), true),
            ENABLED,
            RUN_ON_START,
            STEP,
        ],
    },
    NodeType {
        ty: "invoke",
        category: "Outputs",
        description: "The action block: runs an action of a node with its arguments, on trigger, on a changed argument (auto_run), every interval_ms or when in arrives (a command: the deployer proves the right, ADR 0008).",
        inputs: &["in", "trigger", "in.interval_ms", "in.auto_run", "in.enabled"],
        outputs: &["out", "result", "sent", "ok", "error", "running", "last_run"],
        dyn_inputs: Some(DynPorts {
            param: "args",
            prefix: "arg.",
            default: &[],
            keys: true,
            index: false,
        }),
        dyn_outputs: None,
        params: &[
            req(p("path", ParamTy::String, "The node: downstream/<link>/… or storage/…")),
            req(p("action", ParamTy::String, "The action's name.")),
            p("args", ParamTy::Map, "Its arguments: each key is a field with the port arg.<name>; the value is the argument's constant until a sample replaces it (\"$in\": the last value on in)."),
            pick(p("on", ParamTy::String, "For in: every sample, a rising or falling bool, or a change."), InvokeOn::NAMES, InvokeOn::Any.name()),
            db(p("allow_bad", ParamTy::Bool, "Run on samples of bad quality too."), false),
            INTERVAL_MS,
            db(p("auto_run", ParamTy::Bool, "Run when an argument changes on its port (default false)."), false),
            ENABLED,
            RUN_ON_START,
            STEP,
        ],
    },
    NodeType {
        ty: "wasm",
        category: "WASM",
        description: "A WebAssembly component (put_artifact) with named ports.",
        inputs: &[],
        outputs: &[],
        dyn_inputs: Some(DynPorts {
            param: "inputs",
            prefix: "",
            default: &["in"],
            keys: false,
            index: false,
        }),
        dyn_outputs: Some(DynPorts {
            param: "outputs",
            prefix: "",
            default: &["out"],
            keys: false,
            index: false,
        }),
        params: &[
            req(p("artifact", ParamTy::String, "SHA-256 of the component (dataflows ▸ put_artifact).")),
            dl(p("inputs", ParamTy::Array, "Input port names (default in)."), &["in"]),
            dl(p("outputs", ParamTy::Array, "Output port names (default out)."), &["out"]),
            p("config", ParamTy::Dynamic, "Given to the component's init."),
            p("fuel", ParamTy::Number, "Instructions per call."),
            p("memory_mb", ParamTy::Number, "Memory limit."),
        ],
    },
    // ---------- logic blocks (crate::blocks, docs/flow-blocks.md) ----------
    NodeType {
        ty: "number",
        category: "Variables",
        description: "A number: sent at start, and again when in brings another.",
        inputs: &["in"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[di(p("value", ParamTy::Number, "The value at start (default 0)."), 0)],
    },
    NodeType {
        ty: "string",
        category: "Variables",
        description: "A text: sent at start, and again when in brings another.",
        inputs: &["in"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[ds(ed(p("value", ParamTy::String, "The text at start (default empty)."), Editor::Textarea), "")],
    },
    NodeType {
        ty: "bool",
        category: "Variables",
        description: "A bool: sent at start, and again when in brings another.",
        inputs: &["in"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[db(p("value", ParamTy::Bool, "The value at start (default false)."), false)],
    },
    reduce("add", "The sum of the inputs (none: 0)."),
    reduce("subtract", "The first input minus the others."),
    reduce("multiply", "The product of the inputs."),
    reduce("divide", "The first input divided by the others (a float; by 0: null)."),
    reduce("max", "The largest input."),
    reduce("min", "The smallest input."),
    NodeType {
        ty: "abs",
        category: "Math",
        description: "The absolute value of in.",
        inputs: &["in"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[],
    },
    NodeType {
        ty: "round",
        category: "Math",
        description: "in rounded to precision places (0: an integer); text: the same with at least min_precision places.",
        inputs: &["in", "in.precision", "in.min_precision"],
        outputs: &["out", "text"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[
            di(p("precision", ParamTy::Number, "Places after the point, 0…20 (default 0)."), 0),
            p("min_precision", ParamTy::Number, "Fewest places in text: trailing zeros beyond go (default: precision)."),
        ],
    },
    NodeType {
        ty: "modulo",
        category: "Math",
        description: "in divided by modulo: the whole quotient and the remainder (never negative).",
        inputs: &["in", "in.modulo"],
        outputs: &["quotient", "remainder"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[p("modulo", ParamTy::Number, "The divisor (0 or none: null).")],
    },
    NodeType {
        ty: "not",
        category: "Logic",
        description: "The opposite of in as a bool.",
        inputs: &["in"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[],
    },
    NodeType {
        ty: "if",
        category: "Logic",
        description: "then when the inputs pass op, else otherwise.",
        inputs: &["in.op", "in.then", "in.else"],
        outputs: &["out"],
        dyn_inputs: Some(ITEMS),
        dyn_outputs: None,
        params: &[
            pick(
                p("op", ParamTy::String, "= all equal; != the first equals none of the others; and / or of the inputs; > < >= <= between each input and the next; contains / starts_with / ends_with: the first as text with any of the others."),
                crate::blocks::IfOp::NAMES,
                "=",
            ),
            db(p("then", ParamTy::Dynamic, "Sent when it passes (default true)."), true),
            db(p("else", ParamTy::Dynamic, "Sent when it does not (default false)."), false),
            INPUTS,
        ],
    },
    NodeType {
        ty: "hub",
        category: "Logic",
        description: "The input that changed last: its value, its index and an event.",
        inputs: &["in.ignore_null"],
        outputs: &["out", "index", "on_change"],
        dyn_inputs: Some(ITEMS),
        dyn_outputs: None,
        params: &[db(p("ignore_null", ParamTy::Bool, "A null on an input is not passed (default true)."), true), INPUTS],
    },
    NodeType {
        ty: "stopwatch",
        category: "Logic",
        description: "Counts by step every interval while enabled; an event when it reaches modulo.",
        inputs: &["reset", "in.enabled", "in.interval", "in.step", "in.modulo", "in.loop", "in.reset_value"],
        outputs: &["out", "on_loop"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[
            db(p("enabled", ParamTy::Bool, "Counting (default false)."), false),
            df(ed(p("interval", ParamTy::Number, "Seconds between two steps, at least 0.05 (default 0.5)."), Editor::Duration), 0.5),
            di(p("step", ParamTy::Number, "Added each interval (default 1)."), 1),
            di(p("modulo", ParamTy::Number, "Above 0: the count wraps (or stops) there (default 0)."), 0),
            db(p("loop", ParamTy::Bool, "At modulo: start again from the remainder; false: stop there (default true)."), true),
            di(p("reset_value", ParamTy::Number, "The count at start and after reset (default 0)."), 0),
        ],
    },
    NodeType {
        ty: "trace",
        category: "Logic",
        description: "Writes msg and the inputs to the broker log at level trace.",
        inputs: &["in.tracing", "in.msg"],
        outputs: &[],
        dyn_inputs: Some(ITEMS),
        dyn_outputs: None,
        params: &[
            db(p("tracing", ParamTy::Bool, "Writing (default true)."), true),
            ds(p("msg", ParamTy::String, "The line's text (default trace)."), "trace"),
            INPUTS,
        ],
    },
    NodeType {
        ty: "concat",
        category: "Text",
        description: "The inputs as one text.",
        inputs: &["in.strict"],
        outputs: &["out"],
        dyn_inputs: Some(ITEMS),
        dyn_outputs: None,
        params: &[db(p("strict", ParamTy::Bool, "A missing input gives null (default false: empty text)."), false), INPUTS],
    },
    NodeType {
        ty: "length",
        category: "Text",
        description: "The characters of a text, the items of a list or the entries of a map.",
        inputs: &["in"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[],
    },
    NodeType {
        ty: "case",
        category: "Logic",
        description: "The then of the first pair whose case in matches by op; else when none does.",
        inputs: &["in", "in.op", "in.else"],
        outputs: &["out"],
        dyn_inputs: Some(ITEMS),
        dyn_outputs: None,
        params: &[
            pick(
                p("op", ParamTy::String, "How in is compared with each case: = != > < >= <= (as numbers), contains / starts_with / ends_with (as text; an empty case matches nothing); regexp: in as text has a match of the case as a pattern."),
                crate::blocks::CaseOp::NAMES,
                "=",
            ),
            p("else", ParamTy::Dynamic, "Sent when no case matches (default null)."),
            dl(
                p(
                    "inputs",
                    ParamTy::Array,
                    "Names of the variable inputs, in pairs: a case, then what it gives (default 0, 1). Give each its constant in values.",
                ),
                crate::blocks::DEFAULT_ITEMS,
            ),
        ],
    },
    // ---------- the second set of blocks (ADR 0040 §4) ----------
    NodeType {
        ty: "substring",
        category: "Text",
        description: "A part of in as text: length characters from start, or up to end.",
        inputs: &["in", "in.start", "in.length", "in.end"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[
            di(p("start", ParamTy::Number, "The first character, from 0 (default 0)."), 0),
            p("length", ParamTy::Number, "How many characters (default: to the end)."),
            p("end", ParamTy::Number, "Without length: the character after the last one; below 0 counts from the end (−1: all but the last)."),
        ],
    },
    NodeType {
        ty: "replace",
        category: "Text",
        description: "in as text with every from replaced by to (plain text, or a pattern with regexp).",
        inputs: &["in", "in.from", "in.to", "in.regexp"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[
            ds(p("from", ParamTy::String, "The text to find (empty: nothing is replaced)."), ""),
            ds(p("to", ParamTy::String, "What it becomes (default empty; taken as it is, $1 is no group)."), ""),
            db(p("regexp", ParamTy::Bool, "from is a pattern of at most 256 bytes (linear time, no backreferences); one that does not compile replaces nothing (default false)."), false),
        ],
    },
    NodeType {
        ty: "split",
        category: "Text",
        description: "in as text cut at separator: a list of texts (at most 1000).",
        inputs: &["in", "in.separator"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[ds(p("separator", ParamTy::String, "Where to cut (default a comma; empty: one item)."), ",")],
    },
    NodeType {
        ty: "join",
        category: "Text",
        description: "The items of a list as one text with separator between them.",
        inputs: &["in", "in.separator"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[ds(p("separator", ParamTy::String, "Between two items (default a comma)."), ",")],
    },
    NodeType {
        ty: "make_object",
        category: "Data",
        description: "A map of the inputs: each input's name is a key (for a map argument of an action).",
        inputs: &[],
        outputs: &["out"],
        dyn_inputs: Some(ITEMS),
        dyn_outputs: None,
        params: &[INPUTS],
    },
    NodeType {
        ty: "make_array",
        category: "Data",
        description: "A list of the inputs, in their order.",
        inputs: &[],
        outputs: &["out"],
        dyn_inputs: Some(ITEMS),
        dyn_outputs: None,
        params: &[INPUTS],
    },
    NodeType {
        ty: "get",
        category: "Data",
        description: "The value at path inside a map or a list: a.b.0 (a number is an index); null when it is not there.",
        inputs: &["in", "in.path"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[ds(p("path", ParamTy::String, "Keys and indexes joined by dots (default empty: in itself)."), "")],
    },
    NodeType {
        ty: "stats",
        category: "Math",
        description: "The numbers of a list: the smallest, the largest, the mean, the sum and how many.",
        inputs: &["in"],
        outputs: &["min", "max", "avg", "sum", "count"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[],
    },
    NodeType {
        ty: "changed",
        category: "Logic",
        description: "An event when in differs from the sample before (the first sample only starts it).",
        inputs: &["in"],
        outputs: &["on_change"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[],
    },
    NodeType {
        ty: "rising_edge",
        category: "Logic",
        description: "An event when in becomes true.",
        inputs: &["in"],
        outputs: &["on_edge"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[],
    },
    NodeType {
        ty: "falling_edge",
        category: "Logic",
        description: "An event when in becomes false after it was true.",
        inputs: &["in"],
        outputs: &["on_edge"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[],
    },
    NodeType {
        ty: "counter",
        category: "Logic",
        description: "Counts the samples on in by step; reset goes back to initial. Keeps its count across a hot swap.",
        inputs: &["in", "reset", "in.step", "in.initial"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[di(p("step", ParamTy::Number, "Added for each sample (default 1)."), 1), di(p("initial", ParamTy::Number, "The count at start and after reset (default 0)."), 0)],
    },
    NodeType {
        ty: "toggle",
        category: "Logic",
        description: "A bool that every sample on in flips; reset goes back to initial.",
        inputs: &["in", "reset", "in.initial"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[db(p("initial", ParamTy::Bool, "The value at start and after reset (default false)."), false)],
    },
    NodeType {
        ty: "sample_and_hold",
        category: "Logic",
        description: "The value in has when a sample comes on trigger; it holds it until the next.",
        inputs: &["in", "trigger"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[],
    },
    NodeType {
        ty: "select",
        category: "Logic",
        description: "The input at position index (from 0); null when there is none.",
        inputs: &["in.index"],
        outputs: &["out"],
        dyn_inputs: Some(ITEMS),
        dyn_outputs: None,
        params: &[di(p("index", ParamTy::Number, "Which input, from 0 (default 0)."), 0), INPUTS],
    },
    NodeType {
        ty: "debounce",
        category: "Logic",
        description: "The last value of in, once ms passed without another.",
        inputs: &["in", "in.ms"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[di(p("ms", ParamTy::Number, "The quiet time in milliseconds, at most 3 600 000 (default 500)."), 500)],
    },
    NodeType {
        ty: "throttle",
        category: "Logic",
        description: "At most one value of in every ms: the first at once, then the latest at the end of each period.",
        inputs: &["in", "in.ms"],
        outputs: &["out"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[di(p("ms", ParamTy::Number, "The period in milliseconds, at most 3 600 000 (default 500)."), 500)],
    },
    NodeType {
        ty: "load_value",
        category: "Sources",
        description: "One read of a point's value: at the start and when its key changes (auto_run), on trigger, every interval_ms; in.key names another point inside key_scope.",
        inputs: &["trigger", "in.key", "in.interval_ms", "in.auto_run", "in.enabled"],
        outputs: &["out", "ok", "error", "running", "last_run"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[
            KEY,
            KEY_SCOPE,
            INTERVAL_MS,
            db(p("auto_run", ParamTy::Bool, "Read at the start and when the key changes (default true)."), true),
            ENABLED,
        ],
    },
    NodeType {
        ty: "list_children",
        category: "Sources",
        description: "The children of a node as a list of rows {name, path, type, …} (at most 1000): at the start and when its path changes (auto_run), on trigger, every interval_ms; in.path names another node inside path_scope.",
        inputs: &["trigger", "in.path", "in.interval_ms", "in.auto_run", "in.enabled"],
        outputs: &["out", "ok", "error", "running", "last_run"],
        dyn_inputs: None,
        dyn_outputs: None,
        params: &[
            sc(
                req(p("path", ParamTy::String, "A node of this site: downstream/<link>/…, storage/… (may be absent when in.path brings it).")),
                "path_scope",
            ),
            p("path_scope", ParamTy::String, "The nodes in.path may name, a key expression: downstream/<link>/** (required when in.path is wired; the deployer must read all of it)."),
            INTERVAL_MS,
            db(p("auto_run", ParamTy::Bool, "List at the start and when the path changes (default true)."), true),
            ENABLED,
        ],
    },
];

pub(crate) const INTERVAL_MS: Param = di(
    p(
        "interval_ms",
        ParamTy::Number,
        "Runs every this many milliseconds, first one full period after the start; 0: off (default), else 100 … 86 400 000.",
    ),
    0,
);

const RUN_ON_START: Param = db(
    p(
        "run_on_start",
        ParamTy::Bool,
        "WARNING: true runs this command once every time the flow starts: at each deploy, hot swap, reload and broker restart (default false: a start never runs a command).",
    ),
    false,
);

/// The step a command block reports into, with no wires (ADR 0076): `sent` → running, `ok` →
/// done, `error` → failed.
pub(crate) const STEP: Param = dp(
    p(
        "step",
        ParamTy::String,
        "A step of this flow (its id) that this block reports into: sent sets it running, ok done, error failed (default: none).",
    ),
    "Step",
);

pub(crate) const ENABLED: Param = db(
    p(
        "enabled",
        ParamTy::Bool,
        "false: nothing runs it (default true).",
    ),
    true,
);

/// Variable inputs `in.<name>` of a block (default `in.0`, `in.1`).
pub(crate) const ITEMS: DynPorts = DynPorts {
    param: "inputs",
    prefix: "in.",
    default: crate::blocks::DEFAULT_ITEMS,
    keys: false,
    index: false,
};

pub(crate) const INPUTS: Param = dl(
    p(
        "inputs",
        ParamTy::Array,
        "Names of the variable inputs, [A-Za-z0-9_]+, at most 64 (default 0, 1): ports in.<name>.",
    ),
    crate::blocks::DEFAULT_ITEMS,
);

/// A block over its variable inputs with one number out.
const fn reduce(ty: &'static str, description: &'static str) -> NodeType {
    NodeType {
        ty,
        category: "Math",
        description,
        inputs: &[],
        outputs: &["out"],
        dyn_inputs: Some(ITEMS),
        dyn_outputs: None,
        params: &[INPUTS],
    }
}

fn texts(a: &[&str]) -> Value {
    Value::Array(a.iter().map(|s| Value::from(*s)).collect())
}

fn dyn_ports(d: &DynPorts) -> Value {
    let mut m = BTreeMap::from([
        ("param".to_owned(), Value::from(d.param)),
        ("prefix".to_owned(), Value::from(d.prefix)),
        ("default".to_owned(), texts(d.default)),
    ]);
    if d.keys {
        m.insert("keys".into(), Value::Bool(true));
    }
    if d.index {
        m.insert("index".into(), Value::Bool(true));
    }
    Value::Map(m)
}

/// The catalog as the action answers it: one map per type.
pub fn value() -> Value {
    Value::Array(
        types()
            .map(|t| {
                let params = t
                    .params
                    .iter()
                    .map(|x| {
                        let mut m = BTreeMap::from([
                            ("name".to_owned(), Value::from(x.name)),
                            ("type".to_owned(), Value::from(x.ty.name())),
                            ("required".to_owned(), Value::Bool(x.required)),
                            ("description".to_owned(), Value::from(x.description)),
                        ]);
                        if !x.choices.is_empty() {
                            m.insert("choices".into(), texts(x.choices));
                        }
                        if let Some(d) = x.default.value() {
                            m.insert("default".into(), d);
                        }
                        if let Some(e) = x.editor {
                            m.insert("editor".into(), Value::from(e.name()));
                        }
                        if let Some(port) = t
                            .inputs
                            .iter()
                            .find(|i| param_of_port(t, i).is_some_and(|p| p.name == x.name))
                        {
                            m.insert("port".into(), Value::from(*port));
                        }
                        if let Some(scope) = x.scope {
                            m.insert("scope".into(), Value::from(scope));
                        }
                        if let Some(d) = x.display {
                            m.insert("display".into(), Value::from(d));
                        }
                        // ADR 0077 §5: what the field names, for the editor's pickers
                        if let Some(h) = x.hint {
                            h.put(&mut m);
                        }
                        if !x.items.is_empty() {
                            m.insert(
                                "items".into(),
                                Value::Array(x.items.iter().map(Item::value).collect()),
                            );
                        }
                        if let Some(h) = x.keys {
                            m.insert("keys".into(), h.value());
                        }
                        if let Some(h) = x.cells {
                            m.insert("values".into(), h.value());
                        }
                        if !x.suggestions.is_empty() {
                            m.insert("suggestions".into(), texts(x.suggestions));
                        }
                        m.insert("echo".into(), Value::Bool(param_echo(t, x)));
                        Value::Map(m)
                    })
                    .collect();
                let mut m = BTreeMap::from([
                    ("type".to_owned(), Value::from(t.ty)),
                    ("category".to_owned(), Value::from(t.category)),
                    ("description".to_owned(), Value::from(t.description)),
                    ("inputs".to_owned(), texts(t.inputs)),
                    ("outputs".to_owned(), texts(t.outputs)),
                    ("params".to_owned(), Value::Array(params)),
                    ("port_types".to_owned(), port_types(t)),
                ]);
                if let Some(d) = &t.dyn_inputs {
                    m.insert("dyn_inputs".into(), dyn_ports(d));
                }
                if let Some(d) = &t.dyn_outputs {
                    m.insert("dyn_outputs".into(), dyn_ports(d));
                }
                if let Some(d) = t.more_inputs() {
                    m.insert("dyn_inputs_more".into(), Value::Array(vec![dyn_ports(&d)]));
                }
                if t.dyn_inputs.is_some() || t.inputs.iter().any(|i| param_of_port(t, i).is_none())
                {
                    m.insert("echo_inputs".into(), Value::Bool(true));
                }
                // spec 06 0.2.19: the operand inputs take a constant in config `values`
                if crate::blocks::takes_values(t.ty) {
                    m.insert("values".into(), Value::Bool(true));
                }
                // ADR 0040 §2: `dataflows/<id>/~act/trigger {node}` runs a node of this type
                if crate::nodes::triggerable(t.ty) {
                    m.insert("trigger".into(), Value::Bool(true));
                }
                // ADR 0077 §2: how the type works, and the role of each port that has one
                m.insert(
                    "kind".into(),
                    Value::from(crate::trigger::kind(t.ty).name()),
                );
                let roles: BTreeMap<String, Value> = crate::trigger::inputs(t.ty)
                    .iter()
                    .map(|i| ((*i).to_owned(), Value::from("trigger")))
                    .chain(
                        crate::trigger::events(t.ty)
                            .iter()
                            .map(|o| ((*o).to_owned(), Value::from("event"))),
                    )
                    .collect();
                if !roles.is_empty() {
                    m.insert("roles".into(), Value::Map(roles));
                }
                Value::Map(m)
            })
            .collect(),
    )
}

/// The catalog entry of `ty`.
pub fn find(ty: &str) -> Option<&'static NodeType> {
    types().find(|t| t.ty == ty)
}

/// The port type of a parameter's echo: `number`, `bool` and `map` as they are, any other
/// parameter type (`string`, `dynamic`, `array`) `any`.
pub fn port_type(param_ty: ParamTy) -> PortType {
    match param_ty {
        ParamTy::Number => PortType::Number,
        ParamTy::Bool => PortType::Bool,
        ParamTy::Map => PortType::Map,
        ParamTy::String | ParamTy::Array | ParamTy::Dynamic => PortType::Any,
    }
}

/// The parameter whose port `port` is (`in.<p>`, listed among the type's fixed inputs).
fn param_of_port<'a>(t: &'a NodeType, port: &str) -> Option<&'a Param> {
    let name = port.strip_prefix("in.")?;
    if !t.inputs.contains(&port) {
        return None;
    }
    t.params.iter().find(|x| x.name == name)
}

/// Where an input of a node keeps a constant, for a custom block's input that carries one
/// (ADR 0040 §3).
pub(crate) enum ConstAt {
    /// The input is this parameter's port: the parameter's config.
    Param(&'static str),
    /// An operand of a logic block: config `values` (spec 06 0.2.19).
    Operand,
    /// An argument of an `invoke`: config `args`.
    Arg(String),
}

/// Where input `port` of a node of type `ty` keeps a constant; `None`: it has none.
pub(crate) fn const_at(ty: &str, port: &str) -> Option<ConstAt> {
    let t = find(ty)?;
    if let Some(x) = param_of_port(t, port) {
        return Some(ConstAt::Param(x.name));
    }
    // ADR 0076: a custom block's input may carry the step its reporters report into
    if port == STEP.name && crate::progress::Reporter::from_name(ty).is_some() {
        return Some(ConstAt::Param(STEP.name));
    }
    if ty == "invoke" {
        if let Some(a) = port.strip_prefix("arg.") {
            return Some(ConstAt::Arg(a.to_owned()));
        }
    }
    // a variable's constant is its `value`
    if crate::blocks::is_variable(ty) && port == "in" {
        return Some(ConstAt::Param("value"));
    }
    (crate::blocks::takes_values(ty) && (port == "in" || port.starts_with("in.")))
        .then_some(ConstAt::Operand)
}

/// The echo output of input `port` of a node of type `ty`: a parameter's port `in.<p>`
/// echoes as `<p>`, another input under its own name (ADR 0038 §1).
pub(crate) fn echo_of(ty: &str, port: &str) -> String {
    match find(ty).and_then(|t| param_of_port(t, port)) {
        Some(x) => x.name.to_owned(),
        None => port.to_owned(),
    }
}

/// Whether parameter `x` of `t` has its echo output: not when a fixed output or an input's echo
/// has its name (ADR 0038 §1).
fn param_echo(t: &NodeType, x: &Param) -> bool {
    !(t.outputs.contains(&x.name)
        || t.inputs
            .iter()
            .any(|i| *i == x.name && param_of_port(t, i).is_none()))
}

/// The echo outputs of a node of type `ty` with these ports, in order: inputs, then
/// parameters. A declared output keeps its name; an input's echo comes before a parameter's.
pub(crate) fn echoes(ty: &str, ports: &Ports) -> Vec<Echo> {
    let Some(t) = find(ty) else {
        return Vec::new();
    };
    let mut out: Vec<Echo> = Vec::new();
    let taken = |n: &str, out: &[Echo]| {
        ports.outputs.iter().any(|(o, _)| o == n) || out.iter().any(|e| e.name == n)
    };
    for (name, ty) in &ports.inputs {
        if param_of_port(t, name).is_some() || taken(name, &out) {
            continue;
        }
        out.push(Echo {
            name: name.clone(),
            ty: *ty,
            of: EchoOf::Input,
        });
    }
    for x in t.params {
        if taken(x.name, &out) {
            continue;
        }
        out.push(Echo {
            name: x.name.to_owned(),
            ty: port_type(x.ty),
            of: EchoOf::Param,
        });
    }
    out
}

/// Each parameter's effective value from the config: given, else its default; a parameter with
/// neither is absent.
pub fn effective_params(ty: &str, cfg: &BTreeMap<String, Value>) -> BTreeMap<String, Value> {
    find(ty)
        .map(|t| {
            t.params
                .iter()
                .filter_map(|x| {
                    cfg.get(x.name)
                        .cloned()
                        .or_else(|| x.default.value())
                        .map(|v| (x.name.to_owned(), v))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A configuration of `t` that the compiler takes: each required parameter with a placeholder.
fn sample_cfg(t: &NodeType) -> BTreeMap<String, Value> {
    let mut cfg = BTreeMap::new();
    for x in t.params.iter().filter(|x| x.required) {
        let v = match (t.ty, x.name) {
            (_, "inputs") => texts(&["a"]),
            ("expression", "expr") => Value::from("a"),
            ("filter", "expr") => Value::from("v > 1"),
            ("publish", "node") => Value::from("x"),
            (_, "artifact") => Value::from("0".repeat(64)),
            _ => match x.ty {
                ParamTy::Number => Value::UInt(100),
                ParamTy::Map => Value::Map(BTreeMap::new()),
                _ => Value::from("downstream/x/y"),
            },
        };
        cfg.insert(x.name.to_owned(), v);
    }
    if t.ty == "deadband" {
        cfg.insert("abs".into(), Value::UInt(1));
    }
    cfg
}

/// `{<port>: <type>}` of the fixed ports, the default dynamic ports and every echo output of
/// them and of the parameters (ADR 0038 §2).
fn port_types(t: &NodeType) -> Value {
    let Ok(ports) = crate::nodes::ports(t.ty, &sample_cfg(t)) else {
        return Value::Map(BTreeMap::new());
    };
    let named = |fixed: &[&str], d: &Option<DynPorts>, n: &str| {
        fixed.contains(&n)
            || d.as_ref()
                .is_some_and(|d| d.default.iter().any(|x| format!("{}{x}", d.prefix) == n))
    };
    let mut m = BTreeMap::new();
    for (n, ty) in &ports.inputs {
        if named(t.inputs, &t.dyn_inputs, n) {
            m.insert(n.clone(), Value::from(ty.name()));
        }
    }
    for (n, ty) in &ports.outputs {
        if named(t.outputs, &t.dyn_outputs, n) {
            m.insert(n.clone(), Value::from(ty.name()));
        }
    }
    for e in &ports.echoes {
        if e.of == EchoOf::Param || named(t.inputs, &t.dyn_inputs, &e.name) {
            m.insert(e.name.clone(), Value::from(e.ty.name()));
        }
    }
    Value::Map(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nodes::ports;

    /// A configuration of `ty` that sets its required params.
    fn sample(t: &NodeType) -> BTreeMap<String, Value> {
        let mut cfg = BTreeMap::new();
        for x in t.params.iter().filter(|x| x.required) {
            let v = match (t.ty, x.name) {
                (_, "inputs") => Value::Array(vec![Value::from("a"), Value::from("b")]),
                ("expression", "expr") => Value::from("a + b"),
                ("filter", "expr") => Value::from("v > 1"),
                ("publish", "node") => Value::from("result"),
                // the cells name the ports `cell.<column>`
                (_, "cells") => Value::Map(BTreeMap::from([
                    ("a".to_owned(), Value::Null),
                    ("b".to_owned(), Value::Null),
                ])),
                (_, "artifact") => return cfg,
                _ => match x.ty {
                    ParamTy::Number => Value::UInt(100),
                    ParamTy::Map => Value::Map(BTreeMap::new()),
                    _ => Value::from("downstream/x/y"),
                },
            };
            cfg.insert(x.name.to_owned(), v);
        }
        if t.ty == "deadband" {
            cfg.insert("abs".into(), Value::UInt(1));
        }
        cfg
    }

    #[test]
    fn every_type_checks_with_its_params() {
        for t in types().filter(|t| t.ty != "wasm") {
            let cfg = sample(t);
            let got = ports(t.ty, &cfg).unwrap_or_else(|e| panic!("{}: {e}", t.ty));
            let outs: Vec<String> = got.outputs.iter().map(|(n, _)| n.clone()).collect();
            // the ports a parameter names (`router`: `out.<case>`), then the fixed ones
            let mut want_outs: Vec<String> = Vec::new();
            if let Some(d) = &t.dyn_outputs {
                let names: &[&str] = if cfg.contains_key(d.param) {
                    &["a", "b"]
                } else {
                    d.default
                };
                want_outs.extend(names.iter().map(|n| format!("{}{n}", d.prefix)));
            }
            want_outs.extend(t.outputs.iter().map(|s| (*s).to_owned()));
            assert_eq!(outs, want_outs, "{} outputs", t.ty);
            let ins: Vec<String> = got.inputs.iter().map(|(n, _)| n.clone()).collect();
            // the fixed ports, then the ones a parameter names (as the editor draws them)
            let mut want: Vec<String> = t.inputs.iter().map(|s| (*s).to_owned()).collect();
            if let Some(d) = &t.dyn_inputs {
                let names: &[&str] = if cfg.contains_key(d.param) {
                    &["a", "b"]
                } else {
                    d.default
                };
                want.extend(names.iter().map(|n| format!("{}{n}", d.prefix)));
            }
            assert_eq!(ins, want, "{} inputs", t.ty);
            // every listed param is one the type takes
            let mut all = cfg.clone();
            for x in t.params {
                all.entry(x.name.to_owned()).or_insert(match x.ty {
                    ParamTy::Number if x.name == "interval_ms" => Value::UInt(1000),
                    ParamTy::Number => Value::UInt(1),
                    ParamTy::Bool => Value::Bool(false),
                    ParamTy::Map => Value::Map(BTreeMap::new()),
                    // a list of records, not of names
                    ParamTy::Array if !x.items.is_empty() => Value::Array(Vec::new()),
                    ParamTy::Array => Value::Array(vec![Value::from("a")]),
                    _ => match x.default {
                        Def::Str(d) => Value::from(d),
                        _ => Value::from("x"),
                    },
                });
            }
            ports(t.ty, &all).unwrap_or_else(|e| panic!("{} with every param: {e}", t.ty));
        }
        assert!(ports("nope", &BTreeMap::new()).is_err());
        assert_eq!(TYPES.len(), 54);
        assert_eq!(types().count(), 54 + crate::catalog3::TYPES.len());
        // every logic block is in the palette, once
        for b in crate::blocks::types() {
            assert_eq!(
                types().filter(|t| t.ty == b).count(),
                1,
                "{b} in the catalog"
            );
        }
        let mut names: Vec<&str> = types().map(|t| t.ty).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), types().count(), "a type is listed once");
    }

    fn same_number(a: &Value, b: &Value) -> bool {
        a == b || matches!((a.as_f64(), b.as_f64()), (Some(x), Some(y)) if x == y)
    }

    /// ADR 0038 §2: a block's `default` and `port` in the catalog are those of the block.
    #[test]
    fn block_defaults_and_ports_match_the_blocks() {
        for b in crate::blocks::types() {
            let t = find(b).unwrap();
            let params = crate::blocks::params_of(b).unwrap();
            for (name, default, port) in params {
                let x = t.params.iter().find(|x| x.name == name).unwrap_or_else(|| {
                    panic!("{b}.{name} in the catalog");
                });
                match x.default.value() {
                    None => assert_eq!(default, Value::Null, "{b}.{name} default"),
                    Some(d) => {
                        assert!(same_number(&d, &default), "{b}.{name}: {d:?} ≠ {default:?}")
                    }
                }
                let listed = t.inputs.contains(&format!("in.{name}").as_str());
                assert_eq!(listed, port, "{b}.{name} port");
            }
        }
    }

    /// ADR 0038 §1–§2: echo flags, typed defaults, port types; the compiler's echo outputs
    /// agree with the catalog.
    #[test]
    fn echo_outputs_and_port_types() {
        let Value::Array(all) = value() else {
            panic!("an array")
        };
        let entry = |ty: &str| -> BTreeMap<String, Value> {
            all.iter()
                .find_map(|v| match v {
                    Value::Map(m) if m.get("type") == Some(&Value::from(ty)) => Some(m.clone()),
                    _ => None,
                })
                .unwrap()
        };
        let param = |ty: &str, name: &str| -> BTreeMap<String, Value> {
            let Some(Value::Array(ps)) = entry(ty).get("params").cloned() else {
                panic!("params")
            };
            ps.into_iter()
                .find_map(|v| match v {
                    Value::Map(m) if m.get("name") == Some(&Value::from(name)) => Some(m),
                    _ => None,
                })
                .unwrap()
        };
        // the one static clash: latch's input `reset` echoes, its parameter `reset` does not
        assert_eq!(
            param("latch", "reset").get("echo"),
            Some(&Value::Bool(false))
        );
        assert_eq!(param("scale", "k").get("echo"), Some(&Value::Bool(true)));
        assert_eq!(param("scale", "k").get("default"), Some(&Value::UInt(1)));
        assert_eq!(
            param("scale", "input_min").get("port"),
            Some(&Value::from("in.input_min"))
        );
        // spec 06 0.2.17: the older types' parameters an editor binds have ports
        for (ty, p) in [
            ("scale", "k"),
            ("scale", "b"),
            ("delay", "ms"),
            ("window", "size_s"),
            ("deadband", "abs"),
            ("deadband", "pct"),
            ("timer", "period_ms"),
        ] {
            assert_eq!(
                param(ty, p).get("port"),
                Some(&Value::from(format!("in.{p}"))),
                "{ty}.{p}"
            );
            assert_eq!(
                param(ty, p).get("echo"),
                Some(&Value::Bool(true)),
                "{ty}.{p}"
            );
        }
        assert_eq!(param("window", "kind").get("port"), None);
        assert_eq!(
            param("stopwatch", "interval").get("default"),
            Some(&Value::Float(0.5))
        );
        assert_eq!(
            param("window", "fn").get("default"),
            Some(&Value::from("avg"))
        );
        assert_eq!(
            param("add", "inputs").get("default"),
            Some(&Value::Array(vec![Value::from("0"), Value::from("1")]))
        );
        let pt = |ty: &str| match entry(ty).get("port_types") {
            Some(Value::Map(m)) => m.clone(),
            _ => panic!("port_types"),
        };
        let scale = pt("scale");
        assert_eq!(scale.get("in"), Some(&Value::from("number")));
        assert_eq!(scale.get("input_out_of_range"), Some(&Value::from("bool")));
        assert_eq!(scale.get("k"), Some(&Value::from("number")));
        assert_eq!(pt("add").get("in.0"), Some(&Value::from("any")));
        assert_eq!(
            pt("expression").get("in.a"),
            None,
            "a sample port is not listed"
        );
        assert_eq!(entry("add").get("echo_inputs"), Some(&Value::Bool(true)));
        // spec 06 0.2.19: the blocks whose operands take a constant
        for ty in [
            "add", "concat", "if", "hub", "trace", "round", "not", "length",
        ] {
            assert_eq!(entry(ty).get("values"), Some(&Value::Bool(true)), "{ty}");
        }
        for ty in ["number", "stopwatch", "scale", "set"] {
            assert_eq!(entry(ty).get("values"), None, "{ty}");
        }
        assert_eq!(
            entry("timer").get("echo_inputs"),
            None,
            "a timer's only input is its parameter's port"
        );
        assert_eq!(
            pt("timer").get("in.period_ms"),
            Some(&Value::from("number"))
        );
        for t in types() {
            let ports = ports(t.ty, &sample_cfg(t)).unwrap_or_else(|e| panic!("{}: {e}", t.ty));
            // a name is one port type, whether input, output or echo
            for e in &ports.echoes {
                if let Some((_, ty)) = ports.inputs.iter().find(|(n, _)| *n == e.name) {
                    assert_eq!(*ty, e.ty, "{}.{}", t.ty, e.name);
                }
                assert!(
                    ports.outputs.iter().all(|(n, _)| *n != e.name),
                    "{}.{}",
                    t.ty,
                    e.name
                );
            }
            for x in t.params {
                let has = ports.echo(x.name).is_some_and(|e| e.of == EchoOf::Param);
                assert_eq!(has, param_echo(t, x), "{}.{} echo", t.ty, x.name);
            }
            // every input that is not a parameter's port echoes
            for (n, _) in &ports.inputs {
                let of_param = param_of_port(t, n).is_some();
                assert_eq!(ports.echo(n).is_some(), !of_param, "{}.{n}", t.ty);
            }
        }
    }

    /// The compiler takes an edge from an echo output, with its type.
    #[test]
    fn edges_from_echo_outputs() {
        let def = |edges: &[(&str, &str)]| {
            let n = |kv: &[(&str, Value)]| {
                Value::Map(
                    kv.iter()
                        .map(|(k, v)| ((*k).to_owned(), v.clone()))
                        .collect(),
                )
            };
            n(&[
                ("id", Value::from("f")),
                (
                    "nodes",
                    n(&[
                        (
                            "r",
                            n(&[
                                ("type", Value::from("round")),
                                ("precision", Value::UInt(2)),
                            ]),
                        ),
                        ("l", n(&[("type", Value::from("latch"))])),
                        ("b", n(&[("type", Value::from("not"))])),
                        ("x", n(&[("type", Value::from("number"))])),
                    ]),
                ),
                (
                    "edges",
                    Value::Array(
                        edges
                            .iter()
                            .map(|(a, b)| Value::Array(vec![Value::from(*a), Value::from(*b)]))
                            .collect(),
                    ),
                ),
            ])
        };
        // a parameter's echo (number) and an input's echo
        crate::def::compile(&def(&[
            ("r.precision", "x.in"),
            ("l.reset", "b.in"),
            ("r.in", "b.in"),
        ]))
        .unwrap();
        // a number echo does not fit a bool input
        let e = crate::def::compile(&def(&[("r.precision", "l.in")])).unwrap_err();
        assert!(e.to_string().contains("does not fit"), "{e}");
        // a parameter's port has no echo of its own; neither has latch's parameter reset
        let e = crate::def::compile(&def(&[("r.in.precision", "x.in")])).unwrap_err();
        assert!(e.to_string().contains("has no output"), "{e}");
        // an echo loop is a cycle
        let e = crate::def::compile(&def(&[("b.in", "b.in")])).unwrap_err();
        assert!(e.to_string().contains("cycle"), "{e}");
    }
}
