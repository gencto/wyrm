# Views builder — work front

Boards: canvas page "Views builder" (`Views`, `ViewEditor`, `ViewEditorMimic`, `ViewEditorAction`, `ViewEditorBind`, `ViewEditorPublish`, `ViewRun`, `ViewKiosk`, `ViewConfirm`), read 2026-12-05. Owner 2026-12-05: Studio needs an overview of the projects, a flow that creates a project (name, tag, version …) and the builder itself. What exists: the views lab (`genui-views.md`), kept projects, preview windows, the tray (`docs/studio.md` §7.9).

## Where the boards and the owner's decisions differ

The boards were drawn before 2026-12-02/05. The decisions win:

| Board | Decision |
|---|---|
| `wy/plant/storage/views/pump-station` | A project lives in Studio on the computer; the broker holds no screens (ADR 0057). |
| `https://plant.local:8445/view/pump-station` | Studio serves `/viewer/<id>` itself (ADR 0057). |
| "Viewers still see v4 until you publish" | Kept: *Publish* makes a version (a snapshot kept in Studio); the viewer and the kiosk show the last published version, the editor works on the draft. ADR 0057 decision 5 ("served as it is now") changes to this. |
| "Who may open it: operator, engineer, admin" | Changed (owner, 2026-12-08): a project names **company groups**, not roles. Studio's server asks the gateway who the viewer is (`/api/me` with the viewer's own session) and serves the project only to the people of a listed group, and to admins. See "Who may open" below. |

## One document format

The builder and the assistant (GenUI) write the same document: A2UI messages over the catalog `wyrm:views`. The builder is an editor of that document, not a second format. The catalog grows to `wyrm:views/0.2`: `Grid` (12 columns; a child has a span per width: desktop, tablet, phone), `Canvas` (fixed size, children at x, y, w, h, drawn in list order), the parts of the board's palette that are missing (Gauge, Table, Input, Select, Tabs, Link, Repeat, Shape, Pipe, Image, Tank, Valve, Motor, Fan), `rules` (colour by state, first true wins), `showWhen`, a value's `convert` (scale, decimals, unit, value map). Bindings, page variables (`{pump}`), `confirm`, `enabledWhen` and the three actions are already there (`genui-views.md` §3).

## Style guides (owner, 2026-12-05)

