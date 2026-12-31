//! UDP sockets, serial ports and readiness of one link (ADR 0086), for the native and the WASM
//! engine alike. Everything runs on the engine thread, which waits for one event at a time; only
//! the notice that something is there comes from tokio.
//!
//! What a link may reach is decided here: the `udp:` entries of its `net` list
//! ([`NetPolicy`]) and the serial ports granted by name ([`SerialPorts`]).

use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream, UdpSocket};
use std::os::fd::{AsFd, BorrowedFd};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use serialport::{ClearBuffer, SerialPort, TTYPort};
use tokio::io::AsyncReadExt;
use tokio::task::AbortHandle;
use tracing::{debug, warn};
use wyrm_core::Status;
use wyrm_link_api::io::{
    Datagram, Flow, Handle, ModemLines, Parity, PortId, Rs485, SerialSettings, SockId, UdpOptions,
    MAX_BREAK_MS, MAX_DATAGRAM, MAX_GROUPS, MAX_LINE_US,
};
use wyrm_link_api::net::NetPolicy;
use wyrm_link_api::serial::{device_of, serial_path_ok, SerialPorts, MAX_SERIAL};
use wyrm_link_api::{no_serial, no_udp, AppError};

pub mod direct;
pub mod stream;

use crate::services::{lock, resolve_with, timed_out, MAX_CONNS};

/// Largest `serial_recv` and `serial_write`, and the unread input the host holds for one port.
pub const MAX_SERIAL_BYTES: usize = 64 << 10;
/// Addresses of resolved names that a link holds at once; the oldest goes first.
const MAX_ANSWERS: usize = 64;
/// Names that one table looks up at once: of an app, or of one connection of a driver. A lookup is a thread that ends with the system's resolver,
/// also when the caller did not wait for it.
const MAX_LOOKUPS: usize = 4;
/// Datagrams of strangers that one `udp_recv` drops without waiting. The rest waits for the next.
const MAX_DROPS: usize = 1024;
/// After a part of our own bytes: longer than an adapter holds the next ones back.
const ECHO_WAIT: Duration = Duration::from_millis(50);
/// A closed port is free again when its reader is gone; it always is within this.
const CLOSE_WAIT: Duration = Duration::from_secs(1);

fn err(status: Status, msg: impl Into<String>) -> AppError {
    AppError::new(status, msg)
}

fn invalid(msg: impl Into<String>) -> AppError {
    err(Status::InvalidParameter, msg)
}

/// What the app said it uses (`App::UDP`, `App::SERIAL`). A component says it by its imports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IoUse {
    pub udp: bool,
    pub serial: bool,
}

impl IoUse {
    pub const ALL: Self = Self {
        udp: true,
        serial: true,
    };
}

/// Tells the runtime that a watched handle is ready.
pub type ReadyFn = Arc<dyn Fn(Handle) + Send + Sync>;

type OpenFn = dyn Fn(&str, &SerialSettings) -> Result<TTYPort, AppError> + Send + Sync;

/// Opens the device of a granted port. [`Default`] is the system's, with the path rule. Another
/// one comes from Rust code only (a test with a pseudo-terminal), never from the link's params.
#[derive(Clone, Default)]
pub struct SerialOpener(Option<Arc<OpenFn>>);

impl SerialOpener {
    pub fn new(
        f: impl Fn(&str, &SerialSettings) -> Result<TTYPort, AppError> + Send + Sync + 'static,
    ) -> Self {
        Self(Some(Arc::new(f)))
    }

    fn open(&self, path: &str, s: &SerialSettings) -> Result<TTYPort, AppError> {
        match &self.0 {
            None => open_device(path, s),
            Some(f) => f(path, s),
        }
    }
}

impl std::fmt::Debug for SerialOpener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SerialOpener")
    }
}

impl PartialEq for SerialOpener {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// The address of a device as a person typed it for a connection of a driver (ADR 0086): a grant
/// for it on this port, beside the `net` list. It opens one transport: what is typed as the address
/// of a TCP connection lets no datagram out, and the other way round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peer {
    over: Over,
    host: PeerHost,
    port: u16,
}

/// The transport of a [`Peer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Over {
    Tcp,
    Udp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PeerHost {
    Ip(IpAddr),
    /// Lower case, without the last dot.
    Name(String),
}

fn name_of(host: &str) -> String {
    host.trim_end_matches('.').to_ascii_lowercase()
}

impl Peer {
    /// `host`: an IP literal, in brackets or not, or a DNS name.
    pub fn new(over: Over, host: &str, port: u16) -> Self {
        let bare = host.trim_start_matches('[').trim_end_matches(']');
        let host = match bare.parse::<IpAddr>() {
            Ok(ip) => PeerHost::Ip(ip.to_canonical()),
            Err(_) => PeerHost::Name(name_of(host)),
        };
        Self { over, host, port }
    }

    /// The entries of `policy` for its transport open it.
    pub fn within(&self, policy: &NetPolicy) -> bool {
        match (&self.host, self.over) {
            (PeerHost::Ip(ip), Over::Tcp) => policy.allows(*ip, self.port),
            (PeerHost::Ip(ip), Over::Udp) => policy.udp_send(*ip, self.port),
            (PeerHost::Name(n), Over::Tcp) => policy.tcp_name(n, self.port),
            (PeerHost::Name(n), Over::Udp) => policy.udp_name_ports(n).contains(&self.port),
        }
    }

    /// It is a grant by itself. A name counts: only its ordinary addresses do.
    pub fn opens(&self) -> bool {
        matches!(self.host, PeerHost::Name(_)) || self.ip().is_some()
    }

    /// The literal address. One of a special class, a broadcast address and a group need an entry
    /// of the `net` list too, so here they are no grant.
    fn ip(&self) -> Option<IpAddr> {
        match self.host {
            PeerHost::Ip(ip) if NetPolicy::ordinary(ip) => Some(ip),
            _ => None,
        }
    }
}

/// As an entry of a `net` list.
impl std::fmt::Display for Peer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.over == Over::Udp {
            f.write_str("udp:")?;
        }
        match &self.host {
            PeerHost::Ip(ip) => write!(f, "{}", SocketAddr::new(*ip, self.port)),
            PeerHost::Name(n) => write!(f, "{n}:{}", self.port),
        }
    }
}

/// What [`IoTable`] is made of.
pub struct IoSetup {
    pub policy: NetPolicy,
    /// The addresses that a person typed for this connection.
    pub peers: Vec<Peer>,
    /// The last number of an earlier table of the same instance: handles go on from it.
    pub after: u32,
    pub serial: SerialPorts,
    pub opener: SerialOpener,
    pub uses: IoUse,
    /// Datagrams dropped because of their sender.
    pub dropped: Arc<AtomicU64>,
    /// `None`: `watch` is not supported.
    pub ready: Option<ReadyFn>,
}

impl IoSetup {
    /// Datagrams within `policy`, no serial port, nobody to tell of readiness.
    pub fn of(policy: NetPolicy) -> Self {
        Self {
            policy,
            peers: Vec::new(),
            after: 0,
            serial: SerialPorts::default(),
            opener: SerialOpener::default(),
            uses: IoUse::ALL,
            dropped: Arc::default(),
            ready: None,
        }
    }
}

