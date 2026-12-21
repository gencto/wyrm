//! Row conditions of the table blocks (ADR 0077 §3): `table_filter`, and the rows a table
//! editor edits or removes.
//!
//! `conditions` is a list; an item is a condition `{column, op, value}` or a group
//! `{match, conditions}` of conditions (one level of groups). `match` (`all`, `any`) joins the
//! items of a list. Each condition has a number, counted through the list in order, a
//! group's conditions in place; its value is the constant `value` until a sample on the port
//! `value.<n>` replaces it. Conditions run natively, with no script.

use super::{bounded_text, cached, num, same, text, truth, MAX_PATTERN};
use std::collections::BTreeMap;
use wyrm_core::decode::{list, Record};
use wyrm_core::Value;

/// Conditions of one block at most, groups' conditions counted.
pub const MAX_CONDITIONS: usize = 32;
/// Items of the operand of `in` at most (a list, or a text of items with commas between).
pub const MAX_IN_ITEMS: usize = 256;
/// The longest text operand of `in`, bytes; an item is a text of [`super::MAX_TEXT`] at most.
pub const MAX_IN_TEXT: usize = super::MAX_TEXT;
/// The prefix of a condition's port: `value.<n>`.
pub const VALUE_PORT: &str = "value.";

wyrm_core::name_enum! {
    /// The operator of a condition. The names group by the type of the column they suit
    /// (the catalog says which); every operator takes any cell and is false for a cell it
    /// cannot read.
    pub enum CondOp as "condition operator" without codec {
        // numbers
        Eq => "eq",
        Ne => "ne",
        Lt => "lt",
        Le => "le",
        Gt => "gt",
        Ge => "ge",
        /// `value` is `[low, high]`, both included.
        Between => "between",
        // text
        Equals => "equals",
        Contains => "contains",
        StartsWith => "starts_with",
        EndsWith => "ends_with",
        /// `value` is a bounded pattern (ADR 0044 §6).
        Matches => "matches",
        /// `value` is a list, or a text of items with commas between.
        In => "in",
        // bool
        IsTrue => "is_true",
        IsFalse => "is_false",
        // any
        IsEmpty => "is_empty",
        HasValue => "has_value",
        // time
        Before => "before",
        After => "after",
    }
}

wyrm_core::name_enum! {
    /// The kind of value an operator suits: how an editor groups the operators.
    pub enum Suits as "value kind" without codec {
        Number => "number",
        Text => "text",
        Bool => "bool",
        Any => "any",
        Time => "time",
    }
}

impl CondOp {
    /// The kind of column the operator is offered for.
    pub fn suits(self) -> Suits {
        match self {
            Self::Eq | Self::Ne | Self::Lt | Self::Le | Self::Gt | Self::Ge | Self::Between => {
                Suits::Number
            }
            Self::Equals
            | Self::Contains
            | Self::StartsWith
            | Self::EndsWith
            | Self::Matches
            | Self::In => Suits::Text,
            Self::IsTrue | Self::IsFalse => Suits::Bool,
            Self::IsEmpty | Self::HasValue => Suits::Any,
            Self::Before | Self::After => Suits::Time,
        }
    }

    /// Whether the operator reads the condition's `value`.
    pub fn takes_value(self) -> bool {
        !matches!(
            self,
            Self::IsTrue | Self::IsFalse | Self::IsEmpty | Self::HasValue
        )
    }
}

wyrm_core::name_enum! {
    /// How the items of a list of conditions join.
    #[derive(Default)]
    pub enum Match as "match" without codec {
        #[default]
        All => "all",
        Any => "any",
    }
}

/// One condition: a column, an operator, and the number of its value.
#[derive(Debug, Clone, PartialEq)]
pub struct Cond {
    pub column: String,
    pub op: CondOp,
    /// Its place among the block's conditions: the port `value.<n>` and [`Conds::values`].
    pub n: usize,
}

/// An item of the list: a condition, or a group of conditions.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    One(Cond),
    Group(Match, Vec<Cond>),
}

/// The conditions of a block, as its config gives them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Conds {
    pub items: Vec<Item>,
    /// Each condition's constant, by its number.
    pub values: Vec<Value>,
}

