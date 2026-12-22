//! What the core knows of a chat platform: a message rendered for any of them ([`Outgoing`]),
//! what a failed call means for the bot ([`Fail`]), an inbound update ([`Update`]), and the
//! [`Platform`] a link fills in with its own API — paths, request bodies, reply classes, what it
//! can do. Telegram (`links/telegram`) and Slack (`links/slack`) are two such links; another
//! messenger is a crate with one more `Platform`. Pure: no I/O, no clock.

use std::collections::BTreeMap;

use serde_json::Value as Json;
use wyrm_core::named::Named;
use wyrm_core::Value;
use wyrm_link_api::Host;

use crate::error::{ModelError, RawError};
use crate::model::{BotDef, Button, Endpoint, Format, Map};
use crate::render::Escape;

/// A tree value as JSON (bytes as hex).
pub fn json_value(v: &Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => Json::from(*i),
        Value::UInt(u) => Json::from(*u),
        Value::Float(f) => serde_json::Number::from_f64(*f)
            .map(Json::Number)
            .unwrap_or(Json::Null),
        Value::Str(s) => Json::String(s.clone()),
        Value::Bytes(b) => Json::String(wyrm_core::hex::encode(b)),
        Value::Array(a) => Json::Array(a.iter().map(json_value).collect()),
        Value::Map(m) => Json::Object(m.iter().map(|(k, v)| (k.clone(), json_value(v))).collect()),
    }
}

/// What a message carries, rendered.
#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    Text {
        text: String,
        format: Format,
    },
    Photo {
        media: String,
        caption: String,
        format: Format,
    },
    Document {
        media: String,
        caption: String,
        format: Format,
    },
    Location {
        lat: f64,
        lon: f64,
    },
    /// Slack Block Kit; `text` is the notification fallback.
    Blocks {
        text: String,
        blocks: Json,
    },
    /// `send_raw`: a method and its parameters as given.
    Raw {
        method: String,
        params: Json,
    },
    /// Telegram: answer a button press (`answerCallbackQuery`).
    Answer {
        id: String,
        text: String,
    },
    /// Telegram: leave a chat that is no recipient (`leaveChat`).
    Leave,
}

/// One message waiting in a bot's queue.
#[derive(Debug, Clone, PartialEq)]
pub struct Outgoing {
    /// The platform's chat id (resolved: never `user:<name>`).
    pub chat: String,
    pub thread: Option<String>,
    /// A heading of its own (an email's subject, a card's title) on platforms with
    /// [`Platform::titles`]; plain text, one line.
    pub title: Option<String>,
    pub body: Body,
    pub buttons: Vec<Vec<Button>>,
    pub silent: bool,
    pub protect: bool,
    pub preview: bool,
    /// Who it is for in errors: a recipient or template name, `reply`, `raw`.
    pub origin: String,
    pub attempts: u32,
    /// The platform's id of an earlier message to edit in place instead of sending a new one
    /// (a template's `send {update}`; [`Platform::message_id`] of what was sent).
    pub edit: Option<String>,
    /// Where the id of what goes out is kept (store key), for the next edit.
    pub slot: Option<String>,
    /// The recipient it is for (`last_message_id`), when it is one.
    pub recipient: Option<String>,
    /// Files that travel with it ([`Extra::attachments`]: an email's MIME parts).
    pub attachments: Vec<Attachment>,
}

/// A file a message carries: a bound tree value or a send's `file` argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    /// A plain file name ([`crate::model::file_name_ok`]).
    pub name: String,
    /// Its MIME type, from the name's extension.
    pub mime: &'static str,
    pub data: Vec<u8>,
}

impl Outgoing {
    pub fn text(chat: impl Into<String>, text: impl Into<String>, origin: &str) -> Self {
        Self {
            chat: chat.into(),
            thread: None,
            title: None,
            body: Body::Text {
                text: text.into(),
                format: Format::Plain,
            },
            buttons: Vec::new(),
            silent: false,
            protect: false,
            preview: false,
            origin: origin.to_owned(),
            attempts: 0,
            edit: None,
            slot: None,
            recipient: None,
            attachments: Vec::new(),
        }
    }