/// The notices of readiness of one link on their way to the app: one at a time. A handle waits for
/// its turn once at most, however often the app watches it, and not at all once it is closed, so
/// what is held is never more than the open handles.
struct Notices {
    send: ReadyFn,
    turn: Mutex<Turn>,
}

#[derive(Default)]
struct Turn {
    /// Sent, and not delivered yet. It stays so when the app takes its watch back.
    sent: Option<Handle>,
    next: VecDeque<Handle>,
}

impl Notices {
    fn tell(&self, h: Handle) {
        let mut t = lock(&self.turn);
        match t.sent {
            None => {
                t.sent = Some(h);
                (self.send)(h);
            }
            Some(s) if s == h || t.next.contains(&h) => {}
            Some(_) => t.next.push_back(h),
        }
    }

    /// `h` has a notice under way or waiting.
    fn told(&self, h: Handle) -> bool {
        let t = lock(&self.turn);
        t.sent == Some(h) || t.next.contains(&h)
    }

    fn drop_waiting(&self, h: Handle) {
        lock(&self.turn).next.retain(|n| *n != h);
    }

    /// The notice of `h` arrived: the next one goes. One from before [`Self::clear`] changes nothing.
    fn delivered(&self, h: Handle) {
        let mut t = lock(&self.turn);
        if t.sent == Some(h) {
            t.sent = t.next.pop_front();
            if let Some(n) = t.sent {
                (self.send)(n);
            }
        }
    }

    /// The instance is gone, and the runtime may have dropped the notice under way with it.
    fn clear(&self) {
        *lock(&self.turn) = Turn::default();
    }
}

/// The sockets, ports and watches of one link.
pub struct IoTable {
    setup: IoSetup,
    notices: Option<Arc<Notices>>,
    /// The runtime's reactor: it reports readiness and reads the ports.
    rt: Option<tokio::runtime::Handle>,
    next: u32,
    socks: HashMap<u32, Sock>,
    ports: HashMap<u32, Port>,
    /// Watched handles; the task that waits, except for a port (its reader tells).
    watches: HashMap<u32, Option<Waiter>>,
    /// Resolved addresses and the port their name entry gives.
    answers: VecDeque<(IpAddr, u16)>,
    /// One datagram on its way in, so a receive that finds nothing costs no memory.
    buf: Vec<u8>,
    /// A copy is held by each lookup that has not ended.
    lookups: Arc<()>,
}

/// A task that waits for a connection or a socket. It holds a copy of the descriptor, so ending
/// it waits until the copy is closed: a closed socket has given its port back.
struct Waiter {
    task: AbortHandle,
    gone: mpsc::Receiver<()>,
}

/// Waits until the task that held a copy of a socket or a device let it go: it holds the sender.
fn wait_closed(gone: &mpsc::Receiver<()>) {
    if let Err(mpsc::RecvTimeoutError::Timeout) = gone.recv_timeout(CLOSE_WAIT) {
        warn!("a socket or a serial port is not closed yet");
    }
}

impl Drop for Waiter {
    fn drop(&mut self) {
        self.task.abort();
        wait_closed(&self.gone);
    }
}

/// A copy of a descriptor in tokio's reactor, which only tells when it is readable. The engine
/// thread does all reading, on the blocking original.
enum Seen {
    Tcp(tokio::net::TcpStream),
    Udp(tokio::net::UdpSocket),
}

impl Seen {
    /// tokio takes a descriptor that does not block. The copy shares that setting with the
    /// original, which blocks again before anybody reads.
    fn tcp(s: &TcpStream) -> std::io::Result<Self> {
        let copy = s.try_clone()?;
        copy.set_nonblocking(true)?;
        let seen = tokio::net::TcpStream::from_std(copy);
        s.set_nonblocking(false)?;
        seen.map(Self::Tcp)
    }

    fn udp(s: &UdpSocket) -> std::io::Result<Self> {
        let copy = s.try_clone()?;
        copy.set_nonblocking(true)?;
        let seen = tokio::net::UdpSocket::from_std(copy);
        s.set_nonblocking(false)?;
        seen.map(Self::Udp)
    }

    async fn readable(&self) -> std::io::Result<()> {
        match self {
            Self::Tcp(s) => s.readable().await,
            Self::Udp(s) => s.readable().await,
        }
    }
}

struct Sock {
    s: UdpSocket,
    v6: bool,
    /// `UdpOptions::broadcast`, and the socket option as it is now.
    broadcast: bool,
    broadcast_on: bool,
    groups: Vec<IpAddr>,
}

// ---------- serial ----------

/// What the reader of a port and the engine thread share.
#[derive(Default)]
struct Rx {
    buf: VecDeque<u8>,
    /// When the last byte came.
    last: Option<Instant>,
    /// Our own bytes, expected back from an adapter that echoes, and how many of them came. Those are
    /// held until all came: only a whole echo is dropped.
    echo: Vec<u8>,
    came: usize,
    /// Changes with each echo that is expected.
    round: u64,
    /// The reader ended.
    error: Option<AppError>,
    /// Tell when something is there.
    tell: Option<Arc<Notices>>,
}

impl Rx {
    fn something(&self) -> bool {
        !self.buf.is_empty() || self.error.is_some()
    }

    /// Bytes from the line: our own echo goes; `false`: too much waits unread.
    fn take_in(&mut self, data: &[u8], now: Instant) -> bool {
        self.last = Some(now);
        for b in data {
            // what is held back as an echo counts: it may turn out to be none
            if self.buf.len() + self.came >= MAX_SERIAL_BYTES {
                return false;
            }
            match self.echo.get(self.came) {
                Some(e) if e == b => {
                    self.came += 1;
                    if self.came == self.echo.len() {
                        self.expect(&[]);
                    }
                }
                other => {
                    // not what we sent: another sender, or no echo at all
                    if other.is_some() {
                        self.no_echo();
                    }
                    self.buf.push_back(*b);
                }
            }
        }
        true
    }

    /// `sent` goes out: its echo may come back.
    fn expect(&mut self, sent: &[u8]) {
        self.echo.clear();
        self.echo.extend_from_slice(sent);
        self.came = 0;
        self.round = self.round.wrapping_add(1);
    }

    /// The echo of which a part is here, while its rest is awaited.
    fn part(&self) -> Option<u64> {
        (self.came > 0).then_some(self.round)
    }

    /// The rest of the echo `part` did not come. A write since then has an echo of its own.
    fn rest_missing(&mut self, part: Option<u64>) {
        if part == Some(self.round) {
            self.no_echo();
        }
    }

    /// What came as the echo was none: the app gets it.
    fn no_echo(&mut self) {
        let came = self.echo.get(..self.came).unwrap_or_default();
        self.buf.extend(came);
        self.expect(&[]);
    }

    fn fail(&mut self, e: AppError) {
        self.no_echo();
        self.error.get_or_insert(e);
    }
}

