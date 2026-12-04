//! Values of the RouterOS API: every value is text on the wire.
//!
//! * booleans: `true`/`false` (RouterOS 7), `yes`/`no` (older versions and
//!   some menus);
//! * durations: `1w2d3h4m5s`, with `ms`, `us`, `ns`, and the clock forms
//!   `01:22:53`, `2d01:22:53`, `1w2d01:22:53.120`;
//! * numbers: integers (counters up to 2^64) and decimals.

use wyrm_core::Value;
use wyrm_link_sdk::ParamEnum;

/// A property's text that is not what its point reads, or a value a write
/// cannot send.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ValueError {
    #[error("not {want}: {got:?}")]
    NotA { want: &'static str, got: String },
    #[error("expected {0}")]
    Expected(&'static str),
}

fn not_a(want: &'static str, got: &str) -> ValueError {
    ValueError::NotA {
        want,
        got: got.to_owned(),
    }
}

/// How a point reads its property.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Conv {
    /// A number, a boolean, a duration (as seconds) or text, as it looks.
    Auto,
    Number,
    Bool,
    Text,
    /// A duration in seconds.
    DurationS,
    /// A counter's change per second between two polls.
    RatePerS,
}

impl Conv {
    /// Its value is a number (scale and offset apply).
    pub fn is_numeric(self) -> bool {
        matches!(
            self,
            Conv::Auto | Conv::Number | Conv::DurationS | Conv::RatePerS
        )
    }
}

/// `true`/`yes` and `false`/`no`.
pub fn parse_bool(s: &str) -> Option<bool> {
    match s {
        "true" | "yes" => Some(true),
        "false" | "no" => Some(false),
        _ => None,
    }
}

/// A plain number: an integer when it is one.
pub fn parse_number(s: &str) -> Option<Value> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    if let Ok(u) = t.parse::<u64>() {
        return Some(Value::UInt(u));
    }
    if let Ok(i) = t.parse::<i64>() {
        return Some(Value::Int(i));
    }
    // `f64::from_str` takes `inf` and `NaN`: a property is never one
    if !t
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'+' | b'e' | b'E'))
    {
        return None;
    }
    t.parse::<f64>()
        .ok()
        .filter(|f| f.is_finite())
        .map(Value::Float)
}

/// A RouterOS duration in seconds.
pub fn parse_duration(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() || t.len() > 64 {
        return None;
    }
    let mut total = 0.0;
    let mut rest = t;
    // unit parts first: 1w2d3h4m5s500ms
    loop {
        let digits = rest
            .bytes()
            .take_while(|b| b.is_ascii_digit() || *b == b'.')
            .count();
        if digits == 0 {
            break;
        }
        let (num, after) = rest.split_at(digits);
        let unit_len = after.bytes().take_while(u8::is_ascii_alphabetic).count();
        if unit_len == 0 {
            // a clock part follows: `01:22:53` or `2d01:22:53`
            break;
        }
        let (unit, after) = after.split_at(unit_len);
        let n: f64 = num.parse().ok()?;
        total += n * match unit {
            "w" => 604_800.0,
            "d" => 86_400.0,
            "h" => 3_600.0,
            "m" => 60.0,
            "s" => 1.0,
            "ms" => 1e-3,
            "us" => 1e-6,
            "ns" => 1e-9,
            _ => return None,
        };
        rest = after;
    }
    if rest.is_empty() {
        return Some(total);
    }
    // hh:mm:ss[.frac]
    let mut parts = rest.split(':');
    let (h, m, sec) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || h.is_empty() || m.len() != 2 || sec.len() < 2 {
        return None;
    }
    let clock = |x: &str| -> Option<f64> {
        x.bytes()
            .all(|b| b.is_ascii_digit() || b == b'.')
            .then(|| x.parse::<f64>().ok())
            .flatten()
    };
    Some(total + clock(h)? * 3_600.0 + clock(m)? * 60.0 + clock(sec)?)
}

/// The value of a property's text under `conv` (not `RatePerS`: the
/// driver keeps the counter's last sample).
pub fn convert(conv: Conv, s: &str) -> Result<Value, ValueError> {
    match conv {
        Conv::Text => Ok(Value::Str(s.to_owned())),
        Conv::Bool => parse_bool(s)
            .map(Value::Bool)
            .ok_or_else(|| not_a("a boolean", s)),
        Conv::Number | Conv::RatePerS => parse_number(s).ok_or_else(|| not_a("a number", s)),
        Conv::DurationS => parse_duration(s)
            .map(Value::Float)
            .ok_or_else(|| not_a("a duration", s)),
        Conv::Auto => Ok(auto(s)),
    }
}

