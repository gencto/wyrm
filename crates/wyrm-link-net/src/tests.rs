use super::*;
use wyrm_core::{ActionMeta, NodeMeta, Sample, Status, Value};
use wyrm_link_api::{AppError, ConnId, Host, Level, ReqId, SubId, TimerId};

/// A host with one connection: it hands out `recv` and keeps `sent`.
#[derive(Default)]
struct Fake {
    /// What `tcp_recv` hands out, in order; then the connection is closed.
    recv: Vec<Vec<u8>>,
    sent: Vec<u8>,
}

fn none<T>(what: &str) -> Result<T, AppError> {
    Err(AppError::new(Status::NotSupported, what))
}

impl Host for Fake {
    fn declare_node(&mut self, _path: &str, _meta: NodeMeta) {}
    fn declare_action(&mut self, _path: &str, _name: &str, _action: ActionMeta) {}
    fn remove_node(&mut self, _path: &str) {}
    fn update(&mut self, _path: &str, _sample: Sample) {}
    fn now_us(&self) -> u64 {
        1
    }
    fn set_timer(&mut self, _after_ms: u64) -> Result<TimerId, AppError> {
        none("set_timer")
    }
    fn cancel_timer(&mut self, _t: TimerId) {}
    fn store_get(&self, _key: &str) -> Option<Vec<u8>> {
        None
    }
    fn store_put(&mut self, _key: &str, _value: &[u8]) -> Result<(), AppError> {
        none("store_put")
    }
    fn store_delete(&mut self, _key: &str) {}
    fn subscribe(&mut self, _key: &str) -> Result<SubId, AppError> {
        none("subscribe")
    }
    fn unsubscribe(&mut self, _sub: SubId) {}
    fn set(&mut self, _key: &str, _value: Value) -> Result<ReqId, AppError> {
        none("set")
    }
    fn invoke(&mut self, _k: &str, _a: &str, _r: Value) -> Result<ReqId, AppError> {
        none("invoke")
    }
    fn tcp_connect(&mut self, _a: &str, _p: u16, _t: u32) -> Result<ConnId, AppError> {
        none("tcp")
    }
    fn tcp_send(&mut self, _c: ConnId, d: &[u8]) -> Result<(), AppError> {
        self.sent.extend_from_slice(d);
        Ok(())
    }
    fn tcp_recv(&mut self, _c: ConnId, _m: u32, _t: u32) -> Result<Vec<u8>, AppError> {
        Ok(if self.recv.is_empty() {
            Vec::new()
        } else {
            self.recv.remove(0)
        })
    }
    fn tcp_close(&mut self, _c: ConnId) {}
    fn log(&mut self, _level: Level, _msg: &str) {}
}

fn old_plain(s: &str) -> bool {
    !s.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0)
}

