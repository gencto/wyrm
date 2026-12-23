# ADR 0058 — HTML pages in a view project, written by Claude, fed by the view's paths

**Status:** accepted 2026-12-23 (owner: "HTML pages from Claude", "the chat must have every ability to extend the UI, for views, dataflows and so on"); proposed 2026-12-05. Step 1 is done, nothing else is built: read the amendments of 2026-12-23 at the end, they win over the text above them. Touches ADR 0057 (published views), ADR 0041 (Claude connector, remote MCP), ADR 0025 (DQL), ADR 0014 (history), ADR 0009 (gateway trust), PR #71 (`studio/genui-lab`), `studio/docs/design/specs/genui-views.md`.

## Context

The owner (2026-12-05): Studio should be able to take in Claude's artifacts, which call an API for data nodes. Claude builds a page for viewing, with its own visual logic, quickly; the data is given by the view, with paths Claude knows from DQL or from the data paths of MCP.

What exists:

- A view project (PR #71) is pages of A2UI documents drawn by genui with the `ui` catalog. A page reads keys through `{"path": "/wy/…"}` bindings; the view bridge (`ViewBridgeService`) subscribes them with the viewer's session and rights, lists `~children`, reads unit and decimals from `~meta`; writes go through `RunViewAction` after a confirm (`genui-views.md` §3.1).
- History: `~val?history=` with the reader's `subscribe` right (ADR 0014). DQL: stored queries with `get_table` filtered by the reader's own `auth`; ad-hoc `run` with its author's rights (ADR 0025).
- Claude reaches the tree through `wyrm-mcp` (Desktop extension, Claude Code) or the gateway's `/mcp` (claude.ai, ADR 0041): `tree_list`, `node_meta`, `value_get`, `value_watch`, `history`, `spec`; changes after a dry run and an approval token.
- An artifact on claude.ai is an HTML page hosted there, private to its owner. No public API lets a third-party app fetch it. Claude Code reads one of the person's own artifacts by its link (the Artifact tool's `read`, raw HTML).

A genui page can only be what the catalog draws. A chart of a kind the catalog does not have, a floor plan with points on it, a custom gauge or a table with its own logic needs code. Claude writes such code well and fast as one HTML file. The question is how that file gets data without getting the viewer's credentials.

## Options

| | How the page gets data | Verdict |
|---|---|---|
| A | **A page of the project, kind `html`, in a sandbox; a host bridge gives it data.** Studio (preview window, lab) and the viewer that Studio serves (ADR 0057) draw it in a sandboxed frame and answer its requests with the viewer's session. | **Recommended.** One way for desktop and web, rights and confirm as for genui pages, no token in the page. |
| B | The page calls the gateway itself (`/api/ws`, REST) with a token. | Refused. A token inside third-party code; CORS; any key the token reaches. |
| C | The artifact stays on claude.ai and reads through the WYRM connector there (`/mcp`, ADR 0041). | Works today for a person exploring in Claude, with their own sign-in; not an operator screen: lives outside WYRM, needs the public `/mcp`, nobody else sees it. Kept as it is, not built on. |
| D | Studio pulls the artifact from claude.ai by its link. | Not possible: no public API for a private artifact. Replaced by the two ways in decision 4. |

## Proposed decision (option A)

1. **An artifact is a frame placed in the viewer's layout** (owner, 2026-12-05: "робим щось типу іфрейму для артифакта"). The viewer keeps its critical elements (the project's header, the alarm banner, the menu, the breadcrumbs); inside the content the person places the artifact as they like:
   - **a part of a page**: a catalog part `Artifact` in an A2UI document, beside other parts (`{"component": "Artifact", "file": "plan.html", "height": 360}` in a `Column`, `Row`, `Card`), sized by its container like any part;
   - **the whole content**: a page of kind `html` (`{"id": "plan", "kind": "html", "file": "plan.html", "title": "…"}`) whose artifact fills the content area under the frame, at every density (desktop, panel, phone, kiosk).

   The artifact is told the size it has and the density (`wyrm.layout`: `{width, height, density}`, again on every change) and adapts to it; it never draws over the frame. Each artifact declares `reads`, `writes` (key patterns, Zenoh wildcards) and `queries` (stored DQL queries) where it is placed. The file is one self-contained HTML page (≤ 1 MiB). The Checks tab shows what each artifact declares and what the viewer may not read or write.

