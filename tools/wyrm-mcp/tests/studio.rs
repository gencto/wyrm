//! Studio's tools through `wyrm-mcp` (ADR 0079 §5): an rmcp client over an in-memory pipe, and a
//! server in the place of Studio that answers as Studio's front does and keeps what it was sent.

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
use axum::routing::post;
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
use tokio::net::TcpListener;
use wyrm_mcp::studio::{NoTree, Studio, WithStudio};

const TOKEN: &str = "0123456789abcdef";

#[derive(Default)]
struct Desk {
    seen: Mutex<Vec<(HeaderMap, Json)>>,
}

/// Studio's front: `403` for another token, then the answer of a tool.
async fn answer(State(desk): State<Arc<Desk>>, headers: HeaderMap, body: String) -> Response {
    if headers.get("authorization").and_then(|v| v.to_str().ok())
        != Some(&format!("Bearer {TOKEN}"))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let body: Json = serde_json::from_str(&body).unwrap();
    desk.seen.lock().unwrap().push((headers, body.clone()));
    let name = &body["params"]["name"];
    let result = match body["method"].as_str() {
        Some("tools/list") => json!({"resultType": "complete", "tools": [
            {"name": "studio_status", "inputSchema": {"type": "object"}},
            {"name": "studio_projects", "inputSchema": {"type": "object"}},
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
    let desk = Arc::new(Desk::default());
    let app = axum::Router::new()
        .route("/mcp", post(answer))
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
    let server = WithStudio::new(beside, Studio::new(at, token).unwrap());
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
        ["node_set", "studio_status", "studio_projects"]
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

    let (c, _) = connect(NoTree, port, "another").await;
    assert_eq!(names(&c).await, ["studio_status"]);
    let (text, failed) = call(&c, "studio_status").await;
    assert!(failed && text.contains("refuses this client"), "{text}");
    assert!(!text.contains("another"));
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
    assert_eq!(names(&c).await.len(), 3);
}
