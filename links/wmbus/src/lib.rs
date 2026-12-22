//! Wireless M-Bus receiver (EN 13757-4, OMS) on the driver framework
//! (ADR 0004, ADR 0071).
//!
//! Tree: `<connection>/<meter>/[<folder>/…]<point>`. A connection is one
//! receiver: an IMST iM871A stick ([`Conn::Im871a`]), an Amber / Würth
//! AMB8465 stick ([`Conn::Amb8465`]), both on a serial port or behind a
//! serial-to-TCP bridge (`tcp://host:port`), or a TCP server that sends
//! telegrams as lines of hex ([`Conn::Hex`]: `rtl_wmbus`, a gateway).
//! A device is one meter, named by its identification number (and its
//! manufacturer when two meters share a number), with its AES key when it
//! encrypts ([`Dev`]). A point is one record of the meter's telegrams,
//! named by its DIB+VIB in hex as in the wired link, a field of the
//! header (`hdr.*`) or of the radio (`radio.rssi`, `radio.telegrams`)
//! ([`Point`]).
//!
//! * **Nothing is sent to a meter.** The connection's task reads every
//!   telegram the receiver hears into a table of the meters heard
//!   ([`radio`]); a poll decrypts the device's new telegrams with its key
//!   and answers its points from the last telegrams of each kind. A meter
//!   not heard for `stale_s` makes its device and points fail.
//! * **Security** ([`telegram`]): TPL security modes 5 (AES-CBC, IV of the
//!   address) and 7 (AES-CBC with a key derived per message, AFL MAC
//!   checked), ELL AES-CTR (payload CRC checked). A wrong key is told as
//!   such, never read as values.
//! * **Meters heard**: `heard_meters` lists every meter the receiver hears,
//!   known or not; `take_heard` adds the ones picked as devices (with a key
//!   for all of them, if given), through the dial-in path of the framework
//!   ([`Driver::listens`], [`Driver::arrivals`]); with `auto_add` every new
//!   meter is added as it is heard.
//! * **Register book** (ADR 0059 part 2): `read_register_book` answers one
//!   row per record of the meter's last telegrams; `create_from_book`
//!   turns the rows it picks into a folder of points, imported live.
//!
//! Not supported: sending (S2/T2/C2 requests to a meter), compact frames
//! (CI 79), TPL security mode 10 (AES-CCM) and the other modes, fragmented
//! AFL messages, modes N (169 MHz) and F, other receivers (the CUL, RC1180,
//! rtl-sdr directly). Checked against telegrams with keys published by
//! wmbusmeters and against the simulator; not yet against a real stick.

#![forbid(unsafe_code)]

pub mod crypto;
pub mod frame;
pub mod radio;
#[cfg(feature = "sim")]
pub mod sim;
pub mod stick;
pub mod telegram;

use crypto::Key;
use radio::{MeterKey, Radio, Wire};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::time::Duration;
use stick::{Kind, LinkMode};
use telegram::Security;
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio::time::Instant;
use wyrm_core::meta::{ActionResult, Writable};
use wyrm_core::{ActionMeta, NodeMeta, Perm, Status, TypeCode, Value};
use wyrm_link_mbus::book::{self, Book, HdrField};
use wyrm_link_mbus::bus::Cycle;
use wyrm_link_mbus::records::{Address, Id, Telegram};
use wyrm_link_mbus::units::Manufacturer;
use wyrm_link_mbus::Indexed;
use wyrm_link_sdk::driver::params::{field, ParamSpec};
// Traits (type namespace) beside the derive macros of the same name.
use wyrm_link_sdk::driver::{
    branch, Arrival, Driver, DriverError, FolderImport, Framework, Level, Params, PointId, Target,
};
use wyrm_link_sdk::{Args, LinkError, Params, Secret};

/// The `wmbus` link: the framework running [`WmbusDriver`].
pub type Wmbus = Framework<WmbusDriver>;

/// How often a point reads the table, when `poll_s` is not given.
pub const POLL_S: f64 = 10.0;
/// The poll period of points made from a book, when `poll_s` is not given.
pub const BOOK_POLL_S: f64 = POLL_S;
/// Decoded telegrams of different kinds kept per meter.
const KINDS: usize = 4;
/// Bound on the actions (they read the table, nothing goes on the air).
const ACTION_MS: u32 = 10_000;
/// Device arrivals queued by `take_heard` before the framework takes them.
const ADDS: usize = 1024;
/// How often a device checks that its meter is still heard.
const PING: Duration = Duration::from_secs(5);

/// A receiver stick on a serial port, or behind a serial-to-TCP bridge.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct StickConn {
    #[param(
        display = "Serial port",
        placeholder = "/dev/ttyUSB0",
        desc = "the stick's serial port, or tcp://host:port of a serial-to-TCP bridge (ser2net)",
        dest
    )]
    pub serial_port: String,
    #[param(enum, default = "c1_t1", display = "Link mode")]
    pub link_mode: LinkMode,
    /// Add every meter heard for the first time as a device.
    #[param(default = false, display = "Add meters heard")]
    pub auto_add: bool,
    /// Bound on each answer of the stick while it is set up.
    #[param(default = 3000, min = 100, max = 30000, display = "Timeout (ms)")]
    pub timeout_ms: u32,
}

