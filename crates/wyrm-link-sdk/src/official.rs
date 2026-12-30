//! The official links manifest (ADR 0043): `links/official.json`, the one
//! checked-in list of the links this project releases, and the repository
//! index (ADR 0021) made from it.
//!
//! The manifest states intent: which links are official, in which forms and
//! at which version. It holds no URL of a file and no hash. The release job
//! builds the packages and [`Official::index`] writes the index with their
//! URLs and SHA-256; a broker reads that index like any other repository.
//! The broker also carries the manifest it was built with (`wyrm-admin`
//! embeds it), so it knows the title and category of its built-in drivers
//! with no network.

use crate::package::{self, Asset, HostGrants, Manifest, PackageForm, RepoEntry};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// `format` of the manifest.
pub const FORMAT: &str = "wyrm-official-links/1";
/// The index file among the assets of a release.
pub const INDEX_FILE: &str = "links-index.json";
/// The release that always holds the current index (its one asset is
/// replaced by each links release); the packages stay in their own release.
pub const INDEX_TAG: &str = "links-index";
/// `packages.repository` value that means [`Official::index_url`].
pub const KEYWORD: &str = "official";
/// The manifest's place in the workspace.
pub const PATH: &str = "links/official.json";
wyrm_core::name_enum! {
    /// Hosts a process package can be built for ([`package::host_of_triple`]).
    pub enum Host as "official host" without codec {
        LinuxAarch64 => "linux-aarch64",
        LinuxArmv6 => "linux-armv6",
        LinuxArmv7 => "linux-armv7",
        LinuxX86_64 => "linux-x86_64",
        MacosAarch64 => "macos-aarch64",
        MacosX86_64 => "macos-x86_64",
    }
}

/// What is wrong with one link of the manifest.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum LinkFault {
    #[error("twice")]
    Twice,
    #[error("{what} {text:?}: 1 to {max} bytes, one line")]
    Text {
        what: &'static str,
        text: String,
        max: usize,
    },
    #[error("crate: required")]
    NoCrate,
    #[error("version {0:?}")]
    Version(String),
    #[error("min_broker {0:?}: major.minor.patch")]
    MinBroker(String),
    #[error("no form: builtin, wasm or process")]
    NoForm,
    #[error("prefer: it has no such form")]
    Prefer,
    #[error("wasm_lacks: names of connection kinds, of a link with both package forms")]
    WasmLacks,
    #[error("a process form needs `hosts`")]
    NoHosts,
    #[error("package: {0}")]
    Package(#[source] package::NameError),
    #[error("package {0} twice in the manifest")]
    PackageTwice(String),
    #[error("builtin: {0}")]
    Builtin(#[source] package::NameError),
    #[error("driver {0} twice in the manifest")]
    DriverTwice(String),
}

/// What is wrong with one built zip against the manifest.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum BuiltFault {
    #[error("package {0} is not in the manifest")]
    NotInManifest(String),
    #[error("kind {have}, the manifest says {want}")]
    Kind {
        have: PackageForm,
        want: PackageForm,
    },
    #[error("version {have}, the manifest says {want}")]
    Version { have: String, want: String },
    #[error("link protocol {have}, the manifest says {want}")]
    Protocol { have: u32, want: u32 },
    #[error("state {state} reads {reads:?}, {file} says state {its_state} reads {its_reads:?}")]
    State {
        state: u32,
        reads: Vec<u32>,
        /// The first zip of the same form.
        file: String,
        its_state: u32,
        its_reads: Vec<u32>,
    },
    #[error("host grants {have:?}, the manifest says {want:?}")]
    Grants {
        have: Vec<String>,
        want: Vec<String>,
    },
    #[error("host {0} is not official")]
    Host(String),
}

