//! DNP3 master and outstation (IEEE 1815) on the driver framework (ADR 0004, ADR 0059
//! part 3).
//!
//! Tree: `<conn>/<outstation>/[<folder>/…]<point>`. A connection is one
//! channel to outstations ([`TcpClient`], [`SerialConn`]) or a listener
//! that outstations dial in to ([`TcpListenerConn`]); a device is one
//! outstation by its link address ([`Dev`]); a point is one value of it by
//! type and index ([`Point`]). The codec is in the crate: [`link`] (FT3
//! frames, CRC-16/DNP), [`transport`], [`app`] and [`objects`].
//!
//! * **Values are events.** Each channel's task ([`channel`]) keeps one
//!   measurement image per outstation, filled by integrity polls (class 0),
//!   event polls (classes 1–3) and unsolicited responses (confirmed when
//!   asked). A poll of the framework sends the read that is due (the
//!   integrity poll first, every `integrity_s`; else the event read, every
//!   `event_s` or at once when IIN says events wait) and answers the
//!   planned points from the image.
//! * **Event times**: the events of a polled point since its last poll
//!   are kept (at most [`channel::MAX_PENDING`]) and each becomes a sample
//!   of its own, stamped with the outstation's time of the event
//!   ([`Driver::poll_readings`]; `event_time`, a time before 2000, ahead
//!   of the host's clock or not after the point's last sample is replaced by
//!   the time it was read).
//! * **Freeze**: `freeze_s` freezes the counters periodically (IMMED_FREEZE
//!   or FREEZE_CLEAR), the actions `freeze`, `freeze_and_clear` and
//!   `freeze_at_time` on demand; the frozen counters are read at once.
//! * A point whose flags lack ONLINE or carry COMM_LOST is a point error
//!   with its flags (`bad/device_error`, value kept).
//! * IIN DEVICE_RESTART: the restart bit is cleared (g80 v1 index 7) and the
//!   time set if the device asks for it; NEED_TIME: the time is set.
//! * **Writes**: a binary output takes a CROB (g12 v1), an analog output a
//!   g41 command, by select-before-operate or direct operate; a command
//!   whose status is not SUCCESS is a point error with the status's name.
//!   The output is read back at once (its static object), then the
//!   framework reads the point.
//! * **Dial-in**: a `tcp_listener` connection identifies each session by
//!   the source address of its first frame (or the peer's IP) and reports
//!   the outstation, which the framework adds as `outstation_<addr>` (ADR
//!   0059); its device fails with "not connected" while its session is
//!   gone.
//! * **Register book** (ADR 0059 part 2): `read_register_book` answers an
//!   integrity poll and the device attributes as a table;
//!   `create_from_book` makes a folder of points of the rows picked.
//!
//! * **TLS** (IEC 62351-3, [`tls`]): a `tcp_client` connects over TLS 1.2
//!   or 1.3 trusting `ca_pem`; a `tcp_listener` is the TLS server and, with
//!   `client_ca_pem`, takes only outstations those CAs signed.
//!
//! * **Outstation side**: a `tcp_server` connection serves the tree to DNP3
//!   masters ([`outstation`]; ADR 0024 server kind).
//!
//! * **Secure Authentication v5** ([`sav5`], IEEE 1815-2012 clause 7):
//!   per device on the master side (session keys under the update key,
//!   challenges answered, aggressive mode), per `tcp_server` on the
//!   outstation side (critical requests challenged). Symmetric update keys
//!   only.
//!
//! Not supported: file transfer, data sets.

#![forbid(unsafe_code)]

pub mod app;
pub mod book;
pub mod channel;
mod decode;
pub mod link;
pub mod listener;
pub mod objects;
pub mod outstation;
pub mod sav5;
mod session;
#[cfg(feature = "sim")]
pub mod sim;
/// IEC 62351-3 TLS, shared with the other 62351-3 link
/// (`wyrm_link_sdk::tls62351`).
pub use wyrm_link_sdk::tls62351 as tls;
pub mod transport;

use app::{CommandStatus, Function, Iin, IinBit};
use channel::{Answer, Chan, ChanError, Identity, Keep, Shared};
use objects::{AnalogCommand, Crob, Data, DoubleBit, OpType, PointType, Raw, TripClose};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::time::Instant;
use tracing::debug;
use wyrm_core::meta::{ActionResult, Writable};
use wyrm_core::{ActionMeta, NodeMeta, Perm, Status, TypeCode, Value};
use wyrm_link_sdk::driver::params::{field, ParamSpec};
// Traits (type namespace) beside the derive macros of the same name.
use wyrm_link_sdk::driver::{
    Arrival, Changed, Driver, DriverError, FolderImport, Framework, Later, Level, Outcome,
    ParamEnum, Params, PointId, Reading, Remote, Served, Target,
};
use wyrm_link_sdk::{Args, LinkError, ParamEnum, Params};

/// The `dnp3` link: the framework running [`Dnp3Driver`].
pub type Dnp3 = Framework<Dnp3Driver>;

/// Bound on reading a register book (an integrity poll and the device
/// attributes of a large outstation on a slow line).
const BOOK_MS: u32 = 120_000;
/// Bound on the actions of a few requests.
const ACTION_MS: u32 = 30_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Parity {
    None,
    Odd,
    Even,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum IdentifyBy {
    /// The source address of the session's first frame.
    LinkAddress,
    /// The peer's IP address.
    PeerIp,
}

/// The fields of a channel over TCP to an outstation or a terminal server
/// (several outstations by address).
#[derive(Debug, Clone, PartialEq, Params)]
pub struct ClientParams {
    #[param(display = "Host", placeholder = "192.168.1.20", dest)]
    pub host: String,
    #[param(default = 20000, min = 1, display = "Port", dest)]
    pub port: u16,
    #[param(default = 1, min = 0, max = 65519, display = "Master address")]
    pub master_address: u16,
    /// Bound on each response fragment.
    #[param(default = 3000, min = 100, max = 60000, display = "Timeout (ms)")]
    pub timeout_ms: u32,
    #[param(
        default = false,
        display = "TLS",
        desc = "DNP3 over TLS 1.2 or 1.3 (IEC 62351-3; the port is often 19999)",
        dest
    )]
    pub tls: bool,
    #[param(
        default = "",
        display = "CA certificates (PEM)",
        editor = "textarea",
        desc = "with TLS: the outstation's certificate must be signed by one of these",
        dest
    )]
    pub ca_pem: String,
    #[param(
        default = "",
        display = "Server name",
        desc = "with TLS: the name checked in the outstation's certificate; empty: the host",
        dest
    )]
    pub server_name: String,
    #[param(
        default = "",
        display = "Certificate (PEM)",
        editor = "textarea",
        desc = "with TLS: the master's certificate, which IEC 62351-3 asks for; with key_pem"
    )]
    pub cert_pem: String,
}

/// One channel over TCP: the fields, checked together, and the secret key
/// of the master's certificate.
#[derive(Debug, Clone, PartialEq)]
pub struct TcpClient {
    pub p: ClientParams,
    pub key: tls::Key,
}

/// A client's TLS and the name it checks.
type ClientTls = (
    Arc<rustls::ClientConfig>,
    rustls_pki_types::ServerName<'static>,
);

impl TcpClient {
    /// The TLS of the connection, with the name checked; `None` without
    /// TLS.
    fn tls(&self) -> wyrm_link_sdk::Result<Option<ClientTls>> {
        if !self.p.tls {
            if !self.p.cert_pem.trim().is_empty() || !self.key.is_empty() {
                return Err(LinkError::invalid_parameter(
                    "cert_pem and key_pem need tls",
                ));
            }
            return Ok(None);
        }
        let config = tls::client_config(&self.p.ca_pem, &self.p.cert_pem, &self.key)?;
        let name = match self.p.server_name.trim() {
            "" => self.p.host.trim(),
            name => name,
        };
        Ok(Some((config, tls::server_name(name)?)))
    }
}

impl Params for TcpClient {
    fn schema() -> Vec<ParamSpec> {
        tls::with_key(ClientParams::schema())
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let c = TcpClient {
            p: ClientParams::from_map(m)?,
            key: tls::Key::of(m)?,
        };
        c.tls()?;
        Ok(c)
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        let mut m = self.p.to_map();
        m.insert(tls::KEY.into(), self.key.value());
        m
    }
}

/// An RS-232/485 line, several outstations on it by address.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct SerialConn {
    #[param(display = "Serial port", placeholder = "/dev/ttyUSB0", dest)]
    pub serial_port: String,
    #[param(default = 9600, min = 300, max = 1000000, display = "Baud rate")]
    pub baud: u32,
    #[param(default = 8, min = 5, max = 8, display = "Data bits")]
    pub data_bits: u8,
    #[param(enum, default = "none", display = "Parity")]
    pub parity: Parity,
    #[param(default = 1, min = 1, max = 2, display = "Stop bits")]
    pub stop_bits: u8,
    #[param(default = 1, min = 0, max = 65519, display = "Master address")]
    pub master_address: u16,
    #[param(default = 3000, min = 100, max = 60000, display = "Timeout (ms)")]
    pub timeout_ms: u32,
}

