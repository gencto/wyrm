//! Every route of the gateway, method and path, read from the router it serves.

use super::*;

/// The routes, by path. A request for a method that is not here gets `405`, for a path
/// that is not here `404`. `HEAD` is left out: axum answers it wherever it answers `GET`.
/// `*` is any method: `/mcp` is a service of its own, which axum gives three paths.
const ROUTES: &[&str] = &[
    "GET /.well-known/oauth-authorization-server",
    "GET /.well-known/oauth-protected-resource",
    "GET /.well-known/oauth-protected-resource/mcp",
    "GET /api/access-request",
    "POST /api/access-request",
    "GET /api/access-requests",
    "POST /api/access-requests/{id}/decline",
    "POST /api/access-requests/{id}/give",
    "POST /api/confirm",
    "POST /api/device/challenge",
    "POST /api/device/confirm",
    "POST /api/device/login",
    "GET /api/devices",
    "POST /api/devices",
    "DELETE /api/devices/{id}",
    "GET /api/info",
    "POST /api/invoke",
    "POST /api/login",
    "GET /api/me",
    "POST /api/me/sign-out",
    "POST /api/setup",
    "PUT /api/sign-in/local",
    "GET /api/sign-in/methods",
    "POST /api/sign-in/methods",
    "DELETE /api/sign-in/methods/{id}",
    "PUT /api/sign-in/methods/{id}",
    "POST /api/sign-in/methods/{id}/test",
    "POST /api/sso/exchange",
    "GET /api/sso/{id}/callback",
    "POST /api/sso/{id}/start",
    "GET /api/users",
    "POST /api/users",
    "DELETE /api/users/{name}",
    "GET /api/users/{name}",
    "GET /api/users/{name}/devices",
    "POST /api/users/{name}/disabled",
    "POST /api/users/{name}/hand-roles",
    "DELETE /api/users/{name}/hand-roles/{role}",
    "POST /api/users/{name}/password",
    "POST /api/users/{name}/roles",
    "POST /api/users/{name}/sign-out",
    "POST /api/viewer-session",
    "GET /api/viewers",
    "POST /api/viewers",
    "DELETE /api/viewers/{id}",
    "POST /api/viewers/{id}/certificate",
    "POST /api/viewers/{id}/enabled",
    "GET /api/ws",
    "POST /api/ws-ticket",
    "* /mcp",
    "* /mcp/",
    "* /mcp/{*__private__axum_nest_tail_param}",
    "GET /oauth/authorize",
    "POST /oauth/authorize",
    "POST /oauth/register",
    "POST /oauth/sso/{id}",
    "POST /oauth/token",
];

/// `METHOD path` of each route in `r`. axum has no list of routes to ask for; the `Debug`
/// text of a router has each route's id with its `Allow` value, and each id with its path.
/// A text of another form gives another list, so the test fails and does not pass on nothing.
fn listed(r: &Router) -> Vec<String> {
    let text = format!("{r:?}");
    let (routes, _) = text.split_once("fallback_router: ").unwrap();
    let mut allow = BTreeMap::new();
    let mut paths = BTreeMap::new();
    for entry in routes.split("RouteId(").skip(1) {
        let (id, value) = entry.split_once("): ").unwrap();
        if let Some(path) = value.strip_prefix('"') {
            paths.insert(id, path.split_once('"').unwrap().0);
        } else if value.starts_with("Route(") {
            allow.insert(id, "*");
        } else {
            let (_, bytes) = value.split_once("allow_header: Bytes(b\"").unwrap();
            allow.insert(id, bytes.split_once('"').unwrap().0);
        }
    }
    assert!(allow.keys().eq(paths.keys()), "{text}");
    let mut out: Vec<String> = allow
        .iter()
        .flat_map(|(id, methods)| {
            methods
                .split(',')
                .filter(|m| *m != "HEAD")
                .map(|m| format!("{m} {}", paths[id]))
        })
        .collect();
    out.sort_by_key(|r| r.split(' ').rev().map(str::to_owned).collect::<Vec<_>>());
    out
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_route_by_method_and_path() {
    let dir = std::env::temp_dir().join(format!("wyrm-gateway-routes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut cfg = crate::GatewayConfig::new("s", &dir, "127.0.0.1:0".parse().unwrap());
    cfg.mcp = Some(crate::McpConfig::new("https://gw.example"));
    let session = zenoh::open(wyrm_link_sdk::harness::isolated_config())
        .await
        .unwrap();
    let got = listed(&router(AppState {
        gw: Gateway::open(cfg, b"test state key").unwrap(),
        streams: crate::pool::Pool::new(session.clone(), None),
        session,
        stop: watch::channel(false).1,
    }));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(got, ROUTES, "\n{}", got.join("\n"));
}
