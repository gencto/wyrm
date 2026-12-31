//! An M-Bus line simulator (feature `sim`): a transparent TCP gateway
//! ([`spawn`]) or a serial line, which is a pseudo-terminal
//! ([`spawn_serial`]), with meters behind it, for tests and demos.
//!
//! Every meter has a primary address and a secondary address (its long
//! header), answers `SND_NKE`, `REQ_UD2` (several telegrams, the FCB
//! decides whether the last one is repeated or the next one sent),
//! selections by secondary address with wildcards (a selection several
//! meters match answers two acknowledges: a collision), application reset
//! and set primary address. Faults: a `silent` meter answers nothing, a
//! meter with `broken` > 0 sends that many answers with a wrong checksum.
//! Several meters on one primary address answer `REQ_UD2` with garbage.
//!
//! [`demo`] is a heat meter (primary 1, two telegrams), a water meter
//! (primary 2), an electricity meter and a cold water meter (both on
//! primary 0, so they are reached by secondary address).

use crate::bus::Secondary;
use crate::frame::{self, Ci, Control, Frame, Parsed, ADDR_NETWORK};
use crate::records::{Id, Ident};
use crate::units::{Manufacturer, Medium};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Notify;
use tokio::task::JoinHandle;

/// One simulated meter.
#[derive(Debug, Clone)]
pub struct Meter {
    pub primary: u8,
    pub ident: Ident,
    pub status: u8,
    pub access: u8,
    /// The records of each telegram; every telegram but the last gets
    /// `1F` (more records follow) at its end.
    pub telegrams: Vec<Vec<u8>>,
    /// Answer nothing.
    pub silent: bool,
    /// Send this many next answers with a wrong checksum.
    pub broken: u32,
    selected: bool,
    next: usize,
    last_fcb: Option<bool>,
}

impl Meter {
    /// A meter of identification `id` (eight digits; anything else is
    /// `00000000`).
    pub fn new(primary: u8, id: &str, manufacturer: u16, version: u8, medium: u8) -> Meter {
        Meter {
            primary,
            ident: Ident {
                id: Id::parse(id).unwrap_or(Id([0; 4])),
                manufacturer: Manufacturer(manufacturer),
                version,
                medium: Medium(medium),
            },
            status: 0,
            access: 0,
            telegrams: Vec::new(),
            silent: false,
            broken: 0,
            selected: false,
            next: 0,
            last_fcb: None,
        }
    }

    /// Add a telegram of `records` (hex, spaces allowed).
    pub fn telegram(mut self, records: &str) -> Meter {
        let bytes = wyrm_core::hex::decode(&records.replace(' ', "")).unwrap_or_default();
        self.telegrams.push(bytes);
        self
    }

    fn reset(&mut self) {
        self.next = 0;
        self.last_fcb = None;
    }

    /// The telegram a REQ_UD2 with `fcb` asks for.
    fn answer(&mut self, fcb: bool) -> Option<Vec<u8>> {
        let n = self.telegrams.len().max(1);
        match self.last_fcb {
            Some(last) if last == fcb => {} // the master did not get it: again
            Some(_) => self.next = (self.next + 1) % n,
            None => self.next = 0,
        }
        self.last_fcb = Some(fcb);
        self.access = self.access.wrapping_add(1);
        let mut data: Vec<u8> = self.ident.id.0.iter().rev().copied().collect();
        data.extend_from_slice(&self.ident.manufacturer.0.to_le_bytes());
        data.extend_from_slice(&[self.ident.version, self.ident.medium.0]);
        data.extend_from_slice(&[self.access, self.status, 0, 0]);
        if let Some(records) = self.telegrams.get(self.next) {
            data.extend_from_slice(records);
        }
        if self.next + 1 < self.telegrams.len() {
            data.push(0x1F);
        }
        let mut bytes = Frame::Long {
            c: Control::RspUd {
                acd: false,
                dfc: false,
            },
            a: self.primary,
            ci: Ci::Long { msb: false },
            data,
        }
        .encode()?;
        if self.broken > 0 {
            self.broken -= 1;
            let at = bytes.len().saturating_sub(2);
            if let Some(cs) = bytes.get_mut(at) {
                *cs = cs.wrapping_add(1);
            }
        }
        Some(bytes)
    }
}

