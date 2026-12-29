//! The instance of one connection. It runs on an OS thread of its own ([`Worker`]), because a
//! call of a component blocks; the framework's owner task has its [`HostPort`] and waits for one
//! call at a time.
//!
//! A caller that stops waiting (the bound of the framework, a stop, an edit) drops the future of
//! its call: that cuts the call, and the next one waits in the queue until it has returned. An
//! `idle` is not cut but asked to return.
//!
//! The thread keeps its instance for [`LINGER`] after a connection is closed, so a reconnect
//! costs no new one. An instance that trapped is made again by the next `open`.

use super::env::{trap, Env};
use super::shim::{ACTION_CAP, CAP};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};
use tokio::sync::oneshot;
use wyrm_core::{Status, Value};
use wyrm_driver_api::wire::{self, Answer, Done, Readings, Reply};
use wyrm_link_sdk::driver::{DriverError, Outcome, PointId, Reading};
use wyrm_link_sdk::{LinkError, Result};
use wyrm_wasm_host::{DriverRunner, Error, Op, Signal};

/// How long a closed connection keeps its instance: longer than the longest backoff of the
/// framework (72 s).
pub const LINGER: Duration = Duration::from_secs(90);
/// One `idle`: then the component is called again.
const IDLE: Duration = Duration::from_secs(60);
/// An `idle` that returned sooner with nothing does not run again at once.
const BUSY_IDLE: Duration = Duration::from_millis(50);

type Bytes = Arc<[u8]>;
type DriverResult<T> = std::result::Result<T, DriverError>;

/// A poll plan of the framework: the points of one group of a device.
pub struct Plan(Arc<PlanData>);

struct PlanData {
    id: u32,
    ids: Vec<PointId>,
    dev: Bytes,
    /// CBOR of the [`wire::PlanPoint`]s.
    points: Vec<u8>,
}

impl Plan {
    pub fn new(id: u32, dev: Bytes, points: Vec<(&str, Bytes)>) -> Self {
        let mut e = minicbor::Encoder::new(Vec::new());
        // Writing to a `Vec` does not fail; were it to, the component refuses the plan.
        for (i, (id, config)) in points.iter().enumerate() {
            let head = match i {
                0 => e.array(points.len() as u64).map(|_| ()),
                _ => Ok(()),
            };
            let item = head.and_then(|()| e.array(2)?.str(id).map(|_| ()));
            if item.is_ok() {
                e.writer_mut().extend_from_slice(config);
            }
        }
        if points.is_empty() {
            e.writer_mut().push(EMPTY_ARRAY);
        }
        Self(Arc::new(PlanData {
            id,
            ids: points.iter().map(|(id, _)| (*id).to_owned()).collect(),
            dev,
            points: e.into_writer(),
        }))
    }
}

/// CBOR of `[]`.
const EMPTY_ARRAY: u8 = 0x80;

impl PlanData {
    /// The readings of points of this plan. A component that names another point is not heard:
    /// it would publish under a key that is not its own.
    fn own(&self, all: Vec<Reading>) -> Vec<Reading> {
        let mut own: Option<std::collections::HashSet<&str>> = None;
        let n = all.len();
        let kept: Vec<Reading> = all
            .into_iter()
            .enumerate()
            .filter(|(i, r)| {
                // the order of the plan is the usual one
                self.ids.get(*i).is_some_and(|id| *id == r.point)
                    || matches!(r.value, Err(DriverError::Transport(_)))
                    || own
                        .get_or_insert_with(|| self.ids.iter().map(String::as_str).collect())
                        .contains(r.point.as_str())
            })
            .map(|(_, r)| r)
            .collect();
        if kept.len() < n {
            tracing::debug!("{} readings of points not asked for", n - kept.len());
        }
        kept
    }
}

// ---------- the thread ----------

/// What the thread of a connection has.
struct Inst {
    env: Arc<Env>,
    signal: Signal,
    runner: Option<DriverRunner>,
    /// The plans the instance has, dropped there when the framework has dropped them.
    plans: HashMap<u32, Weak<PlanData>>,
}

impl Inst {
    /// The live instance.
    fn runner(&mut self) -> std::result::Result<&mut DriverRunner, Error> {
        self.runner
            .as_mut()
            .filter(|r| r.is_live())
            .ok_or_else(|| Error::Trap("not open".into()))
    }

    /// The live instance, or a new one.
    fn fresh(&mut self) -> std::result::Result<&mut DriverRunner, Error> {
        self.plans.clear();
        if !self.runner.as_ref().is_some_and(DriverRunner::is_live) {
            // the old one goes first: two never use memory at a time
            self.runner = None;
            self.runner = Some(self.env.instance(self.signal.clone())?);
        }
        self.runner()
    }

