//! Declared keys of the points of busy folders (docs/backlog.md §14).
//!
//! Zenoh keeps the route of a declared key only. For any other key the router walks its
//! resource tree on every put: about 32 µs on a Raspberry Pi 4 against 3 µs. But that walk
//! visits every declared key beside the one that is put, so declared points make their
//! undeclared siblings dearer (0.2–0.3 ms for each put beside 1000 of them on an M4 Max), and
//! the declarations of a folder of n points cost n² (10 000 points: 21 s on the Pi).
//!
//! Hence the rule is per folder, never per point: a folder whose puts within [`WINDOW`] would
//! pay for its declarations has every point declared by that point's next put. A quiet or a
//! very wide folder ([`WIDEST`]) stays as it is. A folder stays busy until it is removed.
//!
//! A link in a process of its own has two routers: the one of its session, for which it declares
//! the keys as above, and its broker's. Zenoh does not pass such a declaration on: the value
//! reaches the broker with its key as text. A router finds a text key among the declared ones
//! of all its sessions, so the broker declares the points itself; it asks for them by `~busy`
//! ([`Keys::told`]).

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use zenoh::key_expr::KeyExpr;

use crate::tree::split_parent;

/// The puts of a folder are counted over this time.
const WINDOW: Duration = Duration::from_secs(60);

/// Fewer puts in a [`WINDOW`] are not worth a declaration (50/s: about 0.15 % of a core).
pub(crate) const PUTS_MIN: usize = 3_000;

/// A folder of n children needs n²/`PUTS_DIV` puts in a [`WINDOW`]: what its declarations cost
/// against what one put saves.
const PUTS_DIV: usize = 100;

/// Folders with more children declare nothing: their first round of declarations would hold
/// up the link for seconds.
pub const WIDEST: usize = 2_000;

/// How often a folder that has enough puts is looked at.
const LOOK_EVERY: usize = 1_000;

/// Puts within a [`WINDOW`] that make a folder of `children` busy; `None`: it never is.
fn puts_needed(children: usize) -> Option<usize> {
    (children <= WIDEST).then(|| (children * children / PUTS_DIV).max(PUTS_MIN))
}

struct Folder {
    since: Instant,
    puts: usize,
    busy: bool,
}

/// What a put of a point does with its key.
pub(crate) enum PutKey {
    /// Put by this declared key.
    Declared(KeyExpr<'static>),
    /// Declare the key, give it to [`Keys::declared`], then put by it.
    Declare,
    /// Put by the key's text.
    Text,
}

/// The declared keys of one link. The caller holds it in a lock and never declares a key, nor
/// drops a declared one, under that lock: both go through the router.
#[derive(Default)]
pub(crate) struct Keys {
    folders: HashMap<String, Folder>,
    points: HashMap<String, KeyExpr<'static>>,
    /// Points whose declaration is under way: another put of the same point must not use the
    /// key before the router knows it.
    declaring: HashSet<String>,
    /// Rises with every change of the points; a time (µs), so that a link that starts again
    /// does not come to a number of its last run.
    rev: u64,
}

impl Keys {
    /// The key for a put of the point `path`; `children` tells how many a folder has.
    pub fn for_put(
        &mut self,
        path: &str,
        now: Instant,
        children: impl FnOnce(&str) -> usize,
    ) -> PutKey {
        if let Some(k) = self.points.get(path) {
            return PutKey::Declared(k.clone());
        }
        let Some((parent, _)) = split_parent(path) else {
            return PutKey::Text;
        };
        let Some(f) = self.folders.get_mut(parent) else {
            self.folders.insert(
                parent.to_owned(),
                Folder {
                    since: now,
                    puts: 1,
                    busy: false,
                },
            );
            return PutKey::Text;
        };
        if !f.busy {
            if now.duration_since(f.since) >= WINDOW {
                (f.since, f.puts) = (now, 0);
            }
            f.puts += 1;
            if f.puts >= PUTS_MIN && f.puts.is_multiple_of(LOOK_EVERY) {
                f.busy = puts_needed(children(parent)).is_some_and(|n| f.puts >= n);
            }
        }
        if f.busy && self.declaring.insert(path.to_owned()) {
            PutKey::Declare
        } else {
            PutKey::Text
        }
    }

