//! The link against a fake MQTT broker on loopback: the wire form, credentials, the rate and
//! the queue, restarts and fixed entries, the author's rights.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use wyrm_core::Value;
use wyrm_link_uplink_mqtt::Mqtt;
use wyrm_uplink::testkit::{map, s, Broker};

type SimHost = wyrm_uplink::testkit::SimHost<Mqtt>;

fn json(p: &[u8]) -> serde_json::Value {
    serde_json::from_slice(p).unwrap_or_else(|_| panic!("not JSON: {}", String::from_utf8_lossy(p)))
}

#[test]
fn mqtt_uns_publishes_json_per_topic() {
    let broker = Broker::start();
    let mut h = SimHost::new(broker.port).with_mock(3);
    h.start();
    h.invoke(
        "",
        "add_upstream",
        map(&[
            ("name", s("uns")),
            ("url", s(&format!("mqtt://127.0.0.1:{}", broker.port))),
            ("select", s("wy/s/downstream/mock")),
            ("flush_ms", Value::UInt(100)),
        ]),
    )
    .expect("add");
    assert!(h.nodes.contains_key("uns/status"));
    h.until("connected", |h| h.status("uns") == "connected");
    // the current values came with the subscription: one topic per point
    h.until("3 published", |h| h.published("uns") == 3);
    h.until("the broker saw them", |_| {
        broker.seen().publishes.len() == 3
    });
    let seen = broker.publishes("wyrm/s/downstream/mock/d1/temp");
    assert_eq!(seen.len(), 1);
    assert_eq!(json(&seen[0].1)["v"], 1);
    assert_eq!(json(&seen[0].1)["q"], "good");
    assert!(
        broker
            .seen()
            .publishes
            .iter()
            .all(|(_, _, q, r)| *q == 0 && *r),
        "QoS 0, retained"
    );
    let c = broker.seen().connects[0].clone();
    assert_eq!(c.client_id, "wyrm-s-uns");
    assert_eq!((c.username, c.password), (None, None));
    // a change goes up; the link's own nodes never do
    h.put_value("wy/s/downstream/mock/d1/temp", Value::Float(7.5));
    h.put_value("wy/s/downstream/uplink/uns/published", Value::UInt(99));
    h.until("4 published", |h| h.published("uns") == 4);
    h.until("the broker saw it", |_| {
        broker.publishes("mock/d1/temp").len() == 2
    });
    let seen = broker.publishes("mock/d1/temp");
    assert_eq!(json(&seen[1].1)["v"], 7.5);
    assert!(broker.publishes("uplink").is_empty());
    // a value payload is the value alone
    h.invoke(
        "uns",
        "edit",
        map(&[("payload", s("value")), ("retain", Value::Bool(false))]),
    )
    .expect("edit");
    h.until("reconnected", |h| {
        h.status("uns") == "connected" && broker.seen().connects.len() == 2
    });
    h.put_value("wy/s/downstream/mock/d2/temp", s("hot"));
    h.until("value payload", |_| {
        broker
            .publishes("mock/d2/temp")
            .iter()
            .any(|(_, p)| p == b"hot")
    });
    // keep-alive pings go out while nothing is sent (keep_alive 60 s → every 30 s)
    h.advance_ms(31_000);
    h.until("ping", |_| broker.seen().pings >= 1);
    assert_eq!(h.leaf("uns", "enabled"), Value::Bool(true));
}

#[test]
fn credentials_refused_until_set_password() {
    let broker = Broker::start();
    *broker.connack.lock().unwrap() = 5;
    let mut h = SimHost::new(broker.port).with_mock(1);
    h.start();
    h.invoke(
        "",
        "add_upstream",
        map(&[
            ("name", s("x")),
            ("url", s(&format!("mqtt://127.0.0.1:{}", broker.port))),
            ("username", s("edge")),
            ("flush_ms", Value::UInt(100)),
        ]),
    )
    .expect("add");
    h.until("failed", |h| h.status("x") == "failed");
    assert_eq!(h.leaf("x", "error"), s("CONNACK: not authorized"));
    let before = broker.seen().connects.len();
    h.advance_ms(120_000);
    assert_eq!(
        broker.seen().connects.len(),
        before,
        "failed: no more attempts"
    );
    // the password unblocks it; the broker sees it in CONNECT
    *broker.connack.lock().unwrap() = 0;
    h.invoke("x", "set_password", map(&[("password", s("pw"))]))
        .expect("set_password");
    h.until("connected", |h| h.status("x") == "connected");
    let c = broker.seen().connects.last().unwrap().clone();
    assert_eq!(c.username.as_deref(), Some("edge"));
    assert_eq!(c.password.as_deref(), Some(b"pw".as_slice()));
    // the queue kept what came while it was down
    h.until("published", |h| h.published("x") >= 1);
    // a stopped broker: waiting, then back
    let r = h.invoke("x", "test_connection", Value::Null).expect("test");
    assert_eq!(
        r,
        map(&[
            (
                "message",
                s(&format!(
                    "connected to 127.0.0.1:{} (the live session)",
                    broker.port
                ))
            ),
            ("success", Value::Bool(true))
        ])
    );
}

