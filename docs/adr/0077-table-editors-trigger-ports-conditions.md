# ADR 0077 — Table editors as trigger blocks, one firing rule, conditions, join and append

**Status:** proposed · 2026-12-20 (owner decisions of that day; engine built; Studio built 2026-12-21, `studio/docs/design/specs/flow-editor.md` §27–§30; amended 2026-12-21 after an independent audit)

Amends ADR 0044 §2 (its rule "table mutators are pure transforms") and ADR 0040 §2 (the
firing rule of `trigger` now holds for every trigger port).

## Context

ADR 0044 made every table block a pure transform: `table_add_row`, `table_edit_rows` and
`table_remove_rows` took a table on `in` and gave a changed copy on `out`. A flow could not
keep a table and change it step by step: the "variable" `table` only sent its constant. The
owner reviewed the table blocks in the editor on 2026-12-20 and decided the points below.
Each one is recorded with the owner's reason.

What the engine had, checked in code:

- A node's `state()`/`restore()` is flushed every `state_flush_s` (≤ 30 s) and at a stop;
  a restored state is used only while the node's config is the same.
- The action block's `trigger` fires on an event or on a value that differs from the one
  before it; a start sample never fires it (spec 06 0.2.23). Other trigger-like inputs
  (`sample_and_hold.trigger`, `table_page.next`, `counter.reset`, …) each had their own
  rule; most fired on every non-null sample.
- Step references (ADR 0076) are links of the cycle check with no edge in the graph.

## Decision

### 1. Table editors are trigger blocks that edit a table variable

Owner: "these are trigger blocks that edit a constant table block as an action, not through
a binding; a wrapper over what action blocks could do with more blocks".

- **The variable `table` owns its table.** While its `in` has no edge, the table it holds
  is its state: `state()` gives the edited table, the engine flushes it as any node state
  and restores it at the next start. The owner accepts the loss of the edits of the last
  flush period (≤ 30 s) after a crash. The state is tied to the node's config: a deploy
  that changes `value` starts from `value`; a deploy that leaves it alone keeps the edited
  table. A table variable's state has no age limit (the 1 h limit of other states would
  drop a table the flow means to keep), and a `stop` followed by a `start` keeps it.
- **A live variable is not edited.** With an edge into `in` the variable takes its table
  from there ("live"); an editor of it is refused with an `error` event (`not_supported`).
- **`table_add_row`, `table_edit_rows`, `table_remove_rows` are trigger blocks.** The pure
  versions are removed, not renamed. Config `table` = the id of a `table` variable of the
  same flow. Inputs: `trigger`; `in.enabled`; passive data inputs — `in.row` (add; the
  constant is `row`), `cell.<column>` for each key of `cells` (edit), `value.<n>` for each
  condition and `in.match` (edit, remove). Outputs `ok` (`{event, id, rows}`) and `error`
  (`{event, id, code, message}`), as the action block. No `in`, no `out`: the new table
  comes from the variable.
- **An operation, not a table.** A firing sends the variable one operation (add this row,
  set these cells where …, remove where …). The variable applies the operations in the
  order they arrive, in its own task, and sends the new table on `out` once per batch.
  At most 256 operations wait in one variable (`busy` beyond).
- **A start or constant sample never fires** (§2). The blocks are in `triggerable`:
  `~act/trigger {node}` runs them. An editor has no command target, so it needs no proof
  and no right of its own; the caller of `~act/trigger` still needs the level of every
  command downstream of the variable, as for a reader.
- **Compiler** (step 7d): `table` must name a `table` node (`no node t in this flow`,
  `t is a number, not a table variable`). Inside a custom block the reference resolves
  outwards as a step reference does: the block's own variable first, then the enclosing
  ones. A variable inside a repeated block is edited only from inside that block.
- **Cycle check**: an editor is two nodes, as `step` is. The trigger half links to its
  variable; the passive half takes the data inputs. So `table.out → … → editor's passive
  inputs` is allowed (a cell calculated from the table), and a path from `table.out` into
  `trigger` is a cycle that needs a `delay`.
- **Conditions** of edit and remove are the model of §3; `expr` is the advanced form. No
  condition and no `expr`: every row.
- A variable inside a `repeat` instance is not persisted (no instance state is).

### 1a. No "set variable" block for numbers, text and bools

Owner: the `set` action on a node covers it. Nothing is added.

### 2. One firing rule for every trigger port

Owner: one rule, the one of `invoke.trigger`, everywhere.