/// The fields of a listening connection.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct ListenerParams {
    #[param(
        default = "127.0.0.1",
        display = "Listen host",
        desc = "DNP3 without Secure Authentication has no authentication: another address \
                lets any host that reaches the port in"
    )]
    pub listen_host: String,
    #[param(default = 20000, min = 1, display = "Listen port")]
    pub listen_port: u16,
    #[param(default = 1, min = 0, max = 65519, display = "Master address")]
    pub master_address: u16,
    #[param(enum, default = "link_address", display = "Identify by")]
    pub identify_by: IdentifyBy,
    #[param(
        default = 10,
        min = 1,
        max = 600,
        display = "Identify within (s)",
        desc = "a session that sends no frame in this time is closed (by link address) or \
                taken with address 1024 (by peer IP)"
    )]
    pub identify_s: u32,
    #[param(
        default = "",
        display = "Allowed peers",
        placeholder = "10.0.0.0/8, 192.168.1.7",
        desc = "IP addresses or networks; others are closed at once. Empty: any"
    )]
    pub allowed_peers: String,
    #[param(
        default = true,
        display = "Add outstations",
        desc = "an outstation that dials in appears as a device by itself"
    )]
    pub auto_add: bool,
    #[param(default = 100, min = 1, max = 10000, display = "Devices at most")]
    pub max_devices: u32,
    #[param(
        default = 3000,
        min = 100,
        max = 60000,
        display = "Timeout (ms)",
        desc = "bound on each response fragment, and on a session's TLS handshake"
    )]
    pub timeout_ms: u32,
    #[param(
        default = false,
        display = "TLS",
        desc = "outstations dial in over TLS 1.2 or 1.3 (IEC 62351-3; the port is often 19999)"
    )]
    pub tls: bool,
    #[param(
        default = "",
        display = "Certificate (PEM)",
        editor = "textarea",
        desc = "with TLS: the master's certificate (and its chain); with key_pem"
    )]
    pub cert_pem: String,
    #[param(
        default = "",
        display = "Client CA certificates (PEM)",
        editor = "textarea",
        desc = "with TLS: only outstations whose certificate one of these signed; empty: any"
    )]
    pub client_ca_pem: String,
}

/// The master listens, outstations dial in: the fields, the networks
/// `allowed_peers` parses to and the secret key of the master's
/// certificate.
#[derive(Debug, Clone, PartialEq)]
pub struct TcpListenerConn {
    pub p: ListenerParams,
    pub allowed: Vec<listener::Net>,
    pub key: tls::Key,
}

impl TcpListenerConn {
    /// The TLS outstations dial in with; `None` without TLS.
    fn tls(&self) -> wyrm_link_sdk::Result<Option<Arc<rustls::ServerConfig>>> {
        if !self.p.tls {
            if !self.p.cert_pem.trim().is_empty()
                || !self.p.client_ca_pem.trim().is_empty()
                || !self.key.is_empty()
            {
                return Err(LinkError::invalid_parameter(
                    "cert_pem, key_pem and client_ca_pem need tls",
                ));
            }
            return Ok(None);
        }
        tls::server_config(&self.p.cert_pem, &self.key, &self.p.client_ca_pem).map(Some)
    }
}

impl Params for TcpListenerConn {
    fn schema() -> Vec<ParamSpec> {
        tls::with_key(ListenerParams::schema())
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let p = ListenerParams::from_map(m)?;
        let allowed = listener::parse_allowed(&p.allowed_peers)
            .map_err(|e| LinkError::invalid_parameter(format!("allowed_peers: {e}")))?;
        let c = TcpListenerConn {
            p,
            allowed,
            key: tls::Key::of(m)?,
        };
        c.tls()?;
        Ok(c)
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        let mut m = self.p.to_map();
        m.insert(tls::KEY.into(), self.key.value());
        m
    }
}

/// The fields of the outstation side.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct ServerParams {
    #[param(
        default = "127.0.0.1",
        display = "Listen host",
        desc = "DNP3 without Secure Authentication has no authentication: another address \
                lets any host that reaches the port read and command what is served"
    )]
    pub listen_host: String,
    #[param(default = 20000, min = 1, display = "Listen port")]
    pub listen_port: u16,
    #[param(
        default = 1,
        min = 0,
        max = 65519,
        display = "Master address",
        desc = "frames from another source address are dropped"
    )]
    pub master_address: u16,
    #[param(
        default = "",
        display = "Allowed peers",
        placeholder = "10.0.0.0/8, 192.168.1.7",
        desc = "IP addresses or networks; others are closed at once. Empty: any"
    )]
    pub allowed_peers: String,
    #[param(default = 1, min = 1, max = 16, display = "Masters at most")]
    pub max_clients: u32,
    #[param(
        default = true,
        display = "Unsolicited",
        desc = "send unsolicited responses (a null one at the start, then events of the \
                classes a master enables)"
    )]
    pub unsolicited: bool,
    #[param(
        default = 1000,
        min = 10,
        max = 100000,
        display = "Event buffer",
        desc = "events kept per master and outstation; the oldest go when it is full"
    )]
    pub event_buffer: u32,
    #[param(
        default = 10,
        min = 1,
        max = 60,
        display = "Select timeout (s)",
        desc = "an OPERATE must follow its SELECT within this time"
    )]
    pub select_s: u32,
    #[param(
        default = 5000,
        min = 100,
        max = 60000,
        display = "Timeout (ms)",
        desc = "a confirm waited for (an unsolicited response is sent again after it), and a \
                master's TLS handshake"
    )]
    pub timeout_ms: u32,
    #[param(
        default = 60,
        min = 0,
        max = 3600,
        display = "Keep-alive (s)",
        desc = "a master quiet this long is asked for its link status and disconnected when it \
                does not answer within the timeout; 0: never asked"
    )]
    pub keep_alive_s: u32,
    #[param(
        default = false,
        display = "TLS",
        desc = "masters connect over TLS 1.2 or 1.3 (IEC 62351-3; the port is often 19999)"
    )]
    pub tls: bool,
    #[param(
        default = "",
        display = "Certificate (PEM)",
        editor = "textarea",
        desc = "with TLS: the outstation's certificate (and its chain); with key_pem"
    )]
    pub cert_pem: String,
    #[param(
        default = "",
        display = "Client CA certificates (PEM)",
        editor = "textarea",
        desc = "with TLS: only masters whose certificate one of these signed; empty: any"
    )]
    pub client_ca_pem: String,
    #[param(
        default = false,
        display = "Secure Authentication (SAv5)",
        desc = "IEEE 1815 SAv5 with update_key: critical requests (operate, write, freeze, \
                restart, unsolicited, time) run only after the master answers a challenge"
    )]
    pub sav5: bool,
    #[param(default = 1, min = 1, max = 65535, display = "SAv5 user number")]
    pub sav5_user: u16,
    #[param(enum, default = "hmac_sha256_16", display = "SAv5 MAC")]
    pub sav5_mac: Sav5Mac,
    #[param(
        default = 900.0,
        min = 10.0,
        max = 7200.0,
        display = "SAv5 key change (s)",
        desc = "the master's key change interval; session keys expire after twice this"
    )]
    pub sav5_key_change_s: f64,
    #[param(
        default = 1000,
        min = 1,
        max = 100000,
        display = "SAv5 key change count",
        desc = "the master's key change count; session keys expire after twice this"
    )]
    pub sav5_key_change_count: u32,
    #[param(
        default = false,
        display = "SAv5 aggressive mode",
        desc = "take critical requests that carry their MAC (g120v3 + g120v9)"
    )]
    pub sav5_aggressive: bool,
}

/// The MAC algorithm an outstation asks for (SAv5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Sav5Mac {
    #[param(name = "hmac_sha256_16")]
    Sha256Trunc16,
    #[param(name = "hmac_sha256_8")]
    Sha256Trunc8,
    #[param(name = "hmac_sha1_10")]
    Sha1Trunc10,
    #[param(name = "hmac_sha1_8")]
    Sha1Trunc8,
}

impl Sav5Mac {
    fn algo(self) -> sav5::MacAlgo {
        match self {
            Sav5Mac::Sha256Trunc16 => sav5::MacAlgo::Sha256Trunc16,
            Sav5Mac::Sha256Trunc8 => sav5::MacAlgo::Sha256Trunc8,
            Sav5Mac::Sha1Trunc10 => sav5::MacAlgo::Sha1Trunc10,
            Sav5Mac::Sha1Trunc8 => sav5::MacAlgo::Sha1Trunc8,
        }
    }
}

/// The outstation side: the fields, the networks `allowed_peers` parses
/// to and the secret key of the outstation's certificate.
#[derive(Debug, Clone, PartialEq)]
pub struct TcpServerConn {
    pub p: ServerParams,
    pub allowed: Vec<listener::Net>,
    pub key: tls::Key,
    pub update_key: sav5::UpdateKey,
}

impl TcpServerConn {
    /// The TLS masters connect with; `None` without TLS.
    fn tls(&self) -> wyrm_link_sdk::Result<Option<Arc<rustls::ServerConfig>>> {
        if !self.p.tls {
            if !self.p.cert_pem.trim().is_empty()
                || !self.p.client_ca_pem.trim().is_empty()
                || !self.key.is_empty()
            {
                return Err(LinkError::invalid_parameter(
                    "cert_pem, key_pem and client_ca_pem need tls",
                ));
            }
            return Ok(None);
        }
        tls::server_config(&self.p.cert_pem, &self.key, &self.p.client_ca_pem).map(Some)
    }

    fn cfg(&self) -> wyrm_link_sdk::Result<outstation::Cfg> {
        let tls = self.tls()?;
        Ok(outstation::Cfg {
            listen_host: self.p.listen_host.clone(),
            listen_port: self.p.listen_port,
            allowed: self.allowed.clone(),
            max_clients: usize::try_from(self.p.max_clients).unwrap_or(1),
            master: self.p.master_address,
            timeout: Duration::from_millis(self.p.timeout_ms.into()),
            keep_alive: (self.p.keep_alive_s > 0)
                .then(|| Duration::from_secs(self.p.keep_alive_s.into())),
            select: Duration::from_secs(self.p.select_s.into()),
            unsolicited: self.p.unsolicited,
            max_events: usize::try_from(self.p.event_buffer).unwrap_or(1000),
            client_auth: tls.is_some() && !self.p.client_ca_pem.trim().is_empty(),
            tls,
            sav5: self.p.sav5.then(|| {
                Arc::new(sav5::OutstationCfg {
                    user: self.p.sav5_user,
                    key: self.update_key.clone(),
                    mac: self.p.sav5_mac.algo(),
                    change_after: Duration::from_secs_f64(self.p.sav5_key_change_s),
                    change_count: self.p.sav5_key_change_count,
                    aggressive: self.p.sav5_aggressive,
                    reply_wait: Duration::from_millis(self.p.timeout_ms.into()),
                })
            }),
        })
    }
}

