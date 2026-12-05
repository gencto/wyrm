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
//! released, the stream breaks, or a request goes unanswered (then the
//! next request associates again: the meter may have restarted).

use crate::acse::{self, Aare, Auth};
use crate::axdr::Data;
use crate::hdlc::{self, Control, Frame, FrameReader, Sizes};
use crate::wrapper;
use crate::xdlms::{self, Access, AttrRef, GetResult, Response};
use std::collections::HashMap;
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

/// What a request failed of; [`SessionError::driver`] maps it to the node
/// that fails.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SessionError {
    /// The stream is gone (closed, an I/O error, a framing it cannot
    /// follow).
    #[error("{0}")]
    Broken(String),
    /// No answer in time.
    #[error("no answer within {0:?}")]
    Timeout(Duration),
    /// The meter refused the association (or the HDLC link).
    #[error("{0}")]
    Refused(String),
    /// The meter answered, but not with the value (a data access result,
    /// an exception).
    #[error("{0}")]
    Access(String),
    /// An answer that does not fit the request.
    #[error("{0}")]
    Protocol(String),
}

impl SessionError {
    /// The node that fails: a broken stream is the connection's, an
    /// unanswered or refused request the device's, a refused value the
    /// point's.
    pub fn driver(&self) -> wyrm_link_sdk::driver::DriverError {
        use wyrm_link_sdk::driver::DriverError;
        match self {
            SessionError::Broken(m) => DriverError::Transport(m.clone()),
            SessionError::Access(m) => DriverError::Point(m.clone()),
            e @ (SessionError::Timeout(_)
            | SessionError::Refused(_)
            | SessionError::Protocol(_)) => DriverError::Device(e.to_string()),
        }
    }
}

type Result<T> = std::result::Result<T, SessionError>;

fn broken(e: std::io::Error) -> SessionError {
    SessionError::Broken(e.to_string())
}

/// An open association.
#[derive(Debug, Clone, Copy)]
struct Assoc {
    conformance: u32,
    /// The longest APDU the server takes.
    max_pdu: u16,
    /// The server refused a with-list Get once: Normal from then on.
    no_lists: bool,
}

/// An HDLC link to one server address (after its UA).
#[derive(Debug, Clone, Copy)]
struct Link {
    sizes: Sizes,
    ns: u8,
    nr: u8,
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
}

/// The wrapper's frames from a byte stream, whole frames only (a read cut
/// by a timeout leaves the rest in the buffer).
#[derive(Debug, Default)]
struct WrapReader {
    buf: Vec<u8>,
}

