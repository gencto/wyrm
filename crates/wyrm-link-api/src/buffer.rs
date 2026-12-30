//! [`BufferHost`]: the one command buffer every host uses (ADR 0023).
//!
//! An app acts through the `Host` trait during one event. `BufferHost` records those effects as
//! [`Command`]s. The runtime applies them after the event returns, and drops them all when the event
//! fails. The type is owned and `'static`, so a WASM host can keep it in its `Store`.

use core::net::IpAddr;
use std::collections::{HashMap, HashSet};

use wyrm_core::keyspace;
use wyrm_core::{ActionMeta, NodeMeta, Perm, Sample, Status, Value};

use crate::io::{Datagram, Handle, ModemLines, PortId, SerialSettings, SockId, UdpOptions};
use crate::{no_serial, no_udp, AppError, ConnId, Dot, Host, Level, ReqId, SubId, TimerId};

fn exhausted(what: &str) -> AppError {
    AppError::new(Status::ResourceExhausted, what)
}

/// Store quota unit: each entry costs its key and value length rounded up to this, and at least
/// this (one file per key on disk, ADR 0023).
pub const STORE_BLOCK: u64 = 4096;
/// Longest store key, in bytes.
pub const MAX_STORE_KEY_LEN: usize = 256;
/// Keys in one link's store.
pub const MAX_STORE_KEYS: usize = 10_000;
/// Actions on one node.
pub const MAX_ACTIONS: usize = 64;

/// What one store entry counts toward the quota: key and value length in [`STORE_BLOCK`]s,
/// at least one block.
pub fn store_cost(key_len: usize, value_len: usize) -> u64 {
    let n = (key_len as u64).saturating_add(value_len as u64);
    n.div_ceil(STORE_BLOCK).max(1).saturating_mul(STORE_BLOCK)
}

/// Most bytes, as [`size`] counts them, of the commands of one event.
pub const MAX_COMMAND_BYTES: usize = wyrm_core::budget::MAX_DECODED_BYTES;

/// Bytes of an encoding, with the room each item takes in memory: an array of small numbers is far
/// larger there than on the wire.
struct Size(usize);

impl minicbor::encode::Write for Size {
    type Error = core::convert::Infallible;
    fn write_all(&mut self, buf: &[u8]) -> Result<(), Self::Error> {
        self.0 = self.0.saturating_add(ITEM).saturating_add(buf.len());
        Ok(())
    }
}

/// A command without what it points to.
const COMMAND: usize = core::mem::size_of::<Command>();
const ITEM: usize = core::mem::size_of::<Value>();

/// About what `v` holds in memory. One that does not encode is not sent either: as large as can be.
fn size(v: &impl minicbor::Encode<()>) -> usize {
    let mut n = Size(0);
    match minicbor::encode(v, &mut n) {
        Ok(()) => n.0,
        Err(_e) => usize::MAX,
    }
}

/// Longest address or name an app gives for a host or a serial port: a DNS name has at most 253
/// characters.
pub const MAX_NAME_LEN: usize = 255;
/// Longest line of the app's log, bytes; the rest is cut.
pub const MAX_LOG_LEN: usize = 4096;
/// Longest text of the app that an error repeats, bytes.
const MAX_SHOWN_LEN: usize = 256;

/// The start of `s`, at most `max` bytes, on a character's border.
fn cut(s: &str, max: usize) -> &str {
    let end = (0..=max.min(s.len()))
        .rev()
        .find(|i| s.is_char_boundary(*i))
        .unwrap_or(0);
    s.get(..end).unwrap_or_default()
}

/// A text of the app for an error: as long as the app likes, so cut before it is copied.
fn shown(s: &str) -> &str {
    cut(s, MAX_SHOWN_LEN)
}

/// A host or port name of the app, before anything repeats it.
fn check_name(what: &str, s: &str) -> Result<(), AppError> {
    if s.len() > MAX_NAME_LEN {
        return Err(AppError::new(
            Status::InvalidParameter,
            format!("{what}: at most {MAX_NAME_LEN} bytes"),
        ));
    }
    Ok(())
}

/// An action name: one key segment, not `.` or `..` (it becomes `~act/<name>`).
pub fn check_action_name(name: &str) -> Result<(), AppError> {
    if Dot::from_name(name).is_some() || keyspace::validate_segment(name).is_err() {
        return Err(AppError::new(
            Status::InvalidParameter,
            format!("{:?} is not an action name (one key segment)", shown(name)),
        ));
    }
    Ok(())
}

/// One effect of an event, applied by the runtime after the event returns.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    DeclareNode(String, NodeMeta),
    DeclareAction(String, String, ActionMeta),
    RemoveNode(String),
    Update(String, Sample),
    /// Timer id and delay in milliseconds.
    SetTimer(TimerId, u64),
    CancelTimer(TimerId),
    StorePut(String, Vec<u8>),
    StoreDelete(String),
    /// A node key, or `<prefix>/**` for a subtree.
    Subscribe(SubId, String),
    /// A reactive list of a node's children (ADR 0025); `true`: each child's whole `~meta`.
    List(SubId, String, bool),
    /// Ends a subscription or a list.
    Unsubscribe(SubId),
    Set(ReqId, String, Value),
    Invoke(ReqId, String, String, Value),
    Log(Level, String),
}

/// What the runtime gives the buffer: reads and the network, which do not wait for the commit.
pub trait Services {
    fn now_us(&self) -> u64;
    fn store_get(&self, key: &str) -> Option<Vec<u8>>;
    /// Quota the link's store uses now ([`store_cost`] of each entry), without this event's
    /// pending writes.
    fn store_used(&self) -> u64;
    /// Keys in the link's store now, without this event's pending writes.
    fn store_keys(&self) -> usize;
    /// The value length of `key` in the store now; `None` when absent.
    fn store_len(&self, key: &str) -> Option<usize> {
        self.store_get(key).map(|v| v.len())
    }
    /// `Err` when this host gives the link no store (no data directory or no store key):
    /// `store_put` then fails with this error at once.
    fn store_ready(&self) -> Result<(), AppError> {
        Ok(())
    }
    /// The link holds at least `perm` on `key`.
    fn may(&self, key: &str, perm: Perm) -> bool;
    fn tcp_connect(&mut self, addr: &str, port: u16, timeout_ms: u32) -> Result<ConnId, AppError>;
    fn tcp_send(&mut self, c: ConnId, d: &[u8]) -> Result<(), AppError>;
    fn tcp_recv(&mut self, c: ConnId, max: u32, timeout_ms: u32) -> Result<Vec<u8>, AppError>;
    fn tcp_close(&mut self, c: ConnId);
    /// [`Host::tls_connect`]; a host without TLS refuses it.
    fn tls_connect(
        &mut self,
        host: &str,
        port: u16,
        timeout_ms: u32,
        ca_pem: Option<&str>,
    ) -> Result<ConnId, AppError> {
        let _ = (host, port, timeout_ms, ca_pem);
        Err(AppError::new(
            Status::NotSupported,
            "tls_connect: this host has no TLS",
        ))
    }
    /// Start TLS on an open plain connection (`SSLRequest` of PostgreSQL and MySQL), verifying
    /// the server's certificate for `host` as [`tls_connect`](Self::tls_connect) does; the
    /// connection keeps its id. On an error the connection is closed.
    fn tls_upgrade(
        &mut self,
        c: ConnId,
        host: &str,
        timeout_ms: u32,
        ca_pem: Option<&str>,
    ) -> Result<(), AppError> {
        let _ = (c, host, timeout_ms, ca_pem);
        Err(AppError::new(
            Status::NotSupported,
            "tls_upgrade: this host has no TLS",
        ))
    }
    /// [`Host::random_bytes`]: `n` (at most [`crate::MAX_RANDOM_BYTES`], checked by the buffer)
    /// bytes from the host's random source; a host without one refuses it.
    fn random_bytes(&mut self, n: u32) -> Result<Vec<u8>, AppError> {
        let _ = n;
        Err(AppError::new(
            Status::NotSupported,
            "random_bytes: this host has no random source",
        ))
    }
    /// Monotonic clock, microseconds from an unspecified start.
    fn monotonic_us(&self) -> u64 {
        self.now_us()
    }

