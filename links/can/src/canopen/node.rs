//! The driver's CANopen part (ADR 0072): the device kind `canopen_node`,
//! its points (SDO objects, PDO entries, NMT state, emergencies), its
//! poll, writes and actions. The protocol is in the parent module; the
//! bus keeps the heartbeats, emergencies and SDO answers.

use super::eds::{self, Eds};
use super::sdo::{self, SdoError};
use super::{CoType, CobId, Emcy, MapEntry, NmtCommand, NmtState, MAX_NODE};
use crate::bus::{Bus, BusState, CoNode, Task};
use crate::frame::Frame;
use crate::signal::{ByteOrder, Layout, ValueType};
use crate::{
    action_error, row, send_error, table, CoPoint, Dev, Plan, Point, PointParams, Transport, View,
};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;
use tokio::time::Instant;
use wyrm_core::meta::ActionResult;
use wyrm_core::{ActionMeta, Perm, Status, TypeCode, Value};
use wyrm_link_sdk::driver::params::{normalize, ParamSpec};
use wyrm_link_sdk::driver::{
    branch, Arrival, DriverError, FolderImport, ParamEnum as _, Params, PointId,
};
use wyrm_link_sdk::{Args, LinkError, Params};

/// The wait between NMT starts of a node that stays pre-operational.
const START_AGAIN: Duration = Duration::from_secs(2);

/// A CANopen node.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct CanopenParams {
    #[param(min = 1, max = 127, display = "Node id")]
    pub node_id: u8,
    #[param(
        default = 0,
        min = 0,
        max = 65_535,
        display = "Heartbeat timeout (ms)",
        desc = "no heartbeat for this long: the node is silent; 0: not watched"
    )]
    pub heartbeat_ms: u32,
    #[param(
        default = 0,
        min = 0,
        max = 65_535,
        display = "Guard time (ms)",
        desc = "node guarding: ask the node this often (needs transmit); 0: off"
    )]
    pub guard_ms: u32,
    #[param(default = 3, min = 1, max = 255, display = "Life time factor")]
    pub life_factor: u8,
    #[param(
        default = 500,
        min = 10,
        max = 30_000,
        display = "SDO timeout (ms)",
        desc = "the wait for each SDO answer"
    )]
    pub sdo_timeout_ms: u32,
    #[param(
        default = 0,
        min = 0,
        max = 3_600_000,
        display = "PDO timeout (ms)",
        desc = "no TPDO for this long: its points are stale; 0: never"
    )]
    pub pdo_timeout_ms: u32,
    #[param(
        default = false,
        display = "Start the node",
        desc = "send NMT start when it boots or stays pre-operational (needs transmit)"
    )]
    pub start_node: bool,
}

/// A CANopen node, checked.
#[derive(Debug, Clone, PartialEq)]
pub struct CanopenDev {
    pub p: CanopenParams,
}

impl Params for CanopenDev {
    fn schema() -> Vec<ParamSpec> {
        CanopenParams::schema()
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_link_sdk::Result<Self> {
        Ok(CanopenDev {
            p: CanopenParams::from_map(m)?,
        })
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        self.p.to_map()
    }
}

impl CanopenDev {
    /// A node with every other param at its default.
    pub fn of(node_id: u8) -> wyrm_link_sdk::Result<CanopenDev> {
        let given = Value::Map(BTreeMap::from([(
            "node_id".to_owned(),
            Value::UInt(node_id.into()),
        )]));
        CanopenDev::from_map(&normalize(&CanopenParams::schema(), &given)?)
    }

