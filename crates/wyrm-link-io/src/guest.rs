//! The executor inside a component: one thread, one call of the host at a time.
//!
//! A call of the host ([`run`]) drives one future, the main one, and with it every task that the
//! driver spawned. When nothing can go on, the thread waits in the host ([`System::wait`]) until
//! the next timer, or until the host cuts the call. Between two calls nothing runs: the host asks
//! for [`run`] with a future that never ends (`idle`) while there are tasks ([`tasks`]).
//!
//! Futures hold ids and no wakers of their own, so they are `Send` as a driver's must be.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::future::Future;
use std::pin::{pin, Pin};
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll, Wake, Waker};
use std::time::Duration;

/// What the executor asks of the host.
pub trait System: Sync {
    /// Microseconds from an unspecified start; never goes back.
    fn monotonic_us(&self) -> u64;
    /// Wait at most `timeout_ms`, less when a flag comes up or something came for one of
    /// `handles`: those are put in `ready`.
    fn wait(&self, handles: &[u32], timeout_ms: u32, ready: &mut Vec<u32>) -> Flags;
    /// Fill `buf` with random bytes.
    fn random(&self, buf: &mut [u8]) -> std::io::Result<()>;
}

/// The flags of a wait (`wyrm:io/poll` `ready`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Flags {
    /// The host has a request for this instance.
    pub asked: bool,
    /// The host cancelled this call.
    pub cut: bool,
}

/// Why [`run`] ended before its future did. The future is dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The host cancelled the call.
    Cut,
    /// The bound of the call passed.
    Late,
    /// The host has a request ([`Until::asked`] only).
    Asked,
}

/// What ends a [`run`] beside its future.
#[derive(Debug, Clone, Copy)]
pub struct Until {
    pub limit: Duration,
    /// Return when the host has a request.
    pub asked: bool,
}

/// Rounds without a wait after which the host is asked anyway: a future that wakes itself all the
/// time must see that its call was cut.
const ROUNDS: u32 = 64;

/// The id of the main future; tasks count from 1.
const MAIN: u64 = 0;

type Task = Pin<Box<dyn Future<Output = ()> + Send>>;

#[derive(Default)]
struct Rt {
    next: u64,
    /// `None` while the task is being polled.
    tasks: BTreeMap<u64, Option<Task>>,
    timers: BTreeMap<(u64, u64), Waker>,
    /// Who waits for a handle of the host: one reader each.
    readers: BTreeMap<u32, Waker>,
}

type Woken = Arc<Mutex<Vec<u64>>>;

thread_local! {
    static SYSTEM: Cell<Option<&'static dyn System>> = const { Cell::new(None) };
    static RT: RefCell<Rt> = RefCell::default();
    static WOKEN: Woken = Woken::default();
}

/// The host of this instance, set once before anything else runs.
pub fn install(system: &'static dyn System) {
    SYSTEM.set(Some(system));
}

/// Fill `buf` with random bytes of the host, or fail.
pub fn random(buf: &mut [u8]) -> std::io::Result<()> {
    match SYSTEM.get() {
        Some(s) => s.random(buf),
        None => Err(std::io::ErrorKind::Unsupported.into()),
    }
}

/// `waker` is woken when something came for `handle`, once. One reader waits for a handle: the
/// last one that asked.
pub(crate) fn watch(handle: u32, waker: &Waker) {
    let _old = RT.with_borrow_mut(|rt| rt.readers.insert(handle, waker.clone()));
}

pub(crate) fn unwatch(handle: u32) {
    let _waker = RT.with_borrow_mut(|rt| rt.readers.remove(&handle));
}

/// Milliseconds until the next timer, at most `most`.
pub(crate) fn until_next(most: u32) -> u32 {
    let next = RT.with_borrow(|rt| rt.timers.keys().next().map(|(at, _)| *at));
    next.map_or(most, |at| {
        let ms = at.saturating_sub(monotonic_us()).div_ceil(1000);
        u32::try_from(ms).unwrap_or(most).min(most)
    })
}