    // datagrams, serial ports and readiness (ADR 0086): as the methods of [`Host`] with the
    // same names; the buffer passes them on
    fn udp_bind(&mut self, _o: &UdpOptions) -> Result<SockId, AppError> {
        Err(no_udp())
    }
    fn udp_local_addr(&mut self, _s: SockId) -> Result<(IpAddr, u16), AppError> {
        Err(no_udp())
    }
    fn udp_route(&mut self, _addr: IpAddr) -> Result<IpAddr, AppError> {
        Err(no_udp())
    }
    fn udp_resolve(&mut self, _host: &str, _timeout_ms: u32) -> Result<Vec<IpAddr>, AppError> {
        Err(no_udp())
    }
    fn udp_send(
        &mut self,
        _s: SockId,
        _addr: IpAddr,
        _port: u16,
        _data: &[u8],
    ) -> Result<(), AppError> {
        Err(no_udp())
    }
    fn udp_recv(
        &mut self,
        _s: SockId,
        _max: u32,
        _timeout_ms: u32,
    ) -> Result<Option<Datagram>, AppError> {
        Err(no_udp())
    }
    fn udp_join(
        &mut self,
        _s: SockId,
        _group: IpAddr,
        _local: Option<IpAddr>,
    ) -> Result<(), AppError> {
        Err(no_udp())
    }
    fn udp_leave(
        &mut self,
        _s: SockId,
        _group: IpAddr,
        _local: Option<IpAddr>,
    ) -> Result<(), AppError> {
        Err(no_udp())
    }
    fn udp_multicast(&mut self, _s: SockId, _ttl: u8, _loopback: bool) -> Result<(), AppError> {
        Err(no_udp())
    }
    fn udp_close(&mut self, _s: SockId) {}
    fn serial_names(&mut self) -> Vec<String> {
        Vec::new()
    }
    fn serial_open(&mut self, _name: &str, _s: &SerialSettings) -> Result<PortId, AppError> {
        Err(no_serial())
    }
    fn serial_configure(&mut self, _p: PortId, _s: &SerialSettings) -> Result<(), AppError> {
        Err(no_serial())
    }
    fn serial_write(&mut self, _p: PortId, _data: &[u8], _timeout_ms: u32) -> Result<(), AppError> {
        Err(no_serial())
    }
    fn serial_recv(
        &mut self,
        _p: PortId,
        _max: u32,
        _timeout_ms: u32,
        _gap_us: u32,
    ) -> Result<Vec<u8>, AppError> {
        Err(no_serial())
    }
    fn serial_clear(&mut self, _p: PortId, _input: bool, _output: bool) -> Result<(), AppError> {
        Err(no_serial())
    }
    fn serial_set_lines(
        &mut self,
        _p: PortId,
        _rts: Option<bool>,
        _dtr: Option<bool>,
    ) -> Result<(), AppError> {
        Err(no_serial())
    }
    fn serial_lines(&mut self, _p: PortId) -> Result<ModemLines, AppError> {
        Err(no_serial())
    }
    fn serial_break(&mut self, _p: PortId, _ms: u32) -> Result<(), AppError> {
        Err(no_serial())
    }
    fn serial_close(&mut self, _p: PortId) {}
    fn watch(&mut self, _h: Handle) -> Result<(), AppError> {
        Err(AppError::new(
            Status::NotSupported,
            "watch: this host has none",
        ))
    }
    fn unwatch(&mut self, _h: Handle) {}
    /// An `on_ready` for `h` is about to be given to the app: `false` when the handle was closed
    /// or the app took its watch back meanwhile. The watch is used up either way.
    fn take_ready(&mut self, _h: Handle) -> bool {
        false
    }
    /// The instance is gone: close every connection, socket and port it opened.
    fn close_all(&mut self) {}
}

/// Bounds of one link (ADR 0023).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    /// Nodes in the link's tree. The buffer cannot know which paths exist (a re-declare adds
    /// nothing), so the runtime enforces this one when it applies `DeclareNode`.
    pub max_nodes: usize,
    pub max_timers: usize,
    pub max_subs: usize,
    /// Lists at once ([`Host::list`]).
    pub max_lists: usize,
    pub max_inflight: usize,
    pub max_commands: usize,
    /// All commands of one event together, whatever number of values it carries.
    pub max_command_bytes: usize,
    /// Quota of the store, counted in [`store_cost`].
    pub store_bytes: u64,
    pub max_store_keys: usize,
    /// Actions per node. Like `max_nodes`, the runtime enforces it (only it sees the tree).
    pub max_actions: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_nodes: 10_000,
            max_timers: 1_000,
            max_subs: 1_000,
            max_lists: 2_000,
            max_inflight: 100,
            max_commands: 1_000,
            max_command_bytes: MAX_COMMAND_BYTES,
            store_bytes: 1024 * 1024,
            max_store_keys: MAX_STORE_KEYS,
            max_actions: MAX_ACTIONS,
        }
    }
}

/// What the link holds now. The runtime owns these numbers and updates them between events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    pub timers: usize,
    pub subs: usize,
    pub lists: usize,
    pub inflight: usize,
}

