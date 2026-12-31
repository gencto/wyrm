//! The layout of a structure (UDT or built-in) from its template, and a
//! whole structure's bytes as a map of its members and back (ADR 0067,
//! amendment 2026-12-17). Pure but [`resolve`], which reads the symbols
//! and templates it needs.
//!
//! A map's keys are the members' names as the template has them; hidden
//! members (a BOOL's host byte `ZZZZZZZZZZ…`, `__…`) are left out. A BOOL
//! member is a bool, a BOOL array member the bools of its words, an
//! array an array, a STRING-like member a text, a nested structure a
//! map. Encoding wants every member and no other: a value is never
//! guessed.

use crate::book::{self, Reading};
use crate::cip::{CipType, SymType};
use crate::path::TagPath;
use crate::value::{self, Conv, ConvError};
use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use wyrm_core::Value;
use wyrm_driver_api::LinkError;

/// What one member holds.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// `count` elements of an atomic type (`array`: declared as an array).
    Atomic {
        t: CipType,
        count: usize,
        array: bool,
    },
    /// A BOOL: bit `bit` of the byte at the member's offset.
    Bit(u8),
    /// A BOOL array of `words` 32-bit words.
    Bools { words: usize },
    /// A STRING-like structure of `size` bytes, `room` characters.
    Text { size: usize, room: usize },
    /// `count` structures (`array`: declared as an array).
    Struct {
        layout: Box<Layout>,
        count: usize,
        array: bool,
    },
}

/// One visible member.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub name: String,
    pub offset: usize,
    pub kind: Kind,
}

/// A structure's layout.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// The template's name.
    pub name: String,
    /// The structure handle Write Tag names it by.
    pub handle: u16,
    /// Its bytes.
    pub size: usize,
    pub fields: Vec<Field>,
    /// A hidden member that is not the host of a visible BOOL: a map does
    /// not show it, so the structure is not written whole.
    pub unseen: Option<String>,
}

fn hidden(name: &str) -> bool {
    name.starts_with("ZZZZZZZZZZ") || name.starts_with("__") || name.is_empty()
}

fn short(what: &str) -> ConvError {
    ConvError::Other(format!("{what}: the structure's bytes end before it"))
}

impl Kind {
    /// The bytes of the member.
    fn len(&self) -> usize {
        match self {
            Kind::Atomic { t, count, .. } => t.size().unwrap_or(1) * count,
            Kind::Bit(_) => 1,
            Kind::Bools { words } => words * 4,
            Kind::Text { size, .. } => *size,
            Kind::Struct { layout, count, .. } => layout.size * count,
        }
    }
}

impl Layout {
    /// The map of a structure's bytes.
    pub fn decode(&self, b: &[u8]) -> Result<Value, ConvError> {
        if b.len() < self.size {
            return Err(ConvError::Other(format!(
                "{} bytes for a {} of {} bytes",
                b.len(),
                self.name,
                self.size
            )));
        }
        let mut out = BTreeMap::new();
        for f in &self.fields {
            let at = b.get(f.offset..).ok_or_else(|| short(&f.name))?;
            let v = match &f.kind {
                Kind::Atomic { t, count, array } => {
                    let n = u16::try_from(*count)
                        .map_err(|e| ConvError::Other(format!("{}: {e}", f.name)))?;
                    let v = value::values(*t, at, n, &Conv::RAW)?;
                    if *array && *count == 1 {
                        Value::Array(vec![v])
                    } else {
                        v
                    }
                }
                Kind::Bit(bit) => {
                    let host = at.first().ok_or_else(|| short(&f.name))?;
                    Value::Bool(host >> bit & 1 == 1)
                }
                Kind::Bools { words } => {
                    let bytes = at.get(..words * 4).ok_or_else(|| short(&f.name))?;
                    Value::Array(
                        bytes
                            .iter()
                            .flat_map(|byte| (0..8).map(move |k| Value::Bool(byte >> k & 1 == 1)))
                            .collect(),
                    )
                }
                Kind::Text { size, .. } => {
                    let bytes = at.get(..*size).ok_or_else(|| short(&f.name))?;
                    Value::Str(value::string_of(bytes)?)
                }
                Kind::Struct {
                    layout,
                    count,
                    array,
                } => {
                    let mut items = Vec::with_capacity(*count);
                    for k in 0..*count {
                        let from = at.get(k * layout.size..).ok_or_else(|| short(&f.name))?;
                        items.push(layout.decode(from)?);
                    }
                    if *array {
                        Value::Array(items)
                    } else {
                        items.pop().ok_or_else(|| short(&f.name))?
                    }
                }
            };
            out.insert(f.name.clone(), v);
        }
        Ok(Value::Map(out))
    }

