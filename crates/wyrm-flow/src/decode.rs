//! Decoders of the maps the flow's worker tasks hand their nodes (docs/rust-rules.md
//! rule 7: one typed decoder per `Value` shape, in a `decode.rs`).

use wyrm_core::decode::Record;
use wyrm_core::status::StatusCode;
use wyrm_core::{Quality, Status, Value};

/// `e` says that a value (or an item of a list) is of another type: the refusal a
/// variant of its own names. Any other fault keeps its own text.
pub fn wrong_type(e: &wyrm_core::decode::DecodeError) -> bool {
    use wyrm_core::args::Fault;
    match &e.fault {
        Fault::Type(_) => true,
        Fault::Item { fault, .. } => matches!(**fault, Fault::Type(_)),
        _ => false,
    }
}

/// A worker task's answer as its node reads it: `{seq?, v?, q?}`, or `{seq?, code, message}`
/// when it came with quality `bad`.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    /// [`seq_of`].
    pub seq: Option<u64>,
    /// The answer's value; `null` when there is none.
    pub v: Value,
    /// The value's quality ([`crate::codes::quality_of`]: `bad` when absent or no quality).
    pub q: Quality,
    /// The failure of an answer with quality `bad`.
    pub failure: Option<Failure>,
}

impl Answer {
    /// `None` when `v` is no map. `failed`: the message came with quality `bad`.
    pub fn of(v: Value, failed: bool) -> Option<Self> {
        let mut r = Record::new(v).ok()?;
        let seq = r
            .present("seq")
            .and_then(|s| seq_of(&[("seq".to_owned(), s)].into()));
        let failure = failed.then(|| Failure::take(&mut r));
        Some(Self {
            seq,
            q: crate::codes::quality_of(r.present("q").as_ref()),
            v: r.present("v").unwrap_or(Value::Null),
            failure,
        })
    }
}

/// A failed action or read as its worker task hands it to its node: the map
/// `{code, message}` (spec 04 status, the error's text). The one decoder of that answer
/// for the command blocks and the readers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// [`crate::codes::error_status_of`]: a missing, fractional, negative or unknown code, or one
    /// that is not an error, is `internal_error`; a user-defined error code travels.
    pub code: StatusCode,
    /// The text, or empty when there is none (or it is no text).
    pub message: String,
}

impl Failure {
    pub fn of(m: &crate::def::Map) -> Self {
        Self::take(&mut Record::of(m.clone()))
    }

    /// [`Failure::of`] taking `code` and `message` out of `r`.
    pub fn take(r: &mut Record) -> Self {
        Self {
            code: crate::codes::error_status_of(r.present("code").as_ref()),
            message: r
                .opt::<String>("message")
                .ok()
                .flatten()
                .unwrap_or_default(),
        }
    }

    /// The code as a table status: a user-defined or unknown one is `internal_error`.
    pub fn status(&self) -> Status {
        match self.code {
            StatusCode::Known(s) => s,
            _ => Status::InternalError,
        }
    }
}

/// The run an answer of a worker task belongs to: its `seq` as the task wrote it, an
/// unsigned integer. Anything else (a float, which `as_f64` compared after a cast to
/// `f64` that rounds above 2^53, a negative number, text) belongs to no run.
pub fn seq_of(m: &crate::def::Map) -> Option<u64> {
    match m.get("seq") {
        Some(Value::UInt(s)) => Some(*s),
        _ => None,
    }
}

/// [`seq_of`] of a value that should be a worker task's map.
pub fn seq_in(v: &Value) -> Option<u64> {
    match v {
        Value::Map(m) => seq_of(m),
        _ => None,
    }
}

/// Whether `v` is an event value (ADR 0032 §4): a map `{event, id, …}` with a text `event`.
pub(crate) fn is_event(v: &Value) -> bool {
    matches!(v, Value::Map(m) if matches!(m.get("event"), Some(Value::Str(_))) && m.contains_key("id"))
}

/// `table` of a table editor's config (ADR 0077): the id of its variable; `None` when the
/// config names none.
pub(crate) fn editor_table(cfg: &std::collections::BTreeMap<String, Value>) -> Option<&str> {
    match cfg.get("table") {
        Some(Value::Str(t)) if !t.is_empty() => Some(t),
        _ => None,
    }
}

/// A table variable's answer to its editor: the map, and whether it is a refusal
/// (`{code, message}`) and not `{rows}`.
pub(crate) fn edit_answer(v: Value) -> Option<(std::collections::BTreeMap<String, Value>, bool)> {
    match v {
        Value::Map(m) => {
            let refused = m.contains_key("code");
            Some((m, refused))
        }
        _ => None,
    }
}

/// How many nodes the author of the definition `raw` placed at its top level.
pub(crate) fn blocks_of(raw: &Value) -> u64 {
    match raw {
        Value::Map(m) => match m.get("nodes") {
            Some(Value::Map(nodes)) => nodes.len() as u64,
            _ => 0,
        },
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_never_reads_as_a_success() {
        let map = |kv: &[(&str, Value)]| -> crate::def::Map {
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect()
        };
        let f = Failure::of(&map(&[
            ("code", Value::UInt(u64::from(Status::Timeout.code()))),
            ("message", Value::from("late")),
        ]));
        assert_eq!((f.status(), f.message.as_str()), (Status::Timeout, "late"));
        for code in [
            None,
            Some(Value::Float(0.0)),
            Some(Value::Float(f64::from(Status::Timeout.code()) + 0.5)),
            Some(Value::Int(-1)),
            Some(Value::UInt(u64::from(Status::Ok.code()))),
            Some(Value::from("ok")),
        ] {
            let mut m = map(&[("message", Value::UInt(3))]);
            if let Some(c) = &code {
                m.insert("code".into(), c.clone());
            }
            let f = Failure::of(&m);
            assert_eq!(f.code, StatusCode::Known(Status::InternalError), "{code:?}");
            assert_eq!(f.status(), Status::InternalError);
            assert_eq!(f.message, "", "no text is no message");
        }
        let user = Failure::of(&map(&[("code", Value::UInt(0x41))]));
        assert_eq!(user.code, StatusCode::User(0x41));
        assert_eq!(user.status(), Status::InternalError);
    }

    #[test]
    fn a_seq_is_the_integer_written() {
        let m = |v: Value| -> crate::def::Map { [("seq".to_owned(), v)].into() };
        let big = (1u64 << 53) + 1;
        assert_eq!(seq_of(&m(Value::UInt(big))), Some(big));
        // a float equal after a cast to f64 is no seq (2^53 + 1 rounds to 2^53)
        assert_eq!(seq_of(&m(Value::Float((1u64 << 53) as f64))), None);
        assert_eq!(seq_of(&m(Value::Float(3.0))), None);
        assert_eq!(seq_of(&m(Value::Int(-3))), None);
        assert_eq!(seq_of(&crate::def::Map::new()), None);
    }
}
