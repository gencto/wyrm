//! Table editors (ADR 0077 §1): trigger blocks that change a table variable of their flow.
//!
//! A `table` variable whose `in` is not wired owns its table. The blocks `table_add_row`,
//! `table_edit_rows` and `table_remove_rows` name such a variable in `table` and, each time
//! their `trigger` fires ([`crate::trigger::fires`]: never at the start), send it one
//! operation: not a table. The variable applies the operations in the order they arrive, in
//! its own task, sends the new table on `out` and answers the editor, which then sends `ok`
//! or `error` as an action block does.
//!
//! The way from an editor to its variable is the run's [`Tables`]: no edge of the graph. The
//! compiler checks the reference ([`check`]) and counts it as a link of the cycle check
//! ([`cycle_links`]).

use crate::blocks::cond::{self, Conds, Match};
use crate::blocks::table::{self, Table};
use crate::blocks::tables::{self, Pick};
use crate::def::{FlowDef, Map};
use crate::family::{Build, Family, NodeFamily, ReadFields, Runs};
use crate::nodes::{b, only, s, truthy, ConfigError, Inject, Io, Msg, Node, Out, PortType, Ports};
use crate::trigger::{Answered, Fires};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use wyrm_core::decode::{item, Record};
use wyrm_core::status::Status;
use wyrm_core::{Quality, Value};
use wyrm_link_sdk::now_us;

/// The prefix of a cell's port on `table_edit_rows`: `cell.<column>`.
pub const CELL_PORT: &str = "cell.";
/// The node type of the variable an editor changes.
pub const TABLE: &str = "table";
/// Operations that may wait in one variable; one more is refused with `busy`.
pub const MAX_QUEUE: usize = 256;

/// The internal port of a variable: operations wait in its queue.
pub(crate) const EDIT: &str = "__edit";
/// The internal port of an editor: the variable's answer.
const DONE: &str = "__done";
/// The half of an editor that holds its passive inputs, in the cycle check.
const PASSIVE: &str = "~passive";

wyrm_core::name_enum! {
    /// The table editors.
    pub enum Kind as "table editor" without codec {
        AddRow => "table_add_row",
        EditRows => "table_edit_rows",
        RemoveRows => "table_remove_rows",
    }
}

wyrm_core::name_enum! {
    /// The fixed inputs of the table editors: every editor has `trigger` and `in.enabled`,
    /// `table_add_row` has `in.row`, `table_edit_rows` and `table_remove_rows` have `in.match`
    /// ([`fixed_of`]).
    pub enum EditorIn as "editor input" without codec {
        /// Fires the editor.
        Trigger => "trigger",
        /// The row `table_add_row` adds.
        Row => "in.row",
        /// How the conditions join.
        Match => "in.match",
        Enabled => "in.enabled",
    }
}

pub(crate) const FAMILY: Family = Family::new::<Kind>();

impl NodeFamily for Kind {
    fn of(ty: &str) -> Option<Self> {
        Self::from_name(ty)
    }
    fn fixed(self) -> Ports {
        fixed(self)
    }
    fn ports(self, cfg: &Map) -> Result<Ports, ConfigError> {
        ports(self, cfg)
    }
    fn check_script(self, cfg: &Map) -> Result<(), ConfigError> {
        check_script(self, cfg)
    }
    fn build(self, b: &Build<'_>) -> Result<Box<dyn Node>, ConfigError> {
        build(self, b.id, b.cfg)
    }
    fn fires(self) -> Fires {
        const EDITOR: Fires = Fires::waits(&[EditorIn::Trigger.name()], Answered::NAMES);
        EDITOR
    }
    fn reads(self) -> ReadFields {
        &[]
    }
    fn runs(self) -> Option<Runs> {
        Some(Runs::Edit)
    }
}

/// Whether a node of type `ty` is a table editor.
pub fn is_editor(ty: &str) -> bool {
    Kind::from_name(ty).is_some()
}

/// Why a flow's table editors were refused (compiler step 7d).
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum EditError {
    #[error("nodes.{node}.table: no node {table} in this flow")]
    NoTable { node: String, table: String },
    #[error("nodes.{node}.table: {table} is a {ty}, not a table variable")]
    NotTable {
        node: String,
        table: String,
        ty: String,
    },
    #[error(
        "nodes.{node}.table: {table} is inside the repeated block {repeat}; an editor of it must be inside that block too"
    )]
    IntoRepeat {
        node: String,
        table: String,
        repeat: String,
    },
    #[error(
        "nodes.{node}.table: {table} is inside a custom block; table names the id of a variable at the editor's own level or outside it, and an editor of a block's variable must be inside that block"
    )]
    Inside { node: String, table: String },
}

use crate::decode::editor_table as table_ref;

/// The node an editor `node` names with `table`: the nearest one of that id, from the
/// editor's own level outwards (as a step reference resolves).
fn resolve(has: impl Fn(&str) -> bool, node: &str, table: &str) -> Option<String> {
    crate::progress::resolve_in(has, node, table)
}

/// The table variable each editor of `def` changes: (editor, variable).
fn references(def: &FlowDef) -> impl Iterator<Item = (&String, Option<String>, &str)> {
    def.nodes.iter().filter_map(|(id, n)| {
        if !is_editor(&n.ty) {
            return None;
        }
        let table = table_ref(&n.cfg)?;
        Some((id, resolve(|f| def.nodes.contains_key(f), id, table), table))
    })
}

