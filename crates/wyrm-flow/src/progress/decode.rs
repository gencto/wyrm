//! The readers of the progress blocks' config and of the values they take (docs/rust-rules.md
//! rule 7: one typed decoder per `Value` shape, in a `decode.rs`).

use super::{StepState, MAX_MESSAGE, MAX_TOTAL};
use crate::def::Map;
use crate::nodes::ConfigError;
use wyrm_core::Value;

/// `step.id` as written; `None` when it is no text (the port check refuses that first).
pub(super) fn step_id(cfg: &Map) -> Option<&str> {
    match cfg.get("id") {
        Some(Value::Str(s)) => Some(s),
        _ => None,
    }
}

/// The `step` field of `step_report`, `invoke` and `set`: the step it reports into, as
/// written; `None` when there is none (or it is no text).
pub(crate) fn step_ref(cfg: &Map) -> Option<&str> {
    match cfg.get("step") {
        Some(Value::Str(s)) => Some(s),
        _ => None,
    }
}

/// `pipeline` of `step` and `run`, the default when it is left out.
pub(super) fn pipeline(cfg: &Map) -> &str {
    match cfg.get("pipeline") {
        Some(Value::Str(s)) => s,
        _ => super::DEFAULT_PIPELINE,
    }
}

/// `step.total`: a whole number 1..=[`MAX_TOTAL`], or none.
pub(super) fn total(cfg: &Map) -> Result<Option<u64>, ConfigError> {
    match cfg.get("total") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .to_int::<u64>()
            .ok()
            .filter(|t| (1..=MAX_TOTAL).contains(t))
            .map(Some)
            .ok_or(ConfigError::Total),
    }
}

/// A text cut to [`MAX_MESSAGE`] characters (never inside a character).
pub(super) fn bounded(s: &str) -> String {
    s.chars().take(MAX_MESSAGE).collect()
}

/// What a sample on `message` does to the step's message: `null` clears it, a text sets it,
/// so does an event or a map with a text `message` (the `error` event of a command), a number
/// or a bool its text; any other value leaves it. `None`: leave it.
pub(super) fn message(v: &Value) -> Option<Option<String>> {
    match v {
        Value::Null => Some(None),
        Value::Str(s) => Some(Some(bounded(s))),
        Value::Map(m) => match m.get("message") {
            Some(Value::Str(s)) => Some(Some(bounded(s))),
            _ => None,
        },
        Value::Bool(b) => Some(Some(b.to_string())),
        Value::UInt(u) => Some(Some(u.to_string())),
        Value::Int(i) => Some(Some(i.to_string())),
        Value::Float(x) => Some(Some(x.to_string())),
        _ => None,
    }
}

/// The text an event brings along on a state input: the `message` of a command's `error`
/// event. `None`: the event leaves the message as it is.
pub(super) fn event_message(v: &Value) -> Option<Option<String>> {
    match v {
        Value::Map(m) => match m.get("message") {
            Some(Value::Str(s)) => Some(Some(bounded(s))),
            _ => None,
        },
        _ => None,
    }
}

/// What the progress tells a step or a run block on its internal port: `{state, run}`.
pub(super) fn told(v: &Value) -> Option<(&str, u64)> {
    let Value::Map(m) = v else { return None };
    match (m.get("state"), m.get("run")) {
        (Some(Value::Str(s)), Some(Value::UInt(r))) => Some((s, *r)),
        _ => None,
    }
}

/// The map of what a block is told (the reader is [`told`]).
pub(super) fn telling(state: &str, run: u64) -> Value {
    Value::Map(Map::from([
        ("state".to_owned(), Value::from(state)),
        ("run".to_owned(), Value::UInt(run)),
    ]))
}

/// A step state as published: the reader of a progress map's `state` (tests and readers of
/// the value).
pub fn step_state(v: &Value) -> Option<StepState> {
    match v {
        Value::Str(s) => StepState::from_name(s),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_cut_by_characters() {
        let long: String = "ї".repeat(MAX_MESSAGE + 10);
        let Some(Some(m)) = message(&Value::Str(long)) else {
            panic!("a text")
        };
        assert_eq!(m.chars().count(), MAX_MESSAGE);
        assert_eq!(message(&Value::Null), Some(None));
        assert_eq!(message(&Value::Array(vec![])), None);
        let err = Value::Map(Map::from([
            ("event".to_owned(), Value::from("error")),
            ("message".to_owned(), Value::from("refused")),
        ]));
        assert_eq!(event_message(&err), Some(Some("refused".to_owned())));
        assert_eq!(event_message(&Value::Bool(true)), None);
    }

    #[test]
    fn total_is_a_whole_positive_number() {
        let cfg = |v: Value| Map::from([("total".to_owned(), v)]);
        assert_eq!(total(&Map::new()).ok(), Some(None));
        assert_eq!(total(&cfg(Value::UInt(3))).ok(), Some(Some(3)));
        assert_eq!(total(&cfg(Value::Float(3.0))).ok(), Some(Some(3)));
        assert!(total(&cfg(Value::Float(2.5))).is_err());
        assert!(total(&cfg(Value::UInt(0))).is_err());
        assert!(total(&cfg(Value::Int(-1))).is_err());
    }
}
