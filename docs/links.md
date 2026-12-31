# Links: install, run and package them

A **link** connects devices or services to the WYRM tree. It serves the
subtree `wy/<site>/downstream/<link>/**`: nodes, values, `set` and actions. This
page tells you how to install a link while the broker runs, what the broker
does with it, what goes in a package, and what the limits are.

![The key wy/plant/downstream/modbus/boiler/t1/~val by segment, and a request that the router hands to the link](img/key-anatomy.svg)

*One key is one address. Every segment has a meaning, and the last one says what you want: meta, the value, a write or an action. The router matches the key and hands the request to the link that declared the branch: the selector parameters (`?view=list`) take no part in routing (spec 01), and the link's SDK, not the router, checks the permission token of a write or an action (ADR 0001).*

![The node boiler/t1 with its suffixes ~meta, ~val, ~set, ~act/<name> and ~state](img/node-faces.svg)

*A node is a key path, and the suffix says which face of it you address. Meta describes the node, the value is published, a write is a query answered with a status, an action is a query answered with one reply or a stream (spec 05), and `~state` is a document of the node that a reader gets whole, such as the record of an agent task (spec 01).*

Decisions behind this page: ADR 0004 (driver framework), ADR 0006 (ACL and
quarantine), ADR 0010 (WASM host), ADR 0011 (installing links at runtime),
ADR 0012 (network for WASM links), ADR 0013 (links as requesters), ADR 0021
(packaging with `wyr`), ADR 0023 (portable links), ADR 0030 (TLS and random
bytes for WASM apps), ADR 0086 (UDP and serial ports for portable links, world
`wyrm:app@0.4.0`), ADR 0043 (the official links
manifest and its index).

## 1. How a link runs

