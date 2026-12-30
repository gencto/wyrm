//! The `repeat` block (ADR 0076 §1, spec 06 0.2.44): a loop that runs one copy (an instance)
//! of a custom block of the flow per row of a table.
//!
//! - An instance is the row's number (0-based, as `index` in the per-row table blocks). On
//!   every table each row runs: the instance of its number gets every cell again, whether the
//!   row changed or not, so a command inside runs once per row per table. A table with fewer
//!   rows stops the instances past its end. Two equal rows are two instances: a flow that wants
//!   no repeats drops them first (`distinct`, `group_by`).
//! - The block gets its row in two ways, both at once if wanted: `columns` binds a column to
//!   an input of the block, and a [`map`] block inside the block gives the row, its number, its
//!   label and named columns. A read-only input of the block takes neither a column nor a
//!   shared input.
//! - `key` names a column whose cell labels the instance (Studio shows it); it is no identity.
//! - The compiler places the block once as a model under `<repeat>/` ([`crate::def`]): every
//!   check, the cycle check and the deploy proofs cover it, and it never runs. Command targets
//!   stay static (ADR 0008): every instance commands the keys of the block, with values from
//!   its row.
//! - An instance's nodes are `<repeat>/<row>/<inner>`, its steps `<repeat>/<row>/<id>`. The
//!   steps are added to the progress before the nodes are built and leave it when the row
//!   goes; the nodes show in `~act/watch` and `~act/ports` while they run.
//! - What instances take counts against the flow's bounds of nodes (spec 06 step 8: each node
//!   is a task and a queue), edges (routes) and window samples, less what the flow's other
//!   nodes take; a row past it is refused and counted in `~val.stats.rows_refused`.
//! - With a large or fast-changing input this block makes a large pipeline that is hard to
//!   read (one step per instance): it is for following the main stages of a pipeline, not for
//!   endless columns of data. How many rows it gets is the flow author's choice.

pub(crate) mod decode;
pub mod map;

use crate::blocks::table::Table;
use crate::def::Map;
use crate::family::{Build, Family, NodeFamily, ReadFields, Runs};
use crate::nodes::{only, req_s, s, ConfigError, Io, Msg, Node, Out, PortType, Ports};
use crate::runtime::{Instance, Refused, RepeatHost};
use crate::trigger::Fires;
use std::collections::{BTreeMap, HashMap};
use tracing::{debug, warn};
use wyrm_core::{Quality, Value};

/// The node type.
pub const TYPE: &str = "repeat";

/// The family of the one type [`TYPE`].
#[derive(Clone, Copy)]
struct Type;

pub(crate) const FAMILY: Family = Family::new::<Type>();

impl NodeFamily for Type {
    fn of(ty: &str) -> Option<Self> {
        (ty == TYPE).then_some(Self)
    }
    fn fixed(self) -> Ports {
        fixed_ports()
    }
    fn ports(self, cfg: &Map) -> Result<Ports, ConfigError> {
        ports(cfg)
    }
    fn check_script(self, _cfg: &Map) -> Result<(), ConfigError> {
        Ok(())
    }
    fn build(self, b: &Build<'_>) -> Result<Box<dyn Node>, ConfigError> {
        build(b.id, b.cfg)
    }
    fn fires(self) -> Fires {
        Fires::NONE
    }
    fn reads(self) -> ReadFields {
        &[]
    }
    fn runs(self) -> Option<Runs> {
        None
    }
}

/// The longest label, in characters: a longer one is cut (a label is no identity).
pub const MAX_LABEL: usize = 128;
/// The column of `out` that holds an instance's row number.
pub const INDEX: &str = "index";
/// The prefix of an input of the block that every instance shares (no column gives it).
pub const SHARED: &str = "shared.";
/// The prefix of the internal port on which an instance's output comes back (`__o<slot>.<name>`).
pub(crate) const OUT_PORT: &str = "__o";

