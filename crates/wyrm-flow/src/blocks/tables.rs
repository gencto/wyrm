//! Table blocks of the third set (ADR 0044 §2): parsers and writers, column mapping, sort,
//! filter, group by, join, append, page, rollup, aggregate, selections and pure row
//! transforms. Every block takes a table (or a list of maps) and gives a table within
//! [`table`]'s bounds; a larger result is `null` with quality `bad`.
//!
//! ADR 0077: the blocks that edit a table (`table_add_row`, `table_edit_rows`,
//! `table_remove_rows`) are trigger blocks of [`crate::edits`], not transforms; `table_filter`
//! picks rows by conditions ([`cond`]) or by a script ([`Pick`]); a block that names a column
//! the table lacks says so on `error`.

use super::cond::{self, CondError, Conds, Match};
use super::table::{Table, MAX_COLUMNS, MAX_NAME, MAX_ROWS};
use super::{bounded_text, num, param, s, text, truth, Outs, Shape, View, MAX_TEXT, N};
use crate::nodes::PortType::{self, *};
use crate::script;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::time::Duration;
use wyrm_core::decode::{item, list, Record};
use wyrm_core::Value;

/// The longest CSV or JSON text a table block reads or writes, bytes.
pub const MAX_TEXT_TABLE: usize = 512 * 1024;
/// The longest field of a CSV text, bytes: a longer one refuses the text.
pub const MAX_FIELD: usize = 64 * 1024;

/// The longest time the per-row scripts of one table may take together (spec 06): CPU time
/// of the thread that runs them, so a thread the host keeps off its core loses no table.
const SCRIPT_BUDGET: Duration = Duration::from_millis(100);

wyrm_core::name_enum! {
    /// A table block, by its type name.
    pub(super) enum Op as "table block" without codec {
        FromCsv => "table_from_csv",
        ToCsv => "table_to_csv",
        FromJson => "table_from_json",
        ToJson => "table_to_json",
        MapColumns => "table_map_columns",
        Sort => "table_sort",
        Filter => "table_filter",
        GroupBy => "table_group_by",
        Join => "table_join",
        Append => "table_append",
        Page => "table_page",
        Rollup => "table_rollup",
        Aggregate => "table_aggregate",
        SelectRows => "table_select_rows",
        SelectColumns => "table_select_columns",
        Columns => "table_columns",
        RowCells => "table_row_cells",
        Transpose => "table_transpose",
        FromMap => "table_from_map",
    }
}

wyrm_core::name_enum! {
    /// The methods of `table_aggregate`, `table_group_by` and `table_rollup`.
    pub enum Method as "method" without codec {
        First => "first",
        Last => "last",
        Count => "count",
        Sum => "sum",
        Average => "average",
        Min => "min",
        Max => "max",
        Median => "median",
        Mode => "mode",
        StdDeviation => "std_deviation",
        Variance => "variance",
        Concat => "concat",
        ConcatUnique => "concat_unique",
    }
}

wyrm_core::name_enum! {
    /// `join` of `table_join`: which rows the joined table has.
    pub enum Join as "join" without codec {
        /// Every left row.
        Left => "left",
        /// Every right row.
        Right => "right",
        /// The rows both tables have.
        Inner => "inner",
        /// Every row of both.
        Full => "full",
        /// The left rows the right table lacks.
        Exclude => "exclude",
    }
}

wyrm_core::name_enum! {
    /// `method` of `table_sort`: what a cell is ordered as.
    pub enum SortMethod as "method" without codec {
        Number => "number",
        /// By code.
        String => "string",
        /// `a2` before `a10`, no case.
        Natural => "natural",
    }
}

wyrm_core::name_enum! {
    /// `order` of `table_sort`.
    pub enum Order as "order" without codec {
        Ascending => "ascending",
        Descending => "descending",
    }
}

wyrm_core::name_enum! {
    /// `mode` of `table_filter`: the rows that pass stay on `out`, or leave it.
    pub enum Mode as "mode" without codec {
        Keep => "keep",
        Remove => "remove",
    }
}

wyrm_core::name_enum! {
    /// The table inputs of `table_join`.
    pub enum Side as "side" without codec {
        Left => "left",
        Right => "right",
    }
}

wyrm_core::name_enum! {
    /// The outputs of a block that may name a column the table lacks.
    pub enum Checked as "output" without codec {
        Out => "out",
        Error => "error",
    }
}

wyrm_core::name_enum! {
    /// The fixed inputs of `table_filter`.
    pub enum FilterIn as "filter input" without codec {
        In => "in",
        Match => "in.match",
        Mode => "in.mode",
    }
}

wyrm_core::name_enum! {
    /// The outputs of `table_filter`.
    pub enum FilterOut as "filter output" without codec {
        Out => "out",
        Rest => "rest",
        Count => "count",
        Total => "total",
        Error => "error",
    }
}

wyrm_core::name_enum! {
    /// The fixed inputs of `table_page`: the table, and the triggers that move the page.
    pub enum PageIn as "page input" without codec {
        In => "in",
        Next => "next",
        Previous => "previous",
        First => "first",
        Last => "last",
    }
}

wyrm_core::name_enum! {
    /// The variables of a per-row script, in the order they are declared.
    pub(super) enum RowVar as "row variable" without codec {
        Row => "row",
        Index => "index",
    }
}

wyrm_core::name_enum! {
    /// The fixed inputs of `table_join`.
    pub enum JoinIn as "join input" without codec {
        Left => "left",
        Right => "right",
        LeftColumn => "in.left_column",
        RightColumn => "in.right_column",
        Join => "in.join",
    }
}

wyrm_core::name_enum! {
    /// Intervals an editor offers for `table_rollup.interval` (any `<n><unit>` is taken).
    pub enum Usual as "interval" without codec {
        Minute => "1m",
        FiveMinutes => "5m",
        Quarter => "15m",
        Hour => "1h",
        Day => "1d",
        Week => "1w",
        Month => "1M",
        Year => "1y",
    }
}

fn shape_of(
    inputs: &'static [&'static str],
    params: Vec<super::Param>,
    outputs: &'static [(&'static str, PortType)],
) -> Shape {
    Shape {
        inputs,
        params,
        items: false,
        outputs,
    }
}

const OUT: &[(&str, PortType)] = &[("out", Any)];
/// A block that may name a column the table lacks: `error` says which ([`Checked`]).
fn out_error() -> &'static [(&'static str, PortType)] {
    &[("out", Any), ("error", Any)]
}

pub(super) fn shape(op: Op) -> Shape {
    let b = |n, d| param(n, Value::Bool(d), true);
    match op {
        Op::FromCsv => shape_of(
            &["in"],
            vec![b("with_header", true), param("delimiter", s(","), true)],
            &[("out", Any), ("parse_error", Bool)],
        ),
        Op::ToCsv => shape_of(
            &["in"],
            vec![b("with_header", true), param("delimiter", s(","), true)],
            OUT,
        ),
        Op::FromJson => shape_of(
            &["in"],
            vec![param("selector", s(""), true)],
            &[("out", Any), ("parse_error", Bool)],
        ),
        Op::ToJson => shape_of(&["in"], vec![b("pretty", false)], OUT),
        Op::MapColumns => shape_of(
            &["in"],
            vec![
                b("retain_columns", false),
                param("mapping", Value::Null, false),
            ],
            &[("out", Any), ("error", Any)],
        ),
        Op::Sort => shape_of(
            &["in"],
            vec![
                param("column", s(""), true),
                param("method", s("number"), true),
                param("order", s("ascending"), true),
            ],
            out_error(),
        ),
        Op::Filter => shape_of(
            &["in"],
            vec![
                param("conditions", Value::Null, false),
                param("match", s("all"), true),
                param("mode", s("keep"), true),
                param("expr", Value::Null, false),
            ],
            &[
                ("out", Any),
                ("rest", Any),
                ("count", Number),
                ("total", Number),
                ("error", Any),
            ],
        ),
        Op::GroupBy => shape_of(
            &["in"],
            vec![
                param("column", s(""), true),
                b("include_blank", false),
                b("nested", false),
                param("aggregates", Value::Null, false),
            ],
            out_error(),
        ),
        Op::Join => shape_of(
            Side::NAMES,
            vec![
                param("left_column", s(""), true),
                param("right_column", Value::Null, true),
                param("join", s("left"), true),
                param("rename", Value::Null, false),
            ],
            out_error(),
        ),
        // the tables are the variable inputs, in their order
        Op::Append => Shape {
            inputs: &[],
            params: vec![],
            items: true,
            outputs: OUT,
        },
        Op::Page => shape_of(
            PageIn::NAMES,
            vec![
                param("page_size", Value::Int(10), true),
                param("page", Value::Int(0), true),
            ],
            &[
                ("out", Any),
                ("current_page", Number),
                ("total_pages", Number),
            ],
        ),
        Op::Rollup => shape_of(
            &["in"],
            vec![
                param("time_column", s("t"), true),
                param("interval", s("1h"), true),
                b("round_time", true),
                param("method", s("average"), true),
                param("aggregates", Value::Null, false),
                param("week_start", s("monday"), true),
                param("time_zone", s("UTC"), true),
            ],
            OUT,
        ),
        Op::Aggregate => shape_of(
            &["in"],
            vec![
                param("column", s(""), true),
                param("method", s("first"), true),
            ],
            out_error(),
        ),
        Op::SelectRows => shape_of(&["in"], vec![param("indexes", s("0"), true)], OUT),
        Op::SelectColumns => shape_of(&["in"], vec![param("columns", s(""), true)], OUT),
        Op::Columns => shape_of(&["in"], vec![], OUT),
        Op::RowCells => shape_of(
            &["in"],
            vec![param("row", Value::Int(0), true)],
            &[("out", Map), ("count", Number)],
        ),
        Op::Transpose => shape_of(
            &["in"],
            vec![
                param("header_column", s(""), true),
                b("include_headers", false),
                param("header_prefix", s("c"), true),
                param("ignore_columns", s(""), true),
            ],
            OUT,
        ),
        Op::FromMap => shape_of(&["in"], vec![], OUT),
    }
}

/// The compiled per-row scripts of a block: `table_filter` (its [`Pick`]),
/// `table_map_columns` (each computed mapping); and what `table_join` renames.
pub(super) struct Scripts {
    engine: rhai::Engine,
    /// `table_filter`: the rows it means.
    pick: Pick,
    /// `table_join`: `rename` as (from, to).
    rename: Vec<(String, String)>,
    columns: Vec<(String, From)>,
    /// The variables of every script of the block (`row`, `index`), used again for each row
    /// and each table.
    vars: script::Vars,
}

/// Where a mapped column comes from.
enum From {
    Column(String),
    Expr(rhai::AST, char),
    Nothing,
}

