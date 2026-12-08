//! Identical refusals in one window, written as one audit record with a count (ADR 0062):
//! noise reduction for the audit view.
//!
//! Identical = the same user, op and key. The first refusal of a window is written at
//! once, as it always was. The same refusal again within [`WINDOW`] of that first one is
//! counted, not written. When the window ends, one more record carries the count
//! (`repeats`: the refusals after the first); a window with no repeats writes nothing
//! more. A window ends when [`WINDOW`] has passed (the gateway sweeps every
//! [`SWEEP`]), when the same refusal comes after that, and when the gateway stops
//! serving, so every refusal is in the journal: once by itself or in a count.
//!
//! At most [`OPEN_MAX`] windows are open; a refusal past that is written by itself.

use crate::DeniedFor;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How long the same refusal is counted after its first record.
pub const WINDOW: Duration = Duration::from_secs(60);
/// How often the gateway writes the counts of windows that ended.
pub const SWEEP: Duration = Duration::from_secs(5);
/// Windows open at once.
pub const OPEN_MAX: usize = 4096;

/// What makes two refusals the same.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Same {
    pub user: String,
    pub op: DeniedFor,
    pub key: String,
}

/// A window that ended with repeats: one record with the count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counted {
    pub same: Same,
    pub repeats: u64,
}

/// What one refusal leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Noted {
    /// Write this refusal now.
    pub write: bool,
    /// The count of the same refusal's window that ended before it.
    pub ended: Option<Counted>,
}

#[derive(Debug)]
struct Window {
    started: Instant,
    repeats: u64,
}

/// The open windows. Time comes in as an argument: no clock inside.
#[derive(Debug, Default)]
pub struct Refusals {
    open: HashMap<Same, Window>,
}

impl Refusals {
    /// One refusal at `now`.
    pub fn note(&mut self, same: Same, now: Instant) -> Noted {
        let mut ended = None;
        if let Some(w) = self.open.get_mut(&same) {
            if now.saturating_duration_since(w.started) < WINDOW {
                w.repeats += 1;
                return Noted {
                    write: false,
                    ended: None,
                };
            }
            let repeats = w.repeats;
            self.open.remove(&same);
            ended = (repeats > 0).then(|| Counted {
                same: same.clone(),
                repeats,
            });
        }
        if self.open.len() < OPEN_MAX {
            self.open.insert(
                same,
                Window {
                    started: now,
                    repeats: 0,
                },
            );
        }
        Noted { write: true, ended }
    }

    /// The windows that ended by `now`, closed; those with repeats come back.
    pub fn due(&mut self, now: Instant) -> Vec<Counted> {
        let mut out = Vec::new();
        self.open.retain(|same, w| {
            if now.saturating_duration_since(w.started) < WINDOW {
                return true;
            }
            if w.repeats > 0 {
                out.push(Counted {
                    same: same.clone(),
                    repeats: w.repeats,
                });
            }
            false
        });
        out
    }

    /// Every window closed now (the gateway stops serving); those with repeats come back.
    pub fn drain(&mut self) -> Vec<Counted> {
        self.open
            .drain()
            .filter(|(_, w)| w.repeats > 0)
            .map(|(same, w)| Counted {
                same,
                repeats: w.repeats,
            })
            .collect()
    }

    /// Windows open now.
    pub fn len(&self) -> usize {
        self.open.len()
    }

    pub fn is_empty(&self) -> bool {
        self.open.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(key: &str) -> Same {
        Same {
            user: "ann".into(),
            op: DeniedFor::Subscribe,
            key: key.into(),
        }
    }

    #[test]
    fn the_first_is_written_and_the_rest_counted_once() {
        let t0 = Instant::now();
        let mut r = Refusals::default();
        assert!(r.note(same("a"), t0).write);
        for i in 1..100u64 {
            let n = r.note(same("a"), t0 + Duration::from_millis(i * 100));
            assert!(!n.write && n.ended.is_none());
        }
        // another key, op or user is not the same refusal
        assert!(r.note(same("b"), t0).write);
        let mut other = same("a");
        other.op = DeniedFor::List;
        assert!(r.note(other, t0).write);
        // nothing ends before the window does
        assert!(r.due(t0 + WINDOW - Duration::from_millis(1)).is_empty());
        let ended = r.due(t0 + WINDOW);
        assert_eq!(
            ended,
            vec![Counted {
                same: same("a"),
                repeats: 99
            }],
            "100 refusals: the first and one count of 99"
        );
        assert!(r.is_empty(), "windows with no repeats close with no record");
    }

    #[test]
    fn the_same_refusal_after_its_window_writes_the_count_and_opens_a_new_one() {
        let t0 = Instant::now();
        let mut r = Refusals::default();
        r.note(same("a"), t0);
        r.note(same("a"), t0 + Duration::from_secs(1));
        let n = r.note(same("a"), t0 + WINDOW);
        assert!(n.write);
        assert_eq!(
            n.ended,
            Some(Counted {
                same: same("a"),
                repeats: 1
            })
        );
        assert_eq!(r.len(), 1);
        // with no repeats, a window that ended leaves no count
        let n = r.note(same("a"), t0 + WINDOW * 3);
        assert!(n.write && n.ended.is_none());
    }

    #[test]
    fn a_stop_writes_every_open_count() {
        let t0 = Instant::now();
        let mut r = Refusals::default();
        r.note(same("a"), t0);
        r.note(same("a"), t0);
        r.note(same("a"), t0);
        r.note(same("b"), t0);
        assert_eq!(
            r.drain(),
            vec![Counted {
                same: same("a"),
                repeats: 2
            }]
        );
        assert!(r.is_empty());
    }

    #[test]
    fn past_the_bound_each_refusal_is_written() {
        let t0 = Instant::now();
        let mut r = Refusals::default();
        for i in 0..OPEN_MAX {
            assert!(r.note(same(&i.to_string()), t0).write);
        }
        assert!(r.note(same("over"), t0).write);
        assert!(r.note(same("over"), t0).write, "not held: written again");
        assert_eq!(r.len(), OPEN_MAX);
    }
}
