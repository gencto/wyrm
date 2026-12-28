//! Tools offered to the model: read-only WYRM tools (the same surface as
//! `wyrm-mcp`, run in-process over `wyrm-client`) and `propose`, which only
//! validates an operation and appends it to the task plan. Nothing here
//! sends a `~set` or `~act`.

use crate::decode::ReadIn;
use crate::error::{FlowError, PayloadError, PolicyError, ProposeError, ReadError, SuggestError};
use crate::flow::{Proofs, Proposal, DEPLOY_SUFFIX};
use serde_json::{json, Map, Value as Json};
use std::collections::BTreeMap;
use std::time::Duration;
use wyrm_client::WyrmClient;
use wyrm_core::profile::ProfileDef;
use wyrm_core::{Attachment, Perm, Sample, StatusGroup, Value};
use wyrm_mcp_core::check;
use wyrm_mcp_core::json::{meta_to_json, profile_to_json, sample_to_json};
use zenoh::key_expr::keyexpr;
use zenoh::query::ConsolidationMode;

const LIST_LIMIT_MAX: usize = 1000;
const LIST_LIMIT_DEFAULT: usize = 100;
const VALUE_GET_MAX: usize = 200;

wyrm_core::name_enum! {
    /// When a write-level operation needs a human approval (`config` always does).
    #[derive(Default)]
    pub enum ApprovalMode as "approval mode" {
        /// Only config-level operations need approval.
        Config => "config",
        /// Every operation needs approval (the default).
        #[default]
        Write => "write",
        /// Like `Config`: config-level operations always need approval.
        Never => "never",
    }
}

impl ApprovalMode {
    /// Strict: `config` (and anything above `write`) always needs approval.
    pub fn needs_approval(self, level: Perm) -> bool {
        level >= Perm::Config || (self == Self::Write && level >= Perm::Write)
    }
}

/// What the agent may touch.
#[derive(Debug, Clone)]
pub struct Policy {
    pub site: String,
    /// `wy/<site>/downstream/<agent link>`: never a target.
    pub own: String,
    /// Full node keys; empty = nothing is writable.
    pub allowed: Vec<String>,
    pub mode: ApprovalMode,
}

pub(crate) fn under(key: &str, prefix: &str) -> bool {
    key == prefix
        || key
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('/'))
}

impl Policy {
    /// Full node key: `wy/<site>/…` (this site only) or relative to it. No
    /// suffix (`~…`) or wildcard segments.
    pub fn node_key(&self, path: &str) -> Result<String, PolicyError> {
        node_key(&self.site, path)
    }

    /// May the agent change `node`? Own subtree never; otherwise the node
    /// must lie under one of `allowed` (on a segment boundary).
    pub fn may_touch(&self, node: &str) -> Result<(), PolicyError> {
        if under(node, &self.own) {
            return Err(PolicyError::OwnChange(node.to_owned()));
        }
        if self.allowed.is_empty() {
            return Err(PolicyError::NothingAllowed);
        }
        if self.allowed.iter().any(|p| under(node, p)) {
            Ok(())
        } else {
            Err(PolicyError::OutsideChange {
                node: node.to_owned(),
                allowed: self.allowed.clone(),
            })
        }
    }
}

impl Policy {
    /// `wy/<site>/dataflows`: the flow engine's node.
    pub fn flows(&self) -> String {
        format!("wy/{}/dataflows", self.site)
    }

    /// May the model have all of `source` (a key expression) read? The part before its first
    /// wildcard lies inside what the model may read, and nothing it matches is what the model
    /// may never read: the agent's own subtree (its task records) and `sys`. A single key is
    /// refused by the prefix; `downstream/**` holds the agent link too.
    pub fn may_read_all(&self, source: &str) -> Result<(), PolicyError> {
        let bad = || PolicyError::Pattern(source.to_owned());
        let Ok(read) = keyexpr::new(source) else {
            return Err(bad());
        };
        let fixed: Vec<&str> = source
            .split('/')
            .take_while(|seg| !seg.contains(['*', '$', '~']))
            .collect();
        self.may_read(&fixed.join("/"))?;
        for excluded in [self.own.clone(), format!("wy/{}/sys", self.site)] {
            // `a/**` holds `a` itself
            let all = format!("{excluded}/**");
            let Ok(all) = keyexpr::new(&all) else {
                return Err(bad());
            };
            if read.intersects(all) {
                return Err(PolicyError::TakesIn {
                    source_key: source.to_owned(),
                    excluded,
                });
            }
        }
        Ok(())
    }

    /// May the model ask the flow engine for its block catalog and check a definition with it?
    /// Only an agent whose prefixes reach a flow.
    fn may_use_flows(&self) -> Result<(), PolicyError> {
        let root = self.flows();
        if self.allowed.iter().any(|p| under(p, &root)) {
            return Ok(());
        }
        self.may_read(&root)
    }

    /// May the model read `node`? Only under `allowed_prefixes` or
    /// `wy/<site>/pub/**`, never the agent's own subtree. Checked in every
    /// read tool, whatever the token would allow (defence in depth).
    pub fn may_read(&self, node: &str) -> Result<(), PolicyError> {
        if under(node, &self.own) {
            return Err(PolicyError::OwnRead(node.to_owned()));
        }
        let public = format!("wy/{}/pub", self.site);
        if under(node, &public) || self.allowed.iter().any(|p| under(node, p)) {
            Ok(())
        } else {
            Err(PolicyError::OutsideRead {
                node: node.to_owned(),
                allowed: self.allowed.clone(),
                public,
            })
        }
    }
}

pub fn node_key(site: &str, path: &str) -> Result<String, PolicyError> {
    let p = path.trim().trim_matches('/');
    let root = format!("wy/{site}");
    let key = if p == "wy" || p.starts_with("wy/") {
        if p != root && !p.starts_with(&format!("{root}/")) {
            return Err(PolicyError::OtherSite {
                key: p.to_owned(),
                site: site.to_owned(),
            });
        }
        p.to_owned()
    } else if p.is_empty() {
        root
    } else {
        format!("{root}/{p}")
    };
    for seg in key.split('/') {
        if seg.is_empty() || seg.starts_with('~') || seg.contains(['*', '$', '?', '#']) {
            return Err(PolicyError::NotANode(key));
        }
    }
    Ok(key)
}

wyrm_core::name_enum! {
    /// What one step of a plan does. `set`, `invoke` and `deploy` change the site; `wait`, `expect` and
    /// `sleep` only read (the plan proves itself) and need no approval. The names are the keys of
    /// a step in the `wyrm-agent run` plan format (`wyrm_mcp_core::gw::Step`, ADR 0033, 0049 §6).
    pub enum OpKind as "op kind" {
        Set => "set",
        Invoke => "invoke",
        /// Deploy a dataflow, new or changed (`crate::flow`).
        Deploy => "deploy",
        /// Wait until the node exists.
        Wait => "wait",
        /// Wait until the point's value passes a test.
        Expect => "expect",
        Sleep => "sleep",
    }
}

impl OpKind {
    /// Does the step send a `~set` or an `~act`?
    pub fn changes(self) -> bool {
        match self {
            Self::Set | Self::Invoke | Self::Deploy => true,
            Self::Wait | Self::Expect | Self::Sleep => false,
        }
    }
}

/// How far a proposed step could be checked (ADR 0049 §8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Check {
    /// Checked against the live tree when it was proposed.
    #[default]
    Now,
    /// Its node does not exist yet (an earlier step makes it): checked when it runs.
    AtRun,
}

impl Check {
    pub fn name(self) -> &'static str {
        match self {
            Self::Now => "now",
            Self::AtRun => "at_run",
        }
    }

    pub fn from_name(s: &str) -> Self {
        if s == "at_run" {
            Self::AtRun
        } else {
            Self::Now
        }
    }
}

/// Longest `wait`/`expect` timeout and `sleep` of a step, seconds (as `wyrm-agent run`).
pub const MAX_STEP_WAIT_S: f64 = 600.0;