/// The meters of a line and what it served.
#[derive(Debug, Default)]
pub struct Line {
    pub meters: Vec<Meter>,
    /// Requests seen.
    pub requests: u64,
    /// Telegrams asked for (`REQ_UD2`).
    pub reads: u64,
    /// Selections seen.
    pub selections: u64,
    /// The next request is answered by noise without end, until this is taken away.
    pub noise: bool,
}

pub type Shared = Arc<Mutex<Line>>;

/// Two acknowledges: what a master reads when several meters answer.
const COLLISION_ACK: [u8; 2] = [frame::ACK, frame::ACK];
/// Two long frames on top of each other.
const COLLISION_GARBAGE: [u8; 6] = [0x00, 0xFF, 0x7E, 0x13, 0x00, 0x37];

/// The demo meters (see the module docs).
pub fn demo() -> Vec<Meter> {
    vec![
        Meter::new(1, "12345678", 0x2C2D, 0x1B, 0x04)
            .telegram(
                "04 06 39 30 00 00 \
                 04 13 C5 30 00 00 \
                 02 5A 8C 02 \
                 02 5E 9C 01 \
                 02 61 60 09 \
                 04 2B DC 05 00 00 \
                 04 3B 7D 00 00 00 \
                 04 6D 2D 0D 45 3C \
                 44 06 10 27 00 00",
            )
            .telegram(
                "84 10 06 E8 03 00 00 \
                 84 20 06 D0 07 00 00 \
                 0C 78 78 56 34 12 \
                 02 FD 17 00 00 \
                 0F 01 02 03",
            ),
        Meter::new(2, "12345699", 0x4CAE, 0x10, 0x07).telegram(
            "0C 13 65 25 01 00 \
             4C 13 00 00 01 00 \
             42 6C 5E 3B \
             0D FD 0C 03 33 2E 31",
        ),
        Meter::new(0, "87654321", 0x0442, 0x02, 0x02).telegram(
            "04 03 40 E2 01 00 \
             84 10 03 20 A1 07 00 \
             02 FD 48 FD 08 \
             02 FD 59 F0 05 \
             05 2B 00 C8 0F 45",
        ),
        Meter::new(0, "12345611", 0x4CAE, 0x10, 0x16).telegram("0C 13 00 50 00 00"),
    ]
}

/// The answer of the line to one request (`None`: silence).
pub fn answer(line: &mut Line, req: &Frame) -> Option<Vec<u8>> {
    line.requests += 1;
    let (c, a) = match req {
        Frame::Short { c, a } | Frame::Long { c, a, .. } => (*c, *a),
        Frame::Ack => return None,
    };
    // the meters a request to `a` reaches (and that answer at all)
    let reached = |m: &Meter| {
        !m.silent
            && if a == ADDR_NETWORK {
                m.selected
            } else {
                m.primary == a
            }
    };
    match req {
        Frame::Short { .. } if c == Control::SndNke => {
            let mut n = 0;
            for m in line.meters.iter_mut().filter(|m| reached(m)) {
                m.reset();
                if a == ADDR_NETWORK {
                    m.selected = false;
                }
                n += 1;
            }
            acks(n)
        }
        Frame::Short {
            c: Control::ReqUd2 { fcb },
            ..
        } => {
            line.reads += 1;
            let fcb = *fcb;
            let mut targets: Vec<&mut Meter> =
                line.meters.iter_mut().filter(|m| reached(m)).collect();
            match targets.as_mut_slice() {
                [] => None,
                [m] => m.answer(fcb),
                _ => Some(COLLISION_GARBAGE.to_vec()),
            }
        }
        Frame::Long {
            c: Control::SndUd { .. },
            ci,
            data,
            ..
        } => match *ci {
            Ci::Select if a == ADDR_NETWORK => {
                line.selections += 1;
                let mask = Secondary::from_selection(data)?;
                let mut n = 0;
                for m in &mut line.meters {
                    m.selected = mask.matches(&m.ident);
                    if m.selected {
                        m.reset();
                        if !m.silent {
                            n += 1;
                        }
                    }
                }
                acks(n)
            }
            Ci::Reset => {
                let mut n = 0;
                for m in line.meters.iter_mut().filter(|m| reached(m)) {
                    m.reset();
                    n += 1;
                }
                acks(n)
            }
            Ci::Data => {
                let [0x01, 0x7A, to] = data.as_slice() else {
                    return None;
                };
                let mut n = 0;
                for m in line.meters.iter_mut().filter(|m| reached(m)) {
                    m.primary = *to;
                    n += 1;
                }
                acks(n)
            }
            _ => None,
        },
        _ => None,
    }
}

