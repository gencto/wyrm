//! The scheduler's targets through `SimHost`: the write queue, the three confirm modes,
//! retries with backoff, manual override, the restart rules, and the target nodes and actions
//! (ADR 0022 "Targets", plan Task 4).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

mod common;

use common::*;
use wyrm_core::{Perm, Status, Value};
use wyrm_link_api::buffer::Command;
use wyrm_link_api::{AppError, Who};
use wyrm_link_scheduler::limits::{
    COMMANDS_PER_EVENT, CONFIRM_TIMEOUT_MS, FIRST_SAMPLE_MS, MAX_INFLIGHT, MAX_SUBS, RETRY_CAP_MS,
    RETRY_FIRST_MS,
};

const FAN: &str = "wy/s/downstream/plc/fan";
const FAN_STATUS: &str = "wy/s/downstream/plc/fan_status";
const PUMP: &str = "wy/s/downstream/plc/pump";
const FREE: &str = "wy/s/downstream/plc/free";

fn daily(value: Value) -> Value {
    map([
        ("value", value),
        ("start", text("2026-10-29T08:00")),
        ("end", text("2026-10-29T17:00")),
        ("recurrence", text("FREQ=DAILY")),
    ])
}

/// Schedule `id`: `false`, `true` daily 08:00–17:00.
fn add_schedule(h: &mut SimHost, id: &str) {
    h.invoke(
        "",
        "add_schedule",
        map([("id", text(id)), ("default", Value::Bool(false))]),
    )
    .expect("add_schedule");
    h.invoke(id, "add_event", daily(Value::Bool(true)))
        .expect("add_event");
}

/// A started scheduler at 07:00 with schedule `lobby`.
fn lobby() -> SimHost {
    let mut h = started();
    add_schedule(&mut h, "lobby");
    h
}

fn read_back(point: &str) -> Value {
    map([("point", text(point)), ("confirm", confirm("read_back"))])
}

fn add_target(h: &mut SimHost, sid: &str, args: Value) -> Result<Value, AppError> {
    h.invoke(sid, "add_target", args)
}

/// The one set without a reply.
fn one_set(h: &SimHost) -> (u64, String, Value) {
    let due = h.unreplied();
    assert_eq!(due.len(), 1, "one set waits: {due:?}");
    due.into_iter().next().unwrap()
}

fn state(h: &SimHost, path: &str) -> Value {
    h.value(path).unwrap_or_else(|| panic!("{path}: no value"))
}

fn decode(bytes: &[u8]) -> Value {
    wyrm_core::codec::from_slice::<Value>(bytes).unwrap()
}

fn outcome(h: &SimHost, key: &str) -> Option<Value> {
    h.store_get(key).map(|b| decode(&b))
}

/// A record as an older store has it: without `valid_until`.
fn record(value: Value, source: &str, outcome: &str) -> Value {
    map([
        ("value", value),
        ("source", text(source)),
        ("outcome", text(outcome)),
    ])
}

/// A record with the instant of the next transition after its state (R19).
fn record_until(value: Value, source: &str, outcome: &str, until: &str) -> Value {
    let Value::Map(mut m) = record(value, source, outcome) else {
        unreachable!()
    };
    m.insert("valid_until".to_owned(), Value::UInt(at(until)));
    Value::Map(m)
}

fn subscribes(log: &[Command], key: &str) -> usize {
    log.iter()
        .filter(|c| matches!(c, Command::Subscribe(_, k) if k == key))
        .count()
}

fn unsubscribes(log: &[Command]) -> usize {
    log.iter()
        .filter(|c| matches!(c, Command::Unsubscribe(_)))
        .count()
}

fn logged(log: &[Command], text: &str) -> bool {
    log.iter()
        .any(|c| matches!(c, Command::Log(_, m) if m.contains(text)))
}

fn err(status: Status, msg: &str) -> Result<Value, AppError> {
    Err(AppError::new(status, msg))
}

#[test]
fn target_actions_are_config() {
    let mut h = lobby();
    assert_eq!(h.action("lobby", "add_target").level, Some(Perm::Config));
    assert_eq!(h.action("", "import").level, Some(Perm::Config));
    add_target(&mut h, "lobby", read_back(FAN)).unwrap();
    for a in ["edit", "enable", "disable", "remove"] {
        assert_eq!(
            h.action("lobby/targets/t1", a).level,
            Some(Perm::Config),
            "{a}"
        );
    }
    assert_eq!(h.attr("lobby/targets/t1", "created_by"), text("user:test"));
    assert_eq!(h.attr("lobby/targets/t1", "point"), text(FAN));
    assert_eq!(h.attr("lobby/targets/t1", "confirm"), text("read_back"));

    // no subject: created_by is empty
    let anon = Who {
        subject: None,
        ..engineer("")
    };
    let (r, _) = h.invoke_as(&anon, "lobby", "add_target", read_back(PUMP));
    assert_eq!(r.unwrap(), map([("id", text("t2"))]));
    assert_eq!(h.attr("lobby/targets/t2", "created_by"), text(""));
}

/// ADR 0029 decision 10: a target writes only within its author's rights (spec 04 `auth`), kept
/// with it; the export leaves them out and an import takes the importer's.
#[test]
fn targets_write_within_their_authors_rights() {
    let mut h = lobby();
    let narrow = Who {
        authority: Some(vec![
            ("wy/s/downstream/plc/fan".into(), Perm::Write),
            ("wy/s/downstream/plc/fan_status".into(), Perm::Read),
        ]),
        ..engineer("user:ann")
    };
    let blind = Who {
        authority: None,
        ..engineer("user:bob")
    };

    // no `auth`: refused, nothing stored
    let (r, _) = h.invoke_as(&blind, "lobby", "add_target", read_back(FAN));
    assert_eq!(status(r).0, Status::PermissionDenied);
    // a write grant shadowed by an earlier, wider read grant is dead, as at the gateway and at
    // the PLC (spec 04: the first intersecting grant decides; review DQL-2)
    let shadowed = Who {
        authority: Some(vec![
            ("wy/s/**".into(), Perm::Read),
            ("wy/s/downstream/plc/fan".into(), Perm::Write),
        ]),
        ..engineer("user:eve")
    };
    let (r, _) = h.invoke_as(&shadowed, "lobby", "add_target", read_back(FAN));
    assert_eq!(status(r).0, Status::PermissionDenied);
    // a point or a feedback key outside the author's rights: refused
    let (r, _) = h.invoke_as(&narrow, "lobby", "add_target", read_back(PUMP));
    let (st, msg) = status(r);
    assert_eq!(st, Status::PermissionDenied);
    assert!(msg.contains("may not write"), "{msg}");
    let fb = map([
        ("point", text(FAN)),
        ("confirm", confirm("feedback")),
        ("feedback", text(FREE)),
    ]);
    let (r, _) = h.invoke_as(&narrow, "lobby", "add_target", fb);
    assert!(status(r).1.contains("may not read"));
    assert!(!h.has("lobby/targets/t1"));
    // within them: it writes
    let (r, _) = h.invoke_as(&narrow, "lobby", "add_target", read_back(FAN));
    assert_eq!(r.unwrap(), map([("id", text("t1"))]));
    let (_, key, _) = one_set(&h);
    assert_eq!(key, FAN);
    h.confirm_all();
    // editing it to a point outside the editor's rights is refused
    let (r, _) = h.invoke_as(
        &narrow,
        "lobby/targets/t1",
        "edit",
        map([("point", text(PUMP))]),
    );
    assert_eq!(status(r).0, Status::PermissionDenied);

    // the export has no rights; the stored definition has them
    let json = export(&mut h, "lobby");
    assert!(json["targets"][0].get("rights").is_none(), "{json}");
    let stored = decode(&h.store_get("s/lobby").unwrap());
    let Value::Map(m) = &stored else { panic!() };
    let Some(Value::Array(ts)) = m.get("targets") else {
        panic!()
    };
    let Value::Map(t) = &ts[0] else { panic!() };
    assert!(t.contains_key("rights"));

    // an import with targets needs the importer's rights
    let mut h2 = started();
    let (r, _) = h2.invoke_as(
        &blind,
        "",
        "import",
        map([("json", text(&json.to_string()))]),
    );
    assert_eq!(status(r).0, Status::PermissionDenied);

    // a target stored before the rights were kept writes nothing until it is edited
    let mut old = stored.clone();
    if let Value::Map(m) = &mut old {
        if let Some(Value::Array(ts)) = m.get_mut("targets") {
            if let Value::Map(t) = &mut ts[0] {
                t.remove("rights");
            }
        }
    }
    h.store_put("s/lobby", wyrm_core::codec::to_vec(&old).unwrap());
    h.advance_to(at("2026-10-29T07:59:00Z"));
    h.restart().unwrap();
    h.settle();
    h.take_log();
    h.advance_to(at("2026-10-29T08:00:00Z"));
    h.advance(FIRST_SAMPLE_MS + 1_000);
    assert!(sets_of(&h.take_log()).is_empty(), "nothing written");
    assert_eq!(state(&h, "lobby/targets/t1"), text("retrying"));
    let err = h.attr("lobby/targets/t1", "last_error");
    assert!(
        matches!(&err, Value::Str(e) if e.contains("rights are unknown")),
        "{err:?}"
    );
    h.invoke("lobby/targets/t1", "edit", map([])).unwrap();
    assert_eq!(one_set(&h).1, FAN);
}

