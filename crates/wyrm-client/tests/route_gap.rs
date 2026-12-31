//! The route gap (backlog item 6, 2026-11-15): a link's liveliness token is
//! routed before queries to it are, so for a moment its `~meta` read ends at
//! once with no reply. A list of the links root must wait that out and list
//! the link only with the meta it answered, never with an empty default.
//!
//! The fake link here counts queries instead of time: it drops the first
//! `drop_first` (a dropped query ends at once with no reply, as in the gap),
//! holds the next `hold_first` without a reply until the client gives up on
//! them (a link that keeps silent), and answers the rest. No timing decides
//! a result.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use wyrm_client::{Child, EventStream, ListEvent, WyrmClient};
use wyrm_core::codec::to_vec;
use wyrm_core::{Attachment, NodeMeta};
use wyrm_link_sdk::harness::{isolated_config, SITE};
use zenoh::query::Query;
use zenoh::Wait;

fn links_root() -> String {
    format!("wy/{SITE}/downstream")
}

fn meta() -> NodeMeta {
    meta_of("Fake link")
}

fn meta_of(display: &str) -> NodeMeta {
    NodeMeta {
        rev: Some(1),
        ..NodeMeta::folder().display(display)
    }
}

struct FakeLink {
    asked: Arc<AtomicUsize>,
    held: Arc<Mutex<Vec<Query>>>,
    /// While set, every query is dropped.
    deaf: Arc<std::sync::atomic::AtomicBool>,
    _queryable: zenoh::query::Queryable<()>,
    token: Option<zenoh::liveliness::LivelinessToken>,
}

impl FakeLink {
    async fn start(session: &zenoh::Session, drop_first: usize, hold_first: usize) -> Self {
        Self::named(session, "fake", "Fake link", drop_first, hold_first).await
    }

    async fn named(
        session: &zenoh::Session,
        name: &str,
        display: &str,
        drop_first: usize,
        hold_first: usize,
    ) -> Self {
        let root = format!("{}/{name}", links_root());
        let asked = Arc::new(AtomicUsize::new(0));
        let held = Arc::new(Mutex::new(Vec::new()));
        let deaf = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (a, h, d) = (asked.clone(), held.clone(), deaf.clone());
        let payload = to_vec(&meta_of(display)).unwrap();
        let att = to_vec(&Attachment::ok()).unwrap();
        let queryable = session
            .declare_queryable(format!("{root}/**"))
            .callback(move |q: Query| {
                let n = a.fetch_add(1, Ordering::SeqCst);
                if d.load(Ordering::SeqCst) {
                    return;
                }
                if n < drop_first {
                    return; // dropped: the query ends at once, no reply
                }
                if n < drop_first + hold_first {
                    h.lock().unwrap().push(q); // no reply until the client gives up
                    return;
                }
                let key = q.key_expr().clone();
                q.reply(key, payload.clone())
                    .attachment(att.clone())
                    .wait()
                    .unwrap();
            })
            .await
            .unwrap();
        let token = session.liveliness().declare_token(&root).await.unwrap();
        Self {
            asked,
            held,
            deaf,
            _queryable: queryable,
            token: Some(token),
        }
    }

    fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}

async fn next(s: &mut EventStream<ListEvent>, within: Duration) -> ListEvent {
    tokio::time::timeout(within, s.next())
        .await
        .expect("event in time")
        .expect("stream open")
}

fn assert_read(c: &Child) {
    assert_eq!(c.name, "fake");
    assert_eq!(c.meta, meta(), "the meta the link answered, not a default");
}

async fn client() -> (zenoh::Session, WyrmClient) {
    let s = zenoh::open(isolated_config()).await.unwrap();
    let c = WyrmClient::new(s.clone()).with_timeout(Duration::from_secs(2));
    (s, c)
}

/// The token appears while the list runs; the first three reads have no
/// reply (more than the two tries a read had before), the fourth answers.
#[tokio::test(flavor = "multi_thread")]
async fn a_link_added_in_the_gap_comes_with_its_meta() {
    let (s, c) = client().await;
    let mut list = c.list(&links_root()).await.unwrap();
    assert_eq!(
        next(&mut list, Duration::from_secs(3)).await,
        ListEvent::Refreshed(vec![])
    );
    let fake = FakeLink::start(&s, 3, 0).await;
    match next(&mut list, Duration::from_secs(5)).await {
        ListEvent::Added(child) => assert_read(&child),
        e => panic!("expected Added, got {e:?}"),
    }
    assert_eq!(fake.asked(), 4, "three reads in the gap, one answered");
}

