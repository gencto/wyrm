# Offline: stale answers and the answer cache

Owner request (2026-12-19): Studio keeps what the broker answered and shows it while the broker is offline, and every place that shows broker data behaves correctly while it is offline. Earlier that day the site switcher showed a green dot for a downstream site that was away (fixed in `view_site_action.dart`, `_MoveWatched`); this spec is the review of every other place.

No board draws these states yet. Every rule here is **(proposed)**, decided under the owner's delegation (decide, record, do not ask).

## 1. Two kinds of offline

- **A. The gateway socket is lost.** `WyrmConnectionDispatcher` sets `site.connected = false` and `site.lostAt`. `ReconnectingClient` streams (`list`, `subscribe`) do not fail: they wait and open again on the next connection, so `live.values` keeps the last samples and nothing tells a screen. A one-shot read waits up to 30 s, then fails with `disconnected`.
- **B. The gateway answers, the site on screen does not.** Only a broker below another one, reached through it (a switcher row with a `parent` and a `node`: `SelectSite.reachedThrough`). The node above reads `wy/<parent>/downstream/<node>/connected` false, or a read under `wy/<site>/` fails with a reach status (`timeout`, `disconnected`, `not_available`, `closed`) and `SiteUnreachedAction` writes `site.unreached[<site>]`. A link of the site logged into that stops answering never makes that site away.

## 2. Freshness, in one place

`models/lib/freshness.dart`: `Freshness { live, stale, unknown }`. `models/lib/site_reach.dart`: `SiteReach { reached, away, unknown }`. Both are computed only in `business/lib/wyrm/freshness.dart` and read through `SelectSite.reachOf / freshnessOf / staleSince / viewedFreshness / viewedStaleSince` and `SelectLive.freshnessOf(key)`.

- `reachOf(site)`: `unknown` while the socket is lost; `away` when `site.unreached` names it, when a broker it is reached through is away, or when its `connected` reads false; `unknown` when that `connected` is not read yet or comes only from the cache; else `reached`. The site logged into and an upstream are `reached` while the socket is up.
- `freshnessOf(site)`: `stale` while the socket is lost, while the site is away, and while its tables come from the cache (`site.cachedAt`); else `live`. A site whose `connected` is not read yet is live: nothing says it is away.
- `staleSince(site)`: `site.lostAt` (A); the time of the sample that said it is away, or the time `site.unreached` took (B); the time the cache took the site's tables.
- `SelectLive.freshnessOf(key)`: its site's freshness, and `stale` while the value came from the cache and no sample confirmed it (`live.restored`).
- A site answers again when a value or a list of its own comes (`SiteAnsweredAction`, run by `SetLiveValuesAction` and `ChildrenListedAction`): it leaves `site.unreached` and `site.cachedAt`. A new socket clears `site.unreached` (`SetConnectedAction`).

