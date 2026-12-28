//! MikroTik RouterOS over its API on the driver framework (ADR 0004).
//!
//! Tree: `<conn>/<device>/<point>`. A connection ([`Conn`]) is one router:
//! API-SSL on 8729 (or the plain API on 8728), a user and a password. A
//! device ([`Dev`]) is one menu of the router (`/system/resource`,
//! `/interface`) with an optional filter (`name=ether1`); a point
//! ([`Point`]) is one property of the items the filter keeps
//! (`cpu-load`, `rx-byte`), the first item's or an aggregate of all
//! (count, sum, min, max, avg), with a conversion ([`Conv`]).
//!
//! The framework owns the tree, actions, edits, states, scheduling and the
//! quality ladder; this driver does the protocol ([`api`]: an API codec of
//! its own, [`value`]: RouterOS values):
//!
//! * one `print` per device and poll period, with `.proplist` of its
//!   points' properties and the filter as queries;
//! * `rate_per_s`: a counter's change per second between two polls (a
//!   counter that goes down, a reboot, starts again without a sample);
//! * writes: `set` of the one item the filter keeps (by its `.id`), or of
//!   a menu of one item (`/system/identity`); read back by the framework;
//! * device ping: `/system/identity/print`; a `!trap` means alive;
//! * connection actions at level config: `run_command` (any command with
//!   the link's credentials; streams are cancelled at `max_rows` or at the
//!   bound) and `browse` (a menu's items with every property);
//! * root import `new_router` (`add_*` names are the framework's): a connection with the usual devices and
//!   points of a router ([`template`]).
//!
//! TLS: the router's certificate is trusted by its SHA-256 fingerprint
//! (`fingerprint`), by a CA (`ca_pem`), or not checked
//! (`insecure_skip_verify`). A first connect without any of them fails and
//! names the fingerprint the router showed. API-SSL without a certificate
//! offers anonymous ciphers only, which this link refuses: give the
//! service a certificate. The plain API sends the password in clear text:
//! it is refused beyond loopback unless `insecure_plaintext` is set.

#![forbid(unsafe_code)]

pub mod api;
#[cfg(feature = "sim")]
pub mod sim;
pub mod template;
pub mod value;

use api::{Answer, Api, ApiError};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::Instant;
use tracing::debug;
use wyrm_core::meta::{ActionResult, Writable};
use wyrm_core::{ActionMeta, NodeMeta, Perm, Status, TypeCode, Value};
use wyrm_link_sdk::driver::params::ParamSpec;
// Traits (type namespace) beside the derive macros of the same name.
use wyrm_link_sdk::driver::{
    Converted, Counters, Driver, DriverError, Framework, Level, Outcome, ParamEnum, Params,
    PointId, Target,
};
use wyrm_link_sdk::LinkError;
use wyrm_link_sdk::{Args, ParamEnum, Params};

pub use value::Conv;

/// The `mikrotik` link: the framework running [`MikrotikDriver`].
pub type Mikrotik = Framework<MikrotikDriver>;

fn bad(param: &str, e: impl std::fmt::Display) -> LinkError {
    LinkError::invalid_parameter(format!("{param}: {e}"))
}

// ---------- connection ----------

/// The fields of a router connection; [`Conn`] checks the rules across
/// them.
#[derive(Clone, PartialEq, Params)]
pub struct ConnFields {
    #[param(display = "Host", placeholder = "192.168.88.1", dest)]
    pub host: String,
    #[param(
        default = 8729,
        min = 1,
        max = 65535,
        display = "Port",
        desc = "8729: API-SSL; 8728: the plain API",
        dest
    )]
    pub port: u16,
    #[param(
        default = true,
        display = "TLS",
        desc = "API-SSL; off = the plain API, whose login sends the password in clear text",
        dest
    )]
    pub tls: bool,
    #[param(
        default = "",
        display = "Certificate fingerprint (SHA-256)",
        desc = "trust the router's certificate by its SHA-256 (hex, ':' allowed); a first \
                connect without it names the one the router shows",
        dest
    )]
    pub fingerprint: String,
    #[param(
        default = "",
        editor = "textarea",
        display = "CA certificates (PEM)",
        desc = "trust the certificates these CAs signed (instead of a fingerprint)",
        dest
    )]
    pub ca_pem: String,
    #[param(
        default = "",
        display = "TLS server name",
        desc = "the name in the router's certificate, when it is not the host (CA checks only)",
        dest
    )]
    pub server_name: String,
    #[param(
        default = false,
        display = "Skip certificate check",
        desc = "accept any certificate (insecure)",
        dest
    )]
    pub insecure_skip_verify: bool,
    #[param(
        default = false,
        display = "Allow password over plain API",
        desc = "send the password in clear text to a router that is not loopback (insecure)",
        dest
    )]
    pub insecure_plaintext: bool,
    #[param(default = "", display = "User", placeholder = "wyrm")]
    pub user: String,
    #[param(default = "", secret, display = "Password")]
    pub password: String,
    /// Bound on each request.
    #[param(default = 3000, min = 200, max = 60000, display = "Timeout (ms)")]
    pub timeout_ms: u32,
}

/// One router.
#[derive(Clone, PartialEq)]
pub struct Conn(pub ConnFields);

