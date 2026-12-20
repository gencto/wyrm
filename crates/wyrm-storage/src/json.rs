//! Export and import of a storage subtree as JSON, the shape a DSA broker
//! uses for `/data` (ADR 0017): `$type` is a value node's type, `@editor`
//! its editor, `?value` its value, any other key whose value is an object
//! is a child. Binary values are `{"$hex": "…"}`; other `$`/`@` keys
//! (a DSA export's `$is`, `$name`, …) are ignored on import.

use crate::store::Rec;
use crate::{check_value, Limits, ValueEditor, ValueType};
use serde::Deserialize as _;
use serde_json::{Map, Number, Value as Json};
use std::collections::BTreeMap;
use wyrm_core::keyspace::validate_segment;
use wyrm_core::Value;
use wyrm_link_sdk::{LinkError, Result};

const HEX: &str = "$hex";

/// A WYRM value as JSON. Non-finite floats become `null` (JSON has none).
pub fn to_json(v: &Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => Json::Number((*i).into()),
        Value::UInt(u) => Json::Number((*u).into()),
        Value::Float(f) => Number::from_f64(*f).map_or(Json::Null, Json::Number),
        Value::Str(s) => Json::String(s.clone()),
        Value::Bytes(b) => {
            let mut m = Map::new();
            m.insert(HEX.into(), Json::String(hex::encode(b)));
            Json::Object(m)
        }
        Value::Array(a) => Json::Array(a.iter().map(to_json).collect()),
        Value::Map(m) => Json::Object(m.iter().map(|(k, v)| (k.clone(), to_json(v))).collect()),
    }
}

/// `{"$hex": "…"}` and no other name: binary.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct HexValue {
    #[serde(rename = "$hex")]
    hex: String,
}

/// JSON as a WYRM value; `{"$hex": "…"}` alone is binary.
pub fn from_json(j: &Json) -> Result<Value> {
    Ok(match j {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => match (n.as_u64(), n.as_i64(), n.as_f64()) {
            (Some(u), _, _) => Value::UInt(u),
            (_, Some(i), _) => Value::Int(i),
            (_, _, Some(f)) => Value::Float(f),
            _ => return Err(LinkError::invalid_parameter("number out of range")),
        },
        Json::String(s) => Value::Str(s.clone()),
        Json::Array(a) => Value::Array(a.iter().map(from_json).collect::<Result<_>>()?),
        Json::Object(m) => match HexValue::deserialize(j) {
            Ok(HexValue { hex }) => Value::Bytes(
                hex::decode(hex).map_err(|_| LinkError::invalid_parameter("$hex: not hex"))?,
            ),
            Err(_) => Value::Map(
                m.iter()
                    .map(|(k, v)| Ok((k.clone(), from_json(v)?)))
                    .collect::<Result<_>>()?,
            ),
        },
    })
}

/// Why a subtree does not export.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ExportError {
    /// The text would pass this many bytes.
    #[error("more than {0} bytes")]
    TooLarge(usize),
    /// A node below `path` is named like a node's own field (`$type`,
    /// `@editor`, `?value`): its JSON would land on its parent's field. Every
    /// name is checked when it is made (`keyspace::validate_segment`), so
    /// only a store written without that check holds one.
    #[error("{0}: a node named like a node's field ($…, @…, ?…) cannot be exported")]
    FieldName(String),
}

/// The subtree at `path` (`nodes` holds it, `path` itself included) as
/// JSON text: the node's own fields and its children, nested. Refused once
/// the text would pass `max` bytes (counted while it is built, so a large
/// subtree never becomes a large tree in memory), and for a node named like
/// a field.
pub fn export(path: &str, nodes: &[(String, Rec)], max: usize) -> Result<String, ExportError> {
    fn node(rec: Option<&Rec>) -> Map<String, Json> {
        let mut m = Map::new();
        if let Some(r) = rec {
            if let Some(t) = r.ty {
                m.insert("$type".into(), Json::String(t.name().into()));
            }
            if let Some(e) = &r.editor {
                m.insert("@editor".into(), Json::String(e.clone()));
            }
            if let Some(v) = &r.value {
                m.insert("?value".into(), to_json(v));
            }
        }
        m
    }
    // Paths sort parents first, so every parent object exists when a
    // child is placed; a stack keeps the open objects down to the child.
    let base = |p: &str| -> Vec<String> {
        let rel = if path.is_empty() {
            p
        } else {
            p.strip_prefix(path).unwrap_or(p).trim_start_matches('/')
        };
        if rel.is_empty() {
            Vec::new()
        } else {
            rel.split('/').map(str::to_owned).collect()
        }
    };
    let own = nodes.iter().find(|(p, _)| p == path).map(|(_, r)| r);
    let mut root = node(own);
    let mut size = Json::Object(root.clone()).to_string().len();
    for (p, r) in nodes {
        let segs = base(p);
        let Some((last, parents)) = segs.split_last() else {
            continue;
        };
        if segs.iter().any(|s| s.starts_with(['$', '@', '?'])) {
            return Err(ExportError::FieldName(p.clone()));
        }
        let obj = node(Some(r));
        // At least the object, its quoted name and `:` (commas aside), so
        // passing `max` here means the text passes it too.
        size += Json::Object(obj.clone()).to_string().len() + last.len() + 3;
        if size > max {
            return Err(ExportError::TooLarge(max));
        }
        let mut at = &mut root;
        for s in parents {
            at = match at
                .entry(s.clone())
                .or_insert_with(|| Json::Object(Map::new()))
            {
                Json::Object(m) => m,
                // a parent's own field (names are checked above): never a child
                _ => return Err(ExportError::FieldName(p.clone())),
            };
        }
        at.insert(last.clone(), Json::Object(obj));
    }
    let text = Json::Object(root).to_string();
    if text.len() > max {
        return Err(ExportError::TooLarge(max));
    }
    Ok(text)
}

