//! One setting of glibc's allocator, made at the start of a process.
//!
//! glibc maps a large buffer by itself and unmaps it when it is freed, but it learns: the
//! first such free raises the size from which it does so, up to 32 MiB, and from then on a
//! buffer of that size comes out of the arena of the thread that asks, and stays there. The
//! broker checks a link's token with argon2id, which takes 19 MiB for some milliseconds, on
//! whichever worker answers: sixteen process links left 115 MB in its arenas. With the size
//! fixed each check gives its memory back at once.
//!
//! Other C libraries do not learn, so nothing is set there.

/// From this size a buffer is a mapping of its own: glibc's own first value.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
const LARGE: libc::c_int = 128 << 10;

/// A freed buffer of 128 KiB or more goes back to the system, for the whole life of the
/// process. `false`: the allocator refused it, and works as it did.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[allow(
    unsafe_code,
    reason = "`mallopt` has no safe wrapper; docs/rust-rules.md rule 2 lists it"
)]
pub fn return_large_buffers() -> bool {
    // SAFETY: `mallopt` takes two integers, no pointer. glibc takes the lock of its main arena
    // for the change (`__libc_mallopt`), so another thread that allocates meanwhile sees the
    // old value or the new one, and both are valid.
    unsafe { libc::mallopt(libc::M_MMAP_THRESHOLD, LARGE) == 1 }
}

/// Nothing to set in this C library.
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
pub fn return_large_buffers() -> bool {
    true
}

#[cfg(all(test, target_os = "linux", target_env = "gnu"))]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;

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
    fn a_freed_buffer_is_not_kept() {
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
