//! A-XDR data of xDLMS (IEC 62056-6-2 / DLMS UA Blue Book, `Data` CHOICE):
//! the value of a COSEM attribute on the wire, encoded and decoded.
//!
//! Every type the link reads or writes is here: null, array, structure,
//! boolean, bit-string, double-long(-unsigned), octet-string,
//! visible-string, utf8-string, bcd, integer, long, unsigned,
//! long-unsigned, compact-array (decoded into an array, never encoded),
//! long64(-unsigned), enum, float32, float64, date-time, date and time.
//! Lengths use the A-XDR (BER-like) form: one byte below 0x80, else
//! `0x80 | n` and `n` bytes big endian.

use thiserror::Error;

wyrm_core::wire_enum! {
    /// The tag of a `Data` CHOICE.
    pub enum Tag {
        Null = 0 => "null-data",
        Array = 1 => "array",
        Structure = 2 => "structure",
        Boolean = 3 => "boolean",
        BitString = 4 => "bit-string",
        DoubleLong = 5 => "double-long",
        DoubleLongUnsigned = 6 => "double-long-unsigned",
        OctetString = 9 => "octet-string",
        VisibleString = 10 => "visible-string",
        Utf8String = 12 => "utf8-string",
        Bcd = 13 => "bcd",
        Integer = 15 => "integer",
        Long = 16 => "long",
        Unsigned = 17 => "unsigned",
        LongUnsigned = 18 => "long-unsigned",
        CompactArray = 19 => "compact-array",
        Long64 = 20 => "long64",
        Long64Unsigned = 21 => "long64-unsigned",
        Enum = 22 => "enum",
        Float32 = 23 => "float32",
        Float64 = 24 => "float64",
        DateTime = 25 => "date-time",
        Date = 26 => "date",
        Time = 27 => "time",
    }
}

/// Nesting of arrays and structures a decoder follows at most.
pub const MAX_DEPTH: usize = 16;
/// Elements of one compact array at most (its elements may be empty).
pub const MAX_COMPACT: usize = 100_000;