/// Why the config of a table block was refused (`mapping`, `aggregates`, `expr`).
#[derive(Debug, thiserror::Error)]
pub enum TableConfigError {
    #[error("mapping: a list of {{name, from}}")]
    MappingList,
    #[error("mapping: at most {}", MAX_COLUMNS)]
    MappingMany,
    #[error("mapping: each item is {{name, from}} with texts")]
    MappingTexts,
    #[error("mapping: each item is {{name, from}}")]
    MappingItem,
    /// The script of a computed column does not compile; holds the column.
    #[error("mapping.{name}: {source}")]
    Mapping {
        name: String,
        #[source]
        source: script::CompileError,
    },
    #[error("aggregates: a list of {{column, method, as}}")]
    AggregatesList,
    #[error("aggregates: at most {}", MAX_COLUMNS)]
    AggregatesMany,
    #[error("aggregates: each item is {{column, method, as}}")]
    AggregatesItem,
    #[error("aggregates: column required")]
    NoColumn,
    #[error("aggregates: method one of {:?}", Method::NAMES)]
    Method,
    #[error("expr: a rhai expression over row and index")]
    ExprNotText,
    #[error("expr: {0}")]
    Expr(#[source] script::CompileError),
    #[error(transparent)]
    Conditions(#[from] CondError),
    #[error("{field}: one of {names:?}")]
    OneOf {
        field: &'static str,
        names: &'static [&'static str],
    },
    #[error("rename: a list of {{from, to}} with texts")]
    Rename,
    #[error("rename: at most {}", MAX_COLUMNS)]
    RenameMany,
    /// A field refused by its typed decoder where no variant above says it.
    #[error(transparent)]
    Field(wyrm_core::decode::DecodeError),
}

impl TableConfigError {
    /// `wrong` for a value of another type ([`crate::decode::wrong_type`]); any other fault
    /// of the decoder as it is.
    fn typed(e: wyrm_core::decode::DecodeError, wrong: Self) -> Self {
        if crate::decode::wrong_type(&e) {
            wrong
        } else {
            Self::Field(e)
        }
    }
}

/// Which rows of a table a block means (ADR 0077 §3): by the per-row script `expr` when the
/// config has one (the advanced form: it wins), else by `conditions`; neither means every row.
#[derive(Default)]
pub(crate) struct Pick {
    expr: Option<rhai::AST>,
    pub(crate) conds: Conds,
}

impl Pick {
    /// `expr` and `conditions` of a config, checked.
    pub(crate) fn of(
        cfg: &crate::def::Map,
        engine: &rhai::Engine,
    ) -> Result<Self, TableConfigError> {
        let mut r = Record::of(cfg.clone());
        let conds = Conds::of(r.present("conditions"))?;
        let src = match r.present("expr") {
            None | Some(Value::Null) => None,
            Some(x) => Some(
                item::<String>("expr", x)
                    .map_err(|e| TableConfigError::typed(e, TableConfigError::ExprNotText))?,
            ),
        };
        let expr = match src.filter(|s| !s.trim().is_empty()) {
            Some(src) => {
                Some(script::compile(engine, &src, RowVar::NAMES).map_err(TableConfigError::Expr)?)
            }
            None => None,
        };
        Ok(Self { expr, conds })
    }

    /// Whether each row of `t` is meant. `value_of(n)`: the value of condition `n` now.
    pub(crate) fn hits(
        &self,
        engine: &rhai::Engine,
        vars: &mut script::Vars,
        t: &Table,
        how: Match,
        value_of: impl Fn(usize) -> Value,
    ) -> Result<Vec<bool>, RowError> {
        if let Some(ast) = &self.expr {
            return per_row(engine, vars, ast, t, |_, x| truth(&x, false));
        }
        if let Some(c) = self.conds.missing(&t.columns) {
            return Err(RowError::NoColumn(c.to_owned()));
        }
        let test = cond::Test::new(&self.conds, how, value_of)?;
        Ok(t.rows.iter().map(|r| test.passes(r)).collect())
    }
}

/// The variables of a per-row script, for a block that runs a [`Pick`].
pub(crate) fn row_vars() -> script::Vars {
    script::Vars::new(RowVar::NAMES)
}

/// What a block says on `error` about a column the table lacks.
pub(crate) fn no_column(c: &str) -> String {
    RowError::NoColumn(c.to_owned()).to_string()
}

/// Why the rows of a table gave no result: what the block sends on `error`.
#[derive(Debug, thiserror::Error)]
pub(crate) enum RowError {
    /// The table has no column of this name.
    #[error("no column {0}")]
    NoColumn(String),
    /// A condition's value from its port is past a bound.
    #[error(transparent)]
    Operand(#[from] CondError),
    #[error(
        "the scripts took longer than {} ms for the table",
        SCRIPT_BUDGET.as_millis()
    )]
    Budget,
    /// The script failed at this row.
    #[error("row {row}: {source}")]
    Script {
        row: usize,
        #[source]
        source: script::EvalError,
    },
}

/// `mapping` of `table_map_columns`: `[{name, from}, …]`; `from` is a column, or `= expr`
/// (any value), `+ expr` (a number), `& expr` (a bool).
fn mapping(v: Option<&Value>) -> Result<Vec<(String, String)>, TableConfigError> {
    let Some(v) = v.filter(|v| **v != Value::Null) else {
        return Ok(Vec::new());
    };
    let items = list("mapping", v.clone(), |_, m| Ok(m))
        .map_err(|e| TableConfigError::typed(e, TableConfigError::MappingList))?;
    if items.len() > MAX_COLUMNS {
        return Err(TableConfigError::MappingMany);
    }
    items
        .into_iter()
        .map(|m| {
            let mut r = Record::new(m)
                .map_err(|e| TableConfigError::typed(e, TableConfigError::MappingItem))?;
            match (r.opt::<String>("name"), r.opt::<String>("from")) {
                (Ok(Some(n)), Ok(Some(f))) if !n.is_empty() && n.len() <= MAX_NAME => Ok((n, f)),
                _ => Err(TableConfigError::MappingTexts),
            }
        })
        .collect()
}

/// `aggregates` of `table_group_by` and `table_rollup`: `[{column, method, as}, …]`.
fn aggregates(v: Option<&Value>) -> Result<Vec<(String, Method, String)>, TableConfigError> {
    let Some(v) = v.filter(|v| **v != Value::Null) else {
        return Ok(Vec::new());
    };
    let items = list("aggregates", v.clone(), |_, m| Ok(m))
        .map_err(|e| TableConfigError::typed(e, TableConfigError::AggregatesList))?;
    if items.len() > MAX_COLUMNS {
        return Err(TableConfigError::AggregatesMany);
    }
    items
        .into_iter()
        .map(|m| {
            let mut r = Record::new(m)
                .map_err(|e| TableConfigError::typed(e, TableConfigError::AggregatesItem))?;
            // a field of another type counts as absent
            let mut t = |k: &str| r.opt::<String>(k).ok().flatten();
            let column = t("column")
                .filter(|c| !c.is_empty())
                .ok_or(TableConfigError::NoColumn)?;
            let method = match t("method") {
                None => Method::First,
                Some(m) => Method::from_name(&m).ok_or(TableConfigError::Method)?,
            };
            let name = t("as")
                .filter(|a| !a.is_empty())
                .unwrap_or_else(|| column.clone());
            Ok((column, method, name))
        })
        .collect()
}

/// A config's choice `field`, when it is there: one of `names`.
fn one_of(
    r: &mut Record,
    field: &'static str,
    names: &'static [&'static str],
) -> Result<(), TableConfigError> {
    match r.present(field) {
        None | Some(Value::Null) => Ok(()),
        Some(Value::Str(s)) if names.contains(&s.as_str()) => Ok(()),
        Some(_) => Err(TableConfigError::OneOf { field, names }),
    }
}

/// `rename` of `table_join`: `[{from, to}, …]`, right columns under other names.
fn rename(v: Option<&Value>) -> Result<Vec<(String, String)>, TableConfigError> {
    let Some(v) = v.filter(|v| **v != Value::Null) else {
        return Ok(Vec::new());
    };
    let items = list("rename", v.clone(), |_, m| Ok(m))
        .map_err(|e| TableConfigError::typed(e, TableConfigError::Rename))?;
    if items.len() > MAX_COLUMNS {
        return Err(TableConfigError::RenameMany);
    }
    items
        .into_iter()
        .map(|m| {
            let mut r =
                Record::new(m).map_err(|e| TableConfigError::typed(e, TableConfigError::Rename))?;
            match (r.opt::<String>("from"), r.opt::<String>("to")) {
                (Ok(Some(f)), Ok(Some(t)))
                    if !f.is_empty() && !t.is_empty() && t.len() <= MAX_NAME =>
                {
                    Ok((f, t))
                }
                _ => Err(TableConfigError::Rename),
            }
        })
        .collect()
}

/// The config check and the scripts of a table block.
pub(super) fn scripts(op: Op, cfg: &crate::def::Map) -> Result<Option<Scripts>, TableConfigError> {
    let mut r = Record::of(cfg.clone());
    match op {
        Op::GroupBy | Op::Rollup => {
            aggregates(r.present("aggregates").as_ref())?;
            Ok(None)
        }
        Op::Filter => {
            one_of(&mut r, "match", Match::NAMES)?;
            one_of(&mut r, "mode", Mode::NAMES)?;
            let engine = script::engine();
            let pick = Pick::of(cfg, &engine)?;
            Ok(Some(Scripts {
                engine,
                pick,
                rename: Vec::new(),
                columns: Vec::new(),
                vars: script::Vars::new(RowVar::NAMES),
            }))
        }
        Op::Join => {
            one_of(&mut r, "join", Join::NAMES)?;
            Ok(Some(Scripts {
                engine: script::engine(),
                pick: Pick::default(),
                rename: rename(r.present("rename").as_ref())?,
                columns: Vec::new(),
                vars: script::Vars::new(RowVar::NAMES),
            }))
        }
        Op::MapColumns => {
            let engine = script::engine();
            let mut columns = Vec::new();
            for (name, from) in mapping(r.present("mapping").as_ref())? {
                let f = from.trim_start();
                let src = match f.chars().next() {
                    Some(c @ ('=' | '+' | '&')) => Some((c, f[1..].to_owned())),
                    _ => None,
                };
                let how = match src {
                    Some((c, e)) => match script::compile(&engine, &e, RowVar::NAMES) {
                        Ok(ast) => From::Expr(ast, c),
                        Err(source) => return Err(TableConfigError::Mapping { name, source }),
                    },
                    None if f.is_empty() => From::Nothing,
                    None => From::Column(from.clone()),
                };
                columns.push((name, how));
            }
            Ok(Some(Scripts {
                engine,
                pick: Pick::default(),
                rename: Vec::new(),
                columns,
                vars: script::Vars::new(RowVar::NAMES),
            }))
        }
        _ => Ok(None),
    }
}

/// A table result as outputs: `null` and `bad` past a bound.
fn table_out(t: Table) -> (Value, bool) {
    match t.into_value() {
        Some(v) => (v, false),
        None => (Value::Null, true),
    }
}

fn input_table(v: &View) -> Option<Table> {
    Table::from_value(v.inv)
}

fn ptext(v: &View, n: &str) -> String {
    match v.p(n) {
        Value::Str(s) => s.clone(),
        Value::Null => String::new(),
        x => text(x),
    }
}

/// A list parameter as names: a list of texts, or one text with commas.
fn name_list(v: &Value) -> Vec<String> {
    // at most a few times the columns a table may have
    const MAX_NAMES: usize = 4 * MAX_COLUMNS;
    match v {
        Value::Array(a) => a.iter().take(MAX_NAMES).map(text).collect(),
        Value::Str(s) if !s.trim().is_empty() => s
            .split(',')
            .take(MAX_NAMES)
            .map(|x| x.trim().to_owned())
            .collect(),
        _ => Vec::new(),
    }
}

/// A cell a script gave, as a value: a float that is not finite is `null`.
fn clean(v: Value) -> Value {
    match v {
        Value::Float(x) if !x.is_finite() => Value::Null,
        v => v,
    }
}

/// Run `ast` on each row; `None` and the reason when a script fails or the table's budget ends.
/// The rows of one table share `state`; it starts empty and nothing of it stays after.
fn per_row<T>(
    engine: &rhai::Engine,
    vars: &mut script::Vars,
    ast: &rhai::AST,
    t: &Table,
    each: impl FnMut(usize, Value) -> T,
) -> Result<Vec<T>, RowError> {
    vars.clear_state();
    let out = rows(engine, vars, ast, t, each);
    vars.clear_state();
    out
}