2. **The sandbox (not negotiable).**
   - Web: `<iframe sandbox="allow-scripts" srcdoc="…">`, never `allow-same-origin`: the page's origin is opaque (`"null"`), it reaches no cookie, no storage of the gateway origin, no token.
   - CSP inside the page: `default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; connect-src 'none'`. Scripts are inline only: a plant network is often offline, and a CDN is a supply-chain risk. A page that needs a library carries it.
   - Desktop: the same document in a WebView with the same CSP and no network. Which WebView package works on macOS inside the engines of `desktop_multi_window` (the preview windows) is checked before it is chosen; not assumed.
   - The host answers only messages whose `event.source` is its own frame, and refuses any key outside `reads`/`writes`, any query outside `queries`.

3. **One bridge protocol, `wyrm-bridge/1`, the same on WebView and iframe** (`postMessage`, plain JSON). The host injects a small `wyrm.js` that the page uses:

   ```js
   wyrm.subscribe(["wy/plant/…/temp"], (key, {v, q, t}) => draw(key, v));
   wyrm.list("wy/plant/downstream/bacnet/sim", children => …);
   const rows = await wyrm.history("wy/…/temp", {range: "24h", rollup: "avg", interval: "5m"});
   const table = await wyrm.query("dql:energy_by_line");   // get_table of a stored query
   await wyrm.set("wy/…/sp", 22.5);                         // the host asks the person first
   await wyrm.invoke("wy/…/pump", "start", {});             // the host asks the person first
   ```

   Values come from the view bridge's subscriptions (the reader's rights, the bridge's batching); history from `~val?history=`; tables from `get_table` of a stored query, already filtered by the reader's `auth`. No ad-hoc DQL `run` from a page. Writes go through the confirm of `ViewSurface` and `RunViewAction`, one at a time (`genui-views.md` §3.1). Units and decimals come with each value from `~meta`, as for genui pages.

4. **How a page gets into a project.** A project lives in Studio on the computer, not on the broker (ADR 0057), so a page goes into Studio:
   - **A person imports it.** *Import page* in the lab takes an `.html` file into the project; the Checks tab shows what it declares.
   - **Claude puts it in.** Studio's server (ADR 0057) answers on loopback only `PUT /studio/api/projects/<id>/pages/<file>` with a token Studio shows once (*Allow Claude to add pages*); the page arrives as a draft the person accepts in the lab before it is part of the project. Claude Code reaches it with a small tool beside `wyrm-mcp`; it can take an artifact the person made on claude.ai by its link (Artifact `read`, raw HTML of the person's own artifact) and put it through. Nothing of it goes to the broker.

5. **Claude knows the bridge.** `wyrm-mcp`'s `spec` tool returns `wyrm-bridge/1` (the API above, the manifest fields, the limits, the CSP) and an example page; a skill in `.claude/skills` says how to find the keys (`tree_list`, `node_meta`, DQL) and write the page. Without it, pages would call an API that does not exist.

6. **Writing is an option of each artifact, off by default** (owner, 2026-12-05: "дати артифактам опцію вкл викл встановлення параметрів"). An artifact placed with `"writes": [...]` still sets nothing until *Allow setting values* is on for it (`"allowWrites": true`, a switch on the artifact in the lab); off, `wyrm.set`/`wyrm.invoke` answer `writes_off` and the host asks nothing. On, each write goes through the host's confirm and the viewer's rights, as for genui parts.

7. **A site can forbid writes from every artifact** (owner, 2026-12-05: "може заблокувати не залежно що вказано в артифакті"). `gateway.artifacts.writes: false` in `wyrmd.json5` (default `true`) is announced in `GET /api/info` (`artifact_writes`); while it is `false` the host (Studio, the preview window, the viewer that Studio serves) answers every `wyrm.set`/`wyrm.invoke` of an artifact with `writes_off`, whatever the artifact allows, and the lab shows the switch of decision 6 as forbidden by the site. The host is the only way an artifact reaches the broker (decision 2), so the host's check holds against the artifact's code; the viewer's rights still apply to everything else.

## Steps

1. Check the WebView on macOS in the preview engine (a spike, no product code); record the package and its limits.
2. `wyrm-bridge/1` in `business` (host side, typed messages, the key checks) and `wyrm.js`; tests with a fake page.
3. Kind `html` in the manifest (`viewProjectOf`), the page in the preview window and the lab (WebView), Checks for `reads`/`writes`.
4. The viewer of ADR 0057: the same page in a sandboxed iframe.
5. *Import page*; the loopback page endpoint of Studio's server with its token and the draft to accept; the bridge in `wyrm-mcp`'s `spec`; the skill.

## Consequences