/// One A-XDR value.
#[derive(Debug, Clone, PartialEq)]
pub enum Data {
    Null,
    Array(Vec<Data>),
    Structure(Vec<Data>),
    Bool(bool),
    /// `bits` bits, first bit in the high bit of the first byte.
    BitString {
        bits: usize,
        bytes: Vec<u8>,
    },
    DoubleLong(i32),
    DoubleLongUnsigned(u32),
    OctetString(Vec<u8>),
    VisibleString(Vec<u8>),
    Utf8String(Vec<u8>),
    Bcd(i8),
    Integer(i8),
    Long(i16),
    Unsigned(u8),
    LongUnsigned(u16),
    Long64(i64),
    Long64Unsigned(u64),
    Enum(u8),
    Float32(f32),
    Float64(f64),
    DateTime([u8; 12]),
    Date([u8; 5]),
    Time([u8; 4]),
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum AxdrError {
    #[error("the data ends early")]
    Short,
    #[error("unknown data type {0}")]
    Tag(u8),
    #[error("nested deeper than {MAX_DEPTH}")]
    Depth,
    #[error("length {0} out of range")]
    Length(u64),
    #[error("compact array: {0}")]
    Compact(&'static str),
}

impl Data {
    /// The tag this value is sent with.
    pub fn tag(&self) -> Tag {
        match self {
            Data::Null => Tag::Null,
            Data::Array(_) => Tag::Array,
            Data::Structure(_) => Tag::Structure,
            Data::Bool(_) => Tag::Boolean,
            Data::BitString { .. } => Tag::BitString,
            Data::DoubleLong(_) => Tag::DoubleLong,
            Data::DoubleLongUnsigned(_) => Tag::DoubleLongUnsigned,
            Data::OctetString(_) => Tag::OctetString,
            Data::VisibleString(_) => Tag::VisibleString,
            Data::Utf8String(_) => Tag::Utf8String,
            Data::Bcd(_) => Tag::Bcd,
            Data::Integer(_) => Tag::Integer,
            Data::Long(_) => Tag::Long,
            Data::Unsigned(_) => Tag::Unsigned,
            Data::LongUnsigned(_) => Tag::LongUnsigned,
            Data::Long64(_) => Tag::Long64,
            Data::Long64Unsigned(_) => Tag::Long64Unsigned,
            Data::Enum(_) => Tag::Enum,
            Data::Float32(_) => Tag::Float32,
            Data::Float64(_) => Tag::Float64,
            Data::DateTime(_) => Tag::DateTime,
            Data::Date(_) => Tag::Date,
            Data::Time(_) => Tag::Time,
        }
    }

    /// A whole number, when this is one (integers, enum, bcd).
    pub fn as_i128(&self) -> Option<i128> {
        Some(match self {
            Data::DoubleLong(v) => i128::from(*v),
            Data::DoubleLongUnsigned(v) => i128::from(*v),
            Data::Bcd(v) | Data::Integer(v) => i128::from(*v),
            Data::Long(v) => i128::from(*v),
            Data::Unsigned(v) | Data::Enum(v) => i128::from(*v),
            Data::LongUnsigned(v) => i128::from(*v),
            Data::Long64(v) => i128::from(*v),
            Data::Long64Unsigned(v) => i128::from(*v),
            _ => return None,
        })
    }

    /// The elements of an array or a structure.
    pub fn items(&self) -> Option<&[Data]> {
        match self {
            Data::Array(v) | Data::Structure(v) => Some(v),
            _ => None,
        }
    }

    /// The bytes of an octet-string or a visible string.
    pub fn bytes(&self) -> Option<&[u8]> {
        match self {
            Data::OctetString(b) | Data::VisibleString(b) | Data::Utf8String(b) => Some(b),
            _ => None,
        }
    }

    /// Append the A-XDR encoding of `self` to `out`.
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.push(self.tag().code());
        match self {
            Data::Null => {}
            Data::Array(v) | Data::Structure(v) => {
                put_len(out, v.len());
                for d in v {
                    d.encode(out);
                }
            }
            Data::Bool(b) => out.push(u8::from(*b)),
            Data::BitString { bits, bytes } => {
                put_len(out, *bits);
                out.extend_from_slice(bytes);
            }
            Data::DoubleLong(v) => out.extend_from_slice(&v.to_be_bytes()),
            Data::DoubleLongUnsigned(v) => out.extend_from_slice(&v.to_be_bytes()),
            Data::OctetString(b) | Data::VisibleString(b) | Data::Utf8String(b) => {
                put_len(out, b.len());
                out.extend_from_slice(b);
            }
            Data::Bcd(v) | Data::Integer(v) => out.extend_from_slice(&v.to_be_bytes()),
            Data::Long(v) => out.extend_from_slice(&v.to_be_bytes()),
            Data::Unsigned(v) | Data::Enum(v) => out.push(*v),
            Data::LongUnsigned(v) => out.extend_from_slice(&v.to_be_bytes()),
            Data::Long64(v) => out.extend_from_slice(&v.to_be_bytes()),
            Data::Long64Unsigned(v) => out.extend_from_slice(&v.to_be_bytes()),
            Data::Float32(v) => out.extend_from_slice(&v.to_be_bytes()),
            Data::Float64(v) => out.extend_from_slice(&v.to_be_bytes()),
            Data::DateTime(b) => out.extend_from_slice(b),
            Data::Date(b) => out.extend_from_slice(b),
            Data::Time(b) => out.extend_from_slice(b),
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.encode(&mut out);
        out
    }

    /// Decode one value that fills `bytes` exactly.
    pub fn from_bytes(bytes: &[u8]) -> Result<Data, AxdrError> {
        let mut r = Reader::new(bytes);
        let d = r.data()?;
        if r.rest().is_empty() {
            Ok(d)
        } else {
            Err(AxdrError::Length(
                u64::try_from(r.rest().len()).unwrap_or(u64::MAX),
            ))
        }
    }
}

/// Append an A-XDR length.
pub fn put_len(out: &mut Vec<u8>, len: usize) {
    if let Ok(b) = u8::try_from(len) {
        if b < 0x80 {
            out.push(b);
            return;
        }
        out.extend_from_slice(&[0x81, b]);
    } else if let Ok(w) = u16::try_from(len) {
        out.push(0x82);
        out.extend_from_slice(&w.to_be_bytes());
    } else {
        // a length past 4 GiB never reaches an encoder: PDUs are bounded
        let w = u32::try_from(len).unwrap_or(u32::MAX);
        out.push(0x84);
        out.extend_from_slice(&w.to_be_bytes());
    }
}

/// A cursor over received bytes; every read is bounds checked.
pub struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Reader { bytes, at: 0 }
    }

