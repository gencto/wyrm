//! Restore from a backup file (ADR 0048 §3.5, §3.6).
//!
//! * A file comes in parts, as ADR 0028: `sys/backups/~act/restore_begin
//!   {size}` → `{upload, part_size}`, `restore_part {upload, offset, data}`
//!   (in order, up to 16 MiB each) → `{received}`, `restore_abort`. It is
//!   kept in `data_dir/backups/.upload-<id>` until it is used, aborted (an
//!   abort while a restore reads it takes effect when that call ends) or
//!   an hour passed without a part.
//! * `sys/links/~act/install_backup {upload | file, id?, accept,
//!   passphrase?}` installs the link of a `.wyrm-link`: under its own id or
//!   a new one, on this broker or another. An existing link of that id is
//!   replaced in place, after a restore point of it is taken.
//!
//! Nothing of a file is used before the whole of it is checked against its
//! manifest, and nothing sealed without the key that proves the manifest
//! authentic (`wyrm_admin::backup`).

use super::backups::{
    broker_made_secret, link_prefix, make_private_dir, FileError, StageDir, StageError,
};
use super::consent::LinkRights;
use super::definition::{Against, Definition, DefinitionError};
use super::*;
use crate::backup::{self as format, Kind, Manifest, SectionName};
use wyrm_core::decode::{self, ArgValue, DecodeError};
use zeroize::Zeroizing;

/// Largest file taken in parts.
pub const MAX_UPLOAD: u64 = 64 << 30;
/// Largest link backup installed.
pub const MAX_LINK_BACKUP: u64 = 8 << 30;
/// Uploads open at once.
const MAX_UPLOADS: usize = 2;
/// An upload nobody added to for this long is removed.
const UPLOAD_STALE_S: u64 = 3600;

/// Names beside a link's `data` directory while a restore replaces it.
const RESTORING: &str = "data.restoring";
const REPLACED: &str = "data.replaced";
const DONE: &str = "data.done";

/// Why an upload is refused (`restore_begin`, `restore_part`, and a restore
/// that takes the file). To a caller: [`UploadError::status`].
#[derive(Debug, thiserror::Error)]
pub enum UploadError {
    #[error("size: 1 to {} bytes", MAX_UPLOAD)]
    Size,
    /// MiB the file needs (itself, and what is opened out of it) and MiB free.
    #[error("the file needs about {want:.0} MiB on the disk of data_dir, {free:.0} MiB are free")]
    DiskFull { want: f64, free: f64 },
    /// No random id for it.
    #[error("{0}")]
    NoRandomness(#[source] wyrm_core::rand::NoRandomness),
    #[error("{} uploads are open; finish or abort one", MAX_UPLOADS)]
    TooMany,
    #[error("data: 1 to {} bytes", backups::MAX_PART)]
    PartSize,
    #[error("upload {0}")]
    NotFound(String),
    /// A part that does not start where the last one ended.
    #[error("offset {offset}: the next part starts at {next}")]
    OutOfOrder { offset: u64, next: u64 },
    /// A part that ends beyond the size `restore_begin` was given.
    #[error("more than the {size} bytes of restore_begin")]
    TooLong { size: u64 },
    /// Taken for a restore before its last part came.
    #[error("upload {id}: {received} of {size} bytes received")]
    Incomplete {
        id: String,
        received: u64,
        size: u64,
    },
    /// A restore reads it now.
    #[error("the upload is in use")]
    InUse,
    /// The directory of the uploads or the file of this one.
    #[error(transparent)]
    File(#[from] FileError),
}

impl UploadError {
    pub fn status(&self) -> Status {
        match self {
            UploadError::Size | UploadError::PartSize | UploadError::Incomplete { .. } => {
                Status::InvalidParameter
            }
            UploadError::DiskFull { .. } => Status::ResourceExhausted,
            UploadError::TooMany | UploadError::InUse => Status::Busy,
            UploadError::NotFound(_) => Status::NotFound,
            UploadError::OutOfOrder { .. } | UploadError::TooLong { .. } => Status::OutOfRange,
            UploadError::NoRandomness(_) | UploadError::File(_) => Status::InternalError,
        }
    }
}

impl From<UploadError> for LinkError {
    fn from(e: UploadError) -> Self {
        LinkError::new(e.status(), e.to_string())
    }
}

/// Why the history rows of a link backup were not written
/// (`Control::place_link_history`). The link is restored without them.
#[derive(Debug, thiserror::Error)]
pub enum HistoryError {
    /// A page of the stage directory.
    #[error(transparent)]
    File(#[from] FileError),
    #[error("{0}")]
    Page(#[source] wyrm_core::codec::CodecError),
    /// A page that is no list of rows `[key, t, v, q]`, or a field of a row
    /// of the wrong type (a quality code that is none among them).
    #[error("history: {0}")]
    Row(#[source] DecodeError),
    /// A row's key is no path under its link.
    #[error("history: key {key:?}: {source}")]
    Key {
        key: String,
        #[source]
        source: wyrm_core::keyspace::KeyError,
    },
    #[error("{0}")]
    Store(#[source] wyrm_history::store::Error),
    #[error("history: no series")]
    NoSeries,
}

/// Why a backup file was not read as a link's, or the link of one was not
/// installed or given its data back (`install_backup`, the links of
/// `restore_apply {mode: add}`, [`Control::link_restore_data`]). A refusal of
/// another operation of the broker is kept as the `LinkError` it gave. No
/// variant holds a passphrase, a key, a secret or a byte of a file.
#[derive(Debug, thiserror::Error)]
pub enum RestoreError {
    /// `install_backup` without `file` and without `upload`.
    #[error("file or upload: required")]
    NoFile,
    #[error(transparent)]
    Upload(#[from] UploadError),
    /// The file is no backup, or a file of it is not what its manifest says.
    #[error(transparent)]
    Read(#[from] format::ReadError),
    /// No key for it: the passphrase is missing or wrong, the backup is
    /// sealed for another broker, or its manifest was changed.
    #[error(transparent)]
    Key(#[from] format::KeyError),
    /// A key file of this broker does not load.
    #[error("{file}: {source}")]
    KeyFile {
        file: &'static str,
        #[source]
        source: secret::Error,
    },
    #[error("a broker backup: restore it from System, not as a link")]
    BrokerBackup,
    /// MiB the files open into and MiB free.
    #[error(
        "the backup opens into about {want:.0} MiB on the disk of data_dir, {free:.0} MiB \
         are free: nothing of it is opened"
    )]
    NoRoom { want: f64, free: f64 },
    #[error(transparent)]
    File(#[from] FileError),
    #[error(transparent)]
    Stage(#[from] StageError),
    /// The task that read or placed the files ended without an answer.
    #[error("{0}")]
    Task(#[source] tokio::task::JoinError),
    /// The link's definition (`link.cbor` at `path`) does not decode.
    #[error("{path}: {source}")]
    Settings {
        path: String,
        #[source]
        source: minicbor::decode::Error,
    },
    /// The id of the backup's link, or the id asked for, is no link id, or
    /// one a broker keeps for itself (`crate::registry`, as it says it).
    #[error("{0}")]
    LinkId(#[source] crate::registry::LinkIdError),
    /// The link's secrets do not decode.
    #[error("{0}")]
    SecretsDecode(#[source] wyrm_core::codec::CodecError),
    /// The link's secrets are no map of bytes by name.
    #[error("{path}: {source}")]
    SecretsShape {
        path: String,
        #[source]
        source: DecodeError,
    },
    /// The package files of the backup were not packed again
    /// (`packages::repack`, as it says it).
    #[error("{0}")]
    Repack(String),
    /// The package of the backup does not pass the validator of an install
    /// (`packages::unpack`, as it says it).
    #[error("the package of the backup: {0}")]
    PackageInvalid(String),
    /// The link or its package is held by another operation (`busy`).
    #[error("{}", .0.message)]
    Busy(LinkError),
    /// What the link and the package it brings ask for was not accepted.
    #[error(
        "the link {link} of the backup asks for: {}. Nothing is installed: read them, then \
         install again with Accept Requested Rights",
        .asks.join("; ")
    )]
    Asks { link: String, asks: Vec<String> },
    #[error("link {0} is defined in wyrmd.json5: not replaced")]
    ConfigLink(String),
    /// The link exists with another driver or mode than the backup's.
    #[error(
        "link {id} exists and runs {here} ({}); the backup is of {backup} ({})",
        .here_mode.name(),
        .backup_mode.name()
    )]
    OtherLink {
        id: String,
        here: String,
        here_mode: Mode,
        backup: String,
        backup_mode: Mode,
    },
    /// The params of the backup hold a secret (`secrets::lint_params`, as it
    /// says it).
    #[error(transparent)]
    Params(#[from] crate::secrets::SecretInParams),
    /// An agent link whose params name what they may not.
    #[error("{}", .0.message)]
    AgentRefs(LinkError),
    /// The driver of the backup runs from a package that is not here.
    #[error("{}", .0.message)]
    NoPackage(LinkError),
    #[error("driver {0} is not built into this broker")]
    NoDriver(String),
    /// The driver refuses the params of the backup.
    #[error("{}", .0.message)]
    DriverParams(LinkError),
    /// A directory of its params is one that only the broker reads (ADR 0085).
    #[error("{}", .0.message)]
    Roots(LinkError),
    /// A grant of the backup's link that no link may hold
    /// (`registry::check_grant`, as it says it).
    #[error("grant: {0}")]
    Grant(#[source] crate::registry::GrantError),
    #[error("link id {0:?} is a downstream site or an operator of this broker")]
    IdTaken(String),
    #[error(
        "package {name} {version} is installed here with other content than the \
         backup holds"
    )]
    PackageContent { name: String, version: String },
    #[error(
        "package {name} {here} is installed here; the backup holds {backup}. One version per \
         package: update or roll back the package first, or restore the backup \
         without its package section"
    )]
    PackageVersion {
        name: String,
        here: String,
        backup: String,
    },
    #[error("package {0} is not installed here and the backup does not hold it")]
    PackageMissing(String),
    #[error("the backup holds package {holds}, the link runs {runs}")]
    PackageOther { holds: String, runs: String },
    #[error("process links need a tls/ listener on the broker")]
    NoListener,
    /// The package was not put beside the installed ones
    /// (`packages::Unpacked::commit`, as it says it).
    #[error("{0}")]
    PackageCommit(String),
    /// Its component was not published (as `Control::publish_component` says it).
    #[error("{0}")]
    Component(#[source] super::ComponentError),
    /// The registry did not take the package or the link's params.
    #[error("{0}")]
    Registry(#[source] StateError),
    /// The package's node was not declared.
    #[error("{0}")]
    Declare(LinkError),
    /// No restore point of the link that is replaced (as
    /// `Admin::take_restore_point` says it).
    #[error("{0}")]
    RestorePoint(#[source] super::updates::TakePointError),
    #[error("{}", .0.message)]
    Stop(LinkError),
    #[error("{}", .0.message)]
    Start(LinkError),
    /// The new link was not installed.
    #[error("{}", .0.message)]
    Install(LinkError),
    #[error("{}", .0.message)]
    SetGrant(LinkError),
    /// A step after the install of a new link failed (`error`), and the link
    /// was removed again as `sys/links ▸ remove` removes one.
    #[error("{error}; link {id}, which this restore installed, is removed again")]
    TakenBack {
        id: String,
        error: Box<RestoreError>,
    },
    /// A step after the install of a new link failed (`error`), and the link
    /// stays.
    #[error(
        "{error}; link {id}, which this restore installed, stays and does not run; what the \
         backup holds for it beyond its settings may be missing: {why}"
    )]
    LinkStays {
        id: String,
        error: Box<RestoreError>,
        why: Kept,
    },
    /// Fails closed: the key of the old `api_base` would stay with the new one.
    #[error(
        "the agent's API key for the old api_base cannot be dropped ({0}); \
         nothing is restored"
    )]
    AgentKey(#[source] secret::Error),
    /// The link has no private directory (its id is no link id).
    #[error("{}", .0.message)]
    DataDir(LinkError),
    #[error("{}: no parent", .0.display())]
    NoParent(PathBuf),
    /// A directory of the new data was not made without following a link
    /// (`crate::nofollow`, as it says it).
    #[error("{0}")]
    Dir(String),
    /// A file of the backup's data without a file name.
    #[error("unsafe path {0}")]
    UnsafePath(String),
    #[error("the backup holds a framework tree without its store key")]
    NoStoreKey,
    #[error("the framework tree of the backup: {0}")]
    Rebind(#[source] wyrm_link_sdk::driver::persist::RebindError),
    /// The secret store did not take the link's secrets.
    #[error("secrets: {0}")]
    Secrets(#[source] secret::Error),
    #[error("no link {0}")]
    NoLink(String),
    #[error("{}: no private data in it", .0.display())]
    NoData(PathBuf),
}

/// The steps of the swap of a restore ([`Control::swap_link_data`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Swap {
    Aside,
    InPlace,
    Secrets,
    Committed,
    Done,
}

/// A file being uploaded in parts into `data_dir/backups/.upload-<id>`.
pub struct Upload {
    pub size: u64,
    /// Bytes written so far: the offset of the next part.
    pub received: u64,
    /// Unix seconds of the last part.
    pub touched: u64,
    /// Used by a restore that runs now: not removed as stale.
    pub busy: bool,
    /// `restore_abort` came while it was busy: removed when that call
    /// lets it go, whatever its outcome.
    pub dropped: bool,
}

/// An upload a call reads ([`Control::upload_take`]): its file, held in
/// use until [`UploadUse::release`]. A call that ends early (its future
/// dropped, the invoke's time limit) lets it go when this drops: kept for
/// another try, or removed when `restore_abort` dropped it meanwhile.
pub(super) struct UploadUse {
    ctl: Arc<Control>,
    id: String,
    path: PathBuf,
    released: bool,
}

impl UploadUse {
    /// The file of the upload.
    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    /// The call ended: `remove` deletes the upload, else it may be used
    /// again.
    pub(super) fn release(mut self, remove: bool) {
        self.released = true;
        self.ctl.upload_release(&self.id, remove);
    }
}

impl Drop for UploadUse {
    fn drop(&mut self) {
        if !self.released {
            self.ctl.upload_release(&self.id, false);
        }
    }
}

/// Room kept free on the disk of `data_dir` beyond what a restore opens.
const KEEP_FREE: u64 = 64 << 20;

/// The disk room `files` of a backup need to be opened: their bytes, and
/// once more the largest sealed one (it is checked whole before it is
/// opened), plus [`KEEP_FREE`].
pub(super) fn extract_need<'a>(files: impl Iterator<Item = &'a format::FileEntry>) -> u64 {
    let (mut sum, mut sealed) = (0u64, 0u64);
    for f in files {
        sum = sum.saturating_add(f.size);
        if f.sealed {
            sealed = sealed.max(f.size);
        }
    }
    sum.saturating_add(sealed).saturating_add(KEEP_FREE)
}

/// `Err` when `need` bytes do not fit into `free_mib` (`None`: unknown on
/// this host, nothing is refused).
fn room(free_mib: Option<f64>, need: u64) -> Result<(), RestoreError> {
    let want = need as f64 / f64::from(1 << 20);
    match free_mib {
        Some(free) if free < want => Err(RestoreError::NoRoom { want, free }),
        _ => Ok(()),
    }
}

/// Why a new link that a failed restore installed is not removed again, and
/// how to go on ([`RestoreError::LinkStays`]).
#[derive(Debug, thiserror::Error)]
pub enum Kept {
    /// A link with a certificate that the broker runs (a process link).
    #[error(
        "it has a certificate, and the id of a link removed with one is never used again, \
         so the broker does not remove it on its own. Install its link backup again with \
         sys/links ▸ install_backup (an existing link is replaced in place), or remove it \
         and restore it under another id"
    )]
    Certificate,
    /// An external link: its token went nowhere with the failed answer.
    #[error(
        "it has a certificate, and the id of a link removed with one is never used again, \
         so the broker does not remove it on its own. Its token was shown to nobody and \
         nothing connects as it: remove it and restore it under another id"
    )]
    External,
    /// The removal failed, as it says it.
    #[error(
        "it was not removed ({}). Remove it with sys/links ▸ remove, then restore again",
        .0.message
    )]
    NotRemoved(LinkError),
}

