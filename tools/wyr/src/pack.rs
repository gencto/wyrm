//! `wyr link pack` and `wyr repo add` (ADR 0021): a link package from the
//! crate's `Cargo.toml` (`[package.metadata.wyrm-link]`) and a repository
//! directory with its `index.json`, in the SDK's package format.
//!
//! `kind = "wasm"` (ADR 0023): the crate's cdylib built for
//! `wasm32-unknown-unknown` with feature `wasm`, made a component of world
//! `wyrm:app` in-process (`wit-component`), packed with its `capabilities` and its world with
//! the version the component was built for (`wyrm:app@0.4.0`, ADR 0086).
//!
//! `wyr repo check|build|index` ([`official`], ADR 0043): the official links
//! manifest `links/official.json` against the workspace, its packages, its
//! index.

pub(crate) mod official;

use crate::Error;
use clap::Subcommand;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use wyrm_link_sdk::package::{
    self, Asset, Capabilities, Grant, HostGrants, Manifest, PackFile, PackageForm, PackageWorld,
    RepoEntry,
};
use wyrm_wasm_host::ComponentWorld;

/// The target a `wasm` crate is built for.
const WASM_TARGET: &str = "wasm32-unknown-unknown";

#[derive(Subcommand, Debug)]
pub enum LinkCmd {
    /// Build the link's release binary and write one package zip per host,
    /// `<name>-<version>-<host>.zip`; for `kind = "wasm"`, build the crate
    /// as a component and write `<name>-<version>.zip`; or pack a prebuilt
    /// WASM component.
    Pack {
        /// The link crate's Cargo.toml.
        #[arg(long, default_value = "Cargo.toml")]
        manifest_path: PathBuf,
        /// The crate, when the manifest is a workspace's.
        #[arg(short, long)]
        package: Option<String>,
        /// Rust target triples to build for (one zip each); the host when
        /// none.
        #[arg(long = "target")]
        targets: Vec<String>,
        /// Use the binaries built before, without `cargo build`.
        #[arg(long)]
        no_build: bool,
        /// Build with `cargo zigbuild` (cargo-zigbuild and zig on `PATH`):
        /// a Linux target of another architecture than the host's.
        #[arg(long)]
        zig: bool,
        /// Override `kind` of `[package.metadata.wyrm-link]`.
        #[arg(long, value_parser = form_arg())]
        kind: Option<PackageForm>,
        /// Where the zips go (default `<target dir>/wyrm-link`).
        #[arg(long)]
        out: Option<PathBuf>,
        /// Put every file of this directory into each package of a binary, as
        /// `licenses/<name>`: the notice of a C library the binary carries (a static glibc
        /// build: `packaging/licenses/glibc-notice.sh`, ADR 0055).
        #[arg(long, conflicts_with = "component")]
        licenses: Option<PathBuf>,
        /// Pack this WASM component instead of a crate (with --name and
        /// --version).
        #[arg(long, requires_all = ["name", "version"])]
        component: Option<PathBuf>,
        /// The package name: of the component, or instead of the crate's
        /// (for example the process form of a portable link beside its wasm
        /// form).
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        version: Option<String>,
        #[arg(long, default_value = "")]
        description: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum RepoCmd {
    /// Put package zips in a repository directory and update its
    /// `index.json`: a new version replaces the entry, the same version
    /// adds the zip's hosts to it.
    Add {
        zips: Vec<PathBuf>,
        /// The repository directory (created when missing).
        #[arg(long)]
        repo: PathBuf,
        /// Base URL for the index entries; without it they are relative to
        /// the index, and the directory can move as it is.
        #[arg(long)]
        url: Option<String>,
    },
    /// Check the official links manifest (ADR 0043) against the workspace:
    /// every link's crate exists, its version is the crate's, every form is
    /// buildable from its `[package.metadata.wyrm-link]`.
    Check {
        #[command(flatten)]
        src: official::Source,
    },
    /// Build and pack every official link in one form (`wasm`, or `process`
    /// for each `--target`), into `--out`, after `check`.
    Build {
        #[command(flatten)]
        src: official::Source,
        #[arg(long, value_parser = form_arg())]
        form: PackageForm,
        /// Rust target triples of a process build (the host when none).
        #[arg(long = "target")]
        targets: Vec<String>,
        /// Only these link ids.
        #[arg(long)]
        only: Vec<String>,
        #[arg(long)]
        no_build: bool,
        /// Build with `cargo zigbuild` (see `wyr link pack --zig`).
        #[arg(long)]
        zig: bool,
        #[arg(long)]
        out: PathBuf,
        /// The files of this directory go into every package as `licenses/<name>` (see
        /// `wyr link pack --licenses`); a process form only.
        #[arg(long)]
        licenses: Option<PathBuf>,
    },
    /// Write the repository index of the official links from the zips in
    /// `--zips`: one entry per form, files at `<releases>/download/<tag>/`
    /// with `--tag`, at `--base` with it, else beside the index (a mirror).
    Index {
        #[command(flatten)]
        src: official::Source,
        #[arg(long)]
        zips: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, conflicts_with = "base")]
        tag: Option<String>,
        #[arg(long)]
        base: Option<String>,
        /// Allow forms and hosts with no zip (a local run).
        #[arg(long)]
        partial: bool,
    },
}

