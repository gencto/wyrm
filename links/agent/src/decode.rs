//! The one typed boundary of the agent (docs/rust-rules.md rule 7): the task records it
//! keeps, the tool calls of the model and the answers of the Messages API. Each shape is a
//! struct read field by field: a value of the wrong type is refused with the field's name,
//! never read as a default. Names a reader does not take are left (a record or an answer
//! may carry more than this build knows).

use crate::error::FlowError;
use crate::flow::{Base, FlowProposal, Proposal, ProposalKind, Target};
use crate::store::Extras;
use crate::tools::Suggestion;
use crate::tools::{Check, Finding, OpKind, PlanOp, Refused, Row, StepResult, StepStatus};
use crate::{Choice, Question, Said};
use serde::Deserialize;
use serde_json::Value as Json;
use std::collections::BTreeMap;
use wyrm_core::args::{by_name, Fault};
use wyrm_core::decode::{list, DecodeError, Record};
use wyrm_core::{Perm, Value};

// ---- task records (`store::decode_plan`) ----

/// A task's plan record: the steps and what came with them. A record written before
/// ADR 0049 is the list of steps alone.
pub(crate) fn plan(v: Value) -> Result<(Vec<PlanOp>, Extras), DecodeError> {
    if let Value::Array(_) = v {
        let steps = list("steps", v, |path, v| plan_op(Record::at(path, v)?))?;
        return Ok((steps, Extras::default()));
    }
    let mut r = Record::at("plan", v)?;
    if !r.has("steps") {
        return Err(DecodeError::new(r.path_of("steps"), Fault::Missing));
    }
    let steps = r.records("steps", plan_op)?;
    let refused = r.entries::<u32>("findings_refused")?;
    let extras = Extras {
        questions: r.records("questions", question)?,
        parent: r.opt("parent")?,
        context: r.items("context")?,
        suggestions: r.records("suggestions", suggestion)?,
        replaced_by: r.opt("replaced_by")?,
        review: r.opt("review")?,
        findings: r
            .records("findings", finding)?
            .into_iter()
            .flatten()
            .collect(),
        // a reason this build does not know is left out
        findings_refused: refused
            .into_iter()
            .filter_map(|(k, n)| Some((Refused::from_name(&k)?, n)))
            .collect(),
    };
    Ok((steps, extras))
}

fn plan_op(mut r: Record) -> Result<PlanOp, DecodeError> {
    let level = r.req::<u8>("level")?;
    let level = Perm::try_from(level)
        .map_err(|_bad| DecodeError::new(r.path_of("level"), Fault::Type("a level code")))?;
    let check = r.opt::<String>("check")?;
    Ok(PlanOp {
        op: r.req_with("op", by_name::<OpKind>)?,
        node: r.req("node")?,
        key: r.req("key")?,
        action: r.opt("action")?,
        payload: r.any("payload").unwrap_or(Value::Null),
        proposal: r.opt_record("proposal", proposal)?,
        level,
        needs_approval: r.or("approval", false)?,
        reason: r.opt("reason")?,
        result: r.opt_record("result", step_result)?,
        seconds: r.opt("seconds")?,
        check: Check::from_name(check.as_deref().unwrap_or_default()),
        warn: r.opt("warn")?,
        model_warn: r.opt("model_warn")?,
        after: r.items("after")?,
    })
}

/// What a deploy step proposes, as the task keeps it ([`Proposal::to_value`]).
fn proposal(mut r: Record) -> Result<Proposal, DecodeError> {
    match r.req_with("kind", by_name::<ProposalKind>)? {
        ProposalKind::Flow => Ok(Proposal::Flow(FlowProposal {
            id: r.req("id")?,
            base: r.opt_record("base", |mut b| {
                Ok(Base {
                    version: b.req("version")?,
                    sha256: b.req("sha256")?,
                })
            })?,
            restores: r.opt("restores")?,
            blocks: r.req("blocks")?,
            targets: r.records("targets", target)?,
            sources: r.items("sources")?,
        })),
    }
}

/// One command target: `{key, level}`, the level by name.
fn target(mut r: Record) -> Result<Target, DecodeError> {
    Ok(Target {
        key: r.req("key")?,
        level: r.req_with("level", by_name::<Perm>)?,
    })
}

// ---- answers of the flow engine ----

/// What `validate` answers for a definition that compiles.
pub(crate) struct Reach {
    pub blocks: u64,
    pub targets: Vec<Target>,
    /// Every key expression it reads.
    pub sources: Vec<String>,
}

