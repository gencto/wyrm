//! What a platform is ([`Platform`]: one link crate each, ADR 0074), the fields every upstream
//! takes (one table that both the Add/Edit forms and the validation use), the parsed [`Def`],
//! and the pieces the platforms share (URL parsing, JSON values, device and metric names from
//! keys).

use std::collections::BTreeMap;
use std::net::IpAddr;
use wyrm_core::weburl::{Url, UrlError};

use base64::Engine as _;
use wyrm_core::{Quality, Sample, TypeCode, Value};
use wyrm_link_api::net::NetPolicy;
use wyrm_link_api::{AppError, Host, ListChange, ReqId, SubId};

use crate::decode::{self, FormFlag, FormNumber, FormText, Keys};
use crate::{Lost, Up, Upstream};
use wyrm_core::args::Fault;
use wyrm_core::decode::DecodeError;

pub type Map = BTreeMap<String, Value>;

/// How an upstream reaches its platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    /// An MQTT 3.1.1 session of the core's own client ([`crate::mqtt`]).
    Mqtt,
    /// HTTP/1.1 requests the platform makes on [`Up::http`].
    Http,
}

impl Transport {
    pub fn schemes(self) -> &'static [Scheme] {
        match self {
            Transport::Mqtt => MQTT_SCHEMES,
            Transport::Http => HTTPS_SCHEMES,
        }
    }
}

/// What the link knows of its host: the site and the link's own key.
#[derive(Debug, Clone, Copy)]
pub struct Ctx<'a> {
    pub site: Option<&'a str>,
    pub own: Option<&'a str>,
}

/// What an MQTT CONNECT carries beside the client id and the keep-alive.
#[derive(Debug, Default)]
pub struct Login {
    pub username: Option<String>,
    pub password: Option<Vec<u8>>,
    pub will: Option<Will>,
    /// The credentials run out then (UTC µs): the session is opened again shortly before.
    pub until_us: Option<u64>,
}

impl Login {
    /// The field `username` and the secret as the password: what a plain MQTT broker takes.
    pub fn plain(def: &Def, secret: Option<&str>) -> Self {
        let u = def.str("username");
        Login {
            username: (!u.is_empty()).then(|| u.to_owned()),
            password: secret.map(|s| s.as_bytes().to_vec()),
            ..Login::default()
        }
    }
}

/// The will of a session (QoS 1).
#[derive(Debug)]
pub struct Will {
    pub topic: String,
    pub payload: Vec<u8>,
    pub retain: bool,
}

/// A number leaf an upstream of a platform shows beside the common ones.
pub struct Leaf {
    pub name: &'static str,
    pub about: &'static str,
}

/// The upstreams of a link, by name.
pub type Ups<P> = BTreeMap<String, Upstream<P>>;

