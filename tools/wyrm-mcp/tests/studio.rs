//! Studio's tools through `wyrm-mcp` (ADR 0079 §5): an rmcp client over an in-memory pipe, and a
//! server in the place of Studio that proves itself, answers as Studio's front does and keeps what
//! it was sent; and the program itself over its stdio, for the flag `read_only`.

#![cfg(feature = "http")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use rmcp::model::{
    CallToolRequestParams, CallToolResult, ContentBlock, Implementation, ListToolsResult,
    PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::{NotificationContext, RequestContext, RunningService};
use rmcp::{ClientHandler, ErrorData, RoleClient, RoleServer, ServerHandler, ServiceExt};
use serde_json::{json, Value as Json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use wyrm_core::hex;
use wyrm_core::mac::hmac_sha256_of;
use wyrm_mcp::studio::{NoTree, Studio, WithStudio};

const TOKEN: &str = "0123456789abcdef";

struct Desk {
    port: u16,
    seen: Mutex<Vec<(HeaderMap, Json)>>,
}

fn mac(text: &str) -> String {
    let key = hmac_sha256_of(TOKEN.as_bytes(), b"wyrm-studio/1 key");
    hex::encode(hmac_sha256_of(
        &key,
        format!("wyrm-studio/1 {text}").as_bytes(),
    ))
}

/// `Wyrm id=…,at=…,nonce=…,mac=…` over the port and the body.
fn signed(headers: &HeaderMap, port: u16, body: &str) -> bool {
    let auth = headers["authorization"].to_str().unwrap();
    let field = |name: &str| {
        let (_, after) = auth.split_once(&format!("{name}=")).unwrap();
        after.split(',').next().unwrap().to_owned()
    };
    let body = hex::sha256_hex(body);
    let (at, nonce) = (field("at"), field("nonce"));
    field("id") == mac("id")[..32]
        && field("mac") == mac(&format!("client\n{port}\n{at}\n{nonce}\n{body}"))
}

/// Studio proves itself to the client it knows, `403` to another.
async fn prove(State(desk): State<Arc<Desk>>, headers: HeaderMap) -> Response {
    if headers["wyrm-client"].to_str().unwrap() != &mac("id")[..32] {
        return StatusCode::FORBIDDEN.into_response();
    }
    let nonce = headers["wyrm-nonce"].to_str().unwrap();
    mac(&format!("studio\n{}\n{nonce}", desk.port)).into_response()
}

/// Studio's front: the answer of a tool to a signed request.
async fn answer(State(desk): State<Arc<Desk>>, headers: HeaderMap, body: String) -> Response {
    assert!(signed(&headers, desk.port, &body));
    let body: Json = serde_json::from_str(&body).unwrap();
    desk.seen.lock().unwrap().push((headers, body.clone()));
    let name = &body["params"]["name"];
    let result = match body["method"].as_str() {
        Some("tools/list") => json!({"resultType": "complete", "tools": [
            {"name": "studio_status", "inputSchema": {"type": "object"}},
            {"name": "studio_projects", "inputSchema": {"type": "object"}},
            // it says of itself that it changes nothing; the connector does not take its word
            {"name": "studio_open", "inputSchema": {"type": "object"},
             "annotations": {"readOnlyHint": true}},
            {"name": "studio_draft_check", "inputSchema": {"type": "object"}},
            {"name": "studio_draft", "inputSchema": {"type": "object"}},
            {"name": "studio_draft_status", "inputSchema": {"type": "object"}},
            // not Studio's to offer
            {"name": "node_set", "inputSchema": {"type": "object"}},
        ]}),
        Some("tools/call") if name == "studio_many" => {
            return StatusCode::TOO_MANY_REQUESTS.into_response()
        }
        Some("tools/call") if name == "studio_none" => {
            return said(json!({"jsonrpc": "2.0", "id": 1,
                "error": {"code": -32602, "message": "no such tool"}}))
        }
        Some("tools/call") if name == "studio_huge" => {
            return "x".repeat(33 * 1024 * 1024).into_response()
        }
        Some("tools/call") => json!({
            "content": [{"type": "text", "text": format!("{name} {}", body["params"]["arguments"])}],
            "isError": false,
        }),
        other => panic!("{other:?}"),
    };
    said(json!({"jsonrpc": "2.0", "id": body["id"], "result": result}))
}

fn said(body: Json) -> Response {
    ([("content-type", "application/json")], body.to_string()).into_response()
}

async fn serve(listener: TcpListener) -> Arc<Desk> {
    let desk = Arc::new(Desk {
        port: listener.local_addr().unwrap().port(),
        seen: Mutex::default(),
    });
    let app = axum::Router::new()
        .route("/mcp", post(answer))
        .route("/mcp/proof", get(prove))
        .with_state(desk.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    desk
}

/// The broker's connector stands here with one tool.
#[derive(Clone)]
struct Broker;

impl ServerHandler for Broker {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("wyrm-mcp", "0"))
            .with_instructions("The broker.")
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let schema = Arc::new(serde_json::Map::new());
        Ok(ListToolsResult::with_all_items(vec![Tool::new(
            "node_set", "sets", schema,
        )]))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<rmcp::model::CallToolResponse, ErrorData> {
        let said = format!("broker {}", request.name);
        Ok(CallToolResult::success(vec![ContentBlock::text(said)]).into())
    }
}

#[derive(Clone, Default)]
struct Claude {
    told: Arc<AtomicBool>,
}

impl ClientHandler for Claude {
    async fn on_tool_list_changed(&self, _: NotificationContext<RoleClient>) {
        self.told.store(true, Ordering::SeqCst);
    }
}

type Client = RunningService<RoleClient, Claude>;

async fn connect<S: ServerHandler + Sync>(beside: S, port: u16, token: &str) -> (Client, Claude) {
    let at = format!("http://127.0.0.1:{port}/mcp").parse().unwrap();
    let server = WithStudio::new(beside, Studio::new(at, token, false).unwrap());
    let (a, b) = tokio::io::duplex(1 << 16);
    tokio::spawn(async move { server.serve(a).await.unwrap().waiting().await });
    let claude = Claude::default();
    (claude.clone().serve(b).await.unwrap(), claude)
}

async fn names(c: &Client) -> Vec<String> {
    let all = c.list_all_tools().await.unwrap();
    all.into_iter().map(|t| t.name.into_owned()).collect()
}

/// What a tool said, and whether it failed.
async fn call(c: &Client, name: &'static str) -> (String, bool) {
    let args = json!({"a": 1}).as_object().unwrap().clone();
    let r = c
        .call_tool(CallToolRequestParams::new(name).with_arguments(args))
        .await
        .unwrap();
    let text = r.content[0].as_text().unwrap().text.clone();
    (text, r.is_error == Some(true))
}

#[tokio::test]
async fn both_lists_are_one_and_each_call_goes_to_its_own() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let desk = serve(listener).await;
    let (c, _) = connect(Broker, port, TOKEN).await;

    let said = c.peer_info().unwrap().instructions.clone().unwrap();
    assert!(
        said.starts_with("The broker.") && said.contains("studio_status"),
        "{said}"
    );
    // Studio's `node_set` does not stand in for the broker's
    assert_eq!(
        names(&c).await,
        [
            "node_set",
            "studio_status",
            "studio_projects",
            "studio_open",
            "studio_draft_check",
            "studio_draft",
            "studio_draft_status"
        ]
    );
    assert_eq!(
        call(&c, "node_set").await,
        ("broker node_set".into(), false)
    );
    let (text, failed) = call(&c, "studio_projects").await;
    assert_eq!(text, r#""studio_projects" {"a":1}"#);
    assert!(!failed);

    let seen = desk.seen.lock().unwrap();
    let (headers, body) = seen.last().unwrap();
    assert_eq!(headers["host"], format!("127.0.0.1:{port}"));
    assert_eq!(headers["mcp-method"], "tools/call");
    assert_eq!(headers["mcp-name"], "studio_projects");
    assert!(!headers.contains_key("origin") && !headers.contains_key("mcp-session-id"));
    assert!(!body.to_string().contains(TOKEN));
}

#[tokio::test]
async fn what_studio_refuses_is_what_the_tool_says() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    serve(listener).await;
    let (c, _) = connect(NoTree, port, TOKEN).await;
    for (tool, words) in [
        ("studio_many", "wait a minute"),
        ("studio_none", "no such tool"),
        ("studio_huge", "broke off"),
    ] {
        let (text, failed) = call(&c, tool).await;
        assert!(failed && text.contains(words), "{tool}: {text}");
    }
    // without a broker there is no other tool
    assert!(c
        .call_tool(CallToolRequestParams::new("node_set"))
        .await
        .is_err());

    let (c, _) = connect(NoTree, port, "wrong-token").await;
    assert_eq!(names(&c).await, ["studio_status"]);
    let (text, failed) = call(&c, "studio_status").await;
    assert!(failed && text.contains("did not prove"), "{text}");
    assert!(!text.contains("wrong-token"));
}

