//! SunSpec on the modbus link (ADR 0065) against the simulator's inverter.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

use std::time::Duration;
use wyrm_core::{Perm, Quality, Status, Value};
use wyrm_link_modbus::{sim, Modbus};
use wyrm_link_sdk::driver::Tree;
use wyrm_link_sdk::TestHarness;

type H = TestHarness<Modbus>;

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

fn tree(port: u16) -> Tree {
    let d = map(&[
        ("unit", Value::UInt(1)),
        ("ping", "none".into()),
        ("points", map(&[])),
    ]);
    let c = map(&[
        ("host", "127.0.0.1".into()),
        ("port", Value::UInt(port.into())),
        ("timeout_ms", Value::UInt(500)),
        ("devices", map(&[("inv", d)])),
    ]);
    Tree(map(&[("connections", map(&[("c1", c)]))]))
}

async fn wait(what: &str, mut f: impl FnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while !f() {
        assert!(tokio::time::Instant::now() < deadline, "timeout: {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn connected(h: &H) -> bool {
    matches!(h.ctx().last("c1/status").map(|s| s.v), Some(Value::UInt(i))
        if wyrm_link_sdk::driver::NodeState::NAMES.get(i as usize) == Some(&"connected"))
}

async fn act(h: &H, action: &str, args: Value, perm: Perm) -> (Option<Status>, Value, String) {
    let mut r = h.invoke("c1/inv", action, args, Some(h.ptok(perm))).await;
    assert_eq!(r.len(), 1, "{action}: one reply");
    let r = r.remove(0);
    let msg = r
        .att
        .err
        .as_ref()
        .map(|e| format!("{e:?}"))
        .unwrap_or_default();
    let status = match r.att.status {
        Some(wyrm_core::status::StatusCode::Known(s)) => Some(s),
        _ => None,
    };
    (status, r.value().unwrap_or(Value::Null), msg)
}

fn get<'a>(v: &'a Value, k: &str) -> &'a Value {
    match v {
        Value::Map(m) => m.get(k).unwrap_or_else(|| panic!("no {k} in {m:?}")),
        other => panic!("not a map: {other:?}"),
    }
}

fn strs(v: &Value) -> Vec<String> {
    match v {
        Value::Array(a) => a
            .iter()
            .map(|x| match x {
                Value::Str(s) => s.clone(),
                other => panic!("not a string: {other:?}"),
            })
            .collect(),
        other => panic!("not an array: {other:?}"),
    }
}

