//! A DLMS/COSEM meter simulator (feature `sim`): a logical device with a
//! clock, identification, registers with scalers and units, an extended
//! and a demand register, a disconnect control and a load profile, served
//! over the IEC 62056-47 wrapper or HDLC (IEC 62056-46) on TCP. It listens
//! ([`spawn`]) or dials a listener the way a meter with a modem does
//! ([`dial`]).
//!
//! What it does on purpose: answers longer than the negotiated PDU go in
//! blocks (`Get-Response-With-Datablock`), HDLC information fields are
//! 128 octets so APDUs are segmented both ways, an LLS password is checked,
//! and the flags of [`Meter`] make it refuse lists, refuse associations or
//! stop answering.
//!
//! With keys ([`Meter::with_hls`]) it takes HLS GMAC associations
//! (security suite 0): the AARQ's glo-initiateRequest, pass 3 and 4, glo
//! requests and answers, and a counter that must grow. The public client
//! then reads only the invocation counter ([`INVOCATION_COUNTER`]).
//!
//! It pushes ([`Sim::push`], [`push_once`]): a data notification of its
//! push setup ([`PUSH_SETUP`]: its own logical name, the logical device
//! name, the energy, the voltage and the clock) to client
//! [`Meter::push_client`], ciphered (general-glo-ciphering) when it has
//! keys.

use crate::acse::{self, Auth, Mechanism, UserDiagnostic};
use crate::axdr::{Data, DateTime};
use crate::cipher::{self, GloTag, Keys, Protection, SystemTitle};
use crate::hdlc::{self, Control, Frame, FrameReader, UFrame};
use crate::obis::{ClassId, Obis};
use crate::push;
use crate::session::Framing;
use crate::wrapper;
use crate::xdlms::{
    self, Access, AccessResult, ActionResult, AttrRef, ExceptionService, GetResult, MethodRef,
    Refusal, Request, StateError,
};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tracing::debug;

/// The meter's deviation (minutes; DLMS: UTC = local + deviation, so
/// -60 is UTC+1).
pub const DEVIATION: i16 = -60;
/// The logical device name.
pub const LDN: &str = "WYR0012345678";
/// The serial number.
pub const SERIAL: &str = "12345678";
/// The load profile.
pub const PROFILE: Obis = Obis([1, 0, 99, 1, 0, 255]);
/// The first entry of the load profile: 2026-12-01T00:00:00Z.
pub const PROFILE_START: i64 = 1_796_083_200;
/// Entries of the load profile (one per 15 minutes).
pub const PROFILE_ROWS: i64 = 96;
/// The invocation counter of the ciphered client (class 1, attribute 2:
/// the last counter the meter took).
pub const INVOCATION_COUNTER: Obis = Obis([0, 0, 43, 1, 0, 255]);
/// A writable octet string (class 1) and its method 1, which stores its
/// argument there (a maker's method): the target of long Sets and Actions.
pub const BLOB: Obis = Obis([0, 0, 128, 0, 0, 255]);
/// The longest value a Set or an Action in blocks may carry here.
pub const MAX_LONG: usize = 64 * 1024;

/// The push setup the meter pushes with.
pub const PUSH_SETUP: Obis = push::SETUP;
/// The client its notifications go to (the wrapper's destination port, the
/// HDLC client address).
pub const PUSH_CLIENT: u16 = 102;

/// The meter's system title (`WYR` and a serial).
pub const SYSTEM_TITLE: SystemTitle = [0x57, 0x59, 0x52, 0x00, 0x12, 0x34, 0x56, 0x78];

/// What an HLS meter does wrong, for the checks of a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HlsFault {
    /// Its challenge StoC is the client's CtoS (a reflection).
    EchoChallenge,
    /// An answer with the counter of the answer before it (a replay).
    OldCounter,
    /// Its answer to the client's challenge with a counter below its last.
    OldAnswerCounter,
    /// An answer in the clear.
    Plain,
    /// An answer of another protection than the association's.
    OtherProtection,
    /// An answer whose last octet (of the tag) is changed.
    BadTag,
}

/// The keys of an HLS meter.
#[derive(Debug, Clone)]
pub struct SimHls {
    pub keys: Keys,
    pub title: SystemTitle,
}

/// One COSEM object.
#[derive(Debug, Clone)]
pub struct Object {
    pub class_id: ClassId,
    pub obis: Obis,
    pub attrs: BTreeMap<i8, Data>,
    /// The attributes a Set may change.
    pub writable: Vec<i8>,
}

impl Object {
    fn new(class_id: u16, obis: [u8; 6], attrs: Vec<(i8, Data)>) -> Object {
        Object {
            class_id: ClassId(class_id),
            obis: Obis(obis),
            attrs: attrs.into_iter().collect(),
            writable: Vec::new(),
        }
    }

    fn writable(mut self, attr: i8) -> Object {
        self.writable.push(attr);
        self
    }
}

/// `scaler_unit`.
fn su(scaler: i8, unit: u8) -> Data {
    Data::Structure(vec![Data::Integer(scaler), Data::Enum(unit)])
}

/// The meter: its objects, its settings and what it counted.
#[derive(Debug, Clone)]
pub struct Meter {
    pub objects: Vec<Object>,
    /// The LLS password; `None` takes any association.
    pub password: Option<Vec<u8>>,
    /// Offer `Get-Request-With-List` (conformance bit 14).
    pub lists: bool,
    /// Offer lists but answer each with an exception.
    pub refuse_lists: bool,
    /// Read every request and answer none.
    pub silent: bool,
    /// The answers to this many next requests of an open association are
    /// lost: each request is taken (and counted), nothing is sent. An AARQ
    /// and an RLRQ are answered as ever.
    pub lose_answers: u32,
    /// The answers to this many next requests of an open association come
    /// late: each is sent just before the answer to the next APDU of its
    /// association (over the wrapper; over HDLC it is lost).
    pub hold_answers: u32,
    /// The longest APDU it sends (longer answers go in blocks).
    pub max_pdu: u16,
    /// The longest HDLC information field it sends and takes.
    pub hdlc_info: usize,
    /// Seconds the clock is ahead of the host's.
    pub clock_offset: i64,
    /// xDLMS requests served.
    pub requests: u64,
    /// `Get-Request-With-List` received.
    pub list_requests: u64,
    /// `Get-Request-Next` received.
    pub next_requests: u64,
    /// Associations accepted.
    pub associations: u64,
    /// Associations refused.
    pub refused: u64,
    /// HLS GMAC: the meter's keys; `None` takes no HLS association.
    pub hls: Option<SimHls>,
    /// The last invocation counter the meter took from a ciphered client.
    pub client_ic: u32,
    /// Every client counter taken, in order.
    pub client_ics: Vec<u32>,
    /// The meter's own invocation counter (the last it sent).
    pub server_ic: u32,
    /// HLS associations that passed pass 3.
    pub authenticated: u64,
    /// Answer the client's challenge with a wrong tag (a meter that does
    /// not hold the keys it claims).
    pub forge_hls_answer: bool,
    /// What the meter does wrong on its HLS associations.
    pub hls_fault: Option<HlsFault>,
    /// Take the release of a ciphered association only when it is
    /// protected: an RLRQ without the ciphered InitiateRequest is
    /// discarded (no answer, the association stays). Off: a plain RLRQ
    /// releases a ciphered association too.
    pub strict_release: bool,
    /// Associations released by an RLRQ.
    pub releases: u64,
    /// Those released by a protected RLRQ (a ciphered InitiateRequest
    /// the meter could open).
    pub protected_releases: u64,
    /// RLRQs discarded: a plain one under `strict_release`, or one whose
    /// ciphered InitiateRequest is not the client's.
    pub releases_refused: u64,
    /// AARQs that came for an association that was open or pending (a
    /// client that did not release it).
    pub reassociations: u64,
    /// HDLC links closed by a DISC.
    pub disconnects: u64,
    /// The client its data notifications go to.
    pub push_client: u16,
    /// The protection of its notifications (with keys); `None`: plain.
    pub push_protection: Option<Protection>,
    /// Data notifications sent.
    pub pushes: u64,
    /// One push asked for ([`Sim::push`]) is sent again without end, until
    /// this is taken away.
    pub push_on: bool,
    /// Offer Set and Action in blocks (conformance bits 12 and 13).
    pub blocks: bool,
    /// Blocks of long Sets and Actions taken.
    pub blocks_in: u64,
    /// Requests refused for being longer than `max_pdu`.
    pub too_long: u64,
}

