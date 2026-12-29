//! Two calls to glibc's allocator: a setting made at the start of a process, and a trim after
//! work that freed much.
//!
//! glibc maps a large buffer by itself and unmaps it when it is freed, but it learns: the
//! first such free raises the size from which it does so, up to 32 MiB, and from then on a
//! buffer of that size comes out of the arena of the thread that asks, and stays there. The
//! broker checks a link's token with argon2id, which takes 19 MiB for some milliseconds, on
//! whichever worker answers: sixteen process links left 115 MB in its arenas. With the size
//! fixed each check gives its memory back at once.
//!
//! Other C libraries do not learn, so nothing is set there.

/// The two calls, which have no safe wrapper.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[allow(
    unsafe_code,
    reason = "calls into glibc; docs/rust-rules.md rule 2 lists them"
)]
mod glibc {
    /// From this size a buffer is a mapping of its own: glibc's own first value.
    const LARGE: libc::c_int = 128 << 10;

    pub(super) fn fix_mmap_threshold() -> bool {
        // SAFETY: `mallopt` takes two integers, no pointer. glibc takes the lock of its main
        // arena for the change (`__libc_mallopt`), so another thread that allocates meanwhile
        // sees the old value or the new one, and both are valid.
        unsafe { libc::mallopt(libc::M_MMAP_THRESHOLD, LARGE) == 1 }
    }

    pub(super) fn trim() -> bool {
        // SAFETY: `malloc_trim` takes an integer, no pointer, and touches only memory that is
        // free. It holds the lock of an arena while it works on it (`__malloc_trim`).
        unsafe { libc::malloc_trim(0) == 1 }
    }
}

/// Other C libraries do not learn a size and have no call that trims.
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
mod glibc {
    pub(super) fn fix_mmap_threshold() -> bool {
        true
    }

    pub(super) fn trim() -> bool {
        false
    }
}

/// A freed buffer of 128 KiB or more goes back to the system, for the whole life of the
/// process. `false`: the allocator refused it, and works as it did.
pub fn return_large_buffers() -> bool {
    glibc::fix_mmap_threshold()
}

/// The free pages of every arena go back to the system. For after a job that took many small
/// buffers and freed them, as the compile of a component does: some megabytes that the arenas
/// would keep. It walks all arenas and takes the lock of each in turn, so it is not for a hot
/// path. `false`: there was nothing to give back.
pub fn return_free_pages() -> bool {
    glibc::trim()
}

#[cfg(all(test, target_os = "linux", target_env = "gnu"))]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;

    /// The tests measure the whole process, so one runs at a time.
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Private memory of this process in KiB.
    fn anonymous() -> u64 {
        std::fs::read_to_string("/proc/self/smaps_rollup")
            .unwrap()
            .lines()
            .find_map(|l| l.strip_prefix("Anonymous:"))
            .and_then(|l| l.trim().strip_suffix(" kB"))
            .unwrap()
            .trim()
            .parse()
            .unwrap()
    }

    #[test]
    fn free_pages_go_back() {
        let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
        let small: Vec<Vec<u8>> = (0..64 << 10).map(|_| vec![1u8; 512]).collect();
        // the last one stays, so the top of the heap does not shrink by itself
        let last = vec![1u8; 512];
        let full = anonymous();
        drop(std::hint::black_box(small));
        assert!(return_free_pages());
        let given = full.saturating_sub(anonymous());
        std::hint::black_box(&last);
        assert!(given > 24 << 10, "{given} KiB given back");
    }

    #[test]
    fn a_freed_buffer_is_not_kept() {
        let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
        assert!(return_large_buffers());
        let work = || {
            for _ in 0..3 {
                let v = vec![1u8; 19 << 20];
                std::hint::black_box(&v);
            }
        };
        let before = anonymous();
        // the threads stay, so their arenas do
        let gate = std::sync::Barrier::new(9);
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    work();
                    gate.wait();
                    gate.wait();
                });
            }
            gate.wait();
            let kept = anonymous().saturating_sub(before);
            gate.wait();
            assert!(kept < 8 << 10, "{kept} KiB kept");
        });
    }
}
