//! Link packages (ADR 0011, 0021): the `wyrm-link.json` manifest, the
//! repository index and a reproducible zip writer. One format for the
//! broker, which installs packages, and for `wyr`, which builds them.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::io::{Cursor, Read, Write};
/// Lower-case hex SHA-256.
use wyrm_core::named::OrUnknown;

/// The manifest at the root of a package zip.
pub const MANIFEST: &str = "wyrm-link.json";
/// Largest package zip.
pub const MAX_ZIP: usize = 64 << 20;
/// Largest repository index.
pub const MAX_INDEX: usize = 4 << 20;
/// Most packages in one index.
pub const MAX_INDEX_ENTRIES: usize = 1000;
const MAX_MANIFEST: u64 = 1 << 20;

/// Why a package name is refused.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum NameError {
    #[error("{0}")]
    Segment(#[from] wyrm_core::keyspace::KeyError),
    #[error("{0:?} may not start with '.'")]
    Dot(String),
}

/// Why a manifest or a package zip is refused.
#[derive(Debug, thiserror::Error)]
pub enum PackageError {
    #[error("capabilities.net {0:?}: one <ip>[/<prefix>]:<port> entry")]
    Net(String),
    #[error("capabilities.{name} {value}: from {min} to {max}")]
    Bound {
        name: &'static str,
        value: u32,
        min: u32,
        max: u32,
    },
    #[error("name: {0}")]
    Name(#[from] NameError),
    #[error("version {0:?}: 1-32 of [A-Za-z0-9._+-]")]
    Version(String),
    #[error("built for link protocol {built}, this broker speaks {speaks}")]
    Protocol { built: u32, speaks: u32 },
    #[error("a process package needs `entries`")]
    NoEntries,
    #[error("a wasm package needs `entry`")]
    NoEntry,
    #[error("world: only a wasm package has one")]
    World,
    #[error("capabilities: only an app or a framework driver has them, world is \"{0}\"")]
    CapabilitiesWorld(PackageWorld),
    #[error("host: only a process package has it")]
    HostKind,
    #[error("host.paths_param: the name of a parameter, 1 to 64 of [A-Za-z0-9_]")]
    HostParam,
    #[error("state: an integer from 1")]
    State,
    #[error("reads_state: 1 to {} integers from 1", MAX_READS_STATE)]
    ReadsState,
    #[error("reads_state {reads:?}: must hold the package's own state {state}")]
    ReadsOwnState { reads: Vec<u32>, state: u32 },
    #[error("a file twice in the package")]
    FileTwice,
    /// The manifest could not be written as JSON.
    #[error("{0}")]
    Encode(#[source] serde_json::Error),
    /// The zip writer refused an entry.
    #[error("{0}")]
    Write(#[source] zip::result::ZipError),
    #[error("{0}")]
    Io(#[source] std::io::Error),
    #[error("package larger than {} MiB", MAX_ZIP >> 20)]
    TooLarge,
    #[error("zip: {0}")]
    Zip(#[source] zip::result::ZipError),
    #[error("no {} at the zip root", MANIFEST)]
    NoManifest,
    #[error("{}: {error}", MANIFEST)]
    ReadManifest {
        #[source]
        error: std::io::Error,
    },
    #[error("{}: {error}", MANIFEST)]
    Manifest {
        #[source]
        error: serde_json::Error,
    },
}

/// What is wrong with one entry of a repository index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum EntryFault {
    #[error("version: 1-32 of [A-Za-z0-9._+-]")]
    Version,
    #[error("sha256 must be 64 hex digits")]
    Sha256,
    #[error("no assets and no url")]
    NoFile,
    #[error("url and sha256 go together")]
    UrlWithoutSha256,
    #[error("an asset needs a host and a url")]
    Asset,
}

/// Why a repository index is refused.
#[derive(Debug, thiserror::Error)]
pub enum IndexError {
    #[error("index: {0}")]
    Json(#[source] serde_json::Error),
    #[error("index: more than {} packages", MAX_INDEX_ENTRIES)]
    TooMany,
    #[error("index: {0}")]
    Name(#[from] NameError),
    #[error("index: {0} twice")]
    Twice(String),
    #[error("index: {name}: {fault}")]
    Entry { name: String, fault: EntryFault },
}

/// Why the URL of an index entry is refused.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ResolveError {
    #[error("{url:?}: {error}")]
    Url {
        url: String,
        error: wyrm_core::weburl::UrlError,
    },
    #[error("{0:?}: a relative url inside the repository")]
    Outside(String),
    #[error("{index_url}: no directory to resolve {url:?} against")]
    NoDirectory { index_url: String, url: String },
}

/// `wyrm-link.json`. Unknown fields are refused, so a typo does not pass.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// [`crate::LINK_PROTOCOL`] the package was built for.
    pub wyrm_link: u32,
    pub kind: PackageForm,
    /// `process`: the executable per host (`<os>-<arch>`, see [`platform`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub entries: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    /// `wasm`: the component file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry: Option<String>,
    /// Grants the link needs as a requester (ADR 0013).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requester: Vec<Grant>,
    /// `wasm`: the component's world ([`PackageWorld`]; `wyr link pack` writes the app world
    /// with its version). Informational: the broker reads the world (and an app's version)
    /// from the component and refuses a package whose `world` says otherwise; plain `app`
    /// takes any version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world: Option<PackageWorld>,
    /// A portable app (`wasm` app component or `process`): what its link may use, granted at
    /// install as link params (ADR 0023).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capabilities: Option<Capabilities>,
    /// The format of the link's private data (its store, `framework.tree`) that this version
    /// writes (ADR 0048): an integer from 1, raised when an older version could not read what
    /// this one writes. Absent: 1. See [`Manifest::state`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<u32>,
    /// The formats this version reads (and moves to `state`). Absent: `[state]`. An update
    /// whose `reads_state` lacks the installed `state` changes the store format: the broker
    /// then takes a restore point whatever the caller says. See [`Manifest::reads_state`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reads_state: Option<Vec<u32>>,
    /// `process`: what the link needs of the host beyond its own directory (ADR 0085).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<HostGrants>,
}

/// The store format of a package that names none (ADR 0048).
pub const DEFAULT_STATE: u32 = 1;
/// Most entries of `reads_state`.
pub const MAX_READS_STATE: usize = 32;

/// `reads_state` as it counts: the list, or `[state]` when the package names none.
pub fn reads_state_of(state: u32, reads: Option<&[u32]>) -> Vec<u32> {
    match reads {
        Some(r) => r.to_vec(),
        None => vec![state.max(DEFAULT_STATE)],
    }
}

/// Default store of an app link, MiB (ADR 0023).
pub const DEFAULT_STORE_MB: u32 = 1;
/// Largest store of an app link, MiB.
pub const MAX_STORE_MB: u32 = 64;
/// Default linear memory of an app instance, MiB.
pub const DEFAULT_MEMORY_MB: u32 = 64;
/// Largest linear memory of an app instance, MiB.
pub const MAX_MEMORY_MB: u32 = 512;
/// Default time of one app call, ms.
pub const DEFAULT_CALL_MS: u32 = 2000;
/// Longest time of one app call, ms.
pub const MAX_CALL_MS: u32 = 10_000;
/// Most serial ports of an app link (ADR 0086).
pub const MAX_SERIAL: u32 = 2;
wyrm_core::name_enum! {
    /// What a package is (`kind` of `wyrm-link.json` and of an index entry). The default is
    /// what `wyr link pack` makes of a crate that names no kind; a manifest always names one.
    #[derive(Default)]
    pub enum PackageForm as "package kind" {
        /// An executable per host.
        #[default]
        Process => "process",
        /// A component.
        Wasm => "wasm",
    }
}

wyrm_core::name_enum! {
    /// The world a `wasm` package's component may name: without a version, or an app
    /// world or the framework driver world with its version (ADR 0023, 0025, 0030, 0086).
    pub enum PackageWorld as "package world" {
        /// `wyrm:app`, any version.
        App => "app",
        Driver => "driver",
        Point => "point",
        App010 => "wyrm:app@0.1.0",
        App020 => "wyrm:app@0.2.0",
        App030 => "wyrm:app@0.3.0",
        App040 => "wyrm:app@0.4.0",
        /// A driver of the framework (ADR 0004) as a component (ADR 0086).
        FrameworkDriver010 => "wyrm:driver@0.1.0",
    }
}

impl PackageWorld {
    /// An app world: `app` or one with its version.
    pub fn is_app(self) -> bool {
        !matches!(
            self,
            PackageWorld::Driver | PackageWorld::Point | PackageWorld::FrameworkDriver010
        )
    }

    /// A package of this world asks for [`Capabilities`]: an app, or a driver of the framework.
    pub fn has_capabilities(self) -> bool {
        self.is_app() || self == PackageWorld::FrameworkDriver010
    }

    /// The `wyrm:app/host` version of an app world with its version.
    pub fn app_version(self) -> Option<&'static str> {
        match self {
            PackageWorld::App010 => Some("0.1.0"),
            PackageWorld::App020 => Some("0.2.0"),
            PackageWorld::App030 => Some("0.3.0"),
            PackageWorld::App040 => Some("0.4.0"),
            PackageWorld::App
            | PackageWorld::Driver
            | PackageWorld::Point
            | PackageWorld::FrameworkDriver010 => None,
        }
    }

    /// The app world of `wyrm:app/host` version `v`; `None` for a version not in the set.
    pub fn of_app_version(v: &str) -> Option<Self> {
        PackageWorld::ALL
            .iter()
            .copied()
            .find(|w| w.app_version() == Some(v))
    }

    /// Without its version: `app` for every app world.
    pub fn plain(self) -> Self {
        if self.is_app() {
            PackageWorld::App
        } else {
            self
        }
    }

    /// The manifest names world `self`; may the component of world `actual` (with its
    /// version for an app) stand behind it? Plain `app` takes any app version.
    pub fn admits(self, actual: Self) -> bool {
        self == actual || (self == PackageWorld::App && actual.is_app())
    }
}

/// What an app link may use (ADR 0023 "Capabilities, granted at install"); absent fields take
/// the defaults. `requester` grants stay [`Manifest::requester`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capabilities {
    /// Allowlist entries: TCP `<ip>[/<prefix>]:<port>` (ADR 0012), and UDP with the mark `udp:`
    /// (ADR 0086); none: no network.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub net: Vec<String>,
    /// Store size, MiB (default 1, at most 64; 0 refuses every write). Not for a driver of the
    /// framework: it has no store.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store_mb: Option<u32>,
    /// Linear memory of an instance, MiB (default 64, 1 to 512).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_mb: Option<u32>,
    /// Time of one call, ms (default 2000, 1 to 10000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call_ms: Option<u32>,
    /// Serial ports the app asks for (default 0, at most 2; ADR 0086). A package cannot know a
    /// path, so it never names one: a person gives each in the link's `serial` param.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serial: Option<u32>,
}

impl Capabilities {
    /// The bounds of each field, as `Err` naming the field.
    pub fn check(&self) -> Result<(), PackageError> {
        for e in &self.net {
            if e.is_empty() || e.contains([',', ' ', '\n', '\r', '\t']) || !e.contains(':') {
                return Err(PackageError::Net(e.clone()));
            }
        }
        let bound = |name: &'static str, v: Option<u32>, min: u32, max: u32| match v {
            Some(value) if value < min || value > max => Err(PackageError::Bound {
                name,
                value,
                min,
                max,
            }),
            _ => Ok(()),
        };
        bound("store_mb", self.store_mb, 0, MAX_STORE_MB)?;
        bound("memory_mb", self.memory_mb, 1, MAX_MEMORY_MB)?;
        bound("call_ms", self.call_ms, 1, MAX_CALL_MS)?;
        bound("serial", self.serial, 0, MAX_SERIAL)
    }

    /// The store size in MiB, the default when unset.
    pub fn store_mb(&self) -> u32 {
        self.store_mb.unwrap_or(DEFAULT_STORE_MB)
    }

    /// The memory of an instance in MiB, the default when unset.
    pub fn memory_mb(&self) -> u32 {
        self.memory_mb.unwrap_or(DEFAULT_MEMORY_MB)
    }

    /// The time of one call in ms, the default when unset.
    pub fn call_ms(&self) -> u32 {
        self.call_ms.unwrap_or(DEFAULT_CALL_MS)
    }

    /// The serial ports it asks for, none when unset.
    pub fn serial(&self) -> u32 {
        self.serial.unwrap_or(0)
    }

    /// The ask for serial ports in words, `None` for none.
    pub fn serial_ask(&self) -> Option<String> {
        match self.serial() {
            0 => None,
            1 => Some("1 serial port".into()),
            n => Some(format!("{n} serial ports")),
        }
    }

    /// One line for an install result: `net none, store 1 MiB, memory 64 MiB, call 2000 ms`.
    pub fn describe(&self) -> String {
        let net = if self.net.is_empty() {
            "none".to_owned()
        } else {
            self.net.join(" ")
        };
        let mut text = format!(
            "net {net}, store {} MiB, memory {} MiB, call {} ms",
            self.store_mb(),
            self.memory_mb(),
            self.call_ms()
        );
        if let Some(s) = self.serial_ask() {
            text.push_str(", ");
            text.push_str(&s);
        }
        text
    }
}

/// What a process link reaches on the host beyond its own directory (ADR 0085). A grant is a
/// class, not a port or a device: those are added later, inside the link's own tree.
#[derive(
    Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, minicbor::Encode, minicbor::Decode,
)]
#[serde(deny_unknown_fields)]
pub struct HostGrants {
    /// `/dev`: the serial ports the broker's user may open.
    #[n(0)]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub serial_ports: bool,
    /// Binding a TCP port, any.
    #[n(1)]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub listen: bool,
    /// The parameter of the link that lists directories it reads and writes, one absolute
    /// path per line.
    #[n(2)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paths_param: Option<String>,
}