/// Twice around: the timer of a `timeout` around the caller is set after its second poll. Before a
/// call that holds the instance until [`until_next`].
pub(crate) async fn timers_are_set() {
    let mut left = 2;
    std::future::poll_fn(|cx| {
        if left == 0 {
            return Poll::Ready(());
        }
        left -= 1;
        cx.waker().wake_by_ref();
        Poll::Pending
    })
    .await;
}

/// Tasks that have not ended.
pub fn tasks() -> usize {
    RT.with_borrow(|rt| rt.tasks.len())
}

fn monotonic_us() -> u64 {
    SYSTEM.get().map_or(0, System::monotonic_us)
}

fn us(d: Duration) -> u64 {
    u64::try_from(d.as_micros()).unwrap_or(u64::MAX)
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

struct Wakes {
    id: u64,
    woken: Woken,
}

impl Wake for Wakes {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        let mut w = lock(&self.woken);
        if !w.contains(&self.id) {
            w.push(self.id);
        }
    }
}

fn waker(id: u64) -> Waker {
    Waker::from(Arc::new(Wakes {
        id,
        woken: WOKEN.with(Clone::clone),
    }))
}

fn take_woken() -> Vec<u64> {
    WOKEN.with(|w| std::mem::take(&mut *lock(w)))
}

fn wake(id: u64) {
    waker(id).wake();
}

fn poll_task(id: u64) {
    let taken = RT.with_borrow_mut(|rt| rt.tasks.get_mut(&id).and_then(Option::take));
    let Some(mut task) = taken else {
        return;
    };
    let ended = task
        .as_mut()
        .poll(&mut Context::from_waker(&waker(id)))
        .is_ready();
    // The task may have aborted itself: then its entry is gone. It is dropped with no borrow held.
    let _over = RT.with_borrow_mut(|rt| {
        if ended {
            rt.tasks.remove(&id);
            return Some(task);
        }
        match rt.tasks.get_mut(&id) {
            Some(slot) => {
                *slot = Some(task);
                None
            }
            None => Some(task),
        }
    });
}

/// Wake the timers due at `now`.
fn fire(now: u64) {
    let due = RT.with_borrow_mut(|rt| {
        let later = rt.timers.split_off(&(now.saturating_add(1), 0));
        std::mem::replace(&mut rt.timers, later)
    });
    for w in due.into_values() {
        w.wake();
    }
}

/// Wake the readers of `ready`.
fn came(ready: &[u32]) {
    let who: Vec<Waker> =
        RT.with_borrow_mut(|rt| ready.iter().filter_map(|h| rt.readers.remove(h)).collect());
    who.into_iter().for_each(Waker::wake);
}

/// Drive `f`, and the tasks beside it, until it ends or `until` says so. It takes no time from the
/// host when `f` is ready at once.
pub fn run<F: Future>(f: F, until: Until) -> Result<F::Output, End> {
    let Some(system) = SYSTEM.get() else {
        return Err(End::Cut);
    };
    let mut f = pin!(f);
    let main = waker(MAIN);
    let mut cx = Context::from_waker(&main);
    if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
        return Ok(v);
    }
    let end = system.monotonic_us().saturating_add(us(until.limit));
    let mut rounds = 0;
    let (mut handles, mut ready) = (Vec::new(), Vec::new());
    loop {
        let woken = take_woken();
        let busy = !woken.is_empty();
        for id in woken {
            if id != MAIN {
                poll_task(id);
            } else if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
                return Ok(v);
            }
        }
        rounds += 1;
        if busy && rounds < ROUNDS {
            continue;
        }
        rounds = 0;
        handles.clear();
        let next = RT.with_borrow(|rt| {
            handles.extend(rt.readers.keys().copied());
            rt.timers.keys().next().map(|(at, _)| *at)
        });
        let wait = if busy {
            0
        } else {
            let at = next.map_or(end, |n| n.min(end));
            at.saturating_sub(system.monotonic_us()).div_ceil(1000)
        };
        ready.clear();
        let wait = u32::try_from(wait).unwrap_or(u32::MAX);
        let flags = system.wait(&handles, wait, &mut ready);
        if flags.cut {
            return Err(End::Cut);
        }
        let now = system.monotonic_us();
        fire(now);
        came(&ready);
        if flags.asked && until.asked {
            return Err(End::Asked);
        }
        if now >= end {
            return Err(End::Late);
        }
    }
}