impl Params for TcpServerConn {
    fn schema() -> Vec<ParamSpec> {
        with_update_key(tls::with_key(ServerParams::schema()), "sav5_user")
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let p = ServerParams::from_map(m)?;
        let allowed = listener::parse_allowed(&p.allowed_peers)
            .map_err(|e| LinkError::invalid_parameter(format!("allowed_peers: {e}")))?;
        let update_key = sav5::UpdateKey::parse(&field::string(m, UPDATE_KEY)?)
            .map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
        if p.sav5 && update_key.is_empty() {
            return Err(LinkError::invalid_parameter(
                "sav5 needs update_key (32 or 64 hex digits)",
            ));
        }
        let c = TcpServerConn {
            p,
            allowed,
            key: tls::Key::of(m)?,
            update_key,
        };
        c.tls()?;
        Ok(c)
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        let mut m = self.p.to_map();
        m.insert(tls::KEY.into(), self.key.value());
        m.insert(UPDATE_KEY.into(), Value::Str(self.update_key.text()));
        m
    }
}

/// A connection: one of four kinds, each with its own `add_*` action.
#[derive(Debug, Clone, PartialEq, Params)]
pub enum Conn {
    #[param(name = "tcp_client", display = "TCP client")]
    TcpClient(TcpClient),
    #[param(name = "serial_connection", display = "Serial connection")]
    Serial(SerialConn),
    #[param(name = "tcp_listener", display = "TCP listener")]
    Listener(TcpListenerConn),
    #[param(name = "tcp_server", display = "TCP server (outstation)")]
    Server(TcpServerConn),
}

impl Conn {
    fn timeout(&self) -> Duration {
        let ms = match self {
            Conn::TcpClient(c) => c.p.timeout_ms,
            Conn::Serial(c) => c.timeout_ms,
            Conn::Listener(c) => c.p.timeout_ms,
            Conn::Server(c) => c.p.timeout_ms,
        };
        Duration::from_millis(ms.into())
    }

    fn master(&self) -> u16 {
        match self {
            Conn::TcpClient(c) => c.p.master_address,
            Conn::Serial(c) => c.master_address,
            Conn::Listener(c) => c.p.master_address,
            Conn::Server(c) => c.p.master_address,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum TimeSync {
    None,
    /// RECORD_CURRENT_TIME, then the recorded time (g50 v3).
    Lan,
    /// DELAY_MEASURE, then the time corrected by half the delay (g50 v1).
    NonLan,
}

/// The fields of an outstation.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct DevParams {
    #[param(default = 1024, min = 0, max = 65519, display = "Outstation address")]
    pub outstation_address: u16,
    #[param(
        default = "",
        display = "Peer IP",
        desc = "on a listener that identifies by peer IP: the outstation's address"
    )]
    pub peer_ip: String,
    #[param(
        default = 300.0,
        min = 0.0,
        max = 86400.0,
        display = "Integrity poll (s)",
        desc = "class 0 read this often; 0: only after a (re)connect or a restart"
    )]
    pub integrity_s: f64,
    #[param(
        default = 5.0,
        min = 0.0,
        max = 3600.0,
        display = "Event poll (s)",
        desc = "classes 1-3 read this often; 0: only when the outstation says events wait"
    )]
    pub event_s: f64,
    #[param(
        default = false,
        display = "Unsolicited",
        desc = "enable unsolicited responses of classes 1-3 (else they are disabled)"
    )]
    pub unsolicited: bool,
    #[param(enum, default = "none", display = "Time sync")]
    pub time_sync: TimeSync,
    #[param(default = true, display = "Select before operate")]
    pub select_before_operate: bool,
    #[param(
        default = true,
        display = "Event time",
        desc = "a value from an event carries the outstation's time of the event; off: the time it was read"
    )]
    pub event_time: bool,
    #[param(
        default = 0.0,
        min = 0.0,
        max = 86400.0,
        display = "Freeze (s)",
        desc = "freeze the counters this often (then read the frozen counters); 0: never"
    )]
    pub freeze_s: f64,
    #[param(
        default = false,
        display = "Freeze and clear",
        desc = "the periodic freeze clears the counters (FREEZE_CLEAR)"
    )]
    pub freeze_clear: bool,
    #[param(
        default = 30.0,
        min = 0.0,
        max = 3600.0,
        display = "Ping rate (s)",
        desc = "a link status request this often; 0: none"
    )]
    pub ping_s: f64,
    #[param(
        default = false,
        display = "Secure Authentication (SAv5)",
        desc = "IEEE 1815 SAv5 with update_key: session keys, critical requests answered to \
                the outstation's challenge"
    )]
    pub sav5: bool,
    #[param(default = 1, min = 1, max = 65535, display = "SAv5 user number")]
    pub sav5_user: u16,
    #[param(
        default = false,
        display = "SAv5: allow HMAC-SHA-1",
        desc = "take an outstation's HMAC-SHA-1 (old devices); off: HMAC-SHA-256 only"
    )]
    pub sav5_allow_sha1: bool,
    #[param(
        default = 900.0,
        min = 10.0,
        max = 7200.0,
        display = "SAv5 key change (s)",
        desc = "new session keys this often"
    )]
    pub sav5_key_change_s: f64,
    #[param(
        default = 1000,
        min = 1,
        max = 100000,
        display = "SAv5 key change count",
        desc = "new session keys after this many authentications"
    )]
    pub sav5_key_change_count: u32,
    #[param(
        default = false,
        display = "SAv5 aggressive mode",
        desc = "critical requests carry their MAC (no challenge round trip) once a challenge \
                was answered"
    )]
    pub sav5_aggressive: bool,
}

/// The name of the secret update key param (SAv5).
pub const UPDATE_KEY: &str = "update_key";

/// The secret update key of SAv5, after `after` in `schema`.
fn with_update_key(mut schema: Vec<ParamSpec>, after: &str) -> Vec<ParamSpec> {
    let at = schema
        .iter()
        .position(|s| s.name == after)
        .map_or(schema.len(), |i| i + 1);
    schema.insert(
        at,
        ParamSpec::new(UPDATE_KEY, TypeCode::String)
            .default("")
            .secret()
            .display("SAv5 update key")
            .desc("the user's update key as hex: 32 digits (AES-128) or 64 (AES-256)"),
    );
    schema
}

/// An outstation: the fields, the peer IP they parse to, the update key
/// and the SAv5 settings they make.
#[derive(Debug, Clone, PartialEq)]
pub struct Dev {
    pub p: DevParams,
    pub ip: Option<IpAddr>,
    pub update_key: sav5::UpdateKey,
    /// SAv5, when it is on.
    pub sa: Option<Arc<sav5::MasterCfg>>,
}

impl Params for Dev {
    fn schema() -> Vec<ParamSpec> {
        with_update_key(DevParams::schema(), "sav5_user")
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let mut p = DevParams::from_map(m)?;
        p.peer_ip = p.peer_ip.trim().to_owned();
        let ip = match p.peer_ip.as_str() {
            "" => None,
            text => Some(
                text.parse::<IpAddr>()
                    .map_err(|e| LinkError::invalid_parameter(format!("peer_ip: {text:?}: {e}")))?,
            ),
        };
        let update_key = sav5::UpdateKey::parse(&field::string(m, UPDATE_KEY)?)
            .map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
        if p.sav5 && update_key.is_empty() {
            return Err(LinkError::invalid_parameter(
                "sav5 needs update_key (32 or 64 hex digits)",
            ));
        }
        let sa = p.sav5.then(|| {
            Arc::new(sav5::MasterCfg {
                user: p.sav5_user,
                key: update_key.clone(),
                allow_sha1: p.sav5_allow_sha1,
                change_after: Duration::from_secs_f64(p.sav5_key_change_s),
                change_count: p.sav5_key_change_count,
                aggressive: p.sav5_aggressive,
            })
        });
        Ok(Dev {
            p,
            ip,
            update_key,
            sa,
        })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        let mut m = self.p.to_map();
        m.insert(UPDATE_KEY.into(), Value::Str(self.update_key.text()));
        m
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Command {
    /// LATCH_ON for true, LATCH_OFF for false.
    Latch,
    /// PULSE_ON for true.
    Pulse,
    /// CLOSE (pulse) for true, TRIP (pulse) for false.
    CloseTrip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum AoVariation {
    Int32,
    Int16,
    Float32,
    Float64,
}

/// One point: a type and an index of the outstation.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct Point {
    #[param(name = "type", enum, default = "binary_input", display = "Type")]
    pub ty: PointType,
    #[param(display = "Index")]
    pub index: u16,
    #[param(default = 1.0, min = 0.05, max = 3600.0, display = "Poll rate (s)")]
    pub poll_s: f64,
    #[param(
        default = 1.0,
        display = "Scale",
        desc = "value = raw × scale + offset"
    )]
    pub scale: f64,
    #[param(default = 0.0, display = "Offset")]
    pub offset: f64,
    #[param(default = "", display = "Unit")]
    pub unit: String,
    #[param(
        default = false,
        display = "Writable",
        desc = "binary and analog outputs only"
    )]
    pub writable: bool,
    #[param(enum, default = "latch", display = "Command")]
    pub command: Command,
    #[param(default = 1000, min = 0, display = "On time (ms)")]
    pub on_ms: u32,
    #[param(default = 0, min = 0, display = "Off time (ms)")]
    pub off_ms: u32,
    #[param(
        enum,
        default = "int32",
        display = "Analog variation",
        desc = "an analog output's command; on a tcp_server, the variation an analog input or \
                output is served in"
    )]
    pub ao_variation: AoVariation,
    #[param(
        default = false,
        display = "Writable by master",
        desc = "on a tcp_server: a master's commands (CROB, analog output) set this output"
    )]
    pub writable_by_master: bool,
    #[param(
        default = 1,
        min = 0,
        max = 3,
        display = "Event class",
        desc = "on a tcp_server: a change is an event of this class; 0: no events"
    )]
    pub event_class: u8,
}