/// Why the official manifest, or an index made from it, is refused.
#[derive(Debug, thiserror::Error)]
pub enum OfficialError {
    #[error("manifest: {0}")]
    Json(#[source] serde_json::Error),
    #[error("manifest: format {format:?}, not {}", FORMAT)]
    Format { format: String },
    #[error("manifest: releases {0:?}: an https URL without a trailing '/'")]
    Releases(String),
    #[error("manifest: host {host:?}: one of {}, once", Host::NAMES.join(", "))]
    Host { host: String },
    #[error("manifest: id: {0}")]
    Id(#[source] package::NameError),
    #[error("manifest: {id}: {fault}")]
    Link { id: String, fault: LinkFault },
    #[error("{file}: {fault}")]
    Built { file: String, fault: BuiltFault },
    #[error("{0}: no zip of the wasm form")]
    NoWasmZip(String),
    #[error("{0}: more than one zip of the wasm form")]
    ManyWasmZips(String),
    #[error("{name}: more than one zip for {host}")]
    ManyZipsForHost { name: String, host: String },
    #[error("{name}: no zip for {host}")]
    NoZipForHost { name: String, host: String },
    /// The index could not be written as JSON.
    #[error("{0}")]
    Encode(#[source] serde_json::Error),
    /// The index a broker would read does not pass its check.
    #[error("{0}")]
    Index(#[from] package::IndexError),
}

const MAX_TITLE: usize = 64;
const MAX_SUMMARY: usize = 200;

wyrm_core::name_enum! {
    /// The category of a link type (ADR 0043), and with it the direction of
    /// its data (ADR 0056): the names as `links/official.json` writes them.
    pub enum Category as "link category" {
        /// Devices and systems the site reads and writes.
        Equipment => "Equipment",
        /// Cloud and IoT platforms the site's values go to (the `uplink-<platform>` links).
        Platforms => "Platforms",
        /// Databases the site's history goes to.
        HistorySync => "History sync",
        /// File stores: backups go out, files are read.
        FileStores => "File stores",
        /// Chat platforms: notices go out, commands come in.
        Messaging => "Messaging",
        /// Services inside the site (scheduler, alarms, queries, the agent).
        Apps => "Apps",
        /// Links for tests and demos.
        Test => "Test",
    }
}

wyrm_core::name_enum! {
    /// Where a link's data goes (ADR 0056).
    pub enum Direction as "link direction" {
        /// Into the site: a device, a system the site reads.
        In => "in",
        /// Out of the site: a platform, a database far away.
        Out => "out",
        /// Both ways as its main use.
        Both => "both",
        /// Inside the site.
        Site => "site",
    }
}

impl Category {
    /// The direction of the links of this category.
    pub fn direction(self) -> Direction {
        match self {
            Category::Equipment | Category::Test => Direction::In,
            Category::Platforms | Category::HistorySync => Direction::Out,
            Category::FileStores | Category::Messaging => Direction::Both,
            Category::Apps => Direction::Site,
        }
    }
}

impl Direction {
    /// A way data leaves the site: listed under `sys/upstream` (ADR 0056).
    pub fn is_output(self) -> bool {
        matches!(self, Direction::Out | Direction::Both)
    }

    /// The direction of a category as a repository index wrote it: one this
    /// build does not know, or none, is `in` (never an output it cannot place).
    pub fn of(category: Option<&wyrm_core::named::OrUnknown<Category>>) -> Direction {
        category
            .and_then(wyrm_core::named::OrUnknown::known)
            .map_or(Direction::In, Category::direction)
    }
}

/// `links/official.json`. Unknown fields are refused.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Official {
    pub format: String,
    /// The releases of the project, `https://github.com/<owner>/<repo>/releases`:
    /// the index is `<releases>/download/links-index/links-index.json`, a
    /// package of release `<tag>` is `<releases>/download/<tag>/<file>`.
    pub releases: String,
    /// Hosts every process form is built for (`<os>-<arch>`).
    pub hosts: Vec<String>,
    pub links: Vec<OfficialLink>,
}

/// One official link.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfficialLink {
    /// The link's name in lists: a key segment, unique.
    pub id: String,
    /// The workspace crate it is built from.
    #[serde(rename = "crate")]
    pub krate: String,
    pub title: String,
    pub summary: String,
    pub category: Category,
    /// The crate's version (checked by `wyr repo check`).
    pub version: String,
    /// The link protocol its packages are built for.
    pub wyrm_link: u32,
    /// The oldest broker that runs it, `major.minor.patch`.
    pub min_broker: String,
    /// Its app is told its place (`wyrm_link_api::App::PLACE`): the broker says it to the
    /// component, which cannot ask.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub place: bool,
    /// What its process form needs of the host (ADR 0085), as its manifest names it. The
    /// list a broker carries is what an official link gets when no person is there to ask.
    #[serde(default, skip_serializing_if = "HostGrants::is_empty")]
    pub host: HostGrants,
    /// The oldest broker that runs its component, when that is a newer one than `min_broker`
    /// (ADR 0086).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wasm_min_broker: Option<String>,
    /// The form that a link of this driver gets when nobody names a package. Absent: the
    /// component, where there is one (ADR 0083, 0086).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefer: Option<PackageForm>,
    /// The connection kinds that only the process form has (ADR 0086). The index says them in the
    /// description of the component.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wasm_lacks: Vec<String>,
    pub forms: Forms,
}

impl OfficialLink {
    /// The package that is this link's driver, by [`prefer`](Self::prefer).
    pub fn package(&self) -> Option<&str> {
        let (wasm, process) = (self.forms.wasm.as_deref(), self.forms.process.as_deref());
        match self.prefer {
            Some(PackageForm::Process) => process.or(wasm),
            Some(PackageForm::Wasm) | None => wasm.or(process),
        }
    }

    /// Its package `name`, as the manifest has it.
    pub fn form_named(&self, name: &str) -> Option<&str> {
        let forms = [&self.forms.wasm, &self.forms.process];
        forms
            .into_iter()
            .filter_map(|f| f.as_deref())
            .find(|f| *f == name)
    }
}

/// The forms a link ships in; at least one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Forms {
    /// A driver compiled into `wyrmd`: its name in `sys/links` ▸ `install`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub builtin: Option<String>,
    /// A WASM package (one file for every host): its package name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wasm: Option<String>,
    /// A process package (one file per host): its package name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub process: Option<String>,
}

impl Forms {
    /// `builtin`, `wasm`, `process`, those present.
    pub fn names(&self) -> Vec<&'static str> {
        [
            ("builtin", &self.builtin),
            ("wasm", &self.wasm),
            ("process", &self.process),
        ]
        .into_iter()
        .filter_map(|(n, f)| f.as_ref().map(|_| n))
        .collect()
    }
}

