//! Addresses and their EPATH bytes (CIP Vol 1 appendix C): Logix tag
//! paths (ANSI extended symbolic and element segments), CIP attribute
//! paths (logical segments) and routes (port segments). Pure: no I/O.

use std::fmt;
use std::net::Ipv4Addr;

/// A text that is no address, with what is wrong.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct PathError(pub String);

fn bad(m: impl Into<String>) -> PathError {
    PathError(m.into())
}

/// The longest name of one segment (Logix names are at most 40
/// characters; program-scope prefixes are longer).
pub const MAX_NAME: usize = 82;
/// The most dimensions of a Logix array.
pub const MAX_DIMS: usize = 3;
/// The highest bit of a Logix integer (LINT).
pub const MAX_BIT: u8 = 63;

/// One member of a tag path: a name with its element indexes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub name: String,
    pub index: Vec<u32>,
}

/// A Logix tag path: `Program:Main.Motor[3].Speed`, with a final bit
/// (`Flags.5`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagPath {
    pub segments: Vec<Segment>,
    pub bit: Option<u8>,
}

fn check_name(name: &str, first: bool) -> Result<(), PathError> {
    if name.is_empty() {
        return Err(bad("an empty name"));
    }
    if name.len() > MAX_NAME {
        return Err(bad(format!("{name:?}: longer than {MAX_NAME} characters")));
    }
    // `Program:Main` scopes the tag after it to a program
    let (scope, rest) = match name.split_once(':') {
        Some((s, r)) if first => (Some(s), r),
        Some(_) => {
            return Err(bad(format!(
                "{name:?}: ':' only in the first name (Program:<name>)"
            )))
        }
        None => (None, name),
    };
    for part in scope.into_iter().chain(std::iter::once(rest)) {
        let mut chars = part.chars();
        match chars.next() {
            Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
            _ => return Err(bad(format!("{name:?}: a name starts with a letter or '_'"))),
        }
        if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(bad(format!("{name:?}: letters, digits and '_' only")));
        }
    }
    Ok(())
}

fn parse_index(text: &str) -> Result<Vec<u32>, PathError> {
    let index: Vec<u32> = text
        .split(',')
        .map(|n| {
            n.trim()
                .parse::<u32>()
                .map_err(|e| bad(format!("index {n:?}: {e}")))
        })
        .collect::<Result<_, _>>()?;
    if index.len() > MAX_DIMS {
        return Err(bad(format!("[{text}]: at most {MAX_DIMS} dimensions")));
    }
    Ok(index)
}

impl TagPath {
    pub fn parse(text: &str) -> Result<TagPath, PathError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(bad("an empty tag"));
        }
        let parts: Vec<&str> = text.split('.').collect();
        let mut segments = Vec::with_capacity(parts.len());
        let mut bit = None;
        let last = parts.len() - 1;
        for (i, part) in parts.iter().enumerate() {
            let part = part.trim();
            if i == last && i > 0 && !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()) {
                let b: u8 = part
                    .parse()
                    .map_err(|e| bad(format!("bit {part:?}: {e}")))?;
                if b > MAX_BIT {
                    return Err(bad(format!("bit {b}: at most {MAX_BIT}")));
                }
                bit = Some(b);
                continue;
            }
            let (name, index) = match part.split_once('[') {
                Some((name, rest)) => {
                    let inner = rest
                        .strip_suffix(']')
                        .ok_or_else(|| bad(format!("{part:?}: no closing ']'")))?;
                    (name.trim(), parse_index(inner)?)
                }
                None => (part, Vec::new()),
            };
            check_name(name, i == 0)?;
            segments.push(Segment {
                name: name.to_owned(),
                index,
            });
        }
        Ok(TagPath { segments, bit })
    }

    /// The path of the whole tag, before its first member: what the
    /// symbol table names (`Program:Main.Tag`).
    pub fn base(&self) -> &str {
        self.segments.first().map_or("", |s| s.name.as_str())
    }

    /// The last segment has exactly one index (an element of a
    /// one-dimension array).
    pub fn last_index(&self) -> Option<u32> {
        match self.segments.last()?.index.as_slice() {
            [i] => Some(*i),
            _ => None,
        }
    }

    /// For an element of a BOOL array: the path of the DWORD that holds
    /// it, and its bit.
    pub fn bool_element(&self) -> Option<(TagPath, u8)> {
        let i = self.last_index()?;
        if self.bit.is_some() {
            return None;
        }
        let mut p = self.clone();
        let last = p.segments.last_mut()?;
        last.index = vec![i / 32];
        let bit = u8::try_from(i % 32).ok()?;
        Some((p, bit))
    }

    /// The path without its bit.
    pub fn without_bit(&self) -> TagPath {
        TagPath {
            segments: self.segments.clone(),
            bit: None,
        }
    }

    /// The EPATH (the bit is not part of it).
    pub fn epath(&self) -> Result<Vec<u8>, PathError> {
        let mut out = Vec::new();
        for s in &self.segments {
            symbolic(&mut out, &s.name)?;
            for &i in &s.index {
                element(&mut out, i);
            }
        }
        Ok(out)
    }
}

