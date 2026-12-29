//! World `wyrm:driver/framework-driver@0.1.0` (ADR 0086): a driver of the framework. The caller
//! (`links/wasm`) is the framework's side; this is the instance, its imports and its time.
//!
//! # Time
//! An operation of a driver may wait for minutes, so one call has two bounds:
//! - the guest computes at most [`Limits::time`] between two calls of the host: fuel and the
//!   epoch deadline are set again when a host function returns;
//! - the call ends at its [`Op::end`]. From then on, and from [`Signal::cut`] on, each wait
//!   returns at once with `cut`, and the guest has [`Limits::time`] in all to return, whatever it
//!   calls. A pure call (`describe`, `check`, `convert`) is cut from its start: it ends within
//!   [`Limits::time`].
//!
//! # Signals
//! [`Signal`] is the way into a call that runs. `cut` and `asked` name the call by its number, so
//! one that comes late says nothing to the next call.

use super::*;
use std::sync::Condvar;
use wasmtime::StoreContextMut;
use wyrm_link_api::Level;

mod framework_world {
    wasmtime::component::bindgen!({ path: "wit/driver", world: "wyrm:driver/framework-driver" });
}
use framework_world::wyrm::io::poll::Ready;

/// Most bytes that one call may give the host, and the arguments of one import: the longest
/// answer of the world (`wyrm_driver_api::wire::MAX_REPLY`) and its frame.
pub const MAX_ANSWER: usize = (4 << 20) + (64 << 10);
/// Random bytes of one `random.bytes`.
pub const MAX_RANDOM: u32 = 1024;
/// Handles of one `poll.wait`.
const MAX_WAIT_HANDLES: usize = 64;
/// Log lines of one call; the rest are counted.
const MAX_LOGS: u32 = 32;
/// Longest log line, bytes.
const MAX_LOG: usize = 1024;

/// What an instance gets from the broker beside clocks and waits.
pub trait DriverHost: Send + Sync {
    fn log(&self, level: Level, msg: &str);
    /// `false`: the system gave none.
    fn random(&self, out: &mut [u8]) -> bool;
}

#[derive(Default)]
struct Raised {
    cut: u64,
    asked: u64,
    waits: u64,
}

/// Raises `cut` and `asked` for the call that runs, from any thread.
#[derive(Clone, Default)]
pub struct Signal(Arc<(Mutex<Raised>, Condvar)>);

