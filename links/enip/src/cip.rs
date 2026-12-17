//! CIP messages (CIP Vol 1) and the Logix services on them (Rockwell
//! 1756-PM020): requests and replies of the Message Router, the
//! Multiple Service Packet, the Connection Manager (Forward Open, Large
//! Forward Open, Forward Close, Unconnected Send), data types, the Symbol
//! and Template objects. Pure: no I/O.

use crate::path::{self, PathError};

/// A garbled or impossible message.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CipError {
    #[error("message too short: {0}")]
    Short(&'static str),
    #[error("{0}")]
    Bad(String),
}

impl From<PathError> for CipError {
    fn from(e: PathError) -> CipError {
        CipError::Bad(e.0)
    }
}

/// A little-endian reader over a message.
pub struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub fn new(b: &'a [u8]) -> Reader<'a> {
        Reader { b, at: 0 }
    }

    pub fn bytes(&mut self, n: usize) -> Result<&'a [u8], CipError> {
        let end = self.at.checked_add(n).ok_or(CipError::Short("length"))?;
        let s = self.b.get(self.at..end).ok_or(CipError::Short("field"))?;
        self.at = end;
        Ok(s)
    }

    pub fn skip(&mut self, n: usize) -> Result<(), CipError> {
        self.bytes(n).map(|_| ())
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], CipError> {
        let mut a = [0u8; N];
        a.copy_from_slice(self.bytes(N)?);
        Ok(a)
    }

    pub fn u8(&mut self) -> Result<u8, CipError> {
        Ok(self.array::<1>()?[0])
    }

    pub fn u16(&mut self) -> Result<u16, CipError> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    pub fn u32(&mut self) -> Result<u32, CipError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    pub fn rest(&mut self) -> &'a [u8] {
        let s = self.b.get(self.at..).unwrap_or_default();
        self.at = self.b.len();
        s
    }

    pub fn left(&self) -> usize {
        self.b.len().saturating_sub(self.at)
    }
}

// Services (object specific: the same code means another service on
// another object).
pub const GET_ATTRIBUTE_ALL: u8 = 0x01;
pub const GET_ATTRIBUTE_LIST: u8 = 0x03;
pub const MULTIPLE_SERVICE: u8 = 0x0A;
pub const GET_ATTRIBUTE_SINGLE: u8 = 0x0E;
pub const SET_ATTRIBUTE_SINGLE: u8 = 0x10;
pub const READ_TAG: u8 = 0x4C;
pub const READ_TEMPLATE: u8 = 0x4C;
pub const WRITE_TAG: u8 = 0x4D;
pub const RMW_TAG: u8 = 0x4E;
pub const FORWARD_CLOSE: u8 = 0x4E;
pub const READ_TAG_FRAGMENTED: u8 = 0x52;
pub const UNCONNECTED_SEND: u8 = 0x52;
pub const WRITE_TAG_FRAGMENTED: u8 = 0x53;
pub const FORWARD_OPEN: u8 = 0x54;
pub const GET_INSTANCE_ATTRIBUTE_LIST: u8 = 0x55;
pub const LARGE_FORWARD_OPEN: u8 = 0x5B;
/// The bit of a reply's service code.
pub const REPLY: u8 = 0x80;

// Classes.
pub const IDENTITY: u16 = 0x01;
pub const MESSAGE_ROUTER: u16 = 0x02;
pub const CONNECTION_MANAGER: u16 = 0x06;
pub const SYMBOL: u16 = 0x6B;
pub const TEMPLATE: u16 = 0x6C;

// General status codes the link acts on.
pub const OK: u8 = 0x00;
pub const CONNECTION_FAILURE: u8 = 0x01;
pub const PATH_SEGMENT: u8 = 0x04;
pub const PARTIAL: u8 = 0x06;
pub const NOT_SUPPORTED: u8 = 0x08;
pub const TOO_LARGE: u8 = 0x11;
pub const EMBEDDED: u8 = 0x1E;
pub const INVALID_PARAMETER: u8 = 0x20;

/// A CIP request: service, path, data.
pub fn request(service: u8, path: &[u8], data: &[u8]) -> Result<Vec<u8>, CipError> {
    let mut out = Vec::with_capacity(2 + path.len() + data.len());
    out.push(service);
    out.push(path::words(path)?);
    out.extend_from_slice(path);
    out.extend_from_slice(data);
    Ok(out)
}

/// The length of a request of `path_len` path bytes and `data` bytes.
pub fn request_len(path_len: usize, data: usize) -> usize {
    2 + path_len + data
}

/// A CIP reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply<'a> {
    /// The request's service (without the reply bit).
    pub service: u8,
    pub status: u8,
    pub ext: Vec<u16>,
    pub data: &'a [u8],
}

impl Reply<'_> {
    /// The status as a point error's text, `None` when OK.
    pub fn error(&self) -> Option<String> {
        (self.status != OK).then(|| status_text(self.status, &self.ext))
    }
}

