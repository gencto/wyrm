//! The link against a fake MQTT broker on loopback: the gateway API's connect and telemetry.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use wyrm_core::Value;
use wyrm_link_uplink_thingsboard::ThingsBoard;
use wyrm_uplink::testkit::{map, s, Broker};

type SimHost = wyrm_uplink::testkit::SimHost<ThingsBoard>;

fn json(p: &[u8]) -> serde_json::Value {
    serde_json::from_slice(p).unwrap_or_else(|_| panic!("not JSON: {}", String::from_utf8_lossy(p)))
}

#[test]
fn thingsboard_gateway_connect_and_telemetry() {
    let broker = Broker::start();
    let mut h = SimHost::new(broker.port).with_mock(2);
    h.start();
    h.invoke(
        "",
        "add_upstream",
        map(&[
            ("name", s("tb")),
            ("url", s(&format!("mqtt://127.0.0.1:{}", broker.port))),
            ("flush_ms", Value::UInt(100)),
        ]),
    )
    .expect("add");
    h.until("failed without a token", |h| h.status("tb") == "failed");
    h.invoke("tb", "set_password", map(&[("password", s("TOKEN1"))]))
        .expect("token");
    h.until("connected", |h| h.status("tb") == "connected");
    h.until("telemetry", |_| {
        !broker.publishes("v1/gateway/telemetry").is_empty()
    });
    let c = broker.seen().connects.last().unwrap().clone();
    assert_eq!(c.username.as_deref(), Some("TOKEN1"));
    assert_eq!(c.password, None);
    let connect = broker.publishes("v1/gateway/connect");
    assert_eq!(json(&connect[0].1), serde_json::json!({"device": "s-mock"}));
    let t = json(&broker.publishes("v1/gateway/telemetry")[0].1);
    let rows = t["s-mock"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["values"]["d0/temp"], 0);
    assert!(
        broker.seen().publishes.iter().all(|(_, _, q, _)| *q == 1),
        "QoS 1"
    );
}
