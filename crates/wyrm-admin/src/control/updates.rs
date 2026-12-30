//! Package updates with a way back (ADR 0048 §1).
//!
//! A new version of an installed package is an update, whatever brought it
//! (`sys/packages/<name>/~act/update` from the repository, or `install_zip`
//! / `install_url` / `install_git` / `install_repo` / `install_wasm` with a
//! package that is installed already):
//!
//! 1. the new zip is unpacked and checked beside the old version; nothing
//!    runs it yet;
//! 2. before anything stops, every link of the package gets a restore point
//!    ([`crate::restore`]: its private data and its key list);
//! 3. the old version's directory stays (`PackageDef::previous`, until
//!    `keep_until`), the links start on the new version (an app component by
//!    a hot start), and the action answers;
//! 4. a health check goes on in the background ([`Admin::check_update`]):
//!    every link must answer and declare every key it had. It ends in
//!    `last_update` as `ok`, `rolled_back` or `failed`;
//! 5. `rollback` (by the check, or by hand until `keep_until`) stops the
//!    links, puts the old version and each link's private data back, and
//!    starts them.
//!
//! A rebuild of the router ([`Control::quiesce`]) waits for steps 1–3 as it
//! waits for any install, and for step 5 and the end of step 4 (they hold a
//! [`BusyOwned`]). It does not wait for the polling of step 4: a link may
//! need that very rebuild to come back (a link installed a moment before, a
//! grant the update added), so a check that sees a rebuild waiting steps
//! aside ([`Control::pause_check`]) and goes on with the new router
//! ([`resume`]), with the time it had left.

use super::backups::{BackupError, FileError};
use super::consent::{Accepted, Ask, Asks, Owner, RollbackBy};
use super::params_reach::Marks;
use super::restore::RestoreError;
use super::ComponentError;
use super::{
    encode_params, install_detail, now_s, outcome, packages, rejected, secret, Admin, BusyOwned,
    Control, Rebuild, StoredParams, INSTALL_TIMEOUT_MS,
};
use crate::audit::AuditOp;
use crate::registry::{
    LinkDef, LinkGrant, Op, Origin, PackageDef, PackageKind, PreviousDef, UpdateReport,
    UpdateResult, UPDATE_REPORT_KEYS,
};
use crate::restore_point as restore;

/// Why a restore point of a link was not taken ([`Admin::take_restore_point`]).
#[derive(Debug, thiserror::Error)]
pub enum TakePointError {
    /// The task that made it ended.
    #[error("{0}")]
    Join(#[source] tokio::task::JoinError),
    /// It was not made; audited on the link with the cause's text.
    #[error("restore point of {link}: {source}")]
    Point {
        link: String,
        #[source]
        source: restore::MakeError<BackupError>,
    },
}

/// Why a link's data did not come back from a restore point.
#[derive(Debug, thiserror::Error)]
pub enum PointApplyError {
    /// The rollback names no restore point for the link.
    #[error("no restore point")]
    None,
    /// The point is not there.
    #[error(transparent)]
    Point(#[from] restore::PointError),
    /// The point was not applied.
    #[error(transparent)]
    Restore(#[from] RestoreError),
}

/// Why the rights a new version asks for were not all given
/// ([`Admin::apply_rights`]).
#[derive(Debug, thiserror::Error)]
pub enum RightsError {
    #[error("{0}")]
    Grant(#[source] LinkError),
    /// The params of a link cannot be read, so its new network entries have no place.
    #[error("link {link}: params: {why}; correct them before the update")]
    Unread {
        link: String,
        #[source]
        why: wyrm_core::decode::DecodeError,
    },
    /// A link's params with the new network entries were not encoded.
    #[error("{0}")]
    Params(#[source] LinkError),
    /// The registry did not take the link's params.
    #[error("{0}")]
    Registry(#[source] wyrm_state::StateError),
}

/// Why a package was not updated ([`Admin::update_package`]): nothing is
/// installed, the old version runs. The text is the `message` of the install
/// result.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    /// The new version does not read the store format of the installed one
    /// and no restore point was asked for.
    #[error(
        "{name} {version} changes the store format (it reads state {reads:?}, {name} {old} \
         wrote state {wrote}): a rollback needs a restore point. Nothing is installed: \
         update with restore_point: true"
    )]
    NeedsRestorePoint {
        name: String,
        version: String,
        reads: Vec<u32>,
        old: String,
        wrote: u32,
    },
    /// Rights the links lack and the caller did not accept.
    #[error(
        "{name} {version} asks for more than its links have: {}. Nothing is installed: read \
         them, then update again with Accept Requested Rights",
        .asks.join("; ")
    )]
    Asks {
        name: String,
        version: String,
        asks: Vec<String>,
    },
    /// The kept version's directory holds other bytes than the package.
    #[error("{name} {version} is on disk with other content")]
    OnDisk { name: String, version: String },
    /// What an earlier install left in the version's place was not removed.
    #[error(transparent)]
    Left(FileError),
    /// The answer is not for all that the links get.
    #[error(transparent)]
    Rights(RightsError),
    /// What the links would reach was not found out.
    #[error("{}", .0.message)]
    Looks(#[source] LinkError),
    #[error(transparent)]
    Point(#[from] TakePointError),
    /// The new files were not put beside the old ones.
    #[error(transparent)]
    Commit(crate::packages::PackageError),
    #[error(transparent)]
    Component(#[from] ComponentError),
    /// The registry did not take the new version.
    #[error("{0}")]
    Registry(#[source] wyrm_state::StateError),
}

/// Why a package did not go back to its kept version. Nothing changed, but
/// for [`RollbackError::Moved`] and [`RollbackError::NoPackage`] out of
/// `finish_rollback`, which also end the record of the rollback.
#[derive(Debug, thiserror::Error)]
pub enum RollbackError {
    #[error("no package {0}")]
    NoPackage(String),
    #[error("{0}: no previous version is kept")]
    NoPrevious(String),
    /// `to` names another version than the kept one.
    #[error("{name}: the kept version is {kept}, not {to}")]
    KeptIs {
        name: String,
        kept: String,
        to: String,
    },
    #[error("{name} {version}: its kept directory is gone")]
    KeptGone { name: String, version: String },
    /// The update changed the store format and `restore_data` was not said.
    #[error(
        "the update to {cur} changed the store format: {prev} cannot read the data the \
         links have now. Roll back with restore_data: true (what was configured \
         since the update is lost), or keep {cur}"
    )]
    StoreFormat { cur: String, prev: String },
    /// The update changed the store format and a link has no restore point.
    #[error(
        "the update to {cur} changed the store format and link {link} has no restore \
         point of {prev}: {prev} could not read its data. Nothing is rolled back"
    )]
    NoPoint {
        cur: String,
        link: String,
        prev: String,
    },
    /// The kept version takes params for addresses that the present one does not.
    #[error(
        "{name} {prev} asks for: {asks}. What is entered there now counts too. Nothing is \
         rolled back: read it, then ask again with accept: true"
    )]
    Asks {
        name: String,
        prev: String,
        asks: String,
    },
    /// The record of the rollback was not written.
    #[error(transparent)]
    Record(FileError),
    #[error("{0}")]
    Encode(#[source] minicbor::encode::Error<std::convert::Infallible>),
    #[error("{0}")]
    Join(#[source] tokio::task::JoinError),
    #[error(transparent)]
    Component(#[from] ComponentError),
    /// The registry did not take the kept version.
    #[error("{0}")]
    Registry(#[source] wyrm_state::StateError),
    /// The package is at neither version of the rollback.
    #[error("{name} is at {at} now, not at {from}")]
    Moved {
        name: String,
        at: String,
        from: String,
    },
}

/// Why `sys/packages/<name> ▸ update` does not ask the repository for the
/// package; the text is the `message` of the result.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NoUpdate {
    #[error(
        "{0} is not in the repository: update it with Install Link ▸ from \
         ZIP, URL or Git and a package of the same name"
    )]
    NotListed(String),
    /// The index names one version, and another was asked for.
    #[error("the repository has {name} {has}, not {wanted}")]
    Has {
        name: String,
        has: String,
        wanted: String,
    },
    #[error("{name} {version} is installed already")]
    Installed { name: String, version: String },
    /// The repository's version is not newer and none was named.
    #[error(
        "{name} {installed} is installed and the repository has {has}: name that version \
         to install it all the same"
    )]
    NotNewer {
        name: String,
        installed: String,
        has: String,
    },
    #[error("no link runs {0}: install one with Install Link ▸ from Repository")]
    NoLink(String),
}
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tracing::{debug, warn};
use wyrm_core::meta::{ActionResult, GROUP_EDIT};
use wyrm_core::{NodeMeta, Perm, Quality, Status, TypeCode, Value};
use wyrm_link_sdk::package::{Capabilities, RepoEntry};
use wyrm_link_sdk::{now_us, Args, LinkCtx, LinkError};

/// `auto_rollback_s` when the caller names none (ADR 0048 §1.2).
pub const DEFAULT_AUTO_ROLLBACK_S: u32 = 120;
/// The longest health window.
pub const MAX_AUTO_ROLLBACK_S: u32 = 600;
/// With `auto_rollback_s: 0` (keep and report): how long the report waits
/// for every link to answer before it says `failed`.
const REPORT_WAIT_S: u32 = 120;
/// How long the links' keys must stay as they are before the check ends
/// early with a good result.
const SETTLE: Duration = Duration::from_secs(3);
/// The same after a hot start: the nodes the old code declared and the new
/// one did not are swept 10 s after it (`wyrm-link-portable` `SWEEP_AFTER`).
const SETTLE_HOT: Duration = Duration::from_secs(12);
/// One read of a link's key list.
const KEYS_TIMEOUT: Duration = Duration::from_secs(2);
/// How often [`keep`] looks at what is kept.
const KEEP_TICK: Duration = Duration::from_secs(15);
/// The least time a check has after a rebuild of the router: the links say
/// `hello` to the new one first.
const RESUME_MIN: Duration = Duration::from_secs(30);

/// The arguments every install and update takes (ADR 0048 §1.2); the last two
/// are ignored by an install of a package that is not installed yet.
#[derive(Args, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct UpdateOpts {
    /// The caller has seen what the package asks for (review WASM-1): its
    /// network allowlist and grants, or what a new version asks for beyond
    /// what its links have.
    #[param(
        display = "Accept requested rights",
        desc = "The package's network allowlist and grants: an install without this \
                shows them and installs nothing",
        absent = false
    )]
    pub accept: bool,
    /// Take a restore point of every link first. Forced when the update
    /// changes the store format: `false` is then refused.
    #[param(
        display = "Save a restore point",
        desc = "An update (the package is installed already): keep each link's private data \
                for a rollback. Default true; false is refused when the new version changes \
                the store format",
        absent = true
    )]
    pub restore_point: bool,
    /// Seconds the links have to come back with every key before the broker
    /// rolls back by itself; 0 keeps the new version and reports.
    #[param(
        display = "Roll back by itself after (s)",
        desc = format!(
            "An update: the links must come back with every node within this time, else \
             the broker rolls back. Default {DEFAULT_AUTO_ROLLBACK_S}, at most \
             {MAX_AUTO_ROLLBACK_S}; 0 keeps the new version and reports"
        ),
        max = MAX_AUTO_ROLLBACK_S,
        absent = DEFAULT_AUTO_ROLLBACK_S
    )]
    pub auto_rollback_s: u32,
}

impl Default for UpdateOpts {
    fn default() -> Self {
        Self {
            restore_point: true,
            auto_rollback_s: DEFAULT_AUTO_ROLLBACK_S,
            accept: false,
        }
    }
}

/// `packages/<name> ▸ update`.
#[derive(Args)]
pub(super) struct UpdatePackage {
    #[param(
        display = "Version",
        desc = "Default: the repository's (`latest`)",
        trim,
        nonempty
    )]
    pub version: Option<String>,
    #[param(flatten)]
    pub opts: UpdateOpts,
}

/// `packages/<name> ▸ rollback`.
#[derive(Args)]
pub(super) struct RollbackPackage {
    #[param(
        display = "Version",
        desc = "Default: the kept version (`previous`)",
        trim,
        nonempty
    )]
    pub to: Option<String>,
    #[param(
        display = "Restore the links' data",
        desc = "Put each link's private data back to its restore point of the \
                update: what was configured since is lost. Default: true when the \
                update changed the store format (false is then refused) or did not \
                end well (links or nodes gone); else the links keep the data they have"
    )]
    pub restore_data: Option<bool>,
    #[param(
        display = "Accept requested rights",
        desc = "The kept version takes params of a connection for addresses that the present \
                version does not: a rollback without this shows them and changes nothing",
        absent = false
    )]
    pub accept: bool,
}

fn map(pairs: Vec<(&str, Value)>) -> Value {
    Value::Map(
        pairs
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect::<BTreeMap<_, _>>(),
    )
}

fn strings(v: &[String]) -> Value {
    Value::Array(v.iter().cloned().map(Value::Str).collect())
}

/// `sys/packages/<name>/last_update`.
fn report_value(r: &UpdateReport) -> Value {
    map(vec![
        ("from", Value::Str(r.from.clone())),
        ("to", Value::Str(r.to.clone())),
        ("at", Value::UInt(r.at)),
        ("result", Value::from(r.result.name())),
        ("kept", Value::UInt(r.kept.into())),
        ("new", Value::UInt(r.new.into())),
        ("gone", Value::UInt(r.gone.into())),
        ("new_keys", strings(&r.new_keys)),
        ("gone_keys", strings(&r.gone_keys)),
        ("reason", Value::Str(r.reason.clone())),
        ("links", strings(&r.links)),
        ("changes_state", Value::Bool(r.changes_state)),
        ("restore_point", Value::Bool(r.restore_point)),
    ])
}

/// `sys/packages/<name>/previous`: the version kept for a rollback.
fn previous_value(p: &PreviousDef) -> Value {
    map(vec![
        ("version", Value::Str(p.def.version.clone())),
        ("keep_until", Value::UInt(p.keep_until)),
        ("changes_state", Value::Bool(p.changes_state)),
    ])
}

/// The numbers of a version: the part before `-` or `+`, split at `.`.
fn core(v: &str) -> Option<Vec<u64>> {
    let core = v.split(['-', '+']).next().unwrap_or(v);
    core.split('.').map(|s| s.parse::<u64>().ok()).collect()
}

