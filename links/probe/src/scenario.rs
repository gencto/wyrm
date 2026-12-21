//! Scenarios: JSON of steps, run in order against a broker through its
//! gateway.
//!
//! ```json
//! { "name": "history", "description": "…", "steps": [
//!   { "watch": "wy/{site}/sys/history" },
//!   { "invoke": "wy/{site}/sys/history", "action": "add_watch_group",
//!     "args": { "name": "p{run}" } },
//!   { "added": "wy/{site}/sys/history", "name": "p{run}" },
//!   { "invoke": "wy/{site}/sys/history/p{run}", "action": "remove", "cleanup": true }
//! ] }
//! ```
//!
//! Steps (one kind each; `cleanup: true` runs even after a failure):
//! * `watch` / `unwatch` key: a `list` stream, opened before the actions
//!   whose callbacks the later steps expect;
//! * `sub` pattern: a `subscribe` stream;
//! * `invoke` key, `action`, `args`; `set` key, `value`: `expect` `"ok"`
//!   (default) or `"error"` with an optional `error` substring; `save_as`
//!   keeps a text result as a variable (with `field`, that text field of a
//!   map result, as `export`'s `json`);
//! * `added` / `changed` / `removed` parent, `name` (`"*"`: any; `save_as`
//!   keeps the name): a callback on a watched parent after the last action,
//!   within `within_ms` (default 5000);
//! * `value` key, optional `equals`: a sample on a subscription after the
//!   last action;
//! * `meta` key with `has_action`, `lacks_action`, `has_child`,
//!   `lacks_child`, `type`; `children` key with `contains`, `lacks`;
//! * `sleep_ms`;
//! * `require` key: the scenario applies only where that node exists; when
//!   it does not, every later step is skipped and nothing fails. A key of a
//!   link that is down answers `disconnected` and fails: require the link's
//!   `sys/links/<id>` first to skip sites that do not have the link.
//!
//! A step that still names a variable nobody saved (a cleanup after the
//! step that saves it failed) is skipped.
//!
//! `{site}`, `{run}` (unique per run) and saved variables are replaced in
//! every text of a step just before it runs.

use serde::Deserialize;
use serde_json::Value as Json;
use std::collections::BTreeMap;
use std::time::Duration;
use wyrm_core::Value;

wyrm_core::name_enum! {
    /// Step kinds, in the order they are looked for. A step's kind is the first of these
    /// names it has; the value under that name is the step's target.
    pub enum Kind as "step kind" without codec {
        Require => "require",
        Watch => "watch",
        Unwatch => "unwatch",
        Sub => "sub",
        Invoke => "invoke",
        Set => "set",
        Added => "added",
        Changed => "changed",
        Removed => "removed",
        Value => "value",
        Meta => "meta",
        Children => "children",
        SleepMs => "sleep_ms",
    }
}

wyrm_core::name_enum! {
    /// What an `invoke` or a `set` step expects of its answer.
    #[derive(Default)]
    pub enum Expect as "expect" {
        #[default]
        Ok => "ok",
        Error => "error",
    }
}

/// One text or a list of texts (`has_action`, `contains`, …).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Texts {
    #[default]
    None,
    One(String),
    Many(Vec<String>),
}

impl Texts {
    pub fn list(&self) -> &[String] {
        match self {
            Texts::None => &[],
            Texts::One(s) => std::slice::from_ref(s),
            Texts::Many(v) => v,
        }
    }
}

/// What a step says beside its kind and target; every field is optional. A name this struct
/// does not know is left (the kind's own name is one of them).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Step {
    /// Runs even after a failure.
    pub cleanup: bool,
    pub action: Option<String>,
    /// As written: a `null` is an argument value, not an absent field.
    #[serde(deserialize_with = "present")]
    pub args: Option<Json>,
    pub expect: Expect,
    /// A text the expected error holds.
    pub error: Option<String>,
    pub save_as: Option<String>,
    pub field: Option<String>,
    pub name: Option<String>,
    pub within_ms: Option<u64>,
    /// As written: `null` asks for a `null` sample.
    #[serde(deserialize_with = "present")]
    pub equals: Option<Json>,
    pub has_action: Texts,
    pub lacks_action: Texts,
    pub has_child: Texts,
    pub lacks_child: Texts,
    #[serde(rename = "type")]
    pub ty: Option<String>,
    pub contains: Texts,
    pub lacks: Texts,
    pub sleep_ms: Option<u64>,
}

