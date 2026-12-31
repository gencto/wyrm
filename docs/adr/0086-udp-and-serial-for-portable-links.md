# ADR 0086: UDP and serial ports for portable links, and drivers as components

- Status: accepted 2026-12-28; steps 1 to 4 are built ("Step 1 as built", "Step 2 as built",
  "Step 3 as built", "Step 4 as built") and the cache of compiled code ("Compiled-code cache as built"),
  of step 5 what "Step 5 as built" says; steps 6 to 8 are not
- Asked by: the owner, after ADR 0083 made every link a package
- Touches: ADR 0004 (driver framework), 0010 and 0012 (WASM host, `net`; 0012 and 0023 left UDP and
  serial out as "another explicit import"), 0023 and 0030 (portable
  links), 0043 and 0083 (packages), 0082 (where shared code lives)

**How to read the evidence.** Line numbers are of main `1d947bf8`, from before ADR 0084 moved the
package code to `crates/wyrm-packages`. "Measured" means counted or read in the code or in a document
of the repository. "Estimate" and "assumption" are marked. Outside steps 1 to 4 nothing was compiled:
every statement that other code will build for wasm32 is an assumption until its step proves it.
Code lines are lines without comments, blank lines, unit tests and simulators.

## Context

### The cost today

A process package of a hardware protocol is about 6 MB zipped (figure of the request), about 14 MB
on disk and 3.9 MB of private memory when idle (ADR 0083, Cost). A component is 0.2 to 0.9 MB and
runs in the broker. Hardware protocols are processes. Two things keep them there, and UDP and
serial are only the first:

1. The portable API has TCP and TLS only.
2. Every hardware protocol is written on the driver framework (ADR 0004), which is async Rust on
   tokio inside `wyrm-link-sdk`. The portable API has no driver framework.

S7 and EtherNet/IP use nothing but a TCP client. They are processes only because of the second
reason. An ADR that adds the two imports and stops there moves **no** protocol.

### What the portable API is

**Worlds.** `crates/wyrm-wasm-host/wit/` holds `app` (`wyrm:app@0.1.0`), `app2` (0.2.0: `list`,
`on-list`), `app3` (0.3.0: `tls-connect`, `tls-upgrade`, `random-bytes`), and `link/point.wit`
(`wyrm:link@0.1.0`: worlds `point` and `driver`, the second with a `tcp` interface). An app world
has one interface, `host`. There is no WASI.

**Imports.** The host knows a closed set of import names (`Import`,
`wyrm-wasm-host/src/lib.rs:422` for 0.3.0). A component that imports anything else is refused when it is
loaded, before it runs. The host tells 0.3.0 by its import name and 0.2.0 by its `on-list` export
(`pre`, `lib.rs:986`; `app_version`, `:1579`).

**How `tcp` is granted.** `capabilities.net` in the package manifest (`wyrm-link-sdk/src/package.rs:274`)
is a list of `<ip>[/<prefix>]:<port>` and `<host>:<port>`. A person with `config` installs the
package. The link gets the list as its param `net`, and that person can edit it. The install result
and the audit record name the list. Studio shows it before the install
(`studio/business/lib/wyrm/decode/requested_rights.dart`). `NetPolicy`
(`wyrm-link-api/src/net.rs`) decides per call. A special address (loopback, link-local, multicast,
broadcast, metadata) passes only through an entry of the same class that is no wider than the class.

**How it is bounded.**

| Bound | Value | Where |
|---|---|---|
| Open connections of an app | 4 | `wyrm-link-portable/src/services.rs:20` |
| One send, one receive | 64 KiB each | `services.rs:22,24` |
| Time of one call | `call_ms` 2 000, at most 10 000; time waited in host calls counts | `wyrm-wasm-host/src/lib.rs:183,186` |
| A wait in a call | cut to the time left in the call | `services.rs:182` (`budget`) |
| Fuel | 1 000 000 per ms of `call_ms` | `lib.rs`, `arm` |
| Memory | 64 MiB, at most 512 (app); 16 MiB, at most 64 (`wyrm:link`) | `lib.rs:169–186` |
| Events waiting | 256, one engine thread, one event at a time | `wyrm-link-portable/src/runtime.rs:46` |
| Nodes, timers, commands per event | 10 000, 1 000, 1 000 | `wyrm-link-api/src/buffer.rs:158` |
| Component file | 16 MiB | `lib.rs:131` |

**One code, two forms.** An `App` talks to a `Host` trait. `BufferHost` over `Services` implements it
for both forms, and `RuntimeServices` (`services.rs`) does the I/O of both. An API function with a
default body `not_supported` (as `random_bytes`) does not break existing apps.

**Tests that hold it.** `wyrm-wasm-host/tests/app_versions.rs` (every world loads, an unknown one is
refused, built packages load); `tests/host.rs` (only listed addresses, I/O ends with the call, no
other imports); `links/wasm/tests/app.rs` (TLS and random, native against WASM);
`wyrm-link-portable/tests/native.rs`; the unit tests of `services.rs`; e2e `one_app_three_modes` and
`wasm_app_world_0_3_0_has_tls_and_random`.

**How a new import joins.** `wit-component` leaves an interface out when the guest never calls it;
`app_version` (`wyrm-wasm-host/src/lib.rs`) is built on that already. A released world is never edited. A new directory gets the new version,
the host gets a new binding module beside the old ones, and the old modules stay. An installed
component imports the old name and still finds it. This held for 0.2.0 and 0.3.0, and this ADR does
the same.

### What the protocols need

Measured in the source of each link. "Pump" means that the link must do something between two calls
of the framework: it answers the peer, sends keep-alives or collects values that nobody asked for.
Such a link has a background task in the native form (`tokio::spawn`); no other link starts one. The
only blocking threads are `spawn_blocking` in opcua, dlms (its counter file) and prometheus. What a
2 s call cannot hold is in the table "Time" below.

| Link | Code lines (in files with async) | Client I/O | Server I/O | TLS beyond a CA | Does not build for wasm32 | Pump |
|---|---|---|---|---|---|---|
| modbus | 6 202 (2 864) | TCP, RTU over TCP, serial | TCP and serial slave | – | tokio-modbus `tcp`, tokio-serial | no (slave: yes) |
| opcua | 5 538 (4 565) | TCP | TCP | own security, PKI files | async-opcua, wyrm-client | yes |
| bacnet | 3 776 (2 303) | UDP unicast, broadcast, BBMD | binds port 47808 | – | tokio `net` only | no |
| snmp | 3 038 (1 892) | UDP unicast, ephemeral port | – | – | tokio `net` only | no |
| s7 | 2 497 (1 082) | TCP | – | – | tokio `net` only | no |
| enip | 5 792 (3 325) | TCP (no UDP in the code) | – | – | tokio `net` only | no |
| lorawan | 4 383 (3 176) | TCP (MQTT, WebSocket, HTTP) | – | client certificate | rumqttc, tokio-tungstenite, hyper | yes |
| knx | 3 389 (1 833) | UDP unicast (tunnel), multicast 224.0.23.12 (routing) | binds port 3671 | – | socket2, tokio `net` | yes |
| dnp3 | 7 559 (4 819) | TCP, serial | TCP dial-in, outstation | client certificate, server name; server side too | tokio-rustls, tokio-serial | yes |
| iec104 | 6 941 (4 922) | TCP, serial (IEC 101) | TCP controlled station | as dnp3 | tokio-rustls, tokio-serial | yes |
| dlms | 8 116 (4 257) | TCP, serial | TCP dial-in | – | tokio-serial; a counter file with fsync | no (dial-in: yes) |
| mbus | 3 153 (1 709) | TCP, serial | – | – | tokio-serial | no |
| wmbus | 2 439 (1 359) | serial stick, TCP | – | – | tokio-serial, socket2 | yes |
| can | 7 049 (3 989) | SocketCAN; or UDP to a bridge | binds the bridge port | – | socketcan | yes |
| http | 2 475 (2 083) | TCP | – | client certificate, no check | hyper, wyrm-net | no |
| prometheus | 1 895 (1 258) | TCP | – | client certificate, no check | hyper, wyrm-net, `spawn_blocking` | no |
| mikrotik | 1 904 (1 464) | TCP | – | certificate fingerprint, no check | tokio-rustls | no |
| mqtt | 1 588 (913) | TCP | – | client certificate | rumqttc | yes |

Raw sockets: only `can` (SocketCAN). No link needs a raw IP socket. `fn listens` in the code of
mbus, wmbus, can and lorawan does **not** mean a TCP listener: it says that devices announce
themselves.

**Serial settings in use.**

| Link | Settings |
|---|---|
| modbus RTU | baud, 5–8 data bits, parity, stop bits; silence of 3.5 characters, at least 50 ms, before a request; input cleared (`links/modbus/src/lib.rs:758–796`) |
| mbus | 2400 8E1 as default, 7 or 8 data bits; RS-485 with RTS direction, time before and after, echo dropped (`links/mbus/src/bus.rs:66`, `:483–520`) |
| dlms | 8N1; optical head starts at 300 7E1 and changes the settings of the **open** port (`links/dlms/src/optical.rs:80–102`) |
| dnp3, iec104 (IEC 101) | baud, parity, stop bits; polled master |
| wmbus | 8N1 to a USB stick |

No link uses a break or DTR today.

**Time.** A 2 s call does not fit a driver, and neither does the 10 s maximum:

| Operation | Bound in the code |
|---|---|
| Poll of modbus, bacnet, snmp, mbus, dlms | timeout × (1 + retries) × requests + about 1 s: it grows with the plan |
| Actions `scan` and `list` of modbus and bacnet | 170 s |
| SNMP `walk`; `book` of dlms, enip, dnp3, iec104 | 60 s; 120 s |
| M-Bus `scan` of a line | 3 600 s (`links/mbus/src/lib.rs:80`) |

**tokio in a component.** tokio 1.54.1 refuses to compile for wasm32 with `net`
(`tokio-1.54.1/src/lib.rs:505–516`): only `sync`, `macros`, `io-util`, `rt` and `time` pass. Its
timers and `std::time::Instant` do not work on `wasm32-unknown-unknown`. `tokio::sync`,
`tokio::select!` and the `AsyncRead` traits do.

## The question under the question: the driver framework

A hardware link is two parts. The driver part speaks the protocol. The framework part owns the tree,
the `add_*`, `edit`, `copy`, `import` and folder actions, the stored tree and its sealed secrets, the
poll schedule, the quality ladder, reconnects, read-back after a write, and diagnostics.

Measured: `crates/wyrm-link-sdk/src/driver` has **5 896** code lines. The largest parts are `owner`
901, `nodes` 819, `branch_ops` 796, `erased` 448, `actions` 353. Its own tests are about 5 900 lines.

Three ways were compared.

**A. A portable framework inside each component, on the `App` API.**
Of the 5 896 lines about 900 move as they are (`Params`, branch types, errors). The other 5 000 are
tied to async tasks, the SDK context and files, and must be written again as an event machine. The
tests must be ported too. Then:

- Each component carries its own copy, and a fix of the framework needs a release of every link.
- One engine thread serves all connections, so one silent device stops the others for a whole call.
- A link is held to 10 000 nodes and 1 000 commands per event.
- Two frameworks exist for years: ADR 0004's for native links and this one.

**B. A port of each link onto `App`.**
No framework work. Each port writes its own tree, actions, storage and quality rules. For the 17
links without `opcua` that repeats a part of 5 900 lines 17 times, on top of the 43 248 lines in
their files with async code. The behaviour of links drifts apart, which ADR 0004 was made to stop.

**C. The framework stays in the broker; only the driver becomes a component.**
The released broker already contains the framework: `wyrm-link-wasm` is a fixed dependency of
`wyrmd` (`crates/wyrmd/Cargo.toml:87`) and is itself a driver on it. That link is also the small
precedent: its component does `init`, `read` and `write`, one OS thread per connection runs it
(`links/wasm/src/lib.rs:243–258`), and the framework does the rest. The framework core already works
on one object trait, `Erased`, with a shim per driver type
(`driver/framework/erased.rs:143`, `:250`). A component can be one more implementation of it.

| | A | B | C |
|---|---|---|---|
| Framework code written again | about 5 000 lines | part of 5 900, per link | 0 |
| New shared code (estimate) | 6 000–7 000 with an I/O shim | 700 (I/O) | 3 500–4 500 |
| Tests to write or port (estimate) | about 6 000 lines | 1 000–2 000 per link | about 1 200, and the link's own tests run on both forms |
| Change per link | I/O and clocks, and the new framework | whole link | I/O and clocks |
| Stored tree, actions, paths | must be made equal | differ | the same code |
| A slow device stops | the whole link | the whole link | its own connection |

## Decision

1. **C.** The framework stays native in the broker. A component implements the `Driver` surface only.
2. UDP, serial, clock and wait are **separate interfaces of one package `wyrm:io@0.1.0`**. Two worlds
   import them: a new `wyrm:app@0.4.0`, and a new `wyrm:driver@0.1.0` for drivers on the framework.
3. One host implementation of the I/O serves native apps, WASM apps and WASM drivers.
4. Listening for TCP is out of scope.
5. A protocol moves only after it passes measured gates on two boards. Its process package stays
   published.

### 1. The interfaces

Errors are canonical CBOR `{status, msg}`, as in `wyrm:app`. Handles are of one table per instance.
An address is an IP literal. The host gives no other names than those below.

The text of the package is `crates/wyrm-wasm-host/wit/app4/deps/io/io.wit`: the interfaces `clock`,
`random`, `log`, `poll`, `tcp`, `udp` and `serial`. The world of step 1 is `wit/app4/app.wit`.

The app world. `host` is the interface of 0.3.0, unchanged but for its version, with `watch` added:

```wit
package wyrm:app@0.4.0;

interface host {
  // ... every function of wyrm:app/host@0.3.0, word for word, and:
  // one `on-ready(handle)` when data, a datagram, the end or an error is there
  watch: func(handle: u32) -> result<_, list<u8>>;
  unwatch: func(handle: u32);
}

world app {
  import host;
  import wyrm:io/clock@0.1.0;
  import wyrm:io/udp@0.1.0;
  import wyrm:io/serial@0.1.0;
  export start: func(config: list<u8>) -> result<_, list<u8>>;
  export on-set: func(path: string, value: list<u8>, who: list<u8>) -> result<_, list<u8>>;
  export on-invoke: func(path: string, action: string, args: list<u8>, who: list<u8>)
      -> result<list<u8>, list<u8>>;
  export on-check: func(path: string, action: string, args: list<u8>, who: list<u8>)
      -> result<_, list<u8>>;                                                    // question 8
  export on-timer: func(id: u64);
  export on-values: func(values: list<tuple<u64, string, list<u8>>>);            // question 8
  export on-reply: func(req: u64, %result: result<list<u8>, list<u8>>);
  export on-list: func(sub: u64, key: string, change: list<u8>);
  export on-ready: func(handle: u32);
  export stop: func();
}
```

`on-values` takes the place of `on-value`: (subscription, key, sample) for each value that waits, at
most 256. The `App` trait gets `on_values` with a default that calls `on_value` for each, so an app's
source does not change. If the owner says no to question 8, `on-check` goes and `on-value` stays as
in 0.3.0. An app gets no `poll`, because a wait would hold its only engine thread. The host takes a
component for 0.4.0 when it imports `wyrm:app/host@0.4.0` or exports `on-ready`.

An interface of `wyrm:io` is frozen when a release has it. A later need is a **new interface**, for
example `tls`. That breaks no installed component.

Since an unused interface is left out, the real imports of a file say what it asks for. The install refuses a component that imports
`serial` when its manifest does not ask for a serial port, and says which. `udp` without a `udp:`
entry is only noted, because a driver gets its addresses later.

### 2. What the functions mean

**Datagrams.** `send` takes at most 65 507 bytes of data. `recv` returns one datagram, never a part
of the next. A longer one than `max` sets `truncated`: a driver must treat it as an error, never
parse it. An empty datagram is a datagram. An ICMP "port unreachable" of an earlier send is not an
error of the socket: the host drops it, because one dead peer must not break a socket that serves
many.

**Who may send to us.** The host drops a datagram whose sender address is neither in a `udp`
entry nor granted by a typed address (section 5). The port of the sender is not checked, because
servers answer from other ports. Dropped datagrams are counted, and the count is on the link's
status. The driver still checks address and request id by itself.

**Receive: event or poll.** Both, by world:

- An app calls `watch(handle)`. One `on-ready(handle)` follows when something is there. The app
  reads with `timeout-ms` 0 until `none`, then calls `watch` again. A flood gives one event, not one
  per datagram, so it cannot fill the queue of 256 events. The system's receive buffer is the queue,
  and what does not fit is lost, as UDP allows.
- A driver calls `poll.wait` with all its handles.

**Broadcast.** `broadcast: true` sets the socket option, and needs a grant of its own. Without the
option the kernel refuses a send to a broadcast address of its own interfaces. This matters because
the host cannot always tell a subnet's broadcast address from its number: `NetPolicy` knows only `255.255.255.255`
as broadcast.

**Names.** `resolve` answers only for a name that the grants hold: a `udp:<host>:<port>` entry or a
typed name. The host remembers the answer, and `send` to one of those addresses passes. The answer
follows rule 5 of section 5 for a typed name, and NET-1 (public addresses only) for an entry.

**Multicast.** `join` needs an entry for exactly that group. `multicast` sets TTL (default 1) and
loopback (default off). `reuse` lets several links of one host share port 3671.

**Serial timing is the host's.** At 9 600 baud one character takes about 1 ms, and an RS-485 line
must turn within a few characters. A guest is stopped only on 10 ms ticks, and on 32-bit ARM it runs in an
interpreter. So the silence before a write, the turn of RTS, the drop of the echo and the end of a
frame by silence are fields of `settings` and `recv`. The guest says what, the host does it. The
code for it exists in `links/mbus/src/bus.rs:483–520` and `links/modbus/src/lib.rs:758–796` and moves
into the host.

A USB adapter delays characters by milliseconds, so `gap-us` is a lower bound. A driver that can
compute the length of an answer must do so and use the gap only as the end of a bad frame.

**Serial open.** `name` is the granted name for an app, and the typed path for a driver. The host
opens the port exclusively (serialport does by default). A second connection on it
gets `busy`. The host checks the path with the rule of `serial_path_ok` (`links/modbus/src/lib.rs:528`) before and after
symbolic links are followed. The rule moves to `wyrm-link-api`, and modbus uses it from there.

**Errors.** As TCP today: `permission_denied` (not granted), `busy` (the port is open
already), `resource_exhausted` (over a bound), `timeout`, `disconnected` (the adapter was pulled out, the peer closed), `not_found` (unknown
handle), `invalid_parameter` (settings the port does not take).

**Bounds.**

| Bound | App | Driver (one instance = one connection) |
|---|---|---|
| Open handles of all kinds | 4 | 4 |
| Serial ports | 2, within the 4 | 1 |
| Groups joined per socket | 4 | 4 |
| One send or receive | 64 KiB for TCP and serial, 65 507 bytes for UDP | the same |
| Unread serial input held by the host | 64 KiB; more closes the port with an error | the same |
| Wait | time left in the call | time left in the operation |