impl HostGrants {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// What of these `have` lacks.
    pub fn beyond(&self, have: &HostGrants) -> HostGrants {
        HostGrants {
            serial_ports: self.serial_ports && !have.serial_ports,
            listen: self.listen && !have.listen,
            paths_param: self
                .paths_param
                .clone()
                .filter(|p| have.paths_param.as_ref() != Some(p)),
        }
    }

    /// What both have.
    pub fn both(&self, other: &HostGrants) -> HostGrants {
        HostGrants {
            serial_ports: self.serial_ports && other.serial_ports,
            listen: self.listen && other.listen,
            paths_param: self
                .paths_param
                .clone()
                .filter(|p| other.paths_param.as_ref() == Some(p)),
        }
    }

    /// These and `more`; of two parameters that list directories the one of `more`.
    pub fn with(&self, more: &HostGrants) -> HostGrants {
        HostGrants {
            serial_ports: self.serial_ports || more.serial_ports,
            listen: self.listen || more.listen,
            paths_param: more
                .paths_param
                .clone()
                .or_else(|| self.paths_param.clone()),
        }
    }

    /// Each grant in words, for the person who gives it and for the audit journal.
    pub fn in_words(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.serial_ports {
            out.push("serial ports of this host".to_owned());
        }
        if self.listen {
            out.push("binding a TCP port".to_owned());
        }
        if let Some(p) = &self.paths_param {
            out.push(format!("reading and writing the directories in {p}"));
        }
        out
    }
}

