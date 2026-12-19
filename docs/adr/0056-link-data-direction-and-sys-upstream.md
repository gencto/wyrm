# ADR 0056 — The data direction of a link; `sys/upstream` shows every way data leaves the site

**Status:** accepted and built (owner 2026-12-04: "ок це робоча реалізація, давай так і зробим"; the Studio layout of decision 5 accepted with "ок") · 2026-12-04. Touches ADR 0015 (`sys/upstream`), ADR 0035 (platform upstreams), ADR 0026 (history sync), ADR 0043 (official links manifest).

## Context

`downstream` in the key space means "what is connected to this broker" (spec 01: links and the brokers of lower sites), as `/downstream` in DSA. It does not mean the direction of the data. So `uplink`, which sends this site's values up to MQTT/UNS, Sparkplug, ThingsBoard, Azure and AWS (ADR 0035), lives at `wy/<site>/downstream/uplink`, and the history sync links, which send history to PostgreSQL, MySQL, MongoDB, InfluxDB and DynamoDB far away (ADR 0026), live at `downstream/<link>` too. The owner found this disorienting (2026-12-04): data that goes *up* shows *down*.

`sys/upstream` (ADR 0015) has one action, add a broker above, and shows those brokers. The links are added in `sys/links`. Moving the outbound links "into upstream" one by one would duplicate the link machinery (install, tokens, ACL, updates, restore points) for each kind, and the question comes back with every new kind: a database far away is "upstream of the data" as much as a broker above is.

Two things are mixed in the one word:

1. **Where a node lives** (key space, life cycle): every link is installed through `sys/links` and owns `downstream/<link>`.
2. **Where its data goes** (role): into the site (a PLC, a router, a lower site), out of it (a broker above, a cloud platform, a database), or nowhere beyond it (the scheduler, the alarm link).

The official manifest already sorts links by `category` (ADR 0043): Equipment, File stores, History sync, Apps, Messaging, Test.

## Decision

1. **Key space unchanged.** A link of any direction is installed through `sys/links` and owns `wy/<site>/downstream/<link>`. `upstream/<site>` stays the node of a broker above. No virtual prefixes, no alias of a link under `upstream` (spec 01: full names, no virtual prefixes).
2. **The category says the direction** (owner: "в категорію занесем", no field of its own). `category` becomes a closed set (`name_enum!`), and each category has one direction:

   | Category | Direction | Links today |
   |---|---|---|
   | Equipment | `in`: brings data into the site | modbus, opcua, bacnet, knx, s7, snmp, mikrotik, mqtt, http, prometheus |
   | Platforms (new) | `out`: sends data out of the site | uplink (moves from Apps) |
   | History sync | `out` | postgres, mysql, mongodb, influxdb, dynamodb |
   | File stores | `both` (owner: "оба") | s3, gdrive, webdav, localfs |
   | Messaging | `both` | telegram, slack |
   | Apps | `site`: works inside the site | scheduler, alarm, dql, agent |
   | Test | `in` | mockdev |

   Where the category comes from: a built-in driver's from the manifest the broker embeds; a package's from its repository index entry (`RepoEntry.category`, which `wyr repo index` fills from the manifest); a package from a zip, a URL or Git has none. The package manifest (`wyrm-link.json`) gains no field: it refuses unknown fields, so every broker already deployed would refuse such a package. A category this build does not know (a newer index, another repository) reads as `OrUnknown`, and its direction is `in`, as is no category at all: an output is never claimed for what the broker cannot place. `attr.catalog` rows carry `direction` beside `category`, so a client never keeps its own copy of the table.
3. **`sys/upstream` lists every way data leaves the site.**
   - Brokers above, as today (`add`, the `<site>` nodes, `connected`).
   - `attr.outputs` on `sys/upstream`: one row per link whose direction is `out` or `both`: `{link, driver, builtin, title, category, direction}`, the links of the registry and the built-in `uplink` when it runs. A link's state stays in its own `sys/links/<id>` (a row would make the attribute change with every state change); the client reads it there. The admin builds the rows from the registry and the cached repository index, never from a link's tree (principle 4), and declares the node again whenever it declares `sys/links` (a link, a package or the index changed). The category of an installed package is resolved when the rows are built (the repository index, else the manifest by package name): the registry keeps no category, so no SCHEMA step; a package from a zip that no index or manifest names is not listed.
   - Action `add_output {name, driver | package, mode?, params?, …}` (config): a built-in driver as `links ▸ install`, or a repository package as `install_repo`, whose category's direction is `out` or `both`; the form lists exactly those; anything else is refused before anything is installed. A zip, a URL or Git stays in `sys/links` (no category to check).