/// The token is there before the list starts: the snapshot waits out the
/// gap too.
#[tokio::test(flavor = "multi_thread")]
async fn the_snapshot_waits_out_the_gap() {
    let (s, c) = client().await;
    let _fake = FakeLink::start(&s, 3, 0).await;
    let kids = c.children(&links_root()).await.unwrap();
    assert_eq!(kids.len(), 1);
    assert_read(&kids[0]);
}

/// A read in the gap asks the router for the link's token, and that ask can have no answer
/// itself (the router is busy for more than its second, or the connection to it closes).
/// That says nothing of the token: the link is read again and listed. Taken for "the token is
/// gone", it ended the reads, and the link stayed out of the list until its token changed.
#[tokio::test(flavor = "multi_thread")]
async fn a_token_ask_without_an_answer_does_not_end_the_reads() {
    let (s, c) = client().await;
    let mut list = c.list(&links_root()).await.unwrap();
    assert_eq!(
        next(&mut list, Duration::from_secs(3)).await,
        ListEvent::Refreshed(vec![])
    );
    wyrm_client::testkit::tokens_unanswered(&c, 1);
    let fake = FakeLink::start(&s, 1, 0).await;
    match next(&mut list, Duration::from_secs(5)).await {
        ListEvent::Added(child) => assert_read(&child),
        e => panic!("expected Added, got {e:?}"),
    }
    assert_eq!(fake.asked(), 2, "one read in the gap, one answered");
}

/// The same in a snapshot: the link is in it.
#[tokio::test(flavor = "multi_thread")]
async fn a_token_ask_without_an_answer_keeps_the_link_in_a_snapshot() {
    let (s, c) = client().await;
    let _fake = FakeLink::start(&s, 1, 0).await;
    wyrm_client::testkit::tokens_unanswered(&c, 1);
    let kids = c.children(&links_root()).await.unwrap();
    assert_eq!(kids.len(), 1);
    assert_read(&kids[0]);
}

/// A token that is not there is still `disconnected`, at once: only an ask without an
/// answer is read as "not known".
#[tokio::test(flavor = "multi_thread")]
async fn a_read_under_a_link_without_a_token_is_disconnected() {
    let (_s, c) = client().await;
    let started = std::time::Instant::now();
    let e = c
        .meta(&format!("{}/nobody", links_root()))
        .await
        .unwrap_err();
    assert!(e.is(wyrm_core::Status::Disconnected), "{e}");
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
}

/// A link that keeps silent through a whole read (`LIST_READ_WINDOW`) is
/// not listed then; it is read again and listed once it answers.
#[tokio::test(flavor = "multi_thread")]
async fn a_silent_link_is_listed_once_it_answers() {
    let (s, c) = client().await;
    let mut list = c.list(&links_root()).await.unwrap();
    assert_eq!(
        next(&mut list, Duration::from_secs(3)).await,
        ListEvent::Refreshed(vec![])
    );
    let fake = FakeLink::start(&s, 0, 2).await;
    // a read of 1.5 s, a pause of 1 s, a read of 1.5 s, a pause of 2 s, then
    // the read that answers
    match next(&mut list, Duration::from_secs(8)).await {
        ListEvent::Added(child) => assert_read(&child),
        e => panic!("expected Added, got {e:?}"),
    }
    assert_eq!(fake.asked(), 3);
    assert_eq!(fake.held.lock().unwrap().len(), 2);
}