    fn sdo_timeout(&self) -> Duration {
        Duration::from_millis(self.p.sdo_timeout_ms.into())
    }
}

/// Parse an object index: `0x6000`, `6000h`, `24576`.
pub fn parse_index(text: &str) -> Option<u16> {
    crate::parse_id(text).and_then(|n| u16::try_from(n).ok())
}

/// The layout, value type and CANopen part of a point of `p`.
pub fn point_of(
    p: &PointParams,
    layout: Layout,
) -> wyrm_link_sdk::Result<(Layout, ValueType, Option<CoPoint>)> {
    if !p.view.canopen() {
        return Ok((layout, p.value_type, None));
    }
    let ty = p.data_type;
    let mut co = CoPoint {
        index: 0,
        sub: p.subindex,
        ty,
        cob: None,
    };
    let mut layout = Layout {
        start: 0,
        len: ty.bits().unwrap_or(8),
        order: ByteOrder::Little,
    };
    match p.view {
        View::Sdo => {
            co.index = parse_index(&p.index).ok_or_else(|| {
                LinkError::invalid_parameter("index: the object's index, hex with 0x")
            })?;
        }
        View::Tpdo | View::Rpdo => {
            if ty.bits().is_none() {
                return Err(LinkError::invalid_parameter(
                    "data_type: a PDO entry is a number or a bool",
                ));
            }
            let rpdo = p.view == View::Rpdo;
            co.cob = Some(match p.cob_id.trim() {
                "" => CobId::default_of(p.pdo, rpdo).ok_or_else(|| {
                    LinkError::invalid_parameter("cob_id: PDOs past 4 need their COB-ID")
                })?,
                text => CobId::parse(text).ok_or_else(|| {
                    LinkError::invalid_parameter(
                        "cob_id: a number or $NODEID+<number>, without bit 31",
                    )
                })?,
            });
            layout = Layout {
                start: p.start_bit,
                len: p.length,
                order: ByteOrder::Little,
            };
            if layout.start + layout.len > 64 * 8 {
                return Err(LinkError::invalid_parameter(
                    "start_bit: the entry ends past 64 bytes",
                ));
            }
            layout
                .check(ty.value_type())
                .map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
        }
        _ => {}
    }
    Ok((layout, ty.value_type(), Some(co)))
}

/// The value of an SDO object's bytes.
fn sdo_value(p: &Point, co: &CoPoint, data: &[u8]) -> Result<Value, DriverError> {
    match co.ty {
        CoType::VisibleString => {
            let end = data.iter().position(|b| *b == 0).unwrap_or(data.len());
            Ok(Value::Str(
                String::from_utf8_lossy(data.get(..end).unwrap_or(data)).into_owned(),
            ))
        }
        CoType::OctetString => Ok(Value::Str(wyrm_core::hex::encode_upper(data))),
        _ => {
            let need = p.layout.bytes_needed();
            if data.len() < need {
                return Err(DriverError::Point(format!(
                    "{} bytes, the type takes {need}",
                    data.len()
                )));
            }
            p.decode(data)
        }
    }
}

/// The bytes an SDO download of `v` sends.
fn sdo_bytes(p: &Point, co: &CoPoint, v: &Value) -> Result<Vec<u8>, DriverError> {
    match (co.ty, v) {
        (CoType::VisibleString, Value::Str(s)) => Ok(s.as_bytes().to_vec()),
        (CoType::OctetString, Value::Str(s)) => {
            let t: String = s.chars().filter(|c| !c.is_whitespace()).collect();
            wyrm_core::hex::decode(&t).ok_or_else(|| DriverError::Point("hex bytes".into()))
        }
        (CoType::VisibleString | CoType::OctetString, _) => {
            Err(DriverError::Point("a text value".into()))
        }
        _ => {
            let raw = p.encode(v)?;
            let mut data = vec![0u8; p.layout.bytes_needed()];
            p.layout
                .insert(&mut data, raw)
                .map_err(|e| DriverError::Point(e.to_string()))?;
            Ok(data)
        }
    }
}

fn sdo_error(e: SdoError) -> DriverError {
    match e {
        SdoError::Timeout(_) => DriverError::Device(e.to_string()),
        SdoError::Busy(_) | SdoError::Abort(_) | SdoError::Protocol { .. } => {
            DriverError::Point(e.to_string())
        }
        SdoError::Send(_) => DriverError::Device(e.to_string()),
    }
}

fn sdo_action_error(e: SdoError) -> LinkError {
    match e {
        SdoError::Timeout(_) => LinkError::new(Status::Timeout, e.to_string()),
        SdoError::Busy(_) => LinkError::new(Status::Busy, e.to_string()),
        SdoError::Abort(_) | SdoError::Protocol { .. } => {
            LinkError::new(Status::InvalidMessage, e.to_string())
        }
        SdoError::Send(_) => LinkError::new(Status::PermissionDenied, e.to_string()),
    }
}

/// What a node runs on its own: node guarding.
pub fn start_tasks(bus: &Bus, d: &CanopenDev) -> Vec<Task> {
    let mut tasks = Vec::new();
    if d.p.guard_ms > 0 && bus.cfg().transmit {
        let n = d.p.node_id;
        bus.guard(n);
        tasks.push(bus.every(
            Duration::from_millis(d.p.guard_ms.into()),
            move |bus| async move {
                if let Err(e) = bus.send(&super::guard_frame(n)).await {
                    tracing::debug!("node guarding of {n} not sent: {e}");
                }
            },
        ));
    }
    tasks
}

/// How long a poll of `points` may take: every SDO object may wait for
/// its answers.
pub fn poll_budget(dev: &Dev, points: &[(PointId, Point)]) -> Duration {
    let Dev::Canopen(d) = dev else {
        return Duration::ZERO;
    };
    let sdo = points.iter().filter(|(_, p)| p.p.view == View::Sdo).count();
    // an object of a few segments; a silent node fails the rest at once
    d.sdo_timeout()
        .saturating_mul(u32::try_from(sdo.min(8) * 4).unwrap_or(32))
}

fn all_err(plan: &Plan, e: &DriverError) -> Vec<(PointId, Result<Value, DriverError>)> {
    plan.points
        .iter()
        .map(|(id, _)| (id.clone(), Err(e.clone())))
        .collect()
}

/// The last NMT start the link sent to a node on its own.
#[derive(Debug, Clone, Copy)]
pub struct Started {
    at: Instant,
    /// The node's boot-ups until then.
    boots: u64,
}

/// Whether `start_node` has a reason to start the node: a boot-up (once
/// each), or a report after the last start that it is still pre-operational.
/// The state of a node that tells nothing after its boot-up is no reason.
fn start_due(node: &CoNode, last: Option<&Started>, now: Instant) -> bool {
    if !matches!(node.state, NmtState::BootUp | NmtState::PreOperational) {
        return false;
    }
    last.is_none_or(|s| {
        s.boots != node.boots
            || (node.state == NmtState::PreOperational
                && now.duration_since(s.at) >= START_AGAIN
                && node.at.is_some_and(|at| at > s.at))
    })
}

fn ms(d: Duration) -> u128 {
    d.as_millis()
}

/// Poll a CANopen node.
pub async fn poll(
    t: &mut Transport,
    d: &CanopenDev,
    plan: &Plan,
) -> Vec<(PointId, Result<Value, DriverError>)> {
    if !t.bus.cfg().canopen {
        return all_err(
            plan,
            &DriverError::Device("the connection's CANopen is off".into()),
        );
    }
    if t.bus.state().bus == BusState::BusOff {
        return all_err(plan, &DriverError::Device("bus off".into()));
    }
    let n = d.p.node_id;
    let now = Instant::now();
    let node = t.bus.co_node(n).unwrap_or_default();
    let since = node.at.unwrap_or(t.opened);
    if d.p.heartbeat_ms > 0 {
        let limit = Duration::from_millis(d.p.heartbeat_ms.into());
        if now.duration_since(since) > limit {
            let why = format!("no heartbeat for {} ms", ms(now.duration_since(since)));
            return all_err(plan, &DriverError::Device(why));
        }
    }
    if d.p.guard_ms > 0 {
        if !t.bus.cfg().transmit {
            return all_err(
                plan,
                &DriverError::Device("node guarding needs transmit".into()),
            );
        }
        let life = Duration::from_millis(u64::from(d.p.guard_ms) * u64::from(d.p.life_factor));
        if now.duration_since(since) > life {
            let why = format!(
                "node guarding: no answer for {} ms",
                ms(now.duration_since(since))
            );
            return all_err(plan, &DriverError::Device(why));
        }
    }
    if d.p.start_node
        && t.bus.cfg().transmit
        && start_due(&node, t.started.get(&n), now)
        && !t.bus.nmt_held(n)
    {
        match t.bus.nmt(NmtCommand::Start, n).await {
            Ok(()) => {
                let boots = node.boots;
                t.started.insert(n, Started { at: now, boots });
            }
            Err(e) => tracing::debug!("NMT start of node {n} not sent: {e}"),
        }
    }
    let pdo_limit =
        (d.p.pdo_timeout_ms > 0).then(|| Duration::from_millis(d.p.pdo_timeout_ms.into()));
    let mut out = Vec::new();
    let mut sdo_points = Vec::new();
    let last = node.emcy.back();
    {
        let st = t.bus.state();
        for (id, p) in &plan.points {
            let Some(co) = p.co else {
                out.push((
                    id.clone(),
                    Err(DriverError::Point(format!(
                        "view {} is for messages, not CANopen nodes",
                        p.p.view.name()
                    ))),
                ));
                continue;
            };
            let v = match p.p.view {
                View::Sdo => {
                    sdo_points.push((id, p, co));
                    continue;
                }
                View::Tpdo | View::Rpdo => {
                    let Some(cob) = co.cob else { continue };
                    let Some(seen) = st.frames.get(&cob.key(n)) else {
                        continue;
                    };
                    let silent = p.p.view == View::Tpdo
                        && pdo_limit.is_some_and(|l| now.duration_since(seen.at) > l);
                    if silent {
                        Err(DriverError::Device(format!(
                            "no PDO for {} ms",
                            ms(now.duration_since(seen.at))
                        )))
                    } else {
                        p.decode(&seen.data)
                    }
                }
                View::NmtState => Ok(Value::UInt(node.state.index())),
                View::EmcyCode => Ok(Value::UInt(last.map_or(0, |e| e.code.into()))),
                View::ErrorRegister => Ok(Value::UInt(last.map_or(0, |e| e.register.into()))),
                View::Emcy => Ok(Value::Str(last.map(|e| e.to_string()).unwrap_or_default())),
                View::EmcyCount => Ok(Value::UInt(node.emcy_count)),
                View::BootCount => Ok(Value::UInt(node.boots)),
                _ => continue,
            };
            out.push((id.clone(), v));
        }
    }
    let mut silent: Option<DriverError> = None;
    for (id, p, co) in sdo_points {
        if let Some(e) = &silent {
            out.push((id.clone(), Err(e.clone())));
            continue;
        }
        let got = t
            .bus
            .sdo(n, sdo::Client::upload(co.index, co.sub), d.sdo_timeout())
            .await;
        let v = match got {
            Ok(data) => sdo_value(p, &co, &data),
            Err(e @ (SdoError::Timeout(_) | SdoError::Send(_))) => {
                let e = sdo_error(e);
                silent = Some(e.clone());
                Err(e)
            }
            // a transfer of ours with this node (an action) takes longer:
            // its objects keep their values until the next poll
            Err(SdoError::Busy(_)) => break,
            Err(e) => Err(sdo_error(e)),
        };
        out.push((id.clone(), v));
    }
    out
}

/// Write a point of a CANopen node: an SDO download or an RPDO.
pub async fn write(
    t: &mut Transport,
    d: &CanopenDev,
    p: &Point,
    v: &Value,
) -> Result<(), DriverError> {
    let Some(co) = p.co.filter(|_| p.p.writable) else {
        return Err(DriverError::Point("point is read-only".into()));
    };
    match p.p.view {
        View::Sdo => {
            let data = sdo_bytes(p, &co, v)?;
            t.bus
                .sdo(
                    d.p.node_id,
                    sdo::Client::download(co.index, co.sub, data),
                    d.sdo_timeout(),
                )
                .await
                .map(|_| ())
                .map_err(sdo_error)
        }
        View::Rpdo => {
            let Some(cob) = co.cob else {
                return Err(DriverError::Point("no COB-ID".into()));
            };
            let key = cob.key(d.p.node_id);
            let raw = p.encode(v)?;
            let tx = crate::TxKey::Raw(key);
            let mut next = {
                let map = t.payloads.lock().unwrap_or_else(|e| e.into_inner());
                map.get(&tx).cloned().unwrap_or_default()
            };
            next.resize(p.layout.bytes_needed().max(next.len()), 0);
            p.layout
                .insert(&mut next, raw)
                .map_err(|e| DriverError::Point(e.to_string()))?;
            let f = Frame::data(key, false, false, next.clone())
                .map_err(|e| DriverError::Point(e.to_string()))?;
            t.bus.send(&f).await.map_err(send_error)?;
            // the payload only once it is sent: a refused write leaves it
            let mut map = t.payloads.lock().unwrap_or_else(|e| e.into_inner());
            map.insert(tx, next);
            Ok(())
        }
        _ => Err(DriverError::Point("point is read-only".into())),
    }
}

/// Size the payload of each RPDO of the plan to its entries, so the
/// first write sends the whole PDO.
pub fn size_rpdos(t: &Transport, d: &CanopenDev, plan: &Plan) {
    let mut map = t.payloads.lock().unwrap_or_else(|e| e.into_inner());
    for (_, p) in &plan.points {
        let (View::Rpdo, Some(cob)) = (p.p.view, p.co.and_then(|c| c.cob)) else {
            continue;
        };
        let entry = map
            .entry(crate::TxKey::Raw(cob.key(d.p.node_id)))
            .or_default();
        let need = p.layout.bytes_needed();
        if entry.len() < need {
            entry.resize(need, 0);
        }
    }
}

/// `nmt` of a node, `nmt_all` of a connection.
#[derive(Args)]
pub struct Nmt {
    #[param(
        choice,
        display = "Command",
        desc = "start, stop, pre_operational, reset_node or reset_communication"
    )]
    pub command: NmtCommand,
}