fn acks(n: usize) -> Option<Vec<u8>> {
    match n {
        0 => None,
        1 => Some(vec![frame::ACK]),
        _ => Some(COLLISION_ACK.to_vec()),
    }
}

/// A running simulator.
pub struct Sim {
    addr: SocketAddr,
    line: Shared,
    accept: JoinHandle<()>,
    stopped: Arc<AtomicBool>,
    kick: Arc<Notify>,
}

impl Sim {
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// The meters, to change them while the line runs.
    pub fn line(&self) -> &Shared {
        &self.line
    }

    /// Stop listening and close every connection (the gateway is gone).
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.accept.abort();
        self.kick.notify_waiters();
    }
}

impl Drop for Sim {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Listen on `addr` (`127.0.0.1:0` for a free port) with `meters`.
pub async fn spawn_with(addr: &str, meters: Vec<Meter>) -> std::io::Result<Sim> {
    let listener = TcpListener::bind(addr).await?;
    let local = listener.local_addr()?;
    let line: Shared = Arc::new(Mutex::new(Line {
        meters,
        ..Line::default()
    }));
    let stopped = Arc::new(AtomicBool::new(false));
    let kick = Arc::new(Notify::new());
    let (l, s, k) = (line.clone(), stopped.clone(), kick.clone());
    let accept = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(serve(stream, Pace::NONE, l.clone(), s.clone(), k.clone()));
        }
    });
    Ok(Sim {
        addr: local,
        line,
        accept,
        stopped,
        kick,
    })
}

/// Listen on `addr` with the [`demo`] meters.
pub async fn spawn(addr: &str) -> std::io::Result<Sim> {
    spawn_with(addr, demo()).await
}

/// How fast a serial line is: a request takes its time on it, and so does the answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pace {
    /// Characters of 11 bits at this rate; 0: at once.
    pub baud: u32,
    /// The adapter hands over what came in this time (a USB adapter: 16 ms); zero: each character.
    pub every: Duration,
}

impl Pace {
    pub const NONE: Pace = Pace {
        baud: 0,
        every: Duration::ZERO,
    };

    /// The time of `n` characters.
    fn line(self, n: usize) -> Duration {
        let us = (n as u64 * 11_000_000)
            .checked_div(self.baud.into())
            .unwrap_or(0);
        Duration::from_micros(us)
    }

    /// Send `bytes`, which begin to come now.
    async fn send<S: AsyncWrite + Unpin>(self, to: &mut S, bytes: &[u8]) -> std::io::Result<()> {
        if self.baud == 0 {
            return to.write_all(bytes).await;
        }
        let begun = tokio::time::Instant::now();
        let mut sent = 0;
        while let Some(rest) = bytes.get(sent..).filter(|r| !r.is_empty()) {
            // so many characters come in one turn of the adapter
            let n = (1..rest.len())
                .find(|n| self.line(*n) >= self.every)
                .unwrap_or(rest.len());
            sent += n;
            tokio::time::sleep_until(begun + self.line(sent)).await;
            to.write_all(rest.get(..n).unwrap_or(rest)).await?;
        }
        Ok(())
    }
}

/// A running serial line.
#[cfg(unix)]
pub struct SerialSim {
    path: String,
    line: Shared,
    kick: Arc<Notify>,
    // Held open: the line does not end when the master closes its side.
    _near: serialport::TTYPort,
}

#[cfg(unix)]
impl SerialSim {
    /// The device a master opens. On macOS it takes no baud rate but 0.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The meters, to change them while the line runs.
    pub fn line(&self) -> &Shared {
        &self.line
    }

    /// The adapter is pulled out.
    pub fn stop(&self) {
        self.kick.notify_one();
    }
}

#[cfg(unix)]
impl Drop for SerialSim {
    fn drop(&mut self) {
        self.stop();
    }
}