impl std::fmt::Debug for Conn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "router {}:{} tls={} (secrets hidden)",
            self.0.host, self.0.port, self.0.tls
        )
    }
}

impl std::ops::Deref for Conn {
    type Target = ConnFields;
    fn deref(&self) -> &ConnFields {
        &self.0
    }
}

fn is_loopback(host: &str) -> bool {
    host == "localhost"
        || host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .parse::<std::net::IpAddr>()
            .is_ok_and(|a| a.is_loopback())
}

/// A SHA-256 fingerprint as 32 bytes: 64 hex digits, `:` and spaces
/// allowed.
fn parse_fingerprint(s: &str) -> Result<[u8; 32], String> {
    let hex: String = s
        .chars()
        .filter(|c| !matches!(c, ':' | ' ' | '-'))
        .collect();
    if hex.len() != 64 {
        return Err(format!("{} hex digits, not 64", hex.len()));
    }
    wyrm_core::hex::decode_array::<32>(&hex).ok_or_else(|| "not hex".to_owned())
}

/// A fingerprint as RouterOS prints it: upper-case hex pairs.
fn fingerprint_text(b: &[u8]) -> String {
    wyrm_core::hex::encode_upper(b)
}

impl ConnFields {
    fn check(&self) -> wyrm_link_sdk::Result<()> {
        if self.host.trim().is_empty() {
            return Err(bad("host", "required"));
        }
        if !self.tls {
            if !self.fingerprint.is_empty()
                || !self.ca_pem.trim().is_empty()
                || !self.server_name.is_empty()
                || self.insecure_skip_verify
            {
                return Err(bad(
                    "tls",
                    "fingerprint, ca_pem, server_name and insecure_skip_verify are for TLS only",
                ));
            }
            if !is_loopback(&self.host) && !self.insecure_plaintext {
                return Err(bad(
                    "insecure_plaintext",
                    "the plain API sends the password in clear text: use TLS (port 8729), or \
                     set insecure_plaintext",
                ));
            }
            return Ok(());
        }
        let trusts = usize::from(!self.fingerprint.is_empty())
            + usize::from(!self.ca_pem.trim().is_empty())
            + usize::from(self.insecure_skip_verify);
        if trusts > 1 {
            return Err(bad(
                "fingerprint",
                "give one of fingerprint, ca_pem and insecure_skip_verify",
            ));
        }
        if !self.fingerprint.is_empty() {
            parse_fingerprint(&self.fingerprint).map_err(|e| bad("fingerprint", e))?;
        }
        if !self.ca_pem.trim().is_empty() {
            roots(&self.ca_pem)?;
        }
        if !self.server_name.is_empty() {
            rustls_pki_types::ServerName::try_from(self.server_name.clone())
                .map_err(|e| bad("server_name", e))?;
        }
        Ok(())
    }
}

impl Params for Conn {
    fn schema() -> Vec<ParamSpec> {
        ConnFields::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let c = ConnFields::from_map(m)?;
        c.check()?;
        Ok(Conn(c))
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.0.to_map()
    }
}

// ---------- device ----------

/// The fields of a device; [`Dev`] checks the menu and the filter.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct DevFields {
    #[param(
        display = "Menu",
        placeholder = "/interface",
        desc = "the menu to print: /system/resource, /interface, /ip/dhcp-server/lease …"
    )]
    pub menu: String,
    #[param(
        default = "",
        editor = "textarea",
        display = "Filter",
        placeholder = "name=ether1",
        desc = "one query per line, without '?': name=value, name, -name, <name=value, \
                >name=value; every one must hold"
    )]
    pub filter: String,
    #[param(default = 1000, min = 1, max = 10000, display = "Max items")]
    pub max_items: u32,
    #[param(default = true, display = "Ping")]
    pub ping: bool,
    #[param(default = 10.0, min = 0.1, max = 3600.0, display = "Ping rate (s)")]
    pub ping_s: f64,
    /// Publish an unchanged value again after this long (0 = on a change only).
    #[param(
        default = 0.0,
        min = 0.0,
        max = 3600.0,
        display = "Republish unchanged values (s)"
    )]
    pub republish_s: f64,
}

/// One menu with a filter.
#[derive(Debug, Clone, PartialEq)]
pub struct Dev(pub DevFields);

impl std::ops::Deref for Dev {
    type Target = DevFields;
    fn deref(&self) -> &DevFields {
        &self.0
    }
}

/// The most lines a filter may have.
pub const MAX_FILTER_LINES: usize = 32;