/// `sdo_read`.
#[derive(Args)]
pub struct SdoRead {
    #[param(display = "Index", placeholder = "0x1018")]
    pub index: String,
    #[param(display = "Sub-index", default = 0, min = 0, max = 255)]
    pub subindex: u64,
}

/// `sdo_write`.
#[derive(Args)]
pub struct SdoWrite {
    #[param(display = "Index", placeholder = "0x6200")]
    pub index: String,
    #[param(display = "Sub-index", default = 0, min = 0, max = 255)]
    pub subindex: u64,
    #[param(
        display = "Data (hex)",
        placeholder = "01",
        desc = "little endian, as the object holds it"
    )]
    pub data: String,
}

/// `scan_nodes`.
#[derive(Args)]
pub struct ScanNodes {
    #[param(display = "First node", default = 1, min = 1, max = 127)]
    pub first: u64,
    #[param(display = "Last node", default = 127, min = 1, max = 127)]
    pub last: u64,
    #[param(display = "Wait per node (ms)", default = 100, min = 10, max = 2000)]
    pub timeout_ms: u64,
}

/// `read_pdo_mapping`.
#[derive(Args)]
pub struct ReadMapping {
    #[param(display = "Folder", default = String::from("pdo"))]
    pub folder: String,
}

/// The answer of `read_pdo_mapping` as `convert_folder` takes it: one
/// line per PDO, `<tpdo|rpdo> <n> <cob-id> <entry hex>…`.
#[derive(Args)]
pub struct MappingAnswer {
    #[param(display = "Folder")]
    pub folder: String,
    #[param(display = "Mapping", default = String::new())]
    pub mapping: String,
}

