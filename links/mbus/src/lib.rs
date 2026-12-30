//! M-Bus master (wired M-Bus, EN 13757-2/-3) on the driver framework
//! (ADR 0004, ADR 0059 part 5).
//!
//! Tree: `<connection>/<meter>/[<folder>/…]<point>`. A connection is one
//! M-Bus line: a serial port with a level converter
//! ([`SerialConn`]), an RS-485 bus of meters with an RS-485 interface
//! ([`Rs485Conn`]: half duplex, RTS direction control, echo dropped) or a
//! transparent TCP gateway ([`TcpConn`]). A device
//! is one meter, reached by its primary address or selected by its
//! secondary address ([`Dev`]). A point is one record of the meter's
//! answer, named by its DIB+VIB in hex, or a field of the fixed data
//! header ([`Point`]). The framework owns the tree, the generated actions,
//! edits, states and the quality ladder; this crate does the protocol,
//! with its own codec ([`frame`], [`records`], [`units`]) and master
//! ([`bus`]).
//!
//! * **A poll is one read cycle** of the meter (reset or selection, then
//!   `REQ_UD2` for every telegram while more records follow), and the
//!   device's points are answered from it. Values are scaled by the 10^n
//!   of their VIF and given in the table's unit (Wh, m³, °C, …).
//! * **Points are read only.** M-Bus has no standard write of a value;
//!   `application_reset` and `set_primary_address` are actions.
//! * **Register book** (ADR 0059 part 2): `read_register_book` reads every
//!   telegram and answers one row per record (and per header field);
//!   `create_from_book` turns the rows it picks into a folder of points,
//!   imported live ([`book`]).
//! * **Scans**: `scan_primary` sends `SND_NKE` + `REQ_UD2` to each primary
//!   address of a range; `scan_secondary` selects with wildcards and splits
//!   collisions digit by digit. With `add: true` every meter found is added
//!   as a device by itself, through the dial-in path of the framework
//!   ([`Driver::listens`], [`Driver::arrivals`]): the scan puts arrivals on
//!   the transport's queue.
//!
//! Not supported: wireless M-Bus (the `wmbus` link, `links/wmbus`, reads it
//! with this crate's records), encrypted telegrams (security modes 5
//! and 7), M-Bus slave mode, writes of records (SND_UD with data).

#![forbid(unsafe_code)]

pub mod book;
pub mod bus;
pub mod frame;
pub mod records;
#[cfg(feature = "sim")]
pub mod sim;
pub mod units;

use book::{Book, HdrField};
use bus::{
    Bus, BusError, Cycle, Direction, Found, FoundState, HalfDuplex, Meter, Secondary, Start, Wire,
};
use records::{AddrBytes, Address, Record};
use std::collections::{BTreeMap, HashMap};
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use wyrm_core::meta::{ActionResult, Writable};
use wyrm_core::{ActionMeta, NodeMeta, Perm, Status, TypeCode, Value};
use wyrm_driver_api::params::{field, ParamSpec};
// Traits (type namespace) beside the derive macros of the same name.
use wyrm_driver_api::{
    branch, Args, Arrival, Driver, DriverError, FolderImport, Level, LinkError, Outcome, ParamEnum,
    Params, PointId, Target,
};
use wyrm_link_io::{Instant, SerialPort, SerialSettings};

/// The `mbus` link: the framework running [`MbusDriver`].
#[cfg(feature = "native")]
pub type Mbus = wyrm_link_sdk::driver::Framework<MbusDriver>;

// Only on wasm32: natively the exports would be bare global `open`/`close`… symbols.
#[cfg(all(feature = "wasm", target_arch = "wasm32"))]
wyrm_link_guest::export_driver!(MbusDriver, serial);

/// A read cycle this young answers a second poll group of the same meter.
const CYCLE_REUSE: Duration = Duration::from_millis(500);
/// The poll period of points made from a book, when `poll_s` is not given.
pub const BOOK_POLL_S: f64 = 900.0;
/// Bound on `read_register_book`, `read_now` and `create_from_book`.
const BOOK_MS: u32 = 120_000;
/// Bound on a scan (250 silent addresses at the longest timeout).
const SCAN_MS: u32 = 3_600_000;
/// Bound on `application_reset` and `set_primary_address`.
const COMMAND_MS: u32 = 30_000;
/// Arrivals a scan may queue before the framework takes them.
const ARRIVALS: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Parity {
    None,
    Odd,
    Even,
}

/// How a device is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Addressing {
    /// By its primary address (0–250).
    Primary,
    /// Selected by its secondary address (identification, manufacturer,
    /// version, medium) through address 253.
    Secondary,
}

/// What a read cycle sends first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Reset {
    /// `SND_NKE`: the meter starts again with its first telegram.
    SndNke,
    /// `SND_UD` CI 50.
    ApplicationReset,
    None,
}

impl Reset {
    fn start(self) -> Start {
        match self {
            Reset::SndNke => Start::SndNke,
            Reset::ApplicationReset => Start::ApplicationReset,
            Reset::None => Start::Nothing,
        }
    }
}

/// An M-Bus line on a serial port (a level converter).
#[derive(Debug, Clone, PartialEq, Params)]
pub struct SerialConn {
    #[param(
        display = "Serial port",
        placeholder = "/dev/ttyUSB0",
        dest,
        reach = "serial"
    )]
    pub port: String,
    #[param(default = 2400, min = 300, max = 38400, display = "Baud rate")]
    pub baud: u32,
    #[param(enum, default = "even", display = "Parity")]
    pub parity: Parity,
    #[param(default = 8, min = 7, max = 8, display = "Data bits")]
    pub data_bits: u8,
    #[param(default = 1, min = 1, max = 2, display = "Stop bits")]
    pub stop_bits: u8,
    /// Bound on each answer.
    #[param(default = 1500, min = 50, max = 30000, display = "Timeout (ms)")]
    pub timeout_ms: u32,
    /// Requests again after a broken answer (not after silence).
    #[param(default = 2, min = 0, max = 5, display = "Retries")]
    pub retries: u8,
}

