//! `import_dsa` (root action, `config`): the Modbus tree of a
//! `dslink-java-modbus` `nodes.json` (commit `0745d7d`) as our connections,
//! devices, folders and points, with a report of what could not be mapped.
//! The framework imports the result like `import` (checked before anything
//! changes, every connection stopped, P18).
//!
//! The file is what the DSA Java SDK serializer writes: the link's children
//! by name (`%XX`-encoded), each an object with `$…` configs, `@…`
//! attributes and its children. Numbers are also read as strings, as
//! `Util.getIntValue` / `getDoubleValue` do. The input is the whole file
//! or one connection's DSA export (the node without its name: `name`
//! required). Sources of each attribute: `tests/fixtures/dsa-nodes.md`.
//!
//! * Scaling: DSA shows `raw / scaling + scaling offset` (`SlaveNode.java:326`),
//!   we `raw × scale + offset`, so `scale = 1 / scaling` and `offset =
//!   scaling offset`; `scaling = 0` refuses the point. A write takes the
//!   exact inverse `(value − offset) / scale` (DSA writes `value × scaling −
//!   scaling offset`, `SlaveFolder.java:640`). Booleans and text ignore
//!   scaling, as in DSA. `offset` (the DSA register address) is `addr`.
//! * Times: `polling interval` and `suppress non-cov update duration` are
//!   stored in ms. The interval (per device in DSA) becomes `poll_s` on each
//!   point; the suppress duration `republish_s` (DSA 0 = publish on every
//!   poll: half the interval here, so every poll republishes).
//! * Per connection in DSA, per device here: `max read register count` →
//!   `max_regs`, `max read bit count` → `max_bits`; `use batch polling`
//!   false → both 1 (each point read alone).
//! * Not imported (`dropped`, with its devices): a connection we cannot
//!   run as DSA did — UDP and ASCII transports and parity MARK/SPACE
//!   (ruling 14), 1.5 stop bits — so a `start` never runs it on another
//!   framing.
//! * Imported stopped (`disabled`, node enabled false): a serial connection
//!   whose port is not a serial device path on this host (`COM3` on Linux:
//!   it would only fail; set `serial_port` with `edit`), and a device with
//!   unit 0 on a serial connection (P3).
//! * Not carried (`dropped`): `zero on failed poll` set (ruling 14: quality
//!   says it), `discard data delay` above 0, `max write register count` (we
//!   write up to 123 registers in one request), values outside our bounds
//!   (clamped), attributes DSA needs to load a connection but the file
//!   lacks (our default set), connection attributes of a second two-tier
//!   device on the same host and port that differ from the first one's,
//!   nodes DSA itself does not load, local slaves.
//! * Ignored as runtime state or copies: `$is`, `$type`, `?value`,
//!   `$writable`, the `Connection Status` / `Device Status` leaves, and the
//!   connection's attributes that a serial device repeats.
//! * Names: decoded, characters outside `[A-Za-z0-9_.-]` become `_`; a name
//!   our tree reserves, or one taken (a point id is unique on its device,
//!   folders included), gets `_2`, `_3`…; `renamed` lists every change.
//!   Folders deeper than [`MAX_FOLDER_DEPTH`] go into the deepest one.

use crate::codec::DType;
use crate::{Conn, Device, Point, Table};
#[cfg(not(feature = "native"))]
use held::MAX_FOLDER_DEPTH;
use serde_json::{Map as JsonMap, Value as Json};
use std::collections::{BTreeMap, BTreeSet};
use wyrm_core::meta::ActionResult;
use wyrm_core::{ActionMeta, Perm, TypeCode, Value};
use wyrm_driver_api::branch::{self, Level, Node};
use wyrm_driver_api::{Args, Converted, LinkError, Params};
use wyrm_link_api::serial::serial_path_ok;
#[cfg(feature = "native")]
use wyrm_link_sdk::driver::framework::MAX_FOLDER_DEPTH;

/// The names that a node of this driver cannot have.
#[cfg(feature = "native")]
fn reserved_names() -> Vec<&'static str> {
    wyrm_link_sdk::driver::framework::reserved_names::<crate::ModbusDriver>()
}

#[cfg(not(feature = "native"))]
use held::reserved_names;

/// The root action.
pub const ACTION: &str = "import_dsa";

wyrm_core::name_enum! {
    /// The attributes of a DSA Modbus node (`ModbusConnection.java:38-65`,
    /// `IpConnection.java:25-27`, `SerialConn.java:29-32`,
    /// `SlaveFolder.java:52-66`).
    enum Attr as "DSA attribute" without codec {
        RestoreType => "restoreType",
        Transport => "transport type",
        Host => "host",
        Port => "port",
        CommPort => "comm port id",
        CommPortManual => "comm port id (manual entry)",
        Baud => "baud rate",
        DataBits => "data bits",
        StopBits => "stop bits",
        Parity => "parity",
        Timeout => "Timeout",
        Retries => "retries",
        MaxBits => "max read bit count",
        MaxRegs => "max read register count",
        MaxWrite => "max write register count",
        Discard => "discard data delay",
        MultiWrite => "use multiple write commands",
        MultiWriteOnly => "use multiple write commands only",
        SlaveId => "slave id",
        Interval => "polling interval",
        ZeroFail => "zero on failed poll",
        Batch => "use batch polling",
        Contiguous => "contiguous batch requests only",
        Suppress => "suppress non-cov update duration",
        Type => "type",
        Offset => "offset",
        Regs => "number of registers",
        DataType => "data type",
        Bit => "bit",
        Scaling => "scaling",
        ScalingOffset => "scaling offset",
        Writable => "writable",
    }
}

wyrm_core::name_enum! {
    /// Status leaves (`ModbusConnection.java:67`, `SlaveFolder.java:68`).
    enum StatusLeaf as "DSA status leaf" without codec {
        Connection => "Connection Status",
        Device => "Device Status",
    }
}

