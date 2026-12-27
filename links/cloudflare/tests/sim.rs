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
