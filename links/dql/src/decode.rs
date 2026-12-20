//! The typed readers of what the DQL link keeps and imports (docs/rust-rules.md rule 7): a
//! stored definition (CBOR) and the export `wyrm-dql/1` (JSON). Each field is taken by name
//! into its type; a value of the wrong type is refused with the field's name, never read as a
//! default.

use serde::de::DeserializeOwned;
use serde_json::{Map as JsonMap, Value as Json};
use wyrm_core::decode::{DecodeError, Record};
use wyrm_core::Value;

use crate::store::{Def, Rights, FORMAT};

/// A stored definition, `q/<id>`.
pub(crate) fn def(v: Value) -> Result<Def, DecodeError> {
    let mut r = Record::new(v)?;
    Ok(Def {
        id: r.req("id")?,
        display: r.or("display", String::new())?,
        text: r.req("text")?,
        enabled: r.or("enabled", true)?,
        publish_ms: r.or("publish_ms", crate::DEFAULT_PUBLISH_MS)?,
        publish: r.or("publish", false)?,
        created_by: r.or("created_by", String::new())?,
        rights: r.any("rights").as_ref().and_then(Rights::from_value),
    })
}

/// Why an export was refused.
#[derive(Debug)]
pub(crate) enum ExportError {
    Json(serde_json::Error),
    NotAnObject,
    Format,
    /// A field of another type.
    Field(&'static str, serde_json::Error),
    /// A required field is absent.
    Missing(&'static str),
}

impl std::fmt::Display for ExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json(e) => write!(f, "{e}"),
            Self::NotAnObject => write!(f, "an object expected"),
            Self::Format => write!(f, "format: {FORMAT} expected"),
            Self::Field(k, e) => write!(f, "{k}: {e}"),
            Self::Missing(k) => write!(f, "{k}: text expected"),
        }
    }
}

/// The field `k` of a JSON object as a `T`; absent and `null` are `None`.
fn field<T: DeserializeOwned>(
    m: &mut JsonMap<String, Json>,
    k: &'static str,
) -> Result<Option<T>, ExportError> {
    match m.remove(k) {
        None | Some(Json::Null) => Ok(None),
        Some(v) => serde_json::from_value(v)
            .map(Some)
            .map_err(|e| ExportError::Field(k, e)),
    }
}

/// The export `wyrm-dql/1`; its author and rights are the importer's.
pub(crate) fn export(s: &str) -> Result<Def, ExportError> {
    let Json::Object(mut m) = serde_json::from_str::<Json>(s).map_err(ExportError::Json)? else {
        return Err(ExportError::NotAnObject);
    };
    if field::<String>(&mut m, "format").ok().flatten().as_deref() != Some(FORMAT) {
        return Err(ExportError::Format);
    }
    Ok(Def {
        id: field(&mut m, "id")?.ok_or(ExportError::Missing("id"))?,
        display: field(&mut m, "display")?.unwrap_or_default(),
        text: field(&mut m, "text")?.ok_or(ExportError::Missing("text"))?,
        enabled: field(&mut m, "enabled")?.unwrap_or(true),
        publish_ms: field(&mut m, "publish_ms")?.unwrap_or(crate::DEFAULT_PUBLISH_MS),
        publish: field(&mut m, "publish")?.unwrap_or(false),
        created_by: String::new(),
        rights: None,
    })
}
