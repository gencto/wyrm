//! The application layer of a RSP_UD (EN 13757-3): the fixed data header
//! and the variable data records.
//!
//! ```text
//! CI 72/76: id (4, BCD) manufacturer (2) version medium access status signature (2)
//! CI 7A:    access status signature (2)
//! record:   DIF [DIFE…] VIF [VIFE…] data
//! ```
//!
//! A record's DIB (DIF and DIFEs) says the data's coding, its function
//! (instantaneous, maximum, minimum, value during error), storage number,
//! tariff and subunit; its VIB (VIF and VIFEs) what it measures, in which
//! unit, scaled by which power of ten ([`crate::units`]). The bytes of the
//! DIB and VIB together are the record's *address* ([`Address`]): a point
//! names its record by them (`0C13`), as no other field tells records
//! apart. `DIF 0F`/`1F` start manufacturer data (to the end of the
//! telegram); `1F` also says that more records follow in the next
//! telegram. `DIF 2F` is a filler byte.

use crate::frame::Ci;
use crate::units::{self, Kind, Manufacturer, Medium, Vif};
use std::borrow::Cow;
use wyrm_core::Value;

/// At most this many DIFEs or VIFEs (EN 13757-3: 10).
const MAX_EXT: usize = 10;

wyrm_core::name_enum! {
    /// The function field of a DIF.
    pub enum Function as "record function" without codec {
        Instant => "instant",
        Max => "max",
        Min => "min",
        Error => "error",
    }
}

/// Why user data does not parse.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RecordError {
    #[error("the telegram ends inside a record")]
    Truncated,
    #[error("more than {MAX_EXT} DIFE or VIFE bytes")]
    TooManyExtensions,
    #[error("reserved DIF {0:#04x}")]
    ReservedDif(u8),
    #[error("reserved variable length {0:#04x}")]
    ReservedLength(u8),
    #[error("VIF {0:#04x} needs a VIFE")]
    MissingVife(u8),
    #[error("CI {0:#04x} is no variable data answer")]
    Ci(u8),
    #[error("{0} bytes after the record address")]
    Trailing(usize),
    #[error("not hex: {0:?}")]
    Hex(String),
}

/// The data field of a DIF (its low nibble): the data's coding and
/// length (EN 13757-3 table 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataField {
    /// `0`: no data.
    None,
    /// `1`–`4`, `6`, `7`: an integer (type B) of this many bytes.
    Int(usize),
    /// `5`: a 32-bit real (type H).
    Real32,
    /// `8`: selection for readout (no data).
    Selection,
    /// `9`–`C`, `E`: a BCD number (type A) of this many bytes.
    Bcd(usize),
    /// `D`: variable length (an LVAR byte first).
    Variable,
    /// `DIF 0F`/`1F`: manufacturer data to the end of the telegram;
    /// `more`: `1F`, more records follow in the next telegram.
    Manufacturer { more: bool },
}

impl DataField {
    const MANUFACTURER: u8 = 0x0F;
    const MORE: u8 = 0x1F;

    /// The data field of `dif` (not the filler `2F`).
    fn of(dif: u8) -> Result<DataField, RecordError> {
        Ok(match dif & 0x0F {
            0x00 => DataField::None,
            0x01 => DataField::Int(1),
            0x02 => DataField::Int(2),
            0x03 => DataField::Int(3),
            0x04 => DataField::Int(4),
            0x05 => DataField::Real32,
            0x06 => DataField::Int(6),
            0x07 => DataField::Int(8),
            0x08 => DataField::Selection,
            0x09 => DataField::Bcd(1),
            0x0A => DataField::Bcd(2),
            0x0B => DataField::Bcd(3),
            0x0C => DataField::Bcd(4),
            0x0D => DataField::Variable,
            0x0E => DataField::Bcd(6),
            _ => match dif {
                Self::MANUFACTURER => DataField::Manufacturer { more: false },
                Self::MORE => DataField::Manufacturer { more: true },
                d => return Err(RecordError::ReservedDif(d)),
            },
        })
    }
}

/// Bytes of a record address kept inline (a DIB and VIB of every
/// extension byte EN 13757-3 allows: 1 + 10 + 2 + 10).
const INLINE: usize = 23;

