# Flow progress: the bar on Flows, the strip in the flow editor, `step` blocks

Prototype of **ADR 0076** (accepted): the look only, from fixed data. No engine, no broker, nothing in `business` or `app`. There is no board yet: the reference is the goldens `ui/test/goldens/flow_progress_*.png` (test `flow_progress_test.dart`, frames `ui/test/frames/flow_progress.dart`). The colours follow the progress steps of `LinkUpdate` and the state colours of `Icons`. The repeat step follows `FlowRepeat`.

Widgets (all in `ui/lib/flows/`, all take view models):

| Widget | View model | What it is |
|---|---|---|
| `FlowStepMark` | `FlowStepStateVm` | the state's icon in a 14 px box |
| `FlowStepPill` | `FlowStepVm` | one step in the strip |
| `FlowStepBar` | `FlowRunVm` | the segmented bar of Flows, and the run line under it |
| `FlowProgressStrip` | `FlowProgressVm` | the strip above the canvas |

Models (`flow_progress.dart`): `FlowStepStateVm`, `FlowRunStateVm`, `FlowStepInstanceVm`, `FlowStepVm`, `FlowRunVm`. `FlowBlockVm.step`, `CellVm.run` and `FlowRowVm.run` are optional. A screen without them is drawn as before.

## 1. States

| Step state | Icon | Ink | Fill | Border |
|---|---|---|---|---|
| pending | ring (`Mark.ring`) | muted | `ground2` | `line2` |
| running | `ArcSpinner` | ember | `toneTint(ember)` | `toneLine(ember)` |
| done | check | good | `toneTint(good)` | `toneLine(good)` |
| failed | cross | bad | `toneTint(bad)` | `toneLine(bad)` |
| cancelled | ring with a diagonal (`Mark.slashed`, new) | `text4` | `ground3` | `line2` |

The run state (`FlowRunStateVm`) is one of `idle` (never run), `running`, `done`, `failed` or `cancelled`. It is drawn with the step state of the same name (`idle` = pending).

## 2. Flows list (`FlowsPage`)

- A column **Progress** (flex 4) comes after **State**, but only when at least one flow has steps. With no steps anywhere, the table is the one of `flow-editor.md`.
- Cell of a flow with steps: the bar, then one line under it: the mark, the run state in its colour, and ` · Run 12 · 3m 21s` in `text4`. For a flow never run, the line reads `Not run yet · 4 steps`.
- Cell of a flow with no steps: `No steps` in `text3`. There is no bar.
- **Bar:** 6 px high, one segment per step in stage order, then lane order, with gaps of 2 px. Every segment has the same width.
  - Done, failed, running and cancelled segments are filled with the state's ink.
  - A pending segment is a 1 px `line3` outline with no fill.
  - A repeat segment is split by count: done in good, failed in bad, the rest in the step's ink (40 % while the step runs).
- **Hover on a segment** (after `Motion.flowPinTipWait`): a tooltip with the title, then `<state> · <time>`, then `7 of 12 · 1 failed` for a repeat, then the message.
- The inspector shows a fact **Progress**: `Running · Run 12 · 3m 21s`.

## 3. Flow editor strip (`FlowEditorPage.progress`)

The strip is in the centre column, above the canvas, as wide as the canvas. The palette and the inspector keep their full height. Its background is `ground1`, with a `line1` rule at the bottom.

### Header (40 px)
Left to right:
1. The chevron (tooltip `Hide steps` / `Show steps`).
2. `Pipeline` in `text4`, then the pipeline name in mono 600. A long name is cut with an ellipsis.
3. `Run 12`.
4. The run mark and the run state in its colour.
5. The elapsed time in mono.
6. Free space, then **Cancel run** (secondary, small) at the right edge.

Cancel is enabled only while the run is `running`. At other times it is disabled, with the tooltip `Only a run in progress can be cancelled`.

**Collapsed:** the header only. The bar (no run line, at most 220 px) comes after the time.

### Graph
- **Columns:** one per stage, 232 px wide, with 36 px between stages. Each lane in a stage is one pill, stacked with 8 px gaps.
- **Connectors:** CI-style lines, 1.5 px, `line3`. A bus line runs halfway between two stages. Each pill joins it at the middle of its head.
- **Pill:** 36 px high on one line, 52 px on two lines. Radius `Radii.control`. Fill and border come from §1. The title is `text1`, or `text3` while pending or cancelled.
  - Head line: the mark, the title (500, cut with an ellipsis) and the duration in mono `xs`.
  - Second line, only for a repeat or a failed step:
    - a repeat shows `7 of 12 · 1 failed` (the failed part in `badText`) and a chevron;
    - a failed step shows its message in `badText`, on one line, cut with an ellipsis.
  - Hover shows the full text, as in §2.
- **Repeat (matrix):** a click on the pill opens it in place. Under a rule it lists one row (26 px) per instance, keyed by its row id (`edge-01` …). Each row has the mark, the key (in `badText` if failed) and the duration. The columns after it move down, and the wires follow.
- **Selected pill:** an ember border (1.5 px) with an ember glow, like a selected block. Its `step` block on the canvas is selected at the same time, and the inspector shows the block.
- **Scroll:** the graph scrolls sideways when the stages do not fit. Both scrollbars are always visible. The strip grows with its content up to 400 px, and then scrolls down.

