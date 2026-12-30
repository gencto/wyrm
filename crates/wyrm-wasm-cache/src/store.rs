//! The directory of the cache and its files.

use crate::key::{key_of, EntryName, Target};
use crate::{Limits, DIR};
use hmac::Mac;
use rustix::fs::{
    fchmod, fstat, fstatvfs, fsync, futimens, mkdirat, open, openat, renameat, statat, unlinkat,
    AtFlags, Dir, FileType, Mode, OFlags, Stat, Timespec, Timestamps, CWD, UTIME_NOW,
};
use rustix::io::Errno;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::SystemTime;
use wasmtime::component::Component;
use wasmtime::Engine;
use zeroize::Zeroizing;

/// A file is its tag and then the code.
const TAG_LEN: usize = 32;
/// The start of the name of a file that is being written.
const SCRATCH: &str = ".tmp-";

/// The compiled code of components, in one directory. Every failure is a miss: it is logged,
/// and the component is compiled.
pub struct CodeCache(Arc<Inner>);

struct Inner {
    data_dir: PathBuf,
    limits: Limits,
    owner: Owner,
    /// Of the tags.
    key: Zeroizing<[u8; 32]>,
    /// `None` after [`CodeCache::close`], or when the directory cannot be used.
    open: Mutex<Option<Arc<Open>>>,
    /// One file is written at a time, so the limits hold.
    writing: Mutex<()>,
    waiting: Waiting,
}

/// The directory, held open.
struct Open {
    dir: OwnedFd,
}

/// Who must own the directory and the files: the user of this process. A test names another.
#[derive(Debug, Clone, Copy)]
struct Owner {
    dir: u32,
    file: u32,
}

/// Why a file is not used.
#[derive(Debug)]
enum Miss {
    /// It is not there.
    Gone,
    /// It failed a check.
    Bad(String),
}

impl From<Errno> for Miss {
    fn from(e: Errno) -> Self {
        match e {
            Errno::NOENT => Miss::Gone,
            e => Miss::Bad(e.to_string()),
        }
    }
}

impl From<std::io::Error> for Miss {
    fn from(e: std::io::Error) -> Self {
        Miss::Bad(e.to_string())
    }
}

/// Only `uid` can open it.
fn private(st: &Stat, uid: u32) -> Result<(), String> {
    if st.st_uid != uid {
        return Err(format!("owned by uid {}, not by uid {uid}", st.st_uid));
    }
    let mode = Mode::from_raw_mode(st.st_mode);
    if mode.intersects(Mode::RWXG | Mode::RWXO) {
        return Err(format!("mode {:o}: open to others", mode.bits()));
    }
    Ok(())
}

fn refused(why: impl std::fmt::Display) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::PermissionDenied, why.to_string())
}