    /// What is not read yet.
    pub fn rest(&self) -> &'a [u8] {
        self.bytes.get(self.at..).unwrap_or(&[])
    }

    pub fn take(&mut self, n: usize) -> Result<&'a [u8], AxdrError> {
        let end = self.at.checked_add(n).ok_or(AxdrError::Short)?;
        let s = self.bytes.get(self.at..end).ok_or(AxdrError::Short)?;
        self.at = end;
        Ok(s)
    }

    pub fn array<const N: usize>(&mut self) -> Result<[u8; N], AxdrError> {
        let s = self.take(N)?;
        let mut a = [0u8; N];
        a.copy_from_slice(s);
        Ok(a)
    }

    pub fn u8(&mut self) -> Result<u8, AxdrError> {
        Ok(self.array::<1>()?[0])
    }

    pub fn u16(&mut self) -> Result<u16, AxdrError> {
        Ok(u16::from_be_bytes(self.array()?))
    }

    pub fn u32(&mut self) -> Result<u32, AxdrError> {
        Ok(u32::from_be_bytes(self.array()?))
    }

    /// An A-XDR length.
    pub fn length(&mut self) -> Result<usize, AxdrError> {
        let first = self.u8()?;
        if first < 0x80 {
            return Ok(usize::from(first));
        }
        let n = usize::from(first & 0x7F);
        if n == 0 || n > 4 {
            return Err(AxdrError::Length(u64::from(first)));
        }
        let mut v: u64 = 0;
        for b in self.take(n)? {
            v = (v << 8) | u64::from(*b);
        }
        let len = usize::try_from(v).map_err(|_e| AxdrError::Length(v))?;
        // no length can be longer than what is left (elements take a byte
        // at least; a compact array is bounded on its own)
        if len > self.bytes.len() {
            return Err(AxdrError::Length(v));
        }
        Ok(len)
    }

    /// One `Data`.
    pub fn data(&mut self) -> Result<Data, AxdrError> {
        self.data_at(0)
    }

    fn data_at(&mut self, depth: usize) -> Result<Data, AxdrError> {
        let code = self.u8()?;
        let tag = Tag::try_from(code).map_err(AxdrError::Tag)?;
        self.body(tag, depth)
    }

    fn body(&mut self, tag: Tag, depth: usize) -> Result<Data, AxdrError> {
        Ok(match tag {
            Tag::Null => Data::Null,
            Tag::Array | Tag::Structure => {
                if depth >= MAX_DEPTH {
                    return Err(AxdrError::Depth);
                }
                let n = self.length()?;
                let mut v = Vec::with_capacity(n.min(1024));
                for _ in 0..n {
                    v.push(self.data_at(depth + 1)?);
                }
                if tag == Tag::Array {
                    Data::Array(v)
                } else {
                    Data::Structure(v)
                }
            }
            Tag::Boolean => Data::Bool(self.u8()? != 0),
            Tag::BitString => {
                let bits = self.length()?;
                let bytes = self.take(bits.div_ceil(8))?.to_vec();
                Data::BitString { bits, bytes }
            }
            Tag::DoubleLong => Data::DoubleLong(i32::from_be_bytes(self.array()?)),
            Tag::DoubleLongUnsigned => Data::DoubleLongUnsigned(self.u32()?),
            Tag::OctetString => Data::OctetString(self.counted()?),
            Tag::VisibleString => Data::VisibleString(self.counted()?),
            Tag::Utf8String => Data::Utf8String(self.counted()?),
            Tag::Bcd => Data::Bcd(i8::from_be_bytes(self.array()?)),
            Tag::Integer => Data::Integer(i8::from_be_bytes(self.array()?)),
            Tag::Long => Data::Long(i16::from_be_bytes(self.array()?)),
            Tag::Unsigned => Data::Unsigned(self.u8()?),
            Tag::LongUnsigned => Data::LongUnsigned(self.u16()?),
            Tag::CompactArray => self.compact(depth)?,
            Tag::Long64 => Data::Long64(i64::from_be_bytes(self.array()?)),
            Tag::Long64Unsigned => Data::Long64Unsigned(u64::from_be_bytes(self.array()?)),
            Tag::Enum => Data::Enum(self.u8()?),
            Tag::Float32 => Data::Float32(f32::from_be_bytes(self.array()?)),
            Tag::Float64 => Data::Float64(f64::from_be_bytes(self.array()?)),
            Tag::DateTime => Data::DateTime(self.array()?),
            Tag::Date => Data::Date(self.array()?),
            Tag::Time => Data::Time(self.array()?),
        })
    }

    fn counted(&mut self) -> Result<Vec<u8>, AxdrError> {
        let n = self.length()?;
        Ok(self.take(n)?.to_vec())
    }

    /// `compact-array {contents-description, array-contents}`: the type
    /// once, then the elements' bodies without tags in one octet string.
    fn compact(&mut self, depth: usize) -> Result<Data, AxdrError> {
        if depth >= MAX_DEPTH {
            return Err(AxdrError::Depth);
        }
        let desc = TypeDesc::read(self, depth)?;
        let body = self.counted()?;
        let mut r = Reader::new(&body);
        let mut v = Vec::new();
        while !r.rest().is_empty() {
            if v.len() >= MAX_COMPACT {
                return Err(AxdrError::Compact("too many elements"));
            }
            let before = r.at;
            v.push(desc.read_body(&mut r, depth + 1)?);
            if r.at == before {
                return Err(AxdrError::Compact("an element of no bytes"));
            }
        }
        Ok(Data::Array(v))
    }
}

