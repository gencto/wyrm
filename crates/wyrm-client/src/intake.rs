//! Zenoh handlers that never block the session.
//!
//! The default Zenoh handler is a FIFO of 256 items, and a full FIFO
//! blocks the session's receive path: every other reply and sample of that
//! session waits too (`zenoh/src/api/handlers/fifo.rs`). A stream whose
//! consumer is slow, or that is not read while another query runs, would
//! freeze the whole session — for the gateway, every user at once.
//!
//! An [`Intake`] is state owned by the stream. A [`Feed`] is the Zenoh
//! handler that writes into it: one short lock per item (an item is decoded
//! before the lock, [`Intake::feed_map`]), no await, no I/O, and the state
//! decides what a full buffer does with one more item (each stream kind has
//! its own policy, see `streams.rs` and `lib.rs`). The reader polls the same
//! state and parks its waker there.
//!
//! A `Feed` holds its intake weakly: once the reader (the stream, or its
//! task) is gone, the state is freed and later items are dropped at once,
//! even while Zenoh still holds the handler (a long `get`).

use std::sync::{Arc, Mutex, MutexGuard, TryLockError, Weak};
use std::task::{Context, Poll, Waker};
use zenoh::handlers::{Callback, IntoHandler};

/// Tries of the lock before a thread waits for it in the kernel.
const SPINS: u32 = 64;

pub(crate) struct Intake<S> {
    inner: Mutex<Inner<S>>,
}

struct Inner<S> {
    state: S,
    waker: Option<Waker>,
}

impl<S: Send + 'static> Intake<S> {
    pub(crate) fn new(state: S) -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(Inner { state, waker: None }),
        })
    }

    /// The lock is held for one push or one pop, some tens of nanoseconds,
    /// by two threads that meet there at the rate of the samples: Zenoh's
    /// receive thread and the reader's. A thread that finds it taken tries
    /// again a few times before it waits: the standard lock of macOS waits
    /// in the kernel at once, and in a profile of a pattern subscription at
    /// 50 000 samples/s more than half of the handler's time was that wait
    /// (docs/backlog.md §14). It never yields its turn (a yield on a loaded
    /// host costs a scheduler quantum, 10 ms measured): after [`SPINS`]
    /// tries it waits as before.
    fn lock(&self) -> MutexGuard<'_, Inner<S>> {
        for _ in 0..SPINS {
            match self.inner.try_lock() {
                Ok(g) => return g,
                // a panic in a policy must not turn every later push into one
                Err(TryLockError::Poisoned(e)) => return e.into_inner(),
                Err(TryLockError::WouldBlock) => std::hint::spin_loop(),
            }
        }
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Change the state and wake the reader.
    pub(crate) fn update(&self, f: impl FnOnce(&mut S)) {
        let waker = {
            let mut g = self.lock();
            f(&mut g.state);
            g.waker.take()
        };
        if let Some(w) = waker {
            w.wake();
        }
    }

    /// `f` returns `Some` when it has an answer for the reader; `None`
    /// parks the reader until the next [`update`](Self::update).
    pub(crate) fn poll<T>(
        &self,
        cx: &mut Context<'_>,
        f: impl FnOnce(&mut S) -> Option<T>,
    ) -> Poll<T> {
        let mut g = self.lock();
        match f(&mut g.state) {
            Some(t) => Poll::Ready(t),
            None => {
                g.waker = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    }

    /// Read the state.
    pub(crate) fn with<T>(&self, f: impl FnOnce(&S) -> T) -> T {
        f(&self.lock().state)
    }

    pub(crate) async fn next<T>(&self, mut f: impl FnMut(&mut S) -> Option<T>) -> T {
        std::future::poll_fn(|cx| self.poll(cx, &mut f)).await
    }

    /// A Zenoh handler: `push` runs for every item, `done` once, when Zenoh
    /// drops the handler (the query is final, the subscriber undeclared or
    /// the session closed). Neither runs after the last `Arc` is gone.
    pub(crate) fn feed<T: 'static>(
        self: &Arc<Self>,
        push: impl Fn(&mut S, T) + Send + Sync + 'static,
        done: impl FnOnce(&mut S) + Send + Sync + 'static,
    ) -> Feed<S, T> {
        self.feed_map(Some, push, done)
    }

    /// A [`feed`](Self::feed) whose items are prepared before the lock is
    /// taken: `prepare` runs on Zenoh's thread with the state unlocked
    /// (decoding, a filter), and only what it returns is pushed. The reader
    /// never waits for a `prepare`, and it runs for no item once the reader
    /// is gone.
    pub(crate) fn feed_map<T: 'static, U: 'static>(
        self: &Arc<Self>,
        prepare: impl Fn(T) -> Option<U> + Send + Sync + 'static,
        push: impl Fn(&mut S, U) + Send + Sync + 'static,
        done: impl FnOnce(&mut S) + Send + Sync + 'static,
    ) -> Feed<S, T> {
        Feed {
            intake: Arc::downgrade(self),
            fns: Box::new(Mapped {
                prepare,
                push,
                done,
            }),
        }
    }

    /// A [`feed_map`](Self::feed_map) for items that come in one run and
    /// whose handler Zenoh drops right after the last one (the replies of a
    /// consolidated `get`): prepared items are held by the feed and pushed
    /// `chunk` at a time, in their order, under one lock and with one wake
    /// of the reader; `done` pushes what is left first. So a run of n items
    /// takes the lock n / `chunk` + 1 times, not n times, and wakes a reader
    /// that keeps up as often, not once per item (docs/backlog.md §14).
    ///
    /// The items the feed holds (fewer than `chunk`) reach the state only
    /// with the next ones or with `done`: never use it for items that come
    /// spread out in time. They are dropped with the feed when the reader is
    /// gone. The first item is held in place: a run of one item (the read of
    /// one point) allocates nothing for the chunk.
    pub(crate) fn feed_chunks<T: 'static, U: Send + 'static>(
        self: &Arc<Self>,
        chunk: usize,
        prepare: impl Fn(T) -> Option<U> + Send + Sync + 'static,
        push: impl Fn(&mut S, U) + Send + Sync + 'static,
        done: impl FnOnce(&mut S) + Send + Sync + 'static,
    ) -> Feed<S, T> {
        Feed {
            intake: Arc::downgrade(self),
            fns: Box::new(Chunked {
                chunk,
                held: Mutex::new(Held {
                    first: None,
                    rest: Vec::new(),
                }),
                prepare,
                push,
                done,
            }),
        }
    }
}

