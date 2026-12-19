# Offline: stale answers and the answer cache

Owner request (2026-12-19): Studio keeps what the broker answered and shows it while the broker is offline, and every place that shows broker data behaves correctly while it is offline. Earlier that day the site switcher showed a green dot for a downstream site that was away (fixed in `view_site_action.dart`, `_MoveWatched`); this spec is the review of every other place.

No board draws these states yet; the goldens `ui/test/goldens/offline_explorer_away.png`, `offline_explorer_cached.png` and `offline_sites.png` show them as built. Every rule here is **(proposed)**, decided under the owner's delegation (decide, record, do not ask). Nothing here has run against a live broker: every check is a business test against the fake gateway, a widget test or a golden.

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
2. A value that is stale is shown, with the stale mark (`Tone.neutral`, `Mark.dashed`, the word *stale*); the inspector adds the time it was last seen (`stale · 11:52:40`). The banner says why and since when (`StaleNoticeVm`, its age by `Formats.ago`, now from `state.clock`, ticked every 30 s by `StaleClockConnector` while something is stale).
3. A read that fails with a reach status keeps what the screen showed (§4); it never writes an empty table that a screen would draw as "nothing there".

### 2.1 What draws it

- `SelectSite.viewedStale` (`StaleReason { lost, away, cached }`) and `staleNote` (reason, since, now) feed the banner (`StudioFrameVm.stale`): *lost* = the gateway text of before; *away* = "`<site>` does not answer. Shown: the last it answered, `<age>`."; *cached* = "Shown: the answers of `<site>` kept `<age>`. Reading them again…". `StudioFrameVm.connected` is `stale?.cause != lost`.
- The switcher's rows: `SiteMark { up, away, unknown }` from `siteReaches` (dot, ring, dashed neutral).
- `SelectSite.stateOfLink(link)` is null while the viewed site is not live; Links draw `LinkStateWord.unknown`, the Explorer tree `NodeState.unknown` (a dashed dot), and the pills `UnknownPill`. Lists of failed or clearable links leave such links out.
- Sites: a node is drawn offline and an output's link state unknown while its site is not live; an output's own `status` and `error` words go (its `last_sent` and `backlog` stay, as values), as an upstream card's words already did.
- System: its header pill, liveliness dot and dimmed body follow `viewedStale == null`.
- After a site that was away answers again, `ApplyLiveValuesAction` runs `ReloadShownAction`, which reads again what is on screen: Links, Quarantine, Packages, Backups, Assistant, and now peers (while Sites watches them), the switcher's sites, the system's own reads and profiles (while System is shown), the historian (while followed) and Access (while shown).

## 3. The answer cache

Decision (owner delegation, 2026-12-19), as built:

