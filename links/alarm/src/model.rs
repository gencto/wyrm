//! The link's data (ADR 0034 "Model"): classes, watches and records, and their forms in the
//! store (CBOR of a `Value` map), in action answers and in the rows sinks take (JSON text).

use std::collections::BTreeMap;

use wyrm_core::decode::{ArgValue, DecodeError, Fault, Record as Fields};
use wyrm_core::keyspace::Section;
use wyrm_core::{Status, Value};
use wyrm_link_api::{AppError, Dot, Rights};

use crate::algo::{value_text, Algorithm};
use crate::limits::{MAX_ESCALATION_S, MAX_INHIBIT_S, MAX_VALUE_TEXT};
use crate::Micros;

pub type Map = BTreeMap<String, Value>;

/// The export format of a class and the JSON form of a record.
pub const CLASS_FORMAT: &str = "wyrm-alarm-class/1";
pub const RECORD_FORMAT: &str = "wyrm-alarm/1";

pub fn invalid(field: &str, rule: impl std::fmt::Display) -> AppError {
    AppError::new(Status::InvalidParameter, format!("{field}: {rule}"))
}

// ---------- reading stored maps (the store, an import, the link's params) ----------
//
// An action's arguments are never read here: each action has its struct (`crate::actions`).
// A stored or imported map is read into its struct by one reader per shape over
// `wyrm_core::decode::Record` (here `Fields`, beside the alarm's own `Record`): a name the
// reader does not know is left (a store or an export of another version), a known one of
// the wrong type is refused with its path (docs/rust-rules.md rule 7).

/// A refused field of a stored or imported map, as the link answers it
/// (`watches[0].to_alarm_s: expected a whole number …`).
pub fn refused(e: DecodeError) -> AppError {
    AppError::new(Status::InvalidParameter, e.to_string())
}

/// An instant stored as a whole number of µs (CBOR gives a positive one back as unsigned).
fn instant(v: &mut Value) -> Result<Micros, Fault> {
    Micros::from_value(v)
}

/// An RFC 3339 instant (`2026-11-04T17:00:00Z`).
pub fn rfc3339(t: Micros) -> Value {
    match jiff::Timestamp::from_microsecond(t) {
        Ok(ts) => Value::Str(ts.to_string()),
        Err(_) => Value::Null,
    }
}

fn opt_rfc3339(t: Option<Micros>) -> Value {
    t.map_or(Value::Null, rfc3339)
}

/// An RFC 3339 instant, or a date (its midnight UTC).
pub fn parse_instant(s: &str) -> Option<Micros> {
    let s = s.trim();
    if let Ok(t) = s.parse::<jiff::Timestamp>() {
        return Some(t.as_microsecond());
    }
    let d: jiff::civil::Date = s.parse().ok()?;
    d.to_zoned(jiff::tz::TimeZone::UTC)
        .ok()
        .map(|z| z.timestamp().as_microsecond())
}

/// `<from>/<to>` (or `<from>..<to>`), from before to.
pub fn parse_timerange(s: &str) -> Result<(Micros, Micros), AppError> {
    let bad = || {
        invalid(
            "timerange",
            format!("expected <from>/<to> in RFC 3339, from before to, got {s:?}"),
        )
    };
    let (a, b) = s
        .split_once("..")
        .or_else(|| s.split_once('/'))
        .ok_or_else(bad)?;
    let (from, to) = (
        parse_instant(a).ok_or_else(bad)?,
        parse_instant(b).ok_or_else(bad)?,
    );
    if from >= to {
        return Err(bad());
    }
    Ok((from, to))
}

// ---------- alarm types ----------

wyrm_core::name_enum! {
    /// The type of an alarm record, in the order an action's `type` lists them.
    pub enum AlarmType as "alarm type" without codec {
        Alert => "alert",
        Warning => "warning",
        Fault => "fault",
    }
}