/// `confirm` of an action: the index of the choice, as the responder hands an enum arg.
fn confirm(name: &str) -> Value {
    let i = ["read_back", "feedback", "ack"]
        .iter()
        .position(|n| *n == name);
    Value::UInt(i.expect("a confirm name") as u64)
}

/// The responder hands an enum arg as its index (`read_back | feedback | ack`); an import
/// carries the text, and an action takes no name.
#[test]
fn confirm_by_enum_index() {
    let mut h = lobby();
    let by_index = |point: &str, i: u64| map([("point", text(point)), ("confirm", Value::UInt(i))]);
    add_target(&mut h, "lobby", by_index(FAN, 2)).unwrap();
    assert_eq!(h.attr("lobby/targets/t1", "confirm"), text("ack"));
    add_target(&mut h, "lobby", by_index(PUMP, 0)).unwrap();
    assert_eq!(h.attr("lobby/targets/t2", "confirm"), text("read_back"));
    for bad in [
        Value::UInt(3),
        Value::Bool(true),
        text("never"),
        text("ack"),
    ] {
        let args = map([("point", text(FREE)), ("confirm", bad.clone())]);
        let (st, msg) = status(add_target(&mut h, "lobby", args));
        assert_eq!(st, Status::InvalidParameter, "{bad:?}");
        assert!(msg.contains("confirm"), "{bad:?}: {msg}");
    }
}

#[test]
fn add_target_checks_the_point() {
    let mut h = lobby();
    let keys_before = h.store_keys();
    let s_before = h.store_get("s/lobby");
    for bad in [
        "wy/s/upstream/x/fan",
        "wy/s/downstream/plc",
        "wy/s/downstream/plc/*",
        "wy/s/downstream/plc/**",
        "wy/s/downstream/plc/~val",
        "wy/s/downstream//fan",
        "wy/s/downstream/plc/fan/",
        "plc/fan",
    ] {
        let (r, cmds) = h.invoke_cmds("lobby", "add_target", read_back(bad));
        let (st, msg) = status(r);
        assert_eq!(st, Status::InvalidParameter, "{bad}");
        assert!(msg.contains("point"), "{bad}: {msg}");
        assert!(cmds.is_empty(), "{bad}: {cmds:?}");
    }
    // the feedback key is checked the same way
    let (st, msg) = status(add_target(
        &mut h,
        "lobby",
        map([
            ("point", text(FAN)),
            ("confirm", confirm("feedback")),
            ("feedback", text("wy/s/downstream/plc/~x")),
        ]),
    ));
    assert_eq!(st, Status::InvalidParameter);
    assert!(msg.contains("feedback"), "{msg}");
    let (st, msg) = status(add_target(
        &mut h,
        "lobby",
        map([("point", text(FAN)), ("confirm", confirm("feedback"))]),
    ));
    assert_eq!(st, Status::InvalidParameter);
    assert!(msg.contains("feedback"), "{msg}");

    // outside the site: the host refuses the subscribe, and so the target
    let (r, cmds) = h.invoke_cmds(
        "lobby",
        "add_target",
        read_back("wy/other/downstream/plc/x"),
    );
    let (st, msg) = status(r);
    assert_eq!(st, Status::PermissionDenied, "{msg}");
    assert!(!cmds
        .iter()
        .any(|c| matches!(c, Command::StorePut(..) | Command::DeclareNode(..))));
    assert!(h.subs.is_empty(), "{:?}", h.subs);
    assert!(!h.has("lobby/targets/t1"));
    assert_eq!(h.store_keys(), keys_before);
    assert_eq!(h.store_get("s/lobby"), s_before);

    // one writer per point
    add_target(&mut h, "lobby", read_back(FAN)).unwrap();
    add_schedule(&mut h, "hall");
    let (r, cmds) = h.invoke_cmds("hall", "add_target", read_back(FAN));
    let (st, msg) = status(r);
    assert_eq!(st, Status::InvalidParameter);
    assert!(msg.contains("written by lobby/t1"), "{msg}");
    assert!(cmds.is_empty(), "{cmds:?}");

    // the 21st target
    for i in 1..20 {
        add_target(
            &mut h,
            "lobby",
            read_back(&format!("wy/s/downstream/plc/p{i}")),
        )
        .unwrap();
    }
    let (r, cmds) = h.invoke_cmds("lobby", "add_target", read_back(PUMP));
    let (st, msg) = status(r);
    assert_eq!(st, Status::ResourceExhausted);
    assert!(msg.contains("20 targets"), "{msg}");
    assert!(cmds.is_empty(), "{cmds:?}");
    assert!(!h.has("lobby/targets/t21"));
}

#[test]
fn read_back_confirms() {
    let mut h = lobby();
    let r = add_target(&mut h, "lobby", read_back(FAN)).unwrap();
    assert_eq!(r, map([("id", text("t1"))]));
    assert_eq!(h.subscribed(FAN), 1);
    // a new target gets the value now
    let (_, key, v) = one_set(&h);
    assert_eq!((key.as_str(), v), (FAN, Value::Bool(false)));
    h.confirm_all();
    assert_eq!(state(&h, "lobby/targets/t1"), text("confirmed"));

    h.take_log();
    h.advance_to(at("2026-10-29T08:00:00Z"));
    assert_eq!(
        sets_of(&h.take_log()),
        vec![(FAN.to_owned(), Value::Bool(true))]
    );
    assert_eq!(state(&h, "lobby/targets/t1"), text("writing"));
    let (req, ..) = one_set(&h);
    h.reply(req, Ok(Value::Null));
    assert_eq!(
        state(&h, "lobby/targets/t1"),
        text("writing"),
        "waits for the value"
    );
    // another value is not the confirmation
    h.deliver(FAN, Value::Bool(false));
    assert_eq!(state(&h, "lobby/targets/t1"), text("writing"));
    h.deliver(FAN, Value::Bool(true));
    assert_eq!(state(&h, "lobby/targets/t1"), text("confirmed"));
    assert_eq!(
        outcome(&h, "o/lobby/t1"),
        Some(record_until(
            Value::Bool(true),
            "event:e1@2026-10-29T08:00:00Z",
            "confirmed",
            "2026-10-29T17:00:00Z"
        ))
    );
    assert_eq!(
        h.attr("lobby/targets/t1", "last_write"),
        text("2026-10-29T08:00:00Z")
    );
    assert_eq!(h.attr("lobby/targets/t1", "attempts"), Value::UInt(1));
    assert_eq!(h.attr("lobby/targets/t1", "last_error"), Value::Null);
    let log = h.take_log();
    assert!(logged(&log, "target lobby/t1 confirmed"), "{log:?}");
    // no value in the log
    assert!(!log
        .iter()
        .any(|c| matches!(c, Command::Log(_, m) if m.contains("true"))));
}

