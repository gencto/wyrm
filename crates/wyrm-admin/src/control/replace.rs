//! What an update by a person (`updates.rs`) and one from a file (`providers.rs`) do to replace a
//! version of a package (ADR 0087 §4).

use super::backups::FileError;
use super::updates::{LinkBefore, UpdateError};
use super::*;
use crate::registry::{PreviousDef, UpdateReport};

/// The restore points an update took: as its result shows them, and by
/// link (`PreviousDef::points`).
#[derive(Default)]
pub(super) struct TakenPoints {
    pub(super) shown: Vec<String>,
    pub(super) ids: Vec<(String, String)>,
}

/// Whether the directory of the new version `def` under `root` is there
/// already, as the kept version of `old` (the same bytes: reused). One that
/// is the kept version with other bytes refuses the update; one that is
/// neither is what an install that ended before its registry record left
/// behind, and is removed here.
pub(super) fn clear_or_reuse_version_dir(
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

/// The registry's record of the new version `def` of `old` once the
/// update of `report` started: `old` is kept until `keep_until`, with the
/// restore points of its links (`points`).
pub(super) fn updated_def(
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

/// The new version `def` is the installed one: its component published (a
/// WASM package), then its record `new` in the registry.
pub(super) fn register_version(
    ctl: &Control,
    def: &PackageDef,
    new: &PackageDef,
) -> Result<(), UpdateError> {
    if def.kind == PackageKind::Wasm {
        ctl.publish_component(def)?;
    }
    ctl.apply(Op::PutPackage(new.clone()))
        .map_err(UpdateError::Registry)
}

/// What makes way for a newer version of a package ([`Control::make_way`]).
pub(super) struct Way {
    pub(super) previous: PreviousDef,
    /// The links whose processes ran.
    pub(super) ran: Vec<LinkDef>,
    /// Links in the broker stopped for the copies: the next router starts them.
    pub(super) stopped_here: bool,
}

impl Admin {
    /// The restore point of each of `links` (with the keys it had,
    /// `before`) for the update of package `name` from version `old`, taken
    /// one by one until one fails: the points taken, and that failure.
    pub(super) async fn take_points(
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
}

impl Control {
    /// `new` was not registered: the component of the version `before` is the published one
    /// again, as an update by a person leaves it, and the files of `new` go.
    pub(super) fn keep_version(&self, before: Option<&PackageDef>, new: &PackageDef) {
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
    pub(super) fn register(&self, def: &PackageDef) -> Result<(), InstallError> {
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
    pub(super) fn make_way(&self, old: &PackageDef, reads: &[u32]) -> Result<Way, InstallError> {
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
}
