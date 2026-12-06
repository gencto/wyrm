//! A-XDR data as tree values and back (ADR 0059 part 4): numbers as
//! numbers (scaled by `10^scaler`), octet-strings that are date-times as
//! ISO 8601 text, visible and UTF-8 strings as text, other octet-strings
//! as hex, bit-strings as `0`/`1` text, structures and arrays as arrays.
//! A write takes the type of the last value read of the attribute.

use crate::axdr::{date_text, time_text, Data, DateTime, Tag};
use thiserror::Error;
use wyrm_core::Value;

/// Why a value does not become data (or a path is not one).
#[derive(Debug, Clone, PartialEq, Error)]
pub enum ConvertError {
    #[error("element {text:?}: {err} (indexes from 0, as 0 or 1.2)")]
    Path {
        text: String,
        err: std::num::ParseIntError,
    },
    #[error("expected {0}")]
    Expected(&'static str),
    #[error("{value}: {err}")]
    NotWhole {
        value: f64,
        err: wyrm_core::value::IntError,
    },
    #[error("{0} does not fit a float32")]
    Float32(f64),
    #[error("{value} does not fit a {}", .tag.name())]
    Range { value: i128, tag: Tag },
    #[error("expected an array for a {}", .0.name())]
    NotArray(Tag),
    #[error("element {0}: not in the value read")]
    NoElement(usize),
    #[error("a structure of {0} elements")]
    Structure(usize),
    #[error("{0:?}: not a date-time")]
    DateTime(String),
    #[error("a bit-string is 0/1 text")]
    BitString,
    #[error("a {} is written with the type of a value read (write_object)", .0.name())]
    NeedsTemplate(Tag),
}

/// Nodes of a type template at most ([`type_template`]).
pub const MAX_TEMPLATE_NODES: usize = 256;

/// The type of `d` as a write needs it ([`from_value`]): the same tags and
/// structure, an array with its first element only, strings empty. `None`
/// for a value of more than [`MAX_TEMPLATE_NODES`] nodes in that form.
pub fn type_template(d: &Data) -> Option<Data> {
    let mut budget = MAX_TEMPLATE_NODES;
    template_of(d, &mut budget)
}

fn template_of(d: &Data, budget: &mut usize) -> Option<Data> {
    *budget = budget.checked_sub(1)?;
    Some(match d {
        Data::Array(items) => Data::Array(match items.first() {
            Some(first) => vec![template_of(first, budget)?],
            None => Vec::new(),
        }),
        Data::Structure(items) => Data::Structure(
            items
                .iter()
                .map(|i| template_of(i, budget))
                .collect::<Option<Vec<_>>>()?,
        ),
        Data::BitString { .. } => Data::BitString {
            bits: 0,
            bytes: Vec::new(),
        },
        Data::OctetString(_) => Data::OctetString(Vec::new()),
        Data::VisibleString(_) => Data::VisibleString(Vec::new()),
        Data::Utf8String(_) => Data::Utf8String(Vec::new()),
        other => other.clone(),
    })
}

/// Whether `d` has the type `template` describes (an empty array fits any
/// array), without building its template.
pub fn fits_template(template: &Data, d: &Data) -> bool {
    match (template, d) {
        (Data::Array(t), Data::Array(items)) => match (t.first(), items.first()) {
            (_, None) => true,
            (Some(t), Some(first)) => fits_template(t, first),
            (None, Some(_)) => false,
        },
        (Data::Structure(t), Data::Structure(items)) => {
            t.len() == items.len() && t.iter().zip(items).all(|(t, d)| fits_template(t, d))
        }
        (t, d) => t.tag() == d.tag(),
    }
}

/// The ISO 8601 text of an octet-string that is a fully specified
/// date-time.
pub fn date_time_text(b: &[u8]) -> Option<String> {
    let b: &[u8; 12] = b.try_into().ok()?;
    DateTime::parse(b).map(|d| d.iso())
}

/// The tree value of `d`.
pub fn to_value(d: &Data) -> Value {
    match d {
        Data::Null => Value::Null,
        Data::Bool(b) => Value::Bool(*b),
        Data::Array(v) | Data::Structure(v) => Value::Array(v.iter().map(to_value).collect()),
        Data::BitString { bits, bytes } => Value::Str(
            (0..*bits)
                .map(|i| {
                    let byte = bytes.get(i / 8).copied().unwrap_or(0);
                    if byte & (0x80 >> (i % 8)) != 0 {
                        '1'
                    } else {
                        '0'
                    }
                })
                .collect(),
        ),
        Data::OctetString(b) => match date_time_text(b) {
            Some(t) => Value::Str(t),
            None => Value::Str(wyrm_core::hex::encode(b)),
        },
        Data::VisibleString(b) | Data::Utf8String(b) => {
            Value::Str(String::from_utf8_lossy(b).into_owned())
        }
        Data::Float32(f) => Value::Float(f64::from(*f)),
        Data::Float64(f) => Value::Float(*f),
        Data::DateTime(b) => match DateTime::parse(b) {
            Some(t) => Value::Str(t.iso()),
            None => Value::Str(wyrm_core::hex::encode(b)),
        },
        Data::Date(b) => Value::Str(date_text(b).unwrap_or_else(|| wyrm_core::hex::encode(b))),
        Data::Time(b) => Value::Str(time_text(b).unwrap_or_else(|| wyrm_core::hex::encode(b))),
        Data::Long64Unsigned(v) => Value::UInt(*v),
        Data::DoubleLongUnsigned(v) => Value::UInt(u64::from(*v)),
        Data::LongUnsigned(v) => Value::UInt(u64::from(*v)),
        Data::Unsigned(v) | Data::Enum(v) => Value::UInt(u64::from(*v)),
        Data::Long64(v) => Value::Int(*v),
        Data::DoubleLong(v) => Value::Int(i64::from(*v)),
        Data::Long(v) => Value::Int(i64::from(*v)),
        Data::Integer(v) | Data::Bcd(v) => Value::Int(i64::from(*v)),
    }
}

/// A number of `d` as a float (integers and floats).
fn number(d: &Data) -> Option<f64> {
    match d {
        Data::Float32(f) => Some(f64::from(*f)),
        Data::Float64(f) => Some(*f),
        // a meter's counters fit in 2^53 in practice; beyond, the float
        // rounds, as any reader of a float would
        d => d.as_i128().map(|i| i as f64),
    }
}

/// The value of `d` with `10^scaler` applied to a number (a scaler of 0
/// keeps an integer an integer).
pub fn scaled(d: &Data, scaler: i8) -> Value {
    if scaler == 0 || matches!(d, Data::Enum(_)) {
        return to_value(d);
    }
    match number(d) {
        // dividing by an exact power of ten rounds once: 2301 × 10^-1 is
        // 230.1, not 230.10000000000002
        Some(x) if scaler < 0 => Value::Float(x / 10f64.powi(-i32::from(scaler))),
        Some(x) => Value::Float(x * 10f64.powi(i32::from(scaler))),
        None => to_value(d),
    }
}

/// The element of a structure or array at a dot path (`"0"`, `"1.2"`).
pub fn element<'a>(d: &'a Data, path: &[usize]) -> Option<&'a Data> {
    path.iter().try_fold(d, |d, i| d.items()?.get(*i))
}

