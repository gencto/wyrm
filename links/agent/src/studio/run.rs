//! A call of the model on its way to Studio and back, and the two actions of a task that
//! carry it: `studio_args` and `studio_result`.

use super::calls::Input;
use super::contract::{self, StudioOp};
use super::decode::{self, Answer};
use super::error::{CallError, ToolError};
use super::tools::{self, StudioTool};
use super::{Calls, DraftSaid, StudioAsk};
use crate::{caller_sub, progress, truncate, Agent, Shared, Task, TaskState, KEEPALIVE};
use serde_json::{json, Value as Json};
use std::collections::BTreeMap;
use std::time::Duration;
use wyrm_core::meta::ActionResult;
use wyrm_core::{ActionMeta, Perm, Status, Value};
use wyrm_link_sdk::{Args, Caller, LinkError, ReplySink, Result};

/// `studio_args {id, instance}`: the text of a draft call.
#[derive(Args)]
struct StudioArgs {
    id: u32,
    instance: String,
}

/// `studio_result {id, instance, result | error}`.
#[derive(Args)]
struct StudioResult {
    id: u32,
    instance: String,
    result: Option<Value>,
    error: Option<BTreeMap<String, Value>>,
}

/// The two actions of a task's node.
pub(crate) fn actions() -> [(String, ActionMeta); 2] {
    [
        (
            "studio_args".to_owned(),
            StudioArgs::action()
                .result(ActionResult::Stream)
                .stream(true)
                .level(Perm::Write),
        ),
        (
            "studio_result".to_owned(),
            StudioResult::action().level(Perm::Write),
        ),
    ]
}

/// The part of the first message about Studio: what is on screen, what became of a draft.
pub(crate) fn first_message(studio: Option<&StudioAsk>, draft: Option<&DraftSaid>) -> String {
    let mut m = String::new();
    if let Some(s) = studio {
        m.push_str(&match s.screen.is_empty() {
            true => "\n\nThe person asks from WYRM Studio.".to_owned(),
            false => format!(
                "\n\nThe person asks from WYRM Studio and has this on screen: {}",
                json!(s.screen)
            ),
        });
    }
    if let Some(d) = draft {
        let done = match d.accepted {
            true => "accepted",
            false => "declined",
        };
        m.push_str(&format!("\n\nThe person {done} your draft {}", json!(d.id)));
        if let Some(said) = &d.said {
            m.push_str(&format!(" and said: {}", json!(said)));
        }
    }
    m
}

/// Run one of Studio's tools for the model.
pub(crate) async fn tool(
    sh: &Shared,
    id: &str,
    studio: &StudioAsk,
    tool: StudioTool,
    input: &Json,
    sink: &mut Option<ReplySink>,
) -> std::result::Result<Json, ToolError> {
    let Some(op) = tool.op() else {
        return tools::ui_catalog(input, studio);
    };
    let from = match op {
        StudioOp::Draft => return draft(sh, id, input, sink).await,
        StudioOp::Projects => decode::projects_input(input).map(|()| 0),
        StudioOp::Read => decode::read_input(input),
        StudioOp::Open => decode::open_input(input).map(|()| 0),
    }?;
    let args = wyrm_mcp_core::json::json_to_value(input)?;
    match call(sh, id, op, Input::Args(args, from), sink).await? {
        Answer::Projects(list) => Ok(list),
        Answer::Read(text) => Ok(Json::String(text)),
        Answer::Draft { told, .. } => Ok(told),
        Answer::Open => Ok(json!({"ok": true})),
        Answer::Not(code, why) => Err(not(code, &why)),
    }
}

fn not(code: contract::StudioError, why: &str) -> ToolError {
    let why = truncate(why, 1000);
    ToolError::Studio { code, why }
}

/// The task's calls under its lock, while it plans: a planner that a cancel is ending opens no
/// call any more.
async fn with_calls<R>(
    sh: &Shared,
    id: &str,
    f: impl FnOnce(&mut Calls) -> std::result::Result<R, ToolError>,
) -> std::result::Result<R, ToolError> {
    sh.with_task(id, |t| match t.state {
        TaskState::Planning => t.studio.as_mut().map(f),
        _ => None,
    })
    .await
    .flatten()
    .unwrap_or_else(|| Err(ToolError::Ended))
}

/// `draft`: read by the contract, then checked and kept by Studio.
async fn draft(
    sh: &Shared,
    id: &str,
    input: &Json,
    sink: &mut Option<ReplySink>,
) -> std::result::Result<Json, ToolError> {
    with_calls(sh, id, Calls::count_draft).await?;
    let (told, taken, error) = match decode::draft(input) {
        Err(told) => (told, None, None),
        Ok(d) => match call(sh, id, StudioOp::Draft, Input::Draft(d.body), sink).await {
            Ok(Answer::Draft { id: taken, told }) => (told, taken.map(|i| (i, d.title)), None),
            Ok(Answer::Not(code, why)) => {
                let e = not(code, &why);
                (json!({"ok": false, "error": e.to_string()}), None, Some(e))
            }
            // `decode::result` answers a draft with a draft
            Ok(_) => return Err(ToolError::OtherAnswer),
            Err(e) => (json!({"ok": false, "error": e.to_string()}), None, Some(e)),
        },
    };
    let answer = told.clone();
    sh.with_task(id, |t| {
        if let Some((draft, title)) = &taken {
            t.push_log(format!("draft {draft} is in Studio: {title}"));
        }
        if let Some(c) = t.studio.as_mut() {
            c.told_of_draft(told, taken);
        }
    })
    .await;
    match error {
        Some(e) => Err(e),
        None => Ok(answer),
    }
}

