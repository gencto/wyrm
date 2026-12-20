//! The typed values of an upstream's form, of the link's params and of a stored upstream
//! (docs/rust-rules.md rule 7). A form's field is one of the types below, read by [`field`];
//! a value of another type is refused, never read as a default.

use wyrm_core::args::{ArgValue, Fault};
use wyrm_core::decode::{DecodeError, Record};
use wyrm_core::{TypeCode, Value};

use crate::platform::Map;

/// The field `k` of a form as a `T`; absent and `null` are `None`.
pub(crate) fn field<T: ArgValue>(m: &Map, k: &str) -> Result<Option<T>, Fault> {
    match m.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => T::from_value(&mut v.clone()).map(Some),
    }
}

/// Text of a form, trimmed; empty text is `None`.
pub(crate) struct FormText(pub Option<String>);

impl ArgValue for FormText {
    const TYPE: TypeCode = TypeCode::String;
    fn from_value(v: &mut Value) -> Result<Self, Fault> {
        match v {
            Value::Str(s) if s.trim().is_empty() => Ok(Self(None)),
            Value::Str(s) => Ok(Self(Some(s.trim().to_owned()))),
            _ => Err(Fault::Type("text")),
        }
    }
}

/// A number of a form, or its digits as text; empty text is `None`.
pub(crate) struct FormNumber(pub Option<f64>);

impl ArgValue for FormNumber {
    const TYPE: TypeCode = TypeCode::Number;
    fn from_value(v: &mut Value) -> Result<Self, Fault> {
        let bad = Fault::Type("a number");
        match v {
            Value::Str(s) if s.trim().is_empty() => Ok(Self(None)),
            Value::Str(s) => s
                .trim()
                .parse::<f64>()
                .map(|n| Self(Some(n)))
                .map_err(|_bad| bad),
            v => v.as_f64().map(|n| Self(Some(n))).ok_or(bad),
        }
    }
}

/// A flag of a form: `true`/`false`, also as text (`1`/`0`, `on`/`off`, `yes`/`no`); empty
/// text is `None`.
pub(crate) struct FormFlag(pub Option<bool>);

impl ArgValue for FormFlag {
    const TYPE: TypeCode = TypeCode::Bool;
    fn from_value(v: &mut Value) -> Result<Self, Fault> {
        match v {
            Value::Bool(b) => Ok(Self(Some(*b))),
            Value::Str(s) if s.is_empty() => Ok(Self(None)),
            Value::Str(s) => match s.trim().to_ascii_lowercase().as_str() {
                "true" | "1" | "on" | "yes" => Ok(Self(Some(true))),
                "false" | "0" | "off" | "no" => Ok(Self(Some(false))),
                _ => Err(Fault::Type("true or false")),
            },
            _ => Err(Fault::Type("true or false")),
        }
    }
}

/// Keys of a form: an array of text (each trimmed), or text with one key per line, comma,
/// semicolon or space (empty items dropped). The fault says `text keys` for an item of
/// another type, `keys` for a value that is no list and no text.
pub(crate) struct Keys(pub Vec<String>);

impl ArgValue for Keys {
    const TYPE: TypeCode = TypeCode::Array;
    fn from_value(v: &mut Value) -> Result<Self, Fault> {
        match v {
            Value::Array(a) => a
                .iter()
                .map(|v| match v {
                    Value::Str(s) => Ok(s.trim().to_owned()),
                    _ => Err(Fault::Type("text keys")),
                })
                .collect::<Result<_, _>>()
                .map(Self),
            Value::Str(s) => Ok(Self(
                s.split([',', '\n', ';', ' '])
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect(),
            )),
            _ => Err(Fault::Type("keys")),
        }
    }
}

/// A list of values as it is (the link's `upstreams`, each read by `Def::from_value`).
pub(crate) struct List(pub Vec<Value>);

impl ArgValue for List {
    const TYPE: TypeCode = TypeCode::Array;
    fn from_value(v: &mut Value) -> Result<Self, Fault> {
        match v {
            Value::Array(a) => Ok(Self(std::mem::take(a))),
            _ => Err(Fault::Type("an array")),
        }
    }
}

/// A stored or configured upstream: its `name`, whether it comes from the link's params, and
/// the rest (the form's fields).
pub(crate) struct StoredUpstream {
    pub name: String,
    pub from_config: bool,
    pub fields: Map,
}

pub(crate) fn stored_upstream(v: &Value) -> Result<StoredUpstream, DecodeError> {
    let mut r = Record::new(v.clone())?;
    Ok(StoredUpstream {
        name: r.req("name")?,
        from_config: r.or("from_config", false)?,
        fields: r.rest(),
    })
}
