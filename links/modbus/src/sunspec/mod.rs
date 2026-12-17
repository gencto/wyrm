//! SunSpec on a Modbus device (ADR 0065): find the SunSpec map, walk its
//! models and turn the known ones into ordinary points.
//!
//! A SunSpec device holds, from a base address (40000, 0 or 50000 on the
//! wire), the marker `SunS` and then one model after another, each
//! `[ID, L, L registers]`, until the end model `0xFFFF`. The models this
//! link knows ([`models::MODELS`], generated from the SunSpec model
//! definitions by `tool/sunspec/gen.py`) become points of the device:
//!
//! * `sunspec_scan` (device, read) answers the base, every model found
//!   (known or not) and the common model's identification;
//! * `create_from_sunspec` (device, config) reads the selected models and
//!   answers a folder of points that the framework imports live
//!   ([`wyrm_link_sdk::driver::Driver::reads_folder`]), merged by default:
//!   a point the device has keeps its settings and history.
//!
//! A point made here is a plain Modbus point with two params of its own:
//! `sf_reg`, the register of its scale factor (read in the same poll, the
//! value scaled by `10^sf`; a write reads it first), and
//! `not_implemented`, which turns SunSpec's "not implemented" value of
//! the type (`0xFFFF`, `0x8000`, NaN, an empty string; `0` for an
//! accumulator) into a point error instead of a number.
//!
//! Groups one level down are laid out (MPPT modules, battery strings,
//! counted by a point or by the model's length); a group with groups
//! inside (curves, schedules) is not, and nor is anything after it: the
//! answer names them.

pub mod def;
#[rustfmt::skip]
pub mod models;

use crate::codec::DType;
use crate::{action_err, exception_err, Device, Master, NotImpl, Point, Table, NO_RTU_BROADCAST};
use def::{Count, Kind, Model, Pt, Sf};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Duration;
use wyrm_core::meta::ActionResult;
use wyrm_core::{ActionMeta, Perm, Status, TypeCode, Value};
use wyrm_link_sdk::driver::branch::{Level as BLevel, Node};
use wyrm_link_sdk::driver::{DriverError, FolderImport, Params};
use wyrm_link_sdk::{Args, LinkError};

pub const SCAN: &str = "sunspec_scan";
pub const CREATE: &str = "create_from_sunspec";

/// `SunS`.
pub const MARKER: [u16; 2] = [0x5375, 0x6E53];
/// Where a SunSpec map may start (register addresses on the wire), in the
/// order they are tried.
pub const BASES: [u16; 3] = [40_000, 0, 50_000];
/// The model that ends the map.
pub const END: u16 = 0xFFFF;
/// Models walked at most.
pub const MAX_MODELS: usize = 64;
/// Bound on both actions: a few hundred reads at the connection's timeout.
pub const ACTION_MS: u32 = 120_000;
/// What the actions may use of it, from their own start.
const BUDGET: Duration = Duration::from_millis(ACTION_MS as u64 - 10_000);

/// `sunspec_scan`.
#[derive(Args)]
struct Scan {
    #[param(
        display = "Base address",
        min = 0,
        max = 65_533,
        desc = "Where the SunS marker is; empty tries 40000, 0 and 50000."
    )]
    base: Option<u64>,
}

/// `create_from_sunspec`.
#[derive(Args)]
struct Create {
    #[param(
        display = "Models",
        default = String::from("*"),
        placeholder = "103, 160, battery",
        desc = "* for every known model, or model ids or names (common, inverter, mppt, \
                inverter_2 …) separated by commas."
    )]
    select: String,
    #[param(display = "Folder", default = String::from("sunspec"))]
    folder: String,
    #[param(
        display = "Merge",
        default = true,
        desc = "Add only the points the device does not have; the others keep their settings and history."
    )]
    merge: bool,
    #[param(
        display = "Overwrite",
        default = false,
        desc = "Replace a folder of that name with everything in it."
    )]
    overwrite: bool,
    #[param(display = "Poll rate (s)", default = 5.0, min = 0.01, max = 86_400.0)]
    poll_s: f64,
    #[param(
        display = "Writable settings",
        default = false,
        desc = "Make the model's read-write points writable (controls and settings)."
    )]
    writable: bool,
    #[param(
        display = "Skip not implemented",
        default = true,
        desc = "Leave out the points that hold SunSpec's not-implemented value now."
    )]
    skip_unimplemented: bool,
    #[param(
        display = "Scale factors as points",
        default = false,
        desc = "Also make a point of each scale factor register."
    )]
    scale_factors: bool,
    #[param(
        display = "Base address",
        min = 0,
        max = 65_533,
        desc = "Where the SunS marker is; empty tries 40000, 0 and 50000."
    )]
    base: Option<u64>,
}