impl SerialConn {
    /// 8E1 at 2400 Bd is the M-Bus usual.
    fn settings(&self) -> SerialSettings {
        use wyrm_link_io::Parity as Line;
        SerialSettings {
            baud: self.baud,
            data_bits: self.data_bits,
            parity: match self.parity {
                Parity::None => Line::None,
                Parity::Odd => Line::Odd,
                Parity::Even => Line::Even,
            },
            stop_bits: self.stop_bits,
            ..SerialSettings::default()
        }
    }
}

/// M-Bus telegrams on an RS-485 bus: meters with an RS-485 interface, or
/// an M-Bus level converter that speaks RS-485 to the host. The line is
/// half duplex: the master sends, then turns the line around to listen.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct Rs485Conn {
    #[param(
        display = "Serial port",
        placeholder = "/dev/ttyUSB0",
        dest,
        reach = "serial"
    )]
    pub port: String,
    #[param(default = 2400, min = 300, max = 115200, display = "Baud rate")]
    pub baud: u32,
    #[param(enum, default = "even", display = "Parity")]
    pub parity: Parity,
    #[param(default = 8, min = 7, max = 8, display = "Data bits")]
    pub data_bits: u8,
    #[param(default = 1, min = 1, max = 2, display = "Stop bits")]
    pub stop_bits: u8,
    /// `auto`: the adapter switches by itself (most USB adapters);
    /// `rts` / `rts_inverted`: the master drives the transceiver's
    /// driver enable through RTS.
    #[param(enum, default = "auto", display = "Direction control")]
    pub direction: Direction,
    /// The adapter hears its own request (two-wire adapters with the
    /// receiver always on): those bytes are dropped before the answer.
    #[param(default = false, display = "Adapter echoes requests")]
    pub echo: bool,
    /// Between RTS to send and the first byte.
    #[param(default = 0, min = 0, max = 100, display = "Delay before send (ms)")]
    pub before_ms: u32,
    /// After the last byte has left, before RTS back to listen.
    #[param(default = 0, min = 0, max = 100, display = "Delay after send (ms)")]
    pub after_ms: u32,
    /// Bound on each answer.
    #[param(default = 1500, min = 50, max = 30000, display = "Timeout (ms)")]
    pub timeout_ms: u32,
    /// Requests again after a broken answer (not after silence).
    #[param(default = 2, min = 0, max = 5, display = "Retries")]
    pub retries: u8,
}

impl Rs485Conn {
    fn half_duplex(&self) -> HalfDuplex {
        HalfDuplex {
            direction: self.direction,
            echo: self.echo,
            before: Duration::from_millis(self.before_ms.into()),
            after: Duration::from_millis(self.after_ms.into()),
            char_time: bus::char_time(
                self.baud,
                self.data_bits,
                self.parity != Parity::None,
                self.stop_bits,
            ),
        }
    }

    /// The settings of the port, and what is left to the [`Bus`]. The host of a component turns
    /// the line, because a guest cannot keep times this short. The echo is always the bus's: it
    /// tells an adapter that has none from a second sender.
    fn line(&self, host_turns: bool) -> (SerialSettings, HalfDuplex) {
        let (mut s, mut half) = (self.serial().settings(), self.half_duplex());
        if host_turns && half.sending().is_some() {
            s.rs485 = Some(wyrm_link_io::Rs485 {
                rts_when_sending: half.sending(),
                before_us: self.before_ms.saturating_mul(1000),
                after_us: self.after_ms.saturating_mul(1000),
                echo: false,
            });
            half.direction = Direction::Auto;
        }
        (s, half)
    }

    fn serial(&self) -> SerialConn {
        SerialConn {
            port: self.port.clone(),
            baud: self.baud,
            parity: self.parity,
            data_bits: self.data_bits,
            stop_bits: self.stop_bits,
            timeout_ms: self.timeout_ms,
            retries: self.retries,
        }
    }
}

/// An M-Bus line behind a transparent TCP gateway.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct TcpConn {
    #[param(display = "Host", placeholder = "192.168.1.30", dest)]
    pub host: String,
    #[param(default = 10001, min = 1, display = "Port", dest)]
    pub port: u16,
    /// Bound on each answer.
    #[param(default = 3000, min = 50, max = 30000, display = "Timeout (ms)")]
    pub timeout_ms: u32,
    /// Requests again after a broken answer (not after silence).
    #[param(default = 2, min = 0, max = 5, display = "Retries")]
    pub retries: u8,
}

/// A [`TcpConn`], in the native form only: the host gives a component no TCP. There such a
/// connection stays in the tree with a configuration error.
#[derive(Debug, Clone, PartialEq)]
pub struct Gateway(pub TcpConn);

impl Params for Gateway {
    fn schema() -> Vec<ParamSpec> {
        TcpConn::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_driver_api::LinkResult<Self> {
        let c = TcpConn::from_map(m)?;
        match cfg!(feature = "native") {
            true => Ok(Self(c)),
            false => Err(LinkError::not_supported(
                "a TCP connection runs in the process package mbus of this link only",
            )),
        }
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.0.to_map()
    }
}

/// A connection: one M-Bus line.
#[derive(Debug, Clone, PartialEq, Params)]
pub enum Conn {
    #[param(name = "serial_connection", display = "Serial connection")]
    Serial(SerialConn),
    #[param(name = "rs485_connection", display = "RS-485 connection")]
    Rs485(Rs485Conn),
    #[param(name = "tcp_connection", display = "TCP connection")]
    Tcp(Gateway),
}

impl Conn {
    fn timeout(&self) -> Duration {
        let ms = match self {
            Conn::Serial(c) => c.timeout_ms,
            Conn::Rs485(c) => c.timeout_ms,
            Conn::Tcp(c) => c.0.timeout_ms,
        };
        Duration::from_millis(ms.into())
    }

    fn retries(&self) -> u8 {
        match self {
            Conn::Serial(c) => c.retries,
            Conn::Rs485(c) => c.retries,
            Conn::Tcp(c) => c.0.retries,
        }
    }

