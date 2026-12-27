//! Cloudflare's client API for tests and demos, as far as the link uses it: one account
//! ([`ACCOUNT`]) and one zone ([`ZONE`], [`ZONE_NAME`]) on a plain HTTP/1.1 listener. A
//! tunnel is `inactive` until it has a route and [`Sim::run_connector`] is called. One
//! request per connection.

use crate::decode::{self, text, Network, Record};
use serde_json::{json, Value as Json};
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

pub const ACCOUNT: &str = "0123456789abcdef0123456789abcdef";
pub const ZONE: &str = "fedcba9876543210fedcba9876543210";
pub const ZONE_NAME: &str = "example.com";
/// The one API token taken.
pub const TOKEN: &str = "sim-token";

/// The longest request the simulator reads.
const MAX_REQUEST: usize = 64 * 1024;

/// A tunnel of the simulated account.
#[derive(Debug, Clone)]
struct SimTunnel {
    id: String,
    name: String,
    config_src: String,
    /// A `cloudflared` runs it.
    running: bool,
    config: Option<Json>,
}

impl SimTunnel {
    /// As Cloudflare since 2026-10-05: no connections in it.
    fn shown(&self) -> Json {
        let mut v = json!({
            "id": self.id, "name": self.name, "config_src": self.config_src,
            "status": "inactive", "conns_active_at": null,
        });
        if let (true, Json::Object(m)) = (self.running, &mut v) {
            m.extend([
                ("status".to_owned(), json!("healthy")),
                ("conns_active_at".to_owned(), json!("2026-12-25T07:00:00Z")),
            ]);
        }
        v
    }

    /// One connector with four connections while it runs, and one it lost.
    fn connectors(&self) -> Json {
        if !self.running {
            return json!([]);
        }
        let conn = |colo: &str| {
            json!({ "colo_name": colo, "client_version": "2026.11.1", "origin_ip": "203.0.113.7",
                    "is_pending_reconnect": colo == "ams01", "opened_at": "2026-12-25T07:00:00Z" })
        };
        json!([{ "version": "2026.11.1", "arch": "linux_arm64",
                 "conns": [conn("waw01"), conn("fra03"), conn("waw01"), conn("fra08"),
                          conn("ams01")] }])
    }
}

fn shown_record(r: &Record) -> Json {
    json!({ "type": r.kind, "name": r.name, "content": r.content, "proxied": r.proxied })
}

#[derive(Default)]
struct State {
    tunnels: Vec<SimTunnel>,
    /// Nodes of the Mesh.
    nodes: Vec<SimTunnel>,
    networks: Vec<Network>,
    records: Vec<Record>,
    /// `<method> <path>` of each request, in order.
    requests: Vec<String>,
    /// Refuse the token (it was revoked).
    revoked: bool,
    /// Answer the next request of this method and path end with a 500.
    fail_once: Option<(String, String)>,
}

