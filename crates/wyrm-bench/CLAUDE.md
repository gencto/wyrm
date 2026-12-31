# crates/wyrm-bench

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## Iteration 1 and its measurements

Iteration 1 (2026-10-20): raw-layer steps 1, 2–6 done plus wiki items `rest` plugin (profile `dev` and loopback only: it runs inside the router, so the ACL does not see it) and Advanced Pub/Sub (zenoh-ext 1.10.1: `cfg.qos >= 2` → AdvancedPublisher cache, `subscribe_reliable`, feature `advanced`). Open: step 1b driver framework (ADR 0004) and porting `mock`/`modbus` onto it. Measured on Apple M4 Max (ARM64), loopback, release: list of 1000 children p99 0.57 ms; 50k samples/s at ~17 % of one core; one-point subscribe p99 1.2 ms under 50k/s. Missing: LAN run on the reference board (4-core ARM64, 2 GB).

## Later iterations

Later iterations (see wiki 07 План): 2 control-plane, 3 flow, 4 two brokers, 5 security, 6 connectors, 7 Dart/Flutter, 8 WASM, 9 platform (cloud profile, MCP, agent, dev CLI).

## When iteration 1 is done

Iteration 1 is done when `wyr bench` prints numbers on ARM64 against targets in the wiki (subscribe p99 < 2 ms LAN, list 1000 < 50 ms, 50k samples/s < 50 % CPU on 4 cores).

## The counting allocator

`Counting` counts for the process (`Allocs::read`) and for each thread (`Allocs::thread`). A test that states what its own work holds or allocates reads its thread: libtest allocates on its main thread right after it spawns a test, so a process count taken in the first moments of a test has those bytes now and then. A bench that measures work on many threads (a runtime) reads the process.
