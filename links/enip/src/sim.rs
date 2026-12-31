//! A Logix-like EtherNet/IP target for tests and demos (feature `sim`):
//! the encapsulation layer (RegisterSession, UnRegisterSession, NOP,
//! SendRRData, SendUnitData), the Connection Manager (Forward Open, Large
//! Forward Open, Forward Close, Unconnected Send with route checks), the
//! Message Router (Multiple Service Packet), the Logix tag services (Read
//! and Write Tag, their fragmented forms, Read-Modify-Write Tag), the
//! Identity object and other attributes, and the Symbol and Template
//! objects, over tags in controller and program scope with UDTs, STRINGs
//! and arrays. Switches make it refuse Large Forward Open or the Multiple
//! Service Packet, keep silent, or send a late reply first.

use crate::cip::{
    self, CipType, ConnSerial, ForwardOpen, Identity, Member, Opened, Reader, SymType, Symbol,
    Template, TemplateInfo,
};
use crate::encap::{self, Packet};
use crate::pccc::{self, FileType};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::{AbortHandle, JoinHandle};

/// The template id of the built-in STRING.
pub const STRING_TEMPLATE: u16 = 0x0E0E;
/// The bytes of a Logix STRING (LEN + 82 characters + pad).
pub const STRING_SIZE: u32 = 88;
/// The symbol type the controller lists a program with.
const PROGRAM_TYPE: u16 = 0x1068;
/// The budget of an unconnected request's reply.
const UNCONNECTED_BUDGET: usize = 504;

/// A tag's element type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimType {
    Atomic(CipType),
    /// A structure of the template with this id.
    Struct(u16),
}

/// A tag.
#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    pub instance: u32,
    pub name: String,
    pub ty: SimType,
    pub dims: Vec<u32>,
    pub data: Vec<u8>,
}

/// A template.
#[derive(Debug, Clone, PartialEq)]
pub struct SimTemplate {
    pub handle: u16,
    pub size: u32,
    pub def: Template,
}

/// What the target saw.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Counters {
    pub sessions: u64,
    pub requests: u64,
    pub multiple: u64,
    pub fragmented_reads: u64,
    pub fragmented_writes: u64,
    pub writes: u64,
    pub rmw: u64,
    pub forward_opens: u64,
    pub large_refused: u64,
    pub forward_closes: u64,
    pub unconnected_sends: u64,
    pub symbol_lists: u64,
    /// Read Tag services by the tag's (lower-case) name.
    pub reads: BTreeMap<String, u64>,
    /// PCCC commands by function code.
    pub pccc: BTreeMap<u8, u64>,
}

/// A reply that answers no request of the connection it comes on: its
/// sequence count is the current one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stray {
    /// On the id of a connection closed before.
    Connection,
    /// Of another service.
    Service,
}

#[derive(Debug, Clone)]
struct SimConn {
    id: ConnSerial,
    t_o_id: u32,
    size: u16,
}

/// The controller.
#[derive(Debug)]
pub struct Plc {
    /// Controller-scope tags by lower-case name.
    pub tags: BTreeMap<String, Tag>,
    /// Program-scope tags by program name, then lower-case name.
    pub programs: BTreeMap<String, BTreeMap<String, Tag>>,
    pub templates: BTreeMap<u16, SimTemplate>,
    /// Other attributes: (class, instance, attribute) → bytes, settable.
    pub attrs: BTreeMap<(u16, u16, u16), (Vec<u8>, bool)>,
    pub identity: Identity,
    /// Backplane slots a route `1,<slot>` may name.
    pub slots: Vec<u8>,
    pub large_forward_open: bool,
    pub multiple_service: bool,
    pub max_connection: u16,
    /// Symbols per page of a symbol list.
    pub page: usize,
    /// Read requests, answer nothing.
    pub silent: bool,
    /// Answer a request with replies to an earlier one, without end, and
    /// never with its own.
    pub flood: bool,
    /// Send a reply to an earlier request before the next reply.
    pub late_next: bool,
    /// Send this before the next connected reply, its value changed.
    pub stray_next: Option<Stray>,
    /// The definition size (32-bit words) every template claims, when not
    /// its own.
    pub claimed_words: Option<u32>,
    /// PCCC data files by number: their type and bytes.
    pub files: BTreeMap<u16, (FileType, Vec<u8>)>,
    /// Answer every PCCC command with this STS (0x70: program mode).
    pub pccc_status: Option<u8>,
    pub c: Counters,
    program_symbols: Vec<(u32, String)>,
    next_instance: u32,
    next_conn: u32,
    next_session: u32,
    conns: BTreeMap<u32, SimConn>,
}

pub type Device = Arc<Mutex<Plc>>;

fn lock(d: &Device) -> MutexGuard<'_, Plc> {
    d.lock().unwrap_or_else(|p| p.into_inner())
}

/// The status of a refused request: general and extended.
type Refusal = (u8, Vec<u16>);

fn refuse(status: u8) -> Refusal {
    (status, Vec::new())
}

fn refuse_ext(status: u8, ext: u16) -> Refusal {
    (status, vec![ext])
}

