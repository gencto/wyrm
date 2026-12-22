//! Driver framework (ADR 0004): `Connection → Device → Point` drivers on top
//! of the raw layer. A driver declares three typed parameter kinds and the
//! protocol I/O; [`Framework`] provides the tree, generated actions,
//! validate-then-diff edits, typed states with parent→child cascade, the
//! per-connection owner task, batched polling, read-back writes, the
//! quality ladder, and (opt-in) driver actions (on connections, devices and
//! points), diagnostics counters, folders between a device and its points,
//! imports of another system's export (connections at the root, a folder of
//! points into a device), and server kinds (connections that serve the tree
//! to remote clients, ADR 0024).

pub mod branch;
mod diag;
pub mod framework;
pub mod params;
pub mod persist;

pub use framework::{Framework, Tree};
pub use params::{ParamEnum, ParamSpec, Params};

use crate::error::LinkError;
use std::collections::BTreeMap;
use std::future::Future;
use std::time::Duration;
use wyrm_core::named::Named;
use wyrm_core::{ActionMeta, NodeMeta, Value};

/// Point name within its device.
pub type PointId = String;

/// Outcome classes of driver I/O; they decide which node fails.
#[derive(Debug, Clone, PartialEq)]
pub enum DriverError {
    /// The connection is broken: close the transport and reconnect.
    Transport(String),
    /// The device does not answer (timeout); the connection is fine.
    Device(String),
    /// One point failed (protocol exception); the device answered.
    Point(String),
}

impl std::fmt::Display for DriverError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DriverError::Transport(m) => write!(f, "transport: {m}"),
            DriverError::Device(m) => write!(f, "device: {m}"),
            DriverError::Point(m) => write!(f, "point: {m}"),
        }
    }
}

/// One value of a poll ([`Driver::poll_readings`]): a point's value and
/// the time its device measured it.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub point: PointId,
    pub value: Result<Value, DriverError>,
    /// When the device measured it (its own time stamp, microseconds since
    /// the Unix epoch); `None`: when it was read. It becomes the sample's
    /// `t` (spec 03: the time of the measurement, not of publication) when
    /// it lies after the point's last sample and not after the host's
    /// clock; else the sample takes the host's time, because `t` of a point
    /// only grows.
    pub at_us: Option<u64>,
}

impl Reading {
    /// A value read now, without a time of the device's.
    pub fn untimed(point: PointId, value: Result<Value, DriverError>) -> Self {
        Reading {
            point,
            value,
            at_us: None,
        }
    }
}

/// What became of one request on the wire, reported by a driver for the
/// diagnostics of its connection and device (ruling 12, [`Driver::take_outcomes`]).
/// `requests` counts every request; `exceptions`, `timeouts` and `errors`
/// are disjoint classes of the failed ones (so `requests` = answered +
/// exceptions + timeouts + errors). A retry is a request of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Outcome {
    /// A normal reply after `rtt`.
    Reply(Duration),
    /// An exception reply after `rtt`: the device answered, the request failed.
    Exception(Duration),
    /// No reply within the request's timeout.
    Timeout,
    /// An I/O or protocol error (neither a timeout nor an exception).
    Error,
    /// A driver event counted in one of [`Driver::DIAG_EXTRA`] (not a
    /// request): [`Outcome::count`].
    Count(Counter),
}

impl Outcome {
    /// One event of the driver's own counter `counter`, a name of the set
    /// its [`Driver::DIAG_EXTRA`] declares.
    pub fn count<E: Named>(counter: E) -> Self {
        Outcome::Count(Counter {
            set: E::NAMES,
            slot: counter.index(),
        })
    }

    /// Whether this is one event of the driver's own counter `counter`.
    pub fn counts<E: Named>(&self, counter: E) -> bool {
        *self == Outcome::count(counter)
    }
}

/// One of a driver's own diagnostics counters, made from a name of its set
/// by [`Outcome::count`] and by nothing else: the set and the name's place
/// in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counter {
    set: &'static [&'static str],
    slot: usize,
}

impl Counter {
    /// The counter's leaf name.
    pub fn name(self) -> &'static str {
        self.set.get(self.slot).copied().unwrap_or_default()
    }

    /// The counter's place among the counters `of`; `None` for a counter of
    /// another set.
    pub(crate) fn slot_in(self, of: &[&str]) -> Option<usize> {
        (self.set == of && self.slot < of.len()).then_some(self.slot)
    }
}

