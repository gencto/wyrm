//! `email`: notifications by email (ADR 0069) as a portable link (ADR 0023), on the messenger
//! core (`wyrm-messenger`, ADR 0039). Bots, recipients, templates and the queue are the core's;
//! this crate is SMTP ([`smtp`]) and the message ([`mail`]).
//!
//! - A bot is one account on an SMTP server: `api_url` `smtps://host` (TLS from the start, port
//!   465) or `smtp://host` (port 587, STARTTLS required; plain only to loopback, for a local
//!   relay), `from` (the sender's address) and `user` (the login, when it is not `from`). The
//!   password goes in Set Token: sealed, never shown and never logged; it is only ever sent
//!   inside TLS (or to loopback).
//! - A recipient is one address. A template's `title` is the subject (else the first line of
//!   the text); `plain` or `html` text; a photo, a document or a place becomes a link (an image
//!   in HTML), link buttons become links.
//! - One connection per message: EHLO, STARTTLS, AUTH PLAIN (or LOGIN), MAIL, RCPT, DATA, QUIT.
//!   Test connection signs in and quits, sending nothing.
//! - Send only. No `send_raw`.
//!
//! Embedded as `Portable<EmailLink>`, as a process (`--features process`) or as a WASM
//! component (`--features wasm`).

mod decode;
pub mod mail;
pub mod smtp;

use wyrm_core::weburl::Url;
use wyrm_messenger::api::{BlocksShape, Chat, Fail, Platform, Update};
use wyrm_messenger::model::{is_address, loopback, Endpoint, Format};
use wyrm_messenger::render::Escape;
use wyrm_messenger::Messenger;

/// The link's app.
pub type EmailLink = Messenger<Email>;

pub struct Email;

impl Chat for Email {
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    const PLATFORM: &'static Platform = &EMAIL;
}

pub const EMAIL: Platform = Platform {
    name: "email",
    display: "Email",
    default_api: "",
    api_about: "The SMTP server: smtps://smtp.example.com (TLS, 465) or smtp://smtp.example.com (STARTTLS, 587); plain smtp only to loopback.",
    formats: &[Format::Plain, Format::Html],
    token_about: "The SMTP password (or app password) of the bot's user.",
    token_hint: "token: the password, printable ASCII",
    chat_about: "One email address (ops@example.com).",
    thread_about: "Not used: email has no threads here.",
    raw_about: "Not offered for email.",
    identify: smtp::IDENTIFY,
    inbound: false,
    command_buttons: false,
    blocks: false,
    // one connection per message: a server is paced by its own limits (4xx holds the bot)
    per_chat_us: 0,
    bearer: false,
    url_token: false,
    titles: true,
    sender: true,
    parse_api: parse_smtp,
    deliver: Some(smtp::deliver),
    blocks_about: "",
    blocks_escape: Escape::None,
    blocks_shape: BlocksShape::Array,
    check_token: |_| true,
    check_chat: |c| {
        if is_address(c) {
            Ok(())
        } else {
            Err(format!("chat {c:?}: one email address (name@example.com)"))
        }
    },
    check_thread: |_| Err("thread: email has no threads here".into()),
    path: |base, _token, _method| base.to_owned(),
    request: mail::request,
    // replies are made by `smtp::deliver`, never read as HTTP
    reply: |status, _| Err(Fail::Transient(format!("email: no HTTP ({status})"))),
    message_id: |_| None,
    edit_unchanged: |_| false,
    edit_gone: |_| true,
    identity: decode::identity,
    raw_methods: &[],
    raw_chat_params: &[],
    raw_refused_params: &[],
    poll: |_, _| None,
    updates: |_| Vec::<Update>::new(),
};

wyrm_core::name_enum! {
    /// How a bot reaches its SMTP server.
    pub enum Scheme as "smtp scheme" {
        /// TLS from the first byte (port 465).
        Smtps => "smtps",
        /// Plain, then STARTTLS (port 587); plain throughout only to loopback.
        Smtp => "smtp",
    }
}

/// `smtps://host[:port]` or `smtp://host[:port]` as the bot's endpoint (no path, user or
/// query). An `smtp://` endpoint off loopback is used only after STARTTLS.
fn parse_smtp(url: &str) -> Result<Endpoint, String> {
    const HINT: &str = "api_url: smtps://smtp.example.com or smtp://smtp.example.com:587";
    let u = Url::parse(url.trim()).map_err(|e| format!("{HINT} ({e})"))?;
    let scheme = Scheme::from_name(&u.scheme.to_ascii_lowercase()).ok_or(HINT)?;
    if !u.path.trim_end_matches('/').is_empty() || u.query.is_some() || u.fragment.is_some() {
        return Err(HINT.to_owned());
    }
    let (tls, port) = match scheme {
        Scheme::Smtps => (true, u.port.unwrap_or(465)),
        Scheme::Smtp => (false, u.port.unwrap_or(587)),
    };
    Ok(Endpoint {
        tls,
        host: u.host.text().to_ascii_lowercase(),
        port,
        base: String::new(),
    })
}

/// A plain `smtp://` endpoint must upgrade with STARTTLS before a password goes out.
pub fn needs_starttls(ep: &Endpoint) -> bool {
    !ep.tls && !loopback(&ep.host)
}

// Only on wasm32: natively the exports would be bare global symbols.
#[cfg(all(feature = "wasm", target_arch = "wasm32"))]
wyrm_link_guest::export!(EmailLink);

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;

    #[test]
    fn endpoints() {
        let e = parse_smtp("smtps://smtp.example.com").unwrap();
        assert_eq!(
            (e.tls, e.port, e.host.as_str()),
            (true, 465, "smtp.example.com")
        );
        let e = parse_smtp("smtp://Mail.Example.com:2525/").unwrap();
        assert_eq!(
            (e.tls, e.port, e.host.as_str()),
            (false, 2525, "mail.example.com")
        );
        assert!(needs_starttls(&e));
        assert!(!needs_starttls(&parse_smtp("smtp://127.0.0.1:25").unwrap()));
        for bad in [
            "https://x.example",
            "smtp://u@x.example",
            "smtp://x.example/p",
            "x",
        ] {
            assert!(parse_smtp(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn recipients_are_addresses() {
        assert!((EMAIL.check_chat)("ops@example.com").is_ok());
        for bad in [
            "ops",
            "a b@example.com",
            "<a@example.com>",
            "a@b",
            "a@example.com,b@example.com",
        ] {
            assert!((EMAIL.check_chat)(bad).is_err(), "{bad}");
        }
    }
}
