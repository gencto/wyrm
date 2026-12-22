//! The core of the uplink links (ADR 0035, split per platform by ADR 0074): platform upstreams
//! as a portable link (ADR 0023). A platform is one link crate with one [`Platform`]
//! (`links/uplink-mqtt`, `links/uplink-sparkplug`, …) that exports `Uplink<P>`; this crate
//! never asks which platform it runs. One source runs as a driver of `wyrmd`, as a process
//! (`--features process` of the link crate) and as a WASM component (`--features wasm`).
//!
//! An upstream is a place on the platform the site's live values go to. It is added with
//! `add_upstream` on the link root, as an upstream broker is added on `sys/upstream`, and
//! shows as a node with `status`, `error`, `url`, `enabled` and counters. Its one secret goes
//! in with ▸ Set password and stays in the link's sealed store.
//!
//! The link subscribes to the subtrees the upstreams select (`<key>/**`), keeps the latest value
//! per point while a point is over its `max_hz`, queues values per upstream (the oldest go when
//! the queue is full) and hands the queue to the platform every `flush_ms`, on an MQTT 3.1.1
//! session of its own client ([`mqtt`]) or on an HTTP/1.1 connection.
//!
//! Params: `upstreams` (definitions fixed in the link's params, shown as `origin: config`),
//! and the link's place: `site` (defaults for `select` and the platform's names), `own` (the
//! link's own key, never sent) and `net` (the link's allowlist as text, so an Add can refuse a
//! host it does not cover). A native host gives the place itself ([`App::PLACE`]); a WASM
//! component has no such call, so its link's params name `site` and `own`.

mod decode;
pub mod mqtt;
pub mod platform;
pub mod store;
#[cfg(test)]
mod test_platforms;
#[cfg(feature = "testkit")]
pub mod testkit;
pub mod tree;

use std::collections::{BTreeMap, HashMap, VecDeque};

use wyrm_core::args::ArgValue;
use wyrm_core::{Perm, Quality, Sample, Status, Value};
pub use wyrm_history_sync::http::Client as HttpClient;
use wyrm_history_sync::sigv4;
use wyrm_link_api::{
    App, AppError, ConnId, Host, Level, ListChange, ReqId, Rights, SubId, TimerId, Who,
};

use platform::{json_sample, FieldError};
pub use platform::{Ctx, Def, Field, Leaf, Login, Platform, Transport, Ups, Will};
use wyrm_core::decode::Record;

/// Upstreams of one link at once.
pub const MAX_UPSTREAMS: usize = 16;
/// How long a CONNACK may take.
const CONNACK_WAIT_US: u64 = 10_000_000;
/// QoS 1 packets without a PUBACK at once.
pub const INFLIGHT_MAX: usize = 32;
/// A PUBACK this late means the connection is gone.
const PUBACK_WAIT_US: u64 = 30_000_000;
/// Bytes of one `tcp_send` (the host takes 64 KiB) and sends per flush.
pub const SEND_CHUNK: usize = 60 << 10;
pub const SENDS_PER_FLUSH: usize = 8;
const RECV_MAX: u32 = 64 << 10;
const RECV_TIMEOUT_MS: u32 = 1;
const FIRST_RETRY_MS: u64 = 1_000;
/// While a CONNACK is awaited.
const HANDSHAKE_POLL_MS: u64 = 100;
/// Credentials that run out are made again this long before.
const RENEW_MARGIN_US: u64 = 120_000_000;

type Args = BTreeMap<String, Value>;

fn invalid(msg: impl Into<String>) -> AppError {
    AppError::new(Status::InvalidParameter, msg)
}

/// The rights of whoever adds or edits an upstream (ADR 0029): the uplink reads the whole site,
/// so an upstream sends only what its author may read. A token without `auth` is refused.
fn author_rights(who: &Who, select: &[String]) -> Result<Rights, AppError> {
    let rights = Rights::of(who).ok_or_else(|| {
        AppError::new(
            Status::PermissionDenied,
            "the caller's rights are unknown (its token carries no auth): an upstream sends \
             with its author's rights",
        )
    })?;
    if let Some(k) = select.iter().find(|k| !rights.may(k, Perm::Read)) {
        return Err(AppError::new(
            Status::PermissionDenied,
            format!("select: {k} is outside the caller's rights"),
        ));
    }
    Ok(rights)
}

fn args_of(args: Value) -> Result<Args, AppError> {
    match args {
        Value::Map(m) => Ok(m),
        Value::Null => Ok(Args::new()),
        _ => Err(invalid("args: a map")),
    }
}

/// `YYYY-MM-DDTHH:MM:SSZ` of UTC microseconds.
pub fn rfc3339(us: u64) -> String {
    let d = sigv4::amz_date(us);
    // YYYYMMDDTHHMMSSZ → YYYY-MM-DDTHH:MM:SSZ
    format!(
        "{}-{}-{}T{}:{}:{}Z",
        &d[0..4],
        &d[4..6],
        &d[6..8],
        &d[9..11],
        &d[11..13],
        &d[13..15]
    )
}

/// Where an upstream's connection is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Disabled,
    Connecting,
    Connected,
    Waiting,
    Failed,
}

impl State {
    pub(crate) fn name(self) -> &'static str {
        match self {
            State::Disabled => "disabled",
            State::Connecting => "connecting",
            State::Connected => "connected",
            State::Waiting => "waiting",
            State::Failed => "failed",
        }
    }
}

/// Why a send or receive ended the connection.
#[derive(Debug)]
pub enum Lost {
    /// Connect again after the back-off.
    Reconnect(String),
    /// Stop until a change (credentials refused).
    Fatal(String),
}

/// A queued value.
pub struct Item {
    pub key: String,
    pub s: Sample,
}

/// An MQTT session on a host connection.
struct Session {
    conn: ConnId,
    parser: mqtt::Parser,
    next_id: u16,
    /// Packet id → sent at (µs).
    inflight: BTreeMap<u16, u64>,
    last_send_us: u64,
    last_recv_us: u64,
    ping_outstanding: bool,
    /// CONNACK received.
    up: bool,
    opened_us: u64,
    /// When the credentials run out ([`Login::until_us`]).
    until_us: Option<u64>,
}

impl Session {
    fn packet_id(&mut self) -> u16 {
        loop {
            self.next_id = self.next_id.wrapping_add(1);
            if self.next_id != 0 && !self.inflight.contains_key(&self.next_id) {
                return self.next_id;
            }
        }
    }
}

