//! The Cloudflare link against its simulated API, through the real wire format
//! (`TestHarness`: in-memory Zenoh session).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

use serde_json::json;
use std::time::Duration;
use wyrm_core::{Perm, Quality, Status, Value};
use wyrm_link_cloudflare::sim::{Sim, ACCOUNT, TOKEN, ZONE};
use wyrm_link_cloudflare::Cloudflare;
use wyrm_link_sdk::driver::Tree;
use wyrm_link_sdk::TestHarness;

type H = TestHarness<Cloudflare>;

const HOST: &str = "plant.example.com";
const DEV: &str = "acc/plant_example_com";

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

async fn start(sim: &Sim) -> H {
    let h = H::start(Tree(map(&[(
        "connections",
        map(&[(
            "acc",
            map(&[
                ("account_id", ACCOUNT.into()),
                ("api_token", TOKEN.into()),
                ("api_url", sim.url().into()),
                ("timeout_ms", Value::UInt(2000)),
            ]),
        )]),
    )])))
    .await;
    wait("connected", || {
        state(&h, "acc").as_deref() == Some("connected")
    })
    .await;
    h
}

fn state(h: &H, base: &str) -> Option<String> {
    match h.ctx().last(&format!("{base}/status"))?.v {
        Value::UInt(i) => wyrm_link_sdk::driver::NodeState::NAMES
            .get(usize::try_from(i).unwrap())
            .map(|s| (*s).to_owned()),
        _ => None,
    }
}