impl Default for Meter {
    fn default() -> Self {
        Meter::standard()
    }
}

fn epoch_secs() -> i64 {
    i64::try_from(wyrm_core::clock::since_epoch().as_secs()).unwrap_or(i64::MAX)
}

/// The objects of [`Meter::standard`].
fn standard_objects() -> Vec<Object> {
    let text = |s: &str| Data::OctetString(s.as_bytes().to_vec());
    let capture = |class: u16, ln: [u8; 6]| {
        Data::Structure(vec![
            Data::LongUnsigned(class),
            Data::OctetString(ln.to_vec()),
            Data::Integer(2),
            Data::LongUnsigned(0),
        ])
    };
    let at = |t: i64| Data::OctetString(DateTime::from_utc(t, Some(DEVIATION), 0).to_vec());
    let objects = vec![
        Object::new(15, [0, 0, 40, 0, 0, 255], Vec::new()),
        Object::new(
            8,
            [0, 0, 1, 0, 0, 255],
            vec![(3, Data::Long(DEVIATION)), (4, Data::Unsigned(0))],
        ),
        Object::new(1, [0, 0, 42, 0, 0, 255], vec![(2, text(LDN))]),
        Object::new(
            1,
            [0, 0, 96, 1, 0, 255],
            vec![(2, Data::VisibleString(SERIAL.into()))],
        ),
        Object::new(
            1,
            [1, 0, 0, 2, 0, 255],
            vec![(2, Data::VisibleString("1.2.3".into()))],
        ),
        Object::new(1, [0, 0, 96, 14, 0, 255], vec![(2, Data::Unsigned(1))]).writable(2),
        Object::new(1, [0, 0, 96, 7, 21, 255], vec![(2, Data::LongUnsigned(3))]),
        Object::new(
            3,
            [1, 0, 32, 7, 0, 255],
            vec![(2, Data::LongUnsigned(2301)), (3, su(-1, 35))],
        ),
        Object::new(
            3,
            [1, 0, 31, 7, 0, 255],
            vec![(2, Data::LongUnsigned(512)), (3, su(-2, 33))],
        ),
        Object::new(
            3,
            [1, 0, 1, 8, 0, 255],
            vec![(2, Data::DoubleLongUnsigned(1_234_567)), (3, su(0, 30))],
        ),
        Object::new(
            3,
            [1, 0, 1, 8, 1, 255],
            vec![(2, Data::DoubleLongUnsigned(800_000)), (3, su(0, 30))],
        ),
        Object::new(
            3,
            [1, 0, 1, 8, 2, 255],
            vec![(2, Data::DoubleLongUnsigned(434_567)), (3, su(0, 30))],
        ),
        Object::new(
            3,
            [1, 0, 2, 8, 0, 255],
            vec![(2, Data::DoubleLongUnsigned(12_000)), (3, su(0, 30))],
        ),
        Object::new(
            3,
            [1, 0, 1, 7, 0, 255],
            vec![(2, Data::DoubleLong(1520)), (3, su(0, 27))],
        ),
        Object::new(
            3,
            [1, 0, 14, 7, 0, 255],
            vec![(2, Data::LongUnsigned(5001)), (3, su(-2, 44))],
        ),
        Object::new(
            4,
            [1, 0, 1, 6, 0, 255],
            vec![
                (2, Data::DoubleLongUnsigned(4200)),
                (3, su(0, 27)),
                (4, Data::Unsigned(0)),
                (5, at(PROFILE_START)),
            ],
        ),
        Object::new(
            5,
            [1, 0, 1, 4, 0, 255],
            vec![
                (2, Data::DoubleLongUnsigned(1480)),
                (3, Data::DoubleLongUnsigned(1500)),
                (4, su(0, 27)),
                (8, Data::DoubleLongUnsigned(900)),
            ],
        ),
        Object::new(
            70,
            [0, 0, 96, 3, 10, 255],
            vec![
                (2, Data::Bool(true)),
                (3, Data::Enum(1)),
                (4, Data::Enum(2)),
            ],
        ),
        push_setup_object(),
        Object::new(1, BLOB.0, vec![(2, Data::OctetString(Vec::new()))]).writable(2),
        Object::new(
            7,
            PROFILE.0,
            vec![
                (
                    3,
                    Data::Array(vec![
                        capture(8, Obis::CLOCK.0),
                        capture(3, [1, 0, 1, 8, 0, 255]),
                    ]),
                ),
                (4, Data::DoubleLongUnsigned(900)),
                (7, Data::DoubleLongUnsigned(96)),
            ],
        ),
    ];
    objects
}

impl Meter {
    /// The meter of the tests and the demo.
    pub fn standard() -> Meter {
        Meter {
            objects: standard_objects(),
            password: None,
            lists: true,
            refuse_lists: false,
            silent: false,
            lose_answers: 0,
            hold_answers: 0,
            max_pdu: 512,
            hdlc_info: hdlc::DEFAULT_INFO,
            clock_offset: 0,
            requests: 0,
            list_requests: 0,
            next_requests: 0,
            associations: 0,
            refused: 0,
            hls: None,
            client_ic: 0,
            client_ics: Vec::new(),
            server_ic: 0,
            authenticated: 0,
            forge_hls_answer: false,
            hls_fault: None,
            strict_release: false,
            releases: 0,
            protected_releases: 0,
            releases_refused: 0,
            reassociations: 0,
            disconnects: 0,
            push_client: PUSH_CLIENT,
            push_protection: None,
            pushes: 0,
            push_on: false,
            blocks: true,
            blocks_in: 0,
            too_long: 0,
        }
    }

    /// The meter with an LLS password.
    pub fn with_password(mut self, password: &str) -> Meter {
        self.password = Some(password.as_bytes().to_vec());
        self
    }

