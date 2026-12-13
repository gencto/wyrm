//! The register book of a meter (ADR 0059 part 2): one row per record of
//! every telegram of a read cycle, plus the fields of the fixed data
//! header, and the folder of points `create_from_book` makes of the rows
//! it picks.
//!
//! A row's `id` is the point id it makes, built from the record so that a
//! second read makes the same ids: what is measured and its unit
//! (`energy_wh`, `flow_temperature_c`), then the storage number (`_s1`),
//! tariff (`_t2`), subunit (`_u1`) and function (`_max`, `_min`, `_err`)
//! when they are not 0 or instantaneous. A second row with the same id
//! gains `_2`, a third `_3`. Header fields are `hdr_<field>`.

use crate::bus::Cycle;
use crate::records::{Function, Header, Record};
use crate::units::slug;
use std::collections::{BTreeMap, HashMap};
use wyrm_core::Value;

/// Most rows of one book (the table value's bound).
pub const MAX_ROWS: usize = 10_000;

wyrm_core::name_enum! {
    /// A field of the fixed data header a point can read (`hdr.<field>`).
    pub enum HdrField as "header field" without codec {
        Id => "id",
        Manufacturer => "manufacturer",
        Version => "version",
        Medium => "medium",
        AccessNumber => "access_number",
        Status => "status",
    }
}

wyrm_core::name_enum! {
    /// The type of a row's value.
    pub enum RowType as "row type" without codec {
        Number => "number",
        Text => "string",
    }
}

impl HdrField {
    /// The prefix of a header field in a point's `record`.
    pub const PREFIX: &'static str = "hdr.";

    fn display(self) -> &'static str {
        match self {
            HdrField::Id => "Identification number",
            HdrField::Manufacturer => "Manufacturer",
            HdrField::Version => "Version",
            HdrField::Medium => "Medium",
            HdrField::AccessNumber => "Access number",
            HdrField::Status => "Status",
        }
    }

    /// Its values are text.
    pub fn is_text(self) -> bool {
        matches!(
            self,
            HdrField::Id | HdrField::Manufacturer | HdrField::Medium
        )
    }

    /// The field of `h`; `None` when a short header does not carry it.
    pub fn value(self, h: &Header) -> Option<Value> {
        let ident = h.ident.as_ref();
        Some(match self {
            HdrField::Id => Value::Str(ident?.id.to_string()),
            HdrField::Manufacturer => Value::Str(ident?.manufacturer.to_string()),
            HdrField::Version => Value::UInt(ident?.version.into()),
            HdrField::Medium => Value::Str(ident?.medium.name().to_owned()),
            HdrField::AccessNumber => Value::UInt(h.access.into()),
            HdrField::Status => Value::UInt(h.status.into()),
        })
    }
}

/// What a row of a data record says of it (not of manufacturer data or
/// a header field).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordInfo {
    pub function: Function,
    pub storage: u64,
    pub tariff: u32,
    pub subunit: u32,
}

/// One row of a book.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The point id it makes.
    pub id: String,
    /// The record's DIB+VIB in hex, or `hdr.<field>`.
    pub address: String,
    pub name: String,
    pub record: Option<RecordInfo>,
    /// The telegram it came in, from 1.
    pub telegram: u32,
    /// The n-th record with this address in the cycle, from 1.
    pub occurrence: u32,
    pub ty: RowType,
    pub unit: String,
    pub value: Value,
    /// A point can be made of it (not of manufacturer data).
    pub point: bool,
}

/// A meter's book.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Book {
    pub rows: Vec<Row>,
    /// The meter had more telegrams than the device reads.
    pub truncated: bool,
}

wyrm_core::name_enum! {
    /// The columns of a book's table, in order.
    pub enum Column as "book column" without codec {
        Id => "id",
        Address => "address",
        Name => "name",
        Function => "function",
        Storage => "storage",
        Tariff => "tariff",
        Subunit => "subunit",
        Telegram => "telegram",
        Occurrence => "occurrence",
        Type => "type",
        Unit => "unit",
        Value => "value",
        Access => "access",
        Point => "point",
    }
}

fn function_suffix(f: Function) -> &'static str {
    match f {
        Function::Instant => "",
        Function::Max => "_max",
        Function::Min => "_min",
        Function::Error => "_err",
    }
}

fn function_text(f: Function) -> &'static str {
    match f {
        Function::Instant => "",
        Function::Max => ", maximum",
        Function::Min => ", minimum",
        Function::Error => ", value during error",
    }
}