### 3. The world for drivers

```wit
package wyrm:driver@0.1.0;

world framework-driver {
  import wyrm:io/clock@0.1.0;
  import wyrm:io/random@0.1.0;
  import wyrm:io/log@0.1.0;
  import wyrm:io/poll@0.1.0;
  import wyrm:io/tcp@0.1.0;
  import wyrm:io/udp@0.1.0;
  import wyrm:io/serial@0.1.0;

  // Pure: no I/O is granted while one of these runs.
  export describe: func() -> list<u8>;                                   // CBOR, see below
  export check: func(level: u8, configs: list<u8>) -> result<list<u8>, list<u8>>;
  export convert: func(action: string, args: list<u8>, folder: bool) -> result<list<u8>, list<u8>>;

  // On the instance of one connection. Every reply is CBOR
  // {result, cut, outcomes, changed, came, note}: what `take_outcomes`, `take_changed`,
  // `arrivals` and `status_note` give a native driver; `cut`: its own bound ended it.
  export open: func(conn: list<u8>) -> result<list<u8>, list<u8>>;
  export set-plan: func(id: u32, dev: list<u8>, points: list<u8>) -> result<_, list<u8>>;
  export drop-plan: func(id: u32);
  export ping: func(dev: list<u8>) -> result<list<u8>, list<u8>>;
  export poll: func(plan: u32) -> result<list<u8>, list<u8>>;            // all readings at once
  export write: func(dev: list<u8>, id: string, point: list<u8>, value: list<u8>)
      -> result<list<u8>, list<u8>>;
  export invoke: func(target: list<u8>, action: string, args: list<u8>)
      -> result<list<u8>, list<u8>>;
  export idle: func(timeout-ms: u32) -> result<list<u8>, list<u8>>;      // the pump
  export close: func();
}
```

The name is not `driver`: `wyrm:link` has a world of that name (`PackageWorld::Driver`).

**Which part of `Erased` goes where.**

| `Erased` (every method) | In the component form |
|---|---|
| `name`, `rescan`, `diagnostics`, `diag_extra`, `folders`, `stale_while_waiting`, `stale_misses` | constants in `describe`, asked once per loaded component |
| `conn`, `dev`, `point` (kinds, schemas, secret names) | `describe` |
| `actions(level, kind)`, `root_imports`, `device_imports`, `reads_folder(action)` | tables in `describe`: the level, kind and action are closed sets |
| `parse` | the host applies the schema (`normalize`), then `check` for the rules between fields |
| `kind`, `to_value`, `public_map`, `same` of a config | the host, from the schema (secrets are marked there) |
| for a point: `point_meta`, `poll_period`, `point_actions` | the answer of `check` for that point, kept beside its config |
| for a device: `ping_period`, `read_back_on_error`, `republish` | the same, for a device |
| for a connection: `io_timeout`, `listens`, `max_devices` | the same, for a connection |
| `poll_timeout(conn, plan)`, `write_timeout(conn, point)` | they depend on two things, so the guest applies them itself around its future and answers `cut`. The shim gives the framework the host's cap |
| `convert`, `convert_folder` | `convert` |
| `plan` | host side: an id and its points. The instance gets it by `set-plan` before its first poll, and again after a trap |
| `open`, `ping`, `poll_readings`, `write`, `invoke` | the export of that name |
| `remote`, `arrivals`, `apply_remote` | `idle`; what a scan found (mbus) comes as `came` in the reply of `invoke`, without a pump |
| `take_outcomes`, `take_changed`, `status_note` | fields of each reply |
| `choices` | the host: for a serial field it lists the ports of the machine |
| `invoke_later` | not in 0.1.0: the action runs in turn. can, dnp3, iec104, knx and lorawan use it, and they come late |
| `serve`, `is_server`, `server_actions` | never (`false`, empty): server kinds stay in the process form |
| `Driver::keep_in` (data directory) | never; only dlms needs it, see step 6 |

`check` takes at most 256 configs per call. `Lvl` gets `prepare(&[(kind, value)])`, a no-op for native
drivers, and `load.rs` calls it before it parses a device's points one by one.

**Instances and threads.**

- One **connection instance** and one OS thread per running connection, as `links/wasm` has now. A
  silent device holds only its own thread.
- One **config instance** per link for `check` and `convert`. It has no I/O. So `add_*` or `edit`
  never waits for a device.
- An instance lives as long as its connection runs, **across reconnects**. This matters: SNMP keeps
  the clocks of agents and the times of rediscovery, and BACnet the next invoke id, in statics so
  that a reconnect goes on from them (`links/snmp/src/client.rs:94`, `:133`;
  `links/bacnet/src/lib.rs:1297`). In a component a static is per instance. After a trap or an edit
  it is empty. SNMP then learns the clock again. BACnet must start from a random id.
- **DLMS is different.** Its counter book is one per process because a counter used twice with one
  key repeats an AES-GCM IV (`links/dlms/src/counters.rs:83`). Two instances must never keep their own
  book. DLMS does not move before the host owns the counters (step 6).

**Time and cancel.** The operation and the guest's own running time get separate bounds:

- The *operation* has the bound the framework already uses: the driver's `io_timeout`, the
  `timeout_ms` of the action, and the driver's own poll and write bounds in the guest. The host caps
  it at 3 600 s for an action and at 600 s for the rest.
- The *guest* may run at most `call_ms` between two host calls. After a host call the host arms the
  epoch deadline again (`StoreContextMut::set_epoch_deadline`, wasmtime 51.0.2 `store.rs:1378`; it
  exists where 64-bit atomics do, so on ARMv7, not on ARMv6).
- Fuel is filled for `call_ms` in the same place. So a guest cannot compute for longer than `call_ms`
  without a host call. A guest that makes empty host calls in a loop is stopped by the operation.
- When the framework drops the call (timeout, `stop`, `edit`), the host sets `cut`. The running wait
  ends at once, and every further I/O call fails. The guest's executor drops the driver's future, as
  tokio does natively, and returns. A guest that has not returned after `call_ms` is interrupted, and
  its instance is made again. A normal stop makes no trap.

**The pump.** The owner task of a connection already waits on requests, `remote` and `arrivals` in
one `select`. The shim turns that wait into `idle`. The guest runs its background tasks there. When a
request comes, the host raises `asked`, `idle` returns, and the request follows. A driver whose
`describe` says it has no background work gets no `idle` calls.

**Names at run time.** The framework uses `&'static str` for kinds, params and actions
(`ParamSpec`, `driver/params.rs`). The shim interns the names of `describe`: each different text is
kept once for the life of the process. The bound is 256 KiB for one component. This is a small,
bounded leak, and it avoids changing about 15 places and every native driver. The shim object itself
is kept too, one for each different component file, because `Drv` is `&'static dyn Erased`.

**How the framework starts on it.** `Framework<D>` calls `Core::start(erased::<D>(), tree, ctx)`
(`driver/framework/link.rs:17`), and `Core` is not generic. So the SDK gets a second, small `Link`
beside `Framework<D>`: driver name `driver`, config = the host keys `component`, `net`, `serial`,
`memory_mb`, `call_ms` and the tree. It takes the host keys out, loads the component, builds the shim
and calls the same `Core::start`. The trait of the shim gets a public name in the SDK, because the
shim lives in `links/wasm`.

**From the package to the running driver.**

| Place | Change |
|---|---|
| `wyrm-link-sdk/src/package.rs` | `PackageWorld::FrameworkDriver010` = `wyrm:driver@0.1.0`; capabilities allowed for it |
| `wyrm-wasm-host/src/lib.rs`, `component_world` | `ComponentWorld::FrameworkDriver`, told by its exports `describe` and `set-plan` |
| `wyrm-packages/src/packages.rs`, `wasm_world` | returns the capabilities for it (today it refuses them for all but apps) |
| the same, `link_params` | the host keys, and no `connections`. Today a component that is no app gets one connection `main` of the driver `wasm` |
| `wyrm-admin`, where a `wasm` package picks its link driver | `driver` for this world, beside `app` and `wasm` |
| `links/wasm`, `reload_component` | an update makes new instances, connection by connection |

### 4. One source for both forms

Three crates carry it. All sizes are estimates except the first.

| Crate | Content | Code lines |
|---|---|---|
| `wyrm-driver-api` | `Driver`, `Params`, branch types, `LinkError`, moved out of `wyrm-link-sdk`; it re-exports them, so native links change nothing | about 900, moved (measured) |
| `wyrm-link-io` | what drivers use in place of tokio: `TcpStream`, `UdpSocket`, `SerialPort`, `Instant`, `sleep`, `timeout`, `spawn`. Native: re-exports of tokio. wasm32: a small executor over `poll.wait` | 600–700 |
| `wyrm-link-guest` | `export_driver!(SnmpDriver)` beside `export!` | 400–500 |

`TcpStream` and `SerialPort` implement tokio's `AsyncRead` and `AsyncWrite` in both forms, so a codec
over a generic stream does not change. The `Driver` trait stays async and stays as it is.

Known obstacles of the split, all checked in code: `impl From<zenoh::Error> for LinkError`
(`wyrm-link-sdk/src/error.rs:84`) cannot stay when the type moves (a function replaces it);
`apply_remote` takes a `tokio::time::Instant` (`driver/mod.rs:611`); the derive macros write
`::wyrm_link_sdk::driver::params` in six places (`wyrm-link-sdk-derive/src/lib.rs`).

The host side:

- `crates/wyrm-link-portable/src/io.rs`: the handle table with UDP, serial, wait and the checks,
  about 700 lines (estimate). `RuntimeServices` uses it for native and WASM apps, and the driver
  shim uses it too.
- The sockets are tokio's, driven from the engine thread with `Handle::block_on`, so that `wait` can
  watch several handles. The TCP code of `services.rs` stays as it is for apps. The driver world uses
  the new table. The second TCP copy in `wyrm-wasm-host` (`Net`, for `wyrm:link`) is not extended.
- `Host` and `Services` get `udp_*`, `serial_*` and `watch` with the default `not_supported`.

### 5. Grants

**In the manifest.** UDP goes into the existing `net` list with a mark:

| Entry | Allows |
|---|---|
| `10.0.5.0/24:502` | TCP, as today. It never opens UDP |
| `udp:10.0.5.0/24:161` | send to these addresses and this port; receive from these addresses |
| `udp:224.0.23.12:3671` | the same for a group, and `join`. The class rule of `NetPolicy` holds |
| `udp:bind:47808` | bind this local port. Port 0 needs no entry |
| `udp:broadcast:47808` | the `broadcast` option, and sends to `255.255.255.255` or a broadcast address inside a granted network, on this port |

`bind` and `broadcast` are reserved words there, not host names. The mark is inside `net` for two
reasons. The install result, the audit record, the link param and Studio show the list already. And
an older broker refuses the entry: `NetPolicy::parse` takes neither `udp:bind` nor `udp:10.0.5.0/24` as
a host name or an IP address.

Serial is a new field: `"serial": 1`, the number of ports that the package asks for. A package never
names a path, because it cannot know one. An older broker refuses the unknown field
(`deny_unknown_fields`, `package.rs:273`).

**Caution for the implementer:** Studio's `requested_rights.dart` reads the fields it knows. It would
not show `serial` to the person who confirms. The Studio change ships in the same step, or the field
is not accepted.

**Confirmed by a person.**

- *App:* the person with `config` sees the list at the install and may edit the params `net` and
  `serial`. `serial` is `<name>=<path>` pairs, for example `meter=/dev/serial/by-id/usb-…`. The app
  knows only the name. An asked port without a path is not granted.
- *Driver:* a general SNMP package cannot know the agents of a site. So the address that a person
  with `config` types into a connection or device **is** the grant for that address and port. The
  same holds for a serial path. This is what such a person can do with a native link today.

Rules for the second case, so that the component cannot grant itself anything:

1. The schema marks the field. Two forms are needed: address and port in two fields
   (`#[param(reach = "udp", port = "port")]`), and both in one text as BACnet has it
   (`#[param(reach = "udp", default_port = 47808)]` for `ip[:port]`). `"tcp"` and `"serial"` are the
   other values. The install result lists the marked fields.
2. The **host** reads the value from the stored params. It never takes an address from the guest.
3. An address that is **equal to its schema default** grants nothing. The host cannot tell a typed
   default from a filled one, because `normalize` (`driver/params.rs:252`) fills defaults before the
   tree is stored. A port counts with its default: who types an agent's address and leaves port 161
   gets that address on port 161.
4. A typed address of a special class, a broadcast and a bind port need an entry in the link's
   `net` as well. So a simulator on `127.0.0.1` needs one too.
5. A typed DNS name is resolved by the host. It may lead to a private address, not to a special one.
6. A device that a driver finds by itself (`arrivals`, Who-Is) is reached, and heard, only inside a
   `net` entry. BACnet over Who-Is needs `udp:<subnet>:47808`, `udp:bind:47808` and
   `udp:broadcast:47808`.
7. Arguments of actions grant nothing.

**What the grant does not give.** Access to the port needs rights of the operating system: the
broker's user must be able to open the device (on many Linux systems the group `dialout`), and a
container must get the device. `docs/links.md` says so, and the error names the path and the reason.

### 6. Listening for TCP: out

It is needed for the Modbus slave, the DNP3 outstation and dial-in, the IEC 104 controlled station,
DLMS dial-in and the OPC UA server. It is left out for these reasons:

- It needs a grant of another kind: who may connect to the broker's host.
- It needs an accept queue, many sessions per instance and, for DNP3 and IEC 104, TLS with a server
  key.
- It gains little: a server kind is rare on a small board, and such a site can keep the process
  package.

A UDP port is different: one bound socket, no sessions, and the sender filter above.

The component form of these protocols therefore has the client kinds only.

**Two forms of one protocol.** The name `snmp` belongs to the process package in the official
manifest. The component is the package `snmp-wasm`, and the manifest entry gets `forms.wasm:
"snmp-wasm"`. ADR 0083 takes the component whenever the manifest names one (`package_named` in
`control/providers.rs`), for each link of that driver. That would move a stored Modbus slave to a
component that has no slave. So the manifest gets two more fields and the broker these rules:

- `prefer` (`process` or `wasm`, may differ by host). Without the field the component comes first, as
  in ADR 0083, so the platform links do not change. Each protocol entry starts with `process`, and
  turns to `wasm` when the gates are passed. For these entries the field decides for a **new** link
  only.
- `wasm_lacks`: the connection kinds that the component does not have. Studio shows them before an
  install.
- A stored link keeps the package it is on. A broker that updates from a release before ADR 0083
  gives the links of an entry with `prefer` or `wasm_lacks` the process form. Nobody has to read a stored tree for the choice.
- A person moves one link with a new action `use_package {package}` on `sys/links/<id>`. It uses the
  operation ADR 0083 has (`SetLinkPackage`), so id, params, data and grants stay. The way back is the
  same.
- A connection of a kind that the component lacks is kept in the tree with a configuration error that
  names the process package, and it does not run. Nothing is deleted.
  A `Slot` keeps the raw params beside such an error today (`driver/framework/config.rs:129–160`).
  `describe` therefore names the lacking kinds too. Without them a level with one kind left (`can`)
  would no longer read `kind` as a structural field, and the stored tree would mean something else.

### 7. Which links move

| Link | Verdict | What it needs, or why not |
|---|---|---|
| snmp | component | UDP unicast. **Pilot** |
| mbus | component | serial with RS-485, or TCP. **Serial pilot**: its bus is already generic over a `Wire` trait (`bus.rs:30`) |
| bacnet | component | UDP broadcast, bind 47808, random invoke ids at start; `net` entries for the subnet, bind and broadcast |
| s7, enip | component | the driver world only |
| modbus | component, client kinds | serial; an own Modbus TCP frame codec, because tokio-modbus' `tcp` feature needs tokio `net`. Slave kinds: process |
| dlms | needs more | the counter book in the host; dial-in: process |
| knx | needs more | `idle`; UDP multicast and `route` |
| wmbus | needs more | `idle`; serial |
| can | needs more, in part | the UDP bridge kind with `idle`. SocketCAN: process for good |
| http, prometheus, mikrotik | needs more | a `tls` interface with client certificate, fingerprint and "no check"; the HTTP client of `wyrm-link-net` in place of hyper |
| mqtt, lorawan | needs more | the same `tls`, `idle`, an MQTT client without tokio `net` (`crates/wyrm-uplink/src/mqtt.rs` has a portable one for uplinks; whether it does QoS and subscriptions as rumqttc does was not checked); lorawan also WebSocket |
| dnp3, iec104 | needs more, last | the same `tls`, `idle`, later answers; server and dial-in kinds: process |
| opcua | process | async-opcua is client and server on tokio `net`, with PKI files and `spawn_blocking`; the link is also a requester of the tree |

## Performance

### What is known

| Figure | Value | Source |
|---|---|---|
| One event through an app, native / WASM, M4 Max | 0.1 µs / 1.4 µs | `docs/links.md` |
| Restart of an instance after a trap | 20–30 µs | `docs/links.md` |
| Resident memory of an idle instance | about 70 KiB | `docs/links.md` |
| Framework, per polled sample, M4 Max | 2.4–2.9 µs CPU, 32 allocations | ADR 0004, amendment |
| Speed on 32-bit ARM | wasmtime's interpreter, about 10 times slower than compiled | `docs/operations.md:104` |
| Compile at the start | "some seconds of one core on a small board" | `docs/operations.md:1003` |
| SNMP, 500 points at 500 ms, Pi 4B, inside the broker | 5 % of one core | `docs/backlog.md` §14 |
| Modbus, 2 000 points at 100 ms, Pi 4B, inside the broker | 16 % of one core | `docs/backlog.md` §14 |
| DQL, one value per event, Pi 4B | its engine thread is full at 10 000 values/s | `docs/backlog.md` §14 |

The last row is why `poll` returns all readings of a group in one reply. Then the cost of the
boundary is per poll: about three host calls per request on the wire, one call, one reply. What stays
per value is one CBOR encode in the guest and one decode in the host. **That cost was never measured,
and this draft gives no figure for it.**

A component also saves something a process pays: in the process form each value crosses a TLS session
to the broker's router.

The memory saving is not proven either. Native private memory of 3.9 MB is replaced by compiled code,
one thread and one instance per connection, and allocator arenas: `docs/operations.md:1003–1013`
reports 90 MB saved with `MALLOC_ARENA_MAX=2` for ten WASM links on a Pi 4.

### What must be measured before a protocol moves

On the Raspberry Pi 4B (aarch64, compiled) and the BPI-M2U (ARMv7, interpreter), release build,
simulators on another host, the three forms (in the broker, process, component), with
`tool/stand/max_load.py`:

1. CPU per value and per poll at 500 and 2 000 points, and at the protocol's hardest settings.
2. Private memory of the whole system per link: 1, 4 and 10 connections. The threads are the risk.
3. Time and peak memory of the compile at a start, and the time until the first value.
4. Time to load a stored tree of 10 000 points (`check` in batches).
5. p99 of a poll and of a `~set` with its read-back.
6. Serial: the turn of RTS and the gap at 9 600 and 115 200 baud, with a logic analyser or a second
   adapter. A pty has no timing.
