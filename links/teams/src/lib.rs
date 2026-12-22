//! `teams`: Microsoft Teams channels and chats (ADR 0069) as a portable link (ADR 0023), on the
//! messenger core (`wyrm-messenger`, ADR 0039). Bots, recipients, templates and the queue are the
//! core's; this crate is the card Teams gets and what its answers mean.
//!
//! - A bot is one Teams workflow (Power Automate "Post to a channel when a webhook request is
//!   received", the replacement of the retired Office 365 connectors): the workflow decides the
//!   channel or chat. The workflow's whole URL is the bot's secret (Set Token): its `sig` is
//!   the only credential, so it is sealed, never shown and never logged. Its scheme, host and
//!   port must be the bot's `api_url`, which `net` covers.
//! - Every message is one `POST` of a `message` with one Adaptive Card 1.4 ([`card`]): the
//!   `title` as a heading, the text as a wrapped `TextBlock` (Teams renders its markdown
//!   subset; values are not escaped), a photo as an `Image`, a template's `blocks` as more card
//!   body elements, links and a document or a map as `Action.OpenUrl`.
//! - Send only: a workflow does not talk back. No edits in place.
//! - `send_raw {method: "post", params}`: the JSON as given (config): a card of one's own.
//!
//! Embedded as `Portable<TeamsLink>`, as a process (`--features process`) or as a WASM
//! component (`--features wasm`).

use serde_json::{json, Value as Json};
use wyrm_messenger::api::{
    parse_json, BlocksShape, Body, Chat, Extra, Fail, Outgoing, Platform, RawMethod, Update,
    NO_PARAMS,
};
use wyrm_messenger::model::{parse_api, Format};
use wyrm_messenger::render::{self, Escape};
use wyrm_messenger::Messenger;

/// Teams takes messages of about 28 KB: the text is cut well below.
pub const TEXT_MAX: usize = 20_000;
/// The Adaptive Card version every Teams client renders.
pub const CARD_VERSION: &str = "1.4";

/// The link's app.
pub type TeamsLink = Messenger<Teams>;

mod decode;

pub struct Teams;

impl Chat for Teams {
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    const PLATFORM: &'static Platform = &TEAMS;
}

pub const TEAMS: Platform = Platform {
    name: "teams",
    display: "Teams",
    default_api: "",
    api_about: "The workflow URL's origin (https://….logic.azure.com or https://….powerplatform.com); the whole URL goes in Set token.",
    formats: &[Format::Plain],
    token_about: "The workflow's whole URL (Teams › Workflows › Post to a channel when a webhook request is received): its sig is the secret.",
    token_hint: "token: the workflow's URL, https://<the bot's API host>/…&sig=…",
    chat_about: "A name for the channel or chat the workflow posts to (the workflow decides where).",
    thread_about: "Not used: a workflow decides where it posts.",
    raw_about: "post: the JSON params as the request body (a message with a card of one's own).",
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
    blocks_about: "Adaptive Card body elements (a JSON array), after the text; placeholders inside JSON strings.",
    blocks_escape: Escape::Json,
    blocks_shape: BlocksShape::Array,
    check_token: |t| t.contains("sig="),
    check_chat,
    check_thread: |_| Err("thread: a Teams workflow decides where it posts".into()),
    path: |base, _token, _method| base.to_owned(),
    request: card,
    reply: teams_reply,
    message_id: |_| None,
    edit_unchanged: |_| false,
    edit_gone: |_| true,
    identity: |_| "Teams workflow".to_owned(),
    raw_methods: RAW_METHODS,
    raw_chat_params: NO_PARAMS,
    raw_refused_params: NO_PARAMS,
    poll: |_, _| None,
    updates: |_| Vec::<Update>::new(),
    extra: Extra::NONE,
};

/// `send_raw` posts its params as they are: the workflow has no chats to check.
const RAW_METHODS: &[RawMethod] = &[RawMethod::plain("post")];

/// A recipient's chat: a name of 1–128 printable bytes, no space.
fn check_chat(c: &str) -> Result<(), String> {
    if !c.is_empty() && c.len() <= 128 && c.bytes().all(|b| b.is_ascii_graphic()) {
        Ok(())
    } else {
        Err(format!(
            "chat {c:?}: a name of 1–128 printable bytes, no spaces"
        ))
    }
}

fn text_block(text: &str) -> Json {
    json!({"type": "TextBlock", "text": render::cut(text, TEXT_MAX), "wrap": true})
}

fn open_url(title: &str, url: &str) -> Json {
    json!({"type": "Action.OpenUrl", "title": title, "url": url})
}

