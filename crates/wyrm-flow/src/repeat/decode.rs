//! The readers of the `repeat` block's config and of the row keys it takes (docs/rust-rules.md
//! rule 7: one typed decoder per `Value` shape, in a `decode.rs`).

use super::{RepeatParam, DEFAULT_KEY, MAX_KEY};
use crate::def::Map;
use crate::nodes::ConfigError;
use std::collections::BTreeMap;
use wyrm_core::Value;

/// `block` as written; `None` when it is none or no text.
pub(crate) fn block(cfg: &Map) -> Option<&str> {
    match cfg.get(RepeatParam::Block.name()) {
        Some(Value::Str(s)) => Some(s),
        _ => None,
    }
}

/// `key`: the column that keys the rows, [`DEFAULT_KEY`] when it is left out.
pub(crate) fn key_column(cfg: &Map) -> &str {
    match cfg.get(RepeatParam::Key.name()) {
        Some(Value::Str(s)) => s,
        _ => DEFAULT_KEY,
    }
}

/// `columns`: `{<block input>: <column>}`, each a non-empty text; absent is none.
pub(crate) fn columns(cfg: &Map) -> Result<BTreeMap<String, String>, ConfigError> {
    match cfg.get(RepeatParam::Columns.name()) {
        None | Some(Value::Null) => Ok(BTreeMap::new()),
        Some(Value::Map(m)) => m
            .iter()
            .map(|(k, v)| match v {
                Value::Str(c) if !c.is_empty() => Ok((k.clone(), c.clone())),
                _ => Err(ConfigError::RepeatColumns),
            })
            .collect(),
        Some(_) => Err(ConfigError::RepeatColumns),
    }
}

/// `values`: `{<block input>: <constant>}` (as an instance of a custom block takes them);
/// absent is none.
pub(crate) fn values(cfg: &Map) -> Result<Option<&Map>, ConfigError> {
    match cfg.get(RepeatParam::Values.name()) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Map(m)) => Ok(Some(m)),
        Some(_) => Err(ConfigError::RepeatValues),
    }
}

/// A row's key as text: a non-empty text of at most [`MAX_KEY`] bytes, or a whole number
/// (its decimal text). Anything else keys no row.
pub(crate) fn row_key(v: &Value) -> Option<String> {
    let k = match v {
        Value::Str(s) => s.clone(),
        Value::UInt(u) => u.to_string(),
        Value::Int(i) => i.to_string(),
        _ => return None,
    };
    (!k.is_empty() && k.len() <= MAX_KEY).then_some(k)
}

/// An internal port of an instance's output, `__o<slot>.<output>`: the slot and the output.
pub(super) fn output_port(port: &str) -> Option<(u64, &str)> {
    let (slot, name) = port.strip_prefix(super::OUT_PORT)?.split_once('.')?;
    Some((slot.parse().ok()?, name))
}
