# ADR 0058 — HTML pages in a view project, written by Claude, fed by the view's paths

**Status:** accepted 2026-12-23 (owner: "HTML pages from Claude", "the chat must have every ability to extend the UI, for views, dataflows and so on"); proposed 2026-12-05. Read the amendments at the end, they win over the text above them; amendment 5 (2026-12-24, owner) turns HTML pages on in a browser. Touches ADR 0057 (published views), ADR 0041 (Claude connector, remote MCP), ADR 0025 (DQL), ADR 0014 (history), ADR 0009 (gateway trust), PR #71 (`studio/genui-lab`), `studio/docs/design/specs/genui-views.md`.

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

Built (2026-12-23): 2, 4 and the parts of 3 and 5 that need no web view (kind `html`, the part `Artifact`, Checks, *Import page*, `spec` sections `bridge` and `example`, the skill `wyrm-page`); design `studio/docs/design/specs/artifacts.md`. On a computer the place says that it is not available there until the web view is built.

## Consequences

- Claude can give a project a page the catalog cannot draw, in minutes, without a release of Studio.
- A page's code never holds a credential, never reaches the network, and reads and writes only what its manifest declares and the viewer's rights allow.
- Each page carries its own libraries: pages are larger (limit 1 MiB per page).

## Open

- See "Open" of the amendments.

## Amendment 1 (2026-12-23): the web view, step 1 is done

Run on a Mac (macOS 27, Apple silicon, Flutter 3.50.2) in a release build with the App Sandbox, in a throwaway app: three artifacts in the main window and three in a `desktop_multi_window` 0.3.1 window with an engine of its own. A local HTTP and STUN server counted what got out; a page without the CSP was the control and did reach it. The table is the run **with Lockdown Mode on in all six**, set before the document was loaded.

| Asked | macOS, `webview_flutter` 4.14.1 + `webview_flutter_wkwebview` 3.27.2 |
|---|---|
| Main window and preview engine | works in both (the plugins are registered in `setOnWindowCreatedCallback`, as Studio does already) |
| An HTML string, origin | `loadHtmlString` without a base URL: origin `"null"`, `about:blank`; cookies empty, `localStorage` and IndexedDB throw |
| Messages both ways | a JavaScript channel and `runJavaScript`; six pages at 50 messages/s each: 299 of 300 answered when the count was taken |
| Placement | scrolls, resizes (the page gets `resize`), clipped by a rounded `ClipRRect`; Flutter widgets and dialogs draw above it |
| Navigation, popups, forms, `meta refresh` | all refused by the navigation delegate, which lets only the first `about:blank` through |
| `fetch`, XHR, WebSocket, beacon, images, scripts, preload, frames by URL | none reached the server under the CSP |
| **WebRTC** | absent, no packet from any page. Without Lockdown Mode **STUN packets left all six, whatever the CSP said**, see below |
| Drawing | SVG, canvas 2D, `ResizeObserver`, `IntersectionObserver`, `structuredClone` work |
| Not there in Lockdown Mode | WebAssembly, WebGL and WebGL 2, `AudioContext`, `FileReader`, IndexedDB. 20 million simple loop steps took 382 ms |
| Transparent background | not there: `setBackgroundColor` throws on macOS (`opaque is not implemented`). The host gives the page the theme's colours |
| Cost | about 36 MB for each page's WebKit process; the first page was ready in 0.3–0.4 s |

**WebRTC.** A script that deletes `RTCPeerConnection` before the page's own is no fence: an empty or `srcdoc` frame has a fresh one, and packets left again. `WKWebpagePreferences.isLockdownModeEnabled = true`, set from Swift on the created view (`FWFWebViewFlutterWKWebViewExternalAPI`, public API, macOS 13), removes it in the page, in an empty frame and in a `srcdoc` frame, and no packet left. The Swift channel is registered for each engine, in the same callback as the plugins. A page must need nothing of the row "not there"; the text `bridge` of `ui_catalog` says so to the model.

**Rules from this**
1. macOS 14 or later: the two official packages, the three locks above set **before** the document is loaded, and read back; if one is not on (macOS 13 and before), the artifact is not drawn and its place says why. The channel is one name, `wyrm`.
2. The CSP of decision 2 gains `form-action 'none'; base-uri 'none'; frame-src 'none'; object-src 'none'; worker-src 'none'` (`form-action` and `base-uri` do not fall back to `default-src`).
3. At most 6 artifacts live on one page; one scrolled away keeps its last state and gets no values.
4. A font comes from the system: the CSP has no `font-src`, so a `data:` font is refused.
5. An artifact cannot be in a screenshot made by Flutter (a platform view); the bridge offers none.

**Names and connections (measured when the frame was built, the same day).** The first run counted HTTP and STUN only. With multicast DNS and dials to an outside address counted too, a page under the CSP **and** Lockdown Mode still looked names up: by `dns-prefetch`, by `preconnect`, by a popup (the plugin loads it into the same view), and by a click on any link, which a script can make itself on a link that is not in the document. A name can carry what the page read, and refusing the navigation comes too late. So the lock (`Runner/ArtifactWebViews.swift`) is three things, set before the first load and read back:

| Lock | Stops |
|---|---|
| Lockdown Mode | WebRTC |
| a proxy on the view's data store that leads nowhere (`proxyConfigurations`, macOS 14) | every name lookup by a click, and every dial to another computer |
| a content rule list that blocks every address | what is loaded or connected ahead: `preconnect`, `dns-prefetch`, a popup's address |

