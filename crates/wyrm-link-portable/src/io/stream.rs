//! The TCP connections of one connection of a driver component (ADR 0086, step 5): which address
//! may be dialled, and the socket itself.
//!
//! The socket never blocks. What waits here does so in steps of [`STEP`] and asks the caller's
//! [`Pause`] between two of them, so the end of a call is seen while a name is resolved, while a
//! connection opens and while a peer takes nothing. A read does not wait: the caller polls
//! [`DirectStream::fd`]. The host keeps no bytes: what nobody reads yet waits in the kernel.

use super::direct::Pause;
use super::*;
use crate::services::{resolve_until, Found, MAX_RECV, MAX_SEND};
use rustix::event::{poll, PollFd, PollFlags, Timespec};
use socket2::{Domain, Protocol, Socket, Type};
use std::io::{ErrorKind, Read};
use std::sync::mpsc::RecvTimeoutError;

/// One wait; between two of them the caller is asked whether the call goes on.
const STEP: Duration = Duration::from_millis(50);

fn cut() -> AppError {
    err(Status::Timeout, "the call is over")
}

impl IoTable {
    /// The addresses of `host` that this connection may dial on `port`: exactly these are dialled,
    /// and the name is not asked for again. A name that nobody granted is not looked up at all.
    pub fn tcp_addresses(
        &self,
        host: &str,
        port: u16,
        end: Instant,
        pause: Pause<'_>,
    ) -> Result<Vec<SocketAddr>, AppError> {
        let no = || {
            err(
                Status::PermissionDenied,
                format!("{host}:{port} is not in the link's net list"),
            )
        };
        let mut typed = self
            .setup
            .peers
            .iter()
            .filter(|p| p.over == Over::Tcp && p.port == port);
        if let Ok(ip) = host.parse::<IpAddr>() {
            let ip = ip.to_canonical();
            let granted = self.setup.policy.allows(ip, port) || typed.any(|p| p.ip() == Some(ip));
            return match granted {
                true => Ok(vec![SocketAddr::new(ip, port)]),
                false => Err(no()),
            };
        }
        let listed = self.setup.policy.tcp_name(host, port);
        let name = name_of(host);
        let typed = typed.any(|p| matches!(&p.host, PeerHost::Name(n) if *n == name));
        if !(listed || typed) {
            return Err(no());
        }
        let held = self.lookup()?;
        let found = resolve_until(host, port, end, held, |rx, left| answer(rx, left, pause))?;
        self.admit_tcp(host, port, listed, typed, found.into_iter().map(|a| a.ip()))
    }

    /// Of the addresses that DNS gave for a granted name, those that may be dialled. The rule is
    /// the one of datagrams ([`Self::admit`]): public ones for an entry of the `net` list, private
    /// ones too for a name that a person typed as the address of a device, and those that an
    /// address entry covers anyway. A special address needs its entry.
    pub(super) fn admit_tcp(
        &self,
        host: &str,
        port: u16,
        listed: bool,
        typed: bool,
        found: impl Iterator<Item = IpAddr>,
    ) -> Result<Vec<SocketAddr>, AppError> {
        let mut out = Vec::new();
        for ip in found.map(|ip| ip.to_canonical()).take(MAX_ANSWERS) {
            let ok = (listed && NetPolicy::public(ip))
                || (typed && NetPolicy::ordinary(ip))
                || self.setup.policy.allows(ip, port);
            let to = SocketAddr::new(ip, port);
            if ok && !out.contains(&to) {
                out.push(to);
            }
        }
        if out.is_empty() {
            let why = match typed {
                true => "is a special address (loopback, link-local, …)",
                false => "has no public address",
            };
            return Err(err(
                Status::PermissionDenied,
                format!("{host} {why}, and no entry of the net list names its address"),
            ));
        }
        Ok(out)
    }
}

/// The answer of a resolver within `left`; `None`: the call is over.
pub(super) fn answer(
    rx: &mpsc::Receiver<Found>,
    left: Duration,
    pause: Pause<'_>,
) -> Option<Result<Found, RecvTimeoutError>> {
    let end = Instant::now() + left;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left.min(STEP)) {
            Err(RecvTimeoutError::Timeout) if !left.is_zero() => {
                if !pause(Duration::ZERO) {
                    return None;
                }
            }
            other => return Some(other),
        }
    }
}

/// Wait until `s` takes bytes, or has failed.
fn writable(s: impl AsFd, end: Instant, what: &str, pause: Pause<'_>) -> Result<(), AppError> {
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(err(Status::Timeout, format!("{what}: timeout")));
        }
        let mut set = [PollFd::new(&s, PollFlags::OUT)];
        let timeout = Timespec::try_from(left.min(STEP)).ok();
        match poll(&mut set, timeout.as_ref()) {
            Ok(0) | Err(rustix::io::Errno::INTR) => {}
            Ok(_) => return Ok(()),
            Err(e) => return Err(err(Status::InternalError, format!("{what}: {e}"))),
        }
        if !pause(Duration::ZERO) {
            return Err(cut());
        }
    }
}