Customization is not written into each project. A **style guide** is a set of tokens of its own (colours, type, radii, spacing, density, the look of each catalog part) that replaces the default guidelines. Studio has one (it also styles what the assistant generates); a project names a guide instead of carrying styles, so projects stay light and one change restyles the platform and every project that uses the guide. A project never stores colours or sizes in its documents: parts name roles (`variant`, `emphasis`, state), the guide resolves them. Later: an element that gives customization for everything through the same tokens. In the model from phase 1: `ViewProject.style` (the id of a guide; none = Studio's). The guide editor is a phase of its own (12).

## What a project may do, and taking a publication back (owner, 2026-12-05)

- **Project permissions** are set in *New view* and *Details…*, kept with the project (not in its documents). The first one: **May set values** (`writes`, off by default): off, the project only shows, and `wyrm.set` / `wyrm.invoke` are refused by the host (preview window, viewer) whatever a page asks; on, each write still passes the confirm and the viewer's own rights. More permissions go to the same place when they are named. An artifact's own switch (ADR 0058 §6) and the site's switch (§7) can only narrow this.
- **Unpublish** takes the publication back: the versions stay in Studio, the state reads `vN withdrawn`, and no viewer or kiosk opens the project until it is published again (which makes the next version).
- **One page for "not there"**: the viewer answers an id that is unknown, never published, withdrawn, or not open to the viewer (its groups, below) with the same page, *This view is not available* (HTTP 404 on the web), and names no reason: a link must not tell a stranger which projects exist. The author sees the reason in Studio (the state in Views). On the desktop, a preview window is the author's tool and shows the draft; when its project is removed while it is open it shows *This preview is no longer available* (`PreviewGone`).

## Who may open (owner, 2026-12-08)

A project names the **company groups** whose people may open its published version (*Who may open* in *New view* and *Details…*; `groups` of the kept entry). Nothing of this is on the broker: no section in spec 01, no grant, no gateway change. The rule is one function, `viewerServes` in `business/lib/wyrm/views/view_access.dart`, which Studio's viewer server calls with `/api/me` of the viewer's session before it serves a project.

- **This gates screens, not data.** Every value and action of a viewer still goes through the gateway with the viewer's own session and grants. A person who may not open a project may still read the same keys in Explorer when the grants allow it; a person who may open it sees only what the grants give.
- **No group named**: everyone who may use the viewer (everyone who logs in).
- **Groups named**: a company account opens it when one of its groups (`groups` of `/api/me`, ADR 0060) is a listed group, matched as the gateway's role map matches a group (`Method::roles_for`): from an OIDC method the claim value as it is, case included; from an LDAP method the DN in any case, or the value of its first RDN in any case (`OT-Engineers` names `CN=OT-Engineers,OU=Groups,DC=corp`; a name in a later RDN does not). The kind comes from `source_kind` of `/api/me`; when it is missing, the value as it is.
- **Admins always open it**: the session reaches `wy/<site>/sys` at `config` by the gateway's rule (the first grant that matches decides, capped by `max`; ADR 0009: only the admin role reaches `sys`).
- **A local account** carries no group, so it opens a project only when no group is named, or when it is an admin.
- **Projects kept before groups**: their old `access` held gateway roles. A role list is never read as groups (a group may have the name of a role). A non-empty one is kept as `legacyRoles` and the project opens for **admins only** until its *Details…* are saved; the dialog says so and names the old roles, and the inspector reads "admins only". Saved with no group, the project opens to everyone, as the notice says.
- **Suggestions**: under the field, Studio offers the groups it knows: the company groups of the account logged in and the groups other kept projects name. Studio sees no other list of groups; any other name is typed.

## Status (2026-12-13, branch `studio/genui-lab`)

| Phase | State | What is there | What is left of it |
|---|---|---|---|
| 1 Project model and store | done | tags, description, `style`, who may open, `writes`, versions `v1…`, `withdrawn`, pages' titles, who changed it (`storage/lib/src/view_projects.dart`, `ViewProjectEntry`) | export / import as one file (`wyrm-view-project/1`) |
| 2 Views workspace | done | rail item *Views*, filter All / Published / Drafts, the inspector: Open, Edit, Details…, Publish, Unpublish, Remove…, versions | the board's cards with thumbnails (a table today), Duplicate, Export, the kiosk link, *publish again* of an old version |
| 3 New view | done | name → id, tags, description (a memo), who may open, *May set values*, start: empty or the demo plant | start *from a device*; a first page of kind grid or canvas (an empty project starts with a Column) |
| 4 Open in Studio | done | the run page under Studio's bar: live values, state, Full screen (the preview window), Edit; read-only without `writes` | "You may not read this" in place of a part |
| 5 Editor, grid page | done | `Grid` part (12 columns, a cell per width, rows); the draft model (`decode/view_draft.dart`); slice `viewEditor`, one `EditViewDraftAction(ViewEdit)`, undo / redo (100), a save after each edit; the page: palette tiles, Layers, Pages as cards, the stage with a press to pick, the cell's steppers, properties, a part's ↑ ↓ ✕ | live values on the stage; dragging to place and resize; a search in the palette; rename / remove a page, the first page, a page's variables |
| — Menu | done | tab *Menu*: a page, a group of pages, one item per child of a variable's node (a page or a group); add, move, into / out of a group, remove (`views/view_menu.dart`) | rename a group |
| 6 Data | done | *Bind…* beside each property: the site's tree from its sections (nobody answers for `wy/<site>` itself), values with type and "writable", a key relative to the page's variable | dragging a node from Explorer; the value "now"; convert (scale, decimals, unit, value map); dimming nodes of another type |
| 7 Actions | done | *On press*: Nothing / Set a value / Run an action / Open a page, *Ask first*, *Enabled when*; `action`, `confirm`, `enabledWhen` round-trip (`decode/view_action_form.dart`) | an action's arguments, *After it runs*, Bind… for the action's key, a check that the action exists |
| 8 Rules | done | section *Rules* of the picked part: *Show when* (a key, `=` `≠` `>` `<`, a value) on every part but the root; *State by rule* on Value, Lamp, Symbol and Text (rules in order, the first that holds gives Normal / On / Warning / Alarm / Off; add, remove); the catalog's `showWhen` and `rules` (`genui-views.md` §3.4; `decode/view_rules_form.dart`, `catalog/bind.dart`) | Bind… for a condition's key; moving a rule up or down; a hidden part's mark on the stage and in Layers; `enabledWhen` with the other comparisons; a rule on a Card or a Button; closing the gap a hidden part leaves in a Column |
| 9 Canvas page | part | `Canvas` part (a sheet of a fixed size scaled to fit, `boxes` beside `children`, list order = drawing order; `genui-views.md` §3.5); *+ Mimic page* in *Pages* (1280 × 720, the size is the root's `width` / `height`); a new part gets a box of its type's size, a step from the last; *Place on the canvas*: X, Y, Width, Height as numbers; ↑ ↓ move a part behind or in front; `Canvas` in the palette (a sheet inside a grid's cell); `Stack` (boxes in percent of its own area, nothing scaled, a child without a box fills it) and `Image` (an http(s) address, a disk cache, `refresh`; `genui-views.md` §3.6), both in the palette, *Place in the stack* in percent; **dragging on the stage** (`ui/lib/views/view_placed.dart`): a part of a canvas or of a stack is dragged to its place, the picked one has a handle in its bottom right corner that changes its size; a move snaps the corner to 8 units on a canvas and 1 % in a stack and leaves the size alone, the handle snaps the size and leaves the corner; the part that was dragged is picked (the press picks the deepest part, the drag belongs to the holder's child); one drag is one edit and one undo; **alignment and guides** (2026-12-13): on a canvas a side or the middle of the dragged part that comes within 6 units of a side or the middle of another part goes to it and not to the step, the handle's side does the same, and a guide (a line across the sheet) is drawn while the drag lasts; in a stack the part goes to the 1 % step only and the guide shows where it lies on a line of another part; **the parts of a mimic** (`genui-views.md` §3.7): `Symbol` kinds `tank` (with `level` in percent), `valve`, `motor`, `fan`, a symbol takes its box on a canvas; `Shape` (`rect`, `ellipse`) and `Pipe` (straight or a bend, `flow`), both in the palette and both take a state by rule | dragging a part from the palette onto the stage, and between holders; keys (arrows, Delete); a list to choose a symbol's `kind`, a shape's `kind` and a pipe's `route` from (typed as words today); a pipe drawn through several points; SVG pictures and pictures kept in the project; a background property of a canvas (today: an `Image` as the first child); zoom of the stage; the page card says *free* for a canvas and a column alike; a drag by touch on a page that scrolls (the scroll takes a vertical drag; the builder is used with a mouse) |
| 10 Publish and the viewer | part | Publish / Unpublish make and take back versions in Studio; who may open by company groups (`view_access.dart`, "Who may open") | the publish checks; Studio's server and the viewer build (ADR 0057), which call `viewerServes`, the "not available" page, the kiosk |
| 11 Assistant and artifacts | not started | | the assistant composes into the draft; the `Artifact` part (ADR 0058) |
| 12 Style guides | not started (`ViewProject.style` is in the model) | | a guide as data, Studio's guide, the editor |

**Next:** phase 10 (publish and the viewer: Studio's server and the viewer build, ADR 0057); what is left of phase 9 is in its row.

**Checked live** (macOS, the demo plant): the preview window, the tray, Full screen. **Not clicked live:** the Views workspace's actions, New view / Details…, the run page's bar, the builder (palette, Menu, Bind…, On press); widget tests cover them, and rendered images of the properties panel (properties, *Rules*) and of a mimic page on the stage.

**Found live by the owner and fixed** (each with a test): a button's label overflowed in the picked menu row (a `Button` now cuts its label); *Bind…* asked the site's root, which nobody answers; the Bind button was stretched inside its field (it stands beside the field, as the flow inspector's link button).

**To know before going on:**
- The catalog id is still `wyrm:views/0.1`: adding `Grid` breaks nothing; it becomes `0.2` with the first breaking change `showWhen` and `rules` (phase 8) are additions too.
- Phase 8 also corrected *Enabled when* of phase 7: a full key typed there was written without its leading `/`, so the page did not read it; it is written as `/wy/…` now (documents made before are read as they are: open the part and type the key again).
- A new connector needs a `connector-lines` entry in `tool/rules_baseline.json`; the owner allowed adding it for each new screen's connector, named in the report (`views_page` 55, `view_run_page` 104, `view_editor_page` 108).
- `EditViewProjectAction` (a kept project handed to the views lab) has no button now: *Edit* opens the builder. The lab stays under System for raw documents.
- The live test of the preview windows is `app/test_driver/preview_app.dart` (flutter_driver); `integration_test` cannot show a preview.

## Phases

Each phase ends usable and merged into the branch with its tests; the lab stays under System as the tool for raw documents.

1. **Project model and store.** `ViewProject`: id, name, tags (free labels, the list filters by them), description, style, pages, draft, versions `v1…` (each: number, who, when, documents), who may open, created/changed. `ViewProjects` keeps drafts and versions; kept projects of today are read as a draft with no version. Export/import as one file (`wyrm-view-project/1`).
2. **Views workspace** (rail item *Views*, board `Views`): the list with *All / Published / Drafts*, a card per project (thumbnail, state `v4 published` / `v4 · draft changed` / `never published`, pages, who and when, tags), the detail panel (Open, Edit, the draft's note, the link, who may open, versions with *publish again*, Duplicate, Export, Remove…). The tray's menu and the preview windows read the same store.
3. **New view flow**: name → id (proposed from the name, checked unique), tags, description; start *empty*, *from a template* (the lab's samples) or *from a device* (a node: one page with a part per point by its type); first page *grid* or *canvas*. Ends in the editor on the draft.
4. **Open in Studio** (board `ViewRun`): the running view inside Studio: page tabs, `live · <site>`, the user, the version, *Full screen* (the preview window), *Edit*; "You may not read this" in place of a part; the write confirm of `ViewConfirm`.
5. **Editor, grid page** (board `ViewEditor`): top bar (pages, Desktop/Tablet/Phone, zoom, Preview, Publish…), left *Elements / Layers / Pages*, the stage, right *Properties / Data / Actions*. Add from the palette, select, move and resize on the grid, per-width spans, delete, undo/redo, autosave of the draft.
6. **Data** (board `ViewEditorBind`): *Bind…* opens the tree filtered by the type the property needs, the key relative to the page variable, the value now, convert and what shows without a value; a node dragged from Explorer makes the part its type asks for.
7. **Actions** (board `ViewEditorAction`): on press *run an action / set a value / open a page*, *Ask first*, *Enabled when*, *After it runs*; pages with variables.
8. **Rules**: colour by state, show when.
9. **Canvas page** (board `ViewEditorMimic`): fixed-size page scaled to fit, absolute placement, snap guides, layers as drawing order, the symbols and pipes.
10. **Publish** (board `ViewEditorPublish`): the checks (every binding reads, action targets, pages reachable), who may open, version n+1; then Studio's server and the viewer build (ADR 0057 steps 1–4), the kiosk (`ViewKiosk`).
11. **Assistant and artifacts**: the assistant composes into the project's draft (the GenUI boards); the `Artifact` part (ADR 0058).
12. **Style guides**: a guide as data (tokens → the theme extensions of `ui` and `ViewDensity`), Studio's guide, a project's `style`, the editor of a guide.

Order of work: 1 → 2 → 3 → 4 give the overview and the creation flow the owner asked for first; 5–9 are the builder; 10 needs ADR 0057 step 1 (the web run), which can go in parallel.
