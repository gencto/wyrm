//! Cloudflare's client API v4 as far as this link uses it: tunnels, their routes, their
//! connector's token, the DNS record that leads a name into a tunnel, and the nodes of
//! Cloudflare Mesh with the networks behind them.
//!
//! One HTTP/1.1 request per connection (`hyper` over `tokio-rustls` with ring), every
//! request whole within the connection's timeout, answers at most [`MAX_BODY`]. The token
//! goes in a header only; errors name the method and the path, never a header or a body.

use crate::decode::{self, AnswerError, Connection, Network, Record, Route, Tunnel};
use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::{Method, StatusCode};
use hyper_util::rt::TokioIo;
use serde_json::Value as Json;
use std::sync::Arc;
use std::time::Duration;
use wyrm_core::weburl::{percent_encode, HttpUrl, SchemeCase};
use wyrm_link_sdk::Secret;

/// The largest answer read.
pub const MAX_BODY: usize = 2 * 1024 * 1024;
/// Tunnels asked for per page, and pages read at most.
const PAGE: usize = 100;
const MAX_PAGES: usize = 10;

wyrm_core::name_enum! {
    /// What runs at the plant's end; the name is its path in the API.
    pub enum Connector as "connector" {
        /// `cloudflared`: public names lead to services of its host.
        Tunnel => "cfd_tunnel",
        /// The Cloudflare One Client as a node of Cloudflare Mesh.
        Mesh => "warp_connector",
    }
}

/// Why an API call failed.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("{0}")]
    Bad(String),
    /// Something of the account is in the way, and it is not ours to change.
    #[error("{0}")]
    Conflict(String),
    #[error("{what}: HTTP {status}{said}{hint}")]
    Status {
        what: String,
        status: u16,
        /// `: message (code)` of Cloudflare, or empty.
        said: String,
        hint: &'static str,
    },
    #[error("{0}")]
    Transport(String),
    #[error("{0}: no answer in time")]
    Timeout(String),
    #[error("{what}: {error}")]
    Answer { what: String, error: AnswerError },
}

/// The API of one account.
#[derive(Clone)]
pub struct Api {
    url: HttpUrl,
    account: String,
    token: Secret,
    tls: Option<Arc<rustls::ClientConfig>>,
    timeout: Duration,
}

/// The URL of an API, checked: HTTPS, or plain HTTP to this host (the simulator).
pub fn parse_url(text: &str) -> Result<HttpUrl, ApiError> {
    let u = HttpUrl::parse(text.trim(), SchemeCase::Any)
        .map_err(|e| ApiError::Bad(format!("not an http(s) URL: {e}")))?;
    if !u.tls && !u.host().is_local() {
        return Err(ApiError::Bad("https only: it carries the API token".into()));
    }
    if u.url.query.is_some() || u.url.fragment.is_some() {
        return Err(ApiError::Bad("no query or fragment".into()));
    }
    Ok(u)
}

impl Api {
    pub fn new(
        url: &str,
        account: &str,
        token: Secret,
        timeout: Duration,
    ) -> Result<Api, ApiError> {
        let url = parse_url(url)?;
        let tls = if url.tls {
            Some(Arc::new(tls_config()?))
        } else {
            None
        };
        Ok(Api {
            url,
            account: account.to_owned(),
            token,
            tls,
            timeout,
        })
    }

    /// The `result` of one request.
    async fn call(&self, method: Method, rest: &str, body: Option<Json>) -> Result<Json, ApiError> {
        // the path only, for people
        let path = rest.split_once('?').map_or(rest, |(p, _)| p);
        let what = format!("{method} {}", path.replace(&self.account, "…"));
        let fut = self.call_untimed(method, rest, body, &what);
        let (status, answer) = tokio::time::timeout(self.timeout, fut)
            .await
            .map_err(|_elapsed| ApiError::Timeout(what.clone()))??;
        if !status.is_success() {
            let said = decode::errors(&answer);
            return Err(ApiError::Status {
                what,
                status: status.as_u16(),
                said: if said.is_empty() {
                    said
                } else {
                    format!(": {said}")
                },
                hint: hint(status),
            });
        }
        decode::result(&answer).map_err(|error| ApiError::Answer { what, error })
    }