    /// The meter with HLS GMAC keys (and [`SYSTEM_TITLE`]): a ciphered
    /// management client, the public client reading only the counter.
    pub fn with_hls(mut self, ek: [u8; 16], ak: [u8; 16]) -> Meter {
        self.hls = Some(SimHls {
            keys: Keys::new(ek, ak),
            title: SYSTEM_TITLE,
        });
        self.push_protection = Some(Protection::AuthenticatedEncrypted);
        self
    }

    /// The next data notification of [`PUSH_SETUP`]: the values of its
    /// object list and the clock's time, ciphered with the meter's
    /// counter when it has keys and a `push_protection`.
    pub fn notification(&mut self) -> Vec<u8> {
        let entries = match self.value(PUSH_SETUP, 2) {
            Some(Data::Array(e)) => e.clone(),
            _ => Vec::new(),
        };
        let values = entries
            .iter()
            .map(|e| match e.items() {
                Some([Data::LongUnsigned(c), Data::OctetString(ln), Data::Integer(a), ..]) => {
                    let what = Obis::from_slice(ln)
                        .map(|o| AttrRef::new(ClassId(*c), o, *a))
                        .ok_or(Refusal::from(AccessResult::ObjectUndefined));
                    what.and_then(|w| self.read(&w, None)).unwrap_or(Data::Null)
                }
                _ => Data::Null,
            })
            .collect();
        self.pushes += 1;
        let invoke = u32::try_from(self.pushes).unwrap_or(u32::MAX);
        let time: [u8; 12] = self
            .clock()
            .bytes()
            .and_then(|b| b.try_into().ok())
            .unwrap_or([0xFF; 12]);
        let plain = push::encode(invoke, Some(&time), &Data::Structure(values));
        let (Some(h), Some(p)) = (&self.hls, self.push_protection) else {
            return plain;
        };
        self.server_ic += 1;
        push::seal(&h.keys, p, &h.title, self.server_ic, &plain).unwrap_or(plain)
    }

    fn find(&self, obis: Obis) -> Option<&Object> {
        self.objects.iter().find(|o| o.obis == obis)
    }

    /// The value of an attribute as stored.
    pub fn value(&self, obis: Obis, attr: i8) -> Option<&Data> {
        self.find(obis)?.attrs.get(&attr)
    }

    /// Change an attribute (the meter measured something else).
    pub fn set(&mut self, obis: Obis, attr: i8, d: Data) {
        if let Some(o) = self.objects.iter_mut().find(|o| o.obis == obis) {
            o.attrs.insert(attr, d);
        }
    }

    fn clock(&self) -> Data {
        let t = epoch_secs().saturating_add(self.clock_offset);
        Data::OctetString(DateTime::from_utc(t, Some(DEVIATION), 0).to_vec())
    }

    fn object_list(&self) -> Data {
        Data::Array(self.objects.iter().map(list_element).collect())
    }

    /// The load profile's entries in `access`'s range.
    fn buffer(access: Option<&Access>) -> Data {
        let (from, to) = match access {
            Some((1, Data::Structure(p))) => match p.as_slice() {
                [_, Data::OctetString(from), Data::OctetString(to), ..] => (bound(from), bound(to)),
                _ => (None, None),
            },
            _ => (None, None),
        };
        let rows = (0..PROFILE_ROWS)
            .map(|i| (i, PROFILE_START + i * 900))
            .filter(|(_, t)| from.is_none_or(|f| *t >= f) && to.is_none_or(|e| *t <= e))
            .map(|(i, t)| {
                let energy = u32::try_from(1_000_000 + i * 250).unwrap_or(u32::MAX);
                Data::Structure(vec![
                    Data::OctetString(DateTime::from_utc(t, Some(DEVIATION), 0).to_vec()),
                    Data::DoubleLongUnsigned(energy),
                ])
            })
            .collect();
        Data::Array(rows)
    }

    fn read(&self, attr: &AttrRef, access: Option<&Access>) -> GetResult {
        if self.hls.is_some()
            && attr.obis == INVOCATION_COUNTER
            && attr.class_id == ClassId::DATA
            && attr.attr == 2
        {
            return Ok(Data::DoubleLongUnsigned(self.client_ic));
        }
        let o = self
            .find(attr.obis)
            .ok_or(Refusal::from(AccessResult::ObjectUndefined))?;
        if o.class_id != attr.class_id {
            return Err(Refusal::from(AccessResult::ClassInconsistent));
        }
        match (o.class_id, attr.attr) {
            (_, 1) => Ok(Data::OctetString(o.obis.0.to_vec())),
            (ClassId::ASSOCIATION_LN, 2) => Ok(self.object_list()),
            (ClassId::CLOCK, 2) => Ok(self.clock()),
            (ClassId::PROFILE_GENERIC, 2) => Ok(Meter::buffer(access)),
            (_, a) => o
                .attrs
                .get(&a)
                .cloned()
                .ok_or(Refusal::from(AccessResult::ObjectUnavailable)),
        }
    }

    fn write(&mut self, attr: &AttrRef, value: Data) -> AccessResult {
        if attr.class_id == ClassId::CLOCK && attr.obis == Obis::CLOCK && attr.attr == 2 {
            let t = value
                .bytes()
                .and_then(|b| <&[u8; 12]>::try_from(b).ok())
                .and_then(DateTime::parse)
                .map(|dt| {
                    dt.unix_utc()
                        .unwrap_or_else(|| dt.wall_seconds() + i64::from(DEVIATION) * 60)
                });
            return match t {
                Some(t) => {
                    self.clock_offset = t - epoch_secs();
                    AccessResult::Success
                }
                None => AccessResult::TypeUnmatched,
            };
        }
        let Some(o) = self.objects.iter_mut().find(|o| o.obis == attr.obis) else {
            return AccessResult::ObjectUndefined;
        };
        if o.class_id != attr.class_id {
            return AccessResult::ClassInconsistent;
        }
        if !o.writable.contains(&attr.attr) {
            return AccessResult::ReadWriteDenied;
        }
        match o.attrs.get(&attr.attr) {
            Some(old) if old.tag() != value.tag() => AccessResult::TypeUnmatched,
            _ => {
                o.attrs.insert(attr.attr, value);
                AccessResult::Success
            }
        }
    }

    fn act(&mut self, method: &MethodRef, args: Option<Data>) -> ActionResult {
        let Some(o) = self.objects.iter_mut().find(|o| o.obis == method.obis) else {
            return ActionResult::ObjectUndefined;
        };
        if o.obis == BLOB && method.class_id == ClassId::DATA && method.method == 1 {
            return match args {
                Some(d @ Data::OctetString(_)) => {
                    o.attrs.insert(2, d);
                    ActionResult::Success
                }
                _ => ActionResult::TypeUnmatched,
            };
        }
        const DC: ClassId = ClassId::DISCONNECT_CONTROL;
        let connected = match (o.class_id, method.class_id, method.method) {
            (DC, DC, 1) => false,
            (DC, DC, 2) => true,
            _ => return ActionResult::ObjectUnavailable,
        };
        o.attrs.insert(2, Data::Bool(connected));
        o.attrs.insert(3, Data::Enum(u8::from(connected)));
        ActionResult::Success
    }
}

