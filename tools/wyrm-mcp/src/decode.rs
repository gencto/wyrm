//! The typed reader of a plan file (`wyrm-agent run`, ADR 0033): each step is read field by
//! field; a field of the wrong type is refused with its name, never read as a default
//! (docs/rust-rules.md rule 7). Names a step does not use are left.

use crate::gw::{FlowEngine, Step, Test};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{Map, Value as Json};

/// Why a plan file does not read: fixed words or a field and why.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanError(pub String);

impl std::fmt::Display for PlanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PlanError {}

fn bad(why: impl Into<String>) -> PlanError {
    PlanError(why.into())
}

/// One JSON object while a step takes its fields from it.
struct Obj<'a>(&'a Map<String, Json>);

impl Obj<'_> {
    /// The field `k` as a `T`; absent and `null` are `None`.
    fn opt<T: DeserializeOwned>(&self, k: &str) -> Result<Option<T>, PlanError> {
        match self.0.get(k) {
            None | Some(Json::Null) => Ok(None),
            Some(v) => T::deserialize(v)
                .map(Some)
                .map_err(|e| bad(format!("`{k}`: {e}"))),
        }
    }

    /// The field `k` as it is, `null` included; `None` when absent.
    fn present(&self, k: &str) -> Option<Json> {
        self.0.get(k).cloned()
    }

    fn has(&self, k: &str) -> bool {
        self.0.contains_key(k)
    }
}

/// A plan file: `{"steps": [...]}` or a bare list.
pub(crate) fn plan(j: &Json) -> Result<Vec<Step>, PlanError> {
    let list = match j {
        Json::Array(a) => a,
        Json::Object(o) => match o.get("steps") {
            Some(Json::Array(a)) => a,
            _ => return Err(bad("a plan is {\"steps\": [...]}")),
        },
        _ => return Err(bad("a plan is {\"steps\": [...]}")),
    };
    if list.len() > 200 {
        return Err(bad("a plan has at most 200 steps"));
    }
    list.iter()
        .enumerate()
        .map(|(i, s)| step(s).map_err(|e| bad(format!("step {}: {e}", i + 1))))
        .collect()
}

/// The node key a step names in `k`.
fn key(o: &Obj<'_>, k: &str, what: &str) -> Result<String, PlanError> {
    o.opt::<String>(k)
        .map_err(|_wrong| bad(format!("`{k}`: {what}")))?
        .ok_or_else(|| bad(format!("`{k}`: {what}")))
}

fn timeout(o: &Obj<'_>) -> Result<f64, PlanError> {
    Ok(o.opt::<f64>("timeout_s")?.unwrap_or(10.0).clamp(0.0, 600.0))
}

fn step(s: &Json) -> Result<Step, PlanError> {
    let Json::Object(o) = s else {
        return Err(bad("a step is an object"));
    };
    let o = Obj(o);
    if o.has("invoke") {
        return Ok(Step::Invoke {
            key: key(&o, "invoke", "a node key")?,
            action: o
                .opt("action")?
                .ok_or_else(|| bad("`action` (text) is required"))?,
            args: o.opt("args")?.unwrap_or_else(|| Json::Object(Map::new())),
            unless: o.opt("unless")?,
            ok_if_error: o.opt::<String>("ok_if_error")?.filter(|s| !s.is_empty()),
        });
    }
    if o.has("set") {
        return Ok(Step::Set {
            key: key(&o, "set", "a node key")?,
            value: o
                .present("value")
                .ok_or_else(|| bad("`value` is required"))?,
        });
    }
    if o.has("deploy") {
        let def = o.present("def").ok_or_else(|| bad("`def` is required"))?;
        flow_id(&def)?;
        return Ok(Step::Deploy {
            engine: FlowEngine::parse(&key(&o, "deploy", "wy/<site>/dataflows")?)
                .map_err(|e| bad(format!("`deploy`: {e}")))?,
            def,
        });
    }
    if o.has("wait") {
        return Ok(Step::Wait {
            key: key(&o, "wait", "a node key")?,
            timeout_s: timeout(&o)?,
        });
    }
    if o.has("expect") {
        let test = if let Some(v) = o.present("equals") {
            Test::Equals(v)
        } else if o.opt::<bool>("changes")? == Some(true) {
            Test::Changes
        } else if o.has("min") || o.has("max") {
            Test::Range(o.opt("min")?, o.opt("max")?)
        } else {
            Test::Any
        };
        return Ok(Step::Expect {
            key: key(&o, "expect", "a node key")?,
            test,
            timeout_s: timeout(&o)?,
        });
    }
    if let Some(s) = o.opt::<f64>("sleep_s")? {
        return Ok(Step::Sleep(s.clamp(0.0, 600.0)));
    }
    Err(bad("one of invoke, set, deploy, wait, expect, sleep_s"))
}

/// The `id` of a flow definition.
pub(crate) fn flow_id(def: &Json) -> Result<String, PlanError> {
    let Json::Object(o) = def else {
        return Err(bad("`def.id` is required"));
    };
    Obj(o)
        .opt::<String>("id")
        .map_err(|e| bad(format!("def.{e}")))?
        .ok_or_else(|| bad("`def.id` is required"))
}

/// What `validate` of the flow engine answers: `{ok, …}`.
#[derive(Deserialize)]
struct Validated {
    #[serde(default)]
    ok: bool,
}

/// Did `validate` take the definition? An answer of another shape did not.
pub(crate) fn validated(r: &Json) -> bool {
    Validated::deserialize(r).is_ok_and(|v| v.ok)
}

/// The version of a deployed flow in its state (`{v: {version}}` of a `get`); 0 when none.
pub(crate) fn deployed_version(sample: &Json) -> Result<u64, PlanError> {
    #[derive(Deserialize)]
    struct State {
        #[serde(default)]
        version: Option<u64>,
    }
    #[derive(Deserialize)]
    struct Sample {
        v: Option<State>,
    }
    let s = Sample::deserialize(sample).map_err(|e| bad(format!("the flow's state: {e}")))?;
    Ok(s.v.and_then(|v| v.version).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_field_of_the_wrong_type_is_refused_by_name() {
        let e = plan(&json!([{"wait": "a/b", "timeout_s": "ten"}])).unwrap_err();
        assert!(e.0.starts_with("step 1: `timeout_s`:"), "{e}");
        let e = plan(&json!([{"invoke": "a/b", "action": "x", "unless": 5}])).unwrap_err();
        assert!(e.0.starts_with("step 1: `unless`:"), "{e}");
        let s = plan(&json!({"steps": [{"set": "a/b", "value": null}, {"sleep_s": 2}]})).unwrap();
        assert_eq!(
            s[0],
            Step::Set {
                key: "a/b".into(),
                value: Json::Null
            }
        );
        assert_eq!(s[1], Step::Sleep(2.0));
    }

    #[test]
    fn a_deployed_version_from_the_state() {
        assert_eq!(deployed_version(&json!({"v": {"version": 3}})), Ok(3));
        assert_eq!(deployed_version(&json!({"v": null})), Ok(0));
        assert!(deployed_version(&json!({"v": {"version": "3"}})).is_err());
        assert!(validated(&json!({"ok": true})));
        assert!(!validated(&json!({"ok": "yes"})));
    }
}
