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
| to load from or send to an address | the policy before its first byte; a frame that loads a second document is stopped |
| to ask for clicks meant for Studio | while a dialog is open the frame takes no pointer |
| to get a yes by a press meant for the page: it draws something to press fast where *Write* will stand, and asks between two presses; or it moves *Write* by the length of what it writes | the question of a page (`ConfirmDialog(unasked: true)`) shows *Write* disabled and takes no press on it for 700 ms; a press that began before that is none, and a key held down presses nothing. Its text stands in a box of one height that scrolls, so the buttons are in one place whatever the page sends. Questions a person starts with a press of their own (a native part, a removal) are as they were |

**What is left.** In a browser the policy is not a wall: WebRTC, for one, is not
covered by it. The names are deleted before the page's code and a file that
holds them is refused, which stops accidents and not an attacker. So a page can
tell what it reads to somebody outside. Therefore:

- a browser draws HTML pages only for a project whose person switched on
  *In a browser too* (`artifactsInBrowser`, default off). This is decided in
  `ArtifactPane`, where the frame is made, from the platform and the switch;
  no caller passes it, so no way to open a project can forget it;
- the server of published views does not send the files when it is off;
- the declaration is what a page can give away: ask for little, read it before
  allowing it.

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
