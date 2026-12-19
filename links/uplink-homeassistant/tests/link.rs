//! Home Assistant upstreams (ADR 0070) against the fake MQTT broker: discovery configs from the
//! points' meta, retained values, availability, Home Assistant's birth, meta changes and
//! removals, and commands only where they may go.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use wyrm_core::meta::Writable;
use wyrm_core::{NodeMeta, Perm, TypeCode, Value};
use wyrm_link_api::Who;
use wyrm_link_uplink_homeassistant::ha::unique_id;
use wyrm_link_uplink_homeassistant::HomeAssistant;
use wyrm_uplink::testkit::{engineer, map, s, Broker};

type SimHost = wyrm_uplink::testkit::SimHost<HomeAssistant>;

const D0: &str = "wy/s/downstream/mock/d0/temp";
const D1: &str = "wy/s/downstream/mock/d1/temp";
const MODE: &str = "wy/s/downstream/mock/d2/mode";
const AVAIL: &str = "wyrm/s/downstream/uplink/ha/availability";

fn json(p: &[u8]) -> serde_json::Value {
    serde_json::from_slice(p).unwrap_or_else(|_| panic!("not JSON: {}", String::from_utf8_lossy(p)))
}

fn config(kind: &str, key: &str) -> String {
    format!("homeassistant/{kind}/{}/config", unique_id(key))
}

/// A site with a read-only temperature, a writable setpoint and a writable enum mode.
fn site(port: u16) -> SimHost {
    let mut h = SimHost::new(port).with_mock(2);
    h.values.insert(MODE.into(), Value::UInt(1));
    h.metas.insert(
        D0.into(),
        NodeMeta::leaf(TypeCode::Number)
            .unit("°C")
            .display("Supply"),
    );
    h.metas.insert(
        D1.into(),
        NodeMeta::leaf(TypeCode::Number)
            .unit("°C")
            .writable(Writable::Write)
            .cfg("min", 5u64)
            .cfg("max", 30u64),
    );
    h.metas.insert(
        MODE.into(),
        NodeMeta::leaf(TypeCode::Enum)
            .enum_values(["auto", "manual"])
            .writable(Writable::Write),
    );
    h.start();
    h
}

fn add(h: &mut SimHost, port: u16, commands: bool) {
    h.invoke(
        "",
        "add_upstream",
        map(&[
            ("name", s("ha")),
            ("url", s(&format!("mqtt://127.0.0.1:{port}"))),
            ("select", s("wy/s/downstream/mock")),
            ("flush_ms", Value::UInt(100)),
            ("commands", Value::Bool(commands)),
        ]),
    )
    .expect("add");
}

fn count(h: &SimHost, leaf: &str) -> u64 {
    match h.leaf("ha", leaf) {
        Value::UInt(n) => n,
        _ => 0,
    }
}

#[test]
fn points_announce_themselves_and_follow_their_meta() {
    let broker = Broker::start();
    let mut h = site(broker.port);
    add(&mut h, broker.port, false);
    h.until("connected", |h| h.status("ha") == "connected");
    h.until("3 entities", |h| count(h, "entities") == 3);
    // the will: offline, retained; online once connected
    let c = broker.seen().connects[0].clone();
    assert_eq!(c.will_topic.as_deref(), Some(AVAIL));
    assert_eq!(c.will_payload, b"offline");
    h.until("online", |_| {
        broker.last(AVAIL).as_deref() == Some(b"online".as_slice())
    });
    // commands off: sensors only
    h.until("configs", |_| {
        broker.last(&config("sensor", MODE)).is_some()
    });
    let d0 = json(&broker.last(&config("sensor", D0)).unwrap());
    assert_eq!(d0["name"], "Supply");
    assert_eq!(d0["unit_of_measurement"], "°C");
    assert_eq!(d0["state_topic"], "wyrm/s/downstream/mock/d0/temp");
    assert_eq!(d0["availability"][0]["topic"], AVAIL);
    assert_eq!(d0["device"]["name"], "mock");
    assert!(d0.get("command_topic").is_none());
    let mode = json(&broker.last(&config("sensor", MODE)).unwrap());
    assert_eq!(mode["device_class"], "enum");
    assert!(broker.last(&config("number", D1)).is_none());
    // values retained, an enum by its option's name
    h.until("states", |_| {
        broker.last("wyrm/s/downstream/mock/d2/mode").is_some()
    });
    assert_eq!(
        json(&broker.last("wyrm/s/downstream/mock/d2/mode").unwrap())["v"],
        "manual"
    );
    assert!(
        broker
            .seen()
            .publishes
            .iter()
            .filter(|(t, ..)| t.starts_with("wyrm/s/downstream/mock")
                || t.starts_with("homeassistant/"))
            .all(|(.., r)| *r)
    );
    // Home Assistant restarts: every config again
    let before = broker.publishes(&config("sensor", D0)).len();
    broker.send("homeassistant/status", b"online", false);
    h.put_value(D0, Value::Float(20.5));
    h.until("announced again", |_| {
        broker.publishes(&config("sensor", D0)).len() > before
    });
    // a changed meta is announced again; a point that goes is cleared
    h.put_meta(D0, NodeMeta::leaf(TypeCode::Number).unit("K"));
    h.until("new unit", |_| {
        broker
            .last(&config("sensor", D0))
            .is_some_and(|p| json(&p)["unit_of_measurement"] == "K")
    });
    h.remove_meta(D1);
    h.until("cleared", |_| {
        broker.last(&config("sensor", D1)).as_deref() == Some(b"".as_slice())
    });
    h.until("2 entities", |h| count(h, "entities") == 2);
    // a point the meta has no entity for (a map) is sent, never announced
    h.metas.insert(
        "wy/s/downstream/mock/d3/raw".into(),
        NodeMeta::leaf(TypeCode::Map),
    );
    h.put_value("wy/s/downstream/mock/d3/raw", map(&[("a", Value::UInt(1))]));
    h.until("sent", |_| {
        broker.last("wyrm/s/downstream/mock/d3/raw").is_some()
    });
    h.advance_ms(500);
    assert_eq!(count(&h, "entities"), 2);
    // removed: its configs cleared, offline
    h.invoke("ha", "remove", Value::Null).expect("remove");
    h.until("all cleared", |_| {
        broker.last(&config("sensor", D0)).as_deref() == Some(b"".as_slice())
            && broker.last(&config("sensor", MODE)).as_deref() == Some(b"".as_slice())
    });
    assert_eq!(broker.last(AVAIL).as_deref(), Some(b"offline".as_slice()));
    assert!(h.lists.is_empty(), "no Home Assistant upstream: no list");
}