/// One upstream at run time, as every platform has it: the definition, the connection, the
/// queue and the counters.
pub struct Up {
    pub def: Def,
    state: State,
    error: String,
    session: Option<Session>,
    /// The connection of an [`Transport::Http`] platform while connected.
    pub http: Option<HttpClient>,
    pub queue: VecDeque<Item>,
    /// The latest value of a point over its rate, until the rate allows it.
    held: BTreeMap<String, Sample>,
    last_sent: HashMap<String, u64>,
    pub published: u64,
    pub dropped: u64,
    connected_since: u64,
    pub last_publish: u64,
    retry_ms: u64,
    timer: Option<TimerId>,
    /// What the tree shows, to update only on a change.
    shown: BTreeMap<&'static str, Value>,
    /// Its author's rights (ADR 0029); `None` for an entry of the link's params (the
    /// operator's).
    rights: Option<Rights>,
    /// Keys decided against `rights`, so a sample costs one lookup.
    readable: HashMap<String, bool>,
}

impl Up {
    fn new(def: Def, rights: Option<Rights>) -> Self {
        let state = if def.enabled {
            State::Connecting
        } else {
            State::Disabled
        };
        Up {
            def,
            state,
            error: String::new(),
            session: None,
            http: None,
            queue: VecDeque::new(),
            held: BTreeMap::new(),
            last_sent: HashMap::new(),
            published: 0,
            dropped: 0,
            connected_since: 0,
            last_publish: 0,
            retry_ms: FIRST_RETRY_MS,
            timer: None,
            shown: BTreeMap::new(),
            rights,
            readable: HashMap::new(),
        }
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// A sample of `key` may go up: an entry of the link's params sends all it selects, a
    /// runtime one only what its author may read (a runtime one without rights sends nothing).
    pub fn may_send(&mut self, key: &str) -> bool {
        if self.def.from_config {
            return true;
        }
        let Some(r) = &self.rights else {
            return false;
        };
        if let Some(ok) = self.readable.get(key) {
            return *ok;
        }
        let ok = r.may(key, Perm::Read);
        if self.readable.len() >= 65_536 {
            self.readable.clear();
        }
        self.readable.insert(key.to_owned(), ok);
        ok
    }

    /// [`Self::may_send`] without its cache.
    pub fn may_send_now(&self, key: &str) -> bool {
        self.def.from_config || self.rights.as_ref().is_some_and(|r| r.may(key, Perm::Read))
    }

    /// `key` is under one of the keys it selects.
    pub fn covers(&self, key: &str) -> bool {
        self.def.select.iter().any(|p| {
            key == p
                || key
                    .strip_prefix(p.as_str())
                    .is_some_and(|r| r.starts_with('/'))
        })
    }

    /// The upstream's author may write `key` (an entry of the link's params: the operator's).
    pub fn may_write(&self, key: &str) -> bool {
        self.def.from_config
            || self
                .rights
                .as_ref()
                .is_some_and(|r| r.may(key, Perm::Write))
    }

    /// The upstream's secret (▸ Set password), from the link's sealed store.
    pub fn secret(&self, host: &dyn Host) -> Option<String> {
        store::secret(host, &self.def.name)
    }

    /// The MQTT session is up (the CONNACK came).
    pub fn session_up(&self) -> bool {
        self.session.as_ref().is_some_and(|s| s.up)
    }

    /// QoS 1 packets of the session without a PUBACK.
    pub fn inflight(&self) -> usize {
        self.session.as_ref().map_or(0, |s| s.inflight.len())
    }

    fn period_us(&self) -> u64 {
        if self.def.max_hz > 0.0 {
            (1_000_000.0 / self.def.max_hz) as u64
        } else {
            0
        }
    }

    /// A value of a selected point: to the queue, or held while the point is over its rate.
    fn enqueue(&mut self, now: u64, key: &str, s: Sample) {
        let period = self.period_us();
        if period > 0 {
            let last = self.last_sent.get(key).copied().unwrap_or(0);
            if now.saturating_sub(last) < period {
                self.held.insert(key.to_owned(), s);
                return;
            }
            self.last_sent.insert(key.to_owned(), now);
        }
        self.push(Item {
            key: key.to_owned(),
            s,
        });
    }

    fn push(&mut self, item: Item) {
        if self.queue.len() >= self.def.queue_max {
            self.queue.pop_front();
            self.dropped += 1;
        }
        self.queue.push_back(item);
    }

    /// Held values whose rate allows them again go to the queue.
    fn release(&mut self, now: u64) {
        let period = self.period_us();
        if period == 0 || self.held.is_empty() {
            return;
        }
        let due: Vec<String> = self
            .held
            .keys()
            .filter(|k| now.saturating_sub(self.last_sent.get(*k).copied().unwrap_or(0)) >= period)
            .cloned()
            .collect();
        for k in due {
            if let Some(s) = self.held.remove(&k) {
                self.last_sent.insert(k.clone(), now);
                self.push(Item { key: k, s });
            }
        }
    }

    /// Sends frames on the MQTT session.
    pub fn send(&mut self, host: &mut dyn Host, now: u64, frames: &[u8]) -> Result<(), Lost> {
        if frames.is_empty() {
            return Ok(());
        }
        let Some(s) = self.session.as_mut() else {
            return Err(Lost::Reconnect("no session".into()));
        };
        host.tcp_send(s.conn, frames)
            .map_err(|e| Lost::Reconnect(format!("send: {}", e.msg)))?;
        s.last_send_us = now;
        Ok(())
    }

    /// A PUBLISH frame; QoS 1 takes a packet id while the window has room.
    pub fn publish_frame(
        &mut self,
        now: u64,
        topic: &str,
        payload: &[u8],
        qos: u8,
        retain: bool,
    ) -> Option<Vec<u8>> {
        let s = self.session.as_mut()?;
        let id = if qos > 0 {
            if s.inflight.len() >= INFLIGHT_MAX {
                return None;
            }
            let id = s.packet_id();
            s.inflight.insert(id, now);
            Some(id)
        } else {
            None
        };
        Some(mqtt::publish(topic, payload, qos, retain, id))
    }

    /// A JSON array of `{"key", "v", "q", "t"}` from the front of the queue, within `max` bytes.
    pub fn json_batch(&mut self, max: usize) -> (String, u64) {
        let mut out = String::from("[");
        let mut n = 0u64;
        while let Some(item) = self.queue.front() {
            let mut row = json_sample(&item.s);
            if let Some(o) = row.as_object_mut() {
                o.insert(
                    "key".into(),
                    serde_json::Value::String(item.key[3.min(item.key.len())..].to_owned()),
                );
            }
            let row = row.to_string();
            if out.len() + row.len() + 2 > max && n > 0 {
                break;
            }
            if n > 0 {
                out.push(',');
            }
            out.push_str(&row);
            self.queue.pop_front();
            n += 1;
        }
        out.push(']');
        (out, n)
    }

    /// When the next tick is due, in ms; `None` for nothing to do.
    fn next_delay_ms(&mut self) -> Option<u64> {
        match self.state {
            State::Disabled | State::Failed => None,
            State::Connecting => Some(if self.session.is_some() {
                HANDSHAKE_POLL_MS
            } else {
                1
            }),
            State::Connected => Some(self.def.flush_ms),
            State::Waiting => {
                let ms = self.retry_ms;
                self.retry_ms = (self.retry_ms * 2)
                    .min(self.def.retry_s * 1000)
                    .max(FIRST_RETRY_MS);
                Some(ms)
            }
        }
    }
}

/// One upstream of a link on the platform `P`: what every platform has and the platform's own.
pub struct Upstream<P> {
    pub up: Up,
    pub p: P,
}

impl<P: Platform> Upstream<P> {
    fn new(def: Def, rights: Option<Rights>, ctx: Ctx<'_>) -> Self {
        let p = P::new(&def, ctx);
        Upstream {
            up: Up::new(def, rights),
            p,
        }
    }