impl Default for Plc {
    fn default() -> Plc {
        let mut p = Plc {
            tags: BTreeMap::new(),
            programs: BTreeMap::new(),
            templates: BTreeMap::new(),
            attrs: BTreeMap::new(),
            identity: Identity {
                vendor: 1,
                device_type: 14,
                product_code: 166,
                revision: (33, 11),
                status: 0x3160,
                serial: 0xC0FF_EE01,
                product_name: "1756-L83E/B WYRM sim".into(),
            },
            slots: vec![0],
            large_forward_open: true,
            multiple_service: true,
            max_connection: 4002,
            page: 20,
            silent: false,
            flood: false,
            late_next: false,
            stray_next: None,
            claimed_words: None,
            files: BTreeMap::new(),
            pccc_status: None,
            c: Counters::default(),
            program_symbols: Vec::new(),
            next_instance: 1,
            next_conn: 1,
            next_session: 0x1000,
            conns: BTreeMap::new(),
        };
        p.add_template(
            STRING_TEMPLATE,
            "STRING",
            vec![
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
            STRING_SIZE,
        );
        let string_template = STRING_TEMPLATE;
        if let Some(t) = p.templates.get_mut(&string_template) {
            t.handle = crate::value::STRING_HANDLE;
        }
        let id = p.identity.clone();
        p.attrs
            .insert((1, 1, 1), (id.vendor.to_le_bytes().to_vec(), false));
        p.attrs
            .insert((1, 1, 5), (id.status.to_le_bytes().to_vec(), false));
        let name = id.product_name.as_bytes();
        let mut ss = vec![u8::try_from(name.len()).unwrap_or(0)];
        ss.extend_from_slice(name);
        p.attrs.insert((1, 1, 7), (ss, false));
        p
    }
}

impl Plc {
    /// The bytes of one element of `ty`.
    pub fn elem_size(&self, ty: SimType) -> usize {
        match ty {
            SimType::Atomic(t) => t.size().unwrap_or(1),
            SimType::Struct(id) => self
                .templates
                .get(&id)
                .map_or(0, |t| usize::try_from(t.size).unwrap_or(0)),
        }
    }

    /// Add a template; its handle is made from its id.
    pub fn add_template(&mut self, id: u16, name: &str, members: Vec<Member>, size: u32) {
        self.templates.insert(
            id,
            SimTemplate {
                handle: id.rotate_left(5) ^ 0x5A5A,
                size,
                def: Template {
                    name: name.into(),
                    members,
                },
            },
        );
    }

    /// Add a program scope.
    pub fn add_program(&mut self, name: &str) {
        let i = self.next_instance;
        self.next_instance += 1;
        self.program_symbols.push((i, format!("Program:{name}")));
        self.programs.entry(name.to_owned()).or_default();
    }

    /// Add a tag of `ty` with `dims` (empty: one element), zeros.
    pub fn add(&mut self, program: Option<&str>, name: &str, ty: SimType, dims: &[u32]) {
        let n: u32 = dims.iter().product::<u32>().max(1);
        let size = self.elem_size(ty) * usize::try_from(n).unwrap_or(0);
        let tag = Tag {
            instance: self.next_instance,
            name: name.into(),
            ty,
            dims: dims.to_vec(),
            data: vec![0; size],
        };
        self.next_instance += 1;
        let scope = match program {
            Some(p) => self.programs.entry(p.to_owned()).or_default(),
            None => &mut self.tags,
        };
        scope.insert(name.to_lowercase(), tag);
    }

    /// Add a STRING tag holding `text`.
    pub fn add_string(&mut self, program: Option<&str>, name: &str, text: &str) {
        self.add(program, name, SimType::Struct(STRING_TEMPLATE), &[]);
        if let Some(t) = self.tag_mut(program, name) {
            put_string(&mut t.data, text);
        }
    }

    pub fn tag_mut(&mut self, program: Option<&str>, name: &str) -> Option<&mut Tag> {
        let key = name.to_lowercase();
        match program {
            Some(p) => self.programs.get_mut(p)?.get_mut(&key),
            None => self.tags.get_mut(&key),
        }
    }

    pub fn tag(&self, program: Option<&str>, name: &str) -> Option<&Tag> {
        let key = name.to_lowercase();
        match program {
            Some(p) => self.programs.get(p)?.get(&key),
            None => self.tags.get(&key),
        }
    }

    /// Add a PCCC data file of `elements` elements, zeros.
    pub fn add_file(&mut self, file: u16, t: FileType, elements: usize) {
        self.files
            .insert(file, (t, vec![0; elements * t.element_size()]));
    }

    /// The bytes of a PCCC data file.
    pub fn file_mut(&mut self, file: u16) -> Option<&mut Vec<u8>> {
        self.files.get_mut(&file).map(|(_, b)| b)
    }

