//! The register book of an outstation (ADR 0059 part 2): what an integrity
//! poll and a read of the device attributes say it has, one row per point
//! and per attribute, answered as a table `{columns, rows}`; and the rows
//! an operator picks, as a folder of points.

use crate::objects::{Attr, Data, Flags, Item, PointType, Raw};
use std::collections::BTreeMap;
use wyrm_core::{TypeCode, Value};
use wyrm_link_sdk::driver::branch::{Level, Node};

/// Rows of one book at most (the flow table value's bound).
pub const MAX_ROWS: usize = 10_000;

wyrm_core::name_enum! {
    /// Who may do what with a row's value.
    pub enum Access as "book access" without codec {
        Read => "r",
        ReadWrite => "rw",
        Write => "w",
        None => "-",
    }
}

/// One row of a book: typed fields, made into text only by [`table`].
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The point id it makes (`ai_7`), or `attr_<variation>`.
    pub id: String,
    /// The group and variation it came in.
    pub group: u8,
    pub variation: u8,
    /// The point it makes: type and index (`None`: an attribute).
    pub point: Option<(PointType, u32)>,
    pub flags: Flags,
    pub value: Value,
}

impl Row {
    /// `g30v1:7`, `g0v250`.
    pub fn address(&self) -> String {
        match self.point {
            Some((_, index)) => format!("g{}v{}:{index}", self.group, self.variation),
            None => self.variation_text(),
        }
    }

    /// `g30v1`.
    pub fn variation_text(&self) -> String {
        format!("g{}v{}", self.group, self.variation)
    }

    pub fn name(&self) -> String {
        match self.point {
            Some((ty, index)) => format!("{} {index}", ty.display()),
            None => attribute_name(self.variation),
        }
    }

    pub fn ty(&self) -> TypeCode {
        match (self.point, &self.value) {
            (Some((ty, _)), _) => type_code(ty),
            (None, Value::Str(_)) => TypeCode::String,
            (None, Value::Bytes(_)) => TypeCode::Binary,
            (None, _) => TypeCode::Number,
        }
    }

    pub fn access(&self) -> Access {
        match self.point {
            Some((PointType::BinaryOutput | PointType::AnalogOutput, _)) => Access::ReadWrite,
            _ => Access::Read,
        }
    }

    /// The flags set, by name (none for an attribute).
    pub fn flags_text(&self) -> String {
        match self.point {
            Some((ty, _)) => self.flags.text(ty),
            None => String::new(),
        }
    }