/// The answer of `dataflows/~act/validate` (spec 06 0.2.52).
pub(crate) fn validated(v: Value) -> Result<Reach, FlowError> {
    let mut r = Record::at("validate", v)?;
    if !r.or("ok", false)? {
        let why = r.or("error", String::new())?;
        return Err(FlowError::NotValid(why));
    }
    // an engine older than the fields: what it commands is not known, so it is not proposed
    if !(r.has("blocks") && r.has("targets") && r.has("sources")) {
        return Err(FlowError::EngineOld);
    }
    Ok(Reach {
        blocks: r.req("blocks")?,
        targets: r.records("targets", target)?,
        sources: r.items("sources")?,
    })
}

/// The tokens for the command targets of step `n` (`approve {proofs: {"<n>": {<target>: …}}}`).
pub(crate) fn proofs_of_step(n: &str, v: Value) -> Result<BTreeMap<String, Value>, DecodeError> {
    match v {
        Value::Map(m) => Ok(m),
        _ => Err(DecodeError::new(
            format!("proofs[{n}]"),
            wyrm_core::args::Fault::Type("a map of tokens by command target"),
        )),
    }
}

/// `def` as the version after the deployed one (`current`: its version and `layout`). A
/// definition without a `layout` keeps the places its blocks have now: a model rarely sends
/// them, and the person would find the flow they know drawn anew.
pub(crate) fn next_version(
    def: Value,
    current: Option<(u64, Option<&BTreeMap<String, Value>>)>,
) -> Value {
    let Value::Map(mut m) = def else { return def };
    let version = current.map_or(1, |(v, _)| v.saturating_add(1));
    m.insert("version".to_owned(), Value::UInt(version));
    if let Some((_, Some(places))) = current {
        m.entry("layout".to_owned())
            .or_insert_with(|| Value::Map(places.clone()));
    }
    Value::Map(m)
}

/// The head of a flow definition as the agent reads it.
pub(crate) struct DefHead {
    pub id: String,
    pub version: Option<u64>,
    pub layout: Option<BTreeMap<String, Value>>,
}

pub(crate) fn def_head(def: &Value) -> Result<DefHead, DecodeError> {
    let mut r = Record::at("def", def.clone())?;
    Ok(DefHead {
        id: r.req("id")?,
        version: r.opt("version")?,
        // the compiler does not look at it: one of another type is none
        layout: match r.any("layout") {
            Some(Value::Map(m)) => Some(m),
            _ => None,
        },
    })
}

/// The definitions `dataflows/<id>/~act/history` answers, oldest first.
pub(crate) fn history(v: Value) -> Result<Vec<Value>, DecodeError> {
    list("history", v, |_path, v| Ok(v))
}

/// One block of the catalog: what it is found by, and its entry as the engine gives it.
pub(crate) struct CatalogRow {
    pub ty: String,
    pub category: String,
    pub description: String,
    pub entry: Value,
}

/// The answer of `dataflows/~act/node_types`.
pub(crate) fn catalog(v: Value) -> Result<Vec<CatalogRow>, DecodeError> {
    list("node_types", v, |path, entry| {
        let mut r = Record::at(path, entry.clone())?;
        Ok(CatalogRow {
            ty: r.req("type")?,
            category: r.or("category", String::new())?,
            description: r.or("description", String::new())?,
            entry,
        })
    })
}

fn step_result(mut r: Record) -> Result<StepResult, DecodeError> {
    Ok(StepResult {
        status: r.req_with("status", by_name::<StepStatus>)?,
        message: r.or("message", String::new())?,
        // 0: a record older than this field
        time: r.or("time", 0)?,
    })
}

/// An answer as the task keeps it. An item that is no text is left out; an answer of another
/// shape, which nothing writes, is no answer.
fn answer(v: Value) -> Said {
    match v {
        Value::Str(w) => Said::Words(w),
        Value::Array(ids) => Said::Options(
            ids.into_iter()
                .filter_map(|i| match i {
                    Value::Str(i) => Some(i),
                    _ => None,
                })
                .collect(),
        ),
        _ => Said::Options(Vec::new()),
    }
}

/// A question as the task keeps it ([`Question::to_value`]).
pub(crate) fn question(mut r: Record) -> Result<Question, DecodeError> {
    Ok(Question {
        id: r.or("id", String::new())?,
        text: r.or("text", String::new())?,
        options: r.records("options", |mut o| {
            Ok(Choice {
                id: o.or("id", String::new())?,
                label: o.or("label", String::new())?,
                detail: o.or("detail", String::new())?,
            })
        })?,
        multiple: r.or("multiple", false)?,
        free_text: r.or("free_text", false)?,
        answer: r.any("answer").map(answer),
    })
}