/// Is `latest` a newer version than `installed`? Dotted numbers compare as
/// numbers (`1.10.0` is newer than `1.9.2`); with the same numbers a release
/// is newer than its pre-release (`1.0.0` than `1.0.0-rc1`) and build
/// metadata (`+…`) does not count. Versions that are not dotted numbers are
/// newer when they differ: the repository names one version, and it is the
/// one to offer.
pub(super) fn newer(latest: &str, installed: &str) -> bool {
    if latest == installed {
        return false;
    }
    let (Some(a), Some(b)) = (core(latest), core(installed)) else {
        return true;
    };
    if a != b {
        return a > b;
    }
    let pre = |v: &str| {
        let v = v.split('+').next().unwrap_or(v);
        v.split_once('-').map(|(_, p)| p.to_owned())
    };
    match (pre(latest), pre(installed)) {
        (None, Some(_)) => true,
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// The repository's entry of package `name` with a build for this host: a
/// package the index does not list is a custom one (no `latest`).
fn index_entry(ctl: &Control, name: &str) -> Option<RepoEntry> {
    let host = packages::platform();
    match &*ctl.repo.lock().unwrap_or_else(|p| p.into_inner()) {
        Some(Ok(list)) => list
            .iter()
            .find(|e| e.name == name && e.asset(&host).is_some())
            .cloned(),
        _ => None,
    }
}

/// `(latest, update_available, changes_state)` of an installed package.
fn update_of(ctl: &Control, p: &PackageDef) -> (String, bool, bool) {
    match index_entry(ctl, &p.name) {
        Some(e) => {
            let available = newer(&e.version, &p.version);
            let changes = available && !e.reads(p.state());
            (e.version, available, changes)
        }
        None => (String::new(), false, false),
    }
}

fn package_driver(name: &str) -> String {
    format!("{}{name}", packages::DRIVER_PREFIX)
}

/// The restore points an update took: as its result shows them, and by
/// link (`PreviousDef::points`).
#[derive(Default)]
struct TakenPoints {
    shown: Vec<String>,
    ids: Vec<(String, String)>,
}

/// The links that an update puts on the new version, with what they are asked for
/// ([`Admin::change_to`]).
pub(super) struct Change {
    pub links: Vec<LinkDef>,
    pub asks: Asks,
}

/// What the new version `def` asks for beyond what `links` have: grants
/// and network places.
fn rights_asked(
    ctl: &Control,
    links: &[LinkDef],
    def: &PackageDef,
    app: Option<&Capabilities>,
) -> Asks {
    let mut asks = Asks::default();
    for l in links {
        let (grants, net) = missing_rights(l, def, app);
        let of = Owner::Link(l.id.clone());
        asks.each(&of, grants.into_iter().map(Ask::Grant));
        asks.each(&of, net.into_iter().map(Ask::network));
        let host = ctl.host_missing(l, def);
        if !host.is_empty() {
            asks.each(&of, ctl.with_more(l, &host));
        }
    }
    asks
}

/// The ask for serial ports when it is more than the `had` that the installed version was
/// accepted with (ADR 0086). Nothing is given by it: a path is a person's to give.
fn more_ports(new: &Capabilities, had: u32) -> Option<String> {
    (new.serial() > had).then(|| new.serial_ask()).flatten()
}

/// Whether the directory of the new version `def` under `root` is there
/// already, as the kept version of `old` (the same bytes: reused). One that
/// is the kept version with other bytes refuses the update; one that is
/// neither is what an install that ended before its registry record left
/// behind, and is removed here.
fn clear_or_reuse_version_dir(
    old: &PackageDef,
    def: &PackageDef,
    root: &std::path::Path,
) -> Result<bool, UpdateError> {
    // the kept version again (same bytes): its directory is there already
    let reuse = old
        .previous
        .as_deref()
        .is_some_and(|p| p.def.version == def.version && p.def.sha256 == def.sha256);
    if !reuse && packages::dir(root, def).exists() {
        if old
            .previous
            .as_deref()
            .is_some_and(|p| p.def.version == def.version)
        {
            return Err(UpdateError::OnDisk {
                name: def.name.clone(),
                version: def.version.clone(),
            });
        }
        // neither the installed version nor the kept one: what an
        // install that ended before its registry record left behind; the new
        // files go in its place, never beside what it holds
        let left = packages::dir(root, def);
        crate::nofollow::remove_any(&left)
            .map_err(|e| UpdateError::Left(FileError::new(&left, e)))?;
    }
    Ok(reuse)
}

/// The report of an update from `old` to `def` that started at `now`:
/// checking while it has `links`.
fn started_report(
    old: &PackageDef,
    def: &PackageDef,
    links: &[LinkDef],
    changes_state: bool,
    restore_point: bool,
    now: u64,
) -> UpdateReport {
    UpdateReport {
        from: old.version.clone(),
        to: def.version.clone(),
        at: now,
        result: if links.is_empty() {
            UpdateResult::Ok
        } else {
            UpdateResult::Checking
        },
        links: links.iter().map(|l| l.id.clone()).collect(),
        changes_state,
        restore_point,
        ..UpdateReport::default()
    }
}

/// The audit detail of the start of the update of `report`.
fn update_detail(
    old: &PackageDef,
    def: &PackageDef,
    report: &UpdateReport,
    opts: &UpdateOpts,
) -> String {
    format!(
        "{} → {} started; links {}; restore point {}; auto rollback {} s{}",
        old.version,
        def.version,
        report.links.join(","),
        if opts.restore_point { "yes" } else { "no" },
        opts.auto_rollback_s,
        if report.changes_state {
            "; changes the store format"
        } else {
            ""
        }
    )
}

/// The registry's record of the new version `def` of `old` once the
/// update of `report` started: `old` is kept until `keep_until`, with the
/// restore points of its links (`points`).
fn updated_def(
    def: &PackageDef,
    old: &PackageDef,
    report: &UpdateReport,
    points: Vec<(String, String)>,
    keep_until: u64,
) -> PackageDef {
    let mut new = def.clone();
    new.previous = Some(Box::new(PreviousDef {
        def: old.bare(),
        keep_until,
        replaced: report.at,
        changes_state: report.changes_state,
        points,
    }));
    new.last_update = Some(report.clone());
    new
}

/// One version is kept: the one before `old` goes (unless it is `def`
/// again).
pub(super) fn drop_older_version(old: &PackageDef, def: &PackageDef, root: &std::path::Path) {
    if let Some(pp) = old.previous.as_deref() {
        if pp.def.version != def.version {
            wyrm_core::files::discard_dir(&packages::dir(root, &pp.def));
        }
    }
}

/// What the result of an update of package `name` says of its check, which
/// goes on by itself.
fn checking_message(name: &str, auto_rollback_s: u32) -> String {
    match auto_rollback_s {
        0 => format!("; the links are being checked: sys/packages/{name}/last_update"),
        s => format!(
            "; the links are being checked (rolled back by itself when they are not \
             back with every node in {s} s): sys/packages/{name}/last_update"
        ),
    }
}

/// The new version `def` is the installed one: its component published (a
/// WASM package), then its record `new` in the registry.
fn register_version(ctl: &Control, def: &PackageDef, new: &PackageDef) -> Result<(), UpdateError> {
    if def.kind == PackageKind::Wasm {
        ctl.publish_component(def)?;
    }
    ctl.apply(Op::PutPackage(new.clone()))
        .map_err(UpdateError::Registry)
}

pub(super) fn links_of(ctl: &Control, name: &str) -> Vec<LinkDef> {
    let driver = package_driver(name);
    ctl.registry()
        .links
        .values()
        .filter(|l| l.driver == driver)
        .cloned()
        .collect()
}

wyrm_core::name_enum! {
    /// The values of `sys/packages/<name>` (ADR 0048 §1.1).
    enum PackageValue as "package value" without codec {
        Version => "version",
        Latest => "latest",
        UpdateAvailable => "update_available",
        ChangesState => "changes_state",
        State => "state",
        Previous => "previous",
        LastUpdate => "last_update",
    }
}

impl PackageValue {
    fn type_code(self) -> TypeCode {
        match self {
            PackageValue::Version | PackageValue::Latest => TypeCode::String,
            PackageValue::UpdateAvailable | PackageValue::ChangesState => TypeCode::Bool,
            PackageValue::State => TypeCode::Number,
            PackageValue::Previous | PackageValue::LastUpdate => TypeCode::Map,
        }
    }

    fn about(self) -> &'static str {
        match self {
            PackageValue::Version => "The installed version.",
            PackageValue::Latest => {
                "The version in the repository; empty for a package the repository does not list."
            }
            PackageValue::UpdateAvailable => "The repository has a newer version.",
            PackageValue::ChangesState => {
                "The update to `latest` changes the store format: it takes a restore point."
            }
            PackageValue::State => "The store format the installed version writes.",
            PackageValue::Previous => {
                "The version kept for a rollback: version, keep_until, changes_state."
            }
            PackageValue::LastUpdate => {
                "The last update or rollback: from, to, at, result, kept, new, gone, new_keys, \
         gone_keys, reason, links."
            }
        }
    }
}

/// Publish the values of package `p`, as the registry and the index say now.
async fn publish_package(ctx: &LinkCtx, ctl: &Control, p: &PackageDef) {
    let (latest, available, changes) = update_of(ctl, p);
    let none = || Value::Map(BTreeMap::new());
    let values = [
        (PackageValue::Version, Value::Str(p.version.clone())),
        (PackageValue::Latest, Value::Str(latest)),
        (PackageValue::UpdateAvailable, Value::Bool(available)),
        (PackageValue::ChangesState, Value::Bool(changes)),
        (PackageValue::State, Value::UInt(p.state().into())),
        (
            PackageValue::Previous,
            p.previous.as_deref().map_or_else(none, previous_value),
        ),
        (
            PackageValue::LastUpdate,
            p.last_update.as_ref().map_or_else(none, report_value),
        ),
    ];
    for (leaf, v) in values {
        let path = format!("packages/{}/{leaf}", p.name);
        if let Err(e) = ctx.update(&path, v, Quality::Good, now_us()).await {
            debug!("{path}: {e}");
        }
    }
}

/// How many links run a package that the repository has a newer version of
/// (`attr.updates_available` of `sys/links`).
pub(super) fn updates_available(ctl: &Control) -> u64 {
    let reg = ctl.registry();
    reg.links
        .values()
        .filter(|l| {
            l.driver
                .strip_prefix(packages::DRIVER_PREFIX)
                .and_then(|name| reg.packages.get(name))
                .is_some_and(|p| update_of(ctl, p).1)
        })
        .count() as u64
}

/// `sys/links` again, with the count as it is now.
pub(super) async fn publish_count(ctx: &LinkCtx, ctl: &Control) {
    if let Err(e) = super::declare_links_node(ctx, ctl).await {
        debug!("sys/links: {e}");
    }
}

/// Every package's values and the count, again (a new index, a change in
/// the registry).
pub(super) async fn publish_all(ctx: &LinkCtx, ctl: &Control) {
    for p in ctl.registry().packages.values() {
        publish_package(ctx, ctl, p).await;
    }
    publish_count(ctx, ctl).await;
}

/// The values of `sys/packages/<name>` and its `update` and `rollback`.
pub(super) async fn declare_values(
    ctx: &LinkCtx,
    ctl: &Control,
    p: &PackageDef,
) -> wyrm_link_sdk::Result<()> {
    let node = format!("packages/{}", p.name);
    for leaf in PackageValue::ALL {
        ctx.declare_node(
            &format!("{node}/{leaf}"),
            NodeMeta::leaf(leaf.type_code()).attr("description", leaf.about()),
        )
        .await?;
    }
    ctx.declare_action(
        &node,
        "update",
        UpdatePackage::action()
            .display("Update")
            .group(GROUP_EDIT)
            .result(ActionResult::Type(TypeCode::Map))
            .timeout_ms(INSTALL_TIMEOUT_MS)
            .level(Perm::Config)
            // an update shows what the new version asks for beyond the old one
            .shown("accept", |p| {
                p.description(
                    "Network entries and grants the new version asks for beyond what \
                     the links have: an update without this shows them and changes nothing",
                )
            }),
    )
    .await?;
    ctx.declare_action(
        &node,
        "rollback",
        RollbackPackage::action()
            .display("Roll back")
            .group(GROUP_EDIT)
            .result(ActionResult::Type(TypeCode::Map))
            .timeout_ms(INSTALL_TIMEOUT_MS)
            .level(Perm::Config),
    )
    .await?;
    publish_package(ctx, ctl, p).await;
    publish_count(ctx, ctl).await;
    Ok(())
}

/// `sys/links/<id>/restore_points`: `[{at, version, size}]`, newest first.
async fn publish_restore_points(ctx: &LinkCtx, ctl: &Control, id: &str) {
    let rows = restore::list(&ctl.restore_root(), id)
        .into_iter()
        .rev()
        .map(|p| {
            map(vec![
                ("at", Value::UInt(p.at)),
                ("version", Value::Str(p.version)),
                ("size", Value::UInt(p.size)),
            ])
        })
        .collect();
    let path = format!("links/{id}/restore_points");
    if let Err(e) = ctx
        .update(&path, Value::Array(rows), Quality::Good, now_us())
        .await
    {
        debug!("{path}: {e}");
    }
}

pub(super) async fn declare_restore_points(
    ctx: &LinkCtx,
    ctl: &Control,
    id: &str,
) -> wyrm_link_sdk::Result<()> {
    ctx.declare_node(
        &format!("links/{id}/restore_points"),
        NodeMeta::leaf(TypeCode::Array).attr(
            "description",
            "Restore points of the link's private data, newest first: at, version, size.",
        ),
    )
    .await?;
    publish_restore_points(ctx, ctl, id).await;
    Ok(())
}

/// What holds a package in [`Control::updating`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Phase {
    /// An operation changes it: an install, the first steps of an update, a
    /// rollback, a removal, a restore of one of its links.
    Working,
    /// Its update is being checked (ADR 0048 §1.5); `stop`: who asked to
    /// stop the check and roll back.
    Checking { stop: Option<String> },
}

/// One operation on a package, from its first step to its last (ADR 0048
/// §1.9): while it lives no other update, rollback, install, removal or
/// restore of that package starts. Given back when it is dropped, whatever
/// way the operation ends.
pub(super) struct PackageClaim {
    ctl: Arc<Control>,
    name: String,
}

impl PackageClaim {
    /// The health check starts: `rollback` may now ask it to stop.
    fn checking(&self) {
        if let Some(p) = self
            .ctl
            .updating
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get_mut(&self.name)
        {
            *p = Phase::Checking { stop: None };
        }
    }
}

