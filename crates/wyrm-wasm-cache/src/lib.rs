//! The compiled code of WASM components on disk, so that a start after the first one does not
//! compile again (ADR 0086, "Compiled-code cache as built").
//!
//! `wasmtime` runs what [`Component::deserialize`] reads as native code and does not check it.
//! So this crate gives it only bytes that this broker wrote itself:
//!
//! - Each file carries an HMAC-SHA-256 over what it was compiled from and for, and over all of
//!   the code. The key is made from a secret that the embedder gives to [`CodeCache::open`] and
//!   that no file of the broker's user holds: whoever can write the files still cannot make one
//!   that is used. The embedder answers for that.
//! - The files are in `<data_dir>/wasm-cache`, a directory of the broker's user with mode 0700.
//!   Its owner and mode are checked at each use, those of a file each time it is opened.
//! - The bytes that were checked are the bytes that run: a file is read once, into memory of
//!   this process.
//!
//! A cache never makes a start fail. What is wrong with it is logged, the file is removed and
//! the component is compiled.

#[cfg(unix)]
mod key;
#[cfg(unix)]
mod store;
#[cfg(not(unix))]
#[path = "none.rs"]
mod store;

pub use store::CodeCache;

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use wasmtime::component::Component;
use wasmtime::Engine;

/// The directory of the cache, below `data_dir`.
pub const DIR: &str = "wasm-cache";

/// How much a cache may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// All files together, bytes.
    pub total: u64,
    /// Files.
    pub entries: usize,
    /// One file, bytes; a longer one is neither written nor read.
    pub entry: u64,
    /// Free space that stays on the disk, bytes: the state of the broker is on it too.
    pub keep_free: u64,
}

impl Limits {
    /// The default of `wasm_cache.max_mb`.
    pub const DEFAULT_MB: u32 = 128;

    /// The limits for `max_mb` MiB in all.
    pub const fn of_mb(max_mb: u32) -> Self {
        Self {
            total: (max_mb as u64) << 20,
            entries: 256,
            entry: 64 << 20,
            keep_free: 64 << 20,
        }
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::of_mb(Self::DEFAULT_MB)
    }
}

/// The place where a host of components finds its cache. Clones are one place, so the hosts of
/// a broker share one cache, and it may come after the host was made.
#[derive(Clone, Default)]
pub struct CacheSlot(Arc<RwLock<Option<Arc<CodeCache>>>>);

impl CacheSlot {
    pub fn set(&self, cache: Option<Arc<CodeCache>>) {
        *self.0.write().unwrap_or_else(|p| p.into_inner()) = cache;
    }

    pub fn get(&self) -> Option<Arc<CodeCache>> {
        self.0.read().unwrap_or_else(|p| p.into_inner()).clone()
    }

    /// The compiled code of the component with SHA-256 `sha` for `engine`, if it is kept.
    pub fn load(&self, engine: &Engine, sha: &str) -> Option<Component> {
        self.get()?.load(engine, sha)
    }

    /// Keep `component`, compiled by `engine` from the bytes with SHA-256 `sha`.
    pub fn store(&self, engine: &Engine, sha: &str, component: &Component) {
        if let Some(c) = self.get() {
            c.store(engine, sha, component);
        }
    }
}

#[cfg(unix)]
fn sync_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::File::open(dir)?.sync_all()
}

/// There is no such call, and no cache either.
#[cfg(not(unix))]
fn sync_dir(_dir: &Path) -> std::io::Result<()> {
    Ok(())
}

/// Mode 0700 for the directory `dir`, never for what a link in its place leads to. A directory
/// may have a mode that keeps its own user from reading it, so it is opened without a right
/// (`O_PATH`), and the change goes through that descriptor: `fchmod` does not take such a one.
#[cfg(target_os = "linux")]
fn own_mode(dir: &Path) -> std::io::Result<()> {
    use rustix::fs::{chmod, open, Mode, OFlags};
    use std::os::fd::AsRawFd;
    let flags = OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let fd = open(dir, flags, Mode::empty())?;
    Ok(chmod(
        format!("/proc/self/fd/{}", fd.as_raw_fd()),
        Mode::RWXU,
    )?)
}

/// The same where there is no `O_PATH`: the call itself follows no link.
#[cfg(all(unix, not(target_os = "linux")))]
fn own_mode(dir: &Path) -> std::io::Result<()> {
    use rustix::fs::{chmodat, AtFlags, Mode, CWD};
    Ok(chmodat(CWD, dir, Mode::RWXU, AtFlags::SYMLINK_NOFOLLOW)?)
}

#[cfg(not(unix))]
fn own_mode(_dir: &Path) -> std::io::Result<()> {
    Ok(())
}

/// Remove the directory `dir`, whose mode was set with the result `mode`. The removal decides: an
/// empty directory of another user has a mode that is not ours to change, and it can go.
fn clear(dir: &Path, mode: std::io::Result<()>) -> std::io::Result<()> {
    if let Err(e) = mode {
        tracing::debug!("the mode of {} is not changed: {e}", dir.display());
    }
    std::fs::remove_dir_all(dir)
}

/// Remove the cache of `data_dir`: it is switched off, or it must not be used. A cache that is
/// not there is removed.
pub fn remove(data_dir: &Path) -> std::io::Result<()> {
    let dir: PathBuf = data_dir.join(DIR);
    match std::fs::symlink_metadata(&dir) {
        Err(e) => return wyrm_core::files::gone_ok(e),
        // by its own name, never what it leads to
        Ok(m) if !m.is_dir() => std::fs::remove_file(&dir),
        // its mode may be one that keeps its own user out
        Ok(_) => clear(&dir, own_mode(&dir)),
    }?;
    // a power cut does not bring it back
    sync_dir(data_dir)
}
