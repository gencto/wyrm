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

use crate::frame::{self, Frame, FrameError, Parsed, ADDR_NETWORK, CI_RESET, CI_SELECT};
use crate::records::{self, Header, Ident, RecordError, Telegram};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::time::Instant;
use wyrm_link_sdk::driver::Outcome;

/// A byte stream to the bus.
pub trait Wire: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Wire for T {}

/// How long a selection waits for a second answer after the first
/// acknowledge (a collision), at most.
const GAP: Duration = Duration::from_millis(50);
/// Most selections of one secondary scan.
const MAX_SELECTIONS: usize = 5000;

/// Why a request failed.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BusError {
    #[error("no answer")]
    Silent,
    #[error("broken answer ({0}) after {1} tries")]
    Broken(FrameError, u32),
    #[error("several meters answered at once")]
    Collision,
    #[error("unexpected answer: {0}")]
    Unexpected(String),
    #[error("answer not understood: {0}")]
    Records(#[from] RecordError),
    #[error("connection: {0}")]
    Io(String),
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

    /// The secondary address of a meter that told its identification.
    pub fn of(ident: &Ident) -> Option<Secondary> {
        Secondary::parse(&ident.secondary()).ok()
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

    /// Whether a meter of `ident` answers this mask.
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
    /// Its header, when it answered `REQ_UD2`.
    pub header: Option<Header>,
    /// The A field of its answer.
    pub primary: Option<u8>,
    /// Why it was not read.
    pub error: Option<String>,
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
    /// Requests and their fate since the last [`Bus::take_outcomes`].
    outcomes: Vec<Outcome>,
}

fn io_error(e: std::io::Error) -> BusError {
    BusError::Io(e.to_string())
}

impl Bus {
    pub fn new(io: Box<dyn Wire>, timeout: Duration, retries: u8) -> Bus {
        Bus {
            io,
            buf: Vec::new(),
            timeout,
            retries,
            outcomes: Vec::new(),
        }
    }

    /// The outcomes since the last call.
    pub fn take_outcomes(&mut self) -> Vec<Outcome> {
        std::mem::take(&mut self.outcomes)
    }

    /// Drop whatever waits on the line: an answer that came too late is
    /// never taken for the next one.
    async fn drain(&mut self) -> Result<(), BusError> {
        self.buf.clear();
        let mut tmp = [0u8; 256];
        loop {
            match tokio::time::timeout(Duration::ZERO, self.io.read(&mut tmp)).await {
                Ok(Ok(0)) => return Err(BusError::Io("connection closed".into())),
                Ok(Ok(_)) => continue,
                Ok(Err(e)) => return Err(io_error(e)),
                Err(_elapsed) => return Ok(()),
            }
        }
    }

    async fn send(&mut self, f: &Frame) -> Result<(), BusError> {
        let bytes = f
            .encode()
            .ok_or_else(|| BusError::Unexpected("request too long".into()))?;
        self.io.write_all(&bytes).await.map_err(io_error)?;
        self.io.flush().await.map_err(io_error)
    }

    /// Read until one frame is there or `wait` is over. Bytes before a
    /// start byte are skipped.
    async fn receive(&mut self, wait: Duration) -> Result<Got, BusError> {
        let deadline = Instant::now() + wait;
        let mut garbage = false;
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
            match tokio::time::timeout_at(deadline, self.io.read(&mut tmp)).await {
                Ok(Ok(0)) => return Err(BusError::Io("connection closed".into())),
                Ok(Ok(n)) => self.buf.extend_from_slice(tmp.get(..n).unwrap_or_default()),
                Ok(Err(e)) => return Err(io_error(e)),
                Err(_elapsed) if !self.buf.is_empty() => {
                    self.buf.clear();
                    return Ok(Got::Bad(FrameError::Truncated));
                }
                Err(_elapsed) if garbage => return Ok(Got::Bad(FrameError::Garbage)),
                Err(_elapsed) => return Ok(Got::Silent),
            }
        }
    }

    /// Nothing more arrives within `gap`.
    async fn quiet(&mut self, gap: Duration) -> Result<bool, BusError> {
        if !self.buf.is_empty() {
            return Ok(false);
        }
        let mut tmp = [0u8; 64];
        match tokio::time::timeout(gap, self.io.read(&mut tmp)).await {
            Ok(Ok(0)) => Err(BusError::Io("connection closed".into())),
            Ok(Ok(_)) => Ok(false),
            Ok(Err(e)) => Err(io_error(e)),
            Err(_elapsed) => Ok(true),
        }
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
            other => Err(BusError::Unexpected(format!(
                "{other:?} instead of an acknowledge"
            ))),
        }
    }

    /// `SND_NKE` to `a`: the meter resets its link layer.
    pub async fn snd_nke(&mut self, a: u8) -> Result<(), BusError> {
        self.acknowledged(&Frame::short(frame::SND_NKE, a)).await
    }

    /// `SND_UD` to `a` with `ci` and `data`.
    pub async fn snd_ud(&mut self, a: u8, ci: u8, data: Vec<u8>) -> Result<(), BusError> {
        let f = Frame::Long {
            c: frame::SND_UD,
            a,
            ci,
            data,
        };
        self.acknowledged(&f).await
    }

    /// `REQ_UD2` to `a`: one telegram.
    pub async fn req_ud2(&mut self, a: u8, fcb: bool) -> Result<Telegram, BusError> {
        let c = if fcb {
            frame::REQ_UD2 | frame::FCB
        } else {
            frame::REQ_UD2
        };
        match self.exchange(&Frame::short(c, a)).await? {
            Frame::Long {
                c,
                a: from,
                ci,
                data,
            } if frame::is_rsp_ud(c) && (a == ADDR_NETWORK || from == a) => {
                Ok(records::parse_telegram(from, ci, &data)?)
            }
            other => Err(BusError::Unexpected(format!("{other:?} instead of RSP_UD"))),
        }
    }

    /// Select by secondary address (or a mask of one).
    pub async fn select(&mut self, s: &Secondary) -> Result<Select, BusError> {
        let f = Frame::Long {
            c: frame::SND_UD,
            a: ADDR_NETWORK,
            ci: CI_SELECT,
            data: s.selection(),
        };
        self.drain().await?;
        let sent = Instant::now();
        self.send(&f).await?;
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
            // let the rest of the answers pass
            while !self.quiet(GAP.min(self.timeout)).await? {
                self.buf.clear();
            }
            self.buf.clear();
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
        self.send(&Frame::short(frame::SND_NKE, ADDR_NETWORK))
            .await?;
        while !self.quiet(GAP.min(self.timeout)).await? {
            self.buf.clear();
        }
        self.buf.clear();
        Ok(())
    }

    /// Address `target` for the next requests: its primary address, or
    /// 253 after selecting it.
    pub async fn reach(&mut self, target: &Meter, start: Start) -> Result<u8, BusError> {
        match target {
            Meter::Primary(a) => {
                match start {
                    Start::SndNke => self.snd_nke(*a).await?,
                    Start::ApplicationReset => self.snd_ud(*a, CI_RESET, Vec::new()).await?,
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
                    self.snd_ud(ADDR_NETWORK, CI_RESET, Vec::new()).await?;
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
        let mut fcb = true;
        let mut more = true;
        while more && telegrams.len() < usize::from(max.max(1)) {
            let t = self.req_ud2(a, fcb).await?;
            fcb = !fcb;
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
                Err(e @ BusError::Io(_)) => return Err(e),
                Err(e) => {
                    found.push(Found {
                        target,
                        header: None,
                        primary: Some(a),
                        error: Some(format!("{e} (two meters on one address?)")),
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
        Ok(match self.req_ud2(a, true).await {
            Ok(t) => Found {
                target,
                header: Some(t.header),
                primary: Some(t.address),
                error: None,
            },
            Err(e @ BusError::Io(_)) => return Err(e),
            Err(e) => Found {
                target,
                header: None,
                primary: None,
                error: Some(e.to_string()),
            },
        })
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
                    return Err(BusError::Unexpected(format!(
                        "more than {MAX_SELECTIONS} selections: the scan stopped"
                    )));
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
        header: None,
        primary: None,
        error: Some("several meters with this identification".into()),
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
            id: "12345678".into(),
            manufacturer: 0x4024,
            version: 1,
            medium: 7,
        };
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
}
