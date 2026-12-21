//! The one firing rule of every trigger port, and the roles of the ports (ADR 0077 §2).
//!
//! A trigger port fires a block: `trigger` of the action block, of a reader, of a table
//! editor and of `sample_and_hold`, `reset` of `counter`, `toggle`, `stopwatch`, `event_gate`
//! and `table_recorder`, `next`/`previous`/`first`/`last` of `table_page`, `next`/`previous`
//! of `date_range`, `start` of `run`. One rule says when a sample on such a port fires
//! ([`fires`]):
//!
//! 1. never a sample born at the start ([`Msg::start`]), so never one made of typed constants
//!    ([`Msg::constant`]): a deploy, a hot swap, a reload or a restart fires nothing;
//! 2. never `null`, and never a sample of quality `bad` (a value or an event): a block does
//!    not act on bad data. The action block alone may ask for it (`allow_bad`,
//!    [`Port::take_any`]);
//! 3. an event `{event, id}` always;
//! 4. any other value only when it differs from the sample before it on that port (a `null`
//!    or a bad sample is such a sample: the port takes it, and fires nothing).
//!
//! A port that is not a trigger port is a binding: its sample gives the block a value, and
//! the block calculates. The catalog says which is which ([`inputs`], [`events`], [`Kind`]),
//! so an editor draws them apart and `dataflows/<id>/~act/trigger {node, port}` fires any
//! trigger port.

use crate::nodes::{Msg, Payload};
use std::collections::BTreeMap;
use wyrm_core::{Quality, Value};

pub(crate) use crate::decode::is_event;

wyrm_core::name_enum! {
    /// The events of a block that asks and gets an answer (the action block, a reader, a
    /// table editor): `sent` only from the action block.
    pub enum Reply as "reply event" without codec {
        Sent => "sent",
        Ok => "ok",
        Error => "error",
    }
}

wyrm_core::name_enum! {
    /// The trigger ports that move a block along its values: all four on `table_page`, the
    /// first two on `date_range`.
    pub enum Move as "move port" without codec {
        Next => "next",
        Previous => "previous",
        First => "first",
        Last => "last",
    }
}

wyrm_core::name_enum! {
    /// The events of a `run` block.
    pub enum RunEnd as "run event" without codec {
        Done => "done",
        Failed => "failed",
    }
}

wyrm_core::name_enum! {
    /// The events of a reader and of a table editor.
    pub enum Answered as "answer event" without codec {
        Ok => "ok",
        Error => "error",
    }
}

/// Whether the sample `m` on a trigger port fires, `prev` being the sample before it there.
pub(crate) fn fires(prev: Option<&Payload>, m: &Msg) -> bool {
    m.q != Quality::Bad && fires_any(prev, m)
}

/// [`fires`] whatever the sample's quality: the rule of an action block with `allow_bad`.
fn fires_any(prev: Option<&Payload>, m: &Msg) -> bool {
    if m.start || m.constant || *m.v == Value::Null {
        return false;
    }
    is_event(&m.v) || prev != Some(&m.v)
}

/// A trigger port of a node: the last sample on it.
#[derive(Default)]
pub(crate) struct Port(Option<Payload>);

impl Port {
    /// Take the sample `m`; whether it fires ([`fires`]).
    pub(crate) fn take(&mut self, m: &Msg) -> bool {
        let prev = self.0.replace(m.v.clone());
        fires(prev.as_ref(), m)
    }

    /// [`Port::take`] for a block that acts on bad data too (`allow_bad` of the action
    /// block): a sample of quality `bad` fires as a good one does.
    pub(crate) fn take_any(&mut self, m: &Msg) -> bool {
        let prev = self.0.replace(m.v.clone());
        fires_any(prev.as_ref(), m)
    }
}

/// The value the engine's action `trigger {node, port}` puts on a trigger port: an event, so
/// it fires whatever the port held; `id` makes each one another value.
pub(crate) fn event(id: u64) -> Value {
    Value::Map(BTreeMap::from([
        ("event".to_owned(), Value::from("trigger")),
        ("id".to_owned(), Value::UInt(id)),
    ]))
}

wyrm_core::name_enum! {
    /// How a block type works, for an editor: by triggers alone, by bindings alone, or both.
    pub enum Kind as "block kind" without codec {
        /// Its work runs only when a trigger port fires; its other inputs are passive.
        Trigger => "trigger",
        /// It calculates from the values on its inputs; no trigger port, no event.
        Binding => "binding",
        /// Both: bindings calculate, and it has trigger ports or event outputs.
        Mixed => "mixed",
    }
}

