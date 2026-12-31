//! What crosses the boundary between the broker and a driver component (`wyrm:driver@0.1.0`,
//! ADR 0086): CBOR with integer keys, the same types on both sides. The guest
//! (`wyrm-link-guest`) writes what a [`Driver`](crate::Driver) says, the host (`links/wasm`)
//! reads it.
//!
//! The host trusts none of it. [`decode`] refuses bytes beyond a bound before it reads them and
//! charges what they take in memory against a [`DecodeBudget`], every list has a largest count
//! that is checked before it is read ([`Decode`] of the types here, [`decode_list`]), and every text that is shown, logged or kept goes through [`cut`] or a
//! check of its length.

use crate::params::{Kind, ParamSpec, Params, Reach, ReachPort};
use crate::{DriverError, Level, LinkError, Outcome, Reading};
use minicbor::{decode as de, encode as en, Decode, Decoder, Encode, Encoder};
use std::collections::BTreeMap;
use std::time::Duration;
use wyrm_core::budget::Charge;
use wyrm_core::meta::Editor;
use wyrm_core::{ActionMeta, DecodeBudget, NodeMeta, Status, Value};

/// Largest answer of any call, bytes.
pub const MAX_REPLY: usize = 4 << 20;
/// Longest text of an error, a note or a name for people, bytes.
pub const MAX_TEXT: usize = 512;
/// Longest point id, device name, kind or action name, bytes.
pub const MAX_NAME: usize = 255;
/// Configs in one `check`.
pub const MAX_CHECK: usize = 256;
/// Largest meta or action table of one point, bytes.
pub const MAX_POINT_META: usize = 16 << 10;
/// Outcomes of one operation.
pub const MAX_OUTCOMES: usize = 4096;
/// Devices that one answer may bring.
pub const MAX_CAME: usize = 64;
/// Readings of one poll.
pub const MAX_READINGS: usize = 100_000;
/// Connections or folders that one `convert` may build.
pub const MAX_BRANCHES: usize = 256;
/// Largest answer of `describe`, bytes.
pub const MAX_DESCRIBE: usize = 256 << 10;
/// Kinds of one level.
pub const MAX_KINDS: usize = 64;
/// Params of one kind. Each node keeps a value of each.
pub const MAX_PARAMS: usize = 64;
/// Choices of one param.
pub const MAX_CHOICES: usize = 1024;
/// Actions of one table.
pub const MAX_ACTIONS: usize = 64;
/// Counters of a driver's own.
pub const MAX_COUNTERS: usize = 64;
/// Action tables of a driver, and actions whose answer is a folder.
pub const MAX_TABLES: usize = 2 * MAX_KINDS;
/// Items (numbers, texts, lists, maps) of one answer. [`MAX_READINGS`] fit.
pub const MAX_ITEMS: usize = wyrm_core::budget::MAX_DECODED_ITEMS;
/// Most memory of a point's meta, and of its table of actions, once they are read. Each point
/// keeps its table: one of [`MAX_ACTIONS`] with a param each fits.
pub const MAX_POINT_DECODED: usize = 512 << 10;

/// `s` within `max` bytes, cut on a character border.
pub fn cut(mut s: String, max: usize) -> String {
    if s.len() > max {
        s.truncate(s.floor_char_boundary(max));
        s.shrink_to_fit();
    }
    s
}

pub fn encode<T: Encode<()>>(v: &T) -> Vec<u8> {
    // Writing to a `Vec` does not fail, and no encoder here has an error of its own. Were one to
    // fail, the other side gets its text, which is no answer and is refused.
    wyrm_core::codec::to_vec(v).unwrap_or_else(|e| e.to_string().into_bytes())
}

fn unread(what: &str, e: impl std::fmt::Display) -> LinkError {
    LinkError::internal(cut(format!("component: {what}: {e}"), MAX_TEXT))
}

/// Read `bytes` of a component, at most `max` of them, within the budget of one answer.
pub fn decode<T: for<'b> Decode<'b, DecodeBudget>>(
    what: &str,
    bytes: &[u8],
    max: usize,
) -> Result<T, LinkError> {
    read(what, bytes, max, DecodeBudget::answer(), |d, b| {
        d.decode_with(b)
    })
}

/// Read what a component says of one point ([`PointFacts`]): its meta or its actions.
pub fn decode_of_point<T: for<'b> Decode<'b, DecodeBudget>>(
    what: &str,
    bytes: &[u8],
) -> Result<T, LinkError> {
    let budget = DecodeBudget::new(
        MAX_POINT_DECODED,
        MAX_ITEMS,
        wyrm_core::budget::MAX_DECODED_DEPTH,
    );
    read(what, bytes, MAX_POINT_META, budget, |d, b| d.decode_with(b))
}

/// Read what the broker sent: its own data, so without a bound.
pub fn decode_own<T: for<'b> Decode<'b, ()>>(what: &str, bytes: &[u8]) -> Result<T, LinkError> {
    wyrm_core::codec::from_slice(bytes).map_err(|e| unread(what, e))
}