/// One call: into the task's record, then the wait for Studio. The ask's stream is kept alive
/// meanwhile, as while the model thinks.
async fn call(
    sh: &Shared,
    id: &str,
    op: StudioOp,
    input: Input,
    sink: &mut Option<ReplySink>,
) -> std::result::Result<Answer, ToolError> {
    let (n, mut rx) = with_calls(sh, id, |c| c.open(op, input)).await?;
    let over = tokio::time::sleep(Duration::from_secs(contract::WAIT_S));
    tokio::pin!(over);
    let mut tick = tokio::time::interval(KEEPALIVE);
    tick.tick().await;
    loop {
        tokio::select! {
            biased;
            r = &mut rx => return r.map_err(|_closed| ToolError::Ended),
            () = &mut over => break,
            _ = tick.tick() => progress(sink, id, "wait", "").await,
        }
    }
    // Closed under the lock that answers are taken under: Studio is never told that an answer
    // counts which the model does not get.
    let late = with_calls(
        sh,
        id,
        |c| Ok(c.waiting() == Some(n) && c.close().is_some()),
    )
    .await?;
    if !late {
        if let Ok(answer) = rx.try_recv() {
            return Ok(answer);
        }
    }
    Err(ToolError::Closed)
}

/// The answer to every tool call of a turn whose last one, a `draft`, was cut off.
pub(crate) const CUT: &str = "nothing of this turn was run: your answer reached its longest \
length in the middle of `draft`, so the draft is not whole. Send less at a time: the pages of a \
project one by one, each in a draft of its own";

/// The asker of the task in person: not a `config` caller in their place, as for `cancel`. The
/// calls are about what is on the asker's own computer.
fn is_asker(t: &Task, who: &Caller) -> bool {
    who.claims.is_some() && caller_sub(who) == t.owner
}

/// The calls of the task, for its asker.
fn calls_of<'a>(t: &'a mut Task, who: &Caller) -> Result<&'a mut Calls> {
    if !is_asker(t, who) {
        return Err(LinkError::new(
            Status::PermissionDenied,
            "only the asker's Studio may do this",
        ));
    }
    t.studio
        .as_mut()
        .ok_or_else(|| LinkError::invalid_parameter("this task was not asked from Studio"))
}

/// The parts of a text for `studio_args`, each at most [`contract::ARGS_PART`] bytes and
/// ending at a character.
fn parts(mut s: &str) -> impl Iterator<Item = &str> {
    std::iter::from_fn(move || {
        let mut end = s.len().min(contract::ARGS_PART);
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        let (part, rest) = s.split_at(end);
        s = rest;
        (!part.is_empty()).then_some(part)
    })
}

impl Agent {
    /// `studio_args {id, instance}`: the JSON of a draft as texts, to be put together.
    pub(crate) fn studio_args(
        &self,
        id: &str,
        args: Value,
        who: &Caller,
        out: ReplySink,
    ) -> Result<()> {
        let body = {
            let mut st = self.shared.lock();
            let t = st.tasks.get_mut(id).ok_or_else(|| no_task(id))?;
            let calls = calls_of(t, who)?;
            let a = StudioArgs::decode(args)?;
            calls.body(a.id, &a.instance)?
        };
        // a slow reader must not hold the link's own loop
        tokio::spawn(async move {
            for p in parts(&body) {
                if out.reply(p).await.is_err() {
                    return;
                }
            }
            if let Err(e) = out.done(None).await {
                tracing::debug!(error = %e, "studio_args: the reader is gone");
            }
        });
        Ok(())
    }

    /// `studio_result {id, instance, result | error}`: Studio's answer to the call that waits.
    pub(crate) async fn studio_result(&self, id: &str, args: Value, who: &Caller) -> Result<Value> {
        self.shared
            .with_task(id, |t| -> Result<()> {
                let calls = calls_of(t, who)?;
                let bytes = wyrm_core::codec::value_to_vec(&args).len();
                if bytes > contract::MAX_RESULT {
                    return Err(CallError::TooBig(bytes).into());
                }
                let a = StudioResult::decode(args)?;
                Ok(calls.answer(a.id, &a.instance, a.result, a.error)?)
            })
            .await
            .ok_or_else(|| no_task(id))??;
        Ok(crate::map_value(vec![("ok", Value::Bool(true))]))
    }
}

fn no_task(id: &str) -> LinkError {
    LinkError::not_found(format!("task {id}"))
}

/// A tool's text for the model. What Studio returns is bounded where it comes in and is never
/// cut: a list or a document that ends in the middle would be taken for the whole.
pub(crate) fn tool_text(r: std::result::Result<Json, ToolError>) -> (String, bool) {
    match r {
        Ok(Json::String(s)) if s.len() > contract::MAX_PART_RESULT => {
            ("the part is longer than an answer may be".to_owned(), true)
        }
        Ok(Json::String(s)) => (s, false),
        Ok(j) => (j.to_string(), false),
        Err(e) => (e.to_string(), true),
    }
}
