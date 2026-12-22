//! The network server's management API, for provisioning: the devices of
//! an application (ChirpStack v4's REST API, The Things Stack v3's HTTP
//! API) and, on ChirpStack, a device created with its root key.
//!
//! One HTTP/1.1 request per connection (`hyper` over `tokio-rustls` with
//! ring), every request whole (resolve, connect, TLS, answer) within the
//! connection's timeout, answers at most [`MAX_BODY`]. The API key goes in
//! a header only; errors name the method and the path, never a header or
//! a body. Addresses the links never reach (link-local, metadata) are
//! refused by `wyrm_link_sdk::outbound::resolve`.

use crate::decode::{self, LnsDevice};
use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::{Method, StatusCode};
use hyper_util::rt::TokioIo;
use std::sync::Arc;
use std::time::Duration;
use wyrm_core::weburl::{HttpUrl, SchemeCase};
use wyrm_link_sdk::Secret;

/// The largest answer read.
pub const MAX_BODY: usize = 4 * 1024 * 1024;
/// Devices asked for per page.
pub const PAGE: usize = 100;
/// Devices listed at most (the session keeps as many).
pub const MAX_LISTED: usize = crate::net::MAX_SEEN;

/// Why an API call failed.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("{0}")]
    Bad(String),
    #[error("{what}: HTTP {status}{hint}")]
    Status {
        what: String,
        status: u16,
        hint: &'static str,
    },
    #[error("{0}")]
    Transport(String),
    #[error("{0}: no answer in time")]
    Timeout(String),
    #[error("{what}: {error}")]
    Answer {
        what: String,
        error: decode::EventError,
    },
}

/// Which API, and the application it serves.
#[derive(Debug, Clone, PartialEq)]
pub enum Flavor {
    /// ChirpStack v4's REST API (`chirpstack-rest-api`, the gRPC gateway).
    ChirpStack,
    /// The Things Stack v3, application `app` (of `<app>@<tenant>`).
    Ttn { app: String },
}

/// A management API endpoint.
#[derive(Clone)]
pub struct Api {
    url: HttpUrl,
    key: Secret,
    tls: Option<Arc<rustls::ClientConfig>>,
    timeout: Duration,
    flavor: Flavor,
}

/// The URL of an API (`http[s]://host[:port][/prefix]`), checked.
pub fn parse_url(text: &str) -> Result<HttpUrl, ApiError> {
    let u = HttpUrl::parse(text.trim(), SchemeCase::Any)
        .map_err(|e| ApiError::Bad(format!("not an http(s) URL: {e}")))?;
    if u.url.query.is_some() || u.url.fragment.is_some() {
        return Err(ApiError::Bad("no query or fragment".into()));
    }
    Ok(u)
}

impl Api {
    /// `tls` is the connection's TLS settings (its CA), used for an
    /// `https` URL.
    pub fn new(
        url: &str,
        key: Secret,
        tls: Option<Arc<rustls::ClientConfig>>,
        timeout: Duration,
        flavor: Flavor,
    ) -> Result<Api, ApiError> {
        let url = parse_url(url)?;
        if url.tls && tls.is_none() {
            return Err(ApiError::Bad("https needs the TLS settings".into()));
        }
        Ok(Api {
            url,
            key,
            tls,
            timeout,
            flavor,
        })
    }

    pub fn flavor(&self) -> &Flavor {
        &self.flavor
    }

    /// The path of `rest` under the URL's prefix.
    fn path(&self, rest: &str) -> String {
        format!("{}{rest}", self.url.url.path.trim_end_matches('/'))
    }

    /// One request; the answer's status, the `X-Total-Count` header (The
    /// Things Stack's pages) and body.
    async fn call(
        &self,
        method: Method,
        target: &str,
        body: Option<Vec<u8>>,
    ) -> Result<(StatusCode, Option<u64>, Bytes), ApiError> {
        // the path only: a query may hold an id people need not see twice
        let what = format!(
            "{method} {}",
            target.split_once('?').map_or(target, |(p, _)| p)
        );
        let fut = self.call_untimed(method, target, body, &what);
        match tokio::time::timeout(self.timeout, fut).await {
            Err(_elapsed) => Err(ApiError::Timeout(what)),
            Ok(r) => r,
        }
    }

