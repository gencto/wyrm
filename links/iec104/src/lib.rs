//! IEC 60870-5-104 controlling and controlled station on the driver
//! framework (ADR 0004, ADR 0064).
//!
//! Tree: `<conn>/<station>/[<folder>/…]<point>`. A connection is one TCP
//! connection to a controlled station or a gateway ([`TcpClient`]); a
//! device is one station by its common address ([`Dev`]); a point is one
//! information object by type and IOA ([`Point`]). The codec is in the
//! crate: [`apci`] (framing), [`asdu`] and [`time`].
//!
//! * **Values are events.** The connection's task ([`channel`]) keeps one
//!   image per station, filled by general interrogations and by
//!   spontaneous data. A poll sends what is due (the clock, the general
//!   interrogation at the start of each connection and every `gi_s`, the
//!   counter interrogation every `ci_s`) and answers the planned points
//!   from the image.
//! * A value with IV or NT set is a point error with its flags
//!   (`bad/device_error`, value kept).
//! * **Commands**: a command point takes `~set` with `writable`: select
//!   then execute (or execute alone), each confirmed by ACTCON; a negative
//!   one is a point error with its cause. The point shows the value of its
//!   `feedback_ioa`, else the last value the station confirmed.
//! * **Register book** (ADR 0059 part 2): `read_register_book` answers a
//!   general interrogation as a table; `create_from_book` makes a folder of
//!   points of the rows picked.
//!
//! * **Controlled station** (`tcp_server`, ADR 0064 part 2, ADR 0024
//!   server kind): [`server`] serves the tree's values to IEC 104 clients
//!   and takes their commands; [`session`] is the station side of the
//!   APCI, one task per client.
//!
//! * **IEC 62351-3 TLS** ([`tls`]) for both kinds; **redundancy groups**
//!   of IEC 104 edition 2 on both sides ([`group`] for the client,
//!   `redundancy_groups` in [`server`]).
//!
//! Not supported yet: file transfer, parameter loading.

#![forbid(unsafe_code)]

pub mod apci;
pub mod asdu;
pub mod book;
pub mod channel;
mod decode;
pub mod ft12;
pub mod group;
pub mod link101;
pub mod net;
pub mod points;
pub mod server;
pub mod session;
#[cfg(feature = "sim")]
pub mod sim;
#[cfg(feature = "sim")]
pub mod sim101;
pub mod time;
/// IEC 62351-3 TLS, shared with the other 62351-3 link
/// (`wyrm_link_sdk::tls62351`).
pub use wyrm_link_sdk::tls62351 as tls;

use asdu::{Asdu, Cause, Cot, Double, Element, Object, TypeId};
use channel::{Answer, Chan, ChanError, Keep, Shared, Want};
use decode::{number, state};
use points::{PointType, Raw};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use time::Cp56;
use tokio::time::Instant;
use tracing::info;
use wyrm_core::meta::{ActionResult, Writable};
use wyrm_core::{ActionMeta, NodeMeta, Perm, Status, TypeCode, Value};
use wyrm_link_sdk::driver::params::ParamSpec;
// Traits (type namespace) beside the derive macros of the same name.
use wyrm_link_sdk::driver::{
    Changed, Driver, DriverError, FolderImport, Framework, Later, Level, Outcome, ParamEnum,
    Params, PointId, Remote, Served, Target,
};
use wyrm_link_sdk::{Args, LinkError, ParamEnum, Params};

/// The `iec104` link: the framework running [`Iec104Driver`].
pub type Iec104 = Framework<Iec104Driver>;

/// Bound on reading a register book (an interrogation of a large station).
const BOOK_MS: u32 = 120_000;
/// Bound on the actions of a few requests.
const ACTION_MS: u32 = 60_000;
/// How often a station is pinged (what is due is sent).
const PING: Duration = Duration::from_secs(10);
/// The largest common address of a station (65535 is broadcast).
const MAX_CA: u16 = 65534;

/// The fields of a connection to a controlled station.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct ClientParams {
    #[param(display = "Host", placeholder = "192.168.1.20", dest)]
    pub host: String,
    #[param(default = 2404, min = 1, display = "Port", dest)]
    pub port: u16,
    #[param(
        default = "",
        display = "Backup hosts",
        placeholder = "10.0.0.21, rtu-b:2405",
        desc = "a redundancy group (IEC 104 edition 2): other connections to the same station, \
                kept open in STOPDT and started when the active one ends; host[:port], at most 3",
        dest
    )]
    pub backup_hosts: String,
    #[param(
        default = 0,
        min = 0,
        max = 255,
        display = "Originator address",
        desc = "the second octet of the cause of transmission; 0: none"
    )]
    pub originator: u8,
    #[param(
        default = 12,
        min = 1,
        max = 32767,
        display = "k",
        desc = "sent I-frames waiting for acknowledgement at most"
    )]
    pub k: u16,
    #[param(
        default = 8,
        min = 1,
        max = 32767,
        display = "w",
        desc = "received I-frames acknowledged at the latest after this many"
    )]
    pub w: u16,
    #[param(
        default = 30.0,
        min = 1.0,
        max = 255.0,
        display = "t0 (s)",
        desc = "connection establishment"
    )]
    pub t0_s: f64,
    #[param(
        default = 15.0,
        min = 1.0,
        max = 255.0,
        display = "t1 (s)",
        desc = "a sent frame must be acknowledged within this"
    )]
    pub t1_s: f64,
    #[param(
        default = 10.0,
        min = 0.1,
        max = 255.0,
        display = "t2 (s)",
        desc = "received frames are acknowledged within this (less than t1)"
    )]
    pub t2_s: f64,
    #[param(
        default = 20.0,
        min = 1.0,
        max = 172800.0,
        display = "t3 (s)",
        desc = "a test frame after this long without a frame"
    )]
    pub t3_s: f64,
    #[param(
        default = 10000,
        min = 100,
        max = 600000,
        display = "Timeout (ms)",
        desc = "bound on each confirmation and on each burst of an interrogation"
    )]
    pub timeout_ms: u32,
    #[param(
        default = false,
        display = "TLS",
        desc = "IEC 62351-3: the connection is TLS 1.2 or 1.3 (the port is often 19998)",
        dest
    )]
    pub tls: bool,
    #[param(
        default = "",
        display = "CA certificates (PEM)",
        editor = "textarea",
        desc = "with TLS: the station's certificate must be signed by one of these",
        dest
    )]
    pub ca_pem: String,
    #[param(
        default = "",
        display = "Server name",
        desc = "with TLS: the name checked in the station's certificate; empty: the host",
        dest
    )]
    pub server_name: String,
    #[param(
        default = "",
        display = "Certificate (PEM)",
        editor = "textarea",
        desc = "with TLS: this side's certificate, which IEC 62351-3 asks for; with key_pem"
    )]
    pub cert_pem: String,
}

/// A connection to a controlled station: the fields, checked together.
#[derive(Debug, Clone, PartialEq)]
pub struct TcpClient {
    pub p: ClientParams,
    pub key: tls::Key,
    /// `backup_hosts` parsed.
    pub backups: Vec<group::Addr>,
}

impl TcpClient {
    /// How long an open takes at most: `t0` to connect (and again for the
    /// TLS handshake), then `t1` for the STARTDT con of each address tried.
    fn open_bound(&self) -> Duration {
        let t0 = Duration::from_secs_f64(self.p.t0_s);
        // a standby is given up a moment after t1 (`group::Group::begin`)
        let start = Duration::from_secs_f64(self.p.t1_s) + Duration::from_millis(200);
        let addrs = u32::try_from(self.backups.len() + 1).unwrap_or(u32::MAX);
        t0 * if self.p.tls { 2 } else { 1 } + start * addrs
    }