/// The id and name of a record's row (before duplicates are counted).
fn naming(r: &Record) -> (String, String) {
    let a = &r.address;
    if a.is_manufacturer() {
        return ("manufacturer_data".into(), "Manufacturer data".into());
    }
    let mut id = slug(&a.desc);
    let unit = slug(&a.unit);
    if !unit.is_empty() {
        id.push('_');
        id.push_str(&unit);
    }
    let mut name = a.desc.to_string();
    if a.storage > 0 {
        id.push_str(&format!("_s{}", a.storage));
        name.push_str(&format!(", storage {}", a.storage));
    }
    if a.tariff > 0 {
        id.push_str(&format!("_t{}", a.tariff));
        name.push_str(&format!(", tariff {}", a.tariff));
    }
    if a.subunit > 0 {
        id.push_str(&format!("_u{}", a.subunit));
        name.push_str(&format!(", subunit {}", a.subunit));
    }
    id.push_str(function_suffix(a.function));
    name.push_str(function_text(a.function));
    if id.is_empty() {
        id.push_str("value");
    }
    (id, name)
}

/// The book of a read cycle.
pub fn build(cycle: &Cycle) -> Book {
    let mut rows = Vec::new();
    if let Some(first) = cycle.telegrams.first() {
        for f in HdrField::ALL {
            if let Some(value) = f.value(&first.header) {
                rows.push(Row {
                    id: format!("hdr_{}", f.name()),
                    address: format!("{}{}", HdrField::PREFIX, f.name()),
                    name: f.display().into(),
                    record: None,
                    telegram: 1,
                    occurrence: 1,
                    ty: if f.is_text() {
                        RowType::Text
                    } else {
                        RowType::Number
                    },
                    unit: String::new(),
                    value,
                    point: true,
                });
            }
        }
    }
    let mut seen_ids: HashMap<String, u32> = HashMap::new();
    let mut seen_addresses: HashMap<&[u8], u32> = HashMap::new();
    for (n, t) in cycle.telegrams.iter().enumerate() {
        let telegram = u32::try_from(n + 1).unwrap_or(u32::MAX);
        for r in &t.records {
            if rows.len() >= MAX_ROWS {
                break;
            }
            let (base, name) = naming(r);
            let count = seen_ids.entry(base.clone()).or_insert(0);
            *count += 1;
            let id = if *count == 1 {
                base
            } else {
                format!("{base}_{count}")
            };
            let occurrence = seen_addresses.entry(&r.address.bytes).or_insert(0);
            *occurrence += 1;
            let a = &r.address;
            rows.push(Row {
                id,
                address: a.hex(),
                name,
                record: (!a.is_manufacturer()).then_some(RecordInfo {
                    function: a.function,
                    storage: a.storage,
                    tariff: a.tariff,
                    subunit: a.subunit,
                }),
                telegram,
                occurrence: *occurrence,
                ty: if a.is_text() {
                    RowType::Text
                } else {
                    RowType::Number
                },
                unit: a.unit.to_string(),
                value: r.value().unwrap_or(Value::Null),
                point: !a.is_manufacturer(),
            });
        }
    }
    Book {
        rows,
        truncated: cycle.truncated,
    }
}

fn opt<T: Into<Value>>(v: Option<T>) -> Value {
    v.map_or(Value::Null, Into::into)
}

impl Row {
    fn to_value(&self) -> Value {
        let cells: [Value; 14] = [
            Value::Str(self.id.clone()),
            Value::Str(self.address.clone()),
            Value::Str(self.name.clone()),
            opt(self.record.map(|r| r.function.name())),
            opt(self.record.map(|r| r.storage)),
            opt(self.record.map(|r| u64::from(r.tariff))),
            opt(self.record.map(|r| u64::from(r.subunit))),
            Value::UInt(self.telegram.into()),
            Value::UInt(self.occurrence.into()),
            Value::Str(self.ty.name().to_owned()),
            Value::Str(self.unit.clone()),
            self.value.clone(),
            Value::Str("r".into()),
            Value::Bool(self.point),
        ];
        Value::Map(
            Column::ALL
                .iter()
                .zip(cells)
                .map(|(k, v)| (k.name().to_owned(), v))
                .collect(),
        )
    }
}