/// A package zip that was built: its file name, manifest and SHA-256.
#[derive(Debug, Clone)]
pub struct Built {
    pub file: String,
    pub manifest: Manifest,
    pub sha256: String,
}

fn text(what: &'static str, v: &str, max: usize) -> Result<(), LinkFault> {
    if v.trim().is_empty() || v.len() > max || v.chars().any(char::is_control) || v.trim() != v {
        return Err(LinkFault::Text {
            what,
            text: v.to_owned(),
            max,
        });
    }
    Ok(())
}

/// `1`, `1.2` or `1.2.3` as numbers; a suffix after `-` or `+` is dropped.
fn triple(v: &str) -> Option<[u64; 3]> {
    let core = v.split(['-', '+']).next()?;
    let mut out = [0; 3];
    let mut n = 0;
    for part in core.split('.') {
        *out.get_mut(n)? = part.parse().ok()?;
        n += 1;
    }
    (n > 0).then_some(out)
}

/// `have` is `min` or newer. A version that is not numbers is not.
pub fn version_at_least(have: &str, min: &str) -> bool {
    matches!((triple(have), triple(min)), (Some(h), Some(m)) if h >= m)
}

/// `min_broker` is a version [`version_at_least`] can compare.
pub fn valid_min_broker(v: &str) -> bool {
    triple(v).is_some() && package::valid_version(v)
}

