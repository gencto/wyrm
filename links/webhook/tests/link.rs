//! The webhook link against a fake webhook on loopback: the URL is the token (sealed, on the
//! bot's own API only), `wyrm-message/1` bodies with titles, values and `data`, a URL refused or
//! gone stops the bot.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use wyrm_core::Value;
use wyrm_link_webhook::WebhookLink;
use wyrm_messenger::testkit::{map, s, Api, HOOK_PATH};

type SimHost = wyrm_messenger::testkit::SimHost<WebhookLink>;

#[test]
fn webhook_posts_wyrm_messages_to_its_secret_url() {
    let api = Api::start();
    let mut h = SimHost::new(api.port);
    h.start();
    h.invoke(
        "",
        "add_bot",
        map(&[("name", s("hooks")), ("api_url", s(&api.url()))]),
    )
    .unwrap();
    assert_eq!(h.text("hooks/status"), "no_token");
    // a URL on another host, or no URL at all, is no token for this bot
    for bad in [
        "https://evil.example/hook/x".to_owned(),
        "s3cr3t".to_owned(),
        format!("{}#frag", api.hook_url()),
    ] {
        assert!(
            h.invoke("hooks", "set_token", map(&[("token", s(&bad))]))
                .is_err(),
            "{bad}"
        );
    }
    h.invoke("hooks", "set_token", map(&[("token", s(&api.hook_url()))]))
        .unwrap();
    h.until("ready", |h| h.text("hooks/status") == "ready");
    // the secret is in the sealed store only, never in the tree
    assert!(h
        .nodes
        .values()
        .flatten()
        .all(|v| !format!("{v:?}").contains("s3cr3t")));
    h.invoke(
        "hooks",
        "add_recipient",
        map(&[("name", s("ops")), ("chat", s("plant-1/ops"))]),
    )
    .unwrap();
    assert!(h
        .invoke(
            "hooks",
            "add_recipient",
            map(&[("name", s("x")), ("chat", s("two words"))])
        )
        .is_err());
    h.invoke(
        "hooks",
        "add_template",
        map(&[
            ("name", s("hot")),
            ("title", s("{{who}} is hot")),
            ("text", s("{{who}}: {{temp:.1}} °C")),
            ("blocks", s(r#"{"who":"{{who}}","temp":"{{temp}}"}"#)),
            ("values", s("temp = wy/s/downstream/mock/d1/temp")),
            ("buttons", s("Trend | https://studio.example/t")),
            ("to", s("ops")),
        ]),
    )
    .unwrap();
    h.invoke(
        "hooks/templates/hot",
        "send",
        map(&[("who", s("Boiler \"A\""))]),
    )
    .unwrap();
    h.until("sent", |h| h.num("hooks/sent") == 1);
    let c = &api.hook_calls()[0];
    assert_eq!(c.path, HOOK_PATH);
    let b = &c.body;
    assert_eq!(b["schema"], "wyrm-message/1");
    assert_eq!(b["to"], "plant-1/ops");
    assert_eq!(b["title"], "Boiler \"A\" is hot");
    assert_eq!(b["text"], "Boiler \"A\": 21.5 °C");
    // values in `data` are JSON string content, escaped
    assert_eq!(b["data"]["who"], "Boiler \"A\"");
    assert_eq!(b["data"]["temp"], "21.456");
    assert_eq!(b["buttons"][0]["url"], "https://studio.example/t");
    // an ad hoc send takes a title too
    h.invoke(
        "hooks",
        "send",
        map(&[("to", s("ops")), ("title", s("Shift")), ("text", s("ok"))]),
    )
    .unwrap();
    h.until("sent", |h| h.num("hooks/sent") == 2);
    assert_eq!(api.hook_calls()[1].body["title"], "Shift");
    // raw: the JSON as given
    h.invoke(
        "hooks",
        "send_raw",
        map(&[("method", s("post")), ("params", s(r#"{"any":1}"#))]),
    )
    .unwrap();
    assert!(h
        .invoke("hooks", "send_raw", map(&[("method", s("delete"))]))
        .is_err());
    // a webhook that is gone stops the bot until a new URL
    api.script(404, &format!("Cannot POST {HOOK_PATH}"));
    h.invoke("hooks", "send", map(&[("to", s("ops")), ("text", s("x"))]))
        .unwrap();
    h.until("failed", |h| h.text("hooks/status") == "failed");
    assert_eq!(h.text("hooks/error"), "webhook 404");
    // an edit that moves the API drops the token
    h.invoke(
        "hooks",
        "edit",
        map(&[("api_url", s(&format!("http://localhost:{}", api.port)))]),
    )
    .unwrap();
    assert_eq!(h.text("hooks/status"), "no_token");
    assert!(matches!(
        h.leaf("hooks/sent"),
        Value::UInt(_) | Value::Int(_)
    ));
}

#[test]
fn signed_requests_carry_an_hmac_of_the_body() {
    let api = Api::start();
    let mut h = SimHost::new(api.port);
    h.start();
    // a header the HTTP client writes itself is no signature header
    assert!(h
        .invoke(
            "",
            "add_bot",
            map(&[
                ("name", s("x")),
                ("api_url", s(&api.url())),
                ("signature", s("hmac")),
                ("signature_header", s("Content-Type")),
            ]),
        )
        .is_err());
    h.invoke(
        "",
        "add_bot",
        map(&[
            ("name", s("hooks")),
            ("api_url", s(&api.url())),
            ("signature", s("hmac")),
            ("signature_header", s("X-Plant-Signature")),
        ]),
    )
    .unwrap();
    h.invoke(
        "hooks",
        "add_recipient",
        map(&[("name", s("ops")), ("chat", s("ops"))]),
    )
    .unwrap();
    // the URL without a signing secret: the first send stops the bot instead of going unsigned
    h.invoke("hooks", "set_token", map(&[("token", s(&api.hook_url()))]))
        .unwrap();
    h.until("ready", |h| h.text("hooks/status") == "ready");
    h.invoke("hooks", "send", map(&[("to", s("ops")), ("text", s("a"))]))
        .unwrap();
    h.until("failed", |h| h.text("hooks/status") == "failed");
    assert!(h.text("hooks/error").contains("signing secret"));
    assert!(api.hook_calls().is_empty());
    // the secret alone keeps the URL
    h.invoke(
        "hooks",
        "set_token",
        map(&[("signing_secret", s("plant-secret"))]),
    )
    .unwrap();
    h.until("ready", |h| h.text("hooks/status") == "ready");
    h.invoke("hooks", "send", map(&[("to", s("ops")), ("text", s("b"))]))
        .unwrap();
    // the held message goes too, now signed
    h.until("sent", |h| h.num("hooks/sent") == 2);
    assert_eq!(api.hook_calls().len(), 2);
    let call = api.hook_calls().pop().unwrap();
    let sig = call
        .headers
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case("x-plant-signature"))
        .map(|(_, v)| v.clone())
        .unwrap();
    let ts = h.now() / 1_000_000;
    let body = call.body.to_string();
    assert_eq!(
        sig,
        wyrm_link_webhook::sign::hmac_value(b"plant-secret", ts, body.as_bytes())
    );
    assert!(!h.logs.iter().any(|l| l.contains("plant-secret")));
}
