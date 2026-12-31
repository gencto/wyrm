//! World `wyrm:driver/framework-driver@0.1.0` (ADR 0086): a driver of the framework. The caller
//! (`links/wasm`) is the framework's side; this is the instance, its imports and its time.
//!
//! # Time
//! An operation of a driver may wait for minutes, so one call has two bounds:
//! - the guest computes at most [`Limits::time`] between two calls of the host: fuel and the
//!   epoch deadline are set again when a host function returns;
//! - the call ends at its [`Op::end`]. From then on, and from [`Signal::cut`] on, each wait
//!   returns at once with `cut`, and the guest has [`Limits::time`] in all to return, whatever it
//!   calls. A pure call (`describe`, `check`, `convert`) is cut from its start: it ends within
//!   [`Limits::time`].
//!
//! # Signals
//! [`Signal`] is the way into a call that runs. `cut` and `asked` name the call by its number, so
//! one that comes late says nothing to the next call.

use super::*;
use std::os::fd::BorrowedFd;
use std::sync::Condvar;
use wasmtime::StoreContextMut;
use wyrm_core::Status;
use wyrm_link_api::io::{
    Datagram, Flow, ModemLines, Parity, PortId, Rs485, SerialSettings, SockId, UdpOptions,
};
use wyrm_link_api::{AppError, ConnId, Level};

mod wake;
use wake::Wake;

mod framework_world {
    wasmtime::component::bindgen!({ path: "wit/driver", world: "wyrm:driver/framework-driver" });
}
use framework_world::wyrm::io::poll::Ready;
use framework_world::wyrm::io::{serial, udp};

/// Most bytes that one call may give the host, and the arguments of one import: the longest
/// answer of the world (`wyrm_driver_api::wire::MAX_REPLY`) and its frame.
pub const MAX_ANSWER: usize = (4 << 20) + (64 << 10);
/// Random bytes of one `random.bytes`.
pub const MAX_RANDOM: u32 = 1024;
/// Handles of one `poll.wait`.
const MAX_WAIT_HANDLES: usize = 64;
/// Log lines of one call; the rest are counted.
const MAX_LOGS: u32 = 32;
/// Longest log line, bytes.
const MAX_LOG: usize = 1024;

/// What an instance gets from the broker beside clocks and waits.
pub trait DriverHost: Send + Sync {
    fn log(&self, level: Level, msg: &str);
    /// `false`: the system gave none.
    fn random(&self, out: &mut [u8]) -> bool;
}

/// The longest that one `udp.send` waits for room, and one `udp.resolve` for the name: neither
/// sees that its call was cut.
const SEND_WAIT: Duration = Duration::from_secs(1);
const RESOLVE_WAIT: Duration = Duration::from_secs(10);

/// Longest DNS name.
const MAX_HOST: usize = 253;

/// Waits for the time given on the line's behalf; `false`: the call is over.
pub type Pause<'a> = &'a mut dyn FnMut(Duration) -> bool;

/// What a serial port has for a read.
#[derive(Debug, PartialEq, Eq)]
pub enum SerialGot {
    Bytes(Vec<u8>),
    /// Ask again when the port is readable, at the latest after `at_most`.
    Wait {
        /// A frame has begun, and the line is not silent yet.
        begun: bool,
        at_most: Option<Duration>,
    },
}

/// The sockets and the serial port of one open connection, with the grants they have. Each function
/// checks its grant. None waits by itself but `udp_send` and `udp_resolve`, at most the time they
/// are given; those that take a [`Pause`] wait through it, or ask it often while they wait.
pub trait DriverIo: Send {
    /// Connect before `end`, the lookup of a name included.
    fn tcp_connect(
        &mut self,
        host: &str,
        port: u16,
        end: Instant,
        pause: Pause<'_>,
    ) -> Result<ConnId, AppError>;
    /// Returns when the system has taken all of `data`, before `end`.
    fn tcp_send(
        &mut self,
        c: ConnId,
        data: &[u8],
        end: Instant,
        pause: Pause<'_>,
    ) -> Result<(), AppError>;
    /// What is there; empty: the peer closed; `None`: nothing yet.
    fn tcp_recv(&mut self, c: ConnId, max: u32) -> Result<Option<Vec<u8>>, AppError>;
    fn tcp_close(&mut self, c: ConnId);
    fn udp_bind(&mut self, o: &UdpOptions) -> Result<SockId, AppError>;
    fn udp_local_addr(&mut self, s: SockId) -> Result<(IpAddr, u16), AppError>;
    fn udp_route(&mut self, addr: IpAddr) -> Result<IpAddr, AppError>;
    fn udp_resolve(&mut self, host: &str, wait: Duration) -> Result<Vec<IpAddr>, AppError>;
    fn udp_send(
        &mut self,
        s: SockId,
        to: SocketAddr,
        data: &[u8],
        wait: Duration,
    ) -> Result<(), AppError>;
    fn udp_recv(&mut self, s: SockId, max: u32) -> Result<Option<Datagram>, AppError>;
    fn udp_join(&mut self, s: SockId, group: IpAddr, local: Option<IpAddr>)
        -> Result<(), AppError>;
    fn udp_leave(
        &mut self,
        s: SockId,
        group: IpAddr,
        local: Option<IpAddr>,
    ) -> Result<(), AppError>;
    fn udp_multicast(&mut self, s: SockId, ttl: u8, loopback: bool) -> Result<(), AppError>;
    fn udp_close(&mut self, s: SockId);
    /// The granted ports.
    fn serial_names(&self) -> Vec<String>;
    fn serial_open(
        &mut self,
        name: &str,
        s: &SerialSettings,
        pause: Pause<'_>,
    ) -> Result<PortId, AppError>;
    fn serial_configure(&mut self, p: PortId, s: &SerialSettings) -> Result<(), AppError>;
    /// Returns when the last character has left the line, before `end`.
    fn serial_write(
        &mut self,
        p: PortId,
        data: &[u8],
        end: Instant,
        pause: Pause<'_>,
    ) -> Result<(), AppError>;
    fn serial_take(&mut self, p: PortId, max: u32, gap_us: u32) -> Result<SerialGot, AppError>;
    fn serial_clear(&mut self, p: PortId, input: bool, output: bool) -> Result<(), AppError>;
    fn serial_set_lines(
        &mut self,
        p: PortId,
        rts: Option<bool>,
        dtr: Option<bool>,
    ) -> Result<(), AppError>;
    fn serial_lines(&mut self, p: PortId) -> Result<ModemLines, AppError>;
    fn serial_break(
        &mut self,
        p: PortId,
        ms: u32,
        left: Duration,
        pause: Pause<'_>,
    ) -> Result<(), AppError>;
    fn serial_close(&mut self, p: PortId);
    /// What tells that something came for `handle`; `None`: no such handle.
    fn fd(&self, handle: u32) -> Option<BorrowedFd<'_>>;
    /// Something is here for `handle` that its descriptor does not show.
    fn holds(&self, handle: u32) -> bool;
}