/// A menu path: `/word/word…`, words of lower-case letters, digits and `-`.
fn check_menu(menu: &str) -> Result<(), String> {
    if menu.len() > 128 {
        return Err("longer than 128 characters".into());
    }
    let Some(rest) = menu.strip_prefix('/') else {
        return Err("starts with '/' (/interface)".into());
    };
    if rest.is_empty()
        || rest.split('/').any(|w| {
            w.is_empty()
                || !w
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
    {
        return Err(format!(
            "{menu:?} is not a menu path (/ip/dhcp-server/lease)"
        ));
    }
    Ok(())
}

impl DevFields {
    /// The filter's query words.
    pub fn queries(&self) -> Vec<String> {
        self.filter
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(|l| format!("?{l}"))
            .collect()
    }

    fn check(&self) -> wyrm_link_sdk::Result<()> {
        check_menu(&self.menu).map_err(|e| bad("menu", e))?;
        let lines: Vec<&str> = self
            .filter
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if lines.len() > MAX_FILTER_LINES {
            return Err(bad("filter", format!("at most {MAX_FILTER_LINES} lines")));
        }
        for l in lines {
            if l.starts_with('?') || l.len() > 256 {
                return Err(bad(
                    "filter",
                    format!("{l:?}: one query without '?', at most 256 characters"),
                ));
            }
        }
        Ok(())
    }
}

impl Params for Dev {
    fn schema() -> Vec<ParamSpec> {
        DevFields::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let d = DevFields::from_map(m)?;
        d.check()?;
        Ok(Dev(d))
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.0.to_map()
    }
}

// ---------- point ----------

/// Which items a point reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Aggregate {
    /// The first item the filter keeps.
    First,
    /// How many items the filter keeps (no property needed).
    Count,
    Sum,
    Min,
    Max,
    Avg,
}

/// The fields of a point; [`Point`] checks the rules across them.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct PointFields {
    #[param(
        default = "",
        display = "Property",
        placeholder = "cpu-load",
        desc = "a property of the device's items, as print names it (empty for count)"
    )]
    pub property: String,
    #[param(enum, default = "first", display = "Aggregate")]
    pub aggregate: Aggregate,
    #[param(enum, default = "auto", display = "Conversion")]
    pub conv: Conv,
    #[param(default = 1.0, display = "Scale")]
    pub scale: f64,
    #[param(default = 0.0, display = "Offset")]
    pub offset: f64,
    #[param(default = "", display = "Unit")]
    pub unit: String,
    #[param(default = 5.0, min = 0.1, max = 86400.0, display = "Poll rate (s)")]
    pub poll_s: f64,
    #[param(default = false, display = "Writable")]
    pub writable: bool,
}

/// One property.
#[derive(Debug, Clone, PartialEq)]
pub struct Point(pub PointFields);

impl std::ops::Deref for Point {
    type Target = PointFields;
    fn deref(&self) -> &PointFields {
        &self.0
    }
}

impl PointFields {
    fn check(&self) -> wyrm_link_sdk::Result<()> {
        let p = &self.property;
        if p.len() > 64
            || !p
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        {
            return Err(bad(
                "property",
                "letters, digits, '-', '_' and '.', at most 64",
            ));
        }
        if p.is_empty() && self.aggregate != Aggregate::Count {
            return Err(bad("property", "required (but for aggregate count)"));
        }
        if self.scale == 0.0 || !self.scale.is_finite() || !self.offset.is_finite() {
            return Err(bad("scale", "a finite number, not 0"));
        }
        let scaled = self.scale != 1.0 || self.offset != 0.0;
        if scaled && !self.conv.is_numeric() {
            return Err(bad(
                "scale",
                format!("conv {} is not a number", self.conv.name()),
            ));
        }
        let numeric = matches!(
            self.aggregate,
            Aggregate::Sum | Aggregate::Min | Aggregate::Max | Aggregate::Avg
        );
        if numeric && !self.conv.is_numeric() {
            return Err(bad(
                "aggregate",
                format!("{} needs a numeric conv", self.aggregate.name()),
            ));
        }
        if self.conv == Conv::RatePerS
            && !matches!(self.aggregate, Aggregate::First | Aggregate::Sum)
        {
            return Err(bad("conv", "rate_per_s with aggregate first or sum"));
        }
        if self.writable
            && (self.aggregate != Aggregate::First
                || self.conv == Conv::RatePerS
                || p.starts_with('.'))
        {
            return Err(bad(
                "writable",
                "a write sets the property of one item: aggregate first, not rate_per_s, \
                 not a '.' property",
            ));
        }
        Ok(())
    }
}

impl Params for Point {
    fn schema() -> Vec<ParamSpec> {
        PointFields::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let p = PointFields::from_map(m)?;
        p.check()?;
        Ok(Point(p))
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.0.to_map()
    }
}

// ---------- TLS ----------

fn roots(pem: &str) -> wyrm_link_sdk::Result<rustls::RootCertStore> {
    use rustls_pki_types::pem::PemObject;
    use rustls_pki_types::CertificateDer;
    let mut roots = rustls::RootCertStore::empty();
    for cert in CertificateDer::pem_slice_iter(pem.as_bytes()) {
        let cert = cert.map_err(|_e| bad("ca_pem", "not readable as PEM"))?;
        roots.add(cert).map_err(|e| bad("ca_pem", e))?;
    }
    if roots.is_empty() {
        return Err(bad("ca_pem", "no certificate"));
    }
    Ok(roots)
}

/// Trusts the router by a pinned fingerprint, a CA or nothing (skip), and
/// keeps the fingerprint it saw for the error of a refused connect. The
/// handshake signatures are always checked.
#[derive(Debug)]
struct Verifier {
    provider: Arc<rustls::crypto::CryptoProvider>,
    ca: Option<Arc<rustls::client::WebPkiServerVerifier>>,
    pin: Option<[u8; 32]>,
    skip: bool,
    seen: Mutex<Option<String>>,
}

