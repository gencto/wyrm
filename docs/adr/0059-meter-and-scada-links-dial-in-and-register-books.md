# ADR 0059 — Metering and SCADA links: DNP3, DLMS/COSEM, M-Bus; devices that dial in; register books

**Status:** proposed, built · 2026-12-05. Asked by the owner on 2026-12-05 ("лінки для роботи з комерційними приладами обліку та SCADA: DNP3, DLMS/COSEM (IEC 62056), M-Bus … якщо сервер — клієнт і його вузол з'являється сам; якщо клієнт — як у Modbus вказуємо, куди стукаємо … дія «вичитати книгу регістрів», отримуємо її в платформі і з неї створюємо чи наповнюємо девайс вузлами … в реальному часі, без перезапусків чи перепідключень"). The framework hooks (part 1) are built; the links (part 2) follow this design. Touches ADR 0004 (driver framework), ADR 0024 (server kinds), ADR 0043 (official links), `docs/links.md`.

## Context

Commercial meters and SCADA outstations differ from the devices WYRM reads today in two ways.

1. **Who dials.** A Modbus TCP device waits for the link. A GPRS meter (DLMS/COSEM) or a DNP3 outstation on a cellular modem usually dials *out*: it opens a TCP session to a head-end that listens, and only then can it be read. The framework knew only connections that the operator fills with devices by hand (`add_device`).
2. **What is in the device.** A DLMS meter carries its own list of objects (the object list of its association: OBIS code, class, access rights), a DNP3 outstation answers an integrity poll with every static point it has, an M-Bus meter answers `REQ_UD2` with all its data records. The operator should not type these in: read the device's *register book* once, see it in the platform, pick what to poll, and the device's points appear and are polled at once, while the connection and the other devices keep running.