pub fn reply(b: &[u8]) -> Result<Reply<'_>, CipError> {
    let mut r = Reader::new(b);
    let service = r.u8()?;
    if service & REPLY == 0 {
        return Err(CipError::Bad(format!(
            "service 0x{} is no reply",
            wyrm_core::hex::encode_upper([service])
        )));
    }
    r.skip(1)?;
    let status = r.u8()?;
    let n = r.u8()?;
    let mut ext = Vec::with_capacity(usize::from(n));
    for _ in 0..n {
        ext.push(r.u16()?);
    }
    Ok(Reply {
        service: service & !REPLY,
        status,
        ext,
        data: r.rest(),
    })
}

/// The bytes of a reply (the simulator's side).
pub fn encode_reply(service: u8, status: u8, ext: &[u16], data: &[u8]) -> Vec<u8> {
    let n = u8::try_from(ext.len()).unwrap_or(u8::MAX);
    let mut out = vec![service | REPLY, 0, status, n];
    for e in ext.iter().take(usize::from(n)) {
        out.extend_from_slice(&e.to_le_bytes());
    }
    out.extend_from_slice(data);
    out
}

fn general(status: u8) -> &'static str {
    match status {
        0x00 => "success",
        0x01 => "connection failure",
        0x02 => "resource unavailable",
        0x03 => "invalid parameter value",
        0x04 => "path segment error (no such tag or object)",
        0x05 => "path destination unknown",
        0x06 => "partial transfer",
        0x07 => "connection lost",
        0x08 => "service not supported",
        0x09 => "invalid attribute value",
        0x0A => "attribute list error",
        0x0B => "already in requested mode/state",
        0x0C => "object state conflict",
        0x0D => "object already exists",
        0x0E => "attribute not settable",
        0x0F => "privilege violation",
        0x10 => "device state conflict (keyswitch or mode)",
        0x11 => "reply data too large",
        0x12 => "fragmentation of a primitive value",
        0x13 => "not enough data",
        0x14 => "attribute not supported",
        0x15 => "too much data",
        0x16 => "object does not exist",
        0x19 => "store operation failure",
        0x1A => "routing failure, request packet too large",
        0x1B => "routing failure, response packet too large",
        0x1C => "missing attribute list entry data",
        0x1D => "invalid attribute value list",
        0x1E => "embedded service error",
        0x1F => "vendor specific error",
        0x20 => "invalid parameter",
        0x21 => "write-once value or medium already written",
        0x22 => "invalid reply received",
        0x25 => "key failure in path",
        0x26 => "path size invalid",
        0x27 => "unexpected attribute in list",
        0x28 => "invalid member id",
        0x29 => "member not settable",
        0xFF => "general error",
        _ => "unknown status",
    }
}

fn extended(status: u8, ext: u16) -> Option<&'static str> {
    Some(match (status, ext) {
        (0x01, 0x0100) => "connection in use or duplicate forward open",
        (0x01, 0x0103) => "transport class and trigger combination not supported",
        (0x01, 0x0106) => "ownership conflict",
        (0x01, 0x0107) => "target connection not found",
        (0x01, 0x0108) => "invalid network connection parameter",
        (0x01, 0x0109) => "invalid connection size",
        (0x01, 0x0111) => "requested RPI not supported",
        (0x01, 0x0113) => "out of connections",
        (0x01, 0x0114) => "vendor id or product code mismatch",
        (0x01, 0x0115) => "device type mismatch",
        (0x01, 0x0116) => "revision mismatch",
        (0x01, 0x0119) => "non-listen only connection not opened",
        (0x01, 0x011A) => "target object out of connections",
        (0x01, 0x0203) => "connection timed out",
        (0x01, 0x0204) => "unconnected request timed out",
        (0x01, 0x0205) => "parameter error in unconnected request",
        (0x01, 0x0206) => "message too large for unconnected send",
        (0x01, 0x0301) => "no buffer memory available",
        (0x01, 0x0302) => "network bandwidth not available",
        (0x01, 0x0311) => "invalid port in the route",
        (0x01, 0x0312) => "invalid link address in the route",
        (0x01, 0x0315) => "invalid segment in the connection path",
        (0x01, 0x0316) => "forward close path does not match",
        (0x01, 0x0318) => "no module in that slot",
        (0xFF, 0x2104) => "offset or element beyond the end of the tag",
        (0xFF, 0x2105) => "number of elements beyond the end of the tag",
        (0xFF, 0x2107) => "the data type does not match the tag's",
        _ => return None,
    })
}

/// A status and its extended codes as people read them.
pub fn status_text(status: u8, ext: &[u16]) -> String {
    let mut t = format!(
        "CIP status 0x{}: {}",
        wyrm_core::hex::encode_upper([status]),
        general(status)
    );
    if let Some(&e) = ext.first() {
        match extended(status, e) {
            Some(why) => t.push_str(&format!(" (0x{e:04X}: {why})")),
            None => t.push_str(&format!(" (extended 0x{e:04X})")),
        }
    }
    t
}