type Shared = Arc<(Mutex<Rx>, Condvar)>;

struct Port {
    tty: TTYPort,
    settings: SerialSettings,
    /// The device has `settings`: not so after a change that failed half way.
    known: bool,
    rx: Shared,
    reader: AbortHandle,
    /// Ends when the reader has dropped its side of the port.
    gone: mpsc::Receiver<()>,
    /// When our last byte left the line.
    sent: Option<Instant>,
}

impl Drop for Port {
    fn drop(&mut self) {
        // The reader holds the device too: it is free only when both are closed.
        self.reader.abort();
        wait_closed(&self.gone);
    }
}

/// The serial devices of this host that a link may be given.
pub fn serial_devices() -> Vec<String> {
    let all = serialport::available_ports().unwrap_or_default();
    all.into_iter()
        .map(|p| p.port_name)
        .filter(|p| serial_path_ok(p))
        .collect()
}

fn device_error(path: &str, e: &std::io::Error) -> AppError {
    let status = match e.kind() {
        std::io::ErrorKind::NotFound => Status::Disconnected,
        std::io::ErrorKind::PermissionDenied => Status::PermissionDenied,
        _ => Status::InternalError,
    };
    err(status, format!("{path}: {e}"))
}

/// Opens a serial device of this host for one user.
fn open_device(path: &str, s: &SerialSettings) -> Result<TTYPort, AppError> {
    let dev = device_of(path).map_err(|e| device_error(path, &e))?;
    TTYPort::open(&builder(&dev, s)).map_err(|e| serial_error(&dev, &e))
}

fn serial_error(what: &str, e: &serialport::Error) -> AppError {
    use serialport::ErrorKind as K;
    let status = match e.kind() {
        // serialport's word for a port another has open (`TIOCEXCL`, `flock`)
        K::NoDevice => Status::Busy,
        K::InvalidInput => Status::InvalidParameter,
        K::Io(std::io::ErrorKind::PermissionDenied) => Status::PermissionDenied,
        K::Io(_) => Status::Disconnected,
        K::Unknown => Status::InternalError,
    };
    err(status, format!("{what}: {e}"))
}

fn data_bits(n: u8) -> serialport::DataBits {
    match n {
        5 => serialport::DataBits::Five,
        6 => serialport::DataBits::Six,
        7 => serialport::DataBits::Seven,
        _ => serialport::DataBits::Eight,
    }
}

fn stop_bits(n: u8) -> serialport::StopBits {
    if n == 2 {
        serialport::StopBits::Two
    } else {
        serialport::StopBits::One
    }
}

fn parity(p: Parity) -> serialport::Parity {
    match p {
        Parity::None => serialport::Parity::None,
        Parity::Even => serialport::Parity::Even,
        Parity::Odd => serialport::Parity::Odd,
    }
}

fn flow(f: Flow) -> serialport::FlowControl {
    match f {
        Flow::None => serialport::FlowControl::None,
        Flow::Software => serialport::FlowControl::Software,
        Flow::Hardware => serialport::FlowControl::Hardware,
    }
}

/// A port with these settings, as `serialport` wants them. Public for a [`SerialOpener`].
pub fn builder(path: &str, s: &SerialSettings) -> serialport::SerialPortBuilder {
    serialport::new(path, s.baud)
        .data_bits(data_bits(s.data_bits))
        .parity(parity(s.parity))
        .stop_bits(stop_bits(s.stop_bits))
        .flow_control(flow(s.flow))
}

fn check_settings(s: &SerialSettings) -> Result<(), AppError> {
    let rs = s.rs485.unwrap_or_default();
    if s.baud == 0 {
        return Err(invalid("baud: more than 0"));
    }
    if !(5..=8).contains(&s.data_bits) {
        return Err(invalid("data_bits: 5 to 8"));
    }
    if !(1..=2).contains(&s.stop_bits) {
        return Err(invalid("stop_bits: 1 or 2"));
    }
    if [s.quiet_us, rs.before_us, rs.after_us]
        .iter()
        .any(|t| *t > MAX_LINE_US)
    {
        return Err(invalid(format!(
            "a time on the line: at most {MAX_LINE_US} µs"
        )));
    }
    Ok(())
}

/// `n` characters on the line: a start bit, the data bits, a parity bit, the stop bits.
fn on_line(s: &SerialSettings, n: usize) -> Duration {
    let bits =
        1 + u64::from(s.data_bits) + u64::from(s.parity != Parity::None) + u64::from(s.stop_bits);
    let nanos = bits.saturating_mul(1_000_000_000) / u64::from(s.baud.max(1));
    Duration::from_nanos(nanos.saturating_mul(n as u64))
}

/// Give the device `s`; `old`: what it has, when that is known.
fn set_all(
    tty: &mut TTYPort,
    old: Option<SerialSettings>,
    s: &SerialSettings,
) -> Result<(), AppError> {
    let set = |r: serialport::Result<()>| r.map_err(|e| serial_error("settings", &e));
    if old.map(|o| o.baud) != Some(s.baud) {
        set(tty.set_baud_rate(s.baud))?;
    }
    if old.map(|o| o.data_bits) != Some(s.data_bits) {
        set(tty.set_data_bits(data_bits(s.data_bits)))?;
    }
    if old.map(|o| o.parity) != Some(s.parity) {
        set(tty.set_parity(parity(s.parity)))?;
    }
    if old.map(|o| o.stop_bits) != Some(s.stop_bits) {
        set(tty.set_stop_bits(stop_bits(s.stop_bits)))?;
    }
    if old.map(|o| o.flow) != Some(s.flow) {
        set(tty.set_flow_control(flow(s.flow)))?;
    }
    if let Some(level) = s.rs485.and_then(|r| r.rts_when_sending) {
        tty.set_rts(!level)?;
    }
    Ok(())
}

fn clear_device(tty: &mut TTYPort, input: bool, output: bool) -> Result<(), AppError> {
    let what = match (input, output) {
        (true, true) => ClearBuffer::All,
        (true, false) => ClearBuffer::Input,
        (false, true) => ClearBuffer::Output,
        (false, false) => return Ok(()),
    };
    tty.clear(what).map_err(|e| serial_error("clear", &e))
}

fn set_lines(tty: &mut TTYPort, rts: Option<bool>, dtr: Option<bool>) -> Result<(), AppError> {
    if let Some(l) = rts {
        tty.set_rts(l)?;
    }
    if let Some(l) = dtr {
        tty.write_data_terminal_ready(l)
            .map_err(|e| serial_error("DTR", &e))?;
    }
    Ok(())
}

fn lines(t: &mut TTYPort) -> Result<ModemLines, AppError> {
    let get = |r: serialport::Result<bool>| r.map_err(|e| serial_error("lines", &e));
    Ok(ModemLines {
        cts: get(t.read_clear_to_send())?,
        dsr: get(t.read_data_set_ready())?,
        ri: get(t.read_ring_indicator())?,
        cd: get(t.read_carrier_detect())?,
    })
}

