//! The link against a real Cloudflare account, only when it is named: `CLOUDFLARE_LIVE_ACCOUNT`,
//! `CLOUDFLARE_LIVE_ZONE`, `CLOUDFLARE_LIVE_TOKEN`, `CLOUDFLARE_LIVE_HOST` (a free name of the
//! zone). It makes a tunnel, a DNS record and a Mesh node and does not delete them: the link has
//! no action for that. Its routes it closes itself.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use std::time::Duration;
use wyrm_core::{Perm, Status, Value};
use wyrm_link_cloudflare::Cloudflare;
use wyrm_link_sdk::driver::Tree;
use wyrm_link_sdk::TestHarness;

type H = TestHarness<Cloudflare>;

fn map(kv: &[(&str, Value)]) -> Value {
    let all = kv.iter().map(|(k, v)| ((*k).to_owned(), v.clone()));
    Value::Map(all.collect())
}

async fn wait(what: &str, bound: u64, mut f: impl FnMut() -> bool) {
    let start = tokio::time::Instant::now();
    while !f() {
        let waited = start.elapsed();
        assert!(waited < Duration::from_secs(bound), "timeout: {what}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    println!("{what}: {} ms", start.elapsed().as_millis());
}

async fn invoke(h: &H, node: &str, action: &str, args: &[(&str, Value)]) -> Result<Value, String> {
    let token = Some(h.ptok(Perm::Config));
    let r = h.invoke(node, action, map(args), token).await.pop();
    let r = r.expect("an answer");
    let v = r.value().unwrap_or(Value::Null);
    match r.att.status {
        Some(wyrm_core::status::StatusCode::Known(Status::Ok)) => Ok(v),
        s => Err(format!("{s:?}: {}", r.att.err.unwrap_or_default())),
    }
}

/// `connected` in the enum of a node's state.
fn connected(h: &H, base: &str) -> bool {
    let at = wyrm_link_sdk::driver::NodeState::NAMES;
    let v = h.ctx().last(&format!("{base}/status")).map(|s| s.v);
    matches!(v, Some(Value::UInt(i)) if at.get(usize::try_from(i).unwrap()) == Some(&"connected"))
}

fn get<'a>(v: &'a Value, k: &str) -> &'a Value {
    match v {
        Value::Map(m) => m.get(k).unwrap_or(&Value::Null),
        _ => panic!("no map: {v:?}"),
    }
}

