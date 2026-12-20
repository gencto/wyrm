//! The one typed boundary of the Telegram link (docs/rust-rules.md rule 7): the answers of the
//! Bot API it reads. Each shape is a struct; a field of the wrong type fails the struct, never
//! reads as a default. Names a struct does not take are left (Telegram adds fields).

use serde::Deserialize;
use serde_json::Value as Json;
use wyrm_messenger::api::Update;

/// A reply of any method: `{ok: true, result}` or `{ok: false, description, parameters}`.
#[derive(Debug, Deserialize)]
pub(crate) struct Reply {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub result: Json,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub parameters: Option<Parameters>,
}

/// Why a request failed, as Telegram tells it.
#[derive(Debug, Deserialize)]
pub(crate) struct Parameters {
    #[serde(default)]
    pub retry_after: Option<u64>,
}

/// The `result` of `getMe`.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct Me {
    #[serde(default)]
    pub username: String,
}

/// The `result` of a send: the message.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct Sent {
    #[serde(default)]
    pub message_id: Option<i64>,
}

/// The id of one update: read alone first, so an update whose body this build cannot read still
/// moves the offset on.
#[derive(Debug, Deserialize)]
struct UpdateId {
    update_id: i64,
}

/// One update of `getUpdates`, the parts the link reads.
#[derive(Debug, Default, Deserialize)]
struct RawUpdate {
    #[serde(default)]
    callback_query: Option<CallbackQuery>,
    #[serde(default)]
    message: Option<Message>,
    #[serde(default)]
    channel_post: Option<Message>,
    #[serde(default)]
    edited_message: Option<Message>,
    #[serde(default)]
    my_chat_member: Option<ChatMember>,
}

#[derive(Debug, Default, Deserialize)]
struct CallbackQuery {
    #[serde(default)]
    id: String,
    #[serde(default)]
    message: Option<CallbackMessage>,
    #[serde(default)]
    from: Option<User>,
    #[serde(default)]
    data: String,
}

/// The message a button was on: its chat only.
#[derive(Debug, Default, Deserialize)]
struct CallbackMessage {
    #[serde(default)]
    chat: Option<ChatRef>,
}

#[derive(Debug, Default, Deserialize)]
struct Message {
    #[serde(default)]
    chat: Option<ChatRef>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    from: Option<User>,
}

#[derive(Debug, Default, Deserialize)]
struct ChatMember {
    #[serde(default)]
    chat: Option<ChatRef>,
}

#[derive(Debug, Default, Deserialize)]
struct ChatRef {
    #[serde(default)]
    id: Option<i64>,
    #[serde(default, rename = "type")]
    kind: String,
}

#[derive(Debug, Default, Deserialize)]
struct User {
    #[serde(default)]
    id: Option<i64>,
    #[serde(default)]
    is_bot: bool,
}

impl ChatRef {
    /// The chat's id and type; a chat with no id is none.
    fn pair(self) -> Option<(i64, String)> {
        Some((self.id?, self.kind))
    }
}

/// A reply body: `None` when it is no JSON of that shape.
pub(crate) fn reply(body: &[u8]) -> Option<Reply> {
    serde_json::from_slice(body).ok()
}

/// The `result` of `getMe`; another shape is a bot with no user name.
pub(crate) fn me(result: &Json) -> Me {
    Me::deserialize(result).unwrap_or_default()
}

/// The `result` of a send; another shape names no message.
pub(crate) fn sent(result: &Json) -> Sent {
    Sent::deserialize(result).unwrap_or_default()
}

/// The `result` of `getUpdates`. An element with no whole-number `update_id` is skipped; one
/// whose body cannot be read is [`Update::Other`] with no chat, so the offset still moves past it.
pub(crate) fn updates(result: &Json) -> Vec<Update> {
    let Json::Array(a) = result else {
        return Vec::new();
    };
    a.iter()
        .filter_map(|u| {
            let update_id = UpdateId::deserialize(u).ok()?.update_id;
            let Ok(raw) = RawUpdate::deserialize(u) else {
                return Some(Update::Other {
                    update_id,
                    chat: None,
                });
            };
            update(update_id, raw)
        })
        .collect()
}

fn update(update_id: i64, u: RawUpdate) -> Option<Update> {
    if let Some(cb) = u.callback_query {
        let chat = cb.message.and_then(|m| m.chat).and_then(ChatRef::pair);
        let from_id = cb.from.and_then(|f| f.id)?;
        return Some(Update::Callback {
            update_id,
            id: cb.id,
            chat_id: chat.as_ref().map(|c| c.0),
            chat_type: chat.map(|c| c.1).unwrap_or_default(),
            from_id,
            data: cb.data,
        });
    }
    if let Some(m) = u.message.or(u.channel_post).or(u.edited_message) {
        let chat = m.chat.and_then(ChatRef::pair);
        return Some(match (chat, m.text) {
            (Some((chat_id, chat_type)), Some(text)) => Update::Message {
                update_id,
                chat_id,
                chat_type,
                from_id: m.from.as_ref().and_then(|f| f.id),
                from_is_bot: m.from.is_some_and(|f| f.is_bot),
                text,
            },
            (chat, _) => Update::Other { update_id, chat },
        });
    }
    let chat = u
        .my_chat_member
        .and_then(|c| c.chat)
        .and_then(ChatRef::pair);
    Some(Update::Other { update_id, chat })
}