/// Parse an element path; empty text is the whole value.
pub fn parse_path(text: &str) -> Result<Vec<usize>, ConvertError> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(Vec::new());
    }
    text.split('.')
        .map(|p| {
            p.parse::<usize>().map_err(|err| ConvertError::Path {
                text: text.to_owned(),
                err,
            })
        })
        .collect()
}

/// `scaler_unit` (`structure {integer, enum}`) as `(scaler, unit code)`.
pub fn scaler_unit(d: &Data) -> Option<(i8, u8)> {
    match d.items()? {
        [Data::Integer(s), Data::Enum(u)] => Some((*s, *u)),
        _ => None,
    }
}

/// The identity a meter tells (its logical device name or serial number):
/// printable text as it is, else hex.
pub fn identity_text(d: &Data) -> Option<String> {
    let b = d.bytes()?;
    let text: String = String::from_utf8_lossy(b)
        .trim_matches(|c: char| c.is_control() || c.is_whitespace())
        .to_owned();
    if !text.is_empty() && text.chars().all(|c| c.is_ascii_graphic()) {
        Some(text)
    } else if b.is_empty() {
        None
    } else {
        Some(wyrm_core::hex::encode(b))
    }
}

/// A whole number of `v`, the scaler undone (`v / 10^scaler`, rounded).
fn whole(v: &Value, scaler: i8) -> Result<i128, ConvertError> {
    if scaler == 0 {
        if let Ok(i) = v.to_int::<i128>() {
            return Ok(i);
        }
    }
    let x = v.as_f64().ok_or(ConvertError::Expected("a number"))?;
    let raw = (x / 10f64.powi(i32::from(scaler))).round();
    wyrm_core::value::whole(raw)
        .map(i128::from)
        .map_err(|err| ConvertError::NotWhole { value: x, err })
}

fn text<'a>(v: &'a Value, what: &'static str) -> Result<&'a str, ConvertError> {
    match v {
        Value::Str(s) => Ok(s),
        _ => Err(ConvertError::Expected(what)),
    }
}