7. SNMPv3: opening a session. Making a key hashes 1 MB per password (`links/snmp/src/lib.rs`,
   `KEY_MS` = 3 000 for slow boards). In the interpreter this is the step most likely to break
   `call_ms`.

### Gates

**Decided by the owner on 2026-12-29, after the figures of step 2.** They replace the table below, which
is the first proposal:

1. Driver components are for 64-bit boards. On ARMv7 a protocol keeps its process package.
2. CPU: at most 1.5 times the **process form**. Step 3 measures that form for the first time.
3. Private memory: at most 2 MiB for a link with a component of its own. Withdrawn on 2026-12-30, see "Decided".

The gates for the first value and for missed polls stay as proposed.

| Gate | Pi 4B | BPI-M2U |
|---|---|---|
| CPU against the process form | at most 1.5 times | at most 3 times, and under 25 % of a core at 500 points per second |
| Private memory per link with one connection | at most 1.5 MB | at most 1.5 MB |
| First value after a start | at most 5 s later than the process form | at most 15 s later |
| Polls missed at the settings of the stand | none | none |

A protocol that passes on the Pi only gets `prefer: wasm` for 64-bit hosts only. The process package
stays for ARMv7.

## Build plan

Each step is merged, tested and useful alone. New sizes are estimates.

**Step 1. The interfaces, for apps.** Useful alone: a third party can write a UDP or serial app.
- Files: `crates/wyrm-wasm-host/wit/io/io.wit`, `wit/app4/app.wit`, `src/lib.rs` (`Import`,
  `AppWorld::V4`, `pre`); `crates/wyrm-link-api/src/{lib,buffer,net}.rs`, new `serial.rs` (path
  rule); `crates/wyrm-link-portable/src/{io,services,runtime,engine,native}.rs`;
  `crates/wyrm-link-guest/src/lib.rs`; `crates/wyrm-link-sdk/src/package.rs` (`App040`, `serial`);
  after ADR 0083 `crates/wyrm-packages/src/packages.rs` (`link_params`, `wasm_world`, `check_net`) and
  `crates/wyrm-admin/src/control/install.rs`; `studio/models/lib/{requested_right,package_manifest}.dart`,
  `studio/business/lib/wyrm/decode/requested_rights.dart`; `docs/links.md` §8 and §9.
- Tests: a test app that echoes over UDP and over a pty pair, native against WASM with one log of
  events; grants (TCP entry does not open UDP, a foreign sender is dropped, no broadcast without its
  entry, group and bind entries, a path outside the rule, a symbolic link that leaves it);
  truncation; `watch` under a flood; a wait ends with the call; components of 0.1.0 to 0.3.0 still
  load; a component that does not use `serial` does not import it; Studio shows both requests.

**Step 2. The driver world, with `mockdev`.** No protocol and no I/O, so it measures the boundary.
- Files: new `crates/wyrm-driver-api` and `crates/wyrm-link-io`; `wyrm-link-sdk` (re-exports, `Lvl`
  gets a batch `prepare`, `load.rs` uses it, `Erased` becomes reachable for the shim);
  `wyrm-link-sdk-derive`; `wyrm-wasm-host/wit/driver/driver.wit` and its world;
  `wyrm-link-guest` (`export_driver!`); the shim in `links/wasm/src/driver.rs`, about 900 lines; the
  package files of the table "From the package to the running driver".
- Tests: the framework's `driver_*` tests that use `mockdev`, run with the native and the component
  form; a trap in a poll; `stop` during a long action; a
  request that comes during a long poll does not make its waits spin; a slow connection beside a fast one; `edit`
  while a poll waits; a tree of 10 000 points loads.
- Measure: figures 1 to 5 on both boards. **Stop here if the boundary alone fails the gates.** Step 1
  stays useful.

**Step 3. Pilot: SNMP.** Why SNMP: only unicast UDP on a free port, no background task, no listener,
its I/O is in one file (`client.rs`), its codec and crypto are pure Rust, and it has a simulator.
Its v3 crypto is the hardest load for the interpreter. An answer from it is an answer for
most of the others.
- Files: `links/snmp` (I/O and clocks through `wyrm-link-io`, a wasm32 build), `links/official.json`
  (`forms.wasm`, `prefer: process`), `crates/wyrm-packages/src/official.rs`,
  `package_named` and the action `use_package` in `crates/wyrm-admin`, CI build and package.
- Tests: the 1 771 lines of `links/snmp/tests` against both forms (the component needs
  `udp:127.0.0.1:<port>` entries for the simulator); one link moved from process to
  component and back keeps tree, ids, grants **and its sealed passwords** (that secrets open in both
  forms was not checked); the gates.

**Step 4. Serial pilot: M-Bus.** Half duplex, RTS, echo, a one-hour scan with arrivals.
- Files: `links/mbus`; its RS-485 code moves to the host.
- Tests: its own tests over a pty (which the path rule must admit in tests) and over TCP with a
  loopback entry; timing on a board with a real adapter; `stop` in the scan.

**Step 5. The rest without new interfaces:** s7, enip, bacnet, modbus client kinds, one at a time,
each through the gates. **Then review.** These six protocols are the likely needs of a small board.
Steps 6 to 8 start only if the measured saving is worth them.

**Step 6. The pump and the counter book:** `idle` in use for wmbus, knx and the UDP kind of can. Then
a `counter` interface (`reserve(key-id, count)`, on disk before it returns, one book per broker) for
dlms.

**Step 7. `wyrm:io/tls`:** client certificate, fingerprint, server name, no check. Then http,
prometheus, mikrotik, then mqtt and lorawan.

**Step 8. dnp3 and iec104,** client kinds.

**Process for good:** opcua, SocketCAN, every TCP server and dial-in kind, and on ARMv7 every protocol
that fails the gates there.

## Cost

| | Lines |
|---|---|
| Step 1 (estimate) | 1 500–2 000 with tests, plus Studio |
| Step 2 (estimate) | 900 moved, 2 500–3 000 new, 1 200 of tests |
| A protocol of step 3 to 5 (estimate) | 150–400 changed; modbus more, for its TCP codec |

- The broker keeps the framework and gets the I/O table. It gets no protocol, so ADR 0083 holds. A
  serial library comes back into the broker binary. Its size was not measured.
- A fault of a component stops its instance. A fault in the new host I/O code is a fault in the
  broker. That code is small and shared, and gets the tests of step 1.
- One OS thread per connection. A site with 200 connections of one protocol should keep the process.
- Two forms of one protocol must be tested until the process form is dropped, if ever.

## Not done here

- Listening for TCP, and TLS as a server.
- SocketCAN, raw sockets, USB and Bluetooth as imports.
- The kernel's RS-485 mode (`TIOCSRS485`). RTS from user space is what mbus does today.
- Several connections in one instance. It would save threads, and it would let one device stop
  another.
- WASI sockets. They have no serial ports, and their grants are not ours.
- Removing process packages.
- A cache of compiled components on disk: ADR 0010 rejected it, and that holds. So each start compiles.

## If wrong

- *The boundary is too slow:* step 2 shows it with `mockdev`, before any protocol was changed. Apps
  keep UDP and serial. The new crates are used by native drivers through re-exports and can stay.
- *It is too slow on ARMv7 only:* `prefer` stays `process` for that host.
- *A protocol misbehaves as a component:* its `prefer` goes back to `process`. The tree and the
  params are the same, so the link moves back as in ADR 0083.
- *An interface is wrong:* 0.1.0 stays frozen and served, and a new version comes beside it.
- *The memory saving is small:* the disk saving stays (about 14 MB against less than 1 MB per
  protocol). Then stop after step 5.

## Decided

The owner accepted the design with each recommended answer (2026-12-28):

1. The framework stays in the broker; only the driver becomes a component (C).
2. An address or serial path that a person with `config` types into a connection is the grant for it,
   with the seven rules of section 5. DNS names that lead to private addresses are included.
3. The process package is the default until a protocol has passed the gates (`prefer`).
4. The gates hold for step 2 and are set again with its figures (set on 2026-12-29, see "Gates").
5. SNMP is the pilot, then M-Bus.
6. Listening for TCP is out. Server kinds stay in the process packages.
7. Stop after step 5 and review.
8. `wyrm:app@0.4.0` also gets `on-check` and several values in one event, in step 1.

Decided by the owner on 2026-12-30, after the figures of step 3:

9. The memory gate (2 MiB for a link) is withdrawn. Links stay separate, each a component or a process of its
   own, and their memory is no gate for now: it is far below what a runtime with a virtual machine takes. The
   gates for the CPU, for the first value and for missed polls stay.
10. A site that needs its links to share memory must have a way to do it, with documentation:
    - Today: several links on one component package share its compiled code. For `mockdev` such a further link
      cost 0.93 MiB on the Pi 4B, and 1.9 MiB with a component of its own (step 2). SNMP was not measured in
      this shape. The steps are in `docs/links.md`, "When memory matters".
    - Planned, not designed and not built: several links in one process.

## Step 1 as built

What a portable app has now: `Host::udp_*`, `Host::serial_*`, `watch` and `unwatch`, `monotonic_us`,
the events `App::on_ready` and `App::on_values`, and a check (`~act/<a>?check`) in all three modes. The
native engine, the process form and the WASM engine use one table of sockets and ports
(`crates/wyrm-link-portable/src/io.rs`).

**Where it differs from the design above, and why:**

| Design | Built | Why |
|---|---|---|
| Sockets are tokio's, driven with `block_on` | Sockets of `std` on the engine thread, as TCP has them; tokio only says that one is ready, and reads the serial port in a task | One way of waiting for all I/O of an app. The driver world of step 2 may need the other |
| `wit-component` drops an interface that the code never calls | True, but a `dyn Host` holds every function. So an app says `const UDP` and `const SERIAL` (default `false`), and the guest crate calls nothing else | Without it each app would import `serial`, and the install would refuse it. The native form keeps to the same two constants |
| `watch` for UDP | Also for TCP and TLS connections | The same call, and an app with a protocol over TCP needs it more |
| `wit/io/io.wit` beside the worlds | `wit/app4/deps/io/io.wit` | The place where the WIT tools look for a package that a world names |
| The error of `serial.open` names the path | The app's error names the port, the log of the broker names the path | The app is not told the path |
| `join` needs an entry for the group | Yes, and the entry does not cover the senders: members of a group send from their own addresses, so an app also needs the subnet, as `udp:10.0.5.0/24:3671` | A group entry that lets everyone send would undo the sender filter |
| `recv` of a serial port waits `timeout-ms` | It is the wait for the first character. A line that is not silent when the call ends gives `timeout`, and what came stays | A frame at 300 baud is longer than any useful wait for its start |
| Several values in one event | The app says how many it takes: `App::VALUES`, export `max-values`, 1 by default, at most 256. One event has at most 64 KiB of values | All values of a call share its `call_ms` and are lost with it, so an app that waits for the network for each value must get one at a time. The host cannot tell such an app from one that answers many values with one request; the app can |
| `on-check` | All I/O is refused in it (`not_supported`), and its effects are dropped | A check does nothing |
| Counted drops are on the link's status | The attribute `udp_dropped` on the root of the link, written at most each 10 s | A flood must not become a flood of writes |
| A broker backup | What its links may do and what their params open beyond the links here is shown and needs `accept`: grants, and the network entries and serial ports in their params. A link counts as the same only with the same package and the same files of it | The backup says it itself |

**The number in `serial`.** It is what the package asks for: the install shows it, an update that
raises it asks again, and a component that imports `serial` without it is refused on every way in. The
grant is the param `serial` of the link, `<name>=<path>` pairs that a person with `config` writes, at
most 2. The broker does not compare their number with the manifest: a person who names a port has
decided it, and a manifest cannot name one.

**Bounds on what an app says.** A name of a host or a port has at most 255 bytes, an address of a
component 64, a line of the log 4 096 (the rest is cut); an error repeats at most 256 bytes of a key.
The commands of one event hold at most 32 MiB in memory beside one store's worth of writes, whatever
number of values it carries. One notice of readiness is under way for all of a link; a handle waits
for its turn once, and not after it is closed. So `watch` in a loop costs the host nothing.

**Echo.** `echo` says that the adapter echoes. The host holds our own bytes back until all came and
then drops them. A part of them that nothing follows for 50 ms, or that something else follows, was an
answer and goes to the app. An answer that repeats the whole request (Modbus function 5 or 6) cannot be
told from an echo, so `echo` is wrong for an adapter without one.

**What breaks.**

- An app built with this `wyrm-link-guest` is a component of `wyrm:app@0.4.0`. A broker up to 0.4.3
  refuses it. Packages that are installed or published stay as they are, and this broker runs them.
- `serial` is a param of the host now, as `net` is: an app does not see it.
- `udp:<port>` in `net` was a host with the name `udp`. It is refused.
- `Event::Value` of an engine is `Event::Values`, and `GuestHost` has a type parameter.
- `install_backup` and `restore_apply` ask for `accept` in more cases (the last row above).

**Process packages** (ADR 0085). A portable app that runs as a process opens its ports in its own
process, so its package needs `host.serial_ports` beside `capabilities.serial`: the first opens `/dev` to
the process, the second says how many named ports the app has. The broker opens the ports of a component,
which needs no `host`.

**What a restore shows.** `Control::new_reach_of` compares the registry that is in place after a broker
restore with the one here and shows what is new: other code of a link, the host (ADR 0085), grants,
network and serial ports. It reads the registry only: the definitions of the links with their params, and
the records of the packages. A right counts as had only by the same link with the same driver, package
version and files; a link that waits for the package of its driver is judged by that package. It does
**not** read the connections that a driver keeps in the link's own directory (`framework.tree`, sealed),
which come with `links` and with a link backup. A restore that brings such files says so and needs
`accept`; listing their entries is open.

**Packages of a restore.** They must be the versions of the registry that is in place after it, with the
same files when that is the one here, or the restore is refused. The program, its arguments and what a
package asks for are taken from the manifest of the checked files, never from the record in the backup:
the files of the backup, or those here. A package without files refuses the restore; a kept previous
version without them is dropped from the record. A component is put in place for links only with its
record. At a start, a record whose entry is not a file below the package's directory does not run.

**Known limits.** Values of a subscription that the app ends inside `on_values` are still in that call.
Closing a watched handle waits until its copy is closed: microseconds, at most 1 s when the runtime
hangs.

**Not measured:** the size of the serial library in the broker, real adapters (a pseudo-terminal has no
timing), the turn of RTS on a line, and Windows.

## Step 2 as built

A driver of the framework runs as a component. `mockdev` (`links/mock/src/df.rs`) is one source for
both forms: `Framework<MockDev>` compiled in, and `export_driver!(MockDev)` for wasm32. The tree, the
polls and the publishing are the framework's own in both. `mockdev` has no I/O, so this step has no
sockets and no ports.

- `crates/wyrm-driver-api`: the trait `Driver`, its types, and what crosses the boundary (`wire`).
- `crates/wyrm-link-io`: time, timers and tasks. Native: tokio's. wasm32: an executor over `poll.wait`.
- `crates/wyrm-wasm-host/wit/driver` and `src/driver.rs`: the world and its runner (`DriverRunner`).
- `links/wasm/src/driver`: the link `driver` (`DriverLink`). `shim` is the component as an `Erased`
  driver, `env` its constants and the config instance, `conn` the thread of a connection.
- `wyrm-link-sdk`: `driver::erased` is public for the shim, `DynFramework` starts the framework on a
  driver that is an object, `Lvl` has `prepare` and `settle`.
- A package with a component of this world installs as `pkg:<name>` and runs on the driver `driver`.

**Where it differs from the design above, and why:**

| Design | Built | Why |
|---|---|---|
| The host serves all seven interfaces | `clock`, `random`, `log` and `poll`. A component that imports `tcp`, `udp` or `serial` is refused, at the install and at the load | `mockdev` needs none, and an import without its grants would be a hole. The files of step 3 gain: the host side of `udp` for drivers, the socket types of `wyrm-link-io`, the check of `net` and `serial` against it |
| `describe` says whether the driver has background work | Every reply says whether tasks are alive (`tasks`), and `idle` is called while they are, or while the connection listens | A driver starts and ends its tasks at run time |
| `changed` in the replies | Left out | Only server kinds have it, and they stay in the process form: `check` refuses them |
| `convert` returns nodes | It returns the text of branches (`wyrm-driver-branch/1`) | One reader of branches, with its bounds, for files and components |
| `prepare(&[(kind, value)])` | `prepare` over the raw nodes and `settle` after the load. Equal configs are asked once | The answers may hold secrets, so they are dropped when the branch is loaded |
| An update makes new instances, connection by connection | The links of the package restart, as those of any driver | The configs of a running tree were read with the schema of the old component. A new schema needs a new load |
| One shim object for each component file, for good | One for each link that runs at the same time, used again after a `stop` | An update of a component would have kept one more each time |
| Names: 256 KiB for one component | 256 KiB for one **package**, over all its loads and versions | See below |
| `choices` for a serial field | Empty | Comes with serial ports (step 4) |
| `wyr link pack` | Packs a component of this world (`--component`, and `kind = "wasm"`). It does not turn off the default features of a crate | A driver crate whose default features are its native form (as `links/mock`) needs `--no-default-features`: step 3 sets how such a crate says it |

**Names stay for the life of the process.** The framework takes the names of kinds, params, actions
and counters as `&'static str` (ADR 0004), so the shim leaks them. Each different text is kept once. A
package may add at most 256 KiB, counted by its name for as long as the broker runs: a link that
starts again adds nothing, and a component that names itself anew at each load runs into its own bound
and not into that of the others. `describe` is checked as a whole before a name is kept, and kept as a
whole, so a refused component leaves nothing. There is no bound over all packages, because one package
could use it up: the total grows with the number of package names that were installed.

**What a component says is bounded** before it is copied, shown or stored: a reply 4 MiB
and 524 288 items, `describe` 256 KiB, a text 512 bytes, a name 255, 64 kinds in a level, 64 params in a
kind, 1 024 choices, 64 actions, 100 000 readings of a poll, 4 096 outcomes and 64 devices that came in one
reply. The count of a list is checked before the list is read, and a longer one refuses the answer; `check`
answers for as many configs as it was asked. A default is a plain value that fits its own param, all
defaults of a kind have at most 4 KiB, and a table of actions at most 16 KiB, because each node has a copy.
The instances of a link write at most 100 log lines in 10 s. A period is at least 10 ms. A
reading counts only for a point of the plan that was polled, and once in a poll. Of a point's meta only the type, unit,
writable, choices, attributes, profile and display name are taken. A trap, an answer that cannot be
read and a call over its bound are transport errors: the connection opens again on a new instance, and
the other connections do not notice.

