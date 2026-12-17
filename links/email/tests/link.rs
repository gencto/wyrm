//! The email link against a fake SMTP server on loopback: the login (AUTH PLAIN, or LOGIN when
//! that is all the server offers), a refused password stops the bot, messages with an encoded
//! subject and escaped values, a refused recipient drops that message only.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use wyrm_link_email::EmailLink;
use wyrm_messenger::testkit::{map, s};

type SimHost = wyrm_messenger::testkit::SimHost<EmailLink>;

const PASSWORD: &str = "pa ss/word";

#[derive(Default)]
struct Seen {
    logins: Vec<(String, String)>,
    /// `(from, to, data)` of each message; `to` every RCPT, comma separated.
    mails: Vec<(String, String, String)>,
    sessions: usize,
}

/// What the fake server offers.
#[derive(Clone, Copy, Default)]
struct Mode {
    only_login: bool,
    /// AUTH XOAUTH2 only; the good token starts with `tok-`.
    xoauth2: bool,
    /// No AUTH at all: a relay that takes mail from anyone who reaches it.
    relay: bool,
}

struct Server {
    port: u16,
    seen: Arc<Mutex<Seen>>,
}

fn start(only_login: bool) -> Server {
    start_mode(Mode {
        only_login,
        ..Mode::default()
    })
}

fn start_mode(mode: Mode) -> Server {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Seen::default()));
    let st = seen.clone();
    std::thread::spawn(move || {
        for c in l.incoming().flatten() {
            let st = st.clone();
            std::thread::spawn(move || serve(c, &st, mode));
        }
    });
    Server { port, seen }
}

fn serve(c: TcpStream, seen: &Mutex<Seen>, mode: Mode) {
    let only_login = mode.only_login;
    seen.lock().unwrap().sessions += 1;
    let mut w = c.try_clone().unwrap();
    let mut r = BufReader::new(c);
    let mut say = |t: &str| w.write_all(format!("{t}\r\n").as_bytes()).unwrap();
    say("220 fake.example ESMTP ready");
    let (mut from, mut to, mut authed) = (String::new(), Vec::<String>::new(), mode.relay);
    let mut line = String::new();
    let mut next = |r: &mut BufReader<TcpStream>| -> Option<String> {
        line.clear();
        (r.read_line(&mut line).ok()? > 0).then(|| line.trim_end().to_owned())
    };
    while let Some(cmd) = next(&mut r) {
        let up = cmd.to_ascii_uppercase();
        if up.starts_with("EHLO") {
            say("250-fake.example");
            say("250-SIZE 10000000");
            say(if mode.relay {
                "250 8BITMIME"
            } else if mode.xoauth2 {
                "250 AUTH XOAUTH2"
            } else if only_login {
                "250 AUTH LOGIN"
            } else {
                "250 AUTH PLAIN LOGIN"
            });
        } else if let Some(t) = cmd.strip_prefix("AUTH XOAUTH2 ") {
            let raw = String::from_utf8(B64.decode(t).unwrap()).unwrap();
            let mut p = raw.split('\x01');
            let u = p.next().unwrap().strip_prefix("user=").unwrap().to_owned();
            let tok = p
                .next()
                .unwrap()
                .strip_prefix("auth=Bearer ")
                .unwrap()
                .to_owned();
            authed = tok.starts_with("tok-");
            seen.lock().unwrap().logins.push((u, tok));
            if authed {
                say("235 ok");
            } else {
                say("334 eyJzdGF0dXMiOiI0MDEifQ==");
                next(&mut r);
                say("535 5.7.8 token refused");
            }
        } else if let Some(t) = cmd.strip_prefix("AUTH PLAIN ") {
            let raw = String::from_utf8(B64.decode(t).unwrap()).unwrap();
            let mut p = raw.split('\0').skip(1);
            let (u, pw) = (p.next().unwrap().to_owned(), p.next().unwrap().to_owned());
            authed = pw == PASSWORD;
            seen.lock().unwrap().logins.push((u, pw));
            say(if authed {
                "235 ok"
            } else {
                "535 5.7.8 bad credentials"
            });
        } else if up == "AUTH LOGIN" {
            say("334 VXNlcm5hbWU6");
            let u = String::from_utf8(B64.decode(next(&mut r).unwrap()).unwrap()).unwrap();
            say("334 UGFzc3dvcmQ6");
            let pw = String::from_utf8(B64.decode(next(&mut r).unwrap()).unwrap()).unwrap();
            authed = pw == PASSWORD;
            seen.lock().unwrap().logins.push((u, pw));
            say(if authed {
                "235 ok"
            } else {
                "535 5.7.8 bad credentials"
            });
        } else if let Some(f) = cmd.strip_prefix("MAIL FROM:") {
            if !authed {
                say("530 authentication required");
                continue;
            }
            from = f.trim_matches(['<', '>']).to_owned();
            to.clear();
            say("250 ok");
        } else if let Some(t) = cmd.strip_prefix("RCPT TO:") {
            let a = t.trim_matches(['<', '>']).to_owned();
            to.push(a.clone());
            say(if a.starts_with("nobody@") {
                "550 5.1.1 no such user"
            } else {
                "250 ok"
            });
        } else if up == "DATA" {
            say("354 go on");
            let mut data = String::new();
            while let Some(l) = next(&mut r) {
                if l == "." {
                    break;
                }
                data.push_str(&l);
                data.push('\n');
            }
            seen.lock()
                .unwrap()
                .mails
                .push((from.clone(), to.join(","), data));
            say("250 queued");
        } else if up == "QUIT" {
            say("221 bye");
            return;
        } else {
            say("500 what");
        }
    }
}