/// What a serial connection needs to load in DSA (`ModbusLink.java:391-393`)
/// besides transport and port, with what we set instead. The write mode is
/// always set by the restore (`ModbusLink.java:364-372`).
const SERIAL_NEEDS: &[(Attr, &str)] = &[
    (Attr::Baud, "9600 set"),
    (Attr::DataBits, "8 set"),
    (Attr::StopBits, "1 set"),
    (Attr::Parity, "none set"),
    (Attr::Timeout, "500 ms set"),
    (Attr::Retries, "2 set"),
    (Attr::MaxBits, "2000 set"),
    (Attr::MaxRegs, "125 set"),
    (Attr::MaxWrite, "no equivalent"),
    (Attr::Discard, "0 set"),
];

/// What a two-tier IP device needs to load in DSA (`ModbusLink.java:421-423`)
/// besides host, port, slave id and polling interval.
const LEGACY_NEEDS: &[(Attr, &str)] = &[
    (Attr::Transport, "TCP set"),
    (Attr::Timeout, "500 ms set"),
    (Attr::Retries, "2 set"),
    (Attr::MaxBits, "2000 set"),
    (Attr::MaxRegs, "125 set"),
    (Attr::MaxWrite, "no equivalent"),
    (Attr::Discard, "0 set"),
];

/// The connection attributes a two-tier IP device carries
/// (`ModbusLink.java:582-599`).
const CONN_ATTRS: [Attr; 8] = [
    Attr::Transport,
    Attr::Timeout,
    Attr::Retries,
    Attr::MaxBits,
    Attr::MaxRegs,
    Attr::MaxWrite,
    Attr::Discard,
    Attr::MultiWrite,
];

/// Our param → the DSA attribute, to name the field of a refused node.
const DSA_FIELD: &[(&str, Attr)] = &[
    ("host", Attr::Host),
    ("port", Attr::Port),
    ("serial_port", Attr::CommPort),
    ("baud_rate", Attr::Baud),
    ("data_bits", Attr::DataBits),
    ("stop_bits", Attr::StopBits),
    ("parity", Attr::Parity),
    ("timeout_ms", Attr::Timeout),
    ("retries", Attr::Retries),
    ("unit", Attr::SlaveId),
    ("max_regs", Attr::MaxRegs),
    ("max_bits", Attr::MaxBits),
    ("republish_s", Attr::Suppress),
    ("contiguous_only", Attr::Contiguous),
    ("table", Attr::Type),
    ("addr", Attr::Offset),
    ("dtype", Attr::DataType),
    ("bit", Attr::Bit),
    ("regs", Attr::Regs),
    ("poll_s", Attr::Interval),
    ("scale", Attr::Scaling),
    ("offset", Attr::ScalingOffset),
    ("writable", Attr::Writable),
];

/// A node's params.
type ParamMap = BTreeMap<String, Value>;

/// `import_dsa {json, name?}`: the arguments.
#[derive(Args)]
struct ImportDsa {
    #[param(
        display = "JSON",
        editor = "textarea",
        desc = "nodes.json of dslink-java-modbus, or the export of one connection"
    )]
    json: String,
    #[param(
        display = "Name",
        desc = "Name of the connection (required for the export of one)"
    )]
    name: Option<String>,
}

/// `import_dsa {json, name?}` → `{created, dropped, disabled, renamed,
/// reenter}`.
pub fn form() -> ActionMeta {
    ImportDsa::action()
        .level(Perm::Config)
        .display("Import from DSA")
        .timeout_ms(branch::ACTION_MS)
        .result(ActionResult::Type(TypeCode::Map))
}

/// The action's args (`json`, `name?`; an empty name is none) through [`convert`].
pub fn convert_args(args: &Value) -> Result<Converted, LinkError> {
    let a = ImportDsa::decode(args.clone())?;
    convert(&a.json, a.name.as_deref().filter(|n| !n.is_empty()))
}

/// Convert DSA `text`; `name` names the connection (the export of one
/// connection needs it; a whole file must then hold exactly one).
pub fn convert(text: &str, name: Option<&str>) -> Result<Converted, LinkError> {
    if text.len() > branch::MAX_BYTES {
        return Err(LinkError::invalid_parameter(format!(
            "json: more than {} bytes",
            branch::MAX_BYTES
        )));
    }
    let j: Json = serde_json::from_str(text)
        .map_err(|e| LinkError::invalid_parameter(format!("json: {e}")))?;
    let Json::Object(root) = j else {
        return Err(LinkError::invalid_parameter(
            "json: expected a DSA nodes.json object",
        ));
    };
    let root = Dsa(&root);
    let mut cv = Conv::default();
    let tops = if root.restore_type().is_some() || root.has(Attr::Host) || root.has(Attr::CommPort)
    {
        let Some(n) = name else {
            return Err(LinkError::invalid_parameter(
                "name: required for the export of one connection",
            ));
        };
        cv.classify(vec![(n.to_owned(), root)])
    } else {
        cv.classify(root.children())
    };
    if tops.is_empty() && cv.dropped.is_empty() {
        return Err(LinkError::invalid_parameter(
            "json: no DSA Modbus connection found",
        ));
    }
    if name.is_some() && tops.len() != 1 {
        return Err(LinkError::invalid_parameter(format!(
            "name: the file holds {} connections; name gives one a name",
            tops.len()
        )));
    }
    let mut conns = Vec::new();
    let mut taken = BTreeSet::new();
    for (dsa_name, top) in tops {
        let id = match name {
            Some(n) => n.to_owned(),
            None => cv.name(&dsa_name, &dsa_name, "", |n| taken.contains(n)),
        };
        taken.insert(id.clone());
        if let Some(n) = cv.connection(&dsa_name, &id, top) {
            conns.push(n);
        }
    }
    // The framework bounds the nodes of all connections (`MAX_NODES`).
    Ok(Converted {
        connections: conns,
        report: cv.report(),
    })
}

/// One DSA node object.
#[derive(Clone, Copy)]
struct Dsa<'a>(&'a JsonMap<String, Json>);

