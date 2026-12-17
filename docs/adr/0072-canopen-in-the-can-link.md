# ADR 0072 — CANopen in the CAN link

- **Status:** proposed, built · 2026-12-16
- **Asked by:** the owner, 2026-12-16 ("Двигаємось далі по списку"): the next item after the CAN link's first version (ADR 0063), which left CANopen for an ADR of its own.
- **Touches:** ADR 0063 (CAN link: the bus, `transmit`, the simulator), ADR 0004 (driver framework), ADR 0059 (devices that dial in, folders read from a device).
- **Standards:** CiA 301 4.2 (application layer: NMT, heartbeat, node guarding, SDO, PDO, EMCY), CiA 306 (EDS/DCF).

## Context

CANopen is the CAN profile of machines and building automation outside
vehicles: drives, IO modules, encoders, sensors, battery systems. Unlike a
DBC bus, a CANopen node has an object dictionary that can be **asked**
(SDO), sends its process data in PDOs whose layout the dictionary sets,
and has a life cycle a master steers (NMT). ADR 0063 planned it as a crate
of its own, `links/canopen`, on the same transport.

## Decision

### 1. In the CAN link, not a crate of its own

CANopen runs in `links/can` as a device kind beside `message` and `pgn`,
on the connection's bus. Reasons, found while building it:

- **One bus is one connection.** A cannelloni bridge serves one UDP peer per
  CAN port, and the bus task already keeps every frame, the bus state and
  the `transmit` guard. A second link on the same port would need a second
  bridge or a second SocketCAN socket with its own filters, and would
  split one bus over two trees.
