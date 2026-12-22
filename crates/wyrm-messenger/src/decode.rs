//! The arguments the core reads beyond the forms of [`crate::model::Form`]: a send's file;
//! and the typed values a form's fields are (a field of another type is refused).

use wyrm_core::args::{ArgValue, Fault};
use wyrm_core::decode::{DecodeError, Record};
use wyrm_core::{Status, TypeCode, Value};
use wyrm_link_api::AppError;

use crate::api::Attachment;
use crate::error::{FieldError, ModelError};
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

/// An `add_*` form: its `name` (required text) taken out, the rest of its fields.
pub(crate) fn named(m: Map) -> Result<(String, Map), DecodeError> {
    let mut r = Record::of(m);
    let name = r
        .opt::<FormText>("name")?
        .and_then(|t| t.0)
        .ok_or_else(|| DecodeError::new("name", Fault::Missing))?;
    Ok((name, r.rest()))
}

/// A stored definition: its `name` and the rest, the fields of its form.
#[derive(Debug)]
pub(crate) struct Stored {
    pub name: String,
    pub fields: Map,
}

/// The text field `k` of a stored map taken out; absent, `null` and empty are refused.
fn stored_text(r: &mut Record, k: &str) -> Result<String, FieldError> {
    match r.opt::<FormText>(k) {
        Ok(t) => t
            .and_then(|t| t.0)
            .ok_or_else(|| FieldError::Required(k.to_owned())),
        Err(_) => Err(FieldError::Text(k.to_owned())),
    }
}

/// A stored recipient, template or chat user (`what` names it in the error).
pub(crate) fn stored(what: &'static str, v: &Value) -> Result<Stored, ModelError> {
    let Value::Map(m) = v else {
        return Err(ModelError::NotAMap(what));
    };
    let mut r = Record::of(m.clone());
    let name = stored_text(&mut r, "name")?;
    Ok(Stored {
        name,
        fields: r.rest(),
    })
}

/// A stored bot, and the name of the platform it was made for.
pub(crate) fn stored_bot(v: &Value) -> Result<(Stored, String), ModelError> {
    let Value::Map(m) = v else {
        return Err(ModelError::NotAMap("bot"));
    };
    let mut r = Record::of(m.clone());
    let name = stored_text(&mut r, "name")?;
    let platform = stored_text(&mut r, "kind")?;
    Ok((
        Stored {
            name,
            fields: r.rest(),
        },
        platform,
    ))
}

/// The whole number `k` of a stored map; absent and `null` are `None`.
pub(crate) fn whole<T>(m: &Map, k: &str) -> Result<Option<T>, FieldError>
where
    T: ArgValue,
{
    match field::<T>(m, k) {
        Ok(n) => Ok(n),
        Err(Fault::Int(e)) => Err(FieldError::Int(k.to_owned(), e)),
        Err(_) => Err(FieldError::Whole(k.to_owned())),
    }
}

wyrm_core::name_enum! {
    /// A template send's own fields: no placeholder of a template may take their names.
    pub(crate) enum SendField as "send field" without codec {
        To => "to",
        Update => "update",
        Vars => "vars",
    }
}

/// A send's `to` taken out: its recipients, empty when not given.
pub(crate) fn to(r: &mut Record) -> Result<Vec<String>, DecodeError> {
    Ok(r.opt::<TextList>(SendField::To.name())?
        .map(|l| l.0)
        .unwrap_or_default())
}

/// A template send's own fields taken out: `to`, `update` (a message to edit, by the
/// name it was kept under; blank is none) and `vars` (more values for the template,
/// a name given at the top level wins); the rest are the template's values.
#[derive(Debug)]
pub(crate) struct TemplateSend {
    pub to: Vec<String>,
    pub update: Option<String>,
    pub values: Map,
}

pub(crate) fn template_send(m: Map) -> Result<TemplateSend, DecodeError> {
    let mut r = Record::of(m);
    let to = to(&mut r)?;
    let update = r
        .opt::<String>(SendField::Update.name())
        .map_err(|_e| DecodeError::new(SendField::Update.name(), Fault::Type("a name")))?
        .map(|u| u.trim().to_owned())
        .filter(|u| !u.is_empty());
    let vars: Option<Map> = r.opt(SendField::Vars.name())?;
    let mut values = r.rest();
    for (k, x) in vars.unwrap_or_default() {
        values.entry(k).or_insert(x);
    }
    Ok(TemplateSend { to, update, values })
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
            Value::Str(s) => match s.trim().parse::<u64>() {
                Ok(n) => Ok(Self(Some(n))),
                Err(_) => Err(Fault::Type("a whole number")),
            },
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

#[cfg(test)]
mod tests {
    use super::*;

    fn map(kv: &[(&str, Value)]) -> Map {
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect()
    }

    #[test]
    fn a_send_takes_its_own_fields_and_refuses_them_of_another_type() {
        let a = template_send(map(&[
            ("to", "ops, night".into()),
            ("update", Value::from("  last ")),
            (
                "vars",
                Value::Map(map(&[("x", 1u64.into()), ("y", 2u64.into())])),
            ),
            ("x", 9u64.into()),
        ]))
        .unwrap();
        assert_eq!(a.to, ["ops", "night"]);
        assert_eq!(a.update.as_deref(), Some("last"));
        assert_eq!(a.values, map(&[("x", 9u64.into()), ("y", 2u64.into())]));
        for (k, v) in [
            ("to", Value::UInt(1)),
            ("update", Value::UInt(1)),
            ("vars", Value::from("x=1")),
        ] {
            assert_eq!(template_send(map(&[(k, v)])).unwrap_err().path, k);
        }
        let (name, rest) = named(map(&[("name", " a ".into()), ("chat", "1".into())])).unwrap();
        assert_eq!((name.as_str(), rest), (" a ", map(&[("chat", "1".into())])));
        assert_eq!(
            named(map(&[("name", "".into())])).unwrap_err().fault,
            Fault::Missing
        );
        assert_eq!(
            named(map(&[("name", Value::Bool(true))])).unwrap_err().path,
            "name"
        );
    }
}