// ---------------------------------------------------------------------------
// Multiple Service Packet

/// The data of a Multiple Service Packet of `services` (each a whole
/// request).
pub fn multiple(services: &[Vec<u8>]) -> Result<Vec<u8>, CipError> {
    let n = u16::try_from(services.len()).map_err(|e| CipError::Bad(format!("services: {e}")))?;
    let mut out = Vec::new();
    out.extend_from_slice(&n.to_le_bytes());
    let mut at = 2 + 2 * services.len();
    for s in services {
        let off = u16::try_from(at).map_err(|e| CipError::Bad(format!("packet too long: {e}")))?;
        out.extend_from_slice(&off.to_le_bytes());
        at += s.len();
    }
    for s in services {
        out.extend_from_slice(s);
    }
    Ok(out)
}

/// The length of a Multiple Service Packet request of services of
/// `lens` bytes.
pub fn multiple_len(lens: impl Iterator<Item = usize>) -> usize {
    let (n, sum) = lens.fold((0, 0), |(n, s), l| (n + 1, s + l));
    request_len(4, 2 + 2 * n + sum)
}

/// The parts of a Multiple Service Packet's data (the requests, on the
/// simulator's side; the replies, on the link's).
pub fn split_multiple(data: &[u8]) -> Result<Vec<&[u8]>, CipError> {
    let mut r = Reader::new(data);
    let n = usize::from(r.u16()?);
    let mut offs = Vec::with_capacity(n.min(512));
    for _ in 0..n {
        offs.push(usize::from(r.u16()?));
    }
    let mut out = Vec::with_capacity(offs.len());
    for (i, &o) in offs.iter().enumerate() {
        let end = offs.get(i + 1).copied().unwrap_or(data.len());
        out.push(
            data.get(o..end)
                .ok_or(CipError::Short("multiple service offset"))?,
        );
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Data types

wyrm_core::wire_enum! {
    /// An elementary data type code (CIP Vol 1 C-6.1), as Logix answers a
    /// tag's type.
    pub enum CipType {
        Bool = 0xC1 => "bool",
        Sint = 0xC2 => "sint",
        Int = 0xC3 => "int",
        Dint = 0xC4 => "dint",
        Lint = 0xC5 => "lint",
        Usint = 0xC6 => "usint",
        Uint = 0xC7 => "uint",
        Udint = 0xC8 => "udint",
        Ulint = 0xC9 => "ulint",
        Real = 0xCA => "real",
        Lreal = 0xCB => "lreal",
        Byte = 0xD1 => "byte",
        Word = 0xD2 => "word",
        Dword = 0xD3 => "dword",
        Lword = 0xD4 => "lword",
        ShortString = 0xDA => "short_string",
    }
}

impl CipType {
    /// Bytes of one value; `None` for a string.
    pub fn size(self) -> Option<usize> {
        Some(match self {
            CipType::Bool | CipType::Sint | CipType::Usint | CipType::Byte => 1,
            CipType::Int | CipType::Uint | CipType::Word => 2,
            CipType::Dint | CipType::Udint | CipType::Real | CipType::Dword => 4,
            CipType::Lint | CipType::Ulint | CipType::Lreal | CipType::Lword => 8,
            CipType::ShortString => return None,
        })
    }
}

/// The type code of a structure in a Read Tag reply (`A0 02`).
pub const STRUCT: u16 = 0x02A0;

/// A tag's type as Read Tag answers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagType {
    Atomic(CipType),
    /// A structure with its structure handle (the template's CRC).
    Struct(u16),
}

impl TagType {
    pub fn encode(self, out: &mut Vec<u8>) {
        match self {
            TagType::Atomic(t) => out.extend_from_slice(&[t.code(), 0]),
            TagType::Struct(h) => {
                out.extend_from_slice(&STRUCT.to_le_bytes());
                out.extend_from_slice(&h.to_le_bytes());
            }
        }
    }

    /// Bytes of the type in a reply.
    pub fn wire_len(self) -> usize {
        match self {
            TagType::Atomic(_) => 2,
            TagType::Struct(_) => 4,
        }
    }

    pub fn read(r: &mut Reader<'_>) -> Result<TagType, CipError> {
        let code = r.u16()?;
        if code == STRUCT {
            return Ok(TagType::Struct(r.u16()?));
        }
        let [lo, hi] = code.to_le_bytes();
        if hi != 0 {
            return Err(CipError::Bad(format!("unknown data type 0x{code:04X}")));
        }
        CipType::try_from(lo)
            .map(TagType::Atomic)
            .map_err(|e| CipError::Bad(format!("data type 0x{code:04X}: {e:?}")))
    }
}

/// The data of a Read Tag (fragmented) reply: its type and bytes.
pub fn tag_data(data: &[u8]) -> Result<(TagType, &[u8]), CipError> {
    let mut r = Reader::new(data);
    let ty = TagType::read(&mut r)?;
    Ok((ty, r.rest()))
}

/// Read Tag of `count` elements.
pub fn read_tag(path: &[u8], count: u16) -> Result<Vec<u8>, CipError> {
    request(READ_TAG, path, &count.to_le_bytes())
}

/// Read Tag Fragmented from byte `offset`.
pub fn read_tag_fragmented(path: &[u8], count: u16, offset: u32) -> Result<Vec<u8>, CipError> {
    let mut d = count.to_le_bytes().to_vec();
    d.extend_from_slice(&offset.to_le_bytes());
    request(READ_TAG_FRAGMENTED, path, &d)
}

/// Write Tag of `count` elements of `ty`.
pub fn write_tag(path: &[u8], ty: TagType, count: u16, bytes: &[u8]) -> Result<Vec<u8>, CipError> {
    let mut d = Vec::with_capacity(8 + bytes.len());
    ty.encode(&mut d);
    d.extend_from_slice(&count.to_le_bytes());
    d.extend_from_slice(bytes);
    request(WRITE_TAG, path, &d)
}

/// Write Tag Fragmented: `bytes` at `offset` of `count` elements.
pub fn write_tag_fragmented(
    path: &[u8],
    ty: TagType,
    count: u16,
    offset: u32,
    bytes: &[u8],
) -> Result<Vec<u8>, CipError> {
    let mut d = Vec::with_capacity(12 + bytes.len());
    ty.encode(&mut d);
    d.extend_from_slice(&count.to_le_bytes());
    d.extend_from_slice(&offset.to_le_bytes());
    d.extend_from_slice(bytes);
    request(WRITE_TAG_FRAGMENTED, path, &d)
}

/// Read-Modify-Write Tag: `value = (value | or) & and` on an integer of
/// `size` bytes.
pub fn rmw_tag(path: &[u8], size: usize, or: u64, and: u64) -> Result<Vec<u8>, CipError> {
    let n = u16::try_from(size).map_err(|e| CipError::Bad(format!("mask size: {e}")))?;
    let mut d = n.to_le_bytes().to_vec();
    d.extend_from_slice(
        or.to_le_bytes()
            .get(..size)
            .ok_or(CipError::Short("mask"))?,
    );
    d.extend_from_slice(
        and.to_le_bytes()
            .get(..size)
            .ok_or(CipError::Short("mask"))?,
    );
    request(RMW_TAG, path, &d)
}

// ---------------------------------------------------------------------------
// Connection Manager

/// The originator's vendor id in Forward Open (an unassigned one).
pub const VENDOR: u16 = 0x1337;
/// Priority/time tick of the Connection Manager's own requests: 2^7 =
/// 128 ms ticks.
pub const TICK: u8 = 0x07;
/// The transport class and trigger: server, class 3, application.
pub const CLASS3: u8 = 0xA3;
/// The largest connection a Forward Open (16-bit parameters) opens.
pub const MAX_SMALL: u16 = 511;
/// The connection size of an unconnected request (and of a Forward Open
/// fallback).
pub const SMALL: u16 = 504;
/// Network connection parameters: point to point, low priority,
/// variable size.
const PARAMS: u32 = 0x4200;

/// What identifies a connection to its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConnSerial {
    pub serial: u16,
    pub vendor: u16,
    pub originator: u32,
}