/// Compiler step 7d: every editor names a `table` variable of the flow, by its id: one at
/// the editor's own level or outside it. A reference never leads into a custom block (a
/// path `<instance>/<id>`): what is inside a block is reached through its ports only, and a
/// variable inside a repeated block is edited only from inside that block.
pub fn check(def: &FlowDef) -> Result<(), EditError> {
    for (node, found, table) in references(def) {
        let Some(full) = found else {
            return Err(EditError::NoTable {
                node: node.clone(),
                table: table.to_owned(),
            });
        };
        let ty = def.nodes.get(&full).map_or("", |n| n.ty.as_str());
        if ty != TABLE {
            return Err(EditError::NotTable {
                node: node.clone(),
                table: table.to_owned(),
                ty: ty.to_owned(),
            });
        }
        if let Some(r) = def.repeat_of(&full) {
            if def.repeat_of(node) != Some(r) {
                return Err(EditError::IntoRepeat {
                    node: node.clone(),
                    table: table.to_owned(),
                    repeat: r.to_owned(),
                });
            }
        }
        if table.contains('/') {
            return Err(EditError::Inside {
                node: node.clone(),
                table: table.to_owned(),
            });
        }
    }
    Ok(())
}

/// The name of the half of editor `id` that holds its passive inputs, in the cycle check.
fn passive(id: &str) -> String {
    format!("{id}{PASSIVE}")
}

/// `name` of the cycle check without the mark of an editor's passive half.
pub(crate) fn shown(name: &str) -> &str {
    name.strip_suffix(PASSIVE).unwrap_or(name)
}

/// Whether input `port` of an editor fires it (the trigger half) or only gives it data.
fn fires(port: &str) -> bool {
    EditorIn::from_name(port) == Some(EditorIn::Trigger)
}

/// The links of the cycle check for the table editors of `def`, given the links of its
/// edges: an editor is two nodes. Its trigger half takes `trigger`, sends the events and
/// reaches the variable it changes; its passive half takes the data inputs and leads
/// nowhere but to their echoes. So `table.out → … → a data input` is no loop, and a path from
/// `table.out` into `trigger` is one that needs a `delay`.
pub(crate) fn cycle_links(def: &FlowDef, links: &mut Vec<(String, String)>) {
    let editor = |id: &str| def.nodes.get(id).is_some_and(|n| is_editor(&n.ty));
    if !def.nodes.values().any(|n| is_editor(&n.ty)) {
        return;
    }
    // an edge into a data input ends at the passive half; an echo of one starts there (the
    // first links are the edges, in their order)
    for (e, link) in def.edges.iter().zip(links.iter_mut()) {
        if editor(&e.to.node) && !fires(&e.to.port) {
            link.1 = passive(&e.to.node);
        }
        // `ok` and `error` leave the trigger half; an echo of a data input the passive one
        let port = e.from.port.as_str();
        let echo = !fires(port) && crate::trigger::Answered::from_name(port).is_none();
        if editor(&e.from.node) && echo {
            link.0 = passive(&e.from.node);
        }
    }
    for (node, found, _) in references(def) {
        if let Some(table) = found {
            links.push((node.clone(), table));
        }
    }
}

// ---------- the run's registry ----------

/// Which rows an operation means: the editor's conditions with their values in hand.
pub(crate) struct Rows {
    pick: Arc<Pick>,
    how: Match,
    values: Vec<Value>,
}

/// What an editor asks of a variable.
pub(crate) enum Change {
    Add(BTreeMap<String, Value>),
    Set {
        cells: BTreeMap<String, Value>,
        rows: Rows,
    },
    Remove(Rows),
}

/// One operation waiting in a variable's queue, and where its answer goes.
pub(crate) struct Edit {
    change: Change,
    reply: Inject,
    /// The progress run of the sample that fired the editor (ADR 0076).
    epoch: u64,
}

type Queue = Arc<Mutex<VecDeque<Edit>>>;

struct Slot {
    inject: Inject,
    queue: Queue,
}

/// The table variables of one run, by node id: how an editor reaches its variable.
#[derive(Default)]
pub struct Tables(Mutex<HashMap<String, Slot>>);

/// Why an operation was not sent, or not applied: what `error` says.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Refusal {
    #[error("no table variable {0} runs")]
    NoTable(String),
    #[error("{0} operations wait in the table variable")]
    Busy(usize),
    #[error(
        "the table variable takes its table from its input in: disconnect it to edit the table"
    )]
    Live,
    #[error("the table would pass a bound (10 000 rows, 128 columns, 512 KiB)")]
    Bound,
    #[error("{0}")]
    Rows(String),
    #[error("row: a map {{<column>: <cell>}}")]
    NoRow,
}

