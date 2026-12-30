# ADR 0088 — Guaranteed commands

- **Status:** deferred · 2026-12-30 (proposed the same day)
- **Deferred by the owner, 2026-12-30:** not built for now. The scheduler's own write, confirm and retry covers the
  need of today, and the scheduler is not refactored. The text stays as the design to start from; its questions are
  not answered. Nothing in `spec/` or in the code changes because of this ADR.
- **Asked by:** the owner, 2026-12-30: (a) a notice of the outcome of commands a data-flow sends and of logic an
  upstream broker deploys below; (b) a way to guarantee that a command is delivered; (c) one "write, confirm, retry"
  machine, not a second copy of the scheduler's.
- **Touches:** ADR 0008 (flow rights), 0018 and 0075 (requests and flows from above), 0022 (scheduler), 0029 decision 3
  (`jti`), 0034 (alarms), 0036 (standby), 0040 §2 (action block), 0045 (flow counters), 0082 (where shared code lives);
  spec 01, 04, 05, 06.

**How to read the evidence.** Line numbers are of main `20057383`. Nothing was compiled or measured for this ADR.
"Estimate" and "not checked" are marked. "Command" means a `~set` or a `~act/*`.

## Context
### What a sender learns today
- **One request, one answer.** `set` and `invoke` are a Zenoh query with a status in the reply
  (`wyrm-client/src/lib.rs:787`, `:802`), 10 s by default (`:52`). They are never repeated. `docs/operations.md:20` says
  it for a restart: "the caller gets an error and repeats it".
- **No reply is ambiguous, in both forms.** `no_reply` (`:428`) looks at the owner's token *after* the query went out:
  gone is `disconnected`, there is `timeout`. Neither says that the command did not run. Only a token that was absent
  before the send says that.
- **An answer can be ambiguous too.** A driver answers `timeout` for a write not started in time and for a write that
  timed out on the device, and `disconnected` for a transport error in the middle of a write
  (`wyrm-link-sdk/src/driver/framework/owner.rs:900`, `:929`–`:943`). `ClientError` (`lib.rs:64`) does not tell an
  answered `timeout` from no reply.
- **`ok` means the driver's write returned.** The point is read back and published before the reply, but not compared
  with what was written (`owner.rs:956`–`:979`).

### In a flow
- `set` and `invoke` wait for the answer and give the events `sent`, `ok`, `error {code, message}`
  (`wyrm-flow/src/commands.rs`). `~val.stats.commands` has totals of the flow (spec 06, Metrics). A step gets the
  outcome if the block names one (ADR 0076). The tree has no result per block, and a failed `set` is logged at `debug`
  only (`commands.rs:486`).
- `invoke` holds 256 calls in memory, then answers `busy` (`:86`). `set` keeps the newest value only: a waiting one is
  replaced without a word (`:471`, `:493`). `on: change` notes a value as written before its answer (`:398`), so a value
  that failed is not written again until it changes.
- The queues belong to a run of the flow. Every start of the broker and **every ACL rebuild** deploys the stored flows
  again (spec 06, Metrics, "Reset"), so installing a link empties them.
- Flows reach sites below since ADR 0075: actions (0.2.41), sets and a deploy (0.2.51), only at `maxperm: config` and
  with `allow_flow_config` there. Delegated decision 8 (no other site, no `sys/**`) holds for `write` flows. So a deploy
  is not the only cross-site command.

### A deploy below
- A person's deploy is one `invoke` of `wy/<d>/dataflows/~act/deploy` over the peer link. It carries proofs that live at
  most 15 min and are taken once (spec 04, ADR 0008). Site offline: it fails.
- A version not above the current one is refused (`wyrm-flow/src/engine.rs:859`), so a repeat after a lost reply is
  refused although the first try was applied.
- `launch` returns nothing: an error of the start goes to the flow's `error` (`engine.rs:769`, `:816`) while `deploy`
  answers `ok` (`:919`–`:922`). The caller sees it only in `~val`.

### What can carry a guarantee
- **`jti` is not an idempotency key.** Each request gets a new one, and a second use is refused, not answered with the
  first outcome. The cache is in memory (spec 04, 0.2.11).