/// A moment of the monotonic clock, as `tokio::time::Instant`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Instant(u64);

impl Instant {
    pub fn now() -> Self {
        Self(monotonic_us())
    }

    pub fn elapsed(&self) -> Duration {
        Self::now().duration_since(*self)
    }

    /// Zero when `earlier` is later.
    pub fn duration_since(&self, earlier: Self) -> Duration {
        Duration::from_micros(self.0.saturating_sub(earlier.0))
    }

    pub fn saturating_duration_since(&self, earlier: Self) -> Duration {
        self.duration_since(earlier)
    }

    pub fn checked_duration_since(&self, earlier: Self) -> Option<Duration> {
        self.0.checked_sub(earlier.0).map(Duration::from_micros)
    }

    pub fn checked_add(&self, d: Duration) -> Option<Self> {
        self.0
            .checked_add(u64::try_from(d.as_micros()).ok()?)
            .map(Self)
    }

    pub fn checked_sub(&self, d: Duration) -> Option<Self> {
        self.0
            .checked_sub(u64::try_from(d.as_micros()).ok()?)
            .map(Self)
    }
}

impl std::ops::Add<Duration> for Instant {
    type Output = Self;
    fn add(self, d: Duration) -> Self {
        Self(self.0.saturating_add(us(d)))
    }
}

impl std::ops::AddAssign<Duration> for Instant {
    fn add_assign(&mut self, d: Duration) {
        *self = *self + d;
    }
}

impl std::ops::Sub<Duration> for Instant {
    type Output = Self;
    fn sub(self, d: Duration) -> Self {
        Self(self.0.saturating_sub(us(d)))
    }
}

impl std::ops::Sub for Instant {
    type Output = Duration;
    fn sub(self, earlier: Self) -> Duration {
        self.duration_since(earlier)
    }
}

/// Ends at its moment ([`sleep`], [`sleep_until`]).
#[derive(Debug)]
#[must_use = "a sleep does nothing until it is awaited"]
pub struct Sleep {
    at: u64,
    /// Its timer, while it waits.
    timer: Option<u64>,
}

pub fn sleep(d: Duration) -> Sleep {
    sleep_until(Instant::now() + d)
}

pub fn sleep_until(at: Instant) -> Sleep {
    Sleep {
        at: at.0,
        timer: None,
    }
}

impl Sleep {
    pub fn deadline(&self) -> Instant {
        Instant(self.at)
    }

    pub fn reset(self: Pin<&mut Self>, at: Instant) {
        let this = self.get_mut();
        this.forget();
        this.at = at.0;
    }

    fn forget(&mut self) {
        if let Some(id) = self.timer.take() {
            let _waker = RT.with_borrow_mut(|rt| rt.timers.remove(&(self.at, id)));
        }
    }
}

impl Future for Sleep {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if monotonic_us() >= self.at {
            self.forget();
            return Poll::Ready(());
        }
        let at = self.at;
        let known = self.timer;
        let id = RT.with_borrow_mut(|rt| {
            let id = known.unwrap_or_else(|| {
                rt.next += 1;
                rt.next
            });
            rt.timers.insert((at, id), cx.waker().clone());
            id
        });
        self.timer = Some(id);
        Poll::Pending
    }
}

impl Drop for Sleep {
    fn drop(&mut self) {
        self.forget();
    }
}

/// A [`timeout`] passed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Elapsed(());

impl std::fmt::Display for Elapsed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("deadline has elapsed")
    }
}

impl std::error::Error for Elapsed {}

/// `f`, for at most `d`. The clock is read only when `f` is not ready at once.
pub async fn timeout<F: Future>(d: Duration, f: F) -> Result<F::Output, Elapsed> {
    let mut f = pin!(f);
    let first = std::future::poll_fn(|cx| Poll::Ready(f.as_mut().poll(cx))).await;
    if let Poll::Ready(v) = first {
        return Ok(v);
    }
    until(sleep(d), f).await
}

