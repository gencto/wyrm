//! The serial port of one connection of a driver component (ADR 0086, step 4). The connection has
//! a thread of its own, which reads the device itself: no task of tokio stands between, and what
//! nobody reads yet waits in the kernel, as for a native driver.
//!
//! The settings, the echo and the turn of an RS-485 line are those of an app's port ([`super`]).
//! Nothing here waits by itself: [`DirectPort::take`] says how long to wait, and the waits of a
//! write go through the caller's [`Pause`], so a cut ends them.

use super::*;
use std::io::Read;
use std::os::fd::AsRawFd;

/// Waits for the time given; `false`: the call is over, and the operation ends.
pub type Pause<'a> = &'a mut dyn FnMut(Duration) -> bool;

/// A port that somebody has open is tried again for this long. After an edit the connection before
/// closes its port on a thread of its own, at about the time when the next one opens it.
const BUSY_WAIT: Duration = Duration::from_secs(2);
const BUSY_STEP: Duration = Duration::from_millis(25);
/// One wait for room in the driver of the device; between two of them the caller is asked.
const PUT_STEP: Duration = Duration::from_millis(50);
/// And after one that found none: a device may call itself ready and take nothing.
const FULL_STEP: Duration = Duration::from_millis(2);

/// What a read of the port has now.
#[derive(Debug, PartialEq, Eq)]
pub enum Take {
    Bytes(Vec<u8>),
    /// Nothing for the caller yet. Wait for the device, at most for `at_most`.
    Wait {
        /// A frame has begun, and the line is not silent yet.
        begun: bool,
        at_most: Option<Duration>,
    },
}

pub struct DirectPort {
    tty: TTYPort,
    settings: SerialSettings,
    /// The device has `settings`: not so after a change that failed half way.
    known: bool,
    rx: Rx,
    /// When our last byte left the line.
    sent: Option<Instant>,
}

impl DirectPort {
    /// Open the device `path`, which a person granted. The error has the path and the system's
    /// reason: it is for the log of the broker, and [`refusal`] for the component.
    pub fn open(
        opener: &SerialOpener,
        path: &str,
        s: &SerialSettings,
        pause: Pause<'_>,
    ) -> Result<Self, AppError> {
        check_settings(s)?;
        let begun = Instant::now();
        let mut tty = loop {
            match opener.open(path, s) {
                Err(e) if e.status == Status::Busy && begun.elapsed() < BUSY_WAIT => {
                    if !pause(BUSY_STEP) {
                        return Err(e);
                    }
                }
                other => break other?,
            }
        };
        if let Some(level) = s.rs485.and_then(|r| r.rts_when_sending) {
            // the line listens from the start
            tty.set_rts(!level)?;
        }
        let port = Self {
            tty,
            settings: *s,
            known: true,
            rx: Rx::default(),
            sent: None,
        };
        // a write to a blocking descriptor waits until the driver has all of it, past any time
        let fd = port.fd();
        rustix::fs::fcntl_getfl(fd)
            .and_then(|had| rustix::fs::fcntl_setfl(fd, had | rustix::fs::OFlags::NONBLOCK))
            .map_err(|e| err(Status::InternalError, format!("{path}: {e}")))?;
        Ok(port)
    }