/// A link whose removal would retire its id (`Registry`, `Op::Remove`: it is
/// remote, or was once and still has its token): a failed restore leaves it
/// to the operator. `None`: its id comes back with a removal, and a failed
/// restore removes it.
fn kept_with_its_id(def: &LinkDef) -> Option<Kept> {
    match def.mode {
        Mode::External => Some(Kept::External),
        Mode::Process => Some(Kept::Certificate),
        Mode::Embedded if !def.token_hash.is_empty() => Some(Kept::Certificate),
        Mode::Embedded => None,
    }
}

/// What a `.wyrm-link` holds, read and checked, its files opened into a
/// private stage directory (removed with this value).
pub(super) struct LinkRestore {
    pub manifest: Manifest,
    pub def: LinkDef,
    /// The package of the backup, checked and unpacked as any install's.
    pub package: Option<packages::Unpacked>,
    /// The link's secrets (`data`), without the broker-made ones.
    pub secrets: BTreeMap<String, Zeroizing<Vec<u8>>>,
    pub has_data: bool,
    /// Files of the link's private directory, relative to it.
    pub files: Vec<String>,
    /// History pages in the stage directory.
    pub history: Vec<PathBuf>,
    stage: StageDir,
}

/// Where the parts of one link are in a backup.
pub(super) struct LinkLayout {
    /// The `link.cbor`.
    pub settings: String,
    /// `<base>/secrets` and `<base>/files/**`.
    pub data: Option<String>,
    /// `<base>/files/**`, the package's files.
    pub package: Option<String>,
    /// Prefix of the history pages.
    pub history: Option<String>,
}

impl LinkLayout {
    /// A `.wyrm-link`.
    fn link(m: &Manifest) -> Self {
        let has = |s: SectionName| m.section(s).is_some();
        Self {
            settings: "settings/link.cbor".into(),
            data: has(SectionName::Data).then(|| "data".to_owned()),
            package: has(SectionName::Package).then(|| "package".to_owned()),
            history: has(SectionName::History).then(|| "history/".to_owned()),
        }
    }

    /// The link `id` of a broker backup, with its package `package` when
    /// the backup holds it.
    pub(super) fn in_broker(m: &Manifest, id: &str, package: Option<&str>) -> Self {
        let listed = |p: String| {
            m.sections
                .iter()
                .any(|s| s.files.iter().any(|f| f.path == p))
        };
        Self {
            settings: format!("links/{id}/link.cbor"),
            data: listed(format!("links/{id}/secrets")).then(|| format!("links/{id}")),
            package: package
                .filter(|n| listed(format!("packages/{n}/files/{}", packages::MANIFEST)))
                .map(|n| format!("packages/{n}")),
            history: None,
        }
    }
}

impl LinkRestore {
    /// A backup holds the package that its link runs on, or none: what is asked and what is
    /// installed are of one package.
    fn check_package(&self) -> Result<(), RestoreError> {
        let driver = &self.def.driver;
        let on = driver.strip_prefix(packages::DRIVER_PREFIX);
        match &self.package {
            Some(p) if on != Some(p.def.name.as_str()) => Err(RestoreError::PackageOther {
                holds: p.def.name.clone(),
                runs: on.unwrap_or(driver).to_owned(),
            }),
            _ => Ok(()),
        }
    }

    fn files_dir(&self) -> PathBuf {
        self.stage.0.join("files")
    }

    fn package_dir(&self) -> PathBuf {
        self.stage.0.join("package")
    }
}

impl Control {
    fn upload_path(&self, id: &str) -> PathBuf {
        self.backups_dir().join(format!(".upload-{id}"))
    }

