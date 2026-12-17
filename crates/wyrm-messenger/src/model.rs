//! The definitions the messenger keeps (ADR 0039): bots, recipients, templates and chat users.
//! Each is parsed from an Add or Edit form (a map of action arguments), kept in the store as the
//! canonical form (CBOR of a map) and parsed again on load.

use std::collections::BTreeMap;
use std::net::IpAddr;

use wyrm_core::{Perm, Value};
use wyrm_link_api::net::NetPolicy;

use crate::api::Platform;
use crate::render;

pub type Map = BTreeMap<String, Value>;

pub const MAX_BOTS: usize = 8;
pub const MAX_RECIPIENTS: usize = 64;
pub const MAX_TEMPLATES: usize = 64;
/// Names of messages edited in place (`send {update}`) per bot.
pub const MAX_UPDATES: usize = 64;
pub const MAX_USERS: usize = 100;
/// Live values of one template (a state card of 3 sources and 3 transfer switches needs 20).
pub const MAX_VALUES: usize = 32;
pub const MAX_SELECT: usize = 16;
pub const MAX_TEMPLATE_TEXT: usize = 4096;
pub const MAX_BLOCKS: usize = 16 << 10;
/// A template's `title` (an email subject is best under 78 characters).
pub const MAX_TITLE: usize = 256;
/// Files of one message ([`crate::api::Extra::attachments`]).
pub const MAX_ATTACHMENTS: usize = 4;
/// One file of a message.
pub const MAX_ATTACHMENT: usize = 2 << 20;
/// All files of one message.
pub const MAX_ATTACHED: usize = 5 << 20;
/// Files waiting in one bot's queue: a send past it is refused until the queue drains.
pub const MAX_QUEUED_FILES: usize = 16 << 20;
/// One more bot field's text ([`crate::api::BotField`]).
pub const MAX_FIELD: usize = 512;

/// The chat platform of a bot: the link's [`Platform`] (one per link).
pub type Kind = &'static Platform;

wyrm_core::name_enum! {
    /// How a message's text is marked up.
    pub enum Format as "format" {
        Plain => "plain",
        /// Telegram `parse_mode: HTML`.
        Html => "html",
        /// Telegram `parse_mode: MarkdownV2`.
        Markdown => "markdown",
        /// Slack mrkdwn.
        Mrkdwn => "mrkdwn",
    }
}

impl Format {
    pub fn escape(self) -> render::Escape {
        match self {
            Format::Plain => render::Escape::None,
            Format::Html => render::Escape::Html,
            Format::Markdown => render::Escape::MarkdownV2,
            Format::Mrkdwn => render::Escape::Mrkdwn,
        }
    }
}

wyrm_core::name_enum! {
    /// What a message carries.
    pub enum MsgKind as "message kind" {
        Text => "text",
        Photo => "photo",
        Document => "document",
        Location => "location",
    }
}

/// The arguments of a form, read with types and bounds.
pub struct Form<'a>(pub &'a Map);

impl Form<'_> {
    /// Text, `None` when absent, null or empty.
    pub fn text(&self, k: &str) -> Result<Option<String>, String> {
        match self.0.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Str(s)) if s.trim().is_empty() => Ok(None),
            Some(Value::Str(s)) => Ok(Some(s.clone())),
            Some(Value::Int(i)) => Ok(Some(i.to_string())),
            Some(Value::UInt(u)) => Ok(Some(u.to_string())),
            Some(_) => Err(format!("{k}: text")),
        }
    }

    /// A typed enum (spec 02): its index in [names], the list the action's
    /// meta declares in that order, or the name itself (a store, an import,
    /// a hand-written plan). `None` when absent, null or empty.
    pub fn choice(&self, k: &str, names: &[&str]) -> Result<Option<String>, String> {
        wyrm_link_api::args::enum_name(self.0.get(k), names)
            .map(|n| n.map(str::to_owned))
            .map_err(|e| format!("{k}: {e}"))
    }

    pub fn required(&self, k: &str) -> Result<String, String> {
        self.text(k)?.ok_or_else(|| format!("{k}: required"))
    }

    pub fn uint(&self, k: &str, default: u64, lo: u64, hi: u64) -> Result<u64, String> {
        let v = match self.0.get(k) {
            None | Some(Value::Null) => return Ok(default),
            Some(v @ (Value::UInt(_) | Value::Int(_) | Value::Float(_))) => v
                .to_int()
                .map_err(|e| format!("{k}: a whole number ({e})"))?,
            Some(Value::Str(s)) if s.trim().is_empty() => return Ok(default),
            Some(Value::Str(s)) => s
                .trim()
                .parse::<u64>()
                .map_err(|_| format!("{k}: a whole number"))?,
            Some(_) => return Err(format!("{k}: a whole number")),
        };
        if v < lo || v > hi {
            return Err(format!("{k}: {lo}…{hi}"));
        }
        Ok(v)
    }

    pub fn flag(&self, k: &str, default: bool) -> Result<bool, String> {
        match self.0.get(k) {
            None | Some(Value::Null) => Ok(default),
            Some(Value::Bool(b)) => Ok(*b),
            Some(Value::Str(s)) => match s.trim() {
                "" => Ok(default),
                "true" => Ok(true),
                "false" => Ok(false),
                _ => Err(format!("{k}: true or false")),
            },
            Some(_) => Err(format!("{k}: true or false")),
        }
    }

    /// A list given as an array of text or as text with one item per line or comma.
    pub fn list(&self, k: &str) -> Result<Vec<String>, String> {
        let raw: Vec<String> = match self.0.get(k) {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Str(s)) => s
                .split(['\n', ','])
                .map(|x| x.trim().to_owned())
                .filter(|x| !x.is_empty())
                .collect(),
            Some(Value::Array(a)) => a
                .iter()
                .map(|v| match v {
                    Value::Str(s) => Ok(s.trim().to_owned()),
                    _ => Err(format!("{k}: a list of text")),
                })
                .collect::<Result<_, _>>()?,
            Some(_) => return Err(format!("{k}: a list of text")),
        };
        Ok(raw)
    }

    /// Lines of text (empty ones dropped), for buttons and value bindings.
    pub fn lines(&self, k: &str) -> Result<Vec<String>, String> {
        match self.0.get(k) {
            None | Some(Value::Null) => Ok(Vec::new()),
            Some(Value::Str(s)) => Ok(s
                .lines()
                .map(|l| l.trim().to_owned())
                .filter(|l| !l.is_empty())
                .collect()),
            Some(Value::Array(a)) => a
                .iter()
                .map(|v| match v {
                    Value::Str(s) => Ok(s.trim().to_owned()),
                    _ => Err(format!("{k}: lines of text")),
                })
                .collect(),
            Some(_) => Err(format!("{k}: lines of text")),
        }
    }

    pub fn reject_unknown(&self, known: &[&str]) -> Result<(), String> {
        match self.0.keys().find(|k| !known.contains(&k.as_str())) {
            Some(k) => Err(format!("{k}: unknown")),
            None => Ok(()),
        }
    }
}

