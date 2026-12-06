//! The HTTP/1.1 exchange of the OIDC client (ADR 0060 §2): one request, one JSON answer,
//! over tokio-rustls with the ring provider (as `wyrm_admin::fetch`). HTTPS with the
//! public roots and the method's own CA; plain HTTP only to a loopback address (a test
//! IdP). No redirect is followed, the body is bounded and the whole exchange has one
//! time limit. Errors name the host, never the URL (a query may hold a code).

use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper_util::rt::TokioIo;
use rustls_pki_types::ServerName;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use wyrm_core::weburl::{HttpUrl, SchemeCase};

/// Largest answer read (a JWKS of a large IdP is a few KiB).
const MAX_BODY: usize = 512 * 1024;
/// The whole exchange.
pub(crate) const TIMEOUT: Duration = Duration::from_secs(10);

/// No answer was read: the host and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unreachable {
    pub host: String,
    pub why: String,
}

impl std::fmt::Display for Unreachable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.host, self.why)
    }
}

/// An answer: its status and its body as JSON (`null` when it is not JSON).
#[derive(Debug, Clone)]
pub(crate) struct Answer {
    pub status: u16,
    pub json: serde_json::Value,
}

pub(crate) enum Send<'a> {
    Get,
    /// `application/x-www-form-urlencoded`, with HTTP Basic credentials when given.
    Form {
        fields: &'a [(&'a str, &'a str)],
        basic: Option<(&'a str, &'a str)>,
    },
}

/// The host of `url`, for messages.
pub(crate) fn host_of(url: &str) -> String {
    HttpUrl::parse(url, SchemeCase::Lower)
        .map_or_else(|_| "?".to_owned(), |u| u.url.host.url_form())
}

fn connector(ca_pem: Option<&str>) -> Result<tokio_rustls::TlsConnector, String> {
    use rustls_pki_types::pem::PemObject;
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    if let Some(pem) = ca_pem.filter(|p| !p.trim().is_empty()) {
        for c in rustls_pki_types::CertificateDer::pem_slice_iter(pem.as_bytes()) {
            let c = c.map_err(|e| format!("ca_pem: {e}"))?;
            roots.add(c).map_err(|e| format!("ca_pem: {e}"))?;
        }
    }
    let mut cfg = rustls::ClientConfig::builder_with_provider(Arc::new(wyrm_core::tls::provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("tls: {e}"))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(tokio_rustls::TlsConnector::from(Arc::new(cfg)))
}

async fn exchange<IO>(io: IO, host: &str, target: &str, send: &Send<'_>) -> Result<Answer, String>
where
    IO: AsyncRead + AsyncWrite + Unpin + std::marker::Send + 'static,
{
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(io))
        .await
        .map_err(|e| format!("http: {e}"))?;
    let conn = tokio::spawn(async move {
        if let Err(e) = conn.await {
            tracing::debug!(error = %e, "sign-in: the connection to the IdP ended");
        }
    });
    let req = hyper::Request::builder()
        .uri(target)
        .header(hyper::header::HOST, host)
        .header(hyper::header::USER_AGENT, "wyrm-gateway")
        .header(hyper::header::ACCEPT, "application/json");
    let req = match send {
        Send::Get => req.method(hyper::Method::GET).body(Full::new(Bytes::new())),
        Send::Form { fields, basic } => {
            let body = serde_urlencoded::to_string(fields).map_err(|e| format!("form: {e}"))?;
            let mut req = req.method(hyper::Method::POST).header(
                hyper::header::CONTENT_TYPE,
                "application/x-www-form-urlencoded",
            );
            if let Some((id, secret)) = basic {
                use base64::Engine;
                // RFC 6749 §2.3.1: both parts form-encoded, then Basic
                let pair = format!(
                    "{}:{}",
                    wyrm_core::weburl::percent_encode(id),
                    wyrm_core::weburl::percent_encode(secret)
                );
                let v = format!(
                    "Basic {}",
                    base64::engine::general_purpose::STANDARD.encode(pair)
                );
                req = req.header(hyper::header::AUTHORIZATION, v);
            }
            req.body(Full::new(Bytes::from(body)))
        }
    }
    .map_err(|e| format!("request: {e}"))?;
    let resp = sender
        .send_request(req)
        .await
        .map_err(|e| format!("http: {e}"))?;
    let status = resp.status().as_u16();
    let body = Limited::new(resp.into_body(), MAX_BODY)
        .collect()
        .await
        .map_err(|e| format!("body: {e}"))?
        .to_bytes();
    conn.abort();
    Ok(Answer {
        status,
        json: serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null),
    })
}

async fn call_inner(
    url: &str,
    ca_pem: Option<&str>,
    send: &Send<'_>,
) -> Result<Answer, Unreachable> {
    let u = HttpUrl::parse(url, SchemeCase::Lower).map_err(|e| Unreachable {
        host: "?".into(),
        why: format!("url: {e}"),
    })?;
    let host = u.url.host.url_form();
    let fail = |why: String| Unreachable {
        host: host.clone(),
        why,
    };
    if !u.tls && !super::store::loopback(&host) {
        return Err(fail("plain http only to a loopback address".into()));
    }
    let target = u.url.target();
    let connect_to = (u.url.host.text(), u.port);
    let tcp = TcpStream::connect(connect_to)
        .await
        .map_err(|e| fail(format!("connect: {e}")))?;
    let host_header = if u.url.port.is_some() {
        format!("{host}:{}", u.port)
    } else {
        host.clone()
    };
    if !u.tls {
        return exchange(tcp, &host_header, &target, send)
            .await
            .map_err(fail);
    }
    let name =
        ServerName::try_from(u.url.host.text()).map_err(|e| fail(format!("server name: {e}")))?;
    let tls = connector(ca_pem)
        .map_err(&fail)?
        .connect(name, tcp)
        .await
        .map_err(|e| fail(format!("tls: {e}")))?;
    exchange(tls, &host_header, &target, send)
        .await
        .map_err(fail)
}

/// One request to `url` within [`TIMEOUT`].
pub(crate) async fn call(
    url: &str,
    ca_pem: Option<&str>,
    send: Send<'_>,
) -> Result<Answer, Unreachable> {
    match tokio::time::timeout(TIMEOUT, call_inner(url, ca_pem, &send)).await {
        Ok(r) => r,
        Err(_) => Err(Unreachable {
            host: host_of(url),
            why: format!("no answer in {} s", TIMEOUT.as_secs()),
        }),
    }
}