    /// `plan` is in the instance, and no plan that the framework has dropped.
    fn plan(&mut self, op: Op, plan: &Arc<PlanData>) -> DriverResult<()> {
        let dead: Vec<u32> = self
            .plans
            .iter()
            .filter(|(_, p)| p.strong_count() == 0)
            .map(|(id, _)| *id)
            .collect();
        for id in dead {
            self.plans.remove(&id);
            self.runner()
                .and_then(|r| r.drop_plan(op, id))
                .map_err(trapped)?;
        }
        if self.plans.contains_key(&plan.id) {
            return Ok(());
        }
        self.runner()
            .and_then(|r| r.set_plan(op, plan.id, &plan.dev, &plan.points))
            .map_err(trapped)?
            .map_err(|e| DriverError::Transport(format!("plan: {}", wire::fault(&e))))?;
        self.plans.insert(plan.id, Arc::downgrade(plan));
        Ok(())
    }
}

fn trapped(e: Error) -> DriverError {
    DriverError::Transport(trap(&e))
}

enum Msg {
    Job(Box<dyn FnOnce(&mut Inst) + Send>),
    /// The connection of call number `.0` is closed.
    Close(u64),
}

/// The thread of one connection. It ends when its connection's config is gone, or [`LINGER`]
/// after the last close.
pub struct Worker {
    tx: Sender<Msg>,
    signal: Signal,
    seq: AtomicU64,
    ended: Arc<AtomicBool>,
}

/// Marks the end of the thread on every way out.
struct Ended(Arc<AtomicBool>);

impl Drop for Ended {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

impl Worker {
    pub fn start(env: Arc<Env>) -> DriverResult<Arc<Self>> {
        let (tx, rx) = channel();
        let signal = Signal::default();
        let ended = Arc::new(AtomicBool::new(false));
        let mut inst = Inst {
            env,
            signal: signal.clone(),
            runner: None,
            plans: HashMap::new(),
        };
        let mark = Ended(ended.clone());
        std::thread::Builder::new()
            .name("wyrm-wasm-driver".into())
            .spawn(move || {
                let _mark = mark;
                work(&mut inst, &rx);
            })
            .map_err(|e| DriverError::Transport(format!("thread: {e}")))?;
        Ok(Arc::new(Self {
            tx,
            signal,
            seq: AtomicU64::new(0),
            ended,
        }))
    }

    pub fn is_alive(&self) -> bool {
        !self.ended.load(Ordering::Acquire)
    }

    fn next(&self) -> u64 {
        self.seq.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Run `f` on the thread. `None`: the thread is gone. Dropped, it gives `f` the flag `flag`,
    /// and an `f` that has not begun does not run.
    async fn call<T: Send + 'static>(
        &self,
        cap: Duration,
        flag: Flag,
        f: impl FnOnce(&mut Inst, Op) -> T + Send + 'static,
    ) -> Option<T> {
        let seq = self.next();
        let (tx, rx) = oneshot::channel();
        let job = move |inst: &mut Inst| {
            if tx.is_closed() {
                return;
            }
            let op = Op {
                seq,
                end: Instant::now() + cap,
                idle: flag == Flag::Ask,
            };
            // The caller may have left: what its call did is in the instance.
            drop(tx.send(f(inst, op)));
        };
        self.tx.send(Msg::Job(Box::new(job))).ok()?;
        let mut leave = Leave {
            signal: &self.signal,
            seq,
            flag: Some(flag),
        };
        let r = rx.await.ok();
        leave.flag = None;
        r
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Flag {
    Cut,
    Ask,
}

/// Tells the call that its caller left.
struct Leave<'a> {
    signal: &'a Signal,
    seq: u64,
    flag: Option<Flag>,
}

impl Drop for Leave<'_> {
    fn drop(&mut self) {
        match self.flag {
            Some(Flag::Cut) => self.signal.cut(self.seq),
            Some(Flag::Ask) => self.signal.ask(self.seq),
            None => {}
        }
    }
}

fn work(inst: &mut Inst, rx: &Receiver<Msg>) {
    let mut linger: Option<Instant> = None;
    loop {
        let msg = match linger {
            Some(until) => match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(m) => m,
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return,
            },
            None => match rx.recv() {
                Ok(m) => m,
                Err(_) => return,
            },
        };
        match msg {
            Msg::Job(f) => {
                linger = None;
                f(inst);
            }
            Msg::Close(seq) => {
                linger = Some(Instant::now() + LINGER);
                let op = Op {
                    seq,
                    end: Instant::now(),
                    idle: false,
                };
                if let Some(r) = inst.runner.as_mut().filter(|r| r.is_live()) {
                    if let Err(e) = r.close(op) {
                        tracing::debug!("close: {}", trap(&e));
                    }
                }
            }
        }
    }
}