    /// The longest one request may take: every try waits for its answer.
    fn request(&self) -> Duration {
        self.timeout() * (u32::from(self.retries()) + 1)
    }
}

/// The fields of a meter.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct DevParams {
    #[param(enum, default = "primary", display = "Addressing")]
    pub addressing: Addressing,
    #[param(default = 1, min = 0, max = 250, display = "Primary address")]
    pub primary: u8,
    /// Eight digits of the identification, or the whole secondary address
    /// with the manufacturer, version and medium in hex; F is a wildcard.
    #[param(
        default = "",
        display = "Secondary address",
        placeholder = "12345678",
        desc = "8 digits of the identification, or id.mmmm.vv.mm in hex; F is any digit"
    )]
    pub secondary: String,
    #[param(enum, default = "snd_nke", display = "Reset")]
    pub reset: Reset,
    #[param(
        default = 8,
        min = 1,
        max = 64,
        display = "Telegrams at most",
        desc = "REQ_UD2 per read cycle while the meter has more records"
    )]
    pub max_telegrams: u8,
    #[param(default = 300.0, min = 1.0, max = 86400.0, display = "Ping rate (s)")]
    pub ping_s: f64,
}

/// A meter: its fields and where it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Dev {
    pub p: DevParams,
    pub meter: Meter,
}

impl Params for Dev {
    fn schema() -> Vec<ParamSpec> {
        DevParams::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_driver_api::LinkResult<Self> {
        let mut p = DevParams::from_map(m)?;
        let meter = match p.addressing {
            Addressing::Primary => Meter::Primary(p.primary),
            Addressing::Secondary => {
                let s = Secondary::parse(&p.secondary)
                    .map_err(|e| LinkError::invalid_parameter(format!("secondary: {e}")))?;
                p.secondary = s.to_string();
                Meter::Secondary(s)
            }
        };
        Ok(Dev { p, meter })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.p.to_map()
    }
}

/// What a point reads.
#[derive(Debug, Clone, PartialEq)]
pub enum Selector {
    /// A field of the fixed data header (`hdr.status`).
    Header(HdrField),
    /// A record by its DIB+VIB.
    Record(Address),
}

/// One point: a record of the meter's answer, or a header field.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    /// The record as entered: a DIB+VIB in upper case hex, or a header field.
    pub record: String,
    /// The n-th record with this address, from 1.
    pub occurrence: u32,
    /// Only the records of this telegram, from 1; `None`: any (the
    /// parameter's 0).
    pub telegram: Option<NonZeroU32>,
    pub poll_s: f64,
    pub scale: f64,
    /// The unit shown; `None`: the record's (the parameter's empty text).
    pub unit: Option<String>,
    pub selector: Selector,
}

impl Params for Point {
    fn schema() -> Vec<ParamSpec> {
        vec![
            ParamSpec::new("record", TypeCode::String)
                .default("")
                .placeholder("0C13")
                .desc(
                    "the record's DIB+VIB in hex (as the register book shows it), or a header \
                     field: hdr.id, hdr.manufacturer, hdr.version, hdr.medium, \
                     hdr.access_number, hdr.status",
                )
                .display("Record"),
            ParamSpec::new("occurrence", TypeCode::Number)
                .default(1u64)
                .bounds(1.0, 1000.0)
                .desc("the n-th record with this DIB+VIB")
                .display("Occurrence"),
            ParamSpec::new("telegram", TypeCode::Number)
                .default(0u64)
                .bounds(0.0, 64.0)
                .desc("only records of this telegram of the read cycle; 0: any")
                .display("Telegram"),
            ParamSpec::new("poll_s", TypeCode::Number)
                .default(900.0)
                .bounds(0.1, 86_400.0)
                .desc("every poll is a read cycle of the meter")
                .display("Poll rate (s)"),
            ParamSpec::new("scale", TypeCode::Number)
                .default(1.0)
                .desc("the value (already in the record's unit) times this")
                .display("Scale"),
            ParamSpec::new("unit", TypeCode::String)
                .default("")
                .desc("empty: the unit of the record")
                .display("Unit"),
        ]
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_driver_api::LinkResult<Self> {
        let text = field::string(m, "record")?.trim().to_owned();
        let bad = |why: String| LinkError::invalid_parameter(format!("record: {why}"));
        let (record, selector) = match text.strip_prefix(HdrField::PREFIX) {
            Some(name) => {
                let f = HdrField::from_name(name).ok_or_else(|| {
                    bad(format!(
                        "{text:?}: no header field; one of {:?}",
                        HdrField::NAMES
                    ))
                })?;
                (text.clone(), Selector::Header(f))
            }
            None if text.is_empty() => return Err(bad("required".into())),
            None => {
                let a = Address::parse(&text).map_err(|e| bad(e.to_string()))?;
                (a.hex(), Selector::Record(a))
            }
        };
        let unit = field::string(m, "unit")?;
        Ok(Point {
            record,
            occurrence: field::int(m, "occurrence")?,
            telegram: NonZeroU32::new(field::int(m, "telegram")?),
            poll_s: field::f64(m, "poll_s")?,
            scale: field::f64(m, "scale")?,
            unit: (!unit.is_empty()).then_some(unit),
            selector,
        })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        BTreeMap::from([
            ("record".into(), Value::Str(self.record.clone())),
            ("occurrence".into(), Value::UInt(self.occurrence.into())),
            (
                "telegram".into(),
                Value::UInt(self.telegram.map_or(0, NonZeroU32::get).into()),
            ),
            ("poll_s".into(), Value::Float(self.poll_s)),
            ("scale".into(), Value::Float(self.scale)),
            (
                "unit".into(),
                Value::Str(self.unit.clone().unwrap_or_default()),
            ),
        ])
    }
}

/// The points of one `(meter, poll period)` group.
pub struct Plan {
    points: Vec<(PointId, Point)>,
    max_telegrams: u8,
}

/// A read cycle and where each record address is in it.
pub struct Indexed {
    pub cycle: Cycle,
    /// Every record of an address, in the order of the cycle: (telegram,
    /// record), both from 0.
    at: HashMap<AddrBytes, Vec<(usize, usize)>>,
}

impl Indexed {
    pub fn new(cycle: Cycle) -> Indexed {
        let mut at: HashMap<AddrBytes, Vec<(usize, usize)>> = HashMap::new();
        for (ti, t) in cycle.telegrams.iter().enumerate() {
            for (ri, r) in t.records.iter().enumerate() {
                at.entry(r.address.bytes.clone())
                    .or_default()
                    .push((ti, ri));
            }
        }
        Indexed { cycle, at }
    }

