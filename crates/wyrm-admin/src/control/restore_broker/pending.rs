//! The plan of a staged restore, that the next start applies, commits or undoes.

use super::*;

/// `data_dir/restore.pending`: a staged restore, applied at the next start.
pub const PENDING: &str = "restore.pending";
pub(super) const PENDING_TMP: &str = "restore.pending.tmp";
pub(super) const PLAN: &str = "plan.json";
pub(super) const STORAGE_TREE: &str = "storage.tree.cbor";
pub(super) const LINK_SECRETS: &str = "link-secrets.cbor";
/// `data_dir/restore.failed`: a restore that was not applied, with its
/// plan and the reason (`error.txt`); the state before it is in place.
pub const FAILED: &str = "restore.failed";
/// A restore that was applied and committed, being removed.
const DONE: &str = "restore.done";
/// What was there before the first change, written before it.
pub(super) const BEFORE: &str = "before.json";
/// What the restore replaced, kept until it is committed: `old/<path>`.
pub(super) const OLD: &str = "old";
/// The restore is being undone (with the reason): a start goes on with it.
const UNDO: &str = "undo";
const ERROR: &str = "error.txt";
/// The failure was audited.
const REPORTED: &str = "reported";
pub(super) const SECRETS_BIN: &str = "secrets.bin";

/// What [`apply_pending`] does, written by `restore_apply`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub by: String,
    /// `<site> <created>` of the backup.
    pub backup: String,
    pub sections: Vec<SectionName>,
    /// Paths under `data_dir` removed first (stale certificates of
    /// replaced keys).
    #[serde(default)]
    pub remove: Vec<String>,
    /// Remove every `links/<id>/*.pem` and `*.key`: issued by the CA that
    /// is replaced.
    #[serde(default)]
    pub strip_link_certs: bool,
    /// Directories under `data_dir` replaced by `data/<dir>` of the folder.
    #[serde(default)]
    pub dirs: Vec<String>,
    /// Files under `data_dir` replaced by `data/<file>` of the folder.
    #[serde(default)]
    pub files: Vec<String>,
    /// `(package, entry path under data_dir)`: published to the component
    /// store again.
    #[serde(default)]
    pub components: Vec<(String, String)>,
    /// The sequence of the releases index the backup's broker had read: this
    /// host's is raised to it (0: the backup says none).
    #[serde(default)]
    pub update_seen: u64,
    /// That of the links index.
    #[serde(default)]
    pub links_seen: u64,
}

/// What a start applied.
#[derive(Debug, Clone, PartialEq)]
pub struct Applied {
    pub by: String,
    pub backup: String,
    pub sections: Vec<SectionName>,
}

