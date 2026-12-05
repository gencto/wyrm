//! The register book of a meter (ADR 0059 part 2, part 4): the object
//! list of the current association (attribute 2 of `0.0.40.0.0.255`,
//! class 15) as rows, the values of the first objects read with it, the
//! table the `read_register_book` action answers, and the rows a
//! `create_from_book` selection picks.

use crate::axdr::Data;
use crate::convert;
use crate::obis::{self, ClassId, Obis};
use std::collections::{BTreeMap, HashSet};
use thiserror::Error;
use wyrm_core::Value;

/// Rows of a book at most (the flow table value's bound).
pub const MAX_ROWS: usize = 10_000;

wyrm_core::name_enum! {
    /// The type of a row's value.
    pub enum RowType as "row type" without codec {
        Number => "number",
        Bool => "bool",
        Text => "string",
        Enum => "enum",
        Map => "map",
    }
}

wyrm_core::name_enum! {
    /// What the association may do with a row's value attribute.
    pub enum Access as "access" without codec {
        Read => "r",
        ReadWrite => "rw",
        Write => "w",
        None => "-",
    }
}

impl Access {
    /// From an `attribute_access_item.access_mode` (Blue Book, class 15):
    /// 0 no access, 1 read, 2 write, 3 read and write, 4–6 the same with
    /// authentication.
    pub fn of_mode(mode: u8) -> Access {
        match mode {
            1 | 4 => Access::Read,
            2 | 5 => Access::Write,
            3 | 6 => Access::ReadWrite,
            _ => Access::None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum BookError {
    #[error("the object list is not an array of object_list_element")]
    NotAList,
    #[error("select {0:?}: no row of the book with a point matches")]
    NothingSelected(String),
    #[error("select: {0:?} is no row id or pattern")]
    BadPattern(String),
}

/// One `object_list_element`.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub class_id: ClassId,
    pub version: u8,
    pub obis: Obis,
    /// The access to the value attribute (2), `None` when not listed.
    pub access: Access,
}

/// Read the object list.
pub fn entries(list: &Data) -> Result<Vec<Entry>, BookError> {
    let Data::Array(items) = list else {
        return Err(BookError::NotAList);
    };
    items.iter().map(entry).collect()
}

fn entry(d: &Data) -> Result<Entry, BookError> {
    let [Data::LongUnsigned(class_id), Data::Unsigned(version), Data::OctetString(ln), rights @ ..] =
        d.items().ok_or(BookError::NotAList)?
    else {
        return Err(BookError::NotAList);
    };
    let obis = Obis::from_slice(ln).ok_or(BookError::NotAList)?;
    let access = rights
        .first()
        .and_then(Data::items)
        .and_then(|r| r.first())
        .and_then(Data::items)
        .and_then(|attrs| attrs.iter().find_map(value_access))
        .unwrap_or(Access::None);
    Ok(Entry {
        class_id: ClassId(*class_id),
        version: *version,
        obis,
        access,
    })
}

/// The access of attribute 2 in one `attribute_access_item`.
fn value_access(item: &Data) -> Option<Access> {
    match item.items()? {
        [Data::Integer(2), Data::Enum(mode), ..] => Some(Access::of_mode(*mode)),
        _ => None,
    }
}

/// One row of a book.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The point id it makes: the OBIS code with dots.
    pub id: String,
    pub obis: Obis,
    pub class_id: ClassId,
    pub version: u8,
    pub name: String,
    pub ty: RowType,
    pub unit: String,
    pub access: Access,
    pub value: Option<Value>,
    /// A point can be made of it (its value attribute 2).
    pub point: bool,
}

impl Row {
    /// `3/1.0.1.8.0.255/2`.
    pub fn address(&self) -> String {
        format!("{}/{}/2", self.class_id, self.obis)
    }
}

/// The classes whose objects are read with the book (value and scaler).
pub fn with_value(class_id: ClassId) -> bool {
    class_id == ClassId::DATA || class_id == ClassId::CLOCK || class_id.is_register()
}

/// What was read of an object with the book: its value and its
/// `(scaler, unit)`.
#[derive(Debug, Clone, Default)]
pub struct Read {
    pub value: Option<Data>,
    pub scaler_unit: Option<(i8, u8)>,
}

fn row_type(class_id: ClassId, value: Option<&Data>) -> RowType {
    match (class_id, value) {
        (c, _) if c.is_register() => RowType::Number,
        (ClassId::CLOCK, _) => RowType::Text,
        (ClassId::DISCONNECT_CONTROL, _) => RowType::Bool,
        (_, Some(Data::Bool(_))) => RowType::Bool,
        (_, Some(Data::Enum(_))) => RowType::Enum,
        (_, Some(Data::Array(_) | Data::Structure(_))) | (ClassId::PROFILE_GENERIC, _) => {
            RowType::Map
        }
        (_, Some(d)) if d.as_i128().is_some() => RowType::Number,
        (_, Some(Data::Float32(_) | Data::Float64(_))) => RowType::Number,
        _ => RowType::Text,
    }
}

/// The rows of `entries` with what was read of them (by index).
pub fn rows(entries: &[Entry], read: &BTreeMap<usize, Read>) -> Vec<Row> {
    let mut seen = HashSet::new();
    entries
        .iter()
        .take(MAX_ROWS)
        .enumerate()
        .map(|(i, e)| {
            let got = read.get(&i);
            let value = got.and_then(|r| r.value.as_ref());
            let (scaler, unit) = got
                .and_then(|r| r.scaler_unit)
                .map_or((0, None), |(s, u)| (s, obis::unit_symbol(u)));
            let mut id = e.obis.to_string();
            let mut n = 2;
            while !seen.insert(id.clone()) {
                id = format!("{}_{n}", e.obis);
                n += 1;
            }
            Row {
                id,
                obis: e.obis,
                class_id: e.class_id,
                version: e.version,
                name: e
                    .obis
                    .name()
                    .unwrap_or_else(|| obis::class_name(e.class_id))
                    .to_owned(),
                ty: row_type(e.class_id, value),
                unit: unit.unwrap_or("").to_owned(),
                access: e.access,
                value: value.map(|d| convert::scaled(d, scaler)),
                point: obis::value_attribute(e.class_id).is_some(),
            }
        })
        .collect()
}

wyrm_core::name_enum! {
    /// The columns of a book table, in their order.
    pub enum Column as "book column" without codec {
        Id => "id",
        Address => "address",
        Name => "name",
        ClassId => "class_id",
        Version => "version",
        Type => "type",
        Unit => "unit",
        Access => "access",
        Value => "value",
        Point => "point",
    }
}

impl Row {
    fn cell(&self, c: Column) -> Value {
        match c {
            Column::Id => Value::Str(self.id.clone()),
            Column::Address => Value::Str(self.address()),
            Column::Name => Value::Str(self.name.clone()),
            Column::ClassId => Value::UInt(u64::from(self.class_id.0)),
            Column::Version => Value::UInt(u64::from(self.version)),
            Column::Type => Value::from(self.ty.name()),
            Column::Unit => Value::Str(self.unit.clone()),
            Column::Access => Value::from(self.access.name()),
            Column::Value => self.value.clone().unwrap_or(Value::Null),
            Column::Point => Value::Bool(self.point),
        }
    }
}

/// A table `{columns, rows}` of `columns` and rows of cells by column
/// name, as a map (an answer may add keys of its own).
pub fn table_map(columns: Vec<String>, rows: Vec<Value>) -> BTreeMap<String, Value> {
    BTreeMap::from([
        (
            "columns".to_owned(),
            Value::Array(columns.into_iter().map(Value::Str).collect()),
        ),
        ("rows".to_owned(), Value::Array(rows)),
    ])
}

/// A table value `{columns, rows}`.
pub fn table_value(columns: Vec<String>, rows: Vec<Value>) -> Value {
    Value::Map(table_map(columns, rows))
}

/// The book as a table value `{columns, rows}`.
pub fn table(rows: &[Row]) -> Value {
    let rows = rows
        .iter()
        .map(|r| {
            Value::Map(
                Column::ALL
                    .iter()
                    .map(|c| (c.name().to_owned(), r.cell(*c)))
                    .collect(),
            )
        })
        .collect();
    table_value(
        Column::ALL.iter().map(|c| c.name().to_owned()).collect(),
        rows,
    )
}

/// One pattern of a selection: a row id, or a prefix ending in `*`.
enum Pattern {
    All,
    Exact(String),
    Prefix(String),
}

fn patterns(select: &str) -> Result<Vec<Pattern>, BookError> {
    let select = select.trim();
    if select.is_empty() || select == "*" {
        return Ok(vec![Pattern::All]);
    }
    select
        .split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| {
            let ok = |s: &str| {
                s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
            };
            match p.strip_suffix('*') {
                Some("") => Ok(Pattern::All),
                Some(pre) if ok(pre) => Ok(Pattern::Prefix(pre.to_owned())),
                None if ok(p) => Ok(Pattern::Exact(p.to_owned())),
                _ => Err(BookError::BadPattern(p.to_owned())),
            }
        })
        .collect()
}

