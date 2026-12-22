//! Why the messenger refuses what it is given: a form, a stored definition, a template's
//! text, a raw request, a key a chat user typed. `Display` is the message a person reads;
//! it names the field first.

use wyrm_core::value::IntError;

use crate::model::{
    MAX_ATTACHMENTS, MAX_BLOCKS, MAX_FIELD, MAX_SELECT, MAX_TEMPLATE_TEXT, MAX_TITLE, MAX_VALUES,
};
use crate::render::{MAX_MAP_BYTES, MAX_MAP_PAIRS};

/// Why a field of a form is no value of its type ([`crate::model::Form`]).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FieldError {
    #[error("{0}: text")]
    Text(String),
    /// Not one of the choices; the text names them (`wyrm_link_api::args::enum_name`).
    #[error("{0}: {1}")]
    Choice(String, String),
    #[error("{0}: required")]
    Required(String),
    #[error("{0}: a whole number ({1})")]
    Int(String, IntError),
    #[error("{0}: a whole number")]
    Whole(String),
    #[error("{key}: {lo}…{hi}")]
    Range { key: String, lo: u64, hi: u64 },
    #[error("{0}: true or false")]
    Flag(String),
    #[error("{0}: a list of text")]
    List(String),
    #[error("{0}: lines of text")]
    Lines(String),
    #[error("{0}: unknown")]
    Unknown(String),
}

impl From<FieldError> for String {
    fn from(e: FieldError) -> Self {
        e.to_string()
    }
}

/// Why a key is no plain full node key ([`crate::model::check_key`]).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KeyError {
    #[error("{0}: a full key, wy/<site>/…")]
    NotFull(String),
    #[error("{0}: at least wy/<site>/<section>")]
    NoSection(String),
    #[error("{0}: a plain node key")]
    NotPlain(String),
    #[error("a key over 512 bytes")]
    TooLong,
    /// A key below the site was typed and this host does not know its site.
    #[error("a full key, wy/<site>/…")]
    NoSite,
}

impl From<KeyError> for String {
    fn from(e: KeyError) -> Self {
        e.to_string()
    }
}

/// Why a text with placeholders does not parse ([`crate::render`]).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RenderError {
    #[error("{0:?}: a name of a-z, 0-9 and _")]
    Var(String),
    #[error("placeholder {0:?}: a name of a-z, 0-9 and _")]
    Placeholder(String),
    #[error("{{{{{0}}}}}: :.N with N 0…9")]
    Decimals(String),
    #[error("a {{{{ without its }}}}")]
    Open,
    /// A value map that does not parse: the whole placeholder and why.
    #[error("{{{{{0}}}}}: {1}")]
    Map(String, MapError),
}

/// Why a placeholder's value map is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MapError {
    #[error("a value map is at most {MAX_MAP_BYTES} bytes")]
    Bytes,
    #[error("a value map is key=value pairs, comma separated")]
    Pair,
    #[error("a key and a value without = or braces")]
    Chars,
    #[error("one * in a value map")]
    Stars,
    #[error("{0} twice in a value map")]
    Twice(String),
    #[error("at most {MAX_MAP_PAIRS} pairs in a value map")]
    Pairs,
}

impl From<RenderError> for String {
    fn from(e: RenderError) -> Self {
        e.to_string()
    }
}

