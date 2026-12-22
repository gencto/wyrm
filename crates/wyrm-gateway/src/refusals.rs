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
//! A user has at most [`KEYS_PER_USER`] windows of single keys at once (all users together
//! [`OPEN_MAX`]). A refusal past that is noted under [`OTHER_KEYS`], one window per op: so
//! a user leads to a bounded number of records per window, whatever they ask for, and the
//! count still holds every refusal.

use crate::DeniedFor;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How long the same refusal is counted after its first record.
pub const WINDOW: Duration = Duration::from_secs(60);
/// How often the gateway writes the counts of windows that ended.
pub const SWEEP: Duration = Duration::from_secs(5);
/// Windows of single keys open at once.
pub const OPEN_MAX: usize = 4096;
/// Windows of single keys one user has at once.
pub const KEYS_PER_USER: usize = 64;
/// The key of the refusals past [`KEYS_PER_USER`] and [`OPEN_MAX`].
pub const OTHER_KEYS: &str = "(other keys)";
/// Longest key kept, in bytes; a longer one is cut and ends in `…`.
pub const KEY_MAX: usize = 512;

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
    /// Write this refusal now, under this key; `None`: it is counted.
    pub write: Option<Same>,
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
    pub fn note(&mut self, mut same: Same, now: Instant) -> Noted {
        if same.key.len() > KEY_MAX {
            same.key.truncate(same.key.floor_char_boundary(KEY_MAX));
            same.key.push('…');
        }
        if !self.open.contains_key(&same) && !self.room_for(&same.user) {
            same.key = OTHER_KEYS.to_owned();
        }
        let mut ended = None;
        if let Some(w) = self.open.get_mut(&same) {
            if now.saturating_duration_since(w.started) < WINDOW {
                w.repeats += 1;
                return Noted {
                    write: None,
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
        self.open.insert(
            same.clone(),
            Window {
                started: now,
                repeats: 0,
            },
        );
        Noted {
            write: Some(same),
            ended,
        }
    }

    /// Whether `user` may open a window for one more key.
    fn room_for(&self, user: &str) -> bool {
        self.open.len() < OPEN_MAX
            && self.open.keys().filter(|s| s.user == user).count() < KEYS_PER_USER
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
        assert!(r.note(same("a"), t0).write.is_some());
        for i in 1..100u64 {
            let n = r.note(same("a"), t0 + Duration::from_millis(i * 100));
            assert!(n.write.is_none() && n.ended.is_none());
        }
        // another key, op or user is not the same refusal
        assert!(r.note(same("b"), t0).write.is_some());
        let mut other = same("a");
        other.op = DeniedFor::List;
        assert!(r.note(other, t0).write.is_some());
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
        assert!(n.write.is_some());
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
        assert!(n.write.is_some() && n.ended.is_none());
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
    fn past_a_users_keys_the_rest_is_one_refusal_per_op() {
        let t0 = Instant::now();
        let mut r = Refusals::default();
        for i in 0..KEYS_PER_USER {
            let n = r.note(same(&i.to_string()), t0);
            assert_eq!(n.write, Some(same(&i.to_string())));
        }
        // the next key is written as "other keys", every one after it is counted there
        assert_eq!(r.note(same("over"), t0).write, Some(same(OTHER_KEYS)));
        for i in 0..1000 {
            assert_eq!(r.note(same(&format!("more/{i}")), t0).write, None);
        }
        // a key with a window of its own goes on in it
        assert_eq!(r.note(same("0"), t0).write, None);
        // another op has its own; another user is not touched
        let mut list = same("over");
        list.op = DeniedFor::List;
        let written = r.note(list, t0).write.expect("the first of its op");
        assert_eq!(
            (written.op, written.key.as_str()),
            (DeniedFor::List, OTHER_KEYS)
        );
        let mut bob = same("over");
        bob.user = "bob".into();
        assert_eq!(r.note(bob.clone(), t0).write, Some(bob));
        let mut ended = r.due(t0 + WINDOW);
        ended.sort_by_key(|c| c.repeats);
        assert_eq!(
            ended,
            vec![
                Counted {
                    same: same("0"),
                    repeats: 1
                },
                Counted {
                    same: same(OTHER_KEYS),
                    repeats: 1000
                }
            ],
            "no refusal is lost"
        );
        // the next window starts over
        let n = r.note(same("over"), t0 + WINDOW);
        assert_eq!(n.write, Some(same("over")));
    }

    #[test]
    fn past_the_bound_of_all_users_too() {
        let t0 = Instant::now();
        let mut r = Refusals::default();
        for i in 0..OPEN_MAX {
            let mut s = same("a");
            s.user = i.to_string();
            assert!(r.note(s, t0).write.is_some());
        }
        assert_eq!(r.note(same("over"), t0).write, Some(same(OTHER_KEYS)));
        assert_eq!(r.note(same("over"), t0).write, None);
    }

    #[test]
    fn a_long_key_is_cut() {
        let mut r = Refusals::default();
        let written = r
            .note(same(&"ї".repeat(KEY_MAX)), Instant::now())
            .write
            .expect("the first");
        assert!(written.key.len() <= KEY_MAX + '…'.len_utf8());
        assert!(written.key.ends_with('…'));
    }
}