A sample on a trigger port fires when all of these hold (`trigger::fires`, one function):

1. it is not born at the start, and not made of typed constants;
2. it is not `null`;
3. it is an event `{event, id}`, or its value differs from the sample before it on that port.

Trigger ports: `trigger` of `invoke`, `set`, the four readers, the three table editors and
`sample_and_hold`; `reset` of `counter`, `toggle`, `stopwatch`, `event_gate`,
`table_recorder`; `next`/`previous`/`first`/`last` of `table_page`; `next`/`previous` of
`date_range`; `start` of `run`.

Kept apart on purpose:

- `latch.reset` is a level (it holds the latch down while true), not a trigger.
- `now.in` runs the clock on every sample: it is the block's data input.
- The state inputs of `step` and `step_report` keep the rule of ADR 0076 (run tags).

The catalog marks the roles: per type `kind: trigger | binding | mixed`, and `roles:
{<port>: "trigger" | "event"}` (firing inputs, event outputs). `~act/trigger` gains an
optional `port`: `trigger {node, port?}` puts an event on that trigger port (`reset`,
`next`, `start`, …). Rights as before. Without `port` it runs a triggerable block as before.
`run` is started with `port: "start"`.

### 3. A filter with conditions

Owner: a filter is conditions a person fills in, not a script.

`table_filter` gets `conditions: [{column, op, value}]`, `match: all | any`, one level of
groups (`{match, conditions}`), `mode: keep | remove`; outputs `out`, `rest` (the other
rows), `count`, `total`, `error`. Operators: numbers `eq`, `ne`, `lt`, `le`, `gt`, `ge`,
`between`; text `equals`, `contains`, `starts_with`, `ends_with`, `matches`, `in`; bool
`is_true`, `is_false`; any `is_empty`, `has_value`; time `before`, `after`. A value is the
constant or the last sample on the port `value.<n>` (conditions numbered from 0 through the
list, a group's conditions in place). At most 32 conditions. They run natively, with no
script; each value is read once per table and is bounded (`in`: 256 items, a text of
4 KiB; past that a constant is refused at deploy and a value from a port gives `error`). `expr` (rhai) stays as the advanced form and wins when present. A condition on a
column the table lacks gives `error: "no column <c>"` and no result.

### 4. Join and append

Owner: a join has a left and a right table; putting tables one after another is another
block.

`table_join`: inputs `left` and `right` (was `in`, `right`); params `left_column` (was
`column`), `right_column` (default `left_column`), `join: left | right | inner | full |
exclude`, `rename: [{from, to}]` for right columns; output `error` (`no column X in left`).
A right column whose name the left table has is left out unless `rename` gives it another
name. `exclude` (left rows the right table lacks) stays: it is a join, and nothing replaces
it. `union` is removed from the join; the new block `table_append` (variable inputs
`in.<name>`, rows in input order, the union of the columns) does that work.

### 5. Catalog hints (no behaviour change)

Owner: the editor must offer the columns of the wired table, not a text field.

- `editor: "column" | "columns"` with `of: <input port>` on every parameter that names
  columns; for a table editor `of: "table"` means the variable its `table` names.
- `items: [{key, type, required, description, editor?, of?, choices?, groups?, no_value?}]`
  describes the entries of a list parameter (`conditions`, `aggregates`, `mapping`,
  `rename`); `keys`/`values: {editor, of}` describe a map's keys or values (`cells`,
  `repeat.columns`).
- `editor: "node_ref"` with `of_type: "table"` on `table`.
- `suggestions` on `table_rollup.interval`.
- `dyn_inputs.index: true`: ports `<prefix><n>` by the item's number (`value.<n>`);
  `dyn_inputs_more`: a second family of ports (`table_edit_rows`: `cell.` and `value.`).
- An `error` output with a text such as `no column kw` on `table_group_by`,
  `table_aggregate`, `table_sort`, `table_join`, `table_filter`.

### 6. Watch: one pass is one row

A `watch` collected its row at the first wake-up, so one pass through a chain of blocks
came as several rows. It now waits 8 ms after the first change (`watch::SETTLE`) before it
collects. The rate limit (`max_hz`) is as before.

## What breaks (no migration; owner 2026-12-19)

A stored flow with one of these does not compile or behaves differently until it is
deployed again:

- `table_join` with `in`/`column` or `join: union` (use `left`, `left_column`,
  `table_append`).
- `table_add_row`, `table_edit_rows`, `table_remove_rows` as transforms (`in`/`out`): they
  now need `table` and a trigger.