/// Parse and check a manifest.
pub fn parse(bytes: &[u8]) -> Result<Official, OfficialError> {
    let o: Official = serde_json::from_slice(bytes).map_err(OfficialError::Json)?;
    if o.format != FORMAT {
        return Err(OfficialError::Format { format: o.format });
    }
    let https =
        wyrm_core::weburl::HttpUrl::parse(&o.releases, wyrm_core::weburl::SchemeCase::Lower)
            .is_ok_and(|u| u.tls && u.url.query.is_none() && u.url.fragment.is_none());
    if !https || o.releases.ends_with('/') {
        return Err(OfficialError::Releases(o.releases));
    }
    let mut hosts = HashSet::new();
    for h in &o.hosts {
        if Host::from_name(h).is_none() || !hosts.insert(h.as_str()) {
            return Err(OfficialError::Host { host: h.clone() });
        }
    }
    let (mut ids, mut names, mut drivers) = (HashSet::new(), HashSet::new(), HashSet::new());
    for l in &o.links {
        let bad = |fault: LinkFault| OfficialError::Link {
            id: l.id.clone(),
            fault,
        };
        package::valid_name(&l.id).map_err(OfficialError::Id)?;
        if !ids.insert(l.id.as_str()) {
            return Err(bad(LinkFault::Twice));
        }
        text("title", &l.title, MAX_TITLE).map_err(bad)?;
        text("summary", &l.summary, MAX_SUMMARY).map_err(bad)?;
        if l.krate.is_empty() {
            return Err(bad(LinkFault::NoCrate));
        }
        if !package::valid_version(&l.version) {
            return Err(bad(LinkFault::Version(l.version.clone())));
        }
        if !valid_min_broker(&l.min_broker) {
            return Err(bad(LinkFault::MinBroker(l.min_broker.clone())));
        }
        if let Some(v) = l.wasm_min_broker.as_ref().filter(|v| !valid_min_broker(v)) {
            return Err(bad(LinkFault::MinBroker(v.clone())));
        }
        let preferred = match l.prefer {
            Some(PackageForm::Process) => l.forms.process.is_some(),
            Some(PackageForm::Wasm) => l.forms.wasm.is_some(),
            None => true,
        };
        if !preferred {
            return Err(bad(LinkFault::Prefer));
        }
        let both = l.forms.wasm.is_some() && l.forms.process.is_some();
        let kind = |k: &String| package::valid_name(k).is_ok();
        if !(l.wasm_lacks.is_empty() || both && l.wasm_lacks.iter().all(kind)) {
            return Err(bad(LinkFault::WasmLacks));
        }
        if l.forms.names().is_empty() {
            return Err(bad(LinkFault::NoForm));
        }
        if l.forms.process.is_some() && o.hosts.is_empty() {
            return Err(bad(LinkFault::NoHosts));
        }
        for name in [&l.forms.wasm, &l.forms.process].into_iter().flatten() {
            package::valid_name(name).map_err(|e| bad(LinkFault::Package(e)))?;
            if !names.insert(name.as_str()) {
                return Err(bad(LinkFault::PackageTwice(name.clone())));
            }
        }
        if let Some(d) = &l.forms.builtin {
            package::valid_name(d).map_err(|e| bad(LinkFault::Builtin(e)))?;
            if !drivers.insert(d.as_str()) {
                return Err(bad(LinkFault::DriverTwice(d.clone())));
            }
        }
    }
    Ok(o)
}

impl Official {
    /// Where a broker reads the official index.
    pub fn index_url(&self) -> String {
        format!("{}/download/{INDEX_TAG}/{INDEX_FILE}", self.releases)
    }