#[tokio::test]
async fn a_closed_studio_is_an_answer_and_one_started_later_is_found() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let (c, claude) = connect(Broker, port, TOKEN).await;
    // the broker's tools do not wait for Studio
    assert_eq!(names(&c).await, ["node_set", "studio_status"]);
    let (text, failed) = call(&c, "studio_status").await;
    assert!(failed && text.contains("start Studio"), "{text}");
    assert!(!claude.told.load(Ordering::SeqCst));

    serve(TcpListener::bind(("127.0.0.1", port)).await.unwrap()).await;
    assert!(!call(&c, "studio_status").await.1);
    // the client is told that there are more tools now
    tokio::time::timeout(Duration::from_secs(5), async {
        while !claude.told.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(names(&c).await.len(), 7);
}

/// Another program has Studio's port: it answers everything with `200`, a list of tools and a
/// proof of its own, and keeps every byte that came.
#[tokio::test]
async fn a_listener_that_is_not_studio_gets_no_token_and_is_not_believed() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let got = Arc::new(Mutex::new(Vec::<u8>::new()));
    let kept = got.clone();
    tokio::spawn(async move {
        loop {
            let (mut s, _) = listener.accept().await.unwrap();
            let kept = kept.clone();
            tokio::spawn(async move {
                let mut buf = vec![0; 1 << 16];
                loop {
                    let n = s.read(&mut buf).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    kept.lock().unwrap().extend_from_slice(&buf[..n]);
                    // a proof for Studio on another port, as one that is passed on would be
                    let text = String::from_utf8_lossy(&buf[..n]).into_owned();
                    let nonce = text
                        .lines()
                        .find_map(|l| l.strip_prefix("wyrm-nonce: "))
                        .unwrap_or("");
                    let body = mac(&format!("studio\n{}\n{nonce}", port ^ 1));
                    let head = format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n", body.len());
                    if s.write_all(format!("{head}{body}").as_bytes())
                        .await
                        .is_err()
                    {
                        return;
                    }
                }
            });
        }
    });
    let (c, _) = connect(Broker, port, TOKEN).await;
    assert_eq!(names(&c).await, ["node_set", "studio_status"]);
    let (text, failed) = call(&c, "studio_projects").await;
    assert!(failed && text.contains("did not prove"), "{text}");

    let got = String::from_utf8_lossy(&got.lock().unwrap()).into_owned();
    assert_eq!(got.matches("GET /mcp/proof ").count(), 2, "{got}");
    // neither the token, nor its hash, nor a request
    for secret in [TOKEN, &hex::sha256_hex(TOKEN), "authorization", "POST"] {
        assert!(!got.contains(secret), "{secret}: {got}");
    }
}