impl AlarmType {
    /// From a stored or imported value: its name, or its index.
    pub fn parse(v: &Value) -> Option<Self> {
        match v {
            Value::Str(s) => Self::from_name(s),
            Value::UInt(_) | Value::Int(_) | Value::Float(_) => v
                .to_int::<usize>()
                .ok()
                .and_then(|i| Self::ALL.get(i).copied()),
            _ => None,
        }
    }

    /// The type a stored or imported map names: its name, or its index.
    fn field(v: &mut Value) -> Result<Self, Fault> {
        Self::parse(v).ok_or(Fault::Type("alert, warning or fault"))
    }
}

// ---------- records ----------

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub t: Micros,
    pub by: String,
    pub text: String,
}

/// One alarm record.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub id: u64,
    pub class: String,
    /// The watch that raised it; none for `raise`.
    pub watch: Option<String>,
    pub source: String,
    pub ty: AlarmType,
    pub message: String,
    /// The sample that raised it (scalars only; text cut at [`MAX_VALUE_TEXT`]).
    pub value: Value,
    pub created: Micros,
    pub normal: Option<Micros>,
    pub ack: Option<Micros>,
    pub ack_by: Option<String>,
    pub escalation: u8,
    pub notes: Vec<Note>,
    /// The subject that raised it (`raise`), none for a watch.
    pub by: Option<String>,
}

impl Record {
    pub fn is_active(&self) -> bool {
        self.normal.is_none()
    }
    pub fn is_acked(&self) -> bool {
        self.ack.is_some()
    }
    pub fn is_open(&self) -> bool {
        self.is_active() || !self.is_acked()
    }

    /// `active`, `acked`, `normal` or `closed`.
    pub fn state(&self) -> &'static str {
        match (self.is_active(), self.is_acked()) {
            (true, false) => "active",
            (true, true) => "acked",
            (false, false) => "normal",
            (false, true) => "closed",
        }
    }

    /// The record as stored (CBOR of this map) and as `get_alarm` answers it, with instants as
    /// numbers (`rfc`: as RFC 3339 text, for people).
    pub fn to_value(&self, rfc: bool) -> Value {
        let mut m = self.fields(rfc);
        m.insert("notes".to_owned(), self.notes_value(rfc));
        Value::Map(m)
    }

    /// Every field of [`Record::to_value`] but the notes.
    fn fields(&self, rfc: bool) -> Map {
        let at = |t: Option<Micros>| {
            if rfc {
                opt_rfc3339(t)
            } else {
                t.map_or(Value::Null, Value::from)
            }
        };
        Map::from([
            ("id".to_owned(), Value::UInt(self.id)),
            ("class".to_owned(), Value::Str(self.class.clone())),
            (
                "watch".to_owned(),
                self.watch.clone().map_or(Value::Null, Value::Str),
            ),
            ("source".to_owned(), Value::Str(self.source.clone())),
            ("type".to_owned(), Value::from(self.ty.name())),
            ("message".to_owned(), Value::Str(self.message.clone())),
            ("value".to_owned(), self.value.clone()),
            ("created".to_owned(), at(Some(self.created))),
            ("normal".to_owned(), at(self.normal)),
            ("ack".to_owned(), at(self.ack)),
            (
                "ack_by".to_owned(),
                self.ack_by.clone().map_or(Value::Null, Value::Str),
            ),
            ("escalation".to_owned(), Value::UInt(self.escalation.into())),
            ("state".to_owned(), Value::from(self.state())),
            (
                "by".to_owned(),
                self.by.clone().map_or(Value::Null, Value::Str),
            ),
        ])
    }

    /// The notes as [`Record::to_value`] gives them (`get_notes` answers them alone).
    pub fn notes_value(&self, rfc: bool) -> Value {
        let at = |t: Micros| {
            if rfc {
                rfc3339(t)
            } else {
                Value::from(t)
            }
        };
        Value::Array(
            self.notes
                .iter()
                .map(|n| {
                    Value::Map(Map::from([
                        ("t".to_owned(), at(n.t)),
                        ("by".to_owned(), Value::Str(n.by.clone())),
                        ("text".to_owned(), Value::Str(n.text.clone())),
                    ]))
                })
                .collect(),
        )
    }

    /// A row of `get_alarms` and of a class's table: the record without its notes, with their
    /// count.
    pub fn to_row(&self) -> Value {
        let mut m = self.fields(true);
        m.insert("notes".to_owned(), Value::UInt(self.notes.len() as u64));
        Value::Map(m)
    }

    /// A record as a store page keeps it ([`Record::to_value`] with instants as numbers).
    /// Optional fields a record of an older version lacks read as none; `state` is
    /// derived, never read.
    pub fn from_value(v: Value) -> Result<Self, DecodeError> {
        let mut r = Fields::new(v)?;
        Ok(Record {
            id: r.req("id")?,
            class: r.req("class")?,
            watch: r.opt("watch")?,
            source: r.req("source")?,
            ty: r.req_with("type", AlarmType::field)?,
            message: r.req("message")?,
            value: r.any("value").unwrap_or(Value::Null),
            created: r.req_with("created", instant)?,
            normal: r.opt_with("normal", instant)?,
            ack: r.opt_with("ack", instant)?,
            ack_by: r.opt("ack_by")?,
            escalation: r.or("escalation", 0)?,
            notes: r.records("notes", |mut n| {
                Ok(Note {
                    t: n.req_with("t", instant)?,
                    by: n.req("by")?,
                    text: n.req("text")?,
                })
            })?,
            by: r.opt("by")?,
        })
    }

    /// The record as the sync links take it: JSON text (`wyrm-alarm/1`), instants as RFC 3339.
    pub fn to_json(&self) -> String {
        let mut v = value_to_json(&self.to_value(true));
        if let serde_json::Value::Object(o) = &mut v {
            o.insert("format".into(), serde_json::Value::from(RECORD_FORMAT));
        }
        v.to_string()
    }
}

