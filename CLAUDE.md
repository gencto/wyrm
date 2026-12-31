# WYRM — project context for Claude Code

Broker with IOT-DSA semantics (node tree, reactive list/subscribe/invoke, managed connectors, data-flow) on top of Eclipse Zenoh 1.x as transport. One Rust binary `wyrmd` = Zenoh runtime (router) + static plugins. Zenoh is never patched or forked.

## Language and docs
- Code, comments, commit messages: English. Design wiki (Obsidian, outside this repo at `~/Documents/Obsidian/Wiki/Zenoh`) and discussions with the owner: Ukrainian.
- `spec/` is **normative**. Any change there → update `spec/fixtures/gen.py` → regenerate → every SDK's fixture test must pass → line in `spec/CHANGELOG.md`.
- Decisions go to `docs/adr/NNNN-*.md`. Read ADR 0001–0011 before touching architecture; ADR 0004 (driver framework) is mandatory reading before writing any `links/*`.

## Non-negotiable principles
1. Zenoh = transport; WYRM = semantics via key-space conventions, CBOR attachment, SDKs, static plugins.
2. No dynamic Zenoh plugins (`.so`): ABI lock-step with the router. Extend via data (`dataflows/**`) and processes (connectors).
3. **The broker owns only itself**: it persists control-plane state (registry, ACL, PKI, profiles, flow defs) via WAL + postcard snapshot. Connectors own and re-declare their subtree on every (re)connect. What is not re-declared does not exist.
4. Nobody reads another component's state directly — only `put/get/subscribe` on keys with attachment, even in-process.
5. One wire codec: canonical CBOR, integer keys, `minicbor`. `serde`/`json5` only for `wyrmd.json5`; `serde_json` only for user files (storage export, driver branch export/import `wyrm-driver-branch/1`, `import_dsa`), never on the wire.
6. Security is not optional: TLS/mTLS everywhere except loopback/UDS; secrets never in the tree; `ptok` checked in responder SDK.

## Key-space (spec/01)
`wy/<site>/downstream/<link>/<path>/{~meta,~val,~set,~act/<a>}` · `dataflows/<id>/{~def,~meta,~val,nodes/<n>/…,progress/<pipeline>}` · `storage/<path>/{~meta,~val,~set,~act/<a>}` (broker storage, ADR 0017) · `pub/<profile>/~meta` · `upstream/<site>` and `downstream/<site>` peer broker nodes (`attr.root`) · `sys/**` (admin only). Full site names everywhere, no virtual prefixes. `list` = one level (`~meta?view=list`), `resolve` = keys only (`view=keys&match=`), pattern subscriptions for fan-in.

## Where things are
Each directory below has its own `CLAUDE.md` with its decisions, limits and traps: read it before you change the code there (Claude Code loads it when it opens a file of that directory). A new fact about one crate goes into that crate's file, never into this one; this file holds only what every change needs.

