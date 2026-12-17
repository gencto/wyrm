//! SAE J1939 on raw extended frames (ADR 0063 §8): the identifier's
//! fields, the transport protocol (TP.CM / TP.DT: BAM and CMDT, up to
//! 1785 bytes), the address claim, requests and the diagnostic messages
//! DM1/DM2. Pure: frames in, frames out, the time given by the caller.

use crate::frame::{Frame, Key};
use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;
use tokio::time::Instant;
use wyrm_core::Value;

/// The null address: a node without an address; sends only Cannot Claim.
pub const NULL_ADDRESS: u8 = 254;
/// The global address (to all).
pub const GLOBAL: u8 = 255;
/// Largest message of the transport protocol: 255 packets of 7 bytes.
pub const TP_MAX: usize = 1785;
/// Transport sessions held at once per connection.
pub const MAX_SESSIONS: usize = 32;

pub const PGN_REQUEST: u32 = 59904;
pub const PGN_ADDRESS_CLAIMED: u32 = 60928;
pub const PGN_TP_CM: u32 = 60416;
pub const PGN_TP_DT: u32 = 60160;
pub const PGN_DM1: u32 = 65226;
pub const PGN_DM2: u32 = 65227;

/// TP.CM control bytes.
const RTS: u8 = 16;
const CTS: u8 = 17;
const EOMA: u8 = 19;
const BAM: u8 = 32;
const ABORT: u8 = 255;
/// Abort reasons (J1939-21).
const ABORT_TIMEOUT: u8 = 3;
/// Packets asked per CTS at most.
const CTS_PACKETS: u8 = 16;

/// The fields of a J1939 identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct J1939Id {
    pub priority: u8,
    pub pgn: u32,
    pub source: u8,
    /// [`GLOBAL`] for a PDU2 message (PF ≥ 240).
    pub destination: u8,
}

fn byte(n: u32) -> u8 {
    n.to_le_bytes().first().copied().unwrap_or(0)
}

impl J1939Id {
    /// The fields of a 29-bit identifier.
    pub fn parse(id: u32) -> J1939Id {
        let priority = byte((id >> 26) & 0x7);
        let dp_edp = (id >> 24) & 0x3;
        let pf = byte(id >> 16);
        let ps = byte(id >> 8);
        let source = byte(id);
        let (pgn, destination) = if pf < 240 {
            ((dp_edp << 16) | (u32::from(pf) << 8), ps)
        } else {
            (
                (dp_edp << 16) | (u32::from(pf) << 8) | u32::from(ps),
                GLOBAL,
            )
        };
        J1939Id {
            priority,
            pgn,
            source,
            destination,
        }
    }

    /// The 29-bit identifier.
    pub fn id(&self) -> u32 {
        let pf = byte(self.pgn >> 8);
        let low = if pf < 240 {
            u32::from(self.destination)
        } else {
            self.pgn & 0xFF
        };
        (u32::from(self.priority & 0x7) << 26)
            | ((self.pgn & 0x3_FF00) << 8)
            | (low << 8)
            | u32::from(self.source)
    }

    /// The extended frame key of the identifier.
    pub fn key(&self) -> Key {
        Key {
            id: self.id(),
            extended: true,
        }
    }
}

/// Whether a PGN is PDU1 (to one destination).
pub fn is_pdu1(pgn: u32) -> bool {
    byte(pgn >> 8) < 240
}

/// A 64-bit J1939 NAME.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Name(pub u64);

impl Name {
    /// 16 hex digits (the most significant first).
    pub fn parse(text: &str) -> Option<Name> {
        let t = text.trim();
        if t.len() != 16 || !t.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        u64::from_str_radix(t, 16).ok().map(Name)
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016X}", self.0)
    }
}

fn frame(id: J1939Id, data: Vec<u8>) -> Frame {
    Frame {
        key: id.key(),
        rtr: false,
        fd: false,
        brs: false,
        esi: false,
        data,
    }
}

fn pgn_bytes(pgn: u32) -> [u8; 3] {
    let [a, b, c, _] = pgn.to_le_bytes();
    [a, b, c]
}

fn pgn_of(b: &[u8]) -> Option<u32> {
    let [a, b, c] = b.get(..3)?.try_into().ok()?;
    Some(u32::from_le_bytes([a, b, c, 0]))
}

/// Address Claimed of `name` from `source` (Cannot Claim from 254).
pub fn address_claimed(name: Name, source: u8) -> Frame {
    frame(
        J1939Id {
            priority: 6,
            pgn: PGN_ADDRESS_CLAIMED,
            source,
            destination: GLOBAL,
        },
        name.0.to_le_bytes().to_vec(),
    )
}

