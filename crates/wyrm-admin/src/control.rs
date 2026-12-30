//! The admin service.
//!
//! [`Control`] survives broker reloads: registry and audit stores, the CA,
//! the process supervisor. [`Control::attach`] runs, per broker instance, the
//! `wy/<site>/sys/**` responder (an SDK link rooted at `sys`) and three
//! watchers: link states (liveliness + supervisor), quarantine (link events
//! with an unknown certificate CN) and router metrics (`acl_denied_total`,
//! traffic rates as values of `sys`, as on a DSA broker).
//!
//! Zenoh 1.10 cannot reload `access_control` live (ADR 0006), so changes that
//! alter the ACL (install/remove of a process or external link, approve) ask
//! the host to rebuild the router runtime through the reload channel.

use crate::acl;
use crate::audit::{AuditLog, AuditOp, AuditRecord};
use crate::journal::Journal;
use crate::logs::LogLevel;
use crate::packages;
use crate::registry::HostGrants;
use crate::registry::{
    LinkDef, Mode, Op, OptionName, Options, Origin, PackageDef, PackageKind, PeerDef, PeerDir,
    Registry, TokenDef,
};
use crate::secret::{self, CertFiles, Error, Pki};
use crate::secrets::OwnSecret;
use crate::stores::ControlStore;
use crate::supervisor::{ProcSpec, ProcState, Supervisor};
use actions::{
    AddOutput, AddToken, AddUpstream, Approve, ApproveBroker, AuditTail, Authorize, Deauthorize,
    DeleteSecret, Enroll, GetBrokerLog, GetLog, Grant, Hello, Install, InstallGit, InstallRepo,
    InstallUrl, InstallWasm, InstallZip, PutProfile, RemoveProfile, Rollback, SetSecret, Start,
    UpdateParams, UpdatePermissions, UsePackage,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, Mutex as AsyncMutex};
use tokio::task::JoinHandle;
use tracing::{debug, error, info, warn};
use updates::UpdateOpts;
use wyrm_core::clock::now_s;
use wyrm_core::meta::Writable;
use wyrm_core::meta::{is_code, ActionResult, Profile, GROUP_EDIT, GROUP_NEW};
use wyrm_core::{ActionMeta, NodeMeta, Perm, Quality, Status, TypeCode, Value};
use wyrm_link_sdk::{
    now_us, Caller, Link, LinkConfig, LinkCtx, LinkError, LinkHandle, ReplySink, VerifyingKey,
};
use wyrm_link_sdk::{Args, Secret};
use wyrm_state::{StateError, Store};
use zenoh::Session;

mod actions;
pub mod backups;
pub mod broker_update;
pub mod providers;
pub mod replication;
pub mod restore;
pub mod restore_broker;
pub mod seed;
pub mod send;
mod signers;
mod updates;

mod admin_link;
mod agent;
mod audit;
mod busy;
mod declare;
mod enrollment;
mod errors;
mod host_grants;
mod install;
mod isolated;
mod link_keys;
mod links;
mod params_reach;
mod peers;
mod profiles;
mod quarantine;
mod running;
mod runtime;
mod sys_values;
mod trash;
mod use_package;
pub use agent::*;
use audit::*;
pub(crate) use declare::*;
use enrollment::*;
pub use errors::*;
use host_grants::{HostAsk, PackageSource, Trust};
use install::*;
pub use isolated::{check_isolation, Checked};
use links::*;
use params_reach::ParamsReach;
pub use peers::*;
use profiles::*;
use quarantine::*;
use running::*;
pub use runtime::*;
pub use sys_values::*;
pub use wyrm_packages::link::{
    OwnLink, ALARM_LINK, DQL_LINK, FLOWS_LINK, SCHEDULER_LINK, STORAGE_LINK,
};

pub type BoxFut<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A link running in-process; stopped on remove or broker reload.
pub trait RunningLink: Send {
    fn stop(self: Box<Self>) -> BoxFut<'static, ()>;
}

/// Drivers compiled into the broker binary (implemented by `wyrmd`).
pub trait EmbeddedHost: Send + Sync + 'static {
    fn drivers(&self) -> Vec<&'static str>;
    /// Build the driver config from params without starting it.
    fn validate(&self, driver: &str, params: &Value) -> Result<(), LinkError>;
    fn start(
        &self,
        session: Session,
        cfg: LinkConfig,
        driver: String,
        params: Value,
    ) -> BoxFut<'static, Result<Box<dyn RunningLink>, LinkError>>;
    /// Does a link on `driver` take long to start (a WASM component is compiled first)? The
    /// broker goes on without waiting for it, as for a process link.
    fn slow_start(&self, _driver: &str) -> bool {
        false
    }
    /// Hot start (ADR 0023): swap the new component of `wasm` package `name`
    /// (already in the component store) into its running app links without
    /// a stop and start; returns the ids of the links it swapped. A host
    /// without app links, or a package that is not an app, swaps none.
    fn reload_package(&self, _name: &str) -> BoxFut<'static, Result<Vec<String>, LinkError>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    /// The addresses that `connections`, those of the params of a link on the component of
    /// package `name`, open to it: a person typed them (ADR 0086, "Grants").
    fn typed_addresses(&self, _name: &str, _connections: &Value) -> Typed {
        Typed::Nothing
    }
    /// The params in which such an address is a grant, in words, of the driver component `bytes`
    /// of package `name`. It compiles the component: not on an async worker.
    fn marked_params(&self, _name: &str, _bytes: &[u8]) -> Result<Vec<String>, LinkError> {
        Ok(Vec::new())
    }
}

/// What the connections in the params of a link open by their addresses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Typed {
    /// An address in them is no grant: the code is no driver component.
    Nothing,
    /// Entries as those of a `net` list.
    Known(Vec<String>),
    /// The component is not here or was not loaded yet, so nobody can tell.
    Unknown,
}

