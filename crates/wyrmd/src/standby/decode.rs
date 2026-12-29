//! Decoders of the active's answers (rule 7 of `docs/rust-rules.md`: one
//! typed decoder per `Value` shape).

use wyrm_admin::control::replication::{HOLD_UNTIL, TERM};
use wyrm_core::Value;

/// A number an answer of the active carries beside its page, read in place:
/// the page itself is taken whole by `replication::parse_page` afterwards.
fn number_of(v: &Value, name: &str) -> Option<u64> {
    let Value::Map(m) = v else { return None };
    match m.get(name) {
        Some(Value::UInt(n)) => Some(*n),
        _ => None,
    }
}

/// The term an answer of the active carries (a registry page or the `term`
/// answer, ADR 0036 amendment 2026-12-16); `None` from an active built
/// before terms.
pub(super) fn term_of(v: &Value) -> Option<u64> {
    number_of(v, TERM)
}

/// The highest sequence of a releases index the active has read (ADR 0048 §2);
/// `None` from an active that does not say it.
pub(super) fn update_seen_of(v: &Value) -> Option<u64> {
    number_of(v, wyrm_admin::release::SEEN_NAME)
}

/// The highest sequence of a links index the active has read (ADR 0083); `None` as above.
pub(super) fn links_seen_of(v: &Value) -> Option<u64> {
    number_of(v, wyrm_admin::release::LINKS_SEEN_NAME)
}

/// The hold the active asks for in its registry page (`hold_until`, unix
/// ms); `None`: it asks for none.
pub(super) fn hold_until_of(v: &Value) -> Option<u64> {
    number_of(v, HOLD_UNTIL)
}
