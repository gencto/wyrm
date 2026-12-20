# ADR 0074 — The uplink is one link per platform

- **Status:** proposed, built · 2026-12-19
- **Asked by:** the owner, 2026-12-19: split the uplink as the messengers were split (ADR 0039 amendment of 2026-11-08), and "no migration is needed, we simply change it".
- **Touches:** ADR 0035 (platform upstreams), ADR 0070 (Home Assistant), ADR 0056 (outputs on `sys/upstream`), ADR 0073 (what a build carries, its §4), ADR 0013 (requester grants), ADR 0023 (portable links).

## Context

The uplink (ADR 0035) was one portable App for six platforms: an MQTT broker
as a Unified Namespace, Sparkplug B, ThingsBoard, Azure IoT Hub, AWS IoT Core
and Home Assistant. It ran in every `wyrmd` at the reserved id `uplink`, with
its own section of `wyrmd.json5`, built-in grants over the whole site and, for
Home Assistant commands, a key that every link trusted at `write` (ADR 0070).

Three things were wrong with that shape:

- Every platform was a `match` on a kind in one file. A new platform touched
  the shared link, and a fault in one platform's code was in every broker.
- The link grew with each platform, in every build, although a site uses one
  or two of them (ADR 0073: a link to the outside is a product of its own).
- One write key served all six platforms, although five of them only read.

The messengers had the same shape and were split on 2026-11-08: a core crate
with a `Platform` description, one thin link crate per platform, and no branch
on a platform's name in the core.

## Decision

### 1. A core crate and six link crates

| Crate | Link, driver and WASM package | Process package |
|---|---|---|
| `crates/wyrm-uplink` | the core, no link of its own | |
| `links/uplink-mqtt` | `uplink-mqtt` | `uplink-mqtt-process` |
| `links/uplink-sparkplug` | `uplink-sparkplug` | `uplink-sparkplug-process` |
| `links/uplink-thingsboard` | `uplink-thingsboard` | `uplink-thingsboard-process` |
| `links/uplink-azure` | `uplink-azure` | `uplink-azure-process` |
| `links/uplink-aws` | `uplink-aws` | `uplink-aws-process` |
| `links/uplink-homeassistant` | `uplink-homeassistant` | `uplink-homeassistant-process` |

The core is `Uplink<P: Platform>`, a portable App. It owns what every
platform shares: the upstreams and their definitions in the sealed store, the
selection with the author's rights (ADR 0029), `max_hz`, the bounded queue,
`flush_ms`, the MQTT 3.1.1 client, the HTTP connection, the back-off, the
status leaves, `set_password`, `test_connection`, `edit` and `remove`.

A link crate is one `impl Platform`: its fields and their checks, how it logs
in, what it subscribes to, and how it turns the queue into messages
(`flush`). A platform that keeps state for the whole link (Home Assistant:
the lists of folders, the points' meta, the commands in flight) has a
`Platform::Link` type for it. The core has no branch on a platform's name;
`src/test_platforms.rs` holds a platform that is none of the six, for the
core's own tests.

A message is a trait and not a table (the messengers use a table) because the
platforms differ in protocol state, not in request shapes: Sparkplug has
births and sequence numbers, Azure renews a token, AWS signs an HTTP request,
Home Assistant announces entities and takes commands.

### 2. Ordinary links: no reserved id, no section, no built-in rights

A platform link is of the third layer of ADR 0073. Nothing runs until an
operator adds one:

- `sys/upstream ▸ add_output {name, driver | package, params}`, or
  `sys/links ▸ install`, or an entry of `links` in `wyrmd.json5`.
- The id `uplink` is no longer reserved. `wyrmd.json5` has no `uplink`
  section; a file that still has one is refused as any unknown field is.
- `net`, `store_mb` and upstreams fixed in a file (`upstreams`) are the link's
  params.
- The link reads what an operator grants it (`sys/links/<id> ▸ grant`, ADR
  0013), as a history sync link does. It has no grant of its own.

The six drivers are in `full`, each behind its own cargo feature
(`uplink-mqtt`, …); the feature `uplink` is the six together, so
`--features "system modbus s3 uplink"` builds as before. They are in `full`
because they replace a function every default build had, not because they
are new (ADR 0073 §3 is about new links).

### 3. The tree of a link

```
<link>/
  add_upstream                      was add_mqtt, add_sparkplug, …
  status, error, last_sent, backlog the link as one output (ADR 0056 §4)
  stats/upstreams, connected, published, dropped
  <name>/…                          as before; attr `kind` is the platform's
```

One Add action, since a link has one platform. The root's four leaves are new:
they sum the link's upstreams, so a reader of ADR 0056 (Studio's output cards)
reads a platform link as it reads every other output, by
`downstream/<link>/{status, error, last_sent, backlog}`. An upstream cannot
take the name of one of them, or `stats`. A stored definition has no `kind`
field: the link is the kind.

