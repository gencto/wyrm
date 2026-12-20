//! Mirror devices of the server kind (ADR 0066, amendment of 2026-12-16):
//! a server device with `mirror` serves a subtree of this broker's tree
//! (other links, data flows) as it is, without a point per value.
//!
//! - **Structure.** The device's folder is the prefix (`wy/<site>/…`).
//!   Each node below it is listed one level at a time by `list`
//!   (`~meta?view=list` and its live events, [`WyrmClient::list`]): a node
//!   with a value type is a variable (DataType from `~meta.type`), one
//!   without is a folder, and a node with children is listed in turn (to
//!   [`MAX_DEPTH`] levels). Added and Removed follow the list events; a
//!   removed variable reads `BadNodeIdUnknown` before it goes, so a client
//!   that monitors it sees why. Node ids are the tree keys
//!   (`ns=<server namespace>;s=wy/<site>/downstream/<link>/<path>`).
//! - **Values, lazily.** A variable is subscribed ([`WyrmClient::subscribe`]
//!   of its key) only while an OPC UA client monitors it, or for
//!   [`LINGER`] after a Read: an unmonitored variable costs one node and no
//!   subscription. A new monitored item or a Read waits up to [`FIRST_WAIT`]
//!   for the first value. Quality maps to status codes ([`status_of`]).
//! - **Writes.** Only with the device's `mirror_writable`, only to a node
//!   whose `~meta.writable` is `write`, only from the server's writer, and
//!   only within a `write` grant of this link (ADR 0013): the `~set` is
//!   signed with the link's requester key. Anything else answers
//!   `BadUserAccessDenied` (or `BadNotWritable` when the node takes no
//!   value). The prefix itself needs a `read` grant of the link, or the
//!   device fails with why.
//! - **Bounds.** `mirror_max_nodes` per device (more nodes are left out and
//!   counted), `mirror_max_monitored` subscribed variables per device (one
//!   more monitored item answers `BadTooManyMonitoredItems`, one more Read
//!   `BadResourceUnavailable`).
//!
//! Principle 4 of CLAUDE.md: the mirror reads the tree only by `list`,
//! `subscribe` and `~set` through `wyrm-client`, as any requester.

use crate::conv;
use crate::server::{data_type_id, variant_of, waiting, Nm};
use crate::Dev;
use opcua::server::address_space::{AccessLevel, VariableBuilder};
use opcua::server::{MonitoredItemHandle, SubscriptionCache};
use opcua::types::{
    DataTypeId, DataValue, DateTime, NodeId, StatusCode, Variant, VariantScalarTypeId,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;
use tokio::task::AbortHandle;
use tokio::time::Instant;
use tracing::{debug, info, warn};
use wyrm_client::{Child, ListEvent, SigningTokens, ValEvent, WyrmClient};
use wyrm_core::meta::Writable;
use wyrm_core::{NodeMeta, Perm, Quality, Sample, Status, TypeCode, Value};
use wyrm_link_sdk::driver::framework::{
    QUAL_COMM_FAIL, QUAL_CONFIG_ERROR, QUAL_DEVICE_ERROR, QUAL_DISCONNECTED, QUAL_STALE,
};
use wyrm_link_sdk::{Caller, LinkCtx, LinkError};

/// Levels below a mirror's prefix that are listed.
pub const MAX_DEPTH: usize = 16;
/// How long a new monitored item or a Read waits for a first value.
pub const FIRST_WAIT: Duration = Duration::from_secs(2);
/// How long a variable stays subscribed after its last monitored item or
/// Read.
pub const LINGER: Duration = Duration::from_secs(30);
/// How often subscriptions nobody needs are dropped.
const SWEEP: Duration = Duration::from_secs(5);
/// Longest wait before a failed list or subscription is tried again.
const RETRY_MAX: Duration = Duration::from_secs(30);
/// How long a client's Write waits for the `~set`.
const WRITE_WAIT: Duration = Duration::from_secs(5);
/// Seconds from 1601-01-01 (OPC UA) to 1970-01-01 (Unix).
const UA_EPOCH_S: i64 = 11_644_473_600;

// ---------- the broker side ----------

/// What a mirror reads and writes the tree with: the link's session (reads
/// of `~meta`/`~val` need no token), the link's requester key for `~set`
/// (ADR 0013) and its grants.
#[derive(Clone)]
pub struct Env {
    reader: WyrmClient,
    writer: Option<WyrmClient>,
    site: String,
    link: String,
    grants: Arc<[(String, Perm)]>,
}

impl Env {
    pub fn of(ctx: &LinkCtx) -> Env {
        let writer = ctx.requester_key().map(|key| {
            WyrmClient::new(ctx.client().clone()).with_tokens(Arc::new(
                SigningTokens::new(key, ctx.site()).subject(format!("link:{}", ctx.link())),
            ))
        });
        Env {
            reader: WyrmClient::new(ctx.client().clone()),
            writer,
            site: ctx.site().to_owned(),
            link: ctx.link().to_owned(),
            grants: ctx.grants().to_vec().into(),
        }
    }

    /// The highest grant of this link that covers `key`.
    fn level(&self, key: &str) -> Perm {
        self.grants
            .iter()
            .filter(|(path, _)| covers(path, key))
            .map(|(_, p)| *p)
            .max()
            .unwrap_or(Perm::None)
    }

    /// `who` holds the subtree of param `mirror` at the level its clients
    /// get: `read`, and `write` when it takes their Writes. Nothing to hold
    /// without a mirror, or for a prefix no mirror runs on.
    pub fn held_by(&self, who: &Caller, mirror: &str, writable: bool) -> Result<(), LinkError> {
        if mirror.trim().is_empty() {
            return Ok(());
        }
        let Ok(prefix) = prefix_of(mirror, &self.site, &self.link) else {
            return Ok(());
        };
        let need = if writable { Perm::Write } else { Perm::Read };
        if who.holds_subtree(&prefix, need) {
            return Ok(());
        }
        Err(LinkError::new(
            Status::PermissionDenied,
            format!(
                "mirror {prefix}: the caller needs {} on all of it",
                need.name()
            ),
        ))
    }
}

/// One of the two keys is the other or below it.
pub fn overlaps(a: &str, b: &str) -> bool {
    covers(a, b) || covers(b, a)
}

/// `key` is `scope` or below it.
fn covers(scope: &str, key: &str) -> bool {
    key == scope || key.strip_prefix(scope).is_some_and(|r| r.starts_with('/'))
}

/// The [`Env`] a server connection was parsed with (none outside a link).
/// Not a parameter: two connections with the same params are equal.
#[derive(Clone, Default)]
pub struct EnvSlot(pub Option<Env>);

impl PartialEq for EnvSlot {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for EnvSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() { "Env" } else { "None" })
    }
}

