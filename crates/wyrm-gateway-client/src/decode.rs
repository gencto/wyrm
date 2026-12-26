//! The one typed boundary of the client (docs/rust-rules.md rule 7): the answers of the
//! gateway's HTTP API and the frames of its WebSocket, each read into a struct field by
//! field. A value of the wrong type is refused with the field's name, never read as a
//! default. Names a reader does not take are left (a newer gateway may send more).

use crate::{Event, Me};
use wyrm_core::args::{by_name, Fault};
use wyrm_core::codec::from_slice;
use wyrm_core::decode::{DecodeError, Record};
use wyrm_core::{NodeMeta, Perm, Value};

/// The text field `name` of an answer: the session of a login, a WebSocket ticket.
pub(crate) fn text(v: Value, name: &str) -> Result<String, DecodeError> {
    Record::new(v)?.req(name)
}

/// `GET /api/me`. A level this build does not know refuses the answer: a grant is never
/// dropped from the list (grants match in order) nor read as another level.
pub(crate) fn me(v: Value) -> Result<Me, DecodeError> {
    let mut r = Record::new(v)?;
    Ok(Me {
        sub: r.or("sub", String::new())?,
        roles: r.items("roles")?,
        grants: r.records("grants", |mut g| {
            Ok((g.req("k")?, g.req_with("p", by_name::<Perm>)?))
        })?,
        max: r.req_with("max", by_name::<Perm>)?,
        exp: r.or("exp", 0)?,
        site: r.or("site", String::new())?,
    })
}

/// A refusal of the gateway: `{status?, message?}`.
#[derive(Debug, Default)]
pub(crate) struct Refusal {
    pub status: Option<u8>,
    pub message: Option<String>,
}

pub(crate) fn refusal(v: Value) -> Result<Refusal, DecodeError> {
    let mut r = Record::new(v)?;
    Ok(Refusal {
        status: r.opt("status")?,
        message: r.opt("message")?,
    })
}

/// The `code` of a refusal a client acts on; `None` for an answer without one.
pub(crate) fn code(v: &Value) -> Option<String> {
    let mut r = Record::new(v.clone()).ok()?;
    r.opt("code").ok()?
}

/// The answer of `POST /api/invoke`: its `result`, `None` for none or `null`.
pub(crate) fn invoked(v: Value) -> Result<Option<Value>, DecodeError> {
    Ok(Record::new(v)?.any("result"))
}

/// A node's meta as the gateway sends it: its CBOR bytes; none is the empty meta.
pub(crate) fn meta(v: Option<Value>) -> Result<NodeMeta, DecodeError> {
    let Some(v) = v else {
        return Ok(NodeMeta::default());
    };
    let b = wyrm_core::decode::item::<Vec<u8>>("meta", v)?;
    from_slice(&b).map_err(|_bad_cbor| DecodeError::new("meta", Fault::Type("a node's meta")))
}

/// The children of a node: `[{name, meta?}]`; none is the empty list.
pub(crate) fn children(v: Option<Value>) -> Result<Vec<(String, NodeMeta)>, DecodeError> {
    let Some(v) = v else {
        return Ok(Vec::new());
    };
    wyrm_core::decode::list("children", v, |path, c| {
        let mut c = Record::at(path, c)?;
        Ok((c.req("name")?, meta(c.any("meta"))?))
    })
}

wyrm_core::name_enum! {
    /// The `type` of an event of a `list` or `subscribe` stream.
    enum Kind as "event type" {
        Refreshed => "refreshed",
        Added => "added",
        Changed => "changed",
        Removed => "removed",
        Connected => "connected",
        Disconnected => "disconnected",
        Sample => "sample",
        Closed => "closed",
    }
}

