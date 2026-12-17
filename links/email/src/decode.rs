//! The JSON this crate reads back: what [`smtp::deliver`](crate::smtp::deliver) answered for
//! a sign-in, the queued message [`mail::request`](crate::mail::request) made, a token
//! endpoint's answer and the token kept in the bot's memo ([`oauth`](crate::oauth)).

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use std::collections::BTreeMap;

use serde_json::Value as Json;
use wyrm_core::Value;
use wyrm_messenger::model::Map;

use crate::mail::File;
use crate::Auth;

/// The bot's `username` after a sign-in: `<login> at <server>`.
pub fn identity(me: &Json) -> String {
    format!(
        "{} at {}",
        me["user"].as_str().unwrap_or(""),
        me["server"].as_str().unwrap_or("")
    )
}

/// One queued message.
pub struct Queued {
    pub to: String,
    pub subject: String,
    pub text: String,
    pub html: bool,
    pub files: Vec<File>,
}

pub fn queued(body: &Json) -> Queued {
    let field = |n: &str| body[n].as_str().unwrap_or_default().to_owned();
    let files = body["files"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|f| {
                    Some(File {
                        name: f["name"].as_str()?.to_owned(),
                        mime: f["mime"].as_str()?.to_owned(),
                        data: B64.decode(f["data"].as_str()?).ok()?,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Queued {
        to: field("to"),
        subject: field("subject"),
        text: field("text"),
        html: body["html"].as_bool().unwrap_or(false),
        files,
    }
}

/// A token endpoint's answer (RFC 6749 §5.1, §5.2).
#[derive(Debug, Default)]
pub struct TokenReply {
    pub access_token: Option<String>,
    pub expires_in_s: Option<u64>,
    pub refresh_token: Option<String>,
    pub error: Option<String>,
    pub error_description: Option<String>,
}

impl TokenReply {
    /// `error` and the start of its description, never a token.
    pub fn error_text(&self) -> String {
        let mut d = self.error_description.clone().unwrap_or_default();
        if let Some((i, _)) = d.char_indices().nth(160) {
            d.truncate(i);
        }
        format!("{} {d}", self.error.as_deref().unwrap_or(""))
            .trim()
            .to_owned()
    }
}

pub fn token_reply(body: &[u8]) -> TokenReply {
    let Ok(j) = serde_json::from_slice::<Json>(body) else {
        return TokenReply::default();
    };
    let text = |n: &str| j[n].as_str().filter(|s| !s.is_empty()).map(str::to_owned);
    TokenReply {
        access_token: text("access_token"),
        // a number, or (some servers) a string of one
        expires_in_s: j["expires_in"]
            .as_u64()
            .or_else(|| j["expires_in"].as_str()?.parse().ok()),
        refresh_token: text("refresh_token"),
        error: text("error"),
        error_description: text("error_description"),
    }
}

/// The kept access token while it is good past `until` (µs).
pub fn kept_token(memo: &Json, until: u64) -> Option<String> {
    let exp = memo["expires_us"].as_u64()?;
    (exp > until).then(|| memo["access_token"].as_str().map(str::to_owned))?
}

/// A bot's `auth` field (password when none is set).
pub fn auth(fields: &BTreeMap<String, String>) -> Auth {
    fields
        .get("auth")
        .and_then(|a| Auth::from_name(a))
        .unwrap_or(Auth::Password)
}

/// The refresh token among a bot's more secrets.
pub fn refresh_token(secrets: &BTreeMap<String, String>) -> Option<&String> {
    secrets.get(crate::oauth::REFRESH_TOKEN)
}

/// The link param `relays`: `host:port` texts, a list or one comma-separated text, lowercase.
pub fn relays(params: &Map) -> Vec<String> {
    let texts: Vec<String> = match params.get(crate::RELAYS) {
        Some(Value::Str(s)) => s.split(',').map(str::to_owned).collect(),
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|v| match v {
                Value::Str(s) => Some(s.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    texts
        .iter()
        .map(|t| t.trim().to_ascii_lowercase())
        .filter(|t| !t.is_empty())
        .collect()
}
