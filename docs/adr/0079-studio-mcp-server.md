# ADR 0079 — Studio's own MCP server: Claude works on views and on Studio itself

**Status:** accepted · 2026-12-23 (owner: a local MCP for Studio, so that Claude can make views and manage Studio). Built: part E, and the draft tools (part H). Extends ADR 0058 (drafts, artifacts), ADR 0041 (the Claude connector, which works on the broker), ADR 0057 (view projects live in Studio, the broker holds no screens).

## Context

`wyrm-mcp` works on the broker as a gateway user. It cannot see a view project, the page on screen or a setting: those are on the person's computer, in Studio. The built-in chat has the same need and is answered through its task (ADR 0058, amendment 2). This ADR is the way in for a client outside Studio: Claude Code, Claude Desktop, any other MCP client.

## Decision

1. **A listener of its own, on loopback, off by default.** System ▸ *Studio for Claude* turns it on: `http://127.0.0.1:8481/mcp` (another port when it is taken; the dialog shows it). It is not a path of `ViewerServer`, which may be open to the network. It never binds another address. Desktop only.
2. **A client has a name and a token.** *Add client* makes 256 random bits, shows them once with the ready command (`claude mcp add --transport http wyrm-studio … --header 'Authorization: Bearer ${WYRM_STUDIO_TOKEN}'`: Claude Code fills in the variable, so the token is no argument and in no history), and keeps the SHA-256, the name, when it was last used and its switches. *Remove* ends its sessions at once. Up to 8 clients. No token, a `Host` that is not `127.0.0.1:<port>`, or any `Origin` header: `403`, with no word of why. (A browser sends an `Origin`; no MCP client of a person's own needs one.)
   **2a. `wyrm-mcp` does not send its token.** While Studio is closed, another program or another user of the computer can take the port, and a client that shows its token would hand it over. So `wyrm-mcp --studio` first asks `GET /mcp/proof` with a random nonce; the answer is an HMAC-SHA-256 over the nonce **and the port**, so a program on the usual port cannot pass on the proof of a Studio that listens on another. Then, on the same connection only, it sends its request with `Authorization: Wyrm id=…,at=…,nonce=…,mac=…`: an HMAC over the port, the time, a nonce and the SHA-256 of the body. Studio takes a request once and within 30 s of its clock. The key of both is `HMAC-SHA-256(token, "wyrm-studio/1 key")`, made once when the client is added. A listener without the proof gets a name, a nonce and nothing else, and no list or answer of it is taken. The texts are in `client_proof.dart` and `studio/proof.rs`, with one test vector. A Unix socket was not taken: it needs a named pipe on Windows and leaves the dialog's one address in two forms.

   *What remains.* (a) A client that connects by HTTP itself (Claude Code with `--transport http`) shows its token to whatever listens, because the protocol has no such proof. Whoever takes the port while Studio is closed gets that client's token and can use it once Studio runs, until the person removes the client. Claude Code can start `wyrm-mcp --studio` instead (`docs/claude.md`), and that is the way to advise on a computer with other users. (b) Studio has to keep the key, since it proves itself with it.

   **2b. Where the key is.** The settings keep the SHA-256 of the token and nothing else of it: it checks a shown token, and neither the token nor the key follows from it. The key is in a file of its own beside the settings, `mcp-keys/client-<id>.key`, mode 0600 in a folder of mode 0700, written as the key of Studio's own certificate is (ADR 0057). The mode is checked at each use: a file that others may read, or a link, is no key, and the client's signed requests and its question for a proof get the same `403`. A client whose key cannot be kept private is not made. *Remove* deletes the file. On Windows there is no mode to check, and the folder has the rights of the person's application data, as for that certificate. A program that runs as the person can read the file; it can read the client's configuration with the token too.
3. **It acts for the person who is logged in, and only while Studio is open and unlocked.** Locked or logged out, `studio_status` answers and every other tool is refused with `locked` or `logged_out`. The server gives no session, token or password of the gateway, and has no tool that writes a value, runs an action or deploys: that is `wyrm-mcp`, with its own user and its own audit.
4. **The protocol** is Streamable HTTP, with the current revision (2026-07-28) and `initialize` for older clients. `mcp_dart` (2.4.5, 2026-12-03) is tried first, since the official `dart_mcp` 0.5.2 has no HTTP server; whichever is taken stays behind `StudioMcp`, so the tools do not know it. Bodies up to 3 MiB, 4 calls at a time, 60 a minute for a client.
5. **Claude Desktop** already runs WYRM's connector as a local program (ADR 0041), so `wyrm-mcp --studio http://127.0.0.1:8481` passes MCP between its stdio and this server; the extension gets two optional fields, the address and the token. The tools of the broker and of Studio then appear in one connector, Studio's as `studio_*`. The connector's `read_only` holds for both: with it, `wyrm-mcp` lists and passes on only the tools of a list of its own (`studio_status`, `studio_catalog`, `studio_projects`, `studio_project_read`, `studio_draft_check`, `studio_draft_status`, `studio_screenshot`, `studio_settings`) and refuses any other `studio_*` before anything is sent. It does not go by Studio's `readOnlyHint`; a new tool counts as one that changes something until it is added there. A closed Studio is the answer of a tool, not the end of the connector, and one that is started later is found.

### Tools

| Tool | What it does | Asks the person |
|---|---|---|
| `studio_status` | version, site and user, workspace and page on screen, locked or not | no |
| `studio_catalog {part?}` | the catalog's schemas, the rules of a document, `wyrm-bridge/1`, examples | no |
| `studio_projects` | id, title, tags, pages and artifacts with their sizes, versions | no |
| `studio_project_read {project, page? \| file?, from?}` | one document in parts of ≤ 48 000 bytes; its hash (`base` of a draft) comes with the last part | no |
| `studio_draft_check` (the schema of `draft`) | the faults and the differences, nothing kept | no |
| `studio_draft` (the schema of ADR 0058, amendment 2, point 1) | puts a draft without faults in the inbox | **yes: it waits there** |
| `studio_draft_status {id?}` | the drafts of this client: waiting, accepted, declined and what the person said | no |
| `studio_screenshot {draft? \| project+page, density}` | a PNG of a page as drawn, ≤ 1600 px on a side | the client's switch *May see pages*, off by default: it shows live values |
| `studio_open {workspace \| node \| project+page \| flow \| draft}` | shows it in the main window | no, but refused while an editor holds unsaved changes or a dialog is open |
| `studio_settings` | the settings below with their values and choices | no |
| `studio_settings_set {name, value}` | sets one | no; a notice with *Undo* |

Settings are a closed list, those that Studio has and that cost nothing to undo: `theme` (system, light, dark), `language`, `density` of the pages (auto, desktop, panel, phone, kiosk), a panel shown or hidden, and a project's preview window kept in front. Read only, never set: the gateway's address, *Share views* and its port, the tray. Not there at all: trust in a CA, device keys, users, log-out, this server's own clients. A setting that Studio gains later is not offered until a row is added.

A screenshot of a page that holds an artifact shows the artifact's name in its place: Flutter cannot read a web view's picture (ADR 0058, amendment 1). Every other tool answers with JSON, and every tool has a `title` and `readOnlyHint` or `destructiveHint`.

As built, it differs from the table in this:

- `studio_settings_set` also takes `of`, the panel or the project that a setting belongs to. Panels have a width (`panel_width`) and cannot be hidden, because Studio has no such state. `density` is that of the views editor. The preview window is `preview_in_front`.
- `studio_project_read` gives the hash only to a client that read the parts in order.
- `studio_open` shows a node of the site on screen only.
- `studio_draft_check` and `studio_draft` run the inbox's own check, the one of the chat's drafts: the schema, the catalog, the engine's verdict on a flow, the person's rights, and each key in the live tree. Both answer `{ok, faults, more_faults?}`, at most 40 faults, the bad ones first; a refused draft is an answer with `ok: false`, not an error. No answer gives the `base` of a document: only reading it does.
- `studio_draft_status` without `id` lists every draft of the client. A draft belongs to the client by its id, not its name, also after a restart. A draft of another client gets the same `not_found` as one that does not exist, in every tool that takes an id.
- A client that is removed, or a Studio that is locked, while its draft is checked leaves no draft behind.
- `studio_screenshot` draws the page without the project's frame and without parameters, and waits at most 3 s for values. With `draft` it draws the page as the waiting draft would make it (`page` picks another one). It loads nothing from the network, runs no HTML and changes nothing.
- **Who has shown nothing** gets a `403` with no word of why, also for a body that is too large; `413` and `429` are for a client that has proved itself. One other answer is given before that: `503` while the server is full. It says only that something is busy there, and a client that is refused for good must be able to tell the two apart.
- The body of a signed request comes before its MAC can be checked, and a client's name is no secret. So at most 4 such bodies of one name and 16 of all are taken at once, each for 5 s. A refused caller holds no place of the 32, even when the body it announced never comes.
- A question for a proof reads a key file only when the name is a client's, and one file. The file's mode is still checked at each use (§2b).
- An answer is waited for 60 s. After that the tool changes nothing: it asks right before the change (`ToolCall.mayAct`). When it had begun, the refusal says so, and `studio_open` takes no further step.
- `studio_open` checks that a dataflow is there. A client changes at most 10 settings a minute, and the person has one notice for each setting, whose *Undo* goes back to what was before the client's first change.
- Known limits: the requests that were taken are forgotten when the server is switched off, so a signed request that somebody recorded could be sent once more within its 30 s if the server is switched on again on the same port. On Windows no mode of the key files and of the token file is checked.
- **A picture of a draft shows only what the person's pages show already.** The client writes the draft, so it picks the keys in it, and *May see pages* was given for the pages that the person has. Live values are read only for the keys that the kept project's parts bind, its parameters filled; a list is read only when a kept page has that list, and of its rows only the paths that page reads. Of a new project nothing is read. No read goes out for any other key: its part is drawn with no value and the mark "Value not shown", and a list that is not read is drawn as one row. What a kept HTML page declares does not count, and stored queries belong to HTML pages, so no picture asks one. There is no second permission for more: after *Accept* the page is the person's, and its picture is whole (`kept_reads.dart`).
- **No client changes the inbox under the person's hand.** While the inbox is on screen, `studio_open` of anything but the draft on it, and every `studio_settings_set`, answer `busy`. A new draft never takes the selection. As a second line, the buttons of the draft wait 1 s, and *Accept* does nothing, after each change of the page that the person did not make: a draft that a client shows, the first draft picked when the page opens, the window brought to the front, a new row in the list (`draft_guard.dart`).
- HTML pages (`wyrm-bridge/1`): `studio_catalog` gives `bridge` and `example_html`; `studio_projects` names the HTML files and `studio_project_read` reads them by `file`. No tool gives a permission: a draft with `allowWrites` or `artifactsInBrowser` of its own is refused, one inside a page's document is dropped, and `studio_settings_set` has neither. A person switches them on.
- A batch of JSON-RPC messages is refused, and there is no stream of the server's own (`GET /mcp` is `405`).
- `mcp_dart`'s own HTTP server was not taken: it answers `OPTIONS` before it asks for a token, allows every origin, reads bodies without a bound and says why it refuses. Studio has its own front and uses the package's protocol behind it.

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