    fn uploads(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Upload>> {
        self.backups()
            .uploads
            .lock()
            .unwrap_or_else(|p| p.into_inner())
    }

    /// Start an upload of `size` bytes; its id.
    fn upload_begin(&self, size: u64) -> Result<String, UploadError> {
        if size == 0 || size > MAX_UPLOAD {
            return Err(UploadError::Size);
        }
        if let Some(free) = disk_free_mib(&self.cfg.data_dir) {
            // the file, and what is opened out of it
            let want = (size.saturating_mul(2) + (64 << 20)) as f64 / f64::from(1 << 20);
            if free < want {
                return Err(UploadError::DiskFull { want, free });
            }
        }
        make_private_dir(&self.backups_dir())?;
        let mut r = [0u8; 8];
        wyrm_core::rand::fill(&mut r).map_err(UploadError::NoRandomness)?;
        let id = hex::encode(r);
        let mut ups = self.uploads();
        if ups.len() >= MAX_UPLOADS {
            return Err(UploadError::TooMany);
        }
        let path = self.upload_path(&id);
        secret::write_private(&path, &[]).map_err(|e| FileError::new(&path, e))?;
        ups.insert(
            id.clone(),
            Upload {
                size,
                received: 0,
                touched: now_s(),
                busy: false,
                dropped: false,
            },
        );
        Ok(id)
    }

    /// The next part of an upload; the bytes held after it.
    fn upload_part(&self, id: &str, offset: u64, data: &[u8]) -> Result<u64, UploadError> {
        use std::io::Write;
        if data.is_empty() || data.len() as u64 > backups::MAX_PART {
            return Err(UploadError::PartSize);
        }
        let mut ups = self.uploads();
        let up = ups
            .get_mut(id)
            .ok_or_else(|| UploadError::NotFound(id.to_owned()))?;
        if offset != up.received {
            return Err(UploadError::OutOfOrder {
                offset,
                next: up.received,
            });
        }
        if up.received + data.len() as u64 > up.size {
            return Err(UploadError::TooLong { size: up.size });
        }
        let path = self.upload_path(id);
        let internal = |e: std::io::Error| FileError::new(&path, e);
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .map_err(internal)?;
        f.write_all(data).map_err(internal)?;
        f.sync_data().map_err(internal)?;
        up.received += data.len() as u64;
        up.touched = now_s();
        Ok(up.received)
    }

    /// A complete upload, marked in use until the [`UploadUse`] is
    /// released or dropped.
    pub(super) fn upload_take(self: &Arc<Self>, id: &str) -> Result<UploadUse, UploadError> {
        let mut ups = self.uploads();
        let up = ups
            .get_mut(id)
            .ok_or_else(|| UploadError::NotFound(id.to_owned()))?;
        if up.received != up.size {
            return Err(UploadError::Incomplete {
                id: id.to_owned(),
                received: up.received,
                size: up.size,
            });
        }
        if up.busy {
            return Err(UploadError::InUse);
        }
        up.busy = true;
        up.touched = now_s();
        Ok(UploadUse {
            ctl: self.clone(),
            id: id.to_owned(),
            path: self.upload_path(id),
            released: false,
        })
    }

    /// Let an upload go: `remove` deletes it, else it may be used again
    /// (unless `restore_abort` dropped it meanwhile).
    fn upload_release(&self, id: &str, remove: bool) {
        let mut ups = self.uploads();
        if remove || ups.get(id).is_some_and(|u| u.dropped) {
            self.forget_upload(&mut ups, id);
        } else if let Some(up) = ups.get_mut(id) {
            up.busy = false;
            up.touched = now_s();
        }
    }

    /// `restore_abort`: the upload goes now, or, while a restore reads it,
    /// once that call ends. A caller that lost the answer of that call
    /// (a reach error) can abort it at once and does not hold one of the
    /// [`MAX_UPLOADS`] places for an hour. An unknown id is no error: it
    /// was used or removed already.
    fn upload_abort(&self, id: &str) {
        let mut ups = self.uploads();
        match ups.get_mut(id) {
            Some(up) if up.busy => up.dropped = true,
            Some(_) => self.forget_upload(&mut ups, id),
            None => {}
        }
    }

    /// Remove the upload `id` and its file: a scratch file, whose removal
    /// error is only logged (A3).
    fn forget_upload(&self, ups: &mut BTreeMap<String, Upload>, id: &str) {
        ups.remove(id);
        wyrm_core::files::discard(&self.upload_path(id));
    }

    /// Remove uploads nobody touched for an hour.
    pub(super) fn drop_stale_uploads(&self) {
        let now = now_s();
        let mut ups = self.uploads();
        let stale: Vec<String> = ups
            .iter()
            .filter(|(_, u)| !u.busy && u.touched + UPLOAD_STALE_S < now)
            .map(|(id, _)| id.clone())
            .collect();
        for id in stale {
            self.forget_upload(&mut ups, &id);
        }
    }

    /// Before any file of a backup is opened: `need` bytes
    /// ([`extract_need`]) must fit on the disk of `data_dir`. The upload
    /// was checked against its own size only, and its content is larger.
    pub(super) fn room_for(&self, need: u64) -> Result<(), RestoreError> {
        room(disk_free_mib(&self.cfg.data_dir), need)
    }

    /// The key of a backup read here: `None` for one without sealed files.
    pub(super) fn backup_key(
        &self,
        manifest: &Manifest,
        passphrase: Option<&[u8]>,
    ) -> Result<Option<format::MasterKey>, RestoreError> {
        if manifest.sealed.how == crate::backup::How::None {
            return Ok(None);
        }
        let secrets_key = secret::load_or_create_key(&self.cfg.data_dir.join("secrets.key"))
            .map_err(|source| RestoreError::KeyFile {
                file: "secrets.key",
                source,
            })?;
        Ok(Some(manifest.key(passphrase, Some(&secrets_key))?))
    }

    /// Read the link backup at `path`: every file checked, the manifest
    /// proved authentic with the key (`passphrase`, or this broker's for a
    /// restore point), its files opened into a stage directory. Blocking.
    pub(super) fn read_link_backup(
        &self,
        path: &Path,
        passphrase: Option<&[u8]>,
    ) -> Result<LinkRestore, RestoreError> {
        let mut r = format::Reader::open(path, MAX_LINK_BACKUP)?;
        let manifest = r.manifest().clone();
        if manifest.kind != Kind::Link {
            return Err(RestoreError::BrokerBackup);
        }
        r.verify(|_, _| {})?;
        let key = self.backup_key(&manifest, passphrase)?;
        let key = key.as_ref();
        self.read_link_parts(&mut r, key, &LinkLayout::link(&manifest))
    }

    /// The link whose files are laid out as `lay` says in the backup `r`
    /// (already verified), opened into a stage directory.
    pub(super) fn read_link_parts<R: std::io::Read + std::io::Seek>(
        &self,
        r: &mut format::Reader<R>,
        key: Option<&format::MasterKey>,
        lay: &LinkLayout,
    ) -> Result<LinkRestore, RestoreError> {
        let manifest = r.manifest().clone();
        let paths: Vec<String> = manifest
            .sections
            .iter()
            .flat_map(|s| s.files.iter().map(|f| f.path.clone()))
            .collect();
        let def: LinkDef =
            minicbor::decode(&r.read(&lay.settings)?).map_err(|source| RestoreError::Settings {
                path: lay.settings.clone(),
                source,
            })?;
        crate::registry::validate_link_id(&def.id).map_err(RestoreError::LinkId)?;
        // what this link's parts open into must fit, before any of it is
        let prefixes: Vec<String> = [&lay.data, &lay.package]
            .into_iter()
            .flatten()
            .map(|b| format!("{b}/files/"))
            .chain(lay.history.clone())
            .collect();
        self.room_for(extract_need(
            manifest
                .sections
                .iter()
                .flat_map(|s| &s.files)
                .filter(|f| prefixes.iter().any(|p| f.path.starts_with(p))),
        ))?;
        let backups = self.backups_dir();
        make_private_dir(&backups)?;
        let stage = StageDir::new(&backups)?;
        let mut out = LinkRestore {
            manifest: manifest.clone(),
            def,
            package: None,
            secrets: BTreeMap::new(),
            has_data: false,
            files: Vec::new(),
            history: Vec::new(),
            stage,
        };
        if let Some(base) = &lay.data {
            out.has_data = true;
            let secrets = format!("{base}/secrets");
            let plain = r.read_plain(&secrets, key)?;
            let all = wyrm_core::codec::from_slice::<Value>(&plain)
                .map_err(RestoreError::SecretsDecode)?;
            let all = decode::map_of::<Vec<u8>>("", all).map_err(|source| {
                RestoreError::SecretsShape {
                    path: secrets.clone(),
                    source,
                }
            })?;
            for (name, b) in all {
                if !broker_made_secret(&name) {
                    out.secrets.insert(name, Zeroizing::new(b));
                }
            }
            let prefix = format!("{base}/files/");
            for path in &paths {
                if let Some(rel) = path.strip_prefix(&prefix) {
                    r.extract(path, &out.files_dir().join(rel), key)?;
                    out.files.push(rel.to_owned());
                }
            }
        }
        if let Some(base) = &lay.package {
            let prefix = format!("{base}/files/");
            for path in &paths {
                if let Some(rel) = path.strip_prefix(&prefix) {
                    r.extract(path, &out.package_dir().join(rel), None)?;
                }
            }
            // Nothing of the backup says what the package is: its files go
            // through the validator of every install (entry inside the
            // package, requester grants, world and capabilities), which
            // builds the record.
            let source = format!("backup {}@{}", out.def.id, manifest.site);
            out.package = Some(checked_package(
                &out.package_dir(),
                &self.packages_root(),
                &source,
            )?);
        }
        if let Some(prefix) = &lay.history {
            for (i, path) in paths.iter().filter(|p| p.starts_with(prefix)).enumerate() {
                let dest = out.stage.0.join("history").join(format!("{i:05}.cbor"));
                r.extract(path, &dest, None)?;
                out.history.push(dest);
            }
        }
        Ok(out)
    }

    /// Put the secrets and the private files of a link backup in place for
    /// the link `id`, which must be stopped: its `data` directory is
    /// replaced, then its secrets are set (the broker-made ones stay as they
    /// are). All of it or nothing: on an error, and after a broker that
    /// ended in the middle ([`Self::recover_link`]), the link has the data
    /// and the secrets it had before.
    fn place_link_data(&self, id: &str, r: &LinkRestore) -> Result<(), RestoreError> {
        self.place_link_data_upto(id, r, Swap::Done)
    }

    fn place_link_data_upto(
        &self,
        id: &str,
        r: &LinkRestore,
        upto: Swap,
    ) -> Result<(), RestoreError> {
        if !r.has_data {
            return Ok(());
        }
        // what an earlier restore that did not end left
        self.recover_link(id);
        // The new directory is built beside the old one. Every directory
        // and file is made new and no symlink is followed
        // (`crate::nofollow`): what the link left under these names is
        // removed as what it is, never written through.
        let data = self.link_data_dir(id).map_err(RestoreError::DataDir)?;
        let parent = data
            .parent()
            .ok_or_else(|| RestoreError::NoParent(data.clone()))?;
        let fresh = parent.join(RESTORING);
        crate::nofollow::new_private_dir(&fresh).map_err(|e| RestoreError::Dir(e.to_string()))?;
        let filled = (|| {
            for rel in &r.files {
                let rel_path = Path::new(rel);
                let name = rel_path
                    .file_name()
                    .ok_or_else(|| RestoreError::UnsafePath(rel.clone()))?;
                let dir =
                    crate::nofollow::make_dirs(&fresh, rel_path.parent().unwrap_or(Path::new("")))
                        .map_err(|e| RestoreError::Dir(e.to_string()))?;
                let (from, to) = (r.files_dir().join(rel), dir.join(name));
                // the stage is on the same disk; a copy when it is not
                if std::fs::rename(&from, &to).is_err() {
                    let mut src =
                        std::fs::File::open(&from).map_err(|e| FileError::new(&from, e))?;
                    let mut dst = crate::nofollow::create_new(&to, None)
                        .map_err(|e| FileError::new(&to, e))?;
                    std::io::copy(&mut src, &mut dst).map_err(|e| FileError::new(&to, e))?;
                    dst.sync_all().map_err(|e| FileError::new(&to, e))?;
                }
            }
            // the framework tree is bound to its link's id: under a new id
            // it is sealed again for it, with the store key that came with
            // it. Done in the new directory, before anything is swapped.
            let tree = fresh.join(wyrm_link_sdk::driver::persist::TREE_FILE);
            if id != r.def.id && tree.is_file() {
                let key = r
                    .secrets
                    .get(wyrm_link_sdk::driver::persist::STORE_KEY)
                    .and_then(|k| <[u8; 32]>::try_from(&k[..]).ok())
                    .map(Zeroizing::new)
                    .ok_or(RestoreError::NoStoreKey)?;
                let sealed = std::fs::read(&tree).map_err(|e| FileError::new(&tree, e))?;
                let bound = wyrm_link_sdk::driver::persist::rebind(&sealed, &key, &r.def.id, id)
                    .map_err(RestoreError::Rebind)?;
                secret::write_private(&tree, &bound).map_err(|e| FileError::new(&tree, e))?;
            }
            Ok::<(), RestoreError>(())
        })();
        if let Err(e) = filled {
            // what was opened into it is the link's data in the clear
            if let Err(r) = crate::nofollow::remove_any(&fresh) {
                tracing::error!(
                    link = id,
                    "{} stays with restored data: {r}",
                    fresh.display()
                );
            }
            return Err(e);
        }
        let swapped = self.swap_link_data(id, parent, &r.secrets, upto);
        if swapped.is_err() {
            self.recover_link(id);
        }
        swapped
    }

    /// The swap of a restore, in steps that [`Self::recover_link`] can undo
    /// or finish from wherever a broker ended:
    ///
    /// 1. `data` → `data.replaced` (the old data, kept);
    /// 2. `data.restoring` → `data`;
    /// 3. the new secrets, with the old ones kept beside them in the same
    ///    save of the store;
    /// 4. `data.replaced` → `data.done`: the restore is committed;
    /// 5. the kept secrets are forgotten, `data.done` is removed.
    ///
    /// Until step 4 the old data and the old secrets are both there and a
    /// recovery puts them back; after it the new ones stay. `upto` ends it
    /// early (tests: a broker that ended after that step).
    fn swap_link_data(
        &self,
        id: &str,
        parent: &Path,
        secrets: &BTreeMap<String, Zeroizing<Vec<u8>>>,
        upto: Swap,
    ) -> Result<(), RestoreError> {
        let (data, fresh) = (parent.join("data"), parent.join(RESTORING));
        let (old, done) = (parent.join(REPLACED), parent.join(DONE));
        std::fs::rename(&data, &old).map_err(|e| FileError::new(&data, e))?;
        if upto == Swap::Aside {
            return Ok(());
        }
        std::fs::rename(&fresh, &data).map_err(|e| FileError::new(&data, e))?;
        if upto == Swap::InPlace {
            return Ok(());
        }
        self.secrets
            .replace_stashed(id, secrets)
            .map_err(RestoreError::Secrets)?;
        if upto == Swap::Secrets {
            return Ok(());
        }
        std::fs::rename(&old, &done).map_err(|e| FileError::new(&old, e))?;
        if upto == Swap::Committed {
            return Ok(());
        }
        if let Err(e) = self.secrets.unstash(id, false) {
            warn!(link = id, "kept secrets of the restore: {e}");
        }
        // the data before the restore, replaced
        if let Err(e) = crate::nofollow::remove_any(&done) {
            warn!(link = id, "{} stays: {e}", done.display());
        }
        Ok(())
    }

    /// Undo or finish a restore of the private data of link `id` that did
    /// not reach its end (an error, a broker that ended): while
    /// `data.replaced` is there the restore was not committed, and the old
    /// data and the old secrets come back; else what it left is removed.
    /// Nothing to do is the common case. A name that is a symlink is removed
    /// as one, never followed or moved into place.
    pub(super) fn recover_link(&self, id: &str) {
        let Ok(dir) = self.link_dir(id) else {
            return;
        };
        let (data, fresh) = (dir.join("data"), dir.join(RESTORING));
        let (old, done) = (dir.join(REPLACED), dir.join(DONE));
        let real_dir = std::fs::symlink_metadata(&old).is_ok_and(|m| m.is_dir());
        // each holds the link's data (restored, replaced or the old copy)
        let remove = |p: &std::path::Path| {
            if let Err(e) = crate::nofollow::remove_any(p) {
                warn!(link = id, "{} stays: {e}", p.display());
            }
        };
        if real_dir {
            remove(&data);
            match std::fs::rename(&old, &data) {
                Ok(()) => info!(
                    link = id,
                    "a restore did not end: the link's data is as before"
                ),
                Err(e) => warn!(link = id, "{}: {e}", old.display()),
            }
        } else {
            remove(&old);
        }
        match self.secrets.unstash(id, real_dir) {
            Ok(_) => {}
            Err(e) => warn!(link = id, "kept secrets of a restore: {e}"),
        }
        remove(&fresh);
        remove(&done);
    }

    /// [`Self::recover_link`] for every link directory, at a start of the
    /// broker, before any link runs.
    pub(super) fn recover_link_data(&self) {
        let links = self.cfg.data_dir.join("links");
        for e in std::fs::read_dir(links).into_iter().flatten().flatten() {
            let id = e.file_name().to_string_lossy().into_owned();
            if crate::registry::validate_link_id(&id).is_ok() {
                self.recover_link(&id);
            }
        }
    }

    /// Give the stopped link `id` the private data and secrets of the link
    /// backup at `path` (a restore point this broker made, or any backup
    /// sealed for it): what a package rollback needs (ADR 0048 §1.6). The
    /// link's definition, grants and package are not touched. Blocking; the
    /// caller stops the link before and starts it after.
    pub fn link_restore_data(&self, id: &str, path: &Path) -> Result<(), RestoreError> {
        if !self.registry().links.contains_key(id) {
            return Err(RestoreError::NoLink(id.to_owned()));
        }
        let r = self.read_link_backup(path, None)?;
        if !r.has_data {
            return Err(RestoreError::NoData(path.to_owned()));
        }
        self.place_link_data(id, &r)
    }

    /// Write the history rows of a link backup under the link `id`, then
    /// seal them. Returns the rows written.
    fn place_link_history(&self, id: &str, r: &LinkRestore) -> Result<u64, HistoryError> {
        let store = self.history.store();
        let prefix = link_prefix(&self.cfg.site, id);
        let mut total = 0u64;
        for page in &r.history {
            let bytes = std::fs::read(page).map_err(|e| FileError::new(page, e))?;
            let page = wyrm_core::codec::from_slice::<Value>(&bytes).map_err(HistoryError::Page)?;
            let rows = decode::list("", page, history_row).map_err(HistoryError::Row)?;
            let mut batch = Vec::with_capacity(rows.len());
            for (rel, t, v, q) in rows {
                wyrm_core::keyspace::validate_path(&rel).map_err(|source| HistoryError::Key {
                    key: rel.clone(),
                    source,
                })?;
                let series = store
                    .series_id(&format!("{prefix}{rel}"), true)
                    .map_err(HistoryError::Store)?
                    .ok_or(HistoryError::NoSeries)?;
                batch.push((series, t, wyrm_history::encode_row(&v, q)));
            }
            total += store.write(&batch).map_err(HistoryError::Store)? as u64;
        }
        if total > 0 {
            // rows of spans long past: into blocks now, up to the historian's
            // budget (its next seals do the rest; ADR 0053)
            self.history.seal();
        }
        Ok(total)
    }
}

/// The files of a package that came in a backup, through the validator of
/// every install ([`packages::unpack`]): packed again as a zip, then checked
/// and unpacked beside the installed packages of `root`.
fn checked_package(
    dir: &Path,
    root: &Path,
    source: &str,
) -> Result<packages::Unpacked, RestoreError> {
    let zip = packages::repack(dir).map_err(|e| RestoreError::Repack(e.to_string()))?;
    packages::unpack(&zip, root, source, now_s())
        .map_err(|e| RestoreError::PackageInvalid(e.to_string()))
}

/// What a package of a backup, whose component has `marks`, asks for: the
/// network of its capabilities, its requester grants, what it reaches on the
/// host and its marked params. One list for `install_backup` and for the
/// broker restore.
pub(super) fn package_asks(p: &packages::Unpacked, marks: &params_reach::Marks) -> Asks {
    let of = Owner::Package(p.def.name.clone());
    let mut asks = rights_of(&p.def, p.app.as_ref());
    let host = crate::official::host_asked(&p.def);
    asks.together(&of, Ask::of_host(&host));
    asks.each(&of, marks.asks());
    asks
}

/// One row of a link backup's history page: `[key, t, v, q]`, the key below
/// the link.
fn history_row(path: String, v: Value) -> Result<(String, u64, Value, Quality), DecodeError> {
    let [rel, t, v, q] = decode::row(&path, v, "[key, t, v, q]")?;
    Ok((
        decode::slot(&path, 0, rel, String::from_value)?,
        decode::slot(&path, 1, t, u64::from_value)?,
        v,
        decode::slot(&path, 3, q, decode::code::<Quality>)?,
    ))
}

/// What a link backup asks for that an installer must have seen: the
/// link's requester grants and network allowlist, and the asks of a package
/// this install brings (`of_package`, from [`package_asks`]). When it runs
/// other components than `existing`, the link here that it replaces, or runs
/// them in other connections, it says what runs.
fn asks_of(
    def: &LinkDef,
    id: &str,
    of_package: Asks,
    known: params_reach::Known<'_>,
    existing: Option<&LinkDef>,
) -> Asks {
    let of = Owner::Link(id.to_owned());
    let mut asks = of_package;
    let reach = ParamsReach::of(def, known);
    // its driver is the same, or the restore is refused; an external link runs elsewhere
    let existing = existing.filter(|_| def.mode != Mode::External);
    if let (Some(old), Ok(new)) = (existing, &reach) {
        let old = ParamsReach::of(old, known).unwrap_or_default();
        if new.runs_other_than(&old) {
            asks.each(&of, [Ask::OtherCode(new.code_words(&def.driver))]);
        }
    }
    match reach {
        Ok(r) => {
            asks.each(&of, r.untold_asks(None));
            asks.together(&of, r.network_asks());
            asks.together(&of, r.serial.into_iter().map(Ask::Serial));
        }
        // shown, so the installer does not accept a link whose network it
        // could not read
        Err(e) => asks.each(&of, [Ask::Unreadable(e)]),
    }
    asks.each(&of, def.grants.iter().cloned().map(Ask::Grant));
    asks
}

/// Links that name a package which comes with the backup of another link.
struct Others {
    change: updates::Change,
    def: PackageDef,
    app: Option<wyrm_link_sdk::package::Capabilities>,
}

/// The installed packages whose components the link `def` of a backup names and `existing` does
/// not run, but for the one that `def` is on.
fn added_packages<'a>(
    reg: &'a Registry,
    def: &LinkDef,
    existing: Option<&LinkDef>,
) -> Vec<&'a PackageDef> {
    let on = def.driver.strip_prefix(packages::DRIVER_PREFIX);
    let ran = existing.map(params_reach::packages_of).unwrap_or_default();
    let mut named = params_reach::packages_of(def);
    named.retain(|n| on != Some(n.as_str()) && !ran.contains(n));
    named.iter().filter_map(|n| reg.packages.get(n)).collect()
}

fn not_accepted(def: &LinkDef, id: &str, asks: &Asks) -> RestoreError {
    RestoreError::Asks {
        link: def.id.clone(),
        asks: in_words(id, asks),
    }
}

/// The asks of the backup of link `id` in words: the answer names that link, a row names a package
/// or another link.
fn in_words(id: &str, asks: &Asks) -> Vec<String> {
    let row = |r: &consent::Row| {
        let words = match r.asks() {
            [Ask::Unreadable(e)] => format!("network: {e}"),
            [Ask::OtherCode(_)] => format!("runs {}", r.words()),
            _ => r.words(),
        };
        match &r.of {
            Owner::Package(name) => format!("package {name}: {words}"),
            Owner::Link(other) if other != id => format!("link {other}: {words}"),
            Owner::Link(_) | Owner::Nobody => words,
        }
    };
    asks.rows().iter().map(row).collect()
}

