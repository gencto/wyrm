use super::*;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use wasmtime::Config;

const SECRET: &[u8] = b"what only the broker knows, and nobody else";

/// A `data_dir` of its own, removed at the end.
struct Data(PathBuf);

impl Data {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("wyrm-code-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn dir(&self) -> PathBuf {
        self.0.join(DIR)
    }

    fn open(&self) -> CodeCache {
        self.limited(roomy())
    }

    fn limited(&self, limits: Limits) -> CodeCache {
        CodeCache::open(&self.0, limits, SECRET).unwrap()
    }

    /// The files of entries.
    fn entries(&self) -> Vec<PathBuf> {
        self.files(|n| EntryName::parse(n).is_some())
    }

    fn files(&self, want: impl Fn(&str) -> bool) -> Vec<PathBuf> {
        std::fs::read_dir(self.dir())
            .unwrap()
            .map(|e| e.unwrap())
            .filter(|e| want(&e.file_name().to_string_lossy()))
            .map(|e| e.path())
            .collect()
    }

    fn only(&self) -> PathBuf {
        let all = self.entries();
        assert_eq!(all.len(), 1, "{all:?}");
        all[0].clone()
    }
}

impl Drop for Data {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The free space of the disk of the tests is not their affair.
fn roomy() -> Limits {
    Limits {
        keep_free: 0,
        ..Limits::default()
    }
}

/// The component number `n`: its bytes differ from those of the others.
fn component(engine: &Engine, n: u32) -> (String, Component) {
    let text = format!(
        r#"(component (core module $m (func (export "f") (result i32) i32.const {n}))
             (core instance $i (instantiate $m))
             (func (export "f") (result u32) (canon lift (core func $i "f"))))"#
    );
    let bytes = wat::parse_str(text).unwrap();
    let sha = wyrm_core::hex::sha256_hex(&bytes);
    (sha, Component::new(engine, bytes).unwrap())
}

/// The number that `component` answers: the code runs, and it is the right one.
fn answer(engine: &Engine, component: &Component) -> u32 {
    let mut store = wasmtime::Store::new(engine, ());
    let i = wasmtime::component::Linker::new(engine)
        .instantiate(&mut store, component)
        .unwrap();
    let f = i.get_typed_func::<(), (u32,)>(&mut store, "f").unwrap();
    f.call(&mut store, ()).unwrap().0
}

fn put(cache: &CodeCache, engine: &Engine, n: u32) -> String {
    let (sha, c) = component(engine, n);
    cache.store(engine, &sha, &c);
    cache.settle();
    sha
}