/// Longest time the waits of a plan (`wait`/`expect` timeouts, `sleep`) may add up to before
/// a step that needs a person, seconds. An approval is a token with a short life (spec 04:
/// single use, `exp` at most 15 min away; the gateway signs for 5 min), made when the person
/// approves, not when the step is sent: a step that comes later than its token lives can
/// only fail. Such a step belongs in a follow-up task, approved when its turn comes.
pub const MAX_WAIT_BEFORE_APPROVAL_S: f64 = 240.0;

/// What a step's approval must still live when the waits before the step have run out,
/// seconds: the time the requests before it may take.
pub const APPROVAL_MARGIN_S: f64 = 30.0;

// a step the plan takes is one a token of the gateway (5 min) outlives
const _: () = assert!(MAX_WAIT_BEFORE_APPROVAL_S + APPROVAL_MARGIN_S <= 300.0);

/// The longest the steps before step `n` (from 1) may wait in all, seconds: the timeouts of
/// the `wait`/`expect` steps and the `sleep`s among them that run (`skipped(k)`: step `k`
/// does not).
pub fn waits_before(plan: &[PlanOp], n: usize, skipped: impl Fn(usize) -> bool) -> f64 {
    plan.iter()
        .take(n.saturating_sub(1))
        .enumerate()
        .filter(|(i, op)| !op.op.changes() && !skipped(i + 1))
        .map(|(_, op)| op.seconds.unwrap_or(0.0))
        .sum()
}

/// One validated plan step. Its number `n` is its place in the plan, from 1.
#[derive(Debug, Clone)]
pub struct PlanOp {
    pub op: OpKind,
    /// The node the step is about; empty for `sleep`.
    pub node: String,
    /// The exact request key of a step that changes something (`<node>/~set` or
    /// `<node>/~act/<action>`): what a human approval is for. The node key for `wait` and
    /// `expect`, empty for `sleep`.
    pub key: String,
    pub action: Option<String>,
    /// `set`: the value; `invoke`: the argument map; `deploy`: the definition; `expect`: the test, a map with one of
    /// `equals`, `min`/`max`, `changes` (empty: any value); else null.
    pub payload: Value,
    /// `deploy`: what the definition is and what it reaches, for the person who approves it.
    pub proposal: Option<Proposal>,
    /// `wait`/`expect`: the timeout; `sleep`: its length. Seconds.
    pub seconds: Option<f64>,
    /// The level the request needs; `read` for a step that changes nothing.
    pub level: Perm,
    pub needs_approval: bool,
    pub reason: Option<String>,
    pub check: Check,
    /// What the link found that the person must know before approving (a value at a
    /// limit): the link's own words.
    pub warn: Option<String>,
    /// What the model says the person must know (`propose {warn}`): model text, kept apart
    /// from the link's finding so that a reader can show it as the model's.
    pub model_warn: Option<String>,
    /// The steps (by number) this one needs: skipped when one of them is.
    pub after: Vec<usize>,
    /// What the run did with the step; `None` until it reaches it (a step after a failed one
    /// keeps `None`: it was never sent).
    pub result: Option<StepResult>,
}

wyrm_core::name_enum! {
    /// How one step of a run ended.
    pub enum StepStatus as "step status" {
        Ok => "ok",
        Failed => "failed",
        /// Left out by the approver, or a step that needs one left out: never sent.
        Skipped => "skipped",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepResult {
    pub status: StepStatus,
    /// The responder's answer in short, or its refusal, or why it was skipped.
    pub message: String,
    /// When the step ended, seconds since the Unix epoch (0: a record older than this field).
    pub time: u64,
}

impl StepResult {
    pub fn to_value(&self) -> Value {
        Value::Map(BTreeMap::from([
            ("status".to_owned(), Value::from(self.status.name())),
            ("message".to_owned(), Value::from(self.message.as_str())),
            ("time".to_owned(), Value::UInt(self.time)),
        ]))
    }
}

wyrm_core::name_enum! {
    /// The keys of a step in `~state` that are not part of what it does: left out of
    /// [`plan_hash`].
    pub enum Unhashed as "step key" without codec {
        Approval => "approval",
        Check => "check",
        Warn => "warn",
        ModelWarn => "model_warn",
        Reason => "reason",
        Result => "result",
    }
}

impl PlanOp {
    /// The stricter of the value recorded at planning time and the current
    /// policy: a policy change during planning never lowers the bar. A step
    /// that changes nothing never needs a human.
    pub fn requires_approval(&self, policy: &Policy) -> bool {
        self.op.changes() && (self.needs_approval || policy.mode.needs_approval(self.level))
    }

    /// The step in the `wyrm-agent run` plan format: `{"set": <node>, "value"}`,
    /// `{"invoke": <node>, "action", "args"}`, `{"deploy": <dataflows>, "def", "proposal"}`,
    /// `{"wait": <node>, "timeout_s"}`,
    /// `{"expect": <node>, "equals" | "min"/"max" | "changes", "timeout_s"}`, `{"sleep_s"}`.
    fn run_format(&self) -> BTreeMap<String, Value> {
        let mut m = BTreeMap::new();
        let node = Value::from(self.node.as_str());
        let secs = Value::Float(self.seconds.unwrap_or(0.0));
        match self.op {
            OpKind::Set => {
                m.insert("set".to_owned(), node);
                m.insert("value".to_owned(), self.payload.clone());
            }
            OpKind::Invoke => {
                m.insert("invoke".to_owned(), node);
                m.insert(
                    "action".to_owned(),
                    Value::from(self.action.as_deref().unwrap_or_default()),
                );
                m.insert("args".to_owned(), self.payload.clone());
            }
            OpKind::Deploy => {
                m.insert(
                    "deploy".to_owned(),
                    Value::from(self.key.strip_suffix(DEPLOY_SUFFIX).unwrap_or(&self.key)),
                );
                m.insert("def".to_owned(), self.payload.clone());
                if let Some(p) = &self.proposal {
                    m.insert("proposal".to_owned(), p.to_value());
                }
            }
            OpKind::Wait => {
                m.insert("wait".to_owned(), node);
                m.insert("timeout_s".to_owned(), secs);
            }
            OpKind::Expect => {
                m.insert("expect".to_owned(), node);
                if let Value::Map(test) = &self.payload {
                    m.extend(test.clone());
                }
                m.insert("timeout_s".to_owned(), secs);
            }
            OpKind::Sleep => {
                m.insert("sleep_s".to_owned(), secs);
            }
        }
        m
    }

    /// The step as the task's `~state` shows it: the run format, its number `n`, `level`,
    /// `after`, and what is said about it (`approval`: the bar of now, what `approve` will
    /// ask for; `check`; `warn`; `reason`; `result`).
    pub fn to_value(&self, n: usize, policy: &Policy) -> Value {
        let mut m = self.hashed(n);
        m.insert(
            "approval".to_owned(),
            Value::Bool(self.requires_approval(policy)),
        );
        m.insert("check".to_owned(), Value::from(self.check.name()));
        if let Some(w) = &self.warn {
            m.insert("warn".to_owned(), Value::from(w.as_str()));
        }
        if let Some(w) = &self.model_warn {
            m.insert("model_warn".to_owned(), Value::from(w.as_str()));
        }
        if let Some(r) = &self.reason {
            m.insert("reason".to_owned(), Value::from(r.as_str()));
        }
        if let Some(r) = &self.result {
            m.insert("result".to_owned(), r.to_value());
        }
        Value::Map(m)
    }

    /// What the step does, as [`plan_hash`] covers it: [`to_value`](Self::to_value) without
    /// the keys of [`Unhashed`].
    fn hashed(&self, n: usize) -> BTreeMap<String, Value> {
        let mut m = self.run_format();
        m.insert("n".to_owned(), Value::UInt(n as u64));
        m.insert("level".to_owned(), Value::from(self.level.name()));
        if !self.after.is_empty() {
            m.insert(
                "after".to_owned(),
                Value::Array(self.after.iter().map(|a| Value::UInt(*a as u64)).collect()),
            );
        }
        m
    }

    /// The request body of a step that changes something, byte for byte as the run sends
    /// it: what a human approval may be bound to (claim `args`, spec 04). `proofs` are those of
    /// a deploy; no other step has any.
    pub fn request_payload(&self, proofs: &Proofs) -> Result<Vec<u8>, PayloadError> {
        Ok(match self.op {
            OpKind::Set => wyrm_client::set_payload(self.payload.clone())?,
            OpKind::Invoke => wyrm_client::invoke_payload(&self.payload)?,
            OpKind::Deploy => wyrm_client::invoke_payload(&wyrm_client::deploy_args(
                self.payload.clone(),
                proofs,
            ))?,
            OpKind::Wait | OpKind::Expect | OpKind::Sleep => return Err(PayloadError::NoRequest),
        })
    }

    /// One line for the log and the model: `set <node>`, `expect <node>`, `sleep 5 s`.
    pub fn describe(&self) -> String {
        match self.op {
            OpKind::Sleep => format!("sleep {} s", self.seconds.unwrap_or(0.0)),
            OpKind::Invoke => format!("invoke {}", self.key),
            op => format!("{} {}", op.name(), self.node),
        }
    }
}

/// What an approval of a plan is bound to (`~state.plan_hash`, `approve {plan}`): the SHA-256
/// (hex) of the canonical CBOR of the plan as `~state.plan` shows it, each step without the
/// keys of [`Unhashed`]. Two plans with the same hash send the same requests at the same
/// levels, in the same order, with the same dependencies. The gateway and a client make the
/// same hash from the `~state` they read, so an approval of another plan is refused.
pub fn plan_hash(plan: &[PlanOp]) -> String {
    let steps = plan
        .iter()
        .enumerate()
        .map(|(i, op)| Value::Map(op.hashed(i + 1)))
        .collect();
    wyrm_core::hex::sha256_hex(wyrm_core::codec::value_to_vec(&Value::Array(steps)))
}

/// The steps of `plan` that do not run when the steps in `unapproved` (numbers from 1) get no
/// approval: those, and every step that needs one of them (`after`), with the step each one
/// is skipped for (itself for an unapproved one).
pub fn skipped(plan: &[PlanOp], unapproved: &[usize]) -> BTreeMap<usize, usize> {
    let mut out: BTreeMap<usize, usize> = unapproved.iter().map(|n| (*n, *n)).collect();
    // `after` names earlier steps only, so one pass in order settles every chain
    for (i, op) in plan.iter().enumerate() {
        let n = i + 1;
        if out.contains_key(&n) {
            continue;
        }
        if let Some(dep) = op.after.iter().find(|a| out.contains_key(a)) {
            out.insert(n, *dep);
        }
    }
    out
}

/// Suggestions a task may hold at a time, the rows of one, and the lengths of their texts
/// (bytes; longer text is cut).
pub const MAX_SUGGESTIONS: usize = 8;
pub const MAX_ROWS: usize = 16;
const MAX_LABEL: usize = 80;
const MAX_DETAIL: usize = 300;
/// Longest warning of a step the model may give (`propose {warn}`).
const MAX_WARN: usize = 300;

/// One row of a [`Suggestion`]: a node the same thing may be done for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// A full node key, inside what the agent and the asker of the task may read.
    pub key: String,
    pub label: String,
    pub detail: String,
}

/// What the model offers the person to ask next (tool `suggest`, ADR 0049 amendment of
/// 2026-11-14): a way out of a run that stopped, the same change for more nodes, a fix for
/// a step's warning. It is data for a card: nothing runs because of it. A person who picks
/// it sends a follow-up `ask`, and what that changes is a new plan they approve step by step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    /// `s1`, `s2`, …: unique among the suggestions the task holds.
    pub id: String,
    pub label: String,
    pub detail: String,
    /// How many changes the model expects the follow-up to plan; 0: it changes nothing. The
    /// model's guess, for the tag on the card: the plan that follows is checked as any plan.
    pub changes: u32,
    /// The plan step (from 1) this is a fix for; `None`: about the task as a whole.
    pub step: Option<usize>,
    pub rows: Vec<Row>,
}