/// A TCP server that sends telegrams as lines of hex.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct HexConn {
    #[param(display = "Host", placeholder = "127.0.0.1", dest)]
    pub host: String,
    #[param(default = 2000, min = 1, display = "Port", dest)]
    pub port: u16,
    #[param(default = false, display = "Add meters heard")]
    pub auto_add: bool,
    #[param(default = 3000, min = 100, max = 30000, display = "Timeout (ms)")]
    pub timeout_ms: u32,
}

/// A connection: one receiver.
#[derive(Debug, Clone, PartialEq, Params)]
pub enum Conn {
    #[param(name = "im871a_connection", display = "iM871A stick")]
    Im871a(StickConn),
    #[param(name = "amb8465_connection", display = "AMB8465 stick")]
    Amb8465(StickConn),
    #[param(name = "hex_tcp_connection", display = "Hex telegrams over TCP")]
    Hex(HexConn),
}

impl Conn {
    fn timeout(&self) -> Duration {
        let ms = match self {
            Conn::Im871a(c) | Conn::Amb8465(c) => c.timeout_ms,
            Conn::Hex(c) => c.timeout_ms,
        };
        Duration::from_millis(ms.into())
    }

    fn auto_add(&self) -> bool {
        match self {
            Conn::Im871a(c) | Conn::Amb8465(c) => c.auto_add,
            Conn::Hex(c) => c.auto_add,
        }
    }
}

/// The fields of a meter but its key.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct DevFields {
    #[param(
        display = "Identification number",
        placeholder = "12345678",
        desc = "the 8 digits of the meter's identification number (its address)"
    )]
    pub id: String,
    #[param(
        default = "",
        display = "Manufacturer",
        placeholder = "KAM",
        desc = "the 3 letters of the manufacturer; empty: any meter with this number"
    )]
    pub manufacturer: String,
    #[param(
        default = 3600.0,
        min = 10.0,
        max = 604800.0,
        display = "Stale after (s)",
        desc = "the meter's values fail when no telegram came for this long"
    )]
    pub stale_s: f64,
    #[param(
        default = false,
        display = "Accept plain telegrams",
        desc = "with a key: also take telegrams of the meter that are not encrypted"
    )]
    pub accept_plain: bool,
}

/// A meter: its fields, its address and its key.
#[derive(Debug, Clone, PartialEq)]
pub struct Dev {
    pub p: DevFields,
    pub id: Id,
    pub manufacturer: Option<Manufacturer>,
    pub key: Option<Key>,
}

fn key_spec() -> ParamSpec {
    ParamSpec::new("key", TypeCode::String)
        .default("")
        .secret()
        .display("AES key")
        .desc("the meter's AES-128 key: 32 hex digits; empty: the meter does not encrypt")
}

/// The manufacturer code of three letters (EN 13757-3 §5.6).
pub fn manufacturer_of(text: &str) -> Option<Manufacturer> {
    let mut code: u16 = 0;
    let mut n = 0;
    for c in text.trim().chars() {
        let c = c.to_ascii_uppercase();
        if !c.is_ascii_uppercase() {
            return None;
        }
        code = (code << 5) | (u16::from(u8::try_from(c).ok()?) - 64);
        n += 1;
    }
    (n == 3).then_some(Manufacturer(code))
}

impl Params for Dev {
    fn schema() -> Vec<ParamSpec> {
        let mut s = DevFields::schema();
        s.insert(2.min(s.len()), key_spec());
        s
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let mut p = DevFields::from_map(m)?;
        let digits = p.id.trim().to_ascii_uppercase();
        let id = Id::parse(&digits).ok_or_else(|| {
            LinkError::invalid_parameter("id: 8 digits of the identification number")
        })?;
        p.id = digits;
        let manufacturer = match p.manufacturer.trim() {
            "" => None,
            t => Some(manufacturer_of(t).ok_or_else(|| {
                LinkError::invalid_parameter("manufacturer: 3 letters (KAM), or empty")
            })?),
        };
        p.manufacturer = manufacturer.map(|m| m.to_string()).unwrap_or_default();
        let key = Secret::new(field::string(m, "key")?.into_bytes());
        let key = match key.expose_str().map(str::trim) {
            None | Some("") => None,
            Some(t) => Some(Key::parse(t).ok_or_else(|| {
                LinkError::invalid_parameter("key: 32 hex digits (16 bytes), or empty")
            })?),
        };
        Ok(Dev {
            p,
            id,
            manufacturer,
            key,
        })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        let mut m = self.p.to_map();
        let key = self.key.as_ref().map(Key::hex).unwrap_or_default();
        m.insert("key".into(), Value::Str(key));
        m
    }
}

impl Dev {
    fn stale(&self) -> Duration {
        Duration::from_secs_f64(self.p.stale_s)
    }

