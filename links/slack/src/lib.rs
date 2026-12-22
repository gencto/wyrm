//! `slack`: Slack bots (ADR 0039) as a portable link (ADR 0023), on the messenger core
//! (`wyrm-messenger`). This crate is the Slack Web API and what Slack can do; bots, recipients,
//! templates and the queue are the core's.
//!
//! - Requests: `POST <api>/api/<method>` with `Authorization: Bearer xoxb-…` and JSON;
//!   `chat.postMessage` with mrkdwn (default) or plain text, Block Kit `blocks` from a template,
//!   images as image blocks, link buttons as an actions block, `thread_ts`, unfurls off unless
//!   `preview`.
//! - Send only for now: receiving needs Socket Mode or the Events API (ADR 0039), so a Slack bot
//!   has no chat users, no `/command` buttons and no `user:<name>` recipients.
//! - `send_raw`: `chat.*`, `reactions.*`, `pins.*`, `conversations.info`, `auth.test`.
//!
//! Embedded as `Portable<SlackLink>`, as a process (`--features process`) or as a WASM
//! component (`--features wasm`).

use serde_json::{json, Value as Json};
use wyrm_messenger::api::{
    parse_json, BlocksShape, Body, Chat, Extra, Fail, Outgoing, Platform, RawMethod, Update,
};
use wyrm_messenger::model::{parse_api, Format};
use wyrm_messenger::render::Escape;
use wyrm_messenger::{render, Messenger};

/// Slack's limit on `text`.
pub const SLACK_TEXT_MAX: usize = 40_000;

/// The link's app.
pub type SlackLink = Messenger<Slack>;

pub struct Slack;

impl Chat for Slack {
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    const PLATFORM: &'static Platform = &SLACK;
}

pub const SLACK: Platform = Platform {
    name: "slack",
    display: "Slack",
    default_api: "https://slack.com",
    api_about: "Default https://slack.com.",
    formats: &[Format::Mrkdwn, Format::Plain],
    token_about: "The bot user OAuth token (xoxb-…), scope chat:write.",
    token_hint: "token: a bot token, xoxb-…",
    chat_about: "A channel id (C0123456789); invite the bot to the channel.",
    thread_about: "A thread_ts to reply in.",
    raw_about: "A Web API method: chat.update, reactions.add, pins.add, …",
    identify: "auth.test",
    inbound: false,
    command_buttons: false,
    blocks: true,
    // Slack paces per workspace (429 holds the bot), not per channel
    per_chat_us: 0,
    bearer: true,
    url_token: false,
    titles: false,
    sender: false,
    parse_api,
    deliver: None,
    blocks_about: "Block Kit JSON (an array); placeholders inside JSON strings.",
    blocks_escape: Escape::JsonMrkdwn,
    blocks_shape: BlocksShape::Array,
    check_token: |t| t.starts_with("xox"),
    check_chat,
    check_thread,
    path: |base, _token, method| format!("{base}/api/{method}"),
    request: slack,
    reply: slack_reply,
    message_id: slack_message_id,
    // chat.update of the same text succeeds
    edit_unchanged: |_| false,
    edit_gone: |m| {
        m.contains("message_not_found")
            || m.contains("cant_update_message")
            || m.contains("edit_window_closed")
    },
    identity: |me| {
        format!(
            "{} ({})",
            me["user"].as_str().unwrap_or(""),
            me["team"].as_str().unwrap_or("")
        )
    },
    raw_methods: RAW_METHODS,
    // every Web API param that names a conversation or an account
    raw_chat_params: &[Param::Channel, Param::ChannelId, Param::User, Param::Users],
    // a file or a comment names no channel the link can check
    raw_refused_params: &[Param::File, Param::FileComment],
    poll: |_, _| None,
    updates: |_| Vec::<Update>::new(),
    extra: Extra::NONE,
};

fn check_chat(chat: &str) -> Result<(), String> {
    if (2..=32).contains(&chat.len())
        && chat
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    {
        Ok(())
    } else {
        Err(format!("chat {chat:?}: a channel id (C0123456789)"))
    }
}

