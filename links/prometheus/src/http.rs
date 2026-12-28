//! One scrape: `GET <url>` over HTTP/1.1 (`hyper` 1), optionally TLS
//! (`tokio-rustls`, ring provider; never aws-lc or native-tls).
//!
//! Every scrape opens its own connection and drops it after the body: a
//! reply that comes after a timeout dies with its connection and can never
//! be taken for a later scrape. The whole scrape (connect, TLS, headers,
//! body) is bounded by the connection's timeout; the body by `max_body`
//! bytes on the wire and again after gzip decoding ([`Fetched::decode`],
//! which the caller runs on a blocking thread).

use bytes::Bytes;
use http_body_util::Empty;
use hyper::header::{HeaderName, HeaderValue};
use std::io::Read;
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use wyrm_core::weburl::{HttpUrl, SchemeCase, UrlError};
use wyrm_link_sdk::Secret;
use wyrm_net::dial::{dial, Dial, Reach};
use wyrm_net::http::{self, BodyError as ReadError, Conn};
use wyrm_net::tls::{self, IdentityError, TrustError};

/// What the scrape asks for: OpenMetrics first, the text format next.
pub const ACCEPT: &str = "application/openmetrics-text;version=1.0.0;q=0.75,\
                          text/plain;version=0.0.4;q=0.5,*/*;q=0.1";

wyrm_core::name_enum! {
    /// Headers the `headers` param may not set: credentials go in secret
    /// params, the rest belongs to the client.
    pub enum Reserved as "reserved header" without codec {
        Authorization => "authorization",
        ProxyAuthorization => "proxy-authorization",
        Cookie => "cookie",
        Host => "host",
        ContentLength => "content-length",
        TransferEncoding => "transfer-encoding",
        Connection => "connection",
        AcceptEncoding => "accept-encoding",
        Te => "te",
    }
}

/// A parsed `http(s)://host[:port][/path][?query]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Url {
    pub tls: bool,
    /// Without brackets for IPv6.
    pub host: String,
    pub port: u16,
    /// `host[:port]` as given (the `Host` header).
    pub authority: String,
    /// `/path?query` (at least `/`).
    pub target: String,
}

/// Why a scrape URL is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UrlRefused {
    #[error("must start with http:// or https://")]
    Scheme,
    #[error("no user info in the url: use username/password")]
    Credentials,
    #[error("bad IPv6 address")]
    Ipv6,
    #[error("bad port")]
    Port,
    #[error("spaces, control or non-ASCII characters in the url")]
    Chars,
    #[error("bad host")]
    Host,
}

/// Why the `headers` param is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum HeaderError {
    #[error("one `Name: value` per line")]
    NoColon,
    #[error("bad header name {0:?}")]
    Name(String),
    #[error(
        "header {0} is not allowed here (credentials go in username/password or bearer_token)"
    )]
    Reserved(HeaderName),
    #[error("header {0}: bad value")]
    Value(HeaderName),
    #[error("at most 32 headers")]
    TooMany,
}

