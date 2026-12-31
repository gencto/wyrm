# ADR 0087 — The rules of the big crates get one owner each

- **Status:** accepted · 2026-12-29 (the owner took every recommended answer, see "Decided")
- **Asked by:** the owner, item 7: unload the biggest nodes, `wyrm-admin`, `wyrm-flow` and `wyrm-gateway`; cut where a change is in the way, not for size.
- **Touches:** ADR 0084 (the admin in parts), ADR 0048 (updates, backups, claims), ADR 0083, 0085 and 0086 (packages, host grants, network and serial), ADR 0038, 0076 and 0077 (node types), ADR 0060 and 0078 (sign-in, viewers).

**How to read the evidence.** Measured at `bc5f3325` with `git log`, `grep`, `cargo metadata` and `cargo tree`. Nothing was compiled, so build times are not measured. Line numbers are of that commit. "Estimate" is marked. "Lines" are source lines with comments, without test modules.

## Context

### Size does not say where to cut

| Crate | Lines | Product crates that depend on it | Tests in `src` / `tests` |
|---|---|---|---|
| `wyrm-admin` | 34 300 | `wyrmd` | 301 / 0 |
| `wyrm-flow` | 25 800 | `wyrmd`, `wyrm-gateway`, `wyr`, `wyrm-mcp` | 150 / 147 |
| `wyrm-gateway` | 20 100 | `wyrmd` | 137 / 87 |

(`wyrm-ffi`, `links/agent` and `wyrm-mcp` also use one of them for tests.)

The biggest files, all lines / of them unit tests:

- admin: `restore_broker` 4 849 / 2 337, `backups` 4 264 / 1 584, `updates`
  3 196 / 717, `broker_update` 3 087 / 792, `registry` 3 061 / 1 325, `restore`
  3 027 / 1 193, `providers` 2 580 / 1 185, `control.rs` 1 231 / 0;
- flow: `engine` 4 401 / 1 660, `blocks/tables` 2 869, `blocks` 2 772, `def`
  2 429, `nodes` 2 071;
- gateway: `ws` 2 125, `lib.rs` 1 878, `devices` 1 614, `signin` 1 613, `http.rs`
  1 469.

Tests that need a whole crate: all of the admin's are unit tests, so each run
builds the crate, and its end-to-end tests are in `wyrmd`. Of the 19 test files
of the flow engine 7 start an engine; the others use definitions, nodes or the
catalog. The gateway's tests start a flow engine, so that dependency stays for
tests whatever is cut.

A second cut of the admin into crates would speed up nobody above it: only
`wyrmd` is there, and it needs all of it. The question is which rule a change
has to find in several places.

### Where changes meet

Commits since 2026-11-30, the day after `control.rs` was split by domain.
"Features" leaves out commits whose subject names an audit, typing, clippy, a
refactoring or performance; the filter is by words, so it is approximate.

| Crate | Commits (features) | Files in most feature commits | Pairs changed together |
|---|---|---|---|
| admin | 132 (105) | `providers` 26, `control.rs` 25, `runtime` 20, `restore_broker` 18, `install` 17, `links` 17, `restore` 16 | `control.rs`+`install` 14, `control.rs`+`runtime` 13, `restore`+`restore_broker` 11, `control.rs`+`links` 9 |
| flow | 50 (31) | `engine` 16, `runtime` 10, `def` 9, `nodes` 7 | `def`+`engine` 7, `nodes`+`runtime` 6 |
| gateway | 58 (46) | `lib.rs` 18, `http.rs` 16, `signin/api` 10, `signin` 10, `devices` 8 | `http.rs`+`lib.rs` 11, `devices`+`http.rs` 6 |

Over the whole time since 2026-11-15 the numbers are larger (`control.rs` 76 of
221 commits, `backups`+`restore_broker` 20), but most of that is the typing
audits and the time before the split. They are not evidence for a seam.

### How many places one feature touched