    /// A value of a selected point.
    fn take(
        &mut self,
        link: &mut P::Link,
        host: &mut dyn Host,
        now: u64,
        key: &str,
        s: Sample,
        ctx: Ctx<'_>,
    ) {
        if self.up.state == State::Disabled {
            return;
        }
        self.p.take(link, host, key, &s, ctx);
        self.up.enqueue(now, key, s);
    }

    fn show(&mut self, host: &mut dyn Host, now: u64) {
        let up = &mut self.up;
        let mut set = |name: &'static str, v: Value, shown: &mut BTreeMap<&'static str, Value>| {
            if shown.get(name) != Some(&v) {
                shown.insert(name, v.clone());
                host.update(
                    &tree::leaf(&up.def.name, name),
                    Sample {
                        v,
                        q: Quality::Good,
                        t: now,
                    },
                );
            }
        };
        let since = if up.connected_since > 0 {
            rfc3339(up.connected_since)
        } else {
            String::new()
        };
        let last = if up.last_publish > 0 {
            rfc3339(up.last_publish)
        } else {
            String::new()
        };
        let queued = (up.queue.len() + up.held.len()) as u64;
        let mut shown = std::mem::take(&mut up.shown);
        set("status", Value::from(up.state.name()), &mut shown);
        set("error", Value::from(up.error.as_str()), &mut shown);
        set("url", Value::from(up.def.url.as_str()), &mut shown);
        set("connected_since", Value::from(since), &mut shown);
        set("published", Value::UInt(up.published), &mut shown);
        set("dropped", Value::UInt(up.dropped), &mut shown);
        set("queued", Value::UInt(queued), &mut shown);
        set("last_publish", Value::from(last.as_str()), &mut shown);
        set("last_sent", Value::from(last), &mut shown);
        set("backlog", Value::UInt(queued), &mut shown);
        set("enabled", Value::Bool(up.def.enabled), &mut shown);
        for l in P::LEAVES {
            set(l.name, Value::UInt(self.p.leaf(l.name)), &mut shown);
        }
        up.shown = shown;
    }

    fn close(&mut self, host: &mut dyn Host) {
        if let Some(s) = self.up.session.take() {
            if s.up {
                let _ = host.tcp_send(s.conn, &mqtt::disconnect());
            }
            host.tcp_close(s.conn);
        }
        if let Some(mut h) = self.up.http.take() {
            h.close(host);
        }
        self.up.connected_since = 0;
        self.p.closed();
    }

    fn lost(&mut self, host: &mut dyn Host, e: Lost) {
        self.close(host);
        match e {
            Lost::Reconnect(m) => {
                self.up.state = State::Waiting;
                self.up.error = m;
            }
            Lost::Fatal(m) => {
                self.up.state = State::Failed;
                self.up.error = m;
                host.log(
                    Level::Error,
                    &format!("uplink {}: {}", self.up.def.name, self.up.error),
                );
            }
        }
    }

    /// The MQTT CONNECT, with the secret where the platform puts it.
    fn connect_packet(
        &self,
        now: u64,
        ctx: Ctx<'_>,
        secret: Option<&str>,
    ) -> Result<(Vec<u8>, Option<u64>), String> {
        let d = &self.up.def;
        let client_id = d.client_id::<P>(ctx.site);
        let keep = u16::try_from(d.uint("keep_alive_s", u64::from(platform::DEFAULT_KEEP_ALIVE_S)))
            .ok()
            .ok_or("keep_alive_s: above 65535")?;
        let login = self
            .p
            .login(d, now, ctx, secret)
            .map_err(|e| e.to_string())?;
        let packet = mqtt::connect(&mqtt::Connect {
            client_id: &client_id,
            username: login.username.as_deref(),
            password: login.password.as_deref(),
            keep_alive_s: keep,
            clean_session: true,
            will: login.will.as_ref().map(|w| mqtt::Will {
                topic: &w.topic,
                payload: &w.payload,
                qos: 1,
                retain: w.retain,
            }),
        });
        Ok((packet, login.until_us))
    }

    /// Open the connection and send CONNECT; the CONNACK comes on a later tick.
    fn connect(&mut self, host: &mut dyn Host, now: u64, ctx: Ctx<'_>) {
        let secret = self.up.secret(host);
        if P::NEEDS_SECRET && secret.is_none() {
            self.up.state = State::Failed;
            self.up.error = "no secret: use Set password".into();
            return;
        }
        self.up.state = State::Connecting;
        let ep = self.up.def.endpoint();
        if P::TRANSPORT == Transport::Http {
            let mut http = HttpClient::new(
                ep.tls,
                ep.host.clone(),
                ep.port,
                self.up.def.ca_pem.clone(),
                self.up.def.timeout_ms,
            );
            match http.open(host) {
                Ok(_) => {
                    self.up.http = Some(http);
                    self.up.state = State::Connected;
                    self.up.connected_since = now;
                    self.up.error.clear();
                    self.up.retry_ms = FIRST_RETRY_MS;
                }
                Err(e) => self.lost(host, Lost::Reconnect(e.message().to_owned())),
            }
            return;
        }
        if let Err(e) = self.p.open(&self.up.def, host) {
            return self.lost(host, e);
        }
        let (packet, until_us) = match self.connect_packet(now, ctx, secret.as_deref()) {
            Ok(p) => p,
            Err(e) => return self.lost(host, Lost::Fatal(e)),
        };
        let d = &self.up.def;
        let conn = if ep.tls {
            host.tls_connect(&ep.host, ep.port, d.timeout_ms, d.ca_pem.as_deref())
        } else {
            host.tcp_connect(&ep.host, ep.port, d.timeout_ms)
        };
        let conn = match conn {
            Ok(c) => c,
            Err(e) if e.status == Status::PermissionDenied || e.status == Status::NotSupported => {
                return self.lost(
                    host,
                    Lost::Fatal(format!("connect {}:{}: {}", ep.host, ep.port, e.msg)),
                )
            }
            Err(e) => {
                return self.lost(
                    host,
                    Lost::Reconnect(format!("connect {}:{}: {}", ep.host, ep.port, e.msg)),
                )
            }
        };
        if let Err(e) = host.tcp_send(conn, &packet) {
            host.tcp_close(conn);
            return self.lost(host, Lost::Reconnect(format!("send CONNECT: {}", e.msg)));
        }
        self.up.session = Some(Session {
            conn,
            parser: mqtt::Parser::default(),
            next_id: 0,
            inflight: BTreeMap::new(),
            last_send_us: now,
            last_recv_us: now,
            ping_outstanding: false,
            up: false,
            opened_us: now,
            until_us,
        });
    }

