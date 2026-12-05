# ADR 0058 — HTML pages in a view project, written by Claude, fed by the view's paths

**Status:** proposed (analysis asked by the owner 2026-12-05; layout and writes answered the same day, decisions 1, 6 and 7) · 2026-12-05. Touches ADR 0057 (published views), ADR 0041 (Claude connector, remote MCP), ADR 0025 (DQL), ADR 0014 (history), ADR 0009 (gateway trust), PR #71 (`studio/genui-lab`), `studio/docs/design/specs/genui-views.md`.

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

- Nothing yet.
