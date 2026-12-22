//! The self-check of a live router (docs/backlog.md §6, ADR 0036 option 1).
//!
//! A panic inside Zenoh on the running router poisons its routing tables: every later
//! routing call panics or blocks, while the process stays up and its supervisor restarts
//! nothing. [`SelfCheck`] reads one own value through the router and ends the process with
//! [`EXIT`] when it has no answer [`Pace::failures`] rounds in a row.
//!
//! It runs on a thread of its own: tasks blocked on a lock of the router can hold every
//! worker of the async runtime, and no timer of that runtime fires then. Each probe is a
//! task of the runtime; the thread waits for it with a limit.

use crate::Error;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::Arc;
use std::time::Duration;
use wyrm_admin::BoxFut;

/// The exit code of a broker whose router does not answer (`EX_SOFTWARE` of `sysexits.h`).
/// The update guard reads no exit code: in the trial of a new version this is one more start
/// that did not end the trial.
pub const EXIT: u8 = 70;

/// How long a log line and the exit handlers may take before the process is aborted.
const EXIT_LIMIT: Duration = Duration::from_secs(3);

/// One read through the router: `true` when it answered. A panic is no answer.
pub type Probe = Arc<dyn Fn() -> BoxFut<'static, bool> + Send + Sync>;

/// How often the router is asked and when it counts as dead.
#[derive(Debug, Clone, Copy)]
pub struct Pace {
    /// The pause before each round.
    pub every: Duration,
    /// How long one round waits for the answer.
    pub limit: Duration,
    /// Rounds without an answer, in a row, that end the process.
    pub failures: u32,
}

/// A read that does not come back is waited for by every following round, so a router that
/// is only slow has 35 s to answer one read (three limits and the two pauses between them);
/// `docs/operations.md` "The self-check" has the measured times.
pub const PACE: Pace = Pace {
    every: Duration::from_secs(10),
    limit: Duration::from_secs(5),
    failures: 3,
};

/// The check of one router. Dropped before that router is stopped: what a probe answers
/// after that counts for nothing, and the next router has a check of its own.
#[must_use = "the check ends when this is dropped"]
pub struct SelfCheck {
    _alive: Sender<()>,
}

/// What a round found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Round {
    Answered,
    /// Answered without a value, or the probe panicked.
    Failed,
    /// Nothing within the limit; the probe is still out.
    Silent,
}

struct Checker {
    on: tokio::runtime::Handle,
    pace: Pace,
    probe: Probe,
    /// A probe that did not come back: not started again beside itself, or each round
    /// would block one more worker.
    out: Option<Receiver<bool>>,
}

impl Checker {
    fn round(&mut self) -> Round {
        let rx = self.out.take().unwrap_or_else(|| {
            let (tx, rx) = std::sync::mpsc::channel();
            let read = (self.probe)();
            // a panic drops `tx`
            self.on.spawn(async move {
                tx.send(read.await).ok();
            });
            rx
        });
        match rx.recv_timeout(self.pace.limit) {
            Ok(true) => Round::Answered,
            Ok(false) | Err(RecvTimeoutError::Disconnected) => Round::Failed,
            Err(RecvTimeoutError::Timeout) => {
                self.out = Some(rx);
                Round::Silent
            }
        }
    }
}