    /// The `occurrence`-th record (from 1) of `address`, of telegram
    /// `telegram` (from 1) or of any.
    pub fn record(
        &self,
        address: &[u8],
        occurrence: u32,
        telegram: Option<NonZeroU32>,
    ) -> Option<&Record> {
        let nth = usize::try_from(occurrence.checked_sub(1)?).ok()?;
        let want = match telegram {
            Some(n) => Some(usize::try_from(n.get() - 1).ok()?),
            None => None,
        };
        let &(ti, ri) = self
            .at
            .get(address)?
            .iter()
            .filter(|(ti, _)| want.is_none_or(|w| w == *ti))
            .nth(nth)?;
        self.cycle.telegrams.get(ti)?.records.get(ri)
    }
}

/// Whether a poll may take a read cycle another poll group just made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fresh {
    /// A cycle younger than [`CYCLE_REUSE`] of the same meter answers.
    ReuseYoung,
    /// Always a new read cycle.
    Always,
}

/// The open line as the driver holds it.
pub struct Transport {
    bus: Bus,
    /// The last book read of each device, by name, while the line is open.
    books: HashMap<String, Book>,
    /// The last read cycle, of which meter, when.
    last: Option<(Meter, Instant, Arc<Indexed>)>,
    /// Meters a scan found, for the framework to add.
    found_tx: mpsc::Sender<Arrival<Dev>>,
    found_rx: mpsc::Receiver<Arrival<Dev>>,
}

fn driver_error(e: BusError) -> DriverError {
    match e.connection() {
        Some(m) => DriverError::Transport(m),
        None => DriverError::Device(e.to_string()),
    }
}

/// A failed action request as the caller sees it. A broken connection is
/// `disconnected`: the framework reconnects.
fn link_error(e: BusError) -> LinkError {
    if let Some(m) = e.connection() {
        return LinkError::new(Status::Disconnected, m);
    }
    match e {
        BusError::Silent => LinkError::timeout("no answer from the meter"),
        e => LinkError::new(Status::InvalidMessage, e.to_string()),
    }
}

impl Transport {
    /// A read cycle of `dev`, or the last one when it is young enough.
    async fn cycle(&mut self, dev: &Dev, max: u8, fresh: Fresh) -> Result<Arc<Indexed>, BusError> {
        if let Some((m, at, c)) = &self.last {
            if fresh == Fresh::ReuseYoung && *m == dev.meter && at.elapsed() < CYCLE_REUSE {
                return Ok(c.clone());
            }
        }
        self.last = None;
        let cycle = self.bus.cycle(&dev.meter, dev.p.reset.start(), max).await?;
        let c = Arc::new(Indexed::new(cycle));
        self.last = Some((dev.meter, Instant::now(), c.clone()));
        Ok(c)
    }

    /// Read `dev`'s book and keep it.
    async fn read_book(&mut self, id: &str, dev: &Dev) -> Result<&Book, LinkError> {
        let c = self
            .cycle(dev, dev.p.max_telegrams, Fresh::Always)
            .await
            .map_err(link_error)?;
        let b = self.books.entry(id.to_owned()).or_default();
        *b = book::build(&c.cycle);
        Ok(b)
    }
}

/// A point's value from a read cycle (a look-up in its index).
fn answer(c: &Indexed, p: &Point) -> Result<Value, DriverError> {
    let v = match &p.selector {
        Selector::Header(f) => {
            let first = match p.telegram {
                None => c.cycle.telegrams.first(),
                Some(n) => usize::try_from(n.get() - 1)
                    .ok()
                    .and_then(|i| c.cycle.telegrams.get(i)),
            };
            first.and_then(|t| f.value(&t.header)).ok_or_else(|| {
                DriverError::Point(format!("the meter's header has no {}", f.name()))
            })?
        }
        Selector::Record(a) => {
            let r = c
                .record(&a.bytes, p.occurrence, p.telegram)
                .ok_or_else(|| {
                    DriverError::Point(format!(
                        "no record {} (occurrence {}) in the meter's answer",
                        p.record, p.occurrence
                    ))
                })?;
            r.value().map_err(|e| DriverError::Point(e.to_string()))?
        }
    };
    Ok(scaled(v, p.scale))
}

fn scaled(v: Value, scale: f64) -> Value {
    if (scale - 1.0).abs() < f64::EPSILON {
        return v;
    }
    match v {
        Value::Int(i) => Value::Float(i as f64 * scale),
        Value::UInt(u) => Value::Float(u as f64 * scale),
        Value::Float(f) => Value::Float(f * scale),
        other => other,
    }
}

/// `scan_primary`.
#[derive(Args)]
struct ScanPrimary {
    #[param(display = "From", default = 0, min = 0, max = 250)]
    from: u64,
    #[param(display = "To", default = 250, min = 0, max = 250)]
    to: u64,
    #[param(
        display = "Add",
        default = false,
        desc = "Add every meter found as a device (meter_p<address>)."
    )]
    add: bool,
}

/// `scan_secondary`.
#[derive(Args)]
struct ScanSecondary {
    #[param(
        display = "Mask",
        default = String::from("FFFFFFFF"),
        desc = "8 digits of the identification, F for any; or id.mmmm.vv.mm."
    )]
    mask: String,
    #[param(
        display = "Add",
        default = false,
        desc = "Add every meter found as a device (meter_<identification>)."
    )]
    add: bool,
}

