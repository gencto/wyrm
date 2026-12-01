//! A burst of new children costs O(1) puts of the parent's `~meta` per
//! child, amortized (docs/backlog.md §14): the parent's child list is put
//! once per batch, and its last put always carries the newest tree.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use std::sync::{Arc, Mutex};
use std::time::Duration;
use wyrm_core::{ActionMeta, NodeMeta};
use wyrm_link_sdk::{Link, LinkCtx, Result, TestHarness};

struct Bare;

impl Link for Bare {
    const NAME: &'static str = "bare";
    const VERSION: &'static str = "0";
    type Config = ();

    async fn start(_cfg: (), _ctx: LinkCtx) -> Result<Self> {
        Ok(Bare)
    }
}

type Puts = Arc<Mutex<Vec<NodeMeta>>>;

/// Every `~meta` put of `path`, in the order a subscriber gets them.
async fn follow(h: &TestHarness<Bare>, path: &str) -> (Puts, impl Sized) {
    let puts: Puts = Arc::default();
    let p2 = puts.clone();
    let sub = h
        .session()
        .declare_subscriber(h.key(path, "~meta"))
        .callback(move |s| {
            let meta: NodeMeta = wyrm_core::codec::from_slice(&s.payload().to_bytes()).unwrap();
            p2.lock().unwrap().push(meta);
        })
        .await
        .unwrap();
    (puts, sub)
}