/// A range bound in UTC seconds: its deviation, else the meter's.
fn bound(b: &[u8]) -> Option<i64> {
    let dt = <&[u8; 12]>::try_from(b).ok().and_then(DateTime::parse)?;
    Some(
        dt.unix_utc()
            .unwrap_or_else(|| dt.wall_seconds() + i64::from(DEVIATION) * 60),
    )
}

/// One `object_list_element`: class, version, name, access rights.
fn list_element(o: &Object) -> Data {
    let attrs = (1..=o.attrs.keys().copied().max().unwrap_or(1).max(2))
        .map(|a| {
            let mode = if o.writable.contains(&a) { 3 } else { 1 };
            Data::Structure(vec![Data::Integer(a), Data::Enum(mode), Data::Null])
        })
        .collect();
    let methods = match o.class_id {
        ClassId::DISCONNECT_CONTROL => (1..=2)
            .map(|m| Data::Structure(vec![Data::Integer(m), Data::Enum(1)]))
            .collect(),
        _ => Vec::new(),
    };
    Data::Structure(vec![
        Data::LongUnsigned(o.class_id.0),
        Data::Unsigned(0),
        Data::OctetString(o.obis.0.to_vec()),
        Data::Structure(vec![Data::Array(attrs), Data::Array(methods)]),
    ])
}

/// The push setup: its own name, the logical device name, the energy, the
/// voltage and the clock, sent to a TCP destination.
fn push_setup_object() -> Object {
    let text = |s: &str| Data::OctetString(s.as_bytes().to_vec());
    Object::new(
        40,
        PUSH_SETUP.0,
        vec![
            (
                2,
                Data::Array(vec![
                    push_entry(40, PUSH_SETUP.0, 1),
                    push_entry(1, Obis::LDN.0, 2),
                    push_entry(3, [1, 0, 1, 8, 0, 255], 2),
                    push_entry(3, [1, 0, 32, 7, 0, 255], 2),
                    push_entry(8, Obis::CLOCK.0, 2),
                ]),
            ),
            (
                3,
                Data::Structure(vec![Data::Enum(0), text("127.0.0.1:4059"), Data::Enum(0)]),
            ),
        ],
    )
}

/// One entry of a push object list: attribute `attr` of the object, whole.
fn push_entry(class: u16, ln: [u8; 6], attr: i8) -> Data {
    Data::Structure(vec![
        Data::LongUnsigned(class),
        Data::OctetString(ln.to_vec()),
        Data::Integer(attr),
        Data::LongUnsigned(0),
    ])
}

fn lock(meter: &Mutex<Meter>) -> MutexGuard<'_, Meter> {
    meter.lock().unwrap_or_else(|p| p.into_inner())
}

/// A long answer being sent block by block.
struct Pending {
    invoke: u8,
    raw: Vec<u8>,
    sent: usize,
    block: u32,
    chunk: usize,
}

/// The state of one association: a stream has one for each client and
/// server address that talked on it.
#[derive(Default)]
struct Conn {
    associated: bool,
    client_pdu: usize,
    pending: Option<Pending>,
    /// The public client of an HLS meter: it reads the counter only.
    public: bool,
    /// The ciphered association.
    hls: Option<ConnHls>,
    /// A long Set or Action being taken block by block.
    incoming: Option<Incoming>,
    /// An answer that comes late ([`Meter::hold_answers`]).
    held: Option<Vec<u8>>,
}

/// A long request being taken.
struct Incoming {
    target: xdlms::Target,
    /// The last block taken.
    block: u32,
    raw: Vec<u8>,
}

/// An HLS association of a connection.
struct ConnHls {
    /// The client's system title.
    client: SystemTitle,
    protection: Protection,
    /// The client's challenge and the meter's.
    ctos: Vec<u8>,
    stoc: Vec<u8>,
    /// The conformance the meter granted.
    conformance: acse::Conformance,
    /// Pass 3 passed.
    authenticated: bool,
}

impl Conn {
    /// The next block of the pending answer.
    fn next_block(&mut self) -> Option<Vec<u8>> {
        let p = self.pending.as_mut()?;
        let end = (p.sent + p.chunk).min(p.raw.len());
        let part = p.raw.get(p.sent..end).unwrap_or(&[]).to_vec();
        p.sent = end;
        p.block += 1;
        let last = end >= p.raw.len();
        let out = xdlms::get_block_response(p.invoke, last, p.block, &part);
        if last {
            self.pending = None;
        }
        Some(out)
    }

    /// An answer of `raw` (a get result or a list body), in blocks when
    /// `whole` is longer than the PDU.
    fn answer(&mut self, meter: &Meter, invoke: u8, whole: Vec<u8>, raw: Vec<u8>) -> Vec<u8> {
        let limit = usize::from(meter.max_pdu).min(self.client_pdu);
        if whole.len() <= limit {
            return whole;
        }
        self.pending = Some(Pending {
            invoke,
            raw,
            sent: 0,
            block: 0,
            chunk: limit.saturating_sub(16).max(16),
        });
        self.next_block().unwrap_or(whole)
    }
}

/// The answer to an AARQ.
fn associate(meter: &mut Meter, conn: &mut Conn, apdu: &[u8]) -> Vec<u8> {
    let refuse = |m: &mut Meter, d: UserDiagnostic| {
        m.refused += 1;
        acse::aare(Err(d))
    };
    let info = match acse::parse_aarq(apdu) {
        Ok(i) => i,
        Err(e) => {
            debug!("dlms sim: AARQ: {e}");
            return refuse(meter, UserDiagnostic::NoReasonGiven);
        }
    };
    if !info.ln {
        return refuse(meter, UserDiagnostic::ContextNotSupported);
    }
    if conn.associated {
        meter.reassociations += 1;
    }
    conn.associated = false;
    conn.hls = None;
    conn.public = false;
    match (meter.hls.is_some(), info.mechanism) {
        (true, Some(Mechanism::HlsGmac)) => return associate_hls(meter, conn, info),
        (false, Some(Mechanism::HlsGmac)) | (true, Some(Mechanism::Lls)) => {
            return refuse(meter, UserDiagnostic::MechanismNotRecognised)
        }
        (true, None) => conn.public = true,
        (false, _) => {}
    }
    match (&meter.password, &info.auth) {
        (None, _) => {}
        (Some(_), Auth::None) => return refuse(meter, UserDiagnostic::AuthenticationRequired),
        (Some(p), Auth::Low(given)) if p.as_slice() != given.expose() => {
            return refuse(meter, UserDiagnostic::AuthenticationFailure)
        }
        (Some(_), Auth::Low(_)) => {}
        (Some(_), Auth::HlsGmac(_)) => {
            return refuse(meter, UserDiagnostic::MechanismNotRecognised)
        }
    }
    let conformance = opened(meter, conn, info.conformance, info.max_pdu);
    acse::aare(Ok((conformance, meter.max_pdu)))
}

/// The association is open: the conformance the meter grants.
fn opened(
    meter: &mut Meter,
    conn: &mut Conn,
    asked: acse::Conformance,
    client_pdu: u16,
) -> acse::Conformance {
    let mut offered = acse::PROPOSED;
    if !meter.lists && !meter.refuse_lists {
        offered = offered.without(acse::Conformance::MULTIPLE_REFERENCES);
    }
    if !meter.blocks {
        offered = offered
            .without(acse::Conformance::BLOCK_SET)
            .without(acse::Conformance::BLOCK_ACTION);
    }
    conn.associated = true;
    conn.client_pdu = match client_pdu {
        0 => usize::from(u16::MAX),
        n => usize::from(n),
    };
    conn.pending = None;
    meter.associations += 1;
    asked.and(offered)
}

