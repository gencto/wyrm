//! Approvals of an agent task for a logged-in user (ADR 0049 §2–4).
//!
//! `approve` on `downstream/<agent>/tasks/<id>` takes one human `ptok` per step (ADR 0005).
//! A user of the gateway holds no key, so on `invoke … approve {steps: [n…], plan}` the
//! gateway signs those tokens with the user's rights, as it signs flow deploy proofs
//! (ADR 0008). The rule, in the order it is checked:
//!
//! 0. the session is a person's own (a login with a password): a session of an MCP client
//!    (`/mcp`, ADR 0041) is refused, because approving a plan is a human act; and the key
//!    is `wy/<this site>/downstream/<link>/tasks/<id>` where `<link>` is an agent link by
//!    the broker's registry ([`crate::Gateway::set_agent_links`]), not by what the link
//!    serves: no other link gets a token of the user;
//! 1. the plan is the one the agent link stores: the gateway reads `tasks/<id>/~state` itself
//!    with the user's own token; the client names steps by number and nothing else of a
//!    step comes from the client (`approvals` in the arguments means a caller with its own
//!    keys: the call then goes through as it is);
//! 2. the task was not replaced by a follow-up (`~state.replaced_by`: the answer names the
//!    task that took its place) and is `awaiting_approval`, and the hash of the plan the gateway read (made here
//!    from its steps, not taken from the record) is the hash the client made from the plan
//!    the user saw (`args.plan`); the link checks the hash against its own plan again when
//!    it takes the approval;
//! 3. every named step is a step of that plan that changes something (a `set`, an `invoke`
//!    or a `deploy`), named once; the link decides which of the steps that were not named still
//!    run: for the asker of the task or a user with `config` on the link, those that need
//!    no human; for anybody else, none;
//! 4. the user's grants give every named step at least the level it needs; if one does not,
//!    the whole call is refused before anything is sent, the answer names the step and the
//!    right that is missing, and no token is made;
//! 5. one token per named step: subject the user, the single grant exactly the step's request
//!    key, `max` the level the step needs (never the user's whole level), `args` the SHA-256 of
//!    the step's request body, a fresh `jti`, `exp` in [`APPROVAL_TTL`];
//! 6. the link gets `approvals {"<n>": token}` and `plan`; a step that needs a human and was
//!    not named gets no token, and the link skips it and the steps that need it;
//! 7. a `deploy` step (ADR 0049, amendment 2026-12-23) puts a flow on this site's
//!    `dataflows` and nothing else, always at `config`. What the flow is, commands and reads
//!    is counted here from the definition itself, as the engine runs it; a step whose
//!    `proposal` tells the person anything else (another target, one twice, another source,
//!    another version) is refused, and so is one with a target that is not an exact key of
//!    this site's `downstream` or `storage` (`wyrm_flow::own_target`: a proof is a token for
//!    its target, and a pattern there would be a grant on every key it matches). An `invoke`
//!    step never deploys, rolls back or changes the library or the artifacts. Only
//!    `restores` and the hash of `base` are the link's word. The user must reach every target at the level
//!    the engine asks for (rule 4 names the target that is missing). The link gets, beside
//!    the token of the deploy, `proofs {"<n>": {<target>: token}}`: the user's proof for each
//!    target (ADR 0008), bound (claim `args`) to this very definition, so a proof is no
//!    command and proves no other flow.

mod decode;

use crate::Refusal;
use decode::Does;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;
use wyrm_core::{Perm, Status, Value};

/// Lifetime of an approval token: the run must send the step within it. Kept short (spec
/// 04: at most 15 min, single use): the agent link takes no approval whose step comes later
/// than the token lives (`links/agent` `tools::MAX_WAIT_BEFORE_APPROVAL_S`), and the rest of
/// a long plan is approved as a follow-up, when its turn comes.
pub const APPROVAL_TTL: Duration = Duration::from_secs(300);
/// Largest document the `doc` op returns, and the largest task record `approve` reads.
pub const MAX_DOC: usize = 1024 * 1024;
/// Steps one `approve` may name (the agent link keeps at most 50 in a plan).
pub const MAX_STEPS: usize = 64;
wyrm_core::name_enum! {
    /// The keys of a step in `~state` that say something about it and are no part of what it
    /// does (`links/agent` `tools::Unhashed`): left out of the plan's hash.
    enum Unhashed as "step key left out of the plan hash" without codec {
        Approval => "approval",
        Check => "check",
        Warn => "warn",
        ModelWarn => "model_warn",
        Reason => "reason",
        Result => "result",
    }
}

/// One step of the stored plan, as far as an approval needs it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Step {
    /// Its number in the plan, from 1.
    pub n: usize,
    /// What a token for it is for; `None`: the step sends nothing (`wait`, `expect`,
    /// `sleep`).
    pub request: Option<Request>,
    /// Does the step need a human (the link's bar of now)?
    pub approval: bool,
}

/// The request of a step that changes something.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Request {
    /// `<node>/~set` or `<node>/~act/<action>`.
    pub key: String,
    pub level: Perm,
    pub body: Body,
}

/// What a token for a request is bound to.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Body {
    /// SHA-256 of the request body the run will send.
    Fixed([u8; 32]),
    /// A deploy: its body holds the proofs, which are made at the approval.
    Deploy {
        def: Value,
        /// Each command target once, with the level the user proves for it.
        targets: BTreeMap<String, Perm>,
    },
}