/// A node name: one lowercase segment.
pub fn check_name(n: &str, what: &str) -> Result<(), String> {
    let ok = !n.is_empty()
        && n.len() <= 48
        && n.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
        && n.as_bytes()[0].is_ascii_alphanumeric();
    if ok {
        Ok(())
    } else {
        Err(format!(
            "{what} {n:?}: 1–48 of a-z, 0-9, _ and -, starting with a letter or a digit"
        ))
    }
}

/// A full node key, `wy/<site>/<section>[/…]`, no wildcards.
pub fn check_key(k: &str) -> Result<(), String> {
    let rest = k
        .strip_prefix("wy/")
        .ok_or_else(|| format!("{k}: a full key, wy/<site>/…"))?;
    let segs: Vec<&str> = rest.split('/').collect();
    if segs.len() < 2 {
        return Err(format!("{k}: at least wy/<site>/<section>"));
    }
    if segs
        .iter()
        .any(|s| s.is_empty() || s.contains(['*', '$', '~', '?', '#']) || *s == "." || *s == "..")
    {
        return Err(format!("{k}: a plain node key"));
    }
    if k.len() > 512 {
        return Err("a key over 512 bytes".into());
    }
    Ok(())
}

/// Where a bot's API is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub tls: bool,
    pub host: String,
    pub port: u16,
    /// Path prefix (no trailing slash).
    pub base: String,
}

pub fn loopback(host: &str) -> bool {
    host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

pub fn parse_api(url: &str) -> Result<Endpoint, String> {
    let (tls, host, port, base) =
        wyrm_history_sync::http::parse_url(url).map_err(|e| format!("api_url: {e}"))?;
    if !tls && !loopback(&host) {
        return Err(
            "api_url: https only (http only to loopback, for a local Bot API server)".into(),
        );
    }
    Ok(Endpoint {
        tls,
        host: host.to_ascii_lowercase(),
        port,
        base,
    })
}

/// The endpoint is in the link's `net` allowlist (text, ADR 0012 syntax).
pub fn check_net(net: &str, ep: &Endpoint) -> Result<(), String> {
    let policy = NetPolicy::parse(net).map_err(|e| format!("net: {e}"))?;
    let ok = match ep.host.parse::<IpAddr>() {
        Ok(ip) => policy.allows(ip, ep.port),
        Err(_) if ep.host == "localhost" => {
            policy.allows(IpAddr::V4(std::net::Ipv4Addr::LOCALHOST), ep.port)
        }
        Err(_) => policy.allows_named(
            &ep.host,
            IpAddr::V4(std::net::Ipv4Addr::new(198, 51, 100, 1)),
            ep.port,
        ),
    };
    if ok {
        Ok(())
    } else {
        Err(format!(
            "{}:{} is not in the link's net allowlist: add `{}:{}` to the link's net",
            ep.host, ep.port, ep.host, ep.port
        ))
    }
}

// ---------- bot ----------

#[derive(Debug, Clone, PartialEq)]
pub struct BotDef {
    pub name: String,
    pub kind: Kind,
    pub enabled: bool,
    pub api_url: String,
    pub endpoint: Endpoint,
    pub ca_pem: Option<String>,
    pub timeout_ms: u32,
    pub format: Format,
    /// Telegram: read updates and answer paired users' commands.
    pub commands: bool,
    pub poll_s: u64,
    /// Telegram: leave a group or channel the bot was added to that is no recipient.
    pub leave_unknown: bool,
    /// Commands per minute per chat user.
    pub rate_per_min: u64,
    pub queue_max: u64,
    /// [`Platform::sender`]: the login, when it is not `from`.
    pub user: Option<String>,
    /// [`Platform::sender`]: the sender's address.
    pub from: Option<String>,
    /// [`crate::api::Extra::bot_fields`] that have a value.
    pub more: BTreeMap<String, String>,
}

pub const BOT_FIELDS: [&str; 12] = [
    "enabled",
    "api_url",
    "ca_pem",
    "timeout_ms",
    "format",
    "commands",
    "poll_s",
    "leave_unknown",
    "rate_per_min",
    "queue_max",
    "user",
    "from",
];

/// An email address as a recipient or a sender may name it: `local@domain`, printable ASCII,
/// nothing that could end a header or an SMTP command (no space, `<`, `>`, `,`, `;`, `"`).
pub fn is_address(a: &str) -> bool {
    (3..=254).contains(&a.len())
        && a.bytes().all(|b| {
            b.is_ascii_graphic()
                && !matches!(b, b'<' | b'>' | b',' | b';' | b'"' | b'\\' | b'(' | b')')
        })
        && a.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && local.len() <= 64
                && domain.contains('.')
                && !domain.contains('@')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && !domain.contains("..")
        })
}