### 4. A write key only by a grant

The key that every link trusted for Home Assistant commands is gone. The Home
Assistant link writes only where an operator grants it `write`; its requester
key is trusted for that grant alone, under the subject `link:<id>` (ADR 0013).
The other five links are given `read` and so cannot write. A link with no
grant has no key. Every command is still checked against the rights of the
upstream's author (ADR 0070, 0029).

### 5. The host tells a native app its place

The core needs the site's name (defaults of `select` and of the platforms'
names), the link's own key (its own nodes never go up) and the allowlist as
text (an Add refuses a host that `net` does not cover). The embedded uplink
got them from `wyrmd`. An ordinary link has no such caller, so
`wyrm_link_api::App` gains `const PLACE: bool = false`: for an app that sets
it, the native host (`Portable<A>` as a driver or as a process) puts `site`,
`own` and `net` into the params of `start`, over what the link's params say.
`NetPolicy::text` writes a policy back as text.

A WASM component is not told: world `wyrm:app@0.3.0` has no such call, and
this ADR does not change the world. Its link's params name `site` and `own`.

### 6. No migration

The owner's decision of 2026-12-19: no migration and no compatibility code.
`downstream/uplink`, its stored upstreams and their secrets, the `uplink`
section and the packages `uplink` and `uplink-process` are not read by this
version. An operator adds the platform links and their upstreams again.

## What changes for an operator

- **Before:** an upstream on `downstream/uplink` with `add_<platform>`.
  **Now:** add a platform link, grant it `read`, then `add_upstream` on it.
- **A link reads its own site.** A grant names `wy/{site}/…`. The embedded
  uplink also read the downstream sites its broker reads; a platform link does
  not. Values of a downstream site go up from that site's own link. Grants
  that reach another site are a decision of their own (they change the ACL).
- **Home Assistant commands** need a `write` grant where they should land.
- Studio shows a platform link on Sites › Up as it shows a history sync link:
  one card per link.

## Consequences

- A build that needs one platform carries one platform. A fault in one
  platform's code is in that link.
- A new platform is a link crate with one `impl Platform`; the core does not
  change for it.
- Five links hold no write key. The sixth holds it only where an operator
  said so, and for nothing wider than the grant.
- More steps to the first value: add the link, grant, add the upstream. The
  embedded uplink needed one.
- A site that sent the values of downstream sites from one broker cannot do
  that now.
- The official manifest has links with three forms (`builtin`, `wasm`,
  `process`); before, a link had one or two.
- `attr.outputs` keeps its `builtin` field for its readers; it is always
  false.

## Open

- Grants that reach a downstream site at `read`, for a central broker that
  sends the values of its sites (`registry::check_grant`, `acl::grant_rules`).
- A world after 0.3.0 that tells a component its place, so the WASM form needs
  no `site` and `own` in its params.
- Studio: the special case for the built-in `uplink` output can go (follow-up;
  nothing breaks while it stays).
- Which of the six a board image carries: `board` has the feature `uplink`,
  so all six (ADR 0073 §5); a board that sends to one platform could name it.

## Alternatives

- **Keep one link and move each platform to a module.** It leaves one package,
  one write key and one id for six platforms; refused by the owner's choice of
  the messenger shape.
- **Six embedded apps at six reserved ids**, each with its section. Six
  always-on links and six reserved ids, against ADR 0073 §1; refused.
- **Keep the embedded uplink's built-in grants** (the whole site at `read`,
  `write` for Home Assistant). An ordinary link with rights nobody gave it;
  refused: a link's rights are its grants.
- **Read the old store and section once.** Refused by the owner's decision in
  §6.
