//! `wasm_cache` of `wyrmd.json5`: the compiled code of WASM components, kept on disk so that a
//! start of the broker does not compile them again (ADR 0086).
//!
//! The broker runs what is in that directory as native code. Every file of its user may have
//! been read or written by a process link of an earlier run that was not held to its own files
//! (ADR 0085). So what proves a file of the cache is a secret that this user cannot open: a file
//! of root that the service manager opens and gives to the broker as its standard input. Without it nothing is kept.

use crate::Error;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use wyrm_admin::isolation::Isolation;
use wyrm_wasm_cache::{CacheSlot, CodeCache, Limits, DIR};
use zeroize::Zeroizing;

/// `wasm_cache` in `wyrmd.json5`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct WasmCacheSection {
    /// The secret of the cache is on the standard input. `false`: there is no cache, and what
    /// was kept is removed.
    pub key_on_stdin: bool,
    /// All files together, MiB; 1 to 4096.
    pub max_mb: u32,
    /// What [`Self::take_key`] read.
    #[serde(skip)]
    pub key: Option<CacheKey>,
}

impl Default for WasmCacheSection {
    fn default() -> Self {
        Self {
            key_on_stdin: false,
            max_mb: Limits::DEFAULT_MB,
            key: None,
        }
    }
}

/// The secret of the cache.
#[derive(Clone)]
pub struct CacheKey(Zeroizing<Vec<u8>>);

impl std::fmt::Debug for CacheKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CacheKey(..)")
    }
}

/// Why there is no [`CacheKey`].
#[derive(Debug, thiserror::Error)]
pub enum CacheKeyError {
    #[error("it is no plain file (StandardInput=file:<path> in the unit)")]
    NoFile,
    #[error("the broker runs as root, which opens every file; run it as a user of its own")]
    Root,
    #[error("its owner is uid {0}; it must be a file of root")]
    Owner(u32),
    #[error("its mode {0:o} opens it to others; it must be 0600")]
    Open(u32),
    #[error("its first line is not {}", MAGIC.trim_end())]
    Magic,
    #[error("{0} bytes after the first line; expected {MIN} to {MAX}")]
    Length(usize),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// The first line of the file: another secret of root is not taken for this one.
const MAGIC: &str = "wyrm-wasm-cache-key/1\n";
const MIN: usize = CodeCache::MIN_SECRET;
const MAX: usize = 4096;
/// The user that the file belongs to.
#[cfg(unix)]
const ROOT: u32 = 0;

impl CacheKey {
    /// The secret `bytes`. The caller answers that the user of the broker cannot come to it.
    pub fn new(bytes: &[u8]) -> Self {
        Self(Zeroizing::new(bytes.to_vec()))
    }

