//! The register book of a station (ADR 0059 part 2, ADR 0064): what a
//! general interrogation (and a counter interrogation) says it has, one
//! row per point, answered as a table `{columns, rows}`; and the rows an
//! operator picks, as a folder of points.

use crate::asdu::{Object, Quality, TypeId};
use crate::points::{Family, Raw, Sample};
use std::collections::BTreeMap;
use wyrm_core::Value;
use wyrm_link_sdk::driver::branch::{Level, Node};
use wyrm_link_sdk::driver::ParamEnum;

/// Rows of one book at most (the flow table value's bound).
pub const MAX_ROWS: usize = 10_000;

/// One row of a book.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub family: Family,
    pub ioa: u32,
    /// The ASDU type it came in.
    pub ty: TypeId,
    pub raw: Raw,
    pub q: Quality,
}

impl Row {
    /// `flt_4201`.
    pub fn id(&self) -> String {
        point_id(self.family, self.ioa)
    }

    /// `M_ME_NC_1:4201`.
    pub fn address(&self) -> String {
        format!("{}:{}", self.ty.name(), self.ioa)
    }

    /// `Float 4201`.
    pub fn name(&self) -> String {
        let ty = self.family.point_type().name().replace('_', " ");
        let mut chars = ty.chars();
        let ty: String = chars
            .next()
            .map(|c| c.to_uppercase().chain(chars).collect())
            .unwrap_or_default();
        format!("{ty} {}", self.ioa)
    }

    fn cells(&self) -> [(&'static str, Value); 9] {
        [
            ("id", Value::Str(self.id())),
            ("address", Value::Str(self.address())),
            ("name", Value::Str(self.name())),
            (
                "type",
                Value::Str(self.family.point_type().type_code().name().to_owned()),
            ),
            ("unit", Value::Str(String::new())),
            ("access", Value::Str("r".to_owned())),
            ("value", self.raw.value()),
            ("flags", Value::Str(self.q.text())),
            ("point", Value::Bool(true)),
        ]
    }

    pub fn to_value(&self) -> Value {
        Value::Map(
            self.cells()
                .into_iter()
                .map(|(k, v)| (k.to_owned(), v))
                .collect(),
        )
    }
}

/// The point id of a family and IOA (`sp_1001`).
pub fn point_id(family: Family, ioa: u32) -> String {
    format!("{}_{ioa}", family.prefix())
}

/// The table's columns, in order.
pub fn columns() -> Vec<&'static str> {
    let blank = Row {
        family: Family::Single,
        ioa: 0,
        ty: TypeId::MSpNa1,
        raw: Raw::Bool(false),
        q: Quality::GOOD,
    };
    blank.cells().into_iter().map(|(k, _v)| k).collect()
}

/// The book as a table value.
pub fn table(rows: &[Row]) -> Value {
    Value::Map(BTreeMap::from([
        (
            "columns".to_owned(),
            Value::Array(
                columns()
                    .into_iter()
                    .map(|c| Value::Str(c.to_owned()))
                    .collect(),
            ),
        ),
        (
            "rows".to_owned(),
            Value::Array(rows.iter().map(Row::to_value).collect()),
        ),
    ]))
}

/// The rows of an interrogation's process objects, by family and IOA, at
/// most [`MAX_ROWS`]; a point that came twice keeps its last object.
pub fn rows(objects: &[(TypeId, Object)]) -> Vec<Row> {
    let mut by_point: BTreeMap<(Family, u32), Row> = BTreeMap::new();
    for (ty, o) in objects {
        let Some(s) = Sample::of(*ty, &o.element) else {
            continue;
        };
        by_point.insert(
            (s.family, o.ioa),
            Row {
                family: s.family,
                ioa: o.ioa,
                ty: *ty,
                raw: s.raw,
                q: s.q,
            },
        );
    }
    by_point.into_values().take(MAX_ROWS).collect()
}

/// Why a selection is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SelectError {
    #[error("select: an empty pattern")]
    Empty,
    #[error("select: no row of the book matches {0}")]
    NoMatch(String),
}