| Feature | Commit | Admin, flow or gateway files |
|---|---|---|
| Host grants of a link (ADR 0085) | `eeccbe7a` | 19 in the admin (one is a snapshot) |
| What a restore shows of them | `310c9166` | 7 in the admin |
| Serial ports and UDP asked for (ADR 0086) | `e683a2af` | 6 in the admin |
| Asks of a restore: other code, stored data | `cc655a89` | 7 in the admin |
| Table editors (ADR 0077) | `81bb982f` | 19 in the flow engine |
| Progress steps (ADR 0076) | `b357dcaf` | 14 in the flow engine |
| `repeat` (ADR 0076) | `aad4e555` | 12 in the flow engine |
| Tunnel listener (ADR 0080) | `346e8d7a` | 7 in the gateway, 1 of them new |
| Viewer records (ADR 0078) | `97a1dc06` | 5 in the gateway, 1 of them new |
| Session for one project (ADR 0078) | `7f5ec88a` | 9 in the gateway, 1 of them new |

The gateway takes a feature well: one new file with most of the code, small
hooks elsewhere. The admin does not when the feature is about what a link may
reach. The flow engine does not when a node is more than a pure block.

### The biggest functions

Admin: `access_control_with_peers` 307 lines, `install_restored` 177,
`update_package` 170, `install_package` 168, `replication_answer` 151,
`install_link` 151. Flow: `run_node` 172, `def::check` 163, `on_invoke` 148.
Gateway: `users::apply` 153, `ws::handle` 144, `serve_on` 137. Four of the six
in the admin are the ways a link or a package gets onto the broker.

### `Control`

It has 47 fields, two of them for tests only (not 27, as the request had it).
Direct use, `Admin`'s and `Registry`'s fields of the same names left out:

| Fields | Direct access | Through a method |
|---|---|---|
| `store`, `snapshot` | r/w `control.rs`; `store` also `trash` | `registry()` 138 calls in 28 files, `apply()` 59 in 15, `snapshot()` 10 in 4 |
| `cfg` | read in 28 files | |
| `audit`, `update_file` | `audit`; the journal also `runtime`, `sys_values` | `record()` 104 calls in 23 files |
| `pki`, `secrets` | `link_keys`, `enrollment`, `peers`, `runtime`, `links`, `restore`, others | |
| `supervisor`, `held`, `host` | `links`, `isolated`, `providers`, `install`, `restore`, `runtime` | |
| `peers`, `reload`, `started`, `stop` | `peers`, `runtime`, `sys_values` | `peers()` 21 calls in 9, `schedule_reload()` 25 in 9 |
| `role_grants`, `flow_config_key` | `control.rs` | `role_grants()` 5 files |
| `repo` | r/w `install`; read `control.rs`, `updates` | |
| **`inflight`, `closing`, `updating`, `link_ops`, `replacing`, `new_links`** | r/w `updates`, `runtime`, `install`; `broker_update` writes `inflight` and reads three others | `busy()` 15 calls in 6, claims 10 in 7, `replacing()` 7 in 2 |
| `paused_checks` | `updates` | |
| `standby_seen`, `standby_hold`, `standby_forks`, `term`, `arbiter_lease`, `storage` | `replication` only | `storage()` 3 files |
| `fetch_tries`, `failed_installs`, `settling`, `unbuilt` | `providers` only | |
| `embedded`, `busy_ended` | `runtime`, `providers`; `busy` | |
| `scheduler_keys`, `dql_keys`, `alarm_keys` | `link_keys` only | |
| `enroll_wake`, `enroll_seen`, `overlays_shown` | `enrollment` only; `declare` only | |
| `history` | `history`, `history/sinks`, `runtime`, `backups`, `restore`, others | |
| `backups`, `update` | `backups`; `broker_update` | `backups()` 4 files |

Most fields have one owner module already. The row in bold is the exception:
one protocol, seven sets and counters (the seventh is `Backups::copying`), known
to five modules.

### Locks

- `store`, then `snapshot` (`snapshot()`, `apply_then`). `apply_and_set_aside`
  and `clear_link_dir` rename files with `store` held, on purpose: who installs
  the same id sees either both or neither.
- `update_file`, then the journal's switch (`change_update`).
- Claims are sets that are tried, never waited for, so they cannot deadlock.
  Their order is the rule: **enter your claim first, then look at the others**.
  A backup that shows its links in `copying` and an update that claims a package
  cannot both miss each other.
- No std lock is held across an `await`. One comes close: `settling` is held on
  a blocking thread while `providers` stops processes and embedded links with
  `Handle::block_on`, and it includes the restore points.
