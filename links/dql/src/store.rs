//! The host store (ADR 0023) of the DQL link: `index` (CBOR array of the stored query ids; the
//! store has no key listing) and `q/<id>` (the definition, CBOR of a map). Ad-hoc queries are
//! not stored. The export is JSON `wyrm-dql/1`.

use std::collections::BTreeMap;

use wyrm_core::{codec, Status, Value};
use wyrm_link_api::{AppError, Host};

pub const INDEX: &str = "index";
pub const FORMAT: &str = "wyrm-dql/1";

fn key(id: &str) -> String {
    format!("q/{id}")
}

/// A query definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Def {
    pub id: String,
    pub display: String,
    pub text: String,
    pub enabled: bool,
    pub publish_ms: u64,
    /// The whole table is the value `<id>/table` (set with `config`); otherwise `get_table`
    /// answers each caller with the rows it may read (ADR 0025 item 4, owner decision).
    pub publish: bool,
    pub created_by: String,
    /// What its author may do, kept from the call that defined it (ADR 0025 item 4). `None`: a
    /// definition from before it was kept; it does not run.
    pub rights: Option<Rights>,
}

pub use wyrm_link_api::Rights;

impl Def {
    fn to_value(&self) -> Value {
        let s = |v: &str| Value::Str(v.to_owned());
        let mut m = BTreeMap::from([
            ("id".to_owned(), s(&self.id)),
            ("display".to_owned(), s(&self.display)),
            ("text".to_owned(), s(&self.text)),
            ("enabled".to_owned(), Value::Bool(self.enabled)),
            ("publish_ms".to_owned(), Value::UInt(self.publish_ms)),
            ("publish".to_owned(), Value::Bool(self.publish)),
            ("created_by".to_owned(), s(&self.created_by)),
        ]);
        if let Some(r) = &self.rights {
            m.insert("rights".to_owned(), r.to_value());
        }
        Value::Map(m)
    }
}

/// Why the store's index or a stored definition does not read.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{0}")]
    Codec(#[from] codec::CodecError),
    #[error("{0}")]
    Record(#[from] wyrm_core::decode::DecodeError),
    #[error("not in the store")]
    Missing,
}

pub use crate::decode::ExportError;

fn store_err(e: impl std::fmt::Display) -> AppError {
    AppError::new(Status::InternalError, e.to_string())
}

pub fn load_index(host: &dyn Host) -> Result<Vec<String>, StoreError> {
    let Some(b) = host.store_get(INDEX) else {
        return Ok(Vec::new());
    };
    let v = codec::from_slice::<Value>(&b)?;
    Ok(wyrm_core::decode::list("index", v, |path, v| {
        wyrm_core::decode::item(&path, v)
    })?)
}

pub fn put_index(host: &mut dyn Host, ids: &[String]) -> Result<(), AppError> {
    let v = Value::Array(ids.iter().cloned().map(Value::Str).collect());
    host.store_put(INDEX, &codec::to_vec(&v).map_err(store_err)?)
}

pub fn load_def(host: &dyn Host, id: &str) -> Result<Def, StoreError> {
    let b = host.store_get(&key(id)).ok_or(StoreError::Missing)?;
    let v = codec::from_slice::<Value>(&b)?;
    Ok(crate::decode::def(v)?)
}

pub fn put_def(host: &mut dyn Host, def: &Def) -> Result<(), AppError> {
    host.store_put(
        &key(&def.id),
        &codec::to_vec(&def.to_value()).map_err(store_err)?,
    )
}

pub fn delete_def(host: &mut dyn Host, id: &str) {
    host.store_delete(&key(id));
}

pub fn to_json(def: &Def) -> String {
    serde_json::json!({
        "format": FORMAT,
        "id": def.id,
        "display": def.display,
        "text": def.text,
        "enabled": def.enabled,
        "publish_ms": def.publish_ms,
        "publish": def.publish,
    })
    .to_string()
}

pub fn from_json(s: &str) -> Result<Def, ExportError> {
    crate::decode::export(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wyrm_core::Perm;

    #[test]
    fn defs_round_trip() {
        let d = Def {
            id: "q".into(),
            display: "Q".into(),
            text: "list wy/s/downstream".into(),
            enabled: false,
            publish_ms: 250,
            publish: true,
            created_by: "user:ann".into(),
            rights: Some(Rights {
                site: "s".into(),
                grants: vec![("wy/s/downstream/**".into(), Perm::Read)],
            }),
        };
        assert_eq!(crate::decode::def(d.to_value()).unwrap(), d);
        // the export carries neither the author nor their rights: an import takes the importer's
        let j = from_json(&to_json(&d)).unwrap();
        assert_eq!(
            j,
            Def {
                created_by: String::new(),
                rights: None,
                ..d.clone()
            }
        );
        assert!(from_json("{}").is_err());
        // a field of the wrong type is refused with its name, never read as a default
        let bad = to_json(&d).replace("\"enabled\":false", "\"enabled\":\"no\"");
        assert!(from_json(&bad)
            .unwrap_err()
            .to_string()
            .starts_with("enabled:"));
        let mut stored = d.to_value();
        if let Value::Map(m) = &mut stored {
            m.insert("publish".into(), Value::from("yes"));
        }
        assert_eq!(crate::decode::def(stored).unwrap_err().path, "publish");
    }
}