    /// The directory of the files of release `tag`.
    pub fn asset_base(&self, tag: &str) -> String {
        format!("{}/download/{tag}", self.releases)
    }

    /// The link that has built-in driver `driver`.
    pub fn by_driver(&self, driver: &str) -> Option<&OfficialLink> {
        self.links
            .iter()
            .find(|l| l.forms.builtin.as_deref() == Some(driver))
    }

    /// The link that ships package `name`, and its form.
    pub fn by_package(&self, name: &str) -> Option<(&OfficialLink, PackageForm)> {
        self.links.iter().find_map(|l| {
            if l.forms.wasm.as_deref() == Some(name) {
                Some((l, PackageForm::Wasm))
            } else if l.forms.process.as_deref() == Some(name) {
                Some((l, PackageForm::Process))
            } else {
                None
            }
        })
    }

    /// The repository index of this manifest from the packages `built`:
    /// one entry per package form, each file at `<base>/<file>` (`base`
    /// absent: relative to the index, for a mirror). Refused: a zip that is
    /// no form of an official link, a zip of another version, kind or
    /// protocol, a host outside `hosts`, the same file twice. A form or a
    /// host with no zip is refused too, unless `partial` (a local run).
    pub fn index(
        &self,
        built: &[Built],
        base: Option<&str>,
        partial: bool,
    ) -> Result<Vec<RepoEntry>, OfficialError> {
        let url = |file: &str| match base {
            Some(b) => format!("{}/{file}", b.trim_end_matches('/')),
            None => file.to_owned(),
        };
        for b in built {
            if self.by_package(&b.manifest.name).is_none() {
                return Err(OfficialError::Built {
                    file: b.file.clone(),
                    fault: BuiltFault::NotInManifest(b.manifest.name.clone()),
                });
            }
        }
        let mut index = Vec::new();
        for l in &self.links {
            for (form, name) in [
                (PackageForm::Wasm, &l.forms.wasm),
                (PackageForm::Process, &l.forms.process),
            ] {
                let Some(name) = name else { continue };
                let zips: Vec<&Built> = built.iter().filter(|b| &b.manifest.name == name).collect();
                for b in &zips {
                    let m = &b.manifest;
                    let bad = |fault: BuiltFault| OfficialError::Built {
                        file: b.file.clone(),
                        fault,
                    };
                    if m.kind != form {
                        return Err(bad(BuiltFault::Kind {
                            have: m.kind,
                            want: form,
                        }));
                    }
                    if m.version != l.version {
                        return Err(bad(BuiltFault::Version {
                            have: m.version.clone(),
                            want: l.version.clone(),
                        }));
                    }
                    if m.wyrm_link != l.wyrm_link {
                        return Err(bad(BuiltFault::Protocol {
                            have: m.wyrm_link,
                            want: l.wyrm_link,
                        }));
                    }
                    let asks = m.host.clone().unwrap_or_default();
                    if form == PackageForm::Process && asks != l.host {
                        return Err(bad(BuiltFault::Grants {
                            have: asks.in_words(),
                            want: l.host.in_words(),
                        }));
                    }
                    // one entry per form: its hosts write and read the same store format
                    let first = &zips[0].manifest;
                    if (m.state(), m.reads_state()) != (first.state(), first.reads_state()) {
                        return Err(bad(BuiltFault::State {
                            state: m.state(),
                            reads: m.reads_state(),
                            file: zips[0].file.clone(),
                            its_state: first.state(),
                            its_reads: first.reads_state(),
                        }));
                    }
                }
                let mut e = RepoEntry {
                    name: name.clone(),
                    version: l.version.clone(),
                    description: match form {
                        PackageForm::Wasm if !l.wasm_lacks.is_empty() => format!(
                            "{}. Only the package {} has {}",
                            l.summary,
                            l.forms.process.as_deref().unwrap_or_default(),
                            l.wasm_lacks.join(", ")
                        ),
                        _ => l.summary.clone(),
                    },
                    title: l.title.clone(),
                    category: Some(l.category.into()),
                    link: l.id.clone(),
                    kind: Some(form.into()),
                    wyrm_link: Some(l.wyrm_link),
                    min_broker: match form {
                        PackageForm::Wasm => l.wasm_min_broker.clone(),
                        PackageForm::Process => None,
                    }
                    .or_else(|| Some(l.min_broker.clone())),
                    // ADR 0048: what the zips' manifests name
                    state: zips.first().and_then(|b| b.manifest.state),
                    reads_state: zips.first().and_then(|b| b.manifest.reads_state.clone()),
                    ..RepoEntry::default()
                };
                if form == PackageForm::Wasm {
                    match zips.as_slice() {
                        [] if partial => continue,
                        [] => return Err(OfficialError::NoWasmZip(name.clone())),
                        [b] => {
                            e.url = Some(url(&b.file));
                            e.sha256 = Some(b.sha256.clone());
                        }
                        _ => return Err(OfficialError::ManyWasmZips(name.clone())),
                    }
                } else {
                    let mut assets = BTreeMap::new();
                    for b in &zips {
                        for host in b.manifest.entries.keys() {
                            if !self.hosts.contains(host) {
                                return Err(OfficialError::Built {
                                    file: b.file.clone(),
                                    fault: BuiltFault::Host(host.clone()),
                                });
                            }
                            let a = Asset {
                                url: url(&b.file),
                                sha256: b.sha256.clone(),
                            };
                            if assets.insert(host.clone(), a).is_some() {
                                return Err(OfficialError::ManyZipsForHost {
                                    name: name.clone(),
                                    host: host.clone(),
                                });
                            }
                        }
                    }
                    if let Some(h) = self.hosts.iter().find(|h| !assets.contains_key(*h)) {
                        if !partial {
                            return Err(OfficialError::NoZipForHost {
                                name: name.clone(),
                                host: h.clone(),
                            });
                        }
                    }
                    if assets.is_empty() {
                        continue;
                    }
                    e.assets = assets;
                }
                index.push(e);
            }
        }
        index.sort_by(|a, b| a.name.cmp(&b.name));
        // what a broker will read must pass its check
        let text = serde_json::to_vec(&index).map_err(OfficialError::Encode)?;
        package::parse_index(&text)?;
        Ok(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> Official {
        parse(
            br#"{
            "format": "wyrm-official-links/1",
            "releases": "https://github.com/acme/wyrm/releases",
            "hosts": ["linux-x86_64", "macos-aarch64"],
            "links": [
              { "id": "alarm", "crate": "wyrm-link-alarm", "title": "Alarms", "summary": "Alarm records",
                "category": "Apps", "version": "1.2.0", "wyrm_link": 1, "min_broker": "0.1.0",
                "forms": { "wasm": "alarm", "process": "alarm-process" } },
              { "id": "modbus", "crate": "wyrm-link-modbus", "title": "Modbus", "summary": "Modbus devices",
                "category": "Equipment", "version": "1.0.0", "wyrm_link": 1, "min_broker": "0.1.0",
                "forms": { "builtin": "modbus", "process": "modbus" } }
            ] }"#,
        )
        .unwrap()
    }

    #[test]
    fn a_category_says_the_direction_and_an_unknown_one_is_in() {
        use wyrm_core::named::OrUnknown;
        assert_eq!(Category::Equipment.direction(), Direction::In);
        assert_eq!(Category::Platforms.direction(), Direction::Out);
        assert_eq!(Category::HistorySync.direction(), Direction::Out);
        assert_eq!(Category::FileStores.direction(), Direction::Both);
        assert_eq!(Category::Messaging.direction(), Direction::Both);
        assert_eq!(Category::Apps.direction(), Direction::Site);
        assert!(Direction::Both.is_output() && Direction::Out.is_output());
        assert!(!Direction::In.is_output() && !Direction::Site.is_output());
        assert_eq!(
            Direction::of(Some(&OrUnknown::of("History sync"))),
            Direction::Out
        );
        assert_eq!(Direction::of(Some(&OrUnknown::of("Robots"))), Direction::In);
        assert_eq!(Direction::of(None), Direction::In);
        // a manifest with a category this build does not know is refused
        let bad = r#"{ "format": "wyrm-official-links/1",
            "releases": "https://github.com/acme/wyrm/releases", "hosts": [],
            "links": [ { "id": "x", "crate": "x", "title": "X", "summary": "x",
                "category": "Robots", "version": "1.0.0", "wyrm_link": 1, "min_broker": "0.1.0",
                "forms": { "builtin": "x" } } ] }"#;
        assert!(parse(bad.as_bytes()).is_err());
    }