fn read<T>(
    what: &str,
    bytes: &[u8],
    max: usize,
    mut budget: DecodeBudget,
    f: impl FnOnce(&mut Decoder<'_>, &mut DecodeBudget) -> Result<T, de::Error>,
) -> Result<T, LinkError> {
    if bytes.len() > max {
        return Err(unread(
            what,
            format!("{} bytes, at most {max}", bytes.len()),
        ));
    }
    budget.read(bytes, f).map_err(|e| unread(what, e))
}

/// Read a list of exactly `n` from `bytes`, at most `max` of them.
pub fn decode_list<T: for<'b> Decode<'b, DecodeBudget>>(
    what: &str,
    bytes: &[u8],
    max: usize,
    n: usize,
) -> Result<Vec<T>, LinkError> {
    read(what, bytes, max, DecodeBudget::answer(), |d, budget| {
        let all = exactly(d, budget, n)?;
        match d.position() == bytes.len() {
            true => Ok(all),
            false => Err(de::Error::message("more than the list")),
        }
    })
}

/// A list of `n`, which is what its header has to say.
fn exactly<'b, T: Decode<'b, DecodeBudget>>(
    d: &mut Decoder<'b>,
    budget: &mut DecodeBudget,
    n: usize,
) -> Result<Vec<T>, de::Error> {
    match d.array()? {
        Some(said) if usize::try_from(said).is_ok_and(|said| said == n) => {}
        Some(said) => return Err(de::Error::message(format!("{said} of {n}"))),
        None => return Err(de::Error::message("indefinite array")),
    }
    items(d, budget, n)
}

fn items<'b, C: Charge, T: Decode<'b, C>>(
    d: &mut Decoder<'b>,
    ctx: &mut C,
    n: usize,
) -> Result<Vec<T>, de::Error> {
    let mut all = Vec::new();
    for _ in 0..n {
        ctx.room(&mut all)?;
        all.push(d.decode_with(ctx)?);
    }
    Ok(all)
}

/// A list of at most `MAX`: what the header says is checked before anything is read.
fn few<'b, C: Charge, T: Decode<'b, C>, const MAX: usize>(
    d: &mut Decoder<'b>,
    ctx: &mut C,
) -> Result<Vec<T>, de::Error> {
    let n = d
        .array()?
        .ok_or_else(|| de::Error::message("indefinite array"))?;
    let n = usize::try_from(n)
        .ok()
        .filter(|n| *n <= MAX)
        .ok_or_else(|| de::Error::message(format!("a list of {n}, at most {MAX}")))?;
    items(d, ctx, n)
}

/// A [`LinkError`].
#[derive(Debug, Clone, PartialEq, Encode, Decode)]
#[cbor(array)]
pub struct Fault {
    #[n(0)]
    pub status: u8,
    #[n(1)]
    pub message: String,
}

impl From<LinkError> for Fault {
    fn from(e: LinkError) -> Self {
        Self {
            status: e.status.code(),
            message: e.message,
        }
    }
}

impl From<Fault> for LinkError {
    /// A code that is no refusal is `internal_error`: a component's error never reads as success.
    fn from(f: Fault) -> Self {
        let status = Status::try_from(f.status)
            .ok()
            .filter(|s| s.is_error())
            .unwrap_or(Status::InternalError);
        LinkError::new(status, cut(f.message, MAX_TEXT))
    }
}

/// Bytes given as the error of a call.
pub fn fault(bytes: &[u8]) -> LinkError {
    match decode::<Fault>("error", bytes, MAX_REPLY) {
        Ok(f) => f.into(),
        Err(e) => e,
    }
}

wyrm_core::name_enum! {
    /// The level of a config ([`Checked`]), by its place in [`Tier::ALL`].
    pub enum Tier as "config level" without codec {
        Conn => "connection",
        Dev => "device",
        Point => "point",
    }
}

impl Tier {
    pub fn code(self) -> u8 {
        match self {
            Tier::Conn => 0,
            Tier::Dev => 1,
            Tier::Point => 2,
        }
    }

    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.iter().copied().find(|t| t.code() == code)
    }
}

/// One parameter ([`ParamSpec`]).
#[derive(Debug, Clone, PartialEq, Encode, Decode)]
#[cbor(map, context_bound = "Charge")]
pub struct ParamDef {
    #[n(0)]
    pub name: String,
    /// The code of the [`TypeCode`](wyrm_core::TypeCode).
    #[n(1)]
    pub ty: u8,
    #[n(2)]
    pub default: Option<Value>,
    #[cbor(n(3), decode_with = "few::<_, _, MAX_CHOICES>")]
    pub enum_values: Vec<String>,
    #[n(4)]
    pub min: Option<f64>,
    #[n(5)]
    pub max: Option<f64>,
    #[n(6)]
    pub secret: bool,
    #[n(7)]
    pub dest: bool,
    #[n(8)]
    pub desc: String,
    #[n(9)]
    pub display: String,
    #[n(10)]
    pub placeholder: String,
    /// The name of the [`Editor`].
    #[n(11)]
    pub editor: Option<String>,
    #[n(12)]
    pub reach: Option<ReachDef>,
}