/// Wait until the last put of the followed node has the node's `rev`.
async fn settled(h: &TestHarness<Bare>, path: &str, puts: &Puts) -> NodeMeta {
    for _ in 0..600 {
        let now = h.ctx().meta(path).unwrap();
        let last = puts.lock().unwrap().last().cloned();
        if let Some(last) = last.filter(|l| l.rev == now.rev) {
            return last;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!(
        "the last ~meta put of {path:?} is behind the tree (rev {:?})",
        h.ctx().meta(path).unwrap().rev
    );
}

fn names(range: std::ops::Range<usize>) -> Vec<String> {
    range.map(|i| format!("p{i}")).collect()
}

/// No put is older than the put before it. (Two tasks that changed one node
/// may each put its newest meta: the same `rev` twice, which a requester
/// ignores.)
fn revs_rise(puts: &Puts) {
    let puts = puts.lock().unwrap();
    assert!(
        puts.windows(2).all(|w| w[0].rev <= w[1].rev),
        "a ~meta put carried an older rev than the put before it"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_burst_of_children_puts_the_parent_once_per_batch() {
    const N: usize = 5_000;
    let h = TestHarness::<Bare>::start(()).await;
    let ctx = h.ctx().clone();
    ctx.declare_node("f", NodeMeta::folder()).await.unwrap();
    let (puts, _sub) = follow(&h, "f").await;
    let puts_before = ctx.parent_puts();

    for i in 0..N {
        ctx.declare_node(&format!("f/p{i}"), NodeMeta::number())
            .await
            .unwrap();
    }
    let last = settled(&h, "f", &puts).await;
    // the whole list, in the order of the declares, with the tree's rev
    assert_eq!(last.children, Some(names(0..N)));
    assert_eq!(last.children_count, Some(N as u32));
    assert_eq!(last.has_nodes, Some(false));
    revs_rise(&puts);
    // one put per child was N puts (and N²/2 names); a batch is hundreds of children
    let n = puts.lock().unwrap().len();
    assert!(
        (1..=N / 10).contains(&n),
        "{n} puts of the parent for {N} children"
    );
    assert_eq!(ctx.parent_puts() - puts_before, n as u64);

    // the same for a burst of removals
    puts.lock().unwrap().clear();
    for i in 0..N / 2 {
        ctx.remove_node(&format!("f/p{i}")).await.unwrap();
    }
    let last = settled(&h, "f", &puts).await;
    assert_eq!(last.children, Some(names(N / 2..N)));
    revs_rise(&puts);
    let n = puts.lock().unwrap().len();
    assert!(
        (1..=N / 20).contains(&n),
        "{n} puts of the parent for {} removals",
        N / 2
    );
    h.stop().await;
}

/// The batch task and the driver put the same node: the last put is the
/// newest meta, whoever made it.
#[tokio::test(flavor = "multi_thread")]
async fn the_last_put_of_a_parent_is_its_newest_meta() {
    let h = TestHarness::<Bare>::start(()).await;
    let ctx = h.ctx().clone();
    ctx.declare_node("f", NodeMeta::folder()).await.unwrap();
    let (puts, _sub) = follow(&h, "f").await;
    for round in 0..20 {
        let base = round * 300;
        let (a, b) = (ctx.clone(), ctx.clone());
        // children from two tasks, and the folder's own meta changed meanwhile
        let one = tokio::spawn(async move {
            for i in base..base + 150 {
                a.declare_node(&format!("f/p{i}"), NodeMeta::number())
                    .await
                    .unwrap();
            }
        });
        let two = tokio::spawn(async move {
            for i in base + 150..base + 300 {
                b.declare_node(&format!("f/q{i}"), NodeMeta::number())
                    .await
                    .unwrap();
                if i % 50 == 0 {
                    b.declare_action("f", &format!("a{i}"), ActionMeta::default())
                        .await
                        .unwrap();
                }
            }
        });
        one.await.unwrap();
        two.await.unwrap();
        let last = settled(&h, "f", &puts).await;
        let tree = ctx.meta("f").unwrap();
        assert_eq!(last.children_count, Some((base + 300) as u32));
        assert_eq!(last.children, tree.children);
        assert_eq!(last.actions, tree.actions);
        revs_rise(&puts);
    }
    h.stop().await;
}

/// One child after a quiet time: the parent's list is put at once, as before.
#[tokio::test(flavor = "multi_thread")]
async fn a_single_child_puts_the_parent_at_once() {
    let h = TestHarness::<Bare>::start(()).await;
    let ctx = h.ctx().clone();
    ctx.declare_node("f", NodeMeta::folder()).await.unwrap();
    let (puts, _sub) = follow(&h, "f").await;
    for i in 0..5 {
        tokio::time::sleep(Duration::from_millis(600)).await;
        let before = ctx.parent_puts();
        ctx.declare_node(&format!("f/p{i}"), NodeMeta::number())
            .await
            .unwrap();
        // put by the declare itself, before it returned
        assert_eq!(ctx.parent_puts(), before + 1);
        let last = settled(&h, "f", &puts).await;
        assert_eq!(last.children, Some(names(0..i + 1)));
    }
    h.stop().await;
}

/// A stopped link puts nothing more, and its batch task ends with it.
#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_link_drops_what_waited() {
    let h = TestHarness::<Bare>::start(()).await;
    let ctx = h.ctx().clone();
    ctx.declare_node("f", NodeMeta::folder()).await.unwrap();
    for i in 0..2_000 {
        ctx.declare_node(&format!("f/p{i}"), NodeMeta::number())
            .await
            .unwrap();
    }
    h.stop().await;
    assert!(ctx.is_closed());
    let after = ctx.parent_puts();
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!(ctx.parent_puts(), after);
    assert!(ctx
        .declare_node("f/late", NodeMeta::number())
        .await
        .is_err());
}

/// The kinds of the `~meta` samples of `path` (`true` = put), in order.
async fn kinds(h: &TestHarness<Bare>, path: &str) -> (Arc<Mutex<Vec<bool>>>, impl Sized) {
    let seen: Arc<Mutex<Vec<bool>>> = Arc::default();
    let s2 = seen.clone();
    let sub = h
        .session()
        .declare_subscriber(h.key(path, "~meta"))
        .callback(move |s| {
            s2.lock()
                .unwrap()
                .push(s.kind() == zenoh::sample::SampleKind::Put);
        })
        .await
        .unwrap();
    (seen, sub)
}

/// A folder removed while a put of its changed child list is under way:
/// the put is out before the delete or not at all. (The put read the tree,
/// the folder was removed and deleted, then the put went out: a `list`
/// client saw `Removed` and then `Added` for a node that is gone.)
///
/// No timing decides the result: the gate stops the put of `d` between its
/// read of the tree and the put, and the removal starts only then.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_put_follows_the_delete_of_a_removed_node() {
    let h = TestHarness::<Bare>::start(()).await;
    let ctx = h.ctx().clone();
    let (seen, _sub) = kinds(&h, "d").await;
    for round in 0..5 {
        seen.lock().unwrap().clear();
        ctx.declare_node("d", NodeMeta::folder()).await.unwrap();
        ctx.declare_node("d/a", NodeMeta::number()).await.unwrap();
        let gate = ctx.gate_meta_puts("d");
        // the list of `d` changes: its put (by the declare or by the batch
        // task, whichever it is) stops at the gate with the tree read
        let c = ctx.clone();
        let declare = tokio::spawn(async move { c.declare_node("d/b", NodeMeta::number()).await });
        gate.stopped().await;
        let c = ctx.clone();
        let remove = tokio::spawn(async move { c.remove_node("d").await });
        // time for the removal to send its deletes, if it does not wait
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(
            !remove.is_finished(),
            "round {round}: the removal did not wait for the put under way"
        );
        assert!(ctx.has_node("d"));
        gate.open();
        declare.await.unwrap().unwrap();
        remove.await.unwrap().unwrap();
        assert!(!ctx.has_node("d"));
        // whatever was held is out after the longest hold
        tokio::time::sleep(Duration::from_millis(600)).await;
        let seen = seen.lock().unwrap().clone();
        // puts, then the one delete: nothing after it
        let first_delete = seen.iter().position(|put| !put);
        assert_eq!(
            first_delete,
            Some(seen.len() - 1),
            "round {round}: ~meta samples of the removed node (true = put): {seen:?}"
        );
        assert!(seen.len() >= 2, "round {round}: no put of d: {seen:?}");
    }
    h.stop().await;
}

/// A node removed and declared again at once, by one task and by two: the
/// last `~meta` sample says what the tree holds.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn remove_and_declare_again_end_with_the_tree_state() {
    let h = TestHarness::<Bare>::start(()).await;
    let ctx = h.ctx().clone();
    let (seen, _sub) = kinds(&h, "d").await;
    ctx.declare_node("d", NodeMeta::folder()).await.unwrap();
    for i in 0..300 {
        ctx.declare_node("d/a", NodeMeta::number()).await.unwrap();
        ctx.declare_node("d/b", NodeMeta::number()).await.unwrap();
        if i % 2 == 0 {
            ctx.remove_node("d").await.unwrap();
            ctx.declare_node("d", NodeMeta::folder()).await.unwrap();
        } else {
            let (a, b) = (ctx.clone(), ctx.clone());
            let remove = tokio::spawn(async move { a.remove_node("d").await });
            let declare = tokio::spawn(async move {
                b.declare_node("d", NodeMeta::folder().display(format!("d {i}")))
                    .await
            });
            // either order is right; neither may fail for a reason of its own
            remove.await.unwrap().unwrap();
            declare.await.unwrap().unwrap();
        }
        // the held put of the child list, if any, is out after its hold
        tokio::time::sleep(Duration::from_millis(3)).await;
        let exists = ctx.has_node("d");
        let mut last = None;
        for _ in 0..200 {
            last = seen.lock().unwrap().last().copied();
            if last == Some(exists) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(last, Some(exists), "round {i}: the tree holds d: {exists}");
        if !exists {
            ctx.declare_node("d", NodeMeta::folder()).await.unwrap();
        }
    }
    h.stop().await;
}

/// The put of a changed child list fails, or its future is dropped
/// half-way: the change stays noted and the task puts it.
#[tokio::test(flavor = "multi_thread")]
async fn a_failed_or_dropped_parent_put_is_made_again() {
    let h = TestHarness::<Bare>::start(()).await;
    let ctx = h.ctx().clone();
    ctx.declare_node("f", NodeMeta::folder()).await.unwrap();
    ctx.declare_node("f/p0", NodeMeta::number()).await.unwrap();
    ctx.declare_node("f/p1", NodeMeta::number()).await.unwrap();
    let (puts, _sub) = follow(&h, "f").await;
    // past any hold (500 ms at most): the next parent put is made by its caller
    tokio::time::sleep(Duration::from_millis(600)).await;
    puts.lock().unwrap().clear();

    // the removal's deletes are no `~meta` puts: the failing put is the parent's
    ctx.fail_meta_puts(1);
    assert!(ctx.remove_node("f/p0").await.is_err());
    assert!(puts.lock().unwrap().is_empty(), "the failed put went out");
    let last = settled(&h, "f", &puts).await;
    assert_eq!(last.children, Some(names(1..2)));

    // a caller that gives up (a timeout around the driver's call) half-way:
    // its put of the parent has read the tree and is dropped at the gate
    tokio::time::sleep(Duration::from_millis(600)).await;
    let before = puts.lock().unwrap().len();
    let gate = ctx.gate_meta_puts("f");
    let c = ctx.clone();
    let remove = tokio::spawn(async move { c.remove_node("f/p1").await });
    gate.stopped().await;
    remove.abort();
    assert!(remove.await.unwrap_err().is_cancelled());
    assert_eq!(
        puts.lock().unwrap().len(),
        before,
        "the dropped put went out"
    );
    gate.open();
    let last = settled(&h, "f", &puts).await;
    assert_eq!(last.children, Some(Vec::new()));
    revs_rise(&puts);
    h.stop().await;
}

/// The kinds of the samples of `<path>/<suffix>` (`true` = put), in order.
async fn kinds_of(
    h: &TestHarness<Bare>,
    path: &str,
    suffix: &str,
) -> (Arc<Mutex<Vec<bool>>>, impl Sized) {
    let seen: Arc<Mutex<Vec<bool>>> = Arc::default();
    let s2 = seen.clone();
    let sub = h
        .session()
        .declare_subscriber(h.key(path, suffix))
        .callback(move |s| {
            s2.lock()
                .unwrap()
                .push(s.kind() == zenoh::sample::SampleKind::Put);
        })
        .await
        .unwrap();
    (seen, sub)
}

/// Wait until the last sample of `seen` is `want` (`false` = a delete).
async fn last_is(seen: &Arc<Mutex<Vec<bool>>>, want: bool, what: &str) {
    for _ in 0..500 {
        if seen.lock().unwrap().last() == Some(&want) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("{what}: samples (true = put) {:?}", seen.lock().unwrap());
}

/// `view=list` of `path`.
async fn list(h: &TestHarness<Bare>, path: &str) -> Vec<NodeMeta> {
    let r = h
        .query(
            &format!("{}?view=list", h.key(path, "~meta")),
            None,
            Default::default(),
        )
        .await;
    wyrm_core::codec::from_slice(&r[0].payload).unwrap()
}

/// A folder declared under a parent whose put is not out yet: the
/// grandparent's `view=list` says at once that the parent has nodes (the
/// answer comes from the tree, not from what was put).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_grandparent_list_shows_new_nodes_at_once() {
    let h = TestHarness::<Bare>::start(()).await;
    let ctx = h.ctx().clone();
    ctx.declare_node("g", NodeMeta::folder()).await.unwrap();
    ctx.declare_node("g/p", NodeMeta::folder()).await.unwrap();
    ctx.declare_node("g/p/v", NodeMeta::number()).await.unwrap();
    assert_eq!(list(&h, "g").await[0].has_nodes, Some(false));
    let gate = ctx.gate_meta_puts("g/p");
    let c = ctx.clone();
    let declare = tokio::spawn(async move { c.declare_node("g/p/f", NodeMeta::folder()).await });
    // the put of `g/p` (its new child list) is stopped, before it went out
    gate.stopped().await;
    assert_eq!(list(&h, "g").await[0].has_nodes, Some(true));
    gate.open();
    declare.await.unwrap().unwrap();
    h.stop().await;
}

/// The hold after a slow put of one parent's list does not delay the list
/// of another parent; it still holds the slow parent's next change.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_hold_is_per_parent() {
    let h = TestHarness::<Bare>::start(()).await;
    let ctx = h.ctx().clone();
    for p in ["a", "b", "a/x0", "b/y0"] {
        let meta = if p.contains('/') {
            NodeMeta::number()
        } else {
            NodeMeta::folder()
        };
        ctx.declare_node(p, meta).await.unwrap();
    }
    // past any hold
    tokio::time::sleep(Duration::from_millis(600)).await;
    // a put of `a`'s list that takes 150 ms: `a` is held for the longest hold
    let gate = ctx.gate_meta_puts("a");
    let c = ctx.clone();
    let declare = tokio::spawn(async move { c.declare_node("a/x1", NodeMeta::number()).await });
    gate.stopped().await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    gate.open();
    declare.await.unwrap().unwrap();
    let before = ctx.parent_puts();
    ctx.declare_node("b/y1", NodeMeta::number()).await.unwrap();
    assert_eq!(
        ctx.parent_puts(),
        before + 1,
        "the list of `b` waited for the hold of `a`"
    );
    let before = ctx.parent_puts();
    ctx.declare_node("a/x2", NodeMeta::number()).await.unwrap();
    assert_eq!(ctx.parent_puts(), before, "`a` is held: noted, not put");
    h.stop().await;
}

/// The deletes of a removal fail: they are made again, and the removed
/// node's `~meta` does not stay with its listeners.
#[tokio::test(flavor = "multi_thread")]
async fn a_failed_delete_is_made_again() {
    let h = TestHarness::<Bare>::start(()).await;
    let ctx = h.ctx().clone();
    ctx.declare_node("f", NodeMeta::folder()).await.unwrap();
    let (seen, _sub) = kinds_of(&h, "f/d", "~meta").await;
    let (puts, _psub) = follow(&h, "f").await;
    ctx.declare_node("f/d", NodeMeta::number()).await.unwrap();
    last_is(&seen, true, "declared").await;
    ctx.fail_deletes(1);
    assert!(ctx.remove_node("f/d").await.is_err());
    assert_eq!(
        seen.lock().unwrap().last(),
        Some(&true),
        "the delete failed"
    );
    last_is(&seen, false, "the delete made again").await;
    let last = settled(&h, "f", &puts).await;
    assert_eq!(last.children, Some(Vec::new()));
    h.stop().await;
}

/// A removal whose future is dropped before its deletes: the link's task
/// makes them, and puts the parent's new list.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_dropped_removal_finishes_its_deletes() {
    let h = TestHarness::<Bare>::start(()).await;
    let ctx = h.ctx().clone();
    ctx.declare_node("f", NodeMeta::folder()).await.unwrap();
    let (seen, _sub) = kinds_of(&h, "f/d", "~meta").await;
    let (puts, _psub) = follow(&h, "f").await;
    ctx.declare_node("f/d", NodeMeta::folder()).await.unwrap();
    ctx.declare_node("f/d/v", NodeMeta::number()).await.unwrap();
    last_is(&seen, true, "declared").await;
    let gate = ctx.gate_deletes("f/d");
    let c = ctx.clone();
    let remove = tokio::spawn(async move { c.remove_node("f/d").await });
    gate.stopped().await;
    remove.abort();
    assert!(remove.await.unwrap_err().is_cancelled());
    assert!(!ctx.has_node("f/d"));
    assert_eq!(
        seen.lock().unwrap().last(),
        Some(&true),
        "nothing deleted yet"
    );
    gate.open();
    last_is(&seen, false, "the deletes of the dropped removal").await;
    let last = settled(&h, "f", &puts).await;
    assert_eq!(last.children, Some(Vec::new()));
    h.stop().await;
}

