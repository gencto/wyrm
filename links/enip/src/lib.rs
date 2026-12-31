//! EtherNet/IP connector (CIP explicit messaging) on the driver framework
//! (ADR 0004, ADR 0067): the tags of Allen-Bradley Logix controllers
//! (ControlLogix, CompactLogix, GuardLogix; Logix-compatible Omron NJ/NX
//! and Micro800) by name, and the attributes of any EtherNet/IP device.
//!
//! Tree: `<conn>/<device>/[<folder>/…]<point>`; kinds [`Conn`] (one
//! encapsulation session: host, port 44818) → [`Dev`] (one CIP target
//! behind it, by its route: `1,0` = backplane, slot 0; connected or
//! unconnected messaging) → [`Point`] (a tag path `Program:Main.Motor[3].
//! Speed`, `Flags.5`, or a CIP attribute `@1/1/7`, with a data type). The
//! framework owns states, scheduling, edits, polling, read-back writes and
//! the quality ladder; this crate does the protocol, with its own codec
//! ([`encap`], [`cip`], [`path`], [`value`]) and session ([`client`]):
//!
//! * reads: a poll group's points are packed into Multiple Service
//!   Packets of Read Tag / Get Attribute Single that fit the connection's
//!   size (replies estimated from each point's size, learned from its
//!   first answer); an embedded service's status fails its point only; a
//!   reply too large for the packet is read alone by Read Tag Fragmented.
//!   A target that does not know the Multiple Service Packet is read
//!   service by service.
//! * writes: Write Tag (Fragmented) with the type the controller
//!   answered; a bit of an integer and an element of a BOOL array by
//!   Read-Modify-Write Tag; a STRING with its `LEN`; an attribute by Set
//!   Attribute Single. The framework reads the point back.
//! * register book (ADR 0059): `read_register_book` lists the
//!   controller's (and its programs') tags with UDTs expanded through
//!   their templates; `create_from_book` makes a folder of points of the
//!   rows it picks ([`book`]).
//!
//! Error classes ([`DriverError`]): a broken session, an encapsulation
//! status, a garbled reply → `Transport` (reconnect with backoff); no
//! reply in time, a refused Forward Open → `Device`; a CIP status of a
//! point's service → `Point` with its text.
//!
//! * PCCC ([`pccc`]): a device with `protocol: pccc` reads and writes the
//!   data table addresses of SLC 500, MicroLogix and PLC-5 controllers
//!   (`N7:0`, `B3/37`, `T4:0.ACC`) by Execute PCCC, the points of a file
//!   read in runs of one command.
//! * whole structures ([`layout`]): `dtype: struct` reads a UDT as a map
//!   by its template and writes it whole.
//!
//! Not supported: CIP I/O (implicit, class 1), CIP Security, the adapter
//! (server) side, alarms.

#![forbid(unsafe_code)]

pub mod book;
pub mod cip;
pub mod client;
pub mod encap;
pub mod layout;
pub mod path;
pub mod pccc;
#[cfg(feature = "sim")]
pub mod sim;
pub mod value;

use book::{Book, Programs};
use cip::{CipType, TagType};
use client::{Diag, Route, Session, Target as ClientTarget};
use path::{Address, AttrPath, TagPath};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use value::{Conv, DType, Shape};
use wyrm_core::meta::{ActionResult, Writable};
use wyrm_core::{ActionMeta, NodeMeta, Perm, Status, TypeCode, Value};
use wyrm_driver_api::params::{field, ParamSpec};
// Traits (type namespace) beside the derive macros of the same name.
use wyrm_driver_api::{
    branch, Args, Counters, Driver, DriverError, FolderImport, Level, LinkError, Outcome,
    ParamEnum, Params, PointId, Target,
};

/// The `enip` link: the framework running [`EnipDriver`].
#[cfg(feature = "native")]
pub type Enip = wyrm_link_sdk::driver::Framework<EnipDriver>;

// Only on wasm32: natively the exports would be bare global `open`/`close`… symbols.
#[cfg(all(feature = "wasm", target_arch = "wasm32"))]
wyrm_link_guest::export_driver!(EnipDriver, tcp);

/// The most bytes one tag read by fragments may have.
pub const MAX_TAG_BYTES: usize = 64 * 1024;
/// The poll period of points made from a book, when `poll_s` is not given.
pub const BOOK_POLL_S: f64 = 1.0;
/// Bound on the book actions.
const BOOK_MS: u32 = 120_000;
/// Bound on `identity` and `read_tag`.
const READ_MS: u32 = 30_000;
/// Requests a poll may spend reading the layouts of its structure points
/// (the symbol list in pages, the templates) the first time.
const LAYOUT_REQUESTS: usize = 128;
/// The reply size assumed for a point of unknown size (a STRING).
const UNKNOWN_BYTES: usize = 88;

/// One encapsulation session.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct Conn {
    #[param(
        display = "Host",
        placeholder = "192.168.1.10",
        dest,
        reach = "tcp",
        port = "port"
    )]
    pub host: String,
    #[param(default = 44818, min = 1, display = "Port", dest)]
    pub port: u16,
    /// Bound on each request (and on each step of connecting).
    #[param(default = 3000, min = 100, max = 30000, display = "Timeout (ms)")]
    pub timeout_ms: u32,
}

impl Conn {
    fn timeout(&self) -> Duration {
        Duration::from_millis(self.timeout_ms.into())
    }
}

/// How a device's requests travel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Messaging {
    /// A class 3 connection (Forward Open), requests in `SendUnitData`.
    Connected,
    /// Every request an Unconnected Send in `SendRRData`.
    Unconnected,
}

/// What the device speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Protocol {
    /// Logix tags (ControlLogix, CompactLogix, Micro800, …).
    Logix,
    /// PCCC data table addresses over Execute PCCC (SLC 500, MicroLogix,
    /// PLC-5).
    Pccc,
}

/// The PCCC command set of a `pccc` device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum PcccCommands {
    /// SLC 500 and MicroLogix: typed logical commands (0xA2, 0xAA, 0xAB).
    Slc,
    /// PLC-5: word range commands (0x01, 0x00, 0x26).
    Plc5,
}

impl PcccCommands {
    fn family(self) -> pccc::Family {
        match self {
            PcccCommands::Slc => pccc::Family::Slc,
            PcccCommands::Plc5 => pccc::Family::Plc5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Ping {
    /// Get Attribute Single of the Identity's status.
    Identity,
    None,
}

/// The fields of a device (one CIP target).
#[derive(Debug, Clone, PartialEq, Params)]
pub struct DevParams {
    #[param(
        default = "1,0",
        display = "Route",
        placeholder = "1,0",
        desc = "port,link pairs from the module at the host: 1,0 = backplane slot 0; empty = that module"
    )]
    pub route: String,
    #[param(enum, default = "connected", display = "Messaging")]
    pub messaging: Messaging,
    /// The connection size asked for in a Large Forward Open; a target
    /// that refuses it gets a Forward Open of 504 bytes.
    #[param(
        default = 4002,
        min = 504,
        max = 4002,
        display = "Connection size (bytes)"
    )]
    pub connection_size: u16,
    #[param(enum, default = "identity", display = "Ping")]
    pub ping: Ping,
    #[param(default = 5.0, min = 0.1, max = 3600.0, display = "Ping rate (s)")]
    pub ping_s: f64,
    #[param(
        default = 50,
        min = 1,
        max = 200,
        display = "Services per packet",
        desc = "reads in one Multiple Service Packet"
    )]
    pub max_services: u16,
    /// Publish an unchanged value again after this long (0 = only on a
    /// change).
    #[param(
        default = 0.0,
        min = 0.0,
        max = 3600.0,
        display = "Republish unchanged values (s)"
    )]
    pub republish_s: f64,
    #[param(
        enum,
        default = "logix",
        display = "Protocol",
        desc = "logix: tags by name; pccc: data table addresses (N7:0) of an SLC 500, MicroLogix or PLC-5"
    )]
    pub protocol: Protocol,
    #[param(
        enum,
        default = "slc",
        display = "PCCC commands",
        desc = "slc: SLC 500 and MicroLogix; plc5: PLC-5 (protocol pccc only)"
    )]
    pub pccc_commands: PcccCommands,
}

/// A device: its fields and its route.
#[derive(Debug, Clone, PartialEq)]
pub struct Dev {
    pub p: DevParams,
    pub route: Route,
}