/// A field that is there, `null` included (serde reads `null` as an absent `Option`).
fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Json>, D::Error> {
    Json::deserialize(d).map(Some)
}

impl Step {
    /// The fields of `step` (as written, or rendered).
    pub fn of(step: &Json) -> Result<Self, serde_json::Error> {
        Self::deserialize(step)
    }

    /// How long a callback or a sample may take: `within_ms`, 5 s when absent, 60 s at most.
    pub fn within(&self) -> Duration {
        Duration::from_millis(self.within_ms.unwrap_or(5000).min(60_000))
    }
}

/// The value a `set` step writes: its `value`.
#[derive(Deserialize)]
struct SetValue {
    #[serde(default)]
    value: Option<Json>,
}

/// The value a `set` step writes; `null` when it gives none.
pub fn set_value(step: &Json) -> Value {
    SetValue::deserialize(step)
        .ok()
        .and_then(|s| s.value)
        .map(|v| to_value(&v))
        .unwrap_or(Value::Null)
}

/// Why a scenario text is refused.
#[derive(Debug, thiserror::Error)]
pub enum ScenarioError {
    /// No JSON, no object, no `steps`, or a field of the scenario of another type.
    #[error("scenario: {0}")]
    Json(#[from] serde_json::Error),
    #[error("scenario: 1 to 500 steps")]
    Steps,
    #[error("step {step}: one of {:?}", Kind::NAMES)]
    Kind { step: usize },
    /// A field of the step is of another type.
    #[error("step {0}: {1}")]
    Step(usize, serde_json::Error),
}

impl From<ScenarioError> for String {
    fn from(e: ScenarioError) -> Self {
        e.to_string()
    }
}

/// The scenario as its JSON object.
#[derive(Deserialize)]
struct Doc {
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    steps: Vec<Json>,
}

pub struct Scenario {
    pub name: String,
    pub description: String,
    pub steps: Vec<Json>,
}

impl Scenario {
    pub fn parse(text: &str) -> Result<Self, ScenarioError> {
        let Doc {
            name,
            description,
            steps,
        } = serde_json::from_str(text)?;
        if steps.is_empty() || steps.len() > 500 {
            return Err(ScenarioError::Steps);
        }
        for (i, s) in steps.iter().enumerate() {
            kind_of(s).ok_or(ScenarioError::Kind { step: i + 1 })?;
            Step::of(s).map_err(|e| ScenarioError::Step(i + 1, e))?;
        }
        Ok(Self {
            name,
            description,
            steps,
        })
    }
}

/// The kind of a step object.
pub fn kind_of(step: &Json) -> Option<Kind> {
    let m = step.as_object()?;
    Kind::ALL.iter().copied().find(|k| m.contains_key(k.name()))
}

/// The target of a step: the text under its kind's name (for `sleep_ms`, the number as text).
pub fn target(step: &Json, kind: Kind) -> String {
    match (kind, step.get(kind.name())) {
        (Kind::SleepMs, Some(v)) => v.to_string(),
        (_, Some(Json::String(s))) => s.clone(),
        _ => String::new(),
    }
}

/// `step` with `{var}` replaced in every text.
pub fn render(step: &Json, vars: &BTreeMap<String, String>) -> Json {
    match step {
        Json::String(s) => {
            let mut s = s.clone();
            for (k, v) in vars {
                s = s.replace(&format!("{{{k}}}"), v);
            }
            Json::String(s)
        }
        Json::Array(a) => Json::Array(a.iter().map(|x| render(x, vars)).collect()),
        Json::Object(m) => Json::Object(
            m.iter()
                .map(|(k, v)| (k.clone(), render(v, vars)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// A `{name}` left in a text of `step` for a name in `saved` (a variable
/// some step saves).
pub fn unset(step: &Json, saved: &[String]) -> Option<String> {
    match step {
        Json::String(s) => saved
            .iter()
            .find(|n| s.contains(&format!("{{{n}}}")))
            .cloned(),
        Json::Array(a) => a.iter().find_map(|x| unset(x, saved)),
        Json::Object(m) => m.values().find_map(|x| unset(x, saved)),
        _ => None,
    }
}

/// JSON as a WYRM value.
pub fn to_value(j: &Json) -> Value {
    match j {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => match (n.as_u64(), n.as_i64(), n.as_f64()) {
            (Some(u), _, _) => Value::UInt(u),
            (_, Some(i), _) => Value::Int(i),
            (_, _, Some(f)) => Value::Float(f),
            _ => Value::Null,
        },
        Json::String(s) => Value::Str(s.clone()),
        Json::Array(a) => Value::Array(a.iter().map(to_value).collect()),
        Json::Object(m) => Value::Map(m.iter().map(|(k, v)| (k.clone(), to_value(v))).collect()),
    }
}

/// Two values equal as a scenario means it: numbers by value.
pub fn same(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => x == y,
        _ => a == b,
    }
}

wyrm_core::name_enum! {
    /// The built-in scenarios, by name.
    pub enum Builtin as "scenario" without codec {
        History => "history",
        Storage => "storage",
        Tokens => "tokens",
        Dataflows => "dataflows",
        Scheduler => "scheduler",
        Dql => "dql",
        Alarm => "alarm",
        Modbus => "modbus",
    }
}

impl Builtin {
    /// The scenario's JSON.
    pub fn text(self) -> &'static str {
        match self {
            Builtin::History => include_str!("../scenarios/history.json"),
            Builtin::Storage => include_str!("../scenarios/storage.json"),
            Builtin::Tokens => include_str!("../scenarios/tokens.json"),
            Builtin::Dataflows => include_str!("../scenarios/dataflows.json"),
            Builtin::Scheduler => include_str!("../scenarios/scheduler.json"),
            Builtin::Dql => include_str!("../scenarios/dql.json"),
            Builtin::Alarm => include_str!("../scenarios/alarm.json"),
            Builtin::Modbus => include_str!("../scenarios/modbus.json"),
        }
    }
}

pub fn builtin(name: &str) -> Option<&'static str> {
    Builtin::from_name(name).map(Builtin::text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtins_parse_and_render() {
        for b in Builtin::ALL {
            let s = Scenario::parse(b.text()).unwrap_or_else(|e| panic!("{b}: {e}"));
            assert_eq!(s.name, b.name());
        }
        let vars = BTreeMap::from([("site".to_owned(), "edge".to_owned())]);
        let j: Json = serde_json::json!({"watch": "wy/{site}/sys", "x": ["{site}", 1]});
        assert_eq!(
            render(&j, &vars),
            serde_json::json!({"watch": "wy/edge/sys", "x": ["edge", 1]})
        );
        assert!(Scenario::parse(r#"{"steps": [{"nothing": 1}]}"#).is_err());
        assert_eq!(
            Scenario::parse(r#"{"steps": [{"nothing": 1}]}"#)
                .err()
                .map(|e| e.to_string()),
            Some(
                "step 1: one of [\"require\", \"watch\", \"unwatch\", \"sub\", \"invoke\", \
                 \"set\", \"added\", \"changed\", \"removed\", \"value\", \"meta\", \"children\", \
                 \"sleep_ms\"]"
                    .to_owned()
            )
        );
        // a field of another type is refused with its step, never read as absent
        let e = Scenario::parse(r#"{"steps": [{"watch": "wy/s/sys", "within_ms": "5"}]}"#);
        assert!(e.is_err_and(|e| e.to_string().starts_with("step 1: ")));
        // a `value` step's target and a `set` step's value share the name `value`
        let set: Json = serde_json::json!({"set": "wy/s/x", "value": 2});
        assert_eq!(kind_of(&set), Some(Kind::Set));
        assert_eq!(set_value(&set), Value::UInt(2));
        let st =
            Step::of(&serde_json::json!({"meta": "k", "has_action": "a", "lacks": ["b", "c"]}))
                .unwrap();
        assert_eq!(st.has_action.list(), ["a".to_owned()]);
        assert_eq!(st.lacks.list().len(), 2);
        assert_eq!(st.within(), Duration::from_secs(5));
        assert!(same(&Value::UInt(2), &Value::Float(2.0)));
    }
}