impl Suggestion {
    pub fn to_value(&self) -> Value {
        let mut m = BTreeMap::new();
        m.insert("id".to_owned(), Value::from(self.id.as_str()));
        m.insert("label".to_owned(), Value::from(self.label.as_str()));
        m.insert("detail".to_owned(), Value::from(self.detail.as_str()));
        m.insert("changes".to_owned(), Value::UInt(self.changes.into()));
        if let Some(n) = self.step {
            m.insert("step".to_owned(), Value::UInt(n as u64));
        }
        if !self.rows.is_empty() {
            let rows = self.rows.iter().map(|r| {
                Value::Map(BTreeMap::from([
                    ("key".to_owned(), Value::from(r.key.as_str())),
                    ("label".to_owned(), Value::from(r.label.as_str())),
                    ("detail".to_owned(), Value::from(r.detail.as_str())),
                ]))
            });
            m.insert("rows".to_owned(), Value::Array(rows.collect()));
        }
        Value::Map(m)
    }
}

/// [s] trimmed and at most [max] bytes, the `…` that marks a cut included.
fn cut(s: &str, max: usize) -> String {
    const MORE: &str = "…";
    let s = s.trim();
    if s.len() <= max {
        return s.to_owned();
    }
    let mut end = max.saturating_sub(MORE.len());
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{MORE}", &s[..end])
}

/// A suggestion of the model (`suggest`) without its id, checked and bounded: `steps` is
/// the length of the plan so far, `asker_reads(node)` says whether the asker of the task
/// may read a node. A row names a node inside what the agent may read and inside what the
/// asker may read: the model offers nobody a node they could not have looked at.
pub fn suggestion_of(
    input: &Json,
    policy: &Policy,
    steps: usize,
    asker_reads: impl Fn(&str) -> bool,
) -> Result<Suggestion, SuggestError> {
    let input = crate::decode::suggest(input)?;
    let label = cut(&input.label, MAX_LABEL);
    if label.is_empty() {
        return Err(SuggestError::Label);
    }
    let changes = match input.changes {
        None => 0,
        Some(n) if n <= 50 => n,
        Some(_) => return Err(SuggestError::Changes),
    };
    let step = match input.step {
        None => None,
        Some(n) if (1..=steps).contains(&n) => Some(n),
        Some(_) => return Err(SuggestError::Step(steps)),
    };
    let mut rows: Vec<Row> = Vec::new();
    let given = input.rows.unwrap_or_default();
    if given.len() > MAX_ROWS {
        return Err(SuggestError::Rows(MAX_ROWS));
    }
    for r in given {
        let key = policy.node_key(&r.path)?;
        policy.may_read(&key)?;
        if !asker_reads(&key) {
            return Err(SuggestError::Asker(key));
        }
        if rows.iter().any(|x| x.key == key) {
            return Err(SuggestError::Twice(key));
        }
        let label = cut(&r.label, MAX_LABEL);
        if label.is_empty() {
            return Err(SuggestError::Row);
        }
        rows.push(Row {
            key,
            label,
            detail: cut(&r.detail, MAX_DETAIL),
        });
    }
    Ok(Suggestion {
        id: String::new(),
        label,
        detail: cut(&input.detail, MAX_DETAIL),
        changes,
        step,
        rows,
    })
}

/// Findings a task may hold (tool `found`).
pub const MAX_FINDINGS: usize = 12;

/// What the model read about one node (tool `found`, ADR 0049 amendment 2 of 2026-11-14):
/// a row of *What I found* in the Explorer drawer. It is the model's words about a node it
/// read, nothing more: no verdict of the link, no command. A reader that marks the row
/// good or bad takes that from the node's live value, read with its own rights.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// A full node key, inside what the agent and the asker of the task may read.
    pub key: String,
    pub label: String,
    pub detail: String,
}

impl Finding {
    pub fn to_value(&self) -> Value {
        Value::Map(BTreeMap::from([
            ("key".to_owned(), Value::from(self.key.as_str())),
            ("label".to_owned(), Value::from(self.label.as_str())),
            ("detail".to_owned(), Value::from(self.detail.as_str())),
        ]))
    }
}