/// `import_eds`.
#[derive(Args)]
pub struct ImportEds {
    #[param(
        display = "EDS or DCF",
        editor = "textarea",
        desc = "The file as text."
    )]
    pub eds: Option<String>,
    #[param(
        display = "File",
        editor = "file",
        desc = "The EDS or DCF as a file, instead of the text."
    )]
    pub file: Option<Vec<u8>>,
    #[param(display = "Folder", default = String::from("eds"))]
    pub folder: String,
    #[param(display = "PDOs", default = true, desc = "the objects the PDOs map")]
    pub pdos: bool,
    #[param(
        display = "SDO objects",
        default = String::new(),
        placeholder = "0x6000,0x2*",
        desc = "objects read by SDO: indices separated by commas, each may end in *; empty: none"
    )]
    pub objects: String,
    #[param(
        display = "Writable",
        default = false,
        desc = "objects the EDS says are writable take writes (SDO); RPDO entries always do"
    )]
    pub writable: bool,
    #[param(display = "SDO poll (s)", default = 5.0, min = 0.05, max = 86_400.0)]
    pub poll_s: f64,
}

/// Whether `action` is one of [`conn_actions`].
pub fn is_conn_action(action: &str) -> bool {
    conn_actions().iter().any(|(name, _)| *name == action)
}