/// One platform: a link crate implements it once and exports `Uplink<P>` (ADR 0074). The
/// value is the platform's own state of one upstream; [`Platform::Link`] is what it keeps
/// for the whole link. The core never asks which platform it runs.
pub trait Platform: Sized + 'static {
    /// The link's name: `App::NAME`, the driver and the package.
    const NAME: &'static str;
    /// The link crate's version.
    const VERSION: &'static str;
    /// `attr.kind` of an upstream's node.
    const KIND: &'static str;
    /// The platform as a person reads it ("Sparkplug B").
    const DISPLAY: &'static str;
    /// What ▸ Set password keeps.
    const SECRET_ABOUT: &'static str;
    /// An upstream cannot connect without a secret.
    const NEEDS_SECRET: bool = false;
    const TRANSPORT: Transport = Transport::Mqtt;
    /// The platform's own fields, after [`COMMON`], in the order of the form. The core checks
    /// those of [`MQTT_SESSION`] itself where a platform lists them.
    const FIELDS: &'static [&'static [Field]];
    /// The placeholder of `url` in the form.
    const URL_HINT: &'static str = "mqtts://broker.example:8883";
    /// The one thing the platform keeps per upstream in the link's store, as `<slot>/<name>`
    /// ([`crate::store::slot_get`]); removed with the upstream.
    const SLOT: Option<&'static str> = None;
    /// Number leaves of an upstream beside the common ones ([`Platform::leaf`]).
    const LEAVES: &'static [Leaf] = &[];
    /// What the platform keeps for the whole link.
    type Link: Default;

    /// Checks the platform's own fields of `m` into `extra` (what [`Def::str`], [`Def::uint`]
    /// and [`Def::flag`] read). It may give `url` a default.
    fn parse(
        m: &Map,
        site: Option<&str>,
        extra: &mut Map,
        url: &mut Option<String>,
    ) -> Result<(), ParseError>;

    fn new(def: &Def, ctx: Ctx<'_>) -> Self;

    /// The MQTT client id when the field `client_id` is empty; `None`: `wyrm-<site>-<name>`.
    fn client_id(_def: &Def) -> Option<String> {
        None
    }

    /// Before a session opens (not for ▸ Test connection): what must be kept first.
    fn open(&mut self, _def: &Def, _host: &mut dyn Host) -> Result<(), Lost> {
        Ok(())
    }

    /// What the CONNECT carries.
    fn login(
        &self,
        def: &Def,
        _now: u64,
        _ctx: Ctx<'_>,
        secret: Option<&str>,
    ) -> Result<Login, LoginError> {
        Ok(Login::plain(def, secret))
    }

    /// The CONNACK came: the topic filters to subscribe to, with their QoS.
    fn session_up(&mut self, _def: &Def) -> Vec<(String, u8)> {
        Vec::new()
    }

    /// A PUBLISH came on a subscribed topic.
    fn message(
        &mut self,
        _def: &Def,
        _host: &mut dyn Host,
        _topic: &str,
        _payload: &[u8],
        _retain: bool,
    ) {
    }

    /// A value the upstream sends was taken (before the rate and the queue).
    fn take(
        &mut self,
        _link: &mut Self::Link,
        _host: &mut dyn Host,
        _key: &str,
        _sample: &Sample,
        _ctx: Ctx<'_>,
    ) {
    }

    /// Sends what is queued in `up` (and what the platform owes beside it).
    fn flush(
        &mut self,
        up: &mut Up,
        host: &mut dyn Host,
        now: u64,
        ctx: Ctx<'_>,
        link: &Self::Link,
    ) -> Result<(), Lost>;

    /// After a tick of this upstream, with the link's state to write.
    fn after_tick(
        &mut self,
        _up: &mut Up,
        _link: &mut Self::Link,
        _host: &mut dyn Host,
        _ctx: Ctx<'_>,
    ) {
    }

    /// The session is gone: what belonged to it is forgotten.
    fn closed(&mut self) {}

    /// The upstream was edited (`up.def` is the new one, the old session still open); `moved`:
    /// to another endpoint, TLS setting or CA.
    fn edited(
        &mut self,
        _up: &mut Up,
        _host: &mut dyn Host,
        _now: u64,
        _old: &Def,
        _moved: bool,
        _ctx: Ctx<'_>,
    ) {
    }

    /// The upstream is being removed (its session still open).
    fn removed(&mut self, _up: &mut Up, _host: &mut dyn Host, _now: u64) {}

    /// The upstreams or what they select changed (an Edit, a Remove).
    fn changed(_link: &mut Self::Link, _ups: &mut Ups<Self>, _host: &mut dyn Host) {}

    /// ▸ Test connection of an [`Transport::Http`] platform: one request on `up.http`.
    fn probe(&mut self, _up: &mut Up, _host: &mut dyn Host, _now: u64) -> Result<String, Lost> {
        Err(Lost::Fatal("no test for this platform".into()))
    }

    /// The value of one of [`Platform::LEAVES`].
    fn leaf(&self, _name: &str) -> u64 {
        0
    }

    /// The answer of a `set` the platform sent with `Host::set`.
    fn on_reply(
        _link: &mut Self::Link,
        _ups: &mut Ups<Self>,
        _host: &mut dyn Host,
        _req: ReqId,
        _result: Result<Value, AppError>,
    ) {
    }

    /// A change of a list the platform opened with `Host::list`.
    fn on_list(
        _link: &mut Self::Link,
        _ups: &mut Ups<Self>,
        _host: &mut dyn Host,
        _sub: SubId,
        _change: ListChange,
    ) {
    }
}

/// One field of a form.
pub struct Field {
    pub name: &'static str,
    pub ty: TypeCode,
    pub required: bool,
    pub display: &'static str,
    pub about: &'static str,
    pub placeholder: &'static str,
}

pub const fn f(
    name: &'static str,
    ty: TypeCode,
    required: bool,
    display: &'static str,
    about: &'static str,
    placeholder: &'static str,
) -> Field {
    Field {
        name,
        ty,
        required,
        display,
        about,
        placeholder,
    }
}

/// The fields every kind takes (`name` only on Add).
pub const COMMON: &[Field] = &[
    f("name", TypeCode::String, true, "Name", "One key segment: the upstream's node under this link.", "central-uns"),
    f("url", TypeCode::String, false, "URL", "Where it connects: <scheme>://host[:port].", ""),
    f("select", TypeCode::String, false, "Keys", "Full node keys whose values go up, one per line or comma: everything under each. Default: this site's downstream.", "wy/site/downstream/plc1, wy/site/storage"),
    f("max_hz", TypeCode::Number, false, "Max rate per point (Hz)", "At most this many values per point per second, the latest kept while over; 0 = every change (default).", "1"),
    f("queue_max", TypeCode::Number, false, "Queue", "Values held while the platform is slower than the site; the oldest go when it is full (default 10000, up to 100000).", "10000"),
    f("flush_ms", TypeCode::Number, false, "Flush (ms)", "How often queued values are sent (default 250; 50 to 60000).", "250"),
    f("ca_pem", TypeCode::String, false, "CA (PEM)", "Trust only this CA for TLS; empty: the system roots.", ""),
    f("timeout_ms", TypeCode::Number, false, "Timeout (ms)", "Of a connect or a request (default 5000; 500 to 30000).", "5000"),
    f("retry_s", TypeCode::Number, false, "Retry (s)", "The longest wait between connection attempts (default 60; 1 to 3600).", "60"),
    f("insecure_plaintext", TypeCode::Bool, false, "Insecure plaintext", "Send the secret over mqtt:// or http:// to a host that is not loopback.", ""),
    f("enabled", TypeCode::Bool, false, "Enabled", "", ""),
];