- **One responder runtime.** Links, `sys`, `storage` and `dataflows` are served by `wyrm-link-sdk/src/runtime.rs`:
  `authorize` (`:1324`), `set` (`:1523`), `invoke` (`:1597`). The Rust and Dart decoders pass over an unknown attachment
  key, so an older responder would run a repeat.
- **`wyrm-state` never deletes its WAL** (`wyrm-state/src/lib.rs`, module header). A record per command there would stay
  for ever. `wyrm-storage` keeps its nodes in redb, which frees space.
- **Audit.** The executing broker journals each command its responders answer (`runtime.rs:1478`,
  `wyrm-admin/src/control/audit.rs:108`), sent once, best effort (ADR 0029, decision 7). The issuing side writes
  nothing.
- **Budgets of ADR 0007 do not limit commands.** They downsample `~val` puts upwards. They can also drop the very sample
  a sender above waits for as a confirmation.

### The scheduler's machine
`links/scheduler/src/targets.rs` (1 688 lines): confirmation `read_back | feedback | ack` (`:62`), `map` and `tolerance`
(`same`, `:235`), retries 1 s doubled to 60 s ±20 % (`:716`), states `pending | writing | confirmed | retrying |
override | disabled`, 50 writes in flight, one write per target in flight, one writer per point (`:1315`). It is
synchronous, driven by events, and also built for wasm32. It never replays: after a restart it computes the state from
the definition. So its deadline is the next transition (`until`), and its durable form is the definition itself.

## Decision
A plain `set`, `invoke` and `deploy` stay as they are. A guarantee is asked for per block or per deploy, always has an
end time, and always ends in one visible state.

### 1. What is promised
**At least once until an end time, run once where the responder can prove it, and an honest `unknown` where it cannot.**
"Exactly once" is not promised: a responder that restarts between the run and its reply cannot be asked.

A guaranteed command carries a new attachment field:

```
15 cmd = { 0: lane bstr(16), 1: n uint, 2: until uint (unix s), 3: ledger bstr(8) }     request only
```

- **`lane`** is one queue of one sender: a block of a flow. It is random and kept with the waiting commands. **`n`**
  counts in it from 1. The pair is the command's **id**. It stays the same from try to try until an answer says that the
  command ran or may have run; only a further try after such an answer takes the next `n`.
- **`until`**: the responder refuses the command after it (`out_of_range`, not run), and one more than 24 h and 15 min
  ahead (the margin is for clocks). A command stuck in a queue on the way is then not run late.
- **`ledger`** is the number of the responder's memory. It is random, made with the memory, and shown as `attr.ledger`
  in the root's `~meta` beside `attr.check`. No attribute: the responder does not know the field, and the sender never
  repeats an ambiguous `invoke` there.
- `jti`, `exp` and the token do not change: each send has a fresh token, and the ledger is asked only after the token
  passed. There is one entry per `(sub, request key, lane)`, so another caller can neither read nor block it, and memory
  grows with the number of blocks, not with the rate of commands.

What the responder answers:

| Case | Answer |
|---|---|
| no entry for the lane, or a higher `n` than its entry, which has ended | runs the command; the new entry replaces the old one |
| a higher `n` while the entry's command runs | `busy` |
| the same `n`, ended | the first outcome, not run again; the audit record has `repeat: true` |
| the same `n`, still running | `busy` |
| the same `n`, another body | `invalid_parameter` |
| a lower `n` (an old try that came late) | `out_of_range`, not run |
| the same `n`, its run ended without an outcome (a rebuild or a panic in the middle) | new status `0x2C outcome_unknown`, not run |
| another ledger number (the responder restarted) | `outcome_unknown`, not run |
| a stream action | `not_supported`: a guarantee is for one answer |
| ledger full | `resource_exhausted`, not run: an entry is never dropped early |

**What it remembers.** The outcome of the last command of each lane that was handed to the driver, until its `until`,
except the statuses that mean "this request was not run": `busy`, `rate_limited`, `resource_exhausted`, `not_found`,
`permission_denied`. Spec 04 then says so of each of them. Whether every driver keeps to that was not checked; step 5
does it. A result over 256 bytes is not kept: a repeat answers `ok` without it.

**Bounds.** 4 096 lanes per responder, a quarter per `sub` (the shape of the `jti` rule). Estimate: at most 1.7 MiB,
taken only as used. The ledger is in memory and belongs to whoever starts the responder (the broker for its own links,
`process.rs` for a process link), not to one `spawn`, so an ACL rebuild keeps it. A run that such a rebuild cuts off
must mark its entry, or repeats would get `busy` until the end time.

