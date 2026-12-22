# Flow editor

Boards: `FlowBind` (fields, bindings, properties), `FlowTree` (dragging points and actions from the tree). Canvas source: `../canvas/FlowBind.dc.html`, `../canvas/FlowTree.dc.html`. `FlowSymbol` (a block made of blocks) is built as custom blocks (§20, ADR 0040); `FlowRepeat` waits for the engine (`docs/studio.md` §10 item 9). The second wave of owner requirements (2026-11-09): §17 keys from a binding, §18 the Tree tab, §19 the action block, §20 custom blocks; what a broker without ADR 0040 turns off: §21.

## 1. Regions (1440 wide)

| Region | Size | Background |
|---|---|---|
| Top bar | min height 52, padding 6 × 16; on the desktop it is the window's title bar (below) | `#0E1113`, bottom border `#252B30` |
| Palette | flex 1 1 220, **max 250** | `#13171A`, right border |
| Canvas | flex 999 1 560, scrolls both ways | `#0E1113` with a dot grid: radial `#252B30` 1 px every 20 px |
| Inspector | flex 1 1 320, max 360 | `#13171A`, left border |

**Side panels are resizable (proposed; the boards are fixed).** Drag the inner border of the palette or the inspector to change its width: palette 200–520 (default 220), inspector 280–640 (default 320); the canvas never gets less than 480. Handle, double click to reset, ←/→ and persistence as in `explorer.md` §1.

Top bar: logo (to Explorer) · path `Flows › <flow id> › <selected block>` (14; `Flows` link `#A3ABAF`, separators `#5A6168`, ids mono `#ECE9E1`) · right: state (`Draft saved` with a teal dot 6, `Saving…`, or `Version <n> · deployed` when the draft equals the deployed version; 12 `#8E979C`) · `Validate` (outline 38) · `Deploy` (ember filled 38; outline and disabled only while nothing differs from the deployed version, tooltip `Nothing to deploy`) · close.

**Owner decision 2026-11-09: no window frame on the desktop** (`docs/studio.md` §7.1). The top bar drags the window (a click on the logo, `Flows`, a button or close is still theirs). macOS: the logo starts at 92, after the native window buttons. Windows and Linux: the bar's content, its own close included, ends 138 from the right edge, left of the window's minimize, maximize and close.

## 2. Palette
- Tabs, three equal columns, 40 high: `Blocks` · `My blocks` (§20) · `Tree` (§18). `My blocks` is off, with the reason as its tooltip, only on a broker without custom blocks (§21).
- `Find a block`: height 34, radius 6, fill `#1D2226`.
- Categories (13/600 `#C5CBCE`, chevron) from `node_types` `category`, in a fixed order (`paletteCategories` in `flow_fields.dart`): Sources, Variables, Math, Trigonometry, Statistics, Logic, Text, Codecs, Data, Tables, Date and time, Outputs, WASM (no `Alarms` since spec 06 0.2.45: the engine has no `alarm` block, alarms are the alarm link's; an older broker's `Alarms` section comes last, its block with the sign of any block). A category the engine adds later comes after them, in the catalog's order; within a category the catalog's order stays.
- **Items are one line, 32 high**: indent 24, the block's sign (§26: a 20 × 20 box, radius 3, with a 14 px icon, in the colours of the block's class: a source teal on `#15302A`, a sink ember on `#2A1F16`, any other block and a custom block `#C5CBCE` on `#22282D`), the name 13 `#C5CBCE`. The class letters (`IN`, `OUT`, `FX`; `MY`, `LIB` on the My blocks tab) are the first word of the tooltip. A point or an action of the Tree tab keeps its letters (§7). **A block type reads in words** (`rising_edge` → `Rising edge`, `list_children` → `List children`; `blockLabel` in `flow_fields.dart`); the search also finds the engine's name, which is the tooltip's first word. **No description in the list**: it is the tooltip and the inspector note when the block is placed. Cursor `grab`; drag onto the canvas places a block.

## 3. Blocks
- Width **200–220** (210 for sinks). Radius 8, fill `#161A1D`, border `#2F373D` (selected: 1.5 ember + ring `rgba(232,137,58,0.14)` 4 px), shadow `0 8px 20px rgba(0,0,0,0.35)`.
- Header 32: the block's sign (§26: a 16 px icon in the kind colour: a tree node teal, logic `#C5CBCE`, a sink, an action and a custom block ember; no letters, the kind is the header's colours and the inspector's first line), title mono 13/600 (the node id), type on the right mono 11 `#8E979C` (`scale`, `if`, `publish`, or the connection for a tree node). Header fill per kind: node `#15302A`, logic `#22282D`, sink `#22282D`.
- Body padding 6 × 12 × 8; **one row per pinned field** (§12), 28 high: label 12 `#A3ABAF` (no colon) · value mono 12 right-aligned (ellipsis) · ports. The row's tooltip is the engine name.

### Labels (owner decision 2026-11-08)
A row reads a human label, never the engine's name:
1. the catalog's own `display` for the parameter, when it has one;
2. else an override: `in` → `Input`, `out` → `Output`, `k` → `Factor`, `b` → `Offset`, `abs` → `Absolute change`, `pct` → `Percent change`, `fn` → `Function`, `op` → `Operation`, `expr` → `Expression`, `msg` → `Message`, `ms` → `Delay (ms)`, `key` → `Point`, `node` → `Value name`, `allow_bad` → `Allow bad quality`; for a parameter of one type `<type>.<name>`: `latch.reset` → `Reset mode` (its input `reset` reads `Reset`), `set.on` → `Write on`, `invoke.on` → `Run on`, `set.path` → `Point`, `invoke.path` → `Node`, `stopwatch.interval` → `Interval (s)`; outputs `invoke.out` → `Result`, `timer.out` → `Count`;
3. else sentence case with spaces: words split at `_`, the first capitalised, a unit suffix in brackets (`input_min` → `Input min`, `input_out_of_range` → `Input out of range`, `size_s` → `Size (s)`, `period_ms` → `Period (ms)`, `on_change` → `On change`).

Numbered inputs `in.0`, `in.1` read `Input 1`, `Input 2`. A block whose inputs come in pairs (`case`) reads them by position: `Case 1`, `Then 1`, `Case 2`, `Then 2`, and its − / + takes or adds a pair (`<n> cases`). Names a user or a device gave stay as given: a tree point (`level`), an `expression` variable (`a`), a `wasm` port, an `invoke` argument (`ramp_s`). Labels are English, like the catalog's descriptions. The engine name stays visible: small and mono under the label in the inspector, and as the row's tooltip. Code: `flow_fields.dart` `fieldLabel`.

### Forms
A type that does one of two things shows the form in use, never both sets of fields: `scale` is `k × in + b` (rows Input · Factor · Offset · Output; Factor and Offset bind through `in.k`, `in.b` since spec 06 0.2.17) or `Range` (Input · Input min · Input max · Output min · Output max · Output · Input out of range, each range field with both ports). The inspector's first row `Form` picks it; switching removes the other form's config and the wires into and out of its fields, and `Range` writes its four parameters so the definition says the form. A definition with both forms (the engine maps from the range, then applies `k`, `b`) shows both.

### One field = one entity (owner decision 2026-11-08)
A block's input and its value are ONE thing: one row holds the field's value, its binding and what it feeds. Never a row for the value, another for the input and a third for the echo.
- A field `p` = parameter `p` ∪ input `in.<p>` ∪ echo output `p`.
- The main value of a variable block (`number`, `string`, `bool`, `const`: input `in`, parameter `value`, output `out`) is ONE field `Value`: one property, `value`. `const` has no input. A typed editor in the inspector: a number box, a text field, a toggle.
- An operator's operands (`in`, `in.0`, `in.1`, …) are fields with a value and both ports. **The value is typed** (ADR 0038 §7, spec 06 0.2.19, owner review 2026-11-08): typing it writes the node's config `values: {"<port>": <value>}` under the engine port (`concat` `values: {"in.0": "AHU-"}`); a binding replaces it on the row and in the engine, the typed value stays in the config and returns on unbind. Only for a type whose catalog says `values: true`, never for a parameter's port (the parameter's config is its value), `stopwatch.reset` or a variable's `in`. The row shows the bound value that comes in (accent), else the typed value; the inspector a text field, read as JSON when it parses (`2` is a number, `AHU-` a text). A removed variable input takes its constant with it (the engine refuses `values.<port>: not an operand input`). Its result (`out`, `quotient`, …) is a field `Output` with a right port only. `scale`: `in` is `Input`, `out` is `Output`.
- Binding INTO a field is an edge to its engine input (`in.<p>`, or `in` for a variable's `Value`); binding OUT of a field is an edge from its echo or output (`out` for a variable's `Value`, `p` for a parameter). An older edge from a variable's echo `value` or `in` draws on the `Value` row.
- Order: operands, parameters, variable inputs, then the trailing parameters (`if` Then, Else; `concat` Strict; `hub` Ignore null), results.
- **A bound field shows the VALUE that comes in, never the path** (no `← block.field`). The wire and its highlight show the source: the pointer over a bound field lights its wire and the source row. A bound field with nothing known yet shows nothing, not the typed value the binding replaces.

The mapping per block type: `docs/flow-blocks.md` "How the editor shows each block".

### Fields from `node_types`
For a node type with parameters `P` and ports `in`, `in.<p>`, `out`, …:

| Engine | Row label | Value shown | Left port (input) | Right port (output) |
|---|---|---|---|---|
| parameter `p` (with port `in.<p>`) | label of `p` (`Input min`; never `in.p`) | bound: the value that comes in; else the parameter's value, else its default | yes | yes |
| a variable's `value` (`in`, `value`, `out`) | `Value` | what it sends, else what comes in, else its value | yes (`const`: no) | yes (`out`) |
| parameter `p` (no `in.<p>`) | label of `p` (`Factor`) | the value | no | yes |
| input port `in` | `Input` | the last sample (live) | yes | yes |
| numbered inputs `in.0`, `in.1` | `Input 1`, `Input 2` | the last sample | yes | yes |
| output port `out`, `remainder`, … | `Output`, `Remainder`, … | the last output (live) | **no** | yes |
| sink field (`publish.key`, `value`) | the name | the value | yes | no |
| tree point, read-only | point name | live value with unit | no | yes |
| tree point, writable | point name | live value with unit | yes (binding writes `~set`) | yes |

So `scale` in its range form reads `Input · Input min 0 · Input max 4095 · Output min 0 · Output max 100 · Output 92.6 · Input out of range false`, each with its value; `modulo` reads `Input · Modulo 10 · Quotient · Remainder`. Every block type, field by field: `docs/flow-blocks.md` "How the editor shows each block".