/// `[package.metadata.wyrm-link]`: what Cargo does not say.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Meta {
    /// Package name (default: the crate name).
    name: Option<String>,
    /// Default: the crate's description.
    description: Option<String>,
    /// A binary per host, or a `wyrm:app` component.
    #[serde(default = "process")]
    kind: PackageForm,
    /// The binary (default: the crate's only one).
    bin: Option<String>,
    /// Cargo features of a process build (a wasm build uses `wasm`).
    #[serde(default)]
    features: Vec<String>,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    requester: Vec<Grant>,
    /// A portable app (either kind): what its link may use, granted at install (ADR 0023).
    capabilities: Option<Capabilities>,
    /// The format of the link's private data that this version writes (ADR 0048; default 1).
    state: Option<u32>,
    /// The formats it reads (default `[state]`).
    reads_state: Option<Vec<u32>>,
    /// The process form: what the link needs of the host beyond its directory (ADR 0085).
    host: Option<HostGrants>,
    /// `[package.metadata.wyrm-link.wasm]`: the component of a crate that is a process by itself
    /// (ADR 0086).
    wasm: Option<WasmMeta>,
}

/// The component form of a crate with `kind = "process"`.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct WasmMeta {
    /// Its package name (default: the crate's).
    name: Option<String>,
    /// Default: that of the package.
    description: Option<String>,
    /// `false`: the default features of the crate are its native form, so a component is built
    /// with `--no-default-features`.
    #[serde(default = "yes")]
    default_features: bool,
    /// Those of the component; the process of a driver has none.
    capabilities: Option<Capabilities>,
}

fn yes() -> bool {
    true
}

fn process() -> PackageForm {
    PackageForm::Process
}

/// `--kind` / `--form`: a [`PackageForm`] by its name.
fn form_arg() -> impl clap::builder::TypedValueParser<Value = PackageForm> {
    use clap::builder::TypedValueParser;
    clap::builder::PossibleValuesParser::new(PackageForm::NAMES)
        .try_map(|s| s.parse::<PackageForm>())
}

/// The crate as `cargo metadata` describes it.
#[derive(Debug, Deserialize)]
pub(crate) struct CargoPackage {
    name: String,
    version: String,
    description: Option<String>,
    manifest_path: PathBuf,
    #[serde(default)]
    metadata: Option<PackageMetadata>,
    targets: Vec<CargoTarget>,
}

