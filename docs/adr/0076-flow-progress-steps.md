# ADR 0076 — Progress steps in a dataflow, shown as a pipeline in Studio

**Status:** accepted · 2026-12-20 (owner); Studio prototype first, then the engine

## Context
The owner (2026-12-19) wants to see how far a dataflow got, like the jobs of a CI run: a line of steps, each `running`, `done`, `failed` or `cancelled`, with a message. Steps do not run by themselves: a change of data starts the work (as with the action block), and the blocks only report. A block must be able to report into a step that is not its own, found by an id. Studio finds every step of a flow quickly and draws the line. How fast the work runs does not matter.

What the engine has, checked in code:
- The action block (`commands.rs`, ADR 0040) emits `sent`, `ok` and `error` events.
- The graph is acyclic except through `delay` (`def.rs`, rule 5). Command targets are static (ADR 0008).
- Custom blocks are inlined by the compiler as `<instance>/<inner>`, depth ≤ 4 (`~def.blocks`, `block:<name>`).
- `event_gate` gives an event once every input changed since the last reset: a barrier after parallel branches.
- `~val` of a flow publishes its stats at most once per `metrics_interval_ms`, at once on a state change (ADR 0045). `~act/watch` records only while someone watches (ADR 0038).

## Decision (proposed)

### Blocks
- **`step`**: one block = one step. Event inputs `running`, `done`, `failed`, `cancelled`; text input `message`; params `id` (a readable name, made from the title when the block is added, e.g. `back_up_config`; editable; unique in the flow), `title`, optional `stage` (a stage name, see §4), optional `total` (a count, for a step that repeats). Output `state` (the step's state as an enum) and `changed`. The four inputs wire straight to the action block's events: `sent → running`, `ok → done`, `error → failed`.
  - Chosen over four separate status blocks (the owner's second variant): one block per step keeps the canvas readable and gives Studio one block type to find. Reporting from far away is the job of `step_report`.
- **`step_report`**: reports into a step by its `id` from any place in the same flow: inputs `running`, `done`, `failed`, `cancelled`, `message`; param `step` (the target step's `id`, picked from the flow's steps in Studio; the readable id is how the canvas shows the link, owner 2026-12-20). Two reporters of one step are fine; the last event wins.
- **`run`**: one per flow (or per pipeline, param `pipeline`, default `main`). Input `start` begins a new run: every step goes to `pending`, the run number goes up by one, and an event of an older run is dropped (each event carries the run it belongs to). Outputs `state` (`idle | running | done | failed`), `done`, `failed` (events), so a flow can go on when the run ends. Without a `run` block the first `running` event of a step after the run ended starts a new run by itself.
- **Action block shortcut**: an optional `step` field on the action block reports `sent/ok/error` into that step with no wires.

### State and where it is published
- The engine keeps the state per flow and pipeline: run number, start and end time, and per step its state, message, start and end time, `count`/`total`.
- Published as the value `dataflows/<id>/progress/<pipeline>` (one node per pipeline, a map; spec 06), at once on every change, at most 10 times a second. Not in `~val`: progress changes faster than the stats and needs no `watch`. Readers need `read` on `dataflows/<id>` only, like `~val`. The historian and the alarm link can watch it; an upstream reads it like any other value.
- A step id is unique within one flow. Inside a custom block, the compiler names the step `<instance>/<id>`, so two copies of one library block are two steps. A custom block can expose `step` as a parameter, so its inner blocks report into a step of the outer flow.
- Another flow's step is never written. A flow that must follow another one subscribes to that flow's `progress` value (a source like any other, within `key_scope`, ADR 0040).
- **No cancel of a run** (owner 2026-12-20). A dataflow cannot stop work it already sent (a command in flight runs to its end), so there is no Cancel button, no `~act/cancel` and no `cancel` input on `run`. `cancelled` stays a step state that the flow's own logic sets (a branch that decides not to do its work). A run ends when no step is `running` and every step is `done`, or one is `failed`; steps never reached stay `pending`.
- **Only the last run is kept.** Each step change is also a broker log line (`info`, target `wyrm_flow::progress`: flow, pipeline, run, step, state, message), so earlier runs can be read in the log (`sys/~act/get_log`), owner 2026-12-20.

### The four open questions
1. **A loop and the actions in it.** The design canvas already has the `Repeat` block (board `FlowRepeat`: one copy of an own block per row of data, keyed by a column; a new key starts an instance, a gone key stops it). ADR 0044 §7 left it out of the engine because the count is known only at run time while the node budget and the deploy proofs are computed at compile. This ADR keeps both limits:
   - `repeat` gets `max_rows` (the budget is `max_rows` × the inner block's nodes, checked at compile); rows past it are refused and counted.
   - Command targets stay static: every instance commands the same keys, with values from its row. A job whose *targets* differ per item (one broker per item, ADR 0075) takes a list param that deploy expands into one copy per item, each with its own targets and proofs.
   - A step inside the repeated block is one step per instance, named `<repeat>/<row key>/<id>`. Studio draws it as one row with `k of n` (and how many failed) and opens it to its instances, like a CI matrix. A loop over values in one block (`for_each`, one item per event) uses `total` and counts `done` events up to it.
2. **Symbols** (owner 2026-12-20: the library of own blocks, board `FlowSymbol`, `put_block`/`block:<name>`). A symbol with steps inside works because the compiler gives each copy its own step names (above). A symbol can expose `step` as a field, so its inner blocks report into a step of the flow that uses it. A new version of a symbol that adds or removes steps changes the line only in the places that accept that version.
3. **Studio design.**
   - *Flow editor* (owner 2026-12-20): an icon button beside Validate opens a popup with the whole pipeline; the editor itself shows no strip (the pipeline is for checking a run, not for building the structure). The button is disabled while the flow has no step. The popup: steps as pills in columns, a column per stage (titled when the stage has a name); each pill shows an icon (○ pending, spinner running, ✓ done, ✗ failed, ⊘ cancelled), the title, the duration, the message on hover; a click selects the block on the canvas, whose colour follows its step. Header: pipeline, run number, total time, run state.
   - *Flows list:* a thin segmented bar per flow, one segment per step, coloured by state; hover names the step. A flow without steps shows nothing in that cell (no placeholder). The column appears only while some flow has steps. Adding or removing steps (a new deployed version) changes the bar and the column without a reload.
   - *Where Studio gets it, with no change to how a flow runs:* the steps (count, titles, stages) come from `~def`, which Studio already reads once per deployed version; the states come from one pattern subscription `wy/<site>/dataflows/*/progress/*` while the list is shown, and `dataflows/<id>/progress/*` in the editor. The engine only keeps and publishes the step states; blocks stay ordinary nodes, wires and events.
   - Studio finds the steps from `~def` (block types `step`, `step_report`, action blocks with `step`), so the line exists before the first run; live state comes from the `progress` value.
4. **Parallel actions.** Fan-out from one output already runs its branches side by side. Studio lays the steps out from the graph: a step's stage is its depth from the `run` block (or the flow's sources), and steps at the same depth are parallel lanes. A step after parallel branches waits for them through `event_gate` (it already fires when every input changed since its reset; the `run` block's `start` resets it). A `stage` name on `step` is optional (owner 2026-12-20): steps with the same stage share a column, and the popup titles it; without it the column comes from the graph.

## Consequences
- Spec 06 gains three block types, the action block's `step` field, the `progress/<pipeline>` node; the catalog (`catalog3.rs`) and `docs/flow-blocks.md` follow; fixtures and SDKs as for every spec change.
- Studio: the pipeline popup and its button, the list bar, the step picker, and the matrix row (spec in `studio/docs/design/specs/`).
- A step in a flow nobody starts stays `pending`; that is visible, not an error.

## Alternatives
- **Four status blocks plus an id.** Valid, chosen against for canvas size; `step_report` keeps the "report from elsewhere" case.
- **Progress inside `~val`.** Rejected: ADR 0045 limits `~val` to the stats interval.
- **Steps shared between flows by id.** Rejected: a flow never writes into another flow; it reads its `progress`.