/// Why `conditions` was refused.
#[derive(Debug, thiserror::Error)]
pub enum CondError {
    #[error("conditions: a list of {{column, op, value}} or groups {{match, conditions}}")]
    List(#[source] wyrm_core::decode::DecodeError),
    #[error("conditions: at most {MAX_CONDITIONS}")]
    Many,
    #[error("conditions[{0}]: column required")]
    NoColumn(usize),
    #[error("conditions[{at}].op: one of {:?}", CondOp::NAMES)]
    Op { at: usize },
    #[error("conditions[{at}].match: one of {:?}", Match::NAMES)]
    Match { at: usize },
    #[error("conditions[{0}]: a group holds conditions, not groups")]
    Nested(usize),
    #[error("match: one of {:?}", Match::NAMES)]
    TopMatch,
    #[error("conditions[{at}].value: a pattern of at most {MAX_PATTERN} bytes that compiles")]
    Pattern { at: usize },
    #[error("conditions[{at}].value: {0}", .why)]
    In { at: usize, why: InError },
    /// The value of condition `n` at run time (its port's sample).
    #[error("value.{n}: {why}")]
    Operand { n: usize, why: InError },
    #[error("conditions[{at}].value: between takes [low, high], two numbers")]
    Between { at: usize },
    /// The value of a `between` condition `n` at run time (its port's sample).
    #[error("value.{n}: between takes [low, high], two numbers")]
    Range { n: usize },
}

/// The operand of `between`: `[low, high]`, two numbers (a number may be a text). `Ok(None)`:
/// `null`, no value yet (the port gives it later): no row matches. `Err`: another value.
fn range_of(v: &Value) -> Result<Option<(f64, f64)>, ()> {
    match v {
        Value::Null => Ok(None),
        Value::Array(a) => match a.as_slice() {
            [lo, hi] => num(lo)
                .zip(num(hi))
                .map(|(l, h)| Some((l.f(), h.f())))
                .ok_or(()),
            _ => Err(()),
        },
        _ => Err(()),
    }
}

/// Why the operand of `in` was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq, Clone, Copy)]
pub enum InError {
    #[error("in takes at most {MAX_IN_ITEMS} items, got {0}")]
    Items(usize),
    #[error("in takes a text of at most {MAX_IN_TEXT} bytes, got {0}")]
    Text(usize),
    #[error("an item of in is a text of at most {MAX_IN_TEXT} bytes")]
    Item,
}

/// The operand of `in`, read once: its items as texts, and those that are numbers.
#[derive(Debug, Default)]
struct Lookup {
    texts: std::collections::HashSet<String>,
    /// Sorted, for a search.
    numbers: Vec<f64>,
}

impl Lookup {
    /// A list, a text of items with commas between, one value, or `null` (no item).
    fn of(v: &Value) -> Result<Self, InError> {
        let mut out = Self::default();
        let mut add = |item: &Value| -> Result<(), InError> {
            if let Some(n) = num(item) {
                // `+ 0.0`: -0.0 and 0.0 are one number
                out.numbers.push(n.f() + 0.0);
            }
            out.texts.insert(bounded_text(item).ok_or(InError::Item)?);
            Ok(())
        };
        match v {
            Value::Null => {}
            Value::Array(a) => {
                if a.len() > MAX_IN_ITEMS {
                    return Err(InError::Items(a.len()));
                }
                a.iter().try_for_each(&mut add)?;
            }
            Value::Str(s) => {
                if s.len() > MAX_IN_TEXT {
                    return Err(InError::Text(s.len()));
                }
                let items = s.split(',').count();
                if items > MAX_IN_ITEMS {
                    return Err(InError::Items(items));
                }
                s.split(',')
                    .try_for_each(|x| add(&Value::Str(x.trim().to_owned())))?;
            }
            one => add(one)?,
        }
        out.numbers.sort_by(f64::total_cmp);
        Ok(out)
    }

