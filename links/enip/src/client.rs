//! One EtherNet/IP session: TCP, `RegisterSession`, and CIP requests to
//! the targets behind it, connected (a class 3 connection per route,
//! opened by Large Forward Open or Forward Open) or unconnected
//! (Unconnected Send).
//!
//! The framework may drop any operation at its bound, so the session is
//! cancel-safe: bytes are read into a buffer that outlives the
//! operation, whole packets are taken from it, and a reply that does not
//! answer the current request (another sender context, another sequence
//! count) is dropped and counted. A request cut while it was being sent
//! leaves the stream in an unknown state: the next request reports a
//! broken transport and the framework reconnects. When the session is
//! dropped, a task closes its connections (Forward Close) and the
//! session (best effort, bounded).

use crate::cip::{self, CipError, ConnSerial, ForwardOpen, Opened};
use crate::encap::{self, Packet};
use crate::path;
use std::collections::BTreeMap;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tracing::debug;
use wyrm_driver_api::{DriverError, Outcome, Outcomes};
use wyrm_link_io::{Instant, TcpStream};

wyrm_core::name_enum! {
    /// The driver's diagnostics counters beside the standard ones.
    pub enum Diag as "enip diagnostics counter" without codec {
        /// Late replies dropped.
        LateReplies => "late_replies",
    }
}

/// The most bytes of one CIP message an unconnected request carries (and
/// of its reply).
pub const UNCONNECTED_LIMIT: usize = 480;
/// A connection unused this long is opened again before its next
/// request (the target closes it after RPI × multiplier = 64 s).
pub const RENEW_AFTER: Duration = Duration::from_secs(30);
/// RPI of a connection, µs.
const RPI_US: u32 = 2_000_000;
/// Timeout multiplier code: ×32.
const MULTIPLIER: u8 = 3;
/// Bound on closing the connections of a dropped session.
#[cfg(feature = "native")]
const CLOSE_BOUND: Duration = Duration::from_secs(1);

/// How to reach the module a session talks to.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub host: String,
    pub port: u16,
    pub timeout: Duration,
}

/// How a device is reached through the session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    /// The route's text: the key of its connection.
    pub key: String,
    /// The port segments.
    pub path: Vec<u8>,
    pub connected: bool,
    /// The connection size asked for in a Large Forward Open.
    pub size: u16,
}

/// An open class 3 connection.
#[derive(Debug, Clone)]
pub struct Conn {
    pub o_t_id: u32,
    pub t_o_id: u32,
    pub id: ConnSerial,
    pub size: u16,
    pub large: bool,
    seq: u16,
    last: Instant,
    /// The connection's path (route + Message Router), for Forward Close.
    path: Vec<u8>,
}

/// What the session knows of one route.
#[derive(Debug, Default)]
struct RouteState {
    conn: Option<Conn>,
    /// The target refused Large Forward Open: Forward Open only.
    small_only: bool,
}

/// What `connection_info` shows of a route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteInfo {
    pub route: String,
    pub connected: bool,
    pub size: u16,
    pub large: bool,
    pub o_t_id: u32,
    pub t_o_id: u32,
}

/// An open, registered session.
pub struct Session {
    stream: Option<TcpStream>,
    rx: Vec<u8>,
    pub handle: u32,
    next_ctx: u64,
    /// A request was cut while it was being sent.
    dirty: bool,
    pub timeout: Duration,
    routes: BTreeMap<String, RouteState>,
    next_serial: u16,
    originator: u32,
    /// Late replies dropped so far.
    pub late: u64,
    outcomes: Outcomes,
}

fn io(what: &str, e: std::io::Error) -> DriverError {
    DriverError::Transport(format!("{what}: {e}"))
}

fn protocol(e: CipError) -> DriverError {
    DriverError::Transport(format!("protocol error: {e}"))
}

/// A number that differs between runs and processes (connection serials,
/// originator serial): the clock's nanoseconds and the process id.
fn seed() -> u32 {
    let nanos = wyrm_core::clock::since_epoch().subsec_nanos();
    nanos ^ instance().rotate_left(16)
}

#[cfg(not(target_family = "wasm"))]
fn instance() -> u32 {
    std::process::id()
}

/// A component has no process id, and its clock counts microseconds: random
/// bytes of the host tell its instances apart.
#[cfg(target_family = "wasm")]
fn instance() -> u32 {
    let mut b = [0; 4];
    if let Err(e) = wyrm_link_io::random(&mut b) {
        debug!("no random bytes: {e}");
    }
    u32::from_le_bytes(b)
}

