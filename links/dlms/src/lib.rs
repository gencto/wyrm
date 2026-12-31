//! DLMS/COSEM client (IEC 62056) on the driver framework (ADR 0004, ADR
//! 0059 part 4).
//!
//! Tree: `<connection>/<meter>/[<folder>/…]<point>`. A connection is a TCP
//! connection to a meter or a terminal server ([`TcpConn`]: the IEC
//! 62056-47 wrapper or HDLC), a serial line with HDLC (RS-485, or an
//! optical probe opened in IEC 62056-21 mode E, [`SerialConn`]), or a
//! listener that meters dial in to ([`ListenerConn`]). A meter ([`Dev`]) is
//! one logical device behind an address, with one association (opened when
//! first needed, kept while `keep_open`). A point ([`Point`]) is one
//! attribute of one COSEM object, by its OBIS code; its id is the OBIS code
//! (`1.0.1.8.0.255`).
//!
//! The framework owns the tree, the generated actions, edits, states,
//! read-back writes and the quality ladder; this crate does the protocol
//! with its own codec: [`wrapper`], [`hdlc`], [`optical`], [`acse`],
//! [`xdlms`], [`axdr`], on the streams and associations of [`session`].
//!
//! * **Polls** group a meter's points into `Get-Request-With-List` of
//!   `max_list` attributes, and fall back to `Get-Request-Normal` when the
//!   meter does not take lists. With `scaler = auto` the `scaler_unit` of
//!   registers is read once per plan and applied (`10^scaler`).
//! * **Writes** (`writable` points) are a `Set-Request-Normal` with the
//!   type of the last value a poll read of the attribute (the type only,
//!   bounded: [`session::MAX_TYPES`]).
//! * **Register book** (ADR 0059 part 2): `read_register_book` answers the
//!   object list of the association as a table ([`book`]),
//!   `create_from_book` turns rows of it into a folder of points, live.
//! * **Meters that dial in** ([`listener`]): each session is associated,
//!   identified and added as `meter_<identity>`; a meter that only pushes
//!   is known by the system title of its ciphered notifications.
//! * **Pushes** ([`push`]): data notifications a meter sends unasked are
//!   kept by the stream they came on; a point whose `source` is `push`
//!   takes element `push_index` of the last notification (of its
//!   `push_setup`) at each of its polls, without a request to the meter.
//!   A ciphered notification is opened with the meter's keys.
//!
//! Authentication `none`, `low` (LLS) and `hls_gmac` (HLS mechanism 5 with
//! security suite 0: AES-GCM-128, ciphered APDUs with the global unicast
//! key, [`cipher`]). Not here: a dedicated key, suites 1 and 2, pushes over
//! UDP, short name referencing, a DLMS server.

#![forbid(unsafe_code)]

pub mod acse;
mod actions;
pub mod axdr;
pub mod book;
pub mod cipher;
pub mod convert;
pub mod counters;
pub mod hdlc;
pub mod listener;
pub mod obis;
pub mod optical;
pub mod push;
pub mod session;
#[cfg(feature = "sim")]
pub mod sim;
pub mod wrapper;
pub mod xdlms;

use acse::Auth;
use axdr::Data;
use listener::{IdentifyBy, ListenCfg, Listener};
use obis::{ClassId, Obis};
use session::{Framing, Key, Login, Session, SessionError};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use wyrm_core::meta::Writable;
use wyrm_core::{ActionMeta, NodeMeta, TypeCode, Value};
use wyrm_link_sdk::driver::params::{field, ParamSpec};
// Traits (type namespace) beside the derive macros of the same name.
use wyrm_link_sdk::driver::{
    Arrival, Driver, DriverError, FolderImport, Framework, Level, Outcomes, Params, PointId, Target,
};
use wyrm_link_sdk::{LinkError, ParamEnum, Params, Secret};
use xdlms::AttrRef;

/// The `dlms` link: the framework running [`DlmsDriver`].
pub type Dlms = Framework<DlmsDriver>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Parity {
    None,
    Odd,
    Even,
}

/// The authentication of an association.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum AuthKind {
    /// The public client: no password.
    None,
    /// Low level security: a password, sent in clear.
    Low,
    /// High level security with GMAC (mechanism 5), the association
    /// ciphered with the meter's keys.
    HlsGmac,
}

/// What the APDUs of an HLS association protect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Security {
    /// Authenticated and encrypted.
    AuthenticatedEncrypted,
    /// Authenticated only (readable on the wire).
    Authenticated,
    /// Encrypted only (no tag).
    Encrypted,
}

impl Security {
    fn protection(self) -> cipher::Protection {
        match self {
            Security::AuthenticatedEncrypted => cipher::Protection::AuthenticatedEncrypted,
            Security::Authenticated => cipher::Protection::Authenticated,
            Security::Encrypted => cipher::Protection::Encrypted,
        }
    }
}

/// Where a point's value comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Source {
    /// Read from the meter at each poll.
    Poll,
    /// Taken from the meter's data notifications (push).
    Push,
}

/// How a point's value is scaled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum ScalerMode {
    /// Read the register's `scaler_unit` and apply it.
    Auto,
    /// The value as the meter sends it.
    None,
}

/// A secret text of a hand-written `Params` (the derive takes no `Secret`
/// yet): compared by its bytes, never printed. Shared, not copied, by the
/// logins that use it.
#[derive(Clone)]
pub struct Password(Arc<Secret>);

impl Password {
    fn of(m: &BTreeMap<String, Value>, name: &str) -> wyrm_link_sdk::Result<Password> {
        Ok(Password(Arc::new(Secret::new(
            field::string(m, name)?.into_bytes(),
        ))))
    }

    /// LLS with this password.
    fn auth(&self) -> Auth {
        Auth::Low(Arc::clone(&self.0))
    }