**Amendment 2026-12-30: one budget for what a component sends.** An answer is also charged for the memory it
takes once it is read (`wyrm_core::DecodeBudget`): at most 32 MiB, the bound that the commands of one event
of an app have, with 524 288 items and 40 levels. What `check` says of one point, its meta and its table of
actions, has 512 KiB each, and so has each table of actions in `describe`. The branch texts of one `convert`
share one budget of 32 MiB; a branch file that a person imports has 64 MiB. The same budget holds for the
other worlds: an answer of an app, the arguments of its host calls in one call together, the readings of one
poll of a `wyrm:link` component together, and the emits of one call of a flow node. Host calls over it fail
the event with `resource_exhausted`, as too many commands do. Two tables of 5 000 rows and 12 columns fit
one event.

**Where the calls run.** No call of a component runs on an async worker of the broker. A connection has its
thread. The config instance is called where the framework loads or changes the tree, in `block_in_place`,
and for a device that came on the thread of its connection. So the framework's `Lvl` and `convert` stay
plain functions, and native drivers do not change. `check`, `convert` and `describe` have `call_ms` in all:
a call of the host gives them no new time. A device that the connection has already is not checked again
(`Erased::arrivals` is told the known names). An `idle` that returns at once with nothing is followed by a
pause of 50 ms, and so is every one after 32 quick ones in a row, whatever they brought.

**A `check` that has no time.** It says nothing of its configs. They are asked for again in halves, and the
link asks for fewer at a time until the calls are fast again. A config that is too slow alone is asked for
twice more after the others, with a pause, and only then refused, with the reason. A link may lose 30 times
`call_ms` like this: calls that failed, and what the others take over their share, which is `call_ms` for
256 configs. It is never more than 60 s. So the whole time of a load is bounded by its number of configs. A tenth of the time that passes
is given back. When it is spent there is no answer, and that is never kept as the error of a node
(`Refused::NoAnswer`): an action answers `busy`, and a load fails as a whole, is made once more after 5 s,
and then the link does not start. The broker does not start it again by itself: a person does, or the next
start of the broker. Until the start has ended it holds one of the turns in which the broker starts links,
and a stop of the link waits for it. The worst case with the default `call_ms` is about two minutes, and 8 ms
more for each config and load.

**A stop that is not one.** `DynFramework::stop` says whether every task of the framework has ended. If one
has not, the driver object of that link is not given to another link. It says no as well when the caller of an
action left while tasks were on their way in or out of the tree.

**Open, small:** `ParamsReach` reads `net` and `component` from the connections of a framework driver too,
so a driver with params of these names shows entries that open nothing. How `~meta.cfg`
treats a param whose flags differ between two versions of a component is to be settled.

**What breaks.** Nothing that is installed. `?` still makes a `LinkError` from a
`zenoh::Error`, which is a boxed error, so now from any boxed error. A driver crate that names `wyrm_link_sdk::driver::params` in
its own macros sees the traits come from `wyrm-driver-api`.

### What was measured in step 2

`links/mock/examples/driver_boundary.rs`: the framework with `mockdev` compiled in ("native")
against the same framework with `mockdev` as a component, each case in a process of its own.
The Mac figures are medians of three runs; the memory table and the emulated ARMv7 run are one run each. "Native" is a link **in the broker**, not the process form of the gates: a process also
pays for its own runtime (3.9 MB) and a TLS session for each value. So a ratio here should be
stricter than the gate's, but the process form was not measured. The Raspberry Pi 4B was measured afterwards with the binaries of
the commands below: its figures come last. The BPI-M2U was not measured. These figures are from before the
changes of the review (where the calls run, counts, one reading of a point), and were not taken again.

Mac (M4 Max, a machine in use), CPU of the whole process in ms per second, and times:

| Figure | Native | Component | Ratio |
|---|---|---|---|
| 500 values/s in groups of 100 | 1.17 | 2.29 | 1.95 |
| 1 000 values/s in groups of 100 | 2.64 | 3.14 | 1.19 |
| 10 000 values/s in groups of 100 | 31.1 | 30.9 | 0.99 |
| 1 000 values/s in groups of one (1 000 polls/s) | 18.0 | 43.7 | 2.43 |
| `~set` with its read-back beside polls, p50 / p99, µs | 120 / 403 | 204 / 449 | 1.70 / 1.11 |
| Start to the first value, ms | 6 | 172 | |
| Peak resident memory of that start, MiB | 11.9 | 30.8 | |
| Start with a tree of 10 000 points, ms | 220 | 413 | 1.88 |

An earlier single run on the same Mac gave 1.91, 1.23, 1.32 and 2.66 for the four rows of CPU, and Linux
aarch64 in a container 2.58, 1.24, 1.24 and 4.42. So the small rows are uncertain by a third; what
holds in all of them is 25 to 66 µs for each poll and less than 1 µs for each value. No poll was
missed. The last line of the bench fits that cost and is only as good as the machine is quiet.

Memory, exact figures of `smaps_rollup`, Linux aarch64 (static glibc, in a container on the same
Mac), whole process with its Zenoh session, MiB. "Anonymous" is what the system cannot drop; the rest
of the private memory is pages of the program itself, mostly the compiler's.

| Links × connections | Native, anonymous | Component, anonymous | Native, private | Component, private |
|---|---|---|---|---|
| 1 × 0 | 1.2 | 3.4 | 8.3 | 16.4 |
| 1 × 1 | 2.0 | 4.3 | 9.2 | 17.3 |
| 1 × 4 | 4.0 | 6.7 | 11.2 | 19.7 |
| 1 × 10 | 7.8 | 11.3 | 14.9 | 24.4 |
| 2 × 1, two different components | 2.7 | 6.4 | 9.9 | 19.4 |
| 4 × 1, four different components | 4.1 | 10.0 | 11.2 | 23.0 |
| 4 × 1, one component | 4.0 | 7.2 | 11.2 | 20.2 |

- A further link costs 1.0 MiB when its component is compiled already, and **1.9 MiB** when it brings a
  component of its own. The same link native costs 0.7. A further connection costs 0.8 against 0.6.
- The first component of a broker costs 8.1 MiB once, 2.2 of them anonymous. A broker that runs any
  WASM link has paid it.
- Before this step the first component cost 13.0 MiB: glibc kept the small buffers that the compiler
  had freed. `wyrm-wasm-host` now calls `malloc_trim` after each compile, which helps every WASM link.

| Gate | Reading |
|---|---|
| CPU at most 1.5 times | Against the native form: holds for groups of 100 points from 1 000 values a second, and does **not** hold for groups of one point or at 500 values a second. On 64-bit hosts the component adds a cost of each poll and little for each value. Against the process form, which the gate names, it is not measured |
| 1.5 MB for a link with one connection | **Not met as it is written** for a link that brings a component of its own (1.9), and one link for a protocol is a usual case. Met by each further link of the package (1.0). The first component of a broker costs 8.1 more once. The process form takes about 3.9 for each link |
| First value at most 5 s later | Holds here (about 0.2 s, nearly all of it the compile). A board decides |
| No poll missed | Holds |

**Raspberry Pi 4B, 64-bit** (Cortex-A72, kernel 7.3, broker stopped, medians of three):

| Figure | Native | Component | Ratio |
|---|---|---|---|
| CPU, 500 values/s in groups of 100 | | | 1.32 |
| CPU, 1 000 values/s in groups of 100 | | | 1.31 |
| CPU, 10 000 values/s in groups of 100 | | | 1.30 |
| CPU, 1 000 polls/s of one value | | | 2.29 |
| `~set` with its read-back beside polls, p50 / p99, µs | 1 479 / 4 547 | 2 012 / 8 974 | 1.36 / 1.97 |
| Start, ms | 17 | 1 592 | |
| Start to the first value, ms | 19 | 1 596 | |
| Start with a tree of 10 000 points, ms | 2 765 | 4 665 | 1.69 |
| Peak resident memory of that start, MiB | 118 | 139 | |
| Private memory, no connection, MiB | 5.7 | 12.9 | |
| Private memory, 1 / 4 / 10 connections, MiB | 6.5 / 8.4 / 12.1 | 13.8 / 16.1 / 20.6 | |
| Private memory, 4 links, each its own component, MiB | 8.5 | 19.5 | |
| Private memory, 4 links of one package, MiB | 8.5 | 16.6 | |

The component adds 76.8 µs a poll and 3.61 µs a value. No poll was missed. A further link costs 1.9 MiB with
a component of its own and 0.93 MiB when it is one more of the same package.

**Raspberry Pi 4B, the ARMv7 binary** (the same Cortex-A72 in 32-bit mode, where the component runs in the
interpreter; broker stopped, medians of three; the memory with the broker running, one run):

| Figure | Native | Component | Ratio |
|---|---|---|---|
| CPU, 500 values/s in groups of 100, ms/s | 13.1 | 46.2 | 3.53 |
| CPU, 1 000 values/s in groups of 100 | | | 3.94 |
| CPU, 10 000 values/s in groups of 100, ms/s | 200 | 841 | 4.21 |
| CPU, 1 000 polls/s of one value | | | 4.89 |
| Start, ms | 20 | 2 276 | |
| Peak resident memory of that start, MiB | 9.1 | 22.0 | |
| Private memory, no connection, MiB | 6.1 | 13.4 | |
| Private memory, 1 / 4 connections, MiB | 6.4 / 7.4 | 13.9 / 15.2 | |

The component adds 231.5 µs a poll and 61.7 µs a value. No poll was missed. **The gate of 3 times for ARMv7
is not met on this hardware**, at any rate that was measured. The gate names the BPI-M2U, whose Cortex-A7
was not measured.

| Gate | Reading on the Pi 4B |
|---|---|
| 64-bit: CPU at most 1.5 times | Holds against the native form for groups of 100 (1.30 to 1.32). Does not hold for polls of one value (2.29) |
| ARMv7: CPU at most 3 times | **Not met** (3.53 to 4.89) |
| ARMv7: under 25 % of a core at 500 points per second | Holds on this core: 4.6 % |
| 1.5 MB for a link with one connection | Met by a further link of a package (0.93 MiB), not met by a link with a component of its own (1.9 MiB) |
| First value at most 5 s later | Holds: 1.6 s |
| No poll missed | Holds |

On ARMv7 the bench ran under emulation too: the component works in the interpreter, no poll was missed.
Its times say nothing about a board, but the ratios (CPU 2.4 to 4.6 times the native form) warn that the
CPU gate of the BPI-M2U is at risk. In the interpreter the cost of a value counts too (about 54 µs
beside 119 µs for a poll, emulated), so the values make most of the cost of a group of 100. A tree of
10 000 points had its first value after 15.0 s, native after 3.3 s.

**Reading.** The boundary works and misses no poll, but it is not free: the memory gate is not met by the
first link of a protocol, and the CPU gate does not hold for polls of one value. On the 64-bit Pi neither is
a reason to stop: 1.9 MiB is half of what the process form takes, and 77 µs a poll is 0.8 % of a core at
100 polls a second. On ARMv7 the CPU gate is not met on the hardware that was measured, so by the rule of
"Gates" the process package would stay there. Whether step 3 starts is the owner's decision.

**A cache of compiled code (a proposal; built later, see "Compiled-code cache as built").** Nearly all of the 1.6 s of a start on the Pi is the
compile, and the compiler's memory is most of what the first component costs. wasmtime can store compiled
code (`Component::serialize`) and read it back in milliseconds. It is cheap to build: one file for each
component, named by the hash of the component, the wasmtime version, the engine settings and the features
of the CPU. It is safe only when the broker alone can write that file, because `Component::deserialize`
runs what it reads as native code (`unsafe`). So: a directory of the broker with mode 0700, never a file from
a package, a backup or a restore, and an authentication tag with a key of the broker over the whole file,
checked before it is read. Without the tag, or with a wrong one, the component is compiled.

**What the board run decides.** The bench has no process form. A ratio to the native form at or below the
gate is evidence for a pass, if the process form costs no less than the native one. A ratio above it is
open until step 3 measures the process form. A failure on the BPI-M2U only keeps the process package on
ARMv7 (see "Gates"); the Pi 4B decides whether to go on.

**Gates, proposed again.** The owner decided otherwise on 2026-12-29: see "Gates".

| Gate | Pi 4B | BPI-M2U |
|---|---|---|
| CPU against the process form, groups of 10 points and more | at most 1.5 times | at most 3 times, and under 25 % of a core at 500 points per second |
| CPU the component adds to a poll, groups under 10 points | at most 0.5 ms | none: the process package stays |
| Private memory, a further link of a package | at most 1.5 MB | at most 1.5 MB |
| Private memory, the first link of a package | at most 2.5 MB | at most 2.5 MB |
| Private memory, the first component of a broker, once | at most 12 MB | at most 12 MB |
| First value, polls missed | as before | as before |

**The bench on a board.** Build the component on any host and the program with the toolchain stage of
`deploy/docker/Dockerfile` (`linux/arm64` and `aarch64-unknown-linux-gnu`, or `linux/arm/v7` and
`armv7-unknown-linux-gnueabihf`; the stage knows the target of its platform):

```sh
cargo build --release -p wyrm-link-mock --lib --no-default-features --features wasm \
    --target wasm32-unknown-unknown

P=linux/arm64    # or linux/arm/v7
docker buildx build --load --platform $P --target toolchain -t wyrm-toolchain -f deploy/docker/Dockerfile .
mkdir -p target/bench
docker run --rm -v "$PWD":/src:ro -v wyrm-bench-target:/target -v "$PWD/target/bench":/out \
    -w /src wyrm-toolchain sh -c '. /etc/wyrm-build
      CARGO_TARGET_DIR=/target cargo $CARGO_BUILD --locked --release --target $TRIPLE \
        -p wyrm-link-mock --example driver_boundary &&
      cp /target/$TRIPLE/release/examples/driver_boundary /out/'
```

Copy `driver_boundary` and `wyrm_link_mock.wasm` to the board and run
`./driver_boundary --component wyrm_link_mock.wasm`. The program is static and needs nothing else. All
cases take about ten minutes; `--only memory` and `--runs 1` make it shorter.

## Step 3 as built

`links/snmp` is one source in both forms: compiled in or as a process, as before, and a component with
`export_driver!(SnmpDriver, udp)`. The trait `Driver` did not change.

- `crates/wyrm-wasm-host/src/driver.rs`: the host side of `wyrm:io/udp`. It bounds and moves the calls;
  the sockets and the grants belong to a `DriverIo` that the embedder gives for one open connection.
- `links/wasm/src/driver/net.rs`: that `DriverIo`, on the same `IoTable` as an app's sockets, and
  `peers`, the one reader of the addresses that a person entered.
- `crates/wyrm-link-io/src/guest_net.rs`: `UdpSocket` and `lookup_host` for wasm32.
- `crates/wyrm-driver-api`: the mark `reach` of a param; `#[param(reach = "udp", port = "port")]` and
  `#[param(reach = "udp", default_port = 161)]` in the derive.
- `crates/wyrm-admin/src/control/use_package.rs`: `sys/links/<id> ▸ use_package`.
- `links/official.json`: `snmp` has the forms `process` (`snmp`) and `wasm` (`snmp-wasm`), and
  `prefer: process`.

**Where it differs from the design above, and why:**

| Design | Built | Why |
|---|---|---|
| No import without a grant, refused at the install and at the load (the order for this step) | `tcp`, `serial` and an unknown import are refused at both. A component that imports `udp` with no `udp:` entry in its manifest installs with a note, as step 1 has it for apps. It reaches nothing until a person enters an address | The grant of a driver is the address in the connection, which nobody has entered at the install. A refusal would refuse every SNMP package. The check is at each bind, send and receive |
| An address that a person enters is the grant | Also asked: who entered it. An address that came with an import, of a file or of what the component's own `convert` returned, is no grant until somebody enters the params with ▸ Edit, or `net` lists it. The framework keeps the mark `imported` in the stored connection | Else a component could write the address itself |
| The install, import and restore show the network list | An install names the marked params and their defaults. A restore, and an import of a link, list the addresses that the params of the link hold (`EmbeddedHost::typed_addresses`, by the function that the running link uses). When the component is not loaded in this broker, nobody knows which params are addresses: then each connection that differs is asked for by its name | A restore that changes only the `host` of a connection opens a new address |
| The install result lists the marked fields | Yes, with the defaults of the address and of its port. An update asks when the new version marks others or has other defaults. A rollback asks in the same way for the kept version (`rollback {accept}`). The rollback of the health check has nobody to ask: it goes on when the data of every link comes back from its restore point, else the links stay on the new version | A text that was entered under one version may be an address for the other |
| `describe` is a pure call | Also: until the first other call the clocks stand at 0 and random bytes are 0 | The marks that a person was told of at the install are then those of the link that runs, without a record of them that has to be kept and compared |
| An address equal to its default grants nothing | The same, and the stored tree leaves it out, as every text of a connection that is a default, the names of a choice too. The next version fills in its own | "Equal to the default" is true for one version only. So a text that nobody changed follows the default of a new version of the component; in a native link only an address does |
| A connection or a device | Marks only on a connection. `describe` with one on a device is refused | A socket belongs to a connection. A bus with one address for each device needs more |
| `prefer: wasm` for 64-bit hosts only | `prefer` is one word for all hosts and says which package a link gets when nobody names one. SNMP says `process` | No protocol prefers the component yet |
| `wasm_lacks`, the kinds that only the process form has | Not built (step 4 did) | SNMP lacks none |
| `wyr link pack` and default features | `[package.metadata.wyrm-link.wasm]` with `name` and `default-features = false` in the crate's `Cargo.toml` | The open point of step 2 |
| The two forms behave alike | One difference: ICMP "port unreachable" is not told to a component. A dead agent is a silent one there | The host cannot say to whom the error belongs without telling of addresses outside the grant |

**The other package.** `use_package {package, accept?}` stops the link, puts it on the other form and
starts it. Its id, tree, sealed passwords and grants stay. It asks for what the package wants and the
link has not got, unless `accept` is set, with the asks of an update: also the params that hold an
address, the serial ports and what a package of the project reaches on the host. On the way back to the process the params of the component go
(`net`, `memory_mb`, `call_ms`), and it always asks: a process has no `net` list and may send to any
address, also to one that came with an import. (Corrected 2026-12-30: that is so for a driver. The
process of a portable app reads these params, as its manifest says with `capabilities`: they stay, and
the ask says that its own code keeps to the `net` list and the broker does not limit it.) It holds the claims of the link and of both packages
before it reads what the link is, so no edit, start, update or removal runs beside it. From the stop
to the start it is one task, which goes on when the time of the action ends. The package and the params
change in one record of the registry. When the move is refused after the stop, the link starts again
on what it was on, and the same action can be repeated. Only two packages that `links/official.json` names for one link are forms
of one driver. A link of `wyrmd.json5` whose driver is `pkg:<name>` is refused, because the file wins at
the next start.

**Bounds.** 4 sockets for a connection, 4 groups for a socket, a datagram of 65 507 bytes, 4 names being
resolved at once for a connection, 64 handles in one wait. The engine refuses the arguments of one import above 4 MiB and 64 KiB
before it copies them (as in step 2); these smaller bounds are checked on the copy, before it is used. A wait
ends with the call, so no call of the guest outlives its operation. `describe`, `check` and `convert` have no
sockets. Each opening of a connection has a new table of sockets, so what was granted before an edit is
closed. A datagram from an address without a grant is dropped, and `attr.udp_dropped` on the root of the
link counts it.

