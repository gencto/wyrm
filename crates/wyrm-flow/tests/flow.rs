//! Flow engine end to end on an in-memory session: a mock link as the
//! data source and command target, the engine on `wy/test/dataflows`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use wyrm_client::{SigningTokens, ValEvent, WyrmClient};
use wyrm_core::{Sample, Value};
use wyrm_flow::{def, Engine, EngineStart, FlowHost};
use wyrm_link_mock::{Mock, MockConfig};
use wyrm_link_sdk::harness::{isolated_config, TEST_KEY_SEED};
use wyrm_link_sdk::{LinkConfig, LinkHandle};

const SITE: &str = "test";

#[path = "../../wyrm-wasm-host/tests/guests/mod.rs"]
mod guests;

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

fn arr(items: &[Value]) -> Value {
    Value::Array(items.to_vec())
}

fn edge(a: &str, b: &str) -> Value {
    arr(&[a.into(), b.into()])
}

fn s(x: &str) -> Value {
    Value::from(x)
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("wyrm-flow-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// Peak shaving (wiki example): two meters → sum → over the limit → shed command.
fn peak(version: u64, expr: &str) -> Value {
    map(&[
        ("id", s("peak")),
        ("version", Value::UInt(version)),
        (
            "nodes",
            map(&[
                (
                    "a",
                    map(&[("type", s("subscribe")), ("key", s("downstream/mock/p0"))]),
                ),
                (
                    "b",
                    map(&[("type", s("subscribe")), ("key", s("downstream/mock/p1"))]),
                ),
                (
                    "sum",
                    map(&[
                        ("type", s("expression")),
                        ("inputs", arr(&[s("a"), s("b")])),
                        ("expr", s(expr)),
                    ]),
                ),
                (
                    "count",
                    map(&[
                        ("type", s("expression")),
                        ("inputs", arr(&[s("a")])),
                        ("expr", s("state.n = (state.n ?? 0) + 1; state.n")),
                    ]),
                ),
                (
                    "over",
                    map(&[
                        ("type", s("if")),
                        ("op", s(">")),
                        ("values", map(&[("in.1", Value::Float(30.0))])),
                    ]),
                ),
                (
                    "total",
                    map(&[
                        ("type", s("publish")),
                        ("node", s("total")),
                        ("meta", map(&[("type", s("number")), ("unit", s("kW"))])),
                    ]),
                ),
                ("n", map(&[("type", s("publish")), ("node", s("n"))])),
                (
                    "shed",
                    map(&[
                        ("type", s("invoke")),
                        ("path", s("downstream/mock")),
                        ("action", s("reset")),
                        ("on", s("rising")),
                    ]),
                ),
                (
                    "shed_result",
                    map(&[("type", s("publish")), ("node", s("shed"))]),
                ),
                ("al", map(&[("type", s("publish")), ("node", s("al"))])),
            ]),
        ),
        (
            "edges",
            arr(&[
                edge("a.out", "sum.in.a"),
                edge("b.out", "sum.in.b"),
                edge("a.out", "count.in.a"),
                edge("count.out", "n.in"),
                edge("sum.out", "over.in.0"),
                edge("sum.out", "total.in"),
                edge("over.out", "shed.in"),
                edge("shed.out", "shed_result.in"),
                edge("over.out", "al.in"),
            ]),
        ),
        ("policy", map(&[("state_flush_s", Value::UInt(1))])),
        ("permissions", map(&[("maxperm", s("write"))])),
    ])
}

struct Env {
    session: zenoh::Session,
    client: WyrmClient,
    mock: Option<LinkHandle<Mock>>,
    engine: Option<LinkHandle<Engine>>,
    dir: PathBuf,
}

async fn engine_on(session: &zenoh::Session, dir: &std::path::Path) -> LinkHandle<Engine> {
    let host = FlowHost::open(dir, b"flow-test-hmac-key", SITE).unwrap();
    engine_with(session, host).await
}

async fn engine_with(session: &zenoh::Session, host: Arc<FlowHost>) -> LinkHandle<Engine> {
    let key = ed25519_dalek::SigningKey::from_bytes(&TEST_KEY_SEED);
    let mut lcfg = LinkConfig::new(SITE, "dataflows");
    lcfg.root = Some(format!("wy/{SITE}/dataflows"));
    lcfg.admin_keys = vec![key.verifying_key()];
    wyrm_link_sdk::spawn::<Engine>(
        session.clone(),
        lcfg,
        EngineStart {
            host,
            admin_keys: vec![key.verifying_key()],
            proof_keys: Vec::new(),
        },
    )
    .await
    .unwrap()
}

impl Env {
    async fn start(name: &str) -> Self {
        let dir = temp(name);
        let session = zenoh::open(isolated_config()).await.unwrap();
        let key = ed25519_dalek::SigningKey::from_bytes(&TEST_KEY_SEED);
        // links trust the operator key and the engine's own key
        let flow_key = FlowHost::open(&dir, b"flow-test-hmac-key", SITE)
            .unwrap()
            .verifying_key();
        let mut lcfg = LinkConfig::new(SITE, "mock");
        lcfg.admin_keys = vec![key.verifying_key(), flow_key];
        let mock = wyrm_link_sdk::spawn::<Mock>(
            session.clone(),
            lcfg,
            MockConfig {
                points: 2,
                rate_hz: 20.0,
                depth: 0,
                fanout: 1,
                writable: true,
            },
        )
        .await
        .unwrap();
        let engine = engine_on(&session, &dir).await;
        let client = WyrmClient::new(session.clone())
            .with_tokens(Arc::new(SigningTokens::new(key, SITE)))
            .with_timeout(Duration::from_secs(3));
        Self {
            session,
            client,
            mock: Some(mock),
            engine: Some(engine),
            dir,
        }
    }

    async fn deploy(&self, def: Value) -> Result<(), wyrm_client::ClientError> {
        self.client
            .invoke_one(
                &format!("wy/{SITE}/dataflows"),
                "deploy",
                deploy_args(&self.client, def),
            )
            .await
            .map(|_| ())
    }

    fn last(&self, path: &str) -> Option<Sample> {
        self.engine.as_ref().unwrap().ctx().last(path)
    }

    async fn restart_engine(&mut self) {
        self.engine.take().unwrap().stop().await;
        self.engine = Some(engine_on(&self.session, &self.dir).await);
    }

    async fn stop(mut self) {
        if let Some(e) = self.engine.take() {
            e.stop().await;
        }
        if let Some(m) = self.mock.take() {
            m.stop().await;
        }
    }
}

/// `{def, proofs}`: one token from the deployer per command target.
fn deploy_args(c: &WyrmClient, def: Value) -> Value {
    let proofs = wyrm_flow::command_targets(&def, SITE)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|t| c.proof(&t).map(|p| (t, Value::Bytes(p))))
        .collect();
    map(&[("def", def), ("proofs", Value::Map(proofs))])
}

async fn wait<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(tokio::time::Instant::now() < deadline, "timeout: {what}");
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
}

fn num(s: &Sample) -> f64 {
    s.v.as_f64().unwrap_or(f64::NAN)
}

#[test]
fn compiler_checks() {
    assert!(def::compile(&peak(1, "a.v + b.v")).is_ok());
    let e = def::compile(&peak(1, "a.v + c.v")).unwrap_err();
    assert!(e.to_string().starts_with("nodes.sum.expr:"), "{e}");
    // maxperm below what invoke needs
    let mut d = peak(1, "a.v + b.v");
    if let Value::Map(m) = &mut d {
        m.insert("permissions".into(), map(&[("maxperm", s("read"))]));
    }
    let e = def::compile(&d).unwrap_err();
    assert!(e.to_string().starts_with("permissions.maxperm"), "{e}");
    // config only for actions on sites below (spec 06 step 7, ADR 0075): none here
    if let Value::Map(m) = &mut d {
        m.insert("permissions".into(), map(&[("maxperm", s("config"))]));
    }
    let e = def::compile(&d).unwrap_err();
    assert!(
        e.to_string()
            .contains("config only for actions on sites below"),
        "{e}"
    );
    // cycle without delay, then through delay
    let cyc = |via_delay: bool| {
        map(&[
            ("id", s("c")),
            (
                "nodes",
                map(&[
                    ("x", map(&[("type", s("scale"))])),
                    (
                        "y",
                        if via_delay {
                            map(&[("type", s("delay")), ("ms", Value::UInt(10))])
                        } else {
                            map(&[("type", s("scale"))])
                        },
                    ),
                ]),
            ),
            (
                "edges",
                arr(&[edge("x.out", "y.in"), edge("y.out", "x.in")]),
            ),
        ])
    };
    assert!(def::compile(&cyc(false))
        .unwrap_err()
        .to_string()
        .contains("cycle"));
    assert!(def::compile(&cyc(true)).is_ok());
    // bad port and unknown type
    let bad = map(&[
        ("id", s("p")),
        ("nodes", map(&[("x", map(&[("type", s("scale"))]))])),
        ("edges", arr(&[edge("x.nope", "x.in")])),
    ]);
    assert!(def::compile(&bad)
        .unwrap_err()
        .to_string()
        .contains("no output nope"));
    let unk = map(&[
        ("id", s("u")),
        ("nodes", map(&[("x", map(&[("type", s("teleport"))]))])),
    ]);
    assert!(def::compile(&unk)
        .unwrap_err()
        .to_string()
        .contains("unknown node type"));
    // an editor's layout (spec 06 0.2.5): checked, and not part of a node
    let with = |xy: Value| {
        let mut d = peak(1, "a.v + b.v");
        if let Value::Map(m) = &mut d {
            m.insert("layout".into(), map(&[("sum", xy)]));
        }
        d
    };
    let a = def::compile(&with(arr(&[Value::UInt(10), Value::Float(20.5)]))).unwrap();
    let b = def::compile(&with(arr(&[Value::UInt(300), Value::UInt(40)]))).unwrap();
    assert_eq!(
        a.0.nodes["sum"].hash, b.0.nodes["sum"].hash,
        "moving keeps the state"
    );
    let e = def::compile(&with(s("left"))).unwrap_err();
    assert!(e.to_string().starts_with("layout.sum"), "{e}");
    // at most MAX_NODES nodes (step 8): each is a task and an inbox
    let many = |n: usize| {
        let nodes = (0..n)
            .map(|i| (format!("n{i}"), map(&[("type", s("not"))])))
            .collect();
        map(&[("id", s("many")), ("nodes", Value::Map(nodes))])
    };
    assert!(def::compile(&many(def::MAX_NODES)).is_ok());
    let e = def::compile(&many(def::MAX_NODES + 1)).unwrap_err();
    assert!(e.to_string().starts_with("nodes: 1001 nodes > 1000"), "{e}");
}

#[tokio::test(flavor = "multi_thread")]
async fn peak_shaving_hot_swap_and_restart() {
    let mut env = Env::start("peak").await;
    // fixed meter values (the mock holds written values): sum 35 > the limit 30
    env.client
        .set(&format!("wy/{SITE}/downstream/mock/p0"), 20.0)
        .await
        .unwrap();
    env.client
        .set(&format!("wy/{SITE}/downstream/mock/p1"), 15.0)
        .await
        .unwrap();
    env.deploy(peak(1, "a.v + b.v")).await.unwrap();

    // total = p0 + p1 (≈ 20..60), published as a flow node
    let total = wait("total", || env.last("peak/nodes/total")).await;
    assert!(num(&total) > 0.0);
    // `over` (limit 30) goes true: the rising edge → `reset` on the mock → result published
    let mut vals = env
        .client
        .subscribe(&format!("wy/{SITE}/dataflows/peak/nodes/shed"))
        .await
        .unwrap();
    let _ = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Some(ValEvent::Sample { .. }) = vals.next().await {
                break;
            }
        }
    })
    .await;
    // the invoke result appears once `over` went true; with p0+p1 ≈ 40 it does
    wait("shed invoked", || env.last("peak/nodes/shed")).await;

    // hot swap: a new expression without restart; `count` keeps its state
    let before = wait("count", || {
        env.last("peak/nodes/n").filter(|s| num(s) >= 3.0)
    })
    .await;
    env.deploy(peak(2, "a.v + b.v + 1000")).await.unwrap();
    wait("new expression", || {
        env.last("peak/nodes/total").filter(|s| num(s) > 1000.0)
    })
    .await;
    let after = wait("count continues", || env.last("peak/nodes/n")).await;
    assert!(
        num(&after) >= num(&before),
        "unchanged node kept its state ({} → {})",
        num(&before),
        num(&after)
    );

    // a broken draft keeps the running version
    let err = env.deploy(peak(3, "a.v + nope.v")).await.unwrap_err();
    assert!(err.message.contains("nodes.sum.expr"), "{err}");
    tokio::time::sleep(Duration::from_millis(200)).await;
    let t0 = env.last("peak/nodes/total").unwrap().t;
    wait("still running", || {
        env.last("peak/nodes/total").filter(|s| s.t > t0)
    })
    .await;

    // node state survives an engine restart
    let n_before = num(&env.last("peak/nodes/n").unwrap());
    env.restart_engine().await;
    let n_after = wait("count after restart", || env.last("peak/nodes/n")).await;
    assert!(
        num(&n_after) > n_before,
        "state restored: {n_before} → {}",
        num(&n_after)
    );

    // stop / start / remove
    let flow = format!("wy/{SITE}/dataflows/peak");
    env.client
        .invoke_one(&flow, "stop", Value::Map(Default::default()))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let t1 = env.last("peak/nodes/total").map(|s| s.t).unwrap_or(0);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        env.last("peak/nodes/total").map(|s| s.t).unwrap_or(0),
        t1,
        "stopped"
    );
    env.client
        .invoke_one(&flow, "start", Value::Map(Default::default()))
        .await
        .unwrap();
    wait("running again", || {
        env.last("peak/nodes/total").filter(|s| s.t > t1)
    })
    .await;
    env.client
        .invoke_one(&flow, "remove", Value::Map(Default::default()))
        .await
        .unwrap();
    assert!(env.client.meta(&flow).await.is_err());
    env.stop().await;
}

/// A stopped engine has let go of its store when `stop` returns: the next instance opens it
/// at once (no retry), also with a watch and a preview open at the stop (ADR 0038 §6). The
/// supervisor, the node tasks, the streams and the engine itself are all gone by then.
#[tokio::test(flavor = "multi_thread")]
async fn stop_releases_the_store_at_once() {
    const ROUNDS: usize = 15;
    let mut env = Env::start("release").await;
    env.engine.take().unwrap().stop().await;
    let flow = format!("wy/{SITE}/dataflows/peak");
    let root = format!("wy/{SITE}/dataflows");
    for round in 0..ROUNDS {
        let host = FlowHost::open(&env.dir, b"flow-test-hmac-key", SITE)
            .unwrap_or_else(|e| panic!("round {round}: store still held after the stop: {e}"));
        let weak = Arc::downgrade(&host);
        env.engine = Some(engine_with(&env.session, host).await);
        if round == 0 {
            env.deploy(peak(1, "a.v + b.v")).await.unwrap();
        }
        // the stored flow runs again (a supervisor and node tasks hold the state)
        wait("total", || env.last("peak/nodes/total")).await;
        // a watch and a preview are streaming when the engine stops (every other round, so
        // plain stops are covered too)
        let streams = if round % 2 == 0 {
            let mut w = env.client.invoke(&flow, "watch", map(&[])).await.unwrap();
            w.next().await.unwrap().unwrap().unwrap();
            let mut p = env
                .client
                .invoke(&root, "preview", map(&[("def", draft())]))
                .await
                .unwrap();
            p.next().await.unwrap().unwrap().unwrap();
            Some((w, p))
        } else {
            None
        };
        env.engine.take().unwrap().stop().await;
        assert_eq!(
            weak.strong_count(),
            0,
            "round {round}: something the engine started outlived its stop"
        );
        drop(streams);
    }
    env.stop().await;
}