    fn value(&self) -> Value {
        Value::Str(String::from_utf8_lossy(self.0.expose()).into_owned())
    }

    pub fn bytes(&self) -> &[u8] {
        self.0.expose()
    }
}

impl PartialEq for Password {
    fn eq(&self, other: &Self) -> bool {
        self.0.expose() == other.0.expose()
    }
}

impl std::fmt::Debug for Password {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("***")
    }
}

fn password_spec() -> ParamSpec {
    ParamSpec::new("password", TypeCode::String)
        .default("")
        .secret()
        .display("Password")
        .desc("the LLS password (auth low)")
}

/// `schema` with the password right after `auth`.
fn with_password(mut schema: Vec<ParamSpec>) -> Vec<ParamSpec> {
    let at = schema
        .iter()
        .position(|s| s.name == "auth")
        .map_or(schema.len(), |i| i + 1);
    schema.insert(at, password_spec());
    schema
}

fn key_spec(name: &'static str, display: &'static str, desc: &'static str) -> ParamSpec {
    ParamSpec::new(name, TypeCode::String)
        .default("")
        .secret()
        .display(display)
        .desc(desc)
}

/// `schema` with the password and the HLS keys right after `auth`.
fn with_secrets(schema: Vec<ParamSpec>) -> Vec<ParamSpec> {
    let mut schema = with_password(schema);
    let at = schema
        .iter()
        .position(|s| s.name == "password")
        .map_or(schema.len(), |i| i + 1);
    schema.insert(
        at,
        key_spec(
            "auth_key",
            "Authentication key (AK)",
            "the global authentication key, 32 hex digits (auth hls_gmac)",
        ),
    );
    schema.insert(
        at,
        key_spec(
            "block_key",
            "Block cipher key (EK)",
            "the global unicast encryption key, 32 hex digits (auth hls_gmac)",
        ),
    );
    schema
}

/// A key of 16 octets from its 32 hex digits (spaces allowed between).
fn key_of(name: &str, text: &Password) -> wyrm_link_sdk::Result<[u8; cipher::KEY_LEN]> {
    let digits: String = String::from_utf8_lossy(text.bytes())
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    wyrm_core::hex::decode_array::<{ cipher::KEY_LEN }>(&digits).ok_or_else(|| {
        LinkError::invalid_parameter(format!(
            "{name}: 32 hex digits (16 octets) for auth hls_gmac"
        ))
    })
}

/// A TCP connection to a meter, a data concentrator or a terminal server.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct TcpConn {
    #[param(display = "Host", placeholder = "192.168.1.50", dest)]
    pub host: String,
    #[param(default = 4059, min = 1, display = "Port", dest)]
    pub port: u16,
    #[param(
        enum,
        default = "wrapper",
        display = "Framing",
        desc = "wrapper: IEC 62056-47 (port 4059); hdlc: HDLC over TCP (a terminal server)"
    )]
    pub framing: Framing,
    #[param(default = 5000, min = 100, max = 60000, display = "Timeout (ms)")]
    pub timeout_ms: u32,
}

/// HDLC on a serial line (RS-485 multi-drop) or an optical probe.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct SerialConn {
    #[param(display = "Serial port", placeholder = "/dev/ttyUSB0", dest)]
    pub serial_port: String,
    #[param(
        default = 9600,
        min = 300,
        max = 115200,
        display = "Baud rate",
        desc = "with an optical probe: the highest rate to agree on"
    )]
    pub baud: u32,
    #[param(default = 8, min = 7, max = 8, display = "Data bits")]
    pub data_bits: u8,
    #[param(enum, default = "none", display = "Parity")]
    pub parity: Parity,
    #[param(default = 1, min = 1, max = 2, display = "Stop bits")]
    pub stop_bits: u8,
    #[param(
        default = false,
        display = "Optical probe",
        desc = "open the line in IEC 62056-21 mode E (300 baud 7E1), then HDLC at the agreed rate"
    )]
    pub optical: bool,
    #[param(default = 5000, min = 100, max = 60000, display = "Timeout (ms)")]
    pub timeout_ms: u32,
}

/// The fields of a listener but its password.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct ListenerFields {
    #[param(default = "127.0.0.1", display = "Listen host", dest)]
    pub listen_host: String,
    #[param(default = 4059, min = 1, display = "Listen port", dest)]
    pub listen_port: u16,
    #[param(enum, default = "wrapper", display = "Framing")]
    pub framing: Framing,
    #[param(
        enum,
        default = "logical_device_name",
        display = "Identify by",
        desc = "what names a meter that dialled in: its logical device name (0.0.42.0.0.255), \
                its serial number (0.0.96.1.0.255), its IP address, or the system title of its \
                first ciphered data notification (a meter that only pushes)"
    )]
    pub identify_by: IdentifyBy,
    #[param(
        default = 1,
        min = 0,
        max = 16383,
        display = "Server address",
        desc = "the logical device the identity is read from (1: management)"
    )]
    pub server_address: u16,
    #[param(default = 16, min = 1, max = 127, display = "Client address")]
    pub client_address: u16,
    #[param(enum, default = "none", display = "Authentication")]
    pub auth: AuthKind,
    #[param(
        default = "",
        display = "Allowed peers",
        placeholder = "10.0.0.0/8, 192.168.1.5",
        desc = "IP addresses or CIDR blocks, comma-separated; empty: any peer"
    )]
    pub allowed_peers: String,
    #[param(
        default = true,
        display = "Add meters",
        desc = "add a meter that dials in as a device"
    )]
    pub auto_add: bool,
    #[param(default = 1000, min = 1, max = 10000, display = "Max devices")]
    pub max_devices: u32,
    #[param(
        default = 30,
        min = 1,
        max = 600,
        display = "Identify within (s)",
        desc = "a session that is not associated and identified by then is closed"
    )]
    pub identify_s: u32,
    #[param(default = 5000, min = 100, max = 60000, display = "Timeout (ms)")]
    pub timeout_ms: u32,
}