- A filter built as `table_remove_rows` with `expr`: use `table_filter` with `mode: remove`.
- A trigger port fed the same value again (a counter's `reset` wired to a `true` that
  repeats) no longer fires: send an event, or a value that changes.
- `~act/trigger {node}` on a `run` block: give `port: "start"`.

## Consequences

- 130 node types (`table_append` added); 81 pure blocks (the three editors left the set).
- Clients read `kind`, `roles` and the hints from `node_types`; an older client ignores
  them. Studio's editor came in its own change (2026-12-21).
- The write-ahead log of flow states grows by one record per flush only when a state
  changed or is older than a quarter of its age limit: a table variable does not write its
  table every 30 s for nothing. (True since the amendment of 2026-12-21, point 2: before
  it the states of a flow were one record, so another node's state wrote the table too.)

## Amendment 2026-12-21: after an independent audit

An independent audit of the engine work found the points below. Each one has a test that
failed before its fix.

1. **A flush never drops the stored table of a busy variable.** A run's state map started
   empty, the first flush wrote what had answered within 50 ms, and the write replaced
   every record of the flow: a variable busy with a batch lost its stored table until the
   next flush, and a crash in that window lost the whole table. A run now starts with the
   states it restores in its map, so a snapshot holds a node's stored state until the node
   reports another one. A node that has no state any more (a variable that became live)
   removes its entry itself. The rule covers every node with state, not only `table`.
2. **States are written one node at a time.** The flow store has a new operation,
   `PutNodeStates {id, put, gone}`: the records that changed and the nodes that have no
   state any more. A record is written when its state or config changed, or when it is
   older than a quarter of the age limit; a table's record has no age and is written only
   when the table changed. Measured with 5001 rows and a counter beside the variable:
   three flushes wrote 254 553 B before and under 4 KiB after. Flow store SCHEMA 6. The
   stored state has the shape of SCHEMA 5 and `PutStates` is still read, so a store of
   0.4.1 opens as it is. What breaks: an older `wyrmd` cannot read a journal that holds
   the new operation (the update check of ADR 0048 refuses that way back, and a backup
   with SCHEMA 6 is refused by an older broker). The standby follows the journal record by
   record and replays it with the same code when it is promoted; a standby of an older
   version cannot replay the new operation, as with every SCHEMA step.
3. **An operation costs what it changes, not the table.** The variable edits its table in
   place and keeps its size beside it (rows, columns, bytes as the bound counts them).
   Every bound is checked before the first change of an operation: a refused operation
   leaves the table whole, and the operations after it run. The variable works through
   its queue 2 ms at a time, so a `stop` or a deploy does not wait for a batch. Measured
   on 9000 rows (release, Apple M4 Max): 250 `table_add_row` at once 794 ms → 22 ms; a
   stop during a batch of scripted edits 7.9 s → under 2 s (debug). One operation alone
   still sends the whole table once on `out`: that cost is the table's.
4. **Quality `bad` fires nothing, on every trigger port.** Spec 06 said so; the code
   checked it only in the action block and the editors. §2 gives no reason for a reset or
   a page move to act on bad data, so the check is now in `trigger::fires`: rule 2 reads
   "not `null` and not of quality `bad`". The port still takes the sample (the next good
   sample is compared with it). The action block with `allow_bad: true` is the one
   exception. The test of the rule reads the trigger ports from the catalog (22 ports):
   a new trigger port without a case fails it.
5. **`table_join` never writes over a left column.** `right` and `full` put the right
   row's cell into a left column of the same name. §4's rule now holds for every kind: a
   right column whose name the left table has is left out; in a row only `right` has it is
   `null`; `rename` keeps it under another name.
6. **`between` takes `[low, high]`.** A constant that is not a pair of numbers is refused
   at compile; such a value from a port is the block's `error`. `null` stays "no value
   yet" (the port gives it later) and matches no row.
7. **An editor never reaches into a custom block.** §1 says a reference resolves outwards.
   A path (`table: "inst/t"`) resolved inwards and was accepted. It is refused: `table`
   is an id, and what is inside a block is reached through its ports, as for wires. The
   variable of a repeated block keeps its own refusal.
8. **Operations that wait when a run ends are dropped**, with neither `ok` nor `error`.
   Decided as it is: at a stop, a deploy or a reload every block of the run ends, so an
   `error` event would reach nothing. The table holds the operations that got `ok`.

Spec 06 0.2.50. The catalog (`node_types`) is unchanged: no type, port, parameter or hint
was added or removed.