    fn built(name: &str, version: &str, host: Option<&str>) -> Built {
        Built {
            file: match host {
                Some(h) => format!("{name}-{version}-{h}.zip"),
                None => format!("{name}-{version}.zip"),
            },
            manifest: Manifest {
                host: None,
                state: None,
                reads_state: None,
                name: name.into(),
                version: version.into(),
                description: String::new(),
                wyrm_link: 1,
                kind: if host.is_some() {
                    PackageForm::Process
                } else {
                    PackageForm::Wasm
                },
                entries: host
                    .map(|h| (h.to_owned(), format!("bin/{h}/run")))
                    .into_iter()
                    .collect(),
                args: vec![],
                entry: host.is_none().then(|| format!("{name}.wasm")),
                requester: vec![],
                world: None,
                capabilities: None,
            },
            sha256: "a".repeat(64),
        }
    }

    fn all() -> Vec<Built> {
        vec![
            built("alarm", "1.2.0", None),
            built("alarm-process", "1.2.0", Some("linux-x86_64")),
            built("alarm-process", "1.2.0", Some("macos-aarch64")),
            built("modbus", "1.0.0", Some("linux-x86_64")),
            built("modbus", "1.0.0", Some("macos-aarch64")),
        ]
    }

    #[test]
    fn index_from_manifest_and_zips() {
        let o = manifest();
        let base = o.asset_base("v1.0.0");
        let index = o.index(&all(), Some(&base), false).unwrap();
        assert_eq!(
            index.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
            ["alarm", "alarm-process", "modbus"]
        );
        let wasm = &index[0];
        assert_eq!(
            wasm.url.as_deref(),
            Some("https://github.com/acme/wyrm/releases/download/v1.0.0/alarm-1.2.0.zip")
        );
        assert_eq!(
            (
                wasm.title.as_str(),
                wasm.category.as_ref().map(|c| c.name())
            ),
            ("Alarms", Some("Apps"))
        );
        assert_eq!(wasm.description, "Alarm records");
        assert_eq!(
            (wasm.link.as_str(), wasm.kind.as_ref().map(|k| k.name())),
            ("alarm", Some("wasm"))
        );
        assert_eq!(wasm.version, "1.2.0");
        let proc = &index[1];
        assert_eq!(proc.link, "alarm");
        assert_eq!(proc.kind, Some(PackageForm::Process.into()));
        assert_eq!(proc.assets.len(), 2);
        // a mirror: file names beside the index
        let rel = o.index(&all(), None, false).unwrap();
        assert_eq!(rel[0].url.as_deref(), Some("alarm-1.2.0.zip"));
    }

