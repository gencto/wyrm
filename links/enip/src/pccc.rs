//! PCCC over CIP (ADR 0067, amendment 2026-12-17): the data table
//! addresses of SLC 500, MicroLogix and PLC-5 controllers (`N7:0`,
//! `F8:1`, `B3:0/5`, `B3/37`, `T4:0.ACC`, `C5:0/DN`, `ST9:0`, `L10:2`) and
//! the PCCC commands that read and write them, carried by Execute PCCC
//! (service 0x4B) to the PCCC object (class 0x67, instance 1). Pure: no
//! I/O.
//!
//! Commands (CMD 0x0F, typed): SLC 500 and MicroLogix "protected typed
//! logical read/write with three address fields" (FNC 0xA2 / 0xAA) and the
//! masked write (0xAB) for a bit; PLC-5 word range read/write (FNC 0x01 /
//! 0x00) and read-modify-write (0x26) with its level-encoded address.
//! References: Rockwell 1770-6.5.16 (DF1 protocol and command set);
//! libplctag's `pccc.c` was read for the field order.

use crate::cip::{self, CipError, CipType, Reader};
use crate::path;
use crate::value::{self, Conv, ConvError, DType};
use std::fmt;
use wyrm_core::Value;

/// Execute PCCC, on the PCCC object.
pub const EXECUTE_PCCC: u8 = 0x4B;
pub const PCCC_OBJECT: u16 = 0x67;
/// A typed command, and its reply.
pub const CMD: u8 = 0x0F;
pub const REPLY_CMD: u8 = 0x4F;
pub const SLC_READ: u8 = 0xA2;
pub const SLC_WRITE: u8 = 0xAA;
pub const SLC_MASKED_WRITE: u8 = 0xAB;
pub const PLC5_READ: u8 = 0x01;
pub const PLC5_WRITE: u8 = 0x00;
pub const PLC5_RMW: u8 = 0x26;
/// The status that has an extended status byte after the TNS.
pub const EXTENDED: u8 = 0xF0;
/// The most data bytes one command moves (SLC 500 and PLC-5 alike).
pub const MAX_DATA: usize = 236;
/// The requester id's serial number (vendor: `cip::VENDOR`).
pub const SERIAL: u32 = 0x5759_524D;
/// The characters of an ST element.
pub const TEXT_CHARS: usize = 82;

/// A PCCC address or a reply that is no good.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PcccError {
    #[error("{0}")]
    Address(String),
    #[error("garbled PCCC reply: {0}")]
    Garbled(String),
    /// The controller's status: STS (and EXT STS).
    #[error("{0}")]
    Status(String),
}

impl From<CipError> for PcccError {
    fn from(e: CipError) -> PcccError {
        PcccError::Garbled(e.to_string())
    }
}

wyrm_core::wire_enum! {
    /// A data file's type: its code in an SLC address, its letters in the
    /// text.
    pub enum FileType {
        Output = 0x82 => "O",
        Input = 0x83 => "I",
        Status = 0x84 => "S",
        Bit = 0x85 => "B",
        Timer = 0x86 => "T",
        Counter = 0x87 => "C",
        Control = 0x88 => "R",
        Integer = 0x89 => "N",
        Float = 0x8A => "F",
        String = 0x8D => "ST",
        Long = 0x91 => "L",
    }
}

impl FileType {
    /// The bytes of one element.
    pub fn element_size(self) -> usize {
        match self {
            FileType::Output
            | FileType::Input
            | FileType::Status
            | FileType::Bit
            | FileType::Integer => 2,
            FileType::Float | FileType::Long => 4,
            FileType::Timer | FileType::Counter | FileType::Control => 6,
            FileType::String => 2 + TEXT_CHARS,
        }
    }

    /// The file number of a file that may be named without one (`O:0`,
    /// `I:1/3`, `S:1`).
    fn default_file(self) -> Option<u16> {
        match self {
            FileType::Output => Some(0),
            FileType::Input => Some(1),
            FileType::Status => Some(2),
            _ => None,
        }
    }

    /// An I/O image file: on an SLC its element is a slot, on a PLC-5 a
    /// rack and group in octal.
    pub fn is_io(self) -> bool {
        matches!(self, FileType::Output | FileType::Input)
    }

    /// A structured element: timer, counter, control.
    fn structured(self) -> bool {
        matches!(
            self,
            FileType::Timer | FileType::Counter | FileType::Control
        )
    }
}

