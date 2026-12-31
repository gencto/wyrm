//! Packages for the drivers this build does not have (ADR 0083).
//!
//! `wyrmd` carries no protocol of its own: a link names a driver (`modbus`) and the package
//! of that driver runs it. At a start, before `wyrmd.json5` is applied:
//!
//! 1. [`needed`] says which packages the links ask for, by the official manifest;
//! 2. one that is not installed, or is older than that manifest names, is installed from a
//!    file ([`PackageFiles`]: beside the broker's binary, then `data_dir/package-files`);
//! 3. every stored link on such a driver becomes a link of the package, with its id, its
//!    params, its data and its grants ([`Op::SetLinkPackage`]). A link that ran inside the
//!    broker and has a process package gets a token and a certificate.
//!
//! A package that is nowhere stops only its links: they say what is missing, and the
//! repository brings it ([`bring_missing`]). An update of the broker
//! asks before it switches versions ([`missing`], `wyrmd check --state`). Both read the index
//! with its signature ([`bring`]).

use super::*;
use crate::packages::{PackageError, MAX_ZIP};
use crate::registry::PreviousDef;
use crate::release;
use std::io::Read as _;
use wyrm_link_sdk::package::{PackageForm, RepoEntry};

/// Below `data_dir`: package files an operator or an update put there.
pub const PACKAGE_FILES: &str = "package-files";

/// A package file that was read.
struct PackageFile {
    path: PathBuf,
    version: String,
    zip: Vec<u8>,
}

/// Where package files are looked for, in this order.
#[derive(Debug, Clone, Default)]
pub struct PackageFiles(Vec<PathBuf>);

/// `true` for a file of package `name`: `<name>.zip` or, as a release names it,
/// `<name>-<version>[-<host>].zip`.
fn is_file_of(file: &str, name: &str) -> bool {
    let Some(rest) = file
        .strip_suffix(".zip")
        .and_then(|stem| stem.strip_prefix(name))
    else {
        return false;
    };
    // `uplink-mqtt-process-1.0.0` is no file of `uplink-mqtt`
    rest.is_empty()
        || rest
            .strip_prefix('-')
            .is_some_and(|v| v.starts_with(|c: char| c.is_ascii_digit()))
}

impl PackageFiles {
    /// Beside the binary `exe`, then below `data_dir`.
    pub fn of(exe: &Path, data_dir: &Path) -> Self {
        let beside = exe.parent().map(Path::to_owned);
        Self(
            beside
                .into_iter()
                .chain([data_dir.join(PACKAGE_FILES)])
                .collect(),
        )
    }

    /// Every file of package `name`, the first directory first.
    fn all(&self, name: &str) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for dir in &self.0 {
            let mut here: Vec<String> = std::fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|f| is_file_of(f, name))
                .collect();
            here.sort();
            out.extend(here.into_iter().map(|f| dir.join(f)));
        }
        out
    }

    /// The newest file here that is package `name` and runs on this host, by the version its
    /// manifest names; of two with one version the first. Nothing older than `least`.
    fn read(&self, name: &str, least: Option<&str>) -> Option<PackageFile> {
        let mut best: Option<PackageFile> = None;
        for path in self.all(name) {
            let Some(file) = read_file(name, path) else {
                continue;
            };
            // first: a version that is not numbers is never at least another
            if !at_least(&file.version, least) {
                continue;
            }
            if best
                .as_ref()
                .is_none_or(|b| updates::newer(&file.version, &b.version))
            {
                best = Some(file);
            }
        }
        best
    }
}

/// The file at `path` as package `name` for this host; why it is not is logged.
fn read_file(name: &str, path: PathBuf) -> Option<PackageFile> {
    let read = read_zip(&path).and_then(|zip| packages::runs_here(&zip).map(|m| (m, zip)));
    match read {
        Ok(((def, version), zip)) if def == name => Some(PackageFile { path, version, zip }),
        Ok(((other, _), _)) => {
            warn!(file = %path.display(), "package file: it is package {other}, not {name}");
            None
        }
        Err(e) => {
            warn!(file = %path.display(), "package file: {e}");
            None
        }
    }
}

/// A package file, never larger than a package may be.
fn read_zip(path: &Path) -> Result<Vec<u8>, PackageError> {
    let fault = |source| PackageError::Io {
        path: path.to_owned(),
        source,
    };
    let mut zip = Vec::new();
    std::fs::File::open(path)
        .map_err(fault)?
        .take(MAX_ZIP as u64 + 1)
        .read_to_end(&mut zip)
        .map_err(fault)?;
    if zip.len() > MAX_ZIP {
        return Err(PackageError::ZipTooLarge(MAX_ZIP >> 20));
    }
    Ok(zip)
}

/// The package that runs `driver` where the build (`drivers`) does not have it: what the
/// official manifest names for it, the component before the process. `None`: the build has
/// it, it is a package's own (`pkg:…`), or nothing official has that name.
pub fn package_of(drivers: &[&str], driver: &str) -> Option<&'static str> {
    if drivers.contains(&driver) {
        return None;
    }
    package_named(driver)
}

/// `true` when nothing runs `driver` here: the build (`drivers`) does not have it, it is no
/// package's own, and no official package has it.
pub fn is_unknown(drivers: &[&str], driver: &str) -> bool {
    !drivers.contains(&driver)
        && !driver.starts_with(packages::DRIVER_PREFIX)
        && package_named(driver).is_none()
}

/// The links of `reg` that would run and whose driver [`is_unknown`], as `id (driver)`.
pub fn without_driver(drivers: &[&str], reg: &Registry) -> Vec<String> {
    reg.links
        .values()
        .filter(|d| d.mode != Mode::External && !reg.stopped.contains(&d.id))
        .filter(|d| is_unknown(drivers, &d.driver))
        .map(|d| format!("{} ({})", d.id, d.driver))
        .collect()
}

/// What a link says whose driver [`is_unknown`].
fn no_driver(driver: &str) -> String {
    format!(
        "driver {driver} is not in this build of wyrmd, and no official package has it: remove \
         the link, or run a build with that driver"
    )
}

/// The official package that is `driver`, whatever the build has.
fn package_named(driver: &str) -> Option<&'static str> {
    crate::official::embedded().by_driver(driver)?.package()
}

/// The version the official manifest names for `package`.
fn least_of(package: &str) -> Option<&'static str> {
    let (link, _) = crate::official::embedded().by_package(package)?;
    Some(&link.version)
}

/// The file of `package` that a links release has for this host.
pub fn file_of(package: &str) -> String {
    match crate::official::embedded().by_package(package) {
        Some((l, PackageForm::Process)) => {
            format!("{package}-{}-{}.zip", l.version, packages::platform())
        }
        Some((l, _)) => format!("{package}-{}.zip", l.version),
        None => format!("{package}.zip"),
    }
}

/// What is needed of one package.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Need {
    /// This version or a newer one: the driver a build lost is not replaced by an older one.
    /// `None`: its links run from the package already, on whatever version is installed.
    pub least: Option<&'static str>,
    /// The links that need it; for an app of the broker's own its name.
    pub links: BTreeSet<String>,
}

impl Need {
    fn met_by(&self, version: &str) -> bool {
        at_least(version, self.least)
    }
}

fn at_least(version: &str, least: Option<&str>) -> bool {
    least.is_none_or(|l| wyrm_link_sdk::official::version_at_least(version, l))
}

/// Packages by name.
pub type Needs = BTreeMap<&'static str, Need>;

/// The package of its driver, in whichever form, that `reg` has a link of `wyrmd.json5` on: it
/// stays there (`use_package`).
fn moved(reg: &Registry, l: &ConfigLink) -> Option<&'static str> {
    let on = reg
        .links
        .get(&l.id)?
        .driver
        .strip_prefix(packages::DRIVER_PREFIX)?;
    crate::official::embedded()
        .by_driver(&l.driver)?
        .form_named(on)
}