/// What `create_from_sunspec` hands the framework.
#[derive(Args)]
struct Answer {
    folder: String,
    merge: bool,
    overwrite: bool,
    /// Point id → the point's params.
    points: BTreeMap<String, Value>,
    /// Keys of the reply beside the framework's.
    report: BTreeMap<String, Value>,
}

/// The device actions: `(name, meta)`.
pub fn actions() -> Vec<(&'static str, ActionMeta)> {
    let map = || ActionResult::Type(TypeCode::Map);
    vec![
        (
            SCAN,
            Scan::action()
                .level(Perm::Read)
                .display("SunSpec scan")
                .timeout_ms(ACTION_MS)
                .result(map()),
        ),
        (
            CREATE,
            Create::action()
                .level(Perm::Config)
                .display("Create from SunSpec")
                .timeout_ms(ACTION_MS)
                .result(map()),
        ),
    ]
}

/// The definition of model `id`, when this link knows it.
pub fn model(id: u16) -> Option<&'static Model> {
    models::MODELS.iter().find(|m| m.id == id)
}

/// One model found on the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub id: u16,
    /// Address of its `ID` register.
    pub addr: u16,
    /// `L`: registers after `ID` and `L`.
    pub len: u16,
}

impl Block {
    /// Registers with `ID` and `L`.
    fn words(&self) -> u16 {
        self.len.saturating_add(2)
    }
}

/// The map found: its base and models.
#[derive(Debug, Clone)]
pub struct Map {
    pub base: u16,
    pub blocks: Vec<Block>,
}

/// The register type a SunSpec point is read as; `None` for what makes no
/// point (pads, IPv6 and EUI-48 addresses).
pub fn dtype(k: Kind) -> Option<DType> {
    Some(match k {
        Kind::Int16 | Kind::Sunssf => DType::I16,
        Kind::Uint16 | Kind::Acc16 | Kind::Enum16 | Kind::Bitfield16 | Kind::Count => DType::U16,
        Kind::Int32 => DType::I32,
        Kind::Uint32 | Kind::Acc32 | Kind::Enum32 | Kind::Bitfield32 | Kind::Ipaddr => DType::U32,
        Kind::Int64 => DType::I64,
        Kind::Uint64 | Kind::Acc64 => DType::U64,
        Kind::Float32 => DType::F32,
        Kind::Float64 => DType::F64,
        Kind::String => DType::VarChar,
        Kind::Pad | Kind::Ipv6addr | Kind::Eui48 => return None,
    })
}

/// The "not implemented" rule of a SunSpec type.
pub fn not_impl_of(k: Kind) -> NotImpl {
    match k {
        Kind::Acc16 | Kind::Acc32 | Kind::Acc64 => NotImpl::Zero,
        _ => NotImpl::Sunspec,
    }
}

/// Whether `w` (the point's registers) hold the "not implemented" value of
/// the rule for a value of `dtype`.
pub fn not_implemented(rule: NotImpl, dtype: DType, w: &[u16]) -> bool {
    let all = |x: u16| !w.is_empty() && w.iter().all(|v| *v == x);
    let min = || w.first() == Some(&0x8000) && w.iter().skip(1).all(|v| *v == 0);
    match rule {
        NotImpl::None => false,
        NotImpl::Zero => all(0),
        NotImpl::Sunspec => match dtype {
            DType::U16 | DType::U32 | DType::U64 => all(0xFFFF),
            DType::I16 | DType::I32 | DType::I64 => min(),
            DType::F32 => {
                w.len() == 2 && f32::from_bits(u32::from(w[0]) << 16 | u32::from(w[1])).is_nan()
            }
            DType::F64 => {
                w.len() == 4
                    && f64::from_bits(w.iter().fold(0u64, |a, x| a << 16 | u64::from(*x))).is_nan()
            }
            DType::Char | DType::VarChar => all(0),
            _ => false,
        },
    }
}

