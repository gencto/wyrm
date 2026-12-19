//! The link against a fake HTTPS endpoint on loopback: the signed publish and ▸ Test connection.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use wyrm_core::Value;
use wyrm_link_uplink_aws::Aws;
use wyrm_uplink::testkit::{map, s, HttpServer};

type SimHost = wyrm_uplink::testkit::SimHost<Aws>;

fn json(p: &[u8]) -> serde_json::Value {
    serde_json::from_slice(p).unwrap_or_else(|_| panic!("not JSON: {}", String::from_utf8_lossy(p)))
}

#[test]
fn aws_https_publish_is_signed() {
    let server = HttpServer::start(200);
    let mut h = SimHost::new(server.port).with_mock(2);
    h.start();
    h.invoke(
        "",
        "add_upstream",
        map(&[
            ("name", s("aws")),
            ("url", s(&format!("http://127.0.0.1:{}", server.port))),
            ("region", s("eu-central-1")),
            ("access_key_id", s("AKIAEXAMPLE")),
            ("flush_ms", Value::UInt(100)),
        ]),
    )
    .expect("add");
    h.invoke(
        "aws",
        "set_password",
        map(&[("password", s("wJalrXUtnFEMI"))]),
    )
    .expect("secret");
    h.until("published", |h| h.published("aws") == 2);
    let reqs = server.requests.lock().unwrap().clone();
    assert_eq!(reqs[0].0, "POST /topics/wyrm%2Fs?qos=1 HTTP/1.1");
    let auth = reqs[0]
        .1
        .iter()
        .find(|(k, _)| k == "authorization")
        .unwrap()
        .1
        .clone();
    assert!(auth.starts_with("AWS4-HMAC-SHA256 Credential=AKIAEXAMPLE/"));
    assert!(auth.contains("/eu-central-1/iotdata/aws4_request"));
    assert!(auth.contains("SignedHeaders=host;x-amz-content-sha256;x-amz-date"));
    let body = json(&reqs[0].2);
    assert_eq!(body.as_array().unwrap().len(), 2);
    let r = h
        .invoke("aws", "test_connection", Value::Null)
        .expect("test");
    assert!(matches!(r, Value::Map(m) if m.get("success") == Some(&Value::Bool(true))));
}