/// `f`, until `at` at the latest. The clock is read only when `f` is not ready at once.
pub async fn timeout_at<F: Future>(at: Instant, f: F) -> Result<F::Output, Elapsed> {
    let mut f = pin!(f);
    let first = std::future::poll_fn(|cx| Poll::Ready(f.as_mut().poll(cx))).await;
    if let Poll::Ready(v) = first {
        return Ok(v);
    }
    until(sleep_until(at), f).await
}

async fn until<F: Future>(end: Sleep, mut f: Pin<&mut F>) -> Result<F::Output, Elapsed> {
    let mut end = pin!(end);
    std::future::poll_fn(|cx| match f.as_mut().poll(cx) {
        Poll::Ready(v) => Poll::Ready(Ok(v)),
        Poll::Pending => end.as_mut().poll(cx).map(|()| Err(Elapsed(()))),
    })
    .await
}

struct Joined<T> {
    out: Option<T>,
    over: bool,
    waiter: Option<Waker>,
}

/// Marks the task over when its future is dropped, ended or not.
struct Over<T>(Arc<Mutex<Joined<T>>>);

impl<T> Drop for Over<T> {
    fn drop(&mut self) {
        let waiter = {
            let mut j = lock(&self.0);
            j.over = true;
            j.waiter.take()
        };
        if let Some(w) = waiter {
            w.wake();
        }
    }
}

/// A spawned task, as `tokio::task::JoinHandle`: dropping it leaves the task running.
pub struct JoinHandle<T> {
    id: u64,
    joined: Arc<Mutex<Joined<T>>>,
}

/// The task was aborted. A panic is not told here: it ends the instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JoinError(());

impl JoinError {
    pub fn is_cancelled(&self) -> bool {
        true
    }
}

impl std::fmt::Display for JoinError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("task was cancelled")
    }
}

impl std::error::Error for JoinError {}

impl<T> JoinHandle<T> {
    pub fn abort(&self) {
        // dropped with no borrow held: the future may hold sleeps and other handles
        let _task = RT.with_borrow_mut(|rt| rt.tasks.remove(&self.id));
    }

    pub fn is_finished(&self) -> bool {
        lock(&self.joined).over
    }
}

impl<T> Future for JoinHandle<T> {
    type Output = Result<T, JoinError>;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut j = lock(&self.joined);
        if let Some(v) = j.out.take() {
            return Poll::Ready(Ok(v));
        }
        if j.over {
            return Poll::Ready(Err(JoinError(())));
        }
        j.waiter = Some(cx.waker().clone());
        Poll::Pending
    }
}

/// Run `f` beside the caller, while the host is in a call of this instance.
pub fn spawn<F>(f: F) -> JoinHandle<F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    let joined = Arc::new(Mutex::new(Joined {
        out: None,
        over: false,
        waiter: None,
    }));
    let over = Over(joined.clone());
    let task = Box::pin(async move {
        let out = f.await;
        lock(&over.0).out = Some(out);
    });
    let id = RT.with_borrow_mut(|rt| {
        rt.next += 1;
        rt.tasks.insert(rt.next, Some(task));
        rt.next
    });
    wake(id);
    JoinHandle { id, joined }
}

#[cfg(test)]
mod tests {
    use super::*;

    thread_local! {
        static NOW: Cell<u64> = const { Cell::new(0) };
        static WAITS: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
        /// After so many waits a flag comes up.
        static FLAG: Cell<Option<(usize, Flags)>> = const { Cell::new(None) };
    }

    /// A clock that a wait moves.
    struct Fake;

    impl System for Fake {
        fn monotonic_us(&self) -> u64 {
            NOW.get()
        }
        fn random(&self, buf: &mut [u8]) -> std::io::Result<()> {
            buf.fill(7);
            Ok(())
        }
        fn wait(&self, _handles: &[u32], timeout_ms: u32, _ready: &mut Vec<u32>) -> Flags {
            NOW.set(NOW.get() + u64::from(timeout_ms) * 1000);
            let n = WAITS.with_borrow_mut(|w| {
                w.push(timeout_ms);
                w.len()
            });
            match FLAG.get() {
                Some((at, flags)) if n >= at => flags,
                _ => Flags::default(),
            }
        }
    }

