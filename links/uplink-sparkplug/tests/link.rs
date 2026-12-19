//! The link against a fake MQTT broker on loopback: births, data, rebirth commands, the kept
//! `bdSeq`, and ▸ Test connection on a live session.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use wyrm_core::Value;
use wyrm_link_uplink_sparkplug::{payload as sparkplug, Sparkplug};
use wyrm_uplink::testkit::{map, s, Broker};

type SimHost = wyrm_uplink::testkit::SimHost<Sparkplug>;

/// A session opens only with a `bdSeq` that is kept: while the store takes no write, no
/// CONNECT goes out (a restart would send the same `bdSeq` again); once it works, the session
/// opens (review 2026-11-16: `next_bdseq` dropped the error). The upstream is one of
/// `wyrmd.json5`, which loads without a store write.
#[test]
fn sparkplug_opens_no_session_with_a_bdseq_that_is_not_kept() {
    let broker = Broker::start();
    let mut h = SimHost::new(broker.port).with_mock(1);
    h.params = map(&[
        ("site", s("s")),
        ("own", s("wy/s/downstream/uplink")),
        ("net", s(&h.net)),
        (
            "upstreams",
            Value::Array(vec![map(&[
                ("name", s("ign")),
                ("url", s(&format!("mqtt://127.0.0.1:{}", broker.port))),
                ("group_id", s("Plant")),
                ("select", s("wy/s/downstream/mock")),
            ])]),
        ),
    ]);
    h.store_down(true);
    h.start();
    for _ in 0..10 {
        h.advance_ms(1_000);
        h.settle();
    }
    assert_ne!(h.status("ign"), "connected");
    assert!(
        broker.seen().connects.is_empty(),
        "no CONNECT without a kept bdSeq"
    );
    assert!(format!("{:?}", h.leaf("ign", "error")).contains("bdSeq not kept"));
    h.store_down(false);
    h.until("connected", |h| h.status("ign") == "connected");
    assert_eq!(broker.seen().connects.len(), 1);
}

#[test]
fn sparkplug_births_data_and_rebirth() {
    let broker = Broker::start();
    let mut h = SimHost::new(broker.port).with_mock(2);
    h.values
        .insert("wy/s/downstream/mock/name".into(), s("plc"));
    h.start();
    h.invoke(
        "",
        "add_upstream",
        map(&[
            ("name", s("ign")),
            ("url", s(&format!("mqtt://127.0.0.1:{}", broker.port))),
            ("group_id", s("Plant")),
            ("select", s("wy/s/downstream/mock")),
            ("flush_ms", Value::UInt(100)),
        ]),
    )
    .expect("add");
    h.until("connected", |h| h.status("ign") == "connected");
    h.until("born", |_| !broker.publishes("DBIRTH").is_empty());
    let c = broker.seen().connects[0].clone();
    assert_eq!(c.will_topic.as_deref(), Some("spBv1.0/Plant/NDEATH/s"));
    let topics: Vec<String> = broker
        .seen()
        .publishes
        .iter()
        .map(|(t, ..)| t.clone())
        .collect();
    assert_eq!(topics[0], "spBv1.0/Plant/NBIRTH/s");
    assert_eq!(topics[1], "spBv1.0/Plant/DBIRTH/s/mock");
    // the DBIRTH carries every metric of the device, with types
    let birth = broker.publishes("DBIRTH")[0].1.clone();
    let names = metric_names(&birth);
    assert_eq!(names, ["d0/temp", "d1/temp", "name"]);
    // a change is DDATA; a new metric makes a DBIRTH again
    h.put_value("wy/s/downstream/mock/d0/temp", Value::Float(2.5));
    h.until("DDATA", |_| !broker.publishes("DDATA").is_empty());
    assert_eq!(metric_names(&broker.publishes("DDATA")[0].1), ["d0/temp"]);
    h.put_value("wy/s/downstream/mock/d9/temp", Value::Int(9));
    h.until("DBIRTH again", |_| broker.publishes("DBIRTH").len() == 2);
    assert!(metric_names(&broker.publishes("DBIRTH")[1].1).contains(&"d9/temp".to_owned()));
    // NCMD rebirth: a new NBIRTH and DBIRTH on the same session
    let before = broker.publishes("NBIRTH").len();
    let on = Value::Bool(true);
    let cmd = sparkplug::payload(
        1,
        Some(0),
        None,
        &[sparkplug::Metric {
            name: sparkplug::REBIRTH,
            t_ms: 1,
            value: &on,
            datatype: None,
            with_type: true,
        }],
    );
    *broker.inject.lock().unwrap() = Some(("spBv1.0/Plant/NCMD/s".into(), cmd));
    // the command comes after the next NBIRTH: a new session has one, then the rebirth
    h.invoke("ign", "set_password", map(&[("password", s(""))]))
        .expect("restart");
    h.until("reborn", |_| broker.publishes("NBIRTH").len() >= before + 2);
    assert_eq!(broker.seen().connects.len(), 2);
    let wills: Vec<Vec<u8>> = broker
        .seen()
        .connects
        .iter()
        .map(|c| c.will_payload.clone())
        .collect();
    assert!(wills[1] != wills[0], "bdSeq moved on");
    assert_eq!(
        broker.publishes("DBIRTH").len(),
        4,
        "the device is born again with each NBIRTH"
    );
}