wyrm_core::name_enum! {
    /// Why a finding of the model was not noted (`~state.findings_refused`, by name with a
    /// count): fixed words, never the model's text. A reader says from them why rows are
    /// missing.
    #[derive(PartialOrd, Ord)]
    pub enum Refused as "refusal" {
        /// The asker's rights are not known: their token had no `auth`, or the link restarted.
        RightsUnknown => "rights_unknown",
        /// The asker's rights were known from a token that has expired.
        RightsExpired => "rights_expired",
        /// The node is outside what the agent or the asker may read.
        OutsideRights => "outside_rights",
        /// The task already holds [`MAX_FINDINGS`].
        Limit => "limit",
        /// No node key or no label.
        Invalid => "invalid",
    }
}

/// A finding of the model (`found`), checked and bounded as a row of a suggestion: the
/// node is a plain key of the site inside what the agent may read, and `asker_reads(node)`
/// says the asker of the task may read it too. A refusal says why, in fixed words, and
/// what to tell the model.
pub fn finding_of(
    input: &Json,
    policy: &Policy,
    asker_reads: impl Fn(&str) -> bool,
) -> Result<Finding, (Refused, String)> {
    let invalid = |e: String| (Refused::Invalid, e);
    let input = crate::decode::found(input).map_err(|e| invalid(e.to_string()))?;
    let key = policy
        .node_key(&input.path)
        .map_err(|e| invalid(e.to_string()))?;
    policy
        .may_read(&key)
        .map_err(|e| (Refused::OutsideRights, e.to_string()))?;
    if !asker_reads(&key) {
        return Err((
            Refused::OutsideRights,
            format!("{key}: the asker of this task may not read it"),
        ));
    }
    let label = cut(&input.label, MAX_LABEL);
    if label.is_empty() {
        return Err(invalid("`label` (text) is required".into()));
    }
    Ok(Finding {
        key,
        label,
        detail: cut(&input.detail, MAX_DETAIL),
    })
}

/// The `after` of a new step: what the model named, else the latest earlier step that
/// changes something on the step's node or on a node above it (it makes or prepares what
/// this step needs). `sleep` depends on the step before it.
fn after_of(
    given: Option<&[usize]>,
    plan: &[PlanOp],
    op: OpKind,
    node: &str,
) -> Result<Vec<usize>, ProposeError> {
    if let Some(given) = given {
        let mut out = Vec::new();
        for &n in given {
            if !(1..=plan.len()).contains(&n) {
                return Err(ProposeError::After(plan.len()));
            }
            if !out.contains(&n) {
                out.push(n);
            }
        }
        out.sort_unstable();
        return Ok(out);
    }
    if op == OpKind::Sleep {
        return Ok(if plan.is_empty() {
            Vec::new()
        } else {
            vec![plan.len()]
        });
    }
    Ok(plan
        .iter()
        .enumerate()
        .rev()
        .find(|(_, p)| p.op.changes() && under(node, &p.node))
        .map(|(i, _)| vec![i + 1])
        .unwrap_or_default())
}

/// A number of seconds the model gave as `k`, `default` when it gave none.
fn seconds(given: Option<f64>, k: &'static str, default: f64) -> Result<f64, ProposeError> {
    match given {
        None => Ok(default),
        Some(s) if s >= 0.0 => Ok(s.min(MAX_STEP_WAIT_S)),
        Some(_) => Err(ProposeError::Seconds(k)),
    }
}

/// The test of an `expect` step as a map: one of `equals`, `min`/`max`, `changes`; empty:
/// any value.
fn expect_test(input: &crate::decode::Propose) -> Value {
    let mut m = BTreeMap::new();
    if let Some(v) = &input.equals {
        m.insert("equals".to_owned(), v.clone());
    } else if input.changes {
        m.insert("changes".to_owned(), Value::Bool(true));
    } else {
        for (k, x) in [("min", input.min), ("max", input.max)] {
            if let Some(x) = x {
                m.insert(k.to_owned(), Value::Float(x));
            }
        }
    }
    Value::Map(m)
}

wyrm_core::name_enum! {
    /// The limits of a point (`~meta.cfg`).
    enum Limit as "limit" without codec {
        Min => "min",
        Max => "max",
    }
}

/// A value at a limit of its point: the person should see it before approving.
fn limit_warning(meta: &wyrm_core::NodeMeta, v: &Value) -> Option<String> {
    let x = v.as_f64()?;
    Limit::ALL.iter().find_map(|k| {
        let bound = meta.cfg_value(k.name())?.as_f64()?;
        (x == bound).then(|| format!("the value {x} is at the point's {k} ({bound})"))
    })
}

/// A person's approval does not outlive long waits: the model learns it here, not the person
/// at the step.
fn within_an_approval(plan: &[PlanOp], needs_approval: bool) -> Result<(), ProposeError> {
    let waits = waits_before(plan, plan.len() + 1, |_| false);
    if needs_approval && waits > MAX_WAIT_BEFORE_APPROVAL_S {
        return Err(ProposeError::Waits {
            waits,
            max: MAX_WAIT_BEFORE_APPROVAL_S,
        });
    }
    Ok(())
}

/// Dry-run check of a proposal (the `wyrm-mcp` rules): node key, policy,
/// `~meta` (type, enum, bounds, action schema), level, approval need. `plan` is the plan so
/// far: a step on a node that does not exist yet is taken when an earlier step may make it
/// (`check: at_run`), and is then checked when it runs.
pub async fn check_proposal(
    reader: &WyrmClient,
    policy: &Policy,
    plan: &[PlanOp],
    input: &Json,
) -> Result<PlanOp, ProposeError> {
    let input = crate::decode::propose(input)?;
    let op =
        OpKind::from_name(&input.op).ok_or_else(|| ProposeError::UnknownOp(input.op.clone()))?;
    let reason = input
        .reason
        .as_deref()
        .map(|s| s.chars().take(500).collect());
    // What the model says the person must know (an address in use): shown on the step.
    let told = input
        .warn
        .as_deref()
        .map(|w| cut(w, MAX_WARN))
        .filter(|w| !w.is_empty());
    let blank = PlanOp {
        op,
        node: String::new(),
        key: String::new(),
        action: None,
        payload: Value::Null,
        proposal: None,
        seconds: None,
        level: Perm::Read,
        needs_approval: false,
        reason,
        check: Check::Now,
        warn: None,
        model_warn: told,
        after: Vec::new(),
        result: None,
    };
    if op == OpKind::Sleep {
        return Ok(PlanOp {
            seconds: Some(seconds(input.seconds, "seconds", 1.0)?),
            after: after_of(input.after.as_deref(), plan, op, "")?,
            ..blank
        });
    }
    if op == OpKind::Deploy {
        let planned = crate::flow::plan_deploy(reader, policy, plan, &input).await?;
        within_an_approval(plan, true)?;
        return Ok(PlanOp {
            after: after_of(input.after.as_deref(), plan, op, &planned.node)?,
            key: format!("{}{DEPLOY_SUFFIX}", policy.flows()),
            node: planned.node,
            payload: planned.def,
            proposal: Some(Proposal::Flow(planned.proposal)),
            // a person always: the agent's own key deploys nothing
            level: Perm::Config,
            needs_approval: true,
            ..blank
        });
    }
    let path = input.path.as_deref().ok_or(ProposeError::Path)?;
    let node = policy.node_key(path)?;
    let after = after_of(input.after.as_deref(), plan, op, &node)?;
    if !op.changes() {
        // a proof step reads: inside what the model may read, no approval
        policy.may_read(&node)?;
        return Ok(PlanOp {
            key: node.clone(),
            payload: match op {
                OpKind::Expect => expect_test(&input),
                _ => Value::Null,
            },
            seconds: Some(seconds(input.timeout_s, "timeout_s", 10.0)?),
            node,
            after,
            ..blank
        });
    }
    if input
        .action
        .as_deref()
        .is_some_and(|a| op == OpKind::Invoke && crate::flow::deploys(policy, &node, a))
    {
        return Err(FlowError::UseDeploy.into());
    }
    policy.may_touch(&node)?;
    let action = match op {
        OpKind::Invoke => {
            let a = input.action.clone().ok_or(ProposeError::Action)?;
            wyrm_core::keyspace::validate_segment(&a)?;
            Some(a)
        }
        _ => None,
    };
    let key = match &action {
        Some(a) => format!("{node}/~act/{a}"),
        None => format!("{node}/~set"),
    };
    let meta = match reader.meta_expanded(&node).await {
        Ok(m) => Some(m),
        // made by an earlier step: checked when it runs
        Err(e) if e.is(wyrm_core::Status::NotFound) && !after.is_empty() => None,
        Err(cause) => return Err(ProposeError::Meta { node, cause }),
    };
    let (payload, mut level, warn) = match (&meta, &action) {
        (Some(meta), None) => {
            let level = check::set_level(meta)?;
            let v = input.value.clone().ok_or(ProposeError::Value)?;
            let v = check::coerce_enum(meta.ty, meta.enum_values.as_deref(), v);
            check::validate_value(meta, &v)?;
            let warn = limit_warning(meta, &v);
            (v, level, warn)
        }
        (Some(meta), Some(action)) => {
            let level = check::action_level(meta, action)?;
            let act = meta
                .actions
                .as_ref()
                .and_then(|a| a.get(action))
                .cloned()
                .unwrap_or_default();
            let args = check::prepare_args(&act.params, input.args.clone())?;
            (Value::Map(args), level, None)
        }
        // Unknown until the node exists: sent as given, at `write`. A node that then asks
        // for more refuses the step; the token never gives more than was approved.
        (None, None) => (
            input.value.clone().ok_or(ProposeError::Value)?,
            Perm::Write,
            None,
        ),
        (None, Some(a)) => (
            Value::Map(input.args.clone()),
            // a flow an earlier step deploys: its actions are known
            match under(&node, &policy.flows()) && a != "trigger" {
                true => Perm::Config,
                false => Perm::Write,
            },
            None,
        ),
    };
    if check::is_control_plane(&policy.site, &node) {
        level = Perm::Config;
    }
    within_an_approval(plan, policy.mode.needs_approval(level))?;
    Ok(PlanOp {
        node,
        key,
        action,
        payload,
        level,
        needs_approval: policy.mode.needs_approval(level),
        check: if meta.is_some() {
            Check::Now
        } else {
            Check::AtRun
        },
        // the link's own finding; the model's words stay in `model_warn`
        warn,
        after,
        ..blank
    })
}