/// Why there is no TLS client. The texts never show key material.
#[derive(Debug, thiserror::Error)]
pub enum TlsError {
    #[error("{0}")]
    Trust(#[from] TrustError),
    #[error("{0}")]
    Identity(#[from] IdentityError),
    #[error("tls: {0}")]
    Config(#[source] rustls::Error),
    #[error("cert_pem/key_pem: {0}")]
    Pair(#[source] rustls::Error),
}

/// Why a fetched body does not decode.
#[derive(Debug, thiserror::Error)]
pub enum BodyError {
    #[error("the scrape was cancelled")]
    Cancelled,
    #[error("gzip body: {0}")]
    Gzip(std::io::Error),
    #[error("the response body is over {0} bytes (max_body_mib)")]
    TooLarge(usize),
}

impl Url {
    pub fn parse(s: &str) -> Result<Self, UrlRefused> {
        let u = HttpUrl::parse(s.trim(), SchemeCase::Lower).map_err(|e| match e {
            UrlError::NoScheme | UrlError::Scheme => UrlRefused::Scheme,
            UrlError::Credentials => UrlRefused::Credentials,
            UrlError::Ipv6 | UrlError::Ipv6Address(_) => UrlRefused::Ipv6,
            UrlError::Port => UrlRefused::Port,
            UrlError::Chars => UrlRefused::Chars,
            UrlError::NoHost | UrlError::Host => UrlRefused::Host,
        })?;
        Ok(Self {
            tls: u.tls,
            host: u.url.host.text(),
            port: u.port,
            target: u.url.target(),
            authority: u.url.authority,
        })
    }

    pub fn is_loopback(&self) -> bool {
        self.host.eq_ignore_ascii_case("localhost")
            || self.host.parse::<IpAddr>().is_ok_and(|a| a.is_loopback())
    }
}

/// `Name: value` per line → validated headers.
pub fn parse_headers(text: &str) -> Result<Vec<(HeaderName, HeaderValue)>, HeaderError> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (n, v) = line.split_once(':').ok_or(HeaderError::NoColon)?;
        let name = HeaderName::from_bytes(n.trim().as_bytes()).map_err(
            |hyper::header::InvalidHeaderName { .. }| HeaderError::Name(n.trim().to_owned()),
        )?;
        if Reserved::from_name(name.as_str()).is_some() {
            return Err(HeaderError::Reserved(name));
        }
        let value = HeaderValue::from_str(v.trim())
            .map_err(|hyper::header::InvalidHeaderValue { .. }| HeaderError::Value(name.clone()))?;
        out.push((name, value));
    }
    if out.len() > 32 {
        return Err(HeaderError::TooMany);
    }
    Ok(out)
}

/// Client TLS: roots from `ca_pem` (else the system's), optional client
/// certificate, optional no-verify mode. Errors never show key material.
pub fn tls_config(
    ca_pem: &str,
    cert_pem: &str,
    key_pem: &Secret,
    insecure_skip_verify: bool,
) -> Result<Arc<tls::ClientConfig>, TlsError> {
    let trust = if insecure_skip_verify {
        tls::Trust::AnyCertificate
    } else {
        tls::Trust::Roots(tls::roots(ca_pem)?)
    };
    if cert_pem.trim().is_empty() {
        return tls::client_config(trust, None, true).map_err(TlsError::Config);
    }
    let own = tls::Identity::from_pem(cert_pem.as_bytes(), key_pem.expose())?;
    tls::client_config(trust, Some(own), true).map_err(TlsError::Pair)
}

/// Why a scrape failed.
#[derive(Debug, Clone, PartialEq)]
pub enum FetchError {
    /// Connect, TLS or I/O failure, or a broken response.
    Io(String),
    /// No complete response within the timeout.
    Timeout,
    /// A response with a non-2xx status.
    Status(u16, String),
    /// The body is over `max_body` (on the wire or decoded).
    TooLarge(String),
}

/// A scrape's body as it came on the wire (at most `max_body` bytes).
pub struct Fetched {
    pub body: Vec<u8>,
    /// `Content-Encoding: gzip` (decode with [`Fetched::decode`]).
    pub gzip: bool,
    pub content_type: String,
    /// From the request to the end of the body.
    pub rtt: Duration,
}

impl Fetched {
    /// The decoded body, at most `max_body` bytes. Blocking work in
    /// proportion to the body: run it off the async runtime. It reads 1 MiB
    /// at a time and stops once `cancel` is set. The error text names the
    /// param.
    pub fn decode(self, max_body: usize, cancel: &AtomicBool) -> Result<Vec<u8>, BodyError> {
        if !self.gzip {
            return Ok(self.body);
        }
        let mut out = Vec::new();
        let limit = max_body as u64 + 1;
        let mut gz = flate2::read::GzDecoder::new(&self.body[..]).take(limit);
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(BodyError::Cancelled);
            }
            let n = (&mut gz)
                .take(1 << 20)
                .read_to_end(&mut out)
                .map_err(BodyError::Gzip)?;
            if n == 0 {
                break;
            }
        }
        if out.len() > max_body {
            return Err(BodyError::TooLarge(max_body));
        }
        // `read_to_end` may leave up to twice the bytes allocated.
        out.shrink_to_fit();
        Ok(out)
    }
}

fn too_large(max_body: usize) -> String {
    BodyError::TooLarge(max_body).to_string()
}

/// The scrape client of one connection. No `Debug`: holds credentials.
pub struct Client {
    pub url: Url,
    tls: Option<Arc<tls::ClientConfig>>,
    headers: Vec<(HeaderName, HeaderValue)>,
    /// `Authorization` value (sensitive); built from secret params.
    auth: Option<HeaderValue>,
    gzip: bool,
    max_body: usize,
    timeout: Duration,
}