- Value colours: bound `#F6C59A` (the value that comes in), bad quality `#E07A5F`, stale `#5A6168` (an invalid draft: the preview's last values), ghost italic ember (what a sink would write in a preview), otherwise `#ECE9E1`.
- A sink with a preview value has a `preview` chip after its title and reads `would write <value>` (`invoke`: `would run on <value>`) on its input row.
- Ports: 10 × 10 circles centred on the block edge (17 px outside the body padding), at the row's vertical centre. Free: ring 2 `#5A6168`, no fill. Bound: filled and ringed teal; an input bound by a write (into a device point, `set`, `invoke`) ember.
- Variadic blocks (`case`, `if` with several inputs, `add`): a tool row under the fields, top border: `−` `+` (28 × 28) and `<n> cases` / `<n> inputs`.

## 4. Wires
S-curves from the right port to the left port: `M x1 y1 C x1+dx y1, x2−dx y2, x2 y2`, `dx = max(50, |x2−x1|/2)`, width 2, drawn behind the blocks; the selected block's wires are drawn again over them. Teal reads a value; **ember only when the wire writes to a device** (into a writable point, a `set` or an `invoke`). A wire into `publish` (storage) is teal.

**Binding is drag and drop along a wire (owner decision 2026-11-08):**
1. Press a field's right port, or anywhere on its row, and move 3 px (on the screen): a live S-curve follows the pointer from the field's right port.
2. Over a row that takes it, the row lights teal (dashed) and the wire snaps to its left port. Over a row that refuses it, the row lights red, the wire turns red and a chip by the pointer says why: `Outputs cannot be bound`, `<field> takes no input: type its value`, `A block cannot feed itself`, `<type> does not fit <type>` (the catalog's `port_types`; a parameter's echo has the parameter's type), `This closes a loop (only a delay may)`.
3. Let go on a row that takes it: it binds (an input has one wire; a wire already there is replaced). Let go anywhere else: nothing.
4. On a bound input, the left port (and the whole row of a field without an output) picks its wire up; let go on another input, the wire moves there; on the empty canvas, it unbinds. The input it leaves keeps its last value when it is a parameter.
5. A double click or an Alt-click on a bound input unbinds; so does the link icon in the inspector.
6. A new wire let go on a row of the inspector binds that field (a picked-up wire moves between canvas inputs only).

The header moves a block, and with it the whole selection when the block is part of one (§13): it stays under the grab point at any zoom and scroll and snaps to the 20 px grid when let go. A palette entry dropped on the canvas lands with the pointer on its header. A drag on the empty canvas draws a marquee (§13); a click there clears the selection. Space + drag, the middle button, the wheel and two fingers on a trackpad pan; ⌘/Ctrl + wheel and a pinch zoom (§14).

## 5. Legend
Pinned bottom-left over the canvas (sticky, `rgba(19,23,26,0.92)`, border `#252B30`, radius 8, 12 `#A3ABAF`): teal line `reads a value` · ember line `writes to a device` · grey ring `free field` · `no left port = read-only point`.

Beside it, in the same style, 34 high: the zoom (`100%`, mono 12; a click goes back to 100 %) and the `?` button of the shortcut card (§14; ember tint while the card is open).

## 6. Inspector
- Header: kind label (`Tree node`, `Logic block`, `Sink`, `My block`; 12/600 uppercase), title mono 18/600, note 12 `#8E979C` (the type's description).
- A block with two forms (§3 Forms) first has a `Form` row: a dropdown.
- One row per field, pinned to the block or not (min height 44, columns 18 · 86 · 1fr · 28 · 28, bottom border `#1D2226`): pin (`ui_pin` 14, §12) · label 13 `#A3ABAF` with the engine name under it (mono 10 `#8E979C`, when it differs) · editor · link button · view button (`ui_view`, owner request 2026-11-09). The `Form` row has no pin: its label takes the 104. A wire dragged from the canvas and let go on a row binds it. Every value ends in an ellipsis in its cell (an `Output` of `concat` overflowed by 7.7 px, owner 2026-11-09); the view button opens the value whole in the value viewer (`docs/studio.md` §6.8): a floating window titled `<block>.<field>`, live, styled by type.
  - bound: the value that comes in, read only, mono 12 in the accent colour in a frame (teal; ember when it writes), with a small `bound` mark; no path. The link button opens a menu: `Go to source` (selects the source block), `Unbind`;
  - enum: a dropdown; free input: a text field 32 high mono 12;
  - a text with usual values (a time zone, a range text, §23): the text field with a chevron at its end that opens a menu of them; any other text may be typed;
  - a list of maps (`mapping`, `aggregates`, §23): under the label, the inspector's width, a header of the keys, a line per item with a field per key (a dropdown where the key has choices) and a remove button, then `Add a row`;
  - a command (§23): an off button with the field's name, and under it why: a sample on its wire presses it;
  - output only: the value and `→ <targets>` or `not bound`.
- Footer: `Every field has a value, an input and an output. Type a value, or drag from any output onto it to bind.` and `A bound field shows the value that comes in; its wire and source light when you point at it. The link icon goes to the source or unbinds.`
- **Nothing selected** (proposed): label `FLOW`, the flow id, version, deployed by and when, `maxperm`, `Values` (`a preview of the draft; nothing is written` or `the deployed version`), the problems of the last validation and the preview's compiler message (`The draft does not run: …`; each clickable, selecting its block). Never an empty panel.

### Live values of a draft
Values show for the draft being edited, not only the deployed version. While the draft runs otherwise than the deployed version (its layout aside), Studio runs it as a preview: `dataflows/~act/preview {def, max_hz}` (no layout, no version; id `draft` for a new flow), the same rows as `watch` plus `sinks: [{node, op, key, value}]` — what `set`/`invoke`/`publish` would do; nothing is written. `FlowPreviewService`:
1. opens it 100 ms after the last edit that is one step (a wire added or removed, a toggle, a choice, a block added or removed, a paste, an undo, the viewer's Save), and 300 ms after the last key while a text or a number is typed (see *Latency of live values*); the same definition again (a block moved) does not reopen; an edit ends the preview before at once;
2. opens it again when it ends (ttl 10 min), after a back-off on a failure or `busy`; a stream that ends well before its ttl was ended by the broker's cap (2 previews per subject, a third ends the oldest): no error, its values stay, it opens again after 30 s (not at once, so two windows of one user do not keep ending each other's). The previews an edit closed stay on the broker until the cap ends them; the one in use is always the newest;
3. `invalid_parameter`: the compiler message goes to the flow summary, the last values stay, greyed; the next edit tries again;
4. `not_found` / `not_supported` (a broker without preview) and `permission_denied`: it stops asking until the next login; the editor quietly shows the watch's and the definition's values.
A draft equal to the deployed version ends the preview: the watch shows it. Where no sample is known, a field follows its wire in the draft back to the source field's value (a variable's or parameter's typed value, a point's tree value).

### Latency of live values (owner finding 2026-12-20)
The owner saw a block's new value show slowly. The waits Studio adds are these, each with its reason. Change a number here and in the service together.

| What | Value | Was | Where | Why |
| --- | --- | --- | --- | --- |
| Rate asked, `max_hz` of `watch` and `preview` | 10 | 4 | `FlowWatchService.maxHz`, `FlowPreviewService.maxHz` | A row comes at most every 100 ms (was 250 ms). The engine takes up to 20; 10 leaves room for a second window and for a slow link. |
| Hand-over of rows to the state, `flushEvery` | 16 ms | 50 ms | both services | One frame at 60 Hz. The rows of one burst (a snapshot and what follows) are still one `SetFlowPortsAction` / `SetFlowPreviewAction`, so one state and one rebuild (studio-rules §9). At 10 rows a second a longer wait merges nothing more; it only delays the value. A timer, not a frame callback: `business` holds no binding, and an idle window schedules no frame. |
| Preview after a one-step edit, `debounce` | 100 ms | 300 ms | `FlowPreviewService.debounce` | The edit is whole at once. 100 ms still makes one preview of a burst (a paste, an undo held down). |
| Preview while typing, `typingDebounce` | 300 ms | 300 ms | `FlowPreviewService.typingDebounce` | Each key is a new definition, and the broker keeps only 2 previews per subject. |
| Watch after `redeployed` | at once | 1 s | `FlowWatchService` | A redeploy is no failure. The stream is asked for again on the `redeployed` row itself. |
| Watch after its ttl ended | 1 s | 1 s | `FlowWatchService.retryFirst` | Once per 30 min. |
| Watch or preview after a failure or `busy` | 1 s doubled to 30 s | the same | `retryFirst`, `retryMax` | A broker that ends every stream at once is never asked in a loop. |

Rules:
1. **Typing is told by the edit, not guessed from the definition.** `TypeFieldAction` calls `FlowPreviewService.typing()` when the field's editor is a number, a text, JSON or `any`; not for a toggle, a choice, or a text that is `whole` (the viewer's Save). The mark ends by itself 300 ms after the last key, so an edit of another kind made later is fast again. Every other edit action says nothing and gets 100 ms.
2. **A redeploy opens the watch again at once only after a stream that showed values.** A stream whose only row is `redeployed` waits `retryFirst`, so a broker that answers every watch that way is not asked in a loop.
3. **A batch costs the blocks it reaches.** `flowViewOf` records the live values each block's view read (`LiveReads`: the watch's, the preview's, the tree's) and makes a block again only when one of them, its selection, its step mark or its sink's ghost value changed; the draft, the frames, the preview's error and the nodes table make all of them again. An unchanged block is the same object, so the canvas does not build it. Measured on the 62-block test flow repeated (debug build, one port changed per batch): 620 blocks 64 ms → 1.3 ms per batch; 992 blocks 166 ms → 1.5 ms. Without this, 10 rows a second would cost more than the frame budget on a large flow.

Expected wait from a change in the engine to the value on screen, the network and the engine's own limiter aside: a deployed flow 0–100 ms for the row plus ≤ 16 ms (was 0–250 ms plus 50 ms); a draft after a one-step edit 100 ms plus the preview's start plus ≤ 16 ms (was 300 ms plus 50 ms); after a redeploy no gap of 1 s.

With several blocks selected the inspector shows the flow and the path reads `<n> blocks`.

## 7. Tree tab (board `FlowTree`)
The palette shows the tree; a point dropped on a field wires a block that reads it into that field (the target row lights with a dashed ember box); dropped on the canvas it becomes a tree-node block. An action dropped on the canvas becomes an `ACT` block whose fields are the action's parameters, with `Trigger` (input) and `Ok`, `Error` (outputs). Point rows: tag (`.0`, `01`, `≡`, `Aa`) + mono name + live value; action rows ember with `ACT` and the number of inputs. As built since 2026-11-09 it is the site's real tree: §18. The action block: §19.

## 8. Checklist
- [ ] Palette max 250, three tabs, one-line items with tag chips, no descriptions in the list
- [ ] Blocks 200–220 wide; header chip, mono title, type on the right
- [ ] Rows are fields with values per §3 (no `in.` prefixes, values shown)
- [ ] Ports on both sides per the table; free / bound / write colours
- [ ] Wires teal except device writes
- [ ] Legend pinned bottom-left
- [ ] Inspector rows with chip / dropdown / input / output; flow summary when nothing is selected
- [ ] Top bar: path with the selected block, `Draft saved`, Deploy enabled when the draft differs
- [ ] Goldens: block selected, nothing selected, a bound write wire, a variadic block, the Tree tab with a drag in progress
- [ ] Pins: a field taken off a block stays in the inspector; a bound field cannot be taken off; pins survive deploy and reload (§12)
- [ ] Marquee, Shift/⌘-click, the selection moved by a header, the context menu, copy/paste between flows, undo/redo (§13)
- [ ] The shortcut card lists the table the handlers read; no key fires while a text field has the focus (§14)
- [ ] The viewer edits a typed field and says why a bound or output field is read only (§15)
- [ ] Goldens: `flow_pins`, `flow_marquee`, `flow_selection_menu`, `flow_shortcuts`, `flow_shortcuts_ctrl`, `flow_viewer_edit`, `flow_viewer_locked`
- [ ] A wire into `Point` asks the scope on the field; `Scope` and `Error` rows; unbinding keeps the scope (§17)
- [ ] The Tree tab is the live tree with value leaves and action rows; a writable value asks Read or Write; an action becomes the action block (§18)
- [ ] The action block's inspector in groups; `Run` on the deployed flow, off with the reason; `Run on start` asks first (§19)
- [ ] `Create custom block…`, an instance with `Open inside`, the inside with `Back` and the path, the My blocks tab with the library (§20)
- [ ] On a broker without ADR 0040 each of these is off with the reason (§21)
- [ ] Goldens: `flow_key_scope`, `flow_scope_prompt`, `flow_tree_tab`, `flow_action_block`, `flow_action_run`, `flow_custom_instance`, `flow_my_blocks`, `flow_custom_inside`, `flow_custom_dialog`