#[test]
fn rate_and_queue_bounds() {
    let broker = Broker::start();
    let mut h = SimHost::new(broker.port).with_mock(1);
    h.start();
    h.invoke(
        "",
        "add_upstream",
        map(&[
            ("name", s("slow")),
            ("url", s(&format!("mqtt://127.0.0.1:{}", broker.port))),
            ("max_hz", Value::Float(1.0)),
            ("queue_max", Value::UInt(5)),
            ("flush_ms", Value::UInt(100)),
        ]),
    )
    .expect("add");
    h.until("connected", |h| h.status("slow") == "connected");
    h.until("the first value", |h| h.published("slow") == 1);
    // a burst within one second: only the latest value goes, after the period
    for i in 0..10 {
        h.put_value("wy/s/downstream/mock/d0/temp", Value::Int(100 + i));
    }
    h.advance_ms(300);
    assert_eq!(h.published("slow"), 1);
    h.until("the latest of the burst", |h| h.published("slow") == 2);
    let seen = broker.publishes("d0/temp");
    assert_eq!(json(&seen[1].1)["v"], 109);
    // the queue holds 5: values beyond it go, counted
    h.set("slow/enabled", Value::Bool(false)).expect("disable");
    assert_eq!(h.status("slow"), "disabled");
    h.invoke(
        "slow",
        "edit",
        map(&[("max_hz", Value::UInt(0)), ("enabled", Value::Bool(false))]),
    )
    .expect("edit");
    h.set("slow/enabled", Value::Bool(true)).expect("enable");
    h.until("connected again", |h| h.status("slow") == "connected");
    let base = h.published("slow");
    // disconnect the broker side: make the link wait, then fill the queue
    *broker.connack.lock().unwrap() = 3;
    h.invoke("slow", "edit", map(&[("flush_ms", Value::UInt(100))]))
        .expect("edit again");
    h.until("waiting", |h| h.status("slow") == "waiting");
    for i in 0..12 {
        h.put_value("wy/s/downstream/mock/d0/temp", Value::Int(i));
    }
    // the counters show on the next tick; the edit subscribed again, so the current value
    // came first: 13 values, 5 kept
    h.advance_ms(5_000);
    assert_eq!(h.leaf("slow", "dropped"), Value::UInt(8));
    assert_eq!(h.leaf("slow", "queued"), Value::UInt(5));
    *broker.connack.lock().unwrap() = 0;
    h.until("the 5 kept go", |h| h.published("slow") == base + 5);
    assert_eq!(h.leaf("slow", "queued"), Value::UInt(0));
    // spec 05 0.2.38: a `null` is not given, so the edit keeps the field (`url` is required:
    // were it taken away, the edit would be refused)
    h.invoke("slow", "edit", map(&[("url", Value::Null)]))
        .expect("a null keeps the url");
}