/// The set of a driver's own diagnostics counters ([`Driver::DIAG_EXTRA`]):
/// the names of one `name_enum!` type, in its order, or none.
#[derive(Debug, Clone, Copy)]
pub struct Counters(diag::Extra);

impl Counters {
    /// No counters beside the framework's.
    pub const NONE: Self = Self(&[]);

    /// The counters `E` names, one leaf per name.
    pub const fn of<E: Named>() -> Self {
        Self(E::NAMES)
    }

    /// The leaf names, in order.
    pub fn names(self) -> &'static [&'static str] {
        self.0
    }
}

/// The level of a node that carries driver actions ([`Driver::actions`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Connection,
    Device,
}

/// The answer of a driver action that is waited for off the connection's
/// owner task ([`Driver::invoke_later`]). It owns what it needs: it borrows
/// neither the transport nor the plan.
pub type Later = std::pin::Pin<Box<dyn Future<Output = Result<Value, LinkError>> + Send>>;

impl<D: Driver> Clone for Target<'_, D> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<D: Driver> Copy for Target<'_, D> {}

/// The node a driver action runs on ([`Driver::invoke`]).
pub enum Target<'a, D: Driver> {
    Connection,
    Device {
        id: &'a str,
        dev: &'a D::Dev,
    },
    /// A point ([`Driver::point_actions`]): its device and its id on it.
    Point {
        device: &'a str,
        dev: &'a D::Dev,
        id: &'a str,
        point: &'a D::Point,
    },
}

/// What a root import ([`Driver::root_imports`]) built from another
/// system's export: connection branches and the driver's report of what it
/// could not map.
#[derive(Debug, Clone, Default)]
pub struct Converted {
    /// Connections with everything below them, imported like `import` at
    /// the root.
    pub connections: Vec<branch::Node>,
    /// Keys of the reply beside the framework's `created` and `reenter`
    /// ([`ReportKey`]), which it may not use.
    pub report: BTreeMap<String, Value>,
}

wyrm_core::name_enum! {
    /// The keys the framework adds to the reply of a root import.
    pub enum ReportKey as "import report key" without codec {
        Created => "created",
        Reenter => "reenter",
    }
}

/// What a device import ([`Driver::device_imports`]) built from another
/// system's export: one folder with the folders and points below it.
#[derive(Debug, Clone)]
pub struct FolderImport {
    /// The folder, imported into the device like `import` of a folder
    /// there.
    pub folder: branch::Node,
    /// Replace a folder of that name (with everything in it).
    pub overwrite: bool,
    /// Fill the folder (ADR 0059): add only the points whose id the device
    /// does not have yet, into the folder if it is there (it may then hold
    /// points only) or into a new one, and keep every point the device has
    /// as it is (its params, its value, its history). The ids left out are
    /// replied as `skipped`. `overwrite` wins over it.
    pub merge: bool,
    /// Keys of the reply beside the framework's `name` (the folder),
    /// `created` (the key of every new node) and, with `merge`, `skipped`,
    /// which win over these.
    pub report: BTreeMap<String, Value>,
}

/// A device of a server connection as planned ([`Driver::serve`]): enabled,
/// with a valid config, and its valid points.
pub struct Served<'a, D: Driver> {
    /// The device's name in the tree.
    pub name: &'a str,
    /// The device's params.
    pub dev: &'a D::Dev,
    /// Its points by id (folders left out: ids are unique on a device).
    pub points: &'a BTreeMap<PointId, D::Point>,
}

/// One request of a server connection's remote side, answered by
/// [`Driver::apply_remote`].
pub struct Remote {
    /// The device the request was for. The request is counted in that
    /// device's diagnostics and in its connection's; `None`: in the
    /// connection's only.
    pub dev: Option<String>,
    /// Run once the framework published the values it changed (the reply
    /// to the remote side, so that it never sees a value before the tree).
    pub done: Option<Box<dyn FnOnce() + Send>>,
}

