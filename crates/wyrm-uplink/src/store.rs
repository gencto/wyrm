//! The host store (ADR 0023) of an uplink link: `index` (CBOR array of the upstream names; the
//! store has no key listing), `u/<name>` (the definition, CBOR of a map), `secret/<name>` (the
//! one secret of an upstream, bytes), `rights/<name>` (the rights of its author, ADR 0029: what
//! it may send), `<slot>/<name>` (what the platform keeps per upstream, `Platform::SLOT`).

use wyrm_core::{codec, Status, Value};
use wyrm_link_api::{AppError, Host, Rights};

use crate::platform::{Def, DefError, Platform};

pub const INDEX: &str = "index";

fn store_err(e: impl std::fmt::Display) -> AppError {
    AppError::new(Status::InternalError, e.to_string())
}

fn def_key(name: &str) -> String {
    format!("u/{name}")
}

pub fn secret_key(name: &str) -> String {
    format!("secret/{name}")
}

fn slot_key(slot: &str, name: &str) -> String {
    format!("{slot}/{name}")
}

/// What a platform keeps for the upstream `name` in one of its `Platform::SLOT`.
pub fn slot_get(host: &dyn Host, slot: &str, name: &str) -> Option<Vec<u8>> {
    host.store_get(&slot_key(slot, name))
}

pub fn slot_put(host: &mut dyn Host, slot: &str, name: &str, v: &[u8]) -> Result<(), AppError> {
    host.store_put(&slot_key(slot, name), v)
}

fn rights_key(name: &str) -> String {
    format!("rights/{name}")
}

/// The author's rights of an upstream; `None` when none are kept (or they do not parse).
pub fn load_rights(host: &dyn Host, name: &str) -> Option<Rights> {
    let b = host.store_get(&rights_key(name))?;
    Rights::from_value(&codec::from_slice::<Value>(&b).ok()?)
}

pub fn put_rights(host: &mut dyn Host, name: &str, rights: &Rights) -> Result<(), AppError> {
    host.store_put(
        &rights_key(name),
        &codec::to_vec(&rights.to_value()).map_err(store_err)?,
    )
}

/// Why a kept upstream or the index of them does not load.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("{0}")]
    Codec(#[from] wyrm_core::codec::CodecError),
    #[error("index: not an array")]
    Index,
    #[error("not in the store")]
    Absent,
    #[error("{0}")]
    Def(#[from] DefError),
}

pub fn load_index(host: &dyn Host) -> Result<Vec<String>, LoadError> {
    let Some(b) = host.store_get(INDEX) else {
        return Ok(Vec::new());
    };
    match codec::from_slice::<Value>(&b)? {
        Value::Array(a) => Ok(a
            .into_iter()
            .filter_map(|v| match v {
                Value::Str(s) => Some(s),
                _ => None,
            })
            .collect()),
        _ => Err(LoadError::Index),
    }
}

pub fn put_index(host: &mut dyn Host, names: &[String]) -> Result<(), AppError> {
    let v = Value::Array(names.iter().cloned().map(Value::Str).collect());
    host.store_put(INDEX, &codec::to_vec(&v).map_err(store_err)?)
}

pub fn load_def<P: Platform>(
    host: &dyn Host,
    name: &str,
    site: Option<&str>,
) -> Result<Def, LoadError> {
    let b = host.store_get(&def_key(name)).ok_or(LoadError::Absent)?;
    Ok(Def::from_value::<P>(
        &codec::from_slice::<Value>(&b)?,
        site,
    )?)
}

pub fn put_def(host: &mut dyn Host, def: &Def) -> Result<(), AppError> {
    host.store_put(
        &def_key(&def.name),
        &codec::to_vec(&def.to_value()).map_err(store_err)?,
    )
}

pub fn delete(host: &mut dyn Host, name: &str, slot: Option<&str>) {
    host.store_delete(&def_key(name));
    host.store_delete(&secret_key(name));
    if let Some(slot) = slot {
        host.store_delete(&slot_key(slot, name));
    }
    host.store_delete(&rights_key(name));
}

pub fn secret(host: &dyn Host, name: &str) -> Option<String> {
    host.store_get(&secret_key(name))
        .and_then(|b| String::from_utf8(b).ok())
}