/// A file name a message may carry: 1–100 bytes of letters, digits, `.`, `_` and `-`, not
/// starting with a dot, so it needs no quoting or encoding in any header.
pub fn file_name_ok(n: &str) -> bool {
    (1..=100).contains(&n.len())
        && !n.starts_with('.')
        && n.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// The error of a file name that is not [`file_name_ok`].
pub fn file_name_error(n: &str) -> String {
    format!("file name {n:?}: 1–100 letters, digits, ., _ or -, not starting with a dot")
}

fn check_file_name(n: &str) -> Result<(), String> {
    if file_name_ok(n) {
        Ok(())
    } else {
        Err(file_name_error(n))
    }
}

/// The MIME type of a file by its name's extension (`application/octet-stream` otherwise).
pub fn mime_of(name: &str) -> &'static str {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "txt" | "log" => "text/plain",
        "csv" => "text/csv",
        "json" => "application/json",
        "xml" => "application/xml",
        "html" | "htm" => "text/html",
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "zip" => "application/zip",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        _ => "application/octet-stream",
    }
}

/// What a bot's Add or Edit is checked against beyond its own form: the link's `net` and params.
pub struct LinkCtx<'a> {
    pub net: Option<&'a str>,
    pub params: &'a Map,
}

impl BotDef {
    /// `link`: run the platform's checks across fields and the link's params
    /// ([`crate::api::Extra::check_bot`]); `None` when a stored bot is loaded.
    pub fn parse(
        name: &str,
        kind: Kind,
        m: &Map,
        link: Option<&LinkCtx<'_>>,
    ) -> Result<Self, String> {
        check_name(name, "name")?;
        let net = link.and_then(|l| l.net);
        let f = Form(m);
        let extra = &kind.extra;
        let known: Vec<&str> = BOT_FIELDS
            .iter()
            .copied()
            .chain(extra.bot_fields.iter().map(|b| b.name))
            .collect();
        f.reject_unknown(&known)?;
        let mut more = BTreeMap::new();
        for b in extra.bot_fields {
            let v = if b.choices.is_empty() {
                f.text(b.name)?.map(|t| t.trim().to_owned())
            } else {
                f.choice(b.name, b.choices)?
            };
            let v = v
                .filter(|t| !t.is_empty())
                .or_else(|| Some(b.default.to_owned()).filter(|d| !d.is_empty()));
            if let Some(v) = v {
                let ok = v.len() <= MAX_FIELD && !v.chars().any(char::is_control);
                if !ok {
                    return Err(format!("{}: one line of at most {MAX_FIELD} bytes", b.name));
                }
                more.insert(b.name.to_owned(), v);
            }
        }
        let api_url = f
            .text("api_url")?
            .unwrap_or_else(|| kind.default_api().to_owned());
        let endpoint = (kind.parse_api)(&api_url)?;
        if let Some(net) = net {
            check_net(net, &endpoint)?;
        }
        let format = match f.choice("format", &kind.format_names())? {
            None => kind.default_format(),
            Some(s) => Format::from_name(&s)
                .filter(|x| kind.formats().contains(x))
                .ok_or_else(|| {
                    let names: Vec<&str> = kind.formats().iter().map(|x| x.name()).collect();
                    format!("format: one of {}", names.join(", "))
                })?,
        };
        let commands = f.flag("commands", kind.inbound)?;
        if commands && !kind.inbound {
            return Err(format!(
                "commands: {} bots only send (ADR 0039)",
                kind.display
            ));
        }
        let user = f.text("user")?.map(|u| u.trim().to_owned());
        let from = f.text("from")?.map(|u| u.trim().to_owned());
        if kind.sender {
            match &from {
                Some(a) if is_address(a) => {}
                Some(_) => return Err("from: an email address (name@example.com)".into()),
                None => return Err("from: required (the sender's address)".into()),
            }
            if let Some(u) = &user {
                let ok = !u.is_empty() && u.len() <= 256 && u.bytes().all(|b| b.is_ascii_graphic());
                if !ok {
                    return Err("user: the login, printable, no spaces".into());
                }
            }
        } else if user.is_some() || from.is_some() {
            return Err(format!("user, from: not for {}", kind.display));
        }
        Ok(Self {
            name: name.to_owned(),
            kind,
            user,
            from,
            enabled: f.flag("enabled", true)?,
            api_url,
            endpoint,
            ca_pem: f.text("ca_pem")?,
            timeout_ms: f.uint("timeout_ms", 3000, 500, 8000)? as u32,
            format,
            commands,
            poll_s: f.uint("poll_s", 3, 1, 300)?,
            leave_unknown: f.flag("leave_unknown", true)?,
            rate_per_min: f.uint("rate_per_min", 20, 1, 600)?,
            queue_max: f.uint("queue_max", 500, 1, 5000)?,
            more,
        })
        .and_then(|def| {
            if let Some(l) = link {
                (extra.check_bot)(&def, l.net, l.params)?;
            }
            Ok(def)
        })
    }