/// The answer to an HLS GMAC AARQ: the glo-initiateRequest opened, the
/// challenge StoC and the meter's system title in the AARE.
fn associate_hls(meter: &mut Meter, conn: &mut Conn, info: acse::AarqInfo) -> Vec<u8> {
    let refuse = |m: &mut Meter, d: UserDiagnostic| {
        m.refused += 1;
        acse::aare(Err(d))
    };
    let Some(hls) = meter.hls.clone() else {
        return refuse(meter, UserDiagnostic::MechanismNotRecognised);
    };
    let Some(client) = info.title.filter(|_| info.ciphered) else {
        return refuse(meter, UserDiagnostic::CallingApTitle);
    };
    if !(8..=64).contains(&info.challenge.len()) {
        return refuse(meter, UserDiagnostic::AuthenticationFailure);
    }
    let Some(Ok((GloTag::InitiateRequest, protected))) = cipher::unwrap(&info.user_info) else {
        return refuse(meter, UserDiagnostic::NoReasonGiven);
    };
    let request = match cipher::open(&hls.keys, &client, protected) {
        Ok(o) if o.ic > meter.client_ic => o,
        Ok(o) => {
            debug!(
                "dlms sim: initiate counter {} not above {}",
                o.ic, meter.client_ic
            );
            return refuse(meter, UserDiagnostic::AuthenticationFailure);
        }
        Err(e) => {
            debug!("dlms sim: initiate: {e}");
            return refuse(meter, UserDiagnostic::AuthenticationFailure);
        }
    };
    meter.client_ic = request.ic;
    meter.client_ics.push(request.ic);
    let Some((asked, client_pdu)) = acse::parse_initiate_request(&request.plain) else {
        return refuse(meter, UserDiagnostic::NoReasonGiven);
    };
    let stoc = match meter.hls_fault {
        Some(HlsFault::EchoChallenge) => info.challenge.clone(),
        _ => match wyrm_core::rand::bytes::<16>() {
            Ok(stoc) => stoc.to_vec(),
            Err(_e) => return refuse(meter, UserDiagnostic::NoReasonGiven),
        },
    };
    let conformance = opened(meter, conn, asked, client_pdu);
    meter.server_ic += 1;
    let init = acse::initiate_response(conformance, meter.max_pdu);
    let protection = match meter.hls_fault {
        Some(HlsFault::OtherProtection) => Protection::Encrypted,
        _ => request.protection,
    };
    let Ok(mut sealed) = cipher::seal(&hls.keys, protection, &hls.title, meter.server_ic, &init)
    else {
        return refuse(meter, UserDiagnostic::NoReasonGiven);
    };
    if let (Some(HlsFault::BadTag), Some(last)) = (meter.hls_fault, sealed.last_mut()) {
        *last ^= 0x01;
    }
    conn.hls = Some(ConnHls {
        client,
        protection: request.protection,
        ctos: info.challenge,
        stoc: stoc.clone(),
        conformance,
        authenticated: false,
    });
    acse::aare_hls(
        &hls.title,
        &stoc,
        &cipher::wrap(GloTag::InitiateResponse, &sealed),
    )
}

/// The plain request of a glo APDU from the client of `conn` (its
/// counter above the last, the agreed protection).
fn unseal(meter: &mut Meter, conn: &Conn, apdu: &[u8]) -> Option<Vec<u8>> {
    let (hls, ch) = (meter.hls.as_ref()?, conn.hls.as_ref()?);
    let (tag, protected) = cipher::unwrap(apdu)?.ok()?;
    let o = cipher::open(&hls.keys, &ch.client, protected)
        .map_err(|e| debug!("dlms sim: request: {e}"))
        .ok()?;
    if o.ic <= meter.client_ic || o.protection != ch.protection {
        debug!("dlms sim: counter {} after {}", o.ic, meter.client_ic);
        return None;
    }
    if o.plain.first() != Some(&tag.plain()) {
        return None;
    }
    meter.client_ic = o.ic;
    meter.client_ics.push(o.ic);
    Some(o.plain)
}

/// The glo form of an answer on a ciphered association (an exception
/// stays plain).
fn seal_answer(meter: &mut Meter, conn: &Conn, out: Vec<u8>) -> Vec<u8> {
    let (Some(hls), Some(ch)) = (meter.hls.clone(), conn.hls.as_ref()) else {
        return out;
    };
    let Some(tag) = out.first().copied().and_then(GloTag::of_plain) else {
        return out;
    };
    let fault = meter.hls_fault;
    if fault == Some(HlsFault::Plain) {
        return out;
    }
    if fault != Some(HlsFault::OldCounter) {
        meter.server_ic += 1;
    }
    let protection = match (fault, ch.protection) {
        (Some(HlsFault::OtherProtection), Protection::Authenticated) => {
            Protection::AuthenticatedEncrypted
        }
        (Some(HlsFault::OtherProtection), _) => Protection::Authenticated,
        (_, agreed) => agreed,
    };
    match cipher::seal(&hls.keys, protection, &hls.title, meter.server_ic, &out) {
        Ok(mut sealed) => {
            if let (Some(HlsFault::BadTag), Some(last)) = (fault, sealed.last_mut()) {
                *last ^= 0x01;
            }
            cipher::wrap(tag, &sealed)
        }
        Err(_e) => out,
    }
}

/// HLS pass 3 (the client's answer to StoC) and 4 (the meter's to CtoS).
fn pass3(meter: &mut Meter, conn: &mut Conn, invoke: u8, args: Option<Data>) -> Vec<u8> {
    let (Some(hls), Some(ch)) = (meter.hls.clone(), conn.hls.as_mut()) else {
        return xdlms::action_response(invoke, ActionResult::ReadWriteDenied, None);
    };
    let good = match &args {
        Some(Data::OctetString(f)) => {
            cipher::check_hls_answer(&hls.keys, &ch.client, &ch.stoc, f).is_ok()
        }
        _ => false,
    };
    if !good {
        meter.refused += 1;
        return xdlms::action_response(invoke, ActionResult::ReadWriteDenied, None);
    }
    meter.server_ic += 1;
    let ctos = if meter.forge_hls_answer {
        vec![0; ch.ctos.len()]
    } else {
        ch.ctos.clone()
    };
    let ic = match meter.hls_fault {
        Some(HlsFault::OldAnswerCounter) => 0,
        _ => meter.server_ic,
    };
    match cipher::hls_answer(&hls.keys, &hls.title, ic, &ctos) {
        Ok(f) => {
            ch.authenticated = true;
            meter.authenticated += 1;
            xdlms::action_response(
                invoke,
                ActionResult::Success,
                Some(&Ok(Data::OctetString(f))),
            )
        }
        Err(_e) => xdlms::action_response(invoke, ActionResult::OtherReason, None),
    }
}