- **In memory** (`AnswerCacheService`, `business/lib/redux/services/answer_cache/`), across a disconnect and a site switch: per site a `SiteAnswers` (`models/lib/site_answers.dart`) of the values under `wy/<site>/` with their sample time and quality, the tree's rows, their order and the open branches, and the links. `SaveAnswersAction` keeps the site on screen when another site is viewed (`ViewSiteAction`), when the gateway socket is lost (`WyrmConnectionDispatcher`, before `SetConnectedAction(false)`) and every 30 s while a disk record is open. `RestoreAnswersAction` puts a site back after a site switch and after a log-in (`openedSession`): it adds only what the state lacks, the tree and the links only when they are empty, marks the site `site.cachedAt` and each value `live.restored`, and opens the tree lists of the branches it put back. The reads of the site then answer over it.
- **On disk**, through the `storage` package (`AnswerRecords`, `storage/lib/src/answer_records.dart`, on the settings `BaseKeyValueStorage`), so a restart shows the last answers once logged in.
  - Record id: `answerIdOf(pinnedCaCodeOf(gateway, pins), user)` = SHA-256 of `wyrm-studio/answers/v1`, the CA code and the user's subject; keys `answers` (the index) and `answers/<id>`. Neither the code nor the user is written as it is.
  - The CA code is the SHA-256 of the DER of the CA **pinned** for the session's origin (`discovery.pins`, the one root `GatewayTrust` lets that connection trust). The gateway's own word (`/api/info` `ca_fp`) is never taken: another gateway could claim it and be shown this one's answers. A gateway without a pin (system roots, plain loopback) keeps its answers in memory only.
  - One user's answers are never shown to another user: the subject is part of the id, and any session end drops the memory (`detach` calls `close`).
  - Written to disk: values (as canonical CBOR, base64), tree rows (key, name, kind, type, unit, writable), their order, the open branches, and the switcher's sites at record level. Never written: tokens, `ptok`, passwords, secrets, a node's `cfg` (`nodes.detail`), action answers (`nodes.answers`: `issue_site_token` answers with a token), the Assistant's secrets. The links stay in memory only; peers and profiles are not cached (peers are not reset per site, so their site could be wrong).
  - Bounds (`AnswerBounds`): 2 000 values and 4 000 tree rows per site, a value of at most 4 KiB encoded, 16 sites per record, 2 MiB per record (sites dropped oldest first past it), 8 records in all (the oldest dropped). A site older than 7 days is dropped when a record is read.
  - Format: `answersVersion` in each record; a record of another version or that does not parse is dropped whole (no migration before release).
  - Written one at a time, at the moments above; never on each batch of values. A site kept while it is stale is dated when it was last live (`staleSince`: the cache's own time, the socket lost, the site away), so kept again it does not turn new and still goes after 7 days.
  - An explicit sign-out (*Log out*, *Sign out everywhere*) forgets the user's record (`forget`: memory, then disk); a session that ends otherwise drops the memory only.
- **Limit.** A cold start against a gateway that does not answer cannot log in, so the cache cannot be shown: it is read only after a log-in. Not worked around.
- **Limit.** Once a site's first answer clears `site.cachedAt`, the tree rows the cache put back look live; the open branches are listed again at once, which replaces them.
- **Limit.** System says *Unreachable* while it shows cached answers (its header follows `viewedStale`).

### 3.1 What is kept per site
| Part | From | Memory | Disk | Shown by |
|---|---|---|---|---|
| values under `wy/<site>/` | `live.values` (sample time, quality, plain value) | yes | yes | every value row, the switcher's `connected` |
| tree rows, order, open branches | `nodes.table`, `nodes.view`, `nodes.expanded` | yes | yes | Explorer tree, points table |
| links | `links.table`, `links.view`, directions | yes | no | Links, Sites devices and outputs |
| sites (record level) | `site.choices` | yes | yes | site switcher |

## 4. Reads that fail with a reach status

They keep what was shown; a site reached through another one is marked unreached (§1 B).

## 5. Inventory (2026-12-19)

Columns: what each place shows in case A and case B before this change, whether that was correct, and what changed. *Live value* = a key of `live.values`; *one-shot* = a read whose answer is kept in a slice; *live list* = `LiveListsService`; *tree watch* = `TreeWatchService`.

### 5.1 Statuses and values

| Screen / region | Source | File | A before | B before | Correct? | Fix |
|---|---|---|---|---|---|---|
| Switcher rows (dot) | live value `…/downstream/*/connected` | `wyrm/shell.dart` `awaySites`, `ui/shell/top_bar.dart` `_SiteRow` | every row kept its last dot: green | red ring + *offline* | A wrong | fixed: `SiteMark.unknown` (dashed, neutral) while the socket is lost, `away` ring while away |
| Top bar mark of the site on screen | `site.connected` + `awaySites` | `ui/shell/top_bar.dart` | warn ring | bad ring + *offline* | yes | — |
| Offline banner | `site.connected` | `ui/shell/studio_shell.dart` | shown | not shown | yes (B is the top bar's) | — |
| Sites map: self node | `site.connected` | `wyrm/sites.dart` `_nodes` | offline | green while viewing an away site | B wrong | fixed: offline while the viewed site does not answer (`_viewedAnswers`) |
| Sites inspector: self pill, version | `site.connected`, live `sys/version` | `wyrm/sites.dart` `SelfDetail` | offline, version frozen | connected | B wrong | fixed: the pill follows `_viewedAnswers`; the version is a held value under the banner |
| Sites: upstream node + inspector | one-shot (`RetrievePeersAction`) | `wyrm/decode/peers.dart`, `wyrm/sites.dart` | green, frozen | frozen; a failed read removed the node | wrong | fixed: connected only while live; a failed read keeps the node (`RetrievePeersAction`) |
| Sites: downstream node | one-shot, `connected: true` written in | `wyrm/decode/peers.dart:38` | green | an away broker green | wrong | fixed: connected only while that site is reached (`_answers`) |
| Sites: relayed node | `site.choices`, `connected: true` | `retrieve_peers_action.dart` | green | green | wrong | fixed: as a downstream node |
| Sites: device node + inspector | one-shot `links.table` | `wyrm/sites.dart` | last listed state | same | wrong | fixed: connected only while live |
| Sites: output node + inspector | live `sys/links/*/state`, `downstream/<l>/{status,error,last_sent,backlog}` | `wyrm/sites.dart` `_facts`, `stateOfLink` | frozen *connected* | same | wrong | fixed: offline, link state unknown, `status`/`error` words gone while not live |
| Upstream card (platform link) | live `<l>/<u>/status` | `wyrm/sites.dart`, `ui/containers/upstream_card.dart` | frozen good | same | wrong | fixed: no word while not live |
| System header pill | `site.connected` | `ui/.../system_screen.dart` | *unreachable* | *running* | B wrong | fixed: follows `viewedStale == null` |
| System header meta (version, uptime) | live `sys/*` | `selectors.dart` `sysStatus` | frozen *up for X* | frozen | wrong | not fixed: held values under the banner and the dimmed body |
| System overview tiles | live `sys/*` | `selectors.dart`, `system_mappers.dart` | frozen, body dimmed | frozen, full strength | B wrong | fixed for B: the body is dimmed while the site is stale; values held |
| System up/downstream tile names | live count + one-shot peers | `selectors.dart` `connectedPeer` | frozen | frozen | B wrong | not fixed: held, under the dimmed body |
| System links tile (failed link) | `stateOfLink` | `selectors.dart` `failedLinks` | frozen | frozen | B wrong | fixed: a link whose state is not live is not counted failed |
| System standby + its tab dot | live `standby_*` | `selectors.dart` `standby` | tab dot frozen | frozen | wrong | not fixed: held, under the banner |
| System attention panel | live `sys`, `stateOfLink`, one-shot | `selectors.dart` `attention` | frozen | frozen | wrong | partly: link states unknown are left out; the rest held under the banner |
| System liveliness dot | `site.connected` | `system_screen.dart` | red | green | B wrong | fixed: follows `viewedStale == null` |
| System clear-connections list | `stateOfLink` | `selectors.dart` `clearableLinks` | frozen | frozen | B wrong | fixed: a link whose state is not known is not offered |
| Broker version card, update dialog | live `sys`, `site.connected` | `selectors.dart` `selfUpdate`, `broker_update_dialog.dart` | lost countdown | an away site reads on trial | B wrong | not fixed: held under the banner |
| Links: state of a link | live `sys/links/*/state`, else one-shot | `selectors.dart` `stateOfLink` | frozen *connected* | same | wrong | fixed: `LinkStateWord.unknown` (`stateOfLink` null) |
| Links: packages, admission flags | live `sys/packages/*/*`, `sys/enable_quarantine`, `sys/allow_all_links` | `selectors.dart` | frozen | frozen | wrong | not fixed: held under the banner |
| Explorer tree: link dot, LinkPill | live `sys/links/<id>/state` | `wyrm/explorer.dart` `linkStateOf`, `pill` | frozen green | frozen | wrong | fixed: `NodeState.unknown`, dashed dot, `UnknownPill` |
| Explorer BrokerPill | live `<node>/connected` | `wyrm/explorer.dart` `pill` | frozen *connected* | right on the home side | A wrong | fixed: `UnknownPill` while not live |
| Explorer DriverPill (`status`) | live `<node>/status` | `wyrm/explorer.dart` `pill` | frozen | frozen | wrong | fixed: `UnknownPill` while not live |
| Explorer FlowPill | live flow `~val` | `wyrm/explorer.dart` | frozen *deployed* | frozen | wrong | fixed: `UnknownPill` while not live |
| Explorer points table, inspector, viewer | live value | `wyrm/explorer.dart` `pointRows`, `PointInspector`, viewer | *stale*, time hidden | quality as current | B wrong | fixed: stale per site and per restored value; the inspector shows the time last seen; the viewer is not live |
| Explorer Contents rows | live value | `wyrm/explorer.dart` | as current | as current | wrong | not fixed: values held under the banner (rows have no mark) |
| Explorer Diagnostics facts | live value | `wyrm/explorer.dart` | frozen | frozen | wrong | not fixed: held under the banner |
| Explorer subtitle *last read* | sample times | `wyrm/explorer.dart` | time of the last sample | same | yes (a time, not a claim) | — |
| Explorer tree | tree watch | `nodes` slice | kept | a failed list emptied the branch | B wrong | fixed: a reach failure keeps the branch and retries (`ListFailedAction`, `tree_watch.dart`) |
| Flows rows, picked flow | one-shot + live `~val` | `selectors.dart` `shownTable`, `flow_val.dart` | frozen *deployed* | same | wrong | not fixed: held under the banner |
| Flow editor summary, block values | live `~val` + block keys | `flow_view.dart` | as current | same | wrong | not fixed: held under the banner |
| History stats, groups | one-shot + live `sys/history/*` | `selectors.dart` | frozen | frozen | wrong | not fixed: held under the banner |
| History trend (following) | live samples | `history_trend.dart` | stops, still *following now* | same | wrong | not fixed: stops under the banner; the series is kept (§5.2) |
| Assistant task state, composer | live `<agent>/tasks/*` | `selectors.dart` `standingOf`, `composerOf` | a task stays *Working*, Cancel offered | same | wrong | not fixed: held under the banner |
| Assistant budget used today | live value | `selectors.dart` | frozen | frozen | wrong | not fixed: held under the banner |
| Alarm | — | — | — | — | no Alarm screen exists in Studio | — |
| Device connectivity (no internet) | OS | `selectors.dart` `isConnected` | unaffected | unaffected | yes (not the broker) | — |

### 5.2 Reads (`Retrieve*`, `Poll*`, `Load*`, `Follow*`)

A failure in case A comes after 30 s (`disconnected`); in case B as a reach status. Actions not listed keep their state on a failure (they throw, or keep).

| Action | Writes | On a failure before | Correct? | Fix |
|---|---|---|---|---|
| `RetrievePeersAction` | `peers` | children read as `[]`: upstreams and brokers below vanish, `outputs` null | wrong | fixed: keeps the peers on a reach failure |
| `RetrieveOutputTreeAction` | `peers.outputTree` | an empty tree, *offers nothing* | wrong | fixed: keeps the tree; a site reached through another is marked unreached |
| `RetrieveSitesAction` | `site.choices` | a hop skipped: the switcher shrinks to the home site, the `connected` watches go | wrong | fixed: keeps the hops it held |
| `RetrieveLinksAction` | `links` | keeps; a failed meta zeroes `updatesAvailable` | partly | fixed: keeps the table and `updatesAvailable` |
| `RetrieveProfilesAction` | `system.profiles` | rows wiped, a `not found` note | wrong | fixed: keeps the rows |
| `RetrieveHistoryAction` | `nodes.history` | the chart wiped | wrong | fixed: keeps the chart |
| `RetrieveSeriesAction`, `LoadTrendWindowAction`, `LoadTrendExtremesAction` | `historian.series`, `detail`, `low`/`high` | the trend drawn empty | wrong | fixed: keep what they held; `seriesAt` kept with the held series |
| `RetrieveHistorianAction`, `RetrieveFlowsAction` | `historian`, `flows` | keep when all fails; a partial failure drops picked points / facts | partly | not fixed: the partial case drops a picked point's facts until the next read |
| `RetrieveBlockLibraryAction` | `flowEditor.library` | custom blocks shown as *off* | wrong | fixed: keeps the library |
| `RetrieveAccessAction`, `PollAccessAction` | `access.grants`, `access.audit` | wiped, every 10 s in A | wrong | fixed: keep users and grants (`readAccess` rethrows a reach failure) |
| `RetrieveAgentAction`, `RetrieveAgentSecretsAction` | `assistant.config`, `secrets` | wiped | wrong | fixed: keep the agent and its secret names |
| `RetrieveTasksAction` | `tasks.view` | emptied | wrong | fixed: keeps the tasks |
| `RetrieveInstallCatalogAction` | `linkInstall` | swallowed values: an away target reads as open | partly | not fixed: an away target still reads as open; recorded |
| `ListFailedAction` (tree) | `nodes` | the branch emptied, never opened again | wrong for reach | fixed: keeps the branch, marks the site unreached, retries |
| `LiveListFailedAction` | lists | keeps for reach | yes | — |
| `ReadFailedAction` | `live.failed` | the value hidden behind *read failed* | wrong for reach | fixed: keeps the value (stale) and marks the site unreached |

### 5.3 Services

- `LiveValuesService`: nothing on a socket loss (the client reopens the stream); a reach failure retries every 5 s.
- `LiveListsService`: nothing on a socket loss; a reach failure retries every 5 s; `ListRefreshed` after a reconnect replaces the list whole.
- `TreeWatchService`: nothing on a socket loss; a failed list was not opened again (fixed below).
- `reloads` after a reconnect and after a site switch: only `ReloadShownAction` (Links, Quarantine, Packages, Backups, Assistant). Peers, Sites, profiles, the system's own reads, History, Access were not read again, so a table kept through an outage stayed old once freshness was live again. Fixed: `ReloadShownAction` reads them while they are on screen, and runs again when the viewed site answers after being away (§2.1).
- `_MoveWatched` (`view_site_action.dart`) drops the values of the site left: with the cache, going back shows the cached values stale, not blank rows.

## 6. Tests

- `business/test/offline_test.dart`: case A (freshness, `lostAt`, unknown reach, banner reason, `stateOfLink` null), case B (a failed read keeps the value and marks the site away, a sample makes it live again; the home site is never away; a failed list keeps its rows, a not-found answer empties them; an upstream's `connected` false → true flips the switcher and reloads; the Sites map keeps its peers), and one test per read of §5.2 marked fixed that keeps what it showed (Links, output tree, Access, Assistant agent/secrets/tasks, block library, History series with `seriesAt`, the switcher's sites, profiles, a point's history chart, the trend window and its extremes). Each of those fails without its fix; `RetrievePeersAction`, `ListFailedAction` and `ReadFailedAction` are the case-B tests above.
- `business/test/sites_outputs_test.dart`: an output's own words go once the gateway is lost, its count stays.
- `business/test/answer_cache_test.dart`: codec round trip; 7 days, another version and bad text dropped; bounds; record id; 8 records; restore after a restart; another user or gateway sees nothing; a gateway that claims the pinned gateway's CA code, and one without a pin, read nothing and write nothing; memory only without a pin; a new session never sees the memory of the one before; answers kept again while stale keep the time they were last live and still go after 7 days; *Log out* forgets; no secret written; a site switch round trip.
- Goldens (`ui/test/goldens`): `offline_explorer_away`, `offline_explorer_cached`, `offline_sites`.
