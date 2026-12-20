//! The typed readers of the schedule maps (docs/rust-rules.md rule 7): the link's own export
//! (`wyrm-schedule/1`) and a DSA `dslink-dart-localschedule` export. Each field is taken by
//! name through [`Record`]; a value of the wrong type is refused with its path
//! (`events[2].priority`), never read as a default.

use jiff::civil::{Date, DateTime, Time};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use wyrm_core::decode::{DecodeError, Record};
use wyrm_core::Value;

use crate::convert::value_from_json;
use crate::model::{parse_local, validate, Event, Freq, Invalid, Rule, RuleEnd, Schedule, FORMAT};

impl From<DecodeError> for Invalid {
    fn from(e: DecodeError) -> Self {
        Invalid::new(e.path, e.fault.to_string())
    }
}

/// A whole number of `0..=9`-sized type, the given message when it is out of range.
fn small<T: TryFrom<u64>>(r: &mut Record, name: &str, rule: &str) -> Result<Option<T>, Invalid> {
    match r.opt::<u64>(name)? {
        None => Ok(None),
        Some(n) => T::try_from(n)
            .map(Some)
            .map_err(|_too_big| Invalid::new(r.path_of(name), rule)),
    }
}

/// The list `name`, each element with its path (`events[3]`); absent and `null` are empty.
fn items(r: &mut Record, name: &str) -> Result<Vec<(String, Value)>, Invalid> {
    let path = r.path_of(name);
    match r.any(name) {
        None => Ok(Vec::new()),
        Some(Value::Array(a)) => Ok(a
            .into_iter()
            .enumerate()
            .map(|(i, v)| (format!("{path}[{i}]"), v))
            .collect()),
        Some(_) => Err(Invalid::new(path, "must be an array")),
    }
}

/// The element at `path` as a map.
fn record(path: String, v: Value) -> Result<Record, Invalid> {
    Record::at(path, v).map_err(|e| Invalid::new(e.path, "must be a map"))
}

// ---- the link's own export ----

/// Read an export map. Returns the schedule (validated) and its `targets` array
/// (`Value::Null` when absent; the link models targets).
pub fn schedule_from_value(v: &Value) -> Result<(Schedule, Value), Invalid> {
    let mut r =
        Record::new(v.clone()).map_err(|_not_a_map| Invalid::new("schedule", "must be a map"))?;
    let format = r.req::<String>("format")?;
    if format != FORMAT {
        return Err(Invalid::new(
            "format",
            format!("unsupported {format:?}, expected {FORMAT:?}"),
        ));
    }
    let id = r.req::<String>("id")?;
    let tz = r.req::<String>("tz")?;
    let display = r.opt::<String>("display")?.unwrap_or_else(|| id.clone());
    let events = items(&mut r, "events")?
        .into_iter()
        .map(|(path, v)| event(record(path, v)?))
        .collect::<Result<Vec<_>, _>>()?;
    let next_event = match small::<u32>(&mut r, "next_event", "must be a whole number")? {
        Some(n) => n,
        None => events
            .iter()
            .filter_map(|e| e.id.strip_prefix('e').and_then(|n| n.parse::<u32>().ok()))
            .max()
            .map_or(1, |n| n.saturating_add(1)),
    };
    let s = Schedule {
        id,
        display,
        tz,
        default: r.any("default").unwrap_or(Value::Null),
        enabled: r.or("enabled", true)?,
        events,
        next_event,
    };
    validate(&s)?;
    let targets = match r.any("targets") {
        None => Value::Null,
        Some(t @ Value::Array(_)) => t,
        Some(_) => return Err(Invalid::new("targets", "must be an array")),
    };
    Ok((s, targets))
}

fn event(mut r: Record) -> Result<Event, Invalid> {
    let priority = small::<u8>(&mut r, "priority", "must be 0 to 9")?.unwrap_or(0);
    let recurrence = match r.opt::<String>("recurrence")? {
        None => None,
        Some(rule) => Some(
            rule.parse::<Rule>()
                .map_err(|e| e.within(&r.path_of("recurrence")))?,
        ),
    };
    let start = r.req::<String>("start")?;
    let end = r.req::<String>("end")?;
    Ok(Event {
        id: r.req("id")?,
        display: r.opt("display")?.unwrap_or_default(),
        value: r.any("value").unwrap_or(Value::Null),
        priority,
        special: r.or("special", false)?,
        start: parse_local(&r.path_of("start"), &start)?,
        end: parse_local(&r.path_of("end"), &end)?,
        recurrence,
    })
}