impl<'a> Dsa<'a> {
    /// Attribute `name` (`@name`).
    fn get(self, name: Attr) -> Option<&'a Json> {
        self.0.get(&format!("@{name}")).filter(|v| !v.is_null())
    }

    fn has(self, name: Attr) -> bool {
        self.get(name).is_some()
    }

    /// An integer attribute (also as text, `Util.getIntValue`); `None` when absent or no
    /// integer.
    fn int(self, name: Attr) -> Option<i64> {
        self.get(name).and_then(integer)
    }

    /// A finite number attribute (also as text, `Util.getDoubleValue`); `None` when absent or
    /// no number.
    fn num(self, name: Attr) -> Option<f64> {
        self.get(name).and_then(number)
    }

    /// A boolean attribute (also `"true"`/`"false"` in any case); `None` when absent or no
    /// boolean.
    fn flag(self, name: Attr) -> Option<bool> {
        self.get(name).and_then(boolean)
    }

    /// An attribute as the file has it, for a report; `None` when absent.
    fn shown(self, name: Attr) -> Option<String> {
        self.get(name).map(Json::to_string)
    }

    /// A string attribute (a number or boolean as its text).
    fn text(self, name: Attr) -> Option<String> {
        match self.get(name)? {
            Json::String(s) => Some(s.clone()),
            Json::Number(n) => Some(n.to_string()),
            Json::Bool(b) => Some(b.to_string()),
            _ => None,
        }
    }

    fn restore_type(self) -> Option<String> {
        self.text(Attr::RestoreType)
    }

    /// Children by decoded name: object values under keys without `$`,
    /// `@` or `?`.
    fn children(self) -> Vec<(String, Dsa<'a>)> {
        self.0
            .iter()
            .filter(|(k, _)| !k.starts_with(['$', '@', '?']))
            .filter_map(|(k, v)| match v {
                Json::Object(m) => Some((decode_name(k), Dsa(m))),
                _ => None,
            })
            .collect()
    }
}

