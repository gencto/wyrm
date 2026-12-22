//! `wyrmd` releases and the install layout of a broker that updates itself
//! (ADR 0048 §2). Everything here works on files alone, so the running
//! broker, the `update-guard` and the release tooling share it.
//!
//! * A **release** is one JSON document (`wyrmd-<version>.release.json`)
//!   with the version, what it needs and one archive per target, and a
//!   detached Ed25519 signature over its bytes. The **index**
//!   (`releases.json`) is a list of releases, signed the same way under
//!   another domain. A signature is checked against keys pinned in this
//!   binary or in `wyrmd.json5`, never against a key the document names.
//! * An **archive** (`wyrmd-<version>-<target>.tar.gz`) holds the binary
//!   `wyrmd` and at most a few plain files. Its SHA-256 and size come from
//!   the signed release; it is hashed before a byte of it is unpacked.
//! * The **layout** is `<prefix>/versions/<v>/wyrmd`, the symbolic link
//!   `<prefix>/current` → `versions/<v>` and the guard copy
//!   `<prefix>/bin/wyrmd-guard`.
//! * **`update.json`** in `data_dir` is the state of one update: written by
//!   the version that starts it, read by the new version and by the guard.

use crate::stores::ControlStore;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use wyrm_core::clock::now_s;
use wyrm_core::files::read_full;

mod archive;
mod error;
mod guard;
mod layout;
mod manifest;
mod restore;
pub use archive::*;
pub use error::*;
pub use guard::*;
pub use layout::*;
pub use manifest::*;
pub use restore::*;

/// Version of the release and index documents.
pub const FORMAT: u32 = 1;
/// The binary in an archive and in a version directory.
pub const BIN: &str = "wyrmd";
/// The guard copy in `<prefix>/bin`.
pub const GUARD: &str = "wyrmd-guard";
/// Largest archive taken (a debug build is some hundred MiB).
pub const MAX_ARCHIVE: u64 = 512 << 20;
/// Largest binary unpacked.
pub const MAX_BINARY: u64 = 1 << 30;
/// Largest other file of an archive (a licence, a readme).
pub const MAX_EXTRA: u64 = 1 << 20;
/// Most files in an archive, the binary among them.
pub const MAX_FILES: usize = 9;
/// Largest release document; the index may be four times that.
pub const MAX_RELEASE: usize = 256 << 10;
/// Exit code of a new version that gives its trial up (ADR 0048 §2.5).
pub const TRIAL_EXIT: i32 = 76;
/// Starts of a new version before the guard takes it back.
pub const MAX_ATTEMPTS: u32 = 3;
/// `data_dir/update.json`.
pub const STATE_FILE: &str = "update.json";
/// `data_dir/update.guard`: when the guard ran last.
pub const GUARD_STAMP: &str = "update.guard";
/// `data_dir/update.seen`: the highest sequence of a releases index read.
pub const SEEN_FILE: &str = "update.seen";
/// The name under which that sequence goes to another host of the site: in the standby's
/// registry page and in the `control` section of a broker backup ([`raise_seen`]).
pub const SEEN_NAME: &str = "update_seen";
/// In a version directory: the signed release document the version came
/// from, and its signature. An archive may not hold files of these names.
pub const RELEASE_DOC: &str = "release.json";
pub const RELEASE_SIG: &str = "release.sig";
/// `<prefix>/bin/trusted.json`: versions put there by hand
/// (`wyrmd install-layout`), each with the SHA-256 of its binary.
pub const TRUSTED: &str = "trusted.json";
/// The replication protocol between the brokers of a standby pair (ADR
/// 0036): `sys/replication/**` as this version asks and answers it.
pub const REPLICATION_PROTOCOL: u32 = 1;

const DOMAIN_RELEASE: &[u8] = b"wyrmd-release-v1\n";
const DOMAIN_INDEX: &[u8] = b"wyrmd-releases-v1\n";

/// The WYRM release keys built into this binary (Ed25519 public keys, hex).
/// A broker trusts them beside the keys of `updates.keys` in `wyrmd.json5`
/// (`packaging/wyrmd/README.md` says how a key is made, pinned here and
/// replaced). The first key was pinned 2026-12-22.
pub const RELEASE_KEYS: [&str; 1] =
    ["1cbe45d12d6729697721230fc05fa81d6ed8755fc2265d0d7891b7fdc45eb458"];

/// What a `wyrmd` binary is: told by `wyrmd release-info`, compared with a
/// release before it is installed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub version: String,
    /// The Rust target triple it was built for ([`target`]), the name of
    /// its archive's target.
    pub target: String,
    /// `State::SCHEMA` of each control-plane store it writes: `registry`,
    /// `audit`, `users`, `flows`.
    pub schemas: BTreeMap<String, u32>,
    /// [`REPLICATION_PROTOCOL`].
    pub replication: u32,
}

static IDENTITY: OnceLock<Identity> = OnceLock::new();

/// The Rust target triple of this build ([`wyrm_core::BUILD_TARGET`]): the
/// name of its archive's target. Not `<arch>-<os>`: `std::env::consts::ARCH`
/// is `arm` for ARMv6 and ARMv7 alike (decided 2026-11-27, ADR 0048 §2).
pub fn target() -> String {
    wyrm_core::BUILD_TARGET.to_owned()
}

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

/// Set what this process is, once, before anything reads it (`wyrmd` at
/// start). Later calls change nothing.
pub fn set_identity(i: Identity) {
    let _ = IDENTITY.set(i);
}

/// What this process is ([`set_identity`], else [`built`]).
pub fn identity() -> &'static Identity {
    IDENTITY.get_or_init(built)
}

/// Test helpers: archives of any shape, also for the e2e tests of `wyrmd`
/// (feature `testkit`; never in a production build).
#[cfg(any(test, feature = "testkit"))]
#[allow(
    clippy::expect_used,
    reason = "test support: gzip into memory cannot fail, and a failed step fails the test"
)]
pub mod testkit {
    use super::*;

    /// One tar entry: a header and the padded data.
    pub fn tar_entry(name: &str, kind: u8, mode: u32, data: &[u8]) -> Vec<u8> {
        let mut out = tar_header(name, kind, mode, data.len() as u64).to_vec();
        out.extend_from_slice(data);
        out.resize(out.len() + (512 - data.len() % 512) % 512, 0);
        out
    }

    /// A `.tar.gz` of `entries` (already made with [`tar_entry`]) with the
    /// end mark.
    pub fn tar_gz(entries: &[Vec<u8>]) -> Vec<u8> {
        let mut tar: Vec<u8> = entries.concat();
        tar.extend_from_slice(&[0u8; 1024]);
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&tar).expect("gzip in memory");
        gz.finish().expect("gzip in memory")
    }

    /// [`pack`] without compression (a debug binary is large).
    pub fn archive_of(
        bin: &Path,
        extras: &[(&str, &[u8])],
        out: &Path,
    ) -> Result<Asset, ArchiveError> {
        pack(bin, extras, out, flate2::Compression::none())
    }
}

#[cfg(test)]
mod tests;
