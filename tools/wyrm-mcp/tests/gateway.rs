//! The gateway MCP server (ADR 0041) end to end: a real `wyrm-gateway` over TLS with its own
//! self-signed certificate (the `--gateway-ca` path), the mock link and a link with a
//! config-level point, and an rmcp client over an in-memory pipe.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use rmcp::model::{CallToolRequestParams, ClientConfig};
use rmcp::service::RunningService;
use rmcp::{ClientHandler, RoleClient, ServiceExt};
use serde_json::{json, Value as Json};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::oneshot;
use wyrm_core::meta::{ActionResult, Editor, ParamMeta, Writable};
use wyrm_core::{ActionMeta, NodeMeta, Perm, Quality, TypeCode, Value};
use wyrm_gateway::{Gateway, GatewayConfig};
use wyrm_gateway_client::Endpoint;
use wyrm_link_mock::{Mock, MockConfig};
use wyrm_link_sdk::harness::{isolated_config, SITE};
use wyrm_link_sdk::{now_us, Caller, Link, LinkConfig, LinkCtx, LinkHandle};
use wyrm_mcp::gateway::{GatewayMcp, GatewayOptions};
use zeroize::Zeroizing;

/// One config-level point `sp`, `put {data}` (a file, write level) that answers its size, and
/// `import {json}` (text, as a framework branch import).
struct Plant {
    ctx: LinkCtx,
}

impl Link for Plant {
    const NAME: &'static str = "plant";
    const VERSION: &'static str = "0.0.0";
    type Config = ();

    async fn start(_cfg: (), ctx: LinkCtx) -> wyrm_link_sdk::Result<Self> {
        ctx.declare_node("sp", NodeMeta::number().writable(Writable::Config))
            .await?;
        ctx.update("sp", 20.0, Quality::Good, now_us()).await?;
        ctx.declare_action(
            "",
            "put",
            ActionMeta::new()
                .param(
                    "data",
                    ParamMeta::of(TypeCode::Binary)
                        .editor(Editor::File)
                        .required(true),
                )
                .result(ActionResult::Type(TypeCode::Number))
                .level(Perm::Write),
        )
        .await?;
        ctx.declare_action(
            "",
            "import",
            ActionMeta::new()
                .param("json", ParamMeta::of(TypeCode::String).required(true))
                .level(Perm::Write),
        )
        .await?;
        Ok(Self { ctx })
    }

    async fn on_invoke(
        &mut self,
        _path: &str,
        _action: &str,
        args: Value,
        _who: &Caller,
        out: wyrm_link_sdk::ReplySink,
    ) -> wyrm_link_sdk::Result<()> {
        let n = match &args {
            Value::Map(m) => match m.get("data") {
                Some(Value::Bytes(b)) => b.len(),
                _ => 0,
            },
            _ => 0,
        };
        out.reply(Value::UInt(n as u64)).await
    }

    async fn on_set(&mut self, path: &str, v: Value, _who: &Caller) -> wyrm_link_sdk::Result<()> {
        self.ctx.update(path, v, Quality::Good, now_us()).await
    }
}

/// `validate {def}` and `deploy {def}` at write level on the root, each run counted: a site's
/// flow engine, or a link that happens to have actions of these names.
struct Counts {
    runs: Arc<AtomicUsize>,
}

impl Link for Counts {
    const NAME: &'static str = "counts";
    const VERSION: &'static str = "0.0.0";
    type Config = Arc<AtomicUsize>;

    async fn start(runs: Self::Config, ctx: LinkCtx) -> wyrm_link_sdk::Result<Self> {
        for action in ["validate", "deploy"] {
            ctx.declare_action(
                "",
                action,
                ActionMeta::new()
                    .param("def", ParamMeta::of(TypeCode::Map).required(true))
                    // the gateway adds them to a deploy (ADR 0008)
                    .param("proofs", ParamMeta::of(TypeCode::Map))
                    .result(ActionResult::Type(TypeCode::Map))
                    .level(Perm::Write),
            )
            .await?;
        }
        Ok(Self { runs })
    }

