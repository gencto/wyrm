//! Responder guards: per-caller rate limit and audit records.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use std::time::Duration;
use wyrm_core::meta::Writable;
use wyrm_core::{NodeMeta, Perm, Status, Value};
use wyrm_link_sdk::harness::SITE;
use wyrm_link_sdk::{Caller, Link, LinkCtx, TestHarness};

struct W;

impl Link for W {
    const NAME: &'static str = "w";
    const VERSION: &'static str = "0";
    type Config = ();

    async fn start(_: (), ctx: LinkCtx) -> wyrm_link_sdk::Result<Self> {
        ctx.declare_node("p", NodeMeta::number().writable(Writable::Write))
            .await?;
        Ok(W)
    }

    async fn on_set(&mut self, _p: &str, _v: Value, _w: &Caller) -> wyrm_link_sdk::Result<()> {
        Ok(())
    }
}

fn status(a: &wyrm_core::Attachment) -> Option<Status> {
    match a.status? {
        wyrm_core::status::StatusCode::Known(s) => Some(s),
        _ => None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn rate_limit_per_caller() {
    let h = TestHarness::<W>::start_with((), |c| c.rate_limit = Some((0.5, 2.0))).await;
    let mut seen = Vec::new();
    for _ in 0..3 {
        seen.push(status(&h.set("p", 1.0, Some(h.ptok(Perm::Write))).await));
    }
    assert_eq!(
        seen,
        [
            Some(Status::Ok),
            Some(Status::Ok),
            Some(Status::RateLimited)
        ]
    );
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn every_set_is_audited_without_values() {
    let h = TestHarness::<W>::start(()).await;
    let sub = h
        .session()
        .declare_subscriber(format!("wy/{SITE}/sys/audit/w"))
        .await
        .unwrap();
    assert_eq!(
        status(&h.set("p", 42.0, Some(h.ptok(Perm::Write))).await),
        Some(Status::Ok)
    );
    assert_eq!(
        status(&h.set("p", 1.0, None).await),
        Some(Status::PermissionDenied)
    );
    let mut recs = Vec::new();
    for _ in 0..2 {
        let s = tokio::time::timeout(Duration::from_secs(2), sub.recv_async())
            .await
            .expect("audit record")
            .unwrap();
        let Value::Map(m) = wyrm_core::codec::from_slice::<Value>(&s.payload().to_bytes()).unwrap()
        else {
            panic!("record is a map");
        };
        recs.push(m);
    }
    assert_eq!(recs[0]["sub"], Value::from("user:test"));
    assert_eq!(recs[0]["op"], Value::from("set"));
    assert_eq!(recs[0]["status"], Value::UInt(Status::Ok.code().into()));
    assert!(matches!(&recs[0]["args_hash"], Value::Bytes(b) if b.len() == 32));
    assert!(
        !recs[0].values().any(|v| *v == Value::Float(42.0)),
        "no values in audit"
    );
    assert_eq!(
        recs[1]["status"],
        Value::UInt(Status::PermissionDenied.code().into())
    );
    h.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn unauthenticated_flood_is_limited_and_not_audited() {
    let h = TestHarness::<W>::start_with((), |c| c.rate_limit = Some((0.5, 2.0))).await;
    let sub = h
        .session()
        .declare_subscriber(format!("wy/{SITE}/sys/audit/w"))
        .await
        .unwrap();
    let mut seen = Vec::new();
    for _ in 0..4 {
        seen.push(status(&h.set("p", 1.0, None).await));
    }
    assert_eq!(
        seen,
        [
            Some(Status::PermissionDenied),
            Some(Status::PermissionDenied),
            Some(Status::RateLimited),
            Some(Status::RateLimited)
        ]
    );
    // A verified caller has its own bucket; its record reports the drops.
    assert_eq!(
        status(&h.set("p", 1.0, Some(h.ptok(Perm::Write))).await),
        Some(Status::Ok)
    );
    let mut last = None;
    for _ in 0..3 {
        let s = tokio::time::timeout(Duration::from_secs(2), sub.recv_async())
            .await
            .expect("audit record")
            .unwrap();
        last = Some(wyrm_core::codec::from_slice::<Value>(&s.payload().to_bytes()).unwrap());
    }
    let Some(Value::Map(m)) = last else {
        panic!("record is a map")
    };
    assert_eq!(m["sub"], Value::from("user:test"));
    assert_eq!(m["suppressed"], Value::UInt(2));
    h.stop().await;
}

/// The replay cache lives in memory, so a responder refuses tokens that
/// stay valid longer than MAX_TOKEN_TTL_S, whatever the issuer set.
#[tokio::test(flavor = "multi_thread")]
async fn long_lived_tokens_are_refused() {
    let h = TestHarness::<W>::start(()).await;
    let k = h.key("**", "");
    let mut c = h.claims(&[(&k, Perm::Write)]);
    c.exp = c.iat + wyrm_link_sdk::auth::MAX_TOKEN_TTL_S + 120;
    assert_eq!(
        status(&h.set("p", 1.0, Some(h.sign(&c))).await),
        Some(Status::PermissionDenied)
    );
    let mut c = h.claims(&[(&k, Perm::Write)]);
    c.exp = c.iat + 600;
    assert_eq!(
        status(&h.set("p", 1.0, Some(h.sign(&c))).await),
        Some(Status::Ok)
    );
    h.stop().await;
}

/// Reads share one budget per link: over it, `~meta` answers `rate_limited`
/// (a flood cannot take the link's CPU).
#[tokio::test(flavor = "multi_thread")]
async fn reads_are_rate_limited() {
    let h = TestHarness::<W>::start_with((), |c| c.read_rate_limit = Some((0.5, 2.0))).await;
    let mut seen = Vec::new();
    for _ in 0..3 {
        let r = h
            .query(&h.key("p", "~meta"), None, Default::default())
            .await;
        seen.push(r.first().and_then(|r| status(&r.att)));
    }
    assert_eq!(
        seen,
        [
            Some(Status::Ok),
            Some(Status::Ok),
            Some(Status::RateLimited)
        ]
    );
    h.stop().await;
}

/// A flood on one key fills that key's shard, not the link-wide budget:
/// reads of another node still pass. The harness fixes the seed of the
/// shards, so that "p" and "" never share one.
#[tokio::test(flavor = "multi_thread")]
async fn read_flood_on_one_key_spares_others() {
    let h = TestHarness::<W>::start_with((), |c| c.read_rate_limit = Some((1.0, 100.0))).await;
    let meta = |p: &'static str| {
        let h = &h;
        async move {
            let r = h.query(&h.key(p, "~meta"), None, Default::default()).await;
            r.first().and_then(|r| status(&r.att))
        }
    };
    let mut limited = 0;
    for _ in 0..20 {
        if meta("p").await == Some(Status::RateLimited) {
            limited += 1;
        }
    }
    assert!(limited >= 10, "the flooded key is limited ({limited})");
    assert_eq!(meta("").await, Some(Status::Ok), "another node still reads");
    h.stop().await;
}

struct Panicky;

impl Link for Panicky {
    const NAME: &'static str = "panicky";
    const VERSION: &'static str = "0";
    type Config = ();

    async fn start(_: (), ctx: LinkCtx) -> wyrm_link_sdk::Result<Self> {
        ctx.declare_node("p", NodeMeta::number().writable(Writable::Write))
            .await?;
        Ok(Panicky)
    }

    async fn on_set(&mut self, _p: &str, _v: Value, _w: &Caller) -> wyrm_link_sdk::Result<()> {
        panic!("driver bug");
    }
}

/// A driver panic does not take the broker down or hang callers: the
/// request fails, the link closes, later requests fail fast.
#[tokio::test(flavor = "multi_thread")]
async fn driver_panic_closes_the_link() {
    let h = TestHarness::<Panicky>::start(()).await;
    let first = status(&h.set("p", 1.0, Some(h.ptok(Perm::Write))).await);
    assert_eq!(first, Some(Status::InternalError));
    let second = tokio::time::timeout(
        Duration::from_secs(5),
        h.set("p", 2.0, Some(h.ptok(Perm::Write))),
    )
    .await
    .expect("no hang after a panic");
    assert_ne!(status(&second), Some(Status::Ok));
    assert!(h.ctx().is_closed());
    h.stop().await;
}

static ORIGINS: std::sync::Mutex<Vec<Option<String>>> = std::sync::Mutex::new(Vec::new());

struct Recorder;

impl Link for Recorder {
    const NAME: &'static str = "rec";
    const VERSION: &'static str = "0";
    type Config = ();

    async fn start(_: (), ctx: LinkCtx) -> wyrm_link_sdk::Result<Self> {
        ctx.declare_node("p", NodeMeta::number().writable(Writable::Write))
            .await?;
        Ok(Recorder)
    }

    async fn on_set(&mut self, _p: &str, _v: Value, who: &Caller) -> wyrm_link_sdk::Result<()> {
        ORIGINS.lock().unwrap().push(who.origin.clone());
        Ok(())
    }
}

/// T10 / P27: a claimed `origin` is bound to the token's subject; only a
/// sub-identity of the subject is kept.
#[tokio::test(flavor = "multi_thread")]
async fn origin_is_bound_to_the_token_subject() {
    let h = TestHarness::<Recorder>::start(()).await;
    let set = |origin: &'static str| {
        let h = &h;
        async move {
            let payload = wyrm_core::codec::to_vec(&wyrm_core::SetRequest {
                v: Value::Float(1.0),
            })
            .unwrap();
            let att = wyrm_core::Attachment {
                ptok: Some(h.ptok(Perm::Write)),
                origin: Some(origin.into()),
                ..Default::default()
            };
            h.query(&h.key("p", "~set"), Some(payload), att).await
        }
    };
    set("user:root").await;
    set("user:test/session-1").await;
    let seen = ORIGINS.lock().unwrap().clone();
    assert_eq!(
        seen,
        [
            Some("user:test".to_owned()),
            Some("user:test/session-1".to_owned())
        ]
    );
    h.stop().await;
}

struct Cfg;

impl Link for Cfg {
    const NAME: &'static str = "cfg";
    const VERSION: &'static str = "0";
    type Config = ();

    async fn start(_: (), ctx: LinkCtx) -> wyrm_link_sdk::Result<Self> {
        ctx.declare_node("w", NodeMeta::number().writable(Writable::Write))
            .await?;
        ctx.declare_node("c", NodeMeta::number().writable(Writable::Config))
            .await?;
        Ok(Cfg)
    }

    async fn on_set(&mut self, _p: &str, _v: Value, _w: &Caller) -> wyrm_link_sdk::Result<()> {
        Ok(())
    }
}

/// A key trusted with a `write` cap (flow engine, AI agent) cannot give
/// `config`, whatever its token claims.
#[tokio::test(flavor = "multi_thread")]
async fn limited_keys_are_capped() {
    let agent = ed25519_dalek::SigningKey::from_bytes(&[42; 32]);
    let vk = agent.verifying_key();
    let h = TestHarness::<Cfg>::start_with((), move |c| {
        c.limited_keys = vec![wyrm_link_sdk::LimitedKey {
            key: vk,
            cap: Perm::Write,
            scopes: vec![
                format!("wy/{SITE}/downstream/cfg/w"),
                format!("wy/{SITE}/downstream/cfg/c"),
            ],
            subject: wyrm_link_sdk::Subject::Any,
        }];
    })
    .await;
    let tok = |path: &str| {
        let k = h.key(path, "~set");
        let mut claims = h.claims(&[(&k, Perm::Config)]);
        claims.max = Perm::Config;
        let mut t = vec![wyrm_core::ptok::PTOK_VERSION];
        t.extend(wyrm_core::codec::to_vec(&claims).unwrap());
        use ed25519_dalek::Signer;
        let sig = agent.sign(&t);
        t.extend(sig.to_bytes());
        t
    };
    assert_eq!(
        status(&h.set("w", 1.0, Some(tok("w"))).await),
        Some(Status::Ok)
    );
    assert_eq!(
        status(&h.set("c", 1.0, Some(tok("c"))).await),
        Some(Status::PermissionDenied)
    );
    h.stop().await;
}

/// A key bound to a subject (a requester link's) signs only for that
/// subject: a token naming someone else is refused, so the audit cannot be
/// misled.
#[tokio::test(flavor = "multi_thread")]
async fn bound_keys_sign_only_their_subject() {
    let link = ed25519_dalek::SigningKey::from_bytes(&[43; 32]);
    let vk = link.verifying_key();
    let h = TestHarness::<Cfg>::start_with((), move |c| {
        c.limited_keys = vec![wyrm_link_sdk::LimitedKey {
            key: vk,
            cap: Perm::Write,
            scopes: vec![format!("wy/{SITE}/downstream/cfg")],
            subject: wyrm_link_sdk::Subject::Is("link:rec".into()),
        }];
    })
    .await;
    let tok = |sub: &str| {
        let k = h.key("w", "~set");
        let mut claims = h.claims(&[(&k, Perm::Write)]);
        claims.sub = sub.into();
        let mut t = vec![wyrm_core::ptok::PTOK_VERSION];
        t.extend(wyrm_core::codec::to_vec(&claims).unwrap());
        use ed25519_dalek::Signer;
        let sig = link.sign(&t);
        t.extend(sig.to_bytes());
        t
    };
    assert_eq!(
        status(&h.set("w", 1.0, Some(tok("link:rec"))).await),
        Some(Status::Ok)
    );
    assert_eq!(
        status(&h.set("w", 1.0, Some(tok("user:admin"))).await),
        Some(Status::PermissionDenied)
    );
    h.stop().await;
}

/// A key bound to a subject prefix (a flow key: `flow:`) signs for every
/// subject of that kind and for no other: the request is refused before the
/// link sees it, and nothing is written.
#[tokio::test(flavor = "multi_thread")]
async fn prefix_bound_keys_sign_only_their_kind_of_subject() {
    let flows = ed25519_dalek::SigningKey::from_bytes(&[44; 32]);
    let vk = flows.verifying_key();
    let h = TestHarness::<Cfg>::start_with((), move |c| {
        c.limited_keys = vec![wyrm_link_sdk::LimitedKey {
            key: vk,
            cap: Perm::Write,
            scopes: vec![format!("wy/{SITE}/downstream/cfg")],
            subject: wyrm_link_sdk::Subject::flows(),
        }];
    })
    .await;
    let tok = |sub: &str| {
        let k = h.key("w", "~set");
        let mut claims = h.claims(&[(&k, Perm::Write)]);
        claims.sub = sub.into();
        let mut t = vec![wyrm_core::ptok::PTOK_VERSION];
        t.extend(wyrm_core::codec::to_vec(&claims).unwrap());
        use ed25519_dalek::Signer;
        let sig = flows.sign(&t);
        t.extend(sig.to_bytes());
        t
    };
    for sub in ["flow:f", "flow:fleet@top"] {
        assert_eq!(
            status(&h.set("w", 1.0, Some(tok(sub))).await),
            Some(Status::Ok),
            "{sub}"
        );
    }
    for sub in ["user:admin", "user:x@top", "link:rec", "", "flow"] {
        assert_eq!(
            status(&h.set("w", 9.0, Some(tok(sub))).await),
            Some(Status::PermissionDenied),
            "{sub:?}"
        );
    }
    h.stop().await;
}

/// A human-approved call made by an AI is audited as `<human>/ai:<agent>`
/// (the bound origin), so the journal shows both.
#[tokio::test(flavor = "multi_thread")]
async fn audit_names_the_bound_origin() {
    let h = TestHarness::<W>::start(()).await;
    let sub = h
        .session()
        .declare_subscriber(format!("wy/{SITE}/sys/audit/w"))
        .await
        .unwrap();
    let payload = wyrm_core::codec::to_vec(&wyrm_core::SetRequest {
        v: Value::Float(1.0),
    })
    .unwrap();
    let att = wyrm_core::Attachment {
        ptok: Some(h.ptok(Perm::Write)),
        origin: Some("user:test/ai:claude".into()),
        ..Default::default()
    };
    h.query(&h.key("p", "~set"), Some(payload), att).await;
    let s = tokio::time::timeout(Duration::from_secs(2), sub.recv_async())
        .await
        .expect("audit record")
        .unwrap();
    let Value::Map(m) = wyrm_core::codec::from_slice::<Value>(&s.payload().to_bytes()).unwrap()
    else {
        panic!("record is a map")
    };
    assert_eq!(m["sub"], Value::from("user:test/ai:claude"));
    h.stop().await;
}

/// A limited key is valid only under its scopes.
#[tokio::test(flavor = "multi_thread")]
async fn limited_keys_are_scoped() {
    let agent = ed25519_dalek::SigningKey::from_bytes(&[43; 32]);
    let vk = agent.verifying_key();
    let h = TestHarness::<Cfg>::start_with((), move |c| {
        c.limited_keys = vec![wyrm_link_sdk::LimitedKey {
            key: vk,
            cap: Perm::Write,
            scopes: vec![format!("wy/{SITE}/downstream/cfg/w")],
            subject: wyrm_link_sdk::Subject::Any,
        }];
    })
    .await;
    let tok = |path: &str| {
        let k = h.key(path, "~set");
        let claims = h.claims(&[(&k, Perm::Write)]);
        let mut t = vec![wyrm_core::ptok::PTOK_VERSION];
        t.extend(wyrm_core::codec::to_vec(&claims).unwrap());
        use ed25519_dalek::Signer;
        let sig = agent.sign(&t);
        t.extend(sig.to_bytes());
        t
    };
    assert_eq!(
        status(&h.set("w", 1.0, Some(tok("w"))).await),
        Some(Status::Ok)
    );
    // `c` is outside the key's scope (it would also need config)
    assert_eq!(
        status(&h.set("c", 1.0, Some(tok("c"))).await),
        Some(Status::PermissionDenied)
    );
    h.stop().await;
}

/// What [`Batcher`] saw: the result of a post during `start`, the size of
/// each batch of events it was handed, and whether one waits in it.
static POSTED_IN_START: std::sync::Mutex<Option<wyrm_link_sdk::ctx::PostErrorKind>> =
    std::sync::Mutex::new(None);
static BATCHES: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());
static HOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
static HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

struct Batcher;

impl Link for Batcher {
    const NAME: &'static str = "batcher";
    const VERSION: &'static str = "0";
    type Config = ();

    async fn start(_: (), ctx: LinkCtx) -> wyrm_link_sdk::Result<Self> {
        let e = ctx.post(0u32).expect_err("no link task yet");
        assert_eq!(e.event, 0);
        *POSTED_IN_START.lock().unwrap() = Some(e.kind);
        Ok(Batcher)
    }

    async fn on_events(&mut self, evs: Vec<wyrm_link_sdk::ctx::LinkEvent>) {
        BATCHES.lock().unwrap().push(evs.len());
        while HOLD.load(std::sync::atomic::Ordering::SeqCst) {
            HELD.store(true, std::sync::atomic::Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}

/// `post` says why it refused and gives the event back (not started, full,
/// stopped); the events that waited together reach the link in one batch.
#[tokio::test(flavor = "multi_thread")]
async fn posted_events_come_in_batches_and_refusals_say_why() {
    use std::sync::atomic::Ordering::SeqCst;
    use wyrm_link_sdk::ctx::{PostErrorKind, EVENT_DEPTH};
    let h = TestHarness::<Batcher>::start(()).await;
    assert_eq!(
        *POSTED_IN_START.lock().unwrap(),
        Some(PostErrorKind::NotStarted)
    );
    let ctx = h.ctx().clone();
    ctx.post(1u32).unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while !HELD.load(SeqCst) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the first event never came"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    for i in 0..EVENT_DEPTH {
        ctx.post(u32::try_from(i).unwrap() + 2).unwrap();
    }
    let e = ctx.post(999u32).expect_err("the inbox is full");
    assert_eq!((e.kind, e.event), (PostErrorKind::Full, 999));
    assert_eq!(e.to_string(), "the link is busy");
    HOLD.store(false, SeqCst);
    while BATCHES.lock().unwrap().len() < 2 {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the burst never came"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(*BATCHES.lock().unwrap(), [1, EVENT_DEPTH]);
    h.stop().await;
    loop {
        match ctx.post(7u32) {
            Err(e) if e.kind == PostErrorKind::Closed => break,
            r => {
                assert!(tokio::time::Instant::now() < deadline, "still open: {r:?}");
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        }
    }
}