impl ConnSerial {
    fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.serial.to_le_bytes());
        out.extend_from_slice(&self.vendor.to_le_bytes());
        out.extend_from_slice(&self.originator.to_le_bytes());
    }

    fn read(r: &mut Reader<'_>) -> Result<ConnSerial, CipError> {
        Ok(ConnSerial {
            serial: r.u16()?,
            vendor: r.u16()?,
            originator: r.u32()?,
        })
    }
}

/// A Forward Open (or Large Forward Open) request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForwardOpen {
    pub large: bool,
    pub t_o_id: u32,
    pub id: ConnSerial,
    /// The timeout multiplier code (×4 · 2^n).
    pub multiplier: u8,
    pub rpi_us: u32,
    pub size: u16,
    /// Route + the Message Router.
    pub path: Vec<u8>,
}

/// The path of the Message Router, the end of a connection's path.
pub fn router_path() -> Vec<u8> {
    path::object(MESSAGE_ROUTER, 1, None)
}

impl ForwardOpen {
    pub fn request(&self) -> Result<Vec<u8>, CipError> {
        let mut d = vec![TICK, 0x0E];
        d.extend_from_slice(&0u32.to_le_bytes());
        d.extend_from_slice(&self.t_o_id.to_le_bytes());
        self.id.encode(&mut d);
        d.extend_from_slice(&[self.multiplier, 0, 0, 0]);
        for _ in 0..2 {
            d.extend_from_slice(&self.rpi_us.to_le_bytes());
            if self.large {
                d.extend_from_slice(&((PARAMS << 16) | u32::from(self.size)).to_le_bytes());
            } else {
                let p = u16::try_from(PARAMS | u32::from(self.size.min(MAX_SMALL)))
                    .map_err(|e| CipError::Bad(format!("parameters: {e}")))?;
                d.extend_from_slice(&p.to_le_bytes());
            }
        }
        d.push(CLASS3);
        d.push(path::words(&self.path)?);
        d.extend_from_slice(&self.path);
        let service = if self.large {
            LARGE_FORWARD_OPEN
        } else {
            FORWARD_OPEN
        };
        request(service, &path::object(CONNECTION_MANAGER, 1, None), &d)
    }