    const LONG: Until = Until {
        limit: Duration::from_secs(60),
        asked: false,
    };

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn waits() -> Vec<u32> {
        WAITS.take()
    }

    #[test]
    fn a_ready_future_asks_the_host_for_nothing() {
        install(&Fake);
        assert_eq!(run(async { 5 }, LONG), Ok(5));
        assert_eq!(run(timeout(ms(5), async { 6 }), LONG), Ok(Ok(6)));
        assert!(waits().is_empty());
    }

    #[test]
    fn timers_run_in_order_and_go_away_with_their_future() {
        install(&Fake);
        let order = Arc::new(Mutex::new(Vec::new()));
        let mut tasks = Vec::new();
        for n in [30u64, 10, 20] {
            let order = order.clone();
            tasks.push(spawn(async move {
                sleep(ms(n)).await;
                lock(&order).push(n);
            }));
        }
        assert_eq!(super::tasks(), 3);
        let out = run(
            async {
                for t in tasks {
                    t.await.unwrap();
                }
                timeout(ms(7), sleep(ms(1000))).await
            },
            LONG,
        );
        assert_eq!(out, Ok(Err(Elapsed(()))));
        assert_eq!(*lock(&order), [10, 20, 30]);
        assert_eq!(super::tasks(), 0);
        RT.with_borrow(|rt| assert!(rt.timers.is_empty(), "a dropped sleep leaves no timer"));
        assert_eq!(waits(), [10, 10, 10, 7]);
    }

    #[test]
    fn a_cut_drops_the_future_and_leaves_the_tasks() {
        install(&Fake);
        let task = spawn(std::future::pending::<()>());
        FLAG.set(Some((
            2,
            Flags {
                asked: true,
                cut: true,
            },
        )));
        struct Told(Arc<Mutex<bool>>);
        impl Drop for Told {
            fn drop(&mut self) {
                *lock(&self.0) = true;
            }
        }
        let dropped = Arc::new(Mutex::new(false));
        let told = Told(dropped.clone());
        let r = run(
            async move {
                let _told = told;
                loop {
                    sleep(ms(5)).await;
                }
            },
            LONG,
        );
        assert_eq!(r, Err::<(), _>(End::Cut));
        assert!(*lock(&dropped));
        assert_eq!(tasks(), 1);
        task.abort();
        assert_eq!(tasks(), 0);
        FLAG.set(None);
        assert!(run(task, LONG).unwrap().unwrap_err().is_cancelled());
    }

    #[test]
    fn asked_ends_an_idle_call_only() {
        install(&Fake);
        let asked = Flags {
            asked: true,
            cut: false,
        };
        FLAG.set(Some((1, asked)));
        assert_eq!(run(sleep(ms(5)), LONG), Ok(()));
        let idle = Until {
            asked: true,
            ..LONG
        };
        let never = std::future::pending::<()>();
        assert_eq!(run(never, idle), Err(End::Asked));
        FLAG.set(None);
        let short = Until {
            limit: ms(40),
            asked: true,
        };
        waits();
        assert_eq!(run(std::future::pending::<()>(), short), Err(End::Late));
        assert_eq!(waits(), [40]);
    }

    /// A future that is always ready to go on still sees that its call was cut.
    #[test]
    fn a_future_that_wakes_itself_is_cut() {
        install(&Fake);
        FLAG.set(Some((
            3,
            Flags {
                asked: false,
                cut: true,
            },
        )));
        let spin = std::future::poll_fn(|cx: &mut Context<'_>| {
            cx.waker().wake_by_ref();
            Poll::<()>::Pending
        });
        assert_eq!(run(spin, LONG), Err(End::Cut));
        assert_eq!(waits(), [0, 0, 0]);
    }

    #[test]
    fn a_task_may_abort_itself_and_others() {
        install(&Fake);
        let (tx, rx) = tokio::sync::oneshot::channel::<JoinHandle<()>>();
        let me = spawn(async move {
            if let Ok(me) = rx.await {
                me.abort();
            }
            std::future::pending::<()>().await;
        });
        assert!(tx.send(me).is_ok());
        assert_eq!(run(sleep(ms(1)), LONG), Ok(()));
        assert_eq!(tasks(), 0);
    }
}