- Async locks: `Running::turns`, one per link, held over the start or stop of
  that link. In the flow engine one `State` lock for all flows, held through
  deploy, reload, start, stop and remove of any flow.
- Gateway: std locks, and async ones only in `tunnel`, `pool` and
  `signin/people` (one per person). The setup has a lock apart from the users'
  store, on purpose.

### One rule in several places

| Rule | Places today |
|---|---|
| What an installer must see and accept | `install.rs:532`, `updates.rs` (`rights_asked`, `more_ports`), `restore.rs` (`package_asks`, `asks_of`, `take_host`), `restore_broker.rs:1655` with `params_reach` and `host_grants`; `HostAsk::decide`. Lists of text, four error variants `Asks` |
| The network list of a link's params | `ParamsReach` (ADR 0086) and `StoredParams::net_list` for updates; the first splits at commas and white space, as the runtime does, the second at commas |
| What a definition of a link must hold (id free, no secret in params, agent references, mode, driver takes the params) | `install_link`, `update_params`, `admit`, `check_restored`, `check_config_links`: the same five checks in different subsets. `update_params` lets the driver check the params of a WASM package; `install_link` and `check_restored` leave them to the start |
| The way back when a package version is replaced (restore points, `PreviousDef`, undo of a failed record) | `update_package` for a person, `install_file` with `make_way` for a file (ADR 0083) |
| A long step counts as in flight | `busy`, `busy_owned`, and by hand in `broker_update::update` |
| What a node type is | see seam 5 |

ADR 0086 is not finished. Its step 3 adds the action `use_package`, which moves
one link between the process and the component form of a package with
`Op::SetLinkPackage` and keeps its id, params, data and grants. The ADR does not
say yet what the action asks, claims or keeps for the way back. Whoever writes
it must answer that against the first four rows (an expectation, not measured).

## Decision

ADR 0084 left `Control` whole because a cut would put "an interface that has
one implementation" in place of methods. That stays true and is the test for
every seam here:

- **A concrete type that owns a state or a rule** needs no second
  implementation. It pays when several modules must follow the rule.
- **A trait or a table** is for what already has several implementations.
- What passes neither is not cut.

No new crate is proposed.

### Seams, by benefit over risk

| # | Seam | Kind | Benefit | Risk |
|---|---|---|---|---|
| 1 | Consent: `Ask`, `Asks`, `Accepted` | interface | high | medium |
| 2 | `Claims` | interface | high | low to medium |
| 3 | Actions beside what they call; the engine's rights in a module; routes per area | pure moves | medium | low |
| 4 | Replacing a package version: the shared pieces | interface | medium | medium |
| 5 | One declaration per family of node types | table | low to medium | low to medium |
| 6 | One check of a link's definition | interface | medium | medium |
| 7 | The staged restore as a module of files | pure move | low to medium | low |

### 1. Consent is a value

`control/consent.rs`:

```rust
/// One thing that code may do and a person must have seen.
pub(super) enum Ask {
    Network { entry: String, component: Option<String> },
    Serial(String),
    Grant(LinkGrant),
    Host(String),          // the words of ADR 0085: a grant, a directory by its path
    OtherCode(String),
    StoredData,
}
/// The asks of one operation, each with the link or package it is for.
pub(super) struct Asks { /* … */ }
/// Proof that the asks of an operation were answered. Its field is private.
pub(super) struct Accepted { /* … */ }

impl Asks {
    /// `Ok` when nothing is asked, with `accept` or without, as today. The only
    /// way to an `Accepted`.
    pub fn answer(self, accept: bool) -> Result<Accepted, Asks>;
}
```

- `ParamsReach`, `HostGrants` and a package's `Capabilities` stay the readers.
  They return `Ask`s in place of text.
- The steps that make rights real take `&Accepted`: `apply_rights`,
  `install_link` (in place of `HostAsk::Given`), and the step that writes the
  plan of a broker restore. A new caller of these does not compile without an
  answer. An image's `seed.json` has its own `accept` and goes the same way.
- Four paths do not come through these steps and stay as they are: a rollback
  adds no right; a link of `wyrmd.json5` and a certificate that is authorized
  write their op themselves; the move of a stored link onto its package
  (ADR 0083) keeps the rights it has.
