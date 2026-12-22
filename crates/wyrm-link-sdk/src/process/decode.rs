//! The `hello` reply's decoder (rule 7 of `docs/rust-rules.md`: one typed
//! decoder per `Value` shape): the admin's answer becomes a [`Hello`], or a
//! refusal, before anything else reads it.

use super::Hello;
use crate::error::{LinkError, Result};
use crate::VerifyingKey;
use wyrm_core::{Status, Value};

/// Which field of `hello` an entry of a limited key stands in, and so its
/// shape and what its fourth item means.
#[derive(Clone, Copy, PartialEq)]
enum Field {
    /// `limited_keys`: `[key, cap, scopes]`, any subject.
    Free,
    /// `bound_keys`: `[key, cap, scopes, subject]`, that subject alone.
    Bound,
    /// `prefix_keys`: `[key, cap, scopes, prefix]`, subjects that start with it.
    Prefix,
}

/// One trusted limited key from `hello`.
fn limited_key(v: &Value, field: Field) -> Result<crate::auth::LimitedKey> {
    use crate::auth::Subject;
    let bad = |what: &str| LinkError::new(Status::InvalidMessage, format!("bad key {what}"));
    let Value::Array(kv) = v else {
        return Err(bad("entry"));
    };
    if kv.len() != if field == Field::Free { 3 } else { 4 } {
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
    let subject = match (field, kv.get(3)) {
        (Field::Free, None) => Subject::Any,
        (Field::Bound, Some(Value::Str(s))) => Subject::Is(s.clone()),
        // an empty prefix would take every subject: never what a bound entry means
        (Field::Prefix, Some(Value::Str(s))) if !s.is_empty() => Subject::Prefix(s.clone()),
        _ => return Err(bad("subject")),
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
    // in `bound_keys` as `[key, cap, scopes, subject]`; keys bound to the
    // subjects of one prefix in `prefix_keys` as `[key, cap, scopes, prefix]`.
    let keys_of = |v: Option<Value>, field: Field| -> Result<Vec<crate::auth::LimitedKey>> {
        match v {
            Some(Value::Array(entries)) => entries.iter().map(|e| limited_key(e, field)).collect(),
            _ => Ok(Vec::new()),
        }
    };
    let mut limited_keys = keys_of(m.remove("limited_keys"), Field::Free)?;
    // The broker names each key of `prefix_keys` in `limited_keys` too, without its prefix,
    // for a link built before the field (it trusts the key for any subject, as it did). This
    // link knows the field: one such free entry goes for each prefix entry, so the key is
    // trusted only for its subjects here.
    let prefixed = keys_of(m.remove("prefix_keys"), Field::Prefix)?;
    for p in &prefixed {
        let twin = limited_keys.iter().position(|l| {
            l.key.to_bytes() == p.key.to_bytes() && l.cap == p.cap && l.scopes == p.scopes
        });
        if let Some(at) = twin {
            limited_keys.remove(at);
        }
    }
    limited_keys.extend(prefixed);
    limited_keys.extend(keys_of(m.remove("bound_keys"), Field::Bound)?);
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