Rules for every screen:
1. A status (online, connected, running, a link's state, a quality) is computed from a value only while that value is live. From a stale value it is `unknown`, never the last good state.
2. A value that is stale is shown, with the stale mark (`Tone.neutral`, `Mark.dashed`, the word *stale*) and its age where the sample time is known (*last seen 3 min ago*, `Formats.ago`, now from `state.clock`).
3. A read that fails with a reach status keeps what the screen showed (§4); it never writes an empty table that a screen would draw as "nothing there".

## 3. The answer cache

Decision (owner delegation, 2026-12-19):

- **In memory**, across a disconnect and a site switch: the last answers of each site (values with their sample time, the tree's `~meta` lists, the links, the peers, the profiles, the switcher's sites), kept when the site is left and put back, marked stale, when it is shown again. The reads of the site then answer over it.
- **On disk**, through the `storage` package (`BaseKeyValueStorage`, sembast), so a restart or a switch back to an away site shows the last answers once logged in.
  - Key: `answers/<sha256(gateway ca_fp, user)>`, one record per gateway and user holding every site's answers. The gateway is known by `ca_fp` of `GET /api/info`; a gateway that gives none is cached in memory only. One user's cache is never shown to another user: the user is part of the key.
  - Never stored: tokens, `ptok`, passwords, secrets, a node's `cfg` (`nodes.detail`), action answers (`nodes.answers`: `issue_site_token` answers with a token), the Assistant's secrets. What is stored is a whitelist (§3.1).
  - Bounds: 2 000 values and 4 000 tree rows per site, a value of at most 4 KiB encoded, 16 sites per record, 2 MiB per record (sites dropped oldest first past it), 8 records in all (the oldest dropped). An entry older than 7 days is dropped when the cache is read.
  - Format: a version number in each record; a record of another version is dropped (no migration before release).
  - Written when the socket is lost, when a site is left, and at most every 30 s while values come; never on each batch.
  - An explicit sign-out (*Log out*, *Sign out everywhere*) drops the user's record and the memory; a log out of any kind drops the memory.
- **Limit.** A cold start against a gateway that does not answer cannot log in, so the cache cannot be shown: it is read only after a log-in. Not worked around.

### 3.1 What is stored per site
| Part | From | Shown by |
|---|---|---|
| values under `wy/<site>/` | `live.values` (sample time, quality, plain value) | every value row, the switcher's `connected` |
| tree rows | `nodes.table`, `nodes.view`, `nodes.expanded` | Explorer tree, points table |
| links | `links.table`, `links.view` | Links, Sites devices |
| peers | `peers.table`, `peers.view`, `peers.outputs` | Sites map |
| sites (record level) | `site.choices` | site switcher |

## 4. Reads that fail with a reach status

They keep what was shown; a site reached through another one is marked unreached (§1 B).

## 5. Inventory (2026-12-19)

Columns: what each place shows in case A and case B before this change, whether that was correct, and what changed. *Live value* = a key of `live.values`; *one-shot* = a read whose answer is kept in a slice; *live list* = `LiveListsService`; *tree watch* = `TreeWatchService`.

### 5.1 Statuses and values

| Screen / region | Source | File | A before | B before | Correct? | Fix |
|---|---|---|---|---|---|---|
| Switcher rows (dot) | live value `…/downstream/*/connected` | `wyrm/shell.dart` `awaySites`, `ui/shell/top_bar.dart` `_SiteRow` | every row kept its last dot: green | red ring + *offline* | A wrong | PENDING |
| Top bar mark of the site on screen | `site.connected` + `awaySites` | `ui/shell/top_bar.dart` | warn ring | bad ring + *offline* | yes | — |
| Offline banner | `site.connected` | `ui/shell/studio_shell.dart` | shown | not shown | yes (B is the top bar's) | — |
| Sites map: self node | `site.connected` | `wyrm/sites.dart` `_nodes` | offline | green while viewing an away site | B wrong | PENDING |
| Sites inspector: self pill, version | `site.connected`, live `sys/version` | `wyrm/sites.dart` `SelfDetail` | offline, version frozen | connected | B wrong | PENDING |
| Sites: upstream node + inspector | one-shot (`RetrievePeersAction`) | `wyrm/decode/peers.dart`, `wyrm/sites.dart` | green, frozen | frozen; a failed read removed the node | wrong | PENDING |
| Sites: downstream node | one-shot, `connected: true` written in | `wyrm/decode/peers.dart:38` | green | an away broker green | wrong | PENDING |
| Sites: relayed node | `site.choices`, `connected: true` | `retrieve_peers_action.dart` | green | green | wrong | PENDING |
| Sites: device node + inspector | one-shot `links.table` | `wyrm/sites.dart` | last listed state | same | wrong | PENDING |
| Sites: output node + inspector | live `sys/links/*/state`, `downstream/<l>/{status,error,last_sent,backlog}` | `wyrm/sites.dart` `_facts`, `stateOfLink` | frozen *connected* | same | wrong | PENDING |
| Upstream card (platform link) | live `<l>/<u>/status` | `wyrm/sites.dart`, `ui/containers/upstream_card.dart` | frozen good | same | wrong | PENDING |
| System header pill | `site.connected` | `ui/.../system_screen.dart` | *unreachable* | *running* | B wrong | PENDING |
| System header meta (version, uptime) | live `sys/*` | `selectors.dart` `sysStatus` | frozen *up for X* | frozen | wrong | PENDING |
| System overview tiles | live `sys/*` | `selectors.dart`, `system_mappers.dart` | frozen, body dimmed | frozen, full strength | B wrong | PENDING |
| System up/downstream tile names | live count + one-shot peers | `selectors.dart` `connectedPeer` | frozen | frozen | B wrong | PENDING |
| System links tile (failed link) | `stateOfLink` | `selectors.dart` `failedLinks` | frozen | frozen | B wrong | PENDING |
| System standby + its tab dot | live `standby_*` | `selectors.dart` `standby` | tab dot frozen | frozen | wrong | PENDING |
| System attention panel | live `sys`, `stateOfLink`, one-shot | `selectors.dart` `attention` | frozen | frozen | wrong | PENDING |
| System liveliness dot | `site.connected` | `system_screen.dart` | red | green | B wrong | PENDING |
| System clear-connections list | `stateOfLink` | `selectors.dart` `clearableLinks` | frozen | frozen | B wrong | PENDING |
| Broker version card, update dialog | live `sys`, `site.connected` | `selectors.dart` `selfUpdate`, `broker_update_dialog.dart` | lost countdown | an away site reads on trial | B wrong | PENDING |
| Links: state of a link | live `sys/links/*/state`, else one-shot | `selectors.dart` `stateOfLink` | frozen *connected* | same | wrong | PENDING |
| Links: packages, admission flags | live `sys/packages/*/*`, `sys/enable_quarantine`, `sys/allow_all_links` | `selectors.dart` | frozen | frozen | wrong | PENDING |
| Explorer tree: link dot, LinkPill | live `sys/links/<id>/state` | `wyrm/explorer.dart` `linkStateOf`, `pill` | frozen green | frozen | wrong | PENDING |
| Explorer BrokerPill | live `<node>/connected` | `wyrm/explorer.dart` `pill` | frozen *connected* | right on the home side | A wrong | PENDING |
| Explorer DriverPill (`status`) | live `<node>/status` | `wyrm/explorer.dart` `pill` | frozen | frozen | wrong | PENDING |
| Explorer FlowPill | live flow `~val` | `wyrm/explorer.dart` | frozen *deployed* | frozen | wrong | PENDING |
| Explorer points table, inspector, viewer | live value | `wyrm/explorer.dart` `pointRows`, `PointInspector`, viewer | *stale*, time hidden | quality as current | B wrong | PENDING |
| Explorer Contents rows | live value | `wyrm/explorer.dart` | as current | as current | wrong | PENDING |
| Explorer Diagnostics facts | live value | `wyrm/explorer.dart` | frozen | frozen | wrong | PENDING |
| Explorer subtitle *last read* | sample times | `wyrm/explorer.dart` | time of the last sample | same | yes (a time, not a claim) | — |
| Explorer tree | tree watch | `nodes` slice | kept | a failed list emptied the branch | B wrong | PENDING |
| Flows rows, picked flow | one-shot + live `~val` | `selectors.dart` `shownTable`, `flow_val.dart` | frozen *deployed* | same | wrong | PENDING |
| Flow editor summary, block values | live `~val` + block keys | `flow_view.dart` | as current | same | wrong | PENDING |
| History stats, groups | one-shot + live `sys/history/*` | `selectors.dart` | frozen | frozen | wrong | PENDING |
| History trend (following) | live samples | `history_trend.dart` | stops, still *following now* | same | wrong | PENDING |
| Assistant task state, composer | live `<agent>/tasks/*` | `selectors.dart` `standingOf`, `composerOf` | a task stays *Working*, Cancel offered | same | wrong | PENDING |
| Assistant budget used today | live value | `selectors.dart` | frozen | frozen | wrong | PENDING |
| Alarm | — | — | — | — | no Alarm screen exists in Studio | — |
| Device connectivity (no internet) | OS | `selectors.dart` `isConnected` | unaffected | unaffected | yes (not the broker) | — |

### 5.2 Reads (`Retrieve*`, `Poll*`, `Load*`, `Follow*`)

A failure in case A comes after 30 s (`disconnected`); in case B as a reach status. Actions not listed keep their state on a failure (they throw, or keep).

| Action | Writes | On a failure before | Correct? | Fix |
|---|---|---|---|---|
| `RetrievePeersAction` | `peers` | children read as `[]`: upstreams and brokers below vanish, `outputs` null | wrong | PENDING |
| `RetrieveOutputTreeAction` | `peers.outputTree` | an empty tree, *offers nothing* | wrong | PENDING |
| `RetrieveSitesAction` | `site.choices` | a hop skipped: the switcher shrinks to the home site, the `connected` watches go | wrong | PENDING |
| `RetrieveLinksAction` | `links` | keeps; a failed meta zeroes `updatesAvailable` | partly | PENDING |
| `RetrieveProfilesAction` | `system.profiles` | rows wiped, a `not found` note | wrong | PENDING |
| `RetrieveHistoryAction` | `nodes.history` | the chart wiped | wrong | PENDING |
| `RetrieveSeriesAction`, `LoadTrendWindowAction`, `LoadTrendExtremesAction` | `historian.series`, `detail`, `low`/`high` | the trend drawn empty | wrong | PENDING |
| `RetrieveHistorianAction`, `RetrieveFlowsAction` | `historian`, `flows` | keep when all fails; a partial failure drops picked points / facts | partly | PENDING |
| `RetrieveBlockLibraryAction` | `flowEditor.library` | custom blocks shown as *off* | wrong | PENDING |
| `RetrieveAccessAction`, `PollAccessAction` | `access.grants`, `access.audit` | wiped, every 10 s in A | wrong | PENDING |
| `RetrieveAgentAction`, `RetrieveAgentSecretsAction` | `assistant.config`, `secrets` | wiped | wrong | PENDING |
| `RetrieveTasksAction` | `tasks.view` | emptied | wrong | PENDING |
| `RetrieveInstallCatalogAction` | `linkInstall` | swallowed values: an away target reads as open | partly | PENDING |
| `ListFailedAction` (tree) | `nodes` | the branch emptied, never opened again | wrong for reach | PENDING |
| `LiveListFailedAction` | lists | keeps for reach | yes | — |
| `ReadFailedAction` | `live.failed` | the value hidden behind *read failed* | wrong for reach | PENDING |

### 5.3 Services

- `LiveValuesService`: nothing on a socket loss (the client reopens the stream); a reach failure retries every 5 s.
- `LiveListsService`: nothing on a socket loss; a reach failure retries every 5 s; `ListRefreshed` after a reconnect replaces the list whole.
- `TreeWatchService`: nothing on a socket loss; a failed list was not opened again (fixed below).
- `reloads` after a reconnect and after a site switch: only `ReloadShownAction` (Links, Quarantine, Packages, Backups, Assistant). Peers, Sites, profiles, the system's own reads, History, Access were not read again, so a table kept through an outage stayed old once freshness was live again (fixed below).
- `_MoveWatched` (`view_site_action.dart`) drops the values of the site left: with the cache, going back shows the cached values stale, not blank rows.
