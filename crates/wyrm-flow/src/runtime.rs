//! Flow execution (wiki "Виконання, backpressure, стан"): a task per node,
//! one bounded inbox per node fed by its incoming edges, push model,
//! overflow policy per flow, panics isolated to the flow. Every run counts into the
//! flow's [`FlowStats`] (ADR 0045), which the engine publishes in `~val.stats`.

use crate::artifacts::Artifacts;
use crate::def::{Endpoint, FlowDef, NodeDef, Overflow};
use crate::nodes::{self, EchoOf, Io, Msg, Node, Out, Payload, Ports};
use crate::progress::{CommandEvent, Progress};
use crate::watch::Probe;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::{mpsc, watch, Notify};
use tokio::task::JoinHandle;
use tracing::warn;
use wyrm_core::{Quality, Value};
use wyrm_link_sdk::now_us;

/// Counters of one deployed flow (ADR 0045, spec 06 0.2.31 `~val.stats`). Atomics only
/// (`Relaxed`): a node task adds to them with no lock and no allocation. The engine makes
/// a new one at each deploy and each `start`/`reload`, and keeps it across a restart after
/// a node panic (that restart counts in `restarts`).
#[derive(Default)]
pub struct FlowStats {
    /// Samples the nodes took in: each sample from an edge, and each sample a source
    /// (`subscribe`, `liveliness`, `const`) received. A command's or a reader's answer, a
    /// trigger and a node's other internal messages are not counted.
    pub samples_in: AtomicU64,
    /// Samples the nodes sent on an output that has at least one edge.
    pub samples_out: AtomicU64,
    /// Samples the inboxes dropped by the flow's overflow policy.
    pub dropped: AtomicU64,
    /// Restarts after a node panic.
    pub restarts: AtomicU64,
    /// Events `sent`, `ok` and `error` of the `invoke`/`set` blocks.
    pub commands_sent: AtomicU64,
    pub commands_ok: AtomicU64,
    pub commands_error: AtomicU64,
    /// Config commands on a site below refused before they were sent: the deployer no longer
    /// holds `config` on the target (ADR 0075 §5). Each is an `error` event too.
    pub commands_refused: AtomicU64,
    /// Rows a `repeat` gave no instance (ADR 0076 §1): the flow's bound of nodes, edges or
    /// window samples reached. Counted per row of each table.
    pub rows_refused: AtomicU64,
    /// Wall time (µs) when a node last took in a sample, 0 before the first one.
    pub last_sample_t: AtomicU64,
}

/// A copy of [`FlowStats`] at one moment: what the engine compares and publishes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StatsSnapshot {
    pub samples_in: u64,
    pub samples_out: u64,
    pub dropped: u64,
    pub restarts: u64,
    pub commands_sent: u64,
    pub commands_ok: u64,
    pub commands_error: u64,
    pub commands_refused: u64,
    pub rows_refused: u64,
    pub last_sample_t: u64,
}

impl FlowStats {
    pub fn snapshot(&self) -> StatsSnapshot {
        let get = |a: &AtomicU64| a.load(Ordering::Relaxed);
        StatsSnapshot {
            samples_in: get(&self.samples_in),
            samples_out: get(&self.samples_out),
            dropped: get(&self.dropped),
            restarts: get(&self.restarts),
            commands_sent: get(&self.commands_sent),
            commands_ok: get(&self.commands_ok),
            commands_error: get(&self.commands_error),
            commands_refused: get(&self.commands_refused),
            rows_refused: get(&self.rows_refused),
            last_sample_t: get(&self.last_sample_t),
        }
    }

    fn took_in(&self) {
        self.samples_in.fetch_add(1, Ordering::Relaxed);
        self.last_sample_t.store(now_us(), Ordering::Relaxed);
    }