/// `Value` to JSON. Bytes become an array of numbers; a NaN or infinite float becomes null.
pub fn value_to_json(v: &Value) -> serde_json::Value {
    use serde_json::Value as J;
    match v {
        Value::Null => J::Null,
        Value::Bool(b) => J::Bool(*b),
        Value::Int(n) => J::from(*n),
        Value::UInt(n) => J::from(*n),
        Value::Float(f) => serde_json::Number::from_f64(*f).map_or(J::Null, J::Number),
        Value::Str(s) => J::String(s.clone()),
        Value::Bytes(b) => J::Array(b.iter().map(|x| J::from(*x)).collect()),
        Value::Array(a) => J::Array(a.iter().map(value_to_json).collect()),
        Value::Map(m) => J::Object(
            m.iter()
                .map(|(k, v)| (k.clone(), value_to_json(v)))
                .collect(),
        ),
    }
}

/// JSON to `Value`. Whole non-negative numbers are `UInt`, negative ones `Int`, the rest `Float`.
pub fn value_from_json(j: &serde_json::Value) -> Value {
    use serde_json::Value as J;
    match j {
        J::Null => Value::Null,
        J::Bool(b) => Value::Bool(*b),
        J::Number(n) => {
            if let Some(u) = n.as_u64() {
                Value::UInt(u)
            } else if let Some(i) = n.as_i64() {
                Value::Int(i)
            } else {
                Value::Float(n.as_f64().unwrap_or(f64::NAN))
            }
        }
        J::String(s) => Value::Str(s.clone()),
        J::Array(a) => Value::Array(a.iter().map(value_from_json).collect()),
        J::Object(o) => Value::Map(
            o.iter()
                .map(|(k, v)| (k.clone(), value_from_json(v)))
                .collect(),
        ),
    }
}