/// The whole of the file `name`, at most `max` bytes: a plain file of `uid` that nobody else
/// can open. What is checked is the open file, not its name.
fn read_private(dir: &OwnedFd, name: &str, uid: u32, max: u64) -> Result<(File, Vec<u8>), Miss> {
    // a FIFO does not hold the open up
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let fd = openat(dir, name, flags, Mode::empty())?;
    let st = fstat(&fd)?;
    if FileType::from_raw_mode(st.st_mode) != FileType::RegularFile {
        return Err(Miss::Bad("not a plain file".into()));
    }
    private(&st, uid).map_err(Miss::Bad)?;
    let len = u64::try_from(st.st_size).unwrap_or(u64::MAX);
    if len > max {
        return Err(Miss::Bad(format!("{len} bytes, at most {max}")));
    }
    let mut bytes = Vec::with_capacity(usize::try_from(len).unwrap_or(0));
    let file = File::from(fd);
    // one byte more than it said: a file that grows is not read on
    (&file).take(len + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != len {
        return Err(Miss::Bad("its length changed".into()));
    }
    Ok((file, bytes))
}

/// Write the file `name`: new, readable by its owner only, on the disk before it has its name.
fn write_private(dir: &OwnedFd, name: &str, parts: &[&[u8]]) -> std::io::Result<()> {
    let random = wyrm_core::rand::bytes::<8>().map_err(std::io::Error::other)?;
    let scratch = format!("{SCRATCH}{}", wyrm_core::hex::encode(random));
    let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let mut file = File::from(openat(
        dir,
        scratch.as_str(),
        flags,
        Mode::RUSR | Mode::WUSR,
    )?);
    let written = parts
        .iter()
        .try_for_each(|p| file.write_all(p))
        .and_then(|()| file.sync_all())
        .and_then(|()| Ok(renameat(dir, scratch.as_str(), dir, name)?));
    if written.is_err() {
        discard(dir, &scratch);
    }
    written?;
    Ok(fsync(dir)?)
}

fn unlink(dir: &OwnedFd, name: &str) -> std::io::Result<()> {
    match unlinkat(dir, name, AtFlags::empty()) {
        Ok(()) | Err(Errno::NOENT) => Ok(()),
        // Linux says EISDIR and macOS EPERM for a directory: an empty one goes
        Err(e) => unlinkat(dir, name, AtFlags::REMOVEDIR).map_err(|_dir: Errno| e.into()),
    }
}

/// Remove a file that nobody reads again; one that stays is logged.
fn discard(dir: &OwnedFd, name: &str) {
    if let Err(e) = unlink(dir, name) {
        tracing::warn!("compiled code: {name} is not removed: {e}");
    }
}

fn names(dir: &OwnedFd) -> std::io::Result<Vec<String>> {
    let mut out = Vec::new();
    for e in Dir::read_from(dir)? {
        let name = e?.file_name().to_string_lossy().into_owned();
        if name != "." && name != ".." {
            out.push(name);
        }
    }
    Ok(out)
}

/// Remove all that is in the directory.
fn wipe(dir: &OwnedFd) -> std::io::Result<()> {
    names(dir)?.iter().try_for_each(|n| unlink(dir, n))
}

impl Open {
    /// `<data_dir>/wasm-cache`, made when it is not there. What is in a directory that was open
    /// to others is removed.
    fn establish(data_dir: &Path, owner: Owner) -> std::io::Result<Self> {
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
        let root = open(data_dir, flags, Mode::empty())?;
        let made = mkdirat(&root, DIR, Mode::RWXU);
        // a disk that is read-only may have the directory already
        let dir = openat(&root, DIR, flags | OFlags::NOFOLLOW, Mode::empty())
            .map_err(|e| made.err().filter(|e| *e != Errno::EXIST).unwrap_or(e))?;
        let st = fstat(&dir)?;
        if st.st_uid != owner.dir {
            return Err(refused(format!(
                "owned by uid {}, not by uid {}",
                st.st_uid, owner.dir
            )));
        }
        if let Err(why) = private(&st, owner.dir) {
            tracing::warn!("compiled code: {DIR}: {why}; what is in it is removed");
            fchmod(&dir, Mode::RWXU)?;
            wipe(&dir)?;
        }
        // what a broker that was stopped while it wrote has left
        for n in names(&dir)? {
            if EntryName::parse(&n).is_none() {
                unlink(&dir, &n)?;
            }
        }
        Ok(Self { dir })
    }

    /// The directory is still the one at its path, and only ours.
    fn check(&self, data_dir: &Path, uid: u32) -> Result<(), String> {
        let st = fstat(&self.dir).map_err(|e| e.to_string())?;
        let there = statat(CWD, data_dir.join(DIR), AtFlags::SYMLINK_NOFOLLOW)
            .map_err(|e| e.to_string())?;
        if (there.st_dev, there.st_ino) != (st.st_dev, st.st_ino) {
            return Err("another directory is in its place".into());
        }
        private(&st, uid)
    }
}

/// The code of a file whose tag was right.
struct Authentic<'a>(&'a [u8]);

impl<'a> Authentic<'a> {
    /// The code in `file`, the tag and the code of the entry `name`, if `key` made the tag.
    fn check(file: &'a [u8], name: &EntryName, key: &[u8]) -> Result<Self, Miss> {
        let (tag, code) = file
            .split_at_checked(TAG_LEN)
            .ok_or_else(|| Miss::Bad("too short".into()))?;
        // compares in constant time
        name.tag(key, code)
            .verify_slice(tag)
            .map_err(|e| Miss::Bad(format!("its tag is not right: {e}")))?;
        Ok(Self(code))
    }

    #[allow(
        unsafe_code,
        reason = "wasmtime runs what it reads here; docs/rust-rules.md rule 2 lists it"
    )]
    fn component(&self, engine: &Engine) -> Result<Component, Miss> {
        // SAFETY: the bytes must be what `Component::serialize` gave, unchanged, from an engine
        // of this version of wasmtime with compatible settings. An `Authentic` is made only by
        // `check`: the HMAC over these very bytes, in memory of this process that nothing else
        // holds, is right under the key of the cache. The one place that makes a tag is
        // `Inner::keep`, over what `serialize` returned, and the caller of `CodeCache::open`
        // answers that no other process knows the secret the key is made from. The tag also
        // covers `Target::id`, so version, settings, CPU and pointer size are those of
        // `engine`: the caller made `name` from it.
        unsafe { Component::deserialize(engine, self.0) }.map_err(|e| Miss::Bad(format!("{e:#}")))
    }
}