/// A suggestion as the task keeps it ([`Suggestion::to_value`]).
pub(crate) fn suggestion(mut r: Record) -> Result<Suggestion, DecodeError> {
    Ok(Suggestion {
        id: r.or("id", String::new())?,
        label: r.or("label", String::new())?,
        detail: r.or("detail", String::new())?,
        changes: r.or("changes", 0)?,
        step: r.opt("step")?,
        rows: r.records("rows", |mut w| {
            Ok(Row {
                key: w.or("key", String::new())?,
                label: w.or("label", String::new())?,
                detail: w.or("detail", String::new())?,
            })
        })?,
    })
}

/// A finding as the task keeps it ([`Finding::to_value`]); `None` for one without a node.
pub(crate) fn finding(mut r: Record) -> Result<Option<Finding>, DecodeError> {
    let key: String = r.or("key", String::new())?;
    if key.is_empty() {
        return Ok(None);
    }
    Ok(Some(Finding {
        key,
        label: r.or("label", String::new())?,
        detail: r.or("detail", String::new())?,
    }))
}

/// The test of an `expect` step (its payload, see `tools::expect_test`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ExpectTest {
    /// Any value passes.
    Any,
    Equals(Value),
    /// Two different values are seen.
    Changes,
    Range {
        min: Option<f64>,
        max: Option<f64>,
    },
}

impl ExpectTest {
    /// The test of a step's payload; a payload that is no map is no test.
    pub(crate) fn of(payload: &Value) -> Result<Self, DecodeError> {
        if !matches!(payload, Value::Map(_)) {
            return Ok(Self::Any);
        }
        let mut r = Record::at("test", payload.clone())?;
        if let Some(want) = r.any("equals") {
            return Ok(Self::Equals(want));
        }
        if r.present("changes").is_some() {
            return Ok(Self::Changes);
        }
        let (min, max) = (r.opt("min")?, r.opt("max")?);
        if min.is_none() && max.is_none() {
            return Ok(Self::Any);
        }
        Ok(Self::Range { min, max })
    }
}

// ---- tool calls of the model ----

/// The input of a tool call as a record. Binary values come as `{"$bytes": "<base64>"}`.
fn input(j: &Json) -> Result<Record, DecodeError> {
    match wyrm_mcp_core::json::json_to_value(j) {
        Ok(v) => Record::new(v),
        // the one way a JSON value is no value: a `$bytes` that is no base64 text
        Err(_bad_bytes) => Err(DecodeError::new(
            "",
            Fault::Type("binary values as {\"$bytes\": \"<base64>\"}"),
        )),
    }
}

/// `ask_user {question, options?, multiple?, free_text?}`; the texts as given.
pub(crate) struct AskUser {
    pub question: String,
    pub options: Vec<Choice>,
    pub multiple: bool,
    pub free_text: bool,
}

pub(crate) fn ask_user(j: &Json) -> Result<AskUser, DecodeError> {
    let mut r = input(j)?;
    Ok(AskUser {
        question: r.or("question", String::new())?,
        options: r.records("options", |mut o| {
            Ok(Choice {
                id: o.or("id", String::new())?,
                label: o.or("label", String::new())?,
                detail: o.or("detail", String::new())?,
            })
        })?,
        multiple: r.or("multiple", false)?,
        free_text: r.or("free_text", false)?,
    })
}

/// One row of `suggest`: `{path, label, detail?}`.
pub(crate) struct RowIn {
    pub path: String,
    pub label: String,
    pub detail: String,
}

/// `suggest {label, detail?, changes?, step?, rows?}`.
pub(crate) struct Suggest {
    pub label: String,
    pub detail: String,
    pub changes: Option<u32>,
    pub step: Option<usize>,
    /// `None`: no rows given.
    pub rows: Option<Vec<RowIn>>,
}

pub(crate) fn suggest(j: &Json) -> Result<Suggest, DecodeError> {
    let mut r = input(j)?;
    Ok(Suggest {
        label: r.or("label", String::new())?,
        detail: r.or("detail", String::new())?,
        changes: r.opt("changes")?,
        step: r.opt("step")?,
        rows: r.opt_list("rows", |path, v| {
            let mut w = Record::at(path, v)?;
            Ok(RowIn {
                path: w.req("path")?,
                label: w.or("label", String::new())?,
                detail: w.or("detail", String::new())?,
            })
        })?,
    })
}

/// `found {path, label, detail?}`.
pub(crate) fn found(j: &Json) -> Result<RowIn, DecodeError> {
    let mut r = input(j)?;
    Ok(RowIn {
        path: r.req("path")?,
        label: r.or("label", String::new())?,
        detail: r.or("detail", String::new())?,
    })
}