### Durations
`Formats.stepTime`: `0s`, `48s`, `2m 05s`, `1h 03m`. It is short so that it fits in a pill.

## 4. Canvas blocks

- **`step`** (category *Progress*, ADR 0076):
  - Params: `id` and `title`, plus two optional ones: `total` (for a step that repeats) and `stage` (overrides the column the graph gives).
  - Inputs: `running`, `done`, `failed`, `cancelled` and `message`.
  - Outputs: `state` and `changed`.
  - On the block: `id`, `title`, the five inputs and `state`. `total`, `stage` and `changed` are unpinned, so they show only in the inspector (`flow-editor.md` §12).
  - The header and the border take the step's colours, and the mark comes before the block name.
  - The usual wiring of an action block: `sent → running`, `ok → done`, `error → failed` (and `message`).
- **`step_report`**:
  - Param: `step` (the id of the step it reports into). The field shows `<id> · <title>` of that step.
  - Inputs: the same five as `step`.
  - Its header takes that step's colours. No wire joins it to its step.
- **`run`**: inputs `start`, `cancel`; params `pipeline`; outputs `state`, `done`, `failed`.

## 5. Words (en / uk)

| Key | en | uk |
|---|---|---|
| `colProgress` | Progress | Хід |
| `flowPipeline` | Pipeline | Конвеєр |
| `flowStepPending` … `Cancelled` | Pending, Running, Done, Failed, Cancelled | Очікує, Виконується, Готово, Помилка, Скасовано |
| `flowRunIdle` | Not run yet | Ще не запускався |
| `flowRunNumber` | Run {n} | Запуск {n} |
| `flowStepCount` | {done} of {total} | {done} з {total} |
| `flowStepFailedCount` | {n} failed | {n} з помилкою |
| `flowStepsCount` | {n} step(s) (plural) | {n} крок/кроки/кроків |
| `flowNoSteps` | No steps | Немає кроків |
| `flowCancelRun` | Cancel run | Скасувати запуск |
| `flowCancelRunOff` | Only a run in progress can be cancelled | Скасувати можна лише запуск, що триває |
| `flowStripHide` / `Show` | Hide steps / Show steps | Сховати кроки / Показати кроки |
| `flowStepShowInstances` / `Hide…` | Show instances / Hide instances | Показати екземпляри / Сховати екземпляри |

## 6. Frames (goldens)

| Golden | What it shows |
|---|---|
| `flow_progress_list`, `_list_1024` | the six flows: running (with parallel steps), failed, done, cancelled, never run, no steps |
| `flow_progress_list_hover` | the tooltip of the failed segment |
| `flow_progress_editor`, `_editor_1024` | a run in progress (run 12) |
| `flow_progress_selected` | the pill *Back up config* selected, with its `step` block selected |
| `flow_progress_matrix` | *Configure brokers · 7 of 12 · 1 failed*, opened to its instances |
| `flow_progress_collapsed` | the strip on one line |
| `flow_progress_hover` | the tooltip of the failed pill |
| `flow_progress_many`, `_many_1024` | 14 steps in 6 stages, long titles, a long pipeline name |
| `flow_progress_run_1` … `_5` | one run: all pending → first stage running → lanes running, one done → one failed while one still runs → failed, the later stages cancelled |

A spinner is shot 600 ms into its turn, so every frame is the same each time.

## 7. Open points

1. **Fail-fast.** ADR 0076 does not say whether a failed step cancels the steps that still run beside it. The prototype lets them finish (*Back up config* ends done in `run_5`) and cancels only the later stages. **(proposed)**
2. **Cancelled icon.** The icon set has no ⊘ glyph. `Mark.slashed` is drawn in code (`StateMark`). A canvas glyph would replace it.
3. **Strip placement.** It is in the centre column (ADR: "above the canvas"), not across the palette and the inspector. **(proposed)**
4. **Repeat in the bar.** The ADR does not say how a repeat step is drawn in the bar. The prototype splits its segment by count (§2). **(proposed)**
5. **`step_report` to its step.** No wire kind exists for "points to by id". The link shows only as the id in the field and the shared colour. A dashed wire or a hover that lights the step is still open.
6. **Stage labels.** Stages have no names in the ADR, so the strip shows none. If a stage gets a title, it goes above its column.
7. **`FlowRepeat` board** shows instances without step states. The states and durations of the rows are added here. **(proposed)**
8. **Run history.** The ADR keeps the last run only. The strip has no picker for earlier runs.

## 8. Checklist
- [x] Bar per flow, with tooltips; Progress column only when needed
- [x] Strip: header, Cancel only while running, collapse, columns + lanes + connectors
- [x] Pill states, failed message in the pill, repeat with instances
- [x] Selected pill ↔ selected `step` block
- [x] `step`, `step_report`, action wiring on the canvas
- [x] 1440 and 1024 wide; long titles cut; 14 steps scroll sideways
- [ ] Wiring in `business`/`app` (after the engine side of ADR 0076)