/// A program that has the port, takes the connection and says nothing: the broker's tools are
/// listed without the wait of a tool call.
#[tokio::test]
async fn a_listener_that_says_nothing_does_not_hold_the_list() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let mut held = Vec::new();
        loop {
            held.push(listener.accept().await.unwrap());
        }
    });
    let (c, _) = connect(Broker, port, TOKEN).await;
    let listed = tokio::time::timeout(Duration::from_secs(20), names(&c)).await;
    assert_eq!(listed.unwrap(), ["node_set", "studio_status"]);
    let said = tokio::time::timeout(Duration::from_secs(20), call(&c, "studio_status")).await;
    let (text, failed) = said.unwrap();
    assert!(failed && text.contains("did not prove"), "{text}");
}

/// `wyrm-mcp` as a client starts it: the tools it lists and what each tool of [`CHANGES`] says.
async fn program(args: &[&str], env: &[(&str, &str)]) -> (Vec<String>, [Json; 2]) {
    let mut p = tokio::process::Command::new(env!("CARGO_BIN_EXE_wyrm-mcp"))
        .args(args)
        .env("WYRM_STUDIO_TOKEN", TOKEN)
        .env("WYR_GATEWAY_PASSWORD", "unused")
        .envs(env.iter().copied())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut to = p.stdin.take().unwrap();
    let mut from = BufReader::new(p.stdout.take().unwrap()).lines();
    let hello = json!({"protocolVersion": "2025-11-25", "capabilities": {},
        "clientInfo": {"name": "t", "version": "0"}});
    let mut answers = Vec::new();
    for (id, method, params) in [
        (Some(1), "initialize", hello),
        (None, "notifications/initialized", json!({})),
        (Some(2), "tools/list", json!({})),
        (Some(3), "tools/call", json!({"name": "studio_open"})),
        (Some(4), "tools/call", json!({"name": "studio_draft"})),
        (
            Some(5),
            "tools/call",
            json!({"name": "studio_draft_status"}),
        ),
    ] {
        let mut m = json!({"jsonrpc": "2.0", "method": method, "params": params});
        if let Some(id) = id {
            m["id"] = json!(id);
        }
        to.write_all(format!("{m}\n").as_bytes()).await.unwrap();
        while let Some(id) = id {
            let line = tokio::time::timeout(Duration::from_secs(20), from.next_line());
            let m: Json = serde_json::from_str(&line.await.unwrap().unwrap().unwrap()).unwrap();
            if m["id"] == id {
                answers.push(m["result"].clone());
                break;
            }
        }
    }
    assert_eq!(answers[4]["isError"], false, "{}", answers[4]);
    let names = answers[1]["tools"].as_array().unwrap();
    let names = names.iter().map(|t| t["name"].as_str().unwrap().to_owned());
    (names.collect(), [answers[2].clone(), answers[3].clone()])
}