impl Drop for PackageClaim {
    fn drop(&mut self) {
        self.ctl
            .updating
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&self.name);
    }
}

/// One restore that replaces a link (`install_backup`, the broker restore), or its move to another
/// package (`use_package`): nothing else stops, starts, backs up or replaces the link meanwhile.
pub(super) struct LinkClaim {
    ctl: Arc<Control>,
    id: String,
}

impl Drop for LinkClaim {
    fn drop(&mut self) {
        self.ctl
            .link_ops
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&self.id);
    }
}

/// A rollback that began (ADR 0048 §1.6): written before anything changes
/// and removed when it is done, so a broker that ended in between finishes
/// it at its next start, before any link runs ([`Control::complete_rollbacks`]).
#[derive(Debug, Clone, PartialEq, minicbor::Encode, minicbor::Decode)]
pub(super) struct PendingRollback {
    /// The package.
    #[n(0)]
    name: String,
    /// The version that is rolled back.
    #[n(1)]
    from: String,
    /// The record the registry gets: the kept version with its report.
    #[n(2)]
    to: PackageDef,
    /// `(link, restore point)` of every link; `None`: the link has none.
    #[n(3)]
    points: Vec<(String, Option<String>)>,
    /// The update changed the store format: a link whose data does not come
    /// back must not run the kept version.
    #[n(4)]
    changes_state: bool,
    #[n(5)]
    sub: String,
    #[n(6)]
    reason: String,
    /// The links keep the private data they have (`restore_data: false`).
    #[n(7)]
    #[cbor(default)]
    keep_data: bool,
    /// The kept version takes params for addresses that the rolled back one does not, and nobody
    /// was asked: a link whose data does not come back must not run it.
    #[n(8)]
    #[cbor(default)]
    unasked: bool,
}

/// What [`Control::finish_rollback`] did.
#[derive(Debug, Default)]
pub(super) struct RolledBack {
    /// `<link> (<point>)` of each link whose data came back.
    restored: Vec<String>,
    /// What went wrong, for the audit and the caller.
    problems: Vec<String>,
    /// Links that must not start: held ([`Control::hold_link`]).
    held: Vec<String>,
}

/// The restore point a rollback applies for `link`: the one the update
/// itself took (`prev.points`), else, for a record written before the points
/// were kept, the newest of that version taken at or before `prev.replaced`.
fn point_for(
    root: &std::path::Path,
    link: &str,
    package: &str,
    prev: &PreviousDef,
) -> Option<restore::Point> {
    if let Some((_, id)) = prev.points.iter().find(|(l, _)| l == link) {
        return restore::list(root, link).into_iter().find(|p| &p.id == id);
    }
    if !prev.points.is_empty() {
        // the update took points, and none of this link (it came later)
        return None;
    }
    restore::newest_before(root, link, prev.replaced, package, &prev.def.version)
}

impl Control {
    /// What `links`, which run `old` (`None`: a driver of this broker), are asked for to run `new`
    /// with the capabilities `app` and the marks `marks`: an update, or another form of a driver.
    pub(super) async fn asks_of_change(
        self: &Arc<Self>,
        links: &[LinkDef],
        old: Option<&PackageDef>,
        new: &PackageDef,
        app: Option<&Capabilities>,
        marks: Marks,
    ) -> Result<Asks, LinkError> {
        if links.is_empty() {
            return Ok(Asks::default());
        }
        let (on, def, caps) = (links.to_vec(), new.clone(), app.cloned());
        let mut asks = self
            .looks(move |ctl| rights_asked(ctl, &on, &def, caps.as_ref()))
            .await?;
        let had = old.map_or(0, |p| {
            packages::serial_asked(&packages::dir(&self.packages_root(), p))
        });
        let ports = app.and_then(|c| more_ports(c, had));
        // an address that is in a param already becomes a grant with a new mark
        let marked = match marks.ask() {
            Some(_) => {
                let had = match old {
                    Some(p) => self.marks_here(p).await,
                    None => Marks::default(),
                };
                marks.beyond(&had).ask()
            }
            None => None,
        };
        // the package says them once, and each link gets them
        let of_all = ports.map(Ask::SerialPorts).into_iter().chain(marked);
        let of_all: Vec<Ask> = of_all.collect();
        for l in links {
            asks.each(&Owner::Link(l.id.clone()), of_all.clone());
        }
        Ok(asks)
    }

    /// Take package `name` for one operation; `busy` while another has it,
    /// or while a backup copies the data of one of its links.
    pub(super) fn claim_package(self: &Arc<Self>, name: &str) -> Result<PackageClaim, LinkError> {
        {
            let mut held = self.updating.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(phase) = held.get(name) {
                return Err(busy_package(name, phase));
            }
            held.insert(name.to_owned(), Phase::Working);
        }
        let claim = PackageClaim {
            ctl: self.clone(),
            name: name.to_owned(),
        };
        // claimed first, then looked: a backup or a restore that starts now
        // sees the claim
        let links: Vec<String> = links_of(self, name).into_iter().map(|l| l.id).collect();
        match self.replace_runs().or_else(|| self.backup_copies(&links)) {
            Some(e) => Err(e),
            None => Ok(claim),
        }
    }

    /// The `busy` of an operation while a restore with `mode: replace` is
    /// staged.
    fn replace_runs(&self) -> Option<LinkError> {
        self.replacing
            .load(std::sync::atomic::Ordering::SeqCst)
            .then(|| {
                LinkError::new(
                    Status::Busy,
                    "a restore is replacing this broker's state; try again after its restart",
                )
            })
    }

    /// Is the broker taken for a restore with `mode: replace` or its own update?
    pub fn is_replacing(&self) -> bool {
        self.replacing.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Take the broker for a restore with `mode: replace`: `busy` while an
    /// operation holds a package or a link, or another replace is staged.
    /// `false` gives it back (the restore was refused).
    pub(super) fn replacing(&self, on: bool) -> Result<(), LinkError> {
        use std::sync::atomic::Ordering::SeqCst;
        if !on {
            self.replacing.store(false, SeqCst);
            return Ok(());
        }
        if self.replacing.swap(true, SeqCst) {
            return Err(LinkError::new(
                Status::Busy,
                "a restore is being staged; one at a time",
            ));
        }
        // flagged first, then looked: a claim that starts now sees the flag
        if self.any_claim() {
            self.replacing.store(false, SeqCst);
            return Err(LinkError::new(
                Status::Busy,
                "a package or a link is being installed, updated, rolled back or restored; \
                 try again when it ends",
            ));
        }
        Ok(())
    }

    /// Take link `id` for a restore that replaces it or for its move to another package; `busy`
    /// while another operation has it or a backup copies its data.
    pub(super) fn claim_link(self: &Arc<Self>, id: &str) -> Result<LinkClaim, LinkError> {
        if !self
            .link_ops
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(id.to_owned())
        {
            return Err(LinkError::new(Status::Busy, link_held(id)));
        }
        let claim = LinkClaim {
            ctl: self.clone(),
            id: id.to_owned(),
        };
        match self
            .replace_runs()
            .or_else(|| self.backup_copies(&[id.to_owned()]))
        {
            Some(e) => Err(e),
            None => Ok(claim),
        }
    }

    /// Is any package or link held by an operation now?
    fn any_claim(&self) -> bool {
        !self
            .updating
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_empty()
            || !self
                .link_ops
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .is_empty()
    }

    /// The `busy` of a link that an operation holds: a restore of it, or
    /// any operation on its package.
    pub(super) fn link_busy(&self, id: &str) -> Option<LinkError> {
        if self
            .link_ops
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .contains(id)
        {
            return Some(LinkError::new(Status::Busy, link_held(id)));
        }
        self.link_updating(id)
    }

    fn rollback_dir(&self) -> PathBuf {
        self.restore_root().join(".rollback")
    }

    fn rollback_file(&self, name: &str) -> PathBuf {
        self.rollback_dir().join(format!("{name}.cbor"))
    }

    /// `data_dir/links/<id>/hold`: why the link must not start.
    fn hold_file(&self, id: &str) -> Option<PathBuf> {
        self.link_dir(id).ok().map(|d| d.join("hold"))
    }

    /// Why link `id` is held: its private data was not restored after a
    /// rollback over a change of the store format, so the version it would
    /// run cannot read what is there (ADR 0048 §1.6).
    pub fn link_hold(&self, id: &str) -> Option<String> {
        let text = std::fs::read_to_string(self.hold_file(id)?).ok()?;
        Some(text.trim().to_owned()).filter(|t| !t.is_empty())
    }

    /// Hold link `id`: it is not started (at a start of the broker, by
    /// `start`, by an update) until [`Control::release_hold`].
    pub(super) fn hold_link(&self, id: &str, why: &str) {
        let Some(path) = self.hold_file(id) else {
            return;
        };
        if let Some(dir) = path.parent() {
            if let Err(e) = std::fs::create_dir_all(dir) {
                warn!(link = id, "hold: {}: {e}", dir.display());
            }
        }
        if let Err(e) = secret::write_private(&path, why.as_bytes()) {
            warn!(link = id, "hold: {e}");
        }
    }

    /// Let a held link start again (its data was restored, or an operator
    /// said so with `start {force: true}`); `true` when it was held.
    pub(super) fn release_hold(&self, id: &str) -> bool {
        self.hold_file(id)
            .is_some_and(|p| std::fs::remove_file(p).is_ok())
    }

    /// The rollbacks that began and did not end.
    fn pending_rollbacks(&self) -> Vec<PendingRollback> {
        std::fs::read_dir(self.rollback_dir())
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "cbor"))
            .filter_map(|e| minicbor::decode(&std::fs::read(e.path()).ok()?).ok())
            .collect()
    }

    /// The rest of a rollback whose links are stopped: the registry names
    /// the kept version again, then each link's private data comes back from
    /// its restore point. Every step may run again (a broker that ended in
    /// the middle): the registry is written only while it still names the
    /// rolled-back version, and a restore point applies to whatever is
    /// there. `Err`: the registry was not written and nothing changed.
    /// Blocking.
    pub(super) fn finish_rollback(&self, p: &PendingRollback) -> Result<RolledBack, RollbackError> {
        let current = self.registry().packages.get(&p.name).cloned();
        match &current {
            None => {
                self.clear_rollback(&p.name);
                return Err(RollbackError::NoPackage(p.name.clone()));
            }
            Some(c) if c.version == p.to.version => {}
            Some(c) if c.version == p.from => {
                if p.to.kind == PackageKind::Wasm {
                    self.publish_component(&p.to)?;
                }
                if let Err(e) = self.apply(Op::PutPackage(p.to.clone())) {
                    if c.kind == PackageKind::Wasm {
                        let _ = self.publish_component(c);
                    }
                    return Err(RollbackError::Registry(e));
                }
            }
            Some(c) => {
                self.clear_rollback(&p.name);
                return Err(RollbackError::Moved {
                    name: p.name.clone(),
                    at: c.version.clone(),
                    from: p.from.clone(),
                });
            }
        }
        let mut out = RolledBack::default();
        let known = self.registry().links;
        for (id, point) in &p.points {
            if !known.contains_key(id) || p.keep_data {
                continue;
            }
            let applied = match point {
                Some(pid) => self.restore_point_apply(id, pid).map(|()| pid.clone()),
                None => Err(PointApplyError::None),
            };
            match applied {
                Ok(pid) => {
                    self.release_hold(id);
                    out.restored.push(format!("{id} ({pid})"));
                }
                Err(e) if p.changes_state || p.unasked => {
                    let but = match p.changes_state {
                        true => format!("cannot read the store format {} wrote", p.from),
                        false => format!(
                            "may send to addresses in params that were none for {}",
                            p.from
                        ),
                    };
                    let why = format!(
                        "the rollback of {} {} to {} did not restore this link's data ({e}), \
                         and {} {but}. The link is not \
                         started: restore it with Add a link ▸ From backup (a restore point \
                         of data_dir/restore/{id} or a backup), or start it as it is with \
                         start {{force: true}}",
                        p.name, p.from, p.to.version, p.to.version
                    );
                    self.hold_link(id, &why);
                    out.held.push(id.clone());
                    out.problems
                        .push(format!("{id}: {e}; the link is held, not started"));
                }
                Err(e) => out.problems.push(format!("{id}: {e}, its data stays")),
            }
        }
        if !out.problems.is_empty() {
            // what did not come back is said where people look
            let mut told = p.to.clone();
            if let Some(r) = told.last_update.as_mut() {
                r.reason = format!("{}; {}", r.reason, out.problems.join("; "));
            }
            if let Err(e) = self.apply(Op::PutPackage(told)) {
                warn!(package = %p.name, "last_update: {e}");
            }
        }
        if p.from != p.to.version {
            let mut gone = p.to.clone();
            gone.version = p.from.clone();
            wyrm_core::files::discard_dir(&packages::dir(&self.packages_root(), &gone));
        }
        self.clear_rollback(&p.name);
        Ok(out)
    }

    fn write_rollback(&self, p: &PendingRollback) -> Result<(), RollbackError> {
        let dir = self.rollback_dir();
        std::fs::create_dir_all(&dir)
            .map_err(|e| RollbackError::Record(FileError::new(&dir, e)))?;
        let bytes = minicbor::to_vec(p).map_err(RollbackError::Encode)?;
        let path = self.rollback_file(&p.name);
        secret::write_private(&path, &bytes)
            .map_err(|e| RollbackError::Record(FileError::new(&path, e)))
    }

    fn clear_rollback(&self, name: &str) {
        // a record that stayed is finished again at the next start (`complete_rollbacks`)
        let file = self.rollback_file(name);
        if let Err(e) = std::fs::remove_file(&file).or_else(wyrm_core::files::gone_ok) {
            tracing::error!(package = name, "{} stays: {e}", file.display());
        }
        wyrm_core::files::discard_empty_dir(&self.rollback_dir());
    }

    /// At a start of the broker, before any link runs: finish the rollbacks
    /// a broker that ended left in the middle (ADR 0048 §1.6).
    pub(super) fn complete_rollbacks(&self) {
        for p in self.pending_rollbacks() {
            let (status, detail) = match self.finish_rollback(&p) {
                Ok(done) => {
                    let mut d = format!(
                        "{} → {}: {}; finished at the start of the broker",
                        p.from, p.to.version, p.reason
                    );
                    if !done.restored.is_empty() {
                        d.push_str(&format!("; data restored: {}", done.restored.join(", ")));
                    }
                    if !done.problems.is_empty() {
                        d.push_str(&format!("; {}", done.problems.join("; ")));
                    }
                    let st = if done.problems.is_empty() {
                        Status::Ok
                    } else {
                        Status::InternalError
                    };
                    (st, d)
                }
                Err(e) => (
                    Status::InternalError,
                    format!(
                        "{} → {}: not finished at the start of the broker: {e}",
                        p.from, p.to.version
                    ),
                ),
            };
            if status != Status::Ok {
                warn!(package = %p.name, "rollback: {detail}");
            }
            self.record(&p.sub, AuditOp::UpdateRollback, &p.name, status, &detail);
        }
    }

    /// Where restore points are kept: `data_dir/restore/<link>/`.
    pub fn restore_root(&self) -> PathBuf {
        self.cfg.data_dir.join("restore")
    }

    /// Take a restore point of `link` now (ADR 0048 §1.3, §3.5): a link
    /// backup without history and without the package, sealed for this
    /// broker, with the link's key list `keys` beside it. The link keeps
    /// running. Blocking: call it off the async runtime.
    pub(super) fn restore_point_now(
        &self,
        link: &str,
        package: &str,
        version: &str,
        keys: Option<Vec<String>>,
    ) -> Result<restore::Point, restore::MakeError<BackupError>> {
        restore::make(
            &self.restore_root(),
            link,
            package,
            version,
            keys,
            now_s(),
            |path| {
                let made = self.link_restore_point_to(link, path)?;
                Ok::<_, BackupError>((made.size, made.skipped))
            },
        )
    }

    /// Give the stopped link `link` the private data and secrets of its
    /// restore point `id` back. Blocking.
    pub(super) fn restore_point_apply(&self, link: &str, id: &str) -> Result<(), PointApplyError> {
        let file = restore::file(&self.restore_root(), link, id)?;
        Ok(self.link_restore_data(link, &file)?)
    }

    /// `packages.keep_previous_days` in seconds (1 to 365 days).
    pub(super) fn keep_previous_s(&self) -> u64 {
        u64::from(self.cfg.keep_previous_days.clamp(1, 365)) * 86_400
    }

    /// Is the update of package `name` being checked now (ADR 0048 §1.5)?
    pub fn package_updating(&self, name: &str) -> bool {
        self.is_updating(name)
    }

    /// Is package `name` held by any operation (not only a health check)?
    fn is_updating(&self, name: &str) -> bool {
        self.updating
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .contains_key(name)
    }

    /// `busy` while an operation holds package `name`.
    pub(super) fn not_updating(&self, name: &str) -> Result<(), LinkError> {
        match self
            .updating
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(name)
        {
            Some(phase) => Err(busy_package(name, phase)),
            None => Ok(()),
        }
    }

    /// The `busy` of a link whose package an operation holds.
    pub(super) fn link_updating(&self, id: &str) -> Option<LinkError> {
        let driver = self.registry().links.get(id)?.driver.clone();
        let name = driver.strip_prefix(packages::DRIVER_PREFIX)?;
        self.not_updating(name).err()
    }

    /// Who asked to stop the check of `name` and roll back.
    fn update_stop_requested(&self, name: &str) -> Option<String> {
        match self
            .updating
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(name)
        {
            Some(Phase::Checking { stop }) => stop.clone(),
            _ => None,
        }
    }

    /// Ask the running check of `name` to roll back now; `false`: none runs.
    fn request_update_stop(&self, name: &str, sub: &str) -> bool {
        match self
            .updating
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get_mut(name)
        {
            Some(Phase::Checking { stop }) => {
                *stop = Some(sub.to_owned());
                true
            }
            _ => false,
        }
    }

    /// A long step of a background check (its rollback, its end): `None`
    /// while the broker closes for a rebuild, as [`Control::busy`].
    pub(super) fn busy_owned(self: &Arc<Self>) -> Option<BusyOwned> {
        use std::sync::atomic::Ordering::SeqCst;
        self.inflight.fetch_add(1, SeqCst);
        let b = BusyOwned(self.clone());
        (!self.closing.load(SeqCst)).then_some(b)
    }

    /// A rebuild of the router is waiting: the check of `plan` steps aside
    /// and goes on with the next router ([`resume`]).
    fn pause_check(&self, plan: UpdatePlan) {
        debug!(package = %plan.name, "health check paused for a rebuild");
        self.paused_checks
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(plan);
    }
}