impl rustls::client::danger::ServerCertVerifier for Verifier {
    fn verify_server_cert(
        &self,
        end_entity: &rustls_pki_types::CertificateDer<'_>,
        intermediates: &[rustls_pki_types::CertificateDer<'_>],
        server_name: &rustls_pki_types::ServerName<'_>,
        ocsp: &[u8],
        now: rustls_pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        let fp = wyrm_core::hex::sha256(end_entity.as_ref());
        *self
            .seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(fingerprint_text(&fp));
        if self.skip {
            return Ok(rustls::client::danger::ServerCertVerified::assertion());
        }
        if let Some(pin) = self.pin {
            return if pin == fp {
                Ok(rustls::client::danger::ServerCertVerified::assertion())
            } else {
                Err(rustls::Error::General(
                    "the certificate's fingerprint is not the one pinned".into(),
                ))
            };
        }
        match &self.ca {
            Some(ca) => ca.verify_server_cert(end_entity, intermediates, server_name, ocsp, now),
            None => Err(rustls::Error::General(
                "no fingerprint or CA to trust the certificate by".into(),
            )),
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &rustls_pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls_pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

fn verifier(c: &ConnFields) -> Result<Arc<Verifier>, DriverError> {
    // ring only: never the process default provider.
    let provider = Arc::new(wyrm_core::tls::provider());
    let ca = if c.ca_pem.trim().is_empty() {
        None
    } else {
        let roots = roots(&c.ca_pem).map_err(|e| DriverError::Transport(e.to_string()))?;
        Some(
            rustls::client::WebPkiServerVerifier::builder_with_provider(
                Arc::new(roots),
                provider.clone(),
            )
            .build()
            .map_err(|e| DriverError::Transport(format!("ca_pem: {e}")))?,
        )
    };
    let pin = if c.fingerprint.is_empty() {
        None
    } else {
        Some(parse_fingerprint(&c.fingerprint).map_err(DriverError::Transport)?)
    };
    Ok(Arc::new(Verifier {
        provider,
        ca,
        pin,
        skip: c.insecure_skip_verify,
        seen: Mutex::new(None),
    }))
}

async fn connect(c: &ConnFields) -> Result<(Box<dyn api::Stream>, Option<String>), DriverError> {
    let timeout = Duration::from_millis(c.timeout_ms.into());
    let target = (c.host.as_str(), c.port);
    let tcp = tokio::time::timeout(timeout, tokio::net::TcpStream::connect(target))
        .await
        .map_err(|elapsed| {
            DriverError::Transport(format!("connect {}:{}: {elapsed}", c.host, c.port))
        })?
        .map_err(|e| DriverError::Transport(format!("connect {}:{}: {e}", c.host, c.port)))?;
    if let Err(e) = tcp.set_nodelay(true) {
        debug!("TCP_NODELAY: {e}");
    }
    if !c.tls {
        let note = (!is_loopback(&c.host)).then(|| {
            "the plain API sends the password in clear text (insecure_plaintext)".to_owned()
        });
        return Ok((Box::new(tcp), note));
    }
    let v = verifier(c)?;
    let provider = v.provider.clone();
    let cfg = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| DriverError::Transport(format!("tls: {e}")))?
        .dangerous()
        .with_custom_certificate_verifier(v.clone())
        .with_no_client_auth();
    let name = if c.server_name.is_empty() {
        c.host.trim_start_matches('[').trim_end_matches(']')
    } else {
        c.server_name.as_str()
    };
    let name = rustls_pki_types::ServerName::try_from(name.to_owned())
        .map_err(|e| DriverError::Transport(format!("tls server name {name:?}: {e}")))?;
    let tls = tokio_rustls::TlsConnector::from(Arc::new(cfg));
    let stream = match tokio::time::timeout(timeout, tls.connect(name, tcp)).await {
        Err(_) => return Err(DriverError::Transport("tls: handshake timeout".into())),
        Ok(Ok(s)) => s,
        Ok(Err(e)) => {
            let seen = v
                .seen
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone();
            return Err(DriverError::Transport(match seen {
                Some(fp) if v.pin.is_none() && v.ca.is_none() && !v.skip => format!(
                    "tls: the router's certificate is not trusted yet; its SHA-256 fingerprint \
                     is {fp}: compare it with /certificate print detail on the router, then set \
                     fingerprint to it"
                ),
                Some(fp) => format!("tls: {e} (the router showed the fingerprint {fp})"),
                None => format!(
                    "tls: {e} (API-SSL without a certificate offers anonymous ciphers only: \
                     give the service a certificate, /ip service set api-ssl certificate=…)"
                ),
            }));
        }
    };
    let note = c
        .insecure_skip_verify
        .then(|| "the router's certificate is not checked (insecure_skip_verify)".to_owned());
    Ok((Box::new(stream), note))
}

// ---------- plan, poll, write ----------

/// One `print` of a device and poll period.
pub struct Plan {
    /// Keys the `rate_per_s` state in the transport.
    id: u64,
    menu: String,
    words: Vec<String>,
    members: Vec<(PointId, Point)>,
    max_items: usize,
}

static PLAN_IDS: AtomicU64 = AtomicU64::new(1);

/// The last sample of a `rate_per_s` point.
#[derive(Debug, Clone, Copy)]
struct Sample {
    raw: f64,
    at: Instant,
}

/// Rate samples kept; more (many edits) clears them.
const MAX_RATES: usize = 65_536;

/// An open, logged-in connection.
pub struct Transport {
    api: Api,
    rates: HashMap<(u64, PointId), Sample>,
    note: Option<String>,
}

fn api_err(e: ApiError) -> DriverError {
    match e {
        ApiError::Timeout => DriverError::Device("no answer in time".into()),
        ApiError::Broken(m) => DriverError::Transport(m),
    }
}

/// The property `p` of `row` under `conv`; a text property the router
/// leaves out (an empty `comment`) is empty.
fn read(row: &api::Row, p: &str, conv: Conv) -> Result<Value, String> {
    match row.props.get(p) {
        Some(s) => value::convert(conv, s).map_err(|e| e.to_string()),
        None if conv == Conv::Text => Ok(Value::Str(String::new())),
        None => Err(format!("the item has no property {p}")),
    }
}

/// A point's value from the answer of its plan's print (`None`: a rate's
/// first sample).
fn point_value(
    rates: &mut HashMap<(u64, PointId), Sample>,
    plan: &Plan,
    id: &PointId,
    p: &Point,
    a: &Answer,
    now: Instant,
) -> Option<Result<Value, DriverError>> {
    let pe = |m: String| Some(Err(DriverError::Point(m)));
    let whole = || {
        a.truncated.then(|| {
            format!(
                "more than {} items: narrow the filter or raise max_items",
                plan.max_items
            )
        })
    };
    let raw = match p.aggregate {
        Aggregate::First => {
            let Some(row) = a.rows.first() else {
                return pe("no item matches the filter".into());
            };
            match read(row, &p.property, p.conv) {
                Ok(v) => v,
                Err(e) => return pe(e),
            }
        }
        Aggregate::Count => {
            if let Some(e) = whole() {
                return pe(e);
            }
            Value::UInt(u64::try_from(a.rows.len()).unwrap_or(u64::MAX))
        }
        agg => {
            if let Some(e) = whole() {
                return pe(e);
            }
            let mut xs = Vec::new();
            for row in &a.rows {
                if let Some(s) = row.props.get(&p.property) {
                    match value::convert(p.conv, s)
                        .ok()
                        .and_then(|v| value::as_f64(&v))
                    {
                        Some(x) => xs.push(x),
                        None => return pe(format!("{}: not a number: {s:?}", p.property)),
                    }
                }
            }
            if xs.is_empty() && agg != Aggregate::Sum {
                return pe(format!("no item has {}", p.property));
            }
            let n = xs.len() as f64;
            Value::Float(match agg {
                Aggregate::Sum => xs.iter().sum(),
                Aggregate::Min => xs.iter().copied().fold(f64::INFINITY, f64::min),
                Aggregate::Max => xs.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                _ => xs.iter().sum::<f64>() / n,
            })
        }
    };
    if p.conv != Conv::RatePerS {
        return Some(Ok(value::linear(raw, p.scale, p.offset)));
    }
    let Some(x) = value::as_f64(&raw) else {
        return pe(format!("{}: not a counter", p.property));
    };
    let new = Sample { raw: x, at: now };
    let old = rates.insert((plan.id, id.clone()), new)?;
    let secs = now.saturating_duration_since(old.at).as_secs_f64();
    if x < old.raw || secs <= 0.0 {
        // a counter that went down (a reboot, a reset): start again
        return None;
    }
    Some(Ok(value::linear(
        Value::Float((x - old.raw) / secs),
        p.scale,
        p.offset,
    )))
}

fn action_err(e: ApiError) -> LinkError {
    match e {
        ApiError::Timeout => LinkError::timeout("no answer in time"),
        ApiError::Broken(m) => LinkError::new(Status::Disconnected, m),
    }
}

// ---------- actions ----------

/// Bound on `run_command` and `browse` (the action's `timeout_ms`); the
/// command itself is bounded a little earlier.
const RUN_ACTION_MS: u32 = 60_000;
const RUN_BUDGET_MS: u64 = 55_000;

/// `run_command`.
#[derive(Args)]
struct RunCommand {
    #[param(
        display = "Command",
        placeholder = "/interface/monitor-traffic",
        desc = "any command of the router's API, as /menu/command"
    )]
    command: String,
    #[param(
        display = "Attributes",
        editor = "textarea",
        desc = "one name=value per line (interface=ether1), or a name alone (once)"
    )]
    attributes: Option<String>,
    #[param(
        display = "Queries",
        editor = "textarea",
        desc = "one query per line, without '?'"
    )]
    queries: Option<String>,
    #[param(
        display = "Max rows",
        default = 1000,
        min = 1,
        max = 10_000,
        desc = "a stream (monitor-traffic) is cancelled there"
    )]
    max_rows: u64,
}

