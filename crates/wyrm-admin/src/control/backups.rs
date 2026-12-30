//! Backups of a running broker (ADR 0048 §3): `sys/backups`.
//!
//! * `create {sections, links?, history_days?, passphrase?}` → `{id}` starts
//!   the one job that may run; `sys/backups/<id>` shows `status`,
//!   `progress`, `step`, `size`, `sha256`, `created`, `expires`, `error`.
//!   `estimate` gives the bytes of each section before anything is made.
//! * `sys/backups/<id>`: `download_part {offset, length?}` (as ADR 0028: up to
//!   16 MiB a part, `{data, offset, size, eof}`), `remove`.
//! * Files stay in `data_dir/backups` (0700) for `backups.keep_days` within
//!   `backups.max_mb` (oldest removed first; a pinned one never).
//!
//! Every section is a consistent copy made while the broker runs, with the
//! standby's primitives (ADR 0036), not copies of them:
//! * control-plane WALs as of one sequence number each
//!   (`wyrm_state::replicate::copy_to`, the leader side of the standby);
//! * the broker storage as the whole tree at one revision
//!   (`wyrm_storage::Store::changes_since`, the standby's page);
//! * history day files and the index, each inside one read transaction
//!   (`wyrm_history::Store::copy_day`, then `copy_index`);
//! * link data, tokens, `secrets.bin` and packages from the standby's file
//!   list ([`replication::files_of`]), secrets sealed.
//!
//! A job stages its files under `data_dir/backups/.stage-*`, then writes
//! the zip (`wyrm_admin::backup`). The passphrase lives in the job's memory
//! only: never in the audit, the log, the tree or a file.

use super::*;
use crate::backup::{
    self as format, Head, How, Kind, LinkInfo, MasterKey, SectionName, Staged, StagedSection,
};
use crate::keys::KeyFile;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use zeroize::Zeroizing;

/// Longest part of one `download_part`, and the default.
pub const MAX_PART: u64 = 16 << 20;
pub const DEFAULT_PART: u64 = 4 << 20;
/// Kept free on the disk of `data_dir` when a job starts.
const KEEP_FREE: u64 = 64 << 20;
/// Jobs remembered (files kept): the oldest are removed beyond it.
const MAX_JOBS: usize = 200;
/// How often kept backups are checked against `keep_days` and `max_mb`.
const PRUNE_EVERY: Duration = Duration::from_secs(600);

/// A file or a directory of the broker that could not be read, made or removed.
#[derive(Debug, thiserror::Error)]
#[error("{}: {source}", .path.display())]
pub struct FileError {
    pub path: PathBuf,
    #[source]
    pub source: std::io::Error,
}

impl FileError {
    pub(super) fn new(path: &Path, source: std::io::Error) -> Self {
        Self {
            path: path.to_owned(),
            source,
        }
    }
}

/// Why a stage directory was not made ([`StageDir::new`]).
#[derive(Debug, thiserror::Error)]
pub enum StageError {
    /// No random name for it.
    #[error("{0}")]
    NoRandomness(#[source] wyrm_core::rand::NoRandomness),
    #[error(transparent)]
    Dir(#[from] FileError),
}

/// The secrets a rule about leaving the site names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exported {
    /// The `keys` section: the site's keys and secrets.
    Keys,
    /// Secrets sealed with a passphrase the caller picked: they open anywhere.
    Passphrase,
}

impl Exported {
    /// As a request is refused for them: the field, then what it holds.
    fn asked(self) -> &'static str {
        match self {
            Exported::Keys => "keys: the site's keys and secrets",
            Exported::Passphrase => "passphrase: secrets sealed with a passphrase",
        }
    }

    /// As a kept backup is said to hold them.
    fn held(self) -> &'static str {
        match self {
            Exported::Keys => "this site's keys",
            Exported::Passphrase => "secrets sealed with a passphrase",
        }
    }
}

/// Why a request for a backup is refused before anything is made
/// (`Control::check_request`). To a caller: [`RequestError::status`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RequestError {
    /// A section that a backup of this kind does not have.
    #[error(
        "sections: no section {section} in a {} backup (one of {})",
        .kind.name(),
        format::section_names(.kind.sections())
    )]
    Section { section: SectionName, kind: Kind },
    #[error("passphrase: at least {} characters", crate::keys::MIN_PASSPHRASE)]
    ShortPassphrase,
    /// `backups.export_secrets` is false: no secret leaves this broker.
    #[error(
        "{} do not leave this broker: backups.export_secrets is false in \
         wyrmd.json5 (set it on the host to allow it). Without a passphrase, link \
         secrets and private data are sealed for this site and open only on a \
         broker that holds its keys",
        .0.asked()
    )]
    ExportOff(Exported),
    /// The caller's authority comes from an upstream.
    #[error(
        "{} never travel to another site: make this backup on the broker's \
         own gateway, not through its upstream",
        .0.asked()
    )]
    Remote(Exported),
    #[error("keys: the keys and secrets need a passphrase")]
    KeysUnsealed,
    /// A link of `links` that the broker does not have.
    #[error("links: no link {0}")]
    NoLinkOfLinks(String),
    #[error("config: this broker was not started from a file")]
    NoConfig,
    /// A link backup without its link.
    #[error("link: required")]
    LinkRequired,
    #[error("no link {0}")]
    NoLink(String),
    #[error("data: an external link keeps its data on its own host, not here")]
    ExternalData,
    #[error("package: {link} runs the built-in driver {driver}, not a package")]
    BuiltIn { link: String, driver: String },
}

impl RequestError {
    /// A refusal by the caller's rights is `permission_denied`, as the same
    /// rule answers in `download_part` ([`PartError::Remote`]): the host keeps
    /// secrets on the site (`ExportOff`) or the caller's authority comes from
    /// an upstream (`Remote`). No other argument of this caller would pass.
    /// Every other refusal is a wrong argument: `invalid_parameter`.
    pub fn status(&self) -> Status {
        match self {
            RequestError::ExportOff(_) | RequestError::Remote(_) => Status::PermissionDenied,
            RequestError::Section { .. }
            | RequestError::ShortPassphrase
            | RequestError::KeysUnsealed
            | RequestError::NoLinkOfLinks(_)
            | RequestError::NoConfig
            | RequestError::LinkRequired
            | RequestError::NoLink(_)
            | RequestError::ExternalData
            | RequestError::BuiltIn { .. } => Status::InvalidParameter,
        }
    }
}

/// Why a backup was not made (`Control::write_backup`, [`Control::link_backup_to`]).
/// No variant holds a passphrase, a key or a byte of a file.
#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error(transparent)]
    File(#[from] FileError),
    #[error(transparent)]
    Stage(#[from] StageError),
    /// A path that no backup holds.
    #[error(transparent)]
    Path(#[from] format::PathError),
    /// A file with secrets, and the backup has no key to seal it with.
    #[error("{path}: holds secrets; the backup needs a passphrase")]
    NoKey { path: String },
    /// The file `path` of the backup was not sealed.
    #[error("{path}: {source}")]
    Seal {
        path: String,
        #[source]
        source: std::io::Error,
    },
    /// The broker's file `src` was not staged sealed.
    #[error("{}: {source}", .src.display())]
    SealedFile {
        src: PathBuf,
        #[source]
        source: Box<BackupError>,
    },
    /// A key file of the broker (`secrets.key`, `state.key`) does not load.
    #[error("{file}: {source}")]
    KeyFile {
        file: &'static str,
        #[source]
        source: secret::Error,
    },
    #[error(transparent)]
    Key(#[from] format::KeyError),
    #[error(transparent)]
    Write(#[from] format::WriteError),
    /// A control-plane WAL was not copied.
    #[error("{store}: {source}")]
    Wal {
        store: &'static str,
        #[source]
        source: StateError,
    },
    /// A key the `keys` section must hold.
    #[error("keys: {file} not found in the data_dir")]
    KeyMissing { file: &'static str },
    #[error("storage: not open")]
    StorageClosed,
    #[error("storage: {0}")]
    StorageEncode(#[source] wyrm_core::codec::CodecError),
    #[error("{0}")]
    History(#[source] wyrm_history::store::Error),
    #[error("{0}")]
    HistoryEncode(#[source] wyrm_core::codec::CodecError),
    /// A link's definition was not encoded.
    #[error("{link}: {source}")]
    LinkEncode {
        link: String,
        #[source]
        source: minicbor::encode::Error<std::convert::Infallible>,
    },
    /// A link's secrets were not encoded.
    #[error("{link}: {source}")]
    SecretsEncode {
        link: String,
        #[source]
        source: wyrm_core::codec::CodecError,
    },
    /// A file of a link's private directory was not staged.
    #[error("link {link}: {source}")]
    LinkFile {
        link: String,
        #[source]
        source: Box<BackupError>,
    },
    /// A link's private directory was not read ([`crate::nofollow::walk_files`]).
    #[error("link {link}: {source}")]
    LinkData {
        link: String,
        #[source]
        source: crate::nofollow::NofollowError,
    },
    #[error("package {name} {version}: no files under {}", .dir.display())]
    PackageEmpty {
        name: String,
        version: String,
        dir: PathBuf,
    },
    #[error("package: {link} does not run a package")]
    NoPackage { link: String },
    /// A section that the staging of this kind does not make.
    #[error("no section {section} in a {} backup", .kind.name())]
    NotStaged { section: SectionName, kind: Kind },
    /// A link backup larger than a restore takes.
    #[error(
        "the link's private data is over {} GiB",
        super::restore::MAX_LINK_BACKUP >> 30
    )]
    LinkTooLarge,
}

impl BackupError {
    /// The first I/O error in the chain of this error: the error itself
    /// first, then each `source`. The variants that hold one: `File`,
    /// `Stage` (its directory), `Write` (`WriteError::Io`), `Seal`, `Wal`
    /// (`StateError::Io`), `History` (`wyrm_history::store::Error::Io`, and
    /// `DbIo`: redb's I/O error), `KeyFile`, `LinkData` (the walk's
    /// `NofollowError` with an I/O source), and `SealedFile` and `LinkFile`
    /// through the error they hold.
    pub fn io_cause(&self) -> Option<&std::io::Error> {
        let mut at: Option<&(dyn std::error::Error + 'static)> = Some(self);
        while let Some(e) = at {
            if let Some(io) = e.downcast_ref::<std::io::Error>() {
                return Some(io);
            }
            at = e.source();
        }
        None
    }
}

/// Why no backup job was started ([`Control::backup_start`]). To a caller:
/// [`StartError::status`].
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error(transparent)]
    Request(#[from] RequestError),
    /// MiB the backup needs (staged once and written once) and MiB free.
    #[error(
        "the backup needs about {want:.0} MiB on the disk of data_dir, {free:.0} MiB are free"
    )]
    DiskFull { want: f64, free: f64 },
    #[error("a backup is being made; one at a time")]
    Running,
    /// A link whose data the backup would copy is being updated or restored:
    /// the refusal of `Control::link_busy`, as it is.
    #[error("{}", .0.message)]
    LinkBusy(LinkError),
}

impl StartError {
    pub fn status(&self) -> Status {
        match self {
            StartError::Request(e) => e.status(),
            StartError::DiskFull { .. } => Status::ResourceExhausted,
            StartError::Running => Status::Busy,
            StartError::LinkBusy(e) => e.status,
        }
    }
}

impl From<StartError> for LinkError {
    fn from(e: StartError) -> Self {
        match e {
            StartError::LinkBusy(e) => e,
            other => LinkError::new(other.status(), other.to_string()),
        }
    }
}

/// Why `Control::backup_now` gave no backup.
#[derive(Debug, thiserror::Error)]
pub enum NowError {
    #[error(transparent)]
    Refused(#[from] StartError),
    /// The job ran and failed: the error of the job, with its type. Its text
    /// is the job's `error`.
    #[error("{0}")]
    Failed(#[source] BackupError),
    #[error("the backup is gone")]
    Gone,
}

/// Why no part of a kept backup is given ([`Control::backup_part`]). To a
/// caller: [`PartError::status`].
#[derive(Debug, thiserror::Error)]
pub enum PartError {
    #[error("backup {0}")]
    NotFound(String),
    /// It holds secrets that never travel to another site, and the caller's
    /// authority comes from an upstream.
    #[error(
        "backup {id} holds {}: it never travels to another site. Download it on the \
         broker's own gateway, not through its upstream",
        .what.held()
    )]
    Remote { id: String, what: Exported },
    /// Not `done`: running or failed.
    #[error("backup {id} is {status}")]
    NotDone { id: String, status: JobStatus },
    #[error("len: 1 to {} bytes", MAX_PART)]
    Len,
    #[error("offset {offset}: the file has {size} bytes")]
    Offset { offset: u64, size: u64 },
    #[error(transparent)]
    File(#[from] FileError),
}

impl PartError {
    pub fn status(&self) -> Status {
        match self {
            PartError::NotFound(_) => Status::NotFound,
            PartError::Remote { .. } => Status::PermissionDenied,
            PartError::NotDone { .. } => Status::Busy,
            PartError::Len => Status::InvalidParameter,
            PartError::Offset { .. } => Status::OutOfRange,
            PartError::File(_) => Status::InternalError,
        }
    }
}

impl From<PartError> for LinkError {
    fn from(e: PartError) -> Self {
        LinkError::new(e.status(), e.to_string())
    }
}

/// `backups` in `wyrmd.json5`, and what `wyrmd` knows that the admin does not.
#[derive(Debug, Clone)]
pub struct BackupConfig {
    /// Days a backup is kept on the broker.
    pub keep_days: u32,
    /// Most MiB of kept backups; the oldest go first.
    pub max_mb: u64,
    /// Secrets may leave this broker in a backup sealed with a passphrase
    /// the caller picks (`backups.export_secrets`, default `false`; set on
    /// the host alone): the `keys` section, and link secrets and private
    /// data that open on any broker. While `false`, `keys` is refused and
    /// link secrets are sealed for this site only.
    pub export_secrets: bool,
    /// The file-store links the broker may send a kept backup through,
    /// each with the one folder backups land in (`backups.send_links`,
    /// default none: `send` is refused; set on the host alone). Only they
    /// trust the backup sender key ([`super::send`]).
    pub send_links: Vec<SendLink>,
    /// `wyrmd.json5` as read at start, as JSON with every secret masked
    /// ([`crate::secrets::mask_config`]), for the `config` section.
    pub config: Option<String>,
    /// `State::SCHEMA` of the stores other crates own: `users`, `flows`.
    pub schemas: BTreeMap<String, u32>,
}

/// One entry of `backups.send_links`: a file-store link and the folder of
/// its connections that backups are sent into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendLink {
    pub link: String,
    /// Below `<connection>/files`: plain names, relative
    /// ([`super::send::check_folder`]).
    pub folder: String,
}

impl Default for BackupConfig {
    fn default() -> Self {
        Self {
            keep_days: 7,
            max_mb: 2048,
            export_secrets: false,
            send_links: Vec::new(),
            config: None,
            schemas: BTreeMap::new(),
        }
    }
}

/// What seals the secrets of a new backup.
pub enum SealWith {
    /// No passphrase: `keys` is refused, and what holds secrets is sealed for this
    /// broker (`SealWith::how_for`).
    None,
    Passphrase(Zeroizing<Vec<u8>>),
    /// A key from this broker's `secrets.key`: restore points and
    /// pre-update backups, opened by this broker alone.
    Broker,
}

impl SealWith {
    fn how(&self) -> How {
        match self {
            SealWith::None => How::None,
            SealWith::Passphrase(_) => How::Passphrase,
            SealWith::Broker => How::Broker,
        }
    }

    /// How a backup of `chosen` sealed with this is sealed: without a
    /// passphrase, one that holds the control-plane stores (every backup of a
    /// broker) or link secrets (`links`, `data`) is sealed for this site.
    fn how_for(&self, chosen: &[SectionName]) -> How {
        match self {
            SealWith::None
                if chosen.iter().any(|c| {
                    matches!(
                        c,
                        SectionName::Control | SectionName::Links | SectionName::Data
                    )
                }) =>
            {
                How::Broker
            }
            s => s.how(),
        }
    }
}

wyrm_core::name_enum! {
    /// What a backup job is, as shown (`kind` of its node). Kept as its name in
    /// the job's `.json`.
    pub enum JobKind as "backup job kind" {
        Full => "full",
        Link => "link",
        PreUpdate => "pre-update",
        PreRestore => "pre-restore",
    }
}

wyrm_core::name_enum! {
    /// Where a backup job is. Kept as its name in the job's `.json`.
    pub enum JobStatus as "backup job status" {
        Running => "running",
        Done => "done",
        Failed => "failed",
    }
}

wyrm_core::name_enum! {
    /// Where the last `send` of a backup is (none before the first). Kept as its
    /// name in the job's `.json`, none as the empty text it was.
    pub enum SendStatus as "backup send status" {
        Sending => "sending",
        Done => "done",
        Failed => "failed",
    }
}

/// One backup to make.
pub struct BackupRequest {
    pub kind: Kind,
    /// Section names of `kind`; `control` (broker) and `settings` (link)
    /// are always made.
    pub sections: Vec<SectionName>,
    /// Broker: the links of the `links` section (`None`: all).
    pub links: Option<Vec<String>>,
    /// Link: the link.
    pub link: Option<String>,
    /// History of the last N UTC days (`None`: all of it).
    pub history_days: Option<u32>,
    pub seal: SealWith,
    /// Shown as the job's kind.
    pub label: JobKind,
    /// Never pruned (the pre-update backup of an unconfirmed update).
    pub pinned: bool,
    /// The caller's authority comes from another site (an upstream with
    /// `allow_config`, ADR 0018): this site's secrets never travel up.
    pub remote: bool,
}

/// What a request is judged for ([`Control::check_request`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Judged {
    /// A backup is made: every rule.
    Backup,
    /// Only sizes are asked for ([`Control::backup_estimate`]): nothing is
    /// made, so the rules of the section `keys` do not apply.
    Sizes,
}

/// One backup job, kept beside its file as `<file>.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub kind: JobKind,
    #[serde(default)]
    pub link: String,
    pub sections: Vec<SectionName>,
    pub status: JobStatus,
    /// 0 to 100.
    pub progress: u8,
    /// What it does now (a section name, `writing`).
    #[serde(default)]
    pub step: String,
    pub size: u64,
    pub sha256: String,
    /// Unix seconds.
    pub created: u64,
    pub expires: u64,
    #[serde(default)]
    pub error: String,
    /// File name in `data_dir/backups`.
    pub file: String,
    /// `None` in a job written before it was kept (`""`).
    #[serde(default, with = "wyrm_core::named::serde_or_empty")]
    pub sealed: Option<How>,
    #[serde(default)]
    pub by: String,
    #[serde(default)]
    pub pinned: bool,
    /// Where `send` put it, or is putting it: `<link>/<path>/<name>`.
    #[serde(default)]
    pub sent_to: String,
    /// Of the last `send`; `None` (`""`) before the first.
    #[serde(default, with = "wyrm_core::named::serde_or_empty")]
    pub send_status: Option<SendStatus>,
    /// 0 to 100.
    #[serde(default)]
    pub send_progress: u8,
    #[serde(default)]
    pub send_error: String,
}

/// The backup jobs of a broker; lives in [`Control`], outlives rebuilds.
pub struct Backups {
    jobs: Mutex<BTreeMap<String, Job>>,
    running: AtomicBool,
    /// The links whose private data the running job copies: no update,
    /// rollback or restore changes such a link meanwhile (ADR 0048 §1.9).
    copying: Mutex<BTreeSet<String>>,
    /// A backup is being sent to a file store (one at a time).
    sending: AtomicBool,
    /// Bumped on every change of a job: [`watch_backups`] publishes.
    changed: tokio::sync::watch::Sender<u64>,
    /// Files being uploaded for a restore or a link install (stage 3, 4).
    pub(super) uploads: Mutex<BTreeMap<String, super::restore::Upload>>,
}

impl Backups {
    /// Load the kept backups of `dir` (a file with its `.json`); anything
    /// half made by a broker that stopped (`.stage-*`, `*.part`) is removed.
    pub(super) fn open(dir: &Path) -> Self {
        let mut jobs = BTreeMap::new();
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let path = e.path();
            if name.starts_with(".stage-") || name.starts_with(".upload-") {
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    wyrm_core::files::discard_dir(&path);
                } else {
                    wyrm_core::files::discard(&path);
                }
            } else if name.ends_with(".part") {
                wyrm_core::files::discard(&path);
            } else if let Some(file) = name.strip_suffix(".json") {
                let read = std::fs::read(&path)
                    .ok()
                    .map(|b| serde_json::from_slice::<Job>(&b));
                if let Some(Err(e)) = &read {
                    if e.is_data() {
                        // well-formed, with a name this build does not know (a newer
                        // broker wrote it): kept on disk for that broker, not listed here
                        tracing::warn!("backup job {name}: {e}; not listed");
                        continue;
                    }
                }
                let job = read
                    .and_then(Result::ok)
                    .filter(|j| {
                        j.file == file && j.status == JobStatus::Done && dir.join(file).is_file()
                    })
                    .filter(|j| wyrm_core::keyspace::validate_segment(&j.id).is_ok());
                match job {
                    Some(mut j) => {
                        if j.send_status == Some(SendStatus::Sending) {
                            j.send_status = Some(SendStatus::Failed);
                            j.send_error = "the broker stopped while it was sent".into();
                        }
                        jobs.insert(j.id.clone(), j);
                    }
                    None => wyrm_core::files::discard(&path),
                }
            }
        }
        Self {
            jobs: Mutex::new(jobs),
            running: AtomicBool::new(false),
            copying: Mutex::default(),
            sending: AtomicBool::new(false),
            changed: tokio::sync::watch::channel(0).0,
            uploads: Mutex::default(),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Job>> {
        self.jobs.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn notify(&self) {
        self.changed.send_modify(|n| *n += 1);
    }

    /// Every job, oldest first.
    pub fn list(&self) -> Vec<Job> {
        let mut v: Vec<Job> = self.lock().values().cloned().collect();
        v.sort_by(|a, b| (a.created, &a.id).cmp(&(b.created, &b.id)));
        v
    }

    pub fn get(&self, id: &str) -> Option<Job> {
        self.lock().get(id).cloned()
    }

    pub(super) fn update(&self, id: &str, f: impl FnOnce(&mut Job)) {
        if let Some(j) = self.lock().get_mut(id) {
            f(j);
        }
        self.notify();
    }

    /// The end of a send: `f` writes its last state into the job, and the slot
    /// of `send` is given back before anyone can read that state.
    pub(super) fn sent(&self, id: &str, f: impl FnOnce(&mut Job)) {
        {
            let mut jobs = self.lock();
            if let Some(j) = jobs.get_mut(id) {
                f(j);
            }
            self.sending.store(false, Ordering::SeqCst);
        }
        self.notify();
    }

    /// Take (`true`) or give back the one slot of `send`; `false` when it
    /// was asked for and is taken.
    pub(super) fn sending(&self, on: bool) -> bool {
        if on {
            !self.sending.swap(true, Ordering::SeqCst)
        } else {
            self.sending.store(false, Ordering::SeqCst);
            true
        }
    }
}

/// The one running job: given back when it is dropped, whatever way the job
/// ends (a panic too), and a job left `running` is then `failed`.
struct RunningJob {
    ctl: Arc<Control>,
    id: Option<String>,
    /// False once [`RunningJob::finish`] gave the slot back.
    held: bool,
}

impl RunningJob {
    /// The end of the job: `f` writes its last state, and the slot and the
    /// links it copied are given back before anyone can read that state.
    /// Whoever sees the job `done` may ask for the next backup at once.
    fn finish(mut self, f: impl FnOnce(&mut Job)) {
        let b = &self.ctl.backups;
        {
            let mut jobs = b.lock();
            if let Some(j) = self.id.as_ref().and_then(|id| jobs.get_mut(id)) {
                f(j);
            }
            b.copying.lock().unwrap_or_else(|p| p.into_inner()).clear();
            b.running.store(false, Ordering::SeqCst);
            self.held = false;
        }
        b.notify();
    }
}

impl Drop for RunningJob {
    fn drop(&mut self) {
        if !self.held {
            return;
        }
        let b = &self.ctl.backups;
        b.copying.lock().unwrap_or_else(|p| p.into_inner()).clear();
        if let Some(id) = &self.id {
            b.update(id, |j| {
                if j.status == JobStatus::Running {
                    j.status = JobStatus::Failed;
                    j.step.clear();
                    j.error = "the backup stopped unexpectedly".into();
                }
            });
        }
        b.running.store(false, Ordering::SeqCst);
        b.notify();
    }
}

/// The control-plane WALs of a backup: the standby's three
/// ([`ControlStore::FOLLOWED`]) and the audit journal, which a standby keeps
/// of its own. A store's directory in the section is its
/// [`wire`](ControlStore::wire) name.
pub(super) fn wal_stores() -> &'static [ControlStore] {
    ControlStore::ALL
}

/// Key files of the `keys` section, relative to `data_dir`: the key bundle
/// of a standby ([`KeyFile`]) and the flow engine's signing key.
pub(super) fn key_files() -> Vec<&'static str> {
    let mut v = KeyFile::NAMES.to_vec();
    v.push("flows/flow.key");
    v
}

/// The audit detail of the backup `id` of `req`: what it holds and how it
/// is sealed, never the passphrase.
fn backup_detail(id: &str, req: &BackupRequest, chosen: &[SectionName]) -> String {
    let has = |s: SectionName| chosen.contains(&s);
    let exported = matches!(req.seal, SealWith::Passphrase(_));
    format!(
        "{id}: sections {}; sealed {}; keys: {}; secrets: {}{}",
        format::section_names(chosen),
        req.seal.how_for(chosen),
        has(SectionName::Keys),
        // every backup of a broker holds the users store
        exported && (has(SectionName::Control) || has(SectionName::Data)),
        req.history_days
            .map(|d| format!("; history {d} days"))
            .unwrap_or_default()
    )
}

fn id_of(secs: u64) -> String {
    iso_utc(secs)
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase()
}

fn json_map<const N: usize>(
    pairs: [(&str, serde_json::Value); N],
) -> serde_json::Map<String, serde_json::Value> {
    pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
}

/// The stage directory of one job, removed when the job ends.
pub(super) struct StageDir(pub(super) PathBuf);

impl StageDir {
    pub(super) fn new(backups: &Path) -> Result<Self, StageError> {
        let mut r = [0u8; 8];
        wyrm_core::rand::fill(&mut r).map_err(StageError::NoRandomness)?;
        let dir = backups.join(format!(".stage-{}", hex::encode(r)));
        make_private_dir(&dir)?;
        Ok(Self(dir))
    }
}

impl Drop for StageDir {
    fn drop(&mut self) {
        wyrm_core::files::discard_dir(&self.0);
    }
}

/// A directory only its owner enters (an existing one is made so too; a
/// symlink is refused): `secret::private_dir_of`.
pub(super) fn make_private_dir(dir: &Path) -> Result<(), FileError> {
    crate::secret::private_dir_of(dir)
        .map(drop)
        .map_err(|e| FileError::new(dir, e))
}

/// Puts files of one backup into its stage directory.
struct Stager<'a> {
    dir: &'a Path,
    key: Option<&'a MasterKey>,
}