/// Files that are still to be written.
#[derive(Default)]
struct Waiting(Mutex<usize>, Condvar);

impl Waiting {
    fn count(&self) -> MutexGuard<'_, usize> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// One of [`Waiting`], until it is dropped.
struct Job(Arc<Inner>);

impl Job {
    fn new(inner: &Arc<Inner>) -> Self {
        *inner.waiting.count() += 1;
        Self(inner.clone())
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        *self.0.waiting.count() -= 1;
        self.0.waiting.1.notify_all();
    }
}

/// One file of the cache as the limits see it.
struct Kept {
    file: String,
    len: u64,
    /// Last written or used.
    used: SystemTime,
}

impl Inner {
    fn opened(&self) -> MutexGuard<'_, Option<Arc<Open>>> {
        self.open.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The directory, looked at again: one that others could open is emptied first.
    fn current(&self) -> Option<Arc<Open>> {
        let mut held = self.opened();
        let why = match held.as_ref()?.check(&self.data_dir, self.owner.dir) {
            Ok(()) => return held.clone(),
            Err(why) => why,
        };
        tracing::warn!("compiled code: {DIR}: {why}; it is made new");
        *held = Open::establish(&self.data_dir, self.owner)
            .map_err(|e| tracing::warn!("compiled code is not kept: {DIR}: {e}"))
            .ok()
            .map(Arc::new);
        held.clone()
    }

    fn name(engine: &Engine, sha: &str) -> Option<EntryName> {
        wyrm_core::hex::is_lower_hex(sha, 32).then(|| EntryName {
            component: sha.to_owned(),
            target: Target::of(engine).id(),
        })
    }

    fn read(&self, open: &Open, name: &EntryName, engine: &Engine) -> Result<Component, Miss> {
        let max = self.limits.entry;
        let (file, bytes) = read_private(&open.dir, &name.file(), self.owner.file, max)?;
        let component = Authentic::check(&bytes, name, self.key.as_slice())?.component(engine)?;
        // the file that was not used for longest goes first; a read-only disk keeps its order
        let now = Timespec {
            tv_sec: 0,
            tv_nsec: UTIME_NOW,
        };
        let now = Timestamps {
            last_access: now,
            last_modification: now,
        };
        if let Err(e) = futimens(&file, &now) {
            tracing::debug!("compiled code: the time of use is not kept: {e}");
        }
        Ok(component)
    }

    /// Write `component` as the entry `name`; `Err` says why it is not kept.
    fn keep(&self, name: &EntryName, component: &Component) -> Result<(), String> {
        let _alone = self.writing.lock().unwrap_or_else(|p| p.into_inner());
        let Some(open) = self.current() else {
            return Ok(());
        };
        let code = component.serialize().map_err(|e| format!("{e:#}"))?;
        let len = (TAG_LEN + code.len()) as u64;
        let max = self.limits.entry.min(self.limits.total);
        if len > max {
            return Err(format!("{len} bytes, at most {max}"));
        }
        let io = |e: std::io::Error| e.to_string();
        self.make_room(&open.dir, name, len).map_err(io)?;
        let disk = fstatvfs(&open.dir).map_err(|e| e.to_string())?;
        let free = disk.f_bavail.saturating_mul(disk.f_frsize);
        if free < self.limits.keep_free.saturating_add(len) {
            return Err(format!("the disk has {free} bytes left"));
        }
        let tag = name.tag(self.key.as_slice(), &code).finalize().into_bytes();
        write_private(&open.dir, &name.file(), &[tag.as_slice(), &code]).map_err(io)
    }

    /// Remove what is for another target, then what was not used for longest, until a file of
    /// `len` bytes fits beside the others.
    fn make_room(&self, dir: &OwnedFd, name: &EntryName, len: u64) -> std::io::Result<()> {
        let own = name.file();
        let mut kept = Vec::new();
        for file in names(dir)? {
            let Some((_, target)) = EntryName::parse(&file) else {
                continue;
            };
            if target != name.target_part() {
                unlink(dir, &file)?;
            } else if file != own {
                // `current` has just found the directory at this path
                let meta = std::fs::symlink_metadata(self.data_dir.join(DIR).join(&file))?;
                kept.push(Kept {
                    file,
                    len: meta.len(),
                    used: meta.modified()?,
                });
            }
        }
        kept.sort_by_key(|k| std::cmp::Reverse(k.used));
        let mut total = kept.iter().fold(len, |t, k| t.saturating_add(k.len));
        while total > self.limits.total || kept.len() >= self.limits.entries {
            let Some(oldest) = kept.pop() else { break };
            unlink(dir, &oldest.file)?;
            total = total.saturating_sub(oldest.len);
        }
        Ok(())
    }
}

impl CodeCache {
    /// The shortest secret, bytes.
    pub const MIN_SECRET: usize = 32;