**What is left:** a click made by the page on a link to *this computer's own* address (`127.0.0.1`, its address in the network) opens a TCP connection and closes it without a byte: WebKit does not ask the proxy about those. Nothing leaves the computer and the page learns nothing from it; a program that listens there sees a bare connect to a port the page chose. No public switch of WebKit stops it.

The run is `studio/app/test_driver/artifacts_app.dart` (how to start it is at the top of `artifacts_app_test.dart`). It first shows the page in a web view nobody locked, where HTTP, STUN, a name and an outside dial must all be seen, and then in the views lab and in a preview window, where none may be. Studio may stay under other windows meanwhile; the run is slower then. WebKit does not keep the picture of a covered page, so a screenshot of it then shows an empty place.

**A browser (the viewer of ADR 0057).** *This paragraph was replaced on 2026-12-24: the owner ruled that the viewer in a browser must show HTML pages. Amendment 5 has the rule and what was measured.* On 2026-12-23 the decision was, until the owner rules, that an artifact is not drawn in a browser by default, because Chrome 159 ignores `webrtc 'block'` in the sandboxed frame and STUN packets left it. Since 2026-12-24 **an artifact is drawn in a browser unless the project's person switched that off**: `artifactsInBrowser` is on in a new project, in an imported one and in one kept without the field. The switch stays, kept with the project's settings beside *May set values*. Only a person sets it, in Studio; a draft has no field for it and the MCP server no tool. The switch goes to the viewer with the published project, and Studio's server does not hand out the text of an artifact at all while it is off; the viewer then shows a card in its place, *opens in Studio on a computer*.

**Windows and Linux: from sources only, nothing was run.**

| Package | What its sources say |
|---|---|
| `webview_all` 1.5.6 (Windows part) | WebView2 drawn into a Flutter texture: widgets above it and clipping should work. Popup policy, permission and download hooks. WebRTC as in Chrome: open. One maintainer; an API of its own, not `webview_flutter`'s |
| `webview_all` 1.5.6 (Linux part) | WebKitGTK 4.1 in a GTK overlay: clipped to its place, but always above Flutter, so a dialog is hidden by it |
| `webview_win_floating` 3.0.4 | floats over the window on both; cannot be clipped, nothing draws above it. Refused |
| `flutter_inappwebview` 6.1.5 | Windows from 2024; Linux is a beta |
| `webview_cef` 0.7.0 | a whole Chromium in the installer. Refused |

So on Windows and Linux Studio draws a card in the artifact's place: its name, what it reads, and *Open in browser* when the project's `artifactsInBrowser` is on (the viewer then draws it). `webview_all` for Windows is the next to try, on a Windows machine, behind the same `ArtifactFrame` widget.

## Amendment 2 (2026-12-23): one inbox for what an assistant proposes

Replaces decision 4's page endpoint. The chat and Claude outside Studio (ADR 0079) both hand Studio a **draft**; there is one inbox, one check, one screen to accept it.

**1. A draft** is taken or left as a whole. It is about **one** view project, or it is **one** flow: `project` with changes of the kinds `project`, `page`, `artifact`; or a single `flow` change and no `project`. This is the input schema of the tool `draft` (chat) and `studio_draft` (ADR 0079); what a schema cannot say is under it.

```json
{
 "type": "object",
 "additionalProperties": false,
 "required": ["title", "changes"],
 "properties": {
  "title": {"type": "string", "minLength": 1, "maxLength": 80},
  "why": {"type": "string", "maxLength": 300},
  "project": {"type": "string", "pattern": "^[A-Za-z0-9._-]{1,64}$"},
  "changes": {
   "type": "array",
   "minItems": 1,
   "maxItems": 16,
   "items": {
    "oneOf": [
     {
      "type": "object",
      "additionalProperties": false,
      "required": ["kind", "base"],
      "properties": {
       "kind": {"const": "project"},
       "base": {"type": ["string", "null"], "pattern": "^[0-9a-f]{64}$"},
       "title": {"type": "string", "maxLength": 80},
       "description": {"type": "string", "maxLength": 500},
       "tags": {"type": "array", "maxItems": 8, "items": {"type": "string", "maxLength": 32}},
       "style": {"type": "string", "maxLength": 64},
       "home": {"type": "string", "pattern": "^[A-Za-z0-9._-]{1,64}$"},
       "nav": {"type": "array", "maxItems": 64, "items": {"type": "object"}}
      }
     },
     {
      "type": "object",
      "additionalProperties": false,
      "required": ["kind", "page", "base", "title", "doc"],
      "properties": {
       "kind": {"const": "page"},
       "page": {"type": "string", "pattern": "^[A-Za-z0-9._-]{1,64}$"},
       "base": {"type": ["string", "null"], "pattern": "^[0-9a-f]{64}$"},
       "title": {"type": "string", "maxLength": 80},
       "doc": {"type": "array", "minItems": 1, "items": {"type": "object"}}
      }
     },
     {
      "type": "object",
      "additionalProperties": false,
      "required": ["kind", "file", "base", "title", "html", "reads"],
      "properties": {
       "kind": {"const": "artifact"},
       "file": {"type": "string", "pattern": "^[A-Za-z0-9_-]{1,59}\\.html$"},
       "base": {"type": ["string", "null"], "pattern": "^[0-9a-f]{64}$"},
       "title": {"type": "string", "maxLength": 80},
       "html": {"type": "string", "maxLength": 1048576},
       "reads": {"type": "array", "maxItems": 256, "items": {"type": "string", "maxLength": 512}},
       "writes": {"type": "array", "maxItems": 256, "items": {"type": "string", "maxLength": 512}},
       "queries": {"type": "array", "maxItems": 256, "items": {"type": "string", "maxLength": 512}}
      }
     },
     {
      "type": "object",
      "additionalProperties": false,
      "required": ["kind", "id", "base", "def"],
      "properties": {
       "kind": {"const": "flow"},
       "id": {"type": "string", "pattern": "^[A-Za-z0-9._-]{1,64}$"},
       "base": {"type": ["integer", "null"], "minimum": 1},
       "def": {"type": "object"}
      }
     }
    ]
   }
  }
 }
}
```

