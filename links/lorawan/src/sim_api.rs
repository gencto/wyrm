//! A network server's management API for tests and demos: ChirpStack v4's
//! REST API (`GET /api/devices`, `POST /api/devices`,
//! `POST /api/devices/<DevEUI>/keys`) and The Things Stack v3's device
//! list (`GET /api/v3/applications/<app>/devices`, pages of `limit` with
//! `X-Total-Count`) on one plain HTTP/1.1 listener on loopback. Every
//! request needs `Authorization: Bearer <key>`; ChirpStack's also
//! `Grpc-Metadata-Authorization`. One request per connection.

use serde_json::{json, Value as Json};
use std::collections::BTreeMap;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// The longest request the simulator reads.
const MAX_REQUEST: usize = 64 * 1024;

/// A device the simulated server holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiDevice {
    pub eui: String,
    /// The Things Stack's device id.
    pub id: String,
    pub name: String,
    pub application: String,
    pub profile: String,
}

impl ApiDevice {
    pub fn new(eui: &str, id: &str, name: &str, application: &str) -> ApiDevice {
        ApiDevice {
            eui: eui.to_owned(),
            id: id.to_owned(),
            name: name.to_owned(),
            application: application.to_owned(),
            profile: String::from("profile-1"),
        }
    }
}

#[derive(Default)]
struct State {
    key: String,
    devices: Vec<ApiDevice>,
    /// DevEUI → the root key set.
    keys: BTreeMap<String, String>,
    /// `<method> <target>` of each request, in order.
    requests: Vec<String>,
    /// Requests refused for their key.
    refused: usize,
}

/// The simulated API.
pub struct ApiSim {
    port: u16,
    state: Arc<Mutex<State>>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for ApiSim {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn lock(s: &Mutex<State>) -> std::sync::MutexGuard<'_, State> {
    s.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl ApiSim {
    /// Listen on a free loopback port; `key` is the one API key taken.
    pub async fn start(key: &str, devices: Vec<ApiDevice>) -> io::Result<ApiSim> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let port = listener.local_addr()?.port();
        let state = Arc::new(Mutex::new(State {
            key: key.to_owned(),
            devices,
            ..State::default()
        }));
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
        Ok(ApiSim { port, state, task })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub fn devices(&self) -> Vec<ApiDevice> {
        lock(&self.state).devices.clone()
    }

    pub fn keys(&self) -> BTreeMap<String, String> {
        lock(&self.state).keys.clone()
    }

    pub fn requests(&self) -> Vec<String> {
        lock(&self.state).requests.clone()
    }

    pub fn refused(&self) -> usize {
        lock(&self.state).refused
    }
}

struct Request {
    method: String,
    target: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

async fn read_request(sock: &mut TcpStream) -> io::Result<Request> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if buf.len() > MAX_REQUEST {
            return Err(io::Error::other("request too long"));
        }
        let n = sock.read(&mut chunk).await?;
        if n == 0 {
            return Err(io::Error::other("closed"));
        }
        buf.extend_from_slice(chunk.get(..n).unwrap_or_default());
    };
    let head = String::from_utf8_lossy(buf.get(..head_end).unwrap_or_default()).into_owned();
    let mut lines = head.split("\r\n");
    let first = lines.next().unwrap_or_default();
    let mut parts = first.split(' ');
    let method = parts.next().unwrap_or_default().to_owned();
    let target = parts.next().unwrap_or_default().to_owned();
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
        .collect();
    let length = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.parse::<usize>().ok())
        .unwrap_or(0)
        .min(MAX_REQUEST);
    let mut body = buf.get(head_end + 4..).unwrap_or_default().to_vec();
    while body.len() < length {
        let n = sock.read(&mut chunk).await?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(chunk.get(..n).unwrap_or_default());
    }
    body.truncate(length);
    Ok(Request {
        method,
        target,
        headers,
        body,
    })
}

/// One answer: status, extra headers, JSON body.
struct Answer {
    status: u16,
    total: Option<usize>,
    body: Json,
}

fn answer(status: u16, body: Json) -> Answer {
    Answer {
        status,
        total: None,
        body,
    }
}

async fn serve(mut sock: TcpStream, st: &Mutex<State>) {
    let Ok(req) = read_request(&mut sock).await else {
        return;
    };
    let a = route(&req, st);
    let body = a.body.to_string();
    let mut head = format!(
        "HTTP/1.1 {} SIM\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
        a.status,
        body.len()
    );
    if let Some(t) = a.total {
        head.push_str(&format!("X-Total-Count: {t}\r\n"));
    }
    head.push_str("\r\n");
    head.push_str(&body);
    if let Err(e) = sock.write_all(head.as_bytes()).await {
        tracing::debug!("sim api: answer not sent: {e}");
    }
    if let Err(e) = sock.shutdown().await {
        tracing::debug!("sim api: {e}");
    }
}