/// The mark of an address ([`Reach`]). Over `tcp` and `udp` exactly one of `param` and `default_port`, over
/// `serial` neither.
#[derive(Debug, Clone, PartialEq, Encode, Decode)]
#[cbor(array)]
pub struct ReachDef {
    /// The name of the [`Transport`](crate::params::Transport).
    #[n(0)]
    pub over: String,
    #[n(1)]
    pub param: Option<String>,
    #[n(2)]
    pub default_port: Option<u16>,
}

impl From<Reach> for ReachDef {
    fn from(r: Reach) -> Self {
        let (param, default_port) = match r.port() {
            Some(ReachPort::Param(p)) => (Some(p.to_owned()), None),
            Some(ReachPort::Default(p)) => (None, Some(p)),
            None => (None, None),
        };
        Self {
            over: r.over().name().to_owned(),
            param,
            default_port,
        }
    }
}

impl From<ParamSpec> for ParamDef {
    fn from(p: ParamSpec) -> Self {
        Self {
            name: p.name.into(),
            ty: p.ty.code(),
            default: p.default,
            enum_values: p.enum_values.iter().map(|s| (*s).to_owned()).collect(),
            min: p.min,
            max: p.max,
            secret: p.secret,
            dest: p.dest,
            desc: p.desc.into(),
            display: p.display.into(),
            placeholder: p.placeholder.into(),
            editor: p.editor.map(|e: Editor| e.name().to_owned()),
            reach: p.reach.map(Into::into),
        }
    }
}

/// One node kind ([`Kind`]).
#[derive(Debug, Clone, PartialEq, Encode, Decode)]
#[cbor(map, context_bound = "Charge")]
pub struct KindDef {
    #[n(0)]
    pub id: String,
    #[n(1)]
    pub display: String,
    #[cbor(n(2), decode_with = "few::<_, _, MAX_PARAMS>")]
    pub params: Vec<ParamDef>,
}

impl From<Kind> for KindDef {
    fn from(k: Kind) -> Self {
        Self {
            id: k.id.into(),
            display: k.display.into(),
            params: k.schema.into_iter().map(Into::into).collect(),
        }
    }
}

/// The kinds of params type `P`.
pub fn kinds<P: Params>() -> Vec<KindDef> {
    P::kinds().into_iter().map(Into::into).collect()
}

#[derive(Debug, Clone, PartialEq, Encode, Decode)]
#[cbor(array, context_bound = "Charge")]
pub struct ActionDef {
    #[n(0)]
    pub name: String,
    #[n(1)]
    pub meta: ActionMeta,
}

