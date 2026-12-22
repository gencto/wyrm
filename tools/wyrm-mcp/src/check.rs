//! Checks done before anything is sent: value and argument validation (the
//! same rules as the responder SDK, `wyrm-link-sdk/src/runtime.rs`), the
//! permission level a request needs, and a readable pre-check of a human
//! approval token. The link still makes the real decision.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use wyrm_core::meta::ParamMeta;
use wyrm_core::ptok::{self, PtokClaims};
use wyrm_core::{NodeMeta, Perm, TypeCode, Value, Writable};

/// Why a node takes no `~set`, or an action no call.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum LevelError {
    #[error("containers have no value")]
    Container,
    #[error("node is not writable")]
    NotWritable,
    #[error("no action {0:?} on this node")]
    NoAction(String),
    #[error("action {0:?} is not invokable")]
    NotInvokable(String),
}

/// Why a value does not fit a node's or a parameter's `~meta`.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ValueError {
    #[error("expected number")]
    NotNumber,
    #[error("value must be finite")]
    NotFinite,
    #[error("value {value} < min {min}")]
    BelowMin { value: String, min: String },
    #[error("value {value} > max {max}")]
    AboveMax { value: String, max: String },
    /// No index of an enum whose names are known.
    #[error("expected one of {0:?} or its index")]
    NotOneOf(Vec<String>),
    #[error("expected enum index")]
    NotEnumIndex,
    #[error("enum index out of range")]
    EnumRange,
    /// The value's type is not the declared one (its spec name, `?` for none).
    #[error("value type does not match ~meta.type ({0})")]
    Type(&'static str),
}

/// Why an action's arguments do not fit its declared parameters.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ArgsError {
    #[error("unknown param {0}")]
    Unknown(String),
    #[error("{name}: {error}")]
    Value { name: String, error: ValueError },
    #[error("missing {0}")]
    Missing(String),
}

/// Why an approval token does not read as an approval of this request.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ApprovalError {
    #[error("approval is not base64")]
    NotBase64,
    #[error("approval is not a ptok v1")]
    NotPtok,
    #[error("approval claims do not decode")]
    Claims,
    #[error("approval subject {0:?} is an AI agent; a human operator must sign it")]
    Ai(String),
    #[error("approval is for site {have:?}, not {want:?}")]
    Site { have: String, want: String },
    #[error("approval must grant exactly {key} (it grants {grants:?})")]
    Grants { key: String, grants: Vec<String> },
    #[error("approval has expired")]
    Expired,
    #[error(
        "approval is not bound to these arguments: mint it with \
         `wyr token {key} --args-sha256 {want}` (the dry run shows the hash)"
    )]
    Unbound { key: String, want: String },
    #[error(
        "approval is bound to other arguments (these hash to {want}); look at the \
         dry run again"
    )]
    OtherArgs { want: String },
    #[error("approval gives {} on {key}; {} is needed", .have.name(), .need.name())]
    Level { key: String, have: Perm, need: Perm },
}

as_text!(LevelError, ValueError, ArgsError, ApprovalError);

/// `wy/<site>/sys` and everything under it is the control plane.
pub fn is_control_plane(site: &str, key: &str) -> bool {
    let root = format!("wy/{site}/sys");
    key == root || key.starts_with(&format!("{root}/"))
}

/// Level a `~set` on a node with this meta needs (`Err` = not writable).
pub fn set_level(meta: &NodeMeta) -> Result<Perm, LevelError> {
    if meta.ty.is_none() {
        return Err(LevelError::Container);
    }
    match meta.writable.unwrap_or_default() {
        Writable::Never => Err(LevelError::NotWritable),
        Writable::Config => Ok(Perm::Config),
        Writable::Write => Ok(Perm::Write),
    }
}

/// Level an action needs: `actions.<a>.level`, else the node's `invokable`.
pub fn action_level(meta: &NodeMeta, action: &str) -> Result<Perm, LevelError> {
    let act = meta
        .actions
        .as_ref()
        .and_then(|a| a.get(action))
        .ok_or_else(|| LevelError::NoAction(action.to_owned()))?;
    act.level
        .or(meta.invokable)
        .filter(|p| *p != Perm::None)
        .ok_or_else(|| LevelError::NotInvokable(action.to_owned()))
}

