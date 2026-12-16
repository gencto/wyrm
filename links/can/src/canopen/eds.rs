//! The object dictionary of a CANopen device from its EDS or DCF (CiA 306:
//! an INI file, one section per object `[1018]` and sub-object
//! `[1018sub1]`), and the PDOs it maps. A DCF is an EDS with the values a
//! device is set to (`ParameterValue`) and its node id
//! (`[DeviceComissioning] NodeID`). Pure, bounded: [`MAX_BYTES`],
//! [`MAX_OBJECTS`]; an error names its line.

use super::{parse_number, CoType, CobId, MapEntry};
use std::collections::BTreeMap;

/// Most bytes of a file.
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
/// Most objects and sub-objects.
pub const MAX_OBJECTS: usize = 20_000;
/// TPDOs and RPDOs a device may have (CiA 301: 512 each).
pub const MAX_PDOS: u16 = 512;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("line {line}: {why}")]
pub struct EdsError {
    pub line: usize,
    pub why: String,
}

wyrm_core::name_enum! {
    /// `AccessType` of an object.
    pub enum Access as "access type" {
        Ro => "ro",
        Wo => "wo",
        Rw => "rw",
        Rwr => "rwr",
        Rww => "rww",
        Const => "const",
    }
}

impl Access {
    pub fn readable(self) -> bool {
        self != Access::Wo
    }

    pub fn writable(self) -> bool {
        matches!(self, Access::Wo | Access::Rw | Access::Rwr | Access::Rww)
    }
}

/// One object (sub-index 0 of a VAR) or sub-object.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    /// The `DataType` code (CiA 301 table 44).
    pub data_type: u32,
    pub access: Access,
    pub pdo_mapping: bool,
    /// `ParameterValue` (DCF) or else `DefaultValue`, as written.
    pub value: Option<String>,
    pub low: Option<String>,
    pub high: Option<String>,
}

/// An EDS or DCF read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Eds {
    pub product: String,
    pub vendor: String,
    /// The DCF's node id.
    pub node_id: Option<u8>,
    /// Objects of one value by (index, sub-index); a record or array's
    /// own name is in [`Eds::names`].
    pub entries: BTreeMap<(u16, u8), Entry>,
    /// The name of every object section (record and array names).
    pub names: BTreeMap<u16, String>,
    /// Sections skipped (not an object, comments, …).
    pub skipped: usize,
}

#[derive(Default)]
struct Section {
    line: usize,
    keys: BTreeMap<String, String>,
}

/// The object (and sub-index) a section header names: `1018`, `1018sub2`.
fn object_of(name: &str) -> Option<(u16, Option<u8>)> {
    let lower = name.to_ascii_lowercase();
    let (idx, sub) = match lower.split_once("sub") {
        Some((i, s)) => (i, Some(s)),
        None => (lower.as_str(), None),
    };
    if idx.len() != 4 {
        return None;
    }
    let index = u16::from_str_radix(idx, 16).ok()?;
    let sub = match sub {
        Some(s) => Some(
            u32::from_str_radix(s, 16)
                .ok()
                .and_then(|n| u8::try_from(n).ok())?,
        ),
        None => None,
    };
    Some((index, sub))
}