/// The bytes of a record address: inline, on the heap only for a plain
/// text VIB longer than [`INLINE`].
#[derive(Clone)]
pub enum AddrBytes {
    Inline { len: u8, b: [u8; INLINE] },
    Heap(Box<[u8]>),
}

impl AddrBytes {
    pub fn new(bytes: &[u8]) -> AddrBytes {
        match u8::try_from(bytes.len()) {
            Ok(len) if bytes.len() <= INLINE => {
                let mut b = [0u8; INLINE];
                for (o, i) in b.iter_mut().zip(bytes) {
                    *o = *i;
                }
                AddrBytes::Inline { len, b }
            }
            _ => AddrBytes::Heap(bytes.into()),
        }
    }
}

impl std::ops::Deref for AddrBytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            AddrBytes::Inline { len, b } => b.get(..usize::from(*len)).unwrap_or_default(),
            AddrBytes::Heap(b) => b,
        }
    }
}

impl PartialEq for AddrBytes {
    fn eq(&self, other: &AddrBytes) -> bool {
        **self == **other
    }
}

impl Eq for AddrBytes {}

impl std::hash::Hash for AddrBytes {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (**self).hash(state);
    }
}

impl std::borrow::Borrow<[u8]> for AddrBytes {
    fn borrow(&self) -> &[u8] {
        self
    }
}

impl std::fmt::Debug for AddrBytes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// The DIB and VIB of a record: what the record is.
#[derive(Debug, Clone, PartialEq)]
pub struct Address {
    /// The DIF, DIFEs, VIF, plain text and VIFEs as on the wire.
    pub bytes: AddrBytes,
    /// The low nibble of the DIF: the data's coding and length.
    pub data_field: DataField,
    pub function: Function,
    pub storage: u64,
    pub tariff: u32,
    pub subunit: u32,
    /// What is measured (`Energy`).
    pub desc: Cow<'static, str>,
    /// The unit after scaling (`Wh`); a plain text VIF gives its own.
    pub unit: Cow<'static, str>,
    /// The raw value times 10^exp is the value in `unit`.
    pub exp: i32,
    pub kind: Kind,
}

impl Address {
    /// The address as a point names it: hex, upper case (`0C13`).
    pub fn hex(&self) -> String {
        wyrm_core::hex::encode_upper(&*self.bytes)
    }

    /// Parse a whole address (a point's `record`) from hex.
    pub fn parse(text: &str) -> Result<Address, RecordError> {
        let bytes = wyrm_core::hex::decode(text.trim())
            .filter(|b| !b.is_empty())
            .ok_or_else(|| RecordError::Hex(text.to_owned()))?;
        let mut r = Reader::new(&bytes, false);
        let a = match address(&mut r)? {
            Some(a) => a,
            None => return Err(RecordError::ReservedDif(FILLER)),
        };
        match r.left() {
            0 => Ok(a),
            n => Err(RecordError::Trailing(n)),
        }
    }

    /// Manufacturer data (`DIF 0F`/`1F`): the rest of the telegram.
    pub fn is_manufacturer(&self) -> bool {
        matches!(self.data_field, DataField::Manufacturer { .. })
    }

    /// The values of this address are text (dates, variable length data,
    /// manufacturer data), not numbers.
    pub fn is_text(&self) -> bool {
        matches!(
            self.data_field,
            DataField::Manufacturer { .. } | DataField::Variable
        ) || matches!(self.kind, Kind::Date | Kind::DateTime)
    }
}

/// The data of one record, decoded.
#[derive(Debug, Clone, PartialEq)]
pub enum Data {
    /// No data (data field 0 or 8).
    None,
    /// An integer (type B) or a BCD number (type A).
    Int(i64),
    /// An integer that is an identity (unsigned, not scaled).
    Ident(u64),
    /// A 32-bit real (type H).
    Real(f64),
    /// Text: variable length data, dates (ISO 8601).
    Text(String),
    /// Manufacturer data, or a BCD number with digits other than 0–9.
    Bytes(Vec<u8>),
    /// The value is marked invalid by the meter (a date's IV bit).
    Invalid(&'static str),
}

/// A value the meter marked invalid, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct Invalid(pub &'static str);

/// One data record.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub address: Address,
    pub data: Data,
}