    /// The TLS of the connection, with the name checked; `None` without
    /// TLS.
    fn tls(
        &self,
    ) -> wyrm_link_sdk::Result<
        Option<(
            Arc<rustls::ClientConfig>,
            Option<rustls_pki_types::ServerName<'static>>,
        )>,
    > {
        if !self.p.tls {
            if !self.p.cert_pem.trim().is_empty() || !self.key.is_empty() {
                return Err(LinkError::invalid_parameter(
                    "cert_pem and key_pem need tls",
                ));
            }
            return Ok(None);
        }
        let config = tls::client_config(&self.p.ca_pem, &self.p.cert_pem, &self.key)?;
        // every host of the group is checked by its own name unless
        // server_name names one for all
        let name = match self.p.server_name.trim() {
            "" => {
                tls::server_name(&self.p.host)?;
                for b in &self.backups {
                    tls::server_name(&b.host)?;
                }
                None
            }
            name => Some(tls::server_name(name)?),
        };
        Ok(Some((config, name)))
    }
}

impl Params for TcpClient {
    fn schema() -> Vec<ParamSpec> {
        tls::with_key(ClientParams::schema())
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let p = ClientParams::from_map(m)?;
        windows(p.w, p.k, p.t2_s, p.t1_s)?;
        let backups = group::parse_backups(&p.backup_hosts, p.port)?;
        let c = TcpClient {
            key: tls::Key::of(m)?,
            backups,
            p,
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

/// The fields of a controlled station that WYRM serves (ADR 0064 part 2).
#[derive(Debug, Clone, PartialEq, Params)]
pub struct ServerParams {
    #[param(
        default = "127.0.0.1",
        display = "Listen host",
        desc = "loopback by default: IEC 104 has no authentication of its own"
    )]
    pub listen_host: String,
    #[param(default = 2404, min = 1, display = "Listen port")]
    pub listen_port: u16,
    #[param(
        default = "",
        display = "Allowed peers",
        placeholder = "10.0.0.0/8, 192.168.1.7",
        desc = "IP addresses or networks; others are closed at once. Empty: any"
    )]
    pub allowed_peers: String,
    #[param(
        default = 1,
        min = 1,
        max = 16,
        display = "Clients at most",
        desc = "another client is closed as soon as it connects"
    )]
    pub max_clients: u8,
    #[param(
        default = "",
        display = "Redundancy groups",
        placeholder = "10.0.0.1, 10.0.0.2; 10.0.1.0/24; *",
        desc = "IEC 104 edition 2: groups separated by ;, each the addresses or networks of one \
                controlling station's connections, or * for any other client; one connection \
                per group is started, spontaneous data waits while none is. Empty: every \
                client is independent"
    )]
    pub redundancy_groups: String,
    #[param(
        default = 10000,
        min = 1,
        max = 100000,
        display = "Group buffer",
        desc = "spontaneous data a redundancy group keeps while no connection of it is started; \
                the oldest is dropped beyond it"
    )]
    pub group_buffer: u32,
    #[param(
        default = 12,
        min = 1,
        max = 32767,
        display = "k",
        desc = "sent I-frames waiting for acknowledgement at most"
    )]
    pub k: u16,
    #[param(
        default = 8,
        min = 1,
        max = 32767,
        display = "w",
        desc = "received I-frames acknowledged at the latest after this many"
    )]
    pub w: u16,
    #[param(
        default = 15.0,
        min = 1.0,
        max = 255.0,
        display = "t1 (s)",
        desc = "a sent frame must be acknowledged within this"
    )]
    pub t1_s: f64,
    #[param(
        default = 10.0,
        min = 0.1,
        max = 255.0,
        display = "t2 (s)",
        desc = "received frames are acknowledged within this (less than t1)"
    )]
    pub t2_s: f64,
    #[param(
        default = 20.0,
        min = 1.0,
        max = 172800.0,
        display = "t3 (s)",
        desc = "a test frame after this long without a frame"
    )]
    pub t3_s: f64,
    #[param(
        default = 10000,
        min = 100,
        max = 600000,
        display = "Timeout (ms)",
        desc = "bound on each write to a client"
    )]
    pub timeout_ms: u32,
    #[param(
        default = false,
        display = "TLS",
        desc = "IEC 62351-3: clients connect over TLS 1.2 or 1.3 (the port is often 19998)"
    )]
    pub tls: bool,
    #[param(
        default = "",
        display = "Certificate (PEM)",
        editor = "textarea",
        desc = "with TLS: the station's certificate (and its chain); with key_pem"
    )]
    pub cert_pem: String,
    #[param(
        default = "",
        display = "Client CA certificates (PEM)",
        editor = "textarea",
        desc = "with TLS: only clients whose certificate one of these signed; empty: any client"
    )]
    pub client_ca_pem: String,
}

/// A controlled station: the fields, checked together, and the networks
/// `allowed_peers` parses to.
#[derive(Debug, Clone, PartialEq)]
pub struct TcpServer {
    pub p: ServerParams,
    pub allowed: Vec<net::Net>,
    pub groups: Vec<net::GroupDef>,
    pub key: tls::Key,
}

impl TcpServer {
    /// The TLS clients connect with; `None` without TLS.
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

impl Params for TcpServer {
    fn schema() -> Vec<ParamSpec> {
        tls::with_key(ServerParams::schema())
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let p = ServerParams::from_map(m)?;
        windows(p.w, p.k, p.t2_s, p.t1_s)?;
        let allowed = net::parse_allowed(&p.allowed_peers)
            .map_err(|e| LinkError::invalid_parameter(format!("allowed_peers: {e}")))?;
        let groups = net::parse_groups(&p.redundancy_groups)
            .map_err(|e| LinkError::invalid_parameter(format!("redundancy_groups: {e}")))?;
        let s = TcpServer {
            p,
            allowed,
            groups,
            key: tls::Key::of(m)?,
        };
        s.tls()?;
        Ok(s)
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        let mut m = self.p.to_map();
        m.insert(tls::KEY.into(), self.key.value());
        m
    }
}

/// `w ≤ k` and `t2 < t1`.
fn windows(w: u16, k: u16, t2_s: f64, t1_s: f64) -> wyrm_link_sdk::Result<()> {
    if w > k {
        return Err(LinkError::invalid_parameter(format!(
            "w ({w}) is more than k ({k})"
        )));
    }
    if t2_s >= t1_s {
        return Err(LinkError::invalid_parameter(format!(
            "t2 ({t2_s} s) is not less than t1 ({t1_s} s)"
        )));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Parity {
    None,
    Odd,
    Even,
}

/// The link transmission procedure of IEC 101.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum LinkMode {
    /// This side polls the stations (multi-drop lines).
    Unbalanced,
    /// Both sides send when they have data (point to point).
    Balanced,
}

/// The fields of an IEC 60870-5-101 line (ADR 0064 amendment 2026-12-16).
#[derive(Debug, Clone, PartialEq, Params)]
pub struct Serial101Params {
    #[param(
        display = "Serial port",
        placeholder = "/dev/ttyUSB0",
        desc = "a serial device, or tcp://host:port of a terminal server (ser2net raw)",
        dest
    )]
    pub serial_port: String,
    #[param(default = 9600, min = 300, max = 1000000, display = "Baud rate")]
    pub baud: u32,
    #[param(default = 8, min = 7, max = 8, display = "Data bits")]
    pub data_bits: u8,
    #[param(
        enum,
        default = "even",
        display = "Parity",
        desc = "FT1.2 asks for even parity"
    )]
    pub parity: Parity,
    #[param(default = 1, min = 1, max = 2, display = "Stop bits")]
    pub stop_bits: u8,
    #[param(enum, default = "unbalanced", display = "Link mode")]
    pub link_mode: LinkMode,
    #[param(
        default = 1,
        min = 0,
        max = 2,
        display = "Link address size",
        desc = "octets of the link address; 0: none (balanced only)"
    )]
    pub link_address_size: u8,
    #[param(
        default = 1,
        min = 1,
        max = 2,
        display = "COT size",
        desc = "octets of the cause of transmission (2: with the originator address)"
    )]
    pub cot_size: u8,
    #[param(default = 1, min = 1, max = 2, display = "Common address size")]
    pub ca_size: u8,
    #[param(default = 2, min = 1, max = 3, display = "IOA size")]
    pub ioa_size: u8,
    #[param(
        default = 0,
        min = 0,
        max = 255,
        display = "Originator address",
        desc = "with a COT of 2 octets; 0: none"
    )]
    pub originator: u8,
    #[param(
        default = 1000,
        min = 20,
        max = 60000,
        display = "Link timeout (ms)",
        desc = "a frame waits this long for its answer"
    )]
    pub link_timeout_ms: u32,
    #[param(
        default = 2,
        min = 0,
        max = 10,
        display = "Retries",
        desc = "a frame not answered is sent again this many times"
    )]
    pub retries: u8,
    #[param(
        default = 1000,
        min = 10,
        max = 3600000,
        display = "Poll (ms)",
        desc = "unbalanced: each station is asked for class 2 data this often; balanced: a \
                link test after this long without a frame"
    )]
    pub poll_ms: u32,
    #[param(
        default = 10000,
        min = 100,
        max = 600000,
        display = "Timeout (ms)",
        desc = "bound on each confirmation and on each burst of an interrogation"
    )]
    pub timeout_ms: u32,
}