    /// Whether the cell is one of the items: the same text, or the same number.
    fn has(&self, cell: &Value) -> bool {
        if *cell == Value::Null {
            return false;
        }
        num(cell).is_some_and(|n| {
            let n = n.f() + 0.0;
            self.numbers.binary_search_by(|x| x.total_cmp(&n)).is_ok()
        }) || bounded_text(cell).is_some_and(|t| self.texts.contains(&t))
    }
}

impl Conds {
    /// `conditions` of a config; absent or `null`: none.
    pub fn of(v: Option<Value>) -> Result<Self, CondError> {
        let Some(v) = v.filter(|v| *v != Value::Null) else {
            return Ok(Self::default());
        };
        let items = list("conditions", v, |_, m| Ok(m)).map_err(CondError::List)?;
        let mut out = Self::default();
        for (at, m) in items.into_iter().enumerate() {
            let mut r = Record::new(m).map_err(CondError::List)?;
            if let Some(inner) = r.present("conditions") {
                let how = match r.opt::<String>("match") {
                    Ok(None) => Match::All,
                    Ok(Some(name)) => Match::from_name(&name).ok_or(CondError::Match { at })?,
                    Err(_) => return Err(CondError::Match { at }),
                };
                let inner = list("conditions", inner, |_, m| Ok(m)).map_err(CondError::List)?;
                let mut group = Vec::new();
                for m in inner {
                    let mut r = Record::new(m).map_err(CondError::List)?;
                    if r.present("conditions").is_some() {
                        return Err(CondError::Nested(at));
                    }
                    group.push(out.one(at, r)?);
                }
                out.items.push(Item::Group(how, group));
            } else {
                let c = out.one(at, r)?;
                out.items.push(Item::One(c));
            }
        }
        Ok(out)
    }

    /// One condition of the item `at`, numbered next.
    fn one(&mut self, at: usize, mut r: Record) -> Result<Cond, CondError> {
        let column = r
            .opt::<String>("column")
            .ok()
            .flatten()
            .filter(|c| !c.is_empty())
            .ok_or(CondError::NoColumn(at))?;
        let op = r
            .opt::<String>("op")
            .ok()
            .flatten()
            .and_then(|o| CondOp::from_name(&o))
            .ok_or(CondError::Op { at })?;
        let value = r.present("value").unwrap_or(Value::Null);
        if op == CondOp::Matches {
            // a constant pattern is checked where the flow compiles
            match &value {
                Value::Str(p) if cached(&mut None, p).is_none() => {
                    return Err(CondError::Pattern { at });
                }
                _ => {}
            }
        }
        if op == CondOp::In {
            // a constant list is checked where the flow compiles
            Lookup::of(&value).map_err(|why| CondError::In { at, why })?;
        }
        if op == CondOp::Between {
            // a constant range is checked where the flow compiles: one that is no pair
            // would match no row and say nothing
            range_of(&value).map_err(|()| CondError::Between { at })?;
        }
        if self.values.len() >= MAX_CONDITIONS {
            return Err(CondError::Many);
        }
        let n = self.values.len();
        self.values.push(value);
        Ok(Cond { column, op, n })
    }

    /// How many conditions, groups' conditions counted: the ports `value.0` … `value.<n-1>`.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Every condition, in the order of its number.
    fn each(&self) -> impl Iterator<Item = &Cond> {
        self.items.iter().flat_map(|i| match i {
            Item::One(c) => std::slice::from_ref(c),
            Item::Group(_, g) => g.as_slice(),
        })
    }

    /// The first column a condition names that `columns` lacks.
    pub fn missing<'a>(&'a self, columns: &[String]) -> Option<&'a str> {
        self.each()
            .map(|c| c.column.as_str())
            .find(|c| !columns.iter().any(|x| x == c))
    }
}

/// `match` of a config (and of a sample on its port); absent: `all`.
pub fn match_of(v: Option<&Value>) -> Result<Match, CondError> {
    let Some(v) = v else {
        return Ok(Match::All);
    };
    match v {
        Value::Null => Ok(Match::All),
        Value::Str(s) => Match::from_name(s).ok_or(CondError::TopMatch),
        _ => Err(CondError::TopMatch),
    }
}

/// The conditions with their values in hand, ready for the rows of one table. Made for each
/// table: the values come from the ports.
pub struct Test<'a> {
    conds: &'a Conds,
    how: Match,
    values: Vec<Operand>,
}

/// A condition's value, read once for all rows.
enum Operand {
    Plain(Value),
    Range(Option<(f64, f64)>),
    Set(Lookup),
    /// The operand of a text operator; `None`: `null`, or a text past the bound.
    Text(Option<String>),
    Pattern(Option<regex::Regex>),
    Time(Option<i64>),
}