/// `read_register_book`.
#[derive(Args)]
struct ReadBook {
    #[param(
        display = "Refresh",
        default = true,
        desc = "Read the meter again; off: the book kept from the last read, if there is one."
    )]
    refresh: bool,
}

/// `create_from_book`.
#[derive(Args)]
struct CreateFromBook {
    #[param(
        display = "Select",
        default = String::from("*"),
        desc = "* for every row, or row ids separated by commas; an id may end in * (energy_*)."
    )]
    select: String,
    #[param(display = "Folder", default = String::from("book"))]
    folder: String,
    #[param(
        display = "Merge",
        default = true,
        desc = "Add only the points the meter does not have yet; keep the others as they are."
    )]
    merge: bool,
    #[param(
        display = "Overwrite",
        default = false,
        desc = "Replace a folder of that name with everything in it."
    )]
    overwrite: bool,
    #[param(display = "Poll rate (s)", min = 0.1, max = 86_400.0)]
    poll_s: Option<f64>,
    #[param(
        display = "Refresh",
        default = false,
        desc = "Read the book again first (it is read anyway when none is kept)."
    )]
    refresh: bool,
}

/// `set_primary_address`.
#[derive(Args)]
struct SetPrimary {
    #[param(display = "Address", min = 0, max = 250)]
    address: u8,
}

/// The answer of `create_from_book`, as `convert_folder` takes it.
#[derive(Args)]
struct BookFolder {
    folder: Value,
    merge: bool,
    overwrite: bool,
    report: BTreeMap<String, Value>,
}

fn table_of<'a>(
    rows: Vec<Value>,
    columns: impl Iterator<Item = &'a str>,
) -> BTreeMap<String, Value> {
    BTreeMap::from([
        (
            "columns".to_owned(),
            Value::Array(columns.map(|c| Value::Str(c.into())).collect()),
        ),
        ("rows".to_owned(), Value::Array(rows)),
    ])
}

/// The device a scan's meter becomes: its name, display and params.
fn arrival(f: &Found) -> Option<Arrival<Dev>> {
    let FoundState::Read { header, .. } = &f.state else {
        return None;
    };
    let ident = header.ident.as_ref();
    let (name, params) = match f.target {
        Meter::Primary(a) => (
            format!("meter_p{a}"),
            BTreeMap::from([
                (
                    "addressing".to_owned(),
                    Value::from(Addressing::Primary.name()),
                ),
                ("primary".to_owned(), Value::UInt(a.into())),
            ]),
        ),
        Meter::Secondary(mask) => {
            let s = ident.and_then(Secondary::of).unwrap_or(mask);
            (
                format!("meter_{}", s.id_text().to_ascii_lowercase()),
                BTreeMap::from([
                    (
                        "addressing".to_owned(),
                        Value::from(Addressing::Secondary.name()),
                    ),
                    ("secondary".to_owned(), Value::Str(s.to_string())),
                ]),
            )
        }
    };
    let display = ident.map(|i| format!("{} {} ({})", i.medium.name(), i.id, i.manufacturer));
    let dev = match Dev::from_value(&Value::Map(params)) {
        Ok(dev) => dev,
        Err(e) => {
            tracing::warn!(device = %name, "meter found, not added: {e}");
            return None;
        }
    };
    Some(Arrival { name, dev, display })
}

/// The rows of a scan's answer.
fn scan_rows(found: &[Found]) -> Vec<Value> {
    found
        .iter()
        .map(|f| {
            let h = f.state.header();
            let ident = h.and_then(|h| h.ident.as_ref());
            let address = match f.target {
                Meter::Primary(a) => a.to_string(),
                Meter::Secondary(mask) => ident
                    .map(records::Ident::secondary)
                    .unwrap_or_else(|| mask.to_string()),
            };
            let name = arrival(f).map_or(Value::Null, |a| Value::Str(a.name));
            Value::Map(BTreeMap::from([
                ("address".to_owned(), Value::Str(address)),
                ("name".to_owned(), name),
                (
                    "id".to_owned(),
                    ident.map_or(Value::Null, |i| Value::Str(i.id.to_string())),
                ),
                (
                    "manufacturer".to_owned(),
                    ident.map_or(Value::Null, |i| Value::Str(i.manufacturer.to_string())),
                ),
                (
                    "medium".to_owned(),
                    ident.map_or(Value::Null, |i| Value::from(i.medium.name())),
                ),
                (
                    "version".to_owned(),
                    ident.map_or(Value::Null, |i| Value::UInt(i.version.into())),
                ),
                (
                    "status".to_owned(),
                    h.map_or(Value::Null, |h| Value::UInt(h.status.into())),
                ),
                (
                    "primary".to_owned(),
                    f.state
                        .primary()
                        .map_or(Value::Null, |a| Value::UInt(a.into())),
                ),
                (
                    "error".to_owned(),
                    f.state.error().map_or(Value::Null, Value::Str),
                ),
            ]))
        })
        .collect()
}

wyrm_core::name_enum! {
    /// The columns of a scan's table, in order.
    enum ScanColumn as "scan column" without codec {
        Address => "address",
        Name => "name",
        Id => "id",
        Manufacturer => "manufacturer",
        Medium => "medium",
        Version => "version",
        Status => "status",
        Primary => "primary",
        Error => "error",
    }
}

/// A scan's answer; with `add`, the meters found go to the framework.
fn scan_answer(t: &Transport, found: &[Found], add: bool) -> Value {
    let columns = ScanColumn::ALL.iter().map(|c| c.name());
    let mut out = table_of(scan_rows(found), columns);
    if add {
        let mut adding = Vec::new();
        for a in found.iter().filter_map(arrival) {
            let name = a.name.clone();
            match t.found_tx.try_send(a) {
                Ok(()) => adding.push(Value::Str(name)),
                Err(e) => tracing::warn!(device = %name, "meter found, not added: {e}"),
            }
        }
        out.insert("adding".to_owned(), Value::Array(adding));
    }
    Value::Map(out)
}