/// An IEC 101 line: the fields, checked together.
#[derive(Debug, Clone, PartialEq)]
pub struct Serial101 {
    pub p: Serial101Params,
}

impl Params for Serial101 {
    fn schema() -> Vec<ParamSpec> {
        Serial101Params::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let p = Serial101Params::from_map(m)?;
        if p.link_address_size == 0 && p.link_mode == LinkMode::Unbalanced {
            return Err(LinkError::invalid_parameter(
                "link_address_size: an unbalanced line addresses its stations (1 or 2)",
            ));
        }
        if p.originator != 0 && p.cot_size < 2 {
            return Err(LinkError::invalid_parameter(
                "originator: needs a COT of 2 octets",
            ));
        }
        if p.serial_port.trim().is_empty() {
            return Err(LinkError::invalid_parameter("serial_port is empty"));
        }
        if let Some(rest) = tcp_target(&p.serial_port) {
            if group::parse_backups(rest, 0)
                .ok()
                .filter(|a| a.len() == 1)
                .is_none()
            {
                return Err(LinkError::invalid_parameter(
                    "serial_port: tcp://host:port with a port",
                ));
            }
        }
        Ok(Serial101 { p })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.p.to_map()
    }
}

/// The `host:port` of a `serial_port` written `tcp://host:port` (a
/// terminal server); `None`: a serial device.
fn tcp_target(port: &str) -> Option<&str> {
    wyrm_core::weburl::split_scheme(port.trim())
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("tcp"))
        .map(|(_, rest)| rest.trim_end_matches('/'))
}

impl Serial101 {
    fn sizes(&self) -> asdu::Sizes {
        asdu::Sizes {
            cot: self.p.cot_size,
            ca: self.p.ca_size,
            ioa: self.p.ioa_size,
        }
    }

    fn cfg(&self) -> link101::Cfg {
        link101::Cfg {
            mode: match self.p.link_mode {
                LinkMode::Unbalanced => link101::Mode::Unbalanced,
                LinkMode::Balanced => link101::Mode::Balanced,
            },
            addr_size: self.p.link_address_size,
            sizes: self.sizes(),
            originator: self.p.originator,
            link_timeout: Duration::from_millis(self.p.link_timeout_ms.into()),
            retries: self.p.retries,
            poll: Duration::from_millis(self.p.poll_ms.into()),
            timeout: Duration::from_millis(self.p.timeout_ms.into()),
        }
    }

    /// The serial port, or the TCP connection of `tcp://host:port`.
    async fn open(&self) -> Result<Box<dyn channel::Io>, DriverError> {
        let port = self.p.serial_port.trim();
        if let Some(rest) = tcp_target(port) {
            let addr = group::parse_backups(rest, 0)
                .ok()
                .and_then(|a| a.into_iter().next())
                .ok_or_else(|| DriverError::Transport(format!("{port}: no host:port")))?;
            let dial = Duration::from_millis(self.p.timeout_ms.into());
            let stream = tokio::time::timeout(
                dial,
                tokio::net::TcpStream::connect((addr.host.as_str(), addr.port)),
            )
            .await
            .map_err(|_elapsed| DriverError::Transport(format!("{port}: connect timed out")))?
            .map_err(|e| DriverError::Transport(format!("{port}: {e}")))?;
            if let Err(e) = stream.set_nodelay(true) {
                tracing::debug!("nodelay: {e}");
            }
            return Ok(Box::new(stream));
        }
        use tokio_serial::{DataBits, StopBits};
        let builder = tokio_serial::new(port, self.p.baud)
            .data_bits(if self.p.data_bits == 7 {
                DataBits::Seven
            } else {
                DataBits::Eight
            })
            .stop_bits(if self.p.stop_bits == 2 {
                StopBits::Two
            } else {
                StopBits::One
            })
            .parity(match self.p.parity {
                Parity::None => tokio_serial::Parity::None,
                Parity::Odd => tokio_serial::Parity::Odd,
                Parity::Even => tokio_serial::Parity::Even,
            });
        let s = tokio_serial::SerialStream::open(&builder)
            .map_err(|e| DriverError::Transport(format!("{port}: {e}")))?;
        Ok(Box::new(s))
    }
}

/// A connection: to a controlled station, or WYRM as one (ADR 0024
/// server kind), or an IEC 101 line. A tree without `kind` is a
/// `tcp_client`.
#[derive(Debug, Clone, PartialEq, Params)]
pub enum Conn {
    #[param(name = "tcp_client", display = "TCP client")]
    TcpClient(TcpClient),
    #[param(name = "tcp_server", display = "TCP server (controlled station)")]
    TcpServer(TcpServer),
    #[param(name = "serial_101", display = "IEC 101 serial line")]
    Serial101(Serial101),
}

impl Conn {
    fn timeout(&self) -> Duration {
        let ms = match self {
            Conn::TcpClient(c) => c.p.timeout_ms,
            Conn::TcpServer(s) => s.p.timeout_ms,
            Conn::Serial101(s) => s.p.timeout_ms,
        };
        Duration::from_millis(ms.into())
    }

    fn cfg(&self, c: &ClientParams) -> channel::Cfg {
        channel::Cfg {
            originator: c.originator,
            k: c.k,
            w: c.w,
            t1: Duration::from_secs_f64(c.t1_s),
            t2: Duration::from_secs_f64(c.t2_s),
            t3: Duration::from_secs_f64(c.t3_s),
            timeout: self.timeout(),
        }
    }

    fn server_cfg(&self, s: &TcpServer) -> Result<server::Cfg, DriverError> {
        Ok(server::Cfg {
            tls: s.tls().map_err(|e| DriverError::Transport(e.to_string()))?,
            client_auth: !s.p.client_ca_pem.trim().is_empty(),
            listen_host: s.p.listen_host.clone(),
            listen_port: s.p.listen_port,
            allowed: s.allowed.clone(),
            max_clients: usize::from(s.p.max_clients),
            groups: s.groups.clone(),
            group_buffer: usize::try_from(s.p.group_buffer).unwrap_or(usize::MAX),
            session: session::Cfg {
                k: s.p.k,
                w: s.p.w,
                t1: Duration::from_secs_f64(s.p.t1_s),
                t2: Duration::from_secs_f64(s.p.t2_s),
                t3: Duration::from_secs_f64(s.p.t3_s),
                timeout: self.timeout(),
            },
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum ClockSync {
    None,
    /// Once per connection, before the first interrogation.
    OnStart,
    /// At the start and every `clock_s`.
    Every,
}

/// The fields of a station.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct DevParams {
    #[param(default = 1, min = 1, max = 65534, display = "Common address")]
    pub common_address: u16,
    #[param(
        default = 900.0,
        min = 0.0,
        max = 86400.0,
        display = "General interrogation (s)",
        desc = "a station interrogation this often; 0: only at the start of each connection"
    )]
    pub gi_s: f64,
    #[param(
        default = 0.0,
        min = 0.0,
        max = 86400.0,
        display = "Counter interrogation (s)",
        desc = "a counter interrogation this often; 0: none"
    )]
    pub ci_s: f64,
    #[param(enum, default = "none", display = "Clock sync")]
    pub clock_sync: ClockSync,
    #[param(
        default = 3600.0,
        min = 1.0,
        max = 86400.0,
        display = "Clock sync rate (s)"
    )]
    pub clock_s: f64,
    #[param(
        default = 0,
        min = 0,
        max = 65535,
        display = "Link address",
        desc = "serial_101: the station's link address; 0: its common address"
    )]
    pub link_address: u16,
    #[param(default = true, display = "Select before execute")]
    pub select_before_execute: bool,
    #[param(
        default = false,
        display = "Time tags",
        desc = "a client sends commands with a CP56 time tag (types 58-64); a server sends \
                spontaneous values with one (types 30-37)"
    )]
    pub time_tags: bool,
}