impl<'a> Test<'a> {
    /// `value_of(n)`: the value of condition `n` now (its port's sample, else its constant).
    /// Every operand is read here, once for all rows, and is bounded: `in` by
    /// [`MAX_IN_ITEMS`] and [`MAX_IN_TEXT`] (an error past them), `matches` by the pattern's
    /// bounds, the others take one value (a text operand past [`super::MAX_TEXT`] matches
    /// no row).
    pub fn new(
        conds: &'a Conds,
        how: Match,
        value_of: impl Fn(usize) -> Value,
    ) -> Result<Self, CondError> {
        let values = conds
            .each()
            .map(|c| {
                let v = value_of(c.n);
                Ok(match c.op {
                    CondOp::Between => {
                        Operand::Range(range_of(&v).map_err(|()| CondError::Range { n: c.n })?)
                    }
                    CondOp::In => Operand::Set(
                        Lookup::of(&v).map_err(|why| CondError::Operand { n: c.n, why })?,
                    ),
                    CondOp::Matches => Operand::Pattern(match &v {
                        Value::Null => None,
                        p => cached(&mut None, &text(p)).cloned(),
                    }),
                    CondOp::Before | CondOp::After => Operand::Time(time_of(&v)),
                    CondOp::Equals | CondOp::Contains | CondOp::StartsWith | CondOp::EndsWith => {
                        Operand::Text(match &v {
                            Value::Null => None,
                            v => bounded_text(v),
                        })
                    }
                    _ => Operand::Plain(v),
                })
            })
            .collect::<Result<_, CondError>>()?;
        Ok(Self { conds, how, values })
    }

    /// Whether `row` passes: every item (`all`) or one of them (`any`); no conditions pass
    /// every row.
    pub fn passes(&self, row: &BTreeMap<String, Value>) -> bool {
        let one = |c: &Cond| {
            let cell = row.get(&c.column).unwrap_or(&Value::Null);
            self.values.get(c.n).is_some_and(|v| holds(c.op, cell, v))
        };
        fn joined(how: Match, mut it: impl Iterator<Item = bool>) -> bool {
            match how {
                Match::All => it.all(|x| x),
                Match::Any => it.any(|x| x),
            }
        }
        if self.conds.is_empty() {
            return true;
        }
        joined(
            self.how,
            self.conds.items.iter().map(|i| match i {
                Item::One(c) => one(c),
                Item::Group(how, g) => g.is_empty() || joined(*how, g.iter().map(one)),
            }),
        )
    }
}

/// A value as a time, µs: a number, or a date text (UTC where it names no zone).
fn time_of(v: &Value) -> Option<i64> {
    super::date::date_of(v, &jiff::tz::TimeZone::UTC).map(|t| t.as_microsecond())
}

fn empty(cell: &Value) -> bool {
    matches!(cell, Value::Null) || matches!(cell, Value::Str(s) if s.is_empty())
}