fn moves() -> &'static [&'static str] {
    Move::NAMES
}

fn replies() -> &'static [&'static str] {
    Reply::NAMES
}

fn answers() -> &'static [&'static str] {
    Answered::NAMES
}

fn run_ends() -> &'static [&'static str] {
    RunEnd::NAMES
}

/// The inputs of type `ty` that fire it (role `trigger`).
pub fn inputs(ty: &str) -> &'static [&'static str] {
    match ty {
        t if crate::edits::is_editor(t) => &["trigger"],
        "invoke" | "set" | "load_value" | "list_children" | "load_history" | "get_node"
        | "sample_and_hold" => &["trigger"],
        "counter" | "toggle" | "stopwatch" | "event_gate" | "table_recorder" => &["reset"],
        "table_page" => moves(),
        "date_range" => moves().get(..2).unwrap_or_default(),
        "run" => &["start"],
        _ => &[],
    }
}

/// The outputs of type `ty` that send events `{event, id, …}` (role `event`).
pub fn events(ty: &str) -> &'static [&'static str] {
    match ty {
        "invoke" | "set" => replies(),
        "load_value" | "list_children" | "load_history" | "get_node" => answers(),
        t if crate::edits::is_editor(t) => answers(),
        "changed" | "hub" => &["on_change"],
        "rising_edge" | "falling_edge" => &["on_edge"],
        "stopwatch" => &["on_loop"],
        "event_gate" => &["on_finish"],
        "catch_error" => &["on_error"],
        "run" => run_ends(),
        "step" => &["changed"],
        _ => &[],
    }
}

/// How type `ty` works.
pub fn kind(ty: &str) -> Kind {
    let waits = match ty {
        "sample_and_hold" | "run" => true,
        t => crate::edits::is_editor(t),
    };
    if waits {
        Kind::Trigger
    } else if inputs(ty).is_empty() && events(ty).is_empty() {
        Kind::Binding
    } else {
        Kind::Mixed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(v: Value) -> Msg {
        Msg::new(v, Quality::Good, 1)
    }

    #[test]
    fn one_rule_for_every_trigger_port() {
        let mut p = Port::default();
        // a start sample and one made of constants give the port its value and fire nothing
        assert!(!p.take(&m(Value::Bool(true)).at_start()));
        assert!(!Port::default().take(&m(Value::Bool(true)).of_constants()));
        // the same value again: nothing; another value: fires; null: never
        assert!(!p.take(&m(Value::Bool(true))));
        assert!(p.take(&m(Value::Bool(false))));
        assert!(!p.take(&m(Value::Bool(false))));
        assert!(!p.take(&m(Value::Null)));
        assert!(p.take(&m(Value::Bool(false))), "null was a value between");
        // an event fires every time, also the same one; never one born at the start
        let e = event(7);
        assert!(p.take(&m(e.clone())));
        assert!(p.take(&m(e.clone())));
        assert!(!p.take(&m(e).at_start()));
        // a bad sample never fires, a value or an event; the port takes it all the same
        let bad = |v: Value| Msg::new(v, Quality::Bad, 1);
        assert!(!p.take(&bad(Value::UInt(3))));
        assert!(!p.take(&bad(event(8))));
        assert!(!p.take(&m(event(8)).at_start()));
        assert!(!Port::default().take(&bad(Value::UInt(3))));
        // … unless the block asks for bad data (`allow_bad`)
        assert!(Port::default().take_any(&bad(Value::UInt(3))));
        assert!(!Port::default().take_any(&bad(Value::Null)));
        assert!(!Port::default().take_any(&bad(Value::UInt(3)).at_start()));
        // the first value on a port fires: nothing was there before
        assert!(Port::default().take(&m(Value::UInt(0))));
    }

    #[test]
    fn roles_name_ports_the_types_have() {
        for t in crate::catalog::types() {
            for i in inputs(t.ty) {
                assert!(t.inputs.contains(i), "{}: trigger input {i}", t.ty);
            }
            for o in events(t.ty) {
                assert!(t.outputs.contains(o), "{}: event output {o}", t.ty);
            }
        }
        assert_eq!(kind("add"), Kind::Binding);
        assert_eq!(kind("invoke"), Kind::Mixed);
        assert_eq!(kind("run"), Kind::Trigger);
    }
}
