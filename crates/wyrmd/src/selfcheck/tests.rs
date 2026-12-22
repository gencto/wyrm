use super::*;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::time::Instant;

const FAST: Pace = Pace {
    every: Duration::from_millis(20),
    limit: Duration::from_millis(300),
    failures: 3,
};

#[derive(Clone, Copy)]
enum Does {
    Answer,
    Fail,
    Hang,
    Panic,
    /// An answer after the limit of a round.
    Late,
}

/// A probe that does `script[n]` at its `n`th start, then the last of them for ever.
fn probe(script: &'static [Does], starts: Arc<AtomicUsize>) -> Probe {
    Arc::new(move || {
        let n = starts.fetch_add(1, Ordering::SeqCst);
        let does = script[n.min(script.len() - 1)];
        Box::pin(async move {
            match does {
                Does::Answer => true,
                Does::Fail => false,
                Does::Hang => std::future::pending().await,
                Does::Panic => std::panic::resume_unwind(Box::new("poisoned")),
                Does::Late => {
                    tokio::time::sleep(FAST.limit * 5 / 4).await;
                    true
                }
            }
        })
    })
}

struct Run {
    check: Option<SelfCheck>,
    starts: Arc<AtomicUsize>,
    dead: Arc<AtomicU32>,
    held: Arc<AtomicBool>,
}

fn run(script: &'static [Does]) -> Run {
    let (starts, dead) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicU32::new(0)));
    let held = Arc::new(AtomicBool::new(false));
    let (d, h) = (dead.clone(), held.clone());
    let check = SelfCheck::start(
        FAST,
        probe(script, starts.clone()),
        move || h.load(Ordering::SeqCst),
        move |n| d.store(n, Ordering::SeqCst),
    )
    .unwrap();
    Run {
        check: Some(check),
        starts,
        dead,
        held,
    }
}

impl Run {
    fn dead(&self) -> u32 {
        self.dead.load(Ordering::SeqCst)
    }
    fn starts(&self) -> usize {
        self.starts.load(Ordering::SeqCst)
    }
    async fn until(&self, what: &str, f: impl Fn(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !f(self) {
            assert!(Instant::now() < end, "timeout: {what}");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }
}

/// Longer than three rounds of [`FAST`].
async fn some_rounds() {
    tokio::time::sleep((FAST.every + FAST.limit) * 8).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn three_failures_in_a_row_end_it() {
    let r = run(&[Does::Answer, Does::Fail]);
    r.until("dead", |r| r.dead() > 0).await;
    assert_eq!((r.dead(), r.starts()), (3, 4));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_panic_of_the_probe_is_a_failure() {
    let r = run(&[Does::Answer, Does::Panic]);
    r.until("dead", |r| r.dead() > 0).await;
    assert_eq!((r.dead(), r.starts()), (3, 4));
}

/// The read that hangs is waited for, not started again beside itself.
#[tokio::test(flavor = "multi_thread")]
async fn a_probe_that_hangs_is_started_once() {
    let r = run(&[Does::Answer, Does::Hang]);
    r.until("dead", |r| r.dead() > 0).await;
    assert_eq!((r.dead(), r.starts()), (3, 2));
}

/// Two failures, an answer, two failures …: never three in a row.
#[tokio::test(flavor = "multi_thread")]
async fn an_answer_begins_the_count_again() {
    use Does::*;
    let r = run(&[
        Answer, Fail, Panic, Answer, Panic, Fail, Answer, Fail, Fail, Answer,
    ]);
    r.until("ten probes", |r| r.starts() > 10).await;
    assert_eq!(r.dead(), 0);
}

/// A slow router: every read takes longer than the limit of a round.
#[tokio::test(flavor = "multi_thread")]
async fn a_late_answer_is_an_answer() {
    let r = run(&[Does::Late]);
    r.until("five probes", |r| r.starts() > 5).await;
    assert_eq!(r.dead(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_router_that_never_answered_is_not_counted() {
    let r = run(&[Does::Fail]);
    r.until("eight probes", |r| r.starts() > 8).await;
    assert_eq!(r.dead(), 0);
}

/// A rebuild: the check of the old router is dropped with two failures counted; the next
/// router's check begins at zero.
#[tokio::test(flavor = "multi_thread")]
async fn a_rebuild_ends_the_check_and_its_count() {
    let mut old = run(&[Does::Answer, Does::Fail, Does::Hang]);
    old.until("the hanging probe", |r| r.starts() == 3).await;
    old.check = None;
    let new = run(&[Does::Answer, Does::Fail, Does::Fail, Does::Answer]);
    some_rounds().await;
    assert_eq!((old.dead(), old.starts()), (0, 3));
    assert_eq!(new.dead(), 0);
}

/// `Control::is_replacing`: nothing is asked and nothing counts, and the count begins again.
#[tokio::test(flavor = "multi_thread")]
async fn nothing_counts_while_the_broker_is_replaced() {
    let r = run(&[Does::Answer, Does::Fail]);
    r.until("a failure", |r| r.starts() == 2).await;
    r.held.store(true, Ordering::SeqCst);
    tokio::time::sleep(FAST.every + FAST.limit).await;
    let asked = r.starts();
    some_rounds().await;
    assert_eq!((r.dead(), r.starts()), (0, asked));
    r.held.store(false, Ordering::SeqCst);
    r.until("dead", |r| r.dead() > 0).await;
    assert_eq!(r.starts(), asked + 3);
}

/// Every worker blocked (a lock of the router nobody lets go): no timer of the runtime
/// fires, the check still ends it.
#[test]
fn blocked_workers_do_not_stop_the_check() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let r = rt.block_on(async { run(&[Does::Answer]) });
    let end = Instant::now() + Duration::from_secs(20);
    while r.starts() == 0 {
        assert!(Instant::now() < end, "no probe");
        std::thread::sleep(Duration::from_millis(5));
    }
    // as long as this is held, no worker is free
    let lock = Arc::new(std::sync::Mutex::new(()));
    let held = lock.lock().unwrap();
    for _ in 0..8 {
        let l = lock.clone();
        rt.spawn(async move {
            let _g = l.lock();
        });
    }
    while r.dead() == 0 {
        assert!(Instant::now() < end, "not ended");
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(held);
}
