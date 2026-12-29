//! Downloads of link packages and repository indexes (ADR 0011): an HTTPS
//! GET with the `webpki-roots` store (ring provider, never aws-lc), at most
//! three redirects, a size limit and a time limit. Plain HTTP only to a
//! loopback address (a local mirror, tests).

use bytes::Bytes;
use http_body_util::{BodyExt as _, Empty};
use hyper::body::Incoming;
use hyper::{Response, StatusCode};
use std::io::{Seek as _, Write as _};
use std::time::Duration;
use wyrm_core::weburl::{HttpUrl, SchemeCase, Url, UrlError};
use wyrm_net::dial::{dial, Dial, DialError, Reach, Stream};
use wyrm_net::http::{read_body, BodyError, Conn};
use wyrm_net::tls::{client_config, public_roots};

const MAX_REDIRECTS: usize = 3;

/// Why a download gave no bytes. No variant holds the URL, its path or its
/// query (a query may hold a token): the host at most.
#[derive(Debug, thiserror::Error)]
pub enum FetchError {
    /// No scheme, or one that is not `https` (`http` to loopback).
    #[error("url: https:// only")]
    Scheme,
    /// A user or password in the URL; never repeated.
    #[error("url: no credentials in the URL")]
    Credentials,
    /// Anything else the URL parser refuses.
    #[error("url: {0}")]
    Url(#[source] UrlError),
    #[error("{host}: plain http only to a loopback address")]
    PlainHttp { host: String },
    #[error("{host}: no #fragment in the URL")]
    Fragment { host: String },
    /// The TLS client was not built.
    #[error("tls: {0}")]
    TlsConfig(#[source] rustls::Error),
    #[error("{0}")]
    Resolve(#[source] wyrm_net::outbound::ResolveError),
    #[error("connect {host}: {source}")]
    Connect {
        host: String,
        #[source]
        source: std::io::Error,
    },
    #[error("bad server name {host}")]
    ServerName {
        host: String,
        #[source]
        source: rustls_pki_types::InvalidDnsNameError,
    },
    /// The TLS handshake: the certificate, the protocol, the connection.
    #[error("tls {host}: {source}")]
    Tls {
        host: String,
        #[source]
        source: std::io::Error,
    },
    /// The HTTP handshake or the exchange of the request.
    #[error("http: {0}")]
    Http(#[source] hyper::Error),
    #[error("build request")]
    Request(#[source] hyper::http::Error),
    /// A redirect that names no place.
    #[error("HTTP {0} without a location")]
    NoLocation(hyper::StatusCode),
    /// An answer that is neither a success nor a redirect: its code.
    #[error("HTTP {0}")]
    Status(u16),
    /// The body is larger than the caller takes (`max` bytes).
    #[error("body: {source} (limit {} MiB)", .max >> 20)]
    TooLarge {
        max: usize,
        #[source]
        source: Box<http_body_util::LengthLimitError>,
    },
    /// The body did not arrive whole.
    #[error("body: {source} (limit {} MiB)", .max >> 20)]
    Body {
        max: usize,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    /// What [`resume`] writes to would be larger than the caller takes.
    #[error("body: more than {} MiB", .max >> 20)]
    TooLong { max: u64 },
    /// What came was not written.
    #[error("write: {0}")]
    Write(#[source] std::io::Error),
    #[error("more than {0} redirects")]
    Redirects(usize),
    /// The whole exchange took longer than the caller waits.
    #[error("{host}: no answer in {secs} s")]
    Timeout { host: String, secs: u64 },
}

#[derive(Debug, PartialEq)]
struct Target {
    tls: bool,
    host: String,
    port: u16,
    /// Path and query, `/` at least.
    path: String,
}

fn loopback(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "[::1]")
}

/// `https://` (or `http://` to loopback) `host[:port][/path][?query]`, read by
/// [`wyrm_core::weburl`]. The message names the host at most, never the URL.
fn parse(url: &str) -> Result<Target, FetchError> {
    let u = HttpUrl::parse(url, SchemeCase::Lower).map_err(|e| match e {
        UrlError::NoScheme | UrlError::Scheme => FetchError::Scheme,
        UrlError::Credentials => FetchError::Credentials,
        e => FetchError::Url(e),
    })?;
    let host = u.url.host.url_form();
    if !u.tls && !loopback(&host) {
        return Err(FetchError::PlainHttp { host });
    }
    if u.url.fragment.is_some() {
        return Err(FetchError::Fragment { host });
    }
    Ok(Target {
        tls: u.tls,
        port: u.port,
        path: u.url.target(),
        host,
    })
}

/// `location` of a redirect, absolute or an absolute path on `t`'s host.
fn redirect(t: &Target, location: &str) -> String {
    if !matches!(Url::parse(location), Err(UrlError::NoScheme)) {
        // a URL (or a malformed one, which `parse` then refuses)
        return location.to_owned();
    }
    let scheme = if t.tls { "https" } else { "http" };
    format!("{scheme}://{}:{}{location}", t.host, t.port)
}

enum Answer {
    /// A success. The connection lives as long as its body is read.
    Is(Box<(Conn<Empty<Bytes>>, Response<Incoming>)>),
    Redirect(String),
}

impl From<DialError> for FetchError {
    fn from(e: DialError) -> Self {
        match e {
            DialError::Connect { at: host, source } => Self::Connect { host, source },
            DialError::ServerName { host, source } => Self::ServerName { host, source },
            DialError::Tls { at: host, source } => Self::Tls { host, source },
            DialError::Resolve(e) => Self::Resolve(e),
        }
    }
}

/// The request; `from`: the body after that many bytes.
async fn exchange(io: Stream, t: &Target, from: u64) -> Result<Answer, FetchError> {
    let mut conn = Conn::new(io).await.map_err(FetchError::Http)?;
    let mut req = hyper::Request::get(t.path.as_str())
        .header(hyper::header::HOST, t.host.as_str())
        .header(hyper::header::USER_AGENT, "wyrmd");
    if from > 0 {
        req = req.header(hyper::header::RANGE, format!("bytes={from}-"));
    }
    let req = req
        .body(Empty::<Bytes>::new())
        .map_err(FetchError::Request)?;
    let resp = conn.send(req).await.map_err(FetchError::Http)?;
    let status = resp.status();
    if status.is_redirection() {
        let loc = resp
            .headers()
            .get(hyper::header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .ok_or(FetchError::NoLocation(status))?;
        return Ok(Answer::Redirect(redirect(t, loc)));
    }
    if !status.is_success() {
        return Err(FetchError::Status(status.as_u16()));
    }
    Ok(Answer::Is(Box::new((conn, resp))))
}

/// The answer at `url`, redirects followed.
async fn open(
    url: &str,
    from: u64,
) -> Result<(Conn<Empty<Bytes>>, Response<Incoming>), FetchError> {
    let mut url = url.trim().to_owned();
    let public = client_config(public_roots().into(), None, true).map_err(FetchError::TlsConfig)?;
    for _ in 0..=MAX_REDIRECTS {
        let t = parse(&url)?;
        let io = dial(&Dial {
            host: &t.host,
            port: t.port,
            at: &t.host,
            tls: t.tls.then_some(&public),
            reach: Reach::Any,
        })
        .await?;
        match exchange(io, &t, from).await? {
            Answer::Is(open) => return Ok(*open),
            Answer::Redirect(next) => url = next,
        }
    }
    Err(FetchError::Redirects(MAX_REDIRECTS))
}

async fn get_inner(url: &str, max: usize) -> Result<Vec<u8>, FetchError> {
    let (_conn, resp) = open(url, 0).await?;
    match read_body(resp.into_body(), max).await {
        Ok(body) => Ok(body.to_vec()),
        Err(BodyError::TooLarge(source)) => Err(FetchError::TooLarge { max, source }),
        Err(BodyError::Broken(source)) => Err(FetchError::Body { max, source }),
    }
}

/// GET `url` into `part`, after the bytes it holds already: an earlier call that was cut off
/// goes on, where the server answers a range. At most `max` bytes in all; it ends when
/// nothing comes for `idle`. What came stays in the file; the caller checks what it is.
pub async fn resume(
    url: &str,
    part: &mut std::fs::File,
    max: u64,
    idle: Duration,
) -> Result<(), FetchError> {
    // the message names the host, never the URL (a query may hold a token)
    let host = parse(url.trim()).map(|t| t.host).unwrap_or_default();
    let silent = |_: tokio::time::error::Elapsed| FetchError::Timeout {
        host: host.clone(),
        secs: idle.as_secs(),
    };
    let from = part
        .seek(std::io::SeekFrom::End(0))
        .map_err(FetchError::Write)?;
    let opened = tokio::time::timeout(idle, open(url, from))
        .await
        .map_err(silent)?;
    let (_conn, resp) = match opened {
        // nothing comes after what is here
        Err(FetchError::Status(416)) if from > 0 => return Ok(()),
        r => r?,
    };
    let mut len = from;
    if from > 0 && !goes_on(&resp, from) {
        // the whole body once more
        part.set_len(0).map_err(FetchError::Write)?;
        part.rewind().map_err(FetchError::Write)?;
        len = 0;
    }
    let mut body = resp.into_body();
    while let Some(frame) = tokio::time::timeout(idle, body.frame())
        .await
        .map_err(silent)?
    {
        let frame = frame.map_err(|e| FetchError::Body {
            max: usize::try_from(max).unwrap_or(usize::MAX),
            source: e.into(),
        })?;
        let Some(data) = frame.data_ref() else {
            continue;
        };
        len = len.saturating_add(data.len() as u64);
        if len > max {
            return Err(FetchError::TooLong { max });
        }
        part.write_all(data).map_err(FetchError::Write)?;
    }
    Ok(())
}

/// The body of `resp` starts at byte `from`.
fn goes_on(resp: &Response<Incoming>, from: u64) -> bool {
    resp.status() == StatusCode::PARTIAL_CONTENT
        && resp
            .headers()
            .get(hyper::header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.starts_with(&format!("bytes {from}-")))
}

/// GET `url` (https, or http to loopback), at most `max` bytes, within
/// `timeout` for the whole exchange (redirects included).
pub async fn get(url: &str, max: usize, timeout: Duration) -> Result<Vec<u8>, FetchError> {
    // the message names the host, never the URL (a query may hold a token)
    let host = parse(url.trim()).map(|t| t.host).unwrap_or_default();
    match tokio::time::timeout(timeout, get_inner(url, max)).await {
        Ok(got) => got,
        Err(tokio::time::error::Elapsed { .. }) => Err(FetchError::Timeout {
            host,
            secs: timeout.as_secs(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::{BodyExt, Limited};
    use rustls_pki_types::ServerName;

    /// The parser before review S4, kept to compare.
    fn old_parse(url: &str) -> Result<Target, String> {
        let (tls, rest) = if let Some(r) = url.strip_prefix("https://") {
            (true, r)
        } else if let Some(r) = url.strip_prefix("http://") {
            (false, r)
        } else {
            return Err("url: https:// only".into());
        };
        let (authority, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        if authority.contains('@') {
            // never echo it: the part before '@' may be a token
            return Err("url: no credentials in the URL".into());
        }
        let (host, port) = match authority.rsplit_once(':') {
            Some((h, p)) if !h.ends_with(']') || authority.starts_with('[') => {
                (h, p.parse::<u16>().map_err(|_| format!("{url}: bad port"))?)
            }
            _ => (authority, if tls { 443 } else { 80 }),
        };
        if host.is_empty() || host.contains([' ', '/', '\\']) {
            return Err(format!("{url}: bad host"));
        }
        if !tls && !loopback(host) {
            return Err(format!("{url}: plain http only to a loopback address"));
        }
        if path.contains(['\r', '\n', ' ']) {
            return Err(format!("{url}: bad path"));
        }
        Ok(Target {
            tls,
            host: host.to_owned(),
            port,
            path: path.to_owned(),
        })
    }

    /// `location` of a redirect, absolute or an absolute path on `t`'s host.
    fn old_redirect(t: &Target, location: &str) -> String {
        if location.starts_with("https://") || location.starts_with("http://") {
            return location.to_owned();
        }
        let scheme = if t.tls { "https" } else { "http" };
        format!("{scheme}://{}:{}{location}", t.host, t.port)
    }

    /// Review S4: every URL the old parser took parses the same, and a redirect goes to
    /// the same place; what it refused stays refused. No message repeats the URL.
    #[test]
    fn urls_parse_as_before() {
        for s in [
            "https://pkg.example:8443/a/b.zip?x=1",
            "https://h",
            "http://127.0.0.1:9/x",
            "http://localhost:8080/index.json",
            "http://[::1]:9/i.json",
            "https://github.com/acme/links/releases/download/v1/index.json",
        ] {
            assert_eq!(parse(s).ok(), old_parse(s).ok(), "{s}");
            let t = parse(s).unwrap();
            for loc in ["/b", "https://o/c", "http://127.0.0.1:1/d"] {
                assert_eq!(redirect(&t, loc), old_redirect(&t, loc), "{s} {loc}");
            }
        }
        for s in [
            "ftp://h/x",
            "https://user:s3cret@h/x",
            "https://h:99999/x",
            "http://pkg.example/x",
            "https://h/a b",
            "https://h/a\r\nx",
            "HTTPS://h/x",
            "https://",
        ] {
            assert!(old_parse(s).is_err(), "old took {s}");
            // neither the text nor the value itself (`Debug`, the source)
            let e = parse(s).unwrap_err();
            let e = format!("{e} {e:?} {:?}", std::error::Error::source(&e));
            assert!(!e.contains("s3cret") && !e.contains("/x"), "{s}: {e}");
        }
        assert!(matches!(parse("ftp://h/x"), Err(FetchError::Scheme)));
        assert!(matches!(parse("HTTPS://h/x"), Err(FetchError::Scheme)));
        assert!(matches!(
            parse("https://user:s3cret@h/x"),
            Err(FetchError::Credentials)
        ));
        assert!(matches!(
            parse("https://h:99999/x"),
            Err(FetchError::Url(UrlError::Port))
        ));
        assert!(matches!(
            parse("http://pkg.example/x"),
            Err(FetchError::PlainHttp { host }) if host == "pkg.example"
        ));
        assert!(matches!(
            parse("https://h/x#f"),
            Err(FetchError::Fragment { host }) if host == "h"
        ));
        // refused now, taken before: a fragment (it went into the request line), port 0,
        // a garbled host
        for s in [
            "https://h/x#f",
            "https://h:0/",
            "https://h%41/",
            "https://a b/",
        ] {
            assert!(parse(s).is_err(), "{s}");
        }
        // a query right after the host was read into the host; now it is a query
        assert_eq!(old_parse("https://h?x=1").unwrap().host, "h?x=1");
        let t = parse("https://h?x=1").unwrap();
        assert_eq!((t.host.as_str(), t.path.as_str()), ("h", "/?x=1"));
    }

    /// Every refusal says what it said as text: these are the answers of
    /// `install_url`, `install_repo` and the broker's own update.
    #[test]
    fn refusals_read_as_before() {
        fn said(e: &FetchError, text: &str) {
            assert_eq!(e.to_string(), text);
        }
        type E = FetchError;
        let io = || std::io::Error::other("no");
        let host = || "h.example".to_owned();
        said(&E::Scheme, "url: https:// only");
        said(&E::Credentials, "url: no credentials in the URL");
        said(&E::Url(UrlError::Port), "url: bad port");
        said(
            &E::PlainHttp { host: host() },
            "h.example: plain http only to a loopback address",
        );
        said(
            &E::Fragment { host: host() },
            "h.example: no #fragment in the URL",
        );
        said(
            &E::TlsConfig(rustls::Error::HandshakeNotComplete),
            "tls: handshake not complete",
        );
        said(
            &E::Connect {
                host: host(),
                source: io(),
            },
            "connect h.example: no",
        );
        let name = ServerName::try_from("a b".to_owned()).unwrap_err();
        said(
            &E::ServerName {
                host: "a b".into(),
                source: name,
            },
            "bad server name a b",
        );
        said(
            &E::Tls {
                host: host(),
                source: io(),
            },
            "tls h.example: no",
        );
        let request = hyper::Request::get("a b").body(()).unwrap_err();
        said(&E::Request(request), "build request");
        said(
            &E::NoLocation(hyper::StatusCode::FOUND),
            "HTTP 302 Found without a location",
        );
        said(&E::Status(404), "HTTP 404");
        // the limit's own error is made only by reading past a limit
        let over = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(
                Limited::new(http_body_util::Full::new(Bytes::from_static(b"xx")), 1).collect(),
            )
            .unwrap_err()
            .downcast::<http_body_util::LengthLimitError>()
            .unwrap();
        said(
            &E::TooLarge {
                max: 64 << 20,
                source: over,
            },
            "body: length limit exceeded (limit 64 MiB)",
        );
        said(
            &E::Body {
                max: 3 << 20,
                source: "no".into(),
            },
            "body: no (limit 3 MiB)",
        );
        said(&E::TooLong { max: 64 << 20 }, "body: more than 64 MiB");
        said(&E::Write(io()), "write: no");
        said(&E::Redirects(MAX_REDIRECTS), "more than 3 redirects");
        said(
            &E::Timeout {
                host: host(),
                secs: 15,
            },
            "h.example: no answer in 15 s",
        );
    }

    /// A body that was cut off goes on after what came, with one request of the rest; a
    /// server that knows no ranges sends all of it again.
    #[tokio::test]
    async fn a_cut_off_body_goes_on() {
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        let whole = b"0123456789";
        for ranges in [true, false] {
            let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}/x", l.local_addr().unwrap());
            let server = tokio::spawn(async move {
                let mut asked = Vec::new();
                for n in 0..3 {
                    let (mut s, _) = l.accept().await.unwrap();
                    let mut head = Vec::new();
                    while !head.ends_with(b"\r\n\r\n") {
                        head.push(s.read_u8().await.unwrap());
                    }
                    let head = String::from_utf8(head).unwrap().to_lowercase();
                    let range = head
                        .lines()
                        .find_map(|l| l.strip_prefix("range: "))
                        .map(str::to_owned);
                    let answer = match (&range, n) {
                        // four bytes of ten, then the connection ends
                        (_, 0) => "HTTP/1.1 200 OK\r\ncontent-length: 10\r\n\r\n0123".to_owned(),
                        (Some(_), 1) if ranges => {
                            "HTTP/1.1 206 Partial Content\r\ncontent-length: 6\r\n\
                             content-range: bytes 4-9/10\r\n\r\n456789"
                                .to_owned()
                        }
                        (Some(_), 2) if ranges => {
                            "HTTP/1.1 416 Range Not Satisfiable\r\ncontent-length: 0\r\n\r\n"
                                .to_owned()
                        }
                        _ => "HTTP/1.1 200 OK\r\ncontent-length: 10\r\n\r\n0123456789".to_owned(),
                    };
                    s.write_all(answer.as_bytes()).await.unwrap();
                    asked.push(range);
                }
                asked
            });
            let path =
                std::env::temp_dir().join(format!("wyrm-resume-{ranges}-{}", std::process::id()));
            wyrm_core::files::discard(&path);
            let mut part = std::fs::File::options()
                .create(true)
                .append(true)
                .open(&path)
                .unwrap();
            let idle = Duration::from_secs(10);
            let cut = resume(&url, &mut part, 100, idle).await;
            assert!(matches!(cut, Err(FetchError::Body { .. })), "{cut:?}");
            assert_eq!(std::fs::read(&path).unwrap(), b"0123");
            // the second goes on, the third finds it whole
            for _ in 0..2 {
                resume(&url, &mut part, 100, idle).await.unwrap();
                assert_eq!(std::fs::read(&path).unwrap(), whole);
            }
            let asked = server.await.unwrap();
            let want = [
                None,
                Some("bytes=4-".to_owned()),
                Some("bytes=10-".to_owned()),
            ];
            assert_eq!(asked, want);
            wyrm_core::files::discard(&path);
        }
    }

    /// One answer of a server on loopback for every request.
    async fn serve(answer: &'static str) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    let mut b = [0u8; 1];
                    if s.read(&mut b).await.unwrap_or(0) == 0 {
                        break;
                    }
                    head.push(b[0]);
                }
                if answer.is_empty() {
                    // holds the connection and says nothing
                    tokio::time::sleep(Duration::from_secs(30)).await;
                }
                s.write_all(answer.as_bytes()).await.unwrap();
            }
        });
        format!("http://127.0.0.1:{port}/x?token=s3cret")
    }

    /// What a server answers is told apart by type, and no refusal holds
    /// the path or the query of the URL.
    #[tokio::test]
    async fn answers_are_told_apart() {
        let t = Duration::from_secs(5);
        let close = "Content-Length: 5\r\nConnection: close\r\n\r\nhello";
        type Is = fn(&FetchError) -> bool;
        let cases: [(&str, Is); 5] = [
            ("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n", |e| {
                matches!(e, FetchError::Status(404))
            }),
            ("HTTP/1.1 302 Found\r\nContent-Length: 0\r\n\r\n", |e| {
                matches!(e, FetchError::NoLocation(hyper::StatusCode::FOUND))
            }),
            (
                "HTTP/1.1 302 Found\r\nLocation: /x\r\nContent-Length: 0\r\n\r\n",
                |e| matches!(e, FetchError::Redirects(3)),
            ),
            (
                "HTTP/1.1 302 Found\r\nLocation: https://u:s3cret@h/x\r\nContent-Length: 0\r\n\r\n",
                |e| matches!(e, FetchError::Credentials),
            ),
            ("this is no http\r\n\r\n", |e| {
                matches!(e, FetchError::Http(_))
            }),
        ];
        for (answer, is) in cases {
            let e = get(&serve(answer).await, 1 << 20, t).await.unwrap_err();
            assert!(is(&e), "{answer}: {e:?}");
            let shown = format!("{e} {e:?}");
            assert!(
                !shown.contains("s3cret") && !shown.contains("/x"),
                "{shown}"
            );
        }
        let ok = format!("HTTP/1.1 200 OK\r\n{close}");
        let url = serve(Box::leak(ok.into_boxed_str())).await;
        assert_eq!(get(&url, 5, t).await.unwrap(), b"hello");
        // one byte more than the caller takes
        let e = get(&url, 4, t).await.unwrap_err();
        assert!(matches!(e, FetchError::TooLarge { max: 4, .. }), "{e:?}");
        // a server that never answers
        let e = get(&serve("").await, 5, Duration::from_millis(200))
            .await
            .unwrap_err();
        assert!(
            matches!(&e, FetchError::Timeout { host, secs: 0 } if host == "127.0.0.1"),
            "{e:?}"
        );
    }

    #[test]
    fn urls() {
        let t = parse("https://pkg.example:8443/a/b.zip?x=1").unwrap();
        assert_eq!(
            t,
            Target {
                tls: true,
                host: "pkg.example".into(),
                port: 8443,
                path: "/a/b.zip?x=1".into()
            }
        );
        assert_eq!(parse("https://h").unwrap().path, "/");
        assert_eq!(parse("https://h").unwrap().port, 443);
        assert!(parse("http://127.0.0.1:9/x").is_ok());
        assert!(
            parse("http://pkg.example/x").is_err(),
            "plain http off loopback"
        );
        assert!(parse("ftp://h/x").is_err());
        let err = parse("https://user:s3cret@h/x").unwrap_err();
        let err = format!("{err} {err:?}");
        assert!(!err.contains("s3cret"), "{err}");
        assert!(parse("https://h:99999/x").is_err());
        let t = parse("http://127.0.0.1:9/a").unwrap();
        assert_eq!(redirect(&t, "/b"), "http://127.0.0.1:9/b");
        assert_eq!(redirect(&t, "https://o/c"), "https://o/c");
    }
}