// ---------- the connection ----------

/// What a call leaves for the framework to take, from the thread.
#[derive(Default)]
struct Left {
    came: VecDeque<wire::Came>,
    failed: Option<DriverError>,
}

/// The open connection as the framework holds it.
pub struct HostPort {
    worker: Arc<Worker>,
    listens: bool,
    /// The driver has tasks that run only during a call.
    tasks: Arc<AtomicBool>,
    left: Arc<Mutex<Left>>,
    outcomes: Arc<Mutex<Vec<Outcome>>>,
    pub note: Option<String>,
}

impl Drop for HostPort {
    /// Closed without waiting: what runs is cut, then the instance closes its transport.
    fn drop(&mut self) {
        self.worker
            .signal
            .cut(self.worker.seq.load(Ordering::Relaxed));
        let seq = self.worker.next();
        if self.worker.tx.send(Msg::Close(seq)).is_err() {
            tracing::debug!("the thread of the connection had ended");
        }
    }
}

/// What a call fills in for the port, on the thread: so a call whose caller left is counted too.
#[derive(Clone)]
struct Told {
    tasks: Arc<AtomicBool>,
    outcomes: Arc<Mutex<Vec<Outcome>>>,
    names: &'static [&'static str],
}

impl Told {
    /// The answer of a call: `Err` when the component trapped, or did not take the call.
    fn read<T>(
        &self,
        what: &str,
        r: std::result::Result<wyrm_wasm_host::Answer, Error>,
    ) -> DriverResult<Reply<T>>
    where
        T: for<'b> minicbor::Decode<'b, ()>,
    {
        let bytes = r
            .map_err(trapped)?
            .map_err(|e| DriverError::Transport(format!("{what}: {}", wire::fault(&e))))?;
        let reply: Reply<T> = wire::decode(what, &bytes, wire::MAX_REPLY)
            .map_err(|e| DriverError::Transport(e.message))?;
        self.tasks.store(reply.tasks, Ordering::Release);
        let mut out = self.outcomes.lock().unwrap_or_else(|p| p.into_inner());
        // bounded in all: the framework of a driver without diagnostics takes none
        let room = wire::MAX_OUTCOMES.saturating_sub(out.len());
        let cut = reply.cut.then_some(Outcome::Timeout);
        let new = reply.outcomes.iter().filter_map(|o| o.read(self.names));
        out.extend(cut.into_iter().chain(new).take(room));
        Ok(reply)
    }
}