/// Does a rollback put the links' private data back to the restore points
/// of the update (ADR 0048 §1.6)? What the caller says (`asked`); else yes
/// when the update changed the store format (the kept version cannot read
/// what is there) or did not end well (`report`: links that did not come
/// back, nodes that are gone: the new version may have damaged the data),
/// and no for an update that ended well: the links keep the data they have,
/// with all that was configured since. `Err`: `false` was asked for an
/// update that changed the store format.
fn restores_data(
    asked: Option<bool>,
    changes_state: bool,
    report: &UpdateReport,
) -> Result<bool, ()> {
    let suspect = report.result != UpdateResult::Ok || report.gone > 0;
    let restore = asked.unwrap_or(changes_state || suspect);
    if changes_state && !restore {
        return Err(());
    }
    Ok(restore)
}

fn link_held(id: &str) -> String {
    format!("link {id} is being restored or moved to another package; try again when it ends")
}

/// The `busy` of a package that an operation holds.
fn busy_package(name: &str, phase: &Phase) -> LinkError {
    LinkError::new(
        Status::Busy,
        match phase {
            Phase::Checking { .. } => format!(
                "the update of {name} is being checked (sys/packages/{name}/last_update); \
                 try again when it ends, or stop it with rollback"
            ),
            Phase::Working => format!(
                "{name} is being installed, updated, rolled back or restored; try again \
                 when it ends"
            ),
        },
    )
}

/// One link of a package before its update.
#[derive(Debug, Clone)]
struct LinkBefore {
    id: String,
    /// Its keys; `None`: it did not answer (stopped, or more keys than one
    /// read returns), so the check only waits for it to answer.
    keys: Option<BTreeSet<String>>,
}

/// What the health check of one update needs.
pub(super) struct UpdatePlan {
    name: String,
    report: UpdateReport,
    links: Vec<LinkBefore>,
    auto_rollback_s: u32,
    /// A link took the new code by a hot start.
    hot: bool,
    /// Why the links do not have all the rights that were accepted: the update did not go well,
    /// also when each link answers.
    not_given: Option<String>,
    sub: String,
    /// The time the check has left.
    left: Duration,
    /// The package is this update's until the check ends, also while the
    /// check waits for a rebuild of the router.
    _claim: PackageClaim,
}

impl UpdatePlan {
    /// The window the links were given, for the report.
    fn wait_s(&self) -> u32 {
        match self.auto_rollback_s {
            0 => REPORT_WAIT_S,
            s => s,
        }
    }

    /// Why this is not a good update, given how its links are now.
    fn why(&self, health: &Health) -> Option<String> {
        let links = (!health.good()).then(|| health.why(self.wait_s()));
        let all: Vec<String> = self.not_given.iter().cloned().chain(links).collect();
        (!all.is_empty()).then(|| all.join("; "))
    }

    /// How an update ends that keeps the new version.
    fn end(&self, health: &Health) -> (UpdateResult, String) {
        let result = match health.down.is_empty() && self.not_given.is_none() {
            true => UpdateResult::Ok,
            false => UpdateResult::Failed,
        };
        let why = self.why(health).map(|w| format!("{w} (not rolled back)"));
        (result, why.unwrap_or_default())
    }
}

/// The links of a package against what they were before its update.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Health {
    /// Links that do not answer.
    down: Vec<String>,
    kept: u32,
    /// `<link>/<path>` of every key that is new, and of every key that is gone.
    new: Vec<String>,
    gone: Vec<String>,
}

impl Health {
    fn good(&self) -> bool {
        self.down.is_empty() && self.gone.is_empty()
    }

    /// The counts and the first keys into `r`.
    fn fill(&self, r: &mut UpdateReport) {
        r.kept = self.kept;
        r.new = u32::try_from(self.new.len()).unwrap_or(u32::MAX);
        r.gone = u32::try_from(self.gone.len()).unwrap_or(u32::MAX);
        r.new_keys = self.new.iter().take(UPDATE_REPORT_KEYS).cloned().collect();
        r.gone_keys = self.gone.iter().take(UPDATE_REPORT_KEYS).cloned().collect();
    }

    /// Why this is not good, for people.
    fn why(&self, within_s: u32) -> String {
        let mut parts = Vec::new();
        if !self.down.is_empty() {
            parts.push(format!(
                "{} did not come back within {within_s} s",
                self.down.join(", ")
            ));
        }
        if !self.gone.is_empty() {
            let mut by_link: BTreeMap<&str, usize> = BTreeMap::new();
            for k in &self.gone {
                *by_link.entry(k.split('/').next().unwrap_or(k)).or_default() += 1;
            }
            for (link, n) in by_link {
                if !self.down.iter().any(|d| d == link) {
                    parts.push(format!(
                        "{link} did not declare {n} of its nodes again within {within_s} s"
                    ));
                }
            }
        }
        parts.join("; ")
    }
}

/// `health` of `links` given what each answers now (`None`: no answer).
fn compare(links: &[LinkBefore], now: &[Option<BTreeSet<String>>]) -> Health {
    let mut h = Health::default();
    for (l, now) in links.iter().zip(now) {
        let key = |k: &String| format!("{}/{k}", l.id);
        match (&l.keys, now) {
            (before, None) => {
                h.down.push(l.id.clone());
                // what a link that is not there had is gone
                h.gone.extend(before.iter().flatten().map(key));
            }
            (Some(before), Some(now)) => {
                let kept = u32::try_from(before.intersection(now).count()).unwrap_or(u32::MAX);
                h.kept = h.kept.saturating_add(kept);
                h.gone.extend(before.difference(now).map(key));
                h.new.extend(now.difference(before).map(key));
            }
            // nothing to compare with: it answers, that is all we asked
            (None, Some(_)) => {}
        }
    }
    h
}