#[derive(Debug, Clone)]
pub struct ControlConfig {
    pub site: String,
    pub data_dir: PathBuf,
    pub admin_keys: Vec<VerifyingKey>,
    /// Keys the admin (the control plane, `sys/**`) trusts besides
    /// `admin_keys`: the user gateway's, whose tokens carry each user's
    /// grants, so only roles with `config` on `wy/<site>/sys/**` pass
    /// (owner decision 2026-10-22, ADR 0009).
    pub control_keys: Vec<VerifyingKey>,
    /// Extra keys trusted by links only, never by the admin itself (the flow
    /// engine signs flow commands with one: a flow may command devices, not
    /// the control plane).
    pub link_keys: Vec<wyrm_link_sdk::LimitedKey>,
    /// Certificate CNs with requester rights (engineering tools).
    pub operators: Vec<String>,
    /// `dev` profile: loopback sessions get full rights.
    pub dev: bool,
    /// Where process links connect (`tls/127.0.0.1:7447`); `None` = no
    /// process mode (it needs mTLS for a per-link ACL).
    pub link_endpoint: Option<String>,
    /// SANs of the broker certificate, besides those of [`ControlConfig::server_names`].
    pub tls_names: Vec<String>,
    pub metrics_interval: Duration,
    /// Program that hosts a driver as a process: `<link_exe> link <driver>`.
    pub link_exe: PathBuf,
    pub max_restarts: u32,
    /// Resource limits of every process link.
    pub link_limits: wyrm_link_sdk::limits::Limits,
    /// What holds every process link to its own files (ADR 0085).
    pub isolation: crate::isolation::Isolation,
    /// The router config has per-link rules (`upstream_val_hz`): any link
    /// install or removal rebuilds the broker, not only remote ones.
    pub per_link_router_rules: bool,
    /// Directory for the WAL head anchors of the registry and the audit
    /// journal (`state.head`, `audit.head`), on another medium than
    /// `data_dir`: detects records cut from the end of a WAL.
    pub anchor_dir: Option<PathBuf>,
    /// Create the anchors from the current heads (operator step).
    pub anchor_init: bool,
    /// Index of link packages for "Install Link ▸ from Repository" (ADR
    /// 0011), as DSA's `linkRepositoryUrl`; already resolved
    /// ([`crate::official::repository_url`], ADR 0043).
    pub repository: Option<String>,
    /// The index that brings the package of a link whose driver this build does not have
    /// (ADR 0083): `repository`, or the official one where none is set; `None`: never.
    pub missing_from: Option<String>,
    /// The broker's own apps that are on and that this build runs from their packages.
    pub package_apps: Vec<&'static str>,
    /// The embedded scheduler runs ([`SCHEDULER_LINK`], ADR 0022): its keys
    /// are made at attach and every link trusts its requester key.
    pub scheduler: bool,
    /// The embedded DQL link runs ([`DQL_LINK`], ADR 0025), as the scheduler.
    pub dql: bool,
    /// The embedded alarm link runs ([`ALARM_LINK`], ADR 0034), as the scheduler.
    pub alarm: bool,
    /// Backups kept on the broker (`backups` in `wyrmd.json5`, ADR 0048).
    pub backups: backups::BackupConfig,
    /// Days a replaced package version and the restore points of its links
    /// are kept for a rollback (`packages.keep_previous_days`, ADR 0048).
    pub keep_previous_days: u32,
    /// The broker's own update (`updates` in `wyrmd.json5`, ADR 0048 §2).
    pub updates: broker_update::UpdateConfig,
    /// The seed directory (`packages.seed_dir`, ADR 0051 §1): link packages
    /// installed on the first start ([`seed`]). `None`: no seed.
    pub seed_dir: Option<PathBuf>,
}

impl ControlConfig {
    /// The names of the certificate the broker issues for its own listeners: `tls_names`, and
    /// always what process links connect to, loopback and the host of `link_endpoint`.
    pub fn server_names(&self) -> Vec<String> {
        let mut out = self.tls_names.clone();
        let host = self.link_endpoint.as_deref().and_then(endpoint_host);
        for name in ["127.0.0.1"].into_iter().chain(host) {
            if !out.iter().any(|n| n == name) {
                out.push(name.to_owned());
            }
        }
        out
    }
}

/// The host of a Zenoh endpoint (`tls/10.0.0.1:7447?…#…`), an IPv6 address without brackets.
fn endpoint_host(endpoint: &str) -> Option<&str> {
    let (_, address) = endpoint.split_once('/')?;
    let address = address.split(['?', '#']).next()?;
    let (host, _) = address.rsplit_once(':')?;
    Some(host.trim_start_matches('[').trim_end_matches(']'))
}

/// Role grants of the user gateway, shown and edited from `sys` (Get and
/// Update Permissions, as on a DSA broker). `wyrmd` wires the gateway in.
pub trait RoleGrants: Send + Sync {
    /// `(role, key expression, level)`, each role's grants in match order.
    fn grants(&self) -> Vec<(String, String, Perm)>;
    /// Add or change (above `none`) or remove (`none`) one grant of `role`.
    fn set_grant(&self, role: &str, key: &str, level: Perm) -> Result<(), RoleGrantsError>;
    /// Remove the grants on exactly one of `keys` that widen their role's
    /// access to `probe`; returns `(role, key, level)` of each.
    fn revoke_widening(
        &self,
        keys: &[String],
        probe: &str,
    ) -> Result<Vec<(String, String, Perm)>, RoleGrantsError>;
}

/// `sys/overlays/.sites`: overlays of downstream sites' points this site
/// records, by full key, laid on by the gateway (ADR 0020). Never a link
/// id: those may not start with `.`.
pub const SITES_OVERLAY: &str = ".sites";