/// Tool definitions for the Messages API (`tools`).
pub fn definitions() -> Json {
    let path = json!({"type": "string", "description": "Node key, `wy/<site>/downstream/<link>/<path>` or relative to the site (`downstream/mock/p0`)."});
    json!([
        {"name": "tree_list", "description": "(Read tools see only allowed_prefixes and pub/**.) Children of a node with their ~meta summary (type, unit, writable, display, has_children). `downstream` lists links. Paged with from/limit; `next` is the next `from`.",
         "input_schema": {"type": "object", "properties": {"path": path, "from": {"type": "integer"}, "limit": {"type": "integer"}}, "required": ["path"]}},
        {"name": "tree_resolve", "description": "Descendant keys of a node, optionally filtered by ~meta fields (`match`, e.g. `type:1;unit:°C`) and depth. Cheap: keys only.",
         "input_schema": {"type": "object", "properties": {"path": path, "match": {"type": "string"}, "depth": {"type": "integer"}}, "required": ["path"]}},
        {"name": "node_meta", "description": "Full ~meta of a node: type, unit, enum, writable level, cfg (min/max), attr, actions with parameter schemas and levels, children. expand=true folds in the profile chain.",
         "input_schema": {"type": "object", "properties": {"path": path, "expand": {"type": "boolean"}}, "required": ["path"]}},
        {"name": "value_get", "description": "Current values (~val) of up to 200 nodes: {path: {v, q, t}} or {error}. An enum value has `v` = its index and `name` = its name; report the name.",
         "input_schema": {"type": "object", "properties": {"paths": {"type": "array", "items": {"type": "string"}}}, "required": ["paths"]}},
        {"name": "profiles", "description": "Node profiles under wy/<site>/pub/<name>/~meta. This is also the device-model catalog: a profile named `<vendor>:<model>` describes one device model, and its `attr` carries the model data (e.g. `registers`, point profiles, typical cfg, documentation links). Filter by a name substring.",
         "input_schema": {"type": "object", "properties": {"filter": {"type": "string"}}}},
        {"name": "flow_get", "description": "The definition (~def) of a flow as JSON, whole: a long one comes in parts. The first line says `bytes <from>–<to> of <size>, text <mark>, next <n>`: go on with from=<n>. The last part says `end, base <version>` and the flow's state. Read a flow to its end before you change it: a deploy replaces the whole definition and needs that `base`. Another <mark> in the middle: the flow was deployed anew, start again.",
         "input_schema": {"type": "object", "properties": {"id": {"type": "string"}, "from": {"type": "integer"}}, "required": ["id"]}},
        {"name": "flow_validate", "description": "Compile a flow definition (spec 06) on the flow engine without deploying it: {ok, error?, targets (what it commands), sources (what it reads)}. A definition is {\"id\": \"<name>\", \"description\": \"…\", \"permissions\": {\"maxperm\": \"read\"|\"write\"}, \"nodes\": {\"<node_id>\": {\"type\": \"<block type>\", …its params}}, \"edges\": [[\"<node_id>.<output>\", \"<node_id>.<input>\"]], \"layout\": {\"<node_id>\": [x, y]}}. Keys inside it are relative to the site (`downstream/mock/p0`). `maxperm` is `write` when a block commands a node.",
         "input_schema": {"type": "object", "properties": {"def": {"type": "object"}}, "required": ["def"]}},
        {"name": "node_types", "description": "The blocks a flow may use. Without arguments: their type names by category. filter: a line for each block whose type, category or description holds the text. types: the whole entry of up to 6 blocks (inputs, outputs, params with types, defaults and choices). Read the entry of every block before you put it into a definition.",
         "input_schema": {"type": "object", "properties": {"types": {"type": "array", "items": {"type": "string"}}, "filter": {"type": "string"}}}},
        {"name": "spec", "description": "The normative WYRM spec: 01 keyspace, 02 meta, 03 val, 04 attachment, 05 methods, 06 flow-def, readme, tables, changelog. Without a section: the list.",
         "input_schema": {"type": "object", "properties": {"section": {"type": "string"}}}},
        {"name": "propose", "description": "Add one step to the task plan. It is NOT executed now: it is checked against ~meta (type, enum, min/max, action schema) and the agent's allowed_prefixes, then shown to a human who approves the steps they want. op=set needs `value`; op=invoke needs `action` and `args`; op=deploy puts a dataflow in place, new or changed: it needs `def`, the whole definition (its `version` is set for you, always one above the current one) and, for a flow that exists, `base` from the last part of flow_get, or `path` (dataflows/<id>) and `version` to bring an earlier version back; the engine compiles it now and nothing is deployed; the person sees the flow and what it commands. Start, stop, reload and remove a flow with op=invoke on dataflows/<id>. Prove the plan with steps that only read and need no approval: op=wait (until the node `path` exists), op=expect (until the value of `path` is `equals`, or within `min`/`max`, or `changes`; none of them: any value), op=sleep (`seconds`). The answer is {ok, n, check, warn?}: `check` is `now` (checked against the live tree) or `at_run` (the node does not exist yet; an earlier step makes it); show `warn` to the person. An error result means the step was not added; fix it or explain why it is impossible. Read the node with node_meta first.",
         "input_schema": {"type": "object", "properties": {
            "op": {"type": "string", "enum": OpKind::NAMES},
            "path": path,
            "value": {"description": "New value for op=set (enum by name or index; binary as {\"$bytes\": \"<base64>\"})."},
            "action": {"type": "string", "description": "Action name for op=invoke."},
            "args": {"type": "object", "description": "Action arguments for op=invoke."},
            "def": {"type": "object", "description": "op=deploy: the whole flow definition (see flow_validate)."},
            "base": {"type": "integer", "description": "op=deploy with `def` of a flow that exists: the `base` of flow_get's last part."},
            "version": {"type": "integer", "description": "op=deploy without `def`: the earlier version of the flow `path` to bring back."},
            "equals": {"description": "op=expect: the value to wait for."},
            "min": {"type": "number"}, "max": {"type": "number"},
            "changes": {"type": "boolean", "description": "op=expect: two different values are seen."},
            "timeout_s": {"type": "number", "description": "op=wait/expect: seconds to wait (default 10, at most 600)."},
            "seconds": {"type": "number", "description": "op=sleep."},
            "after": {"type": "array", "items": {"type": "integer"}, "description": "Numbers of the earlier steps this step needs: it is skipped when the person leaves one of them out. Default: the latest earlier change on this node or a node above it."},
            "reason": {"type": "string", "description": "One sentence: why this step is needed."},
            "warn": {"type": "string", "description": "One sentence the person must read before approving this step, when you found a risk in the tree (an address another device uses, a value that stops something). Offer its fixes with `suggest` and this step's number."}
         }, "required": ["op"]}},
        {"name": "suggest", "description": "Offer the person something to ask next. Nothing runs because of it: the person sees `label` and `detail` on a card and, when they pick it, you get it as a new task that follows this one, and plan it there. Use it for: a fix for the warning of a plan step (`step` = its number); the same change for more nodes you read (`rows`, one per node: the person ticks the ones they want); a way out when a run stopped. `changes` is how many changes it would take (0: it only reads or explains). For a message to a person (ask a colleague first), put the draft in `detail`. At most 3 for one purpose; name only what you read in the tree.",
         "input_schema": {"type": "object", "properties": {
            "label": {"type": "string", "description": "A few words, as on a button: `Try slave id 4`."},
            "detail": {"type": "string", "description": "One or two sentences: what it would do and why."},
            "changes": {"type": "integer", "description": "How many changes it would take; 0: none."},
            "step": {"type": "integer", "description": "The number of the plan step this is a fix for."},
            "rows": {"type": "array", "items": {"type": "object", "properties": {
                "path": path, "label": {"type": "string"}, "detail": {"type": "string"}
            }, "required": ["path", "label"]}, "description": "Nodes the same thing may be done for (at most 16)."}
         }, "required": ["label"]}},
        {"name": "found", "description": "Note one thing you read about a node, for the person's list *What I found*: `label` names the node as a person would (`plc1`, `valve`), `detail` says in a few words what you read (`4 of 5 points good`, `bad since 03:12, exception 0x02`). One row per node, at most 12 in a task: a second call on a node replaces what you noted for it; only nodes you read in the tree. It changes nothing and is no check: the person's screen marks the row from the node's live value, not from your words.",
         "input_schema": {"type": "object", "properties": {
            "path": path,
            "label": {"type": "string", "description": "A few words: the node's name."},
            "detail": {"type": "string", "description": "What you read, in a few words."}
         }, "required": ["path", "label"]}},
        {"name": "ask_user", "description": "Ask the person one question before you plan, when the task leaves a real choice open. At most 3 questions in one turn. Give up to 6 options; every option must name something you have read in the tree (a node, a value, a profile), never a guess. The task then waits; the answer comes back as this tool's result.",
         "input_schema": {"type": "object", "properties": {
            "question": {"type": "string"},
            "options": {"type": "array", "items": {"type": "object", "properties": {
                "id": {"type": "string"}, "label": {"type": "string"}, "detail": {"type": "string"}
            }, "required": ["id", "label"]}},
            "multiple": {"type": "boolean", "description": "Several options may be picked."},
            "free_text": {"type": "boolean", "description": "The person may answer in their own words."}
         }, "required": ["question"]}}
    ])
}