/// A scale factor register's value: `10^sf` for the point, or why not.
pub fn scale_factor(word: u16) -> Result<i8, DriverError> {
    if word == 0x8000 {
        return Err(DriverError::Point(
            "scale factor not implemented by the device".into(),
        ));
    }
    // the register holds an int16
    let sf = i16::from_be_bytes(word.to_be_bytes());
    match i8::try_from(sf) {
        Ok(sf) if (-10..=10).contains(&sf) => Ok(sf),
        _ => Err(DriverError::Point(format!(
            "scale factor {sf} is outside -10…10"
        ))),
    }
}

/// One point of a model as laid out on the device.
#[derive(Debug, Clone)]
pub struct Laid {
    /// Its id in the tree: the model's prefix, its group and repeat, its
    /// own name, in snake case.
    pub id: String,
    pub pt: &'static Pt,
    pub addr: u16,
    /// Its registers, as read.
    pub words: Vec<u16>,
    /// The register of its scale factor.
    pub sf_reg: Option<u16>,
    /// A fixed scale factor (`10^n`).
    pub sf_fixed: i8,
    /// The model's `ID` or `L`.
    pub header: bool,
}

/// A model laid out: its points, and the groups left out.
#[derive(Debug, Clone, Default)]
pub struct Layout {
    pub points: Vec<Laid>,
    /// Groups not laid out (nested groups, or after one), points whose scale
    /// factor the device's model is too short for, and how many points or
    /// groups it has no registers for.
    pub left_out: Vec<String>,
    /// Points and groups past the model's registers.
    short: usize,
}

/// Lay model `m` out from `words` (its registers from `ID` on, read at
/// `addr`), its point ids starting with `prefix`.
pub fn layout(m: &'static Model, prefix: &str, addr: u16, words: &[u16]) -> Layout {
    let mut out = Layout::default();
    let mut off = 0u32;
    let mut top: HashMap<&str, (u16, u32)> = HashMap::new();
    for (i, pt) in m.points.iter().enumerate() {
        let id = format!("{prefix}_{}", pt.id);
        if let Some(a) = place(&mut out, words, addr, pt, off, id, i < 2) {
            top.insert(pt.name, (a, off));
        }
        off += u32::from(pt.size);
    }
    resolve(&mut out, 0, &HashMap::new(), &top);
    for (gi, g) in m.groups.iter().enumerate() {
        if g.nested {
            out.left_out
                .extend(m.groups[gi..].iter().map(|g| g.name.to_owned()));
            break;
        }
        let size = Pt::total(g.points);
        if size == 0 {
            continue;
        }
        let room = u32::try_from(words.len())
            .unwrap_or(u32::MAX)
            .saturating_sub(off)
            / size;
        let count = match g.count {
            Count::Fixed(n) => u32::from(n),
            Count::Fill => room,
            Count::Point(name) => top
                .get(name)
                .and_then(|(_, o)| words.get(usize::try_from(*o).unwrap_or(usize::MAX)))
                .filter(|v| **v != 0xFFFF)
                .map_or(0, |v| u32::from(*v)),
        };
        if count > room {
            out.short += 1;
        }
        let repeats = g.count != Count::Fixed(1);
        for n in 1..=count.min(room).min(MAX_REPEATS) {
            let from = out.points.len();
            let mut local = HashMap::new();
            for pt in g.points {
                let id = if repeats {
                    format!("{prefix}_{}_{n}_{}", g.id, pt.id)
                } else {
                    format!("{prefix}_{}_{}", g.id, pt.id)
                };
                if let Some(a) = place(&mut out, words, addr, pt, off, id, false) {
                    local.insert(pt.name, a);
                }
                off += u32::from(pt.size);
            }
            resolve(&mut out, from, &local, &top);
        }
    }
    if out.short > 0 {
        let n = out.short;
        out.left_out
            .push(format!("{n} points or groups past the model's length"));
    }
    out
}

/// Repeats of one group laid out at most.
const MAX_REPEATS: u32 = 256;