/// Why a mirror device or a value is refused (shown as the device's
/// error, or logged).
#[derive(Debug, Clone, PartialEq)]
pub struct Refused(pub String);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A mirror device as planned.
#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    /// The tree key served at the device's folder.
    pub prefix: String,
    pub writable: bool,
    pub max_nodes: usize,
    pub max_monitored: usize,
}

/// The mirror of a server device (`None`: a device of points), or why it
/// cannot be served.
pub fn spec_of(dev: &Dev, env: Option<&Env>) -> Result<Option<Spec>, Refused> {
    spec_text(dev, env).map_err(Refused)
}

fn spec_text(dev: &Dev, env: Option<&Env>) -> Result<Option<Spec>, String> {
    if dev.mirror.trim().is_empty() {
        return Ok(None);
    }
    let Some(env) = env else {
        return Err("a mirror needs the broker (no link context)".into());
    };
    let prefix = prefix_text(&dev.mirror, &env.site, &env.link)?;
    if env.level(&prefix) < Perm::Read {
        return Err(format!(
            "mirror {prefix}: the link needs a read grant there (sys/links/{}/~act/grant)",
            env.link
        ));
    }
    Ok(Some(Spec {
        prefix,
        writable: dev.mirror_writable,
        max_nodes: usize::try_from(dev.mirror_max_nodes).unwrap_or(usize::MAX),
        max_monitored: usize::try_from(dev.mirror_max_monitored).unwrap_or(usize::MAX),
    }))
}

/// The tree key of param `mirror`: `wy/{site}/<section>/…` (`{site}` is
/// this broker's site), a trailing `/**` dropped. Plain segments only,
/// never `sys`, never this link's own subtree.
pub fn prefix_of(text: &str, site: &str, link: &str) -> Result<String, Refused> {
    prefix_text(text, site, link).map_err(Refused)
}

fn prefix_text(text: &str, site: &str, link: &str) -> Result<String, String> {
    let t = text.trim();
    let t = t.strip_suffix("/**").unwrap_or(t).replace("{site}", site);
    let segs: Vec<&str> = t.split('/').collect();
    let [root, _site, section, ..] = segs.as_slice() else {
        return Err(format!("mirror {t}: expected wy/<site>/<section>/…"));
    };
    if *root != "wy" {
        return Err(format!("mirror {t}: a tree key starts with wy/"));
    }
    if segs
        .iter()
        .any(|s| s.is_empty() || s.contains(['*', '$', '?', '#', '~', ' ']))
    {
        return Err(format!(
            "mirror {t}: plain segments only (no wildcards or suffixes)"
        ));
    }
    if *section == "sys" {
        return Err("mirror: sys is never mirrored".into());
    }
    let own = format!("wy/{site}/downstream/{link}");
    if covers(&own, &t) || covers(&t, &own) {
        return Err(format!(
            "mirror {t}: the link's own subtree cannot be mirrored"
        ));
    }
    Ok(t)
}

// ---------- the running mirrors ----------

/// The server's side of the mirrors (set once it runs).
struct Srv {
    nm: Arc<Nm>,
    subs: Arc<SubscriptionCache>,
    ns: u16,
}

/// A mirror variable.
struct Var {
    /// The variant type (`None`: follows the value).
    ty: Option<VariantScalarTypeId>,
    /// A client's Write may go out as a `~set`.
    writable: bool,
    monitors: HashSet<MonitoredItemHandle>,
    /// Subscribed at least until then (a Read).
    lease: Option<Instant>,
    sub: Option<AbortHandle>,
    /// A value arrived since it was subscribed.
    fresh: bool,
    /// Its owner is gone: it reads `BadNoCommunication` whatever the tree
    /// still stores, until the owner lists it again.
    away: bool,
    /// The last value followed, served again when the owner is back.
    last: Option<DataValue>,
}

