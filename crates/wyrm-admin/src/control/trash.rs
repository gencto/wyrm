//! The files of what is removed. They leave their place in the step that takes the entry out
//! of the registry, by a rename into `data_dir/.trash`, and are deleted there later: what is
//! installed again under the same name never meets them, and a deletion that is slow or fails
//! holds nothing up. A start deletes what the broker before it left.

use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

const TRASH: &str = ".trash";

/// What is to be deleted, out of its place already.
#[must_use = "it is deleted by `Control::empty` only"]
pub(super) struct Trash(Vec<PathBuf>);

impl Control {
    /// A name in the trash that nothing had: also not before a restart.
    fn trash_path(&self) -> std::io::Result<PathBuf> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        secret::private_dir(&self.cfg.data_dir, Path::new(TRASH))?;
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("{}-{}-{n}", now_us(), std::process::id());
        Ok(self.cfg.data_dir.join(TRASH).join(name))
    }

    /// Take `path` out of its place; `None`: nothing was there.
    fn set_aside(&self, path: &Path) -> std::io::Result<Option<PathBuf>> {
        if let Err(e) = std::fs::symlink_metadata(path) {
            return wyrm_core::files::gone_ok(e).map(|()| None);
        }
        let to = self.trash_path()?;
        std::fs::rename(path, &to).map(|()| Some(to))
    }

    /// Apply `op`, which removes an entry, and take its files `paths` out of their places
    /// before anything else changes the registry. Who installs the same name writes its files
    /// after it saw that the entry is gone, so after this. A path that cannot be moved (a
    /// mount of its own) is deleted where it is.
    pub(super) fn apply_and_set_aside(
        &self,
        op: Op,
        paths: impl IntoIterator<Item = PathBuf>,
    ) -> Result<Trash, StateError> {
        let mut out = Vec::new();
        self.apply_then(op, || {
            for path in paths {
                match self.set_aside(&path) {
                    Ok(at) => out.extend(at),
                    Err(e) => {
                        warn!("{}: not moved to the trash: {e}", path.display());
                        out.push(path);
                    }
                }
            }
        })?;
        Ok(Trash(out))
    }

    /// Delete `trash`, on a thread of its own that nobody waits for, the end of the broker
    /// neither. What stays is logged and audited as `op` on `key`.
    pub(super) fn empty(self: &Arc<Self>, trash: Trash, sub: &str, op: AuditOp, key: &str) {
        let (ctl, sub, key) = (self.clone(), sub.to_owned(), key.to_owned());
        detached(trash, move |path| ctl.remove_left(&sub, op, &key, path));
    }

    /// Before the first file of the new link `id` is written: what an earlier link of that id
    /// left (the broker ended while it was removed) is not the new one's. The caller has the
    /// id ([`Control::new_link`]). A link that is in the registry keeps its files.
    pub(super) fn clear_link_dir(self: &Arc<Self>, id: &str, sub: &str) -> Result<(), LinkError> {
        let dir = self.link_dir(id)?;
        let store = self.store.lock().unwrap_or_else(|p| p.into_inner());
        if store.state().links.contains_key(id) {
            return Err(LinkError::invalid_parameter(format!("link {id} exists")));
        }
        let left = self.set_aside(&dir);
        drop(store);
        let left = left.map_err(|e| {
            LinkError::internal(format!(
                "links/{id} has the files of an earlier link, and they are not removed: {e}"
            ))
        })?;
        if let Some(at) = left {
            warn!(link = %id, "the files of an earlier link of this id are removed");
            self.empty(Trash(vec![at]), sub, AuditOp::Remove, id);
        }
        Ok(())
    }

    /// At a start: delete what is in the trash now.
    pub(super) fn sweep_trash(&self) {
        let all = std::fs::read_dir(self.cfg.data_dir.join(TRASH));
        let left = all.into_iter().flatten().flatten().map(|e| e.path());
        detached(Trash(left.collect()), |path| {
            if let Err(e) = crate::nofollow::remove_any(path) {
                warn!("{} stays: {e}", path.display());
            }
        });
    }
}

fn detached(trash: Trash, delete: impl Fn(&Path) + Send + 'static) {
    if trash.0.is_empty() {
        return;
    }
    let thread = std::thread::Builder::new().name("trash".into());
    let work = move || trash.0.iter().for_each(|p| delete(p));
    if let Err(e) = thread.spawn(work) {
        warn!("no thread to empty the trash, the next start does it: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::control_tweaked;
    use super::*;

    fn put(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"x").unwrap();
    }

    fn in_trash(ctl: &Control) -> usize {
        std::fs::read_dir(ctl.cfg.data_dir.join(TRASH)).map_or(0, |d| d.count())
    }

    fn until_empty(ctl: &Control) {
        let until = std::time::Instant::now() + Duration::from_secs(10);
        while in_trash(ctl) > 0 {
            assert!(std::time::Instant::now() < until, "the trash stays");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn package(name: &str) -> PackageDef {
        let zip = packages::testkit::zip_of(&[
            (
                packages::MANIFEST,
                serde_json::json!({
                    "name": name, "version": "1.0.0", "kind": "process",
                    "wyrm_link": wyrm_link_sdk::LINK_PROTOCOL,
                    "entries": { packages::platform(): "bin/run" },
                })
                .to_string()
                .as_bytes(),
                0o644,
            ),
            ("bin/run", b"x", 0o755),
        ])
        .unwrap();
        let tmp = std::env::temp_dir().join(format!("wyrm-trash-{}", std::process::id()));
        packages::unpack(&zip, &tmp, "zip", 1).unwrap().def.clone()
    }

    /// The files are out of their place when the entry is, before any of them is deleted: a
    /// new one of the same name keeps its own.
    #[test]
    fn a_new_entry_keeps_its_files() {
        let ctl = control_tweaked("trash-again", |_| {});
        let dir = ctl.packages_root().join("p");
        ctl.apply(Op::PutPackage(package("p"))).unwrap();
        put(&dir.join("1.0.0/old"));
        let absent = ctl.component_store().join("p.wasm");
        let trash = ctl
            .apply_and_set_aside(Op::RemovePackage("p".into()), [dir.clone(), absent])
            .unwrap();
        assert!(!dir.exists());
        assert_eq!((trash.0.len(), in_trash(&ctl)), (1, 1));
        // installed again before the deletion ran
        put(&dir.join("1.0.0/new"));
        ctl.empty(trash, "user:a", AuditOp::PackageRemove, "p");
        until_empty(&ctl);
        assert!(dir.join("1.0.0/new").exists() && !dir.join("1.0.0/old").exists());
    }

    /// A removal that the registry refuses leaves the files.
    #[test]
    fn a_refused_removal_moves_nothing() {
        let ctl = control_tweaked("trash-refused", |_| {});
        let dir = ctl.packages_root().join("p");
        put(&dir.join("f"));
        let gone = ctl.apply_and_set_aside(Op::RemovePackage("p".into()), [dir.clone()]);
        assert!(gone.is_err() && dir.join("f").exists());
    }

    /// The broker ended between the two: the next start and the next link of the id clean up.
    #[test]
    fn what_a_broker_left_goes() {
        let ctl = control_tweaked("trash-left", |_| {});
        put(&ctl.cfg.data_dir.join(TRASH).join("1-1-1/links/token"));
        ctl.sweep_trash();
        until_empty(&ctl);
        let token = ctl.link_dir("l").unwrap().join("token");
        put(&token);
        ctl.clear_link_dir("l", "user:a").unwrap();
        assert!(!token.exists());
        until_empty(&ctl);
        ctl.clear_link_dir("l", "user:a").unwrap();
    }
}
