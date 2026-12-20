# Sites › Up: outputs and platform links

Boards: *Studio · Sites* (top row: brokers above and outputs, ADR 0056 §5). The board has no frame of a platform link's inspector yet; until it has, the goldens `sites_platform`, `sites_platform_narrow`, `sites_platform_no_grant`, `sites_platform_long_link` and `install_platform_result` are the reference, and every rule below that the board does not show is **(proposed)**. Wiring and broker calls: `docs/studio.md` §7.5.

This spec covers the top layer of the map (the "Up" layer: where the site's data leaves) and the inspector of an output. The rest of Sites (brokers, quarantine, devices) is in `docs/studio.md` §7.5.

One rule shapes the layer: **an output is a link** (ADR 0056, 0074). Since 2026-12-19 no broker has a built-in `uplink`; a platform link (`uplink-mqtt`, `uplink-sparkplug`, `uplink-thingsboard`, `uplink-azure`, `uplink-aws`, `uplink-homeassistant`) is an ordinary link and one card, whatever number of upstreams it sends to.

## Regions
- **Top row of the map**: the brokers above, then one card per row of `attr.outputs` on `sys/upstream`, in the broker's order. Dotted edges from this broker to each output (muted when its link is not connected).
- **Output card** (three lines): the link id (mono); `<category> · <status>`; `sent HH:MM:SS · N waiting` or `nothing sent yet · N waiting` (only for a link whose direction is `out`; a two-way link has no third line).
- **Inspector of an output** (right panel, top to bottom): kind `OUTPUT`, the title (the broker's, else the link id), the pill of the link's state, the node key; facts; the warning (a platform link that reads nothing); the upstreams (a platform link); the group `WORK WITH IT`.

## Data
| Shown | Source | Notes |
|---|---|---|
| cards, title, category, direction | `sys/upstream` `attr.outputs` rows `{link, driver, title, category, direction}` | `builtin` is not read (always false since ADR 0074) |
| link state, pill | `sys/links/<link>/state` (live, `sys/links/*/state`) | not read yet: no pill, the card not drawn offline |
| status, error, last sent, waiting | `downstream/<link>/{status,error,last_sent,backlog}` (live, `downstream/*/…`) | a platform link's root sums its upstreams (ADR 0074 §3) |
| platform link or not | the row's `driver`: `uplink-<platform>`, `pkg:uplink-<platform>`, `pkg:uplink-<platform>-process` (`KnownLink.ofDriver`) | decides *Access*, the warning and *Grant access* |
| Access | `sys/links/<link>` `attr.grants` `[{path, level}]` | read when the output is picked; absent attribute = no grant; a reader who may not read the meta sees no *Access* fact |
| upstreams | `downstream/<link>` offers `add_upstream`: its folders whose meta has `attr.kind`, at most 32, in the tree's order | read when the output is picked, after each action on it, and when Sites comes back with it picked |
| an upstream's state | `downstream/<link>/<name>/{status,error}` (live, `downstream/<link>/*/{status,error}`) | watched only while that output is picked |
| actions | the metas of `downstream/<link>` and of each upstream | names, words (`display`), level, parameters, result |

## Words
Word for word, English (Ukrainian in `intl_uk.arb`):
- Facts: `Category`, `Link`, `Status`, `Last sent`, `Waiting to be sent`, `Error`, `Access`; Access value `read on wy/{site}/downstream` (one line per grant, `<level> on <path>`), or `none`.
- Warning (amber notice): `This link reads nothing yet. Grant it Read on the nodes whose values go up.`; the Home Assistant link adds `Commands from Home Assistant also need Write on the points they may set.`
- Upstreams: label `UPSTREAMS` with no upstream, `UPSTREAMS · <n>` with some; empty line `No upstream yet. Add one to start sending.`
- An upstream card: its name (mono, cut in the middle), its status word as the link says it (`connecting`, `connected`, `waiting`, `failed`, `disabled`; a word Studio does not know is shown as it came), its error (up to three lines), and one button per action of its node with the broker's words (`Set password`, `Test connection`, `Edit`, `Remove`).
- Rows of `WORK WITH IT`: the node's `add_upstream` in its own words (`Add MQTT upstream`, `Add Home Assistant upstream`, …), note `One more place this link sends to.`, code `add_upstream`; `Grant access`, note `The nodes whose values it may read. It reads nothing without a grant.`, code `grant`; `Open in Explorer`, note `Its settings and counters are in its own tree.`, code `downstream/<link>`.
- Confirmation of an action without parameters: title and button the action's words, message `Run “<action>” on <upstream>?`.
- Answer of an action that answers: title the action's words, note the upstream's name, the answer as JSON lines; nothing: `Done. The link said nothing more.`
- Grant form: title `Grant access to <link>`, note `Read or write outside its own branch.` (Home Assistant: the commands sentence added), fields `Key or pattern` (hint `wy/{site}/downstream/<link>`, help `A node under wy/{site}/downstream, dataflows or storage. Write {site} as it is: the broker puts its own name in.`) and `Level` (`none`, `list`, `read`, `write`), button `Grant access`.
- Result of Add a link of a platform link: `<name> reads nothing yet. Grant it Read on the nodes whose values go up.` (Home Assistant: the commands sentence added), and the button `Grant access` first in the row.

## Controls
| Control | Calls | Level |
|---|---|---|
| an output card | picks it: the inspector, the watch of its upstreams, the read of its tree (`PickSiteNodeAction`) | read |
| Add … upstream | the form of `downstream/<link>` ▸ `add_upstream` from its own parameters (`runNodeAction`); sent, the tree is read again | the action's level (config) |
| an upstream's action with parameters (Edit, Set password) | its form, as above | the action's level |
| an upstream's action without parameters and without a result (Remove) | a yes first, then the invoke | the action's level |
| an upstream's action with a result (Test connection) | the invoke at once, then its answer in a dialog | the action's level |
| Grant access (inspector, result of Add a link) | the grant form of Links (`showLinkGrant`), path filled `wy/{site}/downstream`, level `read`; sent: `sys/links/<link>` ▸ `grant {path, level}`, then the tree (and its grants) read again | config on `sys/links` |
| Open in Explorer | Explorer at `downstream/<link>` | read |

A button the user may not use is off, with the reason as its tooltip (`site.lacks(level, key)`): an upstream's action by its node and level, Add by the link's node, Grant access by `sys/links`.

**No right is given silently.** Nothing is granted before the user sends the grant form; the form proposes `read` on the site's `downstream`, never `write`, also for Home Assistant, whose `write` grant names the points commands may set and is the operator's own decision (ADR 0070, 0074 §4).

## States
- **Not read yet** (the moment after a pick): no upstreams group, no *Access* fact, no warning; the card's facts stand.
- **A link that does not answer** (stopped, or a reader who may not read its meta): no upstreams group, no *Access* fact, no warning (nothing is claimed that was not read).
- **A platform link with no grant that gives `read`**: the warning above everything else of the body; *Grant access* in ember.
- **A platform link with no upstream**: `UPSTREAMS`, the empty line, *Add … upstream* in ember.
- **An ordinary output** (history sync, file stores, messaging): no upstreams, no warning, no *Grant access* row; *Access* only when it has grants.
- **A broker before ADR 0056**: no output cards, no Add output.
- **Narrow** (1024 px wide): the cards keep inside the inspector; a long upstream name is cut in the middle, the status word keeps a quarter of the row, buttons wrap.
- **A long link id** (no title): the inspector's title wraps to two lines and ends in `…`, the key and the code of *Open in Explorer* are cut in the middle; that code goes under its note (`sites_platform_long_link`).

## Checklist
- [x] No built-in `uplink` case: no `uplinkLink`, no pattern `downstream/uplink/*/…`, no `KnownLink.uplink`, no `target`/`builtIn` on an output.
- [x] The six platform links have a title, a one-line summary, a tag (`UNS`, `SPB`, `TB`, `AZ`, `AWS`, `HA`) and the category Platforms in the catalog.
- [x] One card per platform link, read by `downstream/<link>/{status,error,last_sent,backlog}`.
- [x] The upstreams, their states and actions from the tree; every form the node's own.
- [x] The grant led to after Add a link and in the inspector; Home Assistant's `write` said; nothing granted before the form is sent.
- [x] One Add action: `add_upstream`, from the node's meta (no `add_<platform>` in Studio).
- [ ] The board: a frame of a platform link's inspector (upstreams, warning) on *Studio · Sites*.

## Found in the app
- `KeyText` measured its cut without the inherited letter spacing (Material's body style sets one, `mono` does not), so a long name cut in the middle was drawn wider than its box and its last glyph clipped. It now measures the style it draws.
- `ActionRow` drew its code beside the title at its whole width: a long one (`downstream/<long link>`) left the title no room and the row overflowed. A code that would leave the title and note less than `AppSizes.actionRowTitleMin` now goes under the note, cut in the middle there; a code that fits stays where it was.