    pub fn to_value(&self) -> Value {
        let mut m = Map::new();
        m.insert("name".into(), Value::Str(self.name.clone()));
        m.insert("kind".into(), Value::Str(self.kind.name.into()));
        m.insert("enabled".into(), Value::Bool(self.enabled));
        m.insert("api_url".into(), Value::Str(self.api_url.clone()));
        if let Some(c) = &self.ca_pem {
            m.insert("ca_pem".into(), Value::Str(c.clone()));
        }
        m.insert("timeout_ms".into(), Value::UInt(self.timeout_ms.into()));
        m.insert("format".into(), Value::Str(self.format.name().into()));
        m.insert("commands".into(), Value::Bool(self.commands));
        m.insert("poll_s".into(), Value::UInt(self.poll_s));
        m.insert("leave_unknown".into(), Value::Bool(self.leave_unknown));
        m.insert("rate_per_min".into(), Value::UInt(self.rate_per_min));
        m.insert("queue_max".into(), Value::UInt(self.queue_max));
        for (k, v) in [("user", &self.user), ("from", &self.from)] {
            if let Some(v) = v {
                m.insert(k.into(), Value::Str(v.clone()));
            }
        }
        for (k, v) in &self.more {
            m.insert(k.clone(), Value::Str(v.clone()));
        }
        Value::Map(m)
    }

    /// The editable fields (what an Edit form starts from).
    pub fn fields(&self) -> Map {
        let Value::Map(mut m) = self.to_value() else {
            return Map::new();
        };
        m.remove("name");
        m.remove("kind");
        m
    }

    pub fn from_value(v: &Value, kind: Kind) -> Result<Self, String> {
        let Value::Map(m) = v else {
            return Err("bot: not a map".into());
        };
        let f = Form(m);
        let name = f.required("name")?;
        if f.required("kind")? != kind.name {
            return Err(format!("bot: not a {} bot", kind.display));
        }
        let mut rest = m.clone();
        rest.remove("name");
        rest.remove("kind");
        Self::parse(&name, kind, &rest, None)
    }
}

// ---------- recipient ----------

#[derive(Debug, Clone, PartialEq)]
pub struct Recipient {
    pub name: String,
    /// Telegram: a chat id (`-100…`), `@channel` or `user:<paired user>`; Slack: a channel id.
    pub chat: String,
    /// Telegram forum topic (`message_thread_id`) or Slack `thread_ts`.
    pub thread: Option<String>,
    /// Telegram groups: paired users may give commands here.
    pub commands: bool,
    pub silent: bool,
}

pub const RECIPIENT_FIELDS: [&str; 4] = ["chat", "thread", "commands", "silent"];

impl Recipient {
    pub fn parse(name: &str, kind: Kind, m: &Map) -> Result<Self, String> {
        check_name(name, "name")?;
        let f = Form(m);
        f.reject_unknown(&RECIPIENT_FIELDS)?;
        let chat = f.required("chat")?.trim().to_owned();
        check_chat(kind, &chat)?;
        let thread = f.text("thread")?.map(|t| t.trim().to_owned());
        if let Some(t) = &thread {
            (kind.check_thread)(t)?;
        }
        let commands = f.flag("commands", false)?;
        if commands && !kind.inbound {
            return Err(format!(
                "commands: {} bots only send (ADR 0039)",
                kind.display
            ));
        }
        Ok(Self {
            name: name.to_owned(),
            chat,
            thread,
            commands,
            silent: f.flag("silent", false)?,
        })
    }

    pub fn to_map(&self) -> Map {
        let mut m = Map::new();
        m.insert("name".into(), Value::Str(self.name.clone()));
        m.insert("chat".into(), Value::Str(self.chat.clone()));
        if let Some(t) = &self.thread {
            m.insert("thread".into(), Value::Str(t.clone()));
        }
        m.insert("commands".into(), Value::Bool(self.commands));
        m.insert("silent".into(), Value::Bool(self.silent));
        m
    }

    pub fn to_value(&self) -> Value {
        Value::Map(self.to_map())
    }

    pub fn from_value(v: &Value, kind: Kind) -> Result<Self, String> {
        let Value::Map(m) = v else {
            return Err("recipient: not a map".into());
        };
        let name = Form(m).required("name")?;
        let mut rest = m.clone();
        rest.remove("name");
        Self::parse(&name, kind, &rest)
    }

    /// The paired user a `user:<name>` recipient names.
    pub fn user(&self) -> Option<&str> {
        self.chat.strip_prefix("user:")
    }
}

pub fn check_chat(kind: Kind, chat: &str) -> Result<(), String> {
    if let Some(u) = chat.strip_prefix("user:") {
        if !kind.inbound {
            return Err(format!(
                "chat: user:<name> is for paired users; {} bots have none",
                kind.display
            ));
        }
        return check_name(u, "chat user");
    }
    (kind.check_chat)(chat)
}

// ---------- template ----------

/// One inline button: its label and where it goes (`https://…` or a `/command`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    pub label: String,
    pub target: String,
}