#[test]
fn an_unchanged_value_confirms_on_ok() {
    // links publish a value only when it changes: a write of the value the point shows brings
    // no new sample
    let mut h = lobby();
    add_target(&mut h, "lobby", read_back(FAN)).unwrap();
    h.confirm_all();
    h.set("lobby/enabled", Value::Bool(false)).unwrap();
    h.set("lobby/enabled", Value::Bool(true)).unwrap();
    let (req, _, v) = one_set(&h);
    assert_eq!(v, Value::Bool(false), "turned on: written again");
    h.reply(req, Ok(Value::Null));
    assert_eq!(state(&h, "lobby/targets/t1"), text("confirmed"));
    h.advance(2 * CONFIRM_TIMEOUT_MS);
    assert_eq!(state(&h, "lobby/targets/t1"), text("confirmed"));
    assert!(h.unreplied().is_empty());

    // a different last value still waits for the sample
    h.deliver(FAN, Value::Bool(true));
    assert_eq!(state(&h, "lobby/targets/t1"), text("override"));
    h.advance_to(at("2026-10-29T08:00:00Z"));
    let (req, _, v) = one_set(&h);
    assert_eq!(v, Value::Bool(true));
    h.reply(req, Ok(Value::Null));
    assert_eq!(
        state(&h, "lobby/targets/t1"),
        text("writing"),
        "the new subscription has no sample yet"
    );
}

#[test]
fn feedback_confirms_on_the_other_point() {
    let mut h = lobby();
    add_target(
        &mut h,
        "lobby",
        map([
            ("point", text(FAN)),
            ("confirm", confirm("feedback")),
            ("feedback", text(FAN_STATUS)),
            (
                "feedback_map",
                map([("true", Value::UInt(1)), ("false", Value::UInt(0))]),
            ),
        ]),
    )
    .unwrap();
    assert_eq!(h.subscribed(FAN), 0, "the point is only checked");
    assert_eq!(h.subscribed(FAN_STATUS), 1);
    assert_eq!(h.attr("lobby/targets/t1", "feedback"), text(FAN_STATUS));
    let (req, key, v) = one_set(&h);
    assert_eq!((key.as_str(), v), (FAN, Value::Bool(false)));
    h.reply(req, Ok(Value::Null));
    h.deliver(FAN_STATUS, Value::UInt(0));
    assert_eq!(state(&h, "lobby/targets/t1"), text("confirmed"));

    h.advance_to(at("2026-10-29T08:00:00Z"));
    let (req, key, v) = one_set(&h);
    assert_eq!((key.as_str(), v), (FAN, Value::Bool(true)));
    h.reply(req, Ok(Value::Null));
    assert_eq!(h.deliver(FAN, Value::Bool(true)), 0, "fan is not watched");
    h.deliver(FAN_STATUS, Value::UInt(0));
    assert_eq!(state(&h, "lobby/targets/t1"), text("writing"));
    h.deliver(FAN_STATUS, Value::UInt(1));
    assert_eq!(state(&h, "lobby/targets/t1"), text("confirmed"));
}

#[test]
fn ack_confirms_on_reply() {
    let mut h = lobby();
    let (r, cmds) = h.invoke_cmds(
        "lobby",
        "add_target",
        map([("point", text(FAN)), ("confirm", confirm("ack"))]),
    );
    r.unwrap();
    assert_eq!(subscribes(&cmds, FAN), 1, "the site check");
    assert_eq!(unsubscribes(&cmds), 1, "dropped in the same event");
    assert!(h.subs.is_empty());
    let (req, ..) = one_set(&h);
    h.reply(req, Ok(Value::Null));
    assert_eq!(state(&h, "lobby/targets/t1"), text("confirmed"));
    assert!(outcome(&h, "o/lobby/t1").is_some());

    h.advance_to(at("2026-10-29T08:00:00Z"));
    let (req, _, v) = one_set(&h);
    assert_eq!(v, Value::Bool(true));
    assert_eq!(state(&h, "lobby/targets/t1"), text("writing"));
    h.reply(req, Ok(Value::Null));
    assert_eq!(state(&h, "lobby/targets/t1"), text("confirmed"));
    assert!(h.subs.is_empty(), "no subscription kept");
}