/// `browse`.
#[derive(Args)]
struct Browse {
    #[param(
        display = "Menu",
        placeholder = "/ip/address",
        desc = "every item of the menu, with every property"
    )]
    menu: String,
    #[param(
        display = "Filter",
        editor = "textarea",
        desc = "one query per line, without '?'"
    )]
    filter: Option<String>,
    #[param(display = "Max rows", default = 1000, min = 1, max = 10_000)]
    max_rows: u64,
}

fn lines(text: Option<&str>) -> impl Iterator<Item = &str> {
    text.unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
}

fn query(l: &str) -> String {
    format!("?{}", l.strip_prefix('?').unwrap_or(l))
}

/// The words of `run_command`.
fn command_words(a: &RunCommand) -> Result<Vec<String>, LinkError> {
    let command = a.command.trim();
    check_menu(command).map_err(|e| bad("command", e))?;
    let mut words = vec![command.to_owned()];
    for l in lines(a.attributes.as_deref()) {
        let l = l.strip_prefix('=').unwrap_or(l);
        if l.starts_with(".tag") {
            return Err(bad("attributes", ".tag is the link's own"));
        }
        words.push(if l.contains('=') {
            format!("={l}")
        } else {
            format!("={l}=")
        });
    }
    words.extend(lines(a.queries.as_deref()).map(query));
    if words.len() > 256 {
        return Err(bad("attributes", "at most 255 attributes and queries"));
    }
    Ok(words)
}

