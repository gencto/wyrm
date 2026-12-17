# CAN link

The `can` link reads and, where allowed, writes CAN buses: classic CAN and
CAN FD frames on a Linux SocketCAN interface (`can0`), or frames carried
over UDP by a cannelloni bridge from a CAN port on another host. Signals
are decoded as a DBC file lays them out, and J1939 (SAE J1939-21/-71/-73/-81)
is built in: parameter groups, the transport protocol up to 1785 bytes,
the address claim, requests and the DM1/DM2 trouble codes. CANopen (CiA
301) nodes are a device kind of their own (§9): NMT, heartbeat and node
guarding, SDO, PDOs from an EDS/DCF or from the node's own mapping, and
emergencies. It runs on the
driver framework (ADR 0004), so connections, devices and points have the
same actions, states and quality as every framework link
([`docs/links.md`](links.md)). Design: ADR 0063, CANopen ADR 0072.

Code: `links/can` (`wyrm-link-can`). Everything is in the crate: the
signal codec (`src/signal.rs`), the DBC reader (`src/dbc.rs`), frames and
the cannelloni datagram (`src/frame.rs`), J1939 (`src/j1939.rs`), the bus
task (`src/bus.rs`), the DBC import (`src/import.rs`) and CANopen
(`src/canopen/`: the protocol, the SDO client `sdo.rs`, the EDS/DCF reader
`eds.rs`, the driver's part `node.rs`). SocketCAN goes
through the `socketcan` crate (Linux only).

## 1. Run it

| Mode | How |
|---|---|
| Built in | *Install Link ▸ from Driver*, driver `can`; or `wyrmd link can` as a process link. |
| Package | `can` (`wyr link pack --manifest-path links/can/Cargo.toml`), binary `wyrm-link-can` (feature `process`). |
| Simulator | `cargo run -p wyrm-link-can --features bin --bin wyrm-can-sim -- --listen 127.0.0.1:20000 --peer 127.0.0.1:20001` |

### The interface (SocketCAN)

The link opens an interface; it never sets it up. The bit rate,
`restart-ms` and CAN FD need `CAP_NET_ADMIN`, which the broker does not
have (it runs as user `wyrm`, `no_new_privs`), so the system does it:

```sh
# by hand
ip link set can0 type can bitrate 500000 restart-ms 100
ip link set can0 type can bitrate 500000 dbitrate 2000000 fd on restart-ms 100   # CAN FD
ip link set can0 up
```

```ini
# systemd-networkd: /etc/systemd/network/80-can0.network
[Match]
Name=can0

[CAN]
BitRate=500K
DataBitRate=2M
FDMode=yes
RestartSec=100ms
```

A virtual bus for trying it out: `modprobe vcan; ip link add dev vcan0 type vcan; ip link set vcan0 up`,
then `cansend vcan0 123#3930...` from `can-utils`.

### A CAN port on another host (cannelloni)

`cannelloni -I can0 -R <broker> -r 20001 -l 20000` on the host with the
port sends its frames to the broker's `udp_bridge` connection and takes
the frames the link sends. cannelloni has no authentication or
encryption: keep it on a trusted network or a VPN (the connection shows a
warning when the bridge is not on loopback).

## 2. Tree

```
<connection>              one bus: socketcan | udp_bridge
  status, error
  bus_info, seen_ids, recent_frames, send_frame; canopen_nodes, nmt_all, scan_nodes
  <device>                one message: by CAN identifier (message) or J1939 PGN (pgn);
                          or a CANopen node (canopen_node)
    status, error
    create_raw_points; pgn: request, faults
    canopen_node: nmt, sdo_read, sdo_write, emergencies, read_pdo_mapping, import_eds
    [<folder>/…]          up to 4 folders deep
      <point>             a signal of the message, a view of the frame, or a part of DM1/DM2
```

## 3. Parameters

### SocketCAN interface (`add_socketcan`)

| Param | Default | Meaning |
|---|---|---|
| `interface` | `can0` | The network interface, set up by the system. |
| `fd` | false | Take and send CAN FD frames. |
| `transmit` | false | Allow frames to be sent on this bus. Off: nothing leaves the link (tx devices refuse writes, `send_frame` answers `permission_denied`, no J1939 claim or request). |
| `filters` | `auto` | `auto`: the kernel passes only the identifiers of the connection's devices (not on a J1939 connection: PGN devices take any source). `none`: every frame (`seen_ids` shows the whole bus). |
| `error_frames` | true | Take error frames: the bus state (error warning, passive, bus off). |
| `j1939` | false | Read extended frames as J1939. |
| `address` | 254 | Our J1939 address; 254 is no address (listen only). |
| `name` | empty | Our J1939 NAME as 16 hex digits; needed with an address and `transmit`. |
| `tp_timeout_ms` | 750 | A transport session without a frame for this long is dropped. |
| `canopen` | false | Read the heartbeats, boot-ups, emergencies and SDO answers of CANopen nodes (§9). |
| `sync_ms` | 0 | CANopen: send SYNC (0x080) this often; needs `transmit`. 0: never. |
| `add_nodes` | false | CANopen: a node heard for the first time (boot-up, heartbeat, emergency) is added as the device `node_<n>`. |
| `max_nodes` | 127 | Nodes added that way at most. |

### UDP bridge (`add_udp_bridge`)

`host`, `port` (the bridge, default `127.0.0.1:20000`), `listen_port`
(ours, default 20000; 0 = any), and `fd`, `transmit`, `j1939`, `address`,
`name`, `tp_timeout_ms`, `canopen`, `sync_ms`, `add_nodes`, `max_nodes` as
above. Frames come only from the bridge's IP.

### Message (`add_message`)

| Param | Default | Meaning |
|---|---|---|
| `id` | — | The identifier, `0x123` or decimal (`1Fh` too). |
| `extended` | false | A 29-bit identifier. |
| `fd`, `brs` | false | CAN FD, bit rate switch (tx). |
| `length` | 8 | Bytes: 0–8, or a CAN FD length (12, 16, 20, 24, 32, 48, 64). |
| `direction` | `rx` | `rx`: others send it; `tx`: the link sends it (needs `transmit`). |
| `timeout_ms` | 0 | No frame for this long: the message is silent (its points `uncertain/stale`, then `bad/comm_fail`, the device `failed` with `no frame for … ms`). 0: never (a message sent on events). An import sets 3 × the DBC's `GenMsgCycleTime`. |
| `cycle_ms` | 0 | tx: send the message this often, with its last payload; 0: only on a write. |
| `initial` | empty | tx: the payload before any write, hex; zeros by default. |
| `node` | empty | The sender in the DBC, for people. |
| `mux_signal` | empty | The id of the point that is the switch of a multiplexed message. |

### J1939 PGN (`add_pgn`)

| Param | Default | Meaning |
|---|---|---|
| `pgn` | — | The parameter group number (0–262143). |
| `source` | 255 | The sender's address; 255: any source (the newest). |
| `destination` | 255 | For tx and requests of a PDU1 PGN; 255: global. |
| `priority` | 6 | tx. |
| `direction`, `length` (up to 1785), `timeout_ms`, `cycle_ms`, `initial`, `node` | | As for a message. More than 8 bytes travel by the transport protocol (a BAM to global when we send). |
| `request_s` | 0 | Send a Request for the PGN to `source` this often (VIN 65260, software id 65242, DM2 65227); 0: never. |

### CANopen node (`add_canopen_node`)

| Param | Default | Meaning |
|---|---|---|
| `node_id` | — | 1–127. |
| `heartbeat_ms` | 0 | Heartbeat consumer time: no heartbeat for this long and the node is silent (device `failed`, `no heartbeat for … ms`). 0: not watched. |
| `guard_ms` | 0 | Node guarding: ask the node (a remote frame on 0x700 + id) this often; needs `transmit`. 0: off. |
| `life_factor` | 3 | Guarding: no answer for `guard_ms` × this and the node is silent. Answers whose toggle bit does not alternate are counted (`canopen_nodes`). |
| `sdo_timeout_ms` | 500 | The wait for each SDO answer. A node that does not answer fails the poll's other SDO objects at once. |
| `pdo_timeout_ms` | 0 | A TPDO not seen for this long: its points are stale. 0: never. |
| `start_node` | false | Send NMT start once per boot-up, and again (every 2 s at most) while the node reports pre-operational; needs `transmit`. Not after a `stop` or `pre_operational` command of the link, until a `start` command or the node's next boot-up. |

### Point (`add_point`)

| Param | Default | Meaning |
|---|---|---|
| `view` | `signal` | `signal`, `raw` (payload hex), `count` (frames seen), `rate` (frames/s), `age_ms` (since the last frame), `dm_lamp`, `dm_count`, `dm_faults`; on a CANopen node `sdo`, `tpdo`, `rpdo`, `nmt_state`, `emcy_code`, `error_register`, `emcy`, `emcy_count`, `boot_count` (§9). |
| `start_bit`, `length` | 0, 8 | As the DBC writes them (`SG_ … : start|length@…`). |
| `byte_order` | `little` | `little` = Intel (`@1`), the start bit is the least significant; `big` = Motorola (`@0`), the start bit is the most significant, DBC numbering. |
| `value_type` | `unsigned` | `unsigned`, `signed`, `float32`, `float64` (`SIG_VALTYPE_`), `bool`. |
| `factor`, `offset` | 1, 0 | physical = raw × factor + offset. |
| `minimum`, `maximum` | 0, 0 | A write outside is refused; equal: no range. |
| `unit` | empty | |
| `mux_value` | -1 | The switch value this signal belongs to; -1: every frame. |
| `values` | empty | The value table, `0=Off,1=On`: the point is an enum. |
| `writable` | false | tx messages only. |
| `j1939_na` | false | All ones is `not available`, all ones minus one (top byte 0xFB–0xFE for ≥ 8 bits) `error indicator`: the point is `bad/device_error` with that text, its last value kept. An import sets it on PGN devices. |
| `spn` | 0 | The J1939 SPN, for people. |
| `lamp` | `mil` | `dm_lamp`: `mil`, `red_stop`, `amber_warning`, `protect`. |
| `index`, `subindex` | empty, 0 | CANopen `sdo`: the object (`0x6000`). |
| `data_type` | `u8` | CANopen: `bool`, `i8`…`i64`, `u8`…`u64`, `f32`, `f64`, `visible_string`, `octet_string` (hex; DOMAIN too). Little endian, as CANopen has it; `factor`, `offset`, `values` apply to numbers. |
| `pdo`, `cob_id` | 1, empty | CANopen `tpdo`/`rpdo`: the PDO's number and COB-ID (`0x181`, `$NODEID+0x180`); empty: the default of PDO 1–4. `start_bit` and `length` are the entry's place in the PDO. |
| `poll_s` | 1 | CANopen `sdo`: how often the object is read. |

## 4. Values

Nobody is asked on CAN. The bus task keeps the last frame of every
identifier, of every page of a multiplexed message, and the last message of
every J1939 PGN and source; the framework reads those tables every 100 ms
and publishes what changed. A message sent once shows its value until the
next one. A tx message's points show what is on the bus: the kernel's echo
of our frame (SocketCAN) or the frame as the bridge took it — never what
was asked before it was sent. A write that cannot be sent (bus off, a
socket error) is answered with its error and changes nothing: no later
frame sends it. A remote frame (RTR) carries no data: it shows in
`recent_frames` only.

## 5. Errors and quality

| What | Shows as |
|---|---|
| The interface is down, gone, or the bridge's port cannot be bound | connection `failed` with the OS error, reopened with backoff |
| Bus off (an error frame) | every device `failed` with `bus off`, its points `uncertain/stale` then `bad/comm_fail`; back when the controller restarts (`restart-ms`) |
| A message silent past `timeout_ms` | the device `failed` (`no frame for … ms`), points stale then bad, last values kept |
| A frame too short for a signal, a raw value without a name, `not available` | that point `bad/device_error`, its last value kept |
| A J1939 address lost to a lower NAME | the connection `failed` (`address <a> lost to NAME <hex>`), Cannot Claim sent, reopened with backoff |

## 6. Actions

| Node | Action | Level | What |
|---|---|---|---|
| root | `import_dbc {dbc \| file, name, kind, interface, host, port, listen_port, j1939, select, any_source}` | config | A new connection of the DBC's messages (§7). |
| connection | `bus_info` | read | Bus state, frames in/out, error counters, bus offs, identifiers kept/dropped, J1939 sessions and our address. |
| connection | `seen_ids {max}` | config | Every identifier seen: rate, length, count, age, last data; PGN, source, destination, priority on a J1939 connection. The whole bus, so `config`. |
| connection | `recent_frames {max, id}` | config | The last frames (1000 kept), sent and received. |
| connection | `send_frame {id, extended, data, fd, brs}` | config | One frame now, any identifier; only with `transmit`. |
| device | `create_raw_points {folder}` | config | Adds the points `raw`, `count`, `rate`, `age_ms` in a folder (`frame`): watch a message before there is a DBC. |
| pgn device | `request` | write | One Request for the PGN now. |
| pgn device | `faults` | read | DM1/DM2: the lamps and the trouble codes as a table (`spn`, `fmi`, `oc`). |
| connection | `canopen_nodes` | read | Every CANopen node heard: NMT state, age of its last heartbeat, boot-ups, emergencies, toggle errors. |
| connection | `nmt_all {command}` | config | One NMT command to every node (`start`, `stop`, `pre_operational`, `reset_node`, `reset_communication`). |
| connection | `scan_nodes {first, last, timeout_ms}` | config | Ask each node of the range by SDO for its device type (0x1000), identity (0x1018) and name (0x1008). Values go on meanwhile. |
| canopen node | `nmt {command}` | config | One NMT command to the node. |
| canopen node | `sdo_read {index, subindex}` | read | Any object by SDO: hex, the unsigned value of up to 8 bytes, the text when it is one. |
| canopen node | `sdo_write {index, subindex, data}` | config | Any object by SDO download, `data` as hex (little endian). |
| canopen node | `emergencies` | read | The last 16 emergencies: time, code, register, data, meaning. |
| canopen node | `read_pdo_mapping {folder}` | config | Reads TPDO and RPDO 1–4 (COB-ID and mapping) by SDO and adds a point per mapped object (unsigned of the entry's length; RPDO entries writable) into `folder` (`pdo`), merged. |
| canopen node | `import_eds {eds \| file, folder, pdos, objects, writable, poll_s}` | config | Points from an EDS or DCF (§9), merged into `folder` (`eds`). |

## 7. DBC import

`import_dbc` reads the DBC (text or file, ≤ 4 MiB) and makes one
connection: a device per selected message (named from the message, `EngineData` → `engine_data`),
a point per signal (`EngineSpeed` → `engine_speed`) with its layout, scale,
unit, range, value table and multiplexing; `timeout_ms` = 3 × the
message's `GenMsgCycleTime`. Messages with `VFrameFormat` `J1939PG` (or
every extended message of a database with `ProtocolType "J1939"`; or with
`j1939: on`) become PGN devices: PGN and source from the identifier (a
source of 254, which J1939 DBCs often write, and `any_source` read every
source), points with `j1939_na` and the signal's `SPN`. Every message is
imported as `rx`; tx is a choice made by hand. The connection starts
**stopped** (as every import): check it, then `start`. At most 5000 nodes:
import a part with `select` (`Engine*,0x18FEF1*`).

Read: `BO_`, `SG_` (with `M`/`m<n>`), `VAL_`, `SIG_VALTYPE_`, `CM_`,
`BA_DEF_` enums and `BA_` for `GenMsgCycleTime`, `GenSigStartValue`,
`VFrameFormat`, `ProtocolType`, `SPN`; everything else is skipped and
counted (`skipped_statements`). Extended multiplexing (`SG_MUL_VAL_`) is
refused with its line.

## 8. J1939

- A J1939 connection reads every extended frame as priority, PGN, source
  and destination. Single frames and transport sessions both end in the
  table of messages by PGN and source.
- Transport protocol: a BAM is reassembled; a CMDT between two other nodes
  is reassembled from its packets (passively); a CMDT to our address is
  answered (CTS for up to 16 packets, EOMA, Abort on a timeout). We send
  more than 8 bytes by BAM to global only (50 ms between packets), one
  BAM after the other on a connection.
- Address claim: with an address, a NAME and `transmit`, the link claims
  its address when the connection opens and sends nothing else for 250 ms.
  A Request for Address Claimed is answered. A claim of our address with a
  lower NAME wins: we send Cannot Claim and the connection fails. There is
  no arbitrary-address capability.

## 9. CANopen

A connection with `canopen` reads what CANopen nodes say on their own:
heartbeats and boot-ups (0x700 + id), emergencies (0x080 + id) and the
answers to our SDO requests (0x580 + id). The link is an NMT master and an
SDO client; it is not a CANopen node itself (no object dictionary of its
own, no SDO server, no LSS).

- **NMT state** (`nmt_state`: `unknown`, `boot_up`, `stopped`,
  `operational`, `pre_operational`) from the heartbeat, the boot-up or the
  node guarding answer. `start_node` starts a node that boots or
  reports pre-operational; `nmt` and `nmt_all` send any command by hand. A
  stop by hand holds: the link starts the node again only after a start by
  hand or the node's next boot-up (a pre-operational command holds the same
  way while the connection stays open). All of these need `transmit`.
