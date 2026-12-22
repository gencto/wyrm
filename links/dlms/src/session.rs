//! One byte stream to meters (a TCP connection, a serial line, a meter that
//! dialled in) with its framing ([`Framing`]: the IEC 62056-47 wrapper or
//! HDLC) and the associations opened on it, one per `(client, server,
//! physical)` address ([`Key`]).
//!
//! Every request carries a fresh invoke id; an answer with another one
//! (late, after a timeout) is skipped and counted. HDLC checks N(S)/N(R),
//! acknowledges segments with RR and sends long APDUs in segments. A long
//! Get answer comes in blocks (`Get-Request-Next`), joined here.
//!
//! An association is opened when first needed and kept until it is
//! released, the stream breaks, or a request goes unanswered or is
//! answered with what does not fit. Such an association is in doubt: the
//! meter may still hold it. Over HDLC the SNRM of the next request ends
//! it; over the wrapper nothing does, so the link releases it (one try
//! within the timeout, protected when it is ciphered) before it forgets
//! it and reports the failure. The stream stays open: other meters share
//! it. An answer that comes late is told by what it is: only an RLRE
//! answers an RLRQ, only an AARE an AARQ, only the invoke id a request.
//!
//! An HLS GMAC association ([`Auth::HlsGmac`]) is ciphered: the client's
//! invocation counter is read through the public client (or kept here),
//! the AARQ carries a glo-initiateRequest and the challenge CtoS, the
//! AARE the meter's system title and its challenge StoC, then pass 3 and
//! 4 (`reply_to_HLS_authentication` of the current association) prove
//! both sides hold the keys. Every request after it is a glo APDU, every
//! answer is checked (tag, protection, a growing counter) and opened.
//!
//! The release of a ciphered association is protected: its RLRQ carries
//! the glo-initiateRequest again, sealed with the next counter, and the
//! glo-initiateResponse of the RLRE is checked like every answer. Over
//! HDLC the link is closed (DISC) after it. An HLS association the meter
//! accepted but that failed after its AARE (pass 3, pass 4, an AARE the
//! client cannot read) is not established; the meter may hold it as
//! pending, so the client releases it the same way before it reports the
//! failure.
//!
//! The public client that reads the invocation counter is an association
//! like any other of the stream: one a meter of the connection holds open
//! is used and left open, else it is opened and released around the read.

use crate::acse::{self, Aare, Auth, Conformance, Counter, Hls, Rejection};
use crate::axdr::{AxdrError, Data};
use crate::cipher::{self, CipherError, GloTag, SystemTitle};
use crate::convert;
use crate::hdlc::{self, Control, Frame, FrameReader, HdlcAddress, Sizes, UFrame};
use crate::obis::{ClassId, Obis};
use crate::push::{self, Pushed, Sender};
use crate::wrapper::{self, WrapperError};
use crate::xdlms::{
    self, Access, AccessResult, ActionFailure, ActionResult, AttrRef, Exception, GetResult,
    MethodRef, Refusal, Response, ServiceError, XdlmsError,
};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::time::Instant;
use tracing::trace;
use wyrm_link_sdk::driver::Outcome;

/// A byte stream the link talks over.
pub trait Stream: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Stream for T {}

/// Blocks of one long Get answer at most.
pub const MAX_BLOCKS: u32 = 10_000;
/// Bytes of one long Get answer at most.
pub const MAX_ANSWER: usize = 16 << 20;
/// Attributes whose type a session keeps for writes at most (the
/// writable points' attributes, [`Session::remember_type`]).
pub const MAX_TYPES: usize = 4096;
/// The least raw data of one block a long request sends (a meter whose
/// PDU leaves less is sent blocks of this size and may refuse them).
pub const MIN_BLOCK: usize = 16;

/// How the APDUs travel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, wyrm_link_sdk::ParamEnum)]
pub enum Framing {
    /// IEC 62056-47 wrapper (TCP).
    Wrapper,
    /// IEC 62056-46 HDLC.
    Hdlc,
}

/// The addresses of one association.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    /// Client SAP (wPort of the wrapper, client address of HDLC).
    pub client: u16,
    /// Logical device (server wPort, HDLC upper address).
    pub server: u16,
    /// HDLC lower address (0 = none; not used by the wrapper).
    pub physical: u16,
}

/// Why a stream is gone.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Broken {
    /// A read or a write failed.
    #[error("{0}")]
    Io(std::io::ErrorKind),
    #[error("connection closed by the meter")]
    Closed,
    /// A wrapper header the link cannot follow.
    #[error(transparent)]
    Wrapper(#[from] WrapperError),
}

/// Why the meter refused to talk (the association or the HDLC link).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Refused {
    #[error("{0}")]
    Association(Rejection),
    #[error("HDLC: the meter answered the SNRM with DM (disconnected mode)")]
    Disconnected,
    /// HLS pass 3: the meter did not take the client's answer to its
    /// challenge (other keys or another system title).
    #[error("HLS: the meter refused the answer to its challenge: {0}")]
    ClientAnswer(ActionFailure),
    /// HLS pass 4: the meter's answer to the client's challenge does not
    /// match (other keys, or not the meter it claims to be).
    #[error("HLS: the meter's answer to the challenge does not match (wrong keys?)")]
    MeterAnswer,
    /// The AARE carries the client's own system title or challenge: an
    /// answer to it would prove nothing (a reflection).
    #[error("HLS: the meter sent the client's own system title or challenge back")]
    Reflected,
}

impl Refused {
    /// The meter refused the credentials, or they are not the meter's.
    pub fn authentication(&self) -> bool {
        match self {
            Refused::Association(r) => r.authentication(),
            Refused::ClientAnswer(_) | Refused::MeterAnswer | Refused::Reflected => true,
            Refused::Disconnected => false,
        }
    }
}

/// The meter answered, but not with what was asked.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Denial {
    /// A `Data-Access-Result` (a Get or a Set).
    #[error("{0}")]
    Access(Refusal),
    /// An `Action-Result`.
    #[error("{0}")]
    Action(ActionFailure),
    #[error("{0}")]
    Exception(Exception),
    #[error("{0}")]
    Service(ServiceError),
    /// The request is longer than the meter takes (not sent).
    #[error("request of {len} bytes, longer than the meter takes ({max})")]
    TooLong { len: usize, max: u16 },
}

