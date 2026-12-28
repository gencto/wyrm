//! Minimal Anthropic Messages API client (`POST /v1/messages`, tool use).
//!
//! Raw HTTP/1.1 over `tokio-rustls` with the ring provider (never aws-lc),
//! roots from `webpki-roots`. One connection per request: planning makes a
//! handful of calls per task, so pooling buys nothing.
//!
//! The credential comes from the link's `SecretStore`: an API key, sent in
//! the `x-api-key` header, or an OAuth access token (`sk-ant-oat…`, as
//! `ant auth print-credentials --access-token` prints it), sent as
//! `Authorization: Bearer` with the OAuth beta. It never appears in errors,
//! logs or the tree. An access token is short-lived and is not refreshed
//! here: when it runs out the API answers 401 and the secret is set again.

use crate::error::{BaseError, ClientError};
use bytes::Bytes;
use http_body_util::Full;
use serde_json::Value as Json;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use wyrm_core::weburl::{HttpUrl, SchemeCase};
use wyrm_net::dial::{dial, Dial, Reach};
use wyrm_net::http::{exchange, ExchangeError};
use wyrm_net::tls::{client_config, public_roots, ClientConfig};
use zeroize::Zeroizing;

/// Boxed future of one Messages API call.
pub type LlmFuture<'a> = Pin<Box<dyn Future<Output = Result<Json, String>> + Send + 'a>>;

/// A Messages API backend. `body` is the request JSON; the result is the
/// response JSON (`content`, `stop_reason`, `usage`). Tests use a scripted
/// fake; production uses [`AnthropicClient`].
pub trait LlmClient: Send + Sync + 'static {
    fn messages(&self, body: Json) -> LlmFuture<'_>;
}

/// Most bytes read from one response body.
const MAX_RESPONSE: usize = 8 << 20;
pub const API_VERSION: &str = "2023-06-01";
/// Beta of the `fallbacks: "default"` form (server-side refusal fallback).
pub const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
/// Beta a request with an OAuth access token carries.
pub const OAUTH_BETA: &str = "oauth-2025-04-20";
/// How an OAuth access token starts; anything else is an API key.
const OAUTH_PREFIX: &str = "sk-ant-oat";

/// The headers that carry the credential and the betas of one request:
/// `(credential header, its value, anthropic-beta)`.
fn auth_headers(
    credential: &str,
    fallbacks: bool,
) -> (&'static str, Zeroizing<String>, Option<String>) {
    let oauth = credential.starts_with(OAUTH_PREFIX);
    let betas: Vec<&str> = [(oauth, OAUTH_BETA), (fallbacks, FALLBACK_BETA)]
        .into_iter()
        .filter_map(|(on, beta)| on.then_some(beta))
        .collect();
    let beta = (!betas.is_empty()).then(|| betas.join(","));
    if oauth {
        (
            "authorization",
            Zeroizing::new(format!("Bearer {credential}")),
            beta,
        )
    } else {
        ("x-api-key", Zeroizing::new(credential.to_owned()), beta)
    }
}

/// No `Debug`: holds the API key.
pub struct AnthropicClient {
    api_key: Zeroizing<String>,
    host: String,
    port: u16,
    path: String,
    /// `None`: plain HTTP to this host's loopback.
    tls: Option<Arc<ClientConfig>>,
    timeout: Duration,
    fallbacks: bool,
}

/// Where the Messages API is: host, port, path of the call, and whether TLS covers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub host: String,
    pub port: u16,
    pub path: String,
    pub tls: bool,
}

/// `true` for a host written as a loopback address: `localhost` or `127.x.y.z`.
fn loopback_name(host: &str) -> bool {
    host == "localhost"
        || host
            .parse::<std::net::Ipv4Addr>()
            .is_ok_and(|a| a.is_loopback())
}