    /// Execute PCCC: the data of its CIP reply.
    fn execute_pccc(&mut self, body: &[u8]) -> Vec<u8> {
        let id = usize::from(body.first().copied().unwrap_or(0));
        let tns = body
            .get(id + 2..id + 4)
            .and_then(|b| b.try_into().ok())
            .map_or(0, u16::from_le_bytes);
        let fail = |sts: u8, ext: Option<u8>| pccc::encode_reply(tns, sts, ext, &[]);
        if let Some(sts) = self.pccc_status {
            return fail(sts, None);
        }
        let types = |f: u16| self.files.get(&f).map(|(t, _)| *t);
        let req = match pccc::Request::parse(body, types) {
            Ok(r) => r,
            Err(pccc::PcccError::Status(_)) => return fail(pccc::EXTENDED, Some(0x06)),
            Err(_) => return fail(0x10, None),
        };
        *self.c.pccc.entry(req.fnc).or_default() += 1;
        let Some(at) = req.at else {
            return fail(0x10, None);
        };
        let Some((t, bytes)) = self.files.get_mut(&at.file) else {
            return fail(pccc::EXTENDED, Some(0x06));
        };
        if *t != at.file_type {
            return fail(pccc::EXTENDED, Some(0x11));
        }
        let off = usize::from(at.element) * t.element_size() + usize::from(at.sub) * 2;
        let n = match req.fnc {
            pccc::SLC_MASKED_WRITE | pccc::PLC5_RMW => req.data.len() / 2,
            pccc::SLC_WRITE | pccc::PLC5_WRITE => req.data.len(),
            _ => req.size,
        };
        let Some(dst) = bytes.get_mut(off..off + n) else {
            return fail(pccc::EXTENDED, Some(0x07));
        };
        match req.fnc {
            pccc::SLC_READ | pccc::PLC5_READ => {
                return pccc::encode_reply(tns, 0, None, dst);
            }
            pccc::SLC_WRITE | pccc::PLC5_WRITE => {
                if req.fnc == pccc::SLC_WRITE && req.size != n {
                    return fail(0x10, None);
                }
                dst.copy_from_slice(&req.data);
            }
            pccc::SLC_MASKED_WRITE => {
                let (mask, val) = req.data.split_at(n);
                for ((d, m), v) in dst.iter_mut().zip(mask).zip(val) {
                    *d = (*d & !m) | (v & m);
                }
            }
            pccc::PLC5_RMW => {
                let (and, or) = req.data.split_at(n);
                for ((d, a), o) in dst.iter_mut().zip(and).zip(or) {
                    *d = (*d & a) | o;
                }
            }
            _ => return fail(0x10, None),
        }
        pccc::encode_reply(tns, 0, None, &[])
    }

    /// Open class 3 connections.
    pub fn connections(&self) -> usize {
        self.conns.len()
    }

    fn route_ok(&self, route: &[u8]) -> bool {
        match route {
            [] => true,
            [1, slot] => self.slots.contains(slot),
            _ => false,
        }
    }
}

/// Write a STRING's `LEN` and characters into `data`.
pub fn put_string(data: &mut [u8], text: &str) {
    let room = data.len().saturating_sub(4);
    let bytes = text.as_bytes();
    let n = bytes.len().min(room);
    let len = i32::try_from(n).unwrap_or(0);
    if let Some(l) = data.get_mut(..4) {
        l.copy_from_slice(&len.to_le_bytes());
    }
    if let Some(d) = data.get_mut(4..4 + n) {
        d.copy_from_slice(bytes.get(..n).unwrap_or_default());
    }
}

// ---------------------------------------------------------------------------
// Paths

#[derive(Debug, Clone, PartialEq, Eq)]
enum Seg {
    Sym(String),
    Elem(u32),
    Class(u16),
    Inst(u32),
    Attr(u16),
}

fn segments(path: &[u8]) -> Option<Vec<Seg>> {
    let mut r = Reader::new(path);
    let mut out = Vec::new();
    while r.left() > 0 {
        let kind = r.u8().ok()?;
        let seg = match kind {
            0x91 => {
                let n = usize::from(r.u8().ok()?);
                let s = String::from_utf8_lossy(r.bytes(n).ok()?).into_owned();
                if !n.is_multiple_of(2) {
                    r.skip(1).ok()?;
                }
                Seg::Sym(s)
            }
            0x28 => Seg::Elem(r.u8().ok()?.into()),
            0x29 => {
                r.skip(1).ok()?;
                Seg::Elem(r.u16().ok()?.into())
            }
            0x2A => {
                r.skip(1).ok()?;
                Seg::Elem(r.u32().ok()?)
            }
            0x20 => Seg::Class(r.u8().ok()?.into()),
            0x21 => {
                r.skip(1).ok()?;
                Seg::Class(r.u16().ok()?)
            }
            0x24 => Seg::Inst(r.u8().ok()?.into()),
            0x25 => {
                r.skip(1).ok()?;
                Seg::Inst(r.u16().ok()?.into())
            }
            0x30 => Seg::Attr(r.u8().ok()?.into()),
            0x31 => {
                r.skip(1).ok()?;
                Seg::Attr(r.u16().ok()?)
            }
            _ => return None,
        };
        out.push(seg);
    }
    Some(out)
}

/// Where a tag path points.
#[derive(Debug, Clone, PartialEq, Eq)]
struct View {
    program: Option<String>,
    name: String,
    offset: usize,
    ty: SimType,
    /// Elements from `offset` to the end of the array (or 1).
    avail: usize,
    /// A BOOL member: the bit of its host byte at `offset`.
    bit: Option<u8>,
}

impl Plc {
    fn resolve(&self, segs: &[Seg]) -> Result<View, Refusal> {
        let mut it = segs.iter().peekable();
        let Some(Seg::Sym(first)) = it.next() else {
            return Err(refuse(cip::PATH_SEGMENT));
        };
        let (program, name) = match first.strip_prefix("Program:") {
            Some(p) => {
                let Some(Seg::Sym(n)) = it.next() else {
                    return Err(refuse(cip::PATH_SEGMENT));
                };
                (Some(p.to_owned()), n.clone())
            }
            None => (None, first.clone()),
        };
        let tag = self
            .tag(program.as_deref(), &name)
            .ok_or_else(|| refuse(cip::PATH_SEGMENT))?;
        let mut v = View {
            program,
            name,
            offset: 0,
            ty: tag.ty,
            avail: usize::try_from(tag.dims.iter().product::<u32>().max(1)).unwrap_or(1),
            bit: None,
        };
        // the tag's dimensions, then those of an array member
        let mut dims: Vec<u32> = tag.dims.clone();
        loop {
            let mut index = Vec::new();
            while let Some(Seg::Elem(i)) = it.peek() {
                index.push(*i);
                it.next();
            }
            if !index.is_empty() {
                if index.len() != dims.len() {
                    return Err(refuse(cip::PATH_SEGMENT));
                }
                let mut linear: usize = 0;
                for (k, (&i, &d)) in index.iter().zip(&dims).enumerate() {
                    if i >= d {
                        return Err(refuse_ext(0xFF, 0x2105));
                    }
                    let rest: u32 = dims.get(k + 1..).map_or(1, |r| r.iter().product());
                    linear += usize::try_from(i * rest).unwrap_or(usize::MAX);
                }
                v.offset += linear * self.elem_size(v.ty);
                v.avail = v.avail.saturating_sub(linear);
                dims.clear();
            }
            let Some(seg) = it.next() else {
                return Ok(v);
            };
            let Seg::Sym(member) = seg else {
                return Err(refuse(cip::PATH_SEGMENT));
            };
            let SimType::Struct(tid) = v.ty else {
                return Err(refuse(cip::PATH_SEGMENT));
            };
            let t = self
                .templates
                .get(&tid)
                .ok_or_else(|| refuse(cip::PATH_SEGMENT))?;
            let m = t
                .def
                .members
                .iter()
                .find(|m| m.name.eq_ignore_ascii_case(member))
                .ok_or_else(|| refuse(cip::PATH_SEGMENT))?;
            v.offset += usize::try_from(m.offset).unwrap_or(0);
            v.ty = match (m.ty.atomic(), m.ty.template()) {
                (Some(a), _) => SimType::Atomic(a),
                (None, Some(id)) => SimType::Struct(id),
                (None, None) => return Err(refuse(cip::PATH_SEGMENT)),
            };
            if m.ty.dims() > 0 {
                dims = vec![u32::from(m.info)];
                v.avail = usize::from(m.info);
            } else {
                v.avail = 1;
                if v.ty == SimType::Atomic(CipType::Bool) {
                    v.bit = Some(u8::try_from(m.info).unwrap_or(0));
                }
            }
        }
    }

