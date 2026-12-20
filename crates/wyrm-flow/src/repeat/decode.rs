//! The readers of the `repeat` and `map` blocks' config and of the labels they take (docs/rust-rules.md
//! rule 7: one typed decoder per `Value` shape, in a `decode.rs`).

use super::{RepeatParam, MAX_LABEL};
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

/// `key`: the column that labels the instances; `None` when it is left out (no label).
pub(crate) fn key_column(cfg: &Map) -> Option<&str> {
    match cfg.get(RepeatParam::Key.name()) {
        Some(Value::Str(s)) if !s.is_empty() => Some(s),
        _ => None,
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

/// A row's label: a non-empty text, cut to [`MAX_LABEL`] characters, or a whole number (its
/// decimal text). Anything else is no label; the row runs all the same.
pub(crate) fn label(v: &Value) -> Option<String> {
    match v {
        Value::Str(s) if !s.is_empty() => Some(s.chars().take(MAX_LABEL).collect()),
        Value::UInt(u) => Some(u.to_string()),
        Value::Int(i) => Some(i.to_string()),
        _ => None,
    }
}

/// An internal port of an instance's output, `__o<slot>.<output>`: the slot and the output.
pub(super) fn output_port(port: &str) -> Option<(u64, &str)> {
    let (slot, name) = port.strip_prefix(super::OUT_PORT)?.split_once('.')?;
    Some((slot.parse().ok()?, name))
}

/// `columns` of the `map` block: unique names `[A-Za-z0-9_]+`, at most [`super::map::MAX_COLUMNS`]; absent is none.
pub(crate) fn map_columns(cfg: &Map) -> Result<Vec<String>, ConfigError> {
    let list = match cfg.get(super::map::MapParam::Columns.name()) {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(a)) if a.len() <= super::map::MAX_COLUMNS => a,
        Some(_) => return Err(ConfigError::MapColumns),
    };
    let mut out: Vec<String> = Vec::with_capacity(list.len());
    for v in list {
        match v {
            Value::Str(n)
                if !n.is_empty()
                    && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                    && !out.contains(n) =>
            {
                out.push(n.clone());
            }
            _ => return Err(ConfigError::MapColumns),
        }
    }
    Ok(out)
}