fn pow10(exp: i32) -> f64 {
    10f64.powi(exp)
}

impl Record {
    /// The value in the address's unit (10^exp applied), or why there is
    /// none.
    pub fn value(&self) -> Result<Value, Invalid> {
        let exp = self.address.exp;
        Ok(match &self.data {
            Data::None => Value::Null,
            Data::Int(i) if exp >= 0 => {
                let factor = 10i64.checked_pow(exp.unsigned_abs());
                match factor.and_then(|f| i.checked_mul(f)) {
                    Some(v) => Value::Int(v),
                    None => Value::Float(*i as f64 * pow10(exp)),
                }
            }
            Data::Int(i) => Value::Float(*i as f64 / pow10(-exp)),
            Data::Ident(u) => Value::UInt(*u),
            Data::Real(f) if exp >= 0 => Value::Float(f * pow10(exp)),
            Data::Real(f) => Value::Float(f / pow10(-exp)),
            Data::Text(t) => Value::Str(t.clone()),
            Data::Bytes(b) => Value::Str(wyrm_core::hex::encode_upper(b)),
            Data::Invalid(why) => return Err(Invalid(why)),
        })
    }
}

/// The identification number of a meter: eight BCD digits, the first two
/// in the first byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Id(pub [u8; 4]);

impl Id {
    /// Eight hex digits (`12345678`).
    pub fn parse(text: &str) -> Option<Id> {
        wyrm_core::hex::decode_array::<4>(text).map(Id)
    }
}

impl std::fmt::Display for Id {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&wyrm_core::hex::encode_upper(self.0))
    }
}

/// The identification of a long header (the secondary address).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ident {
    pub id: Id,
    pub manufacturer: Manufacturer,
    pub version: u8,
    pub medium: Medium,
}

impl Ident {
    /// The secondary address as a device names it: `id.mmmm.vv.mm`.
    pub fn secondary(&self) -> String {
        format!(
            "{}.{}.{}.{}",
            self.id,
            wyrm_core::hex::encode_upper(self.manufacturer.0.to_be_bytes()),
            wyrm_core::hex::encode_upper([self.version]),
            wyrm_core::hex::encode_upper([self.medium.0])
        )
    }
}

/// The fixed data header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// Only a long header (CI 72, 76) has one.
    pub ident: Option<Ident>,
    pub access: u8,
    pub status: u8,
    pub signature: u16,
}

/// One RSP_UD, parsed.
#[derive(Debug, Clone, PartialEq)]
pub struct Telegram {
    /// The A field of the frame (the meter's primary address).
    pub address: u8,
    pub header: Header,
    pub records: Vec<Record>,
    /// `DIF 1F`: more records follow in the next telegram.
    pub more: bool,
}

/// The bytes of a number of at most 8 bytes, least significant first.
struct Num {
    b: [u8; 8],
    len: usize,
}

impl Num {
    fn bytes(&self) -> &[u8] {
        self.b.get(..self.len).unwrap_or_default()
    }
}

/// A cursor over user data.
struct Reader<'a> {
    b: &'a [u8],
    at: usize,
    /// Numbers most significant byte first (CI 76).
    msb: bool,
}

impl<'a> Reader<'a> {
    fn new(b: &'a [u8], msb: bool) -> Self {
        Reader { b, at: 0, msb }
    }

    fn left(&self) -> usize {
        self.b.len().saturating_sub(self.at)
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.at).copied()
    }

    fn byte(&mut self) -> Result<u8, RecordError> {
        let v = self.peek().ok_or(RecordError::Truncated)?;
        self.at += 1;
        Ok(v)
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], RecordError> {
        let end = self.at.checked_add(n).ok_or(RecordError::Truncated)?;
        let s = self.b.get(self.at..end).ok_or(RecordError::Truncated)?;
        self.at = end;
        Ok(s)
    }

    /// `n` (at most 8) bytes of a number, least significant first, without
    /// an allocation.
    fn number(&mut self, n: usize) -> Result<Num, RecordError> {
        if n > 8 {
            return Err(RecordError::Truncated);
        }
        let s = self.take(n)?;
        let mut b = [0u8; 8];
        if self.msb {
            for (o, i) in b.iter_mut().zip(s.iter().rev()) {
                *o = *i;
            }
        } else {
            for (o, i) in b.iter_mut().zip(s) {
                *o = *i;
            }
        }
        Ok(Num { b, len: n })
    }

    /// `n` bytes of a number of variable length (LVAR), least significant
    /// first.
    fn long_number(&mut self, n: usize) -> Result<Vec<u8>, RecordError> {
        let mut v = self.take(n)?.to_vec();
        if self.msb {
            v.reverse();
        }
        Ok(v)
    }

    /// From `from` to here.
    fn since(&self, from: usize) -> &'a [u8] {
        self.b.get(from..self.at).unwrap_or_default()
    }
}