fn matches(pattern: &str, id: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => id.starts_with(prefix),
        None => pattern == id,
    }
}

/// The rows `select` picks (`*`, `flt_*`, `sp_1001,dp_*`), in book order,
/// and the patterns that picked none.
pub fn select<'a>(
    rows: &'a [Row],
    select: &str,
) -> Result<(Vec<&'a Row>, Vec<String>), SelectError> {
    let patterns: Vec<&str> = select.split(',').map(str::trim).collect();
    if patterns.iter().any(|p| p.is_empty()) {
        return Err(SelectError::Empty);
    }
    let ids: Vec<String> = rows.iter().map(Row::id).collect();
    let picked: Vec<&Row> = rows
        .iter()
        .zip(&ids)
        .filter(|(_, id)| patterns.iter().any(|p| matches(p, id)))
        .map(|(r, _)| r)
        .collect();
    if picked.is_empty() {
        return Err(SelectError::NoMatch(select.to_owned()));
    }
    let unmatched = patterns
        .iter()
        .filter(|p| !ids.iter().any(|id| matches(p, id)))
        .map(|p| (*p).to_owned())
        .collect();
    Ok((picked, unmatched))
}

/// The params of the point a row makes.
pub fn point_params(family: Family, ioa: u32, poll_s: f64) -> BTreeMap<String, Value> {
    BTreeMap::from([
        (
            "type".to_owned(),
            Value::Str(family.point_type().name().to_owned()),
        ),
        ("ioa".to_owned(), Value::UInt(u64::from(ioa))),
        ("poll_s".to_owned(), Value::Float(poll_s)),
    ])
}

/// A folder named `folder` with the points `points` (id → params).
pub fn folder(folder: &str, points: BTreeMap<String, BTreeMap<String, Value>>) -> Node {
    Node {
        level: Level::Folder,
        name: folder.to_owned(),
        params: BTreeMap::new(),
        enabled: true,
        children: points
            .into_iter()
            .map(|(name, params)| Node {
                level: Level::Point,
                name,
                params,
                enabled: true,
                children: Vec::new(),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asdu::{Double, Element};

    fn obj(ioa: u32, element: Element) -> Object {
        Object {
            ioa,
            element,
            time: None,
        }
    }

    #[test]
    fn rows_and_selection() {
        let objects = vec![
            (
                TypeId::MMeNc1,
                obj(
                    4201,
                    Element::Float {
                        value: 1.5,
                        q: Quality::GOOD,
                    },
                ),
            ),
            (
                TypeId::MSpNa1,
                obj(
                    1001,
                    Element::Single {
                        on: true,
                        q: Quality::IV,
                    },
                ),
            ),
            (
                TypeId::MDpNa1,
                obj(
                    2001,
                    Element::Double {
                        state: Double::On,
                        q: Quality::GOOD,
                    },
                ),
            ),
            // the later object of a point wins
            (
                TypeId::MMeTf1,
                obj(
                    4201,
                    Element::Float {
                        value: 2.5,
                        q: Quality::GOOD,
                    },
                ),
            ),
        ];
        let rows = rows(&objects);
        let ids: Vec<String> = rows.iter().map(Row::id).collect();
        assert_eq!(ids, vec!["sp_1001", "dp_2001", "flt_4201"]);
        assert_eq!(rows[2].address(), "M_ME_TF_1:4201");
        assert_eq!(rows[2].name(), "Float 4201");
        assert_eq!(rows[0].q.text(), "IV");
        assert_eq!(rows[1].raw.value(), Value::Str("on".into()));
        let (some, unmatched) = select(&rows, "flt_*, sp_1001, it_*").unwrap();
        assert_eq!(some.len(), 2);
        assert_eq!(unmatched, vec!["it_*".to_owned()]);
        assert_eq!(select(&rows, "x"), Err(SelectError::NoMatch("x".into())));
        assert_eq!(select(&rows, "sp_1001,"), Err(SelectError::Empty));
        let t = table(&rows);
        let Value::Map(t) = t else { panic!() };
        assert!(t.contains_key("columns"));
    }
}