/// The [`ActionDef`]s of one point.
#[derive(Debug, Clone, PartialEq, Encode, Decode)]
#[cbor(transparent, context_bound = "Charge")]
pub struct Actions(#[cbor(n(0), decode_with = "few::<_, _, MAX_ACTIONS>")] pub Vec<ActionDef>);

pub fn actions(list: Vec<(&'static str, ActionMeta)>) -> Vec<ActionDef> {
    list.into_iter()
        .map(|(name, meta)| ActionDef {
            name: name.into(),
            meta,
        })
        .collect()
}

/// The driver actions of one kind of connection or device.
#[derive(Debug, Clone, PartialEq, Encode, Decode)]
#[cbor(array, context_bound = "Charge")]
pub struct ActionTable {
    #[n(0)]
    pub device: bool,
    #[n(1)]
    pub kind: String,
    #[cbor(n(2), decode_with = "few::<_, _, MAX_ACTIONS>")]
    pub actions: Vec<ActionDef>,
}

impl ActionTable {
    pub fn level(&self) -> Level {
        match self.device {
            true => Level::Device,
            false => Level::Connection,
        }
    }
}

/// The answer of `describe`: the constants of a driver.
#[derive(Debug, Clone, PartialEq, Encode, Decode)]
#[cbor(map, context_bound = "Charge")]
pub struct Describe {
    #[n(0)]
    pub name: String,
    #[n(1)]
    pub version: String,
    #[n(2)]
    pub rescan: Option<String>,
    #[n(3)]
    pub diagnostics: bool,
    #[cbor(n(4), decode_with = "few::<_, _, MAX_COUNTERS>")]
    pub diag_extra: Vec<String>,
    #[n(5)]
    pub folders: bool,
    #[n(6)]
    pub stale_while_waiting: bool,
    #[n(7)]
    pub stale_misses: u32,
    #[cbor(n(8), decode_with = "few::<_, _, MAX_KINDS>")]
    pub conn: Vec<KindDef>,
    #[cbor(n(9), decode_with = "few::<_, _, MAX_KINDS>")]
    pub dev: Vec<KindDef>,
    #[cbor(n(10), decode_with = "few::<_, _, MAX_KINDS>")]
    pub point: Vec<KindDef>,
    #[cbor(n(11), decode_with = "few::<_, _, MAX_TABLES>")]
    pub actions: Vec<ActionTable>,
    #[cbor(n(12), decode_with = "few::<_, _, MAX_ACTIONS>")]
    pub root_imports: Vec<ActionDef>,
    #[cbor(n(13), decode_with = "few::<_, _, MAX_ACTIONS>")]
    pub device_imports: Vec<ActionDef>,
    /// The device actions whose answer is a folder ([`crate::Driver::reads_folder`]).
    #[cbor(n(14), decode_with = "few::<_, _, MAX_TABLES>")]
    pub reads_folder: Vec<String>,
}

/// A config: its kind and its params, every one there (the host has applied the schema).
#[derive(Debug, Clone, PartialEq, Encode, Decode)]
#[cbor(array, context_bound = "Charge")]
pub struct Config {
    #[n(0)]
    pub kind: String,
    #[n(1)]
    pub params: Value,
}

impl Config {
    pub fn of<P: Params>(p: &P) -> Self {
        Self {
            kind: p.kind().into(),
            params: p.to_value(),
        }
    }

    pub fn read<P: Params>(&self) -> Result<P, LinkError> {
        match &self.params {
            Value::Map(m) => P::from_kind_map(&self.kind, m),
            _ => P::from_kind_map(&self.kind, &BTreeMap::new()),
        }
    }
}

fn micros(d: Duration) -> u64 {
    u64::try_from(d.as_micros()).unwrap_or(u64::MAX)
}

/// What `check` answers for one config: why it is refused, or what the framework asks of a node
/// with it. One of the four is there.
#[derive(Debug, Clone, Default, PartialEq, Encode, Decode)]
#[cbor(map)]
pub struct Checked {
    #[n(0)]
    pub refused: Option<Fault>,
    #[n(1)]
    pub conn: Option<ConnFacts>,
    #[n(2)]
    pub dev: Option<DevFacts>,
    #[n(3)]
    pub point: Option<PointFacts>,
}

#[derive(Debug, Clone, PartialEq, Encode, Decode)]
#[cbor(array)]
pub struct ConnFacts {
    #[n(0)]
    pub io_timeout_us: u64,
    #[n(1)]
    pub listens: bool,
    #[n(2)]
    pub max_devices: u64,
}

#[derive(Debug, Clone, PartialEq, Encode, Decode)]
#[cbor(array)]
pub struct DevFacts {
    #[n(0)]
    pub ping_us: Option<u64>,
    #[n(1)]
    pub read_back_on_error: bool,
    #[n(2)]
    pub republish_us: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Encode, Decode)]
#[cbor(array)]
pub struct PointFacts {
    #[n(0)]
    pub poll_us: u64,
    /// CBOR of the [`NodeMeta`]: the host keeps it so for each point, and reads it when it
    /// declares the node.
    #[cbor(n(1), with = "minicbor::bytes")]
    pub meta: Vec<u8>,
    /// CBOR of the [`Actions`]; empty: none.
    #[cbor(n(2), with = "minicbor::bytes")]
    pub actions: Vec<u8>,
}

impl ConnFacts {
    pub fn new(io_timeout: Duration, listens: bool, max_devices: usize) -> Self {
        Self {
            io_timeout_us: micros(io_timeout),
            listens,
            max_devices: u64::try_from(max_devices).unwrap_or(u64::MAX),
        }
    }
}

impl DevFacts {
    pub fn new(ping: Option<Duration>, back: bool, republish: Option<Duration>) -> Self {
        Self {
            ping_us: ping.map(micros),
            read_back_on_error: back,
            republish_us: republish.map(micros),
        }
    }
}

impl PointFacts {
    pub fn new(period: Duration, meta: &NodeMeta, acts: Vec<(&'static str, ActionMeta)>) -> Self {
        Self {
            poll_us: micros(period),
            meta: encode(meta),
            actions: match acts.is_empty() {
                true => Vec::new(),
                false => encode(&actions(acts)),
            },
        }
    }
}

/// The points of a `set-plan`.
#[derive(Debug, Clone, PartialEq, Encode, Decode)]
#[cbor(array, context_bound = "Charge")]
pub struct PlanPoint {
    #[n(0)]
    pub id: String,
    #[n(1)]
    pub config: Config,
}

/// The node of an `invoke`: neither is the connection.
#[derive(Debug, Clone, PartialEq, Encode, Decode)]
#[cbor(array, context_bound = "Charge")]
pub struct Aim {
    #[n(0)]
    pub dev: Option<PlanPoint>,
    #[n(1)]
    pub point: Option<PlanPoint>,
}

/// What `convert` builds: connections, or one folder. A branch is the text of `export`
/// ([`crate::branch`]), which the host reads within the bounds of any import.
#[derive(Debug, Clone, PartialEq, Encode, Decode)]
#[cbor(array, context_bound = "Charge")]
pub struct Built {
    #[cbor(n(0), decode_with = "few::<_, _, MAX_BRANCHES>")]
    pub branches: Vec<String>,
    /// A map.
    #[n(1)]
    pub report: Value,
    #[n(2)]
    pub overwrite: bool,
    #[n(3)]
    pub merge: bool,
}

/// A device that came ([`crate::Arrival`]).
#[derive(Debug, Clone, PartialEq, Encode, Decode)]
#[cbor(array, context_bound = "Charge")]
pub struct Came {
    #[n(0)]
    pub name: String,
    #[n(1)]
    pub config: Config,
    #[n(2)]
    pub display: Option<String>,
}

/// The answer of a call on a connection.
#[derive(Debug, Clone, PartialEq, Encode, Decode)]
#[cbor(array, context_bound = "Charge")]
pub struct Reply<T> {
    #[n(0)]
    pub result: T,
    /// The bound of the driver itself ended the operation: `result` is not there or empty.
    #[n(1)]
    pub cut: bool,
    #[cbor(n(2), decode_with = "few::<_, _, MAX_OUTCOMES>")]
    pub outcomes: Vec<WireOutcome>,
    #[cbor(n(3), decode_with = "few::<_, _, MAX_CAME>")]
    pub came: Vec<Came>,
    /// [`crate::Driver::status_note`], of `open` only.
    #[n(4)]
    pub note: Option<String>,
    /// Tasks of the driver wait for a call of `idle` to go on.
    #[n(5)]
    pub tasks: bool,
}

/// An [`Outcome`]: the counter of a driver is its place in the table of `describe`.
#[derive(Debug, Clone, Copy, PartialEq, Encode, Decode)]
pub enum WireOutcome {
    #[n(0)]
    Reply(#[n(0)] u64),
    #[n(1)]
    Exception(#[n(0)] u64),
    #[n(2)]
    Timeout,
    #[n(3)]
    Error,
    /// The counter, and how many events when it is not one.
    #[n(4)]
    Count(#[n(0)] u32, #[n(1)] Option<u32>),
}

impl WireOutcome {
    /// `None`: a counter that is not of the set `extra`.
    pub fn of(o: Outcome, extra: &[&str]) -> Option<Self> {
        Some(match o {
            Outcome::Reply(d) => Self::Reply(micros(d)),
            Outcome::Exception(d) => Self::Exception(micros(d)),
            Outcome::Timeout => Self::Timeout,
            Outcome::Error => Self::Error,
            Outcome::Count(c, n) => {
                let slot = u32::try_from(c.slot_in(extra)?).ok()?;
                Self::Count(slot, (n != 1).then_some(n))
            }
        })
    }

    /// `None`: no such counter in `extra`, the names of `describe`.
    pub fn read(self, extra: &'static [&'static str]) -> Option<Outcome> {
        Some(match self {
            Self::Reply(us) => Outcome::Reply(Duration::from_micros(us)),
            Self::Exception(us) => Outcome::Exception(Duration::from_micros(us)),
            Self::Timeout => Outcome::Timeout,
            Self::Error => Outcome::Error,
            Self::Count(slot, n) => {
                let counter = crate::Counter::at(extra, usize::try_from(slot).ok()?)?;
                Outcome::Count(counter, n.unwrap_or(1))
            }
        })
    }
}

const TRANSPORT: u8 = 0;
const DEVICE: u8 = 1;
const POINT: u8 = 2;

fn error_parts(e: &DriverError) -> (u8, &str) {
    match e {
        DriverError::Transport(m) => (TRANSPORT, m),
        DriverError::Device(m) => (DEVICE, m),
        DriverError::Point(m) => (POINT, m),
    }
}

fn read_error(d: &mut Decoder<'_>) -> Result<DriverError, de::Error> {
    let code = d.u8()?;
    let m = d.str()?;
    // measured before it is copied: a group may bring one for each point
    let m = m
        .get(..m.floor_char_boundary(MAX_TEXT))
        .unwrap_or_default()
        .to_owned();
    Ok(match code {
        TRANSPORT => DriverError::Transport(m),
        DEVICE => DriverError::Device(m),
        POINT => DriverError::Point(m),
        _ => return Err(de::Error::message("unknown error class")),
    })
}

/// `Ok` is `null`, an error `[class, text]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Done(pub Result<(), DriverError>);

impl<C> Encode<C> for Done {
    fn encode<W: en::Write>(
        &self,
        e: &mut Encoder<W>,
        _: &mut C,
    ) -> Result<(), en::Error<W::Error>> {
        match &self.0 {
            Ok(()) => e.null()?.ok(),
            Err(err) => {
                let (class, m) = error_parts(err);
                e.array(2)?.u8(class)?.str(m)?.ok()
            }
        }
    }
}

impl<'b, C> Decode<'b, C> for Done {
    fn decode(d: &mut Decoder<'b>, _: &mut C) -> Result<Self, de::Error> {
        if d.datatype()? == minicbor::data::Type::Null {
            d.null()?;
            return Ok(Done(Ok(())));
        }
        match d.array()? {
            Some(2) => read_error(d).map(|e| Done(Err(e))),
            _ => Err(de::Error::message("an error has two parts")),
        }
    }
}

/// `Ok` is `[value]`, an error `[status, text]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer(pub Result<Value, Fault>);

impl<C> Encode<C> for Answer {
    fn encode<W: en::Write>(
        &self,
        e: &mut Encoder<W>,
        ctx: &mut C,
    ) -> Result<(), en::Error<W::Error>> {
        match &self.0 {
            Ok(v) => e.array(1)?.encode_with(v, ctx)?.ok(),
            Err(f) => e.encode_with(f, ctx)?.ok(),
        }
    }
}

impl<'b, C: Charge> Decode<'b, C> for Answer {
    fn decode(d: &mut Decoder<'b>, ctx: &mut C) -> Result<Self, de::Error> {
        match d.array()? {
            Some(1) => Ok(Answer(Ok(d.decode_with(ctx)?))),
            Some(2) => Ok(Answer(Err(Fault {
                status: d.u8()?,
                message: d.str()?.to_owned(),
            }))),
            _ => Err(de::Error::message("an answer has one part or two")),
        }
    }
}

/// The readings of a poll, one array each: `[id, value]`, `[id, value, at_us]`,
/// `[id, class, text, at_us or null]`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Readings(pub Vec<Reading>);

impl<C> Encode<C> for Readings {
    fn encode<W: en::Write>(
        &self,
        e: &mut Encoder<W>,
        ctx: &mut C,
    ) -> Result<(), en::Error<W::Error>> {
        e.array(self.0.len() as u64)?;
        for r in &self.0 {
            match (&r.value, r.at_us) {
                (Ok(v), None) => {
                    e.array(2)?.str(&r.point)?.encode_with(v, ctx)?;
                }
                (Ok(v), Some(at)) => {
                    e.array(3)?.str(&r.point)?.encode_with(v, ctx)?.u64(at)?;
                }
                (Err(err), at) => {
                    let (class, m) = error_parts(err);
                    e.array(4)?.str(&r.point)?.u8(class)?.str(m)?;
                    match at {
                        Some(at) => e.u64(at)?,
                        None => e.null()?,
                    };
                }
            }
        }
        Ok(())
    }
}

impl<'b, C: Charge> Decode<'b, C> for Readings {
    fn decode(d: &mut Decoder<'b>, ctx: &mut C) -> Result<Self, de::Error> {
        let n = d
            .array()?
            .ok_or_else(|| de::Error::message("indefinite array"))?;
        if n > MAX_READINGS as u64 {
            return Err(de::Error::message("too many readings"));
        }
        let mut out = Vec::new();
        for _ in 0..n {
            let parts = d.array()?;
            let id = d.str()?;
            if id.len() > MAX_NAME {
                return Err(de::Error::message("a point id is too long"));
            }
            let point = id.to_owned();
            let (value, at_us) = match parts {
                Some(2) => (Ok(d.decode_with(ctx)?), None),
                Some(3) => (Ok(d.decode_with(ctx)?), Some(d.u64()?)),
                Some(4) => (Err(read_error(d)?), d.decode_with(ctx)?),
                _ => return Err(de::Error::message("a reading has two to four parts")),
            };
            ctx.room(&mut out)?;
            out.push(Reading {
                point,
                value,
                at_us,
            });
        }
        Ok(Readings(out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn back<T>(v: T)
    where
        T: Encode<()> + PartialEq + std::fmt::Debug,
        T: for<'b> Decode<'b, ()> + for<'b> Decode<'b, DecodeBudget>,
    {
        assert_eq!(decode_own::<T>("test", &encode(&v)).unwrap(), v);
        assert_eq!(decode::<T>("test", &encode(&v), MAX_REPLY).unwrap(), v);
    }

    /// A side without the number reads the counter of one with it, and the other way round.
    #[test]
    fn an_outcome_without_a_number_is_one_event() {
        const EXTRA: &[&str] = &["a", "b"];
        #[derive(Debug, PartialEq, Encode, Decode)]
        #[cbor(context_bound = "Charge")]
        enum Old {
            #[n(4)]
            Count(#[n(0)] u32),
        }
        let old = encode(&Old::Count(1));
        for n in [None, Some(9)] {
            let new = encode(&WireOutcome::Count(1, n));
            assert_eq!(
                decode::<Old>("test", &new, MAX_REPLY).unwrap(),
                Old::Count(1)
            );
        }
        let o = decode::<WireOutcome>("test", &old, MAX_REPLY).unwrap();
        let read = o.read(EXTRA).unwrap();
        assert!(matches!(read, Outcome::Count(c, 1) if c.name() == "b"));
        assert_eq!(WireOutcome::of(read, EXTRA), Some(o));
        let many = WireOutcome::Count(0, Some(70_000));
        let read = many.read(EXTRA).unwrap();
        assert!(matches!(read, Outcome::Count(c, 70_000) if c.name() == "a"));
        assert_eq!(WireOutcome::of(read, EXTRA), Some(many));
    }

    #[test]
    fn what_is_written_is_read() {
        let reading = |value, at_us| Reading {
            point: "p".into(),
            value,
            at_us,
        };
        back(Reply {
            result: Readings(vec![
                reading(Ok(Value::Float(1.5)), None),
                reading(Ok(Value::Array(vec![Value::Null])), Some(7)),
                reading(Err(DriverError::Point("no".into())), None),
                reading(Err(DriverError::Device("silent".into())), Some(9)),
            ]),
            cut: true,
            outcomes: vec![
                WireOutcome::Reply(5),
                WireOutcome::Timeout,
                WireOutcome::Count(1, None),
                WireOutcome::Count(1, Some(u32::MAX)),
            ],
            came: vec![Came {
                name: "d".into(),
                config: Config {
                    kind: String::new(),
                    params: Value::Map(Default::default()),
                },
                display: None,
            }],
            note: Some("n".into()),
            tasks: true,
        });
        back(Done(Ok(())));
        back(Done(Err(DriverError::Transport("gone".into()))));
        back(Answer(Ok(Value::Null)));
        back(Answer(Err(LinkError::not_found("x").into())));
        back(Checked {
            point: Some(PointFacts::new(
                Duration::from_secs(1),
                &NodeMeta::number(),
                vec![("read", ActionMeta::new())],
            )),
            ..Checked::default()
        });
    }

    /// Security: a component's counts and lengths are measured before room is made for them.
    #[test]
    fn lengths_of_a_component_are_bounded() {
        // an array that says 2^40 readings
        let mut huge = vec![0x9b];
        huge.extend((1u64 << 40).to_be_bytes());
        assert!(decode::<Readings>("poll", &huge, MAX_REPLY).is_err());
        // as many as said, one more than taken
        let mut many = vec![0x9a];
        many.extend((MAX_READINGS as u32 + 1).to_be_bytes());
        many.extend([0x82, 0x60, 0xf6].repeat(MAX_READINGS + 1));
        assert!(decode::<Readings>("poll", &many, MAX_REPLY).is_err());
        let long = |n: usize, value| {
            encode(&Readings(vec![Reading {
                point: "p".repeat(n),
                value,
                at_us: None,
            }]))
        };
        let ok = long(MAX_NAME, Ok(Value::Null));
        assert!(decode::<Readings>("poll", &ok, MAX_REPLY).is_ok());
        let over = long(MAX_NAME + 1, Ok(Value::Null));
        assert!(decode::<Readings>("poll", &over, MAX_REPLY).is_err());
        let text = long(1, Err(DriverError::Point("ї".repeat(MAX_TEXT))));
        let r = decode::<Readings>("poll", &text, MAX_REPLY).unwrap();
        let Err(DriverError::Point(m)) = &r.0[0].value else {
            panic!("{r:?}");
        };
        assert_eq!(m.len(), MAX_TEXT);
        assert!(decode::<Readings>("poll", &text, 100).is_err());
    }

    /// Security: an answer of many small items is refused by its count, not read first.
    #[test]
    fn lists_of_a_component_are_counted_before_they_are_read() {
        // each `Checked` may be an empty map
        let empty = |n: usize| {
            let mut b = vec![0x99];
            b.extend(u16::try_from(n).unwrap().to_be_bytes());
            b.extend(vec![0xa0; n]);
            b
        };
        let all = |b: &[u8], n| decode_list::<Checked>("check", b, MAX_REPLY, n);
        assert_eq!(all(&empty(300), 300).unwrap().len(), 300);
        for n in [0, 299, 301] {
            let e = all(&empty(300), n).unwrap_err();
            assert!(e.message.ends_with(&format!(" 300 of {n}")), "{e:?}");
        }
        let mut more = empty(2);
        more.push(0xa0);
        assert!(all(&more, 2).is_err());
        assert!(all(&[0x9f, 0xa0, 0xff], 1).is_err());

        let reply = |outcomes, came| Reply {
            result: Done(Ok(())),
            cut: false,
            outcomes: vec![WireOutcome::Timeout; outcomes],
            came: vec![
                Came {
                    name: "d".into(),
                    config: Config {
                        kind: String::new(),
                        params: Value::Null,
                    },
                    display: None,
                };
                came
            ],
            note: None,
            tasks: false,
        };
        let read = |o, c| decode::<Reply<Done>>("idle", &encode(&reply(o, c)), MAX_REPLY);
        assert!(read(MAX_OUTCOMES, MAX_CAME).is_ok());
        for (o, c) in [(MAX_OUTCOMES + 1, 0), (0, MAX_CAME + 1)] {
            let e = read(o, c).unwrap_err();
            assert!(e.message.contains("a list of"), "{e:?}");
        }
        let built = |n| Built {
            branches: vec![String::new(); n],
            report: Value::Null,
            overwrite: false,
            merge: false,
        };
        let read = |n| decode::<Built>("convert", &encode(&built(n)), MAX_REPLY);
        assert!(read(MAX_BRANCHES).is_ok() && read(MAX_BRANCHES + 1).is_err());

        // a value of a reading: a list of nothings
        let value = |n: usize| encode(&Answer(Ok(Value::Array(vec![Value::Null; n]))));
        assert!(decode::<Answer>("invoke", &value(MAX_ITEMS / 2), MAX_REPLY).is_ok());
        let e = decode::<Answer>("invoke", &value(MAX_ITEMS + 1), MAX_REPLY).unwrap_err();
        assert!(e.message.contains("items"), "{e:?}");
        // as many readings as a poll may bring
        let r = Reading {
            point: "p".into(),
            value: Ok(Value::Float(1.0)),
            at_us: Some(1),
        };
        let all = encode(&Readings(vec![r; MAX_READINGS]));
        assert!(decode::<Readings>("poll", &all, MAX_REPLY).is_ok());
    }

    /// `n` maps of one entry.
    fn maps(n: usize) -> Value {
        Value::Array(vec![Value::Map([(String::new(), Value::Null)].into()); n])
    }

    fn over<T: std::fmt::Debug>(r: Result<T, LinkError>) -> bool {
        matches!(&r, Err(e) if e.message.contains("bytes when decoded"))
    }

    /// Security: what an answer takes in memory is bounded, wherever a value may be in it.
    #[test]
    fn an_answer_is_charged_for_what_it_takes_in_memory() {
        const FITS: usize = 20_000;
        const OVER: usize = 60_000;
        let answer = |n| encode(&Answer(Ok(maps(n))));
        assert!(decode::<Answer>("invoke", &answer(FITS), MAX_REPLY).is_ok());
        assert!(over(decode::<Answer>("invoke", &answer(OVER), MAX_REPLY)));
        // many readings with a small value each
        let poll = |n| {
            encode(&Reply {
                result: Readings(vec![Reading::untimed("p".into(), Ok(maps(1))); n]),
                cut: false,
                outcomes: Vec::new(),
                came: Vec::new(),
                note: None,
                tasks: false,
            })
        };
        let read = |n| decode::<Reply<Readings>>("poll", &poll(n), MAX_REPLY);
        assert!(read(FITS).is_ok() && over(read(OVER)));
        let built = |n| {
            encode(&Built {
                branches: Vec::new(),
                report: maps(n),
                overwrite: false,
                merge: false,
            })
        };
        let read = |n| decode::<Built>("convert", &built(n), MAX_REPLY);
        assert!(read(FITS).is_ok() && over(read(OVER)));
        let checked = |n| {
            let v = [Config {
                kind: String::new(),
                params: maps(n),
            }];
            decode_list::<Config>("check", &encode(&v), MAX_REPLY, 1)
        };
        assert!(checked(FITS).is_ok() && over(checked(OVER)));
        // the broker's own is not bounded
        assert!(decode_own::<Answer>("args", &answer(OVER)).is_ok());
    }

    /// Lists that are made here are charged as they grow.
    #[test]
    fn lists_are_charged() {
        fn left<T: for<'b> Decode<'b, DecodeBudget>>(bytes: &[u8]) -> usize {
            let mut b = DecodeBudget::answer();
            b.decode::<T>(bytes).unwrap();
            wyrm_core::budget::MAX_DECODED_BYTES - b.bytes_left()
        }
        let readings = Readings(vec![Reading::untimed("p".into(), Ok(Value::Null)); 1000]);
        assert!(left::<Readings>(&encode(&readings)) > 1000 * size_of::<Reading>());
        let action = ActionDef {
            name: "a".into(),
            meta: ActionMeta::new(),
        };
        let acts = Actions(vec![action; MAX_ACTIONS]);
        assert!(left::<Actions>(&encode(&acts)) > MAX_ACTIONS * size_of::<ActionDef>());
        // of a `check`
        let none = vec![Checked::default(); 1000];
        let mut few = DecodeBudget::new(1000 * size_of::<Checked>(), MAX_ITEMS, 9);
        assert!(few
            .read(&encode(&none), |d, b| exactly::<Checked>(d, b, 1000))
            .is_err());
    }

    #[test]
    fn what_a_point_says_has_a_budget_of_its_own() {
        let table = |params: usize| {
            let mut meta = ActionMeta::new().display("An action of a point");
            for p in ('a'..='z').take(params) {
                meta = meta.param(p, Default::default());
            }
            let all = (0..MAX_ACTIONS).map(|i| ActionDef {
                name: format!("action{i}"),
                meta: meta.clone(),
            });
            encode(&Actions(all.collect()))
        };
        for (params, fits) in [(1, true), (10, true), (16, false)] {
            let bytes = table(params);
            assert!(bytes.len() <= MAX_POINT_META);
            let r = decode_of_point::<Actions>("actions", &bytes);
            assert!(if fits { r.is_ok() } else { over(r) }, "{params}");
        }
        let meta = |n| encode(&NodeMeta::number().attr("a", maps(n)));
        assert!(decode_of_point::<NodeMeta>("meta", &meta(500)).is_ok());
        assert!(over(decode_of_point::<NodeMeta>("meta", &meta(1000))));
        assert!(decode_of_point::<NodeMeta>("meta", &vec![0; MAX_POINT_META + 1]).is_err());
    }

    /// A component's error never reads as success.
    #[test]
    fn a_fault_with_a_good_status_is_an_internal_error() {
        for status in [Status::Ok.code(), 0x05, 0xfe] {
            let e = LinkError::from(Fault {
                status,
                message: "x".repeat(MAX_TEXT + 9),
            });
            assert_eq!(e.status, Status::InternalError, "{status}");
            assert_eq!(e.message.len(), MAX_TEXT);
        }
        let busy = Fault::from(LinkError::new(Status::Busy, "b"));
        assert_eq!(LinkError::from(busy).status, Status::Busy);
        assert_eq!(fault(b"").status, Status::InternalError);
    }
}