- The words stay with each caller: one function from `Ask` to today's text of
  that path, and the four error variants keep their messages.

**Who gains.** A link author's new kind of right (a USB device, multicast) is
one variant, and the compiler names each place that must show it, so it reaches
an operator on every path. Studio can later draw asks as rows; that would be a
spec change and is not part of this ADR.

### 2. `Claims` owns the protocol of ADR 0048 §1.9

`control/claims.rs` holds the six fields of `Control` in bold above and the set
`copying`, and is the only code that touches them:

```rust
pub(super) struct Claims { /* one state per set, private */ }
impl Claims {
    fn package(self: &Arc<Self>, name: &str, links: impl FnOnce() -> Vec<String>)
        -> Result<PackageClaim, LinkError>;
    fn link(self: &Arc<Self>, id: &str) -> Result<LinkClaim, LinkError>;
    fn new_link(self: &Arc<Self>, id: &str) -> Result<NewLink, LinkError>;
    fn broker(self: &Arc<Self>) -> Result<BrokerClaim, LinkError>;
    /// What holds the broker now, in words, for the reasons `Claims` knows.
    fn holder(&self) -> Option<String>;
    fn copying(self: &Arc<Self>, links: BTreeSet<String>) -> Result<Copying, LinkError>;
    fn long_step(self: &Arc<Self>) -> Result<LongStep, LinkError>;
    async fn quiesce(&self, max: Duration);
    fn reopen(&self);
}
```

- `package` takes a function for the links, not a list. Today the links are read
  after the claim is in the set; a list from the caller would be read before it
  and would be a new race.
- `broker` looks at the packages and links in the sets, as `any_claim` does. The
  other reasons against an update of the broker (a running or sending backup, a
  staged restore on disk) are not claims: `other_job` keeps them and asks
  `holder` for the rest.
- `BrokerClaim` replaces `replacing(true)` with `replacing(false)` on each error
  path. A staged restore keeps it until the broker stops (`BrokerClaim::keep`).
- `Claims` holds no `Control`, so the guards need no `Arc<Control>` and the
  protocol is tested with threads and without a broker.
- `Control::claim_package` and the others stay as one-line methods.

**Who gains.** An action such as `use_package` states its claims in two lines.
An operator sees no change: the `busy` texts stay.

### 3. Three pure moves

- **Admin.** The six dispatch modules at `control.rs:752–1225` go beside what
  they call: `links_actions` to `install`, `link_actions` to `links`,
  `package_actions` to `updates`, `quarantine_actions` to `quarantine`,
  `broker_actions` to `admin_link`, `backup_actions` to `backups`. An action is
  then added in one module and in `actions.rs`. `control.rs` keeps `Control`,
  its configuration, its traits and `open` (about 760 lines).
- **Flow.** `engine.rs` holds the engine and, in lines 1042–1860 and 1903–2036,
  free functions that decide who may deploy, watch and trigger, and what a
  definition reaches. They go to `engine/rights.rs` and `engine/reach.rs`, with
  most of the 19 tests of the file (1 660 lines, nearly all about them).
  `wyrm_flow::{reach, command_targets, own_target}` keep their paths.
- **Gateway.** `signin`, `viewers` and `cut` have a `routes()` of their own.
  Users, devices, OAuth and the setup get one too, with their handlers out of
  `http.rs`; their `impl Gateway` blocks go out of `lib.rs` (accounts and
  grants, setup, `AuditEvent`). `http.rs` keeps the server, the errors and
  `invoke`.

### 4. Replacing a version of a package

A person's update is async, reads the links' keys before it and checks their
health after it. A file's update runs on a blocking thread before the links are
up. These two stay two. What they share becomes one type in
`control/replace.rs`:

- `PreviousDef` made in one place, from the old version, the points and one time;
- the audited restore point of each link, stopping at the first that fails;
- the undo when the registry refuses the record: component, directory;
- `drop_older_version`.

`use_package` of ADR 0086 is its third user. It takes an `Accepted` and a
`PackageClaim`, so it comes after seams 1 and 2.

### 5. One declaration per family of node types

