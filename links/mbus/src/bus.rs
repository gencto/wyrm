//! The M-Bus master on one line (a serial port or a transparent TCP
//! gateway): requests, answers, read cycles and scans.
//!
//! M-Bus has no transaction ids. A late answer is never taken for the next
//! request because every request starts with an empty input: what waits
//! on the line is dropped before the request is sent ([`Bus::exchange`]).
//! An answer that arrives broken (checksum, stop byte, cut short) is asked
//! for again `retries` times with the same FCB, so the meter repeats the
//! same telegram; no answer at all is not repeated (the meter is silent).
//!
//! A read cycle ([`Bus::cycle`]) is: reset (`SND_NKE` or an application
//! reset) or a secondary selection (`SND_UD` CI 52 to address 253), then
//! `REQ_UD2` with the FCB toggled for each next telegram while the meter
//! says that more records follow (`DIF 1F`), at most `max_telegrams`.
//!
//! A secondary scan ([`Bus::scan_secondary`]) selects with wildcards: no
//! answer means no meter matches, one acknowledge one meter, anything else
//! (a broken byte, two acknowledges) a collision, which is split by the
//! next digit of the identification (as libmbus and the M-Bus
//! documentation do).

use crate::frame::{self, Ci, Control, Frame, FrameError, FrameKind, Parsed, ADDR_NETWORK};
use crate::records::{self, Header, Ident, RecordError, Telegram};
use std::io;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use wyrm_driver_api::{Outcome, Outcomes};
use wyrm_link_io::{Instant, SerialPort};

/// A byte stream to the bus.
pub trait Wire: AsyncRead + AsyncWrite + Send + Unpin {
    /// Set the RTS line of a serial port (RS-485 direction control).
    /// A stream without one refuses it.
    fn set_rts(&mut self, _level: bool) -> std::io::Result<()> {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "this line has no RTS",
        ))
    }
}

#[cfg(feature = "native")]
impl Wire for tokio::net::TcpStream {}

impl Wire for SerialPort {
    fn set_rts(&mut self, level: bool) -> std::io::Result<()> {
        SerialPort::set_rts(self, level)
    }
}

/// How the master turns an RS-485 line around (half duplex: one
/// transceiver sends or listens).
#[derive(Debug, Clone, Copy, PartialEq, Eq, wyrm_driver_api::ParamEnum)]
pub enum Direction {
    /// The adapter switches by itself (automatic direction control).
    Auto,
    /// RTS high while sending, low while listening.
    Rts,
    /// RTS low while sending, high while listening.
    RtsInverted,
}

/// A half-duplex (RS-485) line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HalfDuplex {
    pub direction: Direction,
    /// The adapter hears its own frame: those bytes are read and dropped
    /// before the answer is looked for.
    pub echo: bool,
    /// Wait between switching to send and the first byte.
    pub before: Duration,
    /// Wait after the last byte has left before switching to listen.
    pub after: Duration,
    /// Time of one character on the line (start, data, parity, stop).
    pub char_time: Duration,
}

impl HalfDuplex {
    /// The RTS level while sending, if the master drives RTS.
    pub fn sending(&self) -> Option<bool> {
        match self.direction {
            Direction::Auto => None,
            Direction::Rts => Some(true),
            Direction::RtsInverted => Some(false),
        }
    }

    /// How long `n` bytes take on the line.
    pub fn on_line(&self, n: usize) -> Duration {
        self.char_time * u32::try_from(n).unwrap_or(u32::MAX)
    }
}

/// The time of one character: a start bit, the data bits, a parity bit
/// unless none, the stop bits.
pub fn char_time(baud: u32, data_bits: u8, parity: bool, stop_bits: u8) -> Duration {
    let bits = 1 + u32::from(data_bits) + u32::from(parity) + u32::from(stop_bits);
    let nanos = u64::from(bits) * 1_000_000_000 / u64::from(baud.max(1));
    Duration::from_nanos(nanos)
}

/// How long a selection waits for a second answer after the first
/// acknowledge (a collision), at most.
const GAP: Duration = Duration::from_millis(50);
/// Most selections of one secondary scan.
const MAX_SELECTIONS: usize = 5000;

/// The text of [`BusError::NoEcho`].
const NO_ECHO: &str = "no echo of the request (is echo on for this adapter?)";
/// The text of [`BusError::EchoDiffers`].
const ECHO_DIFFERS: &str = "the echo differs from the request: another sender on the line";
/// The text of a connection the other side closed.
const CLOSED: &str = "connection closed";