The reference `gencto/dnp3_plugin` (Dart over Step Function's `dnp3` crate) shows the master and outstation features wanted, but the crate it links is under a non-commercial licence; WYRM's links carry their codecs in the crate (BACnet, KNX, S7, SNMP, MikroTik), and so do these.

## Decision

### Part 1 — two framework hooks (built, `wyrm-link-sdk`)

- **An inbox of the link task.** `LinkCtx::post(ev)` (any `Any + Send` type, boxed by the SDK) hands an event from one of the link's own tasks to its link task, where `Link::on_event` runs it in order with sets and invokes (bounded like them; at most `EVENT_DEPTH` = 64 waiting). A refusal is `PostError {kind, event}` with the event given back and `kind` `Full` (busy), `Closed` (the link stopped) or `NotStarted` (during `start`). The events that waited together reach `Link::on_events` in one call (default: `on_event` on each, each with its own bound), so the framework adds a burst of arrivals with one re-plan per connection and one save of the tree. The owner tasks of the framework use it to change the tree, which only the link task may do.
- **Devices that dial in.** `Driver::listens(conn)` marks a *listening* connection: it is polled like any other (it is not an ADR 0024 server), and `Driver::arrivals(t)` (cancel-safe, awaited beside the owner's requests) reports each device that came: `Arrival<Self::Dev> {name, dev, display}`, the device's params typed. The framework adds it like `add_<kind>` on that connection — `dev.kind()` and `dev.to_map()` checked against the kind's schema, saved in `framework.tree`, declared, `New` then polled — unless a device of that name is there already (stopped or not: left as it is; so a driver may report every session it opens). `Driver::max_devices(conn)` (default 1000) bounds arrivals; one that is in the tree is never refused. The name is the driver's stable id of the device (`outstation_1024`, `meter_lgz0012345678`), and its params hold what the driver routes its polls by. Removing such a device is allowed; it comes back when it dials in again. A device whose session is gone fails its polls with `DriverError::Device("… not connected")`, so it shows `Failed` with that error and its points go `uncertain/stale` → `bad/comm_fail`, as any silent device.
- **A device action that imports a folder.** `Driver::reads_folder(action)` marks a device action (declared in `Driver::actions`) whose answer is a folder of points: the owner runs it (I/O, on the transport), the framework hands the answer to `Driver::convert_folder(action, answer)` and imports the folder like a device import (`Driver::device_imports`, ADR 0004 amendment 2026-11-26) on the link task, then replies the import's report (`name`, `created`, and the driver's keys). Nothing reconnects: the device is re-planned and the new points are polled at once. `FolderImport::merge` (new) *fills* a folder: only the point ids the device does not have are added (into the folder if it is there, else a new one), every point the device has keeps its params, value and history, and the ids left out are replied as `skipped`; `overwrite` (replace the folder) wins over it.
- Action names starting with `add_` stay the framework's; the book actions are `read_register_book` and `create_from_book`.

Tests: `crates/wyrm-link-sdk/tests/driver_dialin.rs` (a device that dials in appears once; `max_devices`; a book read becomes a folder; a merge fills it).

### Part 2 — the register-book workflow, the same in all three links

Every client device has two actions:

| Action | Level | What it does |
|---|---|---|
| `read_register_book {refresh?}` | `read` | Reads the device's own list (DLMS: object list of the current association; DNP3: integrity poll + device attributes; M-Bus: `REQ_UD2` over all telegrams) and answers it as a table `{columns, rows}` (the flow table value, ≤ 10 000 rows). The driver keeps the last book of each device on the transport until it closes, so `create_from_book` can use it without reading again. `timeout_ms` 120 000. |
| `create_from_book {select, folder, merge, overwrite, poll_s, refresh}` | `config` | `reads_folder`: picks rows of the kept book (read again first when `refresh` or when there is none) and answers them as one folder of points. `select`: `*` (default: every row that maps to a point) or comma-separated row ids, each may end in `*` (`1.0.1.8.*`, `ai_*`). `folder` (default `book`). `merge` (default `true`): fill. `overwrite` (default `false`): replace the folder. `poll_s`: the new points' poll period (default per link). |

A book row always has `id` (the point id it creates; a key segment), `address` (the protocol address as text), `name` (for people), `type` (`number`, `bool`, `string`, `enum`, `map`), `unit`, `access` (`r`, `rw`, `w`, `-`), `value` (as read, when the read gives one), `point` (`true` when a point can be made of the row) and `in_tree` is not given: the driver does not know the tree — `create_from_book` replies `skipped` instead. Point ids are made from the address so that a second read makes the same ids (`merge` then adds only what is new).

### Part 3 — DNP3 (`links/dnp3`, driver `dnp3`, IEEE 1815 master)

**Codec in the crate**: link layer (FT3: `05 64`, length, control, destination, source, CRC-16/DNP per block of 16), transport segments (FIR/FIN/seq), application fragments (request/response, CON, UNS, IIN), objects g0 (device attributes, v240–v255), g1 v1/v2, g2 v1–v3, g3 v1/v2, g4 v1–v3, g10 v2, g11, g12 v1 (CROB), g20 v1/v2/v5/v6, g21 v1/v2/v5/v6/v9/v10, g22, g23, g30 v1–v6, g32 v1–v8, g40 v1–v4, g41 v1–v4, g42, g43, g50 v1/v3, g51, g52, g60 v1–v4, g80 v1; qualifiers 0x00/0x01/0x06/0x07/0x08/0x17/0x28 (and 0x5B for g0). A sequence number per request; a response with another sequence is dropped and counted.

**Tree**

```
dnp3/
  <connection>                          kinds: tcp_client | serial_connection | tcp_listener
    status, error, diagnostics          (framework)
    sessions  (action, tcp_listener)    read: peer, outstation address, since, frames in/out
    <outstation>                        device, one per outstation address
      status, error, diagnostics
      read_register_book, create_from_book
      integrity_poll                    read: class 0 now; answers IIN and counts
      read_attributes                   read: g0 v254 → {name: value}
      time_sync                         write: LAN (record current time) or non-LAN (delay measure)
      enable_unsolicited / disable_unsolicited   write (classes 1–3)
      cold_restart / warm_restart       config
      <folder: book | by hand>
        <point>                         bi_<i> | dbi_<i> | bo_<i> | cnt_<i> | fcnt_<i> | ai_<i> | ao_<i>
```

**Connection kinds**

- `tcp_client {host, port = 20000, master_address = 1, timeout_ms = 3000}` — one channel to an outstation or a terminal server (several outstations by address).
- `serial_connection {port, baud = 9600, data_bits = 8, parity = none, stop_bits = 1, master_address = 1, timeout_ms = 3000}` — RS-232/485 multi-drop (`tokio-serial`, `Driver::choices` + `RESCAN` as Modbus).
- `tcp_listener {listen_host = "127.0.0.1", listen_port = 20000, master_address = 1, identify_by = link_address | peer_ip, identify_s = 10, allowed_peers = "", auto_add = true, max_devices = 100, timeout_ms = 3000}` — the master listens, outstations dial in (`listens`). A session is identified by the source address of its first frame (an unsolicited null response or a link status), or by the peer's IP with `peer_ip`; then `Arrival {name: "outstation_<addr>" | "ip_<a>_<b>_<c>_<d>", dev}` of params `{outstation_address, peer_ip}`. A second session of the same identity replaces the first. `allowed_peers`: comma-separated IPs or CIDRs; others are closed at once. Not loopback: `attr.warning` on `status` (ADR 0024: DNP3 without SAv5 has no authentication).

**Device (outstation)** `{outstation_address = 1024, peer_ip = "" (listener with peer_ip), integrity_s = 300, event_s = 5, unsolicited = false, time_sync = none | lan | non_lan, select_before_operate = true, ping_s = 30}`. The transport keeps one measurement image per outstation, filled by integrity polls (class 0), event polls (classes 1–3) and unsolicited responses (confirmed when asked). `poll` sends the read that is due (integrity first, else events) and answers the planned points from the image (`STALE_WHILE_WAITING = false`: values are events). A point whose flags lack ONLINE, or carry COMM_LOST, is `DriverError::Point` with the flags (`bad/device_error`, value kept). IIN `DEVICE_RESTART` → time sync if asked, and the restart bit is cleared (write g80 v1 index 7); `NEED_TIME` → time sync if asked; `CLASS_n_EVENTS` → the event read is due now.

**Point** `{type = binary_input | double_bit_input | binary_output | counter | frozen_counter | analog_input | analog_output, index, poll_s = 1, scale = 1, offset = 0, unit = "", writable = false, command = latch | pulse | close_trip, on_ms = 1000, off_ms = 0, ao_variation = int32 | int16 | float32 | float64}`. A `binary_output` set → CROB g12 v1 (latch on/off, pulse on, close/trip), an `analog_output` set → g41, select-before-operate or direct operate by the device param; a command whose status is not SUCCESS is `DriverError::Point` with the status name; the framework reads back. Only `binary_output` and `analog_output` with `writable` take `~set`.

**Book rows** (from the integrity poll): `id` (`ai_7`), `address` (`g30v1:7`), `name` (`Analog input 7`), `type`, `unit` (empty), `access` (`r`, outputs `rw`), `value`, `flags` (text), `variation`; plus one row per device attribute (`point: false`).

Simulator `wyrm-dnp3-sim` (feature `sim`): an outstation on TCP (server or dialling out to a listener), points of every type, events, unsolicited, CROB/AO, silence and wrong-sequence faults.

### Part 4 — DLMS/COSEM (`links/dlms`, driver `dlms`, IEC 62056 client)

**Codec in the crate**: the IEC 62056-47 wrapper (TCP, version 1, wports) and HDLC (IEC 62056-46: frame format type 3, CRC-16/X.25, SNRM/UA with negotiated sizes, I-frames with N(S)/N(R), segmentation, RR, DISC), ACSE (AARQ/AARE, LN referencing, conformance block, max PDU), xDLMS `Get-Request-Normal`/`-With-List`/`-Next` (block transfer), `Set-Request-Normal`, `Action-Request-Normal`, exception and confirmed-service errors, A-XDR data (null, array, structure, boolean, bit-string, double-long(-unsigned), octet-string, visible-string, utf8-string, bcd, integer, long, unsigned, long-unsigned, compact-array (read), long64(-unsigned), enum, float32, float64, date-time, date, time). Authentication: `none` and `low` (LLS password, a secret). HLS (`hls_gmac`, security suite 0, AES-GCM-128 with ciphered APDUs) is the next step, not in the first build (built 2026-12-13, see "Amendment 2026-12-13").

**Tree**

```
dlms/
  <connection>                          kinds: tcp_connection | serial_connection | tcp_listener
    status, error, diagnostics
    sessions  (action, tcp_listener)
    <meter>                             device = one logical device behind an address
      status, error, diagnostics
      read_register_book, create_from_book
      read_object {obis, class_id, attribute, element?}   read: one Get, answered decoded
      write_object {obis, class_id, attribute, value}     config
      invoke_method {obis, class_id, method, args?}       config
      read_clock                        read: 0.0.1.0.0.255 attr 2
      set_clock                         write: to the host's UTC time, with the meter's deviation
      read_profile {obis, from?, to?, max_rows = 1000}    read: profile generic buffer, range by date
      <folder: book | by hand>
        <point>                         id = the OBIS code (`1.0.1.8.0.255`), `.a<n>` for another attribute
```

**Connection kinds**

- `tcp_connection {host, port = 4059, framing = wrapper | hdlc, timeout_ms = 5000}`.
- `serial_connection {port, baud = 9600, parity = none, …, optical = false, timeout_ms = 5000}` — HDLC on RS-485, or an optical probe (with `optical`, the IEC 62056-21 mode E opening: `/?!`, identification, `ACK 2 <baud> 2`, then HDLC at the agreed rate).
- `tcp_listener {listen_host = "127.0.0.1", listen_port = 4059, framing, identify_by = logical_device_name | serial_number | peer_ip, client_address = 16, auth = none | low, password (secret), allowed_peers, auto_add = true, max_devices = 1000, identify_s = 30, timeout_ms}` — meters dial in. On each session the link associates with the connection's credentials and reads the identity (`0.0.42.0.0.255` LDN or `0.0.96.1.0.255` serial number), then `Arrival {name: "meter_<identity in lower case, other characters as _>", dev}` of params `{identity, server_address, client_address, auth}` (the password is not in an arrival: a dialled-in device uses the connection's own). A meter that pushes (`DataNotification`) is identified by the push's content when it carries the identity.

