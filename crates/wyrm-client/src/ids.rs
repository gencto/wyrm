//! The numbers of a session's declarations.
//!
//! Zenoh 1.10 numbers what a session declares by key (a key, a subscriber, a queryable) with 16
//! bits and gives no number a second time. Who declares on a session counts here, so that the
//! declared keys of links ([`KeyIds::take_key`]) end long before the numbers do.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use zenoh::session::WeakSession;
use zenoh::Session;

/// Numbers a session has taken. The session has the count ([`KeyIds::of`]), so everything on it
/// shares it.
#[derive(Debug, Clone, Default)]
pub struct KeyIds(Arc<AtomicUsize>);

/// The same count.
impl PartialEq for KeyIds {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

static COUNTS: Mutex<Vec<(WeakSession, KeyIds)>> = Mutex::new(Vec::new());

impl KeyIds {
    /// Keys are declared up to this number, about half of all; the rest is for subscribers and
    /// queryables.
    pub const FOR_KEYS: usize = 32_000;

    /// From this number on no key is held declared.
    pub const NO_KEYS: usize = 60_000;

    /// The count of `session`. It lives until the session is closed.
    pub fn of(session: &Session) -> Self {
        let mut counts = COUNTS.lock().unwrap_or_else(|p| p.into_inner());
        counts.retain(|(s, _)| !s.is_closed());
        if let Some((_, ids)) = counts.iter().find(|(s, _)| s == session) {
            return ids.clone();
        }
        let ids = Self::default();
        counts.push((session.downgrade(), ids.clone()));
        ids
    }

    /// Lets go of the sessions that are closed (the next [`of`](Self::of) does it too).
    pub fn forget_closed() {
        let mut counts = COUNTS.lock().unwrap_or_else(|p| p.into_inner());
        counts.retain(|(s, _)| !s.is_closed());
    }

    /// Takes a number for a declared key; `false`: there is none for keys any more.
    pub fn take_key(&self) -> bool {
        self.0
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                (n < Self::FOR_KEYS).then_some(n + 1)
            })
            .is_ok()
    }

    /// A subscriber or a queryable takes a number.
    pub fn take(&self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }

    /// Is a declared key to be given back?
    pub fn no_keys(&self) -> bool {
        self.taken() >= Self::NO_KEYS
    }

    pub fn taken(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }

    /// Sets the count (tests).
    #[cfg(feature = "testkit")]
    pub fn set_taken(&self, n: usize) {
        self.0.store(n, Ordering::Relaxed);
    }
}