/// An enum given by name (`"manual"`) → its index; anything else unchanged.
pub fn coerce_enum(ty: Option<TypeCode>, names: Option<&[String]>, v: Value) -> Value {
    match (ty, names, &v) {
        (Some(TypeCode::Enum), Some(names), Value::Str(s)) => names
            .iter()
            .position(|n| n == s)
            .map(|i| Value::UInt(i as u64))
            .unwrap_or(v),
        _ => v,
    }
}

/// Numeric order: exact for integer pairs, `f64` otherwise; `None` for NaN.
fn num_cmp(a: &Value, b: &Value) -> Option<Ordering> {
    let int = |v: &Value| match v {
        Value::Int(i) => Some(*i as i128),
        Value::UInt(u) => Some(*u as i128),
        _ => None,
    };
    match (int(a), int(b)) {
        (Some(x), Some(y)) => Some(x.cmp(&y)),
        _ => a.as_f64()?.partial_cmp(&b.as_f64()?),
    }
}

fn num_str(v: &Value) -> String {
    match v {
        Value::Int(i) => i.to_string(),
        Value::UInt(u) => u.to_string(),
        other => other.as_f64().map(|f| f.to_string()).unwrap_or_default(),
    }
}

/// Type, `enum` and `cfg.min/max` (same rules as the responder SDK).
pub fn validate_value(meta: &NodeMeta, v: &Value) -> Result<(), ValueError> {
    let ok = match meta.ty {
        Some(TypeCode::Number) => {
            let x = v.as_f64().ok_or(ValueError::NotNumber)?;
            if !x.is_finite() {
                return Err(ValueError::NotFinite);
            }
            if let Some(min) = meta.cfg_value("min").filter(|m| m.as_f64().is_some()) {
                if num_cmp(v, min).is_none_or(|o| o == Ordering::Less) {
                    return Err(ValueError::BelowMin {
                        value: num_str(v),
                        min: num_str(min),
                    });
                }
            }
            if let Some(max) = meta.cfg_value("max").filter(|m| m.as_f64().is_some()) {
                if num_cmp(v, max).is_none_or(|o| o == Ordering::Greater) {
                    return Err(ValueError::AboveMax {
                        value: num_str(v),
                        max: num_str(max),
                    });
                }
            }
            true
        }
        Some(TypeCode::Enum) => {
            let Value::UInt(i) = v else {
                return Err(match &meta.enum_values {
                    Some(n) => ValueError::NotOneOf(n.clone()),
                    None => ValueError::NotEnumIndex,
                });
            };
            if let Some(values) = &meta.enum_values {
                if *i as usize >= values.len() {
                    return Err(ValueError::EnumRange);
                }
            }
            true
        }
        Some(TypeCode::String) => matches!(v, Value::Str(_)),
        Some(TypeCode::Bool) => matches!(v, Value::Bool(_)),
        Some(TypeCode::Binary) => matches!(v, Value::Bytes(_)),
        Some(TypeCode::Map) => matches!(v, Value::Map(_)),
        Some(TypeCode::Array) => matches!(v, Value::Array(_)),
        Some(TypeCode::Null) => matches!(v, Value::Null),
        Some(TypeCode::Dynamic) | None => true,
    };
    if ok {
        Ok(())
    } else {
        Err(ValueError::Type(meta.ty.map(|t| t.name()).unwrap_or("?")))
    }
}

/// Coerce enum names, then check: no unknown names, every `required`
/// present, each value checked like a `~set` value against its `ParamMeta`;
/// a `null` of an optional parameter goes as it is, as the responder takes it
/// (spec 05 0.2.38: "cleared" in an `edit` that can clear it).
pub fn prepare_args(
    params: &BTreeMap<String, ParamMeta>,
    given: BTreeMap<String, Value>,
) -> Result<BTreeMap<String, Value>, ArgsError> {
    let mut out = BTreeMap::new();
    for (name, v) in given {
        let Some(p) = params.get(&name) else {
            return Err(ArgsError::Unknown(name));
        };
        if p.required != Some(true) && matches!(v, Value::Null) {
            out.insert(name, v);
            continue;
        }
        let v = coerce_enum(p.ty, p.enum_values.as_deref(), v);
        let as_meta = NodeMeta {
            ty: p.ty,
            enum_values: p.enum_values.clone(),
            ..Default::default()
        };
        if let Err(error) = validate_value(&as_meta, &v) {
            return Err(ArgsError::Value { name, error });
        }
        out.insert(name, v);
    }
    for (name, p) in params {
        if p.required == Some(true) && !out.contains_key(name) {
            return Err(ArgsError::Missing(name.clone()));
        }
    }
    Ok(out)
}

