//! The `hello` reply's decoder (rule 7 of `docs/rust-rules.md`: one typed
//! decoder per `Value` shape): the admin's answer becomes a [`Hello`], or a
//! refusal, before anything else reads it.

use super::Hello;
use crate::error::{LinkError, Result};
use crate::VerifyingKey;
use wyrm_core::{Status, Value};

/// One trusted limited key from `hello`: `[key, cap, scopes]`, plus the
/// subject when `bound`.
fn limited_key(v: &Value, bound: bool) -> Result<crate::auth::LimitedKey> {
    let bad = |what: &str| LinkError::new(Status::InvalidMessage, format!("bad key {what}"));
    let Value::Array(kv) = v else {
        return Err(bad("entry"));
    };
    if kv.len() != if bound { 4 } else { 3 } {
        return Err(bad("entry"));
    }
    // a whole code (`2.5` is no code, not a truncated 2)
    let cap = kv[1]
        .to_int::<u8>()
        .ok()
        .and_then(|c| wyrm_core::Perm::try_from(c).ok())
        .ok_or_else(|| bad("cap"))?;
    let Value::Array(sc) = &kv[2] else {
        return Err(bad("scopes"));
    };
    let scopes = sc
        .iter()
        .map(|s| match s {
            Value::Str(s) => Ok(s.clone()),
            _ => Err(bad("scope")),
        })
        .collect::<Result<_>>()?;
    let subject = match kv.get(3) {
        None => None,
        Some(Value::Str(s)) => Some(s.clone()),
        Some(_) => return Err(bad("subject")),
    };
    Ok(crate::auth::LimitedKey {
        key: key_of(&kv[0])?,
        cap,
        scopes,
        subject,
    })
}

fn key_of(v: &Value) -> Result<VerifyingKey> {
    match v {
        Value::Bytes(b) => <[u8; 32]>::try_from(b.as_slice())
            .ok()
            .and_then(|b| VerifyingKey::from_bytes(&b).ok())
            .ok_or_else(|| LinkError::new(Status::InvalidMessage, "bad admin key")),
        _ => Err(LinkError::new(Status::InvalidMessage, "bad admin key")),
    }
}

pub(super) fn parse_hello(v: Value) -> Result<Hello> {
    let Value::Map(mut m) = v else {
        return Err(LinkError::new(
            Status::InvalidMessage,
            "hello reply must be a map",
        ));
    };
    let params = m.remove("params").unwrap_or(Value::Map(Default::default()));
    let admin_keys = match m.remove("admin_keys") {
        Some(Value::Array(keys)) => keys.iter().map(key_of).collect::<Result<_>>()?,
        _ => Vec::new(),
    };
    // `[key, cap, scopes]` in `limited_keys`; keys bound to one subject
    // in `bound_keys` as `[key, cap, scopes, subject]`.
    let keys_of = |v: Option<Value>, bound: bool| -> Result<Vec<crate::auth::LimitedKey>> {
        match v {
            Some(Value::Array(entries)) => entries.iter().map(|e| limited_key(e, bound)).collect(),
            _ => Ok(Vec::new()),
        }
    };
    let mut limited_keys = keys_of(m.remove("limited_keys"), false)?;
    limited_keys.extend(keys_of(m.remove("bound_keys"), true)?);
    let secrets = match m.remove("secrets") {
        Some(Value::Map(s)) => s
            .into_iter()
            .filter_map(|(k, v)| match v {
                Value::Bytes(b) => Some((k, crate::Secret::new(b))),
                _ => None,
            })
            .collect(),
        _ => crate::SecretStore::default(),
    };
    let bad = |what: &str| LinkError::new(Status::InvalidMessage, format!("bad grant {what}"));
    let grants = match m.remove("grants") {
        Some(Value::Array(entries)) => entries
            .iter()
            .map(|e| match e {
                Value::Array(g) if g.len() == 2 => {
                    let Value::Str(path) = &g[0] else {
                        return Err(bad("path"));
                    };
                    let perm = g[1]
                        .to_int::<u8>()
                        .ok()
                        .and_then(|c| wyrm_core::Perm::try_from(c).ok())
                        .ok_or_else(|| bad("permission"))?;
                    Ok((path.clone(), perm))
                }
                _ => Err(bad("entry")),
            })
            .collect::<Result<_>>()?,
        _ => Vec::new(),
    };
    let term = match m.remove("term") {
        Some(Value::UInt(t)) => Some(t),
        _ => None,
    };
    Ok(Hello {
        params,
        admin_keys,
        limited_keys,
        secrets,
        grants,
        term,
    })
}