- **Liveness**: `heartbeat_ms` watches the heartbeat (the node's producer
  time, 0x1017, must be shorter); `guard_ms` with `life_factor` asks the
  node itself (node guarding, for nodes without a heartbeat).
- **SDO** (`sdo` points, `sdo_read`, `sdo_write`): expedited and segmented
  transfers on the default SDO channel (0x600/0x580 + id), each answer
  within `sdo_timeout_ms`, at most 64 KiB, one transfer per node at a
  time. An abort shows its code and meaning (`SDO abort 0x06020000: object
  does not exist …`). Block transfer is not done. An `sdo` point is read
  every `poll_s`, a write is a download, and the next upload shows the
  value.
- **PDOs**: a `tpdo` point is an entry of a PDO the node sends (read from
  the frame like a signal, little endian); an `rpdo` point is an entry of a
  PDO the link sends: a write puts the value into the PDO's payload (sized
  from all its entries, so the whole PDO goes out) and sends it, and the
  point shows the frame as the bus has it. `sync_ms` sends SYNC for nodes
  whose PDOs are synchronous.
- **Emergencies**: `emcy_code`, `error_register`, `emcy` (the last one as
  text: `0x8130 life guard error or heartbeat error; register 0x11; data
  …`) and `emcy_count`; `emergencies` lists the last 16. Code 0 is the
  node's "error reset".