/// `[package.metadata]`: the one table `wyr` reads, as written.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct PackageMetadata {
    #[serde(default, rename = "wyrm-link")]
    link: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CargoTarget {
    name: String,
    kind: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CargoMetadata {
    pub(crate) packages: Vec<CargoPackage>,
    target_directory: PathBuf,
}

/// What a crate build makes.
#[derive(Debug, PartialEq)]
pub(crate) enum Artifact {
    /// A process binary.
    Bin(String),
    /// A WASM component from this cdylib (its Rust name).
    Component(String),
}

/// What to build and how to name it, from the crate.
#[derive(Debug, PartialEq)]
pub(crate) struct Plan {
    krate: String,
    artifact: Artifact,
    features: Vec<String>,
    /// Without the default features of the crate.
    no_default_features: bool,
    /// The manifest; a process one without `entries` (one host per zip).
    manifest: Manifest,
}

impl Plan {
    /// Another package name (`--name`); a component entry follows it.
    fn rename(&mut self, name: &str) -> Result<(), Error> {
        let m = &mut self.manifest;
        m.name = name.to_owned();
        if m.entry.is_some() {
            m.entry = Some(format!("{name}.wasm"));
        }
        package::valid_name(name).map_err(|e| format!("--name {name}: {e}").into())
    }
}

/// The plan of crate `p`; `kind` overrides the metadata's.
pub(crate) fn plan(p: &CargoPackage, kind: Option<PackageForm>) -> Result<Plan, Error> {
    let mut meta: Meta = match p.metadata.as_ref().and_then(|m| m.link.as_ref()) {
        Some(v) => serde_json::from_value(v.clone())
            .map_err(|e| format!("[package.metadata.wyrm-link]: {e}"))?,
        None => Meta {
            kind: process(),
            ..Meta::default()
        },
    };
    if let Some(k) = kind {
        meta.kind = k;
    }
    let name = meta.name.clone().unwrap_or_else(|| p.name.clone());
    let description = meta
        .description
        .clone()
        .or_else(|| p.description.clone())
        .unwrap_or_default();
    match meta.kind {
        PackageForm::Process => {}
        PackageForm::Wasm => {
            let own = meta.wasm.unwrap_or(WasmMeta {
                name: None,
                description: None,
                default_features: true,
                capabilities: None,
            });
            let name = own.name.unwrap_or(name);
            let lib = p
                .targets
                .iter()
                .find(|t| t.kind.iter().any(|k| k == "cdylib"))
                .map(|t| t.name.replace('-', "_"))
                .ok_or_else(|| {
                    format!(
                        "{}: kind wasm needs a cdylib (crate-type = [\"cdylib\", \"rlib\"])",
                        p.name
                    )
                })?;
            let manifest = Manifest {
                host: None,
                state: meta.state,
                reads_state: meta.reads_state.clone(),
                entry: Some(format!("{name}.wasm")),
                name,
                version: p.version.clone(),
                description: own.description.unwrap_or(description),
                wyrm_link: wyrm_link_sdk::LINK_PROTOCOL,
                kind: PackageForm::Wasm,
                entries: BTreeMap::new(),
                args: Vec::new(),
                requester: meta.requester,
                world: Some(PackageWorld::App),
                capabilities: own.capabilities.or(meta.capabilities),
            };
            // before a long build
            manifest.check().map_err(|e| format!("{}: {e}", p.name))?;
            return Ok(Plan {
                krate: p.name.clone(),
                artifact: Artifact::Component(lib),
                features: vec!["wasm".into()],
                no_default_features: !own.default_features,
                manifest,
            });
        }
    }
    let bins: Vec<&str> = p
        .targets
        .iter()
        .filter(|t| t.kind.iter().any(|k| k == "bin"))
        .map(|t| t.name.as_str())
        .collect();
    let bin = match (meta.bin, bins.as_slice()) {
        (Some(b), _) if bins.contains(&b.as_str()) => b,
        (Some(b), _) => return Err(format!("{}: no binary {b}", p.name).into()),
        (None, [one]) => (*one).to_owned(),
        (None, []) => return Err(format!("{}: no binary to pack", p.name).into()),
        (None, _) => {
            return Err(format!(
                "{}: several binaries ({}): set bin in [package.metadata.wyrm-link]",
                p.name,
                bins.join(", ")
            )
            .into())
        }
    };
    // before a long build (the manifest gets its `entries` per host later)
    if let Some(c) = &meta.capabilities {
        c.check().map_err(|e| format!("{}: {e}", p.name))?;
    }
    Ok(Plan {
        krate: p.name.clone(),
        artifact: Artifact::Bin(bin),
        features: meta.features,
        no_default_features: false,
        manifest: Manifest {
            host: meta.host,
            state: meta.state,
            reads_state: meta.reads_state,
            name,
            version: p.version.clone(),
            description,
            wyrm_link: wyrm_link_sdk::LINK_PROTOCOL,
            kind: PackageForm::Process,
            entries: BTreeMap::new(),
            args: meta.args,
            entry: None,
            requester: meta.requester,
            world: None,
            // a portable app run as a process takes the same capabilities (ADR 0023)
            capabilities: meta.capabilities,
        },
    })
}

/// The manifest `world` of a component: `wyrm:app@<v>` for an app (ADR 0030), `wyrm:driver@<v>`
/// for a driver of the framework (ADR 0086), else `driver` or `point`.
fn manifest_world(component: &[u8]) -> Result<PackageWorld, Error> {
    Ok(match wyrm_wasm_host::component_world(component)? {
        ComponentWorld::App => {
            let v = wyrm_wasm_host::app_version(component)?;
            PackageWorld::of_app_version(v)
                .ok_or_else(|| format!("wyrm:app@{v}: not a world a package names"))?
        }
        ComponentWorld::Driver => PackageWorld::Driver,
        ComponentWorld::Point => PackageWorld::Point,
        ComponentWorld::FrameworkDriver => PackageWorld::FrameworkDriver010,
    })
}

/// A core module built with `wyrm-link-guest` as a component, which must be of world `wyrm:app` or
/// `wyrm:driver`.
fn componentize(core: &[u8]) -> Result<Vec<u8>, Error> {
    let component = wit_component::ComponentEncoder::default()
        .module(core)
        .map_err(|e| format!("component type: {e:#} (is `wyrm_link_guest::export!` or `export_driver!` in the lib?)"))?
        .validate(true)
        .encode()
        .map_err(|e| format!("componentize: {e:#}"))?;
    match wyrm_wasm_host::component_world(&component) {
        Ok(ComponentWorld::App | ComponentWorld::FrameworkDriver) => Ok(component),
        Ok(w) => Err(format!(
            "the component is of world {}, not app or framework-driver",
            w.name()
        )
        .into()),
        Err(e) => Err(format!("the component: {e}").into()),
    }
}

/// `kind = "wasm"`: build the cdylib for wasm32 with feature `wasm`, make it a component and
/// pack `<name>-<version>.zip` into `out`.
fn pack_component(
    plan: &Plan,
    lib: &str,
    manifest_path: &Path,
    target_dir: &Path,
    no_build: bool,
    out: &Path,
) -> Result<PathBuf, Error> {
    if !no_build {
        let mut c = Command::new("cargo");
        c.args(["build", "--release", "--lib", "-p", &plan.krate])
            .args(["--target", WASM_TARGET])
            .arg("--features")
            .arg(plan.features.join(","))
            .arg("--manifest-path")
            .arg(manifest_path)
            .arg("--target-dir")
            .arg(target_dir);
        c.args(plan.no_default_features.then_some("--no-default-features"));
        if !c.status()?.success() {
            return Err(format!(
                "cargo build of {} for {WASM_TARGET} failed (rustup target add {WASM_TARGET})",
                plan.krate
            )
            .into());
        }
    }
    let wasm = target_dir
        .join(WASM_TARGET)
        .join("release")
        .join(format!("{lib}.wasm"));
    let core = std::fs::read(&wasm).map_err(|e| format!("{}: {e}", wasm.display()))?;
    let component = componentize(&core).map_err(|e| format!("{}: {e}", wasm.display()))?;
    // the version the component was built for, not just `app`
    let mut m = plan.manifest.clone();
    m.world = Some(manifest_world(&component).map_err(|e| format!("{}: {e}", wasm.display()))?);
    // the broker refuses it at the install (ADR 0086)
    let asked = m.capabilities.as_ref().map_or(0, |c| c.serial());
    if asked == 0
        && wyrm_wasm_host::component_imports(&component)?
            .contains(&wyrm_wasm_host::Import::IoSerial)
    {
        return Err(
            "the app uses serial ports (`App::SERIAL`): set `capabilities.serial` to their number"
                .into(),
        );
    }
    if m.world == Some(PackageWorld::FrameworkDriver010) {
        wyrm_wasm_host::check_framework_imports(&component)?;
        if m.capabilities
            .as_ref()
            .is_some_and(|c| c.store_mb.is_some())
        {
            return Err("capabilities.store_mb: a driver has no store".into());
        }
    }
    let m = &m;
    let zip = package::pack(
        m,
        &[PackFile {
            path: m.entry.clone().unwrap_or_default(),
            data: component,
            mode: 0o644,
        }],
    )?;
    write_zip(out, &format!("{}-{}.zip", m.name, m.version), &zip)
}

pub(crate) fn cargo_metadata(manifest_path: &Path) -> Result<CargoMetadata, Error> {
    let out = Command::new("cargo")
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--manifest-path",
        ])
        .arg(manifest_path)
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !out.status.success() {
        return Err(format!("cargo metadata: {}", String::from_utf8_lossy(&out.stderr)).into());
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

/// The crate of `manifest_path` (a member's own manifest), or `name`.
fn pick<'a>(
    md: &'a CargoMetadata,
    manifest_path: &Path,
    name: Option<&str>,
) -> Result<&'a CargoPackage, Error> {
    if let Some(n) = name {
        return md
            .packages
            .iter()
            .find(|p| p.name == n)
            .ok_or_else(|| format!("no crate {n} here").into());
    }
    let want = std::fs::canonicalize(manifest_path)?;
    md.packages
        .iter()
        .find(|p| std::fs::canonicalize(&p.manifest_path).is_ok_and(|m| m == want))
        .ok_or_else(|| {
            format!(
                "{} is a workspace: name the link crate with --package",
                manifest_path.display()
            )
            .into()
        })
}

