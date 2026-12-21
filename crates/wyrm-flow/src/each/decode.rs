//! The reader of an instance's `each` and the one field an item fills (docs/rust-rules.md
//! rule 7: one typed decoder per `Value` shape, in a `decode.rs`).

use super::{Each, EachError, EachField, Filled, ITEM, MAX_ITEMS, MAX_ITEM_BYTES};
use crate::def::Map;
use std::collections::BTreeSet;
use wyrm_core::Value;

/// `each` as written: `{items: [<text>], input?: <text>}`. Every item is one key segment, at
/// most [`MAX_ITEM_BYTES`] long, unique in the list.
pub(crate) fn parse(v: &Value) -> Result<Each, EachError> {
    let Value::Map(m) = v else {
        return Err(EachError::Shape);
    };
    if let Some(k) = m.keys().find(|k| EachField::from_name(k).is_none()) {
        return Err(EachError::UnknownField { field: k.clone() });
    }
    let list = match m.get(EachField::Items.name()) {
        Some(Value::Array(a)) => a,
        _ => return Err(EachError::Items),
    };
    if list.len() > MAX_ITEMS {
        return Err(EachError::TooMany { count: list.len() });
    }
    let mut seen = BTreeSet::new();
    let mut items = Vec::with_capacity(list.len());
    for (index, v) in list.iter().enumerate() {
        let Value::Str(item) = v else {
            return Err(EachError::NotText { index });
        };
        if item.len() > MAX_ITEM_BYTES {
            return Err(EachError::Long { index });
        }
        wyrm_core::keyspace::validate_segment(item)
            .map_err(|error| EachError::Item { index, error })?;
        if !seen.insert(item.as_str()) {
            return Err(EachError::Twice {
                index,
                item: item.clone(),
            });
        }
        items.push(item.clone());
    }
    let input = match m.get(EachField::Input.name()) {
        None | Some(Value::Null) => None,
        Some(Value::Str(i)) if !i.is_empty() => Some(i.clone()),
        Some(_) => return Err(EachError::InputText),
    };
    Ok(Each { items, input })
}

/// Fills the copy's item into the `path` of a command node (`invoke`, `set`): every segment
/// that is [`ITEM`] becomes `item`. Any other node, and any other field, is left as written.
pub(crate) fn fill(ty: &str, cfg: &mut Map, item: &str) {
    if Filled::from_name(ty).is_none() {
        return;
    }
    let Some(Value::Str(path)) = cfg.get_mut("path") else {
        return;
    };
    if !path.split('/').any(|seg| seg == ITEM) {
        return;
    }
    *path = path
        .split('/')
        .map(|seg| if seg == ITEM { item } else { seg })
        .collect::<Vec<_>>()
        .join("/");
}