impl Params for Dev {
    fn schema() -> Vec<ParamSpec> {
        DevParams::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_driver_api::LinkResult<Self> {
        let p = DevParams::from_map(m)?;
        let route = client::route(
            &p.route,
            p.messaging == Messaging::Connected,
            p.connection_size,
        )
        .map_err(|e| LinkError::invalid_parameter(format!("route: {e}")))?;
        Ok(Dev { p, route })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.p.to_map()
    }
}

/// What a point reads.
#[derive(Debug, Clone, PartialEq)]
pub enum Read {
    /// A tag (or the DWORD of a BOOL array's element, the integer of a
    /// bit) and how its answer is read.
    Tag {
        path: TagPath,
        shape: Shape,
    },
    Attr(AttrPath),
    /// A PCCC data table address.
    Pccc(pccc::Addr),
}

/// One point. Hand-written `Params`: the address is parsed and checked
/// against the data type, and the rules cross fields.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    /// The address as entered.
    pub tag: String,
    pub dtype: DType,
    pub count: u16,
    pub poll_s: f64,
    pub scale: f64,
    pub offset: f64,
    pub writable: bool,
    pub unit: String,
    pub addr: Address,
    pub read: Read,
}

impl Point {
    fn conv(&self) -> Conv {
        Conv {
            scale: self.scale,
            offset: self.offset,
        }
    }

    /// The request that reads it.
    fn request(&self) -> Result<Vec<u8>, String> {
        match &self.read {
            Read::Tag { path, shape } => {
                let p = path.epath().map_err(|e| e.to_string())?;
                cip::read_tag(&p, shape.count).map_err(|e| e.to_string())
            }
            Read::Attr(a) => {
                cip::request(cip::GET_ATTRIBUTE_SINGLE, &a.epath(), &[]).map_err(|e| e.to_string())
            }
            Read::Pccc(_) => Err("a PCCC address is read by PCCC commands".into()),
        }
    }

    /// The bytes of its value's data, as far as known before a read.
    fn data_estimate(&self) -> usize {
        let n = usize::from(self.count);
        if let Read::Pccc(a) = &self.read {
            return a.len(self.count);
        }
        match self.dtype.cip().and_then(CipType::size) {
            Some(s)
                if !matches!(
                    self.read,
                    Read::Tag {
                        shape: Shape { bit: Some(_), .. },
                        ..
                    }
                ) =>
            {
                s * n
            }
            _ if self.dtype == DType::Auto && n > 1 => 8 * n,
            _ => UNKNOWN_BYTES,
        }
    }
}

fn check(p: &Point) -> Result<Read, String> {
    if p.scale == 0.0 || !p.scale.is_finite() || !p.offset.is_finite() {
        return Err("scale: must be a finite number other than 0".into());
    }
    let numeric = p.dtype.is_number() || p.dtype == DType::Auto;
    if !numeric && (p.scale != 1.0 || p.offset != 0.0) {
        return Err(format!(
            "scale: {} is not a number; scale and offset apply to numbers only",
            p.dtype.name()
        ));
    }
    let one = || {
        if p.count == 1 {
            Ok(())
        } else {
            Err("count: a bit, a string or a structure is one value".to_owned())
        }
    };
    match &p.addr {
        Address::Pccc(a) => {
            if p.dtype != DType::Auto && p.dtype != a.dtype() {
                return Err(format!(
                    "dtype: {a} is {}; leave the data type auto or set it to that",
                    a.dtype().name()
                ));
            }
            if !a.dtype().is_number() && (p.scale != 1.0 || p.offset != 0.0) {
                return Err(format!(
                    "scale: {a} is {}; scale and offset apply to numbers only",
                    a.dtype().name()
                ));
            }
            if p.count > 1 {
                if !a.arrays() {
                    return Err(format!(
                        "count: {a} is one value (only whole words, floats and longs make arrays)"
                    ));
                }
                if a.len(p.count) > pccc::MAX_DATA {
                    return Err(format!(
                        "count: {} bytes; one PCCC read moves at most {}",
                        a.len(p.count),
                        pccc::MAX_DATA
                    ));
                }
            }
            Ok(Read::Pccc(*a))
        }
        Address::Attr(a) => {
            if matches!(p.dtype, DType::Auto | DType::String | DType::Struct) {
                return Err("dtype: an attribute needs an elementary type or short_string".into());
            }
            if p.dtype == DType::ShortString {
                one()?;
            }
            Ok(Read::Attr(*a))
        }
        Address::Tag(t) => {
            if let Some(bit) = t.bit {
                if !matches!(p.dtype, DType::Auto | DType::Bool) {
                    return Err("dtype: a bit is bool (or auto)".into());
                }
                one()?;
                return Ok(Read::Tag {
                    path: t.without_bit(),
                    shape: Shape {
                        dtype: DType::Auto,
                        count: 1,
                        bit: Some(bit),
                        element: false,
                    },
                });
            }
            if p.dtype == DType::Bool {
                if let Some((dword, bit)) = t.bool_element() {
                    one()?;
                    return Ok(Read::Tag {
                        path: dword,
                        shape: Shape {
                            dtype: DType::Auto,
                            count: 1,
                            bit: Some(bit),
                            element: true,
                        },
                    });
                }
            }
            if matches!(p.dtype, DType::String | DType::ShortString | DType::Struct) {
                one()?;
            }
            Ok(Read::Tag {
                path: t.clone(),
                shape: Shape {
                    dtype: p.dtype,
                    count: p.count,
                    bit: None,
                    element: t.last_index().is_some(),
                },
            })
        }
    }
}