fn rows<T>(
    engine: &rhai::Engine,
    vars: &mut script::Vars,
    ast: &rhai::AST,
    t: &Table,
    mut each: impl FnMut(usize, Value) -> T,
) -> Result<Vec<T>, RowError> {
    // one thread runs every row: the budget is read on the thread that started it
    let budget = crate::cpu_clock::Budget::start(SCRIPT_BUDGET);
    let mut out = Vec::with_capacity(t.rows.len());
    for (i, r) in t.rows.iter().enumerate() {
        if budget.spent() {
            return Err(RowError::Budget);
        }
        // the row straight into the map the row before left there: no copy of the row, and
        // for rows of the same columns no new map
        for (place, name) in RowVar::ALL.iter().enumerate() {
            let Some(var) = vars.var(place) else {
                continue;
            };
            match name {
                RowVar::Row => script::set_map(
                    var,
                    r.keys().map(String::as_str),
                    r.values().map(script::to_dynamic),
                ),
                RowVar::Index => *var = rhai::Dynamic::from_int(i as i64),
            }
        }
        let d = script::eval(engine, ast, vars)
            .map_err(|source| RowError::Script { row: i, source })?;
        out.push(each(i, clean(script::from_dynamic(&d))));
    }
    Ok(out)
}

/// A table block's one output `out`.
fn one((val, bad): (Value, bool)) -> Outs {
    vec![("out", val, bad)]
}

/// `out` is `null`.
fn nul() -> Outs {
    vec![("out", Value::Null, false)]
}

pub(super) fn calc(op: Op, v: &View, sc: Option<&mut Scripts>) -> Outs {
    match op {
        Op::FromCsv => from_csv(v),
        Op::ToCsv => to_csv(v),
        Op::FromJson => from_json(v),
        Op::ToJson => to_json(v),
        Op::MapColumns => map_columns(v, sc),
        Op::Sort => sort_rows(v),
        Op::Filter => filter_rows(v, sc),
        Op::GroupBy => group_by(v),
        Op::Join => join_tables(v, sc),
        Op::Append => append_tables(v),
        Op::Page => nul(), // `blocks.rs` pages: it keeps the page
        Op::Rollup => {
            let Some(t) = input_table(v) else {
                return nul();
            };
            match rollup(&t, v) {
                Some(t) => one(table_out(t)),
                None => nul(),
            }
        }
        Op::Aggregate => aggregate_column(v),
        Op::SelectRows => select_rows(v),
        Op::SelectColumns => select_columns(v),
        Op::Columns => column_list(v),
        Op::RowCells => row_cells(v),
        Op::Transpose => {
            let Some(t) = input_table(v) else {
                return nul();
            };
            one(table_out(transpose(&t, v)))
        }
        Op::FromMap => from_map(v),
    }
}

/// `table_from_csv`: the table a CSV text holds, and whether it did not parse.
fn from_csv(v: &View) -> Outs {
    let delim = ptext(v, "delimiter").chars().next().unwrap_or(',');
    match v.inv {
        Value::Str(s) if s.len() <= MAX_TEXT_TABLE => {
            match parse_csv(s, delim, truth(v.p("with_header"), true)) {
                Some(t) => {
                    let (val, bad) = table_out(t);
                    vec![
                        ("out", val, bad),
                        ("parse_error", Value::Bool(false), false),
                    ]
                }
                None => vec![
                    ("out", Value::Null, false),
                    ("parse_error", Value::Bool(true), false),
                ],
            }
        }
        _ => vec![
            ("out", Value::Null, false),
            ("parse_error", Value::Bool(true), false),
        ],
    }
}

/// `table_to_csv`: the table as CSV text.
fn to_csv(v: &View) -> Outs {
    match input_table(v) {
        None => nul(),
        Some(t) => {
            let delim = ptext(v, "delimiter").chars().next().unwrap_or(',');
            let csv = write_csv(&t, delim, truth(v.p("with_header"), true));
            one(if csv.len() > MAX_TEXT_TABLE {
                (Value::Null, true)
            } else {
                (Value::Str(csv), false)
            })
        }
    }
}

/// `table_from_json`: the table at `selector` in a JSON text or value, and whether it did not parse.
fn from_json(v: &View) -> Outs {
    let parsed = match v.inv {
        Value::Str(s) => super::text::parse_json(s).ok(),
        Value::Null => None,
        x => Some(x.clone()),
    };
    let Some(j) = parsed else {
        return vec![
            ("out", Value::Null, false),
            ("parse_error", Value::Bool(true), false),
        ];
    };
    let at = select(&j, &ptext(v, "selector"));
    let t = match at {
        Some(Value::Map(m)) if m.contains_key("rows") => {
            Table::from_value(at.unwrap_or(&Value::Null))
        }
        Some(Value::Array(a)) => Some(flatten(a)),
        Some(m @ Value::Map(_)) => Some(flatten(std::slice::from_ref(m))),
        _ => None,
    };
    match t {
        Some(t) => {
            let (val, bad) = table_out(t);
            vec![
                ("out", val, bad),
                ("parse_error", Value::Bool(false), false),
            ]
        }
        None => vec![
            ("out", Value::Null, false),
            ("parse_error", Value::Bool(at.is_none()), false),
        ],
    }
}

/// `table_to_json`: the rows as a JSON text.
fn to_json(v: &View) -> Outs {
    match input_table(v) {
        None => nul(),
        Some(t) => {
            let rows = Value::Array(t.rows.iter().map(|r| Value::Map(r.clone())).collect());
            let s = super::text::stringify(&rows, truth(v.p("pretty"), false));
            one(s
                .filter(|s| s.len() <= MAX_TEXT_TABLE)
                .map_or((Value::Null, true), |s| (Value::Str(s), false)))
        }
    }
}

/// `table_map_columns`: each column of `mapping` from a column, a per-row script or nothing.
fn map_columns(v: &View, sc: Option<&mut Scripts>) -> Outs {
    let (Some(t), Some(sc)) = (input_table(v), sc) else {
        return vec![("out", Value::Null, false), ("error", Value::Null, false)];
    };
    let mut cols: Vec<String> = if truth(v.p("retain_columns"), false) {
        t.columns.clone()
    } else {
        Vec::new()
    };
    let mut out = Table::new(Vec::new());
    out.rows = if truth(v.p("retain_columns"), false) {
        t.rows.clone()
    } else {
        vec![BTreeMap::new(); t.rows.len()]
    };
    let Scripts {
        engine,
        columns,
        vars,
        ..
    } = sc;
    for (name, how) in columns.iter() {
        let cells: Result<Vec<Value>, RowError> = match how {
            From::Column(c) => Ok(t
                .rows
                .iter()
                .map(|r| r.get(c).cloned().unwrap_or(Value::Null))
                .collect()),
            From::Nothing => Ok(vec![Value::Null; t.rows.len()]),
            From::Expr(ast, kind) => per_row(engine, vars, ast, &t, |_, x| match kind {
                '+' => num(&x).map_or(Value::Null, N::value),
                '&' => Value::Bool(truth(&x, false)),
                _ => x,
            }),
        };
        match cells {
            Ok(cells) => {
                for (r, c) in out.rows.iter_mut().zip(cells) {
                    r.insert(name.clone(), c);
                }
            }
            Err(e) => {
                return vec![
                    ("out", Value::Null, false),
                    ("error", Value::Str(e.to_string()), false),
                ]
            }
        }
        if !cols.contains(name) {
            cols.push(name.clone());
        }
    }
    out.columns = cols;
    let (val, bad) = table_out(out);
    vec![("out", val, bad), ("error", Value::Null, false)]
}

/// `table_sort`: the rows in the order of `column`.
fn sort_rows(v: &View) -> Outs {
    let Some(mut t) = input_table(v) else {
        return waiting();
    };
    let col = ptext(v, "column");
    // a column the table lacks sorts nothing, and `error` says so; no column asks for none
    let error = if col.is_empty() || t.columns.contains(&col) {
        Value::Null
    } else {
        Value::Str(no_column(&col))
    };
    if t.columns.contains(&col) {
        // a name outside the sets (from a port): by number, ascending
        let method = SortMethod::from_name(&ptext(v, "method")).unwrap_or(SortMethod::Number);
        let desc = Order::from_name(&ptext(v, "order")) == Some(Order::Descending);
        // each row's key once, then a stable sort of the rows by it: a comparison of the
        // cells themselves looked both up by name and, by text, wrote both out each time
        // (10 000 rows: about 130 000 comparisons; docs/backlog.md §14)
        // (small pairs sorted, the place breaking ties as a stable sort would; then the rows
        // taken in that order)
        let mut keyed: Vec<(SortKey, usize)> = t
            .rows
            .iter()
            .map(|r| sort_key(r.get(&col).unwrap_or(&Value::Null), method))
            .zip(0..)
            .collect();
        let natural = method == SortMethod::Natural;
        keyed.sort_unstable_by(|a, b| key_order(&a.0, &b.0, natural, desc).then(a.1.cmp(&b.1)));
        let mut rows: Vec<Option<BTreeMap<String, Value>>> =
            std::mem::take(&mut t.rows).into_iter().map(Some).collect();
        t.rows = keyed
            .into_iter()
            .filter_map(|(_, i)| rows.get_mut(i).and_then(Option::take))
            .collect();
    }
    let (val, bad) = table_out(t);
    vec![("out", val, bad), ("error", error, false)]
}

/// `out` is `null` and `error` says why.
fn failed(why: String) -> Outs {
    vec![
        ("out", Value::Null, false),
        ("error", Value::Str(why), false),
    ]
}

/// `out` with no error.
fn done((val, bad): (Value, bool)) -> Outs {
    vec![("out", val, bad), ("error", Value::Null, false)]
}

/// `out` is `null` with no error: the block waits for a table.
fn waiting() -> Outs {
    vec![("out", Value::Null, false), ("error", Value::Null, false)]
}

/// `table_filter`: the rows that pass on `out`, the others on `rest` (`mode: remove` the
/// other way round), with their count and the count of all rows.
fn filter_rows(v: &View, sc: Option<&mut Scripts>) -> Outs {
    let outs = |out: Value, rest: Value, count: Value, total: Value, bad: bool, error: Value| {
        vec![
            ("out", out, bad),
            ("rest", rest, bad),
            ("count", count, false),
            ("total", total, false),
            ("error", error, false),
        ]
    };
    let nothing = |error: Value| {
        outs(
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            false,
            error,
        )
    };
    let (Some(t), Some(sc)) = (input_table(v), sc) else {
        return nothing(Value::Null);
    };
    let Scripts {
        engine, pick, vars, ..
    } = sc;
    let how = match v.p("match") {
        Value::Str(m) => Match::from_name(m).unwrap_or_default(),
        _ => Match::All,
    };
    // a condition's value: the last sample on its port, else its constant
    let value_of = |n: usize| {
        v.ins
            .get(&format!("{}{n}", cond::VALUE_PORT))
            .map(|p| p.get().clone())
            .or_else(|| pick.conds.values.get(n).cloned())
            .unwrap_or(Value::Null)
    };
    match pick.hits(engine, vars, &t, how, value_of) {
        Ok(hits) => {
            let remove = ptext(v, "mode") == "remove";
            let total = t.rows.len();
            // the rows are moved out of the parsed table, not copied
            let Table { columns, rows } = t;
            let (mut kept, mut rest) = (Vec::new(), Vec::new());
            for (r, hit) in rows.into_iter().zip(hits) {
                if hit != remove {
                    kept.push(r);
                } else {
                    rest.push(r);
                }
            }
            let count = kept.len();
            let (out, bad_out) = table_out(Table {
                columns: columns.clone(),
                rows: kept,
            });
            let (rest, bad_rest) = table_out(Table {
                columns,
                rows: rest,
            });
            outs(
                out,
                rest,
                Value::UInt(count as u64),
                Value::UInt(total as u64),
                bad_out || bad_rest,
                Value::Null,
            )
        }
        Err(e) => nothing(Value::Str(e.to_string())),
    }
}