fn body_of(data: &str) -> String {
    let b64: String = data.split("\n\n").nth(1).unwrap().lines().collect();
    String::from_utf8(B64.decode(b64).unwrap()).unwrap()
}

fn header<'a>(data: &'a str, name: &str) -> &'a str {
    data.lines()
        .find_map(|l| l.strip_prefix(&format!("{name}: ")))
        .unwrap_or("")
}

fn bot(h: &mut SimHost, port: u16) {
    h.invoke(
        "",
        "add_bot",
        map(&[
            ("name", s("mail")),
            ("api_url", s(&format!("smtp://127.0.0.1:{port}"))),
            ("from", s("plant@example.com")),
            ("user", s("plant-login")),
            ("format", s("html")),
        ]),
    )
    .unwrap();
}

#[test]
fn email_signs_in_and_sends_mail() {
    let srv = start(false);
    let mut h = SimHost::new(srv.port);
    h.start();
    // a sender is required; a webhook-style chat is no address
    assert!(h
        .invoke(
            "",
            "add_bot",
            map(&[
                ("name", s("x")),
                ("api_url", s(&format!("smtp://127.0.0.1:{}", srv.port)))
            ])
        )
        .is_err());
    bot(&mut h, srv.port);
    h.invoke("mail", "set_token", map(&[("token", s("wrong"))]))
        .unwrap();
    h.until("failed", |h| h.text("mail/status") == "failed");
    assert!(
        h.text("mail/error").contains("535"),
        "{}",
        h.text("mail/error")
    );
    h.invoke("mail", "set_token", map(&[("token", s(PASSWORD))]))
        .unwrap();
    h.until("ready", |h| h.text("mail/status") == "ready");
    assert_eq!(h.text("mail/username"), "plant-login at fake.example");
    assert_eq!(
        srv.seen.lock().unwrap().logins.last().unwrap(),
        &("plant-login".to_owned(), PASSWORD.to_owned())
    );
    assert!(h.text("mail/error").is_empty());
    for (n, a) in [("ops", "ops@example.com"), ("ghost", "nobody@example.com")] {
        h.invoke(
            "mail",
            "add_recipient",
            map(&[("name", s(n)), ("chat", s(a))]),
        )
        .unwrap();
    }
    assert!(h
        .invoke(
            "mail",
            "add_recipient",
            map(&[("name", s("bad")), ("chat", s("ops"))])
        )
        .is_err());
    h.invoke(
        "mail",
        "add_template",
        map(&[
            ("name", s("hot")),
            ("format", s("html")),
            ("title", s("Котел {{n}}: {{temp:.1}} °C")),
            ("text", s("<p><b>{{who}}</b> is at {{temp:.1}} °C</p>")),
            (
                "values",
                s("temp = wy/s/downstream/mock/d1/temp\nwho = wy/s/downstream/mock/d1/name"),
            ),
            ("buttons", s("Trend | https://studio.example/t")),
            ("to", s("ops")),
        ]),
    )
    .unwrap();
    h.invoke("mail/templates/hot", "send", map(&[("n", s("2"))]))
        .unwrap();
    h.until("sent", |h| h.num("mail/sent") == 1);
    let (from, to, data) = srv.seen.lock().unwrap().mails[0].clone();
    assert_eq!(
        (from.as_str(), to.as_str()),
        ("plant@example.com", "ops@example.com")
    );
    assert_eq!(header(&data, "From"), "plant@example.com");
    assert_eq!(header(&data, "Auto-Submitted"), "auto-generated");
    assert!(header(&data, "Content-Type").starts_with("text/html"));
    let subject = header(&data, "Subject");
    assert!(subject.starts_with("=?UTF-8?B?"), "{subject}");
    let body = body_of(&data);
    // values are escaped for HTML, the template's own markup is kept
    assert!(
        body.contains("<b>&lt;Boiler &amp; Co&gt;</b> is at 21.5 °C"),
        "{body}"
    );
    assert!(
        body.contains("<a href=\"https://studio.example/t\">Trend</a>"),
        "{body}"
    );
    // a refused address drops that message only
    h.invoke("mail", "send", map(&[("to", s("ghost")), ("text", s("x"))]))
        .unwrap();
    h.until("failed message", |h| h.num("mail/failed") == 1);
    assert_eq!(h.text("mail/status"), "ready");
    assert!(h.text("mail/error").contains("550"));
    // plain text, a title of the send, a subject from the first line otherwise
    h.invoke(
        "mail",
        "send",
        map(&[
            ("to", s("ops")),
            ("format", s("plain")),
            ("text", s("Shift ended\nall good")),
        ]),
    )
    .unwrap();
    h.until("sent", |h| h.num("mail/sent") == 2);
    let data = srv.seen.lock().unwrap().mails[1].2.clone();
    assert_eq!(header(&data, "Subject"), "Shift ended");
    assert_eq!(body_of(&data), "Shift ended\r\nall good");
    // email has no raw requests and no threads
    assert!(h
        .invoke("mail", "send_raw", map(&[("method", s("send"))]))
        .is_err());
    assert!(h
        .invoke(
            "mail",
            "add_recipient",
            map(&[
                ("name", s("t")),
                ("chat", s("a@example.com")),
                ("thread", s("1"))
            ])
        )
        .is_err());
}

