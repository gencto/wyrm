//! What a Home Assistant entity needs of a point's `~meta` (spec 02), read once into a
//! [`PointMeta`]; the command payloads Home Assistant sends, read into a tree value.

use wyrm_core::meta::{TextOrCode, Writable};
use wyrm_core::{NodeMeta, TypeCode, Value};

/// The most digits after the point a `cfg.precision` gives Home Assistant.
const MAX_PRECISION: i64 = 10;

/// The parts of a point's meta an entity is made of.
#[derive(Debug, Clone, PartialEq)]
pub struct PointMeta {
    pub ty: TypeCode,
    /// A unit given as text (an interned code has no text here and is left out).
    pub unit: Option<String>,
    /// The choices of an enum point; its value is an index into them.
    pub options: Vec<String>,
    /// `writable: write` (spec 02 key 4): a request at `write` may set it. A point writable
    /// only at `config` is not: the uplink's own key is trusted at `write` at most.
    pub writable: bool,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub precision: Option<u32>,
    pub display: Option<String>,
}

/// The meta of a value node; `None` for a folder (no `type`).
pub fn point_meta(m: &NodeMeta) -> Option<PointMeta> {
    let ty = m.ty?;
    let unit = match &m.unit {
        Some(TextOrCode::Text(t)) if !t.trim().is_empty() => Some(t.trim().to_owned()),
        _ => None,
    };
    let num = |k: &str| {
        m.cfg_value(k)
            .and_then(Value::as_f64)
            .filter(|f| f.is_finite())
    };
    let precision = num("precision")
        .and_then(|p| wyrm_core::value::whole(p).ok())
        .filter(|p| (0..=MAX_PRECISION).contains(p))
        .and_then(|p| u32::try_from(p).ok());
    let display = m
        .display
        .clone()
        .or_else(|| match m.attr_value("display") {
            Some(Value::Str(s)) => Some(s.clone()),
            _ => None,
        })
        .filter(|d| !d.trim().is_empty());
    Some(PointMeta {
        ty,
        unit,
        options: m.enum_values.clone().unwrap_or_default(),
        writable: m.writable == Some(Writable::Write),
        min: num("min"),
        max: num("max"),
        precision,
        display,
    })
}

/// Why a command from Home Assistant is not a value of the point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadPayload {
    /// Valid UTF-8 up to this byte.
    NotUtf8(usize),
    NotNumber,
    NotOnOff,
    NotAnOption,
    TooLong,
    /// The point's type takes no command (map, array, binary, …).
    NoCommands,
}

impl std::fmt::Display for BadPayload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            BadPayload::NotUtf8(n) => return write!(f, "the payload is not UTF-8 after byte {n}"),
            BadPayload::NotNumber => "not a number",
            BadPayload::NotOnOff => "not ON or OFF",
            BadPayload::NotAnOption => "not one of the point's options",
            BadPayload::TooLong => "text over 255 bytes",
            BadPayload::NoCommands => "the point's type takes no command",
        })
    }
}

/// The longest text a `text` entity sends (Home Assistant's own bound).
pub const MAX_TEXT: usize = 255;

/// A command payload as the value to set: a number (whole numbers as integers), `ON`/`OFF`
/// (also `true`/`false`, `1`/`0`), an option's name (the point takes its index) or text.
pub fn command_value(meta: &PointMeta, payload: &[u8]) -> Result<Value, BadPayload> {
    let text = std::str::from_utf8(payload).map_err(|e| BadPayload::NotUtf8(e.valid_up_to()))?;
    match meta.ty {
        TypeCode::Number => {
            let f: f64 = text
                .trim()
                .parse()
                .ok()
                .filter(|f: &f64| f.is_finite())
                .ok_or(BadPayload::NotNumber)?;
            Ok(match wyrm_core::value::whole(f) {
                Ok(i) => Value::Int(i),
                Err(_) => Value::Float(f),
            })
        }
        TypeCode::Bool => match text.trim().to_ascii_uppercase().as_str() {
            "ON" | "TRUE" | "1" => Ok(Value::Bool(true)),
            "OFF" | "FALSE" | "0" => Ok(Value::Bool(false)),
            _ => Err(BadPayload::NotOnOff),
        },
        TypeCode::Enum => meta
            .options
            .iter()
            .position(|o| o == text)
            .map(|i| Value::UInt(i as u64))
            .ok_or(BadPayload::NotAnOption),
        TypeCode::String => {
            if text.len() > MAX_TEXT {
                return Err(BadPayload::TooLong);
            }
            Ok(Value::Str(text.to_owned()))
        }
        _ => Err(BadPayload::NoCommands),
    }
}