## 9. Found in the app (screenshot 2026-11-08)
1. Rows show engine port names (`in.input_min:`, `in.then:`, `in.0:`) instead of field names.
2. Parameter values are empty (`input_min`, `input_max`, `output_min`, `output_max` show nothing); only a few rows carry a value.
3. Parameter rows have only a left port and output rows only a right port: fields have no output, so a parameter cannot feed another block.
4. Blocks are ~320 wide instead of 200–220, so the graph spreads and wires cross.
5. Palette items are two lines with a mono description; the board has one-line items.
6. `My blocks` tab missing (show it disabled with the reason).
7. Wires into `publish` are ember; they read, so teal.
8. No legend.
9. With nothing selected the inspector is empty under `BLOCK`.
10. The top bar shows `Version 2` and a disabled Deploy; show `Draft saved` and enable Deploy when the draft differs.

## 10. Owner's findings (2026-11-08, second review) and what changed
1. Binding was a drag of a chip, not a wire: now drag and drop along a live wire (§4), with a lit target, the refusal reason, picking a wire up, double click / Alt-click to unbind.
2. A dragged block jumped from the pointer (deltas summed in the wrong space, the viewer panning with it): the canvas places it from the pointer's canvas position minus the grab offset (§4); widget test at zoom 1.5 with scroll.
3. Rows read engine names with a colon (`input_min:`): human labels (§3 Labels).
4. `scale` showed `k`, `b` and the range at once; outputs without values: forms (§3 Forms) and a field-by-field review of every type (`docs/flow-blocks.md`).

## 11. Owner's findings (2026-11-08, third review) and what changed
1. "A block's input and its value are one entity": one row per field (§3 One field = one entity); a variable is one field `Value`.
2. "We need the VALUE that comes with the binding, not the path": no `← block.field` in rows or the inspector; the bound value in the accent colour; the source by the lit wire and row on hover, `Go to source` in the link menu.
3. "Blocks do not work in real time, concat does not work": the watch (ADR 0038 §6) records only from its opening, so a value sent once at start (a `string`, then `concat`) is never seen; and a draft had no values at all. Now the draft runs as a preview, and a field without a sample follows its wire to the source's typed value. Engine gaps: `docs/flow-blocks.md`.
4. Data-type blocks redone: `number`, `string`, `bool`, `const` are one field `Value` with a typed editor.
5. Every block checked against WYRM's order rule: operands, parameters, variable inputs, then the trailing parameters, results (`if` Then, Else after the inputs; `concat` Strict after them).

## 12. Pins (owner decision 2026-11-09)
"Some fields should be pinnable for viewing on the canvas, and some are not mandatory and can be unpinned." A block draws only its pinned fields; the inspector always lists every field.

- **Per block.** A field is a row of its block when: a wire goes into it or out of it (always); else the user's choice for this block; else the default of its type.
- **Defaults per type** (`FlowField.onBlock` in `flow_fields.dart`): the inputs, the outputs, every parameter with an input port, a form's parameters, a parameter with a value in the config, with a default or required. Off by default: a parameter with no port, no default and no value in the config; every parameter of a tree node (its point shows as the row of its value); `path`, `args` and `allow_bad` of an action block.
- **The pin toggle.** The inspector has a pin before each row's label (`ui_pin` 14: ember = on the block, grey = only here, teal = held by a wire; tooltip `Pin to block` / `Unpin from block` / `A bound field stays on the block`). Right-click on a row of a block: `Unpin “<label>” from block`. Right-click on a block: `Fields ▸`, a checklist of every field (a tick pins or unpins and the menu stays open; a bound field is ticked, greyed and marked `bound`).
- **Binding pins.** A field that gets a wire (in or out) is pinned for good: it stays a row after the wire is gone, until the user takes it off (`pinBound`, called by `ConnectPortsAction`, `RebindEdgeAction`, `AddBlockAction` and `PasteBlocksAction`). A bound field cannot be unpinned.
- **Order.** Rows keep the order of the type's fields (§3); a pin does not move a row.
- **Where it is kept.** In the definition's `layout`, with the positions, so it survives deploy and reload and runs nothing (`layout` is outside a node's config; the preview definition has no `layout`). Only the user's choices are written; a field that follows its type's default has no entry, and a flow without pin data draws the defaults.

```
"layout": {
  "scale1": [320, 60],                 // the block's position (spec 06 0.2.5)
  "scale1~pin~p:k": [0, 0],            // field `p:k` taken off the block
  "scale1~pin~p:input_min": [1, 0]     // field `p:input_min` pinned to it
}
```
Key `<node id>~pin~<field id>` (`pinKey`, `pinKeyOf` in `flow_mapper.dart`); value `[1, 0]` pinned, `[0, 0]` off; the second number is not used. Field ids are those of `fieldsOf`: `p:<parameter>`, `in:<port>`, `out:<port>`, `arg:<name>`. A node id is a key segment, so it never holds `~`: no node is named like a pin.

**Why this shape (decided under ADR 0029, open to the owner).** The engine reads `layout` as `{<key>: [x, y]}` of two finite numbers and refuses any other value (`crates/wyrm-flow/src/def.rs`); it does not look at the keys. So this shape deploys on every broker there is today, with no change to the engine. Spec 06 says the key of `layout` is a node id: a pin key is not one. Two ways to make it clean, both a change to spec 06 and the engine: say in spec 06 that `layout` keys with `~` belong to the editor, or give `layout.<node>` a third element (`[x, y, {"pins": […]}]`). The mapper is the only code that knows the shape.

Actions: `SetFieldPinAction(block, field, pinned)`. Goldens: `flow_pins`.

## 13. Selection and clipboard (owner decision 2026-11-09)
"Mass selection of blocks and a context menu for blocks (cut, copy, delete, create custom block, edit custom block)."

**Selection** (`flowEditor.selection`; the inspector shows a block only when exactly one is selected):
- a click on a block selects it alone; Shift- or ⌘/Ctrl-click switches it in or out of the selection;
- a drag on the empty canvas draws a marquee (1 px ember, fill ember 8 %, radius 2): the blocks it touches read selected while it is drawn and are selected when it ends; Shift adds them to the selection, ⌘/Ctrl switches them; a click on the empty canvas clears;
- every selected block has the outline of §3 (1.5 ember + ring), and its wires are drawn over the blocks;
- the header of a selected block moves the whole selection; the block under the pointer lands on the grid and the others keep their places beside it; a click (no drag) on one of several selected blocks selects it alone;
- ⌘/Ctrl+A selects all; Esc clears.

**Panning does not fight the marquee** (as Figma, Miro, draw.io): Space + drag, the middle button, the wheel (Shift: sideways) and two fingers on a trackpad pan.

**Context menu** (`FlowMenu`, the node menu's style: 260 wide, radius 10, title mono + subtitle, items 34 high with the shortcut on the right, coral for Delete; a disabled item says why in its tooltip). The right button opens it on a block (which is selected alone unless it is part of the selection), on the selection, or on the empty canvas:

| Item | On | Does |
|---|---|---|
| `Cut` · `Copy` | ≥ 1 block | the selection to the clipboard (Cut removes it) |
| `Paste` | always | at the pointer |
| `Duplicate` | ≥ 1 block | a copy one grid step down and right |
| `Delete` | ≥ 1 block | the blocks and every wire to or from them |
| `Select all` | always | |
| `Undo` · `Redo` | the empty canvas, nothing selected | disabled with `Nothing to undo` / `Nothing to redo` |
| `Tidy up` | the empty canvas, nothing selected | lays the whole flow out again by its data flow, one undo step, then fits it (§25) |
| `Fields ▸` | one block | the checklist of §12 |
| `Unpin “<label>” from block` | a row of one block | §12 |
| `Create custom block…` | ≥ 1 block | the selection becomes one custom block and one instance of it (§20) |
| `Edit custom block` | one instance of a custom block | opens its inside (§20); on any other block it is off: `Not a custom block` |

The last two are off with the reason on a broker without custom blocks (§21). `Create custom block…` stands on `extractSubflow(draft, ids)` (`flow_canvas.dart`), which cuts the selection out as `Subflow {blocks, edges, inputs, outputs}`. An edge with both ends inside stays inside. An edge from outside in becomes an input (one per outside source, so a source that feeds two inside inputs is one input). An edge from inside out becomes an output (one per inside source). A port is named after its inside end: the node for `in`/`out`, else the port without `in.`, with the node in front when two would read alike.

**Clipboard.** `Copy` writes the selection as JSON to the editor's own clipboard (`flowEditor.clipboard`, kept when another flow is opened) AND to the system clipboard, so blocks paste between flows and between windows. The format is a part of a definition (spec 06) under a `format` mark:

```
{
  "format": "wyrm-flow-blocks/1",
  "nodes":  { "<id>": { "type": "…", …config } },
  "edges":  [ ["<id>.<port>", "<id>.<port>"] ],     // only edges among the copied blocks
  "layout": { "<id>": [x, y], "<id>~pin~<field>": [1, 0] },
  "blocks": { "<name>": { …a custom block's definition } }   // only when an instance is copied (§20)
}
```
`Paste` reads the system clipboard: a text of this format pastes; any other text pastes nothing (a foreign text is never read as blocks, and never falls back to an older copy). Only where there is no system clipboard, or it is empty, the editor's own copy is pasted. Pasted blocks: the top-left corner of their bounding box goes to the pointer (the menu's place; with ⌘/Ctrl+V where the pointer was last on the canvas, else the middle of the view), on the grid; each id is kept when it is free, else it takes the next free number (`scale1` → `scale2`, `tank` → `tank1`); edges among them follow the new ids; edges to blocks outside were not copied; the pasted blocks are selected. A text over 4 MiB is not read.

**Undo and redo.** Every edit of the draft is one step: add, move (a drag of several blocks is one step), delete, paste, bind, unbind, rebind, a parameter, an operand, a form, − / +, a pin. Typing in one field is one step, and so is a run of arrow-key moves (`undoPush` with a tag). The history holds 100 steps (`undoLimit`); a new edit drops what could be redone. Undo brings back blocks, wires, config, positions and pins; the flow's id and version are not part of it (a deploy is not undone), and the selection keeps the blocks that still exist. Opening another flow starts a new history; the same flow read again (a redeploy) keeps it with its draft.

State: `selection`, `undo`, `redo`, `undoTag`, `clipboard`. Actions: `SelectBlocksAction`, `MoveBlocksAction`, `RemoveBlocksAction`, `PasteBlocksAction`, `SetClipboardAction`, `UndoFlowAction`, `RedoFlowAction`. Goldens: `flow_marquee`, `flow_selection_menu`.

## 14. Shortcuts (owner decision 2026-11-09)
"Add an info card for the dataflow with keyboard shortcuts, for intuitive behaviour like in other canvas apps."

**One table** (`flowShortcuts` in `ui/lib/flows/shortcut_card.dart`): the canvas finds the command of a key in it (`flowCommandOf`) and reads the modifiers of its pointer gestures from it (`flowGestureHeld`); the card and the menu's hints print the same rows. A shortcut that is not in the table does not exist. ⌘ is the primary modifier on macOS, Ctrl elsewhere.