/// A `~meta` put that holds the turn: a removal waits for it at most the
/// turn's bound and then answers `timeout`, with nothing removed.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_put_that_keeps_the_turn_times_the_others_out() {
    let h = TestHarness::<Bare>::start(()).await;
    let ctx = h.ctx().clone();
    ctx.declare_node("g", NodeMeta::folder()).await.unwrap();
    ctx.declare_node("r", NodeMeta::folder()).await.unwrap();
    ctx.set_turn_wait(Duration::from_millis(200));
    let gate = ctx.gate_meta_puts("g");
    let c = ctx.clone();
    let action =
        tokio::spawn(async move { c.declare_action("g", "a", ActionMeta::default()).await });
    gate.stopped().await;
    let t = std::time::Instant::now();
    let e = ctx.remove_node("r").await.unwrap_err();
    assert_eq!(e.status, wyrm_core::Status::Timeout);
    assert!(t.elapsed() < Duration::from_secs(2));
    assert!(ctx.has_node("r"), "nothing was removed");
    gate.open();
    action.await.unwrap().unwrap();
    ctx.remove_node("r").await.unwrap();
    h.stop().await;
}

/// A token declared while its node is removed does not outlive the node.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_token_of_a_removed_node_stays() {
    let h = TestHarness::<Bare>::start(()).await;
    let ctx = h.ctx().clone();
    for round in 0..200 {
        ctx.declare_node("d", NodeMeta::folder()).await.unwrap();
        let (a, b) = (ctx.clone(), ctx.clone());
        let alive = tokio::spawn(async move { a.set_dynamic("d", true).await });
        let remove = tokio::spawn(async move { b.remove_node("d").await });
        // `not_found` if the removal came first
        let _ = alive.await.unwrap();
        remove.await.unwrap().unwrap();
        let r = h.session().liveliness().get(h.key("d", "")).await.unwrap();
        let mut tokens = 0;
        while r.recv_async().await.is_ok() {
            tokens += 1;
        }
        assert_eq!(tokens, 0, "round {round}: the removed node's token stayed");
    }
    h.stop().await;
}