/// The float32 nearest to `x` (the shortest text of `x` read as an
/// `f32` rounds to nearest), refused when out of its range.
fn nearest_f32(x: f64) -> Result<f32, ConvertError> {
    let f: f32 = x
        .to_string()
        .parse()
        .map_err(|_e| ConvertError::Float32(x))?;
    if f.is_finite() == x.is_finite() {
        Ok(f)
    } else {
        Err(ConvertError::Float32(x))
    }
}

fn fit<T: TryFrom<i128>>(i: i128, tag: Tag) -> Result<T, ConvertError> {
    T::try_from(i).map_err(|_e| ConvertError::Range { value: i, tag })
}

/// Bytes of a text value: hex when it is hex, else the text's own bytes.
fn octets(v: &Value) -> Result<Vec<u8>, ConvertError> {
    match v {
        Value::Bytes(b) => Ok(b.clone()),
        Value::Str(s) => {
            if let Some(dt) = DateTime::parse_iso(s) {
                return Ok(dt.to_vec());
            }
            Ok(wyrm_core::hex::decode(s.trim()).unwrap_or_else(|| s.as_bytes().to_vec()))
        }
        _ => Err(ConvertError::Expected("text or bytes")),
    }
}

/// `v` as data of the type of `template` (the last value read), with the
/// scaler undone for numbers.
pub fn from_value(v: &Value, template: &Data, scaler: i8) -> Result<Data, ConvertError> {
    let tag = template.tag();
    match template {
        Data::Array(items) | Data::Structure(items) => {
            let vs = match v {
                Value::Array(vs) => vs,
                _ => return Err(ConvertError::NotArray(tag)),
            };
            let out = vs
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let t = if tag == Tag::Array {
                        items.first()
                    } else {
                        items.get(i)
                    };
                    let t = t.ok_or(ConvertError::NoElement(i))?;
                    from_value(v, t, 0)
                })
                .collect::<Result<Vec<_>, _>>()?;
            if tag == Tag::Structure && out.len() != items.len() {
                return Err(ConvertError::Structure(items.len()));
            }
            Ok(if tag == Tag::Array {
                Data::Array(out)
            } else {
                Data::Structure(out)
            })
        }
        Data::Float32(_) | Data::Float64(_) => {
            let x = v.as_f64().ok_or(ConvertError::Expected("a number"))?;
            let x = x / 10f64.powi(i32::from(scaler));
            Ok(if tag == Tag::Float32 {
                Data::Float32(nearest_f32(x)?)
            } else {
                Data::Float64(x)
            })
        }
        _ => of_tag(v, tag, scaler),
    }
}