    /// The request as the target reads it (the simulator's side).
    pub fn parse(service: u8, data: &[u8]) -> Result<ForwardOpen, CipError> {
        let large = service == LARGE_FORWARD_OPEN;
        let mut r = Reader::new(data);
        r.skip(2)?;
        r.skip(4)?; // O->T id: the target's to choose
        let t_o_id = r.u32()?;
        let id = ConnSerial::read(&mut r)?;
        let multiplier = r.u8()?;
        r.skip(3)?;
        let rpi_us = r.u32()?;
        let size = if large {
            r.u32()? & 0xFFFF
        } else {
            u32::from(r.u16()? & 0x01FF)
        };
        r.skip(if large { 8 } else { 6 })?;
        r.skip(1)?;
        let words = usize::from(r.u8()?);
        let path = r.bytes(words * 2)?.to_vec();
        Ok(ForwardOpen {
            large,
            t_o_id,
            id,
            multiplier,
            rpi_us,
            size: u16::try_from(size).unwrap_or(u16::MAX),
            path,
        })
    }
}

/// What a successful Forward Open agreed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opened {
    pub o_t_id: u32,
    pub t_o_id: u32,
    pub id: ConnSerial,
    pub o_t_api_us: u32,
}

impl Opened {
    pub fn parse(data: &[u8]) -> Result<Opened, CipError> {
        let mut r = Reader::new(data);
        let o_t_id = r.u32()?;
        let t_o_id = r.u32()?;
        let id = ConnSerial::read(&mut r)?;
        let o_t_api_us = r.u32()?;
        Ok(Opened {
            o_t_id,
            t_o_id,
            id,
            o_t_api_us,
        })
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut d = Vec::with_capacity(26);
        d.extend_from_slice(&self.o_t_id.to_le_bytes());
        d.extend_from_slice(&self.t_o_id.to_le_bytes());
        self.id.encode(&mut d);
        d.extend_from_slice(&self.o_t_api_us.to_le_bytes());
        d.extend_from_slice(&self.o_t_api_us.to_le_bytes());
        d.extend_from_slice(&[0, 0]);
        d
    }
}

/// Forward Close of the connection `id` on `path`.
pub fn forward_close(id: &ConnSerial, path: &[u8]) -> Result<Vec<u8>, CipError> {
    let mut d = vec![TICK, 0x0E];
    id.encode(&mut d);
    d.push(path::words(path)?);
    d.push(0);
    d.extend_from_slice(path);
    request(
        FORWARD_CLOSE,
        &path::object(CONNECTION_MANAGER, 1, None),
        &d,
    )
}

/// The connection a Forward Close names (the simulator's side).
pub fn parse_forward_close(data: &[u8]) -> Result<ConnSerial, CipError> {
    let mut r = Reader::new(data);
    r.skip(2)?;
    ConnSerial::read(&mut r)
}

/// Unconnected Send of `message` along `route`, waiting at most
/// `ticks` × 128 ms.
pub fn unconnected_send(message: &[u8], route: &[u8], ticks: u8) -> Result<Vec<u8>, CipError> {
    let len = u16::try_from(message.len())
        .map_err(|e| CipError::Bad(format!("message too long: {e}")))?;
    let mut d = vec![TICK, ticks];
    d.extend_from_slice(&len.to_le_bytes());
    d.extend_from_slice(message);
    if !message.len().is_multiple_of(2) {
        d.push(0);
    }
    d.push(path::words(route)?);
    d.push(0);
    d.extend_from_slice(route);
    request(
        UNCONNECTED_SEND,
        &path::object(CONNECTION_MANAGER, 1, None),
        &d,
    )
}

/// The message and route of an Unconnected Send (the simulator's side).
pub fn parse_unconnected_send(data: &[u8]) -> Result<(&[u8], &[u8]), CipError> {
    let mut r = Reader::new(data);
    r.skip(2)?;
    let len = usize::from(r.u16()?);
    let msg = r.bytes(len)?;
    if !len.is_multiple_of(2) {
        r.skip(1)?;
    }
    let words = usize::from(r.u8()?);
    r.skip(1)?;
    let route = r.bytes(words * 2)?;
    Ok((msg, route))
}

/// The bytes an Unconnected Send adds around its message, route aside.
pub const UNCONNECTED_OVERHEAD: usize = 2 + 4 + 6 + 1 + 2;