/// A number, a boolean, a duration with units, or the text.
pub fn auto(s: &str) -> Value {
    if let Some(n) = parse_number(s) {
        return n;
    }
    if let Some(b) = parse_bool(s) {
        return Value::Bool(b);
    }
    // a duration only when it has a unit or a clock (`5s`, `00:01:02`),
    // never a bare word
    if s.bytes().next().is_some_and(|b| b.is_ascii_digit()) {
        if let Some(d) = parse_duration(s) {
            return Value::Float(d);
        }
    }
    Value::Str(s.to_owned())
}

/// A number of a value, for scaling and aggregates.
pub fn as_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Float(f) => Some(*f),
        Value::Int(i) => Some(*i as f64),
        Value::UInt(u) => Some(*u as f64),
        _ => None,
    }
}

/// `v × scale + offset`; a whole number stays one when nothing scales it.
pub fn linear(v: Value, scale: f64, offset: f64) -> Value {
    if scale == 1.0 && offset == 0.0 {
        return v;
    }
    match as_f64(&v) {
        Some(x) => Value::Float(x * scale + offset),
        None => v,
    }
}

/// The text a write sends for `v` (the point's scale undone).
pub fn to_text(v: &Value, conv: Conv, scale: f64, offset: f64) -> Result<String, ValueError> {
    match (conv, v) {
        (Conv::Bool, Value::Bool(b)) => Ok(if *b { "yes" } else { "no" }.to_owned()),
        (Conv::Bool, _) => Err(ValueError::Expected("a boolean")),
        (Conv::Text, Value::Str(s)) => Ok(s.clone()),
        (Conv::Text, _) => Err(ValueError::Expected("text")),
        (_, Value::Str(s)) if conv == Conv::Auto => Ok(s.clone()),
        (_, Value::Bool(b)) if conv == Conv::Auto => Ok(if *b { "yes" } else { "no" }.to_owned()),
        _ => {
            let x = as_f64(v).ok_or(ValueError::Expected("a number"))?;
            let raw = (x - offset) / scale;
            if !raw.is_finite() {
                return Err(ValueError::Expected("a finite number"));
            }
            if raw.fract() == 0.0 && raw.abs() < 9.0e15 {
                Ok(format!("{raw:.0}"))
            } else {
                Ok(raw.to_string())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;

    #[test]
    fn durations_in_every_form() {
        assert_eq!(parse_duration("1w2d3h4m5s"), Some(788_645.0));
        assert_eq!(parse_duration("5s"), Some(5.0));
        assert_eq!(parse_duration("1s500ms"), Some(1.5));
        assert_eq!(parse_duration("01:22:53"), Some(4973.0));
        assert_eq!(parse_duration("2d01:22:53"), Some(2.0 * 86_400.0 + 4973.0));
        assert_eq!(parse_duration("1w00:00:01.5"), Some(604_801.5));
        for bad in ["", "abc", "5x", "1:2", "01:2:03", "1w2", "inf"] {
            assert_eq!(parse_duration(bad), None, "{bad}");
        }
    }

    #[test]
    fn auto_reads_what_it_sees() {
        assert_eq!(auto("18446744073709551615"), Value::UInt(u64::MAX));
        assert_eq!(auto("-3"), Value::Int(-3));
        assert_eq!(auto("1.5"), Value::Float(1.5));
        assert_eq!(auto("true"), Value::Bool(true));
        assert_eq!(auto("no"), Value::Bool(false));
        assert_eq!(auto("3h"), Value::Float(10_800.0));
        assert_eq!(auto("ether1"), Value::Str("ether1".into()));
        assert_eq!(auto("inf"), Value::Str("inf".into()));
        assert_eq!(
            auto("7.16.2 (stable)"),
            Value::Str("7.16.2 (stable)".into())
        );
    }

    #[test]
    fn writes_undo_the_scale() {
        assert_eq!(
            to_text(&Value::Float(80.0), Conv::Number, 8.0, 0.0).unwrap(),
            "10"
        );
        assert_eq!(
            to_text(&Value::Bool(true), Conv::Bool, 1.0, 0.0).unwrap(),
            "yes"
        );
        assert_eq!(
            to_text(&Value::Str("r1".into()), Conv::Auto, 1.0, 0.0).unwrap(),
            "r1"
        );
        assert!(to_text(&Value::Str("x".into()), Conv::Number, 1.0, 0.0).is_err());
    }
}