/// A TCP listener meters dial in to (`listens`).
#[derive(Debug, Clone, PartialEq)]
pub struct ListenerConn {
    pub p: ListenerFields,
    pub password: Password,
    pub allowed: Vec<listener::Cidr>,
}

impl Params for ListenerConn {
    fn schema() -> Vec<ParamSpec> {
        with_password(ListenerFields::schema())
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let p = ListenerFields::from_map(m)?;
        if p.auth == AuthKind::HlsGmac {
            return Err(LinkError::invalid_parameter(
                "auth: a listener reads identities with none or low; give hls_gmac and its \
                 keys to each meter"
                    .to_owned(),
            ));
        }
        let allowed = listener::parse_peers(&p.allowed_peers)
            .map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
        Ok(ListenerConn {
            password: Password::of(m, "password")?,
            p,
            allowed,
        })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        let mut m = self.p.to_map();
        m.insert("password".into(), self.password.value());
        m
    }
}

/// A connection: one of three kinds, each with its own `add_*` action.
#[derive(Debug, Clone, PartialEq, Params)]
pub enum Conn {
    #[param(name = "tcp_connection", display = "TCP connection")]
    Tcp(TcpConn),
    #[param(name = "serial_connection", display = "Serial connection")]
    Serial(SerialConn),
    #[param(name = "tcp_listener", display = "TCP listener")]
    Listener(ListenerConn),
}

impl Conn {
    fn timeout(&self) -> Duration {
        let ms = match self {
            Conn::Tcp(c) => c.timeout_ms,
            Conn::Serial(c) => c.timeout_ms,
            Conn::Listener(c) => c.p.timeout_ms,
        };
        Duration::from_millis(ms.into())
    }
}

/// The fields of a meter but its password.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct MeterFields {
    #[param(
        default = 1,
        min = 0,
        max = 16383,
        display = "Server address",
        desc = "the logical device (wrapper wPort, HDLC upper address); 1: management",
        dest
    )]
    pub server_address: u16,
    #[param(
        default = 0,
        min = 0,
        max = 16383,
        display = "Physical address",
        desc = "HDLC lower address (often from the serial number); 0: none",
        dest
    )]
    pub physical_address: u16,
    #[param(
        default = 16,
        min = 1,
        max = 127,
        display = "Client address",
        desc = "16: the public client; meters give other clients other rights",
        dest
    )]
    pub client_address: u16,
    #[param(enum, default = "none", display = "Authentication")]
    pub auth: AuthKind,
    #[param(
        default = "5759524D00000001",
        display = "System title",
        desc = "the client's system title, 16 hex digits (auth hls_gmac): the IV of what it sends"
    )]
    pub system_title: String,
    #[param(
        enum,
        default = "authenticated_encrypted",
        display = "Security",
        desc = "what the ciphered APDUs protect (auth hls_gmac): the meter's security policy"
    )]
    pub security: Security,
    #[param(
        default = "0.0.43.1.0.255",
        display = "Invocation counter",
        desc = "the OBIS code of the meter's counter of this client, read through the public \
                client before each HLS association; empty: kept by the link, from the \
                clock (a meter whose counter cannot be read)"
    )]
    pub invocation_counter: String,
    #[param(
        default = "",
        display = "Identity",
        desc = "on a TCP listener: the identity the meter dials in with",
        dest
    )]
    pub identity: String,
    #[param(
        default = 1024,
        min = 64,
        max = 65535,
        display = "Max PDU",
        desc = "the longest APDU the link takes; longer answers come in blocks"
    )]
    pub max_pdu: u16,
    #[param(
        default = 10,
        min = 1,
        max = 64,
        display = "Attributes per request",
        desc = "attributes of one Get-Request-With-List"
    )]
    pub max_list: u8,
    #[param(
        default = true,
        display = "Keep open",
        desc = "keep the association between polls (else released after each)"
    )]
    pub keep_open: bool,
    #[param(
        default = 60.0,
        min = 0.0,
        max = 86400.0,
        display = "Ping rate (s)",
        desc = "a read of the clock; 0: none (a meter that only pushes)"
    )]
    pub ping_s: f64,
    #[param(
        default = 0.0,
        min = 0.0,
        max = 604800.0,
        display = "Push timeout (s)",
        desc = "points of pushes go bad when no data notification came for this long; 0: never"
    )]
    pub push_timeout_s: f64,
}

/// A meter: one logical device behind an address.
#[derive(Debug, Clone, PartialEq)]
pub struct Dev {
    pub p: MeterFields,
    pub password: Password,
    pub block_key: Password,
    pub auth_key: Password,
    /// The security of `hls_gmac`, built once from the params.
    hls: Option<Arc<acse::Hls>>,
    /// The keys of ciphered data notifications: both keys given, whatever
    /// the authentication.
    push_keys: Option<Arc<cipher::Keys>>,
}

impl Params for Dev {
    fn schema() -> Vec<ParamSpec> {
        with_secrets(MeterFields::schema())
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let p = MeterFields::from_map(m)?;
        let block_key = Password::of(m, "block_key")?;
        let auth_key = Password::of(m, "auth_key")?;
        let hls = match p.auth {
            AuthKind::HlsGmac => Some(Arc::new(hls_of(&p, &block_key, &auth_key)?)),
            AuthKind::None | AuthKind::Low => None,
        };
        let push_keys = match (&hls, block_key.bytes(), auth_key.bytes()) {
            (Some(h), _, _) => Some(Arc::new(h.keys.clone())),
            (None, [], _) | (None, _, []) => None,
            (None, _, _) => Some(Arc::new(cipher::Keys::new(
                key_of("block_key", &block_key)?,
                key_of("auth_key", &auth_key)?,
            ))),
        };
        Ok(Dev {
            password: Password::of(m, "password")?,
            block_key,
            auth_key,
            hls,
            push_keys,
            p,
        })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        let mut m = self.p.to_map();
        m.insert("password".into(), self.password.value());
        m.insert("block_key".into(), self.block_key.value());
        m.insert("auth_key".into(), self.auth_key.value());
        m
    }
}