| Layer | Directories |
|---|---|
| Wire types, codec, URLs, TLS provider | `crates/wyrm-core` |
| Two calls to the C allocator | `crates/wyrm-malloc` |
| Compiled code of components on disk (ADR 0086) | `crates/wyrm-wasm-cache` |
| Shared clients (ADR 0082) | `crates/wyrm-net` (native: addresses, TLS, dial, HTTP/1.1), `crates/wyrm-link-net` (portable: HTTP/1.1, SCRAM, SigV4), `crates/wyrm-mcp-core` |
| Requester API | `crates/wyrm-client`, `crates/wyrm-ffi` (C ABI), `dart/` |
| Native links | `crates/wyrm-link-sdk` (raw layer and the driver framework, ADR 0004), `crates/wyrm-link-sdk-derive`, `crates/wyrm-driver-api` (the trait `Driver`) and `crates/wyrm-link-io` (its time and tasks), native and wasm32 (ADR 0086) |
| Portable links (native or WASM) | `crates/wyrm-link-api`, `crates/wyrm-link-portable`, `crates/wyrm-link-guest`, `crates/wyrm-wasm-host`, `links/wasm` |
| Cores of link families | `crates/wyrm-messenger`, `crates/wyrm-uplink`, `crates/wyrm-history-sync`, `crates/wyrm-filestore` |
| Broker services | `crates/wyrm-state` (WAL, snapshot), `crates/wyrm-admin` (control plane; its files and formats are `crates/wyrm-{secret,packages,backup,release}`, ADR 0084), `crates/wyrm-gateway` (users), `crates/wyrm-flow`, `crates/wyrm-history`, `crates/wyrm-storage`, `crates/wyrm-schedule`, `crates/wyrm-dql` |
| The binary | `crates/wyrmd`: router, plugins and the links of the build (one cargo feature per link, ADR 0073; a released broker has none, its links are packages, ADR 0083) |
| Protocol links | `links/{mock,modbus,mqtt,opcua,bacnet,snmp,s7,enip,lorawan,knx,dnp3,iec104,dlms,mbus,wmbus,can,http,prometheus,mikrotik,cloudflare}` |
| System links | `links/{scheduler,alarm,dql,agent,probe}` |
| Platforms, chats, databases, files | `links/uplink-*`, `links/{telegram,slack,email,webhook,teams}`, `links/{mongodb,mysql,postgres,influxdb,dynamodb}`, `links/{s3,gdrive,webdav,localfs}` |
| Tools | `tools/wyr` (CLI), `tools/wyrm-mcp`, `crates/wyrm-gateway-client`, `crates/wyrm-bench` |
| Board images | `crates/wyrm-image`, `crates/wyrm-image-web`, `packaging/openwrt`, `packaging/images` |
| WYRM Studio (Flutter) | `studio/`: own `CLAUDE.md` and skills; every artifact is made and wired by `frx`, then `frx doctor`; plan `docs/studio.md` |

`links/official.json` is the manifest of official links (ADR 0043, `links/CLAUDE.md`). `links/probe` holds the scenarios that `wyr probe` runs: run them on the demo after changes that touch the tree. Open work: `docs/backlog.md`; user guides: `docs/README.md`.