- Claude can give a project a page the catalog cannot draw, in minutes, without a release of Studio.
- A page's code never holds a credential, never reaches the network, and reads and writes only what its manifest declares and the viewer's rights allow.
- Each page carries its own libraries: pages are larger (limit 1 MiB per page).

## Open

- See "Open" of the amendments.

## Amendment 1 (2026-12-23): the web view, step 1 is done

Run on a Mac (macOS 27, Apple silicon, Flutter 3.50.2) in a release build with the App Sandbox, in a throwaway app: three artifacts in the main window and three in a `desktop_multi_window` 0.3.1 window with an engine of its own. A local HTTP and STUN server counted what got out; a page without the CSP was the control and did reach it.

| Asked | macOS, `webview_flutter` 4.14.1 + `webview_flutter_wkwebview` 3.27.2 |
|---|---|
| Main window and preview engine | works in both (the plugins are registered in `setOnWindowCreatedCallback`, as Studio does already) |
| An HTML string, origin | `loadHtmlString` without a base URL: origin `"null"`, `about:blank`; cookies empty, `localStorage` and IndexedDB throw |
| Messages both ways | a JavaScript channel and `runJavaScript`; six pages at 50 messages/s each: 299 of 300 answered when the count was taken |
| Placement | scrolls, resizes (the page gets `resize`), clipped by a rounded `ClipRRect`; Flutter widgets and dialogs draw above it |
| Navigation, popups, forms, `meta refresh` | all refused by the navigation delegate, which lets only the first `about:blank` through |
| `fetch`, XHR, WebSocket, beacon, images, scripts, preload, frames by URL | none reached the server under the CSP |
| **WebRTC** | **not covered by a CSP: STUN packets left the page**, also with `webrtc 'block'`. See below |
| Transparent background | not there: `setBackgroundColor` throws on macOS (`opaque is not implemented`). The host gives the page the theme's colours |
| Cost | about 40 MB for each page's WebKit process |

**WebRTC.** A script that deletes `RTCPeerConnection` before the page's own is no fence: an empty or `srcdoc` frame has a fresh one, and packets left again. `WKWebpagePreferences.isLockdownModeEnabled = true`, set from Swift on the created view (`FWFWebViewFlutterWKWebViewExternalAPI`, public API, macOS 13), removes it in the page, in an empty frame and in a `srcdoc` frame, and no packet left. This was run with one view in the main window; part B repeats it in a preview window, where the Swift channel has to be registered for each engine. It also takes away WebAssembly and the JIT, so pages are slower and must not need either.

**Rules from this**
1. macOS: the two official packages, Lockdown Mode set **before** the document is loaded, and read back; if it is not on (macOS 12), the artifact is not drawn and its place says why. The channel is one name, `wyrm`.
2. The CSP of decision 2 gains `form-action 'none'; base-uri 'none'; frame-src 'none'; object-src 'none'; worker-src 'none'` (`form-action` and `base-uri` do not fall back to `default-src`).
3. At most 6 artifacts live on one page; one scrolled away keeps its last state and gets no values.
4. An artifact cannot be in a screenshot made by Flutter (a platform view); the bridge offers none.

**A browser (the viewer of ADR 0057).** The sandboxed `iframe` keeps the origin, storage and network rules, but Chrome 159 (headless) ignores `webrtc 'block'`: STUN packets left the frame. The other network rules were not measured in a browser. Nothing in a page can close that. Accepted, and said where the person accepts an artifact: *in a browser, code in this page could send what it reads to another computer*. The host still deletes the WebRTC names first, and the check refuses a document that names `RTCPeerConnection` or holds a frame element. That stops an accident, not an attack. Firefox and Safari: not tried.

**Windows and Linux: from sources only, nothing was run.**

| Package | What its sources say |
|---|---|
| `webview_all` 1.5.6 (Windows part) | WebView2 drawn into a Flutter texture: widgets above it and clipping should work. Popup policy, permission and download hooks. WebRTC as in Chrome: open. One maintainer; an API of its own, not `webview_flutter`'s |
| `webview_all` 1.5.6 (Linux part) | WebKitGTK 4.1 in a GTK overlay: clipped to its place, but always above Flutter, so a dialog is hidden by it |
| `webview_win_floating` 3.0.4 | floats over the window on both; cannot be clipped, nothing draws above it. Refused |
| `flutter_inappwebview` 6.1.5 | Windows from 2024; Linux is a beta |
| `webview_cef` 0.7.0 | a whole Chromium in the installer. Refused |

So on Windows and Linux Studio draws a card in the artifact's place: its name, what it reads, and *Open in browser* (the viewer, which draws it). `webview_all` for Windows is the next to try, on a Windows machine, behind the same `ArtifactFrame` widget.