/// What an address holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A 16-bit word (INT).
    Word,
    Float,
    /// A 32-bit integer (L files).
    Long,
    /// A bit of the word (or long) at the address.
    Bit(u8),
    /// An ST element: length word and 82 characters.
    Text,
}

/// A data table address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Addr {
    pub file_type: FileType,
    pub file: u16,
    pub element: u16,
    /// The word of a structured element (`.PRE` = 1, `.ACC` = 2), else 0.
    pub sub: u16,
    pub kind: Kind,
}

/// A bit or word of a structured element by its mnemonic: (word, bit).
fn mnemonic(t: FileType, m: &str) -> Option<(u16, Option<u8>)> {
    Some(match (t, m) {
        (FileType::Timer | FileType::Counter, "PRE") => (1, None),
        (FileType::Timer | FileType::Counter, "ACC") => (2, None),
        (FileType::Control, "LEN") => (1, None),
        (FileType::Control, "POS") => (2, None),
        (FileType::Timer | FileType::Control, "EN") => (0, Some(15)),
        (FileType::Timer, "TT") => (0, Some(14)),
        (FileType::Timer | FileType::Counter | FileType::Control, "DN") => (0, Some(13)),
        (FileType::Counter, "CU") => (0, Some(15)),
        (FileType::Counter, "CD") => (0, Some(14)),
        (FileType::Counter, "OV") => (0, Some(12)),
        (FileType::Counter, "UN") => (0, Some(11)),
        (FileType::Counter, "UA") => (0, Some(10)),
        (FileType::Control, "EU") => (0, Some(14)),
        (FileType::Control, "EM") => (0, Some(12)),
        (FileType::Control, "ER") => (0, Some(11)),
        (FileType::Control, "UL") => (0, Some(10)),
        (FileType::Control, "IN") => (0, Some(9)),
        (FileType::Control, "FD") => (0, Some(8)),
        _ => return None,
    })
}

/// The text may be a data table address: file letters, an optional file
/// number, then `:` or `/`. A Logix tag cannot hold `:` but after
/// `Program`, nor `/`.
pub fn looks_like(text: &str) -> bool {
    let t = text.trim();
    let letters = t.chars().take_while(char::is_ascii_alphabetic).count();
    let rest = t.get(letters..).unwrap_or_default();
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    (1..=2).contains(&letters) && (rest.starts_with(':') || rest.starts_with('/'))
}

fn number<T: std::str::FromStr>(s: &str, what: &str) -> Result<T, PcccError> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(PcccError::Address(format!("{what}: {s:?} is no number")));
    }
    s.parse()
        .map_err(|_big| PcccError::Address(format!("{what}: {s} is too large")))
}

impl Addr {
    pub fn parse(text: &str) -> Result<Addr, PcccError> {
        let bad = |m: String| PcccError::Address(m);
        let t = text.trim().to_ascii_uppercase();
        let n = t.chars().take_while(char::is_ascii_alphabetic).count();
        let letters = t.get(..n).unwrap_or_default();
        let file_type = FileType::from_name(letters).ok_or_else(|| {
            bad(format!(
                "{letters:?} is no data file type (O, I, S, B, T, C, R, N, F, ST, L)"
            ))
        })?;
        let rest = t.get(n..).unwrap_or_default();
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        let file = match rest.get(..digits).unwrap_or_default() {
            "" => file_type.default_file().ok_or_else(|| {
                bad(format!(
                    "{letters}: the file number is missing ({letters}7:0)"
                ))
            })?,
            d => number(d, "file")?,
        };
        let rest = rest.get(digits..).unwrap_or_default();
        let word_file = file_type.element_size() == 2 && !file_type.structured();
        // B3/37: a bit of a word file counted from its first word
        if let Some(bit) = rest.strip_prefix('/') {
            if !word_file || file_type.is_io() {
                return Err(bad(format!(
                    "{letters}: only a word file (S, B, N) is addressed by a bit alone"
                )));
            }
            let b: u32 = number(bit, "bit")?;
            let element =
                u16::try_from(b / 16).map_err(|_big| bad(format!("bit {b} is too large")))?;
            let bit = u8::try_from(b % 16).map_err(|_big| bad(format!("bit {b}")))?;
            return Ok(Addr {
                file_type,
                file,
                element,
                sub: 0,
                kind: Kind::Bit(bit),
            });
        }
        let rest = rest
            .strip_prefix(':')
            .ok_or_else(|| bad(format!("{text:?}: expected {letters}{file}:<element>")))?;
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        let element: u16 = number(rest.get(..digits).unwrap_or_default(), "element")?;
        let tail = rest.get(digits..).unwrap_or_default();
        let natural = match file_type {
            FileType::Float => Kind::Float,
            FileType::Long => Kind::Long,
            FileType::String => Kind::Text,
            _ => Kind::Word,
        };
        let mut a = Addr {
            file_type,
            file,
            element,
            sub: 0,
            kind: natural,
        };
        if tail.is_empty() {
            if file_type.structured() {
                return Err(bad(format!(
                    "{letters}{file}:{element}: name a word or a bit of it (.PRE, .ACC, /DN …)"
                )));
            }
            return Ok(a);
        }
        let (sep, field) = tail.split_at(1);
        if file_type.structured() && field.chars().all(|c| c.is_ascii_alphabetic()) {
            let (sub, bit) = mnemonic(file_type, field)
                .ok_or_else(|| bad(format!("{field:?} is no field of a {letters} element")))?;
            a.sub = sub;
            if let Some(b) = bit {
                a.kind = Kind::Bit(b);
            }
            return Ok(a);
        }
        match (sep, natural) {
            ("/", Kind::Word | Kind::Long) if !file_type.structured() => {
                let bit: u8 = number(field, "bit")?;
                let width = if natural == Kind::Long { 32 } else { 16 };
                if bit >= width {
                    return Err(bad(format!(
                        "bit {bit}: a {letters} element has {width} bits"
                    )));
                }
                a.kind = Kind::Bit(bit);
                Ok(a)
            }
            _ => Err(bad(format!("{text:?}: {tail:?} is not understood here"))),
        }
    }