    /// Read what the broker sent and act on it.
    fn receive(&mut self, host: &mut dyn Host, now: u64) -> Result<(), Lost> {
        let Some(mut s) = self.up.session.take() else {
            return Ok(());
        };
        let r = self.receive_into(host, now, &mut s);
        self.up.session = Some(s);
        r
    }

    fn receive_into(&mut self, host: &mut dyn Host, now: u64, s: &mut Session) -> Result<(), Lost> {
        for _ in 0..4 {
            let bytes = match host.tcp_recv(s.conn, RECV_MAX, RECV_TIMEOUT_MS) {
                Ok(b) if b.is_empty() => {
                    return Err(Lost::Reconnect("the broker closed the connection".into()))
                }
                Ok(b) => b,
                Err(e) if e.status == Status::Timeout => break,
                Err(e) => return Err(Lost::Reconnect(format!("recv: {}", e.msg))),
            };
            s.last_recv_us = now;
            let full = u32::try_from(bytes.len()).map_or(true, |n| n >= RECV_MAX);
            let bad = |e: mqtt::PacketError| Lost::Reconnect(e.to_string());
            s.parser.feed(&bytes).map_err(bad)?;
            while let Some(p) = s.parser.packet().map_err(bad)? {
                self.packet(host, now, s, p)?;
            }
            if !full {
                break;
            }
        }
        Ok(())
    }

    fn packet(
        &mut self,
        host: &mut dyn Host,
        now: u64,
        s: &mut Session,
        p: mqtt::Packet,
    ) -> Result<(), Lost> {
        match p {
            mqtt::Packet::ConnAck { code: 0, .. } => {
                s.up = true;
                self.up.state = State::Connected;
                self.up.connected_since = now;
                self.up.error.clear();
                self.up.retry_ms = FIRST_RETRY_MS;
                let filters = self.p.session_up(&self.up.def);
                if !filters.is_empty() {
                    let filters: Vec<(&str, u8)> =
                        filters.iter().map(|(t, q)| (t.as_str(), *q)).collect();
                    let id = s.packet_id();
                    host.tcp_send(s.conn, &mqtt::subscribe(id, &filters))
                        .map_err(|e| Lost::Reconnect(format!("send SUBSCRIBE: {}", e.msg)))?;
                    s.last_send_us = now;
                }
            }
            mqtt::Packet::ConnAck { code, .. } => {
                let text = mqtt::connack_text(code);
                return Err(if matches!(code, 4 | 5) {
                    Lost::Fatal(format!("CONNACK: {text}"))
                } else {
                    Lost::Reconnect(format!("CONNACK: {text}"))
                });
            }
            mqtt::Packet::PubAck(id) => {
                s.inflight.remove(&id);
            }
            mqtt::Packet::PingResp => s.ping_outstanding = false,
            mqtt::Packet::SubAck { .. } | mqtt::Packet::Other(_) => {}
            mqtt::Packet::Publish {
                topic,
                payload,
                qos,
                id,
                retain,
            } => {
                if qos == 1 {
                    if let Some(id) = id {
                        let _ = host.tcp_send(s.conn, &mqtt::puback(id));
                        s.last_send_us = now;
                    }
                }
                self.p.message(&self.up.def, host, &topic, &payload, retain);
            }
        }
        Ok(())
    }

    /// Keep-alive and the QoS 1 window; the end of credentials that run out.
    fn housekeeping(&mut self, host: &mut dyn Host, now: u64) -> Result<(), Lost> {
        let keep_us = self.up.def.uint("keep_alive_s", 60) * 1_000_000;
        let Some(s) = self.up.session.as_mut() else {
            return Ok(());
        };
        if s.inflight
            .values()
            .any(|t| now.saturating_sub(*t) > PUBACK_WAIT_US)
        {
            return Err(Lost::Reconnect("no PUBACK in 30 s".into()));
        }
        if s.ping_outstanding && now.saturating_sub(s.last_recv_us) > keep_us + keep_us / 2 {
            return Err(Lost::Reconnect("no PINGRESP".into()));
        }
        if let Some(until) = s.until_us {
            if until.saturating_sub(now) < RENEW_MARGIN_US {
                return Err(Lost::Reconnect("the credentials are renewed".into()));
            }
        }
        if now.saturating_sub(s.last_send_us) >= keep_us / 2 {
            host.tcp_send(s.conn, &mqtt::pingreq())
                .map_err(|e| Lost::Reconnect(format!("send PINGREQ: {}", e.msg)))?;
            s.last_send_us = now;
            s.ping_outstanding = true;
        }
        Ok(())
    }

    /// Send what is queued (and what the platform owes beside it).
    fn flush(
        &mut self,
        host: &mut dyn Host,
        now: u64,
        ctx: Ctx<'_>,
        link: &P::Link,
    ) -> Result<(), Lost> {
        self.up.release(now);
        self.p.flush(&mut self.up, host, now, ctx, link)
    }

    /// One step of the connection; what to do next is decided by the state after it.
    fn tick(&mut self, host: &mut dyn Host, now: u64, ctx: Ctx<'_>, link: &P::Link) {
        match self.up.state {
            State::Disabled | State::Failed => {}
            State::Waiting => {
                self.connect(host, now, ctx);
                if self.up.state == State::Connected {
                    if let Err(e) = self.flush(host, now, ctx, link) {
                        self.lost(host, e);
                    }
                }
            }
            State::Connecting => {
                if self.up.session.is_none() {
                    self.connect(host, now, ctx);
                    if self.up.state == State::Connected {
                        if let Err(e) = self.flush(host, now, ctx, link) {
                            self.lost(host, e);
                        }
                    }
                    return;
                }
                if let Err(e) = self.receive(host, now) {
                    return self.lost(host, e);
                }
                if self.up.state == State::Connected {
                    if let Err(e) = self.flush(host, now, ctx, link) {
                        self.lost(host, e);
                    }
                } else if self
                    .up
                    .session
                    .as_ref()
                    .is_some_and(|s| now.saturating_sub(s.opened_us) > CONNACK_WAIT_US)
                {
                    self.lost(host, Lost::Reconnect("no CONNACK in 10 s".into()));
                }
            }
            State::Connected => {
                let r = if P::TRANSPORT == Transport::Http {
                    self.flush(host, now, ctx, link)
                } else {
                    self.receive(host, now)
                        .and_then(|_| self.flush(host, now, ctx, link))
                        .and_then(|_| self.receive(host, now))
                        .and_then(|_| self.housekeeping(host, now))
                };
                if let Err(e) = r {
                    self.lost(host, e);
                }
            }
        }
    }