## Amendment 2 (2026-12-23): one inbox for what an assistant proposes

Replaces decision 4's page endpoint. The chat and Claude outside Studio (ADR 0079) both hand Studio a **draft**; there is one inbox, one check, one screen to accept it.

**1. A draft is a set of changes** taken or left as a whole, plain JSON:

```json
{"wyrm_draft": 1, "title": "Boiler room page", "why": "one sentence", "changes": [
  {"kind": "project", "project": "boilers", "base": null, "title": "…", "nav": [], "home": "main", "description": "…", "tags": [], "style": null},
  {"kind": "page", "project": "boilers", "page": "main", "title": "…", "base": "<hash>|null", "doc": [ …A2UI messages… ]},
  {"kind": "artifact", "project": "boilers", "file": "plan.html", "base": null, "html": "…", "reads": [], "writes": [], "queries": []},
  {"kind": "flow", "id": "fan-control", "base": "<version>|null", "def": { … }}
]}
```

- `base` is the SHA-256 (hex) of the document the author saw, null for a new one. When the document changed since, the draft says so and *Accept* waits: ask again, or *Replace anyway*.
- Never in a draft: publishing, who may open a project, *May set values* (`writes`), `allowWrites` of an artifact, removing a project. A change that names one is refused by name. The person sets those.
- An artifact without a page that places it is offered as a page of its own.
- Bounds: 16 changes, 256 KiB for a page or a flow, 1 MiB for an artifact, 2 MiB in all; 20 drafts wait at a time, the 21st is refused.

