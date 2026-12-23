//! The calls of one task to the Studio that asked: one open at a time, answered once and only
//! by that Studio. In memory only: a restart ends the planning that made them.

use super::contract::{self, StudioOp};
use super::decode::{self, Answer};
use super::error::{CallError, ToolError};
use super::StudioAsk;
use serde_json::{json, Value as Json};
use std::collections::BTreeMap;
use std::sync::Arc;
use tokio::sync::oneshot;
use wyrm_core::Value;

/// Calls in one task: all of them stay in its record.
const MAX_CALLS: usize = 100;

struct Call {
    id: u32,
    op: StudioOp,
    /// The input; for a draft how long its text is.
    args: Result<Value, usize>,
    done: bool,
}

/// The call that waits.
pub(crate) struct Open {
    id: u32,
    op: StudioOp,
    /// The first byte a `read` asked for.
    from: usize,
    /// The text of a draft.
    body: Option<Arc<str>>,
    tx: oneshot::Sender<Answer>,
}

/// What a call sends to Studio.
pub(super) enum Input {
    /// The tool's input, for the record; `from` of a `read`.
    Args(Value, usize),
    /// The JSON of a draft.
    Draft(String),
}

pub(crate) struct Calls {
    /// The Studio that asked.
    pub(crate) studio: StudioAsk,
    calls: Vec<Call>,
    open: Option<Open>,
    drafts: usize,
    /// What the model was told of its latest draft.
    last: Option<Json>,
    /// The drafts Studio took: id and title.
    taken: Vec<(String, String)>,
}

impl Calls {
    pub(crate) fn new(studio: StudioAsk) -> Self {
        Self {
            studio,
            calls: Vec::new(),
            open: None,
            drafts: 0,
            last: None,
            taken: Vec::new(),
        }
    }

    /// The number of the call that waits (`~val.studio`).
    pub(crate) fn waiting(&self) -> Option<u32> {
        self.open.as_ref().map(|o| o.id)
    }

    /// `~state.studio_calls`.
    pub(crate) fn to_value(&self) -> Option<Value> {
        let rows = self.calls.iter().map(|c| {
            let input = match &c.args {
                Ok(args) => ("args", args.clone()),
                Err(bytes) => ("bytes", Value::UInt(*bytes as u64)),
            };
            crate::map_value(vec![
                ("id", Value::UInt(c.id.into())),
                ("op", Value::from(c.op.name())),
                input,
                ("done", Value::Bool(c.done)),
            ])
        });
        (!self.calls.is_empty()).then(|| Value::Array(rows.collect()))
    }

    /// The drafts Studio took, for the model of a follow-up task.
    pub(crate) fn taken(&self) -> Vec<Json> {
        self.taken
            .iter()
            .map(|(id, title)| json!({"id": id, "title": title}))
            .collect()
    }

    /// One more `draft` of the model, or why there is none.
    pub(super) fn count_draft(&mut self) -> Result<(), ToolError> {
        if self.drafts >= contract::MAX_DRAFTS {
            let last = self.last.as_ref().map(Json::to_string);
            return Err(ToolError::Drafts(last.unwrap_or_default()));
        }
        self.drafts += 1;
        Ok(())
    }

    pub(super) fn told_of_draft(&mut self, told: Json, taken: Option<(String, String)>) {
        self.last = Some(told);
        self.taken.extend(taken);
    }

    /// Open a call: its number, and where its answer comes.
    pub(super) fn open(
        &mut self,
        op: StudioOp,
        input: Input,
    ) -> Result<(u32, oneshot::Receiver<Answer>), ToolError> {
        if self.open.is_some() {
            return Err(ToolError::Waiting);
        }
        if self.calls.len() >= MAX_CALLS {
            return Err(ToolError::Calls(MAX_CALLS));
        }
        let id = self.calls.last().map_or(1, |c| c.id + 1);
        let (tx, rx) = oneshot::channel();
        let (args, from, body) = match input {
            Input::Args(args, from) => (Ok(args), from, None),
            Input::Draft(text) => (Err(text.len()), 0, Some(Arc::from(text))),
        };
        self.calls.push(Call {
            id,
            op,
            args,
            done: false,
        });
        self.open = Some(Open {
            id,
            op,
            from,
            body,
            tx,
        });
        Ok((id, rx))
    }

    fn check(&self, id: u32, instance: &str) -> Result<&Open, CallError> {
        if instance != self.studio.instance {
            return Err(CallError::Instance);
        }
        self.open
            .as_ref()
            .filter(|o| o.id == id)
            .ok_or(CallError::NotOpen(id))
    }