/// A sample's value as a record keeps it: scalars as they are, text cut, the rest `null`.
pub fn record_value(v: &Value) -> Value {
    match v {
        Value::Null | Value::Bool(_) | Value::Int(_) | Value::UInt(_) => v.clone(),
        Value::Float(f) if f.is_finite() => v.clone(),
        Value::Float(_) => Value::Null,
        Value::Str(s) if s.chars().count() <= MAX_VALUE_TEXT => v.clone(),
        Value::Str(s) => Value::Str(s.chars().take(MAX_VALUE_TEXT).collect()),
        other => Value::Str(value_text(other)),
    }
}

// ---------- classes and watches ----------

#[derive(Debug, Clone, PartialEq)]
pub struct WatchDef {
    pub id: String,
    /// A key, or a prefix with `subtree` (`<prefix>/**`).
    pub source: String,
    pub subtree: bool,
    pub algorithm: Algorithm,
    pub ty: AlarmType,
    pub message: String,
    pub to_alarm_s: u64,
    pub to_normal_s: u64,
    pub enabled: bool,
    pub created_by: String,
    /// The author's rights (ADR 0029); none: a stored watch from before they were kept, which
    /// does not run.
    pub rights: Option<Rights>,
}

impl WatchDef {
    /// The key the host subscribes.
    pub fn sub_key(&self) -> String {
        if self.subtree {
            format!("{}/**", self.source)
        } else {
            self.source.clone()
        }
    }

    /// `stored`: with the author's rights.
    pub fn to_value(&self, stored: bool) -> Value {
        let mut m = Map::from([
            ("id".to_owned(), Value::Str(self.id.clone())),
            ("source".to_owned(), Value::Str(self.sub_key())),
            ("algorithm".to_owned(), Value::from(self.algorithm.name())),
            ("params".to_owned(), Value::Map(self.algorithm.params())),
            ("type".to_owned(), Value::from(self.ty.name())),
            ("message".to_owned(), Value::Str(self.message.clone())),
            ("to_alarm_s".to_owned(), Value::UInt(self.to_alarm_s)),
            ("to_normal_s".to_owned(), Value::UInt(self.to_normal_s)),
            ("enabled".to_owned(), Value::Bool(self.enabled)),
            ("created_by".to_owned(), Value::Str(self.created_by.clone())),
        ]);
        if stored {
            if let Some(r) = &self.rights {
                m.insert("rights".to_owned(), r.to_value());
            }
        }
        Value::Map(m)
    }

    /// A watch of a stored or imported class: `id`, `source` and `algorithm` are
    /// required, the rest has its default.
    fn from_record(mut r: Fields) -> Result<Self, AppError> {
        let id: String = r.req("id").map_err(refused)?;
        let source: String = r.req("source").map_err(refused)?;
        let (source, subtree) = parse_source(&source)?;
        let name: String = r.req("algorithm").map_err(refused)?;
        let params = r
            .opt_record("params", Ok)
            .map_err(refused)?
            .unwrap_or_default();
        let algorithm = Algorithm::stored(&name, params)?;
        let ty = r.opt_with("type", AlarmType::field).map_err(refused)?;
        let message: Option<String> = r.opt("message").map_err(refused)?;
        let to_alarm_s = r.opt("to_alarm_s").map_err(refused)?;
        let to_normal_s = r.opt("to_normal_s").map_err(refused)?;
        Ok(WatchDef {
            message: message.unwrap_or_else(|| algorithm.default_message().to_owned()),
            to_alarm_s: seconds(&r.path_of("to_alarm_s"), to_alarm_s, MAX_INHIBIT_S)?.unwrap_or(0),
            to_normal_s: seconds(&r.path_of("to_normal_s"), to_normal_s, MAX_INHIBIT_S)?
                .unwrap_or(0),
            enabled: r.or("enabled", true).map_err(refused)?,
            created_by: r.or("created_by", String::new()).map_err(refused)?,
            rights: r.any("rights").and_then(|v| Rights::from_value(&v)),
            id,
            source,
            subtree,
            algorithm,
            ty: ty.unwrap_or(AlarmType::Alert),
        })
    }
}