/// A silent link whose token goes is never listed.
#[tokio::test(flavor = "multi_thread")]
async fn a_silent_link_that_goes_is_never_listed() {
    let (s, c) = client().await;
    let mut list = c.list(&links_root()).await.unwrap();
    assert_eq!(
        next(&mut list, Duration::from_secs(3)).await,
        ListEvent::Refreshed(vec![])
    );
    let mut fake = FakeLink::start(&s, 0, usize::MAX / 2).await;
    // two reads end without a reply
    tokio::time::timeout(Duration::from_secs(6), async {
        while fake.asked() < 2 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("two reads");
    drop(fake.token.take());
    // the reads again stop, and nothing is listed
    let r = tokio::time::timeout(Duration::from_secs(4), list.next()).await;
    assert!(r.is_err(), "no event for a link that never answered: {r:?}");
}

/// A silent link never holds up its siblings: the snapshot comes within one
/// `LIST_READ_WINDOW` with the links that answered, a link added later is
/// listed at once even while a silent one is being read, and the silent one
/// is listed when it answers.
#[tokio::test(flavor = "multi_thread")]
async fn a_silent_link_never_holds_up_its_siblings() {
    use std::time::Instant;
    // the default timeout (10 s, spec 05): the list must not wait that long
    let s = zenoh::open(isolated_config()).await.unwrap();
    let c = WyrmClient::new(s.clone());
    let _a = FakeLink::named(&s, "a", "A", 0, 0).await;
    let _b = FakeLink::named(&s, "b", "B", 0, 0).await;
    let silent = FakeLink::named(&s, "silent", "Silent", 0, 2).await;
    let started = Instant::now();
    let mut list = c.list(&links_root()).await.unwrap();
    let ListEvent::Refreshed(kids) = next(&mut list, Duration::from_secs(3)).await else {
        panic!("Refreshed first")
    };
    let first = started.elapsed();
    let names: Vec<&str> = kids.iter().map(|k| k.name.as_str()).collect();
    assert_eq!(names, ["a", "b"], "the silent one is not in the snapshot");
    assert!(
        first < wyrm_client::LIST_READ_WINDOW + Duration::from_millis(700),
        "the snapshot waited {first:?}"
    );
    // a link that comes while the silent one is read again: listed at once
    let added = Instant::now();
    let _d = FakeLink::named(&s, "d", "D", 0, 0).await;
    match next(&mut list, Duration::from_secs(3)).await {
        ListEvent::Added(ch) => {
            assert_eq!(ch.name, "d");
            assert_eq!(ch.meta, meta_of("D"));
        }
        e => panic!("expected Added(d), got {e:?}"),
    }
    assert!(
        added.elapsed() < Duration::from_millis(700),
        "{:?}",
        added.elapsed()
    );
    // the silent one, once it answers
    match next(&mut list, Duration::from_secs(8)).await {
        ListEvent::Added(ch) => {
            assert_eq!(ch.name, "silent");
            assert_eq!(ch.meta, meta_of("Silent"));
        }
        e => panic!("expected Added(silent), got {e:?}"),
    }
    assert_eq!(silent.asked(), 3);
}

/// A TCP relay between a client and its router that can hold every byte both ways: a router
/// that is there and does not answer (busy, or its connection stalls).
struct Relay {
    port: u16,
    hold: Arc<std::sync::atomic::AtomicBool>,
}

impl Relay {
    async fn to(router: u16) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let hold = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let h = hold.clone();
        tokio::spawn(async move {
            while let Ok((near, _)) = listener.accept().await {
                let far = tokio::net::TcpStream::connect(("127.0.0.1", router))
                    .await
                    .unwrap();
                let (near_r, near_w) = near.into_split();
                let (far_r, far_w) = far.into_split();
                tokio::spawn(Self::pass(near_r, far_w, h.clone()));
                tokio::spawn(Self::pass(far_r, near_w, h.clone()));
            }
        });
        Self { port, hold }
    }

    async fn pass(
        mut from: tokio::net::tcp::OwnedReadHalf,
        mut to: tokio::net::tcp::OwnedWriteHalf,
        hold: Arc<std::sync::atomic::AtomicBool>,
    ) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut buf = vec![0u8; 16 << 10];
        loop {
            match from.read(&mut buf).await {
                Ok(n) if n > 0 => {
                    while hold.load(Ordering::SeqCst) {
                        tokio::time::sleep(Duration::from_millis(5)).await;
                    }
                    if to.write_all(&buf[..n]).await.is_err() {
                        return;
                    }
                }
                _ => return,
            }
        }
    }

    fn hold(&self, on: bool) {
        self.hold.store(on, Ordering::SeqCst);
    }
}

