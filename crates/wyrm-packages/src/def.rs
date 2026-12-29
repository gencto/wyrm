//! An installed package as the registry keeps it.

use crate::link::{HostGrants, LinkGrant, Mode};
use minicbor::{Decode, Encode};
use serde::{Deserialize, Serialize};

/// How a package's links run (ADR 0011).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Encode, Decode)]
#[cbor(index_only)]
pub enum PackageKind {
    /// A binary on `wyrm-link-sdk`, supervised as a process link.
    #[n(0)]
    Process,
    /// A `wyrm:link/point` component in the broker (ADR 0010).
    #[n(1)]
    Wasm,
}

impl PackageKind {
    pub fn name(self) -> &'static str {
        match self {
            PackageKind::Process => "process",
            PackageKind::Wasm => "wasm",
        }
    }

    /// How its links run (ADR 0011): a component in the broker's space.
    pub fn mode(self) -> Mode {
        match self {
            PackageKind::Process => Mode::Process,
            PackageKind::Wasm => Mode::Embedded,
        }
    }
}

/// An installed link package, unpacked under
/// `data_dir/packages/<name>/<version>/` (ADR 0011).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Encode, Decode)]
pub struct PackageDef {
    #[n(0)]
    pub name: String,
    #[n(1)]
    pub version: String,
    #[n(2)]
    pub kind: PackageKind,
    /// Entry for this host, relative to the package directory.
    #[n(3)]
    pub entry: String,
    #[n(4)]
    pub args: Vec<String>,
    /// SHA-256 (hex) of the zip it came from.
    #[n(5)]
    pub sha256: String,
    /// `zip`, `url <url>`, `git <url> <ref>` or `repository <url>`.
    #[n(6)]
    pub source: String,
    #[n(7)]
    pub description: String,
    /// Unix seconds.
    #[n(8)]
    pub installed: u64,
    /// Grants the package asks for (`wyrm-link.json` `requester`): each new
    /// link of the package gets them, shown in the install result.
    #[n(9)]
    #[cbor(default)]
    #[serde(default)]
    pub requester: Vec<LinkGrant>,
    /// The store format this version writes (`wyrm-link.json` `state`, ADR
    /// 0048); 0 in a record written before SCHEMA 20: read it with
    /// [`PackageDef::state`].
    #[n(10)]
    #[cbor(default)]
    #[serde(default)]
    pub state: u32,
    /// The version this one replaced, kept for a rollback until
    /// `keep_until` (ADR 0048 §1.4). Only one is kept.
    #[n(11)]
    #[cbor(default)]
    #[serde(default)]
    pub previous: Option<Box<PreviousDef>>,
    /// The last update or rollback of the package (`sys/packages/<name>/last_update`).
    #[n(12)]
    #[cbor(default)]
    #[serde(default)]
    pub last_update: Option<UpdateReport>,
    /// What its manifest asks of the host (`host`, ADR 0085); `None`: it names nothing. Read
    /// it with [`crate::official::host_asked`].
    #[n(13)]
    #[cbor(default)]
    #[serde(default)]
    pub host: Option<HostGrants>,
    /// It came from the project itself: the official index, or a file beside the broker's
    /// binary. Set by the install, never by the package or its name.
    #[n(14)]
    #[cbor(default)]
    #[serde(default)]
    pub official: bool,
}

impl PackageDef {
    /// The store format of this version: 1 when the package names none.
    pub fn state(&self) -> u32 {
        self.state.max(1)
    }

    /// This version as it is kept in [`PreviousDef`]: without its own
    /// `previous` and `last_update`.
    pub fn bare(&self) -> PackageDef {
        PackageDef {
            previous: None,
            last_update: None,
            ..self.clone()
        }
    }
}

/// A replaced version of a package whose directory is still on disk
/// (`data_dir/packages/<name>/<version>`), for `rollback` (ADR 0048 §1.4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Encode, Decode)]
pub struct PreviousDef {
    /// The replaced version ([`PackageDef::bare`]).
    #[n(0)]
    pub def: PackageDef,
    /// Unix seconds: the directory is removed after it.
    #[n(1)]
    pub keep_until: u64,
    /// Unix seconds of the update that replaced it: a rollback restores each
    /// link from its newest restore point taken at or before it.
    #[n(2)]
    pub replaced: u64,
    /// The update changed the store format (the new version's `reads_state`
    /// lacked this version's `state`): a rollback needs the restore points.
    #[n(3)]
    #[cbor(default)]
    #[serde(default)]
    pub changes_state: bool,
    /// The restore points this update took: `(link, point id)`. A rollback
    /// applies exactly these; a record written before the field existed has
    /// none and falls back to the newest point at or before `replaced`.
    #[n(4)]
    #[cbor(default)]
    #[serde(default)]
    pub points: Vec<(String, String)>,
}

/// Most keys of `new` and of `gone` kept in an [`UpdateReport`].
pub const UPDATE_REPORT_KEYS: usize = 200;

wyrm_core::name_enum! {
    /// What the last update of a package did (`result` of an [`UpdateReport`]). Kept
    /// by its name in the registry, as the `String` it was.
    #[derive(Default)]
    pub enum UpdateResult as "package update result" {
        /// The health check runs (also a report not yet decided: a start that finds
        /// one turns it into `failed`).
        #[default]
        Checking => "checking",
        Ok => "ok",
        /// `from` runs again.
        RolledBack => "rolled_back",
        Failed => "failed",
    }
}

/// What the last update of a package did (ADR 0048 §1.1, §1.5): shown as
/// the map `sys/packages/<name>/last_update`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Encode, Decode)]
pub struct UpdateReport {
    /// The version before the update.
    #[n(0)]
    pub from: String,
    /// The version the update installed.
    #[n(1)]
    pub to: String,
    /// Unix seconds.
    #[n(2)]
    pub at: u64,
    #[n(3)]
    pub result: UpdateResult,
    /// Keys the links had before and have now.
    #[n(4)]
    pub kept: u32,
    /// Keys they have now and did not have before.
    #[n(5)]
    pub new: u32,
    /// Keys they had before and did not declare again.
    #[n(6)]
    pub gone: u32,
    /// At most [`UPDATE_REPORT_KEYS`] of each, as `<link>/<path>`.
    #[n(7)]
    pub new_keys: Vec<String>,
    #[n(8)]
    pub gone_keys: Vec<String>,
    /// Why it was rolled back or failed; a note otherwise.
    #[n(9)]
    pub reason: String,
    /// The links of the package at the update.
    #[n(10)]
    pub links: Vec<String>,
    /// The update changed the store format.
    #[n(11)]
    pub changes_state: bool,
    /// A restore point was taken of every link.
    #[n(12)]
    pub restore_point: bool,
}
