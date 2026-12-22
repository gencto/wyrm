//! The control-plane WAL stores of a broker, declared once.
//!
//! A store has four names, each fixed by what already holds it: its name in
//! `schemas` of a release ([`ControlStore::name`]), its name on the
//! replication wire and in a backup's `control` section
//! ([`ControlStore::wire`]), its directory under `data_dir`
//! ([`ControlStore::dir`]) and the file of its HMAC key
//! ([`ControlStore::key_file`]). The update, the standby, the backups and the
//! guard all read them from here.

wyrm_core::name_enum! {
    /// A control-plane WAL store, by its name in `schemas`. In the order of a
    /// backup's `control` section: the three a standby follows, then the
    /// audit journal.
    #[derive(PartialOrd, Ord)]
    pub enum ControlStore as "control-plane store" without codec {
        /// The registry (links, peers, packages, options).
        Registry => "registry",
        /// The flow store.
        Flows => "flows",
        /// The gateway's users.
        Users => "users",
        /// The audit journal. A standby keeps one of its own.
        Audit => "audit",
    }
}

impl ControlStore {
    /// The stores a standby follows, in the order it asks for them.
    pub const FOLLOWED: [ControlStore; 3] = [
        ControlStore::Registry,
        ControlStore::Flows,
        ControlStore::Users,
    ];

    /// The stores in the order an update copies and checks them: the two
    /// under `state.key` first.
    pub const COPIED: [ControlStore; 4] = [
        ControlStore::Registry,
        ControlStore::Audit,
        ControlStore::Flows,
        ControlStore::Users,
    ];

    /// The name on the replication wire (`sys/replication/wal/<name>/…`) and
    /// of the store's directory in a backup's `control` section. The
    /// registry's is that of its directory; the others' is their name.
    pub fn wire(self) -> &'static str {
        match self {
            ControlStore::Registry => "state",
            other => other.name(),
        }
    }

    /// The store of a [`wire`](Self::wire) name.
    pub fn from_wire(name: &str) -> Option<Self> {
        if name == ControlStore::Registry.wire() {
            return Some(ControlStore::Registry);
        }
        Self::from_name(name).filter(|s| *s != ControlStore::Registry)
    }

    /// The store a standby follows under the [`wire`](Self::wire) name
    /// `name`.
    pub fn followed(name: &str) -> Option<Self> {
        Self::from_wire(name).filter(|s| Self::FOLLOWED.contains(s))
    }

    /// The store's directory, relative to `data_dir`.
    pub fn dir(self) -> &'static str {
        match self {
            ControlStore::Registry => "state",
            ControlStore::Flows => "flows/state",
            ControlStore::Users => "gateway/users",
            ControlStore::Audit => "audit",
        }
    }

    /// The file of the store's HMAC key, relative to `data_dir`.
    pub fn key_file(self) -> &'static str {
        match self {
            ControlStore::Registry | ControlStore::Audit => "state.key",
            ControlStore::Flows => "flows.key",
            ControlStore::Users => "gateway/hmac.key",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ControlStore as S;

    /// The names other versions, standbys and backups already hold.
    #[test]
    fn the_names_are_the_stored_ones() {
        let row = |s: S| (s.name(), s.wire(), s.dir(), s.key_file());
        assert_eq!(
            S::ALL.iter().copied().map(row).collect::<Vec<_>>(),
            [
                ("registry", "state", "state", "state.key"),
                ("flows", "flows", "flows/state", "flows.key"),
                ("users", "users", "gateway/users", "gateway/hmac.key"),
                ("audit", "audit", "audit", "state.key"),
            ]
        );
        assert_eq!(S::FOLLOWED.map(S::wire), ["state", "flows", "users"]);
        assert_eq!(
            S::COPIED.map(S::dir),
            ["state", "audit", "flows/state", "gateway/users"]
        );
    }

    #[test]
    fn a_wire_name_is_one_store() {
        for &s in S::ALL {
            assert_eq!(S::from_wire(s.wire()), Some(s));
        }
        assert_eq!(S::from_wire("registry"), None);
        assert_eq!(S::from_wire("ledger"), None);
        assert_eq!(S::followed("users"), Some(S::Users));
        assert_eq!(S::followed("audit"), None);
    }
}
