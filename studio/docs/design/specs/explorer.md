# Explorer

Boards: `Main` (device selected, a point selected, review drawer), `Actions` (node menu and action groups), `ActionDetail` (one action), `PropertySheet`. Canvas source: `../canvas/Main.dc.html` and the others named.

## 1. Regions (1440 wide)

| Region | Size | Background | Border |
|---|---|---|---|
| Top bar | min height 56, padding 8 × 16, gap 12/20, wraps; on the desktop it is the window's title bar (below) | `#0E1113` | bottom `#252B30` |
| Rail | 76 | `#13171A` | right `#252B30` |
| Tree | flex 1 1 260, max 300 | `#13171A` | right `#252B30` |
| Workspace | flex 999 1 560 | `#0E1113` | — |
| Inspector | flex 1 1 320, max 360 | `#13171A` | left `#252B30` |

**Side panels are resizable (proposed; the boards are fixed).** Drag the inner border of the tree or the inspector to change its width: tree 200–520 (default 260, 240 below 1100 wide), inspector 280–640 (default 320); the workspace never gets less than 480, so on a narrow window both panels shrink to their minimum first. The 8 px handle shows the `col-resize` cursor and turns its 1 px border ember on hover, drag or focus; a double click restores the default; with the handle focused, ← and → move the border by 16 px. Each viewer's widths are kept across restarts (`SidePanels`, `docs/studio.md` §6.5).

Top bar, left to right: logo (mark + `WYRM` Unbounded 700 16, letter-spacing 0.08 em + `Studio` 14 `#A3ABAF`) · site switcher (height 40, radius 8, border `#2F373D`, fill `#161A1D`: status dot 8, site name mono 14, **route** `via edge · central` 12 `#8E979C`, chevron) · search (flex 1 1 280, max 520, height 40, placeholder `Go to a node, action or link`, `⌘K` key cap) · right: **Review and apply** (ember filled, count badge 22 high on `#0E1113`, count text `#F3A766`; disabled outline when 0) · account avatar 40 round.

**Owner decision 2026-11-09: no window frame on the desktop** (`docs/studio.md` §7.1; the boards draw none either). The top bar is the window's drag area; a double click on its empty space maximizes or restores. macOS: the native close, minimize and zoom buttons stay at the left and the logo starts at 92 instead of 16 (16 again in full screen). Windows and Linux: minimize, maximize / restore and close (46 × 32 each, icons 16) sit in the window's top right corner over the bar, and the bar's content ends 138 from the right edge; the Review drawer starts 32 lower, under them. The smallest window is 1180 × 680, so the inspector is always there on the desktop.

## 2. Tree
- Header: `TREE · <SITE>` (12, 600, uppercase, 0.06 em, `#8E979C`).
- **Filter field** under it: height 36, radius 6, fill `#1D2226`, border `#252B30`, search icon, placeholder `Filter`. Filters the loaded nodes by name; matches keep their ancestors open.
- Rows: height 40 (32 compact), radius 6, indent 10 + 16 × depth; chevron 14 (rotates 90° open); kind icon 16 (`node_*` icons: folder, link, conn, device, flow, lock); name **IBM Plex Mono 13**, 400 (600 when selected); then optional chip (run mode: 11, padding 2 × 6, radius 4, fill `#22282D`, ink `#A3ABAF`), optional meta (count or `draft`, 12, `#8E979C`), optional status dot 8 (teal connected, amber connecting/quarantine, coral failed).
- Selected row: fill `#2A1F16`, icon ember; on the selected row a `⋯` button (32 × 32, fill `#3A2A1C`, ink `#F3A766`) opens the node menu (§5).
- Footer (12, `#8E979C`, top border): `The tree shows data only.` `sys/**` `is edited in` Links, Access, Sites `and` System, the four as links to those workspaces.