impl Point {
    fn writes(&self) -> bool {
        self.writable && matches!(self.ty, PointType::BinaryOutput | PointType::AnalogOutput)
    }
}

/// The points of one `(device, poll period)` group.
pub struct Plan {
    points: Vec<(PointId, Point)>,
}

/// Aborts a task when dropped: the transport's tasks end with it.
struct Task(tokio::task::JoinHandle<()>);

impl Drop for Task {
    fn drop(&mut self) {
        self.0.abort();
    }
}

#[derive(Clone)]
enum Mode {
    /// A client or serial connection: one channel.
    Channel(Chan),
    /// A listener: a channel per session, found by the identity its
    /// outstation is known by.
    Listener(IdentifyBy),
}

/// The open connection as the driver holds it: a master's channel or
/// listener, or the outstation side.
pub enum Transport {
    Master(Master),
    Outstation(Box<outstation::Server>),
}

impl Transport {
    fn master(&self) -> Result<&Master, DriverError> {
        match self {
            Transport::Master(m) => Ok(m),
            Transport::Outstation(_) => Err(DriverError::Device(
                "a tcp_server serves its outstations: it does not poll them".into(),
            )),
        }
    }
}

/// A master's channel (or a listener of channels).
pub struct Master {
    shared: Arc<Shared>,
    mode: Mode,
    arrivals: Option<mpsc::Receiver<Arrival<Dev>>>,
    note: Option<String>,
    _task: Task,
}

/// One outstation on its channel.
#[derive(Clone)]
struct Station {
    chan: Chan,
    addr: u16,
    /// Who it is: its image and schedule go by this.
    key: Identity,
    mode: Mode,
    shared: Arc<Shared>,
    /// SAv5, when it is on for this outstation.
    sa: Option<Arc<sav5::MasterCfg>>,
}

fn not_connected(addr: u16) -> DriverError {
    DriverError::Device(format!("outstation {addr} is not connected"))
}

impl Master {
    fn station(&self, dev: &Dev) -> Result<Station, DriverError> {
        let addr = dev.p.outstation_address;
        let (chan, key) = match &self.mode {
            Mode::Channel(chan) => {
                if let Some(why) = &self.shared.lock().dead {
                    return Err(DriverError::Transport(why.to_string()));
                }
                (chan.clone(), Identity::Address(addr))
            }
            Mode::Listener(by) => {
                let key = match by {
                    IdentifyBy::LinkAddress => Identity::Address(addr),
                    IdentifyBy::PeerIp => Identity::Ip(dev.ip.ok_or_else(|| {
                        DriverError::Device(format!(
                            "outstation {addr}: peer_ip is empty, and the listener identifies \
                             outstations by peer IP"
                        ))
                    })?),
                };
                let st = self.shared.lock();
                let chan = st
                    .sessions
                    .get(&key)
                    .map(|s| s.chan.clone())
                    .ok_or_else(|| not_connected(addr))?;
                (chan, key)
            }
        };
        Ok(Station {
            chan,
            addr,
            key,
            mode: self.mode.clone(),
            shared: self.shared.clone(),
            sa: dev.sa.clone(),
        })
    }
}

impl Station {
    fn error(&self, e: ChanError) -> DriverError {
        match e {
            ChanError::Closed(why) if matches!(self.mode, Mode::Listener(_)) => {
                DriverError::Device(format!("outstation {} is not connected: {why}", self.addr))
            }
            ChanError::Closed(why) => DriverError::Transport(why.to_string()),
            e @ (ChanError::Timeout(_) | ChanError::Full | ChanError::Auth(..)) => {
                DriverError::Device(e.to_string())
            }
        }
    }

    /// A request that answers the objects of its response.
    async fn request(
        &self,
        f: Function,
        objects: impl Into<Cow<'static, [u8]>>,
    ) -> Result<Answer, DriverError> {
        self.send(f, objects, Keep::Items).await
    }

    /// A request whose objects only go into the image.
    async fn read(
        &self,
        f: Function,
        objects: impl Into<Cow<'static, [u8]>>,
    ) -> Result<Answer, DriverError> {
        self.send(f, objects, Keep::Nothing).await
    }

    async fn send(
        &self,
        f: Function,
        objects: impl Into<Cow<'static, [u8]>>,
        keep: Keep,
    ) -> Result<Answer, DriverError> {
        self.chan
            .request_with(self.addr, f, objects, keep, self.sa.clone())
            .await
            .map_err(|e| self.error(e))
    }

    /// A request whose IIN must not say it was refused.
    async fn command(
        &self,
        f: Function,
        objects: impl Into<Cow<'static, [u8]>>,
    ) -> Result<Answer, DriverError> {
        let a = self.request(f, objects).await?;
        if a.iin.intersects(Iin::ERRORS) {
            let names = (a.iin & Iin::ERRORS).names().join(", ");
            return Err(DriverError::Point(format!(
                "{} refused by outstation {}: {names}",
                f.name(),
                self.addr
            )));
        }
        Ok(a)
    }

    /// The image's schedule of this outstation in this session.
    fn with_out<T>(&self, f: impl FnOnce(&mut channel::Out) -> T) -> T {
        let mut st = self.shared.lock();
        f(st.out(self.key, self.chan.session))
    }

    /// An integrity poll (with the events); the schedule notes it.
    async fn integrity(&self, keep: Keep) -> Result<Answer, DriverError> {
        let a = self.send(Function::Read, objects::INTEGRITY, keep).await?;
        let now = Instant::now();
        self.with_out(|o| {
            o.integrity_at = Some(now);
            o.events_at = Some(now);
            o.events_waiting = false;
        });
        Ok(a)
    }

    /// The time procedure `method`; answers what it did.
    async fn time_sync(&self, method: TimeSync) -> Result<Value, DriverError> {
        match method {
            TimeSync::None => Ok(Value::Null),
            TimeSync::Lan => {
                let a = self.command(Function::RecordCurrentTime, &[][..]).await?;
                self.command(Function::Write, objects::time_write(3, a.sent_us / 1000))
                    .await?;
                Ok(row([("method", "lan".into())]))
            }
            TimeSync::NonLan => {
                let a = self.command(Function::DelayMeasure, &[][..]).await?;
                let processing = a
                    .items
                    .iter()
                    .find_map(|i| match i.data {
                        Data::Delay(ms) => Some(ms),
                        _ => None,
                    })
                    .map_or(0, u64::from);
                let rtt_ms = a.recv_us.saturating_sub(a.sent_us) / 1000;
                let delay = rtt_ms.saturating_sub(processing) / 2;
                let at = wyrm_core::clock::now_ms() + delay;
                self.command(Function::Write, objects::time_write(1, at))
                    .await?;
                Ok(row([
                    ("method", "non_lan".into()),
                    ("delay_ms", Value::UInt(delay)),
                ]))
            }
        }
    }

    /// Freeze the counters (every one, or `range`), clearing them with
    /// `clear`, then read the frozen counters into the image.
    async fn freeze(&self, clear: bool, range: Option<(u16, u16)>) -> Result<Answer, DriverError> {
        let f = if clear {
            Function::FreezeClear
        } else {
            Function::ImmedFreeze
        };
        let a = self.command(f, objects::counters(range)).await?;
        self.read_frozen(range).await?;
        Ok(a)
    }

    /// Read the frozen counters (every one, or `range`) into the image.
    async fn read_frozen(&self, range: Option<(u16, u16)>) -> Result<(), DriverError> {
        let read = match range {
            None => objects::all(21, 0),
            Some((start, stop)) => objects::range_header(21, 0, start, stop),
        };
        self.read(Function::Read, read).await.map(|_| ())
    }

    /// Act on the IIN the outstation last sent: clear a restart, set the
    /// time when asked.
    async fn on_iin(&self, dev: &Dev) -> Result<(), DriverError> {
        let iin = self.with_out(|o| o.iin);
        if iin.contains(IinBit::DeviceRestart) {
            debug!(outstation = self.addr, "restarted: clear IIN1.7");
            self.read(Function::Write, objects::clear_restart()).await?;
            // what it had is gone: read everything again, set unsolicited again
            self.with_out(|o| {
                o.integrity_at = None;
                o.unsolicited_set = false;
                o.iin.remove(IinBit::DeviceRestart.into());
            });
        }
        let time_asked = Iin::of(&[IinBit::NeedTime, IinBit::DeviceRestart]);
        if dev.p.time_sync != TimeSync::None && iin.intersects(time_asked) {
            self.time_sync(dev.p.time_sync).await?;
            self.with_out(|o| o.iin.remove(IinBit::NeedTime.into()));
        }
        Ok(())
    }