    async fn call_untimed(
        &self,
        method: Method,
        rest: &str,
        body: Option<Json>,
        what: &str,
    ) -> Result<(StatusCode, Bytes), ApiError> {
        let host = self.url.host().text();
        let at = &self.url.url.authority;
        let addrs = wyrm_link_sdk::outbound::resolve(&host, self.url.port)
            .await
            .map_err(|e| ApiError::Transport(e.to_string()))?;
        let tcp = tokio::net::TcpStream::connect(addrs.as_slice())
            .await
            .map_err(|e| ApiError::Transport(format!("connect {at}: {e}")))?;
        let _nodelay = tcp.set_nodelay(true);
        let target = format!("{}{rest}", self.url.url.path.trim_end_matches('/'));
        let token = format!("Bearer {}", self.token.expose_str().unwrap_or_default());
        let mut b = hyper::Request::builder()
            .method(method)
            .uri(target)
            .header(hyper::header::HOST, at.as_str())
            .header(hyper::header::ACCEPT, "application/json")
            .header(hyper::header::CONNECTION, "close")
            .header(
                hyper::header::USER_AGENT,
                concat!("wyrm-cloudflare/", env!("CARGO_PKG_VERSION")),
            )
            .header(hyper::header::AUTHORIZATION, token);
        if body.is_some() {
            b = b.header(hyper::header::CONTENT_TYPE, "application/json");
        }
        let bytes = body.map(|j| j.to_string()).unwrap_or_default();
        let req = b
            .body(Full::new(Bytes::from(bytes)))
            .map_err(|_e| ApiError::Bad(format!("{what}: bad request")))?;
        let Some(cfg) = self.tls.clone() else {
            return exchange(TokioIo::new(tcp), req, what).await;
        };
        let name = rustls_pki_types::ServerName::try_from(host)
            .map_err(|e| ApiError::Bad(format!("tls: {e}")))?;
        let tls = tokio_rustls::TlsConnector::from(cfg)
            .connect(name, tcp)
            .await
            .map_err(|e| ApiError::Transport(format!("tls {at}: {e}")))?;
        exchange(TokioIo::new(tls), req, what).await
    }

    fn path(&self, of: Connector) -> String {
        format!("/accounts/{}/{}", self.account, of.name())
    }

    fn tunnels_path(&self) -> String {
        self.path(Connector::Tunnel)
    }

    fn networks_path(&self) -> String {
        format!("/accounts/{}/teamnet/routes", self.account)
    }

    fn network_path(&self, id: &str) -> String {
        format!("{}/{}", self.networks_path(), percent_encode(id))
    }

    /// May the token read this account's tunnels.
    pub async fn check(&self) -> Result<(), ApiError> {
        let q = query(&[("is_deleted", "false"), ("per_page", "1")]);
        let path = format!("{}?{q}", self.tunnels_path());
        self.call(Method::GET, &path, None).await.map(drop)
    }

    /// The account's tunnels or Mesh nodes that are not deleted (those of `name` only, when
    /// given).
    pub async fn tunnels(
        &self,
        of: Connector,
        name: Option<&str>,
    ) -> Result<Vec<Tunnel>, ApiError> {
        let mut all = Vec::new();
        for page in 1..=MAX_PAGES {
            let (size, page) = (PAGE.to_string(), page.to_string());
            let mut q = vec![
                ("is_deleted", "false"),
                ("per_page", size.as_str()),
                ("page", page.as_str()),
            ];
            q.extend(name.map(|n| ("name", n)));
            let path = format!("{}?{}", self.path(of), query(&q));
            let v = self.call(Method::GET, &path, None).await?;
            let got = decode::tunnels(&v).map_err(|e| answer("the tunnels", e))?;
            let n = got.len();
            all.extend(got);
            if n < PAGE {
                break;
            }
        }
        // whatever the server made of the filter
        if let Some(name) = name {
            all.retain(|t| t.name == name);
        }
        Ok(all)
    }

    pub async fn tunnel(&self, of: Connector, id: &str) -> Result<Tunnel, ApiError> {
        let v = self
            .call(Method::GET, &format!("{}/{id}", self.path(of)), None)
            .await?;
        decode::tunnel(&v).map_err(|e| answer("the tunnel", e))
    }

    /// The open connections of the tunnel's connectors.
    pub async fn connections(&self, of: Connector, id: &str) -> Result<Vec<Connection>, ApiError> {
        let path = format!("{}/{id}/connections", self.path(of));
        let v = self.call(Method::GET, &path, None).await?;
        decode::connections(&v).map_err(|e| answer("the tunnel's connections", e))
    }

    pub async fn routes(&self, id: &str) -> Result<Vec<Route>, ApiError> {
        let path = format!("{}/{id}/configurations", self.tunnels_path());
        Ok(decode::routes(&self.call(Method::GET, &path, None).await?))
    }

    /// The token the connector runs with. A secret: whoever holds it can take the tunnel's
    /// requests, or the node's place in the Mesh.
    pub async fn connector_token(&self, of: Connector, id: &str) -> Result<String, ApiError> {
        let path = format!("{}/{id}/token", self.path(of));
        let v = self.call(Method::GET, &path, None).await?;
        decode::token(&v)
            .map(str::to_owned)
            .map_err(|e| answer("the connector's token", e))
    }