/// The InitiateRequest of a protected RLRQ, checked as the AARQ's was:
/// the client's keys and title, the agreed protection, a counter above
/// the last.
fn release_request(meter: &mut Meter, conn: &Conn, user: &[u8]) -> Option<()> {
    let (hls, ch) = (meter.hls.as_ref()?, conn.hls.as_ref()?);
    let Some(Ok((GloTag::InitiateRequest, protected))) = cipher::unwrap(user) else {
        return None;
    };
    let o = cipher::open(&hls.keys, &ch.client, protected)
        .map_err(|e| debug!("dlms sim: RLRQ: {e}"))
        .ok()?;
    if o.ic <= meter.client_ic || o.protection != ch.protection {
        debug!("dlms sim: RLRQ counter {} after {}", o.ic, meter.client_ic);
        return None;
    }
    acse::parse_initiate_request(&o.plain)?;
    meter.client_ic = o.ic;
    meter.client_ics.push(o.ic);
    Some(())
}

/// The answer to an RLRQ, `None` for one that is discarded. A ciphered
/// association (open or pending) is released by a protected RLRQ and
/// answers with its ciphered InitiateResponse; a plain RLRQ releases it
/// only without [`Meter::strict_release`].
fn release(meter: &mut Meter, conn: &mut Conn, apdu: &[u8]) -> Option<Vec<u8>> {
    let user = acse::read_rlrq(apdu).ok().and_then(|r| r.user_info);
    let out = match (&conn.hls, user) {
        (Some(ch), Some(user)) => {
            if release_request(meter, conn, &user).is_none() {
                meter.releases_refused += 1;
                return None;
            }
            meter.protected_releases += 1;
            let init = acse::initiate_response(ch.conformance, meter.max_pdu);
            acse::rlre(Some(&seal_answer(meter, conn, init)))
        }
        (Some(_), None) if meter.strict_release => {
            meter.releases_refused += 1;
            return None;
        }
        _ => acse::RLRE.to_vec(),
    };
    if conn.associated {
        meter.releases += 1;
    }
    conn.associated = false;
    conn.pending = None;
    conn.hls = None;
    conn.public = false;
    Some(out)
}

/// The answer to one APDU, `None` for none.
fn answer(meter: &Mutex<Meter>, conn: &mut Conn, apdu: &[u8]) -> Option<Vec<u8>> {
    let mut m = lock(meter);
    if m.silent {
        return None;
    }
    match apdu.first() {
        Some(0x60) => return Some(associate(&mut m, conn, apdu)),
        Some(&acse::RLRQ_TAG) => return release(&mut m, conn, apdu),
        _ => {}
    }
    if !conn.associated {
        return Some(xdlms::exception(
            StateError::ServiceNotAllowed,
            ExceptionService::OperationNotPossible,
        ));
    }
    m.requests += 1;
    if apdu.len() > usize::from(m.max_pdu) {
        m.too_long += 1;
        return Some(xdlms::exception(
            StateError::ServiceNotAllowed,
            ExceptionService::PduTooLong,
        ));
    }
    let out = if conn.hls.is_none() {
        serve_request(&mut m, conn, apdu)
    } else {
        let Some(plain) = unseal(&mut m, conn, apdu) else {
            return Some(xdlms::exception(
                StateError::ServiceNotAllowed,
                ExceptionService::OperationNotPossible,
            ));
        };
        let out = serve_request(&mut m, conn, &plain);
        seal_answer(&mut m, conn, out)
    };
    if m.lose_answers > 0 {
        m.lose_answers -= 1;
        return None;
    }
    if m.hold_answers > 0 {
        m.hold_answers -= 1;
        conn.held = Some(out);
        return None;
    }
    Some(out)
}

/// The plain answer to one plain request of an open association.
fn serve_request(m: &mut Meter, conn: &mut Conn, apdu: &[u8]) -> Vec<u8> {
    let not_allowed = || {
        xdlms::exception(
            StateError::ServiceNotAllowed,
            ExceptionService::OperationNotPossible,
        )
    };
    let request = match xdlms::parse_request(apdu) {
        Ok(r) => r,
        Err(e) => {
            debug!("dlms sim: request: {e}");
            return xdlms::exception(
                StateError::ServiceUnknown,
                ExceptionService::ServiceNotSupported,
            );
        }
    };
    // an HLS association does nothing but pass 3 until it passed it
    if conn.hls.as_ref().is_some_and(|h| !h.authenticated) {
        return match request {
            Request::Action {
                invoke,
                method,
                args,
            } if method.class_id == ClassId::ASSOCIATION_LN
                && method.obis == Obis::ASSOCIATION
                && method.method == 1 =>
            {
                pass3(m, conn, invoke, args)
            }
            _ => not_allowed(),
        };
    }
    // the public client of an HLS meter reads the counter, nothing else
    if conn.public {
        return match request {
            Request::Get { invoke, attr, .. } if attr.obis == INVOCATION_COUNTER => {
                xdlms::get_response(invoke, &m.read(&attr, None))
            }
            Request::Get { invoke, .. } => {
                xdlms::get_response(invoke, &Err(Refusal::from(AccessResult::ReadWriteDenied)))
            }
            _ => not_allowed(),
        };
    }
    match request {
        Request::Get {
            invoke,
            attr,
            access,
        } => {
            conn.pending = None;
            let result = m.read(&attr, access.as_ref());
            let whole = xdlms::get_response(invoke, &result);
            match result {
                Ok(d) => conn.answer(m, invoke, whole, d.to_bytes()),
                Err(_refused) => whole,
            }
        }
        Request::GetNext { invoke, block } => {
            m.next_requests += 1;
            match conn.pending.as_mut() {
                Some(p) if p.block == block => {
                    // each request has its own invoke id
                    p.invoke = invoke;
                    conn.next_block().unwrap_or_else(|| {
                        xdlms::exception(
                            StateError::ServiceNotAllowed,
                            ExceptionService::OperationNotPossible,
                        )
                    })
                }
                _ => xdlms::exception(
                    StateError::ServiceNotAllowed,
                    ExceptionService::OperationNotPossible,
                ),
            }
        }
        Request::GetList { invoke, attrs } => {
            m.list_requests += 1;
            if !m.lists || m.refuse_lists {
                return xdlms::exception(
                    StateError::ServiceUnknown,
                    ExceptionService::ServiceNotSupported,
                );
            }
            conn.pending = None;
            let results: Vec<GetResult> = attrs.iter().map(|a| m.read(a, None)).collect();
            let whole = xdlms::get_list_response(invoke, &results);
            conn.answer(m, invoke, whole, xdlms::list_body(&results))
        }
        Request::Set {
            invoke,
            attr,
            value,
        } => xdlms::set_response(invoke, m.write(&attr, value)),
        Request::Action {
            invoke,
            method,
            args,
        } => xdlms::action_response(invoke, m.act(&method, args), None),
        Request::FirstBlock {
            invoke,
            target,
            last,
            block,
            raw,
        } => {
            conn.incoming = None;
            if !m.blocks {
                return not_allowed();
            }
            m.blocks_in += 1;
            if block != 1 {
                return long_refused(invoke, target, block);
            }
            conn.incoming = Some(Incoming { target, block, raw });
            long_step(m, conn, invoke, last)
        }
        Request::Block {
            invoke,
            set,
            last,
            block,
            raw,
        } => {
            m.blocks_in += 1;
            let Some(inc) = conn.incoming.as_mut() else {
                return not_allowed();
            };
            let target = inc.target;
            if matches!(target, xdlms::Target::Set(_)) != set
                || block != inc.block + 1
                || inc.raw.len() + raw.len() > MAX_LONG
            {
                conn.incoming = None;
                return long_refused(invoke, target, block);
            }
            inc.block = block;
            inc.raw.extend_from_slice(&raw);
            long_step(m, conn, invoke, last)
        }
        Request::Unknown(..) => xdlms::exception(
            StateError::ServiceUnknown,
            ExceptionService::ServiceNotSupported,
        ),
    }
}