#[derive(Default)]
struct Raised {
    cut: u64,
    asked: u64,
    /// Wakes a wait for sockets, once there was one.
    wake: Option<Arc<Wake>>,
    waits: u64,
}

/// Raises `cut` and `asked` for the call that runs, from any thread.
#[derive(Clone, Default)]
pub struct Signal(Arc<(Mutex<Raised>, Condvar)>);

impl Signal {
    fn raise(&self, f: impl FnOnce(&mut Raised)) {
        let wake = {
            let mut r = self.lock();
            f(&mut r);
            r.wake.clone()
        };
        self.0 .1.notify_all();
        if let Some(w) = wake {
            w.wake();
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Raised> {
        self.0 .0.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// End every call up to number `seq`.
    pub fn cut(&self, seq: u64) {
        self.raise(|r| r.cut = r.cut.max(seq));
    }

    /// The host has a request: an `idle` up to number `seq` returns.
    pub fn ask(&self, seq: u64) {
        self.raise(|r| r.asked = r.asked.max(seq));
    }

    /// Call number `seq` was asked to return.
    pub fn is_asked(&self, seq: u64) -> bool {
        self.lock().asked >= seq
    }

    /// Sleep for `d`, or until call `op` is over: then `false`.
    fn pause(&self, op: &Op, d: Duration) -> bool {
        let mut now = Instant::now();
        let until = now.checked_add(d).map_or(op.end, |t| t.min(op.end));
        let mut r = self.lock();
        loop {
            if op.is_cut(&r, now) {
                return false;
            }
            if now >= until {
                return true;
            }
            let left = until.saturating_duration_since(now);
            r = match self.0 .1.wait_timeout(r, left) {
                Ok((r, _)) => r,
                Err(p) => p.into_inner().0,
            };
            now = Instant::now();
        }
    }

    /// Calls of `poll.wait` so far.
    pub fn waits(&self) -> u64 {
        self.lock().waits
    }
}

/// All the time that a component has to close its connection: a message or two to a device that
/// keeps a place for it. It may send in this time, and what still runs after it is ended.
pub const CLOSE: Duration = Duration::from_millis(250);

/// What a call is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// `describe`: the clocks stand and random bytes are 0.
    Describe,
    Usual,
    /// `close`: the time of the guest itself ends with the call.
    Close,
}

/// One call: its number, which grows from call to call, and when it ends.
#[derive(Debug, Clone, Copy)]
pub struct Op {
    pub seq: u64,
    pub end: Instant,
    /// `asked` ends its waits.
    pub idle: bool,
}

impl Op {
    /// A call that may not wait: `describe`, `check`, `convert`.
    fn pure() -> Self {
        Self {
            seq: 0,
            end: Instant::now(),
            idle: false,
        }
    }

    /// `ms` from now, and never after the call.
    fn within(&self, ms: u32) -> Instant {
        (Instant::now() + Duration::from_millis(ms.into())).min(self.end)
    }

    fn is_cut(&self, r: &Raised, now: Instant) -> bool {
        // number 0 is a pure call, cut from its start
        r.cut >= self.seq || now >= self.end
    }
}

/// The driver's part of a store.
pub(crate) struct DriverCtx {
    host: Arc<dyn DriverHost>,
    signal: Signal,
    limits: Limits,
    op: Op,
    /// When the call was first seen to be cut; a pure call is from its start.
    cut_at: Option<Instant>,
    logs: u32,
    start: Instant,
    /// Until the first call that is not `describe` the clocks stand at 0 and random bytes are 0.
    /// What the component says of itself is then the same in each instance: the params that a
    /// person was told of at the install are those of the link that runs.
    fixed: bool,
    /// The call is a `close`: nothing of it goes on after its end.
    closing: bool,
    /// The sockets of the open connection.
    io: Option<Box<dyn DriverIo>>,
}

impl DriverCtx {
    fn begin(&mut self, op: Op, kind: Kind) {
        self.fixed &= kind == Kind::Describe;
        self.closing = kind == Kind::Close;
        self.op = op;
        self.cut_at = (op.seq == 0).then(Instant::now);
        self.logs = 0;
    }

    fn is_cut(&self, r: &Raised, now: Instant) -> bool {
        self.op.is_cut(r, now)
    }

    /// `poll.wait`: sleep until `timeout`, a flag, or the end of the call.
    fn wait(&mut self, timeout: Duration) -> Ready {
        let mut now = Instant::now();
        let until = now
            .checked_add(timeout)
            .map_or(self.op.end, |t| t.min(self.op.end));
        let mut r = self.signal.lock();
        r.waits += 1;
        loop {
            let cut = self.is_cut(&r, now);
            let asked = self.op.idle && r.asked >= self.op.seq;
            if cut || asked || now >= until {
                return Ready {
                    handles: Vec::new(),
                    asked,
                    cut,
                };
            }
            let left = until.saturating_duration_since(now);
            r = match self.signal.0 .1.wait_timeout(r, left) {
                Ok((r, _)) => r,
                Err(p) => p.into_inner().0,
            };
            now = Instant::now();
        }
    }

    /// `poll.wait` with handles: as [`Self::wait`], and until something came for one of them. A
    /// handle that is not open is ready: the call that uses it has the error.
    fn wait_for(&mut self, handles: &[u32], timeout: Duration) -> Ready {
        let held = |h: &u32| self.io.as_deref().is_some_and(|io| io.holds(*h));
        let held = handles.iter().copied().filter(held).collect();
        self.wait_more(handles, held, timeout)
    }

    /// [`Self::wait_for`] when `held`, some of `handles`, are ready already.
    fn wait_more(&mut self, handles: &[u32], held: Vec<u32>, timeout: Duration) -> Ready {
        let mut now = Instant::now();
        let until = now
            .checked_add(timeout)
            .map_or(self.op.end, |t| t.min(self.op.end));
        let wake = {
            let mut r = self.signal.lock();
            r.waits += 1;
            r.wake.get_or_insert_with(|| Arc::new(Wake::new())).clone()
        };
        let io = self.io.as_deref();
        let fds: Vec<_> = handles
            .iter()
            .map(|h| (*h, io.and_then(|io| io.fd(*h))))
            .collect();
        let mut there = held;
        there.extend(fds.iter().filter(|f| f.1.is_none()).map(|f| f.0));
        loop {
            // A flag that comes up from here on wakes `wake`, so it is not slept through.
            let (cut, asked) = {
                let r = self.signal.lock();
                (self.is_cut(&r, now), self.op.idle && r.asked >= self.op.seq)
            };
            let mut handles = there.clone();
            if !cut && handles.is_empty() {
                let left = match asked {
                    true => Duration::ZERO,
                    false => until.saturating_duration_since(now),
                };
                handles = wake.wait(&fds, left);
            }
            now = Instant::now();
            if cut || asked || !handles.is_empty() || now >= until {
                return Ready {
                    handles,
                    asked,
                    cut,
                };
            }
        }
    }

    /// The sockets, for one call that begins now and the time it has: none in a pure call, after a
    /// cut, or without an open connection.
    fn io(&mut self) -> Result<(&mut dyn DriverIo, Duration), AppError> {
        let now = Instant::now();
        if self.is_cut(&self.signal.lock(), now) {
            return Err(AppError::new(Status::Timeout, "the call is over"));
        }
        let left = self.op.end.saturating_duration_since(now);
        match self.io.as_deref_mut() {
            Some(io) => Ok((io, left)),
            None => Err(AppError::new(Status::Disconnected, "not open")),
        }
    }

    /// `udp.recv`. It waits as `poll.wait` does, so a cut ends it.
    fn recv(&mut self, s: SockId, max: u32, ms: u32) -> Result<Option<Datagram>, AppError> {
        let end = Instant::now() + Duration::from_millis(ms.into());
        loop {
            if let Some(d) = self.io()?.0.udp_recv(s, max)? {
                return Ok(Some(d));
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            let r = self.wait_for(&[s.0], left);
            if r.asked || r.cut {
                return Ok(None);
            }
        }
    }

    /// The open connection, with what waits for it: a sleep that ends when the call is over.
    fn io_and_pause(
        &mut self,
    ) -> Result<(&mut dyn DriverIo, impl FnMut(Duration) -> bool, Op), AppError> {
        let (signal, op) = (self.signal.clone(), self.op);
        let (io, _) = self.io()?;
        Ok((io, move |d| signal.pause(&op, d), op))
    }

    /// A connection that is closed opens nothing more: it may send, and wait for the answer.
    fn may_open(&self) -> Result<(), AppError> {
        match self.closing {
            false => Ok(()),
            true => Err(AppError::new(
                Status::PermissionDenied,
                "close: nothing is opened any more",
            )),
        }
    }

    /// `tcp.connect`. Its time is never longer than the call's.
    fn tcp_connect(&mut self, host: &str, port: u16, ms: u32) -> Result<ConnId, AppError> {
        if host.len() > MAX_HOST {
            return Err(AppError::new(Status::InvalidParameter, "a host name"));
        }
        self.may_open()?;
        let (io, mut pause, op) = self.io_and_pause()?;
        io.tcp_connect(host, port, op.within(ms), &mut pause)
    }

    /// `tcp.send`. Its time is never longer than the call's.
    fn tcp_send(&mut self, c: ConnId, data: &[u8], ms: u32) -> Result<(), AppError> {
        let (io, mut pause, op) = self.io_and_pause()?;
        io.tcp_send(c, data, op.within(ms), &mut pause)
    }

    /// `tcp.recv`. It waits as `poll.wait` does, so a cut ends it.
    fn tcp_recv(&mut self, c: ConnId, max: u32, ms: u32) -> Result<Vec<u8>, AppError> {
        let end = Instant::now() + Duration::from_millis(ms.into());
        loop {
            if let Some(b) = self.io()?.0.tcp_recv(c, max)? {
                return Ok(b);
            }
            let left = end.saturating_duration_since(Instant::now());
            let over = left.is_zero() || {
                let r = self.wait_for(&[c.0], left);
                r.asked || r.cut
            };
            if over {
                // no bytes would say that the peer closed
                return Err(AppError::new(Status::Timeout, "receive: nothing came"));
            }
        }
    }

    /// `serial.write`. Its time is never longer than the call's.
    fn serial_write(&mut self, p: PortId, data: &[u8], ms: u32) -> Result<(), AppError> {
        let (io, mut pause, op) = self.io_and_pause()?;
        io.serial_write(p, data, op.within(ms), &mut pause)
    }

    /// `serial.recv`. A cut ends it; what came of a frame that has not ended stays.
    fn serial_recv(
        &mut self,
        p: PortId,
        max: u32,
        ms: u32,
        gap_us: u32,
    ) -> Result<Vec<u8>, AppError> {
        let first = Instant::now() + Duration::from_millis(ms.into());
        loop {
            let (begun, at_most) = match self.io()?.0.serial_take(p, max, gap_us)? {
                SerialGot::Bytes(b) => return Ok(b),
                SerialGot::Wait { begun, at_most } => (begun, at_most),
            };
            let now = Instant::now();
            let left = match begun {
                true => self.op.end.saturating_duration_since(now),
                false => first.saturating_duration_since(now),
            };
            let over = left.is_zero() || {
                let wait = at_most.map_or(left, |m| m.min(left));
                let r = self.wait_more(&[p.0], Vec::new(), wait);
                r.asked || r.cut
            };
            if over {
                return match begun {
                    true => Err(AppError::new(
                        Status::Timeout,
                        "serial receive: the line is not silent",
                    )),
                    false => Ok(Vec::new()),
                };
            }
        }
    }

    /// The guest goes on: how long it may compute now. `Err` when its time after the end of the
    /// call is over.
    fn go_on(&mut self) -> wasmtime::Result<Duration> {
        let now = Instant::now();
        if self.closing {
            let left = self.op.end.saturating_duration_since(now);
            return match left.is_zero() {
                false => Ok(left.min(self.limits.time)),
                true => Err(Trap::Interrupt.into()),
            };
        }
        if !self.is_cut(&self.signal.lock(), now) {
            return Ok(self.limits.time);
        }
        let since = *self.cut_at.get_or_insert(now);
        match self
            .limits
            .time
            .checked_sub(now.saturating_duration_since(since))
        {
            Some(left) => Ok(left),
            None => Err(Trap::Interrupt.into()),
        }
    }
}

/// Run one import: `f` on the driver's part, then fuel and the time it has for the guest.
fn import<R>(
    mut cx: StoreContextMut<'_, Ctx>,
    f: impl FnOnce(&mut DriverCtx) -> wasmtime::Result<R>,
) -> wasmtime::Result<(R,)> {
    let c = cx.data_mut();
    // the wait of the host is not the guest's time
    c.deadline.rest();
    let d = c
        .driver
        .as_mut()
        .ok_or_else(|| wasmtime::Error::msg("wyrm:io outside a driver"))?;
    let r = f(d)?;
    let time = d.go_on()?;
    let fuel = d.limits.fuel;
    cx.set_fuel(fuel)?;
    cx.set_epoch_deadline(1);
    cx.data_mut().deadline.set(time);
    Ok((r,))
}

fn refused(msg: impl Into<String>) -> Vec<u8> {
    AppError::new(Status::InvalidParameter, msg).to_cbor()
}

/// The answer of an import of `wyrm:io`.
type Io<T> = Result<T, Vec<u8>>;

/// [`import`] for a function that answers an error of `wyrm:io`.
fn io<R>(
    cx: StoreContextMut<'_, Ctx>,
    f: impl FnOnce(&mut DriverCtx) -> Result<R, AppError>,
) -> wasmtime::Result<(Io<R>,)> {
    import(cx, |d| Ok(f(d).map_err(|e| e.to_cbor())))
}

fn link_tcp(l: &mut Linker<Ctx>) -> wasmtime::Result<()> {
    let mut i = l.instance(Import::IoTcp.name())?;
    i.func_wrap("connect", |cx, (host, port, ms): (String, u16, u32)| {
        io(cx, |d| d.tcp_connect(&host, port, ms).map(|c| c.0))
    })?;
    i.func_wrap("send", |cx, (c, data, ms): (u32, Vec<u8>, u32)| {
        io(cx, |d| d.tcp_send(ConnId(c), &data, ms))
    })?;
    i.func_wrap("recv", |cx, (c, max, ms): (u32, u32, u32)| {
        io(cx, |d| d.tcp_recv(ConnId(c), max, ms))
    })?;
    // also after a cut: a connection that is dropped then is closed
    i.func_wrap("close", |cx, (c,): (u32,)| {
        import(cx, |d| {
            if let Some(io) = d.io.as_deref_mut() {
                io.tcp_close(ConnId(c));
            }
            Ok(())
        })
        .map(|_| ())
    })
}

fn link_udp(l: &mut Linker<Ctx>) -> wasmtime::Result<()> {
    use crate::io::{ip, opt_ip};
    let mut i = l.instance(Import::IoUdp.name())?;
    i.func_wrap("bind", |cx, (o,): (udp::Options,)| {
        io(cx, |d| {
            d.may_open()?;
            let o = UdpOptions {
                port: o.port,
                addr: opt_ip(o.addr.as_deref())?,
                ipv6: o.ipv6,
                broadcast: o.broadcast,
                reuse: o.reuse,
            };
            d.io()?.0.udp_bind(&o).map(|s| s.0)
        })
    })?;
    i.func_wrap("local-addr", |cx, (s,): (u32,)| {
        io(cx, |d| {
            let (ip, port) = d.io()?.0.udp_local_addr(SockId(s))?;
            Ok((ip.to_string(), port))
        })
    })?;
    i.func_wrap("route", |cx, (addr,): (String,)| {
        io(cx, |d| {
            let to = ip(&addr)?;
            d.io()?.0.udp_route(to).map(|a| a.to_string())
        })
    })?;
    i.func_wrap("resolve", |cx, (host, ms): (String, u32)| {
        io(cx, |d| {
            if host.len() > MAX_HOST {
                return Err(AppError::new(Status::InvalidParameter, "a host name"));
            }
            d.may_open()?;
            let (io, left) = d.io()?;
            let wait = Duration::from_millis(ms.into()).min(left).min(RESOLVE_WAIT);
            let all = io.udp_resolve(&host, wait)?;
            Ok(all.iter().map(ToString::to_string).collect::<Vec<_>>())
        })
    })?;
    i.func_wrap(
        "send",
        |cx, (s, addr, port, data): (u32, String, u16, Vec<u8>)| {
            io(cx, |d| {
                let to = SocketAddr::new(ip(&addr)?, port);
                let (io, left) = d.io()?;
                io.udp_send(SockId(s), to, &data, left.min(SEND_WAIT))
            })
        },
    )?;
    i.func_wrap("recv", |cx, (s, max, ms): (u32, u32, u32)| {
        io(cx, |d| {
            let got = d.recv(SockId(s), max, ms)?;
            Ok(got.map(|g| udp::Datagram {
                addr: g.addr.to_string(),
                port: g.port,
                data: g.data,
                truncated: g.truncated,
            }))
        })
    })?;
    i.func_wrap(
        "join",
        |cx, (s, group, local): (u32, String, Option<String>)| {
            io(cx, |d| {
                let (group, local) = (ip(&group)?, opt_ip(local.as_deref())?);
                d.io()?.0.udp_join(SockId(s), group, local)
            })
        },
    )?;
    i.func_wrap(
        "leave",
        |cx, (s, group, local): (u32, String, Option<String>)| {
            io(cx, |d| {
                let (group, local) = (ip(&group)?, opt_ip(local.as_deref())?);
                d.io()?.0.udp_leave(SockId(s), group, local)
            })
        },
    )?;
    i.func_wrap("multicast", |cx, (s, ttl, loopback): (u32, u8, bool)| {
        io(cx, |d| d.io()?.0.udp_multicast(SockId(s), ttl, loopback))
    })?;
    // also after a cut: a socket that is dropped then is closed
    i.func_wrap("close", |cx, (s,): (u32,)| {
        import(cx, |d| {
            if let Some(io) = d.io.as_deref_mut() {
                io.udp_close(SockId(s));
            }
            Ok(())
        })
        .map(|_| ())
    })
}

fn settings(s: &serial::Settings) -> SerialSettings {
    SerialSettings {
        baud: s.baud,
        data_bits: s.data_bits,
        parity: match s.parity {
            serial::Parity::None => Parity::None,
            serial::Parity::Even => Parity::Even,
            serial::Parity::Odd => Parity::Odd,
        },
        stop_bits: s.stop_bits,
        flow: match s.flow {
            serial::Flow::None => Flow::None,
            serial::Flow::Software => Flow::Software,
            serial::Flow::Hardware => Flow::Hardware,
        },
        quiet_us: s.quiet_us,
        rs485: s.rs485.map(|r| Rs485 {
            rts_when_sending: r.rts_when_sending,
            before_us: r.before_us,
            after_us: r.after_us,
            echo: r.echo,
        }),
    }
}

fn link_serial(l: &mut Linker<Ctx>) -> wasmtime::Result<()> {
    let mut i = l.instance(Import::IoSerial.name())?;
    // Of the open connection. A pure call has none: its answer is the same in each instance.
    i.func_wrap("names", |cx, ()| {
        import(cx, |d| {
            Ok(d.io().map_or(Vec::new(), |(io, _)| io.serial_names()))
        })
    })?;
    i.func_wrap("open", |cx, (name, s): (String, serial::Settings)| {
        io(cx, |d| {
            d.may_open()?;
            let (io, mut pause, _) = d.io_and_pause()?;
            io.serial_open(&name, &settings(&s), &mut pause)
                .map(|p| p.0)
        })
    })?;
    i.func_wrap("configure", |cx, (p, s): (u32, serial::Settings)| {
        io(cx, |d| d.io()?.0.serial_configure(PortId(p), &settings(&s)))
    })?;
    i.func_wrap("write", |cx, (p, data, ms): (u32, Vec<u8>, u32)| {
        io(cx, |d| d.serial_write(PortId(p), &data, ms))
    })?;
    i.func_wrap("recv", |cx, (p, max, ms, gap_us): (u32, u32, u32, u32)| {
        io(cx, |d| d.serial_recv(PortId(p), max, ms, gap_us))
    })?;
    i.func_wrap("clear", |cx, (p, input, output): (u32, bool, bool)| {
        io(cx, |d| d.io()?.0.serial_clear(PortId(p), input, output))
    })?;
    i.func_wrap(
        "set-lines",
        |cx, (p, rts, dtr): (u32, Option<bool>, Option<bool>)| {
            io(cx, |d| d.io()?.0.serial_set_lines(PortId(p), rts, dtr))
        },
    )?;
    i.func_wrap("lines", |cx, (p,): (u32,)| {
        io(cx, |d| {
            let l = d.io()?.0.serial_lines(PortId(p))?;
            Ok(serial::Modem {
                cts: l.cts,
                dsr: l.dsr,
                ri: l.ri,
                cd: l.cd,
            })
        })
    })?;
    i.func_wrap("send-break", |cx, (p, ms): (u32, u32)| {
        io(cx, |d| {
            let (io, mut pause, op) = d.io_and_pause()?;
            let left = op.end.saturating_duration_since(Instant::now());
            io.serial_break(PortId(p), ms, left, &mut pause)
        })
    })?;
    // also after a cut: a port that is dropped then is closed
    i.func_wrap("close", |cx, (p,): (u32,)| {
        import(cx, |d| {
            if let Some(io) = d.io.as_deref_mut() {
                io.serial_close(PortId(p));
            }
            Ok(())
        })
        .map(|_| ())
    })
}

/// `wyrm:driver/framework-driver`.
pub struct FrameworkWorld(framework_world::FrameworkDriver);

impl sealed::Sealed for FrameworkWorld {}

impl World for FrameworkWorld {
    type Pre = framework_world::FrameworkDriverPre<Ctx>;
    /// All of the world. `tcp`, `udp` and `serial` reach what their [`DriverIo`] grants.
    const IMPORTS: &'static [Import] = &[
        Import::IoClock,
        Import::IoRandom,
        Import::IoLog,
        Import::IoPoll,
        Import::IoTcp,
        Import::IoUdp,
        Import::IoSerial,
    ];

    fn linker(engine: &Engine) -> wasmtime::Result<Linker<Ctx>> {
        let mut l = Linker::new(engine);
        let mut clock = l.instance(Import::IoClock.name())?;
        clock.func_wrap("monotonic-us", |cx, ()| {
            import(cx, |d| {
                Ok(match d.fixed {
                    true => 0,
                    false => micros(d.start.elapsed()),
                })
            })
        })?;
        clock.func_wrap("now-us", |cx, ()| {
            import(cx, |d| {
                Ok(match d.fixed {
                    true => 0,
                    false => wyrm_core::clock::now_us(),
                })
            })
        })?;
        l.instance(Import::IoRandom.name())?
            .func_wrap("bytes", |cx, (n,): (u32,)| {
                import(cx, |d| {
                    if n > MAX_RANDOM {
                        return Ok(Err(refused(format!("random: at most {MAX_RANDOM} bytes"))));
                    }
                    let mut out = vec![0; usize::try_from(n).unwrap_or(0)];
                    Ok(match d.fixed || d.host.random(&mut out) {
                        true => Ok(out),
                        false => Err(refused("random: the system gave none")),
                    })
                })
            })?;
        l.instance(Import::IoLog.name())?.func_wrap(
            "write",
            |cx, (level, msg): (u8, String)| {
                import(cx, |d| {
                    d.logs = d.logs.saturating_add(1);
                    if d.logs <= MAX_LOGS {
                        let line = one_line(&msg);
                        d.host.log(Level::from_code(level), &line);
                    }
                    Ok(())
                })
                .map(|_| ())
            },
        )?;
        l.instance(Import::IoPoll.name())?.func_wrap(
            "wait",
            |cx, (handles, ms): (Vec<u32>, u32)| {
                import(cx, |d| {
                    if handles.len() > MAX_WAIT_HANDLES {
                        return Err(wasmtime::Error::msg(format!(
                            "poll.wait: at most {MAX_WAIT_HANDLES} handles"
                        )));
                    }
                    let timeout = Duration::from_millis(ms.into());
                    Ok(match handles.is_empty() {
                        true => d.wait(timeout),
                        false => d.wait_for(&handles, timeout),
                    })
                })
            },
        )?;
        link_tcp(&mut l)?;
        link_udp(&mut l)?;
        link_serial(&mut l)?;
        Ok(l)
    }

    fn pre(linker: &Linker<Ctx>, c: &Component) -> wasmtime::Result<Self::Pre> {
        framework_world::FrameworkDriverPre::new(linker.instantiate_pre(c)?)
    }

    fn instantiate(pre: &Self::Pre, store: &mut Store<Ctx>) -> wasmtime::Result<Self> {
        pre.instantiate(store).map(FrameworkWorld)
    }

    fn init(&self, _: &mut Store<Ctx>, _: &[u8]) -> wasmtime::Result<Result<(), String>> {
        Ok(Err("a driver starts through DriverRunner".into()))
    }
}

pub type FrameworkArtifact = Artifact<FrameworkWorld>;

/// A log line of a component: within [`MAX_LOG`], with no control character.
fn one_line(msg: &str) -> String {
    msg.get(..msg.floor_char_boundary(MAX_LOG))
        .unwrap_or_default()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn micros(d: Duration) -> u64 {
    u64::try_from(d.as_micros()).unwrap_or(u64::MAX)
}

/// The answer of a function of the world: CBOR, an error too.
pub type Answer = Result<Vec<u8>, Vec<u8>>;

/// One instance of a driver component. A call that fails with an [`Error`] was a trap: the
/// instance is gone, and every later call says so. The caller makes another.
pub struct DriverRunner {
    live: Option<(Store<Ctx>, FrameworkWorld)>,
    limits: Limits,
}

impl DriverRunner {
    pub fn new(
        art: &FrameworkArtifact,
        limits: Limits,
        host: Arc<dyn DriverHost>,
        signal: Signal,
    ) -> Result<Self, Error> {
        let ctx = Ctx {
            driver: Some(DriverCtx {
                host,
                signal,
                limits,
                op: Op::pure(),
                cut_at: None,
                logs: 0,
                start: Instant::now(),
                fixed: true,
                closing: false,
                io: None,
            }),
            ..Ctx::new(limits.memory_bytes)
        };
        let mut store = new_store(&art.engine, ctx, MAX_ANSWER);
        arm(&mut store, &limits)?;
        let world = FrameworkWorld::instantiate(&art.pre, &mut store)
            .map_err(|e| classify(&limits, e, store.data()))?;
        store.data_mut().deadline.rest();
        Ok(Self {
            live: Some((store, world)),
            limits,
        })
    }

    /// The sockets of the connection that is opened next, or none: the ones before are closed.
    pub fn set_io(&mut self, io: Option<Box<dyn DriverIo>>) {
        let live = self.live.as_mut();
        if let Some(d) = live.and_then(|(s, _)| s.data_mut().driver.as_mut()) {
            d.io = io;
        }
    }

    /// No call trapped yet.
    pub fn is_live(&self) -> bool {
        self.live.is_some()
    }

    /// Linear memory of the instance, bytes.
    pub fn memory_used(&self) -> usize {
        self.live.as_ref().map_or(0, |(s, _)| s.data().memory_used)
    }

    fn call<R>(
        &mut self,
        op: Op,
        f: impl FnOnce(&framework_world::FrameworkDriver, &mut Store<Ctx>) -> wasmtime::Result<R>,
    ) -> Result<R, Error> {
        self.call_as(Kind::Usual, op, f)
    }

    fn call_as<R>(
        &mut self,
        kind: Kind,
        op: Op,
        f: impl FnOnce(&framework_world::FrameworkDriver, &mut Store<Ctx>) -> wasmtime::Result<R>,
    ) -> Result<R, Error> {
        let Some((store, world)) = self.live.as_mut() else {
            return Err(Error::Trap("no instance".into()));
        };
        if let Some(d) = store.data_mut().driver.as_mut() {
            d.begin(op, kind);
        }
        arm(store, &self.limits)?;
        if kind == Kind::Close {
            let left = op.end.saturating_duration_since(Instant::now());
            store.data_mut().deadline.set(left.min(self.limits.time));
        }
        let r = f(&world.0, store);
        store.data_mut().deadline.rest();
        if let Some(d) = store.data().driver.as_ref() {
            if d.logs > MAX_LOGS {
                let more = d.logs - MAX_LOGS;
                d.host
                    .log(Level::Warn, &format!("{more} more log lines of this call"));
            }
        }
        match r {
            Ok(v) => Ok(v),
            Err(e) => {
                let why = classify(&self.limits, e, store.data());
                self.live = None;
                Err(why)
            }
        }
    }

    /// The same answer in each instance: see `DriverCtx::fixed`. The limits do not change it either,
    /// since a component that goes past one is ended and has no answer.
    pub fn describe(&mut self) -> Result<Vec<u8>, Error> {
        self.call_as(Kind::Describe, Op::pure(), |w, s| w.call_describe(s))
    }

    pub fn check(&mut self, level: u8, configs: &[u8]) -> Result<Answer, Error> {
        self.call(Op::pure(), |w, s| w.call_check(s, level, configs))
    }

    pub fn convert(&mut self, action: &str, args: &[u8], folder: bool) -> Result<Answer, Error> {
        self.call(Op::pure(), |w, s| w.call_convert(s, action, args, folder))
    }

    pub fn open(&mut self, op: Op, conn: &[u8]) -> Result<Answer, Error> {
        self.call(op, |w, s| w.call_open(s, conn))
    }

    pub fn set_plan(
        &mut self,
        op: Op,
        id: u32,
        dev: &[u8],
        points: &[u8],
    ) -> Result<Result<(), Vec<u8>>, Error> {
        self.call(op, |w, s| w.call_set_plan(s, id, dev, points))
    }

    pub fn drop_plan(&mut self, op: Op, id: u32) -> Result<(), Error> {
        self.call(op, |w, s| w.call_drop_plan(s, id))
    }

    pub fn ping(&mut self, op: Op, dev: &[u8]) -> Result<Answer, Error> {
        self.call(op, |w, s| w.call_ping(s, dev))
    }

    pub fn poll(&mut self, op: Op, plan: u32) -> Result<Answer, Error> {
        self.call(op, |w, s| w.call_poll(s, plan))
    }

    pub fn write(
        &mut self,
        op: Op,
        dev: &[u8],
        id: &str,
        point: &[u8],
        value: &[u8],
    ) -> Result<Answer, Error> {
        self.call(op, |w, s| w.call_write(s, dev, id, point, value))
    }

    pub fn invoke(
        &mut self,
        op: Op,
        target: &[u8],
        action: &str,
        args: &[u8],
    ) -> Result<Answer, Error> {
        self.call(op, |w, s| w.call_invoke(s, target, action, args))
    }

    pub fn idle(&mut self, op: Op, timeout_ms: u32) -> Result<Answer, Error> {
        self.call(Op { idle: true, ..op }, |w, s| w.call_idle(s, timeout_ms))
    }

    /// Call number `seq`. It lasts [`CLOSE`] at most, whatever the component does.
    pub fn close(&mut self, seq: u64) -> Result<(), Error> {
        let op = Op {
            seq,
            end: Instant::now() + CLOSE,
            idle: false,
        };
        self.call_as(Kind::Close, op, |w, s| w.call_close(s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Quiet;

    impl DriverHost for Quiet {
        fn log(&self, _: Level, _: &str) {}
        fn random(&self, _: &mut [u8]) -> bool {
            false
        }
    }

    fn ctx(op: Op, signal: &Signal) -> DriverCtx {
        DriverCtx {
            host: Arc::new(Quiet),
            signal: signal.clone(),
            limits: Limits::app(1, 20),
            op,
            cut_at: None,
            logs: 0,
            start: Instant::now(),
            fixed: false,
            closing: false,
            io: None,
        }
    }

    /// The time of the guest itself ends with a `close`, however often it calls the host.
    #[test]
    fn a_close_has_no_time_after_its_end() {
        let s = Signal::default();
        let end = Duration::from_millis(40);
        let mut c = ctx(op(1, false), &s);
        let closing = Op {
            end: Instant::now() + end,
            ..op(2, false)
        };
        c.begin(closing, Kind::Close);
        assert!(c.go_on().unwrap() <= end);
        assert!(c.may_open().is_err());
        std::thread::sleep(end);
        assert!(c.go_on().is_err());
        // another call that is over has its time to return
        c.begin(closing, Kind::Usual);
        assert!(c.go_on().is_ok() && c.may_open().is_ok());
    }

    fn op(seq: u64, idle: bool) -> Op {
        Op {
            seq,
            end: Instant::now() + Duration::from_secs(60),
            idle,
        }
    }

    const LONG: Duration = Duration::from_secs(30);

    /// `wyrm:io` is one package: the text is the same in both worlds.
    #[test]
    fn the_worlds_have_one_io() {
        assert_eq!(
            include_str!("../wit/driver/deps/io/io.wit"),
            include_str!("../wit/app4/deps/io/io.wit")
        );
    }

    #[test]
    fn a_flag_names_its_call() {
        let s = Signal::default();
        s.cut(4);
        s.ask(4);
        // of an earlier call
        let r = ctx(op(5, true), &s).wait(Duration::from_millis(1));
        assert!(!r.cut && !r.asked);
        let r = ctx(op(4, true), &s).wait(LONG);
        assert!(r.cut && r.asked);
        // `asked` only during `idle`
        let s = Signal::default();
        s.ask(7);
        let r = ctx(op(7, false), &s).wait(Duration::from_millis(1));
        assert!(!r.cut && !r.asked);
    }

    #[test]
    fn a_cut_wakes_the_wait() {
        let s = Signal::default();
        let t = {
            let s = s.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(30));
                s.cut(1);
            })
        };
        let begun = Instant::now();
        assert!(ctx(op(1, false), &s).wait(LONG).cut);
        assert!(begun.elapsed() < Duration::from_secs(10));
        t.join().unwrap();
    }

    /// A serial port on which nobody answers; it does nothing else.
    struct Silent {
        far: std::os::unix::net::UnixStream,
        begun: bool,
        /// A write that may last longer is refused.
        latest: Instant,
    }

    type Answer<T> = Result<T, AppError>;

    fn none() -> AppError {
        AppError::new(Status::NotSupported, "a silent port")
    }

    impl DriverIo for Silent {
        fn tcp_connect(&mut self, _: &str, _: u16, _: Instant, _: Pause<'_>) -> Answer<ConnId> {
            Err(none())
        }
        fn tcp_send(&mut self, _: ConnId, _: &[u8], end: Instant, _: Pause<'_>) -> Answer<()> {
            match end <= self.latest {
                true => Ok(()),
                false => Err(none()),
            }
        }
        fn tcp_recv(&mut self, _: ConnId, _: u32) -> Answer<Option<Vec<u8>>> {
            Ok(None)
        }
        fn tcp_close(&mut self, _: ConnId) {}
        fn udp_bind(&mut self, _: &UdpOptions) -> Answer<SockId> {
            Err(none())
        }
        fn udp_local_addr(&mut self, _: SockId) -> Answer<(IpAddr, u16)> {
            Err(none())
        }
        fn udp_route(&mut self, _: IpAddr) -> Answer<IpAddr> {
            Err(none())
        }
        fn udp_resolve(&mut self, _: &str, _: Duration) -> Answer<Vec<IpAddr>> {
            Err(none())
        }
        fn udp_send(&mut self, _: SockId, _: SocketAddr, _: &[u8], _: Duration) -> Answer<()> {
            Err(none())
        }
        fn udp_recv(&mut self, _: SockId, _: u32) -> Answer<Option<Datagram>> {
            Err(none())
        }
        fn udp_join(&mut self, _: SockId, _: IpAddr, _: Option<IpAddr>) -> Answer<()> {
            Err(none())
        }
        fn udp_leave(&mut self, _: SockId, _: IpAddr, _: Option<IpAddr>) -> Answer<()> {
            Err(none())
        }
        fn udp_multicast(&mut self, _: SockId, _: u8, _: bool) -> Answer<()> {
            Err(none())
        }
        fn udp_close(&mut self, _: SockId) {}
        fn serial_names(&self) -> Vec<String> {
            Vec::new()
        }
        fn serial_open(&mut self, _: &str, _: &SerialSettings, _: Pause<'_>) -> Answer<PortId> {
            Err(none())
        }
        fn serial_configure(&mut self, _: PortId, _: &SerialSettings) -> Answer<()> {
            Err(none())
        }
        fn serial_write(&mut self, _: PortId, _: &[u8], end: Instant, _: Pause<'_>) -> Answer<()> {
            match end <= self.latest {
                true => Ok(()),
                false => Err(none()),
            }
        }
        fn serial_take(&mut self, _: PortId, _: u32, _: u32) -> Answer<SerialGot> {
            Ok(SerialGot::Wait {
                begun: self.begun,
                at_most: None,
            })
        }
        fn serial_clear(&mut self, _: PortId, _: bool, _: bool) -> Answer<()> {
            Err(none())
        }
        fn serial_set_lines(&mut self, _: PortId, _: Option<bool>, _: Option<bool>) -> Answer<()> {
            Err(none())
        }
        fn serial_lines(&mut self, _: PortId) -> Answer<ModemLines> {
            Err(none())
        }
        fn serial_break(&mut self, _: PortId, _: u32, _: Duration, _: Pause<'_>) -> Answer<()> {
            Err(none())
        }
        fn serial_close(&mut self, _: PortId) {}
        fn fd(&self, _: u32) -> Option<BorrowedFd<'_>> {
            use std::os::fd::AsFd;
            Some(self.far.as_fd())
        }
        fn holds(&self, _: u32) -> bool {
            false
        }
    }

    /// A read of a silent port ends with its own time, when `idle` is asked, and with the call.
    #[test]
    fn a_serial_read_ends_with_its_call() {
        let (far, _near) = std::os::unix::net::UnixStream::pair().unwrap();
        let s = Signal::default();
        let read = |op: Op, begun: bool, ms: u32| {
            let mut c = ctx(op, &s);
            let far = far.try_clone().unwrap();
            let latest = op.end;
            c.io = Some(Box::new(Silent { far, begun, latest }));
            let from = Instant::now();
            let got = c.serial_recv(PortId(1), 10, ms, 0);
            (got.map_err(|e| e.status), from.elapsed())
        };
        let quick = Duration::from_secs(10);
        let (got, took) = read(op(5, false), false, 30);
        assert_eq!(got, Ok(Vec::new()));
        assert!(took >= Duration::from_millis(30) && took < quick);
        s.ask(7);
        let (got, took) = read(op(7, true), false, 30_000);
        assert_eq!(got, Ok(Vec::new()));
        assert!(took < quick, "{took:?}");
        // the end of the call, within a frame too
        for begun in [false, true] {
            let end = Instant::now() + Duration::from_millis(30);
            let (got, took) = read(
                Op {
                    end,
                    ..op(8, false)
                },
                begun,
                30_000,
            );
            let empty = !begun && got == Ok(Vec::new());
            assert!(empty || got == Err(Status::Timeout), "{got:?}");
            assert!(took < quick, "{took:?}");
        }
    }

    /// The same for a TCP connection. Its silence is an error: no bytes would say that it ended.
    #[test]
    fn a_tcp_read_ends_with_its_call() {
        let (far, _near) = std::os::unix::net::UnixStream::pair().unwrap();
        let s = Signal::default();
        let read = |op: Op, ms: u32| {
            let mut c = ctx(op, &s);
            let far = far.try_clone().unwrap();
            c.io = Some(Box::new(Silent {
                far,
                begun: false,
                latest: op.end,
            }));
            let from = Instant::now();
            let got = c.tcp_recv(ConnId(1), 10, ms);
            assert_eq!(got.map_err(|e| e.status), Err(Status::Timeout));
            assert!(from.elapsed() < Duration::from_secs(10));
            from.elapsed()
        };
        assert!(read(op(5, false), 30) >= Duration::from_millis(30));
        s.ask(7);
        read(op(7, true), 30_000);
        let end = Instant::now() + Duration::from_millis(30);
        read(
            Op {
                end,
                ..op(8, false)
            },
            30_000,
        );
        s.cut(9);
        read(op(9, false), 30_000);
    }

    /// A write has the time that the guest gave, and never more than its call has.
    #[test]
    fn a_serial_write_has_the_time_of_its_call_at_most() {
        let (far, _near) = std::os::unix::net::UnixStream::pair().unwrap();
        let s = Signal::default();
        let write = |of_call: u64, ms: u32, latest: u64| {
            let now = Instant::now();
            let [end, latest] = [of_call, latest].map(|s| now + Duration::from_secs(s));
            let mut c = ctx(
                Op {
                    end,
                    ..op(3, false)
                },
                &s,
            );
            c.io = Some(Box::new(Silent {
                far: far.try_clone().unwrap(),
                begun: false,
                latest,
            }));
            let sent = c.tcp_send(ConnId(1), b"x", ms);
            assert_eq!(c.serial_write(PortId(1), b"x", ms), sent);
            sent
        };
        assert_eq!(write(60, 600_000, 60), Ok(()));
        assert_eq!(write(600, 1_000, 60), Ok(()));
        assert_eq!(write(600, 600_000, 60), Err(none()));
    }

    /// Security: a loop of host calls does not outlive its call.
    #[test]
    fn a_guest_that_goes_on_after_its_cut_traps() {
        let s = Signal::default();
        let mut c = ctx(op(1, false), &s);
        assert!(c.go_on().is_ok());
        s.cut(1);
        assert!(c.go_on().is_ok(), "it has its time to return");
        std::thread::sleep(Duration::from_millis(40));
        assert!(c.go_on().is_err());
        // the end of the call is a cut too
        let mut c = ctx(
            Op {
                end: Instant::now(),
                ..op(9, false)
            },
            &s,
        );
        assert!(c.wait(LONG).cut);
        assert!(c.go_on().is_ok());
        std::thread::sleep(Duration::from_millis(40));
        assert!(c.go_on().is_err());
    }

    /// Security: host calls do not give a pure call, or one that is cut, new time.
    #[test]
    fn the_time_of_a_cut_call_only_shrinks() {
        let s = Signal::default();
        // so long that a busy machine does not use it up between two lines
        let limits = Limits::app(1, 500);
        let full = limits.time;
        let mut c = ctx(op(1, false), &s);
        c.limits = limits;
        assert_eq!(c.go_on().unwrap(), full);
        c.begin(Op::pure(), Kind::Usual);
        std::thread::sleep(Duration::from_millis(8));
        let left = c.go_on().unwrap();
        assert!(left <= full - Duration::from_millis(8), "{left:?}");
        // less than the whole time: over only because the first wait counts too
        std::thread::sleep(full - Duration::from_millis(4));
        assert!(c.go_on().is_err());
    }

    #[test]
    fn a_log_line_is_one_bounded_line() {
        assert_eq!(one_line("a\nb\u{1b}[0m"), "a b [0m");
        assert!(one_line(&"\u{457}".repeat(MAX_LOG)).len() <= MAX_LOG);
    }
}