    /// The Mesh node called `name`, made when there is none, and whether it was made.
    pub async fn mesh_node(&self, name: &str) -> Result<(Tunnel, bool), ApiError> {
        let found = self.tunnels(Connector::Mesh, Some(name)).await?;
        if let Some(t) = found.into_iter().next() {
            return Ok((t, false));
        }
        let body = Some(decode::new_node(name));
        let v = self
            .call(Method::POST, &self.path(Connector::Mesh), body)
            .await?;
        let made = decode::tunnel(&v).map_err(|e| answer("the new Mesh node", e))?;
        Ok((made, true))
    }

    /// The networks behind a tunnel or Mesh node, or of the whole account.
    pub async fn networks(&self, of: Option<&str>) -> Result<Vec<Network>, ApiError> {
        let mut all = Vec::new();
        for page in 1..=MAX_PAGES {
            let (size, page) = (PAGE.to_string(), page.to_string());
            let mut q = vec![
                ("is_deleted", "false"),
                ("per_page", size.as_str()),
                ("page", page.as_str()),
            ];
            q.extend(of.map(|id| ("tunnel_id", id)));
            let path = format!("{}?{}", self.networks_path(), query(&q));
            let v = self.call(Method::GET, &path, None).await?;
            let got = decode::networks(&v).map_err(|e| answer("the networks", e))?;
            let n = got.len();
            all.extend(got);
            if n < PAGE {
                break;
            }
        }
        // whatever the server made of the filter
        if let Some(id) = of {
            all.retain(|n| n.tunnel_id == id);
        }
        Ok(all)
    }

    /// The route of `network` to a tunnel or Mesh node.
    pub async fn network(&self, of: &str, network: &str) -> Result<Option<Network>, ApiError> {
        let all = self.networks(Some(of)).await?;
        Ok(all.into_iter().find(|n| n.network == network))
    }

    /// Lead `network` to a tunnel or Mesh node. A network that leads elsewhere is
    /// Cloudflare's to refuse: it knows the account's virtual networks.
    pub async fn add_network(
        &self,
        to: &str,
        network: &str,
        comment: &str,
    ) -> Result<(), ApiError> {
        let body = decode::new_network(network, to, comment);
        self.call(Method::POST, &self.networks_path(), Some(body))
            .await
            .map(drop)
    }

    pub async fn comment_network(&self, id: &str, comment: &str) -> Result<(), ApiError> {
        let body = Some(decode::new_comment(comment));
        self.call(Method::PATCH, &self.network_path(id), body)
            .await
            .map(drop)
    }

    pub async fn delete_network(&self, id: &str) -> Result<(), ApiError> {
        self.call(Method::DELETE, &self.network_path(id), None)
            .await
            .map(drop)
    }

    async fn records(&self, zone: &str, hostname: &str) -> Result<Vec<Record>, ApiError> {
        let q = query(&[("name.exact", hostname), ("per_page", "100")]);
        let path = format!("/zones/{zone}/dns_records?{q}");
        let v = self.call(Method::GET, &path, None).await?;
        let mut all = decode::records(&v).map_err(|e| answer("the DNS records", e))?;
        all.retain(|r| r.name.eq_ignore_ascii_case(hostname));
        Ok(all)
    }