impl Client {
    #[allow(
        clippy::too_many_arguments,
        reason = "one argument per setting of the connection; built in one place"
    )]
    pub fn new(
        url: Url,
        tls: Option<Arc<tls::ClientConfig>>,
        headers: Vec<(HeaderName, HeaderValue)>,
        auth: Option<HeaderValue>,
        gzip: bool,
        max_body: usize,
        timeout: Duration,
    ) -> Self {
        Self {
            url,
            tls,
            headers,
            auth,
            gzip,
            max_body,
            timeout,
        }
    }

    pub fn timeout(&self) -> Duration {
        self.timeout
    }

    pub fn max_body(&self) -> usize {
        self.max_body
    }

    pub async fn fetch(&self) -> Result<Fetched, FetchError> {
        let started = Instant::now();
        let mut f = tokio::time::timeout(self.timeout, self.connect_and_get())
            .await
            .map_err(|tokio::time::error::Elapsed { .. }| FetchError::Timeout)??;
        f.rtt = started.elapsed();
        Ok(f)
    }

    async fn connect_and_get(&self) -> Result<Fetched, FetchError> {
        let io_err = |e: hyper::Error| FetchError::Io(format!("http: {e}"));
        let io = dial(&Dial {
            host: &self.url.host,
            port: self.url.port,
            at: &self.url.authority,
            tls: self.tls.as_ref(),
            reach: Reach::Link,
        })
        .await
        .map_err(|e| FetchError::Io(e.to_string()))?;
        let mut conn = Conn::new(io).await.map_err(io_err)?;
        let mut req = hyper::Request::get(self.url.target.as_str())
            .header(hyper::header::HOST, self.url.authority.as_str())
            .header(hyper::header::ACCEPT, ACCEPT)
            .header(
                hyper::header::USER_AGENT,
                concat!("wyrm-prometheus/", env!("CARGO_PKG_VERSION")),
            );
        if self.gzip {
            req = req.header(hyper::header::ACCEPT_ENCODING, "gzip");
        }
        if let Some(a) = &self.auth {
            req = req.header(hyper::header::AUTHORIZATION, a.clone());
        }
        for (n, v) in &self.headers {
            req = req.header(n, v);
        }
        let req = req
            .body(Empty::<Bytes>::new())
            .map_err(|e| FetchError::Io(format!("bad request: {e}")))?;
        let resp = conn.send(req).await.map_err(io_err)?;
        let status = resp.status();
        if !status.is_success() {
            return Err(FetchError::Status(
                status.as_u16(),
                status.canonical_reason().unwrap_or("").to_owned(),
            ));
        }
        let header = |n: hyper::header::HeaderName| {
            resp.headers()
                .get(n)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_ascii_lowercase()
        };
        let content_type = header(hyper::header::CONTENT_TYPE);
        let encoding = header(hyper::header::CONTENT_ENCODING);
        let gzip = match encoding.as_str() {
            "" | "identity" => false,
            "gzip" | "x-gzip" => true,
            other => {
                return Err(FetchError::Io(format!(
                    "unsupported content-encoding {other:?}"
                )))
            }
        };
        let too_large = || FetchError::TooLarge(too_large(self.max_body));
        let declared = http::declared_len(resp.headers()).unwrap_or(0);
        if declared > self.max_body as u64 {
            return Err(too_large());
        }
        let body = http::read_body(resp.into_body(), self.max_body)
            .await
            .map_err(|e| match e {
                ReadError::TooLarge(_) => too_large(),
                e => FetchError::Io(format!("http: {e}")),
            })?;
        Ok(Fetched {
            body: body.into(),
            gzip,
            content_type,
            rtt: Duration::ZERO,
        })
    }
}