/// `propose {op, path?, value?, action?, args?, def?, version?, base?, equals?, min?, max?, changes?, timeout_s?,
/// seconds?, after?, reason?, warn?}`: what each op needs is checked by the caller.
pub(crate) struct Propose {
    pub op: String,
    pub path: Option<String>,
    /// `None`: absent; a `null` that is there is a value.
    pub value: Option<Value>,
    pub action: Option<String>,
    pub args: BTreeMap<String, Value>,
    pub def: Option<Value>,
    pub version: Option<u64>,
    pub base: Option<u64>,
    pub equals: Option<Value>,
    pub changes: bool,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub timeout_s: Option<f64>,
    pub seconds: Option<f64>,
    /// `None`: not named, the link finds what the step needs.
    pub after: Option<Vec<usize>>,
    pub reason: Option<String>,
    pub warn: Option<String>,
}

pub(crate) fn propose(j: &Json) -> Result<Propose, DecodeError> {
    let mut r = input(j)?;
    Ok(Propose {
        op: r.req("op")?,
        path: r.opt("path")?,
        value: r.present("value"),
        action: r.opt("action")?,
        args: r.or("args", BTreeMap::new())?,
        def: r.any("def"),
        version: r.opt("version")?,
        base: r.opt("base")?,
        equals: r.any("equals"),
        changes: r.or("changes", false)?,
        min: r.opt("min")?,
        max: r.opt("max")?,
        timeout_s: r.opt("timeout_s")?,
        seconds: r.opt("seconds")?,
        after: r.opt_list("after", |path, v| wyrm_core::decode::item(&path, v))?,
        reason: r.opt("reason")?,
        warn: r.opt("warn")?,
    })
}

/// The input of a read tool: what each of them may take.
#[derive(Default)]
pub(crate) struct ReadIn {
    pub path: Option<String>,
    pub from: Option<usize>,
    pub limit: Option<usize>,
    pub matching: Option<String>,
    pub depth: Option<usize>,
    pub expand: bool,
    pub paths: Option<Vec<String>>,
    pub filter: Option<String>,
    pub id: Option<String>,
    pub def: Option<Value>,
    pub section: Option<String>,
    pub types: Option<Vec<String>>,
}

pub(crate) fn read_in(j: &Json) -> Result<ReadIn, DecodeError> {
    let mut r = input(j)?;
    Ok(ReadIn {
        path: r.opt("path")?,
        limit: r.opt("limit")?,
        matching: r.opt("match")?,
        depth: r.opt("depth")?,
        expand: r.or("expand", false)?,
        paths: r.opt_list("paths", |path, v| wyrm_core::decode::item(&path, v))?,
        filter: r.opt("filter")?,
        id: r.opt("id")?,
        def: r.any("def"),
        section: r.opt("section")?,
        from: r.opt("from")?,
        types: r.opt_list("types", |path, v| wyrm_core::decode::item(&path, v))?,
    })
}

// ---- answers of the Messages API ----

/// One answer of `POST /v1/messages`: the content as it came (it goes back verbatim into
/// the conversation), why the model stopped and what was billed.
#[derive(Debug, Deserialize)]
pub(crate) struct Reply {
    #[serde(default)]
    pub content: Vec<Json>,
    #[serde(default)]
    pub stop_reason: Option<String>,
    #[serde(default)]
    pub usage: Usage,
}

/// The tokens of one answer; a count the API leaves out is 0.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct Usage {
    #[serde(default)]
    pub input_tokens: u64,
    #[serde(default)]
    pub output_tokens: u64,
    #[serde(default)]
    pub cache_creation_input_tokens: Option<u64>,
    #[serde(default)]
    pub cache_read_input_tokens: Option<u64>,
}

impl Usage {
    /// Input + output + cache reads/writes.
    pub(crate) fn total(&self) -> u64 {
        self.input_tokens
            .saturating_add(self.output_tokens)
            .saturating_add(self.cache_creation_input_tokens.unwrap_or(0))
            .saturating_add(self.cache_read_input_tokens.unwrap_or(0))
    }
}

/// One block of the content.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Block {
    Text {
        #[serde(default)]
        text: String,
    },
    ToolUse {
        #[serde(default)]
        id: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        input: Json,
    },
    /// A block this build does not read (thinking, a server tool's result).
    #[serde(other)]
    Other,
}

wyrm_core::name_enum! {
    /// Why the model stopped (`stop_reason`).
    pub(crate) enum StopReason as "stop reason" {
        ToolUse => "tool_use",
        EndTurn => "end_turn",
        StopSequence => "stop_sequence",
        Refusal => "refusal",
        MaxTokens => "max_tokens",
    }
}