How the sender reads an answer:

| Answer | `set` | `invoke` |
|---|---|---|
| owner's token absent before the send | not sent, `pending` | the same |
| one of the five "not run" statuses | again, same `n` | the same |
| `invalid_message`, `invalid_parameter`, `not_supported`, `out_of_range` | `failed`; past the sender's own `until`: as at the end time | the same |
| no reply | again, same `n` | with a ledger: again, same `n`; without: `unknown` |
| answered `timeout`, `disconnected` | again, next `n` | `unknown`, or again if `repeatable` |
| `outcome_unknown` | again, next `n` | again if no earlier try is without an answer; else `unknown`, or again if `repeatable` |
| `internal_error`, a user-defined code | again, next `n` | `failed` |

At the end time the state is `expired` if no try can have run, else `unknown`. `not_found` and `permission_denied` are
tried again because both pass by themselves after a reconnect: a link has not declared the point yet, or a site below
has not learned the flow key yet (up to about 10 s and one rebuild, ADR 0075).

*Rejected.* The id as a token claim: the signature adds nothing to a lookup bound to `sub`, and every token source would
change. `jti` as the key: it must be single-use. A ledger on disk: a write per command on every responder, also in WASM
and on boards, for the one case that `unknown` names. An entry per command: one `set` a second with an hour to live
needs 3 600 of them. No id for `set`: harmless for a register, but a point whose write publishes a message sends it
twice.

### 2. One machine: `crates/wyrm-command`
A crate with no I/O, clock, timer or async, on `wyrm-core` only. It has the form of `wyrm-schedule`. Events go in
(`begin`, `sent`, `reply`, `sample`, `due`, `cancel`, each with `now`), effects come out (`Send`, `WakeAt`, `Watch`,
`State`, `End`).

```
pending -> writing -> confirmed
   ^          |  \-> retrying -> (writing)
   |          |
   +-- from any of the three: override | failed | expired | unknown | cancelled | replaced
```

- **Why a crate of its own.** The scheduler is wasm32 and synchronous on `Host`; the flow engine is tokio on
  `WyrmClient`. `wyrm-client` cannot be a dependency of the first. `wyrm-link-api` would put link code under the engine.
  It is not a family core, so rule D1 lets `crates/wyrm-flow` use it.
- **Confirmation.** `ack` (an `ok`), `read_back` (the point shows the value), `feedback` (another key shows the expected
  value), with `tolerance` and maps, by the scheduler's rules. A sample that is not `good` confirms nothing. No match 10
  s after the `ok` is a failed try. Backoff is the scheduler's, from the same hash.
- **Order.** `set`: one entry per block, one write in flight, the newest value wins; the older one ends as `replaced`,
  or as `unknown` when a try of it has no answer. `invoke`: strict order per block; the next call waits until the one
  before it has ended.
- **The caller owns** the queue's bound, storage, subscriptions, tokens and publishing.