/// One event of a stream. A type this build does not know is [`Event::Other`] with the
/// event as it came.
pub(crate) fn event(ev: Value) -> Result<Event, DecodeError> {
    let kind = match &ev {
        Value::Map(m) => match m.get("type") {
            Some(Value::Str(t)) => Kind::from_name(t),
            _ => None,
        },
        _ => None,
    };
    let Some(kind) = kind else {
        return Ok(Event::Other(ev));
    };
    let mut r = Record::new(ev)?;
    let name = |r: &mut Record| r.or("name", String::new());
    Ok(match kind {
        Kind::Refreshed => Event::Refreshed(children(r.any("children"))?),
        Kind::Added => Event::Added(name(&mut r)?, meta(r.any("meta"))?),
        Kind::Changed => Event::Changed(name(&mut r)?, meta(r.any("meta"))?),
        Kind::Removed if r.has("key") => Event::SampleRemoved(r.req("key")?),
        Kind::Removed => Event::Removed(name(&mut r)?),
        Kind::Connected => Event::Connected(name(&mut r)?),
        Kind::Disconnected => Event::Disconnected(r.opt("name")?),
        Kind::Sample => Event::Sample {
            key: r.or("key", String::new())?,
            v: r.any("v").unwrap_or(Value::Null),
            q: r.or("q", String::new())?,
            t: r.or("t", 0)?,
        },
        Kind::Closed => Event::Closed,
    })
}

/// The last frame of a request: `{ok, result?, error?: {status?, message?}}`.
#[derive(Debug)]
pub(crate) struct Final {
    pub ok: bool,
    /// `None`: absent; a `null` that is there is a value.
    pub result: Option<Value>,
    pub error: Refusal,
}

/// One frame of the WebSocket: an event of a stream or the last frame of a request.
pub(crate) enum Body {
    Event(Value),
    /// A last frame that does not read is the request's error.
    Final(Result<Final, DecodeError>),
}

/// A frame by its request id.
pub(crate) fn frame(v: Value) -> Result<(u64, Body), DecodeError> {
    let mut r = Record::new(v)?;
    let id = r.req("id")?;
    if let Some(ev) = r.any("event") {
        return Ok((id, Body::Event(ev)));
    }
    let ok = r.or("ok", false);
    let result = r.present("result");
    let error = r.opt_record("error", |mut e| {
        Ok(Refusal {
            status: e.opt("status")?,
            message: e.opt("message")?,
        })
    });
    let last = match (ok, error) {
        (Ok(ok), Ok(error)) => Ok(Final {
            ok,
            result,
            error: error.unwrap_or_default(),
        }),
        (Err(e), _) | (_, Err(e)) => Err(e),
    };
    Ok((id, Body::Final(last)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn map(items: Vec<(&str, Value)>) -> Value {
        Value::Map(items.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
    }

    #[test]
    fn an_event_of_another_type_comes_as_it_is_and_a_bad_field_is_refused() {
        let other = map(vec![("type", Value::from("later"))]);
        assert_eq!(event(other.clone()).unwrap(), Event::Other(other));
        let e = event(map(vec![
            ("type", Value::from("sample")),
            ("t", Value::from("x")),
        ]))
        .unwrap_err();
        assert_eq!(e.to_string(), "t: expected a number");
        let gone = map(vec![
            ("type", Value::from("removed")),
            ("key", Value::from("k")),
        ]);
        assert_eq!(event(gone).unwrap(), Event::SampleRemoved("k".into()));
    }

    #[test]
    fn me_refuses_an_unknown_level() {
        let v = map(vec![
            ("max", Value::from("write")),
            (
                "grants",
                Value::Array(vec![map(vec![
                    ("k", Value::from("a/**")),
                    ("p", Value::from("root")),
                ])]),
            ),
        ]);
        assert!(me(v).unwrap_err().to_string().starts_with("grants[0].p:"));
        let v = map(vec![
            ("max", Value::from("read")),
            ("roles", Value::Array(vec![])),
        ]);
        assert_eq!(me(v).unwrap().max, Perm::Read);
    }

    #[test]
    fn a_frame_by_its_id() {
        let (id, b) = frame(map(vec![
            ("id", Value::UInt(4)),
            ("ok", Value::Bool(false)),
            (
                "error",
                map(vec![
                    ("status", Value::UInt(0x40)),
                    ("message", Value::from("no")),
                ]),
            ),
        ]))
        .unwrap();
        assert_eq!(id, 4);
        let Body::Final(Ok(f)) = b else {
            panic!("a last frame")
        };
        assert!(!f.ok);
        assert_eq!(f.error.status, Some(0x40));
        assert!(frame(Value::Map(BTreeMap::new())).is_err());
    }
}