    /// The events of a command block in what one call sent.
    fn command_events(&self, out: &Out) {
        for (port, _) in &out.0 {
            let c = match port.as_ref() {
                "sent" => &self.commands_sent,
                "ok" => &self.commands_ok,
                "error" => &self.commands_error,
                _ => continue,
            };
            c.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// An inbox sample that counts in `samples_in`: one from an edge (no `__` port), or one a
/// source received (`__src…` of `subscribe`, `liveliness`, `const`; `__lost…`, the owner
/// gone). Answers (`__result…`, `__sent`), `__read` and `__trigger` are not samples.
fn counts_in(port: &str) -> bool {
    match port.strip_prefix("__") {
        None => true,
        Some(p) => p.starts_with("src") || p.starts_with("lost"),
    }
}

/// What one inbox holds at most, in bytes of its samples' values
/// ([`crate::payload::weight`]), beside `policy.queue` samples (spec 06, #254): a queue of
/// large tables is bounded by their size, not only by their count. One sample always fits
/// into an empty queue, whatever its size.
pub const QUEUE_BYTES: usize = 16 << 20;

/// Bounded queue of `(port, msg)` with the flow's overflow policy.
pub struct Inbox {
    q: Mutex<Queue>,
    data: Notify,
    space: Notify,
    cap: usize,
    cap_bytes: usize,
    overflow: Overflow,
    pub dropped: AtomicU64,
    stats: Arc<FlowStats>,
}

#[derive(Default)]
struct Queue {
    items: VecDeque<(Arc<str>, Msg, usize)>,
    bytes: usize,
}

impl Queue {
    /// No room for one more sample of `w` bytes.
    fn full(&self, cap: usize, cap_bytes: usize, w: usize) -> bool {
        self.items.len() >= cap
            || (!self.items.is_empty() && self.bytes.saturating_add(w) > cap_bytes)
    }

    fn push_back(&mut self, port: Arc<str>, m: Msg, w: usize) {
        self.bytes = self.bytes.saturating_add(w);
        self.items.push_back((port, m, w));
    }

    fn pop_front(&mut self) -> Option<(Arc<str>, Msg)> {
        let (port, m, w) = self.items.pop_front()?;
        self.bytes = self.bytes.saturating_sub(w);
        Some((port, m))
    }
}

impl Inbox {
    fn new(cap: usize, overflow: Overflow, stats: Arc<FlowStats>) -> Arc<Self> {
        Self::with_bytes(cap, QUEUE_BYTES, overflow, stats)
    }

    fn with_bytes(
        cap: usize,
        cap_bytes: usize,
        overflow: Overflow,
        stats: Arc<FlowStats>,
    ) -> Arc<Self> {
        Arc::new(Self {
            q: Mutex::new(Queue::default()),
            data: Notify::new(),
            space: Notify::new(),
            cap,
            cap_bytes,
            overflow,
            dropped: AtomicU64::new(0),
            stats,
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Queue> {
        self.q.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// A sample's bytes as this inbox counts them (the walk stops past the bound).
    fn weight(&self, m: &Msg) -> usize {
        crate::payload::weight(m.v.get(), self.cap_bytes.saturating_add(1))
    }

    fn drop_one(&self) {
        self.dropped.fetch_add(1, Ordering::Relaxed);
        self.stats.dropped.fetch_add(1, Ordering::Relaxed);
    }

    /// Non-blocking push (sources): `block` degrades to `drop_newest`.
    pub fn push_now(&self, port: &str, m: Msg) {
        self.push_shared(Arc::from(port), m);
    }

    /// [`Inbox::push_now`] with the port's name as an edge holds it: no copy of the name.
    fn push_shared(&self, port: Arc<str>, m: Msg) {
        let w = self.weight(&m);
        let mut q = self.lock();
        while q.full(self.cap, self.cap_bytes, w) {
            self.drop_one();
            match self.overflow {
                Overflow::DropOldest => {
                    q.pop_front();
                }
                Overflow::DropNewest | Overflow::Block => return,
            }
        }
        q.push_back(port, m, w);
        drop(q);
        self.data.notify_one();
    }

    /// Node-to-node push: `block` waits for space.
    async fn push(&self, port: &Arc<str>, m: Msg) {
        if self.overflow != Overflow::Block {
            return self.push_shared(port.clone(), m);
        }
        let w = self.weight(&m);
        loop {
            let wait = self.space.notified();
            {
                let mut q = self.lock();
                if !q.full(self.cap, self.cap_bytes, w) {
                    q.push_back(port.clone(), m, w);
                    drop(q);
                    self.data.notify_one();
                    return;
                }
            }
            wait.await;
        }
    }

    /// Nothing waits in the queue.
    fn is_empty(&self) -> bool {
        self.lock().items.is_empty()
    }

    async fn pop(&self) -> (Arc<str>, Msg) {
        loop {
            let wait = self.data.notified();
            if let Some(item) = self.lock().pop_front() {
                self.space.notify_one();
                return item;
            }
            wait.await;
        }
    }
}

/// Latest state of each stateful node: `node → (config hash, state)`.
pub type States = Arc<Mutex<BTreeMap<String, (u32, Value)>>>;

pub struct Running {
    stop: watch::Sender<bool>,
    flush: watch::Sender<u64>,
    tasks: Vec<JoinHandle<()>>,
    pub states: States,
    pub inboxes: BTreeMap<String, Arc<Inbox>>,
    ctx: Arc<RunCtx>,
}

/// Where an output's samples go: each edge's inbox and the input's name, shared with every
/// sample pushed there.
type Route = Vec<(Arc<Inbox>, Arc<str>)>;

/// The echo outputs of one node that an edge reads (ADR 0038 §1); the others are never built.
#[derive(Default)]
struct Echoes {
    /// Inputs whose samples go out again under the input's name.
    inputs: HashSet<String>,
    /// Parameters whose effective value goes out under the parameter's name.
    params: Vec<String>,
}

impl Running {
    /// Ask nodes to write their state into [`Running::states`].
    pub fn flush(&self) {
        self.flush.send_modify(|g| *g += 1);
    }

    /// Stop accepting, drain for at most 1 s, stop the tasks. When it returns, every node
    /// task has ended: a task cut at the deadline is awaited after its abort, as an aborted
    /// task is dropped only later by the runtime.
    pub async fn stop(mut self) -> States {
        self.flush();
        let _ = self.stop.send(true);
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(1);
        for mut t in std::mem::take(&mut self.tasks) {
            if tokio::time::timeout_at(deadline, &mut t).await.is_err() {
                t.abort();
                let _ = t.await;
            }
        }
        // the instances of the repeats ended with their repeat's task: their tasks are aborted
        let dying = std::mem::take(&mut *RunCtx::lock(&self.ctx.dying));
        for t in dying {
            if let Err(e) = t.await {
                if !e.is_cancelled() {
                    warn!(flow = %self.ctx.flow, "a node of a repeat's instance ended: {e}");
                }
            }
        }
        self.states.clone()
    }
}

impl Drop for Running {
    /// A run dropped without [`Running::stop`] (a preview cut at the engine's stop) takes
    /// its node tasks with it instead of leaving them running.
    fn drop(&mut self) {
        for t in &self.tasks {
            t.abort();
        }
        for t in RunCtx::lock(&self.ctx.dying).iter() {
            t.abort();
        }
    }
}

/// How a run makes the I/O handle of a node, for the nodes it starts at once and for the
/// instances of a `repeat` it starts later (ADR 0076 §1).
pub type IoFor = Arc<dyn Fn(&str, nodes::Inject) -> Io + Send + Sync>;

/// Start `def`. `restored`: states of unchanged nodes (same id and hash).
/// `io_for(node)` builds each node's I/O handle. A node panic is reported
/// on `panics` and stops this run. `wasm` nodes load from `artifacts`. The node
/// tasks record into `probe` while a watch holds it open (ADR 0038 §3). `mode`: a deployed
/// flow, or a preview whose sinks only report (ADR 0038 §5). The run counts into `stats`
/// (ADR 0045) and reports its steps into `progress` (ADR 0076). The models of the `repeat`
/// nodes do not run: each repeat starts its instances itself.
#[allow(
    clippy::too_many_arguments,
    reason = "one argument per part of a run (ADR 0038, 0045), each passed as is by its two callers (deploy and preview)"
)]
pub fn start(
    def: &FlowDef,
    ports: &BTreeMap<String, Ports>,
    restored: &BTreeMap<String, (u32, Value)>,
    io_for: IoFor,
    panics: mpsc::UnboundedSender<String>,
    artifacts: Option<&Artifacts>,
    probe: Arc<Probe>,
    mode: &nodes::Mode,
    stats: Arc<FlowStats>,
    progress: Arc<Progress>,
) -> Result<Running, nodes::ConfigError> {
    let (stop, stop_rx) = watch::channel(false);
    let (flush, flush_rx) = watch::channel(0u64);
    let running: Vec<(&String, &NodeDef)> = def.running().collect();
    let ctx = Arc::new(RunCtx {
        flow: def.id.clone(),
        io_for,
        panics,
        probe,
        mode: mode.clone(),
        stats,
        progress,
        tables: Arc::default(),
        flush: flush_rx,
        queue: def.policy.queue,
        overflow: def.policy.overflow,
        budget: Mutex::new(Budget::of(def, running.iter().map(|(_, n)| *n))),
        dying: Mutex::new(Vec::new()),
    });
    let inboxes: BTreeMap<String, Arc<Inbox>> = running
        .iter()
        .map(|(id, _)| ((*id).clone(), ctx.inbox()))
        .collect();
    let mut wires = Wires::default();
    for e in &def.edges {
        let (Some(from), Some(to)) = (ports.get(&e.from.node), inboxes.get(&e.to.node)) else {
            continue; // an edge of a repeat's model
        };
        wires.add(&e.from, from, (to.clone(), Arc::from(e.to.port.as_str())));
    }
    let wired: HashSet<&str> = def.edges.iter().map(|e| e.to.node.as_str()).collect();
    let mut built: Vec<Built> = Vec::new();
    for (id, n) in &running {
        let restore = restored
            .get(*id)
            .filter(|(hash, _)| *hash == n.hash)
            .map(|(_, st)| st);
        let (mut node, counted) =
            ctx.build(id, n, wired.contains(id.as_str()), restore, artifacts)?;
        if let Some(r) = def.repeats.get(*id) {
            node.instances(RepeatHost {
                ctx: ctx.clone(),
                template: Arc::new(Template::of(id, r, def, ports, inboxes[*id].clone())),
            });
        }
        built.push(Built {
            id: (*id).clone(),
            hash: n.hash,
            node,
            counted,
        });
    }
    let states: States = Arc::new(Mutex::new(restored_for(&running, restored)));
    let mut tasks = Vec::new();
    for b in built {
        let inbox = inboxes[&b.id].clone();
        let wired = wires.take(&b.id);
        tasks.push(ctx.spawn(b, inbox, wired, states.clone(), stop_rx.clone()));
    }
    Ok(Running {
        stop,
        flush,
        tasks,
        states,
        inboxes,
        ctx,
    })
}

/// The states a run starts with in its map: those of `restored` that its nodes take (same id
/// and config hash). A snapshot taken before a node reported (it is busy, or was cut at a
/// stop) so still holds what the store held for it, and a flush never drops the record of a
/// node that only was slow to answer. A node that has no state any more says so itself
/// (`run_node`).
fn restored_for(
    running: &[(&String, &NodeDef)],
    restored: &BTreeMap<String, (u32, Value)>,
) -> BTreeMap<String, (u32, Value)> {
    running
        .iter()
        .filter_map(|(id, n)| {
            let (hash, st) = restored.get(*id)?;
            (*hash == n.hash).then(|| ((*id).clone(), (n.hash, st.clone())))
        })
        .collect()
}

/// The routes and echoes of a set of node tasks, made from their edges.
#[derive(Default)]
struct Wires {
    routes: HashMap<String, HashMap<String, Route>>,
    echoes: HashMap<String, Echoes>,
}

impl Wires {
    /// The output `from` (of a node with `ports`) sends to `to`; an echo output is built.
    fn add(&mut self, from: &Endpoint, ports: &Ports, to: (Arc<Inbox>, Arc<str>)) {
        let out = ports.canon_output(&from.port);
        if ports.outputs.iter().all(|(n, _)| *n != out) {
            if let Some(echo) = ports.echo(&out) {
                let mine = self.echoes.entry(from.node.clone()).or_default();
                match echo.of {
                    EchoOf::Input => {
                        mine.inputs.insert(out.clone());
                    }
                    EchoOf::Param if !mine.params.contains(&out) => mine.params.push(out.clone()),
                    EchoOf::Param => {}
                }
            }
        }
        self.routes
            .entry(from.node.clone())
            .or_default()
            .entry(out)
            .or_default()
            .push(to);
    }

    fn take(&mut self, node: &str) -> (HashMap<String, Route>, Echoes) {
        (
            self.routes.remove(node).unwrap_or_default(),
            self.echoes.remove(node).unwrap_or_default(),
        )
    }
}

/// What a run holds for the node tasks it starts, at once and later: the instances of a
/// `repeat` (ADR 0076 §1) are started by the repeat while the run goes on.
pub(crate) struct RunCtx {
    flow: String,
    io_for: IoFor,
    panics: mpsc::UnboundedSender<String>,
    probe: Arc<Probe>,
    mode: nodes::Mode,
    pub(crate) stats: Arc<FlowStats>,
    pub(crate) progress: Arc<Progress>,
    /// The run's table variables: how a table editor reaches its variable (ADR 0077 §1).
    tables: Arc<crate::edits::Tables>,
    flush: watch::Receiver<u64>,
    queue: usize,
    overflow: Overflow,
    /// What the instances may still take of the flow's bounds.
    budget: Mutex<Budget>,
    /// The tasks of stopped instances, aborted: [`Running::stop`] waits for them.
    dying: Mutex<Vec<JoinHandle<()>>>,
}

/// The flow's bounds of spec 06 step 8 ([`crate::def::MAX_NODES`] nodes, each a task and a
/// queue; [`crate::def::MAX_WINDOW_SAMPLES`] window samples), less what the nodes started at
/// once take: what is left for the instances of the repeats, shared by all of them.
struct Budget {
    nodes: usize,
    /// Routes: an instance's edges and outputs are routes like the flow's edges.
    edges: usize,
    samples: u64,
}

/// The window samples a set of nodes keeps at most.
fn samples_of<'a>(nodes: impl Iterator<Item = &'a NodeDef>) -> u64 {
    nodes
        .filter(|n| n.ty == "window")
        .map(|n| nodes::max_samples(&n.cfg).unwrap_or(u64::MAX))
        .fold(0u64, u64::saturating_add)
}

impl Budget {
    fn of<'a>(def: &FlowDef, running: impl Iterator<Item = &'a NodeDef> + Clone) -> Self {
        let model = |n: &str| def.repeat_of(n).is_some();
        let edges = def
            .edges
            .iter()
            .filter(|e| !model(&e.from.node) && !model(&e.to.node))
            .count();
        Self {
            nodes: crate::def::MAX_NODES.saturating_sub(running.clone().count()),
            edges: crate::def::MAX_EDGES.saturating_sub(edges),
            samples: crate::def::MAX_WINDOW_SAMPLES.saturating_sub(samples_of(running)),
        }
    }
}

impl RunCtx {
    fn inbox(&self) -> Arc<Inbox> {
        Inbox::new(self.queue, self.overflow, self.stats.clone())
    }

    fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
        m.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The node `id` of config `n`, ready to run, and where its task counts.
    fn build(
        &self,
        id: &str,
        n: &NodeDef,
        wired: bool,
        restored: Option<&Value>,
        artifacts: Option<&Artifacts>,
    ) -> Result<(Box<dyn Node>, Counted), nodes::ConfigError> {
        let mut node = nodes::build_with(&n.ty, &self.flow, id, &n.cfg, artifacts, &self.mode)?;
        // no edge into it: a pure block calculates once at the start (spec 06 0.2.30)
        if !wired {
            node.unwired();
        }
        if let Some(st) = restored {
            node.restore(st);
        }
        node.progress(&self.progress);
        node.tables(id, &self.tables);
        let command = crate::nodes::Core::from_name(&n.ty).is_some_and(|c| c.is_command());
        // the action block's `step` field: its events report into that step (ADR 0076)
        let step = command
            .then(|| self.progress.command_step(id, &n.cfg))
            .flatten();
        let counted = Counted {
            stats: self.stats.clone(),
            command,
            step: step.map(|s| (self.progress.clone(), s)),
        };
        Ok((node, counted))
    }

    /// The task of one node.
    fn spawn(
        &self,
        Built {
            id,
            hash,
            node,
            counted,
        }: Built,
        inbox: Arc<Inbox>,
        (routes, echoes): (HashMap<String, Route>, Echoes),
        states: States,
        stop: watch::Receiver<bool>,
    ) -> JoinHandle<()> {
        let inj_box = inbox.clone();
        let inject: nodes::Inject = Arc::new(move |port: &str, m: Msg| inj_box.push_now(port, m));
        let io = (self.io_for)(&id, inject);
        tokio::spawn(run_node(
            id,
            hash,
            node,
            inbox,
            routes,
            echoes,
            io,
            states,
            stop,
            self.flush.clone(),
            self.panics.clone(),
            self.probe.clone(),
            counted,
        ))
    }

    /// Starts an instance of `t`'s block for the row `row`, labelled `label`, as its slot
    /// `slot` (ADR 0076 §1): its steps first, then its nodes (`<repeat>/<row>/<inner>`), each
    /// known to the probe before its task runs.
    fn instance(
        self: &Arc<Self>,
        t: &Template,
        row: u64,
        label: Option<&str>,
        slot: u64,
    ) -> Result<Instance, Refused> {
        {
            let mut b = Self::lock(&self.budget);
            let edges = t.edges.len() + t.outputs.len();
            if b.nodes < t.nodes.len() || b.edges < edges || b.samples < t.samples {
                return Err(Refused::Bound);
            }
            b.nodes -= t.nodes.len();
            b.edges -= edges;
            b.samples -= t.samples;
        }
        let prefix = format!("{}/{row}/", t.repeat);
        let mut inst = Instance {
            ctx: self.clone(),
            prefix: prefix.clone(),
            inboxes: HashMap::new(),
            tasks: Vec::new(),
            stop: watch::channel(false).0,
            nodes: t.nodes.len(),
            edges: t.edges.len() + t.outputs.len(),
            samples: t.samples,
        };
        // the steps before the nodes: a reporter finds its step when it is built
        self.progress.add_instance(&t.repeat, row, label);
        let mut wires = Wires::default();
        for (rel, _) in &t.nodes {
            inst.inboxes.insert(rel.clone(), self.inbox());
        }
        for e in &t.edges {
            let (Some(from), Some(to)) = (t.ports.get(&e.from.node), inst.inboxes.get(&e.to.node))
            else {
                continue;
            };
            wires.add(&e.from, from, (to.clone(), Arc::from(e.to.port.as_str())));
        }
        for (name, from) in &t.outputs {
            if let Some(ports) = t.ports.get(&from.node) {
                let port = Arc::from(format!("{}{slot}.{name}", crate::repeat::OUT_PORT));
                wires.add(from, ports, (t.back.clone(), port));
            }
        }
        // an instance keeps its inner state while its row stays; none is persisted
        let states: States = Arc::new(Mutex::new(BTreeMap::new()));
        let mut built = Vec::new();
        for (rel, n) in &t.nodes {
            let id = format!("{prefix}{rel}");
            match self.build(&id, n, t.wired.contains(rel), None, None) {
                Ok((mut node, counted)) => {
                    node.in_repeat();
                    built.push((
                        rel,
                        Built {
                            id,
                            hash: n.hash,
                            node,
                            counted,
                        },
                    ));
                }
                Err(e) => {
                    self.progress.remove_instance(&t.repeat, row);
                    return Err(Refused::Config(e));
                }
            }
        }
        // the records before the tasks: a watch sees the nodes from their first sample
        self.probe.add_instance(
            &prefix,
            &t.repeat,
            t.nodes.iter().map(|(rel, _)| rel.as_str()),
        );
        let stop = inst.stop.subscribe();
        for (rel, b) in built {
            let Some(inbox) = inst.inboxes.get(rel).cloned() else {
                continue;
            };
            let task = self.spawn(b, inbox, wires.take(rel), states.clone(), stop.clone());
            inst.tasks.push(task);
        }
        Ok(inst)
    }
}

/// A node built for its task.
struct Built {
    id: String,
    hash: u32,
    node: Box<dyn Node>,
    counted: Counted,
}

/// Why a row got no instance.
#[derive(Debug)]
pub(crate) enum Refused {
    /// The flow's bound of nodes or window samples is reached ([`Budget`]).
    Bound,
    /// A node of the block is refused (the compiler checked the model: not expected).
    Config(nodes::ConfigError),
}

/// The block a `repeat` runs per row, ready to start (ADR 0076 §1).
pub(crate) struct Template {
    /// The repeat's node id.
    pub(crate) repeat: String,
    /// The model's nodes by their id below the repeat.
    nodes: Vec<(String, NodeDef)>,
    ports: BTreeMap<String, Ports>,
    edges: Vec<crate::def::Edge>,
    /// Each input of the block: the inner inputs it feeds.
    pub(crate) inputs: BTreeMap<String, Vec<Endpoint>>,
    /// Each output of the block, in order, and the inner output it repeats.
    pub(crate) outputs: Vec<(String, Endpoint)>,
    /// The inner nodes an edge leads into.
    wired: HashSet<String>,
    /// The model's `map` blocks, at the port where an instance's row goes in.
    pub(crate) maps: Vec<Endpoint>,
    /// The window samples one instance keeps at most.
    samples: u64,
    /// The repeat's own inbox: the instances' outputs come back there.
    back: Arc<Inbox>,
}

impl Template {
    fn of(
        repeat: &str,
        r: &crate::def::RepeatDef,
        def: &FlowDef,
        ports: &BTreeMap<String, Ports>,
        back: Arc<Inbox>,
    ) -> Self {
        let full = |rel: &str| format!("{repeat}/{rel}");
        let nodes: Vec<(String, NodeDef)> = r
            .nodes
            .iter()
            .filter_map(|rel| Some((rel.clone(), def.nodes.get(&full(rel))?.clone())))
            .collect();
        let ports = r
            .nodes
            .iter()
            .filter_map(|rel| Some((rel.clone(), ports.get(&full(rel))?.clone())))
            .collect();
        let mut wired: HashSet<String> = r.edges.iter().map(|e| e.to.node.clone()).collect();
        wired.extend(r.inputs.values().flatten().map(|t| t.node.clone()));
        let maps = nodes
            .iter()
            .filter(|(_, n)| n.ty == crate::repeat::map::TYPE)
            .map(|(rel, _)| Endpoint {
                node: rel.clone(),
                port: crate::repeat::map::ROW_PORT.to_owned(),
            })
            .collect();
        Self {
            maps,
            repeat: repeat.to_owned(),
            samples: samples_of(nodes.iter().map(|(_, n)| n)),
            nodes,
            ports,
            edges: r.edges.clone(),
            inputs: r.inputs.clone(),
            outputs: r.outputs.clone(),
            wired,
            back,
        }
    }
}

/// One running instance of a repeated block: its node tasks end when it is dropped.
pub(crate) struct Instance {
    ctx: Arc<RunCtx>,
    /// `<repeat>/<row>/`: its nodes' ids begin with it.
    prefix: String,
    inboxes: HashMap<String, Arc<Inbox>>,
    tasks: Vec<JoinHandle<()>>,
    /// Never sent: its receivers are the tasks' stop (the tasks end by abort).
    stop: watch::Sender<bool>,
    nodes: usize,
    edges: usize,
    samples: u64,
}

impl Instance {
    /// A sample into the inner inputs `to`.
    pub(crate) fn feed(&self, to: &[Endpoint], m: &Msg) {
        for t in to {
            if let Some(i) = self.inboxes.get(&t.node) {
                i.push_now(&t.port, m.clone());
            }
        }
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        let mut dying = RunCtx::lock(&self.ctx.dying);
        dying.retain(|t| !t.is_finished());
        for t in self.tasks.drain(..) {
            t.abort();
            dying.push(t);
        }
        drop(dying);
        self.ctx.probe.remove_instance(&self.prefix);
        let mut b = RunCtx::lock(&self.ctx.budget);
        b.nodes += self.nodes;
        b.edges += self.edges;
        b.samples += self.samples;
    }
}

/// What a `repeat` node gets from its run (ADR 0076 §1): its block, and how to start an
/// instance of it.
pub struct RepeatHost {
    ctx: Arc<RunCtx>,
    pub(crate) template: Arc<Template>,
}

impl RepeatHost {
    pub(crate) fn start(
        &self,
        row: u64,
        label: Option<&str>,
        slot: u64,
    ) -> Result<Instance, Refused> {
        self.ctx.instance(&self.template, row, label, slot)
    }

    pub(crate) fn progress(&self) -> &Arc<Progress> {
        &self.ctx.progress
    }

    /// Rows refused (the bound reached): counted in `~val.stats`.
    pub(crate) fn refused(&self, n: u64) {
        if n > 0 {
            self.ctx.stats.rows_refused.fetch_add(n, Ordering::Relaxed);
        }
    }
}

/// Where a node task counts (ADR 0045): the flow's stats, and whether its node is a
/// command block whose events count as commands; with the step its events report into
/// (ADR 0076).
struct Counted {
    stats: Arc<FlowStats>,
    command: bool,
    step: Option<(Arc<Progress>, String)>,
}

/// After a node handled a sample of the progress run `epoch` (ADR 0076): what it sends goes
/// on in that run, and a command block's events report into its `step`.
fn carry_progress(epoch: u64, out: &mut Out, counted: &Counted) {
    if epoch != 0 {
        for (_, m) in &mut out.0 {
            if m.epoch == 0 {
                m.epoch = epoch;
            }
        }
    }
    if let Some((progress, step)) = &counted.step {
        for (port, m) in &out.0 {
            if let Some(ev) = CommandEvent::from_name(port) {
                progress.command(step, ev, m);
            }
        }
    }
}

/// Put the state of node `id` into the run's map, for the next flush.
fn save_state(states: &States, id: &str, hash: u32, node: &dyn Node) {
    let state = std::panic::catch_unwind(AssertUnwindSafe(|| node.state()));
    let mut states = states.lock().unwrap_or_else(|p| p.into_inner());
    match state {
        Ok(Some(st)) => {
            states.insert(id.to_owned(), (hash, st));
        }
        // no state now: what the run restored for the node is no more its state (a table
        // variable that became live)
        Ok(None) => {
            states.remove(id);
        }
        // a panic says nothing: what was there stays
        Err(_) => {}
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "a node task takes what it owns by value: one argument per channel and handle"
)]
async fn run_node(
    id: String,
    hash: u32,
    mut node: Box<dyn Node>,
    inbox: Arc<Inbox>,
    routes: HashMap<String, Route>,
    echoes: Echoes,
    io: Io,
    states: States,
    mut stop: watch::Receiver<bool>,
    mut flush: watch::Receiver<u64>,
    panics: mpsc::UnboundedSender<String>,
    probe: Arc<Probe>,
    counted: Counted,
) {
    let stats = &counted.stats;
    let save = |node: &dyn Node| save_state(&states, &id, hash, node);
    if std::panic::catch_unwind(AssertUnwindSafe(|| node.start(&io))).is_err() {
        let _ = panics.send(format!("nodes.{id}: panic in start"));
        return;
    }
    // asks from here on are seen: an ask sent once this task is alive is never missed
    let mut asks = probe.asks();
    asks.borrow_and_update();
    // the operands' constants are the inputs' values from the start
    for (port, v) in node.seeds() {
        let v = Payload::new(v);
        probe.record(&id, Some((&port, &v, Quality::Good)), &[], None);
    }
    let _alive = Alive::new(&probe, &id);
    // An ask is answered once the inbox is empty, so what start queued (a variable's
    // value) is recorded and routed before the answer (a preview's snapshot has it).
    let mut pending_ask: Option<u64> = None;
    let statics = probe.statics(&id);
    // The parameters' change counter as their echo outputs and the recorder last saw it.
    let rev_now = |node: &dyn Node| node.live_params().map(|(r, _)| r);
    let mut echo_rev = rev_now(node.as_ref());
    let mut rec_rev = echo_rev;
    let mut echoed: BTreeMap<String, Value> = BTreeMap::new();
    if !echoes.params.is_empty() {
        // a parameter's echo sends once at start
        let mut out = Out::default();
        let now = now_us();
        for p in &echoes.params {
            let v = node
                .live_params()
                .and_then(|(_, m)| m.get(p).cloned())
                .or_else(|| statics.get(p).cloned());
            if let Some(v) = v {
                echoed.insert(p.clone(), v.clone());
                out.emit(p.clone(), Msg::new(v, Quality::Good, now).at_start());
            }
        }
        probe.record(&id, None, &out.0, None);
        route(&routes, &mut out, stats).await;
    }
    let clock = |p: std::time::Duration, first: tokio::time::Instant| {
        let mut iv = tokio::time::interval_at(first, p);
        iv.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        iv
    };
    // every call into a node runs under the panic guard, the small ones too: a node that
    // panics while it says its clock ends its flow's run as any other panic does
    let clock_of = |node: &dyn Node| {
        std::panic::catch_unwind(AssertUnwindSafe(|| {
            (node.tick_every(), node.first_tick_now())
        }))
    };
    let Ok((mut period, at_once)) = clock_of(node.as_ref()) else {
        let _ = panics.send(format!("nodes.{id}: panic in tick_every"));
        return;
    };
    let mut tick = period.map(|p| {
        let first = tokio::time::Instant::now();
        clock(p, if at_once { first } else { first + p })
    });
    // A tick at the start is born at the start, and so is what a node sends while it handles
    // a sample that was (ADR 0040 §2): the mark goes on with everything such a call sends. The
    // same holds for a sample made of typed constants (spec 06 0.2.30).
    let mut start_tick = at_once;
    let mut out = Out::default(); // one buffer for every call: `route` leaves it empty
    loop {
        // the marks of the sample handled (none for a tick), and its progress run (ADR 0076)
        let (mut born_at_start, mut of_constants, mut epoch) = (false, false, 0);
        let ok = tokio::select! {
            (port, m) = inbox.pop() => {
                (born_at_start, of_constants, epoch) = (m.start, m.constant, m.epoch);
                if counts_in(&port) {
                    stats.took_in();
                }
                if !port.starts_with("__") {
                    // an input's echo goes out before the node handles the sample
                    if !echoes.inputs.is_empty() && echoes.inputs.contains(&*port) {
                        out.emit(port.to_string(), m.clone());
                    }
                    // the input's slot, before the node takes the sample (no copy of it)
                    probe.record(&id, Some((&port, &m.v, m.q)), &[], None);
                }
                std::panic::catch_unwind(AssertUnwindSafe(|| node.input(&port, m, &io, &mut out))).is_ok()
            }
            _ = async { match tick.as_mut() { Some(t) => { t.tick().await; } None => std::future::pending::<()>().await } } => {
                born_at_start = std::mem::take(&mut start_tick);
                std::panic::catch_unwind(AssertUnwindSafe(|| node.tick(now_us(), &mut out))).is_ok()
            }
            Ok(()) = asks.changed() => {
                pending_ask = Some(*asks.borrow_and_update());
                true
            }
            _ = flush.changed() => { save(node.as_ref()); true }
            _ = stop.changed() => { save(node.as_ref()); return; }
        };
        if !ok {
            warn!(node = %id, "flow node panicked");
            let _ = panics.send(format!("nodes.{id}: panic"));
            return;
        }
        if counted.command && !out.0.is_empty() {
            stats.command_events(&out);
        }
        if born_at_start {
            for (_, m) in &mut out.0 {
                m.start = true;
                m.constant |= of_constants;
            }
        }
        carry_progress(epoch, &mut out, &counted);
        if !echoes.params.is_empty() {
            if let Some((rev, live)) = node.live_params() {
                if Some(rev) != echo_rev {
                    echo_rev = Some(rev);
                    let now = now_us();
                    for p in &echoes.params {
                        if let Some(v) = live.get(p) {
                            if echoed.get(p) != Some(v) {
                                out.emit(p.clone(), Msg::new(v.clone(), Quality::Good, now));
                                echoed.insert(p.clone(), v.clone());
                            }
                        }
                    }
                }
            }
        }
        // the last sample of every port, watched or not (spec 06 0.2.18)
        let live = node.live_params().filter(|(r, _)| Some(*r) != rec_rev);
        if let Some((r, _)) = live {
            rec_rev = Some(r);
        }
        if !out.0.is_empty() || live.is_some() {
            probe.record(&id, None, &out.0, live.map(|(_, m)| m));
        }
        route(&routes, &mut out, stats).await;
        // a parameter on its port may change the clock (`timer.period_ms`, `delay.ms`,
        // `window.size_s`): the new one starts one period from now
        let Ok((now_every, _)) = clock_of(node.as_ref()) else {
            warn!(node = %id, "flow node panicked");
            let _ = panics.send(format!("nodes.{id}: panic in tick_every"));
            return;
        };
        if now_every != period {
            start_tick = false;
            period = now_every;
            tick = period.map(|p| clock(p, tokio::time::Instant::now() + p));
        }
        if let Some(gen) = pending_ask {
            if inbox.is_empty() {
                pending_ask = None;
                probe.answer(&id, gen, node.live_params().map(|(_, m)| m));
                rec_rev = rev_now(node.as_ref());
            }
        }
    }
}

/// Send what a node emitted to the inboxes its edges name; a sample with an edge counts in
/// `samples_out`.
/// `out` is left empty. The edges of one output take the sample in their order; the last one
/// takes the sample itself, the others a copy.
async fn route(routes: &HashMap<String, Route>, out: &mut Out, stats: &FlowStats) {
    for (port, m) in out.0.drain(..) {
        if let Some(((last, last_port), others)) =
            routes.get(port.as_ref()).and_then(|t| t.split_last())
        {
            stats.samples_out.fetch_add(1, Ordering::Relaxed);
            for (target, in_port) in others {
                target.push(in_port, m.clone()).await;
            }
            last.push(last_port, m).await;
        }
    }
}

/// A node task, known to the probe while it runs (an opening watch waits for its parameters).
struct Alive<'a>(&'a Probe, &'a str);

impl<'a> Alive<'a> {
    fn new(probe: &'a Probe, id: &'a str) -> Self {
        probe.alive(id, true);
        Self(probe, id)
    }
}

impl Drop for Alive<'_> {
    fn drop(&mut self) {
        self.0.alive(self.1, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(x: f64) -> Msg {
        Msg::new(Value::Float(x), Quality::Good, 1)
    }

    fn big(tag: f64, cells: usize) -> Msg {
        Msg::new(
            Value::Array((0..cells).map(|_| Value::Float(tag)).collect()),
            Quality::Good,
            1,
        )
    }

    fn tags(i: &Inbox) -> Vec<f64> {
        i.lock()
            .items
            .iter()
            .map(|(_, m, _)| match m.v.get() {
                Value::Array(a) => a.first().and_then(Value::as_f64).unwrap_or(-1.0),
                v => v.as_f64().unwrap_or(-1.0),
            })
            .collect()
    }

    /// A queue of large samples is bounded by their bytes (#254): past the bound the
    /// policy drops as for a full queue (here three of four tables of ~1/3 of the bound
    /// each fit), one sample fits into an empty queue whatever its size, and the bytes
    /// come back as samples leave.
    #[tokio::test]
    async fn an_inbox_is_bounded_by_bytes_too() {
        let cells = 1000;
        let one = crate::payload::weight(big(0.0, cells).v.get(), usize::MAX);
        let cap_bytes = one * 3 + one / 2;
        let stats = Arc::new(FlowStats::default());
        let old = Inbox::with_bytes(64, cap_bytes, Overflow::DropOldest, stats.clone());
        let new = Inbox::with_bytes(64, cap_bytes, Overflow::DropNewest, stats.clone());
        for x in 0..4 {
            old.push_now("in", big(f64::from(x), cells));
            new.push_now("in", big(f64::from(x), cells));
        }
        assert_eq!(tags(&old), [1.0, 2.0, 3.0]);
        assert_eq!(tags(&new), [0.0, 1.0, 2.0]);
        assert_eq!(stats.dropped.load(Ordering::Relaxed), 2);
        // small samples still go by count
        old.pop().await;
        old.push_now("in", msg(7.0));
        assert_eq!(tags(&old), [2.0, 3.0, 7.0]);
        // one sample larger than the bound fits into an empty queue
        let tiny = Inbox::with_bytes(64, 10, Overflow::DropOldest, stats.clone());
        tiny.push_now("in", big(5.0, cells));
        assert_eq!(tags(&tiny), [5.0]);
        tiny.push_now("in", big(6.0, cells));
        assert_eq!(tags(&tiny), [6.0]);
        tiny.pop().await;
        assert_eq!(tiny.lock().bytes, 0);
        // `block` waits for the bytes, not only for a free place
        let blk = Inbox::with_bytes(64, cap_bytes, Overflow::Block, stats.clone());
        let port: Arc<str> = Arc::from("in");
        for x in 0..3 {
            blk.push(&port, big(f64::from(x), cells)).await;
        }
        let waiting = blk.push(&port, big(3.0, cells));
        tokio::pin!(waiting);
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(50), &mut waiting)
                .await
                .is_err()
        );
        blk.pop().await;
        waiting.await;
        assert_eq!(tags(&blk), [1.0, 2.0, 3.0]);
    }

    /// The weight of a value: what it holds, and the walk stops at its bound.
    #[test]
    fn weight_counts_what_a_value_holds() {
        use crate::payload::weight;
        let node = std::mem::size_of::<Value>();
        assert_eq!(weight(&Value::Float(1.0), usize::MAX), node);
        assert_eq!(weight(&Value::Str("abcd".into()), usize::MAX), node + 4);
        let a = Value::Array(vec![Value::Null; 10]);
        assert_eq!(weight(&a, usize::MAX), 11 * node);
        assert!(weight(&Value::Array(vec![Value::Null; 100_000]), 1000) < 1000 + node);
        // past 32 levels a list is not walked: it weighs the bound
        let mut deep = Value::Array(vec![Value::Null]);
        for _ in 0..40 {
            deep = Value::Array(vec![deep]);
        }
        assert_eq!(weight(&deep, 1 << 20), 1 << 20);
    }

    /// Every edge of an output takes every sample, in the order of the edges and of the
    /// samples; the buffer is empty after it; a sample on an output with no edge goes nowhere
    /// and does not count.
    #[tokio::test]
    async fn route_keeps_the_order_of_edges_and_samples() {
        for overflow in [Overflow::DropOldest, Overflow::Block] {
            let stats = Arc::new(FlowStats::default());
            let a = Inbox::new(16, overflow, stats.clone());
            let b = Inbox::new(16, overflow, stats.clone());
            let edge = |i: &Arc<Inbox>, p: &str| (i.clone(), Arc::<str>::from(p));
            let routes: HashMap<String, Route> = HashMap::from([
                (
                    "out".to_owned(),
                    vec![edge(&a, "in.0"), edge(&b, "in"), edge(&a, "in.1")],
                ),
                ("event".to_owned(), vec![edge(&b, "trigger")]),
            ]);
            let mut out = Out::default();
            out.emit("out", msg(1.0));
            out.emit("nobody", msg(9.0));
            out.emit("event", msg(2.0));
            out.emit("out".to_owned(), msg(3.0));
            route(&routes, &mut out, &stats).await;
            assert!(out.0.is_empty());
            assert_eq!(stats.samples_out.load(Ordering::Relaxed), 3);
            let all = |i: &Inbox| -> Vec<(String, Msg)> {
                i.lock()
                    .items
                    .iter()
                    .map(|(p, m, _)| (p.to_string(), m.clone()))
                    .collect()
            };
            let at = |p: &str, x: f64| (p.to_owned(), msg(x));
            assert_eq!(
                all(&a),
                [
                    at("in.0", 1.0),
                    at("in.1", 1.0),
                    at("in.0", 3.0),
                    at("in.1", 3.0)
                ]
            );
            assert_eq!(all(&b), [at("in", 1.0), at("trigger", 2.0), at("in", 3.0)]);
        }
    }

    /// Fan-out isolation (issue #160): every edge of an output takes the one table, not a
    /// copy; a node that changes the table it took changes a copy of its own, and the sample
    /// of the other edge stays as it was sent.
    #[tokio::test]
    async fn the_edges_share_a_table_and_a_change_stays_on_its_edge() {
        let stats = Arc::new(FlowStats::default());
        let a = Inbox::new(16, Overflow::DropOldest, stats.clone());
        let b = Inbox::new(16, Overflow::DropOldest, stats.clone());
        let routes: HashMap<String, Route> = HashMap::from([(
            "out".to_owned(),
            vec![(a.clone(), Arc::from("in")), (b.clone(), Arc::from("in"))],
        )]);
        let table = Value::Map(BTreeMap::from([(
            "rows".to_owned(),
            Value::Array(vec![Value::UInt(1), Value::UInt(2)]),
        )]));
        let mut out = Out::default();
        out.emit("out", Msg::new(table.clone(), Quality::Good, 1));
        route(&routes, &mut out, &stats).await;
        let (_, mut on_a) = a.pop().await;
        let (_, on_b) = b.pop().await;
        assert!(on_a.v.shares(&on_b.v), "one table on both edges");
        if let Value::Map(m) = on_a.v.make_mut() {
            m.insert("changed".to_owned(), Value::Bool(true));
        }
        assert!(!on_a.v.shares(&on_b.v));
        assert_eq!(on_b.v, table, "the other edge's sample is as it was sent");
        assert_ne!(on_a.v, table);
    }
}