/// `DIF 2F`: a filler byte.
const FILLER: u8 = 0x2F;

/// Parse the user data of a RSP_UD with `ci`, from a frame of address `a`.
/// The data are taken over: manufacturer data stay in them, not copied.
pub fn parse_telegram(a: u8, ci: Ci, mut data: Vec<u8>) -> Result<Telegram, RecordError> {
    let msb = match ci {
        Ci::Long { msb } => msb,
        Ci::Short => false,
        other => return Err(RecordError::Ci(other.code())),
    };
    let mut r = Reader::new(&data, msb);
    let ident = match ci {
        Ci::Long { .. } => {
            let id = r.number(4)?;
            let man = r.number(2)?;
            let [i0, i1, i2, i3, ..] = id.b;
            let [m0, m1, ..] = man.b;
            Some(Ident {
                id: Id([i3, i2, i1, i0]),
                manufacturer: Manufacturer(u16::from_le_bytes([m0, m1])),
                version: r.byte()?,
                medium: Medium(r.byte()?),
            })
        }
        _ => None,
    };
    let access = r.byte()?;
    let status = r.byte()?;
    let sig = r.number(2)?;
    let [s0, s1, ..] = sig.b;
    let signature = u16::from_le_bytes([s0, s1]);
    let mut records = Vec::new();
    let mut more = false;
    let mut manufacturer_at = None;
    while r.left() > 0 {
        let Some(address) = address(&mut r)? else {
            continue; // a filler byte
        };
        if let DataField::Manufacturer { more: m } = address.data_field {
            more = m;
            manufacturer_at = Some(r.at);
            records.push(Record {
                address,
                data: Data::Bytes(Vec::new()),
            });
            break;
        }
        let data = read_data(&mut r, &address)?;
        records.push(Record { address, data });
    }
    if let (Some(at), Some(last)) = (manufacturer_at, records.last_mut()) {
        // the rest of the telegram, moved to the front of its own buffer
        data.drain(..at.min(data.len()));
        last.data = Data::Bytes(data);
    }
    Ok(Telegram {
        address: a,
        header: Header {
            ident,
            access,
            status,
            signature,
        },
        records,
        more,
    })
}

/// The DIB and VIB at the cursor. `None`: a filler byte (`DIF 2F`).
fn address(r: &mut Reader<'_>) -> Result<Option<Address>, RecordError> {
    let start = r.at;
    let dif = r.byte()?;
    if dif == FILLER {
        return Ok(None);
    }
    let data_field = DataField::of(dif)?;
    if let DataField::Manufacturer { .. } = data_field {
        return Ok(Some(Address {
            bytes: AddrBytes::new(&[dif]),
            data_field,
            function: Function::Instant,
            storage: 0,
            tariff: 0,
            subunit: 0,
            desc: Cow::Borrowed("Manufacturer data"),
            unit: Cow::Borrowed(""),
            exp: 0,
            kind: Kind::Number,
        }));
    }
    let function = match (dif >> 4) & 0x03 {
        0 => Function::Instant,
        1 => Function::Max,
        2 => Function::Min,
        _ => Function::Error,
    };
    let mut storage = u64::from((dif >> 6) & 1);
    let (mut tariff, mut subunit) = (0u32, 0u32);
    let mut ext = dif & 0x80 != 0;
    let mut n = 0u32;
    while ext {
        if n >= 10 {
            return Err(RecordError::TooManyExtensions);
        }
        let dife = r.byte()?;
        storage |= u64::from(dife & 0x0F) << (1 + 4 * n);
        tariff |= u32::from((dife >> 4) & 0x03) << (2 * n);
        subunit |= u32::from((dife >> 6) & 1) << n;
        ext = dife & 0x80 != 0;
        n += 1;
    }
    let ValueInfo { vif, text, ext } = value_info(r)?;
    let mut unit = text.map_or(Cow::Borrowed(vif.unit), Cow::Owned);
    let mut exp = vif.exp;
    let mut desc = Cow::Borrowed(vif.desc);
    let mut ext = ext;
    let mut count = 0;
    while ext {
        count += 1;
        if count > MAX_EXT {
            return Err(RecordError::TooManyExtensions);
        }
        let e = r.byte()?;
        ext = e & 0x80 != 0;
        orthogonal(e & 0x7F, &mut desc, &mut unit, &mut exp);
    }
    Ok(Some(Address {
        bytes: AddrBytes::new(r.since(start)),
        data_field,
        function,
        storage,
        tariff,
        subunit,
        desc,
        unit,
        exp: if vif.kind == Kind::Number { exp } else { 0 },
        kind: vif.kind,
    }))
}