/// Read an EDS or DCF.
pub fn parse(text: &str) -> Result<Eds, EdsError> {
    if text.len() > MAX_BYTES {
        return Err(EdsError {
            line: 0,
            why: format!("more than {MAX_BYTES} bytes"),
        });
    }
    let mut sections: Vec<(String, Section)> = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = i + 1;
        let t = raw.trim();
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') {
            continue;
        }
        if let Some(rest) = t.strip_prefix('[') {
            let Some(name) = rest.strip_suffix(']') else {
                return Err(EdsError {
                    line,
                    why: "a section header without ]".into(),
                });
            };
            if sections.len() >= MAX_OBJECTS + 64 {
                return Err(EdsError {
                    line,
                    why: format!("more than {MAX_OBJECTS} sections"),
                });
            }
            sections.push((
                name.trim().to_owned(),
                Section {
                    line,
                    keys: BTreeMap::new(),
                },
            ));
            continue;
        }
        let Some((k, v)) = t.split_once('=') else {
            return Err(EdsError {
                line,
                why: format!("{t:?} is not key=value"),
            });
        };
        let Some((_, s)) = sections.last_mut() else {
            return Err(EdsError {
                line,
                why: "a value before any section".into(),
            });
        };
        s.keys
            .insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
    }
    let mut eds = Eds::default();
    for (name, s) in &sections {
        let get = |k: &str| s.keys.get(k).filter(|v| !v.is_empty()).cloned();
        match name.to_ascii_lowercase().as_str() {
            "deviceinfo" => {
                eds.product = get("productname").unwrap_or_default();
                eds.vendor = get("vendorname").unwrap_or_default();
                continue;
            }
            "devicecomissioning" | "devicecommissioning" => {
                eds.node_id = get("nodeid")
                    .and_then(|v| parse_number(&v))
                    .and_then(|n| u8::try_from(n).ok())
                    .filter(|n| (1..=super::MAX_NODE).contains(n));
                continue;
            }
            _ => {}
        }
        let Some((index, sub)) = object_of(name) else {
            eds.skipped += 1;
            continue;
        };
        let pname = get("parametername").unwrap_or_default();
        eds.names.entry(index).or_insert_with(|| pname.clone());
        let object_type = get("objecttype")
            .and_then(|v| parse_number(&v))
            .unwrap_or(0x7);
        // a record or array header holds only its name and SubNumber
        if sub.is_none() && object_type != 0x7 {
            continue;
        }
        let Some(dt) = get("datatype") else {
            eds.skipped += 1;
            continue;
        };
        let data_type = parse_number(&dt)
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| EdsError {
                line: s.line,
                why: format!("[{name}] DataType {dt:?} is not a number"),
            })?;
        let access = get("accesstype")
            .and_then(|a| Access::from_name(&a.to_ascii_lowercase()))
            .unwrap_or(Access::Ro);
        if eds.entries.len() >= MAX_OBJECTS {
            return Err(EdsError {
                line: s.line,
                why: format!("more than {MAX_OBJECTS} objects"),
            });
        }
        eds.entries.insert(
            (index, sub.unwrap_or(0)),
            Entry {
                name: pname,
                data_type,
                access,
                pdo_mapping: get("pdomapping").is_some_and(|v| v == "1"),
                value: get("parametervalue").or_else(|| get("defaultvalue")),
                low: get("lowlimit"),
                high: get("highlimit"),
            },
        );
    }
    Ok(eds)
}

/// One PDO with its mapping, as the dictionary sets it.
#[derive(Debug, Clone, PartialEq)]
pub struct Pdo {
    /// 1-based number.
    pub number: u16,
    pub rpdo: bool,
    pub cob_id: CobId,
    pub entries: Vec<MapEntry>,
}

impl Eds {
    fn number(&self, index: u16, sub: u8) -> Option<u64> {
        let v = self.entries.get(&(index, sub))?.value.as_deref()?;
        parse_number(v)
    }

    /// The valid PDOs of the dictionary: COB-ID from 0x1400/0x1800 + n
    /// sub 1, mapping from 0x1600/0x1A00 + n.
    pub fn pdos(&self) -> Vec<Pdo> {
        let mut out = Vec::new();
        for rpdo in [false, true] {
            let (comm, map) = if rpdo {
                (0x1400, 0x1600)
            } else {
                (0x1800, 0x1A00)
            };
            for n in 0..MAX_PDOS {
                let Some(cob) = self
                    .entries
                    .get(&(comm + n, 1))
                    .and_then(|e| e.value.as_deref())
                else {
                    continue;
                };
                let Some(cob_id) = CobId::parse(cob) else {
                    continue;
                };
                let count = self.number(map + n, 0).unwrap_or(0).min(64);
                let entries: Vec<MapEntry> = (1..=count)
                    .filter_map(|s| u8::try_from(s).ok())
                    .filter_map(|s| self.number(map + n, s))
                    .filter_map(|v| u32::try_from(v).ok())
                    .map(MapEntry::of)
                    .filter(|e| e.bits > 0)
                    .collect();
                if entries.is_empty() {
                    continue;
                }
                out.push(Pdo {
                    number: n + 1,
                    rpdo,
                    cob_id,
                    entries,
                });
            }
        }
        out
    }

