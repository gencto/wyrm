//! The typed readers of the sync app (docs/rust-rules.md rule 7): its own params out of the
//! link's params, and a sink's answer to `next`. Each field is taken by name through
//! [`Record`]; a value of the wrong type is refused with its name, never read as a default.

use wyrm_core::decode::{DecodeError, Record};
use wyrm_core::{Quality, Value};

use crate::Row;

/// The app's params as given: `sink`, `batch`, `idle_s`, `retry_s`; the rest is the target's.
pub(crate) struct OwnParams {
    pub sink: Option<String>,
    pub batch: Result<Option<usize>, DecodeError>,
    pub idle_s: Result<Option<f64>, DecodeError>,
    pub retry_s: Result<Option<f64>, DecodeError>,
    pub target: crate::Map,
}

/// The link's params split; `None` when they are no map.
pub(crate) fn own_params(config: Value) -> Option<OwnParams> {
    let mut r = Record::new(config).ok()?;
    Some(OwnParams {
        sink: r.opt::<String>("sink").ok().flatten(),
        batch: r.opt("batch"),
        idle_s: r.opt("idle_s"),
        retry_s: r.opt("retry_s"),
        target: r.rest(),
    })
}

/// A sink's answer to `next`: `{rows: [{seq, key, t, v, q}], next, last?}`. Others fields (a
/// newer sink's) are left.
pub(crate) struct Batch {
    pub rows: Vec<Row>,
    pub next: u64,
    pub last: Option<u64>,
}

pub(crate) fn batch(v: Value) -> Result<Batch, DecodeError> {
    let mut r = Record::at("batch", v)?;
    let next = r.req("next")?;
    let last = r.opt("last")?;
    if !r.has("rows") {
        return Err(DecodeError::new(
            r.path_of("rows"),
            wyrm_core::args::Fault::Missing,
        ));
    }
    let rows = r.records("rows", row)?;
    Ok(Batch { rows, next, last })
}

fn row(mut r: Record) -> Result<Row, DecodeError> {
    let seq = r.req("seq")?;
    let key: String = r.req("key")?;
    let t = r.req("t")?;
    let q = r.req::<u8>("q")?;
    let q = Quality::try_from(q).map_err(|_bad| {
        DecodeError::new(
            r.path_of("q"),
            wyrm_core::args::Fault::Type("a quality code"),
        )
    })?;
    let site = key.split('/').nth(1).unwrap_or_default().to_owned();
    Ok(Row {
        seq,
        site,
        key,
        t,
        v: r.any("v").unwrap_or(Value::Null),
        q,
    })
}
