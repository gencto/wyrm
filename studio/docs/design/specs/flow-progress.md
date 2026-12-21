# Flow progress: the bar on Flows, the pipeline popup, `step` blocks

Built from the prototype of **ADR 0076** (accepted; revised after the owner's review of 2026-12-20) and wired to live broker data since 2026-12-20 (§9). There is no board yet: the reference is the goldens `ui/test/goldens/flow_progress_*.png` (test `flow_progress_test.dart`, frames `ui/test/frames/flow_progress.dart`). The colours follow the progress steps of `LinkUpdate` and the state colours of `Icons`. The repeat step follows `FlowRepeat`.

Widgets (all in `ui/lib/flows/`, all take view models):

| Widget | View model | What it is |
|---|---|---|
| `FlowStepMark` | `FlowStepStateVm` | the state's icon in a 14 px box |
| `FlowStepPill` | `FlowStepVm` | one step in the popup |
| `FlowStepBar` | `FlowRunVm` | the segmented bar of Flows, and the run line under it |
| `FlowPipelineButton` | its `onPressed` (null = off) | the icon button beside Validate |
| `FlowPipelineView` | `FlowPipelineVm` | the pipeline popup |

Models (`flow_progress.dart`): `FlowStepStateVm`, `FlowRunStateVm`, `FlowStepInstanceVm`, `FlowStepVm` (with `stageName`) and `FlowRunVm`. `FlowBlockVm.step`, `CellVm.run`, `FlowRowVm.run` and `FlowEditorPage.pipeline` are optional. A screen without them is drawn as before. New icon: `AppIcon.uiPipeline` (`ui/assets/svg/icons/ui_pipeline.svg`, drawn in the canvas set's style: three boxes joined like CI jobs).

## 1. States

| Step state | Icon | Ink | Fill | Border |
|---|---|---|---|---|
| pending | ring (`Mark.ring`) | muted | `ground2` | `line2` |
| running | `ArcSpinner` | ember | `toneTint(ember)` | `toneLine(ember)` |
| done | check | good | `toneTint(good)` | `toneLine(good)` |
| failed | cross | bad | `toneTint(bad)` | `toneLine(bad)` |
| cancelled | ring with a diagonal (`Mark.slashed`, new) | `text4` | `ground3` | `line2` |
| unknown | dashed ring (`Mark.dashed`) | muted | `ground2` | `line2` |

- The run state (`FlowRunStateVm`) is `idle` (never run), `running`, `done` or `failed`. It is drawn with the step state of the same name (`idle` = pending).
- Two more run states come from Studio, never from the broker (offline.md §2): `stale` (the site is away or the value comes from the answer cache: word "stale", dashed ring) and `unknown` (no progress read yet, a value Studio cannot read, or a freshness not known). `unknown` is also a step state: a step whose state is not known is an outline in the bar, like a pending one, and a repeat whose state is not known shows "unknown" in place of its counts.
- **No run is cancelled** (ADR 0076). There is no Cancel button, and nothing says that a flow can stop a run.
- `cancelled` is only a step state. The flow's own logic sets it, for example a branch that decides not to do its work.
- A run ends when no step runs and every step is done, or one step failed. Steps that the run never reached stay pending (`flow_progress_run_5`).

## 2. Flows list (`FlowsPage`)

- A column **Progress** (flex 4) comes after **State**, but only while at least one flow has steps. With no steps anywhere, the table is the one of `flow-editor.md`.
- The column follows the deployed versions without a reload. When a flow gains steps, the column appears. When the last flow with steps loses them, the column goes away (`flow_progress_list_steps_1` → `_2` → `_3`).
- Cell of a flow with steps: the bar, then one line under it: the mark, the run state in its colour, and ` · Run 12 · 3m 21s` in `text4`. A flow that never ran reads `Not run yet · 4 steps`.
- Cell of a flow without steps: **empty**. There is no placeholder.
- **Bar:** 6 px high, one segment per step in stage order, then lane order, with gaps of 2 px. Every segment has the same width.
  - Done, failed, running and cancelled segments are filled with the state's ink.
  - A pending segment is a 1 px `line3` outline with no fill.
  - A repeat segment is split by count: done in good, failed in bad, the rest in the step's ink (40 % while the step runs).
- **Hover on a segment** (after `Motion.flowPinTipWait`): a tooltip with the title, then `<state> · <time>`, then `7 of 12 · 1 failed` for a repeat, then the message.
- The inspector shows a fact **Progress**: `Running · Run 12 · 3m 21s`, only for a flow with steps.

## 3. Flow editor

The editor shows no strip: the pipeline is for checking a run, not for building the flow.

### Pipeline button
- An icon button (`uiPipeline`, secondary, 36 px) stands before **Validate** in the top bar.
- Its tooltip and its semantic label are `Pipeline`.
- It is **off** while the flow has no step. Off, its tooltip says `This flow has no steps`.
- It opens the popup.
- In the app the button is always there. The prototype draws it only when the page gets `pipeline`, so the older goldens stay the same.

### Popup (`FlowPipelineView`)
- **Place:** centred in the editor's body (the top bar stays). A `Shades.barrier` covers the body behind it.
- **Size:** the popup is as big as its content, within these bounds (tokens in `AppSizes`):

  | Bound | Value | Token |
  |---|---|---|
  | least width | 480 px | `flowPipelineMin` |
  | most width | 960 px, and never more than the body's width less 2 × 32 px | `flowPipelineWidth`, `flowPipelineMargin` |
  | most height | 70 % of the body's height, and never more than the body's height less 2 × 32 px | `flowPipelineHeightShare`, `flowPipelineMargin` |

  - A short pipeline gives a narrow popup: three steps make it 810 px wide (`flow_progress_popup_short`), not a wide one with empty space.
  - At 1440 × 1000 the most is 960 × 658 px. At 1024 × 800 it is 960 × 518 px.
- **Scroll:** what does not fit scrolls inside the popup, between the header and the footer, which stay fixed.
  - Many columns scroll sideways. Many lanes, or an open repeat step with many rows, scroll down.
  - A scrollbar shows only while its direction overflows. Both bars sit on the edges of the popup's view (`flow_progress_popup_long`).
- **Close:** the header ×, Escape, or a click on the barrier.
- **Header** (52 px): `Pipeline` in `text4` with the pipeline name in mono 600 (a long name is cut with an ellipsis), then `Run 12`, the run mark with the run state in its colour, the total time in mono, and the × at the right.
- **Steps:**
  - One column per stage, 232 px wide, with 36 px between stages. The steps of one column are its lanes, stacked with 8 px gaps.
  - **Stage names:** when a step has a `stage` name, the steps with the same name share a column, and the column has a small title (xs, 600, `text3`) 8 px above its first step (`flow_progress_popup_stages`).
  - Without names, the columns come from the graph (depth from the `run` block) and have no title (`flow_progress_popup`).
  - **Connectors:** CI-style lines, 1.5 px, `line3`. A bus line runs halfway between two stages, and each pill joins it at the middle of its head.
- **Footer** (`text4`): `Click a step to select its block on the canvas · earlier runs are in the broker log`.
- **Pill:**
  - 36 px high on one line, 52 px on two lines. Radius `Radii.control`. Fill and border come from §1. The title is `text1`, or `text3` while pending or cancelled.
  - Head line: the mark, the title (500, cut with an ellipsis) and the duration in mono `xs`.
  - Second line, only for a repeat or a failed step:
    - a repeat shows `7 of 12 · 1 failed` (the failed part in `badText`) and a chevron;
    - a failed step shows its message in `badText`, on one line, cut with an ellipsis.
  - Hover shows the full text, as in §2.
- **Repeat (matrix):** a click on the pill opens it in place. Under a rule it lists one row (26 px) per instance, in row order. An instance is its row number from 0 (spec 06 0.2.44); its `label` (the value of the repeat's `key` column, `edge-01` …) is only shown, never used as a key. Each row has the mark, `Row 3 · edge-01` (`Row 3` without a label; in `badText` if failed) and the duration. The other columns move down, and the wires follow (`flow_progress_popup_matrix`).
- **A click on an instance's row** opens the repeat's block as that row runs it (`flow-editor.md` §20, "A row of a repeat"): the popup closes. Its tooltip adds `Open the block as this row runs it` (`flow_progress_popup_row_hover`).
- **Click on a pill** of a plain step: the popup **closes**, and the step's block is selected on the canvas with the inspector on it (`flow_progress_selected`). The popup closes so that the block can be seen; the popup would cover it.
- **Pill of the selected block:** when a step block is selected and the popup opens, its pill has an ember border (1.5 px) and an ember glow (`flow_progress_popup_selected`).

### Durations
`Formats.stepTime`: `0s`, `48s`, `2m 05s`, `1h 03m`. It is short so that it fits in a pill.

## 4. Canvas blocks

The colours of a step stay on the canvas: a `step` block and a `step_report` block take the colours of their step's state (§1).

- **`step`** (category *Progress*, ADR 0076):
  - Params: `id`, `title`, and two optional ones: `stage` (a stage name) and `total` (for a step that repeats).
  - `id` is a readable name. It is made from the title when the block is added (`Back up config` → `back_up_config`). It is editable and unique in the flow.
  - Inputs: `running`, `done`, `failed`, `cancelled` and `message`.
  - Outputs: `state` and `changed`.
  - On the block: `id`, `title`, the five inputs and `state`. `total`, `stage` and `changed` are unpinned, so they show only in the inspector (`flow-editor.md` §12).
  - The header and the border take the step's colours, and the mark comes before the block name.
  - The usual wiring of an action block: `sent → running`, `ok → done`, `error → failed` (and `message`).
- **`step_report`**:
  - Param: `step`, the readable id of the step it reports into (`fetch_firmware`). That id is how the canvas shows the link, so there is no wire to the step.
  - Inputs: the same five as `step`.
  - Its header takes that step's colours.
- **`run`**: input `start` (no `cancel`); param `pipeline`; outputs `state`, `done`, `failed`.

## 5. Words (en / uk)

| Key | en | uk |
|---|---|---|
| `colProgress` | Progress | Хід |
| `flowPipeline` | Pipeline | Конвеєр |
| `flowPipelineOpen` | Pipeline (button tooltip and label) | Конвеєр |
| `flowPipelineNone` | This flow has no steps | У цьому потоці немає кроків |
| `flowPipelineHint` | Click a step to select its block on the canvas · earlier runs are in the broker log | Клацніть крок, щоб вибрати його блок на полотні · попередні запуски є в журналі брокера |
| `flowStepPending` … `Cancelled` | Pending, Running, Done, Failed, Cancelled | Очікує, Виконується, Готово, Помилка, Скасовано |
| `flowRunIdle` | Not run yet | Ще не запускався |
| `flowRunNumber` | Run {n} | Запуск {n} |
| `flowStepCount` | {done} of {total} | {done} з {total} |
| `flowStepFailedCount` | {n} failed | {n} з помилкою |
| `flowStepsCount` | {n} step(s) (plural) | {n} крок/кроки/кроків |
| `flowRow`, `flowRowLabelled` | Row {row}; Row {row} · {label} | Рядок {row}; Рядок {row} · {label} |
| `pipelineOpenRow` | Open the block as this row runs it | Відкрити блок так, як його виконує цей рядок |

## 6. Frames (goldens)

| Golden | What it shows |
|---|---|
| `flow_progress_list`, `_list_1024` | flows that are running (with parallel steps), failed, done (one step skipped by its logic), never run, and without steps (an empty cell) |
| `flow_progress_list_hover` | the tooltip of the failed segment |
| `flow_progress_list_steps_1` … `_3` | no flow has steps (no column) → `tank-check` gains steps (the column appears) → it loses them (the column goes away) |
| `flow_progress_editor` | the pipeline button on, with its tooltip |
| `flow_progress_editor_off` | a flow without steps: the button off, with its tooltip |
| `flow_progress_selected` | after a click on *Back up config*: the popup closed, `backup_step` selected |
| `flow_progress_popup`, `_popup_1024` | a run in progress (run 12), columns from the graph |
| `flow_progress_popup_stages` | the same run with stage names: titled columns |
| `flow_progress_popup_matrix` | *Configure brokers · 7 of 12 · 1 failed*, opened to its instances |
| `flow_progress_popup_copies` | the same step made by an instance with a list (`each`): *2 of 5 · 1 failed*, opened to its copies `Copy n · item` |
| `flow_progress_popup_selected` | the pill of the selected block marked |
| `flow_progress_popup_hover` | the tooltip of the failed pill |
| `flow_progress_popup_short`, `_short_1024` | a pipeline of three steps: a narrow popup |
| `flow_progress_popup_row_hover` | the repeat of 16 open, a hover on row 2: its tooltip says a click opens the block at that row |
| `flow_progress_popup_long`, `_long_1024` | 14 steps in 6 stages, long titles, a long pipeline name, a repeat of 16 tank controllers open: it scrolls both ways |
| `flow_progress_list_offline` | the site away: `rollout` stale (number and time as last sent, every step not known), `nightly-backup` not known |
| `flow_progress_popup_stale` | the popup of a stale run |
| `flow_progress_run_1` … `_5` | one run in the popup: all pending → first stage running → lanes running, one done → one failed while one still runs → failed, the later steps pending |

A spinner is shot 600 ms into its turn, so every frame is the same each time.

## 7. Open points

1. **A cancelled step and the end of a run.** ADR 0076 ends a run when every step is done or one failed. It does not say whether a step that the flow's logic cancelled counts as ended. The prototype counts it as ended: `line-reset` is done with *Drain tank 2* cancelled. **(proposed)**
2. **Cancelled icon.** The icon set has no ⊘ glyph. `Mark.slashed` is drawn in code (`StateMark`). A canvas glyph would replace it.
3. **Repeat in the bar.** The ADR does not say how a repeat step is drawn in the bar. The prototype splits its segment by count (§2). **(proposed)**
4. **`FlowRepeat` board** shows instances without step states. The states and durations of the rows are added here. **(proposed)**
5. **Pipeline icon.** `ui_pipeline.svg` is new and drawn here, not taken from the canvas set. **(proposed)**
6. **The popup and the top bar.** The barrier covers the editor's body only. Validate and Deploy stay usable while the popup is open. **(proposed)**
7. **Several pipelines.** A flow with more than one `run` pipeline has one popup per pipeline. Studio shows one pipeline: `main` when the flow has steps there, else the first other one by name. A switcher in the header is still open.

## 8. Checklist
- [x] Bar per flow, with tooltips; Progress column only while a flow has steps; empty cell without steps
- [x] The column appears and goes away as flows gain and lose steps
- [x] Pipeline button beside Validate: tooltip, semantic label, off without steps
- [x] Popup: header, columns + lanes + connectors, stage titles, repeat with instances, hover, scroll
- [x] Click on a pill closes the popup and selects the block
- [x] No Cancel anywhere; steps never reached stay pending
- [x] Readable step ids; `step_report` shows the step by its id
- [x] `step`, `step_report`, action wiring on the canvas, coloured by state
- [x] 1440 and 1024 wide; long titles cut
- [x] Wiring in `business`/`app` (§9)

## 9. Live data (2026-12-20)

- **Decode.** `business/lib/wyrm/decode/flow_progress.dart` (`flowProgressOf`) reads the map of spec 06 into `FlowProgress` (`models`): `pipeline`, `run`, `state`, `start`/`end` (µs → UTC), `steps` (`StepProgress`), `repeated` (`RepeatProgress`). A field of another type, a missing field or a state name the spec does not have is `Invalid` with the dotted field (`steps.backup.state`, `repeated.r/work.rows.0.row`). Tested against `spec/fixtures/val_flow_progress*.cbor.hex`. A value that cannot be read is recorded once where it arrives (`warnUnreadLive`); the selectors use `orNull`.
- **Steps from `~def`.** `business/lib/wyrm/flow_steps.dart` (`flowStepsOf`) finds the `step` blocks (id, title, stage, total, pipeline), the steps inside custom blocks (`<instance>/<id>`, depth ≤ 4) and inside a `repeat` (one row `<repeat>/<id>`; `FlowStep.repeat` keeps the path of instance ids to that repeat, `[m, r]`, so a picked row never splits a name), and the reporters: `step_report`, `invoke`/`set` with `step`, and a custom block's (or repeat's) input whose `to` is `<inner>.step`, resolved from the inside out. A reference counts as a wire. Columns: a named stage at the least depth of its steps, else the depth (longest path from the sources, a loop cut where it closes). Lanes: depth, then the block's `y`, then the name. `FlowSummary.steps` holds them; `RetrieveFlowDefsAction` reads them with each new version, so the column and the bar follow a deploy without a reload.
- **Flows.** `FollowFlowsAction` subscribes `wy/<site>/dataflows/*/progress/*` beside `dataflows/*` while the tab is shown, and lets it go on hide or a site switch. `SelectFlows.runOf(id)` lays the progress of the shown pipeline over the steps (`flowRunOf`, memoized). The durations of a running run move with `clock.now`: `FlowRunClockConnector` ticks every second only while a shown run runs.
- **Editor.** The steps are those of the **deployed** version (`flowEditor.deployed`): the engine publishes the runs of what runs, not of the draft. A flow never deployed has none, so its button is off. The editor follows `dataflows/<id>/progress/*` while open (`followOf`). `FlowPipelineConnector` gives the page its `FlowPipelineHostVm`: `OpenPipelineAction` (stamps the clock), `ClosePipelineAction`, `PickStepAction` (a repeated step opens or closes in place; another step leaves custom-block frames, selects its top block when the draft has it, and closes the popup, in one state). `step`, `step_report` and action blocks with `step` take their step's state (`BlockView.step`, by engine node id).
- **Offline** (offline.md §2 rule 1: a status comes from a live value only). A stale progress value keeps the run number, the times (measured to the value's time) and the messages, with the stale mark; every step state, and every block's colour on the canvas, is `unknown`. A freshness not known, no value, or one that cannot be read: all of it `unknown`, never the word "stale". Studio computes no run state: run end, a cancelled step and the message (≤ 256 chars) are shown as the broker sends them.

## 10. Copies of an instance with a list (spec 06 0.2.47)

An instance of a custom block with `each` (`flow-editor.md` §31) is made once per item. The engine publishes the steps of its copies as plain steps `<instance>/<n>/<id>` and no aggregate in `repeated`.

- **Steps from `~def`.** `flowStepsOf` gives one `FlowStep` `<instance>/<id>` for all the copies, with `copies` (copy number, the step's name in `progress`, the item as its label) and `each` (the path of instance ids to the instance). `repeated` is false for it.
- **State.** `flowRunOf` reads each copy from `steps`; a copy the map does not name is pending. The step's own state is made as the engine makes a repeat's (`copiesStateOf`): running while any copy runs; else failed if any failed; done when all are done or cancelled; running while some are finished and some are not; else pending.
- **Bar and popup.** The same as a repeat: the segment split by count, `k of n · f failed`, a click on the pill opens it in place to its copies. A row reads `Copy 3 · <item>`. A click on a row opens the block as that copy runs it (`OpenRepeatRowAction.ofStep`); its tooltip says so.