#[test]
fn email_logs_in_where_only_login_is_offered() {
    let srv = start(true);
    let mut h = SimHost::new(srv.port);
    h.start();
    bot(&mut h, srv.port);
    h.invoke("mail", "set_token", map(&[("token", s(PASSWORD))]))
        .unwrap();
    h.until("ready", |h| h.text("mail/status") == "ready");
    let r = h.invoke("mail", "test_connection", map(&[])).unwrap();
    assert!(format!("{r:?}").contains("fake.example"));
    assert!(
        srv.seen.lock().unwrap().mails.is_empty(),
        "a test sends nothing"
    );
    assert_eq!(srv.seen.lock().unwrap().logins.len(), 2);
}

// ---------- relays, XOAUTH2, several addresses, files ----------

/// A fake token endpoint: each POST gets `tok-<n>` for `expires_in` seconds and, when asked,
/// a rotated refresh token; the bodies are kept.
struct TokenServer {
    port: u16,
    bodies: Arc<Mutex<Vec<String>>>,
}

fn token_server(expires_in: u64, status: u16) -> TokenServer {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let bodies = Arc::new(Mutex::new(Vec::new()));
    let b = bodies.clone();
    std::thread::spawn(move || {
        for c in l.incoming().flatten() {
            let mut w = c.try_clone().unwrap();
            let mut r = BufReader::new(c);
            let mut len = 0usize;
            let mut line = String::new();
            loop {
                line.clear();
                if r.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
                let l = line.trim_end();
                if l.is_empty() {
                    break;
                }
                if let Some(v) = l.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap();
                }
            }
            let mut body = vec![0u8; len];
            std::io::Read::read_exact(&mut r, &mut body).unwrap();
            let body = String::from_utf8(body).unwrap();
            let n = {
                let mut g = b.lock().unwrap();
                g.push(body.clone());
                g.len()
            };
            let reply = if status == 200 {
                let rotate = if body.contains("grant_type=refresh_token") {
                    format!(",\"refresh_token\":\"r{}\"", n + 1)
                } else {
                    String::new()
                };
                format!("{{\"access_token\":\"tok-{n}\",\"token_type\":\"Bearer\",\"expires_in\":{expires_in}{rotate}}}")
            } else {
                "{\"error\":\"invalid_client\",\"error_description\":\"AADSTS7000215: bad secret\"}"
                    .to_owned()
            };
            let _ = write!(
                w,
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                reply.len()
            );
        }
    });
    TokenServer { port, bodies }
}