    /// The records of a frame of the meter. With a key a telegram in plain is not
    /// taken unless `accept_plain`.
    fn read(&self, f: &[u8]) -> Result<Telegram, String> {
        let (dll, rest) = frame::parse(f).map_err(|e| e.to_string())?;
        let d = telegram::decode(&dll, rest, self.key.as_ref()).map_err(|e| e.to_string())?;
        if self.key.is_some() && d.security == Security::None && !self.p.accept_plain {
            return Err(telegram::DecodeError::Plain.to_string());
        }
        Ok(d.telegram)
    }
}

wyrm_core::name_enum! {
    /// A field of the radio a point can read (`radio.<field>`).
    pub enum RadioField as "radio field" without codec {
        Rssi => "rssi",
        Telegrams => "telegrams",
    }
}

impl RadioField {
    pub const PREFIX: &'static str = "radio.";
}

/// What a point reads.
#[derive(Debug, Clone, PartialEq)]
pub enum Selector {
    Header(HdrField),
    Radio(RadioField),
    Record(Address),
}

/// One point: a record of the meter's telegrams, a header field or a
/// field of the radio.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    /// As entered: a DIB+VIB in upper case hex, `hdr.<field>` or
    /// `radio.<field>`.
    pub record: String,
    /// The n-th record with this address, from 1.
    pub occurrence: u32,
    pub poll_s: f64,
    pub scale: f64,
    /// The unit shown; `None`: the record's.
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
                    "the record's DIB+VIB in hex (as the register book shows it), a header \
                     field (hdr.id, hdr.manufacturer, hdr.version, hdr.medium, \
                     hdr.access_number, hdr.status) or a radio field (radio.rssi, \
                     radio.telegrams)",
                )
                .display("Record"),
            ParamSpec::new("occurrence", TypeCode::Number)
                .default(1u64)
                .bounds(1.0, 1000.0)
                .desc("the n-th record with this DIB+VIB")
                .display("Occurrence"),
            ParamSpec::new("poll_s", TypeCode::Number)
                .default(POLL_S)
                .bounds(0.1, 86_400.0)
                .desc("how often the point reads the meter's last telegrams (nothing is sent)")
                .display("Read every (s)"),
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

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        let text = field::string(m, "record")?.trim().to_owned();
        let bad = |why: String| LinkError::invalid_parameter(format!("record: {why}"));
        let selector = if let Some(name) = text.strip_prefix(HdrField::PREFIX) {
            Selector::Header(
                HdrField::from_name(name)
                    .ok_or_else(|| bad(format!("{text:?}: one of {:?}", HdrField::NAMES)))?,
            )
        } else if let Some(name) = text.strip_prefix(RadioField::PREFIX) {
            Selector::Radio(
                RadioField::from_name(name)
                    .ok_or_else(|| bad(format!("{text:?}: one of {:?}", RadioField::NAMES)))?,
            )
        } else if text.is_empty() {
            return Err(bad("required".into()));
        } else {
            Selector::Record(Address::parse(&text).map_err(|e| bad(e.to_string()))?)
        };
        let record = match &selector {
            Selector::Record(a) => a.hex(),
            Selector::Header(_) | Selector::Radio(_) => text,
        };
        let unit = field::string(m, "unit")?;
        Ok(Point {
            record,
            occurrence: field::int(m, "occurrence")?,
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
}

/// What a device has read of its meter's telegrams.
struct Seen {
    /// The last telegram read (its number in the table).
    upto: u64,
    /// The last telegram of each kind (by its record addresses) and when
    /// it came, the newest last.
    kinds: VecDeque<(Instant, Telegram)>,
    /// All of them as one read cycle, newest first.
    index: Option<Arc<Indexed>>,
    /// Why the last telegram could not be read.
    error: Option<String>,
}

impl Seen {
    fn new() -> Seen {
        Seen {
            upto: 0,
            kinds: VecDeque::new(),
            index: None,
            error: None,
        }
    }

    fn keep(&mut self, at: Instant, t: Telegram) {
        let shape = |t: &Telegram| -> Vec<Vec<u8>> {
            t.records.iter().map(|r| r.address.bytes.to_vec()).collect()
        };
        let s = shape(&t);
        if let Some(i) = self.kinds.iter().position(|(_, k)| shape(k) == s) {
            self.kinds.remove(i);
        }
        if self.kinds.len() >= KINDS {
            self.kinds.pop_front();
        }
        self.kinds.push_back((at, t));
        self.reindex();
    }

    /// Forget the kinds that came more than `stale` before `now`: a meter
    /// that goes on sending another kind, or telegrams that cannot be
    /// read, does not keep their values.
    fn expire(&mut self, now: Instant, stale: Duration) {
        let before = self.kinds.len();
        self.kinds
            .retain(|(at, _)| now.saturating_duration_since(*at) <= stale);
        if self.kinds.len() != before {
            self.reindex();
        }
    }

    fn reindex(&mut self) {
        self.index = (!self.kinds.is_empty()).then(|| {
            Arc::new(Indexed::new(Cycle {
                telegrams: self.kinds.iter().rev().map(|(_, t)| t.clone()).collect(),
                truncated: false,
            }))
        });
    }
}

type SeenKey = (MeterKey, Option<String>, Duration, bool);

fn seen_key(k: MeterKey, dev: &Dev) -> SeenKey {
    let key = dev.key.as_ref().map(Key::hex);
    (k, key, dev.stale(), dev.p.accept_plain)
}

/// The open receiver as the driver holds it.
pub struct Transport {
    radio: Radio,
    /// By meter, key, `stale_s` and `accept_plain`: two devices of one meter with other
    /// keys read apart.
    seen: HashMap<SeenKey, Seen>,
    /// Meters some device of this connection reads.
    known: HashSet<MeterKey>,
    adds_tx: mpsc::Sender<Arrival<Dev>>,
    adds_rx: mpsc::Receiver<Arrival<Dev>>,
}

/// The meter of `dev` in the table, with its key: by number and
/// manufacturer, or by number alone (the one heard last).
fn find(air: &radio::Air, dev: &Dev) -> Option<MeterKey> {
    match dev.manufacturer {
        Some(m) => air.meters.contains_key(&(dev.id, m)).then_some((dev.id, m)),
        None => air
            .meters
            .iter()
            .filter(|((id, _), _)| *id == dev.id)
            .max_by_key(|(_, e)| e.last().map(|f| f.at))
            .map(|(k, _)| *k),
    }
}

/// A device's state of its meter, after reading the telegrams it has not
/// read yet.
fn refresh<'t>(t: &'t mut Transport, dev: &Dev) -> Result<(MeterKey, &'t Seen), DriverError> {
    if let Some(why) = t.radio.closed() {
        return Err(DriverError::Transport(why));
    }
    let air = t.radio.air();
    let k =
        find(&air, dev).ok_or_else(|| DriverError::Device("the meter is not heard yet".into()))?;
    t.known.insert(k);
    let entry = air
        .meters
        .get(&k)
        .ok_or_else(|| DriverError::Device("the meter is not heard yet".into()))?;
    let sk = seen_key(k, dev);
    let seen = t.seen.entry(sk.clone()).or_insert_with(Seen::new);
    let upto = seen.upto;
    for f in entry.frames.iter().filter(|f| f.seq > upto) {
        seen.upto = f.seq;
        match dev.read(&f.bytes) {
            Ok(telegram) => {
                seen.keep(f.at, telegram);
                seen.error = None;
            }
            Err(e) => seen.error = Some(e),
        }
    }
    seen.expire(Instant::now(), dev.stale());
    let last = entry.last().map(|f| f.at);
    drop(air);
    let seen = t
        .seen
        .get(&sk)
        .ok_or_else(|| DriverError::Device("the meter is not heard yet".into()))?;
    if let Some(at) = last {
        let age = at.elapsed();
        if age > dev.stale() {
            return Err(DriverError::Device(format!(
                "no telegram from the meter for {} s",
                age.as_secs()
            )));
        }
    }
    if seen.index.is_none() {
        return Err(DriverError::Device(
            seen.error
                .clone()
                .unwrap_or_else(|| "no telegram of the meter read yet".into()),
        ));
    }
    Ok((k, seen))
}