// ---------------------------------------------------------------------------
// Identity

/// The Identity object's attributes 1–7.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub vendor: u16,
    pub device_type: u16,
    pub product_code: u16,
    pub revision: (u8, u8),
    pub status: u16,
    pub serial: u32,
    pub product_name: String,
}

impl Identity {
    pub fn parse(data: &[u8]) -> Result<Identity, CipError> {
        let mut r = Reader::new(data);
        Ok(Identity {
            vendor: r.u16()?,
            device_type: r.u16()?,
            product_code: r.u16()?,
            revision: (r.u8()?, r.u8()?),
            status: r.u16()?,
            serial: r.u32()?,
            product_name: short_string(&mut r)?,
        })
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut d = Vec::new();
        d.extend_from_slice(&self.vendor.to_le_bytes());
        d.extend_from_slice(&self.device_type.to_le_bytes());
        d.extend_from_slice(&self.product_code.to_le_bytes());
        d.extend_from_slice(&[self.revision.0, self.revision.1]);
        d.extend_from_slice(&self.status.to_le_bytes());
        d.extend_from_slice(&self.serial.to_le_bytes());
        let name = self.product_name.as_bytes();
        let n = u8::try_from(name.len()).unwrap_or(u8::MAX);
        d.push(n);
        d.extend_from_slice(name.get(..usize::from(n)).unwrap_or_default());
        d
    }
}

/// A SHORT_STRING: a length byte and the characters.
pub fn short_string(r: &mut Reader<'_>) -> Result<String, CipError> {
    let n = usize::from(r.u8()?);
    Ok(r.bytes(n)?.iter().copied().map(char::from).collect())
}

// ---------------------------------------------------------------------------
// Symbol and Template objects

/// A symbol's type word (1756-PM020): structure flag, dimensions,
/// system flag, then an atomic type (with a BOOL's bit) or a template
/// instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SymType(pub u16);

impl SymType {
    pub fn is_struct(self) -> bool {
        self.0 & 0x8000 != 0
    }

    pub fn dims(self) -> u8 {
        u8::try_from((self.0 >> 13) & 0x3).unwrap_or(0)
    }

    pub fn is_system(self) -> bool {
        self.0 & 0x1000 != 0
    }

    pub fn atomic(self) -> Option<CipType> {
        if self.is_struct() {
            return None;
        }
        CipType::try_from(self.0.to_le_bytes()[0]).ok()
    }

    pub fn template(self) -> Option<u16> {
        self.is_struct().then_some(self.0 & 0x0FFF)
    }

    /// The bit of a BOOL member.
    pub fn bit(self) -> u8 {
        u8::try_from((self.0 >> 8) & 0x7).unwrap_or(0)
    }

    pub fn of(atomic: CipType, dims: u8) -> SymType {
        SymType(u16::from(atomic.code()) | (u16::from(dims & 3) << 13))
    }

    pub fn of_template(id: u16, dims: u8) -> SymType {
        SymType(0x8000 | (id & 0x0FFF) | (u16::from(dims & 3) << 13))
    }
}

/// The attributes Get Instance Attribute List asks for: name, type,
/// dimensions.
pub const SYMBOL_ATTRS: [u16; 3] = [1, 2, 8];

/// One entry of the symbol table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub instance: u32,
    pub name: String,
    pub ty: SymType,
    pub dims: [u32; 3],
}

/// Get Instance Attribute List on the symbols of `scope` (a program's
/// name, or none for the controller) from `instance`.
pub fn list_symbols(scope: Option<&str>, instance: u16) -> Result<Vec<u8>, CipError> {
    let mut p = Vec::new();
    if let Some(s) = scope {
        path::symbolic(&mut p, s)?;
    }
    // the class, then always the 16-bit instance form, as Logix takes it
    p.extend_from_slice(&[0x20, 0x6B, 0x25, 0]);
    p.extend_from_slice(&instance.to_le_bytes());
    let mut d = Vec::new();
    d.extend_from_slice(&3u16.to_le_bytes());
    for a in SYMBOL_ATTRS {
        d.extend_from_slice(&a.to_le_bytes());
    }
    request(GET_INSTANCE_ATTRIBUTE_LIST, &p, &d)
}

/// The symbols of a Get Instance Attribute List reply.
pub fn parse_symbols(data: &[u8]) -> Result<Vec<Symbol>, CipError> {
    let mut r = Reader::new(data);
    let mut out = Vec::new();
    while r.left() > 0 {
        let instance = r.u32()?;
        let n = usize::from(r.u16()?);
        let name = String::from_utf8_lossy(r.bytes(n)?).into_owned();
        let ty = SymType(r.u16()?);
        let dims = [r.u32()?, r.u32()?, r.u32()?];
        out.push(Symbol {
            instance,
            name,
            ty,
            dims,
        });
    }
    Ok(out)
}

