//! Live values of a deployed flow (ADR 0038 §3–§4): `dataflows/<id>/~act/watch` (a stream) and
//! `dataflows/<id>/~act/ports` (one snapshot).
//!
//! Each flow has one [`Probe`]. Its node tasks record the last sample of every port and the
//! effective parameters into it from the start, watched or not (spec 06 0.2.18): one slot per
//! port that had a sample, in a record of its own per node, so a node task locks only its own
//! node's record and never waits for another node. A slot is overwritten in place: a number or
//! a bool costs no allocation, a text, list or map is copied. Watches only wake on changes
//! while one is open. So a variable that sent once at deploy shows in every later snapshot.
//!
//! Rows (CBOR maps, text keys; `[v, q]` with `q` the quality code):
//! 1. `{t, snapshot: true, nodes: {<node>: {in: {<port>: [v, q]}, out: {…}, params: {<p>: v}}}}`;
//! 2. `{t, snapshot: false, nodes: {…}, gone?: [<node>]}` with only what changed (empty
//!    `in`/`out`/`params` left out), at most `max_hz` rows per second, the latest value winning
//!    inside a period; `gone` names the nodes of a repeat's instances that stopped since the
//!    last row;
//! 3. `{t, nodes: {}}` after [`HEARTBEAT`] without a row;
//! 4. the stream ends after [`TTL`], on a redeploy (last row `{t, redeployed: <version>}`), on
//!    remove, or when the engine stops.
//!
//! The nodes of a repeat's instances (ADR 0076 §1) are `<repeat>/<row>/<inner>`: each has a
//! record while its instance runs, with its model's (`<repeat>/<inner>`) parameters. `nodes`
//! of the action names them as [`only`] says.

use crate::def::FlowDef;
use crate::nodes::{Msg, Payload, SinkOp};
use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::Instant;
use wyrm_core::{Quality, Status, Value};
use wyrm_link_sdk::{now_us, LinkError};

/// Watches of one flow at most.
pub const MAX_PER_FLOW: usize = 8;
/// Watches of one site (every flow of the engine) at most.
pub const MAX_PER_SITE: usize = 64;
/// Rows per second when the caller gives no `max_hz`.
pub const DEFAULT_HZ: f64 = 4.0;
/// The highest `max_hz`.
pub const MAX_HZ: f64 = 20.0;
/// A row without changes after this long without a row.
pub const HEARTBEAT: Duration = Duration::from_secs(10);
/// A watch ends after this long; the editor opens it again.
pub const TTL: Duration = Duration::from_secs(30 * 60);
/// The action's `timeout_ms`: the gateway's idle wait per reply is this plus 5 s.
pub const TIMEOUT_MS: u32 = 30_000;
/// How long an opening watch waits for the node tasks to give their parameters.
const ASK_WAIT: Duration = Duration::from_millis(200);

/// Why the watches of a flow end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// A new version replaced the flow: the last row says which.
    Redeployed(u64),
    /// The flow was removed, or the engine stops.
    Gone,
}

#[derive(Debug, Clone)]
struct PortRec {
    /// Shared with the sample: keeping the last sample of a port copies no table.
    v: Payload,
    q: Quality,
    seq: u64,
}

#[derive(Debug, Clone)]
struct ParamRec {
    v: Value,
    seq: u64,
}

#[derive(Debug, Default)]
struct NodeRec {
    seq: u64,
    ins: BTreeMap<String, PortRec>,
    outs: BTreeMap<String, PortRec>,
    params: BTreeMap<String, ParamRec>,
}

/// What a preview's sink would have done last (ADR 0038 §5).
#[derive(Debug, Clone)]
struct SinkRec {
    op: SinkOp,
    key: String,
    v: Value,
    seq: u64,
}

#[derive(Debug, Default)]
struct Data {
    /// A preview's sinks: the latest per node.
    sinks: BTreeMap<String, SinkRec>,
    /// The node tasks that run, and the last request for parameters each answered.
    alive: BTreeMap<String, u64>,
    /// The nodes of stopped instances of a repeat, and the change number of their stop: a row
    /// of changes names them (`gone`) until an instance of that row starts again.
    gone: BTreeMap<String, u64>,
}

/// The record of an instance's node: its model's id (for its parameters) and the record.
type InstanceRec = (String, Arc<Mutex<NodeRec>>);

/// The recorder of one flow's live values, shared by its node tasks and its watches.
pub struct Probe {
    open: AtomicUsize,
    /// The last change's number: every record takes the next one.
    seq: AtomicU64,
    /// One record per node of the flow, each behind its own lock.
    nodes: BTreeMap<String, Mutex<NodeRec>>,
    /// One record per node of the repeats' running instances (ADR 0076 §1), by its id
    /// `<repeat>/<row>/<inner>`.
    instances: RwLock<BTreeMap<String, InstanceRec>>,
    data: Mutex<Data>,
    /// The record's `seq`, for the watches to wake on.
    wake: watch::Sender<u64>,
    /// A request to the node tasks: record your parameters now.
    ask: watch::Sender<u64>,
    end: watch::Sender<Option<End>>,
    /// Each node's parameters from its config (`crate::catalog::effective_params`).
    statics: BTreeMap<String, BTreeMap<String, Value>>,
    /// The parameters of the nodes of the repeats' models: their instances' parameters.
    models: BTreeMap<String, BTreeMap<String, Value>>,
}