## 3. Workspace for a device (other kinds: §3a)
1. **Key line**: the full key in mono 13 `#8E979C`, last segment `#ECE9E1`, then a **Copy key** icon button 28 × 28 (copies the full key, §6). Each segment from the section down to the parent is a link (owner 2026-11-11): pointer cursor, text/1 and an underline on hover and keyboard focus, Enter/Space or a click selects that node exactly as a click on its tree row (the tree opens and scrolls to it). `wy`, the site and the last segment (the node on screen) stay plain text; the section is a link only when the tree lists it.
2. **Title row**: the node's **name** (last key segment) in mono 26/600; when its `~meta` has a display name (not empty, not the name again), that display name in sans 26/600 with the name in mono 13 `#8E979C` under it (owner 2026-11-11; a flow keeps its name as the title: its display name is its description), a status pill (24 high, radius 12, `Connected` teal on `#15302A`; `Connecting` amber, `Failed` coral, `Stopped` grey), and under it one subtitle line 14 `#A3ABAF`: `<kind> · unit <n> · <host>:<port> · last read <hh:mm:ss>` (from the node's `~meta` and its connection), then, for a flow only, its display name. Name and subtitle are one line each with an ellipsis and the full text as a tooltip: a display name can be a sentence, a segment 50 characters. Right side: **Ping** (outline 40) and **Actions ▾** (outline 40, opens the action menu, §5).
3. **Tabs** (44 high, current one with a 2 px ember underline): `Points 9` · `Parameters` · `Actions 7` · `History` · `Audit`. A count is plain 12 `#A3ABAF` text after the label, not a pill.
4. **Toolbar** (padding 16 × 24, gap 8): `Add point` (outline, fill `#161A1D`), `Import CSV or DSA tree`, `Apply profile` (quiet outline), and on the right `Filter points` (240 wide, height 40). Buttons are the device's own actions; a button whose action the user's level does not allow is disabled with the reason as a tooltip.
5. **Points table** (border `#252B30`, radius 10, fill `#13171A`, horizontal scroll under 860):

| Column | Width | Content |
|---|---|---|
| select | 44 | checkbox 16, ember when checked |
| Point | 1.5fr | staged dot (6, ember) when edited · name mono 13 `#ECE9E1` · display name 13 `#8E979C`, ellipsis · trend icon of a recorded point (§3b) |
| Register | 1.1fr | mono 13 `#C5CBCE` (`HR 40003`, `Coil 00001`, `IR 30001`) |
| Type | 0.9fr | mono 13 `#A3ABAF` (`float32`, `bool`) |
| Unit | 0.6fr | `°C` or `—` |
| Poll | 0.9fr | `1 s`; when staged: ember 600 and `was 1 s` (12) under it |
| Value | 0.9fr | mono 13, **without** the unit |
| Quality | 1fr | ring dot 7 + word: good teal filled, uncertain amber ring, bad coral filled, `not applied` grey ring |
| Write | 0.5fr | `RW` `#ECE9E1` or `R` `#8E979C` |

   Header row 40, 12/600 uppercase 0.04 em `#8E979C`. Rows 40 (32 compact), bottom border `#1D2226`; selected row fill `#1D2226`; staged row fill `#191714`. Under the table: `Values update live. Edits are staged in this session; nothing is written to the device until you apply.` (13 `#8E979C`). **No Time column**: the time of the selected point is in the inspector.

   Rows are the device's **points** only. Its diagnostic values (`status`, `error`, `requests`, `errors`, `timeouts`, `exceptions`, `reopens`, `last_rtt_ms`, `avg_rtt_ms`) are not points: `status` drives the pill, `last read` the subtitle, and the counters are a **Diagnostics** section in the inspector when nothing is selected **(proposed)**.

## 3b. History tab (owner 2026-12-19)
A point is **recorded** when the historian keeps its values. Studio learns it, in this order, from:
1. the node's own meta: `has_history` of its list row (spec 02 `view=list` key 16, the overlay of ADR 0016), or `attr.history` of its full meta. Every role that reads the point sees it; no `sys` right is needed;
2. the watch groups already in the state (`historian.groups`, loaded by the History screen), only for a role that reaches `sys`.

Explorer starts no `sys/history` read of its own and adds no broker call (`ExplorerView.recordedOf`, `recordedRows`).