    /// The bytes it holds (one element or word, `count` of them).
    pub fn len(&self, count: u16) -> usize {
        let one = match self.kind {
            Kind::Word => 2,
            Kind::Float | Kind::Long => 4,
            Kind::Bit(_) => self.width(),
            Kind::Text => 2 + TEXT_CHARS,
        };
        one * usize::from(count)
    }

    /// The bytes of the word a bit is in.
    fn width(&self) -> usize {
        if self.file_type == FileType::Long {
            4
        } else {
            2
        }
    }

    /// Its first byte from the start of its file.
    pub fn byte_offset(&self) -> usize {
        usize::from(self.element) * self.file_type.element_size() + usize::from(self.sub) * 2
    }

    /// The data type it reads as.
    pub fn dtype(&self) -> DType {
        match self.kind {
            Kind::Word => DType::Int,
            Kind::Float => DType::Real,
            Kind::Long => DType::Dint,
            Kind::Bit(_) => DType::Bool,
            Kind::Text => DType::String,
        }
    }

    /// Whole elements one after another may be read as an array.
    pub fn arrays(&self) -> bool {
        matches!(self.kind, Kind::Word | Kind::Float | Kind::Long) && !self.file_type.structured()
    }

    /// The file this address is in: its type and number.
    pub fn file_key(&self) -> (FileType, u16) {
        (self.file_type, self.file)
    }
}

impl fmt::Display for Addr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}:{}", self.file_type.name(), self.file, self.element)?;
        if self.sub > 0 {
            write!(f, ".{}", self.sub)?;
        }
        if let Kind::Bit(b) = self.kind {
            write!(f, "/{b}")?;
        }
        Ok(())
    }
}

/// Which command set the controller takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// SLC 500, MicroLogix: typed logical commands with three address
    /// fields.
    Slc,
    /// PLC-5: word range commands with a level-encoded address.
    Plc5,
}

/// One address field: a byte, or 0xFF and a word.
fn field(out: &mut Vec<u8>, n: u16) {
    match u8::try_from(n) {
        Ok(b) if b < 0xFF => out.push(b),
        _ => {
            out.push(0xFF);
            out.extend_from_slice(&n.to_le_bytes());
        }
    }
}

fn read_field(r: &mut Reader<'_>) -> Result<u16, CipError> {
    match r.u8()? {
        0xFF => r.u16(),
        b => Ok(b.into()),
    }
}

/// Where a command starts: file, element and word in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct At {
    pub file_type: FileType,
    pub file: u16,
    pub element: u16,
    pub sub: u16,
}

impl At {
    fn encode(&self, family: Family, out: &mut Vec<u8>) {
        match family {
            Family::Slc => {
                field(out, self.file);
                out.push(self.file_type.code());
                field(out, self.element);
                field(out, self.sub);
            }
            Family::Plc5 => {
                out.push(if self.sub > 0 { 0x0E } else { 0x06 });
                field(out, self.file);
                field(out, self.element);
                if self.sub > 0 {
                    field(out, self.sub);
                }
            }
        }
    }
}