/// The answer to a block of a long request: the next is asked for, or
/// the request is done.
fn long_step(m: &mut Meter, conn: &mut Conn, invoke: u8, last: bool) -> Vec<u8> {
    let Some(inc) = (if last { conn.incoming.take() } else { None }) else {
        let (target, block) = conn
            .incoming
            .as_ref()
            .map_or((None, 0), |i| (Some(i.target), i.block));
        return match target {
            Some(xdlms::Target::Set(_)) => xdlms::set_block_response(invoke, block),
            _ => xdlms::action_block_response(invoke, block),
        };
    };
    let value = Data::from_bytes(&inc.raw);
    match (inc.target, value) {
        (xdlms::Target::Set(attr), Ok(v)) => {
            xdlms::set_last_response(invoke, m.write(&attr, v), inc.block)
        }
        (xdlms::Target::Set(_), Err(_)) => {
            xdlms::set_last_response(invoke, AccessResult::TypeUnmatched, inc.block)
        }
        (xdlms::Target::Action(method), Ok(v)) => {
            xdlms::action_response(invoke, m.act(&method, Some(v)), None)
        }
        (xdlms::Target::Action(_), Err(_)) => {
            xdlms::action_response(invoke, ActionResult::TypeUnmatched, None)
        }
    }
}

/// A block out of order: the long request is dropped.
fn long_refused(invoke: u8, target: xdlms::Target, block: u32) -> Vec<u8> {
    match target {
        xdlms::Target::Set(_) => {
            xdlms::set_last_response(invoke, AccessResult::BlockNumberInvalid, block)
        }
        xdlms::Target::Action(_) => {
            xdlms::action_response(invoke, ActionResult::LongActionAborted, None)
        }
    }
}

/// The HDLC state of one connection (window 1).
#[derive(Default)]
struct HdlcState {
    ns: u8,
    nr: u8,
    rx: Vec<u8>,
    tx: VecDeque<Vec<u8>>,
}

impl HdlcState {
    /// The next queued segment as a frame answering `to`.
    fn segment(&mut self, to: &Frame) -> Option<Frame> {
        let info = self.tx.pop_front()?;
        let control = Control::I {
            ns: self.ns,
            nr: self.nr,
        }
        .octet();
        self.ns = (self.ns + 1) & 7;
        Some(reply(to, control, !self.tx.is_empty(), info))
    }
}

fn reply(to: &Frame, control: u8, segmented: bool, info: Vec<u8>) -> Frame {
    Frame {
        segmented,
        dest: to.src,
        src: to.dest,
        control,
        info,
    }
}

/// The frames that answer one frame.
fn on_frame(meter: &Mutex<Meter>, conn: &mut Conn, st: &mut HdlcState, f: &Frame) -> Option<Frame> {
    let info_size = {
        let m = lock(meter);
        if m.silent {
            return None;
        }
        m.hdlc_info.max(16)
    };
    match Control::of(f.control) {
        Control::U(Ok(UFrame::Snrm)) => {
            *st = HdlcState::default();
            *conn = Conn::default();
            let info = hdlc::negotiation(info_size, info_size);
            Some(reply(f, UFrame::Ua.octet(), false, info))
        }
        Control::U(Ok(UFrame::Disc)) => {
            lock(meter).disconnects += 1;
            *st = HdlcState::default();
            *conn = Conn::default();
            Some(reply(f, UFrame::Ua.octet(), false, Vec::new()))
        }
        Control::I { ns, .. } if ns == st.nr => {
            st.nr = (st.nr + 1) & 7;
            st.rx.extend_from_slice(&f.info);
            if f.segmented {
                return Some(reply(
                    f,
                    Control::Rr { nr: st.nr }.octet(),
                    false,
                    Vec::new(),
                ));
            }
            let info = std::mem::take(&mut st.rx);
            let apdu = info.strip_prefix(&hdlc::LLC_REQUEST).unwrap_or(&info);
            let out = answer(meter, conn, apdu)?;
            let whole = [hdlc::LLC_RESPONSE.as_slice(), &out].concat();
            st.tx = whole.chunks(info_size).map(<[u8]>::to_vec).collect();
            st.segment(f)
        }
        Control::Rr { nr } if nr == st.ns => st.segment(f),
        _ => None,
    }
}

/// A notification of the meter as one HDLC UI frame from `server`.
fn hdlc_push(meter: &Mutex<Meter>, server: Option<hdlc::HdlcAddress>) -> Vec<u8> {
    let mut m = lock(meter);
    let client = u8::try_from(m.push_client).unwrap_or(0x7F);
    let apdu = m.notification();
    Frame {
        segmented: false,
        dest: hdlc::client_address(client),
        src: server.unwrap_or_else(|| hdlc::server_address(1, 0)),
        control: UFrame::Ui.octet(),
        info: [hdlc::LLC_RESPONSE.as_slice(), &apdu].concat(),
    }
    .encode()
}

/// A notification of the meter in a wrapper frame from the management
/// logical device.
fn wrapper_push(meter: &Mutex<Meter>) -> Option<Vec<u8>> {
    let mut m = lock(meter);
    let client = m.push_client;
    let apdu = m.notification();
    wrapper::wrap(1, client, &apdu)
}

/// A stream's ends: the simulator stopped, or a push asked for.
struct Signals {
    closed: watch::Receiver<bool>,
    push: watch::Receiver<u64>,
}

/// Send `frame`, once or as long as [`Meter::push_on`] says.
async fn send_push<S>(io: &mut S, meter: &Mutex<Meter>, frame: &[u8]) -> std::io::Result<()>
where
    S: AsyncWrite + Unpin,
{
    io.write_all(frame).await?;
    // many at a time: the reader must never find the stream empty
    let many = frame.repeat(64 * 1024 / frame.len().max(1));
    while lock(meter).push_on {
        io.write_all(&many).await?;
    }
    Ok(())
}