/// The value an entity shows: an enum point's option name for its index, else the value.
pub fn shown_value(meta: Option<&PointMeta>, v: &Value) -> Value {
    let Some(m) = meta.filter(|m| m.ty == TypeCode::Enum) else {
        return v.clone();
    };
    v.to_int::<usize>()
        .ok()
        .and_then(|i| m.options.get(i))
        .map_or_else(|| v.clone(), |o| Value::Str(o.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(ty: TypeCode) -> PointMeta {
        PointMeta {
            ty,
            unit: None,
            options: vec!["auto".into(), "manual".into()],
            writable: true,
            min: None,
            max: None,
            precision: None,
            display: None,
        }
    }

    #[test]
    fn commands_become_values_of_the_point_type() {
        let n = meta(TypeCode::Number);
        assert_eq!(command_value(&n, b"21"), Ok(Value::Int(21)));
        assert_eq!(command_value(&n, b" 21.5 "), Ok(Value::Float(21.5)));
        assert_eq!(command_value(&n, b"NaN"), Err(BadPayload::NotNumber));
        assert_eq!(command_value(&n, b"x"), Err(BadPayload::NotNumber));
        let b = meta(TypeCode::Bool);
        assert_eq!(command_value(&b, b"ON"), Ok(Value::Bool(true)));
        assert_eq!(command_value(&b, b"off"), Ok(Value::Bool(false)));
        assert_eq!(command_value(&b, b"maybe"), Err(BadPayload::NotOnOff));
        let e = meta(TypeCode::Enum);
        assert_eq!(command_value(&e, b"manual"), Ok(Value::UInt(1)));
        assert_eq!(command_value(&e, b"Manual"), Err(BadPayload::NotAnOption));
        let t = meta(TypeCode::String);
        assert_eq!(command_value(&t, b"hi"), Ok(Value::Str("hi".into())));
        assert_eq!(command_value(&t, &[b'a'; 256]), Err(BadPayload::TooLong));
        assert_eq!(command_value(&t, &[0xff]), Err(BadPayload::NotUtf8(0)));
        assert_eq!(
            command_value(&meta(TypeCode::Map), b"{}"),
            Err(BadPayload::NoCommands)
        );
    }

    #[test]
    fn meta_is_read_once() {
        let m = NodeMeta::leaf(TypeCode::Number)
            .unit("°C")
            .writable(Writable::Write)
            .cfg("min", 5u64)
            .cfg("max", 30.5)
            .cfg("precision", 1u64)
            .display("Supply");
        let p = point_meta(&m).unwrap();
        assert_eq!(p.unit.as_deref(), Some("°C"));
        assert!(p.writable);
        assert_eq!(
            (p.min, p.max, p.precision),
            (Some(5.0), Some(30.5), Some(1))
        );
        assert_eq!(p.display.as_deref(), Some("Supply"));
        let ro = NodeMeta::leaf(TypeCode::Bool).writable(Writable::Config);
        assert!(!point_meta(&ro).unwrap().writable, "config is not write");
        assert!(point_meta(&NodeMeta::folder()).is_none());
        let e = meta(TypeCode::Enum);
        assert_eq!(
            shown_value(Some(&e), &Value::UInt(1)),
            Value::Str("manual".into())
        );
        assert_eq!(shown_value(Some(&e), &Value::UInt(7)), Value::UInt(7));
        assert_eq!(shown_value(None, &Value::UInt(1)), Value::UInt(1));
    }
}
