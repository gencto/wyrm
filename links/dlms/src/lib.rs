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
//!   type of the last value read of the attribute.
//! * **Register book** (ADR 0059 part 2): `read_register_book` answers the
//!   object list of the association as a table ([`book`]),
//!   `create_from_book` turns rows of it into a folder of points, live.
//! * **Meters that dial in** ([`listener`]): each session is associated,
//!   identified and added as `meter_<identity>`.
//!
//! Authentication `none` and `low` (LLS). Not here: HLS and ciphering,
//! push setup (`DataNotification`), short name referencing, a DLMS server.

#![forbid(unsafe_code)]

pub mod acse;
mod actions;
pub mod axdr;
pub mod book;
pub mod convert;
pub mod hdlc;
pub mod listener;
pub mod obis;
pub mod optical;
pub mod session;
#[cfg(feature = "sim")]
pub mod sim;
pub mod wrapper;
pub mod xdlms;

use acse::Auth;
use axdr::Data;
use listener::{IdentifyBy, ListenCfg, Listener};
use obis::Obis;
use session::{Framing, Key, Login, Session, SessionError};
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::time::Duration;
use wyrm_core::meta::Writable;
use wyrm_core::{ActionMeta, NodeMeta, TypeCode, Value};
use wyrm_link_sdk::driver::params::{field, ParamSpec};
// Traits (type namespace) beside the derive macros of the same name.
use wyrm_link_sdk::driver::{
    Arrival, Driver, DriverError, FolderImport, Framework, Level, Outcome, Params, PointId, Target,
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
/// yet): compared by its bytes, never printed.
#[derive(Clone)]
pub struct Password(Secret);

impl Password {
    fn of(m: &BTreeMap<String, Value>, name: &str) -> wyrm_link_sdk::Result<Password> {
        Ok(Password(Secret::new(field::string(m, name)?.into_bytes())))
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
                its serial number (0.0.96.1.0.255) or its IP address"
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
        desc = "a read of the clock; 0: none"
    )]
    pub ping_s: f64,
}

/// A meter: one logical device behind an address.
#[derive(Debug, Clone, PartialEq)]
pub struct Dev {
    pub p: MeterFields,
    pub password: Password,
}

impl Params for Dev {
    fn schema() -> Vec<ParamSpec> {
        with_password(MeterFields::schema())
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let p = MeterFields::from_map(m)?;
        Ok(Dev {
            password: Password::of(m, "password")?,
            p,
        })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        let mut m = self.p.to_map();
        m.insert("password".into(), self.password.value());
        m
    }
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
    /// password, for a meter without one.
    fn login(&self, fallback: Option<&Auth>) -> Login {
        let auth = match self.p.auth {
            AuthKind::None => Auth::None,
            AuthKind::Low => match (self.password.bytes(), fallback) {
                ([], Some(Auth::Low(p))) => Auth::Low(p.clone()),
                (own, _) => Auth::Low(own.to_vec()),
            },
        };
        Login {
            key: self.key(),
            auth,
            max_pdu: self.p.max_pdu,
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
}

/// One attribute of one object.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub p: PointFields,
    pub obis: Obis,
    pub element: Vec<usize>,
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
        Ok(Point { p, obis, element })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.p.to_map()
    }
}

impl Point {
    fn attr(&self) -> AttrRef {
        AttrRef::new(self.p.class_id, self.obis, self.p.attribute)
    }

    /// The `scaler_unit` attribute this point's value is scaled by.
    fn scaler_attr(&self) -> Option<AttrRef> {
        if self.p.scaler != ScalerMode::Auto || !self.element.is_empty() {
            return None;
        }
        obis::scaler_attribute(self.p.class_id, self.p.attribute)
            .map(|a| AttrRef::new(self.p.class_id, self.obis, a))
    }
}

/// The points of one `(meter, poll period)` group.
pub struct Plan {
    points: Vec<(PointId, Point)>,
    /// The scaler of each point (by index) once read.
    scalers: Mutex<Option<Vec<i8>>>,
}

/// What a connection holds open.
enum Line {
    Session(Box<Session>),
    Listener(Box<Listener>),
}