/// What the VIB says before its orthogonal VIFEs.
struct ValueInfo {
    vif: Vif,
    /// The unit of a plain text VIF.
    text: Option<String>,
    /// Orthogonal VIFEs follow.
    ext: bool,
}

/// The VIF (and the VIFE of an extension table, and a plain text unit;
/// the text comes right after the VIF, before its VIFEs, as libmbus reads
/// it).
fn value_info(r: &mut Reader<'_>) -> Result<ValueInfo, RecordError> {
    let v = r.byte()?;
    let base = v & 0x7F;
    match base {
        0x7B | 0x7D => {
            if v & 0x80 == 0 {
                return Err(RecordError::MissingVife(v));
            }
            let e = r.byte()?;
            let vif = if base == 0x7B {
                units::fb(e)
            } else {
                units::fd(e)
            };
            Ok(ValueInfo {
                vif,
                text: None,
                ext: e & 0x80 != 0,
            })
        }
        0x7C => {
            // plain text: length, then the characters, last one first
            let len = usize::from(r.byte()?);
            let text: String = r.take(len)?.iter().rev().map(|b| char::from(*b)).collect();
            Ok(ValueInfo {
                vif: Vif {
                    desc: "Value",
                    ..units::primary(base)
                },
                text: Some(text),
                ext: v & 0x80 != 0,
            })
        }
        _ => Ok(ValueInfo {
            vif: units::primary(base),
            text: None,
            ext: v & 0x80 != 0,
        }),
    }
}

/// Apply an orthogonal VIFE (EN 13757-3 table 14) to a record's meaning.
fn orthogonal(e: u8, desc: &mut Cow<'static, str>, unit: &mut Cow<'static, str>, exp: &mut i32) {
    let per = |unit: &mut Cow<'static, str>, p: &str| {
        if !unit.is_empty() {
            unit.to_mut().push_str(p);
        }
    };
    match e {
        0x00..=0x1F => desc.to_mut().push_str(" (record error)"),
        0x20 => per(unit, "/s"),
        0x21 => per(unit, "/min"),
        0x22 => per(unit, "/h"),
        0x23 => per(unit, "/d"),
        0x24 => per(unit, "/week"),
        0x25 => per(unit, "/month"),
        0x26 => per(unit, "/year"),
        0x3B => desc.to_mut().push_str(", forward flow"),
        0x3C => desc.to_mut().push_str(", backward flow"),
        0x70..=0x77 => *exp += i32::from(e & 0x07) - 6,
        0x7D => *exp += 3,
        _ => {}
    }
}