/// An inhibit or escalation time in seconds (`field`, for the refusal), at most `max`.
fn seconds(field: &str, s: Option<u64>, max: u64) -> Result<Option<u64>, AppError> {
    match s {
        Some(s) if s > max => Err(invalid(field, format!("at most {max} seconds"))),
        other => Ok(other),
    }
}

pub fn inhibit(field: &str, s: Option<u64>) -> Result<Option<u64>, AppError> {
    seconds(field, s, MAX_INHIBIT_S)
}

pub fn escalation(field: &str, s: Option<u64>) -> Result<Option<u64>, AppError> {
    seconds(field, s, MAX_ESCALATION_S)
}

/// A source: a key of the tree (`wy/<site>/<section>/<link>/<path…>`, no `*`, `~` or empty
/// segment) or a subtree `<prefix>/**` with at least `wy/<site>/<section>`; `(prefix, subtree)`.
pub fn parse_source(s: &str) -> Result<(String, bool), AppError> {
    let s = s.trim();
    let (prefix, subtree) = match s.strip_suffix("/**") {
        Some(p) => (p, true),
        None => (s, false),
    };
    let segs: Vec<&str> = prefix.split('/').collect();
    let least = if subtree { 3 } else { 5 };
    let ok = segs.len() >= least
        && segs[0] == wyrm_core::keyspace::ROOT
        && matches!(
            Section::from_name(segs[2]),
            Some(Section::Downstream | Section::Dataflows | Section::Storage)
        )
        && segs.iter().all(|x| {
            wyrm_core::keyspace::validate_segment(x).is_ok() && Dot::from_name(x).is_none()
        });
    if !ok {
        return Err(invalid(
            "source",
            format!(
                "{s:?} is not a key wy/<site>/downstream|dataflows|storage/<link>/<path> or such \
                 a prefix with /** (no *, ~ or empty segment)"
            ),
        ));
    }
    Ok((prefix.to_owned(), subtree))
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClassDef {
    pub id: String,
    pub display: String,
    pub escalation1_s: u64,
    pub escalation2_s: u64,
    pub created_by: String,
    pub watches: Vec<WatchDef>,
    /// The next `n` of a watch id `w<n>`; never goes down, so an id is never reused.
    pub next_watch: u32,
}

impl ClassDef {
    pub fn to_value(&self, stored: bool) -> Value {
        Value::Map(Map::from([
            ("format".to_owned(), Value::from(CLASS_FORMAT)),
            ("id".to_owned(), Value::Str(self.id.clone())),
            ("display".to_owned(), Value::Str(self.display.clone())),
            ("escalation1_s".to_owned(), Value::UInt(self.escalation1_s)),
            ("escalation2_s".to_owned(), Value::UInt(self.escalation2_s)),
            ("created_by".to_owned(), Value::Str(self.created_by.clone())),
            (
                "watches".to_owned(),
                Value::Array(self.watches.iter().map(|w| w.to_value(stored)).collect()),
            ),
            (
                "next_watch".to_owned(),
                Value::UInt(u64::from(self.next_watch)),
            ),
        ]))
    }

    /// A class as the store keeps it or an export (`wyrm-alarm-class/1`) gives it.
    pub fn from_value(v: Value) -> Result<Self, AppError> {
        let mut r = Fields::new(v).map_err(refused)?;
        let id: String = r.req("id").map_err(refused)?;
        valid_id(&id)?;
        let watches = r
            .list("watches", |path, w| Ok(Fields::at(path, w)))
            .map_err(refused)?
            .into_iter()
            .map(|w| WatchDef::from_record(w.map_err(refused)?))
            .collect::<Result<Vec<_>, _>>()?;
        let mut seen = std::collections::HashSet::new();
        let mut max_n = 0u32;
        for w in &watches {
            if !seen.insert(w.id.as_str()) {
                return Err(invalid("watches", format!("{} twice", w.id)));
            }
            let n: u32 =
                w.id.strip_prefix('w')
                    .and_then(|n| n.parse().ok())
                    .ok_or_else(|| invalid("watches", format!("{}: not a watch id w<n>", w.id)))?;
            max_n = max_n.max(n);
        }
        let next_watch = r
            .opt::<u32>("next_watch")
            .map_err(refused)?
            .unwrap_or(max_n + 1);
        if next_watch <= max_n {
            return Err(invalid("next_watch", "below a watch id in use"));
        }
        let escalation1_s = r.opt("escalation1_s").map_err(refused)?;
        let escalation2_s = r.opt("escalation2_s").map_err(refused)?;
        Ok(ClassDef {
            display: r
                .opt("display")
                .map_err(refused)?
                .unwrap_or_else(|| id.clone()),
            escalation1_s: seconds("escalation1_s", escalation1_s, MAX_ESCALATION_S)?.unwrap_or(0),
            escalation2_s: seconds("escalation2_s", escalation2_s, MAX_ESCALATION_S)?.unwrap_or(0),
            created_by: r.or("created_by", String::new()).map_err(refused)?,
            id,
            watches,
            next_watch,
        })
    }

    /// Escalation 2 comes after escalation 1 when both are set.
    pub fn validate(&self) -> Result<(), AppError> {
        valid_id(&self.id)?;
        if self.escalation1_s > 0
            && self.escalation2_s > 0
            && self.escalation2_s <= self.escalation1_s
        {
            return Err(invalid("escalation2_s", "must be after escalation1_s"));
        }
        if self.escalation1_s == 0 && self.escalation2_s > 0 {
            return Err(invalid("escalation2_s", "needs escalation1_s"));
        }
        Ok(())
    }
}

/// A class id: a key segment that is not a name the link uses itself.
pub fn valid_id(id: &str) -> Result<(), AppError> {
    wyrm_core::keyspace::validate_segment(id).map_err(|e| invalid("id", e))?;
    if crate::tree::Own::from_name(id).is_some() || id.starts_with('.') || id.starts_with('~') {
        return Err(invalid("id", format!("{id:?} is taken")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_round_trips_and_states() {
        let mut r = Record {
            id: 7,
            class: "c".into(),
            watch: Some("w1".into()),
            source: "wy/s/downstream/plc/temp".into(),
            ty: AlarmType::Fault,
            message: "hot".into(),
            value: Value::Float(99.5),
            created: 1_700_000_000_000_000,
            normal: None,
            ack: None,
            ack_by: None,
            escalation: 0,
            notes: vec![Note {
                t: 1,
                by: "user:ann".into(),
                text: "seen".into(),
            }],
            by: None,
        };
        assert_eq!(r.state(), "active");
        let bytes = wyrm_core::codec::to_vec(&r.to_value(false)).unwrap();
        let back = wyrm_core::codec::from_slice::<Value>(&bytes).unwrap();
        assert_eq!(Record::from_value(back).unwrap(), r.clone());
        r.ack = Some(5);
        r.ack_by = Some("user:ann".into());
        assert_eq!(r.state(), "acked");
        r.normal = Some(6);
        assert_eq!(r.state(), "closed");
        assert!(!r.is_open());
        let j: serde_json::Value = serde_json::from_str(&r.to_json()).unwrap();
        assert_eq!(j["format"], RECORD_FORMAT);
        assert_eq!(j["created"], "2023-11-14T22:13:20Z");
        assert_eq!(j["notes"][0]["text"], "seen");
        let Value::Map(row) = r.to_row() else {
            panic!()
        };
        assert_eq!(row["notes"], Value::UInt(1));
    }

    #[test]
    fn sources_and_ids() {
        assert_eq!(
            parse_source("wy/s/downstream/plc/temp").unwrap(),
            ("wy/s/downstream/plc/temp".into(), false)
        );
        assert_eq!(
            parse_source("wy/s/downstream/plc/**").unwrap(),
            ("wy/s/downstream/plc".into(), true)
        );
        assert_eq!(
            parse_source("wy/s/downstream/**").unwrap(),
            ("wy/s/downstream".into(), true)
        );
        for bad in [
            "wy/s/downstream/plc",
            "wy/s/sys/x/y",
            "wy/s/downstream/*/t",
            "wy/s/downstream/plc/~val",
            "downstream/plc/t",
            "wy/s/**",
        ] {
            assert!(parse_source(bad).is_err(), "{bad}");
        }
        assert!(valid_id("stats").is_err());
        assert!(valid_id("line1").is_ok());
    }

    #[test]
    fn class_round_trip() {
        let m = Map::from([
            ("id".to_owned(), Value::from("c")),
            (
                "watches".to_owned(),
                Value::Array(vec![Value::Map(Map::from([
                    ("id".to_owned(), Value::from("w3")),
                    ("source".to_owned(), Value::from("wy/s/downstream/plc/**")),
                    ("algorithm".to_owned(), Value::from("quality")),
                ]))]),
            ),
        ]);
        let c = ClassDef::from_value(Value::Map(m)).unwrap();
        assert_eq!(c.next_watch, 4);
        assert!(c.watches[0].subtree);
        assert_eq!(c.watches[0].message, "{name}: quality {quality}");
        let back = ClassDef::from_value(c.to_value(true)).unwrap();
        assert_eq!(back, c);
    }

    /// A record or a class of another version: an unknown name is left, an optional field
    /// an older version did not write reads as none, a known field of the wrong type is
    /// refused with its path.
    #[test]
    fn stored_maps_of_another_version() {
        let rec = Map::from([
            ("id".to_owned(), Value::UInt(3)),
            ("class".to_owned(), Value::from("c")),
            ("source".to_owned(), Value::from("wy/s/downstream/plc/t")),
            ("type".to_owned(), Value::UInt(1)),
            ("message".to_owned(), Value::from("m")),
            ("created".to_owned(), Value::UInt(5)),
            ("newer".to_owned(), Value::Bool(true)),
        ]);
        let r = Record::from_value(Value::Map(rec.clone())).unwrap();
        assert_eq!(
            (r.ty, r.watch, r.by, r.escalation),
            (AlarmType::Warning, None, None, 0)
        );
        assert!(r.notes.is_empty());
        let mut bad = rec.clone();
        bad.insert("escalation".to_owned(), Value::from("2"));
        let e = Record::from_value(Value::Map(bad)).unwrap_err();
        assert_eq!(e.to_string(), "escalation: expected a number");
        let mut bad = rec;
        bad.insert(
            "notes".to_owned(),
            Value::Array(vec![Value::Map(Map::from([(
                "t".to_owned(),
                Value::UInt(1),
            )]))]),
        );
        let e = Record::from_value(Value::Map(bad)).unwrap_err();
        assert_eq!(e.to_string(), "notes[0].by: required");
        // a class: a watch's params that are no map, a number of the wrong type
        let class = |w: Map| {
            Value::Map(Map::from([
                ("id".to_owned(), Value::from("c")),
                ("later".to_owned(), Value::UInt(1)),
                ("watches".to_owned(), Value::Array(vec![Value::Map(w)])),
            ]))
        };
        let watch = Map::from([
            ("id".to_owned(), Value::from("w1")),
            ("source".to_owned(), Value::from("wy/s/downstream/plc/**")),
            ("algorithm".to_owned(), Value::from("quality")),
        ]);
        assert!(ClassDef::from_value(class(watch.clone())).is_ok());
        let mut w = watch.clone();
        w.insert("params".to_owned(), Value::from("x"));
        let e = ClassDef::from_value(class(w)).unwrap_err();
        assert_eq!(e.msg, "watches[0].params: expected a map");
        let mut w = watch;
        w.insert("to_alarm_s".to_owned(), Value::Bool(true));
        let e = ClassDef::from_value(class(w)).unwrap_err();
        assert_eq!(e.msg, "watches[0].to_alarm_s: expected a number");
    }
}
