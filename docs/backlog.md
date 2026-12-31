# Backlog: owner remarks for the next iteration

Recorded 2026-10-22 from the owner's review of the demo chain
(`plant → edge → central`) in the Flutter explorer. Each item: what the
owner saw or asked for, what we know of the cause, a proposal, and the
decisions it needs. Numbers follow the owner's list (9 and 10 added the
same day: meta elements `@unit` and `@history`).

## Decided (owner, 2026-10-23)

Order: stage 1 — items 7, 8, 6, 9; stage 2 — items 2, 3, 4; stage 3 — items
10, 5, 1 (each with its ADR).

| Item | Decision |
|---|---|
| 1 | A downstream accepts `write` from above on `down`/`dataflows` always; `config` on `sys` only when that downstream allows it explicitly. |
| 2 | Nodes and site sections lowercase; actions keep readable display names (`Add Device`). |
| 3 | Superseded 2026-10-23 (owner): `sys/upstream` stays (Add Upstream Connection → `sys/upstream/<name>` with its parameters); `sys/downstream` goes; the root sections `upstream` (where this broker connects) and `downstream` (everything that connects to it: links and downstream brokers) show the live connections, under their full names. Downstream brokers come in through link install and quarantine only; no actions on `downstream`. |
| 4 | Rename the key: `flows` → `dataflows` (spec change, before 1.0). |
| 3, 4 (2026-10-23) | Keys `down` → `downstream`, `up` → `upstream` and `flows` → `dataflows` in one spec 0.2.0 with one migration of stored paths; done before the item 3 admission work. |
| 3 (2026-10-23, revised) | As in DSA: the downstream broker adds its upstream itself and asks the upstream's CA for a `broker:<d>` certificate on a separate enrollment port (`peers.enroll`); a token or `allow_all_links` admits at once, else quarantine → Authorize `{via}`; no install step, no `sys/links` entry. |
| 5 | The section is `storage`. |
| 8 | Deauthorize is a list (no text box). Revised 2026-10-23: as in DSA it lists every runtime connection downstream, downstream brokers included. |
| 9 | Spec 02: `unit` (key 2) joins the `view=list` summary. |
| 10 | Broker-held meta overlays (option 1); `attr.history` is an array of keys; existing watches get it automatically. |

Already fixed on the day: the Metrics panel showed
`WyrmException(disconnected): wy/central/down/~meta is not connected` when
`downstream` was selected (commit `bfa3c88`: no `~meta` for a site root or
its `down`).

## 1. Actions on downstream brokers and their links

**Asked:** run actions (and `set`) on downstream brokers and on their links
from the upstream, not only read them.

**Today:** ADR 0007 keeps an upstream read-only: the downstream ACL drops
every `~set`/`~act` query from `broker:<upstream>`, and the gateway refuses
non-read ops on `read_sites`. `sys` actions are closed too (2026-10-22).

**Proposal:** an ADR that reverses "no write across sites" with the same
two layers as on one site:
- ACL: the downstream lets its upstream send `~set`/`~act` queries under
  `wy/<d>/{down,sys,dataflows}/**` (and the sites it relays).
- `ptok`: the downstream trusts the upstream gateway's key (and admin keys)
  as `LimitedKey`s scoped to `wy/<d>/**`, capped by a level the downstream
  chooses (`write` for devices; `config` for `sys` only if allowed), so the
  user's grants on the upstream decide, and the downstream can still refuse.
- Gateway: `read_sites` become `sites` with a per-site level.

**Decide:** which levels a downstream accepts from above (write only, or
config on `sys` too: install links, purge, peers); whether the trust is per
peer in `wyrmd.json5` / `sys/upstream`.

**Done (2026-10-24, ADR 0018, spec 01 0.2.3):** as DSA's per-upstream
`Group`, fixed to the decided levels. Every upstream gets `write` on
`downstream`, `dataflows` and `storage` (storage added: DSA's group covers
`/data`); `sys` at `config` only with `allow_config` on that upstream
(`peers.upstream[].allow_config`, `sys/upstream/<u>/allow_config`), at every
hop of a chain. The upstream publishes the keys that sign requests
(`sys/signing_keys`: its admin and gateway keys and those above it); the
downstream follows them over the peer link and trusts them as capped,
scoped keys. The gateway mints tokens for the downstream site with the
user's grants rewritten to it and the subject `user:<name>@<site>`.

## 2. One form for all node names, lowercase

**Asked:** go through every node of the broker and give the names one form,
lowercase.

**Today:** keys are lowercase, but many nodes carry DSA-style display names
in title case (`WYRM Version`, `Allow All Links`, `Log Level`,
`Rows Written`, `Add Watch Group`), and the explorer shows site sections as
`downstream`/`upstream` while the keys are `down`/`up`.

**Proposal:** an audit of `wyrm-admin` (sys values, peers, links, history,
packages), `wyrm-flow`, the peer reference nodes and the driver framework:
drop display names on nodes (the key is the name), keep display names on
actions and parameters only if the owner wants them (decide), and make the
explorer's section labels the keys or one lowercase set. A test that walks
`sys` and fails on an uppercase node name.

**Decide:** actions and parameters too (`Add Watch Group` → `add watch
group`?), or nodes only.

**Done (2026-10-23):** nodes of the broker carry no display names: `sys`
values and settings, `sys/history` (values, settings, a group's
`logging_type`/`interval`/`buffer_flush_time`, a watch's `enabled`/
`start_date`/`end_date`), a link's `log_level`, a peer's `url`/`enabled`.
Kept: actions and parameters, a link's name given at Authorize, a watch's
point key, a flow's description. e2e `sys_values_and_admission_options`
walks `sys` and fails on a display name or an uppercase key. The section
labels follow item 3 (keys `downstream`/`upstream`).

## 3. No `downstream` node in `sys`

**Asked:** `sys/downstream` should not be in `sys`.

**Today:** the admin declares `sys/downstream` (Add Downstream Broker, the
list of downstream peers) when `peers.listen` is set; `sys/upstream` holds
the upstream peers.

**Proposal:** move downstream peer management to the site section
`wy/<site>/down` itself (as a DSA broker's `/downstream` carries its own
actions): the admin answers `wy/<site>/down/~meta` and
`wy/<site>/down/~act/add_broker` with one extra queryable on exactly those
keys (the links root is listed by liveliness today), and the per-peer
remove/edit actions move to the `down/<d>` reference nodes.

**Decide:** the same for `sys/upstream` (move to `wy/<site>/up`)?

**Owner, 2026-10-23 (replaces the proposal above):** `sys/upstream` stays as
it is (as DSA's `/sys/upstream`); `sys/downstream` goes. The site root has
`upstream` and `downstream` (full names, not `up`/`down`) with the live
connections. A downstream broker is not added by an action: it comes in as
links do, through install and quarantine.

**Done (2026-10-23, ADR 0015, revised the same day):** `sys/downstream` is
gone; `sys/upstream` stays. The first version (Install Link ▸ Downstream
Broker, brokers in `sys/links`) was not how DSA works (owner); now, as in
DSA, the downstream broker adds its upstream itself (`sys/upstream` ▸ Add
Upstream Connection {url, ca, token}), makes its own key and asks for a
certificate on the upstream's `peers.enroll` port (owner decision: a
separate port); the upstream signs at once for a `sys/tokens` token or with
`allow_all_links` (owner decision: as DSA), else the broker waits in
`sys/quarantine/<d>` with its key's SHA-256 until Authorize `{via}`.
Deauthorize lists downstream brokers too (as DSA's). The QUIC listeners
trust the site's own CA alone, which closes ADR 0007's accepted peer-CA
risk. Found on the way: after a router rebuild the QUIC listener could not
bind (the old runtime drains its UDP socket), so downstream brokers never
came back; a broker start now waits for the port.

## 4. Rename `flows` to `dataflows`

**Asked:** the section `flows` becomes `dataflows`.

**Today:** the key `wy/<site>/flows/<id>` is normative (spec 01, spec 06),
used by the flow engine, the ACL, the gateway, `wyr flow`, the MCP server,
the skills and the Dart packages.

**Proposal:** a spec change (0.2.0, breaking) `flows` → `dataflows` with the
full procedure (gen.py, fixtures, both SDKs, CHANGELOG), one migration of
stored flow definitions (`data_dir/flows` keeps its name or moves), and a
pass over docs and skills. A label-only change in the explorer is the cheap
alternative.

**Decide:** the key (spec) or only the label.

**Done (2026-10-23), with the key part of item 3:** spec 0.2.0 names the
site sections in full: `wy/<site>/downstream`, `upstream`, `dataflows`
(before: `down`, `up`, `flows`). Fixture `ptok_claims_v1`; both SDKs, the
ACL, the gateway roles, the flow engine (link id `dataflows`), the
historian, `wyr`, MCP, the agent, the skills and the explorer (sections
shown by their keys). Stored keys move by themselves: the registry (link
grants, package requests, history watches; SCHEMA 14) and the gateway's
users (role grants; SCHEMA 4) replay old WAL records under the new names
(`keyspace::renamed`). Not moved: deployed flows (their proofs are signed
for the old keys: deploy them again) and the agent's stored tasks. The
flow store keeps `data_dir/flows`, and `wyr dev` keeps its `flows/` folder
of definition files (directories, not keys).

## 5. A broker storage node

**Asked:** a storage node where people create nodes of any structure and
set their values: the broker's own store, for preprocessing.

**Proposal:** a section `wy/<site>/storage` (name to confirm) served by the
admin, as a DSA broker's `/data`:
- actions `add_folder`, `add_value {name, type, writable, unit, initial}`,
  `remove`, `rename`, `export`/`import` (a subtree as JSON);
- values are settable (`~set`, level `write`), published as `~val`, and
  persist across restarts (a WAL store beside the registry; principle 3
  gets a second documented exception, as the historian);
- flows read and write them (`subscribe`/`set` sinks), so a dataflow can
  keep intermediate results there; the historian can watch them.

**Decide:** the name (`storage`, `data`); limits (nodes, value size); who may
create nodes (`config`) and who may set values (`write`).

**Done (2026-10-24, ADR 0017):** as a DSA broker's `/data`, not the proposal
above: crate `wyrm-storage`, a link inside `wyrmd` rooted at
`wy/<site>/storage` (spec 01 0.2.2). Root `add_node`, `add_value {name, type,
editor}`, `publish {path, value}`, `export`, `import {data}`; folders also
`delete {recursive}`, `rename`, `duplicate`; values `~set`. Every action needs
`write` (as DSA). One redb file, values flushed once a second; limits 10 000
nodes, 16 levels, 32 KiB per value, 64 MiB in all. Flows may `set`/`invoke` into it, the
historian may watch it (`attr.history` too), upstream sites read it, the
explorer shows it as a site section. The link id `storage` is reserved for
new links.

**Follow-up:** the explorer sends text for every value that is not a number:
a storage value of type `map`, `array` or `binary` can be created but not
set from the UI, and `publish` from the UI always stores text.

## 6. `wy/edge/sys/upstream` from central: "no reply"

**Seen:** expanding `edge ▸ sys ▸ upstream` in the explorer connected to
central showed `WyrmException(timeout): no reply`.

**Found:** reproduced once with the gateway op `list` on
`wy/edge/sys/upstream/central` from central (`no reply`); repeated
`children`, `list` and `meta` on the same keys answer in milliseconds. So
the first query of some keys across the peer link can time out.

**Proposal:** reproduce in an e2e (fresh chain, first `list` of a deep `sys`
node from the upstream, several keys); check whether the first query races
the propagation of the downstream's queryable declaration over QUIC (the
ACL's `declare_queryable` egress), and whether the client should retry
once on a timeout when the owner's liveliness token is present.

**Done (2026-10-23):** not reproduced — e2e `first_queries_across_peers_answer`
(fresh pair, first `children`/`list` of eleven edge keys from central) and
four rounds of sixteen parallel `list`s through the demo's central gateway
all answered within 10 ms. A query a responder drops ends at once in Zenoh
(no reply), so the loss was one dropped query, not a slow one. The client
now asks a `~meta` read twice, each try with half the timeout
(`a_lost_meta_query_is_asked_again`): one lost query costs at most half a
timeout, a node nobody serves fails within one. Writes and actions are not
repeated.

**Found (2026-11-14):** the e2e failed in CI the same way (`list
wy/edge/sys/links: timeout: no reply` after its `children` answered). Zenoh
1.10 opens a QUIC link with one stream per priority (`multistream=auto`), and
the order between streams is lost. A `list` declares a subscriber on a new
prefix (its key expression goes on the `Control` stream), then queries that
prefix (`DataHigh`): the query can reach the downstream broker first, which
cannot resolve the key and drops it (its ACL interceptor). The two-try read
cannot help: both tries come before the declaration. Peer QUIC endpoints now
use one stream (`?multistream=0`, `wyrmd::single_stream`): a subscriber on a
fresh prefix and a query at once lost 37 and 168 of 200 queries with `auto`,
none with one stream.

**Found (2026-11-15):** after #94 the e2e failed in CI in four of five runs in
a new way: every query to edge, and then every `list`, ended at once (1–7 ms)
with no reply, while edge's liveliness said it was there. The test waited for
edge's token to come back after its rebuild for central's signing keys, and
then for `downstream/edge/connected`, which follows the same token. But a
token is no sign of a route. When a router connects, central's router routes
its liveliness tokens about one routing-tree computation before it routes
queries to it (Zenoh 1.10.1 computes the trees on a worker with a 100 ms
debounce, `TREES_COMPUTATION_DELAY_MS`). In that gap every query to edge ends
with no reply, the two tries of a `~meta` read too. In a Linux container (4
CPUs, six copies at once) a probe right at the token found the gap, 50–100 ms
long, in 13 of 66 runs, and in none of 12 with the debounce set to 1000 ms
(the computations then merge); the test failed 7 of 78 there, 0 of 48 with
the change below (5 of them waited for the gap). A watch of 20 s after the gap saw no later loss, so it is not a second rebuild. macOS
did not show it in 48 runs. The test now starts once a query to edge (on a key
outside the measured ones) answers. Open then: the same gap reaches a live
list of `wy/<d>/downstream` from above (`wyrm-client` `on_child_liveliness`):
when a link's token comes back with its broker, the list reads that link's
`~meta` at once and can get the empty default. `connected` also turns true up
to that gap early.

**Done (2026-11-15):** decided (ADR 0029) and built:
- A read under a link (`wy/<site>/downstream/<link>/…`) that has no reply
  while the link's token is there is sent again after a pause of 25 ms,
  doubled up to 200 ms, until it has an answer, the token is gone
  (`disconnected`), or the timeout is spent (`read_through_gap`). The token
  proves that the responder exists, so a no-reply right after it is the gap.
  Other keys keep two tries: a key that no queryable serves fails at once.
- Zenoh's own `"Timeout"` error reply (a query that timed out) is now no
  reply (`timeout` or `disconnected`, spec 05), not `internal_error`.
- A list of the links root lists a link only with the meta the link
  answered. It reads every link on a task of its own, at once, each read
  bounded by `LIST_READ_WINDOW` (1.5 s; the gap is one tree computation
  with a 100 ms debounce), so a silent link never holds up the first
  `Refreshed` or another link. A link silent through its window is left out
  and read again (1 s, doubled up to 30 s) until it answers or its token
  goes; a link that refuses the read is listed with an empty meta
  (`docs/links.md`, "A link that has just appeared").
- `downstream/<d>/connected` and `upstream/<u>/connected` mean that queries
  reach the peer: the token is there and a probe of the peer's
  `sys/signing_keys` has an answer (`wyrm_admin::peers::follow`).
Tests: `crates/wyrm-client/tests/route_gap.rs` (a fake link that drops or
holds its first queries; the first four fail on the old code, the sibling
test waits 10 s for the snapshot on the first version of this fix),
`wyrm-client` `gap_tests` and the list's pending-read tests and `wyrm-admin`
`peers::tests` on paused time,
e2e `a_live_list_from_above_never_lists_an_empty_link`. Other places that
see a token before a route: the process link `hello` and the standby's polls
retry anyway; `follow_signers` asks a silent upstream again after 250 ms,
doubled up to its 10 s round (2026-12-22); the flow `liveliness`
source and `live_tokens` (`*_connected` counts) report tokens, not routes;
reads of a peer's own sections (`wy/<d>/sys`, `storage`, `dataflows`) have
no link token, so they keep two tries and can still fail once in the gap.

**Done (2026-12-31): a get of the token without an answer is not "gone".**
A read under a link that has no reply asks the router for the link's token
(`no_reply`, a liveliness get of 1 s). A get that timed out ends with Zenoh's
own `"Timeout"` reply, and the client read that as "no token":
`disconnected`. For a list of the links root that ended the link's reads
(`LinkMeta::Gone`, "a `Delete` follows"), but no `Delete` follows a token
that is there, so the link stayed out of the list until its token changed
(the link or its broker reconnects) or the list was opened again; a
snapshot left it out the same way. It takes a router that does not answer
for a second right in the gap (its tables locked by a burst of declarations,
§14, or the connection closing), so it is rare; it was found by reading, not
seen in service. Now the get has three answers: the token, the end without
it (`disconnected`, as before, also when the client's own router is gone:
that get ends at once), and no answer, which is `timeout`: the read is sent
again like any read in the gap, and the list reads the link again until it
answers or its token goes. With the token declared, 4 of 300 gets with a
zero timeout ended with `"Timeout"`. Tests: `route_gap.rs`
`a_token_ask_without_an_answer_*` (hook `testkit::tokens_unanswered`). The same
without the hook: a relay that holds the router's bytes
(`a_router_that_does_not_answer_is_not_a_link_that_is_gone`). A list under
a link that fell behind had the same end: `Disconnected`, then a wait for a
token that was there; it now reads again after 1 s
(`a_list_under_a_link_reads_again_after_a_token_ask_without_an_answer`).
The cost: a `meta` through a router that answers nothing ends with `timeout`
after the timeout plus 1 s (11 s by default), where it said `disconnected`
after half of it plus 1 s (6 s).

**Found (2026-12-21): a panic inside Zenoh while a router runtime closes.**
One run in three of e2e `flows_configure_brokers_below` printed a panic at
`zenoh-1.10.2/src/net/routing/dispatcher/resource.rs:491`
(`Option::unwrap()` on `None`), then `PoisonError`s. Looped on a loaded
machine (debug build, macOS, three or four copies at once): 3 of 60 runs of
that test and 1 of 20 runs of `chain_of_three_brokers` printed it. All four
runs passed. The 19 runs that failed (17 at `edge drops central's flow key`
or the `allow_flow_config` assert, 2 at `busy: the broker is restarting`)
print no Zenoh panic: they are load failures of the tests, a separate matter.

The backtrace, the same in all four (thread `net-<n>`, Zenoh frames only):

```
zenoh::net::routing::dispatcher::resource::Resource::context_mut      resource.rs:491
zenoh::net::routing::hat::router::Hat::res_hat_mut                    hat/router/mod.rs:156
zenoh::net::routing::hat::router::Hat::unregister_router_entities     hat/router/mod.rs:244
<hat::router::Hat as HatTrait>::unregister_face_entities
<dispatcher::face::Face as Primitives>::send_close
<primitives::demux::DeMux as TransportPeerEventHandler>::closed
<runtime::RuntimeSession as TransportPeerEventHandler>::closed
zenoh_transport::unicast::universal::transport::TransportUnicastUniversal::delete
zenoh_transport::...::TransportUnicastUniversal::del_link
zenoh_transport::...::link::TransportLinkUnicastUniversal::start_tx   (2 of 4: the link's tx task ended)
zenoh_transport::...::TransportUnicastUniversal::handle_close         (2 of 4: the peer sent Close)
```

The invariant: every resource the routing code works on has a context
(`Resource.ctx: Option<Box<ResourceContext>>`; `context()`, `context_mut()`
and `res_hat_mut()` unwrap it). `RuntimeState::close_inner`
(`net/runtime/mod.rs`) ends with `tables.data.root_res.close()` under the
tables write lock, and `Resource::close` takes the context of every
resource. The router hat keeps its own sets of the same `Arc<Resource>`s
(`router_subs`, `router_qabls`, `router_tokens`), and nothing clears them.
`close_inner` waits for `manager.close()`, but not for a transport that
deletes itself on a spawned task (its tx task ended, or the peer's Close
arrived). That task then calls `closed` → `send_close` →
`unregister_router_entities`, which walks `router_subs` and unwraps a
context that is gone. The panic holds the tables write lock, so the lock is
poisoned, and the runtime's `TreesComputationWorker` (not stopped by the
close either) panics on it next (`hat/router/mod.rs:87`).

The WYRM sequence: `Broker::stop` closes its session and then the runtime
at a rebuild (ADR 0006) while a peer link is up and the peer holds
subscribers, queryables or tokens. A signer or ACL change rebuilds
neighbour brokers at about the same time, so the peer closes its end of
the link while this broker closes its runtime. WYRM calls nothing on the
old runtime after `Runtime::close`; two runtimes in one process share no
tables. The order is inside `Runtime::close`, so WYRM cannot change it.

What it costs today. The panic is on a task of the runtime being thrown
away, after its tables were cleared. The poisoned lock belongs to that
runtime; the next runtime has new tables. The rebuild goes on (all four
runs passed, peers reconnected). `wyrmd` builds with `panic = unwind`, so
the process neither exits nor hangs; the panic text goes to stderr (the
journal), not to `sys/~act/get_log`. A build with `panic = "abort"` would
end the process here; WYRM must not set it while this is open.

Upstream (read 2026-12-21): 1.10.2 is the newest release. Issue
eclipse-zenoh/zenoh#2898 ("Router aborts while closing: `Option::unwrap()`
on `None` when routing runs after `close_inner` clears the tables", open
since 2026-10-29) is this defect with two more paths (`handle_oam`, the
trees worker); pull request #2899 ("stop routing before the runtime clears
its tables", open, not merged) closes a gate and waits for routing in
progress before the clear. A comment there names a second defect: a
transport accepted while `close_unicast` runs is never closed. #2624
(`match_.upgrade().unwrap()` under declare churn, `resource.rs:823`, open)
is another panic of the same file, on a live runtime. Nothing to report
from WYRM: #2898 covers it. A sketch for a comment there, if the owner
wants to add the path seen here: two routers A and B linked over one
transport, each with a subscriber, a queryable and a liveliness token of
the other; close both runtimes at the same moment, open both again,
repeat; the `closed` handler of the transport in A runs after A's
`close_inner`. A throwaway loop of one router closing between two live
ones (TCP, 60 rounds) did not show it: the other end must close too.

**Open:** take the Zenoh release that carries #2899 (or the resources
rework named there) and loop the two e2e tests again. Until then the panic
text in a rebuild's stderr is known noise.