/// `Basic base64(user:password)` or `Bearer token`, marked sensitive.
pub fn auth_header(username: &str, password: &Secret, bearer: &Secret) -> Option<HeaderValue> {
    use base64::Engine;
    let text = if !bearer.expose().is_empty() {
        let mut t = b"Bearer ".to_vec();
        t.extend_from_slice(bearer.expose());
        t
    } else if !username.is_empty() {
        let mut raw = username.as_bytes().to_vec();
        raw.push(b':');
        raw.extend_from_slice(password.expose());
        let mut t = b"Basic ".to_vec();
        t.extend_from_slice(
            base64::engine::general_purpose::STANDARD
                .encode(&raw)
                .as_bytes(),
        );
        raw.iter_mut().for_each(|b| *b = 0);
        t
    } else {
        return None;
    };
    let mut v = HeaderValue::from_bytes(&text).ok()?;
    v.set_sensitive(true);
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parser before review S4, kept to compare.
    fn old_parse(s: &str) -> Result<Url, String> {
        let s = s.trim();
        let (tls, rest) = if let Some(r) = s.strip_prefix("https://") {
            (true, r)
        } else if let Some(r) = s.strip_prefix("http://") {
            (false, r)
        } else {
            return Err("must start with http:// or https://".into());
        };
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let authority = &rest[..end];
        let mut target = rest[end..].to_owned();
        if let Some(i) = target.find('#') {
            target.truncate(i);
        }
        if !target.starts_with('/') {
            target.insert(0, '/');
        }
        if authority.contains('@') {
            return Err("no user info in the url: use username/password".into());
        }
        let (host, port) = if let Some(r) = authority.strip_prefix('[') {
            let close = r.find(']').ok_or("unclosed [ in the host")?;
            let host = &r[..close];
            host.parse::<std::net::Ipv6Addr>()
                .map_err(|_| "bad IPv6 address")?;
            let port = match &r[close + 1..] {
                "" => None,
                p => Some(p.strip_prefix(':').ok_or("bad port")?),
            };
            (host, port)
        } else {
            match authority.rsplit_once(':') {
                Some((h, p)) => (h, Some(p)),
                None => (authority, None),
            }
        };
        let port = match port {
            None => {
                if tls {
                    443
                } else {
                    80
                }
            }
            Some(p) => p.parse::<u16>().ok().filter(|p| *p > 0).ok_or("bad port")?,
        };
        if host.is_empty()
            || !host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b':'))
        {
            return Err("bad host".into());
        }
        if target.bytes().any(|b| b <= b' ' || b == 0x7f) {
            return Err("spaces or control characters in the path".into());
        }
        Ok(Url {
            tls,
            host: host.to_owned(),
            port,
            authority: authority.to_owned(),
            target,
        })
    }

    /// Review S4: every scrape URL the old parser took parses the same (the host in lower
    /// case now; the `Host` header stays as written); what it refused stays refused.
    #[test]
    fn urls_parse_as_before() {
        for s in [
            "http://host:9100/metrics",
            "https://example.org",
            "http://[::1]:8080/m?x=1#frag",
            "http://h?a=b",
            "https://Prom.Example:9090/federate?match[]=up",
            " http://10.0.0.1:9100/metrics ",
        ] {
            let mut old = old_parse(s).unwrap();
            old.host = old.host.to_ascii_lowercase();
            assert_eq!(Url::parse(s), Ok(old), "{s}");
        }
        for s in [
            "ftp://h",
            "http://u:p@h/",
            "http://[::1/",
            "http://[zz::1]/",
            "http://h:0/",
            "http://h:99999/",
            "http://h/a b",
            "http://",
            "HTTP://h/",
        ] {
            assert!(old_parse(s).is_err(), "old took {s}");
            assert!(Url::parse(s).is_err(), "{s}");
        }
        // refused now, taken before: raw non-ASCII or a backslash in the target, a sign
        for s in ["http://h/é", "http://h/a\\b", "http://h:+80/"] {
            assert!(Url::parse(s).is_err(), "{s}");
        }
    }

    #[test]
    fn urls() {
        let u = Url::parse("http://host:9100/metrics").unwrap();
        assert_eq!(
            (u.tls, u.host.as_str(), u.port, u.target.as_str()),
            (false, "host", 9100, "/metrics")
        );
        let u = Url::parse("https://example.org").unwrap();
        assert_eq!((u.tls, u.port, u.target.as_str()), (true, 443, "/"));
        let u = Url::parse("http://[::1]:8080/m?x=1#frag").unwrap();
        assert_eq!(
            (u.host.as_str(), u.port, u.target.as_str(), u.is_loopback()),
            ("::1", 8080, "/m?x=1", true)
        );
        assert_eq!(Url::parse("http://h?a=b").unwrap().target, "/?a=b");
        assert!(Url::parse("http://localhost/").unwrap().is_loopback());
        assert!(!Url::parse("http://10.0.0.1/").unwrap().is_loopback());
        for bad in [
            "ftp://h/",
            "h:9100",
            "http://user:pw@h/",
            "http://:80/",
            "http://h:0/",
            "http://h:99999/",
            "http://[::1/",
            "http://h/a b",
            "http://h p/",
        ] {
            assert!(Url::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn headers() {
        let h = parse_headers("X-Scope-OrgID: plant\n\n  X-Other:  a b \n").unwrap();
        assert_eq!(h.len(), 2);
        assert_eq!(h[1].1, "a b");
        assert!(parse_headers("Authorization: Bearer x").is_err());
        assert!(parse_headers("cookie: a=b").is_err());
        assert!(parse_headers("no colon").is_err());
        assert!(parse_headers("bad name: x").is_err());
    }

    #[test]
    fn authorization() {
        let none = Secret::new(Vec::new());
        assert!(auth_header("", &none, &none).is_none());
        let v = auth_header("user", &Secret::new("pass"), &none).unwrap();
        assert_eq!(v, "Basic dXNlcjpwYXNz");
        assert!(v.is_sensitive());
        let v = auth_header("", &none, &Secret::new("tok")).unwrap();
        assert_eq!(v, "Bearer tok");
    }
}