/// A serial line with `meters`.
#[cfg(unix)]
pub fn spawn_serial(meters: Vec<Meter>, pace: Pace) -> std::io::Result<SerialSim> {
    use serialport::SerialPort;
    let (far, near) = serialport::TTYPort::pair()?;
    let path = near
        .name()
        .ok_or_else(|| std::io::Error::other("the pseudo-terminal has no name"))?;
    let line: Shared = Arc::new(Mutex::new(Line {
        meters,
        ..Line::default()
    }));
    let kick = Arc::new(Notify::new());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let (l, k) = (line.clone(), kick.clone());
    // a thread of its own: a native master waits in the system until the line has its bytes, and
    // may hold a worker meanwhile
    std::thread::Builder::new()
        .name("mbus-line".into())
        .spawn(move || {
            runtime.block_on(async move {
                match tokio_serial::SerialStream::try_from(far) {
                    Ok(far) => serve(far, pace, l, Arc::default(), k).await,
                    Err(e) => tracing::warn!("mbus line: {e}"),
                }
            });
        })?;
    Ok(SerialSim {
        path,
        line,
        kick,
        _near: near,
    })
}

async fn serve<S: AsyncRead + AsyncWrite + Unpin>(
    mut stream: S,
    pace: Pace,
    line: Shared,
    stopped: Arc<AtomicBool>,
    kick: Arc<Notify>,
) {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 512];
    loop {
        if stopped.load(Ordering::SeqCst) {
            return;
        }
        let n = tokio::select! {
            r = stream.read(&mut tmp) => match r {
                Ok(0) | Err(_) => return,
                Ok(n) => n,
            },
            () = kick.notified() => return,
        };
        let noisy = || line.lock().unwrap_or_else(|p| p.into_inner()).noise;
        if noisy() {
            // no start byte of a frame, and many at a time: the line is never empty. It is read
            // meanwhile, since a master waits in the system until its request has left
            let many = [0u8; 4096];
            let (mut rd, mut wr) = tokio::io::split(&mut stream);
            while noisy() && !stopped.load(Ordering::SeqCst) {
                tokio::select! {
                    r = wr.write_all(&many) => if r.is_err() { return },
                    r = rd.read(&mut tmp) => if !matches!(r, Ok(1..)) { return },
                    () = kick.notified() => return,
                }
            }
            buf.clear();
            continue;
        }
        let came = tokio::time::Instant::now();
        buf.extend_from_slice(tmp.get(..n).unwrap_or_default());
        loop {
            match frame::parse(&buf) {
                Parsed::Frame(f, used) => {
                    buf.drain(..used.min(buf.len()));
                    let reply = {
                        let mut l = line.lock().unwrap_or_else(|p| p.into_inner());
                        answer(&mut l, &f)
                    };
                    if let Some(bytes) = reply {
                        // a pseudo-terminal has the request at once, a meter after its last
                        // character
                        tokio::time::sleep_until(came + pace.line(used)).await;
                        if pace.send(&mut stream, &bytes).await.is_err() {
                            return;
                        }
                    }
                }
                Parsed::Bad(_, used) => {
                    buf.drain(..used.min(buf.len()));
                }
                Parsed::Need(_) => break,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::parse_telegram;

    #[test]
    fn telegrams_and_fcb() {
        let mut line = Line {
            meters: demo(),
            ..Line::default()
        };
        assert_eq!(
            answer(&mut line, &Frame::short(Control::SndNke, 1)),
            Some(vec![frame::ACK])
        );
        let read = |line: &mut Line, fcb: bool| {
            let bytes = answer(line, &Frame::short(Control::ReqUd2 { fcb }, 1)).unwrap();
            let Parsed::Frame(Frame::Long { a, ci, data, .. }, _) = frame::parse(&bytes) else {
                panic!()
            };
            parse_telegram(a, ci, data).unwrap()
        };
        let t1 = read(&mut line, true);
        assert!(t1.more);
        assert_eq!(read(&mut line, true).records, t1.records, "same FCB: again");
        let t2 = read(&mut line, false);
        assert!(!t2.more);
        // two meters on primary 0
        assert_eq!(
            answer(&mut line, &Frame::short(Control::ReqUd2 { fcb: false }, 0)),
            Some(COLLISION_GARBAGE.to_vec())
        );
        // a wildcard selection two meters match
        let sel = |s: &str| Frame::Long {
            c: Control::SndUd { fcb: false },
            a: ADDR_NETWORK,
            ci: Ci::Select,
            data: Secondary::parse(s).unwrap().selection(),
        };
        assert_eq!(
            answer(&mut line, &sel("123456FF")),
            Some(COLLISION_ACK.to_vec())
        );
        assert_eq!(answer(&mut line, &sel("87654321")), Some(vec![frame::ACK]));
        assert_eq!(answer(&mut line, &sel("99999999")), None);
    }
}