    /// Start again after a change (Edit, Set password, Enable): the queue stays.
    fn restart(&mut self, host: &mut dyn Host) {
        self.close(host);
        self.up.retry_ms = FIRST_RETRY_MS;
        self.up.error.clear();
        self.up.state = if self.up.def.enabled {
            State::Connecting
        } else {
            State::Disabled
        };
    }

    /// ▸ Test Connection: a whole MQTT handshake (or one request of an HTTP platform) now, on
    /// a connection of its own, within the call's time. A connected MQTT upstream answers from
    /// its live session: a second CONNECT with the same client id would make the broker close
    /// the live one (and publish its will), and another client id is not allowed everywhere.
    fn test(&mut self, host: &mut dyn Host, now: u64, ctx: Ctx<'_>) -> Result<String, String> {
        let secret = self.up.secret(host);
        if P::NEEDS_SECRET && secret.is_none() {
            return Err("no secret: use Set password".into());
        }
        let ep = self.up.def.endpoint();
        let http = P::TRANSPORT == Transport::Http;
        if !http && self.up.state == State::Connected {
            return Ok(format!(
                "connected to {}:{} (the live session)",
                ep.host, ep.port
            ));
        }
        let timeout = self.up.def.timeout_ms.min(4_000);
        if http {
            let mut client = HttpClient::new(
                ep.tls,
                ep.host.clone(),
                ep.port,
                self.up.def.ca_pem.clone(),
                timeout,
            );
            client.open(host).map_err(|e| e.message().to_owned())?;
            let saved = self.up.http.replace(client);
            let r = self.p.probe(&mut self.up, host, now);
            if let Some(mut h) = self.up.http.take() {
                h.close(host);
            }
            self.up.http = saved;
            return r.map_err(|e| match e {
                Lost::Fatal(m) | Lost::Reconnect(m) => m,
            });
        }
        let (packet, _) = self.connect_packet(now, ctx, secret.as_deref())?;
        let conn = if ep.tls {
            host.tls_connect(&ep.host, ep.port, timeout, self.up.def.ca_pem.as_deref())
        } else {
            host.tcp_connect(&ep.host, ep.port, timeout)
        }
        .map_err(|e| format!("connect {}:{}: {}", ep.host, ep.port, e.msg))?;
        let result = (|| {
            host.tcp_send(conn, &packet)
                .map_err(|e| format!("send CONNECT: {}", e.msg))?;
            let mut parser = mqtt::Parser::default();
            for _ in 0..8 {
                let bytes = host
                    .tcp_recv(conn, RECV_MAX, timeout / 8)
                    .map_err(|e| format!("CONNACK: {}", e.msg))?;
                if bytes.is_empty() {
                    return Err("the broker closed the connection".into());
                }
                parser.feed(&bytes)?;
                if let Some(mqtt::Packet::ConnAck { code, .. }) = parser.packet()? {
                    return if code == 0 {
                        Ok(format!("connected to {}:{}", ep.host, ep.port))
                    } else {
                        Err(format!("CONNACK: {}", mqtt::connack_text(code)))
                    };
                }
            }
            Err("no CONNACK".into())
        })();
        if result.is_ok() {
            let _ = host.tcp_send(conn, &mqtt::disconnect());
        }
        host.tcp_close(conn);
        result
    }
}

/// One uplink link on the platform `P`.
pub struct Uplink<P: Platform> {
    site: Option<String>,
    own: Option<String>,
    net: Option<String>,
    ups: Ups<P>,
    /// What the platform keeps for the whole link.
    link: P::Link,
    timers: HashMap<u64, String>,
    /// `(upstream, selected prefix)` → its subscription. Each upstream has its own, so the
    /// current values that come with a subscription reach an upstream added or edited after
    /// another one selected the same prefix.
    subs: BTreeMap<(String, String), SubId>,
    /// Subscription → `(upstream, prefix)`.
    sub_owner: HashMap<u64, (String, String)>,
    total_published: u64,
    total_dropped: u64,
    stats_shown: BTreeMap<tree::Stat, u64>,
    /// What the root leaves show, to update only on a change.
    root_shown: BTreeMap<&'static str, Value>,
    /// Stored upstreams this build could not load (a URL it refuses, a newer form): kept
    /// in the index, so a later Add or Remove does not drop them from the store.
    unloaded: Vec<String>,
}

/// `(site, own, net, upstreams)` of the params.
struct Params {
    site: Option<String>,
    own: Option<String>,
    net: Option<String>,
    upstreams: Vec<Value>,
}

fn params_of(config: Value) -> Result<Params, AppError> {
    let mut r = match config {
        Value::Map(m) => Record::of(m),
        Value::Null => Record::default(),
        _ => return Err(invalid("params: a map")),
    };
    let mut text = |k: &str| {
        r.opt::<decode::FormText>(k)
            .map(|t| t.and_then(|t| t.0))
            .map_err(|_fault| invalid(format!("params.{}", FieldError::Text(k.to_owned()))))
    };
    let site = text("site")?;
    let own = text("own")?;
    let ups = r
        .opt::<decode::List>("upstreams")
        .map_err(|_fault| invalid("params.upstreams: an array of upstreams"))?;
    // an empty allowlist is an allowlist: every Add is refused until `net` names a host
    let net = r
        .opt::<String>("net")
        .map_err(|_fault| invalid("params.net: text"))?;
    // what no field took is no param of the link
    if let Some(k) = r.rest().into_keys().next() {
        return Err(invalid(format!("params.{k}: unknown")));
    }
    Ok(Params {
        site,
        own,
        net,
        upstreams: ups.map(|u| u.0).unwrap_or_default(),
    })
}

fn ctx_of<'a>(site: &'a Option<String>, own: &'a Option<String>) -> Ctx<'a> {
    Ctx {
        site: site.as_deref(),
        own: own.as_deref(),
    }
}

impl<P: Platform> Uplink<P> {
    fn ctx(&self) -> Ctx<'_> {
        ctx_of(&self.site, &self.own)
    }

    /// The upstreams of the link, by name.
    pub fn upstreams(&self) -> &Ups<P> {
        &self.ups
    }