async fn serve_hdlc<S>(mut io: S, meter: Arc<Mutex<Meter>>, mut sig: Signals)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    // one link and one association for each client and server address
    let mut links: HashMap<(hdlc::HdlcAddress, hdlc::HdlcAddress), (Conn, HdlcState)> =
        HashMap::new();
    // the server address the client last talked to (a push's source)
    let mut server = None;
    let mut reader = FrameReader::default();
    let mut buf = vec![0u8; 4096];
    loop {
        let n = tokio::select! {
            r = io.read(&mut buf) => match r {
                Ok(0) | Err(_) => return,
                Ok(n) => n,
            },
            _ = sig.closed.changed() => return,
            r = sig.push.changed() => {
                if r.is_err() {
                    return;
                }
                let frame = hdlc_push(&meter, server);
                if send_push(&mut io, &meter, &frame).await.is_err() {
                    return;
                }
                continue;
            }
        };
        reader.push(buf.get(..n).unwrap_or(&[]));
        while let Some(f) = reader.next_frame() {
            let out = match f {
                Ok(f) => {
                    server = Some(f.dest);
                    let (conn, st) = links.entry((f.src, f.dest)).or_default();
                    on_frame(&meter, conn, st, &f)
                }
                Err(e) => {
                    debug!("dlms sim: hdlc: {e}");
                    None
                }
            };
            if let Some(out) = out {
                if io.write_all(&out.encode()).await.is_err() {
                    return;
                }
            }
        }
    }
}

async fn serve_wrapper<S>(mut io: S, meter: Arc<Mutex<Meter>>, mut sig: Signals)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    // one association for each client and server port
    let mut conns: HashMap<(u16, u16), Conn> = HashMap::new();
    let mut pending: Vec<u8> = Vec::new();
    let mut buf = vec![0u8; 4096];
    loop {
        let n = tokio::select! {
            r = io.read(&mut buf) => match r {
                Ok(0) | Err(_) => return,
                Ok(n) => n,
            },
            _ = sig.closed.changed() => return,
            r = sig.push.changed() => {
                if r.is_err() {
                    return;
                }
                if let Some(frame) = wrapper_push(&meter) {
                    if send_push(&mut io, &meter, &frame).await.is_err() {
                        return;
                    }
                }
                continue;
            }
        };
        pending.extend_from_slice(buf.get(..n).unwrap_or(&[]));
        while let Some(head) = pending
            .get(..wrapper::HEADER)
            .and_then(|h| <[u8; wrapper::HEADER]>::try_from(h).ok())
        {
            let h = match wrapper::Header::parse(&head) {
                Ok(h) => h,
                Err(e) => {
                    debug!("dlms sim: wrapper: {e}");
                    return;
                }
            };
            let end = wrapper::HEADER + usize::from(h.len);
            let Some(apdu) = pending.get(wrapper::HEADER..end).map(<[u8]>::to_vec) else {
                break;
            };
            pending.drain(..end);
            let conn = conns.entry((h.source, h.dest)).or_default();
            // an answer that was held goes out before this APDU's
            let late = conn.held.take();
            let out = answer(&meter, conn, &apdu);
            for a in late.into_iter().chain(out) {
                let Some(frame) = wrapper::wrap(h.dest, h.source, &a) else {
                    continue;
                };
                if io.write_all(&frame).await.is_err() {
                    return;
                }
            }
        }
    }
}

fn serve(stream: TcpStream, framing: Framing, meter: Arc<Mutex<Meter>>, sig: Signals) {
    if let Err(e) = stream.set_nodelay(true) {
        debug!("dlms sim: nodelay: {e}");
    }
    match framing {
        Framing::Hdlc => tokio::spawn(serve_hdlc(stream, meter, sig)),
        Framing::Wrapper => tokio::spawn(serve_wrapper(stream, meter, sig)),
    };
}

/// A running simulator; dropping it stops it and closes its connections.
pub struct Sim {
    addr: SocketAddr,
    meter: Arc<Mutex<Meter>>,
    closed: watch::Sender<bool>,
    push: watch::Sender<u64>,
    task: Option<JoinHandle<()>>,
}

impl Sim {
    /// Where it listens (a dialling meter: its own end).
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn meter(&self) -> MutexGuard<'_, Meter> {
        lock(&self.meter)
    }

    /// Send a data notification on every open connection.
    pub fn push(&self) {
        self.push.send_modify(|n| *n += 1);
    }

    /// Stop listening and close every connection.
    pub fn stop(&mut self) {
        if let Some(t) = self.task.take() {
            t.abort();
        }
        self.closed.send_modify(|c| *c = true);
    }
}

impl Drop for Sim {
    fn drop(&mut self) {
        self.stop();
    }
}

/// A meter listening on `listen` (`127.0.0.1:0` for a free port).
pub async fn spawn(listen: &str, framing: Framing, meter: Meter) -> std::io::Result<Sim> {
    let listener = TcpListener::bind(listen).await?;
    let addr = listener.local_addr()?;
    let meter = Arc::new(Mutex::new(meter));
    let (closed, rx) = watch::channel(false);
    let (push, push_rx) = watch::channel(0u64);
    let m = meter.clone();
    let task = tokio::spawn(async move {
        loop {
            match listener.accept().await {
                Ok((stream, _)) => {
                    let sig = Signals {
                        closed: rx.clone(),
                        push: push_rx.clone(),
                    };
                    serve(stream, framing, m.clone(), sig);
                }
                Err(e) => debug!("dlms sim: accept: {e}"),
            }
        }
    });
    Ok(Sim {
        addr,
        meter,
        closed,
        push,
        task: Some(task),
    })
}

/// A meter that dials `target` (a listener of the link) and answers there.
pub async fn dial(target: SocketAddr, framing: Framing, meter: Meter) -> std::io::Result<Sim> {
    let stream = TcpStream::connect(target).await?;
    let addr = stream.local_addr()?;
    let meter = Arc::new(Mutex::new(meter));
    let (closed, rx) = watch::channel(false);
    let (push, push_rx) = watch::channel(0u64);
    let sig = Signals {
        closed: rx,
        push: push_rx,
    };
    serve(stream, framing, meter.clone(), sig);
    Ok(Sim {
        addr,
        meter,
        closed,
        push,
        task: None,
    })
}

/// A meter that only pushes: dial `target`, send one data notification,
/// hang up. The meter is changed (its counter moved on).
pub async fn push_once(
    target: SocketAddr,
    framing: Framing,
    meter: &Mutex<Meter>,
) -> std::io::Result<()> {
    let mut stream = TcpStream::connect(target).await?;
    let frame = match framing {
        Framing::Hdlc => Some(hdlc_push(meter, None)),
        Framing::Wrapper => wrapper_push(meter),
    };
    let frame = frame.ok_or_else(|| std::io::Error::other("notification too long"))?;
    stream.write_all(&frame).await?;
    stream.shutdown().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_start_is_the_first_of_december() {
        let dt = DateTime::parse(&DateTime::from_utc(PROFILE_START, Some(0), 0));
        assert_eq!(dt.map(|d| d.iso()).as_deref(), Some("2026-12-01T00:00:00Z"));
    }

    #[test]
    fn range_of_the_profile() {
        let from = DateTime::parse_iso("2026-12-01T01:00:00Z").unwrap();
        let to = DateTime::parse_iso("2026-12-01T02:00:00Z").unwrap();
        let rows = Meter::buffer(Some(&xdlms::range_access(from, to)));
        assert_eq!(rows.items().map(<[Data]>::len), Some(5));
        // the meter's wall time: 02:00 local is 01:00 UTC
        let from = DateTime::parse_iso("2026-12-01T02:00:00").unwrap();
        let rows = Meter::buffer(Some(&xdlms::range_access(from, to)));
        assert_eq!(rows.items().map(<[Data]>::len), Some(5));
    }
}