A pure block is in good order: its name in `blocks.rs`, its shape, its
calculation and its catalog row. Everything else (sources, readers, commands,
steps, `run`, `repeat`, `map`, table editors, `publish`, `wasm`) is known by
name in up to ten functions: `fixed_ports`, `module_ports`, `declared_ports`,
`check_script`, `build_with`, `read_fields`, `triggerable`, `needs_perm` in
`nodes.rs`, and `inputs`, `events`, `kind` in `trigger.rs`. `load_history` is a
text in seven places of four files, tests not counted.

These families exist and are several, so a table passes the test of ADR 0084:

```rust
/// What the compiler, the catalog and the runtime ask of a family of node types.
pub(crate) struct Family {
    pub has: fn(&str) -> bool,
    pub fixed: fn(&str) -> Option<Ports>,
    pub ports: fn(&str, &Map) -> Result<Ports, ConfigError>,
    pub check_script: fn(&str, &Map) -> Result<(), ConfigError>,
    pub build: fn(&Build<'_>) -> Result<Box<dyn Node>, ConfigError>,
    pub fires: fn(&str) -> Fires,     // trigger inputs, events, kind
    pub reads: fn(&str) -> &'static [(&'static str, &'static str)],
    pub command: fn(&str) -> bool,
}
static FAMILIES: &[Family] = &[/* core, blocks, readers, commands, steps, repeat, map, edits */];
```

The functions above keep their names and look the family up. Special rules of
the compiler (`delay` breaks a cycle, `window` has a memory bound, `repeat`
splits into two) stay in `def::check`: each is one rule of one type.

**Who gains.** A new reader, command or trigger block is one module and its
catalog rows. A family left out of one question does not compile. The table does
not help a new construct of the compiler: in the commits of `repeat` and of
progress steps `nodes.rs` changed by about 16 lines, and the work was in `def`,
`runtime`, `engine` and modules of their own. So the benefit is limited to the
kinds of node that exist.

### 6. One check of a link's definition

`control/definition.rs` has `Definition::check(&self, ctl, against) ->
Result<Checked, DefinitionError>` for the five checks in the table above.
`against` says which case it is: a new link, an edit, an admitted certificate,
a restore, `wyrmd.json5`. Each case lists the checks it runs, so today's
differences are visible in one `match` and are kept. `DefinitionError` turns
into each caller's error with today's text.

It comes after seams 1 and 2: `install_link`, which it changes most, is changed
by both.

### 7. The staged restore as files

`restore_broker.rs:34–1265` has two halves: what a file of a backup is and where
it goes (`Place`, `place_of`, the gates), and the plan that the next start
applies, commits or undoes (`apply_pending`, `commit_pending`, `undo_pending`,
`take_failure`). Neither takes `Control`; `wyrmd` calls the second half before
any store is open. They become `restore_broker/{place,pending}.rs`. They cannot
go into `wyrm-backup`: they open the stores of the history, the storage and the
secrets.

### What is not cut, and why

| Not cut | Why |
|---|---|
| `Control` into services with traits | One implementation each. `store`, `snapshot` and the journal are the one order every change follows |
| `attach`, `quiesce`, rebuild | The order of steps is the rule; `runtime.rs` holds it in one place |
| `registry.rs` (3 061 lines, 1 736 without tests) | One `State` with its ops. Split by op, the replay order would be in several files |
| `acl.rs` | 307 lines in one function read as one list of rules, checked as a whole |
| The admin into more crates | Only `wyrmd` is above it, and each remaining part needs the registry or a session |
| A trait per backup section | The matches over `SectionName` are exhaustive, so a new section already fails to compile where it is missed. A restore is one plan over all sections (keys decide how the stores open), not a loop over independent ones |
| `backups`, `updates`, `broker_update`, `providers` by size | Each is one subject from its request to its job, and features meet in them through seams 1, 2 and 4, not through their length. `backups` with `restore_broker` was mostly changed by the typing audits; look again after those seams |
| A crate for flow definitions | `def::parse` needs `catalog` (echoes, constants) and `nodes` (targets), and they need the rest. `rhai` and `wasmtime` reach `wyrm-gateway` and `wyrm-mcp` only through `wyrm-flow`, for three functions, but the cut means new error types and a second catalog |
| Blocks, runtime, progress and repeat as crates | Their modules use each other in a circle: `nodes`, `blocks`, `edits`, `catalog`, `def` |
| The lock of the flow engine | One lock per flow is a change of behaviour with its own measurements, not a cut |
| Company sign-in as a crate | `users.rs` stores the types of `signin/store.rs`, and sign-in writes users and devices |
| `Principal`, `Rights`, `tokens_for` | One place decides what a session may do. It must stay one |
| A type for a log-in attempt | Four callers count and audit in ways that differ on purpose (a directory that does not answer is no failed log-in). Worth it with the next sign-in method, not before |
| Standby, `providers`, own-app and enrollment fields of `Control` into structs | Each has one owner module already: tidiness. Do it when a step changes that module anyway |