/// The open connection.
pub struct Transport {
    line: Line,
    /// The last register book of each meter (by device name).
    books: HashMap<String, Vec<book::Row>>,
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
                let fallback = l.login().auth.clone();
                match l.sessions.get_mut(identity) {
                    Some(d) => Ok((&mut d.session, dev.login(Some(&fallback)))),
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
                l.sessions.remove(identity);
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

    fn sessions(&mut self) -> Vec<&mut Session> {
        match &mut self.line {
            Line::Session(s) => vec![&mut **s],
            Line::Listener(l) => l.sessions.values_mut().map(|d| &mut d.session).collect(),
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

/// Every point of `plan` with one error.
fn all(plan: &Plan, e: &DriverError) -> Vec<(PointId, Result<Value, DriverError>)> {
    plan.points
        .iter()
        .map(|(id, _)| (id.clone(), Err(e.clone())))
        .collect()
}

/// Read the scalers of `plan` once (nothing when they are known).
async fn scalers(
    s: &mut Session,
    login: &Login,
    dev: &Dev,
    plan: &Plan,
) -> Result<(), SessionError> {
    let known = plan
        .scalers
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .is_some();
    if known {
        return Ok(());
    }
    let wanted: Vec<(usize, AttrRef)> = plan
        .points
        .iter()
        .enumerate()
        .filter_map(|(i, (_, p))| p.scaler_attr().map(|a| (i, a)))
        .collect();
    let mut out = vec![0i8; plan.points.len()];
    for chunk in wanted.chunks(usize::from(dev.p.max_list.max(1))) {
        let attrs: Vec<AttrRef> = chunk.iter().map(|(_, a)| *a).collect();
        let got = s.get_many(login, &attrs).await?;
        for ((i, _), r) in chunk.iter().zip(got) {
            // a register without a scaler_unit is read as it is
            let su = r.ok().and_then(|d| convert::scaler_unit(&d));
            if let (Some(slot), Some((scaler, _unit))) = (out.get_mut(*i), su) {
                *slot = scaler;
            }
        }
    }
    *plan.scalers.lock().unwrap_or_else(|p| p.into_inner()) = Some(out);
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
    dev: &Dev,
    plan: &Plan,
) -> Result<Vec<(PointId, Result<Value, DriverError>)>, SessionError> {
    scalers(s, login, dev, plan).await?;
    let known = plan
        .scalers
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone();
    let scales: Vec<i8> = known.into_iter().flatten().collect();
    let mut out = Vec::with_capacity(plan.points.len());
    let indexed: Vec<(usize, &(PointId, Point))> = plan.points.iter().enumerate().collect();
    for chunk in indexed.chunks(usize::from(dev.p.max_list.max(1))) {
        let attrs: Vec<AttrRef> = chunk.iter().map(|(_, (_, p))| p.attr()).collect();
        let got = s.get_many(login, &attrs).await?;
        for ((i, (id, p)), r) in chunk.iter().zip(got) {
            let scaler = match scales.get(*i) {
                Some(x) => *x,
                None => 0,
            };
            s.set_scale(login.key, p.attr(), scaler);
            out.push((
                id.clone(),
                r.map_err(|e| e.driver())
                    .and_then(|d| point_value(p, &d, scaler)),
            ));
        }
    }
    Ok(out)
}

pub struct DlmsDriver;

/// Bound on a book read and a profile read.
pub(crate) const LONG_MS: u32 = 120_000;

impl Driver for DlmsDriver {
    const NAME: &'static str = "dlms";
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
                    AuthKind::None => Auth::None,
                    AuthKind::Low => Auth::Low(c.password.bytes().to_vec()),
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
        })
    }

    /// A Get of the clock: an answer of any kind (a refusal too) means the
    /// meter is there.
    async fn ping(t: &mut Transport, dev: &Dev) -> Result<(), DriverError> {
        let (s, login) = t.route(dev)?;
        let r = s.get(&login, &AttrRef::new(8, Obis::CLOCK, 2), None).await;
        let r = match r {
            Ok(_) | Err(SessionError::Access(_)) => Ok(()),
            Err(e) => Err(t.fail(dev, &e)),
        };
        t.done(dev).await;
        r
    }

    fn plan(_dev: &Dev, points: &[(PointId, Point)]) -> Plan {
        Plan {
            points: points.to_vec(),
            scalers: Mutex::new(None),
        }
    }

    async fn poll(
        t: &mut Transport,
        dev: &Dev,
        plan: &Plan,
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        let (s, login) = match t.route(dev) {
            Ok(r) => r,
            Err(e) => return all(plan, &e),
        };
        let out = match poll_session(s, &login, dev, plan).await {
            Ok(out) => out,
            Err(e) => {
                let e = t.fail(dev, &e);
                return all(plan, &e);
            }
        };
        t.done(dev).await;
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
        let template = s.last_value(login.key, &attr).cloned().ok_or_else(|| {
            DriverError::Point("not read yet: a write takes the type of the last value read".into())
        })?;
        let data = convert::from_value(v, &template, s.scale(login.key, &attr))
            .map_err(|e| DriverError::Point(e.to_string()))?;
        let r = s.set(&login, &attr, &data).await;
        let r = r.map_err(|e| t.fail(dev, &e));
        t.done(dev).await;
        r
    }

    fn point_meta(p: &Point) -> NodeMeta {
        let whole = p.element.is_empty();
        let ty = match (p.p.class_id, p.p.attribute) {
            (3 | 4, 2) | (5, 2 | 3) if whole => TypeCode::Number,
            (8, 2) if whole => TypeCode::String,
            (70, 2) if whole => TypeCode::Bool,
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

    fn take_outcomes(t: &mut Transport) -> Vec<Outcome> {
        t.sessions()
            .into_iter()
            .flat_map(Session::take_outcomes)
            .collect()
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
        action == actions::CREATE_FROM_BOOK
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