fn rows_of(max: u64) -> usize {
    usize::try_from(max).unwrap_or(usize::MAX)
}

/// The answer of an action: `{rows, truncated, cut, ret}`; a row is its
/// properties with `.id`.
fn answer_value(a: Answer) -> Result<Value, LinkError> {
    if let Some(t) = a.trap {
        return Err(LinkError::new(Status::InvalidParameter, t.message));
    }
    let row = |r: api::Row| {
        let mut m: BTreeMap<String, Value> = r
            .props
            .into_iter()
            .map(|(k, v)| (k, Value::Str(v)))
            .collect();
        if let Some(id) = r.id {
            m.insert(".id".to_owned(), Value::Str(id));
        }
        Value::Map(m)
    };
    Ok(Value::Map(BTreeMap::from([
        (
            "rows".to_owned(),
            Value::Array(a.rows.into_iter().map(row).collect()),
        ),
        ("truncated".to_owned(), Value::Bool(a.truncated)),
        ("cut".to_owned(), Value::Bool(a.cut)),
        ("ret".to_owned(), a.ret.map_or(Value::Null, Value::Str)),
    ])))
}

pub struct MikrotikDriver;

impl Driver for MikrotikDriver {
    const NAME: &'static str = "mikrotik";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    type Conn = Conn;
    type Dev = Dev;
    type Point = Point;
    type Transport = Transport;
    type Plan = Plan;

    async fn open(conn: &Conn) -> Result<Transport, DriverError> {
        if conn.user.is_empty() || conn.password.is_empty() {
            return Err(DriverError::Transport(
                "user and password: not set (Edit the connection)".into(),
            ));
        }
        let (io, note) = connect(conn).await?;
        let mut api = Api::new(io, Duration::from_millis(conn.timeout_ms.into()));
        api.login(&conn.user, &conn.password)
            .await
            .map_err(|e| match e {
                ApiError::Timeout => DriverError::Transport("login: no answer in time".into()),
                ApiError::Broken(m) => DriverError::Transport(m),
            })?;
        debug!(tls = conn.tls, "logged in");
        Ok(Transport {
            api,
            rates: HashMap::new(),
            note,
        })
    }

    /// `/system/identity/print`: any answer, a trap too, means alive.
    async fn ping(t: &mut Transport, _dev: &Dev) -> Result<(), DriverError> {
        t.api
            .command(&["/system/identity/print"], 1)
            .await
            .map(|_| ())
            .map_err(api_err)
    }

    fn plan(dev: &Dev, points: &[(PointId, Point)]) -> Plan {
        let mut props: Vec<&str> = points
            .iter()
            .map(|(_, p)| p.property.as_str())
            .filter(|p| !p.is_empty())
            .collect();
        props.sort_unstable();
        props.dedup();
        let mut words = vec![format!("{}/print", dev.menu)];
        // a count alone asks for the id only, not every property
        words.push(format!(
            "=.proplist={}",
            if props.is_empty() {
                ".id".to_owned()
            } else {
                props.join(",")
            }
        ));
        words.extend(dev.queries());
        Plan {
            id: PLAN_IDS.fetch_add(1, Ordering::Relaxed),
            menu: dev.menu.clone(),
            words,
            members: points.to_vec(),
            max_items: usize::try_from(dev.max_items).unwrap_or(usize::MAX),
        }
    }

    async fn poll(
        t: &mut Transport,
        _dev: &Dev,
        plan: &Plan,
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        let all = |e: DriverError| {
            plan.members
                .iter()
                .map(|(id, _)| (id.clone(), Err(e.clone())))
                .collect()
        };
        let a = match t.api.command(&plan.words, plan.max_items).await {
            Ok(a) => a,
            Err(e) => return all(api_err(e)),
        };
        if let Some(trap) = &a.trap {
            return all(DriverError::Point(format!(
                "{}: {}",
                plan.menu, trap.message
            )));
        }
        if t.rates.len() > MAX_RATES {
            t.rates.clear();
        }
        let now = Instant::now();
        plan.members
            .iter()
            .filter_map(|(id, p)| {
                point_value(&mut t.rates, plan, id, p, &a, now).map(|v| (id.clone(), v))
            })
            .collect()
    }