impl From<&Addr> for At {
    fn from(a: &Addr) -> At {
        At {
            file_type: a.file_type,
            file: a.file,
            element: a.element,
            sub: a.sub,
        }
    }
}

fn size_byte(n: usize) -> Result<u8, PcccError> {
    if n > MAX_DATA || n == 0 {
        return Err(PcccError::Address(format!(
            "{n} bytes: one PCCC command moves 1 to {MAX_DATA}"
        )));
    }
    u8::try_from(n).map_err(|e| PcccError::Address(e.to_string()))
}

fn words(n: usize) -> Result<u16, PcccError> {
    u16::try_from(n.div_ceil(2)).map_err(|e| PcccError::Address(e.to_string()))
}

/// The requester id and command header of a request.
fn header(tns: u16, fnc: u8) -> Vec<u8> {
    let mut d = vec![7];
    d.extend_from_slice(&cip::VENDOR.to_le_bytes());
    d.extend_from_slice(&SERIAL.to_le_bytes());
    d.extend_from_slice(&[CMD, 0]);
    d.extend_from_slice(&tns.to_le_bytes());
    d.push(fnc);
    d
}

fn execute(body: &[u8]) -> Result<Vec<u8>, PcccError> {
    Ok(cip::request(
        EXECUTE_PCCC,
        &path::object(PCCC_OBJECT, 1, None),
        body,
    )?)
}

/// Read `size` bytes from `at`.
pub fn read(family: Family, at: &At, size: usize, tns: u16) -> Result<Vec<u8>, PcccError> {
    let n = size_byte(size)?;
    let body = match family {
        Family::Slc => {
            let mut d = header(tns, SLC_READ);
            d.push(n);
            at.encode(family, &mut d);
            d
        }
        Family::Plc5 => {
            let mut d = header(tns, PLC5_READ);
            d.extend_from_slice(&0u16.to_le_bytes());
            d.extend_from_slice(&words(size)?.to_le_bytes());
            at.encode(family, &mut d);
            d.push(n);
            d
        }
    };
    execute(&body)
}

/// Write `data` at `at`.
pub fn write(family: Family, at: &At, data: &[u8], tns: u16) -> Result<Vec<u8>, PcccError> {
    let n = size_byte(data.len())?;
    let mut d = match family {
        Family::Slc => {
            let mut d = header(tns, SLC_WRITE);
            d.push(n);
            at.encode(family, &mut d);
            d
        }
        Family::Plc5 => {
            let mut d = header(tns, PLC5_WRITE);
            d.extend_from_slice(&0u16.to_le_bytes());
            d.extend_from_slice(&words(data.len())?.to_le_bytes());
            at.encode(family, &mut d);
            d
        }
    };
    d.extend_from_slice(data);
    execute(&d)
}

/// Set or clear bit `bit` of the word (`width` bytes) at `at`, the other
/// bits left as the controller has them.
pub fn write_bit(
    family: Family,
    at: &At,
    width: usize,
    bit: u8,
    on: bool,
    tns: u16,
) -> Result<Vec<u8>, PcccError> {
    let mask = 1u32 << bit;
    let le = |v: u32| v.to_le_bytes().get(..width).unwrap_or_default().to_vec();
    let d = match family {
        Family::Slc => {
            let mut d = header(tns, SLC_MASKED_WRITE);
            d.push(size_byte(width)?);
            at.encode(family, &mut d);
            d.extend(le(mask));
            d.extend(le(if on { mask } else { 0 }));
            d
        }
        Family::Plc5 => {
            let mut d = header(tns, PLC5_RMW);
            at.encode(family, &mut d);
            // AND (reset) mask, then OR (set) mask
            d.extend(le(if on { u32::MAX } else { !mask }));
            d.extend(le(if on { mask } else { 0 }));
            d
        }
    };
    execute(&d)
}

