//! The link against a fake MQTT broker on loopback: the user name, the SAS token and the
//! events topic.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use wyrm_core::Value;
use wyrm_link_uplink_azure::Azure;
use wyrm_uplink::testkit::{map, s, Broker};

type SimHost = wyrm_uplink::testkit::SimHost<Azure>;

fn json(p: &[u8]) -> serde_json::Value {
    serde_json::from_slice(p).unwrap_or_else(|_| panic!("not JSON: {}", String::from_utf8_lossy(p)))
}

#[test]
fn azure_username_sas_and_events_topic() {
    let broker = Broker::start();
    let mut h = SimHost::new(broker.port).with_mock(1);
    h.start();
    let r = h.invoke(
        "",
        "add_upstream",
        map(&[
            ("name", s("az")),
            ("hub", s("myhub")),
            ("device_id", s("edge-01")),
        ]),
    );
    assert!(
        r.unwrap_err().msg.contains("not in the link's net"),
        "the hub is not in net"
    );
    h.invoke(
        "",
        "add_upstream",
        map(&[
            ("name", s("az")),
            ("hub", s("myhub")),
            ("device_id", s("edge-01")),
            ("url", s(&format!("mqtt://127.0.0.1:{}", broker.port))),
            ("flush_ms", Value::UInt(100)),
            ("sas_ttl_s", Value::UInt(300)),
        ]),
    )
    .expect("add");
    h.invoke(
        "az",
        "set_password",
        map(&[("password", s("c2VjcmV0a2V5"))]),
    )
    .expect("key");
    h.until("connected", |h| h.status("az") == "connected");
    h.until("events", |_| {
        !broker.publishes("messages/events").is_empty()
    });
    let c = broker.seen().connects.last().unwrap().clone();
    assert_eq!(c.client_id, "edge-01");
    assert_eq!(
        c.username.as_deref(),
        Some("myhub.azure-devices.net/edge-01/?api-version=2021-04-12")
    );
    let pw = String::from_utf8(c.password.unwrap()).unwrap();
    assert!(
        pw.starts_with("SharedAccessSignature sr=myhub.azure-devices.net%2Fdevices%2Fedge-01&sig=")
    );
    let (topic, payload) = broker.publishes("messages/events")[0].clone();
    assert_eq!(
        topic,
        "devices/edge-01/messages/events/%24.ct=application%2Fjson&%24.ce=utf-8"
    );
    let a = json(&payload);
    assert_eq!(a[0]["key"], "s/downstream/mock/d0/temp");
    // the token is renewed before it runs out: a new session
    h.advance_ms(200_000);
    h.until("renewed", |_| broker.seen().connects.len() == 2);
}
