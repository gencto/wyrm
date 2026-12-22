//! The typed readers of what `wyr` reads back from the broker that is no tree
//! node's meta (docs/rust-rules.md rule 7): a flow's `~val`, the answer of
//! the engine's `validate`, a flow definition's head, the rows of the audit
//! journal and of a query's table. Each field is taken by name into its type; a
//! value of the wrong type is refused with the field's name, never read as a
//! default.

use std::collections::BTreeMap;
use wyrm_core::decode::{self, DecodeError, Record};
use wyrm_core::Value;

/// A flow's `~val` (`dataflows/<id>`), the fields `wyr flow` shows.
#[derive(Debug)]
pub(crate) struct FlowVal {
    /// The engine's state code: 0 running, 1 stopped, 2 error.
    pub state: Option<u64>,
    pub version: Option<Value>,
    pub error: Option<String>,
}

pub(crate) fn flow_val(v: Value) -> Result<FlowVal, DecodeError> {
    let mut r = Record::new(v)?;
    Ok(FlowVal {
        state: r.opt("state")?,
        version: r.any("version"),
        error: r.opt("error")?,
    })
}

/// The answer of `dataflows ▸ validate`: `{ok}` or `{ok: false, error}`.
#[derive(Debug)]
pub(crate) struct Validated {
    pub ok: bool,
    pub error: Option<String>,
}

pub(crate) fn validated(v: Value) -> Result<Validated, DecodeError> {
    let mut r = Record::new(v)?;
    Ok(Validated {
        ok: r.or("ok", false)?,
        error: r.opt("error")?,
    })
}

/// A flow definition as `wyr dev` deploys it: the two fields it reads and
/// the rest as written.
#[derive(Debug)]
pub(crate) struct FlowDef {
    pub id: String,
    /// `None`: the file names no version.
    pub version: Option<u64>,
    rest: BTreeMap<String, Value>,
}

pub(crate) fn flow_def(v: Value) -> Result<FlowDef, DecodeError> {
    let mut r = Record::new(v)?;
    Ok(FlowDef {
        id: r.req("id")?,
        version: r.opt("version")?,
        rest: r.rest(),
    })
}

impl FlowDef {
    /// The definition again, with the id and the version as they are now.
    pub fn into_value(self) -> Value {
        let mut m = self.rest;
        m.insert("id".to_owned(), Value::Str(self.id));
        if let Some(v) = self.version {
            m.insert("version".to_owned(), Value::UInt(v));
        }
        Value::Map(m)
    }
}

/// The key a `subscribe` node of a flow names in its own fields; `None` when
/// it names none as text (the key comes from a port).
pub(crate) fn subscribe_key(cfg: &BTreeMap<String, Value>) -> Option<String> {
    Record::of(cfg.clone()).opt("key").ok().flatten()
}

/// One record of `sys/audit ▸ tail`.
#[derive(Debug)]
pub(crate) struct AuditRow {
    /// Seconds since the Unix epoch.
    pub t: Option<u64>,
    pub sub: Option<String>,
    pub op: Option<String>,
    pub key: Option<String>,
    /// The status code.
    pub status: Option<u64>,
    pub detail: Option<String>,
}

/// The answer of `sys/audit ▸ tail`: a list of records, each read by itself,
/// so one that does not read does not hide the others.
pub(crate) fn audit_rows(v: Value) -> Result<Vec<Result<AuditRow, DecodeError>>, DecodeError> {
    decode::list("", v, |path, v| {
        Ok(Record::at(path, v).and_then(|mut r| {
            Ok(AuditRow {
                t: r.opt("t")?,
                sub: r.opt("sub")?,
                op: r.opt("op")?,
                key: r.opt("key")?,
                status: r.opt("status")?,
                detail: r.opt("detail")?,
            })
        }))
    })
}

/// One row of a table whose columns are named at run time: the cells of
/// `columns` in their order, `None` where the row has no such cell. A row
/// that is no map is refused.
pub(crate) fn cells(row: Value, columns: &[String]) -> Result<Vec<Option<Value>>, DecodeError> {
    let mut r = Record::new(row)?;
    Ok(columns.iter().map(|c| r.present(c)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(kv: &[(&str, Value)]) -> Value {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect::<BTreeMap<_, _>>(),
        )
    }

    #[test]
    fn a_field_of_the_wrong_type_is_refused_with_its_name() {
        let v = flow_val(map(&[("state", Value::UInt(2)), ("error", "boom".into())])).unwrap();
        assert_eq!((v.state, v.error.as_deref()), (Some(2), Some("boom")));
        let e = flow_val(map(&[("state", "running".into())])).unwrap_err();
        assert_eq!(e.path, "state");
        let e = validated(map(&[("ok", Value::UInt(1))])).unwrap_err();
        assert_eq!(e.path, "ok");
        assert!(!validated(map(&[])).unwrap().ok);
    }

    #[test]
    fn a_flow_definition_keeps_what_it_does_not_read() {
        let d = flow_def(map(&[
            ("id", "f".into()),
            ("version", Value::UInt(3)),
            ("nodes", map(&[])),
        ]))
        .unwrap();
        assert_eq!((d.id.as_str(), d.version), ("f", Some(3)));
        assert_eq!(
            d.into_value(),
            map(&[
                ("id", "f".into()),
                ("version", Value::UInt(3)),
                ("nodes", map(&[]))
            ])
        );
        let d = flow_def(map(&[("id", "f".into())])).unwrap();
        assert_eq!(d.version, None);
        assert_eq!(d.into_value(), map(&[("id", "f".into())]));
        assert_eq!(flow_def(map(&[])).unwrap_err().to_string(), "id: required");
        assert_eq!(
            flow_def(map(&[("id", Value::UInt(1))])).unwrap_err().path,
            "id"
        );
        let e = flow_def(map(&[("id", "f".into()), ("version", "3".into())])).unwrap_err();
        assert_eq!(e.path, "version");
    }

    #[test]
    fn audit_rows_are_read_one_by_one() {
        let rows = audit_rows(Value::Array(vec![
            map(&[
                ("t", Value::UInt(5)),
                ("sub", "user:a".into()),
                ("status", Value::UInt(0)),
            ]),
            Value::UInt(1),
            map(&[("t", "late".into())]),
        ]))
        .unwrap();
        let r = rows[0].as_ref().unwrap();
        assert_eq!(
            (r.t, r.sub.as_deref(), r.op.as_deref(), r.status),
            (Some(5), Some("user:a"), None, Some(0))
        );
        assert_eq!(rows[1].as_ref().unwrap_err().path, "[1]");
        assert_eq!(rows[2].as_ref().unwrap_err().path, "[2].t");
        assert!(audit_rows(Value::UInt(1)).is_err());
    }

    #[test]
    fn cells_and_subscribe_keys() {
        let cols = ["a".to_owned(), "b".to_owned(), "c".to_owned()];
        let row = map(&[("a", Value::UInt(1)), ("c", Value::Null)]);
        assert_eq!(
            cells(row, &cols).unwrap(),
            vec![Some(Value::UInt(1)), None, Some(Value::Null)]
        );
        assert!(cells(Value::UInt(1), &cols).is_err());
        let cfg = BTreeMap::from([("key".to_owned(), Value::from("downstream/m/x"))]);
        assert_eq!(subscribe_key(&cfg).as_deref(), Some("downstream/m/x"));
        let cfg = BTreeMap::from([("key".to_owned(), Value::UInt(1))]);
        assert_eq!(subscribe_key(&cfg), None);
        assert_eq!(subscribe_key(&BTreeMap::new()), None);
    }
}
