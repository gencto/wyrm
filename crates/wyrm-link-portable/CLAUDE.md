# crates/wyrm-link-portable

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

An App as a link: `Runtime<E>`, `Portable<A>` (native engine), sealed store, timers, subscriptions, restarts with backoff + re-declare sweep, hot start; event queue 256 + overflow 16 384 values per (sub, key), a subscription that lost values opened again (≤ 3); `PortableConfig` (params, net, store_mb, call_ms, memory_mb)

ADR 0086: `io.rs` (`IoTable`) holds the UDP sockets and serial ports of native and WASM apps, with every grant check in it. Sockets are `std` ones on the engine thread; `watch` waits on a duplicate in tokio (it shares the nonblocking flag with the original: set it back at once); a serial port is written on the engine thread and read by a task into 64 KiB. Handles are numbered with the TCP connections and never used again. `SerialOpener` is a seam for tests (a pseudo-terminal) and comes from Rust code only. A values event takes along what waits behind it (`Batch`, `take_along`: ≤ 256 values, 64 KiB). All I/O is refused in a check (`RuntimeServices::acting`).