1. **No point picked**: the tab lists the node's recorded points: `RECORDED POINTS · <n>` (section label), the note `The values of this node that the historian records. Select one to see its trend and rows.` (13 text/4), then a table (border line/1, radius 10) with the columns **Point** (name mono 13, display name 12 text/4 under it), **Unit** and **Value** (mono 13, live). Rows 48. The list ignores the Points filter and keeps a recorded diagnostic value. A click on a row picks that point.
2. **No recorded point**: a card (ground/1, border line/1, radius 10): `The historian records no value of this node.` (title, 600) and, under it, `To record a value, add it to a watch group on the History screen.`; a role without `config` on `sys/history` reads `To record a value, ask an administrator to add it to a watch group on the History screen.` Explorer has no action that adds a watch, so the card has no button.
3. **A point picked**: the quiet small button `← All recorded points` first, then the range tabs (`1 h` · `24 h` · `7 d`), the trend and the rows, as before. The button clears the selection (as Esc): the list comes back, and the inspector shows the node again.
4. **Layout**: stacked, not side by side. At 1024 the workspace is about 680 wide, too narrow for a list beside a trend.
5. **Points tab**: a recorded point has a trend icon (`ui_trend`, 14, text/3, 22 × 22 target, radius of a chip) after its name, with the tooltip and the semantic label `Open the history of <name>`. A click on it opens History with that point picked, in one state (`OpenPointHistoryAction`: the point and the tab, then its meta when missing and its history). A click elsewhere on the row selects the point as before.

## 3a. Frames by node kind (proposed)
The node's kind picks the frame. It comes from its place, its profile (`is`) and its actions, in this order (`business/lib/wyrm/kinds.dart`, `nodeKindOf`; it agrees with the tree icon):

| Kind | Rule | Pill | Subtitle | Header buttons | Tabs |
|---|---|---|---|---|---|
| folder | a section (`downstream`, `dataflows`, `storage`, `upstream`), a plain node | — | `folder · <n> children · <display>` | Actions ▾ | Contents · Parameters · Actions · History · Audit |
| flow | `wy:flow`, or `dataflows/<f>` | `~val` state: `v2 deployed` teal, `v2 stopped` grey, `v2 · error` coral, `not deployed` | `dataflow · deployed by <who> · <error> · <display>` | **Edit dataflow** (opens the flow editor route; needs read), Actions ▾ | Parameters (a **State** section from `~val`: state, version, deployed by, since, error; then attributes) · Actions · Audit |
| broker | `wy:broker`, or `upstream/<u>` | `connected` child: Connected / Offline | `broker · <attr.root> · <n> children · <display>` | Actions ▾ | Contents · Parameters · Actions · History · Audit |
| link | `wy:link`, or `downstream/<l>` | the link's `sys/links/<id>/state` | `<driver> link · <display>` | Actions ▾ | Contents · Parameters · Actions · History · Audit |
| storage | anything under `storage/` | — | `storage · <n> children · <display>` | Actions ▾ | Contents · Parameters · Actions · History · Audit |
| connection | profile holds `conn` | its `status` | `<driver> connection · <host>:<port> · <display>` | Actions ▾ | Contents · Parameters · Actions · History · Audit |
| device | profile holds `device`, a `<vendor>:<model>` profile, or the node has `add_point` (a modbus folder under a device too) | its `status` | as §3.2 | Ping, Actions ▾ | Points · Parameters · Actions · History · Audit (§3) |

- **Only a device** gets Points, Ping, Add point, Import CSV or DSA tree and Apply profile (§3.3–3.5).
- **Contents**: a table of the node's children (columns Name: mono name with the display name under it · Kind: a node's kind word, or a value's type and `RW` · Value: with its unit, `—` for a node). Selecting a node row opens it in the tree; selecting a value shows it in the point inspector (§4). A link's or a connection's diagnostic values (`status`, counters) are not rows: `status` drives the pill, the counters are in the inspector's Diagnostics.
- A tab kept from the node before stays when the next node has it; else the frame's first tab shows.
- Inspector with nothing selected: label = the kind (`Folder`, `Dataflow`, `Broker`, `Link`, `Storage`, `Connection`, `Device`), title = the name; a flow shows its State section; a Parameters section only when the node has `edit` or `cfg`.