/// One symbol as the target answers it (the simulator's side).
pub fn encode_symbol(s: &Symbol, out: &mut Vec<u8>) {
    out.extend_from_slice(&s.instance.to_le_bytes());
    let name = s.name.as_bytes();
    let n = u16::try_from(name.len()).unwrap_or(u16::MAX);
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(name.get(..usize::from(n)).unwrap_or_default());
    out.extend_from_slice(&s.ty.0.to_le_bytes());
    for d in s.dims {
        out.extend_from_slice(&d.to_le_bytes());
    }
}

/// The template attributes the link reads: definition size (words),
/// structure size (bytes), member count, structure handle.
pub const TEMPLATE_ATTRS: [u16; 4] = [4, 5, 2, 1];

/// A template's attributes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemplateInfo {
    pub def_words: u32,
    pub size: u32,
    pub members: u16,
    pub handle: u16,
}

impl TemplateInfo {
    /// The bytes of the definition Read Template returns.
    pub fn def_bytes(&self) -> usize {
        usize::try_from(self.def_words)
            .unwrap_or(0)
            .saturating_mul(4)
            .saturating_sub(23)
    }

    pub fn request(id: u16) -> Result<Vec<u8>, CipError> {
        let mut d = Vec::new();
        d.extend_from_slice(&4u16.to_le_bytes());
        for a in TEMPLATE_ATTRS {
            d.extend_from_slice(&a.to_le_bytes());
        }
        request(GET_ATTRIBUTE_LIST, &path::object(TEMPLATE, id, None), &d)
    }

    pub fn parse(data: &[u8]) -> Result<TemplateInfo, CipError> {
        let mut r = Reader::new(data);
        let n = r.u16()?;
        let mut t = TemplateInfo {
            def_words: 0,
            size: 0,
            members: 0,
            handle: 0,
        };
        for _ in 0..n {
            let attr = r.u16()?;
            let status = r.u16()?;
            if status != 0 {
                return Err(CipError::Bad(format!(
                    "template attribute {attr}: status 0x{status:04X}"
                )));
            }
            match attr {
                4 => t.def_words = r.u32()?,
                5 => t.size = r.u32()?,
                2 => t.members = r.u16()?,
                1 => t.handle = r.u16()?,
                other => {
                    return Err(CipError::Bad(format!(
                        "template attribute {other} not asked for"
                    )))
                }
            }
        }
        Ok(t)
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut d = 4u16.to_le_bytes().to_vec();
        for (a, v) in [
            (4u16, self.def_words.to_le_bytes().to_vec()),
            (5, self.size.to_le_bytes().to_vec()),
            (2, self.members.to_le_bytes().to_vec()),
            (1, self.handle.to_le_bytes().to_vec()),
        ] {
            d.extend_from_slice(&a.to_le_bytes());
            d.extend_from_slice(&0u16.to_le_bytes());
            d.extend_from_slice(&v);
        }
        d
    }
}

/// Read Template of template `id`: `len` bytes from `offset`.
pub fn read_template(id: u16, offset: u32, len: u16) -> Result<Vec<u8>, CipError> {
    let mut d = offset.to_le_bytes().to_vec();
    d.extend_from_slice(&len.to_le_bytes());
    request(READ_TEMPLATE, &path::object(TEMPLATE, id, None), &d)
}

/// One member of a template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    /// The array size of an array member, the bit of a BOOL.
    pub info: u16,
    pub ty: SymType,
    pub offset: u32,
}

/// A template's definition: its name and members.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    pub name: String,
    pub members: Vec<Member>,
}

impl Template {
    /// Parse a definition of `n` members.
    pub fn parse(def: &[u8], n: u16) -> Result<Template, CipError> {
        let mut r = Reader::new(def);
        let mut infos = Vec::with_capacity(usize::from(n));
        for _ in 0..n {
            infos.push((r.u16()?, SymType(r.u16()?), r.u32()?));
        }
        let mut names = r
            .rest()
            .split(|&b| b == 0)
            .map(|s| String::from_utf8_lossy(s));
        let head = names.next().ok_or(CipError::Short("template name"))?;
        let name = head.split(';').next().unwrap_or_default().to_owned();
        let mut members = Vec::with_capacity(infos.len());
        for (info, ty, offset) in infos {
            let m = names.next().ok_or(CipError::Short("member name"))?;
            members.push(Member {
                name: m.into_owned(),
                info,
                ty,
                offset,
            });
        }
        Ok(Template { name, members })
    }

    /// The definition as Read Template answers it (the simulator's side).
    pub fn encode(&self) -> Vec<u8> {
        let mut d = Vec::new();
        for m in &self.members {
            d.extend_from_slice(&m.info.to_le_bytes());
            d.extend_from_slice(&m.ty.0.to_le_bytes());
            d.extend_from_slice(&m.offset.to_le_bytes());
        }
        d.extend_from_slice(self.name.as_bytes());
        d.extend_from_slice(b";n\0");
        for m in &self.members {
            d.extend_from_slice(m.name.as_bytes());
            d.push(0);
        }
        d
    }