    /// `set` of the one item the filter keeps, by its `.id`; a menu of one
    /// item (no `.id`) without it.
    async fn write(
        t: &mut Transport,
        dev: &Dev,
        _id: &str,
        p: &Point,
        v: &Value,
    ) -> Result<(), DriverError> {
        if !p.writable {
            return Err(DriverError::Point("point is not writable".into()));
        }
        let text = value::to_text(v, p.conv, p.scale, p.offset)
            .map_err(|e| DriverError::Point(e.to_string()))?;
        let mut find = vec![format!("{}/print", dev.menu), "=.proplist=.id".to_owned()];
        find.extend(dev.queries());
        let a = t.api.command(&find, 2).await.map_err(api_err)?;
        if let Some(trap) = a.trap {
            return Err(DriverError::Point(trap.message));
        }
        let mut set = vec![format!("{}/set", dev.menu)];
        match (a.rows.as_slice(), a.truncated) {
            // a menu of one item may answer a print of `.id` alone with no
            // row at all: without a filter it is set as such (a menu that
            // needs an id refuses the set with its own message)
            ([], _) if dev.queries().is_empty() => {}
            ([], _) => return Err(DriverError::Point("no item matches the filter".into())),
            ([one], false) => {
                if let Some(id) = &one.id {
                    set.push(format!("=.id={id}"));
                }
            }
            _ => {
                return Err(DriverError::Point(
                    "the filter keeps more than one item: a write needs one".into(),
                ))
            }
        }
        set.push(format!("={}={text}", p.property));
        let a = t.api.command(&set, 0).await.map_err(api_err)?;
        match a.trap {
            Some(trap) => Err(DriverError::Point(format!(
                "the router refused the set: {}",
                trap.message
            ))),
            None => Ok(()),
        }
    }

    fn point_meta(p: &Point) -> NodeMeta {
        let ty = match (p.aggregate, p.conv) {
            (Aggregate::Count, _) => TypeCode::Number,
            (_, Conv::Bool) => TypeCode::Bool,
            (_, Conv::Text) => TypeCode::String,
            (_, Conv::Auto) if p.aggregate == Aggregate::First => TypeCode::Dynamic,
            _ => TypeCode::Number,
        };
        let mut m = NodeMeta::leaf(ty);
        if !p.unit.is_empty() {
            m = m.unit(p.unit.clone());
        }
        m.writable(if p.writable {
            Writable::Write
        } else {
            Writable::Never
        })
    }

    fn poll_period(p: &Point) -> Duration {
        Duration::from_secs_f64(p.poll_s)
    }

    fn ping_period(dev: &Dev) -> Option<Duration> {
        dev.ping.then(|| Duration::from_secs_f64(dev.ping_s))
    }

    /// Connect, TLS handshake and login: each within `timeout_ms`.
    fn io_timeout(conn: &Conn) -> Duration {
        Duration::from_millis(u64::from(conn.timeout_ms) * 3 + 1000)
    }

    fn poll_timeout(conn: &Conn, _plan: &Plan) -> Duration {
        Duration::from_millis(u64::from(conn.timeout_ms) + 1000)
    }

    /// A print to find the item, then the set.
    fn write_timeout(conn: &Conn, _p: &Point) -> Duration {
        Duration::from_millis(u64::from(conn.timeout_ms) * 2 + 1000)
    }

    fn republish(dev: &Dev) -> Option<Duration> {
        (dev.republish_s > 0.0).then(|| Duration::from_secs_f64(dev.republish_s))
    }

    /// Connection actions at level config: they run any command, or read
    /// any menu, with the link's credentials, beyond the configured points.
    fn actions(level: Level, _kind: &str) -> Vec<(&'static str, ActionMeta)> {
        if level != Level::Connection {
            return Vec::new();
        }
        vec![
            (
                "run_command",
                RunCommand::action()
                    .level(Perm::Config)
                    .display("Run command")
                    .group("Router")
                    .timeout_ms(RUN_ACTION_MS)
                    .result(ActionResult::Type(TypeCode::Map)),
            ),
            (
                "browse",
                Browse::action()
                    .level(Perm::Config)
                    .display("Browse menu")
                    .group("Router")
                    .timeout_ms(RUN_ACTION_MS)
                    .result(ActionResult::Type(TypeCode::Map)),
            ),
        ]
    }

    async fn invoke(
        t: &mut Transport,
        _conn: &Conn,
        target: Target<'_, Self>,
        action: &str,
        args: &Value,
    ) -> Result<Value, LinkError> {
        let budget = Duration::from_millis(RUN_BUDGET_MS);
        let args = args.clone();
        match (target, action) {
            (Target::Connection, "run_command") => {
                let a = RunCommand::decode(args)?;
                let words = command_words(&a)?;
                let answer = t
                    .api
                    .command_within(&words, rows_of(a.max_rows), budget, true)
                    .await
                    .map_err(action_err)?;
                answer_value(answer)
            }
            (Target::Connection, "browse") => {
                let a = Browse::decode(args)?;
                let menu = a.menu.trim();
                check_menu(menu).map_err(|e| bad("menu", e))?;
                let mut words = vec![format!("{menu}/print")];
                words.extend(lines(a.filter.as_deref()).map(query));
                let answer = t
                    .api
                    .command_within(&words, rows_of(a.max_rows), budget, false)
                    .await
                    .map_err(action_err)?;
                answer_value(answer)
            }
            _ => Err(LinkError::not_supported(format!("action {action}"))),
        }
    }

    /// `new_router`: a connection with the usual devices and points.
    fn root_imports() -> Vec<(&'static str, ActionMeta)> {
        vec![(template::ACTION, template::form())]
    }