impl Button {
    pub fn is_url(&self) -> bool {
        // only the scheme: a target may hold `{{var}}` until it is filled in
        wyrm_core::weburl::split_scheme(&self.target)
            .is_some_and(|(scheme, _)| wyrm_core::weburl::HttpScheme::from_name(scheme).is_some())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    pub name: String,
    pub kind: MsgKind,
    pub format: Format,
    /// [`Platform::titles`]: the subject or heading, with placeholders; empty = none.
    pub title: String,
    /// The text (the caption of a photo or document).
    pub text: String,
    /// Photo or document: an `https://` URL or a Telegram `file_id`.
    pub media: String,
    pub lat: String,
    pub lon: String,
    /// Rows of buttons.
    pub buttons: Vec<Vec<Button>>,
    /// JSON of the platform's own ([`Platform::blocks_about`]: Slack Block Kit, the body of a
    /// Teams card, a webhook's `data`), placeholders as JSON string content.
    pub blocks: String,
    /// Recipients when a send names none.
    pub to: Vec<String>,
    pub silent: bool,
    pub protect: bool,
    pub preview: bool,
    /// `alias → full key`: live values the text may name.
    pub values: Vec<(String, String)>,
    /// [`crate::api::Extra::attachments`]: `file name → alias` of a value sent as a file.
    pub attach: Vec<(String, String)>,
}

pub const TEMPLATE_FIELDS: [&str; 15] = [
    "kind", "format", "title", "text", "media", "lat", "lon", "buttons", "blocks", "to", "silent",
    "protect", "preview", "values", "attach",
];

wyrm_core::name_enum! {
    /// The arguments of a send that carry a file on platforms with attachments.
    pub enum FileArg as "file argument" {
        File => "file",
        FileName => "file_name",
    }
}

/// A template's `attach` lines: `file name = alias` of one of its values.
fn parse_attach(
    f: &Form<'_>,
    kind: Kind,
    values: &[(String, String)],
) -> Result<Vec<(String, String)>, String> {
    let mut attach = Vec::new();
    for line in f.lines("attach")? {
        if !kind.extra.attachments {
            return Err(format!("attach: {} messages carry no files", kind.display));
        }
        let (file, alias) = line
            .split_once('=')
            .ok_or_else(|| format!("attach: {line:?}: file name = alias"))?;
        let (file, alias) = (file.trim(), alias.trim());
        check_file_name(file).map_err(|e| format!("attach: {e}"))?;
        if !values.iter().any(|(a, _)| a == alias) {
            return Err(format!(
                "attach: {alias} is none of the template's values (alias = wy/<site>/…)"
            ));
        }
        if attach.iter().any(|(f, _): &(String, String)| f == file) {
            return Err(format!("attach: {file} twice"));
        }
        attach.push((file.to_owned(), alias.to_owned()));
    }
    if attach.len() > MAX_ATTACHMENTS {
        return Err(format!("attach: at most {MAX_ATTACHMENTS} files"));
    }
    Ok(attach)
}

impl Template {
    pub fn parse(name: &str, kind: Kind, m: &Map) -> Result<Self, String> {
        check_name(name, "name")?;
        let f = Form(m);
        f.reject_unknown(&TEMPLATE_FIELDS)?;
        let kinds: Vec<&str> = MsgKind::ALL.iter().map(|k| k.name()).collect();
        let msg = match f.choice("kind", &kinds)? {
            None => MsgKind::Text,
            Some(s) => MsgKind::from_name(&s).ok_or("kind: text, photo, document or location")?,
        };
        let format = match f.choice("format", &kind.format_names())? {
            None => kind.default_format(),
            Some(s) => Format::from_name(&s)
                .filter(|x| kind.formats().contains(x))
                .ok_or("format: not for this bot's platform")?,
        };
        let title = f.text("title")?.unwrap_or_default();
        if !title.is_empty() && !kind.titles {
            return Err(format!("title: not for {}", kind.display));
        }
        if title.len() > MAX_TITLE {
            return Err(format!("title: at most {MAX_TITLE} bytes"));
        }
        let text = f.text("text")?.unwrap_or_default();
        if text.len() > MAX_TEMPLATE_TEXT {
            return Err(format!("text: at most {MAX_TEMPLATE_TEXT} bytes"));
        }
        let media = f.text("media")?.unwrap_or_default();
        let lat = f.text("lat")?.unwrap_or_default();
        let lon = f.text("lon")?.unwrap_or_default();
        let blocks = f.text("blocks")?.unwrap_or_default();
        match msg {
            MsgKind::Text if text.is_empty() && blocks.is_empty() => {
                return Err("text: required".into())
            }
            // with attachments a send's `file` may be the photo or document
            MsgKind::Photo | MsgKind::Document if media.is_empty() && !kind.extra.attachments => {
                return Err("media: a URL or a file_id".into())
            }
            MsgKind::Location if lat.is_empty() || lon.is_empty() => {
                return Err("lat, lon: required for a location".into())
            }
            _ => {}
        }
        if !blocks.is_empty() {
            if !kind.blocks {
                return Err(format!("blocks: not for {}", kind.display));
            }
            if blocks.len() > MAX_BLOCKS {
                return Err(format!("blocks: at most {MAX_BLOCKS} bytes"));
            }
            // placeholders render to JSON string content: the template must be JSON already
            let probe = render::render(&blocks, kind.blocks_escape, &|_, _| Some(String::new()))
                .map_err(|e| format!("blocks: {e}"))?;
            let json = serde_json::from_str::<serde_json::Value>(&probe)
                .map_err(|e| format!("blocks: {} ({e})", kind.blocks_about))?;
            if !kind.blocks_shape.fits(&json) {
                return Err(format!("blocks: {}", kind.blocks_about));
            }
        }
        let mut buttons = Vec::new();
        for line in f.lines("buttons")? {
            let mut row = Vec::new();
            for b in line.split(";;") {
                let (label, target) = b.split_once('|').ok_or_else(|| {
                    format!("buttons: {b:?}: Label | https://… or Label | /command")
                })?;
                let (label, target) = (label.trim(), target.trim());
                let button = Button {
                    label: label.to_owned(),
                    target: target.to_owned(),
                };
                if label.is_empty() || label.len() > 64 {
                    return Err("buttons: a label of 1–64 bytes".into());
                }
                if button.is_url() {
                } else if target.starts_with('/') {
                    if !kind.command_buttons {
                        return Err(format!("buttons: {} buttons are links only", kind.display));
                    }
                    if target.len() > 64 {
                        return Err("buttons: a command of at most 64 bytes".into());
                    }
                } else {
                    return Err(format!("buttons: {target:?}: https://… or /command"));
                }
                row.push(button);
            }
            if row.len() > 8 {
                return Err("buttons: at most 8 per row".into());
            }
            buttons.push(row);
        }
        if buttons.len() > 10 {
            return Err("buttons: at most 10 rows".into());
        }
        let mut values = Vec::new();
        for line in f.lines("values")? {
            let (alias, key) = line
                .split_once('=')
                .ok_or_else(|| format!("values: {line:?}: alias = wy/<site>/…"))?;
            let (alias, key) = (alias.trim(), key.trim());
            render::check_var(alias).map_err(|e| format!("values: {e}"))?;
            if render::BUILTINS.contains(&alias) {
                return Err(format!("values: {alias} is a built-in"));
            }
            check_key(key).map_err(|e| format!("values: {e}"))?;
            if values.iter().any(|(a, _): &(String, String)| a == alias) {
                return Err(format!("values: {alias} twice"));
            }
            values.push((alias.to_owned(), key.to_owned()));
        }
        if values.len() > MAX_VALUES {
            return Err(format!("values: at most {MAX_VALUES}"));
        }
        let attach = parse_attach(&f, kind, &values)?;
        let to = f.list("to")?;
        for r in &to {
            check_name(r, "to")?;
        }
        let t = Self {
            name: name.to_owned(),
            kind: msg,
            format,
            title,
            text,
            media,
            lat,
            lon,
            buttons,
            blocks,
            to,
            silent: f.flag("silent", false)?,
            protect: f.flag("protect", false)?,
            preview: f.flag("preview", false)?,
            values,
            attach,
        };
        // every placeholder parses
        let vars = t.vars()?;
        if kind.extra.attachments {
            if let Some(v) = vars.iter().find(|v| FileArg::from_name(v).is_some()) {
                return Err(format!(
                    "{{{{{v}}}}}: a name the Send form keeps for the file"
                ));
            }
        }
        Ok(t)
    }