/// The HLS security of a meter's params.
fn hls_of(p: &MeterFields, ek: &Password, ak: &Password) -> wyrm_link_sdk::Result<acse::Hls> {
    let title = wyrm_core::hex::decode_array::<8>(p.system_title.trim()).ok_or_else(|| {
        LinkError::invalid_parameter("system_title: 16 hex digits (8 octets)".to_owned())
    })?;
    let counter = match p.invocation_counter.trim() {
        "" => acse::Counter::Kept,
        text => acse::Counter::Read(
            text.parse::<Obis>()
                .map_err(|e| LinkError::invalid_parameter(format!("invocation_counter: {e}")))?,
        ),
    };
    Ok(acse::Hls {
        keys: cipher::Keys::new(key_of("block_key", ek)?, key_of("auth_key", ak)?),
        title,
        protection: p.security.protection(),
        counter,
    })
}

impl Dev {
    fn key(&self) -> Key {
        Key {
            client: self.p.client_address,
            server: self.p.server_address,
            physical: self.p.physical_address,
        }
    }

    /// How its association is opened; `fallback` is a listener's own
    /// password, for a meter without one. The password is shared, not
    /// copied.
    fn login(&self, fallback: Option<&Auth>) -> Login {
        let auth = match self.p.auth {
            AuthKind::None => Auth::None,
            AuthKind::Low => match (self.password.bytes(), fallback) {
                ([], Some(own @ Auth::Low(_))) => own.clone(),
                _ => self.password.auth(),
            },
            // from_map built it; a meter without it has none to offer
            AuthKind::HlsGmac => self
                .hls
                .as_ref()
                .map_or(Auth::None, |h| Auth::HlsGmac(Arc::clone(h))),
        };
        Login {
            key: self.key(),
            auth,
            max_pdu: self.p.max_pdu,
        }
    }

    /// What its data notifications must be: of its system title when that
    /// is how the meter is known (`by_title`), with the protection of its
    /// `security` when its associations are ciphered, else at least
    /// authenticated when it has keys or is known by its title.
    fn push_policy(&self, by_title: bool) -> push::Policy<'_> {
        let keys = self.push_keys.as_deref();
        push::Policy {
            keys,
            least: match self.p.auth {
                AuthKind::HlsGmac => Some(self.p.security.protection()),
                AuthKind::None | AuthKind::Low => {
                    (by_title || keys.is_some()).then_some(cipher::Protection::Authenticated)
                }
            },
            title: by_title
                .then(|| wyrm_core::hex::decode_array(self.p.identity.trim()))
                .flatten(),
        }
    }

    /// Whether a notification of `from` on a shared stream is its own.
    fn sends(&self, from: &push::Sender) -> bool {
        match from {
            push::Sender::Wrapper(port) => *port == self.p.server_address,
            push::Sender::Hdlc(a) => {
                *a == hdlc::server_address(self.p.server_address, self.p.physical_address)
            }
        }
    }
}

/// The fields of a point.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct PointFields {
    #[param(display = "OBIS code", placeholder = "1.0.1.8.0.255")]
    pub obis: String,
    #[param(
        default = 3,
        min = 1,
        max = 65535,
        display = "Class ID",
        desc = "1 data, 3 register, 4 extended register, 5 demand register, 8 clock, 70 disconnect control"
    )]
    pub class_id: u16,
    #[param(default = 2, min = 1, max = 127, display = "Attribute")]
    pub attribute: i8,
    #[param(
        default = "",
        display = "Element",
        placeholder = "0 or 1.2",
        desc = "a path into a structure or an array; empty: the whole value"
    )]
    pub element: String,
    #[param(enum, default = "auto", display = "Scaler")]
    pub scaler: ScalerMode,
    #[param(default = "", display = "Unit", desc = "empty: the unit the book read")]
    pub unit: String,
    #[param(default = 60.0, min = 0.1, max = 86400.0, display = "Poll rate (s)")]
    pub poll_s: f64,
    #[param(default = false, display = "Writable")]
    pub writable: bool,
    #[param(
        enum,
        default = "poll",
        display = "Source",
        desc = "poll: read at each poll; push: taken from the meter's data notifications"
    )]
    pub source: Source,
    #[param(
        default = 0,
        min = 0,
        max = 255,
        display = "Push element",
        desc = "source push: the element of the notification (its place in the push object list, from 0)"
    )]
    pub push_index: u16,
    #[param(
        default = "",
        display = "Push setup",
        placeholder = "0.0.25.9.0.255",
        desc = "source push: only notifications of this push setup; empty: the latest of any"
    )]
    pub push_setup: String,
}

/// One attribute of one object.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub p: PointFields,
    pub obis: Obis,
    pub element: Vec<usize>,
    /// The push setup of `push_setup`.
    pub setup: Option<Obis>,
}

impl Params for Point {
    fn schema() -> Vec<ParamSpec> {
        PointFields::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let p = PointFields::from_map(m)?;
        let obis =
            Obis::parse(&p.obis).map_err(|e| LinkError::invalid_parameter(format!("obis: {e}")))?;
        let element = convert::parse_path(&p.element)
            .map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
        let setup = match p.push_setup.trim() {
            "" => None,
            text => Some(
                Obis::parse(text)
                    .map_err(|e| LinkError::invalid_parameter(format!("push_setup: {e}")))?,
            ),
        };
        Ok(Point {
            p,
            obis,
            element,
            setup,
        })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.p.to_map()
    }
}