/// Deploying needs `config`; a flow never gets more than its deployer.
#[tokio::test(flavor = "multi_thread")]
async fn deploy_needs_config() {
    let env = Env::start("deployer").await;
    let key = ed25519_dalek::SigningKey::from_bytes(&TEST_KEY_SEED);
    let writer = SigningTokens::new(key, SITE).max(wyrm_core::Perm::Write);
    let c = WyrmClient::new(env.session.clone())
        .with_tokens(Arc::new(writer))
        .with_timeout(Duration::from_secs(3));
    let e = c
        .invoke_one(
            &format!("wy/{SITE}/dataflows"),
            "deploy",
            deploy_args(&c, peak(1, "a.v + b.v")),
        )
        .await
        .unwrap_err();
    assert!(e.is(wyrm_core::Status::PermissionDenied), "{e}");
    env.stop().await;
}

/// ADR 0046, amendment 2026-12-21: the engine trusts a flow key of an upstream site only for
/// the subjects of flows. A token of that key with another subject gets nothing here; with a
/// flow's subject it runs the four flow actions of ADR 0075 and no other; a key trusted for
/// any subject (an upstream's admin key) deploys as before.
#[tokio::test(flavor = "multi_thread")]
async fn a_flow_key_from_above_signs_only_for_flows() {
    use wyrm_core::{Perm, Status};
    use wyrm_link_sdk::{LimitedKey, Subject};
    let dir = temp("flowkey");
    let session = zenoh::open(isolated_config()).await.unwrap();
    let admin = ed25519_dalek::SigningKey::from_bytes(&TEST_KEY_SEED);
    let flow_above = ed25519_dalek::SigningKey::from_bytes(&[61; 32]);
    let admin_above = ed25519_dalek::SigningKey::from_bytes(&[62; 32]);
    let root = format!("wy/{SITE}/dataflows");
    let trusted = |key: &ed25519_dalek::SigningKey, subject| LimitedKey {
        key: key.verifying_key(),
        cap: Perm::Config,
        scopes: vec![root.clone()],
        subject,
    };
    let mut lcfg = LinkConfig::new(SITE, "dataflows");
    lcfg.root = Some(root.clone());
    lcfg.admin_keys = vec![admin.verifying_key()];
    lcfg.limited_keys = vec![
        trusted(&flow_above, Subject::flows()),
        trusted(&admin_above, Subject::Any),
    ];
    let engine = wyrm_link_sdk::spawn::<Engine>(
        session.clone(),
        lcfg,
        EngineStart {
            host: FlowHost::open(&dir, b"flow-test-hmac-key", SITE).unwrap(),
            admin_keys: vec![admin.verifying_key()],
            proof_keys: Vec::new(),
        },
    )
    .await
    .unwrap();
    let client = |key: &ed25519_dalek::SigningKey, sub: &str| {
        WyrmClient::new(session.clone())
            .with_tokens(Arc::new(SigningTokens::new(key.clone(), SITE).subject(sub)))
            .with_timeout(Duration::from_secs(3))
    };
    // a flow with no source and no command target: it needs no proof and no `auth`
    let idle = |id: &str| {
        map(&[
            ("id", s(id)),
            ("version", Value::UInt(1)),
            (
                "nodes",
                map(&[(
                    "a",
                    map(&[("type", s("number")), ("value", Value::UInt(2))]),
                )]),
            ),
            ("edges", arr(&[])),
        ])
    };
    let deploy = |id: &str| map(&[("def", idle(id)), ("proofs", map(&[]))]);
    // any subject through the upstream's admin key, as before
    client(&admin_above, "user:ann@top")
        .invoke_one(&root, "deploy", deploy("one"))
        .await
        .unwrap();
    let block = map(&[
        ("name", s("b")),
        ("def", map(&[("nodes", map(&[])), ("edges", arr(&[]))])),
    ]);
    let root_actions = [
        ("deploy", deploy("two")),
        ("put_block", block),
        ("put_artifact", map(&[("bytes", Value::Bytes(vec![0; 8]))])),
        ("validate", map(&[("def", idle("two"))])),
        ("list_blocks", map(&[])),
        ("remove_block", map(&[("name", s("b"))])),
    ];
    // the flow key under a subject that is no flow's: refused before the engine reads it
    for sub in ["user:x", "user:ann@top", "link:rec", "ai:x", ""] {
        let c = client(&flow_above, sub);
        for (action, args) in &root_actions {
            let e = c.invoke_one(&root, action, args.clone()).await.unwrap_err();
            assert!(e.is(Status::PermissionDenied), "{sub:?} {action}: {e}");
        }
        for action in ["stop", "remove", "rollback", "trigger"] {
            let e = c
                .invoke_one(&format!("{root}/one"), action, map(&[]))
                .await
                .unwrap_err();
            assert!(e.is(Status::PermissionDenied), "{sub:?} one/{action}: {e}");
        }
    }
    // under a flow's subject: a flow is deployed (ADR 0075, amendment 2026-12-23), the other
    // root actions are still refused, a flow is stopped and started
    let flow = client(&flow_above, "flow:fleet@top");
    for (action, args) in &root_actions {
        if *action == "deploy" {
            flow.invoke_one(&root, action, args.clone()).await.unwrap();
            continue;
        }
        let e = flow
            .invoke_one(&root, action, args.clone())
            .await
            .unwrap_err();
        assert!(e.is(Status::PermissionDenied), "flow {action}: {e}");
    }
    for action in ["stop", "start"] {
        flow.invoke_one(&format!("{root}/one"), action, map(&[]))
            .await
            .unwrap();
    }
    // nothing of the refused calls was kept: the library holds no block
    let blocks = client(&admin, "user:admin")
        .invoke_one(&root, "list_blocks", map(&[]))
        .await
        .unwrap();
    assert!(
        !matches!(&blocks, Some(Value::Array(rows)) if !rows.is_empty()),
        "{blocks:?}"
    );
    engine.stop().await;
}

/// `config` on `dataflows/**` alone does not let a flow command devices: the
/// deployer proves its own rights on every target.
#[tokio::test(flavor = "multi_thread")]
async fn deploy_needs_proofs_for_targets() {
    let env = Env::start("proofs").await;
    let flows = format!("wy/{SITE}/dataflows");
    // no proofs
    let e = env
        .client
        .invoke_one(&flows, "deploy", map(&[("def", peak(1, "a.v + b.v"))]))
        .await
        .unwrap_err();
    assert!(e.is(wyrm_core::Status::PermissionDenied), "{e}");
    // a deployer whose grants cover only dataflows/** cannot mint proofs
    let key = ed25519_dalek::SigningKey::from_bytes(&TEST_KEY_SEED);
    let flows_only = SigningTokens::new(key, SITE).grants(vec![wyrm_core::ptok::Grant {
        k: format!("{flows}/**"),
        p: wyrm_core::Perm::Config,
    }]);
    let c = WyrmClient::new(env.session.clone())
        .with_tokens(Arc::new(flows_only))
        .with_timeout(Duration::from_secs(3));
    let e = c
        .invoke_one(&flows, "deploy", deploy_args(&c, peak(1, "a.v + b.v")))
        .await
        .unwrap_err();
    assert!(e.is(wyrm_core::Status::PermissionDenied), "{e}");
    // targets outside wy/<site>/downstream/ or with wildcards are refused
    for path in ["sys/links/mock", "downstream/*"] {
        let mut d = peak(1, "a.v + b.v");
        if let Value::Map(m) = &mut d {
            if let Some(Value::Map(nodes)) = m.get_mut("nodes") {
                if let Some(Value::Map(shed)) = nodes.get_mut("shed") {
                    shed.insert("path".into(), s(path));
                }
            }
        }
        let e = env.deploy(d).await.unwrap_err();
        assert!(e.is(wyrm_core::Status::InvalidParameter), "{path}: {e}");
    }
    // review FLOW-1: the deployer must be able to read every source (its token's `auth`)
    let key = ed25519_dalek::SigningKey::from_bytes(&TEST_KEY_SEED);
    let blind = SigningTokens::new(key, SITE).grants(vec![
        wyrm_core::ptok::Grant {
            k: format!("wy/{SITE}/downstream/mock/p0"),
            p: wyrm_core::Perm::None,
        },
        wyrm_core::ptok::Grant {
            k: format!("wy/{SITE}/**"),
            p: wyrm_core::Perm::Config,
        },
    ]);
    let c = WyrmClient::new(env.session.clone())
        .with_tokens(Arc::new(blind))
        .with_timeout(Duration::from_secs(3));
    let e = c
        .invoke_one(&flows, "deploy", deploy_args(&c, peak(1, "a.v + b.v")))
        .await
        .unwrap_err();
    // (the same flow deploys below with the p0 grant gone; the denial carries no detail)
    assert!(e.is(wyrm_core::Status::PermissionDenied), "{e}");
    // review FLOW-1: sources read this site's downstream, dataflows or storage, and a site
    // below this broker (ADR 0075); this broker has none below
    for key in [
        "sys/audit/mock".to_owned(),
        "pub/x".to_owned(),
        "upstream/central".to_owned(),
        "wy/other/downstream/mock/p0".to_owned(),
        format!("wy/{SITE}/sys/status"),
        format!("wy/{SITE}/downstreamx/p"),
        "wy/*/downstream/mock/p0".to_owned(),
    ] {
        let mut d = peak(1, "a.v + b.v");
        if let Value::Map(m) = &mut d {
            if let Some(Value::Map(nodes)) = m.get_mut("nodes") {
                if let Some(Value::Map(a)) = nodes.get_mut("a") {
                    a.insert("key".into(), s(&key));
                }
            }
        }
        let e = env.deploy(d).await.unwrap_err();
        assert!(e.is(wyrm_core::Status::InvalidParameter), "{key}: {e}");
        let said = e.to_string();
        assert!(
            said.contains("a source reads") || said.contains("a site below this broker"),
            "{key}: {e}"
        );
    }
    assert!(env.deploy(peak(1, "a.v + b.v")).await.is_ok());
    env.stop().await;
}

/// `const 5 → wasm(artifact) → publish w` (+ an optional spinning wasm node).
fn wasm_flow(version: u64, artifact: &str, spin: Option<&str>) -> Value {
    let mut nodes = vec![
        ("c", map(&[("type", s("const")), ("value", Value::UInt(5))])),
        (
            "x",
            map(&[
                ("type", s("wasm")),
                ("artifact", s(artifact)),
                ("config", map(&[("k", Value::UInt(1))])),
            ]),
        ),
        ("w", map(&[("type", s("publish")), ("node", s("w"))])),
    ];
    let mut edges = vec![edge("c.out", "x.in"), edge("x.out", "w.in")];
    if let Some(a) = spin {
        nodes.push((
            "spin",
            map(&[
                ("type", s("wasm")),
                ("artifact", s(a)),
                ("fuel", Value::UInt(100_000)),
            ]),
        ));
        edges.push(edge("c.out", "spin.in"));
    }
    map(&[
        ("id", s("wf")),
        ("version", Value::UInt(version)),
        ("nodes", map(&nodes)),
        ("edges", arr(&edges)),
    ])
}

async fn put_artifact(env: &Env, bytes: Vec<u8>) -> Result<String, wyrm_client::ClientError> {
    let r = env
        .client
        .invoke_one(
            &format!("wy/{SITE}/dataflows"),
            "put_artifact",
            map(&[("bytes", Value::Bytes(bytes))]),
        )
        .await?;
    match r {
        Some(Value::Map(m)) => match m.get("artifact") {
            Some(Value::Str(a)) => Ok(a.clone()),
            other => panic!("artifact: {other:?}"),
        },
        other => panic!("put_artifact: {other:?}"),
    }
}

/// Iteration 8 criterion: a `.wasm` node is loaded and replaced without a
/// restart; a fuel trap in one node does not stop the flow.
#[tokio::test(flavor = "multi_thread")]
async fn wasm_node_hot_load() {
    let mut env = Env::start("wasm").await;
    let a = put_artifact(&env, guests::add(1)).await.unwrap();
    assert_eq!(a, wyrm_core::hex::sha256_hex(guests::add(1)));
    let spin = put_artifact(&env, guests::spin()).await.unwrap();
    // flow `~val` states (no storage here: watch the publications)
    let states = Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut sub = env
        .client
        .subscribe(&format!("wy/{SITE}/dataflows/wf"))
        .await
        .unwrap();
    let st2 = states.clone();
    tokio::spawn(async move {
        while let Some(ev) = sub.next().await {
            if let ValEvent::Sample { sample, .. } = ev {
                if let Value::Map(m) = sample.v {
                    st2.lock().unwrap().push(m.get("state").cloned());
                }
            }
        }
    });
    env.deploy(wasm_flow(1, &a, Some(&spin))).await.unwrap();
    let v = wait("wasm output", || env.last("wf/nodes/w")).await;
    assert_eq!(v.v, Value::UInt(6));
    // the spinning node ran out of fuel; the flow never left `running`
    tokio::time::sleep(Duration::from_millis(300)).await;
    let seen = states.lock().unwrap().clone();
    assert!(!seen.is_empty());
    assert!(seen.iter().all(|s| *s == Some(Value::UInt(0))), "{seen:?}");

    // hot load: a new artifact and a new definition, same engine
    let b = put_artifact(&env, guests::add(10)).await.unwrap();
    env.deploy(wasm_flow(2, &b, None)).await.unwrap();
    wait("new code", || {
        env.last("wf/nodes/w").filter(|s| s.v == Value::UInt(15))
    })
    .await;

    // unknown artifact, sandbox violation, wrong world: refused, v2 keeps running
    let missing = "0".repeat(64);
    let e = env.deploy(wasm_flow(3, &missing, None)).await.unwrap_err();
    assert!(e.message.contains("nodes.x.artifact: no artifact"), "{e}");
    let e = put_artifact(&env, guests::importing("wasi:filesystem/types@0.2.0"))
        .await
        .unwrap_err();
    assert!(e.message.contains("wasi:filesystem/types@0.2.0"), "{e}");
    assert!(put_artifact(&env, guests::register()).await.is_err());
    assert!(put_artifact(&env, b"not wasm".to_vec()).await.is_err());

    // artifacts and the flow survive an engine restart
    env.restart_engine().await;
    wait("after restart", || {
        env.last("wf/nodes/w").filter(|s| s.v == Value::UInt(15))
    })
    .await;
    env.stop().await;
}

#[test]
fn wasm_config_checks() {
    let ok = |cfg: Value| def::compile(&cfg).map(|_| ()).map_err(|e| e.to_string());
    let a = "ab".repeat(32);
    assert!(ok(wasm_flow(1, &a, None)).is_ok());
    let e = ok(wasm_flow(1, "sha256:abc", None)).unwrap_err();
    assert!(e.contains("nodes.x: artifact"), "{e}");
    let mut d = wasm_flow(1, &a, None);
    if let Value::Map(m) = &mut d {
        if let Some(Value::Map(nodes)) = m.get_mut("nodes") {
            if let Some(Value::Map(x)) = nodes.get_mut("x") {
                x.insert("memory_mb".into(), Value::UInt(4096));
            }
        }
    }
    assert!(ok(d).unwrap_err().contains("memory_mb"));
}