/// The session fields an MQTT platform may list in [`Platform::FIELDS`].
pub const MQTT_SESSION: &[Field] = &[
    f(
        "client_id",
        TypeCode::String,
        false,
        "Client ID",
        "Default wyrm-<site>-<name>.",
        "",
    ),
    f(
        "username",
        TypeCode::String,
        false,
        "Username",
        "The MQTT user name; the password goes in with Set password.",
        "",
    ),
    f(
        "keep_alive_s",
        TypeCode::Number,
        false,
        "Keep alive (s)",
        "Default 60; 5 to 3600.",
        "60",
    ),
];

/// `keep_alive_s` alone, for an MQTT platform that fixes its client id and user name.
pub const KEEP_ALIVE: &[Field] = &[f(
    "keep_alive_s",
    TypeCode::Number,
    false,
    "Keep alive (s)",
    "Default 60; 5 to 3600.",
    "60",
)];

/// The fields of `P`'s forms after [`COMMON`].
pub fn fields<P: Platform>() -> impl Iterator<Item = &'static Field> {
    P::FIELDS.iter().flat_map(|t| t.iter())
}

pub const DEFAULT_QUEUE: usize = 10_000;
pub const MAX_QUEUE: usize = 100_000;
pub const DEFAULT_FLUSH_MS: u64 = 250;
pub const DEFAULT_TIMEOUT_MS: u32 = 5_000;
pub const DEFAULT_RETRY_S: u64 = 60;
pub const DEFAULT_KEEP_ALIVE_S: u16 = 60;
pub const MAX_SELECT: usize = 32;

/// An upstream as stored: the common fields typed, the platform's own in `extra` (validated).
#[derive(Debug, Clone, PartialEq)]
pub struct Def {
    pub name: String,
    pub transport: Transport,
    pub url: String,
    pub enabled: bool,
    pub select: Vec<String>,
    pub max_hz: f64,
    pub queue_max: usize,
    pub flush_ms: u64,
    pub ca_pem: Option<String>,
    pub timeout_ms: u32,
    pub retry_s: u64,
    pub insecure_plaintext: bool,
    /// From `wyrmd.json5`: shown, not edited.
    pub from_config: bool,
    pub extra: Map,
}

/// A URL's parts: TLS, host, port, the path (AWS: ignored).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub tls: bool,
    pub host: String,
    pub port: u16,
}

/// Why a field of a definition is refused. The text names the field first.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FieldError {
    #[error("{0}: text")]
    Text(String),
    #[error("{0}: a number")]
    Number(String),
    #[error("{key}: {min} to {max}")]
    Range { key: String, min: f64, max: f64 },
    #[error("{key}: a whole number, {min} to {max}")]
    Whole {
        key: String,
        min: String,
        max: String,
    },
    #[error("{0}: true or false")]
    Bool(String),
}