/// A point's value from what the device has read.
fn answer(t: &Transport, k: &MeterKey, seen: &Seen, p: &Point) -> Result<Value, DriverError> {
    let index = seen
        .index
        .as_ref()
        .ok_or_else(|| DriverError::Device("no telegram of the meter read yet".into()))?;
    let v = match &p.selector {
        Selector::Header(f) => index
            .cycle
            .telegrams
            .first()
            .and_then(|t| f.value(&t.header))
            .ok_or_else(|| DriverError::Point(format!("the telegram has no {}", f.name())))?,
        Selector::Radio(f) => {
            let air = t.radio.air();
            let e = air
                .meters
                .get(k)
                .ok_or_else(|| DriverError::Device("the meter is not heard yet".into()))?;
            match f {
                RadioField::Rssi => e
                    .last()
                    .and_then(|f| f.rssi)
                    .map(|r| Value::Int(r.into()))
                    .ok_or_else(|| DriverError::Point("the receiver gives no RSSI".into()))?,
                RadioField::Telegrams => Value::UInt(e.count),
            }
        }
        Selector::Record(a) => {
            let r = index.record(&a.bytes, p.occurrence, None).ok_or_else(|| {
                DriverError::Point(format!(
                    "no record {} (occurrence {}) in the meter's telegrams",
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

/// The device a heard meter becomes: `meter_<id>`, by number and
/// manufacturer, with `key` if given.
fn arrival(t: &Transport, k: &MeterKey, key: Option<&str>) -> Option<Arrival<Dev>> {
    let (id, m) = k;
    let display = t
        .radio
        .air()
        .meters
        .get(k)
        .map(|e| format!("{} {} ({})", e.dll.medium().name(), id, m));
    let mut params = BTreeMap::from([
        ("id".to_owned(), Value::Str(id.to_string())),
        ("manufacturer".to_owned(), Value::Str(m.to_string())),
    ]);
    if let Some(key) = key {
        params.insert("key".to_owned(), Value::Str(key.to_owned()));
    }
    let name = format!("meter_{}", id.to_string().to_ascii_lowercase());
    match Dev::from_value(&Value::Map(params)) {
        Ok(dev) => Some(Arrival { name, dev, display }),
        Err(e) => {
            tracing::warn!(device = %name, "meter heard, not added: {e}");
            None
        }
    }
}

/// `heard_meters`.
#[derive(Args)]
struct HeardMeters {
    #[param(
        display = "Only new",
        default = false,
        desc = "Only meters no device of this receiver reads yet."
    )]
    only_new: bool,
}

/// `take_heard` (`add_*` names are the framework's).
#[derive(Args)]
struct AddHeard {
    #[param(
        display = "Select",
        default = String::from("*"),
        desc = "* for every meter heard that no device reads yet, or identification numbers separated by commas."
    )]
    select: String,
    #[param(
        display = "AES key",
        secret,
        desc = "The key of every meter added (32 hex digits); empty: none (edit each device later)."
    )]
    key: Option<Secret>,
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
    #[param(display = "Read every (s)", min = 0.1, max = 86_400.0)]
    poll_s: Option<f64>,
}

/// The answer of `create_from_book`, as `convert_folder` takes it.
#[derive(Args)]
struct BookFolder {
    folder: Value,
    merge: bool,
    overwrite: bool,
    report: BTreeMap<String, Value>,
}

wyrm_core::name_enum! {
    /// The columns of `heard_meters`, in order.
    enum HeardColumn as "heard column" without codec {
        Id => "id",
        Manufacturer => "manufacturer",
        Medium => "medium",
        Version => "version",
        Security => "security",
        Rssi => "rssi",
        Telegrams => "telegrams",
        AgeS => "age_s",
        Known => "known",
        Note => "note",
    }
}

fn table_of(
    rows: Vec<Value>,
    columns: impl Iterator<Item = &'static str>,
) -> BTreeMap<String, Value> {
    BTreeMap::from([
        (
            "columns".to_owned(),
            Value::Array(columns.map(|c| Value::Str(c.into())).collect()),
        ),
        ("rows".to_owned(), Value::Array(rows)),
    ])
}

fn heard_meters(t: &Transport, only_new: bool) -> Value {
    let air = t.radio.air();
    let mut meters: Vec<(&MeterKey, &radio::Entry)> = air
        .meters
        .iter()
        .filter(|(k, _)| !only_new || !t.known.contains(*k))
        .collect();
    meters.sort_by_key(|((id, m), _)| (id.to_string(), m.0));
    let rows = meters
        .into_iter()
        .map(|(k, e)| {
            let last = e.last();
            let (security, note) = match &e.peeked {
                Ok(p) => (
                    Value::from(p.security.name()),
                    p.inner.as_ref().map_or(Value::Null, |i| {
                        Value::Str(format!("carries meter {} ({})", i.id, i.manufacturer))
                    }),
                ),
                Err(why) => (Value::Null, Value::Str(why.clone())),
            };
            let cells: [Value; 10] = [
                Value::Str(k.0.to_string()),
                Value::Str(k.1.to_string()),
                Value::from(e.dll.medium().name()),
                Value::UInt(e.dll.version().into()),
                security,
                last.and_then(|f| f.rssi)
                    .map_or(Value::Null, |r| Value::Int(r.into())),
                Value::UInt(e.count),
                last.map_or(Value::Null, |f| Value::UInt(f.at.elapsed().as_secs())),
                Value::Bool(t.known.contains(k)),
                note,
            ];
            Value::Map(
                HeardColumn::ALL
                    .iter()
                    .zip(cells)
                    .map(|(c, v)| (c.name().to_owned(), v))
                    .collect(),
            )
        })
        .collect();
    let mut out = table_of(rows, HeardColumn::ALL.iter().map(|c| c.name()));
    out.insert("receiver".to_owned(), Value::Str(t.radio.info.clone()));
    out.insert("telegrams".to_owned(), Value::UInt(air.telegrams));
    out.insert("bad".to_owned(), Value::UInt(air.bad));
    Value::Map(out)
}

fn add_heard(t: &mut Transport, a: AddHeard) -> Result<Value, LinkError> {
    let picked: Vec<String> = a
        .select
        .split(',')
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty())
        .collect();
    let all = picked.is_empty() || picked.iter().any(|s| s == "*");
    let key = match a.key.as_ref().and_then(Secret::expose_str).map(str::trim) {
        None | Some("") => None,
        Some(k) => {
            Key::parse(k).ok_or_else(|| {
                LinkError::invalid_parameter("key: 32 hex digits (16 bytes), or empty")
            })?;
            Some(k.to_owned())
        }
    };
    let keys: Vec<MeterKey> = {
        let air = t.radio.air();
        let mut keys: Vec<MeterKey> = air
            .meters
            .keys()
            .filter(|k| !t.known.contains(*k))
            .filter(|(id, _)| all || picked.contains(&id.to_string()))
            .copied()
            .collect();
        keys.sort_by_key(|(id, m)| (id.to_string(), m.0));
        keys
    };
    let mut adding = Vec::new();
    for k in keys {
        let Some(a) = arrival(t, &k, key.as_deref()) else {
            continue;
        };
        let name = a.name.clone();
        match t.adds_tx.try_send(a) {
            Ok(()) => adding.push(Value::Str(name)),
            Err(e) => tracing::warn!(device = %name, "meter heard, not added: {e}"),
        }
    }
    Ok(Value::Map(BTreeMap::from([(
        "adding".to_owned(),
        Value::Array(adding),
    )])))
}