impl Session {
    /// Connect and register a session; every step is bounded by
    /// `timeout`, every error is a transport error.
    pub async fn connect(t: &Target) -> Result<Session, DriverError> {
        let target = format!("{}:{}", t.host, t.port);
        let stream = wyrm_link_io::timeout(t.timeout, TcpStream::connect(&target))
            .await
            .map_err(|e| DriverError::Transport(format!("connect {target}: {e}")))?
            .map_err(|e| io(&format!("connect {target}"), e))?;
        if let Err(e) = stream.set_nodelay(true) {
            debug!("nodelay: {e}");
        }
        let s = seed();
        let mut c = Session {
            stream: Some(stream),
            rx: Vec::with_capacity(4096),
            handle: 0,
            next_ctx: u64::from(s),
            dirty: false,
            timeout: t.timeout,
            routes: BTreeMap::new(),
            next_serial: u16::try_from(s & 0xFFFF).unwrap_or(1),
            originator: s.rotate_left(7),
            late: 0,
            outcomes: Outcomes::default(),
        };
        let p = Packet::new(encap::REGISTER_SESSION, 0, [0; 8], encap::register_data());
        c.send(&p).await?;
        let reply = wyrm_link_io::timeout(t.timeout, c.read_packet())
            .await
            .map_err(|e| DriverError::Transport(format!("register session: no reply ({e})")))??;
        if reply.command != encap::REGISTER_SESSION {
            return Err(DriverError::Transport(format!(
                "register session: unexpected reply 0x{:04X}",
                reply.command
            )));
        }
        if reply.status != 0 {
            return Err(DriverError::Transport(format!(
                "register session: {}",
                encap::status_text(reply.status)
            )));
        }
        if reply.session == 0 {
            return Err(DriverError::Transport(
                "register session: the target gave no session handle".into(),
            ));
        }
        c.handle = reply.session;
        debug!(session = c.handle, "enip session registered");
        Ok(c)
    }

    pub fn take_outcomes(&mut self) -> Outcomes {
        std::mem::take(&mut self.outcomes)
    }

    /// Count a reply: an exception when the target refused (part of) it.
    pub fn answered(&mut self, rtt: Duration, failed: bool) {
        self.outcomes.push(if failed {
            Outcome::Exception(rtt)
        } else {
            Outcome::Reply(rtt)
        });
    }

    pub fn error(&mut self) {
        self.outcomes.push(Outcome::Error);
    }

    async fn send(&mut self, p: &Packet) -> Result<(), DriverError> {
        if self.dirty {
            return Err(DriverError::Transport(
                "an earlier request was cut while being sent; reconnecting".into(),
            ));
        }
        let bytes = p.encode().map_err(protocol)?;
        let Some(stream) = self.stream.as_mut() else {
            return Err(DriverError::Transport("the session is closed".into()));
        };
        self.dirty = true;
        wyrm_link_io::timeout(self.timeout, stream.write_all(&bytes))
            .await
            .map_err(|e| DriverError::Transport(format!("send: {e}")))?
            .map_err(|e| io("send", e))?;
        self.dirty = false;
        Ok(())
    }

    /// The next whole packet (cancel-safe).
    async fn read_packet(&mut self) -> Result<Packet, DriverError> {
        loop {
            if let Some((p, used)) = Packet::take(&self.rx).map_err(protocol)? {
                self.rx.drain(..used);
                return Ok(p);
            }
            if self.rx.capacity() - self.rx.len() < 1024 {
                self.rx.reserve(4096);
            }
            let Some(stream) = self.stream.as_mut() else {
                return Err(DriverError::Transport("the session is closed".into()));
            };
            let n = stream
                .read_buf(&mut self.rx)
                .await
                .map_err(|e| io("receive", e))?;
            if n == 0 {
                return Err(DriverError::Transport(
                    "the target closed the connection".into(),
                ));
            }
        }
    }

    fn late_reply(&mut self, why: &str) {
        self.late += 1;
        self.outcomes.push(Outcome::count(Diag::LateReplies));
        debug!(
            late = self.late,
            "dropped a reply to an earlier request ({why})"
        );
    }