/// Values put while their node is removed: the last `~val` sample of the
/// removed node is a delete.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_value_outlives_its_removed_node() {
    let h = TestHarness::<Bare>::start(()).await;
    let ctx = h.ctx().clone();
    let (seen, _sub) = kinds_of(&h, "d/v", "~val").await;
    for round in 0..300 {
        ctx.declare_node("d", NodeMeta::folder()).await.unwrap();
        ctx.declare_node("d/v", NodeMeta::number()).await.unwrap();
        // three tasks put values until the node is gone
        let values: Vec<_> = (0..3)
            .map(|_| {
                let c = ctx.clone();
                tokio::spawn(async move {
                    let mut i = 0u32;
                    while c
                        .update("d/v", f64::from(i), wyrm_core::Quality::Good, 1)
                        .await
                        .is_ok()
                    {
                        i += 1;
                    }
                })
            })
            .collect();
        tokio::time::sleep(Duration::from_millis(1)).await;
        ctx.remove_node("d").await.unwrap();
        for v in values {
            v.await.unwrap();
        }
        last_is(&seen, false, &format!("round {round}")).await;
    }
    h.stop().await;
}

/// A `~meta` put that gets no turn in time (another put keeps it): the
/// declare answers `timeout`, and the node's `~meta` and its parent's new
/// list still go out once the turn is free. (The driver declaring the same
/// meta again would put nothing: the tree has it already.)
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_put_without_a_turn_is_made_later() {
    let h = TestHarness::<Bare>::start(()).await;
    let ctx = h.ctx().clone();
    ctx.declare_node("g", NodeMeta::folder()).await.unwrap();
    ctx.declare_node("f", NodeMeta::folder()).await.unwrap();
    let (seen, _sub) = kinds_of(&h, "f/x", "~meta").await;
    let (puts, _psub) = follow(&h, "f").await;
    ctx.set_turn_wait(Duration::from_millis(200));
    let gate = ctx.gate_meta_puts("g");
    let c = ctx.clone();
    let action =
        tokio::spawn(async move { c.declare_action("g", "a", ActionMeta::default()).await });
    gate.stopped().await;
    let e = ctx
        .declare_node("f/x", NodeMeta::number())
        .await
        .unwrap_err();
    assert_eq!(e.status, wyrm_core::Status::Timeout);
    assert!(seen.lock().unwrap().is_empty(), "nothing put yet");
    gate.open();
    action.await.unwrap().unwrap();
    last_is(&seen, true, "the node's ~meta put by the task").await;
    let last = settled(&h, "f", &puts).await;
    assert_eq!(last.children, Some(vec!["x".to_owned()]));
    h.stop().await;
}