/// The rows with a point that `select` picks: `*` (every one), or
/// comma-separated row ids, each may end in `*` (`1.0.1.8.*`).
pub fn select<'a>(rows: &'a [Row], select: &str) -> Result<Vec<&'a Row>, BookError> {
    let pats = patterns(select)?;
    let picked: Vec<&Row> = rows
        .iter()
        .filter(|r| r.point)
        .filter(|r| {
            pats.iter().any(|p| match p {
                Pattern::All => true,
                Pattern::Exact(id) => &r.id == id,
                Pattern::Prefix(pre) => r.id.starts_with(pre.as_str()),
            })
        })
        .collect();
    if picked.is_empty() {
        return Err(BookError::NothingSelected(select.to_owned()));
    }
    Ok(picked)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(class_id: u16, ln: [u8; 6], mode: u8) -> Data {
        Data::Structure(vec![
            Data::LongUnsigned(class_id),
            Data::Unsigned(0),
            Data::OctetString(ln.to_vec()),
            Data::Structure(vec![
                Data::Array(vec![
                    Data::Structure(vec![Data::Integer(1), Data::Enum(1), Data::Null]),
                    Data::Structure(vec![Data::Integer(2), Data::Enum(mode), Data::Null]),
                ]),
                Data::Array(vec![]),
            ]),
        ])
    }

    #[test]
    fn rows_and_selection() {
        let list = Data::Array(vec![
            element(3, [1, 0, 1, 8, 0, 255], 1),
            element(3, [1, 0, 1, 8, 1, 255], 3),
            element(7, [1, 0, 99, 1, 0, 255], 1),
            element(1, [0, 0, 96, 14, 0, 255], 3),
        ]);
        let e = entries(&list).unwrap();
        assert_eq!(e[1].access, Access::ReadWrite);
        let read = BTreeMap::from([(
            0,
            Read {
                value: Some(Data::DoubleLongUnsigned(12345)),
                scaler_unit: Some((-1, 30)),
            },
        )]);
        let r = rows(&e, &read);
        assert_eq!(r[0].id, "1.0.1.8.0.255");
        assert_eq!(r[0].address(), "3/1.0.1.8.0.255/2");
        assert_eq!(r[0].unit, "Wh");
        assert_eq!(r[0].value, Some(Value::Float(1234.5)));
        assert_eq!(r[0].name, "Active energy import (+A), total");
        assert!(!r[2].point);
        assert_eq!(select(&r, "*").unwrap().len(), 3);
        assert_eq!(select(&r, "1.0.1.8.*").unwrap().len(), 2);
        assert_eq!(
            select(&r, "0.0.96.14.0.255, 1.0.1.8.0.255").unwrap().len(),
            2
        );
        assert!(select(&r, "1.0.99.1.0.255").is_err());
        assert!(select(&r, "a b").is_err());
        assert!(entries(&Data::Null).is_err());
        let t = table(&r);
        assert!(matches!(t, Value::Map(_)));
    }
}