/// Why the plan of a staged restore is not taken ([`read_plan`]).
#[derive(Debug, thiserror::Error)]
pub enum PlanError {
    #[error(transparent)]
    File(#[from] FileError),
    /// Not a plan, or one with a section this build does not know.
    #[error("plan.json: {0}")]
    Json(#[source] serde_json::Error),
    /// A path that would leave the `data_dir`.
    #[error("restore.pending: {0}")]
    Path(#[source] format::PathError),
    /// A package name of `components` that is no name.
    #[error("{0}")]
    Component(#[source] wyrm_core::keyspace::KeyError),
}

/// Why the link secrets a restore staged do not read ([`parse_link_secrets`]).
/// No variant holds a secret: a link's id and a secret's name only.
#[derive(Debug, thiserror::Error)]
pub enum LinkSecretsError {
    #[error("link secrets: {0}")]
    Decode(#[source] wyrm_core::codec::CodecError),
    /// No map of links, each a map of bytes by name (`plc.password:
    /// expected bytes`).
    #[error("link secrets: {0}")]
    Shape(#[source] wyrm_core::decode::DecodeError),
    /// A link id that is none (`registry::validate_link_id`, as it says it).
    #[error("{0}")]
    LinkId(#[source] crate::registry::LinkIdError),
}

/// Why the storage of a backup was not built from its tree ([`build_storage`]).
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error(transparent)]
    File(#[from] FileError),
    /// The tree is no CBOR.
    #[error("storage tree: unreadable")]
    TreeDecode(#[source] wyrm_core::codec::CodecError),
    /// The tree is CBOR and no list of storage nodes; the field that is not.
    #[error("storage tree: {0}")]
    TreeShape(#[source] wyrm_core::decode::DecodeError),
    /// The new store did not open or did not take the nodes.
    #[error("{0}")]
    Store(#[source] wyrm_storage::Error),
}

/// Why a staged restore was not put in place and the state before it could
/// not be put back either ([`apply_pending`], [`undo_pending`]); also every
/// failure of the plan itself, whose text is the `error.txt` of
/// `restore.failed` when the state before it is back.
#[derive(Debug, thiserror::Error)]
pub enum PendingError {
    #[error(transparent)]
    Plan(#[from] PlanError),
    /// The plan does not read and the restore had begun: nothing says what
    /// to put back.
    #[error("{0}; the restore had begun: see restore.pending")]
    Begun(#[source] PlanError),
    #[error(transparent)]
    File(#[from] FileError),
    /// `before.json` (what was there before the first change) does not read.
    #[error("before.json: {0}")]
    Before(#[source] serde_json::Error),
    #[error("{0}")]
    BeforeEncode(#[source] serde_json::Error),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    LinkSecrets(#[from] LinkSecretsError),
    /// The secret store in place did not open or did not take a link's secret.
    #[error("{0}")]
    SecretStore(#[source] secret::Error),
}

/// A path of a plan: relative, plain segments.
fn plan_path(p: &str) -> Result<(), PlanError> {
    format::check_path(p).map_err(PlanError::Path)
}

/// What was under `data_dir` before a staged restore changed anything.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Before {
    /// Paths the plan replaces that were there.
    existed: Vec<String>,
    /// Paths the plan removes that were there (set aside, never deleted).
    moved: Vec<String>,
    /// Every path the plan puts something at, in the order it does.
    placed: Vec<String>,
}

/// A restore that was not applied ([`take_failure`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub by: String,
    pub backup: String,
    pub sections: Vec<SectionName>,
    pub error: String,
}

fn is_there(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok()
}

fn move_to(from: &Path, to: &Path) -> Result<(), FileError> {
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d).map_err(|e| FileError::new(d, e))?;
    }
    std::fs::rename(from, to).map_err(|e| FileError::new(to, e))
}

fn component_target(name: &str) -> String {
    format!("packages/.wasm/{name}.wasm")
}

/// The plan of the folder, checked: every path relative and plain.
pub(super) fn read_plan(pending: &Path) -> Result<Plan, PlanError> {
    let text =
        std::fs::read(pending.join(PLAN)).map_err(|e| FileError::new(&pending.join(PLAN), e))?;
    let plan: Plan = serde_json::from_slice(&text).map_err(PlanError::Json)?;
    for p in plan.remove.iter().chain(&plan.dirs).chain(&plan.files) {
        plan_path(p)?;
    }
    for (name, entry) in &plan.components {
        plan_path(entry)?;
        wyrm_core::keyspace::validate_segment(name).map_err(PlanError::Component)?;
    }
    Ok(plan)
}

/// What is there now, before anything of `plan` is done.
fn look_before(data_dir: &Path, pending: &Path, plan: &Plan) -> Before {
    let mut moved: Vec<String> = plan
        .remove
        .iter()
        .filter(|p| is_there(&data_dir.join(p)))
        .cloned()
        .collect();
    if plan.strip_link_certs {
        for link in std::fs::read_dir(data_dir.join("links"))
            .into_iter()
            .flatten()
            .flatten()
        {
            for f in std::fs::read_dir(link.path())
                .into_iter()
                .flatten()
                .flatten()
            {
                let name = f.file_name().to_string_lossy().into_owned();
                if f.path().is_file() && (name.ends_with(".pem") || name.ends_with(".key")) {
                    moved.push(format!(
                        "links/{}/{name}",
                        link.file_name().to_string_lossy()
                    ));
                }
            }
        }
    }
    moved.sort();
    let mut placed: Vec<String> = plan.dirs.iter().chain(&plan.files).cloned().collect();
    placed.extend(plan.components.iter().map(|(n, _)| component_target(n)));
    for extra in [(STORAGE_TREE, "storage"), (LINK_SECRETS, SECRETS_BIN)] {
        if pending.join(extra.0).is_file() && !placed.iter().any(|p| p == extra.1) {
            placed.push(extra.1.to_owned());
        }
    }
    // what a removal takes away is not there for what is placed after it
    let gone = |p: &String| {
        moved
            .iter()
            .any(|m| p == m || p.starts_with(&format!("{m}/")))
    };
    let existed = placed
        .iter()
        .filter(|p| is_there(&data_dir.join(p)) && !gone(p))
        .cloned()
        .collect();
    Before {
        existed,
        moved,
        placed,
    }
}

/// Do the plan. Every step may run again after a start that stopped in it.
/// What a step replaces or removes goes to `old/` first, never away.
fn forward(
    data_dir: &Path,
    pending: &Path,
    plan: &Plan,
    before: &Before,
) -> Result<(), PendingError> {
    let (staged, old) = (pending.join("data"), pending.join(OLD));
    let existed = |p: &str| before.existed.iter().any(|e| e == p);
    // what is at `p` goes aside, once; a leftover of an earlier try goes
    let aside = |p: &str| -> Result<(), FileError> {
        let (to, keep) = (data_dir.join(p), old.join(p));
        if !is_there(&to) {
            return Ok(());
        }
        if existed(p) && !is_there(&keep) {
            move_to(&to, &keep)
        } else {
            crate::nofollow::remove_any(&to).map_err(|e| FileError::new(&to, e))
        }
    };
    for m in &before.moved {
        let (at, keep) = (data_dir.join(m), old.join(m));
        if is_there(&at) && !is_there(&keep) {
            move_to(&at, &keep)?;
        }
    }
    // a staging of an earlier build left the storage as its tree: built
    // here, in the folder, before it is moved like any directory
    let tree = pending.join(STORAGE_TREE);
    let mut dirs = plan.dirs.clone();
    if tree.is_file() {
        let built = staged.join("storage");
        crate::nofollow::remove_any(&built).map_err(|e| FileError::new(&built, e))?;
        build_storage(&tree, &built)?;
        if !dirs.iter().any(|d| d == "storage") {
            dirs.push("storage".into());
        }
    }
    for p in dirs.iter().chain(&plan.files) {
        let from = staged.join(p);
        // moved already by a start that stopped after it
        if !is_there(&from) {
            continue;
        }
        aside(p)?;
        move_to(&from, &data_dir.join(p))?;
    }
    for (name, entry) in &plan.components {
        let target = component_target(name);
        aside(&target)?;
        let to = data_dir.join(&target);
        if let Some(d) = to.parent() {
            std::fs::create_dir_all(d).map_err(|e| FileError::new(d, e))?;
        }
        std::fs::copy(data_dir.join(entry), &to).map_err(|e| FileError::new(&to, e))?;
    }
    // link secrets go into the store that is in place now; the store as it
    // was is kept first
    let secrets = pending.join(LINK_SECRETS);
    if secrets.is_file() {
        let (at, keep) = (data_dir.join(SECRETS_BIN), old.join(SECRETS_BIN));
        if existed(SECRETS_BIN) && !is_there(&keep) {
            let bytes = Zeroizing::new(std::fs::read(&at).map_err(|e| FileError::new(&at, e))?);
            secret::write_private(&keep, &bytes).map_err(|e| FileError::new(&keep, e))?;
        }
        let bytes =
            Zeroizing::new(std::fs::read(&secrets).map_err(|e| FileError::new(&secrets, e))?);
        let links = parse_link_secrets(&bytes)?;
        let store =
            crate::secrets::SecretStore::open(data_dir).map_err(PendingError::SecretStore)?;
        for (link, m) in links {
            for (name, b) in m {
                store
                    .set(&link, &name, &b)
                    .map_err(PendingError::SecretStore)?;
            }
        }
    }
    Ok(())
}

/// `{link: {name: bytes}}`.
pub(super) type LinkSecrets = BTreeMap<String, BTreeMap<String, Zeroizing<Vec<u8>>>>;

/// The link secrets a restore staged: `{link: {name: bytes}}`, without the
/// ones a broker makes for a link's identity (never taken from a backup).
pub(super) fn parse_link_secrets(bytes: &[u8]) -> Result<LinkSecrets, LinkSecretsError> {
    let all = wyrm_core::codec::from_slice::<Value>(bytes).map_err(LinkSecretsError::Decode)?;
    let links = wyrm_core::decode::map_of::<BTreeMap<String, Value>>("", all)
        .map_err(LinkSecretsError::Shape)?;
    let mut out = BTreeMap::new();
    for (link, m) in links {
        crate::registry::validate_link_id(&link).map_err(LinkSecretsError::LinkId)?;
        let of_link = wyrm_core::decode::map_of::<Vec<u8>>(&link, Value::Map(m))
            .map_err(LinkSecretsError::Shape)?
            .into_iter()
            .filter(|(name, _)| !broker_made_secret(name))
            .map(|(name, b)| (name, Zeroizing::new(b)))
            .collect();
        out.insert(link, of_link);
    }
    Ok(out)
}

/// The storage of a backup (`storage/tree.cbor`) as a new store at `dir`.
pub(super) fn build_storage(tree: &Path, dir: &Path) -> Result<(), StorageError> {
    let bytes = std::fs::read(tree).map_err(|e| FileError::new(tree, e))?;
    let value = wyrm_core::codec::from_slice(&bytes).map_err(StorageError::TreeDecode)?;
    let changes = replication::parse_changes(value).map_err(StorageError::TreeShape)?;
    let store = wyrm_storage::Store::open(dir).map_err(StorageError::Store)?;
    store
        .apply(changes.put, Vec::new())
        .map_err(StorageError::Store)?;
    Ok(())
}

/// Put back what [`forward`] replaced or removed, then keep the folder as
/// `restore.failed` with `why`. Every step may run again. `Err`: something
/// could not be put back (the state is then neither the old nor the new).
fn undo(data_dir: &Path, pending: &Path, before: &Before, why: &str) -> Result<(), FileError> {
    let old = pending.join(OLD);
    if !pending.join(UNDO).exists() {
        secret::write_private(&pending.join(UNDO), why.as_bytes())
            .map_err(|e| FileError::new(pending, e))?;
    }
    for p in before.placed.iter().rev() {
        let (to, keep) = (data_dir.join(p), old.join(p));
        if before.existed.contains(p) {
            // not set aside: never touched, or back already
            if is_there(&keep) {
                crate::nofollow::remove_any(&to).map_err(|e| FileError::new(&to, e))?;
                move_to(&keep, &to)?;
            }
        } else {
            // placed by the restore: what it put there goes, or the undo is not done
            crate::nofollow::remove_any(&to).map_err(|e| FileError::new(&to, e))?;
        }
    }
    for m in before.moved.iter().rev() {
        let (at, keep) = (data_dir.join(m), old.join(m));
        if is_there(&keep) {
            crate::nofollow::remove_any(&at).map_err(|e| FileError::new(&at, e))?;
            move_to(&keep, &at)?;
        }
    }
    set_failed(data_dir, pending, why)
}

/// The folder becomes `restore.failed`: its plan and the reason stay,
/// everything else (opened keys and secrets among it) goes.
fn set_failed(data_dir: &Path, pending: &Path, why: &str) -> Result<(), FileError> {
    // The state is the old one here; what is left of the folder is the broker's own
    // private directory (0700). A part that does not go (opened keys and secrets among
    // them) is named in the log, as in `apply_pending`, and never stops the start that
    // runs on the old state: the next restore removes `restore.failed` first.
    let left = |p: &Path, r: std::io::Result<()>| {
        if let Err(e) = r {
            tracing::error!("{} stays: {e}", p.display());
        }
    };
    for name in ["data", OLD, LINK_SECRETS, STORAGE_TREE, BEFORE] {
        let p = pending.join(name);
        left(&p, crate::nofollow::remove_any(&p));
    }
    secret::write_private(&pending.join(ERROR), why.as_bytes())
        .map_err(|e| FileError::new(pending, e))?;
    // moved with the folder when it stays; a folder that is not moved is undone again
    // at the next start, which is safe (every step may run again)
    let undo_mark = pending.join(UNDO);
    left(
        &undo_mark,
        std::fs::remove_file(&undo_mark).or_else(wyrm_core::files::gone_ok),
    );
    let failed = data_dir.join(FAILED);
    left(&failed, crate::nofollow::remove_any(&failed));
    std::fs::rename(pending, &failed).map_err(|e| FileError::new(&failed, e))
}

/// Put a restore staged in `data_dir/restore.pending` in place. Call it
/// before any store of `data_dir` opens, then [`commit_pending`] once the
/// stores opened, or [`undo_pending`] when they did not.
///
/// All or nothing (ADR 0048 §3.6): what the plan replaces or removes is
/// set aside in the folder, never deleted, until the commit. `Ok(Some)`:
/// the plan is in place. `Ok(None)`: nothing was staged, or the plan could
/// not be applied: then everything is as it was before, the folder is
/// `restore.failed` and [`take_failure`] says why, and the broker starts
/// with the state it had. `Err`: the state before could not be put back
/// either. A start that stopped halfway is taken up again by the next one.
pub fn apply_pending(data_dir: &Path) -> Result<Option<Applied>, PendingError> {
    // a staging that never finished; a restore that was committed. Both may hold
    // opened secrets; one that stays is named, and the next start tries again
    for left in [PENDING_TMP, DONE] {
        let p = data_dir.join(left);
        if let Err(e) = crate::nofollow::remove_any(&p) {
            tracing::error!("{} stays: {e}", p.display());
        }
    }
    let pending = data_dir.join(PENDING);
    if !pending.is_dir() {
        return Ok(None);
    }
    let started = pending.join(BEFORE).exists();
    let plan = match read_plan(&pending) {
        Ok(plan) => plan,
        // nothing was changed yet: the folder is set aside
        Err(e) if !started => {
            set_failed(data_dir, &pending, &e.to_string())?;
            return Ok(None);
        }
        Err(e) => return Err(PendingError::Begun(e)),
    };
    let before: Before = if started {
        let text = std::fs::read(pending.join(BEFORE))
            .map_err(|e| FileError::new(&pending.join(BEFORE), e))?;
        serde_json::from_slice(&text).map_err(PendingError::Before)?
    } else {
        let b = look_before(data_dir, &pending, &plan);
        let text = serde_json::to_vec(&b).map_err(PendingError::BeforeEncode)?;
        secret::write_private(&pending.join(BEFORE), &text)
            .map_err(|e| FileError::new(&pending, e))?;
        b
    };
    // an undo that a start stopped in goes on
    if pending.join(UNDO).exists() {
        let why = std::fs::read_to_string(pending.join(UNDO)).unwrap_or_default();
        undo(data_dir, &pending, &before, &why)?;
        return Ok(None);
    }
    match forward(data_dir, &pending, &plan, &before) {
        Ok(()) => {
            // raised only, so an undo has nothing to put back
            if let Err(e) = crate::release::raise_seen(data_dir, plan.update_seen) {
                tracing::error!("restore: {e}");
            }
            if let Err(e) = crate::release::raise_links_seen(data_dir, plan.links_seen) {
                tracing::error!("restore: {e}");
            }
            Ok(Some(Applied {
                by: plan.by,
                backup: plan.backup,
                sections: plan.sections,
            }))
        }
        Err(e) => {
            undo(data_dir, &pending, &before, &e.to_string())?;
            Ok(None)
        }
    }
}

/// The stores opened on what [`apply_pending`] put in place: the restore
/// is committed and what it replaced goes. The plan is removed last (the
/// folder is renamed first, then removed).
pub fn commit_pending(data_dir: &Path) {
    let pending = data_dir.join(PENDING);
    if !pending.is_dir() {
        return;
    }
    let done = data_dir.join(DONE);
    let remove_done = || {
        // what the restore replaced; the next start tries again (`apply_pending`)
        if let Err(e) = crate::nofollow::remove_any(&done) {
            tracing::error!("{} stays: {e}", done.display());
        }
    };
    remove_done();
    match std::fs::rename(&pending, &done) {
        Ok(()) => remove_done(),
        Err(e) => warn!("{}: {e}", pending.display()),
    }
}

/// The stores did not open on what [`apply_pending`] put in place (`why`):
/// everything goes back as it was before the restore, and the folder is
/// kept as `restore.failed`. The next start runs on the old state.
pub fn undo_pending(data_dir: &Path, why: &str) -> Result<(), PendingError> {
    let pending = data_dir.join(PENDING);
    if !pending.is_dir() {
        return Ok(());
    }
    let text = std::fs::read(pending.join(BEFORE))
        .map_err(|e| FileError::new(&pending.join(BEFORE), e))?;
    let before: Before = serde_json::from_slice(&text).map_err(PendingError::Before)?;
    Ok(undo(data_dir, &pending, &before, why)?)
}

/// A restore that was not applied and was not reported yet: reported once
/// (the caller audits it). The folder `restore.failed` stays for people.
pub fn take_failure(data_dir: &Path) -> Option<Failure> {
    let failed = data_dir.join(FAILED);
    if !failed.is_dir() || failed.join(REPORTED).exists() {
        return None;
    }
    let error = std::fs::read_to_string(failed.join(ERROR)).unwrap_or_default();
    let plan = read_plan(&failed).unwrap_or_default();
    // without the mark the failure is reported again at the next start
    if let Err(e) = std::fs::write(failed.join(REPORTED), b"") {
        tracing::warn!(dir = %failed.display(), "restore failure not marked as reported: {e}");
    }
    Some(Failure {
        by: plan.by,
        backup: plan.backup,
        sections: plan.sections,
        error,
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::{dir, put};
    use super::*;

    /// What is there, and a staged restore of the registry and the keys.
    fn staged(name: &str) -> (PathBuf, PathBuf) {
        let d = dir(name);
        // what is there: a store, a key, certificates of the old CA
        put(&d, "state/wal.1", b"old");
        put(&d, "state/snapshot", b"old");
        put(&d, "state.key", b"old key");
        put(&d, "pki/ca.pem", b"old ca");
        put(&d, "pki/broker.pem", b"old leaf");
        put(&d, "links/a/a.pem", b"old cert");
        put(&d, "links/a/a.key", b"old key");
        put(&d, "links/a/token", b"tok");
        put(&d, "links/a/data/framework.tree", b"old tree");
        put(&d, "history/days/x.redb", b"untouched");
        let p = d.join(PENDING);
        put(&p, "data/state/wal.1", b"new");
        put(&p, "data/state.key", b"new key");
        put(&p, "data/pki/ca.pem", b"new ca");
        put(&p, "data/links/a/data/framework.tree", b"new tree");
        put(&p, "data/links/b/data/framework.tree", b"tree of b");
        let plan = Plan {
            by: "user:eve".into(),
            backup: "plant 2026-11-13T10:00:00Z".into(),
            sections: vec![SectionName::Control, SectionName::Keys],
            remove: vec!["pki".into(), "operators".into()],
            strip_link_certs: true,
            dirs: vec!["state".into(), "links/a/data".into(), "links/b/data".into()],
            files: vec!["state.key".into(), "pki/ca.pem".into()],
            components: Vec::new(),
            update_seen: 0,
            links_seen: 0,
        };
        std::fs::write(p.join(PLAN), serde_json::to_vec(&plan).unwrap()).unwrap();
        (d, p)
    }

    /// Every file under `d` with its content, the restore folders left out.
    fn tree_of(d: &Path) -> BTreeMap<String, Vec<u8>> {
        fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let rel = e.path().strip_prefix(root).unwrap().to_owned();
                let top = rel
                    .components()
                    .next()
                    .unwrap()
                    .as_os_str()
                    .to_string_lossy();
                if top.starts_with("restore.") {
                    continue;
                }
                if e.path().is_dir() {
                    walk(root, &e.path(), out);
                } else {
                    out.insert(
                        rel.to_string_lossy().into_owned(),
                        std::fs::read(e.path()).unwrap(),
                    );
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(d, d, &mut out);
        out
    }

    #[test]
    fn a_pending_restore_is_applied_once_and_taken_up_again() {
        let (d, p) = staged("apply");
        // a staging that never finished is dropped
        put(&d, "restore.pending.tmp/data/state/wal.1", b"half");
        // a start that stopped after it set the old store aside and before
        // it moved the new one in
        let before = look_before(&d, &p, &read_plan(&p).unwrap());
        assert_eq!(
            before.moved,
            ["links/a/a.key", "links/a/a.pem", "pki"],
            "what is there of the removals"
        );
        assert_eq!(
            before.existed,
            ["state", "links/a/data", "state.key"],
            "pki/ca.pem goes with pki; links/b is new"
        );
        std::fs::write(p.join(BEFORE), serde_json::to_vec(&before).unwrap()).unwrap();
        move_to(&d.join("state"), &p.join("old/state")).unwrap();

        let applied = apply_pending(&d).unwrap().unwrap();
        assert_eq!(applied.by, "user:eve");
        assert_eq!(applied.sections, [SectionName::Control, SectionName::Keys]);
        let read = |rel: &str| std::fs::read(d.join(rel)).ok();
        assert_eq!(read("state/wal.1").as_deref(), Some(&b"new"[..]));
        assert_eq!(
            read("state/snapshot"),
            None,
            "the old snapshot went with its store"
        );
        assert_eq!(read("state.key").as_deref(), Some(&b"new key"[..]));
        assert_eq!(read("pki/ca.pem").as_deref(), Some(&b"new ca"[..]));
        assert_eq!(read("pki/broker.pem"), None, "a leaf of the old CA");
        assert_eq!(read("links/a/a.pem"), None, "a certificate of the old CA");
        assert_eq!(
            read("links/a/data/framework.tree").as_deref(),
            Some(&b"new tree"[..])
        );
        assert_eq!(read("links/a/token").as_deref(), Some(&b"tok"[..]));
        assert_eq!(
            read("history/days/x.redb").as_deref(),
            Some(&b"untouched"[..])
        );
        assert!(!d.join(PENDING_TMP).exists());
        // until the stores opened, what was replaced is kept; a start that
        // stopped before the commit applies again and changes nothing
        assert_eq!(std::fs::read(p.join("old/state/snapshot")).unwrap(), b"old");
        let now = tree_of(&d);
        assert!(apply_pending(&d).unwrap().is_some());
        assert_eq!(tree_of(&d), now);
        commit_pending(&d);
        assert!(!p.exists() && !d.join(DONE).exists());
        assert_eq!(tree_of(&d), now);
        assert_eq!(apply_pending(&d).unwrap(), None);
        assert_eq!(take_failure(&d), None);
    }

    /// Review of PR 72, item 6: a staged restore that cannot be applied, or
    /// whose stores do not open, never keeps the broker from starting. The
    /// state before it comes back whole, the folder is set aside with the
    /// reason, and the failure is reported once.
    #[test]
    fn a_restore_that_fails_leaves_the_state_before_it() {
        // 1. the stores do not open on what was put in place
        let (d, p) = staged("undo");
        let was = tree_of(&d);
        assert!(apply_pending(&d).unwrap().is_some());
        assert_ne!(tree_of(&d), was);
        undo_pending(&d, "registry: schema 99").unwrap();
        assert_eq!(tree_of(&d), was, "everything is as it was");
        assert!(!p.exists());
        let failed = d.join(FAILED);
        assert!(failed.join(PLAN).is_file());
        assert!(
            !failed.join("data").exists() && !failed.join(OLD).exists(),
            "no opened key stays in the folder"
        );
        // the next start runs on the old state and says what happened, once
        assert_eq!(apply_pending(&d).unwrap(), None);
        let f = take_failure(&d).unwrap();
        assert_eq!(
            (f.by.as_str(), f.error.as_str()),
            ("user:eve", "registry: schema 99")
        );
        assert_eq!(f.sections, [SectionName::Control, SectionName::Keys]);
        assert_eq!(take_failure(&d), None);

        // 2. a step of the plan fails in the middle (a staged store that is
        // not there to copy from): undone by the same start
        let (d, p) = staged("midway");
        let was = tree_of(&d);
        let mut plan = read_plan(&p).unwrap();
        plan.components = vec![("pkg".into(), "packages/pkg/1.0.0/app.wasm".into())];
        std::fs::write(p.join(PLAN), serde_json::to_vec(&plan).unwrap()).unwrap();
        assert_eq!(apply_pending(&d).unwrap(), None, "the broker starts");
        assert_eq!(tree_of(&d), was);
        let f = take_failure(&d).unwrap();
        assert!(f.error.contains("pkg.wasm"), "{}", f.error);

        // 3. an undo that a start stopped in goes on at the next start
        let (d, p) = staged("undo-again");
        let was = tree_of(&d);
        assert!(apply_pending(&d).unwrap().is_some());
        std::fs::write(p.join(UNDO), b"power").unwrap();
        // half undone: one store is back already
        crate::nofollow::remove_any(&d.join("state")).unwrap();
        move_to(&p.join("old/state"), &d.join("state")).unwrap();
        assert_eq!(apply_pending(&d).unwrap(), None);
        assert_eq!(tree_of(&d), was);
        assert_eq!(take_failure(&d).unwrap().error, "power");

        // 4. a plan that does not read: nothing was changed, the folder is
        // set aside and the broker starts
        let (d, p) = staged("bad-plan");
        let was = tree_of(&d);
        std::fs::write(p.join(PLAN), b"{ not json").unwrap();
        assert_eq!(apply_pending(&d).unwrap(), None);
        assert_eq!(tree_of(&d), was);
        assert!(!p.exists() && d.join(FAILED).is_dir());
        assert!(take_failure(&d).unwrap().error.contains(PLAN));
        // a plan that names a path outside the data directory
        let (d, p) = staged("bad-path");
        let was = tree_of(&d);
        let mut plan = read_plan(&p).unwrap();
        plan.dirs.push("../outside".into());
        std::fs::write(p.join(PLAN), serde_json::to_vec(&plan).unwrap()).unwrap();
        assert_eq!(apply_pending(&d).unwrap(), None);
        assert_eq!(tree_of(&d), was);

        // 5. link secrets that do not read
        let (d, p) = staged("bad-secrets");
        let was = tree_of(&d);
        std::fs::write(p.join(LINK_SECRETS), b"\xff\xff").unwrap();
        assert_eq!(apply_pending(&d).unwrap(), None);
        let mut now = tree_of(&d);
        // the secret key a first open of the store makes is no state
        now.remove("secrets.key");
        assert_eq!(now, was);
        assert!(take_failure(&d).unwrap().error.contains("link secrets"));
    }

    /// Review 2026-11-16: a plan's sections are typed. One written as text then reads the
    /// same; a section this build does not know refuses the plan before anything is
    /// touched (what it restores would be read wrong), and the broker starts as it was.
    #[test]
    fn a_plan_with_an_unknown_section_is_not_applied() {
        let mut v = serde_json::to_value(Plan {
            sections: vec![SectionName::Control, SectionName::Keys],
            ..Default::default()
        })
        .unwrap();
        assert_eq!(v["sections"], serde_json::json!(["control", "keys"]));
        v["sections"] = serde_json::json!(["control", "secrets"]);
        let d = dir("unknown-section");
        let p = d.join(PENDING);
        put(&p, "data/x", b"x");
        std::fs::write(p.join(PLAN), serde_json::to_vec(&v).unwrap()).unwrap();
        let e = read_plan(&p).unwrap_err();
        assert!(matches!(e, PlanError::Json(_)), "{e:?}");
        assert!(e.to_string().contains("backup section"));
        assert_eq!(apply_pending(&d).unwrap(), None);
        assert!(!p.exists() && d.join(FAILED).is_dir());
        assert!(!d.join("x").exists());
    }

    #[test]
    fn a_plan_cannot_reach_outside_the_data_dir() {
        for bad in ["../outside", "/etc/passwd", "state/../../x"] {
            for remove in [false, true] {
                let d = dir("escape");
                let p = d.join(PENDING);
                put(&p, "data/x", b"x");
                let plan = match remove {
                    false => Plan {
                        dirs: vec![bad.into()],
                        ..Default::default()
                    },
                    true => Plan {
                        remove: vec![bad.into()],
                        ..Default::default()
                    },
                };
                std::fs::write(p.join(PLAN), serde_json::to_vec(&plan).unwrap()).unwrap();
                // refused before anything is touched; the broker starts
                assert_eq!(apply_pending(&d).unwrap(), None, "{bad}");
                assert!(!p.exists() && d.join(FAILED).is_dir(), "{bad}");
                assert!(!d.join("x").exists(), "{bad}");
            }
        }
    }

    /// The start-up side keeps its outcomes: a plan that does not read before
    /// anything changed is set aside with its text; one that does not read
    /// after the restore began stops the start, and nothing is touched.
    #[test]
    fn a_pending_restore_fails_by_its_type() {
        let (d, p) = staged("pending-types");
        std::fs::write(p.join(PLAN), b"{ nope").unwrap();
        assert_eq!(apply_pending(&d).unwrap(), None);
        let f = take_failure(&d).unwrap();
        assert!(f.error.starts_with("plan.json: "), "{}", f.error);
        assert!(!p.exists() && d.join(FAILED).is_dir());

        let (d, p) = staged("pending-types-begun");
        assert!(apply_pending(&d).unwrap().is_some());
        let before = tree_of(&d);
        std::fs::write(p.join(PLAN), b"{ nope").unwrap();
        let e = apply_pending(&d).unwrap_err();
        assert!(
            matches!(e, PendingError::Begun(PlanError::Json(_))),
            "{e:?}"
        );
        assert!(e
            .to_string()
            .ends_with("; the restore had begun: see restore.pending"));
        assert_eq!(tree_of(&d), before, "nothing is touched");
        assert!(p.is_dir() && !d.join(FAILED).exists());

        let (d, p) = staged("pending-types-before");
        std::fs::write(p.join(BEFORE), b"{ nope").unwrap();
        assert!(matches!(apply_pending(&d), Err(PendingError::Before(_))));
        assert!(matches!(
            undo_pending(&d, "why"),
            Err(PendingError::Before(_))
        ));
        assert!(p.is_dir() && !d.join(FAILED).exists());
    }

    /// The link secrets of a backup: a broker-made one is never taken, and a
    /// secret of the wrong type is refused with its link and name.
    #[test]
    fn link_secrets_read_bytes_by_name() {
        let file = |secret: Value| {
            let m = BTreeMap::from([(
                "plc".to_owned(),
                Value::Map(BTreeMap::from([
                    ("password".to_owned(), secret),
                    (".token".to_owned(), Value::Bytes(vec![1])),
                ])),
            )]);
            wyrm_core::codec::to_vec(&Value::Map(m)).unwrap()
        };
        let got = parse_link_secrets(&file(Value::Bytes(vec![7]))).unwrap();
        let plc = &got["plc"];
        assert_eq!(plc.get("password").map(|b| b.to_vec()), Some(vec![7]));
        assert_eq!(plc.len(), usize::from(!broker_made_secret(".token")) + 1);
        let e = parse_link_secrets(&file(Value::from("x"))).unwrap_err();
        assert_eq!(e.to_string(), "link secrets: plc.password: expected bytes");
    }
}