/// A node removed and declared again while the removal's deletes wait,
/// given a value meanwhile: the removal deletes neither its `~meta` nor
/// that value.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_node_declared_again_keeps_its_new_value() {
    let h = TestHarness::<Bare>::start(()).await;
    let ctx = h.ctx().clone();
    let (vals, _vsub) = kinds_of(&h, "v", "~val").await;
    ctx.declare_node("v", NodeMeta::number()).await.unwrap();
    ctx.update("v", 1.0, wyrm_core::Quality::Good, 1)
        .await
        .unwrap();
    last_is(&vals, true, "the first value").await;
    let gate = ctx.gate_deletes("v");
    let c = ctx.clone();
    let remove = tokio::spawn(async move { c.remove_node("v").await });
    gate.stopped().await;
    // declared again: in the tree at once, its `~meta` put waits for the turn
    let c = ctx.clone();
    let declare = tokio::spawn(async move { c.declare_node("v", NodeMeta::number()).await });
    for _ in 0..200 {
        if ctx.has_node("v") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(ctx.has_node("v"));
    // a value of the new node, from another task of the driver
    ctx.update("v", 2.0, wyrm_core::Quality::Good, 2)
        .await
        .unwrap();
    gate.open();
    remove.await.unwrap().unwrap();
    declare.await.unwrap().unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        vals.lock().unwrap().last(),
        Some(&true),
        "the new node's value was deleted: {:?}",
        vals.lock().unwrap()
    );
    h.stop().await;
}