impl Params for Point {
    fn schema() -> Vec<ParamSpec> {
        vec![
            ParamSpec::new("tag", TypeCode::String)
                .placeholder("Program:Main.Motor.Speed")
                .desc("a tag path (Tag, Program:Main.Tag, Tag[3], Udt.Member, Flags.5) or a CIP attribute @class/instance/attribute")
                .display("Tag"),
            ParamSpec::new("dtype", TypeCode::Enum)
                .one_of(DType::NAMES)
                .default("auto")
                .desc("auto: the type the controller answers with (tags only); bool for an element of a BOOL array")
                .display("Data type"),
            ParamSpec::new("count", TypeCode::Number)
                .default(1u64)
                .bounds(1.0, 1000.0)
                .desc("more than 1: that many elements from this one, as an array")
                .display("Elements"),
            ParamSpec::new("poll_s", TypeCode::Number)
                .default(1.0)
                .bounds(0.01, 86_400.0)
                .display("Poll rate (s)"),
            ParamSpec::new("scale", TypeCode::Number)
                .default(1.0)
                .display("Scaling"),
            ParamSpec::new("offset", TypeCode::Number)
                .default(0.0)
                .display("Scaling offset"),
            ParamSpec::new("writable", TypeCode::Bool)
                .default(false)
                .display("Writable"),
            ParamSpec::new("unit", TypeCode::String)
                .default("")
                .display("Unit"),
        ]
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_driver_api::LinkResult<Self> {
        let bad = |e: String| LinkError::invalid_parameter(e);
        let tag = field::string(m, "tag")?.trim().to_owned();
        let addr = Address::parse(&tag).map_err(|e| bad(format!("tag: {e}")))?;
        let mut p = Point {
            tag,
            dtype: field::enumv(m, "dtype")?,
            count: field::int(m, "count")?,
            poll_s: field::f64(m, "poll_s")?,
            scale: field::f64(m, "scale")?,
            offset: field::f64(m, "offset")?,
            writable: field::bool(m, "writable")?,
            unit: field::string(m, "unit")?,
            read: Read::Attr(AttrPath {
                class: 0,
                instance: 0,
                attribute: 0,
            }),
            addr,
        };
        p.read = check(&p).map_err(bad)?;
        Ok(p)
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        BTreeMap::from([
            ("tag".into(), Value::Str(self.tag.clone())),
            ("dtype".into(), Value::from(self.dtype.name())),
            ("count".into(), Value::UInt(self.count.into())),
            ("poll_s".into(), Value::Float(self.poll_s)),
            ("scale".into(), Value::Float(self.scale)),
            ("offset".into(), Value::Float(self.offset)),
            ("writable".into(), Value::Bool(self.writable)),
            ("unit".into(), Value::Str(self.unit.clone())),
        ])
    }
}

/// The read plan of one `(device, poll period)` group.
pub struct Plan {
    points: Vec<(PointId, Point)>,
    /// Each point's request, or why it has none.
    reqs: Vec<Result<Vec<u8>, String>>,
    max_services: usize,
    /// Reply bytes of each point, from its last answer.
    learned: Mutex<HashMap<usize, usize>>,
    /// The target refused the Multiple Service Packet.
    no_multiple: AtomicBool,
    /// Requests of one poll at worst: every point alone, the long ones in
    /// fragments of the smallest connection.
    worst_requests: usize,
    /// Points whose request is the same as an earlier point's (the bits
    /// of one BOOL array word, of one integer): by that first point. They
    /// are answered from its reply, not read again.
    dups: HashMap<usize, Vec<usize>>,
    /// The first point of each of those.
    copy_of: HashMap<usize, usize>,
    /// The PCCC reads of a `pccc` device: whole runs of a file.
    ranges: Vec<Range>,
    /// The points those read.
    by_range: std::collections::HashSet<usize>,
}

/// One PCCC read: `size` bytes of a file from an element, and the points
/// in them by their byte offset.
#[derive(Debug, Clone, PartialEq)]
struct Range {
    at: pccc::At,
    size: usize,
    points: Vec<(usize, usize)>,
}

/// The largest gap of unused bytes a PCCC read spans between two points.
const PCCC_GAP: usize = 32;

/// A point of a PCCC read: its index, address, first byte and length.
type PcccItem = (usize, pccc::Addr, usize, usize);

/// A run being built: where it starts, its bytes from..to of the file,
/// its points.
struct Run {
    at: pccc::At,
    from: usize,
    to: usize,
    points: Vec<(usize, usize)>,
}

impl Run {
    fn range(self) -> Range {
        Range {
            at: self.at,
            size: self.to - self.from,
            points: self.points,
        }
    }
}

/// The PCCC reads of `idx` (points with a PCCC address): per file, in
/// order, a run as long as one command moves.
fn ranges(points: &[(PointId, Point)], idx: &[usize]) -> Vec<Range> {
    let mut by_file: BTreeMap<(u8, u16), Vec<PcccItem>> = BTreeMap::new();
    for &i in idx {
        let Some((_, p)) = points.get(i) else {
            continue;
        };
        let Read::Pccc(a) = p.read else { continue };
        let (t, f) = a.file_key();
        by_file
            .entry((t.code(), f))
            .or_default()
            .push((i, a, a.byte_offset(), a.len(p.count)));
    }
    let mut out = Vec::new();
    for (_, mut list) in by_file {
        list.sort_by_key(|&(i, _, start, _)| (start, i));
        let mut cur: Option<Run> = None;
        for (i, a, start, len) in list {
            let esize = a.file_type.element_size();
            let first = start / esize * esize;
            let end = start + len;
            if let Some(run) = cur.as_mut() {
                // an I/O element is a slot of as many words as its module
                // has: where the next slot's begin is not known here
                let same = !a.file_type.is_io() || a.element == run.at.element;
                if same
                    && end.max(run.to) - run.from <= pccc::MAX_DATA
                    && start <= run.to + PCCC_GAP
                {
                    run.to = run.to.max(end);
                    run.points.push((i, start - run.from));
                    continue;
                }
            }
            if let Some(run) = cur.take() {
                out.push(run.range());
            }
            cur = Some(Run {
                at: pccc::At {
                    file_type: a.file_type,
                    file: a.file,
                    element: u16::try_from(first / esize).unwrap_or(u16::MAX),
                    sub: 0,
                },
                from: first,
                to: end,
                points: vec![(i, start - first)],
            });
        }
        out.extend(cur.map(Run::range));
    }
    out
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl Plan {
    fn new(dev: &Dev, points: &[(PointId, Point)]) -> Plan {
        let pccc_dev = dev.p.protocol == Protocol::Pccc;
        let mut by_range = std::collections::HashSet::new();
        let reqs: Vec<Result<Vec<u8>, String>> = points
            .iter()
            .enumerate()
            .map(|(i, (_, p))| match (&p.read, pccc_dev) {
                (Read::Pccc(a), _) => pccc_family(dev, a).map(|_| {
                    by_range.insert(i);
                    Vec::new()
                }),
                (Read::Tag { path, .. }, true) => Err(format!(
                    "{path}: the device speaks PCCC; a data table address (N7:0) or an attribute \
                     (@class/instance/attribute)"
                )),
                _ => p.request(),
            })
            .collect();
        let mut first: HashMap<&[u8], usize> = HashMap::new();
        let mut dups: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut copy_of = HashMap::new();
        for (i, r) in reqs.iter().enumerate() {
            let Ok(r) = r else { continue };
            if by_range.contains(&i) {
                continue;
            }
            // a structure point decodes by its layout, read before the poll
            if points.get(i).is_some_and(|(_, p)| p.dtype == DType::Struct) {
                continue;
            }
            match first.get(r.as_slice()) {
                Some(&f) => {
                    dups.entry(f).or_default().push(i);
                    copy_of.insert(i, f);
                }
                None => {
                    first.insert(r.as_slice(), i);
                }
            }
        }
        let piece = client::UNCONNECTED_LIMIT - 64;
        let worst_requests = points
            .iter()
            .map(|(_, p)| {
                1 + p
                    .data_estimate()
                    .max(MAX_TAG_BYTES.min(usize::from(p.count) * 8))
                    / piece
            })
            .sum::<usize>()
            + 2
            // a structure point's layout: the symbol list and templates,
            // read once per session
            + if points.iter().any(|(_, p)| p.dtype == DType::Struct) {
                LAYOUT_REQUESTS
            } else {
                0
            };
        Plan {
            points: points.to_vec(),
            reqs,
            max_services: usize::from(dev.p.max_services),
            learned: Mutex::new(HashMap::new()),
            no_multiple: AtomicBool::new(false),
            worst_requests,
            dups,
            copy_of,
            ranges: ranges(points, &by_range.iter().copied().collect::<Vec<_>>()),
            by_range,
        }
    }

    /// Point `i` and the points answered from its reply.
    fn with_dups(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::once(i).chain(self.dups.get(&i).into_iter().flatten().copied())
    }

    /// The reply bytes of point `i`, learned or estimated.
    fn reply_estimate(&self, i: usize) -> usize {
        let data = lock(&self.learned)
            .get(&i)
            .copied()
            .or_else(|| self.points.get(i).map(|(_, p)| p.data_estimate() + 4))
            .unwrap_or(UNKNOWN_BYTES);
        4 + data
    }

    /// The points `todo` in Multiple Service Packets that fit `limit`.
    fn pack(&self, todo: &[usize], limit: usize) -> Vec<Vec<usize>> {
        let mut groups: Vec<Vec<usize>> = Vec::new();
        let mut cur: Vec<usize> = Vec::new();
        let (mut req_lens, mut rep) = (Vec::new(), 0usize);
        for &i in todo {
            let len = self
                .reqs
                .get(i)
                .and_then(|r| r.as_ref().ok())
                .map_or(0, Vec::len);
            let est = self.reply_estimate(i);
            let n = cur.len() + 1;
            let fits = n <= self.max_services
                && cip::multiple_len(req_lens.iter().copied().chain([len])) <= limit
                && 6 + 2 * n + rep + est <= limit;
            if !fits && !cur.is_empty() {
                groups.push(std::mem::take(&mut cur));
                req_lens.clear();
                rep = 0;
            }
            cur.push(i);
            req_lens.push(len);
            rep += est;
        }
        if !cur.is_empty() {
            groups.push(cur);
        }
        groups
    }
}

/// The open session as the driver holds it.
pub struct Transport {
    s: Session,
    /// The type and data bytes each tag answered with, by route and tag.
    types: HashMap<(String, String), (TagType, usize)>,
    /// The last book read of each device while the session is open.
    books: HashMap<String, (Programs, Book)>,
    /// The `DATA` length of STRING-like tags, by route and tag.
    rooms: HashMap<(String, String), usize>,
    /// The layouts of structure points, by route and tag.
    layouts: HashMap<(String, String), layout::Layout>,
    /// Symbol lists read for layouts, by route.
    symbols: HashMap<String, book::SymbolCache>,
    /// The last PCCC transaction number.
    tns: u16,
}

impl Transport {
    /// One request to `route`, its reply's bytes; counted.
    async fn call(&mut self, route: &Route, req: Vec<u8>) -> Result<Vec<u8>, DriverError> {
        let (bytes, rtt) = self.s.request(route, req).await?;
        match cip::reply(&bytes) {
            Ok(r) => {
                let failed = r.status != cip::OK;
                self.s.answered(rtt, failed);
                Ok(bytes)
            }
            Err(e) => {
                self.s.error();
                Err(DriverError::Transport(format!("protocol error: {e}")))
            }
        }
    }

    /// The type and size of a tag: learned from a read, else read now.
    async fn tag_type(
        &mut self,
        dev: &Dev,
        path: &TagPath,
        count: u16,
    ) -> Result<(TagType, usize), DriverError> {
        let key = (dev.route.key.clone(), path.to_string());
        if let Some(t) = self.types.get(&key) {
            return Ok(*t);
        }
        let (ty, data) = self.read_whole(dev, path, count).await?;
        let t = (ty, data.len());
        self.types.insert(key, t);
        Ok(t)
    }

    /// The characters a STRING-like structure other than STRING holds:
    /// its `DATA` member's length, from the templates of the tag's symbol
    /// and members (read once per session).
    async fn string_room(&mut self, dev: &Dev, path: &TagPath) -> Result<usize, DriverError> {
        let key = (dev.route.key.clone(), path.to_string());
        if let Some(&n) = self.rooms.get(&key) {
            return Ok(n);
        }
        let point = |m: String| DriverError::Point(m);
        let room = {
            let kept = self.symbols.entry(dev.route.key.clone()).or_default();
            let mut r = book::Reading::keeping(&mut self.s, &dev.route, kept);
            let ty = layout::type_of(&mut r, path).await.map_err(driver_err)?;
            let id = ty
                .template()
                .ok_or_else(|| point("not a structure".into()))?;
            let (_, t) = r
                .template(id)
                .await
                .map_err(driver_err)?
                .ok_or_else(|| point(format!("no template {id}")))?;
            t.string_capacity()
                .map(usize::from)
                .ok_or_else(|| point(format!("{} is not a STRING-like structure", t.name)))?
        };
        self.rooms.insert(key, room);
        Ok(room)
    }

    /// The layout of the structure at `path`, from its templates (read
    /// once per session).
    async fn layout(&mut self, dev: &Dev, path: &TagPath) -> Result<&layout::Layout, DriverError> {
        let key = (dev.route.key.clone(), path.to_string());
        if !self.layouts.contains_key(&key) {
            let l = {
                let kept = self.symbols.entry(dev.route.key.clone()).or_default();
                let mut r = book::Reading::keeping(&mut self.s, &dev.route, kept);
                layout::resolve(&mut r, path).await.map_err(driver_err)?
            };
            self.layouts.insert(key.clone(), l);
        }
        self.layouts
            .get(&key)
            .ok_or_else(|| DriverError::Point("the layout was read but is not kept".into()))
    }

    /// A tag read by Read Tag, and by fragments when it does not fit one
    /// reply.
    async fn read_whole(
        &mut self,
        dev: &Dev,
        path: &TagPath,
        count: u16,
    ) -> Result<(TagType, Vec<u8>), DriverError> {
        let p = path
            .epath()
            .map_err(|e| DriverError::Point(e.to_string()))?;
        let req = cip::read_tag(&p, count).map_err(|e| DriverError::Point(e.to_string()))?;
        let bytes = self.call(&dev.route, req).await?;
        let r = cip::reply(&bytes).map_err(|e| DriverError::Transport(e.to_string()))?;
        match r.status {
            cip::OK => {
                let (ty, data) =
                    cip::tag_data(r.data).map_err(|e| DriverError::Point(e.to_string()))?;
                Ok((ty, data.to_vec()))
            }
            cip::PARTIAL | cip::TOO_LARGE => self.fragments(dev, &p, count).await,
            _ => Err(DriverError::Point(cip::status_text(r.status, &r.ext))),
        }
    }

    /// Read Tag Fragmented until the whole tag is read.
    async fn fragments(
        &mut self,
        dev: &Dev,
        path: &[u8],
        count: u16,
    ) -> Result<(TagType, Vec<u8>), DriverError> {
        let mut data: Vec<u8> = Vec::new();
        let mut ty = None;
        loop {
            let offset =
                u32::try_from(data.len()).map_err(|e| DriverError::Point(e.to_string()))?;
            let req = cip::read_tag_fragmented(path, count, offset)
                .map_err(|e| DriverError::Point(e.to_string()))?;
            let bytes = self.call(&dev.route, req).await?;
            let r = cip::reply(&bytes).map_err(|e| DriverError::Transport(e.to_string()))?;
            if r.status != cip::OK && r.status != cip::PARTIAL {
                return Err(DriverError::Point(cip::status_text(r.status, &r.ext)));
            }
            let (t, part) = cip::tag_data(r.data).map_err(|e| DriverError::Point(e.to_string()))?;
            ty.get_or_insert(t);
            data.extend_from_slice(part);
            if data.len() > MAX_TAG_BYTES {
                return Err(DriverError::Point(format!(
                    "the tag is longer than {MAX_TAG_BYTES} bytes"
                )));
            }
            if r.status == cip::OK {
                break;
            }
            if part.is_empty() {
                return Err(DriverError::Point("a partial reply without data".into()));
            }
        }
        let ty = ty.ok_or_else(|| DriverError::Point("no reply data".into()))?;
        Ok((ty, data))
    }
}

/// A failed action request as the caller sees it. A broken transport is
/// `disconnected`: the framework reconnects.
fn action_err(e: DriverError) -> LinkError {
    match e {
        DriverError::Transport(m) => LinkError::new(Status::Disconnected, m),
        DriverError::Device(m) => LinkError::timeout(m),
        DriverError::Point(m) => LinkError::invalid_parameter(m),
    }
}

/// A failed book or template read as the driver's error class.
fn driver_err(e: LinkError) -> DriverError {
    match e.status {
        Status::Disconnected => DriverError::Transport(e.message),
        Status::Timeout => DriverError::Device(e.message),
        _ => DriverError::Point(e.message),
    }
}

impl Transport {
    /// One PCCC command made by `req` for a new TNS: the reply's data.
    async fn pccc(
        &mut self,
        dev: &Dev,
        req: impl FnOnce(u16) -> Result<Vec<u8>, pccc::PcccError>,
    ) -> Result<Vec<u8>, DriverError> {
        self.tns = self.tns.wrapping_add(1);
        let tns = self.tns;
        let req = req(tns).map_err(|e| DriverError::Point(e.to_string()))?;
        let bytes = self.call(&dev.route, req).await?;
        let r = cip::reply(&bytes).map_err(|e| DriverError::Transport(e.to_string()))?;
        if let Some(e) = r.error() {
            return Err(DriverError::Point(format!("Execute PCCC: {e}")));
        }
        match pccc::reply(r.data, tns) {
            Ok(d) => Ok(d.to_vec()),
            Err(pccc::PcccError::Status(m)) => Err(DriverError::Point(m)),
            Err(e) => {
                self.s.error();
                Err(DriverError::Transport(e.to_string()))
            }
        }
    }
}

/// The command set that reaches `a` on `dev`, or why none does.
fn pccc_family(dev: &Dev, a: &pccc::Addr) -> Result<pccc::Family, String> {
    if dev.p.protocol != Protocol::Pccc {
        return Err(format!(
            "{a} is a PCCC address: set the device's protocol to pccc"
        ));
    }
    let family = dev.p.pccc_commands.family();
    if family == pccc::Family::Plc5 && a.file_type.is_io() {
        return Err(format!(
            "{a}: a PLC-5 numbers its I/O words and bits in octal, which this link does not read"
        ));
    }
    Ok(family)
}

/// Write a point with a PCCC address.
async fn write_pccc(
    t: &mut Transport,
    dev: &Dev,
    p: &Point,
    a: &pccc::Addr,
    v: &Value,
) -> Result<(), DriverError> {
    let family = pccc_family(dev, a).map_err(DriverError::Point)?;
    if let pccc::Kind::Bit(bit) = a.kind {
        let on = match v {
            Value::Bool(on) => *on,
            _ => return Err(DriverError::Point("expected true or false".into())),
        };
        let (at, width) = pccc::bit_word(a);
        t.pccc(dev, |tns| pccc::write_bit(family, &at, width, bit, on, tns))
            .await?;
        return Ok(());
    }
    let data = pccc::encode(family, a, p.count, v, &p.conv())
        .map_err(|e| DriverError::Point(e.to_string()))?;
    let at = pccc::At::from(a);
    t.pccc(dev, |tns| pccc::write(family, &at, &data, tns))
        .await?;
    Ok(())
}

/// The value of a PCCC point from its range's bytes.
fn pccc_value(
    family: pccc::Family,
    p: &Point,
    bytes: &[u8],
    at: usize,
) -> Result<Value, DriverError> {
    let Read::Pccc(a) = &p.read else {
        return Err(DriverError::Point("no PCCC address".into()));
    };
    let len = a.len(p.count);
    let b = bytes.get(at..at + len).ok_or_else(|| {
        DriverError::Point(format!(
            "{a}: the reply has {} bytes, the point needs {}",
            bytes.len(),
            at + len
        ))
    })?;
    pccc::decode(family, a, p.count, b, &p.conv()).map_err(|e| DriverError::Point(e.to_string()))
}

/// The value of point `i`'s reply; with the bytes to learn.
fn value_of(p: &Point, ty: Option<TagType>, data: &[u8]) -> Result<Value, DriverError> {
    let r = match (&p.read, ty) {
        (Read::Tag { shape, .. }, Some(ty)) => value::decode(ty, data, shape, &p.conv()),
        (Read::Attr(_), _) => value::decode_attr(p.dtype, data, p.count, &p.conv()),
        (Read::Tag { .. }, None) => return Err(DriverError::Point("no type in the reply".into())),
        (Read::Pccc(_), _) => {
            return Err(DriverError::Point("a PCCC point has no CIP reply".into()))
        }
    };
    r.map_err(|e| DriverError::Point(e.to_string()))
}

/// The value of a tag's reply: a structure point by its layout.
fn struct_or_value(
    t: &Transport,
    dev: &Dev,
    p: &Point,
    path: &TagPath,
    ty: TagType,
    data: &[u8],
) -> Result<Value, DriverError> {
    if p.dtype != DType::Struct {
        return value_of(p, Some(ty), data);
    }
    let h = match ty {
        TagType::Struct(h) => h,
        TagType::Atomic(c) => {
            return Err(DriverError::Point(format!(
                "the tag is {}; the data type says struct",
                c.name().to_uppercase()
            )))
        }
    };
    let l = t
        .layouts
        .get(&(dev.route.key.clone(), path.to_string()))
        .ok_or_else(|| DriverError::Point("the structure's layout is not read".into()))?;
    if l.handle != h {
        return Err(DriverError::Point(format!(
            "the tag's structure handle is 0x{h:04X}, its template's 0x{:04X}",
            l.handle
        )));
    }
    l.decode(data)
        .map_err(|e| DriverError::Point(e.to_string()))
}

/// What one point's reply says.
enum Answer {
    Value(Result<Value, DriverError>),
    /// Too large for the packet: read alone by fragments.
    Fragments,
}

/// Read one group of points by a Multiple Service Packet: values into
/// `out`, replies too large into `frag`, every point of a group the target
/// refuses as a packet into `singles`. Returns the error that ends the poll.
async fn poll_multiple(
    t: &mut Transport,
    dev: &Dev,
    plan: &Plan,
    g: &[usize],
    out: &mut [Option<Result<Value, DriverError>>],
    frag: &mut Vec<usize>,
    singles: &mut Vec<usize>,
) -> Option<DriverError> {
    let services: Vec<Vec<u8>> = g
        .iter()
        .filter_map(|&i| plan.reqs.get(i).and_then(|r| r.as_ref().ok()).cloned())
        .collect();
    let req = cip::multiple(&services)
        .and_then(|d| cip::request(cip::MULTIPLE_SERVICE, &cip::router_path(), &d));
    let req = match req {
        Ok(r) => r,
        Err(e) => {
            for &i in g {
                out[i] = Some(Err(DriverError::Point(e.to_string())));
            }
            return None;
        }
    };
    let (bytes, rtt) = match t.s.request(&dev.route, req).await {
        Ok(x) => x,
        Err(e) => {
            for &i in g {
                out[i] = Some(Err(e.clone()));
            }
            return Some(e);
        }
    };
    let parsed = cip::reply(&bytes).and_then(|r| {
        let parts = if matches!(r.status, cip::OK | cip::EMBEDDED) {
            cip::split_multiple(r.data)?
        } else {
            Vec::new()
        };
        Ok((r.status, r.ext.clone(), parts))
    });
    let (status, ext, parts) = match parsed {
        Ok(x) => x,
        Err(e) => {
            t.s.error();
            let e = DriverError::Transport(format!("protocol error: {e}"));
            for &i in g {
                out[i] = Some(Err(e.clone()));
            }
            return Some(e);
        }
    };
    if status == cip::NOT_SUPPORTED {
        t.s.answered(rtt, true);
        tracing::debug!("enip: no Multiple Service Packet; one service per request");
        plan.no_multiple.store(true, Ordering::Relaxed);
        singles.extend_from_slice(g);
        return None;
    }
    if !matches!(status, cip::OK | cip::EMBEDDED) || parts.len() != g.len() {
        t.s.answered(rtt, true);
        let e = if parts.len() == g.len() {
            cip::status_text(status, &ext)
        } else {
            format!("{} replies to {} services", parts.len(), g.len())
        };
        for &i in g {
            out[i] = Some(Err(DriverError::Point(e.clone())));
        }
        return None;
    }
    t.s.answered(rtt, status != cip::OK);
    for (&i, part) in g.iter().zip(parts) {
        answer_all(t, plan, dev, i, part, out, frag);
    }
    None
}

/// Point `i`'s reply as its value and the values of the points answered
/// from it.
fn answer_all(
    t: &mut Transport,
    plan: &Plan,
    dev: &Dev,
    i: usize,
    bytes: &[u8],
    out: &mut [Option<Result<Value, DriverError>>],
    frag: &mut Vec<usize>,
) {
    for k in plan.with_dups(i) {
        match answer(t, plan, dev, k, bytes) {
            Answer::Value(v) => {
                if let Some(o) = out.get_mut(k) {
                    *o = Some(v);
                }
            }
            Answer::Fragments => frag.push(k),
        }
    }
}

/// Read one point by Read Tag Fragmented; `None` for a point that is no tag.
async fn poll_fragmented(
    t: &mut Transport,
    dev: &Dev,
    plan: &Plan,
    i: usize,
) -> Option<Result<Value, DriverError>> {
    let (_, p) = plan.points.get(i)?;
    let Read::Tag { path, shape } = &p.read else {
        return None;
    };
    let r = match path.epath() {
        Ok(e) => t.fragments(dev, &e, shape.count).await,
        Err(e) => Err(DriverError::Point(e.to_string())),
    };
    Some(r.and_then(|(ty, data)| {
        lock(&plan.learned).insert(i, data.len() + ty.wire_len());
        t.types
            .insert((dev.route.key.clone(), path.to_string()), (ty, data.len()));
        struct_or_value(t, dev, p, path, ty, &data)
    }))
}

fn answer(t: &mut Transport, plan: &Plan, dev: &Dev, i: usize, bytes: &[u8]) -> Answer {
    let Some((_, p)) = plan.points.get(i) else {
        return Answer::Value(Err(DriverError::Point("no such point".into())));
    };
    let r = match cip::reply(bytes) {
        Ok(r) => r,
        Err(e) => return Answer::Value(Err(DriverError::Point(format!("garbled reply: {e}")))),
    };
    if matches!(p.read, Read::Tag { .. }) && matches!(r.status, cip::PARTIAL | cip::TOO_LARGE) {
        return Answer::Fragments;
    }
    if let Some(e) = r.error() {
        return Answer::Value(Err(DriverError::Point(e)));
    }
    lock(&plan.learned).insert(i, r.data.len());
    match &p.read {
        Read::Tag { path, .. } => match cip::tag_data(r.data) {
            Ok((ty, data)) => {
                t.types
                    .insert((dev.route.key.clone(), path.to_string()), (ty, data.len()));
                Answer::Value(struct_or_value(t, dev, p, path, ty, data))
            }
            Err(e) => Answer::Value(Err(DriverError::Point(e.to_string()))),
        },
        Read::Attr(_) | Read::Pccc(_) => Answer::Value(value_of(p, None, r.data)),
    }
}

/// `identity`: the Identity object's attributes.
async fn identity(t: &mut Transport, dev: &Dev) -> Result<Value, LinkError> {
    let req = cip::request(
        cip::GET_ATTRIBUTE_ALL,
        &path::object(cip::IDENTITY, 1, None),
        &[],
    )
    .map_err(|e| LinkError::internal(e.to_string()))?;
    let bytes = t.call(&dev.route, req).await.map_err(action_err)?;
    let r =
        cip::reply(&bytes).map_err(|e| LinkError::new(Status::InvalidMessage, e.to_string()))?;
    if let Some(e) = r.error() {
        return Err(LinkError::new(Status::InvalidParameter, e));
    }
    let id = cip::Identity::parse(r.data)
        .map_err(|e| LinkError::new(Status::InvalidMessage, e.to_string()))?;
    Ok(Value::Map(BTreeMap::from([
        ("vendor".to_owned(), Value::UInt(id.vendor.into())),
        ("device_type".to_owned(), Value::UInt(id.device_type.into())),
        (
            "product_code".to_owned(),
            Value::UInt(id.product_code.into()),
        ),
        (
            "revision".to_owned(),
            Value::Str(format!("{}.{:03}", id.revision.0, id.revision.1)),
        ),
        ("status".to_owned(), Value::UInt(id.status.into())),
        (
            "serial".to_owned(),
            Value::Str(format!("{:08X}", id.serial)),
        ),
        ("product_name".to_owned(), Value::Str(id.product_name)),
    ])))
}

/// `read_tag`.
#[derive(Args)]
struct ReadTag {
    #[param(display = "Tag", desc = "a tag path or @class/instance/attribute")]
    tag: String,
    #[param(display = "Data type", desc = "auto when not given (tags only)")]
    dtype: Option<String>,
    #[param(display = "Elements", min = 1, max = 1000)]
    count: Option<u16>,
}

/// `read_register_book`.
#[derive(Args)]
struct ReadBook {
    #[param(
        display = "Refresh",
        default = true,
        desc = "Read the controller again; off: the book kept from the last read, if there is one."
    )]
    refresh: bool,
    #[param(
        display = "Programs",
        desc = "A program's name for its tags too, or * for every program; empty: controller tags only."
    )]
    program: Option<String>,
}

