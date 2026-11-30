# ADR 0053 — History store in column blocks

**Status:** accepted (owner chose this path 2026-11-29, over a cache fix alone and over hourly summaries beside the rows; design approved 2026-11-30). Changes the store format of ADR 0014 and the journal form of ADR 0026; their contracts stay. · 2026-11-29

## Context

The historian keeps one redb row per sample: key `(series u32, t µs)`, value canonical CBOR `[v, q]`, and one journal entry `seq → (series, t)` per row (ADR 0026). A read walks the B-tree row by row, decodes each value into a `Value::Array` (one allocation per row) and folds it (`Folder`). Rollups are computed from raw rows every time.

Measured 2026-11-29 (spike `crates/wyrm-history/tests/read_cost.rs` as of commit `89653d4f`, which still holds the row-store measurement and the prototype codec; 10 points × 30 days × 1 Hz = 25.9 M rows, written as the engine writes them; Apple M4 Max, NVMe, OS cache warm; p50 of one series):

| Query | Rows | Rows today | Rows, 32 files open | Column blocks | Block headers only |
|---|---|---|---|---|---|
| raw, 1 h | 3 600 | 0.28 ms | 0.28 ms | 0.04 ms | — |
| raw, 1 day | 86 400 | 5.7 ms | 5.7 ms | 1.0 ms | — |
| avg / 1 min, 1 day | 86 400 | 6.0 ms | 5.9 ms | 0.65 ms | — |
| avg / 1 h, 7 days | 604 800 | 173 ms | 42 ms | 0.01 ms | < 0.05 ms |
| avg / 1 h, 30 days | 2.59 M | 795 ms | 179 ms | 1.3 ms | < 0.05 ms |
| the same, first query after open | 2.59 M | 700 ms | 366 ms | 2.3 ms | — |

On disk (after compaction, `du`): rows ≈ 94 B/sample, of which 27 B row data and B-tree, 20 B journal, the rest redb free space. Column blocks ≈ 10.6 B/sample (encoded 8.9 B). 10 points at 1 Hz for 30 days: 2.4 GB today, 270 MB in blocks.

The gains have three sources, measured apart: the open-file limit (`MAX_OPEN` 4) makes a read over more than 4 days about 4× slower; decoding columns instead of CBOR rows is 6–9× faster with almost no allocations; aggregates kept per block answer a rollup whose windows cover whole blocks without decoding anything. `MAX_SCAN` (5 M rows) refuses today any query over more than 58 days of a 1 Hz point.

There are no customer installations yet: the old format needs no migration.

## Decision

### Layout

The day files stay (one redb file per UTC day, retention by whole files, `index.redb` for series and `seq`, ADR 0014). Inside a day file:

| Table | Key | Value | Holds |
|---|---|---|---|
| `blocks` | `(series u32, span_start u64)` | encoded block | sealed samples |
| `heads` | `(series u32, span_start u64)` | block header | aggregates of each sealed block |
| `tail` | `(series u32, t u64)` | CBOR `[v, q]` (today's row) | samples not sealed yet |
| `journal` | `first_seq u64` | encoded journal block | sealed journal entries |
| `changes` | `seq u64` | `(series u32, t u64)` (today's) | journal entries not sealed yet |

`index.redb` gains `meta/format = 2`.

### Spans and blocks

- A **span** is 15 minutes of UTC time, aligned (`span_start = t - t % 15 min`). A block holds the samples of one series in one span. 15 minutes bounds the tail (below) and lets a window of 15 min, 30 min, 1 h, 1 day use headers when it is aligned; 4 headers per hour cost nothing to read.
- One block holds all samples of one series in one span, however many (1 Hz ≈ 8 KB, 50 Hz ≈ 400 KB). A span is never split into several blocks: the sum of a block is then the sum of its span, and `sum`/`avg` give the same bits before and after `seal` (amended 2026-11-30 while planning; the first draft split spans at 8192 samples, which made the sums of points above 9 Hz change in their last bits at `seal`).
- **Encoding** of a block: a fixed header, then columns.
  - Header: format byte, value kind, sample count, count of non-`bad` samples, first and last `t`, and for numeric kinds the first, last, min, max, sum of the non-`bad` values (as `Folder` folds them), and for `bool` the and/or of the non-`bad` values.
  - Time: first `t` in the header, then delta-of-delta, zigzag, LEB128.
  - Quality: runs `(code, length)`.
  - Values by kind, chosen per block: `float` (XOR with the previous value's bits, zero bytes trimmed on both ends; the control byte is `0` = same as the previous value, else `0x80 | lz<<4 | tz` followed by the `8 - lz - tz` significant bytes: the spike's byte was ambiguous), `int` (`Int`/`UInt` as i64 delta, zigzag, LEB128; a `UInt` above `i64::MAX` makes the block `cbor`), `bool` (bit set), `cbor` (each value as canonical CBOR, back to back) for `Str`, `Bytes`, `Array`, `Map`, `Null` and blocks of mixed kinds. The header holds `Folder`'s accumulator for every kind, so a block of mixed `Float`/`Int` values still answers numeric rollups from its header.
  - `heads` holds a copy of the header, so a rollup reads headers without loading blocks (the spike: 1.3 ms with headers inside the blocks, < 0.05 ms with a header table).
- Lossless against today's store: a block decodes to the rows `scan` returns today for the same writes, i.e. each value as it comes back from its canonical CBOR (`codec::value_to_vec` then `codec::from_slice`; a non-negative `Int` comes back as `UInt`, a float as the codec gives it back).

### Tail and sealing

- `Store::write(rows)` keeps its contract (one transaction per day file, a row with the same `(series, t)` replaces the stored one and takes a new `seq`). It writes each row into `tail` and its entry into `changes`, as today. Durability is the same as today: a row is on disk after the flush that wrote it (`Buffer Flush Time`, default 5 s).
- `Store::seal(now)` turns tail rows into blocks: for each series, the tail rows of every span that ended before `now - SEAL_GRACE` (1 min) are merged with the span's existing blocks (a tail row replaces a block sample with the same `t`), encoded, written to `blocks` and `heads`, and removed from `tail`, in one transaction per day file. A run seals at most a bounded amount of work (`SEAL_BUDGET` rows) and reports whether work is left. The engine calls it after each flush and once a minute; standby and restore call it after their writes.
- A late row (up to 31 days back, ADR 0014) goes to its day's tail like any other and is sealed with its span's block by the next `seal`: the block is rewritten whole.
- `seal` never loses or reorders a row: a crash before its commit leaves the tail as it was.

### Journal

- The contract of ADR 0026 stays exactly: every written row has its own `seq`; `changes(after, limit, want)` answers rows with `seq > after` in `seq` order, the value read being the row's current one (as today); `next` covers every entry looked at; numbers are reserved in blocks in `index.redb`; each day file records its `seq` range.
- New: `seal` also packs a day file's `changes` entries into journal blocks of 4096 entries, lowest numbers first (the rest stays in `changes` until the day has ended, then is packed whole): key = first `seq`; the block starts with a format byte (1; a block of another format is refused as corrupt, so a newer broker's journal block is never misread; added by the final review, M3, before any data existed), then its header holds the count, the first `seq` and the last `seq`; the body then holds, for each entry the `seq` (LEB128 delta from the previous one: the numbers of one day file are not contiguous, since `seq` is one counter for the store and late rows go to older days), the series (LEB128) and `t` (zigzag LEB128 delta from the previous entry's `t`; entries of one flush have almost the same `t`). Expected ≈ 4–5 B per entry instead of 20.
- `changes` reads journal blocks and tail entries in `seq` order, and fetches each row's value from the tail or from its block; within one call a decoded block is kept for the next rows of the same block.
- The standby's history replication (`history/<after>/<max>`, ADR 0036 stage C) and sinks keep reading `Store::changes`: nothing changes for them.

### Reads

- `scan(series, from, to, f)` and `edge` keep their signatures and answer the same rows: they decode the blocks that meet the range and merge the series' tail rows (tail wins on equal `t`), in time order. Content that does not decode is passed over (see the rulings below).
- New `Store::fold(series, from, to, interval, rollup, limit) -> Vec<Out>`: the same answer as `scan` + `Folder`, bit for bit. A block whose samples all fall in one window and inside `[from, to]`, and whose span has no tail rows, is folded from its header without decoding; any other block is decoded. `Historian::query` and Get History use it.
- **One order of addition.** `sum`, `avg` (and so `delta` too) add in one order on every path: the non-`bad` values of each span in time order into a span sum, then the span sums of a window in time order. `Folder` does the same for rows it gets from `scan` (it starts a new span sum when a row's span changes), and the block header's sum is the span sum. So a query answers the same bits before and after `seal`. This changes today's `Folder` sums in their last bits; nobody stores them.
- The header path needs no alignment from the caller. The test is per block: a window of 1 h starting at 10:17:23 covers three whole blocks and two partial ones, so it decodes at most two blocks per window boundary and folds the rest from headers. Windows shorter than two spans (1 min, 5 min, 15 min not aligned) decode their blocks; that path is still the 6–9× of the decoding. No client change is needed (Studio's steps, `load_history`, `wyrm-agent`, MCP send what they send today); a `from` aligned to 15 min only saves the edge blocks.
- The header carries what `Folder` needs for every rollup it can answer from a block: for numbers first/last/min/max/sum and and/or of `truthy`; for `bool` also their numeric forms (0/1); `first`/`last` keep their `Value` kind (an `Int` block's first is an `Int`). The exact fields are the builder's, with the rule: header path and decode path give equal answers.
- `MAX_SCAN` bounds decoded samples, with each header-only block counted as 1. A year of 1 Hz at an interval of 1 h is then about 35 000 headers, not 31.5 M rows.
- Open files: the measurement of the spike shows the cost of reopening day files with a cold cache. The builder measures reads over 30 and 365 days with block files and sets `MAX_OPEN` and the page cache per file from that, within the 2 GB board (ADR 0014's 8 MiB × 4 was the budget; it is now 40 × 1.5 MiB, see Consequences).

### Other users of the store

- `purge(series, from, to)`: whole day files as today; inside a day, the affected blocks are decoded, cut and rewritten (a block emptied is removed), tail rows deleted as today.
- `drop_oldest_day`, `count_changes`, `copy_day`, `copy_index`, `day_bytes`, `series_under`, sink cursors: same behaviour on the new tables.
- Backups (`.wyrm-backup` section `history`) copy the `v2/` day files and index as they are; their places (`place_of`) move under `history/v2/`. A backup whose history files are of the old format (paths `history/days/…`, `history/index.redb`) is refused for the `history` section with a clear message (`history_format`); the other sections restore. The standby's replication of history sends rows, so it does not depend on the format.
- `restore.rs` writes rows through `Store::write`, then `seal`.

### The old format

- The new store lives in `data_dir/history/v2/` (`index.redb`, `days/`). A binary of the old format opens `data_dir/history/index.redb` and `days/` and never sees `v2/`; the new one never reads the old files. No conversion, and the two never write into each other's files.
- The new binary deletes the old files (`history/index.redb`, `history/days/`) at start, with a log line and an audit record (`history_format_reset`), but not while an update of the broker is on trial (`update.json` says `trial`, ADR 0048): a rollback then finds its old history as it left it. The first start after the update is confirmed deletes them. Data recorded by the new binary during a trial that is rolled back stays in `v2/` and is used again by the next new-format start; data recorded by an old binary after a rollback is deleted with the old files by the next new-format start.
- A check that must not change a store (`restore_check`, `restore_broker.rs`) opens it with a mode that refuses an old or unknown format (`history_format`) instead of starting an empty one.

### What does not change

Spec 01/03/05 (the `~val?history=` read, `agg`, `window`), the historian's nodes and actions, the sink feed `next {after, max}`, standby replication's wire form, `Folder`'s answers. No fixture changes.

## Consequences

- Measured on the built code (2026-11-30, Apple M4 Max, load 2, release, the data of the Context; `docs/backlog.md` §14): raw 1 h 0.16 ms (before 0.28), raw 1 day 1.9 ms (5.7), avg / 1 min over 1 day 1.6 ms (6.0), avg / 1 h over 7 days 0.17 ms (173 ms with 4 files open, 42 with 32), avg / 1 h over 30 days 0.7–1.0 ms (795 ms with 4 files open, 179 with 32; 0.69 ms in one run, 1.03 ms in the final one), the first query after open 125 ms (700 with 4 files open, 366 with 32). A year of 1 Hz at an interval of 1 h answers in 6.3 s (before: refused), opened file by file; it is not held open (open item below). The raw reads are 3× faster than the row store, less than the spike's 5–7× (the product decodes every value into a `Value` and merges the tail; the spike decoded into plain arrays).
- The open-file limit decides the long reads: with `MAX_OPEN` 4, 8 and 16 the 30-day query took 510 ms; with 32 or 64, 0.7–1.0 ms. The sweep changed the cache with `MAX_OPEN` (8, 8, 4, 2, 1 MiB for 4, 8, 16, 32, 64 files), so the times follow `MAX_OPEN`; the cache alone was not varied. `MAX_OPEN` is 40 and the cache 1.5 MiB per file (60 MiB in all, within the 2 GB board's 64 MiB).
- Why a day file costs about 17 ms to open (Task 11, same machine; `.superpowers/sdd/2026-11-30-history-column-blocks/task-11-report.md`): not a redb repair but the syncs of a writable handle. Its open writes and syncs the header (≈ 4.2 ms); its drop commits the allocator state in a quick-repair commit and closes the file (≈ 12.5 ms); a read-only handle opens in 0.03 ms. So the 365-day avg / 1 h query (365 opens) stays at about 6.3 s. **Open item:** reads through read-only handles; not done because their shared file lock conflicts with a write or a seal of that day (backlog §14).
- Disk use: stored bytes per sample are blocks 9.1, heads 0.14, journal 5.0 (≈ 14, as expected); the allocated file is 37.7 B per sample as the engine leaves it, 21.7 B after a redb compaction, against ≈ 94 B for the row store. Redb keeps the pages that the tail and the unpacked journal freed at each seal; the broker does not compact day files today (open item: compact closed day files, backlog §14).
- Writes now cost a second write per sample (tail, then block at `seal`), plus a block rewrite per late row. The tail holds at most about 16 minutes of data per series, plus late rows.
- No client changes: the header path works per block, whatever `from` is.
- During a trial of a broker update the old and new history both stay on disk.
- Better value encodings (decimal-scaled values stored as integers, about 3–5 B/sample instead of 6–7 for two-decimal sensor values) are left for later; the format byte allows them.

### Rulings taken during the build (2026-11-30)

- Undecodable tail rows and undecodable blocks are kept and skipped when read: `seal` leaves them as they are, and `scan`, `fold`, `edge` and `changes` pass over them (one warning per call) and go on; a journal block that does not decode is the exception: `changes` stops at it (its entries are unknown). A head that does not decode has its block decoded in its place; a head without its block, or a block that does not decode, is passed over (it counts 1 toward `MAX_SCAN`), never folded from its head then; `edge` reads the next block inward, the tail or the next day. A span that keeps such a tail row is decoded on read, never folded from its header (final review C1).
- Accepted difference (final review C1): a block that the header path folds is not read, so a span whose head decodes and whose block does not (or is gone) is folded from its head where it can stand for the block, while `scan` skips that span. The head was computed from the samples when they were written, so the aggregate is right; making `fold` read each block to check it would undo the header path.
- An explicit purge or retention deletes what its range covers, decodable or not: tail rows in the range, a block whose whole span (or whose head) lies in the range unread, a whole day file. A block that a purge only cuts and that does not decode is kept.
- Nothing bounds the size of one span: a span of one point is sealed whole, in memory. Measured peak heap of one seal (2026-11-30, `tests/seal_peak.rs`, final review M7): 0.1 MiB at 1 Hz, 1.7 MiB at 10 Hz, 11.2 MiB at 100 Hz, 102 MiB at 1 kHz (120–200 B per sample). The documented maximum is 100 Hz per point (`docs/history.md` §5); no limit in code now.
- A count error never blocks a deletion: purge and retention remove a block or a day whatever its count says.
- A span, and a journal block, is never split by the seal budget: `SEAL_BUDGET` (200 000 rows) is checked between spans and journal blocks, so the last one may pass it and the first one is done whatever its size. `seal` reports `more` when work is left.
- `seal` visits only the days that may have work, kept in the table `DUE` of `index.redb` (`day → ()`): `write` adds each day it writes in its index transaction; `seal`, `purge` and `remove_day` remove a day after their own commits; `copy_index` does not copy it but writes it with every day the copy has a range of (final review M4: a day due with nothing to do is allowed, a day with work is never missing). `Store::open` reads the table and opens no day file: 504 ms → 8.0 ms with 30 day files, 6 170 ms → 8.1 ms with 365 (Task 11); a store restored from a backup opens in 10 ms with 365 days, and its first seal visits each of them once (7.3 s on the M4, in the historian's blocking task, no longer at broker start; the next seal 0 ms). A store without the table (a development store from before this change) is scanned once at open, day file by day file (606 ms with 30 files, 7.1 s with 365), and the table is then written. Any future writer of format 2 must keep `DUE`: a day with a tail or journal entry that is not in it is never sealed.
- An error while sealing one day does not stop the later days: the others are sealed, the first error is reported.
- A `replace` restore whose `history` section is of the old format skips that section and restores the others (`history_format` in its notes); `history` alone is refused.

## Non-goals

- Converting existing stores; reading old-format backups.
- Aggregates finer than a block (per minute) inside a header.
- Compression on top of the encoding (zstd, LZ4).
- Changing retention, sinks, Get History limits or the spec.

## Alternatives

- **Cache fix only** (`MAX_OPEN`, direct CBOR decode): ≈ 4× on long ranges, no disk gain. Kept inside this ADR as the open-files measurement.
- **Hourly summaries beside the rows**: the same header-path gain for aligned trends, rows and journal unchanged; no gain for raw reads, no disk gain. Not chosen by the owner.
- **Blocks of one hour**: better compression, but the tail holds up to an hour per series, and 15-min windows cannot use headers.
- **A journal entry per block instead of per row**: the feed contract (`next` covers every number up to it) would need rows in `seq` order across interleaved blocks; per-row numbers in packed journal blocks keep the contract with ≈ 4–5 B per entry.
- **Another engine (fjall, own files)**: ADR 0014's reasons stand.

## Left to the builder

Names of constants and their values within the ranges above (`SEAL_GRACE`, `SEAL_BUDGET`, journal block size); the header's exact byte layout; how `seal` splits its work across calls; the test plan (the spike's checks become tests: round trip of every value kind, `fold` = `scan` + `Folder` on recorded data, `changes` across tail and sealed journal, late rows, purge inside a block, crash between write and seal); the perf group `history` in `tool/perf.sh` with the spike's table, before and after.