/// The query's pairs (values as written: the tests' are plain).
fn query(q: &str) -> BTreeMap<&str, &str> {
    q.split('&').filter_map(|p| p.split_once('=')).collect()
}

fn param<'a>(q: &BTreeMap<&str, &'a str>, k: &str) -> &'a str {
    q.get(k).copied().unwrap_or("")
}

fn number(q: &BTreeMap<&str, &str>, k: &str, or: usize) -> usize {
    q.get(k).and_then(|v| v.parse().ok()).unwrap_or(or)
}

fn route(req: &Request, st: &Mutex<State>) -> Answer {
    let mut s = lock(st);
    s.requests.push(format!("{} {}", req.method, req.target));
    let bearer = format!("Bearer {}", s.key);
    let (path, q) = req.target.split_once('?').unwrap_or((&req.target, ""));
    let q = query(q);
    let chirpstack = path.starts_with("/api/devices");
    let authorized = req.header("authorization") == Some(bearer.as_str())
        && (!chirpstack || req.header("grpc-metadata-authorization") == Some(bearer.as_str()));
    if !authorized {
        s.refused = s.refused.saturating_add(1);
        return answer(401, json!({"code": 16, "message": "authentication failed"}));
    }
    let get = req.method == "GET";
    let post = req.method == "POST";
    if get && path == "/api/devices" {
        let app = param(&q, "applicationId");
        let limit = number(&q, "limit", 10);
        let offset = number(&q, "offset", 0);
        let all: Vec<&ApiDevice> = s.devices.iter().filter(|d| d.application == app).collect();
        let rows: Vec<Json> = all
            .iter()
            .skip(offset)
            .take(limit)
            .map(|d| {
                json!({
                    "devEui": d.eui, "name": d.name, "description": "",
                    "deviceProfileId": d.profile, "deviceProfileName": "Profile",
                    "createdAt": "2026-12-17T08:00:00Z", "updatedAt": "2026-12-17T08:00:00Z",
                    "lastSeenAt": null, "deviceStatus": null
                })
            })
            .collect();
        return answer(200, json!({"totalCount": all.len(), "result": rows}));
    }
    if post && path == "/api/devices" {
        let Ok(j) = serde_json::from_slice::<Json>(&req.body) else {
            return answer(400, json!({"code": 3, "message": "bad JSON"}));
        };
        let text = |p: &str| {
            j.pointer(p)
                .and_then(Json::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let d = ApiDevice {
            eui: text("/device/devEui"),
            id: String::new(),
            name: text("/device/name"),
            application: text("/device/applicationId"),
            profile: text("/device/deviceProfileId"),
        };
        if d.eui.len() != 16 || d.name.is_empty() || d.profile.is_empty() {
            return answer(400, json!({"code": 3, "message": "invalid device"}));
        }
        if s.devices.iter().any(|x| x.eui == d.eui) {
            return answer(409, json!({"code": 6, "message": "object already exists"}));
        }
        s.devices.push(d);
        return answer(200, json!({}));
    }
    if let Some(eui) = path
        .strip_prefix("/api/devices/")
        .and_then(|r| r.strip_suffix("/keys"))
    {
        if !post {
            return answer(405, json!({}));
        }
        if !s.devices.iter().any(|d| d.eui == eui) {
            return answer(404, json!({"code": 5, "message": "object does not exist"}));
        }
        let key = serde_json::from_slice::<Json>(&req.body)
            .ok()
            .and_then(|j| {
                j.pointer("/deviceKeys/nwkKey")
                    .and_then(Json::as_str)
                    .map(str::to_owned)
            })
            .unwrap_or_default();
        s.keys.insert(eui.to_owned(), key);
        return answer(200, json!({}));
    }
    if let Some(app) = path
        .strip_prefix("/api/v3/applications/")
        .and_then(|r| r.strip_suffix("/devices"))
    {
        if !get {
            return answer(405, json!({}));
        }
        let limit = number(&q, "limit", 50).max(1);
        let page = number(&q, "page", 1).max(1);
        let all: Vec<&ApiDevice> = s.devices.iter().filter(|d| d.application == app).collect();
        let rows: Vec<Json> = all
            .iter()
            .skip((page - 1).saturating_mul(limit))
            .take(limit)
            .map(|d| {
                json!({
                    "ids": {"device_id": d.id, "application_ids": {"application_id": app},
                            "dev_eui": d.eui.to_ascii_uppercase()},
                    "created_at": "2026-12-17T08:00:00Z", "name": d.name
                })
            })
            .collect();
        return Answer {
            status: 200,
            total: Some(all.len()),
            body: json!({"end_devices": rows}),
        };
    }
    answer(404, json!({"code": 5, "message": "not found"}))
}