## Consequences

- Nothing changes on the wire, in the tree, in the stores or in `wyrmd.json5`.
  No SCHEMA number moves.
- `Control` has 42 fields in place of 47: six leave, `claims` comes.
- A refusal keeps its text and its status. Tests hold them.
- The crates get no smaller. What a change must find gets smaller.
- Not promised: faster builds. Nothing was measured, and moves inside a crate do
  not change what cargo rebuilds.

## Steps

Each step is one pull request that can be merged alone and leaves `main` whole.
Lines are estimates: moved / changed.

**Check M (a pure move).** The removed and the added lines, sorted and without
indentation, are the same but for `use`, `mod`, visibility and `super::` lines;
the diff of the rest is in the pull request. Entries of
`tool/rust_rules_baseline.json` are by file, so they move with the code and the
sum per rule does not grow.

| Step | What | Moved / changed | Check |
|---|---|---|---|
| 1 | Dispatch modules out of `control.rs` | 470 / 40 | M; the snapshot of `sys` actions |
| 2 | `engine/rights.rs`, `engine/reach.rs` with their tests | 2 550 / 60 | M; `-p wyrm-flow` |
| 3 | **Pin the asks.** One table test: the same package and link through an install, an update, a link backup and a broker restore; the exact list of each | 0 / 250 | the test passes on `main` with no product change |
| 4 | `Ask` and `Asks` under the four builders; the texts by path | 0 / 450 | step 3 unchanged; the tests of every error text |
| 5 | `Accepted` required by the steps that give rights | 0 / 250 | the field is private and `answer` is the only constructor; step 3 unchanged; `e2e_packages`, `e2e_backups` |
| 6 | `Claims` with the sets, guards and long steps | 330 / 300 | the claim tests of `updates`, `backups` and `broker_update` unchanged; a new test with threads, only for the pairs that look at each other today |
| 7 | `control/replace.rs` for both ways to a new version | 120 / 200 | tests of `providers` and `updates`; a new one: both ways leave the same `PreviousDef` for the same input |
| 8 | Gateway: routes and handlers per area | 650 / 80 | M; a new test that lists method and path of every route, added first |
| 9 | Gateway: accounts, setup and `AuditEvent` out of `lib.rs` | 750 / 60 | M; `-p wyrm-gateway` |
| 10 | `Family` table | 0 / 500 | first a table test of `inputs`, `events`, `kind`, `triggerable`, `read_fields` and `needs_perm` for every type of the catalog; it, `every_block`, `refusal_texts` and the catalog's output unchanged |
| 11 | `restore_broker/{place,pending}.rs` with their tests | 1 700 / 50 | M; `e2e_backups` |
| 12 | `Definition::check`; first a table test of today's refusals by case | 0 / 500 | the table unchanged; tests of `install`, `links`, `quarantine`, `restore` |

Order: 3, 4, 5, 6 and 7 follow each other and come before step 3 of ADR 0086.
Step 1 goes first because the others change what it moves. 2, 8, 9, 10 and 11
are free. 12 is last.

Three changes of behaviour are **not** in these steps. Each is a pull request of
its own after the seam exists:

- `StoredParams::net_list` goes and updates read the network list with
  `ParamsReach`. An update no longer asks again for an entry that the link has
  in a list with spaces.
- An install and a restore let the driver check the params of a WASM package, as
  an edit does. A wrong param is then refused before the link is installed, not
  at its start.