/// `table_group_by`: one row per value of `column`, with its aggregates and its rows.
fn group_by(v: &View) -> Outs {
    let Some(t) = input_table(v) else {
        return waiting();
    };
    let base = ptext(v, "column");
    if !t.columns.contains(&base) {
        return failed(no_column(&base));
    }
    let Ok(aggs) = aggregates(match v.p("aggregates") {
        Value::Null => None,
        x => Some(x),
    }) else {
        return waiting();
    };
    if let Some((c, _, _)) = aggs.iter().find(|(c, _, _)| !t.columns.contains(c)) {
        return failed(no_column(c));
    }
    let blank = truth(v.p("include_blank"), false);
    let mut keys: Vec<String> = Vec::new();
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, r) in t.rows.iter().enumerate() {
        let k = match r.get(&base) {
            None | Some(Value::Null) => String::new(),
            Some(x) => bounded_text(x).unwrap_or_default(),
        };
        if k.is_empty() && !blank {
            continue;
        }
        if !groups.contains_key(&k) {
            keys.push(k.clone());
        }
        groups.entry(k).or_default().push(i);
    }
    let mut cols = vec![base.clone()];
    cols.extend(aggs.iter().map(|(_, _, a)| a.clone()));
    let nested = truth(v.p("nested"), false);
    if nested {
        cols.push("rows".into());
    }
    let mut out = Table::new(cols);
    for k in keys {
        let idx = &groups[&k];
        let mut row = BTreeMap::from([(base.clone(), Value::Str(k))]);
        for (c, m, a) in &aggs {
            let cells: Vec<&Value> = idx.iter().map(|i| t.cell(*i, c)).collect();
            row.insert(a.clone(), aggregate(*m, &cells));
        }
        if nested {
            let sub = Table {
                columns: t.columns.clone(),
                rows: idx.iter().map(|i| t.rows[*i].clone()).collect(),
            };
            row.insert("rows".into(), sub.to_value().unwrap_or(Value::Null));
        }
        out.rows.push(row);
    }
    done(table_out(out))
}

/// `table_join`: `left` joined with `right`.
fn join_tables(v: &View, sc: Option<&mut Scripts>) -> Outs {
    let side = |n: Side| v.ins.get(n.name()).and_then(|t| Table::from_value(t));
    let col = ptext(v, "left_column");
    let rcol = match v.p("right_column") {
        Value::Str(c) if !c.is_empty() => c.clone(),
        _ => col.clone(),
    };
    // a name outside the set (from a port) joins as `full`
    let kind = Join::from_name(&ptext(v, "join")).unwrap_or(Join::Full);
    let rename = sc.map(|s| s.rename.as_slice()).unwrap_or_default();
    match join(
        side(Side::Left),
        side(Side::Right),
        &col,
        &rcol,
        kind,
        rename,
    ) {
        Ok(Some(t)) => done(table_out(t)),
        Ok(None) => waiting(),
        Err(why) => failed(why),
    }
}

/// `table_append`: the rows of each input table one after another, in the order of the
/// inputs; the columns in the order they first appear. An input with no table adds nothing.
fn append_tables(v: &View) -> Outs {
    let mut out: Option<Table> = None;
    for name in v.items {
        let Some(t) = v.ins.get(name).and_then(|t| Table::from_value(t)) else {
            continue;
        };
        match &mut out {
            None => out = Some(t),
            Some(all) => {
                for c in t.columns {
                    if !all.columns.contains(&c) {
                        all.columns.push(c);
                    }
                }
                all.rows.extend(t.rows);
            }
        }
    }
    match out {
        Some(t) => one(table_out(t)),
        None => nul(),
    }
}

/// `table_aggregate`: one aggregate of a column.
fn aggregate_column(v: &View) -> Outs {
    let Some(t) = input_table(v) else {
        return waiting();
    };
    let col = ptext(v, "column");
    if !t.columns.contains(&col) {
        return failed(no_column(&col));
    }
    let Some(m) = Method::from_name(&ptext(v, "method")) else {
        return waiting();
    };
    let cells: Vec<&Value> = (0..t.rows.len()).map(|i| t.cell(i, &col)).collect();
    done((aggregate(m, &cells), false))
}

/// `table_select_rows`: the rows at `indexes`.
fn select_rows(v: &View) -> Outs {
    let Some(t) = input_table(v) else {
        return nul();
    };
    let idx: Vec<usize> = match v.p("indexes") {
        Value::Array(a) => a.iter().filter_map(|x| super::whole(x, MAX_ROWS)).collect(),
        Value::Str(s) => s
            .split(',')
            .filter_map(|x| x.trim().parse::<usize>().ok())
            .collect(),
        x => super::whole(x, MAX_ROWS).into_iter().collect(),
    };
    let rows = idx
        .into_iter()
        .take(MAX_ROWS)
        .filter_map(|i| t.rows.get(i).cloned())
        .collect();
    one(table_out(Table {
        columns: t.columns.clone(),
        rows,
    }))
}

/// `table_select_columns`: the columns `columns` names, in its order.
fn select_columns(v: &View) -> Outs {
    let Some(t) = input_table(v) else {
        return nul();
    };
    let mut cols: Vec<String> = Vec::new();
    for c in name_list(v.p("columns")) {
        if t.columns.contains(&c) && !cols.contains(&c) {
            cols.push(c);
        }
    }
    let rows = t
        .rows
        .iter()
        .map(|r| {
            cols.iter()
                .map(|c| (c.clone(), r.get(c).cloned().unwrap_or(Value::Null)))
                .collect()
        })
        .collect();
    one(table_out(Table {
        columns: cols,
        rows,
    }))
}

/// `table_columns`: the name and the type of each column.
fn column_list(v: &View) -> Outs {
    let Some(t) = input_table(v) else {
        return nul();
    };
    let mut out = Table::new(vec!["name".into(), "type".into()]);
    for c in &t.columns {
        out.rows.push(BTreeMap::from([
            ("name".to_owned(), Value::Str(c.clone())),
            ("type".to_owned(), Value::from(column_type(&t, c))),
        ]));
    }
    one(table_out(out))
}

/// `table_row_cells`: the cells of the row at `row`, and the count of rows.
fn row_cells(v: &View) -> Outs {
    let Some(t) = input_table(v) else {
        return vec![("out", Value::Null, false), ("count", Value::Null, false)];
    };
    let row = super::whole(v.p("row"), MAX_ROWS)
        .and_then(|i| t.rows.get(i))
        .map(|r| {
            Value::Map(
                t.columns
                    .iter()
                    .map(|c| (c.clone(), r.get(c).cloned().unwrap_or(Value::Null)))
                    .collect(),
            )
        })
        .unwrap_or(Value::Null);
    vec![
        ("out", row, false),
        ("count", Value::UInt(t.rows.len() as u64), false),
    ]
}

/// `table_from_map`: a map as a table of one row, or a table value as it is.
fn from_map(v: &View) -> Outs {
    match v.inv {
        Value::Map(m) if !m.contains_key("rows") => {
            let t = Table {
                columns: m.keys().cloned().collect(),
                rows: vec![m.clone()],
            };
            one(table_out(t))
        }
        x => match Table::from_value(x) {
            Some(t) => one(table_out(t)),
            None => nul(),
        },
    }
}

/// The CSV reader: a quoted field is the text between its first and last quote
/// (`""` a quote when it had more than two); every line ended by a newline is a row, an empty
/// one too; the last line without a newline only when it has a field. `None`: no rows.
pub(super) fn parse_csv(s: &str, delim: char, header: bool) -> Option<Table> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut raw = String::new();
    let mut quotes = 0usize;
    let (mut first_q, mut last_q) = (None::<usize>, None::<usize>);
    let end_field = |raw: &mut String,
                     quotes: &mut usize,
                     fq: &mut Option<usize>,
                     lq: &mut Option<usize>,
                     row: &mut Vec<String>| {
        let f = match (*fq, *lq) {
            (Some(a), Some(b)) if *quotes > 0 && b > a => {
                let inner = &raw[a + 1..b];
                if *quotes > 2 {
                    inner.replace("\"\"", "\"")
                } else {
                    inner.to_owned()
                }
            }
            (Some(a), _) if *quotes > 0 => raw[a + 1..].to_owned(),
            _ => std::mem::take(raw),
        };
        raw.clear();
        *quotes = 0;
        *fq = None;
        *lq = None;
        row.push(f);
    };
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        // bounded while it reads: a row of more fields than a table has columns, or a field
        // past 64 KiB, refuses the text (security review 2026-11-11)
        if row.len() > MAX_COLUMNS || raw.len() > MAX_FIELD {
            return None;
        }
        if c == '"' {
            if first_q.is_none() {
                first_q = Some(raw.len());
            }
            last_q = Some(raw.len());
            quotes += 1;
            raw.push(c);
            continue;
        }
        if quotes.is_multiple_of(2) && (c == delim || c == '\n' || c == '\r') {
            end_field(&mut raw, &mut quotes, &mut first_q, &mut last_q, &mut row);
            if c != delim {
                if c == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                rows.push(std::mem::take(&mut row));
                if rows.len() > MAX_ROWS + 1 {
                    return None;
                }
            }
            continue;
        }
        raw.push(c);
    }
    if row.len() > MAX_COLUMNS || raw.len() > MAX_FIELD {
        return None;
    }
    if !raw.is_empty() || quotes > 0 || !row.is_empty() {
        end_field(&mut raw, &mut quotes, &mut first_q, &mut last_q, &mut row);
        if row.len() > 1 || row.first().is_some_and(|f| !f.is_empty()) {
            rows.push(row);
        }
    }
    if rows.is_empty() {
        return None;
    }
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    if width > MAX_COLUMNS {
        return None;
    }
    let (names, body) = if header {
        let mut names = Names::default();
        for (i, n) in rows[0].iter().enumerate() {
            // a name twice keeps both columns: `a`, `a_2`, …
            names.add(if n.is_empty() {
                format!("v{}", i + 1)
            } else {
                n.clone()
            });
        }
        while names.list.len() < width {
            let n = format!("v{}", names.list.len() + 1);
            names.add(n);
        }
        (names.list, &rows[1..])
    } else {
        ((1..=width).map(|i| format!("v{i}")).collect(), &rows[..])
    };
    let mut t = Table::new(names);
    for r in body {
        t.rows.push(
            t.columns
                .iter()
                .zip(r)
                .map(|(c, x)| (c.clone(), Value::Str(x.clone())))
                .collect(),
        );
    }
    Some(t)
}

/// Column names made unique in one pass: a name seen before gets `_2`, `_3`, … from a counter
/// per name, so each name costs one look-up.
#[derive(Default)]
struct Names {
    list: Vec<String>,
    seen: std::collections::HashSet<String>,
    next: std::collections::HashMap<String, usize>,
}

impl Names {
    fn add(&mut self, base: String) -> String {
        let mut n = base.clone();
        if self.seen.contains(&n) {
            let k = self.next.entry(base.clone()).or_insert(2);
            loop {
                n = format!("{base}_{k}");
                *k += 1;
                if !self.seen.contains(&n) {
                    break;
                }
            }
        }
        self.seen.insert(n.clone());
        self.list.push(n.clone());
        n
    }
}

/// CSV with `delim`; a field with a quote, the delimiter or a line break is quoted.
pub(super) fn write_csv(t: &Table, delim: char, header: bool) -> String {
    let q = |x: &str| {
        if x.contains('"') {
            format!("\"{}\"", x.replace('"', "\"\""))
        } else if x.contains(delim) || x.contains('\n') || x.contains('\r') {
            format!("\"{x}\"")
        } else {
            x.to_owned()
        }
    };
    let mut out = String::new();
    let d = delim.to_string();
    if header {
        out.push_str(&t.columns.iter().map(|c| q(c)).collect::<Vec<_>>().join(&d));
        out.push('\n');
    }
    for r in &t.rows {
        let line: Vec<String> = t
            .columns
            .iter()
            .map(|c| q(&text(r.get(c).unwrap_or(&Value::Null))))
            .collect();
        out.push_str(&line.join(&d));
        out.push('\n');
        if out.len() > MAX_TEXT_TABLE {
            break;
        }
    }
    out
}