**Device (meter)** `{server_address = 1, physical_address = 0 (HDLC lower address; 0 = none), client_address = 16, auth = none | low, password (secret), identity = "" (listener), max_pdu = 1024, max_list = 10, keep_open = true, ping_s = 60}`. One association per device, opened when first needed and kept while `keep_open` (else released after each poll); a refused association (`AARE` result) is `DriverError::Device` with the diagnostic. Ping: Get of the clock attribute.

**Point** `{obis, class_id = 3, attribute = 2, element = "" (a dot path into a structure or array: "0", "1.2"), scaler = auto | none, unit = "", poll_s = 60, writable = false}`. `plan` groups a device's points into `Get-Request-With-List` of `max_list` (the device param) and falls back to `Normal` when a meter refuses lists. With `scaler = auto` the scaler-unit (attribute 3 of classes 3, 4, 5; attribute 4 of class 4 for its own scaler) is read once per plan and applied (10^scaler) and the unit taken from the COSEM unit table when `unit` is empty. Values: numbers as numbers, octet-strings that are date-times as ISO 8601 text (UTC when the deviation is given), visible strings as text, other octet-strings as hex, structures and arrays as arrays (or one element by `element`). A data-access-result error is `DriverError::Point` with its name. `writable` points take `~set` through `Set-Request-Normal` with the type of the last value read (refused before the first read).

**Book rows** (object list, attribute 2 of `0.0.40.0.0.255`; class 15): one row per object, `id` = its OBIS code with dots, `address` (`3/1.0.1.8.0.255/2`), `class_id`, `version`, `name` (from a table of common OBIS codes: `1.0.1.8.0.255` "Active energy import (+A), total", …; else the class name), `type`, `unit` and `value` (read for the first `with_values` = 200 objects of classes 1, 3, 4, 5, 8: their value attribute and scaler-unit), `access` (of the value attribute, from the access rights), `point` (`true` for classes 1, 3, 4, 5, 8, 70: value attribute 2; profile generic (7) and the rest `false`: `read_profile` reads them).

Simulator `wyrm-dlms-sim`: a meter on TCP (wrapper or HDLC; listening or dialling out), association with none/low, an object list of ~40 objects (energies, voltages, currents, power, clock, LDN, serial, a load profile), lists, block transfer, set, action, faults (refused association, silence, broken frame).

### Part 5 — M-Bus (`links/mbus`, driver `mbus`, EN 13757-2/-3 master)

**Codec in the crate**: frames (single character `E5`, short `10 C A CS 16`, control and long `68 L L 68 … CS 16`), `SND_NKE`, `REQ_UD2` with the FCB toggled for the next telegram, `SND_UD` (selection CI `52`, application reset CI `50`, set primary address), `RSP_UD` with CI `72` (and `76`, `7A` short header), fixed data header (identification number BCD, manufacturer, version, medium, access number, status, signature), data records (DIF/DIFE: function, storage number, tariff, subunit; VIF/VIFE: primary table, extension tables `FB`/`FD`, plain-text VIF, orthogonal VIFEs; data in int 8/16/24/32/48/64, BCD 2–12, real32, variable length, date (type G), date-time (type F)), `DIF 0F/1F` manufacturer data and "more records follow". Units from the VIF tables (Wh, J, m³, kg, s/min/h/days, W, J/h, m³/h, m³/min, m³/s, kg/h, °C, K, bar, HCA, …) with the 10^n of the VIF applied.

**Tree**

```
mbus/
  <connection>                          kinds: serial_connection | tcp_connection
    status, error, diagnostics
    scan_primary {from = 0, to = 250, add = false}       config: SND_NKE + REQ_UD2 per address
    scan_secondary {mask = "FFFFFFFF", add = false}      config: wildcard selection, collisions split
    <meter>                             device: a primary or secondary address
      status, error, diagnostics
      read_register_book, create_from_book
      read_now                          read: REQ_UD2, the header and all records (as the book)
      application_reset                 write
      set_primary_address {address}     config
      <folder: book | by hand>
        <point>                         id from the record: energy_wh, volume_m3_s1, flow_temperature_c, … ; header fields as hdr_*
```