impl Probe {
    pub fn new(def: &FlowDef) -> Arc<Self> {
        // the models of the repeats never run (ADR 0076 §1): they have no record, their
        // instances have one each while they run
        let statics = def
            .running()
            .map(|(id, n)| (id.clone(), crate::catalog::effective_params(&n.ty, &n.cfg)))
            .collect();
        let models = def
            .nodes
            .iter()
            .filter(|(id, _)| def.repeat_of(id).is_some())
            .map(|(id, n)| (id.clone(), crate::catalog::effective_params(&n.ty, &n.cfg)))
            .collect();
        Arc::new(Self {
            open: AtomicUsize::new(0),
            seq: AtomicU64::new(0),
            nodes: def
                .running()
                .map(|(id, _)| (id.clone(), Mutex::new(NodeRec::default())))
                .collect(),
            instances: RwLock::new(BTreeMap::new()),
            data: Mutex::new(Data::default()),
            wake: watch::channel(0).0,
            ask: watch::channel(0).0,
            end: watch::channel(None).0,
            statics,
            models,
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Data> {
        self.data.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The record of `node`, locked; `None` for a node the flow does not have.
    fn node(&self, id: &str) -> Option<std::sync::MutexGuard<'_, NodeRec>> {
        self.nodes
            .get(id)
            .map(|m| m.lock().unwrap_or_else(|p| p.into_inner()))
    }

    /// `f` on the record of `id`: a node of the flow, or of a running instance of a repeat;
    /// `None` when there is none.
    fn with_node<R>(&self, id: &str, f: impl FnOnce(&mut NodeRec) -> R) -> Option<R> {
        if let Some(mut n) = self.node(id) {
            return Some(f(&mut n));
        }
        let all = self.instances.read().unwrap_or_else(|p| p.into_inner());
        let (_, rec) = all.get(id)?;
        let mut n = rec.lock().unwrap_or_else(|p| p.into_inner());
        Some(f(&mut n))
    }

    /// The nodes of a new instance of `repeat`, `<prefix><inner>` for each inner node, get a
    /// record (ADR 0076 §1) before their tasks start.
    pub(crate) fn add_instance<'a>(
        &self,
        prefix: &str,
        repeat: &str,
        inner: impl Iterator<Item = &'a str>,
    ) {
        let ids: Vec<String> = {
            let mut all = self.instances.write().unwrap_or_else(|p| p.into_inner());
            inner
                .map(|rel| {
                    let id = format!("{prefix}{rel}");
                    all.insert(
                        id.clone(),
                        (
                            format!("{repeat}/{rel}"),
                            Arc::new(Mutex::new(NodeRec::default())),
                        ),
                    );
                    id
                })
                .collect()
        };
        let mut d = self.lock();
        for id in &ids {
            d.gone.remove(id);
        }
    }

    /// An instance stopped: the records of its nodes (`<prefix>…`) go, and the next row of
    /// changes names them in `gone`.
    pub(crate) fn remove_instance(&self, prefix: &str) {
        let ids: Vec<String> = {
            let mut all = self.instances.write().unwrap_or_else(|p| p.into_inner());
            let ids: Vec<String> = all
                .range(prefix.to_owned()..)
                .take_while(|(id, _)| id.starts_with(prefix))
                .map(|(id, _)| id.clone())
                .collect();
            for id in &ids {
                all.remove(id);
            }
            ids
        };
        if ids.is_empty() {
            return;
        }
        let seq = self.next_seq();
        {
            let mut d = self.lock();
            for id in ids {
                d.gone.insert(id, seq);
            }
        }
        self.bump();
    }

    fn next_seq(&self) -> u64 {
        self.seq.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Whether a watch (or a `ports` call, or a preview) holds the probe open: only then do
    /// records wake anyone.
    pub fn on(&self) -> bool {
        self.open.load(Ordering::Relaxed) > 0
    }

    /// Open watches (and `ports` calls in flight).
    pub fn watchers(&self) -> usize {
        self.open.load(Ordering::Relaxed)
    }

    /// The parameters of `node` from its config (an instance's node: its model's).
    pub fn statics(&self, node: &str) -> BTreeMap<String, Value> {
        if let Some(s) = self.statics.get(node) {
            return s.clone();
        }
        let all = self.instances.read().unwrap_or_else(|p| p.into_inner());
        all.get(node)
            .and_then(|(model, _)| self.models.get(model))
            .cloned()
            .unwrap_or_default()
    }

    /// End every watch of this flow.
    pub fn end(&self, why: End) {
        self.end.send_replace(Some(why));
    }

    /// Requests for parameters, for one node task.
    pub(crate) fn asks(&self) -> watch::Receiver<u64> {
        self.ask.subscribe()
    }

    /// A node task starts (`true`) or ends.
    pub(crate) fn alive(&self, node: &str, yes: bool) {
        let mut d = self.lock();
        if yes {
            d.alive.insert(node.to_owned(), 0);
        } else {
            d.alive.remove(node);
        }
    }

    /// A node task answers request `gen` with its live parameters (`None`: its config).
    pub(crate) fn answer(&self, node: &str, gen: u64, params: Option<&BTreeMap<String, Value>>) {
        // the parameters first: an asker that sees the answer sees them too
        let changed = match params {
            Some(p) => self
                .with_node(node, |n| self.record_params(n, p))
                .unwrap_or(false),
            None => false,
        };
        if let Some(g) = self.lock().alive.get_mut(node) {
            *g = gen;
        }
        if changed {
            self.bump();
        }
    }

    /// One call of a node: the sample it took (`(port, v, q)`), what it sent, and its live
    /// parameters when they changed.
    pub(crate) fn record(
        &self,
        node: &str,
        input: Option<(&str, &Payload, Quality)>,
        outs: &[(crate::nodes::PortName, Msg)],
        params: Option<&BTreeMap<String, Value>>,
    ) {
        let changed = self.with_node(node, |n| {
            let mut changed = false;
            if let Some((port, v, q)) = input {
                changed |= self.record_port(n, true, port, v, q);
            }
            for (port, m) in outs {
                changed |= self.record_port(n, false, port, &m.v, m.q);
            }
            if let Some(p) = params {
                changed |= self.record_params(n, p);
            }
            changed
        });
        if changed == Some(true) {
            self.bump();
        }
    }

    /// The slot of `port` takes `v`, in place; `false` when it held that already.
    fn record_port(
        &self,
        n: &mut NodeRec,
        input: bool,
        port: &str,
        v: &Payload,
        q: Quality,
    ) -> bool {
        let m = if input { &mut n.ins } else { &mut n.outs };
        let seq = match m.get_mut(port) {
            Some(x) if x.v == *v && x.q == q => return false,
            Some(x) => {
                let seq = self.next_seq();
                x.v.clone_from(v);
                x.q = q;
                x.seq = seq;
                seq
            }
            None => {
                let seq = self.next_seq();
                m.insert(
                    port.to_owned(),
                    PortRec {
                        v: v.clone(),
                        q,
                        seq,
                    },
                );
                seq
            }
        };
        n.seq = seq;
        true
    }

    fn record_params(&self, n: &mut NodeRec, params: &BTreeMap<String, Value>) -> bool {
        let mut seq = None;
        for (p, v) in params {
            if n.params.get(p).is_some_and(|x| &x.v == v) {
                continue;
            }
            let s = *seq.get_or_insert_with(|| self.next_seq());
            match n.params.get_mut(p) {
                Some(x) => {
                    x.v.clone_from(v);
                    x.seq = s;
                }
                None => {
                    n.params.insert(
                        p.clone(),
                        ParamRec {
                            v: v.clone(),
                            seq: s,
                        },
                    );
                }
            }
        }
        if let Some(s) = seq {
            n.seq = s;
        }
        seq.is_some()
    }

    /// A preview's sink `node` would do `op` on `key` with `v` (the latest per node is kept).
    pub(crate) fn sink(&self, node: &str, op: SinkOp, key: &str, v: Value) {
        {
            let seq = self.next_seq();
            let mut d = self.lock();
            d.sinks.insert(
                node.to_owned(),
                SinkRec {
                    op,
                    key: key.to_owned(),
                    v,
                    seq,
                },
            );
        }
        self.bump();
    }

    /// Wake the open watches; with none open there is nobody to wake.
    fn bump(&self) {
        if self.on() {
            self.wake.send_replace(self.seq.load(Ordering::Relaxed));
        }
    }

    /// Wait (at most `max`) until `nodes` node tasks run and the flow is quiet: a round of
    /// asks in which no node recorded anything. Each task answers an ask once its inbox is
    /// empty, so what the nodes sent at start (a variable's value, a parameter's echo) is in
    /// the next snapshot. A busy flow (a source at 20 Hz) is never quiet: `max` bounds it.
    pub async fn settle(&self, nodes: usize, max: Duration) {
        let deadline = Instant::now() + max;
        while self.lock().alive.len() < nodes && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        while Instant::now() < deadline {
            let before = self.seq.load(Ordering::Relaxed);
            self.ask_params().await;
            if self.seq.load(Ordering::Relaxed) == before {
                return;
            }
        }
    }

    /// Hold the probe open: records wake the watches until the guard drops.
    pub fn hold(self: &Arc<Self>) -> Hold {
        self.open.fetch_add(1, Ordering::Relaxed);
        Hold(self.clone())
    }

    /// Ask every running node task for its parameters and wait (at most [`ASK_WAIT`]) for the
    /// answers.
    async fn ask_params(&self) {
        let mut gen = 0;
        self.ask.send_modify(|g| {
            *g += 1;
            gen = *g;
        });
        let deadline = Instant::now() + ASK_WAIT;
        loop {
            if self.lock().alive.values().all(|g| *g >= gen) || Instant::now() >= deadline {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    /// Row 1: every recorded port and every parameter of the nodes in `only` (all: `None`),
    /// and the record's `seq`.
    fn snapshot(&self, only: Option<&Only>) -> (Value, u64) {
        // the number before the records are read: a change while they are read comes again
        // in the next row, never lost
        let seen = self.seq.load(Ordering::Relaxed);
        let mut nodes = BTreeMap::new();
        for (id, statics) in &self.statics {
            if only.is_some_and(|o| !o.has(id)) {
                continue;
            }
            let rec = self.node(id);
            nodes.insert(id.clone(), whole(statics, rec.as_deref()));
        }
        {
            let all = self.instances.read().unwrap_or_else(|p| p.into_inner());
            let none = BTreeMap::new();
            for (id, (model, rec)) in all.iter() {
                if only.is_some_and(|o| !o.has(id)) {
                    continue;
                }
                let rec = rec.lock().unwrap_or_else(|p| p.into_inner());
                let statics = self.models.get(model).unwrap_or(&none);
                nodes.insert(id.clone(), whole(statics, Some(&rec)));
            }
        }
        let mut r = row_map(Some(true), nodes, None);
        add_sinks(&mut r, &self.lock(), 0, only);
        (Value::Map(r), seen)
    }

    /// Row 2: what changed after `since`, or `None` when nothing did (in `only`); and the
    /// record's `seq`.
    fn changes(&self, since: u64, only: Option<&Only>) -> (Option<Value>, u64) {
        let seen = self.seq.load(Ordering::Relaxed);
        let mut nodes = BTreeMap::new();
        for (id, r) in &self.nodes {
            if only.is_some_and(|o| !o.has(id)) {
                continue;
            }
            let r = r.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(n) = changed(&r, since) {
                nodes.insert(id.clone(), n);
            }
        }
        {
            let all = self.instances.read().unwrap_or_else(|p| p.into_inner());
            for (id, (_, r)) in all.iter() {
                if only.is_some_and(|o| !o.has(id)) {
                    continue;
                }
                let r = r.lock().unwrap_or_else(|p| p.into_inner());
                if let Some(n) = changed(&r, since) {
                    nodes.insert(id.clone(), n);
                }
            }
        }
        // a row of changes: nodes that changed, nodes that went, or sinks that acted
        let d = self.lock();
        let gone = gone_list(&d, since, only);
        let some = !nodes.is_empty() || gone.is_some();
        let mut r = row_map(Some(false), nodes, gone);
        let out = (add_sinks(&mut r, &d, since, only) || some).then_some(Value::Map(r));
        (out, seen)
    }
}

/// A node of row 1: every recorded port, and its parameters (`statics` with the live ones).
fn whole(statics: &BTreeMap<String, Value>, rec: Option<&NodeRec>) -> Value {
    let ports = |pick: fn(&NodeRec) -> &BTreeMap<String, PortRec>| {
        Value::Map(
            rec.map(|r| {
                pick(r)
                    .iter()
                    .map(|(p, x)| (p.clone(), sample(&x.v, x.q)))
                    .collect()
            })
            .unwrap_or_default(),
        )
    };
    let mut params = statics.clone();
    if let Some(r) = rec {
        for (p, x) in &r.params {
            params.insert(p.clone(), x.v.clone());
        }
    }
    Value::Map(BTreeMap::from([
        ("in".to_owned(), ports(|r| &r.ins)),
        ("out".to_owned(), ports(|r| &r.outs)),
        ("params".to_owned(), Value::Map(params)),
    ]))
}

/// A node of row 2: what changed after `since`; `None` when nothing did.
fn changed(r: &NodeRec, since: u64) -> Option<Value> {
    if r.seq <= since {
        return None;
    }
    let ports = |m: &BTreeMap<String, PortRec>| -> BTreeMap<String, Value> {
        m.iter()
            .filter(|(_, x)| x.seq > since)
            .map(|(p, x)| (p.clone(), sample(&x.v, x.q)))
            .collect()
    };
    let mut n = BTreeMap::new();
    for (k, m) in [("in", ports(&r.ins)), ("out", ports(&r.outs))] {
        if !m.is_empty() {
            n.insert(k.to_owned(), Value::Map(m));
        }
    }
    let params: BTreeMap<String, Value> = r
        .params
        .iter()
        .filter(|(_, x)| x.seq > since)
        .map(|(p, x)| (p.clone(), x.v.clone()))
        .collect();
    if !params.is_empty() {
        n.insert("params".into(), Value::Map(params));
    }
    Some(Value::Map(n))
}

/// `gone: [<node>]` of a row: the nodes of instances that stopped after `since`, in `only`;
/// `None` when there is none.
fn gone_list(d: &Data, since: u64, only: Option<&Only>) -> Option<Value> {
    let list: Vec<Value> = d
        .gone
        .iter()
        .filter(|(id, seq)| **seq > since && only.is_none_or(|o| o.has(id)))
        .map(|(id, _)| Value::from(id.as_str()))
        .collect();
    (!list.is_empty()).then_some(Value::Array(list))
}

/// Adds `sinks: [{node, op, key, value}]` to `row`: each sink of a node in `only` (all: `None`)
/// that acted after `since`, the latest per node. `false` when there is none (no key added).
fn add_sinks(row: &mut BTreeMap<String, Value>, d: &Data, since: u64, only: Option<&Only>) -> bool {
    let list: Vec<Value> = d
        .sinks
        .iter()
        .filter(|(n, s)| s.seq > since && only.is_none_or(|o| o.has(n)))
        .map(|(n, s)| {
            Value::Map(BTreeMap::from([
                ("node".to_owned(), Value::from(n.as_str())),
                ("op".to_owned(), Value::from(s.op.name())),
                ("key".to_owned(), Value::from(s.key.as_str())),
                ("value".to_owned(), s.v.clone()),
            ]))
        })
        .collect();
    if list.is_empty() {
        return false;
    }
    row.insert("sinks".into(), Value::Array(list));
    true
}

/// Keeps a [`Probe`] open: its records wake the watches while one is held.
pub struct Hold(Arc<Probe>);

impl Drop for Hold {
    fn drop(&mut self) {
        self.0.open.fetch_sub(1, Ordering::Relaxed);
    }
}

/// `[v, q]`.
fn sample(v: &Value, q: Quality) -> Value {
    Value::Array(vec![v.clone(), Value::UInt(u64::from(q.code()))])
}

fn row(snapshot: Option<bool>, nodes: BTreeMap<String, Value>, gone: Option<Value>) -> Value {
    Value::Map(row_map(snapshot, nodes, gone))
}

/// [`row`] before it is a value: the sinks are added to it.
fn row_map(
    snapshot: Option<bool>,
    nodes: BTreeMap<String, Value>,
    gone: Option<Value>,
) -> BTreeMap<String, Value> {
    let mut m = BTreeMap::from([
        ("t".to_owned(), Value::UInt(now_us())),
        ("nodes".to_owned(), Value::Map(nodes)),
    ]);
    if let Some(s) = snapshot {
        m.insert("snapshot".into(), Value::Bool(s));
    }
    if let Some(g) = gone {
        m.insert("gone".into(), g);
    }
    m
}

fn last_row(why: End) -> Option<Value> {
    match why {
        End::Redeployed(v) => Some(Value::Map(BTreeMap::from([
            ("t".to_owned(), Value::UInt(now_us())),
            ("redeployed".to_owned(), Value::UInt(v)),
        ]))),
        End::Gone => None,
    }
}

/// The argument `max_hz`: more than 0, at most [`MAX_HZ`]; [`DEFAULT_HZ`] when absent.
pub fn period(max_hz: Option<f64>) -> Result<Duration, LinkError> {
    let hz = max_hz.unwrap_or(DEFAULT_HZ);
    if !(hz > 0.0 && hz <= MAX_HZ) {
        return Err(LinkError::invalid_parameter(format!(
            "max_hz: more than 0, at most {MAX_HZ}"
        )));
    }
    Ok(Duration::from_secs_f64(1.0 / hz))
}

/// The nodes a watch or a `ports` call shows (`nodes` of the action).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Only {
    /// Node ids, those of instances (`<repeat>/<row>/<inner>`) too.
    ids: BTreeSet<String>,
    /// Whole instances, as `<repeat>/<row>/`: every node of the row's instance.
    rows: BTreeSet<String>,
    /// Nodes of a repeat's model (`<repeat>/<inner>`): that node in every instance.
    every: BTreeSet<String>,
    /// The flow's repeats.
    repeats: Vec<String>,
}

impl Only {
    /// The nodes `ids` alone (a test's filter).
    #[cfg(test)]
    pub(crate) fn just(ids: &[&str]) -> Self {
        Self {
            ids: ids.iter().map(|i| (*i).to_owned()).collect(),
            ..Self::default()
        }
    }

    /// Whether the node `id` is shown.
    pub fn has(&self, id: &str) -> bool {
        if self.ids.contains(id) || self.rows.iter().any(|r| id.starts_with(r.as_str())) {
            return true;
        }
        if self.every.is_empty() {
            return false;
        }
        crate::repeat::instance_of(self.repeats.iter().map(String::as_str), id)
            .is_some_and(|(r, _, inner)| self.every.contains(&format!("{r}/{inner}")))
    }
}

/// `nodes` from the action's arguments; absent or empty: every node. Each item is
/// - a node id of `def`;
/// - an instance of a custom block: its inner nodes (ADR 0040 §3);
/// - a node of a repeat's model (`<repeat>/<inner>`): that node in every instance;
/// - `<repeat>/<row>`: every node of the instance at that row (ADR 0076 §1), running or not
///   yet;
/// - `<repeat>/<row>/<inner>`: one node of that instance (`<inner>` an instance of a custom
///   block inside the model: its inner nodes).
///
/// A row is a decimal with no leading zero.
pub fn only(nodes: Option<&[String]>, def: &FlowDef) -> Result<Option<Only>, LinkError> {
    let Some(list) = nodes else {
        return Ok(None);
    };
    let mut out = Only {
        repeats: def.repeats.keys().cloned().collect(),
        ..Only::default()
    };
    let inner_of = |id: &str| -> Vec<String> {
        let inside = format!("{id}/");
        def.nodes
            .keys()
            .filter(|n| n.starts_with(&inside))
            .cloned()
            .collect()
    };
    for id in list {
        let plain: Vec<String> = if def.instances.contains_key(id) {
            inner_of(id)
        } else if def.nodes.contains_key(id) {
            vec![id.clone()]
        } else if let Some((r, row, inner)) =
            crate::repeat::instance_of(def.repeats.keys().map(String::as_str), id)
        {
            let model = format!("{r}/{inner}");
            if inner.is_empty() {
                out.rows.insert(format!("{r}/{row}/"));
            } else if def.instances.contains_key(&model) {
                let below = format!("{r}/");
                out.ids.extend(
                    inner_of(&model)
                        .iter()
                        .filter_map(|n| Some(format!("{r}/{row}/{}", n.strip_prefix(&below)?))),
                );
            } else if def.nodes.contains_key(&model) {
                out.ids.insert(id.clone());
            } else {
                return Err(LinkError::invalid_parameter(format!(
                    "nodes: {id}: {r} repeats no node {inner}"
                )));
            }
            continue;
        } else {
            return Err(LinkError::invalid_parameter(format!(
                "nodes: {id} is not a node of {}",
                def.id
            )));
        };
        for n in plain {
            if def.repeat_of(&n).is_some() {
                out.every.insert(n);
            } else {
                out.ids.insert(n);
            }
        }
    }
    let empty = out.ids.is_empty() && out.rows.is_empty() && out.every.is_empty();
    Ok((!empty).then_some(out))
}

/// Row 1 of `probe` for the nodes in `only` (a test's look into the probe).
#[cfg(test)]
pub(crate) fn snapshot_for_test(probe: &Probe, only: &Only) -> Value {
    probe.snapshot(Some(only)).0
}

/// Row 2 of `probe` after `since`, and its `seq` (a test's look into the probe).
#[cfg(test)]
pub(crate) fn changes_for_test(probe: &Probe, since: u64) -> (Option<Value>, u64) {
    probe.changes(since, None)
}

/// `ports`: row 1, recorded while this call holds the probe (ports sampled before are there
/// only while a watch is open).
pub async fn ports(probe: &Arc<Probe>, only: Option<&Only>) -> Value {
    let _hold = probe.hold();
    probe.ask_params().await;
    probe.snapshot(only).0
}

/// How long a watch waits after the first change before it collects a row: the time one pass
/// through a chain of blocks takes, so the values of one pass go in one row (ADR 0077 §6).
pub const SETTLE: Duration = Duration::from_millis(8);

/// Run one watch: send rows through `send` (`false`: the caller is gone) until it ends after
/// `ttl` ([`TTL`] for a watch), and return its last row. `cancel` ends it at once (a newer
/// watch of the same caller took its place).
pub async fn run<F, Fut>(
    probe: Arc<Probe>,
    only: Option<Only>,
    period: Duration,
    ttl: Duration,
    mut cancel: watch::Receiver<bool>,
    mut send: F,
) -> Option<Value>
where
    F: FnMut(Value) -> Fut,
    Fut: Future<Output = bool>,
{
    let _hold = probe.hold();
    let mut end = probe.end.subscribe();
    let mut wake = probe.wake.subscribe();
    wake.borrow_and_update();
    probe.ask_params().await;
    let (first, mut seen) = probe.snapshot(only.as_ref());
    if let Some(why) = *end.borrow_and_update() {
        return last_row(why);
    }
    if !send(first).await {
        return None;
    }
    let ttl = Instant::now() + ttl;
    let mut last = Instant::now();
    // the earliest time the next row of changes may go
    let mut next = Instant::now();
    loop {
        tokio::select! {
            r = end.changed() => {
                return match r {
                    Ok(()) => (*end.borrow_and_update()).and_then(last_row),
                    Err(_) => None,
                };
            }
            _ = cancel.changed() => return None,
            _ = tokio::time::sleep_until(ttl) => return None,
            _ = tokio::time::sleep_until(last + HEARTBEAT) => {
                if !send(row(None, BTreeMap::new(), None)).await {
                    return None;
                }
                last = Instant::now();
            }
            r = wake.changed() => {
                if r.is_err() {
                    return None;
                }
                // one row per period: what changes meanwhile goes with it, the latest winning.
                // And never at once: the first node of a pass woke the watch, the nodes
                // after it send within the next milliseconds, and one pass is one row
                // (ADR 0077 §6).
                let due = next.max(Instant::now() + SETTLE);
                {
                    tokio::select! {
                        r = end.changed() => {
                            return match r {
                                Ok(()) => (*end.borrow_and_update()).and_then(last_row),
                                Err(_) => None,
                            };
                        }
                        _ = cancel.changed() => return None,
                        _ = tokio::time::sleep_until(due) => {}
                    }
                }
                let (changes, s) = probe.changes(seen, only.as_ref());
                seen = s;
                if let Some(r) = changes {
                    if !send(r).await {
                        return None;
                    }
                    last = Instant::now();
                    next = last + period;
                }
            }
        }
    }
}

/// The open watches of a site, for the caps: at most `per_flow` on one flow and `per_site` in
/// all ([`MAX_PER_FLOW`] and [`MAX_PER_SITE`] by default). Previews use it with the subject in
/// place of the flow (`crate::preview`).
pub struct Watches {
    inner: Mutex<Reg>,
    per_flow: usize,
    per_site: usize,
    what: &'static str,
}

impl Default for Watches {
    fn default() -> Self {
        Self::with_caps(MAX_PER_FLOW, MAX_PER_SITE, "watches")
    }
}

#[derive(Default)]
struct Reg {
    next: u64,
    list: Vec<Entry>,
}

struct Entry {
    id: u64,
    flow: String,
    sub: String,
    cancel: watch::Sender<bool>,
}

/// One registered watch: dropping it frees its place.
pub struct Ticket {
    id: u64,
    reg: Arc<Watches>,
    cancel: watch::Receiver<bool>,
}

impl Ticket {
    /// Changes when a newer watch of the same caller takes this one's place.
    pub fn cancelled(&self) -> watch::Receiver<bool> {
        self.cancel.clone()
    }
}

impl Drop for Ticket {
    fn drop(&mut self) {
        self.reg.lock().list.retain(|e| e.id != self.id);
    }
}

impl Watches {
    /// A registry with these caps; `what` names its entries in a `busy` error.
    pub fn with_caps(per_flow: usize, per_site: usize, what: &'static str) -> Self {
        Self {
            inner: Mutex::new(Reg::default()),
            per_flow,
            per_site,
            what,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Reg> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// End every registered entry (the engine stops).
    pub fn cancel_all(&self) {
        for e in self.lock().list.drain(..) {
            e.cancel.send_replace(true);
        }
    }

    /// Open watches on `flow` (all flows: `None`).
    pub fn count(&self, flow: Option<&str>) -> usize {
        self.lock()
            .list
            .iter()
            .filter(|e| flow.is_none_or(|f| e.flow == f))
            .count()
    }

    /// Register a watch of `sub` on `flow`. At a cap the oldest watch of the same caller (on
    /// that flow, or on the site) ends to make room: the engine cannot see a caller that went
    /// away without a word, and an editor opens its watch again on every start. A cap full of
    /// other callers' watches is `busy`.
    pub fn open(self: &Arc<Self>, flow: &str, sub: &str) -> Result<Ticket, LinkError> {
        let (per_flow, per_site, noun) = (self.per_flow, self.per_site, self.what);
        let mut r = self.lock();
        let busy = |what: &str| {
            LinkError::new(
                Status::Busy,
                format!("{what}: no more {noun} (at most {per_flow} each, {per_site} per site)"),
            )
        };
        if r.list.iter().filter(|e| e.flow == flow).count() >= per_flow {
            let pos = r
                .list
                .iter()
                .position(|e| e.flow == flow && e.sub == sub)
                .ok_or_else(|| busy(flow))?;
            let old = r.list.remove(pos);
            old.cancel.send_replace(true);
        }
        if r.list.len() >= per_site {
            let pos = r
                .list
                .iter()
                .position(|e| e.sub == sub)
                .ok_or_else(|| busy("site"))?;
            let old = r.list.remove(pos);
            old.cancel.send_replace(true);
        }
        r.next += 1;
        let id = r.next;
        let (tx, rx) = watch::channel(false);
        r.list.push(Entry {
            id,
            flow: flow.to_owned(),
            sub: sub.to_owned(),
            cancel: tx,
        });
        Ok(Ticket {
            id,
            reg: self.clone(),
            cancel: rx,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;

    fn def() -> FlowDef {
        let n = |kv: &[(&str, Value)]| {
            Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        crate::def::parse(&n(&[
            ("id", Value::from("f")),
            (
                "nodes",
                n(&[
                    (
                        "r",
                        n(&[
                            ("type", Value::from("round")),
                            ("precision", Value::UInt(2)),
                        ]),
                    ),
                    (
                        "t",
                        n(&[
                            ("type", Value::from("timer")),
                            ("period_ms", Value::UInt(100)),
                        ]),
                    ),
                ]),
            ),
        ]))
        .unwrap()
    }

    fn m(v: f64) -> Msg {
        Msg::new(Value::Float(v), Quality::Good, 1)
    }

    fn get<'a>(v: &'a Value, path: &[&str]) -> Option<&'a Value> {
        path.iter().try_fold(v, |v, k| match v {
            Value::Map(m) => m.get(*k),
            _ => None,
        })
    }

    fn pair(v: f64) -> Value {
        Value::Array(vec![Value::Float(v), Value::UInt(0)])
    }

    #[test]
    fn records_and_rows() {
        let p = Probe::new(&def());
        assert!(!p.on());
        // records are kept with no watch open (spec 06 0.2.18); a hold only wakes watches
        p.record(
            "r",
            Some(("in", &Value::Float(1.5).into(), Quality::Good)),
            &[("out".into(), m(1.5))],
            None,
        );
        let (snap, seq) = p.snapshot(None);
        assert_eq!(get(&snap, &["snapshot"]), Some(&Value::Bool(true)));
        assert_eq!(get(&snap, &["nodes", "r", "in", "in"]), Some(&pair(1.5)));
        assert_eq!(get(&snap, &["nodes", "r", "out", "out"]), Some(&pair(1.5)));
        // parameters from the config and their defaults
        assert_eq!(
            get(&snap, &["nodes", "r", "params", "precision"]),
            Some(&Value::UInt(2))
        );
        assert_eq!(
            get(&snap, &["nodes", "t", "params", "period_ms"]),
            Some(&Value::UInt(100))
        );
        assert_eq!(
            get(&snap, &["nodes", "t", "in"]),
            Some(&Value::Map(BTreeMap::new()))
        );
        // the latest value wins; an unchanged one is not a change
        p.record("r", None, &[("out".into(), m(2.0))], None);
        p.record("r", None, &[("out".into(), m(3.0))], None);
        p.record(
            "r",
            Some(("in", &Value::Float(1.5).into(), Quality::Good)),
            &[],
            None,
        );
        let live = BTreeMap::from([("precision".to_owned(), Value::UInt(4))]);
        p.record("r", None, &[], Some(&live));
        let (ch, seq2) = p.changes(seq, None);
        let ch = ch.unwrap();
        assert_eq!(get(&ch, &["snapshot"]), Some(&Value::Bool(false)));
        assert_eq!(get(&ch, &["nodes", "r", "out", "out"]), Some(&pair(3.0)));
        assert_eq!(get(&ch, &["nodes", "r", "in"]), None, "in did not change");
        assert_eq!(
            get(&ch, &["nodes", "r", "params", "precision"]),
            Some(&Value::UInt(4))
        );
        assert_eq!(get(&ch, &["nodes", "t"]), None);
        assert_eq!(p.changes(seq2, None).0, None);
        // a filter leaves the other nodes out
        let only = Only::just(&["t"]);
        assert_eq!(p.changes(seq, Some(&only)).0, None);
        let (snap, _) = p.snapshot(Some(&only));
        assert_eq!(get(&snap, &["nodes", "r"]), None);
        let h = p.hold();
        assert!(p.on());
        drop(h);
        assert!(!p.on());
    }

    /// Rows over a paused clock: snapshot, changes at most `max_hz` (latest wins), a heartbeat
    /// after 10 s, the redeploy row last.
    #[tokio::test(start_paused = true)]
    async fn rows_pace_beat_and_end() {
        let p = Probe::new(&def());
        let (tx, mut rx) = mpsc::unbounded_channel::<Value>();
        let (_cancel_tx, cancel) = watch::channel(false);
        let task = tokio::spawn(run(
            p.clone(),
            None,
            Duration::from_millis(500),
            TTL,
            cancel,
            move |v| {
                let tx = tx.clone();
                async move { tx.send(v).is_ok() }
            },
        ));
        let first = rx.recv().await.unwrap();
        assert_eq!(get(&first, &["snapshot"]), Some(&Value::Bool(true)));
        assert!(p.on(), "the watch holds the probe open");
        let t0 = Instant::now();
        p.record("r", None, &[("out".into(), m(1.0))], None);
        let a = rx.recv().await.unwrap();
        assert_eq!(get(&a, &["nodes", "r", "out", "out"]), Some(&pair(1.0)));
        // three changes inside one period: one row, the latest value
        p.record("r", None, &[("out".into(), m(2.0))], None);
        tokio::time::sleep(Duration::from_millis(100)).await;
        p.record("r", None, &[("out".into(), m(3.0))], None);
        p.record("r", None, &[("out".into(), m(4.0))], None);
        let b = rx.recv().await.unwrap();
        assert!(
            t0.elapsed() >= Duration::from_millis(500),
            "paced: {:?}",
            t0.elapsed()
        );
        assert_eq!(get(&b, &["nodes", "r", "out", "out"]), Some(&pair(4.0)));
        // nothing for 10 s: a heartbeat
        let t1 = Instant::now();
        let hb = rx.recv().await.unwrap();
        assert!(t1.elapsed() >= HEARTBEAT - Duration::from_millis(600));
        assert_eq!(get(&hb, &["nodes"]), Some(&Value::Map(BTreeMap::new())));
        assert_eq!(get(&hb, &["snapshot"]), None);
        // a redeploy ends it with its version
        p.end(End::Redeployed(7));
        let last = task.await.unwrap().unwrap();
        assert_eq!(get(&last, &["redeployed"]), Some(&Value::UInt(7)));
        assert!(!p.on(), "the watch let go of the probe");
    }

    /// ADR 0077 §6: the values of one pass through a chain go in one row, though the second
    /// node sends a little after the first one woke the watch.
    #[tokio::test(start_paused = true)]
    async fn one_pass_of_a_chain_is_one_row() {
        let p = Probe::new(&def());
        let (tx, mut rx) = mpsc::unbounded_channel::<Value>();
        let (_cancel_tx, cancel) = watch::channel(false);
        let task = tokio::spawn(run(
            p.clone(),
            None,
            Duration::from_millis(50),
            TTL,
            cancel,
            move |v| {
                let tx = tx.clone();
                async move { tx.send(v).is_ok() }
            },
        ));
        rx.recv().await.unwrap();
        for pass in [1.0, 2.0] {
            let t0 = Instant::now();
            // the first node of the chain, then the next one 2 ms later
            p.record("t", None, &[("out".into(), m(pass))], None);
            tokio::time::sleep(Duration::from_millis(2)).await;
            p.record("r", None, &[("out".into(), m(pass * 10.0))], None);
            let row = rx.recv().await.unwrap();
            assert!(t0.elapsed() >= SETTLE, "{:?}", t0.elapsed());
            assert_eq!(get(&row, &["nodes", "t", "out", "out"]), Some(&pair(pass)));
            assert_eq!(
                get(&row, &["nodes", "r", "out", "out"]),
                Some(&pair(pass * 10.0)),
                "both values of pass {pass} in one row: {row:?}"
            );
            // and nothing more comes for the pass
            tokio::time::sleep(Duration::from_millis(200)).await;
            assert!(rx.try_recv().is_err());
        }
        p.end(End::Redeployed(2));
        task.await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn ttl_and_cancel_end_a_watch() {
        let p = Probe::new(&def());
        let (cancel_tx, cancel) = watch::channel(false);
        let rows = Arc::new(Mutex::new(0usize));
        let n = rows.clone();
        let send = move |_v: Value| {
            let n = n.clone();
            async move {
                *n.lock().unwrap() += 1;
                true
            }
        };
        let t0 = Instant::now();
        let last = run(
            p.clone(),
            None,
            Duration::from_millis(250),
            TTL,
            cancel.clone(),
            send.clone(),
        )
        .await;
        assert_eq!(last, None);
        assert!(t0.elapsed() >= TTL);
        // a snapshot and a heartbeat every 10 s (the last one may meet the ttl)
        let beats = (TTL.as_secs() / HEARTBEAT.as_secs()) as usize;
        let n = *rows.lock().unwrap();
        assert!(n == beats || n == beats + 1, "{n} rows");
        let task = tokio::spawn(run(
            p.clone(),
            None,
            Duration::from_millis(250),
            TTL,
            cancel,
            send,
        ));
        tokio::time::sleep(Duration::from_secs(1)).await;
        cancel_tx.send_replace(true);
        assert_eq!(task.await.unwrap(), None);
        // a watch of a flow that is removed ends without a row
        let (_c, cancel) = watch::channel(false);
        let task = tokio::spawn(run(
            p.clone(),
            None,
            Duration::from_millis(250),
            TTL,
            cancel,
            |_| async { true },
        ));
        tokio::time::sleep(Duration::from_secs(1)).await;
        p.end(End::Gone);
        assert_eq!(task.await.unwrap(), None);
    }

    /// ADR 0038 §5: a preview's sinks go with the snapshot and with change rows, the latest per
    /// node; a row of sinks alone is a change row.
    #[test]
    fn sinks_in_rows() {
        let p = Probe::new(&def());
        let _h = p.hold();
        let (snap, seq) = p.snapshot(None);
        assert_eq!(get(&snap, &["sinks"]), None, "no sink acted yet");
        p.sink("r", SinkOp::Set, "wy/s/downstream/l/x/~set", Value::UInt(1));
        p.sink("r", SinkOp::Set, "wy/s/downstream/l/x/~set", Value::UInt(2));
        let (ch, seq2) = p.changes(seq, None);
        let ch = ch.expect("a row of sinks alone");
        assert_eq!(get(&ch, &["snapshot"]), Some(&Value::Bool(false)));
        assert_eq!(get(&ch, &["nodes"]), Some(&Value::Map(BTreeMap::new())));
        let Some(Value::Array(sinks)) = get(&ch, &["sinks"]) else {
            panic!("sinks: {ch:?}")
        };
        assert_eq!(sinks.len(), 1, "the latest per node");
        assert_eq!(get(&sinks[0], &["value"]), Some(&Value::UInt(2)));
        assert_eq!(get(&sinks[0], &["op"]), Some(&Value::from("set")));
        assert_eq!(get(&sinks[0], &["node"]), Some(&Value::from("r")));
        assert_eq!(p.changes(seq2, None).0, None);
        // the snapshot holds every sink's latest; `nodes` filters them
        assert!(get(&p.snapshot(None).0, &["sinks"]).is_some());
        let only = Only::just(&["t"]);
        assert_eq!(get(&p.snapshot(Some(&only)).0, &["sinks"]), None);
    }

    /// Spec 06 0.2.18: what was sent before any watch opened, long before, is in its snapshot;
    /// a slot is overwritten in place; a node the flow does not have is not recorded.
    #[test]
    fn values_from_the_start_in_one_slot_per_port() {
        let p = Probe::new(&def());
        p.record("r", None, &[("out".into(), m(1.0))], None);
        p.record("r", None, &[("out".into(), m(2.0))], None);
        p.record("zz", None, &[("out".into(), m(1.0))], None);
        let _h = p.hold();
        let (snap, _) = p.snapshot(None);
        assert_eq!(get(&snap, &["nodes", "r", "out", "out"]), Some(&pair(2.0)));
        assert_eq!(get(&snap, &["nodes", "zz"]), None);
        assert_eq!(p.node("r").unwrap().outs.len(), 1, "one slot per port");
    }

    /// The cost of a record (spec 06 0.2.18, ADR 0038 §6): run by hand in release.
    /// `cargo test -p wyrm-flow --release --lib record_cost -- --ignored --nocapture`
    #[test]
    #[ignore = "a measurement, run by hand"]
    fn record_cost() {
        let p = Probe::new(&def());
        let n = 1_000_000u32;
        let time = |v: &dyn Fn(u32) -> Msg| {
            let t0 = std::time::Instant::now();
            for i in 0..n {
                let out = [("out".into(), v(i))];
                p.record("r", Some(("in", &out[0].1.v, Quality::Good)), &out, None);
            }
            t0.elapsed().as_nanos() as f64 / f64::from(n)
        };
        // the message is built outside the record in a node too: subtract its cost
        let build = |v: &dyn Fn(u32) -> Msg| {
            let t0 = std::time::Instant::now();
            for i in 0..n {
                std::hint::black_box([(crate::nodes::PortName::from("out"), v(i))]);
            }
            t0.elapsed().as_nanos() as f64 / f64::from(n)
        };
        let num = |i: u32| m(f64::from(i));
        let text = |i: u32| Msg::new(Value::Str(format!("value {i}")), Quality::Good, 1);
        println!(
            "record of one input and one output: number {:.0} ns, text {:.0} ns",
            time(&num) - build(&num),
            time(&text) - build(&text)
        );
    }

    #[test]
    fn caps_per_flow_and_site() {
        let w = Arc::new(Watches::default());
        let mut a: Vec<Ticket> = (0..MAX_PER_FLOW)
            .map(|_| w.open("f", "user:a").unwrap())
            .collect();
        assert_eq!(w.count(Some("f")), MAX_PER_FLOW);
        // another caller: busy
        let e = w.open("f", "user:b").err().unwrap();
        assert_eq!(e.status, Status::Busy);
        // the same caller again: its oldest watch ends
        let oldest = a[0].cancelled();
        let _new = w.open("f", "user:a").unwrap();
        assert!(*oldest.borrow(), "the oldest watch was told to end");
        assert_eq!(w.count(Some("f")), MAX_PER_FLOW);
        drop(a.remove(0));
        assert_eq!(
            w.count(Some("f")),
            MAX_PER_FLOW,
            "a dropped evicted ticket frees nothing twice"
        );
        drop(a.pop());
        assert_eq!(w.count(Some("f")), MAX_PER_FLOW - 1);
        // the site: 64 at most
        let mut rest: Vec<Ticket> = Vec::new();
        let mut i = 0;
        while w.count(None) < MAX_PER_SITE {
            rest.push(w.open(&format!("g{}", i / MAX_PER_FLOW), "user:c").unwrap());
            i += 1;
        }
        assert_eq!(w.open("h", "user:b").err().unwrap().status, Status::Busy);
        assert!(
            w.open("h", "user:c").is_ok(),
            "the same caller's oldest watch makes room"
        );
    }

    #[test]
    fn arguments() {
        let d = def();
        assert_eq!(period(None).unwrap(), Duration::from_millis(250));
        assert_eq!(period(Some(20.0)).unwrap(), Duration::from_millis(50));
        assert!(period(Some(21.0)).is_err());
        assert!(period(Some(0.0)).is_err());
        assert_eq!(only(None, &d).unwrap(), None);
        assert_eq!(only(Some(&[]), &d).unwrap(), None);
        let one = only(Some(&["r".to_owned()]), &d).unwrap();
        assert_eq!(one, Some(Only::just(&["r"])));
        assert!(only(Some(&["zz".to_owned()]), &d).is_err());
    }
}