/// `(method, body)` of a Teams request: `post` and a `message` with one Adaptive Card.
pub fn card(m: &Outgoing) -> (String, Json) {
    let mut body: Vec<Json> = Vec::new();
    let mut actions: Vec<Json> = Vec::new();
    if let Some(t) = &m.title {
        body.push(json!({
            "type": "TextBlock",
            "text": t,
            "size": "Large",
            "weight": "Bolder",
            "wrap": true,
        }));
    }
    match &m.body {
        Body::Raw { method, params } => return (method.clone(), params.clone()),
        Body::Text { text, .. } => body.push(text_block(text)),
        Body::Photo { media, caption, .. } => {
            body.push(json!({
                "type": "Image",
                "url": media,
                "altText": if caption.is_empty() { "image" } else { caption.as_str() },
            }));
            if !caption.is_empty() {
                body.push(text_block(caption));
            }
        }
        Body::Document { media, caption, .. } => {
            if !caption.is_empty() {
                body.push(text_block(caption));
            }
            actions.push(open_url("Open document", media));
        }
        Body::Location { lat, lon } => {
            body.push(text_block(&format!("{lat}, {lon}")));
            actions.push(open_url(
                "Open map",
                &format!("https://www.openstreetmap.org/#map=16/{lat}/{lon}"),
            ));
        }
        Body::Blocks { text, blocks } => {
            if !text.is_empty() {
                body.push(text_block(text));
            }
            if let Json::Array(a) = blocks {
                body.extend(a.iter().cloned());
            }
        }
        // nothing to answer or leave on a workflow
        Body::Answer { .. } | Body::Leave => return ("post".into(), Json::Null),
    }
    actions.extend(
        m.buttons
            .iter()
            .flatten()
            .filter(|b| b.is_url())
            .map(|b| open_url(&b.label, &b.target)),
    );
    let mut content = serde_json::Map::new();
    content.insert(
        "$schema".into(),
        json!("http://adaptivecards.io/schemas/adaptive-card.json"),
    );
    content.insert("type".into(), json!("AdaptiveCard"));
    content.insert("version".into(), json!(CARD_VERSION));
    content.insert("body".into(), Json::Array(body));
    content.insert("msteams".into(), json!({"width": "Full"}));
    if !actions.is_empty() {
        content.insert("actions".into(), Json::Array(actions));
    }
    (
        "post".into(),
        json!({
            "type": "message",
            "attachments": [{
                "contentType": "application/vnd.microsoft.card.adaptive",
                "contentUrl": null,
                "content": content,
            }],
        }),
    )
}

/// A workflow's answer: 2xx (202 Accepted) is delivered; a URL refused or gone stops the bot;
/// 429 holds it; 408 and 5xx are passing faults; any other 4xx (a card it cannot take) refuses
/// this message, with Power Automate's `error.message`. No other text of an answer is shown: an
/// error page may repeat the request's path, which is the bot's secret.
pub fn teams_reply(status: u16, body: &[u8]) -> Result<Json, Fail> {
    let said = || format!("teams {status}");
    match status {
        200..=299 => Ok(parse_json(body).unwrap_or(Json::Null)),
        401 | 403 | 404 | 410 => Err(Fail::Auth(said())),
        429 => Err(Fail::Retry {
            after_ms: 30_000,
            msg: said(),
        }),
        0 | 408 | 500..=599 => Err(Fail::Transient(said())),
        _ => Err(Fail::Rejected(
            match parse_json(body).as_ref().and_then(decode::error_message) {
                Some(m) => format!("teams {status}: {}", render::cut(&m, 200)),
                None => said(),
            },
        )),
    }
}

// Only on wasm32: natively the exports would be bare global symbols.
#[cfg(all(feature = "wasm", target_arch = "wasm32"))]
wyrm_link_guest::export!(TeamsLink);

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;
    use wyrm_messenger::model::Button;

    fn msg(body: Body) -> Outgoing {
        let mut o = Outgoing::text("ops", "", "t");
        o.title = Some("Boiler 2".into());
        o.buttons = vec![vec![Button {
            label: "Trend".into(),
            target: "https://studio.example/t".into(),
        }]];
        o.body = body;
        o
    }

    #[test]
    fn a_message_is_one_adaptive_card() {
        let (method, b) = card(&msg(Body::Text {
            text: "**21.5** °C".into(),
            format: Format::Plain,
        }));
        assert_eq!(method, "post");
        assert_eq!(b["type"], "message");
        let a = &b["attachments"][0];
        assert_eq!(a["contentType"], "application/vnd.microsoft.card.adaptive");
        let c = &a["content"];
        assert_eq!(
            (c["type"].clone(), c["version"].clone()),
            (json!("AdaptiveCard"), json!("1.4"))
        );
        assert_eq!(c["body"][0]["text"], "Boiler 2");
        assert_eq!(c["body"][0]["weight"], "Bolder");
        assert_eq!(c["body"][1]["text"], "**21.5** °C");
        assert_eq!(c["actions"][0]["type"], "Action.OpenUrl");
        assert_eq!(c["actions"][0]["url"], "https://studio.example/t");
    }

    #[test]
    fn photos_documents_places_and_blocks() {
        let (_, b) = card(&msg(Body::Photo {
            media: "https://x/p.png".into(),
            caption: "cam".into(),
            format: Format::Plain,
        }));
        let c = &b["attachments"][0]["content"];
        assert_eq!(c["body"][1]["type"], "Image");
        assert_eq!(c["body"][2]["text"], "cam");
        let (_, b) = card(&msg(Body::Location {
            lat: 50.4,
            lon: 30.5,
        }));
        let c = &b["attachments"][0]["content"];
        assert!(c["actions"][0]["url"]
            .as_str()
            .unwrap()
            .ends_with("/50.4/30.5"));
        let (_, b) = card(&msg(Body::Blocks {
            text: String::new(),
            blocks: json!([{"type": "FactSet", "facts": [{"title": "T", "value": "21"}]}]),
        }));
        let c = &b["attachments"][0]["content"];
        assert_eq!(c["body"][1]["type"], "FactSet");
    }

    #[test]
    fn answers_are_sorted() {
        assert_eq!(teams_reply(202, b""), Ok(Json::Null));
        assert!(matches!(teams_reply(404, b""), Err(Fail::Auth(_))));
        assert!(matches!(teams_reply(429, b""), Err(Fail::Retry { .. })));
        assert!(matches!(teams_reply(502, b""), Err(Fail::Transient(_))));
        let e = teams_reply(400, br#"{"error":{"code":"x","message":"bad card"}}"#);
        assert!(matches!(e, Err(Fail::Rejected(m)) if m == "teams 400: bad card"));
        let e = teams_reply(400, b"Cannot POST /x");
        assert!(matches!(e, Err(Fail::Rejected(m)) if m == "teams 400"));
        assert!((TEAMS.check_thread)("1").is_err());
    }
}
