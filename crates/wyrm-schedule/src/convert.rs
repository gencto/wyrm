//! Model -> `Value` (own export map) and `Value` <-> JSON; the readers are in `decode`.

use std::collections::BTreeMap;

use wyrm_core::Value;

use crate::model::{format_local, Schedule, FORMAT};

fn text(s: &str) -> Value {
    Value::Str(s.to_string())
}

fn map<const N: usize>(entries: [(&str, Value); N]) -> Value {
    Value::Map(
        entries
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    )
}

/// The link's own export map (`format: "wyrm-schedule/1"`). `targets` is an empty array:
/// the link models targets and puts them in.
pub fn schedule_to_value(s: &Schedule) -> Value {
    let events = s
        .events
        .iter()
        .map(|e| {
            let mut m = BTreeMap::new();
            m.insert("id".into(), text(&e.id));
            m.insert("display".into(), text(&e.display));
            m.insert("value".into(), e.value.clone());
            m.insert("priority".into(), Value::UInt(u64::from(e.priority)));
            m.insert("special".into(), Value::Bool(e.special));
            m.insert("start".into(), Value::Str(format_local(e.start)));
            m.insert("end".into(), Value::Str(format_local(e.end)));
            if let Some(r) = &e.recurrence {
                m.insert("recurrence".into(), Value::Str(r.to_string()));
            }
            Value::Map(m)
        })
        .collect();
    map([
        ("format", text(FORMAT)),
        ("id", text(&s.id)),
        ("display", text(&s.display)),
        ("tz", text(&s.tz)),
        ("default", s.default.clone()),
        ("enabled", Value::Bool(s.enabled)),
        ("next_event", Value::UInt(u64::from(s.next_event))),
        ("events", Value::Array(events)),
        ("targets", Value::Array(Vec::new())),
    ])
}

/// `Value` to JSON. Bytes become an array of numbers; a NaN or infinite float becomes null.
pub fn value_to_json(v: &Value) -> serde_json::Value {
    use serde_json::Value as J;
    match v {
        Value::Null => J::Null,
        Value::Bool(b) => J::Bool(*b),
        Value::Int(n) => J::from(*n),
        Value::UInt(n) => J::from(*n),
        Value::Float(f) => serde_json::Number::from_f64(*f).map_or(J::Null, J::Number),
        Value::Str(s) => J::String(s.clone()),
        Value::Bytes(b) => J::Array(b.iter().map(|x| J::from(*x)).collect()),
        Value::Array(a) => J::Array(a.iter().map(value_to_json).collect()),
        Value::Map(m) => J::Object(
            m.iter()
                .map(|(k, v)| (k.clone(), value_to_json(v)))
                .collect(),
        ),
    }
}

/// JSON to `Value`. Whole non-negative numbers are `UInt`, negative ones `Int`, the rest `Float`.
pub fn value_from_json(j: &serde_json::Value) -> Value {
    use serde_json::Value as J;
    match j {
        J::Null => Value::Null,
        J::Bool(b) => Value::Bool(*b),
        J::Number(n) => {
            if let Some(u) = n.as_u64() {
                Value::UInt(u)
            } else if let Some(i) = n.as_i64() {
                Value::Int(i)
            } else {
                Value::Float(n.as_f64().unwrap_or(f64::NAN))
            }
        }
        J::String(s) => Value::Str(s.clone()),
        J::Array(a) => Value::Array(a.iter().map(value_from_json).collect()),
        J::Object(o) => Value::Map(
            o.iter()
                .map(|(k, v)| (k.clone(), value_from_json(v)))
                .collect(),
        ),
    }
}
