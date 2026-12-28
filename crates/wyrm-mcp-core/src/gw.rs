//! Work on a broker network through a gateway as one of its users: the operations of
//! `wyrm-agent` (ADR 0033) and of the gateway MCP server ([`crate::gateway`], ADR 0041).
//!
//! It logs in as a gateway user and works through the gateway's WebSocket: the user's role
//! decides every read and write, and the gateway reaches the sites below it (ADR 0007, 0018),
//! so one gateway drives a chain of brokers. Every answer is JSON, one object per line.
//!
//! `run <plan.json>` checks a plan of steps against the live `~meta` (the action exists, its
//! arguments fit, the value fits the point) and prints what it would do; `--apply` runs the
//! steps in order and stops at the first that fails.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::check::{self, ArgsError, LevelError, ValueError};
pub use crate::decode::PlanError;
use crate::json::{json_to_value, meta_to_json, value_to_json, JsonError};
use serde_json::{json, Map, Value as Json};
use wyrm_core::{NodeMeta, Value};
use wyrm_gateway_client::{Conn, Endpoint, Event, Gateway};

/// Why an operation through the gateway did not end well. Its text is the whole answer a
/// person or a model reads; in JSON it is that text.
#[derive(Debug, thiserror::Error)]
pub enum GwError {
    /// The gateway's own refusal, or the connection to it.
    #[error("{0}")]
    Gateway(#[from] wyrm_gateway_client::Error),
    #[error("{0}: the stream ended")]
    StreamEnded(String),
    #[error("{key}: no value within {seconds} s")]
    NoValue { key: String, seconds: f32 },
    #[error("{0}: no such node")]
    NoNode(String),
    #[error("{key}: not there after {timeout_s} s")]
    NotThere { key: String, timeout_s: f64 },
    /// `last` is the last value seen, as JSON text.
    #[error("{key}: not as expected after {timeout_s} s (last {last})")]
    NotAsExpected {
        key: String,
        timeout_s: f64,
        last: String,
    },
    #[error("`args` must be an object")]
    ArgsNotObject,
    #[error("{0}")]
    Level(#[from] LevelError),
    #[error("{0}")]
    Args(#[from] ArgsError),
    #[error("{0}")]
    Value(#[from] ValueError),
    #[error("{0}")]
    Json(#[from] JsonError),
    #[error("{0}")]
    Plan(#[from] PlanError),
}

as_text!(GwError);

impl serde::Serialize for GwError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

pub type Result<T> = std::result::Result<T, GwError>;

/// Log in and open one WebSocket.
pub async fn connect(url: &str, user: &str, password: &str) -> Result<Conn> {
    connect_at(Endpoint::parse(url, None)?, user, password).await
}

/// [`connect`] to an endpoint with its own TLS roots.
pub async fn connect_at(ep: Endpoint, user: &str, password: &str) -> Result<Conn> {
    let gw = Gateway::login_at(ep, user, password).await?;
    Ok(gw.connect().await?)
}

/// `~meta` of `key` as JSON.
pub async fn meta(c: &Conn, key: &str) -> Result<Json> {
    Ok(meta_to_json(&c.meta(key).await?))
}

/// The tree below `key`, `depth` levels: one line per node.
pub async fn tree(c: &Conn, key: &str, depth: usize) -> Result<Vec<Json>> {
    let mut out = Vec::new();
    let mut level = vec![key.trim_end_matches('/').to_owned()];
    for _ in 0..depth {
        let mut next = Vec::new();
        for k in level {
            for (name, m) in c.children(&k).await? {
                let child = format!("{k}/{name}");
                let mut line = serde_json::Map::new();
                line.insert("key".into(), json!(child));
                if let Some(t) = m.ty {
                    line.insert("type".into(), json!(t.name()));
                }
                if let Some(wyrm_core::meta::TextOrCode::Text(u)) = &m.unit {
                    line.insert("unit".into(), json!(u));
                }
                if let Some(w) = m.writable {
                    line.insert("writable".into(), json!(w.name()));
                }
                if m.ty.is_none() {
                    next.push(child);
                }
                out.push(Json::Object(line));
            }
        }
        level = next;
        if level.is_empty() {
            break;
        }
    }
    Ok(out)
}

/// One sample of a point: its value as JSON, the quality's name and the time (µs).
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub v: Json,
    pub q: String,
    pub t: u64,
}

impl Reading {
    /// `{v, q, t}`.
    pub fn to_json(&self) -> Json {
        json!({ "v": self.v, "q": self.q, "t": self.t })
    }

    /// `{key, v, q, t}`.
    pub fn with_key(&self, key: &str) -> Json {
        json!({ "key": key, "v": self.v, "q": self.q, "t": self.t })
    }
}

/// The current value of `key` (the first sample of a subscription), within `wait`.
pub async fn read(c: &Conn, key: &str, wait: Duration) -> Result<Reading> {
    let mut s = c.subscribe(key).await?;
    let r = tokio::time::timeout(wait, async {
        loop {
            match s.next().await {
                Some(Event::Sample { v, q, t, .. }) => {
                    break Ok(Reading {
                        v: value_to_json(&v),
                        q,
                        t,
                    })
                }
                Some(Event::Closed) | None => break Err(GwError::StreamEnded(key.to_owned())),
                Some(_) => {}
            }
        }
    })
    .await
    .unwrap_or_else(|_| {
        Err(GwError::NoValue {
            key: key.to_owned(),
            seconds: wait.as_secs_f32(),
        })
    });
    let _ = c.unsubscribe(s.id).await;
    r
}

/// [`read`] as `{key, v, q, t}`.
pub async fn get(c: &Conn, key: &str, wait: Duration) -> Result<Json> {
    Ok(read(c, key, wait).await?.with_key(key))
}

/// Samples of `pattern` for `seconds`.
pub async fn watch(c: &Conn, pattern: &str, seconds: f64) -> Result<Vec<Json>> {
    let mut s = c.subscribe(pattern).await?;
    let mut out = Vec::new();
    let end = tokio::time::Instant::now() + Duration::from_secs_f64(seconds.max(0.0));
    while let Ok(Some(e)) = tokio::time::timeout_at(end, s.next()).await {
        if let Event::Sample { key, v, q, t } = e {
            out.push(json!({ "key": key, "v": value_to_json(&v), "q": q, "t": t }));
        }
    }
    let _ = c.unsubscribe(s.id).await;
    Ok(out)
}

/// Recorded values of a point (`~val?history=`, spec 01).
pub async fn history(c: &Conn, key: &str, args: Value) -> Result<Json> {
    let v = c.request("history", key, vec![("args", args)]).await?;
    Ok(v.map_or(Json::Null, |v| value_to_json(&v)))
}

pub async fn set(c: &Conn, key: &str, v: Value) -> Result<Json> {
    c.set(key, v).await?;
    Ok(json!({ "ok": true, "key": key }))
}

/// Run an action; its result as JSON (`null` when it gives none).
pub async fn invoke_result(c: &Conn, key: &str, action: &str, args: Value) -> Result<Json> {
    let r = c.invoke(key, action, args).await?;
    Ok(r.map_or(Json::Null, |v| value_to_json(&v)))
}

pub async fn invoke(c: &Conn, key: &str, action: &str, args: Value) -> Result<Json> {
    let result = invoke_result(c, key, action, args).await?;
    Ok(json!({ "ok": true, "key": key, "action": action, "result": result }))
}

/// The root node of the responder that answers `key`: `wy/<site>/downstream/<link>`, or the
/// site's `sys`, `dataflows`, `storage`, `upstream`.
pub fn responder_root(key: &str) -> Option<String> {
    let p: Vec<&str> = key.split('/').collect();
    match p.as_slice() {
        ["wy", site, "downstream", link, ..] => Some(format!("wy/{site}/downstream/{link}")),
        ["wy", site, section, ..] => Some(format!("wy/{site}/{section}")),
        _ => None,
    }
}

/// What the responder's own check of an action said (spec 05 0.2.33, `~act/<a>?check`).
#[derive(Debug, Clone, PartialEq)]
pub enum LinkCheck {
    /// The responder does not say it checks (an older link, which would run the action: never
    /// asked then).
    NotOffered,
    Ok,
    /// The arguments are too large to ask (a check goes in one frame); why, in the gateway
    /// client's words.
    NotAsked(String),
    /// The refusal the action would give.
    Refused(String),
}

impl LinkCheck {
    /// `null`, `"ok"`, a text or `{error}`.
    pub fn to_json(&self) -> Json {
        match self {
            Self::NotOffered => Json::Null,
            Self::Ok => json!("ok"),
            Self::NotAsked(why) => json!(format!(
                "not asked: the arguments are larger than a gateway frame, which a check needs ({why}); \
                 checked against ~meta only"
            )),
            Self::Refused(error) => json!({ "error": error }),
        }
    }
}

/// The responder's own check of an action: asked only of a responder whose root says
/// `attr.check: true`.
pub async fn link_check(c: &Conn, key: &str, action: &str, args: Value) -> LinkCheck {
    let Some(root) = responder_root(key) else {
        return LinkCheck::NotOffered;
    };
    let says = c
        .meta(&root)
        .await
        .ok()
        .and_then(|m| m.attr_value("check").cloned())
        .is_some_and(|v| wyrm_core::decode::item::<bool>("check", v) == Ok(true));
    if !says {
        return LinkCheck::NotOffered;
    }
    match c.check(key, action, args).await {
        Ok(()) => LinkCheck::Ok,
        // a check goes in one frame; the call itself goes by `POST /api/invoke`
        Err(e) if e.is_too_large() => LinkCheck::NotAsked(e.to_string()),
        Err(e) => LinkCheck::Refused(e.to_string()),
    }
}

// ---------- plans ----------

/// A site's flow engine: exactly `wy/<site>/dataflows`. Its actions `validate` and `deploy` are
/// invoked by name, `validate` by the read-only tools too, so no other node can be one: the
/// field is private and [`FlowEngine::parse`] is the only way in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowEngine(String);

/// A key that is no site's flow engine.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}: not a flow engine; give wy/<site>/dataflows of one site")]
pub struct NotFlowEngine(pub String);

as_text!(NotFlowEngine);

impl FlowEngine {
    /// `key` is a full key; a short form is made full first ([`crate::gateway::full_key`]).
    pub fn parse(key: &str) -> std::result::Result<Self, NotFlowEngine> {
        match key.split('/').collect::<Vec<_>>().as_slice() {
            ["wy", site, "dataflows"] if wyrm_core::keyspace::validate_segment(site).is_ok() => {
                Ok(Self(key.to_owned()))
            }
            _ => Err(NotFlowEngine(key.to_owned())),
        }
    }

    /// The engine's node key.
    pub fn key(&self) -> &str {
        &self.0
    }
}

/// One step of a plan (`run`).
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Run an action; skipped when `unless` already exists, and done when it is refused with
    /// a message holding `ok_if_error` (what was asked is already so: "is watched").
    Invoke {
        key: String,
        action: String,
        args: Json,
        unless: Option<String>,
        ok_if_error: Option<String>,
    },
    Set {
        key: String,
        value: Json,
    },
    /// Deploy a flow on a site's engine; the version goes one above the current one.
    Deploy {
        engine: FlowEngine,
        def: Json,
    },
    /// Wait until the node exists.
    Wait {
        key: String,
        timeout_s: f64,
    },
    /// Wait until the point's value meets the test.
    Expect {
        key: String,
        test: Test,
        timeout_s: f64,
    },
    Sleep(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Test {
    /// Any value at all.
    Any,
    Equals(Json),
    /// A number in `[min, max]`.
    Range(Option<f64>, Option<f64>),
    /// Two different values seen.
    Changes,
}

/// The steps of a plan file: `{"steps": [...]}` or a bare list.
pub fn parse_plan(j: &Json) -> Result<Vec<Step>> {
    Ok(crate::decode::plan(j)?)
}

/// A node's `~meta`, or `None` when it does not exist (yet).
async fn meta_of(c: &Conn, key: &str) -> Option<NodeMeta> {
    c.meta(key).await.ok().filter(|m| m != &NodeMeta::default())
}

wyrm_core::name_enum! {
    /// What the check of one plan step says.
    pub enum Verdict as "plan step check" without codec {
        Ok => "ok",
        Error => "error",
        /// The node does not exist yet: checked when the step runs.
        Later => "later",
        /// The step's `unless` node exists: nothing to do.
        Skip => "skip",
    }
}

/// The check of one plan step: the verdict and the line that reports it (`check` is the
/// verdict's name).
#[derive(Debug, Clone, PartialEq)]
pub struct Checked {
    pub verdict: Verdict,
    pub line: Map<String, Json>,
}

impl Checked {
    fn new<const N: usize>(verdict: Verdict, fields: [(&str, Json); N]) -> Self {
        let mut line: Map<String, Json> =
            fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect();
        line.insert("check".to_owned(), json!(verdict.name()));
        Self { verdict, line }
    }

    pub fn into_json(self) -> Json {
        Json::Object(self.line)
    }
}

/// The check of one step against the live tree, without sending anything: one JSON line.
pub async fn check_step(c: &Conn, step: &Step) -> Json {
    checked_step(c, step).await.into_json()
}

/// The check of one step against the live tree, without sending anything.
pub async fn checked_step(c: &Conn, step: &Step) -> Checked {
    match step {
        Step::Invoke {
            key,
            action,
            args,
            unless,
            ..
        } => {
            let head = || {
                [
                    ("step", json!("invoke")),
                    ("key", json!(key)),
                    ("action", json!(action)),
                ]
            };
            if let Some(u) = unless {
                if meta_of(c, u).await.is_some() {
                    let [s, k, a] = head();
                    return Checked::new(
                        Verdict::Skip,
                        [s, k, a, ("why", json!(format!("{u} exists")))],
                    );
                }
            }
            let [s, k, a] = head();
            let Some(m) = meta_of(c, key).await else {
                return Checked::new(
                    Verdict::Later,
                    [
                        s,
                        k,
                        a,
                        (
                            "why",
                            json!("the node does not exist yet: checked when it runs"),
                        ),
                    ],
                );
            };
            match invoke_args(&m, action, args) {
                Ok((level, v)) => {
                    let by_link = link_check(c, key, action, v).await;
                    let verdict = match &by_link {
                        LinkCheck::Refused(_) => Verdict::Error,
                        LinkCheck::NotOffered | LinkCheck::Ok | LinkCheck::NotAsked(_) => {
                            Verdict::Ok
                        }
                    };
                    Checked::new(
                        verdict,
                        [
                            s,
                            k,
                            a,
                            ("level", json!(level)),
                            ("checked_by_link", by_link.to_json()),
                        ],
                    )
                }
                Err(e) => Checked::new(Verdict::Error, [s, k, a, ("error", json!(e))]),
            }
        }
        Step::Set { key, value } => {
            let (s, k) = (("step", json!("set")), ("key", json!(key)));
            match meta_of(c, key).await {
                None => Checked::new(
                    Verdict::Later,
                    [s, k, ("why", json!("the node does not exist yet"))],
                ),
                Some(m) => match set_value(&m, value) {
                    Ok(_) => Checked::new(Verdict::Ok, [s, k]),
                    Err(e) => Checked::new(Verdict::Error, [s, k, ("error", json!(e))]),
                },
            }
        }
        Step::Deploy { engine, def } => {
            let s = ("step", json!("deploy"));
            let id = match crate::decode::flow_id(def) {
                Ok(id) => id,
                Err(e) => return Checked::new(Verdict::Error, [s, ("error", json!(e.0))]),
            };
            let f = ("flow", json!(id));
            match json_to_value(def) {
                Err(e) => Checked::new(Verdict::Error, [s, f, ("error", json!(e.to_string()))]),
                Ok(v) => match c.invoke(engine.key(), "validate", map([("def", v)])).await {
                    Ok(Some(r)) => {
                        let r = value_to_json(&r);
                        let verdict = match crate::decode::validated(&r) {
                            true => Verdict::Ok,
                            false => Verdict::Error,
                        };
                        Checked::new(verdict, [s, f, ("validate", r)])
                    }
                    Ok(None) => Checked::new(Verdict::Ok, [s, f]),
                    Err(e) => Checked::new(Verdict::Error, [s, f, ("error", json!(e.to_string()))]),
                },
            }
        }
        Step::Wait { key, .. } => {
            Checked::new(Verdict::Ok, [("step", json!("wait")), ("key", json!(key))])
        }
        Step::Expect { key, .. } => Checked::new(
            Verdict::Ok,
            [("step", json!("expect")), ("key", json!(key))],
        ),
        Step::Sleep(s) => Checked::new(
            Verdict::Ok,
            [("step", json!("sleep")), ("seconds", json!(s))],
        ),
    }
}

fn map<const N: usize>(kv: [(&str, Value); N]) -> Value {
    Value::Map(kv.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

/// The action's arguments as its schema takes them, and its level.
pub fn invoke_args(m: &NodeMeta, action: &str, args: &Json) -> Result<(&'static str, Value)> {
    let level = check::action_level(m, action)?;
    let act = m
        .actions
        .as_ref()
        .and_then(|a| a.get(action))
        .cloned()
        .unwrap_or_default();
    let given: BTreeMap<String, Value> = match args {
        Json::Null => BTreeMap::new(),
        Json::Object(o) => o
            .iter()
            .map(|(k, v)| json_to_value(v).map(|v| (k.clone(), v)))
            .collect::<std::result::Result<_, JsonError>>()?,
        _ => return Err(GwError::ArgsNotObject),
    };
    let args = check::prepare_args(&act.params, given)?;
    Ok((level.name(), Value::Map(args)))
}

pub fn set_value(m: &NodeMeta, value: &Json) -> Result<Value> {
    check::set_level(m)?;
    let v = check::coerce_enum(m.ty, m.enum_values.as_deref(), json_to_value(value)?);
    check::validate_value(m, &v)?;
    Ok(v)
}

/// Run one step; `Err` stops the plan.
pub async fn run_step(c: &Conn, step: &Step) -> Result<Json> {
    match step {
        Step::Invoke {
            key,
            action,
            args,
            unless,
            ok_if_error,
        } => {
            if let Some(u) = unless {
                if meta_of(c, u).await.is_some() {
                    return Ok(
                        json!({ "step": "invoke", "key": key, "action": action, "done": "skipped", "why": format!("{u} exists") }),
                    );
                }
            }
            let m = meta_of(c, key)
                .await
                .ok_or_else(|| GwError::NoNode(key.clone()))?;
            let (_, args) = invoke_args(&m, action, args)?;
            match invoke(c, key, action, args).await {
                Err(e) => {
                    let why = e.to_string();
                    match ok_if_error
                        .as_ref()
                        .is_some_and(|o| why.contains(o.as_str()))
                    {
                        true => Ok(
                            json!({ "step": "invoke", "key": key, "action": action, "done": "already", "why": why }),
                        ),
                        false => Err(e),
                    }
                }
                r => r,
            }
        }
        Step::Set { key, value } => {
            let m = meta_of(c, key)
                .await
                .ok_or_else(|| GwError::NoNode(key.clone()))?;
            set(c, key, set_value(&m, value)?).await
        }
        Step::Deploy { engine, def } => {
            let id = crate::decode::flow_id(def)?;
            // one above what runs (none yet: 0), so the same plan deploys again
            let current =
                match get(c, &format!("{}/{id}", engine.key()), Duration::from_secs(2)).await {
                    Ok(j) => crate::decode::deployed_version(&j)?,
                    Err(_none) => 0,
                };
            let mut def = def.clone();
            if let Some(o) = def.as_object_mut() {
                o.insert("version".into(), json!(current + 1));
            }
            let v = json_to_value(&def)?;
            c.invoke(engine.key(), "deploy", map([("def", v)])).await?;
            Ok(json!({ "step": "deploy", "flow": id, "version": current + 1, "done": "ok" }))
        }
        Step::Wait { key, timeout_s } => {
            let end = tokio::time::Instant::now() + Duration::from_secs_f64(*timeout_s);
            loop {
                if meta_of(c, key).await.is_some() {
                    return Ok(json!({ "step": "wait", "key": key, "done": "ok" }));
                }
                if tokio::time::Instant::now() >= end {
                    return Err(GwError::NotThere {
                        key: key.clone(),
                        timeout_s: *timeout_s,
                    });
                }
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
        }
        Step::Expect {
            key,
            test,
            timeout_s,
        } => expect(c, key, test, *timeout_s).await,
        Step::Sleep(s) => {
            tokio::time::sleep(Duration::from_secs_f64(*s)).await;
            Ok(json!({ "step": "sleep", "seconds": s, "done": "ok" }))
        }
    }
}

async fn expect(c: &Conn, key: &str, test: &Test, timeout_s: f64) -> Result<Json> {
    let mut s = c.subscribe(key).await?;
    let end = tokio::time::Instant::now() + Duration::from_secs_f64(timeout_s);
    let mut first: Option<Value> = None;
    let mut last = Json::Null;
    let mut sampled = false;
    let r = loop {
        // Until the first sample, subscribe again every second: a node a moment old on a site
        // below may not have its stored value at this gateway yet, and a point that does not
        // change sends nothing more (seen on the demo, 2026-11-05).
        let tick = tokio::time::Instant::now() + Duration::from_secs(1);
        let wait = if sampled { end } else { end.min(tick) };
        let e = match tokio::time::timeout_at(wait, s.next()).await {
            Ok(Some(e)) => e,
            Ok(None) => break Err(GwError::StreamEnded(key.to_owned())),
            Err(_) if tokio::time::Instant::now() < end => {
                let _ = c.unsubscribe(s.id).await;
                s = c.subscribe(key).await?;
                continue;
            }
            Err(_) => {
                break Err(GwError::NotAsExpected {
                    key: key.to_owned(),
                    timeout_s,
                    last: last.to_string(),
                })
            }
        };
        let Event::Sample { v, q, .. } = e else {
            continue;
        };
        sampled = true;
        last = value_to_json(&v);
        let pass = match test {
            Test::Any => true,
            Test::Equals(want) => {
                &last == want || last.as_f64().is_some_and(|x| Some(x) == want.as_f64())
            }
            Test::Range(lo, hi) => last
                .as_f64()
                .is_some_and(|x| lo.is_none_or(|l| x >= l) && hi.is_none_or(|h| x <= h)),
            Test::Changes => match &first {
                None => {
                    first = Some(v.clone());
                    false
                }
                Some(f) => f != &v,
            },
        };
        if pass {
            break Ok(json!({ "step": "expect", "key": key, "done": "ok", "v": last, "q": q }));
        }
    };
    let _ = c.unsubscribe(s.id).await;
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_and_checks_as_the_json_they_were() {
        let e = GwError::NoValue {
            key: "wy/s/k".into(),
            seconds: Duration::from_secs(3).as_secs_f32(),
        };
        assert_eq!(e.to_string(), "wy/s/k: no value within 3 s");
        assert_eq!(
            json!({ "error": e }),
            json!({"error": "wy/s/k: no value within 3 s"})
        );
        let e = GwError::NotAsExpected {
            key: "k".into(),
            timeout_s: 2.5,
            last: json!({"a": 1}).to_string(),
        };
        assert_eq!(
            e.to_string(),
            "k: not as expected after 2.5 s (last {\"a\":1})"
        );
        assert_eq!(
            GwError::NotThere {
                key: "k".into(),
                timeout_s: 10.0
            }
            .to_string(),
            "k: not there after 10 s"
        );
        assert_eq!(
            String::from(GwError::ArgsNotObject),
            "`args` must be an object"
        );
        assert_eq!(
            String::from(GwError::from(LevelError::NoAction("a".into()))),
            "no action \"a\" on this node"
        );

        assert_eq!(LinkCheck::NotOffered.to_json(), Json::Null);
        assert_eq!(LinkCheck::Ok.to_json(), json!("ok"));
        assert_eq!(
            LinkCheck::Refused("no".into()).to_json(),
            json!({"error": "no"})
        );
        assert_eq!(
            LinkCheck::NotAsked("big".into()).to_json(),
            json!("not asked: the arguments are larger than a gateway frame, which a check needs (big); checked against ~meta only")
        );

        let c = Checked::new(
            Verdict::Later,
            [("step", json!("set")), ("key", json!("k"))],
        );
        assert_eq!(c.verdict, Verdict::Later);
        assert_eq!(
            c.into_json(),
            json!({"step": "set", "key": "k", "check": "later"})
        );
        let r = Reading {
            v: json!(1),
            q: "good".into(),
            t: 7,
        };
        assert_eq!(r.to_json(), json!({"v": 1, "q": "good", "t": 7}));
        assert_eq!(
            r.with_key("k"),
            json!({"key": "k", "v": 1, "q": "good", "t": 7})
        );
    }

    #[test]
    fn plans_parse_and_refuse() {
        let p = parse_plan(&json!({"steps": [
            {"invoke": "wy/s/downstream/m/c", "action": "add_device", "args": {"name": "d"}, "unless": "wy/s/downstream/m/c/d"},
            {"wait": "wy/s/downstream/m/c/d", "timeout_s": 5},
            {"set": "wy/s/downstream/m/c/d/sp", "value": 21.5},
            {"deploy": "wy/s/dataflows", "def": {"id": "f", "nodes": {}, "edges": []}},
            {"expect": "wy/s/dataflows/f/nodes/x", "min": 1, "max": 9},
            {"expect": "k", "changes": true},
            {"sleep_s": 1}
        ]}))
        .unwrap();
        assert_eq!(p.len(), 7);
        assert!(matches!(
            &p[0],
            Step::Invoke {
                unless: Some(_),
                ..
            }
        ));
        assert_eq!(
            p[4],
            Step::Expect {
                key: "wy/s/dataflows/f/nodes/x".into(),
                test: Test::Range(Some(1.0), Some(9.0)),
                timeout_s: 10.0
            }
        );
        assert!(matches!(
            p[5],
            Step::Expect {
                test: Test::Changes,
                ..
            }
        ));
        for bad in [
            json!({"steps": [{"invoke": "k"}]}),
            json!({"steps": [{"deploy": "wy/s/dataflows", "def": {}}]}),
            json!({"steps": [{"oops": 1}]}),
            json!(3),
        ] {
            assert!(parse_plan(&bad).is_err(), "{bad}");
        }
    }

    /// The keys a flow engine is not; `tests/gateway.rs` sends some of them through the tools.
    #[test]
    fn a_flow_engine_is_one_site_s_dataflows() {
        for ok in ["wy/s/dataflows", "wy/a_site-below/dataflows"] {
            assert_eq!(FlowEngine::parse(ok).unwrap().key(), ok);
        }
        for bad in [
            "wy/s/downstream/plant",
            "wy/s/downstream/dataflows",
            "wy/*/dataflows",
            "wy/**/dataflows",
            "wy/s$*/dataflows",
            "wy/~s/dataflows",
            "wy//dataflows",
            "wy/s/storage",
            "wy/s/sys",
            "wy/s/dataflows/f",
            "wy/s/dataflows/",
            "/wy/s/dataflows",
            "wy/s/dataflows?check",
            "wy/dataflows",
            "wy/s",
            "dataflows",
            "",
        ] {
            assert_eq!(FlowEngine::parse(bad), Err(NotFlowEngine(bad.to_owned())));
            let plan = json!([{ "deploy": bad, "def": { "id": "f" } }]);
            let e = parse_plan(&plan).unwrap_err().to_string();
            assert!(e.contains("not a flow engine"), "{bad}: {e}");
        }
    }
}