/// The packages that the links of `reg` and of `wyrmd.json5` need, and `apps`, the broker's
/// own, each under its name.
pub fn needed(
    drivers: &[&str],
    reg: &Registry,
    config: &[ConfigLink],
    apps: &[&'static str],
) -> Needs {
    let stored = reg
        .links
        .values()
        .filter(|d| d.mode != Mode::External)
        .filter_map(|d| Some((package_of(drivers, &d.driver)?, d.id.as_str(), false)));
    let configured = config
        .iter()
        .filter(|l| l.mode != Mode::External)
        .filter_map(|l| {
            let by_driver = package_of(drivers, &l.driver)?;
            let on = moved(reg, l);
            Some((on.unwrap_or(by_driver), l.id.as_str(), on.is_some()))
        });
    let own = apps.iter().map(|a| (*a, *a, false));
    let mut out = Needs::new();
    for (package, id, moved) in stored.chain(configured).chain(own) {
        let need = out.entry(package).or_default();
        if !moved {
            need.least = least_of(package);
        }
        need.links.insert(id.to_owned());
    }
    out
}

/// [`needed`] less what is installed and what has a file here.
pub fn missing(
    drivers: &[&str],
    reg: &Registry,
    config: &[ConfigLink],
    apps: &[&'static str],
    files: &PackageFiles,
) -> Needs {
    let mut out = needed(drivers, reg, config, apps);
    out.retain(|p, need| {
        let installed = reg
            .packages
            .get(*p)
            .is_some_and(|d| need.met_by(&d.version));
        !installed && files.read(p, need.least).is_none()
    });
    out
}

/// What `wyrmd check` says of the links of `wyrmd.json5` and of `apps`: a line for each link
/// whose driver is in nothing, and for each package they need that is not installed below
/// `data_dir` and has no file here. The registry is
/// not opened, so the links in it are not looked at.
pub fn not_here_yet(
    drivers: &[&str],
    config: &[ConfigLink],
    apps: &[&'static str],
    exe: &Path,
    data_dir: &Path,
) -> Vec<String> {
    let files = PackageFiles::of(exe, data_dir);
    let unknown = config
        .iter()
        .filter(|l| l.mode != Mode::External && is_unknown(drivers, &l.driver))
        .map(|l| format!("links.{}: {}", l.id, no_driver(&l.driver)));
    let packages = missing(drivers, &Registry::default(), config, apps, &files)
        .into_iter()
        .filter(|(p, _)| !data_dir.join("packages").join(p).is_dir())
        .map(|(p, need)| {
            let who: Vec<String> = need.links.into_iter().collect();
            format!(
                "{} not running until the package {p} is here: the broker fetches it from its \
                 repository, or put {} into {}",
                who.join(", "),
                file_of(p),
                data_dir.join(PACKAGE_FILES).display()
            )
        });
    unknown.chain(packages).collect()
}

/// Why a package was not fetched from a repository.
#[derive(Debug, thiserror::Error)]
pub enum BringError {
    #[error("repository index: {0}")]
    Index(String),
    /// `<index>.sig` was not read.
    #[error("repository index: its signature (.sig): {0}")]
    NoSignature(#[source] crate::fetch::FetchError),
    #[error("repository index: {0}")]
    NotSigned(#[source] release::ReleaseError),
    #[error("package {0}: not in the repository")]
    NotListed(String),
    #[error("package {package}: the repository has {version}, {least} or newer is needed")]
    TooOld {
        package: String,
        version: String,
        least: &'static str,
    },
    /// The entry names a broker or a link protocol that this is not.
    #[error("package {package}: {needs}")]
    OtherBroker { package: String, needs: String },
    /// The file has the SHA-256 of the index and is not what the index says.
    #[error("package {package}: {why}")]
    Unfit { package: String, why: String },
    #[error("package {package}: no build for this host ({host})")]
    NoBuild { package: String, host: String },
    #[error("package {package}: {why}")]
    Url { package: String, why: String },
    #[error("package {package}: {source}")]
    Fetch {
        package: String,
        #[source]
        source: crate::fetch::FetchError,
    },
    /// Not whole in the time there was. What came is kept.
    #[error("package {0}: not whole in time, the next try goes on")]
    Late(String),
    #[error("package {0}: another process fetches it")]
    Busy(String),
    #[error("package {0}: SHA-256 differs from the repository's")]
    Sha(String),
    #[error("{}: {source}", .path.display())]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// Where the signature of the index at `url` is: `.sig` after its path.
fn sig_url(url: &str) -> String {
    match url.split_once('?') {
        Some((path, query)) => format!("{path}.sig?{query}"),
        None => format!("{url}.sig"),
    }
}

/// The index at `url`, signed by one of `keys` ([`release::check_links_index`]) and no older
/// than one this host has read ([`release::note_links`]).
async fn signed_index(
    url: &str,
    keys: &[VerifyingKey],
    data_dir: &Path,
) -> Result<Vec<RepoEntry>, BringError> {
    let wait = Duration::from_secs(15);
    let sig_at = sig_url(url);
    let (bytes, sig) = tokio::join!(
        crate::fetch::get(url, packages::MAX_INDEX, wait),
        crate::fetch::get(&sig_at, release::MAX_LINKS_SIGNATURE, wait),
    );
    let bytes = bytes.map_err(|e| BringError::Index(e.to_string()))?;
    let sig = sig.map_err(BringError::NoSignature)?;
    let said = release::check_links_index(&bytes, &sig, keys).map_err(BringError::NotSigned)?;
    let list = packages::parse_index(&bytes).map_err(|e| BringError::Index(e.to_string()))?;
    release::note_links(data_dir, said.sequence).map_err(BringError::NotSigned)?;
    Ok(list)
}

/// How many packages are fetched at a time.
const AT_A_TIME: usize = 4;

/// A download that brings nothing for this long is given up.
const IDLE: Duration = Duration::from_secs(20);

/// What [`bring`] did, by package.
#[derive(Debug, Default)]
pub struct Brought {
    pub came: BTreeSet<&'static str>,
    pub failed: BTreeMap<&'static str, BringError>,
}

/// Fetch the packages `needs` of the repository `index` into `data_dir/package-files`, some
/// at a time, for as long as `within`. What is not whole by then is kept (`.<name>-….part`),
/// and the next call goes on with it: a slow line gets there in several.
///
/// This is the fetch that no person asked for. The index is read with its signature
/// (`<index>.sig`, by one of `keys`: the release keys of this build and `updates.keys`), and
/// each package must have the SHA-256 the index names. An index older than one this host has
/// read is not taken (`data_dir/links.seen`). `came` hears of each package as it comes.
pub async fn bring(
    index: &str,
    keys: &[VerifyingKey],
    needs: &Needs,
    data_dir: &Path,
    within: Duration,
    mut came: impl FnMut(),
) -> Result<Brought, BringError> {
    let until = tokio::time::Instant::now() + within;
    let mut out = Brought::default();
    if needs.is_empty() {
        return Ok(out);
    }
    let list = signed_index(index, keys, data_dir).await?;
    let dir = data_dir.join(PACKAGE_FILES);
    std::fs::create_dir_all(&dir).map_err(|e| written(&dir, e))?;
    let mut wait = Vec::new();
    for (name, need) in needs {
        match download_of(index, &list, name, need) {
            Ok(d) => wait.push(d),
            Err(e) => {
                out.failed.insert(name, e);
            }
        }
    }
    let mut late: BTreeSet<&'static str> = wait.iter().map(|d| d.name).collect();
    let mut wait = wait.into_iter();
    let mut run = tokio::task::JoinSet::new();
    loop {
        while run.len() < AT_A_TIME {
            let Some(d) = wait.next() else { break };
            run.spawn(fetch_one(d, dir.clone()));
        }
        match tokio::time::timeout_at(until, run.join_next()).await {
            Ok(Some(Ok((name, r)))) => {
                late.remove(name);
                match r {
                    Ok(()) => {
                        out.came.insert(name);
                        came();
                    }
                    Err(e) => {
                        out.failed.insert(name, e);
                    }
                }
            }
            // a task that ended without its result is told as late
            Ok(Some(Err(e))) => warn!("package fetch: {e}"),
            Ok(None) | Err(_) => break,
        }
    }
    // the rest is cut off with the set
    for name in late {
        out.failed.insert(name, BringError::Late(name.to_owned()));
    }
    Ok(out)
}

/// One package to fetch.
struct Download {
    name: &'static str,
    version: String,
    url: String,
    sha256: String,
    /// The index that names it is the official one.
    official: bool,
}

/// What `entry` needs that this broker is not; `None`: it runs here.
fn other_broker(entry: &RepoEntry) -> Option<String> {
    let mine = wyrm_link_sdk::LINK_PROTOCOL;
    if let Some(p) = entry.wyrm_link.filter(|p| *p != mine) {
        return Some(format!("it speaks link protocol {p}, this broker {mine}"));
    }
    let here = env!("CARGO_PKG_VERSION");
    let least = entry.min_broker.as_deref()?;
    (!wyrm_link_sdk::official::version_at_least(here, least))
        .then(|| format!("it needs wyrmd {least} or newer, this is {here}"))
}

/// The entry of `list` that is package `name` for this host and this broker, and meets `need`.
fn download_of(
    index: &str,
    list: &[RepoEntry],
    name: &'static str,
    need: &Need,
) -> Result<Download, BringError> {
    let entry = list
        .iter()
        .find(|e| e.name == name)
        .ok_or_else(|| BringError::NotListed(name.to_owned()))?;
    if let Some(least) = need.least.filter(|_| !need.met_by(&entry.version)) {
        return Err(BringError::TooOld {
            package: name.to_owned(),
            version: entry.version.clone(),
            least,
        });
    }
    if let Some(needs) = other_broker(entry) {
        return Err(BringError::OtherBroker {
            package: name.to_owned(),
            needs,
        });
    }
    let host = packages::platform();
    let a = entry.asset(&host).ok_or_else(|| BringError::NoBuild {
        package: name.to_owned(),
        host,
    })?;
    let url = wyrm_link_sdk::package::resolve(index, &a.url).map_err(|e| BringError::Url {
        package: name.to_owned(),
        why: e.to_string(),
    })?;
    Ok(Download {
        name,
        version: entry.version.clone(),
        url,
        sha256: a.sha256.to_ascii_lowercase(),
        official: crate::official::is_official_index(Some(index)),
    })
}

fn written(path: &Path, source: std::io::Error) -> BringError {
    BringError::Write {
        path: path.to_owned(),
        source,
    }
}

/// `true` when the file at `path` has this SHA-256.
fn is_whole(path: &Path, sha256: &str) -> bool {
    std::fs::File::open(path)
        .and_then(wyrm_core::hex::sha256_reader)
        .is_ok_and(|(sum, _)| wyrm_core::hex::encode(sum) == sha256)
}

/// The file at `path` is package `name` in `version` and runs here, or why not.
fn fits(path: &Path, name: &str, version: &str) -> Result<(), String> {
    let (is, has) = read_zip(path)
        .and_then(|zip| packages::runs_here(&zip))
        .map_err(|e| e.to_string())?;
    if (is.as_str(), has.as_str()) == (name, version) {
        return Ok(());
    }
    Err(format!("the file is {is} {has}, not {name} {version}"))
}

/// `d` whole, with its SHA-256, as a file in `dir`.
async fn fetch_one(d: Download, dir: PathBuf) -> (&'static str, Result<(), BringError>) {
    let name = d.name;
    let r = fetch_into(d, &dir).await;
    (name, r)
}

async fn fetch_into(d: Download, dir: &Path) -> Result<(), BringError> {
    let name = d.name;
    // named by what it will be: the bytes of another version are not gone on with
    let mark: String = d
        .sha256
        .chars()
        .filter(char::is_ascii_hexdigit)
        .take(16)
        .collect();
    let part = dir.join(format!(".{name}-{mark}.part"));
    let mut f = std::fs::File::options()
        .create(true)
        .append(true)
        .open(&part)
        .map_err(|e| written(&part, e))?;
    // the broker that runs and the check of a newer one may both fetch it
    f.try_lock().map_err(|e| match e {
        std::fs::TryLockError::WouldBlock => BringError::Busy(name.to_owned()),
        std::fs::TryLockError::Error(e) => written(&part, e),
    })?;
    // whole already and not taken: it is not fetched again
    let (known, sha256) = (part.clone(), d.sha256.clone());
    let whole = tokio::task::spawn_blocking(move || is_whole(&known, &sha256))
        .await
        .unwrap_or_default();
    if !whole {
        crate::fetch::resume(&d.url, &mut f, MAX_ZIP as u64, IDLE)
            .await
            .map_err(|source| BringError::Fetch {
                package: name.to_owned(),
                source,
            })?;
    }
    let to = dir.join(format!("{name}-{}.zip", d.version));
    let kept = part.clone();
    let version = d.version.clone();
    tokio::task::spawn_blocking(move || {
        if !is_whole(&part, &d.sha256) {
            // the next try starts from nothing
            f.set_len(0).map_err(|e| written(&part, e))?;
            return Err(BringError::Sha(name.to_owned()));
        }
        fits(&part, name, &d.version).map_err(|why| BringError::Unfit {
            package: name.to_owned(),
            why,
        })?;
        f.sync_all().map_err(|e| written(&part, e))?;
        if d.official {
            let mark = official_mark(&to);
            std::fs::write(&mark, &d.sha256).map_err(|e| written(&mark, e))?;
        }
        std::fs::rename(&part, &to).map_err(|e| written(&to, e))
    })
    .await
    .map_err(|e| written(&kept, std::io::Error::other(e)))??;
    info!(package = name, version, "package fetched");
    Ok(())
}

fn files_of(needs: &Needs) -> String {
    let files: Vec<String> = needs.keys().map(|p| file_of(p)).collect();
    files.join(", ")
}

/// What to do by hand for the packages of `needs`.
fn by_hand(needs: &Needs, data_dir: &Path) -> String {
    format!(
        "put these files, or newer ones, into {}: {}",
        data_dir.join(PACKAGE_FILES).display(),
        files_of(needs)
    )
}

/// Why an update that needs the packages `needs` is refused. The broker that asks shows the
/// last 800 characters (0.4.3 too), so the short names are at the end and the files before.
pub fn refusal(why: &str, needs: &Needs, data_dir: &Path) -> String {
    let names: Vec<&str> = needs.keys().copied().collect();
    format!(
        "this version runs links from packages. Some are missing and were not fetched. Files: \
         {}. Why: {why}. What came is kept: the same update again goes on. Or put the files into \
         {} (their full names: wyrmd check --state). Missing for {}: {}",
        files_of(needs),
        data_dir.join(PACKAGE_FILES).display(),
        packages::platform(),
        names.join(" ")
    )
}

/// What a link says whose driver has no package here.
fn not_here(driver: &str, package: &str, dir: &Path) -> String {
    format!(
        "driver {driver} runs from the package {package}, which is not installed or too old: \
         put {file} or a newer one into {dir} and start the broker again",
        file = file_of(package),
        dir = dir.display(),
    )
}

/// Beside the package file `path` that this broker fetched from the official index: a file
/// with its SHA-256. The check of a new version fetches before that version has a registry,
/// so it is not kept there.
fn official_mark(path: &Path) -> PathBuf {
    path.with_added_extension("official")
}

/// A package file that is not needed any more, and its mark.
fn used_up(path: &Path) {
    for path in [path, &official_mark(path)] {
        if let Err(e) = std::fs::remove_file(path).or_else(wyrm_core::files::gone_ok) {
            warn!("{}: {e}; it stays", path.display());
        }
    }
}

/// How long a download that nobody went on with is kept.
const PART_KEPT: Duration = Duration::from_secs(7 * 86_400);

/// Removes the downloads in `dir` that were not gone on with for [`PART_KEPT`].
fn drop_old_parts(dir: &Path) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name();
        let name = name.to_string_lossy();
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| t.elapsed().is_ok_and(|a| a > PART_KEPT));
        if old && name.starts_with('.') && name.ends_with(".part") {
            used_up(&e.path());
        }
    }
}

/// What makes way for a newer version of a package ([`Control::make_way`]).
struct Way {
    previous: PreviousDef,
    /// The links whose processes ran.
    ran: Vec<LinkDef>,
    /// Links in the broker stopped for the copies: the next router starts them.
    stopped_here: bool,
}

/// An install that failed after it had copied or stopped links of the package. The same file
/// is not tried again.
#[derive(Debug)]
pub(super) struct FailedInstall {
    version: String,
    sha256: String,
    why: String,
}

impl Control {
    /// The files of packages for this broker.
    fn package_files(&self) -> PackageFiles {
        PackageFiles::of(&self.cfg.link_exe, &self.cfg.data_dir)
    }

    /// The package that would run `driver` and is not installed, or only an older one.
    fn missing_package(&self, driver: &str) -> Option<&'static str> {
        package_of(&self.host.drivers(), driver)
            .filter(|p| self.package_mode(p, least_of(p)).is_none())
    }

    /// Refuses a link whose driver has no package here or is in nothing, in words that say
    /// what to do.
    pub(super) fn require_package(&self, driver: &str) -> Result<(), LinkError> {
        if is_unknown(&self.host.drivers(), driver) {
            return Err(LinkError::not_supported(no_driver(driver)));
        }
        match self.missing_package(driver) {
            Some(p) => Err(LinkError::new(
                Status::NotFound,
                not_here(driver, p, &self.cfg.data_dir.join(PACKAGE_FILES))
                    + &self.why_not_installed(p),
            )),
            None => Ok(()),
        }
    }

    fn failed_installs(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, FailedInstall>> {
        self.failed_installs
            .lock()
            .unwrap_or_else(|p| p.into_inner())
    }

    /// The end of a message about `package`: that its file is here and why it does not count.
    fn why_not_installed(&self, package: &str) -> String {
        self.failed_installs()
            .get(package)
            .map(|f| {
                format!(
                    ". The file of {package} {} was not installed: {}. It is tried again when \
                     another file is there or the broker starts",
                    f.version, f.why
                )
            })
            .unwrap_or_default()
    }

    /// The registry has a change that the router needs and that was not told yet.
    fn note_change(&self) {
        *self.unbuilt.lock().unwrap_or_else(|p| p.into_inner()) = Some(std::time::Instant::now());
    }

    /// The time of the change [`Self::note_change`] was told of, once.
    fn take_change(&self) -> Option<std::time::Instant> {
        self.unbuilt
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take()
    }

    /// The packages of the broker's own apps ([`ControlConfig::package_apps`]), from files. At
    /// a start (`follows`) the file here is the version; while the broker runs one that is
    /// installed stays, as the files beside the binary may be those of the next version.
    fn install_apps(self: &Arc<Self>, follows: bool) -> Settled {
        let files = self.package_files();
        let mut out = Settled::default();
        for app in &self.cfg.package_apps {
            out.add(app, &self.install_file(&files, app, least_of(app), follows));
        }
        out
    }

    /// What should run here and cannot, by id, and what to do: the broker's own apps and the
    /// links that nobody stopped, for want of a package, or a process that is not started.
    pub(super) fn not_running(&self) -> BTreeMap<String, String> {
        let dir = self.cfg.data_dir.join(PACKAGE_FILES);
        let mut out = BTreeMap::new();
        for app in &self.cfg.package_apps {
            if self.package_mode(app, None).is_none() {
                let why = not_here(app, app, &dir) + &self.why_not_installed(app);
                out.insert((*app).to_owned(), why);
            }
        }
        let reg = self.snapshot();
        for d in reg.links.values() {
            if d.mode == Mode::External || reg.stopped.contains(&d.id) {
                continue;
            }
            let why = match self.require_package(&d.driver) {
                Err(e) => Some(e.message),
                Ok(()) if d.mode == Mode::Process => self.process_fault(&d.id),
                Ok(()) => None,
            };
            out.extend(why.map(|w| (d.id.clone(), w)));
        }
        out
    }

    /// At a start, before `wyrmd.json5` is applied: the packages of the broker's own apps
    /// and of the links, installed from files; stored links moved onto them. Returns the
    /// links of the file as they run. A package that does not install is logged: its links
    /// fail, the broker starts.
    pub fn provide_packages(self: &Arc<Self>, config: Vec<ConfigLink>) -> Vec<ConfigLink> {
        self.decide_host_grants();
        self.install_apps(true);
        self.install_needed(&self.package_files(), &config);
        self.move_links();
        self.tidy_package_files();
        config.into_iter().map(|l| self.on_package(l)).collect()
    }

    /// Removes from `data_dir/package-files` what is installed (an install that ended before it
    /// did so) and old downloads.
    fn tidy_package_files(&self) {
        let dir = self.cfg.data_dir.join(PACKAGE_FILES);
        drop_old_parts(&dir);
        let files = PackageFiles(vec![dir]);
        for (name, p) in &self.registry().packages {
            for path in files.all(name).iter().filter(|f| is_whole(f, &p.sha256)) {
                used_up(path);
            }
        }
    }

    /// The packages of the stored links, from files, then the links onto them.
    fn move_links(self: &Arc<Self>) -> Settled {
        let mut out = self.install_needed(&self.package_files(), &[]);
        let drivers = self.host.drivers();
        for d in self.registry().links.values() {
            if d.mode == Mode::External {
                continue;
            }
            let Some(package) = package_of(&drivers, &d.driver) else {
                continue;
            };
            match self.move_link(d, package) {
                Ok(moved) => out.changed |= moved,
                Err(e) => {
                    out.failed = true;
                    error!(link = %d.id, package, "not moved onto its package: {}", e.message);
                }
            }
        }
        out
    }

    /// The packages of the stored links and of `config`, from files.
    fn install_needed(self: &Arc<Self>, files: &PackageFiles, config: &[ConfigLink]) -> Settled {
        let mut out = Settled::default();
        for (name, need) in needed(&self.host.drivers(), &self.registry(), config, &[]) {
            out.add(name, &self.install_file(files, name, need.least, false));
        }
        out
    }

    /// Install package `name` from its file, if there is one of version `least` or newer. One
    /// that is installed stays, unless it is older than `least`, its files are gone, or it
    /// `follows` the file (an app of the broker's own) and the file is no older. The version
    /// it replaces is kept as an update of the package keeps it. `true`: it was installed now.
    fn install_file(
        self: &Arc<Self>,
        files: &PackageFiles,
        name: &str,
        least: Option<&str>,
        follows: bool,
    ) -> Result<bool, InstallError> {
        let root = self.packages_root();
        // a registry an update back restored may name files a newer version replaced
        let installed = self
            .registry()
            .packages
            .get(name)
            .filter(|p| packages::dir(&root, p).join(&p.entry).is_file())
            .cloned();
        let met = installed
            .as_ref()
            .is_some_and(|p| at_least(&p.version, least));
        if met && !follows {
            return Ok(false);
        }
        let Some(PackageFile { path, version, zip }) = files.read(name, least) else {
            return Ok(false);
        };
        let sha256 = wyrm_core::hex::sha256_hex(&zip);
        if installed.as_ref().is_some_and(|p| {
            p.sha256 == sha256 || !wyrm_link_sdk::official::version_at_least(&version, &p.version)
        }) {
            return Ok(false);
        }
        if let Some(f) = self.failed_installs().get(name) {
            if f.version == version && f.sha256 == sha256 {
                return Err(InstallError::FailedBefore(f.why.clone()));
            }
        }
        let failed = |e: &InstallError| {
            let f = FailedInstall {
                version: version.clone(),
                sha256: sha256.clone(),
                why: e.to_string(),
            };
            self.failed_installs().insert(name.to_owned(), f);
        };
        let _claim = self.claim_package(name).map_err(InstallError::Claimed)?;
        let source = format!("file {}", path.display());
        let unpacked = packages::unpack(&zip, &root, &source, now_s())?;
        let mut def = unpacked.def.clone();
        def.official = self.is_the_projects(name, &path, &sha256);
        let detail = install_detail(&def, unpacked.app.as_ref());
        let reads = unpacked.reads_state.clone();
        // what an install that ended before its registry record left, or this version with
        // other bytes
        let to = packages::dir(&root, &def);
        crate::nofollow::remove_any(&to)
            .map_err(|e| InstallError::Left(backups::FileError::new(&to, e)))?;
        unpacked.commit(&root)?;
        let before = installed.filter(|p| p.version != def.version);
        let old = before.as_ref().filter(|_| !follows);
        let mut ran = Vec::new();
        let mut stopped_here = false;
        if let Some(old) = old {
            let way = self.make_way(old, &reads).inspect_err(failed)?;
            def.previous = Some(Box::new(way.previous));
            (ran, stopped_here) = (way.ran, way.stopped_here);
        }
        let put = self.register(&def).inspect_err(|e| {
            if old.is_some() {
                failed(e);
            }
            if stopped_here {
                self.note_change();
            }
            self.keep_version(before.as_ref(), &def);
        });
        if put.is_ok() {
            self.give_unasked(&def);
            // a process keeps the program it was started with
            self.stop_processes(&ran);
        }
        self.start_processes(&ran);
        put?;
        self.failed_installs().remove(name);
        if let Some(old) = old {
            updates::drop_older_version(old, &def, &root);
        }
        self.record(
            "system",
            AuditOp::PackageInstall,
            &def.name,
            Status::Ok,
            &detail,
        );
        info!(package = %def.name, version = %def.version, "package installed from {}", path.display());
        if path.starts_with(self.cfg.data_dir.join(PACKAGE_FILES)) {
            used_up(&path);
        }
        Ok(true)
    }

    /// The file at `path` with these bytes is the project's package `name` (ADR 0085 §4): it
    /// lies beside the broker's binary, where who writes can replace the broker, or this
    /// broker fetched it from the official index.
    fn is_the_projects(&self, name: &str, path: &Path, sha256: &str) -> bool {
        crate::official::embedded().by_package(name).is_some()
            && (!path.starts_with(self.cfg.data_dir.join(PACKAGE_FILES))
                || std::fs::read_to_string(official_mark(path)).is_ok_and(|s| s == sha256))
    }

    /// `new` was not registered: the component of the version `before` is the published one
    /// again, as an update by a person leaves it, and the files of `new` go.
    fn keep_version(&self, before: Option<&PackageDef>, new: &PackageDef) {
        let Some(before) = before else { return };
        if before.kind == PackageKind::Wasm {
            if let Err(e) = self.publish_component(before) {
                error!(package = %before.name, version = %before.version, "its component is not back: {e}");
            }
        }
        let left = packages::dir(&self.packages_root(), new);
        if let Err(e) = crate::nofollow::remove_any(&left) {
            warn!(package = %new.name, version = %new.version, "its files stay: {e}");
        }
    }

    /// `def` as the installed version of its package.
    fn register(&self, def: &PackageDef) -> Result<(), InstallError> {
        if def.kind == PackageKind::Wasm {
            self.publish_component(def)?;
        }
        self.apply(Op::PutPackage(def.clone()))
            .map(drop)
            .map_err(InstallError::Registry)
    }

    /// Before the version `old` of a package is replaced by one that reads the store formats
    /// `reads`: a restore point of each of its links, as an update by a person takes them.
    /// The links stop for that when the store format changes.
    fn make_way(&self, old: &PackageDef, reads: &[u32]) -> Result<Way, InstallError> {
        let changes_state = !reads.contains(&old.state());
        let links = updates::links_of(self, &old.name);
        let ran: Vec<LinkDef> = links
            .iter()
            .filter(|l| l.mode == Mode::Process && self.supervisor.state(&l.id).is_some())
            .cloned()
            .collect();
        let stopped_here = changes_state && self.stop_embedded(&links);
        if changes_state {
            self.stop_processes(&ran);
        }
        let mut points = Vec::new();
        for l in &links {
            let made = self.restore_point_now(&l.id, &old.name, &old.version, None);
            let (status, detail) = match &made {
                Ok(p) => (
                    Status::Ok,
                    format!("{} {} {} {} B", p.id, old.name, old.version, p.size),
                ),
                Err(e) => (Status::InternalError, e.to_string()),
            };
            self.record("system", AuditOp::RestorePoint, &l.id, status, &detail);
            match made {
                Ok(p) => points.push((l.id.clone(), p.id)),
                Err(source) => {
                    self.start_processes(&ran);
                    if stopped_here {
                        self.note_change();
                    }
                    let link = l.id.clone();
                    let e = updates::TakePointError::Point { link, source };
                    return Err(updates::UpdateError::Point(e).into());
                }
            }
        }
        let now = now_s();
        Ok(Way {
            previous: PreviousDef {
                def: old.bare(),
                keep_until: now + self.keep_previous_s(),
                replaced: now,
                changes_state,
                points,
            },
            ran,
            stopped_here,
        })
    }

    /// Stops those of `links` that run in the broker; `true`: there was one. The rebuild of the
    /// router starts them again. As [`Self::stop_processes`], on a blocking thread.
    fn stop_embedded(&self, links: &[LinkDef]) -> bool {
        let running = self
            .embedded
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        let here = running.ids();
        let mut any = false;
        for l in links.iter().filter(|l| here.contains(&l.id)) {
            tokio::runtime::Handle::current().block_on(running.stop(&l.id));
            any = true;
        }
        any
    }

    /// Stops the processes of `links`. There are some only while the broker runs, and then
    /// this is on a blocking thread ([`Control::settle`]).
    fn stop_processes(&self, links: &[LinkDef]) {
        for l in links {
            tokio::runtime::Handle::current().block_on(self.supervisor.stop(&l.id));
        }
    }

    /// Starts the processes of `links`, each on the installed version of its package.
    fn start_processes(&self, links: &[LinkDef]) {
        // as they are now: the new version may have brought grants
        let reg = self.registry();
        let now = links.iter().filter_map(|l| reg.links.get(&l.id));
        for l in now {
            match self.proc_spec(l) {
                Ok(spec) => self.supervisor.start(spec),
                Err(e) => warn!(link = %l.id, "not started: {}", e.message),
            }
        }
    }

    /// How the installed package `name`, of version `least` or newer, runs its links.
    fn package_mode(&self, name: &str, least: Option<&str>) -> Option<Mode> {
        let reg = self.snapshot();
        let p = reg.packages.get(name)?;
        at_least(&p.version, least).then(|| p.kind.mode())
    }

    /// The stored link `d` onto the installed package `name`; nothing when it is not
    /// installed, or older than the driver it replaces. `true`: it moved. `busy` while an operation
    /// has the link or that package, or when `d` is not what it is: [`bring_missing`] tries
    /// again, ever more seldom, and so does the next router.
    pub(super) fn move_link(&self, d: &LinkDef, name: &str) -> Result<bool, LinkError> {
        let Some(mode) = self.package_mode(name, least_of(name)) else {
            return Ok(false);
        };
        // on a package it has what it had; one that ran in the broker had no limit to name
        let host = self.unasked(&format!("{}{name}", packages::DRIVER_PREFIX), mode);
        // the links of a package do not grow while an operation has it
        let _package = self.claim_package(name)?;
        let _edit = self.edit_of(d)?;
        self.set_package(d, name, mode, host, None, "system")?;
        Ok(true)
    }

    /// The link `d` runs from package `name` in `mode` from its next start, with `host` beside
    /// what it has of the host and with `params`, when they change. All of it or nothing.
    ///
    /// It writes what it is given and asks for no answer ([`Accepted`]). Two may call it:
    /// `Admin::put_on`, which takes one, and [`Self::move_link`], for the system, with what the
    /// link gets unasked. Any other path goes through `put_on`.
    pub(super) fn set_package(
        &self,
        d: &LinkDef,
        name: &str,
        mode: Mode,
        host: HostGrants,
        params: Option<Vec<u8>>,
        sub: &str,
    ) -> Result<(), LinkError> {
        let internal = |e: String| LinkError::internal(e);
        let token_hash = if mode.is_remote() && d.token_hash.is_empty() {
            if self.cfg.link_endpoint.is_none() {
                return Err(LinkError::not_supported(
                    "process mode needs a tls/ listener",
                ));
            }
            self.new_token_for(&d.id, mode)?.0
        } else {
            d.token_hash.clone()
        };
        if mode.is_remote() {
            self.link_cert(&d.id).map_err(|e| internal(e.to_string()))?;
        }
        self.apply(Op::SetLinkPackage {
            id: d.id.clone(),
            package: name.to_owned(),
            mode,
            token_hash,
            host: Some(host.clone()),
            params: params.filter(|p| *p != d.params),
        })
        .map_err(|e| internal(e.to_string()))?;
        if !host.is_empty() {
            self.record_host(&d.id, &host, sub);
        }
        self.record(
            sub,
            AuditOp::Update,
            &d.id,
            Status::Ok,
            &format!(
                "driver {} runs from package {name} ({})",
                d.driver,
                mode.name()
            ),
        );
        info!(link = %d.id, driver = %d.driver, package = name, mode = mode.name(), "link moved onto its package");
        Ok(())
    }

    /// The driver of a new link on `driver` with `params`: a driver of the build that runs one
    /// component is the installed package of that component.
    pub(super) fn of_component(&self, driver: &str, mode: Option<Mode>, params: &Value) -> String {
        let one = params_reach::is_one_component(driver);
        let mode = mode.unwrap_or(Mode::Embedded);
        let named = match one {
            true => params_reach::packages_in(driver, mode, params),
            false => BTreeSet::new(),
        };
        let reg = self.snapshot();
        let installed = named.iter().find(|name| reg.packages.contains_key(*name));
        installed.map_or(driver.to_owned(), |name| {
            format!("{}{name}", packages::DRIVER_PREFIX)
        })
    }

    /// The link `def` of a backup as it runs here: on the package of its driver where this
    /// build does not have it, in the mode of that package.
    pub(super) fn onto_package(&self, def: &mut LinkDef) -> Result<(), LinkError> {
        if def.mode == Mode::External {
            return Ok(());
        }
        let Some(p) = package_of(&self.host.drivers(), &def.driver) else {
            return Ok(());
        };
        self.require_package(&def.driver)?;
        if let Some(mode) = self.package_mode(p, None) {
            def.driver = format!("{}{p}", packages::DRIVER_PREFIX);
            def.mode = mode;
            // decided for a driver of the build: the package is asked what it needs
            def.host = None;
        }
        Ok(())
    }

    /// A link of `wyrmd.json5` as it runs: on the installed package of its driver, or as it
    /// is written.
    fn on_package(&self, l: ConfigLink) -> ConfigLink {
        if l.driver.starts_with(packages::DRIVER_PREFIX) {
            let named = self.package_in_config.lock();
            let mut named = named.unwrap_or_else(|p| p.into_inner());
            named.insert(l.id.clone());
        }
        if l.mode == Mode::External {
            return l;
        }
        // one that was moved stays on its package, also with a build that has the driver
        let on = match moved(&self.registry(), &l) {
            Some(p) => Some((p, None)),
            None => package_of(&self.host.drivers(), &l.driver).map(|p| (p, least_of(p))),
        };
        let on = on.and_then(|(p, least)| Some((p, self.package_mode(p, least)?)));
        match on {
            Some((package, mode)) => ConfigLink {
                driver: format!("{}{package}", packages::DRIVER_PREFIX),
                mode,
                ..l
            },
            None => l,
        }
    }

    /// The packages the stored links and the broker's own apps miss and that have no file here.
    async fn missing_now(self: &Arc<Self>) -> Needs {
        let ctl = Arc::clone(self);
        // reads package files
        tokio::task::spawn_blocking(move || {
            let files = ctl.package_files();
            let apps = &ctl.cfg.package_apps;
            missing(&ctl.host.drivers(), &ctl.registry(), &[], apps, &files)
        })
        .await
        .unwrap_or_default()
    }
}

/// The longest one round of fetches in the background takes.
const FETCH_ROUND: Duration = Duration::from_secs(1800);

/// What a look at the package files did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Settled {
    /// A package was installed or a link moved: the router is built again for it.
    changed: bool,
    /// Something here was not installed or not moved.
    failed: bool,
}

impl Settled {
    /// Takes what [`Control::install_file`] said of `package`.
    fn add(&mut self, package: &str, r: &Result<bool, InstallError>) {
        match r {
            Ok(installed) => self.changed |= installed,
            Err(e) => {
                self.failed = true;
                match e {
                    InstallError::FailedBefore(_) => debug!(package, "{e}"),
                    _ => error!(package, "not installed: {e}"),
                }
            }
        }
    }

    fn and(self, other: Self) -> Self {
        Self {
            changed: self.changed || other.changed,
            failed: self.failed || other.failed,
        }
    }
}

/// How often in a row packages were looked for in vain, and when the next try is. It is the
/// broker's, not the task's: a rebuild of the router does not start it again.
#[derive(Debug, Default)]
pub(super) struct Tries {
    failures: u32,
    next: Option<tokio::time::Instant>,
}

impl Control {
    fn tries(&self) -> std::sync::MutexGuard<'_, Tries> {
        self.fetch_tries.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The packages that have a file here, installed, and the links on them. A rebuild of the
    /// router waits for it, but not for ever: what goes on after that says here what it changed,
    /// and the task of the next router waits for its end and asks for the rebuild.
    async fn settle(self: &Arc<Self>) -> Settled {
        let ctl = Arc::clone(self);
        let failed = Settled {
            changed: false,
            failed: true,
        };
        tokio::task::spawn_blocking(move || match ctl.busy() {
            Ok(_busy) => {
                let _one = ctl.settling.lock().unwrap_or_else(|p| p.into_inner());
                let settled = ctl.install_apps(false).and(ctl.move_links());
                if settled.changed {
                    ctl.note_change();
                }
                settled
            }
            // the next router goes on
            Err(_) => failed,
        })
        .await
        .unwrap_or_else(|e| {
            warn!("packages not installed: {e}");
            failed
        })
    }
}

/// Installs the packages that have a file here and moves the links onto them, fetches those
/// the links and the broker's own apps miss from [`ControlConfig::missing_from`], each
/// installed as it comes, and has the router built again for them. What is not to be had or
/// was not installed is tried again, ever more seldom. Ends when nothing is missing.
pub(super) async fn bring_missing(ctl: Arc<Control>) {
    let asked = Arc::clone(&ctl);
    bring_and(ctl, move |at| {
        asked.schedule_reload_since(Rebuild::Links, "packages of links", at)
    })
    .await;
}

/// [`bring_missing`], with `reload` to ask for the rebuild a change of that time needs.
async fn bring_and(ctl: Arc<Control>, reload: impl Fn(std::time::Instant)) {
    loop {
        // also what a task before this one fetched, or an install that failed
        let settled = ctl.settle().await;
        if let Some(at) = ctl.take_change() {
            reload(at);
        }
        let from = match &ctl.cfg.missing_from {
            Some(index) => Some((index, ctl.missing_now().await)).filter(|(_, n)| !n.is_empty()),
            None => None,
        };
        if from.is_none() && !settled.failed {
            *ctl.tries() = Tries::default();
            return;
        }
        let next = ctl.tries().next;
        if let Some(at) = next {
            tokio::time::sleep_until(at).await;
        }
        if let Some((index, needs)) = from {
            fetch_round(&ctl, index, &needs, &reload).await;
        }
        let mut tries = ctl.tries();
        tries.failures = tries.failures.saturating_add(1);
        let wait = install::repository_retry(tries.failures);
        tries.next = Some(tokio::time::Instant::now() + wait);
    }
}

/// The rebuild for a package waits this long for the next ones: it cuts off the fetches that
/// still run (they go on where they were).
const GATHER: Duration = Duration::from_secs(10);

/// One round of fetches of `needs`, each package installed as it comes. The first round in
/// vain says why.
async fn fetch_round(
    ctl: &Arc<Control>,
    index: &str,
    needs: &Needs,
    reload: &impl Fn(std::time::Instant),
) {
    let dir = &ctl.cfg.data_dir;
    let first = ctl.tries().failures == 0;
    let (tx, mut came) = mpsc::unbounded_channel();
    let tell = move || {
        // the receiver lives as long as the fetch
        if tx.send(()).is_err() {
            debug!("a package came after its round");
        }
    };
    let keys = &ctl.cfg.updates.keys;
    let mut fetch = std::pin::pin!(bring(index, keys, needs, dir, FETCH_ROUND, tell));
    let mut due: Option<tokio::time::Instant> = None;
    let brought = loop {
        let at = due.unwrap_or_else(tokio::time::Instant::now);
        tokio::select! {
            r = &mut fetch => break r,
            Some(()) = came.recv() => {
                if ctl.settle().await.changed {
                    due.get_or_insert_with(|| tokio::time::Instant::now() + GATHER);
                }
            }
            () = tokio::time::sleep_until(at), if due.is_some() => {
                due = None;
                if let Some(at) = ctl.take_change() {
                    reload(at);
                }
            }
        }
    };
    // what came with the end of the round
    ctl.settle().await;
    if let Some(at) = ctl.take_change() {
        reload(at);
    }
    match brought {
        Ok(b) => {
            for (package, e) in b.failed.iter().filter(|_| first) {
                warn!(package, "{e}; trying again");
            }
        }
        Err(e) if first => warn!(
            "{e}; trying again. Or {} and start the broker again",
            by_hand(needs, dir)
        ),
        Err(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{control_hosted, control_tweaked};
    use super::*;
    use crate::packages::testkit::zip_of;

    struct Has(&'static [&'static str]);

    impl EmbeddedHost for Has {
        fn drivers(&self) -> Vec<&'static str> {
            self.0.to_vec()
        }
        fn validate(&self, _: &str, _: &Value) -> Result<(), LinkError> {
            Ok(())
        }
        fn start(
            &self,
            _: Session,
            _: LinkConfig,
            _: String,
            _: Value,
        ) -> BoxFut<'static, Result<Box<dyn RunningLink>, LinkError>> {
            Box::pin(async { Err(LinkError::internal("not here")) })
        }
    }

    fn package(name: &str, version: &str) -> Vec<u8> {
        let m = serde_json::json!({
            "name": name, "version": version, "wyrm_link": wyrm_link_sdk::LINK_PROTOCOL,
            "kind": "process", "entries": { packages::platform(): "bin/run" },
        });
        zip_of(&[
            (packages::MANIFEST, m.to_string().as_bytes(), 0o644),
            ("bin/run", version.as_bytes(), 0o755),
        ])
        .unwrap()
    }

    fn put(ctl: &Control, file: &str, zip: &[u8]) {
        let dir = ctl.cfg.data_dir.join(PACKAGE_FILES);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(file), zip).unwrap();
    }

    fn stored(id: &str, driver: &str) -> LinkDef {
        LinkDef {
            id: id.into(),
            driver: driver.into(),
            mode: Mode::Embedded,
            params: encode_params(&Value::Map(
                [("k".to_owned(), Value::UInt(7))].into_iter().collect(),
            ))
            .unwrap(),
            token_hash: String::new(),
            rev: 4,
            origin: Origin::Runtime,
            created: 1,
            display: Some("Boiler".into()),
            granted: None,
            log_level: None,
            host: None,
            grants: vec![crate::registry::LinkGrant::new(
                "wy/s/storage/x",
                Perm::Read,
            )],
        }
    }

    /// The need of a link `plc` for `package`.
    fn of(package: &'static str) -> Needs {
        let need = Need {
            least: least_of(package),
            links: ["plc".to_owned()].into(),
        };
        Needs::from([(package, need)])
    }

    fn config(id: &str, driver: &str) -> ConfigLink {
        ConfigLink {
            id: id.into(),
            driver: driver.into(),
            mode: Mode::Embedded,
            params: Value::Map(Default::default()),
        }
    }

    #[test]
    fn a_file_is_of_its_package_alone() {
        for (file, name, is) in [
            ("modbus.zip", "modbus", true),
            ("modbus-0.4.3-linux-x86_64.zip", "modbus", true),
            ("alarm-0.4.3.zip", "alarm", true),
            ("alarm-process-0.4.3-linux-x86_64.zip", "alarm", false),
            ("modbusx.zip", "modbus", false),
            ("modbus-0.4.3.zip.part", "modbus", false),
            ("wyrmd", "modbus", false),
        ] {
            assert_eq!(is_file_of(file, name), is, "{file} {name}");
        }
    }

    /// Of several files of one package the newest is taken, by the numbers of its version.
    #[test]
    fn the_newest_file_of_a_package_is_taken() {
        let ctl = control_hosted("provide-newest", Arc::new(Has(&[])));
        for v in ["0.9.0", "0.10.0", "0.2.0"] {
            put(&ctl, &format!("modbus-{v}.zip"), &package("modbus", v));
        }
        assert_eq!(
            ctl.package_files().read("modbus", None).unwrap().version,
            "0.10.0"
        );
    }

    /// A file whose version is not numbers does not hide one that is new enough.
    #[test]
    fn a_version_without_numbers_hides_no_other() {
        let ctl = control_hosted("provide-odd", Arc::new(Has(&[])));
        for v in ["nightly", "1.0.0", "2.0.0"] {
            put(&ctl, &format!("modbus-1{v}.zip"), &package("modbus", v));
        }
        let of = |least| ctl.package_files().read("modbus", least).unwrap().version;
        assert_eq!(of(Some("1.0.0")), "2.0.0");
        std::fs::remove_file(
            ctl.cfg
                .data_dir
                .join(PACKAGE_FILES)
                .join("modbus-12.0.0.zip"),
        )
        .unwrap();
        assert_eq!(of(Some("1.0.0")), "1.0.0");
    }

    /// The driver a build lost: its stored link runs from the package and keeps what it is.
    #[test]
    fn a_stored_link_moves_onto_the_package_of_its_driver() {
        let ctl = control_tweaked("provide-move", |c| {
            c.link_endpoint = Some("tls/127.0.0.1:1".into());
        });
        let old = stored("plc", "modbus");
        ctl.apply(Op::Install(old.clone())).unwrap();
        put(&ctl, "modbus-1.0.0-x.zip", &package("modbus", "1.0.0"));
        ctl.provide_packages(Vec::new());
        let new = ctl.registry().links["plc"].clone();
        assert_eq!(
            (new.driver.as_str(), new.mode),
            ("pkg:modbus", Mode::Process)
        );
        assert!(!new.token_hash.is_empty());
        let kept = LinkDef {
            driver: old.driver.clone(),
            mode: old.mode,
            token_hash: String::new(),
            host: None,
            ..new.clone()
        };
        assert_eq!(kept, old);
        assert!(ctl.link_dir("plc").unwrap().join("token").is_file());
        // again: nothing changes, the token stays
        ctl.provide_packages(Vec::new());
        assert_eq!(ctl.registry().links["plc"], new);
        // the package is held as any package of a link
        assert!(ctl.apply(Op::RemovePackage("modbus".into())).is_err());
    }

    /// An installed package older than the manifest names does not replace the driver a build
    /// lost: the newer file does, for the stored link and the one of the config.
    #[test]
    fn an_older_package_does_not_replace_the_driver() {
        let ctl = control_tweaked("provide-older", |c| {
            c.link_endpoint = Some("tls/127.0.0.1:1".into());
        });
        let least = least_of("modbus").unwrap();
        put(&ctl, "modbus.zip", &package("modbus", "0.0.1"));
        ctl.install_file(&ctl.package_files(), "modbus", None, false)
            .unwrap();
        ctl.apply(Op::Install(stored("plc", "modbus"))).unwrap();
        let ask = || {
            missing(
                &[],
                &ctl.registry(),
                &[config("c", "modbus")],
                &[],
                &ctl.package_files(),
            )
        };
        assert_eq!(ask()["modbus"].least, Some(least));
        let l = ctl.provide_packages(vec![config("c", "modbus")]);
        assert_eq!(l[0].driver, "modbus");
        assert_eq!(ctl.registry().links["plc"].driver, "modbus");
        ctl.require_package("modbus").unwrap_err();
        // the version of the manifest beside it is taken
        put(&ctl, "modbus-new.zip", b"");
        put(&ctl, "modbus-1.zip", &package("modbus", least));
        assert!(ask().is_empty());
        let l = ctl.provide_packages(vec![config("c", "modbus")]);
        assert_eq!(l[0].driver, "pkg:modbus");
        assert_eq!(ctl.registry().links["plc"].driver, "pkg:modbus");
        let now = ctl.registry().packages["modbus"].clone();
        assert_eq!(now.version, least);
        assert_eq!(now.previous.unwrap().def.version, "0.0.1");
        // a link that is on its package keeps the version an operator gave it
        ctl.bootstrap(&l).unwrap();
        put(&ctl, "modbus-1.zip", &package("modbus", "0.0.2"));
        let mut back = ctl.registry().packages["modbus"].clone();
        back.version = "0.0.1".into();
        ctl.apply(Op::PutPackage(back)).unwrap();
        assert!(ask().is_empty());
        let l = ctl.provide_packages(vec![config("c", "modbus")]);
        assert_eq!(l[0].driver, "pkg:modbus");
        assert_eq!(ctl.registry().packages["modbus"].version, "0.0.1");
    }

    /// A zip goes when its package is installed from it, a download when nobody went on with it.
    #[test]
    fn package_files_that_are_used_up_go() {
        let ctl = control_tweaked("provide-tidy", |c| {
            c.link_endpoint = Some("tls/127.0.0.1:1".into());
        });
        let dir = ctl.cfg.data_dir.join(PACKAGE_FILES);
        let here = || {
            let mut l: Vec<String> = std::fs::read_dir(&dir)
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            l.sort();
            l
        };
        ctl.apply(Op::Install(stored("plc", "modbus"))).unwrap();
        let zip = package("modbus", "1.0.0");
        put(&ctl, "modbus-1.0.0.zip", &zip);
        put(&ctl, "snmp-1.0.0.zip", &package("snmp", "1.0.0"));
        put(&ctl, ".new-1.part", b"x");
        put(&ctl, ".old-1.part", b"x");
        let long_ago = std::time::SystemTime::now() - PART_KEPT - Duration::from_secs(60);
        std::fs::File::options()
            .append(true)
            .open(dir.join(".old-1.part"))
            .unwrap()
            .set_modified(long_ago)
            .unwrap();
        ctl.provide_packages(Vec::new());
        assert_eq!(ctl.registry().links["plc"].driver, "pkg:modbus");
        assert_eq!(here(), [".new-1.part", "snmp-1.0.0.zip"]);
        // left by an install that ended before
        put(&ctl, "modbus-1.0.0.zip", &zip);
        ctl.provide_packages(Vec::new());
        assert_eq!(here(), [".new-1.part", "snmp-1.0.0.zip"]);
    }

    /// The version that a file replaces is kept with restore points of its links, and with
    /// whether the store format changes; a process that runs is started again on the new one.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_replaced_version_has_restore_points() {
        replaced_version("provide-points", 1).await;
        replaced_version("provide-points-state", 2).await;
    }

    /// A version that writes store format `state` replaces one that writes 1.
    async fn replaced_version(name: &str, state: u32) {
        let ctl = control_tweaked(name, |c| {
            c.link_endpoint = Some("tls/127.0.0.1:1".into());
        });
        let least = least_of("modbus").unwrap();
        let zip = |v: &str, state: u32| {
            let m = serde_json::json!({
                "name": "modbus", "version": v, "wyrm_link": wyrm_link_sdk::LINK_PROTOCOL,
                "kind": "process", "entries": { packages::platform(): "run" },
                "state": state, "reads_state": [state],
            });
            let run = format!("#!/bin/sh\necho {v} >> \"$WYRM_DATA_DIR/ran\"\nexec sleep 60\n");
            zip_of(&[
                (packages::MANIFEST, m.to_string().as_bytes(), 0o644),
                ("run", run.as_bytes(), 0o755),
            ])
            .unwrap()
        };
        put(&ctl, "modbus-0.zip", &zip("0.0.1", 1));
        ctl.install_file(&ctl.package_files(), "modbus", None, false)
            .unwrap();
        let mut old = stored("old", "pkg:modbus");
        old.mode = Mode::Process;
        old.token_hash = ctl.new_token_for("old", Mode::Process).unwrap().0;
        ctl.apply(Op::Install(old.clone())).unwrap();
        ctl.supervisor.start(ctl.proc_spec(&old).unwrap());
        let ran = ctl.link_dir("old").unwrap().join("data/ran");
        let runs = async |want: &str| {
            let until = std::time::Instant::now() + WITHIN;
            while std::fs::read_to_string(&ran).unwrap_or_default() != want {
                assert!(std::time::Instant::now() < until, "{want:?} did not run");
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        runs("0.0.1\n").await;
        ctl.apply(Op::Install(stored("plc", "modbus"))).unwrap();
        put(&ctl, "modbus-1.zip", &zip(least, state));
        assert!(ctl.settle().await.changed);
        let now = ctl.registry().packages["modbus"].clone();
        let previous = now.previous.unwrap();
        assert_eq!(
            (now.version.as_str(), previous.changes_state),
            (least, state != 1)
        );
        assert_eq!(previous.points.len(), 1);
        assert_eq!(previous.points[0].0, "old");
        assert!(
            crate::restore_point::file(&ctl.restore_root(), "old", &previous.points[0].1).is_ok()
        );
        runs(&format!("0.0.1\n{least}\n")).await;
        ctl.supervisor.stop_all().await;
    }

    /// A link of `wyrmd.json5` runs from the package, and a later start does not take it back.
    #[test]
    fn a_link_of_the_config_runs_from_the_package() {
        let ctl = control_tweaked("provide-config", |c| {
            c.link_endpoint = Some("tls/127.0.0.1:1".into());
        });
        put(&ctl, "modbus.zip", &package("modbus", "1.0.0"));
        for _ in 0..2 {
            let links = ctl.provide_packages(vec![config("plc", "modbus")]);
            ctl.bootstrap(&links).unwrap();
            let d = ctl.registry().links["plc"].clone();
            assert_eq!(
                (d.driver.as_str(), d.mode, d.rev),
                ("pkg:modbus", Mode::Process, 1)
            );
        }
    }

    /// Without the package the broker starts, the link stays as it is and says what it needs.
    #[test]
    fn a_missing_package_holds_only_its_link() {
        let ctl = control_hosted("provide-missing", Arc::new(Has(&["quick"])));
        let links = ctl.provide_packages(vec![config("plc", "modbus"), config("q", "quick")]);
        ctl.bootstrap(&links).unwrap();
        assert_eq!(ctl.registry().links["plc"].driver, "modbus");
        let e = ctl.require_package("modbus").unwrap_err();
        assert!(
            e.message
                .contains("package modbus, which is not installed or too old: put modbus-"),
            "{}",
            e.message
        );
        ctl.require_package("quick").unwrap();
        ctl.require_package("pkg:any").unwrap();
    }

    /// A link whose driver is in nothing does not run and says so; the broker starts and its
    /// other links run.
    #[test]
    fn an_unknown_driver_holds_only_its_link() {
        let ctl = control_hosted("provide-unknown", Arc::new(Has(&["quick"])));
        let links = ctl.provide_packages(vec![config("z", "nothing"), config("q", "quick")]);
        ctl.bootstrap(&links).unwrap();
        let told = ctl.not_running();
        assert_eq!(told.keys().collect::<Vec<_>>(), ["z"]);
        assert!(told["z"].contains("driver nothing is not in this build"));
        assert_eq!(without_driver(&["quick"], &ctl.registry()), ["z (nothing)"]);
        let said = not_here_yet(&["quick"], &links, &[], Path::new("/x"), &ctl.cfg.data_dir);
        assert!(
            said.len() == 1 && said[0].starts_with("links.z: "),
            "{said:?}"
        );
        // one that is stopped is no fault
        ctl.apply(Op::SetLinkStopped {
            id: "z".into(),
            stopped: true,
        })
        .unwrap();
        assert!(ctl.not_running().is_empty());
        assert!(without_driver(&["quick"], &ctl.registry()).is_empty());
    }

    /// The end of a refused update that the broker shows names every package there is.
    #[test]
    fn the_end_of_a_refusal_names_every_package() {
        let all: Needs = crate::official::embedded()
            .links
            .iter()
            .filter_map(|l| l.package())
            .map(|p| (p, Need::default()))
            .collect();
        assert!(all.len() > 20);
        let dir = Path::new("/var/lib/wyrm");
        let text = refusal(&"x".repeat(100), &all, dir);
        let shown: String = text.chars().skip(text.chars().count() - 800).collect();
        assert!(
            shown.contains("into /var/lib/wyrm/package-files"),
            "{shown}"
        );
        let names: Vec<&str> = shown.rsplit(": ").next().unwrap().split(' ').collect();
        assert!(names.iter().eq(all.keys()), "{shown}");
        assert!(text.contains(&file_of("modbus")));
    }

    #[test]
    fn missing_names_the_packages_and_who_needs_them() {
        let ctl = control_hosted("provide-names", Arc::new(Has(&["mqtt"])));
        for (id, driver) in [("a", "modbus"), ("b", "modbus"), ("c", "mqtt")] {
            ctl.apply(Op::Install(stored(id, driver))).unwrap();
        }
        let files = ctl.package_files();
        let ask = |config: &[ConfigLink]| {
            missing(&["mqtt"], &ctl.registry(), config, &["dql"], &files)
                .into_iter()
                .map(|(p, n)| format!("{p}:{}", n.links.into_iter().collect::<Vec<_>>().join(",")))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            ask(&[config("d", "uplink-mqtt")]),
            ["dql:dql", "modbus:a,b", "uplink-mqtt:d"]
        );
        // a file of another host or another package does not count
        put(&ctl, "modbus.zip", &package("snmp", "1.0.0"));
        assert_eq!(ask(&[]), ["dql:dql", "modbus:a,b"]);
        put(&ctl, "modbus.zip", &package("modbus", "1.0.0"));
        assert_eq!(ask(&[]), ["dql:dql"]);
    }

    /// An app of the broker's own follows the file beside the binary, never backwards; the
    /// package of a link stays until someone updates it.
    #[test]
    fn an_own_app_follows_its_file() {
        let ctl = control_tweaked("provide-app", |c| c.package_apps = vec!["scheduler"]);
        let has = |v: &str| {
            assert_eq!(ctl.registry().packages["scheduler"].version, v);
        };
        // an older one than the build's own is none
        put(&ctl, "scheduler.zip", &package("scheduler", "0.0.1"));
        ctl.provide_packages(Vec::new());
        assert!(ctl.registry().packages.is_empty());
        for (file, installed) in [("1.0.0", "1.0.0"), ("1.1.0", "1.1.0"), ("1.0.5", "1.1.0")] {
            put(&ctl, "scheduler.zip", &package("scheduler", file));
            ctl.provide_packages(Vec::new());
            has(installed);
        }
        // its files are gone (an update back removed them): the file here brings its own
        std::fs::remove_dir_all(ctl.packages_root()).unwrap();
        ctl.provide_packages(Vec::new());
        has("1.0.5");
    }

    /// An update back to a build that has the driver leaves the link on its package.
    #[test]
    fn a_build_with_the_driver_leaves_a_moved_link() {
        let ctl = control_hosted("provide-back", Arc::new(Has(&["modbus"])));
        let mut def = stored("plc", "pkg:modbus");
        def.mode = Mode::Process;
        def.origin = Origin::Config;
        def.token_hash = "x".into();
        put(&ctl, "modbus.zip", &package("modbus", "1.0.0"));
        ctl.install_file(&ctl.package_files(), "modbus", None, false)
            .unwrap();
        ctl.apply(Op::Install(def)).unwrap();
        let l = ctl.on_package(config("plc", "modbus"));
        assert_eq!((l.driver.as_str(), l.mode), ("pkg:modbus", Mode::Process));
        assert_eq!(ctl.on_package(config("new", "modbus")).driver, "modbus");
    }

    /// ADR 0086: a link that a person put on the other form of its driver stays there, and
    /// a new one gets the form that the manifest prefers.
    #[test]
    fn a_link_stays_on_the_form_it_is_on() {
        let ctl = control_hosted("provide-form", Arc::new(Has(&[])));
        put(&ctl, "snmp-wasm.zip", &package("snmp-wasm", "1.0.0"));
        ctl.install_file(&ctl.package_files(), "snmp-wasm", None, false)
            .unwrap();
        let mut def = stored("sw", "pkg:snmp-wasm");
        def.origin = Origin::Config;
        ctl.apply(Op::Install(def)).unwrap();
        let reg = ctl.registry();
        let of = |id: &str| {
            let links = [config(id, "snmp")];
            let need = needed(&[], &reg, &links, &[]);
            need.into_iter()
                .filter(|(_, n)| n.links.contains(id))
                .map(|(p, n)| (p, n.least.is_some()))
                .collect::<Vec<_>>()
        };
        assert_eq!(of("sw"), [("snmp-wasm", false)]);
        assert_eq!(of("new"), [("snmp", true)]);
        assert_eq!(moved(&reg, &config("sw", "snmp")), Some("snmp-wasm"));
        // the package of another driver is not a form of this one
        assert_eq!(moved(&reg, &config("sw", "modbus")), None);
    }

    const WITHIN: Duration = Duration::from_secs(20);

    /// Answers each GET of `files` (path, body) and 404 for the rest.
    async fn served(files: Vec<(&'static str, Vec<u8>)>) -> String {
        served_counted(files).await.0
    }

    /// [`served`], and the paths that were asked for.
    async fn served_counted(
        files: Vec<(&'static str, Vec<u8>)>,
    ) -> (String, Arc<Mutex<Vec<String>>>) {
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let hits = Arc::new(Mutex::new(Vec::new()));
        let seen = hits.clone();
        tokio::spawn(async move {
            let mut held = Vec::new();
            while let Ok((mut c, _)) = l.accept().await {
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    head.push(c.read_u8().await.unwrap());
                }
                let head = String::from_utf8(head).unwrap();
                let path = head.split(' ').nth(1).unwrap();
                if path == "/never.zip" {
                    // held open without an answer
                    held.push(c);
                    continue;
                }
                seen.lock().unwrap().push(path.to_owned());
                let (status, body) = files
                    .iter()
                    .find(|(p, _)| *p == path)
                    .map_or(("404 Not Found", &[][..]), |(_, b)| ("200 OK", &b[..]));
                let head = format!(
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                c.write_all(head.as_bytes()).await.unwrap();
                c.write_all(body).await.unwrap();
            }
        });
        (base, hits)
    }

    fn index(sha: &str) -> Vec<u8> {
        serde_json::json!([{
            "name": "modbus", "version": least_of("modbus"), "description": "",
            "kind": "process", "wyrm_link": wyrm_link_sdk::LINK_PROTOCOL,
            "assets": { packages::platform(): { "url": "m.zip", "sha256": sha } },
        }])
        .to_string()
        .into_bytes()
    }

    /// `wyrmd check` names the apps and the links of the file whose package is not here.
    #[test]
    fn a_check_names_what_has_no_package() {
        let d = std::env::temp_dir().join(format!("wyrm-not-here-{}", std::process::id()));
        wyrm_core::files::discard_dir(&d);
        std::fs::create_dir_all(d.join("packages/dql/9.9.9")).unwrap();
        let said = not_here_yet(
            &["quick"],
            &[config("plc", "modbus"), config("q", "quick")],
            &["alarm", "dql"],
            &d.join("bin/wyrmd"),
            &d,
        );
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(said[0].starts_with("alarm ") && said[0].contains(&file_of("alarm")));
        assert!(said[1].starts_with("plc ") && said[1].contains(&file_of("modbus")));
        wyrm_core::files::discard_dir(&d);
    }

    /// An app of the broker's own that has no package is told with what to do, fetched as the
    /// package of a link is, and installed.
    #[tokio::test]
    async fn a_missing_app_is_told_and_fetched() {
        let zip = package("alarm", least_of("alarm").unwrap());
        let list = serde_json::json!([{
            "name": "alarm", "version": least_of("alarm"), "description": "",
            "kind": "process", "wyrm_link": wyrm_link_sdk::LINK_PROTOCOL,
            "assets": { packages::platform(): {
                "url": "m.zip", "sha256": wyrm_core::hex::sha256_hex(&zip),
            } },
        }])
        .to_string()
        .into_bytes();
        let base = served(vec![
            ("/i.json.sig", signed(&list, 1)),
            ("/i.json", list),
            ("/m.zip", zip),
        ])
        .await;
        let ctl = control_tweaked("provide-app-fetch", |c| {
            c.package_apps = vec!["alarm"];
            c.missing_from = Some(format!("{base}/i.json"));
            c.updates.keys = vec![signer(1).verifying_key()];
        });
        ctl.provide_packages(Vec::new());
        let told = ctl.not_running();
        assert!(told["alarm"].contains(&file_of("alarm")), "{told:?}");
        let task = tokio::spawn(bring_missing(ctl.clone()));
        let until = std::time::Instant::now() + Duration::from_secs(20);
        while !ctl.not_running().is_empty() {
            assert!(std::time::Instant::now() < until, "the app did not come");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        task.abort();
        assert!(ctl.missing_now().await.is_empty());
    }

    fn signer(n: u8) -> ed25519_dalek::SigningKey {
        ed25519_dalek::SigningKey::from_bytes(&[n; 32])
    }

    fn signed(index: &[u8], by: u8) -> Vec<u8> {
        release::sign_links_index(index, 5, "", "", &signer(by)).unwrap()
    }

    /// An index signed before one that this host has read is not taken; the same one is.
    #[tokio::test]
    async fn an_older_index_is_not_taken_after_a_newer_one() {
        let zip = package("modbus", least_of("modbus").unwrap());
        let list = index(&wyrm_core::hex::sha256_hex(&zip));
        let by = |n| release::sign_links_index(&list, n, "", "", &signer(1)).unwrap();
        let base = served(vec![
            ("/old.json", list.clone()),
            ("/old.json.sig", by(6)),
            ("/new.json", list.clone()),
            ("/new.json.sig", by(7)),
            ("/m.zip", zip),
        ])
        .await;
        let ctl = control_hosted("provide-order", Arc::new(Has(&[])));
        let dir = &ctl.cfg.data_dir;
        let keys = [signer(1).verifying_key()];
        let ask = async |file: &str| {
            let r = bring(
                &format!("{base}/{file}"),
                &keys,
                &of("modbus"),
                dir,
                WITHIN,
                || {},
            )
            .await;
            wyrm_core::files::discard_dir(&dir.join(PACKAGE_FILES));
            r.map(|b| b.came.len())
        };
        assert_eq!(ask("old.json").await.unwrap(), 1);
        assert_eq!(ask("new.json").await.unwrap(), 1);
        let old = ask("old.json").await;
        assert!(
            matches!(
                old,
                Err(BringError::NotSigned(
                    release::ReleaseError::LinksWentBack {
                        sequence: 6,
                        seen: 7
                    }
                ))
            ),
            "{old:?}"
        );
        assert_eq!(ask("new.json").await.unwrap(), 1);
    }

    /// The package a stored link misses comes from the repository, and the link moves; bytes
    /// the index does not name are refused.
    #[tokio::test]
    async fn a_missing_package_is_fetched_and_its_link_moved() {
        let zip = package("modbus", least_of("modbus").unwrap());
        let sha = wyrm_core::hex::sha256_hex(&zip);
        let (good, bad) = (index(&sha), index(&"0".repeat(64)));
        let base = served(vec![
            ("/good.json.sig", signed(&good, 1)),
            ("/good.json", good),
            ("/bad.json.sig", signed(&bad, 1)),
            ("/bad.json", bad),
            ("/m.zip", zip),
        ])
        .await;
        let good = format!("{base}/good.json");
        let from = Some(good.clone());
        let ctl = control_tweaked("provide-fetch", |c| {
            c.link_endpoint = Some("tls/127.0.0.1:1".into());
            c.missing_from = from;
            c.updates.keys = vec![signer(1).verifying_key()];
        });
        ctl.apply(Op::Install(stored("plc", "modbus"))).unwrap();
        let dir = ctl.cfg.data_dir.clone();
        let keys = &ctl.cfg.updates.keys;
        let ask = async |url: &str, package| {
            let mut b = bring(url, keys, &of(package), &dir, WITHIN, || {})
                .await
                .unwrap();
            assert!(b.came.is_empty(), "{b:?}");
            b.failed.remove(package).unwrap()
        };
        let bad = ask(&format!("{base}/bad.json"), "modbus").await;
        assert!(matches!(bad, BringError::Sha(_)), "{bad:?}");
        // nothing of it stays to go on from
        let parts = std::fs::read_dir(dir.join(PACKAGE_FILES)).unwrap();
        let parts: Vec<_> = parts.map(|e| e.unwrap()).collect();
        let part = parts
            .iter()
            .find(|e| e.file_name().to_string_lossy().ends_with(".part"));
        assert_eq!(part.unwrap().metadata().unwrap().len(), 0);
        let none = ask(&good, "snmp").await;
        assert!(matches!(none, BringError::NotListed(_)), "{none:?}");
        assert!(ctl.missing_now().await.keys().eq(["modbus"].iter()));
        let task = tokio::spawn(bring_missing(ctl.clone()));
        let until = std::time::Instant::now() + Duration::from_secs(20);
        while ctl.registry().links["plc"].driver != "pkg:modbus" {
            assert!(std::time::Instant::now() < until, "the link did not move");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        task.abort();
        assert!(ctl.missing_now().await.is_empty());
    }

    /// An entry for another broker is not fetched, and a file that is not what the index says is
    /// fetched once: neither asks for a rebuild, and a rebuild does not start the tries again.
    #[tokio::test]
    async fn a_package_that_does_not_run_here_is_not_fetched_again() {
        let least = least_of("modbus").unwrap();
        // the bytes the index names, and another version in them
        let odd = package("modbus", "99.0.0");
        let sha = wyrm_core::hex::sha256_hex(&odd);
        let with = |key: &str, v: serde_json::Value| {
            let mut i: serde_json::Value = serde_json::from_slice(&index(&sha)).unwrap();
            i[0][key] = v;
            i.to_string().into_bytes()
        };
        for (n, (list, zips)) in [
            (with("min_broker", "99.0.0".into()), 0),
            (with("wyrm_link", 99.into()), 0),
            (index(&sha), 1),
        ]
        .into_iter()
        .enumerate()
        {
            let (base, hits) = served_counted(vec![
                ("/i.json.sig", signed(&list, 1)),
                ("/i.json", list),
                ("/m.zip", odd.clone()),
            ])
            .await;
            let from = Some(format!("{base}/i.json"));
            let ctl = control_tweaked(&format!("provide-unfit-{n}"), |c| {
                c.link_endpoint = Some("tls/127.0.0.1:1".into());
                c.missing_from = from;
                c.updates.keys = vec![signer(1).verifying_key()];
            });
            ctl.apply(Op::Install(stored("plc", "modbus"))).unwrap();
            let reloads = Arc::new(std::sync::atomic::AtomicU32::new(0));
            let count = |what: &str| hits.lock().unwrap().iter().filter(|h| *h == what).count();
            // three routers one after the other
            for _ in 0..3 {
                let r = reloads.clone();
                let task = tokio::spawn(bring_and(ctl.clone(), move |_| {
                    r.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                }));
                let until = std::time::Instant::now() + Duration::from_secs(20);
                while ctl.tries().failures == 0 {
                    assert!(std::time::Instant::now() < until, "no try");
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                tokio::time::sleep(Duration::from_millis(300)).await;
                task.abort();
            }
            assert_eq!(count("/i.json"), 1, "{n}: the tries go on, not again");
            // the time of the next try comes
            ctl.tries().next = None;
            let task = tokio::spawn(bring_and(ctl.clone(), |_| {}));
            let until = std::time::Instant::now() + Duration::from_secs(20);
            while ctl.tries().failures < 2 {
                assert!(std::time::Instant::now() < until, "no second try");
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            task.abort();
            assert_eq!((count("/i.json"), count("/m.zip")), (2, zips), "{n}");
            assert_eq!(reloads.load(std::sync::atomic::Ordering::SeqCst), 0);
            assert!(ctl.package_files().read("modbus", Some(least)).is_none());
        }
    }

    /// A package is installed and its link moved while another one still comes.
    #[tokio::test]
    async fn a_package_is_installed_as_it_comes() {
        let zip = package("modbus", least_of("modbus").unwrap());
        let mut list: serde_json::Value =
            serde_json::from_slice(&index(&wyrm_core::hex::sha256_hex(&zip))).unwrap();
        let mut slow = list[0].clone();
        slow["name"] = "snmp".into();
        slow["version"] = least_of("snmp").into();
        slow["assets"][packages::platform()]["url"] = "never.zip".into();
        list.as_array_mut().unwrap().push(slow);
        let list = list.to_string().into_bytes();
        let base = served(vec![
            ("/i.json.sig", signed(&list, 1)),
            ("/i.json", list),
            ("/m.zip", zip),
        ])
        .await;
        let ctl = control_tweaked("provide-each", |c| {
            c.link_endpoint = Some("tls/127.0.0.1:1".into());
            c.missing_from = Some(format!("{base}/i.json"));
            c.updates.keys = vec![signer(1).verifying_key()];
        });
        ctl.apply(Op::Install(stored("plc", "modbus"))).unwrap();
        ctl.apply(Op::Install(stored("k", "snmp"))).unwrap();
        let task = tokio::spawn(bring_and(ctl.clone(), |_| {}));
        // sooner than a fetch without an answer is given up
        moves(&ctl, "plc", IDLE / 2).await;
        assert_eq!(ctl.registry().links["k"].driver, "snmp");
        assert_eq!(ctl.tries().failures, 0, "the round goes on");
        task.abort();
    }

    /// A file that is here is installed at the start of the task, without a repository, and an
    /// install that failed is tried again.
    #[tokio::test]
    async fn a_file_that_is_here_is_installed_and_tried_again() {
        let ctl = control_tweaked("provide-again", |c| {
            c.link_endpoint = Some("tls/127.0.0.1:1".into());
        });
        ctl.apply(Op::Install(stored("plc", "modbus"))).unwrap();
        let v = least_of("modbus").unwrap();
        put(&ctl, &format!("modbus-{v}.zip"), &package("modbus", v));
        // a file where the packages go: nothing can be installed
        let root = ctl.packages_root();
        wyrm_core::files::discard_dir(&root);
        std::fs::write(&root, b"").unwrap();
        let reloads = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let r = reloads.clone();
        let task = tokio::spawn(bring_and(ctl.clone(), move |_| {
            r.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }));
        let until = std::time::Instant::now() + WITHIN;
        while ctl.tries().failures == 0 {
            assert!(std::time::Instant::now() < until, "no try");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(ctl.registry().links["plc"].driver, "modbus");
        std::fs::remove_file(&root).unwrap();
        moves(&ctl, "plc", WITHIN).await;
        // and then it ends
        tokio::time::timeout(WITHIN, task).await.unwrap().unwrap();
        assert_eq!(reloads.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(ctl.tries().failures, 0);
    }

    /// While the broker runs, a newer file of its app is not taken: it is for the next start.
    #[tokio::test]
    async fn an_app_does_not_change_while_the_broker_runs() {
        let ctl = control_tweaked("provide-running", |c| c.package_apps = vec!["scheduler"]);
        let has = || ctl.registry().packages["scheduler"].version.clone();
        put(&ctl, "scheduler.zip", &package("scheduler", "1.0.0"));
        assert!(ctl.settle().await.changed);
        put(&ctl, "scheduler.zip", &package("scheduler", "1.1.0"));
        assert_eq!(ctl.settle().await, Settled::default());
        assert_eq!(has(), "1.0.0");
        ctl.provide_packages(Vec::new());
        assert_eq!(has(), "1.1.0");
    }

    /// Waits until the link `id` is on its package.
    async fn moves(ctl: &Control, id: &str, within: Duration) {
        let until = std::time::Instant::now() + within;
        while !ctl.registry().links[id].driver.starts_with("pkg:") {
            assert!(std::time::Instant::now() < until, "{id} did not move");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// The index is read with its signature: by a key that is pinned, over these bytes, as a
    /// links index. Nothing is fetched otherwise.
    #[tokio::test]
    async fn the_index_is_read_with_its_signature() {
        let zip = package("modbus", least_of("modbus").unwrap());
        let list = index(&wyrm_core::hex::sha256_hex(&zip));
        let mut changed = list.clone();
        changed.push(b' ');
        let base = served(vec![
            ("/good.json", list.clone()),
            ("/good.json.sig", signed(&list, 1)),
            ("/none.json", list.clone()),
            ("/other.json", list.clone()),
            ("/other.json.sig", signed(&list, 2)),
            ("/changed.json", changed),
            ("/changed.json.sig", signed(&list, 1)),
            ("/m.zip", zip),
        ])
        .await;
        let ctl = control_hosted("provide-signed", Arc::new(Has(&[])));
        let dir = &ctl.cfg.data_dir;
        let keys = [signer(1).verifying_key()];
        let ask = async |file: &str, keys: &[VerifyingKey]| {
            bring(
                &format!("{base}/{file}"),
                keys,
                &of("modbus"),
                dir,
                WITHIN,
                || {},
            )
            .await
        };
        let none = ask("none.json", &keys).await;
        assert!(matches!(none, Err(BringError::NoSignature(_))), "{none:?}");
        for file in ["other.json", "changed.json"] {
            let r = ask(file, &keys).await;
            assert!(matches!(r, Err(BringError::NotSigned(_))), "{file}: {r:?}");
        }
        let no_key = ask("good.json", &[]).await;
        assert!(
            matches!(no_key, Err(BringError::NotSigned(_))),
            "{no_key:?}"
        );
        assert!(ctl.package_files().read("modbus", None).is_none());
        let good = ask("good.json", &keys).await.unwrap();
        assert!(good.failed.is_empty(), "{good:?}");
        assert!(ctl.package_files().read("modbus", None).is_some());
    }

    /// A server of packages: `index.json` and its signature at once, a package only when two
    /// are asked for together; of the first answer for each only a part comes in time.
    async fn slow_server(zips: BTreeMap<String, Vec<u8>>, index: Vec<u8>) -> String {
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let mut files = zips;
        files.insert("index.json.sig".into(), signed(&index, 1));
        files.insert("index.json".into(), index);
        let files = Arc::new(files);
        let together = Arc::new(tokio::sync::Barrier::new(2));
        let seen = Arc::new(Mutex::new(HashSet::new()));
        tokio::spawn(async move {
            while let Ok((mut c, _)) = l.accept().await {
                let (files, together, seen) = (files.clone(), together.clone(), seen.clone());
                tokio::spawn(async move {
                    let mut head = Vec::new();
                    while !head.ends_with(b"\r\n\r\n") {
                        head.push(c.read_u8().await.unwrap());
                    }
                    let head = String::from_utf8(head).unwrap().to_lowercase();
                    let name = head.split(' ').nth(1).unwrap()[1..].to_owned();
                    let body = &files[&name];
                    let from: usize = head
                        .lines()
                        .find_map(|l| l.strip_prefix("range: bytes=")?.strip_suffix('-'))
                        .map_or(0, |n| n.parse().unwrap());
                    let first = name.ends_with(".zip") && seen.lock().unwrap().insert(name);
                    let status = match from {
                        0 => "200 OK".to_owned(),
                        n => format!(
                            "206 Partial Content\r\ncontent-range: bytes {n}-{}/{}",
                            body.len() - 1,
                            body.len()
                        ),
                    };
                    let head = format!(
                        "HTTP/1.1 {status}\r\ncontent-length: {}\r\n\r\n",
                        body.len() - from
                    );
                    c.write_all(head.as_bytes()).await.unwrap();
                    if first {
                        together.wait().await;
                        c.write_all(&body[..body.len() / 2]).await.unwrap();
                        // the rest never comes
                        std::future::pending::<()>().await;
                    }
                    c.write_all(&body[from..]).await.unwrap();
                });
            }
        });
        base
    }

    /// Packages are fetched together, and a run that is cut off is gone on with: the second
    /// asks for the rest of each file only.
    #[tokio::test]
    async fn a_fetch_that_was_cut_off_goes_on() {
        let names = ["modbus", "snmp"];
        let zips: BTreeMap<String, Vec<u8>> = names
            .iter()
            .map(|n| (format!("{n}.zip"), package(n, least_of(n).unwrap())))
            .collect();
        let entries: Vec<serde_json::Value> = names
            .iter()
            .map(|n| {
                let sha = wyrm_core::hex::sha256_hex(&zips[&format!("{n}.zip")]);
                serde_json::json!({
                    "name": n, "version": least_of(n), "description": "",
                    "kind": "process", "wyrm_link": wyrm_link_sdk::LINK_PROTOCOL,
                    "assets": { packages::platform(): { "url": format!("{n}.zip"), "sha256": sha } },
                })
            })
            .collect();
        let index = serde_json::Value::from(entries).to_string().into_bytes();
        let url = format!("{}/index.json", slow_server(zips, index).await);
        let ctl = control_hosted("provide-cut", Arc::new(Has(&[])));
        let dir = &ctl.cfg.data_dir;
        let keys = [signer(1).verifying_key()];
        let mut needs = of("modbus");
        needs.extend(of("snmp"));
        let cut = bring(&url, &keys, &needs, dir, Duration::from_secs(2), || {})
            .await
            .unwrap();
        assert!(cut.came.is_empty(), "{cut:?}");
        for n in names {
            assert!(matches!(cut.failed[n], BringError::Late(_)), "{cut:?}");
        }
        let kept = std::fs::read_dir(dir.join(PACKAGE_FILES))
            .unwrap()
            .filter(|e| e.as_ref().unwrap().metadata().unwrap().len() > 0)
            .count();
        assert_eq!(kept, 2, "what came is kept");
        let whole = bring(&url, &keys, &needs, dir, WITHIN, || {})
            .await
            .unwrap();
        assert!(whole.came.iter().eq(names.iter()), "{whole:?}");
        for n in names {
            assert!(ctl.package_files().read(n, least_of(n)).is_some(), "{n}");
        }
    }

    #[test]
    fn the_signature_is_beside_the_index() {
        assert_eq!(sig_url("https://h/i.json"), "https://h/i.json.sig");
        assert_eq!(sig_url("https://h/i.json?v=1"), "https://h/i.json.sig?v=1");
    }

    /// A package of store format `state` with the smallest driver component.
    fn component(v: &str, state: u32) -> Vec<u8> {
        let m = serde_json::json!({
            "name": "modbus", "version": v, "wyrm_link": wyrm_link_sdk::LINK_PROTOCOL,
            "kind": "wasm", "entry": "m.wasm", "state": state, "reads_state": [state],
        });
        let wasm = super::super::tests::driver_component(v);
        zip_of(&[
            (packages::MANIFEST, m.to_string().as_bytes(), 0o644),
            ("m.wasm", &wasm, 0o644),
        ])
        .unwrap()
    }

    /// `modbus` 0.0.1 of store format 1 is installed; the links `ids` run from it.
    fn with_old(name: &str, ids: &[&str]) -> Arc<Control> {
        let ctl = control_tweaked(name, |c| {
            c.link_endpoint = Some("tls/127.0.0.1:1".into());
        });
        put(&ctl, "modbus-0.zip", &component("0.0.1", 1));
        ctl.install_file(&ctl.package_files(), "modbus", None, false)
            .unwrap();
        for id in ids {
            ctl.apply(Op::Install(stored(id, "pkg:modbus"))).unwrap();
        }
        ctl
    }

    /// Whatever wrote the record of a package, only a file of the package runs.
    #[test]
    fn an_entry_outside_its_package_does_not_start() {
        let ctl = with_old("provide-entry", &["old"]);
        let mut l = ctl.registry().links["old"].clone();
        l.mode = Mode::Process;
        ctl.proc_spec(&l).unwrap();
        for entry in ["/bin/sh", "../../../../bin/sh", "bin/../../x", ""] {
            let mut p = ctl.registry().packages["modbus"].clone();
            p.entry = entry.into();
            ctl.apply(Op::PutPackage(p)).unwrap();
            let Err(e) = ctl.proc_spec(&l) else {
                panic!("{entry}: a process");
            };
            assert!(e.message.contains("not a file of the package"), "{e:?}");
        }
    }

    /// Is the published component that of version `v`?
    fn published(ctl: &Control, v: &str) -> bool {
        std::fs::read(ctl.component_store().join("modbus.wasm"))
            .unwrap()
            .ends_with(v.as_bytes())
    }

    /// A link in the broker, which says that it was stopped.
    struct Here(Arc<std::sync::atomic::AtomicUsize>);

    impl RunningLink for Here {
        fn stop(self: Box<Self>) -> BoxFut<'static, ()> {
            Box::pin(async move {
                self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            })
        }
    }

    /// The links in the broker stop for their copies when the store format changes, and only
    /// then; the router is built again for them, also when the install fails.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_new_store_format_stops_the_links_in_the_broker() {
        for (state, refuses, stops) in [(1, false, 0), (2, false, 1), (2, true, 1)] {
            let ctl = with_old(&format!("provide-stops-{state}-{refuses}"), &["old"]);
            ctl.apply(Op::Install(stored("plc", "modbus"))).unwrap();
            let stopped = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let running = ctl.embedded.lock().unwrap().clone();
            running.insert("old", Box::new(Here(stopped.clone())));
            put(
                &ctl,
                "modbus-1.zip",
                &component(least_of("modbus").unwrap(), state),
            );
            ctl.refuses
                .store(refuses, std::sync::atomic::Ordering::SeqCst);
            let settled = ctl.settle().await;
            assert_eq!((settled.changed, settled.failed), (!refuses, refuses));
            assert_eq!(stopped.load(std::sync::atomic::Ordering::SeqCst), stops);
            assert!(ctl.take_change().is_some());
        }
    }

    /// A version that the registry does not take leaves the component of the one before, and
    /// none of its files.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_version_that_is_not_registered_leaves_the_one_before() {
        let ctl = with_old("provide-unregistered", &["old"]);
        let least = least_of("modbus").unwrap();
        put(&ctl, "modbus-1.zip", &component(least, 1));
        let install = |ctl: &Arc<Control>| {
            let (ctl, files) = (ctl.clone(), ctl.package_files());
            tokio::task::spawn_blocking(move || {
                ctl.install_file(&files, "modbus", Some(least), false)
            })
        };
        ctl.refuses.store(true, std::sync::atomic::Ordering::SeqCst);
        assert!(install(&ctl).await.unwrap().is_err());
        assert!(published(&ctl, "0.0.1"));
        assert_eq!(ctl.registry().packages["modbus"].version, "0.0.1");
        let dir = |v: &str| {
            let mut def = ctl.registry().packages["modbus"].clone();
            def.version = v.into();
            packages::dir(&ctl.packages_root(), &def)
        };
        assert!(dir("0.0.1").exists() && !dir(least).exists());
        // the next start of the broker tries it again
        ctl.refuses
            .store(false, std::sync::atomic::Ordering::SeqCst);
        ctl.failed_installs().clear();
        assert!(install(&ctl).await.unwrap().unwrap());
        assert!(published(&ctl, least));
    }

    /// An install that fails half way is not repeated with the same file, and `sys` says so.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_failed_install_is_not_repeated_with_the_same_file() {
        let ctl = with_old("provide-once", &["a", "b"]);
        ctl.apply(Op::Install(stored("plc", "modbus"))).unwrap();
        let least = least_of("modbus").unwrap();
        put(&ctl, "modbus-1.zip", &component(least, 2));
        // the copy of the second link has no place
        std::fs::create_dir_all(ctl.restore_root()).unwrap();
        std::fs::write(ctl.restore_root().join("b"), b"").unwrap();
        let points = || crate::restore_point::list(&ctl.restore_root(), "a").len();
        for _ in 0..3 {
            assert!(ctl.settle().await.failed);
            assert_eq!(points(), 1);
            // a point is named by its second
            tokio::time::sleep(Duration::from_millis(1100)).await;
        }
        let told = ctl.not_running();
        assert!(
            told["plc"].contains(&format!("{least} was not installed")),
            "{told:?}"
        );
        assert!(told["plc"].contains("restore point of b"), "{told:?}");
        // another file of that version
        std::fs::remove_file(ctl.restore_root().join("b")).unwrap();
        assert!(ctl.settle().await.failed);
        put(&ctl, "modbus-1.zip", &component(least, 1));
        assert!(ctl.settle().await.changed);
        assert!(ctl.not_running().is_empty());
    }

    /// An install that a rebuild of the router did not wait for: the task of the next router
    /// waits for its end and asks for the rebuild it needs.
    #[tokio::test(flavor = "multi_thread")]
    async fn an_install_longer_than_its_router_is_not_lost() {
        let ctl = control_tweaked("provide-long", |c| {
            c.link_endpoint = Some("tls/127.0.0.1:1".into());
        });
        ctl.apply(Op::Install(stored("plc", "modbus"))).unwrap();
        let v = least_of("modbus").unwrap();
        put(&ctl, &format!("modbus-{v}.zip"), &package("modbus", v));
        let long = {
            let ctl = ctl.clone();
            let (tx, rx) = std::sync::mpsc::channel::<()>();
            let (held, holds) = tokio::sync::oneshot::channel();
            std::thread::spawn(move || {
                let _one = ctl.settling.lock().unwrap();
                held.send(()).unwrap();
                rx.recv().ok();
            });
            holds.await.unwrap();
            tx
        };
        let old = tokio::spawn(bring_and(ctl.clone(), |_| panic!("the old router is gone")));
        while ctl.claims.steps() == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        old.abort();
        assert!(old.await.unwrap_err().is_cancelled());
        let built = std::time::Instant::now();
        let (tx, mut asked) = mpsc::unbounded_channel();
        let next = tokio::spawn(bring_and(ctl.clone(), move |at| tx.send(at).unwrap()));
        long.send(()).unwrap();
        let at = tokio::time::timeout(WITHIN, asked.recv()).await.unwrap();
        assert!(at.unwrap() >= built, "this router does not have the link");
        next.await.unwrap();
        assert!(ctl.registry().links["plc"].driver.starts_with("pkg:"));
        assert!(asked.recv().await.is_none(), "asked once");
    }
}
