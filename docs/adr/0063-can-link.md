# ADR 0063 — CAN link: SocketCAN with CAN FD, frames and DBC signals

- **Status:** proposed, built · 2026-12-15 (see "As built" at the end)
- **Asked by:** the owner, 2026-12-15 ("Візьми в роботу CAN лінк"). Target hardware under review: PUSR USR-EG228/EG328 (RK3506J, Cortex-A7 armv7, Ubuntu 22.04, two CAN FD ports).
- **Touches:** ADR 0004 (driver framework), ADR 0059 (devices that dial in, register books), ADR 0043 (official links), ADR 0051 (board images: the broker runs as user `wyrm` with `no_new_privs`).
- **Scope (owner, 2026-12-15):** raw frames + DBC signals + J1939 in the first version ("Кадри + DBC + J1939").
- **Not in this ADR:** CANopen (its own ADR, on the transport of this link; see "Later"), ISO-TP / UDS diagnostics, ARXML/KCD import, CAN XL.

## Context

There is no CAN work on `main` (checked 2026-12-15: no crate, ADR, doc or branch mentions SocketCAN, DBC, J1939 or CANopen).

CAN differs from every bus WYRM reads today in one way that decides the design: **nobody is asked**. Nodes broadcast frames by identifier at their own cycle (1 ms to seconds); a reader only listens. There are no addresses of devices, only identifiers of messages, and the meaning of the 0–64 bytes of a frame lives in a database file of the vehicle or machine — the DBC (Vector's text format, the de facto standard; also used for J1939 with 29-bit ids). The KNX link has the same shape (values are events on a bus) and set the pattern: one task per connection keeps the last value of each address, the framework's poll reads that table, no traffic for a read (`Driver::STALE_WHILE_WAITING = false`).

On Linux, CAN is SocketCAN: a network interface (`can0`, `vcan0`) opened as a raw socket of `PF_CAN`, with kernel filters, CAN FD frames (`CAN_RAW_FD_FRAMES`), error frames, and our own sent frames looped back. Bit rate and `restart-ms` are interface settings that need `CAP_NET_ADMIN`; the broker does not have it (ADR 0051 runs it as `wyrm`, `no_new_privs`) and must not.

## Decision

### 1. One link `links/can`, driver `can`, on the driver framework

The usual tree (ADR 0004), with the CAN meaning of each level:

```
can/
  <connection>                    one bus: socketcan | udp_bridge
    status, error, diagnostics    (framework)
    bus_state, bitrate, rx_frames, tx_frames, rx_errors, tx_errors, bus_off_count   (driver values)
    recent_frames {max, id}       read: candump of the last frames
    seen_ids                      read: the bus's "register book" (every id seen: rate, length, last data)
    send_frame {id, data, ...}    config: one frame now (only with `transmit`)
    <message>                     device = one CAN message (one identifier)
      status, error
      <folder>?                   (FOLDERS: true, as Modbus)
        <signal>                  point = one signal of the message, or a raw view of it
```

Device = **message**, not ECU. Polls, plans, timeouts and writes are per identifier, and so is "is it alive" (a message not seen within its timeout is a silent device). A DBC of 200 messages becomes 200 devices; the DBC's transmitter (`BO_ … <node>`) goes to the device's `node` param for display and filtering, not to the tree's shape.

### 2. Connections

- **`socketcan {interface = "can0", fd = false, transmit = false, own_frames = true, filters = "auto", error_frames = true, timeout_ms = 1000}`** — Linux only (`#[cfg(target_os = "linux")]`; elsewhere `open` fails with `"SocketCAN is Linux only"`, the kind is still declared so a tree moves between hosts). `fd`: open with `CAN_RAW_FD_FRAMES` and accept FD frames (64 bytes, BRS, ESI). `filters = "auto"`: the kernel filter list is made from the planned devices' ids (re-set on every re-plan; more than 512 distinct ids or `filters = "none"` → no filter); `seen_ids` and `recent_frames` then show only what passes — `filters = "none"` shows everything. The link **never sets the bit rate** (no `CAP_NET_ADMIN`, by design): the interface is set up by the OS (systemd-networkd `.network` `[CAN]`, `ip link`, OpenWrt `uci`), and the link reads its state, bit rate and error counters through netlink (`RTM_GETLINK`, no capability needed) every 5 s into the connection's values. The guide gives the setup lines.
- **`udp_bridge {host, port = 20000, listen_port = 20000, fd = false, transmit = false, timeout_ms = 1000}`** — CAN frames in UDP datagrams in the **cannelloni** format (version 2: op, sequence, count, then per frame `can_id` BE u32 with the EFF/RTR/ERR flags, length, FD flags when the length's FD bit is set, data). cannelloni is the tool people already use to bridge a SocketCAN interface over IP, so this kind reaches a CAN port on another Linux box (a PUSR gateway without a broker), and it lets the link run, be developed and tested on macOS and in CI without `vcan`. Plain UDP: no authentication or encryption; off loopback it shows `attr.warning` on `status` (as the DNP3 listener).

`transmit = false` (the default) is a hard stop: no frame leaves the link on that connection — tx devices are refused at `add`/`edit` with `invalid_parameter{transmit}`, `send_frame` answers `forbidden`, and the socket is opened with an empty send path. Sending on a running machine's or vehicle's CAN bus can move it; it is enabled per bus, by someone at `config`.

Bus health: error frames (`CAN_ERR_FLAG`) and netlink state drive the connection. `error-active` → Connected; `error-warning`/`error-passive` → Connected with `error` set to the state; `bus-off` → Failed (`"bus off"`) until the interface is back (the kernel's `restart-ms`, or the operator). An interface that is down or gone → Failed with the OS error, reopened with the framework's backoff.

### 3. Devices (messages)

`{id: u32, extended = false, fd = false, brs = false, length = 8 @0..=64, direction = rx | tx, timeout_ms = 0, cycle_ms = 0, node = "", mux_signal = ""}`

- `id` is checked against `extended` (≤ 0x7FF standard, ≤ 0x1FFF_FFFF extended); `length` a valid CAN (0–8) or FD length (12, 16, 20, 24, 32, 48, 64).
- **rx**: the connection's reader task keeps, per `(id, extended)`, the last frame, its time, a count and a rate (EWMA). A poll answers the device's signals from that table; it never sends. `timeout_ms > 0` and no frame within it → `DriverError::Device("no frame for <n> ms")` → the framework's ladder (`uncertain/stale`, then `bad/comm_fail`, device Failed). `timeout_ms = 0` (default when the DBC has no `GenMsgCycleTime`): a message that only comes on events is never stale. A DBC import sets `timeout_ms = 3 × GenMsgCycleTime`.
- **tx** (only on a `transmit` connection): the link holds the message's payload (all zeros, then the DBC's `GenSigStartValue` of each signal). A `~set` on a signal encodes it into the payload and sends the frame; `cycle_ms > 0` also sends it every `cycle_ms` from the reader task's timer (so a periodic command or heartbeat keeps going while nobody writes). The value is shown from the frame as the bus looped it back (`own_frames`: the kernel's echo of a sent frame, or the bridge's local copy) — never optimistic (ADR 0004 Writes); a send the socket refuses (`ENOBUFS`, bus-off) is `DriverError::Point`.
- **Multiplexed messages** (DBC `M`/`m<n>`): `mux_signal` names the switch signal; each muxed signal's point has `mux_value`. The reader keeps the last frame **per (id, mux value)**, so every muxed group keeps its own last value.

### 4. Points (signals)

`{kind = signal | raw | count | rate | age_ms, start_bit, length @1..=64, byte_order = little | big, value_type = unsigned | signed | float32 | float64 | bool, factor = 1, offset = 0, min, max, unit = "", mux_value = -1, enum = "", poll_s = 1 @0.05.., writable = false}`

- `signal`: the DBC rules exactly — `start_bit` as DBC writes it (Intel: LSB position; Motorola: MSB position in the "sawtooth" numbering), sign extension, `physical = raw × factor + offset`, IEEE floats by `SIG_VALTYPE_`. The codec is pure and table-tested against hand-made vectors and against the `cantools` output for the same DBC (generated once, checked in as fixtures).
- `enum`: the DBC value table (`VAL_`), as `0=Off,1=On,…`, published as an `enum` point (spec 02).
- `raw`: the payload as hex text; `count`/`rate`/`age_ms`: frames seen, frames per second, ms since the last frame — so a bus can be watched before anyone has a DBC.
- A set is refused outside `[min, max]` (when the DBC gives a range other than `0..0`) and when the raw value does not fit `length` bits (`invalid_value`, nothing sent).

### 5. DBC import and the register book (ADR 0059)

- **Root import `import_dbc {dbc | file, connection, kind, interface, …, select = "*", rx_only = true}`** (`Driver::root_imports` + `convert`, level `config`, ≤ 4 MiB, ≤ 5 000 nodes): one connection branch whose devices are the DBC's messages (`select`: names or ids, `*` suffix), each with its signals as points, `timeout_ms`, `cycle_ms`, `node`, mux and value tables filled. `rx_only` (default) imports every message as `rx`, also those the DBC says another node sends to us; tx is a choice made by hand.
- **Import into an existing connection** needs a hook the framework does not have (`root_imports` makes new connections, `device_imports` one folder in a device). Not in the first version: `import_dbc` makes a new connection (or replaces one of that name with `overwrite`). A later amendment to ADR 0004 may add `Driver::connection_imports` (devices into a connection, with `merge`).
- **Own DBC parser in the crate** (`src/dbc.rs`), as the repo carries its codecs: `VERSION`, `BU_`, `BO_`, `SG_` (incl. `M`/`m<n>`, not extended multiplexing `SG_MUL_VAL_` — refused with its line), `VAL_`, `VAL_TABLE_`, `SIG_VALTYPE_`, `CM_`, `BA_DEF_`/`BA_` for `GenMsgCycleTime`, `GenSigStartValue`, `VFrameFormat` (J1939/FD), everything else skipped and counted. Bounded: 4 MiB, 10 000 messages, 512 signals per message, errors name the line. (`can-dbc` 10 is MIT/Apache and could do it; our own is ~600 lines with the bounds we want and no `nom`. Open to the owner.)
- `seen_ids` (connection, read) answers the bus as a table (`id`, `extended`, `fd`, `length`, `count`, `rate_per_s`, `last_data`, `in_tree`); **`create_from_seen {select, timeout_factor = 3}`** (config) makes raw devices (points `raw`, `count`, `rate`, `age_ms`) for the selected ids not yet in the tree — the "listen first, decode later" path.
- Optional `auto_add = false` on a connection: every unknown id that shows up is added as a raw device through `Driver::listens`/`arrivals` (ADR 0059), bounded by `max_devices` (default 200). Off by default: a busy bus would fill the tree.

### 6. Transport and dependencies

- **`socketcan` crate** (MIT; 4.0.0 of 2026-09-05, feature `tokio`) for the raw socket, filters, FD frames and netlink reads. `unsafe` stays denied in the workspace (rust rules §2): the crate holds the FFI. If its `tokio` support or MSRV does not fit 1.97, the fallback is a `wyrm-link-sdk`-free `socket2` + `AsyncFd` path, which would need `libc` calls — that would be a new listed `unsafe` place and is **not** chosen without the owner.
- One reader task per connection (`tokio::select!` on the socket, the tx timers and the owner's requests), a bounded table `≤ 10 000` ids × `≤ 256` mux values, a ring of 1 000 frames for `recent_frames`. At 1 Mbit/s a classic bus carries ≤ ~8 000 frames/s; with kernel filters the task wakes only for planned ids. Target on the Cortex-A7: a saturated 500 kbit/s bus at < 10 % of one core, RSS < 15 MiB as a process link (to be measured on the board, as the MikroTik link was on the Pi 4).
- `wyrm-can-sim` (feature `sim`): a bus over cannelloni UDP that plays a DBC (cyclic messages with changing signals, a muxed message, an FD message, error/bus-off events, silence of one id) and records what the link sends. All framework tests run against it; a test gated by `WYRM_CAN_VCAN=vcan0` runs the `socketcan` kind on a real `vcan` where the host has one (CI: `modprobe vcan` on the Ubuntu runner if the kernel modules are present, else skipped and said so).

### 7. Security

- No secrets on CAN. Rights are the tree's: reading a signal = `read`; a `~set` on a tx signal = `write`; `send_frame`, `import_dbc`, `create_from_seen`, `transmit` itself = `config`.
- `transmit` off by default; `send_frame` audited with the frame (id + data, not hashed: it is the command itself).
- `udp_bridge` off loopback shows a warning; bind address default `127.0.0.1`.

### 8. J1939 (SAE J1939-21/-71/-73/-81), in the link

J1939 is done **in the crate, on raw frames**, not on the kernel's `CAN_J1939` socket: so it runs the same over `socketcan` and `udp_bridge`, on macOS and in CI, and is tested against the simulator. (The kernel socket would also need the kernel module on the board and gives no passive view of other nodes' transport sessions.)

- **Connection params** (both kinds): `j1939 = false`; with it, `address = 254 @0..=254` (254 = the null address: listen only, the link never sends a J1939 frame) and `name = ""` (the 64-bit J1939 NAME as 16 hex digits; required when `address < 254`), `tp_timeout_ms = 750` (T1/T2 of J1939-21).
- **Identifier** of every extended frame on a `j1939` connection is read as priority (3 bits), EDP/DP, PF, PS, SA: PGN = DP+PF+PS for PDU2 (PF ≥ 240), DP+PF with PS the destination for PDU1. `seen_ids` gains `pgn`, `source`, `destination`, `priority`.
- **Device kind `pgn`** beside `message`: `{pgn @0..=0x3FFFF, source = 255 (any) | 0..=253, destination = 255, priority = 6, direction = rx | tx, length = 8 @0..=1785, timeout_ms, cycle_ms, request_s = 0}`. rx: the last payload of that PGN (from that source, or from any source when 255), single frame or reassembled. `request_s > 0`: the link sends a Request (PGN 59904, data = the PGN) to `source` (or global) that often — for on-request PGNs (VIN 65260, software id 65242, DM2 65227); a device action `request` sends one now. Requests and tx need `transmit` and a claimed address.
- **Transport protocol** (PGN 60416 TP.CM / 60160 TP.DT), up to 1785 bytes: BAM received; CMDT between other nodes **reassembled passively** (RTS, then the DT packets as the CTS of the receiver lets them come); CMDT to our own address answered (CTS for up to 16 packets at a time, EOMA at the end, Abort on a gap or a timeout). Sending > 8 bytes: BAM to global only (50 ms between packets); CMDT send to one destination is refused in this version (`invalid_parameter{destination}`). At most 32 sessions at once per connection; one more is dropped and counted (`tp_dropped`).
- **Address claim** (J1939-81) when `address < 254` and `transmit`: Address Claimed (PGN 60928) with our NAME at open; a claim of the same address with a lower NAME wins over ours → Cannot Claim (source 254), and the connection is Failed (`"address <a> lost to NAME <hex>"`), reopened with backoff. A Request for Address Claimed is answered. No frame of ours (other than the claim) leaves before 250 ms after the claim. No arbitrary-address capability: the address is the operator's choice.
- **"Not available" and "error" values** (J1939-71): a signal with `j1939_na = true` (default on `pgn` devices) whose raw value is all ones (≥ 8 bits: top byte `0xFF`) is `not available`, all ones minus one (top byte `0xFE`; `0xFB`–`0xFD` reserved, told the same) is `error indicator`: the point is `bad/device_error` with that text, its last value kept.
- **DM1 / DM2** (PGN 65226 active, 65227 previously active, J1939-73): point kinds `dm_lamps` (`mil`, `red_stop`, `amber_warning`, `protect` as an enum `off | on | slow_flash | fast_flash | not_available`, one point per lamp by `lamp`), `dm_count` (active faults) and `dm_faults` (text `SPN 100 FMI 1 OC 3; …`, conversion method 4 only); a device action `faults` answers them as a table (`spn`, `fmi`, `oc`, `name` from the DBC's `SPN` signal names when there is one). DM1 is reassembled from BAM like any long PGN.
- **DBC for J1939**: a message with `VFrameFormat` `J1939PG` (or a database with `ProtocolType "J1939"`) is imported as a `pgn` device (PGN and source from its id, `any_source` in the import makes source 255), signal attribute `SPN` kept as the point's `spn` (display, and the fault table's names).

## Later (each its own ADR, same transport)
- **CANopen** (`links/canopen`): NMT, heartbeat/boot-up as devices that dial in (ADR 0059 `arrivals`), SDO read/write, PDO mapping, the EDS/XDD as the register book (`read_register_book`/`create_from_book`).
- ISO-TP / UDS (`ReadDataByIdentifier`, DTCs) for diagnostics.

## Consequences

- The first version is larger by J1939 (owner's choice): the transport protocol and the address claim are the parts with state; both are tested against the simulator, which plays a BAM sender, a CMDT pair and an address contender.
- One more Linux-only path in a link; the kind stays declared everywhere, and `udp_bridge` gives every host a working CAN link.
- The PUSR EG228/EG328 with two CAN FD ports runs `wyrmd` with this link embedded; a CAN port on a box without a broker is reached over cannelloni.

## As built (2026-12-15)

What the first build changed against the text above:

- **No netlink.** The `socketcan` crate is used without its `netlink` feature (no `neli`); the bus state comes from error frames only, and the connection's counters are the answer of a `bus_info` action (read), not value leaves. Bit rate and controller counters from netlink: later.
- **`own_frames`** is not a param: SocketCAN always loops our frames back (`CAN_RAW_RECV_OWN_MSGS`), which is the read-back of a tx signal.
- **`create_from_seen` and `auto_add`** are not built: a connection action cannot add devices with points. Instead `create_raw_points` (a device action, `reads_folder`, merge) adds `raw`, `count`, `rate`, `age_ms` to a message added by hand from `seen_ids`.
- **Bus off** makes every device `failed` (`bus off`) through its ping and polls; the connection stays `connected` (its port is fine).
- **Point param** names: `view` (not `kind`), `values` for the value table, `lamp`; DM lamps are one point per lamp.
- **`import_dbc`** makes a connection that starts stopped (as every framework import). J1939 DBC ids with source 254 are read as any source.
- **Filters** are set only on SocketCAN connections without J1939 (a PGN device takes any source).
- **Point range** (2026-12-16): the params are `minimum`/`maximum`, not `min`/`max`: the framework copies a point's params into its meta's `cfg`, and the SDK takes `cfg.min`/`cfg.max` as the range of every write, so a point with the default 0/0 (no range) refused every value above 0.
- **Remote frames** (2026-12-17) show in `recent_frames` only: they carry no data, so they are not a message's last frame and do not count as one.
- **A write that is not sent** (2026-12-17) leaves the message's payload as it was: no later cycle or write sends its value.
- **BAMs** (2026-12-17) of a connection go one after the other (J1939-21: one per node at a time); a message that waited sends its newest payload.
- **A lost address** (2026-12-17) closes the port at once; the reopened connection claims again.
