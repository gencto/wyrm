//! [`Framework`]: a [`Link`] that runs any [`Driver`].
//!
//! Tree: `<conn>/<dev>/<point>`, shaped like the DSA driver framework;
//! with [`Driver::FOLDERS`], `<conn>/<dev>/<f1>/…/<point>` (folders at most
//! [`MAX_FOLDER_DEPTH`] deep, names only: `add_folder` and `remove`). A
//! point's id stays unique on its device, so polls, plans and writes go by
//! `(device, id)` and never see folders.
//! Connections and devices have a `status` enum leaf (Unknown, Connecting,
//! Connected, Failed, Stopped, Stopped by Parent; spec 03 gives containers
//! no `~val`) and an `error` leaf that exists only while there is an error.
//! Actions carry a name for people and a menu group (spec 02): `add_*`
//! (group `new`, one per node kind of the level below), `edit` and `remove`
//! (group `edit`), `restart`, and `stop` or `start`, whichever applies.
//!
//! * One owner task per connection holds the transport and serves `Poll`,
//!   `Ping`, `Write` and `Invoke` requests in order, each against the
//!   current plan generation: a request planned before a re-plan is dropped
//!   (a write or action answers `busy`), never run on what replaced it.
//! * One ticker per `(device, poll period)` group; a tick is skipped while
//!   the previous poll of that group is in flight. Points are polled all the
//!   time (owner decision, ADR 0004 amendment); with `poll_unsubscribed:
//!   false` a tick is also skipped while no point of the group has a
//!   subscriber (only reliable for process links: the in-process `~val`
//!   storage of `wyrmd` always counts as one).
//! * Edits validate first (atomic), then rebuild only what depends on them:
//!   a connection edit tears the owner down completely before the new one
//!   starts; device and point edits re-plan without reconnecting.
//! * A config that fails validation at load keeps its node (`Failed`,
//!   error shown) and stays editable; nothing is deleted.
//! * A poll is bounded by [`Driver::poll_timeout`] and a write by
//!   [`Driver::write_timeout`] (both may take many requests), a ping by
//!   [`Driver::io_timeout`]. A value is published on a change, and again
//!   when unchanged once its last sample is [`Driver::republish`] old.
//!   After a write the point is read back; after a failed one only when
//!   [`Driver::read_back_on_error`] says so.
//! * Driver actions ([`Driver::actions`]) are declared on connections and
//!   devices and run on the owner task ([`Driver::invoke`]), between polls;
//!   the link task does not wait for them.
//! * With [`Driver::DIAGNOSTICS`], connections and devices get diagnostics
//!   value leaves (see `diag`), counted from [`Driver::take_outcomes`] after
//!   every operation; an operation cut by its bound counts one timeout.
//! * Branches (ruling 11, format in `branch`): `copy {name}` on connections,
//!   devices, folders and points (beside the source; a copied connection or
//!   device starts stopped; the sealed secrets go with it, as the
//!   destination is the same); `export` of a connection, device or folder;
//!   `import {json, name?, overwrite?}` of a connection at the root, a
//!   device into a connection, a folder into a device or folder. An import
//!   never takes secrets: they are entered again with `edit`.
//! * Root imports ([`Driver::root_imports`]): the driver turns another
//!   system's export into connection branches ([`Driver::convert`]); the
//!   framework checks them all, then imports each like `import` at the root.
//! * Device imports ([`Driver::device_imports`], with folders): the driver
//!   turns an export into one folder of points ([`Driver::convert_folder`]),
//!   imported like `import` of a folder into the device.
//! * Point actions ([`Driver::point_actions`]) are declared on points and
//!   run like the driver actions of their device.
//! * An action whose answer comes later ([`Driver::invoke_later`]) is
//!   started on the owner task and waited for on a task of its own.
//! * Server kinds ([`Driver::is_server`], ADR 0024): no tickers; every
//!   point takes `~set`, written into what the server serves and published
//!   from it ([`Driver::take_changed`]); the owner hands each plan to the
//!   server ([`Driver::serve`], a re-plan wakes it) and applies the remote
//!   side's requests ([`Driver::remote`]) in the same order as the sets.
//!
//! The framework is not generic: [`Framework`] hands its driver to one
//! `Core` as an object (see `erased`), so a build has one copy of the tree,
//! the tasks and the actions for all its drivers.