/// A number: JSON number or numeric text, finite.
fn number(j: &Json) -> Option<f64> {
    let f = match j {
        Json::Number(n) => n.as_f64()?,
        Json::String(s) => s.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    f.is_finite().then_some(f)
}

/// An integer (a number without a fraction).
fn integer(j: &Json) -> Option<i64> {
    let f = number(j)?;
    (f.fract() == 0.0 && f.abs() < 9e15).then_some(f as i64)
}

fn boolean(j: &Json) -> Option<bool> {
    match j {
        Json::Bool(b) => Some(*b),
        Json::String(s) if s.eq_ignore_ascii_case("true") => Some(true),
        Json::String(s) if s.eq_ignore_ascii_case("false") => Some(false),
        _ => None,
    }
}

/// `StringUtils.decodeName`: `%XX` → the byte.
fn decode_name(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(byte) = wyrm_core::hex::decode_byte(b[i + 1], b[i + 2]) {
                out.push(byte);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A valid node id from a DSA name (before reserved names and duplicates).
fn sanitize(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() {
        s.push_str("node");
    }
    if let Some(rest) = s.strip_prefix("add_") {
        // `add_*` is the framework's (a folder may not take it).
        s = format!("add-{rest}");
    }
    s
}

fn join(at: &str, name: &str) -> String {
    if at.is_empty() {
        name.to_owned()
    } else {
        format!("{at}/{name}")
    }
}

/// A top node of the file to import as one connection.
enum Top<'a> {
    Ip(Dsa<'a>),
    Serial(Dsa<'a>),
    /// Two-tier IP devices on one host and port (`ModbusLink.java:399-436`):
    /// the first one's attributes make the connection.
    Legacy(Vec<(String, Dsa<'a>)>),
}

/// What a connection gives its devices.
struct ConnCtx {
    max_regs: u64,
    max_bits: u64,
    /// Serial: unit 0 is broadcast (P3).
    rtu: bool,
}

#[derive(Default)]
struct Conv {
    dropped: Vec<Value>,
    disabled: Vec<Value>,
    renamed: Vec<Value>,
}

fn entry(kv: &[(&str, &str)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), Value::from(*v)))
            .collect(),
    )
}

impl Conv {
    fn report(self) -> BTreeMap<String, Value> {
        BTreeMap::from([
            ("dropped".into(), Value::Array(self.dropped)),
            ("disabled".into(), Value::Array(self.disabled)),
            ("renamed".into(), Value::Array(self.renamed)),
        ])
    }

    /// `field` of the DSA node at `path` is not carried (or not as it was).
    fn drop(&mut self, path: &str, field: Attr, reason: impl Into<String>) {
        self.drop_part(path, field.name(), reason);
    }

    /// [`Conv::drop`] of a part of the node that is no attribute.
    fn drop_part(&mut self, path: &str, field: &str, reason: impl Into<String>) {
        self.dropped.push(entry(&[
            ("path", path),
            ("field", field),
            ("reason", &reason.into()),
        ]));
    }

    /// Our node at `key` will not work as imported: enabled false.
    fn disable(&mut self, key: &str, reason: impl Into<String>) {
        self.disabled
            .push(entry(&[("path", key), ("reason", &reason.into())]));
    }

    /// The id of the DSA node `name` at `path`, below our `at`, avoiding
    /// reserved names and those `taken` says are; a change goes in `renamed`.
    fn name(&mut self, name: &str, path: &str, at: &str, taken: impl Fn(&str) -> bool) -> String {
        let base = sanitize(name);
        let reserved = reserved_names();
        let free = |n: &str| !reserved.contains(&n) && !taken(n);
        let id = if free(&base) {
            base
        } else {
            let mut i = 2u64;
            loop {
                let n = format!("{base}_{i}");
                if free(&n) {
                    break n;
                }
                i += 1;
            }
        };
        if id != name {
            self.renamed
                .push(entry(&[("from", path), ("to", &join(at, &id))]));
        }
        id
    }

    /// The top nodes that are connections; the others are reported.
    fn classify<'a>(&mut self, nodes: Vec<(String, Dsa<'a>)>) -> Vec<(String, Top<'a>)> {
        let mut tops: Vec<(String, Top<'a>)> = Vec::new();
        let mut legacy: BTreeMap<(String, String), usize> = BTreeMap::new();
        for (name, n) in nodes {
            match n.restore_type().as_deref() {
                // `ModbusLink.java:376-398`
                Some("conn") if n.has(Attr::Host) && n.has(Attr::Port) => {
                    tops.push((name, Top::Ip(n)))
                }
                Some("conn") if n.has(Attr::CommPort) || n.has(Attr::CommPortManual) => {
                    tops.push((name, Top::Serial(n)))
                }
                Some("conn") => self.drop(
                    &name,
                    Attr::Host,
                    "a connection without host and port or comm port id: DSA does not load it",
                ),
                Some("folder") if n.has(Attr::Host) && n.has(Attr::Port) => {
                    if !(n.has(Attr::SlaveId) && n.has(Attr::Interval)) {
                        self.drop(
                            &name,
                            Attr::SlaveId,
                            "a two-tier device without slave id or polling interval: DSA does not load it",
                        );
                        continue;
                    }
                    let key = (
                        n.text(Attr::Host).unwrap_or_default(),
                        n.text(Attr::Port).unwrap_or_default(),
                    );
                    match legacy.get(&key) {
                        Some(&i) => {
                            if let Top::Legacy(devs) = &mut tops[i].1 {
                                devs.push((name, n));
                            }
                        }
                        None => {
                            legacy.insert(key, tops.len());
                            tops.push((name.clone(), Top::Legacy(vec![(name, n)])));
                        }
                    }
                }
                Some("folder") => self.drop(
                    &name,
                    Attr::RestoreType,
                    "a device or folder without a connection: import its connection",
                ),
                Some("editable folder") => self.drop(
                    &name,
                    Attr::RestoreType,
                    "a local slave (setup local slave): slave mode is not imported",
                ),
                Some(other) => self.drop(
                    &name,
                    Attr::RestoreType,
                    format!("{other:?} is not a DSA Modbus connection"),
                ),
                None => self.drop(
                    &name,
                    Attr::RestoreType,
                    "not a DSA Modbus node (no restoreType): DSA removes it at start",
                ),
            }
        }
        tops
    }

    /// An integer attribute in `lo..=hi`: `default` when missing, reported
    /// and clamped (or the default) when outside or not a number.
    fn int_in(&mut self, n: Dsa, path: &str, attr: Attr, lo: i64, hi: i64, default: i64) -> u64 {
        let v = match n.get(attr) {
            None => default,
            Some(j) => match integer(j) {
                Some(x) if x < lo || x > hi => {
                    let c = x.clamp(lo, hi);
                    self.drop(path, attr, format!("{x} is outside {lo}…{hi}: {c} set"));
                    c
                }
                Some(x) => x,
                None => {
                    self.drop(path, attr, format!("not an integer: {j}; {default} set"));
                    default
                }
            },
        };
        u64::try_from(v).unwrap_or(0)
    }

    fn bool_of(&mut self, n: Dsa, path: &str, attr: Attr, default: bool) -> bool {
        match n.get(attr) {
            None => default,
            Some(j) => boolean(j).unwrap_or_else(|| {
                self.drop(path, attr, format!("not true or false: {j}; {default} set"));
                default
            }),
        }
    }

    /// The connection `top` (DSA `dsa_name`) as our `id`, or `None` when it
    /// cannot be imported (reported).
    fn connection(&mut self, dsa_name: &str, id: &str, top: Top) -> Option<Node> {
        let (node, devices): (Dsa, Vec<(String, Dsa)>) = match &top {
            Top::Ip(n) | Top::Serial(n) => (*n, n.children()),
            Top::Legacy(devs) => (devs[0].1, devs.clone()),
        };
        let serial = matches!(top, Top::Serial(_));
        let (kind, mut params, enabled) = if serial {
            // `ModbusLink.java:391-393`
            self.missing(node, dsa_name, SERIAL_NEEDS);
            self.serial_params(node, dsa_name, id)?
        } else {
            if let Top::Legacy(devs) = &top {
                // `ModbusLink.java:421-423`
                self.missing(node, dsa_name, LEGACY_NEEDS);
                self.legacy_conflicts(devs);
            }
            self.ip_params(node, dsa_name)?
        };
        let (max_regs, max_bits) = self.common_params(node, dsa_name, &mut params);
        if let Err(e) = Conn::from_kind_value(kind, &Value::Map(params.clone())) {
            self.invalid(dsa_name, &e);
            return None;
        }
        params.insert("kind".into(), Value::from(kind));
        let cctx = ConnCtx {
            max_regs,
            max_bits,
            rtu: serial,
        };
        let mut children = Vec::new();
        let mut taken = BTreeSet::new();
        for (dn, d) in devices {
            if StatusLeaf::from_name(&dn).is_some() {
                continue;
            }
            let path = match &top {
                Top::Legacy(_) => dn.clone(),
                _ => format!("{dsa_name}/{dn}"),
            };
            // `ModbusConnection.java:190-195`
            if !(d.has(Attr::SlaveId) && d.has(Attr::Interval)) {
                self.drop(
                    &path,
                    Attr::RestoreType,
                    "not a device (no slave id or polling interval): DSA removes it at start",
                );
                continue;
            }
            let did = self.name(&dn, &path, id, |n| taken.contains(n));
            if let Some(n) = self.device(d, &path, &join(id, &did), &did, &cctx) {
                taken.insert(did);
                children.push(n);
            }
        }
        Some(Node {
            level: Level::Connection,
            name: id.to_owned(),
            params,
            enabled,
            children,
        })
    }

    /// Each of `needs` that `n` lacks: DSA does not load such a
    /// connection; ours takes the default named beside it.
    fn missing(&mut self, n: Dsa, path: &str, needs: &[(Attr, &str)]) {
        for (attr, default) in needs {
            if !n.has(*attr) {
                self.drop(
                    path,
                    *attr,
                    format!("missing (DSA does not load the connection): {default}"),
                );
            }
        }
    }

    /// Two-tier devices after the first on one host and port share its
    /// connection: their own connection attributes are not used.
    fn legacy_conflicts(&mut self, devs: &[(String, Dsa)]) {
        let Some(((first, f), rest)) = devs.split_first() else {
            return;
        };
        for (name, d) in rest {
            for attr in CONN_ATTRS {
                if d.get(attr) != f.get(attr) {
                    self.drop(
                        name,
                        attr,
                        format!("differs from {first:?}, whose connection it shares: not used"),
                    );
                }
            }
        }
    }

    /// The transport of `n`, upper case (reported when missing).
    fn transport(&mut self, n: Dsa, path: &str, default: &str) -> String {
        n.text(Attr::Transport)
            .map(|t| t.to_ascii_uppercase())
            .unwrap_or_else(|| {
                self.drop(path, Attr::Transport, format!("missing: {default} set"));
                default.to_owned()
            })
    }

    /// An IP connection's own params (`IpConnection.java:191-195`).
    fn ip_params(&mut self, n: Dsa, path: &str) -> Option<(&'static str, ParamMap, bool)> {
        match self.transport(n, path, "TCP").as_str() {
            "TCP" => {}
            "UDP" => {
                self.drop(
                    path,
                    Attr::Transport,
                    "UDP: Modbus UDP is not supported (ruling 14); connection not imported",
                );
                return None;
            }
            other => {
                self.drop(
                    path,
                    Attr::Transport,
                    format!("unknown transport {other:?}"),
                );
                return None;
            }
        }
        let Some(port) = n.int(Attr::Port).and_then(|p| u64::try_from(p).ok()) else {
            self.drop(path, Attr::Port, "not a port number");
            return None;
        };
        let params = BTreeMap::from([
            ("transport".into(), Value::from("tcp")),
            (
                "host".into(),
                Value::Str(n.text(Attr::Host).unwrap_or_default()),
            ),
            ("port".into(), Value::UInt(port)),
        ]);
        Some(("ip_connection", params, true))
    }

    /// A serial connection's own params (`SerialConn.java:267-273`); the
    /// connection at `key` is imported stopped when its port is not a
    /// serial device path here.
    fn serial_params(
        &mut self,
        n: Dsa,
        path: &str,
        key: &str,
    ) -> Option<(&'static str, ParamMap, bool)> {
        match self.transport(n, path, "RTU").as_str() {
            "RTU" => {}
            "ASCII" => {
                self.drop(
                    path,
                    Attr::Transport,
                    "ASCII: Modbus ASCII is not supported (ruling 14); connection not imported",
                );
                return None;
            }
            other => {
                self.drop(
                    path,
                    Attr::Transport,
                    format!("unknown transport {other:?}"),
                );
                return None;
            }
        }
        let mut params = ParamMap::new();
        let port = n
            .text(Attr::CommPort)
            .filter(|p| !p.trim().is_empty())
            .or_else(|| n.text(Attr::CommPortManual))
            .unwrap_or_default();
        let mut enabled = true;
        if !serial_path_ok(&port) {
            enabled = false;
            self.disable(
                key,
                format!(
                    "serial port {port:?} is not a serial device path on this host: \
                     set serial_port with edit"
                ),
            );
        }
        params.insert("serial_port".into(), Value::Str(port));
        for (attr, ours) in [(Attr::Baud, "baud_rate"), (Attr::DataBits, "data_bits")] {
            if let Some(j) = n.get(attr) {
                let Some(x) = integer(j).and_then(|x| u64::try_from(x).ok()) else {
                    self.drop(path, attr, format!("not an integer: {j}"));
                    return None;
                };
                params.insert(ours.into(), Value::UInt(x));
            }
        }
        // jssc: 1, 2, or 3 for 1.5 stop bits.
        let stop = match (n.has(Attr::StopBits), n.int(Attr::StopBits)) {
            (false, _) | (true, Some(1)) => 1,
            (true, Some(2)) => 2,
            (true, _) => {
                self.drop(
                    path,
                    Attr::StopBits,
                    "only 1 and 2 are supported (DSA 3 = 1.5); connection not imported",
                );
                return None;
            }
        };
        params.insert("stop_bits".into(), Value::UInt(stop));
        // `ParityType.parseParity`: anything else is NONE.
        let parity = n
            .text(Attr::Parity)
            .unwrap_or_default()
            .to_ascii_uppercase();
        let ours = match parity.as_str() {
            "ODD" => "odd",
            "EVEN" => "even",
            "MARK" | "SPACE" => {
                self.drop(
                    path,
                    Attr::Parity,
                    format!("{parity}: not supported (ruling 14); connection not imported"),
                );
                return None;
            }
            _ => "none",
        };
        params.insert("parity".into(), Value::from(ours));
        Some(("serial_connection", params, enabled))
    }

    /// The params both connection kinds have, into `params`; returns the
    /// devices' `(max_regs, max_bits)`. Defaults as DSA restores them
    /// (`ModbusLink.java:353-358`, `:200-207`).
    fn common_params(&mut self, n: Dsa, path: &str, params: &mut ParamMap) -> (u64, u64) {
        let timeout = self.int_in(n, path, Attr::Timeout, 100, 10_000, 500);
        params.insert("timeout_ms".into(), Value::UInt(timeout));
        let retries = self.int_in(n, path, Attr::Retries, 0, 5, 2);
        params.insert("retries".into(), Value::UInt(retries));
        let mode = match n.text(Attr::MultiWrite) {
            Some(m) if m.eq_ignore_ascii_case("Always") => "multiple",
            Some(m) if m.eq_ignore_ascii_case("Never") => "single",
            Some(m) if m.eq_ignore_ascii_case("As Appropriate") => "auto",
            Some(m) => {
                self.drop(
                    path,
                    Attr::MultiWrite,
                    format!("unknown {m:?}: auto set (As Appropriate)"),
                );
                "auto"
            }
            // `ModbusLink.java:364-372`
            None if n.flag(Attr::MultiWriteOnly) == Some(true) => "multiple",
            None => "auto",
        };
        params.insert("write_mode".into(), Value::from(mode));
        let max_bits = self.int_in(n, path, Attr::MaxBits, 1, 2000, 2000);
        let max_regs = self.int_in(n, path, Attr::MaxRegs, 1, 125, 125);
        if let Some(j) = n.shown(Attr::MaxWrite) {
            self.drop(
                path,
                Attr::MaxWrite,
                format!("{j}: no equivalent; a write carries up to 123 registers in one request"),
            );
        }
        match (n.shown(Attr::Discard), n.int(Attr::Discard)) {
            (Some(_), Some(0)) | (None, _) => {}
            (Some(j), _) => self.drop(path, Attr::Discard, format!("{j}: no equivalent")),
        }
        (max_regs, max_bits)
    }

    /// A node our params refuse: dropped, the field named as in DSA.
    fn invalid(&mut self, path: &str, e: &LinkError) {
        let ours = e.message.split_once(':').map_or("", |(f, _)| f.trim());
        let field = DSA_FIELD
            .iter()
            .find(|(o, _)| *o == ours)
            .map_or(Attr::RestoreType, |(_, d)| *d);
        self.drop(path, field, format!("not imported: {}", e.message));
    }

    /// A device at DSA `path`, our `key` (`conn/id`).
    fn device(&mut self, d: Dsa, path: &str, key: &str, id: &str, c: &ConnCtx) -> Option<Node> {
        let Some(unit) = d.int(Attr::SlaveId).filter(|u| (0..=255).contains(u)) else {
            let j = d.shown(Attr::SlaveId).unwrap_or_default();
            self.drop(
                path,
                Attr::SlaveId,
                format!("{j}: units are 0…255; device not imported"),
            );
            return None;
        };
        let Some(ms) = d.num(Attr::Interval).filter(|ms| *ms > 0.0) else {
            self.drop(
                path,
                Attr::Interval,
                "not a positive number (ms); device not imported",
            );
            return None;
        };
        let poll_s = (ms / 1000.0).clamp(0.01, 86_400.0);
        if poll_s != ms / 1000.0 {
            self.drop(
                path,
                Attr::Interval,
                format!("{ms} ms is outside 10 ms…24 h: {poll_s} s set"),
            );
        }
        if self.bool_of(d, path, Attr::ZeroFail, false) {
            self.drop(
                path,
                Attr::ZeroFail,
                "not supported (ruling 14): a failed poll shows bad quality, the last value stays",
            );
        }
        // Defaults as DSA restores them (`ModbusConnection.java:174-189`).
        let batch = self.bool_of(d, path, Attr::Batch, true);
        let contiguous = self.bool_of(d, path, Attr::Contiguous, true);
        let suppress_ms = match d.shown(Attr::Suppress) {
            None => 60_000.0,
            Some(j) => d
                .num(Attr::Suppress)
                .filter(|x| *x >= 0.0)
                .unwrap_or_else(|| {
                    self.drop(
                        path,
                        Attr::Suppress,
                        format!("not a duration: {j}; 60 s set"),
                    );
                    60_000.0
                }),
        };
        let republish = if suppress_ms == 0.0 {
            // DSA 0: every poll publishes (`SlaveNode.java:377-378`).
            (poll_s / 2.0).min(3600.0)
        } else {
            let s = suppress_ms / 1000.0;
            if s > 3600.0 {
                self.drop(
                    path,
                    Attr::Suppress,
                    format!("{s} s is above 3600 s: 3600 s set"),
                );
            }
            s.min(3600.0)
        };
        let (max_regs, max_bits) = if batch {
            (c.max_regs, c.max_bits)
        } else {
            (1, 1)
        };
        let params = BTreeMap::from([
            ("unit".into(), Value::UInt(u64::try_from(unit).unwrap_or(0))),
            ("contiguous_only".into(), Value::Bool(contiguous)),
            ("max_regs".into(), Value::UInt(max_regs)),
            ("max_bits".into(), Value::UInt(max_bits)),
            ("republish_s".into(), Value::Float(republish)),
        ]);
        if let Err(e) = Device::from_value(&Value::Map(params.clone())) {
            self.invalid(path, &e);
            return None;
        }
        let mut enabled = true;
        if c.rtu && unit == 0 {
            enabled = false;
            self.disable(
                key,
                "unit 0 is the RTU broadcast address, which is not supported (P3)",
            );
        }
        let mut ids = BTreeSet::new();
        let mut children = Vec::new();
        let mut local = BTreeSet::new();
        let mut parent = Parent {
            key,
            depth: 0,
            out: &mut children,
            local: &mut local,
        };
        self.contents(d, path, &mut parent, &mut ids, poll_s);
        Some(Node {
            level: Level::Device,
            name: id.to_owned(),
            params,
            enabled,
            children,
        })
    }

    /// The folders and points of the DSA device or folder `n` at `path`
    /// into `p`; `ids` are the point ids of the device.
    fn contents(
        &mut self,
        n: Dsa,
        path: &str,
        p: &mut Parent<'_>,
        ids: &mut BTreeSet<String>,
        poll_s: f64,
    ) {
        for (cn, c) in n.children() {
            if StatusLeaf::from_name(&cn).is_some() {
                continue;
            }
            let cpath = format!("{path}/{cn}");
            match c.restore_type().as_deref() {
                Some("point") => {
                    let Some(params) = self.point(c, &cpath, poll_s) else {
                        continue;
                    };
                    let local = &*p.local;
                    let id =
                        self.name(&cn, &cpath, p.key, |x| ids.contains(x) || local.contains(x));
                    ids.insert(id.clone());
                    p.local.insert(id.clone());
                    p.out.push(Node {
                        level: Level::Point,
                        name: id,
                        params,
                        enabled: true,
                        children: Vec::new(),
                    });
                }
                Some("folder") if p.depth >= MAX_FOLDER_DEPTH => {
                    self.drop_part(
                        &cpath,
                        "folder",
                        format!(
                            "folders nest at most {MAX_FOLDER_DEPTH} deep: its contents are in {}",
                            p.key
                        ),
                    );
                    self.contents(c, &cpath, p, ids, poll_s);
                }
                Some("folder") => {
                    let local = &*p.local;
                    let fid = self.name(&cn, &cpath, p.key, |x| local.contains(x));
                    p.local.insert(fid.clone());
                    let key = join(p.key, &fid);
                    let (mut out, mut local) = (Vec::new(), BTreeSet::new());
                    let mut sub = Parent {
                        key: &key,
                        depth: p.depth + 1,
                        out: &mut out,
                        local: &mut local,
                    };
                    self.contents(c, &cpath, &mut sub, ids, poll_s);
                    p.out.push(Node {
                        level: Level::Folder,
                        name: fid,
                        params: BTreeMap::new(),
                        enabled: true,
                        children: out,
                    });
                }
                _ => self.drop(
                    &cpath,
                    Attr::RestoreType,
                    "not a DSA Modbus point or folder: DSA removes it at start",
                ),
            }
        }
    }

    /// A point's params, or `None` (reported).
    fn point(&mut self, n: Dsa, path: &str, poll_s: f64) -> Option<BTreeMap<String, Value>> {
        // `SlaveFolder.java:149-150`: DSA drops a point without one of these.
        for attr in [
            Attr::Type,
            Attr::Offset,
            Attr::Regs,
            Attr::DataType,
            Attr::Scaling,
            Attr::ScalingOffset,
            Attr::Writable,
        ] {
            if !n.has(attr) {
                self.drop(path, attr, "missing: DSA does not load the point either");
                return None;
            }
        }
        // DSA's point types are our tables' names in upper case
        let table = n.text(Attr::Type).unwrap_or_default().to_ascii_lowercase();
        let Some(table) = Table::from_name(&table) else {
            self.drop(path, Attr::Type, format!("unknown point type {table:?}"));
            return None;
        };
        let bits = table.is_bits();
        let Some(addr) = n.int(Attr::Offset).and_then(|a| u64::try_from(a).ok()) else {
            self.drop(path, Attr::Offset, "not an address 0…65535");
            return None;
        };
        let bit = if n.has(Attr::Bit) {
            n.int(Attr::Bit)
        } else {
            Some(-1)
        };
        let Some(bit) = bit else {
            self.drop(path, Attr::Bit, "not an integer");
            return None;
        };
        let dtype_name = n.text(Attr::DataType).unwrap_or_default();
        let (dtype, bit) = match dtype(&dtype_name, bits, bit) {
            Ok(d) => d,
            Err((field, why)) => {
                self.drop(path, field, why);
                return None;
            }
        };
        let numeric = !matches!(
            dtype,
            DType::Binary | DType::Bits16 | DType::Char | DType::VarChar
        );
        let (mut scale, mut offset) = (1.0, 0.0);
        if numeric {
            let scaling = n.num(Attr::Scaling);
            let add = n.num(Attr::ScalingOffset);
            let (Some(scaling), Some(add)) = (scaling, add) else {
                let attr = if scaling.is_none() {
                    Attr::Scaling
                } else {
                    Attr::ScalingOffset
                };
                self.drop(path, attr, "not a number");
                return None;
            };
            if scaling == 0.0 {
                self.drop(
                    path,
                    Attr::Scaling,
                    "0: DSA divides the raw value by it; point not imported",
                );
                return None;
            }
            scale = 1.0 / scaling;
            offset = add;
        }
        let mut writable = self.bool_of(n, path, Attr::Writable, false);
        if writable && !matches!(table, Table::Coil | Table::Holding) {
            self.drop(
                path,
                Attr::Writable,
                "only coil and holding points can be written: imported read-only",
            );
            writable = false;
        }
        let regs = if matches!(dtype, DType::Char | DType::VarChar) {
            match n.int(Attr::Regs).and_then(|r| u64::try_from(r).ok()) {
                Some(r) => r,
                None => {
                    self.drop(path, Attr::Regs, "not a register count");
                    return None;
                }
            }
        } else {
            1
        };
        let params = BTreeMap::from([
            ("table".into(), Value::Str(table.name().into())),
            ("addr".into(), Value::UInt(addr)),
            ("dtype".into(), Value::from(dtype.name())),
            ("bit".into(), Value::UInt(bit)),
            ("regs".into(), Value::UInt(regs)),
            ("poll_s".into(), Value::Float(poll_s)),
            ("scale".into(), Value::Float(scale)),
            ("offset".into(), Value::Float(offset)),
            ("writable".into(), Value::Bool(writable)),
        ]);
        if let Err(e) = Point::from_value(&Value::Map(params.clone())) {
            self.invalid(path, &e);
            return None;
        }
        Some(params)
    }
}

/// Where the contents of a device or folder go.
struct Parent<'a> {
    /// Our key of the device or folder.
    key: &'a str,
    /// Folders above the contents (0 = the device's own).
    depth: usize,
    out: &'a mut Vec<Node>,
    /// Names taken in it (folders and points).
    local: &'a mut BTreeSet<String>,
}

/// A DSA data type (`DataType.java:4-31`, case-insensitive) on a bit table
/// or a register as ours, with our `bit`; a refusal names the DSA attribute.
/// Byte orders from modbus4j 3.0.5 `NumericLocator.bytesToValueRealOffset`
/// (the codes: `DataType.java:60-112`): a 16-bit SWAP swaps the two bytes,
/// a 32-bit SWAP the two words, a 64-bit SWAP reverses the four words,
/// SWAPSWAP swaps words and bytes (DCBA); M10K has no modbus4j code and is
/// read as a 32-bit int of `hi, lo` (`SlaveNode.java:265-267,282-300`).
fn dtype(name: &str, bits: bool, bit: i64) -> Result<(DType, u64), (Attr, String)> {
    use DType::*;
    let upper = name.to_ascii_uppercase();
    let d = match upper.as_str() {
        "BOOLEAN" => Binary,
        "INT16" => I16,
        "UINT16" => U16,
        "INT16SWAP" => I16BSwap,
        "UINT16SWAP" => U16BSwap,
        "INT32" => I32,
        "UINT32" => U32,
        "INT32SWAP" => I32WSwap,
        "UINT32SWAP" => U32WSwap,
        "INT32SWAPSWAP" => I32WBSwap,
        "UINT32SWAPSWAP" => U32WBSwap,
        "FLOAT32" => F32,
        "FLOAT32SWAP" => F32WSwap,
        "INT64" => I64,
        "UINT64" => U64,
        "INT64SWAP" => I64WSwap,
        "UINT64SWAP" => U64WSwap,
        "FLOAT64" => F64,
        "FLOAT64SWAP" => F64WSwap,
        "BCD16" => Bcd16,
        "BCD32" => Bcd32,
        "BCD32SWAP" => Bcd32WSwap,
        "CHARSTRING" => Char,
        "VARCHARSTRING" => VarChar,
        "INT32M10K" => I32M10k,
        "UINT32M10K" => U32M10k,
        "INT32M10KSWAP" => I32M10kWSwap,
        "UINT32M10KSWAP" => U32M10kWSwap,
        _ => return Err((Attr::DataType, format!("unknown DSA data type {name:?}"))),
    };
    // Coil and discrete hold bits whatever the type (`SlaveFolder.java:317-319`).
    if bits {
        return Ok((Binary, 0));
    }
    if d != Binary {
        return Ok((d, 0));
    }
    // BOOLEAN on a register: bit -1 reads it as 16 bools
    // (`SlaveNode.java:270-271,313-319`), else that bit.
    match bit {
        -1 => Ok((Bits16, 0)),
        0..=15 => Ok((Binary, u64::try_from(bit).unwrap_or(0))),
        _ => Err((Attr::Bit, format!("{bit}: a register has bits 0…15"))),
    }
}

/// What the framework says natively, for a component, which has no framework: it is in the
/// broker. The test `the_component_knows_the_names_of_the_framework` holds the two together.
#[cfg(any(not(feature = "native"), test))]
mod held {
    /// `wyrm_link_sdk::driver::framework::MAX_FOLDER_DEPTH`.
    pub(super) const MAX_FOLDER_DEPTH: usize = 4;

    wyrm_core::name_enum! {
        /// `wyrm_link_sdk::driver::framework::reserved_names` of this driver, in its order.
        pub(super) enum Reserved as "reserved name" without codec {
            Status => "status",
            Error => "error",
            Requests => "requests",
            Errors => "errors",
            Timeouts => "timeouts",
            Exceptions => "exceptions",
            Reopens => "reopens",
            LastRttMs => "last_rtt_ms",
            AvgRttMs => "avg_rtt_ms",
            Edit => "edit",
            Remove => "remove",
            Restart => "restart",
            Start => "start",
            Stop => "stop",
            Export => "export",
            Rescan => "rescan",
            Copy => "copy",
            Import => "import",
        }
    }

    pub(super) fn reserved_names() -> Vec<&'static str> {
        Reserved::NAMES.to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wyrm_core::meta::{Editor, ParamMeta};

    /// A component cannot ask the framework, which is in the broker: its copy is the framework's.
    #[test]
    fn the_component_knows_the_names_of_the_framework() {
        use wyrm_link_sdk::driver::framework;
        assert_eq!(
            held::reserved_names(),
            framework::reserved_names::<crate::ModbusDriver>()
        );
        assert_eq!(held::MAX_FOLDER_DEPTH, framework::MAX_FOLDER_DEPTH);
    }

    /// The form as it was written out before the struct declared it.
    #[test]
    fn the_form_is_unchanged() {
        let old = ActionMeta::new()
            .level(Perm::Config)
            .display("Import from DSA")
            .param(
                "json",
                ParamMeta::of(TypeCode::String)
                    .required(true)
                    .display("JSON")
                    .editor(Editor::Textarea)
                    .description(
                        "nodes.json of dslink-java-modbus, or the export of one connection",
                    ),
            )
            .param(
                "name",
                // an optional parameter's `required: false` is no longer written out
                ParamMeta::of(TypeCode::String)
                    .display("Name")
                    .description("Name of the connection (required for the export of one)"),
            )
            .timeout_ms(branch::ACTION_MS)
            .result(ActionResult::Type(TypeCode::Map));
        assert_eq!(form(), old);
    }

    #[test]
    fn arguments_of_the_wrong_type_or_name_are_refused() {
        let args = |items: &[(&str, Value)]| {
            Value::Map(
                items
                    .iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let msg = |a: Value| {
            convert_args(&a)
                .err()
                .map(|e| e.message)
                .unwrap_or_default()
        };
        assert!(msg(args(&[])).contains("json"));
        assert!(msg(args(&[("json", Value::UInt(1))])).contains("json"));
        let name = msg(args(&[
            ("json", Value::from("{}")),
            ("name", Value::UInt(1)),
        ]));
        assert!(name.contains("name"), "{name}");
        let other = msg(args(&[
            ("json", Value::from("{}")),
            ("nmae", Value::from("x")),
        ]));
        assert!(other.contains("nmae"), "{other}");
        // an empty name is none
        let empty = args(&[("json", Value::from("{}")), ("name", Value::from(""))]);
        assert_eq!(
            convert_args(&empty).err().map(|e| e.message),
            convert("{}", None).err().map(|e| e.message)
        );
    }
}