fn write_zip(out: &Path, file: &str, zip: &[u8]) -> Result<PathBuf, Error> {
    std::fs::create_dir_all(out)?;
    let path = out.join(file);
    std::fs::write(&path, zip)?;
    println!(
        "{}  sha256 {}",
        path.display(),
        wyrm_core::hex::sha256_hex(zip)
    );
    Ok(path)
}

pub fn run_link(cmd: LinkCmd) -> Result<(), Error> {
    let LinkCmd::Pack {
        manifest_path,
        package: krate,
        targets,
        no_build,
        zig,
        kind,
        out,
        licenses,
        component,
        name,
        version,
        description,
    } = cmd;
    if let Some(wasm) = component {
        let (name, version) = (name.unwrap_or_default(), version.unwrap_or_default());
        let file = format!("{name}.wasm");
        let data = std::fs::read(&wasm).map_err(|e| format!("{}: {e}", wasm.display()))?;
        let world = manifest_world(&data).map_err(|e| format!("{}: {e}", wasm.display()))?;
        let m = Manifest {
            host: None,
            state: None,
            reads_state: None,
            name: name.clone(),
            version: version.clone(),
            description,
            wyrm_link: wyrm_link_sdk::LINK_PROTOCOL,
            kind: PackageForm::Wasm,
            entries: BTreeMap::new(),
            args: Vec::new(),
            entry: Some(file.clone()),
            requester: Vec::new(),
            world: Some(world),
            capabilities: None,
        };
        let zip = package::pack(
            &m,
            &[PackFile {
                path: file,
                data,
                mode: 0o644,
            }],
        )?;
        write_zip(
            &out.unwrap_or_else(|| ".".into()),
            &format!("{name}-{version}.zip"),
            &zip,
        )?;
        return Ok(());
    }
    let md = cargo_metadata(&manifest_path)?;
    let p = pick(&md, &manifest_path, krate.as_deref())?;
    let mut plan = plan(p, kind)?;
    if let Some(n) = &name {
        plan.rename(n)?;
    }
    let out = out.unwrap_or_else(|| md.target_directory.join("wyrm-link"));
    let bin = match &plan.artifact {
        Artifact::Component(lib) => {
            if !targets.is_empty() {
                return Err("a wasm package runs on every host: no --target".into());
            }
            if licenses.is_some() {
                return Err("a wasm package carries no C library: no --licenses".into());
            }
            pack_component(
                &plan,
                lib,
                &manifest_path,
                &md.target_directory,
                no_build,
                &out,
            )?;
            return Ok(());
        }
        Artifact::Bin(bin) => bin.clone(),
    };
    // read before a long build: a missing notice fails at once
    let notices = match &licenses {
        Some(dir) => license_files(dir)?,
        None => Vec::new(),
    };
    // before a long build: the manifest as it will be, with one entry
    let mut probe = plan.manifest.clone();
    probe.entries.insert(package::platform(), bin.clone());
    probe.check().map_err(|e| format!("{}: {e}", plan.krate))?;
    let builds: Vec<(Option<String>, String)> = if targets.is_empty() {
        vec![(None, package::platform())]
    } else {
        targets
            .into_iter()
            .map(|t| {
                let host = package::host_of_triple(&t)
                    .ok_or_else(|| format!("target {t}: not a host a broker runs on"))?;
                Ok((Some(t), host.to_owned()))
            })
            .collect::<Result<_, Error>>()?
    };
    for (triple, host) in builds {
        if !no_build {
            let build = if zig { "zigbuild" } else { "build" };
            let mut c = Command::new("cargo");
            c.args([build, "--release", "-p", &plan.krate, "--bin", &bin])
                .arg("--manifest-path")
                .arg(&manifest_path);
            if !plan.features.is_empty() {
                c.arg("--features").arg(plan.features.join(","));
            }
            if let Some(t) = &triple {
                c.args(["--target", t]);
            }
            if !c.status()?.success() {
                return Err(format!("cargo build of {} failed", plan.krate).into());
            }
        }
        let dir = match &triple {
            Some(t) => md.target_directory.join(t).join("release"),
            None => md.target_directory.join("release"),
        };
        let exe = dir.join(&bin);
        let data = std::fs::read(&exe).map_err(|e| format!("{}: {e}", exe.display()))?;
        let entry = format!("bin/{host}/{bin}");
        let mut m = plan.manifest.clone();
        m.entries.insert(host.clone(), entry.clone());
        let mut files = vec![PackFile {
            path: entry,
            data,
            mode: 0o755,
        }];
        files.extend(notices.iter().cloned());
        let zip = package::pack(&m, &files)?;
        write_zip(&out, &format!("{}-{}-{host}.zip", m.name, m.version), &zip)?;
    }
    Ok(())
}