/// T11: replaced definitions are kept; `rollback` redeploys one as a new
/// version with the same checks as `deploy` (proofs required).
#[tokio::test(flavor = "multi_thread")]
async fn history_and_rollback() {
    let env = Env::start("history").await;
    // The flow's `~val` names its deployer (ADR 0008: flows outlive their
    // deployer's rights, so operators need to find them).
    let by = Arc::new(std::sync::Mutex::new(None));
    let mut sub = env
        .client
        .subscribe(&format!("wy/{SITE}/dataflows/peak"))
        .await
        .unwrap();
    let by2 = by.clone();
    tokio::spawn(async move {
        while let Some(ev) = sub.next().await {
            if let ValEvent::Sample { sample, .. } = ev {
                if let Value::Map(m) = sample.v {
                    *by2.lock().unwrap() = m.get("deployed_by").cloned();
                }
            }
        }
    });
    env.deploy(peak(1, "a.v + b.v")).await.unwrap();
    env.deploy(peak(2, "a.v - b.v")).await.unwrap();
    let flow = format!("wy/{SITE}/dataflows/peak");
    let h = env
        .client
        .invoke_one(&flow, "history", map(&[]))
        .await
        .unwrap();
    let Some(Value::Array(defs)) = h else {
        panic!("history is an array: {h:?}")
    };
    assert_eq!(defs.len(), 2, "v1 and the current v2");
    wait("deployed_by", || by.lock().unwrap().clone()).await;
    assert_eq!(*by.lock().unwrap(), Some(s("svc:wyr")));
    // rollback without proofs is refused (the flow has an invoke sink)
    let e = env
        .client
        .invoke_one(&flow, "rollback", map(&[("version", Value::UInt(1))]))
        .await
        .unwrap_err();
    assert!(e.is(wyrm_core::Status::PermissionDenied), "{e}");
    // with proofs: v1's definition comes back as version 3
    let Value::Map(mut args) = deploy_args(&env.client, peak(1, "a.v + b.v")) else {
        panic!()
    };
    args.remove("def");
    args.insert("version".into(), Value::UInt(1));
    env.client
        .invoke_one(&flow, "rollback", Value::Map(args))
        .await
        .unwrap();
    let h = env
        .client
        .invoke_one(&flow, "history", map(&[]))
        .await
        .unwrap();
    let Some(Value::Array(defs)) = h else {
        panic!()
    };
    let last = defs.last().unwrap();
    let Value::Map(m) = last else { panic!() };
    assert_eq!(m["version"], Value::UInt(3));
    let Value::Map(nodes) = &m["nodes"] else {
        panic!()
    };
    let Value::Map(sum) = &nodes["sum"] else {
        panic!()
    };
    assert_eq!(sum["expr"], s("a.v + b.v"));
    // unknown version
    let e = env
        .client
        .invoke_one(&flow, "rollback", map(&[("version", Value::UInt(42))]))
        .await
        .unwrap_err();
    assert!(e.is(wyrm_core::Status::NotFound), "{e}");
    env.stop().await;
}

/// ADR 0032: logic blocks run in a deployed flow: a variable at start, an operator on its
/// inputs, a value published.
#[tokio::test(flavor = "multi_thread")]
async fn logic_blocks_in_a_deployed_flow() {
    let env = Env::start("blocks").await;
    let def = map(&[
        ("id", s("calc")),
        ("version", Value::UInt(1)),
        (
            "nodes",
            map(&[
                (
                    "a",
                    map(&[("type", s("number")), ("value", Value::UInt(40))]),
                ),
                ("b", map(&[("type", s("number")), ("value", s("2"))])),
                ("sum", map(&[("type", s("add"))])),
                (
                    "label",
                    map(&[
                        ("type", s("if")),
                        ("op", s(">")),
                        ("then", s("big")),
                        ("else", s("small")),
                    ]),
                ),
                ("show", map(&[("type", s("publish")), ("node", s("total"))])),
                ("word", map(&[("type", s("publish")), ("node", s("label"))])),
            ]),
        ),
        (
            "edges",
            arr(&[
                edge("a.out", "sum.in.0"),
                edge("b.out", "sum.in.1"),
                edge("sum.out", "show.in"),
                edge("sum.out", "label.in.0"),
                edge("a.out", "label.in.1"),
                edge("label.out", "word.in"),
            ]),
        ),
    ]);
    env.deploy(def).await.unwrap();
    let total = wait("total", || {
        env.last("calc/nodes/total")
            .filter(|s| s.v.as_f64() == Some(42.0))
    })
    .await;
    assert_eq!(total.q, wyrm_core::Quality::Good);
    wait("label", || {
        env.last("calc/nodes/label")
            .filter(|s| s.v == Value::from("big"))
    })
    .await;
    env.stop().await;
}

fn at<'a>(v: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter().try_fold(v, |v, k| match v {
        Value::Map(m) => m.get(*k),
        _ => None,
    })
}

fn keys(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::Map(m)) => m.keys().cloned().collect(),
        _ => Vec::new(),
    }
}

/// A source, a round block whose parameter and input feed other blocks (ADR 0038 §1).
fn watched(version: u64) -> Value {
    map(&[
        ("id", s("w")),
        ("version", Value::UInt(version)),
        (
            "nodes",
            map(&[
                (
                    "a",
                    map(&[("type", s("subscribe")), ("key", s("downstream/mock/p0"))]),
                ),
                (
                    "r",
                    map(&[("type", s("round")), ("precision", Value::UInt(1))]),
                ),
                ("x", map(&[("type", s("number"))])),
                ("out", map(&[("type", s("publish")), ("node", s("out"))])),
                ("prec", map(&[("type", s("publish")), ("node", s("prec"))])),
                ("rin", map(&[("type", s("publish")), ("node", s("rin"))])),
            ]),
        ),
        (
            "edges",
            arr(&[
                edge("a.out", "r.in"),
                edge("r.out", "out.in"),
                // a parameter's echo and an input's echo
                edge("r.precision", "x.in"),
                edge("x.out", "prec.in"),
                edge("r.in", "rin.in"),
            ]),
        ),
    ])
}