/// The tokens of one approved step.
pub(crate) struct Signed {
    pub token: Vec<u8>,
    /// Of a deploy: the user's proof for each command target.
    pub proofs: BTreeMap<String, Vec<u8>>,
}

/// The task record, as far as an approval needs it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Plan {
    pub state: String,
    /// The follow-up task that took this one's place: nothing of this plan is signed.
    pub replaced_by: Option<String>,
    pub hash: String,
    pub steps: Vec<Step>,
}

/// What the client asks for: `args {steps: [<n>, …], plan: <plan hash>}`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Ask {
    pub steps: Vec<usize>,
    pub plan: String,
}

fn bad(m: impl Into<String>) -> Refusal {
    Refusal::new(Status::InvalidParameter, m)
}

/// Is this `approve` the form of a gateway user (`steps`), for the gateway to sign? With
/// `approvals` the caller brings its own tokens and the gateway adds nothing.
pub(crate) fn asks_for_tokens(args: &Value) -> bool {
    // a `null` is not given (spec 05 0.2.38): `approvals: null` asks as its absence does
    decode::given(args, "steps") && !decode::given(args, "approvals")
}

/// Rule 0 of the module, before anything is read: `human` is a person's own session,
/// `agent_task` says the key is a task of an agent link of this site.
pub(crate) fn gate(human: bool, agent_task: bool) -> Result<(), Refusal> {
    if !human {
        return Err(Refusal::new(
            Status::PermissionDenied,
            "approving a plan is for a person: approve it in Studio",
        ));
    }
    if !agent_task {
        return Err(Refusal::new(
            Status::PermissionDenied,
            "approvals are signed only for a task of an agent link of this site",
        ));
    }
    Ok(())
}

impl Ask {
    pub fn parse(args: &Value) -> Result<Self, Refusal> {
        let a = decode::ask(args).ok_or_else(|| bad("args: {steps, plan} required"))?;
        // a `null` is not given (spec 05 0.2.38): `approvals: null` is taken as its absence
        // is, as `asks_for_tokens` takes it
        if let Some(k) = a.unknown {
            return Err(bad(format!("args.{k}: only steps and plan are taken")));
        }
        let items = match a.steps {
            None => return Err(bad("args.steps: an array of step numbers required")),
            Some(Err(e)) if e.path == "args.steps" => {
                return Err(bad("args.steps: an array of step numbers required"))
            }
            Some(Err(_element)) => return Err(bad("args.steps: step numbers (from 1) required")),
            Some(Ok(items)) => items,
        };
        if items.is_empty() {
            return Err(bad(
                "args.steps: no step is approved (reject the plan instead)",
            ));
        }
        if items.len() > MAX_STEPS {
            return Err(bad(format!("args.steps: at most {MAX_STEPS}")));
        }
        let mut steps: Vec<usize> = Vec::with_capacity(items.len());
        for i in items {
            let n = usize::try_from(i)
                .ok()
                .filter(|n| *n >= 1)
                .ok_or_else(|| bad("args.steps: step numbers (from 1) required"))?;
            if steps.contains(&n) {
                return Err(bad(format!("args.steps: step {n} is named twice")));
            }
            steps.push(n);
        }
        let plan = a.plan.filter(|h| !h.is_empty()).ok_or_else(|| {
            bad("args.plan: the hash of the plan you read is required (plan_hash)")
        })?;
        Ok(Self { steps, plan })
    }
}

fn level_of(name: &str) -> Option<Perm> {
    Perm::from_name(name)
}