/// A node of a mirror.
struct Node {
    dev: String,
    gen: u64,
    key: String,
    var: Option<Var>,
}

/// One mirror device while it runs.
struct DevRun {
    spec: Spec,
    gen: u64,
    folder: NodeId,
    nodes: usize,
    left_out: u64,
    monitored: usize,
    refused: u64,
    /// List tasks by key.
    watchers: HashMap<String, AbortHandle>,
    error: Option<String>,
}

#[derive(Default)]
struct State {
    devs: HashMap<String, DevRun>,
    nodes: HashMap<NodeId, Node>,
    gens: u64,
    sweeper: Option<AbortHandle>,
}

/// The mirrors of one server: shared by the node manager (reads, monitored
/// items, writes), the owner task (the plan) and the mirror's own tasks.
pub struct Hub {
    env: Option<Env>,
    srv: OnceLock<Srv>,
    st: Mutex<State>,
}

/// What a monitored item asked of a mirror variable.
pub enum Watch {
    /// Subscribed (or was already).
    Yes,
    /// Over the device's `mirror_max_monitored`.
    Full,
    /// Not a mirror node.
    No,
}

impl Hub {
    pub fn new(env: Option<Env>) -> Arc<Hub> {
        Arc::new(Hub {
            env,
            srv: OnceLock::new(),
            st: Mutex::new(State::default()),
        })
    }