/// Grants and network entries the new version asks for that `link` lacks.
pub(super) fn missing_rights(
    link: &LinkDef,
    new: &PackageDef,
    app: Option<&Capabilities>,
) -> (Vec<LinkGrant>, Vec<String>) {
    let grants = new
        .requester
        .iter()
        .filter(|w| {
            !link
                .grants
                .iter()
                .any(|g| g.path == w.path && g.perm >= w.perm)
        })
        .cloned()
        .collect();
    // a `net` this broker cannot read grants nothing: every entry is asked for
    let has: BTreeSet<String> = match StoredParams::read(&link.params) {
        Ok(p) => p.net_list().into_iter().collect(),
        Err(e) => {
            warn!(link = %link.id, "params: {e}");
            BTreeSet::new()
        }
    };
    let net = app
        .map(|c| {
            c.net
                .iter()
                .filter(|e| !has.contains(e.as_str()))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    (grants, net)
}

/// What a link gets with `grants`, `net` and `host`, as it was asked ([`rights_asked`]).
pub(super) fn as_asks(
    grants: &[LinkGrant],
    net: &[String],
    host: &crate::registry::HostGrants,
) -> Vec<Ask> {
    let grants = grants.iter().cloned().map(Ask::Grant);
    let net = net.iter().map(Ask::network);
    grants.chain(net).chain(Ask::of_host(host)).collect()
}

/// The params of link `l`, to add network entries to them.
fn stored_params(l: &LinkDef) -> Result<StoredParams, RightsError> {
    StoredParams::read(&l.params).map_err(|why| RightsError::Unread {
        link: l.id.clone(),
        why,
    })
}

/// What a link lacks: of the host, grants, network entries.
type Lacks<'a> = (
    &'a LinkDef,
    crate::registry::HostGrants,
    Vec<LinkGrant>,
    Vec<String>,
);

impl Admin {
    /// This responder's handles for a task that outlives the request (the
    /// health check): the same tree, control plane and embedded links.
    pub(super) fn worker(&self) -> Admin {
        Admin {
            ctx: self.ctx.clone(),
            ctl: self.ctl.clone(),
            embedded: self.embedded.clone(),
            _broker: None,
        }
    }

    fn client(&self) -> wyrm_client::WyrmClient {
        wyrm_client::WyrmClient::new(self.ctx.client().clone()).with_timeout(KEYS_TIMEOUT)
    }

    /// The key list of link `id` (`~meta?view=keys` of its root), as any
    /// reader without a token sees it; `None` when it does not answer.
    async fn link_keys(&self, id: &str) -> Option<BTreeSet<String>> {
        let root = format!("wy/{}/downstream/{id}", self.ctl.cfg.site);
        self.client()
            .resolve(&root, None, None)
            .await
            .ok()
            .map(|k| k.into_iter().collect())
    }

    /// Does link `id` answer at all?
    async fn link_answers(&self, id: &str) -> bool {
        let root = format!("wy/{}/downstream/{id}", self.ctl.cfg.site);
        self.client().meta(&root).await.is_ok()
    }

    async fn health(&self, links: &[LinkBefore]) -> Health {
        let mut now = Vec::with_capacity(links.len());
        for l in links {
            now.push(match &l.keys {
                Some(_) => self.link_keys(&l.id).await,
                None => self.link_answers(&l.id).await.then(BTreeSet::new),
            });
        }
        compare(links, &now)
    }

    /// A restore point of `link` (ADR 0048 §1.3, §3.5), audited and shown
    /// in `sys/links/<id>/restore_points`.
    pub(super) async fn take_restore_point(
        &self,
        link: &str,
        package: &str,
        version: &str,
        keys: Option<Vec<String>>,
        sub: &str,
    ) -> Result<restore::Point, TakePointError> {
        let ctl = self.ctl.clone();
        let (l, p, v) = (link.to_owned(), package.to_owned(), version.to_owned());
        let made = tokio::task::spawn_blocking(move || ctl.restore_point_now(&l, &p, &v, keys))
            .await
            .map_err(TakePointError::Join)?;
        match &made {
            Ok(p) => self.ctl.record(
                sub,
                AuditOp::RestorePoint,
                link,
                Status::Ok,
                &format!(
                    "{} {package} {version} {} B{}",
                    p.id,
                    p.size,
                    match p.skipped {
                        0 => String::new(),
                        n => format!("; {n} entries skipped (not files)"),
                    }
                ),
            ),
            Err(e) => self.ctl.record(
                sub,
                AuditOp::RestorePoint,
                link,
                Status::InternalError,
                &e.to_string(),
            ),
        }
        publish_restore_points(&self.ctx, &self.ctl, link).await;
        made.map_err(|source| TakePointError::Point {
            link: link.to_owned(),
            source,
        })
    }

    /// What each of `links` lacks of what the version `new` asks for. `Err`: `accepted` is not for
    /// all of it, or the params of a link that gets network entries cannot be read.
    fn rights_to_apply<'a>(
        &self,
        links: &'a [LinkDef],
        new: &PackageDef,
        app: Option<&Capabilities>,
        accepted: &Accepted,
    ) -> Result<Vec<Lacks<'a>>, RightsError> {
        accepted.check(&Owner::Package(new.name.clone()));
        let mut rights = Vec::new();
        for l in links {
            let host = self.ctl.host_missing(l, new);
            let (grants, net) = missing_rights(l, new, app);
            accepted
                .covers(&Owner::Link(l.id.clone()), &as_asks(&grants, &net, &host))
                .map_err(RightsError::Grant)?;
            if !net.is_empty() && l.origin != Origin::Config {
                stored_params(l)?;
            }
            rights.push((l, host, grants, net));
        }
        Ok(rights)
    }

    /// Give the links of the package what the new version asks for and they
    /// lack (the caller accepted it): grants as `links/<id>/~act/grant`
    /// does, network entries added to the link's `net` param. `true` when a
    /// link's params changed (it must start again to read them).
    pub(super) fn apply_rights(
        &self,
        links: &[LinkDef],
        new: &PackageDef,
        app: Option<&Capabilities>,
        accepted: &Accepted,
        sub: &str,
    ) -> Result<bool, RightsError> {
        let rights = self.rights_to_apply(links, new, app, accepted)?;
        let (mut granted, mut params_changed) = (false, false);
        for (l, host, grants, net) in rights {
            if !host.is_empty() {
                let all = l.host.clone().unwrap_or_default().with(&host);
                // its process starts again for the new version
                self.ctl
                    .set_host(&l.id, l.host.as_ref(), &all, sub)
                    .map_err(RightsError::Grant)?;
            }
            for g in grants {
                granted |= self
                    .set_grant(&l.id, &g.path, g.perm, sub)
                    .map_err(RightsError::Grant)?;
            }
            if net.is_empty() {
                continue;
            }
            if l.origin == Origin::Config {
                warn!(link = %l.id, "net {}: the link is defined in wyrmd.json5; add it there", net.join(","));
                continue;
            }
            let stored = stored_params(l)?;
            let mut all = stored.net_list();
            all.extend(net.iter().cloned());
            let mut params = stored.rest;
            params.insert("net".into(), Value::Str(all.join(",")));
            self.ctl
                .apply(Op::Update {
                    id: l.id.clone(),
                    mode: l.mode,
                    params: encode_params(&Value::Map(params)).map_err(RightsError::Params)?,
                })
                .map_err(RightsError::Registry)?;
            self.ctl.record(
                sub,
                AuditOp::Update,
                &l.id,
                Status::Ok,
                &format!("net +{} ({} {})", net.join(","), new.name, new.version),
            );
            params_changed = true;
        }
        if granted {
            // the router ACL and every link's trust list follow
            self.ctl.schedule_reload(Rebuild::Grants, &new.name);
        }
        Ok(params_changed)
    }

    /// Each of `links` with its keys, read before anything stops.
    async fn links_before(&self, links: &[LinkDef]) -> Vec<LinkBefore> {
        let mut before = Vec::new();
        for l in links {
            before.push(LinkBefore {
                id: l.id.clone(),
                keys: self.link_keys(&l.id).await,
            });
        }
        before
    }

    /// The restore point of each of `links` (with the keys it had,
    /// `before`) for the update of package `name` from version `old`, taken
    /// one by one until one fails: the points taken, and that failure.
    async fn take_points(
        &self,
        links: &[LinkDef],
        before: &[LinkBefore],
        name: &str,
        old: &str,
        sub: &str,
    ) -> (TakenPoints, Result<(), UpdateError>) {
        let mut points = TakenPoints::default();
        let mut taken = Ok(());
        for (l, b) in links.iter().zip(before) {
            let listed = b.keys.as_ref().map(|k| k.iter().cloned().collect());
            match self.take_restore_point(&l.id, name, old, listed, sub).await {
                Ok(p) => {
                    points.shown.push(format!("{} ({} B)", l.id, p.size));
                    points.ids.push((l.id.clone(), p.id));
                }
                Err(e) => {
                    taken = Err(UpdateError::Point(e));
                    break;
                }
            }
        }
        (points, taken)
    }

    /// `links`, stopped for their restore points, started again on the old
    /// version after an update that did not go on.
    async fn start_again(&self, links: &[LinkDef], sub: &str) {
        for l in links {
            let _ = self.resume_link(&l.id, sub).await;
        }
    }

    /// The links of an update on the new version `def`: the rights the
    /// installer accepted, then a start (a hot start where it may) of each.
    /// What did not go is added to the result `m`. Returns whether a link was hot started, and
    /// why the rights were not all applied: the update then ends as one that failed.
    async fn links_on_new_version(
        &self,
        links: &[LinkDef],
        def: &PackageDef,
        app: Option<&Capabilities>,
        accepted: &Accepted,
        sub: &str,
        m: &mut String,
    ) -> (bool, Option<String>) {
        let (params_changed, not_given) = match self.apply_rights(links, def, app, accepted, sub) {
            Ok(changed) => (changed, None),
            Err(e) => {
                let why = format!("the accepted rights were not all applied: {e}");
                m.push_str(&format!("; {why}"));
                (true, Some(why))
            }
        };
        // a link whose params changed reads them at a start, not a hot start
        let (failed, hot) = self
            .upgrade_links(def, app.is_some() && !params_changed, sub)
            .await;
        if !failed.is_empty() {
            m.push_str(&format!("; not restarted: {}", failed.join(", ")));
        }
        (hot, not_given)
    }

    /// The links that run `old`, with what they are asked for on the version `new`.
    pub(super) async fn change_to(
        &self,
        old: &PackageDef,
        new: &packages::Unpacked,
        marks: Marks,
    ) -> Result<Change, UpdateError> {
        let links = links_of(&self.ctl, &old.name);
        let asks = self
            .ctl
            .asks_of_change(&links, Some(old), &new.def, new.app.as_ref(), marks)
            .await
            .map_err(UpdateError::Looks)?;
        Ok(Change { links, asks })
    }

    /// Replace the installed version `old` of a package by the unpacked one, for the links of
    /// `change` and with an answer to its asks
    /// (ADR 0048 §1.2–1.5); returns the message of the install result. The
    /// health check goes on after this returns.
    pub(super) async fn update_package(
        &self,
        old: &PackageDef,
        unpacked: packages::Unpacked,
        change: Change,
        opts: UpdateOpts,
        sub: &str,
        claim: PackageClaim,
    ) -> Result<String, UpdateError> {
        let ctl = &self.ctl;
        let accept = opts.accept;
        let def = unpacked.def.clone();
        let app = unpacked.app.clone();
        let app = app.as_ref();
        let note = unpacked.note.clone();
        let name = def.name.clone();
        let root = ctl.packages_root();
        let changes_state = !unpacked.reads_state.contains(&old.state());
        if changes_state && !opts.restore_point {
            return Err(UpdateError::NeedsRestorePoint {
                name,
                version: def.version,
                reads: unpacked.reads_state.clone(),
                old: old.version.clone(),
                wrote: old.state(),
            });
        }
        // new rights only when the installer saw them and said so (as an install)
        let Change { links, asks } = change;
        let of = Owner::Package(name.clone());
        let accepted = asks.answer(of, accept).map_err(|asks| UpdateError::Asks {
            name: name.clone(),
            version: def.version.clone(),
            // what more than one link is asked is read once
            asks: BTreeSet::from_iter(asks.words()).into_iter().collect(),
        })?;
        // a fault of the answer shows here, while nothing has changed
        self.rights_to_apply(&links, &def, app, &accepted)
            .map_err(UpdateError::Rights)?;
        let reuse = clear_or_reuse_version_dir(old, &def, &root)?;

        // Before anything stops: each link's keys.
        let before = self.links_before(&links).await;
        // Each link's restore point. A point is a copy file by file: every
        // file is whole (the stores write by rename), but the files of a
        // link that runs are not of one moment. When the update changes the
        // store format the point is the only way back, so the links stop
        // for the copy; else the copy is taken while they run (ADR 0048
        // §1.3). Whatever fails from here until the registry names the new
        // version starts them again, on the old one.
        let stopped = changes_state && opts.restore_point;
        if stopped {
            for l in &links {
                if let Err(e) = self.stop_link(&l.id, sub).await {
                    debug!(link = %l.id, "stop for the restore point: {e}");
                }
            }
        }
        let (
            TakenPoints {
                shown: points,
                ids: point_ids,
            },
            taken,
        ) = if opts.restore_point {
            self.take_points(&links, &before, &name, &old.version, sub)
                .await
        } else {
            (TakenPoints::default(), Ok(()))
        };
        // The new files beside the old ones.
        let placed = taken.and_then(|()| {
            if reuse {
                drop(unpacked);
                Ok(())
            } else {
                unpacked
                    .commit(&root)
                    .map(|_| ())
                    .map_err(UpdateError::Commit)
            }
        });
        if let Err(e) = placed {
            if stopped {
                self.start_again(&links, sub).await;
            }
            return Err(e);
        }

        // The time of the update is taken after its restore points (they
        // are named in `previous.points` too: a rollback applies those).
        let now = now_s();
        // Then the registry.
        let report = started_report(old, &def, &links, changes_state, opts.restore_point, now);
        let new = updated_def(&def, old, &report, point_ids, now + ctl.keep_previous_s());
        let put = register_version(ctl, &def, &new);
        if let Err(e) = put {
            // as before the update: the old version is the installed one
            if !reuse {
                wyrm_core::files::discard_dir(&packages::dir(&root, &def));
            }
            if old.kind == PackageKind::Wasm {
                let _ = ctl.publish_component(old);
            }
            if stopped {
                self.start_again(&links, sub).await;
            }
            return Err(e);
        }
        drop_older_version(old, &def, &root);
        ctl.record(
            sub,
            AuditOp::PackageInstall,
            &name,
            Status::Ok,
            &install_detail(&def, app),
        );
        ctl.record(
            sub,
            AuditOp::PackageUpdate,
            &name,
            Status::Ok,
            &update_detail(old, &def, &report, &opts),
        );
        // From here the new version is the installed one: what fails below
        // is told, and the links still start and are checked.
        if let Err(e) = super::declare_package(&self.ctx, ctl, &new).await {
            debug!(package = %name, "values after the update: {e}");
        }
        let mut m = format!("package {name} {} → {}", old.version, def.version);
        if let Some(n) = note {
            m.push_str(&format!("; {n}"));
        }
        let (hot, not_given) = self
            .links_on_new_version(&links, &def, app, &accepted, sub, &mut m)
            .await;
        if !points.is_empty() {
            m.push_str(&format!("; restore points: {}", points.join(", ")));
        }
        if links.is_empty() {
            return Ok(m);
        }
        // The check goes on by itself, with the package still this update's.
        claim.checking();
        let stopped_by_operator = ctl.registry().stopped.clone();
        let mut plan = UpdatePlan {
            name: name.clone(),
            report,
            // a link an operator stopped is not expected back
            links: before
                .into_iter()
                .filter(|l| !stopped_by_operator.contains(&l.id))
                .collect(),
            auto_rollback_s: opts.auto_rollback_s,
            hot,
            not_given,
            sub: sub.to_owned(),
            left: Duration::ZERO,
            _claim: claim,
        };
        plan.left = Duration::from_secs(plan.wait_s().into());
        let worker = self.worker();
        tokio::spawn(async move { worker.check_update(plan).await });
        m.push_str(&checking_message(&name, opts.auto_rollback_s));
        Ok(m)
    }

    /// The health check of one update (ADR 0048 §1.5): polls the links
    /// until they are all back with every key they had and stay so, or the
    /// time is up, or someone stops it; then keeps, rolls back or reports.
    /// A rebuild of the router that waits meanwhile gets its way: the check
    /// steps aside and [`resume`] starts it again on the new router.
    async fn check_update(self, mut plan: UpdatePlan) {
        use std::sync::atomic::Ordering::SeqCst;
        let ctl = self.ctl.clone();
        let name = plan.name.clone();
        let settle = if plan.hot { SETTLE_HOT } else { SETTLE };
        let deadline = tokio::time::Instant::now() + plan.left;
        let leaf = format!("packages/{name}/last_update");
        let mut seen: Option<(Health, tokio::time::Instant)> = None;
        let (health, stopped) = loop {
            if ctl.closing.load(SeqCst) || self.ctx.is_closed() {
                plan.left = deadline.saturating_duration_since(tokio::time::Instant::now());
                return ctl.pause_check(plan);
            }
            let h = self.health(&plan.links).await;
            if let Some(who) = ctl.update_stop_requested(&name) {
                break (h, Some(who));
            }
            // with auto rollback off a link that answers is all the report waits for
            let enough = h.good() || (plan.auto_rollback_s == 0 && h.down.is_empty());
            let now = tokio::time::Instant::now();
            match &seen {
                Some((prev, since)) if *prev == h => {
                    if enough && now.duration_since(*since) >= settle {
                        break (h, None);
                    }
                }
                _ => {
                    // progress for whoever watches: `n of m` nodes are back
                    let mut r = plan.report.clone();
                    h.fill(&mut r);
                    let _ = self
                        .ctx
                        .update(&leaf, report_value(&r), Quality::Good, now_us())
                        .await;
                    seen = Some((h.clone(), now));
                }
            }
            if now >= deadline {
                break (h, None);
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        };
        // What follows stops and starts links: a rebuild waits for it, and
        // one that is closing the router already comes first.
        let Some(_busy) = ctl.busy_owned() else {
            plan.left = deadline.saturating_duration_since(tokio::time::Instant::now());
            return ctl.pause_check(plan);
        };

        let mut report = plan.report.clone();
        health.fill(&mut report);
        let rollback = match &stopped {
            Some(who) => Some(format!("stopped by {who}")),
            None if plan.auto_rollback_s > 0 => plan.why(&health),
            None => None,
        };
        match rollback {
            Some(reason) => {
                // the update did not end well: what the new version wrote goes
                if let Err(e) = self
                    .roll_back(
                        &name,
                        &plan.sub,
                        &reason,
                        report.clone(),
                        Some(true),
                        RollbackBy::HealthCheck,
                    )
                    .await
                {
                    report.result = UpdateResult::Failed;
                    report.reason = format!("{reason}; the rollback failed: {e}");
                    self.finish(&name, report, &plan.sub).await;
                }
            }
            None => {
                (report.result, report.reason) = plan.end(&health);
                self.finish(&name, report, &plan.sub).await;
            }
        }
        // the package is free again: its claim goes with the plan
        drop(plan);
    }

    /// Store the end of an update that kept the new version, and audit it.
    async fn finish(&self, name: &str, report: UpdateReport, sub: &str) {
        let Some(mut def) = self.ctl.registry().packages.get(name).cloned() else {
            return;
        };
        let status = if report.result == UpdateResult::Ok {
            Status::Ok
        } else {
            Status::InternalError
        };
        self.ctl.record(
            sub,
            AuditOp::PackageUpdate,
            name,
            status,
            &format!(
                "{} → {} {}: kept {}, new {}, gone {}{}",
                report.from,
                report.to,
                report.result,
                report.kept,
                report.new,
                report.gone,
                if report.reason.is_empty() {
                    String::new()
                } else {
                    format!("; {}", report.reason)
                }
            ),
        );
        def.last_update = Some(report);
        if let Err(e) = self.ctl.apply(Op::PutPackage(def.clone())) {
            warn!(package = name, "last_update: {e}");
        }
        publish_package(&self.ctx, &self.ctl, &def).await;
        publish_count(&self.ctx, &self.ctl).await;
    }

    /// Back to the kept version (ADR 0048 §1.6): the links stop, the
    /// registry names the previous version again, each link's private data
    /// comes back from its newest restore point taken at or before the
    /// update, the links start. `report` (of the update that is undone)
    /// becomes `last_update` with `rolled_back` and `reason`. Nothing changes
    /// on `Err`.
    ///
    /// `by` answers for the addresses that the kept version opens beyond the present one
    /// ([`Asks::answer_rollback`]). No params of a link are edited during a health check, so then
    /// only data that is not restored can have some.
    async fn roll_back(
        &self,
        name: &str,
        sub: &str,
        reason: &str,
        mut report: UpdateReport,
        restore_data: Option<bool>,
        by: RollbackBy,
    ) -> Result<String, RollbackError> {
        let ctl = &self.ctl;
        let cur = ctl
            .registry()
            .packages
            .get(name)
            .cloned()
            .ok_or_else(|| RollbackError::NoPackage(name.to_owned()))?;
        let prev = cur
            .previous
            .clone()
            .ok_or_else(|| RollbackError::NoPrevious(name.to_owned()))?;
        let root = ctl.packages_root();
        if !packages::dir(&root, &prev.def)
            .join(&prev.def.entry)
            .is_file()
        {
            return Err(RollbackError::KeptGone {
                name: name.to_owned(),
                version: prev.def.version.clone(),
            });
        }
        let links = links_of(ctl, name);
        let restore_data =
            restores_data(restore_data, prev.changes_state, &report).map_err(|()| {
                RollbackError::StoreFormat {
                    cur: cur.version.clone(),
                    prev: prev.def.version.clone(),
                }
            })?;
        let restore_root = ctl.restore_root();
        let mut points = Vec::new();
        for l in &links {
            if !restore_data {
                points.push((l.id.clone(), None));
                continue;
            }
            let p = point_for(&restore_root, &l.id, name, &prev);
            if p.is_none() && prev.changes_state {
                return Err(RollbackError::NoPoint {
                    cur: cur.version.clone(),
                    link: l.id.clone(),
                    prev: prev.def.version.clone(),
                });
            }
            points.push((l.id.clone(), p.map(|p| p.id)));
        }
        let mut asks = Asks::default();
        let of = Owner::Package(name.to_owned());
        // also with `accept`: the answer is for asks that are known
        if !links.is_empty() {
            asks.each(&of, ctl.marks_back(&cur, &prev.def).await);
        }
        let all_have_points = points.iter().all(|(_, p)| p.is_some());
        let leave = asks
            .answer_rollback(of, by, all_have_points)
            .map_err(|asks| RollbackError::Asks {
                name: name.to_owned(),
                prev: prev.def.version.clone(),
                asks: asks.words().join("; "),
            })?;
        report.result = UpdateResult::RolledBack;
        report.reason = if restore_data {
            format!("{reason}; the links' data is restored from before the update")
        } else {
            format!("{reason}; the links keep the data they have")
        };
        report.at = now_s();
        let mut back = prev.def.clone();
        back.last_update = Some(report);
        // Written before anything changes: a broker that ends from here on
        // finishes the rollback at its next start, before any link runs.
        let pending = PendingRollback {
            name: name.to_owned(),
            from: cur.version.clone(),
            to: back.clone(),
            points,
            changes_state: prev.changes_state,
            sub: sub.to_owned(),
            reason: reason.to_owned(),
            keep_data: !restore_data,
            unasked: leave.is_unasked(),
        };
        leave.check(&Owner::Package(pending.name.clone()));
        ctl.write_rollback(&pending)?;
        for l in &links {
            if let Err(e) = self.stop_link(&l.id, sub).await {
                debug!(link = %l.id, "stop for rollback: {e}");
            }
        }
        let done = {
            let c = ctl.clone();
            tokio::task::spawn_blocking(move || c.finish_rollback(&pending))
                .await
                .map_err(RollbackError::Join)
                .and_then(|r| r)
        };
        let done = match done {
            Ok(d) => d,
            Err(e) => {
                // still on the new version: its links start again
                ctl.clear_rollback(name);
                for l in &links {
                    let _ = self.resume_link(&l.id, sub).await;
                }
                return Err(e);
            }
        };
        let mut problems = done.problems;
        for l in links.iter().filter(|l| !done.held.contains(&l.id)) {
            if let Err(e) = self.resume_link(&l.id, sub).await {
                problems.push(format!("{}: not started ({})", l.id, e.message));
            }
        }
        let mut detail = format!("{} → {}: {reason}", cur.version, back.version);
        if !done.restored.is_empty() {
            detail.push_str(&format!("; data restored: {}", done.restored.join(", ")));
        }
        if !restore_data {
            detail.push_str("; the links keep their data");
        }
        if !problems.is_empty() {
            detail.push_str(&format!("; {}", problems.join("; ")));
        }
        ctl.record(
            sub,
            AuditOp::UpdateRollback,
            name,
            if problems.is_empty() {
                Status::Ok
            } else {
                Status::InternalError
            },
            &detail,
        );
        if let Err(e) = super::declare_package(&self.ctx, ctl, &back).await {
            debug!(package = name, "values after rollback: {e}");
        }
        Ok(format!("package {name} {detail}"))
    }

    /// `sys/packages/<name>/~act/update {version?, accept, restore_point,
    /// auto_rollback_s}`: the repository's version, by the same path as
    /// `install_repo` (SHA-256 of the index).
    pub(super) async fn update_action(
        &self,
        name: &str,
        a: UpdatePackage,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        let def = self.package(name)?;
        let opts = a.opts;
        let _busy = self.ctl.busy()?;
        self.ctl.not_updating(name)?;
        let wanted = a.version.as_deref();
        let check = || -> Result<String, NoUpdate> {
            let e =
                index_entry(&self.ctl, name).ok_or_else(|| NoUpdate::NotListed(name.to_owned()))?;
            // an index names one version of a package
            if let Some(v) = wanted.filter(|v| *v != e.version) {
                return Err(NoUpdate::Has {
                    name: name.to_owned(),
                    has: e.version,
                    wanted: v.to_owned(),
                });
            }
            if e.version == def.version {
                return Err(NoUpdate::Installed {
                    name: name.to_owned(),
                    version: def.version.clone(),
                });
            }
            if wanted.is_none() && !newer(&e.version, &def.version) {
                return Err(NoUpdate::NotNewer {
                    name: name.to_owned(),
                    installed: def.version.clone(),
                    has: e.version,
                });
            }
            links_of(&self.ctl, name)
                .first()
                .map(|l| l.id.clone())
                .ok_or_else(|| NoUpdate::NoLink(name.to_owned()))
        };
        let r = match check() {
            Ok(link) => self.install_from_repo(&link, name, sub, opts).await,
            Err(e) => Err(e.into()),
        };
        Ok(Some(outcome(r)))
    }

    /// `sys/packages/<name>/~act/rollback {to?}`. While the update is being
    /// checked it stops the check, which then rolls back.
    pub(super) async fn rollback_action(
        &self,
        name: &str,
        a: RollbackPackage,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        let def = self.package(name)?;
        let restore_data = a.restore_data;
        let _busy = self.ctl.busy()?;
        let prev = match def.previous.as_deref() {
            Some(p) => p,
            None => {
                return Ok(Some(outcome(Err::<String, _>(RollbackError::NoPrevious(
                    name.to_owned(),
                )))))
            }
        };
        if let Some(to) = a.to.as_deref().filter(|v| *v != prev.def.version) {
            return Ok(Some(outcome(Err::<String, _>(RollbackError::KeptIs {
                name: name.to_owned(),
                kept: prev.def.version.clone(),
                to: to.to_owned(),
            }))));
        }
        if self.ctl.request_update_stop(name, sub) {
            return Ok(Some(outcome(Ok::<_, RollbackError>(format!(
                "the update of {name} to {} stops and rolls back to {}: \
                 sys/packages/{name}/last_update",
                def.version, prev.def.version
            )))));
        }
        // no check runs: this rollback is the one operation on the package
        let _claim = self.ctl.claim_package(name)?;
        // the report of the update that is undone, when it is the last one
        let report = def
            .last_update
            .clone()
            .filter(|r| r.from == prev.def.version && r.to == def.version)
            .unwrap_or_else(|| UpdateReport {
                from: prev.def.version.clone(),
                to: def.version.clone(),
                links: links_of(&self.ctl, name)
                    .into_iter()
                    .map(|l| l.id)
                    .collect(),
                changes_state: prev.changes_state,
                ..UpdateReport::default()
            });
        let r = self
            .roll_back(
                name,
                sub,
                &format!("rolled back by {sub}"),
                report,
                restore_data,
                RollbackBy::Person { accept: a.accept },
            )
            .await;
        Ok(Some(outcome(r)))
    }
}