    /// The request got no reply in its time: a device error.
    fn no_reply(&mut self) -> DriverError {
        self.outcomes.push(Outcome::Timeout);
        DriverError::Device(format!("no reply within {} ms", self.timeout.as_millis()))
    }

    /// Send an unconnected CIP message (`SendRRData`) and wait for its
    /// reply. No reply in time is a device error; a broken stream or an
    /// encapsulation status a transport error.
    async fn unconnected(&mut self, cip: Vec<u8>) -> Result<(Vec<u8>, Duration), DriverError> {
        self.next_ctx = self.next_ctx.wrapping_add(1);
        let ctx = self.next_ctx.to_le_bytes();
        let data = encap::cpf(&encap::unconnected(cip)).map_err(protocol)?;
        let p = Packet::new(encap::SEND_RR_DATA, self.handle, ctx, data);
        if let Err(e) = self.send(&p).await {
            self.error();
            return Err(e);
        }
        let sent = Instant::now();
        let deadline = sent + self.timeout;
        let mut dropped = false;
        loop {
            // `timeout_at` reads no clock while a packet is ready at once, so
            // a target that never stops sending would hold this loop
            if dropped && Instant::now() >= deadline {
                return Err(self.no_reply());
            }
            dropped = true;
            let r = match wyrm_link_io::timeout_at(deadline, self.read_packet()).await {
                Err(_elapsed) => return Err(self.no_reply()),
                Ok(Err(e)) => {
                    self.error();
                    return Err(e);
                }
                Ok(Ok(r)) => r,
            };
            if r.command != encap::SEND_RR_DATA || r.context != ctx {
                self.late_reply("sender context");
                continue;
            }
            if r.status != 0 {
                self.error();
                return Err(DriverError::Transport(encap::status_text(r.status)));
            }
            let items = encap::parse_cpf(&r.data).map_err(protocol)?;
            let cip = encap::item(&items, encap::ITEM_UNCONNECTED_DATA)
                .ok_or_else(|| protocol(CipError::Short("unconnected data item")))?;
            return Ok((cip.to_vec(), sent.elapsed()));
        }
    }

    /// Send a connected CIP message (`SendUnitData`) on the connection
    /// `ids` (O->T, T->O) and wait for its reply: the one on that
    /// connection's T->O id with the sequence count and the service of the
    /// request. A connection opened again counts from one again, so the
    /// count alone does not tell its replies from those of the one before.
    async fn connected(
        &mut self,
        (o_t_id, t_o_id): (u32, u32),
        seq: u16,
        cip: &[u8],
    ) -> Result<(Vec<u8>, Duration), DriverError> {
        let data = encap::cpf(&encap::connected(o_t_id, seq, cip)).map_err(protocol)?;
        let p = Packet::new(encap::SEND_UNIT_DATA, self.handle, [0; 8], data);
        if let Err(e) = self.send(&p).await {
            self.error();
            return Err(e);
        }
        let sent = Instant::now();
        let deadline = sent + self.timeout;
        let mut dropped = false;
        loop {
            // `timeout_at` reads no clock while a packet is ready at once, so
            // a target that never stops sending would hold this loop
            if dropped && Instant::now() >= deadline {
                return Err(self.no_reply());
            }
            dropped = true;
            let r = match wyrm_link_io::timeout_at(deadline, self.read_packet()).await {
                Err(_elapsed) => return Err(self.no_reply()),
                Ok(Err(e)) => {
                    self.error();
                    return Err(e);
                }
                Ok(Ok(r)) => r,
            };
            if r.command != encap::SEND_UNIT_DATA {
                self.late_reply("an unconnected reply");
                continue;
            }
            if r.status != 0 {
                self.error();
                return Err(DriverError::Transport(encap::status_text(r.status)));
            }
            let items = encap::parse_cpf(&r.data).map_err(protocol)?;
            let on = encap::item(&items, encap::ITEM_CONNECTED_ADDRESS);
            if on != Some(t_o_id.to_le_bytes().as_slice()) {
                self.late_reply("connection id");
                continue;
            }
            let body = encap::item(&items, encap::ITEM_CONNECTED_DATA)
                .ok_or_else(|| protocol(CipError::Short("connected data item")))?;
            let (Some(s), Some(rest)) = (body.get(..2), body.get(2..)) else {
                self.error();
                return Err(protocol(CipError::Short("sequence count")));
            };
            if s != seq.to_le_bytes() {
                self.late_reply("sequence count");
                continue;
            }
            if rest.first().map(|s| s & !cip::REPLY) != cip.first().copied() {
                self.late_reply("service");
                continue;
            }
            return Ok((rest.to_vec(), sent.elapsed()));
        }
    }