/// A router with the fake link, and a client of it through a [`Relay`].
async fn through_a_relay(timeout: Duration) -> (zenoh::Session, FakeLink, Relay, WyrmClient) {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let mut cfg = isolated_config();
    cfg.insert_json5("mode", r#""router""#).unwrap();
    cfg.insert_json5("listen/endpoints", &format!(r#"["tcp/127.0.0.1:{port}"]"#))
        .unwrap();
    let router = zenoh::open(cfg).await.unwrap();
    let fake = FakeLink::start(&router, 0, 0).await;
    let relay = Relay::to(port).await;
    let mut cfg = isolated_config();
    cfg.insert_json5("mode", r#""client""#).unwrap();
    cfg.insert_json5(
        "connect/endpoints",
        &format!(r#"["tcp/127.0.0.1:{}"]"#, relay.port),
    )
    .unwrap();
    let session = zenoh::open(cfg).await.unwrap();
    let c = WyrmClient::new(session).with_timeout(timeout);
    (router, fake, relay, c)
}

/// The real answer of Zenoh, no hook: the router holds the link's token and answers nothing
/// for a while. The read and the ask for the token both time out, the second with Zenoh's own
/// `"Timeout"` reply, and that is `timeout`, never `disconnected`: the link is there.
#[tokio::test(flavor = "multi_thread")]
async fn a_router_that_does_not_answer_is_not_a_link_that_is_gone() {
    let (_router, _fake, relay, c) = through_a_relay(Duration::from_secs(2)).await;
    let node = format!("{}/fake", links_root());
    c.meta(&node).await.unwrap();
    relay.hold(true);
    let e = c.meta(&node).await.unwrap_err();
    assert!(e.is(wyrm_core::Status::Timeout), "{e}");
    relay.hold(false);
    c.meta(&node).await.unwrap();
}

/// Through a router that answers, a link without a token is `disconnected` at once.
#[tokio::test(flavor = "multi_thread")]
async fn a_router_says_at_once_that_a_link_is_not_there() {
    let (_router, _fake, _relay, c) = through_a_relay(Duration::from_secs(5)).await;
    let started = std::time::Instant::now();
    let e = c
        .meta(&format!("{}/nobody", links_root()))
        .await
        .unwrap_err();
    assert!(e.is(wyrm_core::Status::Disconnected), "{e}");
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
}

/// The client's own router is gone: a get of a token ends at once without one, so a read
/// under a link is `disconnected` at once, as before.
#[tokio::test(flavor = "multi_thread")]
async fn a_client_without_its_router_is_disconnected_at_once() {
    let (router, fake, _relay, c) = through_a_relay(Duration::from_secs(5)).await;
    let node = format!("{}/fake", links_root());
    c.meta(&node).await.unwrap();
    drop(fake);
    router.close().await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let started = std::time::Instant::now();
    let e = c.meta(&node).await.unwrap_err();
    assert!(e.is(wyrm_core::Status::Disconnected), "{e}");
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
}

/// A list under a link that fell behind reads its children again. When that read has no
/// reply and the ask for the link's token has no answer either, the list reads once more
/// after a pause. Taken for "the link is gone", it said `Disconnected` and waited for a token
/// that was there all the time, so it never listed again.
#[tokio::test(flavor = "multi_thread")]
async fn a_list_under_a_link_reads_again_after_a_token_ask_without_an_answer() {
    let (s, c) = client().await;
    let fake = FakeLink::start(&s, 0, 0).await;
    let node = format!("{}/fake/g", links_root());
    let mut list = c.list(&node).await.unwrap();
    assert_eq!(
        next(&mut list, Duration::from_secs(3)).await,
        ListEvent::Refreshed(vec![])
    );
    // from now on the link drops every read, and nothing answers for its token
    fake.deaf.store(true, Ordering::SeqCst);
    wyrm_client::testkit::tokens_unanswered(&c, usize::MAX / 2);
    let asked = fake.asked();
    // more changes than the list buffers, none of them read: it must read its children again
    let child = to_vec(&meta_of("x")).unwrap();
    for i in 0..3 * wyrm_client::LIST_BUFFER {
        s.put(format!("{node}/x{i}/~meta"), child.clone())
            .await
            .unwrap();
    }
    // the link answers again once a whole read of the children has failed
    let heal = {
        let (c, deaf, count) = (c.clone(), fake.deaf.clone(), fake.asked.clone());
        tokio::spawn(async move {
            while count.load(Ordering::SeqCst) == asked {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            tokio::time::sleep(Duration::from_millis(2500)).await;
            wyrm_client::testkit::tokens_unanswered(&c, 0);
            deaf.store(false, Ordering::SeqCst);
        })
    };
    loop {
        match next(&mut list, Duration::from_secs(15)).await {
            ListEvent::Refreshed(kids) => {
                assert!(kids.is_empty(), "the link names no children: {kids:?}");
                break;
            }
            ListEvent::Added(_) => {}
            e => panic!("the link's token was there all the time: {e:?}"),
        }
    }
    assert!(list.dropped() > 0, "the list fell behind");
    heal.await.unwrap();
}