    pub fn env(&self) -> Option<&Env> {
        self.env.as_ref()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.st.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The server is up: mirrors may add nodes.
    pub fn attach(&self, nm: Arc<Nm>, subs: Arc<SubscriptionCache>, ns: u16) {
        if self.srv.set(Srv { nm, subs, ns }).is_err() {
            debug!("opc ua mirror: attached twice");
        }
    }

    /// Run exactly the mirrors of `want` (device, spec, its folder): one
    /// whose spec changed starts again, one no longer wanted stops and its
    /// nodes go.
    pub fn plan(self: &Arc<Self>, want: Vec<(String, Spec, NodeId)>) {
        let mut st = self.lock();
        let gone: Vec<String> = st
            .devs
            .iter()
            .filter(|(d, r)| {
                !want
                    .iter()
                    .any(|(w, s, f)| w == *d && *s == r.spec && *f == r.folder)
            })
            .map(|(d, _)| d.clone())
            .collect();
        for d in gone {
            self.stop_dev(&mut st, &d);
        }
        for (dev, spec, folder) in want {
            if st.devs.contains_key(&dev) {
                continue;
            }
            st.gens += 1;
            let gen = st.gens;
            info!(dev = %dev, prefix = %spec.prefix, "opc ua mirror starts");
            let prefix = spec.prefix.clone();
            st.devs.insert(
                dev.clone(),
                DevRun {
                    spec,
                    gen,
                    folder,
                    nodes: 0,
                    left_out: 0,
                    monitored: 0,
                    refused: 0,
                    watchers: HashMap::new(),
                    error: None,
                },
            );
            self.spawn_watcher(&mut st, &dev, gen, prefix, 0);
        }
        if st.sweeper.is_none() && !st.devs.is_empty() {
            let me = Arc::downgrade(self);
            st.sweeper = Some(tokio::spawn(sweep(me)).abort_handle());
        }
    }

    /// Stop every mirror (the server stops).
    pub fn shutdown(&self) {
        let mut st = self.lock();
        let devs: Vec<String> = st.devs.keys().cloned().collect();
        for d in devs {
            self.stop_dev(&mut st, &d);
        }
        if let Some(s) = st.sweeper.take() {
            s.abort();
        }
    }

    fn stop_dev(&self, st: &mut State, dev: &str) {
        let Some(run) = st.devs.remove(dev) else {
            return;
        };
        for (_, w) in run.watchers {
            w.abort();
        }
        let mine: Vec<NodeId> = st
            .nodes
            .iter()
            .filter(|(_, n)| n.dev == dev)
            .map(|(id, _)| id.clone())
            .collect();
        self.drop_nodes(st, &mine);
        info!(dev = %dev, "opc ua mirror stopped");
    }

    fn spawn_watcher(
        self: &Arc<Self>,
        st: &mut State,
        dev: &str,
        gen: u64,
        key: String,
        depth: usize,
    ) {
        let Some(run) = st.devs.get_mut(dev) else {
            return;
        };
        if run.watchers.contains_key(&key) {
            return;
        }
        let task = tokio::spawn(watch(
            Arc::downgrade(self),
            dev.to_owned(),
            gen,
            key.clone(),
            depth,
        ));
        run.watchers.insert(key, task.abort_handle());
    }

    /// The node id of tree key `key` (the device's folder for its prefix).
    fn node_of(&self, run: &DevRun, key: &str) -> Option<NodeId> {
        let srv = self.srv.get()?;
        Some(if key == run.spec.prefix {
            run.folder.clone()
        } else {
            NodeId::new(srv.ns, key.to_owned())
        })
    }

    /// Whether `node` is a node of a mirror.
    pub fn owns(&self, node: &NodeId) -> bool {
        self.lock().nodes.contains_key(node)
    }

    // ---------- list events ----------

    fn on_list(self: &Arc<Self>, dev: &str, gen: u64, key: &str, depth: usize, ev: ListEvent) {
        let mut st = self.lock();
        let alive = st.devs.get(dev).is_some_and(|r| {
            r.gen == gen
                && (key == r.spec.prefix
                    || self
                        .node_of(r, key)
                        .is_some_and(|n| st.nodes.contains_key(&n)))
        });
        if !alive {
            return;
        }
        match ev {
            ListEvent::Refreshed(kids) => {
                let names: HashSet<&str> = kids.iter().map(|c| c.name.as_str()).collect();
                let stale: Vec<String> = st
                    .nodes
                    .values()
                    .filter(|n| n.dev == dev && parent_of(&n.key) == Some(key))
                    .filter(|n| !names.contains(last_seg(&n.key)))
                    .map(|n| n.key.clone())
                    .collect();
                for k in stale {
                    self.remove_subtree(&mut st, dev, &k);
                }
                for c in &kids {
                    self.upsert(&mut st, dev, gen, key, depth, c);
                }
                // listed again: their owner is back
                self.mark(&mut st, dev, false, |k| parent_of(k) == Some(key));
            }
            ListEvent::Added(c) | ListEvent::Changed(c) => {
                self.upsert(&mut st, dev, gen, key, depth, &c)
            }
            ListEvent::Removed(name) => self.remove_subtree(&mut st, dev, &format!("{key}/{name}")),
            ListEvent::Disconnected(None) => self.mark(&mut st, dev, true, |k| covers(key, k)),
            ListEvent::Disconnected(Some(name)) => {
                let below = format!("{key}/{name}");
                self.mark(&mut st, dev, true, |k| covers(&below, k));
            }
            ListEvent::Connected(name) => {
                let below = format!("{key}/{name}");
                self.mark(&mut st, dev, false, |k| covers(&below, k));
            }
        }
    }

    /// Add or update child `c` of `parent`.
    fn upsert(
        self: &Arc<Self>,
        st: &mut State,
        dev: &str,
        gen: u64,
        parent: &str,
        depth: usize,
        c: &Child,
    ) {
        let (Some(srv), Some(run)) = (self.srv.get(), st.devs.get(dev)) else {
            return;
        };
        let key = format!("{parent}/{}", c.name);
        let id = NodeId::new(srv.ns, key.clone());
        let Some(parent_id) = self.node_of(run, parent) else {
            return;
        };
        let shape = Shape::of(&c.meta, run.spec.writable, self.env.as_ref(), &key);
        if let Some(old) = st.nodes.get(&id) {
            if Shape::of_node(old) == shape {
                return;
            }
            // another kind or type: built again (its subtree is listed again)
            self.remove_subtree(st, dev, &key);
        }
        let Some(run) = st.devs.get_mut(dev) else {
            return;
        };
        if run.nodes >= run.spec.max_nodes {
            if run.left_out == 0 {
                warn!(dev = %dev, max = run.spec.max_nodes, "opc ua mirror: node limit reached, nodes left out");
            }
            run.left_out += 1;
            return;
        }
        run.nodes += 1;
        let name = c.name.as_str();
        let display = c.meta.display.clone().unwrap_or_else(|| name.to_owned());
        {
            let mut a = srv.nm.address_space().write();
            match &shape {
                Shape::Folder => {
                    a.add_folder(&id, name, display.as_str(), &parent_id);
                }
                Shape::Variable { ty, writable } => {
                    variable(&id, name, &display, *ty, *writable, &c.meta)
                        .organized_by(parent_id)
                        .insert(&mut *a);
                }
            }
        }
        let var = match shape {
            Shape::Folder => None,
            Shape::Variable { ty, writable } => {
                if let Err(e) = srv.nm.set_value(&srv.subs, &id, None, waiting()) {
                    debug!("opc ua mirror: new variable: {e}");
                }
                Some(Var {
                    ty,
                    writable,
                    monitors: HashSet::new(),
                    lease: None,
                    sub: None,
                    fresh: false,
                    away: false,
                    last: None,
                })
            }
        };
        let folder = var.is_none();
        st.nodes.insert(
            id,
            Node {
                dev: dev.to_owned(),
                gen,
                key: key.clone(),
                var,
            },
        );
        if (folder || has_kids(&c.meta)) && depth + 1 < MAX_DEPTH {
            self.spawn_watcher(st, dev, gen, key, depth + 1);
        }
    }

    /// Remove `key` and everything below it from the mirror of `dev`.
    fn remove_subtree(&self, st: &mut State, dev: &str, key: &str) {
        let ids: Vec<NodeId> = st
            .nodes
            .iter()
            .filter(|(_, n)| n.dev == dev && covers(key, &n.key))
            .map(|(id, _)| id.clone())
            .collect();
        if let Some(run) = st.devs.get_mut(dev) {
            run.watchers.retain(|k, w| {
                let keep = !covers(key, k);
                if !keep {
                    w.abort();
                }
                keep
            });
            run.nodes = run.nodes.saturating_sub(ids.len());
        }
        self.drop_nodes(st, &ids);
    }

    /// Take `ids` out of the address space: a variable reads
    /// `BadNodeIdUnknown` first, so its monitored items are told.
    fn drop_nodes(&self, st: &mut State, ids: &[NodeId]) {
        let Some(srv) = self.srv.get() else {
            return;
        };
        for id in ids {
            let Some(n) = st.nodes.remove(id) else {
                continue;
            };
            if let Some(v) = n.var {
                if let Some(s) = v.sub {
                    s.abort();
                    if let Some(run) = st.devs.get_mut(&n.dev) {
                        run.monitored = run.monitored.saturating_sub(1);
                    }
                }
                if let Err(e) = srv.nm.set_value(&srv.subs, id, None, gone()) {
                    debug!("opc ua mirror: removed variable: {e}");
                }
            }
            srv.nm.address_space().write().delete(id, true);
        }
    }

    /// The owner of the variables of `dev` that `of` picks by key went away
    /// (they read `BadNoCommunication`) or is back (they read their last
    /// value again).
    fn mark(&self, st: &mut State, dev: &str, away: bool, of: impl Fn(&str) -> bool) {
        let Some(srv) = self.srv.get() else {
            return;
        };
        for (id, n) in &mut st.nodes {
            if n.dev != dev || !of(&n.key) {
                continue;
            }
            let Some(v) = n.var.as_mut().filter(|v| v.away != away) else {
                continue;
            };
            v.away = away;
            let dv = if away {
                no_owner()
            } else {
                v.last.clone().unwrap_or_else(waiting)
            };
            if let Err(e) = srv.nm.set_value(&srv.subs, id, None, dv) {
                debug!("opc ua mirror: owner away or back: {e}");
            }
        }
    }

    // ---------- values ----------

    /// Make sure `id` is subscribed (`None`: not a mirror variable;
    /// `Some(false)`: over the device's limit).
    fn subscribe(self: &Arc<Self>, st: &mut State, id: &NodeId) -> Option<bool> {
        let n = st.nodes.get(id)?;
        let (dev, key, gen) = (n.dev.clone(), n.key.clone(), n.gen);
        if n.var.as_ref()?.sub.is_some() {
            return Some(true);
        }
        let run = st.devs.get_mut(&dev)?;
        if run.monitored >= run.spec.max_monitored {
            run.refused += 1;
            return Some(false);
        }
        run.monitored += 1;
        let task = tokio::spawn(follow(Arc::downgrade(self), id.clone(), gen, key));
        let var = st.nodes.get_mut(id)?.var.as_mut()?;
        var.sub = Some(task.abort_handle());
        var.fresh = false;
        Some(true)
    }

    /// A monitored item of `id` is created.
    pub fn monitor(self: &Arc<Self>, id: &NodeId, item: MonitoredItemHandle) -> Watch {
        let mut st = self.lock();
        match self.subscribe(&mut st, id) {
            None => Watch::No,
            Some(false) => Watch::Full,
            Some(true) => {
                if let Some(v) = st.nodes.get_mut(id).and_then(|n| n.var.as_mut()) {
                    v.monitors.insert(item);
                }
                Watch::Yes
            }
        }
    }

    /// A monitored item of `id` is deleted: the subscription lingers.
    pub fn unmonitor(&self, id: &NodeId, item: MonitoredItemHandle) {
        let mut st = self.lock();
        if let Some(v) = st.nodes.get_mut(id).and_then(|n| n.var.as_mut()) {
            if v.monitors.remove(&item) && v.monitors.is_empty() {
                v.lease = Some(Instant::now() + LINGER);
            }
        }
    }

    /// A Read of `ids`: each mirror variable is subscribed for [`LINGER`];
    /// returns those over their device's limit.
    pub fn lease(self: &Arc<Self>, ids: &[&NodeId]) -> HashSet<NodeId> {
        let mut st = self.lock();
        let mut full = HashSet::new();
        for id in ids {
            match self.subscribe(&mut st, id) {
                Some(false) => {
                    full.insert((*id).clone());
                }
                Some(true) => {
                    if let Some(v) = st.nodes.get_mut(*id).and_then(|n| n.var.as_mut()) {
                        v.lease = Some(Instant::now() + LINGER);
                    }
                }
                None => {}
            }
        }
        full
    }

    /// Wait until each mirror variable of `ids` has had a value since it was
    /// subscribed, at most [`FIRST_WAIT`].
    pub async fn first_values(&self, ids: &[&NodeId]) {
        let deadline = Instant::now() + FIRST_WAIT;
        loop {
            let waiting = {
                let st = self.lock();
                ids.iter().any(|id| {
                    st.nodes
                        .get(*id)
                        .and_then(|n| n.var.as_ref())
                        .is_some_and(|v| v.sub.is_some() && !v.fresh)
                })
            };
            if !waiting || Instant::now() >= deadline {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    fn on_value(&self, id: &NodeId, gen: u64, ev: ValEvent) {
        let Some(srv) = self.srv.get() else {
            return;
        };
        let mut st = self.lock();
        let Some(n) = st.nodes.get_mut(id).filter(|n| n.gen == gen) else {
            return;
        };
        let Some(v) = n.var.as_mut() else {
            return;
        };
        let mut dv = match ev {
            ValEvent::Sample { sample, qual, .. } => data_value(v.ty, &sample, qual.as_deref()),
            ValEvent::Removed(_) => gone(),
        };
        v.fresh = true;
        v.last = Some(dv.clone());
        if v.away {
            // what the tree stores of an owner that is gone is no value now
            dv = no_owner();
        }
        if let Err(e) = srv.nm.set_value(&srv.subs, id, None, dv) {
            debug!("opc ua mirror: value: {e}");
        }
    }

    /// Drop the subscriptions nobody monitors and no Read leases.
    fn sweep_once(&self) {
        let Some(srv) = self.srv.get() else {
            return;
        };
        let now = Instant::now();
        let mut st = self.lock();
        let mut idle: Vec<(NodeId, String)> = Vec::new();
        for (id, n) in &mut st.nodes {
            let Some(v) = n.var.as_mut() else { continue };
            let leased = v.lease.is_some_and(|l| l > now);
            if v.sub.is_some() && v.monitors.is_empty() && !leased {
                if let Some(s) = v.sub.take() {
                    s.abort();
                }
                v.fresh = false;
                v.last = None;
                idle.push((id.clone(), n.dev.clone()));
            }
        }
        for (id, dev) in idle {
            if let Some(run) = st.devs.get_mut(&dev) {
                run.monitored = run.monitored.saturating_sub(1);
            }
            // an unfollowed variable serves no old value as current
            if let Err(e) = srv.nm.set_value(&srv.subs, &id, None, waiting()) {
                debug!("opc ua mirror: idle variable: {e}");
            }
        }
    }

    fn set_error(&self, dev: &str, gen: u64, error: Option<String>) {
        let mut st = self.lock();
        if let Some(run) = st.devs.get_mut(dev).filter(|r| r.gen == gen) {
            run.error = error;
        }
    }

    // ---------- writes ----------

    /// A client's Write of mirror variable `id` (checked by the address
    /// space for the writer and the variable's access level): a `~set`
    /// within the link's write grant.
    pub async fn write(&self, id: &NodeId, value: &Variant) -> StatusCode {
        let (key, writable) = {
            let st = self.lock();
            let Some(n) = st.nodes.get(id) else {
                return StatusCode::BadNodeIdUnknown;
            };
            let Some(v) = &n.var else {
                return StatusCode::BadNotWritable;
            };
            (n.key.clone(), v.writable)
        };
        let Some(env) = &self.env else {
            return StatusCode::BadUserAccessDenied;
        };
        let Some(writer) = env.writer.as_ref().filter(|_| writable) else {
            return StatusCode::BadUserAccessDenied;
        };
        if env.level(&key) < Perm::Write {
            return StatusCode::BadUserAccessDenied;
        }
        let v = match conv::to_value(value) {
            Ok(v) => v,
            Err(why) => {
                debug!(key = %key, "opc ua mirror write refused: {why}");
                return StatusCode::BadTypeMismatch;
            }
        };
        match tokio::time::timeout(WRITE_WAIT, writer.set(&key, v)).await {
            Ok(Ok(())) => {
                info!(key = %key, "opc ua client wrote a mirrored point");
                StatusCode::Good
            }
            Ok(Err(e)) => {
                debug!(key = %key, "opc ua mirror write refused: {e}");
                write_status(&e)
            }
            Err(_elapsed) => StatusCode::BadTimeout,
        }
    }

    /// What action `mirror_status` answers for device `dev`.
    pub fn status(&self, dev: &str) -> Option<Value> {
        let st = self.lock();
        let run = st.devs.get(dev)?;
        let mut m = BTreeMap::from([
            ("prefix".to_owned(), Value::Str(run.spec.prefix.clone())),
            (
                "nodes".to_owned(),
                Value::UInt(u64::try_from(run.nodes).unwrap_or(u64::MAX)),
            ),
            ("left_out".to_owned(), Value::UInt(run.left_out)),
            (
                "monitored".to_owned(),
                Value::UInt(u64::try_from(run.monitored).unwrap_or(u64::MAX)),
            ),
            ("refused".to_owned(), Value::UInt(run.refused)),
            ("writable".to_owned(), Value::Bool(run.spec.writable)),
        ]);
        if let Some(e) = &run.error {
            m.insert("error".to_owned(), Value::Str(e.clone()));
        }
        Some(Value::Map(m))
    }
}

/// The status a failed `~set` answers a client.
fn write_status(e: &wyrm_client::ClientError) -> StatusCode {
    if e.is(Status::PermissionDenied) {
        StatusCode::BadUserAccessDenied
    } else if e.is(Status::InvalidParameter) || e.is(Status::OutOfRange) {
        StatusCode::BadTypeMismatch
    } else if e.is(Status::NotFound) {
        StatusCode::BadNodeIdUnknown
    } else if e.is(Status::Timeout) {
        StatusCode::BadTimeout
    } else if e.is(Status::Busy) || e.is(Status::RateLimited) {
        StatusCode::BadResourceUnavailable
    } else {
        StatusCode::BadCommunicationError
    }
}

// ---------- tasks ----------

/// Lists `key` for as long as the mirror holds it; a failed list is tried
/// again with a backoff.
async fn watch(hub: std::sync::Weak<Hub>, dev: String, gen: u64, key: String, depth: usize) {
    let mut wait = Duration::from_secs(1);
    loop {
        let Some(reader) = hub
            .upgrade()
            .and_then(|h| h.env.as_ref().map(|e| e.reader.clone()))
        else {
            return;
        };
        match reader.list(&key).await {
            Ok(mut s) => {
                if depth == 0 {
                    if let Some(h) = hub.upgrade() {
                        h.set_error(&dev, gen, None);
                    }
                }
                wait = Duration::from_secs(1);
                while let Some(ev) = s.next().await {
                    let Some(h) = hub.upgrade() else { return };
                    h.on_list(&dev, gen, &key, depth, ev);
                }
            }
            Err(e) => {
                debug!(key = %key, "opc ua mirror: list: {e}");
                if depth == 0 {
                    if let Some(h) = hub.upgrade() {
                        h.set_error(&dev, gen, Some(format!("list {key}: {e}")));
                    }
                }
            }
        }
        tokio::time::sleep(wait).await;
        wait = (wait * 2).min(RETRY_MAX);
    }
}

/// Follows the value of `key` into variable `id`.
async fn follow(hub: std::sync::Weak<Hub>, id: NodeId, gen: u64, key: String) {
    let mut wait = Duration::from_secs(1);
    loop {
        let Some(reader) = hub
            .upgrade()
            .and_then(|h| h.env.as_ref().map(|e| e.reader.clone()))
        else {
            return;
        };
        match reader.subscribe(&key).await {
            Ok(mut s) => {
                wait = Duration::from_secs(1);
                while let Some(ev) = s.next().await {
                    let Some(h) = hub.upgrade() else { return };
                    h.on_value(&id, gen, ev);
                }
            }
            Err(e) => debug!(key = %key, "opc ua mirror: subscribe: {e}"),
        }
        tokio::time::sleep(wait).await;
        wait = (wait * 2).min(RETRY_MAX);
    }
}

async fn sweep(hub: std::sync::Weak<Hub>) {
    let mut tick = tokio::time::interval(SWEEP);
    loop {
        tick.tick().await;
        let Some(h) = hub.upgrade() else { return };
        h.sweep_once();
    }
}

// ---------- shapes and values ----------

/// What a tree node is in the address space.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    Folder,
    Variable {
        ty: Option<VariantScalarTypeId>,
        writable: bool,
    },
}

impl Shape {
    fn of(m: &NodeMeta, dev_writable: bool, env: Option<&Env>, key: &str) -> Shape {
        let ty = match m.ty {
            None | Some(TypeCode::Null) => return Shape::Folder,
            Some(t) => t,
        };
        let writable = dev_writable
            && m.writable == Some(Writable::Write)
            && env.is_some_and(|e| e.writer.is_some() && e.level(key) >= Perm::Write);
        Shape::Variable {
            ty: variant_type(ty),
            writable,
        }
    }

    fn of_node(n: &Node) -> Shape {
        match &n.var {
            None => Shape::Folder,
            Some(v) => Shape::Variable {
                ty: v.ty,
                writable: v.writable,
            },
        }
    }
}

/// The variant of a tree type (`None`: follows the value).
fn variant_type(t: TypeCode) -> Option<VariantScalarTypeId> {
    match t {
        TypeCode::Number => Some(VariantScalarTypeId::Double),
        TypeCode::Bool => Some(VariantScalarTypeId::Boolean),
        TypeCode::String => Some(VariantScalarTypeId::String),
        TypeCode::Binary => Some(VariantScalarTypeId::ByteString),
        _ => None,
    }
}

fn has_kids(m: &NodeMeta) -> bool {
    m.has_children == Some(true)
        || m.children.as_ref().is_some_and(|c| !c.is_empty())
        || m.children_count.is_some_and(|n| n > 0)
}

/// The variable of a mirrored value node.
fn variable(
    id: &NodeId,
    name: &str,
    display: &str,
    ty: Option<VariantScalarTypeId>,
    writable: bool,
    m: &NodeMeta,
) -> VariableBuilder {
    let mut access = AccessLevel::CURRENT_READ;
    if writable {
        access |= AccessLevel::CURRENT_WRITE;
    }
    let mut v = VariableBuilder::new(id, name, display)
        .access_level(access)
        .user_access_level(access);
    if let Some(wyrm_core::meta::TextOrCode::Text(u)) = &m.unit {
        v = v.description(format!("unit: {u}"));
    }
    match ty {
        None => v.data_type(DataTypeId::BaseDataType).value_rank(-2),
        Some(t) => v.data_type(data_type_id(t)).value_rank(-1),
    }
}

/// A variable whose owner is not connected.
fn no_owner() -> DataValue {
    DataValue {
        value: Some(Variant::Empty),
        status: Some(StatusCode::BadNoCommunication),
        server_timestamp: Some(DateTime::now()),
        ..Default::default()
    }
}

/// A removed node's last word.
fn gone() -> DataValue {
    crate::server::removed()
}

/// The status of a tree sample: `good` → Good; `uncertain/stale` →
/// UncertainLastUsableValue, other uncertain → Uncertain; `bad/comm_fail`
/// → BadCommunicationError, `bad/disconnected` → BadNotConnected,
/// `bad/device_error` → BadDeviceFailure, `bad/config_error` →
/// BadConfigurationError, other bad → Bad.
pub fn status_of(q: Quality, qual: Option<&str>) -> StatusCode {
    match (q, qual) {
        (Quality::Good, _) => StatusCode::Good,
        (Quality::Uncertain, Some(QUAL_STALE)) => StatusCode::UncertainLastUsableValue,
        (Quality::Uncertain, _) => StatusCode::Uncertain,
        (Quality::Bad, Some(QUAL_COMM_FAIL)) => StatusCode::BadCommunicationError,
        (Quality::Bad, Some(QUAL_DISCONNECTED)) => StatusCode::BadNotConnected,
        (Quality::Bad, Some(QUAL_DEVICE_ERROR)) => StatusCode::BadDeviceFailure,
        (Quality::Bad, Some(QUAL_CONFIG_ERROR)) => StatusCode::BadConfigurationError,
        (Quality::Bad, _) => StatusCode::Bad,
    }
}

/// OPC UA time of a tree timestamp (µs since 1970).
fn ua_time(t_us: u64) -> DateTime {
    let ticks = i64::try_from(t_us)
        .ok()
        .and_then(|us| us.checked_mul(10))
        .and_then(|t| t.checked_add(UA_EPOCH_S * 10_000_000));
    ticks.map_or_else(DateTime::now, DateTime::from)
}

/// A tree sample as the variable's value: converted to its type (a value
/// that does not fit reads `BadTypeMismatch`), status from the quality,
/// source time from the sample.
fn data_value(ty: Option<VariantScalarTypeId>, s: &Sample, qual: Option<&str>) -> DataValue {
    let converted = variant_of(ty, &s.v);
    let (value, status) = match converted {
        Ok(v) => (v, status_of(s.q, qual)),
        Err(why) => {
            debug!("opc ua mirror: value does not fit: {why}");
            (Variant::Empty, StatusCode::BadTypeMismatch)
        }
    };
    DataValue {
        value: Some(value),
        status: Some(status),
        source_timestamp: Some(ua_time(s.t)),
        server_timestamp: Some(DateTime::now()),
        ..Default::default()
    }
}

fn parent_of(key: &str) -> Option<&str> {
    key.rsplit_once('/').map(|(p, _)| p)
}

fn last_seg(key: &str) -> &str {
    key.rsplit_once('/').map_or(key, |(_, n)| n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixes() {
        let p = |t: &str| prefix_of(t, "plant", "opcua");
        assert_eq!(
            p("wy/{site}/downstream/mock").unwrap(),
            "wy/plant/downstream/mock"
        );
        assert_eq!(
            p("wy/plant/downstream/mock/a/**").unwrap(),
            "wy/plant/downstream/mock/a"
        );
        assert_eq!(
            p(" wy/{site}/dataflows/f1 ").unwrap(),
            "wy/plant/dataflows/f1"
        );
        for bad in [
            "",
            "wy/plant",
            "zz/plant/downstream/x",
            "wy/plant/sys/links",
            "wy/plant/downstream/*/x",
            "wy/plant/downstream/a//b",
            "wy/plant/downstream/a/~val",
            "wy/plant/downstream/opcua",
            "wy/plant/downstream/opcua/srv",
            "wy/plant/downstream",
        ] {
            assert!(p(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn statuses() {
        assert_eq!(status_of(Quality::Good, None), StatusCode::Good);
        assert_eq!(
            status_of(Quality::Uncertain, Some(QUAL_STALE)),
            StatusCode::UncertainLastUsableValue
        );
        assert_eq!(status_of(Quality::Uncertain, None), StatusCode::Uncertain);
        assert_eq!(
            status_of(Quality::Bad, Some(QUAL_COMM_FAIL)),
            StatusCode::BadCommunicationError
        );
        assert_eq!(status_of(Quality::Bad, Some("bad/other")), StatusCode::Bad);
    }

    #[test]
    fn times() {
        // 2026-01-01T00:00:00Z
        let t = ua_time(1_767_225_600_000_000);
        assert_eq!(t.to_rfc3339(), "2026-01-01T00:00:00.000Z");
    }

    #[test]
    fn values() {
        let s = Sample {
            v: Value::UInt(3),
            q: Quality::Good,
            t: 1_767_225_600_000_000,
        };
        let dv = data_value(Some(VariantScalarTypeId::Double), &s, None);
        assert_eq!(dv.value, Some(Variant::Double(3.0)));
        assert_eq!(dv.status, Some(StatusCode::Good));
        let dv = data_value(Some(VariantScalarTypeId::Boolean), &s, None);
        assert_eq!(dv.status, Some(StatusCode::BadTypeMismatch));
        let m = Sample {
            v: Value::Map(BTreeMap::new()),
            q: Quality::Good,
            t: 0,
        };
        assert_eq!(
            data_value(None, &m, None).status,
            Some(StatusCode::BadTypeMismatch)
        );
    }
}