    /// Send the read that is due (and what the outstation's IIN asks for).
    async fn refresh(&self, dev: &Dev) -> Result<(), DriverError> {
        let now = Instant::now();
        let secs = |s: f64| Duration::from_secs_f64(s);
        let (set_unsolicited, integrity_due, events_due) = self.with_out(|o| {
            let integrity = o
                .integrity_at
                .is_none_or(|at| dev.p.integrity_s > 0.0 && now >= at + secs(dev.p.integrity_s));
            let events = o.events_waiting
                || o.events_at
                    .is_none_or(|at| dev.p.event_s > 0.0 && now >= at + secs(dev.p.event_s));
            (!o.unsolicited_set, integrity, events)
        });
        if set_unsolicited && !dev.p.unsolicited {
            // unsolicited responses off: answers that come anyway are still
            // taken; an outstation without the function says so in IIN
            self.read(Function::DisableUnsolicited, objects::EVENT_CLASSES)
                .await?;
            self.with_out(|o| o.unsolicited_set = true);
        }
        self.on_iin(dev).await?;
        if integrity_due {
            self.integrity(Keep::Nothing).await?;
        } else if events_due {
            self.read(Function::Read, objects::EVENT_CLASSES).await?;
            let at = Instant::now();
            self.with_out(|o| {
                o.events_at = Some(at);
                o.events_waiting = false;
            });
        }
        self.on_iin(dev).await?;
        if dev.p.freeze_s > 0.0 {
            let period = secs(dev.p.freeze_s);
            let due = self.with_out(|o| match o.freeze_at {
                // the session's schedule starts now: the first freeze is
                // one period away
                None => {
                    o.freeze_at = Some(now);
                    false
                }
                Some(at) => now >= at + period,
            });
            if due {
                self.freeze(dev.p.freeze_clear, None).await?;
                self.with_out(|o| o.freeze_at = Some(now));
            }
        }
        let enable = self.with_out(|o| !o.unsolicited_set && o.integrity_at.is_some());
        if enable && dev.p.unsolicited {
            self.read(Function::EnableUnsolicited, objects::EVENT_CLASSES)
                .await?;
            self.with_out(|o| o.unsolicited_set = true);
        }
        Ok(())
    }
}

/// The state a CROB sets: on for LATCH_ON, PULSE_ON and CLOSE, off for
/// the rest.
fn crob_on(c: &Crob) -> bool {
    match c.tcc {
        Ok(TripClose::Close) => true,
        Ok(TripClose::Trip) => false,
        _ => matches!(c.op, Ok(OpType::LatchOn | OpType::PulseOn)),
    }
}

/// The value a point shows for a raw value.
fn scaled(p: &Point, raw: Raw) -> Value {
    match raw {
        Raw::Bool(b) => Value::Bool(b),
        Raw::Double(d) => Value::UInt(u64::from(d.code())),
        Raw::Count(c) if p.scale == 1.0 && p.offset == 0.0 => Value::UInt(u64::from(c)),
        raw => Value::Float(raw.number() * p.scale + p.offset),
    }
}

/// What the image says of one point. `None`: nothing yet (no integrity
/// poll has answered in this session).
fn from_image(
    out: &channel::Out,
    p: &Point,
    integrity: bool,
) -> Option<Result<Value, DriverError>> {
    let Some(s) = out.image.get(&(p.ty, u32::from(p.index))) else {
        return integrity.then(|| {
            Err(DriverError::Point(format!(
                "the outstation reports no {} {}",
                p.ty.display().to_lowercase(),
                p.index
            )))
        });
    };
    Some(sample_value(p, s))
}

/// The value a point shows for one sample: a point error when its flags
/// lack ONLINE or carry COMM_LOST.
fn sample_value(p: &Point, s: &channel::Sample) -> Result<Value, DriverError> {
    let f = s.value.flags;
    if !f.online() || f.comm_lost() {
        let text = f.text(p.ty);
        let text = if text.is_empty() { "none" } else { &text };
        return Err(DriverError::Point(format!("flags {text}")));
    }
    Ok(scaled(p, s.value.raw))
}

/// Times of events before this are an outstation that never had its
/// clock set (2000-01-01, ms since 1970).
const EARLIEST_MS: u64 = 946_684_800_000;

/// The time of a sample as the value's time (µs since 1970): the
/// outstation's time of an event, when `event_time` is on and the time is
/// plausible; `None`: the time it was read.
fn sample_time(dev: &Dev, s: &channel::Sample, now_ms: u64) -> Option<u64> {
    let ms = s.value.time.filter(|_| dev.p.event_time)?;
    if !(EARLIEST_MS..=now_ms).contains(&ms) {
        debug!(
            time_ms = ms,
            "event time out of bounds: the time read is used"
        );
        return None;
    }
    ms.checked_mul(1000)
}

/// The readings of the planned points: the events of each since its last
/// poll, then the image's value (which repeats the last event when no
/// static value came after it, and is then not published again).
fn readings(out: &mut channel::Out, dev: &Dev, plan: &Plan) -> Vec<Reading> {
    out.wanted
        .extend(plan.points.iter().map(|(_, p)| (p.ty, u32::from(p.index))));
    let integrity = out.integrity_at.is_some();
    let now_ms = wyrm_core::clock::now_ms();
    let mut readings = Vec::new();
    for (id, p) in &plan.points {
        let key = (p.ty, u32::from(p.index));
        for s in out.pending.remove(&key).into_iter().flatten() {
            readings.push(Reading {
                point: id.clone(),
                value: sample_value(p, &s),
                at_us: sample_time(dev, &s, now_ms),
            });
        }
        let at_us = out
            .image
            .get(&key)
            .and_then(|s| sample_time(dev, s, now_ms));
        if let Some(value) = from_image(out, p, integrity) {
            readings.push(Reading {
                point: id.clone(),
                value,
                at_us,
            });
        }
    }
    readings
}

/// The CROB a value set on a binary output makes.
fn crob_for(p: &Point, v: &Value) -> Result<Crob, DriverError> {
    let on = decode::state(v).ok_or_else(|| DriverError::Point("expected true or false".into()))?;
    let (op, tcc) = match (p.command, on) {
        (Command::Latch, true) => (OpType::LatchOn, TripClose::Nul),
        (Command::Latch, false) => (OpType::LatchOff, TripClose::Nul),
        (Command::Pulse, true) => (OpType::PulseOn, TripClose::Nul),
        (Command::Pulse, false) => {
            return Err(DriverError::Point("a pulse command takes true".into()))
        }
        (Command::CloseTrip, true) => (OpType::PulseOn, TripClose::Close),
        (Command::CloseTrip, false) => (OpType::PulseOn, TripClose::Trip),
    };
    Ok(Crob::new(op, tcc, p.on_ms, p.off_ms))
}

/// The g41 command a value set on an analog output makes: `(value −
/// offset) / scale` in the point's variation.
fn analog_for(p: &Point, v: &Value) -> Result<AnalogCommand, DriverError> {
    let x = decode::number(v).ok_or_else(|| DriverError::Point("expected a number".into()))?;
    if p.scale == 0.0 {
        return Err(DriverError::Point(
            "scale 0: no raw value gives this".into(),
        ));
    }
    let raw = (x - p.offset) / p.scale;
    let whole = |raw: f64| {
        wyrm_core::value::whole(raw.round()).map_err(|e| DriverError::Point(format!("{raw}: {e}")))
    };
    let out_of = |raw: f64| DriverError::Point(format!("{raw} is out of the variation's range"));
    Ok(match p.ao_variation {
        AoVariation::Int32 => {
            AnalogCommand::Int32(i32::try_from(whole(raw)?).map_err(|_e| out_of(raw))?)
        }
        AoVariation::Int16 => {
            AnalogCommand::Int16(i16::try_from(whole(raw)?).map_err(|_e| out_of(raw))?)
        }
        AoVariation::Float32 => {
            AnalogCommand::Float32(objects::single(raw).ok_or_else(|| out_of(raw))?)
        }
        AoVariation::Float64 => AnalogCommand::Float64(raw),
    })
}

/// The status of the echo of a command: `Err` unless SUCCESS.
fn echoed(a: &Answer, group: u8) -> Result<(), DriverError> {
    let status = a
        .items
        .iter()
        .find_map(|i| match (&i.data, i.group == group) {
            (Data::Crob(c), true) => Some(c.status),
            (Data::Analog { status, .. }, true) => Some(*status),
            _ => None,
        });
    match status {
        Some(Ok(CommandStatus::Success)) => Ok(()),
        Some(s) => Err(DriverError::Point(format!(
            "command status {}",
            app::status_name(s)
        ))),
        None => Err(DriverError::Point(
            "the outstation did not echo the command".into(),
        )),
    }
}

fn row<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Map(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

fn iin_value(iin: Iin) -> Value {
    Value::Array(
        iin.names()
            .into_iter()
            .map(|n| Value::Str(n.to_owned()))
            .collect(),
    )
}

/// A driver error as the answer of an action.
fn action_error(e: DriverError) -> LinkError {
    match e {
        DriverError::Transport(m) => LinkError::new(Status::Disconnected, m),
        DriverError::Device(m) => LinkError::timeout(m),
        DriverError::Point(m) => LinkError::new(Status::InvalidMessage, m),
    }
}

// ---------------------------------------------------------------- actions

/// `read_register_book`.
#[derive(Args)]
struct ReadBook {
    #[param(
        display = "Read again",
        default = true,
        desc = "Read the outstation now; off: answer the book read last, if there is one."
    )]
    refresh: bool,
}

/// `create_from_book`.
#[derive(Args)]
struct CreateFromBook {
    #[param(
        display = "Select",
        default = String::from("*"),
        desc = "Row ids, comma-separated; each may end in * (ai_*). * is every point row."
    )]
    select: String,
    #[param(display = "Folder", default = String::from("book"))]
    folder: String,
    #[param(
        display = "Merge",
        default = true,
        desc = "Add only the points the device does not have; keep the others as they are."
    )]
    merge: bool,
    #[param(
        display = "Overwrite",
        default = false,
        desc = "Replace a folder of that name with everything in it."
    )]
    overwrite: bool,
    #[param(display = "Poll rate (s)", default = 1.0, min = 0.05, max = 3600.0)]
    poll_s: f64,
    #[param(
        display = "Read again",
        default = false,
        desc = "Read the book first even when one was read."
    )]
    refresh: bool,
}