#[test]
fn commands_go_only_where_they_may() {
    let broker = Broker::start();
    let mut h = site(broker.port);
    add(&mut h, broker.port, true);
    h.until("connected", |h| h.status("ha") == "connected");
    h.until("entities", |_| {
        broker.last(&config("number", D1)).is_some()
            && broker.last(&config("select", MODE)).is_some()
    });
    let n = json(&broker.last(&config("number", D1)).unwrap());
    assert_eq!(n["command_topic"], "wyrm/~set/s/downstream/mock/d1/temp");
    assert_eq!(
        (n["min"].as_f64(), n["max"].as_f64()),
        (Some(5.0), Some(30.0))
    );
    // the read-only point stays a sensor
    assert!(broker.last(&config("sensor", D0)).is_some());
    // a number and an option name become the point's values
    broker.send("wyrm/~set/s/downstream/mock/d1/temp", b"21.5", false);
    broker.send("wyrm/~set/s/downstream/mock/d2/mode", b"auto", false);
    h.put_value(D0, Value::Float(1.0));
    h.until("two sets", |h| h.sets.len() == 2);
    assert_eq!(h.sets[0], (D1.to_owned(), Value::Float(21.5)));
    assert_eq!(h.sets[1], (MODE.to_owned(), Value::UInt(0)));
    h.until("counted", |h| count(h, "commands") == 2);
    // refused here: a sensor, a retained command, a bad payload, another site, an option
    // that is none, the uplink's own node
    for (topic, payload, retain) in [
        ("wyrm/~set/s/downstream/mock/d0/temp", "5", false),
        ("wyrm/~set/s/downstream/mock/d1/temp", "22", true),
        ("wyrm/~set/s/downstream/mock/d1/temp", "warm", false),
        ("wyrm/~set/edge/downstream/mock/d1/temp", "1", false),
        ("wyrm/~set/s/downstream/mock/d2/mode", "eco", false),
        ("wyrm/~set/s/downstream/uplink/ha/enabled", "OFF", false),
    ] {
        broker.send(topic, payload.as_bytes(), retain);
    }
    h.put_value(D0, Value::Float(2.0));
    h.until("refused", |h| count(h, "commands_refused") == 6);
    assert_eq!(h.sets.len(), 2, "none of them sent");
    // refused by the point's link
    h.refuse_sets.push(D1.into());
    broker.send("wyrm/~set/s/downstream/mock/d1/temp", b"7", false);
    h.put_value(D0, Value::Float(3.0));
    h.until("the link said no", |h| count(h, "commands_refused") == 7);
    assert_eq!(h.sets[2], (D1.to_owned(), Value::Int(7)));
    // commands off: the number goes, a sensor comes; commands are no longer taken
    h.invoke("ha", "edit", map(&[("commands", Value::Bool(false))]))
        .expect("edit");
    h.until("a sensor again", |_| {
        broker.last(&config("number", D1)).as_deref() == Some(b"".as_slice())
            && broker.last(&config("sensor", D1)).is_some()
    });
    broker.send("wyrm/~set/s/downstream/mock/d1/temp", b"8", false);
    h.put_value(D0, Value::Float(4.0));
    h.until("refused again", |h| count(h, "commands_refused") == 8);
    assert_eq!(h.sets.len(), 3);
}

#[test]
fn an_author_who_may_only_read_sends_no_command() {
    let broker = Broker::start();
    let mut h = site(broker.port);
    let reader = Who {
        subject: Some("user:op".into()),
        grants: engineer().grants,
        authority: Some(vec![("wy/s/**".into(), Perm::Read)]),
    };
    h.invoke_as(
        "",
        "add_upstream",
        map(&[
            ("name", s("ha")),
            ("url", s(&format!("mqtt://127.0.0.1:{}", broker.port))),
            ("select", s("wy/s/downstream/mock")),
            ("flush_ms", Value::UInt(100)),
            ("commands", Value::Bool(true)),
        ]),
        &reader,
    )
    .expect("add");
    h.until("announced", |_| {
        broker.last(&config("number", D1)).is_some()
    });
    broker.send("wyrm/~set/s/downstream/mock/d1/temp", b"21", false);
    h.put_value(D0, Value::Float(1.0));
    h.until("refused", |h| count(h, "commands_refused") == 1);
    assert!(h.sets.is_empty());
}
