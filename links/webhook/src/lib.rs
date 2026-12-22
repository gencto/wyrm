//! `webhook`: generic outgoing webhooks (ADR 0069) as a portable link (ADR 0023), on the
//! messenger core (`wyrm-messenger`, ADR 0039). Bots, recipients, templates and the queue are the
//! core's; this crate is the request a webhook gets and what its answers mean.
//!
//! - A bot is one webhook URL (n8n, Node-RED, Home Assistant, Zapier, an own service). The whole
//!   URL is the bot's secret (Set Token): it often holds the only credential in its path or
//!   query, so it is sealed, never shown and never logged. Its scheme, host and port must be the
//!   bot's `api_url`, which `net` covers.
//! - Every message is one `POST` of JSON `wyrm-message/1` ([`message`]): `to` (the recipient's
//!   chat, a label the receiver routes by), `thread`, `title`, `text`, `format`, `kind`,
//!   `media`, `lat`/`lon`, `buttons` (links), `silent`, `data` (a template's `blocks`: any JSON
//!   with placeholders), `origin`.
//! - Send only: a webhook answers, it does not talk back. No edits in place.
//! - `send_raw {method: "post", params}`: the JSON as given (config).
//! - Optionally signed ([`sign`]): an HMAC-SHA-256 over the timestamp and the body, in one
//!   header (`hmac`) or as Standard Webhooks (`standard`); the secret sealed in the store.
//!
//! Embedded as `Portable<WebhookLink>`, as a process (`--features process`) or as a WASM
//! component (`--features wasm`).

mod decode;
pub mod sign;

use serde_json::{json, Map as JsonMap, Value as Json};
use wyrm_messenger::api::{
    parse_json, BlocksShape, Body, BotField, Chat, Extra, Fail, Outgoing, Platform, RawMethod,
    SecretField, Update, NO_PARAMS,
};
use wyrm_messenger::model::{parse_api, Format};
use wyrm_messenger::render::{self, Escape};
use wyrm_messenger::Messenger;

/// The schema name of the JSON a webhook gets.
pub const SCHEMA: &str = "wyrm-message/1";
/// The longest `text` a webhook gets.
pub const TEXT_MAX: usize = 32 << 10;

/// The link's app.
pub type WebhookLink = Messenger<Webhook>;

pub struct Webhook;

impl Chat for Webhook {
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    const PLATFORM: &'static Platform = &WEBHOOK;
}

pub const WEBHOOK: Platform = Platform {
    name: "webhook",
    display: "Webhook",
    default_api: "",
    api_about: "The webhook's origin (https://hooks.example.com); the whole URL goes in Set token.",
    formats: &[Format::Plain, Format::Html],
    token_about: "The webhook's whole URL (https://…): its path or query is often its only secret.",
    token_hint: "token: the webhook's URL, https://<the bot's API host>/…",
    chat_about: "A name the receiver routes by, sent as `to` (alerts, plant-1).",
    thread_about: "A name sent as `thread`.",
    raw_about: "post: the JSON params as the request body.",
    identify: "",
    inbound: false,
    command_buttons: false,
    blocks: true,
    per_chat_us: 0,
    bearer: false,
    url_token: true,
    titles: true,
    sender: false,
    parse_api,
    deliver: None,
    blocks_about: "JSON sent as `data` (an object or an array); placeholders inside JSON strings.",
    blocks_escape: Escape::Json,
    blocks_shape: BlocksShape::Any,
    check_token: |_| true,
    check_chat: check_label,
    check_thread: check_label,
    path: |base, _token, _method| base.to_owned(),
    request: message,
    reply: hook_reply,
    message_id: |_| None,
    edit_unchanged: |_| false,
    edit_gone: |_| true,
    identity: |_| "webhook".to_owned(),
    raw_methods: RAW_METHODS,
    raw_chat_params: NO_PARAMS,
    raw_refused_params: NO_PARAMS,
    poll: |_, _| None,
    updates: |_| Vec::<Update>::new(),
    extra: Extra {
        bot_fields: &[
            BotField {
                name: "signature",
                display: "Signature",
                about: "none; hmac: one header t=<unix>,v1=<hex HMAC-SHA-256 of \"<t>.<body>\">; standard: Standard Webhooks (webhook-id, webhook-timestamp, webhook-signature). The secret goes in Set token: signing_secret.",
                choices: sign::Signature::NAMES,
                default: "none",
            },
            BotField {
                name: "signature_header",
                display: "Signature header",
                about: "hmac: the header's name (X-Wyrm-Signature).",
                choices: &[],
                default: "",
            },
        ],
        secrets: &[SecretField {
            name: sign::SIGNING_SECRET,
            display: "Signing secret",
            about: "The secret requests are signed with (standard: whsec_<base64>).",
        }],
        check_bot: sign::CHECK_BOT,
        headers: Some(sign::HEADERS),
        ..Extra::NONE
    },
};

/// `send_raw` posts its params as they are: the webhook has no chats to check.
const RAW_METHODS: &[RawMethod] = &[RawMethod::plain("post")];

/// A recipient's chat or thread: a label of 1–128 printable bytes, no space.
fn check_label(c: &str) -> Result<(), String> {
    if !c.is_empty() && c.len() <= 128 && c.bytes().all(|b| b.is_ascii_graphic()) {
        Ok(())
    } else {
        Err(format!("{c:?}: a name of 1–128 printable bytes, no spaces"))
    }
}