    /// Every text a placeholder may be in.
    pub fn parts(&self) -> Vec<&str> {
        let mut out = vec![
            self.title.as_str(),
            self.text.as_str(),
            self.media.as_str(),
            self.lat.as_str(),
            self.lon.as_str(),
            self.blocks.as_str(),
        ];
        for row in &self.buttons {
            for b in row {
                out.push(&b.label);
                out.push(&b.target);
            }
        }
        out
    }

    /// The variables a send passes: the placeholders that are neither values nor built-ins.
    pub fn vars(&self) -> Result<Vec<String>, String> {
        let mut out: Vec<String> = Vec::new();
        for p in self.parts() {
            for (name, _) in render::placeholders(p)? {
                if render::BUILTINS.contains(&name.as_str())
                    || self.values.iter().any(|(a, _)| *a == name)
                    || out.contains(&name)
                {
                    continue;
                }
                // the Send form's own fields
                if matches!(name.as_str(), "to" | "update" | "vars") {
                    return Err(format!(
                        "{{{{{name}}}}}: a name the Send form keeps for itself"
                    ));
                }
                out.push(name);
            }
        }
        Ok(out)
    }

    pub fn to_map(&self) -> Map {
        let mut m = Map::new();
        let s = |v: &str| Value::Str(v.to_owned());
        m.insert("name".into(), s(&self.name));
        m.insert("kind".into(), s(self.kind.name()));
        m.insert("format".into(), s(self.format.name()));
        for (k, v) in [
            ("title", &self.title),
            ("text", &self.text),
            ("media", &self.media),
            ("lat", &self.lat),
            ("lon", &self.lon),
            ("blocks", &self.blocks),
        ] {
            if !v.is_empty() {
                m.insert(k.into(), s(v));
            }
        }
        if !self.buttons.is_empty() {
            let lines: Vec<String> = self
                .buttons
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|b| format!("{} | {}", b.label, b.target))
                        .collect::<Vec<_>>()
                        .join(" ;; ")
                })
                .collect();
            m.insert("buttons".into(), s(&lines.join("\n")));
        }
        if !self.to.is_empty() {
            m.insert("to".into(), s(&self.to.join(", ")));
        }
        if !self.values.is_empty() {
            let lines: Vec<String> = self
                .values
                .iter()
                .map(|(a, k)| format!("{a} = {k}"))
                .collect();
            m.insert("values".into(), s(&lines.join("\n")));
        }
        if !self.attach.is_empty() {
            let lines: Vec<String> = self
                .attach
                .iter()
                .map(|(f, a)| format!("{f} = {a}"))
                .collect();
            m.insert("attach".into(), s(&lines.join("\n")));
        }
        m.insert("silent".into(), Value::Bool(self.silent));
        m.insert("protect".into(), Value::Bool(self.protect));
        m.insert("preview".into(), Value::Bool(self.preview));
        m
    }

    pub fn to_value(&self) -> Value {
        Value::Map(self.to_map())
    }

    pub fn from_value(v: &Value, kind: Kind) -> Result<Self, String> {
        let Value::Map(m) = v else {
            return Err("template: not a map".into());
        };
        let name = Form(m).required("name")?;
        let mut rest = m.clone();
        rest.remove("name");
        Self::parse(&name, kind, &rest)
    }
}

// ---------- chat user ----------

wyrm_core::name_enum! {
    pub enum UserStatus as "user status" {
        /// Invited: waits for `/start <code>` from its account.
        Pending => "pending",
        Active => "active",
        Disabled => "disabled",
    }
}

/// A chat account allowed to talk to a bot.
#[derive(Debug, Clone, PartialEq)]
pub struct User {
    pub name: String,
    /// `read` (/get) or `write` (/get, /set, /do).
    pub level: Perm,
    /// Key prefixes the user's commands may name.
    pub select: Vec<String>,
    pub status: UserStatus,
    /// The Telegram user id it is paired with (never a username: those change hands).
    pub chat_id: Option<i64>,
    /// SHA-256 (hex) of the pending pairing code.
    pub code_hash: Option<String>,
    pub code_expires_us: u64,
    pub paired_us: u64,
}