- **EDS/DCF** (`import_eds`): the PDOs the file maps (COB-IDs from
  0x1400/0x1800 + n, entries from 0x1600/0x1A00 + n; a DCF's
  `ParameterValue` over the EDS's `DefaultValue`; PDOs whose COB-ID has bit
  31 set are skipped) become `tpdo`/`rpdo` points named after the objects,
  in folders `tpdo<n>`/`rpdo<n>`; `objects` (`0x6000,0x2*`) picks objects
  read by SDO, in folder `sdo` (writable when `writable` and the file says
  so). An EDS with dynamic mapping maps nothing by default: use its DCF or
  `read_pdo_mapping`.

## 10. Simulator

`wyrm-can-sim` is the far end of a `udp_bridge` connection: it sends
`EngineData` (0x123: speed 0–120 km/h, gear), J1939 `EEC1` (PGN 61444
from address 0: engine speed) every 100 ms, a DM1 with one trouble code by
BAM every second, and answers a request for the VIN (PGN 65260). In
tests (`src/sim.rs`, feature `sim`) it also sends error frames, CMDT
sessions, contends for an address and records what the link sent. Its
CANopen nodes (`Sim::canopen`) hold an object dictionary behind an SDO
server (expedited and segmented, aborts), follow NMT, answer node guarding,
send heartbeats and, while operational, TPDOs. `wyrm-can-sim` runs node 5,
the IO module of `links/can/tests/vectors/io8.eds`.

The signal codec is checked against `cantools` 46.0 on 480 vectors
(`links/can/tests/vectors`): little and big endian, signed, lengths across
bytes, 37 bits, IEEE floats.

## 11. Known limits

- Not yet run on a real CAN interface: tested against the simulator over
  cannelloni, and the codec against `cantools`. The SocketCAN path compiles
  on Linux and waits for a `vcan`/board run.
- No bit rate or interface setup (by design), no hardware timestamps.
- No ISO-TP/UDS, ARXML/KCD, CAN XL; DBC extended multiplexing is refused.
- CANopen: no SDO block transfer, no SDO channels other than the default,
  no LSS, no MPDO, no XDD/XDC (EDS/DCF only), no CANopen FD (USDO); the
  link is no CANopen node itself. Not run against a real node or another
  stack yet (CANopenNode, Lely): only against the simulator.
- J1939: no CMDT sending to one destination, no arbitrary-address
  capability, DM1/DM2 conversion method 4 only.
- `import_dbc` makes a new connection; it does not add devices to one that
  exists (ADR 0063 §5).
