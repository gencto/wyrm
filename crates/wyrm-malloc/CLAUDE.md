# crates/wyrm-malloc

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

- One `mallopt` call at the start of `wyrmd` (glibc only): a freed buffer of 128 KiB or more goes back to the system. Without it glibc raises that size after the first free and keeps the 19 MiB argon2id buffers of link token checks in the arenas of the worker threads: 16 process links held 122 MB of the broker's private memory, with it 10.5 MB (release, x86-64, 2026-12-28).
- The only crate for it because the others forbid `unsafe` (docs/rust-rules.md rule 2).
- `return_free_pages` (`malloc_trim`) after each compile of a component in `wyrm-wasm-host` (ADR 0086): the compiler frees megabytes of small buffers, which the arenas kept.