| Group | Command | Keys or gesture |
|---|---|---|
| Selection | Select all | ⌘/Ctrl+A |
| | Select with a marquee | drag on the empty canvas |
| | Add to or take from the selection | Shift+click · ⌘/Ctrl+click · Shift+drag on the empty canvas |
| | Move the selection | drag a header |
| | Move by one grid step (20 px) | ← → ↑ ↓ · Shift: 10 steps |
| | Cancel, clear the selection | Esc |
| Editing | Copy · Cut · Paste · Duplicate | ⌘/Ctrl+C · X · V · D |
| | Delete | Delete · Backspace |
| | Undo | ⌘/Ctrl+Z |
| | Redo | Shift+⌘/Ctrl+Z · ⌘/Ctrl+Y |
| | Unbind a field | Alt+click · double click |
| View and flow | Pan | Space+drag · middle button drag · wheel / two fingers |
| | Zoom | ⌘/Ctrl+wheel · pinch (about the pointer) |
| | Zoom in · out | ⌘/Ctrl + `+` · `−` (× 1.2) |
| | Zoom to 100 % | ⌘/Ctrl+0 · `1` |
| | Fit all blocks | Shift+1 (at 100 % at most) |
| | View the value under the pointer | V |
| | Find a block | `/` · ⌘/Ctrl+K (the cursor goes to the palette's search field) |
| | Deploy | ⌘/Ctrl+Enter, which asks first (`Deploy this flow?`) and does nothing while Deploy is off |
| | This card | `?` |

- **Esc**, in this order: closes the card; cancels a drag in progress; closes the value viewer; clears the selection.
- **Zoom** 25 % … 200 %; the canvas stays within 200 px of the view. **The canvas is as large as its blocks** (owner 2026-11-15: "I can't scroll to the bottom and see all the blocks"): every block and 400 px past the rightmost and the lowest one, never less than 3000 × 2000 (`FlowCanvas.extentOf`). Panning, a moved block and a dropped entry reach all of it, so the last block pans clear of the legend at every zoom and takes a click there. Widget test: `ui/test/flow_reach_test.dart`. The canvas pans and zooms its transform itself (the `InteractiveViewer` only holds it), and reads every pointer in canvas coordinates through that transform, so ports, rows, the marquee and a dragged block are right at any zoom and scroll.
- **The card** (`ShortcutCard`): opened by the `?` button beside the legend and by `?`; closed by ×, Esc, `?` or a click beside it. Three groups in two columns; a key is a chip (mono 11 on `#22282D`, border `#2F373D`, radius 4), alternatives are joined by `or`. On macOS the modifiers are the glyphs ⌘ ⌥ ⇧; IBM Plex has neither them nor the arrows, so they are icons of the set (`key_cmd`, `key_alt`, `key_shift`, `key_left`, `key_right`, `key_up`, `key_down`). Elsewhere: `Ctrl`, `Alt`, `Shift`.
- **When keys are off.** The canvas takes keys while its route is on top (not under a dialog or the menu) and the focus is neither in a text field nor in the value viewer. A press on the canvas takes the focus from a text field. Space pans only then, so it still types a space.

Goldens: `flow_shortcuts` (macOS glyphs), `flow_shortcuts_ctrl`. Widget tests: `ui/test/flow_canvas_test.dart`.

## 15. Value viewer editing (owner decision 2026-11-09)
"When viewing a value, if the field can be edited it would be great to be able to save changes from the popup window."

- A field whose value is typed has an `Edit` button in the viewer's title row (beside `Copy`). The body becomes an editor fit for the type, with the hint `Cmd+Enter saves · Esc cancels` (`Ctrl+Enter` off macOS), `Cancel` and `Save` (ember) under it:

| The field | Editor | Checked |
|---|---|---|
| a parameter with choices | a dropdown | |
| a `bool` parameter | a toggle with its word | |
| a `number` / `int` parameter | a number box, mono 20; Enter saves | `Not a number` |
| a `map` / `array` parameter | a multi-line mono editor | `Not a JSON map or list` |
| a text parameter | a multi-line mono editor | |
| an operand's constant, an `invoke` argument, a `dynamic` parameter | a multi-line mono editor; read as JSON when it parses (`2` is a number, `AHU-` a text) | |
| a table typed into a field that holds one (the `table` variable's Value) | the grid itself edits (§24); `Edit as JSON` opens the multi-line editor | the bounds of a table |

- `Save` writes the field in the draft exactly as the inspector's row does: one function for both (`_setField` in the connector: `fieldEditOf` says the kind, `typedText` reads the text, then `SetBlockParamAction` or `SetOperandValueAction`). An empty text removes the value: the field goes back to its default. While the text is wrong, the reason is said under the editor in coral and `Save` is off. `Save` leaves the editor; the window then shows the new value.
- Esc leaves the editor first and closes the window next; `Cancel` is the first Esc.
- A field that cannot be typed has no `Edit`; a line under the value says why: `Read only: a wire feeds this field. Unbind it to type a value.` · `Read only: the block computes this output.` · `Read only: this input holds no typed value. Bind an output to it.` A field that gets a wire while it is edited closes the editor.
- **Explorer points stay read only in this round.** A point is written through staged changes (`docs/studio.md` §5.3 rule 3); staging from the viewer belongs to the Explorer and is not built here.

Goldens: `flow_viewer_edit`, `flow_viewer_locked`. Widget tests: `ui/test/value_viewer_test.dart`.

## 16. Owner's requirements (2026-11-09, fourth review) and what changed
1. "Some fields should be pinnable … and some … can be unpinned — through a context menu or something like it": pins per block, in the inspector, in the row's menu and in `Fields ▸`; saved in `layout` (§12).
2. "If the field can be edited it would be great to be able to save changes from the popup window": the viewer's Edit mode (§15).
3. "Mass selection of blocks and a context menu for blocks (cut, copy, delete, create custom block, edit custom block)": marquee, modifiers, the menu, the clipboard, undo and redo (§13); custom blocks are in the menu, disabled until the engine has sub-flows.
4. "An info card for the dataflow with keyboard shortcuts": the card and its one table (§14).

## 17. Keys from a binding (owner requirement 2026-11-09, ADR 0040 §1)
"I have a text block that holds a node path and it changes dynamically … I do not know how to bind the path straight into a subscribe block."

- **The key is a field.** `Point` of `subscribe`, `liveliness` and `load_value` (`key`, port `in.key`) and `Node` of `list_children` (`path`, port `in.path`) are rows with a left port: drag a wire into them like into any field. Which parameter is a key, and which one holds its scope, is the catalog's word (`params[].scope`: `key` → `key_scope`; `scopedKeyOf`).
- **The scope is asked in place.** A wire into a key of a block that has no scope opens a small card on that field (`ScopePrompt`, 320 wide, ember border, drawn over the canvas under the row; `flowEditor.scopePrompt` holds the block): `This block may read keys under`, a mono field, chips, a note, `Cancel` and `Save`.
  - The field starts with the suggestion: the block's current key's parent and all below it (`downstream/modbus/line1/level` → `downstream/modbus/line1/**`; `scopeSuggestion`); with no key, or a key right under a section, the section (`downstream/**`).
  - Chips: the suggestion, then the site's three sections (`downstream/**`, `dataflows/**`, `storage/**`). A chip fills the field.
  - It is checked as it is typed, by the engine's own rule (`scopeProblem`): not empty; inside `downstream`, `dataflows` or `storage` of this site, the section written out (no wildcard of it); the other segments key segments, `*` or `**`. While it is refused the reason stands under the field in coral and `Save` is off.
  - `Save` (or Enter) writes `key_scope` (`path_scope`) into the block's config. `Cancel` (or Esc) takes the wire away again: a key from a wire without a scope does not compile (`nodes.<id>.key_scope: required when in.key is wired`), so the editor does not leave one. A block that already has its scope is not asked again; `Cancel` then changes nothing.
- **The `Scope` row.** Once a wire feeds the key, or a scope is written, the block has the row `Scope`: read only there (no ports: a scope feeds nothing), with a pencil (`action_edit`, tooltip `Edit the scope`) that opens the card again. In the inspector it is a text field; a scope the engine would refuse says why under it.
- **`Error`.** A refused key (outside the scope, a pattern, another site) reads nothing and says why on the block's `error` output. `Error` is a row of the block while a wire feeds its key.
- **Unbinding** keeps the scope, and keeps the last key that came in as the typed key (as every parameter keeps its last value, §4).
- **A point of the tree dropped on the canvas** is a `subscribe` with its key and no scope: none is needed until a wire feeds the key. Dropped on a key field, it wires in like any source and the scope is asked.
- **Two steps of the history**: the wire, then the scope.
- **Rights are the broker's.** Whoever deploys, and whoever watches or previews, must read all of the scope; for `list_children` also the children (`<path>/*`, `<scope>/*`; ADR 0040 §4, security review 2026-11-10). The editor does not guess rights: a refusal is the engine's `permission_denied` at validate, preview or deploy, shown with the flow's problems.

Code: `scopeAsked`, `scopeSuggestion`, `scopeProblem`, `scopedKeyOf` (`flow_blocks.dart`); `ConnectPortsAction`, `RebindEdgeAction` and `AddBlockAction` open the prompt; `SetScopePromptAction`. Goldens: `flow_key_scope`, `flow_scope_prompt`.

## 18. Tree tab: the real tree (owner requirement 2026-11-09)
"The list of datapoints in the dataflow is not quite what is needed; take the tree we have in the other menu section, but it does not show nodes with values, so extend it for the dataflow, because some nodes have actions which I would also like to drop into the dataflow as a block that I could fill from other blocks and trigger."

- **One tree, one component.** The Tree tab draws the Explorer's own row (`TreeRow` in `ui/lib/trees/tree_row.dart`, 32 high here) from the Explorer's own state: the same live lists (`nodes.table`, `TreeWatchService`), the same open nodes (`nodes.expanded`: a node opened here is open there). The Explorer's look does not change: the row's additions (`tag`, `value`, `ember`, `drag`) are off unless given. The roots are what a flow may read and write: `downstream`, `dataflows`, `storage`.
- **Extended for the editor:**
  - **A value node is a row**: its type tag (`.0`, `01`, `Aa`, `≡`, `{}`) in place of the kind icon, its name in mono, its live value on the right (the editor subscribes to the children of every open node). A value the flow already uses is tinted.
  - **An open node lists its actions first**: ember `ACT`, the action's name, `<n> in`. They come from the node's own `~meta` (`actions`), read once when the node is first opened in this tab (`RetrieveDetailsAction`, quietly; kept in `nodes.detail`). Never an action of level config: a flow acts at `write` at most (spec 06 step 7).
  - **Every node opens** until its list answered empty and it has no action: a node may hold only values, which the Explorer shows in its table and this tree as leaves.
  - The compact row indents 12 per level; a leaf stands where its parent's icon does.
- **The filter** (`Find a point or action`) keeps the rows whose name holds the text, the actions whose name holds it, and the nodes above them, opened (`flowEditor.treeQuery`).
- **Dragging.**

| Dragged | Onto | Gives |
|---|---|---|
| a value | the canvas | a `subscribe` block of that point |
| a value that may be written | the canvas | a small menu where it landed: `Read` (`subscribe`) · `Write` (`set`); with Alt held, `Write` at once |
| a value | a field with a left port | a new `subscribe` wired into that field (onto a key field: the scope is asked, §17) |
| an action | the canvas | the action block (§19): `invoke` with `path`, `action`, and one argument per parameter of the action with its default; required arguments are rows of the block, the others stay in the inspector |

  A tap on a value or an action adds it at a free place, as a tap on a block type does; a tap on a node opens or closes it.
- **The two notes** under the tree say what a drop does.

Code: `_treeRows` in the connector; `blockOfEntry` (`flow_blocks.dart`) maps `key:<point>`, `set:<point>`, `act:<node>/<action>` to a block. Goldens: `flow_tree_tab`.

## 19. The action block (owner requirement 2026-11-09, ADR 0040 §2)
"The trigger block and the deploy-run block are in essence one block, only their behaviour differs."

- **One block.** `invoke` is the action block; there is no trigger block, no button block, no run-on-deploy block. Its header reads `ACT · <id> · <node> · <action>`.
- **On the block by default**: the required arguments, `Trigger`, `Ok`, `Error`. A behaviour that is set (`Every`, `Run on start`, …) becomes a row too, and so does anything wired. The older `in` (`Run when`) and `out` stay in the inspector: a definition that wires them still shows them.
- **The inspector lists its fields in groups** (11/600 uppercase headings; `groupOf`):

| Group | Fields | Editors |
|---|---|---|
| Target | `Node` (`path`), `Action` | text; static (ADR 0040 §1a: a command target takes no wire) |
| Arguments | one per key of `args`, then the action's parameters that have no key yet | as the action's `~meta` types it: choices → a dropdown, bool → a toggle, number, text; or a binding through `arg.<name>`. Typing a value or binding adds the key; emptying an optional one takes it out of the call |
| Behaviour | `Trigger` · `Run when` · `Auto run` · `Every` · `Enabled` · `Run on start` · `Run on` · `Allow bad quality` | `Trigger` bound: the binding. Unbound: the button `Run`. `Every`: a number and its unit (ms, s, min, h; written as `interval_ms`). `Run on start`: a toggle that asks first (`Run on every start?`) with the catalog's own `WARNING:` text |
| Events | `Sent` · `Ok` · `Error` | outputs to wire on; each reads when it last fired (`14:03:27`), `Error` also its code and message (`busy: queue full`) |
| State | `Output` (`out`) · `Result` · `Running` · `Last run` | read only; `Result` opens in the value viewer |

- **`Run`** calls the engine's `dataflows/<id>` ▸ `trigger {node}` on the DEPLOYED flow (`TriggerBlockAction`; inside a custom block the node is `<instance>/<inner>`). It is off, with the reason under the button, when: the broker has no trigger action; the flow is not deployed; the draft differs from the deployed version (`Deploy first: Run acts on the deployed version…`; so also during a preview); the block is disabled; the user lacks `write` on the flow. A refusal of the broker is said in words: `permission_denied` (which carries no text) → `You may not run it: this needs write on the flow and on what the block acts on`; `not_supported` → `The flow is not running`.
- **The same groups** for `set`, `load_value` and `list_children`, where the catalog gives them the fields (`behavesOf`: a `trigger` input and the event outputs). A `set` stays its point on the canvas (one row); `load_value` and `list_children` show their key, `Trigger`, `Error` and `Output`. The readers have no `Run`: the engine's trigger action is for commands.
- **In a preview** the block's trigger row reads `would send …` in the ghost colour, with the `preview` chip: what it would send, nothing is sent (the engine reports `sinks` and `sent` only).
- A wire into `Trigger`, an argument or a behaviour carries no `fires at deploy` chip: only `in` acts on a value sent at start (ADR 0040 §2, the start rule).

Goldens: `flow_action_block`, `flow_action_run`.

## 20. Custom blocks (owner requirement 2026-11-09, ADR 0040 §3)
"We cannot create custom blocks; I see the tab, but…"

- **Create.** `Create custom block…` (the menu of a selection) opens a dialog: `Name` (a free `block<n>` proposed), `Description`, then the ports the selection has — one input per outside source that feeds it, one output per inside field that feeds a block outside (`extractSubflow`) — each with its name in a field and what it is wired to beside it (`← a.out`, `→ mean.in`; the port of one copy of an instance with a list as `← j/1.result`, §31); an input also has a `default`. Names are `[A-Za-z0-9_]+`, unique among inputs and outputs together, the block's name free in this flow; what is wrong is said in coral and `Create` is off. `Create` replaces the selection by ONE instance (`<name>1`, at the selection's top-left), its wires re-routed to the instance's ports; the definition goes into the flow's `blocks`. One step of the history.
- **An instance** draws like a block: the chip `MY` (ember), its id, the block's name on the right; one row per declared input (both ports: a value or a binding; its constant is the instance's `values.<input>`, else the block's `default`) and per declared output; the last row `Open inside`. Live values come from the inner nodes: an input reads the inner input its `to[0]` names, an output the inner output `from`, under `<instance>/<inner>` in the rows of `watch` and `preview`.
- **Edit.** `Edit custom block` (an instance's menu), `Open inside` (its row, the inspector's button) and `Edit custom block` of a My blocks entry show the block's INSIDE on the same canvas:
  - the path reads `Flows › <flow> › <block>` (each part a link back to its level) with `Back` before it; after it: `<n> instances in this flow · a change here changes them all`;
  - two blocks stand for the boundary: `Inputs` (one right port per declared input; its inspector types each input's default; − / + take or add one, `in1`, `in2`, …) and `Outputs` (one left port per declared output; − / +). A wire from `Inputs.<a>` to an inner field is the input's `to` (it may feed several); a wire from an inner output into `Outputs.<x>` is the output's `from`. They are not copied, cut or deleted;
  - every tool of the canvas works there, with a history of its own; opened from an instance, the inner blocks show that instance's live values;
  - `Validate` and the preview always read the whole flow; `Deploy` is off (`Go back to the flow to deploy`);
  - `Back` (or a part of the path) writes what was drawn as the block's definition, for every instance in this flow; an instance loses the wires and constants of a port the block no longer has. In the flow's history this is one step, and only when something changed.
  A block opens inside itself never, and at most four deep (the engine's limits).
- **My blocks** (the palette's second tab):

| Group | Entries | Drag or tap | Menu |
|---|---|---|---|
| `This flow` | the flow's `blocks`: `MY`, the name, `<n> used` (or `library v<n>` when the library holds another version) | places an instance (not of the block whose inside is open: `A block cannot contain itself`) | `Edit custom block` · `Save to library` (`put_block`; needs config on `dataflows`) · `Rename` (the definition and every instance) · `Update from library` (only when the library's version is not the copied one) · `Delete` (only when no instance is left: `<n> instances use it`) |
| `Site library` | `list_blocks`: `LIB`, the name, `v<n>` | COPIES the block into this flow with the blocks it uses (`get_block`: `def` and `requires`), then places an instance; one step of the history | `Delete from library` (`remove_block`; needs config) |

  A flow copies, it does not link (ADR 0040 §3): a block of the flow with the name of a library block is the flow's own until `Update from library` replaces it. `Save to library` sends the blocks it uses first, when the library does not hold them. The library version a block was copied at is kept as an editor key of the block's `layout` (`_~lib~version: [n, 0]`; spec 06 0.2.26: the engine reads none of `layout`).
- **Clipboard.** A copied instance carries its block's definition, and the definitions that one uses (`blocks` in `wyrm-flow-blocks/1`, §13). Pasted into another flow, the definitions come along; where that flow has a block of the same name, its own stays.
- **Limits** are the engine's (64 blocks, 64 inputs and 64 outputs, depth 4, 1000 nodes, 4000 edges); beyond the dialog's checks they are said by `Validate`.

State: `frames` (a `FlowFrame` per open inside: the draft above, the block, the instance, its history), `library`, `libraryOff`. Selectors: `root` (the flow with every inside folded back), `allTypes` (the catalog with one type per custom block), `caps`. Actions: `CreateCustomBlockAction`, `EnterBlockAction`, `LeaveBlockAction`, `ResizeBlockPortsAction`, `RenameCustomBlockAction`, `RemoveCustomBlockAction`, `RetrieveBlockLibraryAction`, `PlaceLibraryBlockAction`, `SaveBlockToLibraryAction`, `UpdateBlockFromLibraryAction`, `RemoveLibraryBlockAction`. Pure code: `flow_blocks.dart`. Goldens: `flow_custom_dialog`, `flow_custom_instance`, `flow_my_blocks`, `flow_custom_inside`.

- **Read-only inputs** (spec 06 0.2.44). A block input with `read_only: true` is set by the engine, not by the flow (a `repeat` gives `row` this way). `list_blocks` names them in `read_only`. An instance draws that row without a left port, with a lock after its name (`text3`, tooltip `Set inside its block only: nothing outside binds this input`); its inspector row has no value and no link. A `repeat`'s binding editor does not offer it. Inside the block the input stays bindable from `Inputs` (`flow_custom_instance`, `flow_my_blocks`).
- **A repeat's binding** (`columns` and `values`). The inspector edits `columns` as rows `Input` (a choice of the block's inputs that are not read-only) and `Column`; `values` as `Input` and a constant (JSON when it reads as JSON, else a text). A row without an input is left out; of two rows of one input the last one counts (`flow_repeat_block`). The `map` block (palette *Data*) draws one output `column.<c>` per name in its `columns`, beside `row`, `index` and `label`.
- **A row of a repeat** (spec 06 0.2.44: an instance is its row number from 0). A `repeat` whose block is in the flow has `Open a row` as its last row and in the inspector. It opens the block's inside at row 0 as a row frame (`FlowFrame.row`); a row of an open repeated step in the Pipeline popup opens it at that row, through every custom block on the way (`OpenRepeatRowAction.ofStep`).
  - **The row bar** (40 px, under the top bar): `<repeat> › Row 3 · edge-03`, `‹`, a number field (digits; Enter shows that row; a row past the count is not asked for), `›`, `of 16` (the repeat's `count`), the state, and at the right `An edit here changes the block for every row`. The label comes from the progress rows, else from the repeat's `out` table (its `index` column and its key column); it is shown, never a key.
  - **State:** `Running` (a value of an inner node of that row came), `No instance runs at this row` (the repeat's own values came and the row's did not, or the engine said the row's nodes are `gone`), `Waiting for live values` (nothing came yet, e.g. right after a row switch), `This broker does not show the values of one row` (the watch refused the row filter: an older engine).
  - **Live values:** the editor's watch is opened again with `nodes: ["<repeat>/<N>", "<repeat>"]` (`watchNodesOf`, `FlowWatch.only`); the values held stay until that watch's snapshot, so nothing flickers. A change row's `gone: [ids]` drops those nodes' values (`SetFlowPortsAction.gone`). A row switch (`ShowRepeatRowAction`) drops every value and asks again. `Back` leaves the row and the watch shows the whole flow again.
  - **Edits** change the block definition, for every row and every instance: the bar says so. `Back` drops the repeat's `columns` and `values` entries of an input the block no longer has, or one that is read-only now (`repeatCfgKeeping`). Inner ids on the engine are `<repeat>/<N>/<inner>` (`engineIdOf`), a repeat inside an instance `m/r/<N>/<inner>`.
  - **A repeat uses its block** as an instance does (`runsBlockOf`): it counts in `<n> used` and `<n> instances in this flow`, keeps the block from `Delete`, follows `Rename`, and a copied repeat (clipboard, `Save to library`) carries its block.
  - Goldens: `flow_repeat_row`, `flow_repeat_row_stopped`, `flow_repeat_block`. Connector: `FlowRowBarConnector` (the page's `banner`).

**Not built (said, not hidden):** renaming a port of an existing block (take it away and add one); "update every flow that copied a library block" (each flow updates its own copy); the `repeat`'s `shared.<input>` ports (the catalog has no dynamic ports for them, so the canvas draws none).

## 21. A broker without ADR 0040
The editor reads what the broker can do; it assumes nothing (`FlowCaps`, `flowCapsOf`).

| Read from | Missing | What the editor does |
|---|---|---|
| a catalog parameter with `scope` | keys from a port | `Point` has no left port; a wire dragged onto it is refused: `This broker cannot bind Point (its flow engine is older than ADR 0040)` |
| a catalog type with `trigger: true` | the trigger action | the action block has the older shape (`Run when`, `Result`); a `Trigger` field, where one exists, has `Run` off: `This broker has no trigger action…` |
| `dyn_inputs.keys` of `invoke` | argument ports | an action dropped from the tree keeps the older definition (`on: rising`, only arguments with a default); arguments are typed, not bound |
| `list_blocks` answering | custom blocks | `My blocks` is off with the reason; `Create custom block…` and `Edit custom block` are off: `This broker has no custom blocks…`; a definition that has `blocks` still draws |

The Tree tab needs nothing new: it works on every broker.

## 22. Owner's requirements (2026-11-09, fifth review) and what changed
1. "Bind the path straight into a subscribe block": the key is a field with a left port; its scope is asked on the field and shown as a row (§17).
2. "Take the tree we have in the other menu section … extend it for the dataflow": the Tree tab is the Explorer's tree with value leaves and action rows; values and actions are dragged into the flow (§18).
3. "The trigger block and the deploy-run block are in essence one block": one action block, its behaviours as fields in groups, `Run` on the deployed flow (§19).
4. "We cannot create custom blocks": create from a selection, open and edit the inside, the My blocks tab with the site's library (§20).
5. The blocks of ADR 0040 §4 are in the palette in words, with their fields (`docs/flow-blocks.md`).

## 23. The third set of blocks (ADR 0044, spec 06 0.2.29)
The catalog has 125 types; the editor draws them from it. What the editor adds for them (`flow_fields.dart`, `table_value.dart`; the rows of each block are in `docs/flow-blocks.md`, "How the editor shows each block"):
- **Labels**: a parameter's `display` from the catalog is the row's label (`atan` `x` → `X`). A block's name follows the broker's rule (ADR 0042: `json_parse` → `JSON parse`). `get_node` names its key `Node`, `date_range` its `range_delimiter` `Delimiter`, `constant` its output `Value`.
- **`router`**: a case and what it routes are one field: `Case 1` ⇄ is `in.0` on the left (its value typed into `values`) and `out.0` on the right; a named case reads its name. − / + adds a case with its output and removes both with every wire into or out of them. `Single output` stands after the cases, then `Else`.
- **Readers** (`load_value`, `list_children`, `load_history`, `get_node`): an unbound `Trigger` is `Run` (§19). A refusal shows the broker's words as they came (`w (downstream of h): …: the caller does not hold write on it`: a trigger needs the rights of every `set` and `invoke` after the block too); Studio adds its own sentence only when the broker sent none. `load_history` shows its query (`Time range`, `Rollup`, `Window`) on the block, `Limit` and `Time zone` in the inspector.
- **Commands**: `date_range` `next`, `previous` and `table_page` `next`, `previous`, `first`, `last` are inputs that a sample presses. On the block each is a button (`▸ Next`) with its left port and no value; it feeds nothing (an older wire out of its echo still draws). In the inspector it is an off button with the reason: the engine has no call that presses an input of a running flow, so a wire does (a timer, a change, a point). It holds no typed constant.
- **Tables**: a value `{columns, rows}` (rows by name or by position) opens in the value viewer as a table window (§24): every row in a grid, `N rows · M columns` above it, Copy CSV and Copy JSON. A list of maps is a table only in a field that holds one (the table inputs and outputs of the Tables blocks, `list_children` and `load_history` `out`, `get_node` `actions`); elsewhere, and in the Explorer, a list stays a tree. A time column `t` reads as dates.
- **Lists of maps**: `table_map_columns` `mapping` (`name`, `from`) and the `aggregates` of `table_group_by` and `table_rollup` (`column`, `method` a dropdown of the engine's methods, `as`) are edited as rows (§6); the field writes the list.
- **Dates**: a date of the engine is microseconds since the epoch (ADR 0044 §3). `now` `out`, `date_time` `out`, `date_parse` `in` and `time`, `date_format` `in`, `date_math` `in` and `out`, `date_range` `start` and `end` show a whole number as the local date and time of this computer (`2026-11-11 12:29:03`); the viewer adds the instant in UTC and the number. `date_range` `duration` is a length, not a date. The `time_zone` of the date blocks, `load_history` and `table_rollup` is a text with a menu of zones (`UTC`, the IANA names of the main regions, `+02:00`; `date_format` also `auto`): any other IANA name or offset is typed, and the engine checks it. A range text (`date_range` `in`, `load_history` `time_range`) is a text with a menu of the named ranges (`today`, `thisWeek`, `current24hours`, `previous7days`, …); `2026-10` or `<a>/<b>` is typed.
- **Order**: `router` `single_output` and `table_recorder` `enabled`, `buffer_size`, `time_window_s`, `ignore_null` stand after the variable inputs (`tailParams`); `table_filter`, `table_remove_rows`, `table_edit_rows` keep `Expression` in the inspector.
- An older broker keeps its catalog's shape: no new section, no `display`, the readers of ADR 0040 as before. Tests: `business/test/flow_third_set_test.dart` on the catalog of 125 types (`business/test/support/catalog_0229.dart`, dumped from `wyrm_flow::catalog::value()`), the older fixtures for the older brokers.

## 24. The table window and lines that do not fit (owner request 2026-11-11)
"For table data also make a data viewer window like the one for text, but in the form of a table; and if the table is editable, let me edit the cells." And a finding: a two-line CSV typed into `table_from_csv`'s Input showed its first line only, with no sign of the rest.

**The table window** (`ui/lib/tables/table_grid.dart` in `ui/lib/overlays/value_viewer.dart`). Any table value (`{columns, rows}`, or a list of maps in a field that holds a table, §23) opens as a grid in the viewer's window (same chrome, place and resize; a first size of 640 × 440):

- Above the grid: a filter over the rows (a cell's text contains it, any case) and the counts: `40 rows · 6 columns`, or `3 of 40 rows` while it filters.
- The grid: a sticky header of the column names, the row number in a gutter (the row's place in the table, also when filtered), horizontal and vertical scrollbars. Only the rows in view are built (fixed rows of 26), so 10 000 rows scroll as ten.
- Cells by type, mono 12: a number right-aligned; `null` dimmed; a bool in amber; a map or a list as compact JSON in grey with the whole of it, indented, in a tooltip; a text of several lines as its first line and `↲ +N`; a date of the time column `t` as the local date and time (the app's `tableCellText`).
- A column is as wide as its header or the widest of its first 500 cells, within 56–320; its header's right edge drags it (40–800).
- The title row: `Copy CSV` (a comma and a header, as `table_to_csv` writes it) and `Copy JSON` (`{columns, rows}`). The type chip says `table`; the counts are above the grid.

**Editing.** A table the user types (the `table` variable's Value; a table typed into a table input or parameter: `holdsTable` and a field typed as JSON or as any value) edits in its grid. It starts from what the config holds, not from the live value; an empty one starts with no columns (`No columns yet. Add one with Add column.`), except `table_from_json`'s Input, which takes a JSON text.

| Key or gesture | What it does |
|---|---|
| a click | selects a cell |
| arrows, Tab, Shift+Tab | move the selection |
| a double click, Enter, F2, a typed character | edit the cell in place (a character starts the text with it) |
| Enter · Tab · Shift+Tab · ↑ · ↓ in the editor | keep the edit and move down · right · left · up · down |
| Esc in the editor | drops the edit |
| Delete, Backspace | empties the cell: `null` (in a CSV tab: an empty text) |
| a double click on a header | renames the column |
| `Add row`, `Add column` | add after the selected row or column (at the end without one); a new column is named at once (`column_<n>`) |
| the `⋯` menu | Rename column, Remove row, Remove column (of the selection) |

- **A cell keeps its type**: a number stays a number when the text reads as one, else it becomes a text; a bool stays a bool for `true`/`false`; a map or a list stays one when the text is its JSON; an empty cell takes a number or a bool when the text is one, else the text; an empty text leaves an empty cell `null`. Cells of the CSV tab stay texts (the block makes texts).
- **Bounds (ADR 0044 §2)** are checked before an edit is kept: at most 10 000 rows, 128 columns, a column name of 1 to 256 bytes and unique, 512 KiB of cells counted as the engine counts them (null and bool 1, number 9, text its bytes + 3, lists and maps their items + 3). A refused edit says why in coral above the grid and changes nothing.
- The first change brings `Discard` and `Save` under the grid with `Cmd+Enter saves · Esc discards the changes` (`Ctrl+Enter` off macOS). Esc drops a cell's edit first, then the changes, then closes the window. `Save` writes the table as `{columns, rows}` JSON (each row a map of every column, as the engine's `Table::to_value`) through the same path as the JSON editor (§15): one undo step, the draft changes, the preview runs again. A table typed as a list of maps, or with rows by position, is written in that one form.
- `Edit as JSON` opens the same table in the multi-line JSON editor (off while the grid has changes).
- **Read only**: a table that arrives on a wire or is a block's output (and every table in the Explorer) has no edit controls; the note under it says why, as §15.

**A CSV text as a table.** The viewer of `table_from_csv`'s Input has two tabs, `Text` and `As table`. `As table` reads the text by the engine's own rules (`business/lib/wyrm/mappers/csv_table.dart`, a mirror of `parse_csv` in `crates/wyrm-flow/src/blocks/tables.rs`: a quoted field is the text between its first and last quote, `""` a quote when it had more than two; every line ended by a break is a row; the last one only with a field; with a header, an empty name is `v<n>` and a name seen before gets `_2`, `_3`, …; without one the columns are `v1`, `v2`, …), with the block's `delimiter` (its first character) and `with_header`. A line above the grid says the rules; when a wire feeds either, it uses the value that came last and says so. A text the block refuses says `parse_error`. When the Input is typed, the grid edits and `Save` writes the table back as CSV (`write_csv`: a field with a quote, the delimiter or a line break is quoted). Read and written again, the text may change its form (quotes, the names made unique), not its table.

**Lines that do not fit** (`ui/lib/indicators/lines_text.dart`). A single-line value that holds several lines shows its first line, then a small mark `↲ +N` (the count of the lines after it; the font has no `⏎`); the whole text (at most 20 lines and 2 000 characters) is the mark's tooltip, and a click on the mark opens the viewer. In a cell narrower than 120 the mark is `+N` alone, and a bound inspector cell of several lines drops its `bound` word (its frame's colour says it), so the first line keeps room. A cut line without a break keeps its ellipsis and shows the whole of it in a tooltip (no mark). While the grid of the "As table" tab has changes, the `Text` tab is off until they are saved or dropped. Where: the value of a block's row on the canvas, the inspector's bound, output and sample cells, the Explorer's point value. The inspector's text editor of such a value already grows to its lines (up to six, then it scrolls); a form's one-line text field whose value has several lines becomes a multi-line field, so the lines are kept.

Goldens: `flow_viewer_table` (dark), `flow_viewer_table_light`, `flow_viewer_table_edit` (a cell in its editor, a change to save), `flow_lines_mark`. Tests: `ui/test/table_viewer_test.dart` (10 000 rows build and only the rows in view are built; a cell edit keeps its type and Save writes JSON; Esc order; rows and columns; bounds; a wired table is read only; the CSV tab round trip; the mark), `business/test/csv_table_test.dart` (the engine's CSV cases), `app/test/value_viewer_test.dart` (one grid per value; a saved grid is the field's value).

## 25. Large flows: the automatic layout, fit on open, Tidy up (owner findings 2026-11-15)

Seen live on a flow the agent deployed on `central` (62 blocks, 74 wires, no saved `layout`): "I can't view the dataflow", "I can't scroll to the bottom and see all the blocks". Three causes: the canvas had a fixed 3000 × 2000 size, so the blocks below it could not be reached (fixed in §14: the canvas is as large as its blocks); a flow without `layout` was placed in three columns by depth, each as tall as its blocks stacked (4 300 px here, 818 wire crossings), which does not fit the view even at 25 %; and nothing fitted it to the view when it opened. The boards and ADR 0019 say nothing of an automatic layout; these rules are decided under ADR 0029 and open to the owner.

**A definition Studio cannot read does not open** (decided under ADR 0029): the editor says so with the field and why (`The definition of flow <id> is not one Studio reads: nodes.a.type: missing.`), keeps the draft it had when it is the same flow, and holds no draft for another one, so a deploy never writes an empty or half-read flow over it (`LoadFlowAction`; test `business/test/flows_test.dart`).

**A saved place always wins.** A block with a position in `layout` keeps it, also when it overlaps another (the old editor laid out again a saved layout that overlapped; it no longer does). With no block placed, the whole flow is laid out. With some placed, only the others are laid out, among themselves, 80 px under the lowest saved block, from its left edge. The automatic places are not written until the user saves or deploys the flow, so opening a flow changes nothing (`Version <n> · deployed` stays). Code: `flowReadOf` (`flow_mapper.dart`: the draft and the ids `layout` places) and `placeFlow` (`business/lib/wyrm/mappers/flow_layout.dart`), called by `LoadFlowAction`.

**The layout** (`tidyFlow`), the same for the same definition (ids sorted, every tie broken by id; it reads neither the view nor the order of a map):
1. **Layers by the data flow.** A wire that closes a loop (a `delay` may) is left out of the layering. A block is one layer past the deepest block that feeds it; a block nothing feeds sits one layer before its first consumer, so a source stands next to the block it feeds and its wire stays short. Wires always go left to right.
2. **A long layer wraps into columns.** The flow aims at a shape 1.2 wide to 1 high (`layoutAspect`, about the canvas of a 1440 window): a column may be as tall as the square root of the area of every block with its gaps / 1.2, never less than the tallest block. A layer taller than that is several columns, 40 apart; each next block goes into the column that ends highest, so the order runs across the columns and down.
3. **The order that crosses the fewest wires.** Eight barycenter sweeps, down and up, sort each layer by the mean height of the ports its wires come from (or go to); the order that gives the fewest crossings wins.
4. **Level with the wires.** Each column's blocks move as close as they may to the height of the ports they are wired to, keeping their order and 40 px between them (an isotonic regression), first from the left, then from both sides.
5. Gaps: 120 between layers, 40 between columns and between blocks; the first block at (40, 40); every place on the 20 px grid.

On the flow above: 2 190 × 1 730 instead of 3 × 4 300, 158 crossings instead of 818 (counted as straight lines between ports, `wireCrossings`), and it opens at 38–40 %.

**Fit on open.** When a flow (or the inside of a custom block) opens and its blocks do not all show whole above the legend at the current view, the view fits them (as `Fit all blocks`: at 100 % at most). A flow too large even at 25 % shows from its top-left corner. A flow that shows whole keeps the view it has. The fit leaves the legend's strip free.

**Tidy up.** An item of the empty canvas's menu, under Undo and Redo: every block of the flow (or of the inside shown) laid out again by the rules above, saved places too; one step of the history (`TidyFlowAction`; nothing happens, and no step is kept, when every block is already there); then the view fits the flow. It has no key.

**The legend** keeps the board's size (§5: text 12, padding 8 × 12, one line 35 high on a canvas 900 wide, two lines below about 560; the zoom and `?` 34 high). It looked large because the blocks were drawn at 25 % beside it, and it covered the lowest blocks because the canvas could not pan them above it; the canvas now reaches 400 px past the last block and a fit leaves the legend's strip free.

Tests: `business/test/flow_layout_test.dart` (the real flow as a fixture in `business/test/support/flows/`: the same layout in any order, the grid and no overlap, wires left to right, the layers wrapped, fewer crossings than the old columns, a saved layout wins, a partial one, a loop), `business/test/flow_canvas_test.dart` (Tidy up is one undo step; a flow without `layout` opens laid out and not dirty), `ui/test/flow_reach_test.dart` (the last block reached by the wheel at 100 % and 25 % and by two fingers; fit on open above the legend; a flow that shows whole stays at 100 %; too large: its top-left corner; Tidy up fits; the legend's size at 900 and 480). Golden: `flow_large` (the real flow as laid out, fitted). Live: `app/integration_test/flow_large_live_test.dart`.

## 26. Block signs (owner request 2026-12-20)

Every block type has a sign: a conventional mark for what the block does (`add` is a plus, `abs` is `|x|`, `timer` a clock, `subscribe` the feed mark, `rising_edge` a step with an arrow up, `table_join` two rings). The palette and the canvas showed the class letters only, so 130 types looked the same (129 since spec 06 0.2.45, without `alarm`; 130 again since 0.2.46, with `table_append`).

**Where the signs come from.** A sign is an icon of the Studio set (`ui/assets/svg/icons/block_<type>.svg`, 24 × 24, stroke 1.8, round caps, `currentColor`), a case of `AppIcon` (`blockAdd`, `blockTableJoin`), drawn by `AppIconView`. No other icon package and no painter of its own: one style, one weight, tinted like every icon. A sign is drawn at 14 to 16 px, so it has at most two or three parts. Signs that share a meaning share a part: an arrow to the right under a mark is "to text" (`base64_encode`, `url_encode`, `json_stringify`, `date_format`), to the left "from text"; a frame of a table, rows or columns is a table block; a calendar is a date block.

**The chain** (studio-rules 2, 3):
1. `models/lib/block_glyph.dart`: `BlockGlyph`, one case per engine type with its wire name, one per palette section (`groupMath`…), `generic`, `custom`.
2. `business/lib/wyrm/decode/block_glyph.dart`: `blockGlyphOf(type, category)` reads the wire name once.
3. `app/lib/mappers/icon_mappers.dart`: `BlockGlyphIcon`, one exhaustive switch to `AppIcon`.

**Fallback.** A type with no case takes the sign of its palette section (`BlockCategory`, which now has `progress`); a type in a section Studio does not know takes `blockGeneric` (a box with two ports). Today no type falls back: 130 of 130 have their own sign (`wasm` uses `mode_wasm`, the same mark as a WASM link). A custom block (`MY`, `LIB`, an instance, the inputs and outputs blocks of its inside) has one sign, `blockCustom`.

**Where a sign shows.**
- Palette, Blocks and My blocks tabs: the sign in a box tinted by the class (§2). The sign takes the place of the class letters: the class stays as the colour and as the first word of the tooltip (`FX · scale: out = k × in + b…`). On My blocks the two groups (`This flow`, `Site library`) say which is which.
- Canvas: the sign in the header, in the kind's ink, in place of the bordered letters (§3). The kind stays as the header's colours.
- Inspector: the sign before the kind line (`▢ LOGIC BLOCK`), 14 px, `#8E979C`.
- Not in the Pipeline popup: a step's pill holds the step's state mark, and a second mark there would read as a state.

**A new block type.** Regenerate `business/test/support/catalog_0246.dart` from the engine (its header says how). `business/test/block_glyph_test.dart` then fails with the type's name. Add: the drawing `block_<type>.svg`, the `AppIcon` case (in file order; `ui/test/app_icon_test.dart`), the `BlockGlyph` case, the line in `BlockGlyphIcon`. `app/test/block_icon_test.dart` fails when two types share a drawing or a drawing is unused. To leave a type on its section's sign on purpose, name it in `_sectionSign` of the test.

Goldens: every `flow_*` board with a palette or a block, and `design_icons` (the set).

Redrawn 2026-12-21 (spec 06 0.2.46): `load_value` (an arrow down into a tray, no longer like `min`), `table_from_json`, `table_from_map`, `table_to_json`, `table_from_csv` (a table and the mark of the format on the side it comes from or goes to: `{` for JSON), and the new `table_append` (two tables, one under the other).

## 27. Trigger ports (ADR 0077 §2, spec 06 0.2.46)

The catalog says what each port is for: `kind` of a type (`trigger`, `binding`, `mixed`) and `roles` per port (`trigger` for an input that fires, `event` for an output of events). Studio takes both from the catalog only (`NodeType.nature`, `NodeType.roles`); no list of block names. A catalog before 0.2.46 has no roles: there the command inputs and the `trigger` of a type the engine runs by hand count as trigger ports.

- **Canvas.** A trigger port is a triangle that points into the block; an output of events is a diamond. Free: the outline on the block's ground; bound: filled (teal, or ember for a write). Other ports stay round. A `kind: trigger` block has a small ember triangle in its header after its sign (tooltip `Trigger block: it acts when a trigger port fires`).
- **Tooltip.** The port and the inspector row of a trigger port say what fires it: an event, or a value that differs from the one before; a start value, a constant and null never fire it.
- **Inspector.** Every unbound trigger port is a `Run` row (§19). `Run` calls `dataflows/<id>` ▸ `trigger`: `{node}` for the `trigger` of a block the engine runs by hand (`trigger: true`: the action block, `set`, the table editors), `{node, port}` for any other trigger port (`counter` `reset`, `table_page` `next`, `run` `start`). The rules of §19 stay: off while the draft differs from the deployed flow, off when not deployed, refusals in words. A broker before 0.2.46 gets only `{node}`.

## 28. Table editors (ADR 0077 §1)

`table_add_row`, `table_edit_rows`, `table_remove_rows` change the table of a `table` variable of the same flow.

- **`table`** (`editor: node_ref`, `of_type: table`) is a dropdown of the blocks of that type the editor may name. The engine resolves the id to the nearest block of that id, from the editor's own level outwards (`edits::check`); Studio does the same (`nearestBlock`). On the top canvas these are the flow's table variables. Inside a custom block entered from an instance they are the block's own, then those of each level around it that no nearer block of the same id hides.
- **No such variable.** An id whose nearest block is missing, or is no `table`, reads `No table variable of this flow has this id` under the field; the id stays in the menu so it is read beside the warning. A custom block opened from the palette stands in no flow: the levels around it are not known, so an id that is not in the block gives no warning (an id that is there and is no table still does).
- **Reference line.** The canvas draws a thin dashed line from the editor's header to its variable's header, with a small ring at the variable. It is no wire: nothing hit-tests it, so it is not dragged, not selected and not unbound by a double click. A variable of an outer level is not on the canvas, so it has no line.
- **A fed variable.** When a wire feeds the variable's `in` (at the level that has the variable), the engine refuses to edit it. The editor's header shows a caution mark, the line turns amber, and the `table` field says `This variable takes its table from a wire, so the engine refuses to edit it…`.
- **`cells`** (and `row`; `keys: {editor: column, of: table}`) are rows of a column and a value (the rows editor). The column offers the columns of the variable's live table and takes any other text. A value reads as JSON when it is JSON (`7`, `true`), else as text; an empty value is null. A `cell.<column>` input stays off the block until a wire or a pin puts it there.
- **A cell's port follows its column.** One change of the rows where one column goes and one comes is a rename: the wire into `cell.<old>`, a wire from its echo output and the port's pin move to `cell.<new>`. A column that only goes takes its wire and its pin with it. The config, the wires and the pins change in one state (`SetParamPortsAction`), one undo step.

## 29. The condition builder (ADR 0077 §3)

A parameter whose `items` have operators grouped by kind (`items[].groups`) is a list of conditions: `table_filter`, `table_edit_rows`, `table_remove_rows`. The inspector draws it as one builder, not as rows.

- **A condition** is a line of column, operator and remove; under it its value, the tools that move it up and down (none for the only line) and the port button. The operators are the catalog's `choices`, narrowed to the column's kind from the live table (`groups`: number + time for numbers, text + time for texts, bool for flags, `any` always, an operator in no group always; all of them when the kind is not known). Signs for the comparisons (`=`, `≠`, `<`, `≤`, `>`, `≥`), words for the rest, in English and Ukrainian.
- **The operator a condition holds is always in its menu.** When the live table says the column holds another kind of value, it stays last in the menu, in amber, as `<operator> (does not suit this column)`. An operator this Studio has no word for (a newer engine's) shows under the engine's name, takes one value, and is written back as it was.
- **Types.** The operator, the match, the kinds of the groups and the filter's mode are enums in `models` (`CondOp`/`CondOperator`, `CondMatch`, `ValueKind`, `FilterMode`), each read from its wire name in one place (`fromWire`). `ui` has its own (`ConditionOp`, `ConditionMatch`, `PassMode`) with the words; `app/lib/mappers/flow_condition_mappers.dart` maps between them. The builder hands on typed edits (`ConditionItemEdit`), never a JSON text and never a wire name.
- **The form of the value** follows the operator: none (`no_value`: `is_empty`, `is_true`, …); one field; two fields `From`/`To` for `between`; chips for `in`. An item of `in` is added with Enter, so it may hold a comma. `between` is good with two numbers; any other stored value (`1,2,3`, one number) reads `Between takes two numbers. The broker refuses this value (spec 06 0.2.49).`, as the engine matches no row with it.
- **Values stay as stored.** An edit writes only the condition it changes. A value whose text and operator did not change keeps its stored type and form: a list `["a,b", "c"]` stays that list, a text of one space stays, a number stays a number. A changed value is typed by its operator: a number or a bool for a comparison, the text for a text operator (`equals 5` compares with the text `5`), `[low, high]` for `between`, a list for `in`.
- **A new condition** starts with the first operator and no column. It stays in the builder only, out of the draft, until it names a column and an operator: the engine refuses a condition without them. A group enters the draft with its first such condition. A condition that is in the draft stays there while it is edited.
- **A value from a wire.** Each condition has the port `value.<n>` (numbered through the whole list, a group's conditions in place). The link button puts it on the block; bound, the field shows what comes in, read only.
- **The port follows its condition.** Remove, move up or down, and a change of the groups renumber the conditions; the wire into `value.<n>`, a wire from its echo output and the port's pin go with their condition to its new number. The wire and the pin of a removed condition are removed. All of it is one state (`SetConditionsAction` → `SetParamPortsAction`) and one undo step. The whole list typed in the viewer has no memory of which condition was which: there a port keeps its number while a condition of that number exists.
- **Match All / Any** for the list (the block's `match`, folded into the builder while no wire feeds it), one level of groups with their own match and their own move and remove tools, and `mode` keep/remove for the filter.
- **Advanced** switches to the `expr` text. While it is not empty the expression picks the rows; going back asks first and empties it.
- **Bounds.** At most 32 conditions (`Add` is off and says so) and at most 256 items in an `in` list (the field says so and the item is not added). The editor also refuses to write a longer list typed in another way.
- **Counts.** A filter shows `<count> of <total> rows` from its live outputs.
- **On the canvas** the port of a condition is labelled by its column and, for a comparison, its sign (`n <`); an operator said in words is said by the builder only.

## 30. Column pickers (ADR 0077 §5)

A parameter or an item key with `editor: column` or `columns` and `of: <port>` is picked from the columns of the live table that comes into that port (for a table editor, `of: table` names its variable, and its live table is read). `column` is a text with the columns in a menu; `columns` is an ordered list (add, move up, move down, remove). With no live table known, a column is typed as free text. Item keys of a list of maps (`table_map_columns` `mapping.from`, `table_join` `rename.from`) take the same menu in the rows editor.

- **Several columns are stored as a list of names** (`["name", "Flow rate, m3/h"]`), which the engine's `name_list` reads; a name keeps its spaces and commas. The picker hands the list on typed (`RowColumns` → `PickColumnsAction`). A comma text of an older draft (`name,zone`) is read as its names and becomes a list at the next change. No column picked is `null`.
- **A repeat's `columns`** (`{<input>: <column>}`, catalog `values: {editor: column, of: in}`) offers the columns of the repeat's live table in the `column` cell of its rows; `values` (constants) has no menu.
- **Keys of a list of maps.** The header of a key the catalog marks `required` carries ` *`; its tooltip says `Required field` and the catalog's description of the key.

Goldens: `flow_trigger_ports`, `flow_table_editor`, `flow_conditions`, `flow_conditions_empty`, `flow_conditions_advanced`, `flow_condition_forms`, `flow_condition_forms_uk`, `flow_table_no_table`, `flow_columns_field`.

## 31. Each: an instance made once per item (spec 06 0.2.47, ADR 0076 amendment 2026-12-21)

An instance of a custom block (`block:<name>`) may carry `each: {items: [<text>], input?: <block input>}`. The engine's compiler makes one copy of the block per item at deploy: copy `n` (from 0) is `<instance>/<n>`. It puts the item where a path of an `invoke` or `set` block inside has `{item}` as a whole segment, and gives it to the block input `input` as a constant. The raw `~def` holds no copies. Studio shows them from the list.

### Model

- **Edges.** `FlowEdge` keeps the instance as its block and the copy in `fromCopy` / `toCopy`. `<id>/<n>.<port>` is read as a copy only when `<id>` is an instance with the key `each` and `<n>` is a decimal number without a leading zero. It is written back the same way (`sourceWire`, `targetWire`). Every block-level operation (delete, rename, marks) works on the instance.
- **Logic.** `business/lib/wyrm/flow_each.dart`: `eachOf`, `cfgWithEach`, the checks, `eachEdited` (one edit of the list with its wires), `eachRefusalsOf`. Off means the instance has no `each` key.
- **The copy shown.** `flowEditor.shownCopies` (instance → copy) is editor state, not part of the definition. The default is copy 0.

### Inspector: the `Each` section

Under the rows of an instance of a custom block (`EachSection`).

- **Switch.** On writes `each: {items: []}` and turns the wires of the instance's outputs into wires of copy 0. Off removes the key and the copy numbers (one wire per input is kept, and one of the copies' wires between the same two ports).
- **Items.** One row per item: its copy number, the text, move up, move down, remove. The section says that the number of a copy is the place of its item and that wires move with their item.
- **Add.** A box of several lines and `Add`. The text is split on white space, `,` and `;` (no item may hold them), so a pasted column adds every line.
- **Input.** `Item goes to input`: `None`, or an input of the block that is not read-only and has no constant in `values`.
- **Checks, as you type**, with the engine's rules, under the item they are about: empty, starts with `~`, a character outside `[A-Za-z0-9_.-]`, longer than 128 bytes, in the list twice (the later one). More than 1000 items is said on the list. The input: not an input of the block, read-only, a constant in `values` too.
- **Place.** An instance inside a block that an instance with a list uses, or that a `repeat` runs, takes no list: the switch is off and the section says why.
- **The engine's words.** A refusal of Validate or Deploy that names `nodes.<id>.each…` is shown in the section: `.items[<i>]` under item `i`, `.input` under the input, the rest on the list.

### Wires

- The engine refuses an edge from `<instance>.<port>`: Studio never writes one. A wire drawn from an output of the instance reads the copy shown (`<instance>/<n>.<port>`); the copy picker of the block chooses it before the wire is drawn. A wire into an input feeds every copy (`<instance>.<input>`) and replaces the wires into that input, those of single copies too.
- **Inside a custom block** the rule is the same at the boundary. A wire from an output of the instance to `Outputs.<x>` is the output's `from: "<instance>/<n>.<port>"` (the copy shown); a wire from `Inputs.<a>` into the instance is `to: ["<instance>.<input>"]` (every copy). A `to` or `from` that names one copy is read as a wire of that copy (`edgeOfEnds`), drawn as on the flow's own level, and written back the same way (`FlowEdge.writtenSource`, `writtenTarget`).
- **`Create custom block…`** (§20) keeps the copy. A copy outside the selection that feeds it stays the source of the new instance's input (`<instance>/<n>.<port>` → `<block>1.<input>`); two copies are two inputs, and the dialog names each (`← j/1.result`). A wire from the selection into one copy still feeds that copy alone. When the instance with the list is in the selection, the new block's `to` and `from` name its copies.
- **A wire stays with its item.** Moving an item numbers the copies again and the wires with them. Removing an item removes the wires of its copy in the same undo step.
- **A copy not in the list.** A wire that names a copy past the list is drawn in the fault colour with a chip `Copy n`. The section counts such wires and offers `Remove them`. This is the state right after the switch goes on (copy 0, no item yet) and of a definition edited elsewhere.

### Canvas

- The header of the instance has a chip `×N` (the number of copies).
- Under its rows is the copy picker `‹ n · item ›`. The block shows the live values of that copy's outputs. The wires of the copy shown are drawn full, the wires of other copies dim.
- **Several wires into one input.** A definition may have a wire of each copy into one input (`j/1.result` and `j/2.result` → `a.in`). A wire is all of its six parts: both blocks, both ports, both copies (`FlowEdge`, `WireRefVm`), so each is a wire of its own.
  - *Drawn.* Wires between the same two ports would be one line: their middles part, one chip `Copy n` on each (the lines part by 240 at most; when that is too little for the chips to lie side by side, only the wire under the pointer has one). An input with one wire is drawn as before.
  - *Picked.* The line or the chip of such a wire lights it, drags it to another input or off, and unbinds it with a double click or an Alt-click. The others stay. One step of the history. A wire let go on its own line is a click that slipped: nothing changes. A chip names both copies when both ends have one (`Copy 0 → 1`); a wire of no copy has none.
  - *The wire the input shows* (`wireInto`): the first whose copy its block shows, else the first. The value of the field, its source, `Unbind` in the inspector, and a drag, a double click or an Alt-click at the port are about this one. The input shows the next one then. An input that loses one of several wires stays bound: the last value is kept as its typed value only when the last wire goes.
  - *Replaced.* A new wire into an input, or a wire moved to it, replaces all the wires that are there (§4), as before. A wire of one copy moved to another input of its instance (`j/1.a` → `j/1.b`) stays that copy's: it replaces that copy's wire there and leaves those of the other copies. A wire of every copy into that input (`j.b`) goes too, for the other copies as well: Studio keeps one source for each copy's input.
  - *The switch off* makes the copies' wires from one output into one input one wire.
- `Open inside` opens the block as the copy shown runs it: the row bar of §20 with `Copy n · item`, the picker, `of N`, and `An edit here changes the block for every copy`. The engine's ids of a copy (`<instance>/<n>/<inner>`) have the shape of a repeat's row, so the frame, the watch list and the bar are the same code (`FlowFrame.row`, `RowBarView.copy`).

### Steps

`flowStepsOf` inlines the block of an instance with a list once. A step inside is one row of the pipeline, `<instance>/<id>`, with `FlowStep.copies` (copy `n`: step `<instance>/<n>/<id>`, label = the item). An empty list makes no step. See `flow-progress.md` §10.

### Not built

- A new wire into one copy (`<instance>/<n>.<input>`). Such a wire is read, kept, numbered again and moved between the inputs of its instance; the canvas cannot draw a new one. A wire let go on an input of the instance feeds every copy, and that is the usual case. The port has no place that says "this copy alone", so a new wire would need a gesture or a question of its own at each drop on an instance. It would also need a rule for the wire of every copy that is there already: the engine takes both, and the copy would get the values of two sources. A value for one item is made inside the block, from its item.

Goldens: `flow_each_empty`, `flow_each_filled`, `flow_each_invalid`, `flow_each_canvas`, `flow_each_fanned`, `flow_progress_popup_copies`. Tests: `business/test/flow_each_test.dart`, `ui/test/each_section_test.dart`, `app/test/flow_each_test.dart`.