    fn data(&self, v: &View) -> Option<&[u8]> {
        self.tag(v.program.as_deref(), &v.name)
            .map(|t| t.data.as_slice())
    }

    fn data_mut(&mut self, v: &View) -> Option<&mut Vec<u8>> {
        self.tag_mut(v.program.as_deref(), &v.name)
            .map(|t| &mut t.data)
    }

    fn type_bytes(&self, ty: SimType) -> Vec<u8> {
        let mut out = Vec::new();
        match ty {
            SimType::Atomic(t) => cip::TagType::Atomic(t).encode(&mut out),
            SimType::Struct(id) => {
                let h = self.templates.get(&id).map_or(0, |t| t.handle);
                cip::TagType::Struct(h).encode(&mut out);
            }
        }
        out
    }

    /// `count` elements at the view, as a reply's data bytes.
    fn read_bytes(&self, v: &View, count: usize) -> Result<Vec<u8>, Refusal> {
        if count == 0 || count > v.avail {
            return Err(refuse_ext(0xFF, 0x2105));
        }
        let data = self.data(v).ok_or_else(|| refuse(cip::PATH_SEGMENT))?;
        if let Some(bit) = v.bit {
            let host = data.get(v.offset).copied().unwrap_or(0);
            return Ok(vec![if host >> bit & 1 == 1 { 0xFF } else { 0 }]);
        }
        let n = count * self.elem_size(v.ty);
        data.get(v.offset..v.offset + n)
            .map(<[u8]>::to_vec)
            .ok_or_else(|| refuse_ext(0xFF, 0x2105))
    }

    fn check_type(&self, v: &View, r: &mut Reader<'_>) -> Result<(), Refusal> {
        let code = r.u16().map_err(|_short| refuse(0x13))?;
        let want = self.type_bytes(v.ty);
        let mut got = code.to_le_bytes().to_vec();
        if code == cip::STRUCT {
            got.extend_from_slice(&r.u16().map_err(|_short| refuse(0x13))?.to_le_bytes());
        }
        if got != want {
            return Err(refuse_ext(0xFF, 0x2107));
        }
        Ok(())
    }