/// A link declared in `wyrmd.json5`.
#[derive(Debug, Clone)]
pub struct ConfigLink {
    pub id: String,
    pub driver: String,
    pub mode: Mode,
    pub params: Value,
}

/// What a test runs at the moment `update.json` is written ([`Control::save_update`]).
#[cfg(test)]
type UpdateSaved = Box<dyn Fn(&Control) + Send + Sync>;

/// The flow engine's key while a flow has config targets on sites below ([`Control::set_flow_config_key`]).
pub type FlowConfigKey = Arc<dyn Fn() -> Option<VerifyingKey> + Send + Sync>;

pub struct Control {
    cfg: ControlConfig,
    store: Mutex<Store<Registry>>,
    /// The copy of its state that [`Control::snapshot`] gives; taken after `store`.
    snapshot: Mutex<Option<Arc<Registry>>>,
    /// The audit journal: its writer thread owns the store (`crate::journal`).
    audit: Journal,
    /// Held while `update.json` is read and written and while the journal is
    /// made to follow it: one change of the file at a time, and the journal's
    /// switches in the order of the files they follow
    /// ([`Control::change_update`]).
    update_file: Mutex<()>,
    /// Tests look at the files and the journal here: called when `update.json` is
    /// on disk, before the journal is told to follow it.
    #[cfg(test)]
    update_saved: Mutex<Option<UpdateSaved>>,
    pki: Pki,
    secrets: crate::secrets::SecretStore,
    supervisor: Arc<Supervisor>,
    /// How the process links are held, or why one did not start (ADR 0085).
    held: Arc<isolated::Held>,
    host: Arc<dyn EmbeddedHost>,
    reload: mpsc::UnboundedSender<RebuildAsk>,
    peers: Mutex<PeerConfig>,
    /// Broker start (unix seconds), `sys/start_time`; survives reloads.
    started: u64,
    role_grants: Mutex<Option<Arc<dyn RoleGrants>>>,
    /// The flow key this broker publishes for the sites below while a flow has config targets
    /// there (ADR 0075, [`Control::set_flow_config_key`]).
    flow_config_key: Mutex<Option<FlowConfigKey>>,
    /// The repository index: `None` until fetched, then the entries or why
    /// it failed. Fetched in the background on every broker build.
    repo: Mutex<Option<Result<Vec<packages::RepoEntry>, String>>>,
    /// Long admin actions in flight (package installs): a rebuild waits for
    /// them ([`Control::idle`]) instead of stopping them halfway.
    inflight: std::sync::atomic::AtomicUsize,
    /// Set while the broker stops for a rebuild: new long actions answer
    /// `busy` instead of starting on a broker that is going away.
    closing: std::sync::atomic::AtomicBool,
    /// The embedded scheduler's keys are saved: it runs ([`Control::scheduler_runs`]).
    scheduler_keys: std::sync::atomic::AtomicBool,
    /// The embedded DQL link's keys are saved: it runs ([`Control::dql_runs`]).
    dql_keys: std::sync::atomic::AtomicBool,
    /// The embedded alarm link's keys are saved: it runs ([`Control::alarm_runs`]).
    alarm_keys: std::sync::atomic::AtomicBool,
    /// The embedded historian (`sys/history`, ADR 0014); outlives rebuilds.
    pub(crate) history: Arc<wyrm_history::Historian>,
    /// Wakes [`enroll_upstreams`] for a new or re-enabled upstream site.
    enroll_wake: tokio::sync::Notify,
    /// Polls of waiting enrollment requests, by site (not persisted).
    enroll_seen: Mutex<HashMap<String, EnrollSeen>>,
    /// Overlay names published last ([`publish_overlays`]): one that is
    /// gone (its last watch removed, its link removed) loses its node.
    overlays_shown: Mutex<BTreeSet<String>>,
    /// The warm standby's last registry query (ADR 0036).
    standby_seen: Mutex<Option<replication::StandbySeen>>,
    /// The broker storage (ADR 0017), set by the daemon, for the standby
    /// to follow its changes (ADR 0036, stage B). Weak: the daemon owns the
    /// database, and a background task that outlives it must not keep the
    /// file open (a restart or a step-down opens it again).
    storage: Mutex<std::sync::Weak<wyrm_storage::Store>>,
    /// Until this time (unix ms; 0 = none) the standby waits: the router is
    /// being rebuilt (ADR 0036).
    standby_hold: std::sync::atomic::AtomicU64,
    /// The term of this broker of a standby pair, read at open (ADR 0036,
    /// amendment 2026-12-16; `wyrmd` writes it before a promotion opens
    /// the daemon). 0 without a standby.
    term: u64,
    /// Fork reports of the standby: how many, and the last ones (to drop a
    /// report sent again).
    standby_forks: Mutex<(u64, std::collections::VecDeque<(u64, String)>)>,
    /// Until when the arbiters' lease is held (ADR 0036; set by `wyrmd`).
    arbiter_lease: Mutex<Option<std::time::Instant>>,
    /// Backup jobs and the files kept in `data_dir/backups` (ADR 0048).
    backups: backups::Backups,
    /// Asks the daemon to stop cleanly (a restore that replaces stores is
    /// applied at the next start, ADR 0048 §3.6).
    stop: tokio::sync::Notify,
    /// Packages one operation works on now, each held by a
    /// [`updates::PackageClaim`] from the first step of the operation to its
    /// last (an update with its health check, a rollback, an install, a
    /// removal, a restore that touches a link of the package): one at a time
    /// per package (ADR 0048 §1.9). Not persisted: a report left `checking`
    /// by a broker that ended is closed at the next start
    /// ([`updates::keep`]).
    updating: Mutex<BTreeMap<String, updates::Phase>>,
    /// The links whose package `wyrmd.json5` names itself (`driver: "pkg:…"`).
    package_in_config: Mutex<BTreeSet<String>>,
    /// How often packages were looked for in vain ([`providers::bring_missing`]).
    fetch_tries: Mutex<providers::Tries>,
    /// The registry takes no package.
    #[cfg(test)]
    refuses: std::sync::atomic::AtomicBool,
    /// Package files that are not tried again, by package.
    failed_installs: Mutex<BTreeMap<String, providers::FailedInstall>>,
    /// One look at the package files at a time ([`Control::settle`]).
    settling: Mutex<()>,
    /// When a package or its links changed, until a rebuild of the router is asked for.
    unbuilt: Mutex<Option<std::time::Instant>>,
    /// The embedded links of the router that is up.
    embedded: Mutex<Running>,
    /// Sessions of the busy points of the router before.
    busy_ended: busy::Ended,
    /// Links a restore replaces now ([`updates::LinkClaim`]): nothing else
    /// stops, starts, backs up or replaces such a link meanwhile.
    link_ops: Mutex<BTreeSet<String>>,
    /// The ids that become links now ([`install::NewLink`]).
    new_links: Mutex<BTreeSet<String>>,
    /// A restore with `mode: replace` is being staged (the broker stops
    /// after it): no package or link is taken meanwhile.
    replacing: std::sync::atomic::AtomicBool,
    /// The broker's own update (ADR 0048 §2).
    update: broker_update::BrokerUpdate,
    /// Checks that stepped aside for a rebuild of the router; the next
    /// router starts them again ([`updates::resume`]).
    paused_checks: Mutex<Vec<updates::UpdatePlan>>,
}