/// A station.
#[derive(Debug, Clone, PartialEq)]
pub struct Dev {
    pub p: DevParams,
}

impl Params for Dev {
    fn schema() -> Vec<ParamSpec> {
        DevParams::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let p = DevParams::from_map(m)?;
        if p.common_address > MAX_CA {
            return Err(LinkError::invalid_parameter(
                "common_address: 65535 is broadcast",
            ));
        }
        Ok(Dev { p })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.p.to_map()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Qualifier {
    /// QU 0: as the station is set up.
    Default,
    ShortPulse,
    LongPulse,
    Persistent,
}

impl Qualifier {
    fn qu(self) -> u8 {
        match self {
            Qualifier::Default => 0,
            Qualifier::ShortPulse => 1,
            Qualifier::LongPulse => 2,
            Qualifier::Persistent => 3,
        }
    }
}

/// The fields of a point.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct PointParams {
    #[param(name = "type", enum, default = "single", display = "Type")]
    pub ty: PointType,
    #[param(
        min = 1,
        max = 16777215,
        display = "IOA",
        desc = "information object address"
    )]
    pub ioa: u32,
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
    #[param(default = false, display = "Writable", desc = "command points only")]
    pub writable: bool,
    #[param(
        enum,
        default = "default",
        display = "Qualifier",
        desc = "QU of single, double and regulating step commands"
    )]
    pub qualifier: Qualifier,
    #[param(
        default = 0,
        min = 0,
        max = 16777215,
        display = "Feedback IOA",
        desc = "a command point shows the monitored value of this IOA; 0: the last value \
                the station confirmed"
    )]
    pub feedback_ioa: u32,
    #[param(
        default = false,
        display = "Writable by client",
        desc = "tcp_server: a client's commands set this command point"
    )]
    pub writable_by_master: bool,
}

/// A point: the fields, checked together.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub p: PointParams,
}

impl Params for Point {
    fn schema() -> Vec<ParamSpec> {
        PointParams::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let p = PointParams::from_map(m)?;
        if p.ioa == 0 {
            return Err(LinkError::invalid_parameter("ioa: 0 is no object"));
        }
        if p.ty.command().is_none() && p.feedback_ioa != 0 {
            return Err(LinkError::invalid_parameter(
                "feedback_ioa: command points only",
            ));
        }
        if p.ty.command().is_none() && p.writable_by_master {
            return Err(LinkError::invalid_parameter(
                "writable_by_master: a client commands command points only",
            ));
        }
        Ok(Point { p })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.p.to_map()
    }
}

impl Point {
    fn writes(&self) -> bool {
        self.p.writable && self.p.ty.command().is_some()
    }
}

/// The points of one `(device, poll period)` group.
pub struct Plan {
    points: Vec<(PointId, Point)>,
}

/// Aborts a task when dropped: the transport's task ends with it.
pub(crate) struct Task(pub(crate) tokio::task::JoinHandle<()>);

impl Drop for Task {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// An open connection to a controlled station: the one in data transfer
/// and, with `backup_hosts`, its redundancy group.
pub struct ClientTransport {
    active: group::Active,
    group: Option<group::Group>,
    /// Outcomes of connections no longer active, and switchovers.
    outcomes: Vec<Outcome>,
}

/// The open connection as the driver holds it.
pub enum Transport {
    Client(ClientTransport),
    Server(server::Server),
}

/// One station on its connection.
#[derive(Clone)]
struct Station {
    chan: Chan,
    ca: u16,
    shared: Arc<Shared>,
}

impl Transport {
    async fn switch_over(&mut self) -> Result<(), DriverError> {
        match self {
            Transport::Client(c) => c.switch_over().await,
            Transport::Server(_) => Ok(()),
        }
    }

    fn station(&self, dev: &Dev) -> Result<Station, DriverError> {
        match self {
            Transport::Client(c) => c.station(dev),
            Transport::Server(_) => Err(DriverError::Device(
                "a controlled station served is not polled".into(),
            )),
        }
    }
}

impl ClientTransport {
    fn station(&self, dev: &Dev) -> Result<Station, DriverError> {
        let ca = dev.p.common_address;
        let mut st = self.active.shared.lock();
        if let Some(why) = &st.dead {
            return Err(DriverError::Transport(why.to_string()));
        }
        st.station(ca);
        let link = match dev.p.link_address {
            0 => ca,
            l => l,
        };
        st.links.insert(ca, link);
        Ok(Station {
            chan: self.active.chan.clone(),
            ca,
            shared: self.active.shared.clone(),
        })
    }

    /// With a redundancy group, a standby takes over from an active
    /// connection that ended: the stations' images move to it and are
    /// interrogated again. Without one, or with no standby up, the
    /// connection fails.
    async fn switch_over(&mut self) -> Result<(), DriverError> {
        let Some(group) = &self.group else {
            return Ok(());
        };
        let why = match &self.active.shared.lock().dead {
            None => return Ok(()),
            Some(why) => why.to_string(),
        };
        let next = group
            .promote(Duration::ZERO)
            .await
            .map_err(|e| DriverError::Transport(format!("{why}; {e}")))?;
        info!(from = %self.active.addr, to = %next.addr, "switchover: {why}");
        let old = std::mem::replace(&mut self.active, next);
        let mut was = old.shared.lock();
        self.outcomes.extend(was.take_outcomes());
        self.outcomes.push(Outcome::Count(group::SWITCHOVERS));
        let mut now = self.active.shared.lock();
        now.wanted = std::mem::take(&mut was.wanted);
        now.stations = std::mem::take(&mut was.stations);
        for s in now.stations.values_mut() {
            s.gi_at = None;
            s.ci_at = None;
        }
        Ok(())
    }
}

/// The element of a system request without a value.
fn system(ty: TypeId, ca: u16, ioa: u32, element: Element, time: Option<Cp56>) -> Asdu {
    Asdu::single(
        ty,
        Cot::new(Cause::Activation, 0),
        ca,
        Object { ioa, element, time },
    )
}

fn now_cp56() -> Result<Cp56, DriverError> {
    Cp56::from_unix_ms(wyrm_core::clock::now_ms())
        .map_err(|e| DriverError::Device(format!("the host's clock: {e}")))
}

impl Station {
    fn error(&self, e: ChanError) -> DriverError {
        match e {
            ChanError::Closed(why) => DriverError::Transport(why.to_string()),
            e @ (ChanError::Timeout { .. }
            | ChanError::Full
            | ChanError::TooMany { .. }
            | ChanError::Refused { .. }
            | ChanError::Link { .. }) => DriverError::Device(e.to_string()),
        }
    }

    async fn request(&self, asdu: Asdu, want: Want, keep: Keep) -> Result<Answer, DriverError> {
        self.chan
            .request(asdu, want, keep)
            .await
            .map_err(|e| self.error(e))
    }

