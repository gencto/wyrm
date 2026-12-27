//! The JSON of Cloudflare's client API v4: answers read, requests written. `serde_json` is
//! used here only (and in the simulator); the WYRM wire stays CBOR.
//!
//! Every answer is `{success, errors: [{code, message}], result, result_info}`.

use serde_json::{json, Value as Json};

/// The rule every published tunnel ends with: what no route takes is a 404.
const CATCH_ALL: &str = "http_status:404";

/// What could not be read from an answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AnswerError {
    #[error("not JSON")]
    Json,
    #[error("no {0}")]
    Missing(&'static str),
}

wyrm_core::name_enum! {
    /// The state of a tunnel as Cloudflare names it.
    pub enum TunnelStatus as "tunnel status" {
        /// Made, and no connector has run it yet.
        Inactive => "inactive",
        /// Some of its connections are lost.
        Degraded => "degraded",
        Healthy => "healthy",
        /// Its connectors are gone.
        Down => "down",
    }
}

/// A tunnel of the account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tunnel {
    pub id: String,
    pub name: String,
    /// As told: a state this link does not know is an error of its point.
    pub status: String,
    /// Its routes are kept at Cloudflare, not in a file beside `cloudflared`.
    pub remote_config: bool,
    /// Since when it has a connection (RFC 3339), empty without one.
    pub connected_since: String,
}

/// One connection of a tunnel's connector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connection {
    /// The Cloudflare location (`fra03`).
    pub colo: String,
    /// The public address the connector came from.
    pub origin_ip: String,
    /// The version of `cloudflared`.
    pub version: String,
}

/// A network behind a Mesh node: Cloudflare hands the node what is for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Network {
    pub id: String,
    /// CIDR.
    pub network: String,
    pub comment: String,
    /// The node or tunnel it leads to.
    pub tunnel_id: String,
}

/// One route of a tunnel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    /// Empty: every name.
    pub hostname: String,
    pub path: String,
    pub service: String,
}

impl Route {
    /// `hostname` to `service`, whatever the path.
    pub fn new(hostname: &str, service: &str) -> Self {
        Self {
            hostname: hostname.to_owned(),
            path: String::new(),
            service: service.to_owned(),
        }
    }

    /// The last rule, for what no other takes.
    pub fn is_catch_all(&self) -> bool {
        self.hostname.is_empty() && self.path.is_empty()
    }
}

/// A DNS record of a zone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub kind: String,
    pub name: String,
    pub content: String,
    pub proxied: bool,
}

pub(crate) fn text(v: &Json, key: &str) -> String {
    v.get(key).and_then(Json::as_str).unwrap_or("").to_owned()
}

fn flag(v: &Json, key: &str) -> bool {
    v.get(key).and_then(Json::as_bool).unwrap_or(false)
}

fn rows<'a>(v: &'a Json, key: &str) -> &'a [Json] {
    v.get(key)
        .and_then(Json::as_array)
        .map_or(&[], Vec::as_slice)
}

/// The `result` of an answer that went well.
pub fn result(body: &[u8]) -> Result<Json, AnswerError> {
    let mut v: Json = serde_json::from_slice(body).map_err(|_e| AnswerError::Json)?;
    v.get_mut("result")
        .map(Json::take)
        .ok_or(AnswerError::Missing("result"))
}

/// What Cloudflare says went wrong: `message (code)`, empty when it says nothing.
pub fn errors(body: &[u8]) -> String {
    let v: Json = serde_json::from_slice(body).unwrap_or_default();
    let all: Vec<String> = rows(&v, "errors")
        .iter()
        .take(3)
        .map(|e| {
            let code = e.get("code").and_then(Json::as_i64).unwrap_or(0);
            format!("{} ({code})", text(e, "message"))
        })
        .collect();
    all.join("; ").chars().take(300).collect()
}

/// One tunnel.
pub fn tunnel(v: &Json) -> Result<Tunnel, AnswerError> {
    let id = text(v, "id");
    if id.is_empty() {
        return Err(AnswerError::Missing("tunnel id"));
    }
    Ok(Tunnel {
        id,
        name: text(v, "name"),
        status: text(v, "status"),
        remote_config: flag(v, "remote_config") || text(v, "config_src") == "cloudflare",
        connected_since: text(v, "conns_active_at"),
    })
}

/// The open connections of a tunnel, of every `cloudflared` that runs it. They have a
/// request of their own: a tunnel's own answer carries none since 2026-10-05. Cloudflare
/// lists a lost one for some minutes more (`is_pending_reconnect`): it is not open.
pub fn connections(v: &Json) -> Result<Vec<Connection>, AnswerError> {
    let connectors = v
        .as_array()
        .ok_or(AnswerError::Missing("list of connectors"))?;
    let all = connectors.iter().flat_map(|c| rows(c, "conns"));
    Ok(all
        .filter(|c| !flag(c, "is_pending_reconnect"))
        .map(|c| Connection {
            colo: text(c, "colo_name"),
            origin_ip: text(c, "origin_ip"),
            version: text(c, "client_version"),
        })
        .collect())
}

/// A list of tunnels.
pub fn tunnels(v: &Json) -> Result<Vec<Tunnel>, AnswerError> {
    v.as_array()
        .ok_or(AnswerError::Missing("list of tunnels"))?
        .iter()
        .map(tunnel)
        .collect()
}

/// The `config` of an answer or a request; null when there is none.
pub(crate) fn config(v: &Json) -> Json {
    v.get("config").cloned().unwrap_or_default()
}

/// The routes of a tunnel's configuration; none for a tunnel without one.
pub fn routes(v: &Json) -> Vec<Route> {
    rows(&config(v), "ingress")
        .iter()
        .map(|r| Route {
            hostname: text(r, "hostname"),
            path: text(r, "path"),
            service: text(r, "service"),
        })
        .collect()
}