- `base` is the SHA-256 (hex) of the text the author read, for a flow its version; null for something new. When it changed since, the draft says so and *Accept* waits: ask again, or *Replace anyway*. **The hash is given only with the last part of a document** (`studio_read`), so nobody can replace a document they have not read to its end. For the kind `project` it is the hash of the manifest, given by `studio_read` without `page` and `file`.
- `nav` is the menu of the manifest as it is today (`{page, each?}` or `{label, children}`). `doc` is the page's A2UI messages; Studio writes the file and its name. `title` of a page or an artifact is the page's title in the manifest. `project` that does not exist is a new one and needs a `project` change with a `title`.
- An artifact that no page of the draft or the project places gets a page of its own.
- Never in a draft: publishing, who may open a project, *May set values* (`writes` of the project), `allowWrites` of an artifact, `artifactsInBrowser`, removing a project, a page or a flow. There is no field for them. The person sets those.
- Bounds in bytes: 256 KiB for a page or a flow, 1 MiB for an artifact, 2 MiB in all; 20 drafts wait at a time, the 21st is refused.

**2. What Studio does with it.** Parse (a typed `Draft`; an unknown field is an error with its path) → check → show → accept.
- Checks: `viewProjectOf`, `checkView` with Studio's own catalog, the person's grants and the live tree; for an artifact its size, the CSP rules, `reads`/`writes` against the grants; for a flow `dataflows/~act/validate`. A fault is `{change, part?, key?, level: "bad"|"warn", text}`, the same for the person and for the model. A draft with a `bad` one is not put in the inbox.
- The screen *Draft*: the changes at the left, the preview at the right (*Now* / *Proposed*; a page drawn by `ViewSurface` with live values and **no writes**, an artifact in its frame with `wyrm.set` refused, a flow in the editor's canvas read-only), under it the differences in words (parts added, removed, changed; keys read and written that were not before) and the faults.
- *Accept* of a view draft changes the project **where it is being edited**. When it is open in the builder, the new texts go into the builder's state as one edit with its undo entry, and `SaveViewDraftAction` saves them: a save beside the open builder would be overwritten by the person's next edit, since that action writes all the texts it holds. When it is not open, `ViewProjects.save` writes them. `base` is compared with the builder's texts in the first case, with the store's in the second, in the same reducer that applies.
- *Undo* on the accepted draft: the builder's undo holds the texts (the manifest among them) and not the title, description, tags and style, so the inbox keeps all of it as it was before, and puts it back while nothing was changed after. Accepting never publishes.
- *Accept* of a flow opens it in the flow editor as an unsaved change: **the person presses Deploy**. When the editor holds unsaved changes of any flow, *Accept* waits until they are deployed or dropped.
- *Decline* takes a word for the author. Either way the author is told.
- Waiting drafts are kept in Studio's store (`draftInbox`) for 7 days and survive a restart. The rail's *Views* and *Assistant* show their number.

**3. The chat: Studio answers the agent while it plans.** The broker holds no screens, and the agent link cannot read what is only on the person's computer. So `ask` takes `studio` (level as `ask`):

```json
{"v": 1, "instance": "<32 hex>", "catalog": "wyrm:views/0.1", "read": true, "project": "boilers", "page": "main", "flow": null, "selection": "<part id>"}
```

Names only, no documents; `project`, `page`, `flow` and `selection` are what is on screen, or absent. With `studio` the model gets five more tools; without it (`wyr`, an older Studio) it does not see them.

| Tool | Input (`additionalProperties: false`) | Result for the model | Answered by |
|---|---|---|---|
| `ui_catalog` | `{part?: string}` | without `part`: the 18 parts with a line each, the rules of a document, and the names `bridge`, `example`; with it: that schema or text | the link, from a file built into it |
| `studio_projects` | `{}` | `[{id, title, tags, pages: [{id, title, bytes}], artifacts: [{file, title, bytes}]}]`, ≤ 200 projects | Studio |
| `studio_read` | `{project: string, page?: string, file?: string, from?: integer ≥ 0}` | a line `bytes <from>–<to> of <size>, next <n>` or `end, base <hash>`, then the text as it is | Studio |
| `draft` | the schema above | `{ok: true, id, faults}` or `{ok: false, faults}` (≤ 40, then how many more) | Studio |
| `studio_open` | exactly one of `{workspace}`, `{node}`, `{project, page?}`, `{flow}` | `{ok}` | Studio: a chip *Open …* the person presses; in the chat it never moves the screen itself |

**No document is cut silently.** The link cuts a tool result at `MAX_TOOL_RESULT` (16 000 bytes) with an `…`; a page read that way and sent back would lose its end. So a part of `studio_read` is ≤ 48 000 bytes, ends at a character, and has a bound of its own in the link (`MAX_STUDIO_PART`, 50 000); a longer answer is an error, never a cut. The catalog is 17.5 KB as a whole, so it is given by part. The link's `flow_get` is cut at 16 000 bytes today and gets the same parts, with the flow's version only in the last one, since a `flow` draft and a `deploy` step replace the whole definition. In the chat a document over 256 KiB is refused by `studio_read` (`too_big`: it is worked on through ADR 0079).

How a call travels. The link keeps it in the task's record and raises `studio: <id>` in `tasks/<id>/~val`:

```json
"studio_calls": [{"id": 3, "op": "projects|read|draft|open", "args": {}, "bytes": 0, "done": false}]
```

- `args` is the tool's input; for `draft` it is absent and `bytes` says how long it is. `tasks/<id>/~act/studio_args {id, instance}` (a stream, `write`, the asker only) gives it in parts of 48 KiB. The body is never in `~state`: the gateway's `doc` op ends at 1 MiB.
- `tasks/<id>/~act/studio_result {id, instance, result | error: {code, message}}` (`write`, the asker only, once per call) answers it, ≤ 64 KiB. Codes: `closed`, `not_allowed`, `not_found`, `too_big`, `stale`, `invalid`.
- One Studio answers: the one whose `instance` the ask carried. A second Studio of the same person shows the task and leaves its calls alone.
- One call at a time. No answer in 60 s is a tool error the model reads (*Studio is closed*). The link goes on sending its `wait` items each second meanwhile, so the ask's stream (300 s between items) does not end.
- The bodies are dropped when Studio has answered and with the task: the broker passes a draft on, it never serves one.

**As built in the link (2026-12-23, part C).** What the text above left open:

- An item of the `studio_args` stream is a text of ≤ 48 KiB that ends at a character. The texts in their order are the JSON of the draft, `{title, why?, project?, changes}`.
- `studio_calls` has `args` for `projects`, `read` and `open`, and `bytes` instead for `draft`. Every call of the task stays there (≤ 100), done or not. `studio` leaves `~val` when the call is done. The answer to `studio_result` is `{ok: true}`.
- `result` by `op`: `projects` the list itself; `read` `{from, to, size, text}` with `next` (= `to`) or, at the end, `base`; `draft` `{ok, id?, faults, more?}`; `open` `{ok: true}`. A `read` whose numbers do not fit its text or the part asked for is refused.
- A refused `studio_result` (another person or instance, too long, another shape) leaves the call open, so Studio can still answer with `too_big` or `invalid`. An answer to a call that is done is `invalid_parameter`. 64 KiB is the CBOR of the arguments; through a gateway they must fit one WebSocket frame, so Studio keeps to 60 KiB.
- The link reads a draft by the schema and the bounds in bytes before Studio sees it. Its faults have Studio's form: `{level, text, change?, at?}`. Such a draft counts as one of the five; one cut by `max_tokens` does not, and nothing of that turn is run.
- `ui_catalog` with `bridge` gives `bridge.md` and `example.html`. For a `catalog` the link does not know, A2UI parts are an error; the flow and HTML drafts work.
- In `studio`, `null` and an absent name are the same, and names the link does not know are left. `v` other than 1 is refused. In `draft`, `said` is cut at 2000 bytes, as an answer in the person's own words is.
- The parts of `studio_read` carry no mark of the document's version. When the document changed since the part before, Studio answers `stale` and the model starts again.

Bounds of a run change with this: `max_tokens` 16 000 → 32 000, `llm_timeout_s` 240 → 600 (its maximum), `max_turns` 16 → 24; five `draft` calls in a task, the sixth is refused with the faults that stay. A `draft` cut by `max_tokens` is an error that says so, and the model sends the pages one by one. An artifact made in the chat is bounded by the answer, about 100 KB of text; a larger one comes through ADR 0079.

What `studio_read` returns goes to the model's provider. *Let the assistant read my projects* in *What it may do* (on by default) is `read` in the ask; off, `studio_projects` and `studio_read` are not offered, and a draft can only make new things. After *Accept* or *Decline* Studio adds `draft: {id, accepted, said?}` to the follow-up `ask`; the finished task is not woken.

**4. Flows in the chat have two ways.** A `flow` draft, when the person wants to look and change it. And a plan step, when the flow is one step of more (closes `docs/studio.md` §10 item 4):

- **Built 2026-12-23 in the form of ADR 0049, amendment 3**, which wins where the two differ: the model writes `{op: "deploy", def, base?}`, the stored step is the `wyrm-agent run` step `{deploy, def, proposal}`, and the proofs travel in an argument `proofs` beside `approvals`. The rules below are the same.
- The model's `propose` takes `{deploy: "<flow id>", def: {…}, reason?, after?}`. The link compiles it with `dataflows/~act/validate` and keeps the step as `{op: "deploy", node: "wy/<site>/dataflows/<id>", key: "wy/<site>/dataflows/~act/deploy", action: "deploy", payload: {def}, targets: ["<key>"…], level: "config", needs_approval: true, …}`; the card lists `targets`. `def` ≤ 256 KiB, at most two such steps in a plan (`~state` is read whole, ≤ 1 MiB). `allowed_prefixes` must hold `dataflows/<id>` and every target.
- On `approve` the gateway takes the step from the stored plan as for any other, computes the targets from `def` itself (not from `targets`), makes one proof for each with the person's rights, and refuses the whole call, naming the target, when one is beyond them. The approval of such a step is `{"token": bytes, "proofs": {"<target>": bytes}}` where others are the token's bytes. The token's `args` is the hash of the exact body `{def, proofs}`.
- The link sends exactly that body with that token, and nothing when `proofs` does not cover the targets.

## Amendment 3 (2026-12-23): the order of work

Replaces "Steps" 2–5. A part touches only the files it names, so parts of one round run at the same time. Shared files (`app_state.dart`, `selectors.dart`, the `.arb` files, `pubspec.yaml`, `Cargo.toml`) are changed by round 0 alone, which also adds the empty slice `studio_mcp`.

| Round | Part | Files | Done when |
|---|---|---|---|
| 0 | **Contract.** The schema and shapes of amendment 2 as files with examples, good and bad; the catalog written from `wyrmCatalogSchemas()` with a test that it is current; `Draft` types and decoder in Dart; the slice `drafts` (state and selectors, no actions), rail counts, words, the packages in `pubspec` | `contracts/studio/` (new; not `spec/`: nothing here is on the broker's wire format), `studio/models/`, `business/lib/wyrm/drafts/`, `redux/drafts/`, `links/agent/src/studio/contract.rs` | the same examples are read, and the bad ones refused, by a Dart test and a Rust test |
| 1 | **A. Inbox.** Check, difference, store, Accept / Decline / Undo with the builder open and closed, the *Draft* screen | `redux/drafts/`, one action in `redux/view_editor/actions/` (put texts as one edit) and one in `redux/flow_editor/actions/` (open a def as unsaved), `storage/lib/src/drafts.dart`, `ui/lib/drafts/`, its page and connector | accepted while the builder is open, the person's next edit keeps it; a stale `base` waits |
| 1 | **B. Artifact on the desktop.** The desktop side of `ArtifactFrame`, Lockdown Mode in Swift for each engine, the bridge's host side with the key checks, `wyrm.js` and `contracts/studio/bridge.md`, the card on Windows and Linux | `ui/lib/artifacts/`, `business/lib/wyrm/artifacts/`, `app/macos/Runner/` | the canary page of amendment 1 stays silent in a `test_driver` run, in the lab and in a preview |
| 1 | **C. Agent link.** `studio` in `ask`, the calls and their two actions, the tools, the bounds, the `deploy` step | `links/agent/` (but `contract.rs`), `docs/agent.md` | tests with a fake model and a fake Studio: a document of 200 KB read in parts and sent back whole |
| 1 | **D. Gateway.** Proofs and token of a `deploy` step | `crates/wyrm-gateway/src/approve.rs`, `approve/decode.rs`, `ws.rs` (`approval_args`, `add_flow_proofs`), tests | refused beyond the person's rights; the token holds for that body only |
| 1 | **E. Studio's MCP server** (ADR 0079) without the draft tools, and the proxy | `business/lib/wyrm/mcp/`, `redux/studio_mcp/`, its dialog in `ui/lib/system/`, `tools/wyrm-mcp/src/studio.rs` | Claude Code lists projects and changes the theme |
| 2 | **F. Artifact in documents.** Catalog part `Artifact`, page `kind: "html"`, the lab's *Import page*, `allowWrites` | `ui/lib/views/catalog/artifact.dart`, `decode/view_project.dart`, the lab, the catalog file | needs A, B |
| 2 | **G. The chat's side.** Answers the calls, the card *Draft*, the `deploy` step's card, chips, the switch | `redux/tasks/`, `ui/lib/assistant/` | needs A, C, D; e2e with a fake model deploys a flow |
| 2 | **H. Draft tools of the MCP server**, the skill `wyrm-views` | `business/lib/wyrm/mcp/tools/`, `.claude/skills/` | needs A, E |
| 3 | **I. The viewer in a browser** (iframe, the switch `artifactsInBrowser` and the card without it), `gateway.artifacts.writes` in `/api/info` | the web side of `ui/lib/artifacts/`, `app/lib/viewer_main.dart`, `crates/wyrmd` config, `http.rs` | needs B, F  built 2026-12-24 with amendment 5: on by default, `tool/artifact_attacks` |
| 3 | **J. Live run**: chat and Claude Code make a page, an artifact and a flow on the stand | none | the owner sees it |

## Amendment 4 (2026-12-23): the permission to write is of the bytes

`allowWrites` of an artifact (a page of kind `html`, a part `Artifact`) is not `true` but the SHA-256 (hex) of the file it was given for. The host compares it with the file it puts into the frame; so do the checks and the session made for a browser (ADR 0078).

- Other bytes under the same name have no permission, however they came: an import, an accepted draft, a replaced or hand-edited project. A person switches it on again. The bytes a person allowed have it, also when *Undo* brings them back with their manifest.
- `true`, a hash of other bytes, or a file that is not there: every write is refused, nobody is asked.
- *Import page* and a part that names another file clear it. A draft (amendment 2) that changes an artifact, its `writes` included, must clear it too: the hash is of the file, not of the patterns beside it.
- The hash says for which file, not who gave it: the author of a file knows its hash. So a text from outside brings none. The pasted document or manifest of the lab and the page of a draft lose `allowWrites` when they are read; a pasted manifest takes it back from every part, for it also says what a page's parameters may be.
- A name that a page or a part still refers to is taken, whether its file is there or not.

**Parameters.** `{name}` in `reads` and `writes` is filled only with a plain key (no wildcard, no `~`/`@` segment, no `.`, `..` or empty one) under the node the page declares for that parameter. With any other value the pattern stays as written and allows nothing, and the page does not open (`wyrm.open`, a menu link).

**Wildcards.** `*` and `**` never stand for a segment that begins with `~` or `@`. A pattern of `writes` allows an action either by naming its node, or by ending in `~act/<action>`, that action only.

## Amendment 5 (2026-12-24): a browser draws HTML pages; what holds them there, measured

**The owner ruled (2026-12-24): the viewer in a browser must show HTML pages.** `artifactsInBrowser` is on for a new project, an imported project and a project kept without the field. The default is one constant (`artifactsInBrowserDefault` in `models`); the store keeps a yes, a no or nothing, and a kept value that is neither `true` nor `false` reads as off. After the measurement below the owner ruled again the same day: **the default stays on**, the guard is kept and made stronger, and a person confirms the risk where a page enters a project ("The word of a person" below). A person can turn it off for a project, in *Details…*; nobody else can (amendment 2). Off, the viewer draws the card of amendment 1 and Studio's server sends no file of an artifact. Part I of amendment 3 is built with this: the viewer draws the page in the frame with the bridge, reads inside the cut of the viewer session (ADR 0078), writes by `allowWrites` (amendment 4), the project's *May set values* and the site's `artifact_writes` (decision 7).

Since the default is on, the known way out (WebRTC) was closed as far as a browser allows, and every way we could name was tried in real browsers.

**What holds a page in a browser.**

1. **The frame**: `<iframe sandbox="allow-scripts" allow="" referrerpolicy="no-referrer" srcdoc="…">`. No `allow-same-origin`, `allow-popups`, `allow-top-navigation`, `allow-forms`, `allow-modals` or `allow-downloads`.
2. **The policy before the first byte of the file** (a `meta` element; `artifactCsp`): `default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; connect-src 'none'; frame-src 'none'; child-src 'none'; fenced-frame-src 'none'; object-src 'none'; worker-src 'none'; media-src 'none'; font-src 'none'; manifest-src 'none'; form-action 'none'; base-uri 'none'; webrtc 'block'`, then `x-dns-prefetch-control: off` and `referrer: no-referrer`. This replaces the list of decision 2 and of rule 2 of amendment 1. No browser has a directive that keeps a document where it is (`navigate-to` was never shipped), so the next line is needed.
3. **The policy of the document around the frame** (`viewerCsp`, a header of Studio's viewer server and a `meta` for a build served by something else): `frame-ancestors 'none'; frame-src 'none'; webrtc 'block'`, with `x-dns-prefetch-control: off`. A frame made from text takes this policy over, and it alone is asked when a page sends its own frame to an address.
4. **`wyrm.js`, before any code of the page.** It takes away, so that they cannot be put back (`configurable: false`): every global whose name starts with `RTC`, `webkitRTC` or `mozRTC`, `MediaDevices` and `navigator.mediaDevices`, `WebTransport`, `WebSocket`, `WebSocketStream`, `EventSource`, `XMLHttpRequest`, `fetch`, `fetchLater`, `navigator.sendBeacon`, `Worker`, `SharedWorker`, `navigator.serviceWorker`, `PresentationRequest`, `documentPictureInPicture`, `XSLTProcessor`; `window.open`, `document.open`, `document.write` and `document.writeln` throw. **No window inside the page**: a frame of the page's own has every name again, and no policy forbids an empty frame. A text that names `iframe`, `frame`, `object`, `embed`, `portal`, `fencedframe` or `link` is refused by everything that reads HTML (`innerHTML`, `outerHTML`, `insertAdjacentHTML`, `setHTMLUnsafe`, `setHTML`, `parseHTMLUnsafe`, `DOMParser`, `createContextualFragment`, `execCommand`), such an element is refused by everything that puts a node somewhere (`appendChild`, `insertBefore`, `replaceChild`, `append`, `prepend`, `replaceChildren`, `moveBefore`, `before`, `after`, `replaceWith`, `insertAdjacentElement`, `Range.insertNode`; `surroundContents` also when the range itself holds one), `createElement`, `createElementNS` and `DOMImplementation.createDocument` make no such element, a page has no Trusted Types (`trustedTypes` is taken away and `createPolicy` throws: a default policy would rewrite a text after it was checked), what a parser put in is taken out before the next script runs, and a page that still has a window inside (`window.length`) loses its document. **No link is followed** but one to `#…` of the page. The script keeps the built-in functions it needs from before the page ran and calls none by its name later; where it cannot set itself up, the page is stopped.
5. **The file check** refuses, before a frame is made, a file that spells `RTCPeerConnection`, a frame element, a `link` element or `shadowrootmode` (a declared shadow tree may be closed, and `wyrm.js` sees nothing inside one: a link pressed there was followed in WebKit). A parser makes an element only from a text that spells its name, so this holds for what is written in the file; (4) is for what a script puts together.

**After a review of the same day (2026-12-24)** line 4 was changed in four places, each with a page that reached what it should not before the change:

- *A frame put in by a path the script did not wrap.* A tree with a frame inside, made by an XML parser (`<h:iframe>` with a prefix, an entity that expands to the element, `innerHTML` in a document that is not HTML: none of them spells `<iframe` in the text), went into the document through `table.caption`, `tHead`, `tFoot`, `document.body`, `select.add`, `options.add` and `options[0] = …`. Most were taken out at once by the listener of `load`; **two gave the page a live window** (Chrome: `options[0] = …`; WebKit: a caption in a closed shadow tree). Nothing left through them in the run: under the policy the window of such a frame could not be read by the page (`SecurityError` in both browsers). Now: only an HTML parser reads a text (`DOMParser` takes `text/html` alone and its result is searched for the elements; a text given to `innerHTML` and the like in a document that is not HTML is refused); `createElement` and `createElementNS` refuse the names; the setters and `add` methods above, `adoptNode` and `importNode` refuse a node that holds one; every shadow tree made by `attachShadow` is watched and swept like the document (the count of windows does not see into one).
- *A link that changes after it was judged.* The script let a link to `#…` through, and a listener of the page, which runs later, turned it elsewhere with `target="_blank"`: **WebKit connected** (one TCP connection per press). Now every press or click on an `a` or an `area` is called off, whatever it says, also `click()` and a made event; a link to `#id` is scrolled to by the script itself.
- *A declared closed shadow tree.* A link in `<template shadowrootmode="closed">`, in the file or in a text given to `setHTMLUnsafe`, is not on the path the window's listener sees: **WebKit connected** on a press. Now the file check and every call that reads a text refuse `shadowrootmode`, in any case of letters.
- *The default in three places.* It is one constant now, and a kept value that is no yes or no reads as off.

Lines 1–3 are the browser's own walls. Line 4 is code against code: it stopped every page below, and that is a measurement, not a proof.

**The run.** `studio/tool/artifact_attacks` (Playwright 1.66.1; `node run.mjs`): 58 pages, each trying one group of ways, loaded twice. *Open*: in a plain frame with no policy, where the listeners must see it, else the way does not exist in that browser and the row proves nothing. *Shut*: with the head of `artifactDocument()` taken from Studio's own code (`business/tool/artifact_head.dart`), in the frame of (1), in a document served with the headers of (3). Each page has its own TCP port (answers HTTP, counts bare connections) and UDP port (STUN, QUIC) on this computer, and a name of its own; a name lookup is read from Chrome's net log. The pages put the names of a frame and of the constructor together from halves, as a page that means harm would.

Run on 2026-12-24, macOS 27, Apple silicon: Google Chrome 159.0.8154.109 (headless) and WebKit 27.2 (Playwright's build 2413: the engine of Safari, not Safari itself).

| Way out | Chrome 159 | WebKit 27.2 |
|---|---|---|
| `fetch`, XHR, `sendBeacon`, `fetchLater`, WebSocket, EventSource, WebSocketStream, WebTransport | blocked | blocked |
| pictures (`img`, `srcset`, `picture`, poster, SVG `image`/`use`/`feImage`, backgrounds), CSS `url()`, `@import`, fonts, constructed style sheets, `base` | blocked | blocked |
| `script src`, modules, `import()` | blocked | blocked |
| forms (by a script, by a press, `formaction`), `ping`, a `download` link | blocked | blocked |
| links: clicked by the page, not in the document, by a made event, in a closed shadow tree, `target="_blank"` on a press, turned elsewhere by a listener of the page after the press | blocked | blocked (without the link rule of (4): one TCP connection on a press) |
| a link in a closed shadow tree declared in a text (`setHTMLUnsafe`, `parseHTMLUnsafe`), pressed | blocked: the text is refused | blocked: the text is refused |
| `window.open`, `top.location`, `parent.location`, `target="_top"` | blocked | blocked |
| the frame goes to a `data:` or `blob:` document; `document.open` and `document.write` | blocked | blocked |
| workers from a blob, from `data:`, from an address; shared worker; service worker | blocked | blocked |
| a frame with an address or from a text, made by a script | blocked | blocked |
| `link` elements made by a script (prerender, prefetch, preconnect, dns-prefetch, style sheet, preload) | blocked | blocked |
| WebRTC in the page; the names put back (prototypes, `delete`) | blocked | blocked |
| WebRTC in a window of a frame of the page's own: 39 calls that put a node or a text into a document, each read at once (`window[n]`) | blocked: none gave a window | blocked: none gave a window |
| the same with a tree from an XML parser (4 ways to make it) put in by 10 setters and methods the node rule did not name | blocked: none gave a window | none gave a window; STUN left the open frame in one run of three, so the row is proven only then |
| the same after the page changed the built-in objects the guard could lean on | blocked | not proven (the open frame sent nothing either) |
| WebRTC in a window opened on a press | blocked | blocked |
| a sign-in provider whose configuration is at an address (FedCM) | blocked | not proven |
| **the page sends its own frame to an address: `location.href`, `location.replace`, `navigation.navigate`, `meta refresh` (in the file or put in by a script)** | **LEAKED: the name is looked up and a TCP connection is opened to the address and port; no byte of a request is sent** | blocked |
| `dns-prefetch` control switched on, speculation rules, `attributionsrc`, `report-uri` in a policy of the page | not proven: nothing left the open frame either | not proven |

Files that Studio does not draw at all (the file check), drawn all the same to see what (1)–(4) hold without it:

| In the file | Chrome 159 | WebKit 27.2 |
|---|---|---|
| a frame, then WebRTC in its window: read by the next script, `onload`, listeners set first (`load`, `DOMNodeInserted`), a custom element, handlers of other elements, a timer, `srcdoc` with its own script, `javascript:` | blocked | blocked (`javascript:` not proven) |
| a frame in a closed shadow tree; `object` and `embed` of `about:blank` | not proven | not proven |
| a frame with an address | **leaked: a TCP connection** | blocked |
| `link rel="prerender"` | **leaked: the HTTP request left, past `default-src 'none'`** | blocked |
| `link rel="preconnect"` | not proven | **leaked: TCP connections** |
| `link rel="dns-prefetch"` | not proven | not proven |
| a link in a declared closed shadow tree, pressed | blocked | **leaked: a TCP connection** (the file check alone holds this one) |
| `link`: prefetch, preload, modulepreload, manifest, style sheet, icons; `audio`, `video`, `object`, `embed` | blocked | blocked |

One layer alone (`--layer`): with the policies and without `wyrm.js`, **STUN packets left the page in both browsers**; neither obeys `webrtc 'block'`, in the page's policy or in the one it takes over. With `wyrm.js` and no policy, WebRTC is blocked and pictures and `location` go out. So WebRTC is held in a browser by (4) and (5) alone.

**What this means.** In WebKit nothing got out of a page that Studio draws. In Chrome one way is open and nothing known closes it: a page sets `location`, Chrome looks the name up and connects before it asks the policy of the document around the frame, which then refuses the request. The name and the port are the page's choice, the page goes on running and can do it again, so it can tell another computer what it reads, some hundred bytes at a time, through a resolver or a listener it controls. A sandbox has no word against a frame that sends itself somewhere, and the events that would let the page's host refuse (`navigate` of the Navigation API) are not sent in a document whose origin is opaque. The switch's text says so: *In a browser the code of a page could send what the page reads to another computer (in Chrome: by a name that it looks up). Turn this off for pages you do not trust.*

**The word of a person (owner, 2026-12-24).** The reason of the ruling: what a model writes at a person's own request is that person's choice and risk. Studio's part is to keep the copy, to show what it found, to close what a browser lets it close and to say what it cannot. So where an HTML page enters a project, the person confirms that they trust where it came from:

- *Where*: on **Accept** (and *Replace anyway*) of a draft that adds or changes an HTML page, from either source (chat, MCP), and on **+ HTML file…** of the builder. (Studio has no import of a whole project today; one that is built later asks the same for every page it brings.)
- *What it shows*: the page is code a model wrote (a file: code); Studio keeps its own copy and nobody can change it afterwards without a new draft; in Studio on a computer it has no network; in a browser its code could send what the page reads to another computer (Chrome: by a name it looks up); then the addresses a plain search found in the copy Studio keeps (`addressesIn`: `scheme://host`, `//host`, `stun:`/`turn:` hosts, then `mailto:`, `tel:` and the like, in attributes, CSS `url()` and the strings of scripts alike; `\/` read as `/`; each once, hosts first, at most 12 of 80 characters, characters nobody sees written out by `shownPlain`), or that none was found; and always that code can build an address the search does not see.
- *How*: a `ConfirmDialog(unasked: true)`: the yes takes no press for 700 ms, the list scrolls in a box of one height. Cancel puts nothing in place.
- *What it is bound to*: `AcceptDraftAction` takes the hashes of the texts the person confirmed (`trusted`) and does nothing for a draft whose pages are not all among them; `ImportViewPageAction` cannot be made without the question (`trusts`).
- *Who can give it*: a person, in that dialog. A draft has no field for it (a draft with a field it does not know is refused whole) and the MCP server has no tool; a draft cannot pre-confirm.
- The same sentence about a browser stands at the switch.

## Open

- Windows and Linux web views: to be run on those systems.
- **A browser, as measured on 2026-12-24 (amendment 5).**
  - **Chrome leaks a name and a TCP connection** when a page sends its own frame to an address. Not closed, and no way to close it is known. A project whose pages are not trusted has the switch.
  - **Firefox: not tried.** Playwright's Firefox 162.0.1 does not start on this macOS 27 (`Could not find profile folder`), and no Firefox is installed. Safari itself: not tried; Playwright's WebKit build stands for it. Browsers of a phone: not tried.
  - **Chrome with a window: not tried**, headless only. `dns-prefetch`, `preconnect`, speculation rules and `attributionsrc` did nothing in headless Chrome even in the open frame, so their rows prove nothing for a Chrome with a window. `link` elements are refused for that reason; the other two are not held by anything but the policy.
  - **A name lookup is seen in Chrome only** (its net log). In WebKit a name is seen when it is connected to.
  - **Not tried**: an address of another program (`mailto:` and the like), which no listener sees; what a person does themselves (*Open link in new tab* of the browser's own menu, HTML pasted into an editable part); a link in a closed shadow tree that the browser itself makes (the controls of a `video`, a `details`), pressed by a person.
  - **`wyrm.js` is not a proof.** It held against 58 pages, after a review found four more it did not hold against. A call that puts a frame into a document and that the script does not know, in a browser of tomorrow, gives a page WebRTC back, because no policy stops WebRTC in Chrome or WebKit. Run `tool/artifact_attacks` for a new version of a browser and after a change of the head; it is not part of CI (it needs the browsers).
- **The lock of the web view is proven in part only** (review of 2026-12-23). "Read back" in amendment 1 reads the objects `ArtifactWebViews.swift` has just written (`isLockdownModeEnabled`, `proxyConfigurations`), and WebKit has no call that lists the rule lists of a view: it shows that the values were set, not that the web view obeys them. What is proven before the page is loaded is Lockdown Mode alone, by `typeof RTCPeerConnection` in an empty document of the same web view. The proxy and the rule list have no probe at run time: a probe would send a request and see where it goes, and where the lock did not take, that request leaves the computer. They rest on the measured run (`test_driver/artifacts_app_test.dart`), which is not part of CI and has to be repeated for a new macOS or a new version of the two packages.
- **`gateway.artifacts.writes` is advice to the client** (decision 7). The gateway announces it (`artifact_writes` in `/api/info`) and Studio's host obeys it; the server cannot tell the write of a page from any other write of the same session, so it refuses none. It stops the pages of an honest Studio. It does not stop a changed client, or a person who writes the same value by hand: those are held by the person's rights alone, as always.
- A list or a parameter of a native page takes its node and all below it into the session for a browser (ADR 0078), so a list of a section's own children takes the section. The floor `wy/<site>/<section>/<name>` holds for the patterns of HTML pages only (`artifactCutFault`); whether a native list should take one level instead needs the gateway to take such a key.
- Tasks of the agent on a site below the gateway's own: `approve {steps}` is refused there (ADR 0049), so a `deploy` step is too; drafts work.
