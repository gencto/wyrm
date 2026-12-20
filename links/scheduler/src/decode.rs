//! The typed readers of what the scheduler keeps and imports (docs/rust-rules.md rule 7): the
//! records of its store and the file of `import`. Each field is taken by name through
//! [`Record`]; a value of the wrong type is refused with its name, never read as a default.

use wyrm_core::args::{by_index, by_name, ArgValue, Fault};
use wyrm_core::decode::{item, list, DecodeError, Record};
use wyrm_core::Value;
use wyrm_link_api::{AppError, Rights};
use wyrm_schedule::{value_from_json, Micros, Source, State};

use crate::args::ValueMap;
use crate::invalid;
use crate::store::Outcome;
use crate::targets::{Confirm, TargetFields};

/// A target's last outcome, `o/<schedule>/<target>`.
pub(crate) fn outcome(v: Value) -> Result<Outcome, DecodeError> {
    let mut r = Record::new(v)?;
    Ok(Outcome {
        value: r
            .present("value")
            .ok_or_else(|| DecodeError::new("value", wyrm_core::args::Fault::Missing))?,
        source: r.req("source")?,
        outcome: r.req("outcome")?,
        valid_until: r.opt::<Micros>("valid_until")?,
    })
}

/// The moment a schedule holds, `h/<schedule>`.
pub(crate) fn held(v: Value) -> Result<State, DecodeError> {
    let mut r = Record::new(v)?;
    Ok(State {
        source: Source::Moment {
            id: r.req("event")?,
            at: r.req::<Micros>("at")?,
        },
        value: r
            .present("value")
            .ok_or_else(|| DecodeError::new("value", wyrm_core::args::Fault::Missing))?,
    })
}

/// The ids of the index, `index`.
pub(crate) fn index(v: Value) -> Result<Vec<String>, DecodeError> {
    list("index", v, |path, v| item(&path, v))
}

/// `next_target` of a definition or an export: `None` when absent or null.
pub(crate) fn next_target(def: &Value) -> Result<Option<u32>, AppError> {
    let Ok(mut r) = Record::new(def.clone()) else {
        return Ok(None);
    };
    r.opt::<u64>("next_target")
        .map_err(|_e| invalid("next_target", "a whole number"))?
        .map(|n| {
            u32::try_from(n).map_err(|_e| invalid("next_target", format!("at most {}", u32::MAX)))
        })
        .transpose()
}

/// The file of `import`: this link's export (it has a `format`), else a DSA localschedule
/// export with its `name`.
pub(crate) enum ImportFile {
    Own(Value),
    Dsa { name: Option<String> },
}

pub(crate) fn import_file(json: &str) -> Result<ImportFile, AppError> {
    let parsed: serde_json::Value =
        serde_json::from_str(json).map_err(|e| invalid("json", format!("not valid JSON: {e}")))?;
    let v = value_from_json(&parsed);
    let mut r = match Record::new(v.clone()) {
        Ok(r) => r,
        // not an object: the DSA reader says why
        Err(_not_a_map) => return Ok(ImportFile::Dsa { name: None }),
    };
    if r.has("format") {
        return Ok(ImportFile::Own(v));
    }
    // a name that is no text is no id: the caller asks for one
    Ok(ImportFile::Dsa {
        name: r.opt::<String>("name").ok().flatten(),
    })
}

/// The `targets` of a definition or an export: `null` is none.
pub(crate) fn targets(v: Value) -> Result<Vec<Value>, DecodeError> {
    match v {
        Value::Null => Ok(Vec::new()),
        v => list("targets", v, |_path, t| Ok(t)),
    }
}

/// A target as a definition keeps it or an export carries it.
pub(crate) struct StoredTarget {
    pub id: String,
    pub created_by: String,
    pub rights: Option<Rights>,
    pub enabled: bool,
    pub fields: TargetFields,
}

/// `confirm` as stored: its name, or the index of the choice.
fn confirm(v: &mut Value) -> Result<Confirm, Fault> {
    let one_of = Fault::Type("one of read_back, feedback, ack");
    match by_name::<Confirm>(&mut v.clone()) {
        Ok(c) => Ok(c),
        Err(_not_a_name) => by_index::<Confirm>(v).map_err(|_not_an_index| one_of),
    }
}

/// The value of `name` as it is, `null` included, through `f`.
fn present<T>(
    r: &mut Record,
    name: &str,
    f: impl FnOnce(&mut Value) -> Result<T, Fault>,
) -> Result<Option<T>, DecodeError> {
    let path = r.path_of(name);
    r.present(name)
        .map(|mut v| f(&mut v).map_err(|fault| DecodeError::new(path, fault)))
        .transpose()
}

/// One target of `targets`; a field of the wrong type is refused with its name. A `null`
/// map is none, a `null` tolerance the default.
pub(crate) fn target(v: Value) -> Result<StoredTarget, DecodeError> {
    let mut r = Record::new(v)?;
    Ok(StoredTarget {
        id: r.req("id")?,
        created_by: r.or("created_by", String::new())?,
        rights: r.any("rights").as_ref().and_then(Rights::from_value),
        enabled: r.or("enabled", true)?,
        fields: TargetFields {
            point: r.opt("point")?,
            confirm: r.opt_with("confirm", confirm)?,
            feedback: r.opt("feedback")?,
            map: present(&mut r, "map", ValueMap::from_value)?.map(|m| m.0),
            feedback_map: present(&mut r, "feedback_map", ValueMap::from_value)?.map(|m| m.0),
            tolerance: present(&mut r, "tolerance", |v| match v {
                Value::Null => Ok(None),
                v => f64::from_value(v).map(Some),
            })?,
        },
    })
}