/// A `Host` that records commands. One buffer serves many events: call [`BufferHost::finish`] after each.
pub struct BufferHost {
    services: Box<dyn Services + Send>,
    limits: Limits,
    counts: Counts,
    next_id: u64,
    site_prefix: String,
    /// Values the current event carries ([`BufferHost::set_values`]), at least 1.
    values: usize,
    // per-event state
    cmds: Vec<Command>,
    /// What `cmds` hold, of `max_command_bytes`.
    bytes: usize,
    failed: Option<AppError>,
    added_timers: HashSet<u64>,
    added_subs: HashSet<u64>,
    added_lists: HashSet<u64>,
    added_inflight: usize,
    /// Pending store writes: `Some` = put, `None` = delete.
    pending: HashMap<String, Option<Vec<u8>>>,
}

impl BufferHost {
    pub fn new(
        services: Box<dyn Services + Send>,
        limits: Limits,
        counts: Counts,
        next_id: u64,
        site_prefix: String,
    ) -> Self {
        // One trailing `/`, so a match is on a segment boundary: `wy/site/p` is not in `wy/s`.
        let site_prefix = format!("{}/", site_prefix.trim_end_matches('/'));
        Self {
            services,
            limits,
            counts,
            next_id,
            site_prefix,
            values: 1,
            cmds: Vec::new(),
            bytes: 0,
            failed: None,
            added_timers: HashSet::new(),
            added_subs: HashSet::new(),
            added_lists: HashSet::new(),
            added_inflight: 0,
            pending: HashMap::new(),
        }
    }

    /// Ends the event: returns its commands, or the error when the event went over a bound that
    /// the app could not see (a void call). Clears the per-event state either way.
    pub fn finish(&mut self) -> Result<Vec<Command>, AppError> {
        let cmds = std::mem::take(&mut self.cmds);
        self.bytes = 0;
        let failed = self.failed.take();
        self.added_timers.clear();
        self.added_subs.clear();
        self.added_lists.clear();
        self.added_inflight = 0;
        self.pending.clear();
        match failed {
            Some(e) => Err(e),
            None => Ok(cmds),
        }
    }

    /// The next id this buffer hands out. It grows for the life of the runtime.
    pub fn next_id(&self) -> u64 {
        self.next_id
    }

    /// The runtime calls this between events, after it applied the commands.
    pub fn set_counts(&mut self, counts: Counts) {
        self.counts = counts;
    }

    /// The next event carries `n` values ([`crate::App::on_values`]): it may give the commands
    /// that `n` events of one value could.
    pub fn set_values(&mut self, n: usize) {
        self.values = n.max(1);
    }

    pub fn services_mut(&mut self) -> &mut dyn Services {
        &mut *self.services
    }

    fn id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// The event went over a bound: [`finish`](Self::finish) gives the first such error, and no
    /// command of the event is applied.
    pub fn fail(&mut self, e: AppError) {
        self.failed.get_or_insert(e);
    }

    /// Room for one more command that holds `bytes`. At the cap the event is marked failed and the
    /// caller drops its command.
    fn room(&mut self, bytes: usize) -> Result<(), AppError> {
        if self.cmds.len() >= self.limits.max_commands.saturating_mul(self.values) {
            let e = exhausted("too many commands in one event");
            self.fail(e.clone());
            return Err(e);
        }
        let held = self.bytes.saturating_add(bytes).saturating_add(COMMAND);
        if held > self.limits.max_command_bytes {
            let e = exhausted("too many bytes in the commands of one event");
            self.fail(e.clone());
            return Err(e);
        }
        self.bytes = held;
        Ok(())
    }

    /// A void command that holds `bytes`: the buffer keeps it, or marks the event failed when it
    /// cannot.
    fn push(&mut self, bytes: usize, c: Command) {
        if self.room(bytes).is_ok() {
            self.cmds.push(c);
        }
    }

    /// A key a request may name: inside the site, a plain node path (no wildcards, no `.`/`..`),
    /// and within the link's grants. Shape is checked first, so a malformed key never reaches `may`.
    fn check_key(&self, key: &str, perm: Perm) -> Result<(), AppError> {
        self.check_key_of(key, perm, false)
    }

    /// `other_sites`: another site's keys are read (`subscribe`, `list`) under an explicit
    /// grant (ADR 0025, D4); requests (`set`, `invoke`) stay on the link's own site.
    fn check_key_of(&self, key: &str, perm: Perm, other_sites: bool) -> Result<(), AppError> {
        let other = key
            .strip_prefix("wy/")
            .and_then(|r| r.split_once('/'))
            .filter(|_| other_sites && !key.starts_with(&self.site_prefix));
        let rest = match (key.strip_prefix(&self.site_prefix), other) {
            (Some(rest), _) => rest,
            (None, Some((_, rest))) if self.services.may(key, perm) => rest,
            _ => {
                return Err(AppError::new(
                    Status::PermissionDenied,
                    format!("{} is outside {}", shown(key), self.site_prefix),
                ))
            }
        };
        let plain = |seg: &str| Dot::from_name(seg).is_none() && !seg.contains(['*', '$']);
        if rest.is_empty() || keyspace::validate_path(rest).is_err() || !rest.split('/').all(plain)
        {
            return Err(AppError::new(
                Status::InvalidParameter,
                format!("{} is not a node key", shown(key)),
            ));
        }
        if !self.services.may(key, perm) {
            return Err(AppError::new(
                Status::PermissionDenied,
                format!("no grant on {}", shown(key)),
            ));
        }
        Ok(())
    }

    /// Store quota and keys after this event's pending writes, with `pending[key]` replaced by
    /// `next` (`Some(len)` = a put of that length, `None` = a delete). An overwrite costs only the
    /// difference to the stored entry and is never a new key.
    fn store_after(&self, key: &str, next: Option<Option<usize>>) -> (u64, usize) {
        let mut used = self.services.store_used();
        let mut keys = self.services.store_keys();
        let mut account = |k: &str, put: Option<usize>| {
            let stored = self.services.store_len(k);
            if let Some(len) = stored {
                used = used.saturating_sub(store_cost(k.len(), len));
                keys = keys.saturating_sub(1);
            }
            if let Some(len) = put {
                used = used.saturating_add(store_cost(k.len(), len));
                keys += 1;
            }
        };
        for (k, v) in &self.pending {
            if next.is_some() && k == key {
                continue;
            }
            account(k, v.as_ref().map(Vec::len));
        }
        if let Some(put) = next {
            account(key, put);
        }
        (used, keys)
    }

    fn request(&mut self, key: &str, perm: Perm, bytes: usize) -> Result<ReqId, AppError> {
        self.check_key(key, perm)?;
        if self.counts.inflight + self.added_inflight >= self.limits.max_inflight {
            return Err(exhausted("too many requests in flight"));
        }
        self.room(key.len().saturating_add(bytes))?;
        self.added_inflight += 1;
        Ok(ReqId(self.id()))
    }
}

