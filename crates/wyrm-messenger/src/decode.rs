//! The arguments the core reads beyond the forms of [`crate::model::Form`]: a send's file;
//! and the typed values a form's fields are (a field of another type is refused).

use wyrm_core::args::{ArgValue, Fault};
use wyrm_core::{Status, TypeCode, Value};
use wyrm_link_api::AppError;

use crate::api::Attachment;
use crate::model::{self, Map, MsgKind};

fn invalid(msg: impl Into<String>) -> AppError {
    AppError::new(Status::InvalidParameter, msg)
}

/// A send's `file` (bytes) and `file_name`: the attachment, `None` without a file.
pub fn file_arg(vars: &Map, kind: MsgKind) -> Result<Option<Attachment>, AppError> {
    let data = match vars.get("file") {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Bytes(b)) => b.clone(),
        Some(_) => return Err(invalid("file: the file's bytes")),
    };
    let name = match vars.get("file_name") {
        Some(Value::Str(n)) if !n.trim().is_empty() => n.trim().to_owned(),
        _ if kind == MsgKind::Photo => "photo.jpg".to_owned(),
        _ => "file.bin".to_owned(),
    };
    if !model::file_name_ok(&name) {
        return Err(invalid(model::file_name_error(&name)));
    }
    Ok(Some(Attachment {
        mime: model::mime_of(&name),
        name,
        data,
    }))
}

/// The field `k` of a form as a `T`; absent and `null` are `None`.
pub(crate) fn field<T: ArgValue>(m: &Map, k: &str) -> Result<Option<T>, Fault> {
    match m.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => T::from_value(&mut v.clone()).map(Some),
    }
}

/// Text of a form, or a whole number written as text; empty text is `None`.
pub(crate) struct FormText(pub Option<String>);

impl ArgValue for FormText {
    const TYPE: TypeCode = TypeCode::String;
    fn from_value(v: &mut Value) -> Result<Self, Fault> {
        match v {
            Value::Str(s) if s.trim().is_empty() => Ok(Self(None)),
            Value::Str(s) => Ok(Self(Some(std::mem::take(s)))),
            Value::Int(i) => Ok(Self(Some(i.to_string()))),
            Value::UInt(u) => Ok(Self(Some(u.to_string()))),
            _ => Err(Fault::Type("text")),
        }
    }
}

/// A whole number of a form, or its digits as text; empty text is `None`.
pub(crate) struct FormUint(pub Option<u64>);

impl ArgValue for FormUint {
    const TYPE: TypeCode = TypeCode::Number;
    fn from_value(v: &mut Value) -> Result<Self, Fault> {
        match v {
            Value::UInt(_) | Value::Int(_) | Value::Float(_) => {
                v.to_int().map(|n| Self(Some(n))).map_err(Fault::Int)
            }
            Value::Str(s) if s.trim().is_empty() => Ok(Self(None)),
            Value::Str(s) => s
                .trim()
                .parse::<u64>()
                .map(|n| Self(Some(n)))
                .map_err(|_| Fault::Type("a whole number")),
            _ => Err(Fault::Type("a whole number")),
        }
    }
}

/// A flag of a form: `true`/`false`, also as text; empty text is `None`.
pub(crate) struct Flag(pub Option<bool>);

impl ArgValue for Flag {
    const TYPE: TypeCode = TypeCode::Bool;
    fn from_value(v: &mut Value) -> Result<Self, Fault> {
        match v {
            Value::Bool(b) => Ok(Self(Some(*b))),
            Value::Str(s) => match s.trim() {
                "" => Ok(Self(None)),
                "true" => Ok(Self(Some(true))),
                "false" => Ok(Self(Some(false))),
                _ => Err(Fault::Type("true or false")),
            },
            _ => Err(Fault::Type("true or false")),
        }
    }
}

/// A list of text: an array of text (each item trimmed), or one text with an item per
/// line or comma (empty items dropped).
pub(crate) struct TextList(pub Vec<String>);

impl ArgValue for TextList {
    const TYPE: TypeCode = TypeCode::Array;
    fn from_value(v: &mut Value) -> Result<Self, Fault> {
        match v {
            Value::Str(s) => Ok(Self(
                s.split(['\n', ','])
                    .map(|x| x.trim().to_owned())
                    .filter(|x| !x.is_empty())
                    .collect(),
            )),
            Value::Array(a) => trimmed(a).map(Self),
            _ => Err(Fault::Type("a list of text")),
        }
    }
}

/// Lines of text: an array of text (each item trimmed), or one text with a line each
/// (empty lines dropped).
pub(crate) struct Lines(pub Vec<String>);

impl ArgValue for Lines {
    const TYPE: TypeCode = TypeCode::Array;
    fn from_value(v: &mut Value) -> Result<Self, Fault> {
        match v {
            Value::Str(s) => Ok(Self(
                s.lines()
                    .map(|l| l.trim().to_owned())
                    .filter(|l| !l.is_empty())
                    .collect(),
            )),
            Value::Array(a) => trimmed(a).map(Self),
            _ => Err(Fault::Type("lines of text")),
        }
    }
}

/// Every item of `a` as trimmed text.
fn trimmed(a: &[Value]) -> Result<Vec<String>, Fault> {
    a.iter()
        .map(|v| match v {
            Value::Str(s) => Ok(s.trim().to_owned()),
            _ => Err(Fault::Type("text")),
        })
        .collect()
}
