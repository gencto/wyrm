//! The families of node types (ADR 0087 §5): what the compiler, the catalog, the engine and
//! the runtime ask of a type by its name, answered in one place per family.
//!
//! A family is a closed set of types in the module that builds them: the [`NodeFamily`] of
//! its enum gives every answer, and [`FAMILIES`] lists the modules. No question has a
//! default, so a family that leaves one out does not compile. The public functions
//! ([`crate::nodes`], [`crate::trigger`]) look the family up and say what a name that is no
//! type gives.
//!
//! | Family | Types | On `~act/trigger {node}` | Reads |
//! |---|---|---|---|
//! | `blocks` | the logic, math, text, date and table blocks | – | – |
//! | `nodes` | sources, operators, `publish`, `wasm` | – | the two sources: `key` |
//! | `commands` | `invoke`, `set` | [`Runs::Command`] | – |
//! | `readers` | `load_value`, `load_history`, `get_node`, `list_children` | [`Runs::Read`] | `key`; `path` |
//! | `edits` | the table editors | [`Runs::Edit`] | – |
//! | `progress` | `step`, `step_report`, `run` | – | – |
//! | `repeat`, `repeat::map` | the type of that name | – | – |
//!
//! A rule of one type stays where it applies: `delay`, `window` and `repeat` in the compiler,
//! `list_children`'s children in [`crate::scope`] and in the engine's rights.

use crate::artifacts::Artifacts;
use crate::def::Map;
use crate::nodes::{ConfigError, Mode, Node, Ports};
use crate::trigger::Fires;

/// The fields that name what a type reads: `(field, scope)` ([`crate::nodes::read_fields`]).
pub(crate) type ReadFields = &'static [(&'static str, &'static str)];

/// What one run of a node does that `dataflows/<id>/~act/trigger {node}` starts. It decides
/// the right that is asked of the flow and of the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Runs {
    /// Sends a command: the flow needs `write`, the caller the target's own level.
    Command,
    /// Reads: the caller must read what the node reads (ADR 0044 §4).
    Read,
    /// Changes a table variable of the flow itself (ADR 0077 §1).
    Edit,
}

/// A built node, or why it was not built.
pub(crate) type Built = Result<Box<dyn Node>, ConfigError>;

/// What a node is built from (its config is checked by [`crate::nodes::ports`]).
pub(crate) struct Build<'a> {
    pub flow: &'a str,
    pub id: &'a str,
    pub cfg: &'a Map,
    /// The store that `wasm` nodes load from.
    pub artifacts: Option<&'a Artifacts>,
    pub mode: &'a Mode,
}

/// The types of one family: every question about a type of it.
pub(crate) trait NodeFamily: Copy + 'static {
    /// The type of this name; `None`: another family's, or no type.
    fn of(ty: &str) -> Option<Self>;
    /// The ports no config changes ([`crate::nodes::fixed_ports`]).
    fn fixed(self) -> Ports;
    /// The config check and the ports with those a parameter names (compiler step 3).
    fn ports(self, cfg: &Map) -> Result<Ports, ConfigError>;
    /// The scripts of the config compile (compiler step 6).
    fn check_script(self, cfg: &Map) -> Result<(), ConfigError>;
    fn build(self, b: &Build<'_>) -> Built;
    /// The trigger ports, the event outputs and how the type works.
    fn fires(self) -> Fires;
    /// What it reads: the deployer and every watcher must read it.
    fn reads(self) -> ReadFields;
    /// What `~act/trigger {node}` runs; `None`: it does not run the type. Not the same as a
    /// trigger port: `sample_and_hold` and `run` have one and are no such type.
    fn runs(self) -> Option<Runs>;
}

/// One row of [`FAMILIES`]: the answers of a [`NodeFamily`] by the type's name, each `None`
/// for a type of another family.
pub(crate) struct Family {
    pub fixed: fn(&str) -> Option<Ports>,
    pub ports: fn(&str, &Map) -> Option<Result<Ports, ConfigError>>,
    pub check_script: fn(&str, &Map) -> Option<Result<(), ConfigError>>,
    pub build: fn(&str, &Build<'_>) -> Option<Built>,
    pub fires: fn(&str) -> Option<Fires>,
    pub reads: fn(&str) -> Option<ReadFields>,
    pub runs: fn(&str) -> Option<Option<Runs>>,
}

impl Family {
    pub(crate) const fn new<T: NodeFamily>() -> Self {
        Self {
            fixed: |ty| T::of(ty).map(T::fixed),
            ports: |ty, cfg| T::of(ty).map(|t| t.ports(cfg)),
            check_script: |ty, cfg| T::of(ty).map(|t| t.check_script(cfg)),
            build: |ty, b| T::of(ty).map(|t| t.build(b)),
            fires: |ty| T::of(ty).map(T::fires),
            reads: |ty| T::of(ty).map(T::reads),
            runs: |ty| T::of(ty).map(T::runs),
        }
    }
}

/// Every family. A type is in one of them only (a test holds it), so the order says nothing.
static FAMILIES: &[Family] = &[
    crate::blocks::FAMILY,
    crate::nodes::FAMILY,
    crate::commands::FAMILY,
    crate::readers::FAMILY,
    crate::edits::FAMILY,
    crate::progress::FAMILY,
    crate::repeat::FAMILY,
    crate::repeat::map::FAMILY,
];

/// The answer of the family that has the type; `None`: no such type.
pub(crate) fn ask<T>(question: impl Fn(&Family) -> Option<T>) -> Option<T> {
    FAMILIES.iter().find_map(question)
}

/// What `~act/trigger {node}` runs on a node of type `ty`.
pub(crate) fn runs(ty: &str) -> Option<Runs> {
    ask(|f| (f.runs)(ty)).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No type is in two families, or the order of the table would decide its answers.
    #[test]
    fn every_type_is_in_one_family() {
        for t in crate::catalog::types() {
            let n = FAMILIES.iter().filter(|f| (f.runs)(t.ty).is_some()).count();
            assert_eq!(n, 1, "{}", t.ty);
        }
        assert!(FAMILIES.iter().all(|f| (f.runs)("nope").is_none()));
    }
}
