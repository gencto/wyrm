//! The one place that reads sign-in values by hand (ADR 0060): the bodies of the Access API
//! (CBOR maps) and the JSON an IdP answers with. Everything past here is typed.

use super::store::{
    GroupsBy, Ldap, LdapTls, Method, Oidc, RoleMap, DEFAULT_GROUPS_CLAIM, DEFAULT_NAME_CLAIM,
    DEFAULT_RECHECK_H, DEFAULT_USER_FILTER,
};
use crate::http::{opt_text, text, ApiError};
use serde::Deserialize;
use serde_json::Value as Json;
use std::collections::BTreeMap;
use wyrm_core::Value;
use zeroize::Zeroizing;

pub(crate) fn opt_u32(m: &mut BTreeMap<String, Value>, k: &str) -> Result<Option<u32>, ApiError> {
    match m.remove(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::UInt(n)) => u32::try_from(n)
            .map(Some)
            .map_err(|_large| ApiError::bad(format!("{k}: too large"))),
        Some(_) => Err(ApiError::bad(format!("{k}: a number"))),
    }
}

pub(crate) fn opt_bool(m: &mut BTreeMap<String, Value>, k: &str) -> Result<Option<bool>, ApiError> {
    match m.remove(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(b)),
        Some(_) => Err(ApiError::bad(format!("{k}: true or false"))),
    }
}

pub(crate) fn opt_strs(
    m: &mut BTreeMap<String, Value>,
    k: &str,
) -> Result<Option<Vec<String>>, ApiError> {
    match m.remove(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(a)) if a.len() <= 64 => a
            .into_iter()
            .map(|v| match v {
                Value::Str(s) => Ok(s),
                _ => Err(ApiError::bad(format!("{k}: a list of text"))),
            })
            .collect::<Result<_, _>>()
            .map(Some),
        Some(_) => Err(ApiError::bad(format!("{k}: a list of text"))),
    }
}

pub(crate) fn role_map(m: &mut BTreeMap<String, Value>) -> Result<Vec<RoleMap>, ApiError> {
    let bad = || ApiError::bad("role_map: a list of {group, role}");
    match m.remove("role_map") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(a)) => a
            .into_iter()
            .map(|v| match v {
                Value::Map(mut r) => Ok(RoleMap {
                    group: text(&mut r, "group")?,
                    role: text(&mut r, "role")?,
                }),
                _ => Err(bad()),
            })
            .collect(),
        Some(_) => Err(bad()),
    }
}

pub(crate) fn named<T>(
    what: &str,
    v: Option<String>,
    of: impl Fn(&str) -> Option<T>,
    default: T,
) -> Result<T, ApiError> {
    match v {
        None => Ok(default),
        Some(s) => of(&s).ok_or_else(|| ApiError::bad(format!("{what}: unknown value {s:?}"))),
    }
}

/// A method from a request body, and the secret it sets (`secret`), if any. The checks of
/// the values are the store's ([`Method::check`]).
pub(crate) fn method_from(
    id: String,
    kind: &str,
    m: &mut BTreeMap<String, Value>,
) -> Result<(Method, Option<Zeroizing<String>>), ApiError> {
    let secret = opt_text(m, "secret")?.map(Zeroizing::new);
    let label = text(m, "label")?;
    let reauth_days = opt_u32(m, "reauth_days")?.unwrap_or(super::store::DEFAULT_REAUTH_DAYS);
    let role_map = role_map(m)?;
    let ca_pem = opt_text(m, "ca_pem")?.filter(|c| !c.trim().is_empty());
    // absent: on (ADR 0060 §2.6)
    let off = !opt_bool(m, "enabled")?.unwrap_or(true);
    let method = match kind {
        "oidc" => Method::Oidc(Oidc {
            id,
            label,
            issuer: text(m, "issuer")?,
            client_id: text(m, "client_id")?,
            secret: Vec::new(),
            secret_at: 0,
            scopes: opt_strs(m, "scopes")?.unwrap_or_else(super::store::default_scopes),
            name_claim: opt_text(m, "name_claim")?.unwrap_or_else(|| DEFAULT_NAME_CLAIM.into()),
            groups_claim: opt_text(m, "groups_claim")?
                .unwrap_or_else(|| DEFAULT_GROUPS_CLAIM.into()),
            recheck_h: opt_u32(m, "recheck_h")?.unwrap_or(DEFAULT_RECHECK_H),
            reauth_days,
            role_map,
            ca_pem,
            seed: None,
            off,
        }),
        "ldap" => Method::Ldap(Ldap {
            id,
            label,
            urls: opt_strs(m, "urls")?.unwrap_or_default(),
            tls: named(
                "tls",
                opt_text(m, "tls")?,
                LdapTls::from_name,
                LdapTls::Ldaps,
            )?,
            ca_pem,
            bind_dn: text(m, "bind_dn")?,
            secret: Vec::new(),
            secret_at: 0,
            user_base: text(m, "user_base")?,
            user_filter: opt_text(m, "user_filter")?.unwrap_or_else(|| DEFAULT_USER_FILTER.into()),
            groups: named(
                "groups",
                opt_text(m, "groups")?,
                GroupsBy::from_name,
                GroupsBy::MemberOf,
            )?,
            nested: opt_bool(m, "nested")?.unwrap_or(true),
            timeout_s: opt_u32(m, "timeout_s")?.unwrap_or(super::store::DEFAULT_TIMEOUT_S),
            reauth_days,
            role_map,
            seed: None,
            group_base: opt_text(m, "group_base")?.filter(|b| !b.trim().is_empty()),
            off,
        }),
        _ => return Err(ApiError::bad("kind: oidc or ldap")),
    };
    Ok((method, secret))
}