/// The actions of a connection with CANopen, and of a node.
pub fn conn_actions() -> Vec<(&'static str, ActionMeta)> {
    let map = ActionResult::Type(TypeCode::Map);
    vec![
        (
            "canopen_nodes",
            <()>::action()
                .level(Perm::Read)
                .display("CANopen nodes")
                .result(map.clone()),
        ),
        (
            "nmt_all",
            // every node of the bus
            Nmt::action()
                .level(Perm::Config)
                .display("NMT to every node")
                .result(map.clone()),
        ),
        (
            "scan_nodes",
            ScanNodes::action()
                .level(Perm::Config)
                .display("Scan for CANopen nodes")
                .result(map)
                .timeout_ms(300_000),
        ),
    ]
}

pub fn node_actions() -> Vec<(&'static str, ActionMeta)> {
    let map = ActionResult::Type(TypeCode::Map);
    vec![
        (
            "nmt",
            Nmt::action()
                .level(Perm::Config)
                .display("NMT command")
                .result(map.clone()),
        ),
        (
            "sdo_read",
            SdoRead::action()
                .level(Perm::Read)
                .display("Read object (SDO)")
                .result(map.clone())
                .timeout_ms(60_000),
        ),
        (
            "sdo_write",
            SdoWrite::action()
                .level(Perm::Config)
                .display("Write object (SDO)")
                .result(map.clone())
                .timeout_ms(60_000),
        ),
        (
            "emergencies",
            <()>::action()
                .level(Perm::Read)
                .display("Emergencies")
                .result(map.clone()),
        ),
        (
            "read_pdo_mapping",
            ReadMapping::action()
                .level(Perm::Config)
                .display("Create points from the PDO mapping")
                .result(map.clone())
                .timeout_ms(120_000),
        ),
        (
            "import_eds",
            ImportEds::action()
                .level(Perm::Config)
                .display("Import EDS or DCF")
                .result(map),
        ),
    ]
}

fn age_of(at: Option<Instant>, now: Instant) -> Value {
    at.map_or(Value::Null, |at| {
        Value::UInt(u64::try_from(now.duration_since(at).as_millis()).unwrap_or(u64::MAX))
    })
}