## Zenoh ≥ 1.10 facts
QUIC `multistream=auto` (the default) gives each priority its own stream and loses the order between them, so a query can reach a peer before the declaration of its key and is dropped there; peer QUIC endpoints run on one stream (`?multistream=0`, `wyrmd::single_stream`, `docs/backlog.md` §6); a router that has just connected (a peer broker after its rebuild) has its liveliness tokens routed about one routing-tree computation (`TREES_COMPUTATION_DELAY_MS`, 100 ms debounce) before queries to it are, so its token back is no sign that queries reach it: wait until a query answers (`docs/backlog.md` §6; `wyrm-client` reads under a link go on through the gap while the link's token is there, a links-root list lists a link only with its answered meta, and peers' `connected` waits for a probe answer); never query the admin space beyond `@/<zid>/router/metrics` from the broker (1.10.1 `subscriber/**`, `queryable/**` … reply under the routing tables' read lock and deadlock the router when a declaration waits for the write lock); reply QoS follows the query (requester sets `~set/~act` QoS); default `get` consolidation drops stream replies (use `ConsolidationMode::None`); `Parameters` split on `;` — spec 01 uses `&`, so the SDK parses the raw selector string (verified through a router hop); the storage manager loads only `memory` statically — the rocksdb volume exists only as a dynamic `.so`; a local queryable's handler runs on the querier's thread, and the default FIFO (256) blocks it when full: an in-process responder declares through `wyrm_client::queryable::bounded` (filter + `try_send`, never a blocking send; docs/backlog.md §14), and a client that follows many points bounds its stored reads only, never its subscribers (`WyrmClient::with_stored_reads`: the subscriber is declared at once, a task of the stream waits for the read's turn, so a stream nobody polls holds none; the historian: 64 in all, 16 per link, since a `get ~val` also waits for the point's link). Declarations cost O(n) each, so thousands of them cost O(n²): a subscriber of a plain key adds a resource to its session and is checked against all of them (one session per `wyrm_history::FOLLOWS_PER_SESSION` = 256 points of a watch group, opened by `Control::open_history_sessions_with`), and every declared publisher sends an interest that the router checks each new subscriber against (publishers share one interest by aggregation: `wy/<site>/**` on the broker's in-process session, `wy/<site>/downstream/<link>/**` in a process link's config); 10 000 points took 57–70 s to follow on a Cortex-A72 (docs/backlog.md §14).

## Decisions delegated by the owner
Decisions delegated by the owner (2026-10-31, ADR 0029: decide, record the rule in the docs, do not ask): (1) selector parameters joined with `&`; (2) the requester sets request QoS; (3) `jti` single-use per responder, in memory, `exp` ≤ 15 min, remembered only after a grant matched, ≤ 1/4 of the cache per `sub` (spec 04 0.2.11, 0.2.12); (4) the broker persists its own state with `wyrm-state`/redb, Zenoh storage keeps `~val` in memory only; (5) links tested against their simulators only (no `diagslave`, no real devices yet); rustls pin, audit loss on reconnect, RUSTSEC-2023-0071 accepted (closed 2026-12-22: `async-opcua` 0.20 is on `rsa` 0.10, the ignore is removed); Modbus residuals as built; scheduler targets within the author's rights; file store low items closed. Earlier decisions: (6) decided 2026-10-20: links always poll (`poll_unsubscribed` defaults to `true`; `false` gates on real subscribers, which only process links see — test `process_link_polls_only_while_subscribed`); (7) decided 2026-10-22: the admin trusts the gateway key, the user's grants decide (only the `admin` role reaches `sys/**`, ADR 0009); (8) flow `invoke`/`set` sinks cannot reach other sites or `sys/**`. `wyrmd` refuses plaintext non-loopback endpoints unless `insecure_plaintext: true` (until TLS). Decided 2026-10-21: per-link peer downsampling budgets (ADR 0007); per-site peer CAs were an accepted risk (ADR 0007; closed by ADR 0015, 2026-10-23); flows keep running after their deployer loses rights, `~val.deployed_by` (ADR 0008); the FFI stays TLS-only off loopback (no plaintext opt-in); the gateway reaches downstream sites (`downstream_sites`; writes since ADR 0018); connector credentials are entered in `add_*`/`edit` and sealed by the framework (ADR 0004).

## Conventions
- `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` must pass.
- Rust rules (denied workspace lints, no `unwrap`/`expect` in product code, `// SAFETY:` per unsafe op, baselined C1–C15, exceptions counted as A1–A6; an action's arguments are one `#[derive(Args)]` struct, the only way in `wyrm-admin`, `wyrm-storage` and `links/alarm` (C12; a portable link takes the derive from `wyrm-link-api`)): `docs/rust-rules.md`; `python3 tool/check_rust_rules.py` must pass; counts only go down and a lower count is committed at once (`--lower`).
- A closed set of names is one `wyrm_core::name_enum!` type (`Named`: `name()`, `from_name`, `NAMES`, `index()`), never a table of strings beside the code: a driver's own diagnostics counters (`const DIAG_EXTRA: Counters = Counters::of::<Diag>()`, an event is `Outcome::count(Diag::Reopens)`; ADR 0004 amendment 2026-12-22), a node parameter that is such a set (`#[param(named)]` in `#[derive(Params)]`), the control-plane stores (`wyrm_admin::stores::ControlStore`: name, wire name, directory, key file).
- Pin `zenoh` to an exact version in `Cargo.toml`; upgrade quarterly with the fixture suite.
- Drivers: all I/O with timeouts, no `unwrap` on network paths, honest quality (`uncertain/stale` → `bad/comm_fail`), profiles declared before nodes.
- QoS: `~set/~act` → Priority InteractiveHigh + Block + express; `~val` → Data + Drop; `~meta` → DataHigh + Block.
- Never log secrets, `ptok`, or `~val` values above `trace`.
- Code tables (`tables.json`) are declared once with `wyrm_core::wire_enum!`; logic uses the typed enum, `u8` only at the codec edge via `.code()` / `try_from`. No `as u8`, no hand-written `TryFrom<u8>`, no bare range numbers (use `StatusGroup`). Details: `CONTRIBUTING.md` → Wire enums.