    fn write_at(&mut self, v: &View, from: usize, bytes: &[u8]) -> Result<(), Refusal> {
        let bit = v.bit;
        let at = v.offset + from;
        let data = self.data_mut(v).ok_or_else(|| refuse(cip::PATH_SEGMENT))?;
        if let Some(bit) = bit {
            let on = bytes.first().copied().unwrap_or(0) != 0;
            let host = data.get_mut(at).ok_or_else(|| refuse_ext(0xFF, 0x2105))?;
            if on {
                *host |= 1 << bit;
            } else {
                *host &= !(1 << bit);
            }
            return Ok(());
        }
        let dst = data
            .get_mut(at..at + bytes.len())
            .ok_or_else(|| refuse_ext(0xFF, 0x2105))?;
        dst.copy_from_slice(bytes);
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Requests

    /// One CIP request → its reply, the reply at most `room` bytes.
    fn request(&mut self, req: &[u8], room: usize) -> Vec<u8> {
        self.c.requests += 1;
        let parsed = (|| {
            let mut r = Reader::new(req);
            let service = r.u8().ok()?;
            let words = usize::from(r.u8().ok()?);
            let path = r.bytes(words * 2).ok()?;
            Some((service, path, r.rest()))
        })();
        let Some((service, path, data)) = parsed else {
            return cip::encode_reply(0, 0x13, &[], &[]);
        };
        match self.service(service, path, data, room) {
            Ok(d) => cip::encode_reply(service, cip::OK, &[], &d),
            Err((status, ext, d)) => cip::encode_reply(service, status, &ext, &d),
        }
    }

    fn service(
        &mut self,
        service: u8,
        path: &[u8],
        data: &[u8],
        room: usize,
    ) -> Result<Vec<u8>, (u8, Vec<u16>, Vec<u8>)> {
        let plain = |(s, e): Refusal| (s, e, Vec::new());
        let segs = segments(path).ok_or((cip::PATH_SEGMENT, Vec::new(), Vec::new()))?;
        match segs.as_slice() {
            [Seg::Class(2), Seg::Inst(1)] if service == cip::MULTIPLE_SERVICE => {
                self.multiple(data, room)
            }
            [Seg::Class(6), Seg::Inst(1)] => self.connection_manager(service, data),
            [Seg::Class(0x67), Seg::Inst(1)] if service == pccc::EXECUTE_PCCC => {
                Ok(self.execute_pccc(data))
            }
            [Seg::Class(1), Seg::Inst(1)] if service == cip::GET_ATTRIBUTE_ALL => {
                Ok(self.identity.encode())
            }
            [Seg::Class(0x6B), Seg::Inst(i)] if service == cip::GET_INSTANCE_ATTRIBUTE_LIST => self
                .symbols(None, *i, room)
                .map_err(|(s, d)| (s, Vec::new(), d)),
            [Seg::Sym(p), Seg::Class(0x6B), Seg::Inst(i)]
                if service == cip::GET_INSTANCE_ATTRIBUTE_LIST =>
            {
                let name = p.strip_prefix("Program:").unwrap_or(p).to_owned();
                self.symbols(Some(&name), *i, room)
                    .map_err(|(s, d)| (s, Vec::new(), d))
            }
            [Seg::Class(0x6C), Seg::Inst(i)] => {
                let id = u16::try_from(*i).map_err(|_big| plain(refuse(0x05)))?;
                self.template(service, id, data).map_err(plain)
            }
            [Seg::Class(c), Seg::Inst(i), Seg::Attr(a)] => {
                let i = u16::try_from(*i).map_err(|_big| plain(refuse(0x05)))?;
                self.attribute(service, (*c, i, *a), data).map_err(plain)
            }
            [Seg::Sym(_), ..] => self.tag_service(service, &segs, data, room),
            _ => Err(plain(refuse(0x05))),
        }
    }

    fn multiple(&mut self, data: &[u8], room: usize) -> Result<Vec<u8>, (u8, Vec<u16>, Vec<u8>)> {
        if !self.multiple_service {
            return Err((cip::NOT_SUPPORTED, Vec::new(), Vec::new()));
        }
        self.c.multiple += 1;
        let parts: Vec<Vec<u8>> = cip::split_multiple(data)
            .map_err(|_bad| (0x13, Vec::new(), Vec::new()))?
            .into_iter()
            .map(<[u8]>::to_vec)
            .collect();
        let mut left = room.saturating_sub(4 + 2 + 2 * parts.len());
        let mut replies = Vec::with_capacity(parts.len());
        for p in &parts {
            let mut rep = self.request(p, left);
            if rep.len() > left {
                // does not fit the packet: partial, no data
                let service = p.first().copied().unwrap_or(0);
                rep = cip::encode_reply(service, cip::PARTIAL, &[], &[]);
            }
            left = left.saturating_sub(rep.len());
            replies.push(rep);
        }
        let failed = replies.iter().any(|r| r.get(2).copied() != Some(cip::OK));
        let body = cip::multiple(&replies).map_err(|_bad| (0x11, Vec::new(), Vec::new()))?;
        if failed {
            Err((cip::EMBEDDED, Vec::new(), body))
        } else {
            Ok(body)
        }
    }

    fn symbols(
        &mut self,
        program: Option<&str>,
        from: u32,
        room: usize,
    ) -> Result<Vec<u8>, (u8, Vec<u8>)> {
        self.c.symbol_lists += 1;
        let mut list: Vec<Symbol> = Vec::new();
        let scope = match program {
            Some(p) => self
                .programs
                .get(p)
                .ok_or((cip::PATH_SEGMENT, Vec::new()))?,
            None => &self.tags,
        };
        for t in scope.values() {
            let dims = u8::try_from(t.dims.len()).unwrap_or(0);
            let ty = match t.ty {
                SimType::Atomic(a) => SymType::of(a, dims),
                SimType::Struct(id) => SymType::of_template(id, dims),
            };
            let mut d = [0u32; 3];
            for (k, v) in t.dims.iter().take(3).enumerate() {
                d[k] = *v;
            }
            list.push(Symbol {
                instance: t.instance,
                name: t.name.clone(),
                ty,
                dims: d,
            });
        }
        if program.is_none() {
            for (i, name) in &self.program_symbols {
                list.push(Symbol {
                    instance: *i,
                    name: name.clone(),
                    ty: SymType(PROGRAM_TYPE),
                    dims: [0; 3],
                });
            }
        }
        list.sort_by_key(|s| s.instance);
        list.retain(|s| s.instance >= from);
        let mut out = Vec::new();
        for (n, s) in list.iter().enumerate() {
            let mut one = Vec::new();
            cip::encode_symbol(s, &mut one);
            if n >= self.page || out.len() + one.len() + 4 > room {
                return Err((cip::PARTIAL, out));
            }
            out.extend(one);
        }
        Ok(out)
    }

    fn template(&mut self, service: u8, id: u16, data: &[u8]) -> Result<Vec<u8>, Refusal> {
        let t = self.templates.get(&id).ok_or_else(|| refuse(0x05))?;
        let def = t.def.encode();
        match service {
            cip::GET_ATTRIBUTE_LIST => {
                let words = u32::try_from((def.len() + 23).div_ceil(4)).unwrap_or(0);
                Ok(TemplateInfo {
                    def_words: self.claimed_words.unwrap_or(words),
                    size: t.size,
                    members: u16::try_from(t.def.members.len()).unwrap_or(0),
                    handle: t.handle,
                }
                .encode())
            }
            cip::READ_TEMPLATE => {
                let mut r = Reader::new(data);
                let offset = usize::try_from(r.u32().map_err(|_short| refuse(0x13))?).unwrap_or(0);
                let len = usize::from(r.u16().map_err(|_short| refuse(0x13))?);
                let end = (offset + len).min(def.len());
                Ok(def.get(offset.min(end)..end).unwrap_or_default().to_vec())
            }
            _ => Err(refuse(cip::NOT_SUPPORTED)),
        }
    }

    fn attribute(
        &mut self,
        service: u8,
        at: (u16, u16, u16),
        data: &[u8],
    ) -> Result<Vec<u8>, Refusal> {
        let (value, settable) = self.attrs.get_mut(&at).ok_or_else(|| refuse(0x14))?;
        match service {
            cip::GET_ATTRIBUTE_SINGLE => Ok(value.clone()),
            cip::SET_ATTRIBUTE_SINGLE => {
                if !*settable {
                    return Err(refuse(0x0E));
                }
                if data.len() < value.len() {
                    return Err(refuse(0x13));
                }
                if data.len() > value.len() {
                    return Err(refuse(0x15));
                }
                value.copy_from_slice(data);
                Ok(Vec::new())
            }
            _ => Err(refuse(cip::NOT_SUPPORTED)),
        }
    }

    fn tag_service(
        &mut self,
        service: u8,
        segs: &[Seg],
        data: &[u8],
        room: usize,
    ) -> Result<Vec<u8>, (u8, Vec<u16>, Vec<u8>)> {
        let plain = |(s, e): Refusal| (s, e, Vec::new());
        let v = self.resolve(segs).map_err(plain)?;
        let esize = if v.bit.is_some() {
            1
        } else {
            self.elem_size(v.ty)
        };
        let ty = self.type_bytes(v.ty);
        let mut r = Reader::new(data);
        match service {
            cip::READ_TAG => {
                *self.c.reads.entry(v.name.to_lowercase()).or_default() += 1;
                let count = usize::from(r.u16().map_err(|_short| plain(refuse(0x13)))?);
                let bytes = self.read_bytes(&v, count).map_err(plain)?;
                let mut out = ty;
                if 4 + out.len() + bytes.len() > room {
                    let fit = room.saturating_sub(4 + out.len()) / esize.max(1) * esize;
                    out.extend_from_slice(bytes.get(..fit).unwrap_or_default());
                    return Err((cip::PARTIAL, Vec::new(), out));
                }
                out.extend(bytes);
                Ok(out)
            }
            cip::READ_TAG_FRAGMENTED => {
                self.c.fragmented_reads += 1;
                let count = usize::from(r.u16().map_err(|_short| plain(refuse(0x13)))?);
                let from = usize::try_from(r.u32().map_err(|_short| plain(refuse(0x13)))?)
                    .unwrap_or(usize::MAX);
                let bytes = self.read_bytes(&v, count).map_err(plain)?;
                if from > bytes.len() {
                    return Err(plain(refuse_ext(0xFF, 0x2104)));
                }
                let fit = (room.saturating_sub(4 + ty.len()) / esize.max(1) * esize).max(esize);
                let end = (from + fit).min(bytes.len());
                let mut out = ty;
                out.extend_from_slice(bytes.get(from..end).unwrap_or_default());
                if end < bytes.len() {
                    Err((cip::PARTIAL, Vec::new(), out))
                } else {
                    Ok(out)
                }
            }
            cip::WRITE_TAG | cip::WRITE_TAG_FRAGMENTED => {
                self.check_type(&v, &mut r).map_err(plain)?;
                let count = usize::from(r.u16().map_err(|_short| plain(refuse(0x13)))?);
                if count == 0 || count > v.avail {
                    return Err(plain(refuse_ext(0xFF, 0x2105)));
                }
                let total = count * esize;
                let from = if service == cip::WRITE_TAG_FRAGMENTED {
                    self.c.fragmented_writes += 1;
                    usize::try_from(r.u32().map_err(|_short| plain(refuse(0x13)))?)
                        .unwrap_or(usize::MAX)
                } else {
                    0
                };
                let bytes = r.rest();
                if service == cip::WRITE_TAG && bytes.len() < total {
                    return Err(plain(refuse(0x13)));
                }
                if from + bytes.len() > total {
                    return Err(plain(refuse(0x15)));
                }
                self.c.writes += 1;
                self.write_at(&v, from, bytes).map_err(plain)?;
                Ok(Vec::new())
            }
            cip::RMW_TAG => {
                self.c.rmw += 1;
                let size = usize::from(r.u16().map_err(|_short| plain(refuse(0x13)))?);
                let integer = matches!(
                    v.ty,
                    SimType::Atomic(
                        CipType::Sint
                            | CipType::Int
                            | CipType::Dint
                            | CipType::Lint
                            | CipType::Usint
                            | CipType::Uint
                            | CipType::Udint
                            | CipType::Ulint
                            | CipType::Dword
                    )
                );
                if !integer || v.bit.is_some() || size != esize {
                    return Err(plain(refuse_ext(0xFF, 0x2107)));
                }
                let or = r
                    .bytes(size)
                    .map_err(|_short| plain(refuse(0x13)))?
                    .to_vec();
                let and = r
                    .bytes(size)
                    .map_err(|_short| plain(refuse(0x13)))?
                    .to_vec();
                let mut cur = self.read_bytes(&v, 1).map_err(plain)?;
                for ((c, o), a) in cur.iter_mut().zip(&or).zip(&and) {
                    *c = (*c | o) & a;
                }
                self.write_at(&v, 0, &cur).map_err(plain)?;
                Ok(Vec::new())
            }
            _ => Err(plain(refuse(cip::NOT_SUPPORTED))),
        }
    }

    fn connection_manager(
        &mut self,
        service: u8,
        data: &[u8],
    ) -> Result<Vec<u8>, (u8, Vec<u16>, Vec<u8>)> {
        let plain = |(s, e): Refusal| (s, e, Vec::new());
        match service {
            cip::FORWARD_OPEN | cip::LARGE_FORWARD_OPEN => {
                self.c.forward_opens += 1;
                let large = service == cip::LARGE_FORWARD_OPEN;
                if large && !self.large_forward_open {
                    self.c.large_refused += 1;
                    return Err(plain(refuse(cip::NOT_SUPPORTED)));
                }
                let fo = ForwardOpen::parse(service, data).map_err(|_bad| plain(refuse(0x13)))?;
                let router = cip::router_path();
                let route = fo
                    .path
                    .strip_suffix(router.as_slice())
                    .ok_or_else(|| plain(refuse_ext(cip::CONNECTION_FAILURE, 0x0315)))?;
                if !self.route_ok(route) {
                    return Err(plain(refuse_ext(cip::CONNECTION_FAILURE, 0x0312)));
                }
                if fo.size > self.max_connection {
                    return Err(plain(refuse_ext(cip::CONNECTION_FAILURE, 0x0109)));
                }
                let o_t_id = 0x4000_0000 | self.next_conn;
                self.next_conn += 1;
                self.conns.insert(
                    o_t_id,
                    SimConn {
                        id: fo.id,
                        t_o_id: fo.t_o_id,
                        size: fo.size,
                    },
                );
                Ok(Opened {
                    o_t_id,
                    t_o_id: fo.t_o_id,
                    id: fo.id,
                    o_t_api_us: fo.rpi_us,
                }
                .encode())
            }
            cip::FORWARD_CLOSE => {
                self.c.forward_closes += 1;
                let id = cip::parse_forward_close(data).map_err(|_bad| plain(refuse(0x13)))?;
                let before = self.conns.len();
                self.conns.retain(|_, c| c.id != id);
                if self.conns.len() == before {
                    return Err(plain(refuse_ext(cip::CONNECTION_FAILURE, 0x0107)));
                }
                let mut d = Vec::new();
                d.extend_from_slice(&id.serial.to_le_bytes());
                d.extend_from_slice(&id.vendor.to_le_bytes());
                d.extend_from_slice(&id.originator.to_le_bytes());
                d.extend_from_slice(&[0, 0]);
                Ok(d)
            }
            cip::UNCONNECTED_SEND => {
                self.c.unconnected_sends += 1;
                let (msg, route) =
                    cip::parse_unconnected_send(data).map_err(|_bad| plain(refuse(0x13)))?;
                if !self.route_ok(route) {
                    return Err(plain(refuse_ext(cip::CONNECTION_FAILURE, 0x0312)));
                }
                let msg = msg.to_vec();
                // the embedded reply is the reply
                Err((u8::MAX, Vec::new(), self.request(&msg, UNCONNECTED_BUDGET)))
            }
            _ => Err(plain(refuse(cip::NOT_SUPPORTED))),
        }
    }

    /// An unconnected CIP request (SendRRData) → its reply.
    fn unconnected(&mut self, req: &[u8]) -> Vec<u8> {
        // an Unconnected Send answers with the embedded reply itself
        let words = usize::from(req.get(1).copied().unwrap_or(0));
        let us = segments(req.get(2..2 + words * 2).unwrap_or_default());
        let is_us = req.first() == Some(&cip::UNCONNECTED_SEND)
            && us.is_some_and(|s| s == [Seg::Class(6), Seg::Inst(1)]);
        if is_us {
            let data = req.get(2 + words * 2..).unwrap_or_default();
            return match self.connection_manager(cip::UNCONNECTED_SEND, data) {
                Err((u8::MAX, _, embedded)) => embedded,
                Err((s, e, d)) => cip::encode_reply(cip::UNCONNECTED_SEND, s, &e, &d),
                Ok(d) => cip::encode_reply(cip::UNCONNECTED_SEND, cip::OK, &[], &d),
            };
        }
        self.request(req, UNCONNECTED_BUDGET)
    }
}

// ---------------------------------------------------------------------------
// The server

/// A running simulator.
pub struct Sim {
    listener: JoinHandle<()>,
    conns: Arc<Mutex<Vec<AbortHandle>>>,
}

impl Sim {
    /// Stop listening and close every session (the target goes away).
    pub fn stop(&self) {
        self.listener.abort();
        for c in self
            .conns
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .drain(..)
        {
            c.abort();
        }
    }
}

impl Drop for Sim {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Listen on `addr` (`127.0.0.1:0` for a free port) with a new controller.
pub async fn spawn(addr: &str) -> std::io::Result<(SocketAddr, Device, Sim)> {
    let device = Device::default();
    let (a, s) = spawn_with(addr, device.clone()).await?;
    Ok((a, device, s))
}

/// Listen on `addr` serving `device` (to bring a stopped target back).
pub async fn spawn_with(addr: &str, device: Device) -> std::io::Result<(SocketAddr, Sim)> {
    let listener = TcpListener::bind(addr).await?;
    let local = listener.local_addr()?;
    let conns: Arc<Mutex<Vec<AbortHandle>>> = Arc::default();
    let cs = conns.clone();
    let task = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            if let Err(e) = stream.set_nodelay(true) {
                tracing::debug!("sim nodelay: {e}");
            }
            let h = tokio::spawn(serve(stream, device.clone()));
            let mut cs = cs.lock().unwrap_or_else(|p| p.into_inner());
            cs.retain(|h| !h.is_finished());
            cs.push(h.abort_handle());
        }
    });
    Ok((
        local,
        Sim {
            listener: task,
            conns,
        },
    ))
}

