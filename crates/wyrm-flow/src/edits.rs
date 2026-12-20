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
use crate::blocks::table::Table;
use crate::blocks::tables::{self, Pick};
use crate::def::{FlowDef, Map};
use crate::nodes::{b, only, s, truthy, ConfigError, Inject, Io, Msg, Node, Out, PortType, Ports};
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
    /// The fixed inputs of `table_add_row`.
    pub enum AddIn as "editor input" without codec {
        Trigger => "trigger",
        Row => "in.row",
        Enabled => "in.enabled",
    }
}

wyrm_core::name_enum! {
    /// The fixed inputs of `table_edit_rows` and `table_remove_rows`.
    pub enum RowsIn as "editor input" without codec {
        Trigger => "trigger",
        Match => "in.match",
        Enabled => "in.enabled",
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

/// Compiler step 7d: every editor names a `table` variable of the flow; one inside a
/// repeated block is edited only from inside that block.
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
    port == "trigger"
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
        let echo = port != "trigger" && crate::trigger::Answered::from_name(port).is_none();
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

/// What a `table` variable holds beside its config: the table it owns once edited, and its
/// place in the run's [`Tables`].
#[derive(Default)]
pub(crate) struct Owned {
    /// The table after the first edit; `None`: the config's `value`.
    pub(crate) table: Option<Value>,
    place: Option<(String, Arc<Tables>)>,
    queue: Option<Queue>,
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
            self.queue = Some(tables.attach(id, inject));
        }
    }

    /// A state restored: the edited table, if it is one.
    pub(crate) fn restore(&mut self, st: &Value) {
        if Table::from_value(st).is_some() {
            self.table = Some(st.clone());
        }
    }

    /// Apply every waiting operation, in order, to the table `current` (the variable's
    /// value now) and answer each editor. `live`: the variable takes its table from `in`,
    /// so every operation is refused. Whether the table changed (it is then in `table`).
    pub(crate) fn apply(&mut self, current: &Value, live: bool) -> bool {
        let Some(queue) = &self.queue else {
            return false;
        };
        let edits: Vec<Edit> = lock(queue).drain(..).collect();
        let mut table: Option<Table> = None;
        let mut changed = None;
        for e in edits {
            let done = if live {
                Err(Refusal::Live)
            } else {
                let t = table.get_or_insert_with(|| {
                    Table::from_value(self.table.as_ref().unwrap_or(current)).unwrap_or_default()
                });
                change(t, e.change, &mut self.script).and_then(|(next, rows)| {
                    let v = next.to_value().ok_or(Refusal::Bound)?;
                    *t = next;
                    changed = Some(v);
                    Ok(rows)
                })
            };
            let v = match done {
                Ok(rows) => BTreeMap::from([("rows".to_owned(), Value::UInt(rows as u64))]),
                Err(r) => BTreeMap::from([
                    ("code".to_owned(), Value::UInt(u64::from(r.code().code()))),
                    ("message".to_owned(), Value::Str(r.to_string())),
                ]),
            };
            let mut m = Msg::new(Value::Map(v), Quality::Good, now_us());
            m.epoch = e.epoch;
            (e.reply)(DONE, m);
        }
        match changed {
            Some(v) => {
                self.table = Some(v);
                true
            }
            None => false,
        }
    }
}

/// `t` after `change`, and how many rows the operation touched.
fn change(
    t: &Table,
    change: Change,
    script: &mut Option<(rhai::Engine, crate::script::Vars)>,
) -> Result<(Table, usize), Refusal> {
    let mut hits = |rows: &Rows| {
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
            let mut next = t.clone();
            for c in row.keys() {
                if !next.columns.contains(c) {
                    next.columns.push(c.clone());
                }
            }
            next.rows.push(row);
            Ok((next, 1))
        }
        Change::Set { cells, rows } => {
            let hits = hits(&rows)?;
            let mut next = t.clone();
            for c in cells.keys() {
                if !next.columns.contains(c) {
                    next.columns.push(c.clone());
                }
            }
            let mut n = 0;
            for (row, _) in next.rows.iter_mut().zip(&hits).filter(|(_, hit)| **hit) {
                n += 1;
                for (c, v) in &cells {
                    row.insert(c.clone(), v.clone());
                }
            }
            Ok((next, n))
        }
        Change::Remove(rows) => {
            let hits = hits(&rows)?;
            let mut next = Table::new(t.columns.clone());
            next.rows = t
                .rows
                .iter()
                .zip(&hits)
                .filter(|(_, hit)| !**hit)
                .map(|(r, _)| r.clone())
                .collect();
            let n = t.rows.len() - next.rows.len();
            Ok((next, n))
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

fn parts(ty: &str, cfg: &Map) -> Option<Result<Parts, ConfigError>> {
    let kind = Kind::from_name(ty)?;
    Some((|| {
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
                    cells =
                        map_of(&mut r, "cells")?.ok_or_else(|| ConfigError::required("cells"))?;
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
    })())
}

/// Ports and config check of a table editor; `None`: `ty` is none.
pub(crate) fn ports_of(ty: &str, cfg: &Map) -> Option<Result<Ports, ConfigError>> {
    use PortType::*;
    Some(parts(ty, cfg)?.map(|p| {
        let mut inputs: Vec<(String, PortType)> = vec![("trigger".into(), Any)];
        match p.kind {
            Kind::AddRow => inputs.push(("in.row".into(), Map)),
            Kind::EditRows | Kind::RemoveRows => inputs.push(("in.match".into(), Any)),
        }
        inputs.push(("in.enabled".into(), Bool));
        inputs.extend(p.cells.keys().map(|c| (format!("{CELL_PORT}{c}"), Any)));
        inputs.extend((0..p.conds).map(|n| (format!("{}{n}", cond::VALUE_PORT), Any)));
        Ports {
            inputs,
            outputs: vec![("ok".into(), Map), ("error".into(), Map)],
            echoes: Vec::new(),
        }
    }))
}

/// Compiler step 6 for a table editor: its `expr` compiles.
pub(crate) fn check_script(ty: &str, cfg: &Map) -> Result<(), ConfigError> {
    match Kind::from_name(ty) {
        Some(Kind::EditRows | Kind::RemoveRows) => {
            Pick::of(cfg, &crate::script::engine())?;
            Ok(())
        }
        _ => Ok(()),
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

/// A table editor of type `ty`; `None`: `ty` is none.
pub(crate) fn build(ty: &str, id: &str, cfg: &Map) -> Option<Result<Box<dyn Node>, ConfigError>> {
    Some(parts(ty, cfg)?.and_then(|p| {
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
            params: crate::catalog::effective_params(ty, cfg),
            rev: 0,
        }) as Box<dyn Node>)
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
            "trigger" => {
                if self.trigger.take(&m) && m.q != Quality::Bad {
                    self.fire(m.epoch, io, out);
                }
            }
            DONE => {
                let Some((v, refused)) = crate::decode::edit_answer(m.v.into_value()) else {
                    return;
                };
                self.event(if refused { "error" } else { "ok" }, v, m.epoch, out);
            }
            "in.enabled" => {
                self.enabled = truthy(&m.v);
                self.set_param("enabled", Value::Bool(self.enabled));
            }
            "in.row" => {
                let v = m.v.into_value();
                self.row = match &v {
                    Value::Map(row) => row.clone(),
                    _ => BTreeMap::new(),
                };
                self.set_param("row", v);
            }
            "in.match" => {
                if let Ok(how) = cond::match_of(Some(&m.v)) {
                    self.how = how;
                    self.set_param("match", Value::from(how.name()));
                }
            }
            p => {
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