/// An answer that does not fit the request (or a request the framing
/// cannot carry).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ProtocolError {
    #[error(transparent)]
    Xdlms(#[from] XdlmsError),
    /// A list answer that came in blocks.
    #[error(transparent)]
    Axdr(#[from] AxdrError),
    /// The value of one attribute that came in blocks.
    #[error("{attr}: {err}")]
    Value { attr: AttrRef, err: AxdrError },
    #[error("AARE: {0}")]
    Aare(#[from] acse::AcseError),
    #[error("RLRE: {0}")]
    Rlre(acse::AcseError),
    #[error("HDLC: no link")]
    NoLink,
    #[error("HDLC client address {0} > 127")]
    ClientAddress(u16),
    #[error("HDLC: the meter sent {}: the link is down", frame_name(*.0))]
    LinkDown(std::result::Result<UFrame, u8>),
    #[error("HDLC: answer too long")]
    HdlcTooLong,
    #[error("APDU too long for the wrapper")]
    WrapperTooLong,
    #[error("answer too long")]
    TooLong,
    #[error("first block is {0}")]
    FirstBlock(u32),
    #[error("block {got} after block {after}")]
    BlockOrder { got: u32, after: u32 },
    /// The meter took another block of a long request than was sent.
    #[error("block {got} taken where block {sent} was sent")]
    BlockTaken { got: u32, sent: u32 },
    /// A long request's value is longer than the blocks may carry.
    #[error("request too long for {MAX_BLOCKS} blocks")]
    RequestTooLong,
    #[error("{results} results for {attrs} attributes")]
    ListLength { results: usize, attrs: usize },
    #[error("unexpected answer: {0}")]
    Unexpected(&'static str),
    #[error(transparent)]
    Cipher(#[from] CipherError),
    /// A plain APDU on a ciphered association (other than an exception).
    #[error("a plain {0} on a ciphered association")]
    NotCiphered(&'static str),
    #[error("no random source for the HLS challenge")]
    NoRandomness,
}

fn frame_name(f: std::result::Result<UFrame, u8>) -> &'static str {
    match f {
        Ok(f) => f.name(),
        Err(_) => "an unnumbered frame",
    }
}

/// What a request failed of; [`SessionError::driver`] maps it to the node
/// that fails.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SessionError {
    /// The stream is gone (closed, an I/O error, a framing it cannot
    /// follow).
    #[error("{0}")]
    Broken(Broken),
    /// No answer in time.
    #[error("no answer within {0:?}")]
    Timeout(Duration),
    /// The meter refused the association (or the HDLC link).
    #[error("{0}")]
    Refused(Refused),
    /// The meter answered, but not with the value (a data access result,
    /// an exception).
    #[error("{0}")]
    Access(Denial),
    /// An answer that does not fit the request.
    #[error("{0}")]
    Protocol(ProtocolError),
}

impl From<ProtocolError> for SessionError {
    fn from(e: ProtocolError) -> Self {
        SessionError::Protocol(e)
    }
}

impl From<Broken> for SessionError {
    fn from(e: Broken) -> Self {
        SessionError::Broken(e)
    }
}

impl From<CipherError> for SessionError {
    fn from(e: CipherError) -> Self {
        SessionError::Protocol(ProtocolError::Cipher(e))
    }
}

impl From<Denial> for SessionError {
    fn from(e: Denial) -> Self {
        SessionError::Access(e)
    }
}

impl SessionError {
    /// The node that fails: a broken stream is the connection's, an
    /// unanswered or refused request the device's, a refused value the
    /// point's.
    pub fn driver(&self) -> wyrm_link_sdk::driver::DriverError {
        use wyrm_link_sdk::driver::DriverError;
        match self {
            SessionError::Broken(_) => DriverError::Transport(self.to_string()),
            SessionError::Access(_) => DriverError::Point(self.to_string()),
            SessionError::Timeout(_) | SessionError::Refused(_) | SessionError::Protocol(_) => {
                DriverError::Device(self.to_string())
            }
        }
    }
}

type Result<T> = std::result::Result<T, SessionError>;

fn broken(e: std::io::Error) -> SessionError {
    SessionError::Broken(Broken::Io(e.kind()))
}

/// An open association.
struct Assoc {
    auth: Auth,
    proposed_max_pdu: u16,
    conformance: Conformance,
    /// The longest APDU the server takes.
    max_pdu: u16,
    /// The server refused a with-list Get once: Normal from then on.
    no_lists: bool,
    /// The ciphering of an HLS association.
    cipher: Option<Ciphered>,
}

/// The ciphering of an open HLS association.
struct Ciphered {
    hls: Arc<Hls>,
    /// The meter's system title (the IV of what it sends).
    server: SystemTitle,
    /// The client's next invocation counter.
    next_ic: u32,
    /// The meter's last invocation counter.
    server_ic: u32,
}

/// What the release of a ciphered association needs: the keys its RLRQ is
/// sealed with and what its RLRE is checked against.
struct Leaving {
    hls: Arc<Hls>,
    /// The longest APDU the AARQ proposed (the InitiateRequest again).
    max_pdu: u16,
    /// The meter's system title and its last invocation counter; `None`
    /// when its AARE could not be read (the RLRE is then not checked).
    server: Option<(SystemTitle, u32)>,
}

impl Leaving {
    /// Check the user information of the RLRE as every answer of the
    /// association: a glo-initiateResponse of the meter with the agreed
    /// protection and a counter above its last. An RLRE without user
    /// information is taken (the field is optional).
    fn check(&self, rlre: &acse::Release) -> Result<()> {
        let (Some(user), Some((server, last))) = (rlre.user_info.as_deref(), self.server) else {
            return Ok(());
        };
        let (tag, protected) = cipher::unwrap(user).ok_or(SessionError::Protocol(
            ProtocolError::NotCiphered("InitiateResponse"),
        ))??;
        let opened = cipher::open(&self.hls.keys, &server, protected)?;
        if opened.protection != self.hls.protection {
            return Err(CipherError::Protection {
                got: opened.protection,
                want: self.hls.protection,
            }
            .into());
        }
        if opened.ic <= last {
            return Err(CipherError::Replay {
                got: opened.ic,
                last,
            }
            .into());
        }
        if tag != GloTag::InitiateResponse || opened.plain.first() != Some(&tag.plain()) {
            return Err(CipherError::Malformed("glo-initiateResponse").into());
        }
        Ok(())
    }
}

/// Whether the meter may hold the association after this failure of an
/// HLS association whose AARQ it answered: not when it refused the AARQ,
/// and nobody is told when the stream is gone or the meter is silent.
fn left_pending(e: &SessionError) -> bool {
    match e {
        SessionError::Broken(_) | SessionError::Timeout(_) => false,
        SessionError::Refused(Refused::Association(_) | Refused::Disconnected) => false,
        SessionError::Refused(_) | SessionError::Access(_) | SessionError::Protocol(_) => true,
    }
}

/// The highest next counter a kept counter ([`Counter::Kept`]) of this
/// process has reached: a new stream starts above it even within the
/// clock's step, whatever the meter.
static KEPT: AtomicU32 = AtomicU32::new(0);

/// The client SAP of the public client (reads the invocation counter).
pub const PUBLIC_CLIENT: u16 = 16;

/// The control octet of an unnumbered information frame without the
/// poll/final bit.
const UI_NO_POLL: u8 = 0x03;

/// An HDLC link to one server address (after its UA).
#[derive(Debug, Clone, Copy)]
struct Link {
    sizes: Sizes,
    ns: u8,
    nr: u8,
    /// The client's and the server's address of the link.
    me: HdlcAddress,
    them: HdlcAddress,
}

/// How an association is opened: who and with what.
#[derive(Debug, Clone, PartialEq)]
pub struct Login {
    pub key: Key,
    pub auth: Auth,
    /// The longest APDU the client takes (proposed in the AARQ).
    pub max_pdu: u16,
}

/// Counts of a stream, for the `sessions` action and diagnostics.
#[derive(Debug, Clone, Copy, Default)]
pub struct Stats {
    pub frames_in: u64,
    pub frames_out: u64,
    pub late: u64,
    pub bad_frames: u64,
    /// Data notifications that came.
    pub pushes: u64,
    /// Data notifications dropped before a poll took them.
    pub pushes_dropped: u64,
    /// Releases of an association in doubt (after a request of it went
    /// unanswered or was answered with what does not fit).
    pub doubt_releases: u64,
}

/// The wrapper's frames from a byte stream, whole frames only (a read cut
/// by a timeout leaves the rest in the buffer).
#[derive(Debug, Default)]
struct WrapReader {
    buf: Vec<u8>,
}

impl WrapReader {
    fn next_frame(
        &mut self,
    ) -> Option<std::result::Result<(wrapper::Header, Vec<u8>), WrapperError>> {
        let head: [u8; wrapper::HEADER] = self.buf.get(..wrapper::HEADER)?.try_into().ok()?;
        let h = match wrapper::Header::parse(&head) {
            Ok(h) => h,
            Err(e) => return Some(Err(e)),
        };
        let end = wrapper::HEADER + usize::from(h.len);
        if self.buf.len() < end {
            return None;
        }
        // the frame's bytes become the APDU: what follows moves to a
        // buffer of its own (usually nothing), the header is cut off
        let rest = self.buf.split_off(end);
        let mut apdu = std::mem::replace(&mut self.buf, rest);
        apdu.drain(..wrapper::HEADER);
        Some(Ok((h, apdu)))
    }
}

/// The type a write takes for one attribute, and the scaler a poll
/// applied to it.
#[derive(Debug)]
struct Written {
    template: Data,
    scaler: i8,
}

/// A stream with its framing and associations.
pub struct Session {
    io: Box<dyn Stream>,
    framing: Framing,
    timeout: Duration,
    hdlc: FrameReader,
    wrap: WrapReader,
    links: HashMap<Key, Link>,
    assocs: HashMap<Key, Assoc>,
    invoke: u8,
    pub stats: Stats,
    outcomes: Vec<Outcome>,
    /// Why the stream is gone, once it is.
    dead: Option<Broken>,
    /// The type of the last value a poll read of each writable point's
    /// attribute and the scaler applied to it: a write takes the type and
    /// undoes the scaler. At most [`MAX_TYPES`].
    types: HashMap<(Key, AttrRef), Written>,
    /// The bytes of the frames being sent (kept between frames).
    tx: Vec<u8>,
    /// The next free client invocation counter of each HLS key, across
    /// its associations on this stream: no association starts below it.
    counters: HashMap<Key, u32>,
    /// Data notifications that came, until a poll takes them (at most
    /// [`push::MAX_KEPT`]).
    pushes: VecDeque<Pushed>,
}

impl Session {
    pub fn new(io: Box<dyn Stream>, framing: Framing, timeout: Duration) -> Self {
        Session {
            io,
            framing,
            timeout,
            hdlc: FrameReader::default(),
            wrap: WrapReader::default(),
            links: HashMap::new(),
            assocs: HashMap::new(),
            invoke: 0,
            stats: Stats::default(),
            outcomes: Vec::new(),
            dead: None,
            types: HashMap::new(),
            tx: Vec::new(),
            counters: HashMap::new(),
            pushes: VecDeque::new(),
        }
    }

    pub fn framing(&self) -> Framing {
        self.framing
    }

    pub fn timeout(&self) -> Duration {
        self.timeout
    }

    /// Why the stream is gone, if it is.
    pub fn dead(&self) -> Option<&Broken> {
        self.dead.as_ref()
    }

    pub fn take_outcomes(&mut self) -> Vec<Outcome> {
        std::mem::take(&mut self.outcomes)
    }

    /// The type a write of `attr` through `key` takes (that of the last
    /// value a poll read) and the scaler the poll applied.
    pub fn write_type(&self, key: Key, attr: &AttrRef) -> Option<(&Data, i8)> {
        self.types
            .get(&(key, *attr))
            .map(|w| (&w.template, w.scaler))
    }

    /// Keep the type of `d`, read of `attr` through `key` and scaled by
    /// `scaler`, for a write (a writable point's poll). Nothing is built
    /// while the kept type still fits; a value too large to keep the type
    /// of, or a new attribute beyond [`MAX_TYPES`], is not kept.
    pub fn remember_type(&mut self, key: Key, attr: AttrRef, d: &Data, scaler: i8) {
        if let Some(w) = self.types.get_mut(&(key, attr)) {
            w.scaler = scaler;
            if !convert::fits_template(&w.template, d) {
                match convert::type_template(d) {
                    Some(t) => w.template = t,
                    None => {
                        self.types.remove(&(key, attr));
                    }
                }
            }
            return;
        }
        if self.types.len() >= MAX_TYPES {
            trace!("{attr}: {MAX_TYPES} types kept, this one is not");
            return;
        }
        if let Some(template) = convert::type_template(d) {
            self.types.insert((key, attr), Written { template, scaler });
        }
    }

    /// Whether the association of `key` is open.
    pub fn associated(&self, key: &Key) -> bool {
        self.assocs.contains_key(key)
    }

    fn next_invoke(&mut self) -> u8 {
        self.invoke = (self.invoke + 1) & 0x0F;
        self.invoke
    }

    fn fail(&mut self, e: SessionError) -> SessionError {
        if let SessionError::Broken(why) = &e {
            self.dead.get_or_insert_with(|| why.clone());
        }
        e
    }

    /// Write `self.tx` (the frame built there).
    async fn write_tx(&mut self) -> Result<()> {
        let tx = std::mem::take(&mut self.tx);
        let r = self.write(&tx).await;
        self.tx = tx;
        r
    }

    async fn write(&mut self, bytes: &[u8]) -> Result<()> {
        self.io.write_all(bytes).await.map_err(broken)?;
        self.io.flush().await.map_err(broken)?;
        self.stats.frames_out += 1;
        Ok(())
    }

    /// Read more bytes into the frame readers.
    async fn fill(&mut self) -> Result<()> {
        let mut chunk = [0u8; 2048];
        let n = self.io.read(&mut chunk).await.map_err(broken)?;
        let Some(got) = chunk.get(..n).filter(|g| !g.is_empty()) else {
            return Err(SessionError::Broken(Broken::Closed));
        };
        match self.framing {
            Framing::Hdlc => self.hdlc.push(got),
            Framing::Wrapper => self.wrap.buf.extend_from_slice(got),
        }
        Ok(())
    }

    // ---- HDLC ------------------------------------------------------------

    /// The client's and the server's address of `key`.
    fn hdlc_addresses(key: &Key) -> Result<(HdlcAddress, HdlcAddress)> {
        Ok((
            hdlc::client_address(client_octet(key)?),
            hdlc::server_address(key.server, key.physical),
        ))
    }

    /// The next frame from `them` to `me`; others are skipped, broken ones
    /// counted.
    async fn hdlc_frame(&mut self, me: HdlcAddress, them: HdlcAddress) -> Result<Frame> {
        loop {
            while let Some(f) = self.hdlc.next_frame() {
                match f {
                    Ok(f) if self.hdlc_push(&f) => {}
                    Ok(f) if f.dest == me && f.src == them => {
                        self.stats.frames_in += 1;
                        return Ok(f);
                    }
                    Ok(_) => self.stats.late += 1,
                    Err(e) => {
                        trace!("hdlc: {e}");
                        self.stats.bad_frames += 1;
                    }
                }
            }
            self.fill().await?;
        }
    }

    /// Send one frame from `me` to `them` whose information field is the
    /// pieces of `info`.
    async fn hdlc_send(
        &mut self,
        (me, them): (HdlcAddress, HdlcAddress),
        control: u8,
        segmented: bool,
        info: &[&[u8]],
    ) -> Result<()> {
        self.tx.clear();
        hdlc::encode_into(&mut self.tx, segmented, them, me, control, info);
        self.write_tx().await
    }

    /// The link of `key` (after its UA).
    fn hdlc_link(&self, key: &Key) -> Result<Link> {
        self.links
            .get(key)
            .copied()
            .ok_or(SessionError::Protocol(ProtocolError::NoLink))
    }

    /// SNRM → UA: the link of `key` is up with the agreed sizes.
    async fn hdlc_connect(&mut self, key: &Key) -> Result<()> {
        if self.links.contains_key(key) {
            return Ok(());
        }
        let (me, them) = Self::hdlc_addresses(key)?;
        let proposed = Sizes {
            tx: hdlc::MAX_INFO,
            rx: hdlc::MAX_INFO,
        };
        let info = hdlc::negotiation(proposed.tx, proposed.rx);
        self.hdlc_send((me, them), UFrame::Snrm.octet(), false, &[&info])
            .await?;
        loop {
            let f = self.hdlc_frame(me, them).await?;
            match Control::of(f.control) {
                Control::U(Ok(UFrame::Ua)) => {
                    let link = Link {
                        sizes: Sizes::agreed(proposed, &f.info),
                        ns: 0,
                        nr: 0,
                        me,
                        them,
                    };
                    self.links.insert(*key, link);
                    return Ok(());
                }
                Control::U(Ok(UFrame::Dm)) => {
                    return Err(SessionError::Refused(Refused::Disconnected))
                }
                _ => self.stats.late += 1,
            }
        }
    }

    /// Send one APDU as I-frames (segments acknowledged one by one), each
    /// encoded straight from the LLC header and the APDU.
    async fn hdlc_send_apdu(&mut self, key: &Key, apdu: &[u8]) -> Result<()> {
        let mut link = self.hdlc_link(key)?;
        let llc = hdlc::LLC_REQUEST.as_slice();
        let total = llc.len() + apdu.len();
        let size = link.sizes.tx.max(1);
        let mut start = 0;
        while start < total {
            let end = (start + size).min(total);
            let head = llc
                .get(start.min(llc.len())..end.min(llc.len()))
                .unwrap_or(&[]);
            let body = apdu
                .get(start.saturating_sub(llc.len())..end.saturating_sub(llc.len()))
                .unwrap_or(&[]);
            let more = end < total;
            let control = Control::I {
                ns: link.ns,
                nr: link.nr,
            }
            .octet();
            self.hdlc_send((link.me, link.them), control, more, &[head, body])
                .await?;
            link.ns = (link.ns + 1) & 7;
            if more {
                // window 1: the server acknowledges each segment
                loop {
                    let f = self.hdlc_frame(link.me, link.them).await?;
                    match Control::of(f.control) {
                        Control::Rr { nr } if nr == link.ns => break,
                        Control::U(u) => return Err(self.hdlc_lost(key, u)),
                        _ => self.stats.late += 1,
                    }
                }
            }
            self.links.insert(*key, link);
            start = end;
        }
        Ok(())
    }

    /// The server left the link (DM, DISC, FRMR).
    fn hdlc_lost(&mut self, key: &Key, frame: std::result::Result<UFrame, u8>) -> SessionError {
        self.links.remove(key);
        self.assocs.remove(key);
        SessionError::Protocol(ProtocolError::LinkDown(frame))
    }

    /// One APDU from I-frames (segments joined, each acknowledged).
    async fn hdlc_recv_apdu(&mut self, key: &Key) -> Result<Vec<u8>> {
        let mut info = Vec::new();
        loop {
            let mut link = self.hdlc_link(key)?;
            let f = self.hdlc_frame(link.me, link.them).await?;
            match Control::of(f.control) {
                Control::I { ns, .. } if ns == link.nr => {
                    link.nr = (link.nr + 1) & 7;
                    self.links.insert(*key, link);
                    if info.is_empty() {
                        info = f.info;
                    } else {
                        info.extend_from_slice(&f.info);
                    }
                    if info.len() > MAX_ANSWER {
                        return Err(SessionError::Protocol(ProtocolError::HdlcTooLong));
                    }
                    if !f.segmented {
                        break;
                    }
                    let rr = Control::Rr { nr: link.nr }.octet();
                    self.hdlc_send((link.me, link.them), rr, false, &[]).await?;
                }
                Control::U(u @ Ok(UFrame::Dm | UFrame::Disc | UFrame::Frmr)) => {
                    return Err(self.hdlc_lost(key, u))
                }
                // a repeated or late frame, or an RR
                _ => self.stats.late += 1,
            }
        }
        if info.starts_with(&hdlc::LLC_RESPONSE) {
            info.drain(..hdlc::LLC_RESPONSE.len());
        }
        Ok(info)
    }

    /// Keep `f` when it is a data notification (an unnumbered information
    /// frame, to any client): whether it was one.
    fn hdlc_push(&mut self, f: &Frame) -> bool {
        let ui = matches!(
            Control::of(f.control),
            Control::U(Ok(UFrame::Ui) | Err(UI_NO_POLL))
        );
        if !ui {
            return false;
        }
        let apdu = f
            .info
            .strip_prefix(&hdlc::LLC_RESPONSE)
            .or_else(|| f.info.strip_prefix(&hdlc::LLC_REQUEST))
            .unwrap_or(&f.info);
        if !push::is_push(apdu) {
            return false;
        }
        let apdu = apdu.to_vec();
        self.keep_push(Sender::Hdlc(f.src), apdu);
        true
    }

    // ---- wrapper -----------------------------------------------------------

    async fn wrap_recv_apdu(&mut self, key: &Key) -> Result<Vec<u8>> {
        loop {
            while let Some(f) = self.wrap.next_frame() {
                let (h, apdu) = f.map_err(|e| SessionError::Broken(Broken::Wrapper(e)))?;
                if push::is_push(&apdu) {
                    self.keep_push(Sender::Wrapper(h.source), apdu);
                    continue;
                }
                if h.source == key.server && h.dest == key.client {
                    self.stats.frames_in += 1;
                    return Ok(apdu);
                }
                self.stats.late += 1;
            }
            self.fill().await?;
        }
    }

    // ---- pushes ------------------------------------------------------------

    /// Keep a data notification; beyond [`push::MAX_KEPT`] the oldest goes.
    fn keep_push(&mut self, from: Sender, apdu: Vec<u8>) {
        self.stats.frames_in += 1;
        self.stats.pushes += 1;
        if self.pushes.len() >= push::MAX_KEPT {
            self.pushes.pop_front();
            self.stats.pushes_dropped += 1;
        }
        self.pushes.push_back(Pushed {
            from,
            apdu,
            at_us: wyrm_core::clock::now_us(),
        });
    }

    /// Take the whole frames read so far while no request waits: data
    /// notifications are kept, anything else is late.
    fn sift(&mut self) {
        match self.framing {
            Framing::Hdlc => {
                while let Some(f) = self.hdlc.next_frame() {
                    match f {
                        Ok(f) if self.hdlc_push(&f) => {}
                        Ok(_) => self.stats.late += 1,
                        Err(e) => {
                            trace!("hdlc: {e}");
                            self.stats.bad_frames += 1;
                        }
                    }
                }
            }
            Framing::Wrapper => {
                while let Some(f) = self.wrap.next_frame() {
                    match f {
                        Ok((h, apdu)) if push::is_push(&apdu) => {
                            self.keep_push(Sender::Wrapper(h.source), apdu);
                        }
                        Ok(_) => self.stats.late += 1,
                        Err(e) => {
                            self.fail(SessionError::Broken(Broken::Wrapper(e)));
                            return;
                        }
                    }
                }
            }
        }
    }

    /// Read what the meter sent since the last request, without waiting:
    /// the data notifications are kept. A stream that ended is marked
    /// broken once what it sent before is read.
    pub async fn drain(&mut self) {
        loop {
            self.sift();
            if self.dead.is_some() {
                return;
            }
            // an elapsed zero timeout: nothing more is there now
            let Ok(read) = tokio::time::timeout(Duration::ZERO, self.fill()).await else {
                return;
            };
            if let Err(e) = read {
                self.fail(e);
                return;
            }
        }
    }

    /// Wait until a data notification came (bounded by the caller): the
    /// first one kept.
    pub async fn wait_push(&mut self) -> Result<&Pushed> {
        loop {
            self.check_alive()?;
            self.sift();
            if !self.pushes.is_empty() {
                break;
            }
            if let Err(e) = self.fill().await {
                return Err(self.fail(e));
            }
        }
        self.pushes
            .front()
            .ok_or(SessionError::Protocol(ProtocolError::Unexpected("no push")))
    }

    /// Take the kept notifications whose sender `from` takes; the others
    /// stay.
    pub fn take_pushes(&mut self, from: impl Fn(&Sender) -> bool) -> Vec<Pushed> {
        let (taken, kept): (Vec<Pushed>, Vec<Pushed>) =
            self.pushes.drain(..).partition(|p| from(&p.from));
        self.pushes = kept.into();
        taken
    }

    // ---- APDUs -------------------------------------------------------------

    async fn send_apdu(&mut self, key: &Key, apdu: &[u8]) -> Result<()> {
        match self.framing {
            Framing::Hdlc => {
                self.hdlc_connect(key).await?;
                self.hdlc_send_apdu(key, apdu).await
            }
            Framing::Wrapper => {
                self.tx.clear();
                if !wrapper::wrap_into(&mut self.tx, key.client, key.server, apdu) {
                    return Err(SessionError::Protocol(ProtocolError::WrapperTooLong));
                }
                self.write_tx().await
            }
        }
    }

    async fn recv_apdu(&mut self, key: &Key) -> Result<Vec<u8>> {
        match self.framing {
            Framing::Hdlc => self.hdlc_recv_apdu(key).await,
            Framing::Wrapper => self.wrap_recv_apdu(key).await,
        }
    }

    /// The error of a stream that is gone.
    fn check_alive(&self) -> Result<()> {
        match &self.dead {
            Some(why) => Err(SessionError::Broken(why.clone())),
            None => Ok(()),
        }
    }

    /// The result of an exchange bounded by the timeout. A timeout or a
    /// protocol error forgets the association (and the HDLC link) of
    /// `key`, so the next request opens it again; a broken stream stays
    /// broken.
    fn settle<T>(
        &mut self,
        key: &Key,
        r: std::result::Result<Result<T>, tokio::time::error::Elapsed>,
    ) -> Result<T> {
        self.settle_doubt(key, r).0
    }

    /// [`Session::settle`], and the association it forgot: the meter may
    /// still hold that one ([`Session::end_doubt`]).
    fn settle_doubt<T>(
        &mut self,
        key: &Key,
        r: std::result::Result<Result<T>, tokio::time::error::Elapsed>,
    ) -> (Result<T>, Option<Assoc>) {
        let r = r.unwrap_or(Err(SessionError::Timeout(self.timeout)));
        let mut doubt = None;
        if let Err(e) = &r {
            if matches!(e, SessionError::Timeout(_) | SessionError::Protocol(_)) {
                doubt = self.assocs.remove(key);
                self.links.remove(key);
                // what is half read belongs to the request that timed out
                self.hdlc = FrameReader::default();
            }
        }
        (r.map_err(|e| self.fail(e)), doubt)
    }

    /// End an association in doubt: one a request of which went
    /// unanswered or was answered with what does not fit, forgotten here
    /// while the meter may still hold it (the next AARQ would find it
    /// open). Over the wrapper the link releases it, one try within the
    /// timeout, protected when it is ciphered; the association is closed,
    /// never the stream, and a release that fails is logged, not reported
    /// (the request's failure is the meter's error). Over HDLC nothing is
    /// sent: the SNRM of the next request ends what the meter holds.
    async fn end_doubt(&mut self, key: &Key, assoc: Assoc) {
        if self.framing != Framing::Wrapper || self.dead.is_some() {
            return;
        }
        let max_pdu = assoc.proposed_max_pdu;
        let leaving = assoc.cipher.map(|c| Leaving {
            hls: c.hls,
            max_pdu,
            server: Some((c.server, c.server_ic)),
        });
        self.stats.doubt_releases += 1;
        if let Err(e) = self.leave(key, leaving).await {
            trace!("release of an association in doubt: {e}");
        }
    }

    /// Send `apdu` and take the APDU with the tag `answer` back; any other
    /// is late (the answer of a request that timed out), skipped and
    /// counted, the tag of the last one left in `skipped`.
    async fn exchange(
        &mut self,
        key: &Key,
        apdu: &[u8],
        answer: u8,
        skipped: &mut Option<u8>,
    ) -> Result<Vec<u8>> {
        self.send_apdu(key, apdu).await?;
        loop {
            let got = self.recv_apdu(key).await?;
            if got.first() == Some(&answer) {
                return Ok(got);
            }
            self.stats.late += 1;
            *skipped = got.first().copied();
        }
    }

    /// Send a request and take the answer with its invoke id; others are
    /// late (skipped and counted), and so is a push.
    async fn ask(&mut self, key: &Key, apdu: &[u8], invoke: u8) -> Result<Response> {
        self.send_apdu(key, apdu).await?;
        loop {
            let answer = self.recv_apdu(key).await?;
            let answer = self.unprotect(key, answer)?;
            let resp = xdlms::parse_response(&answer).map_err(ProtocolError::from)?;
            match resp.invoke() {
                Some(id) if id != invoke => self.stats.late += 1,
                _ if matches!(resp, Response::Other(_)) => self.stats.late += 1,
                _ => return Ok(resp),
            }
        }
    }

    async fn disc(&mut self, addresses: (HdlcAddress, HdlcAddress)) -> Result<()> {
        self.hdlc_send(addresses, UFrame::Disc.octet(), false, &[])
            .await?;
        loop {
            let f = self.hdlc_frame(addresses.0, addresses.1).await?;
            if matches!(
                Control::of(f.control),
                Control::U(Ok(UFrame::Ua | UFrame::Dm))
            ) {
                return Ok(());
            }
        }
    }

    /// Open the association of `login` unless it is open.
    pub async fn associate(&mut self, login: &Login) -> Result<()> {
        let key = login.key;
        if let Some(assoc) = self.assocs.get(&key) {
            if assoc.auth == login.auth && assoc.proposed_max_pdu == login.max_pdu {
                return Ok(());
            }
            self.release(&key).await?;
        }
        match &login.auth {
            Auth::HlsGmac(hls) => self.associate_hls(login, Arc::clone(hls)).await,
            Auth::None | Auth::Low(_) => self.associate_plain(login).await,
        }
    }

    /// Send an AARQ and take the AARE, bounded by the timeout (counted
    /// when it fails). A meter that sent something else and no AARE in
    /// that time answered with what is no AARE.
    async fn aarq(&mut self, key: &Key, aarq: &[u8], started: Instant) -> Result<Vec<u8>> {
        let (mut skipped, t) = (None, self.timeout);
        let r = match self.check_alive() {
            Ok(()) => {
                let exchange = self.exchange(key, aarq, acse::AARE_TAG, &mut skipped);
                tokio::time::timeout(t, exchange).await
            }
            Err(e) => Ok(Err(e)),
        };
        let r = match (r, skipped) {
            (Err(_elapsed), Some(tag)) => Ok(Err(SessionError::Protocol(ProtocolError::Aare(
                acse::AcseError::NotAare(tag),
            )))),
            (r, _) => r,
        };
        let r = self.settle(key, r);
        if let Err(e) = &r {
            self.count::<()>(&Err(e.clone()), started);
        }
        r
    }

    /// Open an association without ciphering (authentication none or
    /// low).
    async fn associate_plain(&mut self, login: &Login) -> Result<()> {
        let key = login.key;
        let aarq = acse::aarq(&login.auth, acse::PROPOSED, login.max_pdu);
        let started = Instant::now();
        let aare = self.aarq(&key, &aarq, started).await?;
        let r = match acse::parse_aare(&aare) {
            Ok(Aare::Accepted {
                conformance,
                max_pdu,
            }) => {
                self.assocs.insert(
                    key,
                    Assoc {
                        auth: login.auth.clone(),
                        proposed_max_pdu: login.max_pdu,
                        conformance,
                        max_pdu,
                        no_lists: false,
                        cipher: None,
                    },
                );
                Ok(())
            }
            Ok(Aare::Rejected(why)) => {
                // the HDLC link stays up for another try with other
                // credentials; nothing else is open
                Err(SessionError::Refused(Refused::Association(why)))
            }
            Err(e) => Err(SessionError::Protocol(ProtocolError::Aare(e))),
        };
        self.count(&r, started);
        r
    }

    /// The client's first invocation counter of an HLS association: the
    /// one after the meter's (read) or the clock's (kept), and never below
    /// a counter this session has used with the key (an answer of the
    /// public client is not authenticated, and an IV must not repeat).
    async fn first_counter(&mut self, key: Key, hls: &Hls) -> Result<u32> {
        let used = self.counters.get(&key).copied().unwrap_or(0);
        let first = match hls.counter {
            Counter::Read(obis) => self.read_counter(key, obis).await?,
            Counter::Kept => {
                cipher::kept_counter(wyrm_core::clock::now_s())?.max(KEPT.load(Ordering::Relaxed))
            }
        };
        Ok(first.max(used))
    }

    /// Remember the next free counter of `key` (and of the process, for a
    /// kept counter).
    fn used_up_to(&mut self, key: Key, counter: &Counter, next: u32) {
        self.counters.insert(key, next);
        if *counter == Counter::Kept {
            KEPT.fetch_max(next, Ordering::Relaxed);
        }
    }

    /// The meter's invocation counter of the client (attribute 2 of
    /// `obis`, class 1), read through the public client of the same
    /// logical device, plus one.
    ///
    /// The public client's association is shared with the meters of the
    /// stream: one that is open (a meter of the connection whose client
    /// is the public one) is used and left open; else it is opened for
    /// the read and released after it. A shared one the meter no longer
    /// holds (it answers with an exception) is opened again once.
    async fn read_counter(&mut self, key: Key, obis: Obis) -> Result<u32> {
        let public = Login {
            key: Key {
                client: PUBLIC_CLIENT,
                ..key
            },
            auth: Auth::None,
            max_pdu: 1024,
        };
        let attr = AttrRef::new(ClassId::DATA, obis, 2);
        let mut shared = None;
        if self.assocs.contains_key(&public.key) {
            let r = self
                .request_open(&public.key, |id| xdlms::get_normal(id, &attr, None))
                .await;
            match r {
                Err(SessionError::Access(Denial::Exception(e))) => {
                    trace!("public association: {e}: opened again");
                    self.assocs.remove(&public.key);
                }
                r => shared = Some(r),
            }
        }
        let r = match shared {
            Some(r) => r,
            None => {
                self.associate_plain(&public).await?;
                let r = self
                    .request_open(&public.key, |id| xdlms::get_normal(id, &attr, None))
                    .await;
                if let Err(e) = self.release(&public.key).await {
                    trace!("public association: {e}");
                }
                r
            }
        };
        let last = match r? {
            Response::Get { result: Ok(d), .. } => match d {
                Data::DoubleLongUnsigned(n) => n,
                Data::LongUnsigned(n) => u32::from(n),
                Data::Unsigned(n) => u32::from(n),
                _ => {
                    return Err(SessionError::Protocol(ProtocolError::Unexpected(
                        "an invocation counter that is not an unsigned number",
                    )))
                }
            },
            Response::Get {
                result: Err(refusal),
                ..
            } => return Err(SessionError::Access(Denial::Access(refusal))),
            other => return Err(unexpected(&other)),
        };
        Ok(last.checked_add(1).ok_or(CipherError::Exhausted)?)
    }

    /// Open an HLS GMAC association: AARQ/AARE with the ciphered initiate
    /// exchange, then pass 3 and 4. A failure leaves no association: one
    /// the meter accepted and may hold as pending is released (a protected
    /// RLRQ, and DISC over HDLC), so the next attempt starts on a meter
    /// that holds none.
    async fn associate_hls(&mut self, login: &Login, hls: Arc<Hls>) -> Result<()> {
        let key = login.key;
        let started = Instant::now();
        let ic = self.first_counter(key, &hls).await?;
        let challenge = wyrm_core::rand::bytes::<16>()
            .map_err(|_e| SessionError::Protocol(ProtocolError::NoRandomness))?;
        let init = acse::initiate_request(acse::PROPOSED, login.max_pdu);
        let sealed = cipher::seal(&hls.keys, hls.protection, &hls.title, ic, &init)?;
        let aarq = acse::aarq_hls(
            &hls.title,
            &challenge,
            &cipher::wrap(GloTag::InitiateRequest, &sealed),
        );
        let next = ic.checked_add(1).ok_or(CipherError::Exhausted)?;
        self.used_up_to(key, &hls.counter, next);
        let aare = self.aarq(&key, &aarq, started).await?;
        let r = self.open_hls(login, &hls, next, &aare).await;
        self.count(&r, started);
        let opened = r.is_ok();
        // pass 3 is a request of its own, counted by itself
        let r = match r {
            Ok((server, stoc)) => self.pass3(&key, &hls, server, &stoc, &challenge).await,
            Err(e) => Err(e),
        };
        if let Err(e) = &r {
            // pass 3 unanswered or answered with what does not fit: its
            // association was in doubt and is released already
            let ended = opened && self.framing == Framing::Wrapper && !self.associated(&key);
            let server = self
                .assocs
                .remove(&key)
                .and_then(|a| a.cipher)
                .map(|c| (c.server, c.server_ic));
            if left_pending(e) && !ended && self.dead.is_none() {
                let leaving = Leaving {
                    hls,
                    max_pdu: login.max_pdu,
                    server,
                };
                if let Err(e) = self.leave(&key, Some(leaving)).await {
                    trace!("release of a failed HLS association: {e}");
                }
            }
        }
        r
    }

    /// Read the AARE of an HLS association; accepted, the association is
    /// kept (not authenticated yet) and the meter's system title and
    /// challenge returned.
    async fn open_hls(
        &mut self,
        login: &Login,
        hls: &Arc<Hls>,
        next_ic: u32,
        aare: &[u8],
    ) -> Result<(SystemTitle, Vec<u8>)> {
        let fields = acse::read_aare(aare).map_err(ProtocolError::Aare)?;
        if !fields.accepted() {
            return match acse::aare_of(&fields, None).map_err(ProtocolError::Aare)? {
                Aare::Rejected(why) => Err(SessionError::Refused(Refused::Association(why))),
                Aare::Accepted { .. } => Err(SessionError::Protocol(ProtocolError::Unexpected(
                    "an AARE neither accepted nor refused",
                ))),
            };
        }
        let missing = |what| SessionError::Protocol(ProtocolError::Unexpected(what));
        let server = fields
            .title
            .ok_or_else(|| missing("an HLS AARE without the meter's system title"))?;
        let stoc = fields
            .challenge
            .clone()
            .ok_or_else(|| missing("an HLS AARE without the meter's challenge"))?;
        let user = fields
            .user_info
            .as_deref()
            .ok_or_else(|| missing("an HLS AARE without user information"))?;
        let (tag, protected) = cipher::unwrap(user).ok_or(SessionError::Protocol(
            ProtocolError::NotCiphered("InitiateResponse"),
        ))??;
        let opened = cipher::open(&hls.keys, &server, protected)?;
        // as every answer after it: an InitiateResponse of a weaker
        // protection (encrypted only has no tag) is not the meter's
        if opened.protection != hls.protection {
            return Err(CipherError::Protection {
                got: opened.protection,
                want: hls.protection,
            }
            .into());
        }
        if tag != GloTag::InitiateResponse || opened.plain.first() != Some(&tag.plain()) {
            return Err(CipherError::Malformed("glo-initiateResponse").into());
        }
        match acse::aare_of(&fields, Some(&opened.plain)).map_err(ProtocolError::Aare)? {
            Aare::Accepted {
                conformance,
                max_pdu,
            } => {
                self.assocs.insert(
                    login.key,
                    Assoc {
                        auth: login.auth.clone(),
                        proposed_max_pdu: login.max_pdu,
                        conformance,
                        max_pdu,
                        no_lists: false,
                        cipher: Some(Ciphered {
                            hls: Arc::clone(hls),
                            server,
                            next_ic,
                            server_ic: opened.ic,
                        }),
                    },
                );
                Ok((server, stoc))
            }
            Aare::Rejected(why) => Err(SessionError::Refused(Refused::Association(why))),
        }
    }

    /// HLS pass 3 and 4: answer the meter's challenge with
    /// `reply_to_HLS_authentication` (method 1 of the current association)
    /// and check its answer to ours.
    async fn pass3(
        &mut self,
        key: &Key,
        hls: &Hls,
        server: SystemTitle,
        stoc: &[u8],
        ctos: &[u8],
    ) -> Result<()> {
        // A meter that sends our own title or challenge back could be
        // answered by what we send: f(StoC) would be its f(CtoS).
        if server == hls.title || stoc == ctos {
            return Err(SessionError::Refused(Refused::Reflected));
        }
        let ic = self.take_counter(key)?;
        let reply = cipher::hls_answer(&hls.keys, &hls.title, ic, stoc)?;
        let method = MethodRef::new(ClassId::ASSOCIATION_LN, Obis::ASSOCIATION, 1);
        let resp = self
            .request_open(key, |id| {
                xdlms::action_normal(id, &method, Some(&Data::OctetString(reply)))
            })
            .await?;
        match resp {
            Response::Action {
                result: Ok(ActionResult::Success),
                data: Some(Ok(Data::OctetString(answer))),
                ..
            } => cipher::check_hls_answer(&hls.keys, &server, ctos, &answer)
                .map_err(|_e| SessionError::Refused(Refused::MeterAnswer)),
            Response::Action {
                result: Ok(ActionResult::Success),
                ..
            } => Err(SessionError::Refused(Refused::MeterAnswer)),
            Response::Action { result, .. } => Err(SessionError::Refused(Refused::ClientAnswer(
                ActionFailure(result),
            ))),
            other => Err(unexpected(&other)),
        }
    }

    /// The next client invocation counter of the ciphered association of
    /// `key` (and the one after it kept).
    fn take_counter(&mut self, key: &Key) -> Result<u32> {
        let c = self
            .assocs
            .get_mut(key)
            .and_then(|a| a.cipher.as_mut())
            .ok_or(SessionError::Protocol(ProtocolError::Unexpected(
                "no ciphered association",
            )))?;
        let ic = c.next_ic;
        c.next_ic = ic.checked_add(1).ok_or(CipherError::Exhausted)?;
        let (next, hls) = (c.next_ic, Arc::clone(&c.hls));
        self.used_up_to(*key, &hls.counter, next);
        Ok(ic)
    }

    /// The next client invocation counter of `key` after its association
    /// is gone (its release), and the one after it kept.
    fn spend_counter(&mut self, key: Key, counter: &Counter) -> Result<u32> {
        let ic = self
            .counters
            .get(&key)
            .copied()
            .ok_or(SessionError::Protocol(ProtocolError::Unexpected(
                "no counter of the association",
            )))?;
        let next = ic.checked_add(1).ok_or(CipherError::Exhausted)?;
        self.used_up_to(key, counter, next);
        Ok(ic)
    }

    /// `apdu` as the association of `key` sends it: a glo APDU when it is
    /// ciphered.
    fn protect(&mut self, key: &Key, apdu: Vec<u8>) -> Result<Vec<u8>> {
        let Some(hls) = self
            .assocs
            .get(key)
            .and_then(|a| a.cipher.as_ref())
            .map(|c| Arc::clone(&c.hls))
        else {
            return Ok(apdu);
        };
        let tag =
            apdu.first()
                .copied()
                .and_then(GloTag::of_plain)
                .ok_or(SessionError::Protocol(ProtocolError::Unexpected(
                    "a request with no ciphered form",
                )))?;
        let ic = self.take_counter(key)?;
        let sealed = cipher::seal(&hls.keys, hls.protection, &hls.title, ic, &apdu)?;
        Ok(cipher::wrap(tag, &sealed))
    }

    /// An answer on the association of `key` in the clear: a glo APDU of a
    /// ciphered one is checked (tag, the agreed protection, a counter
    /// above the last) and opened; a plain exception is taken as it is.
    fn unprotect(&mut self, key: &Key, apdu: Vec<u8>) -> Result<Vec<u8>> {
        let Some(c) = self.assocs.get_mut(key).and_then(|a| a.cipher.as_mut()) else {
            return Ok(apdu);
        };
        let (tag, protected) = match cipher::unwrap(&apdu) {
            Some(r) => r?,
            None if apdu.first() == Some(&xdlms::ApduTag::ExceptionResponse.code()) => {
                return Ok(apdu)
            }
            None => {
                let kind = apdu
                    .first()
                    .and_then(|t| xdlms::ApduTag::try_from(*t).ok())
                    .map_or("APDU", |t| t.name());
                return Err(SessionError::Protocol(ProtocolError::NotCiphered(kind)));
            }
        };
        let opened = cipher::open(&c.hls.keys, &c.server, protected)?;
        if opened.protection != c.hls.protection {
            return Err(CipherError::Protection {
                got: opened.protection,
                want: c.hls.protection,
            }
            .into());
        }
        if opened.ic <= c.server_ic {
            return Err(CipherError::Replay {
                got: opened.ic,
                last: c.server_ic,
            }
            .into());
        }
        if opened.plain.first() != Some(&tag.plain()) {
            return Err(CipherError::Malformed("plain APDU of another kind").into());
        }
        c.server_ic = opened.ic;
        Ok(opened.plain)
    }

    /// Release the association of `key`: RLRQ over the wrapper, DISC over
    /// HDLC; a ciphered one with a protected RLRQ first on both.
    pub async fn release(&mut self, key: &Key) -> Result<()> {
        let assoc = self.assocs.remove(key);
        if assoc.is_none() && !self.links.contains_key(key) {
            return Ok(());
        }
        self.check_alive()?;
        let leaving = assoc.and_then(|a| {
            let max_pdu = a.proposed_max_pdu;
            a.cipher.map(|c| Leaving {
                hls: c.hls,
                max_pdu,
                server: Some((c.server, c.server_ic)),
            })
        });
        self.leave(key, leaving).await
    }

    /// End what the meter holds of `key`, its association here already
    /// forgotten; `leaving`: it is (or was to be) ciphered. Each exchange
    /// is bounded by the timeout.
    async fn leave(&mut self, key: &Key, leaving: Option<Leaving>) -> Result<()> {
        let t = self.timeout;
        match self.framing {
            Framing::Wrapper => {
                let r = tokio::time::timeout(t, self.rlrq(key, leaving.as_ref())).await;
                self.settle(key, r)
            }
            Framing::Hdlc => {
                // the release of a ciphered association is protected; one
                // without ciphering ends with its link, as before
                let released = match &leaving {
                    Some(l) if self.links.contains_key(key) => {
                        let r = tokio::time::timeout(t, self.rlrq(key, Some(l))).await;
                        self.settle(key, r)
                    }
                    _ => Ok(()),
                };
                if matches!(released, Err(SessionError::Broken(_))) {
                    return released;
                }
                // the link is closed whatever the release said
                let addresses = match self.links.remove(key) {
                    Some(link) => (link.me, link.them),
                    None => Self::hdlc_addresses(key)?,
                };
                let r = tokio::time::timeout(t, self.disc(addresses)).await;
                self.settle(key, r).and(released)
            }
        }
    }

    /// RLRQ → RLRE; what is not an RLRE is late. That of a ciphered
    /// association carries the glo-initiateRequest again (the AARQ's, with
    /// the next counter), and the RLRE's glo-initiateResponse is checked.
    async fn rlrq(&mut self, key: &Key, leaving: Option<&Leaving>) -> Result<()> {
        let Some(l) = leaving else {
            let rlre = self
                .exchange(key, &acse::RLRQ, acse::RLRE_TAG, &mut None)
                .await;
            return rlre.map(drop);
        };
        let ic = self.spend_counter(*key, &l.hls.counter)?;
        let init = acse::initiate_request(acse::PROPOSED, l.max_pdu);
        let sealed = cipher::seal(&l.hls.keys, l.hls.protection, &l.hls.title, ic, &init)?;
        let rlrq = acse::rlrq(Some(&cipher::wrap(GloTag::InitiateRequest, &sealed)));
        let apdu = self.exchange(key, &rlrq, acse::RLRE_TAG, &mut None).await?;
        let rlre = acse::read_rlre(&apdu).map_err(ProtocolError::Rlre)?;
        l.check(&rlre)
    }

    fn count<T>(&mut self, r: &Result<T>, started: Instant) {
        let rtt = started.elapsed();
        self.outcomes.push(match r {
            Ok(_) => Outcome::Reply(rtt),
            Err(SessionError::Access(_) | SessionError::Refused(_)) => Outcome::Exception(rtt),
            Err(SessionError::Timeout(_)) => Outcome::Timeout,
            Err(_) => Outcome::Error,
        });
    }

    /// One confirmed request after the association: the answer with the
    /// request's invoke id (others are late and skipped), or an exception.
    async fn request(
        &mut self,
        login: &Login,
        build: impl FnOnce(u8) -> Vec<u8>,
    ) -> Result<Response> {
        self.associate(login).await?;
        self.request_open(&login.key, build).await
    }

    /// One confirmed request on the open association of `key` (ciphered
    /// when it is).
    async fn request_open(
        &mut self,
        key: &Key,
        build: impl FnOnce(u8) -> Vec<u8>,
    ) -> Result<Response> {
        let invoke = self.next_invoke();
        self.request_as(key, invoke, build).await
    }

    /// One confirmed request with the invoke id `invoke` (the blocks of a
    /// long request share theirs).
    async fn request_as(
        &mut self,
        key: &Key,
        invoke: u8,
        build: impl FnOnce(u8) -> Vec<u8>,
    ) -> Result<Response> {
        let key = *key;
        let apdu = self.protect(&key, build(invoke))?;
        if let Some(a) = self.assocs.get(&key) {
            if apdu.len() > usize::from(a.max_pdu) && a.max_pdu > 0 {
                return Err(SessionError::Access(Denial::TooLong {
                    len: apdu.len(),
                    max: a.max_pdu,
                }));
            }
        }
        let started = Instant::now();
        let r = match self.check_alive() {
            Ok(()) => tokio::time::timeout(self.timeout, self.ask(&key, &apdu, invoke)).await,
            Err(e) => Ok(Err(e)),
        };
        let (r, doubt) = self.settle_doubt(&key, r);
        let r = match r {
            Ok(Response::Exception(e)) => Err(SessionError::Access(Denial::Exception(e))),
            Ok(Response::ServiceError(e)) => Err(SessionError::Access(Denial::Service(e))),
            other => other,
        };
        self.count(&r, started);
        if let Some(assoc) = doubt {
            self.end_doubt(&key, assoc).await;
        }
        r
    }

    /// Get one attribute (blocks joined). Nothing of the value is kept.
    pub async fn get(
        &mut self,
        login: &Login,
        attr: &AttrRef,
        access: Option<&Access>,
    ) -> Result<GetResult> {
        let resp = self
            .request(login, |id| xdlms::get_normal(id, attr, access))
            .await?;
        let result = match resp {
            Response::Get { result, .. } => result,
            Response::GetBlock {
                last, block, raw, ..
            } => match self.blocks(login, last, block, raw).await? {
                Ok(raw) => Ok(Data::from_bytes(&raw)
                    .map_err(|err| ProtocolError::Value { attr: *attr, err })?),
                Err(refusal) => Err(refusal),
            },
            other => return Err(unexpected(&other)),
        };
        Ok(result)
    }

    /// The raw bytes of a long answer from its first block on.
    async fn blocks(
        &mut self,
        login: &Login,
        mut last: bool,
        mut block: u32,
        first: std::result::Result<Vec<u8>, xdlms::Refusal>,
    ) -> Result<std::result::Result<Vec<u8>, xdlms::Refusal>> {
        let mut raw = match first {
            Ok(r) => r,
            Err(refusal) => return Ok(Err(refusal)),
        };
        if block != 1 {
            return Err(SessionError::Protocol(ProtocolError::FirstBlock(block)));
        }
        while !last {
            if block >= MAX_BLOCKS || raw.len() > MAX_ANSWER {
                return Err(SessionError::Protocol(ProtocolError::TooLong));
            }
            let resp = self.request(login, |id| xdlms::get_next(id, block)).await?;
            match resp {
                Response::GetBlock {
                    last: l,
                    block: b,
                    raw: r,
                    ..
                } if b == block + 1 => {
                    match r {
                        Ok(part) => raw.extend_from_slice(&part),
                        Err(refusal) => return Ok(Err(refusal)),
                    }
                    last = l;
                    block = b;
                }
                Response::GetBlock { block: b, .. } => {
                    return Err(SessionError::Protocol(ProtocolError::BlockOrder {
                        got: b,
                        after: block,
                    }))
                }
                other => return Err(unexpected(&other)),
            }
        }
        Ok(Ok(raw))
    }

    /// Whether the association of `key` takes with-list requests.
    pub fn lists(&self, key: &Key) -> bool {
        self.assocs
            .get(key)
            .is_some_and(|a| a.conformance.has(Conformance::MULTIPLE_REFERENCES) && !a.no_lists)
    }

    /// Get several attributes: one `Get-Request-With-List` when the meter
    /// takes lists, else one Get each. A meter that refuses the list
    /// (an exception) is asked one by one from then on.
    pub async fn get_many(
        &mut self,
        login: &Login,
        attrs: &[AttrRef],
    ) -> Result<Vec<Result<Data>>> {
        let refused = |r: GetResult| r.map_err(|why| SessionError::Access(Denial::Access(why)));
        self.associate(login).await?;
        if attrs.len() > 1 && self.lists(&login.key) {
            match self.get_list(login, attrs).await {
                Ok(r) => return Ok(r.into_iter().map(refused).collect()),
                Err(SessionError::Access(why)) => {
                    trace!("with-list refused ({why}): one Get each");
                    if let Some(a) = self.assocs.get_mut(&login.key) {
                        a.no_lists = true;
                    }
                }
                Err(e) => return Err(e),
            }
        }
        let mut out = Vec::with_capacity(attrs.len());
        for a in attrs {
            out.push(match self.get(login, a, None).await {
                Ok(r) => refused(r),
                // an exception answers this attribute only
                Err(e @ SessionError::Access(_)) => Err(e),
                Err(e) => return Err(e),
            });
        }
        Ok(out)
    }

    async fn get_list(&mut self, login: &Login, attrs: &[AttrRef]) -> Result<Vec<GetResult>> {
        let resp = self
            .request(login, |id| xdlms::get_with_list(id, attrs))
            .await?;
        let results = match resp {
            Response::GetList { results, .. } => results,
            Response::GetBlock {
                last, block, raw, ..
            } => match self.blocks(login, last, block, raw).await? {
                Ok(raw) => xdlms::parse_list_body(&raw).map_err(ProtocolError::from)?,
                Err(refusal) => return Err(SessionError::Access(Denial::Access(refusal))),
            },
            other => return Err(unexpected(&other)),
        };
        if results.len() != attrs.len() {
            return Err(SessionError::Protocol(ProtocolError::ListLength {
                results: results.len(),
                attrs: attrs.len(),
            }));
        }
        Ok(results)
    }

    /// Set one attribute.
    pub async fn set(&mut self, login: &Login, attr: &AttrRef, value: &Data) -> Result<()> {
        self.associate(login).await?;
        let normal = xdlms::set_normal(0, attr, value);
        if let Some(room) = self.block_room(&login.key, normal.len(), Conformance::BLOCK_SET) {
            let raw = value.to_bytes();
            return self
                .long_request(&login.key, Long::Set(attr), &raw, room)
                .await
                .map(drop);
        }
        let resp = self
            .request_open(&login.key, |id| xdlms::set_normal(id, attr, value))
            .await?;
        match resp {
            Response::Set {
                result: Ok(AccessResult::Success),
                ..
            } => Ok(()),
            Response::Set { result, .. } => {
                Err(SessionError::Access(Denial::Access(Refusal(result))))
            }
            other => Err(unexpected(&other)),
        }
    }

    /// Invoke a method.
    pub async fn action(
        &mut self,
        login: &Login,
        method: &MethodRef,
        args: Option<&Data>,
    ) -> Result<Option<GetResult>> {
        self.associate(login).await?;
        let normal = xdlms::action_normal(0, method, args);
        let room = self.block_room(&login.key, normal.len(), Conformance::BLOCK_ACTION);
        if let (Some(room), Some(args)) = (room, args) {
            let raw = args.to_bytes();
            return self
                .long_request(&login.key, Long::Action(method), &raw, room)
                .await;
        }
        let resp = self
            .request_open(&login.key, |id| xdlms::action_normal(id, method, args))
            .await?;
        match resp {
            Response::Action {
                result: Ok(ActionResult::Success),
                data,
                ..
            } => Ok(data),
            Response::Action { result, .. } => {
                Err(SessionError::Access(Denial::Action(ActionFailure(result))))
            }
            other => Err(unexpected(&other)),
        }
    }
}

/// What a request in blocks writes or invokes.
#[derive(Clone, Copy)]
enum Long<'a> {
    Set(&'a AttrRef),
    Action(&'a MethodRef),
}

impl Session {
    /// The room for a block's raw data when a request of `len` octets is
    /// longer than the meter takes and the association agreed blocks of
    /// `kind`; `None` when it fits (or blocks were not agreed: the request
    /// is then refused as too long).
    fn block_room(&self, key: &Key, len: usize, kind: Conformance) -> Option<usize> {
        let a = self.assocs.get(key)?;
        // a ciphered APDU adds its tag, length, security header and tag
        let cipher = if a.cipher.is_some() {
            1 + 3 + 5 + cipher::TAG_LEN
        } else {
            0
        };
        let max = usize::from(a.max_pdu);
        if max == 0 || len + cipher <= max || !a.conformance.has(kind) {
            return None;
        }
        Some(
            max.saturating_sub(cipher + xdlms::BLOCK_HEADER)
                .max(MIN_BLOCK),
        )
    }

    /// A Set or an Action whose value or argument (`raw`, its encoding)
    /// goes in blocks of `room` octets, each taken by the meter before the
    /// next, all under one invoke id. The data of an Action's answer.
    async fn long_request(
        &mut self,
        key: &Key,
        what: Long<'_>,
        raw: &[u8],
        room: usize,
    ) -> Result<Option<GetResult>> {
        let parts: Vec<&[u8]> = raw.chunks(room.max(1)).collect();
        let count = u32::try_from(parts.len()).unwrap_or(u32::MAX);
        if count > MAX_BLOCKS {
            return Err(SessionError::Protocol(ProtocolError::RequestTooLong));
        }
        let invoke = self.next_invoke();
        for (block, part) in (1u32..).zip(parts) {
            let last = block == count;
            let resp = self
                .request_as(key, invoke, |id| match (what, block) {
                    (Long::Set(attr), 1) => xdlms::set_first_block(id, attr, last, block, part),
                    (Long::Set(_), _) => xdlms::set_block(id, last, block, part),
                    (Long::Action(m), 1) => xdlms::action_first_block(id, m, last, block, part),
                    (Long::Action(_), _) => xdlms::action_block(id, last, block, part),
                })
                .await?;
            match (what, resp) {
                (Long::Set(_), Response::SetBlock { block: b, .. })
                | (Long::Action(_), Response::ActionBlock { block: b, .. })
                    if !last && b == block => {}
                (
                    Long::Set(_),
                    Response::SetLast {
                        result, block: b, ..
                    },
                ) if last && b == block => {
                    return match result {
                        Ok(AccessResult::Success) => Ok(None),
                        r => Err(SessionError::Access(Denial::Access(Refusal(r)))),
                    };
                }
                (Long::Action(_), Response::Action { result, data, .. }) if last => {
                    return match result {
                        Ok(ActionResult::Success) => Ok(data),
                        r => Err(SessionError::Access(Denial::Action(ActionFailure(r)))),
                    };
                }
                // the meter refused the long request before its end
                (Long::Set(_), Response::Set { result, .. })
                    if result != Ok(AccessResult::Success) =>
                {
                    return Err(SessionError::Access(Denial::Access(Refusal(result))));
                }
                (Long::Action(_), Response::Action { result, .. })
                    if result != Ok(ActionResult::Success) =>
                {
                    return Err(SessionError::Access(Denial::Action(ActionFailure(result))));
                }
                (
                    _,
                    Response::SetBlock { block: b, .. }
                    | Response::SetLast { block: b, .. }
                    | Response::ActionBlock { block: b, .. },
                ) => {
                    let e = ProtocolError::BlockTaken {
                        got: b,
                        sent: block,
                    };
                    return Err(self.forget(key, e).await);
                }
                (_, other) => return Err(self.forget(key, unexpected_of(&other)).await),
            }
        }
        Err(SessionError::Protocol(ProtocolError::Unexpected(
            "a long request without blocks",
        )))
    }

    /// A long request broke off: the meter may still wait for its blocks,
    /// so the association is in doubt ([`Session::end_doubt`]) and opened
    /// again for the next request.
    async fn forget(&mut self, key: &Key, e: ProtocolError) -> SessionError {
        let doubt = self.assocs.remove(key);
        self.links.remove(key);
        if let Some(assoc) = doubt {
            self.end_doubt(key, assoc).await;
        }
        SessionError::Protocol(e)
    }
}

fn unexpected_of(r: &Response) -> ProtocolError {
    ProtocolError::Unexpected(r.kind())
}

fn unexpected(r: &Response) -> SessionError {
    SessionError::Protocol(ProtocolError::Unexpected(r.kind()))
}

/// The client address of HDLC (one octet: below 128).
fn client_octet(key: &Key) -> Result<u8> {
    u8::try_from(key.client)
        .ok()
        .filter(|c| *c < 0x80)
        .ok_or(SessionError::Protocol(ProtocolError::ClientAddress(
            key.client,
        )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::obis::{ClassId, Obis};

    /// A write keeps the type of a polled value, not the value, and only
    /// for so many attributes.
    #[test]
    fn types_kept_for_writes_are_small_and_bounded() {
        let (io, _far) = tokio::io::duplex(8);
        let mut s = Session::new(Box::new(io), Framing::Wrapper, Duration::from_millis(10));
        let key = Key {
            client: 16,
            server: 1,
            physical: 0,
        };
        let attr = |i: u16| {
            let [hi, lo] = i.to_be_bytes();
            AttrRef::new(ClassId::DATA, Obis([0, 0, 96, 14, hi, lo]), 2)
        };
        let big = Data::Array(vec![Data::OctetString(vec![0; 1000]); 1000]);
        s.remember_type(key, attr(0), &big, 0);
        let small = Data::Array(vec![Data::OctetString(Vec::new())]);
        assert_eq!(s.write_type(key, &attr(0)), Some((&small, 0)));
        // another type read later replaces it, with the poll's scaler
        s.remember_type(key, attr(0), &Data::Unsigned(1), -1);
        assert_eq!(s.write_type(key, &attr(0)), Some((&Data::Unsigned(1), -1)));
        assert_eq!(s.write_type(key, &attr(1)), None);
        for i in 0..u16::try_from(MAX_TYPES + 10).unwrap() {
            s.remember_type(key, attr(i), &Data::Unsigned(2), 0);
        }
        assert_eq!(s.types.len(), MAX_TYPES);
        // one kept goes on being updated
        s.remember_type(key, attr(0), &Data::Long(3), 1);
        assert_eq!(s.write_type(key, &attr(0)), Some((&Data::Long(3), 1)));
    }
}