/// Reports left `checking` by a broker that ended during the check: closed
/// as `failed` (the new version stays; a rollback is still there).
fn close_stale(ctl: &Control) {
    for mut p in ctl.registry().packages.into_values() {
        let Some(r) = p.last_update.as_mut() else {
            continue;
        };
        if r.result != UpdateResult::Checking || ctl.is_updating(&p.name) {
            continue;
        }
        r.result = UpdateResult::Failed;
        r.reason =
            "the broker stopped while the links were being checked; the new version stays".into();
        ctl.record(
            "broker",
            AuditOp::PackageUpdate,
            &p.name,
            Status::InternalError,
            &format!("{} → {}: {}", r.from, r.to, r.reason),
        );
        if let Err(e) = ctl.apply(Op::PutPackage(p.clone())).map_err(rejected) {
            warn!(package = %p.name, "last_update: {e}");
        }
    }
}

/// Previous versions past `keep_until` lose their directory and their
/// place in the registry.
fn expire_previous(ctl: &Control, now: u64) {
    let root = ctl.packages_root();
    for mut p in ctl.registry().packages.into_values() {
        let Some(prev) = p.previous.as_deref() else {
            continue;
        };
        if prev.keep_until >= now || ctl.is_updating(&p.name) {
            continue;
        }
        if prev.def.version != p.version {
            let dir = packages::dir(&root, &prev.def);
            if let Err(e) = std::fs::remove_dir_all(&dir) {
                debug!("{}: {e}", dir.display());
            }
        }
        p.previous = None;
        if let Err(e) = ctl.apply(Op::PutPackage(p.clone())).map_err(rejected) {
            warn!(package = %p.name, "previous: {e}");
        }
    }
}

/// [`expire_previous`], and restore points older than
/// `packages.keep_previous_days` go.
async fn expire(ctl: &Arc<Control>, ctx: &LinkCtx) {
    let now = now_s();
    let c = ctl.clone();
    if let Err(e) = tokio::task::spawn_blocking(move || expire_previous(&c, now)).await {
        debug!("previous versions: {e}");
    }
    let (restore_root, keep_s) = (ctl.restore_root(), ctl.keep_previous_s());
    let pruned = tokio::task::spawn_blocking(move || restore::prune(&restore_root, now, keep_s))
        .await
        .unwrap_or_default();
    for link in pruned {
        if ctl.registry().links.contains_key(&link) {
            publish_restore_points(ctx, ctl, &link).await;
        }
    }
}