/// The answer of `create_from_book`, as `convert_folder` reads it.
#[derive(Args)]
struct Picked {
    folder: String,
    merge: bool,
    overwrite: bool,
    /// Point id → params.
    points: BTreeMap<String, Value>,
    unmatched: Vec<String>,
}

wyrm_core::name_enum! {
    /// The time procedures of `time_sync`.
    pub enum TimeMethod as "time sync procedure" without codec {
        Lan => "lan",
        NonLan => "non_lan",
    }
}

/// `time_sync`.
#[derive(Args)]
struct TimeSyncArgs {
    #[param(
        choice,
        display = "Procedure",
        desc = "lan or non_lan; empty: the device's time_sync (lan when none)"
    )]
    method: Option<TimeMethod>,
}

/// `freeze` and `freeze_and_clear`.
#[derive(Args)]
struct FreezeArgs {
    #[param(display = "First counter", max = 65535, desc = "empty: every counter")]
    start: Option<u32>,
    #[param(
        display = "Last counter",
        max = 65535,
        desc = "empty: the first counter only (every counter when that is empty too)"
    )]
    stop: Option<u32>,
}

impl FreezeArgs {
    /// The counters picked: every one, or a range.
    fn range(&self) -> Result<Option<(u16, u16)>, LinkError> {
        let Some(start) = self.start else {
            return match self.stop {
                None => Ok(None),
                Some(_) => Err(LinkError::invalid_parameter("stop without start")),
            };
        };
        let stop = self.stop.unwrap_or(start);
        let index = |n: u32| {
            u16::try_from(n).map_err(|_e| LinkError::invalid_parameter(format!("index {n}")))
        };
        let (start, stop) = (index(start)?, index(stop)?);
        if stop < start {
            return Err(LinkError::invalid_parameter(format!(
                "counters {start}..{stop} run backwards"
            )));
        }
        Ok(Some((start, stop)))
    }
}

/// `freeze_at_time`.
#[derive(Args)]
struct FreezeAtTimeArgs {
    #[param(
        display = "At (ms since 1970)",
        desc = "the first freeze; empty or 0: now"
    )]
    at_ms: Option<u64>,
    #[param(
        display = "Interval (s)",
        default = 0,
        max = 4_294_967,
        desc = "the outstation freezes again this often; 0: once"
    )]
    interval_s: u64,
    #[param(flatten)]
    counters: FreezeArgs,
}

/// The rows of the book: read now, or the one kept.
async fn book_rows(st: &Station, refresh: bool) -> Result<Arc<[book::Row]>, DriverError> {
    if !refresh {
        if let Some(rows) = st.with_out(|o| o.book.clone()) {
            return Ok(rows);
        }
    }
    let a = st.integrity(Keep::Items).await?;
    // An outstation without device attributes says so in IIN (or keeps
    // silent): the book has its points all the same.
    let attrs = match st.request(Function::Read, objects::all(0, 254)).await {
        Ok(at) => at.items,
        Err(DriverError::Transport(m)) => return Err(DriverError::Transport(m)),
        Err(e) => {
            debug!(outstation = st.addr, "no device attributes: {e}");
            Vec::new()
        }
    };
    let rows: Arc<[book::Row]> = book::rows(&a.items, &attrs).into();
    st.with_out(|o| o.book = Some(rows.clone()));
    Ok(rows)
}

async fn read_register_book(st: Station, args: Value) -> Result<Value, LinkError> {
    let a = ReadBook::decode(args)?;
    let rows = book_rows(&st, a.refresh).await.map_err(action_error)?;
    Ok(book::table(&rows))
}

async fn create_from_book(st: Station, args: Value) -> Result<Value, LinkError> {
    let a = CreateFromBook::decode(args)?;
    let rows = book_rows(&st, a.refresh).await.map_err(action_error)?;
    let (picked, unmatched) =
        book::select(&rows, &a.select).map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
    let points = picked
        .iter()
        .filter_map(|r| {
            let (ty, index) = r.point?;
            Some((
                r.id.clone(),
                Value::Map(book::point_params(ty, index, a.poll_s)),
            ))
        })
        .collect();
    Ok(row([
        ("folder", Value::Str(a.folder)),
        ("merge", Value::Bool(a.merge)),
        ("overwrite", Value::Bool(a.overwrite)),
        ("points", Value::Map(points)),
        (
            "unmatched",
            Value::Array(unmatched.into_iter().map(Value::Str).collect()),
        ),
    ]))
}

fn from_book(args: &Value) -> Result<FolderImport, LinkError> {
    let p = Picked::decode(args.clone())?;
    let mut points = BTreeMap::new();
    for (id, v) in p.points {
        let params = decode::params(v)
            .ok_or_else(|| LinkError::internal(format!("points.{id}: not a map")))?;
        points.insert(id, params);
    }
    let rows = u64::try_from(points.len()).unwrap_or(u64::MAX);
    Ok(FolderImport {
        folder: book::folder(&p.folder, points),
        overwrite: p.overwrite,
        merge: p.merge,
        report: BTreeMap::from([
            ("rows".to_owned(), Value::UInt(rows)),
            (
                "unmatched".to_owned(),
                Value::Array(p.unmatched.into_iter().map(Value::Str).collect()),
            ),
        ]),
    })
}

async fn integrity_poll(st: Station, args: Value) -> Result<Value, LinkError> {
    <()>::decode(args)?;
    let a = st.integrity(Keep::Items).await.map_err(action_error)?;
    let mut tally: BTreeMap<String, u64> = BTreeMap::new();
    for i in &a.items {
        if let Data::Point(v) = &i.data {
            *tally.entry(v.ty.name().to_owned()).or_insert(0) += 1;
        }
    }
    let counts: BTreeMap<String, Value> = tally
        .into_iter()
        .map(|(k, n)| (k, Value::UInt(n)))
        .collect();
    Ok(row([
        ("iin", iin_value(a.iin)),
        (
            "objects",
            Value::UInt(u64::try_from(a.items.len()).unwrap_or(u64::MAX)),
        ),
        ("counts", Value::Map(counts)),
    ]))
}

async fn read_attributes(st: Station, args: Value) -> Result<Value, LinkError> {
    <()>::decode(args)?;
    let a = st
        .command(Function::Read, objects::all(0, 254))
        .await
        .map_err(action_error)?;
    let attrs = a
        .items
        .iter()
        .filter_map(|i| match &i.data {
            Data::Attr(at) if i.group == 0 => {
                Some((book::attribute_name(i.variation), book::attribute_value(at)))
            }
            _ => None,
        })
        .collect();
    Ok(Value::Map(attrs))
}

async fn time_sync(st: Station, dev: Dev, args: Value) -> Result<Value, LinkError> {
    let a = TimeSyncArgs::decode(args)?;
    let method = match (a.method, dev.p.time_sync) {
        (Some(TimeMethod::Lan), _) | (None, TimeSync::None | TimeSync::Lan) => TimeSync::Lan,
        (Some(TimeMethod::NonLan), _) | (None, TimeSync::NonLan) => TimeSync::NonLan,
    };
    st.time_sync(method).await.map_err(action_error)
}

async fn unsolicited(st: Station, args: Value, on: bool) -> Result<Value, LinkError> {
    <()>::decode(args)?;
    let f = if on {
        Function::EnableUnsolicited
    } else {
        Function::DisableUnsolicited
    };
    let a = st
        .command(f, objects::EVENT_CLASSES)
        .await
        .map_err(action_error)?;
    st.with_out(|o| o.unsolicited_set = true);
    Ok(row([("iin", iin_value(a.iin))]))
}

async fn freeze(st: Station, args: Value, clear: bool) -> Result<Value, LinkError> {
    let a = FreezeArgs::decode(args)?;
    let range = a.range()?;
    let answer = st.freeze(clear, range).await.map_err(action_error)?;
    Ok(row([("iin", iin_value(answer.iin))]))
}

async fn freeze_at_time(st: Station, args: Value) -> Result<Value, LinkError> {
    let a = FreezeAtTimeArgs::decode(args)?;
    let range = a.counters.range()?;
    let at_ms = a
        .at_ms
        .filter(|ms| *ms != 0)
        .unwrap_or_else(wyrm_core::clock::now_ms);
    let interval_ms = u32::try_from(a.interval_s.saturating_mul(1000))
        .map_err(|_e| LinkError::invalid_parameter("interval_s: too long"))?;
    let answer = st
        .command(
            Function::FreezeAtTime,
            objects::freeze_at_time(at_ms, interval_ms, range),
        )
        .await
        .map_err(action_error)?;
    Ok(row([
        ("iin", iin_value(answer.iin)),
        ("at_ms", Value::UInt(at_ms)),
        ("interval_ms", Value::UInt(u64::from(interval_ms))),
    ]))
}

async fn restart(st: Station, args: Value, cold: bool) -> Result<Value, LinkError> {
    <()>::decode(args)?;
    let f = if cold {
        Function::ColdRestart
    } else {
        Function::WarmRestart
    };
    let a = st.command(f, &[][..]).await.map_err(action_error)?;
    let delay = a.items.iter().find_map(|i| match i.data {
        Data::Delay(ms) => Some(Value::UInt(u64::from(ms))),
        _ => None,
    });
    Ok(row([("delay_ms", delay.unwrap_or(Value::Null))]))
}

