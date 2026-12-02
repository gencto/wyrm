//! A subscriber handler that never blocks the thread that delivers a sample.
//!
//! Zenoh calls a subscriber's handler on the publisher's thread when both are
//! in one process (an embedded link, the broker itself): a local `put` on a
//! tokio worker runs the handler on that worker. Zenoh's default handler (a
//! FIFO of 256) blocks that thread while it is full, and if the task that
//! reads it waits for a worker of the same runtime, the process can end with
//! every worker blocked in a `put` (the shape of the defect of
//! `wyrm_client::queryable::bounded`, docs/backlog.md §14).
//!
//! Two non-blocking forms are used in-process:
//!
//! * a sample that is the whole state (overlays, one peer's token): Zenoh's
//!   `RingChannel` of a few samples, where the newest wins;
//! * samples of many keys, where each counts ([`bounded`]): a queue that drops
//!   a sample that finds it full and then says [`Lost`], after the
//!   samples queued before it, so that the reader reads the whole state again.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::mpsc::{self, error::TryRecvError};
use zenoh::sample::Sample;

/// At least one sample was dropped (the queue was full) after the samples a
/// [`Feed`] gave before: read the whole state again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lost;

/// The reading end of [`bounded`].
#[derive(Debug)]
pub struct Feed {
    rx: mpsc::Receiver<Sample>,
    lost: Arc<AtomicBool>,
}

/// A subscriber handler (for `.callback(..)`) that queues up to `depth`
/// samples (at least 1) and never waits. A sample that finds the queue full is
/// dropped; the feed says [`Lost`] once for any number of them, after
/// the samples that were queued before. The feed ends when the subscriber is
/// undeclared (the handler is dropped with it).
pub fn bounded(depth: usize) -> (impl Fn(Sample) + Send + Sync + 'static, Feed) {
    let (tx, rx) = mpsc::channel::<Sample>(depth.max(1));
    let lost = Arc::new(AtomicBool::new(false));
    let flag = lost.clone();
    let handler = move |s: Sample| {
        if let Err(mpsc::error::TrySendError::Full(_)) = tx.try_send(s) {
            flag.store(true, Ordering::Release);
        }
    };
    (handler, Feed { rx, lost })
}

impl Feed {
    /// The next sample, in the order the handler got them, or [`Lost`];
    /// `None` when the subscriber is gone.
    pub async fn next(&mut self) -> Option<Result<Sample, Lost>> {
        match self.rx.try_recv() {
            Ok(s) => return Some(Ok(s)),
            Err(TryRecvError::Disconnected) => return None,
            Err(TryRecvError::Empty) => {}
        }
        // every sample queued before the drop is read: now say it
        if self.lost.swap(false, Ordering::AcqRel) {
            return Some(Err(Lost));
        }
        self.rx.recv().await.map(Ok)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// The handler never waits; what it dropped is said once, after the
    /// samples queued before.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_full_queue_drops_and_says_lost() {
        let mut c = zenoh::Config::default();
        for (k, v) in [
            ("mode", r#""peer""#),
            ("listen/endpoints", "[]"),
            ("connect/endpoints", "[]"),
            ("scouting/multicast/enabled", "false"),
            ("scouting/gossip/enabled", "false"),
        ] {
            c.insert_json5(k, v).unwrap();
        }
        let session = zenoh::open(c).await.unwrap();
        let (handler, mut feed) = bounded(4);
        let sub = session
            .declare_subscriber("feed/test/**")
            .callback(handler)
            .await
            .unwrap();
        // a local put runs the handler on this thread: 20 puts, 4 places, no wait
        let t = std::time::Instant::now();
        for i in 0..20u32 {
            session.put(format!("feed/test/{i}"), "x").await.unwrap();
        }
        assert!(t.elapsed() < Duration::from_secs(2));
        let mut keys = Vec::new();
        for _ in 0..4 {
            match feed.next().await {
                Some(Ok(s)) => keys.push(s.key_expr().as_str().to_owned()),
                other => panic!("a queued sample first: {other:?}"),
            }
        }
        assert_eq!(
            keys,
            ["feed/test/0", "feed/test/1", "feed/test/2", "feed/test/3"]
        );
        assert!(matches!(feed.next().await, Some(Err(Lost))));
        session.put("feed/test/late", "x").await.unwrap();
        match feed.next().await {
            Some(Ok(s)) => assert_eq!(s.key_expr().as_str(), "feed/test/late"),
            other => panic!("the next sample: {other:?}"),
        }
        drop(sub);
        assert!(feed.next().await.is_none());
    }
}