/// A requested grant: `{"path": "wy/{site}/downstream/mock", "level": "read"}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grant {
    pub path: String,
    /// By its spec name; a name that is no level refuses the manifest.
    #[serde(with = "wyrm_core::named::serde")]
    pub level: wyrm_core::Perm,
}

impl Manifest {
    /// The store format this version writes (default 1).
    pub fn state(&self) -> u32 {
        self.state.unwrap_or(DEFAULT_STATE)
    }

    /// The store formats this version reads (default `[state]`).
    pub fn reads_state(&self) -> Vec<u32> {
        reads_state_of(self.state(), self.reads_state.as_deref())
    }

    /// What every package must hold, wherever it is checked: a valid name
    /// and version, this link protocol, and an entry for its kind.
    pub fn check(&self) -> Result<(), PackageError> {
        valid_name(&self.name)?;
        if !valid_version(&self.version) {
            return Err(PackageError::Version(self.version.clone()));
        }
        if self.wyrm_link != crate::LINK_PROTOCOL {
            return Err(PackageError::Protocol {
                built: self.wyrm_link,
                speaks: crate::LINK_PROTOCOL,
            });
        }
        match self.kind {
            PackageForm::Process if self.entries.is_empty() => return Err(PackageError::NoEntries),
            PackageForm::Wasm if self.entry.is_none() => return Err(PackageError::NoEntry),
            PackageForm::Process | PackageForm::Wasm => {}
        }
        if self.world.is_some() && self.kind != PackageForm::Wasm {
            return Err(PackageError::World);
        }
        // a process package may carry them too: a portable app run as a process takes the
        // same params as its WASM twin (ADR 0023, one source for all modes)
        if let Some(c) = &self.capabilities {
            if let Some(w) = self.world.filter(|w| !w.has_capabilities()) {
                return Err(PackageError::CapabilitiesWorld(w));
            }
            c.check()?;
        }
        if let Some(h) = &self.host {
            if self.kind != PackageForm::Process {
                return Err(PackageError::HostKind);
            }
            if h.paths_param.as_deref().is_some_and(|p| !valid_param(p)) {
                return Err(PackageError::HostParam);
            }
        }
        if self.state == Some(0) {
            return Err(PackageError::State);
        }
        if let Some(r) = &self.reads_state {
            if r.is_empty() || r.len() > MAX_READS_STATE || r.contains(&0) {
                return Err(PackageError::ReadsState);
            }
            // a version reads what it writes itself: a restart must work
            if !r.contains(&self.state()) {
                return Err(PackageError::ReadsOwnState {
                    reads: r.clone(),
                    state: self.state(),
                });
            }
        }
        Ok(())
    }
}