/// `create_from_book`.
#[derive(Args)]
struct CreateFromBook {
    #[param(
        display = "Select",
        default = String::from("*"),
        desc = "* for every row, or row ids separated by commas; an id may end in * (motor_*)."
    )]
    select: String,
    #[param(display = "Folder", default = String::from("tags"))]
    folder: String,
    #[param(
        display = "Merge",
        default = true,
        desc = "Add only the points the device does not have yet; keep the others as they are."
    )]
    merge: bool,
    #[param(
        display = "Overwrite",
        default = false,
        desc = "Replace a folder of that name with everything in it."
    )]
    overwrite: bool,
    #[param(display = "Poll rate (s)", min = 0.01, max = 86_400.0)]
    poll_s: Option<f64>,
    #[param(
        display = "Refresh",
        default = false,
        desc = "Read the book again first (it is read anyway when none is kept)."
    )]
    refresh: bool,
    #[param(
        display = "Programs",
        desc = "As in Read register book, when the book is read."
    )]
    program: Option<String>,
}

/// The answer of `create_from_book`, as `convert_folder` takes it.
#[derive(Args)]
struct BookFolder {
    folder: Value,
    merge: bool,
    overwrite: bool,
    report: BTreeMap<String, Value>,
}

async fn read_book(
    t: &mut Transport,
    id: &str,
    dev: &Dev,
    programs: Programs,
) -> Result<(), LinkError> {
    let book = {
        let mut r = book::Reading::new(&mut t.s, &dev.route);
        book::read(&mut r, &programs).await?
    };
    t.books.insert(id.to_owned(), (programs, book));
    Ok(())
}