/// A long step that is not inside a request (the end of the health check of
/// a package update and its rollback, ADR 0048): counted like [`Busy`], so
/// a rebuild waits for it.
struct BusyOwned(Arc<Control>);

impl Drop for BusyOwned {
    fn drop(&mut self) {
        self.0
            .inflight
            .fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// One long admin action in flight; see [`Control::idle`].
struct Busy<'a>(&'a Control);

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0
            .inflight
            .fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

fn encode_params(v: &Value) -> Result<Vec<u8>, LinkError> {
    wyrm_core::codec::to_vec(v).map_err(|e| LinkError::internal(e.to_string()))
}

fn decode_params(b: &[u8]) -> Value {
    wyrm_core::codec::from_slice(b).unwrap_or(Value::Map(Default::default()))
}

/// The value a `~set` writes into the broker's own node `field`, as a `T`
/// (a switch: `bool`); another type is refused with the field's name.
pub(crate) fn set_value<T: wyrm_core::decode::ArgValue>(
    field: &str,
    value: Value,
) -> Result<T, LinkError> {
    wyrm_core::decode::item(field, value).map_err(|e| LinkError::invalid_parameter(e.to_string()))
}

/// A link's stored params (`LinkDef::params`) as the broker reads them: the
/// network allowlist `net` (comma-separated text; absent or `null`: none) and
/// every other name as the link keeps it; a link without params (`null`) has
/// none. A `net` that is no text is refused with its name, never read as none.
struct StoredParams {
    net: Option<String>,
    rest: BTreeMap<String, Value>,
}

impl StoredParams {
    fn read(b: &[u8]) -> Result<Self, wyrm_core::decode::DecodeError> {
        let mut r = match decode_params(b) {
            Value::Null => wyrm_core::decode::Record::default(),
            v => wyrm_core::decode::Record::new(v)?,
        };
        Ok(Self {
            net: r.opt("net")?,
            rest: r.rest(),
        })
    }

    /// The entries of `net`, trimmed, without empty ones.
    fn net_list(&self) -> Vec<String> {
        self.net
            .iter()
            .flat_map(|n| n.split(','))
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect()
    }
}

pub(crate) fn rejected(e: StateError) -> LinkError {
    match e {
        StateError::Rejected(why) => LinkError::invalid_parameter(why),
        other => LinkError::internal(other.to_string()),
    }
}

fn sub_of(who: &Caller) -> String {
    who.claims
        .as_ref()
        .map(|c| c.sub.clone())
        .unwrap_or_else(|| "anonymous".into())
}

impl Control {
    /// The repository index as read last (empty while none was read).
    pub(crate) fn repo_entries(&self) -> Vec<packages::RepoEntry> {
        match &*self
            .repo
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            Some(Ok(list)) => list.clone(),
            _ => Vec::new(),
        }
    }