fn node_cells(n: u8, c: &CoNode, now: Instant) -> [(&'static str, Value); 7] {
    [
        ("node", Value::UInt(n.into())),
        ("state", Value::Str(c.state.name().to_owned())),
        ("age_ms", age_of(c.at, now)),
        ("boots", Value::UInt(c.boots)),
        ("emcy_count", Value::UInt(c.emcy_count)),
        (
            "last_emcy",
            Value::Str(c.emcy.back().map(|e| e.to_string()).unwrap_or_default()),
        ),
        ("toggle_errors", Value::UInt(c.toggle_errors)),
    ]
}

/// `canopen_nodes`: what every node heard told.
pub fn nodes(t: &Transport) -> Value {
    let now = Instant::now();
    let rows = t
        .bus
        .co_nodes()
        .iter()
        .map(|(n, c)| row(node_cells(*n, c, now)))
        .collect();
    table(&node_cells(0, &CoNode::new(), now), &[], rows)
}

fn emcy_cells(e: &Emcy) -> [(&'static str, Value); 5] {
    [
        ("time", Value::UInt(e.time_us)),
        ("code", Value::Str(format!("0x{:04X}", e.code))),
        ("register", Value::UInt(e.register.into())),
        ("data", Value::Str(wyrm_core::hex::encode_upper(e.data))),
        ("text", Value::Str(super::emcy_text(e.code).to_owned())),
    ]
}

/// `emergencies`: the last emergencies of a node.
pub fn emergencies(t: &Transport, d: &CanopenDev) -> Value {
    let rows = t
        .bus
        .co_node(d.p.node_id)
        .map(|c| c.emcy.iter().map(|e| row(emcy_cells(e))).collect())
        .unwrap_or_default();
    table(&emcy_cells(&Emcy::parse(0, &[])), &[], rows)
}

pub async fn nmt(t: &Transport, node: u8, a: Nmt) -> Result<Value, LinkError> {
    t.bus.nmt(a.command, node).await.map_err(action_error)?;
    Ok(row([
        ("node", Value::UInt(node.into())),
        ("command", Value::Str(a.command.name().to_owned())),
    ]))
}

fn index_of(text: &str) -> Result<u16, LinkError> {
    parse_index(text).ok_or_else(|| LinkError::invalid_parameter("index: hex with 0x, or decimal"))
}

fn sub_of(n: u64) -> Result<u8, LinkError> {
    u8::try_from(n).map_err(|e| LinkError::invalid_parameter(format!("subindex: {e}")))
}

fn bytes_answer(index: u16, sub: u8, data: &[u8]) -> Value {
    let printable = !data.is_empty()
        && data
            .iter()
            .all(|b| b.is_ascii_graphic() || *b == b' ' || *b == 0);
    let mut fields = vec![
        ("index", Value::Str(format!("0x{index:04X}"))),
        ("subindex", Value::UInt(sub.into())),
        ("data", Value::Str(wyrm_core::hex::encode_upper(data))),
        (
            "length",
            Value::UInt(u64::try_from(data.len()).unwrap_or(0)),
        ),
    ];
    if data.len() <= 8 && !data.is_empty() {
        let mut le = [0u8; 8];
        for (o, b) in le.iter_mut().zip(data) {
            *o = *b;
        }
        fields.push(("unsigned", Value::UInt(u64::from_le_bytes(le))));
    }
    if printable {
        let end = data.iter().position(|b| *b == 0).unwrap_or(data.len());
        fields.push((
            "text",
            Value::Str(String::from_utf8_lossy(data.get(..end).unwrap_or(data)).into_owned()),
        ));
    }
    Value::Map(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

/// `sdo_read`. Runs off the owner task.
pub async fn sdo_read(bus: Bus, d: CanopenDev, a: SdoRead) -> Result<Value, LinkError> {
    let (index, sub) = (index_of(&a.index)?, sub_of(a.subindex)?);
    let data = bus
        .sdo(
            d.p.node_id,
            sdo::Client::upload(index, sub),
            d.sdo_timeout(),
        )
        .await
        .map_err(sdo_action_error)?;
    Ok(bytes_answer(index, sub, &data))
}

/// `sdo_write`. Runs off the owner task.
pub async fn sdo_write(bus: Bus, d: CanopenDev, a: SdoWrite) -> Result<Value, LinkError> {
    let (index, sub) = (index_of(&a.index)?, sub_of(a.subindex)?);
    let text: String = a.data.chars().filter(|c| !c.is_whitespace()).collect();
    let data = wyrm_core::hex::decode(&text)
        .ok_or_else(|| LinkError::invalid_parameter("data: hex bytes"))?;
    bus.sdo(
        d.p.node_id,
        sdo::Client::download(index, sub, data.clone()),
        d.sdo_timeout(),
    )
    .await
    .map_err(sdo_action_error)?;
    Ok(bytes_answer(index, sub, &data))
}

/// `scan_nodes`: ask every node in the range for its device type
/// (0x1000) and identity (0x1018). Runs off the owner task.
pub async fn scan(bus: Bus, a: ScanNodes) -> Result<Value, LinkError> {
    let first = u8::try_from(a.first).unwrap_or(1).max(1);
    let last = u8::try_from(a.last).unwrap_or(MAX_NODE).min(MAX_NODE);
    if first > last {
        return Err(LinkError::invalid_parameter("first: after last"));
    }
    let wait = Duration::from_millis(a.timeout_ms);
    let read = |n: u8, index: u16, sub: u8| {
        let bus = bus.clone();
        async move { bus.sdo(n, sdo::Client::upload(index, sub), wait).await }
    };
    let u32_of = |d: &[u8]| {
        let mut b = [0u8; 4];
        for (o, x) in b.iter_mut().zip(d) {
            *o = *x;
        }
        Value::Str(format!("0x{:08X}", u32::from_le_bytes(b)))
    };
    let mut rows = Vec::new();
    for n in first..=last {
        let device_type = match read(n, 0x1000, 0).await {
            Ok(d) => d,
            Err(SdoError::Timeout(_)) => continue,
            Err(e @ SdoError::Send(_)) => return Err(sdo_action_error(e)),
            Err(_) => Vec::new(),
        };
        let mut id = [Value::Null, Value::Null, Value::Null, Value::Null];
        for (sub, v) in (1u8..).zip(id.iter_mut()) {
            if let Ok(d) = read(n, 0x1018, sub).await {
                *v = u32_of(&d);
            }
        }
        let name = match read(n, 0x1008, 0).await {
            Ok(d) => Value::Str(
                String::from_utf8_lossy(&d)
                    .trim_end_matches('\0')
                    .to_owned(),
            ),
            Err(_) => Value::Null,
        };
        rows.push(row(scan_cells(n, u32_of(&device_type), id, name)));
    }
    Ok(table(
        &scan_cells(
            0,
            Value::Null,
            [Value::Null, Value::Null, Value::Null, Value::Null],
            Value::Null,
        ),
        &[],
        rows,
    ))
}

fn scan_cells(
    n: u8,
    device_type: Value,
    [vendor, product, revision, serial]: [Value; 4],
    name: Value,
) -> [(&'static str, Value); 7] {
    [
        ("node", Value::UInt(n.into())),
        ("device_type", device_type),
        ("vendor_id", vendor),
        ("product_code", product),
        ("revision", revision),
        ("serial", serial),
        ("device_name", name),
    ]
}

/// `read_pdo_mapping`: the PDOs a node is set to, read by SDO, as the
/// answer [`convert_mapping`] makes points of. Runs off the owner task.
pub async fn read_mapping(bus: Bus, d: CanopenDev, a: ReadMapping) -> Result<Value, LinkError> {
    wyrm_core::keyspace::validate_segment(&a.folder)
        .map_err(|e| LinkError::invalid_parameter(format!("folder: {e}")))?;
    let n = d.p.node_id;
    let wait = d.sdo_timeout();
    let read = |index: u16, sub: u8| {
        let bus = bus.clone();
        async move {
            bus.sdo(n, sdo::Client::upload(index, sub), wait)
                .await
                .map(|d| {
                    let mut b = [0u8; 4];
                    for (o, x) in b.iter_mut().zip(&d) {
                        *o = *x;
                    }
                    u32::from_le_bytes(b)
                })
        }
    };
    let mut lines = Vec::new();
    for (dir, comm, map) in [("tpdo", 0x1800u16, 0x1A00u16), ("rpdo", 0x1400, 0x1600)] {
        for k in 0..4u16 {
            let cob = match read(comm + k, 1).await {
                Ok(c) => c,
                Err(SdoError::Abort(_)) => continue,
                Err(e) => return Err(sdo_action_error(e)),
            };
            if cob & super::COB_INVALID != 0 {
                continue;
            }
            let count = read(map + k, 0).await.map_err(sdo_action_error)?.min(64);
            let mut line = format!("{dir} {} 0x{cob:X}", k + 1);
            for s in 1..=count {
                let sub = u8::try_from(s).unwrap_or(0);
                let e = read(map + k, sub).await.map_err(sdo_action_error)?;
                line.push_str(&format!(" {e:08X}"));
            }
            lines.push(line);
        }
    }
    Ok(row([
        ("folder", Value::Str(a.folder)),
        ("mapping", Value::Str(lines.join("\n"))),
    ]))
}

fn point_node(name: String, p: &PointParams) -> branch::Node {
    branch::Node {
        level: branch::Level::Point,
        name,
        params: p.to_map(),
        enabled: true,
        children: Vec::new(),
    }
}

fn folder_node(name: String, children: Vec<branch::Node>) -> branch::Node {
    branch::Node {
        level: branch::Level::Folder,
        name,
        params: BTreeMap::new(),
        enabled: true,
        children,
    }
}

/// The params of a CANopen point of `view` (everything else at its
/// default).
fn co_params(view: View, ty: CoType) -> PointParams {
    PointParams {
        view,
        start_bit: 0,
        length: ty.bits().unwrap_or(8),
        byte_order: ByteOrder::Little,
        value_type: ty.value_type(),
        factor: 1.0,
        offset: 0.0,
        min: 0.0,
        max: 0.0,
        unit: String::new(),
        mux_value: -1,
        values: String::new(),
        writable: false,
        j1939_na: false,
        spn: 0,
        lamp: "mil".into(),
        index: String::new(),
        subindex: 0,
        data_type: ty,
        pdo: 1,
        cob_id: String::new(),
        poll_s: 1.0,
    }
}

fn unique(base: String, taken: &mut BTreeSet<String>) -> String {
    let base = if base.len() > 48 {
        base.chars()
            .take(48)
            .collect::<String>()
            .trim_end_matches('_')
            .to_owned()
    } else {
        base
    };
    let mut name = base.clone();
    let mut k = 2;
    while taken.contains(&name) {
        name = format!("{base}_{k}");
        k += 1;
    }
    taken.insert(name.clone());
    name
}

/// The points of one PDO: an entry per mapped object (dummies take room
/// only).
fn pdo_points(
    rpdo: bool,
    number: u16,
    cob: CobId,
    entries: &[MapEntry],
    name_of: impl Fn(&MapEntry) -> (String, CoType),
    taken: &mut BTreeSet<String>,
) -> Vec<branch::Node> {
    let mut out = Vec::new();
    let mut bit: u16 = 0;
    for e in entries {
        let start = bit;
        bit = bit.saturating_add(e.bits.into());
        if e.is_dummy() || bit > 64 * 8 {
            continue;
        }
        let (name, ty) = name_of(e);
        let ty = if ty.bits().is_some() {
            ty
        } else {
            CoType::unsigned_of(e.bits.into())
        };
        let mut p = co_params(if rpdo { View::Rpdo } else { View::Tpdo }, ty);
        p.start_bit = start;
        p.length = e.bits.into();
        p.pdo = number;
        p.cob_id = cob.to_string();
        p.index = format!("0x{:04X}", e.index);
        p.subindex = e.sub;
        p.writable = rpdo;
        if ty == CoType::Bool && e.bits > 1 {
            // a bool of 8 bits is read as one
            p.data_type = CoType::unsigned_of(e.bits.into());
        }
        if ty.bits().is_some_and(|b| b != u16::from(e.bits)) && ty != CoType::Bool {
            p.data_type = if ty.value_type() == ValueType::Signed {
                match e.bits {
                    0..=8 => CoType::I8,
                    9..=16 => CoType::I16,
                    17..=32 => CoType::I32,
                    _ => CoType::I64,
                }
            } else {
                CoType::unsigned_of(e.bits.into())
            };
        }
        out.push(point_node(unique(name, taken), &p));
    }
    out
}

/// A point name of an object name: `Input 1-8` → `input_1_8`.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    let out = out.trim_matches('_');
    match out.chars().next() {
        None => "obj".to_owned(),
        Some(c) if c.is_ascii_digit() => format!("o_{out}"),
        Some(_) => out.to_owned(),
    }
}

/// The folder `read_pdo_mapping` answered.
pub fn convert_mapping(a: MappingAnswer) -> Result<FolderImport, LinkError> {
    wyrm_core::keyspace::validate_segment(&a.folder)
        .map_err(|e| LinkError::invalid_parameter(format!("folder: {e}")))?;
    let mut taken = BTreeSet::new();
    let mut children = Vec::new();
    for line in a.mapping.lines() {
        let mut w = line.split_whitespace();
        let (Some(dir), Some(num), Some(cob)) = (w.next(), w.next(), w.next()) else {
            continue;
        };
        let rpdo = dir == "rpdo";
        let number: u16 = num
            .parse()
            .map_err(|e| LinkError::invalid_parameter(format!("mapping: {e}")))?;
        let Some(cob) = CobId::parse(cob) else {
            continue;
        };
        let entries: Vec<MapEntry> = w
            .filter_map(|h| u32::from_str_radix(h, 16).ok())
            .map(MapEntry::of)
            .filter(|e| e.bits > 0)
            .collect();
        let pts = pdo_points(
            rpdo,
            number,
            cob,
            &entries,
            |e| {
                (
                    format!(
                        "{dir}{number}_{:04x}_{}",
                        e.index,
                        wyrm_core::hex::encode([e.sub])
                    ),
                    CoType::unsigned_of(e.bits.into()),
                )
            },
            &mut taken,
        );
        if !pts.is_empty() {
            children.push(folder_node(format!("{dir}{number}"), pts));
        }
    }
    if children.is_empty() {
        return Err(LinkError::new(
            Status::NotFound,
            "the node maps no object into its PDOs 1-4",
        ));
    }
    Ok(FolderImport {
        folder: folder_node(a.folder, children),
        overwrite: false,
        merge: true,
        report: BTreeMap::new(),
    })
}

fn eds_text(a: &mut ImportEds) -> Result<String, LinkError> {
    match (a.eds.take(), a.file.take()) {
        (Some(t), None) => Ok(t),
        (None, Some(b)) => Ok(match String::from_utf8(b) {
            Ok(t) => t,
            // EDS editors write the system code page: read it as ISO 8859-1
            Err(e) => e.as_bytes().iter().map(|b| char::from(*b)).collect(),
        }),
        _ => Err(LinkError::invalid_parameter(
            "eds: give the EDS as text (eds) or as a file (file), one of them",
        )),
    }
}

fn selected(objects: &str, index: u16) -> bool {
    let hex = format!("0x{index:04x}");
    objects
        .split(',')
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .any(|s| match s.strip_suffix('*') {
            Some(prefix) => hex.starts_with(prefix),
            None => parse_index(&s) == Some(index),
        })
}

/// `import_eds`: points of the PDOs an EDS/DCF maps, and of the objects
/// picked, as one folder of the node.
pub fn import_eds(mut a: ImportEds) -> Result<FolderImport, LinkError> {
    wyrm_core::keyspace::validate_segment(&a.folder)
        .map_err(|e| LinkError::invalid_parameter(format!("folder: {e}")))?;
    let text = eds_text(&mut a)?;
    let eds: Eds =
        eds::parse(&text).map_err(|e| LinkError::invalid_parameter(format!("eds: {e}")))?;
    let mut taken = BTreeSet::new();
    let mut children = Vec::new();
    let mut report = BTreeMap::new();
    if a.pdos {
        let pdos = eds.pdos();
        for pdo in &pdos {
            let dir = if pdo.rpdo { "rpdo" } else { "tpdo" };
            let pts = pdo_points(
                pdo.rpdo,
                pdo.number,
                pdo.cob_id,
                &pdo.entries,
                |e| {
                    (
                        slug(&eds.name_of(e.index, e.sub)),
                        eds.co_type(e.index, e.sub)
                            .unwrap_or_else(|| CoType::unsigned_of(e.bits.into())),
                    )
                },
                &mut taken,
            );
            if !pts.is_empty() {
                children.push(folder_node(format!("{dir}{}", pdo.number), pts));
            }
        }
        report.insert(
            "pdos".to_owned(),
            Value::UInt(u64::try_from(pdos.len()).unwrap_or(0)),
        );
    }
    let mut objects = Vec::new();
    let mut unsupported = 0u64;
    if !a.objects.trim().is_empty() {
        for ((index, sub), e) in &eds.entries {
            if !selected(&a.objects, *index) || !e.access.readable() {
                continue;
            }
            let Some(ty) = CoType::of_eds(e.data_type) else {
                unsupported += 1;
                continue;
            };
            let mut p = co_params(View::Sdo, ty);
            p.index = format!("0x{index:04X}");
            p.subindex = *sub;
            p.writable = a.writable && e.access.writable();
            p.poll_s = a.poll_s;
            objects.push(point_node(
                unique(slug(&eds.name_of(*index, *sub)), &mut taken),
                &p,
            ));
            if objects.len() > branch::MAX_NODES {
                return Err(LinkError::invalid_parameter(format!(
                    "objects: more than {} objects picked",
                    branch::MAX_NODES
                )));
            }
        }
        report.insert(
            "objects".to_owned(),
            Value::UInt(u64::try_from(objects.len()).unwrap_or(0)),
        );
        report.insert("unsupported".to_owned(), Value::UInt(unsupported));
    }
    if !objects.is_empty() {
        children.push(folder_node("sdo".to_owned(), objects));
    }
    if children.is_empty() {
        return Err(LinkError::invalid_parameter(
            "eds: no PDO maps an object and no object was picked",
        ));
    }
    if let Some(id) = eds.node_id {
        report.insert("dcf_node_id".to_owned(), Value::UInt(id.into()));
    }
    Ok(FolderImport {
        folder: folder_node(a.folder, children),
        overwrite: false,
        merge: true,
        report,
    })
}

/// The next node heard on a connection that adds them.
pub fn arrival(n: u8) -> Result<Arrival<Dev>, DriverError> {
    let dev = CanopenDev::of(n).map_err(|e| DriverError::Device(e.to_string()))?;
    Ok(Arrival {
        name: format!("node_{n}"),
        dev: Dev::Canopen(dev),
        display: None,
    })
}