- A restore or an update of the broker looks at `new_links` too. Today
  `any_claim` looks at packages and links in operation, not at a link whose id
  is only being taken. Step 6 keeps that.

Tests: by the owner's rule of 2026-12-22 each step runs the touched crate, and
the whole suite runs once at the end of the volume.

## Questions for the owner

1. **Are seams 1, 2 and 4 built before step 3 of ADR 0086?** Recommended: yes.
   That step adds an action on the same rules; after it there is probably one
   more place to change.
2. **Do the texts of the asks stay different by path?** Recommended: yes in
   these steps, so that a test can prove nothing changed. One wording later,
   together with Studio.
3. **Are the three changes of behaviour above wanted?** Recommended: yes, each
   alone, with a line in the release notes.
4. **Should `wyrm-gateway` and `wyrm-mcp` lose `rhai` and `wasmtime` from their
   dependencies?** Recommended: not now. First measure the clean build of
   `wyrm-mcp` alone; if it matters, a cargo feature for the `wasm` node is
   smaller than a new crate.
5. **Do the pure moves (1, 2, 8, 9, 11) go in while other branches are open?**
   Recommended: each right after the branches on that file are merged. They are
   cheap to make again and dear to rebase over.

## Decided

The owner, 2026-12-29, took the recommended answer of each question, with one
change of order:

1. Step 3 of ADR 0086 was already being built, so it is finished first; steps 1
   to 7 here follow its merge. The seam of consent then has one place more to
   take in.
2. The texts of the asks stay different by path in these steps.
3. The three changes of behaviour are wanted, each as a pull request of its own.
4. `rhai` and `wasmtime` stay in the dependencies of `wyrm-gateway` and
   `wyrm-mcp` until a clean build is measured.
5. A pure move goes in right after the branches on that file are merged.

*If wrong:* the moves can be moved back. `Claims` and `Family` keep the old
function names in front, so they can be inlined again. `Accepted` is the one
that costs: if a caller of those steps has no answer to give, the model of who
decides is wrong, and step 5 stops there while steps 3 and 4 stay useful.

## After PR #304 and step 1 (2026-12-30)

Facts for whoever builds the next steps, read in the code at `fe67dd55`. The text above is as it was
accepted.