impl Point {
    fn class_id(&self) -> ClassId {
        ClassId(self.p.class_id)
    }

    fn attr(&self) -> AttrRef {
        AttrRef::new(self.class_id(), self.obis, self.p.attribute)
    }

    /// The `scaler_unit` attribute this point's value is scaled by.
    fn scaler_attr(&self) -> Option<AttrRef> {
        if self.p.scaler != ScalerMode::Auto || !self.element.is_empty() {
            return None;
        }
        obis::scaler_attribute(self.class_id(), self.p.attribute)
            .map(|a| AttrRef::new(self.class_id(), self.obis, a))
    }

    /// A write takes the type of the value a poll read: only a writable
    /// point of a whole attribute keeps it.
    fn keeps_type(&self) -> bool {
        self.p.writable && self.element.is_empty()
    }
}

/// The scaler attributes of one request: the points' indexes and their
/// `scaler_unit` attributes.
struct ScalerChunk {
    points: Vec<usize>,
    attrs: Vec<AttrRef>,
}

/// The points of one `(meter, poll period)` group, with their requests
/// made once.
pub struct Plan {
    points: Vec<(PointId, Point)>,
    /// The indexes of the points read from the meter, in point order.
    polled: Vec<usize>,
    /// The indexes of the points taken from pushes.
    pushed: Vec<usize>,
    /// The polled points' attributes in requests of `max_list`, in order.
    chunks: Vec<Vec<AttrRef>>,
    /// The `scaler_unit` attributes in requests of `max_list`.
    scaler_chunks: Vec<ScalerChunk>,
    /// The scaler of each point (by index) once read; read again only by a
    /// new plan.
    scalers: OnceLock<Box<[i8]>>,
}

/// What a connection holds open.
enum Line {
    Session(Box<Session>),
    Listener(Box<Listener>),
}

/// Whose pushes an image holds: a meter on a shared stream (its key) or
/// one that dialled in (its identity).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Pusher {
    Key(Key),
    Identity(String),
}

/// The open connection.
pub struct Transport {
    line: Line,
    /// The last register book of each meter (by device name).
    books: HashMap<String, Vec<book::Row>>,
    /// What each meter whose points take pushes pushed.
    images: HashMap<Pusher, push::Image>,
}

impl Transport {
    /// The session and the login of a meter.
    fn route(&mut self, dev: &Dev) -> Result<(&mut Session, Login), DriverError> {
        match &mut self.line {
            Line::Session(s) => Ok((&mut **s, dev.login(None))),
            Line::Listener(l) => {
                let identity = dev.p.identity.trim();
                if identity.is_empty() {
                    return Err(DriverError::Device(
                        "identity: a meter of a TCP listener needs the identity it dials in with"
                            .into(),
                    ));
                }
                match l.route(identity) {
                    Some((session, fallback)) => {
                        let login = dev.login(Some(fallback));
                        Ok((session, login))
                    }
                    None => Err(DriverError::Device(format!(
                        "meter {identity} not connected"
                    ))),
                }
            }
        }
    }

    /// What a failed request means for the node: a broken stream of a
    /// meter that dialled in ends its session (the listener goes on).
    fn fail(&mut self, dev: &Dev, e: &SessionError) -> DriverError {
        match (&mut self.line, e) {
            (Line::Listener(l), SessionError::Broken(why)) => {
                let identity = dev.p.identity.trim();
                l.end(identity);
                DriverError::Device(format!("meter {identity} not connected: {why}"))
            }
            _ => e.driver(),
        }
    }

    /// Release the meter's association after a request when it is not
    /// kept open.
    async fn done(&mut self, dev: &Dev) {
        if dev.p.keep_open {
            return;
        }
        let key = dev.key();
        if let Ok((s, _)) = self.route(dev) {
            if let Err(e) = s.release(&key).await {
                tracing::debug!("release: {e}");
            }
        }
    }

    /// The outcomes of every session; a listener closes the sessions it
    /// no longer keeps first.
    fn take_outcomes(&mut self) -> Outcomes {
        match &mut self.line {
            Line::Session(s) => s.take_outcomes(),
            Line::Listener(l) => {
                let mut out = Outcomes::default();
                for s in l.sessions_mut() {
                    out.append(s.take_outcomes());
                }
                l.prune();
                out
            }
        }
    }
}

fn transport(e: impl std::fmt::Display) -> DriverError {
    DriverError::Transport(e.to_string())
}

async fn open_tcp(c: &TcpConn) -> Result<Session, DriverError> {
    let timeout = Duration::from_millis(c.timeout_ms.into());
    let connect = tokio::net::TcpStream::connect((c.host.as_str(), c.port));
    let stream = tokio::time::timeout(timeout, connect)
        .await
        .map_err(|_elapsed| DriverError::Transport(format!("connect: no answer in {timeout:?}")))?
        .map_err(transport)?;
    if let Err(e) = stream.set_nodelay(true) {
        tracing::debug!("nodelay: {e}");
    }
    Ok(Session::new(Box::new(stream), c.framing, timeout))
}