impl Stager<'_> {
    fn place(&self, path: &str) -> Result<PathBuf, BackupError> {
        format::check_path(path)?;
        let p = self.dir.join(path);
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| FileError::new(d, e))?;
        }
        Ok(p)
    }

    fn key(&self, path: &str) -> Result<&MasterKey, BackupError> {
        self.key.ok_or_else(|| BackupError::NoKey {
            path: path.to_owned(),
        })
    }

    /// `bytes` as the plain file `path`.
    fn bytes(&self, path: &str, bytes: &[u8]) -> Result<Staged, BackupError> {
        let p = self.place(path)?;
        std::fs::write(&p, bytes).map_err(|e| FileError::new(&p, e))?;
        Ok(Staged {
            path: path.to_owned(),
            source: p,
            sealed: false,
            exec: false,
        })
    }

    /// `bytes` as the sealed file `path`.
    fn sealed_bytes(&self, path: &str, bytes: &[u8]) -> Result<Staged, BackupError> {
        let key = self.key(path)?;
        let p = self.place(path)?;
        let sealed = format::seal_bytes(key, path, bytes).map_err(|source| BackupError::Seal {
            path: path.to_owned(),
            source,
        })?;
        std::fs::write(&p, sealed).map_err(|e| FileError::new(&p, e))?;
        Ok(Staged {
            path: path.to_owned(),
            source: p,
            sealed: true,
            exec: false,
        })
    }

    /// The file `src` as the sealed file `path`. For files the broker owns
    /// (its keys); a link's private data is read through
    /// [`Self::sealed_from`], from a handle that followed no symlink.
    fn sealed_file(&self, path: &str, src: &Path) -> Result<Staged, BackupError> {
        let from = std::fs::File::open(src).map_err(|e| FileError::new(src, e))?;
        self.sealed_from(path, from)
            .map_err(|e| BackupError::SealedFile {
                src: src.to_owned(),
                source: Box::new(e),
            })
    }

    /// What the open file `from` holds as the sealed file `path`.
    fn sealed_from(&self, path: &str, from: std::fs::File) -> Result<Staged, BackupError> {
        let key = self.key(path)?;
        let p = self.place(path)?;
        let from = std::io::BufReader::new(from);
        let to =
            std::io::BufWriter::new(std::fs::File::create(&p).map_err(|e| FileError::new(&p, e))?);
        format::seal_stream(key, path, from, to).map_err(|source| BackupError::Seal {
            path: path.to_owned(),
            source,
        })?;
        Ok(Staged {
            path: path.to_owned(),
            source: p,
            sealed: true,
            exec: false,
        })
    }

    /// The file `src` itself as the plain file `path` (not copied: the
    /// writer fails the backup if it changes meanwhile).
    fn direct(&self, path: &str, src: PathBuf, exec: bool) -> Result<Staged, BackupError> {
        format::check_path(path)?;
        Ok(Staged {
            path: path.to_owned(),
            source: src,
            sealed: false,
            exec,
        })
    }
}

/// `true` for a link secret that is the link's identity on one broker,
/// made by that broker: its requester key and an agent's signing key. They
/// never leave the broker in a backup and are never taken from one; the
/// broker that restores a link makes new ones. (A link's token is not a
/// secret of the store: it is in no link backup at all, and in a broker
/// backup only in `keys`.) The store key is not one of them: it is the key
/// of the link's private files, which are useless without it, and travels
/// sealed beside them.
pub(super) fn broker_made_secret(name: &str) -> bool {
    name == wyrm_link_sdk::REQUESTER_KEY || name == AGENT_KEY_REF
}

/// The secrets of a link that go into a backup: all but the broker-made.
fn exported_secrets(
    all: BTreeMap<String, Zeroizing<Vec<u8>>>,
) -> BTreeMap<String, Zeroizing<Vec<u8>>> {
    all.into_iter()
        .filter(|(name, _)| !broker_made_secret(name))
        .collect()
}

/// What a link backup made by [`Control::link_backup_to`] holds.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkBackup {
    pub link: String,
    /// The link's package version (empty for a built-in driver).
    pub version: String,
    /// Bytes of the file.
    pub size: u64,
    /// SHA-256 (hex) of the file.
    pub sha256: String,
    pub sections: Vec<SectionName>,
    /// Entries of the link's private directory that were not copied:
    /// neither a regular file nor a directory (a symlink, a socket, a FIFO).
    pub skipped: u32,
}

impl Control {
    /// `data_dir/backups` (0700).
    pub fn backups_dir(&self) -> PathBuf {
        self.cfg.data_dir.join("backups")
    }

    /// The backup jobs (`sys/backups`).
    pub fn backups(&self) -> &Backups {
        &self.backups
    }

    pub(super) fn schemas(&self) -> BTreeMap<String, u32> {
        use wyrm_state::State;
        let mut m = self.cfg.backups.schemas.clone();
        m.insert("registry".into(), Registry::SCHEMA);
        m.insert("audit".into(), AuditLog::SCHEMA);
        m
    }

    /// The package a link runs (`pkg:<name>`), if any.
    fn package_of(&self, def: &LinkDef) -> Option<PackageDef> {
        let name = def.driver.strip_prefix(packages::DRIVER_PREFIX)?;
        self.registry().packages.get(name).cloned()
    }

    /// Check a request before a job is made for it: section names, links,
    /// the passphrase, what needs sealing. The canonical section list is
    /// returned (the order of the format, the always-made one included).
    /// Whoever makes a backup judges it as [`Judged::Backup`].
    fn check_request(
        &self,
        req: &BackupRequest,
        judged: Judged,
    ) -> Result<Vec<SectionName>, RequestError> {
        let all = req.kind.sections();
        if let Some(s) = req.sections.iter().find(|s| !all.contains(s)) {
            return Err(RequestError::Section {
                section: *s,
                kind: req.kind,
            });
        }
        let always = match req.kind {
            Kind::Broker => SectionName::Control,
            Kind::Link => SectionName::Settings,
        };
        let chosen: Vec<SectionName> = all
            .iter()
            .copied()
            .filter(|s| *s == always || req.sections.contains(s))
            .collect();
        if let SealWith::Passphrase(p) = &req.seal {
            if !crate::keys::long_enough(p) {
                return Err(RequestError::ShortPassphrase);
            }
        }
        let has = |s: SectionName| chosen.contains(&s);
        // Secrets leave the site only when the host said so, and never
        // towards an upstream (ADR 0048 §3.4, §4).
        let passphrase = matches!(req.seal, SealWith::Passphrase(_));
        let making = judged == Judged::Backup;
        if passphrase || (has(SectionName::Keys) && making) {
            let what = if has(SectionName::Keys) {
                Exported::Keys
            } else {
                Exported::Passphrase
            };
            if !self.cfg.backups.export_secrets {
                return Err(RequestError::ExportOff(what));
            }
            if req.remote {
                return Err(RequestError::Remote(what));
            }
        }
        let reg = self.registry();
        match req.kind {
            Kind::Broker => {
                if has(SectionName::Keys) && !passphrase && making {
                    return Err(RequestError::KeysUnsealed);
                }
                if let Some(l) = req
                    .links
                    .iter()
                    .flatten()
                    .find(|l| !reg.links.contains_key(*l))
                {
                    return Err(RequestError::NoLinkOfLinks(l.clone()));
                }
                if has(SectionName::Config) && self.cfg.backups.config.is_none() {
                    return Err(RequestError::NoConfig);
                }
            }
            Kind::Link => {
                let id = req.link.as_deref().ok_or(RequestError::LinkRequired)?;
                let def = reg
                    .links
                    .get(id)
                    .ok_or_else(|| RequestError::NoLink(id.to_owned()))?;
                if has(SectionName::Data) && def.mode == Mode::External {
                    return Err(RequestError::ExternalData);
                }
                if has(SectionName::Package) && self.package_of(def).is_none() {
                    return Err(RequestError::BuiltIn {
                        link: id.to_owned(),
                        driver: def.driver.clone(),
                    });
                }
            }
        }
        Ok(chosen)
    }

    /// Bytes each section of `req` would take, before compression. Nothing
    /// is made, so a request with `keys` that no backup may be made of is
    /// answered too.
    pub fn backup_estimate(
        &self,
        req: &BackupRequest,
    ) -> Result<BTreeMap<String, u64>, RequestError> {
        let chosen = self.check_request(req, Judged::Sizes)?;
        Ok(self.section_sizes(req, &chosen))
    }