/// Why a request failed.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BusError {
    #[error("no answer")]
    Silent,
    #[error("broken answer ({0}) after {1} tries")]
    Broken(FrameError, u32),
    #[error("several meters answered at once")]
    Collision,
    #[error("unexpected answer: {got} instead of {wanted}")]
    Unexpected { got: FrameKind, wanted: FrameKind },
    #[error("unexpected answer: RSP_UD from address {got} to a request to {wanted}")]
    OtherAddress { got: u8, wanted: u8 },
    #[error("more than {MAX_SELECTIONS} selections: the scan stopped")]
    TooManySelections,
    #[error("request too long")]
    RequestTooLong,
    #[error("answer not understood: {0}")]
    Records(#[from] RecordError),
    /// RS-485 with echo: the adapter did not hear its own request.
    #[error("connection: {NO_ECHO}")]
    NoEcho,
    /// RS-485 with echo: what came back is not the request.
    #[error("connection: {ECHO_DIFFERS}")]
    EchoDiffers,
    #[error("connection: {1}")]
    Io(io::ErrorKind, String),
}

impl BusError {
    /// The line itself failed (it must be opened again): its text.
    pub fn connection(&self) -> Option<String> {
        match self {
            BusError::Io(_, m) => Some(m.clone()),
            BusError::NoEcho => Some(NO_ECHO.to_owned()),
            BusError::EchoDiffers => Some(ECHO_DIFFERS.to_owned()),
            _ => None,
        }
    }

    fn closed() -> BusError {
        BusError::Io(io::ErrorKind::UnexpectedEof, CLOSED.to_owned())
    }
}

/// A secondary address or a mask of one: eight digits of the
/// identification (`F` = any), manufacturer, version and medium (`FF…` =
/// any).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Secondary {
    /// The identification as written, two digits per byte, first digits
    /// first.
    pub id: [u8; 4],
    /// The manufacturer code, high byte first.
    pub manufacturer: [u8; 2],
    pub version: u8,
    pub medium: u8,
}

/// Why a secondary address does not parse.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AddressError {
    #[error(
        "expected 8 digits of the identification (F = any), or id.mmmm.vv.mm with the \
         manufacturer, version and medium in hex: {0:?}"
    )]
    Form(String),
}

impl Secondary {
    /// Any meter.
    pub const ANY: Secondary = Secondary {
        id: [0xFF; 4],
        manufacturer: [0xFF; 2],
        version: 0xFF,
        medium: 0xFF,
    };

    /// `12345678`, `1234FFFF` or `12345678.4024.01.07`.
    pub fn parse(text: &str) -> Result<Secondary, AddressError> {
        let bad = || AddressError::Form(text.to_owned());
        let parts: Vec<&str> = text.trim().split('.').collect();
        let part = |s: &str, n: usize| {
            wyrm_core::hex::decode(s)
                .filter(|b| b.len() == n)
                .ok_or_else(bad)
        };
        let (id, rest) = match parts.as_slice() {
            [id] => (part(id, 4)?, None),
            [id, m, v, md] => (part(id, 4)?, Some((part(m, 2)?, part(v, 1)?, part(md, 1)?))),
            _ => return Err(bad()),
        };
        let digit_ok = |n: u8| n <= 9 || n == 0x0F;
        if !id.iter().all(|b| digit_ok(b >> 4) && digit_ok(b & 0x0F)) {
            return Err(bad());
        }
        let mut s = Secondary {
            id: [0; 4],
            ..Secondary::ANY
        };
        for (o, b) in s.id.iter_mut().zip(&id) {
            *o = *b;
        }
        if let Some((m, v, md)) = rest {
            for (o, b) in s.manufacturer.iter_mut().zip(&m) {
                *o = *b;
            }
            s.version = v.first().copied().unwrap_or(0xFF);
            s.medium = md.first().copied().unwrap_or(0xFF);
        }
        Ok(s)
    }

    /// The secondary address of a meter that told its identification;
    /// `None` when a digit of it is A–E (no address selects it).
    pub fn of(ident: &Ident) -> Option<Secondary> {
        let digit_ok = |n: u8| n <= 9 || n == 0x0F;
        if !ident
            .id
            .0
            .iter()
            .all(|b| digit_ok(b >> 4) && digit_ok(b & 0x0F))
        {
            return None;
        }
        Some(Secondary {
            id: ident.id.0,
            manufacturer: ident.manufacturer.0.to_be_bytes(),
            version: ident.version,
            medium: ident.medium.0,
        })
    }

    /// The selection data of a SND_UD CI 52: everything least significant
    /// byte first.
    pub fn selection(&self) -> Vec<u8> {
        let mut out: Vec<u8> = self.id.iter().rev().copied().collect();
        out.push(self.manufacturer[1]);
        out.push(self.manufacturer[0]);
        out.push(self.version);
        out.push(self.medium);
        out
    }

    /// The mask of a selection's data.
    pub fn from_selection(data: &[u8]) -> Option<Secondary> {
        let [i0, i1, i2, i3, m0, m1, version, medium] = <[u8; 8]>::try_from(data).ok()?;
        Some(Secondary {
            id: [i3, i2, i1, i0],
            manufacturer: [m1, m0],
            version,
            medium,
        })
    }