/// The book of what `dev` has read of its meter.
fn read_book(t: &mut Transport, dev: &Dev) -> Result<Book, LinkError> {
    let (_, seen) = refresh(t, dev).map_err(|e| match e {
        DriverError::Transport(m) => LinkError::new(Status::Disconnected, m),
        e => LinkError::new(Status::NotFound, e.to_string()),
    })?;
    let index = seen
        .index
        .as_ref()
        .ok_or_else(|| LinkError::new(Status::NotFound, "no telegram of the meter read yet"))?;
    Ok(book::build(&index.cycle))
}

fn create_from_book(t: &mut Transport, dev: &Dev, a: CreateFromBook) -> Result<Value, LinkError> {
    let book = read_book(t, dev)?;
    let rows = book.select(&a.select);
    if rows.is_empty() {
        return Err(LinkError::invalid_parameter(format!(
            "select: no row of the book that makes a point matches {:?}",
            a.select
        )));
    }
    let folder = book::folder(
        WmbusDriver::NAME,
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
            Value::Map(BTreeMap::from([("rows".to_owned(), Value::UInt(picked))])),
        ),
    ])))
}

/// `last_telegram`: the meter's last telegram as it came, and what became
/// of it.
fn last_telegram(t: &mut Transport, dev: &Dev) -> Result<Value, LinkError> {
    let read = refresh(t, dev).map(|(k, s)| (k, s.error.clone()));
    let air = t.radio.air();
    let k = find(&air, dev)
        .ok_or_else(|| LinkError::new(Status::NotFound, "the meter is not heard yet"))?;
    let e = air
        .meters
        .get(&k)
        .ok_or_else(|| LinkError::new(Status::NotFound, "the meter is not heard yet"))?;
    let f = e
        .last()
        .ok_or_else(|| LinkError::new(Status::NotFound, "the meter is not heard yet"))?;
    let error = match read {
        Ok((_, e)) => e,
        Err(e) => Some(e.to_string()),
    };
    let security = e.peeked.as_ref().map(|p| p.security).ok();
    Ok(Value::Map(BTreeMap::from([
        (
            "frame".to_owned(),
            Value::Str(wyrm_core::hex::encode_upper(&*f.bytes)),
        ),
        (
            "security".to_owned(),
            security.map_or(Value::Null, |s| Value::from(s.name())),
        ),
        (
            "rssi".to_owned(),
            f.rssi.map_or(Value::Null, |r| Value::Int(r.into())),
        ),
        ("age_s".to_owned(), Value::UInt(f.at.elapsed().as_secs())),
        ("received_us".to_owned(), Value::UInt(f.at_us)),
        ("error".to_owned(), error.map_or(Value::Null, Value::Str)),
    ])))
}