/// The parser before review S4, kept to compare.
fn old_parse_url(url: &str) -> Result<(bool, String, u16, String), String> {
    let (tls, rest) = if let Some(r) = url.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("http://") {
        (false, r)
    } else {
        return Err("the URL must start with http:// or https://".into());
    };
    let (authority, base) = match rest.find('/') {
        Some(i) => (&rest[..i], rest[i..].trim_end_matches('/')),
        None => (rest, ""),
    };
    if authority.contains('@') {
        return Err("no credentials in the URL".into());
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.ends_with(']') || h.starts_with('[') => {
            (h, p.parse::<u16>().map_err(|_| format!("{url}: bad port"))?)
        }
        _ => (authority, if tls { 443 } else { 80 }),
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if host.is_empty() || !old_plain(base) || base.contains([' ', '?', '#']) {
        return Err(format!("{url}: bad host or path"));
    }
    Ok((tls, host.to_owned(), port, base.to_owned()))
}

/// Review S4: every target URL the old parser took parses the same (it stays strict on
/// the scheme's case); what it refused stays refused.
#[test]
fn urls_parse_as_before() {
    use crate::http::parse_url;
    for s in [
        "https://eu.influx.cloud",
        "http://127.0.0.1:8086/base/",
        "http://[::1]:8086",
        "https://dynamodb.eu-west-1.amazonaws.com",
        "https://db.example:27017/",
        "http://localhost:8428/write//",
        "https://h/a%20b",
    ] {
        assert_eq!(
            parse_url(s).map_err(|e| e.to_string()),
            old_parse_url(s),
            "{s}"
        );
    }
    for s in [
        "ftp://x",
        "https://u:p@x",
        "https://x:99999",
        "https://x/a b",
        "HTTPS://x",
        "https://",
        "https://x/a?b",
        "https://x/a#b",
        "https://x:",
    ] {
        assert!(old_parse_url(s).is_err(), "old took {s}");
        assert!(parse_url(s).is_err(), "{s}");
    }
    // refused now, taken before: a query or a garbled host, port 0, a sign
    for s in [
        "https://x?a=1",
        "https://x:0",
        "https://x:+1",
        "https://[::1",
        "https://a b",
    ] {
        assert!(parse_url(s).is_err(), "{s}");
    }
    // the message never repeats the URL (a query may hold a token)
    let e = parse_url("https://x:99999/?token=secret")
        .unwrap_err()
        .to_string();
    assert!(!e.contains("secret"), "{e}");
}

#[test]
fn urls_and_queries() {
    use crate::http::{loopback, parse_url};
    assert_eq!(
        parse_url("https://eu.influx.cloud").unwrap(),
        (true, "eu.influx.cloud".into(), 443, String::new())
    );
    assert_eq!(
        parse_url("http://127.0.0.1:8086/base/").unwrap(),
        (false, "127.0.0.1".into(), 8086, "/base".into())
    );
    assert_eq!(parse_url("http://[::1]:8086").unwrap().1, "::1");
    for bad in [
        "ftp://x",
        "https://u:p@x",
        "https://x:99999",
        "https://x/a b",
    ] {
        assert!(parse_url(bad).is_err(), "{bad}");
    }
    assert_eq!(
        wyrm_core::weburl::percent_encode("my org/1"),
        "my%20org%2F1"
    );
    assert!(loopback("localhost") && loopback("127.0.0.1") && loopback("::1"));
    assert!(!loopback("10.0.0.1"));
}

fn get(h: &mut Fake) -> Result<crate::http::Response, TargetError> {
    let req = crate::http::Request {
        method: "GET",
        path: "/x",
        host: "h",
        headers: &[],
        body: b"",
    };
    crate::http::send(h, ConnId(1), &req, 100)
}

#[test]
fn http_bodies_and_bounds() {
    // chunked, split across reads, with a trailer; the bytes after it stay
    let mut h = Fake {
        recv: vec![
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nab".to_vec(),
            b"cd\r\n2;x=1\r\nef\r\n0\r\nX-T: 1\r\n\r\n".to_vec(),
        ],
        ..Fake::default()
    };
    let r = get(&mut h).unwrap();
    assert_eq!((r.status, r.body.as_slice()), (200, &b"abcdef"[..]));
    assert!(String::from_utf8_lossy(&h.sent).starts_with("GET /x HTTP/1.1\r\nHost: h\r\n"));
    // Content-Length, and 204 without one
    let mut h = Fake {
        recv: vec![
            b"HTTP/1.1 400 Bad\r\nContent-Length: 3\r\nConnection: close\r\n\r\nno!".to_vec(),
        ],
        ..Fake::default()
    };
    let r = get(&mut h).unwrap();
    assert_eq!((r.status, r.text(10).as_str(), r.close), (400, "no!", true));
    let mut h = Fake {
        recv: vec![b"HTTP/1.1 204 No Content\r\n\r\n".to_vec()],
        ..Fake::default()
    };
    assert_eq!(get(&mut h).unwrap().body, b"");
    // bounds: a huge chunk size, an endless size line, a long body, a bad chunk end
    for (bytes, why) in [
        (
            &b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nffffffffffffffff\r\n"[..],
            "too long",
        ),
        (
            &b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n"[..],
            "chunk line",
        ),
        (
            &b"HTTP/1.1 200 OK\r\nContent-Length: 99999999\r\n\r\n"[..],
            "too long",
        ),
        (
            &b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n1\r\nabc\r\n"[..],
            "chunk end",
        ),
    ] {
        let mut recv = vec![bytes.to_vec()];
        if why == "chunk line" {
            recv.push(vec![b'1'; 2000]);
        }
        let mut h = Fake {
            recv,
            ..Fake::default()
        };
        let e = get(&mut h).unwrap_err();
        assert!(e.message().contains(why), "{why}: {e}");
    }
    // trailers that do not end: refused before the server has sent all of them
    let mut recv = vec![b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n".to_vec()];
    recv.extend(std::iter::repeat_n(b"X-T: 1\r\n".repeat(100), 1000));
    let mut h = Fake {
        recv,
        ..Fake::default()
    };
    let e = get(&mut h).unwrap_err();
    assert!(e.message().contains("trailers too long"), "{e}");
    assert!(!h.recv.is_empty());
    // no line breaks in a request
    let mut h = Fake::default();
    let req = crate::http::Request {
        method: "GET",
        path: "/x",
        host: "h",
        headers: &[("X", "a\r\nEvil: 1")],
        body: b"",
    };
    assert!(matches!(
        crate::http::send(&mut h, ConnId(1), &req, 100),
        Err(TargetError::Fatal(_))
    ));
    assert!(h.sent.is_empty());
}