#[test]
fn definitions_survive_restarts_and_config_entries_are_fixed() {
    let broker = Broker::start();
    let mut h = SimHost::new(broker.port).with_mock(1);
    let url = format!("mqtt://127.0.0.1:{}", broker.port);
    h.params = map(&[
        ("site", s("s")),
        ("own", s("wy/s/downstream/uplink")),
        ("net", s(&h.net)),
        (
            "upstreams",
            Value::Array(vec![map(&[
                ("name", s("fixed")),
                ("url", s(&url)),
                ("topic_prefix", s("cfg")),
            ])]),
        ),
    ]);
    h.start();
    assert_eq!(h.status("fixed"), "connecting");
    assert!(
        h.invoke("fixed", "remove", Value::Null).is_err(),
        "config entries stay"
    );
    assert!(h
        .invoke("fixed", "edit", map(&[("qos", Value::UInt(1))]))
        .is_err());
    assert!(h.set("fixed/enabled", Value::Bool(false)).is_err());
    h.invoke(
        "",
        "add_upstream",
        map(&[("name", s("rt")), ("url", s(&url))]),
    )
    .expect("add");
    assert!(
        h.invoke(
            "",
            "add_upstream",
            map(&[("name", s("rt")), ("url", s(&url))])
        )
        .is_err(),
        "names are unique"
    );
    assert!(h
        .invoke(
            "",
            "add_upstream",
            map(&[("name", s("fixed")), ("url", s(&url))])
        )
        .is_err());
    h.invoke("rt", "set_password", map(&[("password", s("pw"))]))
        .expect("pw");
    h.until("both connected", |h| {
        h.status("rt") == "connected" && h.status("fixed") == "connected"
    });
    assert!(h.store_has("u/rt") && h.store_has("secret/rt") && !h.store_has("u/fixed"));
    h.restart();
    assert!(h.nodes.contains_key("rt/status") && h.nodes.contains_key("fixed/status"));
    h.until("connected after the restart", |h| {
        h.status("rt") == "connected"
    });
    let c = broker
        .seen()
        .connects
        .iter()
        .find(|c| c.client_id == "wyrm-s-rt")
        .unwrap()
        .clone();
    assert_eq!(
        c.password.as_deref(),
        Some(b"pw".as_slice()),
        "the secret came back"
    );
    h.invoke("rt", "remove", Value::Null).expect("remove");
    assert!(
        !h.nodes.contains_key("rt/status") && !h.store_has("u/rt") && !h.store_has("secret/rt")
    );
    assert_eq!(h.leaf("stats", "upstreams"), Value::UInt(1));
}

/// Review S4: a stored upstream whose URL this build refuses (the old parser took an empty
/// port) is not started, and stays in the store through later Adds and Removes; before, the
/// next index write dropped it.
#[test]
fn a_stored_upstream_that_does_not_load_stays_in_the_store() {
    let broker = Broker::start();
    let mut h = SimHost::new(broker.port).with_mock(1);
    let url = format!("mqtt://127.0.0.1:{}", broker.port);
    h.start();
    h.invoke(
        "",
        "add_upstream",
        map(&[("name", s("old")), ("url", s(&url))]),
    )
    .expect("add");
    // as an older broker kept it: `mqtt://host:` was taken then (the default port)
    let Some(Value::Map(mut def)) = h.store_value("u/old") else {
        panic!("no stored def")
    };
    def.insert("url".into(), s("mqtt://127.0.0.1:"));
    h.store_put_value("u/old", &Value::Map(def));
    h.restart();
    assert!(!h.nodes.contains_key("old/status"), "not started");
    h.invoke(
        "",
        "add_upstream",
        map(&[("name", s("new")), ("url", s(&url))]),
    )
    .expect("add");
    h.invoke("new", "remove", Value::Null).expect("remove");
    assert!(h.store_has("u/old"));
    let Some(Value::Array(index)) = h.store_value("index") else {
        panic!("no index")
    };
    assert_eq!(index, vec![s("old")], "kept in the index");
    // shown with why, and Remove reaches it
    assert!(h.nodes.contains_key("old/error"));
    h.invoke("old", "remove", Value::Null)
        .expect("remove the kept one");
    assert!(!h.store_has("u/old") && !h.nodes.contains_key("old/error"));
    let Some(Value::Array(index)) = h.store_value("index") else {
        panic!("no index")
    };
    assert!(index.is_empty());
}

/// A second upstream that selects what another one already does gets the current values too,
/// and so does one whose `select` an edit changes while a prefix stays: every upstream has a
/// subscription of its own, and the current values come with it (found on the demo: a UNS
/// added beside another never saw the points that did not change).
#[test]
fn every_upstream_gets_the_current_values() {
    let broker = Broker::start();
    let mut h = SimHost::new(broker.port).with_mock(3);
    h.start();
    let add = |h: &mut SimHost, name: &str, prefix: &str| {
        h.invoke(
            "",
            "add_upstream",
            map(&[
                ("name", s(name)),
                ("url", s(&format!("mqtt://127.0.0.1:{}", broker.port))),
                ("select", s("wy/s/downstream/mock")),
                ("topic_prefix", s(prefix)),
                ("flush_ms", Value::UInt(100)),
            ]),
        )
        .expect("add");
    };
    add(&mut h, "a", "pa");
    h.until("a: 3 published", |h| h.published("a") == 3);
    add(&mut h, "b", "pb");
    h.until("b: 3 published", |h| h.published("b") == 3);
    h.until("the broker saw b's", |_| {
        broker.publishes("pb/s/downstream/mock/").len() == 3
    });
    // an edit that keeps the prefix and adds one: the kept prefix comes again
    h.invoke(
        "b",
        "edit",
        map(&[("select", s("wy/s/downstream/mock, wy/s/storage"))]),
    )
    .expect("edit");
    h.until("b: 3 more", |h| h.published("b") == 6);
    // a change still goes to both, once each
    h.put_value("wy/s/downstream/mock/d1/temp", Value::Float(9.5));
    h.until("both sent it", |h| {
        h.published("a") == 4 && h.published("b") == 7
    });
    // removing one leaves the other subscribed
    h.invoke("b", "remove", Value::Map(Default::default()))
        .expect("remove");
    h.put_value("wy/s/downstream/mock/d1/temp", Value::Float(10.5));
    h.until("a still sends", |h| h.published("a") == 5);
}