    /// A command: a refusal is the point's error.
    async fn command(&self, asdu: Asdu) -> Result<Answer, DriverError> {
        match self.chan.request(asdu, Want::Con, Keep::Nothing).await {
            Err(e @ ChanError::Refused { .. }) => Err(DriverError::Point(e.to_string())),
            r => r.map_err(|e| self.error(e)),
        }
    }

    fn with<T>(&self, f: impl FnOnce(&mut channel::Station) -> T) -> T {
        let mut st = self.shared.lock();
        f(st.station(self.ca))
    }

    /// A general interrogation (QOI 20, or 20 + `group`).
    async fn interrogate(&self, group: Option<u8>, keep: Keep) -> Result<Answer, DriverError> {
        let qoi = 20 + group.unwrap_or(0);
        let a = self
            .request(
                system(
                    TypeId::CIcNa1,
                    self.ca,
                    0,
                    Element::Interrogation { qoi },
                    None,
                ),
                Want::ConTerm,
                keep,
            )
            .await?;
        if group.is_none() {
            let now = Instant::now();
            self.with(|s| {
                s.gi_at = Some(now);
                s.restarted = false;
            });
        }
        Ok(a)
    }

    /// A counter interrogation (request, no freeze; QCC RQT 5 or `group`).
    async fn count(&self, group: Option<u8>, keep: Keep) -> Result<Answer, DriverError> {
        let qcc = group.unwrap_or(5);
        let a = self
            .request(
                system(
                    TypeId::CCiNa1,
                    self.ca,
                    0,
                    Element::CounterInterrogation { qcc },
                    None,
                ),
                Want::ConTerm,
                keep,
            )
            .await?;
        let now = Instant::now();
        self.with(|s| s.ci_at = Some(now));
        Ok(a)
    }

    async fn clock_sync(&self) -> Result<Cp56, DriverError> {
        let t = now_cp56()?;
        self.request(
            system(TypeId::CCsNa1, self.ca, 0, Element::ClockSync, Some(t)),
            Want::Con,
            Keep::Nothing,
        )
        .await?;
        let now = Instant::now();
        self.with(|s| s.clock_at = Some(now));
        Ok(t)
    }

    /// Send what is due: the clock, the interrogations. An IEC 101
    /// station whose link does not answer fails at once.
    async fn refresh(&self, dev: &Dev) -> Result<(), DriverError> {
        if let Some(why) = self.with(|s| s.link_down.clone()) {
            return Err(DriverError::Device(why));
        }
        let now = Instant::now();
        let secs = Duration::from_secs_f64;
        let (clock, gi, ci) = self.with(|s| {
            let clock = match dev.p.clock_sync {
                ClockSync::None => false,
                ClockSync::OnStart => s.clock_at.is_none(),
                ClockSync::Every => s.clock_at.is_none_or(|at| now >= at + secs(dev.p.clock_s)),
            };
            let gi = s.restarted
                || s.gi_at
                    .is_none_or(|at| dev.p.gi_s > 0.0 && now >= at + secs(dev.p.gi_s));
            let ci = dev.p.ci_s > 0.0 && s.ci_at.is_none_or(|at| now >= at + secs(dev.p.ci_s));
            (clock, gi, ci)
        });
        if clock {
            self.clock_sync().await?;
        }
        if gi {
            self.interrogate(None, Keep::Nothing).await?;
        }
        if ci {
            self.count(None, Keep::Nothing).await?;
        }
        Ok(())
    }
}

/// `raw × scale + offset`, or the raw value where neither changes it.
pub(crate) fn scaled(p: &PointParams, raw: Raw) -> Value {
    let plain = p.scale == 1.0 && p.offset == 0.0;
    match raw {
        Raw::Bool(b) => Value::Bool(b),
        Raw::Double(d) => Value::UInt(u64::from(d.bits())),
        Raw::Int(i) if plain => Value::Int(i),
        Raw::Bits(b) if plain => Value::UInt(u64::from(b)),
        raw => Value::Float(raw.number() * p.scale + p.offset),
    }
}

/// The value a monitored sample shows on a point of type `ty`.
fn sample_value(p: &PointParams, s: &points::Sample) -> Result<Value, DriverError> {
    if s.q.bad() {
        return Err(DriverError::Point(format!("flags {}", s.q.text())));
    }
    Ok(match (p.ty, s.raw) {
        // a double point's feedback of a double command: on/off as a bool
        (PointType::DoubleCommand, Raw::Double(d)) => match d {
            Double::On => Value::Bool(true),
            Double::Off => Value::Bool(false),
            other => {
                return Err(DriverError::Point(format!(
                    "feedback {} is {}",
                    p.feedback_ioa,
                    other.name()
                )))
            }
        },
        (PointType::SingleCommand, raw) => Value::Bool(raw.number() != 0.0),
        (PointType::RegulatingStep, raw) => scaled(p, raw),
        (_, raw) => scaled(p, raw),
    })
}

/// What the image says of one point. `None`: nothing yet.
fn from_image(
    s: &channel::Station,
    p: &PointParams,
    interrogated: bool,
) -> Option<Result<Value, DriverError>> {
    let missing = |what: String| {
        interrogated.then(|| Err(DriverError::Point(format!("the station reports no {what}"))))
    };
    match p.ty.family() {
        Some(f) => match s.image.get(&(f, p.ioa)) {
            Some(sample) => Some(sample_value(p, sample)),
            None => missing(format!("{} {}", p.ty.name().replace('_', " "), p.ioa)),
        },
        None if p.feedback_ioa != 0 => {
            let found =
                p.ty.feedback()
                    .iter()
                    .find_map(|f| s.image.get(&(*f, p.feedback_ioa)));
            match found {
                Some(sample) => Some(sample_value(p, sample)),
                None => missing(format!("feedback object {}", p.feedback_ioa)),
            }
        }
        None => s.confirmed.get(&p.ioa).cloned().map(Ok),
    }
}

/// The element a value set on a command point makes, and the value the
/// point shows once the station confirmed it.
fn command_for(p: &PointParams, v: &Value, select: bool) -> Result<(Element, Value), DriverError> {
    let qu = p.qualifier.qu();
    let on = || state(v).ok_or_else(|| DriverError::Point("expected true or false".into()));
    let raw = || -> Result<f64, DriverError> {
        let x = number(v).ok_or_else(|| DriverError::Point("expected a number".into()))?;
        if p.scale == 0.0 {
            return Err(DriverError::Point(
                "scale 0: no raw value gives this".into(),
            ));
        }
        Ok((x - p.offset) / p.scale)
    };
    let out_of = |raw: f64| DriverError::Point(format!("{raw} is out of the type's range"));
    let int16 = |raw: f64| -> Result<i16, DriverError> {
        let whole = wyrm_core::value::whole(raw.round())
            .map_err(|e| DriverError::Point(format!("{raw}: {e}")))?;
        i16::try_from(whole).map_err(|_e| out_of(raw))
    };
    Ok(match p.ty {
        PointType::SingleCommand => {
            let on = on()?;
            (Element::SingleCmd { on, qu, select }, Value::Bool(on))
        }
        PointType::DoubleCommand => {
            let on = on()?;
            let state = if on { Double::On } else { Double::Off };
            (Element::DoubleCmd { state, qu, select }, Value::Bool(on))
        }
        PointType::RegulatingStep => {
            let on = on()?;
            let state = if on { Double::On } else { Double::Off };
            (Element::StepCmd { state, qu, select }, Value::Bool(on))
        }
        PointType::SetpointNormalized => {
            let r = raw()?;
            if !(-1.0..1.0).contains(&r) {
                return Err(out_of(r));
            }
            let raw = int16(r * 32768.0)?;
            (Element::SetNormalized { raw, ql: 0, select }, v.clone())
        }
        PointType::SetpointScaled => {
            let raw = int16(raw()?)?;
            (Element::SetScaled { raw, ql: 0, select }, v.clone())
        }
        PointType::SetpointFloat => {
            let r = raw()?;
            let value = decode::single(r).ok_or_else(|| out_of(r))?;
            (
                Element::SetFloat {
                    value,
                    ql: 0,
                    select,
                },
                v.clone(),
            )
        }
        PointType::BitstringCommand => {
            let r = raw()?;
            let whole =
                wyrm_core::value::whole(r).map_err(|e| DriverError::Point(format!("{r}: {e}")))?;
            let bits = u32::try_from(whole).map_err(|_e| out_of(r))?;
            (Element::BitsCmd { bits }, v.clone())
        }
        _ => return Err(DriverError::Point("point is read-only".into())),
    })
}

fn row<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Map(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

/// A driver error as the answer of an action.
fn action_error(e: DriverError) -> LinkError {
    match e {
        DriverError::Transport(m) => LinkError::new(Status::Disconnected, m),
        DriverError::Device(m) => LinkError::timeout(m),
        DriverError::Point(m) => LinkError::new(Status::InvalidMessage, m),
    }
}

/// Counts of the process objects an answer brought, by ASDU type.
fn tally(a: &Answer) -> Value {
    let mut by: BTreeMap<String, u64> = BTreeMap::new();
    for (ty, _) in &a.objects {
        *by.entry(ty.name().to_owned()).or_insert(0) += 1;
    }
    Value::Map(by.into_iter().map(|(k, n)| (k, Value::UInt(n))).collect())
}

// ---------------------------------------------------------------- actions

/// `read_register_book`.
#[derive(Args)]
struct ReadBook {
    #[param(
        display = "Read again",
        default = true,
        desc = "Interrogate the station now; off: answer the book read last, if there is one."
    )]
    refresh: bool,
    #[param(
        display = "Counters",
        default = false,
        desc = "Also a counter interrogation (integrated totals)."
    )]
    counters: bool,
}