/// The value at `a.b[0].c` (empty: the value itself).
fn select<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    let mut cur = v;
    for seg in path.split(['.', '[', ']']).filter(|s| !s.is_empty()) {
        cur = match cur {
            Value::Map(m) => m.get(seg)?,
            Value::Array(a) => a.get(seg.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(cur)
}

/// A list of objects as rows; a nested map's keys become `a/b`; a scalar item is `{value}`.
fn flatten(items: &[Value]) -> Table {
    fn go(
        prefix: &str,
        v: &Value,
        row: &mut BTreeMap<String, Value>,
        cols: &mut Vec<String>,
        depth: usize,
    ) {
        match v {
            Value::Map(m) if depth < 8 => {
                for (k, x) in m {
                    let name = if prefix.is_empty() {
                        k.clone()
                    } else {
                        format!("{prefix}/{k}")
                    };
                    go(&name, x, row, cols, depth + 1);
                }
            }
            x => {
                let name = if prefix.is_empty() {
                    "value".to_owned()
                } else {
                    prefix.to_owned()
                };
                if cols.len() < MAX_COLUMNS && !cols.contains(&name) {
                    cols.push(name.clone());
                }
                if cols.contains(&name) {
                    row.insert(name, x.clone());
                }
            }
        }
    }
    let mut t = Table::new(Vec::new());
    for it in items.iter().take(MAX_ROWS + 1) {
        let mut row = BTreeMap::new();
        go("", it, &mut row, &mut t.columns, 0);
        t.rows.push(row);
    }
    t
}

/// Natural order: digit runs as numbers, letters without case.
fn natural(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut s = String::new();
                    while let Some(c) = it.peek().copied().filter(char::is_ascii_digit) {
                        s.push(c);
                        it.next();
                    }
                    s
                };
                let (m, n) = (take(&mut x), take(&mut y));
                let (m2, n2) = (m.trim_start_matches('0'), n.trim_start_matches('0'));
                let o = m2.len().cmp(&n2.len()).then(m2.cmp(n2));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(c), Some(d)) => {
                let o = c.to_lowercase().cmp(d.to_lowercase());
                if o != Ordering::Equal {
                    return o;
                }
                x.next();
                y.next();
            }
        }
    }
}

/// What `table_sort` orders a row by: its cell as a number (`number`, the default) or as a
/// text (`string`, `natural`); `Last` for a cell that is no number, or `null`.
enum SortKey {
    Num(f64),
    Text(String),
    Last,
}

/// The sort key of a cell by `method`.
fn sort_key(v: &Value, method: SortMethod) -> SortKey {
    match method {
        SortMethod::String | SortMethod::Natural => match v {
            Value::Null => SortKey::Last,
            x => SortKey::Text(text(x)),
        },
        SortMethod::Number => num(v).map_or(SortKey::Last, |n| SortKey::Num(n.f())),
    }
}

/// Sort order of two keys; `Last` is last in both orders.
fn key_order(a: &SortKey, b: &SortKey, natural_order: bool, desc: bool) -> Ordering {
    let flip = |o: Ordering| if desc { o.reverse() } else { o };
    match (a, b) {
        (SortKey::Last, SortKey::Last) => Ordering::Equal,
        (SortKey::Last, _) => Ordering::Greater,
        (_, SortKey::Last) => Ordering::Less,
        (SortKey::Num(x), SortKey::Num(y)) => flip(x.total_cmp(y)),
        (SortKey::Text(x), SortKey::Text(y)) => flip(if natural_order {
            natural(x, y)
        } else {
            x.cmp(y)
        }),
        // one method makes keys of one kind
        (SortKey::Num(_), SortKey::Text(_)) | (SortKey::Text(_), SortKey::Num(_)) => {
            Ordering::Equal
        }
    }
}

/// One value of a column's cells by `method`.
pub(super) fn aggregate(method: Method, cells: &[&Value]) -> Value {
    use super::math::Stat;
    let nums: Vec<N> = cells.iter().filter_map(|v| num(v)).collect();
    let present: Vec<&&Value> = cells.iter().filter(|v| ***v != Value::Null).collect();
    match method {
        Method::First => cells.first().map_or(Value::Null, |v| (*v).clone()),
        Method::Last => cells.last().map_or(Value::Null, |v| (*v).clone()),
        Method::Count => Value::UInt(present.len() as u64),
        Method::Sum => nums
            .iter()
            .fold(N::I(0), |a, b| a.op(*b, i64::checked_add, |x, y| x + y))
            .value(),
        Method::Min | Method::Max => nums
            .iter()
            .copied()
            .reduce(|a, b| {
                if (method == Method::Min) == (b.f() < a.f()) {
                    b
                } else {
                    a
                }
            })
            .map_or(Value::Null, N::value),
        Method::Concat | Method::ConcatUnique => {
            let mut seen: Vec<String> = Vec::new();
            for v in present {
                let t = text(v);
                if method == Method::Concat || !seen.contains(&t) {
                    seen.push(t);
                }
            }
            let s = seen.join(",");
            if s.len() > MAX_TEXT {
                Value::Null
            } else {
                Value::Str(s)
            }
        }
        Method::Average => super::math::stat(Stat::Average, cells),
        Method::Median => super::math::stat(Stat::Median, cells),
        Method::Variance => super::math::stat(Stat::Variance, cells),
        Method::StdDeviation => super::math::stat(Stat::StdDeviation, cells),
        Method::Mode => super::math::stat(Stat::Mode, cells),
    }
}

/// The joins, one to one: the first matching row of the other table counts. `Ok(None)`: a
/// table is missing, so there is nothing to join yet; `Err`: what `error` says.
///
/// Right columns: the key column is the left key's column; `rename` gives a right column
/// another name; a right column whose name a left column has is left out (the left one
/// stays), in every kind of join: a row that only the right table has leaves such a column
/// empty.
fn join(
    l: Option<Table>,
    r: Option<Table>,
    col: &str,
    rcol: &str,
    kind: Join,
    rename: &[(String, String)],
) -> Result<Option<Table>, String> {
    let key = |v: &Value| match v {
        Value::Null => None,
        v => bounded_text(v),
    };
    let (l, r) = match (l, r) {
        (Some(l), Some(r)) => (l, r),
        (Some(l), None) if kind != Join::Right && kind != Join::Inner => return Ok(Some(l)),
        (None, Some(r)) if kind == Join::Right => return Ok(Some(r)),
        _ => return Ok(None),
    };
    if !l.columns.iter().any(|c| c == col) {
        return Err(format!("{} in left", no_column(col)));
    }
    if !r.columns.iter().any(|c| c == rcol) {
        return Err(format!("{} in right", no_column(rcol)));
    }
    let r = renamed(r, rcol, rename);
    // the right key is the left key's column; other right columns join after the left ones
    let new: Vec<String> = r
        .columns
        .iter()
        .filter(|c| *c != rcol && !l.columns.contains(c))
        .cloned()
        .collect();
    let mut cols = l.columns.clone();
    if kind != Join::Exclude {
        cols.extend(new.iter().cloned());
    }
    let mut r_index: BTreeMap<String, usize> = BTreeMap::new();
    for (i, row) in r.rows.iter().enumerate() {
        if let Some(k) = row.get(rcol).and_then(key) {
            r_index.entry(k).or_insert(i);
        }
    }
    let fill = |row: &mut BTreeMap<String, Value>, rr: &BTreeMap<String, Value>| {
        for c in &new {
            row.insert(c.clone(), rr.get(c).cloned().unwrap_or(Value::Null));
        }
    };
    let mut rows = Vec::new();
    match kind {
        Join::Inner | Join::Left | Join::Exclude => {
            for row in &l.rows {
                let hit = row
                    .get(col)
                    .and_then(key)
                    .and_then(|k| r_index.get(&k))
                    .copied();
                match (kind, hit) {
                    (Join::Exclude, None) if row.get(col).and_then(key).is_some() => {
                        rows.push(row.clone())
                    }
                    (Join::Exclude, _) => {}
                    (Join::Inner, None) => {}
                    (_, h) => {
                        let mut out = row.clone();
                        if let Some(i) = h {
                            fill(&mut out, &r.rows[i]);
                        }
                        rows.push(out);
                    }
                }
            }
        }
        Join::Right => {
            let mut l_index: BTreeMap<String, usize> = BTreeMap::new();
            for (i, row) in l.rows.iter().enumerate() {
                if let Some(k) = row.get(col).and_then(key) {
                    l_index.entry(k).or_insert(i);
                }
            }
            for rr in &r.rows {
                let k = rr.get(rcol).and_then(key);
                let mut out = k
                    .as_ref()
                    .and_then(|k| l_index.get(k))
                    .map(|i| l.rows[*i].clone())
                    .unwrap_or_default();
                // the key, and the right columns the left table lacks: never a left cell
                if let Some(k) = rr.get(rcol) {
                    out.insert(col.to_owned(), k.clone());
                }
                fill(&mut out, rr);
                rows.push(out);
            }
        }
        Join::Full => {
            // the left rows with a key once each, filled; then the right rows no left row has
            let mut seen: BTreeMap<String, usize> = BTreeMap::new();
            for row in &l.rows {
                let Some(k) = row.get(col).and_then(key) else {
                    continue;
                };
                if seen.contains_key(&k) {
                    continue;
                }
                let mut out = row.clone();
                if let Some(i) = r_index.get(&k) {
                    fill(&mut out, &r.rows[*i]);
                }
                seen.insert(k, rows.len());
                rows.push(out);
            }
            let mut done: Vec<String> = Vec::new();
            for rr in &r.rows {
                let Some(k) = rr.get(rcol).and_then(key) else {
                    continue;
                };
                if seen.contains_key(&k) || done.contains(&k) {
                    continue;
                }
                done.push(k);
                // a row only the right table has: its key and its own columns; a column
                // of the left table's name stays empty, as no left row gave it
                let mut out: BTreeMap<String, Value> = BTreeMap::new();
                if let Some(k) = rr.get(rcol) {
                    out.insert(col.to_owned(), k.clone());
                }
                fill(&mut out, rr);
                rows.push(out);
            }
        }
    }
    if rows.len() > MAX_ROWS {
        return Err(format!("more than {MAX_ROWS} rows"));
    }
    Ok(Some(Table {
        columns: cols,
        rows,
    }))
}

/// The right table of a join with `rename` applied: each column `from` (never the key
/// column `rcol`) under the name `to`.
fn renamed(mut r: Table, rcol: &str, rename: &[(String, String)]) -> Table {
    let to_of = |c: &str| {
        rename
            .iter()
            .find(|(from, _)| from == c && c != rcol)
            .map(|(_, to)| to.clone())
    };
    if !r.columns.iter().any(|c| to_of(c).is_some()) {
        return r;
    }
    for c in &mut r.columns {
        if let Some(to) = to_of(c) {
            *c = to;
        }
    }
    for row in &mut r.rows {
        *row = std::mem::take(row)
            .into_iter()
            .map(|(c, x)| (to_of(&c).unwrap_or(c), x))
            .collect();
    }
    r
}

fn column_type(t: &Table, c: &str) -> &'static str {
    let mut ty: Option<&'static str> = None;
    for r in &t.rows {
        let this = match r.get(c).unwrap_or(&Value::Null) {
            Value::Null => continue,
            Value::Bool(_) => "bool",
            Value::Int(_) | Value::UInt(_) | Value::Float(_) => "number",
            Value::Str(_) => "string",
            Value::Bytes(_) => "bytes",
            Value::Array(_) => "list",
            Value::Map(_) => "map",
        };
        match ty {
            None => ty = Some(this),
            Some(x) if x != this => return "mixed",
            _ => {}
        }
    }
    ty.unwrap_or("null")
}

