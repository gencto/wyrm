//! The Teams link against a fake workflow on loopback: the workflow URL with its `sig` is the
//! token, messages are Adaptive Cards with a title, the text, the template's body elements and
//! link actions.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use wyrm_link_teams::TeamsLink;
use wyrm_messenger::testkit::{map, s, Api};

type SimHost = wyrm_messenger::testkit::SimHost<TeamsLink>;

#[test]
fn teams_posts_adaptive_cards_to_its_workflow() {
    let api = Api::start();
    let mut h = SimHost::new(api.port);
    h.start();
    h.invoke(
        "",
        "add_bot",
        map(&[("name", s("ops")), ("api_url", s(&api.url()))]),
    )
    .unwrap();
    // a URL without its sig is not a workflow's
    let unsigned = format!(
        "{}/hook/workflows/abc/triggers/manual/paths/invoke",
        api.url()
    );
    assert!(h
        .invoke("ops", "set_token", map(&[("token", s(&unsigned))]))
        .is_err());
    h.invoke("ops", "set_token", map(&[("token", s(&api.hook_url()))]))
        .unwrap();
    h.until("ready", |h| h.text("ops/status") == "ready");
    let r = h.invoke("ops", "test_connection", map(&[])).unwrap();
    assert!(format!("{r:?}").contains("Teams workflow"));
    assert!(api.hook_calls().is_empty(), "a test sends nothing");
    h.invoke(
        "ops",
        "add_recipient",
        map(&[("name", s("plant")), ("chat", s("plant-channel"))]),
    )
    .unwrap();
    assert!(h
        .invoke(
            "ops",
            "add_recipient",
            map(&[("name", s("t")), ("chat", s("x")), ("thread", s("1"))])
        )
        .is_err());
    h.invoke(
        "ops",
        "add_template",
        map(&[
            ("name", s("state")),
            ("title", s("Boiler {{n}}")),
            ("text", s("Temperature **{{temp:.1}} °C**")),
            (
                "blocks",
                s(r#"[{"type":"FactSet","facts":[{"title":"Quality","value":"{{temp.q}}"}]}]"#),
            ),
            ("values", s("temp = wy/s/downstream/mock/d1/temp")),
            ("buttons", s("Open | https://studio.example/b")),
            ("to", s("plant")),
        ]),
    )
    .unwrap();
    // Teams buttons are links
    assert!(h
        .invoke(
            "ops",
            "add_template",
            map(&[
                ("name", s("b")),
                ("text", s("x")),
                ("buttons", s("Ack | /do x y"))
            ])
        )
        .is_err());
    h.invoke("ops/templates/state", "send", map(&[("n", s("2"))]))
        .unwrap();
    h.until("sent", |h| h.num("ops/sent") == 1);
    let b = &api.hook_calls()[0].body;
    assert_eq!(b["type"], "message");
    let c = &b["attachments"][0]["content"];
    assert_eq!(c["type"], "AdaptiveCard");
    assert_eq!(c["body"][0]["text"], "Boiler 2");
    assert_eq!(c["body"][1]["text"], "Temperature **21.5 °C**");
    assert_eq!(c["body"][2]["facts"][0]["value"], "good");
    assert_eq!(c["actions"][0]["url"], "https://studio.example/b");
    // a card Teams refuses drops that message only; throttling holds the bot
    api.script(
        400,
        r#"{"error":{"code":"InvalidRequestContent","message":"bad card"}}"#,
    );
    h.invoke("ops/templates/state", "send", map(&[("n", s("3"))]))
        .unwrap();
    h.until("failed message", |h| h.num("ops/failed") == 1);
    assert_eq!(h.text("ops/status"), "ready");
    assert!(h.text("ops/error").contains("teams 400: bad card"));
}