fn host_with(net: &str, relays: Option<&str>) -> SimHost {
    let mut h = SimHost::new(0);
    let mut p = vec![
        ("site", s("s")),
        ("own", s("wy/s/downstream/email")),
        ("net", s(net)),
    ];
    if let Some(r) = relays {
        p.push(("relays", s(r)));
    }
    h.params = map(&p);
    h
}

#[test]
fn a_relay_takes_mail_without_a_login_only_where_the_params_name_it() {
    let srv = start_mode(Mode {
        relay: true,
        ..Mode::default()
    });
    let url = format!("smtp://127.0.0.1:{}", srv.port);
    let add = |h: &mut SimHost| {
        h.invoke(
            "",
            "add_bot",
            map(&[
                ("name", s("relay")),
                ("api_url", s(&url)),
                ("from", s("plant@example.com")),
                ("auth", s("none")),
            ]),
        )
    };
    // no relays in the params: refused
    let mut h = host_with(&format!("127.0.0.1:{}", srv.port), None);
    h.start();
    let e = add(&mut h).unwrap_err();
    assert!(e.msg.contains("relays"), "{}", e.msg);
    // named: ready without a token, sends without AUTH
    let mut h = host_with(
        &format!("127.0.0.1:{}", srv.port),
        Some(&format!("mail.other.example:25, 127.0.0.1:{}", srv.port)),
    );
    h.start();
    add(&mut h).unwrap();
    h.until("ready", |h| h.text("relay/status") == "ready");
    h.invoke(
        "relay",
        "add_recipient",
        map(&[("name", s("ops")), ("chat", s("ops@example.com"))]),
    )
    .unwrap();
    h.invoke("relay", "send", map(&[("to", s("ops")), ("text", s("hi"))]))
        .unwrap();
    h.until("sent", |h| h.num("relay/sent") == 1);
    let seen = srv.seen.lock().unwrap();
    assert!(seen.logins.is_empty());
    assert_eq!(seen.mails[0].1, "ops@example.com");
}

#[test]
fn a_password_bot_refuses_a_server_without_auth() {
    let srv = start_mode(Mode {
        relay: true,
        ..Mode::default()
    });
    let mut h = SimHost::new(srv.port);
    h.start();
    bot(&mut h, srv.port);
    h.invoke("mail", "set_token", map(&[("token", s(PASSWORD))]))
        .unwrap();
    h.until("failed", |h| h.text("mail/status") == "failed");
    assert!(h.text("mail/error").contains("neither AUTH"));
}

fn oauth_bot(h: &mut SimHost, smtp: u16, tokens: u16, grant: &str) {
    h.invoke(
        "",
        "add_bot",
        map(&[
            ("name", s("m365")),
            ("api_url", s(&format!("smtp://127.0.0.1:{smtp}"))),
            ("from", s("plant@example.com")),
            ("auth", s("xoauth2")),
            (
                "token_url",
                s(&format!(
                    "http://127.0.0.1:{tokens}/tenant/oauth2/v2.0/token"
                )),
            ),
            ("client_id", s("app-1")),
            ("scope", s("https://outlook.office365.com/.default")),
            ("grant", s(grant)),
        ]),
    )
    .unwrap();
}