    /// Digit `pos` (0 = the first) of the identification; `0xF` = any.
    pub fn digit(&self, pos: usize) -> u8 {
        let b = self.id.get(pos / 2).copied().unwrap_or(0xFF);
        if pos.is_multiple_of(2) {
            b >> 4
        } else {
            b & 0x0F
        }
    }

    /// This mask with digit `pos` set to `d`.
    pub fn with_digit(mut self, pos: usize, d: u8) -> Secondary {
        if let Some(b) = self.id.get_mut(pos / 2) {
            *b = if pos.is_multiple_of(2) {
                (*b & 0x0F) | (d << 4)
            } else {
                (*b & 0xF0) | (d & 0x0F)
            };
        }
        self
    }

    /// Whether a meter of `ident` answers this mask (without an
    /// allocation).
    pub fn matches(&self, ident: &Ident) -> bool {
        let Some(other) = Secondary::of(ident) else {
            return false;
        };
        let digits = (0..8).all(|i| self.digit(i) == 0x0F || self.digit(i) == other.digit(i));
        digits
            && (self.manufacturer == [0xFF; 2] || self.manufacturer == other.manufacturer)
            && (self.version == 0xFF || self.version == other.version)
            && (self.medium == 0xFF || self.medium == other.medium)
    }

    /// The identification's eight digits (`F` for any).
    pub fn id_text(&self) -> String {
        wyrm_core::hex::encode_upper(self.id)
    }
}

impl std::fmt::Display for Secondary {
    /// `12345678` when the rest is any, else `12345678.4024.01.07`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.manufacturer == [0xFF; 2] && self.version == 0xFF && self.medium == 0xFF {
            write!(f, "{}", self.id_text())
        } else {
            write!(
                f,
                "{}.{}.{}.{}",
                self.id_text(),
                wyrm_core::hex::encode_upper(self.manufacturer),
                wyrm_core::hex::encode_upper([self.version]),
                wyrm_core::hex::encode_upper([self.medium])
            )
        }
    }
}

/// Which meter a request is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Meter {
    Primary(u8),
    Secondary(Secondary),
}

/// What a read cycle does before its first `REQ_UD2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    /// `SND_NKE` (secondary: to address 253 before the selection).
    SndNke,
    /// `SND_UD` CI 50.
    ApplicationReset,
    Nothing,
}

/// The answer to a selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Select {
    None,
    One,
    Collision,
}

/// All telegrams of one read cycle.
#[derive(Debug, Clone, PartialEq)]
pub struct Cycle {
    pub telegrams: Vec<Telegram>,
    /// The meter had more telegrams than `max_telegrams`.
    pub truncated: bool,
}

/// A meter a scan found.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// How it was found: the primary address or the selection.
    pub target: Meter,
    pub state: FoundState,
}

/// What a scan learned of a meter it found.
#[derive(Debug, Clone, PartialEq)]
pub enum FoundState {
    /// It answered `REQ_UD2`: its header and the A field of its answer.
    Read { header: Header, primary: u8 },
    /// It answered the reset or selection, but `REQ_UD2` failed.
    Failed { error: BusError },
    /// The reset of a primary address was answered wrongly (two meters on
    /// one address?).
    Clash { primary: u8, error: BusError },
    /// Several meters with this identification (a secondary scan).
    Collision,
}

impl FoundState {
    /// Why the meter was not read.
    pub fn error(&self) -> Option<String> {
        match self {
            FoundState::Read { .. } => None,
            FoundState::Failed { error } => Some(error.to_string()),
            FoundState::Clash { error, .. } => {
                Some(format!("{error} (two meters on one address?)"))
            }
            FoundState::Collision => Some("several meters with this identification".to_owned()),
        }
    }

    /// The meter's primary address, as its answer said.
    pub fn primary(&self) -> Option<u8> {
        match self {
            FoundState::Read { primary, .. } | FoundState::Clash { primary, .. } => Some(*primary),
            FoundState::Failed { .. } | FoundState::Collision => None,
        }
    }

    /// Its header, when it answered `REQ_UD2`.
    pub fn header(&self) -> Option<&Header> {
        match self {
            FoundState::Read { header, .. } => Some(header),
            _ => None,
        }
    }
}

/// What one read of the line gave.
enum Got {
    Frame(Frame),
    Silent,
    Bad(FrameError),
}

/// The master on one line.
pub struct Bus {
    io: Box<dyn Wire>,
    buf: Vec<u8>,
    timeout: Duration,
    retries: u8,
    /// The next class-2 frame count bit, indexed by primary or selection address.
    next_fcb: [bool; 256],
    /// RS-485: direction control and echo.
    half: Option<HalfDuplex>,
    /// Requests and their fate since the last [`Bus::take_outcomes`].
    outcomes: Outcomes,
}

fn io_error(e: io::Error) -> BusError {
    BusError::Io(e.kind(), e.to_string())
}

