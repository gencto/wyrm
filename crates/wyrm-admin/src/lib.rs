//! WYRM control plane: link registry and tokens, internal CA, generated
//! ACL, process supervisor, quarantine, audit — the `wy/<site>/sys/**` tree.
#![forbid(unsafe_code)]

pub mod acl;
pub mod audit;
pub mod control;
pub mod history;
pub mod isolation;
mod journal;
pub mod logs;
pub mod peers;
pub mod registry;
pub mod release;
pub mod secrets;
pub mod supervisor;

// The parts that are files and formats alone have crates of their own (ADR 0084); the admin
// keeps their names here, so a caller sees one control plane.
pub use wyrm_backup::{backup, restore_point, stores};
pub use wyrm_packages::{fetch, git, official, packages};
pub use wyrm_secret::{eckey, keys, nofollow, secret};

pub use control::backups::{BackupConfig, LinkBackup, SendLink};
pub use control::broker_update::{UpdateConfig, UpdateMode};
pub use control::{
    Attached, BoxFut, ConfigLink, Control, ControlConfig, EmbeddedHost, PeerConfig, Rebuild,
    RebuildAsk, RunningLink, UpstreamConf,
};
pub use registry::Mode;