#[test]
fn xoauth2_with_client_credentials_keeps_the_token_until_it_is_due() {
    let srv = start_mode(Mode {
        xoauth2: true,
        ..Mode::default()
    });
    let tok = token_server(3600, 200);
    let net = format!("127.0.0.1:{}, 127.0.0.1:{}", srv.port, tok.port);
    let mut h = host_with(&net, None);
    h.start();
    // the token endpoint must be in net, and a client id is required
    let e = h
        .invoke(
            "",
            "add_bot",
            map(&[
                ("name", s("x")),
                ("api_url", s(&format!("smtp://127.0.0.1:{}", srv.port))),
                ("from", s("plant@example.com")),
                ("auth", s("xoauth2")),
                ("token_url", s("http://127.0.0.1:1/token")),
                ("client_id", s("a")),
            ]),
        )
        .unwrap_err();
    assert!(e.msg.contains("net"), "{}", e.msg);
    oauth_bot(&mut h, srv.port, tok.port, "client_credentials");
    assert_eq!(h.text("m365/status"), "no_token");
    h.invoke("m365", "set_token", map(&[("token", s("se cret&=1"))]))
        .unwrap();
    h.until("ready", |h| h.text("m365/status") == "ready");
    {
        let b = tok.bodies.lock().unwrap();
        assert_eq!(b.len(), 1);
        assert!(b[0].contains("grant_type=client_credentials"), "{}", b[0]);
        assert!(b[0].contains("client_id=app-1"));
        assert!(b[0].contains("client_secret=se%20cret%26%3D1"), "{}", b[0]);
        assert!(b[0].contains("scope=https%3A%2F%2Foutlook.office365.com%2F.default"));
    }
    assert_eq!(
        srv.seen.lock().unwrap().logins[0],
        ("plant@example.com".to_owned(), "tok-1".to_owned())
    );
    h.invoke(
        "m365",
        "add_recipient",
        map(&[("name", s("ops")), ("chat", s("ops@example.com"))]),
    )
    .unwrap();
    h.invoke("m365", "send", map(&[("to", s("ops")), ("text", s("1"))]))
        .unwrap();
    h.until("sent", |h| h.num("m365/sent") == 1);
    // the kept token served the send
    assert_eq!(tok.bodies.lock().unwrap().len(), 1);
    // shortly before it expires a new one is fetched
    h.advance_ms(3_500_000);
    h.invoke("m365", "send", map(&[("to", s("ops")), ("text", s("2"))]))
        .unwrap();
    h.until("sent", |h| h.num("m365/sent") == 2);
    assert_eq!(tok.bodies.lock().unwrap().len(), 2);
    assert_eq!(srv.seen.lock().unwrap().logins.last().unwrap().1, "tok-2");
    // no secret in the tree or the logs
    assert!(!h
        .logs
        .iter()
        .any(|l| l.contains("se cret") || l.contains("tok-")));
}

#[test]
fn xoauth2_refresh_token_rotates_and_a_refused_client_stops_the_bot() {
    let srv = start_mode(Mode {
        xoauth2: true,
        ..Mode::default()
    });
    let tok = token_server(60, 200);
    let net = format!("127.0.0.1:{}, 127.0.0.1:{}", srv.port, tok.port);
    let mut h = host_with(&net, None);
    h.start();
    oauth_bot(&mut h, srv.port, tok.port, "refresh_token");
    // the client secret alone: no refresh token yet
    h.invoke("m365", "set_token", map(&[("token", s("secret"))]))
        .unwrap();
    h.until("failed", |h| h.text("m365/status") == "failed");
    assert!(h.text("m365/error").contains("refresh token"));
    // the refresh token alone keeps the client secret
    h.invoke("m365", "set_token", map(&[("refresh_token", s("r1"))]))
        .unwrap();
    h.until("ready", |h| h.text("m365/status") == "ready");
    // expires_in 60 is inside the early margin: every sign-in fetches, with the rotated token
    h.invoke("m365", "test_connection", map(&[])).unwrap();
    let b = tok.bodies.lock().unwrap().clone();
    assert_eq!(b.len(), 2);
    assert!(b[0].contains("refresh_token=r1"), "{}", b[0]);
    assert!(b[1].contains("refresh_token=r2"), "{}", b[1]);
    assert!(b[1].contains("client_secret=secret"));

    // a refused client: failed with the server's error, not the secret
    let bad = token_server(3600, 401);
    let net = format!("127.0.0.1:{}, 127.0.0.1:{}", srv.port, bad.port);
    let mut h = host_with(&net, None);
    h.start();
    oauth_bot(&mut h, srv.port, bad.port, "client_credentials");
    h.invoke("m365", "set_token", map(&[("token", s("wrong-secret"))]))
        .unwrap();
    h.until("failed", |h| h.text("m365/status") == "failed");
    let e = h.text("m365/error");
    assert!(e.contains("401 invalid_client"), "{e}");
    assert!(!e.contains("wrong-secret"));
}