/// The receiver's byte stream: the serial port, or TCP to a bridge.
async fn open_stick(c: &StickConn, baud: u32) -> Result<Box<dyn Wire>, DriverError> {
    match wyrm_core::weburl::split_scheme(c.serial_port.trim()) {
        Some(("tcp", rest)) => {
            let addr = rest.trim_end_matches('/');
            Ok(Box::new(connect(addr, c.timeout_ms).await?))
        }
        Some((scheme, _)) => Err(DriverError::Transport(format!(
            "serial_port: a path, or tcp://host:port (not {scheme}://)"
        ))),
        None => {
            let builder = tokio_serial::new(c.serial_port.trim(), baud)
                .data_bits(tokio_serial::DataBits::Eight)
                .stop_bits(tokio_serial::StopBits::One)
                .parity(tokio_serial::Parity::None)
                .timeout(Duration::from_millis(c.timeout_ms.into()));
            let s = tokio_serial::SerialStream::open(&builder)
                .map_err(|e| DriverError::Transport(format!("open {}: {e}", c.serial_port)))?;
            Ok(Box::new(s))
        }
    }
}

/// A TCP peer silent for this long is probed, then every
/// [`KEEPALIVE_EVERY`]; the system breaks the connection when it answers
/// none of its probes (8 to 10 of them).
const KEEPALIVE_IDLE: Duration = Duration::from_secs(30);
const KEEPALIVE_EVERY: Duration = Duration::from_secs(10);

