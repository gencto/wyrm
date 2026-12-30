//! The `map` block (ADR 0076 §1, spec 06 0.2.44): placed inside a custom block, it gives the
//! block the row of its instance when a `repeat` runs the block. Its outputs are the row (a
//! map), the row number (`index`, 0-based), the instance's label (the repeat's `key` column)
//! and one output `column.<name>` per name of `columns`. Every table on the repeat's `in` sends
//! them again, so the inner blocks run for every row on every table.
//!
//! Outside a repeat (the block placed directly in a flow, or the node in a flow of its own)
//! there is no row: once at the start every output sends `null`, as a sample of constants
//! (`Msg::constant`), so it gives inputs their value and runs no command.
//!
//! The name: `map` is the owner's name for it. The word is also a port and parameter type of
//! spec 06 (`number`, `bool`, `map`, `any`), but those live in other fields (`port_types`, a
//! parameter's `type`), never in a node's `type`, so the two never meet.

use crate::def::Map;
use crate::family::{Build, Family, NodeFamily, ReadFields, Runs};
use crate::nodes::{only, ConfigError, Io, Msg, Node, Out, PortType, Ports};
use crate::trigger::Fires;
use std::collections::BTreeMap;
use wyrm_core::{Quality, Value};
use wyrm_link_sdk::now_us;

/// The node type.
pub const TYPE: &str = "map";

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
        build(b.cfg)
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

/// The prefix of the output of a named column.
pub const COLUMN: &str = "column.";
/// Names in `columns` at most.
pub const MAX_COLUMNS: usize = 64;
/// The internal port on which a repeat gives an instance's `map` nodes their row.
pub(crate) const ROW_PORT: &str = "__row";
/// The internal port of the `null` sent at the start outside a repeat.
const START_PORT: &str = "__start";

wyrm_core::name_enum! {
    /// The fixed outputs of `map`.
    pub enum MapOutput as "map output" {
        /// The row as a map, `{<column>: <cell>}`.
        Row => "row",
        /// The row number, 0-based (`index` of the table blocks).
        Index => "index",
        /// The instance's label: the cell of the repeat's `key` column, `null` without one.
        Label => "label",
    }
}

wyrm_core::name_enum! {
    /// The parameters of `map`.
    pub enum MapParam as "map parameter" {
        /// The columns that get an output of their own (`column.<name>`).
        Columns => "columns",
    }
}

/// Ports and config check: no input; `row`, `index`, `label` and `column.<name>`.
fn ports(cfg: &Map) -> Result<Ports, ConfigError> {
    only(cfg, MapParam::NAMES)?;
    let mut p = fixed_ports();
    p.outputs.extend(
        super::decode::map_columns(cfg)?
            .into_iter()
            .map(|c| (format!("{COLUMN}{c}"), PortType::Any)),
    );
    Ok(p)
}

/// The ports no config changes ([`crate::nodes::fixed_ports`]); the outputs `column.<name>` come
/// after them.
fn fixed_ports() -> Ports {
    Ports::new(
        &[],
        &[
            (MapOutput::Row.name(), PortType::Map),
            (MapOutput::Index.name(), PortType::Number),
            (MapOutput::Label.name(), PortType::Any),
        ],
    )
}

/// A node of `map` (config checked by [`ports`]).
fn build(cfg: &Map) -> Result<Box<dyn Node>, ConfigError> {
    ports(cfg)?;
    Ok(Box::new(MapNode {
        columns: super::decode::map_columns(cfg)?,
        repeated: false,
    }))
}

/// What a repeat gives an instance's `map` nodes for one row: `{row, index, label}`.
pub(crate) fn row_value(row: &BTreeMap<String, Value>, index: u64, label: Option<&str>) -> Value {
    Value::Map(BTreeMap::from([
        (MapOutput::Row.name().to_owned(), Value::Map(row.clone())),
        (MapOutput::Index.name().to_owned(), Value::UInt(index)),
        (
            MapOutput::Label.name().to_owned(),
            label.map_or(Value::Null, Value::from),
        ),
    ]))
}

struct MapNode {
    columns: Vec<String>,
    /// Inside an instance of a repeat: the row comes from the repeat, no `null` at the start.
    repeated: bool,
}

impl MapNode {
    /// Every output: `row`, `index` and `label` from `v` (a [`row_value`], or `null`), each
    /// column from the row; every sample with `cause`'s marks.
    fn send(&self, v: &Value, cause: &Msg, out: &mut Out) {
        let field = |k: MapOutput| match v {
            Value::Map(m) => m.get(k.name()).cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        };
        let row = field(MapOutput::Row);
        let like = |v: Value| {
            let mut m = Msg::new(v, cause.q, cause.t);
            m.start = cause.start;
            m.constant = cause.constant;
            m.epoch = cause.epoch;
            m
        };
        for c in &self.columns {
            let cell = match &row {
                Value::Map(r) => r.get(c).cloned().unwrap_or(Value::Null),
                _ => Value::Null,
            };
            out.emit(format!("{COLUMN}{c}"), like(cell));
        }
        out.emit(MapOutput::Index.name(), like(field(MapOutput::Index)));
        out.emit(MapOutput::Label.name(), like(field(MapOutput::Label)));
        out.emit(MapOutput::Row.name(), like(row));
    }
}

impl Node for MapNode {
    fn in_repeat(&mut self) {
        self.repeated = true;
    }

    fn start(&mut self, io: &Io) {
        if !self.repeated {
            (io.inject)(
                START_PORT,
                Msg::new(Value::Null, Quality::Good, now_us())
                    .at_start()
                    .of_constants(),
            );
        }
    }

    fn input(&mut self, port: &str, m: Msg, _io: &Io, out: &mut Out) {
        match port {
            ROW_PORT if self.repeated => self.send(m.v.get(), &m, out),
            START_PORT => self.send(&Value::Null, &m, out),
            _ => {}
        }
    }
}
