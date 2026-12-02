# History store in column blocks — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the one-row-per-sample layout inside the historian's day files with 15-minute column blocks plus a header table, keep every public contract of `wyrm_history::Store`, and make long-range rollups answer from headers.

**Architecture:** New samples land in a `tail` table (today's row format) with their journal entry in `changes`, exactly as today. `Store::seal(now)` moves each finished 15-min span of a series into one encoded block (`blocks`) with its aggregates (`heads`), and packs journal entries into `journal` blocks. Reads merge blocks and tail; `Store::fold` folds whole blocks from their headers. The store moves to `data_dir/history/v2/`.

**Tech Stack:** Rust (MSRV of the workspace), redb `~4.1`, minicbor through `wyrm_core::codec`, `wyrm-bench` for measurements.

**Spec:** `docs/adr/0053-history-column-blocks.md` (read it whole first). Contracts that stay: ADR 0014 (store, retention), ADR 0026 (journal, sinks). Measurement and prototype codec: `crates/wyrm-history/tests/read_cost.rs`.

## Global Constraints

- `cargo fmt`, `cargo +1.99.0 clippy --workspace --all-targets --all-features -- -D warnings`, `python3 tool/check_rust_rules.py` pass after every task; rule counts only go down (`docs/rust-rules.md`: no `unwrap`/`expect`/`as` casts in product code, typed errors, `// SAFETY:` per unsafe op).
- One codec: header fields as canonical CBOR through `wyrm_core::codec`; block columns are a disk format of this crate only (LEB128, zigzag, XOR), never on the wire. No new dependency.
- Span = 15 min UTC, aligned: `span_start(t) = t - t % SPAN_US`, `SPAN_US = 900_000_000`. One block per series per span, never split.
- `SEAL_GRACE` = 60 s. Journal block = 4096 entries.
- Store directory: `<history dir>/v2/` holding `index.redb` and `days/YYYY-MM-DD.redb`; `index.redb` table `meta` key `"format"` = 2.
- Every existing public signature of `Store` stays: `open`, `write`, `scan`, `read`, `edge`, `changes`, `count_changes`, `purge`, `drop_oldest_day`, `copy_day`, `copy_index`, `day_bytes`, `size_bytes`, `days`, `series_*`, sink cursor functions. Their answers stay equal to today's for the same writes.
- Code, comments, commits in English. Commit each task straight to `main` and push (owner rule), with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Test commands: `cargo test -p wyrm-history`; `cargo test -p wyrm-admin` (history, backups, restore, replication); `cargo test -p wyrmd --test e2e_history_grants` (holds `history_records_and_answers`) and `cargo test -p wyrmd --test e2e_standby` (holds `standby_follows_history`).

## Review Focus

1. A late row (hours or days back) into a span that is already sealed while a sink lags: the sink gets the new value under its new `seq`, in `seq` order, and a `scan` shows one row at that `t`, not two. → Task 5 test `late_row_rewrites_its_block`, Task 6 test `a_late_row_after_sealing_comes_again_in_the_feed`.
2. A query whose range covers both sealed spans and the current span, with a tail row at the same `t` as a block sample (replacement before seal): tail wins, no duplicate, time order kept. → Task 5 test `tail_wins_over_block_on_equal_t`.
3. A crash (drop of the store without commit) in the middle of `seal`: nothing lost, nothing doubled after reopen. → Task 5 test `a_seal_that_does_not_commit_changes_nothing`.
4. Points whose values are not floats (bool, negative and large ints, `UInt` above `i64::MAX`, strings, maps, a span of mixed kinds, `Null`): `scan` answers exactly what today's store answered. → Task 1 test `every_kind_round_trips_like_cbor`, Task 5 test `scan_after_seal_equals_scan_before`.
5. A broker start with an old-format store while its update is on trial, then after confirmation: kept, then deleted; the old binary's files are never touched by writes of the new one. → Task 9 tests.

---

### Task 1: Block codec

**Files:**
- Create: `crates/wyrm-history/src/block.rs`
- Modify: `crates/wyrm-history/src/lib.rs` (add `pub mod block;`), `crates/wyrm-history/src/rollup.rs` (make `Acc` usable by the header, see Interfaces)
- Test: unit tests in `block.rs`

**Interfaces:**
- Produces:
  - `pub const SPAN_US: u64`, `pub fn span_start(t: u64) -> u64`
  - `pub enum Kind { Float, Int, Bool, Cbor }` (chosen per block: all values of one kind, else `Cbor`; `Int` holds `Int` and `UInt ≤ i64::MAX`)
  - `pub struct Head { pub n: u32, pub t_first: u64, pub t_last: u64, pub kind: Kind, pub acc: crate::rollup::Acc }` — `acc` is `Folder`'s accumulator after adding every non-`bad` sample of the block in time order from empty (one span).
  - `pub fn encode(rows: &[Row]) -> Result<(Vec<u8>, Head), BlockError>` (rows in time order, distinct `t`, all in one span, non-empty)
  - `pub fn decode(bytes: &[u8], out: &mut Vec<Row>) -> Result<(), BlockError>` (clears `out`)
  - `pub fn encode_head(h: &Head) -> Vec<u8>`, `pub fn decode_head(bytes: &[u8]) -> Result<Head, BlockError>` (canonical CBOR array)
  - `pub enum BlockError` (thiserror; `Corrupt(&'static str)`), mapped into `store::Error::Db` by callers.
  - In `rollup.rs`: `pub(crate) struct Acc` becomes `pub struct Acc` with `Clone`, `Default`, `PartialEq`, CBOR encode/decode (minicbor derive with integer keys, as elsewhere in the workspace), and `pub fn merge_span(&mut self, block: &Acc)` (Task 3 defines its arithmetic; here only the type and its codec).

- [ ] **Step 1: Write the failing tests** in `block.rs`:
  - `every_kind_round_trips_like_cbor`: for each set — floats with noise at 2 decimals, `-0.0`, `f64::NAN`, ±∞; ints `-5, 0, 7, i64::MIN`; `UInt(u64::MAX)`; bools; `Str`, `Bytes`, `Array`, `Map`, `Null`; one mixed set (`Float`, `Str`, `Bool`) — build `Row`s at 1 s steps with a 0–5 ms jitter and qualities `Good`/`Uncertain`/`Bad` in runs; `decode(encode(rows))` must equal the rows each mapped through `codec::from_slice(&codec::value_to_vec(v))` (the reference = what today's store returns).
  - `kind_is_chosen_per_block`: all floats → `Float`; ints incl. `UInt(5)` → `Int`; `UInt(u64::MAX)` with ints → `Cbor`; bools → `Bool`; mixed → `Cbor`.
  - `head_matches_folder`: for each set, `Head.acc` equals the `Acc` you get by adding the non-`bad` decoded values one by one; `n`, `t_first`, `t_last` exact.
  - `a_float_block_is_small`: the spike's sensor data, one span at 1 Hz (900 rows) → `encode(..).0.len() / 900` ≤ 10 bytes.
  - `corrupt_bytes_are_an_error_not_a_panic`: every prefix of a valid block and a block with a flipped kind byte → `Err`, never a panic.
- [ ] **Step 2:** `cargo test -p wyrm-history block::` — FAIL (module missing).
- [ ] **Step 3: Implement** `block.rs`. Layout: `[format u8 = 1][head length LEB128][head CBOR][time column][quality runs][value column]`. Time: delta-of-delta zigzag LEB128 after `t_first`. Quality: runs `(code, LEB128 length)`. Values: `Float` XOR with zero-byte trimming (the spike's `encode_block`/`decode_block`), `Int` i64 delta zigzag LEB128 (decoded as `Int` when negative, `UInt` otherwise), `Bool` bit set, `Cbor` each value's `codec::value_to_vec` back to back. Floats go through the CBOR reference before encoding (store what today's store would return). Bounds checks on every read; no indexing that can panic.
- [ ] **Step 4:** `cargo test -p wyrm-history block::` — PASS.
- [ ] **Step 5: Commit** `history: block codec for ADR 0053 (columns, header with Folder's accumulator)`.

### Task 2: Journal block codec

**Files:**
- Create: `crates/wyrm-history/src/jblock.rs`; Modify: `lib.rs` (`mod jblock;`, crate-private)
- Test: unit tests in `jblock.rs`

**Interfaces:**
- Produces: `pub(crate) fn encode(entries: &[(u64, u32, u64)]) -> Vec<u8>` (`(seq, series, t)`, strictly increasing `seq`, 1..=4096 entries); `pub(crate) fn decode(bytes: &[u8], out: &mut Vec<(u64, u32, u64)>) -> Result<(), BlockError>`; `pub(crate) fn last_seq(bytes: &[u8]) -> Result<u64, BlockError>` (reads the header only); `pub(crate) const JOURNAL_BLOCK: usize = 4096`.

- [ ] **Step 1: Tests:** `round_trip` (4096 entries of 10 series per flush, `seq` with gaps from other days, `t` jumping back a day for a late row); `small_entries` (the 10-series-per-flush case ≤ 5 B per entry); `last_seq_without_decoding`; `corrupt_is_an_error`.
- [ ] **Step 2:** run, FAIL. **Step 3:** implement: `[count LEB128][first seq u64 LE][last seq u64 LE]` then per entry `seq` delta LEB128, series LEB128, `t` zigzag delta from previous entry's `t` (first entry: delta from 0). **Step 4:** PASS. **Step 5: Commit** `history: journal block codec (ADR 0053)`.

### Task 3: One order of addition in `Folder`

**Files:**
- Modify: `crates/wyrm-history/src/rollup.rs`
- Test: unit tests in `rollup.rs`

**Interfaces:**
- Consumes: `block::span_start` (Task 1).
- Produces: `Acc` keeps closed-span sum `sum`, the open span `span: Option<u64>` and its `span_sum`; `Acc::add(&mut self, v: &Value, t: u64)` closes the open span (`sum += span_sum`) when `span_start(t)` changes; `Acc::merge_span(&mut self, block: &Acc)` closes the open span, then adds the block's whole span sum as one closed partial and merges first/last/min/max/nums/count/and/or as if its samples came next. `Folder::push_head(&mut self, head: &block::Head) -> bool` folds a whole block that lies in one window (caller guarantees it), returns `false` when full. `value(Sum|Avg|Delta)` uses `sum + span_sum`.

- [ ] **Step 1: Tests:** `sum_is_per_span_then_in_order` (values across 3 spans; expected built by hand as `((s1) + s2) + s3` with each `sN` a sequential sum); `push_head_equals_pushing_its_rows` for every rollup (`None` excluded) on the Task 1 data sets, comparing `finish()` outputs with `==` (bit-exact); existing tests in `rollup.rs` still pass.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** `cargo test -p wyrm-history` PASS. **Step 5: Commit** `history: Folder adds per span, folds a block from its header`.

### Task 4: Store v2 layout, tail and format

**Files:**
- Modify: `crates/wyrm-history/src/store.rs`, `crates/wyrm-history/src/engine.rs` (nothing but paths if needed)
- Test: `store.rs` unit tests, `crates/wyrm-history/tests/engine.rs`

**Interfaces:**
- Produces:
  - Table definitions: `TAIL: (u32, u64) → &[u8]` named `"tail"` (today's `ROWS` renamed), `CHANGES` unchanged, `BLOCKS`/`HEADS: (u32, u64) → &[u8]` (`"blocks"`, `"heads"`, key `(series, span_start)`), `JOURNAL: u64 → &[u8]` (`"journal"`, key first `seq`).
  - `Store::open(dir)` keeps its signature; it works in `dir.join("v2")`, writes `meta/format = 2` on create, refuses another value with `Error::Format(u64)`.
  - `pub fn open_existing(dir: &Path) -> Result<Store>`: like `open` but `Error::Format(0)` when `v2/index.redb` is missing or has no format (never creates).
  - `pub fn old_format_present(dir: &Path) -> bool` and `pub fn remove_old_format(dir: &Path) -> std::io::Result<bool>` (old `index.redb` and `days/` directly under `dir`; `true` = something removed).
  - New variant `Error::Format(u64)`, text `history store: format {0}, this broker reads format 2`.
- [ ] **Step 1: Tests:** `opens_in_v2_and_records_the_format`; `refuses_another_format`; `open_existing_refuses_an_empty_dir_and_an_old_store` (an old store = files made by writing an old `index.redb`/`days/` layout by hand with the old table names); `old_format_is_found_and_removed_without_touching_v2`; all existing `store.rs` tests pass unchanged (they test through the public API, now on `tail`).
- [ ] **Step 2:** FAIL. **Step 3:** implement (rename `ROWS` → `TAIL` everywhere; `self.dir` = the `v2` dir; `copy_day` and `rows_in` copy/count `tail` for now — Task 8 adds the other tables). **Step 4:** `cargo test -p wyrm-history` PASS. **Step 5: Commit** `history: store format 2 in history/v2 (ADR 0053)`.

### Task 5: `seal` and reads over blocks + tail

**Files:**
- Modify: `crates/wyrm-history/src/store.rs` (if it passes ~1500 lines, move block reading/writing into `crates/wyrm-history/src/store/blocks.rs` as a submodule; pure moves stay verbatim)
- Test: `store.rs` unit tests

**Interfaces:**
- Consumes: Task 1 `block::{encode, decode, encode_head, decode_head, span_start, SPAN_US}`.
- Produces:
  - `pub fn seal(&self, now: u64, budget: usize) -> Result<SealReport>`; `pub struct SealReport { pub spans: u64, pub rows: u64, pub more: bool }`. Seals spans with `span_start + SPAN_US + SEAL_GRACE_US <= now`, across all day files, oldest day first; at most `budget` tail rows per call; one write transaction per day file (blocks, heads, tail removals together). Merge rule: decode the existing block of the span if any, overlay tail rows (tail wins on equal `t`), encode one block.
  - `scan`, `read`, `edge` keep signatures; they read `blocks` for spans meeting `[from, to]` and the tail range, merged in time order, tail winning on equal `t`.
  - `pub const SEAL_GRACE_US: u64 = 60_000_000`.
- [ ] **Step 1: Tests:**
  - `scan_after_seal_equals_scan_before`: write 3 days × 3 series of the Task 1 data sets (floats, ints, strings, mixed) at 1 Hz in 10-min batches; `scan` all; `seal(far future, usize::MAX)`; `scan` again → identical `Vec<Row>`; `edge` both ends identical.
  - `seal_respects_grace`: a span ending 30 s before `now` stays in tail, one ending 61 s before is sealed (`SealReport.spans`).
  - `seal_respects_budget`: budget 1000 over 10 000 tail rows → `more == true` until done; result equals one unlimited seal.
  - `late_row_rewrites_its_block`: seal, write one row 2 h back at a new `t` and one at an existing `t`; `scan` shows the new one and the replaced value before and after the next seal; block count unchanged.
  - `tail_wins_over_block_on_equal_t`.
  - `a_seal_that_does_not_commit_changes_nothing`: inject a failure after the day transaction is built (a `#[cfg(test)]` hook that returns `Err` before `commit`), reopen, `scan` equals before.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS. **Step 5: Commit** `history: seal finished spans into blocks; reads merge blocks and tail`.

### Task 6: Journal sealing and `changes`

**Files:**
- Modify: `crates/wyrm-history/src/store.rs` (or `store/journal.rs`)
- Test: `store.rs` unit tests; `crates/wyrm-admin` sink tests run unchanged

**Interfaces:**
- Consumes: Task 2 `jblock`, Task 5 block reads.
- Produces: `seal` also packs, per day file, the lowest 4096 `changes` entries into one `journal` block while ≥ 4096 remain, and all of them once the day is older than `now`'s day; same transaction as that day's block writes. `changes(after, limit, want)` and `count_changes(day, after, want)` keep signature and answers: they read `journal` blocks whose last `seq` > `after` and the `changes` range, in `seq` order, and fetch values from tail or block (one decoded block kept per call for consecutive rows of the same `(series, span)`); `ChangeLimit.bytes` counts each row's value as its canonical CBOR length (today's measure).
- [ ] **Step 1: Tests:**
  - `changes_are_the_same_before_and_after_seal`: the Task 5 data; read the whole feed with `ChangeLimit { rows: 500, bytes: 64 KiB }` from 0 following `next` before seal and after seal (plus after a second write and seal) → identical sequences of `(seq, series, row)` and identical `next` values.
  - `a_late_row_after_sealing_comes_again_in_the_feed`: under its new `seq`, with the new value; the old `seq` still answers with the current value (today's rule).
  - `count_changes_is_the_same_before_and_after_seal`.
  - Existing journal tests (HS-2 bound, partial day reads, crash gaps) pass unchanged.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** `cargo test -p wyrm-history && cargo test -p wyrm-admin history` PASS. **Step 5: Commit** `history: journal blocks; the feed reads them in seq order`.

### Task 7: `fold` with the header path; queries use it

**Files:**
- Modify: `crates/wyrm-history/src/store.rs`, `crates/wyrm-history/src/query.rs`
- Test: `store.rs` unit tests, `crates/wyrm-history/tests/engine.rs`

**Interfaces:**
- Consumes: Task 3 `Folder::push_head`, Task 5 reads.
- Produces: `pub fn fold(&self, series: u32, from: u64, to: u64, interval: Option<u64>, rollup: Rollup, limit: usize, max_scan: u64) -> Result<Option<Vec<Out>>>` — `Ok(None)` when more than `max_scan` units were read (a decoded sample or a header each count 1). Header path when: rollup ≠ `None` or interval set (not raw); `head.t_first >= from && head.t_last <= to`; window of `t_first` = window of `t_last`; the span has no tail rows. Otherwise decode. `Historian::query` calls `fold` with `MAX_SCAN` and maps `None` to `QueryError::TooLarge`; `MAX_SCAN` docs say "samples decoded or block headers read".
- [ ] **Step 1: Tests:**
  - `fold_equals_scan_and_folder`: Task 5 data, sealed and half-sealed (tail in the last day); every rollup × intervals {none, 1 min, 15 min, 1 h at `from` aligned, 1 h at `from` = aligned + 17 min 23 s, 1 day} × ranges {1 h, 1 day, 3 days}; `fold(..)` == `scan` + `Folder` output with `==` (bit-exact).
  - `long_aligned_rollup_reads_headers_only`: 30 days at 1 Hz, `avg` per 1 h → fold succeeds with `max_scan = 5_000` (≈ 2 880 headers), while `scan` would read 2.59 M rows.
  - `unaligned_hour_windows_decode_only_edges`: with a counting hook (`#[cfg(test)]` counter of decoded blocks) the 1 h / +17 min 23 s query over 1 day decodes ≤ 2 blocks per window.
  - Engine test: `~val?history=` with `agg=avg&window=1h` over a sealed range answers the same rows as before the change (existing tests in `tests/engine.rs` pass).
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS. **Step 5: Commit** `history: fold answers rollups from block headers (ADR 0053)`.

### Task 8: `purge`, retention counts, `copy_day`

**Files:**
- Modify: `crates/wyrm-history/src/store.rs`
- Test: `store.rs` unit tests; `cargo test -p wyrm-admin backups`

**Interfaces:**
- Produces: `purge(series, from, to)` decodes the blocks it cuts, rewrites them (removes the block and its head when empty) and deletes tail rows, returns samples deleted; `rows_in`/`drop_oldest_day` count `heads.n` + tail rows; `copy_day` copies `tail`, `changes`, `blocks`, `heads`, `journal` and returns the sample count; `size_bytes`/`day_bytes` unchanged in meaning.
- [ ] **Step 1: Tests:** `purge_inside_a_block` (cut the middle 5 min of a sealed span: `scan` loses exactly those rows, `fold` agrees, returned count exact); `purge_a_whole_series_of_a_day`; `drop_oldest_day_counts_samples`; `copy_day_opens_and_scans_like_the_source` (open the copy in a second store dir with `copy_index`, compare `scan` and `changes`).
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS. **Step 5: Commit** `history: purge, retention and day copies on blocks`.

### Task 9: Callers — sealing, old format, backups, restore

**Files:**
- Modify: `crates/wyrm-history/src/engine.rs` (after the flush at `write`, ~line 554: `seal(now, SEAL_BUDGET)` in the same `spawn_blocking`, repeated next flush while `more`; plus a 60 s tick), `crates/wyrmd/src/standby.rs` (~line 992: `seal` after `write`), `crates/wyrm-admin/src/control/restore.rs` (~line 1003: `seal` after the writes), `crates/wyrm-admin/src/control.rs` (~line 394: before `Historian::open`, if `Store::old_format_present` and `!in_trial` → `remove_old_format`, log `warn!` and audit `history_format_reset` once the audit is up), `crates/wyrm-admin/src/control/backups.rs` (~line 1527: archive paths `history/v2/days/<name>.redb`, `history/v2/index.redb`), `crates/wyrm-admin/src/control/restore_broker.rs` (~line 663: places for `["history","v2","index.redb"]` and `["history","v2","days",day]`; the old paths map to a refusal `history_format` for the `history` section only; ~line 1639: extract into `history/v2/…` and check with `Store::open_existing`)
- Test: `wyrm-history/tests/engine.rs`, `wyrm-admin` tests of backups/restore, `wyrmd` e2e history + standby history

**Interfaces:**
- Consumes: Task 4 `open_existing`, `old_format_present`, `remove_old_format`, `Error::Format`; Task 5 `seal`.
- Produces: `pub const SEAL_BUDGET: usize = 200_000` in `engine.rs`; audit kind `history_format_reset`; restore refusal code `history_format` (listed beside the other refusal codes of `restore_broker.rs`).
- [ ] **Step 1: Tests:**
  - engine: `a_group_seals_what_it_recorded` (clock-driven: after 16 min of a fixed clock and a flush, `heads` hold the first span; history query answers equal).
  - control: `old_history_is_kept_during_a_trial_and_removed_after` (write an `update.json` with `trial`, open → old files present; switch to confirmed, open → removed, audit record present).
  - backups/restore: an existing backup round-trip test now carries `history/v2/…` paths and restores; `an_old_format_history_section_is_refused` (craft a backup with `history/days/x.redb`) → `history_format`, other sections restored.
  - `cargo test -p wyrmd --test e2e_history_grants --test e2e_standby` pass.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS (all three crates). **Step 5: Commit** `history: callers seal; old format kept during a trial; backups under history/v2`.

### Task 10: Measurement, open files, docs

**Files:**
- Modify: `crates/wyrm-history/tests/read_cost.rs` (add the product store beside the row-store prototype: build through `Store::write` in 10-min batches + `seal`, measure `fold` and `scan` for the same queries, disk with `du`-equivalent of allocated blocks via `std::os::unix::fs::MetadataExt::blocks() * 512`), `crates/wyrm-history/src/store.rs` (`MAX_OPEN`, `CACHE_BYTES` per the measurement), `tool/perf.sh` (group `history`: `cargo test --release -p wyrm-history --test read_cost -- --ignored --nocapture`), `docs/backlog.md` §14 (rows for before/after), `docs/history.md` (store layout, sealing, `MAX_SCAN` meaning), `docs/adr/0014-*.md` (one line: store format superseded by ADR 0053), `CLAUDE.md` (the `crates/wyrm-history` line: column blocks, `seal`, `history/v2`)
- [ ] **Step 1:** Run `tool/perf.sh history`; record write rate, read p50 per query, allocations, B/sample on disk (blocks + journal + tail) for `MAX_OPEN` 4, 8, 16, with 30- and 365-day ranges (365 days: 1 series is enough). Choose `MAX_OPEN` and `CACHE_BYTES` with the 2 GB board in mind (open files × cache ≤ 64 MiB) and write the reason next to the constants.
- [ ] **Step 2:** Docs as listed; the ADR's Consequences get the measured figures in place of "expected".
- [ ] **Step 3:** `cargo fmt`, clippy, rules check, `cargo test -p wyrm-history -p wyrm-admin`, wyrmd history e2e — all pass.
- [ ] **Step 4: Commit** `history: measured column blocks; perf group history; docs`.