async fn start() -> (H, sim::Device) {
    let (addr, dev, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    dev.lock().unwrap().region = Some(sim::sunspec_inverter().unwrap());
    let h = H::start(tree(addr.port())).await;
    wait("connected", || connected(&h)).await;
    // the server task lives as long as the test
    std::mem::forget(_task);
    (h, dev)
}

fn last(h: &H, p: &str) -> Option<wyrm_core::Sample> {
    h.ctx().last(&format!("c1/inv/sunspec/{p}"))
}

fn near(v: &Value, want: f64) -> bool {
    v.as_f64().is_some_and(|x| (x - want).abs() < 1e-9)
}

#[tokio::test(flavor = "multi_thread")]
async fn scan_finds_the_models_and_the_identification() {
    let (h, _dev) = start().await;
    let (s, v, m) = act(&h, "sunspec_scan", map(&[]), Perm::Read).await;
    assert_eq!(s, Some(Status::Ok), "{m}");
    assert_eq!(get(&v, "base"), &Value::UInt(40_000));
    let Value::Array(models) = get(&v, "models") else {
        panic!()
    };
    let ids: Vec<&Value> = models.iter().map(|m| get(m, "id")).collect();
    assert_eq!(
        ids,
        [1u64, 103, 160, 802]
            .map(Value::UInt)
            .iter()
            .collect::<Vec<_>>()
    );
    assert_eq!(get(&models[1], "prefix"), &Value::from("inverter"));
    assert_eq!(get(&models[1], "addr"), &Value::UInt(40_002 + 68));
    let common = get(&v, "common");
    assert_eq!(get(common, "manufacturer"), &Value::from("WYRM"));
    assert_eq!(get(common, "model"), &Value::from("SIM-INV-10K"));
    assert_eq!(get(common, "serial"), &Value::from("SN0001"));
    // the scan only reads
    let (_, meta) = h.meta("c1/inv").await;
    let acts = meta.unwrap().actions.unwrap();
    assert_eq!(acts["sunspec_scan"].level, Some(Perm::Read));
    assert_eq!(acts["create_from_sunspec"].level, Some(Perm::Config));
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn no_marker_is_not_found() {
    let (addr, _dev, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let h = H::start(tree(addr.port())).await;
    wait("connected", || connected(&h)).await;
    let (s, _, m) = act(&h, "sunspec_scan", map(&[]), Perm::Read).await;
    assert_eq!(s, Some(Status::NotFound), "{m}");
    assert!(m.contains("40000, 0, 50000"), "{m}");
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn create_makes_scaled_points_and_merges_again() {
    let (h, dev) = start().await;
    let args = map(&[("poll_s", Value::Float(0.05))]);
    let (s, v, m) = act(&h, "create_from_sunspec", args.clone(), Perm::Config).await;
    assert_eq!(s, Some(Status::Ok), "{m}");
    assert_eq!(get(&v, "name"), &Value::from("sunspec"));
    let models = strs(get(&v, "models"));
    assert_eq!(models, ["common", "inverter", "mppt", "battery"]);
    let created = strs(get(&v, "created"));
    let has = |p: &str| created.iter().any(|c| c.ends_with(&format!("/{p}")));
    assert!(has("inverter_w") && has("mppt_module_1_dcv") && has("battery_soc"));
    assert!(has("common_mn"));
    // not implemented now: left out; scale factors and headers make no point
    assert!(!has("inverter_v_ar") && !has("battery_soh") && !has("mppt_module_2_dca"));
    assert!(!has("inverter_w_sf") && !has("inverter_id") && !has("common_pad"));
    // polled at once, scaled by their scale factors
    wait("values", || {
        last(&h, "inverter_w").is_some() && last(&h, "mppt_module_1_dcv").is_some()
    })
    .await;
    assert!(near(&last(&h, "inverter_w").unwrap().v, 3150.0));
    assert!(near(&last(&h, "inverter_a").unwrap().v, 42.1));
    assert!(near(&last(&h, "inverter_hz").unwrap().v, 50.01));
    assert!(near(&last(&h, "inverter_wh").unwrap().v, 12_345.0));
    assert!(near(&last(&h, "mppt_module_1_dca").unwrap().v, 8.12));
    assert!(near(&last(&h, "battery_soc").unwrap().v, 87.5));
    assert_eq!(last(&h, "common_mn").unwrap().v, Value::from("WYRM"));
    assert_eq!(
        last(&h, "mppt_module_1_id_str").unwrap().v,
        Value::from("PV1")
    );
    let (_, meta) = h.meta("c1/inv/sunspec/inverter_w").await;
    assert_eq!(
        meta.unwrap().unit,
        Some(wyrm_core::meta::TextOrCode::Text("W".into()))
    );

    // a changed scale factor scales the next poll
    {
        let mut t = dev.lock().unwrap();
        let r = t.region.as_mut().unwrap();
        // W_SF of model 103: ID at 40070, W at +14, W_SF at +15
        r.words[40_070 - 40_000 + 15] = 0;
    }
    wait("rescaled", || {
        last(&h, "inverter_w").is_some_and(|s| near(&s.v, 315.0))
    })
    .await;

    // a value that turns "not implemented" is an error, not a number
    {
        let mut t = dev.lock().unwrap();
        let r = t.region.as_mut().unwrap();
        r.words[40_070 - 40_000 + 14] = 0x8000;
    }
    wait("not implemented", || {
        last(&h, "inverter_w").is_some_and(|s| s.q != Quality::Good)
    })
    .await;

    // again: every point is there, nothing new, nothing changed
    let (s, v, m) = act(&h, "create_from_sunspec", args, Perm::Config).await;
    assert_eq!(s, Some(Status::Ok), "{m}");
    assert!(strs(get(&v, "created")).is_empty());
    assert!(strs(get(&v, "skipped")).contains(&"inverter_a".to_owned()));
    // config only
    let (s, _, _) = act(&h, "create_from_sunspec", map(&[]), Perm::Write).await;
    assert_eq!(s, Some(Status::PermissionDenied));
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_selected_model_with_writable_settings_writes_through_its_scale_factor() {
    let (h, dev) = start().await;
    let args = map(&[
        ("select", "battery".into()),
        ("folder", "bat".into()),
        ("writable", Value::Bool(true)),
        ("poll_s", Value::Float(0.05)),
    ]);
    let (s, v, m) = act(&h, "create_from_sunspec", args, Perm::Config).await;
    assert_eq!(s, Some(Status::Ok), "{m}");
    assert_eq!(strs(get(&v, "models")), ["battery"]);
    let key = "c1/inv/bat/battery_soc_rsv_min";
    wait("polled", || h.ctx().last(key).is_some()).await;
    let (_, meta) = h.meta(key).await;
    assert_eq!(
        meta.unwrap().writable,
        Some(wyrm_core::meta::Writable::Write)
    );
    // SoC_SF = -1: 15.5 % is 155 on the wire
    let r = h
        .set(key, Value::Float(15.5), Some(h.ptok(Perm::Write)))
        .await;
    assert!(r.err.is_none(), "{r:?}");
    let at = {
        // battery 802 after common (68), inverter (52), mppt (50): SoCRsvMin
        // is its 9th register after ID and L
        40_002 + 68 + 52 + 50 + 2 + 8
    };
    wait("written", || {
        let t = dev.lock().unwrap();
        t.region.as_ref().unwrap().words[at - 40_000] == 155
    })
    .await;
    h.stop().await;
}