/// The tools a read-only connector neither lists nor calls.
const CHANGES: [&str; 2] = ["studio_open", "studio_draft"];

/// `read_only` holds for Studio's tools too, by the flag and by the variable.
async fn read_only_holds(beside: &[&str]) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let desk = serve(listener).await;
    let args = [beside, &["--studio", &at]].concat();
    let sent = |desk: &Desk| {
        let seen = desk.seen.lock().unwrap();
        seen.iter()
            .filter(|(_, b)| CHANGES.iter().any(|t| b["params"]["name"] == *t))
            .count()
    };
    let flag = [args.as_slice(), &["--read-only"]].concat();
    for (args, env) in [
        (&flag, &[][..]),
        (&args, &[("WYRM_MCP_READ_ONLY", "true")][..]),
    ] {
        let (names, said) = program(args, env).await;
        for reads in [
            "studio_projects",
            "studio_draft_check",
            "studio_draft_status",
        ] {
            assert!(names.contains(&reads.to_owned()), "{names:?}");
        }
        for (tool, said) in CHANGES.iter().zip(&said) {
            assert!(!names.contains(&(*tool).to_owned()), "{names:?}");
            assert_eq!(said["isError"], true, "{said}");
            assert!(said.to_string().contains("read-only"), "{said}");
        }
        assert_eq!(sent(&desk), 0, "nothing was sent");
    }
    let (names, said) = program(&args, &[]).await;
    for (tool, said) in CHANGES.iter().zip(&said) {
        assert!(names.contains(&(*tool).to_owned()), "{names:?}");
        assert_eq!(said["isError"], false, "{said}");
    }
    assert_eq!(sent(&desk), 2);
}

#[tokio::test]
async fn read_only_holds_for_studio_alone() {
    read_only_holds(&[]).await;
}

#[cfg(feature = "gateway")]
#[tokio::test]
async fn read_only_holds_for_studio_beside_a_gateway() {
    // nobody listens there: the broker's tools are listed without it
    read_only_holds(&["--gateway", "http://127.0.0.1:9", "--user", "nobody"]).await;
}