/// `(method, body)` of a webhook request: `post` and the JSON `wyrm-message/1`.
pub fn message(m: &Outgoing) -> (String, Json) {
    let mut o = JsonMap::new();
    o.insert("schema".into(), json!(SCHEMA));
    o.insert("to".into(), json!(m.chat));
    if let Some(t) = &m.thread {
        o.insert("thread".into(), json!(t));
    }
    if let Some(t) = &m.title {
        o.insert("title".into(), json!(t));
    }
    let (kind, text, format) = match &m.body {
        Body::Raw { method, params } => return (method.clone(), params.clone()),
        Body::Text { text, format } => ("text", text.clone(), Some(*format)),
        Body::Photo {
            media,
            caption,
            format,
        } => {
            o.insert("media".into(), json!(media));
            ("photo", caption.clone(), Some(*format))
        }
        Body::Document {
            media,
            caption,
            format,
        } => {
            o.insert("media".into(), json!(media));
            ("document", caption.clone(), Some(*format))
        }
        Body::Location { lat, lon } => {
            o.insert("lat".into(), json!(lat));
            o.insert("lon".into(), json!(lon));
            ("location", String::new(), None)
        }
        Body::Blocks { text, blocks } => {
            o.insert("data".into(), blocks.clone());
            ("text", text.clone(), None)
        }
        // nothing to answer or leave on a webhook
        Body::Answer { .. } | Body::Leave => return ("post".into(), Json::Null),
    };
    o.insert("kind".into(), json!(kind));
    o.insert("text".into(), json!(render::cut(&text, TEXT_MAX)));
    o.insert(
        "format".into(),
        json!(format.unwrap_or(Format::Plain).name()),
    );
    let buttons: Vec<Json> = m
        .buttons
        .iter()
        .flatten()
        .filter(|b| b.is_url())
        .map(|b| json!({"label": b.label, "url": b.target}))
        .collect();
    if !buttons.is_empty() {
        o.insert("buttons".into(), Json::Array(buttons));
    }
    o.insert("silent".into(), json!(m.silent));
    o.insert("origin".into(), json!(m.origin));
    ("post".into(), Json::Object(o))
}

/// A webhook's answer: any 2xx is delivered; a URL refused or gone stops the bot (a new URL is
/// a new Set token); 429 holds it; 408 and 5xx are passing faults; any other 4xx refuses this
/// message. An error names the status only: a receiver's error page often repeats the request's
/// path, which is the bot's secret.
pub fn hook_reply(status: u16, body: &[u8]) -> Result<Json, Fail> {
    let said = || format!("webhook {status}");
    match status {
        200..=299 => Ok(parse_json(body).unwrap_or(Json::Null)),
        401 | 403 | 404 | 410 => Err(Fail::Auth(said())),
        429 => Err(Fail::Retry {
            after_ms: 30_000,
            msg: said(),
        }),
        0 | 408 | 500..=599 => Err(Fail::Transient(said())),
        _ => Err(Fail::Rejected(said())),
    }
}

// Only on wasm32: natively the exports would be bare global symbols.
#[cfg(all(feature = "wasm", target_arch = "wasm32"))]
wyrm_link_guest::export!(WebhookLink);

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;
    use wyrm_messenger::model::Button;

    fn msg(body: Body) -> Outgoing {
        let mut o = Outgoing::text("alerts", "", "template t → ops");
        o.title = Some("Boiler".into());
        o.buttons = vec![vec![
            Button {
                label: "Open".into(),
                target: "https://x.example".into(),
            },
            Button {
                label: "Ack".into(),
                target: "/do wy/s/a ack".into(),
            },
        ]];
        o.body = body;
        o
    }

    #[test]
    fn a_message_is_wyrm_message_json() {
        let (method, b) = message(&msg(Body::Text {
            text: "21.5 °C".into(),
            format: Format::Plain,
        }));
        assert_eq!(method, "post");
        assert_eq!(b["schema"], SCHEMA);
        assert_eq!(b["to"], "alerts");
        assert_eq!(b["title"], "Boiler");
        assert_eq!(b["text"], "21.5 °C");
        assert_eq!(b["kind"], "text");
        assert_eq!(b["format"], "plain");
        assert_eq!(b["origin"], "template t → ops");
        // links only: a command means nothing to a webhook
        assert_eq!(
            b["buttons"],
            json!([{"label": "Open", "url": "https://x.example"}])
        );
        let (_, b) = message(&msg(Body::Location {
            lat: 50.4,
            lon: 30.5,
        }));
        assert_eq!(
            (b["kind"].clone(), b["lat"].clone()),
            (json!("location"), json!(50.4))
        );
        let (_, b) = message(&msg(Body::Blocks {
            text: "t".into(),
            blocks: json!({"temp": "21.5"}),
        }));
        assert_eq!(b["data"]["temp"], "21.5");
        let (m, b) = message(&msg(Body::Raw {
            method: "post".into(),
            params: json!({"any": 1}),
        }));
        assert_eq!((m.as_str(), b), ("post", json!({"any": 1})));
    }

    #[test]
    fn answers_are_sorted() {
        assert_eq!(hook_reply(204, b""), Ok(Json::Null));
        assert_eq!(hook_reply(200, br#"{"a":1}"#), Ok(json!({"a": 1})));
        assert!(matches!(hook_reply(404, b""), Err(Fail::Auth(_))));
        assert!(matches!(hook_reply(429, b""), Err(Fail::Retry { .. })));
        assert!(matches!(hook_reply(503, b""), Err(Fail::Transient(_))));
        assert!(
            matches!(hook_reply(400, b"Cannot POST /x"), Err(Fail::Rejected(m)) if m == "webhook 400")
        );
    }

    #[test]
    fn labels() {
        assert!(check_label("plant-1").is_ok());
        assert!(check_label("a b").is_err());
        assert!(check_label("").is_err());
    }
}