/// Columns to rows: one output row per input column (the ignored ones and the header column
/// left out), one output column per input row, named by `header_column`'s cell or
/// `<header_prefix><n>`; `include_headers` adds the column `headers` with the input names.
fn transpose(t: &Table, v: &View) -> Table {
    let hc = ptext(v, "header_column");
    let has_h = t.columns.contains(&hc);
    let prefix = ptext(v, "header_prefix");
    let mut ignore = name_list(v.p("ignore_columns"));
    if has_h {
        ignore.push(hc.clone());
    }
    let mut cols = Names::default();
    if truth(v.p("include_headers"), false) {
        cols.add("headers".into());
    }
    let mut names = Vec::new();
    for (n, r) in t.rows.iter().enumerate().take(MAX_COLUMNS) {
        let name = if has_h {
            text(r.get(&hc).unwrap_or(&Value::Null))
        } else {
            format!("{prefix}{n}")
        };
        names.push(cols.add(name));
    }
    let cols = cols.list;
    let mut out = Table::new(cols);
    for c in t.columns.iter().filter(|c| !ignore.contains(c)) {
        let mut row = BTreeMap::new();
        row.insert("headers".to_owned(), Value::Str(c.clone()));
        for (n, name) in names.iter().enumerate() {
            row.insert(name.clone(), t.cell(n, c).clone());
        }
        if !out.columns.contains(&"headers".to_owned()) {
            row.remove("headers");
        }
        out.rows.push(row);
    }
    out
}

/// `<n><unit>`: `s`, `m` (minutes), `h`, `d`, `w`, `M` (months), `y`; and the names below (`fiveMinutes`, `oneHour`, …).
fn interval(t: &str) -> Option<(i64, char)> {
    let named = [
        ("oneMinute", "1m"),
        ("fiveMinutes", "5m"),
        ("fifteenMinutes", "15m"),
        ("twentyMinutes", "20m"),
        ("thirtyMinutes", "30m"),
        ("oneHour", "1h"),
        ("hour", "1h"),
        ("twoHours", "2h"),
        ("fourHours", "4h"),
        ("sixHours", "6h"),
        ("eightHours", "8h"),
        ("twelveHours", "12h"),
        ("day", "1d"),
        ("twoDays", "2d"),
        ("week", "1w"),
        ("twoWeeks", "2w"),
        ("month", "1M"),
        ("sixMonths", "6M"),
        ("year", "1y"),
    ];
    let t = named.iter().find(|(n, _)| *n == t).map_or(t, |(_, x)| *x);
    let unit = t.chars().last()?;
    let n: i64 = t[..t.len() - unit.len_utf8()]
        .parse()
        .ok()
        .filter(|n| *n >= 1 && *n <= 100_000)?;
    "smhdwMy".contains(unit).then_some((n, unit))
}