/// The data of `a` at the cursor.
fn read_data(r: &mut Reader<'_>, a: &Address) -> Result<Data, RecordError> {
    let len = match a.data_field {
        DataField::None | DataField::Selection => return Ok(Data::None),
        DataField::Variable => return variable(r),
        DataField::Manufacturer { .. } => return Ok(Data::Bytes(r.take(r.left())?.to_vec())),
        DataField::Int(n) | DataField::Bcd(n) => n,
        DataField::Real32 => 4,
    };
    let num = r.number(len)?;
    let raw = num.bytes();
    let time = match (a.kind, len) {
        (Kind::Date, 2) | (Kind::DateTime, 2) => Some(date_g(raw)),
        (Kind::DateTime, 4) | (Kind::Date, 4) => Some(date_f(raw)),
        (Kind::DateTime, 6) => Some(date_i(raw)),
        _ => None,
    };
    if let Some(t) = time {
        return Ok(t);
    }
    Ok(match a.data_field {
        DataField::Real32 => Data::Real(f64::from(f32::from_le_bytes(array(raw)))),
        DataField::Bcd(_) => bcd(raw),
        _ if a.kind == Kind::Ident => Data::Ident(unsigned(raw)),
        _ => Data::Int(signed(raw)),
    })
}

/// `raw` (at most 4 bytes) as an array, zeros after it.
fn array<const N: usize>(raw: &[u8]) -> [u8; N] {
    let mut out = [0u8; N];
    for (o, b) in out.iter_mut().zip(raw) {
        *o = *b;
    }
    out
}

/// An unsigned integer, least significant byte first (at most 8 bytes).
fn unsigned(raw: &[u8]) -> u64 {
    u64::from_le_bytes(array(raw))
}

/// A two's complement integer (type B), least significant byte first.
fn signed(raw: &[u8]) -> i64 {
    let negative = raw.last().is_some_and(|b| b & 0x80 != 0);
    let mut out = if negative { [0xFF; 8] } else { [0; 8] };
    for (o, b) in out.iter_mut().zip(raw) {
        *o = *b;
    }
    i64::from_le_bytes(out)
}

/// A BCD number (type A), least significant byte first; `F` as the most
/// significant digit is a minus sign. Other digits above 9 leave the
/// bytes as they are.
fn bcd(raw: &[u8]) -> Data {
    let mut v: i64 = 0;
    let mut negative = false;
    for (i, b) in raw.iter().enumerate().rev() {
        let (hi, lo) = (b >> 4, b & 0x0F);
        let hi = if i + 1 == raw.len() && hi == 0x0F {
            negative = true;
            0
        } else {
            hi
        };
        if hi > 9 || lo > 9 {
            return Data::Bytes(raw.to_vec());
        }
        v = v * 100 + i64::from(hi) * 10 + i64::from(lo);
    }
    Data::Int(if negative { -v } else { v })
}

/// Variable length data: an LVAR byte, then text, BCD or a binary number.
fn variable(r: &mut Reader<'_>) -> Result<Data, RecordError> {
    let lvar = r.byte()?;
    Ok(match lvar {
        0x00..=0xBF => {
            let raw = r.take(usize::from(lvar))?;
            // the characters come last one first
            Data::Text(raw.iter().rev().map(|b| char::from(*b)).collect())
        }
        0xC0..=0xC9 | 0xD0..=0xD9 => {
            let raw = r.long_number(usize::from(lvar & 0x0F))?;
            match bcd(&raw) {
                Data::Int(v) if lvar >= 0xD0 => Data::Text((-v).to_string()),
                Data::Int(v) => Data::Text(v.to_string()),
                other => other,
            }
        }
        0xE0..=0xEF => {
            let raw = r.long_number(usize::from(lvar - 0xE0))?;
            if raw.len() <= 8 {
                Data::Text(signed(&raw).to_string())
            } else {
                Data::Bytes(raw)
            }
        }
        0xF0..=0xF4 => Data::Bytes(r.long_number(4 * usize::from(lvar - 0xEC))?),
        0xF5 => Data::Bytes(r.long_number(48)?),
        0xF6 => Data::Bytes(r.long_number(64)?),
        _ => return Err(RecordError::ReservedLength(lvar)),
    })
}

/// The year of a date: three bits in one byte, four in another; 0–80 is
/// 2000–2080, 81–99 is 1981–1999 (as libmbus and the meters do).
fn year(low3: u8, high4: u8) -> u16 {
    let y = u16::from((low3 >> 5) & 0x07) | (u16::from(high4 & 0xF0) >> 1);
    if y <= 80 {
        2000 + y
    } else {
        1900 + y
    }
}