/// Nodes of an import into the folder `path`, parents first, checked
/// against the limits: names, types, editors, values, depth.
pub fn import(path: &str, text: &str, limits: &Limits) -> Result<Vec<(String, Rec)>> {
    if text.len() > limits.import_bytes {
        return Err(LinkError::new(
            wyrm_core::Status::OutOfRange,
            format!("import: more than {} bytes", limits.import_bytes),
        ));
    }
    let j: Json = serde_json::from_str(text)
        .map_err(|e| LinkError::invalid_parameter(format!("import: {e}")))?;
    let Json::Object(top) = j else {
        return Err(LinkError::invalid_parameter("import: not a JSON object"));
    };
    let mut out = Vec::new();
    children(path, &top, limits, &mut out)?;
    Ok(out)
}

fn children(
    parent: &str,
    m: &Map<String, Json>,
    limits: &Limits,
    out: &mut Vec<(String, Rec)>,
) -> Result<()> {
    let sorted: BTreeMap<&String, &Json> = m.iter().collect();
    for (name, j) in sorted {
        if name.starts_with(['$', '@', '?']) {
            continue;
        }
        let Json::Object(child) = j else {
            continue;
        };
        validate_segment(name).map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
        let path = if parent.is_empty() {
            name.clone()
        } else {
            format!("{parent}/{name}")
        };
        limits.check_depth(&path)?;
        if out.len() >= limits.nodes {
            return Err(limits.too_many());
        }
        let rec = record(&path, j, limits)?;
        let folder = rec.is_folder();
        out.push((path.clone(), rec));
        if folder {
            children(&path, child, limits, out)?;
        } else if child
            .iter()
            .any(|(k, v)| !k.starts_with(['$', '@', '?']) && v.is_object())
        {
            return Err(LinkError::invalid_parameter(format!(
                "import: value {path} has children"
            )));
        }
    }
    Ok(())
}

/// A node's own fields in a `/data` export; its other names are its children.
#[derive(serde::Deserialize)]
struct NodeFields {
    #[serde(rename = "$type")]
    ty: Option<String>,
    #[serde(rename = "@editor")]
    editor: Option<String>,
    /// `null` is no value.
    #[serde(rename = "?value")]
    value: Option<Json>,
}