fn sessions(t: &Transport) -> Value {
    let t = match t {
        Transport::Master(m) => m,
        Transport::Outstation(s) => {
            let rows = s.sessions().into_iter().map(|(id, peer)| {
                row([
                    ("session", Value::UInt(id)),
                    ("peer", Value::Str(peer.to_string())),
                ])
            });
            return Value::Array(rows.collect());
        }
    };
    let st = t.shared.lock();
    let rows = st.sessions.iter().map(|(identity, s)| {
        let identity = match identity {
            Identity::Address(a) => format!("address {a}"),
            Identity::Ip(ip) => format!("peer {ip}"),
        };
        row([
            ("identity", Value::Str(identity)),
            ("peer", Value::Str(s.peer.to_string())),
            ("outstation_address", Value::UInt(u64::from(s.address))),
            ("since", Value::UInt(s.since_us)),
            ("frames_in", Value::UInt(s.frames_in())),
            ("frames_out", Value::UInt(s.frames_out())),
        ])
    });
    Value::Array(rows.collect())
}

fn refused(e: LinkError) -> Later {
    Box::pin(std::future::ready(Err(e)))
}

/// The meta of a device action.
fn device_action(display: &str, level: Perm, ms: u32, result: TypeCode) -> ActionMeta {
    <()>::action()
        .level(level)
        .display(display)
        .timeout_ms(ms)
        .result(ActionResult::Type(result))
}

// ---------------------------------------------------------------- open

fn transport_error(what: &str) -> impl FnOnce(std::io::Error) -> DriverError + '_ {
    move |e| DriverError::Transport(format!("{what}: {e}"))
}

fn serial_builder(c: &SerialConn) -> tokio_serial::SerialPortBuilder {
    use tokio_serial::{DataBits, StopBits};
    let data_bits = match c.data_bits {
        5 => DataBits::Five,
        6 => DataBits::Six,
        7 => DataBits::Seven,
        _ => DataBits::Eight,
    };
    let stop_bits = if c.stop_bits == 2 {
        StopBits::Two
    } else {
        StopBits::One
    };
    let parity = match c.parity {
        Parity::None => tokio_serial::Parity::None,
        Parity::Odd => tokio_serial::Parity::Odd,
        Parity::Even => tokio_serial::Parity::Even,
    };
    tokio_serial::new(c.serial_port.trim(), c.baud)
        .data_bits(data_bits)
        .stop_bits(stop_bits)
        .parity(parity)
}

/// One channel on `io`.
fn channel_transport(conn: &Conn, io: Box<dyn channel::Io>) -> Transport {
    let shared = Arc::new(Shared::default());
    let cfg = channel::Cfg {
        master: conn.master(),
        timeout: conn.timeout(),
        id: listener::next_session(),
    };
    let (chan, task) = channel::start(io, cfg, shared.clone(), channel::Role::Client);
    Transport::Master(Master {
        shared,
        mode: Mode::Channel(chan),
        arrivals: None,
        note: None,
        _task: Task(tokio::spawn(task)),
    })
}

async fn open_listener(conn: &Conn, c: &TcpListenerConn) -> Result<Transport, DriverError> {
    let target = (c.p.listen_host.trim(), c.p.listen_port);
    let bound = tokio::time::timeout(conn.timeout(), TcpListener::bind(target))
        .await
        .map_err(|_elapsed| DriverError::Transport("listen: timed out".into()))?
        .map_err(transport_error("listen"))?;
    let tls = c.tls().map_err(|e| DriverError::Transport(e.to_string()))?;
    let local = bound.local_addr().map_err(transport_error("listen"))?;
    let authenticated = tls.is_some() && !c.p.client_ca_pem.trim().is_empty();
    let note = (!local.ip().is_loopback() && !authenticated).then(|| {
        format!(
            "listening on {local}, not loopback: {}, any host that reaches this port can \
             answer as an outstation{}",
            if tls.is_some() {
                "TLS without client_ca_pem takes any peer"
            } else {
                "DNP3 without Secure Authentication or TLS has no authentication"
            },
            if c.allowed.is_empty() {
                " (allowed_peers is empty)"
            } else {
                ""
            }
        )
    });
    let shared = Arc::new(Shared::default());
    let (tx, rx) = mpsc::channel(64);
    let max = usize::try_from(c.p.max_devices).unwrap_or(usize::MAX);
    let cfg = listener::Cfg {
        master: c.p.master_address,
        timeout: conn.timeout(),
        identify_by: c.p.identify_by,
        identify: Duration::from_secs(c.p.identify_s.into()),
        default_address: 1024,
        allowed: c.allowed.clone(),
        arrivals: c.p.auto_add.then_some(tx),
        max_sessions: max.saturating_add(16),
        tls: tls.map(tokio_rustls::TlsAcceptor::from),
    };
    let task = tokio::spawn(listener::accept(bound, cfg, shared.clone()));
    Ok(Transport::Master(Master {
        shared,
        mode: Mode::Listener(c.p.identify_by),
        // without auto_add nothing is reported: wait for ever, never "closed"
        arrivals: c.p.auto_add.then_some(rx),
        note,
        _task: Task(task),
    }))
}

pub struct Dnp3Driver;

impl Driver for Dnp3Driver {
    const NAME: &'static str = "dnp3";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    type Conn = Conn;
    type Dev = Dev;
    type Point = Point;
    type Transport = Transport;
    type Plan = Plan;