pub(crate) fn opt_until(m: &mut BTreeMap<String, Value>) -> Result<Option<u64>, ApiError> {
    match m.remove("until") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::UInt(n)) => Ok(Some(n)),
        Some(_) => Err(ApiError::bad("until: Unix seconds")),
    }
}

/// One key of a JWKS document (RFC 7517), as text: the bytes are decoded by the verifier.
#[derive(Debug, Deserialize)]
pub(crate) struct KeyDoc {
    pub kty: Option<String>,
    pub crv: Option<String>,
    #[serde(rename = "use")]
    pub usage: Option<String>,
    pub alg: Option<String>,
    pub kid: Option<String>,
    pub n: Option<String>,
    pub e: Option<String>,
    pub x: Option<String>,
    pub y: Option<String>,
}

#[derive(Deserialize)]
struct KeySet {
    #[serde(default)]
    keys: Vec<Json>,
}

/// The keys of a JWKS document; one that is not a key of this shape is left out, the
/// others still count.
pub(crate) fn key_docs(doc: &Json) -> Vec<KeyDoc> {
    KeySet::deserialize(doc)
        .map(|s| s.keys)
        .unwrap_or_default()
        .iter()
        .filter_map(|k| KeyDoc::deserialize(k).ok())
        .collect()
}

/// The protected header of a compact JWS.
#[derive(Debug, Deserialize)]
pub(crate) struct TokenHeader {
    pub alg: Option<String>,
    pub kid: Option<String>,
}

/// What this client reads of an issuer's discovery document (OpenID Connect Discovery §3).
#[derive(Debug, Default, Deserialize)]
pub(crate) struct Discovery {
    pub issuer: Option<String>,
    pub jwks_uri: Option<String>,
    pub authorization_endpoint: Option<String>,
    pub token_endpoint: Option<String>,
    pub token_endpoint_auth_methods_supported: Option<Vec<String>>,
}

/// What this client reads of a token endpoint's answer (RFC 6749 §5.1, §5.2).
#[derive(Default, Deserialize)]
pub(crate) struct TokenAnswer {
    pub id_token: Option<String>,
    pub refresh_token: Option<String>,
    pub error: Option<String>,
}

/// A document of an IdP as `T`; one of another shape reads as the empty `T`.
pub(crate) fn json_as<T: Default + for<'a> Deserialize<'a>>(doc: &Json) -> T {
    T::deserialize(doc).unwrap_or_default()
}

/// The claims of an ID token whose signature verified. The names of the name and groups
/// claims are the method's, so the claims stay a map read here by name.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Claims(pub serde_json::Map<String, Json>);

wyrm_core::name_enum! {
    /// Claims that say nothing about the person: never shown by a test.
    enum HiddenClaim as "claim not shown" without codec {
        Nonce => "nonce",
        AtHash => "at_hash",
        CHash => "c_hash",
        Sid => "sid",
    }
}

impl Claims {
    pub(crate) fn text(&self, k: &str) -> Option<&str> {
        self.0.get(k).and_then(Json::as_str)
    }

    pub(crate) fn num(&self, k: &str) -> Option<u64> {
        self.0.get(k).and_then(Json::as_u64)
    }

    /// The audiences (`aud` is one text or a list), `None` when it is neither.
    pub(crate) fn audiences(&self) -> Option<Vec<&str>> {
        match self.0.get("aud")? {
            Json::String(a) => Some(vec![a.as_str()]),
            Json::Array(a) => a.iter().map(Json::as_str).collect(),
            _ => None,
        }
    }

    /// The texts of claim `k`: a list of text, or one text.
    pub(crate) fn texts(&self, k: &str) -> Vec<&str> {
        match self.0.get(k) {
            Some(Json::Array(a)) => a.iter().filter_map(Json::as_str).collect(),
            Some(Json::String(g)) => vec![g.as_str()],
            _ => Vec::new(),
        }
    }

    /// The claims a test shows: text, numbers and lists of text, nothing else.
    pub(crate) fn shown(&self) -> Vec<(String, String)> {
        self.0
            .iter()
            .filter(|(k, _)| HiddenClaim::from_name(k).is_none())
            .filter_map(|(k, v)| Some((k.clone(), claim_text(v)?)))
            .collect()
    }
}

fn claim_text(v: &Json) -> Option<String> {
    match v {
        Json::String(s) => Some(s.clone()),
        Json::Number(n) => Some(n.to_string()),
        Json::Bool(b) => Some(b.to_string()),
        Json::Array(a) => {
            let parts: Vec<&str> = a.iter().filter_map(Json::as_str).collect();
            (parts.len() == a.len()).then(|| parts.join(", "))
        }
        _ => None,
    }
}