fn mode(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

fn mode_of(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

/// `path` was last used `s` seconds ago.
fn aged(path: &Path, s: u64) {
    let at = SystemTime::now() - Duration::from_secs(s);
    File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(at)
        .unwrap();
}

/// The entry is refused and removed, and the next start keeps a good one in its place.
fn refused_and_replaced(data: &Data, cache: &CodeCache, engine: &Engine, sha: &str, n: u32) {
    assert!(cache.load(engine, sha).is_none(), "it was used");
    assert_eq!(data.entries(), Vec::<PathBuf>::new(), "it stays");
    assert_eq!(put(cache, engine, n), sha);
    let c = cache.load(engine, sha).unwrap();
    assert_eq!(answer(engine, &c), n);
}

#[test]
fn a_kept_component_runs_after_a_restart() {
    let (data, engine) = (Data::new(), Engine::default());
    let cache = data.open();
    let (sha, _) = component(&engine, 7);
    assert!(cache.load(&engine, &sha).is_none());
    assert_eq!(put(&cache, &engine, 7), sha);
    drop(cache);
    // another process: another engine, the cache opened again
    let engine = Engine::default();
    let c = data.open().load(&engine, &sha).unwrap();
    assert_eq!(answer(&engine, &c), 7);
    assert_eq!(mode_of(&data.dir()), 0o700);
    for f in data.files(|_| true) {
        assert_eq!(mode_of(&f), 0o600, "{}", f.display());
    }
}

#[test]
fn another_component_is_a_miss() {
    let (data, engine) = (Data::new(), Engine::default());
    let cache = data.open();
    put(&cache, &engine, 1);
    let (other, _) = component(&engine, 2);
    assert!(cache.load(&engine, &other).is_none());
    for no in ["", "x", "../../../etc/passwd", &"A".repeat(64)] {
        assert!(cache.load(&engine, no).is_none());
    }
    assert_eq!(data.entries().len(), 1);
}

#[test]
fn a_flipped_byte_anywhere_is_refused() {
    let (data, engine) = (Data::new(), Engine::default());
    let cache = data.open();
    let sha = put(&cache, &engine, 3);
    let len = std::fs::read(data.only()).unwrap().len();
    // the tag, the first byte of the code, its middle and its end
    for at in [0, TAG_LEN - 1, TAG_LEN, len / 2, len - 1] {
        let file = data.only();
        let mut bytes = std::fs::read(&file).unwrap();
        bytes[at] ^= 1;
        std::fs::write(&file, bytes).unwrap();
        refused_and_replaced(&data, &cache, &engine, &sha, 3);
    }
}

#[test]
fn a_file_that_was_cut_or_grew_is_refused() {
    let (data, engine) = (Data::new(), Engine::default());
    let cache = data.open();
    let sha = put(&cache, &engine, 3);
    let whole = std::fs::read(data.only()).unwrap();
    let mut long = whole.clone();
    long.push(0);
    for bytes in [
        &whole[..whole.len() - 1],
        &whole[..TAG_LEN],
        &whole[..TAG_LEN - 1],
        &[],
        &long,
    ] {
        std::fs::write(data.only(), bytes).unwrap();
        refused_and_replaced(&data, &cache, &engine, &sha, 3);
    }
}

/// A good file under the name of another component: only the tag says that it is not its code.
#[test]
fn a_file_under_another_name_is_refused() {
    let (data, engine) = (Data::new(), Engine::default());
    let cache = data.open();
    put(&cache, &engine, 1);
    let (sha, _) = component(&engine, 2);
    let from = data.only();
    let name = Inner::name(&engine, &sha).unwrap();
    std::fs::rename(&from, data.dir().join(name.file())).unwrap();
    refused_and_replaced(&data, &cache, &engine, &sha, 2);
}

/// The same for the target: a file that another engine wrote, renamed for this one. The code
/// of both has the same length and `wasmtime` would tell only some of the differences.
#[test]
fn a_file_for_another_target_is_refused() {
    let engine = Engine::default();
    let (sha, c) = component(&engine, 4);
    let name = Inner::name(&engine, &sha).unwrap();
    let other = EntryName {
        target: "0".repeat(64),
        ..name.clone()
    };
    let key = [7u8; 32];
    let code = c.serialize().unwrap();
    let mut file = other.tag(&key, &code).finalize().into_bytes().to_vec();
    file.extend(&code);
    assert!(Authentic::check(&file, &other, &key).is_ok());
    assert!(matches!(
        Authentic::check(&file, &name, &key),
        Err(Miss::Bad(_))
    ));
}

#[test]
fn an_engine_with_another_config_compiles_again_and_replaces_the_file() {
    let data = Data::new();
    let cache = data.open();
    let plain = Engine::default();
    let mut fuel = Config::new();
    fuel.consume_fuel(true);
    let fuel = Engine::new(&fuel).unwrap();
    let sha = put(&cache, &plain, 5);
    let was = data.only();
    assert!(cache.load(&fuel, &sha).is_none());
    assert_eq!(put(&cache, &fuel, 5), sha);
    assert_ne!(data.only(), was, "the file of the other config is gone");
    assert!(cache.load(&fuel, &sha).is_some());
    assert!(cache.load(&plain, &sha).is_none());
}

/// Bytes with a right tag that `wasmtime` does not take: a miss, not an end of the broker.
#[test]
fn code_of_another_engine_with_a_right_tag_is_refused() {
    let (data, engine) = (Data::new(), Engine::default());
    let cache = data.open();
    let mut fuel = Config::new();
    fuel.consume_fuel(true);
    let (sha, c) = component(&Engine::new(&fuel).unwrap(), 6);
    let name = Inner::name(&engine, &sha).unwrap();
    cache.0.keep(&name, &c).unwrap();
    refused_and_replaced(&data, &cache, &engine, &sha, 6);
}

#[test]
fn a_file_that_others_can_open_is_refused() {
    let (data, engine) = (Data::new(), Engine::default());
    let cache = data.open();
    let sha = put(&cache, &engine, 3);
    for m in [0o640, 0o620, 0o604, 0o602, 0o610, 0o601] {
        mode(&data.only(), m);
        refused_and_replaced(&data, &cache, &engine, &sha, 3);
    }
}

#[test]
fn a_file_of_another_user_is_refused() {
    let (data, engine) = (Data::new(), Engine::default());
    let me = rustix::process::geteuid().as_raw();
    let owner = Owner {
        dir: me,
        file: me + 1,
    };
    let cache = CodeCache::open_as(&data.0, roomy(), owner, SECRET).unwrap();
    let sha = put(&cache, &engine, 3);
    assert_eq!(data.entries().len(), 1);
    assert!(cache.load(&engine, &sha).is_none());
    assert_eq!(data.entries().len(), 0);
}

#[test]
fn a_file_that_is_no_plain_file_is_refused() {
    let (data, engine) = (Data::new(), Engine::default());
    let cache = data.open();
    let sha = put(&cache, &engine, 3);
    // the same good bytes behind a symbolic link
    let (file, aside) = (data.only(), data.0.join("aside"));
    std::fs::rename(&file, &aside).unwrap();
    symlink(&aside, &file).unwrap();
    refused_and_replaced(&data, &cache, &engine, &sha, 3);
    assert!(aside.exists(), "the link goes, not what it leads to");
    // a directory; the open of a FIFO would wait without `NONBLOCK`
    std::fs::remove_file(data.only()).unwrap();
    std::fs::create_dir(&file).unwrap();
    refused_and_replaced(&data, &cache, &engine, &sha, 3);
}

/// It is told by its size: the bytes are not read.
#[test]
fn a_file_over_the_bound_is_not_read() {
    let data = Data::new();
    let cache = data.open();
    let f = File::create(data.dir().join("big")).unwrap();
    mode(&data.dir().join("big"), 0o600);
    f.set_len(2 << 20).unwrap();
    let open = cache.0.current().unwrap();
    match read_private(&open.dir, "big", cache.0.owner.file, 1 << 20) {
        Err(Miss::Bad(why)) => assert!(why.contains("at most 1048576"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_directory_that_others_could_open_is_emptied() {
    let (data, engine) = (Data::new(), Engine::default());
    let cache = data.open();
    let sha = put(&cache, &engine, 3);
    // while the broker runs
    mode(&data.dir(), 0o770);
    refused_and_replaced(&data, &cache, &engine, &sha, 3);
    assert_eq!(mode_of(&data.dir()), 0o700);
    // and before its start
    drop(cache);
    mode(&data.dir(), 0o701);
    let cache = data.open();
    assert_eq!(data.entries(), Vec::<PathBuf>::new());
    refused_and_replaced(&data, &cache, &engine, &sha, 3);
}

#[test]
fn a_directory_of_another_user_or_a_link_is_not_used() {
    let data = Data::new();
    let me = rustix::process::geteuid().as_raw();
    let other = Owner {
        dir: me + 1,
        file: me,
    };
    assert!(CodeCache::open_as(&data.0, roomy(), other, SECRET).is_err());
    std::fs::remove_dir_all(data.dir()).unwrap();
    let aside = data.0.join("aside");
    std::fs::create_dir(&aside).unwrap();
    mode(&aside, 0o700);
    symlink(&aside, data.dir()).unwrap();
    assert!(CodeCache::open(&data.0, roomy(), SECRET).is_err());
    assert_eq!(std::fs::read_dir(&aside).unwrap().count(), 0);
}

#[test]
fn what_a_write_left_is_removed_at_the_next_start() {
    let (data, engine) = (Data::new(), Engine::default());
    let sha = put(&data.open(), &engine, 3);
    std::fs::write(data.dir().join(format!("{SCRATCH}00")), b"half").unwrap();
    std::fs::create_dir(data.dir().join("other")).unwrap();
    let cache = data.open();
    assert_eq!(data.files(|_| true).len(), 1, "the entry");
    assert!(cache.load(&engine, &sha).is_some());
}

#[test]
fn the_file_that_was_not_used_for_longest_goes_first() {
    let (data, engine) = (Data::new(), Engine::default());
    let cache = data.limited(Limits {
        entries: 3,
        ..roomy()
    });
    let file = |sha: &str| data.dir().join(Inner::name(&engine, sha).unwrap().file());
    let [a, b, c] = [1, 2, 3].map(|n| put(&cache, &engine, n));
    for (sha, s) in [(&a, 300), (&b, 200), (&c, 100)] {
        aged(&file(sha), s);
    }
    // a use counts, so the second is now the oldest
    assert!(cache.load(&engine, &a).is_some());
    let d = put(&cache, &engine, 4);
    let there = |sha: &String| file(sha).exists();
    assert_eq!(
        [&a, &b, &c, &d].map(there),
        [true, false, true, true],
        "one goes, the one used least lately"
    );
}

#[test]
fn all_files_together_stay_within_the_size() {
    let (data, engine) = (Data::new(), Engine::default());
    put(&data.open(), &engine, 0);
    let one = std::fs::metadata(data.only()).unwrap().len();
    let limits = Limits {
        total: 3 * one + one / 2,
        ..roomy()
    };
    let cache = data.limited(limits);
    for n in 1..8 {
        put(&cache, &engine, n);
        let size: u64 = data
            .entries()
            .iter()
            .map(|p| std::fs::metadata(p).unwrap().len())
            .sum();
        assert!(size <= limits.total, "{size}");
    }
    assert_eq!(data.entries().len(), 3);
    // one that is over the bound alone takes nothing away
    let small = data.limited(Limits {
        entry: one - 1,
        ..limits
    });
    put(&small, &engine, 9);
    assert_eq!(data.entries().len(), 3);
    drop(small);
    let small = data.limited(Limits {
        total: one - 1,
        ..limits
    });
    put(&small, &engine, 9);
    assert_eq!(data.entries().len(), 3);
}

#[test]
fn a_disk_that_is_nearly_full_gets_no_file() {
    let (data, engine) = (Data::new(), Engine::default());
    let cache = data.limited(Limits {
        keep_free: u64::MAX,
        ..roomy()
    });
    put(&cache, &engine, 1);
    assert_eq!(data.entries().len(), 0);
}

/// No new file can be made (as on a disk that is full or read-only): what is there is used,
/// and nothing else happens. The superuser may write anywhere, so the test is for others.
#[test]
fn a_directory_that_takes_no_file_is_read_only_a_cache() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    let (data, engine) = (Data::new(), Engine::default());
    let sha = put(&data.open(), &engine, 1);
    mode(&data.dir(), 0o500);
    let cache = data.open();
    let other = put(&cache, &engine, 2);
    assert!(cache.load(&engine, &sha).is_some());
    assert!(cache.load(&engine, &other).is_none());
    mode(&data.dir(), 0o700);
    assert_eq!(data.files(|_| true).len(), 1, "no half file");
}

#[test]
fn no_directory_at_all_is_an_error_of_the_open_only() {
    let data = Data::new();
    assert!(CodeCache::open(&data.0.join("no"), roomy(), SECRET).is_err());
}

/// While the broker runs its directory is removed, or another one is put in its place.
#[test]
fn a_directory_that_is_replaced_is_made_new() {
    let (data, engine) = (Data::new(), Engine::default());
    let cache = data.open();
    std::fs::remove_dir_all(data.dir()).unwrap();
    let sha = put(&cache, &engine, 1);
    assert!(cache.load(&engine, &sha).is_some());
    std::fs::rename(data.dir(), data.0.join("aside")).unwrap();
    std::fs::create_dir(data.dir()).unwrap();
    mode(&data.dir(), 0o700);
    assert!(cache.load(&engine, &sha).is_none(), "not from the old one");
    put(&cache, &engine, 1);
    assert_eq!(data.entries().len(), 1, "in the directory of the path");
    assert!(cache.load(&engine, &sha).is_some());
}

#[test]
fn a_removed_component_leaves_no_code() {
    let (data, engine) = (Data::new(), Engine::default());
    let cache = data.open();
    let (a, b) = (put(&cache, &engine, 1), put(&cache, &engine, 2));
    cache.forget(&a);
    assert!(cache.load(&engine, &a).is_none());
    assert!(cache.load(&engine, &b).is_some());
    assert_eq!(data.entries().len(), 1);
}

#[test]
fn a_closed_cache_keeps_nothing() {
    let (data, engine) = (Data::new(), Engine::default());
    let cache = data.open();
    let sha = put(&cache, &engine, 1);
    cache.close().unwrap();
    assert!(!data.dir().exists());
    assert!(cache.load(&engine, &sha).is_none());
    put(&cache, &engine, 1);
    assert!(!data.dir().exists());
    // what came there meanwhile goes too, though the cache is closed already
    std::fs::create_dir(data.dir()).unwrap();
    std::fs::write(data.dir().join("x"), "x").unwrap();
    cache.close().unwrap();
    assert!(!data.dir().exists());
}

/// The files cannot be removed: whoever asked must know.
#[test]
fn a_close_that_leaves_the_directory_says_so() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    let data = Data::new();
    let cache = data.open();
    put(&cache, &Engine::default(), 1);
    mode(&data.0, 0o500);
    assert!(cache.close().is_err());
    assert!(cache.close().is_err(), "each time");
    mode(&data.0, 0o700);
    cache.close().unwrap();
}

/// Each caller of `close` comes back to no directory, also the one that is second.
#[test]
fn no_close_is_over_before_the_files_are_gone() {
    for _ in 0..20 {
        let data = Data::new();
        let cache = data.open();
        // files enough that the removal takes a while
        for i in 0..200 {
            std::fs::write(data.dir().join(format!("f{i}")), b"x").unwrap();
        }
        let gate = std::sync::Barrier::new(4);
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    gate.wait();
                    cache.close().unwrap();
                    assert!(!data.dir().exists());
                });
            }
        });
    }
}