wyrm_core::name_enum! {
    /// The tools the model is offered ([`definitions`]), by the name it calls them.
    pub enum Tool as "tool" without codec {
        TreeList => "tree_list",
        TreeResolve => "tree_resolve",
        NodeMeta => "node_meta",
        ValueGet => "value_get",
        Profiles => "profiles",
        FlowGet => "flow_get",
        FlowValidate => "flow_validate",
        NodeTypes => "node_types",
        Spec => "spec",
        Propose => "propose",
        Suggest => "suggest",
        Found => "found",
        AskUser => "ask_user",
    }
}

impl Tool {
    /// The tool plans or asks: not offered after a run.
    pub fn plans(self) -> bool {
        matches!(self, Tool::Propose | Tool::AskUser)
    }
}

/// The tool a definition of [`definitions`] is of.
fn tool_of(definition: &Json) -> Option<Tool> {
    #[derive(serde::Deserialize)]
    struct Named {
        name: String,
    }
    let n: Named = serde::Deserialize::deserialize(definition).ok()?;
    Tool::from_name(&n.name)
}

/// The tools of the turn after a run stopped: the read tools, `found` and `suggest`.
/// Nothing is planned there and nobody is asked.
pub fn review_definitions() -> Json {
    let all = definitions();
    Json::Array(
        all.as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[])
            .iter()
            .filter(|t| !tool_of(t).is_some_and(Tool::plans))
            .cloned()
            .collect(),
    )
}

/// Read-only tools over a `WyrmClient`.
pub struct Reader<'a> {
    pub client: &'a WyrmClient,
    pub policy: &'a Policy,
    pub site: &'a str,
    pub timeout: Duration,
}

type Out = Result<Json, String>;

/// Bytes of a flow's `~val` in `flow_get`.
const MAX_FLOW_STATE: usize = 1_000;