    async fn call_untimed(
        &self,
        method: Method,
        target: &str,
        body: Option<Vec<u8>>,
        what: &str,
    ) -> Result<(StatusCode, Option<u64>, Bytes), ApiError> {
        let host = self.url.url.host.text();
        let addrs = wyrm_link_sdk::outbound::resolve(&host, self.url.port)
            .await
            .map_err(|e| ApiError::Transport(e.to_string()))?;
        let addr = addrs
            .first()
            .ok_or_else(|| ApiError::Transport(format!("resolve {host}: no address")))?;
        let tcp = tokio::net::TcpStream::connect(addr)
            .await
            .map_err(|e| ApiError::Transport(format!("connect {}: {e}", self.url.url.authority)))?;
        let _nodelay = tcp.set_nodelay(true);
        let token = format!("Bearer {}", self.key.expose_str().unwrap_or_default());
        let mut b = hyper::Request::builder()
            .method(method)
            .uri(target)
            .header(hyper::header::HOST, self.url.url.authority.as_str())
            .header(hyper::header::ACCEPT, "application/json")
            .header(hyper::header::CONNECTION, "close")
            .header(
                hyper::header::USER_AGENT,
                concat!("wyrm-lorawan/", env!("CARGO_PKG_VERSION")),
            )
            .header(hyper::header::AUTHORIZATION, token.as_str());
        if self.flavor == Flavor::ChirpStack {
            // the gRPC gateway hands this header to the API as its metadata
            b = b.header("Grpc-Metadata-Authorization", token.as_str());
        }
        if body.is_some() {
            b = b.header(hyper::header::CONTENT_TYPE, "application/json");
        }
        let req = b
            .body(Full::new(Bytes::from(body.unwrap_or_default())))
            .map_err(|_e| ApiError::Bad(format!("{what}: bad request")))?;
        if self.url.tls {
            let cfg = self
                .tls
                .clone()
                .ok_or_else(|| ApiError::Bad("https needs the TLS settings".into()))?;
            let name = rustls_pki_types::ServerName::try_from(host.clone())
                .map_err(|e| ApiError::Bad(format!("tls: {e}")))?;
            let tls = tokio_rustls::TlsConnector::from(cfg)
                .connect(name, tcp)
                .await
                .map_err(|e| ApiError::Transport(format!("tls {}: {e}", self.url.url.authority)))?;
            exchange(TokioIo::new(tls), req, what).await
        } else {
            exchange(TokioIo::new(tcp), req, what).await
        }
    }

    /// Every device of the application, at most [`MAX_LISTED`].
    pub async fn devices(&self, application: Option<&str>) -> Result<Vec<LnsDevice>, ApiError> {
        let mut all = Vec::new();
        for page in 0..MAX_LISTED.div_ceil(PAGE) {
            let target = match &self.flavor {
                Flavor::ChirpStack => {
                    let app = application.ok_or_else(|| {
                        ApiError::Bad("application_id: required for the ChirpStack API".into())
                    })?;
                    let offset = page.saturating_mul(PAGE).to_string();
                    let q = crate::net::query_of(&[
                        ("limit", &PAGE.to_string()),
                        ("offset", &offset),
                        ("applicationId", app),
                    ]);
                    self.path(&format!("/api/devices?{q}"))
                }
                Flavor::Ttn { app } => {
                    let app = wyrm_core::weburl::percent_encode(app);
                    let n = page.saturating_add(1).to_string();
                    let q = crate::net::query_of(&[
                        ("field_mask", "name,description"),
                        ("limit", &PAGE.to_string()),
                        ("page", &n),
                    ]);
                    self.path(&format!("/api/v3/applications/{app}/devices?{q}"))
                }
            };
            let (status, total, body) = self.call(Method::GET, &target, None).await?;
            let what = "the device list";
            check(what, status)?;
            let read = match &self.flavor {
                Flavor::ChirpStack => decode::chirpstack_devices(&body),
                Flavor::Ttn { .. } => decode::ttn_devices(&body),
            };
            let (got, server_total) = read.map_err(|error| ApiError::Answer {
                what: what.into(),
                error,
            })?;
            let n = got.len();
            all.extend(got);
            let total = server_total.or(total).and_then(|t| usize::try_from(t).ok());
            if n < PAGE || total.is_some_and(|t| all.len() >= t) || all.len() >= MAX_LISTED {
                break;
            }
        }
        all.truncate(MAX_LISTED);
        Ok(all)
    }