/// `v` as data of a simple type `tag` (action arguments, writes).
pub fn of_tag(v: &Value, tag: Tag, scaler: i8) -> Result<Data, ConvertError> {
    Ok(match tag {
        Tag::Null => Data::Null,
        Tag::Boolean => match v {
            Value::Bool(b) => Data::Bool(*b),
            _ => Data::Bool(whole(v, 0)? != 0),
        },
        Tag::DoubleLong => Data::DoubleLong(fit(whole(v, scaler)?, tag)?),
        Tag::DoubleLongUnsigned => Data::DoubleLongUnsigned(fit(whole(v, scaler)?, tag)?),
        Tag::Integer => Data::Integer(fit(whole(v, scaler)?, tag)?),
        Tag::Bcd => Data::Bcd(fit(whole(v, scaler)?, tag)?),
        Tag::Long => Data::Long(fit(whole(v, scaler)?, tag)?),
        Tag::Unsigned => Data::Unsigned(fit(whole(v, scaler)?, tag)?),
        Tag::LongUnsigned => Data::LongUnsigned(fit(whole(v, scaler)?, tag)?),
        Tag::Long64 => Data::Long64(fit(whole(v, scaler)?, tag)?),
        Tag::Long64Unsigned => Data::Long64Unsigned(fit(whole(v, scaler)?, tag)?),
        Tag::Enum => Data::Enum(fit(whole(v, 0)?, tag)?),
        Tag::Float32 | Tag::Float64 => {
            let template = if tag == Tag::Float32 {
                Data::Float32(0.0)
            } else {
                Data::Float64(0.0)
            };
            return from_value(v, &template, scaler);
        }
        Tag::OctetString => Data::OctetString(octets(v)?),
        Tag::VisibleString | Tag::Utf8String => {
            let s = text(v, "text")?;
            if tag == Tag::VisibleString {
                Data::VisibleString(s.as_bytes().to_vec())
            } else {
                Data::Utf8String(s.as_bytes().to_vec())
            }
        }
        Tag::DateTime => {
            let s = text(v, "an ISO 8601 date-time")?;
            Data::DateTime(
                DateTime::parse_iso(s).ok_or_else(|| ConvertError::DateTime(s.to_owned()))?,
            )
        }
        Tag::BitString => {
            let s = text(v, "0/1 text")?;
            let mut bytes = vec![0u8; s.len().div_ceil(8)];
            for (i, c) in s.chars().enumerate() {
                match (c, bytes.get_mut(i / 8)) {
                    ('1', Some(b)) => *b |= 0x80 >> (i % 8),
                    ('0', _) => {}
                    _ => return Err(ConvertError::BitString),
                }
            }
            Data::BitString {
                bits: s.chars().count(),
                bytes,
            }
        }
        Tag::Array | Tag::Structure | Tag::CompactArray | Tag::Date | Tag::Time => {
            return Err(ConvertError::NeedsTemplate(tag))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values() {
        assert_eq!(scaled(&Data::LongUnsigned(2301), -1), Value::Float(230.1));
        assert_eq!(scaled(&Data::DoubleLongUnsigned(5), 0), Value::UInt(5));
        assert_eq!(scaled(&Data::Long(-3), 3), Value::Float(-3000.0));
        assert_eq!(
            to_value(&Data::OctetString(vec![0x4C, 0x47])),
            Value::Str("4c47".into())
        );
        assert_eq!(
            to_value(&Data::VisibleString(b"abc".to_vec())),
            Value::Str("abc".into())
        );
        assert_eq!(
            to_value(&Data::BitString {
                bits: 3,
                bytes: vec![0xA0]
            }),
            Value::Str("101".into())
        );
        let s = Data::Structure(vec![Data::Integer(-1), Data::Enum(30)]);
        assert_eq!(scaler_unit(&s), Some((-1, 30)));
        assert_eq!(element(&s, &[1]), Some(&Data::Enum(30)));
        assert_eq!(parse_path("1.2").unwrap(), vec![1, 2]);
        assert!(parse_path("a").is_err());
        assert_eq!(
            identity_text(&Data::OctetString(b"LGZ123\0".to_vec())),
            Some("LGZ123".into())
        );
    }

    #[test]
    fn writes() {
        let t = Data::LongUnsigned(0);
        assert_eq!(
            from_value(&Value::Float(230.1), &t, -1).unwrap(),
            Data::LongUnsigned(2301)
        );
        assert!(from_value(&Value::Int(-1), &t, 0).is_err());
        assert!(from_value(&Value::Int(70_000), &t, 0).is_err());
        assert_eq!(
            from_value(&Value::Str("0a0b".into()), &Data::OctetString(vec![]), 0).unwrap(),
            Data::OctetString(vec![10, 11])
        );
        assert_eq!(
            from_value(&Value::Bool(false), &Data::Bool(true), 0).unwrap(),
            Data::Bool(false)
        );
        let st = Data::Structure(vec![Data::Unsigned(1), Data::Long(2)]);
        assert_eq!(
            from_value(&Value::Array(vec![Value::UInt(3), Value::Int(-4)]), &st, 0).unwrap(),
            Data::Structure(vec![Data::Unsigned(3), Data::Long(-4)])
        );
        assert_eq!(
            of_tag(&Value::UInt(0), Tag::Integer, 0).unwrap(),
            Data::Integer(0)
        );
        assert_eq!(
            from_value(&Value::Int(70_000), &t, 0),
            Err(ConvertError::Range {
                value: 70_000,
                tag: Tag::LongUnsigned
            })
        );
    }

    /// A write keeps the type of what was read, not the value: arrays
    /// keep their first element, strings are empty, and a big value is
    /// not kept at all.
    #[test]
    fn templates() {
        let d = Data::Structure(vec![
            Data::OctetString(vec![1; 300]),
            Data::Array(vec![Data::Long(1), Data::Long(2), Data::Long(3)]),
            Data::Unsigned(5),
        ]);
        let t = type_template(&d).unwrap();
        assert_eq!(
            t,
            Data::Structure(vec![
                Data::OctetString(Vec::new()),
                Data::Array(vec![Data::Long(1)]),
                Data::Unsigned(5),
            ])
        );
        assert!(fits_template(&t, &d));
        assert!(fits_template(&t, &t));
        assert!(!fits_template(&t, &Data::Unsigned(5)));
        assert!(!fits_template(
            &t,
            &Data::Structure(vec![Data::Null, Data::Array(vec![]), Data::Unsigned(1)])
        ));
        // the write takes the template as it took the value
        let v = Value::Array(vec![
            Value::from("0a"),
            Value::Array(vec![Value::Int(-1)]),
            Value::UInt(9),
        ]);
        assert_eq!(from_value(&v, &t, 0), from_value(&v, &d, 0));
        let wide = Data::Structure(vec![Data::Unsigned(0); MAX_TEMPLATE_NODES]);
        assert_eq!(type_template(&wide), None);
        let long = Data::Array(vec![Data::Unsigned(0); 100_000]);
        assert_eq!(
            type_template(&long),
            Some(Data::Array(vec![Data::Unsigned(0)]))
        );
    }
}