/// A break of `ms`, at most `left`; `pause` waits.
fn break_for(
    tty: &mut TTYPort,
    ms: u32,
    left: Duration,
    pause: &mut dyn FnMut(Duration) -> bool,
) -> Result<(), AppError> {
    if ms > MAX_BREAK_MS {
        return Err(invalid(format!("break: at most {MAX_BREAK_MS} ms")));
    }
    let hold = Duration::from_millis(ms.into());
    if hold > left {
        return Err(err(Status::Timeout, "break: longer than the call"));
    }
    tty.set_break().map_err(|e| serial_error("break", &e))?;
    pause(hold);
    tty.clear_break().map_err(|e| serial_error("break", &e))
}

/// What a write needs of a port; a test looks at the order.
trait Line {
    fn set_rts(&mut self, level: bool) -> Result<(), AppError>;
    /// Give all of `data` to the driver before `end`.
    fn put(&mut self, data: &[u8], end: Instant) -> Result<(), AppError>;
    /// Bytes the driver has not sent.
    fn waiting(&self) -> usize;
    fn give_up(&mut self);
    /// Wait on the line's own time; `false`: the write is to end now.
    fn rest(&mut self, d: Duration) -> bool {
        std::thread::sleep(d);
        true
    }
}

impl Line for TTYPort {
    fn set_rts(&mut self, level: bool) -> Result<(), AppError> {
        self.write_request_to_send(level)
            .map_err(|e| serial_error("RTS", &e))
    }

    fn put(&mut self, data: &[u8], end: Instant) -> Result<(), AppError> {
        let mut off = 0;
        while off < data.len() {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(err(Status::Timeout, "serial write: timeout"));
            }
            SerialPort::set_timeout(self, left).map_err(|e| serial_error("serial write", &e))?;
            match self.write(data.get(off..).unwrap_or_default()) {
                Ok(n) => off += n,
                Err(e) if timed_out(&e) || e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => return Err(err(Status::Disconnected, format!("serial write: {e}"))),
            }
        }
        Ok(())
    }

    fn waiting(&self) -> usize {
        // a device that cannot say has the time on the line only
        self.bytes_to_write()
            .map_or(0, |n| usize::try_from(n).unwrap_or(usize::MAX))
    }

    fn give_up(&mut self) {
        if let Err(e) = self.clear(ClearBuffer::Output) {
            debug!("what was not sent stays in the port: {e}");
        }
    }
}

/// A write that its caller left.
fn over() -> AppError {
    err(Status::Timeout, "serial write: the call is over")
}

/// One write: the line turned, the bytes out of the UART, the line turned back whatever happened.
fn send_on(
    line: &mut impl Line,
    s: &SerialSettings,
    data: &[u8],
    end: Instant,
) -> Result<(), AppError> {
    let rs = s.rs485.unwrap_or_default();
    if let Some(level) = rs.rts_when_sending {
        line.set_rts(level)?;
    }
    let go = rs.before_us == 0 || line.rest(Duration::from_micros(rs.before_us.into()));
    let sent = match go {
        true => send_all(line, s, data, end),
        false => Err(over()),
    };
    if sent.is_err() {
        line.give_up();
    }
    if let Some(level) = rs.rts_when_sending {
        line.rest(Duration::from_micros(rs.after_us.into()));
        let back = line.set_rts(!level);
        sent?;
        return back;
    }
    sent
}

fn send_all(
    line: &mut impl Line,
    s: &SerialSettings,
    data: &[u8],
    end: Instant,
) -> Result<(), AppError> {
    let late = || err(Status::Timeout, "serial write: timeout");
    let started = Instant::now();
    line.put(data, end)?;
    // The driver has the bytes, not the wire: until the driver is empty, and at least the time
    // that the characters take, because a UART and a USB adapter have a buffer of their own.
    let out = started + on_line(s, data.len());
    loop {
        let now = Instant::now();
        let wait = if line.waiting() > 0 {
            on_line(s, 1).max(Duration::from_micros(100))
        } else if now < out {
            out - now
        } else {
            return Ok(());
        };
        if now + wait > end {
            line.rest(end.saturating_duration_since(now));
            return Err(late());
        }
        if !line.rest(wait) {
            return Err(over());
        }
    }
}

/// The reader's side of a port. The fields drop in this order: who waits for the end of `_open`
/// finds the device closed on this side.
struct Side {
    port: tokio_serial::SerialStream,
    _open: mpsc::Sender<()>,
}

/// Reads the port until it ends, so that input is held for a slow app and the time of each byte is
/// known.
async fn read_port(mut side: Side, rx: Shared, h: Handle) {
    let mut chunk = [0u8; 4096];
    loop {
        let part = lock(&rx.0).part();
        // the rest of an echo comes at once; without it this was an answer that begins the same
        let wait = part.map_or(Duration::MAX, |_| ECHO_WAIT);
        let got = tokio::time::timeout(wait, side.port.read(&mut chunk)).await;
        let now = Instant::now();
        let mut r = lock(&rx.0);
        match got {
            Err(_elapsed) => r.rest_missing(part),
            Ok(Ok(0)) => r.fail(err(Status::Disconnected, "the serial port is gone")),
            Ok(Ok(n)) => {
                if !r.take_in(chunk.get(..n).unwrap_or_default(), now) {
                    r.buf.clear();
                    r.fail(err(
                        Status::ResourceExhausted,
                        format!("more than {MAX_SERIAL_BYTES} bytes unread: the port is closed"),
                    ));
                }
            }
            Ok(Err(e)) => r.fail(err(Status::Disconnected, format!("serial read: {e}"))),
        }
        let end = r.error.is_some();
        if r.something() {
            // with the lock: who ends this watch gets no notice of it afterwards
            if let Some(t) = r.tell.take() {
                t.tell(h);
            }
        }
        drop(r);
        rx.1.notify_all();
        if end {
            return;
        }
    }
}

// ---------- the table ----------

/// The time an operation may take: `ms` cut to `left`, the time left in the call.
fn until(ms: u32, left: Duration) -> Instant {
    Instant::now() + Duration::from_millis(ms.into()).min(left)
}

fn udp_error(what: &str, e: &std::io::Error) -> AppError {
    use std::io::ErrorKind as K;
    let status = match e.kind() {
        K::WouldBlock | K::TimedOut => Status::Timeout,
        K::PermissionDenied => Status::PermissionDenied,
        K::AddrInUse => Status::Busy,
        K::AddrNotAvailable | K::InvalidInput => Status::InvalidParameter,
        _ => Status::Disconnected,
    };
    err(status, format!("{what}: {e}"))
}

/// An error that belongs to an earlier datagram: a peer answered "port unreachable". One dead
/// peer does not break a socket that serves many.
fn of_a_peer(e: &std::io::Error) -> bool {
    matches!(
        e.kind(),
        std::io::ErrorKind::ConnectionRefused
            | std::io::ErrorKind::ConnectionReset
            | std::io::ErrorKind::Interrupted
    )
}