/// A Request for `pgn` from `source` to `destination`.
pub fn request(pgn: u32, source: u8, destination: u8) -> Frame {
    frame(
        J1939Id {
            priority: 6,
            pgn: PGN_REQUEST,
            source,
            destination,
        },
        pgn_bytes(pgn).to_vec(),
    )
}

/// The PGN a Request asks for.
pub fn requested(data: &[u8]) -> Option<u32> {
    pgn_of(data)
}

/// The frames of a message: one frame up to 8 bytes, else a BAM
/// announcement and its data packets (to global only).
pub fn message_frames(id: J1939Id, data: &[u8]) -> Vec<Frame> {
    if data.len() <= 8 {
        return vec![frame(id, data.to_vec())];
    }
    let size = u16::try_from(data.len().min(TP_MAX)).unwrap_or(0);
    let packets = u8::try_from(data.len().min(TP_MAX).div_ceil(7)).unwrap_or(u8::MAX);
    let [s0, s1] = size.to_le_bytes();
    let [p0, p1, p2] = pgn_bytes(id.pgn);
    let cm = J1939Id {
        priority: 7,
        pgn: PGN_TP_CM,
        source: id.source,
        destination: GLOBAL,
    };
    let dt = J1939Id {
        pgn: PGN_TP_DT,
        ..cm
    };
    let mut out = vec![frame(cm, vec![BAM, s0, s1, packets, 0xFF, p0, p1, p2])];
    for (i, chunk) in data.chunks(7).take(usize::from(packets)).enumerate() {
        let seq = u8::try_from(i + 1).unwrap_or(u8::MAX);
        let mut d = vec![seq];
        d.extend_from_slice(chunk);
        d.resize(8, 0xFF);
        out.push(frame(dt, d));
    }
    out
}

/// A message whole: from one frame, or reassembled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub pgn: u32,
    pub source: u8,
    pub destination: u8,
    pub priority: u8,
    pub data: Vec<u8>,
}

/// One transport session being received.
struct Session {
    pgn: u32,
    size: usize,
    packets: u8,
    got: Vec<Option<[u8; 7]>>,
    last: Instant,
    /// Ours to answer (CMDT to our address).
    ours: bool,
    /// Packets asked by our last CTS, from `next`.
    asked_to: u8,
}

fn cm_frame(from: u8, to: u8, data: Vec<u8>) -> Frame {
    frame(
        J1939Id {
            priority: 7,
            pgn: PGN_TP_CM,
            source: from,
            destination: to,
        },
        data,
    )
}

/// What the transport protocol made of a frame.
#[derive(Debug, Default)]
pub struct TpOut {
    /// A message that is whole now.
    pub done: Option<Message>,
    /// Frames to send (CTS, EOMA, Abort of a session to our address).
    pub reply: Vec<Frame>,
}

/// The transport sessions of a connection.
pub struct Tp {
    /// Our address ([`NULL_ADDRESS`]: we answer no session).
    pub address: u8,
    pub timeout: Duration,
    sessions: BTreeMap<(u8, u8), Session>,
    /// Sessions dropped (too many, a timeout, a gap).
    pub dropped: u64,
}

impl Tp {
    pub fn new(address: u8, timeout: Duration) -> Tp {
        Tp {
            address,
            timeout,
            sessions: BTreeMap::new(),
            dropped: 0,
        }
    }

    fn cm(&self, to: u8, data: Vec<u8>) -> Frame {
        cm_frame(self.address, to, data)
    }

    fn cts(&self, to: u8, s: &Session, next: u8) -> (Frame, u8) {
        let left = s.packets.saturating_sub(next).saturating_add(1);
        let n = left.min(CTS_PACKETS);
        let [p0, p1, p2] = pgn_bytes(s.pgn);
        (
            self.cm(to, vec![CTS, n, next, 0xFF, 0xFF, p0, p1, p2]),
            next.saturating_add(n).saturating_sub(1),
        )
    }

    /// A frame of TP.CM or TP.DT (`id.pgn` one of them).
    pub fn on_frame(&mut self, id: &J1939Id, data: &[u8], now: Instant) -> TpOut {
        let mut out = TpOut::default();
        match id.pgn {
            PGN_TP_CM => self.on_cm(id, data, now, &mut out),
            PGN_TP_DT => self.on_dt(id, data, now, &mut out),
            _ => {}
        }
        out
    }