/// A device that came to a listening connection by itself (ADR 0059): an
/// outstation or meter that dialled in. The framework adds it to the tree
/// like `add_<kind>` on the connection (saved, declared, polled), unless a
/// device of that name is there already (stopped or not: it is left as it
/// is). The driver routes the device's polls to the session it came on by
/// its params (the address it gave), so the name is the driver's stable id
/// of it (`outstation_1024`, `meter_lgz12345678`).
#[derive(Debug, Clone)]
pub struct Arrival<Dev> {
    /// The device's name in the tree (a key segment).
    pub name: String,
    /// Its params, typed: the tree keeps `dev.kind()` and `dev.to_map()`,
    /// checked against the kind's schema like those of `add_<kind>`.
    pub dev: Dev,
    /// A name for people, if the device told one.
    pub display: Option<String>,
}

/// A value a server connection changed: `(device, point id, value)`
/// ([`Driver::take_changed`]).
pub type Changed = (String, PointId, Value);

/// A protocol driver. All I/O methods run on the connection's owner task,
/// one at a time, each bounded by [`Driver::io_timeout`].
pub trait Driver: Sized + Send + Sync + 'static {
    const NAME: &'static str;
    const VERSION: &'static str;
    type Conn: Params;
    type Dev: Params;
    type Point: Params;
    /// The open connection (socket, serial port, session).
    type Transport: Send + 'static;
    /// A cached read plan for one `(device, poll period)` group.
    type Plan: Send + Sync + 'static;

    fn open(conn: &Self::Conn)
        -> impl Future<Output = Result<Self::Transport, DriverError>> + Send;

    /// Liveness probe of one device. `Device` error = no answer; a protocol
    /// exception means the device is alive and should be `Ok`.
    fn ping(
        t: &mut Self::Transport,
        dev: &Self::Dev,
    ) -> impl Future<Output = Result<(), DriverError>> + Send;

    /// Group `points` into reads. Cached until the group changes.
    fn plan(dev: &Self::Dev, points: &[(PointId, Self::Point)]) -> Self::Plan;

    fn poll(
        t: &mut Self::Transport,
        dev: &Self::Dev,
        plan: &Self::Plan,
    ) -> impl Future<Output = Vec<(PointId, Result<Value, DriverError>)>> + Send;

    /// [`Driver::poll`] with the device's own times, and with every value a
    /// point took since the last poll (events kept by the transport), in
    /// the order they came: a point may answer several readings, each
    /// published as its own sample (one that repeats the last value and
    /// quality is not). The framework polls through this. Default: the
    /// values of [`Driver::poll`], each stamped when read.
    fn poll_readings(
        t: &mut Self::Transport,
        dev: &Self::Dev,
        plan: &Self::Plan,
    ) -> impl Future<Output = Vec<Reading>> + Send {
        async move {
            Self::poll(t, dev, plan)
                .await
                .into_iter()
                .map(|(point, value)| Reading::untimed(point, value))
                .collect()
        }
    }

    /// Write `v` (already type-checked by the SDK). No optimistic update:
    /// the framework reads the point back afterwards.
    fn write(
        t: &mut Self::Transport,
        dev: &Self::Dev,
        id: &str,
        point: &Self::Point,
        v: &Value,
    ) -> impl Future<Output = Result<(), DriverError>> + Send;

    /// `type`, `unit`, `writable`, ranges of a point node.
    fn point_meta(point: &Self::Point) -> NodeMeta;

    fn poll_period(point: &Self::Point) -> Duration;

    /// `None` = no periodic device ping.
    fn ping_period(_dev: &Self::Dev) -> Option<Duration> {
        Some(Duration::from_secs(5))
    }

    /// Bound on one ping (and on opening the connection).
    fn io_timeout(_conn: &Self::Conn) -> Duration {
        Duration::from_secs(2)
    }

    /// Bound on one poll of `plan`, which may take many requests (default:
    /// [`Driver::io_timeout`]). A poll cut by it is a device miss and its
    /// results are lost, so it should grow with the plan.
    fn poll_timeout(conn: &Self::Conn, _plan: &Self::Plan) -> Duration {
        Self::io_timeout(conn)
    }

    /// Bound on one write of `point` (default: [`Driver::io_timeout`]); a
    /// value written in several requests needs more.
    fn write_timeout(conn: &Self::Conn, _point: &Self::Point) -> Duration {
        Self::io_timeout(conn)
    }

    /// Read the point back after a failed write too (not after a broken
    /// connection), for a write that may have gone through in part.
    /// Default: only after a write that succeeded.
    fn read_back_on_error(_dev: &Self::Dev) -> bool {
        false
    }

    /// Heartbeat: publish an unchanged value again once its last sample is
    /// this old (on the next poll). `None` = publish on a change only.
    fn republish(_dev: &Self::Dev) -> Option<Duration> {
        None
    }

    /// A poll that cannot run for [`Driver::stale_misses`] periods in a row
    /// (it waits behind an action or a write) makes its points
    /// `uncertain/stale`: nothing read them meanwhile. `false` for a driver
    /// whose poll reads nothing from the far side but what the transport's
    /// own task received all along (an event-driven bus): a late poll of
    /// such a driver loses nothing, it only publishes later.
    const STALE_WHILE_WAITING: bool = true;

    /// Missed polls before `uncertain/stale` becomes `bad/comm_fail`; also
    /// the poll periods in a row a poll may wait to run (behind an action)
    /// before its points go `uncertain/stale`.
    fn stale_misses() -> u32 {
        3
    }

    /// Values found on this host for a parameter (serial ports). The add
    /// and edit forms show them as the placeholder and in the description.
    fn choices(_param: &str) -> Vec<String> {
        Vec::new()
    }

    /// Name for people of the root action `rescan`, which looks for
    /// [`Driver::choices`] again and refreshes the forms (DSA: "Rescan For
    /// Serial Ports"). `None` = no such action.
    const RESCAN: Option<&'static str> = None;

    /// Driver actions of a connection or device node of `kind` (the node
    /// kind id, `""` on a single-kind level): `(name, meta)`. The meta sets
    /// the level (ADR 0004: reads `read`, value writes `write`, changes of
    /// the tree or config `config`; `config` when unset), the params and
    /// optionally `timeout_ms`, which bounds the call (default:
    /// [`Driver::io_timeout`], and never past the SDK's bound on the call,
    /// `LinkConfig::driver_timeout` without `timeout_ms`: set it for an
    /// action that may take longer). Names of framework actions and `add_*`
    /// are refused. One driver action per connection is queued or running
    /// at a time: while it is, another action of the connection (any
    /// caller, any level) answers `busy` at once, so actions delay the
    /// connection's polls by one action at most. A `~set` to one of its
    /// points answers `busy` at once while a `write` or `config` action
    /// holds it, and queues behind a `read` action (ruling P32: a `read`
    /// action is one bounded request, so `read` callers cannot lock
    /// writers out); keep `read` actions short.
    fn actions(_level: Level, _kind: &str) -> Vec<(&'static str, ActionMeta)> {
        Vec::new()
    }

    /// A driver action whose answer comes later, from the far side through
    /// a task of the transport's own (a telegram of a bus that the
    /// connection listens to): start it here, on the owner task, without
    /// waiting (put the request into the transport's queue now: a future is
    /// lazy, and what it would send when first polled could reach the wire
    /// after the connection stopped), and return the future that only
    /// waits for the answer. The framework awaits it on a task of its own,
    /// bounded like [`Driver::invoke`], so the connection's polls, pings and
    /// writes go on meanwhile. That task ends with the transport: when the
    /// connection stops, is rebuilt (an edit, a restart) or breaks, the
    /// future is dropped and its caller answered `disconnected`, so it never
    /// keeps a handle of an old transport. The action keeps the
    /// connection's action slot until it answers (one driver action per
    /// connection; a `write` or `config` one answers a `~set` `busy` as
    /// long). An error with status `disconnected` does not reconnect here:
    /// the transport's next poll or ping says so. With
    /// [`Driver::DIAGNOSTICS`] the owner calls [`Driver::take_outcomes`]
    /// once this returns and again when the future is done (a cut one
    /// counts one timeout), so a driver that counts the answer reports it
    /// through a part of the transport its clones share. `None` (the
    /// default): the action runs in [`Driver::invoke`].
    fn invoke_later(
        _t: &mut Self::Transport,
        _conn: &Self::Conn,
        _target: Target<'_, Self>,
        _action: &str,
        _args: &Value,
    ) -> Option<Later> {
        None
    }

    /// Driver actions of a point node (a point's own "read now"): the
    /// rules of [`Driver::actions`], and they run through
    /// [`Driver::invoke`] with [`Target::Point`]. Never declared on the
    /// points of a server connection. Default: none.
    fn point_actions(_point: &Self::Point) -> Vec<(&'static str, ActionMeta)> {
        Vec::new()
    }

    /// Run a driver action on the connection's owner task, between polls
    /// (never during one). `args` passed the SDK's check against the
    /// declared params. An error with status `disconnected` means the
    /// transport broke: the framework reconnects.
    fn invoke(
        _t: &mut Self::Transport,
        _conn: &Self::Conn,
        _target: Target<'_, Self>,
        action: &str,
        _args: &Value,
    ) -> impl Future<Output = Result<Value, LinkError>> + Send {
        let e = LinkError::not_supported(format!("action {action}"));
        async move { Err(e) }
    }

    /// Root actions that import another system's export (Modbus:
    /// `import_dsa`): `(name, meta)`. Level `config` when unset, bounded by
    /// [`branch::ACTION_MS`] without `timeout_ms`. Names of framework actions
    /// and `add_*` are refused.
    fn root_imports() -> Vec<(&'static str, ActionMeta)> {
        Vec::new()
    }

    /// Build the connections of a root import from `args` (checked against
    /// the declared params). No I/O: it runs on the link task. The framework
    /// checks every connection first (at most [`branch::MAX_NODES`] nodes in
    /// all, names not taken, params valid like `add_*`), then imports each
    /// like `import` at the root (saved before it is declared, started
    /// stopped, secrets never taken) and replies with [`Converted::report`]
    /// plus `created` (the key of every new node) and `reenter`. A refusal
    /// changes nothing.
    fn convert(action: &str, _args: &Value) -> Result<Converted, LinkError> {
        Err(LinkError::not_supported(format!("action {action}")))
    }

    /// Device actions that import another system's export as one folder
    /// of points (an engineering tool's address list): `(name, meta)`, with
    /// [`Driver::FOLDERS`] only. Level `config` when unset, bounded by
    /// [`branch::ACTION_MS`] without `timeout_ms`. Names of framework
    /// actions and `add_*` are refused.
    fn device_imports() -> Vec<(&'static str, ActionMeta)> {
        Vec::new()
    }

    /// Build the folder of a device import from `args` (checked against the
    /// declared params). No I/O: it runs on the link task. The framework
    /// imports it like `import` of a folder into the device: everything is
    /// checked before anything changes (names, nesting, a point id once on
    /// the device, bounds), the tree is saved, then the nodes are declared
    /// and polled. A refusal changes nothing.
    fn convert_folder(action: &str, _args: &Value) -> Result<FolderImport, LinkError> {
        Err(LinkError::not_supported(format!("action {action}")))
    }

    /// Diagnostics (ruling 12): connections and devices get the value
    /// leaves `requests`, `errors`, `timeouts`, `exceptions`, then
    /// [`Driver::DIAG_EXTRA`], then `last_rtt_ms` and `avg_rtt_ms`, fed by
    /// [`Driver::take_outcomes`]. Off by default.
    const DIAGNOSTICS: bool = false;

    /// Driver-specific counters beside the standard ones: the names of a
    /// `name_enum!` type of the driver ([`Counters::of`]), one leaf per name,
    /// counted by [`Outcome::count`].
    const DIAG_EXTRA: Counters = Counters::NONE;

    /// The link's private directory, told once at each start, before a connection
    /// opens: for state a driver keeps beside its tree. Not called for a link that has
    /// none.
    fn keep_in(_dir: &std::path::Path) {}

    /// Folders (ruling 10): an organisational level between a device and its
    /// points, nested at most [`framework::MAX_FOLDER_DEPTH`] deep, with a
    /// name and nothing else (`add_folder`, `remove` with its contents; no
    /// rename). A point's key gains the folder path, its id stays unique on
    /// the device, so writes and plans do not see folders. Off by default; a
    /// driver that opts in may not have a device param named `folders`.
    const FOLDERS: bool = false;

    /// The outcomes of the requests sent since the last call (drained). The
    /// framework calls it after every ping, poll, write and action and
    /// counts them for that device and its connection.
    fn take_outcomes(_t: &mut Self::Transport) -> Vec<Outcome> {
        Vec::new()
    }

    /// Server kinds (ruling 15, ADR 0024): a connection of this kind serves
    /// its devices to remote clients (a Modbus slave) instead of polling
    /// them. [`Driver::open`] returns the running server. Its points are
    /// never polled or pinged and take `~set` at level write, whatever
    /// [`Driver::point_meta`] says: [`Driver::write`] puts the value into
    /// what the server serves, without a read-back, and the framework
    /// publishes [`Driver::take_changed`]. Requests of the remote side come
    /// through [`Driver::remote`] and [`Driver::apply_remote`] on the owner
    /// task, so they and the tree's sets are applied in one order. Driver
    /// actions of such a connection and its devices are
    /// [`Driver::server_actions`].
    ///
    /// **A server's [`Driver::write`] must not do I/O** (no device, no
    /// socket): it only changes what the server serves. The framework calls
    /// it under the plan's read lock right after [`Driver::serve`], where a
    /// re-plan (and so the link task) waits for it; a write that waits on
    /// I/O there would hold the link for points × [`Driver::write_timeout`].
    fn is_server(_conn: &Self::Conn) -> bool {
        false
    }

    /// A server connection's devices and points as planned, after open and
    /// after every re-plan, on the owner task (never during a request). The
    /// values it serves for them go to [`Driver::take_changed`]; a point
    /// new to the plan has none until the tree sets one. Right after it,
    /// the framework writes ([`Driver::write`]) the tree's last value of
    /// each point new to the server or whose params or device params
    /// changed (after open: every point), so values come from the tree.
    /// Returns the devices the server refuses, with why: they show
    /// `Failed` with that error, the others `Connected`. Neither this nor
    /// the writes after it may do I/O (see [`Driver::is_server`]).
    fn serve(_t: &mut Self::Transport, _devs: &[Served<'_, Self>]) -> Vec<(String, String)> {
        Vec::new()
    }

    /// Wait for the next request of a server connection's remote side and
    /// keep it for [`Driver::apply_remote`]. It must be cancel-safe (the
    /// owner waits for its own requests beside it): await only the receipt.
    /// A `Transport` error (the server stopped) makes the framework reopen.
    /// Never called on a connection that is not a server.
    ///
    /// Contract: after each `Ok(())` the framework calls
    /// [`Driver::apply_remote`] exactly once before it calls `remote` again,
    /// so a driver keeps at most one request taken. A driver that overrides
    /// `remote` must override `apply_remote` too: the default
    /// `apply_remote` answers nothing (the request would be dropped).
    fn remote(_t: &mut Self::Transport) -> impl Future<Output = Result<(), DriverError>> + Send {
        std::future::pending()
    }

    /// Answer the request [`Driver::remote`] took, under the plan's read
    /// lock once the server has the plan in force; the values it changed go
    /// to [`Driver::take_changed`], and [`Remote::done`] carries the answer
    /// (run after the publish).
    ///
    /// Contract (the framework passes `since`, the driver enforces it): a
    /// request received before `since` (when the plan in force began) was
    /// asked of an older plan; the driver must answer it busy and apply
    /// nothing, as a tree set planned before a re-plan is.
    fn apply_remote(_t: &mut Self::Transport, _since: tokio::time::Instant) -> Remote {
        Remote {
            dev: None,
            done: None,
        }
    }

    /// The values a server connection changed since the last call
    /// (drained), published by the framework after [`Driver::serve`],
    /// [`Driver::apply_remote`] and [`Driver::write`].
    fn take_changed(_t: &mut Self::Transport) -> Vec<Changed> {
        Vec::new()
    }

    /// Driver actions of a server connection or of its devices, in place
    /// of [`Driver::actions`] (same rules).
    fn server_actions(_level: Level, _kind: &str) -> Vec<(&'static str, ActionMeta)> {
        Vec::new()
    }

    /// A connection of this kind listens for devices that dial in (ADR
    /// 0059): it is polled like any other, and [`Driver::arrivals`] tells
    /// the framework of the devices that came, which it adds to the tree.
    /// Default `false`.
    fn listens(_conn: &Self::Conn) -> bool {
        false
    }

    /// Wait for the next device that came to a listening connection
    /// ([`Driver::listens`]). It must be cancel-safe (the owner waits for
    /// its own requests beside it): await only a receipt. A `Transport`
    /// error (the listener stopped) makes the framework reopen; another
    /// error is logged and skipped. A device that is in the tree already
    /// is not added again, so a driver may report every session it opens.
    fn arrivals(
        _t: &mut Self::Transport,
    ) -> impl Future<Output = Result<Arrival<Self::Dev>, DriverError>> + Send {
        std::future::pending()
    }

    /// Devices a listening connection may have at most: an arrival beyond
    /// is logged and not added (one that is in the tree already is never
    /// refused). Default 1000.
    fn max_devices(_conn: &Self::Conn) -> usize {
        1000
    }

    /// A device action ([`Driver::actions`]) whose answer is a folder of
    /// points to import into the device (ADR 0059: the points picked from
    /// the device's register book): the framework hands the answer to
    /// [`Driver::convert_folder`] with the action's name, imports the folder
    /// like a device import ([`Driver::device_imports`], with
    /// [`Driver::FOLDERS`]) on the link task, and replies the import's
    /// report. The device's points are polled at once; nothing reconnects.
    fn reads_folder(_action: &str) -> bool {
        false
    }

    /// A note about an open connection (a server listening beyond
    /// loopback): logged at warn when it opens and shown as `attr.warning`
    /// of its `status` leaf while it runs.
    fn status_note(_t: &Self::Transport) -> Option<String> {
        None
    }
}