    fn new_serial(&mut self) -> u16 {
        self.next_serial = self.next_serial.wrapping_add(1);
        self.next_serial
    }

    /// Open a class 3 connection along `route`, by Large Forward Open
    /// first unless the target refused it before.
    async fn open(&mut self, route: &Route, small_only: bool) -> Result<(Conn, bool), DriverError> {
        let path = [route.path.clone(), cip::router_path()].concat();
        let mut large = !small_only && route.size > cip::MAX_SMALL;
        loop {
            let serial = self.new_serial();
            let id = ConnSerial {
                serial,
                vendor: cip::VENDOR,
                originator: self.originator,
            };
            let size = if large {
                route.size
            } else {
                route.size.min(cip::SMALL)
            };
            let fo = ForwardOpen {
                large,
                t_o_id: self.originator.rotate_left(11) ^ u32::from(serial),
                id,
                multiplier: MULTIPLIER,
                rpi_us: RPI_US,
                size,
                path: path.clone(),
            };
            let req = fo.request().map_err(protocol)?;
            let (bytes, rtt) = self.unconnected(req).await?;
            let r = cip::reply(&bytes).map_err(protocol)?;
            let refused_large = large
                && (r.status == cip::NOT_SUPPORTED
                    || (r.status == cip::CONNECTION_FAILURE && r.ext.first() == Some(&0x0109)));
            if refused_large {
                self.answered(rtt, true);
                debug!(route = %route.key, "large forward open refused; forward open");
                large = false;
                continue;
            }
            if let Some(e) = r.error() {
                self.answered(rtt, true);
                return Err(DriverError::Device(format!(
                    "forward open along route {:?}: {e}",
                    route.key
                )));
            }
            let o = Opened::parse(r.data).map_err(protocol)?;
            self.answered(rtt, false);
            debug!(route = %route.key, size, large, o_t = o.o_t_id, "enip connection open");
            return Ok((
                Conn {
                    o_t_id: o.o_t_id,
                    t_o_id: o.t_o_id,
                    id,
                    size,
                    large,
                    seq: 0,
                    last: Instant::now(),
                    path,
                },
                !large,
            ));
        }
    }

    /// Close `c` (Forward Close), a failure only logged.
    async fn close(&mut self, c: &Conn) {
        let req = match cip::forward_close(&c.id, &c.path) {
            Ok(r) => r,
            Err(e) => {
                debug!("forward close: {e}");
                return;
            }
        };
        if let Err(e) = self.unconnected(req).await {
            debug!("forward close: {e}");
        }
    }

    /// Make `route` ready (open its connection, renew an idle one) and
    /// answer the most bytes one CIP message and its reply may have.
    pub async fn prepare(&mut self, route: &Route) -> Result<usize, DriverError> {
        if !route.connected {
            return Ok(UNCONNECTED_LIMIT);
        }
        let state = self.routes.entry(route.key.clone()).or_default();
        let (old, small_only) = (state.conn.clone(), state.small_only);
        if let Some(c) = &old {
            if c.last.elapsed() < RENEW_AFTER {
                return Ok(usize::from(c.size).saturating_sub(2));
            }
            self.close(c).await;
            if let Some(s) = self.routes.get_mut(&route.key) {
                s.conn = None;
            }
        }
        let (c, small) = self.open(route, small_only).await?;
        let limit = usize::from(c.size).saturating_sub(2);
        let s = self.routes.entry(route.key.clone()).or_default();
        s.conn = Some(c);
        s.small_only |= small && route.size > cip::MAX_SMALL;
        Ok(limit)
    }