use super::branch::{self, Node};
use super::diag;
use super::params::{all_secret_names, normalize, Kind, ParamSpec, Params};
use super::persist::Persist;
use super::{
    backoff, jitter, Changed, Converted, Driver, DriverError, FolderImport, Later, Level,
    NodeState, Outcome, Outcomes, PointId, Reading, Remote, ReportKey, Served, Target,
};
use crate::auth::Caller;
use crate::ctx::{LinkCtx, PointPublisher};
use crate::error::{LinkError, Result};
use crate::link::{Link, ReplySink};
use crate::params::FromParams;
use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tracing::Instrument;
use tracing::{debug, error, warn};
use wyrm_core::clock::now_us;
use wyrm_core::decode::{self, Record};
use wyrm_core::meta::{ActionResult, Editor, ParamMeta, Writable, GROUP_EDIT, GROUP_NEW};
use wyrm_core::{ActionMeta, NodeMeta, Perm, Quality, Sample, Status, TypeCode, Value};

mod actions;
mod branch_ops;
mod config;
mod declare;
pub mod erased;
mod link;
mod load;
mod nodes;
mod owner;
mod status;
pub use config::*;
pub use declare::*;
use erased::*;
pub use link::DynFramework;
use load::*;
use nodes::*;
use owner::*;
use status::*;

/// A new run token: a device gets one when it is added, edited, started or
/// restarted, so the owner forgets what it knew of the device before.
fn run_token() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// What the framework's own tasks ask of its link task ([`LinkCtx::post`],
/// ADR 0059).
enum FwEvent {
    /// A device came to a listening connection: add it.
    Arrive { conn: String, arrival: Came },
    /// A device action answered a folder ([`Driver::reads_folder`]): import
    /// it and answer the caller.
    Import {
        conn: String,
        gen: u64,
        dev: String,
        action: String,
        answer: Value,
        out: ReplySink,
    },
}

/// The [`FwEvent`] in an event of the link's inbox, the one place that
/// unboxes one (they are posted typed, [`LinkCtx::post`] boxes them). Only
/// the framework posts there, so anything else is a bug: warned of and
/// dropped.
fn fw_event(ev: crate::ctx::LinkEvent) -> Option<FwEvent> {
    match ev.downcast::<FwEvent>() {
        Ok(ev) => Some(*ev),
        Err(_) => {
            tracing::warn!("an event of an unknown type in the link's inbox: dropped");
            None
        }
    }
}

/// How deep folders nest below a device ([`Driver::FOLDERS`]).
pub const MAX_FOLDER_DEPTH: usize = 4;

pub const QUAL_STALE: &str = "uncertain/stale";
pub const QUAL_COMM_FAIL: &str = "bad/comm_fail";
pub const QUAL_DISCONNECTED: &str = "bad/disconnected";
pub const QUAL_DEVICE_ERROR: &str = "bad/device_error";
pub const QUAL_CONFIG_ERROR: &str = "bad/config_error";

/// Name of the status leaf under connections and devices (reserved).
pub const STATUS: &str = "status";
/// Name of the error leaf beside `status`; it exists only while there is
/// an error (reserved).
pub const ERROR: &str = "error";

/// A point and the folder it is in.
#[derive(Clone)]
struct PointEntry {
    slot: Slot,
    folder: Folder,
}

struct DevEntry {
    slot: Slot,
    enabled: bool,
    /// See [`run_token`].
    token: u64,
    /// Every point of the device by id (unique across its folders).
    points: BTreeMap<String, PointEntry>,
    /// Every folder (a parent sorts before its children).
    folders: BTreeSet<Folder>,
}

