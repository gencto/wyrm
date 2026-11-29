//! The control plane put back from the pre-update backup when an update
//! moved a store's SCHEMA.

use super::*;

/// The control-plane WAL stores: name in `schemas`, directory in a backup's
/// `control` section, directory under `data_dir`.
pub const CONTROL_STORES: [(&str, &str, &str); 4] = [
    ("registry", "state", "state"),
    ("flows", "flows", "flows/state"),
    ("users", "users", "gateway/users"),
    ("audit", "audit", "audit"),
];

/// The control-plane stores (names of `schemas`) that exist in `data_dir`.
pub fn stores_of(data_dir: &Path) -> Vec<String> {
    CONTROL_STORES
        .iter()
        .filter(|(_, _, dir)| data_dir.join(dir).is_dir())
        .map(|(name, _, _)| (*name).to_owned())
        .collect()
}

/// Put the control plane of before an update back, with the broker
/// stopped: the WALs of `stores` (names of `schemas`) from the `control`
/// section of the pre-update backup at `backup`. A store of `existed` is
/// replaced by the backup's; one that did not exist before the update is
/// moved aside and left out, as it was.
///
/// The backup is one this broker sealed (`how: broker`): its manifest is
/// checked with the key of `secrets.key` before a file is read, and every
/// file against the manifest's size and SHA-256. Everything is read into
/// `data_dir/update.restore` first; an error up to there changes nothing.
/// Then each store's directory is moved into `data_dir/update.aside` and
/// replaced; if a move fails, the ones made are undone.
pub fn restore_control(
    data_dir: &Path,
    backup: &Path,
    stores: &[String],
    existed: &[String],
) -> Result<(), RestoreError> {
    use crate::backup as format;
    let mut r =
        format::Reader::open(backup, 8 << 30).map_err(|e| RestoreError::Backup(e.to_string()))?;
    if r.manifest().kind != format::Kind::Broker {
        return Err(RestoreError::NotBroker);
    }
    if r.manifest().sealed.how != crate::backup::How::Broker {
        return Err(RestoreError::NotSealedForBroker);
    }
    let key_path = data_dir.join("secrets.key");
    let key_text = std::fs::read_to_string(&key_path).map_err(RestoreError::SecretsKey)?;
    // the cause of a key that is not hex quotes a character of the key: it
    // is not kept
    let Ok(key_bytes) = hex::decode(key_text.trim()) else {
        return Err(RestoreError::SecretsKeyNotHex);
    };
    let secrets_key = zeroize::Zeroizing::new(key_bytes);
    // the manifest is authentic: every path, size and digest in it
    r.manifest()
        .key(None, Some(&secrets_key))
        .map_err(|e| RestoreError::Manifest(e.to_string()))?;
    let listed: Vec<String> = r
        .manifest()
        .section(crate::backup::SectionName::Control)
        .ok_or(RestoreError::NoControl)?
        .files
        .iter()
        .map(|f| f.path.clone())
        .collect();
    let stage = data_dir.join("update.restore");
    if stage.symlink_metadata().is_ok() {
        std::fs::remove_dir_all(&stage).map_err(|e| io(&stage, e))?;
    }
    new_dir(&stage, 0o700).map_err(|e| io(&stage, e))?;
    // (name in the backup, directory under data_dir, has files to put back)
    let mut swaps: Vec<(&str, &str, bool)> = Vec::new();
    for store in stores {
        let (_, name, dir) = CONTROL_STORES
            .iter()
            .find(|(schema, _, _)| schema == store)
            .ok_or_else(|| RestoreError::UnknownStore(store.clone()))?;
        if !existed.contains(store) {
            swaps.push((name, dir, false));
            continue;
        }
        let prefix = format!("control/{name}/");
        let mut n = 0;
        for path in listed.iter().filter(|p| p.starts_with(&prefix)) {
            let file = &path[prefix.len()..];
            if !plain_name(file, 128) {
                return Err(RestoreError::NotWalFile(path.clone()));
            }
            r.extract(path, &stage.join(name).join(file), None)
                .map_err(|e| RestoreError::Backup(e.to_string()))?;
            n += 1;
        }
        if n == 0 {
            return Err(RestoreError::StoreMissing(store.clone()));
        }
        swaps.push((name, dir, true));
    }
    let aside = data_dir.join("update.aside");
    if aside.symlink_metadata().is_ok() {
        std::fs::remove_dir_all(&aside).map_err(|e| io(&aside, e))?;
    }
    new_dir(&aside, 0o700).map_err(|e| io(&aside, e))?;
    // (live directory, where it was moved to, the restored one is in place)
    let mut done: Vec<(PathBuf, Option<PathBuf>, bool)> = Vec::new();
    let swapped = (|| {
        for (name, dir, restore) in &swaps {
            let live = data_dir.join(dir);
            let mut moved_to = None;
            if live.symlink_metadata().is_ok() {
                let to = aside.join(name);
                std::fs::rename(&live, &to).map_err(|e| io(&live, e))?;
                moved_to = Some(to);
            }
            done.push((live.clone(), moved_to, false));
            if *restore {
                if let Some(parent) = live.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| io(parent, e))?;
                }
                std::fs::rename(stage.join(name), &live).map_err(|e| io(&live, e))?;
                if let Some(last) = done.last_mut() {
                    last.2 = true;
                }
            }
            if let Some(parent) = live.parent() {
                sync_dir(parent)?;
            }
        }
        Ok::<(), FileError>(())
    })();
    if let Err(e) = swapped {
        // back to what was there: the caller starts a version on it
        for (live, moved_to, placed) in done.into_iter().rev() {
            if placed {
                // the new one, out of the way of the old one that goes back
                if let Err(r) = std::fs::remove_dir_all(&live).or_else(wyrm_core::files::gone_ok) {
                    tracing::error!("{} stays: {r}", live.display());
                }
            }
            if let Some(from) = moved_to {
                if let Err(e) = std::fs::rename(&from, &live) {
                    tracing::error!(
                        from = %from.display(),
                        to = %live.display(),
                        "restore: not put back: {e}"
                    );
                }
            }
        }
        wyrm_core::files::discard_dir(&stage);
        return Err(e.into());
    }
    wyrm_core::files::discard_dir(&stage);
    Ok(())
}