/// Rows in time buckets of `interval`, each column of `aggregates` (or every other column by
/// `method`) reduced; the bucket's start (microseconds) in `time_column`.
fn rollup(t: &Table, v: &View) -> Option<Table> {
    use super::date;
    let tcol = ptext(v, "time_column");
    if !t.columns.contains(&tcol) {
        return None;
    }
    let (n, unit) = interval(&ptext(v, "interval"))?;
    let tz = date::zone(v.p("time_zone"))?;
    let ws = date::WeekStart::index_of(&ptext(v, "week_start"));
    let aggs = match aggregates(match v.p("aggregates") {
        Value::Null => None,
        x => Some(x),
    }) {
        Ok(a) if !a.is_empty() => a,
        Ok(_) => {
            let m = Method::from_name(&ptext(v, "method"))?;
            t.columns
                .iter()
                .filter(|c| **c != tcol)
                .map(|c| (c.clone(), m, c.clone()))
                .collect()
        }
        Err(_) => return None,
    };
    let mut timed: Vec<(i64, usize)> = t
        .rows
        .iter()
        .enumerate()
        .filter_map(|(i, r)| date::date_of(r.get(&tcol)?, &tz).map(|ts| (ts.as_microsecond(), i)))
        .collect();
    timed.sort_by_key(|(ts, i)| (*ts, *i));
    let first = timed.first()?.0;
    let span = |k: i64| -> Option<jiff::Span> {
        let s = jiff::Span::new();
        match unit {
            's' => s.try_seconds(k * n),
            'm' => s.try_minutes(k * n),
            'h' => s.try_hours(k * n),
            'd' => s.try_days(k * n),
            'w' => s.try_weeks(k * n),
            'M' => s.try_months(k * n),
            _ => s.try_years(k * n),
        }
        .ok()
    };
    let zoned = |us: i64| {
        jiff::Timestamp::from_microsecond(us)
            .ok()
            .map(|t| t.to_zoned(tz.clone()))
    };
    let z0 = zoned(first)?;
    // the first bucket: at the first row, or at the round time before it
    let start = if truth(v.p("round_time"), true) {
        let dt = z0.datetime();
        let (y, mo, d, h, mi, s) = (
            dt.year(),
            dt.month(),
            dt.day(),
            dt.hour(),
            dt.minute(),
            dt.second(),
        );
        let fl = |x: i8, n: i64| (i64::from(x) / n * n) as i8;
        let civil = match unit {
            's' => jiff::civil::DateTime::new(y, mo, d, h, mi, fl(s, n), 0),
            'm' => jiff::civil::DateTime::new(y, mo, d, h, fl(mi, n), 0, 0),
            'h' => jiff::civil::DateTime::new(y, mo, d, fl(h, n), 0, 0, 0),
            'd' => jiff::civil::DateTime::new(y, mo, d, 0, 0, 0, 0),
            'w' => {
                let back =
                    (i64::from(dt.weekday().to_monday_zero_offset()) - ws as i64).rem_euclid(7);
                Ok(dt
                    .date()
                    .checked_sub(jiff::Span::new().days(back))
                    .ok()?
                    .to_datetime(jiff::civil::Time::midnight()))
            }
            'M' => jiff::civil::DateTime::new(y, mo, 1, 0, 0, 0, 0),
            _ => jiff::civil::DateTime::new(y, 1, 1, 0, 0, 0, 0),
        }
        .ok()?;
        civil.to_zoned(tz.clone()).ok()?
    } else {
        z0
    };
    let mut cols = vec![tcol.clone()];
    cols.extend(aggs.iter().map(|(_, _, a)| a.clone()));
    let mut out = Table::new(cols);
    let mut k = 0i64;
    let mut idx = 0;
    let mut steps = 0usize;
    while idx < timed.len() {
        let b_start = start
            .checked_add(span(k)?)
            .ok()?
            .timestamp()
            .as_microsecond();
        let b_end = start
            .checked_add(span(k + 1)?)
            .ok()?
            .timestamp()
            .as_microsecond();
        let mut rows = Vec::new();
        while idx < timed.len() && timed[idx].0 < b_end {
            rows.push(timed[idx].1);
            idx += 1;
        }
        if !rows.is_empty() {
            let mut row = BTreeMap::from([(tcol.clone(), Value::Int(b_start))]);
            for (c, m, a) in &aggs {
                let cells: Vec<&Value> = rows.iter().map(|i| t.cell(*i, c)).collect();
                row.insert(a.clone(), aggregate(*m, &cells));
            }
            out.rows.push(row);
            k += 1;
        } else {
            // jump over empty buckets in one step
            let gap = timed[idx].0 - b_start;
            let width = (b_end - b_start).max(1);
            k += (gap / width).max(1);
        }
        steps += 1;
        if steps > 2 * MAX_ROWS + 16 {
            return None;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(kv: &[(&str, Value)]) -> BTreeMap<String, Value> {
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect()
    }

    /// The fixture `t1`: name, kw, zone.
    fn t1() -> Table {
        let r = |n: &str, kw: Value, z: &str| {
            map(&[("name", n.into()), ("kw", kw), ("zone", z.into())])
        };
        Table {
            columns: vec!["name".into(), "kw".into(), "zone".into()],
            rows: vec![
                r("pump", Value::Int(3), "A"),
                r("fan", Value::Int(7), "B"),
                r("chiller", Value::Int(12), "A"),
                r("valve", Value::Null, "B"),
            ],
        }
    }

    /// Per-row scripts of `expr` with two more functions: `off_core(ms)` stands for a
    /// preemption (wall time goes by, the thread uses no CPU), `burn(ms)` uses CPU time.
    fn timed_scripts(expr: &str) -> Scripts {
        let mut engine = script::engine();
        engine.register_fn("off_core", |ms: i64| {
            std::thread::sleep(Duration::from_millis(ms.unsigned_abs()))
        });
        engine.register_fn("burn", |ms: i64| {
            let b = crate::cpu_clock::Budget::start(Duration::from_millis(ms.unsigned_abs()));
            while !b.spent() {}
        });
        let ast = script::compile(&engine, expr, RowVar::NAMES).unwrap();
        Scripts {
            engine,
            pick: Pick {
                expr: Some(ast),
                conds: Conds::default(),
            },
            rename: Vec::new(),
            columns: Vec::new(),
            vars: script::Vars::new(RowVar::NAMES),
        }
    }

    /// The 100 ms of a table's scripts are CPU time of the thread (spec 06): a thread the host
    /// keeps off its core for longer still gives its table. (With the wall clock five rows of
    /// 30 ms off the core ended the table at row 4.)
    #[test]
    fn time_off_the_core_is_not_the_tables() {
        if crate::cpu_clock::thread_cpu().is_none() {
            return; // no thread CPU clock here: the wall clock decides
        }
        let rows = |n: usize| Table {
            columns: vec!["i".into()],
            rows: (0..n)
                .map(|i| map(&[("i", Value::from(i as i64))]))
                .collect(),
        };
        let mut sc = timed_scripts("off_core(30); true");
        let ast = sc.pick.expr.clone().unwrap();
        let started = std::time::Instant::now();
        let kept = per_row(&sc.engine, &mut sc.vars, &ast, &rows(5), |_, x| {
            truth(&x, false)
        })
        .expect("not a timeout");
        assert!(started.elapsed() > SCRIPT_BUDGET, "{:?}", started.elapsed());
        assert_eq!(kept, [true; 5]);
        // scripts that do use their 100 ms still end the table (8 ms a row, under the 10 ms
        // of one call)
        let mut sc = timed_scripts("burn(8); true");
        let ast = sc.pick.expr.clone().unwrap();
        let e = per_row(&sc.engine, &mut sc.vars, &ast, &rows(40), |_, x| {
            truth(&x, false)
        })
        .unwrap_err();
        assert!(matches!(e, RowError::Budget), "{e:?}");
        assert!(e.to_string().contains("longer than 100 ms"), "{e}");
    }

    fn t2() -> Table {
        Table {
            columns: vec!["zone".into(), "label".into()],
            rows: vec![
                map(&[("zone", "A".into()), ("label", "Alpha".into())]),
                map(&[("zone", "C".into()), ("label", "Gamma".into())]),
            ],
        }
    }

    fn run(
        op: Op,
        inv: Value,
        kv: &[(&str, Value)],
        ins: &[(&str, Value)],
    ) -> Vec<(&'static str, Value, bool)> {
        let mut cfg: BTreeMap<String, Value> = shape(op)
            .params
            .into_iter()
            .map(|p| (p.name.to_owned(), p.default))
            .collect();
        cfg.extend(kv.iter().map(|(k, v)| ((*k).to_owned(), v.clone())));
        let mut sc = scripts(op, &cfg).unwrap();
        // the variable inputs of `table_append`: the inputs given, in their order
        let items: Vec<String> = ins.iter().map(|(k, _)| (*k).to_owned()).collect();
        let insm: BTreeMap<String, crate::nodes::Payload> = ins
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone().into()))
            .collect();
        calc(
            op,
            &View {
                inv: &inv,
                params: &cfg,
                now_us: 0,
                ins: &insm,
                items: &items,
            },
            sc.as_mut(),
        )
    }

    fn out_table(r: &[(&'static str, Value, bool)]) -> Table {
        Table::from_value(&r[0].1).unwrap_or_else(|| panic!("no table: {r:?}"))
    }

    fn col(t: &Table, c: &str) -> Vec<Value> {
        (0..t.rows.len()).map(|i| t.cell(i, c).clone()).collect()
    }

    fn v(t: &Table) -> Value {
        t.to_value().unwrap()
    }

    #[test]
    fn csv_both_ways() {
        let t = parse_csv("a,b\n1,2\n3,4", ',', true).unwrap();
        assert_eq!(t.columns, ["a", "b"]);
        assert_eq!(col(&t, "b"), [Value::from("2"), Value::from("4")]);
        let t = parse_csv("x;y\n1;2", ';', false).unwrap();
        assert_eq!(
            (t.columns.clone(), t.rows.len()),
            (vec!["v1".into(), "v2".into()], 2)
        );
        let t = parse_csv("a,b\n1,\"x,y\"\n", ',', true).unwrap();
        assert_eq!(col(&t, "b"), [Value::from("x,y")]);
        // an empty line inside is a row, an empty last one is not
        let t = parse_csv("a\n\nb\n", ',', false).unwrap();
        assert_eq!(
            col(&t, "v1"),
            [Value::from("a"), Value::from(""), Value::from("b")]
        );
        let t = parse_csv("\"say \"\"hi\"\"\",2\r\n", ',', false).unwrap();
        assert_eq!(col(&t, "v1"), [Value::from("say \"hi\"")]);
        assert!(parse_csv("", ',', true).is_none());
        // a name twice keeps both columns
        assert_eq!(
            parse_csv("a,a\n1,2", ',', true).unwrap().columns,
            ["a", "a_2"]
        );
        assert_eq!(
            write_csv(&t1(), ',', true),
            "name,kw,zone\npump,3,A\nfan,7,B\nchiller,12,A\nvalve,,B\n"
        );
        assert_eq!(write_csv(&t2(), ',', false), "A,Alpha\nC,Gamma\n");
        let q = Table {
            columns: vec!["a".into()],
            rows: vec![map(&[("a", "x,\"y\"".into())])],
        };
        assert_eq!(write_csv(&q, ',', false), "\"x,\"\"y\"\"\"\n");
        let r = run(Op::FromCsv, Value::Int(1), &[], &[]);
        assert_eq!(r[1].1, Value::Bool(true));
    }

    #[test]
    fn a_huge_header_is_refused_fast() {
        let started = std::time::Instant::now();
        let empty = format!("{}\n1", ",".repeat(99_999));
        let equal = format!("{}\n1", vec!["a"; 100_000].join(","));
        for text in [empty, equal] {
            let r = run(Op::FromCsv, Value::Str(text), &[], &[]);
            assert_eq!(
                (r[0].1.clone(), r[1].1.clone()),
                (Value::Null, Value::Bool(true))
            );
        }
        let long = "x".repeat(MAX_FIELD + 1);
        assert!(parse_csv(&long, ',', false).is_none());
        // a row map of 100 000 keys is no table either
        let wide = Value::Map(
            (0..100_000)
                .map(|i| (format!("k{i}"), Value::Null))
                .collect(),
        );
        assert!(Table::from_value(&Value::Array(vec![wide])).is_none());
        assert!(
            started.elapsed() < std::time::Duration::from_secs(2),
            "{:?}",
            started.elapsed()
        );
        // equal names keep their columns in one pass
        assert_eq!(
            parse_csv("a,a,a,a_2\n1,2,3,4", ',', true).unwrap().columns,
            ["a", "a_2", "a_3", "a_2_2"]
        );
    }

    #[test]
    fn json_both_ways() {
        let r = run(
            Op::FromJson,
            r#"[{"a":1,"b":"x"},{"a":2,"b":"y"}]"#.into(),
            &[],
            &[],
        );
        let t = out_table(&r);
        assert_eq!(
            (t.columns.clone(), col(&t, "a")),
            (
                vec!["a".into(), "b".into()],
                vec![Value::Int(1), Value::Int(2)]
            )
        );
        let r = run(Op::FromJson, "{".into(), &[], &[]);
        assert_eq!(
            (r[0].1.clone(), r[1].1.clone()),
            (Value::Null, Value::Bool(true))
        );
        let r = run(Op::FromJson, r#"{"r":{"v":[1,2]},"n":5}"#.into(), &[], &[]);
        assert_eq!(
            out_table(&r).columns,
            ["n", "r/v"],
            "a nested map flattens to a/b"
        );
        let r = run(
            Op::FromJson,
            r#"{"data":{"items":[{"k":1}]}}"#.into(),
            &[("selector", "data.items".into())],
            &[],
        );
        assert_eq!(col(&out_table(&r), "k"), [Value::Int(1)]);
        let r = run(Op::ToJson, v(&t2()), &[], &[]);
        assert_eq!(
            r[0].1,
            r#"[{"label":"Alpha","zone":"A"},{"label":"Gamma","zone":"C"}]"#.into()
        );
    }

    #[test]
    fn map_sort_filter_group() {
        let mapping = |pairs: &[(&str, &str)]| {
            Value::Array(
                pairs
                    .iter()
                    .map(|(n, f)| Value::Map(map(&[("name", (*n).into()), ("from", (*f).into())])))
                    .collect(),
            )
        };
        let r = run(
            Op::MapColumns,
            v(&t1()),
            &[("mapping", mapping(&[("power", "kw")]))],
            &[],
        );
        let t = out_table(&r);
        assert_eq!(
            (t.columns.clone(), col(&t, "power")),
            (
                vec!["power".into()],
                vec![Value::Int(3), Value::Int(7), Value::Int(12), Value::Null]
            )
        );
        let r = run(
            Op::MapColumns,
            v(&t1()),
            &[
                ("retain_columns", Value::Bool(true)),
                (
                    "mapping",
                    mapping(&[
                        ("label", r#"= row.name + "/" + row.zone"#),
                        ("big", "& row.kw ?? 0 > 5"),
                    ]),
                ),
            ],
            &[],
        );
        let t = out_table(&r);
        assert_eq!(t.columns, ["name", "kw", "zone", "label", "big"]);
        assert_eq!(t.cell(0, "label"), &Value::from("pump/A"));
        assert_eq!(t.cell(1, "big"), &Value::Bool(true));
        let r = run(
            Op::Sort,
            v(&t1()),
            &[("column", "kw".into()), ("order", "descending".into())],
            &[],
        );
        assert_eq!(
            col(&out_table(&r), "name"),
            ["chiller", "fan", "pump", "valve"].map(Value::from),
            "null last"
        );
        let r = run(
            Op::Sort,
            v(&t1()),
            &[("column", "name".into()), ("method", "string".into())],
            &[],
        );
        assert_eq!(
            col(&out_table(&r), "name"),
            ["chiller", "fan", "pump", "valve"].map(Value::from)
        );
        assert_eq!(natural("a10", "a2"), Ordering::Greater);
        assert_eq!(natural("A1", "a1"), Ordering::Equal);
        let r = run(
            Op::Filter,
            v(&t1()),
            &[("expr", "row.kw != () && row.kw > 5".into())],
            &[],
        );
        assert_eq!(
            col(&out_table(&r), "name"),
            ["fan", "chiller"].map(Value::from)
        );
        let r = run(
            Op::Filter,
            v(&t1()),
            &[("expr", r#"row.zone == "A""#.into())],
            &[],
        );
        assert_eq!(
            col(&out_table(&r), "name"),
            ["pump", "chiller"].map(Value::from)
        );
        assert_eq!(
            Table::from_value(&r[1].1).map(|t| col(&t, "name")),
            Some(["fan", "valve"].map(Value::from).to_vec()),
            "the others on rest"
        );
        assert_eq!((&r[2].1, &r[3].1), (&Value::UInt(2), &Value::UInt(4)));
        let r = run(
            Op::Filter,
            v(&t1()),
            &[("expr", r#"if index == 3 { throw "bad row" } true"#.into())],
            &[],
        );
        assert_eq!(r[0].1, Value::Null, "a script error: {r:?}");
        assert!(
            matches!(&r[4].1, Value::Str(e) if e.contains("row 3")),
            "{r:?}"
        );
        let aggs = Value::Array(vec![Value::Map(map(&[
            ("column", "kw".into()),
            ("method", "sum".into()),
            ("as", "total".into()),
        ]))]);
        let r = run(
            Op::GroupBy,
            v(&t1()),
            &[("column", "zone".into()), ("aggregates", aggs)],
            &[],
        );
        let t = out_table(&r);
        assert_eq!(
            (col(&t, "zone"), col(&t, "total")),
            (
                vec!["A".into(), "B".into()],
                vec![Value::Int(15), Value::Int(7)]
            )
        );
        // ADR 0077 §5: a column the table lacks is said on `error`
        for (op, kv) in [
            (Op::Sort, vec![("column", Value::from("power"))]),
            (Op::GroupBy, vec![("column", Value::from("power"))]),
            (Op::Aggregate, vec![("column", Value::from("power"))]),
        ] {
            let r = run(op, v(&t1()), &kv, &[]);
            let error = r.iter().find(|(n, _, _)| *n == "error").unwrap();
            assert_eq!(error.1, Value::from("no column power"), "{op:?}");
        }
        let r = run(Op::Sort, v(&t1()), &[("column", "kw".into())], &[]);
        assert_eq!(
            r[1],
            ("error", Value::Null, false),
            "no error with the column"
        );
    }

    fn cond(column: &str, op: &str, value: Value) -> Value {
        Value::Map(map(&[
            ("column", column.into()),
            ("op", op.into()),
            ("value", value),
        ]))
    }

    /// ADR 0077 §3: the filter with conditions.
    #[test]
    fn filter_with_conditions() {
        let names = |v: &Value| col(&Table::from_value(v).unwrap(), "name");
        let conds = |c: Vec<Value>| ("conditions", Value::Array(c));
        // kw > 5 and zone = A
        let both = vec![
            cond("kw", "gt", Value::Int(5)),
            cond("zone", "equals", "A".into()),
        ];
        let r = run(Op::Filter, v(&t1()), &[conds(both.clone())], &[]);
        assert_eq!(names(&r[0].1), ["chiller"].map(Value::from));
        assert_eq!(names(&r[1].1), ["pump", "fan", "valve"].map(Value::from));
        assert_eq!(
            (&r[2].1, &r[3].1, &r[4].1),
            (&Value::UInt(1), &Value::UInt(4), &Value::Null)
        );
        // any of them
        let r = run(
            Op::Filter,
            v(&t1()),
            &[conds(both.clone()), ("match", "any".into())],
            &[],
        );
        assert_eq!(names(&r[0].1), ["pump", "fan", "chiller"].map(Value::from));
        // mode remove: the rows that pass leave `out`
        let r = run(
            Op::Filter,
            v(&t1()),
            &[conds(both.clone()), ("mode", "remove".into())],
            &[],
        );
        assert_eq!(names(&r[0].1), ["pump", "fan", "valve"].map(Value::from));
        assert_eq!(names(&r[1].1), ["chiller"].map(Value::from));
        assert_eq!(r[2].1, Value::UInt(3));
        // the threshold from its port wins over the constant
        let r = run(
            Op::Filter,
            v(&t1()),
            &[conds(both.clone())],
            &[("value.0", Value::Int(10)), ("value.1", "A".into())],
        );
        assert_eq!(names(&r[0].1), ["chiller"].map(Value::from));
        let r = run(
            Op::Filter,
            v(&t1()),
            &[conds(both.clone())],
            &[("value.0", Value::Int(20))],
        );
        assert_eq!(out_table(&r).rows.len(), 0);
        // a list for `in` from a port, past its bound: an error, not "no match"
        let zones = vec![cond("zone", "in", "A,B".into())];
        let big = Value::Array((0..300).map(Value::Int).collect());
        let r = run(Op::Filter, v(&t1()), &[conds(zones)], &[("value.0", big)]);
        assert_eq!(r[0].1, Value::Null);
        assert_eq!(
            r[4].1,
            Value::from("value.0: in takes at most 256 items, got 300")
        );
        // a group: zone = B or (kw between 1 and 5)
        let group = Value::Map(map(&[
            ("match", "all".into()),
            (
                "conditions",
                Value::Array(vec![cond(
                    "kw",
                    "between",
                    Value::Array(vec![Value::Int(1), Value::Int(5)]),
                )]),
            ),
        ]));
        let r = run(
            Op::Filter,
            v(&t1()),
            &[
                conds(vec![cond("zone", "equals", "B".into()), group]),
                ("match", "any".into()),
            ],
            &[],
        );
        assert_eq!(names(&r[0].1), ["pump", "fan", "valve"].map(Value::from));
        // a column the table lacks: no result, and `error` says which
        let r = run(
            Op::Filter,
            v(&t1()),
            &[conds(vec![cond("power", "gt", Value::Int(1))])],
            &[],
        );
        assert_eq!(
            (&r[0].1, &r[4].1),
            (&Value::Null, &Value::from("no column power"))
        );
        // `expr` wins over the conditions
        let r = run(
            Op::Filter,
            v(&t1()),
            &[conds(both), ("expr", r#"row.name == "valve""#.into())],
            &[],
        );
        assert_eq!(names(&r[0].1), ["valve"].map(Value::from));
        // neither: every row
        let r = run(Op::Filter, v(&t1()), &[], &[]);
        assert_eq!((out_table(&r).rows.len(), &r[2].1), (4, &Value::UInt(4)));
        // refused where the flow compiles
        for (kv, want) in [
            (vec![("match", Value::from("some"))], "match: one of"),
            (vec![("mode", Value::from("drop"))], "mode: one of"),
            (
                vec![conds(vec![cond("kw", "more", Value::Null)])],
                "conditions[0].op: one of",
            ),
        ] {
            let e = scripts(
                Op::Filter,
                &kv.iter().cloned().map(|(k, v)| (k.to_owned(), v)).collect(),
            )
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
            assert!(e.starts_with(want), "{e}");
        }
    }

    #[test]
    fn joins() {
        let j = |kind: &str| {
            out_table(&run(
                Op::Join,
                Value::Null,
                &[("left_column", "zone".into()), ("join", kind.into())],
                &[("left", v(&t1())), ("right", v(&t2()))],
            ))
        };
        let l = j("left");
        assert_eq!(l.columns, ["name", "kw", "zone", "label"]);
        assert_eq!(
            col(&l, "label"),
            [
                Value::from("Alpha"),
                Value::Null,
                Value::from("Alpha"),
                Value::Null
            ]
        );
        assert_eq!(
            col(&j("inner"), "name"),
            ["pump", "chiller"].map(Value::from)
        );
        assert_eq!(
            col(&j("exclude"), "name"),
            ["fan", "valve"].map(Value::from)
        );
        let r = j("right");
        assert_eq!(
            (col(&r, "name"), col(&r, "zone")),
            (
                vec![Value::from("pump"), Value::Null],
                vec![Value::from("A"), Value::from("C")]
            )
        );
        let f = j("full");
        assert_eq!(
            col(&f, "zone"),
            ["A", "B", "C"].map(Value::from),
            "one left row per key, then the right rows none has"
        );
        assert!(scripts(Op::Join, &map(&[("join", "union".into())])).is_err());
        // no right table: the left one passes
        let r = run(
            Op::Join,
            Value::Null,
            &[("left_column", "zone".into())],
            &[("left", v(&t1()))],
        );
        assert_eq!(out_table(&r).rows.len(), 4);
        // another key column on the right; a right column of a left name is left out, or
        // stays under the name `rename` gives it
        let right = Table {
            columns: vec!["z".into(), "name".into()],
            rows: vec![map(&[("z", "A".into()), ("name", "North".into())])],
        };
        let kv = [
            ("left_column", Value::from("zone")),
            ("right_column", "z".into()),
        ];
        let ins = [("left", v(&t1())), ("right", v(&right))];
        let t = out_table(&run(Op::Join, Value::Null, &kv, &ins));
        assert_eq!(t.columns, ["name", "kw", "zone"]);
        assert_eq!(
            t.cell(0, "name"),
            &Value::from("pump"),
            "the left cell stays"
        );
        let rename = Value::Array(vec![Value::Map(map(&[
            ("from", "name".into()),
            ("to", "area".into()),
        ]))]);
        let mut kv = kv.to_vec();
        kv.push(("rename", rename));
        let t = out_table(&run(Op::Join, Value::Null, &kv, &ins));
        assert_eq!(t.columns, ["name", "kw", "zone", "area"]);
        assert_eq!(
            col(&t, "area"),
            [
                Value::from("North"),
                Value::Null,
                Value::from("North"),
                Value::Null
            ]
        );
        // a key column a table lacks: `error` says which and where
        let r = run(
            Op::Join,
            Value::Null,
            &[("left_column", "site".into())],
            &ins,
        );
        assert_eq!(
            (&r[0].1, &r[1].1),
            (&Value::Null, &Value::from("no column site in left"))
        );
        let r = run(
            Op::Join,
            Value::Null,
            &[("left_column", "zone".into())],
            &ins,
        );
        assert_eq!(r[1].1, Value::from("no column zone in right"));
        assert!(scripts(Op::Join, &map(&[("rename", "x".into())])).is_err());
    }

    #[test]
    fn append() {
        let more = Table {
            columns: vec!["name".into(), "site".into()],
            rows: vec![map(&[("name", "boiler".into()), ("site", "S1".into())])],
        };
        let t = out_table(&run(
            Op::Append,
            Value::Null,
            &[],
            &[("a", v(&t1())), ("b", Value::Null), ("c", v(&more))],
        ));
        assert_eq!(t.columns, ["name", "kw", "zone", "site"]);
        assert_eq!(
            col(&t, "name"),
            ["pump", "fan", "chiller", "valve", "boiler"].map(Value::from)
        );
        assert_eq!(t.cell(4, "kw"), &Value::Null);
        assert_eq!(run(Op::Append, Value::Null, &[], &[])[0].1, Value::Null);
    }

    #[test]
    fn rollups_aggregates_and_shapes() {
        let ts = |s: &str| {
            super::super::date::date_of(&s.into(), &jiff::tz::TimeZone::UTC)
                .unwrap()
                .as_microsecond()
        };
        let t3 = Table {
            columns: vec!["t".into(), "v".into()],
            rows: [
                ("2024-03-15T10:05:00Z", 1),
                ("2024-03-15T10:35:00Z", 3),
                ("2024-03-15T11:10:00Z", 5),
                ("2024-03-15T11:50:00Z", 7),
            ]
            .iter()
            .map(|(t, x)| map(&[("t", (*t).into()), ("v", Value::Int(*x))]))
            .collect(),
        };
        // without round_time the buckets start at the first row's time
        let r = run(
            Op::Rollup,
            v(&t3),
            &[("round_time", Value::Bool(false)), ("method", "sum".into())],
            &[],
        );
        let t = out_table(&r);
        assert_eq!(col(&t, "v"), [Value::Int(4), Value::Int(12)]);
        assert_eq!(
            col(&t, "t"),
            [
                Value::Int(ts("2024-03-15T10:05:00Z")),
                Value::Int(ts("2024-03-15T11:05:00Z"))
            ]
        );
        // on the hour
        let aggs = Value::Array(vec![Value::Map(map(&[
            ("column", "v".into()),
            ("method", "max".into()),
            ("as", "vmax".into()),
        ]))]);
        let t = out_table(&run(Op::Rollup, v(&t3), &[("aggregates", aggs)], &[]));
        assert_eq!(
            (col(&t, "t")[0].clone(), col(&t, "vmax")),
            (
                Value::Int(ts("2024-03-15T10:00:00Z")),
                vec![Value::Int(3), Value::Int(7)]
            )
        );
        let t = out_table(&run(Op::Rollup, v(&t3), &[("interval", "1d".into())], &[]));
        assert_eq!(
            col(&t, "v"),
            [Value::Float(4.0)],
            "the average of 1, 3, 5, 7"
        );
        let agg = |m: &str| {
            run(
                Op::Aggregate,
                v(&t1()),
                &[("column", "kw".into()), ("method", m.into())],
                &[],
            )[0]
            .1
            .clone()
        };
        assert_eq!(agg("sum"), Value::Int(22));
        assert_eq!(agg("count"), Value::UInt(3));
        assert_eq!(agg("first"), Value::Int(3));
        assert!((agg("average").as_f64().unwrap() - 22.0 / 3.0).abs() < 1e-12);
        let names = run(
            Op::Aggregate,
            v(&t1()),
            &[("column", "name".into()), ("method", "concat".into())],
            &[],
        )[0]
        .1
        .clone();
        assert_eq!(names, "pump,fan,chiller,valve".into());
        let t = out_table(&run(
            Op::SelectRows,
            v(&t1()),
            &[("indexes", "0, 2".into())],
            &[],
        ));
        assert_eq!(col(&t, "name"), ["pump", "chiller"].map(Value::from));
        let t = out_table(&run(
            Op::SelectColumns,
            v(&t1()),
            &[("columns", "zone,name,nope".into())],
            &[],
        ));
        assert_eq!(t.columns, ["zone", "name"]);
        let t = out_table(&run(Op::Columns, v(&t1()), &[], &[]));
        assert_eq!(
            col(&t, "type"),
            ["string", "number", "string"].map(Value::from)
        );
        let r = run(Op::RowCells, v(&t1()), &[("row", Value::Int(1))], &[]);
        assert_eq!(
            r[0].1,
            Value::Map(map(&[
                ("name", "fan".into()),
                ("kw", Value::Int(7)),
                ("zone", "B".into())
            ]))
        );
        assert_eq!(
            run(Op::RowCells, v(&t1()), &[("row", Value::Int(9))], &[])[0].1,
            Value::Null
        );
        let t = out_table(&run(
            Op::Transpose,
            v(&t2()),
            &[
                ("header_column", "zone".into()),
                ("include_headers", Value::Bool(true)),
            ],
            &[],
        ));
        assert_eq!(t.columns, ["headers", "A", "C"]);
        assert_eq!(
            t.rows[0],
            map(&[
                ("headers", "label".into()),
                ("A", "Alpha".into()),
                ("C", "Gamma".into())
            ])
        );
        let t = out_table(&run(
            Op::FromMap,
            Value::Map(map(&[("a", Value::Int(1))])),
            &[],
            &[],
        ));
        assert_eq!((t.columns.clone(), t.rows.len()), (vec!["a".into()], 1));
    }

    #[test]
    fn scripts_are_checked_and_bounded() {
        let bad = map(&[("expr", "row.kw +".into())]);
        assert!(scripts(Op::Filter, &bad).is_err());
        let unknown = map(&[("expr", "kw > 5".into())]);
        assert!(
            scripts(Op::Filter, &unknown).is_err(),
            "a column is row.<name>, not a variable"
        );
        let m = map(&[(
            "mapping",
            Value::Array(vec![Value::Map(map(&[
                ("name", "x".into()),
                ("from", "= nope".into()),
            ]))]),
        )]);
        assert!(scripts(Op::MapColumns, &m).is_err());
        assert!(scripts(
            Op::GroupBy,
            &map(&[(
                "aggregates",
                Value::Array(vec![Value::Map(map(&[
                    ("column", "a".into()),
                    ("method", "pick".into())
                ]))])
            )])
        )
        .is_err());
        // a slow script ends the table, not the flow
        let rows = Table {
            columns: vec!["a".into()],
            rows: vec![map(&[("a", Value::Int(1))]); 2000],
        };
        let r = run(
            Op::Filter,
            v(&rows),
            &[(
                "expr",
                "let n = 0; for i in 0..400 { n += i; } n > 0".into(),
            )],
            &[],
        );
        assert!(r[0].1 == Value::Null || out_table(&r).rows.len() == 2000);
    }
}