    const FOLDERS: bool = true;
    const DIAGNOSTICS: bool = true;
    // rust-rules: allow(C6) the framework names its extra counters by this slice
    const DIAG_EXTRA: &'static [&'static str] = &[
        channel::UNSOLICITED,
        channel::DROPPED,
        sav5::CHALLENGES,
        sav5::KEY_CHANGES,
        sav5::AGGRESSIVE,
        sav5::FAILURES,
    ];
    /// A poll answers from the image the channel keeps all along.
    const STALE_WHILE_WAITING: bool = false;

    async fn open(conn: &Conn) -> Result<Transport, DriverError> {
        match conn {
            Conn::TcpClient(c) => {
                let tls = c.tls().map_err(|e| DriverError::Transport(e.to_string()))?;
                let connect = TcpStream::connect((c.p.host.trim(), c.p.port));
                let stream = tokio::time::timeout(conn.timeout(), connect)
                    .await
                    .map_err(|_elapsed| DriverError::Transport("connect: timed out".into()))?
                    .map_err(transport_error("connect"))?;
                if let Err(e) = stream.set_nodelay(true) {
                    debug!("nodelay: {e}");
                }
                let io: Box<dyn channel::Io> = match tls {
                    None => Box::new(stream),
                    Some((config, name)) => {
                        let handshake =
                            tokio_rustls::TlsConnector::from(config).connect(name, stream);
                        Box::new(
                            tokio::time::timeout(conn.timeout(), handshake)
                                .await
                                .map_err(|_elapsed| {
                                    DriverError::Transport("TLS: timed out".into())
                                })?
                                .map_err(|e| DriverError::Transport(format!("TLS: {e}")))?,
                        )
                    }
                };
                Ok(channel_transport(conn, io))
            }
            Conn::Serial(c) => {
                let port = tokio_serial::SerialStream::open(&serial_builder(c))
                    .map_err(|e| DriverError::Transport(format!("{}: {e}", c.serial_port)))?;
                Ok(channel_transport(conn, Box::new(port)))
            }
            Conn::Listener(c) => open_listener(conn, c).await,
            Conn::Server(c) => {
                let cfg = c.cfg().map_err(|e| DriverError::Transport(e.to_string()))?;
                Ok(Transport::Outstation(Box::new(
                    outstation::open(cfg).await?,
                )))
            }
        }
    }

    async fn ping(t: &mut Transport, dev: &Dev) -> Result<(), DriverError> {
        let st = t.master()?.station(dev)?;
        st.chan.link_status(st.addr).await.map_err(|e| st.error(e))
    }

    fn plan(_dev: &Dev, points: &[(PointId, Point)]) -> Plan {
        Plan {
            points: points.to_vec(),
        }
    }

    /// The last reading of each point.
    async fn poll(
        t: &mut Transport,
        dev: &Dev,
        plan: &Plan,
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        let mut last = BTreeMap::new();
        for r in Self::poll_readings(t, dev, plan).await {
            last.insert(r.point, r.value);
        }
        last.into_iter().collect()
    }

    async fn poll_readings(t: &mut Transport, dev: &Dev, plan: &Plan) -> Vec<Reading> {
        let all = |e: DriverError| {
            plan.points
                .iter()
                .map(|(id, _)| Reading::untimed(id.clone(), Err(e.clone())))
                .collect()
        };
        let st = match t.master().and_then(|m| m.station(dev)) {
            Ok(st) => st,
            Err(e) => return all(e),
        };
        if let Err(e) = st.refresh(dev).await {
            return all(e);
        }
        let mut state = st.shared.lock();
        readings(state.out(st.key, st.chan.session), dev, plan)
    }

    async fn write(
        t: &mut Transport,
        dev: &Dev,
        id: &str,
        p: &Point,
        v: &Value,
    ) -> Result<(), DriverError> {
        let t = match t {
            Transport::Master(m) => m,
            // the value set is the value served
            Transport::Outstation(s) => return s.set(dev.p.outstation_address, id, p, v),
        };
        if !p.writes() {
            return Err(DriverError::Point("point is read-only".into()));
        }
        let (objects, group) = match p.ty {
            PointType::BinaryOutput => (objects::crob(p.index, &crob_for(p, v)?), 12),
            _ => (objects::analog_command(p.index, analog_for(p, v)?), 41),
        };
        let st = t.station(dev)?;
        let operate = if dev.p.select_before_operate {
            let a = st.command(Function::Select, objects.clone()).await?;
            echoed(&a, group)?;
            Function::Operate
        } else {
            Function::DirectOperate
        };
        let a = st.command(operate, objects).await?;
        echoed(&a, group)?;
        // the output's own value into the image, for the read-back
        let read = objects::range_header(p.ty.static_group(), 0, p.index, p.index);
        match st.read(Function::Read, read).await {
            Err(DriverError::Transport(m)) => Err(DriverError::Transport(m)),
            Err(e) => {
                debug!(outstation = st.addr, "output not read back: {e}");
                Ok(())
            }
            Ok(_) => Ok(()),
        }
    }

    fn point_meta(p: &Point) -> NodeMeta {
        let mut m = NodeMeta::leaf(book::type_code(p.ty));
        if p.ty == PointType::DoubleBitInput {
            m = m.enum_values(DoubleBit::ALL.iter().map(|d| d.name()));
        }
        if !p.unit.is_empty() {
            m = m.unit(p.unit.clone());
        }
        m.writable(if p.writes() {
            Writable::Write
        } else {
            Writable::Never
        })
    }

    fn poll_period(p: &Point) -> Duration {
        Duration::from_secs_f64(p.poll_s)
    }

    fn ping_period(dev: &Dev) -> Option<Duration> {
        (dev.p.ping_s > 0.0).then(|| Duration::from_secs_f64(dev.p.ping_s))
    }

    fn io_timeout(conn: &Conn) -> Duration {
        conn.timeout() + Duration::from_secs(1)
    }

    /// A poll may send up to seven requests: disable unsolicited, clear a
    /// restart, the read, the time, the freeze and the read of the frozen
    /// counters, enable unsolicited.
    fn poll_timeout(conn: &Conn, _plan: &Plan) -> Duration {
        conn.timeout() * 8 + Duration::from_secs(1)
    }

    /// Select, operate, the read-back.
    fn write_timeout(conn: &Conn, _p: &Point) -> Duration {
        conn.timeout() * 3 + Duration::from_secs(1)
    }

    fn choices(param: &str) -> Vec<String> {
        if param != "serial_port" {
            return Vec::new();
        }
        match tokio_serial::available_ports() {
            Ok(ports) => ports.into_iter().map(|p| p.port_name).collect(),
            Err(e) => {
                debug!("serial ports: {e}");
                Vec::new()
            }
        }
    }

    const RESCAN: Option<&'static str> = Some("Rescan for serial ports");

    fn actions(level: Level, kind: &str) -> Vec<(&'static str, ActionMeta)> {
        match level {
            Level::Connection if kind == "tcp_listener" => vec![(
                "sessions",
                <()>::action()
                    .level(Perm::Read)
                    .display("Sessions")
                    .result(ActionResult::Type(TypeCode::Array)),
            )],
            Level::Connection => Vec::new(),
            Level::Device => vec![
                (
                    "read_register_book",
                    ReadBook::action()
                        .level(Perm::Read)
                        .display("Read register book")
                        .timeout_ms(BOOK_MS)
                        .result(ActionResult::Type(TypeCode::Map)),
                ),
                (
                    "create_from_book",
                    CreateFromBook::action()
                        .level(Perm::Config)
                        .display("Create points from book")
                        .timeout_ms(BOOK_MS)
                        .result(ActionResult::Type(TypeCode::Map)),
                ),
                (
                    "integrity_poll",
                    device_action("Integrity poll", Perm::Read, ACTION_MS, TypeCode::Map),
                ),
                (
                    "read_attributes",
                    device_action("Read attributes", Perm::Read, ACTION_MS, TypeCode::Map),
                ),
                (
                    "time_sync",
                    TimeSyncArgs::action()
                        .level(Perm::Write)
                        .display("Time sync")
                        .timeout_ms(ACTION_MS)
                        .result(ActionResult::Type(TypeCode::Map)),
                ),
                (
                    "enable_unsolicited",
                    device_action("Enable unsolicited", Perm::Write, ACTION_MS, TypeCode::Map),
                ),
                (
                    "disable_unsolicited",
                    device_action("Disable unsolicited", Perm::Write, ACTION_MS, TypeCode::Map),
                ),
                (
                    "freeze",
                    FreezeArgs::action()
                        .level(Perm::Write)
                        .display("Freeze counters")
                        .timeout_ms(ACTION_MS)
                        .result(ActionResult::Type(TypeCode::Map)),
                ),
                (
                    "freeze_and_clear",
                    FreezeArgs::action()
                        .level(Perm::Config)
                        .display("Freeze and clear counters")
                        .timeout_ms(ACTION_MS)
                        .result(ActionResult::Type(TypeCode::Map)),
                ),
                (
                    "freeze_at_time",
                    FreezeAtTimeArgs::action()
                        .level(Perm::Write)
                        .display("Freeze counters at time")
                        .timeout_ms(ACTION_MS)
                        .result(ActionResult::Type(TypeCode::Map)),
                ),
                (
                    "cold_restart",
                    device_action("Cold restart", Perm::Config, ACTION_MS, TypeCode::Map),
                ),
                (
                    "warm_restart",
                    device_action("Warm restart", Perm::Config, ACTION_MS, TypeCode::Map),
                ),
            ],
        }
    }

    fn reads_folder(action: &str) -> bool {
        action == "create_from_book"
    }

    fn convert_folder(action: &str, args: &Value) -> Result<FolderImport, LinkError> {
        match action {
            "create_from_book" => from_book(args),
            _ => Err(LinkError::not_supported(format!("action {action}"))),
        }
    }

    async fn invoke(
        t: &mut Transport,
        _conn: &Conn,
        target: Target<'_, Self>,
        action: &str,
        args: &Value,
    ) -> Result<Value, LinkError> {
        match (target, action) {
            (Target::Connection, "sessions") => {
                <()>::decode(args.clone())?;
                Ok(sessions(t))
            }
            _ => Err(LinkError::not_supported(format!("action {action}"))),
        }
    }

    /// Every device action waits for the outstation: it goes to the
    /// channel's queue and is answered off the owner task, so polls go on.
    fn invoke_later(
        t: &mut Transport,
        _conn: &Conn,
        target: Target<'_, Self>,
        action: &str,
        args: &Value,
    ) -> Option<Later> {
        let Target::Device { dev, .. } = target else {
            return None;
        };
        let st = match t.master().and_then(|m| m.station(dev)) {
            Ok(st) => st,
            Err(e) => {
                let e = match e {
                    DriverError::Device(m) => LinkError::new(Status::NotAvailable, m),
                    e => action_error(e),
                };
                return Some(refused(e));
            }
        };
        let args = args.clone();
        let later: Later = match action {
            "read_register_book" => Box::pin(read_register_book(st, args)),
            "create_from_book" => Box::pin(create_from_book(st, args)),
            "integrity_poll" => Box::pin(integrity_poll(st, args)),
            "read_attributes" => Box::pin(read_attributes(st, args)),
            "time_sync" => Box::pin(time_sync(st, dev.clone(), args)),
            "enable_unsolicited" => Box::pin(unsolicited(st, args, true)),
            "disable_unsolicited" => Box::pin(unsolicited(st, args, false)),
            "freeze" => Box::pin(freeze(st, args, false)),
            "freeze_and_clear" => Box::pin(freeze(st, args, true)),
            "freeze_at_time" => Box::pin(freeze_at_time(st, args)),
            "cold_restart" => Box::pin(restart(st, args, true)),
            "warm_restart" => Box::pin(restart(st, args, false)),
            _ => return None,
        };
        Some(later)
    }

    fn take_outcomes(t: &mut Transport) -> Vec<Outcome> {
        match t {
            Transport::Master(m) => m.shared.lock().take_outcomes(),
            Transport::Outstation(s) => s.take_outcomes(),
        }
    }

    fn listens(conn: &Conn) -> bool {
        matches!(conn, Conn::Listener(_))
    }

    async fn arrivals(t: &mut Transport) -> Result<Arrival<Dev>, DriverError> {
        let Transport::Master(t) = t else {
            return std::future::pending().await;
        };
        match t.arrivals.as_mut() {
            Some(rx) => rx
                .recv()
                .await
                .ok_or_else(|| DriverError::Transport("the listener stopped".into())),
            None => std::future::pending().await,
        }
    }

    fn max_devices(conn: &Conn) -> usize {
        match conn {
            Conn::Listener(c) => usize::try_from(c.p.max_devices).unwrap_or(usize::MAX),
            _ => 1000,
        }
    }

    fn status_note(t: &Transport) -> Option<String> {
        match t {
            Transport::Master(m) => m.note.clone(),
            Transport::Outstation(s) => s.note(),
        }
    }

    /// `tcp_server` ([`outstation`]).
    fn is_server(conn: &Conn) -> bool {
        matches!(conn, Conn::Server(_))
    }

    fn serve(t: &mut Transport, devs: &[Served<'_, Self>]) -> Vec<(String, String)> {
        match t {
            Transport::Outstation(s) => s.serve(devs),
            Transport::Master(_) => Vec::new(),
        }
    }

    async fn remote(t: &mut Transport) -> Result<(), DriverError> {
        match t {
            Transport::Outstation(s) => s.remote().await,
            Transport::Master(_) => std::future::pending().await,
        }
    }

    fn apply_remote(t: &mut Transport, since: Instant) -> Remote {
        match t {
            Transport::Outstation(s) => s.apply_remote(since),
            Transport::Master(_) => Remote {
                dev: None,
                done: None,
            },
        }
    }

    fn take_changed(t: &mut Transport) -> Vec<Changed> {
        match t {
            Transport::Outstation(s) => s.take_changed(),
            Transport::Master(_) => Vec::new(),
        }
    }

    fn server_actions(level: Level, _kind: &str) -> Vec<(&'static str, ActionMeta)> {
        match level {
            Level::Connection => vec![(
                "sessions",
                <()>::action()
                    .level(Perm::Read)
                    .display("Sessions")
                    .result(ActionResult::Type(TypeCode::Array)),
            )],
            Level::Device => Vec::new(),
        }
    }
}