    async fn on_invoke(
        &mut self,
        _path: &str,
        _action: &str,
        _args: Value,
        _who: &Caller,
        out: wyrm_link_sdk::ReplySink,
    ) -> wyrm_link_sdk::Result<()> {
        self.runs.fetch_add(1, Ordering::SeqCst);
        out.reply(Value::Map([("ok".to_owned(), Value::Bool(true))].into()))
            .await
    }
}

#[derive(Clone, Default)]
struct TestClient;

impl ClientHandler for TestClient {
    fn get_info(&self) -> ClientConfig {
        ClientConfig::default()
    }
}

struct Env {
    gw: Arc<Gateway>,
    session: zenoh::Session,
    url: String,
    ca: PathBuf,
    stop: Option<oneshot::Sender<()>>,
    mock: Option<LinkHandle<Mock>>,
    plant: Option<LinkHandle<Plant>>,
}

impl Env {
    async fn start(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("wyrm-mcp-gw-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ck = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        let (cert, key, ca) = (dir.join("gw.pem"), dir.join("gw.key"), dir.join("ca.pem"));
        std::fs::write(&cert, ck.cert.pem()).unwrap();
        std::fs::write(&key, ck.signing_key.serialize_pem()).unwrap();
        std::fs::write(&ca, ck.cert.pem()).unwrap();

        let mut cfg = GatewayConfig::new(SITE, dir.join("gw"), "127.0.0.1:0".parse().unwrap());
        cfg.tls = Some((cert, key));
        let gw: Arc<Gateway> = Gateway::open(cfg, b"test state key").unwrap();
        gw.ensure_admin("root", "root password").unwrap();
        gw.add_user("claude", "operator password", vec!["operator".into()])
            .unwrap();
        gw.add_user("eng", "engineer password", vec!["engineer".into()])
            .unwrap();

        let session = zenoh::open(isolated_config()).await.unwrap();
        let link_cfg = |id: &str| {
            let mut lc = LinkConfig::new(SITE, id);
            lc.admin_keys = vec![gw.verifying_key()];
            lc.answer_val = true;
            lc
        };
        let mock = wyrm_link_sdk::spawn::<Mock>(
            session.clone(),
            link_cfg("mock"),
            MockConfig {
                points: 2,
                rate_hz: 0.0,
                depth: 0,
                fanout: 1,
                writable: true,
            },
        )
        .await
        .unwrap();
        let plant = wyrm_link_sdk::spawn::<Plant>(session.clone(), link_cfg("plant"), ())
            .await
            .unwrap();
        let (stop, rx) = oneshot::channel::<()>();
        tokio::spawn(gw.clone().serve(session.clone(), async {
            let _ = rx.await;
        }));
        let addr = tokio::time::timeout(Duration::from_secs(5), gw.local_addr())
            .await
            .unwrap();
        Self {
            gw,
            session,
            url: format!("https://localhost:{}", addr.port()),
            ca,
            stop: Some(stop),
            mock: Some(mock),
            plant: Some(plant),
        }
    }

    async fn mcp(
        &self,
        user: &str,
        password: &str,
        read_only: bool,
        allow_config: bool,
    ) -> RunningService<RoleClient, TestClient> {
        let server = GatewayMcp::new(GatewayOptions {
            endpoint: Endpoint::parse(&self.url, Some(&self.ca)).unwrap(),
            url: self.url.clone(),
            user: user.into(),
            password: Zeroizing::new(password.into()),
            read_only,
            allow_config,
        });
        let (a, b) = tokio::io::duplex(1 << 20);
        tokio::spawn(async move {
            if let Ok(s) = server.serve(a).await {
                let _ = s.waiting().await;
            }
        });
        TestClient.serve(b).await.unwrap()
    }

    async fn stop(mut self) {
        if let Some(s) = self.stop.take() {
            let _ = s.send(());
        }
        if let Some(l) = self.mock.take() {
            l.stop().await;
        }
        if let Some(l) = self.plant.take() {
            l.stop().await;
        }
    }
}

/// `(is_error, body)`.
async fn call(
    mcp: &RunningService<RoleClient, TestClient>,
    tool: &str,
    args: Json,
) -> (bool, Json) {
    let r = mcp
        .call_tool(
            CallToolRequestParams::new(tool.to_owned())
                .with_arguments(args.as_object().unwrap().clone()),
        )
        .await
        .unwrap();
    let text = r
        .content
        .first()
        .and_then(|c| c.as_text())
        .map(|t| t.text.clone())
        .unwrap_or_default();
    (
        r.is_error == Some(true),
        serde_json::from_str(&text).unwrap_or(Json::String(text)),
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn claude_works_through_the_gateway_as_its_user() {
    let env = Env::start("user").await;
    let mcp = env.mcp("claude", "operator password", false, false).await;

    let tools = mcp.list_all_tools().await.unwrap();
    let names: Vec<_> = tools.iter().map(|t| t.name.to_string()).collect();
    for t in &tools {
        assert!(
            t.title.as_ref().is_some_and(|s| !s.is_empty()),
            "{}: no title",
            t.name
        );
        let a = t
            .annotations
            .as_ref()
            .unwrap_or_else(|| panic!("{}: no annotations", t.name));
        assert!(
            a.read_only_hint == Some(true) || a.destructive_hint == Some(true),
            "{}: neither read-only nor destructive",
            t.name
        );
    }
    // the extension's manifest lists the same tools
    let manifest: Json = serde_json::from_str(include_str!(
        "../../../packaging/claude-desktop/manifest.json"
    ))
    .unwrap();
    let mut listed: Vec<_> = manifest["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_owned())
        .collect();
    let mut served = names.clone();
    listed.sort();
    served.sort();
    assert_eq!(listed, served);
    for t in [
        "whoami",
        "tree_list",
        "node_meta",
        "value_get",
        "node_set",
        "action_invoke",
        "plan_run",
    ] {
        assert!(names.contains(&t.to_owned()), "{t} in {names:?}");
    }
    let ro = |n: &str| {
        tools
            .iter()
            .find(|t| t.name == n)
            .and_then(|t| t.annotations.as_ref())
            .and_then(|a| a.read_only_hint)
    };
    assert_eq!(ro("tree_list"), Some(true));
    assert_eq!(ro("node_set"), Some(false));
    assert_eq!(ro("flow_check"), Some(true));
    assert_eq!(ro("plan_check"), Some(true));

    let (e, me) = call(&mcp, "whoami", json!({})).await;
    assert!(!e, "{me}");
    assert_eq!(me["user"], json!("claude"));
    assert_eq!(me["site"], json!(SITE));
    assert_eq!(me["max"], json!("write"));

    let (e, t) = call(&mcp, "tree_list", json!({ "path": "downstream/mock" })).await;
    assert!(!e, "{t}");
    let keys: Vec<_> = t["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["key"].as_str().unwrap().to_owned())
        .collect();
    assert!(
        keys.contains(&format!("wy/{SITE}/downstream/mock/p0")),
        "{keys:?}"
    );

    // a dry run sends nothing
    let (e, d) = call(
        &mcp,
        "node_set",
        json!({ "path": "downstream/mock/p0", "value": 42.5 }),
    )
    .await;
    assert!(!e, "{d}");
    assert_eq!(d["dry_run"], json!(true));
    assert_eq!(d["would_send"]["level"], json!("write"));
    assert_eq!(d["would_send"]["as_user"], json!("claude"));

    let (e, r) = call(
        &mcp,
        "node_set",
        json!({ "path": "downstream/mock/p0", "value": 42.5, "dry_run": false }),
    )
    .await;
    assert!(!e, "{r}");
    let mut v = Json::Null;
    for _ in 0..20 {
        let (_, g) = call(
            &mcp,
            "value_get",
            json!({ "paths": ["downstream/mock/p0"] }),
        )
        .await;
        v = g["downstream/mock/p0"]["v"].clone();
        if v == json!(42.5) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(v, json!(42.5));

    // config-level: the role (operator = write) refuses it at the gateway, and the connector
    // refuses it first without allow_config
    let (e, r) = call(
        &mcp,
        "node_set",
        json!({ "path": "downstream/plant/sp", "value": 30, "dry_run": false }),
    )
    .await;
    assert!(e, "{r}");
    assert!(r.as_str().unwrap().contains("allow_config"), "{r}");

    // a key outside wy/<site> and a wildcard in a node key
    let (e, _) = call(&mcp, "node_meta", json!({ "path": "downstream/*" })).await;
    assert!(e);
    env.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn read_only_and_allow_config_and_a_wrong_password() {
    let env = Env::start("modes").await;

    let ro = env.mcp("claude", "operator password", true, false).await;
    let (e, d) = call(
        &ro,
        "node_set",
        json!({ "path": "downstream/mock/p1", "value": 1 }),
    )
    .await;
    assert!(!e, "{d}");
    assert!(d["refused_by_connector"]
        .as_str()
        .unwrap()
        .contains("read-only"));
    let (e, r) = call(
        &ro,
        "node_set",
        json!({ "path": "downstream/mock/p1", "value": 1, "dry_run": false }),
    )
    .await;
    assert!(e && r.as_str().unwrap().contains("read-only"), "{r}");

    // an engineer with allow_config writes the config-level point
    let eng = env.mcp("eng", "engineer password", false, true).await;
    let (e, r) = call(
        &eng,
        "node_set",
        json!({ "path": "downstream/plant/sp", "value": 30, "dry_run": false }),
    )
    .await;
    assert!(!e, "{r}");
    assert_eq!(r["sent"]["level"], json!("config"));

    // a dry run of an action is checked by the link too (spec 05 0.2.33), and does nothing
    let (e, d) = call(
        &eng,
        "action_invoke",
        json!({ "path": "downstream/mock", "action": "reset", "args": {} }),
    )
    .await;
    assert!(!e, "{d}");
    assert_eq!(d["dry_run"], json!(true), "{d}");
    assert!(
        d["checked_by_link"] == json!("ok") || d["checked_by_link"]["error"].is_string(),
        "{d}"
    );

    // plan: check, then apply
    let plan = json!({ "steps": [
        { "set": format!("wy/{SITE}/downstream/mock/p1"), "value": 7 },
        { "expect": format!("wy/{SITE}/downstream/mock/p1"), "equals": 7, "timeout_s": 5 },
    ]});
    let (e, c) = call(&eng, "plan_run", json!({ "plan": plan })).await;
    assert!(!e && c["checked"] == json!(true), "{c}");
    let (e, a) = call(&eng, "plan_run", json!({ "plan": plan, "apply": true })).await;
    assert!(!e && a["applied"] == json!(true), "{a}");
    // a step on a node an earlier step makes: checked when it runs, the plan still checks
    // (DVPSM demo, 2026-11-13: the whole dry run failed with NotFound)
    let later = json!({ "steps": [
        { "set": format!("wy/{SITE}/downstream/mock/not_made_yet"), "value": 1 },
        { "invoke": format!("wy/{SITE}/downstream/mock/bot"), "action": "add_template", "args": {} },
    ]});
    let (e, c) = call(&eng, "plan_run", json!({ "plan": later })).await;
    assert!(!e, "{c}");
    assert_eq!(c["steps"][0]["check"], json!("later"), "{c}");
    assert_eq!(c["steps"][1]["check"], json!("later"), "{c}");

    let bad = env.mcp("claude", "wrong password", false, false).await;
    let (e, r) = call(&bad, "whoami", json!({})).await;
    assert!(e, "{r}");
    assert!(
        r.as_str().unwrap().contains("wrong user or password"),
        "{r}"
    );

    // a gateway certificate nobody trusts
    let server = GatewayMcp::new(GatewayOptions {
        endpoint: Endpoint::parse(&env.url, None).unwrap(),
        url: env.url.clone(),
        user: "claude".into(),
        password: Zeroizing::new("operator password".into()),
        read_only: false,
        allow_config: false,
    });
    let err = server.check().await.unwrap_err().to_string();
    assert!(err.contains("TLS"), "{err}");
    env.stop().await;
}

/// `action_invoke` with a binary argument larger than a gateway frame: the connector's client
/// sends it by `POST /api/invoke` over the same TLS (ADR 0028 amendment); the dry run says the
/// link was not asked (a check goes in one frame); a non-file action is refused with the
/// gateway's text.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_large_file_argument_goes_by_http() {
    use base64::Engine as _;
    let env = Env::start("bulk").await;
    // a password unique to the run
    let pw = format!("bulk-{:x}", std::process::id());
    env.gw
        .add_user("bulk", &pw, vec!["operator".into()])
        .unwrap();
    let mcp = env.mcp("bulk", &pw, false, false).await;
    let n = 300usize << 10;
    let b64 = base64::engine::general_purpose::STANDARD.encode(vec![5u8; n]);
    let args = json!({ "data": { "$bytes": b64 } });
    let (e, d) = call(
        &mcp,
        "action_invoke",
        json!({ "path": "downstream/plant", "action": "put", "args": args }),
    )
    .await;
    assert!(!e, "{d}");
    assert_eq!(d["dry_run"], json!(true), "{d}");
    let by_link = &d["checked_by_link"];
    assert!(
        by_link.as_str().is_some_and(|t| t.starts_with("not asked")),
        "the check is not asked over a frame: {d}"
    );
    let (e, r) = call(
        &mcp,
        "action_invoke",
        json!({ "path": "downstream/plant", "action": "put", "args": args, "dry_run": false }),
    )
    .await;
    assert!(!e, "{r}");
    assert_eq!(r["result"], json!(n), "{r}");
    // a large argument of an action without a file parameter: the gateway says what to do
    let big = "x".repeat(100 << 10);
    let (e, r) = call(
        &mcp,
        "action_invoke",
        json!({ "path": "downstream/plant", "action": "import", "args": { "json": big }, "dry_run": false }),
    )
    .await;
    assert!(e, "{r}");
    assert!(r.to_string().contains("takes no file"), "{r}");
    // the connector's socket still works
    let (e, me) = call(&mcp, "whoami", json!({})).await;
    assert!(!e, "{me}");
    env.stop().await;
}

/// A check runs nothing but `validate` of a flow engine: the tools and a plan's `deploy` step
/// refuse every other target before a request is sent, dry run or not, and take the engine of a
/// site below.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_flow_goes_to_a_flow_engine_only() {
    let env = Env::start("engine").await;
    env.gw.set_downstream_sites(vec!["edge".into()]);
    let spawn = |site: &str, link: &str, root: Option<String>| {
        let runs = Arc::new(AtomicUsize::new(0));
        let mut cfg = LinkConfig::new(site, link);
        cfg.admin_keys = vec![env.gw.verifying_key()];
        cfg.root = root;
        let session = env.session.clone();
        async move {
            let link = wyrm_link_sdk::spawn::<Counts>(session, cfg, runs.clone())
                .await
                .unwrap();
            (link, runs)
        }
    };
    let (trap, trapped) = spawn(SITE, "trap", None).await;
    let (engine, ran) = spawn("edge", "dataflows", Some("wy/edge/dataflows".into())).await;
    let mcp = env.mcp("eng", "engineer password", false, true).await;
    let def = json!({ "id": "f", "nodes": {}, "edges": [] });

    // the link's `validate` is there to be run: the refusals below are the connector's
    let args = json!({ "path": "downstream/trap", "action": "validate", "args": { "def": def }, "dry_run": false });
    let (e, r) = call(&mcp, "action_invoke", args).await;
    assert!(!e, "{r}");
    assert_eq!(trapped.swap(0, Ordering::SeqCst), 1);

    for (short, full) in [
        ("downstream/trap", format!("wy/{SITE}/downstream/trap")),
        ("storage", format!("wy/{SITE}/storage")),
        ("dataflows/f", format!("wy/{SITE}/dataflows/f")),
        ("wy/*/dataflows", "wy/*/dataflows".into()),
        ("wy/**", "wy/**".into()),
    ] {
        for target in [short, full.as_str()] {
            for (tool, args) in [
                ("flow_check", json!({ "def": def, "dataflows": target })),
                ("flow_deploy", json!({ "def": def, "dataflows": target })),
                (
                    "flow_deploy",
                    json!({ "def": def, "dataflows": target, "dry_run": false }),
                ),
            ] {
                let (e, r) = call(&mcp, tool, args).await;
                assert!(e, "{tool} {target}: {r}");
            }
        }
        let plan = json!({ "steps": [{ "deploy": full, "def": def }] });
        for (tool, args) in [
            ("plan_check", json!({ "plan": plan })),
            ("plan_run", json!({ "plan": plan })),
            ("plan_run", json!({ "plan": plan, "apply": true })),
        ] {
            let (e, r) = call(&mcp, tool, args).await;
            assert!(
                e && r.as_str().unwrap().contains("not a flow engine"),
                "{tool} {full}: {r}"
            );
        }
    }
    assert_eq!(trapped.load(Ordering::SeqCst), 0);
    assert_eq!(ran.load(Ordering::SeqCst), 0);

    // the engine of a site below: one `validate` per check, then `validate` + `deploy`
    let below = "wy/edge/dataflows";
    let (e, r) = call(
        &mcp,
        "flow_check",
        json!({ "def": def, "dataflows": below }),
    )
    .await;
    assert!(!e && r["check"]["check"] == json!("ok"), "{r}");
    let plan = json!({ "steps": [{ "deploy": below, "def": def }] });
    let (e, r) = call(&mcp, "plan_check", json!({ "plan": plan })).await;
    assert!(!e && r["checked"] == json!(true), "{r}");
    assert_eq!(ran.swap(0, Ordering::SeqCst), 2);
    let (e, r) = call(
        &mcp,
        "flow_deploy",
        json!({ "def": def, "dataflows": below, "dry_run": false }),
    )
    .await;
    assert!(!e && r["done"] == json!("ok"), "{r}");
    assert_eq!(ran.load(Ordering::SeqCst), 2);

    trap.stop().await;
    engine.stop().await;
    env.stop().await;
}

/// A link built before spec 05 0.2.33 would run an action asked with `?check`; its root does not
/// say `attr.check`, so a dry run sends it no action query at all.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_older_link_is_not_asked_to_check() {
    let env = Env::start("older").await;
    let root = format!("wy/{SITE}/downstream/older");
    let acts = Arc::new(AtomicUsize::new(0));
    let seen = acts.clone();
    let _older = env
        .session
        .declare_queryable(format!("{root}/**"))
        .callback(move |q| {
            let key = q.key_expr().as_str().to_owned();
            if key.contains("/~act/") {
                seen.fetch_add(1, Ordering::SeqCst);
            } else if key.ends_with("/~meta") {
                let meta = NodeMeta {
                    actions: Some(
                        [("reset".to_owned(), ActionMeta::new().level(Perm::Write))].into(),
                    ),
                    ..NodeMeta::folder()
                };
                let bytes = wyrm_core::codec::to_vec(&meta).unwrap();
                let att = wyrm_core::Attachment::with_status(wyrm_core::Status::Ok);
                let att = wyrm_core::codec::to_vec(&att).unwrap();
                let _ = zenoh::Wait::wait(q.reply(key, bytes).attachment(att));
            }
        })
        .await
        .unwrap();
    let mcp = env.mcp("claude", "operator password", false, false).await;

    let (e, d) = call(
        &mcp,
        "action_invoke",
        json!({ "path": "downstream/older", "action": "reset", "args": {} }),
    )
    .await;
    assert!(!e, "{d}");
    let said = d["checked_by_link"].as_str().unwrap();
    assert!(said.contains("not offered by this link"), "{d}");
    let plan = json!([{ "invoke": root, "action": "reset", "args": {} }]);
    let (e, d) = call(&mcp, "plan_check", json!({ "plan": plan })).await;
    assert!(!e && d["checked"] == json!(true), "{d}");
    assert_eq!(d["steps"][0]["checked_by_link"], Json::Null, "{d}");
    assert_eq!(acts.load(Ordering::SeqCst), 0);
    env.stop().await;
}