async fn create_from_book(
    t: &mut Transport,
    id: &str,
    dev: &Dev,
    a: CreateFromBook,
) -> Result<Value, LinkError> {
    if a.refresh || !t.books.contains_key(id) {
        t.read_book(id, dev).await?;
    }
    let book = t
        .books
        .get(id)
        .ok_or_else(|| LinkError::internal("the book was read but is not kept"))?;
    let rows = book.select(&a.select);
    if rows.is_empty() {
        return Err(LinkError::invalid_parameter(format!(
            "select: no row of the book that makes a point matches {:?}",
            a.select
        )));
    }
    let folder = book::folder(
        MbusDriver::NAME,
        &a.folder,
        &rows,
        a.poll_s.unwrap_or(BOOK_POLL_S),
    );
    let picked = u64::try_from(rows.len()).unwrap_or(u64::MAX);
    Ok(Value::Map(BTreeMap::from([
        ("folder".to_owned(), folder),
        ("merge".to_owned(), Value::Bool(a.merge)),
        ("overwrite".to_owned(), Value::Bool(a.overwrite)),
        (
            "report".to_owned(),
            Value::Map(BTreeMap::from([
                ("rows".to_owned(), Value::UInt(picked)),
                ("truncated".to_owned(), Value::Bool(book.truncated)),
            ])),
        ),
    ])))
}

/// `application_reset`: SND_UD CI 50 (after the selection).
async fn application_reset(t: &mut Transport, dev: &Dev) -> Result<Value, LinkError> {
    t.last = None;
    t.bus
        .reach(&dev.meter, Start::ApplicationReset)
        .await
        .map_err(link_error)?;
    Ok(Value::Null)
}

/// `set_primary_address`: SND_UD CI 51 with the record `01 7A <address>`.
async fn set_primary_address(t: &mut Transport, dev: &Dev, to: u8) -> Result<Value, LinkError> {
    t.last = None;
    let a = t
        .bus
        .reach(&dev.meter, Start::Nothing)
        .await
        .map_err(link_error)?;
    t.bus
        .snd_ud(a, frame::Ci::Data, vec![0x01, 0x7A, to])
        .await
        .map_err(link_error)?;
    let mut out = BTreeMap::from([("address".to_owned(), Value::UInt(to.into()))]);
    if dev.p.addressing == Addressing::Primary {
        out.insert(
            "note".to_owned(),
            Value::Str(format!(
                "the meter answers at {to} now: edit the device's primary address"
            )),
        );
    }
    Ok(Value::Map(out))
}

pub struct MbusDriver;

impl Driver for MbusDriver {
    const NAME: &'static str = "mbus";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    type Conn = Conn;
    type Dev = Dev;
    type Point = Point;
    type Transport = Transport;
    type Plan = Plan;

    const FOLDERS: bool = true;
    const DIAGNOSTICS: bool = true;

    async fn open(conn: &Conn) -> Result<Transport, DriverError> {
        let timeout = conn.timeout();
        let new = |io| Bus::new(io, timeout, conn.retries());
        let bus = match conn {
            #[cfg(feature = "native")]
            Conn::Tcp(Gateway(c)) => new(Box::new(connect(c, timeout).await?)),
            // `Gateway` was not read
            #[cfg(not(feature = "native"))]
            Conn::Tcp(_) => return Err(DriverError::Transport("no TCP here".into())),
            Conn::Serial(c) => new(open_serial(&c.port, &c.settings())?),
            Conn::Rs485(c) => {
                let (settings, half) = c.line(SerialPort::KEEPS_LINE);
                let bus = new(open_serial(&c.port, &settings)?);
                bus.half_duplex(half).map_err(|e| {
                    DriverError::Transport(format!("direction control on {}: {e}", c.port))
                })?
            }
        };
        let (found_tx, found_rx) = mpsc::channel(ARRIVALS);
        Ok(Transport {
            bus,
            books: HashMap::new(),
            last: None,
            found_tx,
            found_rx,
        })
    }

    /// Primary: `SND_NKE`; secondary: a selection. Either answers with an
    /// acknowledge.
    async fn ping(t: &mut Transport, dev: &Dev) -> Result<(), DriverError> {
        t.last = None;
        match dev.meter {
            Meter::Primary(a) => t.bus.snd_nke(a).await,
            Meter::Secondary(_) => t.bus.reach(&dev.meter, Start::Nothing).await.map(|_| ()),
        }
        .map_err(driver_error)
    }

    fn plan(dev: &Dev, points: &[(PointId, Point)]) -> Plan {
        Plan {
            points: points.to_vec(),
            max_telegrams: dev.p.max_telegrams,
        }
    }

    /// One read cycle; every point of the group answers from it.
    async fn poll(
        t: &mut Transport,
        dev: &Dev,
        plan: &Plan,
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        match t.cycle(dev, plan.max_telegrams, Fresh::ReuseYoung).await {
            Ok(c) => plan
                .points
                .iter()
                .map(|(id, p)| (id.clone(), answer(&c, p)))
                .collect(),
            Err(e) => {
                let e = driver_error(e);
                plan.points
                    .iter()
                    .map(|(id, _)| (id.clone(), Err(e.clone())))
                    .collect()
            }
        }
    }

    async fn write(
        _t: &mut Transport,
        _dev: &Dev,
        _id: &str,
        _p: &Point,
        _v: &Value,
    ) -> Result<(), DriverError> {
        Err(DriverError::Point(
            "M-Bus points are read only: M-Bus has no standard write of a record".into(),
        ))
    }

    fn point_meta(p: &Point) -> NodeMeta {
        let (text, unit) = match &p.selector {
            Selector::Header(f) => (f.is_text(), ""),
            Selector::Record(a) => (a.is_text(), &*a.unit),
        };
        let mut m = if text {
            NodeMeta::leaf(TypeCode::String)
        } else {
            NodeMeta::number()
        };
        let unit = p.unit.as_deref().unwrap_or(unit);
        if !unit.is_empty() && !text {
            m = m.unit(unit);
        }
        m.writable(Writable::Never)
    }