*Rejected.* A `guaranteed` method on `WyrmClient` (tokio only, and the scheduler keeps its copy). A command service in
the broker that others call (a second hop that itself needs a guarantee, and a holder of everybody's rights).

### 3. In a flow
New fields of `set` and `invoke`, all without a port, so the deploy checks what will run:

| Field | Values | Meaning |
|---|---|---|
| `deliver` | `once` (default), `retry` | `once` is today's behaviour |
| `expire_s` | 1 … 86 400, required with `retry` | deliver until; then `expired` |
| `confirm` | `ack` (default), `read_back`, `feedback` | the last two for `set` only |
| `feedback`, `tolerance` | a key, a number | as a scheduler target |
| `keep` | `memory` (default), `disk` | section 4 |
| `repeatable` | bool, default false, `invoke` only | the author says that a second run does no harm |
| `if_changed` | `skip` (default), `write`; with `read_back` or `feedback` | the point changed while the command waited (section 7) |

- `read_back` and `feedback` read a key, so they are sources: step 9 and the deployer's `read` apply. On a site below
  they are read with `get ~val` after the `ok`, not by a subscription, because a budget of ADR 0007 may drop the sample.
- `ok` fires at `confirmed`, `error` once at every other end but `replaced` (only counted: the newer command reports),
  `sent` at the first send. Steps (ADR 0076) and `stats` keep working. A new output `state` gives the states of section
  2.
- `written` of `on: change` is set at `confirmed` for these blocks, so a lost value is not forgotten. The value that
  waits already is not queued again and gets no new end time.
- Two `retry` sets on one point are refused, in one flow and between the flows of the site. A schedule or a person that
  writes the point is not detected, as today.
- Inside a `repeat` block `retry` is refused in the first version: its rows share one target, and "newest wins" would
  drop rows. In copies made by `each` it is allowed.
- **Rights.** Nothing is signed ahead. `FlowTokens` (`engine.rs:1511`) mints a token per send, and the guard of ADR 0075
  §5 asks for the deployer again before every try on a site below. A `write` flow keeps its commands after its deployer
  loses rights, as ADR 0008 accepts for the flow itself.

### 4. The outbox
**Where.** In `FlowHost` (`engine.rs:126`), which outlives a rebuild. `keep: memory` is a map there and is lost with the
process. `keep: disk` is a redb file `flows/outbox.redb`, one record per waiting command, deleted when it ends.
Principle 3 allows it: a command that waits is the broker's own state.

**What is written.** Flow, node, target key, body, `lane`, `n`, `until`, ledger number, state, tries. Never a token. An
action's arguments can hold a secret, so a deploy refuses `keep: disk` for an action with an `editor: "password"`
parameter, and also when the action's `~meta` cannot be read at that moment.

**When.** Written when the command is accepted; again before the first send, with the ledger number, and when that
number changes; deleted at the end. So three commits per command, two when the number is known at once. A restart of the
broker also empties the ledgers of its embedded links: an `invoke` there that had no answer yet ends as `unknown`. A
`set` on disk is taken at most once a second per block, the newest value wins in between. Estimate, to be measured in
step 8: 30–90 KiB of flash per command, so 1 command a minute is 40–130 MB a day. Studio shows that hint beside the
field.

**Bounds.** 256 waiting calls per `invoke` block, 4 096 entries and 16 MiB per site, 64 KiB per body. Full: the new
command ends at once as `error` `resource_exhausted`. A waiting one is never dropped.

**What ends or keeps a waiting command:**

| Event | Waiting command |
|---|---|
| ACL rebuild, reload | kept |
| Deploy of a new version | kept if the node's config hash is the same (as node state), else `cancelled` |
| `stop`, `remove`, `enabled: false` | `cancelled` |
| Restart of the broker | `disk`: goes on with its `lane` and `n`; `memory`: gone, as today |
| Restore of a backup | gone: the outbox is not part of a backup |
| Failover to a standby (ADR 0036) | gone in the first version; the section "not replicated" says so |

A restart that resumes a command is not a run "at the start" (ADR 0040 §2): it began before. If the clock is before a
record's birth (a board without RTC), nothing is sent until it has passed it. A clock too far ahead lets commands
expire, which is the safe side.

*Rejected.* `wyrm-state`: its WAL keeps every record for ever. Node state of the flow: it is flushed every 30 s, not
before a send. An outbox for process links: no link needs one now. The scheduler computes again, and history sync and
the uplinks have their own journals and queues.

### 5. What a person sees
- **`dataflows/<id>/commands/`**, a folder for every flow with command blocks:
  - `last` (map): `{<node>: {state, target, code?, message?, attempts, t, until?}}`, never the value. Node ids of custom
    blocks hold `/`, so a key per node does not fit spec 01; a map does. For a `once` block the entry changes only when
    its outcome changes, so a flow that writes well every second publishes nothing. At most one put a second, 256
    entries (not ok first), then `more`.
  - `waiting` and `failed` (numbers): commands that have not ended, and blocks whose last command did not end well. The
    next good one lowers `failed`.
- **`~val.stats.commands`** gets `retried`, `expired`, `unknown`, `cancelled`, `replaced`.
- **Notice.** No new channel and no call from the engine to the alarm link: an `out_of_range` watch with `max: 0` on
  `…/commands/failed` makes the record, and the messengers take it from there. The embedded alarm link already reads
  `dataflows` (`docs/alarm.md` §2).
- **Cancel.** `dataflows/<id>/~act/cancel_command {node}`, level `write`, with the caller's right on the target as
  `~act/trigger` asks it.
- **Audit on the issuing side.** One record at the end of a guaranteed command, on the engine's own audit key: a new
  `LinkOp::Command` with target, `args_hash`, state, tries, `lane` and `n`. The record of the executing side carries the
  same pair, so the two can be joined. Plain commands get none.

Without `deliver: retry` this section already answers wish (a) for the commands of every flow that exists. The half
about deploys is the new answer of `deploy` in section 6.

### 6. A deploy that waits for its site
**The answer says more.** `deploy` returns `{version, state, error?}` after the launch, and its status stays `ok`: the
definition is stored and has replaced the old one. Clients that ignore the body see no change.

**A version guard.** `deploy` takes `if_version`: the version that must be there now, 0 for none. Else
`invalid_parameter`. Without it, a version queued on Monday could replace what the site's own engineer deployed on
Tuesday. An older engine refuses the unknown argument, which is safe.

**Placing.** New actions on the upper broker's `dataflows`, level `config`:

- `place {site, def, expire_s, if_version?, proofs}`; `expire_s` at most 30 days. One entry per `(site, flow id)`, the
  newest wins. Without `if_version` the entry takes the version it reads now; if the site cannot be read now,
  `if_version` is required.
- `placements` (level `read`): `{site, flow, version, state, by, born, until, attempts, last_error}`; `cancel_placement
  {site, flow}`; and `dataflows/.placements/{waiting, failed}`, the points for an alarm.

**Who signs at delivery.** The proofs of the person live 15 min, so the deploy goes the way ADR 0075 already has
(amendment 2026-12-23): signed by the flow key at the moment of sending, subject `flow:place.<flow id>@<site>`, taken
below without proofs and bounded by `deploys_from_above`. So it needs `allow_flow_config` on the site below, and the
placed flow stays at `write` on its own site. Two places follow: the gateway adds proofs to `place` as to `deploy`
(`ws.rs:858`), and the broker publishes its flow key while a placement waits (`FlowHost::config_key`, `engine.rs:203`).
If no other config flow is there, the site below rebuilds twice for it: when the key comes and when it goes (ADR 0075,
Deviations).

**Rights are checked twice.** At `place`: a proof at `config` for the deploy action, and `read` and `write` on what the
flow reads and commands (`holds_placed`). The step-up of ADR 0050 counts here, once. At each delivery: the deployer
still holds the same (`Below::holds_config`, `auth_now`). Someone who lost the right loses the waiting deploy: it is not
running yet, so ADR 0008 does not cover it.

**"Applied" is what the site shows**, not the answer of `deploy`. The upper broker reads the site before every send and
after every refusal, and takes the first row that fits:

| Read below | State |
|---|---|
| `~def` is not ours (version and hash), and its version is not `if_version` | `failed`: changed meanwhile |
| `~def` is not ours, and its version is `if_version` | send, or send again |
| `~def` is ours, `state` running, no new restart for 10 s | `applied` |
| ours, stopped by an operator there | `applied_stopped` |
| ours, `state` error, or restarts grow | `failed`, with the site's error text |

**Where it is kept.** In the flow store (`wyrm-state`): placements are rare, are control-plane state as definitions are,
and reach a standby with the WAL. Only a new entry and its end are written, not each try. After a restore of an old
backup an entry that has not expired may be sent again; `if_version` makes that harmless.

*Rejected.* The gateway signs new proofs for an absent person: it would act for somebody with no session and no step-up.
Queueing the person's proofs: they are dead after 15 min. No automatic rollback of a placed flow that fails: a second
change without a person. The old version is in `history`.

### 7. Safety
- **The end time is required**, with no default. **Newest wins** for `set` and `place`; only `invoke` queues, in order.
- **A change made meanwhile is seen.** With `read_back` or `feedback`, a `set` that waited for its target first looks at
  the confirm key (the scheduler waits 2 s for a first sample in the same way), and compares with `tolerance`. It shows
  the expected value: `confirmed`, nothing is written. It differs from the value at the command's birth: `if_changed:
  skip` ends as `override`, `write` writes. The value at birth is unknown: it is written. On the own site the block
  watches the key from the start of the flow; below, the value at birth is known only if a `get` at that moment
  succeeded, so mostly not. `ack` has nothing to compare. Studio says so.
- **After a flow's command is confirmed, the flow stops watching.** Holding a value against people is the scheduler's
  job.
- **A site that comes back is not flooded.** The token back does not mean that queries arrive, so the first request is a
  read of the root's `~meta`, which also brings the ledger number. Then, after a random 0–5 s, oldest first, at most 4
  in flight and 20 a second per site. The responders allow 50 a second per caller (`runtime.rs:140`).
- **Loops.** Inside a flow the cycle check stays as it is. Two flows that answer each other through a device are not
  detected, as today; `retry` adds no command to such a loop.
- **Cross-site rules do not widen.** What a flow may target is decided by `own_target` and `action_below` as before.
  `retry` changes when a command is sent, never where.

### 8. The scheduler
| Moves to `wyrm-command` | Stays in `links/scheduler` |
|---|---|
| `Confirm`, `same`, `value_key`, `number`, `backoff_ms`, `fnv1a` and their constants (pure move) | calendar, RRULE, priority, held moments |
| the transitions in `begin`, `send`, `reply`, `sample`, `due`, `failed`, `confirmed`, `overridden` (a refactoring, **not** a pure move) | `Subs`, `Writer`'s queue and samples put off, `Wakes`, the `*_COST` accounting, records `o/<s>/<t>`, `TargetDef` with its rights, `show` |

- `Env` mixes transitions with `Host` calls and with the count of commands per event. So the order of host calls is part
  of what must not change, and a line diff cannot prove that. Step 2 pins it.
- **Bit for bit the same:** states and texts, the retry times (the hash of `now`, schedule and target), one write in
  flight per target, 50 in all, the 10 s and 2 s waits, records and their `valid_until`, override until the next
  transition, retries that never give up in a transition.
- **Pinned by** the 33 tests of `tests/targets.rs`, among them `an_unchanged_value_confirms_on_ok`,
  `retries_with_backoff`, `a_retry_survives_a_clock_step`, `override_is_respected`, `burst_of_1000`,
  `restart_keeps_override_and_confirmed`, `one_write_in_flight_per_target`, `a_bad_sample_forgets_the_last_value`,
  `a_record_is_stale_after_its_next_transition`; the 18 of `tests/schedules.rs`; the 4 unit tests of `targets.rs`; e2e
  `embedded_scheduler_drives_a_process_link` and `scheduler_three_modes`.
- **It gains no new feature,** only one place for the rules. It needs no outbox, since it computes "now" again, and no
  TTL, since the next transition is one. `Host::set` has no `cmd`, and adding it would be a new WIT world. Its writes
  are absolute, so it goes without.

## What breaks
| Part | Change |
|---|---|
| Spec 01 | `dataflows/<id>/commands/{last,waiting,failed}`, `dataflows/.placements/*`; `attr.ledger` of a root |
| Spec 04, `tables.json` | attachment key 15; status `0x2C`; five statuses mean "not run" |
| Spec 05 | the rules of a repeat, beside "Timeouts" |
| Spec 06 | the fields of section 3, `state`, new counters, `cancel_command`, `if_version`, the answer of `deploy`, `place` and its actions |
| Fixtures | new `att_request_cmd` and `att_reply_outcome_unknown`; the existing ones keep their bytes |
| Dart, FFI | `Attachment.cmd` and the status in the tables. No new call: `wyrm_set` and `wyrm_invoke` keep their form, and clients cannot ask for a guarantee in this version |
| `wyrm-client` | `ClientError` says whether the responder answered |
| Flow store | one SCHEMA up for placements. The snapshot is rebuilt from the WAL. A binary from before cannot read a WAL with the new operation: a rollback needs the `pre-update` backup |
| Definitions | none breaks, but a flow id that begins with `place.` or is `.placements` is refused from now on |
| Audit journal | the new operation `command`; an older broker does not know the name |

**Does not change:** a plain `set`, `invoke` and `deploy`; tokens; QoS; `wyrm:app` worlds; drivers; the stored
schedules; what a user of the gateway can send.

## Consequences
- A guarantee costs a root `~meta` read per target owner (kept until its token goes), about 50 bytes per request, a
  ledger entry per block, and with `keep: disk` two or three commits.
- An `invoke` can end as `unknown`. A person must then look. The other choices are to run it twice in silence or to call
  it failed when it may have run.

*If wrong:* sections 5 and 6 (the answer, `if_version`) stand without the rest. If the ledger proves too much for a
small board, `invoke` falls back to `unknown` on no reply, and `set` loses little.

## Steps
One pull request each; `main` stays whole after each. By the owner's rule of 2026-12-22 a step runs the tests of the
touched crates, and the whole suite runs once at the end.

| # | What | Check | Measured |
|---|---|---|---|
| 1 | `crates/wyrm-command` with the leaf items of section 8 | pure move: line diff as check M of ADR 0087; `wasm32` build of the scheduler | component size before and after |
| 2 | **Pin the scheduler:** one scripted run (transition, refusal, retry, override, clock step, restart), the exact list of host commands as a snapshot | passes on `main` with no product change | |
| 3 | The state machine in `wyrm-command`; the scheduler drives it | step 2 and all tests of section 8 unchanged; table test of every state and event | `cold_start` within 5 % |
| | **Stop and review.** Is the crate smaller to read than what it replaced? If not, keep step 1 only and stop | | |
| 4 | `commands/*` for flows, the answer of `deploy` | spec 0.2.54; outcome changes publish once, equal ones do not | puts per second of a flow with 100 `set` blocks |
| 5 | Attachment 15, `0x2C`, ledger, `attr.ledger` | fixtures in Rust and Dart; repeat, running, cut off by a rebuild, restart, late old try, other body, other `sub`, full | cost of a plain `set` before and after |
| 6 | `wyrm-client`: answered or not, the check of the token before a send, `cmd` | reply dropped on purpose: one run, one outcome | |
| 7 | `deliver: retry` with `keep: memory` | e2e: link stopped and started, ACL rebuild in between, expiry, cancel, override | time from token back to `confirmed`; 1 000 waiting |
| 8 | `keep: disk` | kill at each point (accepted, before the send, after it, before the delete): never two runs of an `invoke` | on the Pi: bytes written and time per command, idle memory |
| | **Stop and review.** Are the flash figures fit for a card? If not, `disk` stays off on boards | | |
| 9 | Audit of the issuing side; the alarm recipe in `docs/alarm.md`, `docs/operations.md:20` | the record joins with the one of the executing side by `lane` and `n` | |
| 10 | `if_version`, then `place` | e2e with two brokers: site away, back, reply lost and the upper broker restarted, changed meanwhile, right taken away, start fails | |
| 11 | Studio: the fields, `last`, placements | widget tests | |

Step 4 needs none of 1 to 3 and can go first if wish (a) is the urgent one.

## Questions for the owner
1. **Is `unknown` acceptable as an end state of an `invoke`?** Recommended: yes, with `repeatable` as the author's
   choice per block. Otherwise the ledger goes to disk at every responder: a write per command on every board, also in
   WASM links.
2. **Is an end time required, with at most 24 h for a command and 30 days for a deploy?** Recommended: yes. A longer
   limit for commands means that responders remember longer and hold more memory, and that older setpoints can still
   arrive.
3. **What is the default when the point changed while the command waited: `skip` or `write`?** Recommended: `skip`, a
   choice per block. The rule cannot tell a person from a device that lost power and came back with its own default
   value. Then `skip` leaves the setpoint unwritten, but as a visible `override` with an `error` event. `write` as the
   default restores the setpoint after a power cut, but undoes in silence what a person did by hand.
4. **Does a waiting deploy need `allow_flow_config` on the site below?** Recommended: yes, it reuses the trust and the
   bounds of ADR 0075. Allowing sites with only `allow_config` means that the gateway signs for an absent person,
   without a step-up.
5. **Is a waiting deploy dropped when its author loses the right?** Recommended: yes, it is not running yet. Keeping it
   is simpler and matches running flows, but a removed user could still change sites for up to 30 days.
6. **Is the default `keep: memory`?** Recommended: yes. `disk` as the default protects against a restart without a
   thought, and writes flash for every command of every flow that turns `retry` on.
7. **Do waiting commands on disk reach a standby?** Recommended: not in the first version, and `docs/operations.md` says
   so. Replicating them needs a journal as for the storage, and after a split both hosts could send the same command.
8. **May people ask for a guarantee from Studio (`set` by hand)?** Recommended: not now. A person sees the refusal at
   once. Otherwise the gateway needs an outbox, and it would hold the rights of people who have logged out.