async fn wait(what: &str, mut f: impl FnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    while !f() {
        assert!(tokio::time::Instant::now() < deadline, "timeout: {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn publish(h: &H, extra: &[(&str, Value)]) -> Result<Value, (Status, String)> {
    let mut args = vec![("hostname", HOST.into()), ("zone_id", ZONE.into())];
    args.extend_from_slice(extra);
    invoke(h, "acc", "publish_gateway", map(&args)).await
}

async fn invoke(h: &H, node: &str, action: &str, args: Value) -> Result<Value, (Status, String)> {
    let mut all = h
        .invoke(node, action, args, Some(h.ptok(Perm::Config)))
        .await;
    let r = all.pop().expect("an answer");
    let v = r.value();
    match r.att.status {
        Some(wyrm_core::status::StatusCode::Known(Status::Ok)) => Ok(v.unwrap_or(Value::Null)),
        Some(wyrm_core::status::StatusCode::Known(s)) => Err((s, r.att.err.unwrap_or_default())),
        s => panic!("{action}: {s:?}"),
    }
}

fn get<'a>(v: &'a Value, k: &str) -> &'a Value {
    match v {
        Value::Map(m) => m.get(k).unwrap_or(&Value::Null),
        _ => panic!("no map: {v:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_gateway_is_published_and_its_tunnel_watched() {
    let sim = Sim::start("127.0.0.1:0").await.unwrap();
    let h = start(&sim).await;
    let r = publish(&h, &[]).await.unwrap();
    assert_eq!(get(&r, "url"), &Value::from("https://plant.example.com"));
    assert_eq!(get(&r, "created"), &Value::Bool(true));
    let Value::Str(id) = get(&r, "tunnel_id").clone() else {
        panic!("{r:?}")
    };
    // one route, to this host's loopback, and nothing else
    assert_eq!(
        sim.config(&id).unwrap(),
        json!({ "ingress": [
            { "hostname": HOST, "service": "http://127.0.0.1:8446" },
            { "service": "http_status:404" },
        ]})
    );
    let records = sim.records();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].content, format!("{id}.cfargotunnel.com"));
    assert!(records[0].proxied);
    // the name leads into the tunnel last
    assert!(
        sim.writes()[2].ends_with("/dns_records"),
        "{:?}",
        sim.writes()
    );

    // again: everything is there, nothing is sent
    let r = publish(&h, &[]).await.unwrap();
    assert_eq!(get(&r, "created"), &Value::Bool(false));
    assert_eq!(sim.writes().len(), 3);

    // the tunnel came in as a device; its points in one step
    wait("device", || state(&h, DEV).as_deref() == Some("connected")).await;
    invoke(&h, DEV, "create_points", map(&[])).await.unwrap();
    let last = |p: &str| h.ctx().last(&format!("{DEV}/tunnel/{p}")).map(|s| s.v);
    wait("inactive", || last("tunnel_status") == Some(Value::UInt(0))).await;
    assert_eq!(last("connections"), Some(Value::UInt(0)));

    // what the person starts cloudflared with
    let t = invoke(&h, DEV, "connector_token", map(&[])).await.unwrap();
    assert_eq!(
        get(&t, "token"),
        &Value::Str(format!("connector-token-of-{id}"))
    );
    sim.run_connector(&id);
    let list = invoke(&h, "acc", "list_tunnels", map(&[])).await.unwrap();
    let Value::Array(rows) = list else {
        panic!("{list:?}")
    };
    assert_eq!(get(&rows[0], "status"), &Value::from("healthy"));
    let routes = invoke(&h, DEV, "read_routes", map(&[])).await.unwrap();
    assert!(
        matches!(&routes, Value::Array(r) if r.len() == 2),
        "{routes:?}"
    );
    // a restart polls at once
    invoke(&h, DEV, "restart", map(&[])).await.unwrap();
    wait("healthy", || last("tunnel_status") == Some(Value::UInt(2))).await;
    wait("connections", || {
        last("connections") == Some(Value::UInt(4))
    })
    .await;
    assert_eq!(last("locations"), Some(Value::from("fra03, fra08, waw01")));
    assert_eq!(last("origin_ip"), Some(Value::from("203.0.113.7")));
    assert_eq!(last("connector_version"), Some(Value::from("2026.11.1")));

    // the tunnel deleted at Cloudflare: its device says so, the account stays
    sim.delete_tunnel(&id);
    invoke(&h, DEV, "restart", map(&[])).await.unwrap();
    wait("not good", || {
        h.ctx()
            .last(&format!("{DEV}/tunnel/tunnel_status"))
            .is_some_and(|s| s.q != Quality::Good)
    })
    .await;
    assert_eq!(state(&h, "acc").as_deref(), Some("connected"));
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cut_publish_is_finished_by_the_next() {
    let sim = Sim::start("127.0.0.1:0").await.unwrap();
    let h = start(&sim).await;
    for end in ["/configurations", "/dns_records"] {
        let method = if end == "/configurations" {
            "PUT"
        } else {
            "POST"
        };
        sim.fail_once(method, end);
        let (s, m) = publish(&h, &[]).await.unwrap_err();
        assert_eq!(s, Status::InternalError, "{m}");
        assert!(m.contains("Internal error"), "{m}");
        assert!(!m.contains(ACCOUNT) && !m.contains(TOKEN), "{m}");
        assert!(sim.records().is_empty(), "no name before all is there");
    }
    publish(&h, &[]).await.unwrap();
    assert_eq!((sim.tunnels().len(), sim.records().len()), (1, 1));
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_the_link_did_not_make_stays_as_it_is() {
    let sim = Sim::start("127.0.0.1:0").await.unwrap();
    sim.add_record("A", HOST, "198.51.100.1");
    let h = start(&sim).await;
    let (s, m) = publish(&h, &[]).await.unwrap_err();
    assert_eq!(s, Status::InvalidParameter, "{m}");
    assert!(sim.writes().is_empty(), "refused before anything is made");
    // a tunnel with another route
    let other = |host: &str| [("hostname", host.into()), ("tunnel_name", "shared".into())];
    publish(&h, &other("a.example.com")).await.unwrap();
    let before = sim.writes();
    let (s, m) = publish(&h, &other("b.example.com")).await.unwrap_err();
    assert_eq!((s, sim.writes()), (Status::InvalidParameter, before), "{m}");
    // the wrong zone is told
    let (s, m) = publish(&h, &[("hostname", "plant.other.org".into())])
        .await
        .unwrap_err();
    assert_eq!(s, Status::InvalidParameter);
    assert!(m.contains("plant.other.org.example.com"), "{m}");
    // refused before a request
    for (k, v) in [("hostname", "localhost"), ("zone_id", "../accounts")] {
        let (s, _) = publish(&h, &[(k, v.into())]).await.unwrap_err();
        assert_eq!(s, Status::InvalidParameter, "{k}");
    }
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_revoked_token_fails_the_account() {
    let sim = Sim::start("127.0.0.1:0").await.unwrap();
    let h = start(&sim).await;
    sim.revoke_token(true);
    let (s, m) = invoke(&h, "acc", "list_tunnels", map(&[]))
        .await
        .unwrap_err();
    assert_eq!(s, Status::PermissionDenied, "{m}");
    invoke(&h, "acc", "restart", map(&[])).await.unwrap();
    wait("not connected", || {
        state(&h, "acc").as_deref() != Some("connected")
    })
    .await;
    sim.revoke_token(false);
    wait("back", || state(&h, "acc").as_deref() == Some("connected")).await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mesh_node_is_made_and_leads_to_its_networks() {
    let sim = Sim::start("127.0.0.1:0").await.unwrap();
    let h = start(&sim).await;
    let make = |name: &str| invoke(&h, "acc", "create_mesh_node", map(&[("name", name.into())]));
    let r = make("plant").await.unwrap();
    assert_eq!(get(&r, "created"), &Value::Bool(true));
    let Value::Str(id) = get(&r, "node_id").clone() else {
        panic!("{r:?}")
    };
    // again: the same node
    let r = make("plant").await.unwrap();
    assert_eq!(
        (get(&r, "created"), get(&r, "node_id")),
        (&Value::Bool(false), &Value::Str(id.clone()))
    );
    make("edge").await.unwrap();
    assert_eq!(sim.writes().len(), 2);
    let (s, _) = make("Plant 1").await.unwrap_err();
    assert_eq!(s, Status::InvalidParameter);

    // both came in as devices; a node's state in the points of a tunnel
    for d in ["acc/plant", "acc/edge"] {
        wait(d, || state(&h, d).as_deref() == Some("connected")).await;
    }
    sim.run_connector(&id);
    let t = invoke(&h, "acc/plant", "connector_token", map(&[])).await;
    assert_eq!(
        get(&t.unwrap(), "token"),
        &Value::Str(format!("node-token-of-{id}"))
    );
    invoke(&h, "acc/plant", "create_points", map(&[]))
        .await
        .unwrap();
    let last = |p: &str| h.ctx().last(&format!("acc/plant/tunnel/{p}")).map(|s| s.v);
    wait("healthy", || last("tunnel_status") == Some(Value::UInt(2))).await;
    wait("connections", || {
        last("connections") == Some(Value::UInt(4))
    })
    .await;

    // the plant's network behind it
    let net = |n: &str| map(&[("network", n.into())]);
    let r = invoke(&h, "acc/plant", "open_route", net("192.168.10.0/24")).await;
    assert_eq!(get(&r.unwrap(), "created"), &Value::Bool(true));
    let r = invoke(&h, "acc/plant", "open_route", net("192.168.10.0/24")).await;
    assert_eq!(get(&r.unwrap(), "created"), &Value::Bool(false));
    let want = vec![("192.168.10.0/24".to_owned(), id.clone())];
    assert_eq!(sim.networks(), want);
    let r = invoke(&h, "acc/plant", "read_routes", map(&[])).await;
    let Value::Array(rows) = r.unwrap() else {
        panic!("no list")
    };
    assert_eq!(get(&rows[0], "network"), &Value::from("192.168.10.0/24"));

    // another node neither takes nor removes it, and a public network goes nowhere
    let (_, m) = invoke(&h, "acc/edge", "open_route", net("192.168.10.0/24"))
        .await
        .unwrap_err();
    assert!(m.contains("already have a route"), "{m}");
    let (s, _) = invoke(&h, "acc/edge", "close_route", net("192.168.10.0/24"))
        .await
        .unwrap_err();
    assert_eq!(s, Status::NotFound);
    let (s, _) = invoke(&h, "acc/plant", "open_route", net("0.0.0.0/0"))
        .await
        .unwrap_err();
    assert_eq!(s, Status::InvalidParameter);
    assert_eq!(sim.networks(), want);
    invoke(&h, "acc/plant", "close_route", net("192.168.10.0/24"))
        .await
        .unwrap();
    assert!(sim.networks().is_empty());

    let r = invoke(&h, "acc", "list_mesh_nodes", map(&[])).await;
    assert!(matches!(&r, Ok(Value::Array(a)) if a.len() == 2), "{r:?}");
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_kept_before_there_were_kinds_is_a_tunnel() {
    let sim = Sim::start("127.0.0.1:0").await.unwrap();
    let old = map(&[("tunnel_id", "f70ff985-a4ef-4643-bbbc-4a0ed4fc8415".into())]);
    let conn = map(&[
        ("account_id", ACCOUNT.into()),
        ("api_token", TOKEN.into()),
        ("api_url", sim.url().into()),
        ("devices", map(&[("old", old)])),
    ]);
    let h = H::start(Tree(map(&[("connections", map(&[("acc", conn)]))]))).await;
    wait("asked as a tunnel", || {
        let asked = sim.requests();
        asked
            .iter()
            .any(|r| r.ends_with("/cfd_tunnel/f70ff985-a4ef-4643-bbbc-4a0ed4fc8415"))
    })
    .await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_way_that_does_not_close_keeps_no_other_open() {
    let sim = Sim::start("127.0.0.1:0").await.unwrap();
    let h = start(&sim).await;
    publish(&h, &[]).await.unwrap();
    wait("tunnel", || state(&h, DEV).as_deref() == Some("connected")).await;
    for a in ["192.168.10.5", "192.168.10.6"] {
        let args = map(&[("address", a.into())]);
        invoke(&h, DEV, "open_access", args).await.unwrap();
        let ended = "WYRM access until 2026-12-27T00:00:00Z";
        sim.comment(&format!("{a}/32"), Some(ended)).unwrap();
    }
    sim.fail_once("DELETE", "");
    invoke(&h, "acc", "restart", map(&[])).await.unwrap();
    wait("the other closed", || sim.networks().len() == 1).await;
    assert!(sim.comment("192.168.10.5/32", None).is_some());
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn access_to_one_address_ends_by_itself() {
    const PLC: &str = "192.168.10.5";
    const NET: &str = "192.168.10.5/32";
    let sim = Sim::start("127.0.0.1:0").await.unwrap();
    let h = start(&sim).await;
    publish(&h, &[]).await.unwrap();
    invoke(
        &h,
        "acc",
        "create_mesh_node",
        map(&[("name", "node".into())]),
    )
    .await
    .unwrap();
    for d in [DEV, "acc/node"] {
        wait(d, || state(&h, d).as_deref() == Some("connected")).await;
    }
    let open = |dev: &'static str, address: &str, minutes: u64| {
        let args = map(&[
            ("address", address.into()),
            ("minutes", Value::UInt(minutes)),
        ]);
        invoke(&h, dev, "open_access", args)
    };
    // through a tunnel, and again for longer: one route with a later end
    let first = open(DEV, PLC, 5).await.unwrap();
    let again = open(DEV, PLC, 60).await.unwrap();
    assert_ne!(get(&first, "until"), get(&again, "until"));
    assert_eq!(sim.networks().len(), 1);
    let Value::Str(until) = get(&again, "until") else {
        panic!("{again:?}")
    };
    let mark = format!("WYRM access until {until}");
    assert_eq!(sim.comment(NET, None), Some(mark));
    invoke(&h, DEV, "create_points", map(&[])).await.unwrap();
    let shown = format!("{PLC} until {until}");
    wait("shown", || {
        let v = h.ctx().last(&format!("{DEV}/tunnel/open_access"));
        v.map(|s| s.v) == Some(Value::Str(shown.clone()))
    })
    .await;
    // one private address, for a day at most
    for (address, minutes) in [
        ("192.168.10.0/24", 60),
        ("8.8.8.8", 60),
        (PLC, 1441),
        (PLC, 0),
    ] {
        let (s, m) = open(DEV, address, minutes).await.unwrap_err();
        assert_eq!(s, Status::InvalidParameter, "{address} {minutes}: {m}");
    }

    // its end has come: closed with the next look, which a new connection takes at once;
    // a route without an end stays
    let net = map(&[("network", "192.168.20.7".into())]);
    invoke(&h, "acc/node", "open_route", net).await.unwrap();
    sim.comment(NET, Some("WYRM access until 2026-12-27T00:00:00Z"));
    invoke(&h, "acc", "restart", map(&[])).await.unwrap();
    wait("closed", || sim.comment(NET, None).is_none()).await;
    assert_eq!(sim.networks().len(), 1);

    // the two kinds of routes do not touch each other
    wait("node", || {
        state(&h, "acc/node").as_deref() == Some("connected")
    })
    .await;
    let (s, _) = open("acc/node", "192.168.20.7", 60).await.unwrap_err();
    assert_eq!(s, Status::InvalidParameter);
    let args = |a: &str| map(&[("address", a.into())]);
    let (s, _) = invoke(&h, "acc/node", "close_access", args("192.168.20.7"))
        .await
        .unwrap_err();
    assert_eq!(s, Status::NotFound);
    open("acc/node", PLC, 60).await.unwrap();
    let net = map(&[("network", NET.into())]);
    let (s, _) = invoke(&h, "acc/node", "open_route", net).await.unwrap_err();
    assert_eq!(s, Status::InvalidParameter);
    // closed by hand before its end
    invoke(&h, "acc/node", "close_access", args(PLC))
        .await
        .unwrap();
    assert!(sim.comment(NET, None).is_none());
    h.stop().await;
}