impl Bus {
    pub fn new(io: Box<dyn Wire>, timeout: Duration, retries: u8) -> Bus {
        Bus {
            io,
            buf: Vec::new(),
            timeout,
            retries,
            next_fcb: [true; 256],
            half: None,
            outcomes: Outcomes::default(),
        }
    }

    /// The line is half duplex (RS-485). With RTS direction control the
    /// line is put to listen at once.
    pub fn half_duplex(mut self, half: HalfDuplex) -> Result<Bus, BusError> {
        if let Some(sending) = half.sending() {
            self.io.set_rts(!sending).map_err(io_error)?;
        }
        self.half = Some(half);
        Ok(self)
    }

    /// The outcomes since the last call.
    pub fn take_outcomes(&mut self) -> Outcomes {
        std::mem::take(&mut self.outcomes)
    }

    /// Drop whatever waits on the line: an answer that came too late is
    /// never taken for the next one. A line that has more all the time is
    /// left after [`GAP`], and the request has its own bound.
    async fn drain(&mut self) -> Result<(), BusError> {
        self.buf.clear();
        let until = Instant::now() + GAP.min(self.timeout);
        let mut tmp = [0u8; 256];
        loop {
            match wyrm_link_io::timeout(Duration::ZERO, self.io.read(&mut tmp)).await {
                Ok(Ok(0)) => return Err(BusError::closed()),
                Ok(Ok(_)) if Instant::now() >= until => return Ok(()),
                Ok(Ok(_)) => continue,
                Ok(Err(e)) => return Err(io_error(e)),
                Err(_elapsed) => return Ok(()),
            }
        }
    }

    async fn send(&mut self, f: &Frame) -> Result<(), BusError> {
        let bytes = f.encode().ok_or(BusError::RequestTooLong)?;
        let Some(half) = self.half else {
            self.io.write_all(&bytes).await.map_err(io_error)?;
            return self.io.flush().await.map_err(io_error);
        };
        let sending = half.sending();
        if let Some(level) = sending {
            self.io.set_rts(level).map_err(io_error)?;
            if !half.before.is_zero() {
                wyrm_link_io::sleep(half.before).await;
            }
        }
        let started = Instant::now();
        let written = async {
            self.io.write_all(&bytes).await?;
            self.io.flush().await
        }
        .await;
        if let Some(level) = sending {
            // A flush hands the bytes to the driver, not to the wire: the
            // line stays in send until the last character has left.
            wyrm_link_io::sleep_until(started + half.on_line(bytes.len()) + half.after).await;
            self.io.set_rts(!level).map_err(io_error)?;
        }
        written.map_err(io_error)?;
        if half.echo {
            self.skip_echo(&bytes, half).await?;
        }
        Ok(())
    }

    /// Read back our own frame from an adapter that echoes it. Bytes that
    /// differ are a second sender on the line.
    async fn skip_echo(&mut self, sent: &[u8], half: HalfDuplex) -> Result<(), BusError> {
        let deadline = Instant::now() + half.on_line(sent.len()) + self.timeout;
        let mut tmp = [0u8; 512];
        while self.buf.len() < sent.len() {
            match wyrm_link_io::timeout_at(deadline, self.io.read(&mut tmp)).await {
                Ok(Ok(0)) => return Err(BusError::closed()),
                Ok(Ok(n)) => self.buf.extend_from_slice(tmp.get(..n).unwrap_or_default()),
                Ok(Err(e)) => return Err(io_error(e)),
                Err(_elapsed) => {
                    self.buf.clear();
                    return Err(BusError::NoEcho);
                }
            }
        }
        let same = self.buf.get(..sent.len()) == Some(sent);
        self.buf.drain(..sent.len());
        if same {
            Ok(())
        } else {
            self.buf.clear();
            Err(BusError::EchoDiffers)
        }
    }

    /// Read until one frame is there or `wait` is over. Bytes before a
    /// start byte are skipped.
    async fn receive(&mut self, wait: Duration) -> Result<Got, BusError> {
        let deadline = Instant::now() + wait;
        let mut garbage = false;
        let mut again = false;
        let mut tmp = [0u8; 512];
        loop {
            match frame::parse(&self.buf) {
                Parsed::Frame(f, used) => {
                    self.buf.drain(..used);
                    return Ok(Got::Frame(f));
                }
                Parsed::Bad(FrameError::Garbage | FrameError::Length, used) => {
                    garbage = true;
                    self.buf.drain(..used.min(self.buf.len()));
                    continue;
                }
                Parsed::Bad(e, used) => {
                    self.buf.drain(..used.min(self.buf.len()));
                    return Ok(Got::Bad(e));
                }
                Parsed::Need(_) => {}
            }
            // `timeout_at` does not look at its timer while reads are ready
            let read = if again && Instant::now() >= deadline {
                None
            } else {
                let read = wyrm_link_io::timeout_at(deadline, self.io.read(&mut tmp));
                read.await.ok()
            };
            again = true;
            match read {
                Some(Ok(0)) => return Err(BusError::closed()),
                Some(Ok(n)) => self.buf.extend_from_slice(tmp.get(..n).unwrap_or_default()),
                Some(Err(e)) => return Err(io_error(e)),
                None if !self.buf.is_empty() => {
                    self.buf.clear();
                    return Ok(Got::Bad(FrameError::Truncated));
                }
                None if garbage => return Ok(Got::Bad(FrameError::Garbage)),
                None => return Ok(Got::Silent),
            }
        }
    }