/// Whether `cell op value` holds.
fn holds(op: CondOp, cell: &Value, value: &Operand) -> bool {
    let nums = |v: &Value| num(cell).zip(num(v)).map(|(a, b)| (a.f(), b.f()));
    // text operators: `null` matches nothing
    let cell_text = || (*cell != Value::Null).then(|| bounded_text(cell)).flatten();
    match (op, value) {
        (CondOp::IsEmpty, _) => empty(cell),
        (CondOp::HasValue, _) => !empty(cell),
        (CondOp::IsTrue, _) => *cell != Value::Null && truth(cell, false),
        (CondOp::IsFalse, _) => *cell != Value::Null && !truth(cell, true),
        (CondOp::Eq, Operand::Plain(v)) => same(cell, v),
        (CondOp::Ne, Operand::Plain(v)) => !same(cell, v),
        (CondOp::Lt, Operand::Plain(v)) => nums(v).is_some_and(|(a, b)| a < b),
        (CondOp::Le, Operand::Plain(v)) => nums(v).is_some_and(|(a, b)| a <= b),
        (CondOp::Gt, Operand::Plain(v)) => nums(v).is_some_and(|(a, b)| a > b),
        (CondOp::Ge, Operand::Plain(v)) => nums(v).is_some_and(|(a, b)| a >= b),
        (CondOp::Between, Operand::Range(Some((lo, hi)))) => {
            num(cell).is_some_and(|x| (*lo..=*hi).contains(&x.f()))
        }
        (CondOp::Equals, Operand::Text(Some(b))) => cell_text().is_some_and(|a| a == *b),
        (CondOp::Contains, Operand::Text(Some(b))) => {
            cell_text().is_some_and(|a| a.contains(b.as_str()))
        }
        (CondOp::StartsWith, Operand::Text(Some(b))) => {
            cell_text().is_some_and(|a| a.starts_with(b.as_str()))
        }
        (CondOp::EndsWith, Operand::Text(Some(b))) => {
            cell_text().is_some_and(|a| a.ends_with(b.as_str()))
        }
        (CondOp::Matches, Operand::Pattern(Some(re))) => {
            *cell != Value::Null && bounded_text(cell).is_some_and(|t| re.is_match(&t))
        }
        (CondOp::In, Operand::Set(items)) => items.has(cell),
        (CondOp::Before, Operand::Time(Some(t))) => time_of(cell).is_some_and(|c| c < *t),
        (CondOp::After, Operand::Time(Some(t))) => time_of(cell).is_some_and(|c| c > *t),
        // a value the operator cannot read matches no row
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(kv: &[(&str, Value)]) -> Value {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    }

    fn cond(column: &str, op: &str, value: Value) -> Value {
        map(&[
            ("column", column.into()),
            ("op", op.into()),
            ("value", value),
        ])
    }

    fn row(kv: &[(&str, Value)]) -> BTreeMap<String, Value> {
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect()
    }

    fn passes(list: Vec<Value>, how: Match, r: &BTreeMap<String, Value>) -> bool {
        let c = Conds::of(Some(Value::Array(list))).unwrap();
        Test::new(&c, how, |n| c.values[n].clone())
            .unwrap()
            .passes(r)
    }

    #[test]
    fn every_operator() {
        let r = row(&[
            ("kw", Value::Float(12.5)),
            ("name", "Pump A".into()),
            ("on", Value::Bool(true)),
            ("note", Value::Null),
            ("t", "2026-12-20T10:00:00Z".into()),
        ]);
        let yes = |c: &str, op: &str, v: Value| passes(vec![cond(c, op, v)], Match::All, &r);
        assert!(yes("kw", "eq", Value::Float(12.5)));
        assert!(yes("kw", "eq", "12.5".into()), "a number as text");
        assert!(yes("kw", "ne", Value::Int(3)));
        assert!(yes("kw", "lt", Value::Int(13)) && !yes("kw", "lt", Value::Float(12.5)));
        assert!(yes("kw", "le", Value::Float(12.5)));
        assert!(yes("kw", "gt", Value::Int(12)) && yes("kw", "ge", Value::Float(12.5)));
        let pair = |a: i64, b: i64| Value::Array(vec![Value::Int(a), Value::Int(b)]);
        assert!(yes("kw", "between", pair(12, 13)) && !yes("kw", "between", pair(13, 20)));
        assert!(
            yes(
                "kw",
                "between",
                Value::Array(vec!["12".into(), "13".into()])
            ),
            "numbers as text"
        );
        assert!(
            !yes("kw", "between", Value::Null),
            "no range yet matches nothing"
        );
        assert!(!yes("name", "gt", Value::Int(1)), "a text is no number");
        assert!(yes("name", "equals", "Pump A".into()) && !yes("name", "equals", "pump a".into()));
        assert!(yes("name", "contains", "ump".into()));
        assert!(yes("name", "starts_with", "Pump".into()) && yes("name", "ends_with", " A".into()));
        assert!(yes("name", "matches", "^Pump [A-C]$".into()));
        assert!(yes("name", "in", "Fan, Pump A".into()));
        assert!(yes(
            "kw",
            "in",
            Value::Array(vec![Value::Int(1), Value::Float(12.5)])
        ));
        assert!(yes("on", "is_true", Value::Null) && !yes("on", "is_false", Value::Null));
        assert!(!yes("note", "is_false", Value::Null), "null is neither");
        assert!(yes("note", "is_empty", Value::Null) && yes("kw", "has_value", Value::Null));
        assert!(
            yes("gone", "is_empty", Value::Null),
            "a cell the row lacks is null"
        );
        assert!(yes("t", "before", "2026-12-21".into()) && yes("t", "after", "2026-12-19".into()));
        assert!(!yes("t", "before", "not a date".into()));
        assert!(!yes("note", "contains", "".into()), "null matches no text");
    }

    /// The operand of `between` is `[low, high]`: a constant that is none is refused where
    /// the flow compiles, a value from a port that is none is the block's error. `null` is
    /// "no value yet" (the port gives it): no row matches, and nothing is refused.
    #[test]
    fn the_operand_of_between_is_a_pair() {
        let r = row(&[("kw", Value::Float(12.5))]);
        let wrong = [
            Value::Int(1),
            "1..5".into(),
            Value::Array(vec![Value::Int(1)]),
            Value::Array(vec![Value::Int(1), Value::Int(2), Value::Int(3)]),
            Value::Array(vec![Value::Int(1), "high".into()]),
            Value::Array(vec![Value::Null, Value::Int(2)]),
        ];
        for v in &wrong {
            let e = Conds::of(Some(Value::Array(vec![cond("kw", "between", v.clone())])));
            assert_eq!(
                e.err().map(|e| e.to_string()).as_deref(),
                Some("conditions[0].value: between takes [low, high], two numbers"),
                "{v:?}"
            );
        }
        // the value from its port
        let c = Conds::of(Some(Value::Array(vec![
            cond("kw", "gt", Value::Int(0)),
            cond("kw", "between", Value::Null),
        ])))
        .unwrap();
        assert!(!Test::new(&c, Match::All, |n| c.values[n].clone())
            .unwrap()
            .passes(&r));
        for v in &wrong {
            let e = Test::new(&c, Match::All, |n| [Value::Int(0), v.clone()][n].clone());
            assert_eq!(
                e.err().map(|e| e.to_string()).as_deref(),
                Some("value.1: between takes [low, high], two numbers"),
                "{v:?}"
            );
        }
        let pair = Value::Array(vec![Value::Int(12), Value::Int(13)]);
        assert!(
            Test::new(&c, Match::All, |n| [Value::Int(0), pair.clone()][n].clone())
                .unwrap()
                .passes(&r)
        );
    }

    /// The operand of `in` is bounded and read once: past a bound it is an error that says
    /// the limit, in a config and from a port.
    #[test]
    fn the_operand_of_in_is_bounded() {
        let r = row(&[("kw", Value::Float(12.5)), ("name", "Pump A".into())]);
        let many = |n: usize| Value::Array((0..n).map(|i| Value::UInt(i as u64)).collect());
        // at the bound it works, by number and by text
        let mut items = many(MAX_IN_ITEMS - 1);
        if let Value::Array(a) = &mut items {
            a.push("12.5".into());
        }
        assert!(passes(vec![cond("kw", "in", items)], Match::All, &r));
        assert!(passes(
            vec![cond("name", "in", "x, Pump A ,y".into())],
            Match::All,
            &r
        ));
        assert!(!passes(
            vec![cond("name", "in", Value::Null)],
            Match::All,
            &r
        ));
        assert!(passes(
            vec![cond("kw", "in", Value::Float(12.5))],
            Match::All,
            &r
        ));
        let zero = row(&[("kw", Value::Float(-0.0))]);
        assert!(passes(vec![cond("kw", "in", many(3))], Match::All, &zero));
        // a constant past a bound: refused where the flow compiles
        let said = |v: Value| {
            Conds::of(Some(Value::Array(vec![cond("kw", "in", v)])))
                .unwrap_err()
                .to_string()
        };
        assert_eq!(
            said(many(MAX_IN_ITEMS + 1)),
            "conditions[0].value: in takes at most 256 items, got 257"
        );
        assert_eq!(
            said(Value::Str("a,".repeat(MAX_IN_ITEMS))),
            "conditions[0].value: in takes at most 256 items, got 257"
        );
        assert_eq!(
            said(Value::Str("a".repeat(MAX_IN_TEXT + 1))),
            "conditions[0].value: in takes a text of at most 4096 bytes, got 4097"
        );
        assert_eq!(
            said(Value::Array(vec![Value::Str("a".repeat(MAX_IN_TEXT + 1))])),
            "conditions[0].value: an item of in is a text of at most 4096 bytes"
        );
        // a value from a port past a bound: an error for the table, no silent "no match"
        let c = Conds::of(Some(Value::Array(vec![
            cond("name", "equals", "x".into()),
            cond("kw", "in", Value::Null),
        ])))
        .unwrap();
        let e = Test::new(&c, Match::All, |_| many(10_000)).err().unwrap();
        assert_eq!(
            e.to_string(),
            "value.1: in takes at most 256 items, got 10000"
        );
        // the other operators take one bounded value: a text past the bound matches no row
        let long = Value::Str("P".repeat(crate::blocks::MAX_TEXT + 1));
        assert!(!passes(
            vec![cond("name", "contains", long.clone())],
            Match::All,
            &r
        ));
        // a constant pattern past its bound is refused where the flow compiles; one from a
        // port matches no row
        let pattern = |v: Value| Conds::of(Some(Value::Array(vec![cond("name", "matches", v)])));
        assert!(matches!(
            pattern(long.clone()),
            Err(CondError::Pattern { at: 0 })
        ));
        let c = pattern(Value::Null).unwrap();
        assert!(!Test::new(&c, Match::All, |_| long.clone())
            .unwrap()
            .passes(&r));
        assert!(matches!(
            Conds::of(Some(Value::Array(vec![cond("kw", "between", many(3))]))),
            Err(CondError::Between { at: 0 })
        ));
    }

    #[test]
    fn match_groups_numbers_and_refusals() {
        let r = row(&[("a", Value::Int(1)), ("b", Value::Int(2))]);
        let a = |v: i64| cond("a", "eq", Value::Int(v));
        let b = |v: i64| cond("b", "eq", Value::Int(v));
        assert!(passes(vec![a(1), b(2)], Match::All, &r));
        assert!(!passes(vec![a(1), b(3)], Match::All, &r));
        assert!(passes(vec![a(9), b(2)], Match::Any, &r));
        assert!(
            passes(vec![], Match::Any, &r),
            "no conditions pass every row"
        );
        // a = 1 and (b = 9 or b = 2)
        let group = |how: &str, c: Vec<Value>| {
            map(&[("match", how.into()), ("conditions", Value::Array(c))])
        };
        assert!(passes(
            vec![a(1), group("any", vec![b(9), b(2)])],
            Match::All,
            &r
        ));
        assert!(!passes(
            vec![a(1), group("all", vec![b(9), b(2)])],
            Match::All,
            &r
        ));
        // the numbers run through the list, a group's conditions in place
        let c = Conds::of(Some(Value::Array(vec![
            a(1),
            group("any", vec![b(9), b(2)]),
            a(5),
        ])))
        .unwrap();
        assert_eq!(c.len(), 4);
        assert_eq!(c.values[3], Value::Int(5));
        assert_eq!(c.missing(&["a".to_owned()]), Some("b"));
        // a value from a port replaces the constant
        let t = Test::new(&c, Match::Any, |n| {
            if n == 3 {
                Value::Int(1)
            } else {
                Value::Null
            }
        })
        .unwrap();
        assert!(t.passes(&r));
        for (bad, want) in [
            (Value::from("x"), "conditions: a list"),
            (
                Value::Array(vec![map(&[("op", "eq".into())])]),
                "conditions[0]: column required",
            ),
            (
                Value::Array(vec![cond("a", "=", Value::Null)]),
                "conditions[0].op: one of",
            ),
            (
                Value::Array(vec![group("any", vec![group("all", vec![])])]),
                "conditions[0]: a group holds conditions",
            ),
            (
                Value::Array(vec![group("some", vec![])]),
                "conditions[0].match: one of",
            ),
            (
                Value::Array(vec![cond("a", "matches", "(".into())]),
                "conditions[0].value: a pattern",
            ),
            (
                Value::Array((0..33).map(a).collect()),
                "conditions: at most 32",
            ),
        ] {
            let e = Conds::of(Some(bad)).unwrap_err().to_string();
            assert!(e.starts_with(want), "{e}");
        }
    }
}