impl Clone for DevEntry {
    fn clone(&self) -> Self {
        Self {
            slot: self.slot.clone(),
            enabled: self.enabled,
            token: run_token(),
            points: self.points.clone(),
            folders: self.folders.clone(),
        }
    }
}

impl DevEntry {
    /// The key of point `id` below the device: `<f1>/…/<id>`.
    fn rel(&self, id: &str) -> String {
        match self.points.get(id) {
            Some(p) => child(&p.folder, id).join("/"),
            None => id.to_owned(),
        }
    }

    /// `folder` has a child (point or folder) named `name`.
    fn taken(&self, folder: &[String], name: &str) -> bool {
        self.points.get(name).is_some_and(|p| p.folder == folder)
            || self.folders.contains(&child(folder, name))
    }

    /// The names of the folders right below `folder`.
    fn subfolders<'a>(&'a self, folder: &'a [String]) -> impl Iterator<Item = &'a str> + 'a {
        self.folders
            .iter()
            .filter(move |f| f.len() == folder.len() + 1 && f.starts_with(folder))
            .map(move |f| f[folder.len()].as_str())
    }

    /// `{points, folders?}` of `folder`, each point as `show` gives it;
    /// `folders` only where there are some.
    fn branch(&self, folder: &[String], show: &dyn Fn(&Slot) -> Map) -> Map {
        let pts: Map = self
            .points
            .iter()
            .filter(|(_, p)| p.folder == folder)
            .map(|(n, p)| (n.clone(), Value::Map(show(&p.slot))))
            .collect();
        let subs: Map = self
            .folders
            .iter()
            .filter(|f| f.len() == folder.len() + 1 && f.starts_with(folder))
            .map(|f| (f[folder.len()].clone(), Value::Map(self.branch(f, show))))
            .collect();
        let mut m = Map::new();
        m.insert("points".into(), Value::Map(pts));
        if !subs.is_empty() {
            m.insert("folders".into(), Value::Map(subs));
        }
        m
    }

    /// The device, its folders and points.
    fn count(&self) -> usize {
        1 + self.folders.len() + self.points.len()
    }

    /// The device as a branch node.
    fn node(&self, name: &str) -> Node {
        Node {
            level: branch::Level::Device,
            name: name.to_owned(),
            params: self.slot.exported(),
            enabled: self.enabled,
            children: self.children(&[]),
        }
    }

    /// The branch nodes of `folder`'s children: folders, then points.
    fn children(&self, folder: &[String]) -> Vec<Node> {
        let subs = self
            .folders
            .iter()
            .filter(|f| f.len() == folder.len() + 1 && f.starts_with(folder))
            .map(|f| Node {
                level: branch::Level::Folder,
                name: f[folder.len()].clone(),
                params: Map::new(),
                enabled: true,
                children: self.children(f),
            });
        let pts = self
            .points
            .iter()
            .filter(|(_, p)| p.folder == folder)
            .map(|(n, p)| Node {
                level: branch::Level::Point,
                name: n.clone(),
                params: p.slot.exported(),
                enabled: true,
                children: Vec::new(),
            });
        subs.chain(pts).collect()
    }
}

struct ConnEntry {
    slot: Slot,
    enabled: bool,
    /// It came with an import, and nobody has entered its params since: an address in them is
    /// not one that a person typed ([`erased::Erased::open`]).
    imported: bool,
    devices: BTreeMap<String, DevEntry>,
    run: Option<ConnRun>,
}

impl ConnEntry {
    /// A connection of a server kind ([`Driver::is_server`]); an invalid
    /// config is not one (it does not run).
    fn server(&self, drv: Drv) -> bool {
        self.slot.cfg.as_deref().is_some_and(|c| drv.is_server(c))
    }

    /// The same connection under another name, stopped.
    fn stopped_copy(&self) -> Self {
        Self {
            slot: self.slot.clone(),
            enabled: false,
            imported: self.imported,
            devices: self.devices.clone(),
            run: None,
        }
    }

    /// The connection as a branch node.
    fn node(&self, name: &str) -> Node {
        Node {
            level: branch::Level::Connection,
            name: name.to_owned(),
            params: self.slot.exported(),
            enabled: self.enabled,
            children: self.devices.iter().map(|(n, d)| d.node(n)).collect(),
        }
    }
}

