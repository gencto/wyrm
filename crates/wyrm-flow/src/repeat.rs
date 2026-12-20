//! The `repeat` block (ADR 0076 §1, spec 06 0.2.43): one copy of a custom block of the flow
//! per row of a table, keyed by a column. A new key starts an instance, a row of a key that
//! is there updates it (only the cells that changed go in: its inner state is kept), a key
//! that is gone stops it.
//!
//! - The compiler places the block once as a model under `<repeat>/` ([`crate::def`]): every
//!   check, the cycle check and the deploy proofs cover it, and it never runs. Command targets
//!   stay static (ADR 0008): every instance commands the keys of the block, with values from
//!   its row.
//! - An instance's nodes are `<repeat>/<segment>/<inner>`, its steps
//!   `<repeat>/<segment>/<id>` ([`segment`] of the row key). The steps are added to the
//!   progress before the nodes are built and leave it when the key goes.
//! - What instances take counts against the flow's bounds of nodes (spec 06 step 8: each node
//!   is a task and a queue), edges (routes) and window samples, less what the flow's other
//!   nodes take; a row
//!   past it is refused and counted in `~val.stats.rows_refused`, as is a row whose key is
//!   none, too long ([`MAX_KEY`]) or met twice in one table.
//! - With a large or fast-changing input this block makes a large pipeline that is hard to
//!   read (one step per instance): it is for following the main stages of a pipeline, not for
//!   endless columns of data. How many rows it gets is the flow author's choice.

pub(crate) mod decode;

use crate::blocks::table::Table;
use crate::def::Map;
use crate::nodes::{only, req_s, s, ConfigError, Io, Msg, Node, Out, PortType, Ports};
use crate::runtime::{Instance, Refused, RepeatHost};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use tracing::{debug, warn};
use wyrm_core::{Quality, Value};

/// The node type.
pub const TYPE: &str = "repeat";
/// The key column when `key` is left out.
pub const DEFAULT_KEY: &str = "id";
/// The longest row key, in bytes of its text: a longer key is refused (never cut: two cut keys
/// could be one).
pub const MAX_KEY: usize = 128;
/// The prefix of an input of the block that every instance shares (no column gives it).
pub const SHARED: &str = "shared.";
/// The prefix of the internal port on which an instance's output comes back (`__o<slot>.<name>`).
pub(crate) const OUT_PORT: &str = "__o";

wyrm_core::name_enum! {
    /// The parameters of `repeat`.
    pub enum RepeatParam as "repeat parameter" {
        /// The custom block (of the flow's `blocks`) each row runs.
        Block => "block",
        /// The column whose cell keys a row.
        Key => "key",
        /// `{<block input>: <column>}`: the inputs a cell of the row gives.
        Columns => "columns",
        /// `{<block input>: <constant>}`, as an instance of a custom block takes them.
        Values => "values",
    }
}

wyrm_core::name_enum! {
    /// The outputs of `repeat`.
    pub enum RepeatOutput as "repeat output" {
        /// A table: one row per instance (in the input's order), the key column and each
        /// output of the block (`null` until it sent one).
        Out => "out",
        /// How many instances run.
        Count => "count",
    }
}

wyrm_core::name_enum! {
    /// The node types that cannot run once per row inside a repeated block: one per flow
    /// (`run` per pipeline, `publish` per node name), an artifact store per flow (`wasm`), and
    /// a repeat in a repeat.
    pub enum NotRepeated as "type refused inside repeat" {
        Run => "run",
        Publish => "publish",
        Wasm => "wasm",
        Repeat => "repeat",
    }
}

/// The input of the repeat that shares the block's input `input` with every instance.
pub fn shared_port(input: &str) -> String {
    format!("{SHARED}{input}")
}

/// A row key as one segment of node ids and step names: ASCII letters, digits, `_`, `-` and
/// `.` stay, every other byte of its UTF-8 text is `%XX` (upper-case hex; `%` too, so two keys
/// never give one segment). `edge-01` stays `edge-01`, `a/b` is `a%2Fb`.
pub fn segment(key: &str) -> String {
    let mut out = String::with_capacity(key.len());
    for b in key.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.') {
            out.push(char::from(b));
        } else {
            out.push('%');
            out.push_str(&wyrm_core::hex::encode_upper([b]));
        }
    }
    out
}

/// The inputs of a repeat that share its block's inputs no column gives (compiler step 3).
pub(crate) fn shared_inputs(
    r: &crate::def::RepeatDef,
) -> impl Iterator<Item = (String, PortType)> + '_ {
    r.inputs
        .keys()
        .filter(|i| !r.columns.contains_key(*i))
        .map(|i| (shared_port(i), PortType::Any))
}

/// The ports of `ty` when it is `repeat`.
pub(crate) fn ports_of(ty: &str, cfg: &Map) -> Option<Result<Ports, ConfigError>> {
    (ty == TYPE).then(|| ports(cfg))
}

