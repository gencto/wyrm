//! Files of the install layout (`<prefix>/versions/<v>`, `current`,
//! `bin/wyrmd-guard`): durable writes, kept releases, verified binaries.

use super::*;

pub(super) fn io(path: &Path, source: std::io::Error) -> FileError {
    FileError {
        path: path.to_owned(),
        source,
    }
}

/// SHA-256 (hex) and length of a file.
pub fn sha256_file(path: &Path) -> Result<(String, u64), FileError> {
    let f = std::fs::File::open(path).map_err(|e| io(path, e))?;
    let (sum, total) = wyrm_core::hex::sha256_reader(f).map_err(|e| io(path, e))?;
    Ok((wyrm_core::hex::encode(sum), total))
}

/// Make the entries of `dir` durable: a rename is not on disk before its directory is.
/// A directory handle syncs on unix; elsewhere it is not needed.
pub(super) fn sync_dir(dir: &Path) -> Result<(), FileError> {
    #[cfg(unix)]
    std::fs::File::open(dir)
        .and_then(|d| d.sync_all())
        .map_err(|e| io(dir, e))?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

/// A new file with exactly `mode`. The mode of `open` is cut by the umask, and the documented
/// unit has `UMask=0077`: a guard that root writes must still be one the broker's user can run.
pub(super) fn new_file(path: &Path, mode: u32) -> std::io::Result<std::fs::File> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, mode);
    let f = o.open(path)?;
    set_mode(&f, mode)?;
    Ok(f)
}

/// Give an open file exactly `mode`, whatever the umask is.
fn set_mode(f: &std::fs::File, mode: u32) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // asked first: who may not change it does not have to when it is right
        if f.metadata()?.permissions().mode() & 0o7777 != mode {
            f.set_permissions(std::fs::Permissions::from_mode(mode))?;
        }
    }
    #[cfg(not(unix))]
    let _ = (f, mode);
    Ok(())
}

pub(super) fn new_dir(path: &Path, mode: u32) -> std::io::Result<()> {
    let mut b = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, mode);
    #[cfg(not(unix))]
    let _ = mode;
    b.create(path)
}

/// Keep the signed release document and its signature in the version's
/// directory: what [`Layout::verify`] checks the binary against before
/// every start.
pub fn keep_release(
    versions: &Path,
    version: &str,
    document: &[u8],
    signature: &str,
) -> Result<(), LayoutError> {
    check_version(version)?;
    let dir = versions.join(version);
    for (name, bytes) in [
        (RELEASE_DOC, document),
        (RELEASE_SIG, signature.trim().as_bytes()),
    ] {
        let path = dir.join(name);
        if path.symlink_metadata().is_ok() {
            std::fs::remove_file(&path).map_err(|e| io(&path, e))?;
        }
        let mut f = new_file(&path, 0o644).map_err(|e| io(&path, e))?;
        f.write_all(bytes).map_err(|e| io(&path, e))?;
        f.sync_all().map_err(|e| io(&path, e))?;
    }
    sync_dir(&dir)?;
    Ok(())
}

/// A small file that is a file (no link), read whole. What is judged is what is read:
/// the open handle, never the path again, and at most `max` bytes of it.
pub(super) fn read_plain_file(path: &Path, max: u64) -> Result<Vec<u8>, PlainFileError> {
    let not_plain = || PlainFileError::NotPlain {
        path: path.to_owned(),
        max,
    };
    // a link is told as one: opened, it is an error of the system
    let m = path.symlink_metadata().map_err(|e| io(path, e))?;
    if !m.file_type().is_file() {
        return Err(not_plain());
    }
    let f = wyrm_secret::nofollow::open_nofollow(path, false).map_err(|e| io(path, e))?;
    let m = f.metadata().map_err(|e| io(path, e))?;
    if !m.is_file() || m.len() > max {
        return Err(not_plain());
    }
    let mut bytes = Vec::new();
    f.take(max.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|e| io(path, e))?;
    if bytes.len() as u64 > max {
        return Err(not_plain());
    }
    Ok(bytes)
}

/// The install layout of a broker that updates itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub prefix: PathBuf,
}

pub(super) const LAYOUT_HELP: &str = "docs/operations.md §2 \"A broker that updates itself\"";

impl Layout {
    pub fn versions(&self) -> PathBuf {
        self.prefix.join("versions")
    }

    pub fn current(&self) -> PathBuf {
        self.prefix.join("current")
    }

