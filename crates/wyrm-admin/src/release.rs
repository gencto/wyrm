//! Releases of `wyrmd` ([`wyrm_release`]) and what this build is, which names the SCHEMA of
//! the admin's own stores.

pub use wyrm_release::*;

use crate::stores::ControlStore;
use std::collections::BTreeMap;

/// The identity of this build as far as this crate knows it: the stores of
/// other crates (`users`, `flows`) are added by `wyrmd`.
pub fn built() -> Identity {
    use wyrm_state::State;
    Identity {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        target: target(),
        schemas: BTreeMap::from([
            (
                ControlStore::Registry.name().to_owned(),
                crate::registry::Registry::SCHEMA,
            ),
            (
                ControlStore::Audit.name().to_owned(),
                crate::audit::AuditLog::SCHEMA,
            ),
        ]),
        replication: REPLICATION_PROTOCOL,
    }
}

/// What this process is ([`set_identity`], else [`built`]).
pub fn identity() -> &'static Identity {
    wyrm_release::identity_or(built)
}