    /// Bytes of each of the sections `chosen` of a request that was checked.
    fn section_sizes(&self, req: &BackupRequest, chosen: &[SectionName]) -> BTreeMap<String, u64> {
        let d = &self.cfg.data_dir;
        let len = |p: PathBuf| std::fs::metadata(p).map_or(0, |m| m.len());
        let files = replication::files_of(d);
        let under = |prefix: &str| -> u64 {
            files
                .iter()
                .filter(|f| f.name.starts_with(prefix))
                .map(|f| f.len)
                .sum()
        };
        let reg = self.registry();
        let link_ids: Vec<String> = match (&req.links, &req.link) {
            (_, Some(l)) => vec![l.clone()],
            (Some(l), _) => l.clone(),
            (None, None) => reg.links.keys().cloned().collect(),
        };
        let history = || -> u64 {
            let store = self.history.store();
            let days = history_days(store, req.history_days);
            let all: u64 = days.iter().map(|day| store.day_bytes(*day)).sum();
            match req.kind {
                Kind::Broker => all + len(d.join("history").join("v2").join("index.redb")),
                // a share by series, as a guide: the link's rows are read to know
                Kind::Link => {
                    let n = store.series_count().max(1) as u64;
                    let own = req.link.as_deref().map_or(0, |l| {
                        store.series_under(&link_prefix(&self.cfg.site, l)).len()
                    }) as u64;
                    all / n * own
                }
            }
        };
        let mut out = BTreeMap::new();
        for s in chosen {
            let bytes = match s {
                SectionName::Control => wal_stores()
                    .iter()
                    .map(|s| dir_bytes(&d.join(s.dir())))
                    .sum(),
                SectionName::Keys => {
                    key_files().iter().map(|f| len(d.join(f))).sum::<u64>()
                        + len(d.join("secrets.bin"))
                }
                SectionName::Dataflows => dir_bytes(&d.join("flows").join("artifacts")),
                SectionName::Storage => self.storage().map_or(0, |s| s.bytes() as u64),
                SectionName::History => history(),
                SectionName::Links => link_ids
                    .iter()
                    .map(|l| under(&format!("links/{l}/data/")) + 1024)
                    .sum(),
                SectionName::Packages => under("packages/"),
                SectionName::Config => self
                    .cfg
                    .backups
                    .config
                    .as_ref()
                    .map_or(0, |c| c.len() as u64),
                SectionName::Settings => 1024,
                SectionName::Data => under(&format!("links/{}/data/", link_ids[0])),
                SectionName::Package => reg
                    .links
                    .get(&link_ids[0])
                    .and_then(|l| self.package_of(l))
                    .map_or(0, |p| under(&format!("packages/{}/{}/", p.name, p.version))),
            };
            out.insert(s.name().to_owned(), bytes);
        }
        out
    }

    /// Make the backup of `req` at `out` (blocking; call it off the async
    /// runtime). `progress(step, percent)`. Nothing of the broker stops.
    pub(super) fn write_backup(
        &self,
        req: &BackupRequest,
        out: &Path,
        progress: &dyn Fn(&str, u8),
    ) -> Result<format::Written, BackupError> {
        let chosen = self.check_request(req, Judged::Backup)?;
        let backups = self.backups_dir();
        make_private_dir(&backups)?;
        let stage = StageDir::new(&backups)?;
        let secrets_key;
        // `how_for` decides, as for the job and the audit: without a
        // passphrase, what holds secrets is sealed for this site
        let sealing = match (&req.seal, req.seal.how_for(&chosen)) {
            (SealWith::Passphrase(p), _) => format::Sealing::Passphrase(p),
            (_, How::None) => format::Sealing::None,
            (SealWith::None | SealWith::Broker, _) => {
                secrets_key = secret::load_or_create_key(&self.cfg.data_dir.join("secrets.key"))
                    .map_err(|source| BackupError::KeyFile {
                        file: "secrets.key",
                        source,
                    })?;
                format::Sealing::Broker(&secrets_key)
            }
        };
        let (sealed, key) = sealing.start()?;
        let st = Stager {
            dir: &stage.0,
            key: key.as_ref(),
        };
        let reg = self.registry();
        let mut link = None;
        let mut sections = Vec::with_capacity(chosen.len() + 1);
        // the packages of the chosen links go with them when `packages`
        // (all of them) was not asked for
        let mut link_packages: BTreeSet<String> = BTreeSet::new();
        for (i, name) in chosen.iter().enumerate() {
            // the first half of the bar: under 50
            let pct = u8::try_from(i * 50 / chosen.len().max(1)).unwrap_or(50);
            progress(name.name(), pct);
            let s = match (req.kind, *name) {
                (Kind::Broker, SectionName::Control) => self.stage_control(&st)?,
                (Kind::Broker, SectionName::Keys) => self.stage_keys(&st)?,
                (Kind::Broker, SectionName::Dataflows) => self.stage_dataflows(&st)?,
                (Kind::Broker, SectionName::Storage) => self.stage_storage(&st)?,
                (Kind::Broker, SectionName::History) => {
                    self.stage_history(&st, req.history_days)?
                }
                (Kind::Broker, SectionName::Links) => {
                    self.stage_broker_links(&st, &reg, req, &mut link_packages)?
                }
                (Kind::Broker, SectionName::Packages) => {
                    let all: Vec<PackageDef> = reg.packages.values().cloned().collect();
                    self.stage_packages(&st, &all, false)?
                }
                (Kind::Broker, SectionName::Config) => self.stage_config(&st)?,
                (Kind::Link, section) => {
                    self.stage_link_section(&st, &reg, req, section, &mut link)?
                }
                (Kind::Broker, other) => {
                    return Err(BackupError::NotStaged {
                        section: other,
                        kind: Kind::Broker,
                    })
                }
            };
            sections.push(s);
        }
        if req.kind == Kind::Broker && !chosen.contains(&SectionName::Packages) {
            self.stage_link_packages(&st, &reg, &link_packages, &mut sections)?;
        }
        let head = Head {
            kind: req.kind,
            site: self.cfg.site.clone(),
            broker: env!("CARGO_PKG_VERSION").to_owned(),
            created: iso_utc(now_s()),
            schemas: self.schemas(),
            sealed,
            link,
        };
        progress("writing", 50);
        Ok(format::write(
            out,
            head,
            sections,
            key.as_ref(),
            |done, total| {
                let pct = 50 + (done.saturating_mul(50) / total.max(1)).min(50);
                progress("writing", u8::try_from(pct).unwrap_or(100));
            },
        )?)
    }

    /// `links` of a broker backup: the settings of each link of `req`
    /// (all of them when it names none) and, unless it is external, its
    /// private data; the packages they run are added to `link_packages`.
    fn stage_broker_links(
        &self,
        st: &Stager,
        reg: &Registry,
        req: &BackupRequest,
        link_packages: &mut BTreeSet<String>,
    ) -> Result<StagedSection, BackupError> {
        let ids: Vec<String> = match &req.links {
            Some(l) => l.clone(),
            None => reg.links.keys().cloned().collect(),
        };
        let mut s = StagedSection::new(SectionName::Links);
        for id in ids {
            let def = reg
                .links
                .get(&id)
                .ok_or_else(|| RequestError::NoLink(id.clone()))?;
            let base = format!("links/{id}");
            s.files.extend(self.stage_link_settings(st, def, &base)?);
            // an external link keeps its data on its own host
            let data = def.mode != Mode::External;
            let mut skipped = 0;
            if data {
                let (files, n) = self.stage_link_data(st, def, &base)?;
                s.files.extend(files);
                skipped = n;
            }
            if let Some(p) = self.package_of(def) {
                link_packages.insert(p.name);
            }
            s.info.insert(
                id.clone(),
                serde_json::json!({"driver": def.driver, "mode": def.mode.name(), "data": data, "skipped": skipped}),
            );
        }
        Ok(s)
    }

    /// `config`: the configuration text this broker keeps for its backups
    /// (`backups.config`).
    fn stage_config(&self, st: &Stager) -> Result<StagedSection, BackupError> {
        let text = self
            .cfg
            .backups
            .config
            .as_ref()
            .ok_or(RequestError::NoConfig)?;
        Ok(StagedSection {
            name: SectionName::Config,
            info: json_map([("restored", false.into()), ("secrets", "masked".into())]),
            files: vec![st.bytes("config/wyrmd.json", text.as_bytes())?],
        })
    }

    /// `section` of the backup of the one link of `req`; the first one
    /// fills `link`, what the manifest says of that link.
    fn stage_link_section(
        &self,
        st: &Stager,
        reg: &Registry,
        req: &BackupRequest,
        section: SectionName,
        link: &mut Option<LinkInfo>,
    ) -> Result<StagedSection, BackupError> {
        let id = req.link.as_deref().ok_or(RequestError::LinkRequired)?;
        let def = reg
            .links
            .get(id)
            .ok_or_else(|| RequestError::NoLink(id.to_owned()))?;
        let package = self.package_of(def);
        link.get_or_insert_with(|| LinkInfo {
            id: def.id.clone(),
            driver: def.driver.clone(),
            mode: def.mode,
            package: package.as_ref().map(|p| p.name.clone()).unwrap_or_default(),
            version: package
                .as_ref()
                .map(|p| p.version.clone())
                .unwrap_or_default(),
        });
        Ok(match section {
            SectionName::Settings => StagedSection {
                name: SectionName::Settings,
                info: json_map([
                    ("driver", def.driver.clone().into()),
                    ("mode", def.mode.name().into()),
                    ("rev", def.rev.into()),
                ]),
                files: self.stage_link_settings(st, def, "settings")?,
            },
            SectionName::Data => {
                let (files, skipped) = self.stage_link_data(st, def, "data")?;
                StagedSection {
                    name: SectionName::Data,
                    info: json_map([
                        ("files", (files.len().saturating_sub(1)).into()),
                        // entries that are not files: not copied
                        ("skipped", skipped.into()),
                    ]),
                    files,
                }
            }
            SectionName::Package => {
                let p = package.ok_or_else(|| BackupError::NoPackage {
                    link: id.to_owned(),
                })?;
                let mut s = self.stage_packages(st, &[p], true)?;
                s.name = SectionName::Package;
                s
            }
            SectionName::History => self.stage_link_history(st, id, req.history_days)?,
            other => {
                return Err(BackupError::NotStaged {
                    section: other,
                    kind: Kind::Link,
                })
            }
        })
    }

    /// The packages of the links a broker backup holds, when `packages`
    /// (all of them) was not asked for: one more section, in the order of
    /// the format (after `links`).
    fn stage_link_packages(
        &self,
        st: &Stager,
        reg: &Registry,
        link_packages: &BTreeSet<String>,
        sections: &mut Vec<StagedSection>,
    ) -> Result<(), BackupError> {
        let defs: Vec<PackageDef> = link_packages
            .iter()
            .filter_map(|n| reg.packages.get(n).cloned())
            .collect();
        if !defs.is_empty() {
            let mut s = self.stage_packages(st, &defs, false)?;
            s.info.insert("only_of_links".into(), true.into());
            // in the order of the format: after `links`
            let at = sections
                .iter()
                .position(|x: &StagedSection| x.name == SectionName::Config)
                .unwrap_or(sections.len());
            sections.insert(at, s);
        }
        Ok(())
    }

    /// `control`: each control-plane WAL as of one sequence number.
    fn stage_control(&self, st: &Stager) -> Result<StagedSection, BackupError> {
        let d = &self.cfg.data_dir;
        let mut s = StagedSection::new(SectionName::Control);
        for store in wal_stores() {
            let (name, dir, key_file) = (store.wire(), store.dir(), store.key_file());
            let src = d.join(dir);
            if !src.is_dir() {
                continue;
            }
            let key = secret::load_or_create_key(&d.join(key_file)).map_err(|source| {
                BackupError::KeyFile {
                    file: key_file,
                    source,
                }
            })?;
            // the copy is plain: beside the staged files, gone once it is sealed
            let dest = st.dir.join(".wal").join(name);
            let head = wyrm_state::replicate::copy_to(&src, &key, &dest).map_err(|source| {
                BackupError::Wal {
                    store: name,
                    source,
                }
            })?;
            s.info.insert(name.to_owned(), head.lsn.into());
            for e in std::fs::read_dir(&dest).map_err(|e| FileError::new(&dest, e))? {
                let e = e.map_err(|e| FileError::new(&dest, e))?;
                let file = e.file_name().to_string_lossy().into_owned();
                s.files
                    .push(st.sealed_file(&format!("control/{name}/{file}"), &e.path())?);
            }
            std::fs::remove_dir_all(&dest).map_err(|e| FileError::new(&dest, e))?;
        }
        s.files.sort_by(|a, b| a.path.cmp(&b.path));
        // what this host has read of the releases index and of the links index: a restore never
        // goes below them
        if let Ok(seen @ 1..) = crate::release::seen_sequence(d) {
            s.info
                .insert(crate::release::SEEN_NAME.to_owned(), seen.into());
        }
        if let Ok(seen @ 1..) = crate::release::links_seen(d) {
            s.info
                .insert(crate::release::LINKS_SEEN_NAME.to_owned(), seen.into());
        }
        Ok(s)
    }

    /// `keys`: the key files, `secrets.bin` and the link tokens, all sealed.
    fn stage_keys(&self, st: &Stager) -> Result<StagedSection, BackupError> {
        let d = &self.cfg.data_dir;
        let mut names: Vec<String> = key_files().into_iter().map(str::to_owned).collect();
        names.push("secrets.bin".into());
        names.extend(
            replication::files_of(d)
                .into_iter()
                .map(|f| f.name)
                .filter(|n| {
                    matches!(
                        n.split('/').collect::<Vec<_>>().as_slice(),
                        ["links", _, "token"]
                    )
                }),
        );
        let mut s = StagedSection::new(SectionName::Keys);
        for name in names {
            let src = d.join(&name);
            if !src.is_file() {
                continue;
            }
            s.files.push(st.sealed_file(&format!("keys/{name}"), &src)?);
        }
        for must in [KeyFile::CaKey, KeyFile::State, KeyFile::Secrets] {
            if !s.files.iter().any(|f| f.path == format!("keys/{must}")) {
                return Err(BackupError::KeyMissing { file: must.name() });
            }
        }
        Ok(s)
    }

    /// `dataflows`: the flow engine's artifacts. Its store is the WAL
    /// `control/flows`, which every backup holds.
    fn stage_dataflows(&self, st: &Stager) -> Result<StagedSection, BackupError> {
        let root = self.cfg.data_dir.join("flows");
        let mut found = Vec::new();
        replication::walk(&root, "artifacts", &mut found);
        let mut s = StagedSection {
            name: SectionName::Dataflows,
            info: json_map([("store", "control/flows".into())]),
            files: Vec::new(),
        };
        for f in found {
            s.files
                .push(st.direct(&format!("dataflows/{}", f.name), root.join(&f.name), false)?);
        }
        Ok(s)
    }

    /// `storage`: the whole tree at one revision, as the standby gets it,
    /// and as the JSON of the storage's own `export`.
    fn stage_storage(&self, st: &Stager) -> Result<StagedSection, BackupError> {
        let store = self.storage().ok_or(BackupError::StorageClosed)?;
        // epoch 0 is never the store's: the answer is the whole tree
        let tree = store.changes_since(0, 0, 1);
        let bytes = wyrm_core::codec::to_vec(&replication::changes_value(&tree))
            .map_err(BackupError::StorageEncode)?;
        let mut s = StagedSection {
            name: SectionName::Storage,
            info: json_map([("rev", tree.rev.into()), ("nodes", tree.put.len().into())]),
            files: vec![st.bytes("storage/tree.cbor", &bytes)?],
        };
        // the JSON is a copy for people; `tree.cbor` is what a restore reads. One that is
        // not made is said in the section (and the log), never left out without a word.
        match wyrm_storage::json::export("", &tree.put, 256 << 20) {
            Ok(text) => s
                .files
                .push(st.bytes("storage/export.json", text.as_bytes())?),
            Err(e) => {
                tracing::warn!("backup: storage/export.json not made: {e}");
                s.info.insert("export_json".into(), e.to_string().into());
            }
        }
        Ok(s)
    }

    /// `history`: the day files of the range, then the index, each a copy
    /// from inside one read transaction.
    fn stage_history(&self, st: &Stager, days: Option<u32>) -> Result<StagedSection, BackupError> {
        let store = self.history.store();
        let chosen = history_days(store, days);
        let mut s = StagedSection::new(SectionName::History);
        let mut rows = 0u64;
        let mut names = Vec::new();
        for day in chosen {
            let name = wyrm_history::time::day_name(day);
            // the store's own layout under `history/v2` (ADR 0053)
            let path = format!("history/v2/days/{name}.redb");
            let dest = st.place(&path)?;
            match store.copy_day(day, &dest).map_err(BackupError::History)? {
                Some(n) => rows += n,
                None => continue,
            }
            names.push(serde_json::Value::from(name));
            s.files.push(st.direct(&path, dest, false)?);
        }
        let dest = st.place("history/v2/index.redb")?;
        store.copy_index(&dest).map_err(BackupError::History)?;
        s.files
            .push(st.direct("history/v2/index.redb", dest, false)?);
        s.info = json_map([
            ("days", names.into()),
            ("rows", rows.into()),
            ("store", store.id().into()),
        ]);
        Ok(s)
    }

    /// A link's definition as `<base>/link.cbor`, without its token hash
    /// (a restored link gets a token of its own).
    fn stage_link_settings(
        &self,
        st: &Stager,
        def: &LinkDef,
        base: &str,
    ) -> Result<Vec<Staged>, BackupError> {
        let mut def = def.clone();
        def.token_hash.clear();
        let bytes = minicbor::to_vec(&def).map_err(|source| BackupError::LinkEncode {
            link: def.id.clone(),
            source,
        })?;
        Ok(vec![st.bytes(&format!("{base}/link.cbor"), &bytes)?])
    }