wyrm_core::name_enum! {
    /// Typed node state (ADR 0004), published in the branch's `status` leaf:
    /// `~val.v` is the state's index in [`NodeState::ALL`].
    pub enum NodeState as "node state" without codec {
        New => "new",
        Connecting => "connecting",
        Connected => "connected",
        Failed => "failed",
        Stopped => "stopped",
        StoppedByParent => "stopped_by_parent",
    }
}

impl NodeState {
    /// The values of the `status` enum leaf, by state ([`Self::label`] of
    /// [`Self::ALL`]); `~val.v` is the index.
    pub fn labels() -> impl Iterator<Item = &'static str> {
        Self::ALL.iter().map(|s| s.label())
    }

    /// The state as the `status` leaf shows it (the DSA labels, plus
    /// `Connecting`).
    pub fn label(self) -> &'static str {
        match self {
            Self::New => "Unknown",
            Self::Connecting => "Connecting",
            Self::Connected => "Connected",
            Self::Failed => "Failed",
            Self::Stopped => "Stopped",
            Self::StoppedByParent => "Stopped by Parent",
        }
    }
}

/// Reconnect delay: `1 s · 2^attempt`, capped at 60 s, scaled by
/// `1 + 0.2 · jitter` with `jitter ∈ [-1, 1]`.
pub fn backoff(attempt: u32, jitter: f64) -> Duration {
    let base = f64::from(1u32 << attempt.min(16)).min(60.0);
    Duration::from_secs_f64(base * (1.0 + 0.2 * jitter.clamp(-1.0, 1.0)))
}

/// Cheap jitter in `[-1, 1]` (not for cryptography).
pub(crate) fn jitter() -> f64 {
    let nanos = wyrm_core::clock::since_epoch().subsec_nanos();
    let mut x = u64::from(nanos) ^ 0x9E37_79B9_7F4A_7C15;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    (x % 2001) as f64 / 1000.0 - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_caps_and_jitters() {
        assert_eq!(backoff(0, 0.0), Duration::from_secs(1));
        assert_eq!(backoff(3, 0.0), Duration::from_secs(8));
        assert_eq!(backoff(10, 0.0), Duration::from_secs(60));
        assert_eq!(backoff(100, 0.0), Duration::from_secs(60));
        assert_eq!(backoff(10, 1.0), Duration::from_secs(72));
        assert_eq!(backoff(10, -1.0), Duration::from_secs(48));
        for _ in 0..100 {
            let j = jitter();
            assert!((-1.0..=1.0).contains(&j));
        }
    }

    #[test]
    fn state_names() {
        assert_eq!(NodeState::StoppedByParent.name(), "stopped_by_parent");
        assert_eq!(NodeState::Connected.name(), "connected");
    }
}