/// Lay `pt` out at `off` registers into the model (read at `addr`):
/// its address, or `None` when the model's registers end before it
/// (counted in [`Layout::short`]).
fn place(
    out: &mut Layout,
    words: &[u16],
    addr: u16,
    pt: &'static Pt,
    off: u32,
    id: String,
    header: bool,
) -> Option<u16> {
    let a = u16::try_from(u32::from(addr) + off).ok();
    let from = usize::try_from(off).ok()?;
    let w = a.and(words.get(from..from + usize::from(pt.size)));
    let (Some(a), Some(w)) = (a, w) else {
        out.short += 1;
        return None;
    };
    out.points.push(Laid {
        id,
        pt,
        addr: a,
        words: w.to_vec(),
        sf_reg: None,
        sf_fixed: 0,
        header,
    });
    Some(a)
}

/// Scale factors of the points of `out` from `from` on: a point named in
/// their group (`local`) first, then at the model's top. A point whose
/// scale factor the model has no register for is left out: its value has
/// no known scale.
fn resolve(
    out: &mut Layout,
    from: usize,
    local: &HashMap<&str, u16>,
    top: &HashMap<&str, (u16, u32)>,
) {
    for mut l in out.points.split_off(from) {
        match l.pt.sf {
            Sf::None => {}
            Sf::Fixed(n) => l.sf_fixed = n,
            Sf::Point(name) => {
                l.sf_reg = local
                    .get(name)
                    .copied()
                    .or_else(|| top.get(name).map(|(a, _)| *a));
                if l.sf_reg.is_none() {
                    out.left_out
                        .push(format!("{} (no scale factor {name})", l.id));
                    continue;
                }
            }
        }
        out.points.push(l);
    }
}

/// The point to make of `l`, or `None` for what makes no point (the
/// model header, pads, scale factors unless asked).
fn point_of(l: &Laid, a: &Create) -> Option<Point> {
    if l.header || (l.pt.kind == Kind::Sunssf && !a.scale_factors) {
        return None;
    }
    let dtype = dtype(l.pt.kind)?;
    let not_impl = not_impl_of(l.pt.kind);
    if a.skip_unimplemented && not_implemented(not_impl, dtype, &l.words) {
        return None;
    }
    Some(Point {
        table: Table::Holding,
        addr: l.addr,
        dtype,
        bit: 0,
        regs: u8::try_from(l.pt.size).unwrap_or(u8::MAX),
        poll_s: a.poll_s,
        scale: 10f64.powi(l.sf_fixed.into()),
        offset: 0.0,
        writable: a.writable && l.pt.rw,
        unit: l.pt.units.to_owned(),
        writable_by_master: false,
        sf_reg: l.sf_reg,
        not_implemented: not_impl,
    })
}

/// Read `n` registers from `addr` in reads of at most the device's
/// `max_regs`.
async fn read(t: &mut Master, dev: &Device, addr: u16, n: u16) -> Result<Vec<u16>, LinkError> {
    let step = dev.max_regs.clamp(1, crate::codec::MAX_REGISTERS);
    let mut out = Vec::with_capacity(n.into());
    let mut a = addr;
    let end = u32::from(addr) + u32::from(n);
    while u32::from(a) < end {
        let count = u16::try_from((end - u32::from(a)).min(step.into())).unwrap_or(step);
        let w = t
            .read(Table::Holding, a, count)
            .await
            .map_err(action_err)?
            .map_err(exception_err)?;
        if w.len() < usize::from(count) {
            return Err(LinkError::invalid_parameter("short read"));
        }
        out.extend_from_slice(&w[..count.into()]);
        a = a.saturating_add(count);
    }
    Ok(out)
}

fn out_of_time(started: tokio::time::Instant) -> Result<(), LinkError> {
    if started.elapsed() > BUDGET {
        return Err(LinkError::timeout(
            "the SunSpec map takes longer to read than an action may run",
        ));
    }
    Ok(())
}

