//! Readers of the `Value` shapes this link takes apart: a value set on a
//! point (already checked against the point's type by the SDK) and the
//! points of a `create_from_book` answer.

use std::collections::BTreeMap;
use wyrm_core::Value;

/// A number set on an analog output.
pub fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Float(f) => Some(*f),
        Value::Int(i) => i32::try_from(*i).ok().map(f64::from).or(Some(*i as f64)),
        Value::UInt(u) => u32::try_from(*u).ok().map(f64::from).or(Some(*u as f64)),
        _ => None,
    }
}

/// A state set on a binary output: a bool, or a number (0 is off).
pub fn state(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        other => number(other).map(|n| n != 0.0),
    }
}

/// The params of one point of a folder answer.
pub fn params(v: Value) -> Option<BTreeMap<String, Value>> {
    match v {
        Value::Map(m) => Some(m),
        _ => None,
    }
}