/// The type description of a compact array.
#[derive(Debug, Clone, PartialEq)]
enum TypeDesc {
    Simple(Tag),
    Array(u16, Box<TypeDesc>),
    Structure(Vec<TypeDesc>),
}

impl TypeDesc {
    fn read(r: &mut Reader<'_>, depth: usize) -> Result<TypeDesc, AxdrError> {
        if depth >= MAX_DEPTH {
            return Err(AxdrError::Depth);
        }
        let code = r.u8()?;
        Ok(match Tag::try_from(code).map_err(AxdrError::Tag)? {
            Tag::Array => {
                let n = r.u16()?;
                TypeDesc::Array(n, Box::new(TypeDesc::read(r, depth + 1)?))
            }
            Tag::Structure => {
                let n = r.length()?;
                let mut v = Vec::with_capacity(n.min(64));
                for _ in 0..n {
                    v.push(TypeDesc::read(r, depth + 1)?);
                }
                TypeDesc::Structure(v)
            }
            Tag::CompactArray => return Err(AxdrError::Compact("nested compact array")),
            t => TypeDesc::Simple(t),
        })
    }

    fn read_body(&self, r: &mut Reader<'_>, depth: usize) -> Result<Data, AxdrError> {
        if depth >= MAX_DEPTH {
            return Err(AxdrError::Depth);
        }
        Ok(match self {
            TypeDesc::Simple(t) => r.body(*t, depth)?,
            TypeDesc::Array(n, t) => {
                let mut v = Vec::with_capacity(usize::from(*n).min(1024));
                for _ in 0..*n {
                    v.push(t.read_body(r, depth + 1)?);
                }
                Data::Array(v)
            }
            TypeDesc::Structure(ts) => {
                let mut v = Vec::with_capacity(ts.len());
                for t in ts {
                    v.push(t.read_body(r, depth + 1)?);
                }
                Data::Structure(v)
            }
        })
    }
}

/// A COSEM date-time (12 octets): year (2), month, day of month, day of
/// week, hour, minute, second, hundredths, deviation (2, minutes, signed;
/// `0x8000` = not specified), clock status. DLMS counts the deviation from
/// local time to UTC: UTC = local + deviation (CET is -60).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub hundredths: u8,
    /// `None`: not specified.
    pub deviation: Option<i16>,
    pub status: u8,
}