    /// The secret in `file` of user `root`, which user `me` was given and cannot open.
    #[cfg(unix)]
    fn read(file: &std::fs::File, me: u32, root: u32) -> Result<Self, CacheKeyError> {
        use std::io::Read;
        use std::os::unix::fs::MetadataExt;
        let meta = file.metadata()?;
        if !meta.is_file() {
            return Err(CacheKeyError::NoFile);
        }
        if me == root {
            return Err(CacheKeyError::Root);
        }
        if meta.uid() != root {
            return Err(CacheKeyError::Owner(meta.uid()));
        }
        // an ACL entry for the user shows in the bits of the group
        if meta.mode() & 0o077 != 0 {
            return Err(CacheKeyError::Open(meta.mode() & 0o777));
        }
        let mut bytes = Zeroizing::new(Vec::with_capacity(8192));
        // one byte more than allowed, so that a longer file is seen
        let limit = MAGIC.len() + MAX + 1;
        file.take(limit as u64).read_to_end(&mut bytes)?;
        let secret = bytes
            .strip_prefix(MAGIC.as_bytes())
            .ok_or(CacheKeyError::Magic)?;
        if !(MIN..=MAX).contains(&secret.len()) {
            return Err(CacheKeyError::Length(secret.len()));
        }
        Ok(Self::new(secret))
    }
}

/// The plain file that is the standard input, if it is one. The standard input is `/dev/null`
/// afterwards, so nobody else comes to the file through the broker.
#[cfg(unix)]
fn leave_stdin() -> std::io::Result<Option<std::fs::File>> {
    use std::os::fd::AsFd;
    let file = std::fs::File::from(std::io::stdin().as_fd().try_clone_to_owned()?);
    if !file.metadata()?.is_file() {
        return Ok(None);
    }
    let null = std::fs::File::open("/dev/null")?;
    rustix::stdio::dup2_stdin(&null)?;
    Ok(Some(file))
}

/// For the guard of an update, which the unit starts with the same standard input: it has no use
/// for the file. An error: it is still open.
pub(crate) fn let_go_of_stdin() -> Result<(), Error> {
    #[cfg(unix)]
    leave_stdin().map_err(|e| format!("the standard input stays open: {e}"))?;
    Ok(())
}

impl WasmCacheSection {
    /// The largest `max_mb`.
    const MAX_MB: u32 = 4096;

    pub(crate) fn validate(&self) -> Result<(), Error> {
        if (1..=Self::MAX_MB).contains(&self.max_mb) {
            return Ok(());
        }
        let (mb, max) = (self.max_mb, Self::MAX_MB);
        Err(format!("wasm_cache.max_mb {mb}: expected 1 to {max}").into())
    }

    /// Read the secret, if the section says where it is and the memory of the broker is closed
    /// to its user (`private`). Once, before the broker starts any process. A secret that is not
    /// good is logged, and there is no cache. The file is let go of in every case, also when this
    /// run does not use it: another run may. An error: it is still open.
    #[cfg(unix)]
    pub(crate) fn take_key(&mut self, private: bool) -> Result<(), Error> {
        self.take_key_as(private, rustix::process::geteuid().as_raw(), ROOT)
    }

    #[cfg(unix)]
    fn take_key_as(&mut self, private: bool, me: u32, root: u32) -> Result<(), Error> {
        let file = leave_stdin().map_err(|e| format!("the standard input stays open: {e}"))?;
        if !self.key_on_stdin {
            return Ok(());
        }
        if !private {
            tracing::warn!("wasm_cache.key_on_stdin: not used, the broker's memory is not private");
            return Ok(());
        }
        let key = match file {
            Some(file) => CacheKey::read(&file, me, root),
            None => Err(CacheKeyError::NoFile),
        };
        self.key = key
            .map_err(|e| tracing::warn!("wasm_cache.key_on_stdin: the standard input: {e}"))
            .ok();
        Ok(())
    }