    /// A body a platform can edit in place: text, a caption, Block Kit.
    pub fn editable(&self) -> bool {
        matches!(
            self.body,
            Body::Text { .. } | Body::Photo { .. } | Body::Document { .. } | Body::Blocks { .. }
        )
    }

    /// The same message without markup (after the platform could not parse it).
    pub fn plain(&self) -> Option<Self> {
        let mut m = self.clone();
        match &mut m.body {
            Body::Text { format, .. }
            | Body::Photo { format, .. }
            | Body::Document { format, .. }
                if *format != Format::Plain =>
            {
                *format = Format::Plain;
                Some(m)
            }
            _ => None,
        }
    }
}

/// Why a request did not go through, and what the bot does about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fail {
    /// The token is refused: the bot stops until Set Token.
    Auth(String),
    /// Too many requests: hold the whole bot this long, keep the message.
    Retry { after_ms: u64, msg: String },
    /// The platform or the network failed: back off, keep the message.
    Transient(String),
    /// This message is refused (bad chat, blocked by the user, too long): drop it.
    Rejected(String),
    /// The markup did not parse: send it once more without.
    Markup(String),
}

impl Fail {
    pub fn message(&self) -> &str {
        match self {
            Fail::Auth(m) | Fail::Transient(m) | Fail::Rejected(m) | Fail::Markup(m) => m,
            Fail::Retry { msg, .. } => msg,
        }
    }
}

/// One update of `getUpdates` the bot acts on.
#[derive(Debug, Clone, PartialEq)]
pub enum Update {
    Message {
        update_id: i64,
        chat_id: i64,
        chat_type: String,
        from_id: Option<i64>,
        from_is_bot: bool,
        text: String,
    },
    Callback {
        update_id: i64,
        id: String,
        chat_id: Option<i64>,
        chat_type: String,
        from_id: i64,
        data: String,
    },
    /// The bot was added to a chat, or another update kind: only its id matters.
    Other {
        update_id: i64,
        chat: Option<(i64, String)>,
    },
}

impl Update {
    pub fn id(&self) -> i64 {
        match self {
            Update::Message { update_id, .. }
            | Update::Callback { update_id, .. }
            | Update::Other { update_id, .. } => *update_id,
        }
    }
}

/// What a [`Platform::deliver`] gets of the bot: where its server is and how to sign in.
pub struct Session<'a> {
    pub bot: &'a str,
    pub endpoint: &'a Endpoint,
    pub ca_pem: Option<&'a str>,
    pub timeout_ms: u32,
    /// The bot's secret from the sealed store (Set Token); never logged or put in an error.
    /// Empty where the bot needs none ([`Extra::needs_token`]).
    pub secret: &'a str,
    /// [`Extra::secrets`] that are set, by name; never logged or put in an error.
    pub secrets: &'a BTreeMap<String, String>,
    /// [`Platform::sender`]: the login (the sender when none is set) and the sender's address.
    pub user: Option<&'a str>,
    pub from: Option<&'a str>,
    /// [`Extra::bot_fields`] of the bot.
    pub fields: &'a BTreeMap<String, String>,
    /// [`Extra::link_params`] of the link.
    pub params: &'a Map,
    /// What the transport keeps between calls (an access token and its expiry): memory only,
    /// emptied when the bot's token or definition changes.
    pub memo: &'a mut Json,
    /// [`Extra::secrets`] the transport got anew (a refresh token the server rotated): the core
    /// seals each in place of the old one after the call.
    pub renew: &'a mut Vec<(String, String)>,
}

/// A platform's own transport: one call (`method`, `body` as [`Platform::request`] made them,
/// or [`Platform::identify`]) carried out on the host's connections.
pub type Deliver = fn(&mut dyn Host, &mut Session<'_>, &str, &Json) -> Result<Json, Fail>;

/// One more field of a platform's bots ([`Extra::bot_fields`]): text, or one of `choices`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BotField {
    pub name: &'static str,
    pub display: &'static str,
    pub about: &'static str,
    /// Empty: free text (one line, printable, ≤ 512 bytes).
    pub choices: &'static [&'static str],
    /// The value when none is given; empty = none.
    pub default: &'static str,
}