async fn open_serial(c: &SerialConn) -> Result<Session, DriverError> {
    use tokio_serial::{DataBits, StopBits};
    let timeout = Duration::from_millis(c.timeout_ms.into());
    let parity = match c.parity {
        Parity::None => tokio_serial::Parity::None,
        Parity::Odd => tokio_serial::Parity::Odd,
        Parity::Even => tokio_serial::Parity::Even,
    };
    let builder = tokio_serial::new(&c.serial_port, c.baud)
        .data_bits(if c.data_bits == 7 {
            DataBits::Seven
        } else {
            DataBits::Eight
        })
        .stop_bits(if c.stop_bits == 2 {
            StopBits::Two
        } else {
            StopBits::One
        })
        .parity(parity);
    let mut port = tokio_serial::SerialStream::open(&builder)
        .map_err(|e| DriverError::Transport(format!("{}: {e}", c.serial_port)))?;
    if c.optical {
        let ident = optical::open(&mut port, c.baud, timeout)
            .await
            .map_err(transport)?;
        tracing::debug!(meter = %ident, "optical probe opened");
    }
    Ok(Session::new(Box::new(port), Framing::Hdlc, timeout))
}

/// The points of `plan` at `indexes`.
fn at<'a>(
    plan: &'a Plan,
    indexes: &'a [usize],
) -> impl Iterator<Item = (usize, &'a (PointId, Point))> {
    indexes
        .iter()
        .filter_map(|i| plan.points.get(*i).map(|pt| (*i, pt)))
}

/// Every polled point of `plan` with one error.
fn all_polled(plan: &Plan, e: &DriverError) -> Vec<(PointId, Result<Value, DriverError>)> {
    at(plan, &plan.polled)
        .map(|(_, (id, _))| (id.clone(), Err(e.clone())))
        .collect()
}

/// Read the scalers of `plan` once (nothing when they are known).
async fn scalers(s: &mut Session, login: &Login, plan: &Plan) -> Result<(), SessionError> {
    if plan.scalers.get().is_some() {
        return Ok(());
    }
    let mut out = vec![0i8; plan.points.len()];
    for chunk in &plan.scaler_chunks {
        let got = s.get_many(login, &chunk.attrs).await?;
        for (r, i) in got.into_iter().zip(&chunk.points) {
            // a register without a scaler_unit is read as it is
            let su = r.ok().and_then(|d| convert::scaler_unit(&d));
            if let (Some(slot), Some((scaler, _unit))) = (out.get_mut(*i), su) {
                *slot = scaler;
            }
        }
    }
    if plan.scalers.set(out.into_boxed_slice()).is_err() {
        tracing::trace!("scalers of a plan read twice");
    }
    Ok(())
}

/// The value of one point from what was read.
fn point_value(p: &Point, d: &Data, scaler: i8) -> Result<Value, DriverError> {
    if p.element.is_empty() {
        return Ok(convert::scaled(d, scaler));
    }
    convert::element(d, &p.element)
        .map(convert::to_value)
        .ok_or_else(|| DriverError::Point(format!("element {} not in the value", p.p.element)))
}

async fn poll_session(
    s: &mut Session,
    login: &Login,
    plan: &Plan,
) -> Result<Vec<(PointId, Result<Value, DriverError>)>, SessionError> {
    scalers(s, login, plan).await?;
    let scales: &[i8] = plan.scalers.get().map_or(&[], |b| b);
    let mut out = Vec::with_capacity(plan.polled.len());
    let mut points = at(plan, &plan.polled);
    for attrs in &plan.chunks {
        let got = s.get_many(login, attrs).await?;
        for ((r, attr), (i, (id, p))) in got.into_iter().zip(attrs).zip(points.by_ref()) {
            let scaler = scales.get(i).copied().unwrap_or(0);
            let value = match r {
                Ok(d) => {
                    if p.keeps_type() {
                        s.remember_type(login.key, *attr, &d, scaler);
                    }
                    point_value(p, &d, scaler)
                }
                Err(e) => Err(e.driver()),
            };
            out.push((id.clone(), value));
        }
    }
    Ok(out)
}

/// Take what `dev` pushed since the last call into its image.
async fn collect<'a>(t: &'a mut Transport, dev: &Dev) -> Result<&'a push::Image, DriverError> {
    let (pusher, pushes, by_title) = match &mut t.line {
        Line::Session(s) => {
            s.drain().await;
            let pushes = s.take_pushes(|f| dev.sends(f));
            (Pusher::Key(dev.key()), pushes, false)
        }
        Line::Listener(l) => {
            let identity = dev.p.identity.trim();
            if identity.is_empty() {
                return Err(DriverError::Device(
                    "identity: a meter of a TCP listener needs the identity it dials in with"
                        .into(),
                ));
            }
            let pushes = l.pushes_of(identity).await;
            let pusher = Pusher::Identity(identity.to_owned());
            (pusher, pushes, l.by_title())
        }
    };
    let image = t.images.entry(pusher).or_default();
    let policy = dev.push_policy(by_title);
    for p in &pushes {
        image.take(p, policy);
    }
    if let (Line::Listener(l), true) = (&mut t.line, by_title) {
        let identity = dev.p.identity.trim();
        for (session, pushes) in l.newcomers(identity).await {
            let mut proven = false;
            for p in &pushes {
                proven |= image.take(p, policy);
            }
            // without keys nothing tells the sessions apart: the later one stays
            if proven || policy.keys.is_none() {
                l.replace(identity, session);
            } else {
                tracing::debug!(%identity, peer = %session.peer, "a later session is not the meter's: closed");
            }
        }
    }
    Ok(image)
}