/// `create_from_book`.
#[derive(Args)]
struct CreateFromBook {
    #[param(
        display = "Select",
        default = String::from("*"),
        desc = "Row ids, comma-separated; each may end in * (flt_*). * is every row."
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
        desc = "Interrogate the station first even when a book was read."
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

/// `general_interrogation`.
#[derive(Args)]
struct GiArgs {
    #[param(
        display = "Group",
        min = 1,
        max = 16,
        desc = "1-16: a group interrogation; empty: the station interrogation"
    )]
    group: Option<u8>,
}

/// `counter_interrogation`.
#[derive(Args)]
struct CiArgs {
    #[param(
        display = "Group",
        min = 1,
        max = 4,
        desc = "1-4: a group of counters; empty: all"
    )]
    group: Option<u8>,
}

/// `read_object`.
#[derive(Args)]
struct ReadArgs {
    #[param(display = "IOA", min = 1, max = 16777215)]
    ioa: u32,
}

/// The rows of the book: read now, or the one kept.
async fn book_rows(
    st: &Station,
    refresh: bool,
    counters: bool,
) -> Result<Arc<[book::Row]>, DriverError> {
    if !refresh {
        if let Some(rows) = st.with(|s| s.book.clone()) {
            return Ok(rows);
        }
    }
    let mut a = st.interrogate(None, Keep::Items).await?;
    if counters {
        let c = st.count(None, Keep::Items).await?;
        a.objects.extend(c.objects);
    }
    let rows: Arc<[book::Row]> = book::rows(&a.objects).into();
    st.with(|s| s.book = Some(rows.clone()));
    Ok(rows)
}

async fn read_register_book(st: Station, args: Value) -> Result<Value, LinkError> {
    let a = ReadBook::decode(args)?;
    let rows = book_rows(&st, a.refresh, a.counters)
        .await
        .map_err(action_error)?;
    Ok(book::table(&rows))
}

