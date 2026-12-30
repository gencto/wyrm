---
name: wyrm-flow
description: Write, check, test and deploy a WYRM data flow — a `dataflows/<id>/~def` definition (spec 06) of nodes and edges (subscribe, expression, window, publish, set, invoke, …) run by the wyrm-flow engine. Use when asked to create or change a flow, an alarm or calculation over points, to test a flow on recorded data (`wyr record` / `wyr replay`), or to hot-reload flows during development (`wyr dev`).
---

# WYRM data flow (`~def`)

## Read first
1. `spec/06-flow-def.md` — the schema, the port naming and the compiler order (first error stops; the text starts with the path, e.g. `nodes.sum.expr: …`).
2. The node types, their config keys, defaults and ports: the function `ports` (in `blocks.rs`: `shape` and `check`; in `nodes.rs`: `core_ports`) of the modules listed in `FAMILIES`, `crates/wyrm-flow/src/family.rs`. This is the source of truth; do not invent keys.
   The logic blocks (`number`, `string`, `bool`, `add`, `subtract`, `multiply`, `divide`, `max`, `min`, `abs`, `round`, `modulo`, `not`, `if`, `hub`, `stopwatch`, `trace`, `concat`, `length`) are in `crates/wyrm-flow/src/blocks.rs` (guide `docs/flow-blocks.md`): parameters from the config or from ports `in.<param>`, variable inputs from `inputs` (default `0`, `1`), outputs only on a change, operators silent until their first input.
3. `docs/adr/0008-flow-deploy-proofs.md` — why a deploy carries one proof per command target.
4. Example definitions: `crates/wyrm-flow/tests/flow.rs` (`peak`), `tools/wyr/templates/flow/flow.json5.tmpl`.

## Steps
1. Start from the template: `cargo run -p wyr -- new flow <id> --dir flows` (writes `flows/<id>.json5`, JSON5 with comments). `<id>` is a key segment.
2. Edit nodes and edges:
   - node ids `[A-Za-z0-9_]+`; edges `["<node>.<port>", "<node>.<port>"]`; expression inputs are `<expr>.in.<input>`; there is no `alarm` block (spec 06 0.2.45): alarms are the alarm link's watches, or its `raise` action from an `invoke`;
   - tables (spec 06 0.2.46, ADR 0077, `docs/flow-blocks.md` "Tables"): `table_filter` takes `conditions: [{column, op, value}]` (`match`, `mode`, a wire on `value.<n>` replaces a value; `expr` only as the advanced form); `table_join` has inputs `left`/`right` and `left_column`/`right_column`; `table_append` puts tables one after another; to keep and change a table use a `table` variable (its `in` not wired) and the trigger blocks `table_add_row`/`table_edit_rows`/`table_remove_rows` with `table: "<variable id>"` — they have no `in`/`out`, they act when `trigger` fires and report on `ok`/`error`;
   - trigger ports (`trigger`, `reset`, `next`/`previous`/`first`/`last`, `run.start`) fire on an event or on a value that differs from the one before, never at start: wire an event (`on_edge`, `on_change`, `ok`) into them, not a level that repeats;
   - keys without `wy/` are site-relative (`downstream/<link>/<path>`); a `subscribe` key may be a pattern; `subscribe`/`liveliness` keys must be under the own site's `downstream`, `dataflows` or `storage` (spec 06 step 9);
   - expressions and filters are rhai: inputs are maps `{v, q, t, age_ms}`, `state` keeps values;
   - cycles only through a `delay` node; `window.max_samples` in total ≤ 100000;
   - `set`/`invoke` need `permissions: { maxperm: "write" }` (never `config`) and exact keys under `wy/<site>/downstream/`;
   - results go out through `publish` nodes → `wy/<site>/dataflows/<id>/nodes/<node>`;
   - start (spec 06 0.2.30, `docs/flow-blocks.md` "What calculates at start"): variables and `const` send at start; a pure logic block with no edge into it calculates once at start from its `values` and parameters, and that sample never runs a command (not even through `set.in`); a variable or a `subscribe` wired to `set.in`/`invoke.in` does write at deploy; `now` ticks every `interval_ms` (default 1000, 0 = only on `in`).
3. Check offline: `wyrm_flow::def::compile` runs in `wyr replay` too. With a broker: `wyr flow validate <site> flows/<id>.json5`.
4. Test on data: `wyr record 'wy/<site>/downstream/<link>/**' --out rec.cbor --secs 60`, then `wyr replay rec.cbor --flow flows/<id>.json5 [--speed 10]`. It prints every published value and every `set`/`invoke` command (never sent). A sample recording can also be written in code (format in `tools/wyr/README.md`).
5. Deploy: `wyr --key admin.key flow deploy <site> flows/<id>.json5` (signs the proofs), or keep `wyr --key admin.key dev --flows flows --site <site>` running: it validates and deploys every saved change and raises `version` when needed.
6. For an engine-level test in Rust, copy the `Env` harness of `crates/wyrm-flow/tests/flow.rs` (mock link + engine on an isolated session).

## Rules
- `version` grows on every deploy; the engine ignores ≤ current (a failed compile keeps the old version running and shows the error in `dataflows/<id>/~val`).
- After a deploy, check `dataflows/<id>/~val.stats` (ADR 0045): `samples_in` grows when the sources send, `dropped` stays 0, `commands.error` stays 0. The counters start from 0 at each deploy and refresh at most once per metrics interval.
- `~def` is read-only on the wire; deploy only through the `deploy` action.
- No secrets in a definition.
