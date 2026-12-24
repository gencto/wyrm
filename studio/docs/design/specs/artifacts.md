# HTML pages in views: how they are built and what they are kept from

Decision: ADR 0058 with its amendments. What a page may call:
`contracts/studio/bridge.md`. This text is for those who change the host.

## The parts

| Where | What |
|---|---|
| `business/lib/wyrm/artifacts/artifact_rules.dart` | keys, patterns and the limits; `artifactMatches` is stricter than `keyMatches` of the grants and serves declarations only |
| `business/lib/wyrm/artifacts/artifact_page.dart` | the policy and `wyrm.js` put before the page, the guards on the file, the hash of the permission |
| `business/lib/wyrm/artifacts/artifact_host.dart` | the host's side of `wyrm-bridge/1`: one host per page on screen |
| `business/lib/wyrm/decode/artifact_wire.dart`, `artifact_decl.dart` | the only places the JSON of a page and of a declaration is read |
| `ui/lib/artifacts/artifact_frame*.dart` | the frame of the platform: `artifactFrame()` and `artifactFrameInBrowser` |
| `ui/lib/artifacts/artifact_pane.dart` | the only place a frame is made |
| `tool/artifact_attacks/` | pages that try every way out, run in real browsers against listeners on this computer |
| `app/lib/connectors/artifact_scope_connector.dart` | gives the panes below it the host, the project's files and its switch |

A web view for another platform is a new file behind the conditional export of
`artifact_frame.dart`. It exports the same two names, blocks every navigation
of the page, and answers `ArtifactFrameFault` when it cannot run a page safely.

## The page is hostile code

It may come from an assistant, from a colleague or from a site on the internet.
Nothing it says is believed, and its own `wyrm.js` is a convenience, not a
guard: the page can send any text to the host.

| It tries | What stops it |
|---|---|
| a key outside its declaration, `..`, a wildcard where a key belongs, `~val`, `@` | the host checks every key itself, against the declaration of the project and never against the block in the file |
| an action through a pattern for values | an action is matched by its node, or by the pattern that names it |
| a session for a browser (ADR 0078) wider than its pages: such a session takes nodes and trees, so a pattern is widened to what is before its first wildcard | a pattern goes into the session only when it spells `wy/<site>/<section>/<name>` before its first wildcard (`artifactCutFault`); with an earlier one *Open in browser* hands no session over and the checks name the pattern. A pattern of `reads` is read there as the host reads it: `…/~act/<a>` in it allows nothing |
| a wider declaration through a page parameter | a value of a parameter must lie under the node the manifest declares for it |
| to set a value | off for the page until a person allows it for this very file (SHA-256); off for the project when it only shows; off for the site (`gateway.artifacts.writes`); then one confirmation per write, one at a time; then the rights of the person |
| to keep the permission in a changed file | another hash, no permission; *Import page* clears it too |
| to keep it in a changed text with the same hash: half of a surrogate pair is hashed as U+FFFD, whichever it is (a text out of JSON can hold one, a file of a disk cannot) | a text that is not well-formed has no permission at all (`isWellFormedText`), and the checks say so |
| to bring the permission along: whoever writes the file can write its hash | `withoutPermissions` drops it from a pasted document or manifest and from the page of a draft; only the switch of the builder gives it |
| a flood of messages, a huge message, thousands of keys | limits per message, per second and per page; a page past them is stopped |
| much work in few messages: 500 keys in one `subscribe`, followed and let go in turn, keys made up under a `**` | the keys asked for are counted, not the messages (`ArtifactLimits.asked`): past the budget a request is refused and does nothing. The `~meta` reads of a page run 8 at once and one nobody answers gives its place up after 10 s. The patterns of a declaration are read once per page (`ArtifactGate`), not once per key |
| the session, the storage, the document around it | a frame of an opaque origin (`sandbox="allow-scripts"`), without the session in it |
| to load from or send to an address | the policy before its first byte; a frame that loads a second document is stopped; see "In a browser" for what is left |
| to ask for clicks meant for Studio | while a dialog is open the frame takes no pointer |
| to get a yes by a press meant for the page: it draws something to press fast where *Write* will stand, and asks between two presses; or it moves *Write* by the length of what it writes | the question of a page (`ConfirmDialog(unasked: true)`) shows *Write* disabled and takes no press on it for 700 ms; a press that began before that is none, and a key held down presses nothing. Its text stands in a box of one height that scrolls, so the buttons are in one place whatever the page sends. Questions a person starts with a press of their own (a native part, a removal) are as they were |

**In a browser** (ADR 0058, amendment 5). Three things hold a page there, and
they are not equally strong:

| What | Holds | How strong |
|---|---|---|
| the frame: `sandbox="allow-scripts"`, an origin of its own | the session, the storage, popups, forms, the window around it | the browser's own wall |
| the policy before the file (`artifactCsp`), and the one of the document around the frame (`viewerCsp`: `frame-src 'none'`) | every request the page makes, and where its frame may go | the browser's own wall, with the hole below |
| `wyrm.js` (`artifactScript`), before any code of the page | WebRTC, which no policy stops in Chrome or WebKit; frames and `link` elements of the page's own; every link (a press on one is always called off; `#id` is scrolled to by the script) | code against code: it held against every page of `tool/artifact_attacks`, and it is not a proof |

`wyrm.js` takes what it needs from the built-in objects before the page runs
and calls nothing by its name afterwards (`uncurry`), so a page that changes
`Function.prototype.call` or `Element.prototype.matches` changes nothing for
it. Its rule for frames is one sentence: **no window inside the page, ever**
(`window.length` is 0 whenever code of the page can run). A text that names a
frame element is refused by everything that reads HTML, the element by
everything that puts a node somewhere, a frame the parser put in is taken out
before the next script (a `MutationObserver` and listeners in the capture
phase), and a page that still has a window inside loses its document. An
engine in which the script cannot set this up stops the page (`window.stop`).
The file check (`artifactFileFault`) refuses the same elements when they are
written in the file: a parser makes one only from a text that spells its name.

Only an HTML parser reads a text of the page: `DOMParser` takes `text/html`
alone, and `innerHTML` and the like throw in a document that is not HTML (an
XML parser makes a frame from a text that does not spell `<iframe`).
`createElement` refuses the names too, the shadow trees made by `attachShadow`
are watched like the document, and `shadowrootmode` is refused in the file and
in every text: a declared closed tree hides what is in it.

**Before a page enters a project** (Accept of a draft, *+ HTML file…*) a
person confirms that they trust where it came from: a question they did not
start (`ConfirmDialog(unasked: true)`), with the addresses a plain search
found in the text (`addressesIn`, `business/lib/wyrm/artifacts/artifact_addresses.dart`)
and the sentence that code can build one the search does not see. Cancel puts
nothing in place; the yes is bound to the hash of the text
(`AcceptDraftAction.trusted`); no draft and no tool can give it.

**What is left.** In Chrome a page can send its own frame to an address
(`location.href`, `<meta http-equiv="refresh">`). The document around the frame
refuses that, but Chrome has by then looked the name up and opened a TCP
connection to it; no byte of a request follows. A name can carry what the page
read, and the page can do it again and again. Nothing in a page or around a
frame stops a frame from starting a navigation. Therefore:

- a project has a switch *HTML pages in a browser too* (`artifactsInBrowser`),
  **on unless its person turned it off** (owner, 2026-12-24). This is decided
  in `ArtifactPane`, where the frame is made, from the platform and the
  switch; no caller passes it, so no way to open a project can forget it;
- the server of published views does not send the files when it is off;
- the declaration is what a page can give away: ask for little, read it before
  allowing it.

Run `studio/tool/artifact_attacks` (`npm install && npm run browsers && node
run.mjs`) after every change of `artifact_page.dart`, of the frame or of the
viewer's headers, and for a new version of a browser. It takes the head from
`business/tool/artifact_head.dart`, so it runs what Studio would give a
browser. Its last table is in ADR 0058, amendment 5.

Two more things the host does not prove (ADR 0058, *Open*):

- On macOS the answer of `lock` says that Lockdown Mode, the proxy and the rule
  list were set. Only Lockdown Mode is then proven, by `typeof
  RTCPeerConnection` in an empty document. The proxy and the rule list are
  proven by the measured run alone (`test_driver/artifacts_app_test.dart`):
  repeat it for a new macOS or a new version of the web view packages.
- `gateway.artifacts.writes` is advice: Studio's host obeys it, the gateway
  does not tell the write of a page from another write of the session.

A project a preview window gets from Studio carries no switch, so such a window
would draw no page in a browser (there is none there today).

## Tests

- `business/test/artifact_host_test.dart`: what a hostile page may try.
- `business/test/artifact_project_test.dart`: files, declarations, permission.
- `ui/test/artifact_pane_test.dart`: the frame's life, the halts, the switch.
- `app/test/artifact_gate_test.dart`: the viewer, *Open* in Studio, the lab and
  a preview window, in a browser and on a computer.

Run a changed host against a real broker too: the list of children once told
`TypeCode.number` for `number`, which every test with a fake page passed.