    pub fn guard(&self) -> PathBuf {
        self.prefix.join("bin").join(GUARD)
    }

    pub fn bin_of(&self, version: &str) -> PathBuf {
        self.versions().join(version).join(BIN)
    }

    /// `<prefix>/bin/trusted.json`.
    pub fn trusted(&self) -> PathBuf {
        self.prefix.join("bin").join(TRUSTED)
    }

    /// The versions put there by hand, each with the SHA-256 of its binary.
    /// No file is an empty list. A file that is there and cannot be read
    /// as that list is an error: read as empty, the next [`Self::trust`]
    /// would write it again without the versions it named.
    pub(super) fn trusted_list(&self) -> Result<BTreeMap<String, String>, TrustedError> {
        let path = self.trusted();
        match path.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
            // anything else is said by the read below
            Err(_) | Ok(_) => {}
        }
        let bytes = read_plain_file(&path, 1 << 20)?;
        serde_json::from_slice(&bytes).map_err(|source| TrustedError::Json { path, source })
    }

    /// Is `sha256` the binary of `version` as this host may run it? Either
    /// the version was put there by hand (`bin/trusted.json` names it with
    /// this hash), or its directory holds a release document that one of
    /// `keys` signed and that names this hash for this host's target. The
    /// document's own version must be the directory's: a signed release is
    /// good for its own version only.
    pub fn verify_hash(
        &self,
        version: &str,
        sha256: &str,
        keys: &[VerifyingKey],
    ) -> Result<(), LayoutError> {
        check_version(version)?;
        // a list that cannot be read trusts nothing, and that is said: in
        // the log here, and in the refusal when no signed release names the
        // binary either
        let unread = match self.trusted_list() {
            Ok(list) if list.get(version).map(String::as_str) == Some(sha256) => return Ok(()),
            Ok(_) => None,
            Err(e) => {
                tracing::error!(
                    "{e}: no version put there by hand is trusted (docs/operations.md §2)"
                );
                Some(e)
            }
        };
        let dir = self.versions().join(version);
        let found = (|| -> Result<(), Unverified> {
            let doc = read_plain_file(&dir.join(RELEASE_DOC), MAX_RELEASE as u64)?;
            let sig = read_plain_file(&dir.join(RELEASE_SIG), 4096)?;
            let sig =
                String::from_utf8(sig).map_err(|e| Unverified::SignatureNotText(e.utf8_error()))?;
            let release = read_release(&doc, &sig, keys)?;
            if release.version != version {
                return Err(Unverified::OtherVersion(release.version));
            }
            let asset = release.asset_for(&target()).ok_or(Unverified::NoBuild)?;
            if asset.bin_sha256 != sha256 {
                return Err(Unverified::BinaryMismatch);
            }
            Ok(())
        })();
        found.map_err(|why| LayoutError::NotVerified {
            version: version.to_owned(),
            dir,
            why: Box::new(match unread {
                Some(trusted) => Unverified::TrustedNotRead {
                    trusted,
                    release: Box::new(why),
                },
                None => why,
            }),
        })
    }

    /// [`Self::verify_hash`] of the binary of `version` as it is on disk (a
    /// plain file, no link).
    pub fn verify(&self, version: &str, keys: &[VerifyingKey]) -> Result<(), LayoutError> {
        check_version(version)?;
        let bin = self.bin_of(version);
        let plain = bin
            .symlink_metadata()
            .is_ok_and(|m| m.file_type().is_file());
        if !plain {
            return Err(LayoutError::BinaryNotPlain(bin));
        }
        let (sha, _) = sha256_file(&bin)?;
        self.verify_hash(version, &sha, keys)
    }

    /// Name `version` with the hash of its binary in `bin/trusted.json`: a
    /// version put there by hand has no signed release.
    pub(super) fn trust(&self, version: &str, sha256: &str) -> Result<(), LayoutError> {
        // a list that cannot be read is not written over: it may name
        // other versions
        let mut list = self.trusted_list().map_err(LayoutError::TrustedNotRead)?;
        list.insert(version.to_owned(), sha256.to_owned());
        let path = self.trusted();
        let dir = path.parent().unwrap_or(&self.prefix).to_owned();
        std::fs::create_dir_all(&dir).map_err(|e| io(&dir, e))?;
        let tmp = dir.join(format!(".{TRUSTED}.new"));
        if tmp.symlink_metadata().is_ok() {
            std::fs::remove_file(&tmp).map_err(|e| io(&tmp, e))?;
        }
        let bytes = serde_json::to_vec_pretty(&list).map_err(LayoutError::Encode)?;
        let mut f = new_file(&tmp, 0o644).map_err(|e| io(&tmp, e))?;
        f.write_all(&bytes).map_err(|e| io(&tmp, e))?;
        f.sync_all().map_err(|e| io(&tmp, e))?;
        std::fs::rename(&tmp, &path).map_err(|e| io(&path, e))?;
        Ok(())
    }

    /// For a guard that runs as root (`ExecStartPre=+… guard-refresh`, the
    /// hardened unit): make the guard the binary of the version that is
    /// current, when that version is verified. The binary is read once,
    /// through no link, and what was hashed is what is written. Returns
    /// whether the guard was replaced.
    pub fn refresh_guard_verified(&self, keys: &[VerifyingKey]) -> Result<bool, LayoutError> {
        let version = self
            .current_version()
            .ok_or_else(|| LayoutError::CurrentNotVersion(self.current()))?;
        let bytes = read_plain_file(&self.bin_of(&version), MAX_BINARY)?;
        let sha = wyrm_core::hex::sha256_hex(&bytes);
        self.verify_hash(&version, &sha, keys)?;
        let guard = self.guard();
        // The guard as it is: one handle, through no link, for the hash and for the mode. Root
        // must not give a mode to what a link in this directory points at.
        if let Ok(f) = wyrm_secret::nofollow::open_nofollow(&guard, false) {
            let same = f.metadata().is_ok_and(|m| m.is_file())
                && wyrm_core::hex::sha256_reader(&f)
                    .is_ok_and(|(sum, _)| wyrm_core::hex::encode(sum) == sha);
            if same {
                // wyrmd up to 0.4.3 wrote it 0700 under the unit's umask
                set_mode(&f, 0o755).map_err(|e| io(&guard, e))?;
                return Ok(false);
            }
        }
        let dir = guard.parent().unwrap_or(&self.prefix).to_owned();
        let tmp = dir.join(format!(".{GUARD}.new"));
        if tmp.symlink_metadata().is_ok() {
            std::fs::remove_file(&tmp).map_err(|e| io(&tmp, e))?;
        }
        let mut out = new_file(&tmp, 0o755).map_err(|e| io(&tmp, e))?;
        out.write_all(&bytes).map_err(|e| io(&tmp, e))?;
        out.sync_all().map_err(|e| io(&tmp, e))?;
        drop(out);
        std::fs::rename(&tmp, &guard).map_err(|e| io(&guard, e))?;
        sync_dir(&dir)?;
        Ok(true)
    }

    /// The version `current` points at.
    pub fn current_version(&self) -> Option<String> {
        let t = std::fs::read_link(self.current()).ok()?;
        let mut parts = t.components();
        match (parts.next(), parts.next(), parts.next()) {
            (
                Some(std::path::Component::Normal(a)),
                Some(std::path::Component::Normal(v)),
                None,
            ) if a == "versions" => v.to_str().map(str::to_owned),
            _ => None,
        }
    }

    /// The layout a running broker sits in: `exe` (its own binary) must be
    /// `<prefix>/versions/<version>/wyrmd`, `<prefix>/current` the link to
    /// that version and `<prefix>/bin/wyrmd-guard` a file. `Err` says what
    /// is missing.
    pub fn of_broker(exe: &Path, version: &str) -> Result<Self, LayoutError> {
        if !cfg!(unix) {
            return Err(LayoutError::Unsupported);
        }
        let exe = exe.canonicalize().map_err(|e| io(exe, e))?;
        let wrong = || LayoutError::NotInLayout {
            exe: exe.clone(),
            version: version.to_owned(),
        };
        if exe.file_name().and_then(|n| n.to_str()) != Some(BIN) {
            return Err(wrong());
        }
        let vdir = exe.parent().ok_or_else(wrong)?;
        if vdir.file_name().and_then(|n| n.to_str()) != Some(version) {
            return Err(wrong());
        }
        let versions = vdir.parent().ok_or_else(wrong)?;
        if versions.file_name().and_then(|n| n.to_str()) != Some("versions") {
            return Err(wrong());
        }
        let l = Self {
            prefix: versions.parent().ok_or_else(wrong)?.to_owned(),
        };
        let is_link = l
            .current()
            .symlink_metadata()
            .is_ok_and(|m| m.file_type().is_symlink());
        if !is_link || l.current_version().as_deref() != Some(version) {
            return Err(LayoutError::CurrentNotLink {
                current: l.current(),
                version: version.to_owned(),
            });
        }
        let guard_ok = l
            .guard()
            .symlink_metadata()
            .is_ok_and(|m| m.file_type().is_file());
        if !guard_ok {
            return Err(LayoutError::NoGuard(l.guard()));
        }
        Ok(l)
    }

    /// The layout of a guard: `exe` is `<prefix>/bin/wyrmd-guard`.
    pub fn of_guard(exe: &Path) -> Result<Self, LayoutError> {
        let exe = exe.canonicalize().map_err(|e| io(exe, e))?;
        let bin = exe
            .parent()
            .filter(|_| exe.file_name().and_then(|n| n.to_str()) == Some(GUARD));
        match bin {
            Some(b) if b.file_name().and_then(|n| n.to_str()) == Some("bin") => Ok(Self {
                prefix: b
                    .parent()
                    .ok_or_else(|| LayoutError::NoPrefix(exe.clone()))?
                    .to_owned(),
            }),
            _ => Err(LayoutError::NotGuard(exe)),
        }
    }

    /// Point `current` at `versions/<version>`: a new symbolic link beside
    /// it, renamed over it. A reader sees the old target or the new one.
    pub fn switch(&self, version: &str) -> Result<(), LayoutError> {
        check_version(version)?;
        if !self.bin_of(version).is_file() {
            return Err(LayoutError::NoSuchVersion(self.bin_of(version)));
        }
        #[cfg(unix)]
        {
            let tmp = self.prefix.join(".current.new");
            if tmp.symlink_metadata().is_ok() {
                std::fs::remove_file(&tmp).map_err(|e| io(&tmp, e))?;
            }
            let target = Path::new("versions").join(version);
            std::os::unix::fs::symlink(&target, &tmp).map_err(|e| io(&tmp, e))?;
            let cur = self.current();
            std::fs::rename(&tmp, &cur).map_err(|e| io(&cur, e))?;
            sync_dir(&self.prefix)?;
            Ok(())
        }
        #[cfg(not(unix))]
        Err(LayoutError::Unsupported)
    }

    /// Make `bin/wyrmd-guard` a copy of `from`: written new beside it, then
    /// renamed over it.
    pub fn refresh_guard(&self, from: &Path) -> Result<(), LayoutError> {
        let guard = self.guard();
        let dir = guard.parent().unwrap_or(&self.prefix).to_owned();
        std::fs::create_dir_all(&dir).map_err(|e| io(&dir, e))?;
        let tmp = dir.join(format!(".{GUARD}.new"));
        if tmp.symlink_metadata().is_ok() {
            std::fs::remove_file(&tmp).map_err(|e| io(&tmp, e))?;
        }
        let mut src = std::fs::File::open(from).map_err(|e| io(from, e))?;
        let mut out = new_file(&tmp, 0o755).map_err(|e| io(&tmp, e))?;
        std::io::copy(&mut src, &mut out).map_err(|e| io(&tmp, e))?;
        out.sync_all().map_err(|e| io(&tmp, e))?;
        drop(out);
        std::fs::rename(&tmp, &guard).map_err(|e| io(&guard, e))?;
        sync_dir(&dir)?;
        Ok(())
    }

    /// Is the guard the same file as `bin`?
    pub fn guard_is(&self, bin: &Path) -> bool {
        match (sha256_file(&self.guard()), sha256_file(bin)) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        }
    }

    /// Make the layout in `prefix` from the binary `exe` of `version`
    /// (`wyrmd install-layout`): the version directory, `current`, the
    /// guard. An existing version directory of that name must hold the same
    /// binary. `apps`: the packages of the broker's own apps this binary needs beside it
    /// (`<app>.zip`, ADR 0083); they go with it, and without one nothing is installed.
    pub fn install(
        prefix: &Path,
        exe: &Path,
        version: &str,
        apps: &[&str],
    ) -> Result<Self, LayoutError> {
        check_version(version)?;
        if !cfg!(unix) {
            return Err(LayoutError::InstallUnsupported);
        }
        std::fs::create_dir_all(prefix).map_err(|e| io(prefix, e))?;
        let l = Self {
            prefix: prefix.canonicalize().map_err(|e| io(prefix, e))?,
        };
        let vdir = l.versions().join(version);
        let bin = vdir.join(BIN);
        // a list that cannot be read refuses the install before anything is copied
        l.trusted_list().map_err(LayoutError::TrustedNotRead)?;
        let packages: Vec<(PathBuf, PathBuf)> = apps
            .iter()
            .map(|a| format!("{a}.zip"))
            .map(|f| (exe.with_file_name(&f), vdir.join(&f)))
            .collect();
        let absent: Vec<String> = packages
            .iter()
            .filter(|(from, to)| !from.is_file() && !to.is_file())
            .map(|(from, _)| from.display().to_string())
            .collect();
        if !absent.is_empty() {
            return Err(LayoutError::AppPackages(absent));
        }
        if bin.is_file() {
            if sha256_file(&bin)? != sha256_file(exe)? {
                return Err(LayoutError::OtherBinary {
                    path: bin,
                    version: version.to_owned(),
                });
            }
        } else {
            std::fs::create_dir_all(&vdir).map_err(|e| io(&vdir, e))?;
            copy_whole(exe, &bin, 0o755)?;
        }
        for (from, to) in packages.iter().filter(|(from, _)| from.is_file()) {
            // one that differs is what an install that was cut off left
            if !to.is_file() || sha256_file(to)? != sha256_file(from)? {
                copy_whole(from, to, 0o644)?;
            }
        }
        // put there by hand: trusted by its hash, it has no signed release
        l.trust(version, &sha256_file(&bin)?.0)?;
        l.switch(version)?;
        l.refresh_guard(&bin)?;
        Ok(l)
    }

    /// Remove every version directory but `keep`, and what an unpack left
    /// half done. Returns the versions removed.
    pub fn prune(&self, keep: &[&str]) -> Vec<String> {
        let mut gone = Vec::new();
        for e in std::fs::read_dir(self.versions())
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = e.file_name().to_string_lossy().into_owned();
            let part = name.starts_with('.') && name.ends_with(".part");
            if part || (check_version(&name).is_ok() && !keep.contains(&name.as_str())) {
                let p = e.path();
                match wyrm_secret::nofollow::remove_any(&p) {
                    Ok(()) if !part => gone.push(name),
                    Ok(()) => {}
                    Err(e) => tracing::warn!("{} stays: {e}", p.display()),
                }
            }
        }
        gone
    }
}