/// What the server could read from an approval token without its keys.
#[derive(Debug, Clone)]
pub struct ApprovalInfo {
    pub sub: String,
    pub perm: Perm,
    pub expires_in_s: u64,
}

/// The subject of a token, without verifying it (for `origin` marking).
pub fn token_subject(tok: &[u8]) -> Option<String> {
    let parts = ptok::split(tok)?;
    wyrm_core::codec::from_slice::<PtokClaims>(parts.claims)
        .ok()
        .map(|c| c.sub)
}

/// Decode a base64 `ptok` (standard or URL-safe alphabet, padding optional).
pub fn decode_token(b64: &str) -> Result<Vec<u8>, ApprovalError> {
    use base64::Engine as _;
    let s = b64.trim();
    base64::engine::general_purpose::STANDARD
        .decode(s)
        .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(s))
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(s))
        .or_else(|_| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(s))
        .map_err(|_| ApprovalError::NotBase64)
}

/// Readable pre-check of a human approval for exactly `key` at `need`:
/// every grant is exactly `key`, the site matches, it has not expired, the
/// effective level reaches `need`, the subject is not an AI (`ai:*`), and,
/// with `payload`, the token is bound to exactly those bytes (claim `args`:
/// the human approved the dry run's arguments, not whatever the client sends
/// next; security review AI-1). The signature is NOT checked here; the
/// responder does that, and checks `args` too.
pub fn precheck_approval(
    tok: &[u8],
    key: &str,
    site: &str,
    need: Perm,
    payload: Option<&[u8]>,
) -> Result<ApprovalInfo, ApprovalError> {
    let parts = ptok::split(tok).ok_or(ApprovalError::NotPtok)?;
    let c: PtokClaims =
        wyrm_core::codec::from_slice(parts.claims).map_err(|_| ApprovalError::Claims)?;
    if c.sub.starts_with("ai:") {
        return Err(ApprovalError::Ai(c.sub));
    }
    if c.site != site {
        return Err(ApprovalError::Site {
            have: c.site,
            want: site.to_owned(),
        });
    }
    if c.grants.is_empty() || c.grants.iter().any(|g| g.k != key) {
        return Err(ApprovalError::Grants {
            key: key.to_owned(),
            grants: c.grants.into_iter().map(|g| g.k).collect(),
        });
    }
    let now = wyrm_core::clock::now_s();
    if c.exp <= now {
        return Err(ApprovalError::Expired);
    }
    if let Some(payload) = payload {
        let want = wyrm_core::hex::sha256_hex(payload);
        match c.args {
            None => {
                return Err(ApprovalError::Unbound {
                    key: key.to_owned(),
                    want,
                })
            }
            Some(h) if hex::encode(h) != want => return Err(ApprovalError::OtherArgs { want }),
            Some(_) => {}
        }
    }
    let perm = c.grants[0].p.min(c.max);
    if perm < need {
        return Err(ApprovalError::Level {
            key: key.to_owned(),
            have: perm,
            need,
        });
    }
    Ok(ApprovalInfo {
        sub: c.sub,
        perm,
        expires_in_s: c.exp - now,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wyrm_core::meta::ActionMeta;

    #[test]
    fn levels() {
        let n = NodeMeta::number().writable(Writable::Config);
        assert_eq!(set_level(&n), Ok(Perm::Config));
        assert!(set_level(&NodeMeta::number()).is_err());
        assert!(set_level(&NodeMeta::folder()).is_err());
        let mut m = NodeMeta::folder();
        m.actions = Some(BTreeMap::from([
            ("a".into(), ActionMeta::new().level(Perm::Config)),
            ("b".into(), ActionMeta::new()),
        ]));
        assert_eq!(action_level(&m, "a"), Ok(Perm::Config));
        assert!(action_level(&m, "b").is_err());
        m.invokable = Some(Perm::Write);
        assert_eq!(action_level(&m, "b"), Ok(Perm::Write));
        assert!(action_level(&m, "c").is_err());
        assert!(is_control_plane("s", "wy/s/sys/links/x"));
        assert!(is_control_plane("s", "wy/s/sys"));
        assert!(!is_control_plane("s", "wy/s/system"));
    }

    #[test]
    fn values_and_enums() {
        let m = NodeMeta::number().cfg("min", 0.0).cfg("max", 100.0);
        assert!(validate_value(&m, &Value::UInt(5)).is_ok());
        assert!(validate_value(&m, &Value::UInt(500)).is_err());
        assert!(validate_value(&m, &Value::Str("x".into())).is_err());
        let names = vec!["auto".to_owned(), "manual".to_owned()];
        let v = coerce_enum(Some(TypeCode::Enum), Some(&names), Value::from("manual"));
        assert_eq!(v, Value::UInt(1));
        let params = BTreeMap::from([(
            "n".to_owned(),
            ParamMeta::of(TypeCode::Number).required(true),
        )]);
        assert!(prepare_args(&params, BTreeMap::new()).is_err());
        assert!(prepare_args(&params, BTreeMap::from([("x".into(), Value::UInt(1))])).is_err());
        assert!(prepare_args(&params, BTreeMap::from([("n".into(), Value::UInt(1))])).is_ok());
        // a `null`: untyped for an optional parameter, still typed for a required one
        assert!(prepare_args(&params, BTreeMap::from([("n".into(), Value::Null)])).is_err());
        let params = BTreeMap::from([("max".to_owned(), ParamMeta::of(TypeCode::Number))]);
        assert_eq!(
            prepare_args(&params, BTreeMap::from([("max".into(), Value::Null)])),
            Ok(BTreeMap::from([("max".into(), Value::Null)]))
        );
    }

    /// The texts a model and a person read are the ones the `String` errors had.
    #[test]
    fn the_errors_say_what_they_said() {
        let said = |e: &dyn std::fmt::Display| e.to_string();
        assert_eq!(
            said(&LevelError::NoAction("go".into())),
            "no action \"go\" on this node"
        );
        assert_eq!(
            said(&LevelError::NotInvokable("go".into())),
            "action \"go\" is not invokable"
        );
        let m = NodeMeta::number().cfg("min", 0.0).cfg("max", 100.0);
        assert_eq!(
            validate_value(&m, &Value::UInt(500)).map_err(String::from),
            Err("value 500 > max 100".to_owned())
        );
        assert_eq!(
            validate_value(&m, &Value::Int(-1)).map_err(String::from),
            Err("value -1 < min 0".to_owned())
        );
        assert_eq!(
            validate_value(&m, &Value::from("x")).map_err(String::from),
            Err("expected number".to_owned())
        );
        let names = vec!["auto".to_owned(), "manual".to_owned()];
        let mut e = NodeMeta {
            ty: Some(TypeCode::Enum),
            ..Default::default()
        };
        assert_eq!(
            said(&validate_value(&e, &Value::from("x")).unwrap_err()),
            "expected enum index"
        );
        e.enum_values = Some(names);
        assert_eq!(
            said(&validate_value(&e, &Value::from("x")).unwrap_err()),
            "expected one of [\"auto\", \"manual\"] or its index"
        );
        assert_eq!(
            said(&validate_value(&NodeMeta::leaf(TypeCode::Bool), &Value::UInt(1)).unwrap_err()),
            "value type does not match ~meta.type (bool)"
        );
        let params = BTreeMap::from([(
            "n".to_owned(),
            ParamMeta::of(TypeCode::Number).required(true),
        )]);
        let args = |kv: &[(&str, Value)]| {
            prepare_args(
                &params,
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
            .map_err(String::from)
        };
        assert_eq!(args(&[]), Err("missing n".to_owned()));
        assert_eq!(
            args(&[("x", Value::UInt(1))]),
            Err("unknown param x".to_owned())
        );
        assert_eq!(
            args(&[("n", Value::from("x"))]),
            Err("n: expected number".to_owned())
        );
        assert_eq!(
            said(&decode_token("?").unwrap_err()),
            "approval is not base64"
        );
        assert_eq!(
            said(&ApprovalError::Unbound {
                key: "wy/s/k".into(),
                want: "ab".into()
            }),
            "approval is not bound to these arguments: mint it with `wyr token wy/s/k \
             --args-sha256 ab` (the dry run shows the hash)"
        );
        assert_eq!(
            said(&ApprovalError::Level {
                key: "wy/s/k".into(),
                have: Perm::Write,
                need: Perm::Config
            }),
            "approval gives write on wy/s/k; config is needed"
        );
        assert_eq!(
            said(&ApprovalError::Grants {
                key: "k".into(),
                grants: vec!["a".into()]
            }),
            "approval must grant exactly k (it grants [\"a\"])"
        );
    }
}