/// The metric names of a Sparkplug payload, through the command reader's field walk.
fn metric_names(p: &[u8]) -> Vec<String> {
    // every metric has a name; booleans only for commands: read names with a tiny walk
    let mut out = Vec::new();
    let mut b = p;
    let varint = |b: &[u8]| -> (u64, usize) {
        let mut v = 0u64;
        for (i, x) in b.iter().enumerate() {
            v |= u64::from(x & 0x7f) << (7 * i);
            if x & 0x80 == 0 {
                return (v, i + 1);
            }
        }
        panic!("varint")
    };
    while !b.is_empty() {
        let (k, n) = varint(b);
        b = &b[n..];
        match k & 7 {
            0 => {
                let (_, n) = varint(b);
                b = &b[n..];
            }
            1 => b = &b[8..],
            2 => {
                let (len, n) = varint(b);
                let val = &b[n..n + len as usize];
                if k >> 3 == 2 {
                    let (k2, n2) = varint(val);
                    if k2 == (1 << 3) | 2 {
                        let (len2, n3) = varint(&val[n2..]);
                        out.push(
                            String::from_utf8_lossy(&val[n2 + n3..n2 + n3 + len2 as usize])
                                .into_owned(),
                        );
                    }
                }
                b = &b[n + len as usize..];
            }
            _ => panic!("wire"),
        }
    }
    out.retain(|n| n != "bdSeq" && n != sparkplug::REBIRTH);
    out
}

/// Test Connection on a connected MQTT upstream answers from the live session: a second
/// CONNECT with the same client id would make the broker close the live one (and publish a
/// Sparkplug NDEATH will). Found on the demo with Mosquitto.
#[test]
fn test_connection_keeps_the_live_session() {
    let broker = Broker::start();
    let mut h = SimHost::new(broker.port).with_mock(1);
    h.start();
    h.invoke(
        "",
        "add_upstream",
        map(&[
            ("name", s("spb")),
            ("url", s(&format!("mqtt://127.0.0.1:{}", broker.port))),
            ("select", s("wy/s/downstream/mock")),
        ]),
    )
    .expect("add");
    h.until("connected", |h| h.status("spb") == "connected");
    let connects = broker.seen().connects.len();
    let r = h
        .invoke("spb", "test_connection", Value::Null)
        .expect("test");
    let Value::Map(m) = r else { panic!("{r:?}") };
    assert_eq!(m["success"], Value::Bool(true));
    assert_eq!(broker.seen().connects.len(), connects, "no second CONNECT");
    assert_eq!(h.status("spb"), "connected");
}