async fn read_packet(s: &mut TcpStream, buf: &mut Vec<u8>) -> Option<Packet> {
    loop {
        if let Ok(Some((p, used))) = Packet::take(buf) {
            buf.drain(..used);
            return Some(p);
        }
        let n = s.read_buf(buf).await.ok()?;
        if n == 0 {
            return None;
        }
    }
}

/// The replies to one packet (none when silent).
fn answer(plc: &mut Plc, p: &Packet, session: &mut u32) -> Option<Vec<Packet>> {
    let handle = *session;
    let reply = |data: Vec<u8>, status: u32| Packet {
        command: p.command,
        session: handle,
        status,
        context: p.context,
        data,
    };
    match p.command {
        encap::REGISTER_SESSION => {
            plc.c.sessions += 1;
            plc.next_session += 1;
            *session = plc.next_session;
            Some(vec![Packet {
                session: plc.next_session,
                ..reply(encap::register_data(), 0)
            }])
        }
        encap::UNREGISTER_SESSION => None,
        encap::NOP => Some(Vec::new()),
        encap::SEND_RR_DATA | encap::SEND_UNIT_DATA if p.session != *session => {
            Some(vec![reply(Vec::new(), 0x64)])
        }
        encap::SEND_RR_DATA => {
            if plc.silent {
                return Some(Vec::new());
            }
            let items = encap::parse_cpf(&p.data).ok()?;
            let req = encap::item(&items, encap::ITEM_UNCONNECTED_DATA)?.to_vec();
            let rep = plc.unconnected(&req);
            let data = encap::cpf(&encap::unconnected(rep)).ok()?;
            let mut out = Vec::new();
            if std::mem::take(&mut plc.late_next) || plc.flood {
                let mut late = reply(data.clone(), 0);
                late.context.iter_mut().for_each(|b| *b ^= 0xFF);
                out.push(late);
            }
            if plc.flood {
                return Some(out);
            }
            out.push(reply(data, 0));
            Some(out)
        }
        encap::SEND_UNIT_DATA => {
            if plc.silent {
                return Some(Vec::new());
            }
            let items = encap::parse_cpf(&p.data).ok()?;
            let addr = encap::item(&items, encap::ITEM_CONNECTED_ADDRESS)?;
            let id = u32::from_le_bytes(addr.get(..4)?.try_into().ok()?);
            let body = encap::item(&items, encap::ITEM_CONNECTED_DATA)?;
            let seq = u16::from_le_bytes(body.get(..2)?.try_into().ok()?);
            let Some(c) = plc.conns.get(&id).cloned() else {
                // an unknown connection: a real target drops it
                return Some(Vec::new());
            };
            let room = usize::from(c.size).saturating_sub(2);
            let rep = plc.request(body.get(2..)?, room);
            let mut out = Vec::new();
            if std::mem::take(&mut plc.late_next) || plc.flood {
                let stale =
                    encap::cpf(&encap::connected(c.t_o_id, seq.wrapping_sub(1), &rep)).ok()?;
                out.push(reply(stale, 0));
            }
            if plc.flood {
                return Some(out);
            }
            if let Some(kind) = plc.stray_next.take() {
                let mut rep = rep.clone();
                if let Some(b) = rep.last_mut() {
                    *b ^= 0x3C;
                }
                let mut id = c.t_o_id;
                match kind {
                    Stray::Connection => id ^= 1,
                    Stray::Service => rep.iter_mut().take(1).for_each(|s| *s ^= 1),
                }
                let stray = encap::cpf(&encap::connected(id, seq, &rep)).ok()?;
                out.push(reply(stray, 0));
            }
            let data = encap::cpf(&encap::connected(c.t_o_id, seq, &rep)).ok()?;
            out.push(reply(data, 0));
            Some(out)
        }
        _ => Some(vec![reply(Vec::new(), 0x01)]),
    }
}

async fn serve(mut s: TcpStream, dev: Device) {
    let mut buf = Vec::with_capacity(4096);
    let mut session = 0u32;
    while let Some(p) = read_packet(&mut s, &mut buf).await {
        let Some(replies) = answer(&mut lock(&dev), &p, &mut session) else {
            return;
        };
        let mut last = Vec::new();
        for r in replies {
            let Ok(bytes) = r.encode() else { return };
            if s.write_all(&bytes).await.is_err() {
                return;
            }
            last = bytes;
        }
        // many at a time: the reader must never find the socket empty
        let many = last.repeat((256 * 1024 / last.len().max(1)).max(1));
        while !last.is_empty() && lock(&dev).flood {
            if s.write_all(&many).await.is_err() {
                return;
            }
        }
    }
}