/// One more secret of a platform's bots ([`Extra::secrets`]), set by Set Token beside `token`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SecretField {
    pub name: &'static str,
    pub display: &'static str,
    pub about: &'static str,
}

/// What [`Extra::headers`] signs: the request the core's HTTPS client is about to send.
pub struct Outbound<'a> {
    pub body: &'a [u8],
    /// UTC microseconds of the send.
    pub now_us: u64,
    /// The bot's secrets by name ([`Extra::secrets`]).
    pub secrets: &'a BTreeMap<String, String>,
    pub fields: &'a BTreeMap<String, String>,
}

/// [`Extra::headers`]: `(name, value)` pairs, or why the request cannot be signed.
pub type Sign = fn(&Outbound<'_>) -> Result<Vec<(String, String)>, String>;

/// What some platforms need beyond the rest of [`Platform`] (ADR 0069 amendment 2026-12-17).
/// [`Extra::NONE`] for a platform that needs none of it.
pub struct Extra {
    /// Messages may carry files: templates' `attach` lines and a send's `file` argument.
    pub attachments: bool,
    /// More fields of the bot's Add and Edit forms, kept in [`BotDef::fields`].
    pub bot_fields: &'static [BotField],
    /// More secrets Set Token takes beside `token`, sealed in the store like it.
    pub secrets: &'static [SecretField],
    /// Link params (bootstrap, admin only) the platform reads, passed through as given.
    pub link_params: &'static [&'static str],
    /// The checks across a bot's fields and the link's params (`net` too, when it is known);
    /// run by Add and Edit.
    pub check_bot: fn(&BotDef, Option<&str>, &Map) -> Result<(), String>,
    /// The bot needs Set Token's `token` before it can send (else it is ready without one).
    pub needs_token: fn(&BotDef) -> bool,
    /// Headers the core's HTTPS client adds to each request (a signature over the body).
    pub headers: Option<Sign>,
}

impl Extra {
    pub const NONE: Extra = Extra {
        attachments: false,
        bot_fields: &[],
        secrets: &[],
        link_params: &[],
        check_bot: |_, _, _| Ok(()),
        needs_token: |_| true,
        headers: None,
    };
}