/// The values of the points of `plan` that take pushes.
async fn pushed_values(
    t: &mut Transport,
    dev: &Dev,
    plan: &Plan,
) -> Vec<(PointId, Result<Value, DriverError>)> {
    // the scalers are read through an association once, when one can be
    // opened (a meter that only pushes takes scaler none)
    let needs_scaler = at(plan, &plan.pushed).any(|(_, (_, p))| p.scaler_attr().is_some());
    let mut scaler_error = None;
    if needs_scaler && plan.scalers.get().is_none() {
        let r = match t.route(dev) {
            Ok((s, login)) => scalers(s, &login, plan).await.map_err(|e| e.driver()),
            Err(e) => Err(e),
        };
        if let Err(e) = r {
            scaler_error = Some(e.to_string());
        }
    }
    let image = match collect(t, dev).await {
        Ok(image) => image,
        Err(e) => {
            return at(plan, &plan.pushed)
                .map(|(_, (id, _))| (id.clone(), Err(e.clone())))
                .collect()
        }
    };
    let now = wyrm_core::clock::now_us();
    let timeout_us = u64::try_from(Duration::from_secs_f64(dev.p.push_timeout_s).as_micros())
        .unwrap_or(u64::MAX);
    let scales: &[i8] = plan.scalers.get().map_or(&[], |b| b);
    at(plan, &plan.pushed)
        .map(|(i, (id, p))| {
            let value = pushed_value(image, p, now, timeout_us).and_then(|d| {
                let scaler = match (p.scaler_attr(), scales.get(i), &scaler_error) {
                    (None, _, _) => 0,
                    (Some(_), Some(s), _) => *s,
                    (Some(_), None, why) => {
                        return Err(DriverError::Point(format!(
                            "scaler_unit not read ({}): give a meter that only pushes scaler none",
                            why.as_deref().unwrap_or("not yet")
                        )))
                    }
                };
                point_value(p, d, scaler)
            });
            (id.clone(), value)
        })
        .collect()
}

/// The element of the last notification a point takes.
fn pushed_value<'a>(
    image: &'a push::Image,
    p: &Point,
    now_us: u64,
    timeout_us: u64,
) -> Result<&'a Data, DriverError> {
    let last = image.last(p.setup).ok_or_else(|| {
        let what = p.setup.map_or_else(
            || "data notification".to_owned(),
            |s| format!("notification of {s}"),
        );
        match &image.last_error {
            Some(e) => {
                DriverError::Point(format!("no {what} taken yet; the last was refused: {e}"))
            }
            None => DriverError::Point(format!("no {what} yet")),
        }
    })?;
    let age = now_us.saturating_sub(last.at_us);
    if timeout_us > 0 && age > timeout_us {
        return Err(DriverError::Point(format!(
            "no data notification for {} s",
            age / 1_000_000
        )));
    }
    push::element(&last.notification.body, usize::from(p.p.push_index)).ok_or_else(|| {
        DriverError::Point(format!(
            "element {} not in the notification",
            p.p.push_index
        ))
    })
}

pub struct DlmsDriver;

/// Bound on a book read and a profile read.
pub(crate) const LONG_MS: u32 = 120_000;

impl Driver for DlmsDriver {
    const NAME: &'static str = "dlms";

    fn keep_in(dir: &std::path::Path) {
        counters::keep_in(dir);
    }

    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    type Conn = Conn;
    type Dev = Dev;
    type Point = Point;
    type Transport = Transport;
    type Plan = Plan;

    const FOLDERS: bool = true;
    const DIAGNOSTICS: bool = true;

    async fn open(conn: &Conn) -> Result<Transport, DriverError> {
        let line = match conn {
            Conn::Tcp(c) => Line::Session(Box::new(open_tcp(c).await?)),
            Conn::Serial(c) => Line::Session(Box::new(open_serial(c).await?)),
            Conn::Listener(c) => {
                let auth = match c.p.auth {
                    // from_map refuses hls_gmac on a listener
                    AuthKind::None | AuthKind::HlsGmac => Auth::None,
                    AuthKind::Low => c.password.auth(),
                };
                let cfg = ListenCfg {
                    host: c.p.listen_host.clone(),
                    port: c.p.listen_port,
                    framing: c.p.framing,
                    identify_by: c.p.identify_by,
                    login: Login {
                        key: Key {
                            client: c.p.client_address,
                            server: c.p.server_address,
                            physical: 0,
                        },
                        auth,
                        max_pdu: 1024,
                    },
                    allowed: c.allowed.clone(),
                    identify: Duration::from_secs(c.p.identify_s.into()),
                    timeout: conn.timeout(),
                    auto_add: c.p.auto_add,
                    max_sessions: Self::max_devices(conn),
                };
                let l = Listener::bind(cfg).await.map_err(|e| {
                    DriverError::Transport(format!(
                        "listen on {}:{}: {e}",
                        c.p.listen_host, c.p.listen_port
                    ))
                })?;
                Line::Listener(Box::new(l))
            }
        };
        Ok(Transport {
            line,
            books: HashMap::new(),
            images: HashMap::new(),
        })
    }

    /// A Get of the clock: an answer of any kind (a refusal too) means the
    /// meter is there.
    async fn ping(t: &mut Transport, dev: &Dev) -> Result<(), DriverError> {
        let (s, login) = t.route(dev)?;
        let r = s
            .get(&login, &AttrRef::new(ClassId::CLOCK, Obis::CLOCK, 2), None)
            .await;
        let r = match r {
            Ok(_) | Err(SessionError::Access(_)) => Ok(()),
            Err(e) => Err(t.fail(dev, &e)),
        };
        t.done(dev).await;
        r
    }

    fn plan(dev: &Dev, points: &[(PointId, Point)]) -> Plan {
        let per = usize::from(dev.p.max_list.max(1));
        let (pushed, polled): (Vec<usize>, Vec<usize>) = (0..points.len()).partition(|i| {
            points
                .get(*i)
                .is_some_and(|(_, p)| p.p.source == Source::Push)
        });
        let attrs: Vec<AttrRef> = polled
            .iter()
            .filter_map(|i| points.get(*i).map(|(_, p)| p.attr()))
            .collect();
        let chunks = attrs.chunks(per).map(<[AttrRef]>::to_vec).collect();
        let wanted: Vec<(usize, AttrRef)> = points
            .iter()
            .enumerate()
            .filter_map(|(i, (_, p))| p.scaler_attr().map(|a| (i, a)))
            .collect();
        let scaler_chunks = wanted
            .chunks(per)
            .map(|c| ScalerChunk {
                points: c.iter().map(|(i, _)| *i).collect(),
                attrs: c.iter().map(|(_, a)| *a).collect(),
            })
            .collect();
        Plan {
            points: points.to_vec(),
            polled,
            pushed,
            chunks,
            scaler_chunks,
            scalers: OnceLock::new(),
        }
    }