/// Files that are in order in themselves, in a directory that is: made by someone who may write
/// there and does not know the secret.
#[test]
fn a_file_made_without_the_secret_is_refused() {
    let engine = Engine::default();
    for by in [[0; 32], [1; 32]] {
        let data = Data::new();
        let sha = put(&CodeCache::open(&data.0, roomy(), &by).unwrap(), &engine, 3);
        refused_and_replaced(&data, &data.open(), &engine, &sha, 3);
    }
}

/// Nothing in the directory helps to make a tag.
#[test]
fn the_secret_is_not_in_the_directory() {
    let data = Data::new();
    let cache = data.open();
    put(&cache, &Engine::default(), 1);
    let key = cache.0.key.as_slice();
    for f in data.files(|_| true) {
        let bytes = std::fs::read(f).unwrap();
        assert!(!bytes.windows(key.len()).any(|w| w == key));
        assert!(!bytes.windows(SECRET.len()).any(|w| w == SECRET));
    }
}

#[test]
fn a_cache_that_is_switched_off_leaves_nothing_on_the_disk() {
    let (data, engine) = (Data::new(), Engine::default());
    put(&data.open(), &engine, 1);
    crate::remove(&data.0).unwrap();
    assert!(!data.dir().exists());
    crate::remove(&data.0).unwrap();
    // a link in its place: only the link goes
    let aside = data.0.join("aside");
    std::fs::create_dir(&aside).unwrap();
    symlink(&aside, data.dir()).unwrap();
    crate::remove(&data.0).unwrap();
    assert!(aside.exists() && std::fs::symlink_metadata(data.dir()).is_err());
}