    /// Nothing more arrives within `gap`.
    async fn quiet(&mut self, gap: Duration) -> Result<bool, BusError> {
        if !self.buf.is_empty() {
            return Ok(false);
        }
        let mut tmp = [0u8; 64];
        match wyrm_link_io::timeout(gap, self.io.read(&mut tmp)).await {
            Ok(Ok(0)) => Err(BusError::closed()),
            Ok(Ok(_)) => Ok(false),
            Ok(Err(e)) => Err(io_error(e)),
            Err(_elapsed) => Ok(true),
        }
    }

    /// Let what still arrives pass, until the line is quiet or `until`.
    async fn let_pass(&mut self, until: Instant) -> Result<(), BusError> {
        while !self.quiet(GAP.min(self.timeout)).await? {
            self.buf.clear();
            if Instant::now() >= until {
                break;
            }
        }
        self.buf.clear();
        Ok(())
    }

    /// Send `f` and take its answer; a broken answer is asked for again
    /// (`retries` times), no answer is [`BusError::Silent`].
    async fn exchange(&mut self, f: &Frame) -> Result<Frame, BusError> {
        let mut last = FrameError::Truncated;
        let tries = u32::from(self.retries) + 1;
        for _ in 0..tries {
            self.drain().await?;
            let sent = Instant::now();
            self.send(f).await?;
            match self.receive(self.timeout).await? {
                Got::Frame(answer) => {
                    self.outcomes.push(Outcome::Reply(sent.elapsed()));
                    return Ok(answer);
                }
                Got::Silent => {
                    self.outcomes.push(Outcome::Timeout);
                    return Err(BusError::Silent);
                }
                Got::Bad(e) => {
                    self.outcomes.push(Outcome::Error);
                    last = e;
                }
            }
        }
        Err(BusError::Broken(last, tries))
    }

    /// A request answered by an acknowledge.
    async fn acknowledged(&mut self, f: &Frame) -> Result<(), BusError> {
        match self.exchange(f).await? {
            Frame::Ack => Ok(()),
            other => Err(BusError::Unexpected {
                got: other.kind(),
                wanted: FrameKind::Ack,
            }),
        }
    }

    /// `SND_NKE` to `a`: the meter resets its link layer.
    pub async fn snd_nke(&mut self, a: u8) -> Result<(), BusError> {
        self.acknowledged(&Frame::short(Control::SndNke, a)).await?;
        self.next_fcb[usize::from(a)] = true;
        Ok(())
    }

    /// `SND_UD` to `a` with `ci` and `data`.
    pub async fn snd_ud(&mut self, a: u8, ci: Ci, data: Vec<u8>) -> Result<(), BusError> {
        let f = Frame::Long {
            c: Control::SndUd { fcb: false },
            a,
            ci,
            data,
        };
        self.acknowledged(&f).await?;
        if ci == Ci::Reset {
            self.next_fcb[usize::from(a)] = true;
        }
        Ok(())
    }

    /// `REQ_UD2` to `a`: one telegram.
    async fn req_ud2(&mut self, a: u8) -> Result<Telegram, BusError> {
        let fcb = self.next_fcb[usize::from(a)];
        match self
            .exchange(&Frame::short(Control::ReqUd2 { fcb }, a))
            .await?
        {
            Frame::Long {
                c: Control::RspUd { .. },
                a: from,
                ci,
                data,
            } => {
                if a != ADDR_NETWORK && from != a {
                    return Err(BusError::OtherAddress {
                        got: from,
                        wanted: a,
                    });
                }
                self.next_fcb[usize::from(a)] = !fcb;
                Ok(records::parse_telegram(from, ci, data)?)
            }
            other => Err(BusError::Unexpected {
                got: other.kind(),
                wanted: FrameKind::RspUd,
            }),
        }
    }

