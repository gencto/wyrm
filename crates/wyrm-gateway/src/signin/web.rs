//! The HTTP/1.1 exchange of the OIDC client (ADR 0060 §2): one request, one JSON answer,
//! over tokio-rustls with the ring provider (as `wyrm_admin::fetch`). HTTPS with the
//! public roots and the method's own CA; plain HTTP only to a loopback address (a test
//! IdP). No redirect is followed, the body is bounded and the whole exchange has one
//! time limit. Errors name the host, never the URL (a query may hold a code).
//!
//! Two more calls serve identity attributes (ADR 0061): a UserInfo GET with the access
//! token as a bearer, and a picture fetch (https only, no credentials, at most
//! [`super::attrs::MAX_IMAGE`] bytes, [`PICTURE_TIMEOUT`]).

use bytes::Bytes;
use http_body_util::Full;
use std::sync::Arc;
use std::time::Duration;
use wyrm_core::weburl::{HttpUrl, SchemeCase};
use wyrm_net::dial::{dial, Dial, DialError, Reach, Stream};
use wyrm_net::http::{read_body, BodyError, Conn};
use wyrm_net::tls;

/// Largest answer read (a JWKS of a large IdP is a few KiB).
const MAX_BODY: usize = 512 * 1024;
/// The whole exchange.
pub(crate) const TIMEOUT: Duration = Duration::from_secs(10);
/// The whole exchange of a picture fetch.
pub(crate) const PICTURE_TIMEOUT: Duration = Duration::from_secs(5);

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
    /// The media type of the body, lower case, without parameters.
    pub media: Option<String>,
    /// The `error` of the address a redirect names. It is read, never followed.
    pub redirect_error: Option<String>,
}

/// An answer as bytes.
struct Raw {
    status: u16,
    media: Option<String>,
    redirect_error: Option<String>,
    body: Bytes,
}

/// Why a body was not read: over its limit, or anything else.
enum BodyFail {
    TooLarge,
    Other(String),
}

pub(crate) enum Send<'a> {
    Get,
    /// A GET with `Authorization: Bearer` (UserInfo, ADR 0061 §2.3).
    Bearer(&'a str),
    /// `application/x-www-form-urlencoded`, with HTTP Basic credentials when given.
    Form {
        fields: &'a [(&'a str, &'a str)],
        basic: Option<(&'a str, &'a str)>,
    },
}

/// The `error` parameter of the address `location`.
fn error_param(location: &str) -> Option<String> {
    let query = location.split_once('?')?.1.split('#').next()?;
    serde_urlencoded::from_str::<Vec<(String, String)>>(query)
        .ok()?
        .into_iter()
        .find_map(|(k, v)| (k == "error").then_some(v))
}

/// The host of `url`, for messages.
pub(crate) fn host_of(url: &str) -> String {
    HttpUrl::parse(url, SchemeCase::Lower)
        .map_or_else(|_| "?".to_owned(), |u| u.url.host.url_form())
}

fn tls_config(ca_pem: Option<&str>) -> Result<Arc<tls::ClientConfig>, String> {
    let mut roots = tls::public_roots();
    tls::add_pem(&mut roots, ca_pem.unwrap_or_default().as_bytes())
        .map_err(|e| format!("ca_pem: {e}"))?;
    tls::client_config(roots.into(), None, true).map_err(|e| format!("tls: {e}"))
}

/// What one exchange asks for and reads.
struct Ask<'a> {
    accept: &'a str,
    max: usize,
}