/// The simulated API.
pub struct Sim {
    url: String,
    state: Arc<Mutex<State>>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Sim {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn lock(s: &Mutex<State>) -> std::sync::MutexGuard<'_, State> {
    s.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Sim {
    /// Listen on `addr` (`127.0.0.1:0` for a free port).
    pub async fn start(addr: &str) -> io::Result<Sim> {
        let listener = TcpListener::bind(addr).await?;
        let url = format!("http://{}", listener.local_addr()?);
        let state = Arc::new(Mutex::new(State::default()));
        let st = state.clone();
        let task = tokio::spawn(async move {
            while let Ok((sock, _)) = listener.accept().await {
                let st = st.clone();
                tokio::spawn(async move {
                    let _answered =
                        tokio::time::timeout(Duration::from_secs(5), serve(sock, &st)).await;
                });
            }
        });
        Ok(Sim { url, state, task })
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn requests(&self) -> Vec<String> {
        lock(&self.state).requests.clone()
    }

    /// The requests that changed something.
    pub fn writes(&self) -> Vec<String> {
        let mut all = self.requests();
        all.retain(|r| !r.starts_with("GET "));
        all
    }

    pub fn records(&self) -> Vec<Record> {
        lock(&self.state).records.clone()
    }

    /// The names of the tunnels.
    pub fn tunnels(&self) -> Vec<String> {
        let s = lock(&self.state);
        s.tunnels.iter().map(|t| t.name.clone()).collect()
    }

    /// The configuration a tunnel holds.
    pub fn config(&self, id: &str) -> Option<Json> {
        let s = lock(&self.state);
        s.tunnels
            .iter()
            .find(|t| t.id == id)
            .and_then(|t| t.config.clone())
    }

    /// A DNS record that was there before.
    pub fn add_record(&self, kind: &str, name: &str, content: &str) {
        lock(&self.state).records.push(Record {
            kind: kind.to_owned(),
            name: name.to_owned(),
            content: content.to_owned(),
            proxied: false,
        });
    }

    /// A connector runs this tunnel or Mesh node with four connections.
    pub fn run_connector(&self, id: &str) {
        let s = &mut *lock(&self.state);
        let all = s.tunnels.iter_mut().chain(&mut s.nodes);
        for t in all.filter(|t| t.id == id) {
            t.running = true;
        }
    }

    /// The comment of a network, changed as in the dashboard when `to` is given.
    pub fn comment(&self, network: &str, to: Option<&str>) -> Option<String> {
        let mut s = lock(&self.state);
        let n = s.networks.iter_mut().find(|n| n.network == network)?;
        if let Some(to) = to {
            n.comment = to.to_owned();
        }
        Some(n.comment.clone())
    }

    /// The networks of the Mesh: `(network, node id)`.
    pub fn networks(&self) -> Vec<(String, String)> {
        let s = lock(&self.state);
        s.networks
            .iter()
            .map(|n| (n.network.clone(), n.tunnel_id.clone()))
            .collect()
    }

    pub fn delete_tunnel(&self, id: &str) {
        lock(&self.state).tunnels.retain(|t| t.id != id);
    }

    pub fn revoke_token(&self, on: bool) {
        lock(&self.state).revoked = on;
    }

    /// The next request of `method` to a path that ends with `end` answers 500 and does
    /// nothing.
    pub fn fail_once(&self, method: &str, end: &str) {
        lock(&self.state).fail_once = Some((method.to_owned(), end.to_owned()));
    }
}

struct Request {
    method: String,
    path: String,
    query: String,
    authorized: bool,
    body: Vec<u8>,
}

async fn read_request(sock: &mut TcpStream) -> io::Result<Request> {
    let bad = |why: &str| io::Error::new(io::ErrorKind::InvalidData, why.to_owned());
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        let n = sock.read(&mut chunk).await?;
        if n == 0 || buf.len() > MAX_REQUEST {
            return Err(bad("no request"));
        }
        buf.extend_from_slice(chunk.get(..n).unwrap_or_default());
    };
    let head = String::from_utf8_lossy(buf.get(..head_end).unwrap_or_default()).into_owned();
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let method = first.next().unwrap_or_default().to_owned();
    let target = first.next().unwrap_or_default();
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let (path, query) = (path.to_owned(), query.to_owned());
    let mut length = 0usize;
    let mut authorized = false;
    for (k, v) in lines.filter_map(|l| l.split_once(':')) {
        if k.eq_ignore_ascii_case("content-length") {
            length = v.trim().parse().unwrap_or(0);
        }
        if k.eq_ignore_ascii_case("authorization") {
            authorized = v.trim().strip_prefix("Bearer ") == Some(TOKEN);
        }
    }
    let start = head_end.saturating_add(4);
    let end = start.saturating_add(length.min(MAX_REQUEST));
    while buf.len() < end {
        let n = sock.read(&mut chunk).await?;
        if n == 0 {
            return Err(bad("a short body"));
        }
        buf.extend_from_slice(chunk.get(..n).unwrap_or_default());
    }
    Ok(Request {
        method,
        path,
        query,
        authorized,
        body: buf.get(start..end).unwrap_or_default().to_vec(),
    })
}

async fn serve(mut sock: TcpStream, state: &Mutex<State>) -> io::Result<()> {
    let req = read_request(&mut sock).await?;
    let (status, body) = answer(&req, &mut lock(state));
    let body = body.to_string();
    let head = format!(
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    sock.write_all(head.as_bytes()).await?;
    sock.write_all(body.as_bytes()).await?;
    sock.shutdown().await
}

fn ok(result: Json) -> (u16, Json) {
    (
        200,
        json!({ "success": true, "errors": [], "messages": [], "result": result }),
    )
}

fn refused(status: u16, code: i64, message: &str) -> (u16, Json) {
    (
        status,
        json!({ "success": false, "messages": [], "result": null,
                "errors": [{ "code": code, "message": message }] }),
    )
}

fn answer(req: &Request, s: &mut State) -> (u16, Json) {
    s.requests.push(format!("{} {}", req.method, req.path));
    if !req.authorized || s.revoked {
        return refused(403, 10000, "Authentication error");
    }
    let hit = |(m, end): &(String, String)| *m == req.method && req.path.ends_with(end.as_str());
    if s.fail_once.as_ref().is_some_and(hit) {
        s.fail_once = None;
        return refused(500, 1, "Internal error");
    }
    let parts: Vec<&str> = req.path.trim_start_matches('/').split('/').collect();
    let body: Json = serde_json::from_slice(&req.body).unwrap_or_default();
    let method = req.method.as_str();
    match (method, parts.as_slice()) {
        ("GET", ["accounts", ACCOUNT, "cfd_tunnel"]) => {
            // every tunnel, whatever the filter: the link must not trust it
            ok(Json::Array(if req.query.contains("&page=2") {
                Vec::new()
            } else {
                s.tunnels.iter().map(SimTunnel::shown).collect()
            }))
        }
        ("POST", ["accounts", ACCOUNT, "cfd_tunnel"]) => {
            let name = text(&body, "name");
            if s.tunnels.iter().any(|t| t.name == name) {
                return refused(409, 1013, "You already have a tunnel with this name");
            }
            let n = s.tunnels.len().saturating_add(1);
            let t = SimTunnel {
                id: format!("00000000-0000-4000-8000-{n:012}"),
                name,
                config_src: text(&body, "config_src"),
                running: false,
                config: None,
            };
            let shown = t.shown();
            s.tunnels.push(t);
            ok(shown)
        }
        (_, ["accounts", ACCOUNT, "cfd_tunnel", id, rest @ ..]) => {
            let Some(t) = s.tunnels.iter_mut().find(|t| t.id == *id) else {
                return refused(404, 1003, "Tunnel not found");
            };
            match (method, rest) {
                ("GET", []) => ok(t.shown()),
                ("GET", ["connections"]) => ok(t.connectors()),
                ("GET", ["token"]) => ok(json!(format!("connector-token-of-{id}"))),
                ("GET", ["configurations"]) => ok(json!({ "tunnel_id": id, "config": t.config })),
                ("PUT", ["configurations"]) => {
                    t.config = Some(decode::config(&body));
                    ok(json!({ "tunnel_id": id, "config": t.config }))
                }
                _ => refused(405, 0, "Method not allowed"),
            }
        }
        (_, ["accounts", ACCOUNT, "warp_connector", rest @ ..]) => {
            mesh_node(method, rest, &body, s)
        }
        (_, ["accounts", ACCOUNT, "teamnet", "routes", rest @ ..]) => {
            network(method, rest, &body, s)
        }
        ("GET", ["zones", ZONE, "dns_records"]) => ok(s.records.iter().map(shown_record).collect()),
        ("POST", ["zones", ZONE, "dns_records"]) => {
            let mut r = decode::record(&body);
            // as Cloudflare does with a name of another zone
            if !r.name.ends_with(ZONE_NAME) {
                r.name = format!("{}.{ZONE_NAME}", r.name);
            }
            let shown = shown_record(&r);
            s.records.push(r);
            ok(shown)
        }
        _ => refused(404, 7003, "Could not route the request"),
    }
}

fn mesh_node(method: &str, rest: &[&str], body: &Json, s: &mut State) -> (u16, Json) {
    match (method, rest) {
        ("GET", []) => ok(s.nodes.iter().map(SimTunnel::shown).collect()),
        ("POST", []) => {
            let name = text(body, "name");
            if s.nodes.iter().any(|t| t.name == name) {
                return refused(409, 1013, "You already have a tunnel with this name");
            }
            let n = s.nodes.len().saturating_add(1);
            let t = SimTunnel {
                id: format!("00000000-0000-4000-9000-{n:012}"),
                name,
                config_src: "cloudflare".to_owned(),
                running: false,
                config: None,
            };
            let shown = t.shown();
            s.nodes.push(t);
            ok(shown)
        }
        (_, [id, rest @ ..]) => {
            let Some(t) = s.nodes.iter().find(|t| t.id == *id) else {
                return refused(404, 1003, "Tunnel not found");
            };
            match (method, rest) {
                ("GET", []) => ok(t.shown()),
                ("GET", ["connections"]) => ok(t.connectors()),
                ("GET", ["token"]) => ok(json!(format!("node-token-of-{id}"))),
                _ => refused(405, 0, "Method not allowed"),
            }
        }
        _ => refused(405, 0, "Method not allowed"),
    }
}

/// The networks behind the nodes, one virtual network.
fn network(method: &str, rest: &[&str], body: &Json, s: &mut State) -> (u16, Json) {
    let shown = |n: &Network| {
        json!({ "id": n.id, "network": n.network, "comment": n.comment, "tunnel_id": n.tunnel_id,
                "tun_type": "warp_connector", "deleted_at": null })
    };
    match (method, rest) {
        // every network, whatever the filter: the link must not trust it
        ("GET", []) => ok(s.networks.iter().map(shown).collect()),
        ("POST", []) => {
            let n = Network {
                id: format!("00000000-0000-4000-a000-{:012}", s.requests.len()),
                network: text(body, "network"),
                comment: text(body, "comment"),
                tunnel_id: text(body, "tunnel_id"),
            };
            if s.networks.iter().any(|o| o.network == n.network) {
                return refused(
                    409,
                    1014,
                    "You already have a route defined for this network",
                );
            }
            let made = shown(&n);
            s.networks.push(n);
            ok(made)
        }
        ("PATCH", [id]) => {
            let Some(n) = s.networks.iter_mut().find(|n| n.id == *id) else {
                return refused(404, 1000, "Route not found");
            };
            n.comment = text(body, "comment");
            ok(shown(n))
        }
        ("DELETE", [id]) => {
            let before = s.networks.len();
            s.networks.retain(|n| n.id != *id);
            if s.networks.len() == before {
                return refused(404, 1000, "Route not found");
            }
            ok(json!({ "id": id }))
        }
        _ => refused(405, 0, "Method not allowed"),
    }
}