impl Host for BufferHost {
    fn declare_node(&mut self, path: &str, meta: NodeMeta) {
        // `max_nodes` is the runtime's: only it knows whether `path` is new.
        if let Some(actions) = &meta.actions {
            if actions.len() > self.limits.max_actions {
                self.fail(exhausted(&format!(
                    "{path:?}: at most {} actions per node",
                    self.limits.max_actions
                )));
                return;
            }
            if let Some(e) = actions.keys().find_map(|n| check_action_name(n).err()) {
                self.fail(e);
                return;
            }
        }
        let n = path.len().saturating_add(size(&meta));
        self.push(n, Command::DeclareNode(path.to_owned(), meta));
    }

    fn declare_action(&mut self, path: &str, name: &str, action: ActionMeta) {
        if let Err(e) = check_action_name(name) {
            self.fail(e);
            return;
        }
        let n = (path.len() + name.len()).saturating_add(size(&action));
        self.push(
            n,
            Command::DeclareAction(path.to_owned(), name.to_owned(), action),
        );
    }

    fn remove_node(&mut self, path: &str) {
        self.push(path.len(), Command::RemoveNode(path.to_owned()));
    }

    fn update(&mut self, path: &str, sample: Sample) {
        let n = path.len().saturating_add(size(&sample));
        self.push(n, Command::Update(path.to_owned(), sample));
    }

    fn now_us(&self) -> u64 {
        self.services.now_us()
    }

    fn set_timer(&mut self, after_ms: u64) -> Result<TimerId, AppError> {
        if self.counts.timers + self.added_timers.len() >= self.limits.max_timers {
            return Err(exhausted("too many timers"));
        }
        self.room(0)?;
        let id = self.id();
        self.added_timers.insert(id);
        self.cmds.push(Command::SetTimer(TimerId(id), after_ms));
        Ok(TimerId(id))
    }

    fn cancel_timer(&mut self, t: TimerId) {
        self.added_timers.remove(&t.0);
        self.push(0, Command::CancelTimer(t));
    }

    fn store_get(&self, key: &str) -> Option<Vec<u8>> {
        match self.pending.get(key) {
            Some(v) => v.clone(),
            None => self.services.store_get(key),
        }
    }

    fn store_put(&mut self, key: &str, value: &[u8]) -> Result<(), AppError> {
        self.services.store_ready()?;
        if key.is_empty() || key.len() > MAX_STORE_KEY_LEN {
            return Err(exhausted(&format!(
                "a store key is 1 to {MAX_STORE_KEY_LEN} bytes"
            )));
        }
        let (used_now, keys_now) = self.store_after(key, None);
        let (used, keys) = self.store_after(key, Some(Some(value.len())));
        // a write that does not grow the store passes even over the quota (after a smaller
        // `store_mb`), so the app can shrink it; a quota of 0 refuses every write
        let quota = self.limits.store_bytes;
        if quota == 0 || (used > quota && used > used_now) {
            return Err(exhausted("store is full"));
        }
        if keys > self.limits.max_store_keys && keys > keys_now {
            return Err(exhausted(&format!(
                "too many store keys (at most {})",
                self.limits.max_store_keys
            )));
        }
        // the value is held twice: for `store_get`, and as the command
        self.room((key.len() + value.len()).saturating_mul(2))?;
        self.pending.insert(key.to_owned(), Some(value.to_vec()));
        self.cmds
            .push(Command::StorePut(key.to_owned(), value.to_vec()));
        Ok(())
    }

    fn store_delete(&mut self, key: &str) {
        // any key: a store written before the key bound may hold longer ones
        if self.room(key.len() * 2).is_ok() {
            self.pending.insert(key.to_owned(), None);
            self.cmds.push(Command::StoreDelete(key.to_owned()));
        }
    }

    fn subscribe(&mut self, key: &str) -> Result<SubId, AppError> {
        // one final `/**`: a subtree (ADR 0025); the prefix is checked as a node key
        self.check_key_of(key.strip_suffix("/**").unwrap_or(key), Perm::Read, true)?;
        if self.counts.subs + self.added_subs.len() >= self.limits.max_subs {
            return Err(exhausted("too many subscriptions"));
        }
        self.room(key.len())?;
        let id = self.id();
        self.added_subs.insert(id);
        self.cmds
            .push(Command::Subscribe(SubId(id), key.to_owned()));
        Ok(SubId(id))
    }

    fn unsubscribe(&mut self, sub: SubId) {
        self.added_subs.remove(&sub.0);
        self.added_lists.remove(&sub.0);
        self.push(0, Command::Unsubscribe(sub));
    }

    fn list(&mut self, key: &str, full: bool) -> Result<SubId, AppError> {
        self.check_key_of(key, Perm::Read, true)?;
        if self.counts.lists + self.added_lists.len() >= self.limits.max_lists {
            return Err(exhausted("too many lists"));
        }
        self.room(key.len())?;
        let id = self.id();
        self.added_lists.insert(id);
        self.cmds
            .push(Command::List(SubId(id), key.to_owned(), full));
        Ok(SubId(id))
    }

    fn set(&mut self, key: &str, value: Value) -> Result<ReqId, AppError> {
        let id = self.request(key, Perm::Write, size(&value))?;
        self.cmds.push(Command::Set(id, key.to_owned(), value));
        Ok(id)
    }

    fn invoke(&mut self, key: &str, action: &str, request: Value) -> Result<ReqId, AppError> {
        check_action_name(action)?;
        let id = self.request(key, Perm::Read, action.len().saturating_add(size(&request)))?;
        self.cmds.push(Command::Invoke(
            id,
            key.to_owned(),
            action.to_owned(),
            request,
        ));
        Ok(id)
    }

    fn tcp_connect(&mut self, addr: &str, port: u16, timeout_ms: u32) -> Result<ConnId, AppError> {
        check_name("address", addr)?;
        self.services.tcp_connect(addr, port, timeout_ms)
    }

    fn tcp_send(&mut self, c: ConnId, data: &[u8]) -> Result<(), AppError> {
        self.services.tcp_send(c, data)
    }

    fn tcp_recv(&mut self, c: ConnId, max: u32, timeout_ms: u32) -> Result<Vec<u8>, AppError> {
        self.services.tcp_recv(c, max, timeout_ms)
    }

    fn tcp_close(&mut self, c: ConnId) {
        self.services.tcp_close(c);
    }

    fn tls_connect(
        &mut self,
        host: &str,
        port: u16,
        timeout_ms: u32,
        ca_pem: Option<&str>,
    ) -> Result<ConnId, AppError> {
        check_name("host", host)?;
        self.services.tls_connect(host, port, timeout_ms, ca_pem)
    }