    /// Create a device on ChirpStack, then its root key when one is given.
    pub async fn create(&self, d: &decode::NewDevice) -> Result<(), ApiError> {
        if self.flavor != Flavor::ChirpStack {
            return Err(ApiError::Bad(
                "creating devices is built for ChirpStack only: register it in The Things Stack's console or CLI".into(),
            ));
        }
        let (status, _, _) = self
            .call(
                Method::POST,
                &self.path("/api/devices"),
                Some(decode::chirpstack_new_device(d)),
            )
            .await?;
        check("create the device", status)?;
        if let Some(key) = &d.app_key {
            let eui = wyrm_core::weburl::percent_encode(&d.dev_eui);
            let (status, _, _) = self
                .call(
                    Method::POST,
                    &self.path(&format!("/api/devices/{eui}/keys")),
                    Some(decode::chirpstack_keys(key)),
                )
                .await?;
            check("set the device's key (the device was created)", status)?;
        }
        Ok(())
    }
}

/// One request on one connection, the answer read whole (≤ [`MAX_BODY`]).
async fn exchange<T>(
    io: T,
    req: hyper::Request<Full<Bytes>>,
    what: &str,
) -> Result<(StatusCode, Option<u64>, Bytes), ApiError>
where
    T: hyper::rt::Read + hyper::rt::Write + Unpin + Send + 'static,
{
    let hs = |e: hyper::Error| ApiError::Transport(format!("{what}: {e}"));
    let (mut send, conn) = hyper::client::conn::http1::handshake(io)
        .await
        .map_err(hs)?;
    let driver = tokio::spawn(conn);
    let out = async {
        let resp = send.send_request(req).await.map_err(hs)?;
        let (parts, body) = resp.into_parts();
        let read = Limited::new(body, MAX_BODY).collect().await;
        finish(what, &parts, read)
    }
    .await;
    driver.abort();
    out
}

fn finish(
    what: &str,
    parts: &hyper::http::response::Parts,
    read: Result<http_body_util::Collected<Bytes>, Box<dyn std::error::Error + Send + Sync>>,
) -> Result<(StatusCode, Option<u64>, Bytes), ApiError> {
    let name = hyper::header::HeaderName::from_static("x-total-count");
    let total = parts
        .headers
        .get(&name)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse().ok());
    match read {
        Ok(b) => Ok((parts.status, total, b.to_bytes())),
        Err(e)
            if e.downcast_ref::<http_body_util::LengthLimitError>()
                .is_some() =>
        {
            Err(ApiError::Transport(format!(
                "{what}: the answer is larger than {MAX_BODY} bytes"
            )))
        }
        Err(e) => Err(ApiError::Transport(format!("{what}: {e}"))),
    }
}

fn check(what: &str, status: StatusCode) -> Result<(), ApiError> {
    if status.is_success() {
        return Ok(());
    }
    let hint = match status.as_u16() {
        401 | 403 => " (check the API key and its rights)",
        404 => " (check the API URL and the application)",
        409 => " (it exists already)",
        _ => "",
    };
    Err(ApiError::Status {
        what: what.to_owned(),
        status: status.as_u16(),
        hint,
    })
}

/// TLS for the API: the system's roots and the connection's `ca_pem`
/// (a private server's CA), ring only, no client certificate.
pub fn tls_config(ca_pem: &str) -> Result<rustls::ClientConfig, ApiError> {
    use rustls_pki_types::pem::PemObject;
    use rustls_pki_types::CertificateDer;
    let mut roots = rustls::RootCertStore::empty();
    roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    for cert in CertificateDer::pem_slice_iter(ca_pem.as_bytes()) {
        let cert = cert.map_err(|e| ApiError::Bad(format!("ca_pem: {e}")))?;
        roots
            .add(cert)
            .map_err(|e| ApiError::Bad(format!("ca_pem: {e}")))?;
    }
    if roots.is_empty() {
        return Err(ApiError::Bad("tls: no CA certificates".into()));
    }
    Ok(
        rustls::ClientConfig::builder_with_provider(Arc::new(wyrm_core::tls::provider()))
            .with_safe_default_protocol_versions()
            .map_err(|e| ApiError::Bad(format!("tls: {e}")))?
            .with_root_certificates(roots)
            .with_no_client_auth(),
    )
}