/// One chat platform, as a link describes it (ADR 0039). Constant data and plain functions: the
/// core calls them, the link owns the API.
pub struct Platform {
    /// The link's name (`App::NAME`): `telegram`, `slack`.
    pub name: &'static str,
    pub display: &'static str,
    pub default_api: &'static str,
    /// The help of the bot's API URL.
    pub api_about: &'static str,
    /// The markups it takes; the first is the default.
    pub formats: &'static [Format],
    /// Set Token's help, and the error for a token of the wrong shape.
    pub token_about: &'static str,
    pub token_hint: &'static str,
    pub chat_about: &'static str,
    pub thread_about: &'static str,
    pub raw_about: &'static str,
    /// The call that proves the token and names the bot (`getMe`, `auth.test`); empty where
    /// there is none that sends nothing (a webhook): the bot is ready once it has a token.
    pub identify: &'static str,
    /// It reads updates: chat users pair with a code and give commands; `user:<name>` recipients.
    pub inbound: bool,
    /// Buttons may carry a `/command` (they come back as updates).
    pub command_buttons: bool,
    /// Templates may carry `blocks` (Slack Block Kit).
    pub blocks: bool,
    /// Gap between two messages to one chat (µs).
    pub per_chat_us: u64,
    /// The token sent as `Authorization: Bearer` (else it is in the path).
    pub bearer: bool,
    /// The token is the whole URL of a webhook (its path holds the secret: Teams workflows,
    /// generic webhooks, ADR 0069): Set Token takes it, its origin must be the bot's API, and
    /// every request goes to its path. [`Self::path`] is not used.
    pub url_token: bool,
    /// Templates and sends take a `title` ([`Outgoing::title`]).
    pub titles: bool,
    /// Bots have a login `user` and a sender `from` (email).
    pub sender: bool,
    /// The bot's `api_url` as an endpoint (`model::parse_api` for HTTPS APIs).
    pub parse_api: fn(&str) -> Result<Endpoint, ModelError>,
    /// The platform's own transport; `None` is the core's HTTPS client (JSON `POST`).
    pub deliver: Option<Deliver>,
    /// Templates' `blocks`: what they are, how values are escaped in them, the JSON's shape.
    pub blocks_about: &'static str,
    pub blocks_escape: Escape,
    pub blocks_shape: BlocksShape,
    pub check_token: fn(&str) -> bool,
    pub check_chat: fn(&str) -> Result<(), String>,
    pub check_thread: fn(&str) -> Result<(), String>,
    /// The request path of `method` under the API's base path.
    pub path: fn(base: &str, token: &str, method: &str) -> String,
    /// `(method, body)` of a message; with [`Outgoing::edit`] the request that edits that
    /// message in place (`editMessageText`, `chat.update`).
    pub request: fn(&Outgoing) -> (String, Json),
    pub reply: fn(u16, &[u8]) -> Result<Json, Fail>,
    /// The id of the message a send's result names (`message_id`, `ts`), to edit it later.
    pub message_id: fn(&Json) -> Option<String>,
    /// An edit was refused because nothing changed: done, not failed.
    pub edit_unchanged: fn(&str) -> bool,
    /// An edit was refused because the message is gone or can no longer be edited: send anew.
    pub edit_gone: fn(&str) -> bool,
    /// The bot's name from the identify call's result.
    pub identity: fn(&Json) -> String,
    /// The methods `send_raw` offers, by exact name, each with the params that must name a
    /// known chat (ADR 0039: fail closed).
    pub raw_methods: &'static [RawMethod],
    /// Every param of the API that names a chat or an account: whichever of them a raw request
    /// carries must be a known chat, whether its method lists it or not.
    pub raw_chat_params: &'static dyn ParamNames,
    /// Params that name a message or a chat the link cannot check (`inline_message_id`):
    /// a raw request with one is refused.
    pub raw_refused_params: &'static dyn ParamNames,
    /// `(method, body)` that reads updates after `offset`; `None` without inbound.
    pub poll: fn(offset: i64, limit: u64) -> Option<(String, Json)>,
    pub updates: fn(&Json) -> Vec<Update>,
    /// The rest, which most platforms leave at [`Extra::NONE`].
    pub extra: Extra,
}

/// The JSON a template's `blocks` must be ([`Platform::blocks_shape`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlocksShape {
    /// An array (Slack Block Kit, Teams card body elements).
    Array,
    /// An object or an array (a webhook's `data`).
    Any,
}

impl BlocksShape {
    /// `j` has this shape.
    pub fn fits(self, j: &Json) -> bool {
        match self {
            BlocksShape::Array => j.is_array(),
            BlocksShape::Any => j.is_array() || j.is_object(),
        }
    }
}

impl Platform {
    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn display(&self) -> &'static str {
        self.display
    }

    pub fn default_api(&self) -> &'static str {
        self.default_api
    }

    /// The names of [`Self::formats`], in the order the forms declare them
    /// (a typed enum's index counts in this list).
    pub fn format_names(&self) -> Vec<&'static str> {
        self.formats().iter().map(|f| f.name()).collect()
    }

    pub fn formats(&self) -> &'static [Format] {
        self.formats
    }

    pub fn default_format(&self) -> Format {
        self.formats.first().copied().unwrap_or(Format::Plain)
    }

    pub fn secret_about(&self) -> &'static str {
        self.token_about
    }

    /// `send_raw`'s check of the name: a plain name the platform lists.
    pub fn raw_method_allowed(&self, method: &str) -> Result<&'static RawMethod, RawError> {
        let plain = !method.is_empty()
            && method.len() <= 64
            && method
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_');
        if !plain {
            return Err(RawError::MethodName(method.to_owned()));
        }
        self.raw_methods
            .iter()
            .find(|m| m.name == method)
            .ok_or_else(|| RawError::Method(method.to_owned()))
    }

    /// The chats a raw request of `m` names, each to be checked against the known chats: every
    /// chat param `m` needs must be there, every other chat param that is there is named too,
    /// and a refused param or a chat param that is no string or number refuses the request.
    pub fn raw_chats(&self, m: &RawMethod, params: &Json) -> Result<Vec<String>, RawError> {
        let Json::Object(o) = params else {
            return Err(RawError::Params);
        };
        if let Some(p) = names(self.raw_refused_params).find(|p| o.contains_key(*p)) {
            return Err(RawError::Refused(p));
        }
        if let Some(p) = names(m.chats).find(|p| matches!(o.get(*p), None | Some(Json::Null))) {
            return Err(RawError::Needs {
                method: m.name,
                param: p,
            });
        }
        let mut chats = Vec::new();
        for p in names(self.raw_chat_params).chain(names(m.chats)) {
            let Some(v) = o.get(p) else { continue };
            match text_of(v) {
                Some(c) if !chats.contains(&c) => chats.push(c),
                Some(_) => {}
                None => return Err(RawError::Chat(p)),
            }
        }
        Ok(chats)
    }
}