/// Find the SunSpec map (at `base`, or the first of [`BASES`] that holds
/// the marker) and walk its models.
pub async fn discover(
    t: &mut Master,
    dev: &Device,
    base: Option<u16>,
    started: tokio::time::Instant,
) -> Result<Map, LinkError> {
    if !t.select(dev.unit) {
        return Err(LinkError::invalid_parameter(NO_RTU_BROADCAST));
    }
    let tried: Vec<u16> = base.map_or_else(|| BASES.to_vec(), |b| vec![b]);
    let mut found = None;
    for b in &tried {
        match t.read(Table::Holding, *b, 2).await.map_err(action_err)? {
            Ok(w) if w.get(..2) == Some(&MARKER[..]) => {
                found = Some(*b);
                break;
            }
            // an exception or other words: not here
            _ => {}
        }
    }
    let Some(base) = found else {
        let at: Vec<String> = tried.iter().map(u16::to_string).collect();
        return Err(LinkError::new(
            Status::NotFound,
            format!("no SunSpec marker (SunS) at {}", at.join(", ")),
        ));
    };
    let mut blocks = Vec::new();
    let mut a = u32::from(base) + 2;
    loop {
        out_of_time(started)?;
        if blocks.len() == MAX_MODELS {
            return Err(LinkError::invalid_parameter(format!(
                "more than {MAX_MODELS} models: no end model found"
            )));
        }
        let at = u16::try_from(a)
            .ok()
            .filter(|a| *a < u16::MAX)
            .ok_or_else(|| LinkError::invalid_parameter("the SunSpec map runs past 65535"))?;
        let w = read(t, dev, at, 2).await?;
        let (id, len) = (w[0], w[1]);
        if id == END {
            break;
        }
        if u32::from(at) + 2 + u32::from(len) > 65_536 {
            return Err(LinkError::invalid_parameter(format!(
                "model {id} at {at} runs past 65535"
            )));
        }
        blocks.push(Block { id, addr: at, len });
        a = u32::from(at) + 2 + u32::from(len);
    }
    Ok(Map { base, blocks })
}

/// The tree prefix of each block: the model's prefix, `_2`, `_3` … for a
/// second and third model of the same prefix; `None` for unknown models.
pub fn prefixes(blocks: &[Block]) -> Vec<Option<String>> {
    let mut seen: HashMap<&str, u32> = HashMap::new();
    blocks
        .iter()
        .map(|b| {
            let m = model(b.id)?;
            let n = seen.entry(m.prefix).or_default();
            *n += 1;
            Some(if *n == 1 {
                m.prefix.to_owned()
            } else {
                format!("{}_{n}", m.prefix)
            })
        })
        .collect()
}