impl fmt::Display for TagPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, s) in self.segments.iter().enumerate() {
            if i > 0 {
                f.write_str(".")?;
            }
            f.write_str(&s.name)?;
            if !s.index.is_empty() {
                f.write_str("[")?;
                for (k, n) in s.index.iter().enumerate() {
                    if k > 0 {
                        f.write_str(",")?;
                    }
                    write!(f, "{n}")?;
                }
                f.write_str("]")?;
            }
        }
        if let Some(b) = self.bit {
            write!(f, ".{b}")?;
        }
        Ok(())
    }
}

/// An ANSI extended symbolic segment (0x91), padded to a whole word.
pub fn symbolic(out: &mut Vec<u8>, name: &str) -> Result<(), PathError> {
    let len = u8::try_from(name.len()).map_err(|e| bad(format!("{name:?}: too long ({e})")))?;
    out.push(0x91);
    out.push(len);
    out.extend_from_slice(name.as_bytes());
    if !name.len().is_multiple_of(2) {
        out.push(0);
    }
    Ok(())
}

/// An element segment (0x28, 0x29, 0x2A by size).
pub fn element(out: &mut Vec<u8>, i: u32) {
    if let Ok(b) = u8::try_from(i) {
        out.extend_from_slice(&[0x28, b]);
    } else if let Ok(w) = u16::try_from(i) {
        out.extend_from_slice(&[0x29, 0]);
        out.extend_from_slice(&w.to_le_bytes());
    } else {
        out.extend_from_slice(&[0x2A, 0]);
        out.extend_from_slice(&i.to_le_bytes());
    }
}

/// A logical segment of `kind` (0x20 class, 0x24 instance, 0x30
/// attribute), 8 or 16 bits.
fn logical(out: &mut Vec<u8>, kind: u8, v: u16) {
    if let Ok(b) = u8::try_from(v) {
        out.extend_from_slice(&[kind, b]);
    } else {
        out.extend_from_slice(&[kind | 1, 0]);
        out.extend_from_slice(&v.to_le_bytes());
    }
}

/// The path of `class`/`instance`, and of an attribute when given.
pub fn object(class: u16, instance: u16, attribute: Option<u16>) -> Vec<u8> {
    let mut out = Vec::with_capacity(8);
    logical(&mut out, 0x20, class);
    logical(&mut out, 0x24, instance);
    if let Some(a) = attribute {
        logical(&mut out, 0x30, a);
    }
    out
}

/// A CIP attribute: `@class/instance/attribute`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttrPath {
    pub class: u16,
    pub instance: u16,
    pub attribute: u16,
}

fn number(text: &str) -> Result<u16, PathError> {
    let t = text.trim();
    let r = match t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        Some(hex) => u16::from_str_radix(hex, 16),
        None => t.parse::<u16>(),
    };
    r.map_err(|e| {
        bad(format!(
            "{t:?}: a number 0…65535 in decimal or 0x hex ({e})"
        ))
    })
}

impl AttrPath {
    /// The prefix of an attribute address.
    pub const PREFIX: char = '@';