/// A package name: a key segment that cannot start with `.`.
pub fn valid_name(name: &str) -> Result<(), NameError> {
    wyrm_core::keyspace::validate_segment(name)?;
    if name.starts_with('.') {
        return Err(NameError::Dot(name.to_owned()));
    }
    Ok(())
}

/// The name of a link parameter: 1–64 of `a–z A–Z 0–9 _`.
fn valid_param(p: &str) -> bool {
    (1..=64).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// 1–32 of `A–Z a–z 0–9 . _ - +`, not starting with `.`.
pub fn valid_version(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 32
        && !v.starts_with('.')
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+'))
}

/// This host as a manifest and index key: `<os>-<arch>` (`linux-aarch64`,
/// `macos-aarch64`, `linux-x86_64`, `linux-armv7`), from the target this
/// broker was built for ([`host_of_triple`] of [`wyrm_core::BUILD_TARGET`]);
/// `<os>-<arch>` of `std::env::consts` for a target it does not name.
pub fn platform() -> String {
    host_of_triple(wyrm_core::BUILD_TARGET).map_or_else(
        || format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        str::to_owned,
    )
}

/// The host key of a Rust target triple, for the hosts a broker runs on.
/// 32-bit ARM names its level (`linux-armv7`, `linux-armv6`): `arm` alone
/// would be both, and an ARMv7 binary does not run on an ARMv6 board.
pub fn host_of_triple(triple: &str) -> Option<&'static str> {
    let arch = triple.split('-').next()?;
    let os = if triple.ends_with("-apple-darwin") {
        "macos"
    } else if triple.contains("-linux-") && !triple.contains("android") {
        "linux"
    } else {
        return None;
    };
    Some(match (os, arch) {
        ("macos", "x86_64") => "macos-x86_64",
        ("macos", "aarch64") => "macos-aarch64",
        ("linux", "x86_64") => "linux-x86_64",
        ("linux", "aarch64") => "linux-aarch64",
        ("linux", "armv7") => "linux-armv7",
        ("linux", "arm") => "linux-armv6",
        ("linux", "riscv64gc") => "linux-riscv64",
        _ => return None,
    })
}

/// One package of a repository index (`packages.repository`, as DSA's
/// `linkRepositoryUrl`). A process package has a file per host in
/// `assets`; one that runs anywhere (WASM) has `url` and `sha256`.
///
/// Unknown fields are ignored: an index is read by brokers of many versions,
/// and a newer one may say more (ADR 0043). The fields after `assets` come
/// from the official links manifest (`links/official.json`); an index made
/// by `wyr repo add` leaves them out.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RepoEntry {
    pub name: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub assets: BTreeMap<String, Asset>,
    /// Name for people (`Alarms`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// `Equipment`, `Apps`, `History sync`, `File stores`, …
    /// A category this build does not know is kept as written: its direction is `in`
    /// (ADR 0056).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<OrUnknown<crate::official::Category>>,
    /// The official link this package is a form of (`alarm` for
    /// `alarm-process`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub link: String,
    /// A form this build does not know is kept as written; [`parse_index`] leaves such an
    /// entry out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<OrUnknown<PackageForm>>,
    /// The link protocol of the package ([`crate::LINK_PROTOCOL`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wyrm_link: Option<u32>,
    /// The oldest broker that runs it, `major.minor.patch`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_broker: Option<String>,
    /// The package's `state` and `reads_state` (ADR 0048), from its manifest, when it names
    /// them: a broker tells from the index alone whether an update changes the store format.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reads_state: Option<Vec<u32>>,
}

/// One file of a package: where it is and its SHA-256.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Asset {
    pub url: String,
    pub sha256: String,
}

impl RepoEntry {
    /// Does this version read a store of format `installed` (ADR 0048)?
    pub fn reads(&self, installed: u32) -> bool {
        let state = self.state.unwrap_or(DEFAULT_STATE);
        reads_state_of(state, self.reads_state.as_deref()).contains(&installed.max(DEFAULT_STATE))
    }

    /// The file for `host`: its own asset, else the entry's `url`.
    pub fn asset(&self, host: &str) -> Option<Asset> {
        if let Some(a) = self.assets.get(host) {
            return Some(a.clone());
        }
        Some(Asset {
            url: self.url.clone()?,
            sha256: self.sha256.clone()?,
        })
    }
}