    /// The bytes of a structure holding `v`, a map of every visible
    /// member (names compared without case) and of no other name.
    /// Padding and hidden members are zeros, but the bits of BOOLs.
    pub fn encode(&self, v: &Value) -> Result<Vec<u8>, ConvError> {
        let mut out = vec![0u8; self.size];
        self.encode_into(v, &mut out, "")?;
        Ok(out)
    }

    fn encode_into(&self, v: &Value, out: &mut [u8], at: &str) -> Result<(), ConvError> {
        let m = match v {
            Value::Map(m) => m,
            _ => {
                return Err(ConvError::Other(format!(
                    "{}a {} is written as a map of its members",
                    prefix(at),
                    self.name
                )))
            }
        };
        if let Some(h) = &self.unseen {
            return Err(ConvError::Other(format!(
                "{}a {} has a hidden member ({h}) a whole write would set to zero: write its \
                 members one by one",
                prefix(at),
                self.name
            )));
        }
        let mut by_name: BTreeMap<String, (&String, &Value)> = BTreeMap::new();
        for (k, val) in m {
            if by_name.insert(k.to_lowercase(), (k, val)).is_some() {
                return Err(ConvError::Other(format!(
                    "{}{k:?} is named twice",
                    prefix(at)
                )));
            }
        }
        let mut missing = Vec::new();
        for f in &self.fields {
            let Some((_, val)) = by_name.remove(&f.name.to_lowercase()) else {
                missing.push(f.name.clone());
                continue;
            };
            let path = if at.is_empty() {
                f.name.clone()
            } else {
                format!("{at}.{}", f.name)
            };
            let dst = out
                .get_mut(f.offset..f.offset + f.kind.len())
                .ok_or_else(|| short(&path))?;
            encode_field(&f.kind, val, dst, &path)?;
        }
        if !missing.is_empty() {
            return Err(ConvError::Other(format!(
                "{}members missing: {} (a {} is written whole)",
                prefix(at),
                missing.join(", "),
                self.name
            )));
        }
        if !by_name.is_empty() {
            let names: Vec<&String> = by_name.values().map(|(k, _)| *k).collect();
            let known: Vec<&str> = self.fields.iter().map(|f| f.name.as_str()).collect();
            return Err(ConvError::Other(format!(
                "{}no member {names:?} in {} (it has {known:?})",
                prefix(at),
                self.name
            )));
        }
        Ok(())
    }
}

fn prefix(at: &str) -> String {
    if at.is_empty() {
        String::new()
    } else {
        format!("{at}: ")
    }
}

fn items<'v>(v: &'v Value, n: usize, path: &str) -> Result<&'v [Value], ConvError> {
    match v {
        Value::Array(a) if a.len() == n => Ok(a),
        _ => Err(ConvError::Other(format!(
            "{path}: expected an array of {n} values"
        ))),
    }
}

fn encode_field(kind: &Kind, v: &Value, dst: &mut [u8], path: &str) -> Result<(), ConvError> {
    let with = |e: ConvError| ConvError::Other(format!("{path}: {e}"));
    match kind {
        Kind::Atomic { t, count, array } => {
            let size = t.size().unwrap_or(1);
            let vals: &[Value] = if *array {
                items(v, *count, path)?
            } else {
                std::slice::from_ref(v)
            };
            for (k, it) in vals.iter().enumerate() {
                let b = value::encode_atomic(*t, it, &Conv::RAW).map_err(with)?;
                let d = dst
                    .get_mut(k * size..k * size + b.len())
                    .ok_or_else(|| short(path))?;
                d.copy_from_slice(&b);
            }
        }
        Kind::Bit(bit) => {
            let on = match v {
                Value::Bool(on) => on,
                _ => return Err(with(ConvError::Expected("true or false"))),
            };
            let host = dst.first_mut().ok_or_else(|| short(path))?;
            if *on {
                *host |= 1 << bit;
            } else {
                *host &= !(1 << bit);
            }
        }
        Kind::Bools { words } => {
            for (k, it) in items(v, words * 32, path)?.iter().enumerate() {
                let on = match it {
                    Value::Bool(on) => on,
                    _ => return Err(with(ConvError::Expected("an array of true or false"))),
                };
                if *on {
                    let byte = dst.get_mut(k / 8).ok_or_else(|| short(path))?;
                    *byte |= 1 << (k % 8);
                }
            }
        }
        Kind::Text { size, room } => {
            let b = value::encode_string(v, *size, *room).map_err(with)?;
            dst.get_mut(..b.len())
                .ok_or_else(|| short(path))?
                .copy_from_slice(&b);
        }
        Kind::Struct {
            layout,
            count,
            array,
        } => {
            let vals: &[Value] = if *array {
                items(v, *count, path)?
            } else {
                std::slice::from_ref(v)
            };
            for (k, it) in vals.iter().enumerate() {
                let d = dst
                    .get_mut(k * layout.size..(k + 1) * layout.size)
                    .ok_or_else(|| short(path))?;
                let elem = if *array {
                    format!("{path}[{k}]")
                } else {
                    path.to_owned()
                };
                layout.encode_into(it, d, &elem)?;
            }
        }
    }
    Ok(())
}