/// The directory of `--licenses` as the files of a package: each regular file at
/// `licenses/<name>`, in name order. A link, a subdirectory or a name that is not plain is
/// refused, and so is an empty directory (a notice that was not written).
fn license_files(dir: &Path) -> Result<Vec<PackFile>, Error> {
    let mut entries = std::fs::read_dir(dir)
        .and_then(|d| d.collect::<std::io::Result<Vec<_>>>())
        .map_err(|e| format!("--licenses {}: {e}", dir.display()))?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    let mut files = Vec::new();
    for entry in entries {
        let path = entry.path();
        let meta =
            std::fs::symlink_metadata(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let name = entry.file_name();
        let plain = name.to_str().filter(|n| {
            !n.starts_with('.')
                && n.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        });
        let (Some(name), true) = (plain, meta.is_file()) else {
            return Err(format!("--licenses: {} is no plain file", path.display()).into());
        };
        let data = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        files.push(PackFile {
            path: format!("licenses/{name}"),
            data,
            mode: 0o644,
        });
    }
    if files.is_empty() {
        return Err(format!("--licenses {}: no file in it", dir.display()).into());
    }
    Ok(files)
}

/// `index` with the zip `file` (manifest `m`, `sha256`) added: published as
/// `url`. A new version replaces the entry; the same version adds hosts.
fn add_to_index(index: &mut Vec<RepoEntry>, m: &Manifest, url: String, sha256: String) {
    let fresh = |m: &Manifest| RepoEntry {
        name: m.name.clone(),
        version: m.version.clone(),
        description: m.description.clone(),
        url: None,
        sha256: None,
        assets: BTreeMap::new(),
        // ADR 0048: only what the manifest names, so an index stays as it was
        state: m.state,
        reads_state: m.reads_state.clone(),
        ..RepoEntry::default()
    };
    let i = match index.iter().position(|e| e.name == m.name) {
        Some(i) if index[i].version == m.version => i,
        Some(i) => {
            index[i] = fresh(m);
            i
        }
        None => {
            index.push(fresh(m));
            index.len() - 1
        }
    };
    let e = &mut index[i];
    e.description.clone_from(&m.description);
    if m.kind == PackageForm::Wasm {
        e.url = Some(url);
        e.sha256 = Some(sha256);
    } else {
        for host in m.entries.keys() {
            e.assets.insert(
                host.clone(),
                Asset {
                    url: url.clone(),
                    sha256: sha256.clone(),
                },
            );
        }
    }
    index.sort_by(|a, b| a.name.cmp(&b.name));
}

pub fn run_repo(cmd: RepoCmd) -> Result<(), Error> {
    let (zips, repo, url) = match cmd {
        RepoCmd::Add { zips, repo, url } => (zips, repo, url),
        RepoCmd::Check { src } => return official::check_cmd(&src),
        RepoCmd::Build {
            src,
            form,
            targets,
            only,
            no_build,
            zig,
            out,
            licenses,
        } => {
            let how = official::Packing {
                no_build,
                zig,
                out: &out,
                licenses: licenses.as_deref(),
            };
            return official::build_cmd(&src, form, &targets, &only, &how);
        }
        RepoCmd::Index {
            src,
            zips,
            out,
            tag,
            base,
            partial,
        } => {
            return official::index_cmd(&src, &zips, &out, tag.as_deref(), base.as_deref(), partial)
        }
    };
    if zips.is_empty() {
        return Err("no zip to add".into());
    }
    std::fs::create_dir_all(&repo)?;
    let index_path = repo.join("index.json");
    let mut index = match std::fs::read(&index_path) {
        Ok(b) => package::parse_index(&b)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(format!("{}: {e}", index_path.display()).into()),
    };
    for z in zips {
        let bytes = std::fs::read(&z).map_err(|e| format!("{}: {e}", z.display()))?;
        let m = package::read_manifest(&bytes).map_err(|e| format!("{}: {e}", z.display()))?;
        let file = z
            .file_name()
            .and_then(|f| f.to_str())
            .ok_or_else(|| format!("{}: not a file name", z.display()))?;
        let rel = format!("{}/{}/{file}", m.name, m.version);
        let dest = repo.join(&rel);
        if let Some(dir) = dest.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&dest, &bytes)?;
        let url = match &url {
            Some(base) => format!("{}/{rel}", base.trim_end_matches('/')),
            None => rel.clone(),
        };
        add_to_index(&mut index, &m, url, wyrm_core::hex::sha256_hex(&bytes));
        println!("{} {} → {rel}", m.name, m.version);
    }
    let text = serde_json::to_string_pretty(&index)? + "\n";
    // what a broker will read must pass its check
    package::parse_index(text.as_bytes())?;
    std::fs::write(&index_path, text)?;
    println!("{}: {} packages", index_path.display(), index.len());
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// `cargo metadata` of a crate (for the scaffold test).
    pub(crate) fn metadata(manifest_path: &Path) -> CargoMetadata {
        cargo_metadata(manifest_path).unwrap()
    }

    /// What `wyr link pack` does for the `kind = "wasm"` crate of `manifest_path`, building in
    /// `target_dir`: the path of the zip.
    pub(crate) fn pack_wasm(
        md: &CargoMetadata,
        manifest_path: &Path,
        target_dir: &Path,
        out: &Path,
    ) -> PathBuf {
        let p = pick(md, manifest_path, None).unwrap();
        let plan = plan(p, None).unwrap();
        let Artifact::Component(lib) = &plan.artifact else {
            panic!("not a wasm crate: {:?}", plan.artifact)
        };
        pack_component(&plan, lib, manifest_path, target_dir, false, out).unwrap()
    }

    fn cargo_pkg(metadata: serde_json::Value, bins: &[&str]) -> CargoPackage {
        CargoPackage {
            name: "wyrm-example-recorder".into(),
            version: "1.2.0".into(),
            description: Some("records values".into()),
            manifest_path: "Cargo.toml".into(),
            metadata: Some(serde_json::from_value(metadata).unwrap()),
            targets: bins
                .iter()
                .map(|b| CargoTarget {
                    name: (*b).into(),
                    kind: vec!["bin".into()],
                })
                .chain([CargoTarget {
                    name: "lib".into(),
                    kind: vec!["lib".into()],
                }])
                .collect(),
        }
    }

    #[test]
    fn plan_from_cargo_metadata() {
        let p = cargo_pkg(
            serde_json::json!({ "wyrm-link": {
                "name": "recorder",
                "features": ["bin"],
                "requester": [{ "path": "wy/{site}/downstream/mock", "level": "read" }],
            }}),
            &["wyrm-example-recorder"],
        );
        let got = plan(&p, None).unwrap();
        assert_eq!(got.artifact, Artifact::Bin("wyrm-example-recorder".into()));
        assert_eq!(got.features, ["bin"]);
        assert_eq!(got.manifest.name, "recorder");
        assert_eq!(got.manifest.version, "1.2.0");
        assert_eq!(got.manifest.description, "records values");
        assert_eq!(got.manifest.requester[0].level, wyrm_core::Perm::Read);
        // without the section: the crate as it is
        let plain = plan(&cargo_pkg(serde_json::json!({}), &["a"]), None).unwrap();
        assert_eq!(plain.manifest.name, "wyrm-example-recorder");
        // several binaries need `bin`; a typo is refused
        assert!(plan(&cargo_pkg(serde_json::json!({}), &["a", "b"]), None).is_err());
        let typo = serde_json::json!({ "wyrm-link": { "reqester": [] } });
        assert!(plan(&cargo_pkg(typo, &["a"]), None).is_err());
        let jar = serde_json::json!({ "wyrm-link": { "kind": "jar" } });
        assert!(plan(&cargo_pkg(jar, &["a"]), None).is_err());
    }

    /// A crate with a cdylib and a process binary, as `wyr new link --app` writes it.
    fn app_pkg(metadata: serde_json::Value) -> CargoPackage {
        let mut p = cargo_pkg(metadata, &["wyrm-link-acme"]);
        p.name = "wyrm-link-acme".into();
        p.targets.push(CargoTarget {
            name: "wyrm_link_acme".into(),
            kind: vec!["cdylib".into(), "rlib".into()],
        });
        p
    }

    #[test]
    fn plan_wasm_kind_reads_capabilities() {
        let meta = serde_json::json!({ "wyrm-link": {
            "name": "acme",
            "kind": "wasm",
            "features": ["process"],
            "capabilities": { "store_mb": 4, "net": ["127.0.0.1:502"] },
            "requester": [{ "path": "wy/{site}/downstream/mock", "level": "read" }],
        }});
        let got = plan(&app_pkg(meta.clone()), None).unwrap();
        assert_eq!(got.artifact, Artifact::Component("wyrm_link_acme".into()));
        assert_eq!(got.manifest.kind, PackageForm::Wasm);
        assert_eq!(got.manifest.world, Some(PackageWorld::App));
        assert_eq!(got.manifest.entry.as_deref(), Some("acme.wasm"));
        let caps = got.manifest.capabilities.clone().unwrap();
        assert_eq!(caps.store_mb, Some(4));
        assert_eq!(caps.net, ["127.0.0.1:502"]);
        assert_eq!(got.manifest.requester[0].level, wyrm_core::Perm::Read);
        // `--kind process` packs the binary of the same crate, with the same capabilities
        let proc = plan(&app_pkg(meta), Some(PackageForm::Process)).unwrap();
        assert_eq!(proc.artifact, Artifact::Bin("wyrm-link-acme".into()));
        assert_eq!(proc.features, ["process"]);
        assert_eq!(proc.manifest.capabilities, Some(caps));
        assert_eq!(proc.manifest.world, None);
        // ADR 0048: the store format, for both kinds; absent stays absent
        assert_eq!((got.manifest.state, proc.manifest.state()), (None, 1));
        let meta = serde_json::json!({ "wyrm-link": {
            "name": "acme", "kind": "wasm", "state": 3, "reads_state": [2, 3] } });
        for kind in [None, Some(PackageForm::Process)] {
            let m = plan(&app_pkg(meta.clone()), kind).unwrap().manifest;
            assert_eq!((m.state(), m.reads_state()), (3, vec![2, 3]));
        }
        // a version that could not read its own store, before any build
        let bad = serde_json::json!({ "wyrm-link": {
            "kind": "wasm", "state": 3, "reads_state": [2] } });
        let err = plan(&app_pkg(bad), None).unwrap_err().to_string();
        assert!(err.contains("reads_state"), "{err}");
        let big = serde_json::json!({ "wyrm-link": {
            "kind": "process", "capabilities": { "call_ms": 0 } } });
        let err = plan(&app_pkg(big), None).unwrap_err().to_string();
        assert!(err.contains("call_ms 0"), "{err}");
        // over the bounds, before any build
        let big = serde_json::json!({ "wyrm-link": {
            "kind": "wasm", "capabilities": { "store_mb": 65 } } });
        let err = plan(&app_pkg(big), None).unwrap_err().to_string();
        assert!(err.contains("store_mb 65"), "{err}");
        // a wasm crate needs a cdylib
        let wasm = serde_json::json!({ "wyrm-link": { "kind": "wasm" } });
        let err = plan(&cargo_pkg(wasm, &["a"]), None)
            .unwrap_err()
            .to_string();
        assert!(err.contains("cdylib"), "{err}");
        let typo = serde_json::json!({ "wyrm-link": { "kind": "wasm",
            "capabilities": { "store": 4 } } });
        assert!(plan(&app_pkg(typo), None).is_err());
    }

    /// ADR 0086: a crate that is a process by itself says how its component is built.
    #[test]
    fn a_process_crate_has_a_component_form() {
        let meta = |wasm: serde_json::Value| {
            serde_json::json!({ "wyrm-link": {
                "name": "acme", "features": ["process"], "wasm": wasm } })
        };
        let own = serde_json::json!({
            "name": "acme-wasm", "default-features": false, "capabilities": { "serial": 1 } });
        let p = app_pkg(meta(own));
        let wasm = plan(&p, Some(PackageForm::Wasm)).unwrap();
        assert_eq!(wasm.artifact, Artifact::Component("wyrm_link_acme".into()));
        assert_eq!(wasm.manifest.name, "acme-wasm");
        assert_eq!(wasm.manifest.entry.as_deref(), Some("acme-wasm.wasm"));
        assert_eq!(wasm.features, ["wasm"]);
        assert!(wasm.no_default_features);
        let ports = |p: &Plan| p.manifest.capabilities.as_ref().map(|c| c.serial());
        assert_eq!(ports(&wasm), Some(1));
        // the process form is as it was
        let proc = plan(&p, None).unwrap();
        assert_eq!(proc.manifest.name, "acme");
        assert_eq!(proc.features, ["process"]);
        assert_eq!(ports(&proc), None);
        assert!(!proc.no_default_features);
        // the default is the crate's own name and features
        let p = app_pkg(meta(serde_json::json!({})));
        let wasm = plan(&p, Some(PackageForm::Wasm)).unwrap();
        assert_eq!(wasm.manifest.name, "acme");
        assert!(!wasm.no_default_features);
        let typo = app_pkg(meta(serde_json::json!({ "default_features": false })));
        assert!(plan(&typo, None).is_err());
    }

    /// `--name` renames a crate's package: both forms of one portable link in one repository.
    #[test]
    fn name_overrides_the_crate_package() {
        let meta = serde_json::json!({ "wyrm-link": { "name": "acme", "kind": "wasm" } });
        let mut wasm = plan(&app_pkg(meta.clone()), None).unwrap();
        wasm.rename("acme-wasm").unwrap();
        assert_eq!(wasm.manifest.name, "acme-wasm");
        assert_eq!(wasm.manifest.entry.as_deref(), Some("acme-wasm.wasm"));
        let mut proc = plan(&app_pkg(meta), Some(PackageForm::Process)).unwrap();
        proc.rename("acme-process").unwrap();
        assert_eq!(proc.manifest.name, "acme-process");
        assert_eq!(proc.manifest.entry, None);
        assert!(proc.rename("bad name").is_err());
    }

    fn manifest(version: &str, hosts: &[&str]) -> Manifest {
        Manifest {
            host: None,
            state: None,
            reads_state: None,
            name: "acme".into(),
            version: version.into(),
            description: format!("acme {version}"),
            wyrm_link: wyrm_link_sdk::LINK_PROTOCOL,
            kind: PackageForm::Process,
            entries: hosts
                .iter()
                .map(|h| (h.to_string(), format!("bin/{h}/acme")))
                .collect(),
            args: vec![],
            entry: None,
            requester: vec![],
            world: None,
            capabilities: None,
        }
    }

    #[test]
    fn index_hosts_and_versions() {
        let mut index = Vec::new();
        let sha = |c: char| c.to_string().repeat(64);
        add_to_index(
            &mut index,
            &manifest("1.0.0", &["linux-x86_64"]),
            "a".into(),
            sha('a'),
        );
        add_to_index(
            &mut index,
            &manifest("1.0.0", &["macos-aarch64"]),
            "b".into(),
            sha('b'),
        );
        assert_eq!(index.len(), 1);
        assert_eq!(index[0].assets.len(), 2, "same version: hosts add up");
        add_to_index(
            &mut index,
            &manifest("1.1.0", &["linux-x86_64"]),
            "c".into(),
            sha('c'),
        );
        assert_eq!(index[0].version, "1.1.0");
        assert_eq!(index[0].assets.len(), 1, "a new version starts again");
        assert_eq!(index[0].asset("linux-x86_64").unwrap().url, "c");
        let text = serde_json::to_string(&index).unwrap();
        assert!(package::parse_index(text.as_bytes()).is_ok());
        // ADR 0048: the index says what store format a version reads, when
        // its manifest names it; an index of packages that do not stays as it was
        assert!(!text.contains("state"), "{text}");
        let mut m = manifest("2.0.0", &["linux-x86_64"]);
        (m.state, m.reads_state) = (Some(2), Some(vec![1, 2]));
        add_to_index(&mut index, &m, "d".into(), sha('d'));
        assert_eq!(
            (index[0].state, index[0].reads_state.clone()),
            (Some(2), Some(vec![1, 2]))
        );
        assert!(index[0].reads(1) && !index[0].reads(3));
        let text = serde_json::to_string(&index).unwrap();
        assert_eq!(package::parse_index(text.as_bytes()).unwrap(), index);
    }

    #[test]
    fn licenses_go_into_the_package_as_plain_files() {
        let dir = std::env::temp_dir().join(format!("wyr-licenses-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // what packaging/licenses/glibc-notice.sh writes
        for name in ["NOTICE-glibc.txt", "LGPL-2.1.txt", "glibc-copyright.txt"] {
            std::fs::write(dir.join(name), name.as_bytes()).unwrap();
        }
        let files = license_files(&dir).unwrap();
        let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "licenses/LGPL-2.1.txt",
                "licenses/NOTICE-glibc.txt",
                "licenses/glibc-copyright.txt"
            ]
        );
        assert!(files.iter().all(|f| f.mode == 0o644));
        assert_eq!(files[1].data, b"NOTICE-glibc.txt");
        // beside the binary, in the zip a broker unpacks
        let mut all = vec![PackFile {
            path: "bin/linux-x86_64/acme".into(),
            data: b"x".to_vec(),
            mode: 0o755,
        }];
        all.extend(files);
        let zip = package::pack(&manifest("1.0.0", &["linux-x86_64"]), &all).unwrap();
        assert_eq!(package::read_manifest(&zip).unwrap().version, "1.0.0");
        // a notice that was not written, a link or a directory is refused
        let empty = dir.join("empty");
        std::fs::create_dir(&empty).unwrap();
        assert!(license_files(&empty).is_err());
        assert!(license_files(&dir.join("none")).is_err());
        std::fs::create_dir(dir.join("sub")).unwrap();
        assert!(license_files(&dir).is_err());
        std::fs::remove_dir(dir.join("sub")).unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/etc/passwd", dir.join("passwd")).unwrap();
            assert!(license_files(&dir).is_err());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn repo_add_writes_files_and_index() {
        let dir = std::env::temp_dir().join(format!("wyr-repo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let m = manifest("1.0.0", &["linux-x86_64"]);
        let zip = package::pack(
            &m,
            &[PackFile {
                path: "bin/linux-x86_64/acme".into(),
                data: b"x".to_vec(),
                mode: 0o755,
            }],
        )
        .unwrap();
        let z = dir.join("acme-1.0.0-linux-x86_64.zip");
        std::fs::write(&z, &zip).unwrap();
        let repo = dir.join("repo");
        run_repo(RepoCmd::Add {
            zips: vec![z],
            repo: repo.clone(),
            url: None,
        })
        .unwrap();
        let index = package::parse_index(&std::fs::read(repo.join("index.json")).unwrap()).unwrap();
        let a = index[0].asset("linux-x86_64").unwrap();
        assert_eq!(a.url, "acme/1.0.0/acme-1.0.0-linux-x86_64.zip");
        assert_eq!(std::fs::read(repo.join(&a.url)).unwrap(), zip);
        assert_eq!(a.sha256, wyrm_core::hex::sha256_hex(&zip));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