fn check_thread(t: &str) -> Result<(), String> {
    let ok = t.split_once('.').is_some_and(|(a, b)| {
        !a.is_empty() && !b.is_empty() && a.bytes().chain(b.bytes()).all(|c| c.is_ascii_digit())
    });
    if ok {
        Ok(())
    } else {
        Err("thread: a thread_ts (1700000000.000100)".into())
    }
}

wyrm_core::name_enum! {
    /// The Web API params `send_raw` knows by name: those that name a conversation or an
    /// account, and those that name what the link cannot check.
    enum Param as "Web API param" without codec {
        Channel => "channel",
        ChannelId => "channel_id",
        User => "user",
        Users => "users",
        File => "file",
        FileComment => "file_comment",
    }
}

const CHANNEL: &[Param; 1] = &[Param::Channel];

/// What `send_raw` may call, by exact name (fail closed): messages, reactions and pins in a
/// recipient's channel, the channel's info, the token's identity.
const RAW_METHODS: &[RawMethod] = &[
    RawMethod::new("chat.postMessage", CHANNEL),
    RawMethod::new("chat.update", CHANNEL),
    RawMethod::new("chat.delete", CHANNEL),
    RawMethod::new("chat.meMessage", CHANNEL),
    RawMethod::new("chat.getPermalink", CHANNEL),
    RawMethod::new("chat.scheduleMessage", CHANNEL),
    RawMethod::new("chat.deleteScheduledMessage", CHANNEL),
    RawMethod::new("reactions.add", CHANNEL),
    RawMethod::new("reactions.remove", CHANNEL),
    RawMethod::new("reactions.get", CHANNEL),
    RawMethod::new("pins.add", CHANNEL),
    RawMethod::new("pins.remove", CHANNEL),
    RawMethod::new("pins.list", CHANNEL),
    RawMethod::new("conversations.info", CHANNEL),
    RawMethod::plain("auth.test"),
];

/// `(method, body)` of a Slack request.
pub fn slack(m: &Outgoing) -> (String, Json) {
    let mut o = serde_json::Map::new();
    o.insert("channel".into(), json!(m.chat));
    let mut blocks: Vec<Json> = Vec::new();
    let (text, mrkdwn) = match &m.body {
        Body::Raw { method, params } => return (method.clone(), params.clone()),
        Body::Text { text, format } => (text.clone(), *format == Format::Mrkdwn),
        Body::Blocks { text, blocks: b } => {
            if let Json::Array(a) = b {
                blocks.extend(a.iter().cloned());
            }
            (text.clone(), true)
        }
        Body::Photo {
            media,
            caption,
            format,
        } => {
            blocks.push(json!({
                "type": "image",
                "image_url": media,
                "alt_text": if caption.is_empty() { "image" } else { caption.as_str() },
            }));
            (
                if caption.is_empty() { media.clone() } else { caption.clone() },
                *format == Format::Mrkdwn,
            )
        }
        Body::Document {
            media,
            caption,
            format,
        } => (
            if caption.is_empty() {
                format!("<{media}>")
            } else {
                format!("{caption}\n<{media}>")
            },
            *format == Format::Mrkdwn,
        ),
        Body::Location { lat, lon } => (
            format!("<https://www.openstreetmap.org/?mlat={lat}&mlon={lon}#map=16/{lat}/{lon}|{lat}, {lon}>"),
            true,
        ),
        Body::Answer { .. } | Body::Leave => return ("auth.test".into(), json!({})),
    };
    o.insert("text".into(), json!(render::cut(&text, SLACK_TEXT_MAX)));
    o.insert("mrkdwn".into(), json!(mrkdwn));
    if !m.buttons.is_empty() {
        let elements: Vec<Json> = m
            .buttons
            .iter()
            .flatten()
            .filter(|b| b.is_url())
            .map(|b| {
                json!({
                    "type": "button",
                    "text": { "type": "plain_text", "text": b.label },
                    "url": b.target,
                })
            })
            .collect();
        if !elements.is_empty() {
            if blocks.is_empty() {
                blocks.push(json!({
                    "type": "section",
                    "text": { "type": if mrkdwn { "mrkdwn" } else { "plain_text" }, "text": render::cut(&text, 3000) },
                }));
            }
            blocks.push(json!({ "type": "actions", "elements": elements }));
        }
    }
    if !blocks.is_empty() {
        o.insert("blocks".into(), Json::Array(blocks));
    }
    if let Some(ts) = m.edit.as_ref().filter(|_| m.editable()) {
        // an edit in place: the message keeps its thread and its unfurls
        o.insert("ts".into(), json!(ts));
        return ("chat.update".into(), Json::Object(o));
    }
    if let Some(t) = &m.thread {
        o.insert("thread_ts".into(), json!(t));
    }
    o.insert("unfurl_links".into(), json!(m.preview));
    o.insert("unfurl_media".into(), json!(m.preview));
    ("chat.postMessage".into(), Json::Object(o))
}