/// ADR 0029: an upstream sends with its author's rights. The uplink reads the whole site, so
/// config on the uplink alone must not reach points its author may not read: a `select`
/// outside them is refused, keys under a selected root that the author may not read are
/// dropped, and a token without `auth` adds nothing.
#[test]
fn an_upstream_sends_only_what_its_author_may_read() {
    use wyrm_core::Perm;
    use wyrm_link_api::Who;
    let broker = Broker::start();
    let mut h = SimHost::new(broker.port).with_mock(3);
    h.start();
    let who = |authority: Option<Vec<(&str, Perm)>>| Who {
        subject: Some("user:ops".into()),
        grants: vec![("wy/s/downstream/uplink/**".into(), Perm::Config)],
        authority: authority.map(|a| a.into_iter().map(|(k, p)| (k.to_owned(), p)).collect()),
    };
    let args = |name: &str, select: &str| {
        map(&[
            ("name", s(name)),
            ("url", s(&format!("mqtt://127.0.0.1:{}", broker.port))),
            ("select", s(select)),
            ("flush_ms", Value::UInt(100)),
        ])
    };
    // no `auth`: refused
    let e = h
        .invoke_as(
            "",
            "add_upstream",
            args("x", "wy/s/downstream/mock"),
            &who(None),
        )
        .expect_err("no auth");
    assert_eq!(e.status, wyrm_core::Status::PermissionDenied, "{}", e.msg);
    // a select outside the caller's rights: refused
    let narrow = who(Some(vec![
        ("wy/s/downstream/uplink/**", Perm::Config),
        ("wy/s/downstream/mock/d0/**", Perm::Read),
    ]));
    let e = h
        .invoke_as(
            "",
            "add_upstream",
            args("x", "wy/s/downstream/mock"),
            &narrow,
        )
        .expect_err("outside");
    assert!(e.msg.contains("outside the caller's rights"), "{}", e.msg);
    // a root it may read, with one branch denied below it (the first grant that covers a key
    // decides, the narrower first, as the gateway orders them): that branch never goes up
    let holed = who(Some(vec![
        ("wy/s/downstream/uplink/**", Perm::Config),
        ("wy/s/downstream/mock/d1/**", Perm::None),
        ("wy/s/downstream/mock/**", Perm::Read),
    ]));
    h.invoke_as(
        "",
        "add_upstream",
        args("x", "wy/s/downstream/mock"),
        &holed,
    )
    .expect("add");
    h.until("2 published", |h| h.published("x") == 2);
    h.put_value("wy/s/downstream/mock/d1/temp", Value::Int(41));
    h.put_value("wy/s/downstream/mock/d2/temp", Value::Int(42));
    h.until("3 published", |h| h.published("x") == 3);
    h.until("the broker saw 3", |_| {
        broker.publishes("wyrm/s/downstream/mock/").len() == 3
    });
    assert!(
        broker.publishes("mock/d1/").is_empty(),
        "d1 is not readable"
    );
    // queued values an editor may not read are dropped, not sent with the editor's edit
    *broker.connack.lock().unwrap() = 3;
    h.invoke_as("x", "edit", map(&[("flush_ms", Value::UInt(100))]), &holed)
        .expect("edit");
    h.until("waiting", |h| h.status("x") == "waiting");
    h.put_value("wy/s/downstream/mock/d0/temp", Value::Int(50));
    h.put_value("wy/s/downstream/mock/d2/temp", Value::Int(52));
    let d0_only = who(Some(vec![
        ("wy/s/downstream/uplink/**", Perm::Config),
        ("wy/s/downstream/mock/d0/**", Perm::Read),
    ]));
    let before = h.published("x");
    h.invoke_as(
        "x",
        "edit",
        map(&[("select", s("wy/s/downstream/mock/d0"))]),
        &d0_only,
    )
    .expect("edit to d0");
    *broker.connack.lock().unwrap() = 0;
    h.until("connected again", |h| h.status("x") == "connected");
    h.advance_ms(2_000);
    assert!(
        broker
            .publishes("mock/d2/")
            .iter()
            .all(|(_, p)| json(p)["v"] != 52),
        "d2's queued value never went up"
    );
    assert!(h.published("x") > before, "d0 still goes");
    // an editor with fewer rights cannot widen what goes up
    let e = h
        .invoke_as(
            "x",
            "edit",
            map(&[("select", s("wy/s/downstream/mock"))]),
            &narrow,
        )
        .expect_err("edit outside");
    assert_eq!(e.status, wyrm_core::Status::PermissionDenied);
}

