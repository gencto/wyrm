# ADR 0014 — Embedded historian (`sys/history`)

**Status:** accepted (owner decision 2026-10-22: the history store is built into the broker, with statistics and actions in `sys`, as DSA's etsdb link; other historians stay possible as requester links). The store engine (redb, one file per day) is a proposal the owner can change. · 2026-10-22

## Context
- Zenoh's storage manager keeps `wy/**/~val` in the `memory` volume: the last value of each point, in RAM, lost on restart. It keeps no history.
- Zenoh volumes that persist or keep history (rocksdb, filesystem, influxdb) load only as dynamic `.so` plugins, which principle 2 forbids. Of them only influxdb keeps more than the last value, and it needs an external server.
- Spec 01/03/05 already define the read side: `get <point>/~val?history=<from>..<to>[&agg=&window=]` → CBOR array of `[t, v, q]`.
- The owner wants the historian of the DSA etsdb link (its nodes and functions, not its database) in the broker, and external historians as links that read through requester grants (ADR 0013; example `examples/links/requester`).

## Decision
- **Crate `wyrm-history`**: the store, the watch-group engine and the query folder. The admin hosts its nodes under `wy/<site>/sys/history`; its settings are control-plane state in the registry (`Registry::historian`, ops `PutWatchGroup`, `RemoveWatchGroup`, `AddWatch`, `SetWatchEnabled`, `RemoveWatch`, `SetHistoryOptions`, SCHEMA 12).
- **Store: redb** (pure Rust, ACID, no C/C++ toolchain; `~4.1`, held there on purpose: redb 4.2 and later (5.x too) write a table of a composite type with a classification byte that 4.1 panics on, and every new day file has tuple-keyed tables, so a newer redb would leave files an older broker cannot open after a trial that crosses midnight, a `rollback_update`, a downgrade or a history backup restored on an older broker; see the note of 2026-12-01), **one file per UTC day** in `data_dir/history/days/YYYY-MM-DD.redb`, plus `index.redb` (point key → series number). Row key `(series u32, t µs)`, value canonical CBOR `[v, q]`; a row with the same key replaces the old one. A day is the unit of retention: redb reuses freed pages but never shrinks a file, so purging by whole files is what gives the disk its space back. Page cache 8 MiB per file, at most 4 files open.
- **Engine** (DSA historian): watch groups with `Logging Type` None / Interval (the last value every `interval`, changed or not) / All Data (every update) / Point Change (value or quality changed), and `Buffer Flush Time` (rows wait in memory, then one transaction per day file). A watch follows `<key>/~val` on the broker's in-process session with `wyrm-client`'s `subscribe` (stored value first, then live). All Data and Point Change compare with the last stored row, so a restart or a router rebuild does not store the initial value twice. Pending rows are capped at 200 000 for all groups; more are dropped and counted. A row's time is the source's: a sample more than 5 minutes ahead of the broker's clock or more than 31 days back is dropped and counted, so a wrong clock cannot make day files that retention and Auto Purge never reach.
- **Rebuilds** (ADR 0006): the historian lives in `Control` and outlives a router rebuild; `attach` binds it to each new session, `detach` flushes the buffers before the old one closes. Samples published during the rebuild gap (about a second) are not recorded.
- **Watch paths**: one point each, `wy/<site>/downstream/<link>/…` or `wy/<site>/dataflows/<flow>/…` of this site or of a downstream site (its data arrives over the peer link); never `sys`, no wildcards. At most 64 groups and 10 000 watches.
- **Nodes** (lowercase keys, DSA display names):
  - `sys/history`: Rows Written, Writes Per Second, Rows Pending, Rows Dropped, Last Flush Duration, Database Size, Space Available, Series, Day Files, Oldest Day; writable Auto Purge (default on), Disk Space Remaining (MiB, default 1024), Retention Days (default 0 = keep); actions Add Watch Group, Purge {Timerange}.
  - `sys/history/<group>`: Logging Type, Interval, Buffer Flush Time; actions Edit, Add Watch Path {Path}, Delete {Purge}.
  - `sys/history/<group>/w<N>` (display = the point key): Enabled (writable), Start Date, End Date; actions Get History {Timerange, Interval, Rollup, Rows}, Purge {Timerange}, Unsubscribe, Unsubscribe and Purge. No Last Written Value (DSA has one): `sys` would republish point values to everyone who may read `sys`.
  - 2026-10-23 (backlog item 2): these nodes show their keys (`rows_written`, `auto_purge`, `logging_type`, `start_date`, …), no display names; actions and parameters keep theirs.
- **Get History** answers a table (array of records): raw rows `{time, value, quality}`; with an Interval or a Rollup one row per interval `{time, value}` (interval start, aligned to the range start). Rollups: none (first), and, or, avg, min, max, sum, first, last, count, delta; they skip `bad` samples. Timerange `<from>/<to>` (DSA) or `<from>..<to>` (spec 01), RFC 3339, empty end = now. At most 10 000 rows (1 000 by default).
- **Purging**: every minute, days older than Retention Days go, then, with Auto Purge, the oldest days while the disk has less free space than Disk Space Remaining. The current day is never deleted. Each deletion is logged and audited (`history_purge`); so are the Purge actions and every settings change (`history_group`, `history_watch`, `history_options`).
- **Access**: every action, Get History included, needs `config` on `sys/**`: the rows are point values, and a role with `read` on `sys` need not have `read` on the points. Through the gateway only the `admin` role reaches `sys/**` (ADR 0009). Reading history with the rights of the point itself comes with `~val?history=` on the point's own key (D2).

> **Store format:** superseded by ADR 0053 (column blocks in `history/v2`); the contracts of this ADR (nodes, actions, limits) stand, and "rows scanned" now counts samples decoded or block headers read.

## Consequences
- Principle 3 ("the broker owns only itself") gets one exception: the broker keeps time series of points it watches, by the owner's decision. The node tree and the last values are still owned by links and the memory storage.
- `data_dir/history` grows with the watches; Auto Purge and Retention Days bound it. It is not HMAC-protected like the registry (it is data, not control state); `wyrmd verify` does not check it.
- **Read path (D2, spec 0.1.10):** the historian answers `get <point>/~val?history=…` with a queryable on `wy/<site>/{downstream,dataflows}/**/~val` beside the memory storage; it ignores selectors without `history`/`since` and points it does not record, and answers one or more arrays (≤ 5000 rows each), errors as a status attachment. The storage still answers the same query with the last value (a map): `WyrmClient::history` keeps the arrays. Rights as `subscribe` (owner decision 2026-10-22): the session ACL on `~val`, no `history:read` token; the gateway's op `history` needs `read` on the point. Bounds: `limit` ≤ 100 000, 5 000 000 samples decoded or block headers read (ADR 0053) (refused beyond, never cut), 4 reads at a time. Clients: Rust `history`, `wyr values`, Dart `history` (gateway and FFI `wyrm_history`), explorer "View History" (chart and rows).
- The CLAUDE.md layout named `history/{rocksdb,influxdb}` as `HistoryStore` backends. RocksDB would bring a C++ build into every cross-compile for the ARM boards; InfluxDB is an external server and fits better as a requester link.

## Alternatives
- **Zenoh storage volumes** (rocksdb, influxdb): dynamic plugins only (principle 2); rocksdb keeps the last value only.
- **One redb file for everything**: simpler, but purging would not give the disk space back without a compaction that needs the space it frees.
- **Own append-only files per day** (as etsdb): no index per series, so reading one point scans all points of a day.
- **fjall** (LSM, pure Rust): younger; compaction runs in the background on the reference board.
- **External historian only** (a requester link): kept as an option (the recorder example), but the owner wants one in the broker.

## Note of 2026-12-01: redb stays at 4.1
Decided (ADR 0029): the store stays on redb `~4.1` until it can move with a one-way step. The reason is not the MSRV any more (the workspace needs Rust 1.97): it is the way back of the files on disk. `docs/operations.md` sets the rule that a version in its trial leaves on disk only what the version before it opens.

Measured with redb 4.1.0 and 5.0.0 on one file each (the table types of `wyrm-history`):
- **Forward is fine.** 5.0 opens and writes a file that 4.1 made; its existing tuple tables keep their old type names, and 4.1 opens the file again afterwards, also with a new `&str` table that 5.0 added.
- **Text and bytes are fine.** A file 5.0 makes with only `&str` and `&[u8]` tables (as `wyrm-storage` has) opens on 4.1.
- **Tuple tables break the way back.** A table of a composite type that 5.0 creates makes 4.1 panic (`unreachable!` in redb's `types.rs`) when it opens it. redb 4.2 and later write a new classification byte for composite types, so no later 4.x avoids it. `wyrm-history` creates such tables in every new day file (`tail`, `blocks`, `heads` keyed `(u32, u64)`; `changes`, `day_seq` with tuple values). A trial that crosses UTC midnight, a `rollback_update`, a downgrade by hand or a history backup restored on an older broker would start the old version on files it cannot open.

redb 5.0 itself changes only the encoding of `Option` of text, `bool` and `char` (no table here has one) and the file locking (one broker process holds the files, so it does not matter); its file format version is still 3.

Plan: move to the newest redb together with a history SCHEMA bump that the update machinery treats as a one-way step (it refuses the way back and the restore of such history on an older broker), in a slice of its own. The API changes are small: `docs/backlog.md` §15 names the four files.
