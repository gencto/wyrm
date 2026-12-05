# Views builder — work front

Boards: canvas page "Views builder" (`Views`, `ViewEditor`, `ViewEditorMimic`, `ViewEditorAction`, `ViewEditorBind`, `ViewEditorPublish`, `ViewRun`, `ViewKiosk`, `ViewConfirm`), read 2026-12-05. Owner 2026-12-05: Studio needs an overview of the projects, a flow that creates a project (name, tag, version …) and the builder itself. What exists: the views lab (`genui-views.md`), kept projects, preview windows, the tray (`docs/studio.md` §7.9).

## Where the boards and the owner's decisions differ

The boards were drawn before 2026-12-02/05. The decisions win:

| Board | Decision |
|---|---|
| `wy/plant/storage/views/pump-station` | A project lives in Studio on the computer; the broker holds no screens (ADR 0057). |
| `https://plant.local:8445/view/pump-station` | Studio serves `/viewer/<id>` itself (ADR 0057). |
| "Viewers still see v4 until you publish" | Kept: *Publish* makes a version (a snapshot kept in Studio); the viewer and the kiosk show the last published version, the editor works on the draft. ADR 0057 decision 5 ("served as it is now") changes to this. |
| "Who may open it: operator, engineer, admin" | Kept: Studio's server asks the gateway who the viewer is (`/api/me` with the viewer's own session) and refuses a role that is not listed. |

## One document format

The builder and the assistant (GenUI) write the same document: A2UI messages over the catalog `wyrm:views`. The builder is an editor of that document, not a second format. The catalog grows to `wyrm:views/0.2`: `Grid` (12 columns; a child has a span per width: desktop, tablet, phone), `Canvas` (fixed size, children at x, y, w, h, drawn in list order), the parts of the board's palette that are missing (Gauge, Table, Input, Select, Tabs, Link, Repeat, Shape, Pipe, Image, Tank, Valve, Motor, Fan), `rules` (colour by state, first true wins), `showWhen`, a value's `convert` (scale, decimals, unit, value map). Bindings, page variables (`{pump}`), `confirm`, `enabledWhen` and the three actions are already there (`genui-views.md` §3).

## Style guides (owner, 2026-12-05)

Customization is not written into each project. A **style guide** is a set of tokens of its own (colours, type, radii, spacing, density, the look of each catalog part) that replaces the default guidelines. Studio has one (it also styles what the assistant generates); a project names a guide instead of carrying styles, so projects stay light and one change restyles the platform and every project that uses the guide. A project never stores colours or sizes in its documents: parts name roles (`variant`, `emphasis`, state), the guide resolves them. Later: an element that gives customization for everything through the same tokens. In the model from phase 1: `ViewProject.style` (the id of a guide; none = Studio's). The guide editor is a phase of its own (12).

## What a project may do, and taking a publication back (owner, 2026-12-05)

- **Project permissions** are set in *New view* and *Details…*, kept with the project (not in its documents). The first one: **May set values** (`writes`, off by default): off, the project only shows, and `wyrm.set` / `wyrm.invoke` are refused by the host (preview window, viewer) whatever a page asks; on, each write still passes the confirm and the viewer's own rights. More permissions go to the same place when they are named. An artifact's own switch (ADR 0058 §6) and the site's switch (§7) can only narrow this.
- **Unpublish** takes the publication back: the versions stay in Studio, the state reads `vN withdrawn`, and no viewer or kiosk opens the project until it is published again (which makes the next version).
- **One page for "not there"**: the viewer answers an id that is unknown, never published, withdrawn, or not open to the viewer's role with the same page, *This view is not available* (HTTP 404 on the web), and names no reason: a link must not tell a stranger which projects exist. The author sees the reason in Studio (the state in Views). On the desktop, a preview window is the author's tool and shows the draft; when its project is removed while it is open it shows *This preview is no longer available* (`PreviewGone`).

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