impl SelfCheck {
    /// Check the router `probe` reads through. `held`: the broker is being replaced
    /// (a restore, an update), nothing counts. `dead` runs on the check's thread.
    pub fn start(
        pace: Pace,
        probe: Probe,
        held: impl Fn() -> bool + Send + 'static,
        dead: impl FnOnce(u32) + Send + 'static,
    ) -> std::io::Result<Self> {
        let mut checker = Checker {
            on: tokio::runtime::Handle::current(),
            pace,
            probe,
            out: None,
        };
        let (alive, gone) = std::sync::mpsc::channel::<()>();
        std::thread::Builder::new()
            .name("wyrmd-selfcheck".into())
            .spawn(move || {
                // Counted from the first answer on: a value that never reached its storage
                // must not restart a broker that serves, again and again.
                let mut answered = false;
                let mut failures = 0;
                loop {
                    match gone.recv_timeout(pace.every) {
                        Err(RecvTimeoutError::Timeout) => {}
                        Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
                    }
                    if held() {
                        failures = 0;
                        continue;
                    }
                    let asked = std::time::Instant::now();
                    let round = checker.round();
                    // the router was stopped, or the broker taken, while the probe was out
                    if gone.try_recv() != Err(TryRecvError::Empty) {
                        return;
                    }
                    if round == Round::Answered {
                        let ms = asked.elapsed().as_millis();
                        tracing::debug!(ms, "self-check: the router answered");
                        (answered, failures) = (true, 0);
                        continue;
                    }
                    if held() {
                        failures = 0;
                        continue;
                    }
                    failures += 1;
                    if answered {
                        tracing::warn!(?round, failures, "self-check: no answer from the router");
                        if failures >= pace.failures {
                            dead(failures);
                            return;
                        }
                    } else if failures == pace.failures {
                        tracing::error!(
                            "self-check: the router has not answered yet: it is not checked \
                             until its first answer"
                        );
                    }
                }
            })?;
        Ok(Self { _alive: alive })
    }
}

/// A read of `wy/<site>/sys/version` through the router of `session`. It has no short
/// timeout of its own: a late answer is an answer.
pub fn read_version(session: &zenoh::Session, site: &str) -> Probe {
    let key = format!("wy/{site}/sys/version/~val");
    let session = session.clone();
    Arc::new(move || {
        let (session, key) = (session.clone(), key.clone());
        Box::pin(async move { read(&session, &key).await.unwrap_or(false) })
    })
}

async fn read(session: &zenoh::Session, key: &str) -> Result<bool, Error> {
    let replies = session.get(key).timeout(Duration::from_secs(60)).await?;
    Ok(replies.recv_async().await?.result().is_ok())
}

/// Where `main` waits for the end of the process; unset in a program that only embeds a broker.
pub(crate) static END: std::sync::OnceLock<Sender<crate::cli::End>> = std::sync::OnceLock::new();

/// End the process with [`EXIT`], whatever the runtime and the log are stuck on. Nothing is
/// stopped or flushed: that goes through the router that does not answer. `main` returns the
/// code; what does not end in [`EXIT_LIMIT`] is aborted.
pub fn end_process(failures: u32) {
    // a log line, or a handler that runs at exit, may wait for a lock nobody lets go: said
    // on a thread of its own
    let said = std::thread::Builder::new().spawn(move || {
        tracing::error!(
            failures,
            code = EXIT,
            "self-check: the router does not answer: ending the process for a clean start"
        );
        if let Some(end) = END.get() {
            end.send(crate::cli::End::Dead).ok();
        }
    });
    if said.is_ok() {
        std::thread::sleep(EXIT_LIMIT);
    }
    std::process::abort();
}

/// The fault of a test build (`wyrmd_next`): every worker of the runtime blocks, as they do
/// on a lock of the router that nobody lets go.
#[cfg(feature = "test-next")]
#[derive(Debug, Clone, Copy, serde::Deserialize)]
pub struct Stall {
    /// From the start of the router.
    pub after_ms: u64,
    pub every_ms: u64,
    pub limit_ms: u64,
}

/// Set by the command line of a test build alone.
#[cfg(feature = "test-next")]
pub static STALL: std::sync::OnceLock<Stall> = std::sync::OnceLock::new();

#[cfg(feature = "test-next")]
impl Stall {
    /// Arm [`STALL`] on this runtime, if it is set; the pace of the check.
    pub fn arm() -> Pace {
        let Some(s) = STALL.get().copied() else {
            return PACE;
        };
        let on = tokio::runtime::Handle::current();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(s.after_ms));
            for _ in 0..on.metrics().num_workers() * 4 {
                on.spawn(async {
                    loop {
                        std::thread::park();
                    }
                });
            }
        });
        Pace {
            every: Duration::from_millis(s.every_ms),
            limit: Duration::from_millis(s.limit_ms),
            ..PACE
        }
    }
}

#[cfg(test)]
mod tests;