/// The networks behind Mesh nodes and tunnels.
pub fn networks(v: &Json) -> Result<Vec<Network>, AnswerError> {
    let list = v
        .as_array()
        .ok_or(AnswerError::Missing("list of networks"))?;
    Ok(list
        .iter()
        .map(|n| Network {
            id: text(n, "id"),
            network: text(n, "network"),
            comment: text(n, "comment"),
            tunnel_id: text(n, "tunnel_id"),
        })
        .collect())
}

/// One DNS record.
pub fn record(v: &Json) -> Record {
    Record {
        kind: text(v, "type"),
        name: text(v, "name"),
        content: text(v, "content"),
        proxied: flag(v, "proxied"),
    }
}

/// A list of DNS records.
pub fn records(v: &Json) -> Result<Vec<Record>, AnswerError> {
    let list = v
        .as_array()
        .ok_or(AnswerError::Missing("list of DNS records"))?;
    Ok(list.iter().map(record).collect())
}

/// The connector's token.
pub fn token(v: &Json) -> Result<&str, AnswerError> {
    v.as_str()
        .filter(|t| !t.is_empty())
        .ok_or(AnswerError::Missing("token"))
}

/// The body that makes a tunnel whose routes are kept at Cloudflare.
pub fn new_tunnel(name: &str) -> Json {
    json!({ "name": name, "config_src": "cloudflare" })
}

/// The body that makes a Mesh node.
pub fn new_node(name: &str) -> Json {
    json!({ "name": name })
}

/// The body that leads a network to a Mesh node.
pub fn new_network(network: &str, node: &str, comment: &str) -> Json {
    json!({ "network": network, "tunnel_id": node, "comment": comment })
}

/// The body that changes a network's comment.
pub fn new_comment(comment: &str) -> Json {
    json!({ "comment": comment })
}

/// The body that sets a tunnel's one route.
pub fn one_route(r: &Route) -> Json {
    json!({ "config": { "ingress": [
        { "hostname": r.hostname, "service": r.service },
        { "service": CATCH_ALL },
    ]}})
}

/// The body of the DNS record that leads a name into a tunnel.
pub fn new_record(hostname: &str, target: &str) -> Json {
    json!({
        "type": "CNAME", "name": hostname, "content": target, "proxied": true, "ttl": 1,
        "comment": "made by WYRM",
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;

    #[test]
    fn a_tunnel_as_cloudflare_answers_it() {
        // the shape of the example in Cloudflare's API reference
        let body = br#"{"success": true, "errors": [], "messages": [], "result": {
            "id": "f70ff985-a4ef-4643-bbbc-4a0ed4fc8415",
            "account_tag": "699d98642c564d2e855e9661899b7252",
            "config_src": "cloudflare", "name": "plant", "remote_config": true,
            "status": "healthy", "conns_active_at": "2026-12-25T07:00:00Z"}}"#;
        let t = tunnel(&result(body).unwrap()).unwrap();
        assert_eq!((t.name.as_str(), t.status.as_str()), ("plant", "healthy"));
        assert!(t.remote_config);
        assert_eq!(t.connected_since, "2026-12-25T07:00:00Z");
    }

    #[test]
    fn the_connections_of_every_connector_of_a_tunnel() {
        // the shape of the example in Cloudflare's API reference, two connectors
        let body = br#"{"success": true, "errors": [], "messages": [], "result": [
            {"id": "1bedc50d-42b3-473c-b108-ff3d10c0d925", "arch": "linux_amd64",
             "config_version": 0, "features": ["ha-origin"], "version": "2026.11.1",
             "run_at": "2026-12-25T07:00:00Z",
             "conns": [{"client_id": "x", "client_version": "2026.11.1", "colo_name": "FRA",
               "is_pending_reconnect": false, "opened_at": "2026-12-25T07:00:00Z",
               "origin_ip": "203.0.113.7"},
              {"client_version": "2026.11.1", "colo_name": "WAW",
               "is_pending_reconnect": true, "origin_ip": "203.0.113.7"}]},
            {"conns": [{"client_version": "2026.10.0", "origin_ip": "203.0.113.8"}]},
            {"id": "one without connections"}],
            "result_info": {"count": 3, "page": 1, "per_page": 20, "total_count": 3}}"#;
        let all = connections(&result(body).unwrap()).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].colo.as_str(), all[1].colo.as_str()), ("FRA", ""));
        assert_eq!(all[1].version, "2026.10.0");
        assert_eq!(connections(&json!([])), Ok(Vec::new()));
        assert!(connections(&json!(null)).is_err());
    }

    #[test]
    fn answers_that_are_none() {
        assert_eq!(result(b"<html>"), Err(AnswerError::Json));
        assert_eq!(result(b"{}"), Err(AnswerError::Missing("result")));
        assert!(tunnel(&json!({})).is_err());
        assert!(tunnels(&json!({})).is_err());
        assert!(token(&json!("")).is_err());
        assert!(routes(&json!({ "config": null })).is_empty());
        assert_eq!(errors(b"nothing"), "");
        assert_eq!(
            errors(br#"{"errors": [{"code": 10000, "message": "Authentication error"}]}"#),
            "Authentication error (10000)"
        );
    }

    #[test]
    fn a_published_tunnel_ends_with_a_404() {
        let r = Route::new("plant.example.com", "http://127.0.0.1:8446");
        let read = routes(&one_route(&r));
        assert_eq!(read[0], r);
        assert!(read[1].is_catch_all());
        assert_eq!(read[1].service, CATCH_ALL);
    }
}