    /// The name of an object for people: the record's name and the
    /// sub-object's.
    pub fn name_of(&self, index: u16, sub: u8) -> String {
        let own = self.entries.get(&(index, sub)).map(|e| e.name.as_str());
        let parent = self.names.get(&index).map(String::as_str);
        match (parent, own) {
            (Some(p), Some(o)) if !p.is_empty() && p != o && sub > 0 => format!("{p} {o}"),
            (_, Some(o)) if !o.is_empty() => o.to_owned(),
            (Some(p), _) if !p.is_empty() => format!("{p} {sub}"),
            _ => format!("obj_{index:04x}_{}", wyrm_core::hex::encode([sub])),
        }
    }

    /// The link's type of an object, when it takes it.
    pub fn co_type(&self, index: u16, sub: u8) -> Option<CoType> {
        CoType::of_eds(self.entries.get(&(index, sub))?.data_type)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;

    const SAMPLE: &str = "\
[DeviceInfo]
VendorName=WYRM
ProductName=IO 8

[1000]
ParameterName=Device type
ObjectType=0x7
DataType=0x0007
AccessType=ro
DefaultValue=0x000F0191

[1800]
ParameterName=TPDO1 communication parameter
ObjectType=0x9
SubNumber=2

[1800sub1]
ParameterName=COB-ID used by TPDO
DataType=0x0007
AccessType=rw
DefaultValue=$NODEID+0x180

[1A00]
ParameterName=TPDO1 mapping parameter
ObjectType=0x9
SubNumber=3

[1A00sub0]
ParameterName=Number of mapped objects
DataType=0x0005
AccessType=rw
DefaultValue=2

[1A00sub1]
ParameterName=Mapped object 1
DataType=0x0007
AccessType=rw
DefaultValue=0x60000108

[1A00sub2]
ParameterName=Mapped object 2
DataType=0x0007
AccessType=rw
DefaultValue=0x64010110

[6000]
ParameterName=Read input 8-bit
ObjectType=0x8
SubNumber=2

[6000sub1]
ParameterName=Input 1-8
DataType=0x0005
AccessType=ro
PDOMapping=1
DefaultValue=0

[6401]
ParameterName=Read analog input 16-bit
ObjectType=0x8
SubNumber=2

[6401sub1]
ParameterName=Analog input 1
DataType=0x0003
AccessType=ro
PDOMapping=1

[DeviceComissioning]
NodeID=5
";

    #[test]
    fn objects_and_pdos() {
        let e = parse(SAMPLE).unwrap();
        assert_eq!(e.product, "IO 8");
        assert_eq!(e.node_id, Some(5));
        assert_eq!(e.co_type(0x1000, 0), Some(CoType::U32));
        assert_eq!(
            e.name_of(0x6401, 1),
            "Read analog input 16-bit Analog input 1"
        );
        let pdos = e.pdos();
        assert_eq!(pdos.len(), 1);
        let p = &pdos[0];
        assert_eq!((p.number, p.rpdo), (1, false));
        assert_eq!(p.cob_id.key(5).id, 0x185);
        assert_eq!(p.entries.len(), 2);
        assert_eq!(
            (p.entries[1].index, p.entries[1].sub, p.entries[1].bits),
            (0x6401, 1, 16)
        );
    }

    #[test]
    fn errors_name_their_line() {
        let e = parse("[1000]\nDataType\n").unwrap_err();
        assert_eq!(e.line, 2);
        assert_eq!(parse("[1000]\nDataType=x\n").unwrap_err().line, 1);
    }
}