    /// Open stores and the CA under `data_dir`. The receiver yields reload
    /// requests (ACL changed).
    pub fn open(
        cfg: ControlConfig,
        host: Arc<dyn EmbeddedHost>,
    ) -> Result<(Arc<Self>, mpsc::UnboundedReceiver<RebuildAsk>), Error> {
        std::fs::create_dir_all(&cfg.data_dir)?;
        let key = secret::load_or_create_key(&cfg.data_dir.join("state.key"))?;
        let mut store = Store::<Registry>::open(cfg.data_dir.join("state"), &key)?;
        let audit = crate::journal::open_store(
            &cfg.data_dir,
            &key,
            cfg.anchor_dir.as_deref(),
            cfg.anchor_init,
        )?;
        if let Some(dir) = &cfg.anchor_dir {
            if cfg.anchor_init {
                store = store.init_anchor(dir.join("state.head"))?;
            } else {
                store = store.with_anchor(dir.join("state.head"))?;
            }
        }
        if store.state().options.allow_all_links {
            warn!(
                "allow_all_links is on: every certificate this CA signs becomes a link \
                 without approval (sys/allow_all_links)"
            );
        }
        let pki = Pki::open_or_create(&cfg.data_dir.join("pki"))?;
        let secrets = crate::secrets::SecretStore::open(&cfg.data_dir)?;
        let in_trial = previous_version_may_start(&cfg.data_dir);
        let history_dir = cfg.data_dir.join("history");
        let history_reset = remove_old_history(&history_dir, in_trial);
        // `?` keeps the error's type: a caller that waits for a closing
        // broker asks it whether the store is held (`InUse`). `wyrmd`'s
        // `control_open_error` downcasts the boxed error to
        // `wyrm_history::store::Error` to print its start line: that holds
        // while this one `?` is all that lies between the store's error and
        // the caller (no wrapper, no second conversion)
        let history = wyrm_history::Historian::open(&history_dir)?;
        let (reload, rx) = mpsc::unbounded_channel();
        let kept = backups::Backups::open(&cfg.data_dir.join("backups"));
        let update = broker_update::BrokerUpdate::open(&cfg.data_dir);
        let term = replication::read_term(&cfg.data_dir);
        let ctl = Arc::new(Self {
            cfg,
            store: Mutex::new(store),
            snapshot: Mutex::default(),
            audit: Journal::start(audit, in_trial)?,
            update_file: Mutex::new(()),
            #[cfg(test)]
            update_saved: Mutex::new(None),
            pki,
            secrets,
            supervisor: Supervisor::new(),
            held: Arc::default(),
            host,
            reload,
            peers: Mutex::new(PeerConfig::default()),
            started: now_s(),
            role_grants: Mutex::new(None),
            flow_config_key: Mutex::new(None),
            repo: Mutex::new(None),
            inflight: Default::default(),
            closing: Default::default(),
            scheduler_keys: Default::default(),
            dql_keys: Default::default(),
            alarm_keys: Default::default(),
            history,
            enroll_wake: tokio::sync::Notify::new(),
            enroll_seen: Mutex::default(),
            overlays_shown: Mutex::default(),
            standby_seen: Mutex::new(None),
            storage: Mutex::new(std::sync::Weak::new()),
            standby_hold: std::sync::atomic::AtomicU64::new(0),
            term,
            standby_forks: Mutex::default(),
            arbiter_lease: Mutex::default(),
            backups: kept,
            stop: tokio::sync::Notify::new(),
            updating: Mutex::default(),
            package_in_config: Mutex::default(),
            fetch_tries: Mutex::default(),
            #[cfg(test)]
            refuses: Default::default(),
            failed_installs: Mutex::default(),
            settling: Mutex::default(),
            unbuilt: Mutex::default(),
            embedded: Mutex::default(),
            busy_ended: Default::default(),
            link_ops: Mutex::default(),
            new_links: Mutex::default(),
            replacing: Default::default(),
            update,
            paused_checks: Mutex::default(),
        });
        if history_reset {
            ctl.record(
                "system",
                AuditOp::HistoryFormatReset,
                "history",
                Status::Ok,
                "the history of the old disk format was deleted (ADR 0053)",
            );
        }
        // before any link runs: what a broker that ended in the middle of a
        // restore of a link's data or of a rollback left (ADR 0048 §1.6, §3.5)
        ctl.recover_link_data();
        ctl.sweep_trash();
        ctl.complete_rollbacks();
        // and what an install that ended before its registry record left
        let orphans = packages::clean_orphans(&ctl.packages_root(), &ctl.registry().packages);
        if !orphans.is_empty() {
            info!(
                "packages: removed what no record names: {}",
                orphans.join(", ")
            );
        }
        Ok((ctl, rx))
    }

    /// The id of a valid admission token (known, not used up, not expired):
    /// `<id>.<secret>`, compared by SHA-256.
    fn token_id(&self, token: &str) -> Option<String> {
        let (id, _) = token.split_once('.')?;
        let reg = self.registry();
        let def = reg.tokens.get(id)?;
        let fresh = def.expires == 0 || now_s() < def.expires;
        (fresh && def.sha256 == wyrm_core::hex::sha256_hex(token.as_bytes())).then(|| id.to_owned())
    }

    pub fn config(&self) -> &ControlConfig {
        &self.cfg
    }

    pub fn registry(&self) -> Registry {
        self.store
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .state()
            .clone()
    }

    /// [`Self::registry`] for what asks again and again: one copy for all until the next
    /// change ([`Self::apply`]), so two that are the same `Arc` are the same state.
    pub(crate) fn snapshot(&self) -> Arc<Registry> {
        let store = self.store.lock().unwrap_or_else(|p| p.into_inner());
        let mut last = self.snapshot.lock().unwrap_or_else(|p| p.into_inner());
        last.get_or_insert_with(|| Arc::new(store.state().clone()))
            .clone()
    }

    pub fn ca_path(&self) -> PathBuf {
        self.pki.ca_path()
    }

    /// A certificate of the site's CA for a viewer server ([`Pki::sign_viewer_csr`]).
    pub fn sign_viewer_csr(
        &self,
        id: &str,
        names: &[String],
        csr_pem: &str,
    ) -> Result<crate::secret::ViewerCert, crate::secret::ViewerCsrError> {
        self.pki.sign_viewer_csr(id, names, csr_pem)
    }

    /// The user gateway's roles for `sys` Get/Update Permissions; set before
    /// the broker starts.
    /// Where the flow key comes from that `sys/signing_keys` publishes under `flow_config`
    /// (ADR 0075): asked at each answer, `None` while no flow has config targets below.
    pub fn set_flow_config_key(&self, key: FlowConfigKey) {
        *self
            .flow_config_key
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = Some(key);
    }

    fn flow_config_key(&self) -> Option<VerifyingKey> {
        let f = self
            .flow_config_key
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()?;
        f()
    }