#[tokio::test(flavor = "multi_thread")]
async fn echo_outputs_feed_other_blocks() {
    let env = Env::start("echo").await;
    env.deploy(watched(1)).await.unwrap();
    // the parameter's effective value, sent once at start
    wait("precision echo", || {
        env.last("w/nodes/prec")
            .filter(|s| s.v.as_f64() == Some(1.0))
    })
    .await;
    // the input's samples, as the block got them; the block rounds them
    let rin = wait("input echo", || env.last("w/nodes/rin")).await;
    let out = wait("rounded", || env.last("w/nodes/out")).await;
    assert!(rin.v.as_f64().is_some() && out.v.as_f64().is_some());
    env.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn watch_streams_live_values() {
    let env = Env::start("watch").await;
    env.deploy(watched(1)).await.unwrap();
    let flow = format!("wy/{SITE}/dataflows/w");
    let mut st = env
        .client
        .invoke(&flow, "watch", map(&[("max_hz", Value::UInt(4))]))
        .await
        .unwrap();
    let first = st.next().await.unwrap().unwrap().unwrap();
    assert_eq!(at(&first, &["snapshot"]), Some(&Value::Bool(true)));
    assert!(matches!(at(&first, &["t"]), Some(Value::UInt(_))));
    assert_eq!(
        at(&first, &["nodes", "r", "params", "precision"]),
        Some(&Value::UInt(1))
    );
    assert_eq!(
        keys(at(&first, &["nodes"])),
        ["a", "out", "prec", "r", "rin", "x"]
    );
    // changes: the samples the round block takes and sends, at most 4 rows a second
    let t0 = tokio::time::Instant::now();
    let mut rows = 0;
    let mut seen_in = false;
    while t0.elapsed() < Duration::from_millis(1600) {
        let row = st.next().await.unwrap().unwrap().unwrap();
        assert_eq!(at(&row, &["snapshot"]), Some(&Value::Bool(false)));
        if let Some(Value::Array(pair)) = at(&row, &["nodes", "r", "in", "in"]) {
            assert!(pair[0].as_f64().is_some());
            assert_eq!(pair[1], Value::UInt(0), "quality good");
            seen_in = true;
        }
        // the outputs and the wired echo go out, the unwired echoes are never built
        for k in keys(at(&row, &["nodes", "r", "out"])) {
            assert!(["out", "text", "in"].contains(&k.as_str()), "r.{k}");
        }
        if at(&row, &["nodes", "a"]).is_some() {
            assert_eq!(keys(at(&row, &["nodes", "a", "out"])), ["out"]);
        }
        rows += 1;
    }
    assert!(seen_in, "a change row with r.in");
    assert!((2..=8).contains(&rows), "{rows} rows in 1.6 s at 4 Hz");
    // `ports`: row 1, here while the watch records
    let snap = env
        .client
        .invoke_one(&flow, "ports", map(&[("nodes", arr(&[s("r")]))]))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(keys(at(&snap, &["nodes"])), ["r"]);
    assert!(at(&snap, &["nodes", "r", "out", "out"]).is_some());
    // a redeploy ends the watch with its version
    env.deploy(watched(2)).await.unwrap();
    let last = loop {
        let row = st.next().await.unwrap().unwrap().unwrap();
        if at(&row, &["redeployed"]).is_some() {
            break row;
        }
    };
    assert_eq!(at(&last, &["redeployed"]), Some(&Value::UInt(2)));
    assert!(st.next().await.is_none(), "the stream ended");
    env.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn watch_needs_the_rights_on_the_sources() {
    use wyrm_core::ptok::Grant;
    use wyrm_core::Perm;
    let env = Env::start("watch-rights").await;
    env.deploy(watched(1)).await.unwrap();
    let flow = format!("wy/{SITE}/dataflows/w");
    let key = ed25519_dalek::SigningKey::from_bytes(&TEST_KEY_SEED);
    // may read the flow, not its source
    let tokens = SigningTokens::new(key.clone(), SITE)
        .subject("user:viewer")
        .max(Perm::Read)
        .grants(vec![Grant {
            k: format!("wy/{SITE}/dataflows/**"),
            p: Perm::Read,
        }]);
    let viewer = WyrmClient::new(env.session.clone())
        .with_tokens(Arc::new(tokens))
        .with_timeout(Duration::from_secs(3));
    for action in ["watch", "ports"] {
        let e = match viewer.invoke(&flow, action, map(&[])).await {
            Ok(mut s) => s.next().await.unwrap().unwrap_err(),
            Err(e) => e,
        };
        assert_eq!(
            e.status,
            wyrm_core::status::StatusCode::Known(wyrm_core::Status::PermissionDenied),
            "{action}: {e}"
        );
        // the SDK sends `permission_denied` without its text (the engine names the key)
    }
    // with the right on the source it opens
    let tokens = SigningTokens::new(key, SITE)
        .subject("user:viewer")
        .max(Perm::Read)
        .grants(vec![
            Grant {
                k: format!("wy/{SITE}/dataflows/**"),
                p: Perm::Read,
            },
            Grant {
                k: format!("wy/{SITE}/downstream/mock/**"),
                p: Perm::Read,
            },
        ]);
    let reader = WyrmClient::new(env.session.clone())
        .with_tokens(Arc::new(tokens))
        .with_timeout(Duration::from_secs(3));
    let snap = reader
        .invoke_one(&flow, "ports", map(&[]))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(at(&snap, &["snapshot"]), Some(&Value::Bool(true)));
    // bad arguments
    let e = env
        .client
        .invoke_one(&flow, "ports", map(&[("nodes", arr(&[s("nope")]))]))
        .await
        .unwrap_err();
    assert_eq!(
        e.status,
        wyrm_core::status::StatusCode::Known(wyrm_core::Status::InvalidParameter),
        "{e}"
    );
    env.stop().await;
}

/// The engine cannot see a caller that went away: a caller's watches past the cap end its
/// oldest one, and another caller's are `busy`.
#[tokio::test(flavor = "multi_thread")]
async fn watch_caps_end_the_same_callers_oldest() {
    let env = Env::start("watch-caps").await;
    env.deploy(watched(1)).await.unwrap();
    let flow = format!("wy/{SITE}/dataflows/w");
    let mut open = Vec::new();
    for _ in 0..wyrm_flow::watch::MAX_PER_FLOW {
        let mut st = env.client.invoke(&flow, "watch", map(&[])).await.unwrap();
        st.next().await.unwrap().unwrap();
        open.push(st);
    }
    // a dropped stream still holds its place: the engine never hears of it
    drop(open.pop());
    let key = ed25519_dalek::SigningKey::from_bytes(&TEST_KEY_SEED);
    let other = WyrmClient::new(env.session.clone())
        .with_tokens(Arc::new(
            SigningTokens::new(key, SITE).subject("user:other"),
        ))
        .with_timeout(Duration::from_secs(3));
    tokio::time::sleep(Duration::from_millis(300)).await;
    let e = other
        .invoke(&flow, "watch", map(&[]))
        .await
        .unwrap()
        .next()
        .await
        .unwrap()
        .unwrap_err();
    assert_eq!(
        e.status,
        wyrm_core::status::StatusCode::Known(wyrm_core::Status::Busy),
        "{e}"
    );
    // the same caller again: its oldest watch ends, the new one runs
    let mut st = env.client.invoke(&flow, "watch", map(&[])).await.unwrap();
    st.next().await.unwrap().unwrap();
    let mut oldest = open.remove(0);
    let ended = tokio::time::timeout(Duration::from_secs(3), async {
        while let Some(r) = oldest.next().await {
            r.unwrap();
        }
    })
    .await;
    assert!(ended.is_ok(), "the oldest watch ended");
    env.stop().await;
}

/// An `invoke` node's output carries its target's answer: a watcher reads the targets too.
#[tokio::test(flavor = "multi_thread")]
async fn watch_needs_the_rights_on_the_command_targets() {
    use wyrm_core::ptok::Grant;
    use wyrm_core::Perm;
    let env = Env::start("watch-targets").await;
    let def = map(&[
        ("id", s("cmd")),
        ("version", Value::UInt(1)),
        (
            "nodes",
            map(&[
                (
                    "a",
                    map(&[("type", s("subscribe")), ("key", s("downstream/mock/p0"))]),
                ),
                (
                    "go",
                    map(&[
                        ("type", s("invoke")),
                        ("path", s("downstream/mock")),
                        ("action", s("reset")),
                        ("on", s("change")),
                    ]),
                ),
            ]),
        ),
        ("edges", arr(&[edge("a.out", "go.in")])),
        ("permissions", map(&[("maxperm", s("write"))])),
    ]);
    env.deploy(def).await.unwrap();
    let flow = format!("wy/{SITE}/dataflows/cmd");
    let key = ed25519_dalek::SigningKey::from_bytes(&TEST_KEY_SEED);
    let viewer = |grants: Vec<Grant>| {
        let tokens = SigningTokens::new(key.clone(), SITE)
            .subject("user:viewer")
            .max(Perm::Read)
            .grants(grants);
        WyrmClient::new(env.session.clone())
            .with_tokens(Arc::new(tokens))
            .with_timeout(Duration::from_secs(3))
    };
    let g = |k: &str| Grant {
        k: format!("wy/{SITE}/{k}"),
        p: Perm::Read,
    };
    // the source, not the target `downstream/mock`
    let sources_only = viewer(vec![g("dataflows/**"), g("downstream/mock/p0")]);
    for action in ["watch", "ports"] {
        let e = match sources_only.invoke(&flow, action, map(&[])).await {
            Ok(mut st) => st.next().await.unwrap().unwrap_err(),
            Err(e) => e,
        };
        assert_eq!(
            e.status,
            wyrm_core::status::StatusCode::Known(wyrm_core::Status::PermissionDenied),
            "{action}: {e}"
        );
    }
    let both = viewer(vec![g("dataflows/**"), g("downstream/mock/**")]);
    let snap = both
        .invoke_one(&flow, "ports", map(&[]))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(at(&snap, &["snapshot"]), Some(&Value::Bool(true)));
    env.stop().await;
}

/// Spec 06 0.2.18 (the demo's `ahu2_ctl`): variables send once at deploy; `ports` long after,
/// with no watch ever opened, still shows what they sent and what `concat` made of it.
#[tokio::test(flavor = "multi_thread")]
async fn ports_show_what_was_sent_before_any_watch() {
    let env = Env::start("from-start").await;
    let def = map(&[
        ("id", s("ahu")),
        ("version", Value::UInt(1)),
        (
            "nodes",
            map(&[
                ("s3", map(&[("type", s("string")), ("value", s("AHU-"))])),
                (
                    "n",
                    map(&[("type", s("number")), ("value", Value::UInt(2))]),
                ),
                ("c", map(&[("type", s("concat"))])),
            ]),
        ),
        (
            "edges",
            arr(&[edge("s3.out", "c.in.0"), edge("n.out", "c.in.1")]),
        ),
    ]);
    env.deploy(def).await.unwrap();
    tokio::time::sleep(Duration::from_millis(900)).await;
    let snap = env
        .client
        .invoke_one(&format!("wy/{SITE}/dataflows/ahu"), "ports", map(&[]))
        .await
        .unwrap()
        .unwrap();
    let pair = |v: Value| arr(&[v, Value::UInt(0)]);
    assert_eq!(
        at(&snap, &["nodes", "s3", "out", "out"]),
        Some(&pair(s("AHU-")))
    );
    assert_eq!(
        at(&snap, &["nodes", "c", "in", "in.0"]),
        Some(&pair(s("AHU-")))
    );
    assert_eq!(
        at(&snap, &["nodes", "c", "out", "out"]),
        Some(&pair(s("AHU-2")))
    );
    env.stop().await;
}

/// Spec 06 0.2.19 and 0.2.30: operand constants are the inputs' values from the start (`ports`
/// shows them); a pure block with no wired input calculates from them at start (1 + 2 = 3), but
/// what it sends is made of constants, so a deploy never fires the `set` it feeds. A variable
/// wired in is not: its start value writes, as ADR 0038 §6 says.
#[tokio::test(flavor = "multi_thread")]
async fn operand_constants_never_fire_a_command_at_deploy() {
    let env = Env::start("consts").await;
    let spy = Spy::on(&env.session).await;
    let def = |version: u64, bound: bool| {
        let mut nodes = vec![
            (
                "sum",
                map(&[
                    ("type", s("add")),
                    (
                        "values",
                        map(&[("in.0", Value::UInt(1)), ("in.1", Value::UInt(2))]),
                    ),
                ]),
            ),
            (
                "w",
                map(&[("type", s("set")), ("path", s("downstream/spy/x"))]),
            ),
        ];
        let mut edges = vec![edge("sum.out", "w.in")];
        if bound {
            nodes.push((
                "v",
                map(&[("type", s("number")), ("value", Value::UInt(5))]),
            ));
            edges.push(edge("v.out", "sum.in.1"));
        }
        let nodes: Vec<(&str, Value)> = nodes;
        map(&[
            ("id", s("consts")),
            ("version", Value::UInt(version)),
            ("nodes", map(&nodes)),
            ("edges", arr(&edges)),
            ("permissions", map(&[("maxperm", s("write"))])),
        ])
    };
    env.deploy(def(1, false)).await.unwrap();
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!(spy.commands(), 0, "a constant fired a command");
    let snap = env
        .client
        .invoke_one(&format!("wy/{SITE}/dataflows/consts"), "ports", map(&[]))
        .await
        .unwrap()
        .unwrap();
    let pair = |v: Value| arr(&[v, Value::UInt(0)]);
    assert_eq!(
        at(&snap, &["nodes", "sum", "in", "in.0"]),
        Some(&pair(Value::UInt(1)))
    );
    assert_eq!(
        at(&snap, &["nodes", "sum", "out", "out"]),
        Some(&pair(Value::UInt(3)))
    );
    assert_eq!(spy.commands(), 0, "a constant fired a command");
    // a binding wins: the variable's 5 replaces the constant 2 and calculates 1 + 5
    env.deploy(def(2, true)).await.unwrap();
    wait("the bound sum is written", || {
        (spy.commands() >= 1).then_some(())
    })
    .await;
    env.stop().await;
}

/// The owner's three screenshots (2026-11-11), as one flow of blocks with no wired input:
/// `add` 2 + 3, a two-line CSV into `table_row_cells`, and a constant `true` (`not false`) into
/// `rising_edge`, whose edge would run a `set` through `trigger`; `now` beside them. Spec 06
/// 0.2.30.
fn at_start(version: u64) -> Value {
    map(&[
        ("id", s("start")),
        ("version", Value::UInt(version)),
        (
            "nodes",
            map(&[
                (
                    "sum",
                    map(&[
                        ("type", s("add")),
                        (
                            "values",
                            map(&[("in.0", Value::UInt(2)), ("in.1", Value::UInt(3))]),
                        ),
                    ]),
                ),
                (
                    "w",
                    map(&[("type", s("set")), ("path", s("downstream/spy/x"))]),
                ),
                (
                    "csv",
                    map(&[
                        ("type", s("table_from_csv")),
                        ("values", map(&[("in", s("a,b\n1,2"))])),
                    ]),
                ),
                ("cells", map(&[("type", s("table_row_cells"))])),
                (
                    "yes",
                    map(&[
                        ("type", s("not")),
                        ("values", map(&[("in", Value::Bool(false))])),
                    ]),
                ),
                ("edge", map(&[("type", s("rising_edge"))])),
                (
                    "w2",
                    map(&[
                        ("type", s("set")),
                        ("path", s("downstream/spy/y")),
                        ("auto_run", Value::Bool(false)),
                        ("values", Value::Null),
                    ]),
                ),
                // a `now` saved before 0.2.30 with a constant on `in`: read, ignored
                (
                    "clock",
                    map(&[("type", s("now")), ("values", map(&[("in", s("today"))]))]),
                ),
            ]),
        ),
        (
            "edges",
            arr(&[
                edge("sum.out", "w.in"),
                edge("csv.out", "cells.in"),
                edge("yes.out", "edge.in"),
                edge("edge.on_edge", "w2.trigger"),
                edge("cells.out", "w2.in"),
            ]),
        ),
        ("permissions", map(&[("maxperm", s("write"))])),
    ])
}

/// [`at_start`] without the `values: null` that only checks the compiler's message.
fn at_start_def(version: u64) -> Value {
    let mut d = at_start(version);
    if let Value::Map(m) = &mut d {
        if let Some(Value::Map(nodes)) = m.get_mut("nodes") {
            if let Some(Value::Map(w2)) = nodes.get_mut("w2") {
                w2.remove("values");
            }
        }
    }
    d
}

async fn ports_of(env: &Env, flow: &str) -> Value {
    env.client
        .invoke_one(&format!("wy/{SITE}/dataflows/{flow}"), "ports", map(&[]))
        .await
        .unwrap()
        .unwrap()
}

/// What the screenshots' blocks show at deploy, after a hot swap and after a restart: their
/// values, and no command at all.
fn check_start_values(snap: &Value) {
    let pair = |v: Value| arr(&[v, Value::UInt(0)]);
    assert_eq!(
        at(snap, &["nodes", "sum", "out", "out"]),
        Some(&pair(Value::UInt(5))),
        "{snap:?}"
    );
    // `a,b` is the header, `1,2` row 0 (cells are text)
    assert_eq!(
        at(snap, &["nodes", "cells", "out", "out"]),
        Some(&arr(&[
            map(&[("a", s("1")), ("b", s("2"))]),
            Value::UInt(0)
        ]))
    );
    assert_eq!(
        at(snap, &["nodes", "cells", "out", "count"]),
        Some(&pair(Value::UInt(1)))
    );
    assert_eq!(
        at(snap, &["nodes", "yes", "out", "out"]),
        Some(&pair(Value::Bool(true)))
    );
    // a constant true is where the edge starts from, not an edge
    assert_eq!(at(snap, &["nodes", "edge", "out", "on_edge"]), None);
    // `now` gives the time at once, as a number of µs
    let t = at(snap, &["nodes", "clock", "out", "out"]).and_then(|p| match p {
        Value::Array(a) => a.first().and_then(Value::as_f64),
        _ => None,
    });
    assert!(t.is_some_and(|t| t > 1.7e15), "now: {t:?}");
}

/// Spec 06 0.2.30: pure blocks with no wired input calculate at deploy, at a hot swap and at a
/// restart, and none of that runs a command; a `rising_edge` fed a constant `true` fires
/// nothing.
#[tokio::test(flavor = "multi_thread")]
async fn pure_blocks_calculate_at_start_and_run_no_command() {
    let mut env = Env::start("at-start").await;
    let spy = Spy::on(&env.session).await;
    // `values` is for operands only: `set` takes none
    let e = env.deploy(at_start(1)).await.unwrap_err();
    assert!(e.to_string().contains("values"), "{e}");
    env.deploy(at_start_def(1)).await.unwrap();
    tokio::time::sleep(Duration::from_millis(700)).await;
    check_start_values(&ports_of(&env, "start").await);
    assert_eq!(spy.commands(), 0, "a deploy ran a command");
    // a hot swap: the same nodes under a new version
    env.deploy(at_start_def(2)).await.unwrap();
    tokio::time::sleep(Duration::from_millis(700)).await;
    check_start_values(&ports_of(&env, "start").await);
    assert_eq!(spy.commands(), 0, "a hot swap ran a command");
    // a restart of the engine starts the stored flow again
    env.restart_engine().await;
    let mut snap = Value::Null;
    for _ in 0..50 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if let Ok(Some(Ok(v))) = env
            .client
            .invoke_one(&format!("wy/{SITE}/dataflows/start"), "ports", map(&[]))
            .await
            .map(|r| r.map(Ok::<_, ()>))
        {
            if at(&v, &["nodes", "sum", "out", "out"]).is_some() {
                snap = v;
                break;
            }
        }
    }
    check_start_values(&snap);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(spy.commands(), 0, "a restart ran a command");
    env.stop().await;
}

/// Spec 06 0.2.30: the chain starts from its constants and writes nothing at deploy; the first
/// real sample through a wired input of the chain (a timer's second tick, through `changed`)
/// writes.
#[tokio::test(flavor = "multi_thread")]
async fn a_real_sample_through_a_constant_chain_writes() {
    let env = Env::start("chain").await;
    let spy = Spy::on(&env.session).await;
    let def = map(&[
        ("id", s("chain")),
        ("version", Value::UInt(1)),
        (
            "nodes",
            map(&[
                (
                    "sum",
                    map(&[
                        ("type", s("add")),
                        (
                            "values",
                            map(&[("in.0", Value::UInt(2)), ("in.1", Value::UInt(3))]),
                        ),
                    ]),
                ),
                (
                    "twice",
                    map(&[
                        ("type", s("multiply")),
                        ("values", map(&[("in.1", Value::UInt(2))])),
                    ]),
                ),
                (
                    "tick",
                    map(&[("type", s("timer")), ("period_ms", Value::UInt(1500))]),
                ),
                ("ch", map(&[("type", s("changed"))])),
                ("both", map(&[("type", s("make_array"))])),
                (
                    "w",
                    map(&[("type", s("set")), ("path", s("downstream/spy/x"))]),
                ),
            ]),
        ),
        (
            "edges",
            arr(&[
                edge("sum.out", "twice.in.0"),
                edge("twice.out", "both.in.0"),
                edge("tick.out", "ch.in"),
                edge("ch.on_change", "both.in.1"),
                edge("both.out", "w.in"),
            ]),
        ),
        ("permissions", map(&[("maxperm", s("write"))])),
    ]);
    env.deploy(def).await.unwrap();
    tokio::time::sleep(Duration::from_millis(600)).await;
    let snap = ports_of(&env, "chain").await;
    let pair = |v: Value| arr(&[v, Value::UInt(0)]);
    // downstream blocks calculate from the start-born sample too
    assert_eq!(
        at(&snap, &["nodes", "twice", "out", "out"]),
        Some(&pair(Value::UInt(10)))
    );
    assert_eq!(spy.commands(), 0, "the constants wrote at deploy");
    wait("the real sample writes", || {
        (spy.commands() >= 1).then_some(())
    })
    .await;
    env.stop().await;
}

/// Spec 06 0.2.30: a preview of a draft shows the start values of its pure blocks and reports
/// no command for them.
#[tokio::test(flavor = "multi_thread")]
async fn a_preview_shows_start_values() {
    let env = Env::start("at-start-preview").await;
    let mut st = env
        .client
        .invoke(
            &format!("wy/{SITE}/dataflows"),
            "preview",
            map(&[("def", at_start_def(1)), ("max_hz", Value::UInt(10))]),
        )
        .await
        .unwrap();
    let first = st.next().await.unwrap().unwrap().unwrap();
    let mut row = first.clone();
    let t0 = tokio::time::Instant::now();
    // the snapshot may come before every node task started: the rows after it complete it
    let mut merged = first;
    while at(&merged, &["nodes", "cells", "out", "count"]).is_none()
        && t0.elapsed() < Duration::from_secs(3)
    {
        row = st.next().await.unwrap().unwrap().unwrap();
        merge(&mut merged, &row);
    }
    check_start_values(&merged);
    let t1 = tokio::time::Instant::now();
    while t1.elapsed() < Duration::from_millis(800) {
        assert!(sinks_of(&row).is_empty(), "{:?}", sinks_of(&row));
        row = st.next().await.unwrap().unwrap().unwrap();
    }
    assert!(sinks_of(&row).is_empty(), "{:?}", sinks_of(&row));
    drop(st);
    env.stop().await;
}

/// `b` laid over `a`, map by map.
fn merge(a: &mut Value, b: &Value) {
    match (a, b) {
        (Value::Map(x), Value::Map(y)) => {
            for (k, v) in y {
                match x.get_mut(k) {
                    Some(old) => merge(old, v),
                    None => {
                        x.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (a, b) => *a = b.clone(),
    }
}

/// Spec 06 0.2.17: a parameter on its port changes the node's clock: a timer of one minute
/// whose `period_ms` a variable sets to 20 ticks many times a second.
#[tokio::test(flavor = "multi_thread")]
async fn a_bound_period_changes_the_clock() {
    let env = Env::start("bound-period").await;
    let def = map(&[
        ("id", s("clock")),
        ("version", Value::UInt(1)),
        (
            "nodes",
            map(&[
                (
                    "p",
                    map(&[("type", s("number")), ("value", Value::UInt(20))]),
                ),
                (
                    "t",
                    map(&[("type", s("timer")), ("period_ms", Value::UInt(60_000))]),
                ),
                ("n", map(&[("type", s("publish")), ("node", s("n"))])),
            ]),
        ),
        (
            "edges",
            arr(&[edge("p.out", "t.in.period_ms"), edge("t.out", "n.in")]),
        ),
    ]);
    env.deploy(def).await.unwrap();
    wait("ticks at 20 ms", || {
        env.last("clock/nodes/n")
            .filter(|s| s.v.as_f64().is_some_and(|n| n >= 10.0))
    })
    .await;
    env.stop().await;
}

// ---------- preview (ADR 0038 §5) ----------

/// A stand-in link at `downstream/spy` that counts every command query it gets (`~set`,
/// `~act/*`): the only queryable on its keys, so the count is exact.
struct Spy {
    count: Arc<std::sync::atomic::AtomicUsize>,
    _q: zenoh::query::Queryable<()>,
}

impl Spy {
    async fn on(session: &zenoh::Session) -> Self {
        let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let n = count.clone();
        let q = session
            .declare_queryable(format!("wy/{SITE}/downstream/spy/**"))
            .callback(move |q| {
                let k = q.key_expr().as_str();
                if k.contains("/~set") || k.contains("/~act/") {
                    n.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                }
            })
            .await
            .unwrap();
        Self { count, _q: q }
    }

    fn commands(&self) -> usize {
        self.count.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// The owner's case: two variables into `concat` into `set`; a source through `round` into
/// `invoke` and `publish`. Every command aims at the spy.
fn draft() -> Value {
    map(&[
        ("id", s("pv")),
        ("version", Value::UInt(1)),
        (
            "nodes",
            map(&[
                (
                    "a",
                    map(&[("type", s("number")), ("value", Value::UInt(2))]),
                ),
                ("b", map(&[("type", s("string")), ("value", s("x"))])),
                ("c", map(&[("type", s("concat"))])),
                (
                    "w",
                    map(&[
                        ("type", s("set")),
                        ("path", s("downstream/spy/x")),
                        ("on", s("any")),
                    ]),
                ),
                (
                    "src",
                    map(&[("type", s("subscribe")), ("key", s("downstream/mock/p0"))]),
                ),
                (
                    "r",
                    map(&[("type", s("round")), ("precision", Value::UInt(1))]),
                ),
                (
                    "go",
                    map(&[
                        ("type", s("invoke")),
                        ("path", s("downstream/spy")),
                        ("action", s("go")),
                        ("args", map(&[("v", s("$in"))])),
                    ]),
                ),
                ("show", map(&[("type", s("publish")), ("node", s("show"))])),
            ]),
        ),
        (
            "edges",
            arr(&[
                edge("a.out", "c.in.0"),
                edge("b.out", "c.in.1"),
                edge("c.out", "w.in"),
                edge("src.out", "r.in"),
                edge("r.out", "go.in"),
                edge("r.out", "show.in"),
            ]),
        ),
        ("permissions", map(&[("maxperm", s("write"))])),
    ])
}

fn node_name(m: &std::collections::BTreeMap<String, Value>) -> String {
    match m.get("node") {
        Some(Value::Str(n)) => n.clone(),
        _ => String::new(),
    }
}

fn sinks_of(row: &Value) -> Vec<std::collections::BTreeMap<String, Value>> {
    match at(row, &["sinks"]) {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|v| match v {
                Value::Map(m) => Some(m.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// A preview streams `watch`'s rows from the start (the variables' start values in the
/// snapshot), reports what its sinks would do, and sends no `~set` or `~act` query at all;
/// the same definition deployed does (the control).
#[tokio::test(flavor = "multi_thread")]
async fn preview_runs_a_draft_and_writes_nothing() {
    use std::collections::BTreeMap;
    let env = Env::start("preview").await;
    let spy = Spy::on(&env.session).await;
    let root = format!("wy/{SITE}/dataflows");
    let mut st = env
        .client
        .invoke(
            &root,
            "preview",
            map(&[("def", draft()), ("max_hz", Value::UInt(10))]),
        )
        .await
        .unwrap();
    let first = st.next().await.unwrap().unwrap().unwrap();
    assert_eq!(at(&first, &["snapshot"]), Some(&Value::Bool(true)));
    // recorded from the start: what the variables sent when they started
    assert_eq!(
        at(&first, &["nodes", "a", "out", "out"]),
        Some(&arr(&[Value::UInt(2), Value::UInt(0)]))
    );
    assert_eq!(
        at(&first, &["nodes", "b", "out", "out"]),
        Some(&arr(&[s("x"), Value::UInt(0)]))
    );
    assert_eq!(
        keys(at(&first, &["nodes"])),
        ["a", "b", "c", "go", "r", "show", "src", "w"]
    );
    // the sinks: what each would do, never done
    let mut seen: BTreeMap<String, BTreeMap<String, Value>> = sinks_of(&first)
        .into_iter()
        .map(|m| (node_name(&m), m))
        .collect();
    let t0 = tokio::time::Instant::now();
    while seen.len() < 3 && t0.elapsed() < Duration::from_secs(5) {
        let row = st.next().await.unwrap().unwrap().unwrap();
        for m in sinks_of(&row) {
            seen.insert(node_name(&m), m);
        }
    }
    let w = &seen["w"];
    assert_eq!(w["op"], s("set"));
    assert_eq!(w["key"], s("wy/test/downstream/spy/x/~set"));
    assert_eq!(w["value"], s("2x"));
    let go = &seen["go"];
    assert_eq!(go["op"], s("invoke"));
    assert_eq!(go["key"], s("wy/test/downstream/spy/~act/go"));
    assert!(matches!(&go["value"], Value::Map(m) if m["v"].as_f64().is_some()));
    let show = &seen["show"];
    assert_eq!(show["op"], s("publish"));
    assert_eq!(show["key"], s("wy/test/dataflows/pv/nodes/show"));
    // values flow on, nothing is written, nothing is in the tree
    let t1 = tokio::time::Instant::now();
    while t1.elapsed() < Duration::from_millis(1500) {
        st.next().await.unwrap().unwrap().unwrap();
    }
    assert_eq!(spy.commands(), 0, "a preview sent a command");
    assert!(env.last("pv/nodes/show").is_none());
    let names: Vec<String> = env
        .client
        .children(&root)
        .await
        .unwrap()
        .into_iter()
        .map(|c| c.name)
        .collect();
    assert!(!names.contains(&"pv".to_owned()), "{names:?}");
    // the control: the same definition deployed writes to the spy
    env.deploy(draft()).await.unwrap();
    wait("deployed commands", || (spy.commands() >= 2).then_some(())).await;
    drop(st);
    env.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn preview_checks_the_draft_and_the_rights() {
    use wyrm_core::ptok::Grant;
    use wyrm_core::status::StatusCode;
    use wyrm_core::{Perm, Status};
    let env = Env::start("preview-checks").await;
    let root = format!("wy/{SITE}/dataflows");
    let err = |c: WyrmClient, args: Value| {
        let root = root.clone();
        async move {
            match c.invoke(&root, "preview", args).await {
                Ok(mut st) => st.next().await.unwrap().unwrap_err(),
                Err(e) => e,
            }
        }
    };
    // the compiler's message
    let bad = map(&[
        ("id", s("pv")),
        ("nodes", map(&[("x", map(&[("type", s("nope"))]))])),
    ]);
    let e = err(env.client.clone(), map(&[("def", bad)])).await;
    assert_eq!(e.status, StatusCode::Known(Status::InvalidParameter), "{e}");
    assert!(e.message.contains("nodes.x"), "{e}");
    let e = err(
        env.client.clone(),
        map(&[("def", draft()), ("max_hz", Value::UInt(21))]),
    )
    .await;
    assert_eq!(e.status, StatusCode::Known(Status::InvalidParameter), "{e}");
    // a reader of the flows who may not read the targets
    let key = ed25519_dalek::SigningKey::from_bytes(&TEST_KEY_SEED);
    let viewer = |grants: Vec<&str>| {
        let tokens = SigningTokens::new(key.clone(), SITE)
            .subject("user:viewer")
            .max(Perm::Read)
            .grants(
                grants
                    .into_iter()
                    .map(|k| Grant {
                        k: format!("wy/{SITE}/{k}"),
                        p: Perm::Read,
                    })
                    .collect(),
            );
        WyrmClient::new(env.session.clone())
            .with_tokens(Arc::new(tokens))
            .with_timeout(Duration::from_secs(3))
    };
    let e = err(
        viewer(vec!["dataflows/**", "downstream/mock/**"]),
        map(&[("def", draft())]),
    )
    .await;
    assert_eq!(e.status, StatusCode::Known(Status::PermissionDenied), "{e}");
    // with read on the sources and the targets it runs: no `write` needed
    let reader = viewer(vec!["dataflows/**", "downstream/**"]);
    let mut st = reader
        .invoke(&root, "preview", map(&[("def", draft())]))
        .await
        .unwrap();
    let first = st.next().await.unwrap().unwrap().unwrap();
    assert_eq!(at(&first, &["snapshot"]), Some(&Value::Bool(true)));
    // `nodes` narrows the rows, sinks included
    let mut st = reader
        .invoke(
            &root,
            "preview",
            map(&[("def", draft()), ("nodes", arr(&[s("w")]))]),
        )
        .await
        .unwrap();
    let first = st.next().await.unwrap().unwrap().unwrap();
    assert_eq!(keys(at(&first, &["nodes"])), ["w"]);
    for m in sinks_of(&first) {
        assert_eq!(m["node"], s("w"));
    }
    env.stop().await;
}

/// Two previews per subject (a third ends that subject's oldest), sixteen per site (`busy`).
#[tokio::test(flavor = "multi_thread")]
async fn preview_caps() {
    use wyrm_core::status::StatusCode;
    use wyrm_core::Status;
    use wyrm_flow::preview::{PER_SITE, PER_SUBJECT};
    let env = Env::start("preview-caps").await;
    let root = format!("wy/{SITE}/dataflows");
    let key = ed25519_dalek::SigningKey::from_bytes(&TEST_KEY_SEED);
    let as_user = |n: usize| {
        WyrmClient::new(env.session.clone())
            .with_tokens(Arc::new(
                SigningTokens::new(key.clone(), SITE).subject(format!("user:u{n}")),
            ))
            .with_timeout(Duration::from_secs(3))
    };
    // blocks only: no sources, no targets
    let small = map(&[
        ("id", s("small")),
        (
            "nodes",
            map(&[
                (
                    "a",
                    map(&[("type", s("number")), ("value", Value::UInt(1))]),
                ),
                ("n", map(&[("type", s("not"))])),
            ]),
        ),
        ("edges", arr(&[edge("a.out", "n.in")])),
    ]);
    let open = |c: WyrmClient| {
        let (root, small) = (root.clone(), small.clone());
        async move {
            let mut st = c
                .invoke(&root, "preview", map(&[("def", small)]))
                .await
                .unwrap();
            let first = st.next().await.unwrap();
            (st, first)
        }
    };
    let u0 = as_user(0);
    let (mut oldest, first) = open(u0.clone()).await;
    first.unwrap();
    let mut held = Vec::new();
    for _ in 1..PER_SUBJECT {
        let (st, first) = open(u0.clone()).await;
        first.unwrap();
        held.push(st);
    }
    // the same subject once more: its oldest ends
    let (st, first) = open(u0.clone()).await;
    first.unwrap();
    held.push(st);
    let ended = tokio::time::timeout(Duration::from_secs(3), async {
        while let Some(r) = oldest.next().await {
            r.unwrap();
        }
    })
    .await;
    assert!(ended.is_ok(), "the subject's oldest preview ended");
    // the site: other subjects up to the cap, then busy
    let mut n = 1;
    while held.len() < PER_SITE {
        let (st, first) = open(as_user(n)).await;
        first.unwrap();
        held.push(st);
        if held.len() % PER_SUBJECT == 0 {
            n += 1;
        }
    }
    let (_st, first) = open(as_user(99)).await;
    let e = first.unwrap_err();
    assert_eq!(e.status, StatusCode::Known(Status::Busy), "{e}");
    env.stop().await;
}

/// ADR 0076 through the engine: a `run` block starts a run, an action block reports into its
/// step by its `step` field, a `step_report` and a `step`'s `changed` report into other steps,
/// and `dataflows/<id>/progress/main` follows; `run.done` fires when the run ends.
#[tokio::test(flavor = "multi_thread")]
async fn progress_steps_follow_the_flows_blocks() {
    let env = Env::start("progress").await;
    let count = |n: u64| {
        map(&[
            ("type", s("invoke")),
            ("path", s("downstream/mock")),
            ("action", s("count")),
            ("args", map(&[("n", Value::UInt(n))])),
        ])
    };
    let mut call = count(2);
    if let Value::Map(m) = &mut call {
        m.insert("step".into(), s("fetch"));
    }
    let step = |id: &str| map(&[("type", s("step")), ("id", s(id))]);
    let def = map(&[
        ("id", s("prog")),
        ("version", Value::UInt(1)),
        (
            "nodes",
            map(&[
                ("kick", count(0)),
                ("go", map(&[("type", s("run"))])),
                ("fetch", step("fetch")),
                ("check", step("check")),
                ("skip", step("skip")),
                ("call", call),
                (
                    "rep",
                    map(&[("type", s("step_report")), ("step", s("check"))]),
                ),
                (
                    "ended",
                    map(&[("type", s("publish")), ("node", s("ended"))]),
                ),
            ]),
        ),
        (
            "edges",
            arr(&[
                edge("kick.ok", "go.start"),
                // the run's work is wired from the echo of `start`
                edge("go.start", "call.trigger"),
                edge("call.ok", "rep.done"),
                edge("fetch.changed", "skip.cancelled"),
                edge("go.done", "ended.in"),
            ]),
        ),
        ("permissions", map(&[("maxperm", s("write"))])),
    ]);
    env.deploy(def).await.unwrap();
    let field = |v: &Value, path: &[&str]| {
        path.iter().try_fold(v.clone(), |v, k| match v {
            Value::Map(m) => m.get(*k).cloned(),
            _ => None,
        })
    };
    let progress = |env: &Env| env.last("prog/progress/main").map(|s| s.v);
    let idle = wait("the idle progress", || progress(&env)).await;
    assert_eq!(field(&idle, &["state"]), Some(s("idle")));
    assert_eq!(
        field(&idle, &["steps", "skip", "state"]),
        Some(s("pending"))
    );
    let flow = format!("wy/{SITE}/dataflows/prog");
    for run in 1..=2u64 {
        env.client
            .invoke_one(&flow, "trigger", map(&[("node", s("kick"))]))
            .await
            .unwrap();
        let done = wait("the run done", || {
            progress(&env).filter(|v| {
                field(v, &["run"]) == Some(Value::UInt(run))
                    && field(v, &["state"]) == Some(s("done"))
            })
        })
        .await;
        assert_eq!(field(&done, &["steps", "fetch", "state"]), Some(s("done")));
        assert_eq!(field(&done, &["steps", "check", "state"]), Some(s("done")));
        assert_eq!(
            field(&done, &["steps", "skip", "state"]),
            Some(s("cancelled"))
        );
        let ended = wait("run.done", || {
            env.last("prog/nodes/ended")
                .filter(|e| field(&e.v, &["run"]) == Some(Value::UInt(run)))
        })
        .await;
        assert_eq!(field(&ended.v, &["event"]), Some(s("done")));
    }
    env.stop().await;
}

/// The rows of one table: `(id, n)`.
fn rows_of(rows: &[(&str, u64)]) -> Value {
    Value::Array(
        rows.iter()
            .map(|(id, n)| map(&[("id", s(id)), ("n", Value::UInt(*n))]))
            .collect(),
    )
}

/// The table of `out` as `[(index, id, twice, at)]`.
fn out_rows(o: &Value) -> Vec<(u64, Value, Value, Value)> {
    let f = |x: &Value, k: &str| at(x, &[k]).cloned().unwrap_or(Value::Null);
    match at(o, &["rows"]) {
        Some(Value::Array(a)) => a
            .iter()
            .map(|x| {
                (
                    f(x, "index").as_f64().map_or(u64::MAX, |i| i as u64),
                    f(x, "id"),
                    f(x, "twice"),
                    f(x, "at"),
                )
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The block of the repeat tests (ADR 0076 §1): `n` bound by a column runs the action block
/// (its step `work`); a `map` block gives the row: `twice` = its column `n` × 2, `at` = its row
/// number.
fn repeat_job() -> Value {
    map(&[
        (
            "nodes",
            map(&[
                ("work", map(&[("type", s("step")), ("id", s("work"))])),
                (
                    "call",
                    map(&[
                        ("type", s("invoke")),
                        ("path", s("downstream/mock")),
                        ("action", s("count")),
                        ("args", map(&[("n", Value::UInt(1))])),
                        ("step", s("work")),
                    ]),
                ),
                (
                    "row",
                    map(&[("type", s("map")), ("columns", arr(&[s("n")]))]),
                ),
                (
                    "twice",
                    map(&[
                        ("type", s("expression")),
                        ("inputs", arr(&[s("a")])),
                        ("expr", s("a.v * 2")),
                    ]),
                ),
            ]),
        ),
        ("edges", arr(&[edge("row.column.n", "twice.in.a")])),
        (
            "inputs",
            arr(&[map(&[("name", s("n")), ("to", s("call.in"))])]),
        ),
        (
            "outputs",
            arr(&[
                map(&[("name", s("twice")), ("from", s("twice.out"))]),
                map(&[("name", s("at")), ("from", s("row.index"))]),
            ]),
        ),
    ])
}

/// ADR 0076 §1 through the engine (owner 2026-12-20): `repeat` is a loop over the rows of the
/// table on `in`, one instance per row number. A `const` table goes in twice (at once and
/// through a `delay`): every row runs both times (a second run of the progress, which only
/// reports from the rows), equal rows too (`tests/stats.rs` counts the commands); the
/// instance gets its row through `columns` and through the `map` block. Steps are
/// `r/<row>/work`, the label (column `id`) is in the progress map and in `out`. The nodes of
/// an instance show in `ports` as `r/<row>/<inner>`; a `map` block outside a repeat sends
/// `null`.
#[tokio::test(flavor = "multi_thread")]
async fn repeat_runs_one_copy_per_row() {
    let env = Env::start("repeat").await;
    let def = map(&[
        ("id", s("rep")),
        ("version", Value::UInt(1)),
        ("blocks", map(&[("job", repeat_job())])),
        (
            "nodes",
            map(&[
                (
                    "rows",
                    map(&[
                        ("type", s("const")),
                        ("value", rows_of(&[("a", 1), ("b", 2), ("a", 1)])),
                    ]),
                ),
                (
                    "again",
                    map(&[("type", s("delay")), ("ms", Value::UInt(400))]),
                ),
                (
                    "r",
                    map(&[
                        ("type", s("repeat")),
                        ("block", s("job")),
                        ("key", s("id")),
                        ("columns", map(&[("n", s("n"))])),
                    ]),
                ),
                (
                    "alone",
                    map(&[("type", s("map")), ("columns", arr(&[s("n")]))]),
                ),
                ("o", map(&[("type", s("publish")), ("node", s("o"))])),
                ("c", map(&[("type", s("publish")), ("node", s("c"))])),
            ]),
        ),
        (
            "edges",
            arr(&[
                edge("rows.out", "r.in"),
                edge("rows.out", "again.in"),
                edge("again.out", "r.in"),
                edge("r.out", "o.in"),
                edge("r.count", "c.in"),
            ]),
        ),
        ("permissions", map(&[("maxperm", s("write"))])),
    ]);
    // the proofs name the block's one target, whatever the rows will be
    assert_eq!(
        wyrm_flow::command_targets(&def, SITE).unwrap(),
        [format!("wy/{SITE}/downstream/mock/~act/count")]
    );
    env.deploy(def).await.unwrap();
    // two tables: every row ran twice (the same table: no row changed), so a second run
    let progress = wait("the second run done", || {
        env.last("rep/progress/main")
            .map(|s| s.v)
            .filter(|v| at(v, &["run"]) == Some(&Value::UInt(2)))
            .filter(|v| at(v, &["state"]) == Some(&s("done")))
    })
    .await;
    let out = wait("out with every row", || {
        env.last("rep/nodes/o")
            .filter(|o| out_rows(&o.v).iter().filter(|r| r.3 != Value::Null).count() == 3)
    })
    .await;
    let rows = out_rows(&out.v);
    let index: Vec<u64> = rows.iter().map(|r| r.0).collect();
    assert_eq!(index, [0, 1, 2]);
    let ids: Vec<Value> = rows.iter().map(|r| r.1.clone()).collect();
    assert_eq!(ids, [s("a"), s("b"), s("a")], "the label column");
    let twice: Vec<Option<f64>> = rows.iter().map(|r| r.2.as_f64()).collect();
    assert_eq!(
        twice,
        [Some(2.0), Some(4.0), Some(2.0)],
        "the map block's column"
    );
    let at_row: Vec<Option<f64>> = rows.iter().map(|r| r.3.as_f64()).collect();
    assert_eq!(
        at_row,
        [Some(0.0), Some(1.0), Some(2.0)],
        "the map block's index"
    );
    assert_eq!(env.last("rep/nodes/c").map(|c| num(&c)), Some(3.0));
    for row in 0..3 {
        assert_eq!(
            at(&progress, &["steps", &format!("r/{row}/work"), "state"]),
            Some(&s("done")),
            "{progress:?}"
        );
    }
    let Some(Value::Array(steps)) = at(&progress, &["repeated", "r/work", "rows"]) else {
        panic!("{progress:?}")
    };
    assert_eq!(at(&steps[1], &["step"]), Some(&s("r/1/work")));
    assert_eq!(at(&steps[1], &["label"]), Some(&s("b")));
    // `ports` of the instance at row 1: its nodes under `r/1/<inner>`, its row on the map
    let fl = format!("wy/{SITE}/dataflows/rep");
    let row = env
        .client
        .invoke_one(&fl, "ports", map(&[("nodes", arr(&[s("r/1")]))]))
        .await
        .unwrap()
        .unwrap();
    let Some(Value::Map(nodes)) = at(&row, &["nodes"]) else {
        panic!("{row:?}")
    };
    assert_eq!(
        nodes.keys().collect::<Vec<_>>(),
        ["r/1/call", "r/1/row", "r/1/twice", "r/1/work"]
    );
    assert_eq!(
        at(&row, &["nodes", "r/1/row", "out", "column.n"]),
        Some(&arr(&[Value::UInt(2), Value::UInt(0)]))
    );
    // the map block's other outputs: the row number, the label and the row itself
    assert_eq!(
        at(&row, &["nodes", "r/1/row", "out", "index"]),
        Some(&arr(&[Value::UInt(1), Value::UInt(0)]))
    );
    assert_eq!(
        at(&row, &["nodes", "r/1/row", "out", "label"]),
        Some(&arr(&[s("b"), Value::UInt(0)]))
    );
    assert_eq!(
        at(&row, &["nodes", "r/1/row", "out", "row"]),
        Some(&arr(&[
            map(&[("id", s("b")), ("n", Value::UInt(2))]),
            Value::UInt(0)
        ])),
        "the cells of row 1"
    );
    assert_eq!(
        at(&row, &["nodes", "r/1/call", "params", "action"]),
        Some(&s("count")),
        "the model's parameters"
    );
    // a map block outside a repeat sends null on every output
    let alone = env
        .client
        .invoke_one(&fl, "ports", map(&[("nodes", arr(&[s("alone")]))]))
        .await
        .unwrap()
        .unwrap();
    for o in ["row", "index", "label", "column.n"] {
        assert_eq!(
            at(&alone, &["nodes", "alone", "out", o]),
            Some(&arr(&[Value::Null, Value::UInt(0)])),
            "{o}: {alone:?}"
        );
    }
    env.stop().await;
}

/// A shorter table stops the instances past its end (ADR 0076 §1): their steps leave the map
/// and their nodes leave `ports`.
#[tokio::test(flavor = "multi_thread")]
async fn fewer_rows_stop_the_tail() {
    let env = Env::start("repeat-tail").await;
    let source = |version: u64, rows: &[(&str, u64)]| {
        map(&[
            ("id", s("src")),
            ("version", Value::UInt(version)),
            (
                "nodes",
                map(&[
                    ("t", map(&[("type", s("const")), ("value", rows_of(rows))])),
                    ("rows", map(&[("type", s("publish")), ("node", s("rows"))])),
                ]),
            ),
            ("edges", arr(&[edge("t.out", "rows.in")])),
        ])
    };
    let def = map(&[
        ("id", s("rep")),
        ("version", Value::UInt(1)),
        ("blocks", map(&[("job", repeat_job())])),
        (
            "nodes",
            map(&[
                (
                    "rows",
                    map(&[
                        ("type", s("subscribe")),
                        ("key", s("dataflows/src/nodes/rows")),
                    ]),
                ),
                (
                    "r",
                    map(&[
                        ("type", s("repeat")),
                        ("block", s("job")),
                        ("columns", map(&[("n", s("n"))])),
                    ]),
                ),
                ("c", map(&[("type", s("publish")), ("node", s("c"))])),
            ]),
        ),
        (
            "edges",
            arr(&[edge("rows.out", "r.in"), edge("r.count", "c.in")]),
        ),
        ("permissions", map(&[("maxperm", s("write"))])),
    ]);
    env.deploy(def).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    env.deploy(source(1, &[("a", 1), ("b", 2), ("c", 3)]))
        .await
        .unwrap();
    wait("three instances", || {
        env.last("rep/nodes/c").filter(|c| num(c) == 3.0)
    })
    .await;
    let progress = |env: &Env| env.last("rep/progress/main").map(|s| s.v);
    wait("three steps", || {
        progress(&env).filter(|v| at(v, &["steps", "r/2/work"]).is_some())
    })
    .await;
    env.deploy(source(2, &[("a", 1), ("b", 5)])).await.unwrap();
    let after = wait("row 2's step gone", || {
        progress(&env).filter(|v| at(v, &["steps", "r/2/work"]).is_none())
    })
    .await;
    assert_eq!(
        at(&after, &["repeated", "r/work", "instances"]),
        Some(&Value::UInt(2))
    );
    assert!(at(&after, &["steps", "r/1/work"]).is_some());
    wait("count 2", || {
        env.last("rep/nodes/c").filter(|c| num(c) == 2.0)
    })
    .await;
    // the instance's nodes are gone from `ports`
    let row = env
        .client
        .invoke_one(
            &format!("wy/{SITE}/dataflows/rep"),
            "ports",
            map(&[("nodes", arr(&[s("r/2"), s("r/1/call")]))]),
        )
        .await
        .unwrap()
        .unwrap();
    let Some(Value::Map(nodes)) = at(&row, &["nodes"]) else {
        panic!("{row:?}")
    };
    assert_eq!(nodes.keys().collect::<Vec<_>>(), ["r/1/call"]);
    env.stop().await;
}

// ---------- ADR 0077: table editors, trigger ports ----------

fn publish(node: &str) -> Value {
    map(&[("type", s("publish")), ("node", s(node))])
}

fn table_of(rows: &[(&str, i64)]) -> Value {
    map(&[
        ("columns", arr(&[s("name"), s("kw")])),
        (
            "rows",
            Value::Array(
                rows.iter()
                    .map(|(n, kw)| map(&[("name", s(n)), ("kw", Value::Int(*kw))]))
                    .collect(),
            ),
        ),
    ])
}

/// `(name, kw)` of each row of a table value.
fn name_kw(v: &Value) -> Vec<(String, f64)> {
    let Value::Map(m) = v else {
        return Vec::new();
    };
    let Some(Value::Array(rows)) = m.get("rows") else {
        return Vec::new();
    };
    rows.iter()
        .filter_map(|r| match r {
            Value::Map(r) => Some((
                match r.get("name") {
                    Some(Value::Str(n)) => n.clone(),
                    _ => String::new(),
                },
                r.get("kw").and_then(Value::as_f64).unwrap_or(f64::NAN),
            )),
            _ => None,
        })
        .collect()
}

fn cond(column: &str, op: &str, value: Value) -> Value {
    map(&[("column", s(column)), ("op", s(op)), ("value", value)])
}

/// A table variable `t` with the three editors, each with a publish of what it sends.
fn edited(version: u64, start: &[(&str, i64)], more_edges: &[Value]) -> Value {
    let mut edges = vec![
        edge("t.out", "table.in"),
        edge("add.ok", "added.in"),
        edge("add.error", "refused.in"),
        edge("edit.ok", "set.in"),
        edge("rm.ok", "removed.in"),
        // a cell and a threshold from ports: passive inputs, no loop
        edge("new_kw.out", "edit.cell.kw"),
        edge("limit.out", "rm.value.0"),
        // the table itself may feed a passive input of its editor
        edge("t.out", "len.in"),
        edge("len.out", "edit.cell.rows"),
    ];
    edges.extend(more_edges.iter().cloned());
    map(&[
        ("id", s("tbl")),
        ("version", Value::UInt(version)),
        (
            "nodes",
            map(&[
                (
                    "t",
                    map(&[("type", s("table")), ("value", table_of(start))]),
                ),
                (
                    "add",
                    map(&[
                        ("type", s("table_add_row")),
                        ("table", s("t")),
                        ("row", map(&[("name", s("fan")), ("kw", Value::Int(7))])),
                    ]),
                ),
                (
                    "edit",
                    map(&[
                        ("type", s("table_edit_rows")),
                        ("table", s("t")),
                        (
                            "cells",
                            map(&[("kw", Value::Int(0)), ("rows", Value::Null)]),
                        ),
                        ("conditions", arr(&[cond("name", "equals", s("fan"))])),
                    ]),
                ),
                (
                    "rm",
                    map(&[
                        ("type", s("table_remove_rows")),
                        ("table", s("t")),
                        ("conditions", arr(&[cond("kw", "lt", Value::Int(0))])),
                    ]),
                ),
                (
                    "new_kw",
                    map(&[("type", s("number")), ("value", Value::Int(9))]),
                ),
                (
                    "limit",
                    map(&[("type", s("number")), ("value", Value::Int(5))]),
                ),
                ("len", map(&[("type", s("length"))])),
                ("table", publish("table")),
                ("added", publish("added")),
                ("refused", publish("refused")),
                ("set", publish("set")),
                ("removed", publish("removed")),
            ]),
        ),
        ("edges", Value::Array(edges)),
    ])
}

/// ADR 0077 §1: the table editors change a table variable on a trigger; the variable keeps
/// the edited table over a restart, a stop and a deploy that leaves its `value` alone.
#[tokio::test(flavor = "multi_thread")]
async fn table_editors_change_a_table_variable() {
    let mut env = Env::start("editors").await;
    let start = [("pump", 3)];
    env.deploy(edited(1, &start, &[])).await.unwrap();
    let flow = format!("wy/{SITE}/dataflows/tbl");
    let table = |env: &Env| env.last("tbl/nodes/table").map(|s| name_kw(&s.v));
    let rows = |want: &[(&str, f64)]| -> Vec<(String, f64)> {
        want.iter().map(|(n, kw)| ((*n).to_owned(), *kw)).collect()
    };
    let client = env.client.clone();
    let trigger = |node: &'static str| {
        let (client, flow) = (client.clone(), flow.clone());
        async move {
            client
                .invoke_one(&flow, "trigger", map(&[("node", s(node))]))
                .await
                .unwrap();
        }
    };
    wait("the table at start", || {
        table(&env).filter(|t| *t == rows(&[("pump", 3.0)]))
    })
    .await;
    // nothing ran at the deploy: no editor acts on a start sample
    assert!(env.last("tbl/nodes/added").is_none());
    // table_add_row: one more row, and the `ok` event says so
    trigger("add").await;
    wait("a row added", || {
        table(&env).filter(|t| *t == rows(&[("pump", 3.0), ("fan", 7.0)]))
    })
    .await;
    let ok = wait("add.ok", || env.last("tbl/nodes/added")).await;
    let Value::Map(ok) = ok.v else {
        panic!("an event")
    };
    assert_eq!(ok.get("event"), Some(&s("ok")));
    assert_eq!(ok.get("rows"), Some(&Value::UInt(1)));
    // table_edit_rows: the cell from its port (9), in the rows the condition picks
    trigger("edit").await;
    wait("a cell set", || {
        table(&env).filter(|t| *t == rows(&[("pump", 3.0), ("fan", 9.0)]))
    })
    .await;
    // table_remove_rows: the threshold from its port (kw < 5)
    trigger("rm").await;
    wait("a row removed", || {
        table(&env).filter(|t| *t == rows(&[("fan", 9.0)]))
    })
    .await;
    // the edited table survives a restart of the engine, …
    env.restart_engine().await;
    wait("the table after a restart", || {
        table(&env).filter(|t| *t == rows(&[("fan", 9.0)]))
    })
    .await;
    // … a stop and a start, …
    for action in ["stop", "start"] {
        env.client
            .invoke_one(&flow, action, map(&[]))
            .await
            .unwrap();
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    trigger("add").await;
    wait("the table after stop and start", || {
        table(&env).filter(|t| *t == rows(&[("fan", 9.0), ("fan", 7.0)]))
    })
    .await;
    // … and a deploy that leaves `value` as it was
    env.deploy(edited(2, &start, &[])).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    trigger("rm").await;
    wait("the table after a deploy", || {
        table(&env).filter(|t| *t == rows(&[("fan", 9.0), ("fan", 7.0)]))
    })
    .await;
    // a deploy with another `value` starts from it
    env.deploy(edited(3, &[("boiler", 40)], &[])).await.unwrap();
    wait("the new value", || {
        table(&env).filter(|t| *t == rows(&[("boiler", 40.0)]))
    })
    .await;
    // a variable whose `in` is wired is live: its editors are refused with an `error` event
    let live = map(&[("type", s("table")), ("value", table_of(&[("live", 1)]))]);
    let mut def = edited(4, &[("boiler", 40)], &[edge("src.out", "t.in")]);
    if let Value::Map(d) = &mut def {
        if let Some(Value::Map(nodes)) = d.get_mut("nodes") {
            nodes.insert("src".into(), live);
        }
    }
    env.deploy(def).await.unwrap();
    wait("the live table", || {
        table(&env).filter(|t| *t == rows(&[("live", 1.0)]))
    })
    .await;
    trigger("add").await;
    let refused = wait("add.error", || env.last("tbl/nodes/refused")).await;
    let Value::Map(refused) = refused.v else {
        panic!("an event")
    };
    assert_eq!(refused.get("event"), Some(&s("error")));
    assert!(
        matches!(refused.get("message"), Some(Value::Str(m)) if m.contains("its input in")),
        "{refused:?}"
    );
    assert_eq!(table(&env), Some(rows(&[("live", 1.0)])));
    // the compiler: a reference that names no table variable, and a loop into `trigger`
    let with = |node: &str, field: &str, v: Value, edges: &[Value]| {
        let mut def = edited(5, &start, edges);
        if let Value::Map(d) = &mut def {
            if let Some(Value::Map(nodes)) = d.get_mut("nodes") {
                if let Some(Value::Map(n)) = nodes.get_mut(node) {
                    n.insert(field.to_owned(), v);
                }
            }
        }
        def
    };
    let err = env
        .deploy(with("add", "table", s("nope"), &[]))
        .await
        .unwrap_err();
    assert!(
        err.message.contains("nodes.add.table: no node nope"),
        "{err}"
    );
    let err = env
        .deploy(with("add", "table", s("limit"), &[]))
        .await
        .unwrap_err();
    assert!(
        err.message
            .contains("limit is a number, not a table variable"),
        "{err}"
    );
    let err = env
        .deploy(edited(5, &start, &[edge("t.out", "add.trigger")]))
        .await
        .unwrap_err();
    assert!(err.message.contains("cycle"), "{err}");
    env.stop().await;
}

/// ADR 0077 §2: `trigger {node, port}` fires one trigger port; a port that is none is refused.
#[tokio::test(flavor = "multi_thread")]
async fn trigger_fires_one_port() {
    let env = Env::start("ports").await;
    let def = map(&[
        ("id", s("trig")),
        ("version", Value::UInt(1)),
        (
            "nodes",
            map(&[
                (
                    "tick",
                    map(&[("type", s("timer")), ("period_ms", Value::UInt(20))]),
                ),
                ("n", map(&[("type", s("counter"))])),
                ("count", publish("count")),
            ]),
        ),
        (
            "edges",
            arr(&[edge("tick.out", "n.in"), edge("n.out", "count.in")]),
        ),
    ]);
    env.deploy(def).await.unwrap();
    let flow = format!("wy/{SITE}/dataflows/trig");
    let count = |env: &Env| env.last("trig/nodes/count").map(|s| num(&s));
    wait("the counter counts", || count(&env).filter(|n| *n >= 20.0)).await;
    env.client
        .invoke_one(
            &flow,
            "trigger",
            map(&[("node", s("n")), ("port", s("reset"))]),
        )
        .await
        .unwrap();
    wait("the counter reset", || count(&env).filter(|n| *n < 10.0)).await;
    // `in` is no trigger port, and a counter is no block that runs
    for args in [
        map(&[("node", s("n")), ("port", s("in"))]),
        map(&[("node", s("n"))]),
    ] {
        let err = env
            .client
            .invoke_one(&flow, "trigger", args)
            .await
            .unwrap_err();
        assert!(
            err.message.contains("trigger port")
                || err.message.contains("not a block that trigger runs"),
            "{err}"
        );
    }
    env.stop().await;
}

// ---------- ADR 0077 amendment 2026-12-21: the stored table of a busy variable ----------

/// A table of `n` rows `{name, kw}`.
fn big_table(n: usize) -> Value {
    map(&[
        ("columns", arr(&[s("name"), s("kw")])),
        (
            "rows",
            Value::Array(
                (0..n)
                    .map(|i| map(&[("name", s("pump")), ("kw", Value::Int(i as i64))]))
                    .collect(),
            ),
        ),
    ])
}

fn rows_in(v: &Value) -> Option<usize> {
    let Value::Map(m) = v else { return None };
    match m.get("rows") {
        Some(Value::Array(rows)) => Some(rows.len()),
        _ => None,
    }
}

/// A table variable of `rows` rows with an editor that adds a row and one whose every
/// operation runs a script on every row (slow on purpose: the variable is busy for long).
fn busy(version: u64, rows: usize) -> Value {
    busy_with(version, rows, None)
}

/// [`busy`], with a clock that fires the slow editor every `tick_ms`.
fn busy_with(version: u64, rows: usize, tick_ms: Option<u64>) -> Value {
    let mut edges = vec![edge("t.out", "table.in")];
    if tick_ms.is_some() {
        for e in ["touch", "touch2", "touch3", "touch4"] {
            edges.push(edge("tick.out", &format!("{e}.trigger")));
        }
    }
    let touch = map(&[
        ("type", s("table_edit_rows")),
        ("table", s("t")),
        ("cells", map(&[("seen", Value::Bool(true))])),
        ("expr", s("row.kw >= 0 && row.name != \"\"")),
    ]);
    map(&[
        ("id", s("busy")),
        ("version", Value::UInt(version)),
        (
            "nodes",
            map(&[
                (
                    "t",
                    map(&[("type", s("table")), ("value", big_table(rows))]),
                ),
                (
                    "add",
                    map(&[
                        ("type", s("table_add_row")),
                        ("table", s("t")),
                        ("row", map(&[("name", s("fan")), ("kw", Value::Int(7))])),
                    ]),
                ),
                ("touch", touch.clone()),
                ("touch2", touch.clone()),
                ("touch3", touch.clone()),
                ("touch4", touch),
                (
                    "tick",
                    map(&[
                        ("type", s("timer")),
                        ("period_ms", Value::UInt(tick_ms.unwrap_or(60_000))),
                    ]),
                ),
                ("table", publish("table")),
            ]),
        ),
        ("edges", Value::Array(edges)),
        ("policy", map(&[("state_flush_s", Value::UInt(1))])),
    ])
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).unwrap();
        }
    }
}

/// The rows of the table that a new engine on a copy of `dir` starts flow `busy` with: what
/// a broker would have after a crash at the moment of the copy.
async fn rows_after_a_crash(dir: &std::path::Path, name: &str) -> usize {
    let copy = temp(name);
    copy_dir(dir, &copy);
    let session = zenoh::open(isolated_config()).await.unwrap();
    let engine = engine_on(&session, &copy).await;
    let rows = wait("the table of the copy", || {
        engine
            .ctx()
            .last("busy/nodes/table")
            .and_then(|s| rows_in(&s.v))
    })
    .await;
    engine.stop().await;
    let _ = std::fs::remove_dir_all(&copy);
    rows
}

/// A flush never erases the stored table of a variable that is busy (ADR 0077 amendment
/// 2026-12-21): a run starts with the restored states in hand, so a snapshot taken before
/// a node reported still holds what the store held. Before, the first flush of a run wrote
/// only the nodes that had answered within 50 ms and so dropped the others' records: a
/// crash before the next flush lost the whole table.
#[tokio::test(flavor = "multi_thread")]
async fn a_flush_keeps_the_table_of_a_busy_variable() {
    const ROWS: usize = 9000;
    let mut env = Env::start("busy").await;
    env.deploy(busy(1, ROWS)).await.unwrap();
    let flow = format!("wy/{SITE}/dataflows/busy");
    let rows = |env: &Env| env.last("busy/nodes/table").and_then(|s| rows_in(&s.v));
    wait("the table at start", || rows(&env).filter(|n| *n == ROWS)).await;
    let client = env.client.clone();
    let trigger = |node: &'static str| {
        let (client, flow) = (client.clone(), flow.clone());
        async move {
            client
                .invoke_one(&flow, "trigger", map(&[("node", s(node))]))
                .await
                .unwrap();
        }
    };
    trigger("add").await;
    wait("a row added", || rows(&env).filter(|n| *n == ROWS + 1)).await;
    // a clean restart: the store holds the edited table
    env.restart_engine().await;
    let started = tokio::time::Instant::now();
    wait("the table after a restart", || {
        rows(&env).filter(|n| *n == ROWS + 1)
    })
    .await;
    // the variable is busy over the run's first flush (1 s after its start)
    for _ in 0..60 {
        trigger("touch").await;
    }
    tokio::time::sleep_until(started + Duration::from_millis(1500)).await;
    assert_eq!(
        rows_after_a_crash(&env.dir, "busy-copy").await,
        ROWS + 1,
        "the first flush of the run dropped the stored table"
    );
    env.stop().await;
}

/// A stop while a variable works through a batch of operations: the table the store held
/// stays, and the stop does not wait for the batch (ADR 0077 amendment 2026-12-21).
#[tokio::test(flavor = "multi_thread")]
async fn a_stop_during_a_batch_is_prompt_and_keeps_the_table() {
    const ROWS: usize = 9000;
    let mut env = Env::start("busy-stop").await;
    env.deploy(busy(1, ROWS)).await.unwrap();
    let flow = format!("wy/{SITE}/dataflows/busy");
    let rows = |env: &Env| env.last("busy/nodes/table").and_then(|s| rows_in(&s.v));
    wait("the table at start", || rows(&env).filter(|n| *n == ROWS)).await;
    let client = env.client.clone();
    let trigger = |node: &'static str| {
        let (client, flow) = (client.clone(), flow.clone());
        async move {
            client
                .invoke_one(&flow, "trigger", map(&[("node", s(node))]))
                .await
                .unwrap();
        }
    };
    trigger("add").await;
    wait("a row added", || rows(&env).filter(|n| *n == ROWS + 1)).await;
    env.restart_engine().await;
    wait("the table after a restart", || {
        rows(&env).filter(|n| *n == ROWS + 1)
    })
    .await;
    // a clock now fires the slow editor all the time (the variable's config is the same, so
    // it keeps its table): stopped while a batch runs
    env.deploy(busy_with(2, ROWS, Some(10))).await.unwrap();
    tokio::time::sleep(Duration::from_millis(900)).await;
    let stop = tokio::time::Instant::now();
    env.restart_engine().await;
    let took = stop.elapsed();
    let after = wait("the table after the second restart", || rows(&env)).await;
    assert_eq!(after, ROWS + 1, "the stop dropped the stored table");
    // the variable looks up between two operations, so a stop does not wait for the batch
    // (it held the engine for the whole batch before: 7.8 s here)
    assert!(took < Duration::from_secs(2), "the stop took {took:?}");
    env.stop().await;
}

/// The bytes of the write-ahead log of the flow store under `dir`.
fn wal_bytes(dir: &std::path::Path) -> u64 {
    std::fs::read_dir(dir.join("state"))
        .unwrap()
        .map(|e| e.unwrap())
        .filter(|e| e.file_name().to_string_lossy().starts_with("wal."))
        .map(|e| e.metadata().unwrap().len())
        .sum()
}

/// A flush writes the states that changed, each alone (ADR 0077 amendment 2026-12-21): a
/// counter that moves does not write the table beside it again. Before, the states of a
/// flow were one record, so every flush wrote the whole table.
#[tokio::test(flavor = "multi_thread")]
async fn a_flush_writes_only_the_states_that_changed() {
    const ROWS: usize = 5000;
    let env = Env::start("per-node").await;
    let def = map(&[
        ("id", s("busy")),
        ("version", Value::UInt(1)),
        (
            "nodes",
            map(&[
                (
                    "t",
                    map(&[("type", s("table")), ("value", big_table(ROWS))]),
                ),
                (
                    "add",
                    map(&[
                        ("type", s("table_add_row")),
                        ("table", s("t")),
                        ("row", map(&[("name", s("fan")), ("kw", Value::Int(7))])),
                    ]),
                ),
                (
                    "tick",
                    map(&[("type", s("timer")), ("period_ms", Value::UInt(50))]),
                ),
                ("n", map(&[("type", s("counter"))])),
                ("table", publish("table")),
                ("count", publish("count")),
            ]),
        ),
        (
            "edges",
            arr(&[
                edge("t.out", "table.in"),
                edge("tick.out", "n.in"),
                edge("n.out", "count.in"),
            ]),
        ),
        ("policy", map(&[("state_flush_s", Value::UInt(1))])),
    ]);
    env.deploy(def).await.unwrap();
    let flow = format!("wy/{SITE}/dataflows/busy");
    let rows = |env: &Env| env.last("busy/nodes/table").and_then(|s| rows_in(&s.v));
    wait("the table at start", || rows(&env).filter(|n| *n == ROWS)).await;
    env.client
        .invoke_one(&flow, "trigger", map(&[("node", s("add"))]))
        .await
        .unwrap();
    wait("a row added", || rows(&env).filter(|n| *n == ROWS + 1)).await;
    // the table is in the store after the next flush
    let before = wal_bytes(&env.dir);
    tokio::time::sleep(Duration::from_millis(1300)).await;
    let with_table = wal_bytes(&env.dir);
    let table = with_table - before;
    assert!(table > 50_000, "the table was written: {table} B");
    // three more flushes: the counter moved each time, the table never
    tokio::time::sleep(Duration::from_millis(3200)).await;
    let grew = wal_bytes(&env.dir) - with_table;
    assert!(grew > 0, "the counter's state was written");
    assert!(
        grew < 4096,
        "three flushes of a counter wrote {grew} B beside a table of {table} B"
    );
    // and both states are there for the next run
    assert_eq!(
        rows_after_a_crash(&env.dir, "per-node-copy").await,
        ROWS + 1
    );
    env.stop().await;
}

/// What a table editor costs on a large table (ADR 0077 amendment 2026-12-21). A tool:
/// `cargo test --release -p wyrm-flow --test flow editor_cost -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement: prints the time of table edits on 9000 rows"]
async fn editor_cost() {
    const ROWS: usize = 9000;
    const BURST: usize = 250;
    let env = Env::start("editor-cost").await;
    let add = map(&[
        ("type", s("table_add_row")),
        ("table", s("t")),
        ("row", map(&[("name", s("fan")), ("kw", Value::Int(7))])),
    ]);
    let mut nodes = vec![
        (
            "t".to_owned(),
            map(&[("type", s("table")), ("value", big_table(ROWS))]),
        ),
        ("add".to_owned(), add.clone()),
        // one tick, 4 s after the start, fires every editor of the burst at once
        (
            "tick".to_owned(),
            map(&[("type", s("timer")), ("period_ms", Value::UInt(4000))]),
        ),
        ("table".to_owned(), publish("table")),
    ];
    let mut edges = vec![edge("t.out", "table.in")];
    for i in 0..BURST {
        nodes.push((format!("b{i}"), add.clone()));
        edges.push(edge("tick.out", &format!("b{i}.trigger")));
    }
    let def = map(&[
        ("id", s("busy")),
        ("version", Value::UInt(1)),
        ("nodes", Value::Map(nodes.into_iter().collect())),
        ("edges", Value::Array(edges)),
    ]);
    env.deploy(def).await.unwrap();
    let started = tokio::time::Instant::now();
    let flow = format!("wy/{SITE}/dataflows/busy");
    let rows = |env: &Env| env.last("busy/nodes/table").and_then(|s| rows_in(&s.v));
    wait("the table at start", || rows(&env).filter(|n| *n == ROWS)).await;
    // one by one: each operation is a batch of its own and sends the table once
    let one_by_one = tokio::time::Instant::now();
    for _ in 0..30 {
        env.client
            .invoke_one(&flow, "trigger", map(&[("node", s("add"))]))
            .await
            .unwrap();
    }
    wait("30 rows added", || rows(&env).filter(|n| *n == ROWS + 30)).await;
    println!(
        "30 table_add_row one by one on {ROWS} rows: {:?}",
        one_by_one.elapsed()
    );
    // a burst: the operations wait in the variable's queue
    tokio::time::sleep_until(started + Duration::from_millis(3990)).await;
    let burst = tokio::time::Instant::now();
    let deadline = burst + Duration::from_secs(60);
    while rows(&env) != Some(ROWS + 30 + BURST) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the burst did not end"
        );
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    println!(
        "{BURST} table_add_row at once on {ROWS} rows: {:?}",
        burst.elapsed()
    );
    env.stop().await;
}

// ---------- ADR 0077: editors in custom blocks and repeats, rights, wires ----------

/// A custom block with an editor `add` (fired through the block's input `go` or by the
/// engine's `trigger`) of the variable `table`; `own`: the block has a variable `t` itself.
fn adder(table: &str, own: bool, clock: bool) -> Value {
    let mut nodes = vec![(
        "add",
        map(&[
            ("type", s("table_add_row")),
            ("table", s(table)),
            ("row", map(&[("name", s("inner")), ("kw", Value::Int(1))])),
        ]),
    )];
    let mut edges = Vec::new();
    let mut outputs = Vec::new();
    if own {
        nodes.push(("t", map(&[("type", s("table")), ("value", table_of(&[]))])));
        outputs.push(map(&[("name", s("table")), ("from", s("t.out"))]));
    }
    if clock {
        nodes.push((
            "tick",
            map(&[("type", s("timer")), ("period_ms", Value::UInt(50))]),
        ));
        edges.push(edge("tick.out", "add.trigger"));
    }
    map(&[
        ("nodes", map(&nodes)),
        ("edges", Value::Array(edges)),
        (
            "inputs",
            if clock {
                arr(&[])
            } else {
                arr(&[map(&[("name", s("go")), ("to", s("add.trigger"))])])
            },
        ),
        ("outputs", Value::Array(outputs)),
    ])
}

/// ADR 0077 §1: an editor inside a custom block edits the block's own variable, or the
/// nearest one outside it; an editor never reaches into a block (amendment 2026-12-21), and
/// a variable of a repeated block is edited only inside that block, once per row.
#[tokio::test(flavor = "multi_thread")]
async fn editors_in_custom_blocks_and_repeats() {
    let env = Env::start("editors-blocks").await;
    let flow = |version: u64, more: &[(&str, Value)], edges: &[Value]| {
        let mut nodes = vec![
            (
                "t",
                map(&[("type", s("table")), ("value", table_of(&[("pump", 3)]))]),
            ),
            // `outer` has no variable: its editor finds `t` of the flow
            ("outer", map(&[("type", s("block:outer"))])),
            // `inner` has its own `t`: its editor edits that one
            ("inner", map(&[("type", s("block:inner"))])),
            (
                "rows",
                map(&[
                    ("type", s("const")),
                    ("value", rows_of(&[("a", 1), ("b", 2)])),
                ]),
            ),
            // each row's copy has a variable and a clock that adds rows to it
            ("r", map(&[("type", s("repeat")), ("block", s("looped"))])),
            ("table", publish("table")),
            ("own", publish("own")),
            ("each", publish("each")),
        ];
        nodes.extend(more.iter().cloned());
        let mut all = vec![
            edge("t.out", "table.in"),
            edge("inner.table", "own.in"),
            edge("rows.out", "r.in"),
            edge("r.out", "each.in"),
        ];
        all.extend(edges.iter().cloned());
        map(&[
            ("id", s("tbl")),
            ("version", Value::UInt(version)),
            (
                "blocks",
                map(&[
                    ("outer", adder("t", false, false)),
                    ("inner", adder("t", true, false)),
                    ("looped", adder("t", true, true)),
                ]),
            ),
            ("nodes", map(&nodes)),
            ("edges", Value::Array(all)),
        ])
    };
    env.deploy(flow(1, &[], &[])).await.unwrap();
    let path = format!("wy/{SITE}/dataflows/tbl");
    let names = |env: &Env, node: &str| -> Option<Vec<String>> {
        env.last(&format!("tbl/nodes/{node}"))
            .map(|s| name_kw(&s.v).into_iter().map(|(n, _)| n).collect())
    };
    wait("the tables at start", || {
        (names(&env, "table")? == ["pump"] && names(&env, "own")?.is_empty()).then_some(())
    })
    .await;
    // the editor of block `outer` edits the flow's variable
    for (node, published, want) in [
        ("outer/add", "table", vec!["pump", "inner"]),
        ("inner/add", "own", vec!["inner"]),
    ] {
        env.client
            .invoke_one(&path, "trigger", map(&[("node", s(node))]))
            .await
            .unwrap();
        wait(node, || names(&env, published).filter(|n| *n == want)).await;
    }
    // the flow's variable was not touched by the block that has its own
    assert_eq!(names(&env, "table").unwrap(), ["pump", "inner"]);
    // each row's copy of the repeated block fills its own variable: the repeat's `out` has
    // the two tables, each with rows of its own
    wait("the rows of the repeat", || {
        let Value::Map(m) = env.last("tbl/nodes/each")?.v else {
            return None;
        };
        let Some(Value::Array(rows)) = m.get("rows") else {
            return None;
        };
        let filled = rows.iter().filter(|r| match r {
            Value::Map(r) => r.get("table").and_then(rows_in).is_some_and(|n| n >= 2),
            _ => false,
        });
        (filled.count() == 2).then_some(())
    })
    .await;
    // an editor outside a repeated block cannot name its variable, by any path …
    let editor = |table: &str| {
        map(&[
            ("type", s("table_add_row")),
            ("table", s(table)),
            ("row", map(&[("name", s("x"))])),
        ])
    };
    let err = env
        .deploy(flow(2, &[("e", editor("r/t"))], &[]))
        .await
        .unwrap_err();
    assert!(
        err.message
            .contains("nodes.e.table: r/t is inside the repeated block r"),
        "{err}"
    );
    // … nor the variable of a custom block's instance: a block is reached through its ports
    let err = env
        .deploy(flow(2, &[("e", editor("inner/t"))], &[]))
        .await
        .unwrap_err();
    assert!(
        err.message
            .contains("nodes.e.table: inner/t is inside a custom block"),
        "{err}"
    );
    env.stop().await;
}

/// ADR 0077 §1, §2: an editor fired by a wire. A constant on `trigger` fires nothing, at a
/// deploy and after a restart; a value that changes fires each time.
#[tokio::test(flavor = "multi_thread")]
async fn an_editor_fires_on_a_wire_and_never_at_start() {
    let mut env = Env::start("editors-wire").await;
    let add = |name: &str| {
        map(&[
            ("type", s("table_add_row")),
            ("table", s("t")),
            ("row", map(&[("name", s(name)), ("kw", Value::Int(1))])),
        ])
    };
    let def = map(&[
        ("id", s("tbl")),
        ("version", Value::UInt(1)),
        (
            "nodes",
            map(&[
                ("t", map(&[("type", s("table")), ("value", table_of(&[]))])),
                (
                    "on",
                    map(&[("type", s("bool")), ("value", Value::Bool(true))]),
                ),
                (
                    "five",
                    map(&[("type", s("const")), ("value", Value::Int(5))]),
                ),
                (
                    "tick",
                    map(&[("type", s("timer")), ("period_ms", Value::UInt(100))]),
                ),
                ("by_variable", add("variable")),
                ("by_const", add("const")),
                ("by_clock", add("clock")),
                ("table", publish("table")),
            ]),
        ),
        (
            "edges",
            arr(&[
                edge("t.out", "table.in"),
                edge("on.out", "by_variable.trigger"),
                edge("five.out", "by_const.trigger"),
                edge("tick.out", "by_clock.trigger"),
            ]),
        ),
        ("policy", map(&[("state_flush_s", Value::UInt(1))])),
    ]);
    env.deploy(def).await.unwrap();
    let names = |env: &Env| -> Option<Vec<String>> {
        env.last("tbl/nodes/table")
            .map(|s| name_kw(&s.v).into_iter().map(|(n, _)| n).collect())
    };
    let rows = wait("rows by the clock", || names(&env).filter(|n| n.len() >= 3)).await;
    assert!(rows.iter().all(|n| n == "clock"), "{rows:?}");
    // a restart sends the constants again: still born at the start
    env.restart_engine().await;
    let before = rows.len();
    let rows = wait("more rows after the restart", || {
        names(&env).filter(|n| n.len() >= before + 3)
    })
    .await;
    assert!(rows.iter().all(|n| n == "clock"), "{rows:?}");
    env.stop().await;
}

/// ADR 0077 §1, §2: `trigger {node, port?}` asks of the caller the level of every command
/// downstream, also through a reference: an editor reaches what its table feeds.
#[tokio::test(flavor = "multi_thread")]
async fn trigger_of_an_editor_needs_the_rights_downstream() {
    use wyrm_core::ptok::Grant;
    use wyrm_core::Perm;
    let env = Env::start("editors-rights").await;
    let def = map(&[
        ("id", s("tbl")),
        ("version", Value::UInt(1)),
        (
            "nodes",
            map(&[
                ("t", map(&[("type", s("table")), ("value", table_of(&[]))])),
                (
                    "add",
                    map(&[
                        ("type", s("table_add_row")),
                        ("table", s("t")),
                        ("row", map(&[("name", s("fan")), ("kw", Value::Int(7))])),
                    ]),
                ),
                ("len", map(&[("type", s("length"))])),
                ("n", map(&[("type", s("counter"))])),
                (
                    "go",
                    map(&[
                        ("type", s("invoke")),
                        ("path", s("downstream/mock")),
                        ("action", s("reset")),
                        ("on", s("change")),
                    ]),
                ),
                ("table", publish("table")),
            ]),
        ),
        (
            "edges",
            arr(&[
                edge("t.out", "table.in"),
                // editor → (reference) → variable → length → counter → command
                edge("t.out", "len.in"),
                edge("len.out", "n.in"),
                edge("n.out", "go.in"),
            ]),
        ),
        ("permissions", map(&[("maxperm", s("write"))])),
    ]);
    env.deploy(def).await.unwrap();
    let flow = format!("wy/{SITE}/dataflows/tbl");
    let key = ed25519_dalek::SigningKey::from_bytes(&TEST_KEY_SEED);
    let user = |grants: Vec<Grant>| {
        let tokens = SigningTokens::new(key.clone(), SITE)
            .subject("user:operator")
            .max(Perm::Write)
            .grants(grants);
        WyrmClient::new(env.session.clone())
            .with_tokens(Arc::new(tokens))
            .with_timeout(Duration::from_secs(3))
    };
    let g = |k: &str, p: Perm| Grant {
        k: format!("wy/{SITE}/{k}"),
        p,
    };
    // write on the flow, only read on the command's target
    let flows_only = user(vec![
        g("dataflows/**", Perm::Write),
        g("downstream/mock/**", Perm::Read),
    ]);
    for args in [
        map(&[("node", s("add"))]),
        map(&[("node", s("add")), ("port", s("trigger"))]),
        map(&[("node", s("n")), ("port", s("reset"))]),
    ] {
        let err = flows_only
            .invoke_one(&flow, "trigger", args.clone())
            .await
            .unwrap_err();
        assert_eq!(
            err.status,
            wyrm_core::status::StatusCode::Known(wyrm_core::Status::PermissionDenied),
            "{args:?}: {err}"
        );
        assert!(err.message.contains("go (downstream of"), "{err}");
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        env.last("tbl/nodes/table").map(|s| name_kw(&s.v).len()),
        Some(0),
        "a refused trigger edits nothing"
    );
    // with write on the target too, each of them runs
    let both = user(vec![
        g("dataflows/**", Perm::Write),
        g("downstream/mock/**", Perm::Write),
    ]);
    both.invoke_one(&flow, "trigger", map(&[("node", s("add"))]))
        .await
        .unwrap();
    both.invoke_one(
        &flow,
        "trigger",
        map(&[("node", s("add")), ("port", s("trigger"))]),
    )
    .await
    .unwrap();
    wait("two rows", || {
        env.last("tbl/nodes/table")
            .filter(|s| name_kw(&s.v).len() == 2)
    })
    .await;
    env.stop().await;
}
