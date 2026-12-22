//! A small SMTP submission client (RFC 5321, 3207, 4954) over the host's connections: one
//! connection per call. `smtps` is TLS from the first byte; `smtp` upgrades with STARTTLS and
//! refuses to go on without it off loopback, so a password never travels in clear. AUTH PLAIN
//! when the server offers it, else LOGIN. Replies are classed for the messenger's queue
//! ([`Fail`]): a refused login stops the bot, 4xx and a lost connection back off, a 5xx refuses
//! this message.

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use serde_json::{json, Value as Json};
use wyrm_link_api::{ConnId, Host, Level};
use wyrm_messenger::api::{Fail, Session};

use crate::decode;
use crate::mail::{self, Parts, Rcpts, SEND};
use crate::{needs_starttls, oauth, relay_allowed, Auth};

/// The method [`deliver`] signs in and out with, sending nothing.
pub const IDENTIFY: &str = "login";
/// The name this client gives in `EHLO`.
const EHLO_NAME: &str = "localhost";
/// The longest reply it reads (all lines).
const MAX_REPLY: usize = 16 << 10;

/// One reply: its code and its lines' text (after the code).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub code: u16,
    pub lines: Vec<String>,
}

impl Reply {
    fn text(&self) -> String {
        self.lines.join(" ")
    }

    /// ` <class>.<subject>.<detail>` when the reply starts with an enhanced status code
    /// (RFC 3463), else nothing.
    fn enhanced(&self) -> String {
        let code = self
            .lines
            .first()
            .and_then(|l| l.split(' ').next())
            .unwrap_or_default();
        let parts: Vec<&str> = code.split('.').collect();
        let number = |p: &&str| (1..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit());
        if parts.len() == 3 && parts.iter().all(number) {
            format!(" {code}")
        } else {
            String::new()
        }
    }
}

/// The first full reply in `buf`, and how many bytes it took; `None` while it is incomplete.
fn parse_reply(buf: &[u8]) -> Result<Option<(Reply, usize)>, String> {
    let mut lines = Vec::new();
    let mut at = 0;
    while let Some(i) = buf[at..].windows(2).position(|w| w == b"\r\n") {
        let line = &buf[at..at + i];
        at += i + 2;
        let code = line
            .get(..3)
            .and_then(|c| std::str::from_utf8(c).ok())
            .and_then(|c| c.parse::<u16>().ok())
            .filter(|c| (200..600).contains(c))
            .ok_or("smtp: not a reply")?;
        lines.push(String::from_utf8_lossy(line.get(4..).unwrap_or_default()).into_owned());
        match line.get(3) {
            Some(b'-') => {}
            Some(b' ') | None => return Ok(Some((Reply { code, lines }, at))),
            Some(_) => return Err("smtp: not a reply".into()),
        }
    }
    Ok(None)
}

/// What a code means for the queue. A refused login is told by its codes alone: a server
/// may repeat in its words what it was sent.
pub fn class(step: &str, r: &Reply) -> Fail {
    let msg = match step {
        "AUTH" => format!("smtp AUTH: {}{}", r.code, r.enhanced()),
        _ => format!("smtp {step}: {} {}", r.code, r.text()),
    };
    match r.code {
        530 | 534 | 535 | 538 => Fail::Auth(msg),
        421 | 450..=499 => Fail::Transient(msg),
        _ => Fail::Rejected(msg),
    }
}

struct Conn {
    c: ConnId,
    buf: Vec<u8>,
    timeout_ms: u32,
}

impl Conn {
    fn read(&mut self, host: &mut dyn Host, step: &str) -> Result<Reply, Fail> {
        loop {
            match parse_reply(&self.buf) {
                Ok(Some((r, used))) => {
                    self.buf.drain(..used);
                    return Ok(r);
                }
                Ok(None) => {}
                Err(e) => return Err(Fail::Transient(e)),
            }
            if self.buf.len() > MAX_REPLY {
                return Err(Fail::Transient(format!("smtp {step}: a reply over 16 KiB")));
            }
            let more = host
                .tcp_recv(self.c, 4096, self.timeout_ms)
                .map_err(|e| Fail::Transient(format!("smtp {step}: {}", e.msg)))?;
            if more.is_empty() {
                return Err(Fail::Transient(format!("smtp {step}: the server closed")));
            }
            self.buf.extend(more);
        }
    }

    fn send(&mut self, host: &mut dyn Host, step: &str, data: &[u8]) -> Result<(), Fail> {
        host.tcp_send(self.c, data)
            .map_err(|e| Fail::Transient(format!("smtp {step}: {}", e.msg)))
    }

    /// One command (its text never logged: AUTH carries the password) and its reply.
    fn command(&mut self, host: &mut dyn Host, step: &str, line: &str) -> Result<Reply, Fail> {
        self.send(host, step, format!("{line}\r\n").as_bytes())?;
        self.read(host, step)
    }

    fn expect(
        &mut self,
        host: &mut dyn Host,
        step: &str,
        line: &str,
        ok: &[u16],
    ) -> Result<Reply, Fail> {
        let r = self.command(host, step, line)?;
        if ok.contains(&r.code) {
            Ok(r)
        } else {
            Err(class(step, &r))
        }
    }