async fn connect(addr: &str, timeout_ms: u32) -> Result<TcpStream, DriverError> {
    let s = tokio::time::timeout(
        Duration::from_millis(timeout_ms.into()),
        TcpStream::connect(addr),
    )
    .await
    .map_err(|e| DriverError::Transport(format!("connect {addr}: {e}")))?
    .map_err(|e| DriverError::Transport(format!("connect {addr}: {e}")))?;
    if let Err(e) = s.set_nodelay(true) {
        tracing::debug!("nodelay: {e}");
    }
    // the link only listens: without probes a peer that went away without
    // a word (power, network) is never noticed
    let probes = socket2::TcpKeepalive::new()
        .with_time(KEEPALIVE_IDLE)
        .with_interval(KEEPALIVE_EVERY);
    socket2::SockRef::from(&s)
        .set_tcp_keepalive(&probes)
        .map_err(|e| DriverError::Transport(format!("keepalive {addr}: {e}")))?;
    Ok(s)
}

pub struct WmbusDriver;

impl Driver for WmbusDriver {
    const NAME: &'static str = "wmbus";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    type Conn = Conn;
    type Dev = Dev;
    type Point = Point;
    type Transport = Transport;
    type Plan = Plan;

    const FOLDERS: bool = true;
    /// A poll reads what the receiver's task took all along.
    const STALE_WHILE_WAITING: bool = false;

    async fn open(conn: &Conn) -> Result<Transport, DriverError> {
        let (io, kind, mode): (Box<dyn Wire>, Kind, LinkMode) = match conn {
            Conn::Im871a(c) => (open_stick(c, 57_600).await?, Kind::Im871a, c.link_mode),
            Conn::Amb8465(c) => (
                open_stick(c, 9_600).await?,
                Kind::Amb8465 { rssi: false },
                c.link_mode,
            ),
            Conn::Hex(c) => (
                Box::new(connect(&format!("{}:{}", c.host, c.port), c.timeout_ms).await?),
                Kind::Hex,
                LinkMode::T1,
            ),
        };
        let radio = radio::open(io, kind, mode, conn.timeout(), conn.auto_add())
            .await
            .map_err(|e| DriverError::Transport(e.to_string()))?;
        tracing::info!("wireless M-Bus receiver: {}", radio.info);
        let (adds_tx, adds_rx) = mpsc::channel(ADDS);
        Ok(Transport {
            radio,
            seen: HashMap::new(),
            known: HashSet::new(),
            adds_tx,
            adds_rx,
        })
    }