    /// The declaration of `path` ended: with its key, if the point is still there. Gives back a
    /// key to drop outside the lock.
    #[must_use = "dropped outside the lock"]
    pub fn declared(
        &mut self,
        path: &str,
        key: Option<KeyExpr<'static>>,
    ) -> Option<KeyExpr<'static>> {
        self.declaring.remove(path);
        let key = key?;
        self.changed();
        self.points.insert(path.to_owned(), key)
    }

    /// The nodes `paths` were removed. Gives back their keys, to drop outside the lock.
    #[must_use = "dropped outside the lock"]
    pub fn removed(&mut self, paths: &[String]) -> Vec<KeyExpr<'static>> {
        for p in paths {
            self.folders.remove(p);
        }
        let gone: Vec<_> = paths.iter().filter_map(|p| self.points.remove(p)).collect();
        if !gone.is_empty() {
            self.changed();
        }
        gone
    }

    fn changed(&mut self) {
        self.rev = wyrm_core::clock::now_us().max(self.rev + 1);
    }

    /// The points that have a declared key, with the number of this state; `None`: it is `seen`.
    pub fn told(&self, seen: u64) -> Option<(u64, Vec<String>)> {
        (self.rev != seen).then(|| (self.rev, self.points.keys().cloned().collect()))
    }

    #[cfg(feature = "harness")]
    pub fn len(&self) -> usize {
        self.points.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `n` puts of one point of a folder of `children`, `every` apart: was it to be declared?
    fn busy(children: usize, n: usize, every: Duration) -> bool {
        let (mut k, t0) = (Keys::default(), Instant::now());
        (0..n).any(|i| {
            let now = t0 + every * u32::try_from(i).unwrap_or(u32::MAX);
            matches!(k.for_put("f/p", now, |_| children), PutKey::Declare)
        })
    }

    #[test]
    fn a_folder_is_busy_when_its_puts_pay_for_the_declarations() {
        let ms = Duration::from_millis(1);
        assert!(!busy(10, PUTS_MIN - 1, ms));
        assert!(busy(10, PUTS_MIN, ms));
        // 1000 points: 10 000 puts within the minute
        assert!(!busy(1_000, 9_999, ms));
        assert!(busy(1_000, 10_000, ms));
        // too slow, however long it goes on
        assert!(!busy(10, 20_000, 30 * ms));
        // too wide, however fast
        assert!(!busy(WIDEST + 1, 200_000, ms / 10));
    }

    #[test]
    fn a_point_is_declared_once_and_by_text_meanwhile() {
        let (mut k, now) = (Keys::default(), Instant::now());
        for _ in 1..PUTS_MIN {
            assert!(matches!(k.for_put("f/a", now, |_| 2), PutKey::Text));
        }
        assert!(matches!(k.for_put("f/a", now, |_| 2), PutKey::Declare));
        assert!(matches!(k.for_put("f/a", now, |_| 2), PutKey::Text));
        // every point of the folder, not of another
        assert!(matches!(k.for_put("f/b", now, |_| 2), PutKey::Declare));
        assert!(matches!(k.for_put("g/a", now, |_| 2), PutKey::Text));
        // a declaration that failed is tried again
        assert!(k.declared("f/a", None).is_none());
        assert!(matches!(k.for_put("f/a", now, |_| 2), PutKey::Declare));
        let key = KeyExpr::try_from("f/a").unwrap();
        assert!(k.declared("f/a", Some(key)).is_none());
        assert!(matches!(k.for_put("f/a", now, |_| 2), PutKey::Declared(_)));
        // the broker is told once of each state
        let (rev, paths) = k.told(0).unwrap();
        assert_eq!(paths, ["f/a"]);
        assert!(k.told(rev).is_none());
        // the folder goes: its points start anew
        assert_eq!(k.removed(&["f".into(), "f/a".into()]).len(), 1);
        assert!(k
            .told(rev)
            .is_some_and(|(r, paths)| r > rev && paths.is_empty()));
        assert!(matches!(k.for_put("f/a", now, |_| 2), PutKey::Text));
    }
}