/// The input of a read tool, typed.
fn read_in(input: &Json) -> Result<ReadIn, String> {
    crate::decode::read_in(input).map_err(|e| e.to_string())
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Reader<'_> {
    /// Run tool `name`; `None` if it is not a read-only tool.
    pub async fn call(&self, tool: Tool, input: &Json) -> Option<Out> {
        Some(match tool {
            Tool::TreeList => self.tree_list(input).await,
            Tool::TreeResolve => self.tree_resolve(input).await,
            Tool::NodeMeta => self.node_meta(input).await,
            Tool::ValueGet => self.value_get(input).await,
            Tool::Profiles => self.profiles(input).await,
            Tool::FlowGet => self.flow_get(input).await,
            Tool::FlowValidate => self.flow_validate(input).await,
            Tool::NodeTypes => self.node_types(input).await,
            Tool::Spec => read_in(input).map(|i| spec(&i)),
            Tool::Propose | Tool::Suggest | Tool::Found | Tool::AskUser => return None,
        })
    }

    /// The `path` argument as a node key the model may read.
    fn node(&self, input: &ReadIn) -> Result<String, String> {
        let path = input.path.as_deref().ok_or("`path` (string) is required")?;
        let node = node_key(self.site, path)?;
        self.policy.may_read(&node)?;
        Ok(node)
    }

    async fn tree_list(&self, input: &Json) -> Out {
        let input = &read_in(input)?;
        let node = self.node(input)?;
        let kids = self.client.children(&node).await.map_err(err)?;
        let total = kids.len();
        let from = input.from.unwrap_or(0).min(total);
        let limit = input
            .limit
            .unwrap_or(LIST_LIMIT_DEFAULT)
            .clamp(1, LIST_LIMIT_MAX);
        let items: Vec<Json> = kids
            .into_iter()
            .skip(from)
            .take(limit)
            .map(|c| {
                let mut m = meta_to_json(&c.meta);
                if let Json::Object(o) = &mut m {
                    o.insert("name".into(), c.name.clone().into());
                    o.insert("path".into(), format!("{node}/{}", c.name).into());
                }
                m
            })
            .collect();
        let next = (from + items.len() < total).then_some(from + items.len());
        Ok(json!({ "path": node, "total": total, "from": from, "next": next, "children": items }))
    }

    async fn tree_resolve(&self, input: &Json) -> Out {
        let input = &read_in(input)?;
        let node = self.node(input)?;
        let keys = self
            .client
            .resolve(&node, input.matching.as_deref(), input.depth)
            .await
            .map_err(err)?;
        Ok(json!({ "path": node, "count": keys.len(), "keys": keys }))
    }

    async fn node_meta(&self, input: &Json) -> Out {
        let input = &read_in(input)?;
        let node = self.node(input)?;
        let m = if input.expand {
            self.client.meta_expanded(&node).await
        } else {
            self.client.meta(&node).await
        }
        .map_err(err)?;
        let mut j = meta_to_json(&m);
        if let Json::Object(o) = &mut j {
            o.insert("path".into(), node.into());
        }
        Ok(j)
    }

    async fn get_one(&self, key: &str, ptok: Option<Vec<u8>>) -> Result<Vec<u8>, ReadError> {
        let att = Attachment {
            ptok,
            ..Default::default()
        };
        let rx = self
            .client
            .session()
            .get(key)
            .timeout(self.timeout)
            .attachment(wyrm_core::codec::to_vec(&att)?)
            .await
            .map_err(ReadError::Get)?;
        let reply = rx
            .recv_async()
            .await
            .map_err(|_closed| ReadError::NoReply(key.to_owned()))?;
        let s = reply.result().map_err(|e| ReadError::Reply {
            key: key.to_owned(),
            text: String::from_utf8_lossy(&e.payload().to_bytes()).into_owned(),
        })?;
        let att: Attachment = match s.attachment() {
            Some(a) => wyrm_core::codec::from_slice(&a.to_bytes())?,
            None => Attachment::default(),
        };
        if let Some(status) = att.status.filter(|s| s.group() == StatusGroup::Error) {
            return Err(ReadError::Status {
                key: key.to_owned(),
                status,
                message: att.err.unwrap_or_default(),
            });
        }
        Ok(s.payload().to_bytes().to_vec())
    }

    pub async fn read_val(&self, node: &str) -> Result<Sample, ReadError> {
        let key = format!("{node}/~val");
        let p = self.get_one(&key, None).await?;
        wyrm_core::codec::from_slice(&p).map_err(|cause| ReadError::Payload { key, cause })
    }

    async fn value_get(&self, input: &Json) -> Out {
        let input = &read_in(input)?;
        let paths = input
            .paths
            .as_deref()
            .ok_or("`paths` (array of strings) is required")?;
        if paths.len() > VALUE_GET_MAX {
            return Err(format!("at most {VALUE_GET_MAX} paths per call"));
        }
        let mut out = Map::new();
        for path in paths {
            let r =
                match node_key(self.site, path).and_then(|n| self.policy.may_read(&n).map(|_| n)) {
                    Ok(node) => match self.read_val(&node).await {
                        Ok(s) => {
                            let mut j = sample_to_json(&s);
                            // An enum travels as its index: the model gets the
                            // name beside it, so it never reports a bare code.
                            if let Some(i) = enum_index(&s.v) {
                                if let Ok(m) = self.client.meta(&node).await {
                                    if let Some(name) = enum_name(m.enum_values.as_deref(), i) {
                                        j["name"] = name.into();
                                    }
                                }
                            }
                            j
                        }
                        Err(e) => json!({ "error": e.to_string() }),
                    },
                    Err(e) => json!({ "error": e.to_string() }),
                };
            out.insert(path.to_owned(), r);
        }
        Ok(Json::Object(out))
    }

    async fn profiles(&self, input: &Json) -> Out {
        let input = &read_in(input)?;
        let prefix = format!("wy/{}/pub/", self.site);
        let rx = self
            .client
            .session()
            .get(format!("{prefix}*/~meta"))
            .consolidation(ConsolidationMode::None)
            .timeout(self.timeout)
            .await
            .map_err(err)?;
        let filter = input.filter.as_deref().map(str::to_lowercase);
        let mut found = BTreeMap::new();
        while let Ok(r) = rx.recv_async().await {
            let Ok(s) = r.result() else { continue };
            let Some(name) = s
                .key_expr()
                .as_str()
                .strip_prefix(&prefix)
                .and_then(|r| r.strip_suffix("/~meta"))
            else {
                continue;
            };
            if filter
                .as_ref()
                .is_some_and(|f| !name.to_lowercase().contains(f))
            {
                continue;
            }
            if let Ok(def) = wyrm_core::codec::from_slice::<ProfileDef>(&s.payload().to_bytes()) {
                found.insert(name.to_owned(), profile_to_json(name, &def));
            }
        }
        Ok(json!({ "count": found.len(), "profiles": found.into_values().collect::<Vec<_>>() }))
    }

    async fn flow_get(&self, input: &Json) -> Out {
        let input = &read_in(input)?;
        let id = input.id.as_deref().ok_or("`id` (string) is required")?;
        wyrm_core::keyspace::validate_segment(id).map_err(err)?;
        let node = format!("wy/{}/dataflows/{id}", self.site);
        // Before any proof is minted or a definition is read.
        self.policy.may_read(&node)?;
        let key = format!("{node}/~def");
        let payload = self.get_one(&key, self.client.proof(&key)).await?;
        let part = crate::flow::part(&payload, input.from.unwrap_or(0)).map_err(err)?;
        let mut text = part.head;
        if part.last {
            let state = self
                .read_val(&node)
                .await
                .map(|s| sample_to_json(&s))
                .unwrap_or_else(|e| json!({ "error": e.to_string() }));
            text.push_str("\nstate ");
            text.push_str(&cut(&state.to_string(), MAX_FLOW_STATE));
        }
        text.push('\n');
        text.push_str(&part.body);
        Ok(Json::String(text))
    }

    async fn flow_validate(&self, input: &Json) -> Out {
        let input = &read_in(input)?;
        self.policy.may_use_flows()?;
        let def = input.def.clone().ok_or("`def` is required")?;
        let args = Value::Map(BTreeMap::from([("def".to_owned(), def)]));
        let r = self
            .client
            .invoke_one(&self.policy.flows(), "validate", args)
            .await
            .map_err(err)?;
        Ok(r.map(|v| wyrm_mcp_core::json::value_to_json(&v))
            .unwrap_or(Json::Null))
    }

    /// The block catalog of the engine (`dataflows/~act/node_types`) in parts the model can
    /// read: the names by category; with `filter` the blocks whose name, category or text
    /// holds it, a line each; with `types` those blocks whole.
    async fn node_types(&self, input: &Json) -> Out {
        let input = &read_in(input)?;
        self.policy.may_use_flows()?;
        let r = self
            .client
            .invoke_one(
                &self.policy.flows(),
                "node_types",
                Value::Map(BTreeMap::new()),
            )
            .await
            .map_err(err)?;
        let rows = crate::decode::catalog(r.unwrap_or(Value::Null)).map_err(err)?;
        crate::flow::catalog_part(&rows, input.types.as_deref(), input.filter.as_deref())
            .map_err(err)
    }
}

fn spec(input: &ReadIn) -> Json {
    use wyrm_mcp_core::spec;
    match input.section.as_deref().filter(|s| !s.trim().is_empty()) {
        None => Json::Array(
            spec::FILES
                .iter()
                .map(|f| json!({ "section": f.file, "title": f.title }))
                .collect(),
        ),
        Some(s) => match spec::find(s) {
            Some(f) => Json::String(f.text.to_owned()),
            None => json!({ "error": format!("no spec section {s:?}") }),
        },
    }
}

/// The index an enum value would have: a whole number that is not negative.
fn enum_index(v: &Value) -> Option<usize> {
    match v {
        Value::UInt(u) => usize::try_from(*u).ok(),
        Value::Int(i) => usize::try_from(*i).ok(),
        _ => None,
    }
}