fn kept<'a>(t: &'a Transport, id: &str) -> Result<&'a Book, LinkError> {
    t.books
        .get(id)
        .map(|(_, b)| b)
        .ok_or_else(|| LinkError::internal("the book was read but is not kept"))
}

async fn create_from_book(
    t: &mut Transport,
    id: &str,
    dev: &Dev,
    a: CreateFromBook,
) -> Result<Value, LinkError> {
    let programs = Programs::parse(a.program.as_deref());
    let stale = match t.books.get(id) {
        Some((p, _)) => a.program.is_some() && *p != programs,
        None => true,
    };
    if a.refresh || stale {
        read_book(t, id, dev, programs).await?;
    }
    let book = kept(t, id)?;
    let rows = book.select(&a.select);
    if rows.is_empty() {
        return Err(LinkError::invalid_parameter(format!(
            "select: no row of the book that makes a point matches {:?}",
            a.select
        )));
    }
    let folder = book::folder(
        EnipDriver::NAME,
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

/// `read_tag`: one value, unscaled.
async fn read_tag(t: &mut Transport, dev: &Dev, a: ReadTag) -> Result<Value, LinkError> {
    let mut m = BTreeMap::from([("tag".to_owned(), Value::Str(a.tag))]);
    if let Some(d) = a.dtype {
        m.insert("dtype".to_owned(), Value::Str(d));
    }
    if let Some(c) = a.count {
        m.insert("count".to_owned(), Value::UInt(c.into()));
    }
    let p = Point::from_value(&Value::Map(m))?;
    match &p.read {
        Read::Tag { path, .. } => {
            let (ty, data) = t
                .read_whole(dev, path, p.count_for_read())
                .await
                .map_err(action_err)?;
            let v = value_of(&p, Some(ty), &data).map_err(action_err)?;
            let ty_name = match ty {
                TagType::Atomic(c) => c.name().to_owned(),
                TagType::Struct(h) => format!("struct 0x{h:04X}"),
            };
            Ok(Value::Map(BTreeMap::from([
                ("value".to_owned(), v),
                ("type".to_owned(), Value::Str(ty_name)),
                (
                    "bytes".to_owned(),
                    Value::UInt(u64::try_from(data.len()).unwrap_or(u64::MAX)),
                ),
            ])))
        }
        Read::Pccc(a) => {
            let family = pccc_family(dev, a).map_err(LinkError::invalid_parameter)?;
            let at = pccc::At::from(a);
            let size = a.len(p.count);
            let bytes = t
                .pccc(dev, |tns| pccc::read(family, &at, size, tns))
                .await
                .map_err(action_err)?;
            let v = pccc_value(family, &p, &bytes, 0).map_err(action_err)?;
            Ok(Value::Map(BTreeMap::from([
                ("value".to_owned(), v),
                ("type".to_owned(), Value::from(a.dtype().name())),
            ])))
        }
        Read::Attr(a) => {
            let req = cip::request(cip::GET_ATTRIBUTE_SINGLE, &a.epath(), &[])
                .map_err(|e| LinkError::internal(e.to_string()))?;
            let bytes = t.call(&dev.route, req).await.map_err(action_err)?;
            let r = cip::reply(&bytes)
                .map_err(|e| LinkError::new(Status::InvalidMessage, e.to_string()))?;
            if let Some(e) = r.error() {
                return Err(LinkError::invalid_parameter(e));
            }
            let v = value_of(&p, None, r.data).map_err(action_err)?;
            Ok(Value::Map(BTreeMap::from([
                ("value".to_owned(), v),
                ("type".to_owned(), Value::from(p.dtype.name())),
            ])))
        }
    }
}

impl Point {
    /// The element count a Read Tag of it asks for.
    fn count_for_read(&self) -> u16 {
        match &self.read {
            Read::Tag { shape, .. } => shape.count,
            Read::Attr(_) | Read::Pccc(_) => self.count,
        }
    }
}

/// `connection_info`.
fn connection_info(t: &Transport) -> Value {
    let routes =
        t.s.info()
            .into_iter()
            .map(|r| {
                Value::Map(BTreeMap::from([
                    ("route".to_owned(), Value::Str(r.route)),
                    ("connected".to_owned(), Value::Bool(r.connected)),
                    ("connection_size".to_owned(), Value::UInt(r.size.into())),
                    ("large_forward_open".to_owned(), Value::Bool(r.large)),
                    (
                        "o_t_id".to_owned(),
                        Value::Str(format!("0x{:08X}", r.o_t_id)),
                    ),
                    (
                        "t_o_id".to_owned(),
                        Value::Str(format!("0x{:08X}", r.t_o_id)),
                    ),
                ]))
            })
            .collect();
    Value::Map(BTreeMap::from([
        (
            "session".to_owned(),
            Value::Str(format!("0x{:08X}", t.s.handle)),
        ),
        ("routes".to_owned(), Value::Array(routes)),
        ("late_replies".to_owned(), Value::UInt(t.s.late)),
    ]))
}

/// Write `bytes` of `count` elements of `ty` to `path`, in fragments when
/// one request cannot carry them.
async fn write_bytes(
    t: &mut Transport,
    dev: &Dev,
    path: &[u8],
    ty: TagType,
    count: u16,
    bytes: &[u8],
) -> Result<(), DriverError> {
    let limit = t.s.prepare(&dev.route).await?;
    let fixed = cip::request_len(path.len(), ty.wire_len() + 2);
    let ok = |bytes: Vec<u8>| -> Result<(), DriverError> {
        let r = cip::reply(&bytes).map_err(|e| DriverError::Transport(e.to_string()))?;
        match r.error() {
            Some(e) => Err(DriverError::Point(e)),
            None => Ok(()),
        }
    };
    if fixed + bytes.len() <= limit {
        let req = cip::write_tag(path, ty, count, bytes)
            .map_err(|e| DriverError::Point(e.to_string()))?;
        return ok(t.call(&dev.route, req).await?);
    }
    let room = limit.saturating_sub(fixed + 4);
    let piece = (room / 8 * 8).max(8);
    for (k, part) in bytes.chunks(piece).enumerate() {
        let offset = u32::try_from(k * piece).map_err(|e| DriverError::Point(e.to_string()))?;
        let req = cip::write_tag_fragmented(path, ty, count, offset, part)
            .map_err(|e| DriverError::Point(e.to_string()))?;
        let r = ok(t.call(&dev.route, req).await?);
        if let Err(e) = r {
            if k == 0 {
                return Err(e);
            }
            return Err(DriverError::Point(format!(
                "{e} (after {k} parts were written)"
            )));
        }
    }
    Ok(())
}

/// Set a bit by Read-Modify-Write Tag on the integer at `path`.
async fn write_bit(
    t: &mut Transport,
    dev: &Dev,
    path: &TagPath,
    (bit, element): (u8, bool),
    on: bool,
) -> Result<(), DriverError> {
    let (ty, _) = t.tag_type(dev, path, 1).await?;
    let size = match ty {
        TagType::Atomic(c) => {
            value::check_bit(c, bit, element).map_err(|e| DriverError::Point(e.to_string()))?;
            c.size()
        }
        TagType::Struct(_) => None,
    }
    .ok_or_else(|| DriverError::Point("a bit of an integer only".into()))?;
    let mask = 1u64 << bit;
    let (or, and) = if on { (mask, u64::MAX) } else { (0, !mask) };
    let p = path
        .epath()
        .map_err(|e| DriverError::Point(e.to_string()))?;
    let req = cip::rmw_tag(&p, size, or, and).map_err(|e| DriverError::Point(e.to_string()))?;
    let bytes = t.call(&dev.route, req).await?;
    let r = cip::reply(&bytes).map_err(|e| DriverError::Transport(e.to_string()))?;
    match r.error() {
        Some(e) => Err(DriverError::Point(e)),
        None => Ok(()),
    }
}

pub struct EnipDriver;

impl Driver for EnipDriver {
    const NAME: &'static str = "enip";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    type Conn = Conn;
    type Dev = Dev;
    type Point = Point;
    type Transport = Transport;
    type Plan = Plan;

    const FOLDERS: bool = true;
    const DIAGNOSTICS: bool = true;
    // rust-rules: allow(C6) the framework names its extra counters by this slice
    const DIAG_EXTRA: Counters = Counters::of::<Diag>();

    async fn open(conn: &Conn) -> Result<Transport, DriverError> {
        let s = Session::connect(&ClientTarget {
            host: conn.host.clone(),
            port: conn.port,
            timeout: conn.timeout(),
        })
        .await?;
        Ok(Transport {
            s,
            types: HashMap::new(),
            books: HashMap::new(),
            rooms: HashMap::new(),
            layouts: HashMap::new(),
            symbols: HashMap::new(),
            tns: 0,
        })
    }

    /// The Identity's status (Get Attribute Single); any CIP answer but a
    /// routing failure means alive.
    async fn ping(t: &mut Transport, dev: &Dev) -> Result<(), DriverError> {
        if dev.p.ping == Ping::None {
            return Ok(());
        }
        let req = cip::request(
            cip::GET_ATTRIBUTE_SINGLE,
            &path::object(cip::IDENTITY, 1, Some(5)),
            &[],
        )
        .map_err(|e| DriverError::Transport(e.to_string()))?;
        let bytes = t.call(&dev.route, req).await?;
        let r = cip::reply(&bytes).map_err(|e| DriverError::Transport(e.to_string()))?;
        if r.status == cip::CONNECTION_FAILURE {
            return Err(DriverError::Device(format!(
                "route {:?}: {}",
                dev.route.key,
                cip::status_text(r.status, &r.ext)
            )));
        }
        Ok(())
    }

    fn plan(dev: &Dev, points: &[(PointId, Point)]) -> Plan {
        Plan::new(dev, points)
    }

    async fn poll(
        t: &mut Transport,
        dev: &Dev,
        plan: &Plan,
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        let n = plan.points.len();
        let mut out: Vec<Option<Result<Value, DriverError>>> = vec![None; n];
        let mut todo = Vec::with_capacity(n);
        for (i, r) in plan.reqs.iter().enumerate() {
            match r {
                Ok(_) if plan.copy_of.contains_key(&i) || plan.by_range.contains(&i) => {}
                Ok(_) => todo.push(i),
                Err(e) => out[i] = Some(Err(DriverError::Point(e.clone()))),
            }
        }
        let finish = |mut out: Vec<Option<Result<Value, DriverError>>>| {
            // a point answered from another's reply shares that one's error
            for (&k, &f) in &plan.copy_of {
                let shared = match out.get(f) {
                    Some(Some(Err(e))) if out.get(k).is_some_and(Option::is_none) => {
                        Some(Err(e.clone()))
                    }
                    _ => None,
                };
                if let (Some(slot), Some(e)) = (out.get_mut(k), shared) {
                    *slot = Some(e);
                }
            }
            plan.points
                .iter()
                .zip(out)
                .map(|((id, _), r)| {
                    (
                        id.clone(),
                        r.unwrap_or_else(|| Err(DriverError::Point("not read".into()))),
                    )
                })
                .collect()
        };
        // the layouts of structure points, read once per session
        let mut kept = Vec::with_capacity(todo.len());
        for i in todo {
            let st = plan.points.get(i).and_then(|(_, p)| match &p.read {
                Read::Tag { path, .. } if p.dtype == DType::Struct => Some(path),
                _ => None,
            });
            match st {
                Some(path) => match t.layout(dev, path).await {
                    Ok(_) => kept.push(i),
                    Err(e) => out[i] = Some(Err(e)),
                },
                None => kept.push(i),
            }
        }
        let todo = kept;
        let limit = match t.s.prepare(&dev.route).await {
            Ok(l) => l,
            Err(e) => {
                for &i in todo.iter().chain(&plan.by_range) {
                    out[i] = Some(Err(e.clone()));
                }
                return finish(out);
            }
        };
        let mut frag = Vec::new();
        let mut stop: Option<DriverError> = None;
        let mut singles: Vec<usize> = Vec::new();
        for g in plan.pack(&todo, limit) {
            if let Some(e) = &stop {
                for &i in &g {
                    out[i] = Some(Err(e.clone()));
                }
                continue;
            }
            if g.len() == 1 || plan.no_multiple.load(Ordering::Relaxed) {
                singles.extend(g);
                continue;
            }
            if let Some(e) =
                poll_multiple(t, dev, plan, &g, &mut out, &mut frag, &mut singles).await
            {
                stop = Some(e);
            }
        }
        for i in singles {
            if let Some(e) = &stop {
                out[i] = Some(Err(e.clone()));
                continue;
            }
            let Some(Ok(req)) = plan.reqs.get(i).cloned() else {
                continue;
            };
            match t.call(&dev.route, req).await {
                Ok(bytes) => answer_all(t, plan, dev, i, &bytes, &mut out, &mut frag),
                Err(e) => {
                    out[i] = Some(Err(e.clone()));
                    if !matches!(e, DriverError::Point(_)) {
                        stop = Some(e);
                    }
                }
            }
        }
        for i in frag {
            if let Some(e) = &stop {
                out[i] = Some(Err(e.clone()));
                continue;
            }
            let Some(r) = poll_fragmented(t, dev, plan, i).await else {
                continue;
            };
            if let Err(e) = &r {
                if !matches!(e, DriverError::Point(_)) {
                    stop = Some(e.clone());
                }
            }
            out[i] = Some(r);
        }
        let family = dev.p.pccc_commands.family();
        for r in &plan.ranges {
            if let Some(e) = &stop {
                for &(i, _) in &r.points {
                    out[i] = Some(Err(e.clone()));
                }
                continue;
            }
            match t
                .pccc(dev, |tns| pccc::read(family, &r.at, r.size, tns))
                .await
            {
                Ok(bytes) => {
                    for &(i, at) in &r.points {
                        if let Some((_, p)) = plan.points.get(i) {
                            out[i] = Some(pccc_value(family, p, &bytes, at));
                        }
                    }
                }
                Err(e) => {
                    for &(i, _) in &r.points {
                        out[i] = Some(Err(e.clone()));
                    }
                    if !matches!(e, DriverError::Point(_)) {
                        stop = Some(e);
                    }
                }
            }
        }
        finish(out)
    }

    async fn write(
        t: &mut Transport,
        dev: &Dev,
        _id: &str,
        p: &Point,
        v: &Value,
    ) -> Result<(), DriverError> {
        if !p.writable {
            return Err(DriverError::Point("point is read-only".into()));
        }
        let conv = p.conv();
        match &p.read {
            Read::Attr(a) => {
                let ty = p
                    .dtype
                    .cip()
                    .ok_or_else(|| DriverError::Point("an attribute needs a data type".into()))?;
                let data = value::encode_values(ty, v, p.count, &conv)
                    .map_err(|e| DriverError::Point(e.to_string()))?;
                let req = cip::request(cip::SET_ATTRIBUTE_SINGLE, &a.epath(), &data)
                    .map_err(|e| DriverError::Point(e.to_string()))?;
                let bytes = t.call(&dev.route, req).await?;
                let r = cip::reply(&bytes).map_err(|e| DriverError::Transport(e.to_string()))?;
                match r.error() {
                    Some(e) => Err(DriverError::Point(e)),
                    None => Ok(()),
                }
            }
            Read::Pccc(a) => write_pccc(t, dev, p, a, v).await,
            Read::Tag { path, shape } => {
                if let Some(bit) = shape.bit {
                    let on = match v {
                        Value::Bool(on) => *on,
                        _ => return Err(DriverError::Point("expected true or false".into())),
                    };
                    return write_bit(t, dev, path, (bit, shape.element), on).await;
                }
                if p.dtype == DType::Struct {
                    let l = t.layout(dev, path).await?;
                    let data = l.encode(v).map_err(|e| DriverError::Point(e.to_string()))?;
                    let ty = TagType::Struct(l.handle);
                    let e = path
                        .epath()
                        .map_err(|e| DriverError::Point(e.to_string()))?;
                    return write_bytes(t, dev, &e, ty, 1, &data).await;
                }
                let (ty, size) = match p.dtype.cip() {
                    Some(c) => (TagType::Atomic(c), 0),
                    None => t.tag_type(dev, path, shape.count).await?,
                };
                let data = match ty {
                    // the index of a BOOL array counts bits, Write Tag's DWORDs
                    TagType::Atomic(CipType::Dword) if shape.element && p.dtype == DType::Auto => {
                        return Err(DriverError::Point(
                            "the tag is a BOOL array: set the data type to bool to write one \
                             element"
                                .into(),
                        ))
                    }
                    TagType::Atomic(c) => value::encode_values(c, v, shape.count, &conv),
                    TagType::Struct(h)
                        if p.dtype == DType::String
                            || (p.dtype == DType::Auto && h == value::STRING_HANDLE) =>
                    {
                        let room = if h == value::STRING_HANDLE {
                            value::STRING_CAPACITY
                        } else {
                            t.string_room(dev, path).await?
                        };
                        value::encode_string(v, size, room)
                    }
                    TagType::Struct(h) => {
                        return Err(DriverError::Point(format!(
                            "the tag is a structure (handle 0x{h:04X}): set the data type to \
                             struct to write it whole (a map of every member), or write its \
                             members"
                        )))
                    }
                }
                .map_err(|e| DriverError::Point(e.to_string()))?;
                let e = path
                    .epath()
                    .map_err(|e| DriverError::Point(e.to_string()))?;
                write_bytes(t, dev, &e, ty, shape.count, &data).await
            }
        }
    }

    fn point_meta(p: &Point) -> NodeMeta {
        let ty = match &p.read {
            Read::Tag {
                shape: Shape { bit: Some(_), .. },
                ..
            } => TypeCode::Bool,
            Read::Pccc(a) => value::type_code(a.dtype(), p.count),
            _ => value::type_code(p.dtype, p.count),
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
        (dev.p.ping != Ping::None).then(|| Duration::from_secs_f64(dev.p.ping_s))
    }

    /// Connecting: TCP, RegisterSession; a request may open a connection
    /// first (Large Forward Open, then Forward Open).
    fn io_timeout(conn: &Conn) -> Duration {
        conn.timeout() * 4 + Duration::from_secs(1)
    }

    fn poll_timeout(conn: &Conn, plan: &Plan) -> Duration {
        let n = u32::try_from(plan.worst_requests).unwrap_or(u32::MAX);
        conn.timeout().saturating_mul(n.saturating_add(3)) + Duration::from_secs(1)
    }

    fn write_timeout(conn: &Conn, p: &Point) -> Duration {
        let mut parts = p.data_estimate().max(usize::from(p.count) * 8) / 400 + 1;
        if p.dtype == DType::Struct {
            // its layout, when no poll read it yet
            parts += LAYOUT_REQUESTS;
        }
        let n = u32::try_from(parts).unwrap_or(u32::MAX);
        conn.timeout().saturating_mul(n.saturating_add(4)) + Duration::from_secs(1)
    }

    /// A value written in parts may have gone through in part.
    fn read_back_on_error(_dev: &Dev) -> bool {
        true
    }

    fn republish(dev: &Dev) -> Option<Duration> {
        (dev.p.republish_s > 0.0).then(|| Duration::from_secs_f64(dev.p.republish_s))
    }

    fn take_outcomes(t: &mut Transport) -> Vec<Outcome> {
        t.s.take_outcomes()
    }

    fn reads_folder(action: &str) -> bool {
        action == "create_from_book"
    }

    fn actions(level: Level, _kind: &str) -> Vec<(&'static str, ActionMeta)> {
        let map = ActionResult::Type(TypeCode::Map);
        match level {
            Level::Connection => vec![(
                "connection_info",
                <()>::action()
                    .level(Perm::Read)
                    .display("Connection info")
                    .result(map),
            )],
            Level::Device => vec![
                (
                    "identity",
                    <()>::action()
                        .level(Perm::Read)
                        .display("Identity")
                        .timeout_ms(READ_MS)
                        .result(map.clone()),
                ),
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
                    // any tag of the controller
                    "read_tag",
                    ReadTag::action()
                        .level(Perm::Config)
                        .display("Read tag")
                        .timeout_ms(READ_MS)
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
            (Target::Connection, "connection_info") => {
                <()>::decode(args)?;
                Ok(connection_info(t))
            }
            (Target::Device { dev, .. }, "identity") => {
                <()>::decode(args)?;
                identity(t, dev).await
            }
            (Target::Device { dev, .. }, "read_register_book" | "create_from_book")
                if dev.p.protocol == Protocol::Pccc =>
            {
                Err(LinkError::not_supported(
                    "the register book is a Logix tag list; a PCCC device's points are added by \
                     address (N7:0)",
                ))
            }
            (Target::Device { id, dev }, "read_register_book") => {
                let a = ReadBook::decode(args)?;
                let programs = Programs::parse(a.program.as_deref());
                let fresh = matches!(t.books.get(id), Some((p, _)) if *p == programs);
                if a.refresh || !fresh {
                    read_book(t, id, dev, programs).await?;
                }
                Ok(kept(t, id)?.table())
            }
            (Target::Device { id, dev }, "create_from_book") => {
                create_from_book(t, id, dev, CreateFromBook::decode(args)?).await
            }
            (Target::Device { dev, .. }, "read_tag") => {
                read_tag(t, dev, ReadTag::decode(args)?).await
            }
            _ => Err(LinkError::not_supported(format!("action {action}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(kv: &[(&str, Value)]) -> wyrm_driver_api::LinkResult<Point> {
        let m: BTreeMap<String, Value> = kv
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect();
        Point::from_value(&Value::Map(m))
    }

    /// What a person enters in `host` is the grant of the component (ADR 0086): without the
    /// mark it could dial nothing but the entries of `net`.
    #[test]
    fn the_host_of_a_connection_is_its_grant() {
        use wyrm_driver_api::params::{Reach, ReachPort};
        let marked: Vec<_> = Conn::schema()
            .into_iter()
            .filter_map(|p| Some((p.name, p.reach?)))
            .collect();
        assert_eq!(marked, [("host", Reach::Tcp(ReachPort::Param("port")))]);
    }

    #[test]
    fn points_check_their_fields() {
        let p = point(&[
            ("tag", Value::from("Flags[37]")),
            ("dtype", Value::from("bool")),
        ])
        .unwrap();
        let Read::Tag { path, shape } = &p.read else {
            panic!("{p:?}")
        };
        assert_eq!(
            (path.to_string(), shape.bit, shape.element),
            ("Flags[1]".into(), Some(5), true)
        );
        let p = point(&[("tag", Value::from("Status.3"))]).unwrap();
        assert!(matches!(
            &p.read,
            Read::Tag {
                shape: Shape { bit: Some(3), .. },
                ..
            }
        ));
        assert!(point(&[
            ("tag", Value::from("Status.3")),
            ("dtype", Value::from("dint"))
        ])
        .is_err());
        assert!(point(&[("tag", Value::from("@1/1/7"))]).is_err());
        assert!(point(&[
            ("tag", Value::from("@1/1/7")),
            ("dtype", Value::from("short_string"))
        ])
        .is_ok());
        assert!(point(&[
            ("tag", Value::from("S")),
            ("dtype", Value::from("string")),
            ("count", Value::UInt(2))
        ])
        .is_err());
        assert!(point(&[
            ("tag", Value::from("S")),
            ("dtype", Value::from("string")),
            ("scale", Value::Float(2.0))
        ])
        .is_err());
        assert!(point(&[("tag", Value::from("a b"))]).is_err());
        let d = Dev::from_value(&Value::Map(BTreeMap::new())).unwrap();
        assert_eq!(
            (d.route.path.clone(), d.route.connected),
            (vec![1, 0], true)
        );
        let bad = BTreeMap::from([("route".to_owned(), Value::from("1"))]);
        assert!(Dev::from_value(&Value::Map(bad)).is_err());
    }

    #[test]
    fn packing_respects_size_and_count() {
        let mut m = BTreeMap::new();
        m.insert("max_services".to_owned(), Value::UInt(3));
        let dev = Dev::from_value(&Value::Map(m)).unwrap();
        let pts: Vec<(PointId, Point)> = (0..7)
            .map(|i| {
                (
                    format!("p{i}"),
                    point(&[
                        ("tag", Value::from(format!("T{i}").as_str())),
                        ("dtype", Value::from("dint")),
                    ])
                    .unwrap(),
                )
            })
            .collect();
        let plan = Plan::new(&dev, &pts);
        let todo: Vec<usize> = (0..7).collect();
        let g = plan.pack(&todo, 4000);
        assert_eq!(g, vec![vec![0, 1, 2], vec![3, 4, 5], vec![6]]);
        // a small packet: each reply (4 + 2 + 4 + 4) and request (≈ 8) bounds it
        // replies of 12 bytes bound it: 6 + 2·3 + 3·12 > 40
        let g = plan.pack(&todo, 40);
        assert_eq!(g.len(), 4, "{g:?}");
        assert!(g.iter().flatten().count() == 7);
    }
}