    pub fn set_role_grants(&self, r: Arc<dyn RoleGrants>) {
        *self.role_grants.lock().unwrap_or_else(|p| p.into_inner()) = Some(r);
    }

    fn role_grants(&self) -> Option<Arc<dyn RoleGrants>> {
        self.role_grants
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    /// The router ACL generated from the current registry and every peer.
    fn acl(&self) -> serde_json::Value {
        acl::access_control_with_peers(
            &self.cfg.site,
            &self.registry(),
            &self.cfg.operators,
            self.cfg.dev,
            &self.peers(),
        )
    }

    /// Broker options (`sys/allow_all_links`, `sys/enable_quarantine`).
    pub fn options(&self) -> Options {
        self.store
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .state()
            .options
            .clone()
    }

    /// How the historian opens sessions of its own on the runtime of the
    /// next [`attach`](Self::attach) (`wyrm_history::Historian::open_sessions_with`).
    pub fn open_history_sessions_with(&self, opener: Option<wyrm_history::SessionOpener>) {
        self.history.open_sessions_with(opener);
    }

    /// The historian itself: the perf tests of `wyrmd` give it 10 000 watches without 10 000
    /// registry writes (feature `testkit`; never in a production build).
    #[cfg(feature = "testkit")]
    pub fn historian(&self) -> &Arc<wyrm_history::Historian> {
        &self.history
    }

    pub(crate) fn apply(&self, op: Op) -> Result<(), StateError> {
        self.apply_then(op, || {})
    }

    /// [`Self::apply`] and, when `op` is stored, `then`, before any other change.
    fn apply_then(&self, op: Op, then: impl FnOnce()) -> Result<(), StateError> {
        #[cfg(test)]
        if self.refuses.load(std::sync::atomic::Ordering::SeqCst) && matches!(op, Op::PutPackage(_))
        {
            return Err(StateError::Rejected("refused by the test".into()));
        }
        let mut store = self.store.lock().unwrap_or_else(|p| p.into_inner());
        *self.snapshot.lock().unwrap_or_else(|p| p.into_inner()) = None;
        store.apply(op).map(|_| then())
    }

    /// Remove `path`, the files of something removed, after the state change that
    /// made them unused. What stays (its key, its certificate, its data) is logged
    /// and audited as `op` on `key`; the state change stands, so the caller goes on.
    pub(crate) fn remove_left(&self, sub: &str, op: AuditOp, key: &str, path: &Path) {
        if let Err(e) = crate::nofollow::remove_any(path) {
            let what = format!("{} stays: {e}", path.display());
            error!(key, "{}: {what}", op.name());
            self.record(sub, op, key, Status::InternalError, &what);
        }
    }
}

/// Delete the history store of the old disk format under `dir` (ADR 0053,
/// "The old format"), except while a previous version may start again
/// (`may_roll_back`: an update on trial, or a rollback asked): it then
/// finds its history as it left it. `true` when files were deleted. A
/// failure is logged and the broker goes on: the new store never reads
/// those files.
fn remove_old_history(dir: &Path, may_roll_back: bool) -> bool {
    if !wyrm_history::store::old_format_present(dir) {
        return false;
    }
    if may_roll_back {
        info!(
            dir = %dir.display(),
            "history of the old disk format kept while the previous version may start again"
        );
        return false;
    }
    match wyrm_history::store::remove_old_format(dir) {
        Ok(removed) => {
            if removed {
                warn!(
                    dir = %dir.display(),
                    "history of the old disk format deleted: this broker keeps history in history/v2"
                );
            }
            removed
        }
        Err(e) => {
            error!(dir = %dir.display(), "history of the old disk format not deleted: {e}");
            false
        }
    }
}

/// The `wy/<site>/sys/**` responder.
pub struct Admin {
    ctx: LinkCtx,
    ctl: Arc<Control>,
    embedded: Running,
    /// `wy/<site>/sys/broker` liveliness, undeclared when the admin stops.
    /// `None` in a worker ([`Admin::worker`]).
    _broker: Option<zenoh::liveliness::LivelinessToken>,
}

/// `sys/links ▸ install…`: the actions of the links root, each from its own
/// source of a link (a driver, a package from a zip, a component, a URL, a
/// Git repository, the package repository, a backup).
mod links_actions {
    use super::*;