    fn declare(host: &mut dyn Host, def: &Def) {
        let d = def;
        host.declare_node(&d.name, tree::upstream_node::<P>(d.from_config, &d.select));
        for l in tree::UpLeaf::ALL {
            let meta = match l {
                tree::UpLeaf::Status => tree::status_node(),
                l => wyrm_core::NodeMeta::leaf(l.ty()).attr("description", l.about()),
            };
            host.declare_node(&tree::leaf(&d.name, l.name()), meta);
        }
        host.declare_node(
            &tree::leaf(&d.name, "enabled"),
            tree::enabled_node(d.from_config),
        );
        for l in P::LEAVES {
            host.declare_node(
                &tree::leaf(&d.name, l.name),
                wyrm_core::NodeMeta::leaf(wyrm_core::TypeCode::Number).attr("description", l.about),
            );
        }
        for (name, a) in tree::upstream_actions::<P>(d.from_config) {
            host.declare_action(&d.name, name, a);
        }
    }

    fn arm(&mut self, host: &mut dyn Host, name: &str) {
        let Some(up) = self.ups.get_mut(name) else {
            return;
        };
        if let Some(t) = up.up.timer.take() {
            host.cancel_timer(t);
            self.timers.remove(&t.0);
        }
        if let Some(ms) = up.up.next_delay_ms() {
            match host.set_timer(ms.max(1)) {
                Ok(t) => {
                    up.up.timer = Some(t);
                    self.timers.insert(t.0, name.to_owned());
                }
                Err(e) => host.log(Level::Error, &format!("timer: {}", e.msg)),
            }
        }
    }

    fn subscribe_all(&mut self, host: &mut dyn Host, name: &str) {
        let Some(up) = self.ups.get(name) else {
            return;
        };
        for p in up.up.def.select.clone() {
            let k = (name.to_owned(), p.clone());
            match self.subs.get(&k) {
                Some(_) => {}
                None => match host.subscribe(&format!("{p}/**")) {
                    Ok(id) => {
                        self.subs.insert(k.clone(), id);
                        self.sub_owner.insert(id.0, k);
                    }
                    Err(e) => {
                        host.log(
                            Level::Warn,
                            &format!("uplink {name}: subscribe {p}: {}", e.msg),
                        );
                        if let Some(up) = self.ups.get_mut(name) {
                            up.up.error = format!("subscribe {p}: {}", e.msg);
                        }
                    }
                },
            }
        }
    }

    fn unsubscribe_all(&mut self, host: &mut dyn Host, name: &str, select: &[String]) {
        for p in select {
            if let Some(id) = self.subs.remove(&(name.to_owned(), p.clone())) {
                host.unsubscribe(id);
                self.sub_owner.remove(&id.0);
            }
        }
    }

    /// The link's counters, and all its upstreams as one output on the root (ADR 0056 §4).
    fn show_stats(&mut self, host: &mut dyn Host, now: u64) {
        let count = |s: State| self.ups.values().filter(|u| u.up.state == s).count() as u64;
        let connected = count(State::Connected);
        let published: u64 =
            self.ups.values().map(|u| u.up.published).sum::<u64>() + self.total_published;
        let dropped: u64 =
            self.ups.values().map(|u| u.up.dropped).sum::<u64>() + self.total_dropped;
        for (stat, v) in [
            (tree::Stat::Upstreams, self.ups.len() as u64),
            (tree::Stat::Connected, connected),
            (tree::Stat::Published, published),
            (tree::Stat::Dropped, dropped),
        ] {
            if self.stats_shown.get(&stat) != Some(&v) {
                self.stats_shown.insert(stat, v);
                host.update(
                    &tree::stat(stat.name()),
                    Sample {
                        v: Value::UInt(v),
                        q: Quality::Good,
                        t: now,
                    },
                );
            }
        }
        let status = if count(State::Failed) > 0 {
            State::Failed.name()
        } else if count(State::Waiting) > 0 {
            State::Waiting.name()
        } else if count(State::Connecting) > 0 {
            State::Connecting.name()
        } else if connected > 0 {
            State::Connected.name()
        } else if self.ups.is_empty() {
            tree::IDLE
        } else {
            State::Disabled.name()
        };
        let error = self
            .ups
            .values()
            .find(|u| !u.up.error.is_empty())
            .map(|u| format!("{}: {}", u.up.def.name, u.up.error))
            .unwrap_or_default();
        let last = self.ups.values().map(|u| u.up.last_publish).max();
        let last = last.filter(|t| *t > 0).map(rfc3339).unwrap_or_default();
        let backlog: u64 = self
            .ups
            .values()
            .map(|u| (u.up.queue.len() + u.up.held.len()) as u64)
            .sum();
        for (name, v) in [
            ("status", Value::from(status)),
            ("error", Value::from(error)),
            ("last_sent", Value::from(last)),
            ("backlog", Value::UInt(backlog)),
        ] {
            if self.root_shown.get(name) != Some(&v) {
                self.root_shown.insert(name, v.clone());
                host.update(
                    name,
                    Sample {
                        v,
                        q: Quality::Good,
                        t: now,
                    },
                );
            }
        }
    }

    /// The names of the runtime upstreams (those the store holds).
    fn runtime_names(&self) -> Vec<String> {
        self.ups
            .values()
            .filter(|u| !u.up.def.from_config)
            .map(|u| u.up.def.name.clone())
            .collect()
    }

    fn add(
        &mut self,
        host: &mut dyn Host,
        def: Def,
        rights: Option<Rights>,
    ) -> Result<(), AppError> {
        if self.ups.contains_key(&def.name) {
            return Err(invalid(format!("name: {} exists", def.name)));
        }
        if self.ups.len() >= MAX_UPSTREAMS {
            return Err(AppError::new(
                Status::ResourceExhausted,
                format!("at most {MAX_UPSTREAMS} upstreams"),
            ));
        }
        if !def.from_config {
            if let Some(r) = &rights {
                store::put_rights(host, &def.name, r)?;
            }
            store::put_def(host, &def)?;
            let mut names = self.runtime_names();
            names.push(def.name.clone());
            self.unloaded.retain(|n| *n != def.name);
            store::put_index(host, &self.with_unloaded(names))?;
        }
        let name = def.name.clone();
        Self::declare(host, &def);
        let up = Upstream::new(def, rights, self.ctx());
        self.ups.insert(name.clone(), up);
        self.subscribe_all(host, &name);
        let now = host.now_us();
        if let Some(up) = self.ups.get_mut(&name) {
            up.show(host, now);
        }
        self.arm(host, &name);
        Ok(())
    }

    fn remove(&mut self, host: &mut dyn Host, name: &str) -> Result<(), AppError> {
        let Some(mut up) = self.ups.remove(name) else {
            return Err(AppError::new(Status::NotFound, name));
        };
        if up.up.def.from_config {
            self.ups.insert(name.to_owned(), up);
            return Err(AppError::new(
                Status::NotSupported,
                "fixed in the link's params: removed there",
            ));
        }
        if let Some(t) = up.up.timer.take() {
            host.cancel_timer(t);
            self.timers.remove(&t.0);
        }
        let now = host.now_us();
        up.p.removed(&mut up.up, host, now);
        up.close(host);
        self.total_published += up.up.published;
        self.total_dropped += up.up.dropped;
        self.unsubscribe_all(host, name, &up.up.def.select);
        host.remove_node(name);
        store::delete(host, name, P::SLOT);
        store::put_index(host, &self.with_unloaded(self.runtime_names()))?;
        P::changed(&mut self.link, &mut self.ups, host);
        Ok(())
    }