#[test]
fn several_addresses_and_files() {
    let srv = start(false);
    let mut h = SimHost::new(srv.port);
    h.values.insert(
        "wy/s/downstream/mock/d1/report".into(),
        s("time,temp\n1,21.5\n"),
    );
    h.start();
    bot(&mut h, srv.port);
    h.invoke("mail", "set_token", map(&[("token", s(PASSWORD))]))
        .unwrap();
    h.until("ready", |h| h.text("mail/status") == "ready");
    h.invoke(
        "mail",
        "add_recipient",
        map(&[
            ("name", s("team")),
            (
                "chat",
                s("ops@example.com, b@example.com, cc:lead@example.com, bcc:audit@example.com"),
            ),
        ]),
    )
    .unwrap();
    // attach names a value of the template only
    assert!(h
        .invoke(
            "mail",
            "add_template",
            map(&[
                ("name", s("x")),
                ("text", s("x")),
                ("attach", s("r.csv = nothing")),
            ]),
        )
        .is_err());
    h.invoke(
        "mail",
        "add_template",
        map(&[
            ("name", s("daily")),
            ("format", s("plain")),
            ("title", s("Daily report")),
            ("text", s("Attached.")),
            ("values", s("report = wy/s/downstream/mock/d1/report")),
            ("attach", s("report.csv = report")),
            ("to", s("team")),
        ]),
    )
    .unwrap();
    h.invoke(
        "mail/templates/daily",
        "send",
        map(&[
            (
                "file",
                wyrm_core::Value::Bytes(vec![0x25, 0x50, 0x44, 0x46]),
            ),
            ("file_name", s("photo.pdf")),
        ]),
    )
    .unwrap();
    h.until("sent", |h| h.num("mail/sent") == 1);
    let (_, to, data) = srv.seen.lock().unwrap().mails[0].clone();
    assert_eq!(
        to,
        "ops@example.com,b@example.com,lead@example.com,audit@example.com"
    );
    assert_eq!(header(&data, "To"), "ops@example.com, b@example.com");
    assert_eq!(header(&data, "Cc"), "lead@example.com");
    assert!(!data.contains("audit@"), "Bcc stays out of the headers");
    assert!(header(&data, "Content-Type").starts_with("multipart/mixed"));
    assert!(data.contains("Content-Type: text/csv; name=\"report.csv\""));
    assert!(data.contains(&B64.encode("time,temp\n1,21.5\n")));
    assert!(data.contains("filename=\"photo.pdf\""));
    assert!(data.contains(&B64.encode([0x25, 0x50, 0x44, 0x46])));
    // an ad hoc document is the file alone; a bad name or a file too big is refused
    h.invoke(
        "mail",
        "send",
        map(&[
            ("to", s("team")),
            ("kind", s("document")),
            ("text", s("the log")),
            ("file", wyrm_core::Value::Bytes(b"line\n".to_vec())),
            ("file_name", s("app.log")),
        ]),
    )
    .unwrap();
    h.until("sent", |h| h.num("mail/sent") == 2);
    assert!(srv.seen.lock().unwrap().mails[1]
        .2
        .contains("filename=\"app.log\""));
    for (name, size) in [("../x", 1), ("big.bin", (2 << 20) + 1)] {
        assert!(h
            .invoke(
                "mail",
                "send",
                map(&[
                    ("to", s("team")),
                    ("text", s("x")),
                    ("file", wyrm_core::Value::Bytes(vec![0; size])),
                    ("file_name", s(name)),
                ]),
            )
            .is_err());
    }
    // a document with neither a URL nor a file is refused
    assert!(h
        .invoke(
            "mail",
            "send",
            map(&[("to", s("team")), ("kind", s("document")), ("text", s("x"))]),
        )
        .is_err());
}