## 4. Inspector
- **A point selected**: label `POINT`; the display name sans 18/600 with the name mono 12 `#A3ABAF` under it, or the name mono 18/600 when it has none (owner 2026-11-11); the node inspector likewise shows a display name as its title with the name under it; value mono 22 with unit, one line with an ellipsis; quality · time (12); the view button (`ui_view`) opens the value whole in the value viewer (`docs/studio.md` §6.8). Sections (12/600 uppercase): **Register** (Area, Address, Data type, Word order: 2 columns, fields 36 high), **Value** (Unit, Scale, Precision: 3 columns), **Polling** (segmented 250 ms · 500 ms · 1 s · 5 s; `staged · was 1 s` in ember on the right), **Write** (`Writable` switch, `Turning this on needs config level`), **What the tree will publish** (the `~meta` and `~val` it produces, mono 12, on `#0E1113`). Every field is built from the point's `~meta.cfg` with `param_form` and stages its change (§7).
- **Nothing selected** (proposed): label `DEVICE`, the device's parameters as the same form (from `cfg`), then Diagnostics (counters, last RTT). Not a raw key/value dump of `~meta`.
- No close button: the inspector is part of the layout.

## 4a. Actions of a point
A point is a leaf: it is no row of the tree and has no node menu, so its actions are on the **Actions** tab of its node while it is in the inspector. The tab then shows `Actions of <point>` with the point's cards, and `Actions of <node>` with the node's own under them; with no point picked there is no such heading and only the node's cards. The point's `edit` has no card: its fields are the point's inspector (§4), and one point has one staged edit.

A card of the point opens its form in the inspector (key `…/<point>/~act/<action>`, the rights on the point) and its answer comes under the point's cards, before the node's; the answer of a node's action stays under the node's cards. An action belongs to the node or to the point it was picked on (`nodes.actionPoint`), also when both have one of that name (`ping`, `remove`). It is closed when its point leaves the inspector. An action of the node stays picked when a point is picked, as before.

## 5. Menus
- Node menu (tree `⋯`, right-click, long press; also **Actions ▾**): width 300, radius 10, fill `#1A1F23`, border `#3A4249`, shadow; items 38 high grouped under headers from the action `group`, label + level hint (`config`, `write`, `read`) on the right, danger items `#F0A28D`; an item with parameters ends in `…` and opens the action form (board `ActionDetail`). Footer row: `Copy key` with `⌘⇧C`.
- The action groups and order come from `~meta.actions` (`group`, `display`); the menu never hard-codes them.
- Readable names (owner 2026-11-11, everywhere in Studio): an action, a parameter, a result column or a snake_case enum choice reads as its `display`, else its name made readable by the broker's own rule (ADR 0042, `wyrm_core::display::humanize`, ported in `business/lib/wyrm/labels.dart` with the same tests): sentence case, acronyms and names as its word list writes them, a unit suffix in brackets (`a_ab` → `A ab`, `unit_id` → `Unit ID`, `timeout_ms` → `Timeout (ms)`, `base_url` → `Base URL`). The raw name stays in reach: the tooltip of a form label or a menu item, the mono line of an action card. Choices with digits or other signs (`f32_wbswap`, `1m`, `pkg:modbus`) are ids and stay as they are; the value sent is always the raw one. Keys and the tree never change.
- Renaming a node (ADR 0042 §4): a connection, a device or a point of the driver framework takes an optional `display` (`Display name`) in its Add form and in `edit`, where its current name is the default. Edit with only a new name is a rename; the key, the tree and the path stay. A `display` that the form prefilled with the node's name and the user cleared is the one empty field Studio sends (`""`): it clears the name. Any other empty optional field is left out, also an empty `display` of an Add form or of an app action that did not prefill one, so the action's own default stands (`argsToSend`, `clearedNames` in `business/lib/wyrm/calls.dart`). The new name shows as the title of the inspector and in ⌘K once the node's list row changes; the tree keeps the key.