**Waiting.** The thread of a connection waits with `poll(2)` on its sockets and on one more descriptor,
which a cut writes to. No thread stands between the network and the component.

**What breaks.** Nothing that is installed. A connection of a driver component may have no param named
`imported` or `kind`. `prefer` and `wasm_min_broker` are in the list that
is compiled into a broker; the published index has the field `min_broker` as before, now with the value of the form.

### What was measured in step 3

`links/snmp/examples/snmp_forms.rs` runs SNMP in its three forms against the simulator, which has a process
of its own that is not counted: compiled in ("embedded"), as a process of its own with mTLS to the host
("process"; its figures are the sum of both processes), and as a component. The process is the bench program itself, so its program pages are not
those of a package; its anonymous memory is the fair figure. Medians of three runs, five for the memory.
A case is links × connections × devices × points; every point is polled once a second,
at most 20 in a request. A poll that is missed shows in the requests that the agent got (`requests_s`). They were
the same in the three forms, but for one row of the ARMv7 binary below. `missed_s` of the bench is coarser: it leaves
out one poll of each device, for the edges of the window, so with 10 s it reads 0 up to a tenth of the polls.

CPU, ms per second. The Mac is an M4 Max in use, the container is linux/arm64 with the static board binary
on the same Mac:

| Case | Mac: embedded / process / component | of the process | Container: embedded / process / component | of the process |
|---|---|---|---|---|
| 1×1×5×100, 500 values/s | 4.7 / 8.3 / 9.4 | 1.13 | 5.5 / 8.7 / 9.2 | 1.06 |
| 1×1×10×100, 1 000 values/s | 8.1 / 13.7 / 10.0 | 0.73 | 9.3 / 14.5 / 14.6 | 1.01 |
| 1×1×20×100, 2 000 values/s | 13.6 / 22.0 / 16.6 | 0.75 | 15.7 / 22.7 / 20.7 | 0.91 |
| 1×20×1×100, 20 agents | 34.3 / 36.8 / 49.7 | 1.35 | 43.5 / 28.5 / 39.1 | 1.37 |
| 1×1×100×1, 100 polls/s of one value | 4.8 / 11.5 / 11.6 | 1.01 | 6.4 / 18.4 / 17.5 | 0.95 |
| SNMPv3, 1×1×20×100 | 14.5 / 23.9 / 21.2 | 0.89 | 17.4 / 25.1 / 25.0 | 1.00 |

In these rows nobody subscribes to the values. With a subscriber on all of them (`cpu-watched/`, container): 500 values/s
5.7 / 9.5 / 10.9 (1.15), 2 000 values/s 17.9 / 25.6 / 24.4 (0.95), 100 polls/s of one value 7.0 / 20.7 / 16.4 (0.79).
The time of one poll (a part of figure 5) was not measured: the link does not show it from outside.

Under qemu-user the ARMv7 binary runs without its component form: the emulator does not have the socket
option `IP_MULTICAST_ALL`, which the host sets on every socket of a component. A Linux kernel has it, and on the
board all three forms ran.

An earlier run in the container on the busier machine gave 1.24, 1.07, 1.04, 1.18, 0.91 and 0.96. Single
rows are uncertain by a quarter. Many connections with little to do each are the dearest shape of the component: each one has a
thread and an instance.

`~set` with its read-back beside 1 000 values a second, and the start:

| Figure | Mac: embedded / process / component | Container: embedded / process / component |
|---|---|---|
| `~set` p50, ms | 0.95 / 1.39 / 1.30 | 1.07 / 1.57 / 1.63 |
| `~set` p99, ms | 4.0 / 3.4 / 4.1 | 21.0 / 21.8 / 30.1 |
| First value after the start, ms | 15 / 29 / 408 | 30 / 148 / 2 219 |
| The same with SNMPv3, ms | 28 / 38 / 424 | 49 / 150 / 2 383 |
| First value, tree of 10 000 points, ms | 391 / 415 / 889 | 2 046 / 2 099 / 4 482 |
| Peak resident memory of the first start, MiB | 14 / 29 / 54 | 12 / 23 / 36 |

The start in the container was measured on a busier machine than the CPU, so only its ratios say
something. Nearly all of the start of the component is its compile.

Memory at rest, `smaps_rollup`, in the container, MiB, 50 points for each connection:

| Links × connections | Embedded: private / anonymous | Process | Component |
|---|---|---|---|
| no link | 7.0 / 1.3 | 7.0 / 1.3 | 7.0 / 1.3 |
| 1 × 1 | 10.2 / 2.6 | 8.5 / 4.9 | 19.8 / 6.3 |
| 1 × 4 | 13.0 / 5.4 | 11.5 / 7.9 | 23.3 / 9.8 |
| 1 × 10 | 18.3 / 10.7 | 17.0 / 13.6 | 30.0 / 16.6 |
| 2 × 1, two components | 11.1 / 3.5 | 10.5 / 8.1 | 23.5 / 10.0 |
| 4 × 1, four components | 12.7 / 5.1 | 16.8 / 14.6 | 29.7 / 16.2 |

| Gate, decided on 2026-12-29 | Reading here (the board is below) |
|---|---|
| CPU at most 1.5 times the process form | Holds here: 0.73 to 1.37, and 0.79 to 1.15 with a subscriber. The case of 20 agents (1.35 and 1.37) is within the noise of the gate |
| At most 2 MiB for a link with a component of its own (withdrawn on 2026-12-30) | **Not met.** A further link with its own component costs 3.1 to 3.7 MiB, all of it anonymous. As a process it costs 3.2 (anonymous), compiled in 0.8 |
| First value at most 5 s later than the process form | Holds here (0.4 and 2.1 s). A slower core compiles longer |
| No poll missed | Holds |

So for SNMP the component takes no less memory than a process. `mockdev` cost 1.9 MiB for the same
step: SNMP has more code, and each further connection costs it 1.1 MiB here (compiled in 0.9, as a process 1.0).
The first component of a broker costs about 9 MiB more, once. Not measured: a second link of the
same package, which shares the compiled code.

**The same on a board.** Build as in step 2, with `-p wyrm-link-snmp --example snmp_forms`, and the component
with `cargo build --release -p wyrm-link-snmp --lib --no-default-features --features wasm --target
wasm32-unknown-unknown`. Stop the broker and run `./snmp_forms --component wyrm_link_snmp.wasm`.
`--only <word>` takes a part of the cases (`cpu/`, `memory/`, `set/`, `start/`), `--runs` and `--secs` their number and length.

**Raspberry Pi 4B, 64-bit** (Cortex-A72, broker stopped, the whole default run, medians of three, binaries of commit
f6d90054; what changed after it is in `describe` and in the actions of the broker, not in a poll):

| CPU, ms per second | Embedded | Process | Component | Component / process |
|---|---|---|---|---|
| 1×1×5×100, 500 values/s | 14.7 | 29.7 | 22.9 | 0.77 |
| 1×1×10×100, 1 000 values/s | 26.7 | 53.5 | 41.1 | 0.77 |
| 1×1×20×100, 2 000 values/s | 51.1 | 104.5 | 77.6 | 0.74 |
| 1×20×1×100, 20 agents | 55.3 | 89.1 | 77.8 | 0.87 |
| 1×1×100×1, 100 polls/s of one value | 15.5 | 40.8 | 37.9 | 0.93 |
| SNMPv3, 1×1×20×100 | 60.9 | 121.1 | 92.6 | 0.76 |

With a subscriber on all values: 0.78 (500 values/s), 0.82 (2 000 values/s) and 0.99 (100 polls/s of one value).

| Figure | Embedded | Process | Component |
|---|---|---|---|
| `~set` p50, ms | 2.8 | 4.0 | 3.8 |
| `~set` p99, ms | 32.8 | 24.0 | 27.7 |
| First value after the start, ms | 28 | 52 | 3 880 |
| The same with SNMPv3, ms | 59 | 82 | 3 928 |
| First value, tree of 10 000 points, ms | 4 553 | 4 791 | 9 218 |
| Peak resident memory of that start, MiB | 150 | 185 | 183 |

| Memory at rest, links × connections, MiB | Embedded: private / anonymous | Process | Component |
|---|---|---|---|
| no link | 6.6 / 1.1 | 6.6 / 1.1 | 6.6 / 1.1 |
| 1 × 1 | 9.5 / 2.3 | 6.4 / 4.5 | 18.2 / 6.1 |
| 1 × 4 | 12.2 / 5.1 | 9.3 / 7.4 | 21.7 / 9.5 |
| 1 × 10 | 17.1 / 9.9 | 14.5 / 12.6 | 28.3 / 16.2 |
| 2 × 1, two components | 10.4 / 3.2 | 7.7 / 7.5 | 21.9 / 9.8 |
| 4 × 1, four components | 12.1 / 4.9 | 13.6 / 13.4 | 28.1 / 15.9 |

**Raspberry Pi 4B, the ARMv7 binary** (the same core in 32-bit mode, where the component runs in the interpreter):

| Figure | Embedded | Process | Component | Component / process |
|---|---|---|---|---|
| CPU, 500 values/s, ms per second | 20.1 | 37.3 | 152.8 | 4.1 |
| CPU, 1 000 values/s | 37.5 | 68.5 | 295.2 | 4.3 |
| CPU, 2 000 values/s | 71.7 | 135.5 | 577.0 | 4.3 |
| CPU, 20 agents | 77.2 | 108.1 | 588.9 | 5.4 |
| CPU, 100 polls/s of one value | 18.6 | 46.0 | 135.0 | 2.9 |
| CPU, SNMPv3, 2 000 values/s | 82.1 | 150.0 | 991.8 | 6.6 |
| `~set` p50, ms | 3.9 | 4.8 | 10.5 | 2.2 |
| `~set` p99, ms | 51.0 | 20.3 | 290.4 | 14.3 |
| First value after the start, ms | 32 | 61 | 4 630 | |
| The same with SNMPv3, ms | 147 | 176 | 6 969 | |
| First value, tree of 10 000 points, ms | 5 071 | 5 293 | 31 655 | |
| Anonymous memory, 1 × 1 and 4 × 1, MiB | 1.1, 2.5 | 2.1, 6.7 | 4.4, 12.5 | |

In the row with SNMPv3 the thread of the connection was full, and the component fell behind: the agent got 91.5
requests a second, and 102 from the other forms.

| Gate, decided on 2026-12-29 | Reading on the Pi 4B, 64-bit |
|---|---|
| CPU at most 1.5 times the process form | **Holds**: 0.74 to 0.99. The component costs less than the process in each case |
| At most 2 MiB for a link with a component of its own (withdrawn on 2026-12-30) | **Not met**: 3.3 to 3.7 MiB for a further link, private and anonymous alike. As a process it costs 3.0 (anonymous), compiled in 0.9 |
| First value at most 5 s later than the process form | **Holds**: 3.8 s. With 10 000 points it is 4.4 s, near the bound |
| No poll missed | **Holds**: the same requests in the three forms |

The ARMv7 figures confirm the decision that ARMv7 boards keep the process package.

## Step 4 as built

`links/mbus` in both forms from one source, on a serial line: the process package `mbus` and the component
package `mbus-wasm`. The process form is still the one that a link gets. The worlds, the interfaces and the trait `Driver` did not
change: `wyrm:driver@0.1.0` had `wyrm:io/serial` from the start, and until now the host refused it.

- `crates/wyrm-link-portable/src/io/direct.rs`: `DirectPort`, a serial port that is read and written on the thread
  of the connection, with the cut of the call as one more descriptor to wait for. An app's port keeps its reading task.
- `links/wasm/src/driver/net.rs`: the grant. A connection has one port, whose path a person entered.
- `crates/wyrm-link-io`: `SerialPort` in both forms (feature `serial`). It is tokio's `AsyncRead` and `AsyncWrite`,
  so the bus of the driver did not change.
- `#[param(reach = "serial")]` on a param of a connection, and `export_driver!(MbusDriver, serial)`.
- `wyrm_link_api::serial::device_of`: the one rule for a device path, before and after symbolic links. The host asks it for
  a component, the portable runtime for an app and `wyrm-link-io` for a native driver.
- `[package.metadata.wyrm-link.wasm]` takes `capabilities`, because the process of a driver has none, and a
  `description`, because the forms do not do the same.
- `links/official.json`: `mbus` has the form `wasm` (`mbus-wasm`), `prefer: process` and `wasm_lacks:
  ["tcp_connection"]`.

**Where it differs from the design above, and why:**

| Design | Built | Why |
|---|---|---|
| The RS-485 code of M-Bus moves to the host | The turn of RTS and its two delays are the host's for a component. The echo stays with the driver, in both forms. The native form keeps its own code for RTS | The driver tells an adapter without an echo from a second sender on the line, and says so. The host drops a whole echo and keeps a part, without a word. A native driver has no host |
| The end of a frame by silence is the host's (`gap-us`) | M-Bus does not use it: it reads what came and looks at the length that the frame has | The ADR asks a driver that can compute the length to do so. It costs a wake of the guest for each piece that the adapter delivers |
| Tests over TCP with a loopback entry | TCP in the native form only | A component gets `wyrm:io/tcp` with step 5 |
| `wasm_lacks` is shown by Studio before an install | The index puts it into the description of the component, which Studio and the catalogue of the broker show already. There is no field of its own in the index | No change of Studio for one sentence |
| A connection of a kind that the component lacks is kept with a configuration error | Yes. The crate says it: the kind is in the component too, with its params, and refuses itself. `describe` needs no list of lacking kinds | The params of the stored tree are then checked and shown as in the native form |
| A grant is an entry of `serial` or an address that a person enters | The path in the connection is the grant. Equal to the default, or come with an import, it opens nothing until somebody enters it with ▸ Edit. An entry `<name>=<path>` of the link's `serial` with exactly that path stands for the edit | The rules of an address in step 3. A component could else write the path itself, in a default or in `convert` |
| A fixed tick of 10 ms ends a guest's time | The thread sleeps until the first deadline of a store and raises the epoch then (`wyrm-wasm-host/src/deadline.rs`), for every world | The tick alone cost 1.2 ms per second in a broker with one component, half of what an M-Bus line costs in all |

**What a person is asked.** The number of ports of the package at an install and when an update raises it, as for an app.
New: the install of a new link asks for the params of a connection that hold a port, an update and a rollback ask when
the version marks others, and a backup that brings the package asks for them. A link backup and a
broker restore list the ports in the connections of a driver component, or the names of the connections when nobody
here can tell what they hold. The last is asked for packages that want serial ports. `use_package` asks as an
update to the other package does: for the component its number of ports and the marked params, for the process
the serial ports of the host.

**Bounds.** One port for a connection, 64 KiB in one read or write, 64 KiB of input that waits. All I/O ends at the time that the guest
gave, at the end of the call, or with a cut. A component is not told why the system did not open a port in more
than a status; the log of the broker has the path and the reason.

**What breaks.**

- The native `mbus` (built in and as a process) opens a path only when it is the name of a serial device. A udev name of
  one's own (`/dev/meter`) and a pseudo-terminal are refused: enter the `/dev/serial/by-id/` name. `/dev/serial0` and
  `/dev/serial1` of a Raspberry Pi are taken, and a `by-id` or `by-path` name may have each character that udev leaves in
  it (`#+-.:=@_`). The rule is one for all links, so Modbus takes these names too.
- Nothing else that is installed. `mbus-wasm` needs a broker of this version (`wasm_min_broker`).

**Not tested:** a real adapter and the turn of RTS on a line (a pseudo-terminal has neither a baud rate nor modem
lines), a scan of one hour, and Windows.

### What was measured in step 4

`links/mbus/examples/mbus_forms.rs` runs M-Bus in its three forms, as `snmp_forms` does for SNMP. The simulator
has the serial lines, which are pseudo-terminals, in a process of its own that is not counted. A request and its answer
take the time that their characters need at the rate of the line, and the answer comes in the pieces that an adapter
hands over: every 16 ms, or each character by itself. A case is links × lines × meters × values of
a meter, then the period of the polls, the rate, and the time of a piece. A meter answers with one telegram. Medians of three runs of the
binaries of commit 30ae76aa. The Mac is an M4 Max in use, the container is linux/arm64 with the static board binary
on the same Mac.

CPU, ms per second:

| Case | Mac: embedded / process / component | of the process | Container: embedded / process / component | of the process |
|---|---|---|---|---|
| 1×1×4×20, 10 s, 2 400 baud, 16 ms | 1.53 / 2.35 / 3.53 | 1.50 | 1.64 / 2.30 / 2.46 | 1.07 |
| the same, each character by itself | 3.72 / 4.74 / 9.58 | 2.02 | 4.58 / 5.26 / 6.74 | 1.28 |
| 1×1×8×38, 10 s, 2 400 baud, 16 ms | 3.10 / 4.20 / 7.06 | 1.68 | 3.30 / 4.18 / 4.87 | 1.17 |
| 1×4×8×38, 10 s, 2 400 baud, 16 ms | 9.95 / 12.42 / 23.42 | 1.89 | 11.71 / 14.73 / 18.88 | 1.28 |
| 1×1×8×38, 5 s, 9 600 baud, 16 ms | 2.86 / 4.88 / 5.54 | 1.13 | 2.81 / 4.76 / 4.25 | 0.89 |
| 1×1×8×38, 10 s, a subscriber on all values | 1.22 / 3.91 / 6.38 | 1.63 | 3.35 / 4.55 / 4.99 | 1.10 |

The time of the guest goes into wakes: each piece that the adapter delivers is one. An adapter that hands over each
character by itself is the dearest line there is, and it costs 2.7 times one with 16 ms.
The Mac figures are for macOS only, and loads this light are not steady there: the driver compiled in cost 3.1 ms per second
with no subscriber and 1.2 with one, which is more work. Why the component costs more there was not looked into.

With the fixed tick that ended a guest's time before, the smallest case was above the gate in the container, at 1.6 (an earlier
form of the bench). All telegrams of
all cases came (`missed_s` 0; the bench leaves out one poll of each meter, for the edges of the window).

| Figure | Mac: embedded / process / component | Container: embedded / process / component |
|---|---|---|
| `read_register_book` at 2 400 baud, p50, ms | 1 202 / 1 203 / 1 201 | 1 207 / 1 205 / 1 200 |
| The same at 38 400 baud, p50 | 84 / 84 / 82 | 86 / 88 / 82 |
| The same at 38 400 baud, p99 | 86 / 88 / 85 | 89 / 95 / 88 |
| First value after the start, one meter, ms | 1 254 / 1 255 / 1 613 | 1 269 / 1 280 / 1 670 |
| The same, the compiled code kept from an earlier start | 1 258 | 1 288 |
| First value of every meter, eight meters, ms | 9 895 / 9 903 / 10 206 | 9 966 / 9 958 / 10 376 |
| The same, the code kept | 9 919 | 9 981 |
| CPU of the start with one meter, ms | 33 / 50 / 401, code kept 52 | 39 / 62 / 467, code kept 50 |
| Peak resident memory of that start, MiB | 14 / 28 / 44, code kept 20 | 11 / 22 / 33, code kept 17 |

