# ADR 0073 — What a broker build carries

- **Status:** proposed, step 1 built · 2026-12-19
- **Asked by:** the owner, 2026-12-18 and 2026-12-19: the broker's binary grew from 76.2 MB to 91.5 MB with 17 link changes, and "with each link our broker grows".
- **Touches:** ADR 0004 (driver framework), ADR 0011 and 0012 (packages, WASM links), ADR 0023 (portable links), ADR 0035 (uplink), ADR 0043 (official links and their forms).

## Context

Every link of the workspace was compiled into `wyrmd`, so each new protocol
made every broker larger, also the one on a board that speaks one protocol.

Measured on `wyrmd` at `73af0948` (release, macOS arm64, `cargo bloat`, code
section about 66 MiB):

| Part | Size | Share |
|---|---|---|
| `std` (mostly generic code other crates instantiate) | 11.7 MiB | 17.6 % |
| `wyrm_link_sdk` (the driver framework) | 7.5 MiB | 11.3 % |
| OPC UA (six crates, the server's node table alone 4.3 MiB) | 7.6 MiB | 11.5 % |
| wasmtime and cranelift | 4.5 MiB | 7 % |
| one link's own code | 0.25–0.45 MiB | 0.4–0.7 % |

Two facts follow. A protocol's own code is small; the driver framework is
generic over the driver, so the compiler makes a copy of it for every link.
And a process per link is not cheaper: `wyrm-link-mikrotik` is 11–12 MiB on
disk and about 11 MiB of memory on the Pi 4, against under 1 MiB for the same
link built in.

## Decision

### 1. Three layers, split by responsibility

| Layer | What | Where it lives |
|---|---|---|
| Core | router, admin, gateway, flow engine, historian, storage, the broker's own update, the host of `wasm` packages | always in `wyrmd` |
| System apps | `scheduler`, `dql`, `alarm` | built in at their reserved ids: they are the broker's own behaviour, work on the tree alone, and Studio's screens expect them |
| Links to the outside | every protocol, the file stores, `uplink`, `agent` | products of their own; a build chooses which it carries |

The line between the second and the third layer is one question: is it the
broker's behaviour, or a connection to the world outside it. `uplink` talks
to MQTT brokers and clouds and grows with every platform, so it is of the
third layer although it runs as an embedded app today.

The process boundary is not the line. The broker is what owns the tree, the
rights and its own state; a protocol is a load it carries.

### 2. A build names what it carries

`wyrmd` has one cargo feature per built-in link. `full` (the default) has
all of them, so the usual build, the release, the Docker images and the tests
are what they were. A smaller build names its own:

```
cargo build --release -p wyrmd --no-default-features --features "system modbus mqtt"
```

| Feature | Brings |
|---|---|
| `system` | `scheduler`, `dql`, `alarm` |
| `protocols` | every protocol link |
| `filestores` | `s3`, `gdrive`, `webdav`, `localfs` |
| `uplink`, `agent` | the link of that name |
| `mock`, `portable-echo` | the test drivers and the example app |
| one per link (`modbus`, `opcua`, …) | that link |

The drivers of a build are one table (`builtin!` in
`crates/wyrmd/src/embedded.rs`): a row is the feature, the driver's name, its
link type and the check of its params, and serves both the embedded form and
`wyrmd link <driver>`. `wasm` and `app` are in every build: they run the
components of `wasm` packages, which is how a small build still gets a link.

A build without a link does not know its driver: `install` refuses it as an
unknown driver, and the catalog on `sys/links` lists only the drivers of the
build. An embedded app left out is as its section's `enabled: false`: no
node, no key, and its id stays reserved. A stored link whose driver the
build lacks fails to start with `unknown driver` and keeps its definition.

### 3. A new link is a package first

A new link ships as a package (`wasm` where its transport allows, else
`process`). It joins the built-in set by a decision, not with its pull
request. `links/official.json` already names the forms of each link; its
`builtin` form now means "in `full`".

### 4. Not decided here

- **The framework's generic core.** Making the driver framework's core
  non-generic (a typed shell over a shared `dyn` core) should cut the cost of
  each built-in link to its own code. It is the larger gain for `full` and a
  change of the core alone; measured and decided on its own.
- **`uplink` as one link per platform**, as the messengers are (ADR 0039):
  a core crate and a link for MQTT, Sparkplug, ThingsBoard, Azure, AWS and
  Home Assistant. The owner is weighing it. It changes `downstream/uplink`,
  its stored upstreams and the outputs of ADR 0056, so it needs a migration.
- **Which features a board image is built with.** Images are built with
  `full` until the image builder's catalog can offer the left-out links as
  seed packages.
- **One host process for all protocol links** beside the broker (memory paid
  once, a driver's fault does not stop the broker). Not measured.

## Measured

Release, macOS arm64, stripped, this commit:

| Build | Size |
|---|---|
| `--no-default-features` (core) | 50.8 MB |
| `system` | 53.7 MB |
| `system modbus mqtt` | 56.2 MB |
| `full` | 91.4 MB |

## Consequences

- The usual build does not change: same drivers, same tree, same tests.
- A board that needs two protocols can run a broker about 35 MB smaller (56.2 MB against 91.4 MB), and
  a new protocol no longer makes that build larger.
- Tests run with `full`. The other sets are checked by `clippy` (`core`,
  `system modbus s3`, `uplink`, `opcua agent mock portable-echo`); CI does not
  build them yet.
- The alarm section's defaults are repeated in `wyrmd` (a build without the
  link still reads the section); a test holds them equal to the link's.