fn record(path: &str, node: &Json, limits: &Limits) -> Result<Rec> {
    let bad = |what: &str| LinkError::invalid_parameter(format!("import: {path}: {what}"));
    let fields = NodeFields::deserialize(node).map_err(|e| bad(&format!("$type, @editor: {e}")))?;
    let ty = match fields.ty {
        None => None,
        Some(t) => Some(
            ValueType::from_name(&t)
                .ok_or_else(|| bad("unknown $type"))?
                .code(),
        ),
    };
    let editor = match fields.editor {
        None => None,
        Some(e) => ValueEditor::from_name(&e)
            .ok_or_else(|| bad("unknown @editor"))?
            .stored(),
    };
    let value = fields.value.as_ref().map(from_json).transpose()?;
    let Some(ty) = ty else {
        // A DSA export gives every node a value slot; a folder has none.
        if value.is_some() || editor.is_some() {
            return Err(bad("a value needs $type"));
        }
        return Ok(Rec::folder());
    };
    if let Some(v) = &value {
        check_value(ty, v, limits).map_err(|e| bad(&e.message))?;
    }
    Ok(Rec {
        ty: Some(ty),
        editor,
        value,
        t: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wyrm_core::TypeCode;

    #[test]
    fn values_round_trip() {
        let mut m = BTreeMap::new();
        m.insert("b".to_owned(), Value::Bytes(vec![1, 2, 255]));
        m.insert("n".to_owned(), Value::Int(-3));
        let v = Value::Array(vec![
            Value::Map(m),
            Value::Float(1.5),
            Value::UInt(7),
            Value::Str("x".into()),
            Value::Bool(true),
            Value::Null,
        ]);
        assert_eq!(from_json(&to_json(&v)).unwrap(), v);
        assert_eq!(to_json(&Value::Float(f64::NAN)), Json::Null);
    }

    #[test]
    fn export_then_import() {
        let num = Rec {
            ty: Some(TypeCode::Number),
            editor: None,
            value: Some(Value::Float(21.5)),
            t: Some(5),
        };
        let note = Rec {
            ty: Some(TypeCode::String),
            editor: Some("textarea".into()),
            value: None,
            t: None,
        };
        let nodes = vec![
            ("a".to_owned(), Rec::folder()),
            ("a/b".to_owned(), Rec::folder()),
            ("a/b/t".to_owned(), num.clone()),
            ("a/note".to_owned(), note.clone()),
        ];
        let text = export("a", &nodes, usize::MAX).unwrap();
        assert_eq!(
            export("a", &nodes, text.len() - 1),
            Err(ExportError::TooLarge(text.len() - 1))
        );
        assert_eq!(
            export("a", &nodes, text.len()).as_deref(),
            Ok(text.as_str())
        );
        let j: Json = serde_json::from_str(&text).unwrap();
        assert_eq!(j["b"]["t"]["$type"], "number");
        assert_eq!(j["b"]["t"]["?value"], 21.5);
        assert_eq!(j["note"]["@editor"], "textarea");

        let got = import("c", &text, &Limits::default()).unwrap();
        let want = vec![
            ("c/b".to_owned(), Rec::folder()),
            ("c/b/t".to_owned(), Rec { t: None, ..num }),
            ("c/note".to_owned(), note),
        ];
        assert_eq!(got, want);
    }

    /// A store written without the name check (an old store, a restore) may hold a node
    /// named like a field. Its export is refused with the node's path; it panicked the
    /// storage link before (`unreachable!`), and a leaf of that name overwrote its parent's
    /// field without a word.
    #[test]
    fn a_node_named_like_a_field_refuses_the_export() {
        let value = Rec {
            ty: Some(TypeCode::Number),
            editor: None,
            value: Some(Value::Float(1.0)),
            t: None,
        };
        let below = vec![
            ("a".to_owned(), Rec::folder()),
            ("a/x".to_owned(), value.clone()),
            ("a/x/?value".to_owned(), Rec::folder()),
            ("a/x/?value/y".to_owned(), value.clone()),
        ];
        assert_eq!(
            export("a", &below, usize::MAX),
            Err(ExportError::FieldName("a/x/?value".into()))
        );
        let leaf = vec![
            ("a".to_owned(), Rec::folder()),
            ("a/x".to_owned(), value.clone()),
            ("a/x/$type".to_owned(), value),
        ];
        assert_eq!(
            export("a", &leaf, usize::MAX),
            Err(ExportError::FieldName("a/x/$type".into()))
        );
    }

    #[test]
    fn import_refuses_bad_input() {
        let l = Limits::default();
        assert!(import("", "[1]", &l).is_err());
        assert!(import("", r#"{"a b": {}}"#, &l).is_err());
        assert!(import("", r#"{"x": {"$type": "weird"}}"#, &l).is_err());
        let e = import("", r#"{"x": {"$type": 5}}"#, &l).unwrap_err();
        assert!(
            e.message
                .starts_with("import: x: $type, @editor: invalid type"),
            "{}",
            e.message
        );
        // another exporter's own field is left
        assert!(import(
            "",
            r#"{"x": {"$type": "number", "$is": "node", "?value": 1}}"#,
            &l
        )
        .is_ok());
        assert!(import("", r#"{"x": {"$type": "number", "?value": "no"}}"#, &l).is_err());
        assert!(import("", r#"{"x": {"?value": 1}}"#, &l).is_err());
        assert!(import("", r#"{"x": {"$type": "bool", "y": {}}}"#, &l).is_err());
        // DSA leftovers are ignored.
        let ok = import(
            "",
            r#"{"$is": "node", "x": {"$is": "broker/dataNode"}}"#,
            &l,
        )
        .unwrap();
        assert_eq!(ok, vec![("x".to_owned(), Rec::folder())]);
        let deep = (0..=l.depth).fold(String::from("{}"), |acc, _| format!(r#"{{"d": {acc}}}"#));
        assert!(import("", &deep, &l).is_err());
        let small = Limits {
            nodes: 1,
            ..Limits::default()
        };
        assert!(import("", r#"{"a": {}, "b": {}}"#, &small).is_err());
    }
}