    fn ehlo(&mut self, host: &mut dyn Host) -> Result<Vec<String>, Fail> {
        let r = self.expect(host, "EHLO", &format!("EHLO {EHLO_NAME}"), &[250])?;
        Ok(r.lines.iter().map(|l| l.to_ascii_uppercase()).collect())
    }
}

/// The server's extensions name `word` (`STARTTLS`, `AUTH PLAIN …`).
fn offers(ext: &[String], word: &str) -> bool {
    ext.iter()
        .any(|l| l.split_whitespace().next() == Some(word))
}

fn auth_offers(ext: &[String], mech: &str) -> bool {
    ext.iter().any(|l| {
        let mut w = l.split([' ', '=']);
        w.next() == Some("AUTH") && w.any(|m| m == mech)
    })
}

/// The bot's way to sign in (`auth`, password when none is set).
pub fn auth_of(s: &Session<'_>) -> Auth {
    decode::auth(s.fields)
}

/// Greeting, EHLO, STARTTLS where it is due, AUTH; the server's name.
fn open(host: &mut dyn Host, k: &mut Conn, s: &mut Session<'_>) -> Result<String, Fail> {
    let hi = k.read(host, "greeting")?;
    if hi.code != 220 {
        return Err(class("greeting", &hi));
    }
    let server = hi
        .lines
        .first()
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or("")
        .to_owned();
    let mut ext = k.ehlo(host)?;
    if !s.endpoint.tls && offers(&ext, "STARTTLS") {
        k.expect(host, "STARTTLS", "STARTTLS", &[220])?;
        host.tls_upgrade(k.c, &s.endpoint.host, s.timeout_ms, s.ca_pem)
            .map_err(|e| Fail::Transient(format!("smtp STARTTLS: {}", e.msg)))?;
        k.buf.clear();
        ext = k.ehlo(host)?;
    } else if needs_starttls(s.endpoint) {
        // the password stays home rather than cross the network in clear
        return Err(Fail::Auth(format!(
            "smtp: {} offers no STARTTLS; use smtps:// or a server that does",
            s.endpoint.host
        )));
    }
    let user = s.user.or(s.from).unwrap_or_default().to_owned();
    match auth_of(s) {
        Auth::Password => password(host, k, &ext, s, &user)?,
        Auth::Xoauth2 => xoauth2(host, k, &ext, s, &user)?,
        // a relay the link's params name (checked before the connection)
        Auth::None => {}
    }
    Ok(server)
}

fn password(
    host: &mut dyn Host,
    k: &mut Conn,
    ext: &[String],
    s: &Session<'_>,
    user: &str,
) -> Result<(), Fail> {
    if auth_offers(ext, "PLAIN") {
        let token = B64.encode(format!("\0{user}\0{}", s.secret));
        k.expect(host, "AUTH", &format!("AUTH PLAIN {token}"), &[235])?;
    } else if auth_offers(ext, "LOGIN") {
        k.expect(host, "AUTH", "AUTH LOGIN", &[334])?;
        k.expect(host, "AUTH", &B64.encode(user), &[334])?;
        k.expect(host, "AUTH", &B64.encode(s.secret), &[235])?;
    } else {
        return Err(Fail::Auth(format!(
            "smtp: {} offers neither AUTH PLAIN nor AUTH LOGIN",
            s.endpoint.host
        )));
    }
    Ok(())
}

/// `AUTH XOAUTH2` with the access token. A refused token that was kept (not fetched just now)
/// may only have been revoked: it is forgotten and the message waits for a new one.
fn xoauth2(
    host: &mut dyn Host,
    k: &mut Conn,
    ext: &[String],
    s: &mut Session<'_>,
    user: &str,
) -> Result<(), Fail> {
    if !auth_offers(ext, "XOAUTH2") {
        return Err(Fail::Auth(format!(
            "smtp: {} offers no AUTH XOAUTH2",
            s.endpoint.host
        )));
    }
    let (token, fresh) = oauth::access_token(host, s)?;
    let mut r = k.command(
        host,
        "AUTH",
        &format!("AUTH XOAUTH2 {}", oauth::sasl(user, &token)),
    )?;
    if r.code == 334 {
        // the server's error comes as a challenge (RFC 7628 §3.2.3): answer it empty
        r = k.command(host, "AUTH", "")?;
    }
    if r.code == 235 {
        return Ok(());
    }
    match class("AUTH", &r) {
        Fail::Auth(m) if !fresh => {
            oauth::forget(s);
            Err(Fail::Transient(format!(
                "{m} (a kept token; a new one next time)"
            )))
        }
        f => Err(f),
    }
}