/// "Not specified" of a deviation.
pub const NO_DEVIATION: i16 = i16::MIN;

impl DateTime {
    /// A fully specified date-time from its 12 octets (the day of week is
    /// not checked); `None` when a field is not specified or out of range.
    pub fn parse(b: &[u8; 12]) -> Option<DateTime> {
        let [y0, y1, month, day, _dow, hour, minute, second, hs, d0, d1, status] = *b;
        let year = u16::from_be_bytes([y0, y1]);
        let deviation = i16::from_be_bytes([d0, d1]);
        let ok = year != 0xFFFF
            && (1..=12).contains(&month)
            && (1..=31).contains(&day)
            && hour <= 23
            && minute <= 59
            && second <= 59
            && (hs <= 99 || hs == 0xFF)
            && (deviation == NO_DEVIATION || (-840..=840).contains(&deviation));
        ok.then_some(DateTime {
            year,
            month,
            day,
            hour,
            minute,
            second,
            hundredths: if hs == 0xFF { 0 } else { hs },
            deviation: (deviation != NO_DEVIATION).then_some(deviation),
            status,
        })
    }

    /// Seconds since 1970 of the wall time as written (deviation not
    /// applied).
    pub fn wall_seconds(&self) -> i64 {
        let days = days_from_civil(
            i64::from(self.year),
            i64::from(self.month),
            i64::from(self.day),
        );
        days * 86_400
            + i64::from(self.hour) * 3600
            + i64::from(self.minute) * 60
            + i64::from(self.second)
    }

    /// Seconds since 1970 UTC, when the deviation is given.
    pub fn unix_utc(&self) -> Option<i64> {
        Some(self.wall_seconds() + i64::from(self.deviation?) * 60)
    }

    /// ISO 8601: UTC (`Z`) when the deviation is given, else the meter's
    /// wall time without a zone.
    pub fn iso(&self) -> String {
        let (secs, zone) = match self.unix_utc() {
            Some(s) => (s, "Z"),
            None => (self.wall_seconds(), ""),
        };
        let (y, mo, d, h, mi, s) = civil(secs);
        let frac = if self.hundredths > 0 {
            format!(".{:02}", self.hundredths)
        } else {
            String::new()
        };
        format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}{frac}{zone}")
    }

    /// The 12 octets of the wall time `utc - deviation` (UTC seconds), with
    /// that deviation and status.
    pub fn from_utc(utc: i64, deviation: Option<i16>, status: u8) -> [u8; 12] {
        let local = utc - i64::from(deviation.unwrap_or(0)) * 60;
        let (y, mo, d, h, mi, s) = civil(local);
        let days = local.div_euclid(86_400);
        // 1970-01-01 was a Thursday; COSEM: Monday = 1 … Sunday = 7
        let dow = u8::try_from((days + 3).rem_euclid(7) + 1).unwrap_or(0xFF);
        let year = u16::try_from(y).unwrap_or(0xFFFF).to_be_bytes();
        let dev = deviation.unwrap_or(NO_DEVIATION).to_be_bytes();
        let byte = |v: i64| u8::try_from(v).unwrap_or(0xFF);
        [
            year[0],
            year[1],
            byte(mo),
            byte(d),
            dow,
            byte(h),
            byte(mi),
            byte(s),
            0,
            dev[0],
            dev[1],
            status,
        ]
    }

    /// Parse `YYYY-MM-DDTHH:MM[:SS][Z]` (a `Z` or none). With `Z` the
    /// time is UTC and is sent with deviation 0; without, it is the
    /// meter's wall time, sent with the deviation not specified.
    pub fn parse_iso(text: &str) -> Option<[u8; 12]> {
        let text = text.trim();
        let (body, utc) = match text.strip_suffix('Z') {
            Some(b) => (b, true),
            None => (text, false),
        };
        let (date, time) = body.split_once('T').unwrap_or((body, "00:00:00"));
        let mut d = date.split('-');
        let y: i64 = d.next()?.parse().ok()?;
        let mo: i64 = d.next()?.parse().ok()?;
        let day: i64 = d.next()?.parse().ok()?;
        let mut t = time.split(':');
        let h: i64 = t.next()?.parse().ok()?;
        let mi: i64 = t.next()?.parse().ok()?;
        let s: i64 = match t.next() {
            Some(s) => s.split('.').next()?.parse().ok()?,
            None => 0,
        };
        if d.next().is_some() || t.next().is_some() {
            return None;
        }
        let ok = (1..=12).contains(&mo)
            && (1..=31).contains(&day)
            && (0..=23).contains(&h)
            && (0..=59).contains(&mi)
            && (0..=59).contains(&s)
            && (1..=9999).contains(&y);
        if !ok {
            return None;
        }
        let secs = days_from_civil(y, mo, day) * 86_400 + h * 3600 + mi * 60 + s;
        // the clock status of a time given by people: 0 with a zone, "not
        // specified" (0xFF) without
        let (deviation, status) = if utc { (Some(0), 0) } else { (None, 0xFF) };
        Some(DateTime::from_utc(secs, deviation, status))
    }
}

