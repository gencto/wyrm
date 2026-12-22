//! Two small platforms for the core's own unit tests: `CHATTY` reads updates and takes command
//! buttons (as Telegram does), `QUIET` only sends and takes blocks (as Slack does).

use serde_json::{json, Value as Json};

use crate::api::{BlocksShape, Extra, Fail, Outgoing, Platform, RawMethod, Update, NO_PARAMS};
use crate::model::{parse_api, Format};
use crate::render::Escape;

wyrm_core::name_enum! {
    /// The one param of the test platforms' API that names a chat.
    enum Param as "test API param" without codec {
        Chat => "chat",
    }
}

fn numeric_or_at(c: &str) -> Result<(), String> {
    let d = c.strip_prefix('-').unwrap_or(c);
    if (!d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())) || c.starts_with('@') {
        Ok(())
    } else {
        Err(format!("chat {c:?}: a number or @name"))
    }
}

fn upper(c: &str) -> Result<(), String> {
    if !c.is_empty()
        && c.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    {
        Ok(())
    } else {
        Err(format!("chat {c:?}: a channel id"))
    }
}

fn number(t: &str) -> Result<(), String> {
    t.parse::<u64>()
        .map(|_| ())
        .map_err(|_| "thread: a number".into())
}

fn request(_m: &Outgoing) -> (String, Json) {
    ("send".into(), json!({}))
}

fn reply(_s: u16, _b: &[u8]) -> Result<Json, Fail> {
    Ok(json!({}))
}

pub const CHATTY: Platform = Platform {
    name: "chatty",
    display: "Chatty",
    default_api: "https://api.chatty.example",
    api_about: "",
    formats: &[Format::Html, Format::Markdown, Format::Plain],
    token_about: "",
    token_hint: "token",
    chat_about: "",
    thread_about: "",
    raw_about: "",
    identify: "me",
    inbound: true,
    command_buttons: true,
    blocks: false,
    per_chat_us: 0,
    bearer: false,
    url_token: false,
    titles: false,
    sender: false,
    parse_api,
    deliver: None,
    blocks_about: "JSON (an array)",
    blocks_escape: Escape::JsonMrkdwn,
    blocks_shape: BlocksShape::Array,
    check_token: |_| true,
    check_chat: numeric_or_at,
    check_thread: number,
    path: |b, _, m| format!("{b}/{m}"),
    request,
    reply,
    message_id: |_| None,
    edit_unchanged: |_| false,
    edit_gone: |_| false,
    identity: |_| String::new(),
    raw_methods: &[
        RawMethod::plain("me"),
        RawMethod::new("say", &[Param::Chat]),
    ],
    raw_chat_params: &[Param::Chat],
    raw_refused_params: NO_PARAMS,
    poll: |_, _| None,
    updates: |_| Vec::<Update>::new(),
    extra: Extra::NONE,
};

pub const QUIET: Platform = Platform {
    name: "quiet",
    display: "Quiet",
    default_api: "https://quiet.example",
    api_about: "",
    formats: &[Format::Mrkdwn, Format::Plain],
    inbound: false,
    command_buttons: false,
    blocks: true,
    check_chat: upper,
    check_thread: |_| Ok(()),
    ..CHATTY
};