/// A text of a component on one line.
fn line(s: String) -> String {
    wire::cut(s, wire::MAX_TEXT)
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn gone() -> DriverError {
    DriverError::Transport("component stopped".into())
}

impl HostPort {
    pub async fn open(worker: Arc<Worker>, conn: Bytes, listens: bool) -> DriverResult<Self> {
        let tasks = Arc::new(AtomicBool::new(false));
        let outcomes: Arc<Mutex<Vec<Outcome>>> = Arc::default();
        let (t, o) = (tasks.clone(), outcomes.clone());
        let opened = worker
            .call(CAP, Flag::Cut, move |i, op| {
                let told = Told {
                    tasks: t,
                    outcomes: o,
                    names: i.env.table.diag_extra,
                };
                let r = i.fresh().and_then(|r| r.open(op, &conn));
                told.read::<Done>("open", r)
            })
            .await;
        // From here on the port closes what was opened, whatever it answered.
        let mut port = Self {
            worker,
            listens,
            tasks,
            left: Arc::default(),
            outcomes,
            note: None,
        };
        let reply = opened.ok_or_else(gone)??;
        reply.result.0?;
        port.note = reply.note.map(line);
        Ok(port)
    }

    /// One call of the open instance; `what` names it in an error.
    async fn call<T>(
        &self,
        what: &'static str,
        cap: Duration,
        f: impl FnOnce(
                &mut Inst,
                Op,
            ) -> DriverResult<std::result::Result<wyrm_wasm_host::Answer, Error>>
            + Send
            + 'static,
    ) -> DriverResult<Reply<T>>
    where
        T: for<'b> minicbor::Decode<'b, ()> + Send + 'static,
    {
        let (tasks, outcomes) = (self.tasks.clone(), self.outcomes.clone());
        self.worker
            .call(cap, Flag::Cut, move |i, op| {
                let told = Told {
                    tasks,
                    outcomes,
                    names: i.env.table.diag_extra,
                };
                let r = f(i, op)?;
                told.read(what, r)
            })
            .await
            .ok_or_else(gone)?
    }

    pub async fn ping(&mut self, dev: Bytes) -> DriverResult<()> {
        self.call::<Done>("ping", CAP, move |i, op| {
            Ok(i.runner().and_then(|r| r.ping(op, &dev)))
        })
        .await?
        .result
        .0
    }

    pub async fn poll(&mut self, plan: &Plan) -> Vec<Reading> {
        let p = plan.0.clone();
        let q = p.clone();
        let r = self
            .call::<Readings>("poll", CAP, move |i, op| {
                i.plan(op, &p)?;
                Ok(i.runner().and_then(|r| r.poll(op, p.id)))
            })
            .await;
        let first = || q.ids.first().cloned().unwrap_or_default();
        match r {
            Ok(r) if r.cut => vec![Reading::untimed(
                first(),
                Err(DriverError::Device("poll timed out".into())),
            )],
            Ok(r) => q.own(r.result.0),
            Err(e) => vec![Reading::untimed(first(), Err(e))],
        }
    }

    pub async fn write(
        &mut self,
        dev: Bytes,
        id: &str,
        point: Bytes,
        value: Vec<u8>,
    ) -> DriverResult<()> {
        let id = id.to_owned();
        let r = self
            .call::<Done>("write", CAP, move |i, op| {
                Ok(i.runner()
                    .and_then(|r| r.write(op, &dev, &id, &point, &value)))
            })
            .await?;
        match r.cut {
            true => Err(DriverError::Device("write timed out".into())),
            false => r.result.0,
        }
    }

    pub async fn invoke(&mut self, target: Vec<u8>, action: &str, args: Vec<u8>) -> Result<Value> {
        let name = action.to_owned();
        let r = self
            .call::<Answer>("invoke", ACTION_CAP, move |i, op| {
                Ok(i.runner().and_then(|r| r.invoke(op, &target, &name, &args)))
            })
            .await
            .map_err(|e| LinkError::new(Status::Disconnected, e.to_string()))?;
        match r.cut {
            true => Err(LinkError::timeout(format!("action {action} timed out"))),
            false => r.result.0.map_err(Into::into),
        }
    }

    pub fn has_tasks(&self) -> bool {
        self.tasks.load(Ordering::Acquire)
    }

    pub fn take_outcomes(&mut self) -> Vec<Outcome> {
        std::mem::take(&mut *self.outcomes.lock().unwrap_or_else(|p| p.into_inner()))
    }

    /// The next device that comes. While it waits, the tasks of the driver run. It is dropped
    /// for every request of the owner, so what the component told is kept in [`Left`].
    pub async fn arrival(&mut self) -> DriverResult<wire::Came> {
        loop {
            {
                let mut left = self.left.lock().unwrap_or_else(|p| p.into_inner());
                if let Some(c) = left.came.pop_front() {
                    return Ok(c);
                }
                if let Some(e) = left.failed.take() {
                    return Err(e);
                }
            }
            if !self.listens && !self.has_tasks() {
                return std::future::pending().await;
            }
            let begun = Instant::now();
            let told = Told {
                tasks: self.tasks.clone(),
                outcomes: self.outcomes.clone(),
                names: &[],
            };
            let left = self.left.clone();
            self.worker
                .call(IDLE + CAP, Flag::Ask, move |i, op| {
                    let ms = u32::try_from(IDLE.as_millis()).unwrap_or(u32::MAX);
                    let r = i.runner().and_then(|r| r.idle(op, ms));
                    let told = Told {
                        names: i.env.table.diag_extra,
                        ..told
                    };
                    let mut left = left.lock().unwrap_or_else(|p| p.into_inner());
                    match told.read::<Done>("idle", r) {
                        Ok(r) => {
                            left.came.extend(r.came.into_iter().take(wire::MAX_CAME));
                            left.failed = r.result.0.err();
                        }
                        Err(e) => left.failed = Some(e),
                    }
                })
                .await
                .ok_or_else(gone)?;
            let nothing = {
                let left = self.left.lock().unwrap_or_else(|p| p.into_inner());
                left.came.is_empty() && left.failed.is_none()
            };
            if nothing && begun.elapsed() < BUSY_IDLE {
                tokio::time::sleep(BUSY_IDLE).await;
            }
        }
    }
}