4. **A common status of an output.** An output link shows, per target, at least `status`, `error`, `last_sent` (UTC text of the last delivery, `YYYY-MM-DDTHH:MM:SSZ`) and `backlog` (a number: what waits), so Studio can show one table "is my data leaving the site, and how far behind is it". The existing leaves stay; the common ones are added beside them:
   - `uplink`, per upstream: `last_sent` = `last_publish`, `backlog` = `queued` (values).
   - a history sync link: `last_sent` at each batch written; `backlog` = the sink's `last` minus `next`, journal entries after the batch read, an upper bound of the rows that wait (the journal also holds series outside the sink). The historian's sink answers `next {after, max}` with `last` (its journal's last entry when read) beside `rows` and `next`; a sink that sends none leaves `backlog` unset.
5. **Studio** (built, `docs/studio.md` §7.2, §7.3, §7.5): no new screen; the screens that exist take the split.
   - **Sites** (the layered map) becomes the map of where data comes from and where it goes: the top layer holds the brokers above *and* the outputs (`attr.outputs`: platforms, history sync, file stores, messaging), each card with `status`, `last_sent` and `backlog`; the middle this broker; the bottom the sites below and the device links. The top layer has **Add upstream broker** (as now) and **Add output**, which opens *Add a link* narrowed to `out` and `both` categories and installs through `sys/upstream ▸ add_output`.
   - **Links** groups its list by direction: Devices, Outputs, Site services; a `both` link shows in Devices and in Outputs, with a two-way mark.
   - **Add a link** gets the direction as the first chip row (All, Devices, Outputs, Site services) above the category chips; *Add output* opens it on Outputs.

## Consequences

- Nothing in the key space, the ACL, the SDKs or the fixtures changes for 1–3; `direction` is a new manifest field (`RepoEntry` ignores unknown fields, ADR 0043) and a new column of `attr.catalog`.
- `attr.outputs` on `sys/upstream`, its rows and `add_output` are documented in `docs/broker.md`, as `attr.catalog` of `sys/links` is in `docs/links.md`: the `sys` section of a broker is its admin's surface, not a normative part of `spec/`, so no fixture changes.
- 4 is a change in `links/uplink` and `crates/wyrm-history-sync` (two implementations cover every `out` link today).
- The word stays: `downstream` keeps its DSA meaning ("connected to this broker"); the docs say so where the operator meets it (`docs/links.md`, `docs/uplink.md`, `docs/broker.md`).

## Alternatives

- **Rename `downstream`** (to `links` or `connected`): a breaking change of spec 01 (stored keys, grants, history watches, ACL, every SDK), done once already in 0.2.0 (`down` → `downstream`). It fixes the word, not the mixing of the two questions: a database link would still sit beside the PLCs.
- **Outbound links under `upstream/<id>`**: two places for links, two install paths or a branch in each, and a name space shared with upstream sites (`upstream/<site>`); a link that is both ways has no place.
- **A section of its own for platforms** (`wy/<site>/platforms/…`): makes `uplink` a built-in part, not a link (against ADR 0001: extension through links), and leaves the history sync links where they are.
- **Direction from `category`**: no field to add, but File stores and Messaging have no single answer, and a package from outside the official manifest has no category the broker trusts.

As built in Studio, beside the text above: *Add output* shows only the choices of `add_output` (the drivers and packages its form lists) without the direction chips, and no custom package or backup source (the action takes neither); the direction chips of *Add a link* show only when there are two groups or more; an output card names the link (or the uplink target) and shows its category and state on one line, the title in the inspector; the built-in `uplink` shows one card per target; every successful install reads `sys/upstream` again (a `both` link installed through `sys/links` is an output too); the live output leaves are recorded where they arrive, so a bad `last_sent` or `backlog` reaches the log instead of vanishing.

## Owner answers (2026-12-04)

1. The direction comes from the category ("в категорію занесем").
2. File stores and Messaging are `both` ("оба").
3. `sys/upstream` gets `add_output` ("давай додамо додати вивід до sys/upstream"); the Studio layout of decision 5 is proposed, not yet answered.

Amended 2026-12-19 by ADR 0074: no output is built into the broker outside `sys/links`. The uplink is six platform links (`uplink-<platform>`), each a row of `attr.outputs` as any other output, with `builtin: false` (the field stays for its readers). A platform link's root has `status`, `error`, `last_sent` and `backlog` for all its upstreams, so point 4 is read at `downstream/<link>/…` as for a history sync link; each upstream keeps its own leaves below.