async fn create_from_book(st: Station, args: Value) -> Result<Value, LinkError> {
    let a = CreateFromBook::decode(args)?;
    let rows = book_rows(&st, a.refresh, false)
        .await
        .map_err(action_error)?;
    let (picked, unmatched) =
        book::select(&rows, &a.select).map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
    let points = picked
        .iter()
        .map(|r| {
            (
                r.id(),
                Value::Map(book::point_params(r.family, r.ioa, a.poll_s)),
            )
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

async fn general_interrogation(st: Station, args: Value) -> Result<Value, LinkError> {
    let a = GiArgs::decode(args)?;
    let answer = st
        .interrogate(a.group, Keep::Items)
        .await
        .map_err(action_error)?;
    Ok(row([
        (
            "objects",
            Value::UInt(u64::try_from(answer.objects.len()).unwrap_or(u64::MAX)),
        ),
        ("counts", tally(&answer)),
    ]))
}

async fn counter_interrogation(st: Station, args: Value) -> Result<Value, LinkError> {
    let a = CiArgs::decode(args)?;
    let answer = st.count(a.group, Keep::Items).await.map_err(action_error)?;
    Ok(row([
        (
            "objects",
            Value::UInt(u64::try_from(answer.objects.len()).unwrap_or(u64::MAX)),
        ),
        ("counts", tally(&answer)),
    ]))
}

async fn read_object(st: Station, args: Value) -> Result<Value, LinkError> {
    let a = ReadArgs::decode(args)?;
    let asdu = Asdu::single(
        TypeId::CRdNa1,
        Cot::new(Cause::Request, 0),
        st.ca,
        Object {
            ioa: a.ioa,
            element: Element::Read,
            time: None,
        },
    );
    let answer = st
        .request(asdu, Want::Read, Keep::Items)
        .await
        .map_err(action_error)?;
    let rows = book::rows(&answer.objects);
    let found = rows
        .iter()
        .find(|r| r.ioa == a.ioa)
        .ok_or_else(|| LinkError::internal("the answer has no such object"))?;
    Ok(found.to_value())
}

async fn clock_sync(st: Station, args: Value) -> Result<Value, LinkError> {
    <()>::decode(args)?;
    let t = st.clock_sync().await.map_err(action_error)?;
    let ms = t
        .to_unix_ms()
        .map_err(|e| LinkError::internal(e.to_string()))?;
    Ok(row([("time_ms", Value::UInt(ms))]))
}

async fn reset_process(st: Station, args: Value) -> Result<Value, LinkError> {
    <()>::decode(args)?;
    st.request(
        system(
            TypeId::CRpNa1,
            st.ca,
            0,
            Element::ResetProcess { qrp: 1 },
            None,
        ),
        Want::Con,
        Keep::Nothing,
    )
    .await
    .map_err(action_error)?;
    Ok(row([("confirmed", Value::Bool(true))]))
}

fn refused(e: LinkError) -> Later {
    Box::pin(std::future::ready(Err(e)))
}

/// The connection in data transfer and every address of its group.
fn redundancy(c: &ClientTransport) -> Value {
    let rows = match &c.group {
        Some(g) => g.view().rows(),
        None => vec![row([
            ("address", Value::Str(c.active.addr.clone())),
            ("role", Value::from("active")),
            ("error", Value::Str(String::new())),
        ])],
    };
    row([
        ("active", Value::Str(c.active.addr.clone())),
        ("connections", Value::Array(rows)),
    ])
}

fn device_action(display: &str, level: Perm, ms: u32) -> ActionMeta {
    <()>::action()
        .level(level)
        .display(display)
        .timeout_ms(ms)
        .result(ActionResult::Type(TypeCode::Map))
}

pub struct Iec104Driver;

impl Driver for Iec104Driver {
    const NAME: &'static str = "iec104";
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
        channel::SPONTANEOUS,
        channel::DROPPED,
        group::SWITCHOVERS,
        server::OVERFLOW,
    ];
    /// A poll answers from the image the connection keeps all along.
    const STALE_WHILE_WAITING: bool = false;

    async fn open(conn: &Conn) -> Result<Transport, DriverError> {
        let c = match conn {
            Conn::TcpClient(c) => &c.p,
            Conn::TcpServer(s) => {
                return server::open(conn.server_cfg(s)?)
                    .await
                    .map(Transport::Server)
            }
            Conn::Serial101(s) => {
                let io = s.open().await?;
                let shared = Arc::new(Shared::default());
                let (chan, task) = link101::start(io, s.cfg(), shared.clone());
                return Ok(Transport::Client(ClientTransport {
                    active: group::Active {
                        shared,
                        chan,
                        _task: Task(tokio::spawn(task)),
                        addr: s.p.serial_port.trim().to_owned(),
                    },
                    group: None,
                    outcomes: Vec::new(),
                }));
            }
        };
        let Conn::TcpClient(client) = conn else {
            return Err(DriverError::Transport("not a client".into()));
        };
        let dial = group::Dial {
            t0: Duration::from_secs_f64(c.t0_s),
            cfg: conn.cfg(c),
            tls: client
                .tls()
                .map_err(|e| DriverError::Transport(e.to_string()))?,
        };
        let first = group::Addr {
            host: c.host.trim().to_owned(),
            port: c.port,
        };
        if !client.backups.is_empty() {
            let mut addrs = vec![first];
            addrs.extend(client.backups.iter().cloned());
            let group = group::Group::start(addrs, dial.clone());
            let active = group.promote(dial.t0).await?;
            return Ok(Transport::Client(ClientTransport {
                active,
                group: Some(group),
                outcomes: Vec::new(),
            }));
        }
        let io = group::connect(&first, &dial).await?;
        let shared = Arc::new(Shared::default());
        let (chan, started, task) = channel::start(io, dial.cfg, shared.clone(), None);
        let task = Task(tokio::spawn(task));
        match started.await {
            Ok(Ok(())) => Ok(Transport::Client(ClientTransport {
                active: group::Active {
                    shared,
                    chan,
                    _task: task,
                    addr: first.to_string(),
                },
                group: None,
                outcomes: Vec::new(),
            })),
            Ok(Err(why)) => Err(DriverError::Transport(why.to_string())),
            Err(_gone) => Err(DriverError::Transport("the connection ended".into())),
        }
    }

    /// TESTFR keeps the connection alive; a station has no ping of its
    /// own. The ping sends what is due (a station without points is
    /// interrogated, so it shows whether it answers).
    async fn ping(t: &mut Transport, dev: &Dev) -> Result<(), DriverError> {
        t.switch_over().await?;
        t.station(dev)?.refresh(dev).await
    }

    fn plan(_dev: &Dev, points: &[(PointId, Point)]) -> Plan {
        Plan {
            points: points.to_vec(),
        }
    }

    async fn poll(
        t: &mut Transport,
        dev: &Dev,
        plan: &Plan,
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        let all = |e: DriverError| {
            plan.points
                .iter()
                .map(|(id, _)| (id.clone(), Err(e.clone())))
                .collect()
        };
        if let Err(e) = t.switch_over().await {
            return all(e);
        }
        let st = match t.station(dev) {
            Ok(st) => st,
            Err(e) => return all(e),
        };
        if let Err(e) = st.refresh(dev).await {
            return all(e);
        }
        st.with(|s| {
            let interrogated = s.gi_at.is_some();
            plan.points
                .iter()
                .filter_map(|(id, p)| from_image(s, &p.p, interrogated).map(|r| (id.clone(), r)))
                .collect()
        })
    }

    async fn write(
        t: &mut Transport,
        dev: &Dev,
        id: &str,
        p: &Point,
        v: &Value,
    ) -> Result<(), DriverError> {
        if let Transport::Server(s) = t {
            return s.set(dev.p.common_address, id, &p.p, v);
        }
        if !p.writes() {
            return Err(DriverError::Point("point is read-only".into()));
        }
        let Some(mut ty) = p.p.ty.command() else {
            return Err(DriverError::Point("point is read-only".into()));
        };
        if dev.p.time_tags {
            ty = ty.with_time();
        }
        t.switch_over().await?;
        let st = t.station(dev)?;
        let send = |select: bool| -> Result<(Asdu, Value), DriverError> {
            let (element, shown) = command_for(&p.p, v, select)?;
            let time = if dev.p.time_tags {
                Some(now_cp56()?)
            } else {
                None
            };
            let asdu = Asdu::single(
                ty,
                Cot::new(Cause::Activation, 0),
                st.ca,
                Object {
                    ioa: p.p.ioa,
                    element,
                    time,
                },
            );
            Ok((asdu, shown))
        };
        // a bitstring command has no S/E bit
        if dev.p.select_before_execute && p.p.ty != PointType::BitstringCommand {
            let (asdu, _) = send(true)?;
            st.command(asdu).await?;
        }
        let (asdu, shown) = send(false)?;
        st.command(asdu).await?;
        let ioa = p.p.ioa;
        st.with(|s| s.confirmed.insert(ioa, shown));
        Ok(())
    }

    fn point_meta(p: &Point) -> NodeMeta {
        let mut m = NodeMeta::leaf(p.p.ty.type_code());
        if p.p.ty == PointType::Double {
            m = m.enum_values(Double::ALL.iter().map(|d| d.name()));
        }
        if !p.p.unit.is_empty() {
            m = m.unit(p.p.unit.clone());
        }
        m.writable(if p.writes() {
            Writable::Write
        } else {
            Writable::Never
        })
    }

    fn poll_period(p: &Point) -> Duration {
        Duration::from_secs_f64(p.p.poll_s)
    }

    fn ping_period(_dev: &Dev) -> Option<Duration> {
        Some(PING)
    }

    /// Bounds the open too: the connect and the TLS handshake (`t0` each)
    /// and STARTDT (`t1`), for every address of a redundancy group.
    fn io_timeout(conn: &Conn) -> Duration {
        let open = match conn {
            Conn::TcpClient(c) => c.open_bound(),
            Conn::TcpServer(_) | Conn::Serial101(_) => Duration::ZERO,
        };
        conn.timeout().max(open) + Duration::from_secs(1)
    }

    /// A poll may send the clock and two interrogations; each burst of an
    /// interrogation restarts its own bound.
    fn poll_timeout(conn: &Conn, _plan: &Plan) -> Duration {
        conn.timeout() * 6 + Duration::from_secs(30)
    }

    /// Select and execute.
    fn write_timeout(conn: &Conn, _p: &Point) -> Duration {
        conn.timeout() * 2 + Duration::from_secs(1)
    }

    /// The serial ports of the host, for `serial_101`.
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

    fn actions(level: Level, kind: &str) -> Vec<(&'static str, ActionMeta)> {
        match level {
            Level::Connection if kind == "tcp_client" => vec![(
                "redundancy",
                <()>::action()
                    .level(Perm::Read)
                    .display("Redundancy group")
                    .result(ActionResult::Type(TypeCode::Map)),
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
                    "general_interrogation",
                    GiArgs::action()
                        .level(Perm::Read)
                        .display("General interrogation")
                        .timeout_ms(ACTION_MS)
                        .result(ActionResult::Type(TypeCode::Map)),
                ),
                (
                    "counter_interrogation",
                    CiArgs::action()
                        .level(Perm::Read)
                        .display("Counter interrogation")
                        .timeout_ms(ACTION_MS)
                        .result(ActionResult::Type(TypeCode::Map)),
                ),
                (
                    "read_object",
                    ReadArgs::action()
                        .level(Perm::Read)
                        .display("Read object")
                        .timeout_ms(ACTION_MS)
                        .result(ActionResult::Type(TypeCode::Map)),
                ),
                (
                    "clock_sync",
                    device_action("Clock sync", Perm::Write, ACTION_MS),
                ),
                (
                    "reset_process",
                    device_action("Reset process", Perm::Config, ACTION_MS),
                ),
            ],
        }
    }

    /// The clients of a controlled station and their redundancy roles.
    fn server_actions(level: Level, _kind: &str) -> Vec<(&'static str, ActionMeta)> {
        match level {
            Level::Connection => vec![(
                "clients",
                <()>::action()
                    .level(Perm::Read)
                    .display("Clients")
                    .result(ActionResult::Type(TypeCode::Map)),
            )],
            Level::Device => Vec::new(),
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
        match (t, target, action) {
            (Transport::Client(c), Target::Connection, "redundancy") => {
                <()>::decode(args.clone())?;
                Ok(redundancy(c))
            }
            (Transport::Server(s), Target::Connection, "clients") => {
                <()>::decode(args.clone())?;
                Ok(s.clients_view())
            }
            _ => Err(LinkError::not_supported(format!("action {action}"))),
        }
    }

    /// Every device action waits for the station: it goes to the
    /// connection's queue and is answered off the owner task, so polls go
    /// on.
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
        let st = match t.station(dev) {
            Ok(st) => st,
            Err(e) => return Some(refused(action_error(e))),
        };
        let args = args.clone();
        let later: Later = match action {
            "read_register_book" => Box::pin(read_register_book(st, args)),
            "create_from_book" => Box::pin(create_from_book(st, args)),
            "general_interrogation" => Box::pin(general_interrogation(st, args)),
            "counter_interrogation" => Box::pin(counter_interrogation(st, args)),
            "read_object" => Box::pin(read_object(st, args)),
            "clock_sync" => Box::pin(clock_sync(st, args)),
            "reset_process" => Box::pin(reset_process(st, args)),
            _ => return None,
        };
        Some(later)
    }

    fn take_outcomes(t: &mut Transport) -> Vec<Outcome> {
        match t {
            Transport::Client(c) => {
                let mut all = std::mem::take(&mut c.outcomes);
                all.extend(c.active.shared.lock().take_outcomes());
                all
            }
            Transport::Server(s) => s.take_outcomes(),
        }
    }

    fn is_server(conn: &Conn) -> bool {
        matches!(conn, Conn::TcpServer(_))
    }

    fn serve(t: &mut Transport, devs: &[Served<'_, Self>]) -> Vec<(String, String)> {
        match t {
            Transport::Server(s) => s.serve(devs),
            Transport::Client(_) => Vec::new(),
        }
    }

    async fn remote(t: &mut Transport) -> Result<(), DriverError> {
        match t {
            Transport::Server(s) => s.remote().await,
            Transport::Client(_) => std::future::pending().await,
        }
    }

    fn apply_remote(t: &mut Transport, since: Instant) -> Remote {
        match t {
            Transport::Server(s) => s.apply_remote(since),
            Transport::Client(_) => Remote {
                dev: None,
                done: None,
            },
        }
    }

    fn take_changed(t: &mut Transport) -> Vec<Changed> {
        match t {
            Transport::Server(s) => s.take_changed(),
            Transport::Client(_) => Vec::new(),
        }
    }

    fn status_note(t: &Transport) -> Option<String> {
        match t {
            Transport::Server(s) => s.note(),
            Transport::Client(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(ty: PointType) -> PointParams {
        PointParams {
            ty,
            ioa: 7001,
            poll_s: 1.0,
            scale: 1.0,
            offset: 0.0,
            unit: String::new(),
            writable: true,
            qualifier: Qualifier::Default,
            feedback_ioa: 0,
            writable_by_master: false,
        }
    }

    #[test]
    fn commands_from_values() {
        let (e, shown) =
            command_for(&params(PointType::SingleCommand), &Value::Bool(true), true).unwrap();
        assert_eq!(
            e,
            Element::SingleCmd {
                on: true,
                qu: 0,
                select: true
            }
        );
        assert_eq!(shown, Value::Bool(true));
        let mut p = params(PointType::SetpointScaled);
        p.scale = 0.1;
        let (e, _) = command_for(&p, &Value::Float(50.0), false).unwrap();
        assert_eq!(
            e,
            Element::SetScaled {
                raw: 500,
                ql: 0,
                select: false
            }
        );
        assert!(command_for(&p, &Value::Float(5000.0), false).is_err());
        let (e, _) = command_for(
            &params(PointType::SetpointNormalized),
            &Value::Float(-0.5),
            false,
        )
        .unwrap();
        assert_eq!(
            e,
            Element::SetNormalized {
                raw: -16384,
                ql: 0,
                select: false
            }
        );
        assert!(command_for(
            &params(PointType::SetpointNormalized),
            &Value::Float(1.0),
            false
        )
        .is_err());
        assert!(command_for(&params(PointType::Float), &Value::Float(1.0), false).is_err());
    }

    #[test]
    fn connection_params_are_checked_together() {
        let parse = |kv: &[(&str, Value)]| {
            let v = Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            );
            let m = wyrm_link_sdk::driver::params::normalize(&TcpClient::schema(), &v)?;
            TcpClient::from_map(&m)
        };
        let host = ("host", Value::from("127.0.0.1"));
        parse(std::slice::from_ref(&host)).unwrap();
        assert!(
            parse(&[host.clone(), ("w", Value::UInt(20))]).is_err(),
            "w > k"
        );
        assert!(
            parse(&[host.clone(), ("t2_s", Value::Float(15.0))]).is_err(),
            "t2 >= t1"
        );
        // TLS: CA certificates required, a certificate only with TLS, a
        // key never echoed in an error
        assert!(parse(&[host.clone(), ("tls", Value::Bool(true))]).is_err());
        assert!(parse(&[host.clone(), ("cert_pem", Value::from("x"))]).is_err());
        let ca = rcgen::generate_simple_self_signed(vec!["ca".into()]).unwrap();
        let tls = [
            host.clone(),
            ("tls", Value::Bool(true)),
            ("ca_pem", Value::from(ca.cert.pem().as_str())),
        ];
        let c = parse(&tls).unwrap();
        assert_eq!(c.to_map().get(tls::KEY), Some(&Value::from("")));
        let mut bad = tls.to_vec();
        bad.push(("cert_pem", Value::from(ca.cert.pem().as_str())));
        bad.push(("key_pem", Value::from("SECRET-NOT-PEM")));
        let e = parse(&bad).unwrap_err().to_string();
        assert!(!e.contains("SECRET"), "{e}");
        assert!(format!("{:?}", c.key).contains("***"));
    }

    #[test]
    fn an_open_has_time_for_its_timers() {
        let bound = |kv: &[(&str, Value)]| {
            let mut v = vec![("host", Value::from("a"))];
            v.extend_from_slice(kv);
            let v = Value::Map(v.into_iter().map(|(k, v)| (k.to_owned(), v)).collect());
            let m = wyrm_link_sdk::driver::params::normalize(&TcpClient::schema(), &v).unwrap();
            let c = TcpClient::from_map(&m).unwrap();
            Iec104Driver::io_timeout(&Conn::TcpClient(c)).as_secs_f64()
        };
        // t0 30 and t1 15 for each address
        assert!(bound(&[]) > 45.0);
        assert!(bound(&[("backup_hosts", Value::from("b, c"))]) > 30.0 + 3.0 * 15.0);
        // a longer timeout still bounds a ping
        assert!(bound(&[("timeout_ms", Value::UInt(100_000))]) > 100.0);
    }

    #[test]
    fn server_tls_needs_its_certificate() {
        let parse = |kv: &[(&str, Value)]| {
            let v = Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            );
            let m = wyrm_link_sdk::driver::params::normalize(&TcpServer::schema(), &v)?;
            TcpServer::from_map(&m)
        };
        parse(&[]).unwrap();
        assert!(parse(&[("tls", Value::Bool(true))]).is_err());
        assert!(parse(&[("client_ca_pem", Value::from("x"))]).is_err());
        let me = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        let ok = parse(&[
            ("tls", Value::Bool(true)),
            ("cert_pem", Value::from(me.cert.pem().as_str())),
            (
                "key_pem",
                Value::from(me.signing_key.serialize_pem().as_str()),
            ),
        ])
        .unwrap();
        assert!(ok.tls().unwrap().is_some());
    }
}