impl Book {
    /// The book as a table value `{columns, rows}` (and `truncated`).
    pub fn table(&self) -> Value {
        Value::Map(BTreeMap::from([
            (
                "columns".to_owned(),
                Value::Array(
                    Column::ALL
                        .iter()
                        .map(|c| Value::Str(c.name().into()))
                        .collect(),
                ),
            ),
            (
                "rows".to_owned(),
                Value::Array(self.rows.iter().map(Row::to_value).collect()),
            ),
            ("truncated".to_owned(), Value::Bool(self.truncated)),
        ]))
    }

    /// The rows `select` picks that make points: `*` (or nothing) for all,
    /// else ids separated by commas, each may end in `*` (a prefix).
    pub fn select(&self, select: &str) -> Vec<&Row> {
        let pats: Vec<&str> = select
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .collect();
        let all = pats.is_empty() || pats.contains(&"*");
        self.rows
            .iter()
            .filter(|r| r.point)
            .filter(|r| {
                all || pats.iter().any(|p| match p.strip_suffix('*') {
                    Some(prefix) => r.id.starts_with(prefix),
                    None => r.id == *p,
                })
            })
            .collect()
    }
}

/// The branch of a folder `name` with a point for each of `rows`, polled
/// every `poll_s` (the import format of `wyrm-driver-branch/1`).
pub fn folder(driver: &str, name: &str, rows: &[&Row], poll_s: f64) -> Value {
    let point = |r: &&Row| {
        let mut params = BTreeMap::from([
            ("record".to_owned(), Value::Str(r.address.clone())),
            ("poll_s".to_owned(), Value::Float(poll_s)),
        ]);
        if !r.address.starts_with(HdrField::PREFIX) {
            params.insert("occurrence".to_owned(), Value::UInt(r.occurrence.into()));
        }
        Value::Map(BTreeMap::from([
            ("kind".to_owned(), Value::Str("point".into())),
            ("name".to_owned(), Value::Str(r.id.clone())),
            ("params".to_owned(), Value::Map(params)),
        ]))
    };
    Value::Map(BTreeMap::from([
        (
            "format".to_owned(),
            Value::Str(wyrm_link_sdk::driver::branch::FORMAT.into()),
        ),
        ("driver".to_owned(), Value::Str(driver.into())),
        ("kind".to_owned(), Value::Str("folder".into())),
        ("name".to_owned(), Value::Str(name.into())),
        (
            "children".to_owned(),
            Value::Array(rows.iter().map(point).collect()),
        ),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Ci;
    use crate::records::parse_telegram;

    fn hex(s: &str) -> Vec<u8> {
        wyrm_core::hex::decode(&s.replace(' ', "")).unwrap()
    }

    #[test]
    fn rows_ids_and_selection() {
        // the documentation's example, then the same energy twice more
        let t = parse_telegram(
            2,
            Ci::Long { msb: false },
            hex("78 56 34 12 24 40 01 07 55 00 00 00 \
                 03 13 15 31 00 DA 02 3B 13 01 8B 60 04 37 18 02 \
                 04 06 01 00 00 00 04 06 02 00 00 00 0F AA"),
        )
        .unwrap();
        let book = build(&Cycle {
            telegrams: vec![t],
            truncated: false,
        });
        let ids: Vec<&str> = book.rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "hdr_id",
                "hdr_manufacturer",
                "hdr_version",
                "hdr_medium",
                "hdr_access_number",
                "hdr_status",
                "volume_m3",
                "volume_flow_m3_h_s5_max",
                "energy_wh_t2_u1",
                "energy_wh",
                "energy_wh_2",
                "manufacturer_data",
            ]
        );
        let e2 = &book.rows[10];
        assert_eq!((e2.address.as_str(), e2.occurrence), ("0406", 2));
        assert_eq!(e2.value, Value::Int(2000));
        assert_eq!(book.rows[7].name, "Volume flow, storage 5, maximum");
        assert!(!book.rows[11].point);
        let picked: Vec<&str> = book
            .select("energy_*, hdr_id")
            .iter()
            .map(|r| r.id.as_str())
            .collect();
        assert_eq!(
            picked,
            ["hdr_id", "energy_wh_t2_u1", "energy_wh", "energy_wh_2"]
        );
        assert_eq!(book.select("*").len(), 11);
        assert!(book.select("nothing").is_empty());
        let Value::Map(table) = book.table() else {
            panic!()
        };
        let Some(Value::Array(rows)) = table.get("rows") else {
            panic!()
        };
        assert_eq!(rows.len(), 12);
    }
}