#[test]
fn many_writers_and_readers_of_one_entry() {
    let (data, engine) = (Data::new(), Engine::default());
    // two caches on one directory, as two hosts that share none
    let caches = [data.open(), data.open()];
    let (sha, c) = component(&engine, 8);
    std::thread::scope(|s| {
        for i in 0..8 {
            let (cache, engine, sha, c) = (&caches[i % 2], &engine, &sha, &c);
            s.spawn(move || {
                for _ in 0..5 {
                    cache.store(engine, sha, c);
                    if let Some(c) = cache.load(engine, sha) {
                        assert_eq!(answer(engine, &c), 8);
                    }
                }
            });
        }
    });
    caches.iter().for_each(CodeCache::settle);
    assert_eq!(data.files(|_| true).len(), 1, "one entry");
    assert!(caches[0].load(&engine, &sha).is_some());
}

#[test]
fn a_short_secret_is_refused() {
    let data = Data::new();
    for len in [0, CodeCache::MIN_SECRET - 1] {
        let e = CodeCache::open(&data.0, roomy(), &vec![7; len])
            .err()
            .unwrap();
        assert_eq!(e.kind(), std::io::ErrorKind::InvalidInput);
    }
    assert!(!data.dir().exists());
    assert!(CodeCache::open(&data.0, roomy(), &[7; CodeCache::MIN_SECRET]).is_ok());
}