/// Type G: a date in two bytes.
fn date_g(raw: &[u8]) -> Data {
    let [b0, b1] = array(raw);
    let (day, month) = (b0 & 0x1F, b1 & 0x0F);
    if day == 0 || month == 0 || month > 12 {
        return Data::Invalid("no valid date");
    }
    Data::Text(format!("{:04}-{month:02}-{day:02}", year(b0, b1)))
}

/// Type F: date and time to the minute in four bytes.
fn date_f(raw: &[u8]) -> Data {
    let [b0, b1, b2, b3] = array(raw);
    if b0 & 0x80 != 0 {
        return Data::Invalid("time marked invalid by the meter");
    }
    let (minute, hour, day, month) = (b0 & 0x3F, b1 & 0x1F, b2 & 0x1F, b3 & 0x0F);
    if day == 0 || month == 0 || month > 12 || hour > 23 || minute > 59 {
        return Data::Invalid("no valid date and time");
    }
    Data::Text(format!(
        "{:04}-{month:02}-{day:02}T{hour:02}:{minute:02}",
        year(b2, b3)
    ))
}

/// Type I: date and time to the second in six bytes.
fn date_i(raw: &[u8]) -> Data {
    let [b0, b1, b2, b3, b4, _] = array(raw);
    if b1 & 0x80 != 0 {
        return Data::Invalid("time marked invalid by the meter");
    }
    let (second, minute, hour) = (b0 & 0x3F, b1 & 0x3F, b2 & 0x1F);
    let (day, month) = (b3 & 0x1F, b4 & 0x0F);
    if day == 0 || month == 0 || month > 12 || hour > 23 || minute > 59 || second > 59 {
        return Data::Invalid("no valid date and time");
    }
    Data::Text(format!(
        "{:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}",
        year(b3, b4)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        wyrm_core::hex::decode(&s.replace(' ', "")).unwrap()
    }

    /// The user data of the RSP_UD example of the M-Bus documentation
    /// (m-bus.com, "Variable Data Structure"; the example telegram of
    /// EN 1434-3 that EN 13757-3 took over): water meter 12345678 of
    /// manufacturer PAD, a volume, a maximum volume flow of storage 5 and an
    /// energy of tariff 2, subunit 1.
    #[test]
    fn the_documentation_example() {
        let data = hex("78 56 34 12 24 40 01 07 55 00 00 00 \
             03 13 15 31 00 DA 02 3B 13 01 8B 60 04 37 18 02");
        let t = parse_telegram(2, Ci::Long { msb: false }, data).unwrap();
        let id = t.header.ident.clone().unwrap();
        assert_eq!(id.id.to_string(), "12345678");
        assert_eq!(id.manufacturer.to_string(), "PAD");
        assert_eq!((id.version, id.medium), (1, Medium(7)));
        assert_eq!(id.secondary(), "12345678.4024.01.07");
        assert_eq!((t.header.access, t.header.status), (0x55, 0));
        assert!(!t.more);
        let [vol, flow, energy] = &t.records[..] else {
            panic!("{:?}", t.records)
        };
        assert_eq!(vol.address.hex(), "0313");
        assert_eq!((&*vol.address.desc, &*vol.address.unit), ("Volume", "m³"));
        assert_eq!(vol.value(), Ok(Value::Float(12.565)));
        assert_eq!(flow.address.hex(), "DA023B");
        assert_eq!(flow.address.function, Function::Max);
        assert_eq!(flow.address.storage, 5);
        assert_eq!(flow.address.unit, "m³/h");
        assert_eq!(flow.value(), Ok(Value::Float(0.113)));
        assert_eq!(energy.address.hex(), "8B6004");
        assert_eq!((energy.address.tariff, energy.address.subunit), (2, 1));
        assert_eq!(energy.address.unit, "Wh");
        assert_eq!(energy.value(), Ok(Value::Int(218_370)));
    }

    /// A telegram built from the coding tables of EN 13757-3 (not a
    /// capture): short header, date and time type F, date type G, a plain
    /// text unit, variable length text, a real, a negative BCD number, a
    /// voltage of table FD, a per-hour VIFE, a filler byte and manufacturer
    /// data that says more records follow.
    #[test]
    fn every_coding() {
        let data = hex("2A 00 00 00 \
             04 6D 2D 0D 45 3C \
             42 6C 5E 3B \
             02 7C 03 48 52 25 2C 01 \
             0D FD 0C 03 33 2E 31 \
             05 2B 00 00 C0 3F \
             0A 5A 34 F1 \
             2F \
             02 FD 48 FD 08 \
             84 10 06 0A 00 00 00 \
             02 A2 22 05 00 \
             1F 01 02 03");
        let t = parse_telegram(1, Ci::Short, data).unwrap();
        assert_eq!(t.header.ident, None);
        assert_eq!(t.header.access, 0x2A);
        assert!(t.more);
        let v: Vec<_> = t.records.iter().map(|r| r.value()).collect();
        assert_eq!(v[0], Ok(Value::Str("2026-12-05T13:45".into())));
        assert_eq!(v[1], Ok(Value::Str("2026-11-30".into())));
        assert_eq!(t.records[1].address.storage, 1);
        assert_eq!(t.records[2].address.unit, "%RH");
        assert_eq!(v[2], Ok(Value::Int(300)));
        assert_eq!(t.records[3].address.desc, "Model version");
        assert_eq!(v[3], Ok(Value::Str("1.3".into())));
        assert_eq!(v[4], Ok(Value::Float(1.5)));
        assert_eq!(t.records[5].address.unit, "°C");
        assert_eq!(v[5], Ok(Value::Float(-13.4)));
        assert_eq!(t.records[6].address.unit, "V");
        assert_eq!(v[6], Ok(Value::Float(230.1)));
        assert_eq!(t.records[7].address.tariff, 1);
        assert_eq!(v[7], Ok(Value::Int(10_000)));
        assert_eq!(t.records[8].address.unit, "h/h");
        assert!(t.records[9].address.is_manufacturer());
        assert_eq!(t.records[9].address.hex(), "1F");
        assert_eq!(v[9], Ok(Value::Str("010203".into())));
        assert_eq!(t.records.len(), 10);
    }

    #[test]
    fn invalid_and_broken_data() {
        // type F with the IV bit
        let t = parse_telegram(1, Ci::Short, hex("00 00 00 00 04 6D AD 0D 45 3C")).unwrap();
        assert!(t.records[0].value().is_err());
        assert_eq!(
            parse_telegram(1, Ci::Short, hex("00 00 00 00 04 13 01 02")),
            Err(RecordError::Truncated)
        );
        assert_eq!(
            parse_telegram(1, Ci::Data, hex("00 00 00 00")),
            Err(RecordError::Ci(0x51))
        );
        assert_eq!(
            parse_telegram(1, Ci::Short, hex("00 00 00 00 3F 13")),
            Err(RecordError::ReservedDif(0x3F))
        );
        // MSB first (CI 76): the same volume as the documentation's record
        let t = parse_telegram(
            2,
            Ci::Long { msb: true },
            hex("12 34 56 78 40 24 01 07 55 00 00 00 03 13 00 31 15"),
        )
        .unwrap();
        assert_eq!(t.header.ident.unwrap().id, Id([0x12, 0x34, 0x56, 0x78]));
        assert_eq!(t.records[0].value(), Ok(Value::Float(12.565)));
    }

    #[test]
    fn addresses_of_points() {
        let a = Address::parse("0c13").unwrap();
        assert_eq!((a.hex(), &*a.desc, a.exp), ("0C13".into(), "Volume", -3));
        assert!(!a.is_text());
        assert!(Address::parse("046D").unwrap().is_text());
        assert!(Address::parse("0F").unwrap().is_manufacturer());
        assert_eq!(
            Address::parse("1F").unwrap().data_field,
            DataField::Manufacturer { more: true }
        );
        assert_eq!(
            Address::parse("0C13").unwrap().data_field,
            DataField::Bcd(4)
        );
        // inline and on the heap compare by their bytes
        let long = [0x0Cu8; 40];
        assert_eq!(&*AddrBytes::new(&long), &long[..]);
        assert_eq!(&*AddrBytes::new(&[1, 2]), &[1u8, 2][..]);
        assert!(matches!(AddrBytes::new(&long), AddrBytes::Heap(_)));
        assert_eq!(Address::parse("0C1300"), Err(RecordError::Trailing(1)));
        assert!(Address::parse("0C").is_err());
        assert!(Address::parse("xyz").is_err());
        assert!(Address::parse("").is_err());
    }
}
