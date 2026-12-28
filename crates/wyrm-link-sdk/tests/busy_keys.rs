//! The points of a busy folder get declared keys (docs/backlog.md §14): no value is lost or
//! overtaken when a point goes from its key's text to the declared key, and the keys go with
//! their nodes and with the link.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

use std::sync::{Arc, Mutex};

use wyrm_core::{NodeMeta, Quality, Sample, Value};
use wyrm_link_sdk::harness::TestHarness;
use wyrm_link_sdk::{Link, LinkCtx, Result};

struct Bare;

impl Link for Bare {
    const NAME: &'static str = "bench";
    const VERSION: &'static str = "0";
    type Config = ();

    async fn start(_cfg: (), _ctx: LinkCtx) -> Result<Self> {
        Ok(Bare)
    }
}

const POINTS: usize = 20;
/// Puts of a folder that surely make it busy.
const PUTS: usize = 5_000;

async fn folder(ctx: &LinkCtx, name: &str) {
    ctx.declare_node(name, NodeMeta::folder()).await.unwrap();
    for i in 0..POINTS {
        ctx.declare_node(&format!("{name}/p{i}"), NodeMeta::number())
            .await
            .unwrap();
    }
}

async fn put(ctx: &LinkCtx, name: &str, puts: std::ops::Range<usize>) {
    for n in puts {
        let p = format!("{name}/p{}", n % POINTS);
        ctx.update(&p, n as u64, Quality::Good, n as u64)
            .await
            .unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_busy_folder_declares_its_points_and_loses_no_value() {
    let h = TestHarness::<Bare>::start_with((), |_| {}).await;
    let ctx = h.ctx().clone();
    folder(&ctx, "busy").await;
    folder(&ctx, "quiet").await;
    let got: Arc<Mutex<Vec<u64>>> = Arc::default();
    let into = got.clone();
    let _sub = ctx
        .client()
        .declare_subscriber(ctx.key("busy", "**/~val"))
        .callback(move |s| {
            // a removed node deletes its value
            if s.kind() != zenoh::sample::SampleKind::Put {
                return;
            }
            let s: Sample = wyrm_core::codec::from_slice(&s.payload().to_bytes()).unwrap();
            if let Value::UInt(n) = s.v {
                into.lock().unwrap().push(n);
            }
        })
        .await
        .unwrap();
    put(&ctx, "quiet", 0..100).await;
    put(&ctx, "busy", 0..100).await;
    assert_eq!(ctx.declared_keys(), 0, "no folder is busy yet");
    put(&ctx, "busy", 100..PUTS).await;
    assert_eq!(ctx.declared_keys(), POINTS, "the points of `busy` only");
    let got = std::mem::take(&mut *got.lock().unwrap());
    assert!(
        got.iter().copied().eq(0..PUTS as u64),
        "every value once and in order: {} of {PUTS}",
        got.len()
    );

    // the keys go with their nodes, and a point declared again starts anew
    ctx.remove_node("busy/p0").await.unwrap();
    assert_eq!(ctx.declared_keys(), POINTS - 1);
    ctx.remove_node("busy").await.unwrap();
    assert_eq!(ctx.declared_keys(), 0);
    folder(&ctx, "busy").await;
    put(&ctx, "busy", 0..PUTS).await;
    assert_eq!(ctx.declared_keys(), POINTS);

    // and with the link, also while a clone of the context lives
    h.stop().await;
    assert_eq!(ctx.declared_keys(), 0);
}

/// Two tasks that put the same points, and one that removes and declares them again.
#[tokio::test(flavor = "multi_thread")]
async fn puts_and_removals_at_the_same_time_leave_no_key_behind() {
    let h = TestHarness::<Bare>::start_with((), |_| {}).await;
    let ctx = h.ctx().clone();
    folder(&ctx, "f").await;
    put(&ctx, "f", 0..PUTS).await;
    let putter = |ctx: LinkCtx| async move {
        for n in 0..4_000usize {
            // refused while the point is away
            let _ = ctx
                .update(&format!("f/p{}", n % POINTS), n as u64, Quality::Good, 1)
                .await;
        }
    };
    let tasks = [
        tokio::spawn(putter(ctx.clone())),
        tokio::spawn(putter(ctx.clone())),
    ];
    for _ in 0..5 {
        for i in 0..POINTS {
            let p = format!("f/p{i}");
            ctx.remove_node(&p).await.unwrap();
            ctx.declare_node(&p, NodeMeta::number()).await.unwrap();
        }
    }
    for t in tasks {
        t.await.unwrap();
    }
    ctx.remove_node("f").await.unwrap();
    assert_eq!(ctx.declared_keys(), 0);
    h.stop().await;
}