**2. What Studio does with it.** Parse (a typed `Draft`; an unknown field is an error with its path) → check → show → accept.
- Checks: `viewProjectOf`, `checkView` with Studio's own catalog, the person's grants and the live tree; for an artifact its size, the CSP rules, `reads`/`writes` against the grants; for a flow `dataflows/~act/validate`. Faults are texts with the change and the part, the same for the person and for the model. A draft with a fault can be seen, not accepted.
- The screen *Draft*: the changes at the left, the preview at the right (*Now* / *Proposed*; a page drawn by `ViewSurface` with live values and **no writes**, an artifact in its frame with `wyrm.set` refused, a flow in the editor's canvas read-only), under it the differences in words (parts added, removed, changed; keys read and written that were not before) and the faults.
- *Accept* applies the view changes in one save through `ViewProjects`, as one step that *Undo* takes back; the project stays a draft of its own, never published. A flow opens in the flow editor as an unsaved change: **the person presses Deploy**. *Decline* takes a word for the author. Either way the author is told.
- Waiting drafts are kept in Studio's store (`draftInbox`) for 7 days and survive a restart. The rail's *Views* and *Assistant* show their number.

**3. The chat: Studio answers the agent while it plans.** The broker holds no screens, and the agent link cannot read what is only on the person's computer. So `ask` takes `studio: {v: 1, catalog, project?, page?, flow?, selection?}`: names and hashes, no documents. With it the model gets five more tools; without it (`wyr`, an older Studio) it does not see them.

| Tool | Arguments | Answered by |
|---|---|---|
| `ui_catalog` | `{part?}` | the link: the catalog's schemas are a file generated from `ui` (18 parts, 17.5 KB of JSON), built into the link and into `wyrm-mcp`; `bridge` gives `wyrm-bridge/1` and an example |
| `studio_projects` | `{}` | Studio: id, title, pages with their hashes |
| `studio_read` | `{project, page? \| file?}` | Studio: one document and its hash |
| `draft` | the draft of point 1 | Studio: `{ok, id, faults[]}`. With faults nothing waits in the inbox: the model mends it and sends it again, at most 5 times in a task |
| `studio_open` | `{workspace \| node \| project+page \| flow}` | Studio shows *Open …* as a chip the person presses; it never moves the screen by itself in the chat |

How a call travels: the link keeps `studio_calls[] = {id, op, args \| bytes}` in the task's record and raises `studio: <last id>` in `tasks/<id>/~val`; the Studio that asked runs it and sends `tasks/<id>/~act/studio_result {id, result}` (level `write`, the asker only, once per call, ≤ 256 KiB, larger arguments by `POST /api/invoke`). A draft's body is not in `~state` (the gateway's `doc` op ends at 1 MiB): `tasks/<id>/~act/studio_args {id}` (`write`, the asker only) streams it in parts of 48 KiB. No answer in 60 s is a tool error the model reads (*Studio is closed*). The bodies are dropped when Studio has answered and with the task: the broker passes a draft on, it never serves one.
- One Studio answers: the ask carries a random `instance` the record repeats; a second Studio of the same person shows the task and leaves its calls alone.
- What `studio_read` returns goes to the model's provider. The composer shows what is attached as chips, and *Let the assistant read my projects* (on by default, a switch in *What it may do*) turns `studio_projects` and `studio_read` off.
- `max_tokens` (16 000) cuts a long page: a cut `draft` call is an error that says so, and the model sends the pages one by one. The default goes to 32 000.
- After *Accept* or *Decline* Studio adds `draft: {id, accepted, said?}` to the follow-up `ask`; the finished task is not woken.

**4. Flows in the chat have two ways.** A `flow` draft, when the person wants to look and change it. And a plan step `{deploy: <id>, def}` (closes `docs/studio.md` §10 item 4) when the flow is one step of more: it is a `config` step like others. `propose` compiles it by `validate` and lists its command targets on the step's card; on `approve` the gateway makes the deploy proofs of every target with the person's rights (`add_flow_proofs`), refuses when one is beyond them, and signs one token whose `args` is the hash of `{def, proofs}`; the approval becomes `{token, proofs}`, and the link sends exactly those. `allowed_prefixes` must hold `dataflows/<id>` and every target.

## Amendment 3 (2026-12-23): the order of work

Replaces "Steps" 2–5. A part touches only the files it names, so parts of one round run at the same time. Shared files (`app_state.dart`, `selectors.dart`, the `.arb` files, `pubspec.yaml`, `Cargo.toml`) are changed by round 0 alone.

| Round | Part | Files | Done when |
|---|---|---|---|
| 0 | **Contract.** `Draft` types with decoder and hashes; empty slice `drafts`, rail counts, words, the packages in `pubspec`; the catalog file and the test that it is `wyrmCatalogSchemas()`; `wyrm-bridge/1` text | `models/`, `business/lib/wyrm/drafts/`, `redux/drafts/`, `spec/views/` | one draft file reads in Dart and in Rust |
| 1 | **A. Inbox.** Check, difference, store, Accept / Decline / Undo, the *Draft* screen | `redux/drafts/`, `storage/lib/src/drafts.dart`, `ui/lib/drafts/`, its page and connector | a draft from a test is accepted into a project; a stale `base` waits |
| 1 | **B. Artifact on the desktop.** `ArtifactFrame`, Lockdown Mode in Swift, the bridge's host side with the key checks, `wyrm.js`, the card on Windows and Linux | `ui/lib/artifacts/`, `business/lib/wyrm/artifacts/`, `app/macos/Runner/` | the canary page of amendment 1 stays silent in a `test_driver` run, in the lab and in a preview |
| 1 | **C. Agent link.** `studio` in `ask`, the calls and their two actions, the tools, `deploy` step | `links/agent/`, `docs/agent.md` | tests with a fake model and a fake Studio |
| 1 | **D. Gateway.** Proofs and token of a `deploy` step in `approve` | `crates/wyrm-gateway/src/approve.rs` and its tests | refused beyond the person's rights; e2e deploys |
| 1 | **E. Studio's MCP server** (ADR 0079) without the draft tools, and the proxy | `business/lib/wyrm/mcp/`, its settings dialog, `tools/wyrm-mcp/src/studio.rs` | Claude Code lists projects and changes the theme |
| 2 | **F. Artifact in documents.** Catalog part `Artifact`, page `kind: "html"`, the lab's *Import page*, `allowWrites` | `ui/lib/views/catalog/artifact.dart`, `decode/view_project.dart`, the lab | needs A, B |
| 2 | **G. The chat's side.** Answers the calls, the card *Draft*, chips, the switch | `redux/tasks/`, `ui/lib/assistant/draft_card.dart` | needs A, C |
| 2 | **H. Draft tools of the MCP server**, the skill `wyrm-views` | `business/lib/wyrm/mcp/tools/`, `.claude/skills/` | needs A, E |
| 3 | **I. The viewer in a browser** (iframe, the notice), `gateway.artifacts.writes` in `/api/info` | `app/lib/viewer_main.dart` side of `ArtifactFrame`, `crates/wyrmd` config, `http.rs` | needs B, F |
| 3 | **J. Live run**: chat and Claude Code make a page, an artifact and a flow on the stand | none | the owner sees it |

## Open

- Windows and Linux web views: to be run on those systems.
- Tasks of the agent on a site below the gateway's own: `approve {steps}` is refused there (ADR 0049), so a `deploy` step is too; drafts work.