/// The endpoint of `api_base`: `https://` to any host, or `http://` to a loopback host only
/// (a model server on the broker's own host). The credential never crosses a network in the
/// clear.
pub fn parse_endpoint(base: &str) -> Result<Endpoint, BaseError> {
    let Ok(u) = HttpUrl::parse(base.trim(), SchemeCase::Lower) else {
        return Err(BaseError::Scheme);
    };
    if u.url.host.is_ipv6() || u.url.query.is_some() || u.url.fragment.is_some() {
        return Err(BaseError::Host);
    }
    let host = u.url.host.text();
    if !u.tls && !loopback_name(&host) {
        return Err(BaseError::Plain);
    }
    let prefix = u.url.path.trim_end_matches('/');
    Ok(Endpoint {
        host,
        port: u.port,
        path: format!("{prefix}/v1/messages"),
        tls: u.tls,
    })
}

/// The `https://` form of [`parse_endpoint`] as `(host, port, path)`.
pub fn parse_base(base: &str) -> Result<(String, u16, String), BaseError> {
    let e = parse_endpoint(base)?;
    if !e.tls {
        return Err(BaseError::Scheme);
    }
    Ok((e.host, e.port, e.path))
}

impl AnthropicClient {
    pub fn new(
        api_key: Zeroizing<String>,
        api_base: &str,
        timeout: Duration,
        fallbacks: bool,
    ) -> Result<Self, ClientError> {
        let Endpoint {
            host,
            port,
            path,
            tls: over_tls,
        } = parse_endpoint(api_base)?;
        let tls = if over_tls {
            Some(client_config(public_roots().into(), None, true)?)
        } else {
            None
        };
        Ok(Self {
            api_key,
            host,
            port,
            path,
            tls,
            timeout,
            fallbacks,
        })
    }

    async fn post(&self, mut body: Json) -> Result<Json, String> {
        if self.fallbacks {
            if let Json::Object(o) = &mut body {
                o.insert("fallbacks".into(), "default".into());
            }
        }
        let bytes = serde_json::to_vec(&body).map_err(|e| e.to_string())?;
        // never link-local or metadata addresses (review AI-3)
        let io = dial(&Dial {
            host: &self.host,
            port: self.port,
            at: &self.host,
            tls: self.tls.as_ref(),
            reach: Reach::Link,
        })
        .await
        .map_err(|e| e.to_string())?;
        // a name that resolved elsewhere than this host gets no credential in the clear
        if self.tls.is_none() && !io.tcp().peer_addr().is_ok_and(|a| a.ip().is_loopback()) {
            return Err(format!("{} is not this host: no plain HTTP", self.host));
        }
        let (name, value, beta) = auth_headers(self.api_key.as_str(), self.fallbacks);
        let mut credential = hyper::header::HeaderValue::from_str(value.as_str())
            .map_err(|_| "the API credential is not a header value".to_owned())?;
        credential.set_sensitive(true);
        let mut req = hyper::Request::post(self.path.as_str())
            .header(hyper::header::HOST, self.host.as_str())
            .header(hyper::header::CONTENT_TYPE, "application/json")
            .header("anthropic-version", API_VERSION)
            .header(name, credential);
        if let Some(beta) = beta {
            req = req.header("anthropic-beta", beta);
        }
        let req = req
            .body(Full::new(Bytes::from(bytes)))
            .map_err(|_| "build request".to_owned())?;
        let (parts, body) = exchange(io, req, MAX_RESPONSE).await.map_err(|e| match e {
            ExchangeError::Http(e) => format!("http: {e}"),
            ExchangeError::Body(e) => format!("read body: {e}"),
        })?;
        let status = parts.status;
        let json: Json = serde_json::from_slice(&body)
            .map_err(|_| format!("HTTP {status}: response is not JSON"))?;
        if !status.is_success() {
            return Err(format!(
                "HTTP {}: {}",
                status.as_u16(),
                crate::decode::ApiError::of(&json)
            ));
        }
        Ok(json)
    }
}