wyrm_core::name_enum! {
    /// The parameters of `repeat`.
    pub enum RepeatParam as "repeat parameter" {
        /// The custom block (of the flow's `blocks`) each row runs.
        Block => "block",
        /// The column whose cell labels a row's instance (no identity).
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
        /// A table: one row per instance in row order: `index`, the `key` column (with one)
        /// and each output of the block (`null` until it sent one).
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

/// The row number a node id spells: a decimal without a leading zero, so that one row has
/// one id.
pub fn row_number(n: &str) -> Option<u64> {
    let canonical =
        !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && (n == "0" || !n.starts_with('0'));
    canonical.then(|| n.parse().ok()).flatten()
}

/// An instance's node `<repeat>/<row>/<inner>` split: the repeat, the row and `<inner>`
/// (empty for `<repeat>/<row>` itself). `None` when `id` lies in no instance of `repeats`.
pub fn instance_of<'a>(
    repeats: impl IntoIterator<Item = &'a str>,
    id: &str,
) -> Option<(&'a str, u64, String)> {
    repeats.into_iter().find_map(|r| {
        let rest = id.strip_prefix(r)?.strip_prefix('/')?;
        let (n, inner) = rest.split_once('/').unwrap_or((rest, ""));
        Some((r, row_number(n)?, inner.to_owned()))
    })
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

/// Ports and config check (compiler step 3). The shared inputs (`shared.<input>`) are added by
/// the compiler, which knows the block.
fn ports(cfg: &Map) -> Result<Ports, ConfigError> {
    only(cfg, RepeatParam::NAMES)?;
    req_s(cfg, RepeatParam::Block.name())?;
    s(cfg, RepeatParam::Key.name())?;
    decode::columns(cfg)?;
    decode::values(cfg)?;
    Ok(fixed_ports())
}

/// The ports no config changes ([`crate::nodes::fixed_ports`]).
fn fixed_ports() -> Ports {
    Ports::new(
        &[("in", PortType::Any)],
        &[
            (RepeatOutput::Out.name(), PortType::Map),
            (RepeatOutput::Count.name(), PortType::Number),
        ],
    )
}

/// A node of `repeat` (config checked by [`ports`]).
fn build(id: &str, cfg: &Map) -> Result<Box<dyn Node>, ConfigError> {
    ports(cfg)?;
    Ok(Box::new(Repeat {
        node: id.to_owned(),
        key: decode::key_column(cfg).map(str::to_owned),
        columns: decode::columns(cfg)?,
        host: None,
        shared: BTreeMap::new(),
        live: BTreeMap::new(),
        slots: HashMap::new(),
        next: 0,
        count: None,
        first: true,
    }))
}

/// One running instance: its slot, its label, the outputs it sent.
struct Live {
    slot: u64,
    label: Option<String>,
    instance: Instance,
    outs: BTreeMap<String, Value>,
}

struct Repeat {
    node: String,
    /// The column that labels an instance, if any.
    key: Option<String>,
    columns: BTreeMap<String, String>,
    host: Option<RepeatHost>,
    /// The last sample of each shared input: a new instance gets it.
    shared: BTreeMap<String, Msg>,
    /// The running instances by row number.
    live: BTreeMap<u64, Live>,
    /// slot → row; a slot is never used twice, so a late sample of a stopped instance finds
    /// none, even when a new instance has its row number.
    slots: HashMap<u64, u64>,
    next: u64,
    /// The instance count last sent.
    count: Option<u64>,
    /// No table yet since the start: the first one also drops the steps of instances the
    /// progress kept from before a restart whose rows are not running.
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
        let n = table.rows.len() as u64;
        let gone: Vec<u64> = self.live.range(n..).map(|(r, _)| *r).collect();
        for r in gone {
            self.stop(r);
        }
        let mut refused = 0u64;
        for (row, cells) in (0u64..).zip(&table.rows) {
            let label = self
                .key
                .as_ref()
                .and_then(|k| cells.get(k))
                .and_then(decode::label);
            if self.live.contains_key(&row) {
                self.feed(row, cells, label, m);
            } else if !self.start(row, cells, label, m) {
                refused += 1;
            }
        }
        if std::mem::take(&mut self.first) {
            self.drop_stale();
        }
        if let Some(host) = &self.host {
            host.refused(refused);
        }
        self.send_out(m, out);
        let count = self.live.len() as u64;
        if self.count != Some(count) {
            self.count = Some(count);
            out.emit(
                RepeatOutput::Count.name(),
                Msg::new(Value::UInt(count), Quality::Good, m.t),
            );
        }
    }

    /// The steps of instances from before a restart whose rows are not running now.
    fn drop_stale(&self) {
        let Some(host) = &self.host else { return };
        let repeat = &host.template.repeat;
        for row in host.progress().instances(repeat) {
            if !self.live.contains_key(&row) {
                host.progress().remove_instance(repeat, row);
            }
        }
    }

    /// A new instance for row `row`: the shared inputs' last samples, then the row.
    fn start(
        &mut self,
        row: u64,
        cells: &BTreeMap<String, Value>,
        label: Option<String>,
        cause: &Msg,
    ) -> bool {
        let Some(host) = &self.host else { return false };
        let slot = self.next;
        self.next += 1;
        let instance = match host.start(row, label.as_deref(), slot) {
            Ok(i) => i,
            Err(Refused::Bound) => return false,
            Err(Refused::Config(e)) => {
                warn!(node = %self.node, row, "repeat: an instance not built: {e}");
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
        self.slots.insert(slot, row);
        self.live.insert(
            row,
            Live {
                slot,
                label: label.clone(),
                instance,
                outs: BTreeMap::new(),
            },
        );
        self.feed(row, cells, label, cause);
        true
    }

    /// The row `row` into its instance, every cell, changed or not: its `map` blocks get the
    /// row, each bound input its cell (a cell that is `null` or missing is not fed).
    fn feed(
        &mut self,
        row: u64,
        cells: &BTreeMap<String, Value>,
        label: Option<String>,
        cause: &Msg,
    ) {
        let (Some(host), Some(live)) = (&self.host, self.live.get_mut(&row)) else {
            return;
        };
        if live.label != label {
            host.progress()
                .set_label(&host.template.repeat, row, label.as_deref());
            live.label = label;
        }
        let t = &host.template;
        if !t.maps.is_empty() {
            let v = map::row_value(cells, row, live.label.as_deref());
            live.instance.feed(&t.maps, &caused(v, cause));
        }
        for (input, col) in &self.columns {
            let Some(v) = cells.get(col).filter(|v| **v != Value::Null) else {
                continue;
            };
            if let Some(to) = t.inputs.get(input) {
                live.instance.feed(to, &caused(v.clone(), cause));
            }
        }
    }

    /// The row is gone: its instance stops and its steps leave the progress.
    fn stop(&mut self, row: u64) {
        let Some(live) = self.live.remove(&row) else {
            return;
        };
        self.slots.remove(&live.slot);
        if let Some(host) = &self.host {
            host.progress().remove_instance(&host.template.repeat, row);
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
        let Some(live) = self.slots.get(&slot).and_then(|r| self.live.get_mut(r)) else {
            return;
        };
        if live.outs.get(name) == Some(m.v.get()) {
            return;
        }
        live.outs.insert(name.to_owned(), m.v.get().clone());
        self.send_out(m, out);
    }

    /// `out`: one row per instance in row order: `index`, the label column and the block's
    /// outputs (an output named as one of those two is left out).
    fn send_out(&self, cause: &Msg, out: &mut Out) {
        let Some(host) = &self.host else { return };
        let outputs = &host.template.outputs;
        let mut columns = vec![INDEX.to_owned()];
        columns.extend(self.key.iter().cloned());
        let named: Vec<String> = outputs
            .iter()
            .map(|(n, _)| n.clone())
            .filter(|n| !columns.contains(n))
            .collect();
        columns.extend(named);
        let rows = self
            .live
            .iter()
            .map(|(row, live)| {
                let mut r: BTreeMap<String, Value> = outputs
                    .iter()
                    .map(|(n, _)| (n.clone(), live.outs.get(n).cloned().unwrap_or(Value::Null)))
                    .collect();
                r.insert(INDEX.to_owned(), Value::UInt(*row));
                if let Some(k) = &self.key {
                    r.insert(
                        k.clone(),
                        live.label.as_deref().map_or(Value::Null, Value::from),
                    );
                }
                r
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