/// Parse and check a repository index: at most [`MAX_INDEX_ENTRIES`]
/// packages, unique valid names, a valid version, and for each a file
/// (`assets`, or `url` with `sha256`) with a 64-hex SHA-256.
///
/// An index is a superset (ADR 0043): an entry whose `kind` this build does not
/// know (a form a newer broker runs) is left out and logged, never read as
/// another form and never a reason to refuse the other entries.
pub fn parse_index(bytes: &[u8]) -> Result<Vec<RepoEntry>, IndexError> {
    let mut list: Vec<RepoEntry> = serde_json::from_slice(bytes).map_err(IndexError::Json)?;
    if list.len() > MAX_INDEX_ENTRIES {
        return Err(IndexError::TooMany);
    }
    list.retain(|e| match &e.kind {
        Some(OrUnknown::Unknown(kind)) => {
            tracing::warn!(
                package = %e.name,
                "index: kind {kind:?} is no form this broker runs: left out"
            );
            false
        }
        _ => true,
    });
    let mut seen = HashSet::new();
    for e in &list {
        let bad = |fault: EntryFault| IndexError::Entry {
            name: e.name.clone(),
            fault,
        };
        valid_name(&e.name)?;
        if !seen.insert(e.name.as_str()) {
            return Err(IndexError::Twice(e.name.clone()));
        }
        if !valid_version(&e.version) {
            return Err(bad(EntryFault::Version));
        }
        match (&e.url, &e.sha256) {
            (Some(_), Some(s)) if !wyrm_core::hex::is_hex(s, 32) => {
                return Err(bad(EntryFault::Sha256))
            }
            (Some(_), Some(_)) => {}
            (None, None) if !e.assets.is_empty() => {}
            (None, None) => return Err(bad(EntryFault::NoFile)),
            _ => return Err(bad(EntryFault::UrlWithoutSha256)),
        }
        for (host, a) in &e.assets {
            if host.is_empty() || a.url.is_empty() {
                return Err(bad(EntryFault::Asset));
            }
            if !wyrm_core::hex::is_hex(&a.sha256, 32) {
                return Err(bad(EntryFault::Sha256));
            }
        }
    }
    Ok(list)
}

/// `url` of an index entry as fetched: absolute as it is, otherwise
/// relative to the index's directory (a repository moves as a whole). A
/// relative URL may not leave that directory.
pub fn resolve(index_url: &str, url: &str) -> Result<String, ResolveError> {
    use wyrm_core::weburl::{Url, UrlError};
    match Url::parse(url) {
        // absolute: fetched as it is (the fetch checks it)
        Ok(_) => return Ok(url.to_owned()),
        Err(UrlError::NoScheme) => {}
        Err(error) => {
            return Err(ResolveError::Url {
                url: url.to_owned(),
                error,
            })
        }
    }
    if url.starts_with('/')
        || url.contains('\\')
        || url.contains('?')
        || url
            .split('/')
            .any(|s| s.is_empty() || s == "." || s == "..")
    {
        return Err(ResolveError::Outside(url.to_owned()));
    }
    let base = Url::parse(index_url)
        .ok()
        .and_then(|u| {
            let (dir, _) = u.path.rsplit_once('/')?;
            Some(format!("{}://{}{dir}/", u.scheme, u.authority))
        })
        .ok_or_else(|| ResolveError::NoDirectory {
            index_url: index_url.to_owned(),
            url: url.to_owned(),
        })?;
    Ok(format!("{base}{url}"))
}

/// A file of a package: its path in the zip, contents and unix mode.
#[derive(Debug, Clone)]
pub struct PackFile {
    pub path: String,
    pub data: Vec<u8>,
    pub mode: u32,
}

/// A package zip: `manifest` (checked) at the root, then `files` in path
/// order, every entry dated 1980-01-01, so the same input gives the same
/// bytes (and SHA-256).
pub fn pack(manifest: &Manifest, files: &[PackFile]) -> Result<Vec<u8>, PackageError> {
    use zip::write::SimpleFileOptions;
    manifest.check()?;
    let mut sorted: Vec<&PackFile> = files.iter().collect();
    sorted.sort_by(|a, b| a.path.cmp(&b.path));
    if sorted.windows(2).any(|w| w[0].path == w[1].path)
        || sorted.iter().any(|f| f.path == MANIFEST)
    {
        return Err(PackageError::FileTwice);
    }
    let json = serde_json::to_string_pretty(manifest).map_err(PackageError::Encode)? + "\n";
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = |mode: u32| {
        SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .last_modified_time(zip::DateTime::default())
            .unix_permissions(mode)
    };
    let mut put = |path: &str, data: &[u8], mode: u32| -> Result<(), PackageError> {
        w.start_file(path, opt(mode)).map_err(PackageError::Write)?;
        w.write_all(data).map_err(PackageError::Io)
    };
    put(MANIFEST, json.as_bytes(), 0o644)?;
    for f in sorted {
        put(&f.path, &f.data, f.mode)?;
    }
    let bytes = w.finish().map_err(PackageError::Write)?.into_inner();
    if bytes.len() > MAX_ZIP {
        return Err(PackageError::TooLarge);
    }
    Ok(bytes)
}