    /// ADR 0086: a person reads before the install what the component does not have.
    #[test]
    fn the_index_says_what_the_component_lacks() {
        let mut o = manifest();
        o.links[0].wasm_lacks = vec!["tcp_connection".into()];
        let o = parse(&serde_json::to_vec(&o).unwrap()).unwrap();
        let index = o.index(&all(), None, false).unwrap();
        assert_eq!(
            index[0].description,
            "Alarm records. Only the package alarm-process has tcp_connection"
        );
        assert_eq!(index[1].description, "Alarm records");
        // one form alone lacks nothing beside the other, and a name is a name
        let mut one = manifest();
        one.links[1].wasm_lacks = vec!["tcp_connection".into()];
        let mut name = manifest();
        name.links[0].wasm_lacks = vec!["a/b".into()];
        for bad in [one, name] {
            let e = parse(&serde_json::to_vec(&bad).unwrap()).unwrap_err();
            assert!(e.to_string().contains("wasm_lacks"), "{e}");
        }
    }

    #[test]
    fn index_refuses_what_the_manifest_does_not_say() {
        let o = manifest();
        let err = |b: Vec<Built>| o.index(&b, None, false).unwrap_err().to_string();
        let mut b = all();
        b.push(built("rogue", "1.0.0", None));
        assert!(err(b).contains("not in the manifest"));
        let mut b = all();
        b[0] = built("alarm", "1.3.0", None);
        assert!(err(b).contains("version 1.3.0"));
        let mut b = all();
        b.remove(4);
        assert!(err(b.clone()).contains("modbus: no zip for macos-aarch64"));
        // a local run may build less
        let part = o.index(&b, None, true).unwrap();
        assert_eq!(part[2].assets.len(), 1);
        let part = o.index(&b[..1], None, true).unwrap();
        assert_eq!(part.len(), 1);
        let mut b = all();
        b.remove(0);
        assert!(err(b).contains("alarm: no zip of the wasm form"));
        let mut b = all();
        b.push(built("modbus", "1.0.0", Some("linux-aarch64")));
        assert!(err(b).contains("not official"));
        let mut b = all();
        b.push(built("modbus", "1.0.0", Some("linux-x86_64")));
        assert!(err(b).contains("more than one zip"));
        // the process form's name with a wasm zip
        let mut b = all();
        b[1] = built("alarm-process", "1.2.0", None);
        assert!(err(b).contains("kind wasm"));
        let mut b = all();
        b[0].manifest.wyrm_link = 2;
        assert!(err(b).contains("link protocol 2"));
    }

