//! Secure Authentication v5 (`sav5`) end to end: the link's master against
//! the outstation simulator and against the link's own outstation side
//! (`tcp_server`), over TCP on loopback (`TestHarness`: in-memory Zenoh
//! session).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use wyrm_core::{Perm, Quality, Status, Value};
use wyrm_link_dnp3::objects::PointType;
use wyrm_link_dnp3::sav5::{MacAlgo, OutstationCfg, UpdateKey};
use wyrm_link_dnp3::sim::{self, Config, Outstation};
use wyrm_link_dnp3::Dnp3;
use wyrm_link_sdk::driver::Tree;
use wyrm_link_sdk::TestHarness;

type H = TestHarness<Dnp3>;

const KEY: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
const OTHER_KEY: &str = "ff0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

fn pt(ty: &str, index: u64, extra: &[(&str, Value)]) -> Value {
    let mut kv = vec![
        ("type", Value::from(ty)),
        ("index", Value::UInt(index)),
        ("poll_s", Value::Float(0.1)),
    ];
    kv.extend_from_slice(extra);
    map(&kv)
}

const WRITABLE: (&str, Value) = ("writable", Value::Bool(true));

fn points() -> Value {
    map(&[
        ("ai_0", pt("analog_input", 0, &[])),
        ("bo_0", pt("binary_output", 0, &[WRITABLE])),
    ])
}

/// An outstation device with SAv5 under `key`.
fn dev(key: &str, extra: &[(&str, Value)]) -> Value {
    let mut kv = vec![
        ("outstation_address", Value::UInt(1024)),
        ("event_s", Value::Float(0.2)),
        ("sav5", Value::Bool(true)),
        ("update_key", Value::from(key)),
        ("points", points()),
    ];
    kv.extend_from_slice(extra);
    map(&kv)
}

fn client(port: u16, device: Value) -> Value {
    map(&[
        ("kind", "tcp_client".into()),
        ("host", "127.0.0.1".into()),
        ("port", Value::UInt(port.into())),
        ("timeout_ms", Value::UInt(1000)),
        ("devices", map(&[("d1", device)])),
    ])
}

fn sim_cfg(aggressive: bool) -> Config {
    Config {
        sav5: Some(Arc::new(OutstationCfg {
            user: 1,
            key: UpdateKey::parse(KEY).unwrap(),
            mac: MacAlgo::Sha256Trunc16,
            change_after: Duration::from_secs(900),
            change_count: 1000,
            aggressive,
            reply_wait: Duration::from_secs(5),
        })),
        ..Config::default()
    }
}

fn sim_tree(sim: &Outstation, device: Value) -> Tree {
    let port = sim.addr().unwrap().port();
    Tree(map(&[(
        "connections",
        map(&[("c1", client(port, device))]),
    )]))
}