/// The name of index `i` in a node's enum, when the node has one.
fn enum_name(values: Option<&[String]>, i: usize) -> Option<&str> {
    values?.get(i).map(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An approval is made when the person approves and spent when the step is sent: the
    /// waits between the two are those of the proof steps before it that run.
    #[test]
    fn the_waits_before_a_step_are_those_of_the_proofs_that_run() {
        let step = |op: OpKind, seconds: Option<f64>| PlanOp {
            op,
            node: String::new(),
            key: String::new(),
            action: None,
            payload: Value::Null,
            seconds,
            level: Perm::Read,
            proposal: None,
            needs_approval: false,
            reason: None,
            check: Check::Now,
            warn: None,
            model_warn: None,
            after: Vec::new(),
            result: None,
        };
        let plan = [
            step(OpKind::Set, None),
            step(OpKind::Expect, Some(100.0)),
            step(OpKind::Sleep, Some(200.0)),
            step(OpKind::Set, None),
            step(OpKind::Wait, Some(50.0)),
        ];
        let all = |_: usize| false;
        assert_eq!(waits_before(&plan, 1, all), 0.0);
        assert_eq!(waits_before(&plan, 2, all), 0.0);
        assert_eq!(waits_before(&plan, 4, all), 300.0);
        // the step's own wait is not before it; a step after the last one sees them all
        assert_eq!(waits_before(&plan, 5, all), 300.0);
        assert_eq!(waits_before(&plan, 6, all), 350.0);
        // a proof that is skipped waits for nothing
        assert_eq!(waits_before(&plan, 4, |n| n == 3), 100.0);
    }

    /// A cut text keeps its bound with the `…` that marks it, on a char boundary.
    #[test]
    fn a_cut_text_keeps_its_bound_with_the_ellipsis() {
        assert_eq!(cut("  short  ", 80), "short");
        let long = "x".repeat(500);
        let c = cut(&long, MAX_LABEL);
        assert!(c.len() <= MAX_LABEL && c.ends_with('…'), "{}", c.len());
        let c = cut(&long, MAX_DETAIL);
        assert!(c.len() <= MAX_DETAIL, "{}", c.len());
        // two-byte chars: never cut inside one
        let c = cut(&"ё".repeat(100), MAX_LABEL);
        assert!(c.len() <= MAX_LABEL && c.ends_with('…'), "{}", c.len());
    }

    #[test]
    fn an_enum_value_has_a_name() {
        let names = ["new".to_owned(), "connecting".into(), "connected".into()];
        assert_eq!(enum_index(&Value::UInt(2)), Some(2));
        assert_eq!(enum_index(&Value::Int(2)), Some(2));
        assert_eq!(enum_index(&Value::Int(-1)), None);
        assert_eq!(enum_index(&Value::Float(2.0)), None);
        assert_eq!(enum_name(Some(&names), 2), Some("connected"));
        // past the list, or a node with no enum: the number stays alone
        assert_eq!(enum_name(Some(&names), 9), None);
        assert_eq!(enum_name(None, 2), None);
    }

    #[test]
    fn approval_bar_never_drops_after_planning() {
        let op = PlanOp {
            op: OpKind::Set,
            node: "wy/s/downstream/m/p".into(),
            key: "wy/s/downstream/m/p/~set".into(),
            action: None,
            payload: Value::Float(1.0),
            proposal: None,
            level: Perm::Write,
            needs_approval: false, // planned under mode `config`
            reason: None,
            result: None,
            seconds: None,
            check: Check::Now,
            warn: None,
            model_warn: None,
            after: Vec::new(),
        };
        // the hash covers what is sent, at which level and after what, not the model's words
        // or the run
        let h = plan_hash(std::slice::from_ref(&op));
        // the same vector as dart/wyrm_client/test/plan_hash_test.dart
        assert_eq!(
            h,
            "08900496afc130ee83048251cb224b679cbfd06491270fa67d386c7dcc6cd60d"
        );
        let reworded = PlanOp {
            reason: Some("because".into()),
            warn: Some("at the limit".into()),
            model_warn: Some("p is read by another loop".into()),
            check: Check::AtRun,
            needs_approval: true,
            result: Some(StepResult {
                status: StepStatus::Ok,
                message: "set ok".into(),
                time: 5,
            }),
            ..op.clone()
        };
        assert_eq!(plan_hash(std::slice::from_ref(&reworded)), h);
        for other in [
            PlanOp {
                payload: Value::Float(2.0),
                ..op.clone()
            },
            PlanOp {
                node: "wy/s/downstream/m/q".into(),
                ..op.clone()
            },
            PlanOp {
                level: Perm::Config,
                ..op.clone()
            },
            PlanOp {
                after: vec![1],
                ..op.clone()
            },
        ] {
            assert_ne!(plan_hash(std::slice::from_ref(&other)), h);
        }
        assert_ne!(plan_hash(&[op.clone(), op.clone()]), h);
        // a step left out takes the steps that need it with it, along the whole chain
        let chain = |after: &[usize]| PlanOp {
            after: after.to_vec(),
            ..op.clone()
        };
        let plan = [
            chain(&[]),
            chain(&[1]),
            chain(&[]),
            chain(&[2, 3]),
            chain(&[3]),
        ];
        assert_eq!(
            skipped(&plan, &[1]),
            BTreeMap::from([(1, 1), (2, 1), (4, 2)])
        );
        assert_eq!(
            skipped(&plan, &[3]),
            BTreeMap::from([(3, 3), (4, 3), (5, 3)])
        );
        assert!(skipped(&plan, &[]).is_empty());
        // a step that only reads never needs a human
        let proof = PlanOp {
            op: OpKind::Expect,
            needs_approval: true,
            ..op.clone()
        };
        assert!(!proof.requires_approval(&policy(&[], ApprovalMode::Write)));
        assert!(!op.requires_approval(&policy(&[], ApprovalMode::Config)));
        // the policy became stricter while the task was planning
        assert!(op.requires_approval(&policy(&[], ApprovalMode::Write)));
        // a recorded requirement stays even if the policy relaxes
        let strict = PlanOp {
            needs_approval: true,
            ..op
        };
        assert!(strict.requires_approval(&policy(&[], ApprovalMode::Never)));
    }

    fn policy(allowed: &[&str], mode: ApprovalMode) -> Policy {
        Policy {
            site: "s".into(),
            own: "wy/s/downstream/agent".into(),
            allowed: allowed.iter().map(|s| (*s).to_owned()).collect(),
            mode,
        }
    }

    #[test]
    fn prefixes_on_segment_boundaries() {
        let p = policy(&["wy/s/downstream/mock"], ApprovalMode::Write);
        assert!(p.may_touch("wy/s/downstream/mock").is_ok());
        assert!(p.may_touch("wy/s/downstream/mock/p0").is_ok());
        assert!(p.may_touch("wy/s/downstream/mockery/p0").is_err());
        assert!(p.may_touch("wy/s/downstream/agent/tasks").is_err());
        assert!(policy(&[], ApprovalMode::Write)
            .may_touch("wy/s/downstream/mock/p0")
            .is_err());
        let own = policy(&["wy/s/downstream"], ApprovalMode::Write);
        assert!(own.may_touch("wy/s/downstream/agent/x").is_err());
    }

    #[test]
    fn keys_and_modes() {
        assert_eq!(
            node_key("s", "downstream/mock/p0").unwrap(),
            "wy/s/downstream/mock/p0"
        );
        assert_eq!(
            node_key("s", "wy/s/downstream/m").unwrap(),
            "wy/s/downstream/m"
        );
        assert!(node_key("s", "wy/t/downstream/m").is_err());
        assert!(node_key("s", "downstream/*/p0").is_err());
        assert!(node_key("s", "downstream/m/~set").is_err());
        assert!(ApprovalMode::Write.needs_approval(Perm::Write));
        assert!(!ApprovalMode::Config.needs_approval(Perm::Write));
        assert!(ApprovalMode::Config.needs_approval(Perm::Config));
        assert!(ApprovalMode::Never.needs_approval(Perm::Config));
        assert!(!ApprovalMode::Never.needs_approval(Perm::Write));
    }
}