async fn exchange(
    io: Stream,
    host: &str,
    target: &str,
    send: &Send<'_>,
    ask: &Ask<'_>,
) -> Result<Raw, BodyFail> {
    let other = |e: String| BodyFail::Other(e);
    let mut conn = Conn::new(io)
        .await
        .map_err(|e| other(format!("http: {e}")))?;
    let req = hyper::Request::builder()
        .uri(target)
        .header(hyper::header::HOST, host)
        .header(hyper::header::USER_AGENT, "wyrm-gateway")
        .header(hyper::header::ACCEPT, ask.accept);
    let req = match send {
        Send::Get => req.method(hyper::Method::GET).body(Full::new(Bytes::new())),
        Send::Bearer(token) => req
            .method(hyper::Method::GET)
            .header(hyper::header::AUTHORIZATION, format!("Bearer {token}"))
            .body(Full::new(Bytes::new())),
        Send::Form { fields, basic } => {
            let body =
                serde_urlencoded::to_string(fields).map_err(|e| other(format!("form: {e}")))?;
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
    .map_err(|e| other(format!("request: {e}")))?;
    let resp = conn
        .send(req)
        .await
        .map_err(|e| other(format!("http: {e}")))?;
    let status = resp.status().as_u16();
    let media = resp
        .headers()
        .get(hyper::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.split(';').next().unwrap_or(v).trim().to_ascii_lowercase());
    let redirect_error = resp
        .headers()
        .get(hyper::header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .and_then(error_param);
    let body = read_body(resp.into_body(), ask.max)
        .await
        .map_err(|e| match e {
            BodyError::TooLarge(_) => BodyFail::TooLarge,
            e => other(format!("body: {e}")),
        })?;
    Ok(Raw {
        status,
        media,
        redirect_error,
        body,
    })
}

/// A failed call: no answer, or an answer over its limit.
pub(crate) enum Failed {
    Unreachable(Unreachable),
    TooLarge,
}

impl From<Unreachable> for Failed {
    fn from(e: Unreachable) -> Self {
        Failed::Unreachable(e)
    }
}

async fn call_inner(
    url: &str,
    ca_pem: Option<&str>,
    send: &Send<'_>,
    ask: &Ask<'_>,
    https_only: bool,
) -> Result<Raw, Failed> {
    let u = HttpUrl::parse(url, SchemeCase::Lower).map_err(|e| Unreachable {
        host: "?".into(),
        why: format!("url: {e}"),
    })?;
    let host = u.url.host.url_form();
    let fail = |why: String| Unreachable {
        host: host.clone(),
        why,
    };
    if !u.tls && (https_only || !super::store::loopback(&host)) {
        return Err(fail("plain http only to a loopback address".into()).into());
    }
    let body_fail = |e: BodyFail| match e {
        BodyFail::TooLarge => Failed::TooLarge,
        BodyFail::Other(why) => Failed::Unreachable(fail(why)),
    };
    let target = u.url.target();
    let host_header = if u.url.port.is_some() {
        format!("{host}:{}", u.port)
    } else {
        host.clone()
    };
    let cfg = if u.tls {
        Some(tls_config(ca_pem).map_err(fail)?)
    } else {
        None
    };
    let io = dial(&Dial {
        host: &host,
        port: u.port,
        at: &host,
        tls: cfg.as_ref(),
        reach: Reach::Any,
    })
    .await
    // the host is named beside it
    .map_err(|e| {
        fail(match e {
            DialError::Connect { source, .. } => format!("connect: {source}"),
            DialError::Tls { source, .. } => format!("tls: {source}"),
            e => e.to_string(),
        })
    })?;
    exchange(io, &host_header, &target, send, ask)
        .await
        .map_err(body_fail)
}

async fn timed(
    url: &str,
    ca_pem: Option<&str>,
    send: &Send<'_>,
    ask: &Ask<'_>,
    https_only: bool,
    limit: Duration,
) -> Result<Raw, Failed> {
    match tokio::time::timeout(limit, call_inner(url, ca_pem, send, ask, https_only)).await {
        Ok(r) => r,
        Err(_) => Err(Failed::Unreachable(Unreachable {
            host: host_of(url),
            why: format!("no answer in {} s", limit.as_secs()),
        })),
    }
}

/// One request to `url` within [`TIMEOUT`], its answer read as JSON.
pub(crate) async fn call(
    url: &str,
    ca_pem: Option<&str>,
    send: Send<'_>,
) -> Result<Answer, Unreachable> {
    let ask = Ask {
        accept: "application/json",
        max: MAX_BODY,
    };
    match timed(url, ca_pem, &send, &ask, false, TIMEOUT).await {
        Ok(raw) => Ok(Answer {
            status: raw.status,
            json: serde_json::from_slice(&raw.body).unwrap_or(serde_json::Value::Null),
            media: raw.media,
            redirect_error: raw.redirect_error,
        }),
        Err(Failed::Unreachable(e)) => Err(e),
        Err(Failed::TooLarge) => Err(Unreachable {
            host: host_of(url),
            why: format!("the answer is over {} KiB", MAX_BODY / 1024),
        }),
    }
}

/// A picture (ADR 0061, owner decision 2026-12-08): https only, no credentials, no
/// redirect followed, at most `max` bytes within [`PICTURE_TIMEOUT`]. The status, the
/// media type and the bytes; the caller checks the bytes.
pub(crate) async fn picture(
    url: &str,
    ca_pem: Option<&str>,
    max: usize,
) -> Result<(u16, Vec<u8>), Failed> {
    let ask = Ask {
        accept: "image/jpeg, image/png, image/webp",
        max,
    };
    let raw = timed(url, ca_pem, &Send::Get, &ask, true, PICTURE_TIMEOUT).await?;
    Ok((raw.status, raw.body.to_vec()))
}