/// The data of a PCCC reply (the CIP reply's data), checked against our
/// requester id and the request's TNS.
pub fn reply(data: &[u8], tns: u16) -> Result<&[u8], PcccError> {
    let mut r = Reader::new(data);
    let id_len = usize::from(r.u8()?);
    if id_len != 7 {
        return Err(PcccError::Garbled(format!(
            "a requester id of {id_len} bytes"
        )));
    }
    let vendor = r.u16()?;
    let serial = r.u32()?;
    if vendor != cip::VENDOR || serial != SERIAL {
        return Err(PcccError::Garbled(format!(
            "the requester id {vendor:04X}/{serial:08X} is not ours"
        )));
    }
    let cmd = r.u8()?;
    if cmd != REPLY_CMD {
        return Err(PcccError::Garbled(format!("command 0x{}", hx(cmd))));
    }
    let sts = r.u8()?;
    let got = r.u16()?;
    if got != tns {
        return Err(PcccError::Garbled(format!(
            "TNS {got} answers no request of ours ({tns})"
        )));
    }
    if sts != 0 {
        let ext = if sts == EXTENDED { Some(r.u8()?) } else { None };
        return Err(PcccError::Status(status_text(sts, ext)));
    }
    Ok(r.rest())
}

/// The reply bytes of a request (the simulator's side): the CIP data.
pub fn encode_reply(tns: u16, sts: u8, ext: Option<u8>, data: &[u8]) -> Vec<u8> {
    let mut d = vec![7];
    d.extend_from_slice(&cip::VENDOR.to_le_bytes());
    d.extend_from_slice(&SERIAL.to_le_bytes());
    d.extend_from_slice(&[REPLY_CMD, sts]);
    d.extend_from_slice(&tns.to_le_bytes());
    if let Some(e) = ext {
        d.push(e);
    }
    d.extend_from_slice(data);
    d
}

/// A request as the controller reads it (the simulator's side).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub tns: u16,
    pub fnc: u8,
    pub at: Option<At>,
    /// The PLC-5 file letter is not on the wire: the read side keeps none.
    pub size: usize,
    pub data: Vec<u8>,
}

impl Request {
    /// Parse the data of Execute PCCC. `types` names the file type of a
    /// PLC-5 file number.
    pub fn parse(
        body: &[u8],
        types: impl Fn(u16) -> Option<FileType>,
    ) -> Result<Request, PcccError> {
        let mut r = Reader::new(body);
        let id = usize::from(r.u8()?);
        r.skip(id.saturating_sub(1))?;
        let cmd = r.u8()?;
        if cmd != CMD {
            return Err(PcccError::Garbled(format!("command 0x{}", hx(cmd))));
        }
        r.skip(1)?;
        let tns = r.u16()?;
        let fnc = r.u8()?;
        let slc_at = |r: &mut Reader<'_>| -> Result<At, PcccError> {
            let file = read_field(r)?;
            let t = r.u8()?;
            let file_type = FileType::try_from(t)
                .map_err(|_bad| PcccError::Status(format!("file type 0x{}", hx(t))))?;
            Ok(At {
                file_type,
                file,
                element: read_field(r)?,
                sub: read_field(r)?,
            })
        };
        let plc5_at = |r: &mut Reader<'_>| -> Result<At, PcccError> {
            let level = r.u8()?;
            let file = read_field(r)?;
            let element = read_field(r)?;
            let sub = if level & 0x08 != 0 { read_field(r)? } else { 0 };
            let file_type =
                types(file).ok_or_else(|| PcccError::Status(format!("no file {file}")))?;
            Ok(At {
                file_type,
                file,
                element,
                sub,
            })
        };
        Ok(match fnc {
            SLC_READ => {
                let size = usize::from(r.u8()?);
                let at = slc_at(&mut r)?;
                Request {
                    tns,
                    fnc,
                    at: Some(at),
                    size,
                    data: Vec::new(),
                }
            }
            SLC_WRITE | SLC_MASKED_WRITE => {
                let size = usize::from(r.u8()?);
                let at = slc_at(&mut r)?;
                Request {
                    tns,
                    fnc,
                    at: Some(at),
                    size,
                    data: r.rest().to_vec(),
                }
            }
            PLC5_READ | PLC5_WRITE => {
                r.skip(2)?;
                let words = usize::from(r.u16()?);
                let at = plc5_at(&mut r)?;
                if fnc == PLC5_READ {
                    r.skip(1)?;
                }
                Request {
                    tns,
                    fnc,
                    at: Some(at),
                    size: words * 2,
                    data: r.rest().to_vec(),
                }
            }
            PLC5_RMW => {
                let at = plc5_at(&mut r)?;
                let data = r.rest().to_vec();
                Request {
                    tns,
                    fnc,
                    at: Some(at),
                    size: data.len() / 2,
                    data,
                }
            }
            other => Request {
                tns,
                fnc: other,
                at: None,
                size: 0,
                data: Vec::new(),
            },
        })
    }
}