/// The file would say that `engine` compiled it.
#[test]
fn a_component_of_another_engine_is_not_kept() {
    let data = Data::new();
    let cache = data.open();
    let (one, two) = (Engine::default(), Engine::default());
    let component = Component::new(&one, wat::parse_str("(component)").unwrap()).unwrap();
    cache.store(&two, &"a".repeat(64), &component);
    cache.settle();
    assert!(data.entries().is_empty());
    cache.store(&one, &"a".repeat(64), &component);
    cache.settle();
    assert_eq!(data.entries().len(), 1);
}

/// A mode that keeps its own user out does not keep the directory.
#[test]
fn a_directory_that_its_user_cannot_open_is_removed() {
    let data = Data::new();
    for mode in [0, 0o500] {
        drop(data.open());
        std::fs::write(data.dir().join("x"), "").unwrap();
        std::fs::set_permissions(data.dir(), std::fs::Permissions::from_mode(mode)).unwrap();
        crate::remove(&data.0).unwrap();
        assert!(!data.dir().exists(), "{mode:o}");
    }
}

/// What a link in the place of the directory leads to keeps its mode.
#[test]
fn the_mode_is_changed_through_no_link() {
    let data = Data::new();
    let (other, link) = (data.0.join("other"), data.0.join("link"));
    std::fs::create_dir(&other).unwrap();
    mode(&other, 0o500);
    symlink(&other, &link).unwrap();
    // Linux refuses the link; elsewhere it is the link that gets the mode
    let done = crate::own_mode(&link);
    assert_eq!(done.is_err(), cfg!(target_os = "linux"), "{done:?}");
    assert_eq!(mode_of(&other), 0o500);
    crate::own_mode(&other).unwrap();
    assert_eq!(mode_of(&other), 0o700);
}

/// Its mode cannot be changed when it is another user's: an empty one goes all the same.
#[test]
fn a_mode_that_stays_does_not_stop_the_removal() {
    let data = Data::new();
    std::fs::create_dir(data.dir()).unwrap();
    crate::clear(
        &data.dir(),
        Err(std::io::ErrorKind::PermissionDenied.into()),
    )
    .unwrap();
    assert!(!data.dir().exists());
}