impl LlmClient for AnthropicClient {
    fn messages(&self, body: Json) -> LlmFuture<'_> {
        Box::pin(async move {
            tokio::time::timeout(self.timeout, self.post(body))
                .await
                .map_err(|_| format!("LLM request timed out after {:?}", self.timeout))?
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parser before review S4, kept to compare.
    fn old_parse_base(base: &str) -> Result<(String, u16, String), String> {
        let rest = base
            .trim()
            .strip_prefix("https://")
            .ok_or("api_base must start with https://")?;
        let (authority, prefix) = match rest.find('/') {
            Some(i) => (&rest[..i], rest[i..].trim_end_matches('/')),
            None => (rest, ""),
        };
        let (host, port) = match authority.rsplit_once(':') {
            Some((h, p)) => (
                h,
                p.parse::<u16>()
                    .map_err(|_| "api_base: bad port".to_owned())?,
            ),
            None => (authority, 443),
        };
        if host.is_empty() || host.contains(['@', '[', ']', ' ']) {
            return Err("api_base: bad host".into());
        }
        Ok((host.to_owned(), port, format!("{prefix}/v1/messages")))
    }

    /// Review S4: every base the old parser took parses the same; what it refused stays
    /// refused.
    #[test]
    fn base_urls_parse_as_before() {
        for s in [
            "https://api.anthropic.com",
            "https://proxy.local:8443/llm/",
            " https://Proxy.Local/a/b ",
            "https://10.0.0.2:8443",
        ] {
            let (h, p, path) = old_parse_base(s).unwrap();
            assert_eq!(parse_base(s), Ok((h.to_ascii_lowercase(), p, path)), "{s}");
        }
        for s in [
            "http://api.anthropic.com",
            "https://user@host",
            "https://[::1]:8443",
            "https://",
            "https://h:99999",
            "https://h x",
        ] {
            assert!(old_parse_base(s).is_err(), "old took {s}");
            assert!(parse_base(s).is_err(), "{s}");
        }
        // refused now, taken before: a query (it went into the path), port 0
        for s in ["https://h/p?x=1", "https://h:0", "https://h/a b"] {
            assert!(parse_base(s).is_err(), "{s}");
        }
    }

    /// Plain HTTP reaches a model server on this host and no other.
    #[test]
    fn plain_http_is_loopback_only() {
        let local = parse_endpoint("http://127.0.0.1:11434").unwrap();
        assert_eq!(
            (
                local.host.as_str(),
                local.port,
                local.path.as_str(),
                local.tls
            ),
            ("127.0.0.1", 11434, "/v1/messages", false)
        );
        assert!(!parse_endpoint("http://localhost:8080/api").unwrap().tls);
        assert!(parse_endpoint("https://api.anthropic.com").unwrap().tls);
        for refused in [
            "http://api.anthropic.com",
            "http://192.168.1.10:11434",
            "http://localhost.example.com",
            "http://127.0.0.1.example.com",
            "http://0.0.0.0:11434",
        ] {
            assert!(
                matches!(parse_endpoint(refused), Err(BaseError::Plain)),
                "{refused}"
            );
        }
    }

    #[test]
    fn base_urls() {
        assert_eq!(
            parse_base("https://api.anthropic.com").unwrap(),
            ("api.anthropic.com".into(), 443, "/v1/messages".into())
        );
        assert_eq!(
            parse_base("https://proxy.local:8443/llm/").unwrap(),
            ("proxy.local".into(), 8443, "/llm/v1/messages".into())
        );
        assert!(parse_base("http://api.anthropic.com").is_err());
        assert!(parse_base("https://user@host").is_err());
    }

    #[test]
    fn an_api_key_and_an_oauth_token_go_in_their_own_headers() {
        let (name, value, beta) = auth_headers("sk-ant-api03-abc", true);
        assert_eq!((name, value.as_str()), ("x-api-key", "sk-ant-api03-abc"));
        assert_eq!(beta.as_deref(), Some(FALLBACK_BETA));
        let (name, value, beta) = auth_headers("sk-ant-api03-abc", false);
        assert_eq!(
            (name, value.as_str(), beta),
            ("x-api-key", "sk-ant-api03-abc", None)
        );

        let (name, value, beta) = auth_headers("sk-ant-oat01-xyz", true);
        assert_eq!(
            (name, value.as_str()),
            ("authorization", "Bearer sk-ant-oat01-xyz")
        );
        assert_eq!(
            beta.as_deref(),
            Some("oauth-2025-04-20,server-side-fallback-2026-07-01")
        );
        let (_, _, beta) = auth_headers("sk-ant-oat01-xyz", false);
        assert_eq!(beta.as_deref(), Some(OAUTH_BETA));
    }
}