/// What a [`Feed`] does with each item and at its end: one object, so a feed
/// costs one allocation whatever it holds.
trait FeedFns<S, T>: Send + Sync {
    fn push(&self, intake: &Intake<S>, t: T);
    /// Zenoh dropped the handler: no call of `push` runs any more.
    fn done(self: Box<Self>, intake: &Intake<S>);
}

struct Mapped<P, F, D> {
    prepare: P,
    push: F,
    done: D,
}

impl<S, T, U, P, F, D> FeedFns<S, T> for Mapped<P, F, D>
where
    S: Send + 'static,
    P: Fn(T) -> Option<U> + Send + Sync,
    F: Fn(&mut S, U) + Send + Sync,
    D: FnOnce(&mut S) + Send + Sync,
{
    fn push(&self, intake: &Intake<S>, t: T) {
        if let Some(u) = (self.prepare)(t) {
            intake.update(|s| (self.push)(s, u));
        }
    }

    fn done(self: Box<Self>, intake: &Intake<S>) {
        intake.update(self.done);
    }
}

/// The items a chunk feed holds, in their order: the first in place, the rest
/// in a `Vec` that keeps its room from chunk to chunk.
struct Held<U> {
    first: Option<U>,
    rest: Vec<U>,
}

impl<U> Held<U> {
    fn len(&self) -> usize {
        usize::from(self.first.is_some()) + self.rest.len()
    }

    fn add(&mut self, u: U) {
        if self.first.is_none() && self.rest.is_empty() {
            self.first = Some(u);
        } else {
            self.rest.push(u);
        }
    }

    /// Every held item, oldest first; the feed holds none after it.
    fn drain(&mut self) -> impl Iterator<Item = U> + '_ {
        self.first.take().into_iter().chain(self.rest.drain(..))
    }
}

struct Chunked<U, P, F, D> {
    chunk: usize,
    held: Mutex<Held<U>>,
    prepare: P,
    push: F,
    done: D,
}

impl<S, T, U, P, F, D> FeedFns<S, T> for Chunked<U, P, F, D>
where
    S: Send + 'static,
    U: Send,
    P: Fn(T) -> Option<U> + Send + Sync,
    F: Fn(&mut S, U) + Send + Sync,
    D: FnOnce(&mut S) + Send + Sync,
{
    fn push(&self, intake: &Intake<S>, t: T) {
        let Some(u) = (self.prepare)(t) else { return };
        // The feed's own lock, taken by its calls alone and kept over the push:
        // two calls at once still push in their order.
        let mut h = self.held.lock().unwrap_or_else(|e| e.into_inner());
        h.add(u);
        if h.len() >= self.chunk {
            intake.update(|s| h.drain().for_each(|u| (self.push)(s, u)));
        }
    }

    fn done(self: Box<Self>, intake: &Intake<S>) {
        // The rest is taken before the state's lock, so the two locks are
        // never taken in the other order.
        let Chunked {
            held, push, done, ..
        } = *self;
        let mut held = held.into_inner().unwrap_or_else(|e| e.into_inner());
        intake.update(|s| {
            held.drain().for_each(|u| push(s, u));
            done(s);
        });
    }
}

