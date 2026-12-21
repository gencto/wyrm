//! The sessions of the gateway's streams (docs/backlog.md §14, "Gateway streams on
//! sessions of their own").
//!
//! Each `subscribe` stream is one Zenoh subscriber and each `list` stream two, and Zenoh
//! 1.10 checks the key of every put by key string of a session against every subscriber of
//! that session (`subscriber_callbacks`): Studio's per-point streams on the broker's
//! in-process session made each put of an embedded link dearer by one key check per open
//! stream. With a way to open sessions on the broker's runtime
//! ([`Gateway::serve_with_sessions`](crate::Gateway::serve_with_sessions)), the streams go
//! to sessions of the gateway's own, at most [`STREAMS_PER_SESSION`] on each, as the
//! historian follows its points (`wyrm_history::FOLLOWS_PER_SESSION`). The sessions are
//! in process, as the broker's is: the same router, no ACL, so the streams see what they
//! saw; the rights are the gateway's checks and the tokens of each request, as before.
//!
//! Without an opener every stream stays on the session `serve` was given.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use tracing::{debug, warn};
use zenoh::Session;

/// Opens one more session on the broker's router runtime (in process).
pub type SessionOpener =
    Arc<dyn Fn() -> Pin<Box<dyn Future<Output = zenoh::Result<Session>> + Send>> + Send + Sync>;

/// Streams on one session of the gateway's own: a put by key string that reaches the
/// session checks this many subscribers at most (a `list` stream counts as one, with its
/// two).
pub const STREAMS_PER_SESSION: usize = 256;

/// One session of the pool and the streams on it.
struct Slot {
    id: u64,
    session: Session,
    streams: usize,
}

#[derive(Default)]
struct Slots {
    next_id: u64,
    open: Vec<Slot>,
}

/// The sessions of one `serve` (a router rebuild serves again, with a new pool).
pub(crate) struct Pool {
    opener: Option<SessionOpener>,
    /// The session `serve` was given: every stream without an opener, or when a session
    /// does not open.
    fallback: Session,
    slots: Mutex<Slots>,
    /// One session opens at a time: streams that wait for it take its room.
    opening: tokio::sync::Mutex<()>,
}

/// A stream's place on a session; dropping it (the stream ended or was aborted) gives the
/// place back, and the last stream of a session that is not the pool's only one closes it.
pub(crate) struct Lease {
    pool: Arc<Pool>,
    slot: Option<u64>,
    session: Session,
}

impl Lease {
    pub(crate) fn session(&self) -> &Session {
        &self.session
    }
}

impl Pool {
    pub(crate) fn new(fallback: Session, opener: Option<SessionOpener>) -> Arc<Self> {
        Arc::new(Self {
            opener,
            fallback,
            slots: Mutex::default(),
            opening: tokio::sync::Mutex::new(()),
        })
    }

    fn slots(&self) -> std::sync::MutexGuard<'_, Slots> {
        self.slots.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// A place on an open session with room, if there is one.
    fn take(self: &Arc<Self>) -> Option<Lease> {
        let mut slots = self.slots();
        let slot = slots
            .open
            .iter_mut()
            .find(|s| s.streams < STREAMS_PER_SESSION)?;
        slot.streams += 1;
        Some(Lease {
            pool: self.clone(),
            slot: Some(slot.id),
            session: slot.session.clone(),
        })
    }

    /// A place for one more stream.
    pub(crate) async fn lease(self: &Arc<Self>) -> Lease {
        let Some(open) = self.opener.clone() else {
            return self.on_fallback();
        };
        if let Some(l) = self.take() {
            return l;
        }
        let _one = self.opening.lock().await;
        // a session opened while this one waited may have room
        if let Some(l) = self.take() {
            return l;
        }
        match open().await {
            Ok(session) => {
                let mut slots = self.slots();
                slots.next_id += 1;
                let id = slots.next_id;
                slots.open.push(Slot {
                    id,
                    session: session.clone(),
                    streams: 1,
                });
                debug!(
                    sessions = slots.open.len(),
                    "gateway: a stream session opened"
                );
                Lease {
                    pool: self.clone(),
                    slot: Some(id),
                    session,
                }
            }
            Err(e) => {
                warn!("gateway: stream session: {e}; the stream runs on the broker's session");
                self.on_fallback()
            }
        }
    }

    fn on_fallback(self: &Arc<Self>) -> Lease {
        Lease {
            pool: self.clone(),
            slot: None,
            session: self.fallback.clone(),
        }
    }

    /// Sessions of the pool now (tests).
    #[cfg(test)]
    fn sessions(&self) -> usize {
        self.slots().open.len()
    }

    /// Close every session of the pool (the end of a `serve`). A stream still open loses
    /// its subscriber; none should be by then.
    pub(crate) async fn close(&self) {
        let open = std::mem::take(&mut self.slots().open);
        for s in open {
            if let Err(e) = s.session.close().await {
                debug!("gateway: stream session close: {e}");
            }
        }
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        let Some(id) = self.slot else { return };
        let gone = {
            let mut slots = self.pool.slots();
            let only = slots.open.len() == 1;
            let Some(i) = slots.open.iter().position(|s| s.id == id) else {
                return;
            };
            let s = &mut slots.open[i];
            s.streams = s.streams.saturating_sub(1);
            (s.streams == 0 && !only).then(|| slots.open.swap_remove(i).session)
        };
        let Some(session) = gone else { return };
        // the session closes off this thread when it can (a drop would close it here and
        // wait); this lease's own subscribers are gone already: the stream was dropped first
        match tokio::runtime::Handle::try_current() {
            Ok(h) => {
                h.spawn(async move {
                    if let Err(e) = session.close().await {
                        debug!("gateway: stream session close: {e}");
                    }
                });
            }
            Err(_) => drop(session),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn isolated() -> Session {
        zenoh::open(wyrm_link_sdk::harness::isolated_config())
            .await
            .unwrap_or_else(|e| panic!("session: {e}"))
    }

    fn opener() -> SessionOpener {
        Arc::new(|| {
            Box::pin(async { zenoh::open(wyrm_link_sdk::harness::isolated_config()).await })
        })
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn streams_fill_a_session_then_open_the_next() {
        let pool = Pool::new(isolated().await, Some(opener()));
        let mut held = Vec::new();
        for _ in 0..STREAMS_PER_SESSION {
            held.push(pool.lease().await);
        }
        assert_eq!(pool.sessions(), 1);
        held.push(pool.lease().await);
        assert_eq!(pool.sessions(), 2);
        // the second session's one stream ends: that session closes, the first stays
        let last = held.pop();
        drop(last);
        assert_eq!(pool.sessions(), 1);
        // the last session of the pool stays open when its streams end
        held.clear();
        assert_eq!(pool.sessions(), 1);
        let again = pool.lease().await;
        assert_eq!(pool.sessions(), 1);
        drop(again);
        pool.close().await;
        assert_eq!(pool.sessions(), 0);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn without_an_opener_every_stream_is_on_the_given_session() {
        let given = isolated().await;
        let pool = Pool::new(given.clone(), None);
        let l = pool.lease().await;
        assert_eq!(l.session().zid(), given.zid());
        assert_eq!(pool.sessions(), 0);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_session_that_does_not_open_leaves_the_stream_on_the_given_one() {
        let given = isolated().await;
        let fails: SessionOpener =
            Arc::new(|| Box::pin(async { Err::<Session, _>("no runtime".into()) }));
        let pool = Pool::new(given.clone(), Some(fails));
        let l = pool.lease().await;
        assert_eq!(l.session().zid(), given.zid());
        assert_eq!(pool.sessions(), 0);
    }
}
