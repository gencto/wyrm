//! `email`: notifications by email (ADR 0069) as a portable link (ADR 0023), on the messenger
//! core (`wyrm-messenger`, ADR 0039). Bots, recipients, templates and the queue are the core's;
//! this crate is SMTP ([`smtp`]) and the message ([`mail`]).
//!
//! - A bot is one account on an SMTP server: `api_url` `smtps://host` (TLS from the start, port
//!   465) or `smtp://host` (port 587, STARTTLS required; plain only to loopback, for a local
//!   relay), `from` (the sender's address) and `user` (the login, when it is not `from`).
//! - `auth`: `password` (Set Token; AUTH PLAIN, else LOGIN), `xoauth2` (an access token from
//!   `token_url`, [`oauth`]; Set Token = the client secret, plus `refresh_token`) or `none`
//!   (only to a relay the link param `relays` names). Secrets are sealed, never shown or logged,
//!   and only ever sent inside TLS (or to loopback).
//! - A recipient is up to 10 addresses (`cc:` and `bcc:` mark copies). A template's `title` is
//!   the subject (else the first line of the text); `plain` or `html` text; a photo, a document
//!   or a place becomes a link (an image in HTML), link buttons become links; files (`attach`,
//!   a send's `file`) become MIME parts.
//! - One connection per message: EHLO, STARTTLS, AUTH, MAIL, RCPT per address, DATA, QUIT.
//!   Test connection signs in and quits, sending nothing.
//! - Send only. No `send_raw`.
//!
//! Embedded as `Portable<EmailLink>`, as a process (`--features process`) or as a WASM
//! component (`--features wasm`).

mod decode;
pub mod mail;
pub mod oauth;
pub mod smtp;

use wyrm_core::weburl::Url;
use wyrm_messenger::api::{
    BlocksShape, BotField, Chat, Extra, Fail, Platform, SecretField, Update, NO_PARAMS,
};
use wyrm_messenger::error::ModelError;
use wyrm_messenger::model::{check_net, loopback, parse_api, BotDef, Endpoint, Format, Map};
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
    token_about: "The SMTP password (or app password) of the bot's user; with auth xoauth2 the client secret.",
    token_hint: "token: the password or client secret, printable ASCII",
    chat_about: "Addresses, comma separated, ≤ 10: ops@example.com, cc:lead@example.com, bcc:audit@example.com.",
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
    parse_api: |url| parse_smtp(url).map_err(ModelError::Platform),
    deliver: Some(smtp::deliver),
    blocks_about: "",
    blocks_escape: Escape::None,
    blocks_shape: BlocksShape::Array,
    check_token: |_| true,
    check_chat: |c| mail::Rcpts::parse(c).map(|_| ()).map_err(|e| e.0),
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
    raw_chat_params: NO_PARAMS,
    raw_refused_params: NO_PARAMS,
    poll: |_, _| None,
    updates: |_| Vec::<Update>::new(),
    extra: Extra {
        attachments: true,
        bot_fields: &[
            BotField {
                name: "auth",
                display: "Sign-in",
                about: "password: AUTH PLAIN/LOGIN with Set Token; xoauth2: an access token from Token URL (Microsoft 365, Gmail); none: a relay the link's relays param names.",
                choices: Auth::NAMES,
                default: "password",
            },
            BotField {
                name: "token_url",
                display: "Token URL",
                about: "xoauth2: https://login.microsoftonline.com/<tenant>/oauth2/v2.0/token or https://oauth2.googleapis.com/token.",
                choices: &[],
                default: "",
            },
            BotField {
                name: "client_id",
                display: "Client ID",
                about: "xoauth2: the app's client id (the client secret goes in Set Token).",
                choices: &[],
                default: "",
            },
            BotField {
                name: "scope",
                display: "Scope",
                about: "xoauth2: https://outlook.office365.com/.default (client credentials) or https://mail.google.com/.",
                choices: &[],
                default: "",
            },
            BotField {
                name: "grant",
                display: "Grant",
                about: "xoauth2: client_credentials (Microsoft 365 app access) or refresh_token (Set Token's refresh token; Gmail).",
                choices: Grant::NAMES,
                default: "client_credentials",
            },
        ],
        secrets: &[SecretField {
            name: oauth::REFRESH_TOKEN,
            display: "Refresh token",
            about: "xoauth2 with grant refresh_token: the refresh token.",
        }],
        link_params: &[RELAYS],
        check_bot,
        needs_token: |def| auth_of(def) != Auth::None,
        headers: None,
    },
};

/// The link param (bootstrap, admin only) that names the SMTP relays a bot may use without a
/// login: `host:port` each, a list or one comma-separated text.
pub const RELAYS: &str = "relays";

wyrm_core::name_enum! {
    /// How a bot signs in to its SMTP server.
    pub enum Auth as "smtp auth" {
        /// AUTH PLAIN, else LOGIN, with Set Token's password.
        Password => "password",
        /// AUTH XOAUTH2 with an access token from the bot's token endpoint.
        Xoauth2 => "xoauth2",
        /// No login: only to a relay the link's `relays` param names.
        None => "none",
    }
}

wyrm_core::name_enum! {
    /// How an XOAUTH2 bot gets its access token (RFC 6749).
    pub enum Grant as "oauth grant" {
        ClientCredentials => "client_credentials",
        RefreshToken => "refresh_token",
    }
}

fn auth_of(def: &BotDef) -> Auth {
    decode::auth(&def.more)
}

/// The endpoint is a relay the link's params name (`host:port`, the port required).
pub fn relay_allowed(ep: &Endpoint, params: &Map) -> bool {
    let me = format!("{}:{}", ep.host, ep.port);
    decode::relays(params).contains(&me)
}

/// Add's and Edit's checks across the bot's fields and the link's params.
fn check_bot(def: &BotDef, net: Option<&str>, params: &Map) -> Result<(), String> {
    let field = |n: &str| def.more.get(n).map(String::as_str).unwrap_or("");
    match auth_of(def) {
        Auth::Password => Ok(()),
        Auth::None => {
            if relay_allowed(&def.endpoint, params) {
                Ok(())
            } else {
                Err(format!(
                    "auth none: {}:{} is not a relay the link's params name (relays: [\"{}:{}\"], admin only)",
                    def.endpoint.host, def.endpoint.port, def.endpoint.host, def.endpoint.port
                ))
            }
        }
        Auth::Xoauth2 => {
            if field("client_id").is_empty() {
                return Err("client_id: required for xoauth2".into());
            }
            let url = field("token_url");
            if url.is_empty() {
                return Err("token_url: required for xoauth2".into());
            }
            let ep = parse_api(url).map_err(|e| e.to_string().replace("api_url", "token_url"))?;
            if let Some(net) = net {
                check_net(net, &ep)?;
            }
            Ok(())
        }
    }
}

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
        assert!((EMAIL.check_chat)("a@example.com, cc:b@example.com").is_ok());
        for bad in [
            "ops",
            "a b@example.com",
            "<a@example.com>",
            "a@b",
            "a@example.com;b@example.com",
        ] {
            assert!((EMAIL.check_chat)(bad).is_err(), "{bad}");
        }
    }
}