    async fn poll(
        t: &mut Transport,
        dev: &Dev,
        plan: &Plan,
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        let mut out = Vec::with_capacity(plan.points.len());
        let mut failed = false;
        if !plan.polled.is_empty() {
            match t.route(dev) {
                Ok((s, login)) => match poll_session(s, &login, plan).await {
                    Ok(got) => out = got,
                    Err(e) => {
                        let e = t.fail(dev, &e);
                        failed = true;
                        out = all_polled(plan, &e);
                    }
                },
                Err(e) => {
                    failed = true;
                    out = all_polled(plan, &e);
                }
            }
        }
        if !plan.pushed.is_empty() {
            out.extend(pushed_values(t, dev, plan).await);
        }
        if !failed {
            t.done(dev).await;
        }
        out
    }

    async fn write(
        t: &mut Transport,
        dev: &Dev,
        _id: &str,
        point: &Point,
        v: &Value,
    ) -> Result<(), DriverError> {
        if !point.p.writable {
            return Err(DriverError::Point("point is read-only".into()));
        }
        if !point.element.is_empty() {
            return Err(DriverError::Point(
                "a point of an element is read-only: write the attribute with write_object".into(),
            ));
        }
        let attr = point.attr();
        let (s, login) = t.route(dev)?;
        let (template, scaler) = s.write_type(login.key, &attr).ok_or_else(|| {
            DriverError::Point("not read yet: a write takes the type of the last value read".into())
        })?;
        let data = convert::from_value(v, template, scaler)
            .map_err(|e| DriverError::Point(e.to_string()))?;
        let r = s.set(&login, &attr, &data).await;
        let r = r.map_err(|e| t.fail(dev, &e));
        t.done(dev).await;
        r
    }

    fn point_meta(p: &Point) -> NodeMeta {
        let whole = p.element.is_empty();
        let ty = match (p.class_id(), p.p.attribute) {
            (ClassId::REGISTER | ClassId::EXTENDED_REGISTER, 2)
            | (ClassId::DEMAND_REGISTER, 2 | 3)
                if whole =>
            {
                TypeCode::Number
            }
            (ClassId::CLOCK, 2) if whole => TypeCode::String,
            (ClassId::DISCONNECT_CONTROL, 2) if whole => TypeCode::Bool,
            _ => TypeCode::Dynamic,
        };
        let mut m = NodeMeta::leaf(ty).writable(if p.p.writable {
            Writable::Write
        } else {
            Writable::Never
        });
        if !p.p.unit.is_empty() {
            m = m.unit(p.p.unit.clone());
        }
        m
    }

    fn poll_period(p: &Point) -> Duration {
        Duration::from_secs_f64(p.p.poll_s)
    }

    fn ping_period(dev: &Dev) -> Option<Duration> {
        (dev.p.ping_s > 0.0).then(|| Duration::from_secs_f64(dev.p.ping_s))
    }

    /// Opening (an optical probe's opening, HDLC's SNRM), the association
    /// and one request.
    fn io_timeout(conn: &Conn) -> Duration {
        conn.timeout() * 3 + Duration::from_secs(1)
    }

    /// The scalers and the values, in lists or one by one, and the
    /// association.
    fn poll_timeout(conn: &Conn, plan: &Plan) -> Duration {
        let requests = u32::try_from(plan.points.len()).unwrap_or(u32::MAX / 4);
        conn.timeout() * requests.saturating_mul(2).saturating_add(3) + Duration::from_secs(1)
    }

    fn take_outcomes(t: &mut Transport) -> Outcomes {
        t.take_outcomes()
    }

    fn choices(param: &str) -> Vec<String> {
        if param != "serial_port" {
            return Vec::new();
        }
        match tokio_serial::available_ports() {
            Ok(ports) => ports.into_iter().map(|p| p.port_name).collect(),
            Err(e) => {
                tracing::debug!("serial ports: {e}");
                Vec::new()
            }
        }
    }

    const RESCAN: Option<&'static str> = Some("Rescan for serial ports");

    fn listens(conn: &Conn) -> bool {
        matches!(conn, Conn::Listener(_))
    }

    async fn arrivals(t: &mut Transport) -> Result<Arrival<Dev>, DriverError> {
        match &mut t.line {
            Line::Listener(l) => l.arrival().await,
            Line::Session(_) => std::future::pending().await,
        }
    }

    fn max_devices(conn: &Conn) -> usize {
        match conn {
            Conn::Listener(c) => usize::try_from(c.p.max_devices).unwrap_or(usize::MAX),
            _ => 1000,
        }
    }

    fn status_note(t: &Transport) -> Option<String> {
        match &t.line {
            Line::Listener(l) => l.note(),
            Line::Session(_) => None,
        }
    }

    fn actions(level: Level, kind: &str) -> Vec<(&'static str, ActionMeta)> {
        actions::declared(level, kind)
    }

    fn reads_folder(action: &str) -> bool {
        action == actions::CREATE_FROM_BOOK || action == actions::CREATE_FROM_PUSH
    }

    async fn invoke(
        t: &mut Transport,
        _conn: &Conn,
        target: Target<'_, Self>,
        action: &str,
        args: &Value,
    ) -> Result<Value, LinkError> {
        actions::invoke(t, target, action, args).await
    }

    fn convert_folder(action: &str, args: &Value) -> Result<FolderImport, LinkError> {
        actions::convert_folder(action, args)
    }
}
