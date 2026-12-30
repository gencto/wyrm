# crates/wyrm-link-sdk

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

Trait Link, LinkCtx, NodeTree, one queryable per link, liveliness, TestHarness

## ADR 0059

`LinkCtx::post` + `Link::on_event` (a link's tasks hand events to its link task); `Driver::listens`/`arrivals`/`max_devices` (devices that dial in are added to the tree by themselves); the framework's `import {json, name?, overwrite?, start?}` (`start: true` runs the imported connection or device at once, owner 2026-12-23; default stopped; refused for a folder); `Driver::reads_folder` (a device action whose answer is a folder, imported live) and `FolderImport::merge` (fill: only the ids the device lacks, the rest `skipped`); test `driver_dialin.rs`; feature `tls62351` (2026-12-17): `wyrm_link_sdk::tls62351`, the IEC 62351-3 TLS of `iec104` and `dnp3` (secret `key_pem` by `with_key`/`Key::of`, `client_config`/`server_config`/`server_name`, one-line PEM put back on lines; rustls ring, TLS 1.2/1.3)

## The driver framework

Iteration 1 step 1b done: driver framework (ADR 0004) with `#[derive(Params)]` (attributes incl. `secret`, `dest`); runtime edits and their secrets are kept sealed in the link `data_dir` (`driver::persist`, per-link `.store_key` from the admin); `links/modbus` (FC1–4 batched reads, FC5/6/15/16/22 + RMW, probe/FC17 ping, simulator) and `mockdev` run on it. Node structure as in the DSA driver framework (2026-10-22, ADR 0004): `status` enum + `error` leaf, `stop`/`start` toggle, actions with `display`/`group` (spec 02 0.1.6), several node kinds per level (`derive(Params)` on an enum); modbus connections: `ip_connection` (TCP, RTU over TCP) and `serial_connection` (RTU, `tokio-serial` without libudev), `Rescan For Serial Ports`.

## Private directories and limited keys

Iteration 9 (first version): `wyrm-mcp`, `wyr` dev commands (`new`, `dev`, `sim`, `record`, `replay`, `token`), Claude Code skills, `links/agent` (device models as `<vendor>:<model>` profiles, not `pub/models/**`). Links get a private `data_dir` (`data_dir/links/<id>/data`, 0700; `WYRM_DATA_DIR` for process links); the agent keeps tasks and the daily budget there (`wyrm-state`). `wyrmd` hosts the `agent` driver; its signing key is a link secret created by the admin, and links trust it (and the flow key) only up to `write` (`LinkConfig.limited_keys`, `hello` → `limited_keys`). A limited key signs only for its subjects (ADR 0046 amendment 2026-12-21): `LimitedKey::subject` is `Subject::{Any, Is, Prefix}`, checked by the SDK verifier before any responder code (`Denied::Subject` → `permission_denied`); flow keys (own and from upstream sites) `Prefix("flow:")`, the gateway key as a limited key `Prefix("user:")`, agent keys `Is("ai:<link>")`, requester/scheduler/DQL/sink keys `Is("link:<id>")`, backup sender `Is("broker:backup")`, upstream admin and gateway keys (`upstream_trust`) unbound; `Caller::signer` is a `Signer {scopes, subjects}` (`bound_to(prefix)`); `hello` fields `limited_keys`, `bound_keys` (exact subject), `prefix_keys` (prefix; each also in `limited_keys` for links built before the field, which a newer link drops). Not yet: cloud profile (OIDC, ClickHouse, Postgres), `llm` flow node.

## First plan: the raw layer

1. `wyrm-link-sdk` raw layer: `trait Link { start, reconfigure, on_set, on_invoke, stop }`, `LinkCtx { declare_node, declare_action, update, publisher, remove_node, set_dynamic, mark_all, client, secrets, metrics, subscriber_count }`; SDK declares ONE queryable on `wy/<site>/downstream/<link>/**`, routes by suffix, answers `~meta?view=list|keys|full`, checks `ptok` before calling the driver, sets liveliness; `TestHarness` with in-memory Zenoh runtime (`zenoh::Config` mode peer, no network).

## First plan: the framework

1b. `wyrm-link-sdk::driver` framework (ADR 0004): `#[derive(Params)]` (schema, bounds, defaults, secret flag → `~meta.cfg` schema + generated `Add/Edit/Remove/Restart/Enable` actions), node kinds `Connection/Device/Point` traits, typed state machine (`New/Connecting/Connected/Failed/Stopped/StoppedByParent`) with parent→child cascade, per-connection owner task with mpsc (ping/poll/write serialized), poll batches by `(device, poll_rate)` with cached plan, **polling all the time by default** (`poll_unsubscribed: false` gates on subscribers), validate-then-diff edit (`Rebuild::{None,Self,Subtree,Connection}`), teardown-before-bringup, exponential backoff with cap+jitter, writes without optimistic update (read-back), quality ladder `good → uncertain/stale → bad/comm_fail`, load-time validation failure keeps node as `Failed` (never deletes config). Optional `ServerKind` for slave/server mode.

## Declared keys of busy folders

`keys.rs` (2026-12-28, `docs/backlog.md` §14): `LinkCtx::update_sample` puts a value by a declared key once the folder's puts within a minute pay for the declarations (n²/100, at least 3 000; never above 2 000 children). The rule is per folder on purpose: a declared key makes every put of an undeclared key beside it dearer (the router walks all declared siblings), so never declare single hot points, and never drop declarations of a busy folder without measuring (`tool/stand/max_load.py`, cases `opcua+mock-10k`, `mock-50k`). A key is declared and dropped outside the lock of `Keys` (both go through the router). Zenoh never passes `declare_keyexpr` of a client session on to its router (only a subscriber, a queryable, a token or an interest takes a key along), so for a link in a process of its own (`LinkConfig::own_process`) the declaration saves CPU in the link only. Its broker resolves a text key among the keys declared by any of its sessions, so it declares them itself: every 10 s it asks the link for its busy points (`~busy`, spec 01 0.2.53; `wyrm-admin` `control/busy.rs`). A value by `PointPublisher` counts there too. Test: `a_busy_process_link_has_kept_routes_in_the_broker`.

Ids (2026-12-28): Zenoh 1.10 numbers a session's `declare_keyexpr`, subscribers and queryables (not publishers, not liveliness) with 16 bits and gives no number again. `wyrm_client::KeyIds::of(session)` is the one count of a session, kept by the session itself, so every link on it shares it: on the broker also the admin, the flow engine, storage and the apps. `WyrmClient`'s subscriptions, its bounded queryables and the SDK's own take from it. Keys are declared up to number 32 000 (`FOR_KEYS`); then a busy folder that needs one more drops all of its keys and is put by text, and from 60 000 (`NO_KEYS`) no link holds a declared key. `~busy` still names the points. A new place that declares a key, a subscriber or a queryable again and again calls `KeyIds::take` (or `take_key`), or has a session of its own, as the gateway's streams and the historian's big groups do. `~busy?rev=0` always gets the list: 0 is the number of a link that has told nothing, so "the same" would keep the keys of the process before.

## Host grants (ADR 0085)

`package::HostGrants` (`host` of `wyrm-link.json`): the one type for the manifest, the list of official links and the registry (its CBOR keys are on disk). `beyond` is what is new to a person, `with` a union in which the newer `paths_param` counts.

## The driver as an object (ADR 0086)

The trait `Driver`, `Params`, the branches and `LinkError` are in `wyrm-driver-api`; the SDK re-exports them under their old paths, and a native link uses those. `driver::erased` is the driver without its types, public for one user: the shim of `links/wasm`. `DynFramework` starts the framework on such an object. `Lvl::prepare` sees all configs of a level before a load parses them one by one, `settle` ends it; native levels do nothing there. `Lvl::parse` says `Refused::Config` (kept as the node's error) or `Refused::NoAnswer` (a component did not answer: the load or action fails, nothing is kept). `DynFramework::stop` is `false` when a task did not end, so the driver object is still in use. `Erased::has_background` makes the owner wait on `arrivals` also for a connection that does not listen.

`ConnEntry::imported`: the params of the connection came with an import and nobody has entered them since (stored with the tree as `imported: true`, kept by `copy`, cleared by an `edit` that enters a param). It goes to `Erased::open`; only the shim of `links/wasm` reads it. `config::conn_fields` and `params_in` are the one way to read a stored connection.