/// Start again, on this router, the checks that stepped aside for its
/// rebuild; each has the time it had left, at least [`RESUME_MIN`].
pub(super) async fn resume(ctl: Arc<Control>, ctx: LinkCtx, embedded: super::Running) {
    loop {
        if ctx.is_closed() {
            return;
        }
        // `closing` falls when the new router is up ([`Control::reopen`])
        if !ctl.closing.load(std::sync::atomic::Ordering::SeqCst) {
            let paused =
                std::mem::take(&mut *ctl.paused_checks.lock().unwrap_or_else(|p| p.into_inner()));
            for mut plan in paused {
                plan.left = plan.left.max(RESUME_MIN);
                let worker = Admin {
                    ctx: ctx.clone(),
                    ctl: ctl.clone(),
                    embedded: embedded.clone(),
                    _broker: None,
                };
                tokio::spawn(async move { worker.check_update(plan).await });
            }
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

/// For as long as the router runs: closes stale reports once, then keeps
/// previous versions and restore points for `packages.keep_previous_days`
/// and shows what the registry holds (a check that ended after its router
/// was rebuilt wrote the registry, not this tree).
pub(super) async fn keep(ctl: Arc<Control>, ctx: LinkCtx) {
    close_stale(&ctl);
    let mut shown = None;
    loop {
        if ctx.is_closed() {
            return;
        }
        expire(&ctl, &ctx).await;
        let packages = ctl.registry().packages;
        if shown.as_ref() != Some(&packages) {
            publish_all(&ctx, &ctl).await;
            shown = Some(packages);
        }
        tokio::time::sleep(KEEP_TICK).await;
    }
}

/// `sys/packages/<name> ▸ …`: the package first, whatever the arguments are.
pub(super) mod package_actions {
    use super::super::*;

    pub(crate) async fn invoke(
        admin: &Admin,
        path: &str,
        name: &str,
        action: &str,
        args: Value,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        match action {
            // a package's actions: the package first, whatever the arguments are
            _ if admin.package(name).is_err() => Err(LinkError::not_found(name.to_owned())),
            "remove" => {
                <()>::decode(args)?;
                match admin.ctl.claim_package(name) {
                    Ok(_claim) => admin.remove_package(name, sub).await,
                    Err(e) => Err(e),
                }
            }
            // the package must exist before its arguments are read
            "update" => {
                admin.package(name)?;
                admin
                    .update_action(name, updates::UpdatePackage::decode(args)?, sub)
                    .await
            }
            "rollback" => {
                admin.package(name)?;
                admin
                    .rollback_action(name, updates::RollbackPackage::decode(args)?, sub)
                    .await
            }
            _ => Err(LinkError::not_supported(format!("{path}/~act/{action}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(version: &str) -> PackageDef {
        PackageDef {
            name: "pkg".into(),
            version: version.into(),
            kind: PackageKind::Process,
            entry: "bin/run".into(),
            args: Vec::new(),
            sha256: "00".into(),
            source: "zip".into(),
            description: String::new(),
            installed: 1,
            requester: Vec::new(),
            state: 1,
            previous: None,
            last_update: None,
            host: None,
            official: false,
        }
    }

    /// `pkg` 1.1.0 over a kept 1.0.0 (both directories on disk), its report
    /// still `checking`.
    fn updated(ctl: &Control, keep_until: u64) -> PackageDef {
        let old = package("1.0.0");
        let mut new = package("1.1.0");
        new.previous = Some(Box::new(PreviousDef {
            def: old.bare(),
            keep_until,
            replaced: 100,
            changes_state: false,
            points: Vec::new(),
        }));
        new.last_update = Some(UpdateReport {
            from: "1.0.0".into(),
            to: "1.1.0".into(),
            at: 100,
            result: UpdateResult::Checking,
            links: vec!["l1".into()],
            ..UpdateReport::default()
        });
        for d in [&old, &new] {
            std::fs::create_dir_all(packages::dir(&ctl.packages_root(), d)).unwrap();
        }
        ctl.apply(Op::PutPackage(new.clone())).unwrap();
        new
    }

    /// A broker that ended during a health check: the next start closes the
    /// report; one whose check still runs is left alone.
    #[test]
    fn a_report_left_checking_is_closed_at_the_next_start() {
        let ctl = super::super::tests::control("upd-stale", false, |_| {});
        updated(&ctl, u64::MAX);
        ctl.updating
            .lock()
            .unwrap()
            .insert("pkg".to_owned(), Phase::Checking { stop: None });
        close_stale(&ctl);
        let r = ctl.registry().packages["pkg"].last_update.clone().unwrap();
        assert_eq!(r.result, UpdateResult::Checking, "its check runs");
        assert!(ctl.package_updating("pkg") && ctl.not_updating("pkg").is_err());
        assert_eq!(
            ctl.not_updating("pkg").unwrap_err().status,
            Status::Busy,
            "a refusal is an error (docs/links.md §1)"
        );

        ctl.updating.lock().unwrap().clear();
        close_stale(&ctl);
        let p = ctl.registry().packages["pkg"].clone();
        let r = p.last_update.unwrap();
        assert_eq!(r.result, UpdateResult::Failed);
        assert!(r.reason.contains("the broker stopped"), "{}", r.reason);
        // the new version stays, with its way back
        assert_eq!(p.version, "1.1.0");
        assert_eq!(p.previous.unwrap().def.version, "1.0.0");
        assert!(ctl
            .audit_tail(10)
            .iter()
            .any(|a| a.op.name() == "package_update" && a.key == "pkg"));
    }

    /// The previous version goes after `keep_until`, never during a check.
    #[test]
    fn the_previous_version_is_kept_until_keep_until() {
        let ctl = super::super::tests::control("upd-expire", false, |_| {});
        let p = updated(&ctl, 1_000);
        let root = ctl.packages_root();
        let old_dir = root.join("pkg/1.0.0");
        expire_previous(&ctl, 1_000);
        assert!(old_dir.is_dir() && ctl.registry().packages["pkg"].previous.is_some());
        ctl.updating
            .lock()
            .unwrap()
            .insert("pkg".to_owned(), Phase::Working);
        expire_previous(&ctl, 1_001);
        assert!(old_dir.is_dir(), "kept while the update is being checked");
        ctl.updating.lock().unwrap().clear();
        expire_previous(&ctl, 1_001);
        assert!(!old_dir.exists() && root.join("pkg/1.1.0").is_dir());
        let now = ctl.registry().packages["pkg"].clone();
        assert!(now.previous.is_none());
        assert_eq!((now.version, now.last_update), (p.version, p.last_update));
        // 7 days by default, within 1 to 365
        assert_eq!(ctl.keep_previous_s(), 7 * 86_400);
    }

    fn link(ctl: &Control, id: &str) {
        ctl.apply(Op::Install(LinkDef {
            id: id.into(),
            driver: "pkg:pkg".into(),
            mode: crate::registry::Mode::Embedded,
            params: Vec::new(),
            token_hash: String::new(),
            rev: 1,
            origin: Origin::Runtime,
            created: 1,
            display: None,
            granted: None,
            log_level: None,
            grants: Vec::new(),
            host: None,
        }))
        .unwrap();
    }

    /// Review of PR 72, item 1: the restore points of an update are taken
    /// while its links still run, which takes time, so a point is later
    /// than any time read before it. A rollback applies the points the
    /// update names, whatever their second.
    #[test]
    fn a_rollback_finds_the_points_of_its_update_across_a_second() {
        let d = std::env::temp_dir().join(format!("wyrm-upd-points-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mk = |link: &str, version: &str, at: u64| {
            restore::make(&d, link, "pkg", version, None, at, |path| {
                std::fs::write(path, b"x")?;
                Ok::<_, std::io::Error>((1, 0))
            })
            .unwrap()
        };
        // an older point of the same version, then the update's own, taken
        // 2 s and 40 s after the update began (a slow link)
        let old = mk("l1", "1.0.0", 900);
        let a = mk("l1", "1.0.0", 1_002);
        let b = mk("l2", "1.0.0", 1_040);
        let mut prev = PreviousDef {
            def: package("1.0.0"),
            keep_until: u64::MAX,
            // what the first build stored: the time before the points
            replaced: 1_000,
            changes_state: true,
            points: vec![("l1".into(), a.id.clone()), ("l2".into(), b.id.clone())],
        };
        assert_eq!(point_for(&d, "l1", "pkg", &prev).unwrap().id, a.id);
        assert_eq!(point_for(&d, "l2", "pkg", &prev).unwrap().id, b.id);
        // a link the update took no point of gets none (never an older one)
        mk("l3", "1.0.0", 500);
        assert!(point_for(&d, "l3", "pkg", &prev).is_none());
        // a named point that is gone is not replaced by another
        std::fs::remove_file(d.join(format!("l1/{}.wyrm-link", a.id))).unwrap();
        assert!(point_for(&d, "l1", "pkg", &prev).is_none());
        // a record of the first build (no names): the newest at or before
        // `replaced`, as it was
        prev.points.clear();
        assert_eq!(point_for(&d, "l1", "pkg", &prev).unwrap().id, old.id);
        assert!(point_for(&d, "l2", "pkg", &prev).is_none());
    }

    /// Review of PR 72, item 2: one operation on a package or a link at a
    /// time, from its first step; a claim goes with its holder.
    #[test]
    fn one_operation_on_a_package_or_a_link_at_a_time() {
        let ctl = super::super::tests::control("upd-claims", false, |_| {});
        updated(&ctl, u64::MAX);
        link(&ctl, "l1");
        let claim = ctl.claim_package("pkg").unwrap();
        // a second update, an install, a rollback, a removal
        let e = ctl.claim_package("pkg").err().unwrap();
        assert_eq!(e.status, Status::Busy);
        assert!(e.message.contains("try again"), "{}", e.message);
        assert!(ctl.not_updating("pkg").is_err());
        // its links are not stopped, started, removed or backed up
        assert_eq!(ctl.link_busy("l1").unwrap().status, Status::Busy);
        // rollback stops only a check, not the first steps of an update
        assert!(!ctl.request_update_stop("pkg", "user:a"));
        claim.checking();
        assert!(ctl.request_update_stop("pkg", "user:a"));
        assert_eq!(ctl.update_stop_requested("pkg").as_deref(), Some("user:a"));
        // another package is free
        drop(ctl.claim_package("other").unwrap());
        // a restore that replaces the broker's state waits for it
        assert_eq!(ctl.replacing(true).unwrap_err().status, Status::Busy);
        drop(claim);
        assert!(ctl.not_updating("pkg").is_ok() && ctl.link_busy("l1").is_none());

        // a restore of a link
        let l = ctl.claim_link("l1").unwrap();
        assert_eq!(ctl.claim_link("l1").err().unwrap().status, Status::Busy);
        assert_eq!(ctl.link_busy("l1").unwrap().status, Status::Busy);
        drop(l);
        assert!(ctl.link_busy("l1").is_none());

        // while a replace is staged nothing is taken
        ctl.replacing(true).unwrap();
        assert_eq!(ctl.replacing(true).unwrap_err().status, Status::Busy);
        assert_eq!(ctl.claim_package("pkg").err().unwrap().status, Status::Busy);
        assert_eq!(ctl.claim_link("l1").err().unwrap().status, Status::Busy);
        assert!(!ctl.any_claim(), "a refused claim leaves nothing");
        ctl.replacing(false).unwrap();
        drop(ctl.claim_package("pkg").unwrap());
    }

    /// Review of PR 72, item 4: a rollback is recorded before it changes
    /// anything, and a broker that ended in the middle finishes it at its
    /// next start, from whichever step it reached.
    #[test]
    fn an_interrupted_rollback_is_finished_at_the_next_start() {
        let ctl = super::super::tests::control("upd-pending", false, |_| {});
        let new = updated(&ctl, u64::MAX);
        link(&ctl, "l1");
        let data = ctl.cfg.data_dir.join("links/l1/data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("store"), b"format-1").unwrap();
        let point = ctl.restore_point_now("l1", "pkg", "1.0.0", None).unwrap();
        let mut back = new.previous.clone().unwrap().def;
        back.last_update = Some(UpdateReport {
            from: "1.0.0".into(),
            to: "1.1.0".into(),
            result: UpdateResult::RolledBack,
            reason: "test".into(),
            ..UpdateReport::default()
        });
        let pending = |point: &str| PendingRollback {
            name: "pkg".into(),
            from: "1.1.0".into(),
            to: back.clone(),
            points: vec![("l1".into(), Some(point.to_owned()))],
            changes_state: true,
            sub: "user:a".into(),
            reason: "test".into(),
            keep_data: false,
            unasked: false,
        };
        let rollbacks = |ctl: &Control| {
            ctl.audit_tail(20)
                .into_iter()
                .filter(|a| a.op.name() == "update_rollback")
                .collect::<Vec<_>>()
        };

        // 1. ended right after the record: nothing was changed yet
        std::fs::write(data.join("store"), b"format-2").unwrap();
        ctl.write_rollback(&pending(&point.id)).unwrap();
        ctl.complete_rollbacks();
        let p = ctl.registry().packages["pkg"].clone();
        assert_eq!(p.version, "1.0.0");
        assert!(p.previous.is_none());
        assert_eq!(p.last_update.unwrap().result, UpdateResult::RolledBack);
        assert_eq!(std::fs::read(data.join("store")).unwrap(), b"format-1");
        assert!(!ctl.packages_root().join("pkg/1.1.0").exists());
        assert!(ctl.pending_rollbacks().is_empty() && !ctl.rollback_dir().exists());
        let audit = rollbacks(&ctl);
        assert_eq!(audit.len(), 1);
        assert!(audit[0].detail.contains("finished at the start"));
        assert!(audit[0].detail.contains(&point.id), "{}", audit[0].detail);
        // nothing is left to do: a second start changes nothing
        ctl.complete_rollbacks();
        assert_eq!(rollbacks(&ctl).len(), 1);

        // 2. ended between the registry and the data: the registry names
        // the old version already, the data is still the new format's
        std::fs::write(data.join("store"), b"format-2").unwrap();
        ctl.write_rollback(&pending(&point.id)).unwrap();
        ctl.complete_rollbacks();
        assert_eq!(std::fs::read(data.join("store")).unwrap(), b"format-1");
        assert!(ctl.link_hold("l1").is_none());

        // 3. the data does not come back and the format changed: the link
        // is held, never started on data it cannot read, and it is said
        std::fs::write(data.join("store"), b"format-2").unwrap();
        ctl.write_rollback(&pending("19700101T000000Z")).unwrap();
        ctl.complete_rollbacks();
        let why = ctl.link_hold("l1").expect("held");
        assert!(
            why.contains("did not restore") && why.contains("force"),
            "{why}"
        );
        assert_eq!(std::fs::read(data.join("store")).unwrap(), b"format-2");
        let p = ctl.registry().packages["pkg"].clone();
        let reason = p.last_update.unwrap().reason;
        assert!(reason.contains("l1") && reason.contains("held"), "{reason}");
        let last = rollbacks(&ctl).pop().unwrap();
        assert_eq!(last.status, Status::InternalError.code());
        // without a change of the format the data stays and the link runs
        let mut soft = pending("19700101T000000Z");
        soft.changes_state = false;
        assert!(ctl.release_hold("l1") && ctl.link_hold("l1").is_none());
        ctl.write_rollback(&soft).unwrap();
        ctl.complete_rollbacks();
        assert!(ctl.link_hold("l1").is_none());
        // but not when the kept version may take what is in it for an address
        let mut unasked = pending("19700101T000000Z");
        (unasked.changes_state, unasked.unasked) = (false, true);
        ctl.write_rollback(&unasked).unwrap();
        ctl.complete_rollbacks();
        let why = ctl.link_hold("l1").expect("held");
        assert!(why.contains("may send to addresses"), "{why}");
        assert!(ctl.release_hold("l1"));
        // the links keep their data (`restore_data: false`): nothing is
        // applied and nothing is a problem
        std::fs::write(data.join("store"), b"kept").unwrap();
        let mut keep = pending(&point.id);
        keep.changes_state = false;
        keep.keep_data = true;
        ctl.write_rollback(&keep).unwrap();
        ctl.complete_rollbacks();
        assert_eq!(std::fs::read(data.join("store")).unwrap(), b"kept");
        assert_eq!(rollbacks(&ctl).pop().unwrap().status, Status::Ok.code());
        // a restore of the data lifts a hold
        ctl.hold_link("l1", "held");
        ctl.write_rollback(&pending(&point.id)).unwrap();
        ctl.complete_rollbacks();
        assert!(ctl.link_hold("l1").is_none());

        // a record of a package that moved on is dropped, nothing changes
        let mut other = package("2.0.0");
        other.last_update = None;
        ctl.apply(Op::PutPackage(other)).unwrap();
        ctl.write_rollback(&pending(&point.id)).unwrap();
        ctl.complete_rollbacks();
        assert_eq!(ctl.registry().packages["pkg"].version, "2.0.0");
        assert!(ctl.pending_rollbacks().is_empty());
        // the same, told by its type; the record goes each time
        ctl.write_rollback(&pending(&point.id)).unwrap();
        assert!(matches!(
            ctl.finish_rollback(&pending(&point.id)),
            Err(RollbackError::Moved { at, from, .. }) if at == "2.0.0" && from == "1.1.0"
        ));
        assert!(ctl.pending_rollbacks().is_empty());
        let mut gone = pending(&point.id);
        gone.name = "other".into();
        assert!(matches!(
            ctl.finish_rollback(&gone),
            Err(RollbackError::NoPackage(n)) if n == "other"
        ));
        // a restore point that is not there, and an id that is none
        assert!(matches!(
            ctl.restore_point_apply("l1", "19700101T000000Z"),
            Err(PointApplyError::Point(restore::PointError::NotFound { .. }))
        ));
        assert!(matches!(
            ctl.restore_point_apply("l1", "../x"),
            Err(PointApplyError::Point(restore::PointError::Id(_)))
        ));
    }

    /// Every text of this file's errors, byte for byte as before they had a
    /// type: the `message` of an install, update or rollback result,
    /// `last_update.reason`, a link's hold and the audit detail.
    #[test]
    fn errors_read_as_before() {
        use std::error::Error as _;
        let said = |e: &dyn std::error::Error, text: &str| assert_eq!(e.to_string(), text);
        let io = || std::io::Error::other("no");
        let file = || FileError::new(std::path::Path::new("/d/x"), io());
        let refused = || LinkError::new(Status::Busy, "said");
        let state = || wyrm_state::StateError::Rejected("r".into());
        let (s, v) = (
            |t: &str| t.to_owned(),
            |t: &[&str]| -> Vec<String> { t.iter().map(|x| (*x).to_owned()).collect() },
        );

        let point = || TakePointError::Point {
            link: s("plc"),
            source: restore::MakeError::Point(restore::PointError::Id(s(".."))),
        };
        said(&point(), "restore point of plc: restore point \"..\"");
        assert!(point().source().is_some());

        said(&PointApplyError::None, "no restore point");
        said(
            &PointApplyError::Point(restore::PointError::NotFound {
                id: s("p1"),
                link: s("plc"),
            }),
            "restore point p1 of plc: not found",
        );
        said(
            &PointApplyError::Restore(RestoreError::NoListener),
            "process links need a tls/ listener on the broker",
        );

        said(&RightsError::Grant(refused()), "Busy: said");
        said(&RightsError::Params(refused()), "Busy: said");
        said(&RightsError::Registry(state()), "operation rejected: r");

        said(
            &UpdateError::NeedsRestorePoint {
                name: s("pkg"),
                version: s("2.0.0"),
                reads: vec![2, 3],
                old: s("1.0.0"),
                wrote: 1,
            },
            "pkg 2.0.0 changes the store format (it reads state [2, 3], pkg 1.0.0 wrote state \
             1): a rollback needs a restore point. Nothing is installed: update with \
             restore_point: true",
        );
        said(
            &UpdateError::Asks {
                name: s("pkg"),
                version: s("2.0.0"),
                asks: v(&["network a:1", "write on wy/{site}/downstream/x"]),
            },
            "pkg 2.0.0 asks for more than its links have: network a:1; write on \
             wy/{site}/downstream/x. Nothing is installed: read them, then update again with \
             Accept Requested Rights",
        );
        said(
            &UpdateError::OnDisk {
                name: s("pkg"),
                version: s("2.0.0"),
            },
            "pkg 2.0.0 is on disk with other content",
        );
        said(&UpdateError::Left(file()), "/d/x: no");
        said(
            &UpdateError::Point(point()),
            "restore point of plc: restore point \"..\"",
        );
        said(&UpdateError::Component(ComponentError::Store(io())), "no");
        said(&UpdateError::Registry(state()), "operation rejected: r");

        use RollbackError as R;
        said(&R::NoPackage(s("pkg")), "no package pkg");
        said(&R::NoPrevious(s("pkg")), "pkg: no previous version is kept");
        said(
            &R::KeptIs {
                name: s("pkg"),
                kept: s("1.0.0"),
                to: s("0.9.0"),
            },
            "pkg: the kept version is 1.0.0, not 0.9.0",
        );
        said(
            &R::KeptGone {
                name: s("pkg"),
                version: s("1.0.0"),
            },
            "pkg 1.0.0: its kept directory is gone",
        );
        said(
            &R::StoreFormat {
                cur: s("2.0.0"),
                prev: s("1.0.0"),
            },
            "the update to 2.0.0 changed the store format: 1.0.0 cannot read the data the \
             links have now. Roll back with restore_data: true (what was configured since the \
             update is lost), or keep 2.0.0",
        );
        said(
            &R::NoPoint {
                cur: s("2.0.0"),
                link: s("plc"),
                prev: s("1.0.0"),
            },
            "the update to 2.0.0 changed the store format and link plc has no restore point \
             of 1.0.0: 1.0.0 could not read its data. Nothing is rolled back",
        );
        said(&R::Record(file()), "/d/x: no");
        said(&R::Component(ComponentError::Read(file())), "/d/x: no");
        said(&R::Registry(state()), "operation rejected: r");
        said(
            &R::Moved {
                name: s("pkg"),
                at: s("3.0.0"),
                from: s("2.0.0"),
            },
            "pkg is at 3.0.0 now, not at 2.0.0",
        );

        said(
            &NoUpdate::NotListed(s("pkg")),
            "pkg is not in the repository: update it with Install Link ▸ from ZIP, URL or Git \
             and a package of the same name",
        );
        said(
            &NoUpdate::Has {
                name: s("pkg"),
                has: s("2.0.0"),
                wanted: s("2.1.0"),
            },
            "the repository has pkg 2.0.0, not 2.1.0",
        );
        said(
            &NoUpdate::Installed {
                name: s("pkg"),
                version: s("2.0.0"),
            },
            "pkg 2.0.0 is installed already",
        );
        said(
            &NoUpdate::NotNewer {
                name: s("pkg"),
                installed: s("2.0.0"),
                has: s("1.0.0"),
            },
            "pkg 2.0.0 is installed and the repository has 1.0.0: name that version to \
             install it all the same",
        );
        said(
            &NoUpdate::NoLink(s("pkg")),
            "no link runs pkg: install one with Install Link ▸ from Repository",
        );
    }

    /// Review of PR 72: a rollback by hand, days after an update that ended
    /// well, does not replace what was configured since; the data goes back
    /// when it must (the store format changed) or is suspect, or when asked.
    #[test]
    fn a_rollback_restores_data_only_when_it_must_or_is_asked() {
        let report = |result: UpdateResult, gone: u32| UpdateReport {
            result,
            gone,
            ..UpdateReport::default()
        };
        let good = report(UpdateResult::Ok, 0);
        assert_eq!(restores_data(None, false, &good), Ok(false));
        assert_eq!(restores_data(Some(true), false, &good), Ok(true));
        assert_eq!(restores_data(Some(false), false, &good), Ok(false));
        // the store format changed: always, and `false` is refused
        assert_eq!(restores_data(None, true, &good), Ok(true));
        assert_eq!(restores_data(Some(true), true, &good), Ok(true));
        assert_eq!(restores_data(Some(false), true, &good), Err(()));
        // the update lost nodes, failed, or is still being checked
        for bad in [
            report(UpdateResult::Ok, 3),
            report(UpdateResult::Failed, 0),
            report(UpdateResult::Checking, 0),
        ] {
            assert_eq!(restores_data(None, false, &bad), Ok(true), "{bad:?}");
            assert_eq!(restores_data(Some(false), false, &bad), Ok(false));
        }
        // a rollback of an update this broker has no report of
        assert_eq!(
            restores_data(None, false, &UpdateReport::default()),
            Ok(true)
        );
    }

    /// What the new version asks for and a link lacks.
    #[test]
    fn rights_a_link_lacks() {
        let link = |grants: Vec<LinkGrant>, net: &str| LinkDef {
            id: "l1".into(),
            driver: "pkg:pkg".into(),
            mode: crate::registry::Mode::Embedded,
            params: encode_params(&map(vec![("net", Value::Str(net.into()))])).unwrap(),
            token_hash: String::new(),
            rev: 1,
            origin: Origin::Runtime,
            created: 1,
            display: None,
            granted: None,
            log_level: None,
            grants,
            host: None,
        };
        let (read, write) = (Perm::Read, Perm::Write);
        let g = LinkGrant::new;
        let mut new = package("1.1.0");
        new.requester = vec![
            g("wy/{site}/downstream/a", read),
            g("wy/{site}/downstream/b", write),
        ];
        let caps = Capabilities {
            net: vec!["10.0.0.1:502".into(), "10.0.0.2:502".into()],
            ..Capabilities::default()
        };
        // a higher level covers a lower one; a lower one does not
        let l = link(
            vec![
                g("wy/{site}/downstream/a", write),
                g("wy/{site}/downstream/b", read),
            ],
            "10.0.0.1:502, 10.9.9.9:1",
        );
        let (grants, net) = missing_rights(&l, &new, Some(&caps));
        assert_eq!(grants, [g("wy/{site}/downstream/b", write)]);
        assert_eq!(net, ["10.0.0.2:502"]);
        // nothing asked beyond what the link has
        let l = link(new.requester.clone(), "10.0.0.2:502,10.0.0.1:502");
        assert_eq!(missing_rights(&l, &new, Some(&caps)), (vec![], vec![]));
        assert_eq!(missing_rights(&l, &new, None).1, Vec::<String>::new());
    }

    #[test]
    fn more_serial_ports_are_asked_for_again() {
        let caps = |n: u32| Capabilities {
            serial: Some(n),
            ..Capabilities::default()
        };
        assert_eq!(more_ports(&caps(1), 0).as_deref(), Some("1 serial port"));
        assert_eq!(more_ports(&caps(2), 1).as_deref(), Some("2 serial ports"));
        assert_eq!(more_ports(&caps(1), 1), None);
        assert_eq!(more_ports(&caps(1), 2), None);
        assert_eq!(more_ports(&Capabilities::default(), 0), None);
    }

    #[test]
    fn newer_versions() {
        for (latest, installed, want) in [
            ("1.0.1", "1.0.0", true),
            ("1.10.0", "1.9.2", true),
            ("2.0", "1.9.9", true),
            ("1.0.0", "1.0.0", false),
            ("1.0.0", "1.0.1", false),
            ("1.9.2", "1.10.0", false),
            ("1.0.0", "1.0.0-rc1", true),
            ("1.0.0-rc2", "1.0.0-rc1", true),
            ("1.0.0-rc1", "1.0.0", false),
            ("1.0.0+b2", "1.0.0+b1", false),
            // not dotted numbers: another version is the one to offer
            ("0+abc", "0+abd", false),
            ("release-b", "release-a", true),
        ] {
            assert_eq!(newer(latest, installed), want, "{latest} over {installed}");
        }
    }

    #[test]
    fn options() {
        let args = |pairs: Vec<(&str, Value)>| map(pairs);
        assert_eq!(
            UpdateOpts::decode(args(vec![])).unwrap(),
            UpdateOpts {
                restore_point: true,
                auto_rollback_s: 120,
                accept: false
            }
        );
        let o = UpdateOpts::decode(args(vec![
            ("restore_point", Value::Bool(false)),
            ("auto_rollback_s", Value::UInt(0)),
        ]))
        .unwrap();
        assert_eq!((o.restore_point, o.auto_rollback_s), (false, 0));
        for bad in [
            ("auto_rollback_s", Value::UInt(601)),
            ("auto_rollback_s", Value::Float(1.5)),
            ("auto_rollback_s", Value::Str("soon".into())),
            ("restore_point", Value::Str("yes".into())),
        ] {
            let e: LinkError = UpdateOpts::decode(args(vec![bad.clone()]))
                .unwrap_err()
                .into();
            assert!(e.status.code() >= 0x20, "{bad:?}: a refusal is an error");
            assert!(e.message.contains(bad.0), "{}", e.message);
        }
    }

    fn set(keys: &[&str]) -> BTreeSet<String> {
        keys.iter().map(|k| (*k).to_owned()).collect()
    }

    #[test]
    fn kept_new_and_gone() {
        let links = vec![
            LinkBefore {
                id: "a".into(),
                keys: Some(set(&["c1", "c1/p1", "c1/p2"])),
            },
            LinkBefore {
                id: "b".into(),
                keys: Some(set(&["x"])),
            },
            LinkBefore {
                id: "c".into(),
                keys: None,
            },
        ];
        // all back, one key more
        let h = compare(
            &links,
            &[
                Some(set(&["c1", "c1/p1", "c1/p2", "c1/p3"])),
                Some(set(&["x"])),
                Some(set(&[])),
            ],
        );
        assert!(h.good());
        assert_eq!(
            (h.kept, h.new.clone(), h.gone.len()),
            (4, vec!["a/c1/p3".to_owned()], 0)
        );
        // a key not declared again, and a link that does not answer
        let h = compare(&links, &[Some(set(&["c1", "c1/p1"])), None, None]);
        assert!(!h.good());
        assert_eq!(h.down, ["b", "c"]);
        assert_eq!(h.gone, ["a/c1/p2", "b/x"]);
        assert_eq!(h.kept, 2);
        let why = h.why(120);
        assert!(why.contains("b, c did not come back within 120 s"), "{why}");
        assert!(
            why.contains("a did not declare 1 of its nodes again"),
            "{why}"
        );
        let mut r = UpdateReport::default();
        h.fill(&mut r);
        assert_eq!((r.kept, r.new, r.gone), (2, 0, 2));
        // the report keeps the counts and the first keys only
        let many: Vec<String> = (0..500).map(|i| format!("p{i:03}")).collect();
        let before = vec![LinkBefore {
            id: "a".into(),
            keys: Some(many.iter().cloned().collect()),
        }];
        let h = compare(&before, &[Some(BTreeSet::new())]);
        h.fill(&mut r);
        assert_eq!((r.gone, r.gone_keys.len()), (500, UPDATE_REPORT_KEYS));
    }
}