fn dial_error(to: SocketAddr, e: &std::io::Error) -> AppError {
    let status = match timed_out(e) {
        true => Status::Timeout,
        false => Status::Disconnected,
    };
    err(status, format!("connect {to}: {e}"))
}

/// An open connection. Dropping it closes it.
#[derive(Debug)]
pub struct DirectStream {
    pub(super) s: TcpStream,
    /// A send ended half way: nobody knows which of its bytes went out.
    broken: bool,
}

impl DirectStream {
    /// Connect to the first of `all` that answers, before `end`. `all` comes from
    /// [`IoTable::tcp_addresses`]. The time that is left is shared by the addresses that are left,
    /// so a silent one does not take it all.
    pub fn connect(all: &[SocketAddr], end: Instant, pause: Pause<'_>) -> Result<Self, AppError> {
        let mut last = err(Status::Disconnected, "connect: no address");
        for (to, left) in all.iter().zip((1..=all.len()).rev()) {
            let now = Instant::now();
            let share = end.saturating_duration_since(now) / u32::try_from(left).unwrap_or(1);
            match Self::dial(*to, now + share, pause) {
                Ok(s) => return Ok(s),
                Err(e) => last = e,
            }
            if Instant::now() >= end || !pause(Duration::ZERO) {
                break;
            }
        }
        Err(last)
    }

    fn dial(to: SocketAddr, end: Instant, pause: Pause<'_>) -> Result<Self, AppError> {
        let failed = |e: std::io::Error| dial_error(to, &e);
        let s = Socket::new(Domain::for_address(to), Type::STREAM, Some(Protocol::TCP))
            .map_err(failed)?;
        s.set_nonblocking(true).map_err(failed)?;
        match s.connect(&to.into()) {
            Ok(()) => {}
            Err(e)
                if e.raw_os_error() == Some(rustix::io::Errno::INPROGRESS.raw_os_error())
                    || matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) =>
            {
                writable(&s, end, &format!("connect {to}"), pause)?;
                if let Some(e) = s.take_error().map_err(failed)? {
                    return Err(failed(e));
                }
            }
            Err(e) => return Err(failed(e)),
        }
        // requests are short, and each waits for its answer
        s.set_tcp_nodelay(true).map_err(failed)?;
        Ok(Self {
            s: s.into(),
            broken: false,
        })
    }

    /// Readable when something came, when the peer closed, and when the connection failed.
    pub fn fd(&self) -> BorrowedFd<'_> {
        self.s.as_fd()
    }

    /// Returns when the system has taken all of `data`. After an error no more is sent: a part may
    /// have gone out.
    pub fn send(&mut self, data: &[u8], end: Instant, pause: Pause<'_>) -> Result<(), AppError> {
        if data.len() > MAX_SEND {
            return Err(invalid(format!("send: at most {MAX_SEND} bytes at a time")));
        }
        if self.broken {
            return Err(err(Status::Disconnected, "send: an earlier one failed"));
        }
        self.broken = true;
        let mut todo = data;
        while !todo.is_empty() {
            match self.s.write(todo) {
                Ok(0) => return Err(err(Status::Disconnected, "send: connection closed")),
                Ok(n) => todo = todo.get(n..).unwrap_or_default(),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    writable(&self.s, end, "send", &mut *pause)?;
                }
                Err(e) => return Err(err(Status::Disconnected, format!("send: {e}"))),
            }
        }
        self.broken = false;
        Ok(())
    }

    /// What is there, at most `max` bytes and at most [`MAX_RECV`]. Empty: the peer closed.
    /// `None`: nothing yet.
    pub fn recv(&mut self, max: u32) -> Result<Option<Vec<u8>>, AppError> {
        // none asked for would read as the end
        let max = usize::try_from(max.clamp(1, MAX_RECV)).unwrap_or(1);
        let mut buf = [0; 4096];
        let mut long = Vec::new();
        let into = match buf.get_mut(..max) {
            Some(short) => short,
            None => {
                long.resize(max, 0);
                &mut long
            }
        };
        loop {
            return match self.s.read(into) {
                Ok(n) => Ok(Some(into.get(..n).unwrap_or_default().to_vec())),
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) if e.kind() == ErrorKind::WouldBlock => Ok(None),
                Err(e) => Err(err(Status::Disconnected, format!("receive: {e}"))),
            };
        }
    }
}