fn sts_text(sts: u8) -> &'static str {
    match sts {
        0x01 => "destination node is out of buffer space",
        0x02 => "cannot guarantee delivery: link layer",
        0x03 => "duplicate token holder detected",
        0x04 => "local port is disconnected",
        0x05 => "application layer timed out waiting for a response",
        0x06 => "duplicate node detected",
        0x07 => "station is offline",
        0x08 => "hardware fault",
        0x10 => "illegal command or format",
        0x20 => "host has a problem and will not communicate",
        0x30 => "remote node host is missing, disconnected or shut down",
        0x40 => "host could not complete the function due to a hardware fault",
        0x50 => "addressing problem or memory protect rungs",
        0x60 => "function not allowed due to command protection selection",
        0x70 => "processor is in program mode",
        0x80 => "compatibility mode file missing or communication zone problem",
        0x90 => "remote node cannot buffer the command",
        0xA0 | 0xC0 => "wait ACK (1775-KA buffer full)",
        0xB0 => "remote node problem due to download",
        0xF0 => "error code in the EXT STS byte",
        _ => "unknown status",
    }
}

fn ext_text(ext: u8) -> &'static str {
    match ext {
        0x01 => "a field has an illegal value",
        0x02 => "fewer levels in the address than the minimum",
        0x03 => "more levels in the address than the system supports",
        0x04 => "symbol not found",
        0x05 => "symbol is of improper format",
        0x06 => "the address does not point to something usable (no such file or element)",
        0x07 => "file is wrong size (beyond its end)",
        0x08 => "cannot complete the request: situation changed",
        0x09 => "data or file is too large",
        0x0A => "transaction size plus word address is too large",
        0x0B => "access denied, improper privilege",
        0x0C => "condition cannot be generated",
        0x0D => "condition already exists",
        0x0E => "command cannot be executed",
        0x0F => "histogram overflow",
        0x10 => "no access",
        0x11 => "illegal data type",
        0x12 => "invalid parameter or invalid data",
        0x13 => "address reference exists to a deleted area",
        0x14 => "command execution failure for an unknown reason",
        0x15 => "data conversion error",
        0x16 => "scanner not able to communicate with the 1771 rack adapter",
        0x17 => "type mismatch",
        0x18 => "1771 module response was not valid",
        0x19 => "duplicated label",
        0x1A => "file is open; another node owns it",
        0x1B => "another node is the program owner",
        _ => "unknown extended status",
    }
}

fn hx(b: u8) -> String {
    wyrm_core::hex::encode_upper([b])
}

/// A PCCC status as people read it.
pub fn status_text(sts: u8, ext: Option<u8>) -> String {
    match ext {
        Some(e) => format!("PCCC status 0x{} EXT 0x{}: {}", hx(sts), hx(e), ext_text(e)),
        None => format!("PCCC status 0x{}: {}", hx(sts), sts_text(sts)),
    }
}

/// The text of an ST element's bytes: the length word, then characters
/// stored with each pair of bytes swapped.
fn text_of(b: &[u8]) -> Result<String, ConvError> {
    let len = b
        .first_chunk::<2>()
        .map(|w| i16::from_le_bytes(*w))
        .ok_or(ConvError::Expected("an ST element"))?;
    let n = usize::try_from(len)
        .ok()
        .filter(|&n| n <= TEXT_CHARS)
        .ok_or_else(|| ConvError::Other(format!("LEN {len} of an ST element")))?;
    let mut chars: Vec<u8> = b.get(2..2 + TEXT_CHARS).unwrap_or_default().to_vec();
    for pair in chars.as_chunks_mut::<2>().0 {
        pair.swap(0, 1);
    }
    Ok(chars.iter().take(n).copied().map(char::from).collect())
}

fn text_bytes(v: &Value) -> Result<Vec<u8>, ConvError> {
    let s = match v {
        Value::Str(s) => s,
        _ => return Err(ConvError::Expected("a text")),
    };
    let mut chars = Vec::with_capacity(TEXT_CHARS);
    for ch in s.chars() {
        chars.push(u8::try_from(u32::from(ch)).map_err(|_wide| {
            ConvError::Other(format!(
                "{ch:?}: an ST element holds one byte per character"
            ))
        })?);
    }
    if chars.len() > TEXT_CHARS {
        return Err(ConvError::Other(format!(
            "a text of {} characters does not fit an ST element's {TEXT_CHARS}",
            chars.len()
        )));
    }
    let len = i16::try_from(chars.len()).map_err(|e| ConvError::Other(e.to_string()))?;
    chars.resize(TEXT_CHARS, 0);
    for pair in chars.as_chunks_mut::<2>().0 {
        pair.swap(0, 1);
    }
    let mut out = len.to_le_bytes().to_vec();
    out.extend(chars);
    Ok(out)
}

