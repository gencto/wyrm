# crates/wyrm-storage

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

Broker storage `wy/<site>/storage` as DSA `/data`: folders, typed values, publish, export/import JSON, one redb file (ADR 0017)

## Broker storage and the backlog

Next iteration backlog (owner remarks 2026-10-22): `docs/backlog.md` — actions on downstream brokers (done, ADR 0018), lowercase names (done), no `sys/downstream` (done, ADR 0015), site sections under full names (done, spec 0.2.0: `down` → `downstream`, `up` → `upstream`, `flows` → `dataflows`), a broker storage node (done, ADR 0017: `wyrm-storage`, link `storage` in `wyrmd` on one `Arc<Store>` opened by `Daemon::open`; DSA `/data` actions at `write`; trusted: admin keys, gateway at config, flow key at write, scoped to `storage`; flows may target it; historian watches `storage/…`; upstream reads it; id `storage` reserved for new links via `validate_new_link_id`, and `Daemon::open` refuses a stored link with it; limits 10 000 nodes, 32 KiB per value, 64 MiB in all; `import {data | file}`), a first-query timeout across peers, editing config values in Metrics, Deauthorize as a list, the unit beside values, `@history` (meta path to a point's history store, an icon that opens it).