impl Refusal {
    fn code(&self) -> Status {
        match self {
            Refusal::NoTable(_) => Status::NotFound,
            Refusal::Busy(_) => Status::Busy,
            Refusal::Live => Status::NotSupported,
            Refusal::Bound => Status::ResourceExhausted,
            Refusal::Rows(_) | Refusal::NoRow => Status::InvalidParameter,
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl Tables {
    /// The variable `id` runs: its queue, read when [`EDIT`] arrives through `inject`.
    fn attach(&self, id: &str, inject: Inject) -> Queue {
        let queue: Queue = Arc::default();
        lock(&self.0).insert(
            id.to_owned(),
            Slot {
                inject,
                queue: queue.clone(),
            },
        );
        queue
    }

    /// The variable `id` ended, if `queue` is still its queue (a later run of the node has
    /// its own).
    fn detach(&self, id: &str, queue: &Queue) {
        let mut all = lock(&self.0);
        if all.get(id).is_some_and(|s| Arc::ptr_eq(&s.queue, queue)) {
            all.remove(id);
        }
    }

    /// Send `edit` to the variable that editor `node` names with `table`.
    fn send(&self, node: &str, table: &str, edit: Edit) -> Result<(), Refusal> {
        let (inject, epoch) = {
            let all = lock(&self.0);
            let full = resolve(|f| all.contains_key(f), node, table)
                .ok_or_else(|| Refusal::NoTable(table.to_owned()))?;
            let slot = all
                .get(&full)
                .ok_or_else(|| Refusal::NoTable(table.to_owned()))?;
            let mut q = lock(&slot.queue);
            if q.len() >= MAX_QUEUE {
                return Err(Refusal::Busy(q.len()));
            }
            let epoch = edit.epoch;
            q.push_back(edit);
            (slot.inject.clone(), epoch)
        };
        let mut m = Msg::new(Value::Null, Quality::Good, now_us());
        m.epoch = epoch;
        inject(EDIT, m);
        Ok(())
    }
}

// ---------- the variable's side ----------

/// How long a variable works through its queue before it looks up: between two slices its
/// task takes what else waits for it (a stop, a flush of its state), so a long batch holds
/// neither a `stop` nor a deploy.
const SLICE: std::time::Duration = std::time::Duration::from_millis(2);

/// A table that its editors change in place, with what [`Table::fits`] would count kept
/// beside it: no operation copies the table or measures it again.
struct Work {
    table: Table,
    /// The cells' bytes, as [`Table::bytes`] counts them.
    bytes: usize,
}

impl Work {
    /// The table `v` (one within the bounds, or an empty one).
    fn of(v: &Value) -> Self {
        let table = Table::from_value(v).unwrap_or_default();
        let bytes = table.bytes();
        Self { table, bytes }
    }

    /// The columns of `names` the table lacks, if it may take them.
    fn new_columns<'a>(
        &self,
        names: impl Iterator<Item = &'a String>,
    ) -> Result<Vec<String>, Refusal> {
        let new: Vec<String> = names
            .filter(|c| !self.table.columns.contains(c))
            .cloned()
            .collect();
        let fits = self.table.columns.len() + new.len() <= table::MAX_COLUMNS
            && new.iter().all(|c| c.len() <= table::MAX_NAME);
        if fits {
            Ok(new)
        } else {
            Err(Refusal::Bound)
        }
    }

    /// What the cells of `row` take.
    fn cost<'a>(row: impl Iterator<Item = &'a Value>) -> Result<usize, Refusal> {
        row.map(table::cell_cost)
            .try_fold(0usize, |sum, c| Some(sum.saturating_add(c?)))
            .ok_or(Refusal::Bound)
    }

    /// Apply `change`; how many rows it touched. Every bound of a table (10 000 rows, 128
    /// columns, 512 KiB, a cell's depth) is checked before the first change, so a refused
    /// operation leaves the table as it was.
    fn change(
        &mut self,
        change: Change,
        script: &mut Option<(rhai::Engine, crate::script::Vars)>,
    ) -> Result<usize, Refusal> {
        let mut hits = |t: &Table, rows: &Rows| {
            let (engine, vars) =
                script.get_or_insert_with(|| (crate::script::engine(), tables::row_vars()));
            rows.pick
                .hits(engine, vars, t, rows.how, |n| {
                    rows.values.get(n).cloned().unwrap_or(Value::Null)
                })
                .map_err(|e| Refusal::Rows(e.to_string()))
        };
        match change {
            Change::Add(row) => {
                if self.table.rows.len() >= table::MAX_ROWS {
                    return Err(Refusal::Bound);
                }
                let new = self.new_columns(row.keys())?;
                let bytes = self.bytes.saturating_add(Self::cost(row.values())?);
                if bytes > table::MAX_BYTES {
                    return Err(Refusal::Bound);
                }
                self.table.columns.extend(new);
                self.table.rows.push(row);
                self.bytes = bytes;
                Ok(1)
            }
            Change::Set { cells, rows } => {
                let hits = hits(&self.table, &rows)?;
                let new = self.new_columns(cells.keys())?;
                let per_row = Self::cost(cells.values())?;
                let hit = || self.table.rows.iter().zip(&hits).filter(|(_, hit)| **hit);
                let n = hit().count();
                // what the cells replaced took: each was counted when it came in
                let freed: usize = hit()
                    .flat_map(|(row, _)| cells.keys().filter_map(|c| row.get(c)))
                    .map(|old| table::cell_cost(old).unwrap_or(0))
                    .sum();
                let bytes = self
                    .bytes
                    .saturating_add(per_row.saturating_mul(n))
                    .saturating_sub(freed);
                if bytes > table::MAX_BYTES {
                    return Err(Refusal::Bound);
                }
                self.table.columns.extend(new);
                let rows = self.table.rows.iter_mut().zip(&hits);
                for (row, _) in rows.filter(|(_, hit)| **hit) {
                    for (c, v) in &cells {
                        row.insert(c.clone(), v.clone());
                    }
                }
                self.bytes = bytes;
                Ok(n)
            }
            Change::Remove(rows) => {
                let hits = hits(&self.table, &rows)?;
                let before = self.table.rows.len();
                let mut freed = 0usize;
                let mut hit = hits.iter();
                self.table.rows.retain(|row| {
                    let gone = hit.next().copied().unwrap_or(false);
                    if gone {
                        freed += row
                            .values()
                            .map(|v| table::cell_cost(v).unwrap_or(0))
                            .sum::<usize>();
                    }
                    !gone
                });
                self.bytes = self.bytes.saturating_sub(freed);
                Ok(before - self.table.rows.len())
            }
        }
    }
}

/// What a `table` variable holds beside its config: the table it owns once edited, and its
/// place in the run's [`Tables`].
#[derive(Default)]
pub(crate) struct Owned {
    /// The table after the first edit, as the variable last sent it; `None`: the config's
    /// `value`.
    pub(crate) table: Option<Value>,
    /// The table as its editors change it, kept between the batches.
    work: Option<Work>,
    /// `work` holds operations that `table` does not: a batch is under way.
    dirty: bool,
    place: Option<(String, Arc<Tables>)>,
    queue: Option<Queue>,
    /// How the variable wakes itself for the rest of a batch.
    inject: Option<Inject>,
    /// For conditions given as a script, made at the first one.
    script: Option<(rhai::Engine, crate::script::Vars)>,
}

impl Drop for Owned {
    fn drop(&mut self) {
        if let (Some((id, tables)), Some(q)) = (&self.place, &self.queue) {
            tables.detach(id, q);
        }
    }
}

impl Owned {
    /// Before the start: the run's variables.
    pub(crate) fn place(&mut self, id: &str, tables: &Arc<Tables>) {
        self.place = Some((id.to_owned(), tables.clone()));
    }