    /// The cache of `data_dir`, made when it is not there. The caller answers for this: no
    /// other process of its user can come to know `secret`, now or in an earlier run.
    pub fn open(data_dir: &Path, limits: Limits, secret: &[u8]) -> std::io::Result<Self> {
        let me = rustix::process::geteuid().as_raw();
        Self::open_as(data_dir, limits, Owner { dir: me, file: me }, secret)
    }

    fn open_as(
        data_dir: &Path,
        limits: Limits,
        owner: Owner,
        secret: &[u8],
    ) -> std::io::Result<Self> {
        if secret.len() < Self::MIN_SECRET {
            let why = format!("the secret has {} bytes", secret.len());
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, why));
        }
        let open = Open::establish(data_dir, owner)?;
        Ok(Self(Arc::new(Inner {
            data_dir: data_dir.to_owned(),
            limits,
            owner,
            key: Zeroizing::new(key_of(secret).finalize().into_bytes().into()),
            open: Mutex::new(Some(Arc::new(open))),
            writing: Mutex::default(),
            waiting: Waiting::default(),
        })))
    }

    /// The compiled code of the component with SHA-256 `sha` for `engine`. A file that fails a
    /// check is removed.
    pub fn load(&self, engine: &Engine, sha: &str) -> Option<Component> {
        let open = self.0.current()?;
        let name = Inner::name(engine, sha)?;
        match self.0.read(&open, &name, engine) {
            Ok(c) => Some(c),
            Err(Miss::Gone) => None,
            Err(Miss::Bad(why)) => {
                tracing::warn!(component = sha, "compiled code is removed: {why}");
                discard(&open.dir, &name.file());
                None
            }
        }
    }

    /// Keep `component`, which `engine` compiled from the bytes with SHA-256 `sha`. A thread of
    /// its own writes it, so a start does not wait for the disk.
    pub fn store(&self, engine: &Engine, sha: &str, component: &Component) {
        // the name and the tag say what `engine` is
        if !Engine::same(component.engine(), engine) {
            tracing::error!(
                component = sha,
                "compiled code of another engine is not kept"
            );
            return;
        }
        let Some(name) = Inner::name(engine, sha) else {
            return;
        };
        let (job, component) = (Job::new(&self.0), component.clone());
        let work = move || {
            if let Err(why) = job.0.keep(&name, &component) {
                tracing::warn!(
                    component = name.component,
                    "compiled code is not kept: {why}"
                );
            }
        };
        let thread = std::thread::Builder::new().name("wyrm-wasm-cache".into());
        if let Err(e) = thread.spawn(work) {
            tracing::warn!("compiled code is not kept: no thread: {e}");
        }
    }

    /// Remove the code of the component with SHA-256 `sha`: its package is gone.
    pub fn forget(&self, sha: &str) {
        let _alone = self.0.writing.lock().unwrap_or_else(|p| p.into_inner());
        let Some(open) = self.0.current() else {
            return;
        };
        let of_it = |n: &&String| EntryName::parse(n).is_some_and(|(c, _)| c == sha);
        let gone = names(&open.dir).and_then(|all| {
            let mut own = all.iter().filter(of_it);
            own.try_for_each(|n| unlink(&open.dir, n))
        });
        if let Err(e) = gone {
            tracing::warn!("compiled code of a removed package may stay: {e}");
        }
    }

    /// End the cache for the life of this object and remove the directory. `Err`: something is
    /// left. Who calls it at the same time gets an answer when the directory is gone, not before.
    pub fn close(&self) -> std::io::Result<()> {
        // a file that is being written is finished first, and no other begins
        let _alone = self.0.writing.lock().unwrap_or_else(|p| p.into_inner());
        let mut open = self.0.opened();
        *open = None;
        // by its path: it may be there also when it could not be used
        crate::remove(&self.0.data_dir)
    }

    /// Wait until everything that [`store`](Self::store) took is written.
    pub fn settle(&self) {
        let mut n = self.0.waiting.count();
        while *n > 0 {
            n = self.0.waiting.1.wait(n).unwrap_or_else(|p| p.into_inner());
        }
    }
}

#[cfg(test)]
mod tests;