    /// The row's cells, in the table's column order.
    fn cells(&self) -> [(&'static str, Value); 10] {
        [
            ("id", Value::Str(self.id.clone())),
            ("address", Value::Str(self.address())),
            ("name", Value::Str(self.name())),
            ("type", Value::Str(self.ty().name().to_owned())),
            ("unit", Value::Str(String::new())),
            ("access", Value::Str(self.access().name().to_owned())),
            ("value", self.value.clone()),
            ("flags", Value::Str(self.flags_text())),
            ("variation", Value::Str(self.variation_text())),
            ("point", Value::Bool(self.point.is_some())),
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

/// The table's columns, in order: those of a row's cells.
pub fn columns() -> Vec<&'static str> {
    let blank = Row {
        id: String::new(),
        group: 0,
        variation: 0,
        point: None,
        flags: Flags::default(),
        value: Value::Null,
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

/// The point id of a type and index (`ai_7`).
pub fn point_id(ty: PointType, index: u32) -> String {
    format!("{}_{index}", ty.prefix())
}

/// A raw value as the tree shows it, before `scale` and `offset`.
pub fn raw_value(raw: Raw) -> Value {
    match raw {
        Raw::Bool(b) => Value::Bool(b),
        Raw::Double(d) => Value::UInt(u64::from(d.code())),
        Raw::Count(c) => Value::UInt(u64::from(c)),
        Raw::Int(i) => Value::Int(i64::from(i)),
        Raw::Float(f) => Value::Float(f),
    }
}

/// The type a point of `ty` has in the tree.
pub fn type_code(ty: PointType) -> TypeCode {
    match ty {
        PointType::BinaryInput | PointType::BinaryOutput => TypeCode::Bool,
        PointType::DoubleBitInput => TypeCode::Enum,
        _ => TypeCode::Number,
    }
}

/// The name of a device attribute variation (IEEE 1815-2012 A.1).
pub fn attribute_name(variation: u8) -> String {
    let known = match variation {
        209 => "Secure authentication version",
        210 => "Number of security statistics per association",
        211 => "Identification of support for user-specific attributes",
        212 => "Number of master-defined data set prototypes",
        213 => "Number of outstation-defined data set prototypes",
        214 => "Number of master-defined data sets",
        215 => "Number of outstation-defined data sets",
        216 => "Maximum number of binary output objects per request",
        217 => "Local timing accuracy",
        218 => "Duration of time accuracy",
        219 => "Support for analog output events",
        220 => "Maximum analog output index",
        221 => "Number of analog outputs",
        222 => "Support for binary output events",
        223 => "Maximum binary output index",
        224 => "Number of binary outputs",
        225 => "Support for frozen counter events",
        226 => "Support for frozen counters",
        227 => "Support for counter events",
        228 => "Maximum counter index",
        229 => "Number of counter points",
        230 => "Support for frozen analog inputs",
        231 => "Support for analog input events",
        232 => "Maximum analog input index",
        233 => "Number of analog input points",
        234 => "Support for double-bit binary input events",
        235 => "Maximum double-bit binary input index",
        236 => "Number of double-bit binary input points",
        237 => "Support for binary input events",
        238 => "Maximum binary input index",
        239 => "Number of binary input points",
        240 => "Maximum transmit fragment size",
        241 => "Maximum receive fragment size",
        242 => "Device manufacturer's software version",
        243 => "Device manufacturer's hardware version",
        245 => "User-assigned location name",
        246 => "User-assigned ID code/number",
        247 => "User-assigned device name",
        248 => "Device serial number",
        249 => "DNP3 subset and conformance",
        250 => "Device manufacturer's product name and model",
        252 => "Device manufacturer's name",
        _ => return format!("Attribute {variation}"),
    };
    known.to_owned()
}

/// The key of an attribute in `read_attributes` (`attr_250`).
pub fn attribute_key(variation: u8) -> String {
    format!("attr_{variation}")
}

pub fn attribute_value(a: &Attr) -> Value {
    match a {
        Attr::Text(t) => Value::Str(t.clone()),
        Attr::UInt(u) => Value::UInt(*u),
        Attr::Int(i) => Value::Int(*i),
        Attr::Float(f) => Value::Float(*f),
        Attr::Octets(b) => Value::Bytes(b.clone()),
    }
}

/// The rows of an integrity poll's static objects (events are left out)
/// and of the device attributes, in point type and index order, at most
/// [`MAX_ROWS`]; a point that came twice keeps its last object. Only the
/// rows kept are made.
pub fn rows(points: &[Item], attributes: &[Item]) -> Vec<Row> {
    let mut by_point: BTreeMap<(PointType, u32), (&Item, Raw, Flags)> = BTreeMap::new();
    for i in points {
        let Data::Point(v) = &i.data else { continue };
        if i.group != v.ty.static_group() {
            continue;
        }
        by_point.insert((v.ty, i.index), (i, v.raw, v.flags));
    }
    let point_rows = by_point
        .into_iter()
        .map(|((ty, index), (i, raw, flags))| Row {
            id: point_id(ty, index),
            group: i.group,
            variation: i.variation,
            point: Some((ty, index)),
            flags,
            value: match raw {
                Raw::Double(d) => Value::Str(d.name().to_owned()),
                raw => raw_value(raw),
            },
        });
    let attribute_rows = attributes.iter().filter_map(|i| match &i.data {
        Data::Attr(a) => Some(Row {
            id: attribute_key(i.variation),
            group: 0,
            variation: i.variation,
            point: None,
            flags: Flags::default(),
            value: attribute_value(a),
        }),
        _ => None,
    });
    point_rows.chain(attribute_rows).take(MAX_ROWS).collect()
}

/// Why a selection is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SelectError {
    #[error("select: an empty pattern")]
    Empty,
    #[error("select: no row of the book matches {0}")]
    NoMatch(String),
}

/// One pattern of `select`: a row id, or a prefix ending in `*`.
fn matches(pattern: &str, id: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => id.starts_with(prefix),
        None => pattern == id,
    }
}

/// The point rows `select` picks (`*`, `ai_*`, `bi_1,bo_*`), in book order,
/// and the patterns that picked none.
pub fn select<'a>(
    rows: &'a [Row],
    select: &str,
) -> Result<(Vec<&'a Row>, Vec<String>), SelectError> {
    let patterns: Vec<&str> = select.split(',').map(str::trim).collect();
    if patterns.iter().any(|p| p.is_empty()) {
        return Err(SelectError::Empty);
    }
    let picked: Vec<&Row> = rows
        .iter()
        .filter(|r| r.point.is_some() && patterns.iter().any(|p| matches(p, &r.id)))
        .collect();
    if picked.is_empty() {
        return Err(SelectError::NoMatch(select.to_owned()));
    }
    let unmatched = patterns
        .iter()
        .filter(|p| !rows.iter().any(|r| r.point.is_some() && matches(p, &r.id)))
        .map(|p| (*p).to_owned())
        .collect();
    Ok((picked, unmatched))
}

/// The params of the point a row makes.
pub fn point_params(ty: PointType, index: u32, poll_s: f64) -> BTreeMap<String, Value> {
    use wyrm_link_sdk::driver::ParamEnum;
    BTreeMap::from([
        ("type".to_owned(), Value::Str(ty.name().to_owned())),
        ("index".to_owned(), Value::UInt(u64::from(index))),
        ("poll_s".to_owned(), Value::Float(poll_s)),
    ])
}

/// A folder of points named `folder` with the points `points` (id →
/// params).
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
    use crate::objects::PointValue;

    fn item(g: u8, v: u8, index: u32, ty: PointType, raw: Raw) -> Item {
        Item {
            group: g,
            variation: v,
            index,
            data: Data::Point(PointValue {
                ty,
                raw,
                flags: Flags::ONLINE,
                time: None,
            }),
        }
    }

    #[test]
    fn rows_and_selection() {
        let points = vec![
            item(30, 1, 7, PointType::AnalogInput, Raw::Int(5)),
            item(1, 2, 0, PointType::BinaryInput, Raw::Bool(true)),
            // an event is no row
            item(32, 1, 8, PointType::AnalogInput, Raw::Int(5)),
            item(40, 1, 1, PointType::AnalogOutput, Raw::Int(2)),
        ];
        let attrs = vec![Item {
            group: 0,
            variation: 250,
            index: 0,
            data: Data::Attr(Attr::Text("Sim".into())),
        }];
        let rows = rows(&points, &attrs);
        let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, vec!["bi_0", "ai_7", "ao_1", "attr_250"]);
        assert_eq!(rows[1].address(), "g30v1:7");
        assert_eq!(rows[1].name(), "Analog input 7");
        assert_eq!(rows[2].access(), Access::ReadWrite);
        assert_eq!(rows[1].flags_text(), "ONLINE");
        assert_eq!(rows[3].address(), "g0v250");
        assert_eq!(rows[3].ty(), TypeCode::String);
        assert_eq!(rows[3].flags_text(), "");
        let t = table(&rows);
        let Value::Map(t) = t else { panic!() };
        let Some(Value::Array(r)) = t.get("rows") else {
            panic!()
        };
        let Value::Map(ai) = &r[1] else { panic!() };
        assert_eq!(ai.get("variation"), Some(&Value::Str("g30v1".into())));
        assert_eq!(ai.get("access"), Some(&Value::Str("r".into())));
        let (all, _) = select(&rows, "*").unwrap();
        assert_eq!(all.len(), 3, "attributes are no points");
        let (some, unmatched) = select(&rows, "ai_*, bi_0, cnt_*").unwrap();
        assert_eq!(
            some.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            vec!["bi_0", "ai_7"]
        );
        assert_eq!(unmatched, vec!["cnt_*".to_owned()]);
        assert_eq!(select(&rows, "x"), Err(SelectError::NoMatch("x".into())));
        assert_eq!(select(&rows, "ai_7,"), Err(SelectError::Empty));
    }

    #[test]
    fn rows_are_bounded() {
        let points: Vec<Item> = (0..u32::try_from(MAX_ROWS + 5).unwrap())
            .map(|i| item(30, 1, i, PointType::AnalogInput, Raw::Int(1)))
            .collect();
        let attrs = vec![Item {
            group: 0,
            variation: 250,
            index: 0,
            data: Data::Attr(Attr::Text("Sim".into())),
        }];
        let rows = rows(&points, &attrs);
        assert_eq!(rows.len(), MAX_ROWS);
        assert!(rows.iter().all(|r| r.point.is_some()));
    }
}