    /// At the start: editors reach the variable from now on.
    pub(crate) fn attach(&mut self, inject: Inject) {
        if let Some((id, tables)) = &self.place {
            self.queue = Some(tables.attach(id, inject.clone()));
            self.inject = Some(inject);
        }
    }

    /// A state restored: the edited table, if it is one.
    pub(crate) fn restore(&mut self, st: &Value) {
        if Table::from_value(st).is_some() {
            self.table = Some(st.clone());
            self.work = None;
            self.dirty = false;
        }
    }

    /// The table the variable owns now, with the operations of a batch under way: its
    /// state. `None`: never edited.
    pub(crate) fn state(&self) -> Option<Value> {
        match &self.work {
            Some(w) if self.dirty => w.table.to_value(),
            _ => self.table.clone(),
        }
    }

    /// Apply the waiting operations in order and answer each editor, for one [`SLICE`] at
    /// most: with more still waiting the variable wakes itself again. `live`: the variable
    /// takes its table from `in`, so every operation is refused. `current`: the variable's
    /// value while no editor changed it. Whether a batch ended and changed the table (it is
    /// then in `table`, to send).
    pub(crate) fn apply(&mut self, live: bool, current: impl FnOnce() -> Value) -> bool {
        let Some(queue) = self.queue.clone() else {
            return false;
        };
        let started = std::time::Instant::now();
        let mut current = Some(current);
        loop {
            let Some(e) = lock(&queue).pop_front() else {
                break;
            };
            let epoch = e.epoch;
            let done = if live {
                Err(Refusal::Live)
            } else {
                let w = match &mut self.work {
                    Some(w) => w,
                    work => {
                        let v = match (&self.table, current.take()) {
                            (Some(t), _) => Work::of(t),
                            (None, Some(now)) => Work::of(&now()),
                            (None, None) => Work::of(&Value::Null),
                        };
                        work.insert(v)
                    }
                };
                let done = w.change(e.change, &mut self.script);
                self.dirty |= done.is_ok();
                done
            };
            let v = match done {
                Ok(rows) => BTreeMap::from([("rows".to_owned(), Value::UInt(rows as u64))]),
                Err(r) => BTreeMap::from([
                    ("code".to_owned(), Value::UInt(u64::from(r.code().code()))),
                    ("message".to_owned(), Value::Str(r.to_string())),
                ]),
            };
            let mut m = Msg::new(Value::Map(v), Quality::Good, now_us());
            m.epoch = epoch;
            (e.reply)(DONE, m);
            if started.elapsed() >= SLICE && !lock(&queue).is_empty() {
                if let Some(inject) = &self.inject {
                    // the rest of the batch after what else waits for the variable's task
                    let mut m = Msg::new(Value::Null, Quality::Good, now_us());
                    m.epoch = epoch;
                    inject(EDIT, m);
                    return false;
                }
            }
        }
        if !self.dirty {
            // no editor changed the table yet: its `value` may still change
            if self.table.is_none() {
                self.work = None;
            }
            return false;
        }
        self.dirty = false;
        match self.work.as_ref().and_then(|w| w.table.to_value()) {
            Some(v) => {
                self.table = Some(v);
                true
            }
            None => false,
        }
    }
}

// ---------- the editors ----------

wyrm_core::name_enum! {
    /// The config fields of `table_add_row`.
    pub enum AddField as "field" without codec {
        Table => "table",
        Row => "row",
        Enabled => "enabled",
    }
}

wyrm_core::name_enum! {
    /// The config fields of `table_edit_rows`.
    pub enum EditField as "field" without codec {
        Table => "table",
        Cells => "cells",
        Conditions => "conditions",
        Match => "match",
        Expr => "expr",
        Enabled => "enabled",
    }
}

wyrm_core::name_enum! {
    /// The config fields of `table_remove_rows`.
    pub enum RemoveField as "field" without codec {
        Table => "table",
        Conditions => "conditions",
        Match => "match",
        Expr => "expr",
        Enabled => "enabled",
    }
}

/// The fields of each editor's config, and no other.
fn fields(kind: Kind, cfg: &Map) -> Result<(), ConfigError> {
    match kind {
        Kind::AddRow => only(cfg, AddField::NAMES),
        Kind::EditRows => only(cfg, EditField::NAMES),
        Kind::RemoveRows => only(cfg, RemoveField::NAMES),
    }
}

/// A map field of an editor's config; `None`: absent (`null` is an empty map).
fn map_of(
    r: &mut Record,
    field: &'static str,
) -> Result<Option<BTreeMap<String, Value>>, ConfigError> {
    let Some(v) = r.present(field) else {
        return Ok(None);
    };
    if v == Value::Null {
        return Ok(Some(BTreeMap::new()));
    }
    match item::<Map>(field, v) {
        Ok(m) => Ok(Some(m)),
        Err(_) => Err(ConfigError::NotMap(field.to_owned())),
    }
}

/// `match` of a config.
fn how_of(r: &mut Record) -> Result<Match, ConfigError> {
    cond::match_of(r.present("match").as_ref()).map_err(|e| ConfigError::Table(e.into()))
}

/// The checked parts of an editor's config.
struct Parts {
    kind: Kind,
    table: String,
    enabled: bool,
    row: BTreeMap<String, Value>,
    cells: BTreeMap<String, Value>,
    how: Match,
    conds: usize,
}

fn parts(kind: Kind, cfg: &Map) -> Result<Parts, ConfigError> {
    fields(kind, cfg)?;
    let mut r = Record::of(cfg.clone());
    let table = s(cfg, "table")?
        .filter(|t| !t.is_empty())
        .ok_or_else(|| ConfigError::required("table"))?;
    let enabled = b(cfg, "enabled", true)?;
    let (mut row, mut cells, mut how, mut conds) =
        (BTreeMap::new(), BTreeMap::new(), Match::All, 0);
    match kind {
        Kind::AddRow => row = map_of(&mut r, "row")?.unwrap_or_default(),
        Kind::EditRows | Kind::RemoveRows => {
            if kind == Kind::EditRows {
                cells = map_of(&mut r, "cells")?.ok_or_else(|| ConfigError::required("cells"))?;
            }
            how = how_of(&mut r)?;
            conds = Conds::of(r.present("conditions"))
                .map_err(|e| ConfigError::Table(e.into()))?
                .len();
        }
    }
    Ok(Parts {
        kind,
        table,
        enabled,
        row,
        cells,
        how,
        conds,
    })
}

/// The ports of a table editor that no config changes ([`crate::nodes::fixed_ports`]). The
/// ports of `cells` and of the conditions come after them.
fn fixed(kind: Kind) -> Ports {
    use PortType::*;
    let field = match kind {
        Kind::AddRow => (EditorIn::Row.name(), Map),
        Kind::EditRows | Kind::RemoveRows => (EditorIn::Match.name(), Any),
    };
    Ports::new(
        &[
            (EditorIn::Trigger.name(), Any),
            field,
            (EditorIn::Enabled.name(), Bool),
        ],
        &[(Answered::Ok.name(), Map), (Answered::Error.name(), Map)],
    )
}

/// Ports and config check of a table editor.
fn ports(kind: Kind, cfg: &Map) -> Result<Ports, ConfigError> {
    let p = parts(kind, cfg)?;
    let mut ports = fixed(kind);
    let any = |n: String| (n, PortType::Any);
    ports
        .inputs
        .extend(p.cells.keys().map(|c| any(format!("{CELL_PORT}{c}"))));
    ports
        .inputs
        .extend((0..p.conds).map(|n| any(format!("{}{n}", cond::VALUE_PORT))));
    Ok(ports)
}

/// Compiler step 6 for a table editor: its `expr` compiles.
fn check_script(kind: Kind, cfg: &Map) -> Result<(), ConfigError> {
    match kind {
        Kind::EditRows | Kind::RemoveRows => {
            Pick::of(cfg, &crate::script::engine())?;
            Ok(())
        }
        Kind::AddRow => Ok(()),
    }
}

/// A table editor.
struct Editor {
    id: String,
    kind: Kind,
    table: String,
    enabled: bool,
    trigger: crate::trigger::Port,
    row: BTreeMap<String, Value>,
    cells: BTreeMap<String, Value>,
    pick: Arc<Pick>,
    how: Match,
    /// The conditions' values from their ports, by number.
    values: BTreeMap<usize, Value>,
    tables: Option<Arc<Tables>>,
    events: u64,
    params: BTreeMap<String, Value>,
    rev: u64,
}

/// A table editor (config checked by [`ports`]).
fn build(kind: Kind, id: &str, cfg: &Map) -> Result<Box<dyn Node>, ConfigError> {
    let p = parts(kind, cfg)?;
    let pick = if p.kind == Kind::AddRow {
        Pick::default()
    } else {
        Pick::of(cfg, &crate::script::engine())?
    };
    Ok(Box::new(Editor {
        id: id.to_owned(),
        kind: p.kind,
        table: p.table,
        enabled: p.enabled,
        trigger: crate::trigger::Port::default(),
        row: p.row,
        cells: p.cells,
        pick: Arc::new(pick),
        how: p.how,
        values: BTreeMap::new(),
        tables: None,
        events: 0,
        params: crate::catalog::effective_params(kind.name(), cfg),
        rev: 0,
    }))
}

impl Editor {
    fn set_param(&mut self, name: &str, v: Value) {
        self.params.insert(name.to_owned(), v);
        self.rev += 1;
    }