    fn tls_upgrade(
        &mut self,
        c: ConnId,
        host: &str,
        timeout_ms: u32,
        ca_pem: Option<&str>,
    ) -> Result<(), AppError> {
        if let Err(e) = check_name("host", host) {
            // as every error of it: the connection is closed
            self.services.tcp_close(c);
            return Err(e);
        }
        self.services.tls_upgrade(c, host, timeout_ms, ca_pem)
    }

    fn random_bytes(&mut self, n: u32) -> Result<Vec<u8>, AppError> {
        if n > crate::MAX_RANDOM_BYTES {
            return Err(AppError::new(
                Status::InvalidParameter,
                format!(
                    "random_bytes: at most {} bytes at a time",
                    crate::MAX_RANDOM_BYTES
                ),
            ));
        }
        self.services.random_bytes(n)
    }

    fn monotonic_us(&self) -> u64 {
        self.services.monotonic_us()
    }

    fn udp_bind(&mut self, o: &UdpOptions) -> Result<SockId, AppError> {
        self.services.udp_bind(o)
    }

    fn udp_local_addr(&mut self, s: SockId) -> Result<(IpAddr, u16), AppError> {
        self.services.udp_local_addr(s)
    }

    fn udp_route(&mut self, addr: IpAddr) -> Result<IpAddr, AppError> {
        self.services.udp_route(addr)
    }

    fn udp_resolve(&mut self, host: &str, timeout_ms: u32) -> Result<Vec<IpAddr>, AppError> {
        check_name("host", host)?;
        self.services.udp_resolve(host, timeout_ms)
    }

    fn udp_send(
        &mut self,
        s: SockId,
        addr: IpAddr,
        port: u16,
        data: &[u8],
    ) -> Result<(), AppError> {
        self.services.udp_send(s, addr, port, data)
    }

    fn udp_recv(
        &mut self,
        s: SockId,
        max: u32,
        timeout_ms: u32,
    ) -> Result<Option<Datagram>, AppError> {
        self.services.udp_recv(s, max, timeout_ms)
    }

    fn udp_join(
        &mut self,
        s: SockId,
        group: IpAddr,
        local: Option<IpAddr>,
    ) -> Result<(), AppError> {
        self.services.udp_join(s, group, local)
    }

    fn udp_leave(
        &mut self,
        s: SockId,
        group: IpAddr,
        local: Option<IpAddr>,
    ) -> Result<(), AppError> {
        self.services.udp_leave(s, group, local)
    }

    fn udp_multicast(&mut self, s: SockId, ttl: u8, loopback: bool) -> Result<(), AppError> {
        self.services.udp_multicast(s, ttl, loopback)
    }

    fn udp_close(&mut self, s: SockId) {
        self.services.udp_close(s)
    }

    fn serial_names(&mut self) -> Vec<String> {
        self.services.serial_names()
    }

    fn serial_open(&mut self, name: &str, s: &SerialSettings) -> Result<PortId, AppError> {
        check_name("port name", name)?;
        self.services.serial_open(name, s)
    }

    fn serial_configure(&mut self, p: PortId, s: &SerialSettings) -> Result<(), AppError> {
        self.services.serial_configure(p, s)
    }

    fn serial_write(&mut self, p: PortId, data: &[u8], timeout_ms: u32) -> Result<(), AppError> {
        self.services.serial_write(p, data, timeout_ms)
    }

    fn serial_recv(
        &mut self,
        p: PortId,
        max: u32,
        timeout_ms: u32,
        gap_us: u32,
    ) -> Result<Vec<u8>, AppError> {
        self.services.serial_recv(p, max, timeout_ms, gap_us)
    }

    fn serial_clear(&mut self, p: PortId, input: bool, output: bool) -> Result<(), AppError> {
        self.services.serial_clear(p, input, output)
    }

    fn serial_set_lines(
        &mut self,
        p: PortId,
        rts: Option<bool>,
        dtr: Option<bool>,
    ) -> Result<(), AppError> {
        self.services.serial_set_lines(p, rts, dtr)
    }

    fn serial_lines(&mut self, p: PortId) -> Result<ModemLines, AppError> {
        self.services.serial_lines(p)
    }

    fn serial_break(&mut self, p: PortId, ms: u32) -> Result<(), AppError> {
        self.services.serial_break(p, ms)
    }

    fn serial_close(&mut self, p: PortId) {
        self.services.serial_close(p)
    }

    fn watch(&mut self, h: Handle) -> Result<(), AppError> {
        self.services.watch(h)
    }

    fn unwatch(&mut self, h: Handle) {
        self.services.unwatch(h)
    }