An action of M-Bus is the time of the line: there is no value to write, so there is no `~set`.

Memory at rest, in the container, MiB, four meters with 20 values each on a line:

| Links × lines | Embedded: private / anonymous | Process | Component |
|---|---|---|---|
| no link | 7.4 / 1.3 | 7.4 / 1.3 | 7.4 / 1.3 |
| 1 × 1 | 10.5 / 2.9 | 9.3 / 5.4 | 20.2 / 6.6 |
| 1 × 4 | 14.2 / 6.7 | 13.3 / 9.3 | 24.6 / 11.0 |
| 2 × 1, two components | 11.8 / 4.2 | 11.7 / 8.9 | 24.2 / 10.7 |
| 4 × 1, four components | 14.1 / 6.5 | 19.0 / 16.3 | 30.9 / 17.4 |

| Gate, decided on 2026-12-29 | Reading here (the board is below) |
|---|---|
| CPU at most 1.5 times the process form | Holds in the container: 0.89 to 1.28. **On the Mac it does not**: 1.13 to 2.02, above 1.5 in four of six cases. The gate is for the board |
| First value at most 5 s later than the process form | Holds here: 0.4 s on the Mac, 0.4 s in the container. A slower core compiles longer |
| No poll missed | Holds |

A further link with its own component costs 3.4 to 4.1 MiB, as a process 3.5 to 3.7 (anonymous). There is no gate for memory since
2026-12-30.

The ARMv7 binary does not run in the container: qemu-user does not have the ioctl `TCGETS2`, so no form opens a serial
port there. It ran on the board.

**On a Raspberry Pi 4B**, with the same binaries of commit 30ae76aa. These are **single runs** (`--runs 1`), not medians: small
differences say little. CPU, ms per second:

| Case | 64-bit: embedded / process / component | of the process | ARMv7 binary: embedded / process / component | of the process |
|---|---|---|---|---|
| 1×1×4×20, 10 s, 2 400 baud, 16 ms | 2.94 / 4.71 / 5.84 | 1.24 | 3.54 / 5.72 / 21.42 | 3.74 |
| the same, each character by itself | 8.00 / 9.80 / 17.65 | **1.80** | 10.04 / 12.30 / 65.72 | 5.34 |
| 1×1×8×38, 10 s, 2 400 baud, 16 ms | 6.16 / 10.02 / 11.46 | 1.14 | 7.86 / 12.44 / 40.59 | 3.26 |
| 1×4×8×38, 10 s, 2 400 baud, 16 ms | 21.83 / 28.19 / 43.85 | **1.56** | 26.47 / 34.49 / 152.68 | 4.43 |
| 1×1×8×38, 5 s, 9 600 baud, 16 ms | 6.38 / 12.79 / 10.30 | 0.80 | 7.83 / 16.08 / 34.72 | 2.16 |
| 1×1×8×38, 10 s, a subscriber on all values | 6.90 / 10.06 / 12.70 | 1.26 | not run | |

| Figure, 64-bit | Embedded / process / component |
|---|---|
| `read_register_book` at 2 400 baud, p50, ms | 1 203 / 1 205 / 1 204 |
| The same at 38 400 baud, p50 and p99 | 85 / 87 / 86 and 87 / 88 / 88 |
| First value after the start, one meter, ms | 1 246 / 1 267 / 4 881, code kept 1 283 |
| First value of every meter, eight meters, ms | 9 909 / 9 991 / 13 601, code kept 9 952 and 10 012 |
| CPU of the start with one meter, ms | 79 / 128 / 3 698, code kept 124 |
| Peak resident memory of that start, MiB | 13.6 / 26.3 / 35.5, code kept 19.5 |
| Private memory at rest, one link, MiB | 10.5 / 6.4 / 19.9 |
| The same, four links, for the component four components | 14.0 / 15.3 / 30.7 |

| Gate | Reading on the board, 64-bit, single runs |
|---|---|
| CPU at most 1.5 times the process form | **Holds in four of six cases, and is passed in two**: 1.80 when the adapter hands over each character by itself, 1.56 with four lines |
| First value at most 5 s later than the process form | Holds: 3.6 s, and 0.02 s with the code kept |
| No poll missed | Holds, also for the ARMv7 binary |

In absolute terms the case with the highest ratio costs 17.6 ms of CPU per second, 7.8 ms more than the process form, which is
under 1 % of one core. The four lines cost 43.9 ms, 15.7 ms more, which is 1.6 % of one core.

**Open, for the owner:** whether the CPU gate is a ratio alone or gets an absolute floor under which the ratio does not count.
Until that is decided a new M-Bus link gets the process form (`prefer: process`), as built. ARMv7 boards keep process packages,
as decided before; the figures above agree with that.

**The same on a board.** Build as in step 2, with `-p wyrm-link-mbus --example mbus_forms`, and the component with
`cargo build --release -p wyrm-link-mbus --lib --no-default-features --features wasm --target
wasm32-unknown-unknown`. Stop the broker and run `./mbus_forms --component wyrm_link_mbus.wasm`. It needs no
adapter. The whole run takes about an hour and a half; `--runs 1` takes a third of it, and `--only <word>` a part of the
cases (`cpu/`, `cpu-watched/`, `action/`, `start/`, `memory/`).

## Step 5 as built

### TCP for driver components

`wyrm:driver@0.1.0` had `wyrm:io/tcp` from the start, and until now the host refused it. The world, its
interfaces and the trait `Driver` did not change. No link has the new form by this part alone.

- `crates/wyrm-link-portable/src/io/stream.rs`: which addresses may be dialled (`IoTable::tcp_addresses`), and
  `DirectStream`, a socket that never blocks, on the thread of the connection.
- `links/wasm/src/driver/net.rs`: the grants. `#[param(reach = "tcp", port = "port")]` marks an address, or
  `default_port = 502` for `host[:port]`, as for `udp`.
- `crates/wyrm-link-io`: `TcpStream` in both forms (feature `net`): tokio's own natively, the same `AsyncRead` and
  `AsyncWrite` in a component.
- `export_driver!(MyDriver, tcp)`. The macro takes a list now (`tcp, serial`), and the component imports what it names.

**What a component may dial.** The rules of section 5, as step 3 built them for datagrams:

| Case | Rule |
|---|---|
| An address | It stands in a TCP entry of `net`, or a person typed it for this port and it is of no special class. A default and an address of an import are no grant |
| A name | It is looked up only when a `net` entry or a typed address names it with this port. The host resolves it once, checks each answer, and dials the checked addresses and no other. An answer for a `net` entry must be public, one for a typed name of no special class, or an address entry covers it |
| The transport | An address opens the one that its param says. `reach = "tcp"` lets no datagram out or in, and the other way round |
| An action | Its arguments grant nothing |

A name that a person entered may lead to a private address, and so also to an address of the broker's own host on the
local network, on the entered port. Loopback and link-local addresses need an entry of `net`, also by such a name.

**Bounds.** Connections count with the sockets and the serial port: four handles for a connection of the link. One
send or receive has at most 64 KiB, and the host keeps none of it: what nobody reads yet waits in the kernel. The lookup,
the connect and the send end at the time that the guest gave, at the end of the call, or at most 50 ms after a cut; a
receive waits with the cut itself. The host closes a connection when the guest does, when the connection of the link
closes or is opened again, when `open` failed, and after a trap.

**The close.** A component has 250 ms (`wyrm_wasm_host::CLOSE`) to close its connection, on TCP, UDP and serial lines.
It may send in this time, on what is open; it opens nothing more. Some devices keep a place for a connection until
they are told that it is over, and they have few places. Before this, every call of `wyrm:io` in `close` was refused.
After 250 ms the host ends what still runs, and the component cannot make that later. A component that is ended so
gets a new instance with the next open. Then the host closes what is left open, as before.

- A driver sends in the `Drop` of its transport, with one poll of the write. A task that it spawns there does not run:
  nothing drives the tasks of a closed connection.
- Nobody waits for the close: it runs on the thread of the connection. So a stop, an edit, `use_package`, an update, a
  remove and the shutdown of the broker take no longer than before. Only the next open of the same connection waits,
  250 ms at most.
- The grants are those that the connection was opened with. After an edit that takes an address away, the old
  connection says its last word to the old address in these 250 ms, and then the new one opens.
- When the process of the broker ends sooner than that, the last message may be lost. The device then frees the place at
  its own time, as after a loss of power.

**Where it differs from tokio natively, and why:**

| In a component | Why |
|---|---|
| A connect, and a write that the peer does not take, hold the instance. A `timeout` around a connect holds; a write ends after 5 s at most | The interface answers when the work is done. A connection has one instance, so nobody else waits. A request of a field protocol fits the buffer of the socket |
| After a failed write the connection sends no more | The interface does not say how much went out |
| `shutdown` closes both ways | There is no half-close in the interface. The links of this step close after it |
| `TCP_NODELAY` is always on | The host sets it: requests are short, and each waits for its answer |

**Known limits.**

- The addresses of a name share the time of a connect: each gets an equal part of what is left, so a silent one does not
  take all of it.
- Nothing bounds how often a component connects and closes, or how many datagrams it sends, inside one call. It
  reaches granted addresses only.
- There is no TCP keepalive. A driver finds a dead device by its own requests, which have their timeouts.
- A lookup that the system does not answer holds one of the four places for lookups until the system gives it up, also
  after the call was cut. It is the same for datagrams.

**What breaks.** Nothing that is installed. A component that imports `wyrm:io/tcp` needs a broker of this version.

### bacnet

A new link still gets the process form (`prefer: process`).

`links/bacnet` in both forms from one source: the process package `bacnet` and the component package
`bacnet-wasm`. No interface, world or trait changed, and no function of the link lacks in the component:
`wasm_lacks` is empty. The link never had BACnet MS/TP on a serial port, in any form.

- `crates/wyrm-link-io`: `bind_broadcast(at)` for wasm32, a UDP socket that may send broadcasts. `wyrm:io/udp` had the
  option from step 1; the drivers had no way to ask for it.
- `links/bacnet/src/lib.rs`: time and sockets of `wyrm-link-io`, marks on `broadcast` and `bbmd` of a connection,
  `export_driver!(BacnetDriver, udp)`.
- The package asks for `udp:bind:47808` and `udp:broadcast:47808`. An install and `use_package` name both. When they
  are done, their answer says that devices stay unreachable until the network is added: for each component that asks for a
  local port or broadcasts while the list names no address (`packages::peers_note`).
- `links/official.json`: `bacnet` has the form `wasm` (`bacnet-wasm`) and `prefer: process`.

**Decided while building:**

| Question | Decision | Why |
|---|---|---|
| The address of a device. Section 5 says that one typed into a device is a grant too | It is none. The person adds `udp:<network>:47808` to the link's `net`, and a device with an address says in `error` which entry lacks. One without an address says that it did not answer Who-Is, because the host drops the answer: `udp_dropped` of the link shows it | Marks are for params of a connection only, since step 3. Devices found by Who-Is need the entry of the network in any case (rule 6), so a link has one rule and not two |
| A link without a `udp:broadcast` entry | In the component the port opens and sends to single addresses. In the process form a refusal stays the error `enable broadcast` | A BBMD and devices with an address need no broadcast. Who-Is to `255.255.255.255` then fails with the text of the host |
| The first invoke id to a device | A random one, in both forms | The table of ids is empty in each new instance, so after an edit or a trap. A process has the same gap when it restarts |
| The end of a wait on a busy segment | The driver reads the clock before each receive, in both forms | `timeout_at` takes a datagram that is there also after its deadline. The driver drops what it does not wait for (an I-Am during a request, a late reply, another sender) and receives again. With broadcasts that never stop, a request of the component never ended |

**What breaks:** nothing that is installed. `bacnet-wasm` needs a broker of this version (`wasm_min_broker`).

**Tests.** `links/bacnet/tests/sim.rs` runs its 23 scenarios in both forms. New are: a flood of broadcasts does not hold a request; a component keeps to its
`net` list, and Who-Is to a broadcast address in both forms (Linux only: the loopback of macOS has none). A test of `wyr` pins what the shipped package asks for. The e2e
`a_bacnet_link_goes_from_process_to_component_and_back` moves a link with `use_package` and back. **Not
tested:** a real device, and a real subnet with broadcast I-Ams.

**What was measured.** `links/bacnet/examples/bacnet_forms.rs`, as `snmp_forms` for SNMP: links × connections ×
devices × points, polled each second. A poll reads the value and the status flags of each point. The simulator is a
process of its own that is not counted. Mac (M4 Max), medians of three runs, binaries of commit 9cc85a8b. Other builds
ran on the machine at the same time (load 7 to 24), so small differences say nothing.

| CPU, ms per second | Embedded | Process | Component | Component / process |
|---|---|---|---|---|
| 1×1×5×100, 500 values/s | 1.9 | 3.4 | 3.1 | 0.91 |
| 1×1×10×100, 1 000 values/s | 3.2 | 5.2 | 4.4 | 0.84 |
| 1×1×20×100, 2 000 values/s | 6.0 | 10.2 | 8.4 | 0.82 |
| 1×20×1×100, 20 connections | 14.5 | 19.2 | 24.5 | 1.28 |
| 1×1×100×1, 100 polls/s of one value | 4.1 | 11.3 | 7.4 | 0.66 |
| 1×1×5×100, a subscriber on all values | 4.4 | 4.3 | 5.2 | 1.21 |
| 1×1×20×100, the same | 7.7 | 11.4 | 11.1 | 0.97 |
| 1×1×100×1, the same | 3.5 | 11.2 | 7.5 | 0.67 |

| Figure | Embedded | Process | Component |
|---|---|---|---|
| `~set` with its read-back beside 1 000 values/s, p50, ms | 0.43 | 0.59 | 0.74 |
| The same, p99, range of eight runs, ms | 0.5 to 35 | 0.9 to 41 | 0.8 to 33 |
| First value after the start, 50 points, ms | 13 | 17 | 427, code kept 13 |
| First value of every device, 10 000 points, ms | 504 | 454 | 963, code kept 570 |
| CPU of the start with 50 points, ms | 8 | 16 | 416, code kept 11 |
| Peak resident memory of that start, MiB | 15 | 29 | 52, code kept 21 |
| Memory at rest, no link, MiB | 3.5 | 3.5 | 3.5 |
| 1 × 1 link × connection, 50 points each | 5.8 | 11.1 | 15.9 |
| 1 × 4 | 9.6 | 15.1 | 38.5 |
| 1 × 10 | 17.0 | 23.1 | 46.5 |
| 2 × 1, two components | 7.0 | 17.8 | 45.2 |
| 4 × 1, four components | 9.4 | 31.0 | 51.6 |

The p99 of `~set` is the load of the machine: each form had runs under 1 ms and over 30 ms.
Memory is the "physical footprint" of macOS, which jumps for the component (15.9 to 45.2 MiB for a second link, then 3.2
for each further one). Only the board says what a further link costs.

| Gate, decided on 2026-12-29 | Reading on the Mac |
|---|---|
| CPU at most 1.5 times the process form | Holds: 0.66 to 1.28 |
| First value at most 5 s later than the process form | Holds: 0.4 s, 0.5 s with 10 000 points |
| No poll missed | Holds: `missed_s` is 0.0 in all 72 CPU runs. It leaves out one poll of each device, for the edges of the window. The simulator counted at least 99.1 % of the properties due in each median (3 965 of 4 000 a second, the process form with 20 connections); of the component 99.4 % |

**Raspberry Pi 4B, 64-bit** (Cortex-A72, broker stopped, the whole default run, medians of three, measured on 2026-12-31, binaries of commit 0fa333c6):

| CPU, ms per second | Embedded | Process | Component | Component / process |
|---|---|---|---|---|
| 1×1×5×100, 1 000 properties/s | 15.7 | 31.9 | 22.0 | 0.69 |
| 1×1×10×100, 2 000 properties/s | 29.0 | 58.0 | 41.6 | 0.72 |
| 1×1×20×100, 4 000 properties/s | 55.2 | 112 | 81.7 | 0.73 |
| 1×20×1×100, 20 connections | 67.3 | 95.5 | 83.3 | 0.87 |
| 1×1×100×1, 200 properties/s | 16.7 | 41.8 | 39.4 | 0.94 |
| with subscribers, 1×1×5×100 | 19.5 | 34.7 | 25.6 | 0.74 |
| with subscribers, 1×1×20×100 | 70.7 | 122 | 96.5 | 0.79 |
| with subscribers, 1×1×100×1 | 18.5 | 42.9 | 42.5 | 0.99 |

| Gate on the board | Reading |
|---|---|
| CPU at most 1.5 times the process form | Holds: 0.69 to 0.99 |
| First value at most 5 s later | Holds: 3 680 ms against 58 ms, 3.6 s later; with the code kept 83 ms. With 10 000 points 10.3 s against 6.1 s, 4.2 s later |
| No poll missed | Holds: `missed_s` is 0.0 in all 72 CPU runs |

`~set`, p50: 2.95 ms embedded, 4.06 ms process, 3.95 ms component. Private memory as the bench prints it, MiB (embedded / process /
component): one link 9.8 / 6.6 / 18.6, four links 13.4 / 15.2 / 29.9. The compiled-code cache is off in a default installation, so the first start of a component after a start of the broker compiles; within one run of the broker nothing compiles again.

**The same on a board.** Build as in step 2, with `-p wyrm-link-bacnet --example bacnet_forms`, and the component with
`cargo build --release -p wyrm-link-bacnet --lib --no-default-features --features wasm --target
wasm32-unknown-unknown`. Stop the broker and run `./bacnet_forms --component wyrm_link_bacnet.wasm`. It takes about
half an hour. `--only <word>` takes a part of the cases (`cpu/`, `cpu-watched/`, `set/`, `memory/`, `start/`).

### EtherNet/IP

`enip` is the first link over TCP with both forms: the process package `enip` and the component package `enip-wasm`,
from one source (`links/enip`). The driver, its tree, its actions and its statuses are the same code in both.