/// An answer of the API that does not read.
#[derive(Debug)]
pub(crate) enum ReplyError {
    /// The answer as a whole.
    Shape(serde_json::Error),
    /// One block of its content.
    Block(serde_json::Error),
}

impl std::fmt::Display for ReplyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Shape(e) => write!(f, "LLM: an answer of another shape: {e}"),
            Self::Block(e) => write!(f, "LLM: a content block: {e}"),
        }
    }
}

impl From<ReplyError> for String {
    fn from(e: ReplyError) -> Self {
        e.to_string()
    }
}

/// A `stop_reason` this build does not know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UnknownStop(pub String);

impl Reply {
    pub(crate) fn of(resp: &Json) -> Result<Self, ReplyError> {
        Self::deserialize(resp).map_err(ReplyError::Shape)
    }

    /// The blocks of the content; a block that does not read is refused.
    pub(crate) fn blocks(&self) -> Result<Vec<Block>, ReplyError> {
        self.content
            .iter()
            .map(|b| Block::deserialize(b).map_err(ReplyError::Block))
            .collect()
    }

    /// The last call was cut off: its input may be no object, which the API does not take back.
    pub(crate) fn close_cut(&mut self) {
        let last = self.content.last_mut().and_then(Json::as_object_mut);
        if let Some(b) = last.filter(|b| !b.get("input").is_some_and(Json::is_object)) {
            b.insert("input".to_owned(), Json::Object(serde_json::Map::new()));
        }
    }

    /// Why the model stopped.
    pub(crate) fn stop(&self) -> Result<StopReason, UnknownStop> {
        let name = self.stop_reason.as_deref().unwrap_or_default();
        StopReason::from_name(name).ok_or_else(|| UnknownStop(name.to_owned()))
    }
}

/// The body of a refusal of the API: `{error: {type, message}}`.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct ApiError {
    #[serde(default)]
    pub error: ApiErrorBody,
}

#[derive(Debug, Default, Deserialize)]
pub(crate) struct ApiErrorBody {
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
}

impl ApiError {
    /// `<type> <message>` of the body; a body of another shape says `error`.
    pub(crate) fn of(body: &Json) -> String {
        let e = Self::deserialize(body).unwrap_or_default().error;
        format!(
            "{} {}",
            e.kind.as_deref().unwrap_or("error"),
            e.message.as_deref().unwrap_or_default()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_tool_field_of_the_wrong_type_is_refused_by_name() {
        let e = suggest(&json!({"label": "x", "changes": "two"}))
            .err()
            .unwrap();
        assert_eq!(e.to_string(), "changes: expected a number");
        let e = suggest(&json!({"label": "x", "rows": [{"label": "a"}]}))
            .err()
            .unwrap();
        assert_eq!(e.to_string(), "rows[0].path: required");
        let e = read_in(&json!({"path": "a", "from": "1"})).err().unwrap();
        assert_eq!(e.to_string(), "from: expected a number");
    }

    #[test]
    fn a_reply_reads_its_blocks_and_skips_unknown_ones() {
        let r = Reply::of(&json!({
            "content": [
                {"type": "text", "text": "hi"},
                {"type": "thinking", "thinking": "…"},
                {"type": "tool_use", "id": "t1", "name": "spec", "input": {}}
            ],
            "stop_reason": "tool_use",
            "usage": {"input_tokens": 10, "output_tokens": 5, "cache_read_input_tokens": 2}
        }))
        .unwrap();
        assert_eq!(r.usage.total(), 17);
        assert_eq!(r.stop(), Ok(StopReason::ToolUse));
        let b = r.blocks().unwrap();
        assert!(matches!(&b[0], Block::Text { text } if text == "hi"));
        assert!(matches!(&b[1], Block::Other));
        assert!(matches!(&b[2], Block::ToolUse { name, .. } if name == "spec"));
        assert!(Reply::of(&json!({"usage": {"input_tokens": "x"}})).is_err());
    }

    #[test]
    fn an_expect_test_from_its_payload() {
        let m = |items: Vec<(&str, Value)>| {
            Value::Map(items.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
        };
        assert_eq!(ExpectTest::of(&Value::Null), Ok(ExpectTest::Any));
        assert_eq!(
            ExpectTest::of(&m(vec![("min", Value::Float(1.0))])),
            Ok(ExpectTest::Range {
                min: Some(1.0),
                max: None
            })
        );
        assert!(ExpectTest::of(&m(vec![("max", Value::from("x"))])).is_err());
    }
}