/// `b` with the words of each 32-bit float swapped: a PLC-5 keeps a
/// float's high word first (an SLC its low word), the bytes of each word
/// in the usual order. The same swap undoes it.
fn float_words(family: Family, b: &[u8]) -> Vec<u8> {
    let mut b = b.to_vec();
    if family == Family::Plc5 {
        for f in b.as_chunks_mut::<4>().0 {
            f.rotate_left(2);
        }
    }
    b
}

/// The value of `count` items at `a` from their bytes.
pub fn decode(
    family: Family,
    a: &Addr,
    count: u16,
    b: &[u8],
    c: &Conv,
) -> Result<Value, ConvError> {
    match a.kind {
        Kind::Word => value::values(CipType::Int, b, count, c),
        Kind::Float => value::values(CipType::Real, &float_words(family, b), count, c),
        Kind::Long => value::values(CipType::Dint, b, count, c),
        Kind::Bit(bit) => {
            let w = if a.width() == 4 {
                b.first_chunk::<4>().map(|w| u32::from_le_bytes(*w))
            } else {
                b.first_chunk::<2>()
                    .map(|w| u32::from(u16::from_le_bytes(*w)))
            }
            .ok_or(ConvError::Expected("a word for a bit"))?;
            Ok(Value::Bool(w >> bit & 1 == 1))
        }
        Kind::Text => text_of(b).map(Value::Str),
    }
}

/// The bytes that write `v` to `count` items at `a` (not for a bit).
pub fn encode(
    family: Family,
    a: &Addr,
    count: u16,
    v: &Value,
    c: &Conv,
) -> Result<Vec<u8>, ConvError> {
    match a.kind {
        Kind::Word => value::encode_values(CipType::Int, v, count, c),
        Kind::Float => {
            value::encode_values(CipType::Real, v, count, c).map(|b| float_words(family, &b))
        }
        Kind::Long => value::encode_values(CipType::Dint, v, count, c),
        Kind::Text => text_bytes(v),
        Kind::Bit(_) => Err(ConvError::Other(
            "a bit is written by a masked write".into(),
        )),
    }
}