    fn log(&mut self, level: Level, msg: &str) {
        let msg = cut(msg, MAX_LOG_LEN);
        self.push(msg.len(), Command::Log(level, msg.to_owned()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AppError, ConnId, Host, Level};
    use wyrm_core::{ActionMeta, NodeMeta, Perm, Quality, Sample, Status, Value};

    struct FakeServices {
        used: u64,
        allow: bool,
        stored: HashMap<String, Vec<u8>>,
    }

    impl Services for FakeServices {
        fn now_us(&self) -> u64 {
            42
        }
        fn store_get(&self, key: &str) -> Option<Vec<u8>> {
            self.stored.get(key).cloned()
        }
        fn store_used(&self) -> u64 {
            self.used
                + self
                    .stored
                    .iter()
                    .map(|(k, v)| store_cost(k.len(), v.len()))
                    .sum::<u64>()
        }
        fn store_keys(&self) -> usize {
            self.stored.len()
        }
        fn may(&self, _key: &str, _perm: Perm) -> bool {
            self.allow
        }
        fn tcp_connect(&mut self, _a: &str, _p: u16, _t: u32) -> Result<ConnId, AppError> {
            Ok(ConnId(1))
        }
        fn tcp_send(&mut self, _c: ConnId, _d: &[u8]) -> Result<(), AppError> {
            Ok(())
        }
        fn tcp_recv(&mut self, _c: ConnId, _m: u32, _t: u32) -> Result<Vec<u8>, AppError> {
            Ok(vec![])
        }
        fn tcp_close(&mut self, _c: ConnId) {}
        fn random_bytes(&mut self, n: u32) -> Result<Vec<u8>, AppError> {
            Ok(vec![7; n as usize])
        }
    }

    fn host(used: u64, allow: bool, limits: Limits) -> BufferHost {
        BufferHost::new(
            Box::new(FakeServices {
                used,
                allow,
                stored: HashMap::new(),
            }),
            limits,
            Counts::default(),
            1,
            "wy/s/".into(),
        )
    }

    /// Security review of PR 301: a text of the app is as long as its memory lets it, so no
    /// error and no log line repeats it whole.
    #[test]
    fn a_long_text_of_the_app_is_not_repeated() {
        let mut h = host(0, true, Limits::default());
        let long = "x".repeat(1 << 20);
        let name = "x".repeat(MAX_NAME_LEN + 1);
        let errors = [
            h.tcp_connect(&name, 1, 1).unwrap_err(),
            h.tls_connect(&name, 1, 1, None).unwrap_err(),
            h.tls_upgrade(ConnId(1), &name, 1, None).unwrap_err(),
            h.udp_resolve(&name, 1).unwrap_err(),
            h.serial_open(&name, &SerialSettings::default())
                .unwrap_err(),
        ];
        for e in errors {
            assert_eq!(e.status, Status::InvalidParameter, "{e:?}");
            assert!(e.msg.contains("at most 255"), "{e:?}");
        }
        for e in [
            h.subscribe(&long).unwrap_err(),
            h.subscribe(&format!("wy/s/{long}*")).unwrap_err(),
            h.invoke("wy/s/a", &format!("{long}/"), Value::Null)
                .unwrap_err(),
        ] {
            assert!(e.msg.len() < 400, "{} bytes", e.msg.len());
        }
        h.log(Level::Info, &"\u{20ac}".repeat(1 << 20));
        let Some(Command::Log(_, line)) = h.cmds.last() else {
            panic!("a line")
        };
        assert_eq!(line.len(), MAX_LOG_LEN - 1, "cut on a border");
    }

    fn sample() -> Sample {
        Sample {
            v: Value::Int(1),
            q: Quality::Good,
            t: 0,
        }
    }

    fn exhausted(e: &AppError) -> bool {
        e.status == Status::ResourceExhausted
    }

    /// ADR 0030: the buffer bounds a request before the services see it; a host without a
    /// random source answers `not_supported`.
    #[test]
    fn random_bytes_are_bounded_by_the_buffer() {
        let mut h = host(0, true, Limits::default());
        assert_eq!(h.random_bytes(0).unwrap(), Vec::<u8>::new());
        assert_eq!(h.random_bytes(crate::MAX_RANDOM_BYTES).unwrap().len(), 1024);
        let e = h.random_bytes(crate::MAX_RANDOM_BYTES + 1).unwrap_err();
        assert_eq!(e.status, Status::InvalidParameter, "{e}");
        assert!(h.finish().unwrap().is_empty());
        let mut none = BufferHost::new(
            Box::new(NoServices),
            Limits::default(),
            Counts::default(),
            1,
            "wy/s/".into(),
        );
        assert_eq!(
            none.random_bytes(18).unwrap_err().status,
            Status::NotSupported
        );
    }

    /// Services that keep every default.
    struct NoServices;

    impl Services for NoServices {
        fn now_us(&self) -> u64 {
            0
        }
        fn store_get(&self, _key: &str) -> Option<Vec<u8>> {
            None
        }
        fn store_used(&self) -> u64 {
            0
        }
        fn store_keys(&self) -> usize {
            0
        }
        fn may(&self, _key: &str, _perm: Perm) -> bool {
            false
        }
        fn tcp_connect(&mut self, _a: &str, _p: u16, _t: u32) -> Result<ConnId, AppError> {
            Err(AppError::new(Status::NotSupported, "tcp"))
        }
        fn tcp_send(&mut self, _c: ConnId, _d: &[u8]) -> Result<(), AppError> {
            Err(AppError::new(Status::NotSupported, "tcp"))
        }
        fn tcp_recv(&mut self, _c: ConnId, _m: u32, _t: u32) -> Result<Vec<u8>, AppError> {
            Err(AppError::new(Status::NotSupported, "tcp"))
        }
        fn tcp_close(&mut self, _c: ConnId) {}
    }

    #[test]
    fn store_reads_its_own_writes() {
        let mut h = host(0, true, Limits::default());
        h.store_put("a", &[1]).unwrap();
        assert_eq!(h.store_get("a"), Some(vec![1]));
        h.store_delete("a");
        assert_eq!(h.store_get("a"), None);
        let cmds = h.finish().unwrap();
        assert_eq!(cmds.len(), 2);
        // The overlay is gone after finish.
        assert_eq!(h.store_get("a"), None);
    }

    /// Review of PR 301: the commands of one event are bounded by what they hold too.
    #[test]
    fn the_bytes_of_commands_are_bounded() {
        let limits = Limits {
            max_command_bytes: 64 << 10,
            store_bytes: 1 << 20,
            ..Limits::default()
        };
        let sample = |v| Sample {
            v,
            q: Quality::Good,
            t: 1,
        };
        let big = |n: usize| sample(Value::Bytes(vec![0; n]));
        let acts: [fn(&mut BufferHost, Sample); 4] = [
            |h, s| h.update("a", s),
            |h, s| {
                let attr = [("x".to_owned(), s.v)].into();
                let meta = NodeMeta {
                    attr: Some(attr),
                    ..NodeMeta::default()
                };
                h.declare_node("a", meta);
            },
            |h, s| drop(h.set("wy/s/downstream/x", s.v)),
            |h, _| drop(h.store_put("k", &[0; 10 << 10])),
        ];
        for act in acts {
            let mut h = host(0, true, limits.clone());
            // many values in the event make no more room
            h.set_values(256);
            for _ in 0..3 {
                act(&mut h, big(10 << 10));
            }
            assert_eq!(h.finish().unwrap().len(), 3);
            for _ in 0..8 {
                act(&mut h, big(10 << 10));
            }
            assert!(exhausted(&h.finish().unwrap_err()));
            // the next event starts at zero
            act(&mut h, big(10 << 10));
            assert_eq!(h.finish().unwrap().len(), 1);
        }
        // small on the wire, large in memory
        let mut h = host(0, true, limits);
        h.update("a", sample(Value::Array(vec![Value::Null; 8 << 10])));
        assert!(exhausted(&h.finish().unwrap_err()));
    }

    #[test]
    fn store_put_over_quota_is_refused() {
        let limits = Limits {
            store_bytes: 10,
            ..Limits::default()
        };
        let mut h = host(8, true, limits);
        let e = h.store_put("a", &[1, 2, 3]).unwrap_err();
        assert!(exhausted(&e));
        assert!(h.finish().unwrap().is_empty());
    }

    #[test]
    fn store_put_without_a_store_is_refused() {
        struct NoStore(FakeServices);
        impl Services for NoStore {
            fn now_us(&self) -> u64 {
                self.0.now_us()
            }
            fn store_get(&self, k: &str) -> Option<Vec<u8>> {
                self.0.store_get(k)
            }
            fn store_used(&self) -> u64 {
                0
            }
            fn store_keys(&self) -> usize {
                0
            }
            fn store_ready(&self) -> Result<(), AppError> {
                Err(AppError::new(Status::NotSupported, "no store"))
            }
            fn may(&self, k: &str, p: Perm) -> bool {
                self.0.may(k, p)
            }
            fn tcp_connect(&mut self, a: &str, p: u16, t: u32) -> Result<ConnId, AppError> {
                self.0.tcp_connect(a, p, t)
            }
            fn tcp_send(&mut self, c: ConnId, d: &[u8]) -> Result<(), AppError> {
                self.0.tcp_send(c, d)
            }
            fn tcp_recv(&mut self, c: ConnId, m: u32, t: u32) -> Result<Vec<u8>, AppError> {
                self.0.tcp_recv(c, m, t)
            }
            fn tcp_close(&mut self, c: ConnId) {
                self.0.tcp_close(c)
            }
        }
        let mut h = BufferHost::new(
            Box::new(NoStore(FakeServices {
                used: 0,
                allow: true,
                stored: HashMap::new(),
            })),
            Limits::default(),
            Counts::default(),
            1,
            "wy/s".into(),
        );
        let e = h.store_put("a", &[1]).unwrap_err();
        assert_eq!(e.status, Status::NotSupported);
        assert!(h.finish().unwrap().is_empty());
    }

    #[test]
    fn store_put_replacing_a_key_counts_the_new_size_once() {
        let limits = Limits {
            store_bytes: STORE_BLOCK,
            ..Limits::default()
        };
        let mut h = host(0, true, limits);
        h.store_put("a", &[0; 8]).unwrap();
        h.store_put("a", &[0; 8]).unwrap();
        assert!(h.store_put("b", &[0; 8]).is_err());
    }

    fn stored_host(stored: &[(&str, usize)], limits: Limits) -> BufferHost {
        BufferHost::new(
            Box::new(FakeServices {
                used: 0,
                allow: true,
                stored: stored
                    .iter()
                    .map(|(k, n)| ((*k).to_owned(), vec![0; *n]))
                    .collect(),
            }),
            limits,
            Counts::default(),
            1,
            "wy/s".into(),
        )
    }

    #[test]
    fn each_store_entry_costs_at_least_one_block() {
        assert_eq!(store_cost(1, 0), STORE_BLOCK);
        assert_eq!(store_cost(1, 4095), STORE_BLOCK);
        assert_eq!(store_cost(1, 4096), 2 * STORE_BLOCK);
        let limits = Limits {
            store_bytes: 3 * STORE_BLOCK,
            ..Limits::default()
        };
        let mut h = host(0, true, limits);
        for k in ["a", "b", "c"] {
            h.store_put(k, &[1]).unwrap();
        }
        assert!(exhausted(&h.store_put("d", &[1]).unwrap_err()));
        // a delete in the same event makes room
        h.store_delete("a");
        h.store_put("d", &[1]).unwrap();
    }

    #[test]
    fn a_full_store_still_takes_overwrites_and_shrinks() {
        let limits = Limits {
            store_bytes: 2 * STORE_BLOCK,
            ..Limits::default()
        };
        // full: two one-block entries
        let mut h = stored_host(&[("a", 10), ("b", 10)], limits.clone());
        h.store_put("a", &[0; 100]).unwrap();
        assert!(exhausted(&h.store_put("c", &[1]).unwrap_err()));
        assert!(exhausted(&h.store_put("a", &[0; 5000]).unwrap_err()));
        h.finish().unwrap();
        // over the quota (it was made smaller): a write that does not grow passes
        let small = Limits {
            store_bytes: STORE_BLOCK,
            ..Limits::default()
        };
        let mut h = stored_host(&[("a", 10), ("b", 10)], small);
        h.store_put("a", &[1]).unwrap();
        assert!(exhausted(&h.store_put("c", &[1]).unwrap_err()));
        // but a quota of 0 (`store_mb: 0`) takes nothing
        let none = Limits {
            store_bytes: 0,
            ..Limits::default()
        };
        let mut h = stored_host(&[("a", 10)], none);
        assert!(exhausted(&h.store_put("a", &[1]).unwrap_err()));
    }

    #[test]
    fn store_keys_are_bounded_in_number_and_length() {
        let limits = Limits {
            max_store_keys: 2,
            ..Limits::default()
        };
        let mut h = stored_host(&[("a", 1)], limits);
        h.store_put("b", &[1]).unwrap();
        let e = h.store_put("c", &[1]).unwrap_err();
        assert!(exhausted(&e), "{e:?}");
        // an overwrite is not a new key
        h.store_put("a", &[2]).unwrap();
        h.store_put("b", &[2]).unwrap();
        h.store_delete("a");
        h.store_put("c", &[1]).unwrap();
        h.finish().unwrap();

        let mut h = host(0, true, Limits::default());
        h.store_put(&"k".repeat(MAX_STORE_KEY_LEN), &[1]).unwrap();
        for bad in [String::new(), "k".repeat(MAX_STORE_KEY_LEN + 1)] {
            assert!(exhausted(&h.store_put(&bad, &[1]).unwrap_err()));
        }
        assert_eq!(h.finish().unwrap().len(), 1);

        // a key longer than the bound, written before it: it can still be deleted
        let long = "k".repeat(MAX_STORE_KEY_LEN + 44);
        let mut h = stored_host(&[(long.as_str(), 1)], Limits::default());
        h.store_delete(&long);
        assert_eq!(h.store_get(&long), None);
        assert_eq!(h.finish().unwrap(), [Command::StoreDelete(long)]);
    }

    #[test]
    fn action_names_are_one_segment_and_bounded_per_node() {
        let mut h = host(0, true, Limits::default());
        for bad in ["*", "a/b", ".", "..", "", "$x", "~x", "a*"] {
            let e = h.invoke("wy/s/x", bad, Value::Null).unwrap_err();
            assert_eq!(e.status, Status::InvalidParameter, "{bad:?}");
            h.declare_action("", bad, ActionMeta::new());
            let e = h.finish().unwrap_err();
            assert_eq!(e.status, Status::InvalidParameter, "{bad:?}");
        }
        h.declare_action("", "go.now", ActionMeta::new());
        assert!(h.invoke("wy/s/x", "go-now", Value::Null).is_ok());
        assert_eq!(h.finish().unwrap().len(), 2);

        // inline actions of a node: the same names, at most `max_actions`
        let with = |names: Vec<String>| NodeMeta {
            actions: Some(names.into_iter().map(|n| (n, ActionMeta::new())).collect()),
            ..NodeMeta::default()
        };
        h.declare_node("p", with(vec!["a/b".into()]));
        assert_eq!(h.finish().unwrap_err().status, Status::InvalidParameter);
        let many = (0..=MAX_ACTIONS).map(|i| format!("a{i}")).collect();
        h.declare_node("p", with(many));
        assert!(exhausted(&h.finish().unwrap_err()));
        let enough = (0..MAX_ACTIONS).map(|i| format!("a{i}")).collect();
        h.declare_node("p", with(enough));
        assert_eq!(h.finish().unwrap().len(), 1);
    }

    #[test]
    fn bounds_on_timers_and_commands() {
        let limits = Limits {
            max_timers: 1,
            ..Limits::default()
        };
        let mut h = host(0, true, limits);
        let t = h.set_timer(10).unwrap();
        assert!(exhausted(&h.set_timer(10).unwrap_err()));
        h.cancel_timer(t);
        assert!(h.set_timer(10).is_ok());
        h.finish().unwrap();

        let mut h = host(0, true, Limits::default());
        for _ in 0..1001 {
            h.update("p", sample());
        }
        let e = h.finish().unwrap_err();
        assert!(exhausted(&e));
        // The next event starts clean.
        h.update("p", sample());
        assert_eq!(h.finish().unwrap().len(), 1);
    }

    #[test]
    fn counts_from_the_runtime_are_added_to() {
        let limits = Limits {
            max_subs: 2,
            max_inflight: 1,
            ..Limits::default()
        };
        let counts = Counts {
            subs: 2,
            inflight: 1,
            ..Counts::default()
        };
        let mut h = BufferHost::new(
            Box::new(FakeServices {
                used: 0,
                allow: true,
                stored: HashMap::new(),
            }),
            limits,
            counts,
            1,
            "wy/s/".into(),
        );
        assert!(exhausted(&h.subscribe("wy/s/x").unwrap_err()));
        assert!(exhausted(&h.set("wy/s/x", Value::Int(1)).unwrap_err()));
        h.set_counts(Counts::default());
        assert!(h.subscribe("wy/s/x").is_ok());
    }

    #[test]
    fn re_declares_are_not_counted_by_the_buffer() {
        // The node bound belongs to the runtime: re-declaring existing nodes never fails here.
        let limits = Limits {
            max_nodes: 1,
            ..Limits::default()
        };
        let mut h = host(0, true, limits);
        for _ in 0..3 {
            h.declare_node("a", Default::default());
        }
        assert_eq!(h.finish().unwrap().len(), 3);
    }

    #[test]
    fn requests_check_grants_and_site() {
        let mut h = host(0, false, Limits::default());
        let e = h.set("wy/s/x", Value::Int(1)).unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        let mut h = host(0, true, Limits::default());
        let e = h.set("wy/other/x", Value::Int(1)).unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        // another site: read under a grant (here every key is granted), never written
        assert!(h.subscribe("wy/other/x").is_ok());
        assert!(h.list("wy/other/x", false).is_ok());
        assert_eq!(
            h.invoke("wy/other/x", "a", Value::Null).unwrap_err().status,
            Status::PermissionDenied
        );
        assert_eq!(h.finish().unwrap().len(), 2);
        let r = h.set("wy/s/x", Value::Int(1)).unwrap();
        let s = h.subscribe("wy/s/x").unwrap();
        let i = h.invoke("wy/s/x", "go", Value::Null).unwrap();
        h.log(Level::Info, "hi");
        let cmds = h.finish().unwrap();
        assert!(matches!(&cmds[0], Command::Set(id, k, _) if *id == r && k == "wy/s/x"));
        assert!(matches!(&cmds[1], Command::Subscribe(id, _) if *id == s));
        assert!(matches!(&cmds[2], Command::Invoke(id, ..) if *id == i));
        assert!(matches!(&cmds[3], Command::Log(Level::Info, _)));
        assert!(r.0 < s.0 && s.0 < i.0);
        assert_eq!(h.next_id(), 6);
    }

    #[test]
    fn request_keys_are_validated() {
        for prefix in ["wy/s", "wy/s/"] {
            let mut h = BufferHost::new(
                Box::new(FakeServices {
                    used: 0,
                    allow: true,
                    stored: HashMap::new(),
                }),
                Limits::default(),
                Counts::default(),
                1,
                prefix.into(),
            );
            for bad in [
                "wy/s/../other/p",
                "wy/s//p",
                "wy/s/a/*/p",
                "wy/s/a/**/p",
                "wy/s/a/~set",
                "wy/s/a/$x",
                "wy/s/",
            ] {
                let e = h.set(bad, Value::Int(1)).unwrap_err();
                assert_eq!(e.status, Status::InvalidParameter, "{bad}");
                assert_eq!(
                    h.subscribe(bad).unwrap_err().status,
                    Status::InvalidParameter
                );
                assert_eq!(
                    h.invoke(bad, "a", Value::Null).unwrap_err().status,
                    Status::InvalidParameter
                );
            }
            for outside in ["wy/site/p", "wy/s", "wy/other/p"] {
                let e = h.set(outside, Value::Int(1)).unwrap_err();
                assert_eq!(e.status, Status::PermissionDenied, "{outside}");
            }
            assert!(h.finish().unwrap().is_empty());
            assert!(h.set("wy/s/downstream/plc/p1", Value::Int(1)).is_ok());
            assert_eq!(h.finish().unwrap().len(), 1);
        }
    }

    #[test]
    fn a_subtree_subscription_and_lists() {
        let limits = Limits {
            max_lists: 1,
            ..Limits::default()
        };
        let mut h = host(0, true, limits);
        // `/**` only for subscribe, only at the end, on a node key
        assert!(h.subscribe("wy/s/downstream/plc/**").is_ok());
        for bad in ["wy/s/**/x", "wy/s/a/**/**", "wy/s/*/**"] {
            assert_eq!(
                h.subscribe(bad).unwrap_err().status,
                Status::InvalidParameter,
                "{bad}"
            );
        }
        assert_eq!(
            h.set("wy/s/downstream/plc/**", Value::Int(1))
                .unwrap_err()
                .status,
            Status::InvalidParameter
        );
        assert_eq!(
            h.list("wy/s/downstream/**", false).unwrap_err().status,
            Status::InvalidParameter
        );
        let mut no_grant = host(0, false, Limits::default());
        assert_eq!(
            no_grant.list("wy/x/downstream", false).unwrap_err().status,
            Status::PermissionDenied
        );
        let l = h.list("wy/s/downstream", false).unwrap();
        assert!(exhausted(&h.list("wy/s/downstream/plc", true).unwrap_err()));
        h.unsubscribe(l);
        assert!(h.list("wy/s/downstream/plc", true).is_ok());
        let cmds = h.finish().unwrap();
        assert!(matches!(&cmds[0], Command::Subscribe(_, k) if k == "wy/s/downstream/plc/**"));
        assert!(
            matches!(&cmds[1], Command::List(id, k, false) if *id == l && k == "wy/s/downstream")
        );
        assert!(matches!(&cmds[3], Command::List(_, k, true) if k == "wy/s/downstream/plc"));
        // the runtime's counts bound lists across events
        h.set_counts(Counts {
            lists: 1,
            ..Counts::default()
        });
        assert!(exhausted(&h.list("wy/s/downstream", false).unwrap_err()));
    }
}