/// One poll group of a device.
struct Group {
    period: Duration,
    ids: Vec<PointId>,
    plan: Arc<Plan>,
    /// Its poll request: [`POLL_IDLE`], [`POLL_QUEUED`] or [`POLL_RUNNING`].
    inflight: Arc<AtomicU8>,
}

/// No poll of the group is queued or running.
const POLL_IDLE: u8 = 0;
/// A poll of the group waits in the owner's queue.
const POLL_QUEUED: u8 = 1;
/// The owner took the poll and runs it.
const POLL_RUNNING: u8 = 2;

/// What the owner task needs about one device.
struct DevRun {
    cfg: CfgRef,
    /// The device's run token ([`run_token`]).
    token: u64,
    points: BTreeMap<PointId, CfgRef>,
    /// The node key of each point (folders included).
    paths: BTreeMap<PointId, String>,
    groups: Vec<Group>,
}

type DevMap = BTreeMap<String, DevRun>;

/// The devices of a running connection as planned, with the generation of
/// that plan (ruling P19). The link task replaces it on every re-plan
/// (under the write lock). The owner reads it before every request and
/// drops a request of an older generation before it starts (a write or
/// action answers `busy`). I/O already started is not interrupted: a poll
/// or ping runs to its end, and a write that passed the check is sent. Its
/// results, the read-back and every device status are published under the
/// read lock, and only while their generation is still current. So once a
/// re-plan returns, nothing of the old plan publishes any more.
struct View {
    gen: u64,
    devs: Arc<DevMap>,
    /// Every device of the connection, enabled, stopped or invalid (`devs`
    /// has the running ones): an arrival of one of them adds nothing.
    names: Arc<BTreeSet<String>>,
    /// When this plan began: a server's remote request received before it
    /// was asked of an older plan ([`Driver::apply_remote`]).
    since: tokio::time::Instant,
}

type SharedView = Arc<tokio::sync::RwLock<View>>;

enum Req {
    Poll {
        dev: String,
        group: usize,
        /// The plan generation the ticker was started for.
        gen: u64,
        /// The group's state: [`POLL_RUNNING`] once the owner takes the
        /// poll, [`POLL_IDLE`] once it ran or was dropped.
        inflight: Arc<AtomicU8>,
    },
    Ping {
        dev: String,
        gen: u64,
        /// The device's ping flag: one ping queued or running at a time.
        inflight: Arc<AtomicBool>,
    },
    Write {
        dev: String,
        point: String,
        value: Value,
        /// The plan generation when the set came: after a re-plan the write
        /// is refused (`busy`), never sent with what replaced the point.
        gen: u64,
        /// When the caller stops waiting (the SDK's bound on the set): a
        /// write still queued then is dropped, never sent late (P13).
        deadline: tokio::time::Instant,
        reply: oneshot::Sender<Result<()>>,
    },
    /// A driver action on the connection (`dev: None`), a device or one
    /// of its points (`point`).
    Invoke {
        dev: Option<String>,
        point: Option<String>,
        action: String,
        args: Value,
        /// The plan generation when the call came: after a re-plan the
        /// action answers `busy`, never runs on what replaced its node.
        gen: u64,
        /// The action's `timeout_ms`; `None` = [`Driver::io_timeout`].
        bound: Option<Duration>,
        /// When the caller stops waiting: the action never runs past it.
        deadline: tokio::time::Instant,
        reply: ActionReply,
    },
    /// A server connection was re-planned: hand the new plan to the server
    /// ([`Driver::serve`]).
    Serve,
}

/// The connection's action slot ([`ConnRun::acting`]): free.
const SLOT_FREE: u8 = 0;
/// A `read` action holds the slot (one bounded request, ruling P32): a set
/// still queues behind it.
const SLOT_READ: u8 = 1;
/// A `write` or `config` action holds the slot (a scan may take minutes):
/// a set answers `busy`.
const SLOT_HOLD: u8 = 2;