/// The manifest of a package zip, checked.
pub fn read_manifest(zip: &[u8]) -> Result<Manifest, PackageError> {
    let mut a = zip::ZipArchive::new(Cursor::new(zip)).map_err(PackageError::Zip)?;
    let f = a.by_name(MANIFEST).map_err(|_| PackageError::NoManifest)?;
    let mut text = String::new();
    f.take(MAX_MANIFEST)
        .read_to_string(&mut text)
        .map_err(|error| PackageError::ReadManifest { error })?;
    let m: Manifest =
        serde_json::from_str(&text).map_err(|error| PackageError::Manifest { error })?;
    m.check()?;
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(name: &str) -> Manifest {
        Manifest {
            host: None,
            state: None,
            reads_state: None,
            name: name.into(),
            version: "1.2.0".into(),
            description: "a link".into(),
            wyrm_link: crate::LINK_PROTOCOL,
            kind: PackageForm::Process,
            entries: [("linux-x86_64".to_owned(), "bin/linux-x86_64/run".to_owned())].into(),
            args: vec![],
            entry: None,
            requester: vec![Grant {
                path: "wy/{site}/downstream/mock".into(),
                level: wyrm_core::Perm::Read,
            }],
            world: None,
            capabilities: None,
        }
    }

    fn app(caps: Capabilities) -> Manifest {
        Manifest {
            host: None,
            state: None,
            reads_state: None,
            name: "acme".into(),
            version: "1.0.0".into(),
            description: String::new(),
            wyrm_link: crate::LINK_PROTOCOL,
            kind: PackageForm::Wasm,
            entries: BTreeMap::new(),
            args: vec![],
            entry: Some("acme.wasm".into()),
            requester: vec![],
            world: Some(PackageWorld::App),
            capabilities: Some(caps),
        }
    }

    #[test]
    fn capabilities_bounds_and_kinds() {
        let ok = Capabilities {
            net: vec!["10.0.0.0/8:502".into()],
            store_mb: Some(64),
            memory_mb: Some(512),
            call_ms: Some(10_000),
            serial: Some(2),
        };
        assert!(app(ok.clone()).check().is_ok());
        assert!(app(Capabilities::default()).check().is_ok());
        assert_eq!(
            Capabilities::default().describe(),
            "net none, store 1 MiB, memory 64 MiB, call 2000 ms"
        );
        assert!(ok.describe().ends_with("call 10000 ms, 2 serial ports"));
        for (caps, field) in [
            (
                Capabilities {
                    serial: Some(3),
                    ..ok.clone()
                },
                "serial 3",
            ),
            (
                Capabilities {
                    store_mb: Some(65),
                    ..ok.clone()
                },
                "store_mb 65",
            ),
            (
                Capabilities {
                    memory_mb: Some(0),
                    ..ok.clone()
                },
                "memory_mb 0",
            ),
            (
                Capabilities {
                    memory_mb: Some(513),
                    ..ok.clone()
                },
                "memory_mb 513",
            ),
            (
                Capabilities {
                    call_ms: Some(0),
                    ..ok.clone()
                },
                "call_ms 0",
            ),
            (
                Capabilities {
                    call_ms: Some(10_001),
                    ..ok.clone()
                },
                "call_ms 10001",
            ),
            (
                Capabilities {
                    net: vec!["a:1,b:2".into()],
                    ..ok.clone()
                },
                "capabilities.net",
            ),
            (
                Capabilities {
                    net: vec!["host".into()],
                    ..ok.clone()
                },
                "capabilities.net",
            ),
        ] {
            let err = app(caps).check().unwrap_err().to_string();
            assert!(err.contains(field), "{field}: {err}");
        }
        // world belongs to wasm packages; capabilities to an app, WASM or process
        let mut m = process("acme");
        m.capabilities = Some(Capabilities {
            store_mb: Some(4),
            ..Capabilities::default()
        });
        assert!(m.check().is_ok());
        m.capabilities = Some(Capabilities {
            store_mb: Some(65),
            ..Capabilities::default()
        });
        assert!(m.check().unwrap_err().to_string().contains("store_mb"));
        let mut m = process("acme");
        m.world = Some(PackageWorld::App);
        assert!(m.check().unwrap_err().to_string().contains("world"));
        let mut m = app(Capabilities::default());
        m.world = Some(PackageWorld::Driver);
        assert!(m.check().unwrap_err().to_string().contains("\"driver\""));
        m.capabilities = None;
        assert!(m.check().is_ok());
        // a world that is none of the set does not parse (review T5: it was a `String`
        // checked against two lists)
        let with = |k: &str, v: &str| {
            let mut j = serde_json::to_value(app(Capabilities::default())).unwrap();
            j[k] = serde_json::Value::from(v);
            serde_json::from_value::<Manifest>(j).map_err(|e| e.to_string())
        };
        assert!(with("world", "flow")
            .unwrap_err()
            .contains("app, driver, point"));
        // an app world with its version (ADR 0030), and capabilities with it
        for w in [
            "wyrm:app@0.1.0",
            "wyrm:app@0.2.0",
            "wyrm:app@0.3.0",
            "wyrm:app@0.4.0",
        ] {
            let m = with("world", w).unwrap();
            assert!(m.world.is_some_and(PackageWorld::is_app), "{w}");
            assert!(m.check().is_ok(), "{w}");
        }
        assert!(with("world", "wyrm:app@9.9.9")
            .unwrap_err()
            .contains("wyrm:app@0.4.0"));
        // a manifest keeps its text: kind and world write back as they were read
        let text = serde_json::to_string(&app(Capabilities::default())).unwrap();
        assert!(text.contains(r#""kind":"wasm""#) && text.contains(r#""world":"app""#));
        let back: Manifest = serde_json::from_str(&text).unwrap();
        assert_eq!(serde_json::to_string(&back).unwrap(), text);
        // unknown capability fields are refused (`limits` is flat here)
        let text = r#"{"name":"a","version":"1","wyrm_link":1,"kind":"wasm","entry":"a.wasm",
            "capabilities":{"limits":{"call_ms":5}}}"#;
        assert!(serde_json::from_str::<Manifest>(text).is_err());
        // a package asks for a number of serial ports, never for a path (ADR 0086)
        for bad in [
            r#""/dev/ttyUSB0""#,
            r#"["/dev/ttyUSB0"]"#,
            r#""a=/dev/ttyUSB0""#,
            "-1",
        ] {
            let text = format!(
                r#"{{"name":"a","version":"1","wyrm_link":1,"kind":"wasm","entry":"a.wasm",
                "capabilities":{{"serial":{bad}}}}}"#
            );
            assert!(serde_json::from_str::<Manifest>(&text).is_err(), "{bad}");
        }
    }

    #[test]
    fn manifest_checks() {
        assert!(process("acme").check().is_ok());
        assert!(process(".sites")
            .check()
            .unwrap_err()
            .to_string()
            .contains("name"));
        let mut m = process("acme");
        m.version = "1 0".into();
        assert!(m.check().unwrap_err().to_string().contains("version"));
        let mut m = process("acme");
        m.wyrm_link += 1;
        assert!(m.check().unwrap_err().to_string().contains("protocol"));
        let mut m = process("acme");
        m.entries.clear();
        assert!(m.check().unwrap_err().to_string().contains("entries"));
        let mut j = serde_json::to_value(process("acme")).unwrap();
        j["kind"] = serde_json::Value::from("jar");
        let e = serde_json::from_value::<Manifest>(j)
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("package kind: unknown name \"jar\" (one of process, wasm)"),
            "{e}"
        );
        // unknown fields are refused
        let text = r#"{"name":"a","version":"1","wyrm_link":1,"kind":"wasm","entry":"a.wasm","entyr":"x"}"#;
        assert!(serde_json::from_str::<Manifest>(text).is_err());
        // a requester grant's level is a level by its spec name, written back as it was read
        for level in ["none", "list", "read", "write", "config"] {
            let text = format!(r#"{{"path":"wy/{{site}}/downstream/m","level":"{level}"}}"#);
            let g: Grant = serde_json::from_str(&text).unwrap();
            assert_eq!(g.level.name(), level);
            assert_eq!(serde_json::to_string(&g).unwrap(), text);
        }
        for bad in ["READ", "admin", ""] {
            let text = format!(r#"{{"path":"wy/{{site}}/downstream/m","level":"{bad}"}}"#);
            assert!(serde_json::from_str::<Grant>(&text).is_err(), "{bad}");
        }
    }

    /// ADR 0048: `state` (default 1) and `reads_state` (default `[state]`).
    #[test]
    fn store_format() {
        let m = process("acme");
        assert_eq!((m.state(), m.reads_state()), (1, vec![1]));
        // a package that names neither packs as before
        assert!(!serde_json::to_string(&m).unwrap().contains("state"));
        let mut m = process("acme");
        m.state = Some(3);
        assert_eq!(m.reads_state(), vec![3]);
        assert!(m.check().is_ok());
        m.reads_state = Some(vec![2, 3]);
        assert!(m.check().is_ok());
        let text = serde_json::to_string(&m).unwrap();
        assert_eq!(serde_json::from_str::<Manifest>(&text).unwrap(), m);
        for (state, reads, what) in [
            (Some(0), None, "state"),
            (Some(3), Some(vec![]), "reads_state"),
            (Some(3), Some(vec![0, 3]), "reads_state"),
            (Some(3), Some(vec![1, 2]), "own state"),
            (None, Some(vec![2]), "own state"),
            (Some(2), Some((1..=33).collect()), "reads_state"),
        ] {
            let mut m = process("acme");
            (m.state, m.reads_state) = (state, reads);
            let e = m.check().unwrap_err().to_string();
            assert!(e.contains(what), "{what}: {e}");
        }
        // the index says the same for a broker that has not fetched the zip
        let mut e = RepoEntry::default();
        assert!(e.reads(1) && e.reads(0) && !e.reads(2));
        e.state = Some(3);
        assert!(e.reads(3) && !e.reads(1));
        e.reads_state = Some(vec![1, 2, 3]);
        assert!(e.reads(1) && e.reads(2));
    }

    #[test]
    fn pack_is_reproducible_and_reads_back() {
        let files = vec![
            PackFile {
                path: "bin/linux-x86_64/run".into(),
                data: b"#!".to_vec(),
                mode: 0o755,
            },
            PackFile {
                path: "README".into(),
                data: b"hi".to_vec(),
                mode: 0o644,
            },
        ];
        let a = pack(&process("acme"), &files).unwrap();
        let mut rev = files.clone();
        rev.reverse();
        let b = pack(&process("acme"), &rev).unwrap();
        assert_eq!(a, b, "same bytes whatever the order");
        assert_eq!(read_manifest(&a).unwrap(), process("acme"));
        let mut twice = files.clone();
        twice.push(files[0].clone());
        assert!(pack(&process("acme"), &twice).is_err());
        assert!(pack(&process(".x"), &files).is_err(), "checked first");
    }

    #[test]
    fn index_assets_and_legacy() {
        let sha = "a".repeat(64);
        let text = format!(
            r#"[{{"name":"acme","version":"1.0.0","assets":{{"linux-x86_64":{{"url":"acme/1.0.0/acme-linux.zip","sha256":"{sha}"}}}}}},
               {{"name":"reg","version":"1.0.0","url":"https://r/reg.zip","sha256":"{sha}"}}]"#
        );
        let list = parse_index(text.as_bytes()).unwrap();
        assert_eq!(
            list[0].asset("linux-x86_64").unwrap().url,
            "acme/1.0.0/acme-linux.zip"
        );
        assert_eq!(
            list[0].asset("macos-aarch64"),
            None,
            "no build for that host"
        );
        assert_eq!(
            list[1].asset("macos-aarch64").unwrap().url,
            "https://r/reg.zip"
        );
        for bad in [
            format!(
                r#"[{{"name":"a","version":"1","url":"u","sha256":"{sha}"}},{{"name":"a","version":"1","url":"u","sha256":"{sha}"}}]"#
            ),
            r#"[{"name":"a","version":"1"}]"#.to_owned(),
            r#"[{"name":"a","version":"1","url":"u"}]"#.to_owned(),
            r#"[{"name":"a","version":"1","assets":{"linux-x86_64":{"url":"u","sha256":"xx"}}}]"#
                .to_owned(),
        ] {
            assert!(parse_index(bad.as_bytes()).is_err(), "{bad}");
        }
    }

    /// The resolver before review S4, kept to compare.
    fn old_resolve(index_url: &str, url: &str) -> Result<String, String> {
        if url.contains("://") {
            return Ok(url.to_owned());
        }
        if url.starts_with('/')
            || url.contains('\\')
            || url.contains('?')
            || url
                .split('/')
                .any(|s| s.is_empty() || s == "." || s == "..")
        {
            return Err(format!("{url:?}: a relative url inside the repository"));
        }
        let base = match index_url.rfind('/') {
            Some(i) if i > index_url.find("://").map_or(0, |s| s + 2) => &index_url[..=i],
            _ => {
                return Err(format!(
                    "{index_url}: no directory to resolve {url:?} against"
                ))
            }
        };
        Ok(format!("{base}{url}"))
    }

    /// Review S4: every URL the old resolver took resolves the same; what it refused
    /// stays refused.
    #[test]
    fn urls_resolve_as_before() {
        for (idx, url) in [
            (
                "https://repo.example/wyrm/index.json",
                "acme/1.0.0/acme.zip",
            ),
            ("https://repo.example/wyrm/index.json", "https://cdn/x.zip"),
            ("https://repo.example/index.json", "a.zip"),
            ("http://127.0.0.1:8080/r/index.json", "a/b.zip"),
            ("https://repo.example:8443/a/b/", "c.zip"),
        ] {
            assert_eq!(
                resolve(idx, url).map_err(|e| e.to_string()),
                old_resolve(idx, url),
                "{idx} {url}"
            );
        }
        for (idx, url) in [
            ("https://repo.example/w/index.json", "/etc/x"),
            ("https://repo.example/w/index.json", "../x.zip"),
            ("https://repo.example/w/index.json", "a//b"),
            ("https://repo.example/w/index.json", "a?b"),
            ("https://repo.example", "x.zip"),
            ("https://repo.example/w/index.json", "a\\b"),
        ] {
            assert!(old_resolve(idx, url).is_err(), "old took {url}");
            assert!(resolve(idx, url).is_err(), "{url}");
        }
        // refused now, passed on before: a malformed absolute URL
        assert!(old_resolve("https://r/i.json", "https://u:p@cdn/x.zip").is_ok());
        assert!(resolve("https://r/i.json", "https://u:p@cdn/x.zip").is_err());
    }

    /// A component's world against the manifest's, typed (review of #127: it was compared
    /// as text, `starts_with("wyrm:app@")`).
    #[test]
    fn worlds_admit_their_components() {
        use PackageWorld::*;
        for v in ["0.1.0", "0.2.0", "0.3.0", "0.4.0"] {
            let w = PackageWorld::of_app_version(v).unwrap();
            assert_eq!(w.name(), format!("wyrm:app@{v}"));
            assert!(App.admits(w) && w.admits(w) && w.plain() == App);
        }
        assert_eq!(PackageWorld::of_app_version("9.9.9"), None);
        assert!(!App030.admits(App010) && !App030.admits(App) && !App.admits(Driver));
        assert!(Driver.admits(Driver) && !Point.admits(App) && !Driver.admits(App030));
    }

    /// Review of #127: an entry of a form this build does not know is left out; the other
    /// entries are read (before, the whole index was refused, and with it every install
    /// from the repository and the catalog). A kind that is not text still refuses it.
    #[test]
    fn an_entry_of_an_unknown_kind_is_left_out() {
        let sha = "a".repeat(64);
        let text = format!(
            r#"[{{"name":"a","version":"1","url":"a.zip","sha256":"{sha}","kind":"wasm"}},
                {{"name":"b","version":"1","url":"b.zip","sha256":"{sha}","kind":"jvm"}},
                {{"name":"c","version":"1","url":"c.zip","sha256":"{sha}"}}]"#
        );
        let list = parse_index(text.as_bytes()).unwrap();
        let names: Vec<&str> = list.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["a", "c"]);
        assert_eq!(list[0].kind, Some(OrUnknown::Known(PackageForm::Wasm)));
        let bad =
            format!(r#"[{{"name":"a","version":"1","url":"a.zip","sha256":"{sha}","kind":1}}]"#);
        assert!(parse_index(bad.as_bytes()).is_err());
    }

    #[test]
    fn relative_urls_stay_in_the_repository() {
        let idx = "https://repo.example/wyrm/index.json";
        assert_eq!(
            resolve(idx, "acme/1.0.0/acme.zip").unwrap(),
            "https://repo.example/wyrm/acme/1.0.0/acme.zip"
        );
        assert_eq!(
            resolve(idx, "https://cdn/x.zip").unwrap(),
            "https://cdn/x.zip"
        );
        for bad in ["/etc/x", "../x.zip", "a//b", "a/./b", "a?b"] {
            assert!(resolve(idx, bad).is_err(), "{bad}");
        }
        assert!(resolve("https://repo.example", "x.zip").is_err());
    }

    #[test]
    fn hosts() {
        assert_eq!(
            host_of_triple("aarch64-apple-darwin"),
            Some("macos-aarch64")
        );
        assert_eq!(
            host_of_triple("x86_64-unknown-linux-musl"),
            Some("linux-x86_64")
        );
        assert_eq!(
            host_of_triple("aarch64-unknown-linux-gnu"),
            Some("linux-aarch64")
        );
        assert_eq!(host_of_triple("x86_64-apple-darwin"), Some("macos-x86_64"));
        // 32-bit ARM by level: `consts::ARCH` says `arm` for both
        assert_eq!(
            host_of_triple("armv7-unknown-linux-musleabihf"),
            Some("linux-armv7")
        );
        assert_eq!(
            host_of_triple("arm-unknown-linux-musleabihf"),
            Some("linux-armv6")
        );
        assert_eq!(
            host_of_triple("riscv64gc-unknown-linux-musl"),
            Some("linux-riscv64")
        );
        assert_eq!(host_of_triple("armv5te-unknown-linux-musleabi"), None);
        assert_eq!(host_of_triple("aarch64-linux-android"), None);
        assert_eq!(host_of_triple("x86_64-pc-windows-msvc"), None);
        assert_eq!(host_of_triple("wasm32-wasip2"), None);
        assert!(platform().contains('-'));
        // this build's host, from its target triple
        if let Some(h) = host_of_triple(wyrm_core::BUILD_TARGET) {
            assert_eq!(platform(), h);
        }
    }
}