#[test]
fn map_and_tolerance() {
    let mut h = lobby();
    add_target(
        &mut h,
        "lobby",
        map([
            ("point", text(FAN)),
            ("confirm", confirm("read_back")),
            (
                "map",
                map([("true", Value::UInt(1)), ("false", Value::UInt(0))]),
            ),
        ]),
    )
    .unwrap();
    let (_, _, v) = one_set(&h);
    assert_eq!(v, Value::UInt(0));
    h.confirm_all();
    h.advance_to(at("2026-10-29T08:00:00Z"));
    let (req, _, v) = one_set(&h);
    assert_eq!(v, Value::UInt(1));
    h.reply(req, Ok(Value::Null));
    h.deliver(FAN, Value::Float(1.1));
    assert_eq!(
        state(&h, "lobby/targets/t1"),
        text("writing"),
        "1.1 is not 1"
    );
    h.deliver(FAN, Value::Float(1.000_000_1));
    assert_eq!(state(&h, "lobby/targets/t1"), text("confirmed"));

    // a map given as JSON text, a tolerance, and `true` read back as 1
    add_target(
        &mut h,
        "lobby",
        map([
            ("point", text(PUMP)),
            ("confirm", confirm("read_back")),
            ("map", text(r#"{"true": 50, "false": 0}"#)),
            ("tolerance", Value::Float(0.1)),
        ]),
    )
    .unwrap();
    let (req, _, v) = one_set(&h);
    assert_eq!(v, Value::UInt(50));
    h.reply(req, Ok(Value::Null));
    h.deliver(PUMP, Value::Float(46.0));
    assert_eq!(
        state(&h, "lobby/targets/t2"),
        text("confirmed"),
        "within 10 %"
    );

    add_target(&mut h, "lobby", read_back(FREE)).unwrap();
    let (req, _, v) = one_set(&h);
    assert_eq!(v, Value::Bool(true));
    h.reply(req, Ok(Value::Null));
    h.deliver(FREE, Value::UInt(1));
    assert_eq!(
        state(&h, "lobby/targets/t3"),
        text("confirmed"),
        "true is 1"
    );
}

/// Steps the clock in 10 ms until a set waits; the milliseconds that took.
fn until_set(h: &mut SimHost, max_ms: u64) -> u64 {
    let mut waited = 0;
    while h.unreplied().is_empty() {
        assert!(waited <= max_ms, "no set within {max_ms} ms");
        h.advance(10);
        waited += 10;
    }
    waited
}

#[test]
fn retries_with_backoff() {
    let mut h = lobby();
    add_target(&mut h, "lobby", read_back(FAN)).unwrap();
    let mut base = RETRY_FIRST_MS;
    for attempt in 1..=9u64 {
        let (req, key, v) = one_set(&h);
        assert_eq!((key.as_str(), v), (FAN, Value::Bool(false)));
        let log = h.reply(req, err(Status::Timeout, "no answer from the device"));
        assert_eq!(state(&h, "lobby/targets/t1"), text("retrying"));
        assert_eq!(
            h.attr("lobby/targets/t1", "last_error"),
            text("timeout: no answer from the device")
        );
        assert_eq!(h.attr("lobby/targets/t1", "attempts"), Value::UInt(attempt));
        assert!(
            logged(&log, "target lobby/t1 retrying (timeout)"),
            "{log:?}"
        );
        let delay = base.min(RETRY_CAP_MS);
        let waited = until_set(&mut h, delay * 6 / 5 + 20);
        assert!(
            waited + 10 >= delay * 4 / 5 && waited <= delay * 6 / 5 + 10,
            "attempt {attempt}: {waited} ms for {delay} ms"
        );
        base *= 2;
    }
    // a newer transition cancels the retry and writes the new value
    let (req, ..) = one_set(&h);
    h.reply(req, err(Status::Timeout, "no answer"));
    h.take_log();
    h.set("lobby/default", Value::Bool(true)).unwrap();
    let (req, _, v) = one_set(&h);
    assert_eq!(v, Value::Bool(true));
    h.reply(req, Ok(Value::Null));
    h.deliver(FAN, Value::Bool(true));
    assert_eq!(state(&h, "lobby/targets/t1"), text("confirmed"));
    h.advance(2 * RETRY_CAP_MS);
    assert!(h.unreplied().is_empty(), "the retry of false is gone");
    assert_eq!(h.attr("lobby/targets/t1", "last_error"), Value::Null);

    // no matching value 10 s after `ok`: a retry
    h.set("lobby/default", Value::Bool(false)).unwrap();
    let (req, ..) = one_set(&h);
    h.reply(req, Ok(Value::Null));
    h.advance(CONFIRM_TIMEOUT_MS - 100);
    assert_eq!(state(&h, "lobby/targets/t1"), text("writing"));
    h.advance(100);
    assert_eq!(state(&h, "lobby/targets/t1"), text("retrying"));
    let Value::Str(e) = h.attr("lobby/targets/t1", "last_error") else {
        panic!()
    };
    assert!(e.starts_with("timeout"), "{e}");
    until_set(&mut h, RETRY_FIRST_MS * 6 / 5 + 20);
    let (_, _, v) = one_set(&h);
    assert_eq!(v, Value::Bool(false));
}

#[test]
fn a_retry_survives_a_clock_step() {
    for step_ms in [-300_000i64, 300_000] {
        let mut h = lobby();
        add_target(&mut h, "lobby", read_back(FAN)).unwrap();
        let (req, ..) = one_set(&h);
        h.reply(req, err(Status::Busy, "later"));
        assert_eq!(state(&h, "lobby/targets/t1"), text("retrying"));
        h.step_clock(step_ms);
        let waited = until_set(&mut h, 2 * RETRY_FIRST_MS);
        assert!(waited <= RETRY_FIRST_MS * 6 / 5 + 10, "{step_ms}: {waited}");
        assert!(stepped(&h.take_log()), "{step_ms}: the step is seen");
    }
}

fn stepped(log: &[Command]) -> bool {
    logged(log, "wall clock stepped")
}

#[test]
fn override_is_respected() {
    let mut h = lobby();
    add_target(&mut h, "lobby", read_back(FAN)).unwrap();
    h.confirm_all();
    h.advance_to(at("2026-10-29T08:00:00Z"));
    h.confirm_all();
    assert_eq!(state(&h, "lobby/targets/t1"), text("confirmed"));
    h.take_log();
    h.advance_to(at("2026-10-29T10:00:00Z"));
    // a person switched it off
    h.deliver(FAN, Value::Bool(false));
    assert_eq!(state(&h, "lobby/targets/t1"), text("override"));
    assert_eq!(
        outcome(&h, "o/lobby/t1"),
        Some(record_until(
            Value::Bool(true),
            "event:e1@2026-10-29T08:00:00Z",
            "override",
            "2026-10-29T17:00:00Z"
        ))
    );
    assert_eq!(
        h.subscribed(FAN),
        0,
        "nothing to watch until the next transition"
    );
    let log = h.take_log();
    assert!(logged(&log, "target lobby/t1 override"), "{log:?}");
    h.advance_to(at("2026-10-29T16:59:00Z"));
    assert!(sets_of(&h.take_log()).is_empty(), "the person wins");

    h.advance_to(at("2026-10-29T17:00:00Z"));
    assert_eq!(
        sets_of(&h.take_log()),
        vec![(FAN.to_owned(), Value::Bool(false))]
    );
    assert_eq!(h.subscribed(FAN), 1);
    h.confirm_all();
    assert_eq!(state(&h, "lobby/targets/t1"), text("confirmed"));
}

#[test]
fn burst_of_1000() {
    let mut h = started();
    for i in 0..1000 {
        let s = format!("s{i}");
        add_schedule(&mut h, &s);
        add_target(&mut h, &s, read_back(&format!("wy/s/downstream/plc/p{i}"))).unwrap();
        h.confirm_all();
    }
    h.take_log();
    h.max_cmds = 0;
    h.max_unreplied = 0;
    h.advance_to(at("2026-10-29T08:00:00Z"));
    let mut written = 0;
    loop {
        h.settle();
        let due = h.unreplied();
        if due.is_empty() {
            break;
        }
        assert!(due.len() <= MAX_INFLIGHT, "{}", due.len());
        for (id, key, v) in due {
            assert_eq!(v, Value::Bool(true));
            h.reply(id, Ok(Value::Null));
            h.deliver(&key, v);
            written += 1;
        }
    }
    assert_eq!(written, 1000);
    assert_eq!(h.max_unreplied, MAX_INFLIGHT, "the queue held the rest");
    assert!(h.max_cmds <= COMMANDS_PER_EVENT, "{}", h.max_cmds);
    for i in 0..1000 {
        assert_eq!(
            state(&h, &format!("s{i}/targets/t1")),
            text("confirmed"),
            "s{i}"
        );
    }
    let log = h.take_log();
    assert!(!logged(&log, "refused"), "no host refusal reaches the app");
    assert!(!logged(&log, "retrying"));
}

#[test]
fn restart_keeps_override_and_confirmed() {
    let mut h = started();
    let point = |s: &str| format!("wy/s/downstream/plc/{s}");
    for s in ["a", "b", "c", "d"] {
        add_schedule(&mut h, s);
        add_target(&mut h, s, read_back(&point(s))).unwrap();
    }
    h.confirm_all();
    h.advance_to(at("2026-10-29T08:00:00Z"));
    h.confirm_all();
    h.deliver(&point("b"), Value::Bool(false));
    assert_eq!(state(&h, "b/targets/t1"), text("override"));
    // c's record is for yesterday's window, d has none
    h.store_put(
        "o/c/t1",
        wyrm_core::codec::to_vec(&record(
            Value::Bool(true),
            "event:e1@2026-10-28T08:00:00Z",
            "confirmed",
        ))
        .unwrap(),
    );
    h.store_delete("o/d/t1");
    h.advance_to(at("2026-10-29T09:00:00Z"));
    h.take_log();

    let cmds = h.restart().unwrap();
    h.settle();
    let mut log = cmds;
    log.extend(h.take_log());
    assert!(sets_of(&log).is_empty(), "{:?}", sets_of(&log));
    assert_eq!(state(&h, "a/targets/t1"), text("confirmed"));
    assert_eq!(h.subscribed(&point("a")), 1, "override watch");
    assert_eq!(state(&h, "b/targets/t1"), text("override"));
    assert_eq!(h.subscribed(&point("b")), 0);
    assert_eq!(h.subscribed(&point("c")), 1);
    assert_eq!(h.subscribed(&point("d")), 1);

    // d already shows the value: confirmed without a write
    h.deliver(&point("d"), Value::Bool(true));
    assert_eq!(state(&h, "d/targets/t1"), text("confirmed"));
    // c: no sample within the wait, so it is written
    h.advance(FIRST_SAMPLE_MS - 10);
    assert!(h.unreplied().is_empty());
    h.advance(10);
    assert_eq!(
        sets_of(&h.take_log()),
        vec![(point("c"), Value::Bool(true))]
    );
    h.confirm_all();
    assert_eq!(state(&h, "c/targets/t1"), text("confirmed"));
    assert_eq!(state(&h, "a/targets/t1"), text("confirmed"));
    assert_eq!(state(&h, "b/targets/t1"), text("override"));

    // a person's change while the link was down is an override at the first sample
    h.deliver(&point("a"), Value::Bool(false));
    assert_eq!(state(&h, "a/targets/t1"), text("override"));
}

#[test]
fn disable_and_remove() {
    let mut h = lobby();
    add_target(&mut h, "lobby", read_back(FAN)).unwrap();
    h.confirm_all();
    h.invoke("lobby/targets/t1", "disable", Value::Null)
        .unwrap();
    assert_eq!(state(&h, "lobby/targets/t1"), text("disabled"));
    assert_eq!(h.subscribed(FAN), 0);
    h.take_log();
    h.advance_to(at("2026-10-29T08:00:00Z"));
    assert!(sets_of(&h.take_log()).is_empty());

    let (r, cmds) = h.invoke_cmds("lobby/targets/t1", "enable", Value::Null);
    r.unwrap();
    assert_eq!(sets_of(&cmds), vec![(FAN.to_owned(), Value::Bool(true))]);
    assert_eq!(state(&h, "lobby/targets/t1"), text("writing"));
    h.confirm_all();
    assert!(outcome(&h, "o/lobby/t1").is_some());

    h.invoke("lobby/targets/t1", "remove", Value::Null).unwrap();
    assert!(!h.has("lobby/targets/t1"));
    assert!(outcome(&h, "o/lobby/t1").is_none());
    assert_eq!(h.subscribed(FAN), 0);

    // ids are not reused; the schedule goes once its targets have gone (R20)
    let r = add_target(&mut h, "lobby", read_back(FAN)).unwrap();
    assert_eq!(r, map([("id", text("t2"))]));
    add_target(&mut h, "lobby", read_back(PUMP)).unwrap();
    h.confirm_all();
    assert!(outcome(&h, "o/lobby/t2").is_some());
    for t in ["t2", "t3"] {
        h.invoke(&format!("lobby/targets/{t}"), "remove", Value::Null)
            .unwrap();
    }
    h.invoke("lobby", "remove", Value::Null).unwrap();
    assert!(h.subs.is_empty(), "{:?}", h.subs);
    assert!(!h.has("lobby"));
    assert_eq!(h.store_keys(), vec!["index".to_owned()]);
}

fn export(h: &mut SimHost, sid: &str) -> serde_json::Value {
    let out = h.invoke(sid, "export", Value::Null).unwrap();
    let Value::Map(m) = out else { panic!() };
    let Some(Value::Str(json)) = m.get("json") else {
        panic!()
    };
    serde_json::from_str(json).unwrap()
}

fn import(h: &mut SimHost, json: &serde_json::Value) -> (Result<Value, AppError>, Vec<Command>) {
    h.invoke_as(
        &engineer("user:importer"),
        "",
        "import",
        map([("json", text(&json.to_string()))]),
    )
}

#[test]
fn import_with_targets_runs_target_checks() {
    let mut src = lobby();
    add_target(&mut src, "lobby", read_back(FAN)).unwrap();
    let json = export(&mut src, "lobby");
    assert_eq!(json["targets"][0]["point"], FAN);
    assert_eq!(json["targets"][0]["id"], "t1");

    let refused = |json: &serde_json::Value, setup: &dyn Fn(&mut SimHost)| {
        let mut h = started();
        setup(&mut h);
        let keys = h.store_keys();
        let subs = h.subs.clone();
        let (r, cmds) = import(&mut h, json);
        let e = r.expect_err("refused");
        assert!(
            !cmds.iter().any(|c| matches!(
                c,
                Command::StorePut(..) | Command::DeclareNode(..) | Command::Set(..)
            )),
            "{cmds:?}"
        );
        assert_eq!(h.store_keys(), keys, "nothing saved");
        assert_eq!(h.subs, subs, "no subscription left");
        assert!(!h.has("lobby"));
        e
    };

    // outside the site
    let mut outside = json.clone();
    outside["targets"][0]["point"] = "wy/other/downstream/plc/fan".into();
    let e = refused(&outside, &|_| {});
    assert_eq!(e.status, Status::PermissionDenied, "{e}");

    // a point another schedule writes
    let e = refused(&json, &|h| {
        add_schedule(h, "hall");
        add_target(h, "hall", read_back(FAN)).unwrap();
    });
    assert_eq!(e.status, Status::InvalidParameter);
    assert!(e.msg.contains("written by hall/t1"), "{e}");

    // the same point twice in the import
    let mut twice = json.clone();
    let mut t2 = json["targets"][0].clone();
    t2["id"] = "t2".into();
    twice["targets"].as_array_mut().unwrap().push(t2);
    let e = refused(&twice, &|_| {});
    assert_eq!(e.status, Status::InvalidParameter);
    assert!(e.msg.contains("written by lobby/t1"), "{e}");

    // 21 targets
    let mut many = json.clone();
    let list = many["targets"].as_array_mut().unwrap();
    list.clear();
    for i in 1..=21 {
        let mut t = json["targets"][0].clone();
        t["id"] = format!("t{i}").into();
        t["point"] = format!("wy/s/downstream/plc/p{i}").into();
        list.push(t);
    }
    many["next_target"] = 22.into();
    let e = refused(&many, &|_| {});
    assert_eq!(e.status, Status::ResourceExhausted);
    assert!(e.msg.contains("20 targets"), "{e}");

    // a bad target field names it
    let mut bad = json.clone();
    bad["targets"][0]["confirm"] = "maybe".into();
    let e = refused(&bad, &|_| {});
    assert_eq!(e.status, Status::InvalidParameter);
    assert!(e.msg.contains("targets[0].confirm"), "{e}");

    // a valid one
    let mut h = started();
    let (r, _) = import(&mut h, &json);
    assert_eq!(r.unwrap(), map([("id", text("lobby"))]));
    assert_eq!(
        h.attr("lobby/targets/t1", "created_by"),
        text("user:importer")
    );
    assert_eq!(h.subscribed(FAN), 1);
    let (_, key, v) = one_set(&h);
    assert_eq!((key.as_str(), v), (FAN, Value::Bool(false)));
    h.confirm_all();
    // the next id goes on from the export
    let r = add_target(&mut h, "lobby", read_back(PUMP)).unwrap();
    assert_eq!(r, map([("id", text("t2"))]));

    // overwrite: the replaced schedule's own points are free
    let (r, _) = h.invoke_as(
        &engineer(""),
        "",
        "import",
        map([
            ("json", text(&json.to_string())),
            ("overwrite", Value::Bool(true)),
        ]),
    );
    r.unwrap();
    assert!(!h.has("lobby/targets/t2"));
    assert!(
        outcome(&h, "o/lobby/t1").is_none(),
        "the old record is gone"
    );
    assert_eq!(h.subscribed(FAN), 1);
    assert_eq!(h.subscribed(PUMP), 0);
}

#[test]
fn target_edit_rechecks_the_point() {
    let mut h = started();
    add_schedule(&mut h, "lobby");
    add_schedule(&mut h, "hall");
    add_target(&mut h, "lobby", read_back(FAN)).unwrap();
    add_target(&mut h, "hall", read_back(PUMP)).unwrap();
    h.confirm_all();
    let (r, cmds) = h.invoke_cmds("lobby/targets/t1", "edit", map([("point", text(PUMP))]));
    let (st, msg) = status(r);
    assert_eq!(st, Status::InvalidParameter);
    assert!(msg.contains("written by hall/t1"), "{msg}");
    assert!(cmds.is_empty(), "{cmds:?}");

    let (r, cmds) = h.invoke_cmds("lobby/targets/t1", "edit", map([("point", text(FREE))]));
    r.unwrap();
    assert_eq!(subscribes(&cmds, FREE), 1);
    assert_eq!(unsubscribes(&cmds), 1);
    assert_eq!(h.subscribed(FAN), 0);
    assert_eq!(h.subscribed(FREE), 1);
    assert_eq!(sets_of(&cmds), vec![(FREE.to_owned(), Value::Bool(false))]);
    assert_eq!(h.attr("lobby/targets/t1", "point"), text(FREE));
    assert!(
        outcome(&h, "o/lobby/t1").is_none(),
        "the record was for the old point"
    );
    h.confirm_all();
    assert_eq!(state(&h, "lobby/targets/t1"), text("confirmed"));

    // the edit is saved
    h.restart().unwrap();
    h.settle();
    assert_eq!(h.attr("lobby/targets/t1", "point"), text(FREE));
    assert_eq!(state(&h, "lobby/targets/t1"), text("confirmed"));

    // a free point is not taken by a refused edit of another field
    let (st, _) = status(h.invoke(
        "lobby/targets/t1",
        "edit",
        map([("confirm", confirm("feedback"))]),
    ));
    assert_eq!(st, Status::InvalidParameter);
    assert_eq!(h.attr("lobby/targets/t1", "confirm"), text("read_back"));
}

#[test]
fn shared_subscription() {
    let mut h = started();
    add_schedule(&mut h, "lobby");
    add_schedule(&mut h, "hall");
    let fb = |point: &str| {
        map([
            ("point", text(point)),
            ("confirm", confirm("feedback")),
            ("feedback", text(FAN_STATUS)),
        ])
    };
    h.take_log();
    add_target(&mut h, "lobby", fb(FAN)).unwrap();
    add_target(&mut h, "hall", fb(PUMP)).unwrap();
    assert_eq!(subscribes(&h.take_log(), FAN_STATUS), 1);
    assert_eq!(h.subscribed(FAN_STATUS), 1);
    // one sample confirms both
    for (id, ..) in h.unreplied() {
        h.reply(id, Ok(Value::Null));
    }
    h.deliver(FAN_STATUS, Value::Bool(false));
    assert_eq!(state(&h, "lobby/targets/t1"), text("confirmed"));
    assert_eq!(state(&h, "hall/targets/t1"), text("confirmed"));

    h.invoke("lobby/targets/t1", "remove", Value::Null).unwrap();
    assert_eq!(h.subscribed(FAN_STATUS), 1);
    h.invoke("hall/targets/t1", "remove", Value::Null).unwrap();
    assert_eq!(h.subscribed(FAN_STATUS), 0);
}

#[test]
fn a_stale_default_record_is_not_taken_for_now() {
    // confirmed for the default at 07:00; the device is offline from 08:00
    let mut h = lobby();
    add_target(&mut h, "lobby", read_back(FAN)).unwrap();
    h.confirm_all();
    assert_eq!(
        outcome(&h, "o/lobby/t1"),
        Some(record_until(
            Value::Bool(false),
            "default",
            "confirmed",
            "2026-10-29T08:00:00Z"
        ))
    );
    h.advance_to(at("2026-10-29T08:00:00Z"));
    let fail_all = |h: &mut SimHost| {
        for (id, ..) in h.unreplied() {
            h.reply(id, err(Status::Timeout, "offline"));
        }
    };
    fail_all(&mut h);
    while h.now_us() < at("2026-10-29T17:00:00Z") {
        h.advance(RETRY_CAP_MS);
        fail_all(&mut h);
    }
    // the default again: the 07:00 record is not for this time of it
    assert!(outcome(&h, "o/lobby/t1").is_none());
    fail_all(&mut h);
    h.restart().unwrap();
    h.settle();
    h.take_log();
    assert_eq!(state(&h, "lobby/targets/t1"), text("pending"));
    // the device is back, still on: written, not taken for an override
    h.deliver(FAN, Value::Bool(true));
    assert_eq!(
        sets_of(&h.take_log()),
        vec![(FAN.to_owned(), Value::Bool(false))]
    );
}

#[test]
fn enable_rechecks_the_subscription_bound() {
    // 50 schedules × 20 read_back targets = 1 000 keys, the bound
    let mut h = started();
    for s in 0..50 {
        let sid = format!("s{s}");
        h.invoke(
            "",
            "add_schedule",
            map([("id", text(&sid)), ("default", Value::Bool(false))]),
        )
        .unwrap();
        for t in 0..20 {
            let p = format!("wy/s/downstream/plc/p{s}_{t}");
            add_target(&mut h, &sid, read_back(&p)).unwrap();
        }
    }
    assert_eq!(h.subs.len(), MAX_SUBS);
    // off, its key frees a slot that a new target takes
    h.invoke("s0/targets/t1", "disable", Value::Null).unwrap();
    assert_eq!(h.subs.len(), MAX_SUBS - 1);
    add_schedule(&mut h, "extra");
    add_target(&mut h, "extra", read_back(FREE)).unwrap();
    assert_eq!(h.subs.len(), MAX_SUBS);
    let (r, cmds) = h.invoke_cmds("s0/targets/t1", "enable", Value::Null);
    let (st, msg) = status(r);
    assert_eq!(st, Status::ResourceExhausted);
    assert!(msg.contains("1000 subscriptions"), "{msg}");
    assert!(cmds.is_empty(), "{cmds:?}");
    assert_eq!(state(&h, "s0/targets/t1"), text("disabled"));
    // with room again it turns on
    h.invoke("extra/targets/t1", "remove", Value::Null).unwrap();
    h.invoke("s0/targets/t1", "enable", Value::Null).unwrap();
    // queued: 50 writes are in flight
    assert_eq!(state(&h, "s0/targets/t1"), text("pending"));
    assert_eq!(h.subs.len(), MAX_SUBS);
}

#[test]
fn target_ids_never_repeat() {
    let mut src = lobby();
    add_target(&mut src, "lobby", read_back(FAN)).unwrap();
    let json = export(&mut src, "lobby");

    // a next_target that does not fit, or an id that leaves no id after it
    let mut big = json.clone();
    big["next_target"] = 4_294_967_296u64.into();
    let mut h = started();
    let e = import(&mut h, &big).0.expect_err("refused");
    assert_eq!(e.status, Status::InvalidParameter);
    assert!(e.msg.contains("next_target"), "{e}");
    let mut top = json.clone();
    top["targets"][0]["id"] = "t4294967295".into();
    let e = import(&mut h, &top).0.expect_err("refused");
    assert_eq!(e.status, Status::InvalidParameter);
    assert!(e.msg.contains("targets[0].id"), "{e}");
    assert!(!h.has("lobby"));

    // the last number: no id is left for a new target
    let mut last = json.clone();
    last["next_target"] = u64::from(u32::MAX).into();
    import(&mut h, &last).0.unwrap();
    let (r, cmds) = h.invoke_cmds("lobby", "add_target", read_back(PUMP));
    let (st, msg) = status(r);
    assert_eq!(st, Status::ResourceExhausted);
    assert!(msg.contains("no target ids left"), "{msg}");
    assert!(cmds.is_empty(), "{cmds:?}");
}

#[test]
fn one_write_in_flight_per_target() {
    let mut h = lobby();
    add_target(&mut h, "lobby", read_back(FAN)).unwrap();
    h.confirm_all();
    h.set("lobby/default", Value::Bool(true)).unwrap();
    let (first, _, v) = one_set(&h);
    assert_eq!(v, Value::Bool(true));
    // a newer transition before the reply: the newer write waits for it
    h.set("lobby/default", Value::Bool(false)).unwrap();
    h.settle();
    assert_eq!(h.unreplied().len(), 1, "{:?}", h.unreplied());
    let log = h.reply(first, Ok(Value::Null));
    assert_eq!(sets_of(&log), vec![(FAN.to_owned(), Value::Bool(false))]);
    assert_eq!(state(&h, "lobby/targets/t1"), text("writing"));
    let (req, ..) = one_set(&h);
    h.reply(req, Ok(Value::Null));
    h.deliver(FAN, Value::Bool(false));
    assert_eq!(state(&h, "lobby/targets/t1"), text("confirmed"));
    assert_eq!(
        outcome(&h, "o/lobby/t1"),
        Some(record_until(
            Value::Bool(false),
            "default",
            "confirmed",
            "2026-10-29T08:00:00Z"
        ))
    );
}

#[test]
fn a_sample_that_moved_away_does_not_confirm() {
    let mut h = lobby();
    add_target(&mut h, "lobby", read_back(FAN)).unwrap();
    h.confirm_all();
    h.advance_to(at("2026-10-29T08:00:00Z"));
    let (req, _, v) = one_set(&h);
    assert_eq!(v, Value::Bool(true));
    // the value shows, then goes, before the reply
    h.deliver(FAN, Value::Bool(true));
    h.deliver(FAN, Value::Bool(false));
    h.reply(req, Ok(Value::Null));
    assert_eq!(state(&h, "lobby/targets/t1"), text("writing"));
    assert!(outcome(&h, "o/lobby/t1").is_none(), "no record");
}

#[test]
fn a_record_does_not_survive_a_later_transition() {
    // 07:00 the default confirmed; from 08:00 the device is offline
    let mut h = lobby();
    add_target(&mut h, "lobby", read_back(FAN)).unwrap();
    h.confirm_all();
    h.advance_to(at("2026-10-29T08:00:00Z"));
    assert!(
        outcome(&h, "o/lobby/t1").is_none(),
        "the 07:00 record is gone"
    );
    let fail_all = |h: &mut SimHost| {
        for (id, ..) in h.unreplied() {
            h.reply(id, err(Status::Timeout, "offline"));
        }
    };
    fail_all(&mut h);
    while h.now_us() < at("2026-10-29T12:00:00Z") {
        h.advance(RETRY_CAP_MS);
        fail_all(&mut h);
    }
    // down from 12:00 to 18:00: the link sees the default again only at start
    h.step_clock(6 * 3_600_000);
    h.restart().unwrap();
    h.settle();
    h.take_log();
    assert_eq!(state(&h, "lobby/targets/t1"), text("pending"));
    // the device is back, still on: written, not taken for an override
    h.deliver(FAN, Value::Bool(true));
    assert_eq!(
        sets_of(&h.take_log()),
        vec![(FAN.to_owned(), Value::Bool(false))]
    );
}

#[test]
fn a_record_from_before_a_disabled_start_does_not_pass() {
    // 07:00 the default confirmed; the schedule is off across a restart
    let mut h = lobby();
    add_target(&mut h, "lobby", read_back(FAN)).unwrap();
    h.confirm_all();
    assert!(outcome(&h, "o/lobby/t1").is_some());
    h.set("lobby/enabled", Value::Bool(false)).unwrap();
    h.restart().unwrap();
    h.settle();
    assert_eq!(state(&h, "lobby/targets/t1"), text("pending"));
    // turned on: a transition writes the default, and that write fails
    h.take_log();
    h.set("lobby/enabled", Value::Bool(true)).unwrap();
    let (req, _, v) = one_set(&h);
    assert_eq!(v, Value::Bool(false));
    assert!(
        outcome(&h, "o/lobby/t1").is_none(),
        "the 07:00 record is gone"
    );
    h.reply(req, err(Status::Timeout, "offline"));
    h.restart().unwrap();
    h.settle();
    assert_eq!(state(&h, "lobby/targets/t1"), text("pending"));
    h.take_log();
    h.advance(FIRST_SAMPLE_MS);
    assert_eq!(
        sets_of(&h.take_log()),
        vec![(FAN.to_owned(), Value::Bool(false))]
    );
}

#[test]
fn a_reply_to_a_removed_target_is_ignored() {
    let mut h = lobby();
    add_target(&mut h, "lobby", read_back(FAN)).unwrap();
    h.confirm_all();
    h.set("lobby/default", Value::Bool(true)).unwrap();
    let (w1, ..) = one_set(&h);
    // the schedule goes and comes back with a target of the same id on the same point
    h.invoke("lobby/targets/t1", "remove", Value::Null).unwrap();
    h.invoke("lobby", "remove", Value::Null).unwrap();
    add_schedule(&mut h, "lobby");
    let r = add_target(&mut h, "lobby", read_back(FAN)).unwrap();
    assert_eq!(r, map([("id", text("t1"))]));
    let due = h.unreplied();
    assert_eq!(due.len(), 2, "{due:?}");
    let w2 = due.iter().find(|(id, ..)| *id != w1).unwrap().0;
    // the old write's reply belongs to the removed target
    h.reply(w1, Ok(Value::Null));
    assert_eq!(state(&h, "lobby/targets/t1"), text("writing"));
    h.set("lobby/default", Value::Bool(true)).unwrap();
    h.settle();
    assert_eq!(
        h.unreplied().iter().map(|(id, ..)| *id).collect::<Vec<_>>(),
        vec![w2],
        "no second write while W2 waits"
    );
    let log = h.reply(w2, Ok(Value::Null));
    assert_eq!(sets_of(&log), vec![(FAN.to_owned(), Value::Bool(true))]);
}

/// T4: a sample that is not good says nothing about the point; the value before it must not
/// confirm a later write.
#[test]
fn a_bad_sample_forgets_the_last_value() {
    let mut h = lobby();
    // both states write 1: the 08:00 write equals the value the point showed
    let same = map([("true", Value::UInt(1)), ("false", Value::UInt(1))]);
    let args = map([
        ("point", text(FAN)),
        ("confirm", confirm("read_back")),
        ("map", same),
    ]);
    add_target(&mut h, "lobby", args).unwrap();
    h.confirm_all();
    assert_eq!(state(&h, "lobby/targets/t1"), text("confirmed"));
    // the device goes offline: its link publishes the last value as bad
    h.deliver_q(FAN, Value::UInt(1), wyrm_core::Quality::Bad);
    h.advance_to(at("2026-10-29T08:00:00Z"));
    let (req, _, v) = one_set(&h);
    assert_eq!(v, Value::UInt(1));
    h.reply(req, Ok(Value::Null));
    assert_eq!(
        state(&h, "lobby/targets/t1"),
        text("writing"),
        "the bad sample does not confirm"
    );
    // a good sample does
    h.deliver(FAN, Value::UInt(1));
    assert_eq!(state(&h, "lobby/targets/t1"), text("confirmed"));
}

/// T2a: NaN and infinity are no value to write: refused in `map`, `feedback_map`, `default`
/// and event values; nothing is saved.
#[test]
fn non_finite_values_are_refused() {
    let mut h = lobby();
    let before = h.store_get("s/lobby");
    for (k, bad) in [
        ("map", Value::Float(f64::NAN)),
        ("map", Value::Array(vec![Value::Float(f64::INFINITY)])),
        ("feedback_map", Value::Float(f64::NEG_INFINITY)),
    ] {
        let mut args = map([
            ("point", text(FAN)),
            ("confirm", confirm("feedback")),
            ("feedback", text(FAN_STATUS)),
        ]);
        if let Value::Map(m) = &mut args {
            m.insert(k.to_owned(), map([("true", bad.clone())]));
        }
        let (st, msg) = status(add_target(&mut h, "lobby", args));
        assert_eq!(st, Status::InvalidParameter, "{k} {bad:?}");
        assert!(msg.starts_with(&format!("{k}: ")), "{msg}");
        assert!(msg.contains("finite"), "{msg}");
    }
    assert!(!h.has("lobby/targets/t1"));
    assert!(h.subs.is_empty(), "{:?}", h.subs);

    let e = h.set("lobby/default", Value::Float(f64::NAN)).unwrap_err();
    assert_eq!(e.status, Status::InvalidParameter);
    assert!(e.msg.starts_with("default: "), "{}", e.msg);
    let (st, msg) = status(h.invoke(
        "lobby",
        "edit",
        map([("default", Value::Float(f64::INFINITY))]),
    ));
    assert_eq!(
        (st, msg.starts_with("default: ")),
        (Status::InvalidParameter, true),
        "{msg}"
    );
    let mut ev = daily(Value::Float(f64::NAN));
    if let Value::Map(m) = &mut ev {
        m.remove("recurrence");
    }
    let (st, msg) = status(h.invoke("lobby", "add_event", ev));
    assert_eq!(
        (st, msg.starts_with("value: ")),
        (Status::InvalidParameter, true),
        "{msg}"
    );
    let (st, _) = status(h.invoke(
        "",
        "add_schedule",
        map([("id", text("x")), ("default", Value::Float(f64::NAN))]),
    ));
    assert_eq!(st, Status::InvalidParameter);
    assert!(!h.has("x"));
    assert_eq!(h.store_get("s/lobby"), before, "nothing saved");
    assert_eq!(h.value("lobby/default"), Some(Value::Bool(false)));
}

/// R20: targets are configuration (ruling 6), so `remove` (level write) does not drop them:
/// a schedule with targets is refused, and nothing changes.
#[test]
fn remove_refuses_while_targets_exist() {
    let mut h = lobby();
    add_target(&mut h, "lobby", read_back(FAN)).unwrap();
    h.confirm_all();
    let keys = h.store_keys();
    let nodes: Vec<String> = h.nodes.keys().cloned().collect();
    let subs = h.subs.clone();
    let (st, msg) = status(h.invoke("lobby", "remove", Value::Null));
    assert_eq!(st, Status::InvalidParameter);
    assert!(msg.contains("remove its targets first"), "{msg}");
    assert_eq!(h.store_keys(), keys);
    assert_eq!(h.nodes.keys().cloned().collect::<Vec<_>>(), nodes);
    assert_eq!(h.subs, subs);
    assert_eq!(state(&h, "lobby/targets/t1"), text("confirmed"));
    // the target goes first (config), then the schedule (write)
    h.invoke("lobby/targets/t1", "remove", Value::Null).unwrap();
    h.invoke("lobby", "remove", Value::Null).unwrap();
    assert!(!h.has("lobby"));
    assert_eq!(h.store_keys(), vec!["index".to_owned()]);
}

const HEAT: &str = "wy/s/downstream/plc/heat";

/// R17: a moment that fired and is still the state the schedule holds survives a restart
/// (`h/<s>`); it is not replayed: the restart only keeps what was already written.
#[test]
fn a_held_moment_survives_a_restart() {
    let mut h = SimHost::new(at("2026-10-29T05:00:00Z"));
    h.start(Value::Null).unwrap();
    h.settle();
    h.invoke(
        "",
        "add_schedule",
        map([("id", text("heat")), ("default", Value::UInt(17))]),
    )
    .unwrap();
    // 06:00 a moment gives 21; 12:00–13:00 a window gives 25
    for (v, start, end) in [
        (21, "2026-10-29T06:00", "2026-10-29T06:00"),
        (25, "2026-10-29T12:00", "2026-10-29T13:00"),
    ] {
        let ev = map([
            ("value", Value::UInt(v)),
            ("start", text(start)),
            ("end", text(end)),
        ]);
        h.invoke("heat", "add_event", ev).unwrap();
    }
    add_target(&mut h, "heat", read_back(HEAT)).unwrap();
    h.confirm_all();
    assert!(h.store_get("h/heat").is_none(), "no moment held yet");
    h.advance_to(at("2026-10-29T06:00:00Z"));
    h.confirm_all();
    assert_eq!(h.value("heat/current"), Some(Value::UInt(21)));
    assert_eq!(
        outcome(&h, "o/heat/t1"),
        Some(record_until(
            Value::UInt(21),
            "moment:e1@2026-10-29T06:00:00Z",
            "confirmed",
            "2026-10-29T12:00:00Z"
        ))
    );
    let held = decode(&h.store_get("h/heat").expect("the moment is held"));
    assert_eq!(
        held,
        map([
            ("event", text("e1")),
            ("at", Value::UInt(at("2026-10-29T06:00:00Z"))),
            ("value", Value::UInt(21)),
        ])
    );

    // an ACL rebuild at 10:00 restarts the link
    h.advance_to(at("2026-10-29T10:00:00Z"));
    h.take_log();
    h.restart().unwrap();
    h.settle();
    h.advance(FIRST_SAMPLE_MS + 1_000);
    assert!(sets_of(&h.take_log()).is_empty(), "nothing written");
    assert_eq!(h.value("heat/current"), Some(Value::UInt(21)));
    assert_eq!(h.attr("heat", "source"), text("e1"));
    assert_eq!(h.attr("heat", "next_time"), text("2026-10-29T12:00:00Z"));
    assert_eq!(state(&h, "heat/targets/t1"), text("confirmed"));

    // the next transition still fires, and replaces the held moment
    h.advance_to(at("2026-10-29T12:00:00Z"));
    assert_eq!(
        sets_of(&h.take_log()),
        vec![(HEAT.to_owned(), Value::UInt(25))]
    );
    assert!(h.store_get("h/heat").is_none(), "the window replaced it");
    h.confirm_all();
    h.advance_to(at("2026-10-29T13:30:00Z"));
    h.confirm_all();
    h.restart().unwrap();
    h.settle();
    assert_eq!(h.value("heat/current"), Some(Value::UInt(17)));
    assert_eq!(h.attr("heat", "source"), text("default"));
}

/// R17: a held moment whose next transition is further away than the horizon (366 days) is
/// still dropped on a restart after that transition, and kept on a restart before it.
#[test]
fn a_held_moment_ends_at_a_transition_past_the_horizon() {
    for (gap_days, held) in [(380, true), (410, false)] {
        let mut h = SimHost::new(at("2026-10-29T05:00:00Z"));
        h.start(Value::Null).unwrap();
        h.settle();
        h.invoke(
            "",
            "add_schedule",
            map([("id", text("heat")), ("default", Value::UInt(17))]),
        )
        .unwrap();
        // a moment at 06:00 gives 21; the next window, 400 days later, gives 25
        for (v, start, end) in [
            (21, "2026-10-29T06:00", "2026-10-29T06:00"),
            (25, "2027-12-03T12:00", "2027-12-03T13:00"),
        ] {
            let ev = map([
                ("value", Value::UInt(v)),
                ("start", text(start)),
                ("end", text(end)),
            ]);
            h.invoke("heat", "add_event", ev).unwrap();
        }
        h.advance_to(at("2026-10-29T06:00:00Z"));
        assert_eq!(h.value("heat/current"), Some(Value::UInt(21)));
        assert!(h.store_get("h/heat").is_some(), "the moment is held");

        // the link is down from here, and starts again `gap_days` later
        h.step_clock(gap_days * 86_400_000);
        h.restart().unwrap();
        h.settle();
        let (v, source) = if held { (21, "e1") } else { (17, "default") };
        assert_eq!(
            h.value("heat/current"),
            Some(Value::UInt(v)),
            "{gap_days} days"
        );
        assert_eq!(h.attr("heat", "source"), text(source), "{gap_days} days");
    }
}

/// R19: a record holds only until the next transition after its state. An override of the
/// default at 07:00 with the link down from 07:30 to 18:00 (across the 08:00–17:00 window)
/// does not pass for the default of 18:00; a record of an older store (no `valid_until`) is
/// stale too.
#[test]
fn a_record_is_stale_after_its_next_transition() {
    let mut h = lobby();
    add_target(&mut h, "lobby", read_back(FAN)).unwrap();
    add_target(&mut h, "lobby", read_back(PUMP)).unwrap();
    h.confirm_all();
    h.deliver(FAN, Value::Bool(true));
    assert_eq!(state(&h, "lobby/targets/t1"), text("override"));
    assert_eq!(
        outcome(&h, "o/lobby/t1"),
        Some(record_until(
            Value::Bool(false),
            "default",
            "override",
            "2026-10-29T08:00:00Z"
        ))
    );
    // PUMP's record as an older store wrote it
    h.store_put(
        "o/lobby/t2",
        wyrm_core::codec::to_vec(&record(Value::Bool(false), "default", "override")).unwrap(),
    );
    h.advance_to(at("2026-10-29T07:30:00Z"));
    // down from 07:30 to 18:00
    h.step_clock(10 * 3_600_000 + 1_800_000);
    h.restart().unwrap();
    h.settle();
    h.take_log();
    assert_eq!(state(&h, "lobby/targets/t1"), text("pending"));
    assert_eq!(state(&h, "lobby/targets/t2"), text("pending"));
    // the device still shows the hand value: written
    h.deliver(FAN, Value::Bool(true));
    h.deliver(PUMP, Value::Bool(true));
    let mut sets = sets_of(&h.take_log());
    sets.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        sets,
        vec![
            (FAN.to_owned(), Value::Bool(false)),
            (PUMP.to_owned(), Value::Bool(false)),
        ]
    );
}

/// R19: an edit that moves the next transition while the state stays keeps the records true
/// to it.
#[test]
fn an_edit_moves_a_records_validity() {
    let mut h = lobby();
    add_target(&mut h, "lobby", read_back(FAN)).unwrap();
    h.confirm_all();
    h.deliver(FAN, Value::Bool(true));
    assert_eq!(state(&h, "lobby/targets/t1"), text("override"));
    // the window now begins at 07:40: the default holds until then
    h.invoke(
        "lobby/events/e1",
        "edit",
        map([("start", text("2026-10-29T07:40"))]),
    )
    .unwrap();
    assert_eq!(state(&h, "lobby/targets/t1"), text("override"));
    assert_eq!(
        outcome(&h, "o/lobby/t1"),
        Some(record_until(
            Value::Bool(false),
            "default",
            "override",
            "2026-10-29T07:40:00Z"
        ))
    );
}