    #[test]
    fn manifest_checks() {
        let edit = |from: &str, to: &str| {
            let text = serde_json::to_string(&manifest()).unwrap();
            assert!(text.contains(from), "{from}");
            parse(text.replacen(from, to, 1).as_bytes())
        };
        assert!(edit("\"alarm\"", "\"alarm\"").is_ok());
        for (from, to, why) in [
            ("wyrm-official-links/1", "wyrm-official-links/9", "format"),
            ("https://github.com", "http://github.com", "releases"),
            ("\"linux-x86_64\"", "\"plan9-mips\"", "host"),
            ("\"id\":\"modbus\"", "\"id\":\"alarm\"", "twice"),
            ("\"Alarms\"", "\"\"", "title"),
            ("\"0.1.0\"", "\"soon\"", "min_broker"),
            (
                "{\"wasm\":\"alarm\",\"process\":\"alarm-process\"}",
                "{}",
                "no form",
            ),
            ("\"alarm-process\"", "\"modbus\"", "package modbus twice"),
            ("\"1.2.0\"", "\"1 2\"", "version"),
        ] {
            let e = edit(from, to).unwrap_err().to_string();
            assert!(e.contains(why), "{why}: {e}");
        }
        assert!(parse(br#"{"format":"wyrm-official-links/1","releases":"https://x/r","hosts":[],"links":[],"sha":1}"#).is_err());
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(version_at_least("0.10.0", "0.9.3"));
        assert!(version_at_least("1.0.0", "1"));
        assert!(version_at_least("0.1.0-rc1", "0.1.0"));
        assert!(!version_at_least("0.1.0", "0.2.0"));
        assert!(!version_at_least("next", "0.1.0"));
        assert!(!valid_min_broker("1.2.3.4"));
        assert!(!valid_min_broker(""));
    }
}
