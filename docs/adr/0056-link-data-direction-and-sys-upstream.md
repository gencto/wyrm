# ADR 0056 — The data direction of a link; `sys/upstream` shows every way data leaves the site

**Status:** proposed (owner discussion 2026-12-04; nothing built) · 2026-12-04. Touches ADR 0015 (`sys/upstream`), ADR 0035 (platform upstreams), ADR 0026 (history sync), ADR 0043 (official links manifest).

## Context

`downstream` in the key space means "what is connected to this broker" (spec 01: links and the brokers of lower sites), as `/downstream` in DSA. It does not mean the direction of the data. So `uplink`, which sends this site's values up to MQTT/UNS, Sparkplug, ThingsBoard, Azure and AWS (ADR 0035), lives at `wy/<site>/downstream/uplink`, and the history sync links, which send history to PostgreSQL, MySQL, MongoDB, InfluxDB and DynamoDB far away (ADR 0026), live at `downstream/<link>` too. The owner found this disorienting (2026-12-04): data that goes *up* shows *down*.

`sys/upstream` (ADR 0015) has one action, add a broker above, and shows those brokers. The links are added in `sys/links`. Moving the outbound links "into upstream" one by one would duplicate the link machinery (install, tokens, ACL, updates, restore points) for each kind, and the question comes back with every new kind: a database far away is "upstream of the data" as much as a broker above is.

Two things are mixed in the one word:

1. **Where a node lives** (key space, life cycle): every link is installed through `sys/links` and owns `downstream/<link>`.
2. **Where its data goes** (role): into the site (a PLC, a router, a lower site), out of it (a broker above, a cloud platform, a database), or nowhere beyond it (the scheduler, the alarm link).

The official manifest already sorts links by `category` (ADR 0043): Equipment, File stores, History sync, Apps, Messaging, Test.

## Decision (proposed)

1. **Key space unchanged.** A link of any direction is installed through `sys/links` and owns `wy/<site>/downstream/<link>`. `upstream/<site>` stays the node of a broker above. No virtual prefixes, no alias of a link under `upstream` (spec 01: full names, no virtual prefixes).
2. **A link type declares its direction.** A new field `direction` in the official manifest (`links/official.json`), in the package manifest (`[package.metadata.wyrm-link]` → `wyrm-link.json`) and in the rows of `attr.catalog` on `sys/links`:

   | `direction` | Meaning | Links today |
   |---|---|---|
   | `in` | brings data into the site | modbus, opcua, bacnet, knx, s7, snmp, mikrotik, mqtt, http, prometheus, mockdev |
   | `out` | sends data out of the site | uplink, postgres, mysql, mongodb, influxdb, dynamodb |
   | `site` | works inside the site | scheduler, alarm, dql, agent |
   | `both` | both ways as its main use | to decide: file stores (backups go out, files are read), messaging (notices go out, commands come in) |

   A package without the field is `in` (every link before this ADR was a device link or says otherwise in the official manifest). The broker never infers the direction from a name or a category.
3. **`sys/upstream` lists every way data leaves the site.**
   - Brokers above, as today (`add`, the `<site>` nodes, `connected`).
   - `attr.outputs` on `sys/upstream`: one row per installed link whose direction is `out` (or `both`): `{link, title, driver or package, direction, state}`, `state` being the link's own state in `sys/links/<id>` (installed, connected, failed, …). The admin builds the rows from the registry and the link states it already holds; it reads nothing of the link's tree (principle 4).
   - Action `add_output ▸`: the install of `sys/links` (from Driver, Zip, Url, Repository) with the choices narrowed to `out` and `both` types. One install path, two entry points; level as the install's.
4. **A common status of an output.** Today `uplink` shows `status`, `connected_since`, `published`, `dropped`, `queued`, `last_publish` per target, and a history sync link shows `status`, `error`, `cursor`, `last_batch`, `rows_sent`, `rows_refused`. An `out` link names, per target, at least `status`, `error`, `last_sent` (time of the last delivery) and `backlog` (what waits: values, rows or bytes, with its unit), so Studio can show one table "is my data leaving the site, and how far behind is it". The existing leaves stay; the common ones are added beside them.
5. **Studio** shows four sections over the same keys: Devices (`in`), Sites below (`downstream/<site>`), Up (brokers above and `out` links, from `sys/upstream`), Site services (`site`).

## Consequences

- Nothing in the key space, the ACL, the SDKs or the fixtures changes for 1–3; `direction` is a new manifest field (`RepoEntry` ignores unknown fields, ADR 0043) and a new column of `attr.catalog`.
- Spec 02 gains `attr.outputs` on `sys/upstream` (normative: `spec/` change, fixtures, CHANGELOG).
- 4 is a change in `links/uplink` and `crates/wyrm-history-sync` (two implementations cover every `out` link today).
- The word stays: `downstream` keeps its DSA meaning ("connected to this broker"); the docs say so where the operator meets it (`docs/links.md`, `docs/uplink.md`, `docs/broker.md`).

## Alternatives

- **Rename `downstream`** (to `links` or `connected`): a breaking change of spec 01 (stored keys, grants, history watches, ACL, every SDK), done once already in 0.2.0 (`down` → `downstream`). It fixes the word, not the mixing of the two questions: a database link would still sit beside the PLCs.
- **Outbound links under `upstream/<id>`**: two places for links, two install paths or a branch in each, and a name space shared with upstream sites (`upstream/<site>`); a link that is both ways has no place.
- **A section of its own for platforms** (`wy/<site>/platforms/…`): makes `uplink` a built-in part, not a link (against ADR 0001: extension through links), and leaves the history sync links where they are.
- **Direction from `category`**: no field to add, but File stores and Messaging have no single answer, and a package from outside the official manifest has no category the broker trusts.

## Open questions for the owner

1. `direction` as a field of its own (proposed) or from `category`.
2. File stores and Messaging: `both`, or `out` with their inbound side as a detail.
3. Whether `sys/upstream` gets `add_output`, or lists the outputs only and the install stays in `sys/links`.