/// `from` copied to `to`, whole or not at all: written beside it as `<to>.part`, then renamed.
fn copy_whole(from: &Path, to: &Path, mode: u32) -> Result<(), LayoutError> {
    let mut part = to.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    wyrm_secret::nofollow::remove_any(&part).map_err(|e| io(&part, e))?;
    let mut src = std::fs::File::open(from).map_err(|e| io(from, e))?;
    let mut out = new_file(&part, mode).map_err(|e| io(&part, e))?;
    std::io::copy(&mut src, &mut out).map_err(|e| io(&part, e))?;
    out.sync_all().map_err(|e| io(&part, e))?;
    std::fs::rename(&part, to).map_err(|e| io(to, e))?;
    Ok(())
}

/// Run `bin` with `argv` and nothing of this process's environment, and
/// wait at most `timeout`: its standard output when it exits with 0, else
/// the end of what it wrote (a URL in it as [`wyrm_core::weburl::shown`] gives
/// it). No shell is involved.
pub async fn run_binary(
    bin: &Path,
    argv: &[std::ffi::OsString],
    timeout: std::time::Duration,
) -> Result<String, RunError> {
    let mut cmd = tokio::process::Command::new(bin);
    cmd.args(argv)
        .env_clear()
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    let child = cmd.spawn().map_err(|e| io(bin, e))?;
    let out = tokio::time::timeout(timeout, child.wait_with_output())
        .await
        .map_err(|source| RunError::Timeout {
            bin: bin.to_owned(),
            secs: timeout.as_secs(),
            source,
        })?
        .map_err(|e| io(bin, e))?;
    let tail = |b: &[u8]| {
        // the URLs first: a cut inside one would hide where it starts
        let s = wyrm_core::weburl::shown_in(String::from_utf8_lossy(b).trim());
        let start = s.char_indices().rev().nth(799).map_or(0, |(i, _)| i);
        s.split_at(start).1.to_owned()
    };
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let said = tail(&out.stderr);
        let said = if said.is_empty() {
            tail(&out.stdout)
        } else {
            said
        };
        Err(RunError::Failed {
            bin: bin.to_owned(),
            status: out.status,
            said,
        })
    }
}