    fn convert(action: &str, args: &Value) -> Result<Converted, LinkError> {
        match action {
            template::ACTION => template::convert(args),
            _ => Err(LinkError::not_supported(format!("action {action}"))),
        }
    }

    const DIAGNOSTICS: bool = true;
    const DIAG_EXTRA: Counters = Counters::of::<api::Diag>();

    fn take_outcomes(t: &mut Transport) -> Vec<Outcome> {
        t.api.take_outcomes()
    }

    fn status_note(t: &Transport) -> Option<String> {
        t.note.clone()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;

    fn map(kv: &[(&str, Value)]) -> BTreeMap<String, Value> {
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect()
    }

    fn conn(kv: &[(&str, Value)]) -> wyrm_link_sdk::Result<Conn> {
        let mut m = map(&[("host", "192.0.2.1".into()), ("user", "u".into())]);
        m.extend(map(kv));
        Conn::from_value(&Value::Map(m))
    }

    #[test]
    fn connection_rules() {
        assert!(conn(&[]).is_ok());
        let fp = "AB".repeat(32);
        assert!(conn(&[("fingerprint", fp.clone().into())]).is_ok());
        assert!(conn(&[("fingerprint", "AB:CD".into())]).is_err());
        assert!(conn(&[
            ("fingerprint", fp.into()),
            ("insecure_skip_verify", Value::Bool(true))
        ])
        .is_err());
        // the plain API beyond loopback needs the explicit opt-in
        let plain = [("tls", Value::Bool(false)), ("port", Value::UInt(8728))];
        assert!(conn(&plain).is_err());
        let mut ok = plain.to_vec();
        ok.push(("insecure_plaintext", Value::Bool(true)));
        assert!(conn(&ok).is_ok());
        let mut lo = plain.to_vec();
        lo.push(("host", "127.0.0.1".into()));
        assert!(conn(&lo).is_ok());
        let mut tls_only = ok.clone();
        tls_only.push(("insecure_skip_verify", Value::Bool(true)));
        assert!(conn(&tls_only).is_err());
    }

    #[test]
    fn menus_and_filters() {
        assert!(check_menu("/interface").is_ok());
        assert!(check_menu("/ip/dhcp-server/lease").is_ok());
        for bad in ["interface", "/", "/Interface", "/ip//x", "/ip/x/", "/x y"] {
            assert!(check_menu(bad).is_err(), "{bad}");
        }
        let d = Dev::from_value(&Value::Map(map(&[
            ("menu", "/interface".into()),
            ("filter", "name=ether1\n\n running=true ".into()),
        ])))
        .unwrap();
        assert_eq!(d.queries(), ["?name=ether1", "?running=true"]);
        assert!(Dev::from_value(&Value::Map(map(&[
            ("menu", "/interface".into()),
            ("filter", "?name=ether1".into()),
        ])))
        .is_err());
    }

    #[test]
    fn point_rules() {
        let p = |kv: &[(&str, Value)]| Point::from_value(&Value::Map(map(kv)));
        assert!(p(&[("property", "cpu-load".into())]).is_ok());
        assert!(p(&[("aggregate", "count".into())]).is_ok());
        assert!(p(&[]).is_err());
        assert!(p(&[("property", "a b".into())]).is_err());
        assert!(p(&[
            ("property", "name".into()),
            ("conv", "text".into()),
            ("scale", Value::Float(2.0))
        ])
        .is_err());
        assert!(p(&[
            ("property", "rx-byte".into()),
            ("conv", "rate_per_s".into()),
            ("aggregate", "max".into())
        ])
        .is_err());
        assert!(p(&[
            ("property", "rx-byte".into()),
            ("aggregate", "sum".into()),
            ("writable", Value::Bool(true))
        ])
        .is_err());
        assert!(p(&[
            ("property", "name".into()),
            ("conv", "text".into()),
            ("writable", Value::Bool(true))
        ])
        .is_ok());
    }

    #[test]
    fn plans_ask_for_their_properties_once() {
        let dev = Dev::from_value(&Value::Map(map(&[
            ("menu", "/interface".into()),
            ("filter", "name=ether1".into()),
        ])))
        .unwrap();
        let pt =
            |prop: &str| Point::from_value(&Value::Map(map(&[("property", prop.into())]))).unwrap();
        let plan = MikrotikDriver::plan(
            &dev,
            &[
                ("a".into(), pt("rx-byte")),
                ("b".into(), pt("running")),
                ("c".into(), pt("rx-byte")),
            ],
        );
        assert_eq!(
            plan.words,
            [
                "/interface/print",
                "=.proplist=running,rx-byte",
                "?name=ether1"
            ]
        );
    }

    #[test]
    fn run_command_words() {
        let rc = |command: &str, attributes: &str, queries: &str| RunCommand {
            command: command.into(),
            attributes: Some(attributes.into()),
            queries: Some(queries.into()),
            max_rows: 10,
        };
        assert_eq!(
            command_words(&rc(
                "/interface/monitor-traffic",
                "interface=ether1\nonce",
                "?name=x"
            ))
            .unwrap(),
            [
                "/interface/monitor-traffic",
                "=interface=ether1",
                "=once=",
                "?name=x"
            ]
        );
        assert!(command_words(&rc("interface/print", "", "")).is_err());
        assert!(command_words(&rc("/x/print", ".tag=5", "")).is_err());
    }
}