impl IoTable {
    pub fn new(setup: IoSetup) -> Self {
        let notices = setup.ready.clone().map(|send| {
            Arc::new(Notices {
                send,
                turn: Mutex::default(),
            })
        });
        Self {
            next: setup.after,
            setup,
            notices,
            rt: tokio::runtime::Handle::try_current().ok(),
            socks: HashMap::new(),
            ports: HashMap::new(),
            watches: HashMap::new(),
            answers: VecDeque::new(),
            buf: Vec::new(),
            lookups: Arc::new(()),
        }
    }

    /// The number of the last handle.
    pub fn last(&self) -> u32 {
        self.next
    }

    /// The descriptor of an open socket.
    pub fn fd(&self, h: Handle) -> Option<BorrowedFd<'_>> {
        self.socks.get(&h.0).map(|s| s.s.as_fd())
    }

    /// Open sockets and ports; the caller adds its connections.
    pub fn count(&self) -> usize {
        self.socks.len() + self.ports.len()
    }

    /// A handle for a new connection, socket or port. A number is not used twice in the life of
    /// a link, so a late notice never meets another handle.
    pub fn next_id(&mut self) -> u32 {
        self.next = self.next.wrapping_add(1);
        self.next
    }

    /// The instance is gone: everything closes.
    pub(crate) fn clear(&mut self) {
        self.watches.clear();
        self.socks.clear();
        self.ports.clear();
        self.answers.clear();
        if let Some(n) = &self.notices {
            n.clear();
        }
    }

    /// Room for one more handle beside `conns` connections.
    pub fn room(&self, conns: usize) -> Result<(), AppError> {
        if conns + self.count() >= MAX_CONNS {
            return Err(err(
                Status::ResourceExhausted,
                format!("at most {MAX_CONNS} connections, sockets and ports"),
            ));
        }
        Ok(())
    }

    // ----- datagrams -----

    fn sock(&mut self, s: SockId) -> Result<&mut Sock, AppError> {
        if !self.setup.uses.udp {
            return Err(no_udp());
        }
        self.socks
            .get_mut(&s.0)
            .ok_or_else(|| err(Status::NotFound, format!("no socket {}", s.0)))
    }

    /// The peers that a person typed for datagrams.
    fn udp_peers(&self) -> impl Iterator<Item = &Peer> {
        self.setup.peers.iter().filter(|p| p.over == Over::Udp)
    }

    /// A turn for one more lookup of a name; the resolver holds it until it ends.
    fn lookup(&self) -> Result<Arc<()>, AppError> {
        if Arc::strong_count(&self.lookups) > MAX_LOOKUPS {
            return Err(err(
                Status::ResourceExhausted,
                format!("at most {MAX_LOOKUPS} names at once"),
            ));
        }
        Ok(self.lookups.clone())
    }

    /// Datagrams may go to `ip:port`: a `udp:` entry, or the answer for a granted name.
    fn may_send(&self, ip: IpAddr, port: u16) -> bool {
        let plain = ip.to_canonical();
        let typed = |p: &Peer| p.port == port && p.ip() == Some(plain);
        self.setup.policy.udp_send(ip, port)
            || self.udp_peers().any(typed)
            || self.answers.contains(&(plain, port))
    }

    /// `ip` is a peer of this link, on whatever port.
    fn known(&self, ip: IpAddr) -> bool {
        let plain = ip.to_canonical();
        self.setup.policy.udp_from(ip)
            || self.udp_peers().any(|p| p.ip() == Some(plain))
            || self.answers.iter().any(|(a, _)| *a == plain)
    }

    pub fn udp_bind(&mut self, o: &UdpOptions, conns: usize) -> Result<SockId, AppError> {
        if !self.setup.uses.udp {
            return Err(no_udp());
        }
        self.room(conns)?;
        if !self.setup.policy.udp_bind(o.port) {
            return Err(err(
                Status::PermissionDenied,
                format!("udp:bind:{} is not in the link's net list", o.port),
            ));
        }
        if o.broadcast && !self.setup.policy.udp_broadcast(None) {
            return Err(err(
                Status::PermissionDenied,
                "no udp:broadcast:<port> in the link's net list",
            ));
        }
        let ip = o.addr.unwrap_or(if o.ipv6 {
            Ipv6Addr::UNSPECIFIED.into()
        } else {
            Ipv4Addr::UNSPECIFIED.into()
        });
        let at = SocketAddr::new(ip, o.port);
        let s = open_udp(at, o.reuse).map_err(|e| udp_error(&format!("bind {at}"), &e))?;
        let id = self.next_id();
        self.socks.insert(
            id,
            Sock {
                s,
                v6: ip.is_ipv6(),
                broadcast: o.broadcast,
                broadcast_on: false,
                groups: Vec::new(),
            },
        );
        Ok(SockId(id))
    }

    pub fn udp_local_addr(&mut self, s: SockId) -> Result<(IpAddr, u16), AppError> {
        let a = self
            .sock(s)?
            .s
            .local_addr()
            .map_err(|e| udp_error("local address", &e))?;
        Ok((a.ip(), a.port()))
    }

    pub fn udp_route(&mut self, addr: IpAddr) -> Result<IpAddr, AppError> {
        if !self.setup.uses.udp {
            return Err(no_udp());
        }
        if !self.known(addr) {
            return Err(err(
                Status::PermissionDenied,
                format!("{addr} is not in the link's net list"),
            ));
        }
        let any: IpAddr = if addr.is_ipv6() {
            Ipv6Addr::UNSPECIFIED.into()
        } else {
            Ipv4Addr::UNSPECIFIED.into()
        };
        // `connect` of a datagram socket sends nothing: it only looks the route up
        UdpSocket::bind(SocketAddr::new(any, 0))
            .and_then(|s| s.connect(SocketAddr::new(addr, 9)).map(|()| s))
            .and_then(|s| s.local_addr())
            .map(|a| a.ip())
            .map_err(|e| udp_error(&format!("route to {addr}"), &e))
    }

    pub fn udp_resolve(
        &mut self,
        host: &str,
        ms: u32,
        left: Duration,
    ) -> Result<Vec<IpAddr>, AppError> {
        if !self.setup.uses.udp {
            return Err(no_udp());
        }
        let ports = self.setup.policy.udp_name_ports(host);
        let name = name_of(host);
        let typed: Vec<u16> = self
            .udp_peers()
            .filter(|p| matches!(&p.host, PeerHost::Name(n) if *n == name))
            .map(|p| p.port)
            .collect();
        if ports.is_empty() && typed.is_empty() {
            return Err(err(
                Status::PermissionDenied,
                format!("udp:{host}:<port> is not in the link's net list"),
            ));
        }
        let wait = Duration::from_millis(ms.max(1).into()).min(left);
        let held = self.lookup()?;
        let found = resolve_with(host, 0, wait, held)?;
        self.admit(host, &ports, &typed, found.into_iter().map(|a| a.ip()))
    }

    /// Of the addresses that DNS gave for a granted name, those the link may use: public ones,
    /// which are remembered for the ports of the name's entries, and those that an address entry
    /// covers anyway. Whoever answers for the name cannot open the host or its LAN (NET-1). A name
    /// that a person typed as the address of a device (`typed`: its ports) may be private too:
    /// that is where devices are.
    fn admit(
        &mut self,
        host: &str,
        ports: &[u16],
        typed: &[u16],
        found: impl Iterator<Item = IpAddr>,
    ) -> Result<Vec<IpAddr>, AppError> {
        let mut out: Vec<IpAddr> = Vec::new();
        for ip in found.map(|ip| ip.to_canonical()).take(MAX_ANSWERS) {
            if out.contains(&ip) {
                continue;
            }
            let ports = if NetPolicy::public(ip) { ports } else { &[] };
            let typed = if NetPolicy::ordinary(ip) { typed } else { &[] };
            if !(ports.is_empty() && typed.is_empty()) {
                for port in ports.iter().chain(typed) {
                    self.answers.retain(|a| *a != (ip, *port));
                    self.answers.push_back((ip, *port));
                }
            } else if !self.setup.policy.udp_from(ip) {
                continue;
            }
            out.push(ip);
        }
        while self.answers.len() > MAX_ANSWERS {
            self.answers.pop_front();
        }
        if out.is_empty() {
            return Err(err(
                Status::PermissionDenied,
                match typed.is_empty() {
                    true => {
                        format!("{host} has no public address, and no udp: entry names its address")
                    }
                    false => format!(
                        "{host} is a special address (loopback, link-local, …), and no udp: entry \
                         names it"
                    ),
                },
            ));
        }
        Ok(out)
    }

    pub fn udp_send(
        &mut self,
        s: SockId,
        addr: IpAddr,
        port: u16,
        data: &[u8],
        left: Duration,
    ) -> Result<(), AppError> {
        let limited = addr == IpAddr::V4(Ipv4Addr::BROADCAST);
        let granted = self.may_send(addr, port);
        let casts = self.setup.policy.udp_broadcast(Some(port));
        let sock = self.sock(s)?;
        if data.len() > MAX_DATAGRAM {
            return Err(invalid(format!("a datagram: at most {MAX_DATAGRAM} bytes")));
        }
        let broadcast = sock.broadcast && casts;
        if !(granted || (limited && broadcast)) {
            return Err(err(
                Status::PermissionDenied,
                format!("udp:{addr}:{port} is not in the link's net list"),
            ));
        }
        if addr.is_ipv6() != sock.v6 {
            return Err(invalid(format!(
                "{addr}: the socket is of the other family"
            )));
        }
        // The kernel knows the broadcast addresses of its interfaces, the host does not: the
        // socket may send one only while it sends to a port with a `udp:broadcast` entry.
        if sock.broadcast_on != broadcast {
            sock.s
                .set_broadcast(broadcast)
                .map_err(|e| udp_error("broadcast", &e))?;
            sock.broadcast_on = broadcast;
        }
        let to = SocketAddr::new(addr, port);
        let end = Instant::now() + left;
        // a receive that did not wait left the socket so
        sock.s
            .set_nonblocking(false)
            .map_err(|e| udp_error("send", &e))?;
        loop {
            let wait = end.saturating_duration_since(Instant::now());
            sock.s
                .set_write_timeout(Some(wait.max(Duration::from_millis(1))))
                .map_err(|e| udp_error("send", &e))?;
            match sock.s.send_to(data, to) {
                Ok(_) => return Ok(()),
                Err(e) if of_a_peer(&e) && Instant::now() < end => {}
                Err(e) => return Err(udp_error(&format!("send to {to}"), &e)),
            }
        }
    }

    pub fn udp_recv(
        &mut self,
        s: SockId,
        max: u32,
        ms: u32,
        left: Duration,
    ) -> Result<Option<Datagram>, AppError> {
        let end = until(ms, left);
        let max = usize::try_from(max).map_or(MAX_DATAGRAM, |m| m.min(MAX_DATAGRAM));
        let sock = self.sock(s)?;
        // a handle of its own, so the grants can be asked while it is read
        sock.s
            .set_nonblocking(ms == 0)
            .map_err(|e| udp_error("receive", &e))?;
        // one byte more than a datagram may have tells a longer one
        let mut buf = std::mem::take(&mut self.buf);
        buf.resize(MAX_DATAGRAM + 1, 0);
        let got = self.next_datagram(s, max, ms, end, &mut buf);
        self.buf = buf;
        got
    }

    /// The next datagram of a known sender, read through `buf`.
    fn next_datagram(
        &mut self,
        s: SockId,
        max: usize,
        ms: u32,
        end: Instant,
        buf: &mut [u8],
    ) -> Result<Option<Datagram>, AppError> {
        let mut drops = 0;
        loop {
            let wait = end.saturating_duration_since(Instant::now());
            if ms > 0 && wait.is_zero() {
                return Ok(None);
            }
            let sock = self.sock(s)?;
            if ms > 0 {
                sock.s
                    .set_read_timeout(Some(wait.max(Duration::from_millis(1))))
                    .map_err(|e| udp_error("receive", &e))?;
            }
            let (n, from) = match sock.s.recv_from(buf) {
                Ok(r) => r,
                Err(e) if timed_out(&e) => return Ok(None),
                Err(e) if of_a_peer(&e) => {
                    drops += 1;
                    if ms == 0 && drops >= MAX_DROPS {
                        return Ok(None);
                    }
                    continue;
                }
                Err(e) => return Err(udp_error("receive", &e)),
            };
            if !self.known(from.ip()) {
                let total = self.setup.dropped.fetch_add(1, Ordering::Relaxed) + 1;
                if total.is_power_of_two() {
                    warn!(from = %from.ip(), total, "a datagram from outside the link's net list was dropped");
                }
                drops += 1;
                if ms == 0 && drops >= MAX_DROPS {
                    return Ok(None);
                }
                continue;
            }
            let truncated = n > max;
            let data = buf.get(..n.min(max)).unwrap_or_default().to_vec();
            return Ok(Some(Datagram {
                addr: from.ip(),
                port: from.port(),
                data,
                truncated,
            }));
        }
    }

    pub fn udp_join(
        &mut self,
        s: SockId,
        group: IpAddr,
        local: Option<IpAddr>,
    ) -> Result<(), AppError> {
        let granted = self.setup.policy.udp_group(group);
        let sock = self.sock(s)?;
        if !granted {
            return Err(err(
                Status::PermissionDenied,
                format!("udp:{group}:<port> is not in the link's net list"),
            ));
        }
        if sock.groups.contains(&group) {
            return Ok(());
        }
        if sock.groups.len() >= MAX_GROUPS {
            return Err(err(
                Status::ResourceExhausted,
                format!("at most {MAX_GROUPS} groups per socket"),
            ));
        }
        let raw = socket2::SockRef::from(&sock.s);
        match (group, local) {
            (IpAddr::V4(g), None) if !sock.v6 => raw.join_multicast_v4(&g, &Ipv4Addr::UNSPECIFIED),
            // what the socket sends to groups leaves on the same interface
            (IpAddr::V4(g), Some(IpAddr::V4(l))) if !sock.v6 => raw
                .join_multicast_v4(&g, &l)
                .and_then(|()| raw.set_multicast_if_v4(&l)),
            (IpAddr::V6(g), None) if sock.v6 => raw.join_multicast_v6(&g, 0),
            (IpAddr::V6(_), Some(_)) => {
                return Err(invalid("local: only for an IPv4 group"));
            }
            _ => return Err(invalid(format!("{group}: another family"))),
        }
        .map_err(|e| udp_error(&format!("join {group}"), &e))?;
        sock.groups.push(group);
        Ok(())
    }

    pub fn udp_leave(
        &mut self,
        s: SockId,
        group: IpAddr,
        local: Option<IpAddr>,
    ) -> Result<(), AppError> {
        let sock = self.sock(s)?;
        let Some(at) = sock.groups.iter().position(|g| *g == group) else {
            return Err(err(Status::NotFound, format!("{group} was not joined")));
        };
        let raw = socket2::SockRef::from(&sock.s);
        match (group, local) {
            (IpAddr::V4(g), Some(IpAddr::V4(l))) => raw.leave_multicast_v4(&g, &l),
            (IpAddr::V4(g), _) => raw.leave_multicast_v4(&g, &Ipv4Addr::UNSPECIFIED),
            (IpAddr::V6(g), _) => raw.leave_multicast_v6(&g, 0),
        }
        .map_err(|e| udp_error(&format!("leave {group}"), &e))?;
        sock.groups.remove(at);
        Ok(())
    }

    pub fn udp_multicast(&mut self, s: SockId, ttl: u8, loopback: bool) -> Result<(), AppError> {
        let sock = self.sock(s)?;
        multicast(&socket2::SockRef::from(&sock.s), sock.v6, ttl, loopback)
            .map_err(|e| udp_error("multicast", &e))
    }

    pub fn udp_close(&mut self, s: SockId) {
        if self.socks.contains_key(&s.0) {
            self.unwatch(s.into());
            self.socks.remove(&s.0);
        }
    }

    // ----- serial ports -----

    fn port(&mut self, p: PortId) -> Result<&mut Port, AppError> {
        if !self.setup.uses.serial {
            return Err(no_serial());
        }
        self.ports
            .get_mut(&p.0)
            .ok_or_else(|| err(Status::NotFound, format!("no serial port {}", p.0)))
    }

    pub(crate) fn serial_names(&self) -> Vec<String> {
        if !self.setup.uses.serial {
            return Vec::new();
        }
        self.setup.serial.names().map(str::to_owned).collect()
    }

    pub(crate) fn serial_open(
        &mut self,
        name: &str,
        s: &SerialSettings,
        conns: usize,
    ) -> Result<PortId, AppError> {
        if !self.setup.uses.serial {
            return Err(no_serial());
        }
        let Some(path) = self.setup.serial.path(name) else {
            return Err(err(
                Status::PermissionDenied,
                format!("no serial port {name:?} is granted to this link (its param serial)"),
            ));
        };
        self.room(conns)?;
        if self.ports.len() >= MAX_SERIAL {
            return Err(err(
                Status::ResourceExhausted,
                format!("at most {MAX_SERIAL} serial ports"),
            ));
        }
        check_settings(s)?;
        let rt = self
            .rt
            .clone()
            .ok_or_else(|| err(Status::NotSupported, "serial: no runtime"))?;
        // the log has the device and the reason; the app gets its own name for the port only
        let named = |e: AppError| {
            warn!(port = name, error = %e, "serial port not opened");
            err(e.status, format!("{name}: {}", why_not_open(e.status)))
        };
        let mut tty = self.setup.opener.open(path, s).map_err(named)?;
        if let Some(level) = s.rs485.and_then(|r| r.rts_when_sending) {
            // the line listens from the start
            tty.set_rts(!level).map_err(named)?;
        }
        let id = self.next_id();
        let rx = Shared::default();
        let (tx, gone) = mpsc::channel::<()>();
        let reader = {
            let _in = rt.enter();
            let port = tty
                .try_clone_native()
                .and_then(tokio_serial::SerialStream::try_from)
                .map_err(|e| named(serial_error("reader", &e)))?;
            let side = Side { port, _open: tx };
            rt.spawn(read_port(side, rx.clone(), Handle(id)))
                .abort_handle()
        };
        self.ports.insert(
            id,
            Port {
                tty,
                settings: *s,
                known: true,
                rx,
                reader,
                gone,
                sent: None,
            },
        );
        Ok(PortId(id))
    }

    pub(crate) fn serial_configure(
        &mut self,
        p: PortId,
        s: &SerialSettings,
    ) -> Result<(), AppError> {
        let port = self.port(p)?;
        check_settings(s)?;
        let known = std::mem::replace(&mut port.known, false);
        let old = known.then_some(port.settings);
        set_all(&mut port.tty, old, s)?;
        port.settings = *s;
        port.known = true;
        Ok(())
    }

    pub(crate) fn serial_write(
        &mut self,
        p: PortId,
        data: &[u8],
        ms: u32,
        left: Duration,
    ) -> Result<(), AppError> {
        let end = until(ms, left);
        let port = self.port(p)?;
        if data.len() > MAX_SERIAL_BYTES {
            return Err(invalid(format!(
                "a write: at most {MAX_SERIAL_BYTES} bytes at a time"
            )));
        }
        let quiet = Duration::from_micros(port.settings.quiet_us.into());
        {
            let mut r = lock(&port.rx.0);
            loop {
                if let Some(e) = &r.error {
                    return Err(e.clone());
                }
                // an earlier write's echo is over when the line is silent again
                let free = r
                    .last
                    .max(port.sent)
                    .map_or_else(Instant::now, |t| t + quiet);
                let now = Instant::now();
                if quiet.is_zero() || free <= now {
                    break;
                }
                if free > end {
                    return Err(err(Status::Timeout, "serial write: the line is not silent"));
                }
                r = port
                    .rx
                    .1
                    .wait_timeout(r, free - now)
                    .unwrap_or_else(|p| p.into_inner())
                    .0;
            }
            r.no_echo();
            if port.settings.rs485.is_some_and(|x: Rs485| x.echo) {
                r.expect(data);
            }
        }
        let sent = send_on(&mut port.tty, &port.settings, data, end);
        port.sent = Some(Instant::now());
        sent
    }

    pub(crate) fn serial_recv(
        &mut self,
        p: PortId,
        max: u32,
        ms: u32,
        gap_us: u32,
        left: Duration,
    ) -> Result<Vec<u8>, AppError> {
        let call_end = Instant::now() + left;
        let first = until(ms, left);
        let port = self.port(p)?;
        if gap_us > MAX_LINE_US {
            return Err(invalid(format!("gap_us: at most {MAX_LINE_US}")));
        }
        let max = usize::try_from(max).map_or(MAX_SERIAL_BYTES, |m| m.min(MAX_SERIAL_BYTES));
        let gap = Duration::from_micros(gap_us.into());
        let mut r = lock(&port.rx.0);
        loop {
            let now = Instant::now();
            // what waits for: the first byte, or the end of the frame
            let next = if r.buf.is_empty() {
                if let Some(e) = &r.error {
                    return Err(e.clone());
                }
                if now >= first {
                    return Ok(Vec::new());
                }
                first
            } else {
                let over = r.last.map_or(now, |t| t + gap);
                if gap.is_zero() || r.buf.len() >= max || over <= now || r.error.is_some() {
                    let n = max.min(r.buf.len());
                    return Ok(r.buf.drain(..n).collect());
                }
                if now >= call_end {
                    // the frame has not ended: it stays for the next call
                    return Err(err(
                        Status::Timeout,
                        "serial receive: the line is not silent",
                    ));
                }
                over.min(call_end)
            };
            r = port
                .rx
                .1
                .wait_timeout(r, next.saturating_duration_since(now))
                .unwrap_or_else(|p| p.into_inner())
                .0;
        }
    }

    pub(crate) fn serial_clear(
        &mut self,
        p: PortId,
        input: bool,
        output: bool,
    ) -> Result<(), AppError> {
        let port = self.port(p)?;
        clear_device(&mut port.tty, input, output)?;
        if input {
            let mut r = lock(&port.rx.0);
            r.no_echo();
            r.buf.clear();
        }
        Ok(())
    }

    pub(crate) fn serial_set_lines(
        &mut self,
        p: PortId,
        rts: Option<bool>,
        dtr: Option<bool>,
    ) -> Result<(), AppError> {
        set_lines(&mut self.port(p)?.tty, rts, dtr)
    }

    pub(crate) fn serial_lines(&mut self, p: PortId) -> Result<ModemLines, AppError> {
        lines(&mut self.port(p)?.tty)
    }

    pub(crate) fn serial_break(
        &mut self,
        p: PortId,
        ms: u32,
        left: Duration,
    ) -> Result<(), AppError> {
        let port = self.port(p)?;
        break_for(&mut port.tty, ms, left, &mut |d| {
            std::thread::sleep(d);
            true
        })
    }

    pub(crate) fn serial_close(&mut self, p: PortId) {
        if self.ports.contains_key(&p.0) {
            self.unwatch(p.into());
            self.ports.remove(&p.0);
        }
    }

    // ----- readiness -----

    /// Watch `h`. `conn`: it is a connection; `true`: it has data already that its socket does
    /// not show (TLS).
    pub(crate) fn watch(
        &mut self,
        h: Handle,
        conn: Option<(&TcpStream, bool)>,
    ) -> Result<(), AppError> {
        let (Some(notices), Some(rt)) = (self.notices.clone(), self.rt.clone()) else {
            return Err(err(Status::NotSupported, "watch: this host has none"));
        };
        let open = conn.is_some() || self.socks.contains_key(&h.0) || self.ports.contains_key(&h.0);
        if !open {
            return Err(err(Status::NotFound, format!("no handle {}", h.0)));
        }
        if notices.told(h) {
            // its notice is on the way; the task that told it, if any, has ended
            self.watches.entry(h.0).or_insert(None);
            return Ok(());
        }
        if let Some(port) = self.ports.get(&h.0) {
            let mut r = lock(&port.rx.0);
            let now = r.something();
            r.tell = (!now).then(|| notices.clone());
            drop(r);
            self.watches.insert(h.0, None);
            if now {
                notices.tell(h);
            }
            return Ok(());
        }
        if let Some((_, true)) = conn {
            self.unwatch(h);
            self.watches.insert(h.0, None);
            notices.tell(h);
            return Ok(());
        }
        if self.watches.contains_key(&h.0) {
            // its task waits, or has told it just now
            return Ok(());
        }
        // registered anew, so what came before is seen
        let _in = rt.enter();
        let seen = match (conn, self.socks.get(&h.0)) {
            (Some((c, _)), _) => Seen::tcp(c),
            (None, Some(s)) => Seen::udp(&s.s),
            (None, None) => return Err(err(Status::NotFound, format!("no handle {}", h.0))),
        }
        .map_err(|e| err(Status::InternalError, format!("watch: {e}")))?;
        let (open, gone) = mpsc::channel::<()>();
        let task = rt
            .spawn(async move {
                // tuple fields drop in order: the descriptor, then the word that it is closed
                let held = (seen, open);
                if let Err(e) = held.0.readable().await {
                    debug!("watch: {e}");
                }
                // before that word: who ended this watch gets no notice of it afterwards
                notices.tell(h);
                drop(held);
            })
            .abort_handle();
        self.watches.insert(h.0, Some(Waiter { task, gone }));
        Ok(())
    }

    pub(crate) fn watched(&self, h: Handle) -> bool {
        self.watches.contains_key(&h.0)
    }

    #[cfg(test)]
    fn watches(&self) -> usize {
        self.watches.len()
    }

    /// Notices that wait for their turn.
    #[cfg(test)]
    fn waiting(&self) -> usize {
        self.notices
            .as_ref()
            .map_or(0, |n| lock(&n.turn).next.len())
    }

    pub(crate) fn unwatch(&mut self, h: Handle) {
        self.watches.remove(&h.0);
        if let Some(p) = self.ports.get(&h.0) {
            lock(&p.rx.0).tell = None;
        }
        if let Some(n) = &self.notices {
            n.drop_waiting(h);
        }
    }

    /// The notice of `h` is about to be given to the app: `false` when it does not watch `h` any more.
    pub(crate) fn take_ready(&mut self, h: Handle) -> bool {
        let watched = self.watches.remove(&h.0).is_some();
        if let Some(n) = &self.notices {
            n.delivered(h);
        }
        watched
    }
}