    #[cfg(not(unix))]
    pub(crate) fn take_key(&mut self, _private: bool) -> Result<(), Error> {
        if self.key_on_stdin {
            tracing::warn!("wasm_cache.key_on_stdin: only on Linux");
        }
        Ok(())
    }
}

/// The cache of one broker.
#[derive(Default)]
pub(crate) struct Code {
    data_dir: PathBuf,
    /// Where the hosts of components find it.
    pub slot: CacheSlot,
    /// This run has the key, so a directory that stays may be used.
    keyed: AtomicBool,
}

impl Code {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            data_dir: data_dir.to_owned(),
            slot: CacheSlot::default(),
            keyed: AtomicBool::new(false),
        }
    }

    /// Before the first component is loaded and the first process link starts: the slot gets the
    /// cache, or what an earlier start kept is removed. The broker starts in either case.
    pub fn open(&self, section: &WasmCacheSection, isolation: &Isolation) {
        self.keyed.store(section.key.is_some(), Ordering::SeqCst);
        let limits = Limits::of_mb(section.max_mb);
        let cache = match (&section.key, isolation.unheld(&self.data_dir)) {
            (None, _) => Err("no key (wasm_cache.key_on_stdin)".to_owned()),
            (_, Some(why)) => Err(why),
            (Some(key), None) => {
                CodeCache::open(&self.data_dir, limits, &key.0).map_err(|e| e.to_string())
            }
        };
        let cache = match cache {
            Ok(cache) => Some(Arc::new(cache)),
            Err(why) => {
                tracing::info!(
                    "compiled components are not kept on disk, each start compiles: {why}"
                );
                // a link that is not held asks again
                if let Err(e) = wyrm_wasm_cache::remove(&self.data_dir) {
                    tracing::error!("{DIR} of data_dir is not removed: {e}; remove it");
                }
                None
            }
        };
        self.slot.set(cache.clone());
        wyrm_link_wasm::set_code_cache(cache);
    }

    /// Process link `id` starts and may reach the files of the broker: the cache ends first,
    /// until the next start of the broker. `Err`: something is left of it, and the link does not
    /// start. Such a link cannot make a file that is used, since it does not come to the key;
    /// this is the second wall. Without a key nothing in the directory is read, so one that stays
    /// is logged and holds no link.
    pub fn close(&self, id: &str) -> std::io::Result<()> {
        let Some(cache) = self.slot.get() else {
            return match wyrm_wasm_cache::remove(&self.data_dir) {
                Err(e) if !self.keyed.load(Ordering::SeqCst) => {
                    tracing::error!(link = %id, "{DIR} of data_dir is not removed: {e}; remove it");
                    Ok(())
                }
                r => r,
            };
        };
        tracing::warn!(link = %id, "the link is not held to its own files: compiled components are not kept on disk any more");
        // the slot is empty only when the directory is gone: who finds it empty may start
        cache.close()?;
        self.slot.set(None);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        reason = "test code: a failed step fails the test"
    )]
    use super::*;
    use crate::Config;
    use wyrm_admin::isolation::{Kernel, Mode};

    /// A `data_dir` with what an earlier start kept.
    fn data(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("wyrmd-code-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(dir.join(DIR)).unwrap();
        std::fs::write(dir.join(DIR).join("old"), "old").unwrap();
        dir
    }

    fn config(dir: &std::path::Path, more: &str) -> Config {
        let dir = dir.display();
        Config::from_json5(&format!(r#"{{ site: "s", data_dir: "{dir}", {more} }}"#)).unwrap()
    }

    fn held(abi: u8) -> Isolation {
        Isolation {
            mode: Mode::BestEffort,
            launcher: Some("/wyrmd".into()),
            kernel: Kernel::Landlock {
                enforced: abi,
                has: u32::from(abi),
            },
            ..Isolation::default()
        }
    }

    fn start(dir: &Path, key: Option<&[u8]>, abi: u8) -> Code {
        let code = Code::new(dir);
        let section = WasmCacheSection {
            key: key.map(CacheKey::new),
            ..config(dir, "").wasm_cache
        };
        code.open(&section, &held(abi));
        code
    }

    const KEY: Option<&[u8]> = Some(&[7; 32]);

    #[test]
    #[cfg(unix)]
    fn there_is_a_cache_only_with_a_key_and_while_every_link_is_held() {
        let cases = [
            (6, KEY, true),
            (1, KEY, true),
            (0, KEY, false),
            (6, None, false),
        ];
        for (i, (abi, key, kept)) in cases.into_iter().enumerate() {
            let dir = data(&format!("held-{i}"));
            let code = start(&dir, key, abi);
            assert_eq!(code.slot.get().is_some(), kept, "case {i}");
            assert_eq!(dir.join(DIR).exists(), kept, "case {i}: the directory");
            assert!(!dir.join(DIR).join("old").exists(), "case {i}");
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[cfg(unix)]
    fn key_file(len: usize) -> Vec<u8> {
        [MAGIC.as_bytes(), &vec![b'k'; len]].concat()
    }

    /// The standard input is of the whole process, so this runs in one of its own: the test
    /// starts itself with `CHILD` set.
    #[test]
    #[cfg(unix)]
    fn the_file_on_the_standard_input_is_let_go_of_in_every_case() {
        use std::os::unix::fs::MetadataExt;
        const CHILD: &str = "WYRMD_TEST_STDIN";
        let is_null = || {
            let of = |p: &str| std::fs::metadata(p).map(|m| m.rdev()).unwrap();
            of("/dev/stdin") == of("/dev/null")
        };
        let me = rustix::process::geteuid().as_raw();
        if let Ok(case) = std::env::var(CHILD) {
            assert!(!is_null());
            let mut section = WasmCacheSection {
                key_on_stdin: case != "off",
                ..Default::default()
            };
            match case.as_str() {
                "guard" => let_go_of_stdin().unwrap(),
                // what is no plain file stays
                "pipe" => {
                    section.take_key_as(true, me + 1, me).unwrap();
                    assert!(section.key.is_none() && !is_null());
                    return;
                }
                _ => section.take_key_as(case != "open", me + 1, me).unwrap(),
            }
            assert_eq!(section.key.is_some(), case == "good", "{case}");
            assert!(is_null(), "{case}: the file is still there");
            return;
        }
        let dir = data("stdin");
        let path = dir.join("key");
        std::fs::write(&path, key_file(32)).unwrap();
        let mode = std::os::unix::fs::PermissionsExt::from_mode(0o600);
        std::fs::set_permissions(&path, mode).unwrap();
        // the switch off; a memory that is not private; the guard of an update
        for case in ["good", "off", "open", "guard", "pipe"] {
            let stdin = match case {
                "pipe" => std::process::Stdio::piped(),
                _ => std::fs::File::open(&path).unwrap().into(),
            };
            let run = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "--nocapture"])
                .arg("code_cache::tests::the_file_on_the_standard_input_is_let_go_of_in_every_case")
                .env(CHILD, case)
                .stdin(stdin)
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&run.stdout);
            assert!(
                run.status.success() && said.contains("1 passed"),
                "{case}: {said} {}",
                String::from_utf8_lossy(&run.stderr)
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A file that the user of the broker cannot open is the only good one.
    #[test]
    #[cfg(unix)]
    fn a_key_that_the_broker_could_open_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let dir = data("key");
        let path = dir.join("key");
        let me = rustix::process::geteuid().as_raw();
        // the files here are this user's: it stands for root, and another for the broker
        let broker = me + 1;
        let read = |text: &[u8], mode: u32, broker: u32, root: u32| {
            // the last one may be read-only
            std::fs::remove_file(&path).ok();
            std::fs::write(&path, text).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
            CacheKey::read(&std::fs::File::open(&path).unwrap(), broker, root)
        };
        let good = key_file(32);
        assert_eq!(
            read(&good, 0o600, broker, me).unwrap().0.as_slice(),
            [b'k'; 32]
        );
        assert!(read(&key_file(4096), 0o400, broker, me).is_ok());
        assert!(matches!(
            read(&good, 0o600, me, me),
            Err(CacheKeyError::Root)
        ));
        // of the broker, and of a third user
        for owner in [broker, broker + 1] {
            let r = read(
                &good,
                0o600,
                broker,
                if owner == broker { me + 2 } else { me + 3 },
            );
            assert!(matches!(r, Err(CacheKeyError::Owner(u)) if u == me));
        }
        for mode in [0o640, 0o604, 0o620] {
            let r = read(&good, mode, broker, me);
            assert!(matches!(r, Err(CacheKeyError::Open(m)) if m == mode));
        }
        for len in [0, 31, 4097] {
            let r = read(&key_file(len), 0o600, broker, me);
            assert!(
                matches!(r, Err(CacheKeyError::Length(l)) if l == len),
                "{len}"
            );
        }
        // another secret of root
        for text in [
            &b""[..],
            &[b'k'; 64],
            b"wyrm-wasm-cache-key/2\nkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk",
        ] {
            let r = read(text, 0o600, broker, me);
            assert!(matches!(r, Err(CacheKeyError::Magic)));
        }
        let null = std::fs::File::open("/dev/null").unwrap();
        assert!(matches!(
            CacheKey::read(&null, broker, me),
            Err(CacheKeyError::NoFile)
        ));
        assert!(!format!("{:?}", CacheKey::new(b"kkkk")).contains("kkkk"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn a_link_that_is_not_held_ends_the_cache() {
        let dir = data("end");
        let code = start(&dir, KEY, 6);
        assert!(dir.join(DIR).exists());
        code.close("l").unwrap();
        assert!(code.slot.get().is_none() && !dir.join(DIR).exists());
        // what such a link made goes before the next one starts
        std::fs::create_dir(dir.join(DIR)).unwrap();
        code.close("m").unwrap();
        assert!(!dir.join(DIR).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The directory cannot be removed: no link may start, now or at the next try.
    #[test]
    #[cfg(unix)]
    fn a_directory_that_stays_is_an_error_each_time() {
        let dir = data("stays");
        let code = start(&dir, KEY, 6);
        let mode = stays(&dir);
        // the superuser removes it all the same
        if std::fs::write(dir.join(DIR).join("d/probe"), "").is_err() {
            assert!(code.close("l").is_err() && code.close("l").is_err());
            assert!(
                code.slot.get().is_some(),
                "the slot is empty only after the removal"
            );
        }
        mode(0o700);
        code.close("l").unwrap();
        assert!(!dir.join(DIR).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Something in the directory that is not removed; the answer sets its mode.
    #[cfg(unix)]
    fn stays(dir: &Path) -> impl Fn(u32) {
        use std::os::unix::fs::PermissionsExt;
        let inner = dir.join(DIR).join("d");
        std::fs::create_dir_all(&inner).unwrap();
        std::fs::write(inner.join("x"), "").unwrap();
        let mode = move |m| {
            std::fs::set_permissions(&inner, std::fs::Permissions::from_mode(m)).unwrap();
        };
        mode(0o500);
        mode
    }

    /// The key was read and the cache did not open: the directory still has to go.
    #[test]
    #[cfg(unix)]
    fn a_directory_that_stays_holds_a_link_of_a_run_with_the_key() {
        let dir = data("no-cache");
        let mode = stays(&dir);
        let code = start(&dir, KEY, 0);
        assert!(code.slot.get().is_none());
        if std::fs::write(dir.join(DIR).join("d/probe"), "").is_err() {
            assert!(code.close("l").is_err());
        }
        mode(0o700);
        code.close("l").unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Without a key nothing there is read: it holds no link.
    #[test]
    #[cfg(unix)]
    fn a_directory_that_stays_holds_no_link_without_a_key() {
        let dir = data("no-key");
        let mode = stays(&dir);
        let code = start(&dir, None, 6);
        code.close("l").unwrap();
        mode(0o700);
        code.close("l").unwrap();
        assert!(!dir.join(DIR).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_section_is_checked() {
        let read = |t: &str| {
            Config::from_json5(&format!(
                r#"{{ site: "s", data_dir: "/d", wasm_cache: {t} }}"#
            ))
        };
        assert_eq!(read("{ max_mb: 16 }").unwrap().wasm_cache.max_mb, 16);
        assert!(
            !read("{}").unwrap().wasm_cache.key_on_stdin,
            "off by default"
        );
        for bad in [
            "{ key: \"k\" }",
            "{ max_gb: 1 }",
            "{ max_mb: 0 }",
            "{ max_mb: 4097 }",
        ] {
            assert!(read(bad).is_err(), "{bad}");
        }
    }
}
