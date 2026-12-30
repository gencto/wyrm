//! The end of a guest's time ([`crate::Limits::time`]). One thread for each [`crate::Host`] sleeps
//! until the first deadline and then raises the engine's epoch. Each store looks at its own
//! deadline then ([`expired`]). So a guest that waits costs no turn of the thread, where a
//! fixed tick would cost a hundred a second for as long as the broker runs.
//!
//! The epoch rises again each [`TICK`] while a passed deadline stands: a store that looked a moment
//! too early looks once more. [`Deadline::rest`] takes a deadline away when the guest does not run.
//! A call that forgets it costs turns of the thread, never a guest without an end.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use wasmtime::Engine;

/// Two turns of the thread are this far apart, whatever deadlines there are.
pub const TICK: Duration = Duration::from_millis(10);

/// An engine and the deadlines of its stores.
#[derive(Clone)]
pub(crate) struct Metered {
    pub engine: Engine,
    ends: Arc<Owner>,
}

/// The thread ends with the last of these.
struct Owner(Arc<Ends>);

#[derive(Default)]
struct Ends {
    state: Mutex<State>,
    sooner: Condvar,
    next: AtomicU64,
}

#[derive(Default)]
struct State {
    /// By store.
    due: HashMap<u64, Instant>,
    /// When the thread wakes; `None`: when it is told.
    planned: Option<Instant>,
    closed: bool,
}

impl Ends {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn run(&self, raise: impl Fn()) {
        let mut s = self.state();
        while !s.closed {
            let now = Instant::now();
            let first = s.due.values().min().copied();
            if first.is_some_and(|at| at <= now) {
                raise();
            }
            s.planned = first.map(|at| at.max(now + TICK));
            s = match s.planned {
                None => self.sooner.wait(s).unwrap_or_else(PoisonError::into_inner),
                Some(at) => {
                    let left = at.saturating_duration_since(now);
                    let r = self.sooner.wait_timeout(s, left);
                    r.unwrap_or_else(PoisonError::into_inner).0
                }
            };
        }
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        self.0.state().closed = true;
        self.0.sooner.notify_one();
    }
}

impl Metered {
    pub fn new(engine: Engine) -> std::io::Result<Self> {
        let ends = Arc::<Ends>::default();
        let (of, weak) = (ends.clone(), engine.weak());
        std::thread::Builder::new()
            .name("wyrm-wasm-epoch".into())
            .spawn(move || {
                of.run(|| {
                    if let Some(e) = weak.upgrade() {
                        e.increment_epoch();
                    }
                });
            })?;
        Ok(Self {
            engine,
            ends: Arc::new(Owner(ends)),
        })
    }

    /// Stores with a deadline that stands.
    #[cfg(test)]
    pub fn running(&self) -> usize {
        self.ends.0.state().due.len()
    }

    /// The deadline of a new store. It is passed until the first [`Deadline::set`].
    pub fn deadline(&self) -> Deadline {
        Deadline {
            store: self.ends.0.next.fetch_add(1, Ordering::Relaxed),
            at: Instant::now(),
            ends: Some(self.ends.clone()),
        }
    }
}

/// The deadline of one store.
pub(crate) struct Deadline {
    store: u64,
    at: Instant,
    ends: Option<Arc<Owner>>,
}

impl Deadline {
    /// Of a store that never runs a guest.
    pub fn none() -> Self {
        Self {
            store: 0,
            at: Instant::now(),
            ends: None,
        }
    }

    /// The guest has `time` from now, and the next rise of the epoch makes the store look.
    pub fn set(&mut self, time: Duration) {
        self.at = Instant::now() + time;
        let Some(ends) = &self.ends else { return };
        let mut s = ends.0.state();
        s.due.insert(self.store, self.at);
        if s.planned.is_none_or(|p| self.at < p) {
            // one notice, however many come before the thread runs; while it keeps its distance
            // after a turn, it takes the notice and waits on
            s.planned = Some(self.at);
            ends.0.sooner.notify_one();
        }
    }

    /// The guest does not run until the next [`Self::set`].
    pub fn rest(&mut self) {
        if let Some(ends) = &self.ends {
            ends.0.state().due.remove(&self.store);
        }
    }

    pub fn expired(&self) -> bool {
        Instant::now() >= self.at
    }
}

impl Drop for Deadline {
    fn drop(&mut self) {
        self.rest();
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "test code: a failed step fails the test"
)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    /// The turns of the thread, seen from outside.
    fn started() -> (Arc<Owner>, Arc<AtomicUsize>, std::thread::JoinHandle<()>) {
        let ends = Arc::<Ends>::default();
        let raised = Arc::new(AtomicUsize::new(0));
        let (of, n) = (ends.clone(), raised.clone());
        let t = std::thread::spawn(move || {
            of.run(|| {
                n.fetch_add(1, Ordering::SeqCst);
            });
        });
        (Arc::new(Owner(ends)), raised, t)
    }

    fn deadline(o: &Arc<Owner>, store: u64) -> Deadline {
        Deadline {
            store,
            at: Instant::now(),
            ends: Some(o.clone()),
        }
    }

    #[test]
    fn the_epoch_rises_at_a_deadline_only() {
        let (o, raised, t) = started();
        let n = || raised.load(Ordering::SeqCst);
        let (mut long, mut short) = (deadline(&o, 1), deadline(&o, 2));
        assert!(long.expired(), "passed until it is set");
        long.set(Duration::from_secs(600));
        assert!(!long.expired());
        // calls that end in time move the deadline and wake nobody
        for _ in 0..100 {
            long.set(Duration::from_secs(600));
        }
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(n(), 0);
        // a sooner one is not slept through
        let begun = Instant::now();
        short.set(Duration::from_millis(30));
        while n() == 0 {
            assert!(begun.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(short.expired() && !long.expired());
        assert!(begun.elapsed() >= Duration::from_millis(30));
        // again while it stands, and no more after
        while n() < 3 {
            assert!(begun.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(begun.elapsed() >= Duration::from_millis(30) + 2 * TICK);
        short.rest();
        let had = n();
        std::thread::sleep(Duration::from_millis(100));
        assert!(n() <= had + 1);
        drop((long, short));
        assert!(o.0.state().due.is_empty());
        drop(o);
        t.join().unwrap();
    }
}