    fn on_cm(&mut self, id: &J1939Id, data: &[u8], now: Instant, out: &mut TpOut) {
        let Some(&control) = data.first() else {
            return;
        };
        let key = (id.source, id.destination);
        match control {
            RTS | BAM => {
                let (Some(size), Some(&packets), Some(pgn)) = (
                    data.get(1..3)
                        .map(|s| usize::from(u16::from_le_bytes([s[0], s[1]]))),
                    data.get(3),
                    data.get(5..8).and_then(pgn_of),
                ) else {
                    return;
                };
                if size <= 8 || size > TP_MAX || usize::from(packets) != size.div_ceil(7) {
                    return;
                }
                if !self.sessions.contains_key(&key) && self.sessions.len() >= MAX_SESSIONS {
                    self.dropped += 1;
                    return;
                }
                let ours = control == RTS
                    && id.destination == self.address
                    && self.address != NULL_ADDRESS;
                let mut s = Session {
                    pgn,
                    size,
                    packets,
                    got: vec![None; usize::from(packets)],
                    last: now,
                    ours,
                    asked_to: 0,
                };
                if ours {
                    let (cts, to) = self.cts(id.source, &s, 1);
                    s.asked_to = to;
                    out.reply.push(cts);
                }
                // a new announcement from the same pair ends the old one
                if self.sessions.insert(key, s).is_some() {
                    self.dropped += 1;
                }
            }
            ABORT => {
                self.sessions.remove(&key);
                // the receiver aborts toward the sender: key the other way
                self.sessions.remove(&(id.destination, id.source));
            }
            // CTS and EOMA belong to the pair's own exchange; a passive
            // reader takes the packets as they come
            _ => {}
        }
    }

    fn on_dt(&mut self, id: &J1939Id, data: &[u8], now: Instant, out: &mut TpOut) {
        let key = (id.source, id.destination);
        let address = self.address;
        let Some(s) = self.sessions.get_mut(&key) else {
            return;
        };
        let (Some(&seq), Some(bytes)) = (data.first(), data.get(1..8)) else {
            return;
        };
        let Some(slot) = usize::from(seq)
            .checked_sub(1)
            .and_then(|i| s.got.get_mut(i))
        else {
            return;
        };
        let mut packet = [0u8; 7];
        packet.copy_from_slice(bytes);
        *slot = Some(packet);
        s.last = now;
        if s.got.iter().all(Option::is_some) {
            let mut whole: Vec<u8> = s.got.iter().flatten().flatten().copied().collect();
            whole.truncate(s.size);
            if s.ours {
                let size = u16::try_from(s.size).unwrap_or(0).to_le_bytes();
                let [p0, p1, p2] = pgn_bytes(s.pgn);
                out.reply.push(cm_frame(
                    address,
                    id.source,
                    vec![EOMA, size[0], size[1], s.packets, 0xFF, p0, p1, p2],
                ));
            }
            out.done = Some(Message {
                pgn: s.pgn,
                source: id.source,
                destination: id.destination,
                priority: id.priority,
                data: whole,
            });
            self.sessions.remove(&key);
            return;
        }
        if s.ours && seq >= s.asked_to {
            let next = seq.saturating_add(1);
            let ses = Session {
                pgn: s.pgn,
                size: s.size,
                packets: s.packets,
                got: Vec::new(),
                last: now,
                ours: true,
                asked_to: 0,
            };
            let (cts, to) = self.cts(id.source, &ses, next);
            if let Some(s) = self.sessions.get_mut(&key) {
                s.asked_to = to;
            }
            out.reply.push(cts);
        }
    }

    /// Drop the sessions that have waited too long; the aborts to send.
    pub fn expire(&mut self, now: Instant) -> Vec<Frame> {
        let timeout = self.timeout;
        let gone: Vec<(u8, u8)> = self
            .sessions
            .iter()
            .filter(|(_, s)| now.duration_since(s.last) > timeout)
            .map(|(k, _)| *k)
            .collect();
        let mut out = Vec::new();
        for k in gone {
            if let Some(s) = self.sessions.remove(&k) {
                self.dropped += 1;
                if s.ours {
                    let [p0, p1, p2] = pgn_bytes(s.pgn);
                    out.push(self.cm(
                        k.0,
                        vec![ABORT, ABORT_TIMEOUT, 0xFF, 0xFF, 0xFF, p0, p1, p2],
                    ));
                }
            }
        }
        out
    }

    pub fn sessions(&self) -> usize {
        self.sessions.len()
    }
}

/// One diagnostic trouble code of DM1/DM2 (conversion method 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dtc {
    pub spn: u32,
    pub fmi: u8,
    pub oc: u8,
}