    pub fn parse(text: &str) -> Result<AttrPath, PathError> {
        let rest = text.trim().strip_prefix(Self::PREFIX).ok_or_else(|| {
            bad(format!(
                "{text:?}: an attribute is @class/instance/attribute"
            ))
        })?;
        let parts: Vec<&str> = rest.split('/').collect();
        let [c, i, a] = parts.as_slice() else {
            return Err(bad(format!(
                "{text:?}: an attribute is @class/instance/attribute"
            )));
        };
        Ok(AttrPath {
            class: number(c)?,
            instance: number(i)?,
            attribute: number(a)?,
        })
    }

    /// The path of the attribute.
    pub fn epath(&self) -> Vec<u8> {
        object(self.class, self.instance, Some(self.attribute))
    }
}

impl fmt::Display for AttrPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "@{}/{}/{}", self.class, self.instance, self.attribute)
    }
}

/// A point's address: a tag or an attribute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Address {
    Tag(TagPath),
    Attr(AttrPath),
    /// A PCCC data table address (SLC 500, MicroLogix, PLC-5).
    Pccc(crate::pccc::Addr),
}

impl Address {
    pub fn parse(text: &str) -> Result<Address, PathError> {
        if text.trim_start().starts_with(AttrPath::PREFIX) {
            AttrPath::parse(text).map(Address::Attr)
        } else if crate::pccc::looks_like(text) {
            crate::pccc::Addr::parse(text)
                .map(Address::Pccc)
                .map_err(|e| PathError(e.to_string()))
        } else {
            TagPath::parse(text).map(Address::Tag)
        }
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Address::Tag(t) => t.fmt(f),
            Address::Attr(a) => a.fmt(f),
            Address::Pccc(a) => a.fmt(f),
        }
    }
}

/// One hop of a route: out of `port` to `link` (a slot or a node
/// number, or an IP address).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    Number(u8),
    Ip(Ipv4Addr),
}

/// A route: hops from the module the session talks to; empty = that
/// module.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Route {
    pub hops: Vec<(u8, Link)>,
}

/// The highest port number of a one-byte port segment.
const MAX_PORT: u8 = 14;

impl Route {
    /// `1,0` or `1,0,2,10.0.0.5,1,3`: pairs of port and link.
    pub fn parse(text: &str) -> Result<Route, PathError> {
        let t = text.trim();
        if t.is_empty() {
            return Ok(Route::default());
        }
        let items: Vec<&str> = t.split(',').map(str::trim).collect();
        if !items.len().is_multiple_of(2) {
            return Err(bad(format!(
                "{t:?}: pairs of port and link (1,0 = backplane, slot 0)"
            )));
        }
        let mut hops = Vec::with_capacity(items.len() / 2);
        for pair in items.chunks(2) {
            let [port, link] = pair else {
                return Err(bad(format!("{t:?}: pairs of port and link")));
            };
            let port: u8 = port
                .parse()
                .map_err(|e| bad(format!("port {port:?}: {e}")))?;
            if port == 0 || port > MAX_PORT {
                return Err(bad(format!("port {port}: 1…{MAX_PORT}")));
            }
            let link = if link.contains('.') {
                Link::Ip(
                    link.parse()
                        .map_err(|e| bad(format!("link {link:?}: {e}")))?,
                )
            } else {
                Link::Number(
                    link.parse()
                        .map_err(|e| bad(format!("link {link:?}: 0…255 or an IP address ({e})")))?,
                )
            };
            hops.push((port, link));
        }
        Ok(Route { hops })
    }

    pub fn is_empty(&self) -> bool {
        self.hops.is_empty()
    }

    /// The port segments (a whole number of words).
    pub fn epath(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for (port, link) in &self.hops {
            match link {
                Link::Number(n) => out.extend_from_slice(&[*port, *n]),
                Link::Ip(ip) => {
                    let text = ip.to_string();
                    out.push(0x10 | *port);
                    // at most 15 characters
                    out.push(u8::try_from(text.len()).unwrap_or(15));
                    out.extend_from_slice(text.as_bytes());
                    if !text.len().is_multiple_of(2) {
                        out.push(0);
                    }
                }
            }
        }
        out
    }
}

