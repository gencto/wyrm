//! Readers of the `Value` shapes this link takes apart (a value set on a
//! point, already checked against the point's type by the SDK), and the
//! one narrowing of a float it needs.

use std::collections::BTreeMap;
use wyrm_core::Value;

/// The params of one point of a folder answer.
pub fn params(v: Value) -> Option<BTreeMap<String, Value>> {
    match v {
        Value::Map(m) => Some(m),
        _ => None,
    }
}

/// A number set on a set point or a bitstring command.
pub fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Float(f) => Some(*f),
        Value::Int(i) => Some(*i as f64),
        Value::UInt(u) => Some(*u as f64),
        _ => None,
    }
}

/// A state set on a command: a bool, or a number (0 is off).
pub fn state(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        other => number(other).map(|n| n != 0.0),
    }
}

/// `x` as the nearest single-precision float; `None` when out of its
/// range (or not a number).
#[allow(
    clippy::cast_possible_truncation,
    reason = "rounding to the nearest f32 is the conversion; out of range is refused below"
)]
pub fn single(x: f64) -> Option<f32> {
    let f = x as f32;
    f.is_finite().then_some(f)
}

/// `x` rounded into `lo..=hi` as a whole number of `T` (the simulator's
/// own values).
#[cfg(any(test, feature = "sim"))]
pub fn clamped<T: TryFrom<i64> + Into<f64> + Copy>(x: f64, lo: T, hi: T) -> Option<T> {
    let whole = wyrm_core::value::whole(x.round().clamp(lo.into(), hi.into())).ok()?;
    T::try_from(whole).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrowing() {
        assert_eq!(single(1.5), Some(1.5));
        assert_eq!(single(1e300), None);
        assert_eq!(clamped::<i16>(40000.0, i16::MIN, i16::MAX), Some(i16::MAX));
        assert_eq!(clamped::<i8>(-3.4, -64, 63), Some(-3));
        assert_eq!(clamped::<u8>(f64::NAN, 0, 3), None);
    }
}