- `links/enip/Cargo.toml`: the features `native` (default, with `wyrm-link-sdk` and tokio's runtime) and `wasm`
  (`wyrm-link-guest`), as in `snmp` and `mbus`. The driver itself uses `wyrm-driver-api` and `wyrm-link-io` alone.
- `links/enip/src/lib.rs`: `export_driver!(EnipDriver, tcp)`. The component imports `wyrm:io/tcp` and neither
  datagrams nor a serial port (test `the_component_imports_tcp_alone`).
- `links/official.json`: `wasm: "enip-wasm"`, `prefer: "process"`, `wasm_min_broker: "0.5.0"`, and no `wasm_lacks`.
- `use_package` moves a link both ways and keeps its tree
  (`a_tcp_link_goes_from_process_to_component_and_back` in `crates/wyrmd/tests/e2e_packages.rs`).

**The grant.** One param of a connection is an address: `host`, marked `reach = "tcp", port = "port"`. The install
and `use_package` ask with "host (tcp to the port in port, default 44818)". A tag, a path of a route (`route`) and the
arguments of the actions name nothing that the host dials: a route goes inside the CIP messages to the device at
`host`. So the grant on `host` covers in fact everything that this module routes to: a route may have an address
of another network as a segment, the controller opens that connection itself, and the component builds its own CIP messages, so it can
send any route and not only the entered one. The host limits the connection to `host` and sees no further. A simulator on loopback needs an entry of `net`, so the suite of the simulator cannot see a lost mark; the unit test
`the_host_of_a_connection_is_its_grant` reads the mark from the schema, and
`the_component_dials_only_what_was_granted` gives the component another port than it dials and expects no connection.
No row of the pinned consent texts (`crates/wyrm-admin`) changed: the rows for a `tcp` mark came with the host side.

**Decided here.**

| Point | Decision |
|---|---|
| Which form a new link gets | The process form (`prefer: process`), as for M-Bus, until the owner reads the gates on the board |
| What the component lacks | Nothing that the process form has, so `wasm_lacks` is empty. Neither form finds devices (ListIdentity over UDP): the link never did |
| The end of a session | A controller has few places for connections, so both forms say Forward Close and UnRegisterSession when a connection stops. Natively a task sends them, with a bound of its own. In a component the `Drop` polls the write once, inside the 250 ms of the close; a request of this size fits the buffer of the socket. Neither form waits for the answer |
| The first connection serial number | Natively from the id of the process, as before. A component has no process id (the call panics on wasm32), so it takes bytes of `wyrm:io` random. The number only has to differ between the clients of one device |
| Integers | A value of a component crosses CBOR, so a non-negative integer arrives as an unsigned one. On the wire of the broker both forms send the same bytes; the tests compare numbers, not variants |
| A target that never stops sending | A request waits for its reply and drops packets that are not it. `timeout_at` reads no clock while a packet is ready at once, in both forms, so such a target held the loop: natively without end, in a component until the host cut the call, with a trap and a new session. Both loops check their deadline now after each dropped packet, and the request ends as with a silent target (`a_target_that_never_stops_sending_is_a_timeout`). This changes the process form too, for this case alone |
| The bench on ARMv7 | Not run: ARMv7 boards keep process packages, as decided in step 4 |

**Tests.** `links/enip/tests/sim.rs` runs each of its 20 scenarios in both forms against the simulator of the crate
(`both_forms!`), 40 tests, and four more: the manifest, the imports, the grant, and the variant of an integer in the
driver compiled in, which the helpers of the suite hide. Each new check was broken once to
see its test fail: without the mark on `host`, without `prefer` in the manifest, with the right port granted, without the check of the deadline (the flood test fails in both forms), and with
an empty last message in the component's `Drop` (`a_stopped_connection_closes_its_connections` of the component
fails, the native one holds).

#### What was measured for EtherNet/IP

`links/enip/examples/enip_forms.rs` runs the link in its three forms, as `snmp_forms` and `mbus_forms` do. The
simulator (the PLCs) is a process of its own and is not counted. A case is links × PLCs × tags of a PLC, then the
period of the polls. A poll reads the tags with Multiple Service Packets. Medians of three runs with windows of 20 s,
on a Mac (M4 Max, macOS, in use by four other builds), with the binaries of this change from before the check of the deadline
after a dropped packet. That check runs no instruction on a request whose first packet is its reply, so the figures stand.

CPU, ms per second:

| Case | Embedded / process / component | of the process |
|---|---|---|
| 1×1×50, 1 s | 0.34 / 0.80 / 0.44 | 0.54 |
| 1×1×200, 1 s | 0.69 / 1.80 / 0.93 | 0.51 |
| 1×5×50, 1 s | 2.21 / 3.00 / 2.76 | 0.92 |
| 1×5×200, 1 s | 7.17 / 9.05 / 8.33 | 0.92 |
| 1×1×200, 1 s, a subscriber on all values | 1.07 / 2.11 / 1.09 | 0.51 |
| 1×5×50, 1 s, a subscriber on all values | 2.65 / 3.21 / 3.49 | 1.09 |

Every poll of every case came (`missed_s` 0 in all 54 runs; the bench leaves out one poll of each PLC for the edges of
the window). The single runs of the component stay within 0.43 to 0.45, 0.91 to 1.00, 2.62 to 2.90, 8.32 to 8.97,
1.07 to 1.32 and 3.43 to 3.57; those of the process form spread more (1.47 to 2.70 at 200 tags).

| Figure | Embedded / process / component |
|---|---|
| A write of a tag (`~set`), p50, µs | 296 / 775 / 564 |
| The same, p99 | 1 082 / 24 847 / 21 664 |
| The action `read_tag`, p50, µs | 245 / 375 / 266 |
| The same, p99 | 8 294 / 889 / 411 |
| First value after the start, 50 tags, ms | 11.7 / 16.2 / 574 |
| The same, the compiled code kept from an earlier start | 20.7 |
| First value after the start, 200 tags, ms | 12.1 / 20.9 / 592 |
| The same, the code kept | 25.8 |
| CPU of the start with 50 tags, ms | 5.6 / 17.5 / 551, code kept 13.2 |
| Peak resident memory of that start, MiB | 14.5 / 29.1 / 55.1, code kept 22.0 |

The p99 of 300 calls is their third slowest, on a machine in use: it says little here.

Memory at rest, MiB, 50 tags of a PLC. macOS gives the physical footprint of a process only, not the private and the
anonymous part as Linux does; for the process form it is the broker and its link processes together:

| Links × PLCs | Embedded | Process | Component |
|---|---|---|---|
| no link | 3.5 | 3.5 | 3.5 |
| 1 × 1 | 5.3 | 10.5 | 34.6 |
| 1 × 5 | 8.6 | 14.6 | 42.1 |
| 2 × 1, two components | 6.2 | 16.8 | 45.0 |
| 4 × 1, four components | 7.9 | 29.6 | 54.0 |
| 4 × 1, one package for the four | 7.8 | 29.4 | 44.0 |

A further link costs 6.4 MiB as a process, 6.5 MiB as a component of its own package and 3.1 MiB as a component of
a package that another link runs already. The figures of the component are not steady on macOS (24.8 to 37.7 for one
link), so the board decides. There is no gate for memory since 2026-12-30.

| Gate, decided on 2026-12-29 | Reading on the Mac (the gate is for the board) |
|---|---|
| CPU at most 1.5 times the process form | Holds: 0.51 to 1.09 in the six cases |
| First value at most 5 s later than the process form | Holds: 0.56 s later with 50 tags and 0.57 s with 200; 0.005 s with the code kept. A slower core compiles longer |
| No poll missed | Holds |

One case ran in a linux/arm64 container on the same Mac with the static board binary, to see that it starts: first value
8.1 / 21.0 / 689 ms, with the code kept 34.4 ms.

**On a Raspberry Pi 4B, 64-bit** (Cortex-A72, broker stopped, the whole default run, medians of three, measured on 2026-12-31, binaries of commit 0ed64a64):

| CPU, ms per second | Embedded | Process | Component | Component / process |
|---|---|---|---|---|
| 1×1×50 | 2.99 | 7.39 | 3.75 | 0.51 |
| 1×1×200 | 5.62 | 12.9 | 6.92 | 0.53 |
| 1×5×50 | 10.8 | 18.1 | 14.6 | 0.81 |
| 1×5×200 | 25.5 | 49.6 | 32.7 | 0.66 |
| with subscribers, 1×1×200 | 6.79 | 14.0 | 7.93 | 0.57 |
| with subscribers, 1×5×50 | 13.4 | 20.2 | 16.6 | 0.82 |

| Gate on the board | Reading |
|---|---|
| CPU at most 1.5 times the process form | Holds: 0.51 to 0.82 |
| First value at most 5 s later | Holds by a little: 4 940 ms against 49 ms, 4.9 s later (200 points: 4 980 against 108); with the code kept 83 ms |
| No poll missed | Holds: `missed_s` is 0.0 in all 54 CPU runs |

`~set`, p50: 3.03 ms embedded, 4.09 ms process, 3.93 ms component; an action 2.68 / 3.67 / 3.22 ms. Private memory as the bench
prints it, MiB (embedded / process / component): one link 9.7 / 5.9 / 18.9, four links 12.1 / 13.2 / 29.6, four links of one
package 12.1 / 13.1 / 22.0. The compiled-code cache is off in a default installation, so the first start of a component after a start of the broker compiles; within one run of the broker nothing compiles again.

**The same on a board.** Build as in step 2, with `-p wyrm-link-enip --example enip_forms`, and the component with
`cargo build --release -p wyrm-link-enip --lib --no-default-features --features wasm --target
wasm32-unknown-unknown`. Stop the broker and run `./enip_forms --component wyrm_link_enip.wasm`. It needs no PLC.
The whole run takes about 22 minutes on the Mac; `--runs 1` takes a third of it, `--secs <n>` sets the window, and `--only <word>` runs a
part of the cases (`cpu/`, `cpu-watched/`, `set/`, `action/`, `memory/`, `start/`).

**What breaks.** Nothing that is installed: the process package and its link are as before. `enip-wasm` needs a
broker of 0.5.0 or later. A link moved to the component that reaches a PLC on a loopback or link-local address needs
an entry of `net` first. The way back to the process package asks for consent, as for every process package.

### `s7`

`links/s7` is one source in both forms: the process package `s7` and the component `s7-wasm`, with
`export_driver!(S7Driver, tcp)`. A new link gets the process (`prefer: process`), and `use_package` moves a link
between the two.

- `host` is marked `reach = "tcp", port = "port"`. The S7 driver opens nothing else.
- The component lacks nothing that the process has, so there is no `wasm_lacks`. It writes to the socket by the rules of
  the last table under "TCP for driver components".
- The simulator suite runs in both forms from one body, and no scenario differs. It uses loopback, which an entry of `net`
  opens; `the_entered_host_is_what_the_component_may_dial` runs without one.
- **A defect that was fixed: a PLC that never stops sending.** A request waits for its reply, drops late replies to
  earlier requests, and puts fragments together. `timeout_at` reads no clock while a read is ready, so late replies or
  empty fragments without end could hold that loop. In the component they did: it ran until the host cut the call, and the connection was
  opened again. Natively the same requests ended in time in the test, but only because tokio comes to its timer when a
  read finds nothing or uses up the budget of the task; nothing in the driver made sure of it. The loop checks its own deadline
  now after each frame, in both forms, and the request ends as with a silent PLC
  (`a_plc_that_never_stops_sending_is_a_timeout`; without the check the component fails it).

**What was measured.** `links/s7/examples/s7_forms.rs`, as `snmp_forms`: the simulator is a process that is not
counted. A case is links × connections × devices × points of a device, each polled every second. The points of a device merge into one
read, but in the case "apart", where no two stand in one item. Binaries of commit 08043438, from before the check of the deadline; medians of three
runs. The Mac is an M4 Max on which other builds ran at the same time.

CPU, ms per second:

| Case | Embedded / process / component | Component, of the process |
|---|---|---|
| 1×1×5×100 | 1.39 / 2.45 / 1.76 | 0.72 |
| 1×1×10×100 | 2.40 / 4.08 / 3.00 | 0.74 |
| 1×1×20×100 | 4.55 / 8.01 / 5.87 | 0.73 |
| 1×20×1×100, twenty PLCs | 17.27 / 18.96 / 25.50 | 1.34 |
| 1×1×100×1, a request for each value | 2.61 / 9.19 / 6.54 | 0.71 |
| 1×1×20×100, apart | 5.85 / 17.88 / 10.21 | 0.57 |
| 1×1×5×100, a subscriber on all values | 2.58 / 5.20 / 2.94 | 0.57 |
| 1×1×20×100, a subscriber on all values | 9.94 / 16.09 / 9.35 | 0.58 |
| 1×1×100×1, a subscriber on all values | 4.48 / 8.33 / 6.79 | 0.81 |

| Figure | Embedded / process / component | Code kept |
|---|---|---|
| `~set` with the answer of the PLC, p50, ms | 0.20 / 0.74 / 0.70 | |
| The same, p99 | 0.5 / 13.4 / 7.2 | |
| First value, 50 points, ms | 7.2 / 15.6 / 536 | 19.7 |
| First value of the last of 10 000 points, ms | 338 / 409 / 823 | 463 |
| CPU of the start with 50 points, ms | 3.8 / 14.3 / 399 | 10.1 |
| Peak resident memory of that start, MiB | 14.2 / 28.8 / 45.7 | 20.3 |

The row with 10 000 points has medians of seven runs. The first series of three gave 314 / 337 / 791, and 936 with the
code kept. That last one was held up by the other builds: it took no more CPU than in the second series. The p99 of `~set`
differs from run to run by more than four times (process 3.9 to 18.0) and says little.

Private memory at rest, MiB, one device with 50 points for a connection; the host without a link has 3.5:

| Links × connections | Embedded / process / component |
|---|---|
| 1 × 1 | 5.2 / 10.5 / 30.6 |
| 1 × 4 | 7.8 / 13.4 / 34.0 |
| 1 × 10 | 12.5 / 18.8 / 36.1 |
| 2 × 1, two components | 6.0 / 16.5 / 33.0 |
| 4 × 1, four components | 7.5 / 28.3 / 38.0 |

A further link with its own component costs about 2.5 MiB, as a process about 6.

| Gate, decided on 2026-12-29 | Reading on the Mac (the gate is for the board) |
|---|---|
| CPU at most 1.5 times the process form | Holds: 0.57 to 1.34. Twenty connections are the dearest case: each has an instance and a thread |
| First value at most 5 s later than the process form | Holds: 0.5 s, and 4 ms with the code kept |
| No poll missed | Holds. The bench leaves out one poll of each device, for the edges of the window |

**On a Raspberry Pi 4B, 64-bit** (Cortex-A72, broker stopped, the whole default run, medians of three, measured on 2026-12-31, binaries of commit 8a2c247d, before the deadline check of the receive loop):

| CPU, ms per second | Embedded | Process | Component | Component / process |
|---|---|---|---|---|
| 1×1×5×100 | 12.6 | 26.1 | 15.3 | 0.59 |
| 1×1×10×100 | 21.5 | 45.9 | 27.8 | 0.60 |
| 1×1×20×100 | 40.1 | 85.9 | 52.6 | 0.61 |
| 1×20×1×100, 20 PLCs | 44.5 | 75.4 | 62.1 | 0.82 |
| 1×1×100×1 | 15.6 | 38.1 | 35.8 | 0.94 |
| areas apart, 1×1×20×100 | 46.5 | 97.1 | 70.7 | 0.73 |
| with subscribers, 1×1×5×100 | 16.5 | 30.8 | 19.3 | 0.63 |
| with subscribers, 1×1×20×100 | 54.3 | 97.7 | 68.0 | 0.70 |
| with subscribers, 1×1×100×1 | 16.7 | 39.4 | 38.9 | 0.99 |

| Gate on the board | Reading |
|---|---|
| CPU at most 1.5 times the process form | Holds: 0.59 to 0.99 |
| First value at most 5 s later | Holds: 3 280 ms against 49 ms, 3.2 s later; with the code kept 68 ms. With 10 000 points 7.7 s against 4.1 s, 3.6 s later |
| No poll missed | Holds: `missed_s` is 0.0 in all 81 CPU runs |

`~set`, p50: 2.88 ms embedded, 3.93 ms process, 3.68 ms component. Private memory as the bench prints it, MiB (embedded / process /
component): one link 9.7 / 6.1 / 18.3, four links 11.8 / 12.9 / 27.0. The compiled-code cache is off in a default installation, so the first start of a component after a start of the broker compiles; within one run of the broker nothing compiles again.

**The same on a board.** Build as in step 2, with `-p wyrm-link-s7 --example s7_forms`, and the component with
`cargo build --release -p wyrm-link-s7 --lib --no-default-features --features wasm --target
wasm32-unknown-unknown`. Stop the broker and run `./s7_forms --component wyrm_link_s7.wasm`. The whole run took 27 minutes on the
Mac; `--runs 1` and `--only <word>` make it shorter (`cpu/`, `cpu-watched/`, `set/`, `start/`, `memory/`).

### Modbus

`links/modbus` in both forms from one source: the process package `modbus` and the component package
`modbus-wasm`, for the master kinds (Modbus TCP, RTU over TCP, RTU on a serial port). The process form is still the
one that a link gets (`prefer: process`); `use_package` moves a link to the other form and back. The world, the
interfaces and the trait `Driver` did not change.

- `links/modbus/Cargo.toml`: features `native` (default) and `wasm`, `export_driver!(ModbusDriver, tcp, serial)`,
  `[package.metadata.wyrm-link.wasm]` with one serial port.
- `host` of `ip_connection` has `reach = "tcp", port = "port"`, and `serial_port` of the serial kinds `reach =
  "serial"`. An install, an update and `use_package` name them.
- `links/modbus/src/mbap.rs`: Modbus TCP framing for the component. `tokio-modbus` has it only with tokio's sockets,
  which do not build for wasm32. RTU is `tokio-modbus`'s own in both forms, on the stream or the port of the host.
- `links/official.json`: the form `wasm` (`modbus-wasm`), `prefer: process`, `wasm_lacks: ["ip_slave",
  "serial_slave"]`, `wasm_min_broker: 0.5.0`.
- `links/wasm/src/driver/env.rs`: `Driver::RESCAN` is the text that a person reads on the root action `rescan`. The
  host checked it as the name of an action, so no driver with the constant could be described. It is cut to
  `wire::MAX_TEXT` now, as the name of a kind. The key of the action is the framework's and does not come from it.

**Decided here, and why:**

| Question | Decision | Why |
|---|---|---|
| Does the native form move to `wyrm_link_io` sockets and ports, as `mbus` did | No. Its `connect` is as it was: `tokio-modbus`'s TCP client and its own `tokio-serial` port. The component has a second `connect` | Modbus has DSA-parity behaviour that nothing may change: the reopen with `tcflush`, the lookup of a name, the options of a port. Only time (`timeout`, `sleep`, `Instant`) comes from `wyrm_link_io` in both forms, where natively it is tokio's |
| Who frames Modbus TCP in a component | The link (`mbap.rs`): one request, then its reply; a reply with another transaction id, unit or function is a protocol error and drops the connection, as natively. The reply PDU is decoded by `tokio-modbus` | A test sends each request through both clients and compares the bytes |
| The slaves (`ip_slave`, `serial_slave`) | Process form only. The kinds are in the component with their params and refuse themselves, with the name of the process package | Section 6: a component does not listen. A serial slave could open its port, but a link with half of the slave kinds explains worse than none |
| The silence of 3.5 characters before an RTU request | The host keeps it for a component (`quiet_us`). Natively nobody does, as before | A request follows its answer by a turn of the guest, which is longer than the silence on most lines; the host costs nothing to ask. The native form did not change |
| The guard of a serial port that is opened again after a timeout | The same time in both forms. Then the native form drops the input of the system, and the component reads away what came | The guest has no `tcflush`. What the host holds of a port is at most 64 KiB |
| `serial_port` of `serial_slave` has the mark too | Yes, though the component refuses the kind | The host lists the serial ports for a param name only when every kind marks it. The text of an install therefore names `serial_port of serial_slave` |
| Names that `import_dsa` must not give a node | The component has a copy of the framework's list and of the folder depth | The framework is in the broker. A test compares the copy with the framework |
| `import_dsa` and `import` in a component | They work. An address or a port that came with them opens nothing until a person enters it with ▸ Edit | Section 5: an import is no grant |