/// Ports and config check (compiler step 3). The shared inputs (`shared.<input>`) are added by
/// the compiler, which knows the block.
pub(crate) fn ports(cfg: &Map) -> Result<Ports, ConfigError> {
    only(cfg, RepeatParam::NAMES)?;
    req_s(cfg, RepeatParam::Block.name())?;
    s(cfg, RepeatParam::Key.name())?;
    decode::columns(cfg)?;
    decode::values(cfg)?;
    Ok(Ports {
        inputs: vec![("in".to_owned(), PortType::Any)],
        outputs: vec![
            (RepeatOutput::Out.name().to_owned(), PortType::Map),
            (RepeatOutput::Count.name().to_owned(), PortType::Number),
        ],
        echoes: Vec::new(),
    })
}

/// A node of `repeat` (config checked by [`ports`]).
pub(crate) fn build(id: &str, cfg: &Map) -> Result<Box<dyn Node>, ConfigError> {
    ports(cfg)?;
    Ok(Box::new(Repeat {
        node: id.to_owned(),
        key: decode::key_column(cfg).to_owned(),
        columns: decode::columns(cfg)?,
        host: None,
        shared: BTreeMap::new(),
        order: Vec::new(),
        live: BTreeMap::new(),
        slots: HashMap::new(),
        next: 0,
        count: None,
        first: true,
    }))
}

/// One running instance: its key's segment, its slot, the cells it was given, the outputs it
/// sent.
struct Live {
    slot: u64,
    segment: String,
    instance: Instance,
    cells: BTreeMap<String, Value>,
    outs: BTreeMap<String, Value>,
}

struct Repeat {
    node: String,
    key: String,
    columns: BTreeMap<String, String>,
    host: Option<RepeatHost>,
    /// The last sample of each shared input: a new instance gets it.
    shared: BTreeMap<String, Msg>,
    /// The running keys in the order of the last table.
    order: Vec<String>,
    live: BTreeMap<String, Live>,
    /// slot → key; a slot is never used twice, so a late sample of a stopped instance finds none.
    slots: HashMap<u64, String>,
    next: u64,
    /// The instance count last sent.
    count: Option<u64>,
    /// No table yet since the start: the first one also drops the steps of instances the
    /// progress kept from before a restart whose keys are gone.
    first: bool,
}

/// `v` as a sample that `cause` brought in: its quality, time, start marks and run.
fn caused(v: Value, cause: &Msg) -> Msg {
    let mut m = Msg::new(v, cause.q, cause.t);
    m.start = cause.start;
    m.constant = cause.constant;
    m.epoch = cause.epoch;
    m
}

impl Repeat {
    fn table(&mut self, m: &Msg, out: &mut Out) {
        if self.host.is_none() {
            return;
        }
        let Some(table) = Table::from_value(m.v.get()) else {
            debug!(node = %self.node, "repeat: in is no table, ignored");
            return;
        };
        let mut refused = 0u64;
        let mut seen = HashSet::new();
        let mut rows: Vec<(String, &BTreeMap<String, Value>)> = Vec::new();
        for row in &table.rows {
            match row.get(&self.key).and_then(decode::row_key) {
                Some(k) if seen.insert(k.clone()) => rows.push((k, row)),
                _ => refused += 1,
            }
        }
        let gone: Vec<String> = self
            .live
            .keys()
            .filter(|k| !seen.contains(*k))
            .cloned()
            .collect();
        for k in gone {
            self.stop(&k);
        }
        let mut order = Vec::with_capacity(rows.len());
        for (k, row) in rows {
            if self.live.contains_key(&k) {
                self.update(&k, row, m);
                order.push(k);
            } else if self.start(&k, row, m) {
                order.push(k);
            } else {
                refused += 1;
            }
        }
        self.order = order;
        if std::mem::take(&mut self.first) {
            self.drop_stale();
        }
        if let Some(host) = &self.host {
            host.refused(refused);
        }
        self.send_out(m, out);
        let n = self.live.len() as u64;
        if self.count != Some(n) {
            self.count = Some(n);
            out.emit(
                RepeatOutput::Count.name(),
                Msg::new(Value::UInt(n), Quality::Good, m.t),
            );
        }
    }

    /// The steps of instances from before a restart whose keys are not running now.
    fn drop_stale(&self) {
        let Some(host) = &self.host else { return };
        let running: BTreeSet<&str> = self.live.values().map(|l| l.segment.as_str()).collect();
        let repeat = &host.template.repeat;
        for seg in host.progress().instances(repeat) {
            if !running.contains(seg.as_str()) {
                host.progress().remove_instance(repeat, &seg);
            }
        }
    }