    /// A link's secrets as `<base>/secrets` and the files of its private
    /// directory as `<base>/files/**`, all sealed; and how many entries of
    /// the directory were skipped (symlinks, sockets, FIFOs: not files).
    ///
    /// The link may be running and owns that directory, so nothing is read
    /// through a path: every file is sealed from the handle the walk opened
    /// without following a symlink ([`crate::nofollow`]). No file of the
    /// broker's can be drawn into a backup by a link that plants a symlink
    /// or swaps a directory while it is copied.
    fn stage_link_data(
        &self,
        st: &Stager,
        def: &LinkDef,
        base: &str,
    ) -> Result<(Vec<Staged>, u32), BackupError> {
        let secrets = Zeroizing::new(
            wyrm_core::codec::to_vec(&Value::Map(
                exported_secrets(self.secrets.for_link(&def.id))
                    .into_iter()
                    .map(|(k, v)| (k, Value::Bytes(v.to_vec())))
                    .collect(),
            ))
            .map_err(|source| BackupError::SecretsEncode {
                link: def.id.clone(),
                source,
            })?,
        );
        let mut out = vec![st.sealed_bytes(&format!("{base}/secrets"), &secrets)?];
        let data = self.cfg.data_dir.join("links").join(&def.id).join("data");
        let rules = crate::nofollow::Rules {
            scratch: &replication::skipped,
            max_files: replication::MAX_FILES,
        };
        // both ends keep their type: the walk's own refusal, and the error of a
        // file that was not staged, which the walk ends with as it is
        let walked = crate::nofollow::walk_files(&data, &rules, &mut |rel, file, _| {
            out.push(st.sealed_from(&format!("{base}/files/{rel}"), file)?);
            Ok(())
        });
        let link = def.id.clone();
        match walked {
            Ok(seen) => Ok((out, seen.skipped)),
            Err(crate::nofollow::WalkError::Walk(source)) => {
                Err(BackupError::LinkData { link, source })
            }
            Err(crate::nofollow::WalkError::Emit(source)) => Err(BackupError::LinkFile {
                link,
                source: Box::new(source),
            }),
        }
    }

    /// Packages as `packages/<name>/files/**`, or the one of a link backup
    /// as `package/files/**` (`single`): the files of the installed
    /// directory, `wyrm-link.json` among them. No record of the registry
    /// goes with them: a restore builds it from the files, through the
    /// validator of every install.
    fn stage_packages(
        &self,
        st: &Stager,
        defs: &[PackageDef],
        single: bool,
    ) -> Result<StagedSection, BackupError> {
        let root = self.packages_root();
        let files = replication::files_of(&self.cfg.data_dir);
        let mut s = StagedSection::new(SectionName::Packages);
        for def in defs {
            let base = if single {
                "package".to_owned()
            } else {
                format!("packages/{}", def.name)
            };
            let prefix = format!("packages/{}/{}/", def.name, def.version);
            let mut n = 0;
            for f in files.iter().filter(|f| f.name.starts_with(&prefix)) {
                let rel = &f.name[prefix.len()..];
                let src = packages::dir(&root, def).join(rel);
                s.files
                    .push(st.direct(&format!("{base}/files/{rel}"), src, f.exec)?);
                n += 1;
            }
            if n == 0 {
                return Err(BackupError::PackageEmpty {
                    name: def.name.clone(),
                    version: def.version.clone(),
                    dir: packages::dir(&root, def),
                });
            }
            s.info.insert(
                def.name.clone(),
                serde_json::json!({"version": def.version, "kind": def.kind.name(), "sha256": def.sha256}),
            );
        }
        Ok(s)
    }

    /// A link backup's `history`: the rows of the link's points in pages
    /// `history/rows-<n>.cbor`, each an array of `[key below the link, t, v, q]`.
    fn stage_link_history(
        &self,
        st: &Stager,
        id: &str,
        days: Option<u32>,
    ) -> Result<StagedSection, BackupError> {
        let store = self.history.store();
        let prefix = link_prefix(&self.cfg.site, id);
        let from = match days {
            Some(n) => {
                let today = (wyrm_core::clock::now_us() / US_PER_DAY) as i64;
                ((today - i64::from(n.max(1)) + 1).max(0) as u64) * US_PER_DAY
            }
            None => 0,
        };
        let mut s = StagedSection::new(SectionName::History);
        let mut page: Vec<Value> = Vec::new();
        let mut total = 0u64;
        let flush = |page: &mut Vec<Value>, s: &mut StagedSection| -> Result<(), BackupError> {
            if page.is_empty() {
                return Ok(());
            }
            let bytes = wyrm_core::codec::to_vec(&Value::Array(std::mem::take(page)))
                .map_err(BackupError::HistoryEncode)?;
            let path = format!("history/rows-{:05}.cbor", s.files.len());
            s.files.push(st.bytes(&path, &bytes)?);
            Ok(())
        };
        let series = store.series_under(&prefix);
        for (key, sid) in &series {
            let rel = key[prefix.len()..].to_owned();
            let mut rows = Vec::new();
            store
                .scan(*sid, from, u64::MAX, |r| {
                    rows.push(r);
                    true
                })
                .map_err(BackupError::History)?;
            for r in rows {
                page.push(Value::Array(vec![
                    Value::from(rel.clone()),
                    Value::UInt(r.t),
                    r.v,
                    Value::UInt(r.q.code().into()),
                ]));
                total += 1;
                if page.len() >= LINK_HISTORY_PAGE {
                    flush(&mut page, &mut s)?;
                }
            }
        }
        flush(&mut page, &mut s)?;
        s.info = json_map([("rows", total.into()), ("series", series.len().into())]);
        Ok(s)
    }

    /// A backup of the link `id` **without history** at `path`: its
    /// settings, its private data and secrets, and its package when it runs
    /// one. Sealed for this broker (a key from `secrets.key`), so it needs
    /// no passphrase and no `backups.export_secrets`, and only this broker
    /// opens it. Blocking: call it off the async runtime. The link is not
    /// stopped. `path` is written whole or not at all (`<path>.part`
    /// meanwhile); its directory must exist.
    pub fn link_backup_to(&self, id: &str, path: &Path) -> Result<LinkBackup, BackupError> {
        self.link_backup_with(id, path, true)
    }

    /// A restore point of the link `id` at `path` (ADR 0048 §1.3, §3.5):
    /// [`Self::link_backup_to`] without the package. A restore point gives
    /// a link its private data and secrets back; the package it ran is kept
    /// as the package's `previous` version (§1.4), not once more per link.
    pub fn link_restore_point_to(&self, id: &str, path: &Path) -> Result<LinkBackup, BackupError> {
        self.link_backup_with(id, path, false)
    }

    fn link_backup_with(
        &self,
        id: &str,
        path: &Path,
        with_package: bool,
    ) -> Result<LinkBackup, BackupError> {
        let def = self
            .registry()
            .links
            .get(id)
            .cloned()
            .ok_or_else(|| RequestError::NoLink(id.to_owned()))?;
        let mut sections = vec![SectionName::Settings];
        if def.mode != Mode::External {
            sections.push(SectionName::Data);
        }
        let package = self.package_of(&def);
        if package.is_some() && with_package {
            sections.push(SectionName::Package);
        }
        let req = BackupRequest {
            kind: Kind::Link,
            sections: sections.clone(),
            links: None,
            link: Some(id.to_owned()),
            history_days: None,
            seal: SealWith::Broker,
            label: JobKind::Link,
            pinned: false,
            remote: false,
        };
        let w = self.write_backup(&req, path, &|_, _| {})?;
        // what the reader of a link backup takes: a larger one would be a
        // restore point that cannot be applied
        if w.manifest.size() > super::restore::MAX_LINK_BACKUP {
            wyrm_core::files::discard(path);
            return Err(BackupError::LinkTooLarge);
        }
        let skipped = w
            .manifest
            .section(SectionName::Data)
            .and_then(|s| {
                serde_json::from_value::<DataInfo>(serde_json::Value::Object(s.info.clone())).ok()
            })
            .map_or(0, |i| u32::try_from(i.skipped).unwrap_or(u32::MAX));
        Ok(LinkBackup {
            link: id.to_owned(),
            version: package.map(|p| p.version).unwrap_or_default(),
            size: w.size,
            sha256: w.sha256,
            sections,
            skipped,
        })
    }

    /// Remove kept backups past `expires` and, oldest first, those beyond
    /// `max_mb` and [`MAX_JOBS`]; never a pinned one, the running one or
    /// the newest. Returns the ids removed.
    pub fn prune_backups(&self) -> Vec<String> {
        let now = now_s();
        let max = self.cfg.backups.max_mb.saturating_mul(1 << 20);
        let jobs = self.backups.list();
        let newest = jobs
            .iter()
            .filter(|j| j.status == JobStatus::Done)
            .map(|j| j.id.clone())
            .next_back();
        let mut total: u64 = jobs.iter().map(|j| j.size).sum();
        let mut count = jobs.len();
        let mut gone = Vec::new();
        for j in &jobs {
            if j.status == JobStatus::Running
                || j.pinned
                || j.send_status == Some(SendStatus::Sending)
            {
                continue;
            }
            let failed_old = j.status == JobStatus::Failed && j.created + 86_400 < now;
            let expired = j.expires <= now;
            let over = (total > max || count > MAX_JOBS) && Some(&j.id) != newest.as_ref();
            if expired || over || failed_old {
                if let Err(e) = self.drop_backup(&j.id) {
                    warn!(backup = %j.id, "not pruned, its files stay: {e}");
                    continue;
                }
                total = total.saturating_sub(j.size);
                count -= 1;
                gone.push(j.id.clone());
            }
        }
        if !gone.is_empty() {
            info!(removed = ?gone, "backups pruned");
        }
        gone
    }

    /// Write the record of a kept backup beside its file (`<file>.json`).
    pub(super) fn save_job(&self, j: &Job) {
        let side = self.backups_dir().join(format!("{}.json", j.file));
        let saved = serde_json::to_vec_pretty(j)
            .map_err(|e| e.to_string())
            .and_then(|b| secret::write_private(&side, &b).map_err(|e| e.to_string()));
        if let Err(e) = saved {
            warn!(backup = %j.id, "the record of the backup is not saved: {e}");
        }
    }

    /// Remove a job's files, then forget it. `Err`: a file stays, and so does the
    /// job (listed, and tried again by the next prune); the archive goes first,
    /// its record last, so a record never names an archive that is gone.
    fn drop_backup(&self, id: &str) -> Result<Option<Job>, FileError> {
        let Some(file) = self.backups.lock().get(id).map(|j| j.file.clone()) else {
            return Ok(None);
        };
        if !file.is_empty() {
            let dir = self.backups_dir();
            for p in [dir.join(&file), dir.join(format!("{file}.json"))] {
                std::fs::remove_file(&p)
                    .or_else(wyrm_core::files::gone_ok)
                    .map_err(|e| FileError::new(&p, e))?;
            }
        }
        let job = self.backups.lock().remove(id);
        self.backups.notify();
        Ok(job)
    }

    /// The `busy` of an operation that would change one of `links` while
    /// the running backup copies its private data.
    pub(super) fn backup_copies(&self, links: &[String]) -> Option<LinkError> {
        let copying = self
            .backups
            .copying
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let l = links.iter().find(|l| copying.contains(*l))?;
        Some(LinkError::new(
            Status::Busy,
            format!("a backup is copying the data of link {l}; try again when it is made"),
        ))
    }

    /// Start the job of `req`; `Err(busy)` while another runs. The id of
    /// the new job is returned at once.
    pub fn backup_start(
        self: &Arc<Self>,
        req: BackupRequest,
        sub: &str,
    ) -> Result<String, StartError> {
        let (id, run) = self.backup_launch(req, sub)?;
        // the job keeps what failed, as text: nobody waits for the typed error
        tokio::task::spawn_blocking(run);
        Ok(id)
    }

    /// Make the backup of `req` as a job and wait for it (blocking: call
    /// it off the async runtime). `Err` when it is refused or fails; a job
    /// that failed gives its error with its type ([`NowError::Failed`]), the
    /// job keeps its text.
    pub(super) fn backup_now(
        self: &Arc<Self>,
        req: BackupRequest,
        sub: &str,
    ) -> Result<Job, NowError> {
        let (id, run) = self.backup_launch(req, sub)?;
        run().map_err(NowError::Failed)?;
        self.backups
            .get(&id)
            .filter(|j| j.status == JobStatus::Done)
            .ok_or(NowError::Gone)
    }

    /// [`Control::backup_now`] for a test that wants the id of the job.
    #[cfg(test)]
    fn backup_waited(
        self: &Arc<Self>,
        req: BackupRequest,
        sub: &str,
    ) -> Result<String, StartError> {
        let (id, run) = self.backup_launch(req, sub)?;
        // the job keeps the error, and the test reads the job
        if let Err(e) = run() {
            tracing::debug!(backup = %id, "backup failed: {e}");
        }
        Ok(id)
    }

    /// The links whose private data the backup of `req` copies.
    fn copied_links(&self, req: &BackupRequest, chosen: &[SectionName]) -> BTreeSet<String> {
        let has_section = |s: SectionName| chosen.contains(&s);
        match req.kind {
            Kind::Link if has_section(SectionName::Data) => req.link.iter().cloned().collect(),
            Kind::Broker if has_section(SectionName::Links) => match &req.links {
                Some(l) => l.iter().cloned().collect(),
                None => self.registry().links.keys().cloned().collect(),
            },
            _ => BTreeSet::new(),
        }
    }

    /// The record of the new job `id` of `req`, running, made at `now`
    /// into `file`.
    fn new_job(
        &self,
        req: &BackupRequest,
        chosen: &[SectionName],
        id: &str,
        file: &str,
        sub: &str,
        now: u64,
    ) -> Job {
        Job {
            id: id.to_owned(),
            kind: req.label,
            link: req.link.clone().unwrap_or_default(),
            sections: chosen.to_vec(),
            status: JobStatus::Running,
            progress: 0,
            step: String::new(),
            size: 0,
            sha256: String::new(),
            created: now,
            expires: now + u64::from(self.cfg.backups.keep_days.max(1)) * 86_400,
            error: String::new(),
            file: file.to_owned(),
            sealed: Some(req.seal.how_for(chosen)),
            by: sub.to_owned(),
            pinned: req.pinned,
            sent_to: String::new(),
            send_status: None,
            send_progress: 0,
            send_error: String::new(),
        }
    }

    /// Check `req`, take the slot and record the new job; the job itself is
    /// the returned closure, run once by the caller (on a blocking thread).
    /// It gives the error of a backup that failed with its type.
    fn backup_launch(
        self: &Arc<Self>,
        req: BackupRequest,
        sub: &str,
    ) -> Result<
        (
            String,
            impl FnOnce() -> Result<(), BackupError> + Send + 'static,
        ),
        StartError,
    > {
        // judged once: the sizes are those of the sections this check chose
        let chosen = self.check_request(&req, Judged::Backup)?;
        let need: u64 = self.section_sizes(&req, &chosen).values().sum();
        if let Some(free) = disk_free_mib(&self.cfg.data_dir) {
            // staged once and written once
            let want = (need.saturating_mul(2) + KEEP_FREE) as f64 / f64::from(1 << 20);
            if free < want {
                return Err(StartError::DiskFull { want, free });
            }
        }
        if self.backups.running.swap(true, Ordering::SeqCst) {
            return Err(StartError::Running);
        }
        let mut running = RunningJob {
            ctl: self.clone(),
            id: None,
            held: true,
        };
        // The links whose private data this job copies: shown first, then
        // looked, so either this job sees an operation on one of them or
        // the operation sees this job.
        let copies = self.copied_links(&req, &chosen);
        *self
            .backups
            .copying
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = copies.clone();
        if let Some(e) = copies.iter().find_map(|l| self.link_busy(l)) {
            return Err(StartError::LinkBusy(e));
        }
        let now = now_s();
        let (id, file) = {
            let mut jobs = self.backups.lock();
            let mut id = id_of(now);
            let mut n = 1;
            while jobs.contains_key(&id) {
                n += 1;
                id = format!("{}-{n}", id_of(now));
            }
            let file = match &req.link {
                Some(l) => format!("{}-{l}-{id}.{}", self.cfg.site, req.kind.extension()),
                None => format!("{}-{id}.{}", self.cfg.site, req.kind.extension()),
            };
            jobs.insert(
                id.clone(),
                self.new_job(&req, &chosen, &id, &file, sub, now),
            );
            (id, file)
        };
        running.id = Some(id.clone());
        self.backups.notify();
        let (op, key) = match &req.link {
            Some(l) => (AuditOp::LinkBackup, l.clone()),
            None => (AuditOp::BackupCreate, id.clone()),
        };
        // the request as it is audited: never the passphrase
        if matches!(req.seal, SealWith::Passphrase(_)) {
            warn!(
                backup = %id, by = sub, keys = chosen.contains(&SectionName::Keys),
                "a backup with secrets sealed by a passphrase is being made: with that \
                 passphrase it opens anywhere (backups.export_secrets)"
            );
        }
        let detail = backup_detail(&id, &req, &chosen);
        self.record(sub, op, &key, Status::Ok, &detail);
        let ctl = self.clone();
        let (sub, job_id) = (sub.to_owned(), id.clone());
        let run = move || {
            let out = ctl.backups_dir().join(&file);
            let r = ctl.write_backup(&req, &out, &|step, pct| {
                ctl.backups.update(&job_id, |j| {
                    j.step = step.to_owned();
                    j.progress = pct.min(99);
                });
            });
            // the passphrase goes with the request
            drop(req);
            let made = match r {
                Ok(w) => {
                    running.finish(|j| {
                        j.status = JobStatus::Done;
                        j.progress = 100;
                        j.step.clear();
                        j.size = w.size;
                        j.sha256 = w.sha256.clone();
                    });
                    if let Some(j) = ctl.backups.get(&job_id) {
                        ctl.save_job(&j);
                    }
                    info!(backup = %job_id, size = w.size, "backup made");
                    Ok(())
                }
                Err(e) => {
                    // as text for the log, the audit journal, the job's record
                    let text = e.to_string();
                    warn!(backup = %job_id, "backup failed: {text}");
                    wyrm_core::files::discard(&out);
                    ctl.record(
                        &sub,
                        op,
                        &key,
                        Status::InternalError,
                        &format!("{job_id}: {text}"),
                    );
                    running.finish(|j| {
                        j.status = JobStatus::Failed;
                        j.step.clear();
                        j.error = text;
                    });
                    Err(e)
                }
            };
            ctl.prune_backups();
            ctl.backups.notify();
            made
        };
        Ok((id, run))
    }