// ---- a DSA export ----

/// A DSA time string as `tz` local time. `Z` or an offset converts; no offset is taken as local.
fn local(r: &mut Record, name: &str, zone: &TimeZone) -> Result<DateTime, Invalid> {
    let field = r.path_of(name);
    let s = r
        .opt::<String>(name)?
        .ok_or_else(|| Invalid::new(&field, "required, as a date-time text"))?;
    if let Ok(ts) = s.parse::<Timestamp>() {
        return Ok(ts.to_zoned(zone.clone()).datetime());
    }
    s.parse::<DateTime>()
        .map_err(|_bad| Invalid::new(field, format!("not a date-time: {s:?}")))
}

fn date_time(date: Date, time: Time) -> DateTime {
    date.to_datetime(time)
}

/// Import a DSA export as schedule `id` in zone `tz`. Event ids are `e1…` in file order.
pub fn import_dsa(json: &str, id: &str, tz: &str) -> Result<Schedule, Invalid> {
    let zone = TimeZone::get(tz)
        .map_err(|_unknown| Invalid::new("tz", format!("unknown IANA time zone {tz:?}")))?;
    let root: serde_json::Value = serde_json::from_str(json)
        .map_err(|e| Invalid::new("json", format!("not valid JSON: {e}")))?;
    let mut r = Record::new(value_from_json(&root))
        .map_err(|_not_a_map| Invalid::new("json", "must be an object"))?;
    let display = r.opt::<String>("name")?.unwrap_or_else(|| id.to_string());
    let events = items(&mut r, "events")?
        .into_iter()
        .enumerate()
        .map(|(i, (path, v))| dsa_event(i + 1, record(path, v)?, &zone))
        .collect::<Result<Vec<_>, _>>()?;
    let s = Schedule {
        id: id.to_string(),
        display,
        tz: tz.to_string(),
        default: r.any("value").unwrap_or(Value::Null),
        enabled: true,
        next_event: u32::try_from(events.len() + 1).unwrap_or(u32::MAX),
        events,
    };
    validate(&s)?;
    Ok(s)
}

/// The `n`th event (from 1) of a DSA export.
fn dsa_event(n: usize, mut o: Record, zone: &TimeZone) -> Result<Event, Invalid> {
    let mut tr = o
        .opt_record("timeRange", Ok)?
        .ok_or_else(|| Invalid::new(o.path_of("timeRange"), "required, as an object"))?;
    let s_time = local(&mut tr, "sTime", zone)?;
    let e_time = local(&mut tr, "eTime", zone)?;
    let s_date = local(&mut tr, "sDate", zone)?;
    let start = date_time(s_date.date(), s_time.time());
    let span: SignedDuration = e_time.duration_since(s_time);
    let end = start
        .checked_add(span)
        .map_err(|_out| Invalid::new(tr.path_of("eTime"), "out of range"))?;
    let freq = tr
        .opt::<u64>("freq")?
        .ok_or_else(|| Invalid::new(tr.path_of("freq"), "required, a number 0 to 5"))?;
    let freq = match freq {
        0 => None,
        1 => Some(Freq::Hourly),
        2 => Some(Freq::Daily),
        3 => Some(Freq::Weekly),
        4 => Some(Freq::Monthly),
        5 => Some(Freq::Yearly),
        n => {
            return Err(Invalid::new(
                tr.path_of("freq"),
                format!("must be 0 (single) to 5 (yearly), got {n}"),
            ))
        }
    };
    let recurrence = match freq {
        None => None,
        Some(freq) => {
            let e_date = local(&mut tr, "eDate", zone)?;
            Some(Rule {
                freq,
                interval: 1,
                end: RuleEnd::Until(date_time(e_date.date(), s_time.time())),
                by_day: Vec::new(),
                by_month_day: Vec::new(),
                by_month: Vec::new(),
            })
        }
    };
    Ok(Event {
        id: format!("e{n}"),
        display: o.opt("name")?.unwrap_or_default(),
        value: o.any("value").unwrap_or(Value::Null),
        priority: small::<u8>(&mut o, "priority", "must be 0 to 9")?.unwrap_or(0),
        special: o.or("special", false)?,
        start,
        end,
        recurrence,
    })
}