    /// Select by secondary address (or a mask of one).
    pub async fn select(&mut self, s: &Secondary) -> Result<Select, BusError> {
        let f = Frame::Long {
            c: Control::SndUd { fcb: false },
            a: ADDR_NETWORK,
            ci: Ci::Select,
            data: s.selection(),
        };
        self.drain().await?;
        let sent = Instant::now();
        self.send(&f).await?;
        let until = Instant::now() + self.timeout;
        let got = self.receive(self.timeout).await?;
        let answer = match got {
            Got::Silent => {
                self.outcomes.push(Outcome::Timeout);
                return Ok(Select::None);
            }
            Got::Frame(Frame::Ack) if self.quiet(GAP.min(self.timeout)).await? => Select::One,
            Got::Frame(_) | Got::Bad(_) => Select::Collision,
        };
        self.outcomes.push(Outcome::Reply(sent.elapsed()));
        if answer == Select::Collision {
            // the rest of the answers
            self.let_pass(until).await?;
        }
        if answer == Select::One {
            self.next_fcb[usize::from(ADDR_NETWORK)] = true;
        }
        Ok(answer)
    }

    /// Select exactly one meter.
    async fn select_one(&mut self, s: &Secondary) -> Result<(), BusError> {
        match self.select(s).await? {
            Select::One => Ok(()),
            Select::None => Err(BusError::Silent),
            Select::Collision => Err(BusError::Collision),
        }
    }

    /// `SND_NKE` to address 253: the selected meter is deselected; its
    /// acknowledge (or none) is let pass.
    async fn deselect(&mut self) -> Result<(), BusError> {
        self.drain().await?;
        self.send(&Frame::short(Control::SndNke, ADDR_NETWORK))
            .await?;
        self.let_pass(Instant::now() + self.timeout).await
    }

    /// Address `target` for the next requests: its primary address, or
    /// 253 after selecting it.
    pub async fn reach(&mut self, target: &Meter, start: Start) -> Result<u8, BusError> {
        match target {
            Meter::Primary(a) => {
                match start {
                    Start::SndNke => self.snd_nke(*a).await?,
                    Start::ApplicationReset => self.snd_ud(*a, Ci::Reset, Vec::new()).await?,
                    Start::Nothing => {}
                }
                Ok(*a)
            }
            Meter::Secondary(s) => {
                if start == Start::SndNke {
                    self.deselect().await?;
                }
                self.select_one(s).await?;
                if start == Start::ApplicationReset {
                    self.snd_ud(ADDR_NETWORK, Ci::Reset, Vec::new()).await?;
                }
                Ok(ADDR_NETWORK)
            }
        }
    }

    /// One read cycle: every telegram of the meter (at most `max`).
    pub async fn cycle(
        &mut self,
        target: &Meter,
        start: Start,
        max: u8,
    ) -> Result<Cycle, BusError> {
        let a = self.reach(target, start).await?;
        let mut telegrams = Vec::new();
        let mut more = true;
        while more && telegrams.len() < usize::from(max.max(1)) {
            let t = self.req_ud2(a).await?;
            more = t.more;
            telegrams.push(t);
        }
        Ok(Cycle {
            telegrams,
            truncated: more,
        })
    }

    /// `SND_NKE` and `REQ_UD2` to every primary address of `from..=to`.
    pub async fn scan_primary(&mut self, from: u8, to: u8) -> Result<Vec<Found>, BusError> {
        let mut found = Vec::new();
        for a in from..=to.min(frame::MAX_PRIMARY) {
            let target = Meter::Primary(a);
            match self.snd_nke(a).await {
                Ok(()) => {}
                Err(BusError::Silent) => continue,
                Err(e) if e.connection().is_some() => return Err(e),
                Err(error) => {
                    found.push(Found {
                        target,
                        state: FoundState::Clash { primary: a, error },
                    });
                    continue;
                }
            }
            found.push(self.read_found(target, a).await?);
        }
        Ok(found)
    }

    /// The header of a meter that answered, for a scan.
    async fn read_found(&mut self, target: Meter, a: u8) -> Result<Found, BusError> {
        let state = match self.req_ud2(a).await {
            Ok(t) => FoundState::Read {
                header: t.header,
                primary: t.address,
            },
            Err(e) if e.connection().is_some() => return Err(e),
            Err(error) => FoundState::Failed { error },
        };
        Ok(Found { target, state })
    }

    /// Every meter that matches `mask`, by wildcard selections; a
    /// collision is split by the next digit of the identification.
    pub async fn scan_secondary(&mut self, mask: Secondary) -> Result<Vec<Found>, BusError> {
        let mut found = Vec::new();
        let mut selections = 0usize;
        let first = (0..8).find(|i| mask.digit(*i) == 0x0F);
        let Some(first) = first else {
            // no wildcard digit: one selection
            match self.select(&mask).await? {
                Select::None => {}
                Select::One => found.push(
                    self.read_found(Meter::Secondary(mask), ADDR_NETWORK)
                        .await?,
                ),
                Select::Collision => found.push(collision(mask)),
            }
            return Ok(found);
        };
        let mut stack = vec![(mask, first)];
        while let Some((m, pos)) = stack.pop() {
            for d in (0..=9u8).rev() {
                selections += 1;
                if selections > MAX_SELECTIONS {
                    return Err(BusError::TooManySelections);
                }
                let probe = m.with_digit(pos, d);
                match self.select(&probe).await? {
                    Select::None => {}
                    Select::One => {
                        found.push(
                            self.read_found(Meter::Secondary(probe), ADDR_NETWORK)
                                .await?,
                        );
                    }
                    Select::Collision => match (pos + 1..8).find(|i| probe.digit(*i) == 0x0F) {
                        Some(next) => stack.push((probe, next)),
                        None => found.push(collision(probe)),
                    },
                }
            }
        }
        found.sort_by_key(|f| match f.target {
            Meter::Secondary(s) => s.id,
            Meter::Primary(_) => [0; 4],
        });
        Ok(found)
    }
}

