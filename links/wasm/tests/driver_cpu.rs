//! One test in a process of its own: it measures the processor time of the process.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stderr,
    reason = "test code: a failed step fails the test"
)]

mod driver_support;

use driver_support::{built, config, conn, point, start, state, tree, value, wait, Component};
use std::time::Duration;
use wyrm_bench::Usage;
use wyrm_core::{Perm, Value};
use wyrm_link_sdk::TestHarness;
use wyrm_link_wasm::DriverLink;

/// Tests of this file run one after the other: each measures the whole process.
static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Security: a component whose `idle` returns at once is not called again at once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_idle_that_returns_at_once_does_not_spin() {
    if !built("an_idle_that_returns_at_once_does_not_spin") {
        return;
    }
    let _one = ONE.lock().await;
    let t = tree(&[("c", conn(&[], &[("n", point("count", 0.5))]))]);
    let h = TestHarness::<DriverLink>::start(config("wild", t)).await;
    wait("polled", 10, || value(&h, "c/d1/n") == 1.0).await;
    let begun = Usage::read();
    tokio::time::sleep(Duration::from_secs(2)).await;
    let used = Usage::read().cpu_pct_since(&begun);
    assert!(used < 25.0, "{used} % of a core");
    h.stop().await;
}

/// Requests that come while a poll waits stay in the queue: the poll is not told of them, so its
/// waits do not return early again and again.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_request_during_a_long_poll_does_not_spin() {
    if !built("a_request_during_a_long_poll_does_not_spin") {
        return;
    }
    let _one = ONE.lock().await;
    let slow = [("slow_ms", Value::UInt(3000)), ("task", Value::Bool(true))];
    let h = start::<Component>(tree(&[("c", conn(&slow, &[("n", point("count", 0.05))]))])).await;
    wait("connected", 10, || {
        state(&h, "c").as_deref() == Some("connected")
    })
    .await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let set = async {
        h.set("c/d1/n", 1.0, Some(h.ptok(Perm::Write))).await;
    };
    let begun = Usage::read();
    tokio::select! {
        () = set => {}
        () = tokio::time::sleep(Duration::from_secs(2)) => {}
    }
    let used = Usage::read().cpu_pct_since(&begun);
    assert!(used < 25.0, "{used} % of a core");
    h.stop().await;
}