    /// `names` and the stored upstreams that did not load: the index to write.
    fn with_unloaded(&self, mut names: Vec<String>) -> Vec<String> {
        for n in &self.unloaded {
            if !names.contains(n) {
                names.push(n.clone());
            }
        }
        names
    }

    /// The form of an Edit: the stored fields with the given ones over them.
    fn edited(&self, name: &str, args: &Args) -> Result<Def, AppError> {
        let up = self
            .ups
            .get(name)
            .ok_or_else(|| AppError::new(Status::NotFound, name))?;
        let mut m = up.up.def.fields();
        for (k, v) in args {
            match v {
                // not given (spec 05 0.2.38: no parameter here says `clears`): kept
                Value::Null => {}
                Value::Str(s) if s.is_empty() && k != "select" => {
                    m.remove(k);
                }
                v => {
                    m.insert(k.clone(), v.clone());
                }
            }
        }
        Def::parse::<P>(name, &m, self.site.as_deref(), self.net.as_deref(), false).map_err(invalid)
    }

    /// A stored upstream this build does not load: shown with why, and removable.
    fn declare_unloaded(host: &mut dyn Host, name: &str, why: String) {
        host.declare_node(name, wyrm_core::NodeMeta::folder());
        let error = tree::leaf(name, "error");
        host.declare_node(
            &error,
            wyrm_core::NodeMeta::leaf(wyrm_core::TypeCode::String)
                .attr("description", "Why this build does not load it."),
        );
        let t = host.now_us();
        host.update(
            &error,
            Sample {
                v: Value::Str(why),
                q: Quality::Good,
                t,
            },
        );
        host.declare_action(name, "remove", tree::remove_action());
    }
}

impl<P: Platform> App for Uplink<P> {
    const NAME: &'static str = P::NAME;
    const VERSION: &'static str = P::VERSION;
    /// `site`, `own` and `net` come from the host where it is native (ADR 0074).
    const PLACE: bool = true;

    fn start(host: &mut dyn Host, config: Value) -> Result<Self, AppError> {
        let Params {
            site,
            own,
            net,
            upstreams: configured,
        } = params_of(config)?;
        // the link root belongs to the host; the action and the leaves go on it
        host.declare_action("", tree::ADD, tree::add_action::<P>());
        for l in tree::RootLeaf::ALL {
            let meta = match l {
                tree::RootLeaf::Status => tree::root_status_node(),
                l => wyrm_core::NodeMeta::leaf(l.ty()).attr("description", l.about()),
            };
            host.declare_node(l.name(), meta);
        }
        host.declare_node(tree::STATS, wyrm_core::NodeMeta::folder());
        for n in tree::Stat::ALL {
            host.declare_node(
                &tree::stat(n.name()),
                wyrm_core::NodeMeta::leaf(wyrm_core::TypeCode::Number),
            );
        }
        let mut app = Uplink {
            site,
            own,
            net,
            ups: BTreeMap::new(),
            link: P::Link::default(),
            timers: HashMap::new(),
            subs: BTreeMap::new(),
            sub_owner: HashMap::new(),
            total_published: 0,
            total_dropped: 0,
            stats_shown: BTreeMap::new(),
            root_shown: BTreeMap::new(),
            unloaded: Vec::new(),
        };
        // from the link's params first: a name there wins over a stored one
        for v in configured {
            match Def::from_value::<P>(&v, app.site.as_deref()).and_then(|mut d| {
                d.from_config = true;
                if let Some(net) = app.net.as_deref() {
                    platform::check_net(net, &d.endpoint())?;
                }
                Ok(d)
            }) {
                Ok(d) => {
                    if let Err(e) = app.add(host, d, None) {
                        host.log(Level::Error, &format!("params.upstreams: {}", e.msg));
                    }
                }
                Err(e) => host.log(Level::Error, &format!("params.upstreams: {e}")),
            }
        }
        let index = match store::load_index(host) {
            Ok(i) => i,
            Err(e) => {
                host.log(Level::Error, &format!("store index unreadable: {e}"));
                Vec::new()
            }
        };
        for name in index {
            if app.ups.contains_key(&name) {
                host.log(
                    Level::Warn,
                    &format!("uplink {name}: the stored one is hidden by the link's params"),
                );
                continue;
            }
            match store::load_def::<P>(host, &name, app.site.as_deref()) {
                Ok(d) => {
                    let rights = store::load_rights(host, &name);
                    let none = rights.is_none();
                    if let Err(e) = app.add(host, d, rights) {
                        host.log(Level::Error, &format!("uplink {name}: {}", e.msg));
                    } else if none {
                        // kept without its author's rights: it sends nothing until an Edit
                        let msg = "no author rights kept: Edit it";
                        host.log(Level::Warn, &format!("uplink {name}: {msg}"));
                        if let Some(up) = app.ups.get_mut(&name) {
                            up.close(host);
                            up.up.state = State::Failed;
                            up.up.error = msg.into();
                            let now = host.now_us();
                            up.show(host, now);
                        }
                    }
                }
                Err(e) => {
                    host.log(
                        Level::Error,
                        &format!("uplink {name}: {e}; kept in the store"),
                    );
                    Self::declare_unloaded(host, &name, e.to_string());
                    app.unloaded.push(name);
                }
            }
        }
        let now = host.now_us();
        app.show_stats(host, now);
        Ok(app)
    }

    fn on_set(
        &mut self,
        host: &mut dyn Host,
        path: &str,
        value: Value,
        _who: &Who,
    ) -> Result<(), AppError> {
        let Some(name) = path.strip_suffix("/enabled") else {
            return Err(AppError::new(Status::NotSupported, path));
        };
        let mut value = value;
        let on = <bool as ArgValue>::from_value(&mut value)
            .map_err(|_fault| invalid("enabled: true or false"))?;
        let up = self
            .ups
            .get_mut(name)
            .ok_or_else(|| AppError::new(Status::NotFound, name))?;
        if up.up.def.from_config {
            return Err(AppError::new(
                Status::NotSupported,
                "fixed in the link's params",
            ));
        }
        up.up.def.enabled = on;
        store::put_def(host, &up.up.def)?;
        up.restart(host);
        let now = host.now_us();
        up.show(host, now);
        self.arm(host, name);
        self.show_stats(host, now);
        Ok(())
    }