| Mode | Where the code runs | Where the code comes from | Isolation | Typical use |
|---|---|---|---|---|
| `embedded` | in the broker process | a **WASM package**, or a driver built into `wyrmd` (a development build; a released broker has only `agent`, ADR 0083) | none: same process | the built-in drivers |
| `process` | a child process the broker starts and watches | a built-in driver (`wyrmd link <driver>`) or a **process package** | own process, mTLS identity, ACL on its own branch, rlimits, cleared environment | your own driver in Rust |
| WASM | in the broker process, in a sandbox | a **WASM package** or one component (`.wasm`) | WebAssembly sandbox: no files, no WASI, only the imports of its world (an app also gets the host's clock, timers and its store), only the TCP addresses you list, fuel, memory and time limits | small protocol drivers, computed points, portable links (section 9) |
| `external` | on another machine | anything that speaks the link protocol with a certificate from the broker's CA | mTLS identity, ACL on its own branch | gateways and devices in the field |

New code that arrives while the broker runs never loads into the broker as
native code: Rust has no stable plugin ABI, and a crash would take the broker
down. In the broker's own process it runs only as WASM.

### A refusal is an error

Spec 04 puts every status below `0x20` in the success or closed groups, and
requesters (`wyrm-client`, the gateway, Studio, `wyr`) read those as done. So
a link never answers a refused `set` or `invoke` with one. `not_available`
(`0x08`) is the status of a value that has none yet, never of a refused
request. The SDK enforces it: a `LinkError` with a closed-group status leaves
as `disconnected`, one with a success-group status as `internal_error` with a
warning in the log. The built-in drivers use these codes:

| The refusal | Status |
|---|---|
| The device answered with an error for this request (a protocol exception, an SZL error, an SNMP `error-status`, a BACnet Error/Reject/Abort, an HTTP error reply) | `invalid_parameter` |
| The device's reply cannot be read (a value that does not decode, a reply that is not JSON) | `invalid_message` |
| What the request needs is not there yet (no scrape, no reply kept) | `not_found` |
| The link cannot do it as configured (the agent without an LLM API key) | `not_supported` |
| The device does not answer | `timeout` |
| The connection is broken | `disconnected` |

### A file or a part of one is `editor: file`

A gateway's WebSocket frame is at most 64 KiB. Larger arguments go by the
gateway's `POST /api/invoke`, and the gateway takes there only an action
that has a parameter with `editor: "file"` (ADR 0011, ADR 0028 amended
2026-11-15). So every `binary` parameter that can be larger than a frame
carries `editor: file`: a whole file (`install_zip`, `upload`, `import`)
and also a part of one (`restore_part`, a file store's `upload_part`), a
component (`put_artifact`), a profile (`profiles ▸ put`). In a generic
action form it is a file picker. A `string` or `map` argument cannot take
this route: keep it under 60 KiB, or take it as a file. The gateway refuses
it with "takes no file: … arguments under 60 KiB"; when an action needs more,
give it a `binary` `editor: file` parameter beside the text one (as storage
`import {data | file}`). Studio and the Rust client (`wyrm-agent`, the MCP
connector) take the route on their own (ADR 0028 amendment 2).

### An action's arguments are one struct

An action declares its parameters and reads its arguments from one struct
with `#[derive(Args)]` (`wyrm_link_sdk::Args`, `wyrm_link_api::Args` for a
portable link; `docs/rust-rules.md` §7): `X::action()` is what `~meta`
publishes, `X::decode(args)?` is what the handler gets. A wrong type, a
fraction for a whole number, a number out of its bounds, a name that is not
in the set and an unknown argument are refused with `invalid_parameter` and
the argument's name.

**`null` in the arguments (spec 05 0.2.38, ADR 0029).** The SDK checks the
arguments against `~meta` before the link sees them, and lets a `null` of an
optional parameter through without a type check. A required parameter's
`null` is checked as its type (a `dynamic` one takes it as a value). What the
`null` means is the field's own, by its type in the struct:

- `Option<T>`: "not given", the same as an absent name.
- `Patch<T>` (`wyrm_link_sdk::Patch`, `wyrm_link_api::Patch`), for an `edit`
  that can take a value away: absent is `Patch::Keep` (the stored value
  stays), `null` is `Patch::Clear` (it is taken away), a value is
  `Patch::Set` (`#[param(nonempty)]`: `""` is `Keep`). `Patch::over(stored)`
  gives the value after the edit. Its param-meta is an `Option<T>`'s (not
  required) plus `"clears": true` (spec 02 0.2.38), which says so on the
  wire; `min`/`max` are checked on a value only; `absent`, `default` and
  `secret` do not compile on it. It may stand in an `add_*` too, where a
  `null` means none (the alarm `add_watch` limits share their struct with
  the watch's `edit`).
- The driver framework's `#[derive(Params)]`: "not given", the default (its
  `edit` replaces the whole config); `display` keeps its own rule below
  (`null` or `""` clears the name).
- A hand-written reader (the messenger, uplink and scheduler links): "not
  given", as absent. In their `edit`s an empty text `""` still takes a field
  away where it did before; a `null` keeps it.

So only a parameter with `clears` is cleared by `null`; every other one
keeps its value. Studio shows *Clear* beside a field only when its meta has
`clears` (not on a switch, a secret or a required field) and sends `null` for a
cleared field; a requester that is no form (a plan, the MCP tools, which show
`clears` in an action's JSON) sends `null` itself. The alarm link's
`out_of_range` limits are the first `Patch` fields (`docs/alarm.md`).

**SDK API change (2026-11-17, typing audit T3).** A link built on the Rust
SDK changes three things when it moves to this version; nothing changes on
the wire:

- `wyrm_core::meta::EDITOR_PASSWORD`, `EDITOR_TEXTAREA`, `EDITOR_FILE`,
  `EDITOR_DATERANGE`, `EDITOR_DATE` and `EDITOR_DURATION` are gone. Use
  `wyrm_core::meta::Editor::{Password, Textarea, File, Daterange, Date,
  Duration}`.
- `ParamMeta::editor` takes an `Editor` (it took text), and the field
  `ParamMeta.editor` is an `Option<OrUnknown<Editor>>`; ask with
  `ParamMeta::has_editor(Editor::File)`.
- `Link::on_check` takes its arguments by value (`args: Value`, it was
  `&Value`), like `on_invoke`. `App::on_check` of a portable link is as it
  was.
- `ParamSpec.editor` is an `Option<Editor>` and `ParamSpec::editor` takes an
  `Editor`. `#[param(editor = "textarea")]` of the driver derive is as it
  was; a name that is no editor does not compile any more.

### Names people read

Keys are wire names: a node key is a path segment, an action key or a
parameter key is what plans and `args` use. They never change for style.
People read `display` (spec 02 0.2.28, ADR 0042):

- **Actions and parameters.** Leave `display` out when the key says it: the
  SDK derives one with `wyrm_core::display::humanize` (`add_device` →
  `Add device`, `unit_id` → `Unit ID`, `timeout_ms` → `Timeout (ms)`).
  Write one only where the derived text is wrong or thin.
- **Style of a `display` you write.** Sentence case, short, no dot at the
  end. An action starts with a verb (`Add connection`, `Read registers`,
  `Set password`, `Test connection`), a parameter is a noun (`Poll rate (s)`,
  `Unit ID`). Units in brackets (`Timeout (ms)`). Acronyms upper case as
  `wyrm_core::display::WORDS` writes them (`URL`, `ID`, `TLS`, `CA`, `MQTT`).
  A product name that is not in `WORDS`, `NAMES` or `PHRASES` goes there.
- **Nodes.** `NodeMeta::display(..)` sets `attr.display`, shown instead of
  the key (key 12 in `view=list`). On the driver framework the user sets it:
  `add_*` and `edit` of a connection, device or point take an optional
  `display` ("Display name"), so point `t1` reads "Supply temperature". Edit
  without it keeps the name, `""` clears it; Edit with `display` alone
  renames and keeps every param. A new name restarts nothing. `display` is reserved: no driver param may use that name.
- **Enum values and `group`** are wire values, not names: they stay as they
  are.

The `wyrmd` test `every_action_has_a_name_people_read` walks every built-in
link and fails on a text that breaks the style; the test hosts of the
messenger and history sync apps check the same.

## 2. What WYRM ships

- **Built-in drivers** (in `wyrmd`): `mock`, `mockdev` (the mock on the driver
  framework), `modbus`, `mqtt`, `agent`, `wasm`, `app` (a portable link on a
  WASM component, section 9) and `portable-echo` (the example portable link,
  native). Install them with *from Driver*. A released `wyrmd` has none of them
  but `agent`, `wasm`, `app` and `driver` (ADR 0083, 0086): `mockdev`, `modbus` and `mqtt` run
  from their packages, and `mock` and `portable-echo` are only in a build from
  the sources. A link of `wyrmd.json5` whose driver is in neither does not start:
  its state is `failed` and `sys/not_running` says why. The broker and its other
  links run.
- **`snmp`** (built in, from Driver): SNMP v2c/v3 poller; guide [snmp.md](snmp.md).
- **`mikrotik`** (built in, from Driver): MikroTik routers over the RouterOS API (API-SSL); guide [mikrotik.md](mikrotik.md).
- **`cloudflare`** (package, process): the gateway on a public name through Cloudflare Tunnel, nodes and routes of Cloudflare Mesh between sites, their state as points (ADR 0080, 0081); guide [cloudflare.md](cloudflare.md).
- **`s7`** (built in): Siemens S7-300/400/1200/1500 PLCs over S7comm (ISO-on-TCP); also as the component `s7-wasm` (ADR 0086); guide: [`docs/s7.md`](s7.md).
- **`enip`** (built in): Allen-Bradley Logix and other CIP devices over EtherNet/IP: tags by name, tag lists with UDTs. Also as the component `enip-wasm` (ADR 0086); guide: [`docs/enip.md`](enip.md).
- **`lorawan`** (built in): LoRaWAN sensors through the MQTT integration of ChirpStack v4 or The Things Stack v3: uplinks as points, downlinks as writes; guide: [`docs/lorawan.md`](lorawan.md).
- **Link SDK** (`crates/wyrm-link-sdk`): the raw link layer, the driver
  framework (Connection → Device → Point with `Add`/`Edit`/`Remove` actions)
  and `process::run` for a link that runs as its own binary.
- **WASM host and WIT** (`crates/wyrm-wasm-host/wit/link/point.wit`): the
  component worlds `wyrm:link/point` and `wyrm:link/driver`.
- **Example links** (`examples/links`): a responder (the `mockdev` driver
  as its own binary), a requester (records another link's values to CSV)
  and a link that is both (serves statistics of another link and writes its
  points), and a portable link (`examples/links/portable`, section 9) in its
  three modes. `examples/packages/build.sh` packages them with `wyr link pack`
  and makes a repository with `wyr repo add` (ADR 0021).
- **Scheduler** (`links/scheduler`, ADR 0022): schedules of events that write
  values to points at times. Every broker runs one at
  `wy/<site>/downstream/scheduler`; it is also a portable link in the
  packages `scheduler` (WASM) and `scheduler-process`. Guide:
  [`docs/scheduler.md`](scheduler.md).
- **Alarms** (`links/alarm`, ADR 0034): watches on points (boolean, out of
  range, staleness, quality) that raise alarm records, acknowledged, noted,
  kept in the broker's store and sent to a central database through the
  history sync links. Every broker runs one at `wy/<site>/downstream/alarm`;
  also the packages `alarm` (WASM) and `alarm-process`. Guide:
  [`docs/alarm.md`](alarm.md).
- **Platform links** (`links/uplink-<platform>`, ADR 0035, 0074): the site's
  live values to an MQTT broker (a Unified Namespace, `uplink-mqtt`), a
  Sparkplug B host (`uplink-sparkplug`), ThingsBoard (`uplink-thingsboard`),
  Azure IoT Hub (`uplink-azure`), AWS IoT Core (`uplink-aws`) or Home
  Assistant (`uplink-homeassistant`): one link per platform on the shared
  core `crates/wyrm-uplink`, upstreams added with one action as an upstream
  broker is. Each is a driver of the default `wyrmd`, a WASM package
  `uplink-<platform>` and a process package `uplink-<platform>-process`;
  none runs until it is added (`sys/upstream ▸ add_output`) and granted
  what it may read. Guide: [`docs/uplink.md`](uplink.md).
- **Telegram** (`links/telegram`) and **Slack** (`links/slack`), ADR 0039: one
  link per chat platform on the shared core `crates/wyrm-messenger`. Recipients and message
  templates are nodes (text, photo, document, location, buttons, Block Kit on Slack, live
  values escaped for the markup), each template with its own Send action; Telegram users
  pair their account with a one-time code and get `/get`, `/set`, `/do` within their level,
  their inviter's rights and the link's grants. Not embedded: packages `telegram`,
  `telegram-process`, `slack`, `slack-process`. Guides: [`docs/messenger.md`](messenger.md),
  [`docs/telegram.md`](telegram.md), [`docs/slack.md`](slack.md).
- **Email** (`links/email`), **Webhook** (`links/webhook`) and **Microsoft Teams**
  (`links/teams`), ADR 0069: the same core, send only. Email over SMTP (TLS or STARTTLS, AUTH,
  subject from the template's `title`); JSON `wyrm-message/1` to a webhook whose whole URL is the
  sealed token; Adaptive Cards to a Teams channel through a workflow. Packages `email`,
  `webhook`, `teams` and their `-process` forms. Guides: [`docs/email.md`](email.md),
  [`docs/webhook.md`](webhook.md), [`docs/teams.md`](teams.md).
- **Modbus** (`links/modbus`, built-in driver `modbus`, package `modbus`):
  a master of Modbus TCP, RTU over TCP and serial RTU devices, and a slave
  that serves the tree's values to masters (ADR 0024); `import_dsa` takes
  a `dslink-java-modbus` tree. Its `Scaling` multiplies where DSA's
  divides: read the guide first,
  [`docs/modbus.md`](modbus.md). Also as the component `modbus-wasm`, for the master
  kinds (ADR 0086; the guide, section 18).
- **HTTP** (`links/http`, driver `http`): JSON REST APIs polled on the
  driver framework. Guide: [`docs/http.md`](http.md).
- **BACnet** (`links/bacnet`): BACnet/IP devices (driver `bacnet`, package `bacnet`). Also as the component `bacnet-wasm`, whose `net` needs the network of the devices (ADR 0086). Guide: [`docs/bacnet.md`](bacnet.md).
- **KNX** (`links/knx`, driver and package `knx`): group addresses of a KNX installation over KNXnet/IP tunnelling or routing, with datapoint types and an ETS import. Guide: [`docs/knx.md`](knx.md).
- **DNP3** (`links/dnp3`, driver `dnp3`): outstations as an IEEE 1815 master over TCP or serial, or outstations that dial in to a listener and appear as devices by themselves, over TLS if asked (IEC 62351-3); every event is a sample at the outstation's time; counter freezes; the register book (an integrity poll) becomes points with `create_from_book` (ADR 0059); a `tcp_server` connection is an outstation that serves the tree to DNP3 masters and takes their commands. Guide: [`docs/dnp3.md`](dnp3.md).
- **IEC 60870-5-104** (`links/iec104`, driver `iec104`): stations as a controlling station over TCP: general and counter interrogation, spontaneous data, commands and set points with select before execute; the register book (a general interrogation) becomes points with `create_from_book`; a `tcp_server` connection serves the tree to a dispatch SCADA as a controlled station; both kinds speak IEC 62351-3 TLS with certificates, and a client keeps a redundancy group of edition 2 with `backup_hosts`; `serial_101` is the controlling station of an IEC 60870-5-101 line (unbalanced or balanced FT1.2, a serial port or a terminal server) (ADR 0064). Guide: [`docs/iec104.md`](iec104.md).
- **DLMS/COSEM** (`links/dlms`, driver `dlms`): energy meters over the IEC 62056-47 wrapper, HDLC or an optical probe, or meters that dial in; the meter's object list is its register book, its OBIS codes the point ids (ADR 0059). Guide: [`docs/dlms.md`](dlms.md).
- **M-Bus** (`links/mbus`, driver `mbus`): wired M-Bus meters on a serial line or a TCP gateway, primary and secondary addresses, bus scans that add the meters found; a `REQ_UD2` read is the register book (ADR 0059). Also as the component `mbus-wasm`, for serial lines (ADR 0086). Guide: [`docs/mbus.md`](mbus.md).
- **CAN** (`links/can`, driver `can`): CAN and CAN FD buses on a SocketCAN interface (Linux) or a cannelloni UDP bridge; devices are messages (CAN identifier or J1939 PGN), points DBC signals; `import_dbc`, J1939 transport protocol, address claim, requests and DM1/DM2; CANopen nodes (NMT, heartbeat and node guarding, SDO, PDOs from an EDS/DCF or the node's own mapping, emergencies; ADR 0072); sending only with `transmit` (ADR 0063). Guide: [`docs/can.md`](can.md).
- **Wireless M-Bus** (`links/wmbus`, driver `wmbus`): wireless M-Bus meters (EN 13757-4, OMS) through an iM871A or AMB8465 stick (serial or a serial-to-TCP bridge) or hex telegrams over TCP (`rtl_wmbus`); modes T1/C1/S1, AES security modes 5 and 7 and ELL AES-CTR with a key per meter; meters heard are listed and added (`take_heard`, `auto_add`); register books from the last telegrams (ADR 0071). Guide: [`docs/wmbus.md`](wmbus.md).
- **OPC UA client** (`links/opcua`, driver `opcua`, package `opcua`): nodes of OPC UA servers as points, with security and certificates. Guide: [`docs/opcua.md`](opcua.md).
- **Prometheus** (`links/prometheus`, driver and package `prometheus`): scrapes Prometheus / OpenMetrics endpoints and turns series selectors into points. Guide: [`docs/prometheus.md`](prometheus.md).
- **File stores** (`links/s3`, `links/gdrive`, `links/webdav`, `links/localfs`; drivers and packages `s3`, `gdrive`, `webdav`, `localfs`): a bucket, a Google Drive folder, a WebDAV collection or a directory of the host (disk, USB/SD, NFS/SMB mount) as a tree of folders and files, with Create Folder, Upload File, Download and Delete. Guide: [`docs/filestores.md`](filestores.md).

## 3. The Install Link menu

Open `sys/links` and its menu **Install Link ▸**. Every item needs `config`
on `wy/<site>/sys/**` (the `admin` role of the gateway). Every item except
*from Driver* answers with two rows, as in DSA: **success** (true or false)
and **message** (what happened, or why it failed).

| Item | Fields | What it does |
|---|---|---|
| from Driver | Link ID, Driver (the drivers this broker hosts, as choices), Mode, Params | A built-in driver as `embedded`, `process` or `external`. |
| from Zip | Name, Zip (a file you choose) | Installs the package in the zip and runs it as link *Name*. |
| from Url | Name, Url | Downloads a package zip, then as *from Zip*. The package's `source` and the audit keep the URL without its `?query`. |
| from Git | Name, Url, Ref | Clones a repository that holds a **built** package, then as *from Zip*. Public repositories only: a URL with a user, a password or a `?query` is refused. |
| from Repository | Name, Package | Takes a package from the index in `packages.repository`, checks its SHA-256, then as *from Zip*. |
| from WASM | Name, Component (a `.wasm` file) | Wraps one component as a WASM package named *Name* and runs it. |

A downstream broker is not installed here: as in DSA, it adds this broker
itself and comes in through a token, `allow_all_links` or quarantine
(README, Two brokers; ADR 0015).

A board image can install packages without this menu: the broker installs
the packages of its seed directory (`packages.seed_dir`) once, on its first
start, through the same path and checks as *from Zip*, as the subject
`broker:seed` ([operations.md](operations.md), Seed packages; ADR 0051 §1).

*Name* is the new link's id: `wy/<site>/downstream/<Name>`. It is a key segment
(letters, digits, `.`, `_`, `-`; not starting with `.`), and must not be the
name of an existing link, a removed remote link, a downstream site or an
operator certificate.

## 4. What happens when you install a package

1. **Fetch.** *from Url* and *from Repository* download over HTTPS (plain
   HTTP only to a loopback address), at most 3 redirects, 64 MiB, 90 s.
   *from Git* runs `git clone --depth 1` over HTTPS. *from Zip* and *from
   WASM* take the file you chose.
2. **Unpack and check**, in a temporary directory under
   `<data_dir>/packages/`:
   - at most 64 MiB zipped, 256 MiB unpacked, 1000 files;
   - relative paths only, no `..`, no symlinks, regular files only;
   - `wyrm-link.json` at the zip root, valid (section 6);
   - `wyrm_link` equal to the broker's link protocol version;
   - the entry for this host present (`process`), or the `.wasm` entry
     present (`wasm`);
   - `wasm`: the component's world, read from its exports (`app`, `driver`,
     `point` or `wyrm:driver`), matches `world` if the manifest has one; `capabilities`
     only for an `app` and a `wyrm:driver`, within their bounds (section 9).
3. **Rights the package asks for.** A new link of the package gets its
   network allowlist (`capabilities.net`) and its `requester` grants. A driver
   component may also mark params of a connection in which an address or the
   path of a serial port is a grant (section 9). Without
   **Accept Requested Rights** (`accept: true`) such an install answers
   `success: false` with the list (`… asks for: network 10.0.5.0/24:502; read
   on wy/plant/downstream/mock`) and installs nothing. Read the list, then
   install again with it on (security review WASM-1, ADR 0031). An update of
   a package keeps the rights its links already have; rights the new version
   asks for beyond them need **Accept Requested Rights** again (section 5a).
   A new link on another version of a package that links already run is both:
   the list has the rights of the new link and, after `link <id>:`, those that
   each of the other links gets with the version. One answer is for all of it.
   *From driver* (`install {driver}`) and *Add output* on a package that is here
   ask the same and give the same; there the refusal is the error of the action.
   Params that you give are yours: with a `net` of yours the link gets that one, and the
   network allowlist of the package is neither asked for nor given. A driver of
   the broker's own build asks for nothing.
4. **Move into place** with one rename:
   `<data_dir>/packages/<name>/<version>/`. A failed install leaves nothing.
5. **Record.** The registry (`<data_dir>/state`, a write-ahead log) stores
   the package: name, version, kind, entry, SHA-256 of the zip, source. The
   audit journal gets `package_install` with the SHA-256 and the source.
6. **Start the link** with driver `pkg:<package>`:
   - `process` package: a process link. The broker issues a certificate with
     CN = the link id and a link token, rebuilds the router ACL (the router
     restarts for about a second, and open app connections reconnect), and
     starts the package entry.
   - `wasm` package: the broker copies the component to
     `<data_dir>/packages/.wasm/<package>.wasm` and starts an embedded link:
     a `driver` or `point` component on the `wasm` driver with one
     connection `main`; an `app` component on the driver `app` with its
     capabilities as params (section 9).
     A link whose component file is not there, cannot be read (a damaged
     disk, for example) or is no component does not start: its error and the
     log line `embedded start failed: …` say `package <name>: no WASM component
     here (<file> is absent)`, `package <name>: its component <file> cannot be
     read: <cause>` or `package <name>: its component <file> is not one this
     broker runs: <cause>`. Install the package again.
7. **Answer** `success: true` and a message such as
   `package example-link 1.0.0 installed; link ex1 installed` (an app adds
   `; capabilities net none, store 1 MiB, memory 64 MiB, call 2000 ms`).

A link from a package starts with an empty tree if its driver is a
framework driver: add connections, devices and points with its *Add* actions.
The framework keeps that tree in the link's data directory. A connection runs
one driver action (a scan, a register read) at a time: while it is queued or
runs, another action on that connection answers `busy` at once. A set on that
connection answers `busy` during an action at level `write` or `config` (a
scan) and waits for one at level `read`. Send a `busy` call again after the
action. Sets on the link's other connections are not delayed, except while
a set waits behind a `read` action: that wait holds the link for up to 5 s,
and a set whose `read` action outlasts 5 s answers `timeout` and is not
written.

## 5. Upgrade, reinstall, remove

| You do | Result |
|---|---|
| Install the same package (same version, same bytes) under another *Name* | A second link of the same package. The files are reused. |
| Install the same version with other bytes | Refused: `… is installed with other content`. Raise the version. |
| Install a new version (any *Name* that runs the package, or a new one) | An **update** (section 5a). Every link of the package restarts on the new version; a running link of an app component gets the new code in place instead (hot start, section 9). The old files are kept for a rollback. Links keep their devices and points. A link that does not start is named in the result (`not restarted: <id> (<error>)`); the health check then decides. |
| `sys/links/<id>` ▸ Stop | The link stops and stays stopped: over a restart of the broker, new params and an update of its package, also when `wyrmd.json5` names it. Start ends that. |
| `sys/links/<id>` ▸ Remove | The link stops and goes away. A process or external link's id is **retired**: its certificate stays valid until it expires, so the id cannot be used again (ADR 0006). |
| `sys/packages/<name>` ▸ Remove | Refused while a link runs the package. Otherwise the package files and its WASM component are deleted. |

A link runs a package when it is on it, or when its params name the package as a
component: `component` of the drivers `app` and `driver`, and of each connection
of the driver `wasm`. The broker reads the params that it has for the link
(`sys/links/<id>`), not the tree that the link keeps of its own.

- A new link asks for what each of its packages asks for, and an edit (Update,
  Rollback) for what each package asks whose component the link did not run
  before: **Accept requested rights**. The name is written as the package has it.
- An update of one of the packages restarts the link.
- One operation at a time has the packages of a link: while one of them is
  updated and checked, an update of another one is `busy`, and so is an edit onto
  its component.
- A new link on `app` or `driver` with an installed package as its component is
  made on `pkg:<name>`. A component that the driver does not run (an app in a
  connection of `wasm`, for example) is refused in an install and in an edit. In
  a stored link or one of `wyrmd.json5` that connection fails by itself: the log
  and `wyrmd check` say it.
- A package that the params of a link still name is not removed, also when its
  connection is gone from the link's own tree: take it out of the params (Update)
  or remove the link. CAUTION: new params replace the link's own tree. Connections,
  devices and points that were added in it are lost, unless the new params have
  them: export the tree first.

`sys/packages/<name>` shows the version, kind, source and SHA-256 of each
installed package, and what section 5a adds.

### When memory matters

Each link is a process or a component of its own. SNMP on a Raspberry Pi 4B
(64-bit), 50 points for each connection, anonymous memory:

| | Process package | Component package |
|---|---|---|
| The first link | 3.4 MiB | 5.0 MiB |
| A further link with a package of its own | about 3.0 MiB | 3.3 to 3.7 MiB |
| A further connection in the same link | 0.9 MiB | 1.1 MiB |

The first component of a broker also brings program code into memory, about
7 MiB, once. ADR 0086 has all figures.

Two ways to take less:

- **One link with several connections**, when the devices may share a link: its
  rights, its log and its restarts are then shared too.
- **Several links on one component package.** They share the compiled code, and
  each keeps its own tree, rights and id. For the test driver `mockdev` a
  further link cost 0.93 MiB in this shape and 1.9 MiB with a component of its
  own. It was not measured for SNMP.

To put several links on one component package:

1. Install the component package (for SNMP: `snmp-wasm`) under the *Name* of the
   first link.
2. Install the same version of it again under the *Name* of each further link.
   The files are reused.
3. Move a link that runs the process form of the same driver: `sys/links/<id>` ▸
   Use package, with the component package. Its tree, passwords and grants stay.

An update of the package restarts all its links. Links on one process package
share only the files: each has a process of its own. Several links in one
process are not built.

## 5a. Update a package, roll back, restore points (ADR 0048)

One version of a package is installed, and every link that runs the package
is updated together. An update is safe to try: the broker keeps what it
needs to go back.

### What `sys/packages/<name>` shows

| Value | Meaning |
|---|---|
| `version` | The installed version. |
| `latest` | The version in the repository index (section 12). Empty for a **custom** package: one the index does not list. |
| `update_available` | `latest` is newer than `version`. Dotted numbers compare as numbers (`1.10.0` over `1.9.2`); a release is newer than its pre-release (`1.0.0` over `1.0.0-rc1`); build metadata (`+…`) does not count. |
| `changes_state` | The update to `latest` changes the store format (below). |
| `state` | The store format the installed version writes. |
| `previous` | The version kept for a rollback: `{version, keep_until, changes_state}`; an empty map when none is kept. `keep_until` is unix seconds. |
| `last_update` | The last update or rollback: `{from, to, at, result, kept, new, gone, new_keys, gone_keys, reason, links, changes_state, restore_point}`; an empty map before the first one. |

`sys/links` has the attribute `updates_available` beside `catalog`: the
number of links whose package has `update_available`.
`sys/links/<id>/restore_points` lists the link's restore points, newest
first: `[{at, version, size}]` (`at` in unix seconds, `size` in bytes).

### Update

| Package | Action |
|---|---|
| In the repository | `sys/packages/<name>` ▸ **Update** `{version, accept, restore_point, auto_rollback_s}`. `version` defaults to `latest`; an index names one version of a package, so no other can be asked for. Same download and SHA-256 check as *from Repository*. |
| Custom | **Install Link ▸** *from Zip*, *from Url* or *from Git* with a package of the same name (any *Name* that runs it). They take `accept`, `restore_point` and `auto_rollback_s` too. |

`restore_point` (default true) and `auto_rollback_s` (default 120, 0 to
600) mean nothing for a package that is not installed yet. The action
answers **success** and **message** like an install; a wrong argument
(`auto_rollback_s: 900`) and an unknown package are errors.

What the broker does, in this order:

1. **Unpack and check** the new version beside the old one (section 4,
   steps 1–2). Nothing runs it yet.
2. **Rights.** Grants and network entries the new version asks for and a
   link does not have are listed, and nothing is installed, unless
   `accept: true`. With it, each link gets them: grants as *Grant access*
   does, network entries added to the link's `net` param (a link then
   starts again instead of a hot start). They stay with the link after a
   rollback: remove them by hand if you do not want them.
3. **Store format.** If the new version does not read the installed
   `state` (section 6), the update changes the store format: with
   `restore_point: false` it is refused.
4. **Restore points**, before anything stops. For every link of the
   package: its key list (`~meta?view=keys` of its root, as a reader without
   a token sees it) and, with `restore_point`, a link backup without
   history and without the package ([backups.md](backups.md) §3): the
   link's definition, its secrets and its private data
   (`<data_dir>/links/<id>/data`: runtime edits of a driver, a portable
   app's store) as `<data_dir>/restore/<id>/<UTC>.wyrm-link`, with
   `<UTC>.meta` (the key list) beside it. The file is sealed for this
   broker with a key from `secrets.key`: it needs no passphrase and no
   `backups.export_secrets`, and opens only on this broker (or one with its
   key bundle). Scratch (`uploads/`, `tmp`, `*.tmp`) is left out. The link
   still runs and owns that directory, so the broker follows no symlink in
   it: every entry is opened once without following links and sealed from
   that handle; symlinks, sockets and FIFOs are skipped and counted in the
   audit record, and an entry swapped for a symlink while it is copied ends
   the update with nothing changed. A rollback builds a new directory and
   swaps it in, never through a symlink. A failure here ends the update
   with nothing changed.
5. **Install.** The new version goes to
   `<data_dir>/packages/<name>/<version>/`; the old directory **stays**, and
   the registry keeps it as `previous` until `keep_until`
   (`packages.keep_previous_days`, default 7, 1 to 365). One previous
   version is kept: the one before it is deleted.
6. **Restart** every link of the package (hot start for an app component),
   and answer. The message ends with `the links are being checked …`.
7. **Health check**, in the background; `last_update.result` is `checking`
   and its counts move while it runs. Every link must answer and have every
   key it had. `kept`, `new` and `gone` count the keys (as `<link>/<path>`;
   `new_keys` and `gone_keys` hold the first 200 of each). It ends when:
   - every link is back with every key and that has not changed for 3 s
     (12 s after a hot start, whose old nodes are swept after 10 s):
     `result: ok`;
   - `auto_rollback_s` is over and a key is `gone` or a link did not come
     back: the broker **rolls back by itself** (`result: rolled_back`,
     `reason` says which link and how many nodes; audit `update_rollback`);
   - `auto_rollback_s: 0`: nothing is rolled back. The report is made when
     every link answers and its keys have not changed for 3 s: `ok`, with
     `gone` and a `reason` when keys are missing. A link that does not
     answer in 120 s makes it `failed`; the new version stays.

   When an accepted right was not applied to a link, the update did not go well,
   also when every link answers: it is rolled back, or with `auto_rollback_s: 0` it is
   `failed`, and `reason` names the right. Not so for the network entries of a link of
   `wyrmd.json5`: the file has them, so add them there. An update that has network
   entries for a link whose params cannot be read is refused before anything stops.

While the check runs, the package and its links are the check's: another
install of the package, a new link on it (`links ▸ install` too),
`sys/packages/<name>` ▸ Remove and a link's Start, Stop, Remove, Update,
Grant and Accept grants answer `busy`. `log_level` of a process link does too, since the
process restarts for it; that of any other link can be changed during the check (steps 1–6
refuse it). A new link by the name of a driver
holds its packages in the same way until a link in the broker has started, or until the
start of a process link is asked for, and is `busy` while a
backup copies the data of another link of the package. A rebuild of the router (another link was
installed, a grant changed) does not wait for the check and is not held up
by it: the check steps aside and goes on with the new router, with the time
it had left (at least 30 s). The rebuild does wait for steps 1–6 and for a
rollback. If the broker process ends during the check, the next start closes
the report as `failed` and the new version stays; roll back by hand if needed.

A link that was stopped before the update, or has more keys than one read
returns (10 000), has no key list: the check only waits for it to answer.
Nodes a reader without a token cannot see (restricted subtrees) are not
counted. The rule is strict: a node that goes away by itself during the
check (an ad hoc query whose time is up) counts as `gone`. For a link with
such nodes, update with `auto_rollback_s: 0` and read the report.

### Roll back

`sys/packages/<name>` ▸ **Roll back** `{to}` brings `previous` back, until
`keep_until`. `to` defaults to the kept version; no other can be named.

1. Every link of the package stops.
2. The registry names the kept version again (from its kept directory).
3. Each link's private data is replaced, as a whole, by its newest restore
   point taken at or before that update, and the link's secrets are set as
   they were then (the ones the broker makes for a link stay). A link without one keeps its data
   and the message says so; when the update changed the store format, a
   link without one refuses the rollback (the old version could not read
   the data).
4. The links start; the directory of the version that was rolled back is
   deleted.
5. `last_update` becomes `{from, to}` of the update that was undone, with
   `result: rolled_back`, `reason` (`rolled back by <who>`) and its counts.
   Nothing is kept after a rollback: `previous` is empty.

A driver component names the params of a connection that are addresses
(ADR 0086). When the kept version names others than the present one, or has
other defaults for them, Roll back shows them and changes nothing until it is
asked again with `accept: true`: a text that is entered there now becomes an
address the link may send to.

During the health check, Roll back stops the check, which then rolls back
(`reason: stopped by <who>`).

Audit records: `package_update` (start, and the end with the counts),
`restore_point` (per link), `update_rollback` (with the reason and the links
whose data was restored), beside `package_install`.

### What is not kept

- Restore points are pruned after `packages.keep_previous_days`, with the
  previous version. A removed link loses its restore points.
- A rollback takes the link's private data and secrets from a restore
  point, not its params or grants (`sys/links/<id>` ▸ History and Rollback
  keep the params). The file holds the link's definition too: **Install
  Link ▸** *from Backup* on this broker takes a restore point as any link
  backup ([backups.md](backups.md) §3).
- A warm standby (docs/operations.md) does not copy `<data_dir>/restore`:
  after a takeover a rollback has the kept version and no data to restore.
- A link replaced by *from Backup* gets a restore point first, listed and
  pruned with the ones of updates.

## 6. Package format

A package is a zip with `wyrm-link.json` at its root.

```json
{
  "name": "example-link",
  "version": "1.0.0",
  "description": "Example process link: the mockdev driver as its own binary",
  "wyrm_link": 1,
  "kind": "process",
  "entries": {
    "macos-aarch64": "bin/macos-aarch64/wyrm-example-link",
    "linux-x86_64": "bin/linux-x86_64/wyrm-example-link",
    "linux-aarch64": "bin/linux-aarch64/wyrm-example-link"
  },
  "args": []
}
```

```json
{
  "name": "register",
  "version": "1.0.0",
  "wyrm_link": 1,
  "kind": "wasm",
  "entry": "register.wasm"
}
```

| Field | Required | Meaning |
|---|---|---|
| `name` | yes | Package name: a key segment (as a link id). |
| `version` | yes | 1–32 of `A–Z a–z 0–9 . _ - +`, not starting with `.`. |
| `description` | no | Shown under `sys/packages/<name>`. |
| `wyrm_link` | yes | The link protocol version the package was built for (`LINK_PROTOCOL` in `wyrm-link-sdk`; now `1`). Another value is refused. |
| `kind` | yes | `process` or `wasm`. |
| `entries` | `process` | Executable per host, as `<os>-<arch>`: `linux-x86_64`, `linux-aarch64`, `linux-armv7`, `linux-armv6`, `macos-aarch64`, `macos-x86_64`. 32-bit ARM names its level: `armv7-unknown-linux-musleabihf` is `linux-armv7`, `arm-unknown-linux-musleabihf` (ARMv6) is `linux-armv6`. A broker takes the entry of the target it was built for. One zip can carry several hosts. A package packed on 32-bit ARM before 2026-11-27 without `--target` names its entry `linux-arm`, which no broker takes now (`no entry for this host (linux-armv7)`): pack it again with `wyr link pack --target armv7-unknown-linux-musleabihf` (or `arm-unknown-linux-musleabihf` for ARMv6). |
| `args` | no | Arguments for the executable. |
| `requester` | no | Grants the package asks for: `[{"path": "wy/{site}/downstream/mock", "level": "read"}]` (section 10). Name a link or flow: a whole `wy/{site}/downstream` or `wy/{site}/dataflows` is refused. |
| `entry` | `wasm` | The component file. |
| `world` | no | `wasm`: `app`, `driver` or `point`, an app world with its version: `wyrm:app@0.1.0` to `wyrm:app@0.4.0` (`wyr link pack` writes the version), or `wyrm:driver@0.1.0`, a driver of the framework (ADR 0086). Informational: the broker reads the world (and an app's version) from the component and refuses a package whose `world` says otherwise; plain `app` takes any version. |
| `capabilities` | no | A portable app (`wasm` app component or `process`): `{"net": ["10.0.5.0/24:502"], "store_mb": 4, "memory_mb": 64, "call_ms": 2000, "serial": 1}` (section 9). |
| `host` | no | `process` only: what the link needs of the host (ADR 0085): `{"serial_ports": true, "listen": true, "paths_param": "allowed_roots"}`. `serial_ports`: the ports in `/dev`; `listen`: binding a TCP port; `paths_param`: the link parameter that lists directories to read and write, one absolute path a line. The installer sees it and accepts it. See "What the process reaches" in section 7. |
| `state` | no | The format of the link's private data (its store, its saved tree) that this version writes: an integer from 1, default 1. Raise it when an older version could not read what this one writes. |
| `reads_state` | no | The formats this version reads (and moves to `state`): 1 to 32 integers, default `[state]`. It must hold the package's own `state`. |

`state` and `reads_state` tell the broker whether an update changes the
store format (section 5a): it does when the new version's `reads_state`
does not hold the installed version's `state`. A version that writes format
3 and migrates from 2 says `"state": 3, "reads_state": [2, 3]`; updating
from a version of state 1 to it changes the format, from state 2 it does
not. A package that names neither is state 1 and reads 1. The broker never
reads a link's data: the numbers are the package author's word.

Unknown fields are refused, so a typo does not pass silently.

## 7. Build a process package

A process package is a binary built on `wyrm-link-sdk` (feature
`process`). Its whole `main` is one call: `process::main` sets up the logs
(`RUST_LOG`), applies the supervisor's limits before the runtime, and runs
`process::run`. See `examples/links/responder` or `links/modbus`:

```rust
fn main() -> std::process::ExitCode {
    wyrm_link_sdk::process::main::<Framework<MyDriver>>()
}
```

The links in `links/` ship this way too: `modbus`, `mqtt` and `mockdev`
(`links/mock`) build their package binaries with the feature `process`.

The broker starts it with a cleared environment (only `RUST_LOG`,
`RUST_BACKTRACE`, `TZ`, `LANG`, `LC_ALL`, `PATH` are kept) plus:

| Variable | Value |
|---|---|
| `WYRM_SITE`, `WYRM_LINK_ID` | Site and link id. |
| `WYRM_ENDPOINT` | The broker's `tls/` listener on loopback. A link started by hand (an external link, a package on another host) may list several endpoints, comma-separated, in the order to try: `tls/10.0.0.1:7448,tls/10.0.0.2:7448` (a site with a standby broker, ADR 0036). One session per endpoint: the link connects to the first that answers, and serves it only when the site's broker is there (the liveliness token `wy/<site>/sys/broker`); a router without it, or whose broker has been gone for `WYRM_BROKER_WAIT_S`, is left for the next endpoint. A broker whose term (`hello`, ADR 0036) is lower than one the link served is passed over too, at most once per endpoint in a row. |
| `WYRM_BROKER_WAIT_S` | With several endpoints: seconds a router without the site's broker is kept before the next endpoint (15 by default). |
| `WYRM_CA`, `WYRM_CERT`, `WYRM_KEY` | mTLS files: broker CA, the link's certificate (CN = link id) and key. All paths are absolute. |
| `WYRM_TOKEN_FILE` | The link token for `hello`. |
| `WYRM_DATA_DIR` | The link's private directory (`<data_dir>/links/<id>/data`, mode 0700); also its working directory. |
| `TMPDIR` | `<data_dir>/links/<id>/tmp`, emptied before each start, in no backup. |
| `WYRM_PARENT_PID` | The broker; the link exits when it is gone. |
| `WYRM_LIMIT_MEMORY_MB`, `WYRM_LIMIT_OPEN_FILES` | Limits the binary applies to itself (`link_limits` in `wyrmd.json5`). |

`process::run` connects, says `hello` (and gets its params, secrets and
trusted keys), then serves the tree. The supervisor restarts a crashed link
with backoff, at most `max_restarts` times (10 by default).

When the broker goes away (a restart, or the router rebuild after an ACL
change: a grant, a new link) the link keeps its tree and trusts no key until
the broker is back and has answered a new `hello`: usually about a second
for a rebuild. A request with a token gets `busy` with "try again" in that
time (spec 04 0.2.50): the token is not judged, the request is not run, and
the caller sends it again. Requests without a token are served as before.

Process mode needs a `tls/` listener in `wyrmd.json5`.

### What the process reaches (ADR 0085)

On Linux with Landlock the broker holds each process link to its own files.
What is not in this list is refused with "permission denied":

- read and execute: the directory of its package, `/usr`, `/lib`, `/lib64`, `/bin`;
- read, write, make, rename and remove: `WYRM_DATA_DIR` and `TMPDIR`. No
  symbolic links, sockets or FIFOs there, and nothing there is executed;
- read: its certificate, key and token, the system's TLS roots, name resolution
  and time zone files, `/proc`;
- what `host` of the manifest asks for and the installer accepted.

Outgoing connections and UDP are not limited; binding a TCP port needs
`listen`. A program that the link starts is held to the same. So bring
everything the link runs in the package. An operator can add directories for
one link in `link_isolation.extra` (`docs/operations.md`). `sys/links/<id>/isolation`
says how the link is held, what it was granted and what waits.

Test your link on a kernel with Landlock before you publish it: elsewhere
(macOS, some boards) nothing is refused and a missing grant does not show.

### Pack it with `wyr link pack` (ADR 0021)

Describe the package in the crate's `Cargo.toml`; `wyrm-link.json` is
generated from it and from the crate's version and description:

```toml
[package.metadata.wyrm-link]
name = "recorder"                 # default: the crate name
description = "Records …"         # default: the crate's description
features = ["bin"]                # Cargo features to build with
bin = "wyrm-example-recorder"     # default: the crate's only binary
args = []
requester = [{ path = "wy/{site}/downstream/mock", level = "read" }]
host = { serial_ports = true }    # default: nothing (section 6)
state = 2                         # default 1 (section 6)
reads_state = [1, 2]              # default [state]
```

```sh
wyr link pack --manifest-path links/acme/Cargo.toml                  # this host
wyr link pack --manifest-path links/acme/Cargo.toml \
  --target x86_64-unknown-linux-musl --target aarch64-unknown-linux-musl
wyr link pack --manifest-path links/acme/Cargo.toml --zig \
  --target armv7-unknown-linux-musleabihf                            # cargo-zigbuild and zig on PATH
wyr link pack --component register.wasm --name register --version 1.0.0
```

Each build is one zip, `<name>-<version>-<host>.zip`, in
`<target dir>/wyrm-link` (or `--out`); the same input gives the same bytes.
Unknown fields in the section are refused. `--no-build` packs the binaries
built before; `--name` packs the crate under another package name.
`--licenses <dir>` puts every file of the directory into each package of a
binary as `licenses/<name>`: a binary linked statically with glibc carries
the notice of that glibc (`packaging/licenses/glibc-notice.sh <target>
<dir>` writes it on the host that links the binary; ADR 0055).
`wyr repo build --licenses` does the same for the official packages. The
format lives in `wyrm-link-sdk` (feature `package`): the broker checks a
package with the same code that `wyr` writes it with.

## 8. WASM links

A WASM link is the framework driver `wasm` running a component of the WIT
world `wyrm:link/driver` (`crates/wyrm-wasm-host/wit/link/point.wit`):

```wit
interface tcp {
  connect: func(addr: string, port: u16, timeout-ms: u32) -> result<u32, string>;
  send: func(conn: u32, data: list<u8>) -> result<_, string>;
  recv: func(conn: u32, max: u32, timeout-ms: u32) -> result<list<u8>, string>;
  close: func(conn: u32);
}

world driver {
  import tcp;
  export init: func(config: list<u8>) -> result<_, string>;
  export read: func(point: list<u8>) -> result<list<u8>, string>;
  export write: func(point: list<u8>, value: list<u8>) -> result<_, string>;
}
```

A component of the world `wyrm:link/point` (the same exports, no import)
runs too. Any other import is refused when the component loads.

**Parameters** (edit them with the connection's, device's and point's
*Edit* and *Add* actions):

| Level | Parameter | Meaning |
|---|---|---|
| Connection | Package (`component`) | The WASM package that runs (set by the install). |
| Connection | Network (`net`) | Where the component may connect, see below. Empty: no network. |
| Connection | Config (`config`) | JSON, given to `init` as CBOR. |
| Connection | Call ms (`call_ms`) | Time of one call, network included: 2000 by default, 10–10000. |
| Device | Note | Devices only group points (no ping). |
| Point | Type (`value`) | `number` (default), `bool`, `text` or `any`: the value type the app shows and sends on `set`. |
| Point | Point config (`cfg`) | JSON, given to `read` and `write` as CBOR. |
| Point | Poll s, Writable, Unit | How often the point is read; whether `set` is allowed; its unit. |

`read` answers with the `~val` payload `{0: v, 1: q, 2: t}` or a bare CBOR
value. A `write` is not shown at once: the next read shows the result.

**The network list.** Entries `<ip>/<prefix>:<port>` or `<ip>:<port>`,
separated by commas or spaces: `10.0.5.0/24:502, 192.168.1.20:1502,
[fd00::]/64:502`.

- A WASM driver (`wyrm:link/tcp`): IP literals only, in the list and in `connect`.
- A portable app (ADR 0026; native and process forms, and WASM components of world
  `wyrm:app@0.3.0`, ADR 0030) may also name hosts: `db.example.com:5432`, `*.example.com:443`, in `tcp_connect`,
  `tls_connect`, and `tls_upgrade` (TLS on an open connection, as PostgreSQL's and MySQL's
  `SSLRequest`). The host resolves the name and connects only to an address that an IP entry
  allows, or to a public address when the name is listed: a listed name never reaches
  loopback, link-local, metadata or private addresses (`10/8`, `172.16/12`, `192.168/16`,
  `100.64/10`, `fc00::/7`) by itself. A database on the LAN needs its address or range as an
  IP entry too (`db.lan:5432, 10.0.5.0/24:5432`): whoever answers for a name in DNS could
  otherwise point the link at any host of the LAN (security review NET-1).
- UDP has entries of its own, for a portable app only (below). A TCP entry never opens UDP.
- `connect` passes when the address is inside an entry and the port is that
  entry's port.
- Loopback, link-local (also `169.254.169.254`), multicast, broadcast,
  `0.0.0.0/8`, cloud metadata and IPv6 addresses that carry an IPv4 address
  (NAT64, 6to4, IPv4-compatible) pass only an entry of their own class:
  `0.0.0.0/0` does not reach the broker itself. Private ranges (`10/8`,
  `172.16/12`, `192.168/16`, `fd00::/8`) are ordinary for IP entries; a host name
  entry does not reach them (above).
- Only users with `config` can change the list.

**UDP entries** (ADR 0086; a portable app, WASM components of world `wyrm:app@0.4.0`):

| Entry | Allows |
|---|---|
| `udp:10.0.5.0/24:161` | send to these addresses on this port; receive from these addresses, from any port |
| `udp:ntp.example.com:123` | the same for the public addresses of a name (`udp_resolve`) |
| `udp:224.0.23.12:3671` | send to a group and join it. Its members send from their own addresses: add their subnet too |
| `udp:bind:47808` | bind this local port. A free port (0) needs no entry |
| `udp:broadcast:47808` | send to `255.255.255.255`, or to a broadcast address inside an entry, on this port |

A datagram from an address that no entry holds is dropped, and `udp_dropped` on the root of the
link counts it. The classes above (loopback, multicast, …) hold for UDP as well.

**Limits per call:** the call time (`call_ms`, also caps every network wait),
100 M fuel, 16 MiB memory, at most 4 open connections, 64 KiB per `send` and
per `recv`. Past a limit the call fails, the instance is dropped with its
connections, and the next call starts a new one.

**Not available to a driver component** (`wyrm:link/driver`): TLS, DNS,
UDP, serial ports, files, clocks, random numbers, other processes. The
component implements its protocol itself (for example Modbus TCP framing).
A portable app (section 9) gets more from its host.

**Building a component.** Any toolchain that produces a component for the
world above works (for example Rust with `wit-bindgen` and `wasm-tools
component new`). The example components in `examples/packages` are written
by hand in the component text format. For a new link, a portable link
(section 9) is simpler: `wyr new link --app` scaffolds it and `wyr link
pack` builds its component.

## 9. Portable links

A **portable link** (ADR 0023) is one Rust source, an `App` from
`wyrm-link-api`, that runs in three modes with the same behaviour:

| Mode | How | Built with |
|---|---|---|
| Embedded | `wyrm_link_portable::Portable<App>`, compiled into a broker | the crate as a dependency |
| Process | `wyrm_link_sdk::process::main::<Portable<App>>()`, supervised | `--features process` |
| WASM | a component of the world `wyrm:app` on the driver `app` | `--features wasm`, `wasm32-unknown-unknown` |

The app declares its nodes and actions in `start`, answers `on_set` and
`on_invoke`, and keeps its state in the host: the tree and a sealed store
in the link's data directory. The host restarts a crashed instance with
backoff; the store stays. `wyrm-link-guest` (`export!`) makes the WASM
glue for the world `wyrm:app@0.4.0` (`crates/wyrm-wasm-host/wit/app4/app.wit`).

**What a WASM app may call** (the import `wyrm:app/host`, and from 0.4.0 the interfaces `clock`, `udp`
and `serial` of `wyrm:io`; no WASI):

| World | Adds |
|---|---|
| `wyrm:app@0.1.0` (`wit/app`, frozen) | the tree (`declare-node`, `declare-action`, `remove-node`, `update`), the clock, timers, the store, `subscribe`, `set`, `invoke`, plain TCP (`tcp-connect`, `tcp-send`, `tcp-recv`, `tcp-close`), `log` |
| `wyrm:app@0.2.0` (`wit/app2`, frozen) | `list` and the export `on-list` (ADR 0025); `subscribe` of `<prefix>/**` |
| `wyrm:app@0.3.0` (`wit/app3`, frozen) | `tls-connect`, `tls-upgrade` (TLS within `net`, the certificate verified against the system roots or a given CA; the keys stay in the host) and `random-bytes` (at most 1024 bytes per call, from the OS) (ADR 0030) |
| `wyrm:app@0.4.0` (`wit/app4`) | datagrams (`wyrm:io/udp`), serial ports (`wyrm:io/serial`), a monotonic clock, `watch` with the export `on-ready`; `on-check` (`~act/<a>?check`); `on-values` in place of `on-value`, up to `max-values` in one call (ADR 0086) |

A broker runs all four; one up to 0.4.3 does not run 0.4.0. The calls go to the same host code as the native
and process forms, under the same `net` list, call time and bounds; a
capability not granted fails with `permission_denied`. A package needs
`wyrm:app@0.3.0` for TLS (a history sync link to a cloud database, for
example): one built for 0.2.0 still runs, but answers `not_supported` to
TLS and gets no random bytes. Rebuild it with `wyr link pack`.

**Datagrams and serial ports** (ADR 0086). An app says that it uses them, else its component does not
import them and each call answers `not_supported`:

```rust
impl App for Meter {
    const UDP: bool = true;      // needs `udp:` entries in `net`
    const SERIAL: bool = true;   // needs `serial` in the capabilities
    …
}
```

- `udp_bind`, `udp_send`, `udp_recv` (one datagram, `truncated` when it was longer than asked),
  `udp_join`, `udp_multicast`, `udp_route`, `udp_resolve`.
- `serial_open(name, settings)`: the name is the one a person gave to the port. The host keeps the times
  of the line: the silence before a request (`quiet_us`), RTS of an RS-485 adapter with the time before
  and after, the echo, and the end of a frame by silence (`gap_us` of `serial_recv`). A USB adapter
  delays characters by milliseconds: compute the length of an answer where the protocol allows it.
- `const VALUES: usize`: how many values one `on_values` takes (1 by default, at most 256). They share the
  time of the call, so leave it at 1 when each value waits for the network.
- `echo` in the settings: only for an adapter that echoes. A whole echo is dropped, a part is not.
- `watch(handle)`: one `on_ready(handle)` when something is there. Read with a timeout of 0 until nothing
  is left, then watch again.
- At most 4 handles are open together (connections, sockets and ports), 2 of them serial ports.
- A check (`on_check`) has no network and no port.

**The reference link** is `examples/links/portable` (`wyrm-example-portable`,
app `Echo`). `wyrmd` runs it embedded as the driver `portable-echo`;
`examples/packages/build.sh` packs it twice from the same crate:

```sh
wyr link pack --manifest-path examples/links/portable/Cargo.toml            # portable-echo-1.0.0.zip (wasm)
wyr link pack --manifest-path examples/links/portable/Cargo.toml \
  --kind process --name portable-echo-process                                # portable-echo-process-1.0.0-<os>-<arch>.zip
```

`--name` gives the process form its own package name: a broker keeps one
package per name. The e2e test `one_app_three_modes` runs one scenario on
the three modes and compares the results.

**Cost of the modes** (`cargo bench -p wyrm-link-portable --bench roundtrip`,
Apple M4 Max, release): one event round trip through the engine is about
0.1 µs native and 1.4 µs WASM; a WASM instance starts again after a trap in
20–30 µs (median; the backoff of 1 s, ×2, comes on top); one instance of the
example has 1.1 MiB of linear memory, about 70 KiB of it resident.

**Start a crate:**

```sh
wyr new link acme --app        # links/acme: lib (the App), src/bin, tests
cargo test -p wyrm-link-acme   # the app on the native adapter
```

The crate has `crate-type = ["cdylib", "rlib"]`, the features `process`
and `wasm`, and this section in its `Cargo.toml`:

```toml
[package.metadata.wyrm-link]
name = "acme"
kind = "wasm"                      # `wyr link pack --kind process` overrides
features = ["process"]             # features of a process build
capabilities = { net = ["10.0.5.0/24:502"], store_mb = 4, memory_mb = 64, call_ms = 2000 }
requester = [{ path = "wy/{site}/downstream/mock", level = "read" }]
```

**Pack it:**

```sh
wyr link pack --manifest-path links/acme/Cargo.toml    # acme-<version>.zip
```

For `kind = "wasm"`, `wyr link pack`:
1. runs `cargo build --release --lib --target wasm32-unknown-unknown
   --features wasm` (`strip = true` is fine: it keeps the component type,
   a custom section of the module);
2. makes the module a component in-process (`wit-component`) and checks
   that its world is `app` or `wyrm:driver`;
3. writes one zip for every host, `<name>-<version>.zip`, with
   `world: "wyrm:app@0.4.0"` (the version the component was built for) and
   the `capabilities` in `wyrm-link.json`.

Add the target first: `rustup target add wasm32-unknown-unknown`.

**Capabilities**, granted at install (*Install Link ▸ from Zip*, *Url*,
*Git* or *Repository*). The install result lists them, for example
`capabilities net none, store 1 MiB, memory 64 MiB, call 2000 ms`. They
become the link's params:

| Capability | Default | Bounds | Meaning |
|---|---|---|---|
| `net` | none | entries as in section 8 | Where the app may connect (`tcp_connect`, `tls_connect`). |
| `store_mb` | 1 | 0–64 | Size of the store; 0 refuses every write. |
| `memory_mb` | 64 | 1–512 | Linear memory of one instance (all its memories together). |
| `call_ms` | 2000 | 1–10000 | Time of one call (also caps network waits). |
| `serial` | 0 | 0–2 | How many serial ports the app asks for. A package cannot name one. |

**Serial ports.** After the install the link has the param `serial`, empty. A person with `config` writes
`<name>=<path>` pairs into it, for example `meter=/dev/serial/by-id/usb-FTDI_FT232R-if00-port0`. The app
opens the port by the name (its documentation says which) and is not told the path. A port without a
path is not granted. Only names of serial devices are taken (`/dev/ttyUSB*`, `/dev/ttyS*`, `/dev/cu.*`,
`/dev/serial/by-id/*`, `/dev/serial/by-path/*`, `COMn`, …), also after symbolic links are followed. The
operating system must allow it too: on many Linux systems the user of the broker must be in the group
`dialout`, and a container must get the device. A component that uses serial ports is refused at the
install when its manifest does not ask for one.

A `process` package that uses serial ports asks twice: `capabilities.serial` is the number of ports the
app may open by name, and `host.serial_ports` (section 7) lets its process reach `/dev` at all. With the
first alone, `serial_open` fails on a broker that isolates process links. A component needs no `host`: the
broker opens the port for it.

The install result and the `package_install` audit record list the
capabilities and the `requester` grants. A `process` package of the same
app may carry the same `capabilities` (`wyr link pack --kind process`
keeps them): they become its params too, without `component`.

`requester` grants (section 10) apply as for a process package. Later
changes go the usual ways: grants with Grant Access, the others with the
link's `update` (params) or `rollback`. The broker checks the new params
with the driver the link runs on (`app` for an app component); it does not
check a process package's params: its binary parses them when it starts.

An upgrade (a new version of the package) keeps the params of the links on
it. A running app link gets the new code in place (**hot start**): the
link is not stopped and its tree stays, the old instance's `stop` runs (at
most 2 s), requests in flight get `busy`, and the new code starts at once
on the same store (audit op `hot_start`). *Install Link ▸ from WASM* with
an app component installs it with the default capabilities.

**Bounds of the store:** each entry counts its key and value rounded up to
4 KiB, and at least 4 KiB (a 1 MiB store holds at most 256 entries); at
most 10 000 keys; a key is 1 to 256 bytes. Over a bound, `store_put` fails
with `resource_exhausted`. A write that does not grow the store passes even
over a smaller `store_mb`.

**Call time:** a `set` or `invoke` of a portable link may take `call_ms`;
the broker waits at least `call_ms` + 1 s (and at least 5 s) before it
answers `timeout`. A request that was answered `timeout` while it waited in
the queue is not run, and one that waited in the link's queue so long that
`call_ms` more would pass that bound gets `timeout` at once instead of
running. A
caller's own timeout must be longer than the app's `call_ms` + 1 s: the
`wyrm-client` waits 10 s by default (`DEFAULT_TIMEOUT`), so with `call_ms` above 9000 give the
caller a longer timeout, or it sees `timeout` for a call that still runs.

The broker tells the world from the component's exports: an `app`
component runs on the driver `app`; a `driver` or `point` component on the
framework `wasm` driver (section 8). A component of world `wyrm:driver@0.1.0`
is a driver of the framework itself (ADR 0086, `wyrm_link_guest::export_driver!`):
it runs on the driver `driver`, its connections, devices and points come from its
own Add actions, and it takes `net`, `serial`, `memory_mb` and `call_ms` but no
`store_mb`. What it opens stands behind it: TCP connections, UDP and serial ports
(`export_driver!(MyDriver, tcp, serial)`; one with `serial` has it in its capabilities too). It does not listen
for TCP.

**Where a driver component may connect and send.** Two things open an address to it, each for one transport:

- an entry of the link's param `net` (`<address>:<port>` for TCP, `udp:…` for datagrams, section 8);
- an address that a person enters in a connection, in a param that the driver marks
  (`#[param(reach = "tcp", port = "port")]`, or `default_port = 502` for `host[:port]`; `"udp"` for
  datagrams). The install
  says which params these are, and a new link needs **Accept Requested Rights** for them. The default of the param opens nothing, also after
  an update with another default: the link keeps no text that is a default, and gets that of the new version.
  Loopback,
  link-local, multicast and broadcast addresses need an entry of `net` as well.

An address that came with an import (▸ Import, or an import action of the driver) opens nothing
until somebody enters it with ▸ Edit. Until then the connection is `failed` and says so.
A datagram from anybody else is dropped; `attr.udp_dropped` of the link's root counts them.

**Which serial port a driver component may open.** A connection has one port at most: the one whose path
a person enters in it, in a param that the driver marks with `#[param(reach = "serial")]`. The rules are
those of an address: the install names these params and a new link needs **Accept Requested Rights** for
them, a default opens nothing, and a path that came with an
import opens nothing until somebody enters it with ▸ Edit. In place of that edit the path may stand in the
link's param `serial` (`<name>=<path>`). Only names of serial devices are taken (section 9, "Serial ports"),
before and after symbolic links are followed. The component names the port by that path and by no other, and
the choices of the field are the serial devices of this host.

**Two forms of one driver.** A driver crate may ship as a process package and as a component
(`snmp` and `snmp-wasm`, `mbus` and `mbus-wasm`, `bacnet` and `bacnet-wasm`,
`enip` and `enip-wasm`, `s7` and `s7-wasm`). The crate stays `kind = "process"` and names its component:

```toml
[package.metadata.wyrm-link.wasm]
name = "snmp-wasm"
default-features = false   # its default features are the native form
# only what it needs beside the addresses of its connections: `serial = 1` for serial ports,
# `net` for entries that are the same on every site (`udp:bind:47808` of BACnet)
capabilities = { serial = 1 }
```

`wyr link pack --kind wasm` builds it. `sys/links/<id>` ▸ **Use package** `{package, accept?}`
puts a link on the other package, which must be installed: id, tree, passwords and grants stay. On
the way back the params of the component (`net`, `serial`, `memory_mb`, `call_ms`) go, and the move asks
for the network and, for a driver with serial ports, for those of the whole host. A connection kind that only
the process has stays in the tree of a component with an error that names the package. Use the component on
64-bit boards; on ARMv7 it runs in an interpreter and costs several times the CPU.

An app's version comes from its import
`wyrm:app/host@<version>`. A manifest whose `world` is not the component's
(with a version: not its version), an app world version the broker does not
run, and capabilities on a driver or point component, are refused.

## 10. Requester links

A link that only serves its own branch is a **responder**. A link can also
read and command other links (a **requester**, as `isRequester` in DSA), or
do both. Give it **grants**, as a role has them:

| Level | The link can |
|---|---|
| `list` | list the nodes under the path (`~meta`) and see them come and go |
| `read` | also read and subscribe to their values (`~val`) and call `next` on a sink under the path (a history sync link reading a link's sink, ADR 0034) |
| `write` | also `set` them and invoke their actions |

- **Path:** `wy/{site}/downstream` (every link), `wy/{site}/downstream/<link>[/…]` (one
  link or a part of it), `wy/{site}/dataflows[/…]` (at most `read`), or
  `wy/{site}/storage[/…]` (the site's storage, ADR 0046: `read` anywhere in
  it, `write` only on a folder below it, `wy/{site}/storage/<folder>[/…]`,
  never on all of it). Plain segments only: no wildcards, no `~` suffixes,
  never `sys`. A grant covers the path and everything under it. `config` is
  for people only.
- **Storage:** a link with a grant there reads and writes those values as a
  flow does, e.g. a chat bot's buttons and `/set` on the points of
  `storage/<bot>/cmd` (grant `write` on `wy/{site}/storage/<bot>/cmd`, `read`
  on `wy/{site}/storage/<bot>`). The storage link trusts the link's
  requester key only under the grant's path.
- **Who grants:** a package asks in `wyrm-link.json` (`requester`, section
  6); every link installed from it gets these grants, and the install
  message lists them (`…; grant wy/{site}/downstream/mock read`). Change them with
  `sys/links/<id>` ▸ **Grant Access** `{path, level}` (`none` removes).
  `sys` ▸ Get Permissions lists them (source `link`), and `sys/links/<id>`
  shows them as attr `grants` (`{path, level}`) beside `net`, the hosts a
  portable link may reach (administrators read `sys`; the link's own `~meta`
  never shows them). Each change is in the audit journal (`link_grant`) and
  rebuilds the router.
- **How the link uses them:** with its own session, `ctx.client()`, and
  `wyrm_client::WyrmClient` over it. The router ACL lets the link's
  certificate reach the granted paths. For `set` and actions the client
  signs a `ptok` with the link's requester key, `LinkCtx::requester_key()`
  (the link secret `.requester_key`, made by the broker for a link with
  grants). Every link trusts that key up to the grant's level, only
  under its path and only with the subject `link:<id>`:

```rust
let key = ctx.requester_key().ok_or("no grants")?;
let tokens = SigningTokens::new(key, ctx.site()).subject(format!("link:{}", ctx.link()));
let client = WyrmClient::new(ctx.client().clone()).with_tokens(Arc::new(tokens));
client.set(&point, value).await?;
```

- **Embedded links** run on the broker's own session and bypass the router
  ACL, so they read every branch already. A grant gives them the requester
  key for `set` and actions.
- A requester key never opens `sys/**`, never deploys a flow, and never
  passes `config`.

`examples/links/requester` (a `read` grant) and `examples/links/both` (a
`write` grant) show both kinds; `examples/links/README.md` tells how to
install them.

### Streams and a slow consumer

`WyrmClient::list`, `subscribe`, `subscribe_reliable` and `invoke` return an
`EventStream`. A stream never holds up the Zenoh session, also when its
consumer stops reading: it keeps its own bounded buffer, and a full buffer
follows the policy of its kind. `EventStream::dropped()` counts what the
stream did not deliver; it stays 0 while the consumer keeps up.

| Stream | When the consumer is behind |
|---|---|
| `subscribe` (`~val`) | Every sample, in arrival order, while at most `VALUE_BUFFER` (4096) wait: a consumer that is a little behind loses nothing. Only one more switches the stream to overflow mode until the consumer has taken what waits: one pending value per key, a newer `t` replaces an older one (values are state), and the replaced values count. After the stall the consumer gets the queued samples, then the latest value, quality and time of every key, in time order per key. At most `MAX_PENDING_KEYS` (4096) keys wait: a sample of one more key is dropped and counted, and when the consumer has taken what waits, the stream reads the stored values again, so that key still gets its newest stored value. If more than 4096 keys wait again after `MAX_RESYNCS` (3) such reads in a row, without the consumer catching up in between, the stream ends with `resource_exhausted` ("consumer too slow"). |
| `subscribe_reliable` (QoS 2/3) | A queue of `RELIABLE_BUFFER` (4096) samples; the oldest beyond it is dropped and counted. |
| `list` (`~meta`, liveliness) | Up to `LIST_BUFFER` (1024) events are held. One more discards them (counted), and the stream reads the children again and sends `Refreshed`, so the consumer's view is whole again. If the owner is gone, it sends `Disconnected(None)` and lists again when the owner is back. |
| `invoke` (a stream action) | Up to `INVOKE_BUFFER` (1024) replies are held. One more ends the stream: the held replies, then `resource_exhausted` ("consumer too slow"). Results are never dropped one by one. |

`subscribe` still subscribes before it reads the stored values (no lost
update), and per key it never hands out a sample as old as or older than
one it already gave. One stream hands out at most `MAX_STREAM_KEYS`
(16 384) distinct keys, gateway subscriptions included; one more ends it
with `resource_exhausted` ("the pattern matches more than 16384 keys"):
subscribe narrower patterns. `EventStream::error()` tells, after the
stream ended, which limit ended it; the gateway sends it to the
WebSocket as the stream's error frame instead of `closed`.
`subscribe_filtered(pattern, keep)` drops the keys
`keep` refuses before they take room; the gateway passes the user's read
grants, so a point the user may not read uses no memory. A consumer
that must see every sample (a historian with All Data logging, a flow
counter) gets every sample unless more than 4096 wait; only then are
intermediate samples lost, counted in `dropped()`; before this rule it
stopped the session instead. The gateway forwards each stream to its WebSocket and
waits there for room, so a slow socket only slows its own streams.

A stream holds its buffer only while it lives: dropping it undeclares its
subscribers, cancels the query of an `invoke`, and frees the buffer at
once; Zenoh's later replies to that query are dropped on arrival.

**Name the site.** A key or pattern whose root or site segment is a
wildcard (`wy/**`, `wy/*/downstream/**`, `wy/$*x/…`, `**`) is refused at
once with `invalid_parameter` by `subscribe`, `subscribe_reliable`,
`list` and every read, `set` and `invoke` (issue #219). The router's ACL
lets a requester declare and query inside `wy/<site>/**` of the sites it
may reach, and Zenoh allows a declaration or a query only when one rule
includes the whole expression. Such a pattern reaches outside every rule,
so the router drops it and tells nobody: the stream would never give an
event or an error, and a read would answer as if nothing were stored. To
follow several sites, subscribe once per site (`wy/<site>/downstream/**`).

A pattern below the site but above the links (`wy/<site>/downstream/**`)
reaches the values of every link, process links too. A raw query of another
suffix with such a pattern (`wy/<site>/downstream/**/~meta`) does not reach
a process link: ask each link for its own branch, as `list` and `resolve` do.

A stream made by a client with `with_stored_reads` takes its turn for the
first stored read in a task of its own, ended with the stream: a stream
that is not polled holds no turn. `subscribe_filtered`'s `keep` runs
outside the stream's lock, on Zenoh's threads (the live subscriber's and
the stored read's at the same time), and also after the stream ended with
an error, until it is dropped. A `list` whose children are declared faster
than its snapshot is read reads it again, with a wait that grows from 1 ms
to 50 ms, until the parent's `rev` is quiet or the client's timeout is
over (`busy`, "children kept changing").

### A link that has just appeared

A link's liveliness token can arrive before queries to the link do. When a
router connects (a downstream broker, also after its rebuild), the router
above routes the new router's tokens about one routing-tree computation
before it routes queries to it (Zenoh 1.10.1 debounces that computation by
100 ms). In that gap every query toward it ends at once with no reply
(`docs/backlog.md` §6). `wyrm-client` follows these rules:

- A read under a link (`meta`, `children`, `resolve` of
  `wy/<site>/downstream/<link>/…`) that has no reply while the link's token
  is there is sent again after 25 ms, then 50, 100 and 200 ms, until it has
  an answer, the token is gone (`disconnected`), or the timeout is spent
  (`timeout`, 10 s by default, spec 05). This full timeout is only for a
  read that the caller asked for. A key without a link token gets two
  tries, so a key that no queryable serves still fails at once.
- A list of the links root (`wy/<site>/downstream`) lists a link only with
  the meta the link answered, in `Refreshed` and in `Added`. It never lists
  a link with an empty default meta because of a missing reply.
- A list never waits long for one link. It reads the root `~meta` of each
  link on a task of its own, all at once, and gives each read at most
  `LIST_READ_WINDOW` (1.5 s). The route gap is one tree computation, which
  Zenoh runs 100 ms after the last change, so a read in the gap answers well
  inside that window. The first `Refreshed` comes after at most one window,
  however many links are silent. An `Added` of one link never waits for
  another link.
- A link whose token is there but which gives no reply in its window is
  not listed yet. The list reads it again after 1 s, doubled up to 30 s,
  each read again in a window of 1.5 s, and sends `Added` when it answers.
  If its token goes first, the list sends nothing for it. `children` of the
  links root leaves such a link out.
- A link that answers the read with a refusal (`permission_denied`, a meta
  that does not decode) is listed with an empty meta: the link is there, and
  its name is all the reader may see.

A requester that reads a peer's own sections (`wy/<d>/sys`, `storage`,
`dataflows`) right after the peer connects has no link token to wait on.
Wait for `downstream/<d>/connected` (`docs/operations.md`, "Several sites")
before the first read.

## 11. Logs

- `sys/links/<id>` ▸ **Get Log** `{lines, level, filter}` shows the link's
  last lines: an embedded link's lines in the broker log (they carry its
  id), a process link's stdout and stderr (the last 2000 lines, also
  written to the broker's stderr). An external link logs on its own host.
- `sys/links/<id>/log_level`: `default` or a level. For an embedded link it
  sets the level of its lines alone; for a process link it sets its
  `RUST_LOG` and restarts it. Saved in the registry.
- The broker's own: `sys/log_level` and `sys` ▸ Get Log (filter by `link`
  to see one embedded link).
- A process package should log with `tracing-subscriber` (as the crates in
  `examples/links`): the level names in its lines become the level column.

## 12. Repository

A released broker reads the official repository (§12a). For another one set
`packages: { repository: "https://…/index.json" }` in `wyrmd.json5` (as
DSA's `linkRepositoryUrl`); an empty `""` turns it off. The index is a JSON array, one entry per
package (ADR 0021):

```json
[{ "name": "example-link", "version": "1.0.0", "description": "…",
   "assets": {
     "linux-aarch64": { "url": "example-link/1.0.0/example-link-1.0.0-linux-aarch64.zip", "sha256": "<64 hex>" },
     "macos-aarch64": { "url": "example-link/1.0.0/example-link-1.0.0-macos-aarch64.zip", "sha256": "<64 hex>" } } },
 { "name": "register", "version": "1.0.0",
   "url": "register/1.0.0/register-1.0.0.zip", "sha256": "<64 hex>" }]
```

A process package has a file per host in `assets`; the broker installs the
file of its own host and lists only packages built for it. A package that
runs on any host (WASM) has `url` and `sha256`. A `url` without a scheme is
relative to the index, so the repository directory can be copied or
mirrored as it is.

Make a repository with `wyr repo add`: it puts each zip in
`<repo>/<name>/<version>/` and updates `<repo>/index.json` (a new version
replaces the entry, the same version adds the zip's host). Serve the
directory over HTTPS.

```sh
wyr repo add target/wyrm-link/*.zip --repo /srv/wyrm-repo
```

The broker fetches the index in the background on every start and rebuild;
*from Repository* lists its packages when it arrives. A broker without the
network starts as usual: the field then says why the list is empty. A fetch
that fails is tried again after 5 s, then 10, 20, … up to every 5 min, so a
repository that comes up later is picked up without a restart; a fetched
index is read again every hour (a new release shows by itself). A failure
after a success keeps the index read last. Without
`packages.repository` the item is still in the menu and says how to set it.

An index may carry more fields than these (the official index does, §12a);
the broker ignores fields it does not know. `wyr repo add` and the official
index copy `state` and `reads_state` from a manifest that names them, so
`sys/packages/<name>/changes_state` is known before the zip is fetched (the
manifest in the zip decides at the update).

## 12a. Official links

`links/official.json` is the one list of the links this project releases
(ADR 0043): per link its `id`, `crate`, `title`, `summary`, `category`,
`version` (the crate's), `wyrm_link` (link protocol), `min_broker` and
`forms`: `builtin` (a driver of `wyrmd`), `wasm` (one package for every
host), `process` (one package per host of `hosts`: `linux-aarch64`,
`linux-armv6`, `linux-armv7`, `linux-x86_64`, `macos-aarch64`,
`macos-x86_64`; the Linux targets of another architecture than the runner's are
built with `wyr repo build --zig`, which runs `cargo zigbuild`). It holds no URLs and no hashes: CI adds
them when it publishes.

**Use it on a broker.** A released broker reads the official index without a
setting, since its links are packages (ADR 0083): at its start and then every
hour, or after 5 s to 5 min when a read failed. A development build with links
of its own reads it only when it is set, or when a link that is here lacks its
package. `repository: ""` turns every fetch off.

```json5
packages: { repository: "official" },
```

`"official"` is the index of the manifest this broker was built with,
`https://github.com/gencto/wyrm/releases/download/links-index/links-index.json`.
*Install Link ▸ from Repository* then lists the official packages built for
this host, and installs one after it checks its SHA-256. A site without
internet access uses a mirror (docs/operations.md, *Official links offline*).

**What a client reads.** The `~meta` of `wy/<site>/sys/links` has
`attr.catalog`: one map per built-in driver of this broker and per
repository package for this host, with `id` (`driver:<code>` or
`package:<code>`), `code`, `link`, `title`, `summary`, `category`,
`direction` (of the category, ADR 0056: `in` Equipment and Test, `out`
Platforms and History sync, `both` File stores and Messaging, `site` Apps;
`in` for no category or one this broker does not know), `version`, `form`
(`builtin`, `wasm`, `process`) and `official`. A driver's
version is the broker's, a package's is the index's. A driver's title comes
from the broker's own copy of the manifest, so built-in drivers have one
without the network. A package's title, summary and category come only from
its index entry. A package is `official: true` only when the repository is
the official index (`"official"`) and the broker's manifest lists that
package, form and version; a package of another repository with an official
name is `official: false`. WYRM Studio's *Add a link* reads this list.

**Change it.** A new official link or a new version is one edit of
`links/official.json` together with the crate's `Cargo.toml`.
`cargo test` fails when they disagree (`wyr` test
`official_manifest_matches_the_workspace`, `wyrmd` test
`official_builtin_forms_are_drivers_of_wyrmd`). Check it by hand:

```sh
wyr repo check                                   # the manifest against the workspace
wyr repo build --form wasm --out dist            # every wasm form
CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C target-feature=+crt-static" \
  wyr repo build --form process --target x86_64-unknown-linux-gnu --out dist   # static, ADR 0055
wyr repo index --zips dist --tag links-v2026.11.11 --out dist/links-index.json
```

`wyr repo index` refuses a zip that is not a listed form, of another
version, kind, protocol or host, and a form or host with no zip
(`--partial` allows the last one, for a local run). Without `--tag` or
`--base` the URLs are relative: the zips beside the index (a mirror).

**Release.** Push a tag `links-v<anything>`. The workflow
`packaging/links/release-workflow.yml` (copied to
`.github/workflows/`) builds every form on GitHub runners, signs the index in
the environment `wyrmd-release` (`packaging/wyrmd/README.md`, "Links first"),
(for a pushed tag; a run started by hand builds only), publishes the zips,
`links-index.json`, `links-index.json.sig`,
`official.json` and `SHA256SUMS` as release `<tag>`, and replaces the two
assets of release `links-index`. The
index of a release names the files of that release, so a broker that read
the index just before the next release still installs matching files.

**Trust.** The index is fetched over HTTPS from github.com and every zip is
checked against its SHA-256. An install that a person starts (*from
Repository*) checks no signature; it shows the network and grants a package
asks for before it runs anything (§13).

A broker also fetches packages by itself: for a link or an app whose driver
its build does not carry, at a start or in the check before an update (ADR
0083). For that it reads the index with its signature: `<index>.sig` names the
SHA-256, the sequence and the date of the index, signed (Ed25519) by a release
key built into the broker or one of `updates.keys`. An index with a lower
sequence than the broker has read (`data_dir/links.seen`) is not taken. It
takes the version that the manifest of the broker names, or a newer one. Without a valid signature it
fetches nothing by itself, and the log and `wyrmd check --state` name the files
to put into `data_dir/package-files`. An index of your own is signed with
`WYRMD_RELEASE_KEY=<seed> wyrmd release sign --links-index --new index.json`
(the next one with `--from <index before it>`), and the public key goes into
`updates.keys` of each broker.

**Provenance.** Since the release after `links-v2026.11.12`, the workflow
attests every zip and `links-index.json` (GitHub build provenance, SLSA): the
attestation names the workflow, the commit and the tag that built the file.
Check a file before you install it by hand or mirror it:

```sh
gh attestation verify example-link-1.0.0-linux-x86_64.zip -R gencto/wyrm
```

A file that fails this check did not come from the release workflow of this
repository. `links-v2026.11.12` has no attestations; check it by `SHA256SUMS`.

### Checking a call without running it

`~act/<a>?check` (spec 05 0.2.33, ADR 0047) asks a link whether it would take a call, without
running it: the SDK checks the token, the level and the arguments against the action's meta,
then calls `Link::on_check` (portable links: `App::on_check`); both default to accepting. A
link whose actions parse their arguments further (a form, a recipient, the author's rights)
implements it with the same parsing, so a dry run refuses what the action would refuse. Do
nothing in it: a portable link's host commands during a check are dropped. The SDK marks every
link root with `attr.check`, and clients ask only links that have it. A WASM component of world
0.3.0 has no such call: its check ends at the meta.

## 13. Trust and security

- **Who can install:** users with `config` on `wy/<site>/sys/**`. Each
  install and removal is in the audit journal (`sys/audit`) with the user,
  the package SHA-256 and the source.
- **No signing of packages** (owner decision, as in DSA). What the broker
  fetches by itself comes from a signed index (§12a, Trust). A process package is code that
  runs on the broker host as the broker's user, limited by rlimits, its own
  data directory and the ACL of its own branch and its grants. Install only
  packages you trust, and read the grants an install lists.
- **Fetching** makes the broker connect to the URL you give. Credentials in
  a URL (`https://user:token@…`) are refused: the source is shown under
  `sys/packages` and kept in the audit. *from Git* takes public repositories
  only.
- WASM links run in the sandbox described in section 8.
- Threat model entries: `docs/security/threats.md` (Link packages, WASM
  links).

## 14. Limits

| What | Limit |
|---|---|
| Package zip | 64 MiB; 256 MiB unpacked; 1000 files |
| A file from the app (*from Zip*, *from WASM*) | 64 MiB, sent over `POST /api/invoke`; two uploads at a time, one per user, 120 s to send |
| Download (*from Url*, *from Repository*) | 64 MiB, 90 s, 3 redirects, HTTPS (HTTP to loopback only) |
| Repository index | 4 MiB, 1000 packages |
| Install action | 120 s |
| Update: health check (`auto_rollback_s`) | default 120 s, 0 (report only) to 600 s |
| Restore point | 8 GiB of private data, 50 000 files; kept `packages.keep_previous_days` (7, 1 to 365) |
| `last_update` | 200 keys of `new` and of `gone` |
| `git clone` | 120 s, depth 1, HTTPS only, needs `git` on the broker host |
| WASM component | 16 MiB |
| WASM call, `driver`/`point` component (section 8) | `call_ms` (2 s, at most 10 s), 100 M fuel, 16 MiB memory |
| WASM call, `app` component (section 9) | `call_ms` (2 s, at most 10 s), fuel 1 M per ms of `call_ms`, `memory_mb` per instance (64 MiB, at most 512 MiB) |
| Portable link (every mode) | 10 000 nodes, 64 actions per node, 1 000 timers, 1 000 subscriptions, 100 requests in flight, 1 000 commands per event; a `set`/`invoke` waits `call_ms` + 1 s |
| Portable link store | `store_mb` (1 MiB, at most 64 MiB); each entry at least 4 KiB (rounded up to 4 KiB); 10 000 keys; key 1–256 bytes |
| WASM network | 4 connections, 64 KiB per send or receive, IP literals only (host names: TLS of portable apps) |

## 15. When an install fails

| Message | Meaning |
|---|---|
| `no wyrm-link.json at the zip root` | The manifest is missing or in a subdirectory. |
| `built for link protocol N, this broker speaks M` | Rebuild the package with this broker's `wyrm-link-sdk`. |
| `no entry for this host (linux-aarch64)` | Add a binary for this host to `entries`. |
| `unsafe path …`, `symlinks are not allowed` | The zip has a path that leaves its directory, or a symlink. |
| `… is installed with other content` | Same version, different bytes: raise the version. |
| `link … exists and runs …` | *Name* is taken by another link. |
| `process links need a tls/ listener on the broker` | Add a `tls/` listener to `listen` in `wyrmd.json5`. |
| `url: no credentials in the URL` | Remove `user:token@` from the URL. |
| `… plain http only to a loopback address` | Use HTTPS. |
| `repository unreachable: …` | The index could not be fetched; check `packages.repository`. |
| `the broker is restarting; try again` | Another install rebuilt the router; repeat the action. |
| `the update of … is being checked` | The health check of an update of this package runs (section 5a): wait for `last_update`, or stop it with Roll back. |
| `… changes the store format …` | The new version does not read the installed `state`: update with `restore_point: true`. |
| `… asks for more than its links have: …` | The new version needs new grants or network entries: read them, then update with Accept Requested Rights. |
| `… is on disk with other content` | The version is the kept previous one with other bytes: raise the version. |
| `… is not in the link's net list` (point error) | Add the device address and port to the connection's Network. |

## 16. Try it in the demo

1. Run `examples/packages/build.sh`. It builds every link of
   `links/official.json` from this workspace in every form it lists (WASM,
   and a process for this host), indexes them with their titles, adds the
   example packages, and writes all of it to `examples/packages/out/`.
   `build.sh telegram s7` builds only those official links (and the
   examples). Run it again after a link changes.
2. Run `examples/demo/run.sh`. It serves `out/` on `127.0.0.1:18070`; the
   `packages.repository` of all three sites points there, so Studio's
   *Add a link* lists every link in development on every site. The list
   shows them without the official mark: only the released index
   (`repository: "official"`) carries it.
3. Log in to the edge gateway (`http://127.0.0.1:8444`, user `admin`).
4. Open `wy/edge/sys/links` ▸ Install Link ▸ from Zip, choose
   `example-link-<os>-<arch>.zip`, Name `example`, Invoke. Then open
   `wy/edge/downstream/example` ▸ Add Connection, Add Device, Add Point.
5. Install Link ▸ from WASM, choose `register.wasm`, Name `reg`. Open
   `wy/edge/downstream/reg/main` ▸ Add Device, then Add Point with Writable on.
   The point reads 7; write a number below 24 and read it back. The example
   zips are under `out/<name>/<version>/`, the official links' in `out/`.
6. Install Link ▸ from Repository, Package `register`, Name `reg2`.
7. Install Link ▸ from Repository, Package `portable-echo`, Name `echo` (the
   portable link as WASM), and Package `portable-echo-process`, Name `echop`
   (the same app as a process). Install Link ▸ from Driver, Driver
   `portable-echo`, Name `echoe` (embedded). In each, set `n`, ▸ Ping, then
   `sys/links/<id>` ▸ Stop and ▸ Start: `n` comes back from the store and
   `starts` goes up by one.
8. Install Link ▸ from Repository, Package `recorder`, Name `rec` (a
   requester), and ▸ from Url
   `http://127.0.0.1:18070/average/1.0.0/average-1.0.0-<os>-<arch>.zip`,
   Name `avg` (both). See
   `examples/links/README.md` for what they do.

WYRM Studio on macOS needs the entitlement
`com.apple.security.files.user-selected.read-only` in
`studio/app/macos/Runner/DebugProfile.entitlements` and
`Release.entitlements` for the file picker, and `network.client` to reach a
gateway ([`docs/studio.md`](studio.md)).