pub const USER_FIELDS: [&str; 2] = ["level", "select"];

wyrm_core::name_enum! {
    /// The levels a chat user may have, in the order the forms declare them: the `read`
    /// and `write` of [`Perm`].
    pub enum UserLevel as "level" {
        /// `/get`.
        Read => "read",
        /// Also `/set` and `/do`.
        Write => "write",
    }
}

impl UserLevel {
    pub fn perm(self) -> Perm {
        match self {
            UserLevel::Read => Perm::Read,
            UserLevel::Write => Perm::Write,
        }
    }
}

impl User {
    /// The level and selection of an Invite or Edit form.
    pub fn parse_rights(m: &Map, site: Option<&str>) -> Result<(Perm, Vec<String>), String> {
        let f = Form(m);
        f.reject_unknown(&USER_FIELDS)?;
        let level = match f.choice("level", UserLevel::NAMES)? {
            None => Perm::Read,
            Some(n) => UserLevel::from_name(&n)
                .ok_or("level: read or write")?
                .perm(),
        };
        let mut select = f.list("select")?;
        if select.is_empty() {
            let site = site.ok_or("select: required (full keys)")?;
            select = vec![format!("wy/{site}/downstream")];
        }
        for k in &select {
            check_key(k).map_err(|e| format!("select: {e}"))?;
        }
        if select.len() > MAX_SELECT {
            return Err(format!("select: at most {MAX_SELECT} keys"));
        }
        Ok((level, select))
    }

    pub fn to_value(&self) -> Value {
        let mut m = Map::new();
        m.insert("name".into(), Value::Str(self.name.clone()));
        m.insert("level".into(), Value::Str(self.level.name().into()));
        m.insert(
            "select".into(),
            Value::Array(self.select.iter().cloned().map(Value::Str).collect()),
        );
        m.insert("status".into(), Value::Str(self.status.name().into()));
        if let Some(id) = self.chat_id {
            m.insert("chat_id".into(), Value::Int(id));
        }
        if let Some(h) = &self.code_hash {
            m.insert("code_hash".into(), Value::Str(h.clone()));
        }
        m.insert("code_expires_us".into(), Value::UInt(self.code_expires_us));
        m.insert("paired_us".into(), Value::UInt(self.paired_us));
        Value::Map(m)
    }

    pub fn from_value(v: &Value) -> Result<Self, String> {
        let Value::Map(m) = v else {
            return Err("user: not a map".into());
        };
        let f = Form(m);
        let name = f.required("name")?;
        check_name(&name, "name")?;
        let level = Perm::from_name(&f.required("level")?)
            .filter(|p| matches!(p, Perm::Read | Perm::Write))
            .ok_or("user: bad level")?;
        let select = f.list("select")?;
        let status = UserStatus::from_name(&f.required("status")?).ok_or("user: bad status")?;
        let chat_id = match m.get("chat_id") {
            Some(Value::Int(i)) => Some(*i),
            Some(Value::UInt(u)) => i64::try_from(*u).ok(),
            _ => None,
        };
        Ok(Self {
            name,
            level,
            select,
            status,
            chat_id,
            code_hash: f.text("code_hash")?,
            code_expires_us: f.uint("code_expires_us", 0, 0, u64::MAX)?,
            paired_us: f.uint("paired_us", 0, 0, u64::MAX)?,
        })
    }

    /// The user's own selection lets it name `key` at `need`.
    pub fn may(&self, key: &str, need: Perm) -> bool {
        self.status == UserStatus::Active
            && self.level >= need
            && self
                .select
                .iter()
                .any(|p| key == p || key.starts_with(&format!("{p}/")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_platforms::{CHATTY, QUIET};

    fn m(pairs: &[(&str, &str)]) -> Map {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), Value::Str((*v).to_owned())))
            .collect()
    }

    /// A typed enum arrives as its index in the list the form declares
    /// (spec 02; the MCP connector and Studio send it so), or as its name.
    #[test]
    fn typed_enums_are_read_by_index_or_name() {
        let with = |k: &str, v: Value| -> Map { [(k.to_owned(), v)].into_iter().collect() };
        // CHATTY declares html, markdown, plain
        let b = BotDef::parse("ops", &CHATTY, &with("format", Value::UInt(0)), None).unwrap();
        assert_eq!(b.format, Format::Html);
        let b = BotDef::parse("ops", &CHATTY, &with("format", Value::UInt(2)), None).unwrap();
        assert_eq!(b.format, Format::Plain);
        let e = BotDef::parse("ops", &CHATTY, &with("format", Value::UInt(3)), None);
        assert_eq!(e.unwrap_err(), "format: one of html, markdown, plain");
        let e = BotDef::parse("ops", &CHATTY, &with("format", Value::Int(-1)), None);
        assert!(e.unwrap_err().starts_with("format: one of"));
        // QUIET declares mrkdwn, plain: index 0 is mrkdwn there
        let b = BotDef::parse("ops", &QUIET, &with("format", Value::UInt(0)), None).unwrap();
        assert_eq!(b.format, Format::Mrkdwn);

        let (level, _) = User::parse_rights(&with("level", Value::UInt(1)), Some("s")).unwrap();
        assert_eq!(level, Perm::Write);
        let (level, _) = User::parse_rights(&with("level", Value::UInt(0)), Some("s")).unwrap();
        assert_eq!(level, Perm::Read);
        let (level, _) =
            User::parse_rights(&with("level", Value::Str("write".into())), Some("s")).unwrap();
        assert_eq!(level, Perm::Write);
        assert!(User::parse_rights(&with("level", Value::UInt(2)), Some("s")).is_err());

        let mut t = with("kind", Value::UInt(1));
        t.insert("format".into(), Value::UInt(0));
        t.insert("text".into(), Value::Str("hi".into()));
        t.insert(
            "media".into(),
            Value::Str("https://example.com/a.png".into()),
        );
        let tpl = Template::parse("t", &CHATTY, &t).unwrap();
        assert_eq!(tpl.kind, MsgKind::Photo);
        assert_eq!(tpl.format, Format::Html);
    }