    /// The meter was heard within `stale_s`.
    async fn ping(t: &mut Transport, dev: &Dev) -> Result<(), DriverError> {
        refresh(t, dev).map(|_| ())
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
        let read = refresh(t, dev).map(|(k, _)| k);
        match read {
            Ok(k) => {
                let Some(seen) = t.seen.get(&seen_key(k, dev)) else {
                    return Vec::new();
                };
                plan.points
                    .iter()
                    .map(|(id, p)| (id.clone(), answer(t, &k, seen, p)))
                    .collect()
            }
            Err(e) => plan
                .points
                .iter()
                .map(|(id, _)| (id.clone(), Err(e.clone())))
                .collect(),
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
            "wireless M-Bus points are read only: the receiver sends nothing".into(),
        ))
    }

    fn point_meta(p: &Point) -> NodeMeta {
        let (text, unit) = match &p.selector {
            Selector::Header(f) => (f.is_text(), ""),
            Selector::Radio(RadioField::Rssi) => (false, "dBm"),
            Selector::Radio(RadioField::Telegrams) => (false, ""),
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

    fn ping_period(_dev: &Dev) -> Option<Duration> {
        Some(PING)
    }

    /// Bound on opening (the stick's set-up takes three answers) and on a
    /// ping (a look-up).
    fn io_timeout(conn: &Conn) -> Duration {
        conn.timeout() * 3 + Duration::from_secs(2)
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

    /// Every receiver takes the meters it hears as devices (`take_heard`,
    /// `auto_add`).
    fn listens(_conn: &Conn) -> bool {
        true
    }

    async fn arrivals(t: &mut Transport) -> Result<Arrival<Dev>, DriverError> {
        loop {
            tokio::select! {
                a = t.adds_rx.recv() => {
                    return a.ok_or_else(|| DriverError::Transport("the queue of meters to add closed".into()));
                }
                k = t.radio.new_meters.recv() => {
                    let k = k.ok_or_else(|| DriverError::Transport("the receiver stopped".into()))?;
                    if t.known.contains(&k) {
                        continue;
                    }
                    if let Some(a) = arrival(t, &k, None) {
                        return Ok(a);
                    }
                }
            }
        }
    }

    fn reads_folder(action: &str) -> bool {
        action == "create_from_book"
    }

    fn actions(level: Level, _kind: &str) -> Vec<(&'static str, ActionMeta)> {
        let map = ActionResult::Type(TypeCode::Map);
        match level {
            Level::Connection => vec![
                (
                    "heard_meters",
                    HeardMeters::action()
                        .level(Perm::Read)
                        .display("Meters heard")
                        .timeout_ms(ACTION_MS)
                        .result(map.clone()),
                ),
                (
                    "take_heard",
                    AddHeard::action()
                        .level(Perm::Config)
                        .display("Add meters heard")
                        .timeout_ms(ACTION_MS)
                        .result(map),
                ),
            ],
            Level::Device => vec![
                (
                    "read_register_book",
                    <()>::action()
                        .level(Perm::Read)
                        .display("Read register book")
                        .timeout_ms(ACTION_MS)
                        .result(map.clone()),
                ),
                (
                    "create_from_book",
                    CreateFromBook::action()
                        .level(Perm::Config)
                        .display("Create points from book")
                        .timeout_ms(ACTION_MS)
                        .result(map.clone()),
                ),
                (
                    "last_telegram",
                    <()>::action()
                        .level(Perm::Read)
                        .display("Last telegram")
                        .timeout_ms(ACTION_MS)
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
            (Target::Connection, "heard_meters") => {
                let a = HeardMeters::decode(args)?;
                Ok(heard_meters(t, a.only_new))
            }
            (Target::Connection, "take_heard") => add_heard(t, AddHeard::decode(args)?),
            (Target::Device { dev, .. }, "read_register_book") => {
                <()>::decode(args)?;
                Ok(read_book(t, dev)?.table())
            }
            (Target::Device { dev, .. }, "create_from_book") => {
                create_from_book(t, dev, CreateFromBook::decode(args)?)
            }
            (Target::Device { dev, .. }, "last_telegram") => {
                <()>::decode(args)?;
                last_telegram(t, dev)
            }
            _ => Err(LinkError::not_supported(format!("action {action}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manufacturer_letters_round_trip() {
        let m = manufacturer_of("kam").unwrap();
        assert_eq!(m.0, 0x2C2D);
        assert_eq!(m.to_string(), "KAM");
        assert!(manufacturer_of("KA").is_none());
        assert!(manufacturer_of("K4M").is_none());
    }

    /// A peer that goes away without a word breaks the connection.
    #[tokio::test]
    async fn tcp_receivers_are_probed() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let s = connect(&l.local_addr().unwrap().to_string(), 1000)
            .await
            .unwrap();
        let s = socket2::SockRef::from(&s);
        assert!(s.keepalive().unwrap());
        assert_eq!(s.tcp_keepalive_time().unwrap(), KEEPALIVE_IDLE);
        assert_eq!(s.tcp_keepalive_interval().unwrap(), KEEPALIVE_EVERY);
    }

    #[test]
    fn a_device_needs_an_id_and_a_good_key() {
        let dev = |kv: &[(&str, &str)]| {
            Dev::from_value(&Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), Value::from(*v)))
                    .collect(),
            ))
        };
        let d = dev(&[("id", "76348799"), ("manufacturer", "kam")]).unwrap();
        assert_eq!(d.p.manufacturer, "KAM");
        assert!(d.key.is_none());
        let d = dev(&[
            ("id", "76348799"),
            ("key", "28F64A24988064A079AA2C807D6102AE"),
        ])
        .unwrap();
        assert!(d.key.is_some());
        assert_eq!(
            d.to_map().get("key"),
            Some(&Value::from("28F64A24988064A079AA2C807D6102AE"))
        );
        assert!(dev(&[("id", "7634")]).is_err());
        assert!(dev(&[("id", "76348799"), ("key", "28F64A")]).is_err());
        assert!(dev(&[("id", "76348799"), ("manufacturer", "KA")]).is_err());
        let keyspec = Dev::schema().into_iter().find(|s| s.name == "key").unwrap();
        assert!(keyspec.secret);
    }

    #[test]
    fn three_kinds_of_receiver() {
        let kinds: Vec<&str> = Conn::kinds().iter().map(|k| k.id).collect();
        assert_eq!(
            kinds,
            vec![
                "im871a_connection",
                "amb8465_connection",
                "hex_tcp_connection"
            ]
        );
        let mut m = BTreeMap::new();
        m.insert("serial_port".to_string(), Value::Str("/dev/ttyUSB0".into()));
        let c = Conn::from_kind_value("im871a_connection", &Value::Map(m)).unwrap();
        let Conn::Im871a(s) = &c else { panic!("{c:?}") };
        assert_eq!(s.link_mode, LinkMode::C1T1);
        assert!(!s.auto_add);
    }

    #[test]
    fn points_name_records_headers_and_radio_fields() {
        let p = |r: &str| {
            Point::from_value(&Value::Map(BTreeMap::from([(
                "record".to_owned(),
                Value::from(r),
            )])))
        };
        assert_eq!(p("0c13").unwrap().record, "0C13");
        assert_eq!(
            p("radio.rssi").unwrap().selector,
            Selector::Radio(RadioField::Rssi)
        );
        assert_eq!(
            p("hdr.id").unwrap().selector,
            Selector::Header(HdrField::Id)
        );
        assert!(p("radio.snr").is_err());
        assert!(p("").is_err());
        assert_eq!(
            WmbusDriver::point_meta(&p("radio.rssi").unwrap()).unit,
            Some(wyrm_core::meta::TextOrCode::Text("dBm".into()))
        );
    }
}