    /// Readable when something came, or when the device is gone.
    #[allow(
        unsafe_code,
        reason = "serialport gives its descriptor as a number only (docs/rust-rules.md, section 2)"
    )]
    pub fn fd(&self) -> BorrowedFd<'_> {
        // SAFETY: `tty` owns the descriptor, and the borrow of `self` keeps it open.
        unsafe { BorrowedFd::borrow_raw(self.tty.as_raw_fd()) }
    }

    /// Something is here that the descriptor does not show.
    pub fn holds(&self) -> bool {
        self.rx.something()
    }

    /// Take in what the device has, until `most` bytes are here.
    fn pump(&mut self, most: usize) {
        let mut chunk = [0u8; 1024];
        if let Err(e) = SerialPort::set_timeout(&mut self.tty, Duration::ZERO) {
            return self.rx.fail(serial_error("serial read", &e));
        }
        while self.rx.error.is_none() {
            let room = most.saturating_sub(self.rx.buf.len() + self.rx.came);
            let Some(part) = chunk.get_mut(..room.min(1024)).filter(|p| !p.is_empty()) else {
                return;
            };
            let asked = part.len();
            match self.tty.read(part) {
                Ok(0) => {
                    let e = err(Status::Disconnected, "the serial port is gone");
                    self.rx.fail(e);
                }
                Ok(n) => {
                    self.rx
                        .take_in(chunk.get(..n).unwrap_or_default(), Instant::now());
                    if n < asked {
                        return;
                    }
                }
                Err(e) if timed_out(&e) || e.kind() == std::io::ErrorKind::Interrupted => return,
                Err(e) => {
                    let e = err(Status::Disconnected, format!("serial read: {e}"));
                    self.rx.fail(e);
                }
            }
        }
    }

    /// What came: at most `max` bytes, as soon as something is there, or with `gap_us` once the
    /// line was silent for that long.
    pub fn take(&mut self, max: u32, gap_us: u32) -> Result<Take, AppError> {
        if gap_us > MAX_LINE_US {
            return Err(invalid(format!("gap_us: at most {MAX_LINE_US}")));
        }
        let max = usize::try_from(max).map_or(MAX_SERIAL_BYTES, |m| m.clamp(1, MAX_SERIAL_BYTES));
        let gap = Duration::from_micros(gap_us.into());
        // an echo is held until all of it came: it may be longer than what the caller asks for
        let most = match self.rx.echo.is_empty() {
            true => max,
            false => MAX_SERIAL_BYTES,
        };
        self.pump(most);
        // the rest of an echo comes at once; without it this was an answer that begins the same
        if let Some(round) = self.rx.part() {
            let left = self.left(ECHO_WAIT);
            if left.is_zero() {
                self.rx.rest_missing(Some(round));
            } else if self.rx.buf.is_empty() {
                return Ok(Take::Wait {
                    begun: false,
                    at_most: Some(left),
                });
            }
        }
        if self.rx.buf.is_empty() {
            return match &self.rx.error {
                Some(e) => Err(e.clone()),
                None => Ok(Take::Wait {
                    begun: false,
                    at_most: None,
                }),
            };
        }
        let left = self.left(gap);
        if left.is_zero() || self.rx.buf.len() >= max || self.rx.error.is_some() {
            let n = max.min(self.rx.buf.len());
            return Ok(Take::Bytes(self.rx.buf.drain(..n).collect()));
        }
        Ok(Take::Wait {
            begun: true,
            at_most: Some(left),
        })
    }

    /// What is left of `d` since the last byte came.
    fn left(&self, d: Duration) -> Duration {
        self.rx
            .last
            .map_or(Duration::ZERO, |t| d.saturating_sub(t.elapsed()))
    }

    /// Returns when the last character has left the line and the line listens again, also when it
    /// failed.
    pub fn write(&mut self, data: &[u8], end: Instant, pause: Pause<'_>) -> Result<(), AppError> {
        if data.len() > MAX_SERIAL_BYTES {
            return Err(invalid(format!(
                "a write: at most {MAX_SERIAL_BYTES} bytes at a time"
            )));
        }
        let quiet = Duration::from_micros(self.settings.quiet_us.into());
        loop {
            self.pump(MAX_SERIAL_BYTES);
            if let Some(e) = &self.rx.error {
                return Err(e.clone());
            }
            // an earlier write's echo is over when the line is silent again
            let since = self.rx.last.max(self.sent);
            let left = since.map_or(Duration::ZERO, |t| quiet.saturating_sub(t.elapsed()));
            if left.is_zero() {
                break;
            }
            if Instant::now() + left > end {
                return Err(err(Status::Timeout, "serial write: the line is not silent"));
            }
            if !pause(left) {
                return Err(over());
            }
        }
        self.rx.no_echo();
        if self.settings.rs485.is_some_and(|x| x.echo) {
            self.rx.expect(data);
        }
        let settings = self.settings;
        let sent = send_on(&mut Sending { port: self, pause }, &settings, data, end);
        self.sent = Some(Instant::now());
        sent
    }

    pub fn configure(&mut self, s: &SerialSettings) -> Result<(), AppError> {
        check_settings(s)?;
        let known = std::mem::replace(&mut self.known, false);
        set_all(&mut self.tty, known.then_some(self.settings), s)?;
        self.settings = *s;
        self.known = true;
        Ok(())
    }

    pub fn clear(&mut self, input: bool, output: bool) -> Result<(), AppError> {
        clear_device(&mut self.tty, input, output)?;
        if input {
            self.rx.no_echo();
            self.rx.buf.clear();
        }
        Ok(())
    }

    pub fn set_lines(&mut self, rts: Option<bool>, dtr: Option<bool>) -> Result<(), AppError> {
        set_lines(&mut self.tty, rts, dtr)
    }

    pub fn lines(&mut self) -> Result<ModemLines, AppError> {
        lines(&mut self.tty)
    }

    /// The break ends also when the caller leaves.
    pub fn send_break(
        &mut self,
        ms: u32,
        left: Duration,
        pause: Pause<'_>,
    ) -> Result<(), AppError> {
        break_for(&mut self.tty, ms, left, pause)
    }
}

