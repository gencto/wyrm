# ADR 0062 — Access-aware Studio: ask only for what the role reaches

- **Status:** proposed
- **Date:** 2026-12-08
- **Stacks on:** ADR 0060 (company sign-in; PR #258). ADR 0009 (gateway trust) and ADR 0018 (writes on downstream sites) stay as they are.
- **Out of scope:** view projects (ADR 0057, the genui-lab branch). Who may open a published project stays a list of roles in the project.

## Short answer

The role model is right and needs no change: the default roles do what they say (`crates/wyrm-gateway/src/roles.rs`, `RoleTable::default`). Studio asked for keys the role could not have — at every login, at every tab show and at every Explorer click — and a defect in `LiveValuesService.sync` turned one refusal into a refusal per click. Studio now asks only for what the role reaches, and keeps a refusal as final until something changes.

Hiding is UX only. The gateway checks every request (ADR 0009). Studio skips or hides nothing that the broker would allow.

## Context

### 0. What the owner saw, and its cause in the code

| Observed | Cause |
|---|---|
| Welcome: "Reading the flows · later", "Reading the flow blocks · later", "Reading the links · later" | Each step ended in a refusal for a viewer: `children dataflows`, `invoke dataflows ▸ node_types`, `children sys/links`. Nothing read those steps later: the word "later" was wrong for them. |
| All 8 rail items for every role | `app/lib/navigation/workspace_routes.dart` had every workspace and no gate. |
| 10+ access errors per session | About 14 refused requests per viewer login and 11 per operator login, then about 7 per Explorer click (§3). |

### 1. What the gateway checks

The gateway checks each WebSocket frame before any Zenoh traffic (`ws.rs`, `Conn::handle`): the session is resolved against the users store, a key of a downstream site is checked as the own site's (`Gateway::as_own`, ADR 0018), then the op's right (`ws/op.rs`, `Op::route` and `allowed`):

| Op | Right |
|---|---|
| `meta`, `children`, `list` | `list` on `<key>/~meta` (`Grants::perm`: the first grant that intersects decides, capped by `max`) |
| `subscribe` | `read` on some part of `<pattern>/~val` (`Grants::any`) |
| `set` | `write` on `<key>/~set` |
| `invoke`, `check` | `read` on `<key>/~act/<a>`; the responder checks the action's own level |
| `history` | as `subscribe` on the point (ADR 0014 D2) |

Default roles: viewer = `downstream/**` read, `storage/**` read; operator = `downstream/**` write, `dataflows/**` read, `storage/**` write; engineer = `downstream/**`, `dataflows/**`, `storage/**` config; admin = `wy/**` config. Only `admin` reaches `sys`, `pub` and `upstream`. The default engineer has no `sys` right, so Links is not in its rail (owner decision 6, checked by `roles::tests::default_roles` and `reach::tests`).

### 2. What Studio asked for

At login (`OpenTreeAction`): the preload of `dataflows`, the flows, the flow blocks and the links, and `sys/upstream` in the sites step. In the shell: the six traffic rates in `sys` for the whole session, `sys/links/*/state` in Explorer's watch keys, and a links read when Explorer showed (not quiet). Per workspace show: Links, History, Access (every 10 s while shown), Sites and System all read `sys` keys; the Assistant finds its agent in `sys/links`. Each change of Explorer's watched set opened every refused key again, because a refused key was neither open nor waiting for a retry.

### 3. What the client knew

`/api/me` gave `{sub, roles, grants, max, exp, site}`. Studio's `levelOn` copied `Grants::perm` for one concrete key, but without the downstream rewrite (the grants are keys of the home site), and it could not answer for a pattern (`Grants::any`).

## Decision

**Option B of the draft, all steps** (owner decision 2026-12-08).

1. **The role model stays.** No change to roles, grants or ADR 0009.
2. **The gateway tells the reach.** `GET /api/me` adds `reach` and `admin`:
   - `reach`: for each section (`downstream`, `dataflows`, `storage`, `upstream`, `pub`, `sys`; `reach.rs` `Section`) `{any, all}`. `any` is the highest level at which some part is reachable (`Grants::any` on `wy/<site>/<section>/**`), `all` the level that covers all of it (`Grants::covers`). The section's key goes through `Gateway::as_own` as a request's key does, so one answer holds for the own site and for every downstream site. Level names as `max` uses them.
   - `admin`: `Gateway::is_admin` (`config` on all of `wy/<site>/sys/**`), which decides the user management endpoints.
   - One builder (`http::me_value`) makes the document for `/api/me` and for the stream, so they never differ; `/api/me` alone adds a person's identity attributes (`attrs`, `attrs_at`, `attrs_state`, ADR 0061), which may need a read from the directory and are not rights. MCP `whoami` is unchanged: it tells the grants alone (tested: no role-source keys, no `reach`, no `admin`).
3. **The gateway pushes changes.** The WebSocket op `me` (no key; an id other than 0) streams the same document: at once, then once each time the socket's recheck (`GatewayConfig::recheck`, 15 s) finds it changed; a recheck with no change sends nothing. It is a stream like `list`: `unsubscribe` ends it. The public `/api/info` names it in `features: {me_stream: true}`; it says nothing of a user. Studio opens the stream only when `features` names it, so an old gateway never gets an unknown op. The gateway API is not part of `spec/`: no fixture, no line in `spec/CHANGELOG.md`.
4. **Studio asks only for what the role reaches.** Studio skips a request it starts by itself (a preload, a tab read, a watch, a poll) when the role reaches no part of the request's section at the needed level. A request the user starts (a click on a control) is still sent. Rule 8 stays for controls.
5. **Bias rule: when in doubt, ask.** The gate is `site.reaches(section, need)`: the gateway's `reach`, or for a gateway without it a Dart copy of `Grants::any`/`covers` (`reachOfGrants`, `wyrm/rights.dart`) that, where it cannot tell (two chunks that both hold `$*`), takes them as meeting. A request in vain costs one refusal; a request skipped in error hides data without a word.
6. **A refusal is final for the life of the grants.** `LiveValuesService` and `LiveListsService` keep refused keys and do not open them again while they stay wanted. A key is asked again on *Try again*, when it leaves the set and comes back, on a new session, and when the grants change (`forgetRefusals`).
7. **`levelOn` reads a downstream key as the home site's** (`asOwn`), the first matching grant decides, capped by `max`. It stays the predicate for per-key control states.
8. **Navigation** (owner decision, exception to rule 8, recorded in `docs/studio.md` §2): a workspace the role cannot reach at all leaves the rail, and a route to it goes to Explorer. Explorer sections the role reaches nowhere are not drawn.

   | Workspace | Needs | Viewer | Operator | Engineer | Admin |
   |---|---|---|---|---|---|
   | Explorer | — | ✓ | ✓ | ✓ | ✓ |
   | Flows | `list` on some of `dataflows` | – | ✓ | ✓ | ✓ |
   | Links, Sites, System, Assistant | `list` on some of `sys` | – | – | – | ✓ |
   | History | — (watch groups for an admin; the recorded points the session reads for others) | ✓ | ✓ | ✓ | ✓ |
   | Access | — (full for an admin; "My access" for others) | ✓ | ✓ | ✓ | ✓ |

   The Assistant follows `sys` because it finds its agent link in `sys/links`; the agent link's root has no marker that would let it be found another way.
9. **History for non-admins** (owner decision): the watch-group screen is for an admin; another session sees "the recorded points it reads". Their source: the watch groups are in `sys/history`, which such a role does not reach, so Studio walks the tree from each section the role reads (`children`, breadth first, at most 2 000 nodes and 8 levels) and keeps every point with `has_history` (spec 02, laid by the SDK and the gateway's overlays) that the session may read. Every request of the walk is inside the role's reach. A pick shows the point on History's own trend, read with `read` on the point (ADR 0014 D2).
10. **"My access"** (owner decision): Access for a session that does not manage users shows the roles, `max`, the reach per section, the grants in order and each workspace not in the rail with what it needs. It reads nothing from the broker and does not poll; *See my access* opens it.
11. **Identical refusals in a window are one audit record with a count** (owner decision; noise reduction for the audit view). Identical = the same user, op and key. The first one of a window is written at once, as before. The same refusal again within 60 s is counted. When the window ends, one more record carries the count (`AuditEvent::Denied { repeats }`, journal detail `gateway repeats=<n> window_s=60`); a window with no repeats writes nothing more. A window ends after 60 s (the server sweeps every 5 s), when the same refusal comes after that, and when the gateway stops serving; `wyrmd` writes the open counts once more before its journal closes. A user has at most 64 windows of single keys at once (all users together 4 096); a refusal of one more key is noted under the key `(other keys)`, one window per op, so the number of records a user leads to in a window is bounded and the counts still hold every refusal (2026-12-22). A key is kept up to 512 bytes. The rule lives in the gateway crate (`refusals.rs`, a pure table that takes the time as an argument), so every place that records a refusal gets it.

## Decisions made while building (ADR 0029: decide, record)

- `features` is a map of booleans (`me_stream`), not a list: a client reads one field, an old client ignores it.
- `repeats` counts the refusals after the first, not the total.
- The `me` stream compares the whole document, not only the grants: a role or role-source change with the same grants is sent too.
- The rail keeps History and Access for every session; what they show depends on `admin`.
- When the rights change Studio shows a notice ("Your rights changed"), asks the refused keys again, reads the shown screens again, and leaves a workspace that left the rail for Explorer.
- The welcome lists only the steps the role reaches: flows and blocks need `dataflows`, links need `sys`.

## Options considered

- **Option 0 — only stop the repeats.** Necessary, not sufficient: the refusals per login and per tab show stay. Part of this decision.
- **Option A — Studio decides from the grants it has.** One more copy of the rule, which must also copy `as_own` and cannot see a downstream broker's `allow_config` or an action's level. Kept only as the fallback for a gateway without `reach`.
- **Option B — the gateway computes the reach.** Chosen: one source of the rule, right for downstream sites by construction, usable by any client. The section level is coarse: a role with only `dataflows/f1/**` gets `any = read`, `all = none`, is refused once on a list it cannot have, and keeps that refusal.
- **Option B′ — a generic "check these patterns" op.** More API that follows Studio's screens. Not now.
- **A request flag "do not audit".** Rejected: a client does not decide what is recorded.

## Consequences

- With the default roles, a login asks for nothing the role cannot reach. The rail shows Explorer, History and Access to everyone, Flows also to operators and engineers, and all 8 workspaces to admins.
- A role change shows in Studio within one recheck (≤ 15 s) on a gateway with `me_stream`; with an older gateway, at the next login.
- An old Studio with a new gateway: no change; its decoders ignore the new fields. A new Studio with an old gateway: the Dart fallback, and no push.
- Rule 8 has one exception: workspaces and Explorer sections. Their reasons are in "My access".
- A custom role with part of a section is refused at most once per key for each set of grants.

## Tests

- Rust: `reach` for the default roles, a narrow grant before a wide one and a `max` cap (`reach::tests`); `reach` against the proxy for a user whose grant names a downstream site and for a user with read-only `sys` (`reach_in_me_agrees_with_the_proxy`); the `me` stream at once, quiet while unchanged, within one recheck of a role change (`the_me_stream_follows_a_role_change_within_one_recheck`); `features` (`info_names_the_me_stream`); MCP `whoami` (`tests/mcp.rs`); the refusal window (`refusals::tests`) and its record in the journal (`repeated_refusals_are_one_record_with_a_count`).
- Dart client: decoders of `reach`, `admin`, `features`; the `me` stream over a fake transport and against the gateway example.
- Studio: refusals stay final in both services (`live_refusals_test.dart`); the reach fallback against the gateway's answers (`reach_cases_test.dart`); the rail by role.