/// The word a bit address is in, as a command addresses it, and its
/// bytes.
pub fn bit_word(a: &Addr) -> (At, usize) {
    (At::from(a), a.width())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(t: &str) -> Addr {
        Addr::parse(t).unwrap_or_else(|e| panic!("{t}: {e}"))
    }

    #[test]
    fn addresses_parse() {
        let a = p("N7:0");
        assert_eq!(
            (a.file_type, a.file, a.element, a.sub, a.kind),
            (FileType::Integer, 7, 0, 0, Kind::Word)
        );
        assert_eq!(p("F8:12").kind, Kind::Float);
        assert_eq!(p("b3:0/5").kind, Kind::Bit(5));
        let b = p("B3/37");
        assert_eq!((b.element, b.kind), (2, Kind::Bit(5)));
        let t = p("T4:3.ACC");
        assert_eq!((t.element, t.sub, t.kind), (3, 2, Kind::Word));
        assert_eq!(t.byte_offset(), 3 * 6 + 4);
        let d = p("T4:0/DN");
        assert_eq!((d.sub, d.kind), (0, Kind::Bit(13)));
        assert_eq!(p("C5:1.PRE").sub, 1);
        assert_eq!(p("R6:0.POS").sub, 2);
        assert_eq!(p("R6:0/FD").kind, Kind::Bit(8));
        assert_eq!(p("ST9:1").kind, Kind::Text);
        assert_eq!(p("L10:2/31").kind, Kind::Bit(31));
        let o = p("O:0/3");
        assert_eq!((o.file, o.kind), (0, Kind::Bit(3)));
        assert_eq!(p("S:1").file, 2);
        assert_eq!(p("N7:300").to_string(), "N7:300");
        for bad in [
            "N:0", "X7:0", "T4:0", "N7:0/16", "F8:0/1", "T4:0.XYZ", "N7", "N7:", "N7:a", "ST9:0/1",
            "L10:0/32", "N7:0.ACC", "I/37", "O:0/16",
        ] {
            assert!(Addr::parse(bad).is_err(), "{bad}");
        }
        assert!(looks_like("N7:0") && looks_like("B3/37") && looks_like("ST9:0"));
        assert!(looks_like("O:0"));
        assert!(!looks_like("Motor.Speed") && !looks_like("Program:Main.X"));
        assert!(!looks_like("Counter") && !looks_like("@1/1/7"));
    }

    #[test]
    fn commands_round_trip() {
        let a = p("N7:300");
        let req = read(Family::Slc, &At::from(&a), 20, 9).unwrap();
        assert_eq!(&req[..6], &[EXECUTE_PCCC, 2, 0x20, 0x67, 0x24, 0x01]);
        let back = Request::parse(&req[6..], |_| None).unwrap();
        assert_eq!(
            (back.tns, back.fnc, back.at, back.size),
            (9, SLC_READ, Some(At::from(&a)), 20)
        );
        let req = write(Family::Plc5, &At::from(&p("T4:2.ACC")), &[1, 0], 10).unwrap();
        let back = Request::parse(&req[6..], |f| (f == 4).then_some(FileType::Timer)).unwrap();
        assert_eq!(
            (back.fnc, back.at.map(|a| (a.element, a.sub)), back.data),
            (PLC5_WRITE, Some((2, 2)), vec![1, 0])
        );
        let (at, w) = bit_word(&p("B3:1/9"));
        let req = write_bit(Family::Slc, &at, w, 9, true, 11).unwrap();
        let back = Request::parse(&req[6..], |_| None).unwrap();
        assert_eq!(back.data, vec![0, 2, 0, 2]);
        let req = write_bit(Family::Plc5, &at, w, 9, false, 12).unwrap();
        let back = Request::parse(&req[6..], |_| Some(FileType::Bit)).unwrap();
        assert_eq!(back.data, vec![0xFF, 0xFD, 0, 0]);
        assert!(read(Family::Slc, &at, 237, 1).is_err());

        let ok = encode_reply(5, 0, None, &[1, 2]);
        assert_eq!(reply(&ok, 5).unwrap(), &[1, 2]);
        assert!(matches!(reply(&ok, 6), Err(PcccError::Garbled(_))));
        let e = reply(&encode_reply(5, 0xF0, Some(0x06), &[]), 5).unwrap_err();
        assert!(e.to_string().contains("no such file"), "{e}");
        let e = reply(&encode_reply(5, 0x70, None, &[]), 5).unwrap_err();
        assert!(e.to_string().contains("program mode"), "{e}");
    }

    #[test]
    fn values_round_trip() {
        let c = Conv::RAW;
        let st = p("ST9:0");
        let b = encode(Family::Slc, &st, 1, &Value::from("WYRM!"), &c).unwrap();
        assert_eq!(b.len(), 84);
        assert_eq!(&b[..8], &[5, 0, b'Y', b'W', b'M', b'R', 0, b'!']);
        assert_eq!(
            decode(Family::Slc, &st, 1, &b, &c).unwrap(),
            Value::from("WYRM!")
        );
        assert!(encode(Family::Slc, &st, 1, &Value::from("x".repeat(83)), &c).is_err());
        let n = p("N7:0");
        let v = Value::Array(vec![Value::Int(-2), Value::Int(300)]);
        let b = encode(Family::Slc, &n, 2, &v, &c).unwrap();
        assert_eq!(decode(Family::Slc, &n, 2, &b, &c).unwrap(), v);
        assert!(encode(Family::Slc, &n, 1, &Value::Int(40_000), &c).is_err());
        let bit = p("L10:0/31");
        assert_eq!(
            decode(Family::Slc, &bit, 1, &(1u32 << 31).to_le_bytes(), &c).unwrap(),
            Value::Bool(true)
        );
    }

    /// 2.5 is 0x4020_0000: a PLC-5 keeps the high word first.
    #[test]
    fn a_plc5_float_has_its_high_word_first() {
        let c = Conv::RAW;
        let f = p("F8:0");
        let v = Value::Array(vec![Value::Float(2.5), Value::Float(-1.0)]);
        for (family, want) in [
            (Family::Slc, [0, 0, 0x20, 0x40, 0, 0, 0x80, 0xBF]),
            (Family::Plc5, [0x20, 0x40, 0, 0, 0x80, 0xBF, 0, 0]),
        ] {
            let b = encode(family, &f, 2, &v, &c).unwrap();
            assert_eq!(b, want);
            assert_eq!(decode(family, &f, 2, &b, &c).unwrap(), v);
        }
    }
}
