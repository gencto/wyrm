//! Decoders of the active's answers (rule 7 of `docs/rust-rules.md`: one
//! typed decoder per `Value` shape).

use wyrm_admin::control::replication::TERM;
use wyrm_core::Value;

/// The term an answer of the active carries (a registry page or the `term`
/// answer, ADR 0036 amendment 2026-12-16); `None` from an active built
/// before terms.
pub(super) fn term_of(v: &Value) -> Option<u64> {
    let Value::Map(m) = v else { return None };
    match m.get(TERM) {
        Some(Value::UInt(t)) => Some(*t),
        _ => None,
    }
}