fn point(m: String) -> LinkError {
    LinkError::invalid_parameter(m)
}

/// The type of the tag `path` names (its elements' type for an element),
/// from the controller's symbols and templates.
pub(crate) async fn type_of(r: &mut Reading<'_>, path: &TagPath) -> Result<SymType, LinkError> {
    let mut segs = path.segments.iter();
    let first = segs.next().ok_or_else(|| point("an empty tag".into()))?;
    let (scope, name) = match first.name.strip_prefix(book::PROGRAM) {
        Some(_) => {
            let n = segs
                .next()
                .ok_or_else(|| point("a program without a tag".into()))?;
            (Some(first.name.as_str()), n)
        }
        None => (None, first),
    };
    let symbols = r.scope_symbols(scope).await?;
    let sym = symbols
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case(&name.name))
        .ok_or_else(|| point(format!("no symbol {:?}", name.name)))?;
    let mut ty = sym.ty;
    for seg in segs {
        let id = ty
            .template()
            .ok_or_else(|| point(format!("{:?} is no member of a structure", seg.name)))?;
        let (_, t) = r
            .template(id)
            .await?
            .ok_or_else(|| point(format!("no template {id}")))?;
        ty = t
            .members
            .iter()
            .find(|m| m.name.eq_ignore_ascii_case(&seg.name))
            .map(|m| m.ty)
            .ok_or_else(|| point(format!("no member {:?}", seg.name)))?;
    }
    Ok(ty)
}

type Built<'f> = Pin<Box<dyn Future<Output = Result<Layout, LinkError>> + Send + 'f>>;

/// The layout of template `id`, nested structures `depth` deep at most.
pub(crate) fn build<'f>(r: &'f mut Reading<'_>, id: u16, depth: usize) -> Built<'f> {
    Box::pin(async move {
        if depth > book::MAX_DEPTH {
            return Err(point(format!(
                "nested deeper than {} structures",
                book::MAX_DEPTH
            )));
        }
        let (info, t) = r
            .template(id)
            .await?
            .ok_or_else(|| point(format!("the controller does not give template {id}")))?;
        let size = usize::try_from(info.size).map_err(|e| point(e.to_string()))?;
        if size == 0 || size > crate::MAX_TAG_BYTES {
            return Err(point(format!(
                "{}: a structure of {size} bytes (1 to {} are read)",
                t.name,
                crate::MAX_TAG_BYTES
            )));
        }
        if !r.take_members(t.members.len() + 1) {
            return Err(point(format!(
                "{}: more than {} members in all",
                t.name,
                book::MAX_MEMBERS
            )));
        }
        let mut unseen = Vec::new();
        let mut fields = Vec::with_capacity(t.members.len());
        for m in &t.members {
            let mut offset = usize::try_from(m.offset).map_err(|e| point(e.to_string()))?;
            let array = m.ty.dims() > 0;
            let count = if array { usize::from(m.info).max(1) } else { 1 };
            if hidden(&m.name) {
                let one = m.ty.atomic().and_then(CipType::size).unwrap_or(1);
                unseen.push((m.name.clone(), offset..offset.saturating_add(one * count)));
                continue;
            }
            let kind = if let Some(a) = m.ty.atomic() {
                match a {
                    CipType::Dword if array => Kind::Bools { words: count },
                    // bit 0 to 7 of a SINT host (a UDT), 0 to 31 of a DINT
                    // one (a TIMER's EN, TT, DN)
                    CipType::Bool if !array => {
                        offset = offset.saturating_add(usize::from(m.info / 8));
                        Kind::Bit(u8::try_from(m.info % 8).map_err(|e| point(e.to_string()))?)
                    }
                    t => Kind::Atomic { t, count, array },
                }
            } else if let Some(sub) = m.ty.template() {
                let inner = build(r, sub, depth + 1).await?;
                let (_, st) = r
                    .template(sub)
                    .await?
                    .ok_or_else(|| point(format!("no template {sub}")))?;
                match st.string_capacity() {
                    Some(room) if !array => Kind::Text {
                        size: inner.size,
                        room: usize::from(room),
                    },
                    _ => Kind::Struct {
                        layout: Box::new(inner),
                        count,
                        array,
                    },
                }
            } else {
                return Err(point(format!(
                    "member {}: a type this link does not read (0x{:04X})",
                    m.name, m.ty.0
                )));
            };
            if offset.checked_add(kind.len()).is_none_or(|end| end > size) {
                return Err(point(format!(
                    "{}: member {} ends beyond its {size} bytes",
                    t.name, m.name
                )));
            }
            fields.push(Field {
                name: m.name.clone(),
                offset,
                kind,
            });
        }
        let hosts = |r: &std::ops::Range<usize>| {
            fields
                .iter()
                .any(|f| matches!(f.kind, Kind::Bit(_)) && r.contains(&f.offset))
        };
        let unseen = unseen
            .into_iter()
            .find(|(_, range)| !hosts(range))
            .map(|(name, _)| {
                if name.is_empty() {
                    "unnamed".into()
                } else {
                    name
                }
            });
        Ok(Layout {
            name: t.name,
            handle: info.handle,
            size,
            fields,
            unseen,
        })
    })
}