impl WrapReader {
    fn next_frame(&mut self) -> Option<std::result::Result<(wrapper::Header, Vec<u8>), String>> {
        let head: [u8; wrapper::HEADER] = self.buf.get(..wrapper::HEADER)?.try_into().ok()?;
        let h = match wrapper::Header::parse(&head) {
            Ok(h) => h,
            Err(e) => return Some(Err(e.to_string())),
        };
        let end = wrapper::HEADER + usize::from(h.len);
        let apdu = self.buf.get(wrapper::HEADER..end)?.to_vec();
        self.buf.drain(..end);
        Some(Ok((h, apdu)))
    }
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
    dead: Option<String>,
    /// The last value read of each attribute and the scaler applied to it:
    /// a write takes its type.
    last: HashMap<(Key, AttrRef), Data>,
    /// The scaler a poll applied to each attribute (a write undoes it).
    scales: HashMap<(Key, AttrRef), i8>,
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
            last: HashMap::new(),
            scales: HashMap::new(),
        }
    }

    pub fn framing(&self) -> Framing {
        self.framing
    }

    pub fn timeout(&self) -> Duration {
        self.timeout
    }

    /// Why the stream is gone, if it is.
    pub fn dead(&self) -> Option<&str> {
        self.dead.as_deref()
    }

    pub fn take_outcomes(&mut self) -> Vec<Outcome> {
        std::mem::take(&mut self.outcomes)
    }

    /// The last value read of `attr` through `key`.
    pub fn last_value(&self, key: Key, attr: &AttrRef) -> Option<&Data> {
        self.last.get(&(key, *attr))
    }

    /// The scaler a poll applied to `attr` through `key` (0 when none).
    pub fn scale(&self, key: Key, attr: &AttrRef) -> i8 {
        self.scales.get(&(key, *attr)).map_or(0, |s| *s)
    }

    pub fn set_scale(&mut self, key: Key, attr: AttrRef, scaler: i8) {
        self.scales.insert((key, attr), scaler);
    }

    fn remember(&mut self, key: Key, attr: AttrRef, d: &Data) {
        self.last.insert((key, attr), d.clone());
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
            return Err(SessionError::Broken(
                "connection closed by the meter".into(),
            ));
        };
        match self.framing {
            Framing::Hdlc => self.hdlc.push(got),
            Framing::Wrapper => self.wrap.buf.extend_from_slice(got),
        }
        Ok(())
    }

    // ---- HDLC ------------------------------------------------------------

    /// The next frame between `key`'s server and client; others are
    /// skipped, broken ones counted.
    async fn hdlc_frame(&mut self, key: &Key) -> Result<Frame> {
        let me = hdlc::client_address(client_octet(key)?);
        let them = hdlc::server_address(key.server, key.physical);
        loop {
            while let Some(f) = self.hdlc.next_frame() {
                match f {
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

    async fn hdlc_send(
        &mut self,
        key: &Key,
        control: u8,
        segmented: bool,
        info: Vec<u8>,
    ) -> Result<()> {
        let f = Frame {
            segmented,
            dest: hdlc::server_address(key.server, key.physical),
            src: hdlc::client_address(client_octet(key)?),
            control,
            info,
        };
        self.write(&f.encode()).await
    }

    /// SNRM → UA: the link of `key` is up with the agreed sizes.
    async fn hdlc_connect(&mut self, key: &Key) -> Result<()> {
        if self.links.contains_key(key) {
            return Ok(());
        }
        let proposed = Sizes {
            tx: hdlc::MAX_INFO,
            rx: hdlc::MAX_INFO,
        };
        let info = hdlc::negotiation(proposed.tx, proposed.rx);
        self.hdlc_send(key, hdlc::SNRM, false, info).await?;
        loop {
            let f = self.hdlc_frame(key).await?;
            match Control::of(f.control) {
                Control::U(hdlc::UA) => {
                    let link = Link {
                        sizes: Sizes::agreed(proposed, &f.info),
                        ns: 0,
                        nr: 0,
                    };
                    self.links.insert(*key, link);
                    return Ok(());
                }
                Control::U(hdlc::DM) => {
                    return Err(SessionError::Refused(
                        "HDLC: the meter answered the SNRM with DM (disconnected mode)".into(),
                    ))
                }
                _ => self.stats.late += 1,
            }
        }
    }

    /// Send one APDU as I-frames (segments acknowledged one by one).
    async fn hdlc_send_apdu(&mut self, key: &Key, apdu: &[u8]) -> Result<()> {
        let mut link = *self
            .links
            .get(key)
            .ok_or_else(|| SessionError::Protocol("HDLC: no link".into()))?;
        let info = [hdlc::LLC_REQUEST.as_slice(), apdu].concat();
        let parts: Vec<&[u8]> = info.chunks(link.sizes.tx.max(1)).collect();
        let count = parts.len();
        for (i, part) in parts.into_iter().enumerate() {
            let more = i + 1 < count;
            let control = Control::I {
                ns: link.ns,
                nr: link.nr,
            }
            .octet();
            self.hdlc_send(key, control, more, part.to_vec()).await?;
            link.ns = (link.ns + 1) & 7;
            if more {
                // window 1: the server acknowledges each segment
                loop {
                    let f = self.hdlc_frame(key).await?;
                    match Control::of(f.control) {
                        Control::Rr { nr } if nr == link.ns => break,
                        Control::U(c) => return Err(self.hdlc_lost(key, c)),
                        _ => self.stats.late += 1,
                    }
                }
            }
            self.links.insert(*key, link);
        }
        Ok(())
    }

    /// The server left the link (DM, DISC, FRMR).
    fn hdlc_lost(&mut self, key: &Key, control: u8) -> SessionError {
        self.links.remove(key);
        self.assocs.remove(key);
        let what = match control {
            hdlc::DM => "DM",
            hdlc::FRMR => "FRMR",
            hdlc::DISC => "DISC",
            _ => "an unnumbered frame",
        };
        SessionError::Protocol(format!("HDLC: the meter sent {what}: the link is down"))
    }

    /// One APDU from I-frames (segments joined, each acknowledged).
    async fn hdlc_recv_apdu(&mut self, key: &Key) -> Result<Vec<u8>> {
        let mut info = Vec::new();
        loop {
            let f = self.hdlc_frame(key).await?;
            let mut link = *self
                .links
                .get(key)
                .ok_or_else(|| SessionError::Protocol("HDLC: no link".into()))?;
            match Control::of(f.control) {
                Control::I { ns, .. } if ns == link.nr => {
                    link.nr = (link.nr + 1) & 7;
                    self.links.insert(*key, link);
                    info.extend_from_slice(&f.info);
                    if info.len() > MAX_ANSWER {
                        return Err(SessionError::Protocol("HDLC: answer too long".into()));
                    }
                    if !f.segmented {
                        break;
                    }
                    let rr = Control::Rr { nr: link.nr }.octet();
                    self.hdlc_send(key, rr, false, Vec::new()).await?;
                }
                Control::U(c @ (hdlc::DM | hdlc::DISC | hdlc::FRMR)) => {
                    return Err(self.hdlc_lost(key, c))
                }
                // a repeated or late frame, or an RR
                _ => self.stats.late += 1,
            }
        }
        Ok(match info.strip_prefix(&hdlc::LLC_RESPONSE) {
            Some(apdu) => apdu.to_vec(),
            None => info,
        })
    }

    // ---- wrapper -----------------------------------------------------------

    async fn wrap_recv_apdu(&mut self, key: &Key) -> Result<Vec<u8>> {
        loop {
            while let Some(f) = self.wrap.next_frame() {
                let (h, apdu) = f.map_err(SessionError::Broken)?;
                if h.source == key.server && h.dest == key.client {
                    self.stats.frames_in += 1;
                    return Ok(apdu);
                }
                self.stats.late += 1;
            }
            self.fill().await?;
        }
    }

    // ---- APDUs -------------------------------------------------------------

    async fn send_apdu(&mut self, key: &Key, apdu: &[u8]) -> Result<()> {
        match self.framing {
            Framing::Hdlc => {
                self.hdlc_connect(key).await?;
                self.hdlc_send_apdu(key, apdu).await
            }
            Framing::Wrapper => {
                let w = wrapper::wrap(key.client, key.server, apdu).ok_or_else(|| {
                    SessionError::Protocol("APDU too long for the wrapper".into())
                })?;
                self.write(&w).await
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
        let r = r.unwrap_or(Err(SessionError::Timeout(self.timeout)));
        if let Err(e) = &r {
            if matches!(e, SessionError::Timeout(_) | SessionError::Protocol(_)) {
                self.assocs.remove(key);
                self.links.remove(key);
                // what is half read belongs to the request that timed out
                self.hdlc = FrameReader::default();
            }
        }
        r.map_err(|e| self.fail(e))
    }

    /// Send `apdu` and take one APDU back.
    async fn exchange(&mut self, key: &Key, apdu: &[u8]) -> Result<Vec<u8>> {
        self.send_apdu(key, apdu).await?;
        self.recv_apdu(key).await
    }

    /// Send a request and take the answer with its invoke id; others are
    /// late (skipped and counted), and so is a push.
    async fn ask(&mut self, key: &Key, apdu: &[u8], invoke: u8) -> Result<Response> {
        self.send_apdu(key, apdu).await?;
        loop {
            let answer = self.recv_apdu(key).await?;
            let resp = xdlms::parse_response(&answer)
                .map_err(|e| SessionError::Protocol(e.to_string()))?;
            match resp.invoke() {
                Some(id) if id != invoke => self.stats.late += 1,
                _ if matches!(resp, Response::Other(_)) => self.stats.late += 1,
                _ => return Ok(resp),
            }
        }
    }

    async fn disc(&mut self, key: &Key) -> Result<()> {
        self.hdlc_send(key, hdlc::DISC, false, Vec::new()).await?;
        loop {
            let f = self.hdlc_frame(key).await?;
            if matches!(Control::of(f.control), Control::U(hdlc::UA | hdlc::DM)) {
                return Ok(());
            }
        }
    }

    /// Open the association of `login` unless it is open.
    pub async fn associate(&mut self, login: &Login) -> Result<()> {
        let key = login.key;
        if self.assocs.contains_key(&key) {
            return Ok(());
        }
        let aarq = acse::aarq(&login.auth, acse::PROPOSED, login.max_pdu);
        let started = Instant::now();
        let r = match self.check_alive() {
            Ok(()) => tokio::time::timeout(self.timeout, self.exchange(&key, &aarq)).await,
            Err(e) => Ok(Err(e)),
        };
        let aare = match self.settle(&key, r) {
            Ok(a) => a,
            Err(e) => {
                self.count::<()>(&Err(e.clone()), started);
                return Err(e);
            }
        };
        let r = match acse::parse_aare(&aare) {
            Ok(Aare::Accepted {
                conformance,
                max_pdu,
            }) => {
                self.assocs.insert(
                    key,
                    Assoc {
                        conformance,
                        max_pdu,
                        no_lists: false,
                    },
                );
                Ok(())
            }
            Ok(Aare::Rejected(why)) => {
                // the HDLC link stays up for another try with other
                // credentials; nothing else is open
                Err(SessionError::Refused(why))
            }
            Err(e) => Err(SessionError::Protocol(format!("AARE: {e}"))),
        };
        self.count(&r, started);
        r
    }

    /// Release the association of `key` (RLRQ over the wrapper, DISC over
    /// HDLC).
    pub async fn release(&mut self, key: &Key) -> Result<()> {
        if self.assocs.remove(key).is_none() && !self.links.contains_key(key) {
            return Ok(());
        }
        self.check_alive()?;
        let t = self.timeout;
        let r = match self.framing {
            Framing::Wrapper => tokio::time::timeout(t, self.exchange(key, &acse::RLRQ))
                .await
                .map(|r| r.map(drop)),
            Framing::Hdlc => {
                self.links.remove(key);
                tokio::time::timeout(t, self.disc(key)).await
            }
        };
        self.settle(key, r)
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
        let key = login.key;
        let invoke = self.next_invoke();
        let apdu = build(invoke);
        if let Some(a) = self.assocs.get(&key) {
            if apdu.len() > usize::from(a.max_pdu) && a.max_pdu > 0 {
                return Err(SessionError::Access(format!(
                    "request of {} bytes, longer than the meter takes ({})",
                    apdu.len(),
                    a.max_pdu
                )));
            }
        }
        let started = Instant::now();
        let r = match self.check_alive() {
            Ok(()) => tokio::time::timeout(self.timeout, self.ask(&key, &apdu, invoke)).await,
            Err(e) => Ok(Err(e)),
        };
        let r = match self.settle(&key, r) {
            Ok(Response::Exception { state, service }) => {
                Err(SessionError::Access(xdlms::exception_text(state, service)))
            }
            Ok(Response::ServiceError {
                service,
                kind,
                code,
            }) => Err(SessionError::Access(format!(
                "confirmed service error {service}/{kind}/{code}"
            ))),
            other => other,
        };
        self.count(&r, started);
        r
    }

    /// Get one attribute (blocks joined).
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
                    .map_err(|e| SessionError::Protocol(format!("{attr}: {e}")))?),
                Err(refusal) => Err(refusal),
            },
            other => return Err(unexpected(&other)),
        };
        if let Ok(d) = &result {
            self.remember(login.key, *attr, d);
        }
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
            return Err(SessionError::Protocol(format!("first block is {block}")));
        }
        while !last {
            if block >= MAX_BLOCKS || raw.len() > MAX_ANSWER {
                return Err(SessionError::Protocol("answer too long".into()));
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
                    return Err(SessionError::Protocol(format!(
                        "block {b} after block {block}"
                    )))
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
            .is_some_and(|a| a.conformance & acse::MULTIPLE_REFERENCES != 0 && !a.no_lists)
    }

    /// Get several attributes: one `Get-Request-With-List` when the meter
    /// takes lists, else one Get each. A meter that refuses the list
    /// (an exception) is asked one by one from then on.
    pub async fn get_many(
        &mut self,
        login: &Login,
        attrs: &[AttrRef],
    ) -> Result<Vec<Result<Data>>> {
        let refused = |r: GetResult| r.map_err(|why| SessionError::Access(why.to_string()));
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
                Ok(raw) => xdlms::parse_list_body(&raw)
                    .map_err(|e| SessionError::Protocol(e.to_string()))?,
                Err(refusal) => return Err(SessionError::Access(refusal.to_string())),
            },
            other => return Err(unexpected(&other)),
        };
        if results.len() != attrs.len() {
            return Err(SessionError::Protocol(format!(
                "{} results for {} attributes",
                results.len(),
                attrs.len()
            )));
        }
        for (a, r) in attrs.iter().zip(&results) {
            if let Ok(d) = r {
                self.remember(login.key, *a, d);
            }
        }
        Ok(results)
    }

    /// Set one attribute.
    pub async fn set(&mut self, login: &Login, attr: &AttrRef, value: &Data) -> Result<()> {
        let resp = self
            .request(login, |id| xdlms::set_normal(id, attr, value))
            .await?;
        match resp {
            Response::Set { result: 0, .. } => Ok(()),
            Response::Set { result, .. } => {
                Err(SessionError::Access(xdlms::Refusal(result).to_string()))
            }
            other => Err(unexpected(&other)),
        }
    }

    /// Invoke a method (`method.attr` is the method id).
    pub async fn action(
        &mut self,
        login: &Login,
        method: &AttrRef,
        args: Option<&Data>,
    ) -> Result<Option<GetResult>> {
        let resp = self
            .request(login, |id| xdlms::action_normal(id, method, args))
            .await?;
        match resp {
            Response::Action {
                result: 0, data, ..
            } => Ok(data),
            Response::Action { result, .. } => {
                Err(SessionError::Access(xdlms::action_result_name(result)))
            }
            other => Err(unexpected(&other)),
        }
    }
}

fn unexpected(r: &Response) -> SessionError {
    SessionError::Protocol(format!("unexpected answer {r:?}"))
}

/// The client address of HDLC (one octet: below 128).
fn client_octet(key: &Key) -> Result<u8> {
    u8::try_from(key.client)
        .ok()
        .filter(|c| *c < 0x80)
        .ok_or_else(|| SessionError::Protocol(format!("HDLC client address {} > 127", key.client)))
}