    /// One CIP request to the device on `route`, its reply's bytes.
    pub async fn request(
        &mut self,
        route: &Route,
        cip_req: Vec<u8>,
    ) -> Result<(Vec<u8>, Duration), DriverError> {
        if !route.connected {
            let msg = if route.path.is_empty() {
                cip_req
            } else {
                let ticks = u8::try_from(self.timeout.as_millis() / 128)
                    .unwrap_or(u8::MAX)
                    .max(1);
                cip::unconnected_send(&cip_req, &route.path, ticks).map_err(protocol)?
            };
            let (bytes, rtt) = self.unconnected(msg).await?;
            // the Connection Manager's own refusal: the route does not
            // lead to a target (no service of a tag answers 0x01)
            if !route.path.is_empty() {
                if let Ok(r) = cip::reply(&bytes) {
                    if r.service == cip::UNCONNECTED_SEND && r.status == cip::CONNECTION_FAILURE {
                        self.answered(rtt, true);
                        return Err(DriverError::Device(format!(
                            "unconnected send along route {:?}: {}",
                            route.key,
                            cip::status_text(r.status, &r.ext)
                        )));
                    }
                }
            }
            return Ok((bytes, rtt));
        }
        self.prepare(route).await?;
        let Some(c) = self
            .routes
            .get_mut(&route.key)
            .and_then(|s| s.conn.as_mut())
        else {
            return Err(DriverError::Transport("the connection is not open".into()));
        };
        c.seq = c.seq.wrapping_add(1);
        c.last = Instant::now();
        let (ids, seq) = ((c.o_t_id, c.t_o_id), c.seq);
        let r = self.connected(ids, seq, &cip_req).await;
        if let Err(DriverError::Device(_)) = &r {
            // the target may have dropped the connection: open it again
            // before the next request
            if let Some(s) = self.routes.get_mut(&route.key) {
                s.conn = None;
            }
        }
        r
    }

    /// The routes and their connections.
    pub fn info(&self) -> Vec<RouteInfo> {
        self.routes
            .iter()
            .map(|(k, s)| match &s.conn {
                Some(c) => RouteInfo {
                    route: k.clone(),
                    connected: true,
                    size: c.size,
                    large: c.large,
                    o_t_id: c.o_t_id,
                    t_o_id: c.t_o_id,
                },
                None => RouteInfo {
                    route: k.clone(),
                    connected: false,
                    size: 0,
                    large: false,
                    o_t_id: 0,
                    t_o_id: 0,
                },
            })
            .collect()
    }
}

impl Drop for Session {
    /// Close the connections and the session in a task: the controller's
    /// connection slots are free at once, not after their timeout.
    fn drop(&mut self) {
        let Some(stream) = self.stream.take() else {
            return;
        };
        #[cfg(feature = "native")]
        let Ok(rt) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let mut bytes = Vec::new();
        let mut ctx = self.next_ctx;
        for s in self.routes.values() {
            let Some(c) = &s.conn else { continue };
            let Ok(req) = cip::forward_close(&c.id, &c.path) else {
                continue;
            };
            ctx = ctx.wrapping_add(1);
            let Ok(data) = encap::cpf(&encap::unconnected(req)) else {
                continue;
            };
            let p = Packet::new(encap::SEND_RR_DATA, self.handle, ctx.to_le_bytes(), data);
            if let Ok(b) = p.encode() {
                bytes.extend(b);
            }
        }
        let p = Packet::new(encap::UNREGISTER_SESSION, self.handle, [0; 8], Vec::new());
        if let Ok(b) = p.encode() {
            bytes.extend(b);
        }
        if self.dirty {
            // a cut request left the stream in an unknown state
            return;
        }
        #[cfg(feature = "native")]
        rt.spawn(async move {
            if let Err(e) = wyrm_link_io::timeout(CLOSE_BOUND, say_goodbye(stream, bytes)).await {
                debug!("enip session close: {e}");
            }
        });
        // A component has no task after the call that drops the session. The
        // host takes a write at once or refuses it, so one poll is all of it.
        #[cfg(not(feature = "native"))]
        {
            use std::future::Future as _;
            use std::task::{Context, Poll, Waker};
            let mut close = std::pin::pin!(say_goodbye(stream, bytes));
            if let Poll::Ready(Err(e)) =
                close.as_mut().poll(&mut Context::from_waker(Waker::noop()))
            {
                debug!("enip session close: {e}");
            }
        }
    }
}

/// Send the closing requests and close the stream.
async fn say_goodbye(mut stream: TcpStream, bytes: Vec<u8>) -> std::io::Result<()> {
    stream.write_all(&bytes).await?;
    stream.shutdown().await
}

/// The route of a device as the session takes it.
pub fn route(text: &str, connected: bool, size: u16) -> Result<Route, path::PathError> {
    let r = path::Route::parse(text)?;
    Ok(Route {
        key: r.to_string(),
        path: r.epath(),
        connected,
        size,
    })
}