    /// The text of the draft call `id`.
    pub(super) fn body(&self, id: u32, instance: &str) -> Result<Arc<str>, CallError> {
        let open = self.check(id, instance)?;
        open.body.clone().ok_or(CallError::NoBody(id))
    }

    /// Studio's answer to call `id`. A refused one leaves the call open: Studio may still
    /// answer in its time.
    pub(super) fn answer(
        &mut self,
        id: u32,
        instance: &str,
        result: Option<Value>,
        error: Option<BTreeMap<String, Value>>,
    ) -> Result<(), CallError> {
        let open = self.check(id, instance)?;
        let answer = match (result, error) {
            (Some(v), None) => decode::result(open.op, open.from, v)?,
            (None, Some(e)) => decode::error(e)?,
            _ => return Err(CallError::OneOf),
        };
        let open = self.close().ok_or(CallError::NotOpen(id))?;
        // nobody waits any more: the planner is gone, and the answer is late
        open.tx.send(answer).map_err(|_late| CallError::NotOpen(id))
    }

    /// The call that waits ends, and its text is dropped: it was answered, its time is over,
    /// or the task ended.
    pub(crate) fn close(&mut self) -> Option<Open> {
        let open = self.open.take()?;
        if let Some(c) = self.calls.iter_mut().find(|c| c.id == open.id) {
            c.done = true;
        }
        Some(open)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: &str = "00112233445566778899aabbccddeeff";

    fn calls() -> Calls {
        Calls::new(StudioAsk {
            instance: ME.to_owned(),
            catalog: "c".to_owned(),
            read: true,
            screen: BTreeMap::new(),
        })
    }

    fn ok() -> Option<Value> {
        Some(crate::map_value(vec![("ok", Value::Bool(true))]))
    }

    fn open(c: &mut Calls) -> (u32, oneshot::Receiver<Answer>) {
        c.open(StudioOp::Open, Input::Args(Value::Null, 0)).unwrap()
    }

    #[test]
    fn a_call_is_answered_once_and_by_its_studio() {
        let mut c = calls();
        let (id, mut rx) = open(&mut c);
        assert!(c.open(StudioOp::Open, Input::Args(Value::Null, 0)).is_err());
        let other = "f".repeat(32);
        assert_eq!(c.answer(id, &other, ok(), None), Err(CallError::Instance));
        assert_eq!(
            c.answer(id + 1, ME, ok(), None),
            Err(CallError::NotOpen(id + 1))
        );
        assert_eq!(c.answer(id, ME, None, None), Err(CallError::OneOf));
        assert!(c.answer(id, ME, Some(Value::Null), None).is_err());
        assert_eq!(c.waiting(), Some(id), "a refused answer leaves it open");
        assert_eq!(c.answer(id, ME, ok(), None), Ok(()));
        assert_eq!(rx.try_recv(), Ok(Answer::Open));
        assert_eq!(c.waiting(), None);
        assert_eq!(c.answer(id, ME, ok(), None), Err(CallError::NotOpen(id)));
    }

    #[test]
    fn the_text_of_a_draft_goes_with_its_call() {
        let mut c = calls();
        let (id, _rx) = c
            .open(StudioOp::Draft, Input::Draft("{}".to_owned()))
            .unwrap();
        assert_eq!(c.body(id, "x"), Err(CallError::Instance));
        assert_eq!(c.body(id, ME).as_deref(), Ok("{}"));
        // its time is over
        assert!(c.close().is_some());
        assert_eq!(c.body(id, ME), Err(CallError::NotOpen(id)));
        assert_eq!(c.answer(id, ME, ok(), None), Err(CallError::NotOpen(id)));
        let (id, _rx) = open(&mut c);
        assert_eq!(c.body(id, ME), Err(CallError::NoBody(id)));
    }

    #[test]
    fn five_drafts_and_so_many_calls() {
        let mut c = calls();
        for _ in 0..contract::MAX_DRAFTS {
            c.count_draft().unwrap();
        }
        c.told_of_draft(json!({"ok": false, "faults": ["the last"]}), None);
        assert!(c
            .count_draft()
            .unwrap_err()
            .to_string()
            .contains("the last"));
        for _ in 0..MAX_CALLS {
            open(&mut c);
            c.close();
        }
        assert!(c.open(StudioOp::Open, Input::Args(Value::Null, 0)).is_err());
    }
}
