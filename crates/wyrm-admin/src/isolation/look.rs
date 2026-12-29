//! A look at a directory that a person named. It may lie on a mount that does not answer,
//! where a look never ends: each look has a thread of its own, and who asks waits at most
//! [`LOOK_MAX`].

use super::resolved;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

pub(super) const LOOK_MAX: Duration = Duration::from_secs(2);

/// What is at a path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Seen {
    /// The path resolved; of one that is not there, the part that is ([`resolved`]).
    pub at: PathBuf,
    /// Whether it is a directory, or why it did not open.
    pub dir: Result<bool, String>,
}

struct Look {
    began: Instant,
    seen: Mutex<Option<Seen>>,
    done: Condvar,
}

/// The looks that have not ended: one for a path, however many ask, so a mount that does not
/// answer holds one thread for each path on it.
static LOOKS: Mutex<BTreeMap<PathBuf, Arc<Look>>> = Mutex::new(BTreeMap::new());

fn at(path: &Path) -> Seen {
    #[cfg(test)]
    super::tests::silent(path);
    match path.canonicalize() {
        Ok(at) => Seen {
            dir: Ok(at.is_dir()),
            at,
        },
        Err(e) => Seen {
            at: resolved(path),
            dir: Err(e.to_string()),
        },
    }
}

/// What is at `path`; `None`: it did not answer in time.
pub(super) fn look(path: &Path) -> Option<Seen> {
    let looks = || LOOKS.lock().unwrap_or_else(PoisonError::into_inner);
    let mut all = looks();
    let look = match all.get(path) {
        Some(l) => l.clone(),
        None => {
            let l = Arc::new(Look {
                began: Instant::now(),
                seen: Mutex::new(None),
                done: Condvar::new(),
            });
            let (mine, path) = (l.clone(), path.to_owned());
            let key = path.clone();
            let run = move || {
                let seen = at(&path);
                looks().remove(&path);
                *mine.seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(seen);
                mine.done.notify_all();
            };
            let thread = std::thread::Builder::new().name("look".into());
            // no thread: as a path that does not answer
            thread.spawn(run).ok()?;
            all.insert(key, l.clone());
            l
        }
    };
    drop(all);
    let left = LOOK_MAX.saturating_sub(look.began.elapsed());
    let seen = look.seen.lock().unwrap_or_else(PoisonError::into_inner);
    let (seen, _) = look
        .done
        .wait_timeout_while(seen, left, |s| s.is_none())
        .unwrap_or_else(PoisonError::into_inner);
    seen.clone()
}