    /// A new instance for `key`: the shared inputs' last samples, then the row's cells.
    fn start(&mut self, key: &str, row: &BTreeMap<String, Value>, cause: &Msg) -> bool {
        let Some(host) = &self.host else { return false };
        let seg = segment(key);
        let slot = self.next;
        self.next += 1;
        let instance = match host.start(&seg, key, slot) {
            Ok(i) => i,
            Err(Refused::Bound) => return false,
            Err(Refused::Config(e)) => {
                warn!(node = %self.node, %key, "repeat: an instance not built: {e}");
                return false;
            }
        };
        let inputs = &host.template.inputs;
        for (name, sm) in &self.shared {
            if let Some(to) = inputs.get(name) {
                let mut s = sm.clone();
                s.start |= cause.start;
                if cause.epoch != 0 {
                    s.epoch = cause.epoch;
                }
                instance.feed(to, &s);
            }
        }
        let mut cells = BTreeMap::new();
        for (input, col) in &self.columns {
            let v = row.get(col).cloned().unwrap_or(Value::Null);
            if v != Value::Null {
                if let Some(to) = inputs.get(input) {
                    instance.feed(to, &caused(v.clone(), cause));
                }
            }
            cells.insert(input.clone(), v);
        }
        self.slots.insert(slot, key.to_owned());
        self.live.insert(
            key.to_owned(),
            Live {
                slot,
                segment: seg,
                instance,
                cells,
                outs: BTreeMap::new(),
            },
        );
        true
    }

    /// A row of a running key: only the cells that changed go in.
    fn update(&mut self, key: &str, row: &BTreeMap<String, Value>, cause: &Msg) {
        let (Some(host), Some(live)) = (&self.host, self.live.get_mut(key)) else {
            return;
        };
        for (input, col) in &self.columns {
            let v = row.get(col).cloned().unwrap_or(Value::Null);
            if live.cells.get(input) == Some(&v) {
                continue;
            }
            if let Some(to) = host.template.inputs.get(input) {
                live.instance.feed(to, &caused(v.clone(), cause));
            }
            live.cells.insert(input.clone(), v);
        }
    }

    /// The key is gone: its instance stops and its steps leave the progress.
    fn stop(&mut self, key: &str) {
        let Some(live) = self.live.remove(key) else {
            return;
        };
        self.slots.remove(&live.slot);
        if let Some(host) = &self.host {
            host.progress()
                .remove_instance(&host.template.repeat, &live.segment);
        }
        // dropping the instance ends its node tasks
        drop(live);
    }

    fn shared(&mut self, name: &str, m: Msg) {
        let Some(host) = &self.host else { return };
        if let Some(to) = host.template.inputs.get(name) {
            for live in self.live.values() {
                live.instance.feed(to, &m);
            }
        }
        self.shared.insert(name.to_owned(), m);
    }

    fn output(&mut self, slot: u64, name: &str, m: &Msg, out: &mut Out) {
        let Some(live) = self.slots.get(&slot).and_then(|k| self.live.get_mut(k)) else {
            return;
        };
        if live.outs.get(name) == Some(m.v.get()) {
            return;
        }
        live.outs.insert(name.to_owned(), m.v.get().clone());
        self.send_out(m, out);
    }

    /// `out`: one row per instance in the input's order, the key and the block's outputs.
    fn send_out(&self, cause: &Msg, out: &mut Out) {
        let Some(host) = &self.host else { return };
        let outputs = &host.template.outputs;
        let mut columns = vec![self.key.clone()];
        columns.extend(
            outputs
                .iter()
                .map(|(n, _)| n.clone())
                .filter(|n| *n != self.key),
        );
        let rows = self
            .order
            .iter()
            .filter_map(|k| Some((k, self.live.get(k)?)))
            .map(|(k, live)| {
                let mut row: BTreeMap<String, Value> = outputs
                    .iter()
                    .map(|(n, _)| (n.clone(), live.outs.get(n).cloned().unwrap_or(Value::Null)))
                    .collect();
                row.insert(self.key.clone(), Value::from(k.as_str()));
                row
            })
            .collect();
        match (Table { columns, rows }).into_value() {
            Some(v) => out.emit(
                RepeatOutput::Out.name(),
                Msg::new(v, Quality::Good, cause.t),
            ),
            None => debug!(node = %self.node, "repeat: out past the table's bounds, not sent"),
        }
    }
}

impl Node for Repeat {
    fn instances(&mut self, host: RepeatHost) {
        self.host = Some(host);
    }

    fn input(&mut self, port: &str, m: Msg, _io: &Io, out: &mut Out) {
        if port == "in" {
            self.table(&m, out);
        } else if let Some(name) = port.strip_prefix(SHARED) {
            self.shared(name, m);
        } else if let Some((slot, name)) = decode::output_port(port) {
            self.output(slot, name, &m, out);
        }
    }
}

#[cfg(test)]
mod tests;