**Found (2026-12-22): three more costs of a rebuild, each worked around in
`wyrmd`.** Looped e2e `e2e_peers` on a loaded machine (six copies of the
binary at once, load average about 100).
- A transport left in a closed runtime (the second defect named in #2898).
  A count of the transports after `Runtime::close` showed one that stayed
  8 s and more. It holds its QUIC endpoint: the next start waited the whole
  `QUIC_PORT_WAIT` (30 s, the broker absent), then failed on the port in
  use (Zenoh tries a listener once), and the downstream broker kept its connection to the dead
  runtime and did not dial again. `Broker::stop` now counts the transports
  after the close and closes the runtime again while one is left
  (`close_left_transports`). A port still in use after the wait no longer
  ends the broker: it serves without `peers.listen` or `peers.enroll` and
  is rebuilt once the port is free (`port_freed`: checks after 1 s, doubled
  up to 60 s; a pair with a standby still ends on `peers.listen`).
- A router that takes the place of one that left. Zenoh sends a router's
  declarations to the *new* children of its routing trees, compared by node
  index (`protocol/network.rs`, `compute_trees`), and the graph gives a free
  index to the next node. A broker whose old runtime left and whose new one
  joined between two tree computations of its peer is not new there: it
  gets none of the peer's queryables and tokens (its queries to the peer
  find nothing, at once; the peer still reads it). Seen as a broker that
  never read its upstream's signing keys: 4 of 79 runs, none of 72 with a
  pause of 300 ms between the two runtimes (`REJOIN_GAP`). Shown without
  WYRM: three TCP routers, the third joining 20 ms before the second is
  replaced; the new one never got the first one's queryable in 10 of 12
  rounds with no pause, 6 of 12 with 50 ms, 0 of 12 with 150 and 300 ms, and
  0 of 12 without the third. Reported upstream: eclipse-zenoh/zenoh#2874
  (open), where routers that reconnect fast with the same id starve too.
  The pause keeps a broker clear of itself only: another broker that leaves
  at the same moment, or a link that flaps, starves it all the same. So
  `wyrmd::rejoin` closes the one link of a peer that is connected and has no
  token here for 5 s (ADR 0007). A forced flap (the third router joins, the
  link is closed as it does) starved the broker in 20 of 20
  rounds and stayed so; with the watch 20 of 20 were healed (test
  `a_link_that_flaps_while_another_router_joins_is_reconnected`).
  Likely the CI failure of `flows_configure_brokers_below` ("plant learns
  central's flow key through edge", 60 s): seen once in 63 runs of the code
  before `rejoin` on a loaded machine. `edge` was reachable from central but
  never took central's new key, no port wait was in the way, and `side` had
  left central just before `edge` joined it. Not traced inside Zenoh, and
  `rejoin` was not run under that load.
  Remove `rejoin` and `REJOIN_GAP` with the Zenoh release that fixes #2874.
- A value put before its storage subscribed. The storage manager starts
  each storage on a task of its own; the admin attached at once and a value
  that never changes again was in no storage (one run of 72:
  `sys/upstream/<u>/allow_flow_config/~val` "not present"). `Broker::start`
  now waits until every `~val` storage has its subscriber (`storages_ready`).

**Done (2026-12-22): a panic on the live runtime.** None was seen on a running
router in service, but #2624 shows one can exist. It poisons the live tables
lock: every later routing call panics on `write().unwrap()`, while the serve
loop of `Daemon::serve` waits on its `select!` and the process stays up, so
systemd restarts nothing. `wyrmd::selfcheck` reads `wy/<site>/sys/version`
through the in-process session every 10 s, on a thread of its own (tasks
blocked on that lock can hold every worker, and then no timer of the runtime
fires); three rounds of 5 s without an answer end the process with exit code
70 (`docs/operations.md` "The self-check"). A panic hook that ends the process
on any Zenoh panic is not the answer: it would end a healthy broker on the
harmless panic above.

**A query sent while a connection closes can wait out its timeout (2026-12-30,
Zenoh 1.10.2).** When a connection closes, Zenoh first ends the queries that
wait on it and removes its routes a moment later. A query that is routed to
the closing connection between those two steps is never ended, so its caller
gets no `disconnected` and waits for its own timeout. It happens when the
broker rebuilds its router (an install, a grant: ADR 0006) and a `~set` or
`~act` arrives in that moment. The timeout of the request bounds it; nothing
is lost that the caller is not told about. Found through a test of `wyrmd`
(`a_link_goes_from_process_to_component_and_back`), reproduced with a pause
of 200 ms inside the close; the test now waits for the new router. Not
reported upstream yet. A client that must not wait sets a short timeout and
asks again.

## 7. Config values cannot be changed in Metrics

**Seen:** `Log Level : info` and `Allow All Links : false` cannot be edited.

**Found:** the Metrics panel edits a value only when `writable` is `write`
(`NodeMeta.isWritable`); `sys/log_level`, `sys/allow_all_links`,
`sys/enable_quarantine`, `sys/history/auto_purge`,
`sys/history/disk_space_remaining`, `sys/history/retention_days`, a
watch's `enabled` and a link's `log_level` are `config`. Enum values
(`log_level`) also need a choice list, not a text box.

**Proposal:** edit `write` and `config` values (the responder checks the
level), with a toggle for `bool`, a drop-down for `enum`, a number box for
`number`; show the error message under the row when the broker refuses.

## 8. Deauthorize: a list, not a text box

**Seen:** `sys/quarantine ▸ Deauthorize` shows a text box with
`no external links`.

**Found:** the `link` parameter is an enum of the runtime external links;
with none, the explorer falls back to a text box with the placeholder.

**Proposal:** always a drop-down of what is connected downstream that can
be deauthorized (runtime external links; downstream brokers, if the owner
wants them here too), disabled with "nobody connected" when empty; the
same for every enum parameter with no values.

**Decide:** downstream brokers in the list (Deauthorize = remove the peer
and quarantine its CN)?

## 9. The unit beside the value (explorer only)

**Asked:** when a node has a unit (`@unit`, the DSA name; key 2 `unit` in
spec 02, shown as `$unit` today), the explorer writes it after the value:
`21.5 °C`. Display only; the value itself stays a number.

**Today:** `formatValue` already appends a text unit to numbers, but the
Metrics rows take their meta from `~meta?view=list`, whose summaries carry
no unit (spec 02: keys 0, 1, 4, 10, 11, 12, 13), so no unit shows. A unit
can also be an interned code (`tables.json`) or come from the node's
profile (`is`), and some drivers may put it in `attr.unit`.

**Proposal:**
- Spec 02: add key 2 (`unit`) to the `view=list` summary (one more field
  per row; fixture `meta_view_list` changes; both SDKs), so every list
  shows units without one `~meta` per row.
- Explorer: the unit from, in order, the node's `unit`, its profile's
  `unit`, `attr.unit`; codes resolved through the units table; shown after
  numbers (also in the tree and the history table and chart axis), never
  after enum labels, bools or text.

**Decide:** spec change (unit in `view=list`) or the explorer loads the
full `~meta` of the rows it shows.

**Done (2026-10-23):** spec 02 0.1.11 — `view=list` summaries carry `unit`
(and `writable`, which the SDK already sent); fixture `meta_view_list`; the
SDK summary adds it. The explorer writes the node's unit, else `attr.unit`,
after numbers in Metrics, the tree and the history window (rows and chart
labels). Units come as text: spec 01 names no unit code table yet, and a
profile's unit is not in the list (own fields only).

## 10. `@history`: where a point's history lives, and an icon for it

**Asked:** history can be kept by the broker's historian or by a link
(a requester that records, as `examples/links/requester`). To tie a point
to its history, its meta carries `@history`: the path of the store that
records it. When a node has `@history`, the explorer marks it as recorded
with an icon, and the icon opens the history view of that store.

**Contract (proposal):** `attr.history` = a node key, or an array of keys,
each answering `get <key>/~val?history=…` (spec 01/03) for this point:
- the broker's historian: the watch node `wy/<site>/sys/history/<group>/w<N>`
  (it answers `~val?history=` for its point, as the point key does today);
- a link that records: a node of its own tree that answers the same query
  (one protocol for every store; the explorer needs no store-specific code).

**Who writes `@history`:** the owner of a node's `~meta` is its link; the
historian lives in the broker. Options:
1. **Broker-held meta overlays** (the ADR 0003 TODO for `~set?field=`):
   `~set?field=attr.<name>` stores an overlay in the admin's registry; the
   admin hands each link its overlays (embedded: at start; process: in
   `hello`; changes: a `sys/overlays/<link>` key the SDK follows), and the
   SDK merges them into `~meta` replies and publications. Adding a watch
   sets `attr.history`; removing it clears it. Survives link restarts and
   re-declarations. General: also for `cfg` overrides by people.
2. **A history index next to the tree:** the historian serves
   `<point>/~hist` (a new suffix, spec 01) or a fan-in index; the explorer
   asks it for the points it shows. No change to links, but not "in the
   meta".
3. **Links set it themselves** (a recorder declares `attr.history` on the
   points it records via a requester grant with `config`): cannot cover
   the broker's historian.

Option 1 matches "we write the path into the meta"; it needs an ADR
(overlays are control-plane state the broker owns; links merge, never
own them) and a spec 02 note on `attr.history`.

**Explorer:** a small history icon after the name of a recorded node (tree
and Metrics rows); click → the history window (as View History) on the
`@history` key(s), with a store picker when there are several.

**Decide:** option 1 (overlays) or 2 (index); a single key or an array;
whether watches added before the change get `@history` by a one-time
pass.

**Done (2026-10-23, ADR 0016):** as a DSA broker keeps override attributes
(`@@getHistory`), the admin publishes the attributes it holds for each
link's nodes at `sys/overlays/<link>` and the link's SDK lays them over its
`~meta` (a layer of its own, kept across re-declares; `rev` moves). Today
the only source is the historian: `attr.history` = the watch keys that
record a point, derived from the watches (existing ones included, nothing
new stored). Spec 02 0.2.1: `view=list` key 16 `has_history`. Explorer: a
history mark after a recorded point's name (tree and Metrics); a click
opens its history, with the store shown (a choice when several); a site's
historian is read at the point itself. Not covered: points of downstream
sites (another broker's links).

## 11. Portable links: review items left for later (ADR 0023, 2026-10-29)

Found by the reviews of the portable-links plan; none breaks a scenario
that was tested, all are hardening.

- Runtime: an app's `log` has no rate limit; `set_timer(0)` has no floor
  and there is no per-link event or publish budget; the store fsyncs every
  put (up to 1 000 per event) instead of once per event; `store_after` is
  quadratic over the event's pending puts; a native app that runs past
  `call_ms` is not stopped (only WASM is).
- Lifecycle: `hot_start` is audited `ok` before the new code started; the
  upgrade branch that goes on past a failed link has no test; swaps of
  driver `app` links with `component: <pkg>` are not audited; an upgrade
  keeps each link's params, so changed manifest capabilities do not reach
  existing links (only the audit shows them).
- Install and pack: a world change on upgrade (driver ↔ app) is not
  refused; `wyr link pack --component` always writes `world` (older
  brokers refuse it); `--version`/`--description` are ignored for crate
  packs; the scaffold's wasm32 build runs only in an `#[ignore]` test.
- Tests and benches: the bench's panic hook hides every panic; no
  "commands per second" number (ADR Tests); the e2e WASM mode skips
  silently without the wasm32 target; SDK `set` has no deadline for its
  wait in the SDK command queue (before the portable work, too).

## 12. Known gaps (2026-10-31)

Work that is known and not done. The decisions around it are in ADR 0029.

- Evidence: `wyr bench` on the reference board (4-core ARM64, 2 GB, LAN;
  a first run on a Raspberry Pi 4 on 2026-12-02, §14 "Reference board run");
  each protocol link against a real device or a third-party simulator
  (`diagslave` for Modbus); the pentest checklist T1–T12 of
  `docs/security/threats.md`.
- Platform: a TPM-backed `SecretStore`; the cloud profile (ClickHouse, Postgres; OIDC and LDAP
  sign-in: ADR 0060, the gateway verified with Keycloak and OpenLDAP on 2026-12-06;
  open: Studio integration and verification with Entra ID / Active Directory);
  the flow node `llm`; history watches on a whole
  subtree; an MCP `history` tool.
- Framework hooks that links asked for: per-point quality, a
  `poll_period` that sees connection and device params, the sample time
  from the driver, `~meta` from device data, a driver-owned connection
  leaf.
- Portable apps: flows that define DQL queries (they have no `auth`).
- Audit: an acknowledged path so that records put during a reconnect are
  sent again (ADR 0029, decision 7).
- Process link isolation (ADR 0085, ADM-1), open steps: measure on boards
  (step 5), seccomp for what Landlock leaves (step 6), namespaces for
  kernels without Landlock (step 7); set `min_broker` of the packages with
  `host` with the next release of the broker.
- Security review of 2026-10-31 (ADR 0031): an MCP service identity as a limited
  key instead of an admin key (AI-2); the Low items listed in ADR 0031 as
  "next"; signed repository indexes.

## 13. Broker fault tolerance (ADR 0036, 2026-11-05)

Owner choice: options 1 + 2 + 3 of the assessment in ADR 0036; options 4
(a mesh of two routers for direct readers) and 5 (a Raft cluster) refused
before 1.0. Estimates in person-days, tests included.

- Option 1, supervised restart: done 2026-11-05 (`docs/operations.md`,
  SIGTERM handled, back-off cap 5 s, e2e `broker_restart_rto`). Figures
  from `cargo test --release -p wyrmd --test e2e_standby broker_restart_rto --
  --nocapture`, one embedded and one process mock link, restart at once:

  | Host | start → ready | kill → ready | `wyrmd` without links, RSS |
  |---|---|---|---|
  | reference board (4-core ARM64, 2 GB) | not measured yet | | |
  | Raspberry Pi 4 Model B (Cortex-A72 4 × 1.5 GHz, 4 GB, SD), release, 2026-12-02 | 0.20–0.36 s (port listens; no links) | not measured | 49.7 MiB glibc, 32.8 MiB musl (§14, "Reference board run") |
  | x86_64 cloud container, debug build, 2026-11-05 | 1.6 s | 1.6 s | 97 MiB |
- Option 2, endpoint lists: done 2026-11-05 (`WYRM_ENDPOINT` list with
  `WYRM_BROKER_WAIT_S`, `wyr --connect` and FFI lists, Dart
  `WyrmGateway.loginAny`, e2e `link_process_walks_its_endpoints`). Left:
  the supervisor passes only the broker's own endpoint to the links it
  starts (stage A of option 3 adds the standby's); the Flutter explorer's
  login form takes one URL.
- Option 3, warm standby, stage A: done 2026-11-05 (`standby` section,
  `wyrmd keys export|import`, `sys/replication/**`, `wyrm_state::replicate`,
  `wyrmd::standby`, e2e `standby_follows_the_wal` and
  `standby_takes_over_and_the_old_active_demotes`). Left from stage A:
  a test of two active brokers stepping down; the leader reads its whole
  segment files on every poll (an offset index would spare that on a long
  WAL); the Flutter explorer does not show the standby.
- Stage B: done 2026-11-05 as file replication (`sys/replication/files`,
  `file/<offset>/<len>/<name>` in parts of 1 MiB, deletions) plus the
  storage change journal (`wyrm_storage::Store::changes_since`,
  `storage/<epoch>/<since>/<max>`); e2e `standby_follows_stores`. Left:
  files over 64 MiB are skipped; the file list is walked with `stat` every
  5 s (fine up to a few thousand files, an index would be better beyond);
  a package or store file written without a rename could be copied torn
  (every writer in the tree renames today).
- Stage C: done 2026-11-06 (`sys/replication/history/<after>/<max>` from
  the historian's journal, the cursor kept under the sink name
  `standby-<store id>`; e2e `standby_follows_history`). Left: the
  standby's own purge follows the registry's retention only after a
  promotion (it stores what the active sends while it follows).
- Review 2026-11-06, fixed 2026-11-07: a split no longer makes both
  brokers active when one side is cut off from the plant (required
  `standby.witness`, the cut-off active steps down); an ACL rebuild holds
  the standby; no failback (documented as such). The three items left
  open by that review are done 2026-11-08: history-sync cursors are
  carried to the standby in its own journal numbers (a sink sends again at
  most one page after a failover); the losing side of a healed split moves
  aside its WAL records, files and storage tree and reports each set to
  the active (audit `standby_forked`, `sys/standby_forks`); lease arbiters
  (`standby.arbiter`, `wyrmd arbiter issue|serve`) keep a split where both
  hosts reach a witness to one active (`sys/arbiter_lease_s`). Left: the
  standby's history marks are in memory, so after a restart
  of the standby a sink further behind than its first new page keeps its
  older cursor; a sink created on the other host during a split may miss
  the former active's own rows that never reached the other host; the
  arbiter is not in the Docker compose files.
- Review 2026-12-16 (owner, against Pacemaker/qdevice, Windows witnesses,
  OPC UA Part 4, Ignition, WinCC OA): an arbiter is required
  (`standby.unsafe_without_arbiter: true` to run without one); terms
  (`data_dir/standby/term`, `sys/broker_term`, `term` in the registry
  page and in `hello`): the lower term steps down when both are active
  (`outranked`, was the primary rule), a process link passes over a lower
  term; measurement `standby_cost_and_takeover` (ignored, by hand):

  | Host | active alone | active + standby | standby | peer link | SIGKILL → served |
  |---|---|---|---|---|---|
  | x86_64 cloud container, 4 cores, debug build, takeover_s 10, mock 8 × 20 Hz, 2026-12-16 | 3.4 % CPU, 116 MiB | 4.5 %, 118 MiB | 0.8 %, 90 MiB | 481 B/s up, 770 B/s down | 34.7 s (3 × 10 s wait of a host that is not primary + 4.7 s) |
  | Raspberry Pi 4, release | not measured | | | | |

  Left: the terms are not handed out by the arbiter (a promotion that
  missed the active's last page may repeat a term; the lease still keeps
  one active), gateway clients and peers do not check the term, no
  health value for clients (OPC UA `ServiceLevel`), no switchover action,
  no synchronous commit of the control plane, the figures on the board.
- Option 4 (10–15 on top of 3) stays here until reader scaling is asked for.

## 14. Performance baseline (slice P0, 2026-11-19)

The measurements of the performance work. Every later optimization runs
them before and after and puts both figures here. They are benches or
ignored tests: CI does not run them.

How to run (release builds; the first build takes long):

```sh
tool/perf.sh                 # all groups; the table goes to target/perf/table.txt
tool/perf.sh sdk flow broker # one or more groups
tool/perf.sh --existing      # also the older benches (their own output)
```

`perf_d_historian` ended by its watchdog after about 6 min before the fix of
the stall below; it now takes about 30 s.

Every figure prints one line `PERF name=… n=… p50_us=… p95_us=… p99_us=…
per_s=… cpu_pct=… rss_mib=… allocs_op=… bytes_op=… <extra>` (`-` where a
column does not apply). The kit is the dev-only crate `wyrm-bench`: a
counting allocator (calls, frees, bytes; a bench or test installs it as its
`#[global_allocator]`), nearest-rank percentiles, process CPU time and
resident memory. CPU is the whole process (broker, links, the measuring
client) in % of one core. No OS counts `fsync` calls: the audit figure gives
the journal's own count of batches (`batches=`, one `sync_data` of the WAL
each; with `state_anchor_dir` a batch adds the anchor's `sync_all` and its
directory's, twice for a batch of two or more records; the perf tests set no
anchor directory, so the first figure's "3 per record" was 1 per record); on
Linux `/proc/self/io` adds write calls and bytes; on macOS nothing more is
measured.

| Group | Measurement | Audit item | What it covers |
|---|---|---|---|
| sdk | `cargo bench -p wyrm-link-sdk --bench verify` | 3 | one `ptok` check with 1 admin + 1/4/10/30 limited keys: signed by the admin key, by the first and by the last limited key, by a key nobody trusts (refused), a new `sub` in every token, the limited keys in turn with their own `sub` and with a new `sub` each time |
| sdk | `cargo bench -p wyrm-link-sdk --bench tree` | 4, 5, 17 | declare 1k/10k/30k points (time, `~meta` puts and bytes, the parent's apart, bytes kept, peak RSS; pure `NodeTree` with one parent put per child, and through `LinkCtx` over Zenoh; `TREE_DECLARE_ONLY=<n>` runs one size in a process of its own); a wildcard `get` that hits one node of 10k; `view=list` of 1000 children with and without a profile name |
| sdk | `cargo bench -p wyrm-link-sdk --bench driver` | — | the driver framework alone (a driver that answers at once): 10 × 1000 and 100 × 100 points at 100 ms, 1 × 1000 at 10 ms (samples a subscriber counts, CPU and allocations per sample), and `~set` of one point with its read-back (latency, allocations) |
| flow | `cargo test --release -p wyrm-flow --test throughput -- --ignored --nocapture` | 7–10 | `subscribe → (scale, add) × n → publish`, a paced rate ladder on one key and on 1000 keys, default and deep inbox; allocations per hop (9 hops minus 3); 10 000-row tables through `table_sort` ×1/×3 and `table_filter` + `table_aggregate` |
| flow | `cargo test --release -p wyrm-flow --test copies -- --ignored --nocapture` | flow copies | the runtime started directly, no session and no `publish`: samples pushed into the first node's inbox, the end read from the flow's counters; a chain of 10 pure blocks, one output with 16 edges, one `expression` (rhai), a 1000-row table of 3 columns through 3 `table_sort`, through 3 `hub`s and through one `table_sort` with 4 edges into `hub`s; median of 7 rounds: samples/s, CPU per sample, allocations and bytes per sample, and for a table the copies (allocations over one `Value::clone`) |
| flow | `cargo test --release -p wyrm-flow --test script_calls -- --ignored --nocapture --test-threads=1` | flow rhai calls | one call of a script block alone (a node built by `nodes::build`, its `input` called on the test's thread; no runtime, no inbox, no edge): `expression` with one input, with three and with `state`, `filter`, a 10 000-row table of three cells through `table_filter`, `table_map_columns` and, for scale, `table_sort`; test `stages`: where the allocations of one call are, on rhai itself; median round: time, allocations and bytes per call, and per row for a table |
| broker | `cargo test --release -p wyrmd --test perf -- --ignored --nocapture --exact <test>` | 1, 2, 12, 13, gateway | an in-process broker with the embedded mock: (a) base rate, (b) a client that subscribes `wy/<site>/downstream/**` in a loop and one `wy/**`, (c) the mock at `trace`, (d) the historian on 10 000 points, (e) 1000 invokes one after another, then 2000 from 50 subjects at once: latency, audit records/s, batches, and how late a 1 ms timer of the broker's runtime fires, (f) 10 gateway WebSocket clients × 1000 points × 10 Hz, (g) a steady pattern consumer of 1000 points × 50 Hz, raw and through the client |
| broker | `cargo test --release -p wyrm-gateway --test frame_path -- --ignored --nocapture` | gateway | the value path of one `subscribe` with no socket and no session: the client's value stream fed by hand with the gateway's read filter in its callback, the pump, the connection's queue, the writer task and a sink that counts frames and flushes; a value event to its frame, one rights check, the stream alone, the whole path on one thread, and 10 connections × 1000 points × 10 Hz on two workers beside the producer's own cost |
| broker | `cargo test --release -p wyrm-client --test fan_in -- --ignored --nocapture` | pattern consumer | the client's value stream with no session: handler + read on one thread, and 1000 samples every 20 ms read by a task |
| broker | `cargo test --release -p wyrm-client --test stored_read -- --ignored --nocapture` | 2 | the stored read of a pattern `subscribe` with no session: the handler of the read called once per reply, as Zenoh calls it when the read is final; the wake-ups of the reader for one read of 1000 replies, a new stream with its read on one thread (time and allocations per reply), and 300 reads one after another taken by a tokio task (time per read, CPU per read) |

Test hooks: `wyrm-admin`'s `testkit` feature (dev only) gives the perf tests
`Control::audit_lsn`, `Control::audit_batches` and `Control::historian`. Slice
P0 changed no product code.

First figures. Machine: Apple M4 Max (14 cores, 36 GB), macOS, release
build, commit `9b95c288`/`c938a6b4` (the measurements only), 2026-11-19. The
machine ran other agents' builds at the same time (load average 7–27): the
figures are **M4 Max, loaded, rough**; the clean baseline is recorded later,
and the reference board (4-core ARM64, 2 GB) is not measured yet.

| Machine | Build | Figure | Value | Date |
|---|---|---|---|---|
| M4 Max, loaded, rough | release | `verify`, admin key (1 verify), any n | p50 22.8 µs, 7 allocs | 2026-11-19 |
| M4 Max, loaded, rough | release | `verify`, last of 4 / 10 / 30 limited keys | p50 111 / 243 / 684 µs (p99 1.27 ms at 30), 14 / 20 / 40 allocs | 2026-11-19 |
| M4 Max, loaded, rough | release | one Ed25519 `verify_strict` | p50 21.6 µs | 2026-11-19 |
| M4 Max, loaded, rough | release | declare 1k / 5k / 10k points (`LinkCtx`) | 85 ms / 2.1 s / 8.9 s; `~meta` 2.3 / 67 / 276 MiB in 2 puts per point; 2.6k / 12.6k / 25k allocs per point | 2026-11-19 |
| M4 Max, load 12–20, rough | release | the same before the fix below, `origin/main` `32cfee50`, 1k / 10k / 30k points, one process per size | 84 ms / 8.4 s / 104 s; `~meta` put 2.3 / 276 / 2735 MiB, all but 0.01 / 0.1 / 0.4 MiB of it the parent's (1 parent put per point); 2.6k / 25k / 75k allocs per point; kept 0.78 / 6.5 / 25.0 MiB; peak RSS 9.0 / 20.9 / 51.6 MiB | 2026-11-20 |
| M4 Max, load 12–18, rough | release | the same after the fix (`perf/declare-on`) | 2.8 ms / 29 ms / 89 ms (2.0 µs per point at every size); `~meta` put 0.07 / 1.1 / 4.1 MiB in 1 put per point + 43 / 82 / 102 parent puts in all; 50 / 55 / 57 allocs per point; kept 0.44 / 4.5 / 13.6 MiB; peak RSS 7.7 / 13.4 / 26.2 MiB | 2026-11-20 |
| M4 Max, loaded, rough | release | wildcard `get` hitting 1 node of 10k vs. the plain `get` | p50 1.98 ms vs. 10.9 µs; 20 070 vs. 50 allocs | 2026-11-19 |
| M4 Max, loaded, rough | release | `view=list` of 1000 children, plain vs. `is: "wy:number"` | p50 195 µs vs. 795 µs; 3.1k vs. 29k allocs; 0.58 vs. 6.6 MB allocated | 2026-11-19 |
| M4 Max, loaded, rough | release | flow chain, 3 hops, one key, 2000/s | 7 % of samples thinned (the source keeps the latest sample per key) | 2026-11-19 |
| M4 Max, loaded, rough | release | flow chain, 3 hops, 1000 keys, inbox 64 / 65 536 | lossless up to 5 000/s / 20 000/s (the next step lost 85 / 103 samples); noisy under the load: an earlier run on the same machine kept 100 000/s lossless with inbox 64 | 2026-11-19 |
| M4 Max, loaded, rough | release | flow chain, 9 hops, 1000 keys, inbox 65 536 | lossless at 50 000/s, p99 2.2 ms, 309 % CPU | 2026-11-19 |
| M4 Max, loaded, rough | release | flow allocations per sample and hop | 6.0 allocs, 425 B | 2026-11-19 |
| M4 Max, loaded, rough | release | 10 000-row table, `table_sort` ×1 / ×3 | lossless at 50 / 20 tables/s; p50 10 / 23 ms; per sort hop 140k allocs, 40.6 MB | 2026-11-19 |
| M4 Max, loaded, rough | release | 10 000-row table, `table_filter` (rhai) + `table_aggregate` | 4 of 8 tables lost at 2/s, 2 of them by the filter's 100 ms script budget | 2026-11-19 |
| M4 Max, loaded, rough | release | broker base, 1000 points at 10 / 20 / 50 Hz | 10k / 20k / 50k samples/s, no loss beyond one tick at the window edge; p99 2.4–2.5 ms; 5 / 10.5 / 24.5 % CPU; RSS 36–48 MiB | 2026-11-19 |
| M4 Max, loaded, rough | release | broker at 20k/s + `downstream/**` subscribe loop | rate kept; CPU 10.5 → 121 %; each subscribe to all 1000 points p50 3.9 ms, p99 6.4 ms | 2026-11-19 |
| M4 Max, loaded, rough | release | `subscribe("wy/**")` | no event in 15 s (not diagnosed yet) | 2026-11-19 |
| M4 Max, loaded, rough | release | broker at 20k/s, mock link at `trace` | rate kept; CPU 10.5 → 26 %; p99 2.4 → 4.0 ms | 2026-11-19 |
| M4 Max, loaded, rough | release | wyrmd open + mock with 10 000 points ready | 3.1–3.9 s | 2026-11-19 |
| M4 Max, loaded, rough | release | `add_watch_path`, watches 1–50 / 251–300 | p50 8.0 / 12.0 ms | 2026-11-19 |
| M4 Max, loaded, rough | release | historian, 10 000 points at 2 Hz | not measured: the broker stalls when the group starts (below) | 2026-11-19 |
| M4 Max, loaded (load 14–19), rough | release | historian group start, 10 000 new watches, after the fix | first row 0.6 / 1.6 s, a row of every point 8.6 / 9.5 s (two runs; before: stalled, `started=false` after 360 s) | 2026-11-19 |
| M4 Max, loaded (load 14–19), rough | release | historian, 10 000 points at 2 Hz, All Data, after the fix | 20k samples/s kept (lost 125 / 157 of 200k), p99 3.0–3.5 ms, 67–74 % CPU, RSS 165–168 MiB; 18 000 rows/s, 0 dropped, flush 139–149 ms | 2026-11-19 |
| M4 Max, load 7–12, rough | release | the same two after the merge of main and the bounded query tasks (two runs) | group start: first row 0.2 / 1.2 s, a row of every point 4.2 / 4.2 s; 20k samples/s kept (lost 67 / 75 of 200k), p99 2.4–2.5 ms, 37–39 % CPU, RSS 166–167 MiB; 20 000 rows/s, 0 dropped, flush 52–53 ms | 2026-11-20 |
| M4 Max, load 5–14, rough | release | the same two with every subscriber declared at once and 16 stored reads per link (audit of #146; two runs) | group start: first row 5.2 / 3.2 s (all 10 000 declarations now run at once, so the first row comes later), a row of every point 6.4 / 4.2 s; 20k samples/s kept (lost 734 / 135 of 200k), p99 6.7 / 2.7 ms, 58 / 40 % CPU, RSS 172–176 MiB; 20 000 rows/s, 0 dropped, flush 52–66 ms | 2026-11-20 |
| M4 Max, load 6–53, rough | release | the same, group start only (#148, 2026-11-30, branch `fix/history-journal-followups`), before and with a window of 256 subscriber declarations in flight per group (`subscribe` returns once its subscriber is declared, so the window never waits on a read); runs alternated | before (6 runs): first row 0.2 / 0.84 / 0.42 / 1.3 / 3.4 / 0.21 s, a row of every point 4.4 / 5.6 / 4.6 / 3.4 / 4.4 / 3.3 s. With the window (3 runs): first row 1.3 / 2.3 / 0.41 s, every point 3.4 / 3.4 / 3.3 s; 20k samples/s kept in all. The first row moves between 0.2 and 3.4 s from run to run in both, so the window shows no gain on it; not kept. Open: what makes the first row late in some runs (the group flushes every 1 s; not found yet) | 2026-11-30 |
| M4 Max, load 6–9, rough | release | `verify` before the key index (`d642a85a`), last of 1 / 4 / 10 / 30 limited keys | p50 44.9 / 111 / 242 / 672 µs, 11 / 14 / 20 / 40 allocs; the same for the first limited key and for every other token of a limited key; admin key 22.6 µs | 2026-11-20 |
| M4 Max, load 6–9, rough | release | `verify` before, refused token (unknown signer), 1 / 4 / 10 / 30 limited keys | p50 44.2 / 110 / 243 / 678 µs | 2026-11-20 |
| M4 Max, load 12–19, rough | release | `verify` with the key index, first or last of 1 / 4 / 10 / 30 limited keys, also in turn with a `sub` each and with a new `sub` per token from one key | p50 21.8 / 21.7 / 21.8 / 21.7 µs (p99 28–36 µs), 9 allocs with a known `sub`; admin key 21.8 µs, 7 allocs | 2026-11-20 |
| M4 Max, load 12–19, rough | release | `verify` with the key index, refused token, 1 / 4 / 10 / 30 limited keys | p50 42.4 / 105 / 231 / 645 µs (one verify per distinct key, as before) | 2026-11-20 |
| M4 Max, load 12–19, rough | release | `verify` with the key index, the limited keys in turn and a new `sub` in every token (nothing tells the signer), 1 / 4 / 10 / 30 keys | p50 21.9 / 85.5 / 208 / 630 µs (before: 45.5 / 111 / 242 / 681 µs) | 2026-11-20 |
| M4 Max, loaded, rough | release | 1000 invokes, audit | invoke p50 4.0 ms, p99 7.1 ms, 312/s; 233 audit records/s; derived 700 fsync/s (1 per record in fact: no anchor directory) | 2026-11-19 |
| M4 Max, load 4–33, rough | release | 1000 invokes, audit, with the journal's group commit (table below) | four runs: invoke p50 0.10–0.31 ms, p99 0.20–6.1 ms, 1 330–8 169 per s; 1 289–6 836 audit records/s, 8–33 records per `fsync` | 2026-11-20 |
| M4 Max, loaded, rough | release | gateway, 10 WS clients × 1000 points × 10 Hz | 100k frames/s, p50 4.0 ms, p99 8.1 ms, 84 % CPU, RSS 85 MiB | 2026-11-19 |

**Done: the audit journal's write path (item 1, 2026-11-20,
`perf/audit-write`).**

*Cause, measured first.* Each audit record was one `Store::apply` under a
`std::sync::Mutex`, called on a runtime worker: the `watch_audit` task for a
link's records, any handler for the broker's own. `apply` writes the record
and calls `fsync` (`F_FULLFSYNC` on macOS, about 4 ms on this machine). So
the journal took 1 / 4 ms = 240 records/s whatever the load, a worker stood
in the system call for all of that time, and a 1 ms timer of the same
runtime fired 2.9 ms late at the median with one caller and 127–282 ms late
at p95–p99 with 50. An `invoke` took the same 4 ms. The link puts its audit
record before it answers; which step waited for the write (the put, or the
task that answers) was not taken apart.

*The contract, as it was and as it stays* (`docs/operations.md` §1):

- a record the broker makes itself is on disk before the operation goes on
  (`Control::record` returns after the `fsync`);
- a record a link reports for its own `set`/`invoke` is not acknowledged to
  anyone (ADR 0029, decision 7): the command's answer never waited for the
  record to be durable, only for the put. It is written in arrival order;
- nothing is dropped to make room, and a failed write is logged.

*The change.* One thread (`wyrm-audit`) owns the store. Callers put records
in a bounded queue (1024; a full queue makes the caller wait) and the thread
writes what waits, at most 256 records, as one batch
(`wyrm_state::Store::apply_batch`): one write, one `fsync`, then the anchor.
`Control::record` waits for the batch that holds its record (a runtime
worker is handed back with `block_in_place` meanwhile; `record_async` waits
as a task); `watch_audit` only queues. Readers (`tail`, `audit_records`) see
a copy that the writer updates after each batch and before it answers.
`Control::shutdown` and the drop of the journal write the whole queue before
the store closes. The bytes on disk are the same: same records, LSNs, CRC,
HMAC chain, SCHEMA (test `a_batch_writes_the_bytes_of_single_applies`).

One rule moved, in the anchor file, not in the WAL: the anchor let the WAL
be one record ahead (a crash between the WAL write and the anchor write). A
batch of n ≥ 2 first writes the anchor as `<lsn> <mac> +<n>`; open and
`verify` then accept at most n records after it, and the anchor is the plain
head again when the batch is done. Without the announcement the rule is the
old one, so a cut of the tail is found as before (tests
`a_crash_inside_a_batch_leaves_a_valid_prefix`: the WAL cut at every byte of
a batch; `the_anchor_of_a_batch_refuses_every_other_cut`). A batch of one is
written exactly as before.

*Figures.* `perf_e_audit`, M4 Max, release, the same hour, other agents'
builds running (load average in the table; the second run after the change
had the highest load, and shows it):

| Figure | Before (2 runs, load 23 → 11) | After (4 runs: load 18, 33, then two at 4 → 22) |
|---|---|---|
| invoke, one after another: p50 / p99 | 3.96 / 4.84 ms; 3.96 / 5.62 ms | 0.12 / 0.20 ms; 0.31 / 6.1 ms; 0.11 / 0.28 ms; 0.10 / 0.34 ms |
| invokes per second, one after another | 335; 322 | 7 991; 1 330; 8 169; 7 689 |
| audit records per second, one caller | 242; 240 | 6 717; 1 289; 6 836; 6 551 |
| records per `fsync`, one caller | 1; 1 | 32; 7.8; 33; 32 |
| 1 ms timer late, one caller: p50 / p99 | 2.92 / 3.74 ms; 2.87 / 4.40 ms | 1.03 / 1.28 ms; 1.28 / 6.0 ms; 1.05 / 1.48 ms; 1.05 / 2.05 ms |
| invoke from 50 subjects at once: p50 / p99 | 160 / 539 ms; 156 / 501 ms | 1.1 / 2.4 ms; 4.1 / 18.7 ms; 1.0 / 2.2 ms; 1.0 / 2.2 ms |
| invokes per second, 50 subjects | 267; 280 | 39 215; 9 347; 41 845; 41 463 |
| audit records per second, 50 subjects | 233; 243 | 27 685; 8 080; 32 655; 31 479 |
| records per `fsync`, 50 subjects | 1; 1 | 182; 69; 182; 182 |
| 1 ms timer late, 50 subjects: p50 / p95 / p99 | 1.27 / 127 / 267 ms; 1.26 / 141 / 282 ms | 1.26 / 1.93 / 2.03 ms; 1.41 / 3.47 / 4.37 ms; 1.26 / 1.83 / 2.01 ms; 1.26 / 1.86 / 2.15 ms |

A 1 ms `tokio::time::sleep` fires about 1 ms late on an idle runtime (the
timer's own step), so 1.0–1.3 ms is the floor of that figure. The journal
is no longer what bounds commands: with 50 callers the CPU of the whole
process (broker, mock, 50 clients) is 200–690 % of a core.

*Left.* The reference board and a quiet machine. Not changed: the other
`wyrm-state` stores (registry, flows, users) write one record per `fsync`
from the caller's thread, as before; they are not on the command path.
Decided 2026-11-30 (#153): they stay so. Their writes are rare operator
changes, one at a time; group commit would buy nothing there. `wyrmd user …`
(the offline command line) writes its audit record through the same
journal as the broker (`wyrm_admin::audit::AuditJournal`): the same store,
the anchor in `state_anchor_dir` and the writer. Before, it opened the store
without the anchor, so with `state_anchor_dir` set the next start of the
broker refused the audit store after two such records (the anchor more than
one record behind the WAL).

*After the audit of #152 (2026-11-20).*

- A kill inside a batch left the anchor with its announcement, which a
  version from before group commit refuses: the automatic rollback of a
  broker update (ADR 0048 §2.5) then could not start the previous version.
  Rule: while `update.json` says `trial`, the journal writes record by
  record, in the form every earlier version opens
  (`Journal::one_by_one`, set at `Control::open`, when an update is staged
  and when it is confirmed). Tests
  `in_a_trial_the_files_are_what_the_previous_version_opens` (the files at
  every step of every write pass the old rule),
  `the_audit_journal_follows_the_update_state`. Second audit: the same
  from the moment `rollback_update` is asked (the state stays `confirmed`
  and names who asked); the switch waits for a batch in flight before the
  action answers. Test `a_rollback_asked_switches_the_journal_before_it_answers`
  (through the action). #153 (2026-11-30): the same after a rollback, or a
  failure, until it settled (the guard may switch again until then); one
  rule, `UpdateFile::previous_may_start`, for the journal and for the
  guard's way to an older version.
- A failed write left its bytes in the WAL and the next record followed
  them (the note above; with batches the window was larger). `Store::append`
  cuts the file back; when it cannot, or when the `fsync` failed, the store
  refuses every later write (`StateError::Broken`) until it is opened
  again. For `apply` too, so for every store. Tests
  `a_failed_batch_leaves_no_bytes_and_moves_nothing`,
  `a_failed_apply_leaves_no_bytes`,
  `a_store_that_cannot_undo_a_write_takes_no_more`.
- The crash test wrote the announcement itself. Now a probe
  (`Store::with_probe`, feature `testkit`) copies the files before each
  step of a real batch: `a_kill_at_each_step_of_a_batch_leaves_a_store_that_opens`
  fails when `commit` does not announce.
- A panic of the writer thread left callers waiting for ever: the thread's
  end closes the queue (`WriterEnd`); test
  `a_writer_that_panics_fails_its_callers`.

`perf_e_audit` after these changes and the merge of main (two runs, load
15–22, outside a trial): invoke p50 0.12 / 0.11 ms, p99 0.20 / 0.35 ms,
7 968 / 7 558 per s; 6 749 / 6 415 audit records/s in 31 / 31 batches; 50
subjects: p50 1.10 / 0.99 ms, p99 2.2 / 2.3 ms, 40 085 / 43 489 invokes/s,
34 500 / 33 177 records/s in 11 / 11 batches; 1 ms timer late p99 2.1 /
1.9 ms and 2.2 / 1.8 ms. No change against the table above. Follow-ups:
issue #153.

**Found: the historian's group start stalls the broker** (called a
deadlock here: 0 % CPU and no progress for 9 min, twice; a symbolized
`sample` of the second run). A group of 10 000 new watches first makes each
series with one durable redb commit (on the blocking pool, under the store's
series lock), then starts one `follow` task per point, and each runs
`WyrmClient::subscribe`, a `get` of the point's `~val`. On the in-process
session Zenoh hands a query to a local queryable on the caller's thread, and
the default handler of a queryable is a bounded FIFO (256) whose send blocks
when it is full. What the sample shows: four runtime threads stood in that
send (`wyrm_history::engine::follow` → `Session::query` → `handle_query` →
`FifoChannel` callback, waiting on a semaphore); two other runtime threads
were idle (one on a condvar, one in the time/IO driver); the test thread was
parked in `block_on`, and its own 300 s deadline never printed. Not known
yet: which local queryable's FIFO filled, and why its consumer did not drain
it. Not fixed here (P0 changes no product code). The perf test aborts by a
watchdog after 360 s with `started=false`.

**Fixed (2026-11-19, `fix/historian-stall`).** The FIFO was the
historian's own: `query::serve` declares `~val` queryables on
`wy/<site>/{downstream,dataflows,storage}/**/~val` to answer
`?history=`, so every plain `get ~val` of a follow matched it too, was
queued and then dropped by `answer`. The cycle: a `follow` on a broker
worker calls `Session::get` → Zenoh's `handle_query` runs the local
queryable's handler on that worker → the FIFO send blocks while the queue
is full → the task that drains it (`recv_async` in `serve`) needs a worker
of the same runtime → every worker stands in the send, nobody drains. A
sample of the regression test before the fix shows all four workers 100 %
in `flume::Sender<Query>::send` → `send_sync`, monomorphized in
`wyrm_history`, with no storage in that test at all. The `~val` storage
drains its own FIFO on the storage manager's runtime (2 workers): it
slows a caller but cannot close this cycle.

The fix, by rule (CLAUDE.md, Zenoh facts):

- no in-process queryable handler blocks the querier's thread:
  `wyrm_client::queryable::bounded` filters and `try_send`s into a bounded
  queue; a query it does not keep is dropped (Zenoh ends it at once). The
  historian keeps only selectors with `history`/`since` (a plain read never
  takes room) and answers a full queue `busy` from one task with a queue
  of its own (256, then dropped); at most 256 history queries have a task
  at once. The admin's profiles, signing keys and replication queryables
  use it too (queue 256, as the FIFO held; full = dropped). The link SDK's queryable already did this;
- a client that follows many points bounds its stored reads, and only
  those: with `WyrmClient::with_stored_reads` a `subscribe` declares its
  subscriber and returns at once, and the stream takes a turn before it
  sends the stored read (held until the read's last reply or its timeout).
  The turn is taken by a task of the stream (ended with it), not by the
  stream's own poll: a semaphore gives a freed permit to its oldest waiter
  whether that waiter is polled or not, so a stream that was polled once
  and then left alone held the turn, and every read behind it (#148, test
  `a_stream_nobody_polls_holds_no_turn`).
  The historian has one window of 64 over all its groups (below the
  storage's 256) and, before it, one of 16 per owner (a link, or a site
  section). A `get <point>/~val` also reaches the point's link, so a link
  that answers no query holds its reads for their 10 s: it holds 16 turns,
  its own points' stored values come late, and no other point waits.
  (Audit of #146: with the turn taken before the subscriber, such a link
  left every other point without a subscriber, 64 points per 10 s.)
- a group's new series go into the index in one commit
  (`Store::series_ids`), not one durable commit per key;
- subscribers have the same shape: Zenoh runs a subscriber's handler on
  the thread of an in-process `put`, and the default FIFO blocks it while
  full (#148). In-process subscribers use handlers that never wait
  (`wyrm_link_sdk::feed`, 2026-11-30): a sample that is the whole state
  (the link's overlays, the broker token watched by `republish_on`, a
  peer's token in `wyrm-admin` `peers.rs`) keeps the newest only
  (`RingChannel(1)`); samples of many keys (the link's profile follower,
  the admin's link-state watch) go through `feed::bounded`, which drops a
  sample that finds the queue full and then says `Lost`, after the samples
  queued before, and the reader reads the whole state again. The link's
  profile follower also reads again (1 s, doubled up to 60 s) while a read
  brought no profile and no sample came: the broker always answers its
  built-ins. The read budget is split per read kind: `~val` reads have
  a bucket of their own, 4 times the link's `read_rate_limit` rate and
  burst; a `~val` read past it gets no reply (the storage answers it) and
  is not told to the driver (`LinkCtx::reads`). Before, a group start of
  10 000 watches left `~meta` and list reads `rate_limited` (#148 item 4).
  Still on the FIFO: `wyrm-admin` `control/audit.rs`
  (`watch_audit`: in-process links put their audit records there; a
  non-blocking handler would drop records, a decision of its own),
  `wyrm-flow` `sources.rs` (two), `wyrm-client` `streams.rs`, `wyrmd`
  `standby.rs` (a remote broker's token), `wyrm-link-sdk` `process.rs` (a
  link process: remote samples give back-pressure, not a deadlock in one
  runtime) and `tools/wyr` `bench.rs`.

Chosen by measurement: with the bounded reads the whole group of 10 000 is
followed in about 9 s (4 to 6 s on 2026-11-20) and the steady state is unchanged (one subscriber per
point, as ADR 0014 records it). Most of those 9 s are Zenoh's own:
each `declare_subscriber` of a new key registers a resource and walks the
existing ones (`declare_nonwild_prefix` → `Resource::get_matches`), so the
cost grows with the square of the points. One subscription per link
(`<link>/**`, filtered to the watched keys) would remove that, but every
sample of an unwatched sibling would then pass through the historian's
handler for as long as the group runs; not done, a candidate if 10 000
watches must start faster. Regression test
`many_new_watches_do_not_stall_the_runtime` (4 workers, 3000 watches, it
fails after 30 s without progress): 5 runs of 5 stalled before, about 7 s
(debug build) after.

Seen beside it on 2026-11-19 (load 14–19): with All Data on 10 000 points
at 2 Hz the historian wrote 18 000 rows/s of the 20 000 samples/s, with 0
counted as dropped. On 2026-11-20 (load 7–12) it wrote 20 000 rows/s in
both runs; the cause of the lower figure under the heavier load is not
diagnosed.

**Fixed (2026-11-20, `perf/declare-on`): declaring n points under one
node cost n².** Audit item 4. The cause, by the counters of the bench (no
`samply`/`cargo flamegraph` on the machine; a `sample` of the stripped
bench shows only `malloc`, `free` and `memmove` on top): every new child
put its parent's whole `~meta`, and that lists every child. Of the 276 MiB
put for 10 000 points, all but 0.1 MiB were the parent's 10 000 puts (27.6 kB
each on average); a point's own `~meta` is about 10 bytes. Each of those puts
also copied the child list twice and built two keys per child (2.5
allocations per child and declare). The 276 MiB were bytes put, never
memory held: the process peaked at 21 MiB. Nothing of it was Zenoh's: the
broker stores `~val` only, and of the 6.5 MiB kept after 10 000 declares
6.4 MiB are the link's own tree (the same figure without Zenoh).

The rule now (`LinkCtx`, `Parents` in `crates/wyrm-link-sdk/src/ctx.rs`):

- a child's own `~meta` is put by its declare, as before: a `list` client
  gets `Added` for every child from that put, and a snapshot
  (`view=full|list|keys`) is answered from the tree, which the declare has
  already changed. Wire, keys and payloads are unchanged;
- the parent's `~meta` for a changed child list (a child declared or
  removed) is put at once when no such put was made just before. After
  one, the next waits 4 times as long as that put took (at most 500 ms);
  a parent that changes meanwhile is noted in a set (a path once, so never
  more than the tree holds: no queue) and one task puts each noted parent
  when the wait ends, once, with the list as it is then. The parent puts
  take at most 1/5 of a burst's time, so n children cost O(n). A single
  Add in a quiet link is put by the declare itself, as before;
- a requester that follows the parent's `~meta` sees fewer puts in a
  burst, with `rev` rising by more than 1; the last put always carries
  the whole list (spec 02 Patch already tells a requester what a gap
  means). All `~meta` puts of a link take turns, and each reads the tree
  inside its turn, so the last put of a node is its newest meta also when
  two tasks put it (before, two tasks could leave the older one last);
- a put made later by the task cannot fail the declare that asked for it
  (it is logged at `debug`); a stopped link drops what waited;
- a removal takes a turn of the `~meta` puts (audit of #154): `remove_node`
  takes the nodes out of the tree and sends their deletes inside one turn.
  A put of a removed node, or of a parent that still lists it, is out
  before the delete, or its turn comes after and it reads a tree without
  the node. Before, a put that had read the tree could follow the delete,
  and a `list` client showed the removed node again (5–11 of 20 000
  add/remove cycles). `remove_node` is the only place that deletes keys and
  `put_meta` the only one that puts a `~meta`; a link's stop deletes
  nothing and puts nothing more;
- a changed child list is noted before its put, also when the put is made
  at once, and the note goes only with a put that carried it: a put that
  failed, or whose caller gave up half-way, is made again by the task
  after 250 ms (before, the list stayed old until the next change);
  Measured again with both (2026-11-21, M4 Max, load 5–7, three runs
  each): 1k / 10k / 30k points in 2.8 / 28–33 / 91–92 ms, `~meta` put
  0.07 / 1.0–1.1 / 4.1–4.4 MiB, 41–42 / 72–81 / 106–109 parent puts: the
  figures of the table above did not move;
- the tree keeps its nodes boxed: the hash table holds a key and a pointer
  per slot instead of a 352-byte node in every slot, used or not (kept
  25.0 → 13.6 MiB at 30 000 points, and no 12 + 24 MiB copy when the
  table grows); `NodeTree::full` reads each child once.

Tests: `crates/wyrm-link-sdk/tests/declare_burst.rs` (5000 children put
the parent at most 500 times, it was 5000; the last put is the whole list
with the tree's `rev`, also with two declaring tasks and for removals; a
single child is put at once; a stopped link puts nothing; a put of a
folder stopped by a test gate after its read of the tree, then the folder
removed: the removal waits and the folder's samples end with the one
delete, with no sleep that decides the result; a failed and a dropped
parent put are made again) and
`crates/wyrm-client/tests/declare_burst.rs` (lists opened before and
during a burst of 10 000 children all end with every child, each added
once; the folder's last put, seen by its parent's list, carries all).

Left as it is: a `list` opened while children are declared faster than
its snapshot is read answers `busy` ("children kept changing"), as
before; the caller asks again, and the bursts are now some 300 times
shorter at 10 000 points. The framework's four own `~meta` puts per point
(the point, then each action) are a constant per point and are not merged.

**Follow-ups of #154 (2026-11-30, `fix/sdk-followups`, issues #155 and
#158).** In `crates/wyrm-link-sdk/src/ctx.rs` and `tree.rs`:

- the hold after a parent's put is kept per parent (a map of the parents
  put lately, pruned of expired holds when it has doubled since the last
  prune): a burst under one parent no longer delays the changed list of
  another (`a_hold_is_per_parent`);
- a removal notes the parent's change before the first delete. A delete
  that fails, or a `remove_node` future dropped half-way, leaves the
  deletes not made (and the parent's put) to the link's task, which makes them after the pause of
  a failure, never for a path declared again meanwhile. Failed puts and
  deletes are tried again after 250 ms, doubled with each failure in a row
  up to 8 s; the first is a warning, the next ones `debug`. A `NodeMeta`
  always encodes (`encode_to_vec`), so no encode failure is retried;
- **decided: no timer of ours on the put itself.** In Zenoh 1.10.1 a put or
  delete is a synchronous call (`IntoFuture` is `ready(self.wait())`): it
  is done before any timer could run. With `Block`, Zenoh closes a
  transport blocked longer than `wait_before_close` (5 s by default). The
  bound is on the wait for the turn of the `~meta` puts: 10 s, then the
  caller gets `timeout`; a turn held over 1 s is logged. Check this at
  every Zenoh upgrade. Every `~meta` put that does not succeed (no turn in
  time, an error, a dropped call) leaves its path noted, and the task puts
  it with the tree as it is then: a declare that answered `timeout` still
  gets its node's `~meta` and its parent's list out (review of #238);
- a removal never deletes the keys of a path that is in the tree again,
  checked just before its deletes;
- `set_dynamic(path, true)` checks the node again under the token lock, so
  a node removed meanwhile keeps no liveliness token;
- a `~val` put still takes no turn. It reads a removal counter before
  `set_last` and after the put; when a removal came meanwhile and the node
  is gone, it deletes `~val` again (two loads of one counter on the hot
  path). The `~val` delete of a removal goes in the `Data` lane of the
  value puts. Left open: a node removed, declared again and given a value
  between that check and that delete loses the value until its next put;
- a `~meta` answer (single and fan-in) is built and sent under a shared
  gate; a removal, after the nodes left the tree and before its deletes,
  takes it alone for a moment (a barrier, not held over the deletes: a
  delete blocked by an in-process subscriber's full FIFO would hold every
  answer, and that subscriber's reader may wait for one). So no answer
  built before a removal is sent after its deletes. The order in which a
  requester receives a reply and a delete sample is Zenoh's (different
  routes and priorities);
- each node keeps its place in its parent's child list; a removal leaves a
  hole, closed by a compaction once holes outnumber the children: removing
  n children one at a time is O(n), not n² compares;
- a node is 344 bytes, was 352: its documents (`~def`, `~state`) are
  boxed (−16) and the child list keeps a count (+8). `NodeMeta` is 248 of
  the 344, a struct of some 20 optional fields. **Plan, not done:** box the
  rarely set fields of `NodeMeta` (`actions`, `cfg`, `attr`, the summary
  fields) in `wyrm-core` behind one `Option<Box<…>>`, keeping the wire
  format; a change of a core type that every crate builds, for its own
  slice.

Measured (2026-11-30, M4 Max, release, load 20–38 from other builds:
the latencies are noisy), `cargo bench -p wyrm-link-sdk --bench tree`,
main (c27815d2) → this branch: `tree/fan_in/10000` (`bench/*/p17/~meta`,
one node of 10 000) p50 1276 → 12.5 µs, 778 → 67 000 gets/s (the walk
looks `p17` up under the 10 folders); `tree/meta_one/10000` 13.2 → 10.9 µs
and `tree/fan_in_val/10000` 13.1 → 10.2 µs (unchanged within the noise);
`tree/remove_each/10000` 91 → 2.0 ms, `/30000` 617 → 6.1 ms.
`tree/declare/30000`, main and the branch in turn, three runs each in one
window (load 14–25): main 376 000 / 359 000 / 324 000 per s (p50 1.8–1.9
µs), the branch 259 000 / 371 000 / 388 000 per s (p50 1.9–2.2 µs): equal
within the noise, 51 against 57 allocations per declare.

**Pattern (fan-in) consumer (2026-11-20, `perf/fan-in`): partly done.**
The figure "CPU 10.5 → 121 %" above is not what a pattern consumer costs.
`perf_b_wildcard` opens `subscribe("wy/<site>/downstream/**")` again and
again, about 250 times a second, and each one is a declaration and a stored
read of 1000 points. Two measurements were missing and are added:

- `perf_g_fan_in` (`wyrmd`): 1000 points at 50 Hz and a second session that
  takes every sample, once with a raw Zenoh callback and once as
  `WyrmClient::subscribe` of the whole `downstream` section read to its end;
- `tests/fan_in.rs` (`wyrm-client`, feature `testkit`): the handler of a
  value stream called by hand and the stream read, with no session; the
  counting allocator; one thread, and 1000 samples every 20 ms read by a
  task.

What they show (M4 Max, release, load 3–44 from other builds, rough; before
and after run in turn; ranges over 2–5 runs each):

| Figure | Before | After |
|---|---|---|
| base, 50k samples/s to one raw subscriber | 23–31 % CPU | the same |
| + a second session, raw callback | +15–27 % | the same |
| + a second session, `WyrmClient::subscribe("…/downstream/**")` | +30–44 %; consumer p50 2.3–2.6 ms, p99 3.4–12 ms; 0 dropped | +23–43 %; p50 2.0–2.3 ms, p99 2.9–8.1 ms; 0 dropped |
| the value stream alone, one thread (handler + read) | 153–179 ns per sample (5.6–6.5 M samples/s on one core), 2.0 allocations, 63.6 B | 136–155 ns (6.4–7.4 M/s), 1.0 allocation, 31.8 B |
| the value stream alone at 50k/s, read by a task | 4.0–8.7 % CPU; p50 10–22 µs, p95 38–154 µs, p99 76–342 µs | 5.2–6.0 % CPU; p50 4–13 µs, p95 17–150 µs, p99 42–335 µs |
| profile of the consumer (1 ms samples, 6 s): the handler on Zenoh's receive threads | 186 samples of 3340 (5.6 % of a core), 108 of them waiting for the buffer's lock in the kernel | 47 of 3095 (1.5 %), 2 waiting |
| the same profile: kernel waits for the buffer's lock, handler and reader | 137 samples (4.1 % of a core) | 6 (0.2 %) |
| SDK, the stored read of a subscriber (`…/**/~val`) at a link of 10 000 nodes (`tree/fan_in_val/10000`) | p50 1.84 ms, 20 059 allocations, no reply | p50 12.2 µs, 39 allocations, no reply |
| SDK, wildcard `get` hitting 1 node of 10k (`tree/fan_in/10000`) | p50 1.64 ms, 20 070 allocations | p50 1.41 ms, 53 allocations |
| `perf_b_wildcard`, the subscribe loop at 20k/s | 112–116 % CPU, snapshot p50 3.7–3.9 ms | 107–113 % CPU, p50 3.7–3.9 ms: not changed |

So a steady pattern consumer at 50 000 samples/s was under half a core
before, and is now: about 20 % of a core is Zenoh's delivery to one more
session (a raw callback pays it too), the rest is the client's stream and
the task that reads it. The process CPU of that case did not change beyond
the noise of the loaded machine; the profile, the allocations and the
latency did.

Where the profile pointed, and what changed (no change of the events, their
order, the bounds or the counters; `the_same_input_gives_the_same_output`
runs four recorded inputs through the old buffer, kept as a model, and the
new one):

- `wyrm-client`: a sample was copied, decoded and filtered inside the
  buffer's lock, and the standard lock of macOS waits in the kernel as soon
  as it is taken: more than half of the handler's time was that wait, and
  the reader waited there too. Now the key filter runs first, on the key as
  Zenoh holds it (a refused sample is not decoded), the decode runs before
  the lock (`Intake::feed_map`), and a thread that finds the lock taken
  tries 64 times before it waits. `parking_lot`'s lock was tried and
  refused: it yields its turn, and on a loaded host a yield cost a scheduler
  quantum (p95 of the stream 10 ms, measured).
- `wyrm-client`: `pop` looked the key up three times and copied it for every
  sample; one lookup, a copy only for a key seen first. One allocation per
  sample is left, the key `String` of the event
  (`one_allocation_per_sample`).
- `wyrm-link-sdk`: every wildcard `get` walked the link's whole tree under
  its lock and built two keys per node. The stored read of every pattern
  subscriber reaches every link, and a link whose values the storage
  answers has nothing for it. `fan_in` now tries the pattern against
  `<prefix>/**/~meta` and `<prefix>/**/~val` first and ends at once when it
  meets neither; a walk builds its keys in one buffer
  (`fan_in_answers_what_the_pattern_meets`,
  `a_fan_in_read_does_not_pay_per_node`).

Not done:

- the subscribe loop itself (`perf_b_wildcard`): the link's walk was a small
  part of it (about 0.2 ms of CPU per subscribe on 1000 points). The rest is
  Zenoh's: the declaration of a wildcard subscriber, the storage's answer of
  1000 keys and its consolidation in the session. Audit item 2 stays open;
- one wake-up of the reading task per sample when the samples come spread
  out: most of what the stream costs beside Zenoh now. Fewer wake-ups need
  a delay before a wake (tokio's timer has 1 ms steps), which changes the
  latency of every consumer; a candidate as an opt-in of the client, not
  done. Reading several events in one lock was tried (no gain in the
  measurement) and removed;
- `tree/fan_in/10000` still walks 10 000 nodes for one hit (a key check per
  node, 0.14 µs each); the tree has no index by pattern;
- the consumers above the client (the flow engine's sources, the portable
  runtime's event queue, the gateway's frames) are not profiled apart;
- `sample` stalls a process the first time it reads a new binary's symbols
  (17 samples in 6 s, 350 000 samples of the window lost): run a profile
  twice and keep the second (build with `CARGO_PROFILE_RELEASE_STRIP=false
  CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` into a target directory of
  its own).

**The subscribe loop (`perf_b_wildcard`), profiled (2026-11-26,
`perf/client-wildcard-subscribe`): the client's part done, the rest is
Zenoh's.** The open item above and of issue #157. `perf_b_wildcard` opens
`subscribe("wy/<site>/downstream/**")` about 280 times a second beside a
mock at 20 000 samples/s; each one is a declaration and a stored read of
1000 keys.

*Where the time goes.* `sample`, 1 ms, 6 s, symbolized release build, the
second run (the first stalls the process, above); M4 Max, load 19–27 from
other builds, and the sampler slowed the loop itself to 186 subscribes/s:
rough. 2519 samples on a CPU, of them:

| Part | Samples | Share |
|---|---|---|
| the storage plugin's task that answers the read (Zenoh, two workers): one reply per key | 1001 | 40 % |
| of those: the router's egress ACL check, once per reply (`EgressAclEnforcer` → `policy_decision_point`; all ACL work of the process: 428 samples, 17 %) | about 310 | 12 % |
| Zenoh's receive threads, both ends of the loopback link: decode, routing of samples and replies | 765 | 30 % |
| of those: the data route of every key calculated again after each declaration and undeclaration of the pattern subscriber (`get_data_route`, all threads) | 228 | 9 % |
| the mock's 20 000 puts/s (the base load) | 389 | 15 % |
| Zenoh's send task | 109 | 4 % |
| the session's consolidation of the replies (one map entry per reply, all handed out at the end) | 96 + 74 | 7 %, the handler's time in it |
| `wyrm-client` itself, everything | 196 | 8 % |
| of those: the stream buffer's lock, taken by the handler once per reply and by the reader once per event | 83 | 3.3 % |
| waking a parked thread (`__psynch_cvsignal`, every caller) | 70 | 2.8 % |
| the test's own task (its set of keys, the stream's `next`) | 114 | 4.5 % |

So the loop is not the client's: nine tenths of it is the router and the
storage plugin answering 1000 keys, 3.2 of the 3.6 ms of one subscribe pass
before the first reply reaches the client. What the client added was the way
it took the replies. Zenoh keeps the replies of a consolidated `get` until
the read is final and then calls the handler for each in one run. The
handler took the buffer's lock and woke the reader for every reply: the
reader ran beside the run, emptied the buffer, parked, and was woken again.
Measured alone (`tests/stored_read.rs`): 1001 wake-ups for one read of 1000
keys, and 0.62 ms of CPU for a read whose replies take 0.18 ms to decode
and hand out on one thread.

*The change.* The feed of a stored read holds the prepared replies and
pushes 1024 at a time, in their order, under one lock and with one wake;
the end of the read pushes the rest before it counts the read as ended
(`Intake::feed_chunks`, `STORED_CHUNK`). The buffer's policy still runs for
every event, so the events, the per-key rule (nothing as old as what was
handed out), the queue, overflow mode, the reads again, the limits and
`dropped` are what they were. The read names its consolidation (`Latest`,
what the default resolved to), because the feed counts on that one run: a
reply never waits in the feed for longer than the run it came in. A chunk
is a quarter of `VALUE_BUFFER`: a read of more keys than the buffer holds
still reaches a consumer that keeps up, chunk by chunk. All replies in one
push were refused for that reason (10 000 keys in one lock overflow the
buffer whatever the consumer does). Chunks of 64 and 256 were measured too:
0.46–0.51 and 0.38–0.42 ms of CPU per read, a wake per chunk.

What differs for a caller, in time only: the first stored event of a read
of n keys comes when the first chunk is full or the read ends, not after
the first reply is decoded (1000 keys: about 0.12 ms later, the last event
about 0.05 ms earlier). The order of a stored value against a live event of
the same key is, as before, the order the two handlers meet in; a chunk is
one of the orders single replies could meet a live sample in
(`chunks_are_an_order_the_single_replies_could_come_in`). A removal has no
time: a stored value that was pushed after the live removal of its key was
handed out and brought the key back. Since #157 a live removal that comes
while a stored read is in flight marks its key (at most `MAX_PENDING_KEYS`,
forgotten when no read is in flight), a stored value of a marked key is
left out as older than the removal, and a live value takes the mark away
(test `a_stored_value_after_a_live_removal_does_not_bring_the_key_back`).

The chunk feed counts on Zenoh handing the replies of a `Latest` read out
in one loop at the end. `Stored::read` names the lines of
`zenoh-1.10.1/src/api/session.rs` that do it (`Session::query` 2715–2719
and its timeout task 2747–2765, `send_response` 3540–3571,
`send_response_final` 3589–3610); read them again at every Zenoh upgrade.

*Figures.* M4 Max, release, other agents' builds running; three runs each,
before and after in turn, the median first:

| Figure | Before (load 8–29) | After (load 6–24) |
|---|---|---|
| wake-ups of a reader that keeps up, one stored read of 1000 keys | 1001 | 1 |
| stored read alone, taken by a tokio task: first reply to last event, p50 / p99 | 320 µs / 448 µs (320–321; 448–567) | 186 µs / 206 µs (184–186; 201–241) |
| the same: CPU of feeder and reader per read | 617 µs (616–638) | 206 µs (205–212) |
| a new stream and its read on one thread, per reply | 184 ns (182–188), 2.0 allocations, 396 B | 177 ns (175–180), 2.0 allocations, 592 B (the chunk the feed holds, freed with the read) |
| `perf_b_wildcard`: CPU of the process | 105 % (105–106) | 98.9 % (97.6–100) |
| `perf_b_wildcard`: subscribes in 10 s | 2775 (2771–2785) | 2803 (2789–2821) |
| `perf_b_wildcard`: CPU per subscribe, the mock's base included | 3.78 ms | 3.53 ms |
| `perf_b_wildcard`: subscribe to its first event, p50 | 3.25 ms (3.24–3.25) | 3.36 ms (3.34–3.37) |
| `perf_b_wildcard`: subscribe until every point came once, p50 / p99 | 3.58 / 4.99 ms (3.57–3.58; 4.93–5.03) | 3.53 / 4.99 ms (3.52–3.55; 4.95–5.07) |
| profile of the loop: the buffer's lock; the session's hand-out at the end of a read (the handler's run) | 83; 74 of 2519 samples | 41; 20 of 2548 (load 36–41, one run: rough) |

Tests that pin it: `a_stored_read_wakes_its_reader_per_chunk` (1 wake for
1000 replies, 5 for 5000; 1001 before), `a_stored_read_allocates_per_reply_as_before`,
`a_stored_read_in_chunks_hands_out_the_same_events` and
`chunks_are_an_order_the_single_replies_could_come_in` (the stream against
a feed that pushes every reply by itself: a read alone, and five recorded
inputs with live samples, removals and reads between the replies, through
overflow mode, reads again and both limits),
`chunks_keep_the_order_per_key_and_the_last_value`,
`a_chunk_feed_pushes_and_wakes_per_chunk`,
`a_chunk_feed_of_two_threads_keeps_their_order`.

Not done:

- the nine tenths that are Zenoh's. Three things would move the figure,
  none of them in the client: the egress ACL decision per reply (12 % of
  the loop: the router asks its policy for every reply of a query), the
  data routes thrown away by every declaration of a pattern subscriber
  (9 %), and the storage's answer itself. **Decided (2026-11-30, #157):
  out of scope.** They are Zenoh's internals (Zenoh is never patched,
  CLAUDE.md principle 1); the client's part of audit item 2 is done, and
  Zenoh's part is not WYRM's to change: look again at a Zenoh upgrade;
- a wake per sample for live samples that come spread out. **Decided
  (2026-11-30, #157): not done.** A subscriber's handler is not told the
  end of a run, so fewer wakes need a delay before the wake, and that
  delay is latency on every live value. A burst already wakes the reader
  once per time it parks, not once per sample;
- the reader still takes the lock once per event (taking several was
  measured in #156 with no gain, and it moves the start of overflow mode);
- `subscribe("wy/**")` gets no event in 15 s in `perf_b_wildcard`
  (`got=false`, as in the first figures). Read, not run: it is the
  broker's ACL, as meant. A requester may declare and query inside
  `wy/<site>/**` of its own and its reachable sites (`requester-in`), the
  default is deny, and Zenoh allows a declaration or a query only when a
  rule's key includes the whole expression: `wy/**/~val` reaches outside
  every rule, so the router drops both. What is open is the silence: the
  client's `subscribe` returns a stream that never gives an event or an
  error (the router ends a denied read at once with no reply, like a read
  of nothing stored, and a denied declaration is told to nobody), and the
  scenario prints a figure for a pattern that can never answer. **Done
  (2026-11-30, #219):** the client refuses a key or pattern whose root or
  site segment is a wildcard with `invalid_parameter` (`subscribe`, `list`,
  every read, `set`, `invoke`; `docs/links.md` "Name the site"), and the
  scenario subscribes `wy/<site>/**`: `got=true`, first event after
  3.16 ms (one run, load about 20; the loop beside it: first event p50
  3.34 ms, every point p50 3.53 / p99 6.01 ms, 84.7 % CPU);
- a quiet machine and the reference board.

*Follow-ups of #157 (2026-11-30, `fix/client-gateway-followups`).*

- How long one chunk holds the stream's lock (`perf_stored_read`, part 4:
  the handler call that completes a chunk of 1024 new keys; M4 Max,
  release, load 19–28, rough): with room in the queue p50 11.2 µs, p95
  22.0 µs, p99 25.4 µs; in overflow mode (the queue full, each reply a new
  pending key: two copies of its key and the growth of the pending map
  under the lock) p50 77.5 µs, p95 83.2 µs, p99 210 µs. A live handler (in
  `wyrmd` on the publisher's thread) waits that long at most once per
  chunk; a smaller chunk in overflow mode only would shorten it, not done.
- A one-point subscribe (the gateway's, the historian's): a feed's push
  and end are one boxed object (no `Box` pair, no `Arc` pair) and the
  first reply of a stored read is held in place. A stream, its read of
  one reply and the reply read: 18 → 14 allocations (13 → 9 with no
  reply; test `a_one_reply_read_costs_no_chunk`). A bounded client's
  stream adds one for its turn's task (#148).
- The consumers above the client. The gateway's frames are measured by
  their parts (`perf_frame_path`, `wyrm-gateway` `tests/frame_path.rs`;
  this branch, with the frame written as a `ValueFrame` through
  `encode_onto`; M4 Max, release, load 19–25, rough): event → frame bytes
  74.7 ns and 1 allocation (128 B); one rights check 115 ns, 0
  allocations; the client's stream alone 151 ns, 1 allocation; the whole
  path on one thread 421 ns, 2 allocations, 0.008 flushes per frame; 10
  connections × 1000 points × 10 Hz 15.8 % CPU (11.3 % without the
  producer), 9 allocations per sample with the producer's. The shares are
  as on 2026-11-21 (the encode was 60–63 ns on a quieter host): the
  client's stream and the rights check are the larger parts, and neither
  changed here. **Open:** the flow sources (`wyrm-flow` `sources.rs`, one
  `subscribe` per source) and the portable runtime's event queue are not
  profiled yet; they need a scenario of their own beside a broker.
- The site of a pattern is named (#219, above): `subscribe("wy/**")` is
  refused, so `perf_b_wildcard` times `wy/<site>/**`.

**Done (2026-11-20, `perf/ptok-verify`): one signature check per token
(audit item 3).** A `ptok` names no key (spec 04), so the responder tried the
admin keys and then **every** limited key, one Ed25519 `verify_strict` each:
a token of a limited key cost 1 + n verifications wherever its key stood
in the list (first and last measure the same above), on every `~set` and
`~act`. Now (`wyrm-link-sdk` `auth.rs`, `Trust`; the wire format and
`spec/` did not change):

- the trust list is kept as one entry per distinct public key, with all it
  is trusted as (admin, and every limited entry of it in list order);
- the verifier remembers `sub` → the key that signed the last **accepted**
  token of that subject (at most 1024 subjects of at most 128 bytes, an
  arbitrary one goes when it is full), reads the `sub` of the token at hand
  before the signature is checked (`wyrm_core::ptok::peek_sub`: a walk over
  the CBOR heads with a counter, no decoder and no allocation; an
  indefinite length or more than 4096 items before `sub` give no hint), and
  tries that key first;
- without a remembered key, or when it does not verify, every other key is
  tried, the last used first; the search ends at the first key that
  verifies (`verify_strict` binds a signature to one public key).

The remembered key is a hint only. The signature is always checked in full
against the key that is tried, so a wrong or forged `sub` costs time and
changes no answer; a refused token is checked against every distinct key
once, whatever it claims (the refused figures above: unchanged). What a
signer is trusted with is read as before: an admin key wins over its
limited entries, several limited entries of one key count together (widest
cap that covers the request, scopes of all in list order). A new trust list
(`set_trust`: `hello`, a rebuild, the signers poll) is a new index with no
remembered subjects; the replay cache stays, as before. Tests in `auth.rs`:
the old sequential search is kept as the oracle and 2400 random tokens on 40
random trust lists (keys named twice, different limits, lists replaced on
the way; good, unknown signer, damaged, expired, replayed) get the same
answer from both; a key trusted twice; one verification for a known subject
with 31 keys and 31 for a refused token; a wrong hint; a new list; the
bound. With it (security audit of #150, spec 04
0.2.36): a `ptok` longer than 64 KiB is refused before any other work
(`Denied::TooLarge`, `permission_denied` as every refusal). Before, the
length had no bound, and a refused token was hashed whole once per trusted
key, on the old path too. Test `tests/ptok_alloc.rs` runs on the counting
allocator: nested and 16 MiB claims allocate nothing in the peek and under
8 KiB in a refused check. Left as it is: a signer whose every token has a new `sub` while
other signers work in turn (the last row above) is found by the search;
only a key id in the token would remove that, and that is a spec change
nobody needs yet.

Follow-ups (2026-11-30, #151): the search after a hint missed allocates
nothing for up to 64 distinct keys (each round takes the untried key with
the highest `used`, one bit per key; the sorted `Vec` stays above 64), and
`used` moves only with an accepted token, not with a good signature that is
refused later. A test sets trust lists while three threads verify.
**Decided: no key id in the `ptok`.** It is a spec 04 change, and tokens
without it would still need the search. The worst case stays as the bench
measures it: `verify/mixed_new_sub` (several signers in turn, a new `sub`
in every token) p50 22 / 84 / 208 / 621 µs with 1 / 4 / 10 / 30 trusted
keys (2026-11-30, M4 Max, load about 30; one `verify_strict` is 20 µs),
11.8 allocations per token, all of them the remembered subject.

**Flow copies (2026-11-21, `perf/flow-copies`): partly done.** What one
sample costs inside the flow runtime was not measured apart: `throughput`
puts every sample through a session and a `publish` node. `tests/copies.rs`
(`wyrm-flow`) starts the runtime directly (`runtime::start`), pushes the
samples of a round into the first node's inbox in one burst and reads the
end from the flow's own `samples_in`; the counting allocator; each case is
the median of 7 rounds, and the table gives the median of 5 such runs. No
profiler is installed on this machine (`samply`, `cargo flamegraph`): the
copies were ranked by the allocation count of each stage, one change at a
time.

M4 Max, release, loaded by other agents' builds (load 25–46 before, 12–14
after; rough). The allocation counts do not move with the load; the rates
and the CPU do.

| Figure | Before | After |
|---|---|---|
| chain of 10 pure blocks (`add`, `multiply`), one number per sample | 123 800 samples/s; 16.8 µs CPU and 90 allocations (4 960 B) per sample | 305 900 samples/s; 6.7 µs, 1.0 allocation (24–50 B) |
| one `add` whose output has 16 edges, each into an `abs` | 53 500 samples/s; 64.6 µs, 121 allocations (6 580 B) | 196 900 samples/s; 16.6 µs, 1.0 allocation (24–234 B) |
| one `expression` (rhai, `x.v * 2.0 + 1.0`) | 991 700 samples/s; 1.00 µs, 15 allocations (1 234 B) | 1 103 000 samples/s; 0.97 µs, 11 allocations (897 B) |
| a 1000-row table of 3 columns through 3 `table_sort` | 375 tables/s; 2 695 µs, 97 190 allocations (12.0 MB) per table | 523 tables/s; 1 930 µs, 60 100 allocations (8.25 MB); two runs, load 11 |
| `throughput`, `flow/per_hop` (`scale`, `add`; one run) | 6.0 allocations, 425 B per sample and hop | 0.002 allocations, 0.3 B |
| `throughput`, `flow/table/per_hop` (10 000 rows as lists, `table_sort`; one run) | 140 000 allocations, 40.6 MB | 80 000 allocations, 27.1 MB |
| `throughput`, 10 000-row table through 3 `table_sort` (one run, load 6–10) | lossless at 20 tables/s | lossless at 50 tables/s, the top of the ladder |

The one allocation left per sample in the first two rows is the test's own
push into the first inbox (a port name given as text, as a source's
`inject` gives it).

Where the copies were, per block and sample, and what changed (no change of
a sample, of the order of samples on an edge, of the `start`/`constant`
marks, of `watch` or of the counters; `spec/` did not change):

- `runtime.rs`: an inbox kept the input's name as a `String` made for every
  sample. An edge now holds the name once (`Arc<str>`) and every sample
  pushed there shares it. A name given as text (`Inbox::push_now`: a
  source's `inject`, `~act/trigger`) is still copied once.
- `runtime.rs`: `route` copied the sample for every edge and dropped the
  original. The last edge of an output now takes the sample itself, so an
  output with one edge copies nothing: one deep copy less per table and hop.
  The edges are served in the same order (`route_keeps_the_order_of_edges_and_samples`).
- `runtime.rs`: the list of what a call emitted was allocated for every
  call; a node task now keeps one and `route` empties it.
- `nodes.rs`: `Out::emit` copied the output's name for every sample. An
  output is named in the code: `Out` holds `Cow<'static, str>` (`PortName`),
  and only a name made while the flow runs (`router`'s `out.<name>`, an
  input's echo, a `wasm` node's outputs) is owned.
- `blocks.rs`: a block copied the input's name three times for every sample
  (the name, the key of `seen`, the key of `values` or `params`) and the
  output's name once (the key of `sent`). Each slot is now found by the name
  and its key is made only for the first sample (`put`). `add`, `subtract`,
  `multiply`, `divide`, `max`, `min` read their inputs in place instead of
  copying all of them into a list and the numbers into a second one.
- `nodes.rs`: `expression` copied the input's name twice per sample.
- `blocks/table.rs`, `blocks/tables.rs`: a table block parsed its input
  into rows (one copy, needed: the block keeps its input) and then copied
  every row again into the output value. `Table::into_value` moves a row
  that holds exactly the table's columns (`into_value_is_to_value`). The
  parser copied every key of every row to ask whether the column was
  known; it now copies a key only for a new column.
- test `a_number_through_ten_blocks_allocates_next_to_nothing`
  (`tests/copies.rs`, runs with the other tests): under 3 allocations per
  sample through 10 blocks.

Dropped: nothing. Each change was measured alone or with its neighbours in
the same file, and each took at least one allocation of the nine per block
and sample, or a copy of a table per block.

Not done:

- a table is still copied four times per block: the parse of the input the
  block keeps, the last value sent per output (`sent`, for "send only when
  it differs"), and the last sample of the input and of the output in the
  probe (`watch` keeps them with no watch open, spec 06 0.2.18). An output
  with n edges adds n − 1. All of them need a payload that is shared
  (`Arc`, copy on write), and `Msg.v` is a `wyrm_core::Value`, read in
  about 60 places of the engine and 120 of its tests: a slice of its own.
  Expected from it: one copy per table and block instead of four. Done
  (issue #160, `perf/flow-table-payload`, below);
- rhai: 11 allocations per call are left (the variables' map and scope, the
  `state` map boxed and read back, the evaluation itself). A value that is a
  map or a list is converted to `Dynamic` and back on every call; a scope
  kept between calls was not tried. Done (issue #160 item 2,
  `perf/flow-rhai-calls`, below);
- the per-row scripts of `table_filter` and the other row blocks (a row
  converted to a rhai map per row; the copy of the row is gone,
  `perf/flow-rhai-calls`, below) and `flow/table/filter_sum`, which still
  loses tables to its 100 ms script budget;
- what is left of a hop, about 0.7 µs of CPU per sample, was not profiled.
  It is not an allocation. In the code of a hop: a wake-up of the next
  node's task, the probe's lock and compare twice per call, a clock read for
  `last_sample_t`;
- the sources and the sinks (`subscribe`, `publish` and its encode, the
  commands) are not in this measurement;
- the reference board and a quiet machine.

**Done: the gateway's value frames (2026-11-21, `perf/gateway`).** What one
value frame costs the gateway itself was not measured apart:
`perf_f_gateway` puts it through a broker, a session and real sockets.
`tests/frame_path.rs` (`wyrm-gateway`, feature `testkit`, dev only) runs the
value path of one `subscribe` with no socket and no session: the client's
value stream fed by hand with the gateway's own read filter in its callback
(`wyrm_client::testkit::value_stream_filtered`), the pump, the connection's
queue, the writer task and a sink that counts frames and flushes. The
measuring commit (`f0a9350e`) fed a stream with no filter, so its whole path
held one of the two rights checks (1 238 ns, 26 allocations per frame); the
"Before" column below has the filter in it, as a socket has.

*Cause, per frame.*

- The frame was built as a `Value` tree (maps with owned keys, the node key
  copied) and encoded from it: 22 allocations, 655 ns.
- The rights check made the user's own key with `as_own` (a copy of the
  downstream site's name, a copy of the key) and `format!("{own}/~val")`:
  3 allocations, 160–180 ns. It ran twice: in the stream's filter and again
  in the pump before the frame was queued.
- The writer `send`-ed each frame: one flush, on a socket one write, per
  frame.

*The change* (`crates/wyrm-gateway/src/ws.rs`, `lib.rs`):

- `value_frame` writes `{id, event: {q, t, v, key, qual?, type}}` straight
  into one buffer, in canonical key order, and the frame goes to the queue
  as bytes (`Out::Bytes`). Test `value_frames_are_the_bytes_of_the_value_model`:
  the bytes are those of the old `Value` path for null, bools, integers at
  every CBOR width edge, floats that shorten to f16/f32 and plain f64, −0.0,
  NaN, ±inf, empty and long and non-ASCII strings, bytes, arrays, maps with
  keys of mixed length, nested values; every quality; ids and times at the
  width edges; keys of 23, 24, 255, 256 bytes and non-ASCII; with and
  without `qual`; `removed`.
- `Gateway::as_own_into` writes the own key into the caller's buffer and
  matches the downstream site under the read lock with no copy; `may_read`
  takes the buffer. The filter keeps one per Zenoh receive thread, the pump
  one per stream. Test `rights_check_gives_the_old_verdicts`: the verdicts
  of the `format!` check and the key of `as_own`, for own and downstream
  keys, `wy/edge2/…` beside the downstream site `edge` (a whole segment,
  not a prefix), other sites, `*` and `**` grants, a narrow deny before a
  broad allow, no grants.
- The check runs once per frame and per key: in the stream's filter, before
  the value takes room in the buffer (as before). The pump checks a value
  again only when the connection's grants (a `watch` receiver made before
  the filter, `has_changed`) or the downstream sites (`Gateway::sites_gen`,
  bumped under the write lock when the list changes) changed after the
  stream began; from then on it checks every value to the end of the
  stream. A value that waited in the buffer across a revocation is still
  dropped. Test `values_that_waited_across_a_change_of_rights_are_checked_again`
  (`frame_path.rs`, runs with the other tests; it fails with the pump's
  check taken out).
- The writer feeds every frame already in the queue (at most 256, or until
  64 KiB) to the transport and flushes once. A frame alone in the queue is
  flushed at once: no timer, no added wait. A close still goes after the
  frames queued before it. Tests `the_writer_flushes_once_per_batch`,
  `a_lone_frame_is_flushed_at_once`.

*Figures.* `perf_frame_path`, M4 Max, release, the same hour, other agents'
builds running (load in the header; rough). Allocations of the last row
include the producer's samples.

| Figure | Before (load 16 → 25) | After (two runs: load 14 → 9, then 7 → 4) |
|---|---|---|
| value event → frame bytes | 654 ns, 22 allocations (2 155 B) | 59.9 ns; 63.2 ns; 1 allocation (128 B) |
| one rights check | 181 ns, 3 allocations (127 B); 2 per frame | 88.0 ns; 92.5 ns; 0 allocations; 1 per frame |
| the client's stream alone (not changed) | 161 ns, 1 allocation | 165 ns; 236 ns; 1 allocation |
| whole path, one thread, 1000 keys | 1 436 ns, 29 allocations (2 449 B); 1.0 flush per frame | 457 ns; 555 ns; 2 allocations (167 B); 0.008 flushes per frame |
| 10 connections × 1000 points × 10 Hz, 2 workers | 100k frames/s; 71.2 % CPU (68.8 % without the producer); 36 allocations (2 699 B) per sample; RSS 153 MiB; 1.0 flush per frame | 100k frames/s; 24.5 % CPU (22.0 %); 18.8 % (16.3 %); 9 allocations (409 B); RSS 133 / 125 MiB; 0.171 / 0.144 flushes per frame |

With real sockets, `perf_f_gateway` (a broker with the embedded mock, 10
WebSocket clients × 1000 points × 10 Hz; latency = arrival − the sample's
time), one run each, `origin/main` `d3d6309e` against this branch:

| Figure | Before (load 17 → 13) | After (load 31 → 21) |
|---|---|---|
| frames per second | 99 967 | 99 943 |
| latency p50 / p95 / p99 | 4.01 / 6.05 / 6.79 ms | 0.55 / 1.42 / 2.38 ms |
| CPU of the whole process (broker, mock, clients) | 65.2 % | 45.8 % |
| RSS | 90.3 MiB | 78.5 MiB |
| samples lost | 331 of 1 000 331 | 570 of 1 000 570 |

The losses are the samples of the last tick at the window's edge in both
runs (as in the first figures), not the batching. The After run had the
higher load.

Not done:

- one allocation per frame is left: the frame's own buffer, which the
  socket takes as `Bytes`. A pool would need the transport to hand the
  buffers back. **Reviewed for #167 (2026-11-30): not done.** The buffer
  moves into `Message::Binary` without a copy, and the MCP pipe takes the
  same `Vec`; a reused buffer would cost a copy per frame instead of an
  allocation, and a shared `BytesMut` split per frame would change the
  queue's type on both transports for one small allocation;
- the client's stream (165 ns and 1 allocation per value: the node key
  copied out of the Zenoh sample) is the client's. **Reviewed for #167:
  not done.** The key is `ValEvent`'s public `String`, read by every
  consumer (historian, flows, portable links, FFI, gateway); sharing it
  (an `Arc<str>` per key of a stream) changes that type in all of them
  for one short allocation;
- the other frames of a connection (`list` events, answers) are still built
  as `Value` trees: they are not per sample. **Reviewed for #167: not
  done**, as it is not contained: a `list` frame carries the `~meta` of
  every child as bytes inside a `Value` map, and its writer would be a
  second encoder of the `Child` shapes for frames that come once per
  change, not per sample;
- the pump checks every value again to the end of a stream once the
  connection's grants changed (#167, 2026-11-30: a change of the downstream
  sites now counts only for a stream of a downstream site's keys). A reset
  is not sound: the filter decides before the client buffers a value, so a
  value checked with the old grants can be pushed after the pump saw the
  buffer empty, and the stream tells nobody when the last such value is
  in. Grants change per connection and rarely;
- the reference board and a quiet machine (moved to #235).

**Done: a shared payload for tables (2026-11-22, `perf/flow-table-payload`,
issue #160 items 1 and 3).** A table (or any list or map) that went from
block to block was copied four times per block and once more per extra edge
(above). `Msg.v` is now a `wyrm_flow::payload::Payload`: a list or a map
behind an `Arc`, any other value in place. A number stays in place because
sharing it would cost one allocation per sample, and copying it costs none.
Reads go through `Deref` to `Value`. `make_mut` copies a shared value before
a change. `into_value` moves the value out when nobody else holds it, and
copies it otherwise. Equality compares the values with no pointer shortcut,
so a table with a NaN cell is still "different" to "send only when it
differs", as before.

What holds the payload instead of a copy: the edges of one output
(`route`), the probe's last sample per port (`watch`), a block's last input
per port (`values`), its last value per output (`sent`), `prev`/`held` of
`changed`, the edge blocks, `debounce` and `throttle`, the last sample of
`subscribe`/`liveliness`, and the `trigger` of the command and reader
blocks. A block that passes its input on (`hub`, `select`, `router`,
`sample_and_hold`, `debounce`, `throttle`) sends it shared. Left as copies,
where a block really makes a value of its own: a table block parses its
input into rows (the one copy per block), a parameter taken from a port, the
input of `invoke`/`set` and its `args`, the rows of `table_recorder`, and
what a sink encodes. A map sample (an event, a table a block made) costs
one allocation more (the `Arc`). No sample, order, mark, watch record or
counter changes; `spec/` did not change.

Measurement: `tests/copies.rs` as before, with three new lines.
`flow/copies/table_copy` gives what one `Value::clone` of the test table
allocates (5 008 allocations, 675 kB). `hub3` puts the table through 3
`hub`s. `table_fanout4` puts it through one `table_sort` whose output has 4
edges into `hub`s. Each table line gives `copies` = its allocations per
table over one clone. The check now writes its `PERF` line to stderr past
the test harness's capture, so a passing `cargo test` shows the
allocations in the CI log (issue #160 item 3).

M4 Max, release, 2026-11-22. `copies`: the binaries of the base
(`origin/main` with the new measurement only) and of the change were run in
turn, three times each, load 15–29 (other agents' builds); the table gives
the median of the three. Allocations and copies did not move between runs;
rates and CPU did. `throughput`: one run each, load 9–13, and the two
session chains again one after the other at load 5–11.

| Figure | Before | After |
|---|---|---|
| chain of 10 pure blocks (`add`, `multiply`), one number per sample | 392 800 samples/s; 5.3 µs CPU and 1.0 allocation per sample | 422 400 samples/s; 4.9 µs, 1.0 allocation |
| one `add` whose output has 16 edges, each into an `abs` | 309 100 samples/s; 11.6 µs, 1.0 allocation | 380 700 samples/s; 9.5 µs, 1.0 allocation |
| one `expression` (rhai) | 1 119 000 samples/s; 0.95 µs, 11 allocations | 1 117 000 samples/s; 0.94 µs, 11 allocations |
| a 1000-row table of 3 columns through 3 `table_sort` | 532 tables/s; 1 901 µs CPU, 60 148 allocations (8.25 MB) per table; **12.0 copies** | 1 160 tables/s; 869 µs, 15 079 allocations (2.17 MB); **3.0 copies** |
| the same table through 3 `hub`s | 720 tables/s; 1 398 µs, 60 124 allocations (8.11 MB); **12.0 copies** | 17 590 tables/s; 59.6 µs, 19 allocations (2.1 kB); **0.004 copies** |
| the same table through one `table_sort` with 4 edges into `hub`s | 73.6 tables/s; 52 961 µs, 115 238 allocations (15.6 MB); **23.0 copies** | 1 670 tables/s; 962 µs, 5 051 allocations (0.73 MB); **1.0 copy** |
| `throughput`, `flow/table/per_hop` (10 000 rows, one `table_sort` hop) | 80 037 allocations, 27.1 MB | 20 020 allocations, 7.13 MB |
| `throughput`, 10 000-row table through 1 / 3 `table_sort` | 170 144 / 330 218 allocations (40.3 / 94.5 MB) per table; at 50 tables/s p50 9.3 / 1 477 ms, RSS 107 / 856 MiB; lossless at 50 / 50 tables/s | 100 116 / 140 156 allocations (25.1 / 39.4 MB); at 50 tables/s p50 5.2 / 7.4 ms, RSS 74 / 89 MiB; lossless at 50 / 50 tables/s (the top of the ladder) |
| `throughput`, `table_filter` (rhai per row) + `table_aggregate` | 560 324 allocations per table; 4 of 8 tables lost at 2/s | 440 244 allocations; 4 of 8 lost at 2/s (the script budget, not copies) |
| `throughput`, session chains of 3 / 9 hops, 1000 keys, inbox 65 536 (no change expected: a number is not shared) | lossless at 100 000 / 100 000 samples/s (one of two runs: 100 000 / 50 000); 44 allocations per sample (the session's); `flow/per_hop` 0.003 allocations | lossless at 100 000 / 100 000 samples/s (one of two runs, at load 12: 10 000 for both); 44 allocations; `flow/per_hop` 0.001 (both per-hop figures are noise) |

Per table block and table: 4 copies before (the parse, `sent`, the probe's
input and output slots) and 1 after (the parse); per extra edge 1 before
and 0 after. A block that passes the table on copies nothing. The numbers'
rows did not change: a number was never shared, and the rates are within
the load's noise (an earlier run of the change at load 28–30 gave 249 000
samples/s for the chain of 10, a run of the base at load 23 gave 273 000).
The hubs' 19 allocations per table are mostly their `on_change` event maps
(about 5 each, the `Arc` included) and the test's own push.

New checks that run with the other tests: `a_table_through_three_hubs_is_not_copied`
(under a tenth of one copy per table; it prints `flow/copies/check_hub3`),
`a_table_on_two_edges_reaches_a_sort_and_a_hub_as_it_came` (one table on
two edges, into `table_sort` and into a `hub`, in both edge orders: the
hub's output and every input slot hold the table as it came, the sort's
output is sorted), `the_edges_share_a_table_and_a_change_stays_on_its_edge`
(`runtime.rs`: both edges hold one table, `make_mut` on one leaves the
other as sent) and the `Payload` unit tests. The existing tests changed
only where they read `Msg.v` as a `Value` (`.get()`, `.into_value()`,
`&*`); no expected value changed.

Not done:

- the parse of a table block's input into rows (one copy per table block).
  A block that reads the table in place would remove it, block by block;
- the probe still compares a port's new sample with its last one, and a
  block its output with the last sent: a deep compare of two tables when
  they are equal (no allocation; the CPU of a walk over the table);
- a text and bytes are not shared: a long text sent on many edges is copied
  per edge, as before;
- rhai (issue #160 item 2; done, below), the reference board and a quiet
  machine.

**Done: no allocation per rhai call (2026-11-25, `perf/flow-rhai-calls`,
issue #160 items 2 and 4).** A script block (`expression`, `filter`, the
per-row scripts of `table_filter`, `table_remove_rows`, `table_update_rows`
and `table_map_columns`) made everything for a call anew: the list of
variables with a name each, a rhai `Scope`, the `state` map boxed into the
scope and read back, and for a table block a copy of the row before it was
converted. 11 allocations per call were left after the flow copies (above).

What changed (`crates/wyrm-flow/src/script.rs`, `nodes.rs`,
`blocks/tables.rs`):

- `script::Vars` holds the rhai `Scope` of a block between its calls: the
  declared names in their order, then `state`. The caller gives every
  variable its value before a call (`Vars::var`), and `eval` rolls the scope
  back after it (`settle`): what the script declared is gone, also when the
  call failed, and `state` is a plain map again. Nothing of one call reaches
  the next but `state`, as when every call had a scope of its own.
- an input of `expression` is the map `{age_ms, q, t, v}`: `script::set_map`
  writes the new values into the map the call before left in the scope when
  it still is a plain map of exactly these keys, and makes a new one
  otherwise (a script may have changed it, or a closure may hold it).
- a table row goes into the script from the parsed row itself (`set_map`
  over its keys and cells), with no copy of the row first; rows of the same
  columns use one map for the whole table. The rows of one table share
  `state`; it is emptied before the first row and after the last.
- `from_dynamic` reads a list or a map in place instead of copying it before
  its items are converted.
- `table_filter` and `table_remove_rows` move the rows they keep out of the
  parsed table instead of copying them.

No sample, order, mark, error text or counter changes; `spec/` did not
change.

Measurement: `tests/script_calls.rs` (new): a node built by `nodes::build`
and its `input` called on the test's thread, the counting allocator, the
samples built before the round; test `stages` measures the same steps on
rhai itself. M4 Max, release, 2026-11-24, the median of 3 runs of each
binary, load 13–22 (other agents' builds; rough). The allocation counts do
not move with the load; the times do and are to be taken again on a quiet
machine.

| Figure | Before | After |
|---|---|---|
| `expression` (`x.v * 2.0 + 1.0`), one call | 10 allocations, 741 ns | 0 allocations, 465 ns |
| `expression` over three inputs (`a.v + b.v * c.v`), one call | 18 allocations, 1 241 ns | 0 allocations, 751 ns |
| `expression` that counts in `state`, one call | 11 allocations, 1 075 ns | 0 allocations, 772 ns |
| `filter` (`v > 10.0`), one call | 12 allocations, 458 ns | 0 allocations, 270 ns |
| `table_filter` (`row.v > 600.0`), a 10 000-row table of 3 cells | 276 035 allocations, 11.4 ms per table | 60 024 allocations, 7.1 ms |
| `table_map_columns` (one computed column, the columns kept), the same table | 310 031 allocations, 12.5 ms per table | 120 031 allocations, 8.2 ms |

What is left per row of a table block is not the script's: the parse of the
block's input into rows (5 allocations per row of 3 cells: the row's map
and its keys), a text cell copied into the script and back, and for
`table_map_columns` the output row.

Checks that run with the other tests: `a_script_call_allocates_nothing`
(`tests/script_calls.rs`; it writes its `PERF` lines `flow/script/check*`
to stderr past the harness's capture, so a passing run shows the figures
in the CI log), `a_block_keeps_nothing_of_a_call_but_state` and
`a_table_script_keeps_nothing_of_a_row_but_state` (the same file: a
variable a script declared, a change of its input's map, a call that
failed or ran out of operations, a table whose last row has one more cell),
and in `script.rs` `a_variable_of_one_call_is_not_seen_by_the_next` and
`a_call_that_fails_leaves_nothing_behind` with their neighbours.

Issue #160 item 4: `expansion_bombs_are_refused_quickly` had a 50 ms
wall-clock bound that failed on a loaded machine. It is now
`expansion_bombs_are_refused_after_bounded_work` in a test binary of its
own (`tests/expansion_bombs.rs`) and judges the refusal by what it
allocates, which does not move with the load.

Not done, by design:

- the parse of a table block's input into rows (5 allocations per row): a
  block that reads the table in place would remove it, block by block;
- text cells are not shared between the table and the script: a text is
  copied in and, when it is the result, out;
- `flow/table/filter_sum` and its 100 ms script budget were not measured
  again;
- the times on a quiet machine and the reference board.

**Follow-ups of #202 (2026-11-30, issue #160).** Done: a script block lets
go of its inputs after every call (decided by the owner): an input that is a
map keeps its keys with `()` for each value, so the next call writes into it
with no allocation, and any other input is `()` (`script::Vars::release`;
before, `filter` held the whole last `v` and a table block its last row
until the next call). A script with a top-level `let` beside `state` costs
no copy of `state` any more: `settle` moves the last `state` back into its
place instead of reading a copy of the map (3 allocations per call before,
0 after; check `flow/script/check_let` in `a_script_call_allocates_nothing`).
`invoke`/`set` keep the last sample on `in` shared (`Payload`) and copy it
only when a run sends it; `if`, `case`, `concat`, `trace` and the
statistics read their inputs in place, and so do the table blocks'
statistics (`average` … `mode` of `tables::aggregate`) their cells. `Payload::clone_from` writes a text or bytes into the buffer the
slot holds. Still not done, and not contained in a change of their own:

- the parse of a table block's input (5 allocations per row): `Table` owns
  its rows, so reading the input in place needs a borrowed table through
  every table block;
- a text cell shared with a script: `Value::Str` owns a `String` and a rhai
  string is its own `ImmutableString`, so sharing needs a shared text in
  `wyrm_core::Value`;
- the probe's row: `watch` builds each row as a `Value` (a copy of every
  port's sample, a table too, per row sent), since the row is what is
  encoded; and the whole-table compare of a probe slot and of a block's
  `sent` (no pointer shortcut: a NaN cell keeps a table "different").

Not covered yet:

- the reference board, a LAN between broker and clients, and a quiet
  machine;
- `fsync` counts (no OS counts them; the audit's are its batches);
- the historian's flush cost per row (its start and rate under 10 000
  watches are above);
- musl and its system allocator (audit item 6): the container images are
  not measured;
- the storage manager's own lock (item 2) apart from the subscribe that
  reads it, and process links (only embedded links are measured);
- the SDK value path and the log filter per event apart (items 11, 12 are
  seen only through the broker's CPU);
- the framework's five `~meta` puts per point (item 4 is measured on the raw
  layer only).

**The historian's store, before and after column blocks (ADR 0053,
2026-11-30; `tool/perf.sh history`).** Machine: Apple M4 Max (14 cores,
36 GB), macOS, NVMe, release build, load average 1.9–2.4 (`uptime`), OS cache
warm, p50 of one series. Data: 10 series × 30 days at 1 Hz = 25.9 M samples
(a sensor with two decimals), written in 10-minute batches and sealed as the
engine does. "Before" is the row store measured by the spike of 2026-11-29
(ADR 0053, Context); "after" is the built store with `MAX_OPEN` 40 and an
1.5 MiB cache per file.

| Machine | Build | Figure | Before (row store) | After (column blocks) | Date |
|---|---|---|---|---|---|
| M4 Max, load 2 | release | raw, 1 h (3 600 rows) | 0.28 ms | 0.16 ms, 137 allocations | 2026-11-30 |
| M4 Max, load 2 | release | raw, 1 day (86 400 rows) | 5.7 ms | 1.9 ms, 240 allocations (12.7 MB) | 2026-11-30 |
| M4 Max, load 2 | release | avg / 1 min, 1 day | 6.0 ms | 1.6 ms, 222 allocations | 2026-11-30 |
| M4 Max, load 2 | release | avg / 1 h, 7 days | 42 ms with 32 files open (173 ms with 4) | 0.17 ms, 1 890 allocations | 2026-11-30 |
| M4 Max, load 2 | release | avg / 1 h, 30 days | 179 ms with 32 files open (795 ms with 4) | 0.7–1.0 ms (0.69 and 1.03 in two runs), 9 084 allocations (456 KB); 510 ms with `MAX_OPEN` 4, 8 or 16 | 2026-11-30 |
| M4 Max, load 2 | release | `Store::open` with 30 / 365 day files (after Task 11, which keeps the pending days in `index.redb`) | 504 ms / 6 170 ms | 8.0 ms / 8.1 ms; a store without the table scans the day files once (606 ms / 7.1 s) | 2026-11-30 |
| M4 Max, load 2 | release | the same, first query after open | 366 ms (700 ms with 4) | 125 ms (`Store::open` with 30 day files 520 ms before it) | 2026-11-30 |
| M4 Max, load 2 | release | avg / 1 h, 365 days, one series | refused (`MAX_SCAN`, 31.5 M rows) | 6.3 s (8 760 rows; 365 day files opened at about 17 ms each, 733 000 allocations); not held open | 2026-11-30 |
| M4 Max, load 2 | release | write with sealing (batches of 10 min + `seal`) | not measured | 221 000 samples/s in all (368 435/s the write alone; sealing 47 s of 117 s) | 2026-11-30 |
| M4 Max, load 2 | release | one `seal` of `SEAL_BUDGET` (200 000 rows) | — | p50 87 ms, p95 110 ms (catch-up of an unsealed day); in steady state 6 000 rows per batch, at most 35 ms | 2026-11-30 |
| M4 Max, load 2 | release | disk, B per sample (allocated, `blocks() * 512`) | ≈ 94 (compacted) | 37.7 as the engine leaves it; 21.7 after redb compaction; stored: blocks 9.1, heads 0.14, journal 5.0, tail 0.01 | 2026-11-30 |
| M4 Max, load 2 | release | a sink far behind: `changes`, 5 000-row batches over sealed data | — | 5.0–6.2 M rows/s | 2026-11-30 |

`MAX_OPEN` decides the long reads: avg / 1 h over 30 days took 510–519 ms
with 4, 8 or 16 files open and 0.7–1.0 ms with 32 or 64. The sweep changed
the cache with `MAX_OPEN` (8, 8, 4, 2, 1 MiB for 4, 8, 16, 32, 64 files), so
the times follow `MAX_OPEN`; the cache alone was not varied. Opening one day
file costs about 17 ms, so a read over more day files than are held opens the
rest on every query. The 17 ms are not a redb repair but the syncs of a
writable handle (Task 11, same machine): the open writes and syncs the header
(about 4.2 ms), the drop commits the allocator state and closes the file (about
12.5 ms); a read-only handle opens in 0.03 ms. Open files × cache is at most 64 MiB (40 × 1.5 MiB = 60 MiB). Not
measured: the reference board (4-core ARM64, 2 GB), a LAN client.
Open: the disk use after the engine's seals is 37.7 B per sample, more than
the 13–15 B the ADR expected: redb keeps the pages of the tail and of the
unpacked journal that seal frees; compaction (21.7 B) is not done by the
broker today.

**Open items of the historian's store (ADR 0053, 2026-11-30).**

1. *Reads through read-only handles.* A 365-day avg / 1 h query takes about
   6.3 s because each of its 365 day files is opened and closed through a
   writable redb handle (about 17 ms of syncs). A read-only handle opens in
   0.03 ms. Not done: its shared file lock conflicts with a write or a seal of
   the same day, and it refuses a file that was not closed cleanly. Needs a
   rule for the day being written (read it through the open writable handle,
   read-only only for closed days).
2. *Compacting closed day files.* The allocated file is 37.7 B per sample as
   the engine leaves it and 21.7 B after a redb compaction (stored bytes about
   14 B): seal frees the pages of the tail and of the unpacked journal, and
   redb keeps them. The broker does not compact a day file once the day has
   ended and sealed; it should (once, off the write path).
3. *A sink far behind over many series* (final review I2, 2026-11-30, Apple
   M4 Max, release; `tests/read_cost.rs` `perf_changes_many_series`,
   `tests/seal_peak.rs` `perf_changes_peak`). 1000 series at 1 Hz, written
   time-major as the engine's flushes write them, sealed: catch-up from 0 in
   5 000-row batches reads 110 665 rows/s (110x ingest; on the board, about
   5x slower, about 22x). Nearly every row decodes its 900-row block (the
   per-call block cache holds about 72 blocks, the journal order is time
   first): 270 MB allocated and freed per call, a peak of 3.7 MiB live per
   call (the cache's caps: 65 536 decoded rows, 8 MiB of block bytes; one
   block larger than the caps is held alone). Above the ruling's 50x: no
   store-wide cache now. A cache must hold one block per series (32 MiB is
   about 770 blocks of 1 Hz), check each entry against the snapshot's bytes,
   and decode outside its lock.
4. *One span is sealed whole* (final review M7): peak heap of one seal 0.1
   MiB at 1 Hz, 1.7 MiB at 10 Hz, 11.2 MiB at 100 Hz, 102 MiB at 1 kHz
   (`tests/seal_peak.rs` `perf_seal_peak_per_span`). Documented maximum 100
   Hz per point; no limit in code.

### Reference board run (Raspberry Pi 4 Model B, 2026-12-02)

The first run of the measurements on ARM64 hardware (issue #235). Board:
Raspberry Pi 4 Model B Rev 1.1, Cortex-A72 4 × 1.5 GHz, **4 GB** (the
reference board has 2 GB), SD card (`mmcblk0`, ext4) for `data_dir` and the
WAL, Ubuntu 26.10, kernel 7.3.0-1004-raspi, glibc 2.44. Build: `main`
`d4b46e7e`, release profile, `aarch64-unknown-linux-gnu` in `rust:1.100-trixie`
(Docker, native arm64 on the build host), test binaries run on the board at
the target path they were built for. One test at a time, 20 s apart; load
average 0.3–1.3 before each, SoC 44–51 °C, no throttling. The musl figures
come from `deploy/docker/Dockerfile --target wyrmd` for `linux/arm64`.

`wyrmd` alone (no links of its own; the embedded scheduler, alarm, dql and
uplink as by default; loopback `tcp`, 60 s after the start):

| Build | File | Start → port listens | RSS at 60 s | CPU idle |
|---|---|---|---|---|
| glibc, dynamic | 70 458 560 B (67.2 MiB) | 0.20–0.36 s | 49.7 MiB | 0.3 % |
| musl, static (container image) | 67 902 120 B (64.8 MiB) | 0.34 s | 32.8 MiB | 0.4 % |

The broker (`crates/wyrmd/tests/perf.rs`; CPU = the whole process in % of one
core, 400 % = the four cores):

| Figure | Value |
|---|---|
| `perf_a_base` 1000 × 20 Hz | 20k/s, 18 lost of 200k; p50 / p95 / p99 2.14 / 3.38 / 4.62 ms; 115 % CPU; RSS 58.9 MiB |
| `perf_a_base` 1000 × 50 Hz | 50k/s, 0 lost; p50 / p95 / p99 2.00 / 3.19 / 4.15 ms; **271 % CPU** (68 % of the board; the target is < 50 %); RSS 70.8 MiB |
| `perf_b_wildcard` | `downstream/**` to its first event p50 / p99 0.62 / 3.46 ms; until every point came once p50 / p99 26.4 / 35.9 ms (366 subscribes); `wy/<site>/**` to its first event 4.6 ms |
| `perf_c_trace` 1000 × 20 Hz, mock at `trace` | p50 / p99 3.90 / 10.4 ms; 233 % CPU |
| `perf_d_historian` 10 000 × 2 Hz, All Data | mock start 17.5 s; `add_watch_path` p50 10.8 ms (watches 1–50), 16.8 ms (251–300, p99 160 ms); group start: first row 3.7 s, a row of every point 56.7 s; then **75 367 of 200 068 samples lost (38 %)**, 10 138 rows/s, 0 rows dropped, 226 % CPU, RSS 178 MiB |
| `perf_e_audit`, one caller | 502 records/s, 3.0 records per `fsync` (334 batches); 1 ms timer late p50 / p99 1.14 / 2.14 ms |
| `perf_e_audit`, 50 subjects | invoke p50 / p99 19.7 / 45.5 ms; 2 241 invokes/s; 2 196 records/s, 20 per `fsync`; 375 % CPU; timer late p50 / p99 4.6 / 34.5 ms |
| `perf_f_gateway` 10 WebSockets × 1000 × 10 Hz | 96.3k frames/s, 36 719 of 1M lost (3.7 %); p50 / p95 / p99 3.7 / 20.1 / 61.0 ms; 379 % CPU; RSS 131 MiB |
| `perf_g_fan_in` 1000 × 50 Hz + a raw callback session | 43.7k/s, **12.5 % lost**; p99 20.0 ms; 354 % CPU |
| `perf_g_fan_in` the same + `WyrmClient::subscribe` | 42.1k/s, **15.7 % lost**; p50 / p99 13.2 / 87.1 ms; 381 % CPU |

Parts without a session:

| Figure | Value |
|---|---|
| `perf_frame_path` rights check | 719 ns, 0 allocations |
| `perf_frame_path` the client's stream alone | 1 784 ns, 1 allocation |
| `perf_frame_path` whole path, one thread | 3 970 ns, 2 allocations (167 B), 0.008 flushes per frame |
| `perf_frame_path` 10 × 1000 × 10 Hz, 2 workers | 100k frames/s, 142 % CPU (118 % without the producer), 9 allocations (409 B) per sample, RSS 124 MiB, 0.386 flushes per frame |
| `perf_stored_read` one thread / task | 2 248 ns per reply; 300 reads of 1000 replies p50 / p99 2.90 / 3.70 ms, 2.99 ms CPU per read |
| `perf_stored_read` chunk under the lock | p50 / p99 76 / 113 µs; at overflow 891 / 981 µs |
| `perf_fan_in_stream` 50k/s | p50 / p99 9 / 34 µs, 0 dropped, stream 29.3 % CPU |
| `flow/copies` chain10 / fanout16 / rhai | 47.8k / 73.7k / 96.8k samples/s; 31.8 / 52.9 / 11.2 µs CPU per sample; 1 allocation |
| `flow/copies` table3 / hub3 / table_fanout4 (1000 rows) | 93.8 / 1 094 / 200 tables/s; copies 3.0 / 0.004 / 1.0 |
| `flow/script` expression3 / state / filter | 9.0 / 9.6 / 4.4 µs per call, 0 allocations |
| `flow/script` table_filter / table_map / table_sort (10 000 rows) | 97.5 / 124 / 58.9 ms per table |
| `flow/script/stage` eval alone | 1.38 µs |
| flow chain 3 hops, 1000 keys | lossless at 50k/s (q64), 100k/s offered with q65536: 47k/s out, 0 lost; 9 hops lossless at 20k/s |
| flow table sort, 10 000 rows | lossless at 20 tables/s; at 50/s 136 of 200 lost and RSS up to **739 MiB** |
| flow `table_filter` + `table_aggregate`, 10 000 rows | **no lossless rate**: 4 of 8 lost at 2/s, 2 error outputs (the script budget: one table takes 97 ms of rhai on this core) |

`wyr bench` (`main` `d4b46e7e`; broker `site: pi`, mock 1000 points flat at 10
Hz = 10k samples/s):

| Where the client runs | `list` of 1000 children p50 / p95 / p99 | `subscribe` all 1000 points p50 / p99 | `subscribe` one point p50 / p95 / p99 |
|---|---|---|---|
| on the board (loopback `tcp`) | 7.8 / 9.2 / 9.5 ms | 3.5 / 6.8 ms | 0.64 / 0.73 / 2.6 ms |
| Mac over the home LAN (Wi-Fi on the Mac side, ping avg 10 ms, max 76 ms; Mac load 120–188 from other work; clocks NTP only) — rough | 16.2 / 21.5 / 103 ms | 10.7 / 99.5 ms | 9.8 / 115 / 117 ms |

What this run shows against the iteration 1 targets: `list` of 1000 < 50 ms
holds on the board and over the LAN at p95; 50k samples/s needs 68 % of the
four cores (target < 50 %); a one-point `subscribe` has p99 2.6 ms on the
board itself with the broker at 10k/s (target < 2 ms over a LAN). The LAN
figures above are not a fair test of the target: repeat with a wired client
on a quiet host.

Found by this run, not fixed; tracked in issue #254, the owner's priority 1
(2026-12-02):

- The historian with All Data on 10 000 points at 2 Hz loses 38 % of the
  samples on this board.
- A second fan-in session at 50k/s loses 12–16 %.
- A 10 000-row `table_filter` runs 97 ms of rhai per table on a Cortex-A72,
  past the script budget, so the flow gives error outputs at 2 tables/s;
  issue #227 (Cortex-A7) will be slower still.
- A table backlog grows the flow's RSS to 739 MiB at 50 tables/s: too much
  for a 2 GB board.

Two of these readings were wrong, found while fixing them (below): the
`filter_sum` losses and error outputs were the test's, and the rhai part of
a 10 000-row `table_filter` is about 38 ms, not 97 ms.

### Reference board after the fixes of #254 (2026-12-03)

The same board, conditions and commands as the run above (one test at a
time, 20 s apart, load average 0.1–1.3 before each, SoC 34–40 °C). Build:
`main` `96155a75` plus the test fixes of the commit that adds this section,
glibc in `rust:1.100-trixie`, musl as `deploy/docker` builds it. Before =
`d4b46e7e`.

**Where the CPU went.** `perf` on the board (`linux-tools-raspi`) with a
build that keeps its symbols, the broker alone with the mock at 1000 × 50 Hz
and one `wyr bench sub` on the board: the router's memory storage on
`wy/**/~val` (`StorageService::process_sample`, `MemoryStorage::put`, its
replication log) with its share of `malloc`, routing and atomic reference
counts (about 14 % of the samples in `__aarch64_ldadd8_*`/`cas*`: the A72 has
no LSE atomics). The same broker with no `~val` storage took 64 % of a core
instead of 172 %. An M4 Max shows no difference (34 % against 36 % in
`perf_a_base`), so only the board can judge this class of change. Fix: the
owners of values answer their reads and the storage keeps raw puts only
(ADR 0054, spec 0.2.40). The samples "lost" in the first run were mostly
ticks the mock skipped under that load: the perf lines now split `lost` into
`not_made` (ticks the mock skipped) and `lost_on_way` (made, not received).

The broker alone (as above: one subscriber on the board, 10 s of
`/proc/<pid>`; CPU = user + system in % of one core; context switches of all
threads):

| Build | CPU | Samples made | Subscriber p99 | Switches vol. / invol. per s | RSS |
|---|---|---|---|---|---|
| glibc, before | 169–174 % | 49 987/s | 18.7–38.9 ms | 12 800–14 400 / 5 600–6 800 | 53.6 MiB |
| glibc + `MALLOC_ARENA_MAX=2`, before | 182 % | 49 880/s | 37.3 ms | 14 300 / 6 400 | 45.5 MiB |
| musl (the shipped build), before | 206–207 % | **31 161–32 555/s** | 6.5–12.8 ms | 15 700–16 200 / 5 700–6 000 | 37.9 MiB |
| musl + mimalloc (experiment, not kept), before | 205 % | 44 342/s | 27.5 ms | 14 900 / 6 800 | 91.0 MiB |
| **glibc, after** | **66 %** | 49 987/s | 11.4 ms | 375 / 774 | 55.0 MiB |
| **musl, after** | **113 %** | 49 979/s | 13.0 ms | 495 / 2 350 | 38.3 MiB |

The musl build keeps up at 50k/s now; it still takes about 1.7 times the CPU
of the glibc build (system time 31 % against 10 %), which stays open.

The perf tests (`crates/wyrmd/tests/perf.rs`, CPU of the whole test process
with its in-process client):

| Figure | Before | After |
|---|---|---|
| `perf_a_base` 1000 × 50 Hz | 271 % CPU, 0 lost, p99 4.15 ms | **143 %** (36 % of the board; target < 50 %), 45 lost (`not_made` 1000 of one skipped tick at the window's edge), p99 5.37 ms |
| `perf_a_base` 1000 × 20 Hz | 115 %, p99 4.62 ms | 60.8 %, p99 5.98 ms |
| `perf_b_wildcard` subscribe loop at 20k/s | 331 %, 4 471 lost, p99 13.6 ms | 271 %, 616 lost (one skipped tick), p99 8.1 ms |
| `perf_b_wildcard` to the first event / until every point came | p50 / p99 0.62 / 3.46 ms; 26.4 / 35.9 ms | 1.03 / 14.4 ms; 24.5 / 32.1 ms (the link answers the read now) |
| `perf_c_trace` 1000 × 20 Hz at `trace` | 233 %, p50 / p99 3.90 / 10.4 ms | 125 %, 8.92 / 15.9 ms |
| `perf_d_historian` 10 000 × 2 Hz, All Data | **38 % lost**, 10 138 rows/s, 226 %, RSS 178 MiB | **40 of 200 040 lost (0.02 %)**, 17 876 rows/s, 0 dropped, 242 %, RSS 176 MiB |
| `perf_d_historian` `add_watch_path` 251–300 | p50 / p99 16.8 / 160 ms | 14.1 / 24.8 ms |
| `perf_d_historian` group start | first row 3.7 s, every point 56.7 s | 55.1 s, 56.7 s (unchanged: still open) |
| `perf_f_gateway` 10 × 1000 × 10 Hz | **3.7 % lost**, p50 / p99 3.7 / 61.0 ms, 379 % | **151 of 1M lost (0.015 %; 67 on the way)**, 6.1 / 29.4 ms, 273 % |
| `perf_g_fan_in` second session, raw callback | **12.5 % lost**, 354 % | **0 lost**, 271 % |
| `perf_g_fan_in` second session, `WyrmClient::subscribe` | **15.7 % lost**, p99 87.1 ms, 381 % | **0 lost**, p99 20.2 ms, 325 %, `dropped` 0 |
| `perf_e_audit` | 502 records/s; × 50: 2 196/s | 553/s; × 50: 2 247/s |

Flows with tables (`wyrm-flow` `throughput` and `script_calls`):

| Figure | Before | After |
|---|---|---|
| `flow/table/filter_sum` | "no lossless rate", 2 error outputs | lossless at 10 tables/s, 0 errors (the test fix: tables 2k-1 and 2k had one sum, and the null on `error` after a table that passed was counted as an error) |
| `flow/table/sort3` | lossless at 20/s; at 50/s 136 of 200 lost, RSS **739 MiB** | lossless at 10/s; at 20/s 15 of 80 lost (the queue's 16 MiB, spec 06 0.2.39, drops what it would have held), RSS at most 383 MiB in that test and 460 MiB over the whole test process |
| `flow/table/sort1` | lossless at 20/s; at 50/s RSS 525 MiB | lossless at 20/s; at 50/s RSS 261 MiB |
| `flow/script/table_filter` / `table_sort` (10 000 rows) | 97.5 / 58.9 ms per table | 96.8 / 58.8 ms: `table_sort` has no script, so its 59 ms are the table's own cost; the rhai rows of `table_filter` are about 38 ms, within the 100 ms budget (most of `table_sort` was the sort itself, see below) |

`flow/copies` broke after the queue's byte bound (its rounds put 200 tables
into one queue at once) and now puts tables in a window of 16, waiting with
`yield_now` (a timer would add allocations to the figure it measures; the
spin adds CPU to `cpu_us` of the table cases). Measured again on the M4 Max
only: allocations per sample as before (`hub3` 19, `table_fanout4` 5 051).

Left open in #254: the LAN `subscribe` p99 (needs a wired client on a quiet
host); the glibc build's idle RSS (49.7 against 32.8 MiB; `MALLOC_ARENA_MAX=2`
saves about 8 MiB under load; closed 2026-12-22, see below); the musl build's
extra CPU; the historian's group start (57 s for 10 000 watches); the 59 ms that parsing and writing a
10 000-row table costs on this core.

**The shipped glibc build's memory (2026-12-22, Pi 4B).** The static glibc
binary of the release workflow (0.4.1, aarch64, ADR 0055), a broker of its own
per row, read from `smaps_rollup` 40 s after the start, one run each:

| Allocator setting | Idle: RSS / private | Mock 1000 points × 5 Hz: RSS / private |
|---|---|---|
| none (as shipped) | 35.8 / 5.6 MiB | 40.0 / 9.3 MiB |
| `MALLOC_ARENA_MAX=1` | 35.2 / 5.0 MiB | 39.6 / 8.9 MiB |
| `MALLOC_ARENA_MAX=2` | 35.2 / 5.0 MiB | 40.0 / 9.3 MiB |
| arenas 2, trim and mmap thresholds 128 KiB, no top pad | 35.2 / 4.9 MiB | 39.6 / 8.9 MiB |

About 30 MiB of the RSS are pages of the binary itself, which the kernel can
drop; the heap is 5 to 9 MiB. No allocator setting saves more than 0.7 MiB, so
none is set. The 49.7 MiB of the first run were another build (native, linked
dynamically). Not measured here: 50k samples/s, where two arenas saved 8 MiB
on that build.

That 59 ms was mostly the sort, not the parse (2026-12-03, a profile on the
M4 Max: about 65 % in `sort_rows`, which read and converted both cells of a
pair at each comparison). `table_sort` now reads each row's key once
(`SortKey`: a number, a text or last), sorts `(key, index)` unstably with
the index as the last tie-break (the same order as the stable sort), then
moves the rows into that order. The rest is one copy of the rows: a table
block keeps its last input sample (`ins`, shared through `Payload`), so
`Table::from_value` copies each row (5 allocations for a row of 3 cells: the
map's node, 3 names, 1 text), and `into_value` moves those rows into the
output with no second copy.

| `script_calls`, 10 000 rows, Pi 4B, two alternated runs | Before | After |
|---|---|---|
| `table_sort` | 72.6 / 73.1 ms | 56.7 / 56.7 ms |
| `table_filter`, `table_filter_numbers`, `table_map` (unchanged code) | 126 / 116 / 154 ms; 128 / 118 / 157 ms | 121 / 112 / 150 ms; 122 / 112 / 151 ms |

On the M4 Max `table_sort` went from 4.3 to 3.2 ms. Allocations per row are
the same (5.0). Left open: that one copy per table block is the floor while
`wyrm_core::Value` owns its maps; removing it needs shared rows or shared
names in `Value` itself (every crate and the codec), not a change in
`wyrm-flow`.

### Static glibc instead of musl (2026-12-03, ADR 0055)

The musl build's extra CPU had two causes (a profile with symbols on the
board): musl 1.2.5 reads the clock by a system call, because this kernel's
vDSO has a GNU hash table only (1 083 ns a `clock_gettime` against 68 ns
with glibc; musl 1.2.6 fixes it, Rust bundles it from 1.102), and mallocng's
global lock (about 18 % of the broker's CPU). The Linux builds now link
glibc in statically (`-C target-feature=+crt-static`); ARMv6 stays musl.

Three builds of one commit (`f9ca43cc`), broker + mock at 50 000 samples/s +
one `wyr bench sub` (`ab.sh`), runs interleaved:

| Build | CPU (user + sys) | Subscriber p99 | vcs / nvcs per s | RSS under load | RSS idle (`base.json5`) |
|---|---|---|---|---|---|
| musl (`aarch64-unknown-linux-musl`) | 117–119 % | 297–402 ms | 700–750 / 3 170–3 280 | 38.9 MiB | 33.2 MiB |
| **static glibc** (`aarch64-unknown-linux-gnu`, `+crt-static`) | **60–62 %** | **11.5–12.1 ms** (one run 124 ms) | 340–350 / 760–910 | 43.5 MiB | 37.4 MiB |
| dynamic glibc | 59 % | 226 ms | 348 / 808 | 56.2 MiB | 51.1 MiB |

`GLIBC_TUNABLES=glibc.malloc.arena_max=2` on the static build: 52 % + 10 %,
RSS 43.0 MiB, so no tuning is set. The subscriber's p99 varies a lot from run
to run in every build (it is the bench client on the same board); the CPU
figures repeat. On OpenWrt 25.12.6 (`qemu-armsr`, `smoke.sh` passes with the
static build) the idle broker takes 38 MiB with 15 threads; a static test
program resolves names there with no `nsswitch.conf` and reads the clock in
21 ns.

This closes two items left open above: the musl build's extra CPU (no musl
build for these boards any more) and the idle RSS (37 MiB static against
51 MiB of a dynamic glibc build).

### Historian group start: declarations cost O(n) each (2026-12-03)

A group of 10 000 new watches took 57–70 s on the board until every point
had a row (`perf_d_historian` `group_start`, `all_ms`). `perf record` over the
start found two costs in Zenoh 1.10.1, both linear per declaration and so
quadratic over 10 000:

1. **The session.** A subscriber of a plain key adds a resource to its
   session (`declare_nonwild_prefix`), and `register_subscriber` checks the
   new subscriber against every resource of the session. 86 % of the
   profile was `wyrm_history::engine::follow` → `declare_subscriber`, 40 %
   of it key comparisons. A test on the M4 Max (10 000 subscribers): one
   session 3.69 s, 4 sessions 0.97 s, 16 sessions 0.31 s, 64 sessions
   0.14 s; a session costs about 80 KiB.
2. **The router.** Every declared publisher sends the router an interest in
   the subscribers of its key (`declare_publisher_inner`), and each new
   subscriber is checked against every interest of every face
   (`maybe_propagate_subscriber` → `Interest::matches`). The SDK declares a
   publisher per point, so the mock's 10 000 points were 10 000 interests.
   With fix 1 alone the profile moved there and the time did not change.

Fixes: a group follows its points on sessions of its own, 256 points each
(`wyrm_history::FOLLOWS_PER_SESSION`; the broker gives the historian a way
to open in-process sessions on its runtime, `Control::open_history_sessions_with`);
and publishers share one interest by Zenoh's `aggregation/publishers`:
`wy/<site>/**` on the broker's in-process session (the embedded links),
`wy/<site>/downstream/<link>/**` in a process link's config. Values are
routed as before: the router routes each put by its own tables, and a
publisher's matching status reads them too.

Same build (static glibc, frame pointers, LTO off), Pi 4, runs alternated
with 20 s rests:

| `perf_d_historian` | before (2 runs) | after (2 runs) |
|---|---|---|
| group start, a row of every point | 67.0 / 70.3 s | **16.0 / 17.4 s** |
| group start, first row | 1.4 / 1.2 s | 0.63 / 0.63 s |
| 10 000 × 2 Hz, All Data: CPU | 253 / 280 % | **189 / 187 %** |
| 10 000 × 2 Hz: lost, rows/s | 6 674 / 0 lost, 15 810 / 18 012 rows/s | 25 / 28 lost, 18 000 / 18 000 rows/s |

The M4 Max: 4.3 s → 2.2 s (the floor is about 1.5 s: a sample every 0.5 s
and a flush every 1 s).

Other perf tests, the two builds alternated on the board (3 pairs for the
gateway and the fan-in): `perf_a_base` and `perf_b_wildcard` the same;
`perf_f_gateway` 326–340 % against 306–325 % CPU, p99 42–57 against
34–41 ms; `perf_g_fan_in` raw: the mock skipped 29 ticks against 6–8 (the
board is saturated there, 340–355 %). Neither test starts a watch group, so
the sessions of a group are not used in them. One build with the
aggregation switched off by an environment variable (two pairs, alternated)
showed no cost of the aggregation: gateway 328 / 342 % with it, 344 / 338 %
without; fan-in raw 338 / 334 % against 339 / 339 %; historian at 2 Hz
184 / 181 % against 181 / 177 %. The gap between the builds has no cause
found in the change.

The rest of the 16 s (a profile of the new build): `propagate_subscriber`
still checks each new subscriber against the one shared interest, and
Zenoh's `Resource::matches` walks the interest resource's list of matching
resources (`ctx.matches`, `Weak::upgrade` per entry): for `wy/<site>/**` that
is every resource of the site. Each declaration is still O(n), with a much
smaller constant. No interest at all would end it: embedded links would put
through `Session::put` instead of a declared `Publisher`, but the driver
framework's `has_subscribers()` (`poll_unsubscribed: false`) reads a
publisher's matching status. Not done.

Still open: the rest of the 16 s on the board (above). ~~The gateway also declares one
subscriber per point on the broker's session, and Zenoh hands a put of an
in-process publisher to the local subscribers of its session after a check
against every subscriber of that session (`subscriber_callbacks`, a put by
key string), so subscribers on the broker's session make each put of an
embedded link dearer.~~ Done 2026-12-21: the gateway's streams are on
sessions of their own (below; measured on the board the same day: with 1 000 idle
streams a framework driver got 3.5k of 14k samples/s out before and all of them after,
and a delivered sample costs about 3.6 µs more CPU).

### Gateway streams on sessions of their own (2026-12-21)

**The cost, confirmed.** A put of a session hands the sample to the session's own
subscribers first. Zenoh 1.10.2 finds them in one of two ways
(`SessionState::subscriber_callbacks`):

- A put on a declared publisher (`LinkCtx::publisher`, the raw `mock`) has a declared
  key, and reads only the subscribers of that key's resource.
- A put by key string (`Session::put`, that is `LinkCtx::update` / `update_sample`:
  every framework driver's polled values and status leaves, the portable links) checks
  the key against **every** subscriber of the session.

Each gateway `subscribe` stream is one Zenoh subscriber and each `list` stream two, and
all of them were on the broker's in-process session, the session of every embedded
link. So each open stream added one key check to each put by key string of every
embedded framework driver and portable link.

`perf_h_put_scan` (Zenoh alone, one in-process session, subscribers of plain keys that
no put matches; M4 Max, release):

| Subscribers on the session | Put by key string | Put on a declared publisher |
|---|---|---|
| 0 | 216 ns | 84 ns |
| 1 000 | 27.5 µs | 85 ns |
| 5 000 | 150 µs | 86 ns |
| 10 000 | 318 µs | 96 ns |

The same, put on declared publishers of one session and followed on 4 other sessions of
the same runtime (250 hot keys each), the way the gateway's own sessions receive:

| Idle subscribers beside them on each receiving session | Put, delivered to the other session |
|---|---|
| 0 | 162 ns |
| 255 | 165 ns |

So a receiving session does not scan its subscribers: the router sends each sample under
the key the subscriber's session declared (`Resource::get_best_key`), and the session
reads that key's own subscribers. The bound of 256 streams per session costs nothing per
delivered sample. That is about 30 ns per subscriber for each put by key string. At 20 000 puts/s, 1 000
streams cost 0.55 s of CPU each second.

**The fix.** The gateway puts its `list` and `subscribe` streams on sessions of its own
on the broker's runtime, at most `wyrm_gateway::pool::STREAMS_PER_SESSION` = 256 streams
on each. This is the way the historian follows its points. The broker gives an opener
to `Gateway::serve_with_sessions`, the same one it gives the historian.

- A session opens when the open ones are full. It closes when its last stream ends,
  unless it is the pool's only one. All of them close when the `serve` ends: a router
  rebuild serves again on the new runtime.
- One-shot requests stay on the broker's session.
- The sessions are in process, as the broker's is: same router, no ACL. The gateway's
  rights checks, the tokens of each request and the read filter of each stream are
  unchanged.
- `Gateway::serve` without an opener keeps every stream on the session it is given, as
  before (the gateway's own tests).

`perf_h_gateway_points`: an embedded hot link with 1 000 points at 20 Hz (20 000
samples/s) to a TCP client, while 0, 1 000 and 5 000 gateway streams of single points
of an idle `mock` link are open (10 users, 79 sockets). CPU = the whole test process in
% of one core. M4 Max, release, the two builds alternated (two runs each; the host had
other builds running, load 5–17):

| Hot link | Streams | Before: CPU, samples/s, p99 | After: CPU, samples/s, p99 |
|---|---|---|---|
| `mockdev` (puts by key string) | 0 | 30.2 / 30.4 %, 20.0k/s, 2.35 ms | 30.5 / 35.3 %, 20.0k/s, 2.33 ms |
| `mockdev` | 1 000 | **145 / 108 %**, 20.0k / **18.6k/s**, 0.11 / 10.2 ms | 31.0 / 32.7 %, 20.0k/s, 2.33 / 2.58 ms |
| `mockdev` | 5 000 | **150 / 163 %, 7.7k / 8.2k/s** received (the link's puts take 150 µs each), 1.17 / 1.34 ms | 22.3 / 35.9 %, 20.1k/s, 4.23 / 2.59 ms |
| `mock` (declared publishers) | 0 / 1 000 / 5 000 | 10.4 / 5.8 / 8.5 %; 10.6 / 9.5 / 12.1 % | 5.4 / 5.0 / 5.8 %; 10.8 / 10.7 / 9.6 % |

Opening 1 000 streams took 131–160 ms before and 82–89 ms after: a new subscriber is
also checked against every resource of its session, and the broker's session holds one
per declared publisher. Opening 5 000 took 2.5 s in both builds: the per-user request
limit (100/s) sets that time.

Then one gateway stream per hot point (1 000 streams on 16 sockets), every sample a
frame to a client; CPU as above, frames/s, frame latency p99, no frame lost in any run:

| Hot link | Before: CPU, frames/s, p99 | After: CPU, frames/s, p99 |
|---|---|---|
| `mockdev` | **195 / 199 %, 17.2k / 17.4k/s**, 3.15 / 0.17 ms | 55.2 / 39.5 / 57.9 %, 20.0k/s, 1.01 / 0.21 / 0.29 ms |
| `mock` | 26.8 / 17.6 %, 20.0k/s, 3.51 / 0.33 ms | 38.5 / 36.4 / 28.3 %, 20.0k/s, 2.20 / 2.25 / 3.03 ms |

What the change costs: a sample to a gateway stream now goes through the router to the
stream's session, not to a local callback of the broker's session. `perf_f_gateway`
(10 WebSockets, each a `subscribe` of the mock's whole tree, 100k frames/s; four runs of
each build, alternated): CPU 37.9–43.8 % (mean 40.8 %) before, 40.9–49.3 % (mean
46.1 %) after; p50 0.58–0.79 ms before, 0.41–0.45 ms after; p99 1.6–3.9 ms before,
1.3–1.8 ms after; no loss in either build. That is about 0.5 µs more CPU per delivered
sample. With per-point streams of the `mock` link (declared publishers) the after runs
took about 12 points more CPU at 20k frames/s (mean 34.4 % against 22.2 %; the runs
spread widely). It does not depend on how many streams are open: the microbench above
finds no change with 255 idle subscribers on each receiving session. The old cost grew
with the streams for each put, delivered or not, and the framework drivers and portable
links all put by key string.

On the board: the run below (2026-12-21). Not tested: a gateway stream of a downstream
site's key through the pool (the e2e tests of peers use `WyrmClient`, not the gateway).

Not done, an option: `LinkCtx::update_sample` could put through a declared key per
point (a `KeyExpr` declared once and kept with the node). That would end the scan for
every subscriber of the broker's session: the flow engine's, the admin's and small
history groups. It changes the link SDK and adds a declaration per point, and each
declaration checks the session's subscribers once.

### Gateway streams on sessions of their own: the reference board (Raspberry Pi 4, 2026-12-21)

The same board as the runs above (Pi 4 Model B, Cortex-A72 4 × 1.5 GHz, 4 GB, Ubuntu
26.10). Before = `ceede3d3` (the perf tests, without the fix; the commit before
`2aad8ddd`), after = `main` `5d6684bb` (0.4.1). Both test binaries were built on the Mac
in `rust:1.100-trixie` (Rust 1.100.1, `aarch64-unknown-linux-gnu`, release profile,
`-C target-feature=+crt-static`, `cargo test --release -p wyrmd --all-features --test
perf --no-run`) from one tree: the before build has the six files of the fix put back,
so the two differ in the fix alone. Nothing was compiled on the board.

Method: `./perf-<build> --ignored --nocapture --exact <test> --test-threads=1`, one test
at a time, 30 s apart, the builds alternated (before, after; then after, before; …).
`perf_h_put_scan` ran 3 times with each build, `perf_h_gateway_points` and
`perf_f_gateway` 6 times. The tests are in process and on loopback (ports from the
kernel), so the board's Wi-Fi takes no part. The board's own broker service (0.3.0,
mock of 50 points at 1 Hz) ran all the time and took 9.3–10.4 % of one core in every
run; the figures below include that load on the board, not in the CPU of the test
process. SoC 43–50 °C, `scaling_cur_freq` 1.5 GHz at every reading (the throttle flag
of the firmware was not readable without root).

`perf_h_put_scan` (Zenoh alone; the two builds give the same figures, as they must):

| Subscribers on the session | Put by key string | Put on a declared publisher |
|---|---|---|
| 0 | 2.45–2.60 µs | 1.04–1.19 µs |
| 1 000 | 237–241 µs | 1.04–1.10 µs |
| 5 000 | 2.48–2.56 ms | 1.04–1.11 µs |
| 10 000 | 5.14–5.22 ms | 1.04–1.11 µs |

| Idle subscribers beside them on each receiving session | Put, delivered to the other session |
|---|---|
| 0 | 3.10–3.26 µs |
| 255 | 3.09–3.21 µs |

A subscriber costs each put by key string about 240 ns at 1 000 subscribers and about
510 ns at 5 000 and 10 000 (the M4 Max: 30 ns at every count). So the scan is 8 times
dearer on the A72 while it fits the caches and 17 times dearer past them; a plain put is
11–12 times dearer. At 20 000 puts/s, 1 000 streams would need 4.8 s of CPU each second:
more than the board has.

`perf_h_gateway_points`, the idle streams (CPU = the whole test process in % of one
core, 400 % = the board; ranges of the 6 runs):

| Hot link | Streams | Before: CPU, samples/s, p99 | After: CPU, samples/s, p99 |
|---|---|---|---|
| `mockdev` (puts by key string) | 0 | 252–257 %, 13.9k–14.5k/s, 2.3–3.1 ms | 245–256 %, 13.2k–14.3k/s, 2.2–2.8 ms |
| `mockdev` | 1 000 | 219–221 %, **3.4k–3.6k/s**, 2.5–2.8 ms | 250–256 %, 13.1k–14.3k/s, 2.3–3.4 ms |
| `mockdev` | 5 000 | 216–218 %, **662–673/s**, 5.4–5.9 ms | 250–256 %, 13.0k–14.3k/s, 2.1–3.0 ms |
| `mock` (declared publishers) | 0 | 56.1–58.4 %, 20.0k/s, 4.6–5.9 ms | 57.2–59.7 %, 20.0k/s, 4.4–6.5 ms |
| `mock` | 1 000 | 58.7–61.9 %, 20.0k/s, 4.3–4.9 ms | 59.1–60.0 %, 20.0k/s, 4.3–7.9 ms |
| `mock` | 5 000 | 66.8–69.3 %, 20.0k/s, 4.4–5.3 ms | 58.7–60.3 %, 20.0k/s, 4.6–5.6 ms |

Opening the streams (the first 1 000; then 4 000 more):

| Hot link | Before | After |
|---|---|---|
| `mockdev` | 31.8–35.0 s; 154–198 s | 16.0–17.3 s; 64.7–68.2 s |
| `mock` | 22.6–24.0 s; 92.0–98.0 s (both builds) | |

One gateway stream per hot point (1 000 streams on 16 sockets):

| Hot link | Before: CPU, frames/s, p50 / p99 | After: CPU, frames/s, p50 / p99 |
|---|---|---|
| `mockdev` | 274–278 %, **2.6k–2.7k/s**, 1.6 / 3.4–3.6 ms (4 runs) | 264–270 %, **19.9k–20.0k/s**, 0.61–0.79 / 40.7–40.9 ms |
| `mock` | 163–165 %, 20.0k/s, 0.87–0.91 / 41.0 ms | 162–166 %, 20.0k/s, 0.86–1.02 / 40.7–41.0 ms |

`perf_f_gateway` (10 WebSockets, each a `subscribe` of the mock's whole tree, 100k
frames/s; 6 runs of each build):

| | Before | After |
|---|---|---|
| CPU | 259–262 % (mean 261 %) | 285–304 % (mean 297 %) |
| p50 | 4.4–5.2 ms | 3.2–3.7 ms |
| p95 | 12.3–14.6 ms | 8.7–11.5 ms |
| p99 | 22.4–35.7 ms | 18.3–29.3 ms |
| lost of 1M | 0, 0, 0, 0, 226, 1 346 | 0, 0, 92, 100, 201, 285 |

Reading:

- **What improved.** With the old build the idle streams of other points starve a
  framework driver on this board: with 1 000 open streams the `mockdev` link gets a
  quarter of its samples out, with 5 000 one in twenty, and with a stream per hot point
  the gateway delivers 2.6k of 20k frames/s. With the fix the link's rate and CPU do not
  depend on the open streams (the after rows are equal within the spread of the runs),
  and the stream per point delivers every frame. The M4 Max showed this only as CPU
  (30 % → 145 %) and at 5 000 streams; the board has no such reserve.
- A stream opens in half the time (`mockdev`: 17 against 33 s for 1 000). It is still
  slow: 16–24 ms a stream against the 10 ms of the per-user request limit, and the old
  build's time grows with the streams already open (38–50 ms each for the last 4 000).
- The `mock` link (declared publishers) never paid the scan. The old build's 8–10
  points more CPU at 5 000 streams are gone too; no cause looked for.
- **What the router hop costs.** In `perf_f_gateway` the fix takes 36 points more CPU
  at 100k frames/s: about 3.6 µs for each delivered sample (the M4 Max: 0.5 µs), 14 %
  more for this test, which is the worst case for the hop (every sample goes to 10
  streams). That agrees with the microbench: 3.1–3.2 µs for a put delivered to another
  session against 1.0–1.1 µs for a put with no subscriber. The latency did not get worse:
  p50 and p95 are lower in every after run, p99 within the spread. The loss counts are a
  few hundred of a million in both builds.
- With per-point streams of the `mock` link the M4 Max showed 12 points more CPU after
  the fix. The board shows none (163–165 % against 162–166 %).

Seen in this run, not explained and not from the fix:

- `mockdev` with 1 000 points at 20 Hz makes 13k–14.5k of its 20k samples/s at about
  250 % CPU when nothing but the TCP client follows it, in both builds. With a gateway
  stream per point the TCP client counts the full 20.0k/s. The framework driver's poll
  of 1 000 points every 50 ms is at the board's limit; why the live phase gets the full
  rate was not looked into.
- The frame latency p99 of the per-point streams is 40.7–41.0 ms in every run that
  delivers 20k frames/s, for both links and both builds (p95 2.4–5.8 ms): a fixed
  40 ms wait on some frames, most likely a delayed TCP acknowledgement on the 16
  loopback sockets. The M4 Max runs do not show it.
- The before build's test panicked in 2 of its first 3 runs at the connect of the
  live phase's sockets (`429 Too Many Requests`): after the 79 sockets with 5 000
  streams were dropped the old build was still closing them. The test now tries a
  refused connect again (`connect_again`); the later runs used that test in both builds.
- One after run of `perf_f_gateway` printed `lost=0` with `lost_on_way=7393` (received
  1 002 470 of 1 000 000 made): the window's edges, the split of `split_loss` is not
  exact there.

**Every polled link at its hardest settings on one Raspberry Pi 4B (2026-12-28).**

`tool/stand/max_load.py`, release build, one broker of its own per case, simulators on the same
board. CPU in % of one of the four cores, with nobody reading and with one gateway client on
`downstream/**`. Every second point moves (all points of `mock`, `opcua`, `prometheus`, `mqtt`).
No request failed in any case. Binary: main 367a513d; the links have not changed since.

| Case | Settings | Start, s | CPU | CPU, one reader | RSS, MiB |
|---|---|---|---|---|---|
| `mock-10k` / `-20k` / `-50k` | 1 000 / 2 000 / 5 000 points at 10 Hz | – | 6 / 9 / 19 | 17 / 27 / 57 | 66 / 72 / 97 |
| `mock-wide` | 10 000 points at 1 Hz | 21.4 | 4 | 31 | 171 |
| `modbus` | 2 000 points, 100 ms, 399 requests/s | – | 16 | 20 | 134 |
| `s7` | 500 points, 100 ms | – | 4 | 6 | 109 |
| `opcua` | 1 000 monitored items, 100 ms | – | 49 | 63 | 144 |
| `enip` | 500 tags, 100 ms | – | 5 | 7 | 128 |
| `bacnet` / `snmp` | 500 points, 500 ms | – | 2 / 5 | 4 / 7 | 113 / 90 |
| `http` | 500 points of 20 requests, 500 ms | 1.4 | 4 | 8 | 76 |
| `prometheus` | 1 000 series, 1 s | – | 5 | 8 | 139 |
| `mqtt` | 500 points, 5 000 values/s | – | 54 | 58 | 113 |
| `can` | 200 signals | – | 12 | 16 | 124 |
| `iec104` / `dnp3` / `dlms` / `knx` | 600 / 600 / 50 / 200 points; the simulators move about one value a second | – | 0–1 | 2–3 | 120–133 |
| `all` | the 14 links and `mock-10k`, 9 650 points | 5.5–5.8 | 251–260 | 284–290 | 285–296 |
| the seven `max*` links in broker `pi` (41 links) | 6 000 points at the periods above | – | 357 | – | 498 |

One reader received 1 157, 8 990 and 12 085 samples/s of `all` in three runs: with the board this
full it falls behind, so no rate is given for `all`.

What the figures show:

1. *The links together cost more than their sum* (`all` 251–260 against about 165;
   `opcua+mock-10k` 90 against 55; `opcua+modbus` 64, its sum). The driver framework put a value
   by key string (`LinkCtx::update_sample`), and Zenoh 1.10 keeps the route of declared keys only:
   for any other it walks its resource tree on every put (`Resource::get_matches`).
2. *A query over the whole tree is paid per value.* Broker `pi` at slower OPC UA (1 s) took 319 %
   with the DQL link and 100 % without it; it held two stored queries over `downstream/**` and one
   left behind by a failed probe. With these points at 2 s, and two such leftovers, the DQL link's
   event queue was full and its actions answered `busy`; at 5 s the bursts still fill it for a
   moment, and `probe-dql` fails.
3. *MQTT parses the whole JSON payload for every point*: 100 points on one topic parsed it 100
   times.

**The three limits fixed (2026-12-28).** Same board and script, the build before the fixes
(e3b7f592) against the one with all three; CPU in % of one core:

| Case | before | after | one reader, before | after |
|---|---|---|---|---|
| `mock-10k` / `-50k` / `mock-wide` (declared keys already) | 6 / 19 / 4 | 6 / 18 / 3 | 17 / 56 / 31 | 16 / 54 / 28 |
| `opcua` | 49 | **13** | 63 | 23 |
| `opcua+mock-10k` | 91 | **16** | 110 | 34 |
| `opcua+modbus` | 66 | **27** | 84 | 40 |
| `mqtt` | 54 | **7** | 59 | 13 |
| `all`, two runs | 261 / 259 | **63 / 64** | 292 / 287 | 86 / 85 |
| `mock-1k` (1 000 values/s) with one DQL query of 1 000 rows | 102 | **14** | 106 | 19 |

One reader of `all` now gets 29 900 samples/s (before: 4 850–5 050, it fell behind). An action of
the DQL link beside that query takes 143 ms instead of 777.

1. *Routes: `wyrm_link_sdk`'s `keys.rs`.* A put of an undeclared key costs about 32 µs on the
   board, of a declared one about 3. But a declared key makes its undeclared siblings dearer (M4
   Max: 4 µs alone, 220–300 µs beside 1 000 declared keys of the same folder, 0.75–1 ms beside
   3 000), and the declarations of a folder of n points cost n². So the rule is per folder: once
   its puts within a minute reach n²/100 (at least 3 000, about 50/s), each point is declared by
   its next put. Folders with more than 2 000 children declare nothing. *Links in a process of
   their own* (corrected the same day; they declared nothing, on the wrong ground that the broker
   gets the key as text anyway): their broker walks its tree for a text key too, unless one of its
   sessions declared that key. A declaration in the link does not get there: Zenoh keeps the key of
   a client session's `declare_keyexpr` in that process. Measured on the M4 Max, debug build, a
   client over TCP, per put: 16 µs by text, 15 µs by a key the client declared, 4.6 µs by text
   when a session of the router declared it. So the broker asks such links every 10 s for their
   busy points (`~busy`) and declares them on a session per link; the rule per folder stays the
   link's. The broker's own bounds: 10 000 points and 1 000 folders of a link, 40 000 points of
   all links (first come), whole folders only, and after 10 000 declarations 20 a second
   (`wyrm-admin` `control/busy.rs`). A link with more busy points tells its first folders by name;
   of those the broker takes the ones that have keys first. A key that a link names no more stays
   5 minutes, so a link that starts again finds its keys. *Not taken:* a subscriber of the broker
   that counts the values (each one makes every kept route void, and a link with
   `poll_unsubscribed: false` would poll for it); a publisher, token or subscriber per point in the
   link (its key stays in the broker after the node is gone). *What declared keys cost the router*
   (2026-12-28, M4 Max, release build, `measure_forty_thousand_keys` in `busy.rs`: a router with 4
   wildcard subscribers and 2 wildcard queryables, 10 000 keys per link):

   | Declared keys | 0 | 10 000 | 20 000 | 30 000 | 40 000 |
   |---|---|---|---|---|---|
   | `get wy/s/downstream/**/~val`, no answers | 0.02 ms | 0.3 | 0.9 | 1.4 | 1.5 |
   | a new subscriber `wy/s/downstream/**/p1/~val` | 0.02 ms | 0.8 | 2.2 | 3.5 | 4.9 |

   Both grow with the keys, as the router walks what the wildcard matches. 10 000 declarations take
   0.6 s with their pauses (5 ms after each 10 ms), and the worst put of another session meanwhile
   was 0.15 ms. They go quickly on purpose: a folder that is declared in part is the dearest.
   *Taking keys back is dearer than declaring them:* each one goes through the matches of every
   wildcard that covers it, with the router's tables held. A session closed with its 10 000 keys
   took 2.6 s (debug build: 27.7 s), and the puts beside it waited. So keys go one lot of 1 ms at
   a time with a pause: 44 s for 10 000, worst put 14 to 25 ms. At a rebuild the sessions are dropped
   after the router is closed: 20 000 keys in 1.5 ms. *The numbers of a session* are 16 bits wide
   in Zenoh 1.10 and counted up only; keys, subscribers and queryables take one each. Everything
   on a session shares one count (`wyrm_client::KeyIds`): keys are declared up to 32 000, then a
   busy folder that needs one more is put by text as a whole, and from 60 000 no declared key is
   held. A link in a process of its own goes on declaring in its own session: without that its
   CPU on the Pi was 27 instead of 16 % (`opcua`). *Tried and dropped:* no declared key at all,
   also not in `mock`: `mock-50k` went from 19 to 100 % and its reader got a twentieth of the
   samples.
2. *DQL: `Engine::next_wake_us`* went through every row of the table to find one without a value,
   after every sample, twice, and for ever when none was missing: 491 µs a sample at 5 000 rows on
   the M4 Max. The missing keys are now a set kept as rows and samples come: 3.3 µs.
3. *MQTT:* `payload::Message` parses a message once per poll for all its points.

Still open:

- *DQL takes one value per event*, and each event is a round trip between the link's task and its
  engine thread. At 10 000 values/s that thread is full in both builds (`mock-10k+dql` 125 %);
  values are then merged per point, not lost. Candidate: several values in one event.
- An undeclared key beside many declared ones stays dear: the `~meta` puts and the reads of a busy
  folder's nodes, and the unwatched points of a folder whose others the historian follows (each
  follow is a declared key too).
- Broker `pi` (41 links, 6 000 points at 5 s) went from 154 to 66 % with the build of 5cb0d685, and
  every stand case passes. `probe-dql` passed 17 of 20 runs; the others were refused with `busy`
  while a poll's values filled the DQL link's event queue. Since then a `set` or an action finds
  places in that queue that values never take (`REQUEST_ROOM`); not run on the board yet.

## 15. redb 5 with a one-way history SCHEMA step (2026-12-01)

The historian stays on redb `~4.1` (ADR 0014, note of 2026-12-01). redb 4.2
and later (5.x too) write a table of a composite type with a classification
byte that 4.1 panics on, and `wyrm-history` creates tuple-keyed tables in
every new day file. A newer redb would leave files that an older broker
cannot open after a trial that crosses midnight, a `rollback_update`, a
downgrade or a history backup restored on an older broker
(`docs/operations.md`: a version in its trial leaves on disk only what the
version before it opens).

The step: the newest redb together with a history SCHEMA bump that the
update machinery treats as one way (it refuses the way back, and a restore
of such history on an older broker). The API changes of redb 5.0 touch four
files: `crates/wyrm-history/src/store/days.rs` (`range(..)` takes no key
type), `src/store/fold.rs` (import `ReadableTable`), `src/store/blocks.rs`
(`redb::Range` borrows its table: `TailRows<'a>`) and
`tests/read_cost.rs` (`compact(CompactionMode::Balanced)`).

## 16. An `edit` that clears an optional field with `null` (#182, 2026-12-01)

**Done (2026-12-01, #244, spec 05 0.2.38):** as designed below.
`wyrm_core::args::Patch<T>` and its derive; `validate_args` (and
`wyrm-mcp`'s `prepare_args`) let an optional `null` through; the driver
framework's `Params` read a `null` as not given (the default); the alarm
limits are `Patch<f64>`, tested on the real responder (`links/alarm/tests/wire.rs`)
and in `alarm_three_modes` (embedded, WASM, process); the param-meta key
`"clears": true` (spec 02 0.2.38), which the derive sets on a `Patch` field
only; Studio's *Clear* only where a field's meta says `clears`. The rule:
`docs/links.md`. Every other field (an `Option<T>`, the framework's
`Params`, the hand-written readers of the messenger and uplink) reads the
`null` as not given.

Decided: an explicit `null` in an `edit` clears an optional field ("not
given" stays "keep"). First user: the alarm link's `out_of_range` bounds
(`min`, `max`), which an `edit` cannot take away today (`docs/alarm.md`).
Not built yet, because the `null` is refused before a link sees it: the
responder SDK checks every argument against the action's `~meta`
(`crates/wyrm-link-sdk/src/runtime.rs` `validate_args`), and a `null` for
a `number` parameter is `expected number`. A link test on `SimHost` skips
that check, so a change in the link alone would pass its tests and still
be refused on a broker.

The design, in one change:

- **SDK:** `validate_args` lets a `null` through for a parameter that is
  not `required` (no type check). A required one stays `missing <name>`.
  One line in spec 05 (the arguments are checked against `~meta`): a
  `null` of an optional parameter is "cleared" for an action that says so,
  "not given" for every other one.
- **Type:** `wyrm_core::args::Patch<T> { Keep, Clear, Set(T) }`, a named
  tri-state (an `Option<Option<T>>` would be read as `Option` by the
  derive). Its field is read with `Reader::take_present`: absent → `Keep`,
  `null` → `Clear`, a value → `Set` through the decoder of `T`.
- **Derive:** `#[derive(Args)]` (`crates/wyrm-link-sdk-derive/src/args.rs`)
  knows `Patch<T>` as it knows `Option<T>`: the same `ParamMeta` (no
  `required`), `min`/`max` checked on `Set` only, `absent`/`default`
  refused on it, `nonempty` makes `""` → `Keep`.
- **Alarm:** `AlgorithmArgs.min`/`max` become `Patch<f64>`; in
  `Algorithm::build` `Keep` takes the base, `Clear` gives `None`, and
  "min or max is required" still holds after the patch. In `add_watch`
  `Clear` is the same as `Keep` (no base). Tests: absent, `null`, a value,
  and `null` of both bounds refused.
- **Studio:** a form leaves an empty field out (`argsToSend`), so it has
  no way to send a `null` yet: a "clear" control per optional field of an
  `edit` comes with this change.
- **Docs:** the rule in `docs/links.md` (every `edit`) and `docs/alarm.md`.

## 17. Receive loops that drop a message and read again (2026-12-31)

Found in `links/enip` while it got its component form (ADR 0086 step 5):
a loop that drops a reply which is not the awaited one and reads again
did not end while the peer kept sending. `timeout_at` polls its future
first, so while reads are ready at once nothing ensures that the timer is
looked at. In a component it is never looked at; under tokio it is a
matter of when the runtime yields. In `enip` the process form held the
request for ever and the component was cut by the host; in `bacnet` the
component did not end a request under a flood of I-Ams; in `s7` (late
replies, empty COTP fragments) only the component failed, and the
process form ended its requests by tokio's timing, not by the driver.

- **Rule:** a driver that loops over reads checks its own deadline on
  each turn; `timeout_at` around the read is not enough
  (`crates/wyrm-link-io/CLAUDE.md`).
- **Done:** `enip`, `bacnet` and `s7` had the shape and are fixed in step
  5, each with a peer that never stops sending in both forms; `modbus`
  has no such loop. `snmp` had it twice (`wait` and the discovery of the
  engine) and is fixed, with an agent that never stops sending in both
  forms. `recv` of a connected `UdpSocket` in a component
  (`wyrm-link-io`) had it too and is fixed there.
- **Read (2026-12-31):** the other protocol links and the shared clients.
  Where a test is named, its peer never stops sending and the request ends
  at its timeout.
  - `opcua` (our code around the library): no such loop; each request has
    the timeout of the library or one around the whole exchange.
  - `knx`: a connect and a search look at their deadline on each turn
    (`tests/tunnel.rs`), the task of a tunnel at its timers.
  - `dnp3`: the task of a channel waits for reads and for its deadline
    together; the caller has a bound of its own.
  - `iec104`: the same for IEC 104; the wait for a link answer of IEC 101 looks at its deadline
    on each turn (`link101.rs`).
  - `dlms`: one timeout is around each whole exchange; `Session::drain`
    reads for 50 ms at most and goes on at its next call (`tests/sim.rs`).
  - `mbus`: the deadline is read on each turn, and what must pass before
    and after a request has a bound of its own (`tests/sim.rs`, both forms).
  - `wmbus`: the setup of a stick looks at its deadline on each turn
    (`tests/sim.rs`); the reader after it serves no request.
  - `can`: no such loop; an SDO transfer waits for each answer in a queue,
    and an answer that does not fit ends it.
  - `lorawan`, `mqtt`: one timeout is around each whole exchange; the reader
    after it serves no request.
  - `mikrotik`: the deadline is read for each sentence (`tests/sim.rs`).
  - `http`, `prometheus`: one timeout is around the whole exchange, and the
    body has a bound.
  - `crates/wyrm-net`: no such loop; its callers have the timeout, a body
    has a bound.
  - `crates/wyrm-link-net`: each part of a response has a bound of bytes,
    the trailers too.

**A second shape: one entry for each dropped message.** A driver counts the
messages it drops, and each was an entry in the list of outcomes that the
framework takes after the operation.

- **Rule:** a transport keeps its outcomes in `wyrm_driver_api::Outcomes`:
  one entry with a number for each counter, one for each request.
  `Driver::take_outcomes` returns that type, and rule C15 allows no list of
  outcomes beside it (`docs/rust-rules.md`).
- **Done:** every link that has outcomes uses it: `bacnet`, `dlms`, `dnp3`,
  `enip`, `http`, `iec104`, `mbus`, `mikrotik`, `modbus`, `opcua`,
  `prometheus`, `s7`, `snmp`, and the host of a component (`links/wasm`).
  `bacnet`, `enip`, `s7` and `snmp` have a test of it in both forms.
- **No outcomes:** `knx`, `wmbus`, `can`, `lorawan`, `mqtt` and the others
  keep no such list. What else they keep for a dropped message was not read.