fn rows(v: &Value) -> usize {
    match v {
        Value::Array(a) => a.len(),
        _ => panic!("no list: {v:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a Cloudflare account and seven minutes"]
async fn a_real_account() {
    let var = |n: &str| std::env::var(format!("CLOUDFLARE_LIVE_{n}")).ok();
    let (Some(account), Some(zone), Some(token), Some(host)) =
        (var("ACCOUNT"), var("ZONE"), var("TOKEN"), var("HOST"))
    else {
        panic!("name the account: see the top of this file")
    };
    let conn = map(&[("account_id", account.into()), ("api_token", token.into())]);
    let h = H::start(Tree(map(&[("connections", map(&[("acc", conn)]))]))).await;
    wait("account connected", 30, || connected(&h, "acc")).await;

    // the gateway's tunnel, twice: made once
    let args = [("hostname", host.as_str().into()), ("zone_id", zone.into())];
    let r = invoke(&h, "acc", "publish_gateway", &args).await.unwrap();
    assert_eq!(get(&r, "created"), &Value::Bool(true));
    let r = invoke(&h, "acc", "publish_gateway", &args).await.unwrap();
    assert_eq!(get(&r, "created"), &Value::Bool(false));
    let Value::Str(device) = get(&r, "device") else {
        panic!("no device: {r:?}")
    };
    let dev = format!("acc/{device}");
    wait("tunnel connected", 30, || connected(&h, &dev)).await;

    // a Mesh node, twice: made once
    let node = [("name", "wyrm-live-test".into())];
    let r = invoke(&h, "acc", "create_mesh_node", &node).await.unwrap();
    assert_eq!(get(&r, "created"), &Value::Bool(true));
    let r = invoke(&h, "acc", "create_mesh_node", &node).await.unwrap();
    assert_eq!(get(&r, "created"), &Value::Bool(false));
    let mesh = "acc/wyrm-live-test";
    wait("node connected", 30, || connected(&h, mesh)).await;

    for d in [dev.as_str(), mesh] {
        let t = invoke(&h, d, "connector_token", &[]).await.unwrap();
        assert!(matches!(get(&t, "token"), Value::Str(s) if s.len() > 20));
        invoke(&h, d, "create_points", &[]).await.unwrap();
        let last = |p: &str| h.ctx().last(&format!("{d}/tunnel/{p}")).map(|s| s.v);
        for p in ["tunnel_status", "connections", "origin_ip", "open_access"] {
            wait(&format!("{p} read"), 60, || last(p).is_some()).await;
            println!("{p} = {:?}", last(p));
        }
    }

    // a route of a node, and its end
    let net = [("network", "10.254.253.0/24".into())];
    let r = invoke(&h, mesh, "open_route", &net).await.unwrap();
    assert_eq!(get(&r, "created"), &Value::Bool(true));
    let all = invoke(&h, mesh, "read_routes", &[]).await.unwrap();
    assert_eq!(rows(&all), 1);
    invoke(&h, mesh, "close_route", &net).await.unwrap();

    // access for five minutes, through both kinds, moved and closed by hand
    for (d, a) in [(dev.as_str(), "10.254.252.7"), (mesh, "10.254.252.8")] {
        let args = [("address", a.into()), ("minutes", Value::UInt(5))];
        let first = invoke(&h, d, "open_access", &args).await.unwrap();
        println!("open {first:?}");
        let args = [("address", a.into()), ("minutes", Value::UInt(6))];
        let moved = invoke(&h, d, "open_access", &args).await.unwrap();
        assert_ne!(get(&first, "until"), get(&moved, "until"));
        let shown = || h.ctx().last(&format!("{d}/tunnel/open_access"));
        wait(
            "access shown",
            60,
            || matches!(shown().map(|s| s.v), Some(Value::Str(s)) if s.starts_with(a)),
        )
        .await;
        invoke(&h, d, "close_access", &[("address", a.into())])
            .await
            .unwrap();
    }

    // and one that ends by itself
    let a = "10.254.252.9";
    let args = [("address", a.into()), ("minutes", Value::UInt(5))];
    invoke(&h, &dev, "open_access", &args).await.unwrap();
    println!("opened for 5 minutes");
    let shown = || h.ctx().last(&format!("{dev}/tunnel/open_access"));
    wait(
        "access shown",
        60,
        || matches!(shown().map(|s| s.v), Some(Value::Str(s)) if s.starts_with(a)),
    )
    .await;
    wait("closed by itself", 400, || {
        shown().map(|s| s.v) == Some(Value::Str(String::new()))
    })
    .await;
    h.stop().await;
}

/// The same names; `CLOUDFLARE_LIVE_HOST` is published here and stays. Somebody starts
/// `cloudflared` with the tunnel's token within ten minutes and stops it after "healthy".
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a Cloudflare account and a connector started by hand"]
async fn a_real_connector() {
    let var = |n: &str| std::env::var(format!("CLOUDFLARE_LIVE_{n}")).ok();
    let (Some(account), Some(zone), Some(token), Some(host)) =
        (var("ACCOUNT"), var("ZONE"), var("TOKEN"), var("HOST"))
    else {
        panic!("name the account: see the top of this file")
    };
    let conn = map(&[("account_id", account.into()), ("api_token", token.into())]);
    let h = H::start(Tree(map(&[("connections", map(&[("acc", conn)]))]))).await;
    wait("account connected", 30, || connected(&h, "acc")).await;
    let args = [("hostname", host.as_str().into()), ("zone_id", zone.into())];
    let r = invoke(&h, "acc", "publish_gateway", &args).await.unwrap();
    println!("created: {:?}", get(&r, "created"));
    let Value::Str(device) = get(&r, "device") else {
        panic!("no device: {r:?}")
    };
    let dev = format!("acc/{device}");
    wait("tunnel connected", 30, || connected(&h, &dev)).await;
    invoke(&h, &dev, "create_points", &[]).await.unwrap();
    let last = |p: &str| h.ctx().last(&format!("{dev}/tunnel/{p}")).map(|s| s.v);
    let four = || matches!(last("connections"), Some(Value::UInt(4)));
    wait("four connections", 600, four).await;
    for p in [
        "tunnel_status",
        "locations",
        "connected_since",
        "connector_version",
    ] {
        println!("{p} = {:?}", last(p));
    }
    // an address is a person's or a plant's: only that there is one
    assert!(matches!(last("origin_ip"), Some(Value::Str(s)) if !s.is_empty()));
    h.stop().await;
}
