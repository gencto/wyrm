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

//!
//! The declarations of a session have 16-bit numbers ([`KeyIds`]): everything on one session
//! shares their count, and a busy folder that gets none for one of its points is put by text as
//! a whole.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{Duration, Instant};

use wyrm_client::KeyIds;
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

/// Points a link tells its broker at most, whole folders only.
pub const MOST_TOLD: usize = 10_000;

/// Folders of these points at most. A folder is busy from 50 puts a second.
pub const MOST_FOLDERS: usize = 1_000;

/// The longest path of a point that is told, in bytes.
pub const LONGEST_PATH: usize = 512;

/// The longest list that is told, in bytes.
pub const LONGEST_LIST: usize = 2 * 1024 * 1024;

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
    /// Its points have no declared key: the session had no number left for one of them.
    text: bool,
}

/// What a put of a point does with its key.
pub(crate) enum PutKey {
    /// Put by this declared key.
    Declared(KeyExpr<'static>),
    /// Declare the key, say so to [`Keys::declared`], then put by it.
    Declare,
    /// Put by the key's text, drop these keys and say so to [`Keys::declared`]: the point is
    /// busy and gets no key.
    Tell(Vec<KeyExpr<'static>>),
    /// Put by the key's text.
    Text,
}

/// How the declaration of a busy point ended.
pub(crate) enum End {
    Key(KeyExpr<'static>),
    /// It is put by text.
    Text,
    /// It failed, or the point is gone: the next put tries again.
    None,
}

/// The declared keys of one link. The caller holds it in a lock and never declares a key, nor
/// drops a declared one, under that lock: both go through the router.
pub(crate) struct Keys {
    folders: HashMap<String, Folder>,
    /// The busy points; `None`: one that is put by text.
    points: HashMap<String, Option<KeyExpr<'static>>>,
    ids: KeyIds,
    /// Points whose declaration is under way: another put of the same point must not use the
    /// key before the router knows it.
    declaring: HashSet<String>,
    /// Rises with every change of the points; a time (µs), so that a link that starts again
    /// does not come to a number of its last run.
    rev: u64,
}

impl Keys {
    pub fn new(ids: KeyIds) -> Self {
        Self {
            folders: HashMap::new(),
            points: HashMap::new(),
            declaring: HashSet::new(),
            ids,
            rev: 0,
        }
    }

    /// The key for a put of the point `path`; `children` tells how many a folder has. A point
    /// that is put by a `publisher` needs no key of its own.
    pub fn for_put(
        &mut self,
        path: &str,
        publisher: bool,
        now: Instant,
        children: impl FnOnce(&str) -> usize,
    ) -> PutKey {
        match self.points.get(path) {
            Some(Some(_)) if self.ids.no_keys() => return PutKey::Tell(self.all_by_text()),
            Some(Some(k)) => return PutKey::Declared(k.clone()),
            Some(None) => return PutKey::Text,
            None => {}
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
                    text: false,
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
        if !f.busy || !self.declaring.insert(path.to_owned()) {
            return PutKey::Text;
        }
        if publisher || f.text {
            return PutKey::Tell(Vec::new());
        }
        if self.ids.take_key() {
            return PutKey::Declare;
        }
        // its declared keys would make the puts of this point dearer
        f.text = true;
        let of_folder = |p: &str| split_parent(p).is_some_and(|(f, _)| f == parent);
        PutKey::Tell(
            self.points
                .iter_mut()
                .filter(|(p, _)| of_folder(p))
                .filter_map(|(_, k)| k.take())
                .collect(),
        )
    }

    /// Every busy folder is put by text from now on. Gives back the keys.
    fn all_by_text(&mut self) -> Vec<KeyExpr<'static>> {
        for f in self.folders.values_mut().filter(|f| f.busy) {
            f.text = true;
        }
        self.points.values_mut().filter_map(Option::take).collect()
    }

    /// The declaration of `path` ended. Gives back a key to drop outside the lock.
    #[must_use = "dropped outside the lock"]
    pub fn declared(&mut self, path: &str, end: End) -> Option<KeyExpr<'static>> {
        self.declaring.remove(path);
        let key = match end {
            End::Key(k) => Some(k),
            End::Text => None,
            End::None => return None,
        };
        self.changed();
        let text = split_parent(path)
            .and_then(|(f, _)| self.folders.get(f))
            .is_some_and(|f| f.text);
        let (kept, late) = if text { (None, key) } else { (key, None) };
        self.points.insert(path.to_owned(), kept).flatten().or(late)
    }

    /// The nodes `paths` were removed. Gives back their keys, to drop outside the lock.
    #[must_use = "dropped outside the lock"]
    pub fn removed(&mut self, paths: &[String]) -> Vec<KeyExpr<'static>> {
        for p in paths {
            self.folders.remove(p);
        }
        let before = self.points.len();
        let gone = paths
            .iter()
            .filter_map(|p| self.points.remove(p).flatten())
            .collect();
        if self.points.len() != before {
            self.changed();
        }
        gone
    }

    pub fn ids(&self) -> KeyIds {
        self.ids.clone()
    }

    /// The link ends. Gives back its keys, to drop outside the lock.
    #[must_use = "dropped outside the lock"]
    pub fn clear(&mut self) -> Vec<KeyExpr<'static>> {
        self.folders.clear();
        self.declaring.clear();
        self.points.drain().filter_map(|(_, k)| k).collect()
    }