    pub(super) async fn invoke(
        admin: &Admin,
        path: &str,
        action: &str,
        args: Value,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        match action {
            "install" => admin.install(Install::decode(args)?, sub).await,
            "install_zip" => {
                let _busy = admin.ctl.busy()?;
                let a = InstallZip::decode(args)?;
                let r = admin
                    .install_package(
                        &a.link.name,
                        a.zip,
                        PackageSource::person("zip"),
                        sub,
                        a.opts,
                    )
                    .await;
                Ok(Some(outcome(r)))
            }
            "install_wasm" => {
                let _busy = admin.ctl.busy()?;
                let a = InstallWasm::decode(args)?;
                let r = match packages::wrap_component(&a.link.name, &a.wasm) {
                    Ok(zip) => {
                        admin
                            .install_package(
                                &a.link.name,
                                zip,
                                PackageSource::person("wasm"),
                                sub,
                                a.opts,
                            )
                            .await
                    }
                    Err(e) => Err(e.into()),
                };
                Ok(Some(outcome(r)))
            }
            "install_url" => {
                let _busy = admin.ctl.busy()?;
                let a = InstallUrl::decode(args)?;
                let r = match crate::fetch::get(&a.url, packages::MAX_ZIP, FETCH_TIMEOUT).await {
                    Ok(zip) => {
                        let source = format!("url {}", wyrm_core::weburl::shown(a.url.trim()));
                        admin
                            .install_package(
                                &a.link.name,
                                zip,
                                PackageSource::person(source),
                                sub,
                                a.opts,
                            )
                            .await
                    }
                    Err(e) => Err(e.into()),
                };
                Ok(Some(outcome(r)))
            }
            "install_git" => {
                let _busy = admin.ctl.busy()?;
                let a = InstallGit::decode(args)?;
                let (url, git_ref) = (&a.url, &a.git_ref);
                let root = admin.ctl.packages_root();
                // file:// only in the dev profile (tests, a local checkout)
                let r = match crate::git::clone_zip(url, git_ref, admin.ctl.cfg.dev, &root).await {
                    Ok((zip, commit)) => {
                        let url = wyrm_core::weburl::shown(url);
                        let source = format!("git {url} {git_ref} {commit}");
                        admin
                            .install_package(
                                &a.link.name,
                                zip,
                                PackageSource::person(source),
                                sub,
                                a.opts,
                            )
                            .await
                    }
                    Err(e) => Err(e.into()),
                };
                Ok(Some(outcome(r)))
            }
            "install_repo" => {
                let _busy = admin.ctl.busy()?;
                let a = InstallRepo::decode(args)?;
                Ok(Some(outcome(
                    admin
                        .install_from_repo(&a.link.name, &a.package, sub, a.opts)
                        .await,
                )))
            }
            "install_backup" => {
                let _busy = admin.ctl.busy()?;
                let a = restore::InstallBackup::decode(args)?;
                let done = admin.install_backup(a, sub).await;
                Ok(Some(outcome(done)))
            }
            _ => Err(LinkError::not_supported(format!("{path}/~act/{action}"))),
        }
    }
}

/// `sys/links/<id> ▸ …`: the actions of one link. The link must exist
/// before anything else is said about it, whatever the arguments are
/// (`hello` answers for itself: an unknown id is a refused handshake).
mod link_actions {
    use super::*;

    pub(super) async fn invoke(
        admin: &Admin,
        path: &str,
        id: &str,
        action: &str,
        args: Value,
        who: &Caller,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        match action {
            "hello" => admin.hello(id, Hello::decode(args)?).await,
            // a link's actions: the link first, whatever the arguments are
            // (`hello` answers for itself: an unknown id is a refused handshake)
            _ if admin.def(id).is_err() => Err(LinkError::not_found(id.to_owned())),
            // a link that an operation holds (an update of its package with
            // its check, a rollback, a restore of the link) is that
            // operation's to stop and start (ADR 0048 §1.9): `busy` until it ends
            "start" | "stop" | "remove" | "update" | "rollback" | "accept_grants"
            | "use_package"
                if admin.ctl.link_busy(id).is_some() =>
            {
                Err(admin.ctl.link_busy(id).unwrap_or_else(|| {
                    LinkError::new(Status::Busy, "the link is being updated or restored")
                }))
            }
            "start" => {
                let a = Start::decode(args)?;
                // a link held after a rollback that did not restore its data
                // starts only when the operator says so (ADR 0048 §1.6)
                if a.force && admin.ctl.release_hold(id) {
                    admin.ctl.record(
                        sub,
                        AuditOp::Start,
                        id,
                        Status::Ok,
                        "forced: the hold is lifted",
                    );
                }
                // before the start: a link that does not come up now is still to run
                admin.mark_stopped(id, false)?;
                admin.start_link(id, sub).await.map(|_| None)
            }
            "stop" => {
                <()>::decode(args)?;
                // before the stop, which waits for a start under way: the mark holds also
                // when the caller gave up waiting
                if admin.def(id)?.mode != Mode::External {
                    admin.mark_stopped(id, true)?;
                }
                admin.stop_link(id, sub).await.map(|()| None)
            }
            "remove" => {
                <()>::decode(args)?;
                admin.remove(id, sub).await.map(|_| None)
            }
            "update" => {
                let a = UpdateParams::decode(args)?;
                admin
                    .update_params(id, Value::Map(a.params), sub, AuditOp::Update)
                    .await
            }
            "history" => {
                <()>::decode(args)?;
                admin.params_history(id)
            }
            "grant" => {
                let a = Grant::decode(args)?;
                admin
                    .grant(id, &a.path, a.level.perm(), sub)
                    .await
                    .map(|_| None)
            }
            "accept_grants" => {
                <()>::decode(args)?;
                admin.accept_grants(id, sub).await
            }
            "use_package" => admin.use_package(id, UsePackage::decode(args)?, sub).await,
            "get_log" => admin.link_log(id, GetLog::decode(args)?),
            "rollback" => {
                let rev = Rollback::decode(args)?.rev;
                let old = admin
                    .ctl
                    .registry()
                    .history
                    .get(id)
                    .and_then(|h| h.iter().find(|(r, _)| *r == rev).cloned())
                    .ok_or_else(|| LinkError::not_found(format!("{id} rev {rev}")))?;
                admin
                    .update_params(id, decode_params(&old.1), sub, AuditOp::Rollback)
                    .await
            }
            // the link must exist before its arguments are read
            "set_secret" => admin.set_secret(id, SetSecret::decode(args)?, sub),
            "delete_secret" => admin.delete_secret(id, DeleteSecret::decode(args)?, sub),
            "secrets" => {
                <()>::decode(args)?;
                Ok(Some(admin.secret_names(id)))
            }
            "backup" => {
                // the link must exist before anything is said about it
                admin.def(id)?;
                let a = backups::BackupLink::decode(args)?;
                let job = admin
                    .ctl
                    .backup_start(backups::link_request(a, id, who.signer.is_some()), sub)?;
                backups::show_job(&admin.ctx, &admin.ctl, &job).await;
                Ok(Some(Value::Map(BTreeMap::from([(
                    "id".to_owned(),
                    Value::Str(job),
                )]))))
            }
            _ => Err(LinkError::not_supported(format!("{path}/~act/{action}"))),
        }
    }
}

/// `sys/packages/<name> ▸ …`: the package first, whatever the arguments are.
mod package_actions {
    use super::*;

