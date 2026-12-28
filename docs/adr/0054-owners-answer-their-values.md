# ADR 0054 — The owners of values answer their reads; the `~val` storage keeps raw puts only

**Status:** accepted (decided under ADR 0029's delegation, issue #254, owner priority 1) · 2026-12-03. Amends ADR 0029 decision 4 and the storage's role in ADR 0003, 0004 §21, 0006, 0014, 0016, 0036 and 0040.

## Context

`wyrmd` ran one Zenoh memory storage on `wy/**/~val`. It answered every plain `get` of a value (the stored part of `subscribe`, `load_value`, the historian's first row, `wyr`), and to do so it took every sample of every link, flow and peer site as one more subscriber.

The first run on a Raspberry Pi 4 (Cortex-A72 4 × 1.5 GHz, `docs/backlog.md` §14) found that a broker with the mock at 1000 points × 50 Hz and one subscriber took 172 % of a core. With the storage left out and nothing else changed, it took 64 %. Voluntary context switches fell from about 14 300/s to 360/s and involuntary ones from 6 600/s to 710/s. The profile with the storage on showed `StorageService::process_sample`, `MemoryStorage::put`, the storage's replication log and their share of `malloc`, routing and atomic reference counts (the A72 has no LSE atomics). On an Apple M4 Max the same switch moved nothing (34 % against 36 %): only the board shows this cost. Under load the mock skipped ticks, and the samples it never made were most of the "lost" figures of #254.

Every high-rate value already has an owner that holds its last sample. The link SDK writes each sample into its node tree (`NodeTree::set_last`) before the put, and could always answer a `get ~val` from it (`LinkConfig::answer_val`, used by `wyr sim --listen` and the tests). The links, the portable apps, process links, WASM links, the flow engine's `publish` nodes, broker storage (`storage/**`) and the peer nodes are all SDK hosts.

## Decision

1. `LinkConfig::answer_val` is on by default. Every SDK host answers a plain `get` of its values, one key or a wildcard, from the last value it put. A stopped link answers nothing, so its values are gone with it (principle 3: what is not declared does not exist).
2. The router keeps memory storages only for values that a raw put makes and that no tree holds:
   - `wy/<site>/sys/**/~val`: the admin's values (the admin keeps `answer_val` off) and the overlays `sys/overlays/<link>/~val` (ADR 0016);
   - `wy/<site>/dataflows/*/~val`: each flow's own state (its nodes are the engine's);
   - `wy/<site>/downstream/<id>/**/~val` for each external link of the registry: a responder of spec 05 need not answer `~val`. An external link built on the SDK answers too; both answers carry the same value, and a reader's `Latest` consolidation keeps the storage's (it has a timestamp).
3. The broker keeps no copy of another site's values. A read of `wy/<other>/…/~val` goes to that site, as every other read does.

## Consequences

- At 50 000 samples/s the broker on the board drops from 172 % to about 64 % of a core: the iteration 1 target (< 50 % of four cores) holds with room.
- The cost of a read moves from the storage to the owner. A wildcard read of a whole link walks its tree (about 12 µs and 39 allocations for the subscriber's read of 10 000 nodes, `docs/backlog.md` §14). `perf_b_wildcard` and the historian's group start measure it.
- A `~val` read past a link's value-read budget (`VAL_READ_SHARE`) gets no answer. The reader goes on with live samples, as after a read that timed out. Before, the storage answered it.
- Zenoh lets a query through to a process link when one access rule covers its whole key. The rule `values-out` covers a value read with a pattern above the link (`wy/<site>/downstream/**/~val`, ADR 0083, amended 2026-12-28).
- `PointPublisher::has_subscribers` no longer counts a storage. A driver with `poll_unsubscribed: false` now stops polling when nobody follows its points (ADR 0004 §21); the default (`true`) polls as before.
- An extended quality text (`qual` attachment) is not in a stored answer. It was not in the storage's answers either.
- The SDK's deletes of a removed node's `~val` stay: they tell live subscribers that the value is gone (`ValEvent::Removed`).

*If wrong:* a value read right after a link restarts comes with the link's first sample, not from a copy the broker kept. Turning the single `wy/**/~val` storage back on is one line in `crates/wyrmd/src/config.rs` (`val_storages`).