    /// An event on `port`: `{event, id}` plus `more`, as an action block's.
    fn event(
        &mut self,
        port: &'static str,
        more: BTreeMap<String, Value>,
        epoch: u64,
        out: &mut Out,
    ) {
        self.events += 1;
        let mut m = BTreeMap::from([
            ("event".to_owned(), Value::Str(port.to_owned())),
            ("id".to_owned(), Value::UInt(self.events)),
        ]);
        m.extend(more);
        let mut msg = Msg::new(Value::Map(m), Quality::Good, now_us());
        msg.epoch = epoch;
        out.emit(port, msg);
    }

    fn rows(&self) -> Rows {
        Rows {
            pick: self.pick.clone(),
            how: self.how,
            values: (0..self.pick.conds.len())
                .map(|n| {
                    self.values
                        .get(&n)
                        .or_else(|| self.pick.conds.values.get(n))
                        .cloned()
                        .unwrap_or(Value::Null)
                })
                .collect(),
        }
    }

    /// One operation to the variable; a refusal here is the `error` event at once.
    fn fire(&mut self, epoch: u64, io: &Io, out: &mut Out) {
        if !self.enabled {
            return;
        }
        let change = match self.kind {
            Kind::AddRow if self.row.is_empty() => Err(Refusal::NoRow),
            Kind::AddRow => Ok(Change::Add(self.row.clone())),
            Kind::EditRows => Ok(Change::Set {
                cells: self.cells.clone(),
                rows: self.rows(),
            }),
            Kind::RemoveRows => Ok(Change::Remove(self.rows())),
        };
        let sent = change.and_then(|change| {
            let tables = self
                .tables
                .as_ref()
                .ok_or_else(|| Refusal::NoTable(self.table.clone()))?;
            tables.send(
                &self.id,
                &self.table,
                Edit {
                    change,
                    reply: io.inject.clone(),
                    epoch,
                },
            )
        });
        if let Err(r) = sent {
            let more = BTreeMap::from([
                ("code".to_owned(), Value::UInt(u64::from(r.code().code()))),
                ("message".to_owned(), Value::Str(r.to_string())),
            ]);
            self.event("error", more, epoch, out);
        }
    }
}

impl Node for Editor {
    fn tables(&mut self, _id: &str, tables: &Arc<Tables>) {
        self.tables = Some(tables.clone());
    }