fn map<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Map(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

fn base_arg(b: Option<u64>) -> Result<Option<u16>, LinkError> {
    b.map(|b| u16::try_from(b).map_err(|e| LinkError::invalid_parameter(format!("base: {e}"))))
        .transpose()
}

/// `sunspec_scan {base?}` → `{base, models: [{id, name, label, prefix,
/// addr, length, known}], common: {manufacturer, model, options, version,
/// serial}}` (common when the device has model 1).
pub async fn scan(t: &mut Master, dev: &Device, args: &Value) -> Result<Value, LinkError> {
    let a = Scan::decode(args.clone())?;
    let started = tokio::time::Instant::now();
    let found = discover(t, dev, base_arg(a.base)?, started).await?;
    let mut rows = Vec::new();
    let mut common = None;
    for (b, prefix) in found.blocks.iter().zip(prefixes(&found.blocks)) {
        let m = model(b.id);
        let mut row = BTreeMap::from([
            ("id".to_owned(), Value::UInt(b.id.into())),
            ("addr".to_owned(), Value::UInt(b.addr.into())),
            ("length".to_owned(), Value::UInt(b.len.into())),
            ("known".to_owned(), Value::Bool(m.is_some())),
        ]);
        if let (Some(m), Some(p)) = (m, prefix) {
            row.insert("name".into(), Value::from(m.name));
            row.insert("label".into(), Value::from(m.label));
            row.insert("prefix".into(), Value::Str(p));
            if m.id == 1 && common.is_none() {
                out_of_time(started)?;
                let words = read(t, dev, b.addr, b.words()).await?;
                common = Some(identification(m, b.addr, &words));
            }
        }
        rows.push(Value::Map(row));
    }
    let mut out = BTreeMap::from([
        ("base".to_owned(), Value::UInt(found.base.into())),
        ("models".to_owned(), Value::Array(rows)),
    ]);
    if let Some(c) = common {
        out.insert("common".into(), c);
    }
    Ok(Value::Map(out))
}

/// The common model's strings by their meaning.
fn identification(m: &'static Model, addr: u16, words: &[u16]) -> Value {
    let laid = layout(m, "common", addr, words);
    let mut out = BTreeMap::new();
    for l in &laid.points {
        let key = match l.pt.name {
            "Mn" => "manufacturer",
            "Md" => "model",
            "Opt" => "options",
            "Vr" => "version",
            "SN" => "serial",
            _ => continue,
        };
        if let Ok(Value::Str(s)) = crate::codec::decode(DType::VarChar, &l.words, 0, 1.0, 0.0) {
            out.insert(key.to_owned(), Value::Str(s));
        }
    }
    Value::Map(out)
}

/// Whether block `b` (tree prefix `prefix`) is picked by `select`.
fn picked(select: &BTreeSet<String>, b: &Block, m: &Model, prefix: &str) -> bool {
    select.contains("*")
        || select.contains(&b.id.to_string())
        || select.contains(m.name)
        || select.contains(prefix)
        || select.contains(m.prefix)
}

/// `create_from_sunspec` → the folder to import (see [`Create`]), with
/// `models` (the tree prefix of every model taken), `unknown_models` (ids
/// found and not known) and `left_out` (groups not laid out, by model).
pub async fn create(t: &mut Master, dev: &Device, args: &Value) -> Result<Value, LinkError> {
    let a = Create::decode(args.clone())?;
    let select: BTreeSet<String> = a
        .select
        .split(',')
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect();
    if select.is_empty() {
        return Err(LinkError::invalid_parameter("select: no model named"));
    }
    let started = tokio::time::Instant::now();
    let found = discover(t, dev, base_arg(a.base)?, started).await?;
    let mut points = BTreeMap::new();
    let mut taken = Vec::new();
    let mut unknown = BTreeSet::new();
    let mut left_out = BTreeMap::new();
    for (b, prefix) in found.blocks.iter().zip(prefixes(&found.blocks)) {
        let (Some(m), Some(prefix)) = (model(b.id), prefix) else {
            unknown.insert(b.id);
            continue;
        };
        if !picked(&select, b, m, &prefix) {
            continue;
        }
        out_of_time(started)?;
        let words = read(t, dev, b.addr, b.words()).await?;
        let laid = layout(m, &prefix, b.addr, &words);
        for l in &laid.points {
            if let Some(p) = point_of(l, &a) {
                points.insert(l.id.clone(), Value::Map(p.to_map()));
            }
        }
        if !laid.left_out.is_empty() {
            let names = laid.left_out.into_iter().map(Value::Str).collect();
            left_out.insert(prefix.clone(), Value::Array(names));
        }
        taken.push(Value::Str(prefix));
    }
    if taken.is_empty() {
        return Err(LinkError::new(
            Status::NotFound,
            format!("no known model on the device matches {:?}", a.select),
        ));
    }
    let report = BTreeMap::from([
        ("base".to_owned(), Value::UInt(found.base.into())),
        ("models".to_owned(), Value::Array(taken)),
        (
            "unknown_models".to_owned(),
            Value::Array(unknown.into_iter().map(|i| Value::UInt(i.into())).collect()),
        ),
        ("left_out".to_owned(), Value::Map(left_out)),
    ]);
    Ok(map([
        ("folder", Value::Str(a.folder)),
        ("merge", Value::Bool(a.merge)),
        ("overwrite", Value::Bool(a.overwrite)),
        ("points", Value::Map(points)),
        ("report", Value::Map(report)),
    ]))
}

/// The folder `create_from_sunspec` answered, as the framework imports it.
pub fn convert_folder(args: &Value) -> Result<FolderImport, LinkError> {
    let a = Answer::decode(args.clone())?;
    let mut report = a.report;
    report.insert(
        "selected".into(),
        Value::UInt(u64::try_from(a.points.len()).unwrap_or(u64::MAX)),
    );
    let children = a
        .points
        .into_iter()
        .map(|(name, params)| {
            let p = Point::from_value(&params)?;
            Ok(Node {
                level: BLevel::Point,
                name,
                params: p.to_map(),
                enabled: true,
                children: Vec::new(),
            })
        })
        .collect::<Result<Vec<Node>, LinkError>>()?;
    Ok(FolderImport {
        folder: Node {
            level: BLevel::Folder,
            name: a.folder,
            params: BTreeMap::new(),
            enabled: true,
            children,
        },
        overwrite: a.overwrite,
        merge: a.merge,
        report,
    })
}

#[cfg(test)]
mod tests;