    /// Lead `hostname` through a tunnel called `name` to `service` on the connector's
    /// host: the tunnel, then its route, then the DNS record, so that the name answers
    /// only once all is there. What is there already as wanted is kept, so a run that
    /// was cut is finished by the next one; what is there otherwise is refused, never
    /// changed. Returns the tunnel and whether anything was made.
    pub async fn publish(
        &self,
        name: &str,
        zone: &str,
        hostname: &str,
        service: &str,
    ) -> Result<Published, ApiError> {
        let records = self.records(zone, hostname).await?;
        let found = self.tunnels(Connector::Tunnel, Some(name)).await?;
        let want = Route::new(hostname, service);
        let (tunnel, routed) = match found.into_iter().next() {
            Some(t) => {
                if !t.remote_config {
                    return Err(ApiError::Conflict(format!(
                        "tunnel {name:?} is run from a file beside cloudflared: give another tunnel name"
                    )));
                }
                let mut routes = self.routes(&t.id).await?;
                routes.retain(|r| !r.is_catch_all());
                if routes.iter().any(|r| *r != want) {
                    return Err(ApiError::Conflict(format!(
                        "tunnel {name:?} has other routes: give another tunnel name, or add the route in the dashboard"
                    )));
                }
                let routed = !routes.is_empty();
                (Some(t), routed)
            }
            None => (None, false),
        };
        // before anything is made: a name that leads elsewhere stays as it is
        let ours = |r: &Record| {
            tunnel
                .as_ref()
                .is_some_and(|t| r.kind == "CNAME" && r.proxied && r.content == target_of(&t.id))
        };
        if let Some(r) = records.iter().find(|r| !ours(r)) {
            return Err(ApiError::Conflict(format!(
                "{hostname} has a DNS record already ({} {}): remove it, or give another name",
                r.kind, r.content
            )));
        }
        let tunnel = match tunnel {
            Some(t) => t,
            None => {
                let body = Some(decode::new_tunnel(name));
                let v = self.call(Method::POST, &self.tunnels_path(), body).await?;
                decode::tunnel(&v).map_err(|e| answer("the new tunnel", e))?
            }
        };
        if !routed {
            let path = format!("{}/{}/configurations", self.tunnels_path(), tunnel.id);
            self.call(Method::PUT, &path, Some(decode::one_route(&want)))
                .await?;
        }
        if records.is_empty() {
            let body = decode::new_record(hostname, &target_of(&tunnel.id));
            let v = self
                .call(
                    Method::POST,
                    &format!("/zones/{zone}/dns_records"),
                    Some(body),
                )
                .await?;
            let made = decode::record(&v).name;
            // Cloudflare puts a name of another zone under the zone's own name
            if !made.eq_ignore_ascii_case(hostname) {
                return Err(ApiError::Conflict(format!(
                    "zone_id is not the zone of {hostname}: Cloudflare made the record {made}, which leads nowhere; remove it and give the right zone"
                )));
            }
        }
        Ok(Published {
            created: records.is_empty() || !routed,
            tunnel,
        })
    }
}

/// What [`Api::publish`] did.
#[derive(Debug, Clone)]
pub struct Published {
    pub tunnel: Tunnel,
    /// `false`: everything was there already.
    pub created: bool,
}

fn query(pairs: &[(&str, &str)]) -> String {
    let one = |(k, v): &(&str, &str)| format!("{k}={}", percent_encode(v));
    pairs.iter().map(one).collect::<Vec<_>>().join("&")
}

/// The name a tunnel's DNS record leads to.
fn target_of(tunnel: &str) -> String {
    format!("{tunnel}.cfargotunnel.com")
}

fn answer(what: &str, error: AnswerError) -> ApiError {
    ApiError::Answer {
        what: what.to_owned(),
        error,
    }
}

fn hint(status: StatusCode) -> &'static str {
    match status.as_u16() {
        400 | 401 | 403 => " (check the API token, its rights and the account and zone IDs)",
        404 => " (check the account, zone and tunnel IDs)",
        429 => " (Cloudflare's limit of API requests)",
        _ => "",
    }
}

/// One request on one connection, the answer read whole (≤ [`MAX_BODY`]).
async fn exchange<T>(
    io: T,
    req: hyper::Request<Full<Bytes>>,
    what: &str,
) -> Result<(StatusCode, Bytes), ApiError>
where
    T: hyper::rt::Read + hyper::rt::Write + Unpin + Send + 'static,
{
    let failed = |e: &dyn std::fmt::Display| ApiError::Transport(format!("{what}: {e}"));
    let (mut send, conn) = hyper::client::conn::http1::handshake(io)
        .await
        .map_err(|e| failed(&e))?;
    let read = async {
        let resp = send.send_request(req).await.map_err(|e| failed(&e))?;
        let status = resp.status();
        let body = Limited::new(resp.into_body(), MAX_BODY)
            .collect()
            .await
            .map_err(|e| failed(&e))?;
        Ok((status, body.to_bytes()))
    };
    // in this task, so that a caller that gives up takes the connection with it
    tokio::pin!(read);
    tokio::pin!(conn);
    tokio::select! {
        r = &mut read => r,
        closed = &mut conn => match closed {
            // the connection's end may be seen before the body's
            Ok(()) => read.await,
            Err(e) => Err(failed(&e)),
        },
    }
}

/// The system's roots, ring only, no client certificate.
fn tls_config() -> Result<rustls::ClientConfig, ApiError> {
    let mut roots = rustls::RootCertStore::empty();
    roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    if roots.is_empty() {
        return Err(ApiError::Bad(
            "tls: this host has no CA certificates".into(),
        ));
    }
    Ok(
        rustls::ClientConfig::builder_with_provider(Arc::new(wyrm_core::tls::provider()))
            .with_safe_default_protocol_versions()
            .map_err(|e| ApiError::Bad(format!("tls: {e}")))?
            .with_root_certificates(roots)
            .with_no_client_auth(),
    )
}