pub(crate) struct Feed<S, T> {
    intake: Weak<Intake<S>>,
    fns: Box<dyn FeedFns<S, T>>,
}

/// Runs `done` when the callback (and so this guard) is dropped by Zenoh.
struct OnDrop<S: Send + 'static, T> {
    intake: Weak<Intake<S>>,
    fns: Option<Box<dyn FeedFns<S, T>>>,
}

impl<S: Send + 'static, T> Drop for OnDrop<S, T> {
    fn drop(&mut self) {
        if let (Some(fns), Some(intake)) = (self.fns.take(), self.intake.upgrade()) {
            fns.done(&intake);
        }
    }
}

impl<S: Send + 'static, T: Send + 'static> IntoHandler<T> for Feed<S, T> {
    type Handler = ();

    fn into_handler(self) -> (Callback<T>, ()) {
        let guard = OnDrop {
            intake: self.intake,
            fns: Some(self.fns),
        };
        let cb = move |t: T| {
            if let (Some(fns), Some(intake)) = (&guard.fns, guard.intake.upgrade()) {
                fns.push(&intake, t);
            }
        };
        (Callback::from(cb), ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn feed_pushes_and_reports_its_end() {
        let intake = Intake::new((Vec::<u32>::new(), false));
        let (cb, ()) = intake
            .feed(|s: &mut (Vec<u32>, bool), t| s.0.push(t), |s| s.1 = true)
            .into_handler();
        cb.call(1);
        cb.call(2);
        drop(cb);
        let (items, done) = intake.next(|s| Some(s.clone())).await;
        assert_eq!(items, [1, 2]);
        assert!(done);
    }

    #[test]
    fn a_feed_without_its_reader_keeps_nothing() {
        let intake = Intake::new(Vec::<u32>::new());
        let weak = Arc::downgrade(&intake);
        let (cb, ()) = intake
            .feed(|s: &mut Vec<u32>, t| s.push(t), |_| {})
            .into_handler();
        cb.call(1);
        drop(intake); // the reader is gone, Zenoh still holds the handler
        assert!(weak.upgrade().is_none(), "the buffer is freed");
        for t in 0..1000 {
            cb.call(t); // dropped at once
        }
        drop(cb);
    }

    #[test]
    fn an_item_is_prepared_before_the_lock_and_only_for_a_reader() {
        let intake = Intake::new(Vec::<u32>::new());
        let prepared = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let (p2, i2) = (prepared.clone(), Arc::downgrade(&intake));
        let (cb, ()) = intake
            .feed_map(
                move |t: u32| {
                    p2.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    // the state is free while an item is prepared: the reader could take it
                    let free = i2.upgrade().is_some_and(|i| i.inner.try_lock().is_ok());
                    assert!(free, "prepare ran with the buffer locked");
                    t.is_multiple_of(2).then_some(t * 10)
                },
                |s: &mut Vec<u32>, u| s.push(u),
                |_| {},
            )
            .into_handler();
        for t in 0..6 {
            cb.call(t);
        }
        // what `prepare` refused never reached the state
        assert_eq!(intake.with(Vec::clone), [0, 20, 40]);
        assert_eq!(prepared.load(std::sync::atomic::Ordering::Relaxed), 6);
        drop(intake);
        cb.call(8); // no reader: not even prepared
        assert_eq!(prepared.load(std::sync::atomic::Ordering::Relaxed), 6);
    }

    /// A waker that counts its calls.
    #[derive(Default)]
    struct Wakes(std::sync::atomic::AtomicU32);

    impl std::task::Wake for Wakes {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// A chunk feed pushes a full chunk at once and the rest with its end, in the order
    /// of the items, and wakes a reader that waits once per push, not once per item.
    #[test]
    fn a_chunk_feed_pushes_and_wakes_per_chunk() {
        let intake = Intake::new((Vec::<u32>::new(), false));
        let (cb, ()) = intake
            .feed_chunks(
                4,
                |t: u32| (t != 5).then_some(t * 10),
                |s: &mut (Vec<u32>, bool), u| s.0.push(u),
                |s| s.1 = true,
            )
            .into_handler();
        let wakes = Arc::new(Wakes::default());
        let waker = Waker::from(wakes.clone());
        let mut cx = Context::from_waker(&waker);
        let woken = || wakes.0.load(std::sync::atomic::Ordering::Relaxed);
        // a reader that takes what is there and waits when there is nothing
        let mut got = Vec::new();
        let mut read = |got: &mut Vec<u32>| {
            let _ = intake.poll(&mut cx, |s| {
                got.append(&mut s.0);
                s.1.then_some(())
            });
        };
        read(&mut got);
        for t in 0..4 {
            cb.call(t);
        }
        assert_eq!(woken(), 1, "four items, one wake");
        read(&mut got);
        assert_eq!(got, [0, 10, 20, 30]);
        // 5 is refused before the feed holds it: it does not count to a chunk
        for t in 4..9 {
            cb.call(t);
        }
        assert_eq!(woken(), 2);
        read(&mut got);
        assert_eq!(got, [0, 10, 20, 30, 40, 60, 70, 80]);
        cb.call(9);
        cb.call(10);
        read(&mut got);
        assert_eq!(
            got.len(),
            8,
            "held by the feed until its chunk is full or it ends"
        );
        assert_eq!(woken(), 2);
        drop(cb);
        assert_eq!(woken(), 3, "the rest and the end: one wake");
        read(&mut got);
        assert_eq!(got, [0, 10, 20, 30, 40, 60, 70, 80, 90, 100]);
        assert!(intake.with(|s| s.1), "the end comes after the rest");
    }

    #[test]
    fn a_chunk_feed_without_its_reader_keeps_nothing() {
        let intake = Intake::new(Vec::<u32>::new());
        let held = Arc::new(());
        let h2 = held.clone();
        let (cb, ()) = intake
            .feed_chunks(
                4,
                move |_: u32| Some(h2.clone()),
                |s: &mut Vec<u32>, _| s.push(1),
                |_| {},
            )
            .into_handler();
        cb.call(1);
        assert_eq!(Arc::strong_count(&held), 3, "one item waits in the feed");
        drop(intake); // the reader is gone, Zenoh still holds the handler
        for t in 0..1000 {
            cb.call(t); // not prepared, not held
        }
        assert_eq!(Arc::strong_count(&held), 3);
        drop(cb);
        assert_eq!(Arc::strong_count(&held), 1, "freed with the feed");
    }

    /// Two threads call one chunk feed at once: every item arrives, in each thread's order.
    #[test]
    fn a_chunk_feed_of_two_threads_keeps_their_order() {
        const N: u32 = 20_000;
        let intake = Intake::new(Vec::<(u8, u32)>::new());
        let (cb, ()) = intake
            .feed_chunks(64, Some, |s: &mut Vec<(u8, u32)>, u| s.push(u), |_| {})
            .into_handler();
        let cb = Arc::new(cb);
        let threads: Vec<_> = (0..2u8)
            .map(|who| {
                let cb = cb.clone();
                std::thread::spawn(move || {
                    for n in 0..N {
                        cb.call((who, n));
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        drop(cb);
        let got = intake.with(Vec::clone);
        assert_eq!(got.len(), 2 * N as usize);
        for who in 0..2u8 {
            let of: Vec<u32> = got.iter().filter(|x| x.0 == who).map(|x| x.1).collect();
            assert!(of.iter().copied().eq(0..N), "thread {who}");
        }
    }

    #[test]
    fn a_panic_in_a_policy_does_not_break_the_buffer() {
        let intake = Intake::new(Vec::<u32>::new());
        let i2 = intake.clone();
        let r = std::thread::spawn(move || i2.update(|_| panic!("a policy panics"))).join();
        assert!(r.is_err());
        intake.update(|s| s.push(1));
        assert_eq!(intake.with(Vec::clone), [1]);
    }

    /// Two threads at the lock at once: every push arrives, in each thread's order.
    #[test]
    fn pushes_of_two_threads_all_arrive() {
        const N: u32 = 50_000;
        let intake = Intake::new(Vec::<(u8, u32)>::new());
        let threads: Vec<_> = (0..2u8)
            .map(|who| {
                let i = intake.clone();
                std::thread::spawn(move || {
                    for n in 0..N {
                        i.update(|s| s.push((who, n)));
                    }
                })
            })
            .collect();
        // a reader that takes what is there meanwhile
        let mut got = Vec::new();
        while got.len() < 2 * N as usize {
            intake.update(|s| got.append(s));
            std::hint::spin_loop();
        }
        for t in threads {
            t.join().unwrap();
        }
        for who in 0..2u8 {
            let of: Vec<u32> = got.iter().filter(|x| x.0 == who).map(|x| x.1).collect();
            assert!(of.iter().copied().eq(0..N), "thread {who}");
        }
    }
}