wyrm_core::name_enum! {
    /// A lamp of DM1/DM2, as an enum point shows it.
    pub enum LampState as "lamp state" {
        Off => "off",
        On => "on",
        SlowFlash => "slow_flash",
        FastFlash => "fast_flash",
        NotAvailable => "not_available",
    }
}

wyrm_core::name_enum! {
    /// The four lamps of DM1/DM2, in the order of their bits.
    pub enum Lamp as "lamp" {
        Mil => "mil",
        RedStop => "red_stop",
        AmberWarning => "amber_warning",
        Protect => "protect",
    }
}

impl LampState {
    /// The index of the enum point.
    pub fn index(self) -> u64 {
        let i = LampState::ALL.iter().position(|s| *s == self);
        i.and_then(|i| u64::try_from(i).ok()).unwrap_or(0)
    }
}

/// The lamps and codes of a DM1/DM2 payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dm {
    pub lamps: [LampState; 4],
    pub codes: Vec<Dtc>,
}

impl Dm {
    pub fn parse(data: &[u8]) -> Option<Dm> {
        let (&status, &flash) = (data.first()?, data.get(1)?);
        let lamp = |shift: u8| {
            let s = (status >> shift) & 0x3;
            let f = (flash >> shift) & 0x3;
            match (s, f) {
                (0, _) => LampState::Off,
                (1, 0) => LampState::SlowFlash,
                (1, 1) => LampState::FastFlash,
                (1, _) => LampState::On,
                _ => LampState::NotAvailable,
            }
        };
        let lamps = [lamp(6), lamp(4), lamp(2), lamp(0)];
        let codes = data
            .get(2..)
            .unwrap_or(&[])
            .as_chunks::<4>()
            .0
            .iter()
            .filter_map(|c| {
                let [b0, b1, b2, b3] = *c;
                let spn = u32::from(b0) | (u32::from(b1) << 8) | (u32::from(b2 >> 5) << 16);
                if spn == 0 || *c == [0xFF; 4] {
                    return None;
                }
                Some(Dtc {
                    spn,
                    fmi: b2 & 0x1F,
                    oc: b3 & 0x7F,
                })
            })
            .collect();
        Some(Dm { lamps, codes })
    }

    pub fn lamp(&self, l: Lamp) -> LampState {
        let i = match l {
            Lamp::Mil => 0,
            Lamp::RedStop => 1,
            Lamp::AmberWarning => 2,
            Lamp::Protect => 3,
        };
        self.lamps
            .get(i)
            .copied()
            .unwrap_or(LampState::NotAvailable)
    }