/// The hash of a plan (`links/agent` `tools::plan_hash`): SHA-256, in hex, of the canonical
/// CBOR of the plan as `~state.plan` shows it, each step without the keys of [`Unhashed`].
/// The link, the gateway and the client each make it from the plan they hold; an approval
/// goes through only when all three agree.
pub fn plan_hash(plan: &[Value]) -> Option<String> {
    let steps = plan
        .iter()
        .map(|s| match s {
            Value::Map(m) => Some(Value::Map(
                m.iter()
                    .filter(|(k, _)| Unhashed::from_name(k).is_none())
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
            )),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    let bytes = wyrm_core::codec::value_to_vec(&Value::Array(steps));
    Some(wyrm_core::hex::sha256_hex(&bytes))
}

/// Does `action` on `node` put a definition, a block of the library or an artifact in place
/// on this site's flows? As an `invoke` step it would show the person no flow and carry no
/// proofs (rule 7), so only a deploy step does it; the library and the artifacts are not an
/// assistant's to change.
fn places_a_flow(node: &str, action: &str, site: &str) -> bool {
    let root = format!("wy/{site}/dataflows");
    if node == root {
        return Places::from_name(action).is_some();
    }
    action == "rollback" && node.strip_prefix(&root).is_some_and(|r| r.starts_with('/'))
}

wyrm_core::name_enum! {
    /// The actions of the flow engine itself that put something in place.
    enum Places as "placing action" {
        Deploy => "deploy",
        PutBlock => "put_block",
        RemoveBlock => "remove_block",
        PutArtifact => "put_artifact",
    }
}

impl Request {
    /// The request of a step in the `wyrm-agent run` format: `{set: <node>, value}` or
    /// `{invoke: <node>, action, args}`. The node must be a plain node key of `site` (no
    /// wildcard, no `~` segment): the request key becomes a token's grant. `Ok(None)`: a
    /// step that sends nothing.
    fn of(s: decode::StepRecord, site: &str) -> Result<Option<Self>, &'static str> {
        let (node, suffix, body) = match s.does {
            Does::Set { node, value } => (node, "~set".to_owned(), wyrm_client::set_payload(value)),
            Does::Invoke { node, action, args } => {
                let action = action.ok_or("no action")?;
                wyrm_core::keyspace::validate_segment(&action).map_err(|_| "a bad action name")?;
                if places_a_flow(&node, &action, site) {
                    return Err("a definition is put in place by a deploy step, which shows it");
                }
                let body = wyrm_client::invoke_payload(&args);
                (node, format!("~act/{action}"), body)
            }
            Does::Deploy { node, def, shown } => {
                return Self::deploy(&node, def, shown.as_ref(), s.level.as_deref(), site).map(Some)
            }
            Does::Nothing => return Ok(None),
            Does::Other => return Err("not one of set, invoke, deploy, wait, expect, sleep_s"),
        };
        if crate::ws::check_key(site, &node, false).is_err() {
            return Err("its key is not a node of this site");
        }
        let level = s
            .level
            .as_deref()
            .and_then(level_of)
            .filter(|p| *p >= Perm::Write)
            .ok_or("no level of write or config")?;
        let body = body.map_err(|_| "its arguments do not encode")?;
        Ok(Some(Self {
            key: format!("{node}/{suffix}"),
            level,
            body: Body::Fixed(wyrm_core::hex::sha256(&body)),
        }))
    }

    /// Rule 7 of the module: `shown` is what the step tells the person of the definition.
    fn deploy(
        node: &str,
        def: Value,
        shown: Option<&decode::Shown>,
        level: Option<&str>,
        site: &str,
    ) -> Result<Self, &'static str> {
        if node != format!("wy/{site}/dataflows") {
            return Err("a flow is deployed on the dataflows of this site");
        }
        // never less: at `write` the step-up would not be asked
        if level.and_then(level_of) != Some(Perm::Config) {
            return Err("a deploy is at config");
        }
        let shown = shown.ok_or("no proposal")?;
        let Ok(reach) = wyrm_flow::reach(&def, site) else {
            return Err("its definition does not read");
        };
        // a proof is a token whose grant is the target: an exact key, by the engine's own rule
        if reach
            .targets
            .keys()
            .any(|k| !wyrm_flow::own_target(k, site))
        {
            return Err("its flow commands what is no exact key of this site's links or storage");
        }
        if !told(shown, &reach) {
            return Err("its proposal is not what its definition is");
        }
        let targets = reach.targets;
        Ok(Self {
            key: format!("{node}/~act/deploy"),
            level: Perm::Config,
            body: Body::Deploy { def, targets },
        })
    }

    /// Rules 5 and 7: the tokens for this step from `sign(key, level, bound to)`; the key it
    /// gives none for is the error.
    pub fn sign(
        &self,
        sign: impl Fn(&str, Perm, [u8; 32]) -> Option<Vec<u8>>,
    ) -> Result<Signed, NoRight> {
        let one =
            |key: &str, level, body| sign(key, level, body).ok_or_else(|| NoRight(key.to_owned()));
        let (def, targets) = match &self.body {
            Body::Fixed(body) => {
                return Ok(Signed {
                    token: one(&self.key, self.level, *body)?,
                    proofs: BTreeMap::new(),
                })
            }
            Body::Deploy { def, targets } => (def, targets),
        };
        let bound = wyrm_client::proof_binding(def);
        let proofs = targets
            .iter()
            .map(|(k, level)| Ok((k.clone(), one(k, *level, bound)?)))
            .collect::<Result<BTreeMap<_, _>, NoRight>>()?;
        // the body the run sends: the definition with these very proofs
        let body = wyrm_core::codec::value_to_vec(&wyrm_client::deploy_args(def.clone(), &proofs));
        Ok(Signed {
            token: one(&self.key, self.level, wyrm_core::hex::sha256(&body))?,
            proofs,
        })
    }

    /// The keys the user must reach for this step, each with its level.
    fn needs(&self) -> impl Iterator<Item = (&str, Perm)> {
        let targets = match &self.body {
            Body::Fixed(_) => None,
            Body::Deploy { targets, .. } => Some(targets),
        };
        std::iter::once((self.key.as_str(), self.level)).chain(
            targets
                .into_iter()
                .flatten()
                .map(|(k, level)| (k.as_str(), *level)),
        )
    }
}

/// The key of a step the user gets no token for.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("you have no right on {0}")]
pub struct NoRight(String);

/// Does the proposal say what the definition is, no more and no less? A key listed twice is
/// refused, not merged: it stands where the person would look for another.
fn told(shown: &decode::Shown, reach: &wyrm_flow::Reach) -> bool {
    let mut targets = BTreeMap::new();
    for (key, level) in &shown.targets {
        let Some(level) = level_of(level) else {
            return false;
        };
        if targets.insert(key.clone(), level).is_some() {
            return false;
        }
    }
    let mut sources = BTreeSet::new();
    let once = shown.sources.iter().all(|s| sources.insert(s.clone()));
    let change = match shown.base {
        Some(_) => "changed",
        None => "new",
    };
    once && targets == reach.targets
        && sources == reach.sources
        && shown.kind == "flow"
        && shown.id == reach.id
        && shown.blocks == reach.blocks
        && shown.change == change
        && shown.base.unwrap_or(0).checked_add(1) == Some(reach.version)
}