    #[test]
    fn bot_defaults_and_bounds() {
        let b = BotDef::parse(
            "ops",
            &CHATTY,
            &Map::new(),
            Some(&LinkCtx {
                net: Some("api.chatty.example:443"),
                params: &Map::new(),
            }),
        )
        .unwrap();
        assert_eq!(b.endpoint.host, "api.chatty.example");
        assert_eq!(b.format, Format::Html);
        assert!(b.commands);
        let e = BotDef::parse(
            "ops",
            &CHATTY,
            &Map::new(),
            Some(&LinkCtx {
                net: Some("quiet.example:443"),
                params: &Map::new(),
            }),
        );
        assert!(e.unwrap_err().contains("not in the link's net"));
        let e = BotDef::parse("ops", &QUIET, &m(&[("format", "html")]), None);
        assert!(e.is_err());
        let e = BotDef::parse(
            "ops",
            &CHATTY,
            &m(&[("api_url", "http://example.com")]),
            None,
        );
        assert!(e.unwrap_err().contains("https only"));
        assert!(BotDef::parse("Ops", &CHATTY, &Map::new(), None).is_err());
        let b2 = BotDef::from_value(&b.to_value(), &CHATTY).unwrap();
        assert_eq!(b, b2);
    }

    #[test]
    fn recipients_by_platform() {
        assert!(Recipient::parse("g", &CHATTY, &m(&[("chat", "-1001234567890")])).is_ok());
        assert!(Recipient::parse("g", &CHATTY, &m(&[("chat", "@plant_alerts")])).is_ok());
        assert!(Recipient::parse("g", &CHATTY, &m(&[("chat", "user:ann")])).is_ok());
        assert!(Recipient::parse("g", &CHATTY, &m(&[("chat", "ann")])).is_err());
        assert!(Recipient::parse("g", &QUIET, &m(&[("chat", "C0123ABC")])).is_ok());
        assert!(Recipient::parse("g", &QUIET, &m(&[("chat", "user:ann")])).is_err());
        assert!(Recipient::parse(
            "g",
            &QUIET,
            &m(&[("chat", "C0123ABC"), ("thread", "1700000000.000100")])
        )
        .is_ok());
        assert!(
            Recipient::parse("g", &CHATTY, &m(&[("chat", "-100123"), ("thread", "x")])).is_err()
        );
    }

    #[test]
    fn templates_validate_their_parts() {
        let t = Template::parse(
            "high",
            &CHATTY,
            &m(&[
                ("text", "<b>{{name}}</b>: {{temp:.1}} °C at {{now}}"),
                ("values", "temp = wy/s/downstream/plc/t1"),
                (
                    "buttons",
                    "Open | https://x.example/{{name}} ;; Ack | /do wy/s/downstream/alarm/a ack",
                ),
                ("to", "ops, night"),
            ]),
        )
        .unwrap();
        assert_eq!(t.vars().unwrap(), vec!["name".to_owned()]);
        assert_eq!(t.buttons[0].len(), 2);
        assert_eq!(t.to, vec!["ops", "night"]);
        assert_eq!(Template::from_value(&t.to_value(), &CHATTY).unwrap(), t);
        assert!(Template::parse("x", &CHATTY, &m(&[("kind", "photo")])).is_err());
        assert!(Template::parse("x", &CHATTY, &m(&[("text", "{{oops")])).is_err());
        assert!(Template::parse(
            "x",
            &QUIET,
            &m(&[("text", "a"), ("buttons", "Ack | /do x")])
        )
        .is_err());
        assert!(Template::parse(
            "x",
            &QUIET,
            &m(&[(
                "blocks",
                r#"[{"type":"section","text":{"type":"mrkdwn","text":"{{a}}"}}]"#
            )])
        )
        .is_ok());
        assert!(Template::parse("x", &QUIET, &m(&[("blocks", "{nope")])).is_err());
        assert!(Template::parse(
            "x",
            &CHATTY,
            &m(&[("text", "a"), ("values", "now = wy/s/x")])
        )
        .is_err());
    }

    #[test]
    fn user_rights_need_active_status_level_and_selection() {
        let (level, select) = User::parse_rights(
            &m(&[("level", "write"), ("select", "wy/s/downstream/plc")]),
            Some("s"),
        )
        .unwrap();
        let mut u = User {
            name: "ann".into(),
            level,
            select,
            status: UserStatus::Pending,
            chat_id: None,
            code_hash: None,
            code_expires_us: 0,
            paired_us: 0,
        };
        assert!(!u.may("wy/s/downstream/plc/t1", Perm::Read));
        u.status = UserStatus::Active;
        assert!(u.may("wy/s/downstream/plc/t1", Perm::Write));
        assert!(!u.may("wy/s/downstream/plc2/t1", Perm::Read));
        u.level = Perm::Read;
        assert!(!u.may("wy/s/downstream/plc/t1", Perm::Write));
        assert_eq!(User::from_value(&u.to_value()).unwrap(), u);
        let (_, d) = User::parse_rights(&Map::new(), Some("s")).unwrap();
        assert_eq!(d, vec!["wy/s/downstream"]);
    }
}