/// Why `send_raw` refuses a request ([`crate::api::Platform::raw_method_allowed`],
/// [`crate::api::Platform::raw_chats`]).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RawError {
    #[error("method {0:?}: a plain method name")]
    MethodName(String),
    #[error("method {0}: not offered by send_raw (ADR 0039)")]
    Method(String),
    #[error("params: a JSON object")]
    Params,
    #[error("params: {0} is not offered by send_raw (its chat cannot be checked)")]
    Refused(&'static str),
    #[error("params: {method} needs {param} (a recipient's chat)")]
    Needs {
        method: &'static str,
        param: &'static str,
    },
    #[error("params: {0}: one chat, a string or a number")]
    Chat(&'static str),
}

impl From<RawError> for String {
    fn from(e: RawError) -> Self {
        e.to_string()
    }
}

/// Why a bot, a recipient, a template or a chat user is refused, as a form or as it is
/// stored.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ModelError {
    #[error("{0}")]
    Field(#[from] FieldError),
    /// A check under a field's name: `values: <why>`.
    #[error("{0}: {1}")]
    In(&'static str, Box<ModelError>),
    #[error("{0}")]
    Key(#[from] KeyError),
    #[error("{0}")]
    Render(#[from] RenderError),
    /// What the platform's own check says (its `parse_api`, `check_chat`, `check_thread`,
    /// `check_bot`): the platform link writes that message.
    #[error("{0}")]
    Platform(String),
    #[error("{what} {name:?}: 1–48 of a-z, 0-9, _ and -, starting with a letter or a digit")]
    Name { what: String, name: String },
    #[error("file name {0:?}: 1–100 letters, digits, ., _ or -, not starting with a dot")]
    FileName(String),
    /// A stored definition that is no map; the word says which.
    #[error("{0}: not a map")]
    NotAMap(&'static str),

    // the API endpoint
    /// The URL does not parse (the text of `wyrm_history_sync::http::parse_url`).
    #[error("api_url: {0}")]
    ApiUrl(String),
    #[error("api_url: https only (http only to loopback, for a local Bot API server)")]
    ApiPlain,
    /// The allowlist itself does not parse (the text of `NetPolicy::parse`).
    #[error("net: {0}")]
    NetPolicy(String),
    #[error(
        "{host}:{port} is not in the link's net allowlist: add `{host}:{port}` to the link's net"
    )]
    NetNotAllowed { host: String, port: u16 },

    // a bot
    #[error("{0}: one line of at most {MAX_FIELD} bytes")]
    FieldLine(&'static str),
    /// The names of the platform's formats, comma separated.
    #[error("format: one of {0}")]
    FormatOneOf(String),
    #[error("commands: {0} bots only send (ADR 0039)")]
    SendOnly(&'static str),
    #[error("from: an email address (name@example.com)")]
    FromAddress,
    #[error("from: required (the sender's address)")]
    FromRequired,
    #[error("user: the login, printable, no spaces")]
    UserLogin,
    #[error("user, from: not for {0}")]
    NoSender(&'static str),
    #[error("bot: not a {0} bot")]
    OtherPlatform(&'static str),

    // a recipient
    #[error("chat: user:<name> is for paired users; {0} bots have none")]
    NoPairedUsers(&'static str),

    // a template
    #[error("attach: {0} messages carry no files")]
    NoFiles(&'static str),
    #[error("attach: {0:?}: file name = alias")]
    AttachLine(String),
    #[error("attach: {0} is none of the template's values (alias = wy/<site>/…)")]
    AttachAlias(String),
    #[error("attach: {0} twice")]
    AttachTwice(String),
    #[error("attach: at most {MAX_ATTACHMENTS} files")]
    AttachMany,
    #[error("kind: text, photo, document or location")]
    MsgKind,
    #[error("format: not for this bot's platform")]
    FormatOfPlatform,
    #[error("{field}: not for {platform}")]
    NotFor {
        field: &'static str,
        platform: &'static str,
    },
    #[error("title: at most {MAX_TITLE} bytes")]
    TitleLong,
    #[error("text: at most {MAX_TEMPLATE_TEXT} bytes")]
    TextLong,
    #[error("text: required")]
    NoText,
    #[error("media: a URL or a file_id")]
    NoMedia,
    #[error("lat, lon: required for a location")]
    NoLocation,
    #[error("blocks: at most {MAX_BLOCKS} bytes")]
    BlocksLong,
    /// Not JSON: what the platform takes there, and the parser's reason.
    #[error("blocks: {about} ({why})")]
    BlocksJson { about: &'static str, why: String },
    /// JSON of another shape than the platform takes.
    #[error("blocks: {0}")]
    BlocksShape(&'static str),
    #[error("buttons: {0:?}: Label | https://… or Label | /command")]
    ButtonLine(String),
    #[error("buttons: a label of 1–64 bytes")]
    ButtonLabel,
    #[error("buttons: {0} buttons are links only")]
    LinkButtonsOnly(&'static str),
    #[error("buttons: a command of at most 64 bytes")]
    ButtonCommand,
    #[error("buttons: {0:?}: https://… or /command")]
    ButtonTarget(String),
    #[error("buttons: at most 8 per row")]
    ButtonRow,
    #[error("buttons: at most 10 rows")]
    ButtonRows,
    #[error("values: {0:?}: alias = wy/<site>/…")]
    ValueLine(String),
    #[error("values: {0} is a built-in")]
    ValueBuiltin(String),
    #[error("values: {0} twice")]
    ValueTwice(String),
    #[error("values: at most {MAX_VALUES}")]
    ValuesMany,
    #[error("{{{{{0}}}}}: a name the Send form keeps for the file")]
    FileVar(String),
    #[error("{{{{{0}}}}}: a name the Send form keeps for itself")]
    SendVar(String),

    // a chat user
    #[error("level: read or write")]
    Level,
    #[error("select: required (full keys)")]
    NoSelect,
    #[error("select: at most {MAX_SELECT} keys")]
    SelectMany,
    #[error("user: bad level")]
    StoredLevel,
    #[error("user: bad status")]
    StoredStatus,
}

impl ModelError {
    /// This error under the name of the field it was found in.
    pub fn within(self, field: &'static str) -> Self {
        ModelError::In(field, Box::new(self))
    }
}

impl From<ModelError> for String {
    fn from(e: ModelError) -> Self {
        e.to_string()
    }
}