/// Why an upstream's form, a stored upstream or one of the link's params is refused.
/// `Display` is the message a person reads; it names the field first.
#[derive(Debug, PartialEq, thiserror::Error)]
pub enum DefError {
    #[error("{0}")]
    Field(#[from] FieldError),
    #[error("{key}: not a field of a {platform} upstream")]
    UnknownField { key: String, platform: &'static str },
    #[error("name: {0}")]
    Name(wyrm_core::keyspace::KeyError),
    #[error("name: {0:?} is reserved")]
    Reserved(String),
    /// What the platform's own check of its fields says ([`Platform::parse`]).
    #[error("{0}")]
    Platform(#[from] ParseError),
    #[error("client_id: at most 128 characters, no spaces")]
    ClientId,
    #[error("username: at most 256 characters")]
    Username,
    #[error("url: required")]
    NoUrl,
    #[error("{0}")]
    Url(#[from] UrlRefused),
    #[error("url {0}: the secret would go in the clear; use TLS (mqtts://, https://), or set insecure_plaintext")]
    Cleartext(String),
    #[error("ca_pem: only with TLS")]
    CaWithoutTls,
    #[error("{0}")]
    Net(#[from] NetRefused),
    #[error("{0}")]
    Select(#[from] SelectError),
    #[error("{0}")]
    Stored(#[from] DecodeError),
}

impl From<DefError> for String {
    fn from(e: DefError) -> Self {
        e.to_string()
    }
}

/// Why a platform refuses its own fields of an upstream ([`Platform::parse`]). `Display` is
/// the message a person reads; it names the field first.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ParseError {
    #[error("{0}")]
    Field(#[from] FieldError),
    #[error("{0}")]
    Topic(#[from] TopicError),
    /// A field the platform cannot do without.
    #[error("{0}: required")]
    Required(&'static str),
    /// A field whose default is made from the site, on a host that does not tell the link
    /// its site (a WASM component whose params name none).
    #[error("{0}: required (this host does not know the site)")]
    NeedsSite(&'static str),
    /// A text the platform does not take for its field (or fields): what it takes.
    #[error("{field}: {takes}")]
    Takes {
        field: &'static str,
        takes: &'static str,
    },
}

/// Why a platform has no CONNECT for an upstream ([`Platform::login`]). The message never
/// repeats the secret.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LoginError {
    /// The platform logs in with a secret and none is kept; holds what the secret is.
    #[error("no {0}: use Set password")]
    NoSecret(&'static str),
    /// The secret that is kept is not in the encoding the platform gives it in.
    #[error("the {secret} is not {encoding}")]
    Encoding {
        secret: &'static str,
        encoding: &'static str,
    },
}

/// Why a URL is no endpoint of the transport. The message never repeats the URL.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UrlRefused {
    #[error("url: <scheme>://host[:port]")]
    NoScheme,
    #[error("url: no credentials in the URL (use Set password)")]
    Credentials,
    #[error("url: {0}")]
    Url(UrlError),
    #[error("url: the scheme must be one of {}", scheme_names(.0))]
    Scheme(&'static [Scheme]),
}

fn scheme_names(schemes: &[Scheme]) -> String {
    let names: Vec<&str> = schemes.iter().map(|s| s.name()).collect();
    names.join(", ")
}

/// Why the link's `net` does not cover an endpoint.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NetRefused {
    /// The allowlist itself does not parse (the text of `NetPolicy::parse`).
    #[error("net: {0}")]
    Policy(String),
    #[error(
        "{host}:{port} is not in the link's net allowlist: add `{host}:{port}` to the link's `net` param"
    )]
    NotAllowed { host: String, port: u16 },
}

/// Why `select` is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SelectError {
    /// A value that is no list of keys; the text says what is expected.
    #[error("select: {0}")]
    Type(&'static str),
    #[error("select: at least one key (this host does not know the site)")]
    NoSite,
    #[error("select: at most {MAX_SELECT} keys")]
    TooMany,
    #[error("select: {0}: a full key, wy/<site>/…")]
    NotFull(String),
    #[error("select: {0}: at least wy/<site>/<section>")]
    NoSection(String),
    #[error("select: {0}: a plain node key")]
    NotPlain(String),
    #[error("select: a key over 512 bytes")]
    TooLong,
}

/// Why a topic or a topic level is refused; the field's name first.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TopicError {
    #[error("{0}: no + # or $, no leading or trailing /, at most 256 characters")]
    Part(String),
    #[error("{0}: no / + or #, at most 128 characters")]
    Id(String),
}

pub fn text(m: &Map, k: &str) -> Result<Option<String>, FieldError> {
    decode::field::<FormText>(m, k)
        .map(|t| t.and_then(|t| t.0))
        .map_err(|_fault| FieldError::Text(k.to_owned()))
}

pub fn number(m: &Map, k: &str) -> Result<Option<f64>, FieldError> {
    decode::field::<FormNumber>(m, k)
        .map(|n| n.and_then(|n| n.0))
        .map_err(|_fault| FieldError::Number(k.to_owned()))
}

pub fn bounded(m: &Map, k: &str, default: f64, min: f64, max: f64) -> Result<f64, FieldError> {
    match number(m, k)? {
        None => Ok(default),
        Some(n) if n.is_finite() && (min..=max).contains(&n) => Ok(n),
        Some(_) => Err(FieldError::Range {
            key: k.to_owned(),
            min,
            max,
        }),
    }
}

/// A whole number in `min..=max` (also given as text): a count, a period or a
/// level. A fraction is refused, never truncated (`qos: 0.5` was QoS 0).
pub fn whole_in<T>(m: &Map, k: &str, default: T, min: T, max: T) -> Result<T, FieldError>
where
    T: TryFrom<i64> + PartialOrd + Copy + std::fmt::Display,
{
    match number(m, k)? {
        None => Ok(default),
        Some(n) => wyrm_core::value::whole(n)
            .ok()
            .and_then(|n| T::try_from(n).ok())
            .filter(|n| (min..=max).contains(n))
            .ok_or_else(|| FieldError::Whole {
                key: k.to_owned(),
                min: min.to_string(),
                max: max.to_string(),
            }),
    }
}

pub fn boolean(m: &Map, k: &str, default: bool) -> Result<bool, FieldError> {
    decode::field::<FormFlag>(m, k)
        .map(|b| b.and_then(|b| b.0).unwrap_or(default))
        .map_err(|_fault| FieldError::Bool(k.to_owned()))
}

/// `select` as a list: an array of keys, or text with one key per line or comma.
fn select_of(m: &Map, site: Option<&str>) -> Result<Vec<String>, SelectError> {
    let items = match decode::field::<Keys>(m, "select") {
        Ok(k) => k.map(|k| k.0).unwrap_or_default(),
        Err(Fault::Type(what)) => return Err(SelectError::Type(what)),
        Err(_) => return Err(SelectError::Type("keys")),
    };
    let mut out: Vec<String> = Vec::new();
    for k in items {
        check_key(&k)?;
        if !out.contains(&k) {
            out.push(k);
        }
    }
    if out.is_empty() {
        let site = site.ok_or(SelectError::NoSite)?;
        out.push(format!("wy/{site}/downstream"));
    }
    if out.len() > MAX_SELECT {
        return Err(SelectError::TooMany);
    }
    Ok(out)
}

/// A full node key, `wy/<site>/<section>[/…]`, no wildcards.
pub fn check_key(k: &str) -> Result<(), SelectError> {
    let rest = k
        .strip_prefix("wy/")
        .ok_or_else(|| SelectError::NotFull(k.to_owned()))?;
    let segs: Vec<&str> = rest.split('/').collect();
    if segs.len() < 2 {
        return Err(SelectError::NoSection(k.to_owned()));
    }
    if segs
        .iter()
        .any(|s| s.is_empty() || s.contains(['*', '$', '~']) || *s == "." || *s == "..")
    {
        return Err(SelectError::NotPlain(k.to_owned()));
    }
    if k.len() > 512 {
        return Err(SelectError::TooLong);
    }
    Ok(())
}

/// `scheme://host[:port][/…]` → the endpoint; `schemes`: what the kind takes, with the TLS
/// flag and the default port. Read by [`wyrm_core::weburl`] (the scheme in any case); what
/// follows the authority is not used. The message never repeats the URL.
pub fn parse_url(url: &str, schemes: &'static [Scheme]) -> Result<Endpoint, UrlRefused> {
    let u = Url::parse(url).map_err(|e| match e {
        UrlError::NoScheme => UrlRefused::NoScheme,
        UrlError::Credentials => UrlRefused::Credentials,
        e => UrlRefused::Url(e),
    })?;
    // a scheme is taken in any case; the set holds the one lower-case name
    let scheme = Scheme::from_name(&u.scheme.to_ascii_lowercase())
        .filter(|s| schemes.contains(s))
        .ok_or(UrlRefused::Scheme(schemes))?;
    Ok(Endpoint {
        tls: scheme.tls(),
        host: u.host.text(),
        port: u.port.unwrap_or(scheme.port()),
    })
}

wyrm_core::name_enum! {
    /// The URL schemes of the transports.
    pub enum Scheme as "scheme" without codec {
        Mqtt => "mqtt",
        Tcp => "tcp",
        Mqtts => "mqtts",
        Ssl => "ssl",
        Tls => "tls",
        Https => "https",
        Http => "http",
    }
}

impl Scheme {
    pub fn tls(self) -> bool {
        match self {
            Scheme::Mqtt | Scheme::Tcp | Scheme::Http => false,
            Scheme::Mqtts | Scheme::Ssl | Scheme::Tls | Scheme::Https => true,
        }
    }

    /// The port of a URL that names none.
    pub fn port(self) -> u16 {
        match self {
            Scheme::Mqtt | Scheme::Tcp => 1883,
            Scheme::Mqtts | Scheme::Ssl | Scheme::Tls => 8883,
            Scheme::Https => 8443,
            Scheme::Http => 80,
        }
    }
}

pub const MQTT_SCHEMES: &[Scheme] = &[
    Scheme::Mqtt,
    Scheme::Tcp,
    Scheme::Mqtts,
    Scheme::Ssl,
    Scheme::Tls,
];
pub const HTTPS_SCHEMES: &[Scheme] = &[Scheme::Https, Scheme::Http];

pub fn loopback(host: &str) -> bool {
    host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

impl Def {
    /// The upstream's fields from an Add or Edit form. `site`: the host's site when known
    /// (defaults); `net`: the link's allowlist as text, to refuse a host it does not cover.
    pub fn parse<P: Platform>(
        name: &str,
        m: &Map,
        site: Option<&str>,
        net: Option<&str>,
        from_config: bool,
    ) -> Result<Self, DefError> {
        let listed = |n: &str| fields::<P>().any(|f| f.name == n);
        if let Some(k) = m
            .keys()
            .find(|k| !COMMON.iter().any(|f| f.name == k.as_str()) && !listed(k))
        {
            return Err(DefError::UnknownField {
                key: k.clone(),
                platform: P::DISPLAY,
            });
        }
        wyrm_core::keyspace::validate_segment(name).map_err(DefError::Name)?;
        if name.starts_with('.') || crate::tree::reserved(name) {
            return Err(DefError::Reserved(name.to_owned()));
        }
        let mut extra = Map::new();
        let mut url = text(m, "url")?;
        P::parse(m, site, &mut extra, &mut url)?;
        if listed("client_id") {
            if let Some(c) = text(m, "client_id")? {
                if c.len() > 128 || c.contains(['\0', ' ']) {
                    return Err(DefError::ClientId);
                }
                extra.insert("client_id".into(), Value::Str(c));
            }
        }
        if listed("username") {
            if let Some(u) = text(m, "username")? {
                if u.len() > 256 {
                    return Err(DefError::Username);
                }
                extra.insert("username".into(), Value::Str(u));
            }
        }
        if listed("keep_alive_s") {
            extra.insert(
                "keep_alive_s".into(),
                Value::UInt(u64::from(whole_in(
                    m,
                    "keep_alive_s",
                    DEFAULT_KEEP_ALIVE_S,
                    5,
                    3600,
                )?)),
            );
        }
        let url = url.ok_or(DefError::NoUrl)?;
        let ep = parse_url(&url, P::TRANSPORT.schemes())?;
        let insecure_plaintext = boolean(m, "insecure_plaintext", false)?;
        if !ep.tls && !loopback(&ep.host) && !insecure_plaintext {
            return Err(DefError::Cleartext(url));
        }
        let ca_pem = text(m, "ca_pem")?;
        if ca_pem.is_some() && !ep.tls {
            return Err(DefError::CaWithoutTls);
        }
        if let Some(net) = net {
            check_net(net, &ep)?;
        }
        Ok(Def {
            name: name.to_owned(),
            transport: P::TRANSPORT,
            url,
            enabled: boolean(m, "enabled", true)?,
            select: select_of(m, site)?,
            max_hz: bounded(m, "max_hz", 0.0, 0.0, 1000.0)?,
            queue_max: whole_in(m, "queue_max", DEFAULT_QUEUE, 1, MAX_QUEUE)?,
            flush_ms: whole_in(m, "flush_ms", DEFAULT_FLUSH_MS, 50, 60_000)?,
            ca_pem,
            timeout_ms: whole_in(m, "timeout_ms", DEFAULT_TIMEOUT_MS, 500, 30_000)?,
            retry_s: whole_in(m, "retry_s", DEFAULT_RETRY_S, 1, 3600)?,
            insecure_plaintext,
            from_config,
            extra,
        })
    }

    pub fn endpoint(&self) -> Endpoint {
        parse_url(&self.url, self.transport.schemes()).unwrap_or(Endpoint {
            tls: true,
            host: String::new(),
            port: 0,
        })
    }

    pub fn str(&self, k: &str) -> &str {
        match self.extra.get(k) {
            Some(Value::Str(s)) => s,
            _ => "",
        }
    }

    pub fn uint(&self, k: &str, default: u64) -> u64 {
        match self.extra.get(k) {
            Some(Value::UInt(u)) => *u,
            _ => default,
        }
    }

    pub fn flag(&self, k: &str, default: bool) -> bool {
        match self.extra.get(k) {
            Some(Value::Bool(b)) => *b,
            _ => default,
        }
    }

    /// The MQTT client id: the field, else the platform's, else `wyrm-<site>-<name>`.
    pub fn client_id<P: Platform>(&self, site: Option<&str>) -> String {
        let c = self.str("client_id");
        if !c.is_empty() {
            return c.to_owned();
        }
        P::client_id(self)
            .unwrap_or_else(|| format!("wyrm-{}-{}", site.unwrap_or("site"), self.name))
    }

    /// What is shown of it: the fields as a map (never a secret, which is not in here).
    pub fn to_map(&self) -> Map {
        let mut m = self.fields();
        m.insert("name".into(), Value::Str(self.name.clone()));
        m.insert("from_config".into(), Value::Bool(self.from_config));
        m
    }

    /// The fields a form holds: what an Edit starts from.
    pub fn fields(&self) -> Map {
        let mut m = self.extra.clone();
        let s = |v: &str| Value::Str(v.to_owned());
        m.insert("url".into(), s(&self.url));
        m.insert("enabled".into(), Value::Bool(self.enabled));
        m.insert(
            "select".into(),
            Value::Array(self.select.iter().cloned().map(Value::Str).collect()),
        );
        m.insert("max_hz".into(), Value::Float(self.max_hz));
        m.insert(
            "queue_max".into(),
            Value::UInt(u64::try_from(self.queue_max).unwrap_or(u64::MAX)),
        );
        m.insert("flush_ms".into(), Value::UInt(self.flush_ms));
        if let Some(c) = &self.ca_pem {
            m.insert("ca_pem".into(), s(c));
        }
        m.insert("timeout_ms".into(), Value::UInt(u64::from(self.timeout_ms)));
        m.insert("retry_s".into(), Value::UInt(self.retry_s));
        m.insert(
            "insecure_plaintext".into(),
            Value::Bool(self.insecure_plaintext),
        );
        m
    }

    pub fn to_value(&self) -> Value {
        Value::Map(self.to_map())
    }

    /// A stored or configured upstream back: `name` is in the map.
    pub fn from_value<P: Platform>(v: &Value, site: Option<&str>) -> Result<Self, DefError> {
        let up = decode::stored_upstream(v)?;
        Self::parse::<P>(&up.name, &up.fields, site, None, up.from_config)
    }
}

/// A topic prefix or topic: no wildcards, no leading `/`, no `$`, no NUL.
pub fn check_topic_part(t: &str, what: &str) -> Result<(), TopicError> {
    if t.is_empty()
        || t.len() > 256
        || t.contains(['+', '#', '\0'])
        || t.starts_with(['/', '$'])
        || t.ends_with('/')
    {
        return Err(TopicError::Part(what.to_owned()));
    }
    Ok(())
}

/// One topic level (a group, node or device id, a device prefix): no `/`, `+`, `#`.
pub fn check_id(s: &str, what: &str) -> Result<(), TopicError> {
    if s.is_empty() || s.len() > 128 || s.contains(['/', '+', '#', '\0']) {
        return Err(TopicError::Id(what.to_owned()));
    }
    Ok(())
}

/// The link's `net` covers the endpoint: an IP entry for a literal, a name entry for a name
/// (checked with an ordinary address: the real one is checked by the host when it connects).
pub fn check_net(net: &str, ep: &Endpoint) -> Result<(), NetRefused> {
    let policy = NetPolicy::parse(net).map_err(|e| NetRefused::Policy(e.to_string()))?;
    let ok = match ep.host.parse::<IpAddr>() {
        Ok(ip) => policy.allows(ip, ep.port),
        Err(_) if ep.host == "localhost" => policy.allows(
            "127.0.0.1"
                .parse()
                .unwrap_or(IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)),
            ep.port,
        ),
        Err(_) => policy.allows_named(
            &ep.host,
            IpAddr::V4(std::net::Ipv4Addr::new(198, 51, 100, 1)),
            ep.port,
        ),
    };
    if ok {
        Ok(())
    } else {
        Err(NetRefused::NotAllowed {
            host: ep.host.clone(),
            port: ep.port,
        })
    }
}

/// A tree value as JSON (bytes as base64, maps and arrays as they are).
pub fn json_value(v: &Value) -> serde_json::Value {
    match v {
        Value::Null => serde_json::Value::Null,
        Value::Bool(b) => serde_json::Value::Bool(*b),
        Value::Int(i) => serde_json::Value::from(*i),
        Value::UInt(u) => serde_json::Value::from(*u),
        Value::Float(f) => serde_json::Number::from_f64(*f)
            .map(serde_json::Value::Number)
            .unwrap_or(serde_json::Value::Null),
        Value::Str(s) => serde_json::Value::String(s.clone()),
        Value::Bytes(b) => {
            serde_json::Value::String(base64::engine::general_purpose::STANDARD.encode(b))
        }
        Value::Array(a) => serde_json::Value::Array(a.iter().map(json_value).collect()),
        Value::Map(m) => {
            serde_json::Value::Object(m.iter().map(|(k, v)| (k.clone(), json_value(v))).collect())
        }
    }
}

/// `{"v", "q", "t"}` of a sample (`t` in µs, as the tree has it).
pub fn json_sample(s: &Sample) -> serde_json::Value {
    serde_json::json!({ "v": json_value(&s.v), "q": quality_name(s.q), "t": s.t })
}

pub fn quality_name(q: Quality) -> &'static str {
    q.name()
}

/// A key `wy/<site>/<section>/…` as `(site, section, rest)`.
pub fn split_key(key: &str) -> Option<(&str, &str, &str)> {
    let rest = key.strip_prefix("wy/")?;
    let (site, rest) = rest.split_once('/')?;
    let (section, rest) = rest.split_once('/').unwrap_or((rest, ""));
    Some((site, section, rest))
}

/// The device and metric of a key for Sparkplug and ThingsBoard: a link under `downstream` is a
/// device (`<link>`, another site's `<site>.<link>`); `dataflows` and `storage` are devices of
/// their own. The metric is the path below the device (`_` for the device node itself).
pub fn device_and_metric<'a>(key: &'a str, own_site: Option<&str>) -> Option<(String, &'a str)> {
    let (site, section, rest) = split_key(key)?;
    let own = own_site == Some(site);
    let (device, metric) = match section {
        "downstream" => {
            let (link, path) = rest.split_once('/').unwrap_or((rest, ""));
            if link.is_empty() {
                return None;
            }
            (link.to_owned(), path)
        }
        "dataflows" | "storage" => (section.to_owned(), rest),
        _ => return None,
    };
    let device = if own {
        device
    } else {
        format!("{site}.{device}")
    };
    Some((device, if metric.is_empty() { "_" } else { metric }))
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a failed step fails the test"
)]
mod tests {
    use super::*;
    use crate::test_platforms::Plain;

    fn m(pairs: &[(&str, Value)]) -> Map {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect()
    }

    /// The schemes as the table the old parser took: name, TLS, default port.
    fn old_table(schemes: &[Scheme]) -> Vec<(&'static str, bool, u16)> {
        schemes
            .iter()
            .map(|s| (s.name(), s.tls(), s.port()))
            .collect()
    }

    /// The parser before review S4, kept to compare.
    /// `scheme://host[:port][/…]` → the endpoint; `schemes`: what the kind takes, with the TLS
    /// flag and the default port.
    fn old_parse_url(url: &str, schemes: &[(&str, bool, u16)]) -> Result<Endpoint, String> {
        let (scheme, rest) = url
            .split_once("://")
            .ok_or_else(|| format!("url {url}: <scheme>://host[:port]"))?;
        let (_, tls, default_port) = schemes
            .iter()
            .find(|(s, _, _)| s.eq_ignore_ascii_case(scheme))
            .ok_or_else(|| {
                let names: Vec<&str> = schemes.iter().map(|(s, _, _)| *s).collect();
                format!("url {url}: the scheme must be one of {}", names.join(", "))
            })?;
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        if authority.contains('@') {
            return Err("url: no credentials in the URL (use Set password)".into());
        }
        let (host, port) = if let Some(h) = authority.strip_prefix('[') {
            let (h, p) = h.split_once(']').ok_or("url: bad IPv6 host")?;
            (h.to_owned(), p.strip_prefix(':'))
        } else {
            match authority.rsplit_once(':') {
                Some((h, p)) => (h.to_owned(), Some(p)),
                None => (authority.to_owned(), None),
            }
        };
        let port = match port {
            None | Some("") => *default_port,
            Some(p) => p
                .parse::<u16>()
                .ok()
                .filter(|p| *p > 0)
                .ok_or("url: bad port")?,
        };
        if host.is_empty()
            || host.len() > 253
            || host.contains(|c: char| c.is_whitespace() || c == '/' || c == '\\')
        {
            return Err("url: bad host".into());
        }
        Ok(Endpoint {
            tls: *tls,
            host: host.to_ascii_lowercase(),
            port,
        })
    }

    /// Review S4: every upstream URL the old parser took gives the same endpoint; what it
    /// refused stays refused; no message repeats the URL.
    #[test]
    fn urls_parse_as_before() {
        for (s, kinds) in [
            ("mqtts://Broker.Example", MQTT_SCHEMES),
            ("mqtt://10.0.0.5:1884", MQTT_SCHEMES),
            ("SSL://b.example", MQTT_SCHEMES),
            ("tcp://[::1]:1883/x", MQTT_SCHEMES),
            ("https://iot.example/api?x=1", HTTPS_SCHEMES),
            ("http://127.0.0.1:8080", HTTPS_SCHEMES),
            ("https://hub_1.azure-devices.net#f", HTTPS_SCHEMES),
        ] {
            assert_eq!(
                parse_url(s, kinds).map_err(|e| e.to_string()),
                old_parse_url(s, &old_table(kinds)),
                "{s}"
            );
        }
        for (s, kinds) in [
            ("ws://b", MQTT_SCHEMES),
            ("mqtt://u:p@b", MQTT_SCHEMES),
            ("mqtt://b:0", MQTT_SCHEMES),
            ("mqtt://b:99999", MQTT_SCHEMES),
            ("mqtt://[::1", MQTT_SCHEMES),
            ("b:1883", MQTT_SCHEMES),
            ("mqtt://", MQTT_SCHEMES),
            ("mqtt://a b", MQTT_SCHEMES),
        ] {
            assert!(old_parse_url(s, &old_table(kinds)).is_err(), "old took {s}");
            let e = parse_url(s, kinds).unwrap_err().to_string();
            assert!(!e.contains("u:p"), "{s}: {e}");
        }
        // refused now, taken before: an empty port, a sign, a host that is no host
        for s in ["mqtt://b:", "mqtt://b:+1", "mqtt://b%2e", "mqtt://[zz::1]"] {
            assert!(parse_url(s, MQTT_SCHEMES).is_err(), "{s}");
        }
    }

    #[test]
    fn urls_and_defaults() {
        let d = Def::parse::<Plain>(
            "uns",
            &m(&[("url", Value::from("mqtts://Broker.Example"))]),
            Some("plant"),
            None,
            false,
        )
        .unwrap();
        assert_eq!(
            d.endpoint(),
            Endpoint {
                tls: true,
                host: "broker.example".into(),
                port: 8883
            }
        );
        assert_eq!(d.select, ["wy/plant/downstream"]);
        assert_eq!(d.str("topic"), "plain");
        assert_eq!(d.client_id::<Plain>(Some("plant")), "wyrm-plant-uns");
        // plaintext off loopback is refused without the flag; loopback is fine
        let plain = m(&[("url", Value::from("mqtt://10.0.0.5"))]);
        assert!(Def::parse::<Plain>("x", &plain, Some("s"), None, false).is_err());
        let local = m(&[("url", Value::from("mqtt://127.0.0.1:1884"))]);
        assert_eq!(
            Def::parse::<Plain>("x", &local, Some("s"), None, false)
                .unwrap()
                .endpoint()
                .port,
            1884
        );
        // a round trip through the stored form keeps everything
        let v = d.to_value();
        assert_eq!(Def::from_value::<Plain>(&v, Some("plant")).unwrap(), d);
    }

    #[test]
    fn a_platform_takes_only_its_fields() {
        let two = Def::parse::<Plain>(
            "p",
            &m(&[
                ("url", Value::from("mqtt://localhost")),
                ("select", Value::from("wy/s/downstream/plc, wy/s/storage")),
            ]),
            Some("s"),
            None,
            false,
        )
        .unwrap();
        assert_eq!(two.select.len(), 2);
        let bad = m(&[
            ("url", Value::from("mqtt://localhost")),
            ("select", Value::from("wy/s/downstream/*")),
        ]);
        assert!(Def::parse::<Plain>("p", &bad, Some("s"), None, false).is_err());
        let unknown = m(&[
            ("url", Value::from("mqtt://localhost")),
            ("region", Value::from("x")),
        ]);
        assert!(Def::parse::<Plain>("u", &unknown, Some("s"), None, false).is_err());
    }

    #[test]
    fn net_is_checked_by_name_or_address() {
        let ep = |h: &str, p: u16| Endpoint {
            tls: true,
            host: h.into(),
            port: p,
        };
        assert!(check_net(
            "*.azure-devices.net:8883",
            &ep("myhub.azure-devices.net", 8883)
        )
        .is_ok());
        assert!(check_net(
            "*.azure-devices.net:8883",
            &ep("myhub.azure-devices.net", 443)
        )
        .is_err());
        assert!(check_net("10.0.0.0/8:1883", &ep("10.1.2.3", 1883)).is_ok());
        assert!(check_net("10.0.0.0/8:1883", &ep("broker.example", 1883)).is_err());
        assert!(check_net("", &ep("broker.example", 1883)).is_err());
    }

    #[test]
    fn devices_metrics_and_samples() {
        assert_eq!(
            device_and_metric("wy/s/downstream/plc/d0/temp", Some("s")),
            Some(("plc".into(), "d0/temp"))
        );
        assert_eq!(
            device_and_metric("wy/edge/downstream/plc/t", Some("s")),
            Some(("edge.plc".into(), "t"))
        );
        assert_eq!(
            device_and_metric("wy/s/storage/a/b", Some("s")),
            Some(("storage".into(), "a/b"))
        );
        assert_eq!(device_and_metric("wy/s/sys/x", Some("s")), None);
        assert_eq!(
            device_and_metric("wy/s/downstream/plc", Some("s")),
            Some(("plc".into(), "_"))
        );
        assert_eq!(wyrm_core::weburl::percent_encode("a b/c"), "a%20b%2Fc");
        assert_eq!(
            json_sample(&Sample {
                v: Value::Float(1.5),
                q: Quality::Good,
                t: 7
            })
            .to_string(),
            r#"{"q":"good","t":7,"v":1.5}"#
        );
    }
}
