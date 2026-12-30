# crates/wyrm-wasm-cache

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

- The compiled code of WASM components in `data_dir/wasm-cache` (ADR 0086, "Compiled-code cache as built"): wasmtime runs what it reads there as native code, so the only bytes it gets are those of an `Authentic`, whose HMAC was right. The one `unsafe` of the crate is `Authentic::component`; nothing else may make a `Component` from bytes of a file.
- The secret of the tags comes from the embedder and must be out of reach of every process of the broker's user, in every earlier run too. Never make it from a file of `data_dir` (`state.key`, a key beside the files, a mark): a process link of a run without isolation could read or write that. `wyrmd` takes it from its standard input (`crates/wyrmd/src/code_cache.rs`).
- Owner, mode and the isolation gate are a second wall, not the proof.
- `key.rs`: everything that changes the code is in `Target`. `WASMTIME` is the exact version; a test compares it with `Cargo.lock`, so an upgrade of wasmtime changes both.
- Never use `Component::deserialize_file`: the file could change between the check and the use.
- No failure of `load` or `store` leaves the crate. An error of `close` means that no process link that is not held may start (`wyrmd` waives it only in a run without the key). `settle` waits for the writing threads (tests, benches).
- `none.rs`: not on Unix there is no cache.