    /// One part of a finished backup's file: `(bytes, total size)`.
    pub fn backup_part(
        &self,
        id: &str,
        offset: u64,
        len: u64,
    ) -> Result<(Vec<u8>, u64), PartError> {
        use std::io::{Read, Seek, SeekFrom};
        let job = self
            .backups
            .get(id)
            .ok_or_else(|| PartError::NotFound(id.to_owned()))?;
        if job.status != JobStatus::Done {
            return Err(PartError::NotDone {
                id: id.to_owned(),
                status: job.status,
            });
        }
        if len == 0 || len > MAX_PART {
            return Err(PartError::Len);
        }
        if offset > job.size {
            return Err(PartError::Offset {
                offset,
                size: job.size,
            });
        }
        let path = self.backups_dir().join(&job.file);
        let internal = |e: std::io::Error| FileError::new(&path, e);
        let mut f = std::fs::File::open(&path).map_err(internal)?;
        f.seek(SeekFrom::Start(offset)).map_err(internal)?;
        let want = len.min(job.size - offset) as usize;
        let mut data = vec![0u8; want];
        f.read_exact(&mut data).map_err(internal)?;
        Ok((data, job.size))
    }
}

/// Rows in one page of a link backup's history.
const LINK_HISTORY_PAGE: usize = 20_000;
const US_PER_DAY: u64 = 86_400_000_000;

/// `wy/<site>/downstream/<link>/`: the keys of a link's points.
pub(super) fn link_prefix(site: &str, link: &str) -> String {
    format!("wy/{site}/downstream/{link}/")
}

/// The days of the store a backup of the last `days` UTC days holds
/// (`None`: every day).
fn history_days(store: &wyrm_history::Store, days: Option<u32>) -> Vec<i64> {
    let all = store.days();
    match days {
        None => all,
        Some(n) => {
            let today = (wyrm_core::clock::now_us() / US_PER_DAY) as i64;
            let first = today - i64::from(n.max(1)) + 1;
            all.into_iter().filter(|d| *d >= first).collect()
        }
    }
}

/// What a broker backup holds: `sys/backups ▸ estimate`, and `create` with its sealing.
#[derive(Args, Default)]
pub(super) struct BrokerBackup {
    #[param(
        choice,
        display = "Sections",
        desc = format!("Of: {}", format::section_names(Kind::Broker.sections()))
    )]
    pub sections: Option<Vec<SectionName>>,
    #[param(display = "Links", desc = "Links of the section links; empty: all")]
    pub links: Option<Vec<String>>,
    #[param(
        display = "History days",
        desc = "History of the last N days (UTC); empty: all of it"
    )]
    pub history_days: Option<u32>,
}

/// `sys/backups ▸ create`.
#[derive(Args, Default)]
pub(super) struct Create {
    #[param(flatten)]
    pub what: BrokerBackup,
    #[param(flatten)]
    pub seal: Passphrase,
}

/// The passphrase a backup is sealed with.
#[derive(Args, Default)]
pub(super) struct Passphrase {
    #[param(
        display = "Passphrase",
        secret,
        nonempty,
        desc = format!(
            "At least {} characters; only with backups.export_secrets. Without it, link secrets are sealed for this site",
            crate::keys::MIN_PASSPHRASE
        )
    )]
    pub passphrase: Option<Secret>,
}

/// `sys/links/<id> ▸ backup`.
#[derive(Args, Default)]
pub(super) struct BackupLink {
    #[param(
        choice,
        display = "Sections",
        desc = format!("Of: {}", format::section_names(Kind::Link.sections()))
    )]
    pub sections: Option<Vec<SectionName>>,
    #[param(
        display = "History days",
        desc = "History of the last N days (UTC); empty: all of it"
    )]
    pub history_days: Option<u32>,
    #[param(flatten)]
    pub seal: Passphrase,
}

/// `sys/backups/<id> ▸ download_part`.
#[derive(Args)]
pub(super) struct DownloadPart {
    #[param(display = "Offset (bytes)")]
    pub offset: u64,
    #[param(display = "Length (bytes)", desc = "default 4 MiB, at most 16 MiB")]
    pub length: Option<u64>,
}

/// A passphrase argument as the bytes a backup is sealed or opened with.
pub(super) fn passphrase_bytes(p: Option<Secret>) -> Option<Zeroizing<Vec<u8>>> {
    p.map(|p| Zeroizing::new(p.expose().to_vec()))
}

/// The request of `create` / `estimate` (broker).
pub(super) fn broker_request(what: BrokerBackup, seal: Passphrase, remote: bool) -> BackupRequest {
    BackupRequest {
        kind: Kind::Broker,
        sections: what.sections.unwrap_or_default(),
        links: what.links,
        link: None,
        // 0 days is all of it, as an empty field
        history_days: what.history_days.filter(|n| *n != 0),
        seal: match passphrase_bytes(seal.passphrase) {
            Some(p) => SealWith::Passphrase(p),
            None => SealWith::None,
        },
        label: JobKind::Full,
        pinned: false,
        remote,
    }
}

/// The request of `backup` of the link `link`.
pub(super) fn link_request(a: BackupLink, link: &str, remote: bool) -> BackupRequest {
    BackupRequest {
        kind: Kind::Link,
        sections: a.sections.unwrap_or_default(),
        links: None,
        link: Some(link.to_owned()),
        history_days: a.history_days.filter(|n| *n != 0),
        seal: match passphrase_bytes(a.seal.passphrase) {
            Some(p) => SealWith::Passphrase(p),
            None => SealWith::None,
        },
        label: JobKind::Link,
        pinned: false,
        remote,
    }
}

/// The `backup` action of a link node (`sys/links/<id>`).
pub(super) fn link_backup_action() -> ActionMeta {
    BackupLink::action()
        .display("Back up")
        .result(ActionResult::Type(TypeCode::Map))
        .level(Perm::Config)
}

/// `sys/backups` and its actions.
pub(super) async fn declare(ctx: &LinkCtx, ctl: &Control) -> wyrm_link_sdk::Result<()> {
    ctx.declare_node(
        "backups",
        NodeMeta::folder()
            .attr("keep_days", u64::from(ctl.cfg.backups.keep_days))
            .attr("max_mb", ctl.cfg.backups.max_mb)
            .attr("export_secrets", ctl.cfg.backups.export_secrets)
            .attr(
                "send_links",
                Value::Array(
                    ctl.cfg
                        .backups
                        .send_links
                        .iter()
                        .map(|l| {
                            Value::Map(BTreeMap::from([
                                ("link".to_owned(), Value::from(l.link.clone())),
                                ("folder".to_owned(), Value::from(l.folder.clone())),
                            ]))
                        })
                        .collect(),
                ),
            )
            .attr(
                "sections",
                Value::Array(
                    format::BROKER_SECTIONS
                        .iter()
                        .map(|s| Value::from(s.name()))
                        .collect(),
                ),
            ),
    )
    .await?;
    ctx.declare_action(
        "backups",
        "create",
        Create::action()
            .display("Back up")
            .group(GROUP_NEW)
            .result(ActionResult::Type(TypeCode::Map))
            .level(Perm::Config),
    )
    .await?;
    ctx.declare_action(
        "backups",
        "estimate",
        BrokerBackup::action()
            .display("Estimate")
            .result(ActionResult::Type(TypeCode::Map))
            .level(Perm::Config),
    )
    .await?;
    super::restore::declare(ctx).await
}

fn job_node(j: &Job) -> NodeMeta {
    let mut n = NodeMeta::folder()
        .is("wy:backup")
        .attr("kind", j.kind.name())
        .attr("name", j.file.as_str())
        .attr(
            "sections",
            Value::Array(j.sections.iter().map(|s| Value::from(s.name())).collect()),
        )
        .attr("sealed", j.sealed.map_or("", How::name))
        .attr("by", j.by.as_str());
    if !j.link.is_empty() {
        n = n.attr("link", j.link.as_str());
    }
    n
}

wyrm_core::name_enum! {
    /// The text values of a backup's node.
    enum JobText as "backup job text" without codec {
        Status => "status",
        Step => "step",
        Sha256 => "sha256",
        Created => "created",
        Expires => "expires",
        Error => "error",
        SentTo => "sent_to",
        SendStatus => "send_status",
        SendError => "send_error",
    }
}

wyrm_core::name_enum! {
    /// The values of a backup's node in percent.
    enum JobPercent as "backup job progress" without codec {
        Progress => "progress",
        SendProgress => "send_progress",
    }
}

async fn declare_job(ctx: &LinkCtx, j: &Job) -> wyrm_link_sdk::Result<()> {
    let path = format!("backups/{}", j.id);
    ctx.declare_node(&path, job_node(j)).await?;
    for name in JobText::ALL {
        ctx.declare_node(&format!("{path}/{name}"), NodeMeta::leaf(TypeCode::String))
            .await?;
    }
    for name in JobPercent::ALL {
        ctx.declare_node(&format!("{path}/{name}"), NodeMeta::number().unit("%"))
            .await?;
    }
    ctx.declare_node(&format!("{path}/size"), NodeMeta::number().unit("B"))
        .await?;
    ctx.declare_action(
        &path,
        "download_part",
        DownloadPart::action()
            .display("Download part")
            .result(ActionResult::Type(TypeCode::Map))
            .timeout_ms(60_000)
            .level(Perm::Config),
    )
    .await?;
    ctx.declare_action(
        &path,
        "remove",
        <()>::action()
            .display("Remove")
            .group(GROUP_EDIT)
            .level(Perm::Config),
    )
    .await?;
    super::send::declare(ctx, &path).await
}

async fn publish_job(ctx: &LinkCtx, j: &Job) -> wyrm_link_sdk::Result<()> {
    let path = format!("backups/{}", j.id);
    let t = now_us();
    let text = [
        (JobText::Status, j.status.name().to_owned()),
        (JobText::Step, j.step.clone()),
        (JobText::Sha256, j.sha256.clone()),
        (JobText::Created, iso_utc(j.created)),
        (JobText::Expires, iso_utc(j.expires)),
        (JobText::Error, j.error.clone()),
        (JobText::SentTo, j.sent_to.clone()),
        (
            JobText::SendStatus,
            j.send_status.map_or("", SendStatus::name).to_owned(),
        ),
        (JobText::SendError, j.send_error.clone()),
    ];
    for (name, v) in text {
        ctx.update(&format!("{path}/{name}"), Value::Str(v), Quality::Good, t)
            .await?;
    }
    for (name, v) in [
        (JobPercent::Progress, j.progress),
        (JobPercent::SendProgress, j.send_progress),
    ] {
        ctx.update(
            &format!("{path}/{name}"),
            Value::UInt(v.into()),
            Quality::Good,
            t,
        )
        .await?;
    }
    ctx.update(
        &format!("{path}/size"),
        Value::UInt(j.size),
        Quality::Good,
        t,
    )
    .await
}

/// Shows the jobs under `sys/backups` for as long as this router runs:
/// declares each, publishes its values when they move, removes the nodes
/// of removed ones; prunes kept backups every ten minutes.
pub(super) async fn watch_backups(ctl: Arc<Control>, ctx: LinkCtx) {
    let mut rx = ctl.backups.changed.subscribe();
    let mut shown: BTreeMap<String, Job> = BTreeMap::new();
    let mut prune = tokio::time::interval(PRUNE_EVERY);
    loop {
        let now: BTreeMap<String, Job> = ctl
            .backups
            .list()
            .into_iter()
            .map(|j| (j.id.clone(), j))
            .collect();
        for (id, j) in &now {
            let old = shown.get(id);
            if old == Some(j) {
                continue;
            }
            let r = async {
                if old.is_none() {
                    declare_job(&ctx, j).await?;
                }
                publish_job(&ctx, j).await
            }
            .await;
            if let Err(e) = r {
                debug!(backup = %id, "sys/backups: {e}");
            }
        }
        for id in shown.keys().filter(|id| !now.contains_key(*id)) {
            if let Err(e) = ctx.remove_node(&format!("backups/{id}")).await {
                debug!(backup = %id, "sys/backups: {e}");
            }
        }
        shown = now;
        tokio::select! {
            r = rx.changed() => {
                if r.is_err() {
                    return;
                }
                // a running job moves often: publish at most five times a second
                tokio::time::sleep(Duration::from_millis(200)).await;
                rx.borrow_and_update();
            }
            _ = prune.tick() => {
                let ctl = ctl.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    ctl.prune_backups();
                    ctl.drop_stale_uploads();
                })
                .await;
            }
        }
    }
}

/// Show a job that just started, before its id is answered: the caller
/// can use `sys/backups/<id>` at once (the watcher keeps it up to date).
pub(super) async fn show_job(ctx: &LinkCtx, ctl: &Control, id: &str) {
    let Some(j) = ctl.backups.get(id) else {
        return;
    };
    let r = async {
        declare_job(ctx, &j).await?;
        publish_job(ctx, &j).await
    }
    .await;
    if let Err(e) = r {
        debug!(backup = %id, "sys/backups: {e}");
    }
}

/// May the caller have the bytes of the backup `job`? A backup that holds
/// this site's keys, or secrets sealed with a passphrase (it opens anywhere
/// with it), never travels to another site, whoever made it: a caller whose
/// authority comes from an upstream (`remote`) is refused (ADR 0048 §3.4,
/// §4). One sealed for this broker, or without secrets, opens nowhere else
/// and may go.
fn may_download(job: &Job, remote: bool) -> Result<(), PartError> {
    let keys = job.sections.contains(&SectionName::Keys);
    if remote && (keys || job.sealed == Some(How::Passphrase)) {
        return Err(PartError::Remote {
            id: job.id.clone(),
            what: if keys {
                Exported::Keys
            } else {
                Exported::Passphrase
            },
        });
    }
    Ok(())
}

/// Actions under `sys/backups` (`rest`: the path below it).
pub(super) async fn invoke(
    ctl: &Arc<Control>,
    ctx: &LinkCtx,
    rest: &[&str],
    action: &str,
    args: Value,
    sub: &str,
    remote: bool,
) -> wyrm_link_sdk::Result<Option<Value>> {
    match (rest, action) {
        ([], "create") => {
            let a = Create::decode(args)?;
            let id = ctl.backup_start(broker_request(a.what, a.seal, remote), sub)?;
            show_job(ctx, ctl, &id).await;
            Ok(Some(Value::Map(BTreeMap::from([(
                "id".to_owned(),
                Value::Str(id),
            )]))))
        }
        ([], "estimate") => {
            // sizes do not depend on the sealing: every section is estimated,
            // also one this caller could not make
            let what = BrokerBackup::decode(args)?;
            let mut req = broker_request(what, Passphrase::default(), false);
            req.seal = SealWith::Broker;
            let ctl2 = ctl.clone();
            let sizes = tokio::task::spawn_blocking(move || ctl2.backup_estimate(&req))
                .await
                .map_err(|e| LinkError::internal(e.to_string()))?
                // sizes are asked with no passphrase and as a caller of this
                // site, so no refusal by rights is among these
                .map_err(|e| LinkError::new(e.status(), e.to_string()))?;
            let total: u64 = sizes.values().sum();
            Ok(Some(Value::Map(BTreeMap::from([
                (
                    "sections".to_owned(),
                    Value::Map(
                        sizes
                            .into_iter()
                            .map(|(k, v)| (k, Value::UInt(v)))
                            .collect(),
                    ),
                ),
                ("total".to_owned(), Value::UInt(total)),
            ]))))
        }
        ([id], "download_part") => {
            // the backup and who may have its bytes first, whatever the arguments are
            let job = ctl
                .backups
                .get(id)
                .ok_or_else(|| PartError::NotFound((*id).to_owned()))?;
            may_download(&job, remote)?;
            let a = DownloadPart::decode(args)?;
            let (offset, len) = (a.offset, a.length.unwrap_or(DEFAULT_PART));
            let (ctl2, id2) = (ctl.clone(), (*id).to_owned());
            let (data, size) =
                tokio::task::spawn_blocking(move || ctl2.backup_part(&id2, offset, len))
                    .await
                    .map_err(|e| LinkError::internal(e.to_string()))??;
            if offset == 0 {
                ctl.record(
                    sub,
                    AuditOp::BackupDownload,
                    id,
                    Status::Ok,
                    &format!("{size} bytes"),
                );
            }
            let end = offset + data.len() as u64;
            Ok(Some(Value::Map(BTreeMap::from([
                ("offset".to_owned(), Value::UInt(offset)),
                ("size".to_owned(), Value::UInt(size)),
                ("eof".to_owned(), Value::Bool(end >= size)),
                ("data".to_owned(), Value::Bytes(data)),
            ]))))
        }
        ([id], "remove") => {
            if ctl.backups.get(id).is_none() {
                return Err(LinkError::not_found(format!("backup {id}")));
            }
            <()>::decode(args)?;
            match ctl.backups.get(id) {
                None => return Err(LinkError::not_found(format!("backup {id}"))),
                Some(j) if j.status == JobStatus::Running => {
                    return Err(LinkError::new(Status::Busy, "the backup is being made"))
                }
                Some(j) if j.send_status == Some(SendStatus::Sending) => {
                    return Err(LinkError::new(Status::Busy, "the backup is being sent"))
                }
                Some(_) => {}
            }
            match ctl.drop_backup(id) {
                Ok(Some(j)) => ctl.record(sub, AuditOp::BackupRemove, id, Status::Ok, &j.file),
                Ok(None) => {}
                Err(e) => {
                    let e = e.to_string();
                    ctl.record(sub, AuditOp::BackupRemove, id, Status::InternalError, &e);
                    return Err(LinkError::internal(format!("backup {id} stays: {e}")));
                }
            }
            Ok(None)
        }
        _ => super::restore::invoke(ctl, rest, action, args, sub).await,
    }
}