fn send_mail(host: &mut dyn Host, k: &mut Conn, s: &Session<'_>, body: &Json) -> Result<(), Fail> {
    let from = s.from.unwrap_or_default();
    let q = decode::queued(body);
    if q.to.is_empty() {
        return Err(Fail::Rejected("email: not a message".into()));
    }
    let to = Rcpts::parse(&q.to).map_err(|e| Fail::Rejected(e.0))?;
    // ids: random where the host has a source, the clock where it has none
    let now = host.now_us();
    let rnd = host
        .random_bytes(12)
        .unwrap_or_else(|_| now.to_be_bytes().to_vec());
    let domain = from.rsplit_once('@').map_or("localhost", |(_, d)| d);
    let id = format!("{}@{domain}", wyrm_core::hex::encode(&rnd));
    let date = mail::date(now);
    let data = mail::message(&Parts {
        from,
        to: &to,
        subject: &q.subject,
        text: &q.text,
        html: q.html,
        date: &date,
        id: &id,
        files: &q.files,
    });
    k.expect(host, "MAIL", &format!("MAIL FROM:<{from}>"), &[250])?;
    // all or none: one refused address refuses the message (the error names it)
    for a in to.all() {
        k.expect(
            host,
            &format!("RCPT {a}"),
            &format!("RCPT TO:<{a}>"),
            &[250, 251],
        )?;
    }
    k.expect(host, "DATA", "DATA", &[354])?;
    k.send(host, "DATA", &data)?;
    k.expect(host, "DATA", ".", &[250])?;
    Ok(())
}

/// [`wyrm_messenger::api::Deliver`] for email: [`IDENTIFY`] signs in and out, [`SEND`] sends
/// one message.
pub fn deliver(
    host: &mut dyn Host,
    s: &mut Session<'_>,
    method: &str,
    body: &Json,
) -> Result<Json, Fail> {
    let ep = s.endpoint;
    if auth_of(s) == Auth::None && !relay_allowed(ep, s.params) {
        return Err(Fail::Auth(format!(
            "auth none: {}:{} is not a relay of the link's params (relays)",
            ep.host, ep.port
        )));
    }
    let c = if ep.tls {
        host.tls_connect(&ep.host, ep.port, s.timeout_ms, s.ca_pem)
    } else {
        host.tcp_connect(&ep.host, ep.port, s.timeout_ms)
    }
    .map_err(|e| Fail::Transient(format!("smtp connect {}: {}", ep.host, e.msg)))?;
    let mut k = Conn {
        c,
        buf: Vec::new(),
        timeout_ms: s.timeout_ms,
    };
    let r = open(host, &mut k, s).and_then(|server| match method {
        IDENTIFY => Ok(json!({"user": s.user.or(s.from).unwrap_or_default(), "server": server})),
        SEND => send_mail(host, &mut k, s, body).map(|()| json!({})),
        _ => Err(Fail::Rejected(format!("email: {method} is not offered"))),
    });
    // a polite end; its answer changes nothing
    if r.is_ok() {
        if let Err(f) = k.command(host, "QUIT", "QUIT") {
            host.log(Level::Debug, &format!("bot {}: {}", s.bot, f.message()));
        }
    }
    host.tcp_close(c);
    r
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;

    #[test]
    fn replies() {
        assert_eq!(
            parse_reply(b"250-a.example\r\n250-AUTH PLAIN").unwrap(),
            None
        );
        let (r, n) = parse_reply(b"250-a.example\r\n250 AUTH PLAIN LOGIN\r\nX")
            .unwrap()
            .unwrap();
        assert_eq!((r.code, n), (250, 37));
        assert_eq!(r.lines, vec!["a.example", "AUTH PLAIN LOGIN"]);
        assert!(parse_reply(b"hello\r\n").is_err());
        let ext: Vec<String> = vec!["X".into(), "AUTH=LOGIN".into(), "STARTTLS".into()];
        assert!(offers(&ext, "STARTTLS"));
        assert!(auth_offers(&ext, "LOGIN"));
        assert!(!auth_offers(&ext, "PLAIN"));
    }

    #[test]
    fn classes() {
        let r = |code| Reply {
            code,
            lines: vec!["x".into()],
        };
        assert!(matches!(class("AUTH", &r(535)), Fail::Auth(_)));
        assert!(matches!(class("RCPT", &r(451)), Fail::Transient(_)));
        assert!(matches!(class("RCPT", &r(550)), Fail::Rejected(_)));
    }

    /// A refused login is told by its codes; the server's words stay out, those of
    /// every other step are kept.
    #[test]
    fn a_refused_login_is_told_by_its_codes() {
        let r = |line: &str| Reply {
            code: 535,
            lines: vec![line.into(), "more".into()],
        };
        for (line, want) in [
            ("5.7.8 bad: AHUAc2VjcmV0", "smtp AUTH: 535 5.7.8"),
            ("AHUAc2VjcmV0", "smtp AUTH: 535"),
            ("5.7.8AHUAc2VjcmV0 x", "smtp AUTH: 535"),
            ("5.7777.8 x", "smtp AUTH: 535"),
        ] {
            assert_eq!(class("AUTH", &r(line)), Fail::Auth(want.into()));
        }
        assert_eq!(
            class("MAIL", &r("5.7.1 no such sender")),
            Fail::Auth("smtp MAIL: 535 5.7.1 no such sender more".into())
        );
    }
}