    fn input(&mut self, port: &str, m: Msg, io: &Io, out: &mut Out) {
        match port {
            // the engine's `trigger` action: a person or a tool asked for a run
            "__trigger" => self.fire(0, io, out),
            DONE => {
                let Some((v, refused)) = crate::decode::edit_answer(m.v.into_value()) else {
                    return;
                };
                self.event(if refused { "error" } else { "ok" }, v, m.epoch, out);
            }
            p => match EditorIn::from_name(p) {
                Some(EditorIn::Trigger) => {
                    if self.trigger.take(&m) {
                        self.fire(m.epoch, io, out);
                    }
                }
                Some(EditorIn::Enabled) => {
                    self.enabled = truthy(&m.v);
                    self.set_param("enabled", Value::Bool(self.enabled));
                }
                Some(EditorIn::Row) => {
                    let v = m.v.into_value();
                    self.row = match &v {
                        Value::Map(row) => row.clone(),
                        _ => BTreeMap::new(),
                    };
                    self.set_param("row", v);
                }
                Some(EditorIn::Match) => {
                    if let Ok(how) = cond::match_of(Some(&m.v)) {
                        self.how = how;
                        self.set_param("match", Value::from(how.name()));
                    }
                }
                // a cell's port, or a condition's
                None => {
                    if let Some(c) = p.strip_prefix(CELL_PORT) {
                        if let Some(cell) = self.cells.get_mut(c) {
                            *cell = m.v.into_value();
                        }
                    } else if let Some(n) = p
                        .strip_prefix(cond::VALUE_PORT)
                        .and_then(|n| n.parse::<usize>().ok())
                    {
                        if n < self.pick.conds.len() {
                            self.values.insert(n, m.v.into_value());
                        }
                    }
                }
            },
        }
    }

    fn live_params(&self) -> Option<(u64, &BTreeMap<String, Value>)> {
        Some((self.rev, &self.params))
    }