impl Plan {
    /// Read a task's `~state` document (`links/agent`). `site` is the site of the task: every
    /// step that changes something must be a request on a node of it.
    pub fn parse(doc: &Value, site: &str) -> Result<Self, Refusal> {
        let old = || {
            Refusal::new(
                Status::NotSupported,
                "this node is not a task of an agent link that takes approvals from the gateway",
            )
        };
        // absent `plan_hash`: an agent link older than ADR 0049, it knows no step numbers
        let task = decode::task(doc)
            .map_err(|e| Refusal::new(Status::InternalError, format!("task record: {e}")))?
            .ok_or_else(old)?;
        let items = &task.plan;
        let mut steps: Vec<Step> = Vec::with_capacity(items.len());
        for (i, s) in items.iter().enumerate() {
            let n = i + 1;
            let broken =
                |what: &str| Refusal::new(Status::InternalError, format!("plan step {n}: {what}"));
            let s = decode::step(s).map_err(|e| match e.path.is_empty() {
                true => broken("not a map"),
                false => broken(&e.to_string()),
            })?;
            if s.n != Some(n as u64) {
                return Err(broken("its number is not its place"));
            }
            let approval = s.approval;
            let request = Request::of(s, site).map_err(broken)?;
            steps.push(Step {
                n,
                approval: request.is_some() && approval,
                request,
            });
        }
        // The hash is made here from the plan as read, never taken from the record: the
        // approval is for these very requests, whatever the link says its hash is.
        let hash = plan_hash(items)
            .ok_or_else(|| Refusal::new(Status::InternalError, "the plan does not encode"))?;
        if hash != task.plan_hash {
            return Err(Refusal::new(
                Status::InternalError,
                "the task's plan_hash is not the hash of its plan",
            ));
        }
        Ok(Self {
            state: task.state,
            replaced_by: task.replaced_by,
            hash,
            steps,
        })
    }

    /// Rules 2–4 of the module: the steps to sign, each with its request. `may(key)` is the
    /// user's level on a request key.
    pub fn select(
        &self,
        ask: &Ask,
        may: impl Fn(&str) -> Perm,
    ) -> Result<Vec<(usize, &Request)>, Refusal> {
        if let Some(by) = &self.replaced_by {
            return Err(bad(format!(
                "task was replaced by {by}: its plan is no longer approved; approve that task"
            )));
        }
        if self.state != "awaiting_approval" {
            return Err(bad(format!(
                "task is {}, not awaiting_approval",
                self.state
            )));
        }
        if self.hash != ask.plan {
            return Err(bad(
                "plan: the plan is not the one this approval was made for; read it again",
            ));
        }
        let mut sign = Vec::with_capacity(ask.steps.len());
        for n in &ask.steps {
            match self.steps.get(n - 1) {
                // A step that needs no human may be named too: a user who does not manage
                // the task (not its asker, no `config` on the link) decides only for the
                // steps they sign, and the link runs no other step on their word.
                Some(Step {
                    request: Some(r), ..
                }) => sign.push((*n, r)),
                Some(_) => {
                    return Err(bad(format!("step {n} sends nothing: it takes no approval")))
                }
                None => return Err(bad(format!("the plan has no step {n}"))),
            }
        }
        let denied: Vec<String> = sign
            .iter()
            .flat_map(|(n, r)| r.needs().map(move |(key, level)| (n, key, level)))
            .filter_map(|(n, key, level)| {
                let have = may(key);
                (have < level).then(|| {
                    format!(
                        "step {n} needs {} on {key}; you have {}",
                        level.name(),
                        have.name()
                    )
                })
            })
            .collect();
        if !denied.is_empty() {
            return Err(Refusal::new(Status::PermissionDenied, denied.join("; ")));
        }
        Ok(sign)
    }