/// The secret goes only where it was set for: an Edit that moves the endpoint (or its TLS
/// setting or CA) drops it, so a caller with config cannot redirect the password to its own
/// host; other edits keep it.
#[test]
fn an_edit_to_another_endpoint_drops_the_secret() {
    let broker = Broker::start();
    let other = Broker::start();
    let mut h = SimHost::new(broker.port).with_mock(1);
    h.params = map(&[
        ("site", s("s")),
        ("own", s("wy/s/downstream/uplink")),
        (
            "net",
            s(&format!(
                "127.0.0.1:{}, 127.0.0.1:{}",
                broker.port, other.port
            )),
        ),
    ]);
    h.start();
    h.invoke(
        "",
        "add_upstream",
        map(&[
            ("name", s("x")),
            ("url", s(&format!("mqtt://127.0.0.1:{}", broker.port))),
            ("username", s("edge")),
        ]),
    )
    .expect("add");
    h.invoke("x", "set_password", map(&[("password", s("pw"))]))
        .expect("set_password");
    h.until("connected", |h| h.status("x") == "connected");
    // an edit on the same endpoint keeps it
    h.invoke("x", "edit", map(&[("flush_ms", Value::UInt(200))]))
        .expect("edit");
    h.until("connected again", |h| h.status("x") == "connected");
    let c = broker.seen().connects.last().unwrap().clone();
    assert_eq!(c.password.as_deref(), Some(b"pw".as_slice()));
    // another endpoint: the secret is gone, the other broker never sees it
    h.invoke(
        "x",
        "edit",
        map(&[("url", s(&format!("mqtt://127.0.0.1:{}", other.port)))]),
    )
    .expect("edit url");
    h.advance_ms(5_000);
    assert!(
        other.seen().connects.iter().all(|c| c.password.is_none()),
        "no password to the new endpoint"
    );
}

/// ADR 0056 §4: the link's root says what its upstreams do as one output (`status`, `error`,
/// `last_sent`, `backlog`), and an upstream may not take one of those names.
#[test]
fn the_root_sums_its_upstreams() {
    let broker = Broker::start();
    let mut h = SimHost::new(broker.port).with_mock(2);
    h.start();
    assert_eq!(h.root("status"), s("idle"));
    assert_eq!(h.root("backlog"), Value::UInt(0));
    let url = format!("mqtt://127.0.0.1:{}", broker.port);
    for name in ["status", "error", "last_sent", "backlog", "stats"] {
        assert!(
            h.invoke(
                "",
                "add_upstream",
                map(&[("name", s(name)), ("url", s(&url))])
            )
            .is_err(),
            "{name} is a leaf of the root"
        );
    }
    h.invoke(
        "",
        "add_upstream",
        map(&[
            ("name", s("uns")),
            ("url", s(&url)),
            ("select", s("wy/s/downstream/mock")),
            ("flush_ms", Value::UInt(100)),
        ]),
    )
    .expect("add");
    h.until("connected", |h| h.root("status") == s("connected"));
    h.until("sent", |h| h.published("uns") == 2);
    h.until(
        "the time of the last value",
        |h| matches!(h.root("last_sent"), Value::Str(t) if !t.is_empty()),
    );
    assert_eq!(h.root("error"), s(""));
    h.set("uns/enabled", Value::Bool(false)).expect("disable");
    h.until("disabled", |h| h.root("status") == s("disabled"));
    h.invoke("uns", "remove", Value::Null).expect("remove");
    h.until("idle", |h| h.root("status") == s("idle"));
}