    /// `SPN 100 FMI 1 OC 3; …`
    pub fn text(&self) -> String {
        self.codes
            .iter()
            .map(|c| format!("SPN {} FMI {} OC {}", c.spn, c.fmi, c.oc))
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// The cells of one trouble code's row.
    pub fn cells(c: &Dtc, names: &BTreeMap<u32, String>) -> [(&'static str, Value); 4] {
        [
            ("spn", Value::UInt(u64::from(c.spn))),
            ("fmi", Value::UInt(u64::from(c.fmi))),
            ("oc", Value::UInt(u64::from(c.oc))),
            (
                "name",
                Value::Str(names.get(&c.spn).cloned().unwrap_or_default()),
            ),
        ]
    }
}

/// What J1939-71 says of a raw value: `None` when it is a value.
pub fn not_a_value(raw: u64, len: u16) -> Option<&'static str> {
    if len < 2 {
        return None;
    }
    if len < 8 {
        let ones = (1u64 << len) - 1;
        return match raw {
            r if r == ones => Some("not available"),
            r if r == ones - 1 => Some("error indicator"),
            _ => None,
        };
    }
    let top = byte(u32::try_from((raw >> (len - 8)) & 0xFF).unwrap_or(0));
    match top {
        0xFF => Some("not available"),
        0xFB..=0xFE => Some("error indicator"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers() {
        // EEC1: priority 3, PGN 61444, source 0
        let id = J1939Id::parse(0x0CF0_0400);
        assert_eq!(
            id,
            J1939Id {
                priority: 3,
                pgn: 61444,
                source: 0,
                destination: GLOBAL
            }
        );
        assert_eq!(id.id(), 0x0CF0_0400);
        // a request (PDU1) from 0xF9 to 0x00
        let r = J1939Id::parse(0x18EA_00F9);
        assert_eq!((r.pgn, r.destination, r.source), (PGN_REQUEST, 0, 0xF9));
        assert_eq!(r.id(), 0x18EA_00F9);
        assert!(is_pdu1(PGN_REQUEST));
        assert!(!is_pdu1(PGN_DM1));
    }

    #[test]
    fn bam_reassembles() {
        let data: Vec<u8> = (0..20).collect();
        let id = J1939Id {
            priority: 6,
            pgn: PGN_DM1,
            source: 0x10,
            destination: GLOBAL,
        };
        let frames = message_frames(id, &data);
        assert_eq!(frames.len(), 4);
        let mut tp = Tp::new(NULL_ADDRESS, Duration::from_millis(750));
        let now = Instant::now();
        let mut done = None;
        for f in &frames {
            let jid = J1939Id::parse(f.key.id);
            let out = tp.on_frame(&jid, &f.data, now);
            assert!(out.reply.is_empty());
            if out.done.is_some() {
                done = out.done;
            }
        }
        let m = done.unwrap();
        assert_eq!((m.pgn, m.source, m.data), (PGN_DM1, 0x10, data));
        assert_eq!(tp.sessions(), 0);
    }

    #[test]
    fn cmdt_to_us_is_answered() {
        let mut tp = Tp::new(0x80, Duration::from_millis(750));
        let now = Instant::now();
        let rts = J1939Id {
            priority: 7,
            pgn: PGN_TP_CM,
            source: 0x00,
            destination: 0x80,
        };
        let pgn = pgn_bytes(65260);
        let out = tp.on_frame(&rts, &[RTS, 17, 0, 3, 0xFF, pgn[0], pgn[1], pgn[2]], now);
        assert_eq!(out.reply.len(), 1);
        assert_eq!(out.reply[0].data[..3], [CTS, 3, 1]);
        let dt = J1939Id {
            pgn: PGN_TP_DT,
            ..rts
        };
        let mut last = TpOut::default();
        for seq in 1..=3u8 {
            last = tp.on_frame(&dt, &[seq, b'A', b'B', b'C', b'D', b'E', b'F', b'G'], now);
        }
        let m = last.done.unwrap();
        assert_eq!(m.data.len(), 17);
        assert_eq!(last.reply[0].data[0], EOMA);
    }

    #[test]
    fn sessions_time_out() {
        let mut tp = Tp::new(0x80, Duration::from_millis(750));
        let now = Instant::now();
        let rts = J1939Id {
            priority: 7,
            pgn: PGN_TP_CM,
            source: 0x00,
            destination: 0x80,
        };
        tp.on_frame(&rts, &[RTS, 17, 0, 3, 0xFF, 0xEC, 0xFE, 0], now);
        let aborts = tp.expire(now + Duration::from_secs(1));
        assert_eq!(aborts.len(), 1);
        assert_eq!(aborts[0].data[0], ABORT);
        assert_eq!(tp.dropped, 1);
    }

    #[test]
    fn dm1() {
        // MIL on, amber slow flash; SPN 100 FMI 1 OC 3; SPN 0x7FFFF FMI 31
        let data = [0x44, 0x00, 100, 0, 1, 3, 0xFF, 0xFF, 0xFF, 0x05];
        let dm = Dm::parse(&data).unwrap();
        assert_eq!(dm.lamp(Lamp::Mil), LampState::SlowFlash);
        assert_eq!(dm.lamp(Lamp::RedStop), LampState::Off);
        assert_eq!(dm.lamp(Lamp::AmberWarning), LampState::SlowFlash);
        assert_eq!(
            dm.codes[0],
            Dtc {
                spn: 100,
                fmi: 1,
                oc: 3
            }
        );
        assert_eq!(dm.codes[1].spn, 0x7FFFF);
        assert!(dm.text().starts_with("SPN 100 FMI 1 OC 3"));
        // no faults: lamps off and a zero code
        let none = Dm::parse(&[0, 0xFF, 0, 0, 0, 0, 0xFF, 0xFF]).unwrap();
        assert!(none.codes.is_empty());
    }

    #[test]
    fn not_available_values() {
        assert_eq!(not_a_value(0xFF, 8), Some("not available"));
        assert_eq!(not_a_value(0xFE, 8), Some("error indicator"));
        assert_eq!(not_a_value(0xFA, 8), None);
        assert_eq!(not_a_value(0xFFFF, 16), Some("not available"));
        assert_eq!(not_a_value(0xFAFF, 16), None);
        assert_eq!(not_a_value(3, 2), Some("not available"));
        assert_eq!(not_a_value(1, 1), None);
    }

    #[test]
    fn names() {
        assert_eq!(
            Name::parse("A00000FF00000001").unwrap().0,
            0xA000_00FF_0000_0001
        );
        assert!(Name::parse("12").is_none());
        let f = address_claimed(Name(1), 0x80);
        assert_eq!(f.key.id, 0x18EE_FF80);
    }
}