/// Days since 1970-01-01 of a proleptic Gregorian date (H. Hinnant's
/// `days_from_civil`).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `(year, month, day, hour, minute, second)` of seconds since 1970.
pub fn civil(secs: i64) -> (i64, i64, i64, i64, i64, i64) {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d, rem / 3600, rem % 3600 / 60, rem % 60)
}

/// A COSEM date (5 octets) as `YYYY-MM-DD`, when specified.
pub fn date_text(b: &[u8; 5]) -> Option<String> {
    let [y0, y1, m, d, _dow] = *b;
    let y = u16::from_be_bytes([y0, y1]);
    (y != 0xFFFF && (1..=12).contains(&m) && (1..=31).contains(&d))
        .then(|| format!("{y:04}-{m:02}-{d:02}"))
}

/// A COSEM time (4 octets) as `HH:MM:SS`, when specified.
pub fn time_text(b: &[u8; 4]) -> Option<String> {
    let [h, m, s, _hs] = *b;
    (h <= 23 && m <= 59 && s <= 59).then(|| format!("{h:02}:{m:02}:{s:02}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The clock value of the Blue Book's example (DLMS UA 1000-1,
    /// "date_time" encoding; also in Gurux traces of the clock object):
    /// 2011-11-09 (Wednesday) 10:55:30, deviation -60 (CET), status 0.
    #[test]
    fn date_time_vector() {
        let bytes = [
            0x09, 0x0C, 0x07, 0xDB, 0x0B, 0x09, 0x03, 0x0A, 0x37, 0x1E, 0x00, 0xFF, 0xC4, 0x00,
        ];
        let d = Data::from_bytes(&bytes).unwrap();
        let Data::OctetString(b) = &d else {
            panic!("{d:?}")
        };
        let dt = DateTime::parse(&b.as_slice().try_into().unwrap()).unwrap();
        assert_eq!(dt.deviation, Some(-60));
        // local 10:55:30 with deviation -60 is 09:55:30 UTC
        assert_eq!(dt.iso(), "2011-11-09T09:55:30Z");
        let back = DateTime::from_utc(dt.unix_utc().unwrap(), Some(-60), 0);
        assert_eq!(&back[..], &b[..]);
        assert_eq!(d.to_bytes(), bytes);
    }

    /// Encodings as in the Blue Book (IEC 62056-6-2 annex, A-XDR examples)
    /// and Gurux traces: structure of {long-unsigned 3, octet-string
    /// 1.0.1.8.0.255, integer 2}.
    #[test]
    fn data_vectors() {
        let d = Data::Structure(vec![
            Data::LongUnsigned(3),
            Data::OctetString(vec![1, 0, 1, 8, 0, 255]),
            Data::Integer(2),
        ]);
        let want = [
            0x02, 0x03, 0x12, 0x00, 0x03, 0x09, 0x06, 0x01, 0x00, 0x01, 0x08, 0x00, 0xFF, 0x0F,
            0x02,
        ];
        assert_eq!(d.to_bytes(), want);
        assert_eq!(Data::from_bytes(&want).unwrap(), d);
        // scaler_unit {integer -1, enum 30 (Wh)}: 02 02 0F FF 16 1E
        let su = Data::from_bytes(&[0x02, 0x02, 0x0F, 0xFF, 0x16, 0x1E]).unwrap();
        assert_eq!(su, Data::Structure(vec![Data::Integer(-1), Data::Enum(30)]));
        // double-long-unsigned 0x00012345
        assert_eq!(
            Data::from_bytes(&[0x06, 0x00, 0x01, 0x23, 0x45]).unwrap(),
            Data::DoubleLongUnsigned(0x12345)
        );
        for d in [
            Data::Null,
            Data::Bool(true),
            Data::BitString {
                bits: 12,
                bytes: vec![0xAB, 0xC0],
            },
            Data::DoubleLong(-5),
            Data::VisibleString(b"LGZ".to_vec()),
            Data::Utf8String("Ж".as_bytes().to_vec()),
            Data::Bcd(12),
            Data::Long(-300),
            Data::Unsigned(200),
            Data::Long64(-1 << 40),
            Data::Long64Unsigned(1 << 60),
            Data::Enum(7),
            Data::Float32(1.5),
            Data::Float64(-2.25),
            Data::Date([0x07, 0xEA, 12, 5, 6]),
            Data::Time([10, 0, 0, 0xFF]),
            Data::Array(vec![Data::OctetString(vec![0; 200])]),
        ] {
            assert_eq!(Data::from_bytes(&d.to_bytes()).unwrap(), d, "{d:?}");
        }
    }

    #[test]
    fn long_lengths() {
        let d = Data::OctetString(vec![7; 300]);
        let b = d.to_bytes();
        assert_eq!(&b[..4], &[0x09, 0x82, 0x01, 0x2C]);
        assert_eq!(Data::from_bytes(&b).unwrap(), d);
        // a length past the data is refused, not allocated
        assert!(Data::from_bytes(&[0x01, 0x84, 0xFF, 0xFF, 0xFF, 0xFF]).is_err());
        assert!(Data::from_bytes(&[0x63]).is_err());
    }

    /// Compact array (Blue Book 4.1.6.1 example form): description
    /// `array` of `long-unsigned`, contents two elements.
    #[test]
    fn compact_array() {
        // 13 = compact-array; desc: 12 (long-unsigned); contents 04 00 01 00 02
        let b = [0x13, 0x12, 0x04, 0x00, 0x01, 0x00, 0x02];
        assert_eq!(
            Data::from_bytes(&b).unwrap(),
            Data::Array(vec![Data::LongUnsigned(1), Data::LongUnsigned(2)])
        );
        // a structure description: {unsigned, long}
        let b = [0x13, 0x02, 0x02, 0x11, 0x10, 0x03, 0x05, 0xFF, 0xFE];
        assert_eq!(
            Data::from_bytes(&b).unwrap(),
            Data::Array(vec![Data::Structure(vec![
                Data::Unsigned(5),
                Data::Long(-2)
            ])])
        );
        // null elements would never end
        assert!(Data::from_bytes(&[0x13, 0x00, 0x00]).is_ok());
        assert!(Data::from_bytes(&[0x13, 0x00, 0x01, 0x00]).is_err());
    }

    #[test]
    fn iso_round_trip() {
        let b = DateTime::parse_iso("2026-12-05T10:15:00Z").unwrap();
        let dt = DateTime::parse(&b).unwrap();
        assert_eq!(dt.iso(), "2026-12-05T10:15:00Z");
        // 2026-12-05 is a Saturday
        assert_eq!(b[4], 6);
        let local = DateTime::parse_iso("2026-01-01T00:00").unwrap();
        assert_eq!(
            DateTime::parse(&local).unwrap().iso(),
            "2026-01-01T00:00:00"
        );
        assert!(DateTime::parse_iso("2026-13-01").is_none());
        assert_eq!(date_text(&[0x07, 0xEA, 12, 5, 6]).unwrap(), "2026-12-05");
        assert_eq!(time_text(&[1, 2, 3, 0xFF]).unwrap(), "01:02:03");
    }
}
