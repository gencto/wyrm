# crates/wyrm-wasm-host

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

Wasmtime component host: WIT wyrm:flow/node + wyrm:link/point, no imports, fuel/memory/time limits (ADR 0010); world `wyrm:app` (`wit/app/app.wit` 0.1.0 frozen, `wit/app2/app.wit` 0.2.0 with `list`/`on-list` frozen, `wit/app3/app.wit` 0.3.0 with `tls-connect`/`tls-upgrade`/`random-bytes` (≤ 1024) on the same services as native; 0.3.0 told by its `wyrm:app/host@0.3.0` import; `wit/app4` 0.4.0 (ADR 0086): `wyrm:io` clock, udp and serial (`wit/app4/deps/io/io.wit`, host side `src/io.rs`), `watch`/`on-ready`, `on-check`, `on-values` (`max-values`, asked before `start`), told by its host import or `on-ready`; all four run; no other import), `component_imports` (what the install compares with the manifest), `component_world`, `app_version` (ADR 0023, 0025, 0030)

## The world for drivers

`wit/driver` (`wyrm:driver@0.1.0`, ADR 0086) and `src/driver.rs`: `DriverRunner` runs one instance of a framework driver. The clock of the operation (`Op.end`) and the clock of the guest (`call_ms`, armed again after each host call) are apart. After a cut, and in the pure calls (`describe`, `check`, `convert`), the guest has `call_ms` in all. `Signal` tells a running call to end: `cut(seq)` in any call, `ask(seq)` only in `idle`; a call sees only its own number. `FrameworkWorld::IMPORTS` is what the host serves; a new interface goes there with its grants, never alone. `wit/driver/deps/io/io.wit` is the text of `wit/app4/deps/io/io.wit` (a test compares them).

The module `driver`, its re-exports and `check_framework_imports` are `#[cfg(unix)]` (`poll` over descriptors, a pair of local sockets; `rustix` is a unix dependency). The broker is not built for Windows, but `wyrm-mcp` is (the Claude Desktop package) and gets this crate through `wyrm-flow`: what `wyrm-flow` uses (`Host`, `NodeWorld`, `FlowNode`, `Slot`, `Limits`, the code cache) must build for `x86_64-pc-windows-msvc` (CI job `mcp-windows`). No stub stands in for a driver there.

## Iteration 8

Iteration 8 (first version): `wyrm-wasm-host` and the flow node `wasm` (`put_artifact`, content-addressed artifacts, hot load by deploy). Profiles (`pub/**`, spec 0.1.2) served by the admin, inherited in the SDK (`expand=true`, `has_override`).

Sockets of a driver (ADR 0086 step 3): `src/driver.rs` only moves the calls to a `DriverIo`, which the embedder gives with `DriverRunner::set_io` for the time of one open connection; without it every call is refused. The grants are the embedder's (`links/wasm/src/driver/net.rs`). `src/driver/wake.rs` waits for the sockets and for the `Signal` together.

Serial ports (step 4) and TCP connections (step 5) of a driver go the same way: `DriverIo::serial_*` and `tcp_*`, refused without an open connection. What waits in a `DriverIo` takes a `Pause` and asks it, or a cut is not seen.

The end of a guest's time is `src/deadline.rs`: the thread `wyrm-wasm-epoch` sleeps until the first deadline of a store, and raises the epoch only then. There is no fixed tick. So whatever runs a guest calls `Deadline::set` before and `rest` after, and a host call that waits does `rest` before the wait. A new import goes through the same wrapper (`driver.rs`), or the thread wakes for nothing.

Compiled code: `Host::load` looks in memory, then in the `CacheSlot` (`crates/wyrm-wasm-cache`), then compiles, one turn per SHA-256. What came from disk passes the same check of its imports. Only what was accepted is kept. `Host::compiles()` tells a test whether the code came from the cache.

## Data from a component

It is decoded only through a `DecodeBudget`. The arguments of an app's host calls share the budget in `Ctx`, which `arm` renews before each call (`Ctx::decode`); one over it fails the event with `resource_exhausted`, as too many commands do. An app's error goes through `app_error`. The caller decodes what a call returns, with a budget of its own.