/// The `info` of a link backup's `data` section as [`Control::stage_link_data`]'s caller writes
/// it; `files` is shown, never read back.
#[derive(serde::Deserialize)]
struct DataInfo {
    /// Entries that are not files, not copied.
    #[serde(default)]
    skipped: u64,
}

/// `sys/backups/** ▸ …`: the restores of a broker backup and the sending
/// of one here; every other backup action is [`backups::invoke`]'s.
pub(super) mod backup_actions {
    use super::*;

    pub(crate) async fn invoke(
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
mod tests {
    use super::*;

    /// A job record as the broker wrote it before its kind, status, sealing and send
    /// status were typed (review T5): every field a `String`.
    #[derive(Serialize)]
    struct OldJob<'a> {
        id: &'a str,
        kind: &'a str,
        link: &'a str,
        sections: Vec<&'a str>,
        status: &'a str,
        progress: u8,
        step: &'a str,
        size: u64,
        sha256: &'a str,
        created: u64,
        expires: u64,
        error: &'a str,
        file: &'a str,
        sealed: &'a str,
        by: &'a str,
        pinned: bool,
        sent_to: &'a str,
        send_status: &'a str,
        send_progress: u8,
        send_error: &'a str,
    }

    fn old_job<'a>(kind: &'a str, status: &'a str, sealed: &'a str, send: &'a str) -> OldJob<'a> {
        OldJob {
            id: "20261113t101502z",
            kind,
            link: "",
            sections: vec!["control", "storage"],
            status,
            progress: 100,
            step: "",
            size: 10,
            sha256: "ab",
            created: 1,
            expires: 2,
            error: "",
            file: "plant-20261113t101502z.wyrm-backup",
            sealed,
            by: "user:a",
            pinned: false,
            sent_to: "",
            send_status: send,
            send_progress: 0,
            send_error: "",
        }
    }

    /// Every record an older broker could write reads into the typed job and is written
    /// back as the same bytes (`save_job` writes it pretty; both forms checked).
    #[test]
    fn older_job_records_load_typed_and_write_the_same_bytes() {
        for kind in JobKind::NAMES {
            for status in JobStatus::NAMES {
                for sealed in ["", "none", "passphrase", "broker"] {
                    for send in ["", "sending", "done", "failed"] {
                        let old = old_job(kind, status, sealed, send);
                        for bytes in [
                            serde_json::to_vec(&old).unwrap(),
                            serde_json::to_vec_pretty(&old).unwrap(),
                        ] {
                            let j: Job = serde_json::from_slice(&bytes).unwrap();
                            assert_eq!((j.kind.name(), j.status.name()), (*kind, *status));
                            assert_eq!(j.sealed.map_or("", How::name), sealed);
                            assert_eq!(j.send_status.map_or("", SendStatus::name), send);
                            let again = if bytes.contains(&b'\n') {
                                serde_json::to_vec_pretty(&j).unwrap()
                            } else {
                                serde_json::to_vec(&j).unwrap()
                            };
                            assert_eq!(again, bytes);
                        }
                    }
                }
            }
        }
        // a record from before `sealed` and the send fields were kept
        let mut v = serde_json::to_value(old_job("full", "done", "", "")).unwrap();
        for k in [
            "sealed",
            "send_status",
            "send_progress",
            "send_error",
            "sent_to",
        ] {
            v.as_object_mut().unwrap().remove(k);
        }
        let j: Job = serde_json::from_value(v).unwrap();
        assert_eq!((j.sealed, j.send_status), (None, None));
        // every section name, as the `String` list wrote it, reads typed and writes the
        // same bytes
        let mut old = old_job("full", "done", "none", "");
        old.sections = SectionName::NAMES.to_vec();
        let bytes = serde_json::to_vec_pretty(&old).unwrap();
        let j: Job = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(j.sections, SectionName::ALL);
        assert_eq!(serde_json::to_vec_pretty(&j).unwrap(), bytes);
    }

    /// A name this build does not know is not read as another (fail closed), and the
    /// record is left on disk for the broker that wrote it.
    #[test]
    fn a_job_with_an_unknown_name_is_not_listed_and_not_deleted() {
        for (field, bad) in [
            ("status", old_job("full", "paused", "none", "")),
            ("kind", old_job("nightly", "done", "none", "")),
            ("sealed", old_job("full", "done", "hsm", "")),
            ("send", old_job("full", "done", "none", "queued")),
            // a section this build does not know: whether the backup holds keys (and so
            // may be sent or downloaded) would be read wrong
            ("sections", {
                let mut j = old_job("full", "done", "none", "");
                j.sections = vec!["control", "secrets"];
                j
            }),
        ] {
            let bytes = serde_json::to_vec(&bad).unwrap();
            let e = serde_json::from_slice::<Job>(&bytes).unwrap_err();
            assert!(
                e.is_data() && e.to_string().contains("unknown name"),
                "{field}: {e}"
            );
            let dir = std::env::temp_dir()
                .join(format!("wyrm-backup-job-{field}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(bad.file), b"x").unwrap();
            let side = dir.join(format!("{}.json", bad.file));
            std::fs::write(&side, &bytes).unwrap();
            let b = Backups::open(&dir);
            assert!(b.list().is_empty(), "{field}");
            assert!(side.is_file(), "{field}: the record stays");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn ids_are_segments_in_time_order() {
        let a = id_of(1_794_564_900);
        assert_eq!(a.len(), 16);
        assert!(wyrm_core::keyspace::validate_segment(&a).is_ok());
        assert!(a < id_of(1_794_564_901));
        assert!(a.starts_with("20") && a.ends_with('z') && a.contains('t'));
    }

    #[test]
    fn the_stores_of_a_backup_are_the_standbys_and_the_audit() {
        let names: Vec<&str> = wal_stores().iter().map(|s| s.wire()).collect();
        assert_eq!(names, ["state", "flows", "users", "audit"]);
        assert!(wal_stores().contains(&ControlStore::Registry));
        assert!(key_files().contains(&"pki/ca.key") && key_files().contains(&"flows/flow.key"));
    }

    /// ADR 0048 §3.4: kept backups go after `backups.keep_days` and,
    /// oldest first, beyond `backups.max_mb`; never the newest one, a
    /// pinned one or one that is being sent. Their files go with them.
    #[test]
    fn kept_backups_are_pruned_by_age_and_size() {
        let ctl = super::super::tests::control_tweaked("backup-prune", |c| {
            c.backups.keep_days = 7;
            c.backups.max_mb = 1;
        });
        let dir = ctl.backups_dir();
        make_private_dir(&dir).unwrap();
        let now = now_s();
        let day = 86_400;
        let add = |id: &str, created: u64, kib: usize, f: &dyn Fn(&mut Job)| {
            let file = format!("{id}.wyrm-backup");
            std::fs::write(dir.join(&file), vec![0u8; kib << 10]).unwrap();
            let mut j = Job {
                id: id.to_owned(),
                kind: JobKind::Full,
                link: String::new(),
                sections: vec![SectionName::Control],
                status: JobStatus::Done,
                progress: 100,
                step: String::new(),
                size: (kib as u64) << 10,
                sha256: String::new(),
                created,
                // as `create` sets it: `keep_days` after it was made
                expires: created + 7 * day,
                error: String::new(),
                file,
                sealed: Some(How::None),
                by: "user:a".into(),
                pinned: false,
                sent_to: String::new(),
                send_status: None,
                send_progress: 0,
                send_error: String::new(),
            };
            f(&mut j);
            ctl.save_job(&j);
            ctl.backups.lock().insert(j.id.clone(), j);
        };
        let plain = |_: &mut Job| {};
        // older than keep_days: gone, however small
        add("a-old", now - 8 * day, 1, &plain);
        // older than keep_days but pinned (the pre-update backup of an
        // update that is not confirmed), or being sent: kept
        add("b-pinned", now - 9 * day, 1, &|j| j.pinned = true);
        add("c-sending", now - 9 * day, 1, &|j| {
            j.send_status = Some(SendStatus::Sending)
        });
        // a job that failed more than a day ago is forgotten
        add("d-failed", now - 2 * day, 0, &|j| {
            j.status = JobStatus::Failed
        });
        // within keep_days, 2100 KiB in all against max_mb = 1: the oldest
        // go until the rest fits
        add("e-big", now - 3 * day, 700, &plain);
        add("f-big", now - 2 * day, 700, &plain);
        add("g-newest", now - day, 700, &plain);

        let mut gone = ctl.prune_backups();
        gone.sort();
        assert_eq!(gone, ["a-old", "d-failed", "e-big", "f-big"]);
        let left: Vec<String> = ctl.backups.list().into_iter().map(|j| j.id).collect();
        assert_eq!(left, ["b-pinned", "c-sending", "g-newest"]);
        for id in &gone {
            assert!(!dir.join(format!("{id}.wyrm-backup")).exists(), "{id}");
            assert!(!dir.join(format!("{id}.wyrm-backup.json")).exists(), "{id}");
        }
        for id in &left {
            assert!(dir.join(format!("{id}.wyrm-backup")).is_file(), "{id}");
        }
        // nothing more to do; the newest stays although it alone is over
        // a smaller limit
        assert!(ctl.prune_backups().is_empty());
        let tiny = super::super::tests::control_tweaked("backup-prune-tiny", |c| {
            c.backups.max_mb = 0;
        });
        make_private_dir(&tiny.backups_dir()).unwrap();
        let mut only = ctl.backups.get("g-newest").unwrap();
        only.file = "only.wyrm-backup".into();
        std::fs::write(tiny.backups_dir().join(&only.file), b"x").unwrap();
        tiny.backups.lock().insert(only.id.clone(), only);
        assert!(
            tiny.prune_backups().is_empty(),
            "the newest is never pruned"
        );
        // a restart reads the kept ones back from their records
        let reopened = Backups::open(&dir);
        let ids: Vec<String> = reopened.list().into_iter().map(|j| j.id).collect();
        assert_eq!(ids, ["b-pinned", "c-sending", "g-newest"]);
        assert_eq!(
            reopened.get("c-sending").unwrap().send_status,
            Some(SendStatus::Failed),
            "a send does not outlive the broker"
        );
    }

    /// Review 2026-11-16: `remove` dropped the result of removing the archive, answered
    /// done and forgot the job while the file stayed. A file that cannot go (a non-empty
    /// directory at its name, for any user) is an error now, and the job stays listed.
    #[test]
    fn a_backup_whose_file_stays_is_not_forgotten() {
        let ctl = super::super::tests::control("backup-stuck", false, |_| {});
        let dir = ctl.backups_dir();
        make_private_dir(&dir).unwrap();
        let file = "stuck.wyrm-backup".to_owned();
        std::fs::create_dir_all(dir.join(&file).join("x")).unwrap();
        let j = Job {
            id: "stuck".into(),
            kind: JobKind::Full,
            link: String::new(),
            sections: vec![SectionName::Control],
            status: JobStatus::Done,
            progress: 100,
            step: String::new(),
            size: 1,
            sha256: String::new(),
            created: now_s() - 30 * 86_400,
            // expired: the next prune takes it
            expires: 1,
            error: String::new(),
            file: file.clone(),
            sealed: Some(How::None),
            by: "user:a".into(),
            pinned: false,
            sent_to: String::new(),
            send_status: None,
            send_progress: 0,
            send_error: String::new(),
        };
        ctl.backups.lock().insert(j.id.clone(), j);
        assert!(ctl.drop_backup("stuck").is_err());
        assert!(ctl.backups.get("stuck").is_some(), "still listed");
        assert!(
            ctl.prune_backups().is_empty(),
            "not pruned while its file stays"
        );
        std::fs::remove_dir_all(dir.join(&file)).unwrap();
        assert!(ctl.drop_backup("stuck").unwrap().is_some());
        assert!(ctl.backups.get("stuck").is_none());
    }

    #[test]
    fn arguments() {
        let args = Value::Map(BTreeMap::from([
            (
                "sections".to_owned(),
                Value::Array(vec!["storage".into(), "keys".into()]),
            ),
            (
                "links".to_owned(),
                Value::Array(vec!["a".into(), "b".into()]),
            ),
            ("history_days".to_owned(), Value::Float(7.0)),
            (
                "passphrase".to_owned(),
                Value::from("correct horse battery"),
            ),
        ]));
        let a = Create::decode(args).unwrap();
        let r = broker_request(a.what, a.seal, false);
        assert_eq!(r.sections, [SectionName::Storage, SectionName::Keys]);
        assert_eq!(r.links, Some(vec!["a".to_owned(), "b".to_owned()]));
        assert_eq!(r.history_days, Some(7));
        assert!(matches!(r.seal, SealWith::Passphrase(_)));
        let a = BackupLink::decode(Value::Map(BTreeMap::new())).unwrap();
        let r = link_request(a, "plc", true);
        assert!(r.remote);
        assert!(r.kind == Kind::Link && r.link.as_deref() == Some("plc"));
        assert!(matches!(r.seal, SealWith::None) && r.history_days.is_none());
        // 0 days and an empty passphrase are "not given"
        let a = Create::decode(Value::Map(BTreeMap::from([
            ("history_days".to_owned(), Value::UInt(0)),
            ("passphrase".to_owned(), Value::from("")),
        ])))
        .unwrap();
        let r = broker_request(a.what, a.seal, false);
        assert!(matches!(r.seal, SealWith::None) && r.history_days.is_none());
        // audit of #136, finding 3: a passphrase of spaces is a passphrase. Read as
        // "not given", the backup was made unsealed without a word.
        let spaces = " ".repeat(crate::keys::MIN_PASSPHRASE);
        let a = Create::decode(Value::Map(BTreeMap::from([(
            "passphrase".to_owned(),
            Value::from(spaces.as_str()),
        )])))
        .unwrap();
        match broker_request(a.what, a.seal, false).seal {
            SealWith::Passphrase(p) => assert_eq!(&p[..], spaces.as_bytes()),
            _ => assert_eq!("unsealed", "sealed with the passphrase"),
        }
        let a = BackupLink::decode(Value::Map(BTreeMap::from([(
            "passphrase".to_owned(),
            Value::from(" x "),
        )])))
        .unwrap();
        match link_request(a, "plc", false).seal {
            SealWith::Passphrase(p) => assert_eq!(&p[..], b" x "),
            _ => assert_eq!("unsealed", "sealed with the passphrase"),
        }
        // each refusal names its field
        for (field, bad) in [
            ("sections", Value::UInt(1)),
            // the declared type is a list: a text of names is not one
            ("sections", Value::from("storage, keys")),
            (
                "sections",
                Value::Array(vec!["storage".into(), "nope".into()]),
            ),
            ("links", Value::from("a, b")),
            ("history_days", Value::Float(1.5)),
            ("history_days", Value::UInt(1 << 40)),
            ("passphrase", Value::UInt(1)),
            // `length` was read beside `len` and never declared
            ("length", Value::UInt(1)),
        ] {
            let args = Value::Map(BTreeMap::from([(field.to_owned(), bad.clone())]));
            let e = Create::decode(args).map(|_| ()).unwrap_err();
            assert_eq!(e.field, field, "{bad:?}");
        }
        let part = |kv: &[(&str, Value)]| {
            DownloadPart::decode(Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            ))
            .map(|a| (a.offset, a.length))
        };
        assert_eq!(part(&[("offset", Value::UInt(8))]), Ok((8, None)));
        assert_eq!(part(&[]).unwrap_err().field, "offset");
        assert_eq!(
            part(&[("offset", Value::UInt(0)), ("len", Value::UInt(1))])
                .unwrap_err()
                .field,
            "len"
        );
    }

    /// Review of PR 72, item 7: the rule of `create` (a site's keys and
    /// passphrase-sealed secrets never travel up) holds for a backup that
    /// was made locally and is then asked for from above.
    #[test]
    fn keys_and_exported_secrets_are_not_downloaded_through_an_upstream() {
        let job = |sections: &[&str], sealed: How| Job {
            id: "20261113T100000Z".into(),
            kind: JobKind::Full,
            link: String::new(),
            sections: sections
                .iter()
                .map(|s| SectionName::from_name(s).unwrap())
                .collect(),
            status: JobStatus::Done,
            progress: 100,
            step: String::new(),
            size: 1,
            sha256: String::new(),
            created: 1,
            expires: 2,
            error: String::new(),
            file: "f".into(),
            sealed: Some(sealed),
            by: "user:admin".into(),
            pinned: false,
            sent_to: String::new(),
            send_status: None,
            send_progress: 0,
            send_error: String::new(),
        };
        let with_keys = job(&["control", "keys"], How::Passphrase);
        let exported = job(&["control", "links"], How::Passphrase);
        let for_site = job(&["control", "links"], How::Broker);
        let plain = job(&["control", "storage"], How::None);
        for j in [&with_keys, &exported, &for_site, &plain] {
            may_download(j, false).unwrap();
        }
        for j in [&with_keys, &exported] {
            let e = may_download(j, true).unwrap_err();
            let what = if j.sections.contains(&SectionName::Keys) {
                Exported::Keys
            } else {
                Exported::Passphrase
            };
            assert!(
                matches!(&e, PartError::Remote { id, what: w } if *id == j.id && *w == what),
                "{e}"
            );
            assert_eq!(LinkError::from(e).status, Status::PermissionDenied);
        }
        may_download(&for_site, true).unwrap();
        may_download(&plain, true).unwrap();
    }

    /// Review of PR 72: a job that panics gives its slot back (the next
    /// backup is not `busy` for ever), is shown `failed`, and the links it
    /// copied are free again. And a backup does not copy a link that an
    /// update or a restore holds.
    #[test]
    fn a_job_that_panics_gives_its_slot_back() {
        let ctl = super::super::tests::control("backup-panic", false, |_| {});
        let id = "20261113T100000Z".to_owned();
        ctl.backups.lock().insert(
            id.clone(),
            Job {
                id: id.clone(),
                kind: JobKind::Full,
                link: String::new(),
                sections: vec![SectionName::Control, SectionName::Links],
                status: JobStatus::Running,
                progress: 10,
                step: "links".into(),
                size: 0,
                sha256: String::new(),
                created: 1,
                expires: 2,
                error: String::new(),
                file: "f".into(),
                sealed: Some(How::Broker),
                by: "user:a".into(),
                pinned: false,
                sent_to: String::new(),
                send_status: None,
                send_progress: 0,
                send_error: String::new(),
            },
        );
        ctl.backups.running.store(true, Ordering::SeqCst);
        ctl.backups.copying.lock().unwrap().insert("l1".to_owned());
        // while it runs: the link it copies is not replaced or updated
        let e = ctl.backup_copies(&["l0".into(), "l1".into()]).unwrap();
        assert_eq!(e.status, Status::Busy);
        assert_eq!(ctl.claim_link("l1").err().unwrap().status, Status::Busy);
        assert!(
            ctl.link_busy("l1").is_none(),
            "a refused claim leaves nothing"
        );
        assert!(ctl.backup_copies(&["l0".into()]).is_none());

        let running = RunningJob {
            ctl: ctl.clone(),
            id: Some(id.clone()),
            held: true,
        };
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let _held = running;
            panic!("a section could not be read");
        }));
        assert!(r.is_err());
        assert!(!ctl.backups.running.load(Ordering::SeqCst));
        let j = ctl.backups.get(&id).unwrap();
        assert_eq!(j.status, JobStatus::Failed);
        assert!(j.error.contains("unexpectedly"), "{}", j.error);
        assert!(ctl.backup_copies(&["l1".into()]).is_none());
        drop(ctl.claim_link("l1").unwrap());

        // the other way round: a link that a restore holds is not copied
        let held = ctl.claim_link("l1").unwrap();
        ctl.apply(Op::Install(LinkDef {
            id: "l1".into(),
            driver: "mockdev".into(),
            mode: Mode::Embedded,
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
        let req = || BackupRequest {
            kind: Kind::Link,
            sections: vec![SectionName::Data],
            links: None,
            link: Some("l1".into()),
            history_days: None,
            seal: SealWith::None,
            label: JobKind::Link,
            pinned: false,
            remote: false,
        };
        let e = ctl.backup_waited(req(), "user:a").unwrap_err();
        assert!(
            matches!(&e, StartError::LinkBusy(l) if l.message.contains("being restored")),
            "{e}"
        );
        assert_eq!(e.status(), Status::Busy);
        assert!(
            !ctl.backups.running.load(Ordering::SeqCst),
            "the slot is free"
        );
        drop(held);
        let made = ctl.backup_waited(req(), "user:a").unwrap();
        assert_eq!(ctl.backups.get(&made).unwrap().status, JobStatus::Done);
    }

    /// Whoever reads a job as `done` finds the slot free and the links it
    /// copied released: the next backup asked at once is not `busy`. (The
    /// job was shown `done`, its record was written, and only then the slot
    /// came back: `link_backup_restores_on_a_second_broker` asked in between.)
    #[test]
    fn a_job_shown_done_has_given_its_slot_back() {
        let ctl = super::super::tests::control("backup-done-slot", false, |_| {});
        ctl.apply(Op::Install(LinkDef {
            id: "l1".into(),
            driver: "mockdev".into(),
            mode: Mode::Embedded,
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
        let req = || BackupRequest {
            kind: Kind::Link,
            sections: vec![SectionName::Data],
            links: None,
            link: Some("l1".into()),
            history_days: None,
            seal: SealWith::None,
            label: JobKind::Link,
            pinned: false,
            remote: false,
        };
        for round in 1..=20 {
            let reader = {
                let ctl = ctl.clone();
                std::thread::spawn(move || {
                    let until = std::time::Instant::now() + Duration::from_secs(30);
                    while std::time::Instant::now() < until {
                        let done = ctl
                            .backups
                            .list()
                            .iter()
                            .filter(|j| j.status == JobStatus::Done)
                            .count();
                        if done == round {
                            return Some((
                                ctl.backups.running.load(Ordering::SeqCst),
                                ctl.backup_copies(&["l1".into()]).is_some(),
                            ));
                        }
                        std::hint::spin_loop();
                    }
                    None
                })
            };
            ctl.backup_waited(req(), "user:a").unwrap();
            let (running, copying) = reader.join().unwrap().expect("the job is done");
            assert!(!running, "round {round}: done, and the slot is still taken");
            assert!(
                !copying,
                "round {round}: done, and l1 is still being copied"
            );
        }
    }

    fn said(e: &dyn std::error::Error, want: &str) {
        assert_eq!(e.to_string(), want);
    }

    /// Review T7: the errors of this file were `String`s. Each variant says, byte
    /// for byte, what the text said: these lines reach an action's refusal, the
    /// `error` value of a job, the audit journal and the log.
    #[test]
    fn every_error_says_what_its_text_said() {
        let io = || std::io::Error::other("no");
        let file = || FileError::new(Path::new("/d/f"), io());
        said(&file(), "/d/f: no");
        said(&StageError::Dir(file()), "/d/f: no");
        // `StageError::NoRandomness` shows its cause alone, as `e.to_string()` did;
        // the cause is made by `wyrm_core::rand` only

        use RequestError as R;
        said(
            &R::Section {
                section: SectionName::Settings,
                kind: Kind::Broker,
            },
            "sections: no section settings in a broker backup (one of control, keys, \
             dataflows, storage, history, links, packages, config)",
        );
        said(
            &R::Section {
                section: SectionName::Keys,
                kind: Kind::Link,
            },
            "sections: no section keys in a link backup (one of settings, data, package, history)",
        );
        said(&R::ShortPassphrase, "passphrase: at least 12 characters");
        said(
            &R::ExportOff(Exported::Keys),
            "keys: the site's keys and secrets do not leave this broker: \
             backups.export_secrets is false in wyrmd.json5 (set it on the host to allow it). \
             Without a passphrase, link secrets and private data are sealed for this site and \
             open only on a broker that holds its keys",
        );
        said(
            &R::ExportOff(Exported::Passphrase),
            "passphrase: secrets sealed with a passphrase do not leave this broker: \
             backups.export_secrets is false in wyrmd.json5 (set it on the host to allow it). \
             Without a passphrase, link secrets and private data are sealed for this site and \
             open only on a broker that holds its keys",
        );
        said(
            &R::Remote(Exported::Keys),
            "keys: the site's keys and secrets never travel to another site: make this \
             backup on the broker's own gateway, not through its upstream",
        );
        said(
            &R::Remote(Exported::Passphrase),
            "passphrase: secrets sealed with a passphrase never travel to another site: make \
             this backup on the broker's own gateway, not through its upstream",
        );
        said(
            &R::KeysUnsealed,
            "keys: the keys and secrets need a passphrase",
        );
        said(&R::NoLinkOfLinks("plc".into()), "links: no link plc");
        said(
            &R::NoConfig,
            "config: this broker was not started from a file",
        );
        said(&R::LinkRequired, "link: required");
        said(&R::NoLink("plc".into()), "no link plc");
        said(
            &R::ExternalData,
            "data: an external link keeps its data on its own host, not here",
        );
        said(
            &R::BuiltIn {
                link: "plc".into(),
                driver: "modbus".into(),
            },
            "package: plc runs the built-in driver modbus, not a package",
        );

        use BackupError as B;
        let codec = || wyrm_core::codec::CodecError::Encode("no".into());
        said(&B::Request(R::LinkRequired), "link: required");
        said(&B::File(file()), "/d/f: no");
        said(&B::Stage(StageError::Dir(file())), "/d/f: no");
        said(
            &B::Path(format::check_path("a/../b").unwrap_err()),
            r#"path "a/../b": empty, `.` or `..` segment"#,
        );
        said(
            &B::NoKey {
                path: "keys/a".into(),
            },
            "keys/a: holds secrets; the backup needs a passphrase",
        );
        said(
            &B::Seal {
                path: "keys/a".into(),
                source: io(),
            },
            "keys/a: no",
        );
        said(
            &B::SealedFile {
                src: "/d/state.key".into(),
                source: Box::new(B::NoKey {
                    path: "keys/state.key".into(),
                }),
            },
            "/d/state.key: keys/state.key: holds secrets; the backup needs a passphrase",
        );
        said(
            &B::KeyFile {
                file: "secrets.key",
                source: "Odd number of digits".into(),
            },
            "secrets.key: Odd number of digits",
        );
        said(
            &B::Key(format::KeyError::WrongPassphrase),
            "wrong passphrase",
        );
        said(&B::Write(format::WriteError::Flush(io())), "no");
        said(
            &B::Wal {
                store: "state",
                source: StateError::Rejected("no".into()),
            },
            "state: operation rejected: no",
        );
        said(
            &B::KeyMissing { file: "pki/ca.key" },
            "keys: pki/ca.key not found in the data_dir",
        );
        said(&B::StorageClosed, "storage: not open");
        said(&B::StorageEncode(codec()), "storage: cbor encode: no");
        said(
            &B::History(wyrm_history::store::Error::Db("no".into())),
            "history store: no",
        );
        said(&B::HistoryEncode(codec()), "cbor encode: no");
        let cbor = minicbor::encode::Error::<std::convert::Infallible>::message("no");
        let cbor_text = cbor.to_string();
        said(
            &B::LinkEncode {
                link: "plc".into(),
                source: cbor,
            },
            &format!("plc: {cbor_text}"),
        );
        said(
            &B::SecretsEncode {
                link: "plc".into(),
                source: codec(),
            },
            "plc: cbor encode: no",
        );
        said(
            &B::LinkFile {
                link: "plc".into(),
                source: Box::new(B::Seal {
                    path: "data/files/a".into(),
                    source: io(),
                }),
            },
            "link plc: data/files/a: no",
        );
        said(
            &B::LinkData {
                link: "plc".into(),
                source: crate::nofollow::NofollowError::TooManyFiles(5),
            },
            "link plc: more than 5 files",
        );
        said(
            &B::PackageEmpty {
                name: "snmp".into(),
                version: "1.2.0".into(),
                dir: "/d/packages/snmp/1.2.0".into(),
            },
            "package snmp 1.2.0: no files under /d/packages/snmp/1.2.0",
        );
        said(
            &B::NoPackage { link: "plc".into() },
            "package: plc does not run a package",
        );
        said(
            &B::NotStaged {
                section: SectionName::Keys,
                kind: Kind::Link,
            },
            "no section keys in a link backup",
        );
        said(
            &B::NotStaged {
                section: SectionName::Settings,
                kind: Kind::Broker,
            },
            "no section settings in a broker backup",
        );
        said(&B::LinkTooLarge, "the link's private data is over 8 GiB");

        use StartError as S;
        said(&S::Request(R::LinkRequired), "link: required");
        said(
            &S::DiskFull {
                want: 1234.4,
                free: 99.6,
            },
            "the backup needs about 1234 MiB on the disk of data_dir, 100 MiB are free",
        );
        said(&S::Running, "a backup is being made; one at a time");
        said(
            &S::LinkBusy(LinkError::new(Status::Busy, "link plc is being restored")),
            "link plc is being restored",
        );

        use NowError as N;
        said(
            &N::Refused(S::Running),
            "a backup is being made; one at a time",
        );
        said(&N::Failed(B::StorageClosed), "storage: not open");
        said(&N::Gone, "the backup is gone");

        use PartError as P;
        said(&P::NotFound("b1".into()), "backup b1");
        said(
            &P::Remote {
                id: "b1".into(),
                what: Exported::Keys,
            },
            "backup b1 holds this site's keys: it never travels to another site. Download it \
             on the broker's own gateway, not through its upstream",
        );
        said(
            &P::Remote {
                id: "b1".into(),
                what: Exported::Passphrase,
            },
            "backup b1 holds secrets sealed with a passphrase: it never travels to another \
             site. Download it on the broker's own gateway, not through its upstream",
        );
        said(
            &P::NotDone {
                id: "b1".into(),
                status: JobStatus::Running,
            },
            "backup b1 is running",
        );
        said(&P::Len, "len: 1 to 16777216 bytes");
        said(
            &P::Offset { offset: 9, size: 8 },
            "offset 9: the file has 8 bytes",
        );
        said(&P::File(file()), "/d/f: no");
    }

    /// The status of every refusal is the one the place in the code gave it
    /// before the errors were typed, and the message is the error's text. The
    /// two refusals by rights are the exception (owner decision 2026-11-24,
    /// issue #195): `permission_denied`, as `download_part` answers the same
    /// rule, where they were `invalid_parameter`.
    #[test]
    fn every_refusal_keeps_its_status() {
        use {PartError as P, RequestError as R, StartError as S};
        let file = || FileError::new(Path::new("/d/f"), std::io::Error::other("no"));
        for (e, status) in [
            (
                S::Request(R::ExportOff(Exported::Keys)),
                Status::PermissionDenied,
            ),
            (
                S::Request(R::ExportOff(Exported::Passphrase)),
                Status::PermissionDenied,
            ),
            (
                S::Request(R::Remote(Exported::Keys)),
                Status::PermissionDenied,
            ),
            (
                S::Request(R::Remote(Exported::Passphrase)),
                Status::PermissionDenied,
            ),
            // wrong arguments stay what they were
            (S::Request(R::KeysUnsealed), Status::InvalidParameter),
            (S::Request(R::ShortPassphrase), Status::InvalidParameter),
            (
                S::Request(R::NoLink("plc".into())),
                Status::InvalidParameter,
            ),
            (
                S::DiskFull {
                    want: 2.0,
                    free: 1.0,
                },
                Status::ResourceExhausted,
            ),
            (S::Running, Status::Busy),
        ] {
            let text = e.to_string();
            assert_eq!(e.status(), status, "{text}");
            assert_eq!(LinkError::from(e), LinkError::new(status, text));
        }
        // the refusal of a busy link goes on as it came, whatever its status is
        for status in [Status::Busy, Status::NotFound] {
            let busy = LinkError::new(status, "link plc is being updated");
            assert_eq!(S::LinkBusy(busy.clone()).status(), status);
            assert_eq!(LinkError::from(S::LinkBusy(busy.clone())), busy);
        }
        for (e, status) in [
            (P::NotFound("b1".into()), Status::NotFound),
            (
                P::Remote {
                    id: "b1".into(),
                    what: Exported::Keys,
                },
                Status::PermissionDenied,
            ),
            (
                P::NotDone {
                    id: "b1".into(),
                    status: JobStatus::Failed,
                },
                Status::Busy,
            ),
            (P::Len, Status::InvalidParameter),
            (P::Offset { offset: 9, size: 8 }, Status::OutOfRange),
            (P::File(file()), Status::InternalError),
        ] {
            let text = e.to_string();
            assert_eq!(e.status(), status, "{text}");
            assert_eq!(LinkError::from(e), LinkError::new(status, text));
        }
    }

    fn link_def(id: &str) -> LinkDef {
        LinkDef {
            id: id.into(),
            driver: "mockdev".into(),
            mode: Mode::Embedded,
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
        }
    }

    fn request(kind: Kind, sections: &[SectionName], seal: SealWith) -> BackupRequest {
        BackupRequest {
            kind,
            sections: sections.to_vec(),
            links: None,
            link: None,
            history_days: None,
            seal,
            label: JobKind::Full,
            pinned: false,
            remote: false,
        }
    }

    const PASSPHRASE: &str = "correct horse battery staple";

    fn passphrase(p: &str) -> SealWith {
        SealWith::Passphrase(Zeroizing::new(p.as_bytes().to_vec()))
    }

    /// The whole of an error as anyone can read it: its text, its `Debug`, and
    /// those of every cause below it.
    fn all_of(e: &dyn std::error::Error) -> String {
        let mut out = format!("{e} {e:?}");
        let mut at = e.source();
        while let Some(s) = at {
            out.push_str(&format!(" {s} {s:?}"));
            at = s.source();
        }
        out
    }

    /// ADR 0048 §3.4, §4: the rules of a request, each told apart by its type, in
    /// the order they are judged; and no refusal repeats the passphrase.
    #[test]
    fn a_request_is_refused_by_its_rule() {
        use {Exported as X, RequestError as R, SectionName as S};
        let off = super::super::tests::control("backup-rules-off", false, |_| {});
        let on = super::super::tests::control_tweaked("backup-rules-on", |c| {
            c.backups.export_secrets = true;
        });
        for c in [&off, &on] {
            c.apply(Op::Install(link_def("l1"))).unwrap();
        }
        let broker = |sections: &[S], seal| request(Kind::Broker, sections, seal);
        let remote = |mut r: BackupRequest| {
            r.remote = true;
            r
        };
        let of_link = |mut r: BackupRequest, id: &str| {
            r.kind = Kind::Link;
            r.link = Some(id.to_owned());
            r
        };
        let pass = || passphrase(PASSPHRASE);
        let cases: Vec<(&str, &Arc<Control>, BackupRequest, R)> = vec![
            (
                "a section of the other kind",
                &on,
                broker(&[S::Data], SealWith::None),
                R::Section {
                    section: S::Data,
                    kind: Kind::Broker,
                },
            ),
            (
                "a short passphrase",
                &on,
                broker(&[], passphrase("short")),
                R::ShortPassphrase,
            ),
            (
                "keys while export_secrets is off",
                &off,
                broker(&[S::Keys], pass()),
                R::ExportOff(X::Keys),
            ),
            (
                "keys without a passphrase while it is off: the same rule first",
                &off,
                broker(&[S::Keys], SealWith::None),
                R::ExportOff(X::Keys),
            ),
            (
                "a passphrase while it is off",
                &off,
                broker(&[S::Links], pass()),
                R::ExportOff(X::Passphrase),
            ),
            (
                "a link backup with a passphrase while it is off",
                &off,
                of_link(broker(&[S::Data], pass()), "l1"),
                R::ExportOff(X::Passphrase),
            ),
            (
                "export_secrets is judged before the caller's site",
                &off,
                remote(broker(&[S::Keys], pass())),
                R::ExportOff(X::Keys),
            ),
            (
                "keys for a caller from an upstream",
                &on,
                remote(broker(&[S::Keys], pass())),
                R::Remote(X::Keys),
            ),
            (
                "a passphrase for a caller from an upstream",
                &on,
                remote(broker(&[S::Storage], pass())),
                R::Remote(X::Passphrase),
            ),
            (
                "keys without a passphrase",
                &on,
                broker(&[S::Keys], SealWith::None),
                R::KeysUnsealed,
            ),
            (
                "keys sealed for the broker only",
                &on,
                broker(&[S::Keys], SealWith::Broker),
                R::KeysUnsealed,
            ),
            (
                "a link the broker does not have",
                &on,
                {
                    let mut r = broker(&[S::Links], SealWith::None);
                    r.links = Some(vec!["l1".into(), "nope".into()]);
                    r
                },
                R::NoLinkOfLinks("nope".into()),
            ),
            (
                "config of a broker started without a file",
                &on,
                broker(&[S::Config], SealWith::None),
                R::NoConfig,
            ),
            (
                "a link backup without its link",
                &on,
                {
                    let mut r = broker(&[], SealWith::None);
                    r.kind = Kind::Link;
                    r
                },
                R::LinkRequired,
            ),
            (
                "a link backup of no link",
                &on,
                of_link(broker(&[], SealWith::None), "nope"),
                R::NoLink("nope".into()),
            ),
            (
                "the package of a built-in driver",
                &on,
                of_link(broker(&[S::Package], SealWith::None), "l1"),
                R::BuiltIn {
                    link: "l1".into(),
                    driver: "mockdev".into(),
                },
            ),
        ];
        for (name, ctl, req, want) in cases {
            let e = ctl.check_request(&req, Judged::Backup).unwrap_err();
            assert_eq!(e, want, "{name}");
            assert!(!all_of(&e).contains(PASSPHRASE), "{name}: {e:?}");
            // sizes alone are refused by the same rules, but for those of
            // `keys`: nothing is made
            let sizes = ctl.check_request(&req, Judged::Sizes);
            match &want {
                R::KeysUnsealed => assert!(sizes.is_ok(), "{name}"),
                R::ExportOff(X::Keys) if !matches!(req.seal, SealWith::Passphrase(_)) => {
                    assert!(sizes.is_ok(), "{name}")
                }
                _ => assert_eq!(sizes.unwrap_err(), want, "{name}"),
            }
            let out = ctl.cfg.data_dir.join("refused.wyrm-backup");
            let written = ctl.write_backup(&req, &out, &|_, _| {}).map(|_| ());
            assert!(
                matches!(&written, Err(BackupError::Request(e)) if *e == want),
                "{name}: {written:?}"
            );
            assert!(!out.exists(), "{name}");
            let started = ctl.backup_waited(req, "user:a");
            assert!(
                matches!(&started, Err(StartError::Request(e)) if *e == want),
                "{name}: {started:?}"
            );
            assert!(ctl.backups.list().is_empty(), "{name}: no job");
            assert!(!ctl.backups.running.load(Ordering::SeqCst), "{name}");
        }
        // only sizes are asked for: nothing is made, so nothing is gated
        let sizes = broker(&[S::Keys], SealWith::Broker);
        assert!(off.backup_estimate(&remote(sizes)).is_ok());
    }

    /// Issue #195: asking for sizes is no way around the rules of the section
    /// `keys`. A request cannot say "sizes only": `backup_estimate` alone
    /// judges it so, and `backup_start` and `backup_now` judge the same
    /// request in full, for a local caller and for one from an upstream.
    #[test]
    fn a_backup_with_keys_is_judged_in_full_however_it_is_asked() {
        use {Exported as X, RequestError as R, SectionName as S};
        let off = super::super::tests::control("backup-keys-off", false, |_| {});
        let on = super::super::tests::control_tweaked("backup-keys-on", |c| {
            c.backups.export_secrets = true;
        });
        // name, broker, from an upstream, sealing, the refusal
        type Case<'a> = (&'a str, &'a Arc<Control>, bool, fn() -> SealWith, R);
        let cases: Vec<Case> = vec![
            (
                "off, local",
                &off,
                false,
                || SealWith::Broker,
                R::ExportOff(X::Keys),
            ),
            (
                "off, from an upstream",
                &off,
                true,
                || SealWith::Broker,
                R::ExportOff(X::Keys),
            ),
            (
                "on, from an upstream",
                &on,
                true,
                || SealWith::Broker,
                R::Remote(X::Keys),
            ),
            (
                "on, local, sealed for the broker only",
                &on,
                false,
                || SealWith::Broker,
                R::KeysUnsealed,
            ),
            (
                "on, local, not sealed",
                &on,
                false,
                || SealWith::None,
                R::KeysUnsealed,
            ),
        ];
        for (name, ctl, remote, seal, want) in cases {
            let req = || {
                let mut r = request(Kind::Broker, &[S::Keys], seal());
                r.remote = remote;
                r
            };
            assert!(ctl.backup_estimate(&req()).is_ok(), "{name}: sizes");
            let made = ctl
                .backup_now(req(), "user:a")
                .map(|j| (j.status, j.sections, j.sealed));
            assert!(
                matches!(&made, Err(NowError::Refused(StartError::Request(e))) if *e == want),
                "{name}: backup_now: {made:?}"
            );
            let started = ctl.backup_start(req(), "user:a");
            assert!(
                matches!(&started, Err(StartError::Request(e)) if *e == want),
                "{name}: backup_start: {started:?}"
            );
            assert!(ctl.backups.list().is_empty(), "{name}: no job");
            assert!(!ctl.backups.running.load(Ordering::SeqCst), "{name}");
        }
    }

    /// `BackupError::io_cause` finds the I/O error of every variant that holds
    /// one, through `transparent` and boxed causes, redb's I/O error of a
    /// history file and the walk of a link's private directory, and none
    /// where there is none (owner decision 2026-11-27: the status of a
    /// `pre-restore` backup that failed is told by it).
    #[test]
    fn the_io_cause_of_a_backup_error_is_found_in_its_chain() {
        use std::io::ErrorKind as K;
        let io = |k: K| std::io::Error::new(k, "no");
        let file = |k: K| FileError::new(Path::new("/d/f"), io(k));
        let held: Vec<(BackupError, K)> = vec![
            (
                BackupError::History(wyrm_history::store::Error::DbIo {
                    text: "No space left on device".into(),
                    source: io(K::StorageFull),
                }),
                K::StorageFull,
            ),
            (
                BackupError::LinkData {
                    link: "l1".into(),
                    source: crate::nofollow::NofollowError::Io {
                        path: PathBuf::from("/d/links/l1/data/a"),
                        source: io(K::StorageFull),
                    },
                },
                K::StorageFull,
            ),
            (
                BackupError::LinkData {
                    link: "l1".into(),
                    source: crate::nofollow::NofollowError::RootNotOpened {
                        path: PathBuf::from("/d/links/l1/data"),
                        source: io(K::PermissionDenied),
                    },
                },
                K::PermissionDenied,
            ),
            (
                BackupError::LinkData {
                    link: "l1".into(),
                    source: crate::nofollow::NofollowError::EntryNotOpened {
                        path: PathBuf::from("/d/links/l1/data/b"),
                        source: io(K::Other),
                    },
                },
                K::Other,
            ),
            (BackupError::File(file(K::StorageFull)), K::StorageFull),
            (
                BackupError::Stage(StageError::Dir(file(K::PermissionDenied))),
                K::PermissionDenied,
            ),
            (
                BackupError::Write(format::WriteError::Io {
                    path: PathBuf::from("/d/b.wyrm-backup"),
                    source: io(K::StorageFull),
                }),
                K::StorageFull,
            ),
            (
                BackupError::Seal {
                    path: "links/l1/secrets".into(),
                    source: io(K::Other),
                },
                K::Other,
            ),
            (
                BackupError::Wal {
                    store: "state",
                    source: StateError::Io(io(K::QuotaExceeded)),
                },
                K::QuotaExceeded,
            ),
            (
                BackupError::History(wyrm_history::store::Error::Io(io(K::NotFound))),
                K::NotFound,
            ),
            (
                BackupError::KeyFile {
                    file: "secrets.key",
                    source: Box::new(io(K::PermissionDenied)),
                },
                K::PermissionDenied,
            ),
            (
                BackupError::SealedFile {
                    src: PathBuf::from("/d/secrets.bin"),
                    source: Box::new(BackupError::File(file(K::Other))),
                },
                K::Other,
            ),
            (
                BackupError::LinkFile {
                    link: "l1".into(),
                    source: Box::new(BackupError::Seal {
                        path: "links/l1/files/x".into(),
                        source: io(K::StorageFull),
                    }),
                },
                K::StorageFull,
            ),
        ];
        for (e, kind) in held {
            assert_eq!(e.io_cause().map(std::io::Error::kind), Some(kind), "{e}");
        }
        let text_only = [
            BackupError::StorageClosed,
            BackupError::Request(RequestError::NoConfig),
            BackupError::LinkData {
                link: "l1".into(),
                source: crate::nofollow::NofollowError::TooManyFiles(5),
            },
            // redb refused for a reason that is no I/O error (`StorageError::Corrupted`)
            BackupError::History(wyrm_history::store::Error::Db("no".into())),
            BackupError::KeyFile {
                file: "secrets.key",
                source: "not hex".into(),
            },
            BackupError::KeyMissing { file: "state.key" },
        ];
        for e in text_only {
            assert!(e.io_cause().is_none(), "{e}");
        }
    }

    /// What fails while a backup is made is told apart by its type and keeps its
    /// cause; the job keeps the text; no error holds the passphrase.
    #[test]
    fn a_backup_that_fails_says_why_by_its_type() {
        let ctl = super::super::tests::control_tweaked("backup-typed-fail", |c| {
            c.backups.export_secrets = true;
        });
        ctl.apply(Op::Install(link_def("l1"))).unwrap();
        let d = ctl.cfg.data_dir.clone();
        // no storage in this broker
        let req = request(
            Kind::Broker,
            &[SectionName::Storage],
            passphrase(PASSPHRASE),
        );
        let e = ctl
            .write_backup(&req, &d.join("a"), &|_, _| {})
            .unwrap_err();
        assert!(matches!(e, BackupError::StorageClosed), "{e:?}");
        let e = ctl.backup_now(req, "user:a").unwrap_err();
        assert!(
            matches!(&e, NowError::Failed(BackupError::StorageClosed)),
            "{e:?}"
        );
        let job = ctl.backups.list().pop().unwrap();
        assert_eq!(
            (job.status, job.error.as_str()),
            (JobStatus::Failed, "storage: not open")
        );
        // a link nobody installed
        let e = ctl.link_backup_to("nope", &d.join("b")).unwrap_err();
        assert!(
            matches!(&e, BackupError::Request(RequestError::NoLink(l)) if l == "nope"),
            "{e:?}"
        );
        // the directory of the file is not there: the writer's error, with its cause
        let e = ctl
            .link_backup_to("l1", &d.join("missing").join("c"))
            .unwrap_err();
        assert!(
            matches!(&e, BackupError::Write(format::WriteError::Io { .. })),
            "{e:?}"
        );
        let cause = std::error::Error::source(&e)
            .and_then(|s| s.downcast_ref::<std::io::Error>())
            .map(std::io::Error::kind);
        assert_eq!(cause, Some(std::io::ErrorKind::NotFound));
        // a key file that is not a key: the error names the file and keeps the cause,
        // whose text is what it was
        let state_key = d.join("state.key");
        let kept = std::fs::read(&state_key).unwrap();
        std::fs::write(&state_key, b"not hex").unwrap();
        let req = request(Kind::Broker, &[], passphrase(PASSPHRASE));
        let e = ctl
            .write_backup(&req, &d.join("e"), &|_, _| {})
            .unwrap_err();
        assert!(
            matches!(
                &e,
                BackupError::KeyFile {
                    file: "state.key",
                    ..
                }
            ),
            "{e:?}"
        );
        assert!(std::error::Error::source(&e).is_some());
        assert!(!all_of(&e).contains(PASSPHRASE), "{e:?}");
        std::fs::write(&state_key, kept).unwrap();
        // a file with secrets and no key to seal it with
        let stage = d.join("stage");
        make_private_dir(&stage).unwrap();
        let st = Stager {
            dir: &stage,
            key: None,
        };
        let e = st.sealed_file("keys/state.key", &state_key).unwrap_err();
        assert!(
            matches!(
                &e,
                BackupError::SealedFile { src, source }
                    if *src == state_key && matches!(&**source, BackupError::NoKey { path } if path == "keys/state.key")
            ),
            "{e:?}"
        );
        let e = st.bytes("../a", b"x").unwrap_err();
        assert!(matches!(e, BackupError::Path(_)), "{e:?}");
        // a file of the link's private directory with a name no backup holds: the
        // error of that file, below the link's
        #[cfg(unix)]
        {
            let data = d.join("links").join("l1").join("data");
            std::fs::create_dir_all(&data).unwrap();
            std::fs::write(data.join("a:b"), b"x").unwrap();
            let e = ctl.link_backup_to("l1", &d.join("g")).unwrap_err();
            assert!(
                matches!(
                    &e,
                    BackupError::LinkFile { link, source }
                        if link == "l1" && matches!(&**source, BackupError::Path(_))
                ),
                "{e:?}"
            );
            assert_eq!(
                e.to_string(),
                "link l1: path \"data/files/a:b\": `\\`, `:` or a control character"
            );
            assert!(!d.join("g").exists());
        }
        // the link's private directory is a symlink: nothing is read through it
        #[cfg(unix)]
        {
            let data = d.join("links").join("l1").join("data");
            let _ = std::fs::remove_dir_all(&data);
            std::fs::create_dir_all(data.parent().unwrap()).unwrap();
            std::os::unix::fs::symlink(&d, &data).unwrap();
            let e = ctl.link_backup_to("l1", &d.join("f")).unwrap_err();
            assert!(
                matches!(&e, BackupError::LinkData { link, .. } if link == "l1"),
                "{e:?}"
            );
            assert!(!d.join("f").exists());
        }
        // a stage directory below a file
        std::fs::write(d.join("file"), b"x").unwrap();
        assert!(matches!(
            StageDir::new(&d.join("file")).map(|_| ()),
            Err(StageError::Dir(_))
        ));
    }

    /// A part of a kept backup: each refusal by its type.
    #[test]
    fn a_part_is_refused_by_its_rule() {
        let ctl = super::super::tests::control("backup-part-typed", false, |_| {});
        let job = ctl
            .backup_now(request(Kind::Broker, &[], SealWith::None), "user:a")
            .unwrap();
        let (data, size) = ctl.backup_part(&job.id, 0, 16).unwrap();
        assert_eq!((data.len(), size), (16, job.size));
        assert!(ctl.backup_part(&job.id, job.size, 16).unwrap().0.is_empty());
        let part = |id: &str, offset, len| ctl.backup_part(id, offset, len).unwrap_err();
        assert!(matches!(part("nope", 0, 1), PartError::NotFound(id) if id == "nope"));
        assert!(matches!(part(&job.id, 0, 0), PartError::Len));
        assert!(matches!(part(&job.id, 0, MAX_PART + 1), PartError::Len));
        assert!(matches!(
            part(&job.id, job.size + 1, 1),
            PartError::Offset { offset, size } if offset == job.size + 1 && size == job.size
        ));
        ctl.backups
            .update(&job.id, |j| j.status = JobStatus::Failed);
        assert!(matches!(
            part(&job.id, 0, 1),
            PartError::NotDone {
                status: JobStatus::Failed,
                ..
            }
        ));
        ctl.backups.update(&job.id, |j| j.status = JobStatus::Done);
        std::fs::remove_file(ctl.backups_dir().join(&job.file)).unwrap();
        let e = part(&job.id, 0, 1);
        assert!(
            matches!(&e, PartError::File(f) if f.source.kind() == std::io::ErrorKind::NotFound),
            "{e:?}"
        );
        // one job at a time
        ctl.backups.running.store(true, Ordering::SeqCst);
        let e = ctl
            .backup_start(request(Kind::Broker, &[], SealWith::None), "user:a")
            .unwrap_err();
        assert!(matches!(e, StartError::Running), "{e:?}");
        let e = ctl
            .backup_now(request(Kind::Broker, &[], SealWith::None), "user:a")
            .unwrap_err();
        assert!(matches!(e, NowError::Refused(StartError::Running)), "{e:?}");
        ctl.backups.running.store(false, Ordering::SeqCst);
    }

    #[test]
    fn broker_made_secrets_stay_out_of_a_backup() {
        let secret = |v: &[u8]| Zeroizing::new(v.to_vec());
        let all = BTreeMap::from([
            (wyrm_link_sdk::REQUESTER_KEY.to_owned(), secret(b"seed")),
            (AGENT_KEY_REF.to_owned(), secret(b"agent")),
            (
                wyrm_link_sdk::driver::persist::STORE_KEY.to_owned(),
                secret(b"store"),
            ),
            ("password".to_owned(), secret(b"pw")),
        ]);
        let out = exported_secrets(all);
        let names: Vec<&str> = out.keys().map(String::as_str).collect();
        // the identity keys stay; the key of the private files and what a
        // person entered go, sealed
        assert_eq!(
            names,
            [wyrm_link_sdk::driver::persist::STORE_KEY, "password"]
        );
        assert!(broker_made_secret(wyrm_link_sdk::REQUESTER_KEY));
        assert!(broker_made_secret("agent_key"));
    }
}