impl Signal {
    fn raise(&self, f: impl FnOnce(&mut Raised)) {
        f(&mut self.lock());
        self.0 .1.notify_all();
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Raised> {
        self.0 .0.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// End every call up to number `seq`.
    pub fn cut(&self, seq: u64) {
        self.raise(|r| r.cut = r.cut.max(seq));
    }

    /// The host has a request: an `idle` up to number `seq` returns.
    pub fn ask(&self, seq: u64) {
        self.raise(|r| r.asked = r.asked.max(seq));
    }

    /// Call number `seq` was asked to return.
    pub fn is_asked(&self, seq: u64) -> bool {
        self.lock().asked >= seq
    }

    /// Calls of `poll.wait` so far.
    pub fn waits(&self) -> u64 {
        self.lock().waits
    }
}

/// One call: its number, which grows from call to call, and when it ends.
#[derive(Debug, Clone, Copy)]
pub struct Op {
    pub seq: u64,
    pub end: Instant,
    /// `asked` ends its waits.
    pub idle: bool,
}

impl Op {
    /// A call that may not wait: `describe`, `check`, `convert`.
    fn pure() -> Self {
        Self {
            seq: 0,
            end: Instant::now(),
            idle: false,
        }
    }
}

/// The driver's part of a store.
pub(crate) struct DriverCtx {
    host: Arc<dyn DriverHost>,
    signal: Signal,
    limits: Limits,
    op: Op,
    /// When the call was first seen to be cut; a pure call is from its start.
    cut_at: Option<Instant>,
    logs: u32,
    start: Instant,
}

impl DriverCtx {
    fn begin(&mut self, op: Op) {
        self.op = op;
        self.cut_at = (op.seq == 0).then(Instant::now);
        self.logs = 0;
    }

    fn is_cut(&self, r: &Raised, now: Instant) -> bool {
        // number 0 is a pure call, cut from its start
        r.cut >= self.op.seq || now >= self.op.end
    }

    /// `poll.wait`: sleep until `timeout`, a flag, or the end of the call.
    fn wait(&mut self, timeout: Duration) -> Ready {
        let mut now = Instant::now();
        let until = now
            .checked_add(timeout)
            .map_or(self.op.end, |t| t.min(self.op.end));
        let mut r = self.signal.lock();
        r.waits += 1;
        loop {
            let cut = self.is_cut(&r, now);
            let asked = self.op.idle && r.asked >= self.op.seq;
            if cut || asked || now >= until {
                return Ready {
                    handles: Vec::new(),
                    asked,
                    cut,
                };
            }
            let left = until.saturating_duration_since(now);
            r = match self.signal.0 .1.wait_timeout(r, left) {
                Ok((r, _)) => r,
                Err(p) => p.into_inner().0,
            };
            now = Instant::now();
        }
    }

    /// The guest goes on: how long it may compute now. `Err` when its time after the end of the
    /// call is over.
    fn go_on(&mut self) -> wasmtime::Result<Duration> {
        let now = Instant::now();
        if !self.is_cut(&self.signal.lock(), now) {
            return Ok(self.limits.time);
        }
        let since = *self.cut_at.get_or_insert(now);
        match self
            .limits
            .time
            .checked_sub(now.saturating_duration_since(since))
        {
            Some(left) => Ok(left),
            None => Err(Trap::Interrupt.into()),
        }
    }
}

/// Run one import: `f` on the driver's part, then fuel and the time it has for the guest.
fn import<R>(
    mut cx: StoreContextMut<'_, Ctx>,
    f: impl FnOnce(&mut DriverCtx) -> wasmtime::Result<R>,
) -> wasmtime::Result<(R,)> {
    let d = cx
        .data_mut()
        .driver
        .as_mut()
        .ok_or_else(|| wasmtime::Error::msg("wyrm:io outside a driver"))?;
    let r = f(d)?;
    let time = d.go_on()?;
    let fuel = d.limits.fuel;
    cx.set_fuel(fuel)?;
    cx.set_epoch_deadline(ticks(time));
    Ok((r,))
}

fn refused(msg: String) -> Vec<u8> {
    // the shape of an error of the world: [status, text]
    let mut e = minicbor::Encoder::new(Vec::new());
    // Writing to a `Vec` does not fail.
    match e
        .array(2)
        .and_then(|e| e.u8(wyrm_core::Status::InvalidParameter.code()))
        .and_then(|e| e.str(&msg))
    {
        Ok(_) | Err(_) => e.into_writer(),
    }
}

/// `wyrm:driver/framework-driver`.
pub struct FrameworkWorld(framework_world::FrameworkDriver);

impl sealed::Sealed for FrameworkWorld {}

impl World for FrameworkWorld {
    type Pre = framework_world::FrameworkDriverPre<Ctx>;
    /// Not `tcp`, `udp` and `serial`, which the world has too: they come with the grants of a
    /// driver (ADR 0086, step 3), and until then a component that needs one does not load.
    const IMPORTS: &'static [Import] = &[
        Import::IoClock,
        Import::IoRandom,
        Import::IoLog,
        Import::IoPoll,
    ];

    fn linker(engine: &Engine) -> wasmtime::Result<Linker<Ctx>> {
        let mut l = Linker::new(engine);
        let mut clock = l.instance(Import::IoClock.name())?;
        clock.func_wrap("monotonic-us", |cx, ()| {
            import(cx, |d| Ok(micros(d.start.elapsed())))
        })?;
        clock.func_wrap("now-us", |cx, ()| {
            import(cx, |_| Ok(wyrm_core::clock::now_us()))
        })?;
        l.instance(Import::IoRandom.name())?
            .func_wrap("bytes", |cx, (n,): (u32,)| {
                import(cx, |d| {
                    if n > MAX_RANDOM {
                        return Ok(Err(refused(format!("random: at most {MAX_RANDOM} bytes"))));
                    }
                    let mut out = vec![0; usize::try_from(n).unwrap_or(0)];
                    Ok(match d.host.random(&mut out) {
                        true => Ok(out),
                        false => Err(refused("random: the system gave none".into())),
                    })
                })
            })?;
        l.instance(Import::IoLog.name())?.func_wrap(
            "write",
            |cx, (level, msg): (u8, String)| {
                import(cx, |d| {
                    d.logs = d.logs.saturating_add(1);
                    if d.logs <= MAX_LOGS {
                        let line = one_line(&msg);
                        d.host.log(Level::from_code(level), &line);
                    }
                    Ok(())
                })
                .map(|_| ())
            },
        )?;
        l.instance(Import::IoPoll.name())?.func_wrap(
            "wait",
            |cx, (handles, ms): (Vec<u32>, u32)| {
                import(cx, |d| {
                    if handles.len() > MAX_WAIT_HANDLES {
                        return Err(wasmtime::Error::msg(format!(
                            "poll.wait: at most {MAX_WAIT_HANDLES} handles"
                        )));
                    }
                    if handles.is_empty() {
                        return Ok(d.wait(Duration::from_millis(ms.into())));
                    }
                    // no handle is open: each has an error for the call that uses it
                    let mut r = d.wait(Duration::ZERO);
                    r.handles = handles;
                    Ok(r)
                })
            },
        )?;
        Ok(l)
    }

    fn pre(linker: &Linker<Ctx>, c: &Component) -> wasmtime::Result<Self::Pre> {
        framework_world::FrameworkDriverPre::new(linker.instantiate_pre(c)?)
    }

    fn instantiate(pre: &Self::Pre, store: &mut Store<Ctx>) -> wasmtime::Result<Self> {
        pre.instantiate(store).map(FrameworkWorld)
    }

    fn init(&self, _: &mut Store<Ctx>, _: &[u8]) -> wasmtime::Result<Result<(), String>> {
        Ok(Err("a driver starts through DriverRunner".into()))
    }
}

pub type FrameworkArtifact = Artifact<FrameworkWorld>;

/// A log line of a component: within [`MAX_LOG`], with no control character.
fn one_line(msg: &str) -> String {
    msg.get(..msg.floor_char_boundary(MAX_LOG))
        .unwrap_or_default()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn micros(d: Duration) -> u64 {
    u64::try_from(d.as_micros()).unwrap_or(u64::MAX)
}

/// The answer of a function of the world: CBOR, an error too.
pub type Answer = Result<Vec<u8>, Vec<u8>>;

/// One instance of a driver component. A call that fails with an [`Error`] was a trap: the
/// instance is gone, and every later call says so. The caller makes another.
pub struct DriverRunner {
    live: Option<(Store<Ctx>, FrameworkWorld)>,
    limits: Limits,
}

impl DriverRunner {
    pub fn new(
        art: &FrameworkArtifact,
        limits: Limits,
        host: Arc<dyn DriverHost>,
        signal: Signal,
    ) -> Result<Self, Error> {
        let ctx = Ctx {
            driver: Some(DriverCtx {
                host,
                signal,
                limits,
                op: Op::pure(),
                cut_at: None,
                logs: 0,
                start: Instant::now(),
            }),
            ..Ctx::new(limits.memory_bytes)
        };
        let mut store = new_store(&art.engine, ctx, MAX_ANSWER);
        arm(&mut store, &limits)?;
        let world = FrameworkWorld::instantiate(&art.pre, &mut store)
            .map_err(|e| classify(&limits, e, store.data()))?;
        Ok(Self {
            live: Some((store, world)),
            limits,
        })
    }

    /// No call trapped yet.
    pub fn is_live(&self) -> bool {
        self.live.is_some()
    }

    /// Linear memory of the instance, bytes.
    pub fn memory_used(&self) -> usize {
        self.live.as_ref().map_or(0, |(s, _)| s.data().memory_used)
    }

    fn call<R>(
        &mut self,
        op: Op,
        f: impl FnOnce(&framework_world::FrameworkDriver, &mut Store<Ctx>) -> wasmtime::Result<R>,
    ) -> Result<R, Error> {
        let Some((store, world)) = self.live.as_mut() else {
            return Err(Error::Trap("no instance".into()));
        };
        if let Some(d) = store.data_mut().driver.as_mut() {
            d.begin(op);
        }
        arm(store, &self.limits)?;
        let r = f(&world.0, store);
        if let Some(d) = store.data().driver.as_ref() {
            if d.logs > MAX_LOGS {
                let more = d.logs - MAX_LOGS;
                d.host
                    .log(Level::Warn, &format!("{more} more log lines of this call"));
            }
        }
        match r {
            Ok(v) => Ok(v),
            Err(e) => {
                let why = classify(&self.limits, e, store.data());
                self.live = None;
                Err(why)
            }
        }
    }

    pub fn describe(&mut self) -> Result<Vec<u8>, Error> {
        self.call(Op::pure(), |w, s| w.call_describe(s))
    }

    pub fn check(&mut self, level: u8, configs: &[u8]) -> Result<Answer, Error> {
        self.call(Op::pure(), |w, s| w.call_check(s, level, configs))
    }

    pub fn convert(&mut self, action: &str, args: &[u8], folder: bool) -> Result<Answer, Error> {
        self.call(Op::pure(), |w, s| w.call_convert(s, action, args, folder))
    }

    pub fn open(&mut self, op: Op, conn: &[u8]) -> Result<Answer, Error> {
        self.call(op, |w, s| w.call_open(s, conn))
    }

    pub fn set_plan(
        &mut self,
        op: Op,
        id: u32,
        dev: &[u8],
        points: &[u8],
    ) -> Result<Result<(), Vec<u8>>, Error> {
        self.call(op, |w, s| w.call_set_plan(s, id, dev, points))
    }

    pub fn drop_plan(&mut self, op: Op, id: u32) -> Result<(), Error> {
        self.call(op, |w, s| w.call_drop_plan(s, id))
    }

    pub fn ping(&mut self, op: Op, dev: &[u8]) -> Result<Answer, Error> {
        self.call(op, |w, s| w.call_ping(s, dev))
    }

    pub fn poll(&mut self, op: Op, plan: u32) -> Result<Answer, Error> {
        self.call(op, |w, s| w.call_poll(s, plan))
    }

    pub fn write(
        &mut self,
        op: Op,
        dev: &[u8],
        id: &str,
        point: &[u8],
        value: &[u8],
    ) -> Result<Answer, Error> {
        self.call(op, |w, s| w.call_write(s, dev, id, point, value))
    }

    pub fn invoke(
        &mut self,
        op: Op,
        target: &[u8],
        action: &str,
        args: &[u8],
    ) -> Result<Answer, Error> {
        self.call(op, |w, s| w.call_invoke(s, target, action, args))
    }

    pub fn idle(&mut self, op: Op, timeout_ms: u32) -> Result<Answer, Error> {
        self.call(Op { idle: true, ..op }, |w, s| w.call_idle(s, timeout_ms))
    }

    pub fn close(&mut self, op: Op) -> Result<(), Error> {
        self.call(op, |w, s| w.call_close(s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Quiet;

    impl DriverHost for Quiet {
        fn log(&self, _: Level, _: &str) {}
        fn random(&self, _: &mut [u8]) -> bool {
            false
        }
    }

    fn ctx(op: Op, signal: &Signal) -> DriverCtx {
        DriverCtx {
            host: Arc::new(Quiet),
            signal: signal.clone(),
            limits: Limits::app(1, 20),
            op,
            cut_at: None,
            logs: 0,
            start: Instant::now(),
        }
    }

    fn op(seq: u64, idle: bool) -> Op {
        Op {
            seq,
            end: Instant::now() + Duration::from_secs(60),
            idle,
        }
    }

    const LONG: Duration = Duration::from_secs(30);

    /// `wyrm:io` is one package: the text is the same in both worlds.
    #[test]
    fn the_worlds_have_one_io() {
        assert_eq!(
            include_str!("../wit/driver/deps/io/io.wit"),
            include_str!("../wit/app4/deps/io/io.wit")
        );
    }

    #[test]
    fn a_flag_names_its_call() {
        let s = Signal::default();
        s.cut(4);
        s.ask(4);
        // of an earlier call
        let r = ctx(op(5, true), &s).wait(Duration::from_millis(1));
        assert!(!r.cut && !r.asked);
        let r = ctx(op(4, true), &s).wait(LONG);
        assert!(r.cut && r.asked);
        // `asked` only during `idle`
        let s = Signal::default();
        s.ask(7);
        let r = ctx(op(7, false), &s).wait(Duration::from_millis(1));
        assert!(!r.cut && !r.asked);
    }

    #[test]
    fn a_cut_wakes_the_wait() {
        let s = Signal::default();
        let t = {
            let s = s.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(30));
                s.cut(1);
            })
        };
        let begun = Instant::now();
        assert!(ctx(op(1, false), &s).wait(LONG).cut);
        assert!(begun.elapsed() < Duration::from_secs(10));
        t.join().unwrap();
    }

    /// Security: a loop of host calls does not outlive its call.
    #[test]
    fn a_guest_that_goes_on_after_its_cut_traps() {
        let s = Signal::default();
        let mut c = ctx(op(1, false), &s);
        assert!(c.go_on().is_ok());
        s.cut(1);
        assert!(c.go_on().is_ok(), "it has its time to return");
        std::thread::sleep(Duration::from_millis(40));
        assert!(c.go_on().is_err());
        // the end of the call is a cut too
        let mut c = ctx(
            Op {
                end: Instant::now(),
                ..op(9, false)
            },
            &s,
        );
        assert!(c.wait(LONG).cut);
        assert!(c.go_on().is_ok());
        std::thread::sleep(Duration::from_millis(40));
        assert!(c.go_on().is_err());
    }

    /// Security: host calls do not give a pure call, or one that is cut, new time.
    #[test]
    fn the_time_of_a_cut_call_only_shrinks() {
        let s = Signal::default();
        let full = Limits::app(1, 20).time;
        assert_eq!(ctx(op(1, false), &s).go_on().unwrap(), full);
        let mut c = ctx(op(1, false), &s);
        c.begin(Op::pure());
        std::thread::sleep(Duration::from_millis(8));
        let left = c.go_on().unwrap();
        assert!(left <= full - Duration::from_millis(8), "{left:?}");
        std::thread::sleep(Duration::from_millis(15));
        assert!(c.go_on().is_err());
    }

    #[test]
    fn a_log_line_is_one_bounded_line() {
        assert_eq!(one_line("a\nb\u{1b}[0m"), "a b [0m");
        assert!(one_line(&"\u{457}".repeat(MAX_LOG)).len() <= MAX_LOG);
    }
}
