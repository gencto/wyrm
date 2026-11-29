//! Why the daemon did not open: the stores, the keys, the listeners.

use super::*;

/// A store that did not open. Its text is the line `wyrmd` printed for it
/// when these errors were strings: the name of what the store belongs to
/// (`gateway: …`) and the cause's text, or the cause's text alone when that
/// names the store itself (`storage: …`, `history store: …`).
///
/// `Debug` is the same text in quotes, not the fields: `main` returns its
/// error, the runtime prints it with `{:?}`, and operators read
/// `Error: "storage: File exists (os error 17)"`. The cause stays the
/// [`source`](std::error::Error::source), so [`store_held`] still sees it.
#[derive(thiserror::Error)]
pub struct OpenError {
    pub(super) what: Option<&'static str>,
    #[source]
    pub(super) source: Error,
}

impl OpenError {
    /// `<what>: <the cause's text>`.
    pub fn new(what: &'static str, source: impl Into<Error>) -> Self {
        Self {
            what: Some(what),
            source: source.into(),
        }
    }

    /// The cause's text as it is: it names the store already.
    pub fn named(source: impl Into<Error>) -> Self {
        Self {
            what: None,
            source: source.into(),
        }
    }
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.what {
            Some(what) => write!(f, "{what}: {}", self.source),
            None => write!(f, "{}", self.source),
        }
    }
}

impl std::fmt::Debug for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // as the `String` error it replaces prints
        std::fmt::Debug::fmt(&self.to_string(), f)
    }
}

/// The error of [`Control::open`] for the start line: a history store that
/// did not open prints its text (`history store: …`), as it did when
/// `Control::open` made a string of it. Every other error is as it was.
pub(super) fn control_open_error(e: Error) -> Error {
    match e.downcast::<wyrm_history::store::Error>() {
        Ok(history) => OpenError::named(*history).into(),
        Err(e) => e,
    }
}

/// `e`, or one of its causes, says that a store is held: a `wyrm-state` WAL
/// (its `LOCK`), the flows store, the broker storage or the history index is open in another
/// process, or in a daemon of this one that is still closing. Opening it
/// again a moment later may succeed.
pub fn store_held(e: &(dyn std::error::Error + 'static)) -> bool {
    let mut at = Some(e);
    while let Some(e) = at {
        if matches!(e.downcast_ref(), Some(wyrm_state::StateError::InUse(_)))
            || matches!(e.downcast_ref(), Some(wyrm_flow::HostError::InUse(_)))
            || matches!(e.downcast_ref(), Some(wyrm_storage::Error::InUse(_)))
            || matches!(e.downcast_ref(), Some(wyrm_history::store::Error::InUse(_)))
        {
            return true;
        }
        at = e.source();
    }
    false
}