## 6. Selection, multi-select, copy (proposed where the board is silent)
- Points table: click a row selects it (inspector shows it); the checkbox toggles it into the selection without moving the inspector; ⌘/Ctrl-click toggles; Shift-click selects the range; the header checkbox selects every row that passes the filter; Esc clears.
- With 2 or more checked, a selection bar replaces the toolbar: `<n> selected` · `Copy keys` · `Set poll…` · `Record in history…` · `Remove…` (each only when the user's level allows it) · `Clear`.
- Tree: single selection; ⌘/Ctrl-click and Shift-click add rows to a selection for `Copy keys` only.
- Copy: **Copy key** (button by the key line, menu footer, `⌘⇧C`) copies the full key `wy/<site>/downstream/…` of the current node; with several rows checked, `Copy keys` copies one key per line. A toast `Key copied` / `3 keys copied` for 2 s. Plain `⌘C` copies the selected cell's text.

## 7. Staging and review
Edits to points (poll, register, unit, writable, add, remove) are staged in the session, not sent. `Review and apply <n>` opens the drawer (width min(500, 100 %), scrim `rgba(5,7,8,0.66)`): title `<n> staged changes`, `Site <site> · applied with your rights: <user>, <role> (<level>)`, one card per change (op chip, key, `field from → to`, the level it needs and whether the user has it), and the footer `Each write is checked by the link and recorded in sys/audit/<link>. A value shows only after it is read back.` with `Apply <k> changes` and, when some need a higher level, `Ask an admin for <m>`.

A staged action that answers (`returns map`: `export`, `create_from_sunspec`) keeps its answer when it is applied, where an action that runs at once keeps its own: the result under the node's actions, shown while that action is selected. A staged action that is refused shows the broker's message in the drawer and stays staged. A staged action that answers `{success: false, message}` is not applied either: the apply stops there, it and the changes after it stay staged, its answer is not kept as a result, and the drawer says `<Action title> did not succeed; the changes after it were not applied.` with the key and the action's own message under it (no status: the action has none).

After an apply the drawer lists, above the change cards, the applied actions that answered: one `good` notice each (the notice of the design system, radius 8, `goodTint` / `goodLine`), `<Action title> answered` with the node's short key in mono under it and a small quiet `Show` at its right. `Show` goes to Explorer, selects that node on the Actions tab with the action picked and closes the drawer, so the result is on screen; for an action of a point, its node with the point in the inspector (§4a). The drawer stays open for them when nothing is staged anymore (`Review and apply` is disabled at 0 and could not open it again). An action is listed when its answer says something: any row that is not null and not a bare `{success: true}`; an acknowledgement is not listed, and the drawer closes as before. The list goes away as the refusal's message does: with a new stage, a new apply, or `Discard all`.

The result under the action cards has `Save as…` (quiet, small) at the right of its title row. It asks for a folder and writes the answer there as indented JSON, `<node name>-<action>.json`: the rows as they came, one row as that value, several as an array, with nothing cut (the table on screen shows the first 200 records and six fields; the file has all). A file of that name is never replaced (` (2)`, ` (3)`, … before the extension), and the file gets its name only when it is whole. The text is put together from the lines the answer already keeps (`ActionAnswer.lines` with `rowLines`, the row boundaries): there is no bound of its own; the answer is as large as the gateway let the invoke answer. A toast says `Saved <path>` (good, 3 s), or `Cannot save the answer` with why (bad, 8 s: disk full, no access, or the system did not write it).

Bytes in an answer are `{"$hex": "<hex>"}`, on screen and in the file: the one form a broker reader turns back into bytes (the storage's `import`). A driver branch (`wyrm-driver-branch/1`) has no form for bytes and holds none.

**An exported document** is an answer that is one JSON object as text: the storage's `export` answers the text itself, the `export` of a connection, a device or a folder a map of it alone under `json`. The screen shows the document indented, and the file is that text to the letter (`ActionAnswer.document`), so it goes back in as it is: the storage's `import` takes it as `file` (or pasted into `data`), the `import` of a driver's node takes it pasted into `json`. That `import` declares no file parameter, so its form has no file picker.

## 8. States
Loading (tree rows as skeletons, table header with 6 skeleton rows) · empty device (`No points yet` + `Add point`, `Import CSV or DSA tree`) · offline (banner under the top bar, values greyed, quality `stale`) · no rights for an action (disabled with the reason) · action error (`{code, message}` under the form, verbatim).

## 9. Checklist
- [x] Site switcher shows the site and its route (`via edge · central`)
- [x] Filter field in the tree
- [x] Tree names in mono 13; chips, counts, dots as §2
- [x] Key line with Copy key; last segment highlighted
- [x] Key line segments are links to their node (widget test `key_line_test.dart`)
- [x] Status pill and subtitle line; Ping and Actions ▾
- [x] Tabs: Points, Parameters, Actions, History, Audit; counts as plain text
- [x] Toolbar: Add point, Import CSV or DSA tree, Apply profile, Filter points
- [x] Table columns exactly: select, Point (+ display name), Register, Type, Unit, Poll, Value, Quality, Write; no Time
- [x] Row height 40; staged marks; selected fill
- [x] Diagnostics out of the points table
- [~] Point inspector with the five sections; device inspector when nothing is selected — Word order is read-only, derived from the `dtype` suffix; Precision is disabled (the modbus driver has no such parameter)
- [~] Multi-select, selection bar, Copy key / Copy keys, ⌘⇧C — plain ⌘C copies the selected point's value (the table has no cell selection)
- [x] Review drawer as §7
- [x] Goldens: device with a point selected, nothing selected, review drawer open, empty device, offline
- [x] Frames by node kind (§3a): the device frame only for devices; a flow with its state and Edit dataflow; Contents for the rest. Goldens: a flow selected, a folder selected
- [x] History tab (§3b): the recorded points listed while no point is picked; Back to the list; the empty card with the History screen named. Goldens: `explorer_history_list` (+ `_1024`), `explorer_history_point` (+ `_1024`), `explorer_history_empty` (+ `_1024`)
- [x] Trend icon by a recorded point's name (§3b.5), only for recorded points; one action opens History with the point. Golden: `explorer_points_recorded` (+ `_1024`); app tests `recorded points`
- [x] Long names (§3.2): name and subtitle one line with an ellipsis and a tooltip; the node menu header, inspector title, tree names, table cells and key line end in an ellipsis. Golden: a long name and display name at 1100; widget test at 1440, 1100, 900 and 760

## 10. Found in the app (screenshot 2026-11-08)
1. Site switcher shows `edge` only; the route is missing.
2. Tree has no Filter field; the footer text differs (`Right-click a node…`); keep the board's text and links.
3. Key line has no Copy key button and does not highlight the last segment.
4. Title row lacks the status pill, the subtitle, Ping and Actions ▾.
5. Tabs lack Audit; counts are pills.
6. The toolbar row is missing (Add point, Import, Apply profile, Filter points).
7. Table has Point, Type, Value, Quality, Time, Write: no select column, no Register, Unit, Poll; units are glued to values; a Time column the board does not have; rows are ~56 high instead of 40; names are bold sans instead of mono with a display name.
8. Device diagnostics (`status`, `requests`, `errors`, …) are listed as points.
9. The inspector shows a raw `NODE` dump (`key`, `is`, `Actions`, `CFG`) with a close button instead of the point/device inspector.
10. No multi-select and no copy.

11. (2026-11-08) A flow showed its display name (a sentence) as the title and overflowed the title row and the node menu header; it showed the device frame (Ping, `Points 0`, Add point, an empty points table) with the subtitle `node`. Fixed by §3.2 and §3a.

**Decided in the app (owner to confirm):** the points table scrolls under 720, not 860: at 1440 the workspace is 784 wide, and at 860 the Quality and Write columns were hidden.