**Step 1 is done** (PR #305). The six dispatch modules are in `control/{install,links,updates,
quarantine,admin_link,backups}.rs`; `control.rs` went from 1 258 to 815 lines.

**Consent (steps 3 to 5).**

- A rollback asks too: `marks_back` finds the params that hold an address for the kept version and
  not for the present one, and `RollbackError::Asks` says them. So "a rollback adds no right" holds no
  more, and the variants `Asks` are five: install, update, rollback, link backup, broker restore.
- When `marks_back` finds something, the rollback of the health check has nobody to ask
  (`accept: None`): it is refused when a link has no restore point to apply; else it goes on with
  `PendingRollback::unasked`, and a link whose data does not come back is held. `Accepted` needs a rule
  for this case.
  Step 5 gives it one: the health check gets no `Accepted`, but `RollbackLeave::DataComesBack`, and only
  when each link has a restore point (`Asks::answer_rollback`).
- `Accepted` keeps the asks that it answered. `apply_rights`, `Admin::put_on` and `Accepted::gives` (the
  host grants of a new link) give a link only what is among its asks, and end with an error for anything
  else. The host grants and the marked params of a seed package are the choice of who made the image:
  `Asks::by_image` puts them in without a question.
- A new link of a driver component is asked for the marked params of the component, in the row that an
  update has for new ones.
- A new link by the name of its driver (`links ▸ install`, `upstream ▸ add_output`) on an installed
  package has the asks of a new link that comes with the package (`asks_of_new_link`), and gets what they
  name: the network list and the grants too. A `net` among the params of the person takes the place of the
  package's, which is then neither asked for nor given. A driver of the build asks for nothing.
- An update whose accepted rights are not all applied is one that failed: with an automatic rollback it
  goes back, else its report is `failed` with the reason, also when each link answers. That the answer is
  for all that the links get is checked before anything stops. The network entries of a link of
  `wyrmd.json5` are not applied and do not count: the file has them.
- `use_package` is one more path that asks. It has no variant: its text goes straight into a
  `LinkError`.
- `Ask` needs variants for what is asked today and is not in the sketch: marked address params, marks
  that are not known, connections whose addresses cannot be told (`untold`), the network of this host,
  params that cannot be read, and a count of serial ports (a package names no path).
- The network of this host has two texts since the pull request that adds this section, by what the
  process reads: a driver has no net list; a portable app has one, and its own code keeps to it.
- `&Accepted` belongs on `Admin::put_on`, not on `Control::set_package`: `move_link` calls that one
  for the system, with nobody to ask.
- `use_package` reads the net list of a link through `updates::missing_rights`, so the change of
  `StoredParams::net_list` to `ParamsReach` reaches it.
- The table test of step 3 covers a rollback and `use_package` too, the latter for a driver and for a
  portable app.

- A backup over a link that is here asks for the packages that the link did not run, as an edit does. Its
  rights are a `Given` before anything stops. `write_plan` compares what the links of the backup open
  with the answer.
- The first install of a package asks for the links that name it already: they are its links from then on.
  Each has a row for the code itself, whatever rights it has. Who made an image wrote its seed and its
  `wyrmd.json5`, so a seed asks nothing for a link of that file; a stored link asks as for any install.

**Claims (step 6).**

- `use_package.rs` has a private `struct Claims`; one of the two needs another name.
- It holds a long step, one link and one or two packages, taken in that order. They go into a task that
  outlives the request, so the guards must be owned.
- `Control` has 48 fields now (`package_in_config` came). Six leave and `claims` comes: 43, not 42.
- As built: the struct of `use_package.rs` is `Held`. `copying` takes a function that names the package
  of a link, called when the links are in the set: a backup looks at the packages of its links too.
  `BrokerClaim::keep` is called where the work ends (the thread that stages a restore, which also asks
  for the stop, and the task of the broker's update), so the claim does not depend on who waits for the answer.
- One more claim, `Edit`: a short change of a link's definition. What is read under it is what is
  written over; an operation on the link or its package and an edit refuse each other, two edits do
  not. It is taken after every wait of the action and given back before a restart. `update`,
  `rollback`, `grant`, `accept_grants` and `log_level` of a link write under it, and the move of a
  stored link onto the package of its driver; `edit_of` also compares the link
  with what was read. A backup does not look at it: it copies files, not the definition.
- `log_level` of a link that is no process goes through during the health check of an update
  (`Claims::edit_in_check`): it gives no right and restarts nothing. A process restarts for it, which the
  check would take for a fault, so there it is `busy`.
- A link may run several packages (`params_reach::packages_of`). An operation takes a package only when no
  other one has a package that shares a link with it, so one health check at a time judges a link and one
  rollback puts its data back. An operation on several takes them together (`Control::claim_packages`).
- An edit has the packages whose components it adds, and their asks are answered, before the params are
  written; the move of a stored link has the package that it goes onto. So the links of a package do not grow while its update is checked, and a rollback reads
  `links_of` again: the same links for the health check, and for a person also those that came later.
- `links ▸ install` and `add_output` of a driver hold the packages from the versions that they ask for
  until an embedded link has started; for a process link, until its start is asked for (`Rebuild::Links`); its grants are in its first record. `upgrade_links` takes the links that the update asked for.

**One check of a definition (step 12).** As built in `control/definition.rs`:

- `Against::rules` gives each case an ordered list of rules: a definition with two faults is told the
  first one, and the order is part of what a caller sees. The table test `control/refusals.rs` pins the
  status, the text and the order by path.
- `check` takes `Here` (the host, whether there is a listener, who has which id) and not `Control`:
  `wyrmd check` and the start of the broker check `wyrmd.json5` before there is one.
- An install asks between the rules and the look of the driver, and the answer changes the params. So
  `check` gives a `Checked`, and `Checked::takes` lets the code of the link take the params that will be
  stored, on a blocking thread, with the directories that they name.
- With the callers stay what is not of the definition alone: the package that a driver runs from, a link
  of `wyrmd.json5` that is not edited, and a backup of another driver than the link has.

**Replacing a version (step 7).** `use_package` takes no restore point and writes no `PreviousDef`:
both packages stay installed, and the way back is the same action. As it stands it is not the third
user of `control/replace.rs`.