/// What the app is told of a port that did not open. The path stays out of it: it is the site's.
fn why_not_open(s: Status) -> &'static str {
    match s {
        Status::Busy => "the serial port is open already",
        Status::PermissionDenied => {
            "the broker may not open this device (its rights on the system, or no serial port)"
        }
        Status::Disconnected => "the serial device is not there",
        Status::InvalidParameter => "the port does not take these settings",
        _ => "the serial port did not open",
    }
}

fn multicast(s: &socket2::Socket, v6: bool, ttl: u8, loopback: bool) -> std::io::Result<()> {
    if v6 {
        s.set_multicast_hops_v6(ttl.into())?;
        s.set_multicast_loop_v6(loopback)
    } else {
        s.set_multicast_ttl_v4(ttl.into())?;
        s.set_multicast_loop_v4(loopback)
    }
}

/// A bound socket that hears only the groups it joined itself.
fn open_udp(at: SocketAddr, reuse: bool) -> std::io::Result<UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let s = Socket::new(Domain::for_address(at), Type::DGRAM, Some(Protocol::UDP))?;
    if at.is_ipv6() {
        s.set_only_v6(true)?;
    }
    if reuse {
        s.set_reuse_address(true)?;
        s.set_reuse_port(true)?;
    }
    #[cfg(target_os = "linux")]
    if at.is_ipv6() {
        s.set_multicast_all_v6(false)?;
    } else {
        s.set_multicast_all_v4(false)?;
    }
    multicast(&s, at.is_ipv6(), 1, false)?;
    s.bind(&at.into())?;
    Ok(s.into())
}

#[cfg(test)]
mod tests;