A scan answers what it found (`address`, `id`, `manufacturer`, `medium`, `version`, `status`); with `add: true` every meter found is added as a device by the same path as a dial-in (`listens`, `arrivals`: the scan puts them on the transport's queue), named `meter_<id>` (secondary) or `meter_p<address>` (primary).

**Connection kinds**

- `serial_connection {port, baud = 2400, parity = even, data_bits = 8, stop_bits = 1, timeout_ms = 1500, retries = 2}`.
- `tcp_connection {host, port = 10001, timeout_ms = 3000, retries = 2}` — a transparent M-Bus gateway.

**Device (meter)** `{addressing = primary | secondary, primary = 1, secondary = "" (8 BCD digits, or `id.mmmm.vv.mm` hex with `F` as wildcard), reset = snd_nke | application_reset | none, max_telegrams = 8, ping_s = 300}`. A poll of a device is one read cycle: select (secondary), `REQ_UD2` until no "more records" (≤ `max_telegrams`), all records parsed; the device's points answer from it. No ACK at all: `DriverError::Device`; a broken checksum is retried `retries` times, then `Device`.

**Point** `{record = "" (the DIB+VIB in hex without data, `0C13`, or a header field `hdr.status`, `hdr.access_number`, `hdr.id`, `hdr.manufacturer`, `hdr.medium`, `hdr.version`), occurrence = 1 (the n-th record with that DIB+VIB), telegram = 0 (0 = any), poll_s = 900, scale = 1, unit = ""}`. Read only: M-Bus has no standard value write (`~set` refused); `set_primary_address` and `application_reset` are actions.

**Book rows**: one per record of all telegrams plus the header fields: `id` (from the VIF description, unit, storage, tariff and subunit: `energy_wh`, `energy_wh_s1`, `volume_m3_t2`, `flow_temperature_c`, `on_time_h`, …; a second record with the same id gains `_2`), `address` (DIB+VIB hex), `name` (`Energy, storage 1`), `function` (`instant`, `max`, `min`, `error`), `storage`, `tariff`, `subunit`, `type`, `unit`, `value`, `access` `r`, `point` `true` (manufacturer data `false`).

Simulator `wyrm-mbus-sim`: a bus on TCP with several meters (heat, water, electricity), primary and secondary addressing, multi-telegram answers, collisions on a wildcard selection, faults (silence, broken checksum).

### Common rules

- Every link: driver framework, `FOLDERS = true`, `DIAGNOSTICS = true`, in-crate codec with fixed vectors from the standards or well-known captures, all I/O under timeouts, sequence or frame-count checks so a late reply is never taken for the next request, nothing logged above `trace` of values or secrets.
- Run from `wyrmd` as builtins (`crates/wyrmd/src/embedded.rs`) and as process binaries (`wyrm-link-<name>`, feature `bin`), entries in `links/official.json`, guides `docs/dnp3.md`, `docs/dlms.md`, `docs/mbus.md`.
- A listener that serves beyond loopback says so (`attr.warning`); listeners refuse peers outside `allowed_peers` when it is set.

## As built (2026-12-05)

Where the links differ from the design above, and why:

- **Serial port param.** DNP3 and DLMS name it `serial_port`: `Driver::choices` goes by param name across all connection kinds, and the TCP kinds have a numeric `port`; they list the host's ports and offer `rescan`. M-Bus keeps `port` and offers no port list, for the same reason.
- **Points from a book are read only** (`writable = false`) until the operator edits them: no output becomes commandable by a book import.
- **DNP3**: a device of a listener identified by `peer_ip` is `ip_<a>_<b>_<c>_<d>`, talked to at 1024 when no frame tells its address within `identify_s`; the ping is a link-layer REQUEST_LINK_STATUS; event timestamps are not carried into values (the last value of a point wins); no freeze commands, file transfer or data sets.
- **DLMS**: the listener also has `server_address` (the association that reads the identity); class 5 takes its scaler from attribute 4 (Blue Book); `write_object` and point writes read the attribute first and write with its A-XDR type; `read_register_book {refresh = false, with_values = 200}` answers the kept book unless `refresh`; `invoke_method` takes `args_type`; no short-name referencing, push or Set/Action in blocks.
- **M-Bus over RS-485** (owner, 2026-12-05: "для мбасу слід додати роботу також з rc485"): a third connection kind `rs485_connection` beside `serial_connection` and `tcp_connection`. Same frames and master; the line is half duplex: `direction` `auto | rts | rts_inverted` (RTS driven by the link through `serialport`, held for the request's time on the wire plus `after_ms`, `before_ms` before the first byte), `echo` (the adapter's copy of the request read and dropped; a different copy is another sender). The kernel's RS-485 mode (`TIOCSRS485`) is not set by the link: it needs an `ioctl` and the workspace denies `unsafe`; a UART set up that way runs as `auto`.
- **M-Bus**: `read_register_book` reads again by default (`refresh = true`); book and scan tables carry extra columns (`telegram`, `occurrence`; `primary`, `error`); `set_primary_address` does not change the device's params (its answer says to edit `primary`); no CI 73/77 answers; no driver counters beyond the standard diagnostics (a counter table would be a counted C6 hit).
- **Review of 2026-12-05 (optimization and typing, owner: "все по порядку")**:
  - SDK: arrivals waiting behind one another are one batch (`Link::on_events`): one replan per connection and one save; `LinkCtx::post` returns `PostError {Full | Closed | NotStarted}` with the event; `Arrival<Dev>` carries the typed device; sessions of stopped devices are not posted.
  - DNP3: a channel takes frames only from outstations it addressed (or the identified listener session), others dropped and counted before any state; the image is per session, cleared on a new one and capped at 10 000 points; per-outstation state keyed by `Identity` (`peer_ip` listeners no longer mix outstations with one link address).
  - DLMS: listener sessions bounded by `max_devices`, one per identity, those no device asks for closed after `identify_s`, broken ones pruned; a session keeps only a type template (≤ 4096) of polled writable points, not values; refused Set graded like Get, a non-credential association refusal is `not_supported`, a DM to SNRM `disconnected`.
  - M-Bus: points answered through an index built once per read cycle; noise dropped in one step; typed C/CI, data field, id, medium, scan states and `BusError` kinds.
  - All three: protocol codes as wire enums or typed newtypes, typed errors instead of `String`.

## Amendment 2026-12-13 — DLMS HLS GMAC

Owner, 2026-12-13: HLS GMAC first of the open items (most commercial meters take no management client without it). Built in `links/dlms`:

- `src/cipher.rs`: security suite 0 with the global unicast key — AES-GCM-128 with 12-octet tags (RustCrypto `aes-gcm` 0.10 on `aes` 0.8, already in the workspace for SNMP; no codec of our own for the cipher), security control `0x10`/`0x20`/`0x30` (a broadcast or dedicated key, compression and other suites refused), glo APDUs, `f(StoC)`/`f(CtoS)` with the tag checked in constant time. Vectors: the worked example of the Green Book (authenticated, encrypted, both).
- `auth = hls_gmac` on a meter: secrets `block_key` (EK) and `auth_key` (AK), 32 hex digits, beside `password`; `system_title` (default `5759524D00000001`), `security` (`authenticated_encrypted` | `authenticated` | `encrypted`), `invocation_counter` (default `0.0.43.1.0.255`: read through the public client of the same logical device before each association, plus one and never below a counter the session has used; empty: kept by the link from the clock — 8 per second since 2026-01-01 UTC, never below a counter the process has used, refused while the clock is not set — because the counter is the IV of AES-GCM and `Driver::open` has no `data_dir` to store one in: a counter from 1 on each connection would use every IV again). Every new param has a default, so stored trees load unchanged.
- Association: AARQ with the ciphered LN context, calling-AP-title, mechanism 5, a random CtoS of 16 octets and a glo-initiateRequest; the AARE's title, StoC and glo-initiateResponse; then pass 3 and 4 by `reply_to_HLS_authentication` (method 1 of `0.0.40.0.0.255`). A failure of either pass removes the association (`Refused::ClientAnswer`, `Refused::MeterAnswer`: `permission_denied` for actions). The client's counter is never used twice (the f(StoC) of pass 3 takes its own). Every answer of a ciphered association is checked: tag, the agreed protection, a meter counter above its last (late and replayed answers refused); only an exception response may come plain. The InitiateResponse is held to the agreed protection too, and an AARE with the client's own system title or challenge is refused (`Refused::Reflected`).
- A TCP listener keeps `none`/`low` for reading identities; its meters may use `hls_gmac` with their own keys.
- Simulator: `Meter::with_hls`, the counter object, an old counter refused, the public client limited to the counter, `forge_hls_answer`, `hls_fault` (`HlsFault`: an echoed challenge, an old counter, a plain answer, another protection, a changed tag); binary `--hls` with `DLMS_SIM_EK`/`DLMS_SIM_AK`. Tests: `hls_gmac_*` in `links/dlms/tests/sim.rs` (wrapper and HDLC, a write, the book in blocks, wrong keys, a forged answer, the three policies, counters, each check of an answer with the fault that it refuses).
- Not in it: dedicated key, broadcast key, suites 1/2, other HLS mechanisms, key transfer, general ciphering; not yet run against Gurux or a real meter.

## Amendment 2026-12-16 — DNP3 event times, counter freezes and TLS

Owner, 2026-12-16: the roadmap "in order, new solutions and fixes of old ones"; for DNP3 the gaps by value: event times and freezes first, then TLS, the outstation side, SAv5 last. Built (event times, freezes, TLS):

- **SDK hook `Driver::poll_readings`** (`wyrm-link-sdk`): a poll answers `Reading {point, value, at_us}`; a point may answer several, in order, each published as its own sample with `t = at_us` (spec 03: `t` is the time of the measurement), `None` = when read. `t` of a point only grows, because a subscriber (`wyrm-client`) takes only a sample newer than the one it has: a device time is kept when it lies after the point's last sample and not after the host's clock; a changed value of the same moment (under 1 ms before the last sample) goes 1 µs behind it; any other, and the first value of a point in a run of the link, is stamped with the host's time (`framework/status.rs`, `next_time`; tests `crates/wyrm-link-sdk/tests/driver_times.rs`). The default wraps `Driver::poll` (every reading `untimed`), so no other driver changes; the framework polls (and reads back after a write) through it only. A reading that repeats the point's last value and quality is not published, as before.
- **DNP3 events as samples.** The channel keeps the events (g2, g4, g11, g22, g23, g32, g42) of the points a poll has read (`Out::wanted`, filled by each poll) since that point's last poll, at most `MAX_PENDING` = 32 per point (the oldest go; the image keeps the last value regardless). A poll answers each point's events, then the image value (a repeat of the last event is not published). An event's time (absolute or CTO-relative) is the sample's time when the device param `event_time` (default true) is on and the time is plausible (from 2000-01-01 to the master's clock: an outstation whose clock was never set sends 1970); else the time it was read. An event burst between two framework reads is no longer cut to its last value.
- **Freeze.** Function codes 7–12 in `app::Function`. Device params `freeze_s` (default 0 = never; the session's schedule starts at its first poll, the first freeze one period later) and `freeze_clear` (FREEZE_CLEAR instead of IMMED_FREEZE). Device actions `freeze {start?, stop?}` (write), `freeze_and_clear {start?, stop?}` (config: it resets counts), `freeze_at_time {at_ms?, interval_s, start?, stop?}` (write; g50 v2 then g20 v0; the outstation freezes by itself). After an immediate freeze the frozen counters (g21 v0, the range or all) are read into the image. The acknowledged forms only; a poll may now send seven requests (`poll_timeout` = 8 × `timeout_ms` + 1 s).
- Simulator: events g22 v5 and g23 v5 with time, `event_time_ms` (the time of new events), `freeze` (frozen counter = counter, then 0 with clear), the `_NR` forms, FREEZE_AT_TIME recorded (`freeze_at`). Tests `every_event_is_a_sample_with_the_outstations_time`, `periodic_freeze_and_clear`, `freeze_actions`, unit test `events_of_wanted_points_wait_for_the_poll`.
- **TLS** (IEC 62351-3): `links/dnp3/src/tls.rs`, the same params and checks as the `iec104` link (ADR 0064, PR #274): `tcp_client {tls, ca_pem, server_name, cert_pem, key_pem (secret)}` (TLS client; `ca_pem` required), `tcp_listener {tls, cert_pem, key_pem, client_ca_pem}` (TLS server for outstations that dial in; with `client_ca_pem` mutual, else any peer and `attr.warning` off loopback). Handshakes under `timeout_ms`; a listener's in the session's own task after `allowed_peers`, a refused peer never a session. rustls with the ring provider, TLS 1.2/1.3. Amendment 2026-12-17: the two copies are now one module, `wyrm_link_sdk::tls62351` (`crates/wyrm-link-sdk/src/tls62351.rs`, SDK feature `tls62351`), re-exported by both links as `tls`; params, error texts and behaviour unchanged, the param structs and defaults stay in each link. Simulator `sim::listen_tls`/`sim::dial_tls`; tests `tests/tls.rs` (rcgen CA: mutual TLS both ways, no certificate, another CA, a certificate of a foreign CA, param checks, key never shown).
- **Interop**: `links/dnp3/tests/interop.rs` (ignored unless `DNP3_INTEROP_OUTSTATION` names a build of `tool/dnp3-interop/outstation.cpp`) runs the master against opendnp3 3.1.2: plain TCP, mutual TLS (OpenSSL server) and dial-in to `tcp_listener` all pass with no change to the link (2026-12-16). Not in CI: opendnp3 is a C++ build.
- **Outstation side** (owner, 2026-12-16: "двигаємось далі по списку", after the interop): a connection kind `tcp_server` (ADR 0024 server kind), `src/outstation.rs` (the owner's side: served objects per outstation address, per-session event buffers and unsolicited state, response building and fragmenting) and `src/session.rs` (one task per master: link and transport layers, fragments sent one by one with their confirms, unsolicited responses, one in flight per outstation address, sent again every `timeout_ms` until confirmed). A master quiet for `keep_alive_s` (60) is asked for its link status and its session ends without an answer within `timeout_ms`; a write takes `timeout_ms` at most. A command request with one object refused changes nothing, and its other objects are answered NON_PARTICIPATING. Every application request goes through `Driver::remote`/`apply_remote`, so reads, commands and the tree's sets are applied in one order; the answer goes out after the framework published what it changed. Points gain `writable_by_master` and `event_class`; `ao_variation` also picks the served analog variation. Events are per master session (DNP3 events are confirmed by one master; two masters each get every event). A point the tree never set is served with RESTART and without ONLINE rather than left out: a DNP3 range has no gap, and RESTART is the standard's "no valid value yet". FREEZE_CLEAR, restarts and FREEZE_AT_TIME are refused (a master must not clear or restart what the tree owns). Tested with the link's own master and with opendnp3 3.1.2 as the master (TCP, mutual TLS); guide `docs/dnp3.md` §11.
- Not in it: a freeze schedule aligned to the wall clock by the master (use `freeze_at_time`), the outstation's own freeze schedule, g21/g23 with time as values of a separate point.
- **Secure Authentication v5** (the last item of the owner's list): `links/dnp3/src/sav5.rs`, IEEE 1815-2012 clause 7 with symmetric update keys. Function codes AUTH_REQUEST (0x20), AUTH_REQUEST_NO_ACK (0x21, never sent) and AUTH_RESPONSE (0x83); objects g120 v1 (challenge), v2 (reply), v3 (aggressive mode), v4 (key status request), v5 (key status), v6 (key change), v7 (error), v9 (MAC). Crypto from RustCrypto already in the workspace (`aes` for RFC 3394 key wrap written in the crate, `hmac` + `sha1`, HMAC-SHA-256 through `wyrm_core::mac`; randomness from `wyrm_core::rand`, which fails closed). Wire layouts and MAC inputs as IEEE 1815 A.45 and as opendnp3 2.x `secauth` built them: the reply's MAC covers the challenge fragment then the critical request fragment, both as sent; the key change wraps `len · control · monitor · key status object` padded to 8 octets; the key status after it carries the MAC of the whole key change request under the new monitoring key; aggressive mode's MAC covers the last challenge then the request up to the MAC value (the g120v9 header included).
  - **Master**: device params `sav5`, `sav5_user` (1), `update_key` (secret, 32 or 64 hex digits; required with `sav5`), `sav5_allow_sha1` (false), `sav5_key_change_s` (900), `sav5_key_change_count` (1000), `sav5_aggressive` (false). The channel task (`Chan::request_with`) keeps one `sav5::Master` per outstation for the channel's life: a request first changes the keys when due (none, interval, count, after any refusal), answers one challenge, or goes in aggressive mode once a challenge was answered with the current keys. The MAC algorithm is the outstation's choice; SHA-1 only when allowed. Any refusal is `ChanError::Auth` → a device error with the reason (AUTHENTICATION_FAILED, a wrong MAC, a key status other than OK, an outstation without SAv5); the keys go and the next request starts again.
  - **Outstation side**: `tcp_server` params `sav5`, `sav5_user`, `update_key`, `sav5_mac` (default HMAC-SHA-256/16), `sav5_key_change_s`/`_count` (keys expire at twice), `sav5_aggressive`. Each master session (`session.rs`) runs a `sav5::Outstation` per served address before the owner sees a request: critical requests (all but READ, CONFIRM and DELAY_MEASURE) are challenged and forwarded only after a good reply or as a good aggressive request; stale or replayed replies and sequences are refused (g120v7) or dropped. The simulator takes the same (`sim::Config::sav5`, `--sav5-key-file`).
  - Diagnostics `auth_challenges`, `auth_key_changes`, `auth_aggressive`, `auth_failures` (connection and device; the server's from shared atomics).
  - Tests: RFC 3394 and RFC 4231/2202 vectors, unit tests of both state machines (replays, stale challenges, another key, SHA-1 refusal), `tests/sav5.rs` end to end (simulator and the link's own outstation). No interop: opendnp3 3.x has no SAv5 and its 2.x `secauth` was not built; no public message vectors were found.
  - Not in it: asymmetric or authority update key changes (g120v8, v10–v15), several users, AES-GMAC, the master challenging an outstation's critical responses, g121/g122 statistics objects.

## Amendment 2026-12-16 — DLMS pushes (data notifications)

Owner, 2026-12-16: the next item of the links roadmap ("рухаємось далі по списку"), the DLMS gaps, push first. Built in `links/dlms`:

- `src/push.rs`: `DataNotification` (`0F`, long-invoke-id, the date-time absent (`00`) or 12 octets after `0C`, also after `09 0C` or `01 0C` as meters send it, one `Data` body) plain or in a `general-glo-ciphering` APDU (`DB`, the sender's system title, suite 0 with the global unicast key, `cipher::open`). Checked against notifications of Gurux DLMS (`gurux_dlms` 1.0.208 for Python, `GXDLMSNotify`/`GXDLMSSecureNotify`, plain with and without a time, authenticated, authenticated and encrypted): read alike, and what this crate seals is byte for byte what Gurux sent.
- The session keeps a notification wherever it comes: a wrapper frame from any port to any client, an HDLC UI frame (`13` or `03`) to any address, during a request or between requests (`Session::drain` reads what is there without waiting); at most 64 per stream, the oldest dropped and counted. No framework hook: a point of pushes is still polled by the framework, and its poll reads the kept notifications instead of the meter (a push shows within the point's `poll_s`).
- Point params `source` (`poll` | `push`), `push_index` (the element of the body, the place in the push object list), `push_setup` (only notifications of that setup, told by the body's first element, the setup's logical name); meter param `push_timeout_s` (0: never). All with defaults, so stored trees load unchanged. A plan polls its polled points as before and takes its push points from an image per meter (the last notification of each setup, ≤ 16 setups; a ciphered one's counter must grow). `scaler` auto reads the `scaler_unit` once through an association when one opens; else the point says to give `scaler` none.
- Keys: `block_key`/`auth_key` open ciphered notifications whatever `auth`; with `auth` hls_gmac a plain notification, or one weaker than `security`, is refused; with `auth` none or low, a meter that has both keys or is known by its system title must send at least authenticated ones (with that title). The highest counter taken is in memory only (a limit, `docs/dlms.md` §10).
- Listener: `identify_by = system_title` identifies a session by the system title of its first ciphered notification, without an association (a meter that only pushes); arrivals get `ping_s` 0. Notifications of a session that closes before a poll took them are kept for its identity (≤ `max_devices` identities, 64 each), so a meter that dials, pushes and hangs up feeds its points.
- Actions on a meter: `recent_pushes` (read), `read_push_setup {setup}` (read), `create_from_push {setup, folder, merge, overwrite, poll_s}` (config, a folder import like `create_from_book`).
- Simulator: a push setup object, `Meter::notification`, `Sim::push`, `sim::push_once` (dial, push, hang up), binary `--push-every`, `--push-only`. Tests `pushed_values_over_wrapper_and_hdlc`, `pushes_go_bad_after_the_push_timeout`, `ciphered_pushes_take_the_meters_keys`, `the_push_setup_makes_points`, `a_meter_that_only_pushes_dials_in_by_its_system_title`.
- Not in it: pushes over UDP (DLMS/COSEM UDP wrapper, NB-IoT meters), general-ciphering and dedicated keys, the notification's time as the values' time (waits for a framework hook that takes a time per value), configuring a meter's push setup beyond **Write object**.
- Set and Action with blocks (the second DLMS gap, the same day, "go ahead"): a Set or Action request longer than the meter's PDU goes as `Set-Request-With-First-Datablock`/`-With-Datablock` or `Action-Request-With-First-Pblock`/`-With-Pblock` when the AARE grants `block-transfer-with-set`/`-action` (conformance bits 12, 13; the link always proposed them), each block acknowledged before the next, one invoke id for the request, cut so a ciphered block fits; a meter without them gets no request longer than its PDU (an error, nothing sent). Request frames checked against Gurux DLMS (`xdlms::tests::long_requests_as_gurux_sends_them`); simulator object `0.0.128.0.0.255`, tests `long_sets_and_actions_go_in_blocks`, `a_meter_without_long_sets_refuses_a_long_value`.

## Amendment 2026-12-21 — DLMS: protected release, failed HLS, the shared public client

Follow-ups of the review of the HLS build (issue #269). Built in `links/dlms`:

- **Protected release.** The RLRQ of a ciphered association carries the AARQ's InitiateRequest again as a `glo-initiateRequest` with the next counter (`acse::rlrq`, `Session::rlrq`); the RLRE is read (`acse::read_rlre`) and its `glo-initiateResponse`, when there, checked like every answer (keys, the agreed protection, a counter above the meter's last). Over HDLC the protected RLRQ goes before the DISC. Always on for a ciphered association (Gurux's default too: the conformance tests expect it); plain associations are released as before. Vectors: the RLRQ and RLRE of the Green Book's examples with a ciphered application context.
- **A failed HLS authentication** (decision): an association the meter accepted (AARE) but that failed after it — pass 3, pass 4, a reflection, an InitiateResponse the link cannot open — is not established on the client and may be pending on the meter, so the link releases it (protected RLRQ; over HDLC RLRQ while the link is up, then DISC) before it reports the failure. One try within the timeout; the association is closed, never the stream (other meters share it); nothing is sent after a refused AARQ, a timeout or a lost stream.
- **The public client is shared.** A stream's session is owned by the connection's owner task (ADR 0004), so requests never interleave; what was wrong is that the counter read sent an AARQ on, and then released, an association of client 16 another meter of the connection held. The read now uses an open one and leaves it open, and opens and releases its own only when none is open.
- `f(StoC)`/`f(CtoS)` checked against the Green Book's HLS GMAC example (`cipher::tests::green_book_hls_vectors`).
- Simulator: one association per client and server address of a stream (it had one per stream), the protected release, `Meter::strict_release` / `--strict-release` (a plain RLRQ of a ciphered association discarded), counters `releases`, `protected_releases`, `releases_refused`, `reassociations`, `disconnects`.
- Still open: a run against Gurux or a real meter; what real meters do with a pending association is known from the standard only.

## Amendment 2026-12-21 — DLMS: an association in doubt is released

Owner's request after the review above. Observed and confirmed by tests against the simulator before the change: `Session::settle` forgot an association after a timeout or a protocol error without releasing it. Over the wrapper the next request then sent an AARQ for an association the meter still held (`reassociations` 1 for an association without ciphering, an HLS one and the public client's of the counter read). A second defect showed with a late answer: the plain RLRQ and every AARQ took the first APDU from the meter's address as their answer, so the late answer of the timed-out request was read as the AARE (`AARE: not an AARE`).

- **Rule.** An association a request of which got no answer within `timeout_ms`, or an answer that does not fit, is in doubt: the meter may still hold it. The DLMS model (Green Book, application association release) ends an association by A-RELEASE or by disconnecting the supporting layer. Over the wrapper the supporting layer is the TCP connection, which other meters of the connection share, so the link releases: one RLRQ (protected for a ciphered association, the same `Session::leave` as every release) within `timeout_ms`, before the association is forgotten and the failure reported. A release that fails is logged, not reported. Over HDLC nothing changes: the SNRM of the next request is the disconnect of the supporting layer for that meter alone. The same rule as the failed HLS authentication of the amendment above: one try, the association is closed, never the stream.
- **Where.** `Session::request_as` (every request of an open association: polls, writes, actions, pass 3, the counter read through the public client, shared or its own) and a long Set or Action that broke off (`Session::forget`). Pass 3 that was unanswered is released there and not a second time by `associate_hls`.
- **Not for an AARQ without an answer**: no association was open on the link's side, and a meter that is away would cost two timeouts every poll. The rule "nothing is sent after a refused AARQ, a timeout of the AARQ or a lost stream" stays.
- **A release without an answer** does not close the stream (decision). The driver keeps a connection open after a meter's timeout (`SessionError::Timeout` is a device error, a broken stream alone is the connection's), and closing it would fail every other meter of the connection for one silent meter. The meter is left to its own inactivity timeout; the next AARQ may find the association open.
- **Late answers.** The wrapper matches by addresses only, so answers are told by what they are: `Session::exchange` takes only the APDU with the expected tag (RLRE for an RLRQ, plain too; AARE for an AARQ) and skips and counts the rest; a request takes only its invoke id, as before. An AARQ answered by something else and no AARE keeps its error (`AARE: not an AARE`), now after `timeout_ms`.
- **Cost.** A request that goes unanswered over the wrapper takes up to 2 × `timeout_ms` once; the driver's `io_timeout` (3 × + 1 s) and `poll_timeout` cover it.
- **Counted** in `session::Stats::doubt_releases` (the session, for tests and logs). No new node or column: the link's diagnostics are the framework's (`requests`, `errors`, `timeouts`, …) and the `sessions` table shows frames only.
- Simulator: `Meter::lose_answers`, `Meter::hold_answers` (wrapper only). Tests `an_unanswered_request_releases_its_association` (none, LLS, HLS; HDLC unchanged), `a_late_answer_is_not_the_answer_to_the_release`, `an_unanswered_counter_read_releases_the_public_association`, `a_protocol_error_releases_the_association`, `an_unanswered_pass_3_releases_the_pending_association_once`, `a_release_that_goes_unanswered_keeps_the_stream`, `an_aarq_answered_by_something_else_is_not_a_timeout`. `Meter::standard` keeps its objects in `standard_objects` (a move).
- Not verified: no real meter and no Gurux run. Unknown from a device: whether a meter answers an RLRQ while it still works on the request that timed out, how it treats an AARQ for an association it holds, its inactivity timeout. A ciphered answer that arrives after the next association is open still fails the request it arrives in (an old counter) and that association is released in turn; not changed here. The broken-off long request (`forget`) has no test of its own.

## Consequences

- Any framework driver can now let devices appear by themselves (dial-in, a bus scan) and can fill a device from what the device says it has, at runtime.
- Arrived devices are saved like added ones: after a restart they are there (`Failed`, "not connected") until they dial in again.
- A book read holds the connection's action slot for up to 120 s: other devices of a serial line wait (it is one line); the polls that waited longer than `stale_misses` periods go `uncertain/stale` meanwhile.
- Not yet: DNP3 SAv5 beyond symmetric update keys, DLMS pushes over UDP and HLS beyond GMAC with suite 0, DLMS server, wireless M-Bus and M-Bus slave mode.

### Amendment 2026-12-22: the counters of DLMS HLS are kept on disk

`Driver::keep_in(dir)` tells a driver the link's `data_dir` once at each start. `links/dlms` keeps there, in `dlms.counters` (`wyrm-dlms-counters/1`: a hash of the encryption key and the system title, a counter none was used at or above, and the last one an association was opened with), what it has used, reserved 4096 ahead with `fsync` and a rename. One book of the process gives each counter of a key once, to every association and connection, in memory when there is no directory. An association starts at the higher of the book's next and the meter's or the clock's. A counter read from the meter is taken up to 2^26 above the last proven one, or up to 3·2^30 while none is; above that it is refused before anything is written. The order stays reserve, then send, also before the association is proven. There is no reset for a key: new keys are a new row. This replaces "no `data_dir` to store one in" above. The counter in the meter's `f(CtoS)` must be above the one of its InitiateResponse. A file that cannot be read or written is logged, and a write is tried again; the association goes on from the clock or the meter.

## Alternatives

- **Step Function's `dnp3` crate** (as `gencto/dnp3_plugin`): complete and tested, but non-commercial licence; rejected for the broker.
- **Arrivals as a root action an operator confirms** (quarantine-like): safer, but the owner asked that the node appear by itself; `allowed_peers`, `auto_add` and `max_devices` bound it instead.
- **Keeping the book in the tree** (a leaf per row): thousands of nodes nobody polls; the book is an answer, and `create_from_book` turns the chosen rows into points.