/// The `ts` of a posted message (Slack names a message by its channel and `ts`).
fn slack_message_id(reply: &Json) -> Option<String> {
    reply["ts"].as_str().map(str::to_owned)
}

/// A Slack reply: HTTP 200 with `{ok: true, …}` or `{ok: false, error}`.
pub fn slack_reply(status: u16, body: &[u8]) -> Result<Json, Fail> {
    if status == 429 {
        return Err(Fail::Retry {
            after_ms: 30_000,
            msg: "slack 429: rate limited".into(),
        });
    }
    if status >= 500 || status == 0 {
        return Err(Fail::Transient(format!("slack {status}")));
    }
    let Some(j) = parse_json(body) else {
        return Err(Fail::Transient(format!("slack {status}: not JSON")));
    };
    if j["ok"] == json!(true) {
        return Ok(j);
    }
    let err = j["error"].as_str().unwrap_or("unknown_error").to_owned();
    let msg = format!("slack: {err}");
    use self::SlackError as E;
    Err(match E::from_name(&err) {
        Some(
            E::InvalidAuth
            | E::NotAuthed
            | E::TokenRevoked
            | E::TokenExpired
            | E::AccountInactive
            | E::MissingScope,
        ) => Fail::Auth(msg),
        Some(E::Ratelimited) => Fail::Retry {
            after_ms: 30_000,
            msg,
        },
        Some(E::InternalError | E::FatalError | E::ServiceUnavailable | E::RequestTimeout) => {
            Fail::Transient(msg)
        }
        // every other error is about this request
        None => Fail::Rejected(msg),
    })
}

wyrm_core::name_enum! {
    /// The Web API errors that are not about the request itself: the token,
    /// the rate limit, the service.
    enum SlackError as "slack error" without codec {
        InvalidAuth => "invalid_auth",
        NotAuthed => "not_authed",
        TokenRevoked => "token_revoked",
        TokenExpired => "token_expired",
        AccountInactive => "account_inactive",
        MissingScope => "missing_scope",
        Ratelimited => "ratelimited",
        InternalError => "internal_error",
        FatalError => "fatal_error",
        ServiceUnavailable => "service_unavailable",
        RequestTimeout => "request_timeout",
    }
}

// Only on wasm32: natively the exports would be bare global symbols.
#[cfg(all(feature = "wasm", target_arch = "wasm32"))]
wyrm_link_guest::export!(SlackLink);

#[cfg(test)]
mod tests {
    use super::*;
    use wyrm_messenger::model::Button;

    fn msg(body: Body) -> Outgoing {
        Outgoing {
            title: None,
            edit: None,
            slot: None,
            recipient: None,
            chat: "-100123".into(),
            thread: Some("7".into()),
            body,
            buttons: vec![vec![
                Button {
                    label: "Open".into(),
                    target: "https://x.example".into(),
                },
                Button {
                    label: "Ack".into(),
                    target: "/do wy/s/a ack".into(),
                },
            ]],
            silent: true,
            protect: true,
            preview: false,
            origin: "t".into(),
            attempts: 0,
            attachments: Vec::new(),
        }
    }