/// The answer to a driver action. It frees the connection's action slot
/// ([`ConnRun::acting`]) just before it answers, or when it is dropped
/// unanswered (the request was dropped, the owner ended): one driver
/// action queued or running per connection (final review I1).
struct ActionReply {
    tx: Option<oneshot::Sender<Result<Value>>>,
    slot: Arc<AtomicU8>,
}

impl ActionReply {
    fn send(mut self, r: Result<Value>) -> std::result::Result<(), Result<Value>> {
        self.slot.store(SLOT_FREE, Ordering::Release);
        match self.tx.take() {
            Some(tx) => tx.send(r),
            None => Err(r),
        }
    }
}

impl Drop for ActionReply {
    fn drop(&mut self) {
        // Only when unanswered: once answered, the slot may already hold
        // the caller's next action.
        if self.tx.is_some() {
            self.slot.store(SLOT_FREE, Ordering::Release);
        }
    }
}

/// A driver action found on a node (`Core::find_action`).
struct FoundAction {
    conn: String,
    dev: Option<String>,
    /// The point of a point action ([`Driver::point_actions`]).
    point: Option<String>,
    timeout_ms: Option<u32>,
    /// What it holds the action slot as: [`SLOT_READ`] or [`SLOT_HOLD`].
    slot: u8,
}

/// The shown [`Driver::status_note`] of a running connection, kept for a
/// new declaration of its `status` leaf (`rescan`).
type NoteSlot = Arc<tokio::sync::Mutex<Option<String>>>;

struct ConnRun {
    tx: mpsc::Sender<Req>,
    /// The action slot: [`SLOT_FREE`], or the level of the driver action
    /// queued or running ([`SLOT_READ`], [`SLOT_HOLD`]). Another action
    /// answers `busy` at once (final review I1); a set does while a
    /// [`SLOT_HOLD`] action holds it (I2, P32).
    acting: Arc<AtomicU8>,
    /// The note its owner shows on the `status` leaf.
    note: NoteSlot,
    /// The plan the owner serves ([`View`]) and its generation.
    view: SharedView,
    gen: u64,
    stop: watch::Sender<bool>,
    owner: JoinHandle<()>,
    tickers: Vec<JoinHandle<()>>,
    tick_stop: watch::Sender<bool>,
    /// Diagnostics of this run (empty at every (re)start).
    book: diag::SharedBook,
    /// The diagnostics flusher and its nudges ([`Driver::DIAGNOSTICS`]).
    flusher: Option<(JoinHandle<()>, diag::Nudge)>,
}

/// The [`Link`] of driver `D`: its tree, tasks and actions are a [`Core`],
/// the same code for every driver.
pub struct Framework<D: Driver> {
    core: Core,
    driver: PhantomData<fn() -> D>,
}

/// The framework of one link, whatever its driver.
struct Core {
    /// The link's driver, behind one object (see `erased`).
    drv: Drv,
    ctx: LinkCtx,
    conns: BTreeMap<String, ConnEntry>,
    poll_unsubscribed: bool,
    /// The sealed copy of the tree in `data_dir` (see `persist`).
    persist: Option<Persist>,
    /// No task of the framework is out of its hands.
    joined: Joined,
}

/// Whether every task that had the driver is in the tree or has ended. The
/// caller of an action may leave at any await, so it says no while tasks are
/// on their way in or out of the tree, and yes only after.
struct Joined(bool);

impl Joined {
    /// Tasks leave the tree, or come into it: no, until [`Joined::end`].
    fn begin(&mut self) -> bool {
        std::mem::replace(&mut self.0, false)
    }

    /// They have ended or are in the tree, all of them (`all`); `was` is what
    /// [`Joined::begin`] gave.
    fn end(&mut self, was: bool, all: bool) {
        self.0 = was && all;
    }

    /// Stop `run`, which is not in the tree any more.
    async fn stop(&mut self, run: ConnRun) {
        let was = self.begin();
        let all = stop_run(run).await;
        self.end(was, all);
    }
}