    fn seeds(&self) -> Vec<(String, Value)> {
        let cells = self
            .cells
            .iter()
            .map(|(c, v)| (format!("{CELL_PORT}{c}"), v.clone()));
        let values = self
            .pick
            .conds
            .values
            .iter()
            .enumerate()
            .map(|(n, v)| (format!("{}{n}", cond::VALUE_PORT), v.clone()));
        cells
            .chain(values)
            .filter(|(_, v)| *v != Value::Null)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(conditions: &[(&str, &str, Value)]) -> Rows {
        let conds = conditions
            .iter()
            .map(|(column, op, value)| {
                Value::Map(BTreeMap::from([
                    ("column".to_owned(), Value::from(*column)),
                    ("op".to_owned(), Value::from(*op)),
                    ("value".to_owned(), value.clone()),
                ]))
            })
            .collect();
        let cfg = Map::from([("conditions".to_owned(), Value::Array(conds))]);
        // conditions the tests write: a wrong one picks every row, and its test fails
        let pick = Pick::of(&cfg, &crate::script::engine()).unwrap_or_default();
        Rows {
            values: pick.conds.values.clone(),
            pick: Arc::new(pick),
            how: Match::All,
        }
    }

    fn row(cells: &[(&str, Value)]) -> BTreeMap<String, Value> {
        cells
            .iter()
            .map(|(c, v)| ((*c).to_owned(), v.clone()))
            .collect()
    }

    fn work(n: usize) -> Work {
        let mut t = Table::new(vec!["name".to_owned(), "kw".to_owned()]);
        t.rows = (0..n)
            .map(|i| row(&[("name", "pump".into()), ("kw", Value::Int(i as i64))]))
            .collect();
        let bytes = t.bytes();
        Work { table: t, bytes }
    }

    /// The size kept beside the table is the size a fresh count gives, after every kind of
    /// operation; and the operations do what they say, in the order they come.
    #[test]
    fn the_size_follows_every_operation() {
        let mut w = work(10);
        let mut script = None;
        let check = |w: &Work| {
            assert_eq!(w.bytes, w.table.bytes());
            assert!(w.table.fits());
        };
        let add = Change::Add(row(&[
            ("name", "fan".into()),
            ("note", "a new column".into()),
        ]));
        assert!(matches!(w.change(add, &mut script), Ok(1)));
        assert_eq!(w.table.columns, ["name", "kw", "note"]);
        check(&w);
        // a cell replaced by a longer one, then by a shorter one; a new column in some rows
        for text in ["a much longer text than before", "x"] {
            let set = Change::Set {
                cells: row(&[("name", text.into()), ("seen", Value::Bool(true))]),
                rows: rows(&[("kw", "lt", Value::Int(4))]),
            };
            assert!(matches!(w.change(set, &mut script), Ok(4)));
            check(&w);
        }
        assert_eq!(w.table.cell(3, "name"), &Value::from("x"));
        assert_eq!(w.table.cell(4, "name"), &Value::from("pump"));
        // no row hit: nothing but the column
        let set = Change::Set {
            cells: row(&[("late", Value::Int(1))]),
            rows: rows(&[("kw", "gt", Value::Int(100))]),
        };
        assert!(matches!(w.change(set, &mut script), Ok(0)));
        assert!(w.table.columns.contains(&"late".to_owned()));
        check(&w);
        let remove = Change::Remove(rows(&[("kw", "ge", Value::Int(2))]));
        assert!(matches!(w.change(remove, &mut script), Ok(8)));
        // rows 0 and 1, and the added one (its `kw` is null: no number is ≥ 2)
        assert_eq!(w.table.rows.len(), 3);
        check(&w);
        // no condition: every row
        assert!(matches!(
            w.change(Change::Remove(rows(&[])), &mut script),
            Ok(3)
        ));
        assert_eq!((w.table.rows.len(), w.bytes), (0, 0));
    }

    /// An operation that would pass a bound is refused with `resource_exhausted` and leaves
    /// the table as it was: rows, columns, bytes, a cell's depth.
    #[test]
    fn a_refused_operation_leaves_the_table_whole() {
        let mut script = None;
        fn refused(w: &mut Work, change: Change) {
            let (table, bytes) = (w.table.clone(), w.bytes);
            let done = w.change(change, &mut None);
            assert!(matches!(done, Err(Refusal::Bound)), "{:?}", done.ok());
            assert_eq!((&w.table, w.bytes), (&table, bytes));
        }
        assert_eq!(Refusal::Bound.code(), Status::ResourceExhausted);
        // rows: the 10 001st
        let mut w = work(table::MAX_ROWS);
        refused(&mut w, Change::Add(row(&[("kw", Value::Int(1))])));
        // bytes: one cell too large, and a cell in every row that is too much in all
        let mut w = work(9000);
        let big = Value::Str("x".repeat(table::MAX_BYTES));
        refused(&mut w, Change::Add(row(&[("name", big.clone())])));
        refused(
            &mut w,
            Change::Set {
                cells: row(&[("note", Value::Str("x".repeat(100)))]),
                rows: rows(&[]),
            },
        );
        // the same cells in a few rows fit
        let few = Change::Set {
            cells: row(&[("note", Value::Str("x".repeat(100)))]),
            rows: rows(&[("kw", "lt", Value::Int(10))]),
        };
        assert!(matches!(w.change(few, &mut script), Ok(10)));
        assert_eq!(w.bytes, w.table.bytes());
        // columns: 127 new ones beside the two, and a name too long
        let many: Vec<(String, Value)> = (0..table::MAX_COLUMNS - 1)
            .map(|i| (format!("c{i}"), Value::Null))
            .collect();
        let mut w = work(3);
        refused(&mut w, Change::Add(many.iter().cloned().collect()));
        refused(
            &mut w,
            Change::Set {
                cells: many.into_iter().collect(),
                rows: rows(&[]),
            },
        );
        let long = "n".repeat(table::MAX_NAME + 1);
        refused(&mut w, Change::Add(row(&[(long.as_str(), Value::Int(1))])));
        // a cell nested deeper than a cell may
        let mut deep = Value::Int(1);
        for _ in 0..=table::MAX_CELL_DEPTH {
            deep = Value::Array(vec![deep]);
        }
        refused(&mut w, Change::Add(row(&[("kw", deep)])));
        // and a bound reached exactly is no refusal
        let mut w = work(table::MAX_ROWS - 1);
        assert!(matches!(
            w.change(Change::Add(row(&[("kw", Value::Int(1))])), &mut script),
            Ok(1)
        ));
        assert!(w.table.fits());
    }
    /// The answers a variable gave, in their order: `rows` of an `ok`, `code` of an `error`.
    type Answers = Arc<Mutex<Vec<Result<u64, u64>>>>;

    fn replies() -> (Answers, Inject) {
        let got: Answers = Arc::default();
        let g = got.clone();
        let inject: Inject = Arc::new(move |port: &str, m: Msg| {
            assert_eq!(port, DONE);
            let Value::Map(v) = m.v.into_value() else {
                return;
            };
            let field = |name: &str| match v.get(name) {
                Some(Value::UInt(n)) => Some(*n),
                _ => None,
            };
            lock(&g).push(match field("code") {
                Some(code) => Err(code),
                None => Ok(field("rows").unwrap_or(u64::MAX)),
            });
        });
        (got, inject)
    }

    fn edit(change: Change, reply: &Inject) -> Edit {
        Edit {
            change,
            reply: reply.clone(),
            epoch: 0,
        }
    }

    /// A variable `t` of a run, attached: its place and how often it was woken.
    fn variable(tables: &Arc<Tables>) -> (Owned, Arc<Mutex<usize>>) {
        let mut o = Owned::default();
        o.place("t", tables);
        let woken = Arc::new(Mutex::new(0usize));
        let w = woken.clone();
        o.attach(Arc::new(move |port: &str, _| {
            assert_eq!(port, EDIT);
            *lock(&w) += 1;
        }));
        (o, woken)
    }

    /// The whole queue applied (the variable looks up after each [`SLICE`]).
    fn drain(o: &mut Owned, live: bool) -> bool {
        let mut changed = false;
        for _ in 0..10_000 {
            changed |= o.apply(live, || Value::Null);
            if o.queue.as_ref().is_none_or(|q| lock(q).is_empty()) {
                // the pass that found the queue empty ended the batch
                return changed | o.apply(live, || Value::Null);
            }
        }
        changed
    }

    /// 256 operations wait in a variable at most: one more is refused with `busy` and never
    /// reaches the table. Those that wait are applied in the order they came, each answered.
    #[test]
    fn the_queue_is_bounded_and_keeps_its_order() {
        let tables: Arc<Tables> = Arc::default();
        let (mut o, woken) = variable(&tables);
        let (got, reply) = replies();
        let add = |n: usize| Change::Add(row(&[("n", Value::UInt(n as u64))]));
        for n in 0..MAX_QUEUE {
            assert!(tables.send("add", "t", edit(add(n), &reply)).is_ok());
        }
        let refused = tables.send("add", "t", edit(add(999), &reply));
        assert!(matches!(&refused, Err(Refusal::Busy(MAX_QUEUE))));
        assert_eq!(refused.err().map(|r| r.code()), Some(Status::Busy));
        // each operation that was taken woke the variable
        assert_eq!(*lock(&woken), MAX_QUEUE);
        assert!(drain(&mut o, false));
        assert_eq!(*lock(&got), vec![Ok(1); MAX_QUEUE]);
        let rows = match o.state().as_ref().and_then(Table::from_value) {
            Some(t) => t.rows,
            None => Vec::new(),
        };
        let order: Vec<Value> = rows.iter().filter_map(|r| r.get("n").cloned()).collect();
        let want: Vec<Value> = (0..MAX_QUEUE).map(|n| Value::UInt(n as u64)).collect();
        assert_eq!(order, want);
        // the queue is free again
        assert!(tables.send("add", "t", edit(add(1000), &reply)).is_ok());
        // an editor that names no variable of the run
        let nope = tables.send("add", "nope", edit(add(0), &reply));
        assert_eq!(nope.err().map(|r| r.code()), Some(Status::NotFound));
    }

    /// A mixed batch: each operation sees the table the one before it left; an operation
    /// past a bound is answered `resource_exhausted` (code 43) and changes nothing, and the
    /// ones after it still run. A live variable refuses every operation.
    #[test]
    fn a_batch_runs_in_order_and_a_refusal_changes_nothing() {
        let tables: Arc<Tables> = Arc::default();
        let (mut o, _) = variable(&tables);
        let (got, reply) = replies();
        let big = Value::Str("x".repeat(table::MAX_BYTES));
        let batch = [
            Change::Add(row(&[("name", "a".into()), ("kw", Value::Int(1))])),
            Change::Add(row(&[("name", "b".into()), ("kw", Value::Int(2))])),
            // every row so far: two
            Change::Set {
                cells: row(&[("kw", Value::Int(9))]),
                rows: rows(&[]),
            },
            Change::Add(row(&[("name", big)])),
            Change::Add(row(&[("name", "c".into()), ("kw", Value::Int(3))])),
            // the two rows set before, not the third
            Change::Remove(rows(&[("kw", "eq", Value::Int(9))])),
        ];
        for change in batch {
            assert!(tables.send("e", "t", edit(change, &reply)).is_ok());
        }
        assert!(drain(&mut o, false));
        let exhausted = u64::from(Status::ResourceExhausted.code());
        assert_eq!(exhausted, 43);
        assert_eq!(
            *lock(&got),
            [Ok(1), Ok(1), Ok(2), Err(exhausted), Ok(1), Ok(2)]
        );
        let left = o.state().as_ref().and_then(Table::from_value);
        assert_eq!(
            left.map(|t| t.rows),
            Some(vec![row(&[("name", "c".into()), ("kw", Value::Int(3))])])
        );
        // live: refused, and the table the variable owned is as it was
        let before = o.state();
        lock(&got).clear();
        let add = Change::Add(row(&[("name", "d".into())]));
        assert!(tables.send("e", "t", edit(add, &reply)).is_ok());
        assert!(!drain(&mut o, true));
        assert_eq!(*lock(&got), [Err(u64::from(Status::NotSupported.code()))]);
        assert_eq!(o.state(), before);
        // the variable gone: its editors find none
        drop(o);
        let gone = tables.send("e", "t", edit(Change::Remove(rows(&[])), &reply));
        assert!(matches!(gone, Err(Refusal::NoTable(_))));
    }
}