    /// The steps that need a human and are not in `named`.
    pub fn left_out(&self, named: &[usize]) -> usize {
        self.steps
            .iter()
            .filter(|s| s.approval && !named.contains(&s.n))
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map<const N: usize>(f: [(&str, Value); N]) -> Value {
        Value::Map(f.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
    }

    fn with(mut v: Value, k: &str, x: Value) -> Value {
        if let Value::Map(m) = &mut v {
            m.insert(k.to_owned(), x);
        }
        v
    }

    fn set(n: u64, node: &str, level: &str, approval: bool) -> Value {
        map([
            ("n", Value::UInt(n)),
            ("set", Value::from(node)),
            ("value", Value::Float(1.0)),
            ("level", Value::from(level)),
            ("approval", Value::Bool(approval)),
            ("check", Value::from("now")),
        ])
    }

    fn invoke(n: u64, node: &str, action: &str, level: &str) -> Value {
        map([
            ("n", Value::UInt(n)),
            ("invoke", Value::from(node)),
            ("action", Value::from(action)),
            ("args", Value::Float(1.0)),
            ("level", Value::from(level)),
            ("approval", Value::Bool(true)),
        ])
    }

    /// A record whose `plan_hash` is the hash of its steps, as an honest link writes it.
    fn record(state: &str, steps: Vec<Value>) -> Value {
        map([
            ("state", Value::from(state)),
            ("plan_hash", Value::from(plan_hash(&steps).unwrap())),
            ("plan", Value::Array(steps)),
        ])
    }

    const A: &str = "wy/s/downstream/m/a";
    const B: &str = "wy/s/downstream/m/b";
    const C: &str = "wy/s/downstream/m/c";

    fn plan() -> Plan {
        let mut p = Plan::parse(
            &record(
                "awaiting_approval",
                vec![
                    set(1, A, "write", true),
                    invoke(2, B, "go", "config"),
                    set(3, C, "write", false),
                    map([
                        ("n", Value::UInt(4)),
                        ("expect", Value::from(A)),
                        ("equals", Value::Float(1.0)),
                        ("level", Value::from("read")),
                        // a link that says a proof needs a human is not believed
                        ("approval", Value::Bool(true)),
                    ]),
                    // two steps on one key are two steps
                    set(5, A, "write", true),
                ],
            ),
            "s",
        )
        .unwrap();
        p.hash = "h1".into();
        p
    }

    fn ask(steps: &[usize], plan: &str) -> Ask {
        Ask {
            steps: steps.to_vec(),
            plan: plan.to_owned(),
        }
    }

    /// Approving is a human act on a task of an agent link: a session of an MCP client gets
    /// no token even where its user's grants reach every step (review of ADR 0049: the
    /// connector's `allow_config` switch looks at the level of `approve`, not of the steps).
    #[test]
    fn only_a_person_approves_and_only_a_task_of_an_agent_link() {
        assert!(gate(true, true).is_ok());
        for (human, task, want) in [
            (false, true, "for a person"),
            (true, false, "agent link"),
            (false, false, "for a person"),
        ] {
            let e = gate(human, task).unwrap_err();
            assert_eq!(e.status, Status::PermissionDenied);
            assert!(e.message.contains(want), "{}", e.message);
        }
    }

    #[test]
    fn the_client_names_steps_and_nothing_else() {
        let steps = |s: Vec<Value>| ("steps", Value::Array(s));
        let h = ("plan", Value::from("h1"));
        let ok = map([steps(vec![Value::UInt(2), Value::UInt(1)]), h.clone()]);
        assert!(asks_for_tokens(&ok));
        assert_eq!(Ask::parse(&ok).unwrap(), ask(&[2, 1], "h1"));
        for bad in [
            Value::Null,
            map([steps(vec![Value::UInt(1)])]),
            map([steps(Vec::new()), h.clone()]),
            map([steps(vec![Value::UInt(1), Value::UInt(1)]), h.clone()]),
            map([steps(vec![Value::UInt(0)]), h.clone()]),
            map([
                steps(vec![Value::from("wy/s/downstream/m/a/~set")]),
                h.clone(),
            ]),
            map([
                steps(vec![Value::UInt(1)]),
                h.clone(),
                ("skip", Value::UInt(1)),
            ]),
        ] {
            let e = Ask::parse(&bad).unwrap_err();
            assert_eq!(e.status, Status::InvalidParameter, "{bad:?}");
        }
        // a caller with its own tokens: the gateway adds nothing and takes nothing away
        let own = map([
            steps(vec![Value::UInt(1)]),
            ("approvals", map([("1", Value::Bytes(vec![1]))])),
        ]);
        assert!(!asks_for_tokens(&own));
        // spec 05 0.2.38: `approvals: null` is not given, as absent
        let mut none = ok.clone();
        if let Value::Map(m) = &mut none {
            m.insert("approvals".to_owned(), Value::Null);
        }
        assert!(asks_for_tokens(&none));
        // and it is signed as the call without it: a `null` of any other name is not given
        assert_eq!(Ask::parse(&none).unwrap(), ask(&[2, 1], "h1"));
        let mut skip = ok.clone();
        if let Value::Map(m) = &mut skip {
            m.insert("skip".to_owned(), Value::Null);
        }
        assert_eq!(Ask::parse(&skip).unwrap(), ask(&[2, 1], "h1"));
        assert!(!asks_for_tokens(&map([(
            "approvals",
            Value::Map(BTreeMap::new())
        )])));
    }

    #[test]
    fn a_stored_step_is_a_request_on_a_node_of_the_site() {
        let p = plan();
        assert_eq!(p.steps.len(), 5);
        let r = |i: usize| p.steps[i].request.as_ref().unwrap();
        assert_eq!(r(0).key, format!("{A}/~set"));
        assert_eq!(
            (r(1).key.as_str(), r(1).level, p.steps[1].approval),
            ("wy/s/downstream/m/b/~act/go", Perm::Config, true)
        );
        // the body is what the run sends: a `~set` wraps its value, an action does not
        assert_ne!(r(0).body, r(1).body);
        assert_eq!(r(0).body, r(2).body);
        assert_eq!((&p.steps[3].request, p.steps[3].approval), (&None, false));
        for step in [
            set(1, "wy/other/downstream/m/a", "write", true),
            set(1, "wy/s/downstream/*/a", "write", true),
            set(1, "wy/s/downstream/**", "write", true),
            set(1, "wy/s/downstream/m/a/~set", "write", true),
            invoke(1, "wy/s/downstream/m/~act/x", "go", "write"),
            invoke(1, A, "*", "write"),
            invoke(1, A, "a/b", "write"),
            set(1, A, "read", true),
            set(1, A, "admin", true),
            set(2, A, "write", true),
            map([("n", Value::UInt(1)), ("deploy", Value::from(A))]),
            // a field of the wrong type is refused, never read as false or as no request
            with(set(1, A, "write", true), "approval", Value::from("yes")),
            with(set(1, A, "write", true), "set", Value::UInt(7)),
            with(set(1, A, "write", true), "n", Value::from("1")),
        ] {
            let doc = record("awaiting_approval", vec![step.clone()]);
            let e = Plan::parse(&doc, "s").unwrap_err();
            assert_eq!(e.status, Status::InternalError, "{step:?}");
        }
        // not a task of a link that knows step numbers and `plan`
        let old = map([
            ("state", Value::from("awaiting_approval")),
            ("plan", Value::Array(Vec::new())),
        ]);
        assert_eq!(
            Plan::parse(&old, "s").unwrap_err().status,
            Status::NotSupported
        );
        assert_eq!(
            Plan::parse(&Value::Null, "s").unwrap_err().status,
            Status::NotSupported
        );
    }

    /// The link's word is not taken for the hash: a record that shows one plan under the
    /// hash of another is refused.
    #[test]
    fn the_hash_is_made_from_the_plan_as_read() {
        let honest = record("awaiting_approval", vec![set(1, A, "write", true)]);
        let p = Plan::parse(&honest, "s").unwrap();
        // the same vector as links/agent (tools tests) and dart/wyrm_client
        let vector = [map([
            ("n", Value::UInt(1)),
            ("set", Value::from("wy/s/downstream/m/p")),
            ("value", Value::Float(1.0)),
            ("level", Value::from("write")),
        ])];
        assert_eq!(
            plan_hash(&vector).unwrap(),
            "08900496afc130ee83048251cb224b679cbfd06491270fa67d386c7dcc6cd60d"
        );
        // other arguments under the old hash
        let Value::Map(mut m) = honest else {
            panic!("the plan is a map")
        };
        let other = with(set(1, A, "write", true), "value", Value::Float(9999.0));
        m.insert("plan".into(), Value::Array(vec![other]));
        let e = Plan::parse(&Value::Map(m), "s").unwrap_err();
        assert_eq!(e.status, Status::InternalError);
        assert!(e.message.contains("plan_hash"), "{}", e.message);
        // the model's words, the checks and the run's results are not part of it; the
        // dependencies are
        let mut reworded = set(1, A, "write", false);
        for (k, v) in [
            ("reason", Value::from("because")),
            ("warn", Value::from("at the limit")),
            ("model_warn", Value::from("read by another loop")),
            ("check", Value::from("at_run")),
            ("result", map([("status", Value::from("ok"))])),
        ] {
            reworded = with(reworded, k, v);
        }
        let q = Plan::parse(&record("done", vec![reworded.clone()]), "s").unwrap();
        assert_eq!(q.hash, p.hash);
        let after = with(reworded, "after", Value::Array(vec![Value::UInt(1)]));
        let q = Plan::parse(&record("done", vec![after]), "s").unwrap();
        assert_ne!(q.hash, p.hash);
    }

    const FLOWS: &str = "wy/s/dataflows";

    /// A deploy of a flow that commands [`B`]'s `go`; `shown` is what its card lists.
    fn deploy(node: &str, level: &str, shown: &[(&str, &str)], path: &str) -> Value {
        let go = map([
            ("type", Value::from("invoke")),
            ("path", Value::from(path)),
            ("action", Value::from("go")),
        ]);
        let src = map([("type", Value::from("subscribe")), ("key", Value::from(C))]);
        let shown = shown
            .iter()
            .map(|(k, l)| map([("key", Value::from(*k)), ("level", Value::from(*l))]))
            .collect();
        map([
            ("n", Value::UInt(1)),
            ("deploy", Value::from(node)),
            (
                "def",
                map([
                    ("id", Value::from("f")),
                    ("version", Value::UInt(1)),
                    ("nodes", map([("go", go), ("src", src)])),
                    ("edges", Value::Array(Vec::new())),
                ]),
            ),
            (
                "proposal",
                map([
                    ("kind", Value::from("flow")),
                    ("id", Value::from("f")),
                    ("change", Value::from("new")),
                    ("blocks", Value::UInt(2)),
                    ("targets", Value::Array(shown)),
                    ("sources", Value::Array(vec![Value::from(C)])),
                ]),
            ),
            ("level", Value::from(level)),
            ("approval", Value::Bool(true)),
        ])
    }

    #[test]
    fn a_deploy_is_signed_with_a_proof_for_each_target_and_nothing_wider() {
        let target = format!("{B}/~act/go");
        let shown = [(target.as_str(), "write")];
        let doc = record(
            "awaiting_approval",
            vec![deploy(FLOWS, "config", &shown, B)],
        );
        let p = Plan::parse(&doc, "s").unwrap();
        let ask = ask(&[1], &p.hash);
        // a user who may deploy but not command the target: refused, the target named
        let deployer = |k: &str| match k.starts_with(FLOWS) {
            true => Perm::Config,
            false => Perm::Read,
        };
        let e = p.select(&ask, deployer).unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        assert_eq!(
            e.message,
            format!("step 1 needs write on {target}; you have read")
        );
        let sign = p.select(&ask, |_| Perm::Config).unwrap();
        // what each token is asked for: the "token" names it
        let signed = sign[0]
            .1
            .sign(|k, level, body| {
                Some(format!("{k} {} {}", level.name(), wyrm_core::hex::encode(body)).into())
            })
            .ok()
            .unwrap();
        let Value::Array(steps) = doc_plan(&doc) else {
            panic!("the plan is a list")
        };
        let def = field(&steps[0], "def");
        let bound = wyrm_core::hex::encode(wyrm_client::proof_binding(&def));
        assert_eq!(
            signed.proofs,
            BTreeMap::from([(target.clone(), format!("{target} write {bound}").into())])
        );
        let body = wyrm_client::invoke_payload(&wyrm_client::deploy_args(def, &signed.proofs));
        assert_eq!(
            signed.token,
            format!(
                "{FLOWS}/~act/deploy config {}",
                wyrm_core::hex::sha256_hex(body.unwrap())
            )
            .into_bytes()
        );
        // no token for the target: no token at all
        let none = sign[0]
            .1
            .sign(|k, _, _| k.starts_with(FLOWS).then(|| vec![1]));
        assert_eq!(none.err(), Some(NoRight(target.clone())));

        for (step, want) in [
            (deploy(FLOWS, "write", &shown, B), "at config"),
            (deploy(A, "config", &shown, B), "dataflows of this site"),
            (deploy("wy/t/dataflows", "config", &shown, B), "dataflows"),
            // the card would hide a target, or show another
            (deploy(FLOWS, "config", &[], B), "proposal is not"),
            (deploy(FLOWS, "config", &shown, A), "proposal is not"),
            (
                deploy(FLOWS, "config", &shown, "wy/t/sys/links"),
                "no exact key",
            ),
        ] {
            let e = Plan::parse(&record("awaiting_approval", vec![step]), "s").unwrap_err();
            assert_eq!(e.status, Status::InternalError);
            assert!(e.message.contains(want), "{want}: {}", e.message);
        }
    }

    /// A proof is a token for its target. A card that honestly lists a pattern, a key of `sys`
    /// or a suffix is refused all the same: such a token would reach more than one command.
    #[test]
    fn a_proof_is_signed_for_an_exact_key_of_the_links_or_the_storage_only() {
        let parse = |path: &str| {
            let target = format!("{path}/~act/go");
            let step = deploy(FLOWS, "config", &[(target.as_str(), "write")], path);
            Plan::parse(&record("awaiting_approval", vec![step]), "s")
        };
        assert!(parse(B).is_ok());
        assert!(parse("wy/s/storage/a/b").is_ok());
        for path in [
            "wy/s/**",
            "wy/s/downstream/**",
            "wy/s/downstream/m/*",
            "wy/s/downstream/m/$*",
            "wy/s/downstream/m//b",
            "wy/s/downstream/m/b/~act/x",
            "wy/s/downstream",
            "wy/s/sys/links",
            "wy/s/dataflows/f",
            "wy/t/downstream/m/b",
        ] {
            let e = parse(path).err().unwrap();
            assert!(e.message.contains("no exact key"), "{path}: {}", e.message);
        }
    }

    /// A definition, a block or an artifact is not put in place by an `invoke` step: it would
    /// show no flow and carry no proofs.
    #[test]
    fn an_invoke_step_puts_no_flow_in_place() {
        let parse = |node: &str, action: &str| {
            let step = invoke(1, node, action, "config");
            Plan::parse(&record("awaiting_approval", vec![step]), "s")
        };
        for (node, action) in [
            (FLOWS, "deploy"),
            (FLOWS, "put_block"),
            (FLOWS, "remove_block"),
            (FLOWS, "put_artifact"),
            ("wy/s/dataflows/f", "rollback"),
        ] {
            let e = parse(node, action).err().unwrap();
            assert!(e.message.contains("by a deploy step"), "{}", e.message);
        }
        assert!(parse("wy/s/dataflows/f", "stop").is_ok());
        assert!(parse(B, "deploy").is_ok());
    }

    /// The card says what the definition is, each part of it, or nothing is signed.
    #[test]
    fn a_proposal_that_differs_from_its_definition_is_refused() {
        let go = |node: &str| format!("{node}/~act/go");
        let node = |path: &str| {
            map([
                ("type", Value::from("invoke")),
                ("path", Value::from(path)),
                ("action", Value::from("go")),
            ])
        };
        let target = |key: &str, level: &str| {
            map([("key", Value::from(key)), ("level", Value::from(level))])
        };
        // the flow commands A and B
        let step = |targets: Vec<Value>| {
            let base = deploy(FLOWS, "config", &[], B);
            let nodes = map([
                ("a", node(A)),
                ("b", node(B)),
                ("src", field(&field(&field(&base, "def"), "nodes"), "src")),
            ]);
            let def = with(field(&base, "def"), "nodes", nodes);
            let shown = with(field(&base, "proposal"), "targets", Value::Array(targets));
            let shown = with(shown, "blocks", Value::UInt(3));
            with(with(base, "def", def), "proposal", shown)
        };
        let parse = |s: Value| Plan::parse(&record("awaiting_approval", vec![s]), "s");
        let (a, b) = (target(&go(A), "write"), target(&go(B), "write"));
        assert!(parse(step(vec![a.clone(), b.clone()])).is_ok());
        assert!(parse(step(vec![b.clone(), a.clone()])).is_ok());
        for (what, targets) in [
            ("one twice hides another", vec![a.clone(), a.clone()]),
            ("one missing", vec![a.clone()]),
            (
                "one more",
                vec![a.clone(), b.clone(), target(&go(C), "write")],
            ),
            ("one twice", vec![a.clone(), b.clone(), b.clone()]),
            ("another level", vec![a.clone(), target(&go(B), "read")]),
            ("no level", vec![a.clone(), target(&go(B), "writes")]),
        ] {
            let e = parse(step(targets)).unwrap_err();
            assert!(e.message.contains("proposal is not"), "{what}: {e:?}");
        }
        let good = step(vec![a, b]);
        let base = map([("version", Value::UInt(1)), ("sha256", Value::from("00"))]);
        let list = |keys: &[&str]| Value::Array(keys.iter().map(|k| Value::from(*k)).collect());
        for (field_name, value) in [
            ("sources", list(&[])),
            ("sources", list(&[C, C])),
            ("sources", list(&[C, A])),
            ("sources", list(&[A])),
            ("id", Value::from("g")),
            ("kind", Value::from("view")),
            ("blocks", Value::UInt(1)),
            ("change", Value::from("changed")),
            // version 1 was not written on version 1
            ("base", base.clone()),
        ] {
            let shown = with(field(&good, "proposal"), field_name, value);
            let e = parse(with(good.clone(), "proposal", shown)).unwrap_err();
            assert!(e.message.contains("proposal is not"), "{field_name}: {e:?}");
        }
        // version 2 on version 1 is a change
        let shown = with(field(&good, "proposal"), "base", base);
        let shown = with(shown, "change", Value::from("changed"));
        let def = with(field(&good, "def"), "version", Value::UInt(2));
        let next = with(with(good.clone(), "proposal", shown), "def", def);
        assert!(parse(next).is_ok());
        // a step that is two steps: which one a reader shows depends on the reader
        let two = with(good.clone(), "set", Value::from(A));
        assert!(parse(two).unwrap_err().message.contains("not one of"));
        let Value::Map(mut m) = good else {
            panic!("a map")
        };
        m.remove("proposal");
        assert!(parse(Value::Map(m)).is_err());
    }

    fn field(v: &Value, k: &str) -> Value {
        match v {
            Value::Map(m) => m[k].clone(),
            other => panic!("not a map: {other:?}"),
        }
    }

    fn doc_plan(doc: &Value) -> Value {
        field(doc, "plan")
    }

    #[test]
    fn only_ticked_steps_within_the_users_rights_are_signed() {
        let p = plan();
        let config = |_: &str| Perm::Config;
        let write = |_: &str| Perm::Write;
        let numbers = |s: &[(usize, &Request)]| s.iter().map(|(n, _)| *n).collect::<Vec<_>>();

        let sign = p.select(&ask(&[1, 2, 5], "h1"), config).unwrap();
        assert_eq!(numbers(&sign), [1, 2, 5]);
        // a step the agent would run itself may be signed too (a user who is not the asker)
        let sign = p.select(&ask(&[3], "h1"), write).unwrap();
        assert_eq!(numbers(&sign), [3]);
        assert_eq!(p.left_out(&[1, 2, 5]), 0);
        // steps left out get no token; the one that needs no human is not one of them
        let sign = p.select(&ask(&[1], "h1"), write).unwrap();
        assert_eq!(numbers(&sign), [1]);
        assert_eq!(p.left_out(&[1]), 2);

        // a `config` step for a user with `write`: refused whole, the step and the right named
        let e = p.select(&ask(&[1, 2], "h1"), write).unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        assert_eq!(
            e.message,
            "step 2 needs config on wy/s/downstream/m/b/~act/go; you have write"
        );
        // a step outside the user's grants
        let only_b = |k: &str| {
            if k.starts_with(B) {
                Perm::Config
            } else {
                Perm::Read
            }
        };
        let e = p.select(&ask(&[1, 2], "h1"), only_b).unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        assert!(e.message.starts_with("step 1 needs write"), "{}", e.message);

        // an unknown step, steps that need no human, a changed plan, a task not waiting
        for (a, want) in [
            (ask(&[9], "h1"), "no step 9"),
            (ask(&[4], "h1"), "sends nothing"),
            (ask(&[1], "h2"), "read it again"),
        ] {
            let e = p.select(&a, config).unwrap_err();
            assert_eq!(e.status, Status::InvalidParameter);
            assert!(e.message.contains(want), "{}", e.message);
        }
        let mut done = p.clone();
        done.state = "running".into();
        let e = done.select(&ask(&[1], "h1"), config).unwrap_err();
        assert_eq!(e.status, Status::InvalidParameter);
        // a plan a follow-up replaced: nothing of it is signed, and the answer names the
        // task to approve, even if the record still said it waits
        let Value::Map(mut rec) = record("awaiting_approval", vec![set(1, A, "write", true)])
        else {
            panic!("the record is a map")
        };
        rec.insert("replaced_by".into(), Value::from("t2-2"));
        let replaced = Plan::parse(&Value::Map(rec), "s").unwrap();
        let e = replaced
            .select(&ask(&[1], &replaced.hash), config)
            .unwrap_err();
        assert_eq!(e.status, Status::InvalidParameter);
        assert!(e.message.contains("replaced by t2-2"), "{}", e.message);
    }
}
