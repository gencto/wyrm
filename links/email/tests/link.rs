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
    /// `(from, to, data)` of each message.
    mails: Vec<(String, String, String)>,
    sessions: usize,
}

struct Server {
    port: u16,
    seen: Arc<Mutex<Seen>>,
}

fn start(only_login: bool) -> Server {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Seen::default()));
    let st = seen.clone();
    std::thread::spawn(move || {
        for c in l.incoming().flatten() {
            let st = st.clone();
            std::thread::spawn(move || serve(c, &st, only_login));
        }
    });
    Server { port, seen }
}

fn serve(c: TcpStream, seen: &Mutex<Seen>, only_login: bool) {
    seen.lock().unwrap().sessions += 1;
    let mut w = c.try_clone().unwrap();
    let mut r = BufReader::new(c);
    let mut say = |t: &str| w.write_all(format!("{t}\r\n").as_bytes()).unwrap();
    say("220 fake.example ESMTP ready");
    let (mut from, mut to, mut authed) = (String::new(), String::new(), false);
    let mut line = String::new();
    let mut next = |r: &mut BufReader<TcpStream>| -> Option<String> {
        line.clear();
        (r.read_line(&mut line).ok()? > 0).then(|| line.trim_end().to_owned())
    };
    while let Some(cmd) = next(&mut r) {
        let up = cmd.to_ascii_uppercase();
        if up.starts_with("EHLO") {
            say("250-fake.example");
            say("250-SIZE 1000000");
            say(if only_login {
                "250 AUTH LOGIN"
            } else {
                "250 AUTH PLAIN LOGIN"
            });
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
            say("250 ok");
        } else if let Some(t) = cmd.strip_prefix("RCPT TO:") {
            to = t.trim_matches(['<', '>']).to_owned();
            say(if to.starts_with("nobody@") {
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
                .push((from.clone(), to.clone(), data));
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