    pub(super) async fn invoke(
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

/// `sys/quarantine ▸ authorize | deauthorize` and `sys/quarantine/<node> ▸
/// approve | reject`: who waits there, admitted or refused.
mod quarantine_actions {
    use super::*;

    pub(super) async fn invoke(
        admin: &Admin,
        path: &str,
        rest: &[&str],
        action: &str,
        args: Value,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        match (rest, action) {
            ([node], "approve") => {
                let cn = admin.quarantine_key(node);
                // it must be in quarantine before its arguments are read
                if !admin.ctl.registry().quarantine.contains_key(&cn) {
                    return Err(LinkError::not_found(cn));
                }
                // a downstream broker declares only its key and the sites it relays
                let how = if crate::registry::broker_site(&cn).is_some() {
                    ApproveBroker::decode(args)?.into()
                } else {
                    Approve::decode(args)?
                };
                admin.approve(&cn, how, sub).await
            }
            ([], "authorize") => {
                let a = Authorize::decode(args)?;
                admin.approve(&a.dsid, a.how, sub).await
            }
            ([], "deauthorize") => {
                let a = Deauthorize::decode(args)?;
                admin.deauthorize(&a.link, sub).await
            }
            ([node], "reject") => {
                let cn = admin.quarantine_key(node);
                // in quarantine first, as `main` answered
                if !admin.ctl.registry().quarantine.contains_key(&cn) {
                    return Err(LinkError::invalid_parameter(format!(
                        "{cn} is not in quarantine"
                    )));
                }
                <()>::decode(args)?;
                admin.reject(&cn, sub).await.map(|_| None)
            }
            _ => Err(LinkError::not_supported(format!("{path}/~act/{action}"))),
        }
    }
}

/// `sys ▸ …`: the actions of the broker itself.
mod broker_actions {
    use super::*;

    pub(super) async fn invoke(
        admin: &Admin,
        path: &str,
        action: &str,
        args: Value,
        who: &Caller,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        match action {
            "enroll" => admin.enroll(Enroll::decode(args)?).await,
            "get_log" => {
                let a = GetBrokerLog::decode(args)?;
                let lc = crate::logs::global()
                    .ok_or_else(|| LinkError::not_supported("no log control"))?;
                let lines = lc.tail(
                    a.log.lines(),
                    a.log.level(),
                    &a.log.filter,
                    a.link.as_deref(),
                );
                Ok(Some(log_rows(lines)))
            }
            "clear_conns" => {
                <()>::decode(args)?;
                admin.clear_conns(sub).await
            }
            "update" => {
                let a = broker_update::Update::decode(args)?;
                broker_update::update(&admin.ctl, &admin.ctx, a, sub).await
            }
            "rollback_update" => {
                // who may do it first: a caller from an upstream is told so,
                // whatever its arguments are
                broker_update::rollback_is_local(who.signer.is_some())?;
                let a = broker_update::RollbackUpdate::decode(args)?;
                broker_update::rollback(&admin.ctl, a, sub).await
            }
            "check_updates" => {
                <()>::decode(args)?;
                broker_update::check_updates(&admin.ctl).await
            }
            "get_permissions" => {
                <()>::decode(args)?;
                Ok(Some(admin.permission_rows()))
            }
            "update_permissions" => {
                let roles = admin
                    .ctl
                    .role_grants()
                    .ok_or_else(|| LinkError::not_supported("no user gateway"))?;
                let a = UpdatePermissions::decode(args)?;
                let (role, path, level) = (a.role.as_str(), a.path.as_str(), a.level);
                roles
                    .set_grant(role, path, level)
                    .map_err(LinkError::from)?;
                admin.ctl.record(
                    sub,
                    AuditOp::UpdatePermissions,
                    role,
                    Status::Ok,
                    &format!("{path} {}", level.name()),
                );
                Ok(None)
            }
            _ => Err(LinkError::not_supported(format!("{path}/~act/{action}"))),
        }
    }
}

/// `sys/backups/** ▸ …`: the restores of a broker backup and the sending
/// of one here; every other backup action is [`backups::invoke`]'s.
mod backup_actions {
    use super::*;

    pub(super) async fn invoke(
        admin: &Admin,
        rest: &[&str],
        action: &str,
        args: Value,
        who: &Caller,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        // a limited key signed it: an upstream site with allow_config
        let remote = who.signer.is_some();
        match (rest, action) {
            // A check reads the whole file and `add` installs links: a rebuild
            // of the router waits for both, as for `replace` and any install,
            // and neither starts on a broker that is closing for one. `busy`
            // comes before the arguments, as for every install.
            ([], "restore_check") => {
                let _busy = admin.ctl.busy()?;
                let file = restore_broker::RestoreCheck::decode(args)?;
                admin.restore_broker(file, None, sub, remote).await
            }
            ([], "restore_apply") => {
                let _busy = admin.ctl.busy()?;
                let a = restore_broker::RestoreApply::decode(args)?;
                admin.restore_broker(a.file, Some(a.how), sub, remote).await
            }
            ([id], "send") => {
                let _busy = admin.ctl.busy()?;
                // the backup first, whatever the arguments are
                if admin.ctl.backups().get(id).is_none() {
                    return Err(LinkError::not_found(format!("backup {id}")));
                }
                let a = send::SendBackup::decode(args)?;
                send::send(&admin.ctl, &admin.ctx, id, a, sub).await
            }
            _ => backups::invoke(&admin.ctl, &admin.ctx, rest, action, args, sub, remote).await,
        }
    }
}

#[cfg(test)]
mod schema_snapshot;

#[cfg(test)]
mod tests;