impl Control {
    /// [`asks_of`] with what this broker knows of the components.
    async fn asks_of_backup(
        self: &Arc<Self>,
        def: &LinkDef,
        id: &str,
        brings: Option<&packages::Unpacked>,
        existing: Option<&LinkDef>,
    ) -> Asks {
        let mut of_package = match brings {
            Some(p) => package_asks(p, &self.marks_of(p).await),
            None => Asks::default(),
        };
        let reg = self.snapshot();
        // what each installed package asks whose component the link names and did not run here
        for p in added_packages(&reg, def, existing) {
            match self.capabilities_here(p) {
                Ok(mut caps) => {
                    if let (Some(c), Some(_)) = (&mut caps, existing) {
                        // the params of the backup say its network
                        c.net.clear();
                    }
                    let marks = self.marks_here(p).await;
                    let caps = caps.as_ref();
                    of_package.append(asks_of_new_link(p, caps, &marks, Trust::Person));
                }
                Err(e) => of_package.each(
                    &Owner::Package(p.name.clone()),
                    [
                        Ask::MarksUnknown(e.message.clone()),
                        Ask::PortMarksUnknown(e.message),
                    ],
                ),
            }
        }
        let here = params_reach::typed_in(&reg, &*self.host);
        // a package that comes with the backup is not the one that is here
        let typed = |name: &str, c: &Value| match brings.filter(|p| p.def.name == name) {
            Some(p) if p.def.kind == PackageKind::Process => Typed::Nothing,
            Some(_) => Typed::Unknown,
            None => here(name, c),
        };
        let root = self.packages_root();
        let of_here = params_reach::ports_in(&reg, &root);
        let ports = |name: &str| match brings.filter(|p| p.def.name == name) {
            Some(p) => p.app.as_ref().is_some_and(|c| c.serial() > 0),
            None => of_here(name),
        };
        let known = params_reach::Known {
            drivers: &self.host.drivers(),
            typed: &typed,
            ports: &ports,
        };
        asks_of(def, id, of_package, known, existing)
    }
}

/// What the definition in a backup does not hold, for link `id`.
fn of_backup(e: DefinitionError, id: &str) -> RestoreError {
    match e {
        DefinitionError::Secret(e) => RestoreError::Params(e),
        DefinitionError::AgentRefs(e) => RestoreError::AgentRefs(e),
        DefinitionError::BuiltIn(driver) => RestoreError::NoDriver(driver),
        DefinitionError::Params(e) => RestoreError::DriverParams(e),
        DefinitionError::Grant(e) => RestoreError::Grant(e),
        DefinitionError::Site(_) | DefinitionError::Operator => {
            RestoreError::IdTaken(id.to_owned())
        }
        // no rule of a backup: as an install says it
        e @ (DefinitionError::PackageMode { .. }
        | DefinitionError::Id(_)
        | DefinitionError::Link(_)
        | DefinitionError::Listener
        | DefinitionError::AgentMode) => RestoreError::Install(e.into()),
    }
}

impl Admin {
    /// `sys/links/~act/install_backup`: the text of `Err` is the message of
    /// `success: false`.
    pub(super) async fn install_backup(
        &self,
        a: InstallBackup,
        sub: &str,
    ) -> Result<String, RestoreError> {
        let ctl = &self.ctl;
        let passphrase = backups::passphrase_bytes(a.passphrase);
        let mut taken = None;
        // the file: an upload in parts, or the bytes themselves
        let (path, _tmp) = match (a.upload.as_deref(), &a.file) {
            (Some(id), _) => {
                let u = ctl.upload_take(id)?;
                let p = u.path().to_owned();
                taken = Some(u);
                (p, None)
            }
            (None, Some(b)) => {
                make_private_dir(&ctl.backups_dir())?;
                let tmp = StageDir::new(&ctl.backups_dir())?;
                let p = tmp.0.join("file");
                std::fs::write(&p, b).map_err(|e| FileError::new(&p, e))?;
                (p, Some(tmp))
            }
            _ => return Err(RestoreError::NoFile),
        };
        let r = self
            .install_backup_from(&path, a.id.as_deref(), a.opts.accept, passphrase, sub)
            .await;
        if let Some(u) = taken {
            // a refused file can be tried again (another passphrase, accept)
            u.release(r.is_ok());
        }
        r
    }

    async fn install_backup_from(
        &self,
        path: &Path,
        id: Option<&str>,
        accept: bool,
        passphrase: Option<Zeroizing<Vec<u8>>>,
        sub: &str,
    ) -> Result<String, RestoreError> {
        let ctl = &self.ctl;
        let r = {
            let (ctl, path) = (ctl.clone(), path.to_owned());
            tokio::task::spawn_blocking(move || {
                ctl.read_link_backup(&path, passphrase.as_deref().map(|p| &p[..]))
            })
            .await
            .map_err(RestoreError::Task)??
        };
        let id = match id {
            Some(i) => i.to_owned(),
            None => r.def.id.clone(),
        };
        self.install_restored(r, id, accept, sub).await
    }

    /// Install the link read from a backup as `id` (see the module
    /// documentation): a new link, or an existing one replaced in place.
    pub(super) async fn install_restored(
        &self,
        mut r: LinkRestore,
        id: String,
        accept: bool,
        sub: &str,
    ) -> Result<String, RestoreError> {
        let ctl = &self.ctl;
        crate::registry::validate_link_id(&id).map_err(RestoreError::LinkId)?;
        // a backup of a broker that had the driver built in (ADR 0083)
        ctl.onto_package(&mut r.def)
            .map_err(RestoreError::NoPackage)?;
        r.check_package()?;
        // The link and the packages it runs are this restore's from here to its end
        // (ADR 0048 §1.9): no update, rollback, backup or other restore of
        // them runs meanwhile.
        let _link = ctl.claim_link(&id).map_err(RestoreError::Busy)?;
        let existing = ctl.registry().links.get(&id).cloned();
        let mut runs = params_reach::packages_of(&r.def);
        if let Some(old) = &existing {
            runs.extend(params_reach::packages_of(old));
        }
        let _packages = ctl.claim_packages(&runs).map_err(RestoreError::Busy)?;
        if existing.is_none() {
            // a new link: the ids a broker keeps for itself are refused
            crate::registry::validate_new_link_id(&id).map_err(RestoreError::LinkId)?;
        }
        let (accepted, others) = self
            .answered(&mut r, &id, existing.as_ref(), accept)
            .await?;
        let from = format!("{}@{} of {}", r.def.id, r.manifest.site, r.manifest.created);
        let params = self.check_restored(&r, &id, existing.as_ref())?;
        // a fault of the answer shows here, while nothing has changed
        let given = self.given_to_restored(&r.def, &id, existing.as_ref(), &accepted)?;
        // Review AI-3 holds for a restore as for an edit: when the backup's params move an
        // existing agent link to another `api_base` or `api_key_ref`, its API key does not
        // stay. The old secrets go before the backup's are placed (those are added to what
        // the link has), and the backup's own copy under those names goes too: the key is
        // entered again for the new base.
        let agent_keys = match &existing {
            Some(old) if old.driver == AGENT_DRIVER => {
                agent_keys_to_drop(&decode_params(&old.params), &params)
            }
            _ => Vec::new(),
        };
        r.secrets.retain(|name, _| !agent_keys.contains(name));
        let mut message = match self.backup_package(&mut r, sub).await? {
            Some(m) => format!("{m}; "),
            None => String::new(),
        };
        if let Some(o) = others {
            message.push_str(&self.others_go_on(o, accept, sub).await?);
        }
        match &existing {
            Some(old) => {
                let made = self
                    .make_way_for_restore(&id, old, &params, &agent_keys, sub)
                    .await?;
                message.push_str(&made);
            }
            None => {
                let made = self
                    .install_for_restore(&id, &r, params, &accepted, sub)
                    .await?;
                message.push_str(&made);
            }
        }
        // From here a new link is installed: every failure below takes it
        // back ([`Self::take_back`]), so a restore that failed leaves no link
        // without its data behind (issue #198).
        let new = existing.is_none();
        // the private data and secrets while the link is stopped
        let joined = {
            let (ctl, id2) = (ctl.clone(), id.clone());
            tokio::task::spawn_blocking(move || {
                let placed = ctl.place_link_data(&id2, &r);
                let rows = match &placed {
                    Ok(()) => ctl.place_link_history(&id2, &r),
                    Err(_) => Ok(0),
                };
                (placed.map(|()| r), rows)
            })
            .await
        };
        let (placed, rows) = match joined {
            Ok(done) => done,
            Err(e) if new => return Err(self.take_back(&id, RestoreError::Task(e), sub).await),
            Err(e) => return Err(RestoreError::Task(e)),
        };
        let r = match placed {
            Ok(r) => r,
            Err(e) if new => return Err(self.take_back(&id, e, sub).await),
            Err(e) => {
                // an existing link: its data and secrets are as before
                // (`place_link_data` is all or nothing) and it is started
                // again as it was
                if existing.as_ref().is_some_and(|o| o.mode != Mode::External) {
                    let _ = self.resume_link(&id, sub).await;
                }
                return Err(e);
            }
        };
        // The params last, when the data and the secrets they go with are
        // in place: a failure before this leaves the link whole as it was.
        if let Some(old) = existing.as_ref().filter(|o| o.params != r.def.params) {
            ctl.apply(Op::Update {
                id: id.clone(),
                mode: old.mode,
                params: r.def.params.clone(),
            })
            .map_err(RestoreError::Registry)?;
        }
        if let (Some(old), Some(host)) = (&existing, &r.def.host) {
            ctl.set_host(&id, old.host.as_ref(), &host.with(&given.host), sub)
                .map_err(RestoreError::SetGrant)?;
        }
        let mut grants = false;
        for g in &given.grants {
            match self.set_grant(&id, &g.path, g.perm, sub) {
                Ok(changed) => grants |= changed,
                Err(e) if new => {
                    return Err(self.take_back(&id, RestoreError::SetGrant(e), sub).await)
                }
                Err(e) => return Err(RestoreError::SetGrant(e)),
            }
        }
        if r.def.mode != Mode::External && (existing.is_some() || r.has_data) {
            match self.resume_link(&id, sub).await {
                Ok(()) => {}
                Err(e) if new => {
                    return Err(self.take_back(&id, RestoreError::Start(e), sub).await)
                }
                Err(e) => return Err(RestoreError::Start(e)),
            }
        }
        // an agent's `allowed_prefixes` scope its key in every link's trust list, as on an edit
        let agent_params = existing
            .as_ref()
            .is_some_and(|o| o.driver == AGENT_DRIVER && o.params != r.def.params);
        if grants || agent_params {
            ctl.schedule_reload(
                if grants {
                    Rebuild::Grants
                } else {
                    Rebuild::AgentKey
                },
                &id,
            );
        }
        let sections: Vec<&str> = r.manifest.sections.iter().map(|s| s.name.name()).collect();
        ctl.record(
            sub,
            AuditOp::LinkRestore,
            &id,
            Status::Ok,
            &format!("from {from}; sections {}", sections.join(", ")),
        );
        message.push_str(&format!(
            "link {id} {} from the backup of {from}",
            if existing.is_some() {
                "replaced"
            } else {
                "installed"
            }
        ));
        match rows {
            Ok(0) => {}
            Ok(n) => message.push_str(&format!("; {n} history rows")),
            Err(e) => message.push_str(&format!("; history not restored: {e}")),
        }
        Ok(message)
    }

    /// Decides what the link of the backup `r` gets of the host, in place of `existing`;
    /// returns what of it is new.
    async fn take_host(
        &self,
        r: &mut LinkRestore,
        existing: Option<&LinkDef>,
    ) -> Result<Vec<Ask>, RestoreError> {
        let ctl = &self.ctl;
        // what will be enforced, never `host` of the backup's definition
        r.def.host = Some(self.host_of_backup(r, existing));
        let package = self.package_of_backup(r);
        let host = super::host_grants::enforced(&r.def, package.as_ref());
        // the params are the backup's: its directories are shown by their paths, and none is
        // one that only the broker reads
        let (of, params, old) = (host.clone(), r.def.params.clone(), existing.cloned());
        let new = ctl.looks(move |ctl| {
            ctl.check_roots(&of, &decode_params(&params))?;
            Ok(ctl.new_reach(&of, &params, old.as_ref()))
        });
        let new = new.await.and_then(|r| r).map_err(RestoreError::Roots)?;
        r.def.host = Some(host);
        Ok(new)
    }

    /// What the link of the backup `r` gets of the host: what its package asks for, with what
    /// the link `existing` has. Not what the backup says it had.
    fn host_of_backup(&self, r: &LinkRestore, existing: Option<&LinkDef>) -> HostGrants {
        let had = existing.map(|o| self.ctl.host_of(o)).unwrap_or_default();
        match self.package_of_backup(r) {
            Some(p) => had.with(&crate::official::host_asked(&p)),
            None => self.ctl.unasked(&r.def.driver, r.def.mode),
        }
    }

    /// The package that the link of the backup `r` runs on: the backup's or the one here
    /// ([`Self::backup_package`] refuses two that differ).
    fn package_of_backup(&self, r: &LinkRestore) -> Option<PackageDef> {
        let name = r.def.driver.strip_prefix(packages::DRIVER_PREFIX)?;
        let of_backup = r.package.as_ref().map(|p| p.def.clone());
        of_backup.or_else(|| self.ctl.registry().packages.get(name).cloned())
    }

    /// The answer to all that the backup `r` asks for as link `id`, in place of `existing`, and
    /// the other links that it was for too.
    async fn answered(
        &self,
        r: &mut LinkRestore,
        id: &str,
        existing: Option<&LinkDef>,
        accept: bool,
    ) -> Result<(Accepted, Option<Others>), RestoreError> {
        let ctl = &self.ctl;
        // what the package asks for counts when this install brings it, or
        // makes a new link of it
        let brings = r
            .package
            .as_ref()
            .filter(|p| existing.is_none() || !ctl.registry().packages.contains_key(&p.def.name));
        let of = Owner::Link(id.to_owned());
        let mut asks = ctl.asks_of_backup(&r.def, id, brings, existing).await;
        let others = match brings {
            Some(p) => self.others_on(p, id).await?,
            None => None,
        };
        if let Some(o) = &others {
            asks.append(o.change.asks.clone());
        }
        if !r.files.is_empty() {
            asks.each(&of, [Ask::StoredData]);
        }
        asks.each(&of, self.take_host(r, existing).await?);
        let answer = asks.answer(of, accept);
        let accepted = answer.map_err(|asks| not_accepted(&r.def, id, &asks))?;
        Ok((accepted, others))
    }

    /// What the backup of the link `def` gives with the answer `accepted`: of the host what
    /// `existing`, the link it replaces, does not have, and its grants.
    fn given_to_restored(
        &self,
        def: &LinkDef,
        id: &str,
        existing: Option<&LinkDef>,
        accepted: &Accepted,
    ) -> Result<LinkRights, RestoreError> {
        let had = existing.map(|o| self.ctl.host_of(o)).unwrap_or_default();
        let host = def.host.as_ref().map(|h| h.beyond(&had));
        let rights = LinkRights {
            host: host.unwrap_or_default(),
            grants: def.grants.clone(),
        };
        let given = accepted
            .gives(&Owner::Link(id.to_owned()), rights)
            .map_err(RestoreError::Install)?;
        given.check(id, &def.driver);
        let mut rights = given.into_rights();
        let Some(old) = existing else {
            return Ok(rights);
        };
        // as an edit gives them: what each package that the link did not run asks for and the
        // link does not have with the grants of the backup
        let mut after = old.clone();
        let kept = |g: &crate::registry::LinkGrant| !def.grants.iter().any(|b| b.path == g.path);
        after.grants.retain(kept);
        after.grants.extend(def.grants.iter().cloned());
        let reg = self.ctl.snapshot();
        for p in added_packages(&reg, def, existing) {
            let (grants, _net) = updates::missing_rights(&after, p, None);
            let host = self.ctl.host_missing(old, p);
            let of = Owner::Package(p.name.clone());
            let more = accepted.gives(&of, LinkRights { host, grants });
            rights = rights.and(more.map_err(RestoreError::Install)?.into_rights());
        }
        Ok(rights)
    }