    /// The capacity of a STRING-like structure (`LEN` DINT + `DATA`
    /// SINT[n]), `None` for any other.
    pub fn string_capacity(&self) -> Option<u16> {
        let [len, data] = self.members.as_slice() else {
            return None;
        };
        let ok = len.name.eq_ignore_ascii_case("LEN")
            && len.ty.atomic() == Some(CipType::Dint)
            && len.offset == 0
            && data.name.eq_ignore_ascii_case("DATA")
            && data.ty.atomic() == Some(CipType::Sint)
            && data.ty.dims() == 1
            && data.offset == 4;
        ok.then_some(data.info)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_and_status_texts() {
        let b = encode_reply(READ_TAG, 0xFF, &[0x2105], &[1, 2]);
        let r = reply(&b).unwrap();
        assert_eq!(
            (r.service, r.status, r.ext.as_slice(), r.data),
            (READ_TAG, 0xFF, &[0x2105][..], &[1, 2][..])
        );
        assert!(r.error().unwrap().contains("number of elements beyond"));
        assert!(reply(&[READ_TAG, 0, 0, 0]).is_err());
        assert!(reply(&[0xCC, 0, 0, 2, 1]).is_err());
        assert_eq!(
            status_text(0x04, &[]),
            "CIP status 0x04: path segment error (no such tag or object)"
        );
    }

    #[test]
    fn multiple_service_packets_split_back() {
        let a = read_tag(&[0x91, 1, b'A', 0], 1).unwrap();
        let b = read_tag(&[0x91, 2, b'B', b'B'], 2).unwrap();
        let d = multiple(&[a.clone(), b.clone()]).unwrap();
        assert_eq!(&d[..6], &[2, 0, 6, 0, 14, 0]);
        let parts = split_multiple(&d).unwrap();
        assert_eq!(parts, vec![a.as_slice(), b.as_slice()]);
        let req = request(MULTIPLE_SERVICE, &router_path(), &d).unwrap();
        assert_eq!(req.len(), multiple_len([a.len(), b.len()].into_iter()));
    }

    #[test]
    fn forward_open_round_trips() {
        for large in [true, false] {
            let fo = ForwardOpen {
                large,
                t_o_id: 0x0102_0304,
                id: ConnSerial {
                    serial: 9,
                    vendor: VENDOR,
                    originator: 77,
                },
                multiplier: 3,
                rpi_us: 2_000_000,
                size: if large { 4002 } else { 504 },
                path: [vec![1, 0], router_path()].concat(),
            };
            let req = fo.request().unwrap();
            let svc = req[0];
            // service, path size, CM path (4 bytes), then the data
            let back = ForwardOpen::parse(svc, &req[6..]).unwrap();
            assert_eq!(back, fo);
        }
        let o = Opened {
            o_t_id: 5,
            t_o_id: 6,
            id: ConnSerial {
                serial: 1,
                vendor: 2,
                originator: 3,
            },
            o_t_api_us: 4,
        };
        assert_eq!(Opened::parse(&o.encode()).unwrap(), o);
        let us = unconnected_send(&[1, 2, 3], &[1, 0], 5).unwrap();
        let (m, route) = parse_unconnected_send(&us[6..]).unwrap();
        assert_eq!((m, route), (&[1, 2, 3][..], &[1, 0][..]));
    }

    #[test]
    fn symbols_types_and_templates() {
        let t = SymType::of_template(0x123, 1);
        assert_eq!(
            (t.is_struct(), t.dims(), t.template()),
            (true, 1, Some(0x123))
        );
        let b = SymType(0x05C1);
        assert_eq!((b.atomic(), b.bit()), (Some(CipType::Bool), 5));
        assert!(SymType(0x10C4).is_system());

        let s = Symbol {
            instance: 9,
            name: "Motor".into(),
            ty: t,
            dims: [4, 0, 0],
        };
        let mut d = Vec::new();
        encode_symbol(&s, &mut d);
        encode_symbol(&s, &mut d);
        assert_eq!(parse_symbols(&d).unwrap(), vec![s.clone(), s]);

        let tpl = Template {
            name: "STRING".into(),
            members: vec![
                Member {
                    name: "LEN".into(),
                    info: 0,
                    ty: SymType::of(CipType::Dint, 0),
                    offset: 0,
                },
                Member {
                    name: "DATA".into(),
                    info: 82,
                    ty: SymType::of(CipType::Sint, 1),
                    offset: 4,
                },
            ],
        };
        let back = Template::parse(&tpl.encode(), 2).unwrap();
        assert_eq!(back, tpl);
        assert_eq!(back.string_capacity(), Some(82));
        let info = TemplateInfo {
            def_words: 10,
            size: 88,
            members: 2,
            handle: 0x0FCE,
        };
        assert_eq!(TemplateInfo::parse(&info.encode()).unwrap(), info);
        assert_eq!(info.def_bytes(), 17);
    }
}