    fn changed(&mut self) {
        self.rev = wyrm_core::clock::now_us().max(self.rev + 1);
    }

    /// The busy points, with the number of this state; `None`: it is `seen`. A link that has
    /// told nothing yet has the number 0, and nobody has seen that.
    pub fn told(&self, seen: u64) -> Option<(u64, Vec<String>)> {
        (seen == 0 || self.rev != seen).then(|| (self.rev, self.points.keys().cloned().collect()))
    }

    #[cfg(feature = "harness")]
    pub fn len(&self) -> usize {
        self.points.values().flatten().count()
    }
}

/// The first folders of `paths` by name that fit in one answer, whole, and whether some did
/// not.
pub(crate) fn fitting(paths: Vec<String>) -> (Vec<String>, bool) {
    let all = paths.len();
    let mut folders: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for p in paths {
        let folder = split_parent(&p).map_or("", |(f, _)| f).to_owned();
        folders.entry(folder).or_default().push(p);
    }
    let (mut out, mut bytes, mut told) = (Vec::new(), 64, 0);
    for points in folders.into_values() {
        // with the head of each text
        let size: usize = points.iter().map(|p| p.len() + 3).sum();
        if told < MOST_FOLDERS
            && out.len() + points.len() <= MOST_TOLD
            && bytes + size <= LONGEST_LIST
            && points.iter().all(|p| p.len() <= LONGEST_PATH)
        {
            told += 1;
            bytes += size;
            out.extend(points);
        }
    }
    let cut = out.len() < all;
    (out, cut)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `n` puts of one point of a folder of `children`, `every` apart: was it to be declared?
    fn busy(children: usize, n: usize, every: Duration) -> bool {
        let (mut k, t0) = (Keys::new(KeyIds::default()), Instant::now());
        (0..n).any(|i| {
            let now = t0 + every * u32::try_from(i).unwrap_or(u32::MAX);
            matches!(k.for_put("f/p", false, now, |_| children), PutKey::Declare)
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
        let (mut k, now) = (Keys::new(KeyIds::default()), Instant::now());
        for _ in 1..PUTS_MIN {
            assert!(matches!(k.for_put("f/a", false, now, |_| 2), PutKey::Text));
        }
        assert!(matches!(
            k.for_put("f/a", false, now, |_| 2),
            PutKey::Declare
        ));
        assert!(matches!(k.for_put("f/a", false, now, |_| 2), PutKey::Text));
        // every point of the folder, not of another
        assert!(matches!(
            k.for_put("f/b", false, now, |_| 2),
            PutKey::Declare
        ));
        assert!(matches!(k.for_put("g/a", false, now, |_| 2), PutKey::Text));
        // a declaration that failed is tried again
        assert!(k.declared("f/a", End::None).is_none());
        assert!(matches!(
            k.for_put("f/a", false, now, |_| 2),
            PutKey::Declare
        ));
        let key = KeyExpr::try_from("f/a").unwrap();
        assert!(k.declared("f/a", End::Key(key)).is_none());
        assert!(matches!(
            k.for_put("f/a", false, now, |_| 2),
            PutKey::Declared(_)
        ));
        // the broker is told once of each state
        let (rev, paths) = k.told(0).unwrap();
        assert_eq!(paths, ["f/a"]);
        assert!(k.told(rev).is_none());
        // one that starts again has told nothing, whatever its broker has seen
        for seen in [0, rev] {
            assert_eq!(
                Keys::new(KeyIds::default()).told(seen),
                Some((0, Vec::new()))
            );
        }
        // the folder goes: its points start anew
        assert_eq!(k.removed(&["f".into(), "f/a".into()]).len(), 1);
        assert!(k
            .told(rev)
            .is_some_and(|(r, paths)| r > rev && paths.is_empty()));
        assert!(matches!(k.for_put("f/a", false, now, |_| 2), PutKey::Text));
    }

    /// Declarations for `ids`: no point is put by a number past them. The folder that needs one
    /// more goes over to text whole; another keeps its keys.
    #[test]
    fn a_session_without_ids_puts_by_text() {
        let ids = KeyIds::default();
        ids.set_taken(KeyIds::FOR_KEYS - 3);
        let (mut k, now) = (Keys::new(ids), Instant::now());
        let busy = |k: &mut Keys, p: &str| {
            for _ in 1..PUTS_MIN {
                assert!(matches!(k.for_put(p, false, now, |_| 2), PutKey::Text));
            }
        };
        let declare = |k: &mut Keys, p: &str| {
            assert!(matches!(k.for_put(p, false, now, |_| 2), PutKey::Declare));
            let key = KeyExpr::try_from(p.to_owned()).unwrap();
            assert!(k.declared(p, End::Key(key)).is_none());
        };
        busy(&mut k, "g/a");
        declare(&mut k, "g/a");
        busy(&mut k, "f/a");
        declare(&mut k, "f/a");
        // one more is under way when the last one is asked for
        assert!(matches!(
            k.for_put("f/b", false, now, |_| 2),
            PutKey::Declare
        ));
        let PutKey::Tell(dropped) = k.for_put("f/c", false, now, |_| 2) else {
            panic!("a declaration past the last id");
        };
        assert_eq!(dropped.len(), 1);
        assert!(k.declared("f/c", End::Text).is_none());
        let late = KeyExpr::try_from("f/b").unwrap();
        assert!(k.declared("f/b", End::Key(late)).is_some());
        for p in ["f/a", "f/b", "f/c"] {
            assert!(
                matches!(k.for_put(p, false, now, |_| 2), PutKey::Text),
                "{p}"
            );
        }
        assert!(matches!(
            k.for_put("g/a", false, now, |_| 2),
            PutKey::Declared(_)
        ));
        // removed and made again: no number for it either
        assert!(k.removed(&["f/a".into()]).is_empty());
        let again = k.for_put("f/a", false, now, |_| 2);
        assert!(matches!(again, PutKey::Tell(d) if d.is_empty()));
        assert!(k.declared("f/a", End::Text).is_none());
        // the broker declares them on a session of its own
        assert_eq!(k.told(0).unwrap().1.len(), 4);
    }

    #[test]
    fn an_answer_has_whole_folders() {
        let folder =
            |f: &str, n: usize| -> Vec<String> { (0..n).map(|i| format!("{f}/p{i}")).collect() };
        assert!(!fitting(folder("a", 9)).1);
        let mut all = folder("b", MOST_TOLD - 10);
        all.extend(folder("a", 9));
        all.extend(folder("c", 2));
        all.extend(folder("d", 1));
        let (told, cut) = fitting(all);
        assert!(cut);
        assert_eq!(told.len(), MOST_TOLD);
        assert!(!told.iter().any(|p| p.starts_with("c/")));
        let many = (0..=MOST_FOLDERS).map(|i| format!("f{i}/p")).collect();
        assert_eq!(fitting(many).0.len(), MOST_FOLDERS);
        let long = |f: &str| (0..5_000).map(|i| format!("{f}/{i:0>400}")).collect();
        let (mut two, second): (Vec<_>, Vec<_>) = (long("a"), long("b"));
        assert!(!fitting(two.clone()).1);
        two.extend(second);
        assert_eq!(fitting(two).0.len(), 5_000);
        assert!(fitting(vec![format!("f/{}", "x".repeat(LONGEST_PATH))])
            .0
            .is_empty());
    }
}