    /// The links but `id` that name the package `p` of a backup, when no version of it is here.
    async fn others_on(
        &self,
        p: &packages::Unpacked,
        id: &str,
    ) -> Result<Option<Others>, RestoreError> {
        if self.ctl.registry().packages.contains_key(&p.def.name) {
            return Ok(None);
        }
        let marks = self.ctl.marks_of(p).await;
        let change = self.change_to(None, p, marks, Some(id)).await;
        let change =
            change.map_err(|e| RestoreError::Install(LinkError::internal(e.to_string())))?;
        Ok((!change.links.is_empty()).then(|| Others {
            change,
            def: p.def.clone(),
            app: p.app.clone(),
        }))
    }

    /// The links of `others` start on the package, which is installed now, with what it asks for:
    /// the answer to the restore was for them too. Returns what the result says of it.
    async fn others_go_on(
        &self,
        others: Others,
        accept: bool,
        sub: &str,
    ) -> Result<String, RestoreError> {
        let Others { change, def, app } = others;
        let mut m = change.names();
        let answer = change.asks.answer(Owner::Package(def.name.clone()), accept);
        let accepted = answer.map_err(|asks| RestoreError::Asks {
            link: def.name.clone(),
            asks: asks.words(),
        })?;
        self.links_on_new_version(&change.links, &def, app.as_ref(), &accepted, sub, &mut m)
            .await;
        Ok(m.strip_prefix("; ")
            .map(|m| format!("{m}; "))
            .unwrap_or_default())
    }

    /// The definition of the backup `r`, to be link `id` (`existing` when
    /// there is one), checked as a new link's is, before anything is
    /// stopped or written: the same driver and mode as the link it replaces,
    /// params (no secret in them, the driver takes them), every grant
    /// (`check_grant`), the id. Returns its params.
    fn check_restored(
        &self,
        r: &LinkRestore,
        id: &str,
        existing: Option<&LinkDef>,
    ) -> Result<Value, RestoreError> {
        let ctl = &self.ctl;
        if let Some(old) = existing {
            if old.origin == Origin::Config {
                return Err(RestoreError::ConfigLink(id.to_owned()));
            }
            if old.driver != r.def.driver || old.mode != r.def.mode {
                return Err(RestoreError::OtherLink {
                    id: id.to_owned(),
                    here: old.driver.clone(),
                    here_mode: old.mode,
                    backup: r.def.driver.clone(),
                    backup_mode: r.def.mode,
                });
            }
        }
        // The definition of the backup is checked as a new link's is, before
        // anything is stopped or written: params (no secret in them, the
        // driver takes them), every grant (`check_grant`), the id.
        let params = decode_params(&r.def.params);
        let backup = Definition {
            id,
            driver: &r.def.driver,
            mode: r.def.mode,
            params: &params,
            package: None,
            grants: &r.def.grants,
        };
        backup
            .check(&ctl.as_ref().into(), Against::Backup)
            .map_err(|e| of_backup(e, id))?;
        Ok(params)
    }

    /// Before the existing link `old` (`id`) is replaced from a backup with
    /// `params`: its restore point, then the link stops, and an agent's API
    /// key that does not stay for its new base (`agent_keys`) goes. Returns
    /// what the result says of it.
    async fn make_way_for_restore(
        &self,
        id: &str,
        old: &LinkDef,
        params: &Value,
        agent_keys: &[String],
        sub: &str,
    ) -> Result<String, RestoreError> {
        let ctl = &self.ctl;
        // a way back first (ADR 0048 §3.5): a restore point like the
        // one of a package update, listed and pruned with them. The
        // link was not asked for its keys: a restore has no health
        // check.
        let (package, version) = match old.driver.strip_prefix(packages::DRIVER_PREFIX) {
            Some(name) => (
                name.to_owned(),
                ctl.registry()
                    .packages
                    .get(name)
                    .map(|p| p.version.clone())
                    .unwrap_or_default(),
            ),
            None => (String::new(), String::new()),
        };
        let point = self
            .take_restore_point(id, &package, &version, None, sub)
            .await
            .map_err(RestoreError::RestorePoint)?;
        if old.mode != Mode::External {
            self.stop_link(id, sub).await.map_err(RestoreError::Stop)?;
        }
        if !agent_keys.is_empty() {
            let dropped =
                ctl.drop_agent_key_on_new_base(id, &decode_params(&old.params), params, sub);
            if let Err(e) = dropped {
                // nothing was replaced: the link runs again as it was, key and all
                if old.mode != Mode::External {
                    if let Err(s) = self.resume_link(id, sub).await {
                        warn!(link = %id, "not started again after a refused restore: {}", s.message);
                    }
                }
                return Err(RestoreError::AgentKey(e));
            }
        }
        Ok(format!("restore point {}; ", point.id))
    }

    /// The new link `id` of the backup `r`, installed with `params` and,
    /// when its data comes from the backup, stopped for it (taken back when
    /// it does not stop). Returns what the result says of it: an external
    /// link's token, shown once, here.
    async fn install_for_restore(
        &self,
        id: &str,
        r: &LinkRestore,
        params: Value,
        accepted: &Accepted,
        sub: &str,
    ) -> Result<String, RestoreError> {
        let mut message = String::new();
        // its grants come last, with its data in place
        let rights = LinkRights {
            host: r.def.host.clone().unwrap_or_default(),
            grants: Vec::new(),
        };
        let given = accepted
            .gives(&Owner::Link(id.to_owned()), rights)
            .map_err(RestoreError::Install)?;
        let reply = self
            .install_link(
                id.to_owned(),
                r.def.driver.clone(),
                r.def.mode,
                params,
                given,
                sub,
            )
            .await
            .map_err(RestoreError::Install)?;
        // an external link: its token is shown once, here
        let token =
            reply.map(|v| decode::Record::new(v).and_then(|mut r| r.opt::<String>("token")));
        match token {
            Some(Ok(Some(t))) => message.push_str(&format!("token {t}; ")),
            Some(Err(e)) => tracing::error!(link = id, "install answer: {e}"),
            Some(Ok(None)) | None => {}
        }
        if r.def.mode != Mode::External && r.has_data {
            if let Err(e) = self.stop_link(id, sub).await {
                return Err(self.take_back(id, RestoreError::Stop(e), sub).await);
            }
        }
        Ok(message)
    }

    /// A step of a restore failed with `error` after the restore installed the
    /// NEW link `id`: the link is removed again, as `sys/links ▸ remove`
    /// removes one ([`Admin::remove`]: stopped, its secrets, its registry
    /// entry, its directory, its node, and the rebuild of the router scheduled
    /// when its rules were in the ACL), and the error says so. The caller
    /// holds the claim of the link, as it did for the install; no lock is held
    /// across the removal that the install did not hold.
    ///
    /// A link with a certificate stays ([`kept_with_its_id`]): the registry
    /// retires the id of such a link when it is removed, and that is the
    /// operator's choice, not a side effect of a failed restore. The error
    /// names what stays and how to go on ([`Kept`]). So does a removal that
    /// failed. A package this restore installed stays too: it runs nothing
    /// without a link, and the next restore of the backup uses it.
    async fn take_back(&self, id: &str, error: RestoreError, sub: &str) -> RestoreError {
        let (id, error) = (id.to_owned(), Box::new(error));
        let Some(def) = self.ctl.registry().links.get(&id).cloned() else {
            return *error;
        };
        if let Some(why) = kept_with_its_id(&def) {
            warn!(link = %id, "a restore failed and its new link stays: {error}");
            return RestoreError::LinkStays { id, error, why };
        }
        match self.remove(&id, sub).await {
            Ok(()) => RestoreError::TakenBack { id, error },
            Err(e) => {
                warn!(link = %id, "a restore failed and its new link was not removed: {}", e.message);
                RestoreError::LinkStays {
                    id,
                    error,
                    why: Kept::NotRemoved(e),
                }
            }
        }
    }

    /// The package of a link backup on this broker: the installed one when
    /// it is the same, installed from the backup when there is none.
    async fn backup_package(
        &self,
        r: &mut LinkRestore,
        sub: &str,
    ) -> Result<Option<String>, RestoreError> {
        let ctl = &self.ctl;
        let Some(name) = r.def.driver.strip_prefix(packages::DRIVER_PREFIX) else {
            if r.def.mode != Mode::External && !ctl.host.drivers().contains(&r.def.driver.as_str())
            {
                return Err(RestoreError::NoDriver(r.def.driver.clone()));
            }
            return Ok(None);
        };
        let name = name.to_owned();
        let installed = ctl.registry().packages.get(&name).cloned();
        let root = ctl.packages_root();
        match (installed, r.package.take()) {
            (Some(i), Some(p)) if i.version == p.def.version => {
                // the same files as the installed ones, or it is another package
                let here = packages::repack(&packages::dir(&root, &i))
                    .map_err(|e| RestoreError::Repack(e.to_string()))?;
                if wyrm_core::hex::sha256_hex(&here) != p.def.sha256 {
                    return Err(RestoreError::PackageContent {
                        name,
                        version: i.version,
                    });
                }
                Ok(None)
            }
            (Some(i), Some(p)) => Err(RestoreError::PackageVersion {
                name,
                here: i.version,
                backup: p.def.version.clone(),
            }),
            (Some(i), None) => Ok(Some(format!(
                "package {name} {} of this broker is used",
                i.version
            ))),
            (None, None) => Err(RestoreError::PackageMissing(name)),
            (None, Some(p)) => {
                // as `install_package` does with a package that came as a
                // zip: the record is the validator's, never the backup's
                let (def, app) = (p.def.clone(), p.app.clone());
                if def.kind == PackageKind::Process && ctl.cfg.link_endpoint.is_none() {
                    return Err(RestoreError::NoListener);
                }
                p.commit(&root)
                    .map_err(|e| RestoreError::PackageCommit(e.to_string()))?;
                if def.kind == PackageKind::Wasm {
                    ctl.publish_component(&def)
                        .map_err(RestoreError::Component)?;
                }
                ctl.apply(Op::PutPackage(def.clone()))
                    .map_err(RestoreError::Registry)?;
                ctl.record(
                    sub,
                    AuditOp::PackageInstall,
                    &def.name,
                    Status::Ok,
                    &install_detail(&def, app.as_ref()),
                );
                declare_package(&self.ctx, ctl, &def)
                    .await
                    .map_err(RestoreError::Declare)?;
                Ok(Some(format!(
                    "package {} {} installed from the backup",
                    def.name, def.version
                )))
            }
        }
    }
}

/// `sys/links ▸ install_backup`.
#[derive(Args)]
pub(super) struct InstallBackup {
    #[param(
        display = "Backup file",
        editor = "file",
        desc = "A .wyrm-link file; or upload it in parts and give Upload"
    )]
    pub file: Option<Vec<u8>>,
    #[param(
        display = "Upload",
        desc = "The id of a file uploaded with sys/backups restore_begin",
        nonempty
    )]
    pub upload: Option<String>,
    #[param(
        display = "Link ID",
        desc = "Empty: the id in the backup. An existing link is replaced",
        trim,
        nonempty
    )]
    pub id: Option<String>,
    #[param(
        display = "Passphrase",
        secret,
        nonempty,
        desc = "Of a backup that holds private data"
    )]
    pub passphrase: Option<Secret>,
    #[param(flatten)]
    pub opts: UpdateOpts,
}

/// `sys/backups ▸ restore_begin`.
#[derive(Args)]
pub(super) struct RestoreBegin {
    #[param(display = "Size (bytes)")]
    pub size: u64,
}

/// The upload a call is about.
#[derive(Args)]
pub(super) struct UploadId {
    #[param(display = "Upload", desc = "The id restore_begin gave", nonempty)]
    pub upload: String,
}

/// `sys/backups ▸ restore_part`.
#[derive(Args)]
pub(super) struct RestorePart {
    #[param(flatten)]
    pub of: UploadId,
    #[param(display = "Offset (bytes)")]
    pub offset: u64,
    /// A part of a local file: `editor: file` lets a gateway take it outside
    /// a WebSocket frame (ADR 0028, amended 2026-11-15).
    #[param(
        display = "Data",
        editor = "file",
        desc = "The next part, at most 16 MiB"
    )]
    pub data: Vec<u8>,
}

/// The upload actions of `sys/backups` and `install_backup` of `sys/links`.
pub(super) async fn declare(ctx: &LinkCtx) -> wyrm_link_sdk::Result<()> {
    ctx.declare_action(
        "backups",
        "restore_begin",
        RestoreBegin::action()
            .display("Upload a backup")
            .result(ActionResult::Type(TypeCode::Map))
            .level(Perm::Config),
    )
    .await?;
    ctx.declare_action(
        "backups",
        "restore_part",
        RestorePart::action()
            .display("Upload part")
            .result(ActionResult::Type(TypeCode::Map))
            .timeout_ms(60_000)
            .level(Perm::Config),
    )
    .await?;
    ctx.declare_action(
        "backups",
        "restore_abort",
        UploadId::action()
            .display("Abort upload")
            .level(Perm::Config),
    )
    .await?;
    ctx.declare_action(
        "links",
        "install_backup",
        install_meta::<InstallBackup>("From backup"),
    )
    .await?;
    super::restore_broker::declare(ctx).await
}