    fn on_invoke(
        &mut self,
        host: &mut dyn Host,
        path: &str,
        action: &str,
        args: Value,
        who: &Who,
    ) -> Result<Value, AppError> {
        let m = args_of(args)?;
        let now = host.now_us();
        if path.is_empty() {
            if action != tree::ADD {
                return Err(AppError::new(Status::NotSupported, action));
            }
            let mut fields = m;
            let name = platform::text(&fields, "name")
                .ok()
                .flatten()
                .ok_or_else(|| invalid("name: required"))?;
            fields.retain(|k, _| k != "name");
            let def = Def::parse::<P>(
                &name,
                &fields,
                self.site.as_deref(),
                self.net.as_deref(),
                false,
            )
            .map_err(invalid)?;
            let rights = author_rights(who, &def.select)?;
            self.add(host, def, Some(rights))?;
            self.show_stats(host, now);
            return Ok(Value::Null);
        }
        let name = path.to_owned();
        if action == "remove" && self.unloaded.contains(&name) {
            // a stored upstream this build does not load: only its removal
            host.remove_node(&name);
            store::delete(host, &name, P::SLOT);
            self.unloaded.retain(|n| *n != name);
            store::put_index(host, &self.with_unloaded(self.runtime_names()))?;
            return Ok(Value::Null);
        }
        if !self.ups.contains_key(&name) {
            return Err(AppError::new(Status::NotFound, path));
        }
        match action {
            "set_password" => {
                let pw = decode::field::<String>(&m, "password")
                    .map_err(|_fault| invalid("password: text"))?
                    .unwrap_or_default();
                if pw.is_empty() {
                    host.store_delete(&store::secret_key(&name));
                } else {
                    host.store_put(&store::secret_key(&name), pw.as_bytes())?;
                }
                let Some(up) = self.ups.get_mut(&name) else {
                    return Err(AppError::new(Status::NotFound, name));
                };
                up.restart(host);
                up.show(host, now);
                self.arm(host, &name);
                self.show_stats(host, now);
                Ok(Value::Null)
            }
            "test_connection" => {
                let ctx = ctx_of(&self.site, &self.own);
                let Some(up) = self.ups.get_mut(&name) else {
                    return Err(AppError::new(Status::NotFound, name));
                };
                let (ok, message) = match up.test(host, now, ctx) {
                    Ok(m) => (true, m),
                    Err(m) => (false, m),
                };
                Ok(Value::Map(BTreeMap::from([
                    ("success".to_owned(), Value::Bool(ok)),
                    ("message".to_owned(), Value::Str(message)),
                ])))
            }
            "edit" => {
                if self.ups[&name].up.def.from_config {
                    return Err(AppError::new(
                        Status::NotSupported,
                        "fixed in the link's params",
                    ));
                }
                let def = self.edited(&name, &m)?;
                // the editor's rights from now on: they must cover the new `select`
                let rights = author_rights(who, &def.select)?;
                let old = &self.ups[&name].up.def;
                // a secret goes only where it was set for: a new endpoint, TLS setting or CA
                // drops it (Set password again), so an edit cannot send it elsewhere
                let moved = old.endpoint() != def.endpoint()
                    || old.insecure_plaintext != def.insecure_plaintext
                    || old.ca_pem != def.ca_pem;
                store::put_rights(host, &name, &rights)?;
                store::put_def(host, &def)?;
                if moved {
                    host.store_delete(&store::secret_key(&name));
                }
                let ctx = ctx_of(&self.site, &self.own);
                let Some(up) = self.ups.get_mut(&name) else {
                    return Err(AppError::new(Status::NotFound, name));
                };
                let old = std::mem::replace(&mut up.up.def, def);
                up.up.rights = Some(rights);
                up.up.readable.clear();
                // on the old session still: what the platform had there and the edit lets go
                up.p.edited(&mut up.up, host, now, &old, moved, ctx);
                // what is queued was taken with the previous author's rights: only what the
                // editor may read goes on (to a moved endpoint too), the rest counts as dropped
                let queue = std::mem::take(&mut up.up.queue);
                for item in queue {
                    if up.up.may_send(&item.key) {
                        up.up.queue.push_back(item);
                    } else {
                        up.up.dropped += 1;
                    }
                }
                up.up.held.clear();
                up.up.last_sent.clear();
                up.restart(host);
                Self::declare(host, &up.up.def);
                // subscribed again even with the same `select`: the current values come with
                // the new subscriptions, and the edit cleared what the upstream had sent
                self.unsubscribe_all(host, &name, &old.select);
                self.subscribe_all(host, &name);
                P::changed(&mut self.link, &mut self.ups, host);
                let Some(up) = self.ups.get_mut(&name) else {
                    return Err(AppError::new(Status::NotFound, name));
                };
                up.show(host, now);
                self.arm(host, &name);
                self.show_stats(host, now);
                Ok(Value::Null)
            }
            "remove" => {
                self.remove(host, &name)?;
                self.show_stats(host, now);
                Ok(Value::Null)
            }
            _ => Err(AppError::new(Status::NotSupported, action)),
        }
    }

    fn on_timer(&mut self, host: &mut dyn Host, timer: TimerId) {
        let Some(name) = self.timers.remove(&timer.0) else {
            return;
        };
        let now = host.now_us();
        let ctx = ctx_of(&self.site, &self.own);
        let Some(up) = self.ups.get_mut(&name) else {
            return;
        };
        if up.up.timer != Some(timer) {
            return;
        }
        up.up.timer = None;
        up.tick(host, now, ctx, &self.link);
        up.p.after_tick(&mut up.up, &mut self.link, host, ctx);
        up.show(host, now);
        self.arm(host, &name);
        self.show_stats(host, now);
    }

    fn on_value(&mut self, host: &mut dyn Host, sub: SubId, key: &str, sample: Sample) {
        let Some((name, _)) = self.sub_owner.get(&sub.0) else {
            return;
        };
        if let Some(own) = &self.own {
            if key == own || key.starts_with(&format!("{own}/")) {
                return;
            }
        }
        let now = host.now_us();
        let ctx = ctx_of(&self.site, &self.own);
        if let Some(up) = self.ups.get_mut(name) {
            if up.up.may_send(key) {
                up.take(&mut self.link, host, now, key, sample, ctx);
            }
        }
    }

    fn on_reply(&mut self, host: &mut dyn Host, req: ReqId, result: Result<Value, AppError>) {
        P::on_reply(&mut self.link, &mut self.ups, host, req, result);
        let now = host.now_us();
        for up in self.ups.values_mut() {
            up.show(host, now);
        }
    }

    fn on_list(&mut self, host: &mut dyn Host, sub: SubId, _key: &str, change: ListChange) {
        P::on_list(&mut self.link, &mut self.ups, host, sub, change);
    }

    fn stop(&mut self, host: &mut dyn Host) {
        for up in self.ups.values_mut() {
            up.close(host);
        }
    }
}