/// The layout of the structure tag `path` names.
pub(crate) async fn resolve(r: &mut Reading<'_>, path: &TagPath) -> Result<Layout, LinkError> {
    let ty = type_of(r, path).await?;
    let id = ty
        .template()
        .ok_or_else(|| point(format!("{path} is not a structure")))?;
    build(r, id, 0).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn motor() -> Layout {
        Layout {
            name: "MotorType".into(),
            handle: 0x1234,
            size: 24,
            unseen: None,
            fields: vec![
                Field {
                    name: "Speed".into(),
                    offset: 0,
                    kind: Kind::Atomic {
                        t: CipType::Real,
                        count: 1,
                        array: false,
                    },
                },
                Field {
                    name: "Run".into(),
                    offset: 4,
                    kind: Kind::Bit(2),
                },
                Field {
                    name: "Faults".into(),
                    offset: 8,
                    kind: Kind::Atomic {
                        t: CipType::Dint,
                        count: 4,
                        array: true,
                    },
                },
            ],
        }
    }

    #[test]
    fn structures_round_trip() {
        let l = motor();
        let v = Value::Map(BTreeMap::from([
            ("Speed".to_owned(), Value::Float(12.5)),
            ("Run".to_owned(), Value::Bool(true)),
            (
                "Faults".to_owned(),
                Value::Array(vec![
                    Value::Int(1),
                    Value::Int(-2),
                    Value::Int(3),
                    Value::Int(4),
                ]),
            ),
        ]));
        let b = l.encode(&v).unwrap();
        assert_eq!(b.len(), 24);
        assert_eq!(b[4], 0b100);
        assert_eq!(l.decode(&b).unwrap(), v);
        assert!(l.decode(&b[..20]).is_err());

        // names without case; a missing and an unknown member refused
        let mut m = match v.clone() {
            Value::Map(m) => m,
            other => panic!("{other:?}"),
        };
        let speed = m.remove("Speed").unwrap();
        m.insert("speed".into(), speed);
        assert_eq!(l.encode(&Value::Map(m.clone())).unwrap(), b);
        m.remove("Run");
        let e = l.encode(&Value::Map(m.clone())).unwrap_err().to_string();
        assert!(e.contains("missing: Run"), "{e}");
        m.insert("Run".into(), Value::Bool(false));
        m.insert("Torque".into(), Value::Float(1.0));
        let e = l.encode(&Value::Map(m)).unwrap_err().to_string();
        assert!(e.contains("Torque"), "{e}");
        assert!(l.encode(&Value::Float(1.0)).is_err());

        // nested, an array of structures, a text and BOOL words
        let outer = Layout {
            name: "Line".into(),
            handle: 1,
            size: 2 * 24 + 4 + 28,
            unseen: None,
            fields: vec![
                Field {
                    name: "M".into(),
                    offset: 0,
                    kind: Kind::Struct {
                        layout: Box::new(l.clone()),
                        count: 2,
                        array: true,
                    },
                },
                Field {
                    name: "Flags".into(),
                    offset: 48,
                    kind: Kind::Bools { words: 1 },
                },
                Field {
                    name: "Tag".into(),
                    offset: 52,
                    kind: Kind::Text { size: 28, room: 21 },
                },
            ],
        };
        let mut flags = vec![Value::Bool(false); 32];
        flags[9] = Value::Bool(true);
        let ov = Value::Map(BTreeMap::from([
            ("M".to_owned(), Value::Array(vec![v.clone(), v.clone()])),
            ("Flags".to_owned(), Value::Array(flags)),
            ("Tag".to_owned(), Value::from("line one")),
        ]));
        let ob = outer.encode(&ov).unwrap();
        assert_eq!(ob[49], 0b10);
        assert_eq!(outer.decode(&ob).unwrap(), ov);
        let bad = Value::Map(BTreeMap::from([
            ("M".to_owned(), Value::Array(vec![v.clone()])),
            ("Flags".to_owned(), Value::Array(vec![])),
            ("Tag".to_owned(), Value::from("x")),
        ]));
        assert!(outer.encode(&bad).is_err());
    }
}