impl fmt::Display for Route {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, (port, link)) in self.hops.iter().enumerate() {
            if i > 0 {
                f.write_str(",")?;
            }
            match link {
                Link::Number(n) => write!(f, "{port},{n}")?,
                Link::Ip(ip) => write!(f, "{port},{ip}")?,
            }
        }
        Ok(())
    }
}

/// The size of `path` in 16-bit words, as a path size byte.
pub fn words(path: &[u8]) -> Result<u8, PathError> {
    u8::try_from(path.len() / 2).map_err(|e| bad(format!("a path of {} bytes: {e}", path.len())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_paths_parse_and_encode() {
        let p = TagPath::parse("Program:Main.Motor[3].Speed").unwrap();
        assert_eq!(p.to_string(), "Program:Main.Motor[3].Speed");
        assert_eq!(p.base(), "Program:Main");
        let e = p.epath().unwrap();
        let mut want = vec![0x91, 12];
        want.extend_from_slice(b"Program:Main");
        want.extend_from_slice(&[0x91, 5]);
        want.extend_from_slice(b"Motor");
        want.extend_from_slice(&[0, 0x28, 3, 0x91, 5]);
        want.extend_from_slice(b"Speed");
        want.push(0);
        assert_eq!(e, want);

        let p = TagPath::parse("A[1, 300 ,70000].7").unwrap();
        assert_eq!(p.bit, Some(7));
        assert_eq!(
            p.epath().unwrap(),
            vec![0x91, 1, b'A', 0, 0x28, 1, 0x29, 0, 0x2C, 0x01, 0x2A, 0, 0x70, 0x11, 0x01, 0x00]
        );
        assert_eq!(p.to_string(), "A[1,300,70000].7");

        for bad in [
            "",
            "1abc",
            "a b",
            "a.b:c",
            "a[1",
            "a[x]",
            "a[1,2,3,4]",
            "a.64",
            "a..b",
            "Ab-c",
        ] {
            assert!(TagPath::parse(bad).is_err(), "{bad:?}");
        }
        // a bare number is no tag, a number after a dot is a bit
        assert!(TagPath::parse("5").is_err());
        assert_eq!(TagPath::parse("Flags.31").unwrap().bit, Some(31));
    }

    #[test]
    fn bool_array_elements_map_to_their_dword() {
        let p = TagPath::parse("Flags[37]").unwrap();
        let (d, bit) = p.bool_element().unwrap();
        assert_eq!((d.to_string(), bit), ("Flags[1]".into(), 5));
        assert!(TagPath::parse("Flags[1,2]")
            .unwrap()
            .bool_element()
            .is_none());
        assert!(TagPath::parse("Flags").unwrap().bool_element().is_none());
    }

    #[test]
    fn attributes_and_routes() {
        let a = AttrPath::parse("@1/1/7").unwrap();
        assert_eq!(a.epath(), vec![0x20, 1, 0x24, 1, 0x30, 7]);
        let a = AttrPath::parse("@0x300/0x1234/2").unwrap();
        assert_eq!(
            a.epath(),
            vec![0x21, 0, 0x00, 0x03, 0x25, 0, 0x34, 0x12, 0x30, 2]
        );
        assert!(AttrPath::parse("@1/1").is_err());
        assert!(AttrPath::parse("@1/1/70000").is_err());
        assert!(matches!(Address::parse("@1/1/1"), Ok(Address::Attr(_))));

        assert_eq!(Route::parse("1,0").unwrap().epath(), vec![1, 0]);
        assert!(Route::parse("").unwrap().is_empty());
        let r = Route::parse("1, 2, 2,10.0.0.5").unwrap();
        let mut want = vec![1, 2, 0x12, 8];
        want.extend_from_slice(b"10.0.0.5");
        assert_eq!(r.epath(), want);
        assert_eq!(r.to_string(), "1,2,2,10.0.0.5");
        let r = Route::parse("2,10.0.0.15").unwrap();
        assert_eq!(r.epath().len() % 2, 0);
        for bad in ["1", "0,1", "15,0", "1,300", "1,x.y"] {
            assert!(Route::parse(bad).is_err(), "{bad:?}");
        }
        assert_eq!(words(&[0; 8]).unwrap(), 4);
    }
}
