# ADR 0079 — Studio's own MCP server: Claude works on views and on Studio itself

**Status:** accepted · 2026-12-23 (owner: a local MCP for Studio, so that Claude can make views and manage Studio). Not built. Extends ADR 0058 (drafts, artifacts), ADR 0041 (the Claude connector, which works on the broker), ADR 0057 (view projects live in Studio, the broker holds no screens).

## Context

`wyrm-mcp` works on the broker as a gateway user. It cannot see a view project, the page on screen or a setting: those are on the person's computer, in Studio. The built-in chat has the same need and is answered through its task (ADR 0058, amendment 2). This ADR is the way in for a client outside Studio: Claude Code, Claude Desktop, any other MCP client.

## Decision

1. **A listener of its own, on loopback, off by default.** System ▸ *Studio for Claude* turns it on: `http://127.0.0.1:8481/mcp` (another port when it is taken; the dialog shows it). It is not a path of `ViewerServer`, which may be open to the network. It never binds another address. Desktop only.
2. **A client has a name and a token.** *Add client* makes 256 random bits, shows them once with the ready command (`claude mcp add --transport http wyrm-studio … --header "Authorization: Bearer …"`), and keeps the SHA-256, the name, when it was last used and its switches. *Remove* ends its sessions at once. Up to 8 clients. No token, a `Host` that is not `127.0.0.1:<port>`, or any `Origin` header: `403`, with no word of why. (A browser sends an `Origin`; no MCP client of a person's own needs one.)
3. **It acts for the person who is logged in, and only while Studio is open and unlocked.** Locked or logged out, `studio_status` answers and every other tool is refused with `locked` or `logged_out`. The server gives no session, token or password of the gateway, and has no tool that writes a value, runs an action or deploys: that is `wyrm-mcp`, with its own user and its own audit.
4. **The protocol** is Streamable HTTP, with the current revision (2026-07-28) and `initialize` for older clients. `mcp_dart` (2.4.5, 2026-12-03) is tried first, since the official `dart_mcp` 0.5.2 has no HTTP server; whichever is taken stays behind `StudioMcp`, so the tools do not know it. Bodies up to 3 MiB, 4 calls at a time, 60 a minute for a client.
5. **Claude Desktop** already runs WYRM's connector as a local program (ADR 0041), so `wyrm-mcp --studio http://127.0.0.1:8481` passes MCP between its stdio and this server; the extension gets two optional fields, the address and the token. The tools of the broker and of Studio then appear in one connector, Studio's as `studio_*`.

### Tools

| Tool | What it does | Asks the person |
|---|---|---|
| `studio_status` | version, site and user, workspace and page on screen, locked or not | no |
| `studio_catalog {part?}` | the catalog's schemas, the rules of a document, `wyrm-bridge/1`, examples | no |
| `studio_projects` | id, title, tags, pages and artifacts with their sizes, versions | no |
| `studio_project_read {project, page? \| file?, from?}` | one document in parts of ≤ 48 000 bytes; its hash (`base` of a draft) comes with the last part | no |
| `studio_draft_check` (the schema of `draft`) | the faults and the differences, nothing kept | no |
| `studio_draft` (the schema of ADR 0058, amendment 2, point 1) | puts a draft without faults in the inbox | **yes: it waits there** |
| `studio_draft_status {id}` | waiting, accepted, declined and what the person said | no |
| `studio_screenshot {draft? \| project+page, density}` | a PNG of a page as drawn, ≤ 1600 px on a side | the client's switch *May see pages*, off by default: it shows live values |
| `studio_open {workspace \| node \| project+page \| flow \| draft}` | shows it in the main window | no, but refused while an editor holds unsaved changes or a dialog is open |
| `studio_settings` | the settings below with their values and choices | no |
| `studio_settings_set {name, value}` | sets one | no; a notice with *Undo* |

Settings are a closed list, those that Studio has and that cost nothing to undo: `theme` (system, light, dark), `language`, `density` of the pages (auto, desktop, panel, phone, kiosk), a panel shown or hidden, and a project's preview window kept in front. Read only, never set: the gateway's address, *Share views* and its port, the tray. Not there at all: trust in a CA, device keys, users, log-out, this server's own clients. A setting that Studio gains later is not offered until a row is added.

A screenshot of a page that holds an artifact shows the artifact's name in its place: Flutter cannot read a web view's picture (ADR 0058, amendment 1). Every other tool answers with JSON, and every tool has a `title` and `readOnlyHint` or `destructiveHint`.

6. **What was done is visible.** The dialog lists each client's last 100 calls (tool, project, answer), kept in memory. A draft carries the client's name to the inbox.
7. **What a page says is data.** Titles, documents and names come back as values in JSON, never as text of the tool; the descriptions tell the model what a tool does and give no orders.

## Refused

- **The tools in `wyrm-mcp` with Studio's files read directly.** Two writers of one store, no preview, no person who accepts.
- **A tool that saves without the inbox.** The person would find a changed screen, and a wall panel shows what is saved.
- **stdio only.** Studio is one running program; a second one started by the client would not be the one on screen.
- **No token, since it is loopback.** Every program and every user of the computer reaches loopback, and a page in a browser can send to it.

## Consequences

- Claude makes and mends a page in a loop with real faults (`studio_draft_check`) and, when allowed, sees it; the person accepts once.
- Another program of the same person that can read the client's configuration can use its token. It gets what the table says and nothing of the broker.
- The build is parts E and H of ADR 0058, amendment 3.
