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

use wyrm_core::status::StatusCode;
use wyrm_core::{Attachment, NodeMeta, Quality, Sample, Status, Value};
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

/// What the link answers its broker to `~busy?rev=<seen>`: status, number and paths.
async fn told(ctx: &LinkCtx, seen: u64) -> (Option<StatusCode>, Option<(u64, Vec<String>)>) {
    let key = format!("{}?rev={seen}", ctx.key("", "~busy"));
    let r = ctx.client().get(key).await.unwrap();
    let r = r.recv_async().await.unwrap();
    let s = r.result().unwrap();
    let att: Attachment =
        wyrm_core::codec::from_slice(&s.attachment().unwrap().to_bytes()).unwrap();
    let list = s.payload().to_bytes();
    let list = (!list.is_empty()).then(|| {
        let s: Sample = wyrm_core::codec::from_slice(&list).unwrap();
        let Value::Array(paths) = s.v else {
            panic!("no array: {:?}", s.v)
        };
        let mut paths: Vec<String> = paths
            .into_iter()
            .map(|p| match p {
                Value::Str(p) => p,
                other => panic!("no path: {other:?}"),
            })
            .collect();
        paths.sort();
        (s.t, paths)
    });
    (att.status, list)
}

/// A link in a process of its own tells its broker the points it puts often, by `update` and by
/// a publisher, without the restricted ones and those that are gone.
#[tokio::test(flavor = "multi_thread")]
async fn a_link_in_its_own_process_tells_its_busy_points() {
    let h = TestHarness::<Bare>::start_with((), |c| c.own_process = true).await;
    let ctx = h.ctx().clone();
    folder(&ctx, "quiet").await;
    put(&ctx, "quiet", 0..100).await;
    assert_eq!(told(&ctx, 0).await, (Some(Status::Ok.into()), None));
    // to a broker that has the list of the process before this one: nothing is busy
    let (_, list) = told(&ctx, 7).await;
    assert_eq!(list.map(|(_, paths)| paths), Some(Vec::new()));

    folder(&ctx, "pubs").await;
    let p = ctx.publisher("pubs/p0").await.unwrap();
    for n in 0..PUTS as u64 {
        p.put(n, Quality::Good, n).await.unwrap();
    }
    let (_, list) = told(&ctx, 0).await;
    let (rev, paths) = list.unwrap();
    assert_eq!(paths, ["pubs/p0"]);
    assert_eq!(told(&ctx, rev).await, (Some(Status::Ok.into()), None));

    ctx.declare_node("vault", NodeMeta::folder().cfg("restricted", true))
        .await
        .unwrap();
    ctx.declare_node("vault/p0", NodeMeta::number())
        .await
        .unwrap();
    for n in 0..PUTS as u64 {
        ctx.update("vault/p0", n, Quality::Good, n).await.unwrap();
    }
    let (_, list) = told(&ctx, rev).await;
    let (rev, paths) = list.unwrap();
    assert_eq!(paths, ["pubs/p0"], "a restricted node is not named");
    ctx.remove_node("pubs").await.unwrap();
    assert!(told(&ctx, rev).await.1.unwrap().1.is_empty());
    h.stop().await;

    // a link in the broker's process declares its keys there: no such question
    let h = TestHarness::<Bare>::start_with((), |_| {}).await;
    let (status, list) = told(h.ctx(), 0).await;
    assert_eq!((status, list), (Some(Status::NotSupported.into()), None));
    h.stop().await;
}