fn collision(s: Secondary) -> Found {
    Found {
        target: Meter::Secondary(s),
        state: FoundState::Collision,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secondary_addresses() {
        let s = Secondary::parse("12345678").unwrap();
        assert_eq!(
            s.selection(),
            vec![0x78, 0x56, 0x34, 0x12, 0xFF, 0xFF, 0xFF, 0xFF]
        );
        assert_eq!(s.to_string(), "12345678");
        let s = Secondary::parse("12345678.4024.01.07").unwrap();
        assert_eq!(
            s.selection(),
            vec![0x78, 0x56, 0x34, 0x12, 0x24, 0x40, 0x01, 0x07]
        );
        assert_eq!(s.to_string(), "12345678.4024.01.07");
        assert_eq!(Secondary::from_selection(&s.selection()), Some(s));
        let m = Secondary::parse("1234ffff").unwrap();
        assert_eq!(m.digit(3), 4);
        assert_eq!(m.digit(4), 0x0F);
        assert_eq!(m.with_digit(4, 7).to_string(), "12347FFF");
        let ident = Ident {
            id: records::Id([0x12, 0x34, 0x56, 0x78]),
            manufacturer: crate::units::Manufacturer(0x4024),
            version: 1,
            medium: crate::units::Medium(7),
        };
        assert_eq!(
            Secondary::of(&ident).unwrap().to_string(),
            "12345678.4024.01.07"
        );
        let odd = Ident {
            id: records::Id([0x12, 0x34, 0x56, 0x7A]),
            ..ident.clone()
        };
        assert_eq!(Secondary::of(&odd), None);
        assert!(!Secondary::ANY.matches(&odd));
        assert!(m.matches(&ident));
        assert!(Secondary::ANY.matches(&ident));
        assert!(!Secondary::parse("1235FFFF").unwrap().matches(&ident));
        assert!(!Secondary::parse("FFFFFFFF.4024.02.FF")
            .unwrap()
            .matches(&ident));
        for bad in [
            "1234567",
            "1234567A",
            "12345678.40.01.07",
            "",
            "12345678.4024.01",
        ] {
            assert!(Secondary::parse(bad).is_err(), "{bad}");
        }
    }

    /// A line that records its RTS levels with their times.
    struct Line {
        io: tokio::io::DuplexStream,
        rts: std::sync::Arc<std::sync::Mutex<Vec<(bool, Instant)>>>,
    }

    impl AsyncRead for Line {
        fn poll_read(
            mut self: std::pin::Pin<&mut Self>,
            cx: &mut std::task::Context<'_>,
            buf: &mut tokio::io::ReadBuf<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::pin::Pin::new(&mut self.io).poll_read(cx, buf)
        }
    }

    impl AsyncWrite for Line {
        fn poll_write(
            mut self: std::pin::Pin<&mut Self>,
            cx: &mut std::task::Context<'_>,
            buf: &[u8],
        ) -> std::task::Poll<std::io::Result<usize>> {
            std::pin::Pin::new(&mut self.io).poll_write(cx, buf)
        }
        fn poll_flush(
            mut self: std::pin::Pin<&mut Self>,
            cx: &mut std::task::Context<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::pin::Pin::new(&mut self.io).poll_flush(cx)
        }
        fn poll_shutdown(
            mut self: std::pin::Pin<&mut Self>,
            cx: &mut std::task::Context<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::pin::Pin::new(&mut self.io).poll_shutdown(cx)
        }
    }

    impl Wire for Line {
        fn set_rts(&mut self, level: bool) -> std::io::Result<()> {
            self.rts.lock().unwrap().push((level, Instant::now()));
            Ok(())
        }
    }

    type Levels = std::sync::Arc<std::sync::Mutex<Vec<(bool, Instant)>>>;

    /// A meter that answers every request of `n` bytes with an
    /// acknowledge, after echoing the request (or `echo`, if given).
    fn line(n: usize, echo: Option<Vec<u8>>, mirror: bool) -> (Line, Levels) {
        let (a, mut b) = tokio::io::duplex(1024);
        tokio::spawn(async move {
            let mut req = vec![0u8; n];
            while b.read_exact(&mut req).await.is_ok() {
                let mut out = Vec::new();
                if mirror {
                    out.extend(echo.clone().unwrap_or_else(|| req.clone()));
                }
                out.push(0xE5);
                if b.write_all(&out).await.is_err() {
                    return;
                }
            }
        });
        let rts = Levels::default();
        (
            Line {
                io: a,
                rts: rts.clone(),
            },
            rts,
        )
    }

    fn half(direction: Direction, echo: bool) -> HalfDuplex {
        HalfDuplex {
            direction,
            echo,
            before: Duration::from_millis(2),
            after: Duration::from_millis(1),
            char_time: char_time(2400, 8, true, 1),
        }
    }

    #[test]
    fn character_times() {
        // 8E1: 11 bits.
        assert_eq!(char_time(2400, 8, true, 1), Duration::from_nanos(4_583_333));
        // 8N1: 10 bits.
        assert_eq!(
            char_time(9600, 8, false, 1),
            Duration::from_nanos(1_041_666)
        );
        let h = half(Direction::Rts, false);
        assert_eq!(h.on_line(5), Duration::from_nanos(22_916_665));
    }

    /// Noise before the answer is dropped in one step up to the next
    /// possible start byte, and the answer is read.
    #[tokio::test]
    async fn noise_before_an_answer_is_skipped() {
        let (a, mut b) = tokio::io::duplex(4096);
        tokio::spawn(async move {
            let mut req = [0u8; 5];
            while b.read_exact(&mut req).await.is_ok() {
                let mut out = vec![0x00u8; 1000];
                out.push(0xE5);
                if b.write_all(&out).await.is_err() {
                    return;
                }
            }
        });
        let rts = Levels::default();
        let mut bus = Bus::new(Box::new(Line { io: a, rts }), Duration::from_millis(500), 0);
        bus.snd_nke(5).await.unwrap();
        assert!(bus.buf.is_empty());
        assert_eq!(
            frame::parse(&[0u8; 1000]),
            Parsed::Bad(FrameError::Garbage, 1000)
        );
    }

    #[tokio::test]
    async fn rs485_turns_the_line_around_after_the_last_byte() {
        // SND_NKE to 5 is a short frame of five bytes.
        let (io, rts) = line(5, None, false);
        let h = half(Direction::Rts, false);
        let mut bus = Bus::new(Box::new(io), Duration::from_millis(500), 0)
            .half_duplex(h)
            .unwrap();
        bus.snd_nke(5).await.unwrap();
        let levels = rts.lock().unwrap().clone();
        let seen: Vec<bool> = levels.iter().map(|(l, _)| *l).collect();
        assert_eq!(seen, vec![false, true, false]);
        let held = levels[2].1 - levels[1].1;
        assert!(held >= h.before + h.on_line(5) + h.after, "{held:?}");
    }

    #[tokio::test]
    async fn rs485_inverted_rts() {
        let (io, rts) = line(5, None, false);
        let mut bus = Bus::new(Box::new(io), Duration::from_millis(500), 0)
            .half_duplex(half(Direction::RtsInverted, false))
            .unwrap();
        bus.snd_nke(5).await.unwrap();
        let seen: Vec<bool> = rts.lock().unwrap().iter().map(|(l, _)| *l).collect();
        assert_eq!(seen, vec![true, false, true]);
    }

    #[tokio::test]
    async fn rs485_drops_the_echo_of_its_request() {
        let (io, rts) = line(5, None, true);
        let mut bus = Bus::new(Box::new(io), Duration::from_millis(500), 0)
            .half_duplex(half(Direction::Auto, true))
            .unwrap();
        // Without the echo dropped, the request's own bytes would be taken
        // for a broken answer.
        bus.snd_nke(5).await.unwrap();
        bus.snd_nke(5).await.unwrap();
        assert!(rts.lock().unwrap().is_empty(), "auto never drives RTS");
    }

    #[tokio::test]
    async fn rs485_an_echo_that_differs_is_another_sender() {
        let (io, _) = line(5, Some(vec![0x10, 0x40, 0x07, 0x47, 0x16]), true);
        let mut bus = Bus::new(Box::new(io), Duration::from_millis(500), 0)
            .half_duplex(half(Direction::Auto, true))
            .unwrap();
        let e = bus.snd_nke(5).await.unwrap_err();
        assert_eq!(e, BusError::EchoDiffers);
        assert!(e.to_string().contains("another sender"), "{e}");
        assert!(e.connection().is_some());
    }

    #[tokio::test]
    async fn rs485_missing_echo_is_named() {
        let (io, _) = line(5, None, false);
        let mut bus = Bus::new(Box::new(io), Duration::from_millis(100), 0)
            .half_duplex(half(Direction::Auto, true))
            .unwrap();
        // The acknowledge alone is too short to be the echo.
        let e = bus.snd_nke(5).await.unwrap_err();
        assert_eq!(e, BusError::NoEcho);
        assert!(e.to_string().contains("no echo"), "{e}");
    }
}