/// What the component is told of a port that did not open: neither the path nor the system's text.
pub fn refusal(s: Status) -> AppError {
    err(s, why_not_open(s))
}

/// A port while it sends: input is taken in during the waits, or the echo of a long write would not
/// fit the kernel's buffer.
struct Sending<'a, 'b> {
    port: &'a mut DirectPort,
    pause: Pause<'b>,
}

/// Give all of `data` to `write`. After each time that it took nothing `rest` waits; its `false`
/// ends the write.
pub(super) fn put_all<L>(
    line: &mut L,
    data: &[u8],
    end: Instant,
    write: impl Fn(&mut L, &[u8], Duration) -> std::io::Result<usize>,
    rest: impl Fn(&mut L) -> bool,
) -> Result<(), AppError> {
    let mut todo = data;
    while !todo.is_empty() {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(err(Status::Timeout, "serial write: timeout"));
        }
        let took = match write(line, todo, left.min(PUT_STEP)) {
            Ok(n) => n,
            Err(e) if timed_out(&e) || e.kind() == std::io::ErrorKind::Interrupted => 0,
            Err(e) => return Err(err(Status::Disconnected, format!("serial write: {e}"))),
        };
        todo = todo.get(took..).unwrap_or_default();
        if took == 0 && !rest(line) {
            return Err(over());
        }
    }
    Ok(())
}

impl Line for Sending<'_, '_> {
    fn set_rts(&mut self, level: bool) -> Result<(), AppError> {
        self.port.tty.set_rts(level)
    }

    fn put(&mut self, data: &[u8], end: Instant) -> Result<(), AppError> {
        let write = |s: &mut Self, part: &[u8], wait: Duration| {
            SerialPort::set_timeout(&mut s.port.tty, wait)?;
            s.port.tty.write(part)
        };
        put_all(self, data, end, write, |s| s.rest(FULL_STEP))
    }

    fn waiting(&self) -> usize {
        Line::waiting(&self.port.tty)
    }

    fn give_up(&mut self) {
        self.port.tty.give_up();
    }

    fn rest(&mut self, d: Duration) -> bool {
        let go = (self.pause)(d);
        self.port.pump(MAX_SERIAL_BYTES);
        go
    }
}