    fn poll_period(p: &Point) -> Duration {
        Duration::from_secs_f64(p.poll_s)
    }

    fn ping_period(dev: &Dev) -> Option<Duration> {
        Some(Duration::from_secs_f64(dev.p.ping_s))
    }

    /// Bound on opening and on a ping: one request with its tries, a
    /// selection's wait for a second answer.
    fn io_timeout(conn: &Conn) -> Duration {
        conn.request() + Duration::from_secs(3)
    }

    /// A reset or selection, every telegram, each with its tries.
    fn poll_timeout(conn: &Conn, plan: &Plan) -> Duration {
        conn.request() * (u32::from(plan.max_telegrams) + 2) + Duration::from_secs(1)
    }

    fn take_outcomes(t: &mut Transport) -> Vec<Outcome> {
        t.bus.take_outcomes()
    }

    /// Both kinds take the meters a scan found as devices.
    fn listens(_conn: &Conn) -> bool {
        true
    }

    async fn arrivals(t: &mut Transport) -> Result<Arrival<Dev>, DriverError> {
        t.found_rx
            .recv()
            .await
            .ok_or_else(|| DriverError::Transport("the queue of found meters closed".into()))
    }

    fn reads_folder(action: &str) -> bool {
        action == "create_from_book"
    }

    fn actions(level: Level, _kind: &str) -> Vec<(&'static str, ActionMeta)> {
        let map = ActionResult::Type(TypeCode::Map);
        match level {
            Level::Connection => vec![
                (
                    "scan_primary",
                    // every address of the line
                    ScanPrimary::action()
                        .level(Perm::Config)
                        .display("Scan primary addresses")
                        .timeout_ms(SCAN_MS)
                        .result(map.clone()),
                ),
                (
                    "scan_secondary",
                    ScanSecondary::action()
                        .level(Perm::Config)
                        .display("Scan secondary addresses")
                        .timeout_ms(SCAN_MS)
                        .result(map),
                ),
            ],
            Level::Device => vec![
                (
                    "read_register_book",
                    ReadBook::action()
                        .level(Perm::Read)
                        .display("Read register book")
                        .timeout_ms(BOOK_MS)
                        .result(map.clone()),
                ),
                (
                    "create_from_book",
                    CreateFromBook::action()
                        .level(Perm::Config)
                        .display("Create points from book")
                        .timeout_ms(BOOK_MS)
                        .result(map.clone()),
                ),
                (
                    "read_now",
                    <()>::action()
                        .level(Perm::Read)
                        .display("Read now")
                        .timeout_ms(BOOK_MS)
                        .result(map.clone()),
                ),
                (
                    "application_reset",
                    <()>::action()
                        .level(Perm::Write)
                        .display("Application reset")
                        .timeout_ms(COMMAND_MS),
                ),
                (
                    "set_primary_address",
                    SetPrimary::action()
                        .level(Perm::Config)
                        .display("Set primary address")
                        .timeout_ms(COMMAND_MS)
                        .result(map),
                ),
            ],
        }
    }

    fn convert_folder(action: &str, args: &Value) -> Result<FolderImport, LinkError> {
        if action != "create_from_book" {
            return Err(LinkError::not_supported(format!("action {action}")));
        }
        let a = BookFolder::decode(args.clone())?;
        let folder = branch::from_value(&a.folder, Self::NAME, true, &[branch::Level::Folder])?;
        Ok(FolderImport {
            folder,
            overwrite: a.overwrite,
            merge: a.merge,
            report: a.report,
        })
    }

    async fn invoke(
        t: &mut Transport,
        _conn: &Conn,
        target: Target<'_, Self>,
        action: &str,
        args: &Value,
    ) -> Result<Value, LinkError> {
        let args = args.clone();
        match (target, action) {
            (Target::Connection, "scan_primary") => {
                let a = ScanPrimary::decode(args)?;
                if a.from > a.to {
                    return Err(LinkError::invalid_parameter("from: after to"));
                }
                t.last = None;
                let range = |n: u64| {
                    u8::try_from(n).map_err(|e| LinkError::invalid_parameter(format!("{n}: {e}")))
                };
                let (from, to) = (range(a.from)?, range(a.to)?);
                let found = t.bus.scan_primary(from, to).await.map_err(link_error)?;
                Ok(scan_answer(t, &found, a.add))
            }
            (Target::Connection, "scan_secondary") => {
                let a = ScanSecondary::decode(args)?;
                let mask = Secondary::parse(&a.mask)
                    .map_err(|e| LinkError::invalid_parameter(format!("mask: {e}")))?;
                t.last = None;
                let found = t.bus.scan_secondary(mask).await.map_err(link_error)?;
                Ok(scan_answer(t, &found, a.add))
            }
            (Target::Device { id, dev }, "read_register_book") => {
                let a = ReadBook::decode(args)?;
                match t.books.get(id) {
                    Some(b) if !a.refresh => Ok(b.table()),
                    _ => Ok(t.read_book(id, dev).await?.table()),
                }
            }
            (Target::Device { id, dev }, "read_now") => {
                <()>::decode(args)?;
                Ok(t.read_book(id, dev).await?.table())
            }
            (Target::Device { id, dev }, "create_from_book") => {
                create_from_book(t, id, dev, CreateFromBook::decode(args)?).await
            }
            (Target::Device { dev, .. }, "application_reset") => {
                <()>::decode(args)?;
                application_reset(t, dev).await
            }
            (Target::Device { dev, .. }, "set_primary_address") => {
                let a = SetPrimary::decode(args)?;
                set_primary_address(t, dev, a.address).await
            }
            _ => Err(LinkError::not_supported(format!("action {action}"))),
        }
    }
}

#[cfg(feature = "native")]
async fn connect(c: &TcpConn, timeout: Duration) -> Result<tokio::net::TcpStream, DriverError> {
    let to = tokio::net::TcpStream::connect((c.host.as_str(), c.port));
    let stream = wyrm_link_io::timeout(timeout + Duration::from_secs(2), to)
        .await
        .map_err(|e| DriverError::Transport(format!("connect: {e}")))?
        .map_err(|e| DriverError::Transport(format!("connect: {e}")))?;
    if let Err(e) = stream.set_nodelay(true) {
        tracing::debug!("nodelay: {e}");
    }
    Ok(stream)
}