/// Names of params of a platform's API, in a fixed order: variants of the one `name_enum!`
/// in which the link crate declares the params `send_raw` knows by name. A param is named
/// by its variant wherever it is listed (the chat params, the refused ones, those a method
/// needs), so one name is written once. Behind an object: a [`Platform`] is a value with no
/// type parameter.
pub trait ParamNames: Sync + 'static {
    /// The name at `i`, `None` past the last.
    fn at(&self, i: usize) -> Option<&'static str>;
}

impl<E: Named + Sync, const N: usize> ParamNames for [E; N] {
    fn at(&self, i: usize) -> Option<&'static str> {
        self.get(i).map(|e| e.name())
    }
}

/// The list without a param ([`NO_PARAMS`]).
struct NoParams;

impl ParamNames for NoParams {
    fn at(&self, _i: usize) -> Option<&'static str> {
        None
    }
}

/// No param: a platform without chat params, a method that names no chat.
pub const NO_PARAMS: &dyn ParamNames = &NoParams;

/// The names of `params`, in order.
pub fn names(params: &'static dyn ParamNames) -> impl Iterator<Item = &'static str> {
    (0..).map_while(move |i| params.at(i))
}

/// One method `send_raw` offers.
#[derive(Clone, Copy)]
pub struct RawMethod {
    pub name: &'static str,
    /// The params that must be there and name a known chat (`chat_id`, `from_chat_id`,
    /// `channel`); empty for a method that names no chat (`getMe`, `auth.test`).
    pub chats: &'static dyn ParamNames,
}

impl RawMethod {
    /// A method whose params `chats` must be there and name a known chat.
    pub const fn new<E: Named + Sync, const N: usize>(
        name: &'static str,
        chats: &'static [E; N],
    ) -> Self {
        Self { name, chats }
    }

    /// A method that names no chat.
    pub const fn plain(name: &'static str) -> Self {
        Self {
            name,
            chats: NO_PARAMS,
        }
    }
}

impl core::fmt::Debug for RawMethod {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("RawMethod")
            .field("name", &self.name)
            .field("chats", &names(self.chats).collect::<Vec<_>>())
            .finish()
    }
}

impl PartialEq for RawMethod {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && names(self.chats).eq(names(other.chats))
    }
}

impl Eq for RawMethod {}

impl core::fmt::Debug for Platform {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Platform({})", self.name)
    }
}

impl PartialEq for Platform {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

/// A platform as a type, for `Messenger<C>`: what a link crate implements.
pub trait Chat: 'static {
    /// The link crate's version (`App::VERSION`).
    const VERSION: &'static str;
    const PLATFORM: &'static Platform;
}

/// The platform's `text` of a JSON string or number field.
pub fn text_of(v: &Json) -> Option<String> {
    match v {
        Json::String(s) => Some(s.clone()),
        Json::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// The reply body as JSON.
pub fn parse_json(body: &[u8]) -> Option<Json> {
    serde_json::from_slice(body).ok()
}