**Where the component differs for a person:**

| What | Process form | Component |
|---|---|---|
| `timeout_ms` of a request on a serial line | from the call that hands the request to the system | from the last character of the request on the line: the write of the host returns then. At 9 600 baud that is 8 ms later for a read |
| A name in `host` | looked up by the link at each connect, the first address is dialled | looked up by the host, each answer checked (step 5, TCP) |
| *Rescan for serial ports* | the ports that the process sees | the ports that the broker sees |
| Loopback and other special addresses | dialled | need an entry of the link's `net` beside the address |

**What a person is asked.** No pinned row of `crates/wyrm-admin/src/control/asks.rs` changed: the rows for a `tcp`
mark and for a serial port came with the TCP part and with step 4, and Modbus adds no new kind of question. The texts
for Modbus itself are held by the e2e `a_modbus_link_goes_from_process_to_component_and_back`: an install of
`modbus-wasm` says `1 serial port`, `host of ip_connection (tcp to the port in port, default 502)` and `serial_port of
serial_connection, serial_port of serial_slave`; `use_package` to the component says the same and waits for `accept`.

**Tests.** `links/modbus/tests/sim.rs` runs 28 scenarios natively and as a component through the host, two of them
on a serial line (a pseudo-terminal in front of the RTU simulator, `sim::spawn_serial`); `tests/sunspec.rs` runs its
four in both forms. `the_component_lacks_what_the_manifest_says` compares `wasm_lacks` with what the component
refuses. The slave suites and `tests/dsa.rs` are native. Two scenarios stay native because they call the driver's
functions directly (`poll_bound_grows_with_spans`, `a_late_reply_does_not_reach_another_unit`).

**What breaks.** Nothing that is installed, and nothing in the process form. `modbus-wasm` needs a broker of this
version. A link that is moved to the component loses its slaves until it is moved back; its master connections to
loopback need a `net` entry.

**Not tested:** a real adapter and a real device (as the native form), RS-485 direction control (Modbus has none in
either form: the adapter turns the line), Windows.

**A reply is read once.** No receive loop of the link drops a message and reads again. `mbap.rs` reads one header
and one PDU; a reply of another transaction, unit or function ends the request with a protocol error. The RTU
decoder of `tokio-modbus` gives up after 20 dropped bytes. So a peer that never stops sending cannot hold a request
past its time in either form: the scenario `a_peer_that_never_stops_sending_ends_the_request` runs both framings
natively and as a component. Nothing had to be fixed. The length of a Modbus TCP reply is the peer's (up to 64 KiB
for one frame) in both forms: `tokio-modbus` has no other bound, and the component has the same.

**Found on the way, and fixed for all links:** a native driver that marks an address had its imported connection
opened again by an `edit` without a change, as a component needs it (`Erased::reads_imported`, its own change in
the framework). With it the process form of Modbus restarts nothing more than before.

#### What was measured for Modbus

`links/modbus/examples/modbus_forms.rs` runs Modbus in its three forms, as `mbus_forms` does for M-Bus. The
simulator is a process of its own: Modbus TCP on loopback, and RTU on pseudo-terminals where a request and its
answer take the time of their characters and the answer comes in pieces of `every` ms (16 ms: a USB adapter; 0: each
character by itself). A case is links × connections × devices × registers; each device is read with one request a
second (100 holding registers, `ping: none`). The process form is the sum of the host and the link process.

**On this Mac** (Apple silicon, macOS, release build, commit of this change; medians of three runs of 20 s). Four
other builds ran on the machine, so small differences say little. CPU, ms per second:

| Case | Embedded | Process | Component | of the process |
|---|---|---|---|---|
| TCP, 1 device × 100 registers | 0.36 | 1.24 | 0.78 | 0.63 |
| TCP, 10 devices, a connection each | 6.70 | 9.50 | 9.32 | 0.98 |
| TCP, 10 units behind one gateway | 2.47 | 7.37 | 4.13 | 0.56 |
| RTU 9 600 baud, 2 devices, 16 ms | 1.31 | 2.39 | 2.38 | 0.99 |
| the same, each character by itself | 4.43 | 5.90 | 15.31 | **2.59** |
| RTU 19 200 baud, 4 devices, 16 ms | 2.86 | 5.32 | 4.54 | 0.85 |
| TCP, 10 devices, a subscriber on all values | 9.85 | 10.49 | 11.83 | 1.13 |
| RTU 19 200 baud, 4 devices, a subscriber | 3.43 | 3.66 | 3.18 | 0.87 |

No form missed a poll in any case: the requests that the simulator counted are the polls that were due (1, 10, 10,
2, 2, 4, 10 and 4 a second).

| Figure | Embedded | Process | Component | Component, code kept |
|---|---|---|---|---|
| `read_registers` over TCP, p50 / p99, µs | 201 / 268 | 319 / 509 | 325 / 1 509 | |
| `read_registers` at 19 200 baud, p50 / p99, ms | 20.4 / 133 | 20.9 / 142 | 20.5 / 125 | |
| First value, TCP, 1 device, ms | 29 | 29 | 1 061 | 25 |
| First value of every device, TCP, 10 connections, ms | 52 | 62 | 705 | 72 |
| First value of every device, RTU 19 200 baud, 4 devices, ms | 473 | 483 | 1 920 | 514 |
| CPU of the start, TCP, 1 device, ms | 16 | 26 | 766 | 17 |
| Peak resident memory of that start, MiB | 16.5 | 31.3 | 69.8 | 25.3 |

Private memory at rest (macOS physical footprint, which counts more than Linux does), MiB:

| Links × connections | Embedded | Process | Component |
|---|---|---|---|
| no link | 3.6 | 3.7 | 3.6 |
| 1 × 1 | 6.9 | 12.5 | 54.7 |
| 2 × 1, two components | 9.1 | 20.1 | 70.3 |
| 4 × 1, four components | 13.0 | 35.8 | 81.6 |
| 1 × 10 | 26.5 | 33.4 | 80.5 |

A further link costs 2.0 MiB embedded, 7.8 MiB as a process and 9.0 MiB as a component of its own (from one link to
four). The first component of a process brings the compiler and its code: 48 MiB more than the embedded form here.
A board has other figures (step 4 on a Raspberry Pi 4B: 19.9 MiB with one M-Bus component, 10.5 embedded).

| Gate, decided on 2026-12-29 | Reading on the Mac (the gate is for the board) |
|---|---|
| CPU at most 1.5 times the process form | **Holds in seven of eight cases** (0.56 to 1.13) and **is passed in one**: 2.59 at 9 600 baud when the adapter hands over each character by itself (15.3 ms per second against 5.9) |
| First value at most 5 s later than the process form | Holds: 1.03 s, 0.64 s and 1.44 s later; with the code kept 0.00 to 0.03 s |
| No poll missed | Holds |

Why one case costs more: each piece that the adapter hands over wakes the guest, which gives it to the RTU decoder
of `tokio-modbus`: an answer of 205 characters is up to 205 turns of the guest. Not changed here. The decoder is the
one of the native form, and an adapter that hands over each character by itself is the worst case, not the usual
one.

**On a Raspberry Pi 4B, 64-bit** (Cortex-A72, broker stopped, the whole default run, medians of three, measured on 2026-12-31, binaries of the branch of this step before its last merges of main):

| CPU, ms per second | Embedded | Process | Component | Component / process |
|---|---|---|---|---|
| TCP, 1 device | 4.74 | 10.7 | 5.12 | 0.48 |
| TCP, 10 connections | 26.4 | 43.2 | 33.9 | 0.78 |
| TCP, 10 units behind one gateway | 22.8 | 47.1 | 28.2 | 0.60 |
| RTU 9600 Bd, 2 devices, 16 ms | 11.4 | 23.3 | 14.6 | 0.63 |
| RTU 9600 Bd, each character by itself | 33.7 | 45.6 | 60.6 | **1.33** |
| RTU 19200 Bd, 4 devices | 20.2 | 44.1 | 24.8 | 0.56 |
| TCP with subscribers | 34.4 | 52.2 | 41.3 | 0.79 |
| RTU with subscribers | 24.5 | 49.9 | 29.4 | 0.59 |

| Gate on the board | Reading |
|---|---|
| CPU at most 1.5 times the process form | Holds in all eight cases: 0.48 to 1.33 (on the Mac the case of each character by itself read 2.59) |
| First value at most 5 s later | **Not held on a cold start, by 0.2 s:** 5 300 ms against 85 ms (TCP, 1 device), 5 840 against 592 (10 connections), 5 940 against 703 (RTU): 5.2 s later each time, all of it the compile of the largest of the four components (853 kB). With the code kept: 126, 650 and 768 ms, at most 65 ms later |
| No poll missed | Holds: `missed_s` is 0.0 in all 72 CPU runs |

An action, p50: 2.66 ms embedded, 3.67 ms process, 3.15 ms component (TCP); 21.1 / 22.1 / 21.6 ms on RTU 19200 Bd. Private memory as
the bench prints it, MiB (embedded / process / component): one link 11.2 / 8.0 / 21.4, four links 17.0 / 19.4 / 39.0. The compiled-code cache is off in a default installation, so the first start of a component after a start of the broker compiles; within one run of the broker nothing compiles again.
The gate of the first value is the owner's: `modbus-wasm` stays `prefer: process`, which this reading does not change.

**The same on a board.** The files are `modbus_forms-aarch64` (static, `aarch64-unknown-linux-gnu`) and
`wyrm_link_modbus.wasm`. Build them as in step 2, with `-p wyrm-link-modbus --example modbus_forms`, and the
component with `cargo build --release -p wyrm-link-modbus --lib --no-default-features --features wasm --target
wasm32-unknown-unknown`. Stop the broker and run `./modbus_forms-aarch64 --component wyrm_link_modbus.wasm`. It
needs no adapter and no device. The whole run takes about an hour; `--runs 1` takes a third of it, and `--only
<word>` a part of the cases (`cpu/`, `cpu-watched/`, `action/`, `memory/`, `start/`, `tcp`, `Bd`).

### What a driver counts

A transport keeps its outcomes in `Outcomes` of `wyrm-driver-api`, for both forms: the events of one counter are one entry with a
number (`u32`, saturating), a request has an entry of its own, 65 536 at most. A cap in the framework would come too late: the list
grows inside the driver, before `take_outcomes` is called.

The number crosses the boundary in `WireOutcome::Count` as a second, optional field; without it the outcome is one event. The world
`wyrm:driver@0.1.0` is in no release yet and its WIT does not change. A component built before the number loads on a broker with it,
and each entry counts as one. A component built with the number loads on a broker without it, which counts each entry as one event.
A component tells 4096 outcomes for each operation, the counters first.

## Compiled-code cache as built

A start of the broker does not compile a component that it compiled before. The code is in
`data_dir/wasm-cache` (crate `crates/wyrm-wasm-cache`), and wasmtime reads it back.

### What proves a file

`Component::deserialize` runs what it reads as native code of the broker and does not check it. So the
rule is: **only code that this broker compiled may be read back.** No link process, component, package, backup,
restore, copy to a standby or other user may be the source of it.

Process links run as the user of the broker. While the kernel holds them (ADR 0085) they reach no file of the broker.
But a cache lives longer than one run, and in an earlier run a link may not have been held: `link_isolation.mode` was
`off`, the kernel had no Landlock, or the broker was an older version. Such a link reads and writes all that the user of the broker does.
So **nothing in the reach of that user proves anything about an earlier run**: not the mode of a directory, not a mark in
`data_dir`, not a tag made with `state.key`, not `state_anchor_dir`, which the broker writes as the same user.
So a key beside the files and a tag made with `state.key` were rejected.

What is left is a secret that the broker has and its user cannot open: **a file of root, mode 0600, that the
service manager opens and gives to the broker as its standard input.**

| Step | Rule |
|---|---|
| The file | A plain file of root, with no bit for group or others (an ACL entry shows there). Its first line is `wyrm-wasm-cache-key/1`, so another secret of root is not taken for it; 32 to 4096 bytes follow. A broker that runs as root has no such file and no cache |
| The read | After the broker closed its memory to its user (`PR_SET_DUMPABLE`), once, before it starts any process. The secret is in memory only. A plain file on the standard input is let go of at each start, before any process is started and also when `key_on_stdin` is off: its place takes `/dev/null`. If that fails, the broker does not start. The guard of an update has the same standard input and lets go of it first |
| The tag | Each file of the cache starts with an HMAC-SHA-256 over the format, the SHA-256 of the component, the target and all of the code, each with its length. The key is made from the secret for this use alone. The file is read once into memory, the tag is checked, and those same bytes go to wasmtime: there is no moment between check and use |

Who can write to the directory can then remove a file, cut it or put an old one back under its own name, and gets a compile or
the same code. It cannot make a file that is used.

Two more walls stand before it. They are not what the proof rests on:

- **Place.** `data_dir/wasm-cache` has the mode 0700, its files 0600. Owner and mode are checked at each use, and
  that the open directory is still the one at its path. Nothing is opened through a symbolic link.
- **Isolation.** The cache is there only while every process link is held (`Isolation::unheld`: the level of the
  host, and that of each link in `link_isolation.extra`). A link that comes out as `none` later ends the cache before
  its process starts (`EmbeddedHost::unheld_link`): the directory is removed and the removal is synced. If that fails, the link does
  not start; in a run without the key nothing in the directory is read, so there it is logged and the link starts. A second link that starts at the same moment waits for the removal.

**Which hosts have it.** Linux with Landlock, with the key. macOS, the BSDs, Windows and a kernel without Landlock cannot hold a process link, so there
is no cache there. Embedded links are not "held" in this sense: they are code of the broker itself, or components in the sandbox of
wasmtime, which has no file. One of them reads files for people: `localfs`, with the directories that the administrator lists; it
does not come to the secret either.

**What the operator answers for**, since the broker cannot check it: only root may write to the directory of the key and to those
above it; and no other process runs as the user of the broker when it starts, neither one of the last run (systemd
ends them, `KillMode=control-group`) nor one of another unit, of cron or started by hand. Root itself is outside this model: it can replace the broker.

A backup, a restore and the copy to a standby name what they take (`place_of`, `is_file_name`), and the
cache is not there.

### What makes a file the right one

The name is the SHA-256 of the component and the first half of the target's hash; the tag covers both in full. The
target is a hash over:

- the version of `wyrmd` and the exact version of wasmtime (wasmtime itself compares only the major one; a test holds
  the constant to `Cargo.lock`);
- architecture, system and pointer width;
- `Engine::precompile_compatibility_hash`: the target triple, the compiler's settings, the CPU features that
  were found, the tunables (fuel, epochs, memory) and the WASM features.

An update of the broker, another CPU or another engine setting is a miss. When the first file for the new target is
written, all files of another target are removed.

### When something is wrong

A file that fails a check is removed, a line in the log says why, and the component is compiled and
kept again. A key that is not good gives a warning and no cache. Neither stops the broker. A directory that was open to others is emptied. A directory of another user is not used. A disk that is full or read-only means that nothing more is kept.

### Limits

| Limit | Value |
|---|---|
| All files | `wasm_cache.max_mb`, 128 MiB |
| Files | 256 |
| One file | 64 MiB |
| Free space that stays on the disk | 64 MiB |

SNMP takes 1.7 MiB (its component 0.55). The file that was not used for longest goes first; a use sets the file's time. The
files of a package go when the package is removed. After an update of a package the code of the old version stays
until the limits or the next broker version remove it.

A file is written under another name, synced and renamed, by a thread of its own: a start does not wait for the disk.
Links that start together still compile a component once (`Host::load`). Two hosts of one broker (links and
flows) share the cache; when both compile the same component, the later file replaces the earlier one.

### Who compiles

The broker, as before. Components run only in the broker (the drivers `wasm`, `app`, `driver` and the flow node), so a
process link needs neither the compiler nor the cache, and `wyrmd link-exec` never sees either. A separate process
for the compile would only move the question of who may hand the broker its code.

### Configuration

```json5
wasm_cache: { key_on_stdin: true, max_mb: 128 },   // max_mb: 1 to 4096
```

and in the unit `StandardInput=file:/etc/wyrm-keys/wasm-cache.key` ([operations.md](../operations.md)).

**It is off by default**, since a default installation has no such file and the broker cannot make one: what it can
make, its user can open. Without `key_on_stdin` the directory is removed at the start and each start compiles as before.
A broker before this change refuses a `wyrmd.json5` with this section, and so does its guard. After an update one restart comes
before the section, and a rollback comes after it is taken out: `rollback_update` lets the older version check the file first and is
refused when that version does not take it. This is not special to `wasm_cache`: a guard one start behind refuses any section that is
new to it (the rule is in [operations.md](../operations.md), "Layout and unit").

Within one run the cache adds nothing: the host keeps compiled code in memory, so a restarted link or a rebuilt
router never compiled again. The gain is the start of the broker.

### What was measured

The benches of steps 2 and 3 with the form `cached` (a process of its own for each start; the first one, which compiles,
is not counted; medians of three). First value after the start of the link, ms:

| Case | Embedded | Process | Component, compiled (no key: the default) | Component, code kept |
|---|---|---|---|---|
| Raspberry Pi 4B, SNMP, 50 points | 29 | 51 | 3926 | 76 |
| Raspberry Pi 4B, SNMPv3, 50 points | 60 | 84 | 3949 | 118 |
| Raspberry Pi 4B, SNMP, 10 000 points | 4658 | 4908 | 9276 | 5488 |
| Raspberry Pi 4B, `mockdev`, 50 points | 20 | - | 1793 | 49 |
| MacBook, SNMP, 50 points | 9.5 | 18.8 | 449 | 12.7 |
| MacBook, SNMPv3, 50 points | 12.1 | 20.8 | 473 | 19.7 |
| MacBook, SNMP, 10 000 points | 404 | 394 | 952 | 502 |
| MacBook, `mockdev`, 50 points | 7.9 | - | 210 | 9.8 |
| Container, linux/arm64, SNMP, 50 points | 12.8 | 26.4 | 483 | 39.3 |
| Container, SNMPv3, 50 points | 16.0 | 27.3 | 488 | 38.3 |
| Container, SNMP, 10 000 points | 401 | 446 | 969 | 553 |
| Container, `mockdev`, 50 points | 9.4 | - | 260 | 32.4 |

The peak of the resident memory falls too, since the compiler does not run: 38 to 19 MiB (Pi), 57 to 21 MiB (MacBook) and 36 to 17 MiB (container) for
SNMP with 50 points; 24 to 15 MiB (Pi) for `mockdev`. The benches open the cache themselves, so the MacBook figures say what the reading costs, not
that a broker there has a cache. The Pi (aarch64) ran the same benches with its broker stopped. **The first start after an install, and after an
update of the broker, still compiles**: 3.9 s for SNMP on the Pi, with the cache as without it.

### Not done

- The first start after an install or an update of the broker compiles as before.
- Compiling at the install, or shipping compiled code in a package: the second would be code from outside.