    /// `send {update}`: an edit in place is `chat.update` of the message's `ts`, without a thread
    /// or unfurl settings (the message keeps those it was posted with).
    #[test]
    fn an_edit_is_chat_update() {
        let mut m = msg(Body::Text {
            text: "2/3".into(),
            format: Format::Plain,
        });
        m.edit = Some("1700000000.000100".into());
        let (method, body) = slack(&m);
        assert_eq!(method, "chat.update");
        assert_eq!(body["ts"], "1700000000.000100");
        assert_eq!(body["text"], "2/3");
        assert!(body.get("thread_ts").is_none());
        assert_eq!(
            slack_message_id(&json!({"ok": true, "ts": "1.2"})),
            Some("1.2".into())
        );
        assert!((SLACK.edit_gone)("slack: message_not_found"));
    }

    #[test]
    fn slack_requests() {
        let mut o = msg(Body::Text {
            text: "*hi*".into(),
            format: Format::Mrkdwn,
        });
        o.chat = "C0123".into();
        o.thread = Some("1700000000.000100".into());
        let (m, b) = slack(&o);
        assert_eq!(m, "chat.postMessage");
        assert_eq!(b["channel"], "C0123");
        assert_eq!(b["mrkdwn"], true);
        assert_eq!(b["thread_ts"], "1700000000.000100");
        // link buttons become an actions block; command buttons are not for Slack
        assert_eq!(b["blocks"][1]["elements"].as_array().unwrap().len(), 1);
        assert_eq!(b["unfurl_links"], false);
    }
    #[test]
    fn replies_are_sorted() {
        assert!(slack_reply(200, br#"{"ok":true,"ts":"1.2"}"#).is_ok());
        assert!(matches!(
            slack_reply(200, br#"{"ok":false,"error":"invalid_auth"}"#),
            Err(Fail::Auth(_))
        ));
        assert!(matches!(
            slack_reply(200, br#"{"ok":false,"error":"channel_not_found"}"#),
            Err(Fail::Rejected(_))
        ));
        assert!(matches!(
            slack_reply(200, br#"{"ok":false,"error":"ratelimited"}"#),
            Err(Fail::Retry { .. })
        ));
        assert!(matches!(slack_reply(429, b""), Err(Fail::Retry { .. })));
        assert!(matches!(slack_reply(503, b""), Err(Fail::Transient(_))));
    }
    #[test]
    fn raw_methods_are_bounded() {
        assert!(SLACK.raw_method_allowed("chat.update").is_ok());
        assert!(SLACK.raw_method_allowed("users.list").is_err());
        // names a prefix list would have let through
        for m in ["chat.postEphemeral", "chat.unfurl", "conversations.open"] {
            assert!(SLACK.raw_method_allowed(m).is_err(), "{m}");
        }
    }
    #[test]
    fn raw_requests_name_every_channel_and_fail_closed() {
        let m = |n| SLACK.raw_method_allowed(n).unwrap();
        let chats = |n, p: Json| SLACK.raw_chats(m(n), &p);
        assert_eq!(
            chats(
                "chat.update",
                json!({"channel": "C1", "ts": "1.2", "text": "x"})
            ),
            Ok(vec!["C1".to_owned()])
        );
        assert_eq!(
            chats("chat.postMessage", json!({"channel": "C1", "user": "U9"})),
            Ok(vec!["C1".to_owned(), "U9".to_owned()])
        );
        assert!(chats("reactions.add", json!({"name": "eyes", "timestamp": "1.2"})).is_err());
        assert!(chats("reactions.get", json!({"channel": "C1", "file": "F1"})).is_err());
        assert_eq!(chats("auth.test", json!({})), Ok(vec![]));
    }
}