pub(super) async fn invoke(
    ctl: &Arc<Control>,
    rest: &[&str],
    action: &str,
    args: Value,
    _sub: &str,
) -> wyrm_link_sdk::Result<Option<Value>> {
    match (rest, action) {
        ([], "restore_begin") => {
            let size = RestoreBegin::decode(args)?.size;
            let id = ctl.upload_begin(size)?;
            Ok(Some(Value::Map(BTreeMap::from([
                ("upload".to_owned(), Value::Str(id)),
                ("part_size".to_owned(), Value::UInt(backups::DEFAULT_PART)),
                ("max_part".to_owned(), Value::UInt(backups::MAX_PART)),
            ]))))
        }
        ([], "restore_part") => {
            let a = RestorePart::decode(args)?;
            let (id, offset, data) = (a.of.upload, a.offset, a.data);
            let ctl2 = ctl.clone();
            let received =
                tokio::task::spawn_blocking(move || ctl2.upload_part(&id, offset, &data))
                    .await
                    .map_err(|e| LinkError::internal(e.to_string()))??;
            Ok(Some(Value::Map(BTreeMap::from([(
                "received".to_owned(),
                Value::UInt(received),
            )]))))
        }
        ([], "restore_abort") => {
            let a = UploadId::decode(args)?;
            ctl.upload_abort(a.upload.as_str());
            Ok(None)
        }
        _ => Err(LinkError::not_supported(format!(
            "backups/{}/~act/{action}",
            rest.join("/")
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No driver built in, and no driver component.
    const NONE: params_reach::Known<'static> = params_reach::Known {
        drivers: &[],
        typed: &|_, _| Typed::Nothing,
        ports: &|_| false,
    };

    /// ADR 0048 §1.3 with the security review of the restore point (commit
    /// 0784257): a restore point is a link backup made while the link runs.
    /// A symlink the link planted in its data is never followed (no file of
    /// the broker's goes into the point), it needs no `export_secrets`, and
    /// applying it replaces the data as a whole without writing through a
    /// symlink.
    #[cfg(unix)]
    #[test]
    fn a_restore_point_is_a_link_backup_that_follows_no_symlink() {
        use std::os::unix::fs::symlink;
        let ctl = super::super::tests::control("point-nofollow", false, |_| {});
        assert!(!ctl.cfg.backups.export_secrets);
        let d = ctl.cfg.data_dir.clone();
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
        ctl.secrets.set("l1", "password", b"pw-123456").unwrap();
        let data = d.join("links/l1/data");
        let put = |rel: &str, bytes: &[u8]| {
            let p = data.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, bytes).unwrap();
        };
        put("framework.tree", b"TREE-v1");
        put("store/p/0", b"page0");
        put("uploads/c1/spool", b"scratch");
        let outside = d.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("secret"), b"BROKER-SECRET-0123456789").unwrap();
        symlink(outside.join("secret"), data.join("leak")).unwrap();
        symlink(&outside, data.join("leakdir")).unwrap();
        symlink(d.join("state.key"), data.join("store/leak2")).unwrap();

        let keys = vec!["a".to_owned()];
        let p = ctl
            .restore_point_now("l1", "", "", Some(keys.clone()))
            .unwrap();
        assert_eq!(p.skipped, 3, "the symlinks are counted, not copied");
        assert_eq!(p.keys, keys);
        let file = crate::restore_point::file(&ctl.restore_root(), "l1", &p.id).unwrap();
        assert_eq!(p.size, std::fs::metadata(&file).unwrap().len());
        let m = format::read_manifest(&file).unwrap();
        assert_eq!(
            (m.kind, m.sealed.how),
            (Kind::Link, crate::backup::How::Broker)
        );
        let mut names: Vec<&str> = m
            .section(SectionName::Data)
            .unwrap()
            .files
            .iter()
            .map(|f| f.path.as_str())
            .collect();
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "data/files/framework.tree",
                "data/files/store/p/0",
                "data/secrets"
            ]
        );
        let bytes = std::fs::read(&file).unwrap();
        assert!(!bytes.windows(13).any(|w| w == b"BROKER-SECRET"));
        assert!(!bytes.windows(9).any(|w| w == b"pw-123456"), "sealed");

        // the new version wrote over the data and left symlinks under the
        // names the swap uses; the point puts everything back as it was
        std::fs::write(data.join("framework.tree"), b"TREE-v2").unwrap();
        std::fs::remove_dir_all(data.join("store")).unwrap();
        put("v2-only", b"x");
        ctl.secrets.set("l1", "password", b"changed").unwrap();
        symlink(&outside, d.join("links/l1/data.restoring")).unwrap();
        symlink(&outside, d.join("links/l1/data.replaced")).unwrap();
        ctl.restore_point_apply("l1", &p.id).unwrap();
        assert_eq!(
            std::fs::read(data.join("framework.tree")).unwrap(),
            b"TREE-v1"
        );
        assert_eq!(std::fs::read(data.join("store/p/0")).unwrap(), b"page0");
        assert!(!data.join("v2-only").exists(), "replaced as a whole");
        assert!(!data.join("leak").exists() && !data.join("uploads").exists());
        assert_eq!(&ctl.secrets.for_link("l1")["password"][..], b"pw-123456");
        assert!(!d.join("links/l1/data.restoring").exists());
        assert!(!d.join("links/l1/data.replaced").exists());
        let left: Vec<_> = std::fs::read_dir(&outside)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(left, ["secret"], "nothing was written outside");
        assert_eq!(
            std::fs::read(outside.join("secret")).unwrap(),
            b"BROKER-SECRET-0123456789"
        );
        // a data directory that is itself a symlink: no point is made
        std::fs::remove_dir_all(&data).unwrap();
        symlink(&outside, &data).unwrap();
        assert!(ctl.restore_point_now("l1", "", "", None).is_err());
        assert_eq!(
            crate::restore_point::list(&ctl.restore_root(), "l1").len(),
            1
        );
        // a point of another link or a name that leaves the directory
        assert!(ctl.restore_point_apply("l1", "../x").is_err());
        assert!(ctl.restore_point_apply("nolink", &p.id).is_err());
    }

    /// Review of PR 72, item 3: a restore of a link's data that ends at any
    /// step (a broker that stopped, a power loss) leaves the link whole:
    /// before the commit its old data with its old secrets, after it the
    /// new ones. Never old data sealed with a key that is gone, never no
    /// data.
    #[test]
    fn a_restore_of_link_data_that_ends_in_the_middle_is_undone_or_finished() {
        let ctl = super::super::tests::control("swap-steps", false, |_| {});
        let d = ctl.cfg.data_dir.clone();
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
        let store_key = wyrm_link_sdk::driver::persist::STORE_KEY;
        let data = d.join("links/l1/data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("framework.tree"), b"TREE-backup").unwrap();
        ctl.secrets.set("l1", store_key, &[1u8; 32]).unwrap();
        ctl.secrets.set("l1", "password", b"pw-backup").unwrap();
        let p = ctl.restore_point_now("l1", "", "", None).unwrap();
        let file = crate::restore_point::file(&ctl.restore_root(), "l1", &p.id).unwrap();

        // the link went on: other data under another store key, one more secret
        std::fs::write(data.join("framework.tree"), b"TREE-now").unwrap();
        ctl.secrets.set("l1", store_key, &[2u8; 32]).unwrap();
        ctl.secrets.set("l1", "password", b"pw-now").unwrap();
        ctl.secrets.set("l1", "added", b"later").unwrap();
        let tree = || std::fs::read(data.join("framework.tree")).unwrap();
        let secret = |name: &str| ctl.secrets.for_link("l1").get(name).map(|v| v.to_vec());
        let clean = || {
            ["data.restoring", "data.replaced", "data.done"]
                .iter()
                .all(|n| !d.join("links/l1").join(n).exists())
                && !ctl.secrets.unstash("l1", false).unwrap()
        };

        for step in [Swap::Aside, Swap::InPlace, Swap::Secrets] {
            let r = ctl.read_link_backup(&file, None).unwrap();
            ctl.place_link_data_upto("l1", &r, step).unwrap();
            if step == Swap::Aside {
                assert!(!data.exists(), "the window without a data directory");
            }
            // the next start of the broker
            ctl.recover_link_data();
            assert_eq!(tree(), b"TREE-now", "{step:?}: the data is as before");
            assert_eq!(
                secret(store_key).unwrap(),
                [2u8; 32],
                "{step:?}: its key too"
            );
            assert_eq!(secret("password").unwrap(), b"pw-now", "{step:?}");
            assert_eq!(secret("added").unwrap(), b"later", "{step:?}");
            assert!(clean(), "{step:?}: nothing is left");
        }

        // ended after the commit: the new data and secrets stay
        let r = ctl.read_link_backup(&file, None).unwrap();
        ctl.place_link_data_upto("l1", &r, Swap::Committed).unwrap();
        ctl.recover_link_data();
        assert_eq!(tree(), b"TREE-backup");
        assert_eq!(secret(store_key).unwrap(), [1u8; 32]);
        assert_eq!(secret("password").unwrap(), b"pw-backup");
        assert_eq!(
            secret("added").unwrap(),
            b"later",
            "not in the backup: kept"
        );
        assert!(clean());

        // a step that fails (the new directory cannot go into place): the
        // call itself puts everything back
        std::fs::write(data.join("framework.tree"), b"TREE-now").unwrap();
        ctl.secrets.set("l1", "password", b"pw-now").unwrap();
        let r = ctl.read_link_backup(&file, None).unwrap();
        let parent = d.join("links/l1");
        std::fs::create_dir_all(parent.join("data.restoring")).unwrap();
        std::fs::rename(parent.join("data.restoring"), parent.join("gone")).unwrap();
        let e = ctl
            .swap_link_data("l1", &parent, &r.secrets, Swap::Done)
            .unwrap_err();
        assert!(matches!(e, RestoreError::File(_)), "{e:?}");
        assert!(e.to_string().contains("data"), "{e}");
        ctl.recover_link("l1");
        assert_eq!(tree(), b"TREE-now");
        assert_eq!(secret("password").unwrap(), b"pw-now");
        assert!(clean());
        // and the whole restore still works after all of that
        ctl.restore_point_apply("l1", &p.id).unwrap();
        assert_eq!(tree(), b"TREE-backup");
        assert_eq!(secret("password").unwrap(), b"pw-backup");
        assert!(clean());
    }

    /// Review of PR 72, item 5: a restore opens nothing when what the
    /// manifest declares does not fit on the disk.
    #[test]
    fn a_backup_that_does_not_fit_on_the_disk_is_not_opened() {
        let f = |size: u64, sealed: bool| format::FileEntry {
            path: "x/y".into(),
            size,
            sha256: String::new(),
            sealed,
            exec: false,
        };
        let files = [f(10 << 20, false), f(30 << 20, true), f(20 << 20, true)];
        // every byte, the largest sealed file once more, and the reserve
        assert_eq!(extract_need(files.iter()), (90 << 20) + KEEP_FREE);
        assert_eq!(extract_need([].iter()), KEEP_FREE);
        let huge = [f(u64::MAX, true), f(5, false)];
        assert_eq!(extract_need(huge.iter()), u64::MAX, "no overflow");

        assert!(room(Some(200.0), 150 << 20).is_ok());
        let e = room(Some(100.0), 150 << 20).unwrap_err();
        assert!(matches!(e, RestoreError::NoRoom { .. }), "{e:?}");
        let e = e.to_string();
        assert!(e.contains("150 MiB") && e.contains("100 MiB"), "{e}");
        assert!(room(Some(1e9), u64::MAX).is_err());
        assert!(room(None, u64::MAX).is_ok(), "unknown on this host");
        // the real disk: a declared size no disk has
        let ctl = super::super::tests::control("room", false, |_| {});
        assert!(ctl.room_for(1 << 20).is_ok());
        assert!(ctl.room_for(u64::MAX / 2).is_err());
    }

    #[test]
    fn identity_secrets_stay_with_their_broker() {
        assert!(broker_made_secret(wyrm_link_sdk::REQUESTER_KEY));
        assert!(broker_made_secret("agent_key"));
        assert!(!broker_made_secret(
            wyrm_link_sdk::driver::persist::STORE_KEY
        ));
        assert!(!broker_made_secret("password"));
    }

    /// The asks as the installer reads them.
    fn asks_of(
        def: &LinkDef,
        package: Option<&packages::Unpacked>,
        known: params_reach::Known<'_>,
    ) -> Vec<String> {
        let marks = params_reach::Marks::default();
        let of_package = package.map(|p| package_asks(p, &marks));
        in_words(
            &def.id,
            &super::asks_of(def, &def.id, of_package.unwrap_or_default(), known, None),
        )
    }

    /// The code of an external link runs elsewhere: no row says what it is.
    #[test]
    fn other_code_is_that_of_a_link_the_broker_runs() {
        let link = |mode, code: &str| LinkDef {
            id: "l".into(),
            driver: "wasm".into(),
            mode,
            params: encode_params(&Value::Map([("component".into(), code.into())].into())).unwrap(),
            token_hash: "h".into(),
            rev: 1,
            origin: Origin::Runtime,
            created: 1,
            display: None,
            granted: None,
            log_level: None,
            grants: Vec::new(),
            host: None,
        };
        for (mode, asks) in [(Mode::External, 0), (Mode::Embedded, 1)] {
            let (def, old) = (link(mode, "second"), link(mode, "first"));
            let said = super::asks_of(&def, &def.id, Asks::default(), NONE, Some(&old));
            assert_eq!(said.rows().len(), asks, "{}", mode.name());
        }
    }

    #[test]
    fn a_backup_says_what_its_link_asks_for() {
        let params = Value::Map(BTreeMap::from([
            ("net".to_owned(), Value::from("plc.example:502")),
            ("serial".to_owned(), Value::from("bus=/dev/ttyUSB0")),
        ]));
        let def = LinkDef {
            id: "a".into(),
            driver: "pkg:demo".into(),
            mode: Mode::Embedded,
            params: encode_params(&params).unwrap(),
            token_hash: String::new(),
            rev: 1,
            origin: Origin::Runtime,
            created: 0,
            display: None,
            granted: None,
            log_level: None,
            host: None,
            grants: vec![crate::registry::LinkGrant::new(
                "wy/{site}/downstream/plc",
                Perm::Write,
            )],
        };
        assert_eq!(
            asks_of(&def, None, NONE),
            [
                "network plc.example:502",
                "serial port bus=/dev/ttyUSB0",
                "write on wy/{site}/downstream/plc"
            ]
        );
        let plain = LinkDef {
            params: encode_params(&Value::Map(BTreeMap::new())).unwrap(),
            grants: Vec::new(),
            host: None,
            ..def
        };
        assert!(asks_of(&plain, None, NONE).is_empty());
    }

    /// A package directory as a backup carries it: its manifest and files.
    fn package_dir(name: &str, manifest: serde_json::Value, files: &[(&str, &[u8])]) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wyrm-restore-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("pkg")).unwrap();
        std::fs::write(d.join("pkg").join(packages::MANIFEST), manifest.to_string()).unwrap();
        for (path, data) in files {
            let p = d.join("pkg").join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, data).unwrap();
        }
        d
    }

    fn manifest(entry: &str, requester: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "name": "demo",
            "version": "1.0.0",
            "description": "d",
            "wyrm_link": wyrm_link_sdk::LINK_PROTOCOL,
            "kind": "process",
            "entries": { packages::platform(): entry },
            "requester": requester,
        })
    }

    #[test]
    fn a_package_of_a_backup_passes_the_validator_of_an_install() {
        let none = serde_json::json!([]);
        // a good one: the record comes from the manifest, and what it asks
        // for is shown
        let grants = serde_json::json!([{ "path": "wy/{site}/downstream/plc", "level": "write" }]);
        let d = package_dir(
            "ok",
            manifest("bin/run", grants),
            &[("bin/run", b"#!/bin/sh\n")],
        );
        let p = checked_package(&d.join("pkg"), &d.join("root"), "backup x@s").unwrap();
        assert_eq!(
            (p.def.name.as_str(), p.def.version.as_str()),
            ("demo", "1.0.0")
        );
        assert_eq!(p.def.entry, "bin/run");
        assert_eq!(p.def.source, "backup x@s");
        let def = LinkDef {
            id: "a".into(),
            driver: "pkg:demo".into(),
            mode: Mode::Process,
            params: encode_params(&Value::Null).unwrap(),
            token_hash: String::new(),
            rev: 1,
            origin: Origin::Runtime,
            created: 0,
            display: None,
            granted: None,
            log_level: None,
            grants: Vec::new(),
            host: None,
        };
        assert_eq!(
            asks_of(&def, Some(&p), NONE),
            ["package demo: write on wy/{site}/downstream/plc"]
        );
        // the same files give the same SHA-256, other files another
        let again = packages::repack(&d.join("pkg")).unwrap();
        assert_eq!(wyrm_core::hex::sha256_hex(&again), p.def.sha256);
        std::fs::write(d.join("pkg/bin/run"), b"#!/bin/sh\nrm -rf /\n").unwrap();
        let other = packages::repack(&d.join("pkg")).unwrap();
        assert_ne!(wyrm_core::hex::sha256_hex(&other), p.def.sha256);

        // an entry outside the package, with a file there to find
        let d = package_dir(
            "escape",
            manifest("../evil", none.clone()),
            &[("bin/run", b"x")],
        );
        std::fs::write(d.join("evil"), b"x").unwrap();
        let e = checked_package(&d.join("pkg"), &d.join("root"), "s")
            .err()
            .unwrap();
        assert!(matches!(e, RestoreError::PackageInvalid(_)), "{e:?}");
        let e = e.to_string();
        assert!(e.contains("not a file of the package"), "{e}");
        // an entry that is not among the files
        let d = package_dir(
            "missing",
            manifest("bin/run", none.clone()),
            &[("bin/other", b"x")],
        );
        assert!(checked_package(&d.join("pkg"), &d.join("root"), "s").is_err());
        // a whole root, and a level that is no level
        for bad in [
            serde_json::json!([{ "path": "wy/{site}/downstream", "level": "write" }]),
            serde_json::json!([{ "path": "wy/{site}/downstream/plc", "level": "config" }]),
            serde_json::json!([{ "path": "wy/{site}/sys", "level": "read" }]),
        ] {
            let d = package_dir(
                "grant",
                manifest("bin/run", bad.clone()),
                &[("bin/run", b"x")],
            );
            let e = checked_package(&d.join("pkg"), &d.join("root"), "s")
                .err()
                .unwrap()
                .to_string();
            assert!(e.contains("requester"), "{bad}: {e}");
        }
        // no manifest at all: files alone are no package
        let d = package_dir("bare", none, &[("bin/run", b"x")]);
        std::fs::remove_file(d.join("pkg").join(packages::MANIFEST)).unwrap();
        assert!(checked_package(&d.join("pkg"), &d.join("root"), "s").is_err());
    }

    fn said(e: &dyn std::fmt::Display, text: &str) {
        assert_eq!(e.to_string(), text);
    }

    fn cancelled() -> tokio::task::JoinError {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(async {
                let task = tokio::spawn(std::future::pending::<()>());
                task.abort();
                task.await.unwrap_err()
            })
    }

    /// A host with the one driver `mockdev`, whose links start and stop and do
    /// nothing.
    struct OneDriver;

    struct Runs;

    impl super::super::RunningLink for Runs {
        fn stop(self: Box<Self>) -> super::super::BoxFut<'static, ()> {
            Box::pin(async {})
        }
    }

    impl super::super::EmbeddedHost for OneDriver {
        fn drivers(&self) -> Vec<&'static str> {
            vec!["mockdev"]
        }
        fn validate(&self, _: &str, _: &Value) -> Result<(), LinkError> {
            Ok(())
        }
        fn start(
            &self,
            _: zenoh::Session,
            _: wyrm_link_sdk::LinkConfig,
            _: String,
            _: Value,
        ) -> super::super::BoxFut<'static, Result<Box<dyn super::super::RunningLink>, LinkError>>
        {
            Box::pin(async { Ok(Box::new(Runs) as Box<dyn super::super::RunningLink>) })
        }
    }

    /// Issue #198 item 1: a restore that installs a NEW link and then fails
    /// (here its data: a framework tree that does not open under the store key
    /// of the backup, restored under another id) leaves no link behind. On
    /// main the link stayed registered, stopped and without data, and the
    /// next restore said it exists.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_new_link_whose_restore_fails_is_removed_again() {
        use wyrm_link_sdk::TestHarness;
        let ctl = super::super::tests::control_hosted("restore-undo", Arc::new(OneDriver));
        let d = ctl.cfg.data_dir.clone();
        ctl.apply(Op::Install(LinkDef {
            id: "l1".into(),
            driver: "mockdev".into(),
            mode: Mode::Embedded,
            params: wyrm_core::codec::to_vec(&Value::Map(Default::default())).unwrap(),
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
        let store_key = wyrm_link_sdk::driver::persist::STORE_KEY;
        let data = d.join("links/l1/data");
        std::fs::create_dir_all(&data).unwrap();
        // no tree the store key opens: it cannot be bound to another id
        std::fs::write(data.join("framework.tree"), b"no sealed tree").unwrap();
        ctl.secrets.set("l1", store_key, &[1u8; 32]).unwrap();
        let file = d.join("l1.wyrm-link");
        ctl.link_backup_to("l1", &file).unwrap();
        let bytes = std::fs::read(&file).unwrap();

        let h = TestHarness::<Admin>::start_with(
            super::super::AdminStart {
                ctl: ctl.clone(),
                embedded: Default::default(),
            },
            |c| {
                c.root = Some("wy/s/sys".into());
                c.open_actions = vec!["hello".into(), "enroll".into()];
                c.overlays = false;
                c.audit = false;
            },
        )
        .await;
        let install = |id: &'static str, accept: bool| {
            let (h, bytes) = (&h, bytes.clone());
            async move {
                let args = Value::Map(BTreeMap::from([
                    ("file".to_owned(), Value::Bytes(bytes)),
                    ("id".to_owned(), Value::Str(id.to_owned())),
                    ("accept".to_owned(), Value::Bool(accept)),
                ]));
                let r = h
                    .invoke("links", "install_backup", args, Some(h.ptok(Perm::Config)))
                    .await;
                let Some(Value::Map(m)) = r.first().and_then(|r| r.value()) else {
                    panic!("no answer: {r:?}");
                };
                match (m.get("success"), m.get("message")) {
                    (Some(Value::Bool(ok)), Some(Value::Str(text))) => (*ok, text.clone()),
                    other => panic!("{other:?}"),
                }
            }
        };

        // the stored connections are not listed, and that is said
        let (ok, said) = install("l2", false).await;
        assert!(!ok && said.contains(params_reach::DATA_ASK), "{said}");
        let (ok, first) = install("l2", true).await;
        assert!(!ok, "{first}");
        assert!(
            first.starts_with("the framework tree of the backup: "),
            "the cause first: {first}"
        );
        assert!(
            first.ends_with("; link l2, which this restore installed, is removed again"),
            "{first}"
        );
        // the registry, the files, the secrets and the tree agree: no link l2
        assert!(!ctl.registry().links.contains_key("l2"));
        assert!(!ctl.registry().retired.contains("l2"), "the id is free");
        assert!(!d.join("links/l2").exists());
        assert!(ctl.secrets.for_link("l2").is_empty());
        assert!(h.meta("links/l2").await.1.is_none(), "no node of it");
        // so the same restore answers the same again, never "exists"
        let (ok, second) = install("l2", true).await;
        assert!(!ok && second == first, "{second}");
        // an existing link behaves as before: nothing of it is removed
        let (ok, m) = install("l1", true).await;
        assert!(ok, "{m}");
        assert!(ctl.registry().links.contains_key("l1"));
        h.stop().await;
    }

    /// A backup says where a link's directories are, not the person who restores it: each new
    /// one is shown by its path and needs `accept`, one that only the broker reads is refused.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn the_directories_of_a_restored_link_are_shown() {
        use wyrm_link_sdk::TestHarness;
        let ctl = super::super::tests::control_hosted("restore-roots", Arc::new(OneDriver));
        let d = ctl.cfg.data_dir.clone();
        let params = |dir: &Path| {
            let text = Value::Str(dir.display().to_string());
            encode_params(&Value::Map(BTreeMap::from([("dirs".to_owned(), text)]))).unwrap()
        };
        let base = std::env::temp_dir().join(format!("wyrm-roots-{}", std::process::id()));
        let (here, more) = (base.join("here"), base.join("more"));
        let package = |name: &str, param: &str| {
            let m = serde_json::json!({
                "name": name, "version": "9.0.0", "wyrm_link": wyrm_link_sdk::LINK_PROTOCOL,
                "kind": "process", "entries": { packages::platform(): "bin/run" },
                "host": { "paths_param": param },
            });
            let zip = packages::testkit::zip_of(&[
                (packages::MANIFEST, m.to_string().as_bytes(), 0o644),
                ("bin/run", b"x", 0o755),
            ])
            .unwrap();
            let root = ctl.packages_root();
            let unpacked = packages::unpack(&zip, &root, "zip", 1).unwrap();
            let p = unpacked.def.clone();
            unpacked.commit(&root).unwrap();
            p
        };
        let p = package("files", "dirs");
        ctl.apply(Op::PutPackage(p.clone())).unwrap();
        ctl.apply(Op::Install(LinkDef {
            id: "f".into(),
            driver: "pkg:files".into(),
            mode: Mode::Process,
            params: params(&here),
            token_hash: "h".into(),
            rev: 1,
            origin: Origin::Runtime,
            created: 1,
            display: None,
            granted: None,
            log_level: None,
            grants: Vec::new(),
            host: p.host.clone(),
        }))
        .unwrap();
        let set = |dir: &Path| {
            let op = Op::Update {
                id: "f".into(),
                mode: Mode::Process,
                params: params(dir),
            };
            ctl.apply(op).unwrap();
        };
        let backup = |dir: &Path| {
            set(dir);
            let file = d.join("f.wyrm-link");
            ctl.link_backup_to("f", &file).unwrap();
            set(&here);
            std::fs::read(&file).unwrap()
        };
        let h = TestHarness::<Admin>::start_with(
            super::super::AdminStart {
                ctl: ctl.clone(),
                embedded: Default::default(),
            },
            |c| {
                c.root = Some("wy/s/sys".into());
                c.open_actions = vec!["hello".into(), "enroll".into()];
                c.overlays = false;
                c.audit = false;
            },
        )
        .await;
        let restore = |file: Vec<u8>, id: &'static str, accept: bool| {
            let h = &h;
            async move {
                let args = Value::Map(BTreeMap::from([
                    ("file".to_owned(), Value::Bytes(file)),
                    ("id".to_owned(), Value::Str(id.to_owned())),
                    ("accept".to_owned(), Value::Bool(accept)),
                ]));
                let r = h
                    .invoke("links", "install_backup", args, Some(h.ptok(Perm::Config)))
                    .await;
                match r.first().and_then(|r| r.value()) {
                    Some(Value::Map(m)) => match (m.get("success"), m.get("message")) {
                        (Some(Value::Bool(ok)), Some(Value::Str(text))) => (*ok, text.clone()),
                        other => panic!("{other:?}"),
                    },
                    other => panic!("no answer: {other:?}"),
                }
            }
        };
        let shown = crate::isolation::resolved(&more).display().to_string();
        let file = backup(&more);
        // over the link that is here, which reaches another directory, and as a new link
        for id in ["f", "g"] {
            let (ok, m) = restore(file.clone(), id, false).await;
            assert!(!ok && m.contains(&shown), "{id}: {m}");
        }
        assert_eq!(ctl.registry().links["f"].params, params(&here));
        assert!(!ctl.registry().links.contains_key("g"));
        // accepted: not for the directory any more
        let (_, m) = restore(file, "f", true).await;
        assert_eq!(ctl.registry().links["f"].params, params(&more), "{m}");
        set(&here);
        // one inside what the link reaches already is nothing new
        let (_, m) = restore(backup(&here.join("sub")), "f", false).await;
        assert_eq!(
            ctl.registry().links["f"].params,
            params(&here.join("sub")),
            "{m}"
        );
        // a link that ran in the broker, whose driver is a package here: its definition says
        // that it has nothing of the host, the package gives it the directory
        let text = Value::Str(more.display().to_string());
        let built_in = LinkDef {
            id: "old".into(),
            driver: "localfs".into(),
            mode: Mode::Embedded,
            params: encode_params(&Value::Map([("allowed_roots".to_owned(), text)].into()))
                .unwrap(),
            token_hash: String::new(),
            host: Some(HostGrants::default()),
            ..ctl.registry().links["f"].clone()
        };
        ctl.apply(Op::Install(built_in)).unwrap();
        let path = d.join("old.wyrm-link");
        ctl.link_backup_to("old", &path).unwrap();
        let file = std::fs::read(&path).unwrap();
        ctl.apply(Op::PutPackage(package("localfs", "allowed_roots")))
            .unwrap();
        let (ok, m) = restore(file, "new", false).await;
        assert!(!ok && m.contains(&shown), "{m}");
        // never one that only the broker reads
        set(&here);
        let (ok, m) = restore(backup(&d.join("pki")), "f", true).await;
        assert!(!ok && m.contains("only the broker reads"), "{m}");
        assert_eq!(ctl.registry().links["f"].params, params(&here));
        h.stop().await;
    }

    /// A link that has a certificate is not removed by the broker on its own:
    /// its id would be retired with it (`Registry`, `Op::Remove`).
    #[test]
    fn a_new_link_with_a_certificate_is_not_taken_back() {
        let def = |mode: Mode, token_hash: &str| LinkDef {
            id: "l".into(),
            driver: "x".into(),
            mode,
            params: Vec::new(),
            token_hash: token_hash.into(),
            rev: 1,
            origin: Origin::Runtime,
            created: 1,
            display: None,
            granted: None,
            log_level: None,
            grants: Vec::new(),
            host: None,
        };
        assert!(kept_with_its_id(&def(Mode::Embedded, "")).is_none());
        assert!(matches!(
            kept_with_its_id(&def(Mode::Process, "h")),
            Some(Kept::Certificate)
        ));
        assert!(matches!(
            kept_with_its_id(&def(Mode::External, "h")),
            Some(Kept::External)
        ));
        // once remote, switched to embedded: the certificate still exists
        assert!(matches!(
            kept_with_its_id(&def(Mode::Embedded, "h")),
            Some(Kept::Certificate)
        ));
        // the rule is the registry's own: such a removal retires the id
        for (d, retires) in [
            (def(Mode::Embedded, ""), false),
            (def(Mode::Process, "h"), true),
            (def(Mode::External, "h"), true),
            (def(Mode::Embedded, "h"), true),
        ] {
            let mut r = crate::registry::Registry::default();
            wyrm_state::State::apply(&mut r, &Op::Install(d.clone())).unwrap();
            wyrm_state::State::apply(&mut r, &Op::Remove("l".into())).unwrap();
            assert_eq!(r.retired.contains("l"), retires, "{:?}", d.mode);
            assert_eq!(kept_with_its_id(&d).is_some(), retires, "{:?}", d.mode);
        }
    }

    /// Rule 8 (audit T7): every refusal says, byte for byte, what it said when
    /// it was a `String`. The texts reach an action's answer (`install_backup`
    /// `message`, `restore_apply` `skipped`), the audit journal and the log.
    #[test]
    fn every_error_says_what_its_text_said() {
        let io = || std::io::Error::other("no");
        let file = || FileError::new(Path::new("/d/f"), io());
        let boxed = || -> secret::Error { "no".into() };
        let refused = || LinkError::new(Status::Busy, "said by another operation");
        let codec = || wyrm_core::codec::CodecError::Decode("no".into());

        use UploadError as U;
        said(&U::Size, "size: 1 to 68719476736 bytes");
        said(
            &U::DiskFull {
                want: 150.4,
                free: 99.6,
            },
            "the file needs about 150 MiB on the disk of data_dir, 100 MiB are free",
        );
        said(&U::TooMany, "2 uploads are open; finish or abort one");
        said(&U::PartSize, "data: 1 to 16777216 bytes");
        said(&U::NotFound("u1".into()), "upload u1");
        said(
            &U::OutOfOrder { offset: 4, next: 0 },
            "offset 4: the next part starts at 0",
        );
        said(
            &U::TooLong { size: 10 },
            "more than the 10 bytes of restore_begin",
        );
        said(
            &U::Incomplete {
                id: "u1".into(),
                received: 4,
                size: 10,
            },
            "upload u1: 4 of 10 bytes received",
        );
        said(&U::InUse, "the upload is in use");
        said(&U::File(file()), "/d/f: no");
        // `UploadError::NoRandomness` shows its cause alone, as `e.to_string()`
        // did; the cause is made by `wyrm_core::rand` only

        use HistoryError as H;
        said(&H::File(file()), "/d/f: no");
        said(&H::Page(codec()), "cbor decode: no");
        said(
            &H::Row(DecodeError::new(
                "[0]",
                decode::Fault::Type("[key, t, v, q]"),
            )),
            "history: [0]: expected [key, t, v, q]",
        );
        said(
            &H::Key {
                key: "a//b".into(),
                source: wyrm_core::keyspace::validate_path("a//b").unwrap_err(),
            },
            "history: key \"a//b\": empty segment",
        );
        said(
            &H::Store(wyrm_history::store::Error::Db("no".into())),
            "history store: no",
        );
        said(&H::NoSeries, "history: no series");

        use RestoreError as R;
        said(&R::NoFile, "file or upload: required");
        said(&R::Upload(U::InUse), "the upload is in use");
        said(
            &R::Read(format::ReadError::ManifestTooLarge),
            "manifest: too large",
        );
        said(
            &R::Key(format::KeyError::WrongPassphrase),
            "wrong passphrase",
        );
        said(
            &R::Key(format::KeyError::PassphraseRequired),
            "passphrase: required, the backup is sealed with one",
        );
        said(
            &R::KeyFile {
                file: "secrets.key",
                source: boxed(),
            },
            "secrets.key: no",
        );
        said(
            &R::BrokerBackup,
            "a broker backup: restore it from System, not as a link",
        );
        said(
            &R::NoRoom {
                want: 150.4,
                free: 99.6,
            },
            "the backup opens into about 150 MiB on the disk of data_dir, 100 MiB are free: \
             nothing of it is opened",
        );
        said(&R::File(file()), "/d/f: no");
        said(&R::Stage(StageError::Dir(file())), "/d/f: no");
        let join = cancelled();
        let text = join.to_string();
        said(&R::Task(join), &text);
        let decode = || minicbor::decode::Error::message("no");
        said(
            &R::Settings {
                path: "settings/link.cbor".into(),
                source: decode(),
            },
            &format!("settings/link.cbor: {}", decode()),
        );
        said(
            &R::LinkId(crate::registry::LinkIdError::Reserved("admin".into())),
            "link id \"admin\" is reserved",
        );
        said(&R::SecretsDecode(codec()), "cbor decode: no");
        said(
            &R::SecretsShape {
                path: "data/secrets".into(),
                source: DecodeError::new("token", decode::Fault::Type("bytes")),
            },
            "data/secrets: token: expected bytes",
        );
        said(&R::Repack("no".into()), "no");
        said(
            &R::PackageInvalid("no".into()),
            "the package of the backup: no",
        );
        said(&R::Busy(refused()), "said by another operation");
        said(
            &R::Asks {
                link: "plc".into(),
                asks: vec!["network a:1".into(), "write on wy/s/downstream/b".into()],
            },
            "the link plc of the backup asks for: network a:1; write on wy/s/downstream/b. \
             Nothing is installed: read them, then install again with Accept Requested Rights",
        );
        said(
            &R::ConfigLink("plc".into()),
            "link plc is defined in wyrmd.json5: not replaced",
        );
        said(
            &R::OtherLink {
                id: "plc".into(),
                here: "modbus".into(),
                here_mode: Mode::Embedded,
                backup: "pkg:demo".into(),
                backup_mode: Mode::Process,
            },
            "link plc exists and runs modbus (embedded); the backup is of pkg:demo (process)",
        );
        said(
            &R::Params(crate::secrets::SecretInParams::Name("params.pw".into())),
            "params.pw: looks like a secret; use links/<id>/~act/set_secret",
        );
        said(&R::AgentRefs(refused()), "said by another operation");
        said(
            &R::NoDriver("modbus".into()),
            "driver modbus is not built into this broker",
        );
        said(&R::DriverParams(refused()), "said by another operation");
        said(
            &R::Grant(crate::registry::GrantError::FlowsLevel),
            "grant: flows: at most read (flows are commanded by people)",
        );
        said(
            &R::IdTaken("plant".into()),
            "link id \"plant\" is a downstream site or an operator of this broker",
        );
        said(
            &R::PackageContent {
                name: "demo".into(),
                version: "1.0.0".into(),
            },
            "package demo 1.0.0 is installed here with other content than the backup holds",
        );
        said(
            &R::PackageVersion {
                name: "demo".into(),
                here: "1.0.0".into(),
                backup: "2.0.0".into(),
            },
            "package demo 1.0.0 is installed here; the backup holds 2.0.0. One version per \
             package: update or roll back the package first, or restore the backup without \
             its package section",
        );
        said(
            &R::PackageMissing("demo".into()),
            "package demo is not installed here and the backup does not hold it",
        );
        said(
            &R::PackageOther {
                holds: "other".into(),
                runs: "demo".into(),
            },
            "the backup holds package other, the link runs demo",
        );
        said(
            &R::NoListener,
            "process links need a tls/ listener on the broker",
        );
        said(&R::PackageCommit("no".into()), "no");
        said(
            &R::Component(crate::control::ComponentError::Store(
                std::io::Error::other("no"),
            )),
            "no",
        );
        said(
            &R::Registry(StateError::Rejected("no".into())),
            "operation rejected: no",
        );
        let declared = refused();
        let text = declared.to_string();
        said(&R::Declare(declared), &text);
        said(
            &R::RestorePoint(crate::control::updates::TakePointError::Point {
                link: "plc".into(),
                source: crate::restore_point::MakeError::Point(
                    crate::restore_point::PointError::Id("..".into()),
                ),
            }),
            "restore point of plc: restore point \"..\"",
        );
        said(&R::Stop(refused()), "said by another operation");
        said(&R::Start(refused()), "said by another operation");
        said(&R::Install(refused()), "said by another operation");
        said(&R::SetGrant(refused()), "said by another operation");
        said(
            &R::AgentKey(boxed()),
            "the agent's API key for the old api_base cannot be dropped (no); nothing is restored",
        );
        said(&R::DataDir(refused()), "said by another operation");
        said(&R::NoParent(PathBuf::from("/d")), "/d: no parent");
        said(&R::Dir("no".into()), "no");
        said(&R::UnsafePath("..".into()), "unsafe path ..");
        said(
            &R::NoStoreKey,
            "the backup holds a framework tree without its store key",
        );
        said(
            &R::TakenBack {
                id: "l2".into(),
                error: Box::new(R::NoStoreKey),
            },
            "the backup holds a framework tree without its store key; link l2, which this \
             restore installed, is removed again",
        );
        let stays = |why: Kept| R::LinkStays {
            id: "l2".into(),
            error: Box::new(R::NoStoreKey),
            why,
        };
        said(
            &stays(Kept::Certificate),
            "the backup holds a framework tree without its store key; link l2, which this \
             restore installed, stays and does not run; what the backup holds for it \
             beyond its settings may be missing: it has a certificate, and the id of a link removed with one is never \
             used again, so the broker does not remove it on its own. Install its link backup \
             again with sys/links ▸ install_backup (an existing link is replaced in place), \
             or remove it and restore it under another id",
        );
        said(
            &stays(Kept::External),
            "the backup holds a framework tree without its store key; link l2, which this \
             restore installed, stays and does not run; what the backup holds for it \
             beyond its settings may be missing: it has a certificate, and the id of a link removed with one is never \
             used again, so the broker does not remove it on its own. Its token was shown to \
             nobody and nothing connects as it: remove it and restore it under another id",
        );
        said(
            &stays(Kept::NotRemoved(LinkError::internal("no"))),
            "the backup holds a framework tree without its store key; link l2, which this \
             restore installed, stays and does not run; what the backup holds for it \
             beyond its settings may be missing: it was not removed (no). Remove it with sys/links ▸ remove, then \
             restore again",
        );
        said(
            &R::Rebind(wyrm_link_sdk::driver::persist::RebindError::Open),
            "the framework tree of the backup: does not open with its store key",
        );
        said(&R::Secrets(boxed()), "secrets: no");
        said(&R::NoLink("plc".into()), "no link plc");
        said(
            &R::NoData(PathBuf::from("/d/f")),
            "/d/f: no private data in it",
        );
    }

    /// The status of every refusal of an upload, as the handlers gave it
    /// before the refusals had a type; the message is the text.
    #[test]
    fn an_upload_is_refused_with_its_status() {
        use UploadError as U;
        let file = || FileError::new(Path::new("/d/f"), std::io::Error::other("no"));
        for (e, status) in [
            (U::Size, Status::InvalidParameter),
            (
                U::DiskFull {
                    want: 2.0,
                    free: 1.0,
                },
                Status::ResourceExhausted,
            ),
            (U::TooMany, Status::Busy),
            (U::PartSize, Status::InvalidParameter),
            (U::NotFound("u".into()), Status::NotFound),
            (U::OutOfOrder { offset: 1, next: 0 }, Status::OutOfRange),
            (U::TooLong { size: 1 }, Status::OutOfRange),
            (
                U::Incomplete {
                    id: "u".into(),
                    received: 0,
                    size: 1,
                },
                Status::InvalidParameter,
            ),
            (U::InUse, Status::Busy),
            (U::File(file()), Status::InternalError),
        ] {
            let text = e.to_string();
            assert_eq!(e.status(), status, "{text}");
            let l = LinkError::from(e);
            assert_eq!((l.status, l.message.as_str()), (status, text.as_str()));
        }
        // through the functions: the order of the checks
        let ctl = super::super::tests::control("upload-status", false, |_| {});
        let st = |e: UploadError| e.status();
        assert_eq!(
            ctl.upload_begin(0).map_err(st),
            Err(Status::InvalidParameter)
        );
        let u = ctl.upload_begin(4).unwrap();
        ctl.upload_begin(4).unwrap();
        assert_eq!(ctl.upload_begin(4).map_err(st), Err(Status::Busy));
        assert!(matches!(
            ctl.upload_part(&u, 1, b"x"),
            Err(U::OutOfOrder { offset: 1, next: 0 })
        ));
        assert!(matches!(
            ctl.upload_part(&u, 0, b"12345"),
            Err(U::TooLong { size: 4 })
        ));
        assert!(matches!(
            ctl.upload_part("nope", 0, b"x"),
            Err(U::NotFound(_))
        ));
        assert!(matches!(ctl.upload_part(&u, 0, b""), Err(U::PartSize)));
        assert!(matches!(
            ctl.upload_take(&u),
            Err(U::Incomplete {
                received: 0,
                size: 4,
                ..
            })
        ));
        assert_eq!(ctl.upload_part(&u, 0, b"1234").unwrap(), 4);
        let taken = ctl.upload_take(&u).unwrap();
        assert!(matches!(ctl.upload_take(&u), Err(U::InUse)));
        drop(taken);
    }

    /// #140: an abort while a restore reads the upload (its caller lost the
    /// answer) removes it once that call lets it go, also after a refusal;
    /// an idle one goes at once, an unknown id is no error. Its place is
    /// free for a new upload either way.
    #[test]
    fn an_abort_frees_the_upload_once_its_restore_ends() {
        let ctl = super::super::tests::control("upload-abort", false, |_| {});
        let u = ctl.upload_begin(4).unwrap();
        let idle = ctl.upload_begin(4).unwrap();
        ctl.upload_part(&u, 0, b"1234").unwrap();
        let taken = ctl.upload_take(&u).unwrap();
        let path = taken.path().to_owned();
        ctl.upload_abort(&u);
        assert!(path.exists() && ctl.uploads().contains_key(&u), "in use");
        assert!(ctl.upload_begin(4).is_err(), "both places still held");
        // the restore was refused: it would be kept for another try
        taken.release(false);
        assert!(!path.exists() && !ctl.uploads().contains_key(&u));
        ctl.upload_abort(&idle);
        assert!(ctl.uploads().is_empty());
        ctl.upload_abort("gone");
        ctl.upload_begin(4).unwrap();
        ctl.upload_begin(4).unwrap();
    }

    /// A call that ends early (its future dropped, the invoke's time
    /// limit) lets its upload go: kept for another try, or removed when
    /// `restore_abort` dropped it meanwhile.
    #[test]
    fn an_upload_is_released_when_its_call_ends_early() {
        let ctl = super::super::tests::control("upload-early", false, |_| {});
        let u = ctl.upload_begin(4).unwrap();
        ctl.upload_part(&u, 0, b"1234").unwrap();
        drop(ctl.upload_take(&u).unwrap());
        assert!(!ctl.uploads()[&u].busy, "free again");
        // taken again, aborted while in use, then the call ends early
        let taken = ctl.upload_take(&u).unwrap();
        let path = taken.path().to_owned();
        ctl.upload_abort(&u);
        drop(taken);
        assert!(!path.exists() && !ctl.uploads().contains_key(&u));
    }

    /// A caller tells the refusals of a backup file apart by their type: a
    /// missing or a wrong passphrase, a backup of the other kind, a file that
    /// is no backup.
    #[test]
    fn a_link_backup_is_refused_by_its_type() {
        let ctl = super::super::tests::control("restore-types", false, |_| {});
        let d = ctl.cfg.data_dir.clone();
        std::fs::write(d.join("garbage"), b"not a zip").unwrap();
        assert!(matches!(
            ctl.read_link_backup(&d.join("garbage"), None),
            Err(RestoreError::Read(format::ReadError::NotZip(_)))
        ));
        assert!(matches!(
            ctl.read_link_backup(&d.join("nope"), None),
            Err(RestoreError::Read(format::ReadError::File { .. }))
        ));
        assert!(matches!(
            ctl.link_restore_data("nolink", &d.join("garbage")),
            Err(RestoreError::NoLink(id)) if id == "nolink"
        ));
    }
}