- **Mixed buses exist.** CANopen nodes share buses with plain DBC messages
  (a drive's PDOs read as DBC signals, a sensor with a fixed frame); one
  connection shows both.
- J1939 set the pattern in this link: a higher layer done in the crate on
  raw frames, so it runs on both kinds and on every host.

The CANopen part is its own module, `src/canopen/` (protocol, `sdo.rs`,
`eds.rs`, the driver's part `node.rs`); the bus gets a small CANopen state
(nodes heard, SDO answers routed to the waiting transfer).

### 2. The connection

`canopen = false` switches the layer on: heartbeats, boot-ups (0x700 + id),
emergencies (0x080 + id) and SDO answers (0x580 + id) are read into the
bus's CANopen state. `sync_ms` sends SYNC (needs `transmit`). `add_nodes`
adds every node heard for the first time as device `node_<id>` through the
dial-in path of ADR 0059 (`Driver::listens`/`arrivals`, bounded by
`max_nodes`, default 127); off by default. A connection with CANopen sets
no kernel filters (a node's frames have many identifiers).

Actions: `canopen_nodes` (read: what every node told), `nmt_all` (config),
`scan_nodes {first, last, timeout_ms}` (config: SDO reads of 0x1000,
0x1018:1–4 and 0x1008 of each node id, bounded by the action's timeout).

### 3. The device `canopen_node`

`{node_id 1..=127, heartbeat_ms = 0, guard_ms = 0, life_factor = 3,
sdo_timeout_ms = 500, pdo_timeout_ms = 0, start_node = false}`.

- **Liveness:** `heartbeat_ms` is the heartbeat consumer time; `guard_ms` ×
  `life_factor` the node guarding life time (the link sends the remote
  frame every `guard_ms` and counts toggle errors). Past either, every
  point fails with `no heartbeat for … ms` / `node guarding: no answer for
  … ms`, the framework's ladder makes them stale then bad.
- **`start_node`:** an NMT master's auto start: NMT start once per boot-up,
  and again, at most every 2 s, on a report after the last start that the
  node is still pre-operational. An NMT `stop` or `pre_operational` sent
  through the link (`nmt`, `nmt_all`, `send_frame`) holds: the link does not
  start the node before a start command or its next boot-up. The hold is kept
  with the open bus; after a reconnect the node's own reports decide, and a
  node that reports `stopped`, or nothing, is not started.
- **Bus off** fails the node's points as it does a message's.
- Everything that sends needs the connection's `transmit` (ADR 0063 §2):
  without it, SDO answers `permission_denied`, guarding fails the device
  with `node guarding needs transmit`, nothing leaves.

Device actions: `nmt {command}` (config), `sdo_read {index, subindex}`
(read, as Modbus `read_registers`), `sdo_write {index, subindex, data}`
(config), `emergencies` (read), and two that answer a folder of points
(`Driver::reads_folder`, merged): `read_pdo_mapping {folder}` (config:
TPDO/RPDO 1–4 read by SDO) and `import_eds {eds | file, folder, pdos,
objects, writable, poll_s}` (config: the file is read on the link task by
`convert_folder`; the owner task only hands the arguments back).

### 4. Points

New views: `sdo`, `tpdo`, `rpdo`, `nmt_state`, `emcy_code`,
`error_register`, `emcy`, `emcy_count`, `boot_count`. New params `index`,
`subindex`, `data_type` (`bool`, `i8`…`i64`, `u8`…`u64`, `f32`, `f64`,
`visible_string`, `octet_string`), `pdo`, `cob_id` (`$NODEID+0x180` as CiA
306 writes it; empty = the default of PDO 1–4), `poll_s`.

- `sdo`: read every `poll_s` (its own poll group), a write is a download;
  the next upload shows the value (no optimistic update). Numbers are the
  little-endian bits of the object, through the same layout and scale as a
  DBC signal (`factor`, `offset`, `values`).
- `tpdo`: read from the bus's frame table like a signal, `start_bit` and
  `length` its place in the PDO; `pdo_timeout_ms` makes a silent PDO stale.
- `rpdo`: the link holds the PDO's payload, sized from all its entries
  before the first write, so a write sends the whole PDO; the value shown
  is the frame as the bus has it (ADR 0063 §3).
- A poll of a node that does not answer an SDO request fails its other
  SDO objects at once (no wait per object); `poll_timeout` grows with the
  SDO objects of the group.

### 5. SDO client

A pure state machine (`sdo::Client`: `start`, `on_answer` → send or done)
for expedited and segmented upload and download, with toggle, size and
object checks; a broken answer is aborted with its code, a missing one
with 0x05040000. The bus runs it: one transfer per node at a time,
the others wait for their turn (`busy` past the wait for one answer), each
answer within `sdo_timeout_ms`, uploads ≤ 64 KiB. `scan_nodes`,
`read_pdo_mapping`, `sdo_read` and `sdo_write` run off the owner task (`Driver::invoke_later`), so the
polls and writes of the connection go on; `sdo` points of a node whose
transfer takes longer keep their values until the next poll.
The test server (`sdo::Server`) is the simulator's. No block transfer, only
the default SDO channel.

### 6. EDS/DCF

An own reader (`eds.rs`, INI, bounded: 4 MiB, 20 000 objects, errors name
the line): objects and sub-objects with name, data type, access type,
`PDOMapping`, value (`ParameterValue` of a DCF over `DefaultValue`), the
DCF's node id. `Eds::pdos()` gives the valid PDOs (bit 31 of the COB-ID not
set) with their mapping entries; dummy entries (index 1–7) only take room.
XDD/XDC (CiA 311, XML) are not read.

### 7. A fix to ADR 0063: point range params

The framework copies a point's params into its meta's `cfg`, and the SDK
checks every write against `cfg.min`/`cfg.max`. The CAN point's `min`/`max`
(0/0 = no range) therefore refused every value above 0 on a point without a
range. They are now `minimum`/`maximum` (the struct fields keep their
names); the driver checks the range itself as before.

## Not in this ADR

SDO block transfer and other SDO channels, LSS, MPDO, CANopen FD (USDO),
XDD/XDC, the link as a CANopen node (its own dictionary and SDO server),
PDO configuration written to a node (`read_pdo_mapping` only reads it).

## Consequences

- One CAN connection serves DBC messages, J1939 and CANopen nodes together.
- Tested against the simulator only (`tests/canopen.rs`: start, heartbeat
  loss and return, PDO and SDO values, SDO writes and aborts, segmented
  transfers, RPDO payloads, emergencies, NMT, scans, node guarding, nodes
  added by themselves, EDS import, the node's own mapping) and the SDO
  state machine against its server in unit tests. A run against another
  stack (CANopenNode on `vcan`, a real IO module) is the next check.