async fn wait(what: &str, mut f: impl FnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    while !f() {
        assert!(tokio::time::Instant::now() < deadline, "timeout: {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn val(h: &H, p: &str) -> Option<Value> {
    h.ctx().last(p).map(|s| s.v)
}

fn count(h: &H, p: &str) -> u64 {
    match val(h, p) {
        Some(Value::UInt(n)) => n,
        _ => 0,
    }
}

fn status(a: &wyrm_core::Attachment) -> Option<Status> {
    match a.status? {
        wyrm_core::status::StatusCode::Known(s) => Some(s),
        _ => None,
    }
}

async fn set(h: &H, p: &str, v: impl Into<Value>) -> (Option<Status>, String) {
    let a = h.set(p, v, Some(h.ptok(Perm::Write))).await;
    (status(&a), a.err.unwrap_or_default())
}

fn stat(sim: &Outstation, f: impl Fn(&wyrm_link_dnp3::sav5::Stats) -> u64) -> u64 {
    sim.with(|s| f(&s.sav5_stats))
}

#[tokio::test(flavor = "multi_thread")]
async fn the_master_authenticates_to_the_simulator() {
    let sim = sim::listen("127.0.0.1:0", sim_cfg(false)).await.unwrap();
    sim.set(PointType::AnalogInput, 0, 21.0);
    let h = H::start(sim_tree(&sim, dev(KEY, &[]))).await;
    // the session start's writes (restart bit, unsolicited off) are
    // critical: they pass only once authenticated
    wait("ai_0", || val(&h, "c1/d1/ai_0") == Some(Value::Float(21.0))).await;
    wait("restart cleared", || !sim.with(|s| s.restart)).await;
    assert_eq!(set(&h, "c1/d1/bo_0", true).await.0, Some(Status::Ok));
    assert_eq!(sim.value(PointType::BinaryOutput, 0), Some(1.0));
    let keys = stat(&sim, |s| s.key_changes.load(Ordering::Relaxed));
    let challenges = stat(&sim, |s| s.challenges.load(Ordering::Relaxed));
    assert!(keys >= 1, "keys changed {keys}");
    assert!(challenges >= 2, "challenges {challenges}");
    assert_eq!(stat(&sim, |s| s.failures.load(Ordering::Relaxed)), 0);
    // the master's diagnostics say the same
    wait("diagnostics", || {
        count(&h, "c1/d1/auth_key_changes") >= 1 && count(&h, "c1/d1/auth_challenges") >= 2
    })
    .await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn another_update_key_is_refused_honestly() {
    let sim = sim::listen("127.0.0.1:0", sim_cfg(false)).await.unwrap();
    let h = H::start(sim_tree(&sim, dev(OTHER_KEY, &[]))).await;
    // the outstation refuses the key change: the device fails, its points
    // are bad, nothing critical ran
    wait("device error", || {
        matches!(val(&h, "c1/d1/error"), Some(Value::Str(e)) if e.contains("AUTHENTICATION_FAILED"))
    })
    .await;
    wait("ai_0 bad", || {
        h.ctx()
            .last("c1/d1/ai_0")
            .is_none_or(|s| s.q != Quality::Good)
    })
    .await;
    let (st, msg) = set(&h, "c1/d1/bo_0", true).await;
    assert_ne!(st, Some(Status::Ok));
    assert!(!msg.is_empty());
    assert_eq!(sim.value(PointType::BinaryOutput, 0), Some(0.0));
    assert!(sim.with(|s| s.restart), "the restart bit was never cleared");
    assert!(stat(&sim, |s| s.failures.load(Ordering::Relaxed)) >= 1);
    wait("failures counted", || count(&h, "c1/d1/auth_failures") >= 1).await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn aggressive_mode_skips_the_challenge() {
    let sim = sim::listen("127.0.0.1:0", sim_cfg(true)).await.unwrap();
    let h = H::start(sim_tree(
        &sim,
        dev(KEY, &[("sav5_aggressive", Value::Bool(true))]),
    ))
    .await;
    wait("restart cleared", || !sim.with(|s| s.restart)).await;
    for on in [true, false, true] {
        assert_eq!(set(&h, "c1/d1/bo_0", on).await.0, Some(Status::Ok));
        let want = if on { 1.0 } else { 0.0 };
        assert_eq!(sim.value(PointType::BinaryOutput, 0), Some(want));
    }
    assert!(stat(&sim, |s| s.aggressive.load(Ordering::Relaxed)) >= 3);
    assert_eq!(stat(&sim, |s| s.failures.load(Ordering::Relaxed)), 0);
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_master_without_sav5_cannot_command_an_outstation_that_asks_for_it() {
    let sim = sim::listen("127.0.0.1:0", sim_cfg(false)).await.unwrap();
    sim.set(PointType::AnalogInput, 0, 5.0);
    let plain = map(&[
        ("outstation_address", Value::UInt(1024)),
        ("event_s", Value::Float(0.2)),
        ("points", points()),
    ]);
    let h = H::start(sim_tree(&sim, plain)).await;
    // the session start's critical writes are challenged and fail
    wait("device error", || {
        matches!(val(&h, "c1/d1/error"), Some(Value::Str(e)) if e.contains("Secure Authentication is off"))
    })
    .await;
    assert_eq!(sim.value(PointType::BinaryOutput, 0), Some(0.0));
    h.stop().await;
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// The link's outstation side with SAv5 (`key`) and the link's master.
fn link_tree(port: u16, server_key: &str, device: Value) -> Tree {
    let served = map(&[
        ("ai_0", pt("analog_input", 0, &[])),
        (
            "bo_0",
            pt(
                "binary_output",
                0,
                &[("writable_by_master", Value::Bool(true))],
            ),
        ),
    ]);
    let server = map(&[
        ("kind", "tcp_server".into()),
        ("listen_port", Value::UInt(port.into())),
        ("timeout_ms", Value::UInt(1000)),
        ("sav5", Value::Bool(true)),
        ("update_key", Value::from(server_key)),
        ("sav5_aggressive", Value::Bool(true)),
        (
            "devices",
            map(&[(
                "o1",
                map(&[
                    ("outstation_address", Value::UInt(1024)),
                    ("points", served),
                ]),
            )]),
        ),
    ]);
    Tree(map(&[(
        "connections",
        map(&[("srv", server), ("c1", client(port, device))]),
    )]))
}

#[tokio::test(flavor = "multi_thread")]
async fn the_link_master_and_the_link_outstation_both_speak_sav5() {
    let port = free_port();
    let device = dev(KEY, &[("sav5_aggressive", Value::Bool(true))]);
    let h = H::start(link_tree(port, KEY, device)).await;
    assert_eq!(set(&h, "srv/o1/ai_0", 7.0).await.0, Some(Status::Ok));
    wait("ai_0", || val(&h, "c1/d1/ai_0") == Some(Value::Float(7.0))).await;
    assert_eq!(set(&h, "c1/d1/bo_0", true).await.0, Some(Status::Ok));
    wait("bo_0 in the tree", || {
        val(&h, "srv/o1/bo_0") == Some(Value::Bool(true))
    })
    .await;
    assert_eq!(set(&h, "c1/d1/bo_0", false).await.0, Some(Status::Ok));
    wait("bo_0 off", || {
        val(&h, "srv/o1/bo_0") == Some(Value::Bool(false))
    })
    .await;
    // both sides count: the server's challenges and key change
    wait("server counters", || {
        count(&h, "srv/auth_key_changes") >= 1 && count(&h, "srv/auth_challenges") >= 1
    })
    .await;
    wait("master counters", || count(&h, "c1/auth_aggressive") >= 1).await;
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_link_outstation_refuses_another_key() {
    let port = free_port();
    let h = H::start(link_tree(port, OTHER_KEY, dev(KEY, &[]))).await;
    set(&h, "srv/o1/ai_0", 1.0).await;
    wait("device error", || {
        matches!(val(&h, "c1/d1/error"), Some(Value::Str(e)) if e.contains("AUTHENTICATION_FAILED"))
    })
    .await;
    let (st, _) = set(&h, "c1/d1/bo_0", true).await;
    assert_ne!(st, Some(Status::Ok));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_ne!(val(&h, "srv/o1/bo_0"), Some(Value::Bool(true)));
    h.stop().await;
}

/// Keys due for a change after every authentication: the change never comes
/// between a SELECT and its OPERATE.
#[tokio::test(flavor = "multi_thread")]
async fn a_key_change_waits_for_the_operate_of_a_select() {
    let port = free_port();
    let device = dev(KEY, &[("sav5_key_change_count", Value::UInt(1))]);
    let h = H::start(link_tree(port, KEY, device)).await;
    assert_eq!(set(&h, "srv/o1/ai_0", 7.0).await.0, Some(Status::Ok));
    wait("ai_0", || val(&h, "c1/d1/ai_0") == Some(Value::Float(7.0))).await;
    for on in [true, false, true] {
        assert_eq!(
            set(&h, "c1/d1/bo_0", on).await,
            (Some(Status::Ok), String::new())
        );
        wait("bo_0 in the tree", || {
            val(&h, "srv/o1/bo_0") == Some(Value::Bool(on))
        })
        .await;
    }
    // and the keys do change between the commands
    wait("key changes", || count(&h, "c1/d1/auth_key_changes") >= 3).await;
    h.stop().await;
}