fn open_serial(port: &str, s: &SerialSettings) -> Result<Box<dyn Wire>, DriverError> {
    match SerialPort::open(port, s) {
        Ok(p) => Ok(Box::new(p)),
        Err(e) => Err(DriverError::Transport(format!("open {port}: {e}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        wyrm_core::hex::decode(&s.replace(' ', "")).unwrap()
    }

    fn point(record: &str, occurrence: u64, telegram: u64) -> Point {
        let m = BTreeMap::from([
            ("record".to_owned(), Value::from(record)),
            ("occurrence".to_owned(), Value::UInt(occurrence)),
            ("telegram".to_owned(), Value::UInt(telegram)),
        ]);
        Point::from_value(&Value::Map(m)).unwrap()
    }

    /// Two telegrams with the same energy record twice in the first and
    /// once in the second: a point finds its record by occurrence and
    /// telegram through the cycle's index.
    #[test]
    fn answer_by_occurrence_and_telegram_from_the_index() {
        let t = |records: &str, more: bool| {
            let mut data = hex("78 56 34 12 24 40 01 07 55 00 00 00");
            data.extend(hex(records));
            if more {
                data.push(0x1F);
            }
            records::parse_telegram(2, frame::Ci::Long { msb: false }, data).unwrap()
        };
        let c = Indexed::new(Cycle {
            telegrams: vec![
                t("04 06 01 00 00 00 02 5A 10 00 04 06 02 00 00 00", true),
                t("04 06 03 00 00 00", false),
            ],
            truncated: false,
        });
        let v = |p: Point| answer(&c, &p);
        assert_eq!(v(point("0406", 1, 0)), Ok(Value::Int(1000)));
        assert_eq!(v(point("0406", 2, 0)), Ok(Value::Int(2000)));
        assert_eq!(v(point("0406", 3, 0)), Ok(Value::Int(3000)));
        assert_eq!(v(point("0406", 1, 2)), Ok(Value::Int(3000)));
        assert_eq!(v(point("0406", 2, 1)), Ok(Value::Int(2000)));
        assert!(v(point("0406", 2, 2)).is_err());
        assert!(v(point("0406", 4, 0)).is_err());
        assert!(v(point("0406", 1, 3)).is_err());
        assert!(v(point("0413", 1, 0)).is_err());
        assert_eq!(v(point("025A", 1, 1)), Ok(Value::Float(1.6)));
        assert_eq!(v(point("hdr.id", 1, 2)), Ok(Value::from("12345678")));
        assert!(v(point("hdr.id", 1, 3)).is_err());
        // the wire form of the parameters is as before
        let p = point("0406", 1, 0);
        assert_eq!((p.telegram, p.unit.as_deref()), (None, None));
        let m = p.to_map();
        assert_eq!(m.get("telegram"), Some(&Value::UInt(0)));
        assert_eq!(m.get("unit"), Some(&Value::from("")));
    }

    #[test]
    fn rs485_is_a_connection_kind_with_half_duplex_defaults() {
        let kinds: Vec<&str> = Conn::kinds().iter().map(|k| k.id).collect();
        assert_eq!(
            kinds,
            vec!["serial_connection", "rs485_connection", "tcp_connection"]
        );
        let mut m = BTreeMap::new();
        m.insert("port".to_string(), Value::Str("/dev/ttyUSB1".into()));
        let c = Conn::from_kind_value("rs485_connection", &Value::Map(m)).unwrap();
        let Conn::Rs485(r) = &c else { panic!("{c:?}") };
        assert_eq!(r.baud, 2400);
        assert_eq!(r.parity, Parity::Even);
        assert_eq!(r.direction, Direction::Auto);
        assert!(!r.echo);
        let h = r.half_duplex();
        assert_eq!(h.char_time, bus::char_time(2400, 8, true, 1));
        assert_eq!(c.timeout(), Duration::from_millis(1500));

        let mut m = BTreeMap::new();
        m.insert("port".to_string(), Value::Str("/dev/ttyUSB1".into()));
        m.insert("direction".to_string(), Value::Str("rts_inverted".into()));
        m.insert("echo".to_string(), Value::Bool(true));
        m.insert("baud".to_string(), Value::UInt(9600));
        let Conn::Rs485(r) = Conn::from_kind_value("rs485_connection", &Value::Map(m)).unwrap()
        else {
            panic!("kind")
        };
        assert_eq!(r.direction, Direction::RtsInverted);
        assert!(r.echo);
        assert_eq!(r.serial().baud, 9600);
    }

    /// The turn of the line is the bus's natively and the host's in a component, never both.
    #[test]
    fn one_side_turns_an_rs485_line() {
        let m = BTreeMap::from([
            ("port".to_owned(), Value::from("/dev/ttyUSB1")),
            ("direction".to_owned(), "rts_inverted".into()),
            ("echo".to_owned(), Value::Bool(true)),
            ("before_ms".to_owned(), Value::UInt(2)),
            ("after_ms".to_owned(), Value::UInt(3)),
        ]);
        let c = Rs485Conn::from_value(&Value::Map(m)).unwrap();
        let (s, half) = c.line(false);
        assert_eq!((s.rs485, half), (None, c.half_duplex()));
        let (s, half) = c.line(true);
        let host = s.rs485.unwrap();
        assert_eq!(host.rts_when_sending, Some(false));
        assert_eq!((host.before_us, host.after_us), (2000, 3000));
        // the echo stays with the bus, which has an error for each way it goes wrong
        assert!(!host.echo && half.echo);
        assert_eq!(half.sending(), None);
        // an adapter that turns the line itself has no such times
        let auto = Rs485Conn {
            direction: Direction::Auto,
            ..c
        };
        assert_eq!(auto.line(true).0.rs485, None);
    }
}
