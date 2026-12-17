# ADR 0067 — EtherNet/IP link: CIP explicit messaging, Logix tags

**Status:** proposed, built · 2026-12-16. Item 4a of the links roadmap the owner approved on 2026-12-16 ("Запускаємо в роботу по порядку потрібні і нові рішення"): an EtherNet/IP (CIP) link that reads and writes the tags of Allen-Bradley Logix controllers. Touches ADR 0004 (driver framework), ADR 0059 (register books), ADR 0043 (official links), `docs/links.md`.

## Context

Rockwell ControlLogix, CompactLogix and GuardLogix controllers (and the Logix-compatible Omron NJ/NX and Micro800 families) are the most common PLCs in North American plants. They speak EtherNet/IP: the CIP object protocol carried in an encapsulation layer over TCP 44818. Their data is reached by *symbolic* tag names (`Motor1.Speed`, `Program:Main.Count[3]`), not by memory addresses as in S7 or Modbus, and the controller can list its own tags and the layout of its user-defined types (UDTs).

WYRM had no CIP code. The mature open libraries are `libplctag` (C, MPL-2.0/LGPL), `pycomm3` (Python) and `rust-ethernet-ip` (young, MIT, its own threads and blocking I/O). WYRM's protocol links carry their codecs in the crate (S7, BACnet, KNX, DNP3, DLMS, M-Bus), cancel-safe on tokio, with timeouts everywhere and no `unsafe`, and this one follows them.

Out of scope, on purpose: CIP I/O (implicit, class 1 UDP connections: real-time field I/O, the scanner role, with its own RPI timing; the roadmap does not recommend field real-time protocols), PCCC (SLC 500, PLC-5, MicroLogix), CIP Security (TLS/DTLS on 2221), the adapter (server) side, and alarms/events.

## Decision

### Crate and tree

`links/enip`, crate `wyrm-link-enip`, driver `enip` on the driver framework (ADR 0004), built into `wyrmd` and offered as the package `enip` (process binary `wyrm-link-enip`). Simulator `wyrm-enip-sim` (feature `bin`).

```
<link>/<connection>/<device>/[<folder>/…]<point>
```

- **Connection** = one encapsulation session (TCP to `host:port`, default 44818; `RegisterSession`). Every error of the session is `Transport`: the framework reconnects with back-off.
- **Device** = one CIP target reached through that session by its **route** (`1,0` = backplane port 1, slot 0: a ControlLogix controller in slot 0 behind its ENBT/EN2T; empty = the module the session talks to, as a CompactLogix's own port or a Micro800). Several devices on one connection reach several controllers of one chassis through one Ethernet module.
- **Point** = one tag (or one element, member or bit of a tag), or one CIP attribute of any device (`@class/instance/attribute`).

### Messaging

- **Connected** (default): one class 3 connection per device, opened by **Large Forward Open** (0x5B, connection size `connection_size`, default 4002 bytes) and, when the target refuses it (service not supported, or a size it does not take), by **Forward Open** (0x54, 504 bytes). Requests go in `SendUnitData` with the connection's sequence count; the reply's connection id (our T→O id), count and service must match the request's, since a connection opened again counts from one again; anything else is a late reply, dropped and counted (`late_replies`). The connection's timeout is RPI 2 s × 32; a device idle for more than 30 s renews it (Forward Close + Forward Open) before its next request, so a slow poll never meets a connection the target closed. A device's connection is opened at its first request, not with the session. When the transport is dropped, a task sends Forward Close for every open connection and `UnRegisterSession` (best effort, 1 s), so a reconnect does not leave the controller's connection slots used until they time out.
- **Unconnected** (`messaging: unconnected`): every request is an `Unconnected Send` (0x52) through the Connection Manager with the route, in `SendRRData` (504 bytes); with an empty route the request goes to the Message Router directly. The encapsulation header's sender context carries a request counter; a reply with another context is late and dropped.

### Addresses

`tag` is either

- a **Logix tag path**: `Name`, `Program:Main.Name`, `Name[3]`, `Name[1,2,0]`, `Udt.Member.Sub`, `Arr[4].Member`, and a final number after a dot for a bit of an integer (`Flags.5`, `Status[2].31`). It is encoded as ANSI extended symbolic segments (0x91) and element segments (0x28/0x29/0x2A). Names are checked (letters, digits, `_`; `:` in the first segment only; ≤ 82 bytes per segment); text that is no path is refused at `add`/`edit`.
- a **CIP attribute**: `@<class>/<instance>/<attribute>`, numbers in decimal or `0x` hex (`@1/1/7` = the identity's product name). It needs a data type (no `auto`): Get Attribute Single / Set Attribute Single. This reaches any EtherNet/IP device, not only Logix.

`dtype`: `auto` (default; tags only: the type the controller answers with), `bool`, `sint`, `int`, `dint`, `lint`, `usint`, `uint`, `udint`, `ulint`, `real`, `lreal`, `string` (a Logix STRING-like structure: `LEN` DINT + `DATA` SINT[n], whatever its length), `short_string` (CIP SHORT_STRING, attributes). `count` (1…1000): more than 1 reads that many elements from the given one as an array value. `scale`/`offset` apply to numbers.

**BOOL arrays.** Logix keeps `BOOL[n]` in DWORDs and answers an element read with the DWORD. A point `Flags[37]` with `dtype: bool` reads DWORD 1 and takes bit 5; written by Read-Modify-Write Tag (0x4E) on that DWORD. With `auto`, a DWORD answer to an element read is refused with a hint to set `bool` (a Logix user cannot declare DWORDs, so the answer means a BOOL array; the link cannot know which element was meant).

### Reads

A poll group's points are packed into **Multiple Service Packets** (0x0A to the Message Router) of Read Tag (0x4C) and Get Attribute Single services: a packet takes services while the request and the reply estimated from each point's size fit the connection's size and it holds at most `max_services` (default 50). The size of an `auto` point is learned from its first answer (an unknown size counts as 88 bytes, a STRING). An embedded service's own status fails its point only. A Read Tag answered partially (0x06) or with *reply too large* (0x11) is read alone with **Read Tag Fragmented** (0x52) in pieces, bounded at 64 KiB. A target that does not know the Multiple Service Packet (0x08) is read service by service from then on, for the life of the plan.

### Writes

No optimistic update: the framework reads back. Write Tag (0x4D) with the type the controller answered with (an `auto` point not read yet is read first); Write Tag Fragmented (0x53) when the value does not fit one request. A bit of an integer and an element of a BOOL array: Read-Modify-Write Tag (0x4E) with OR/AND masks, never a read then a write. A STRING: `LEN` + characters + zeros to the structure's size, refused when longer than its `DATA` array; the length of `DATA` of a STRING-like UDT (`STRING20`) is read from its template once and kept, so a text that fits the structure's bytes but not its `DATA` is refused too. Attributes: Set Attribute Single (0x10). Read-only points are refused.

### Register book (ADR 0059 part 2)

The device's book is the controller's tag list: `read_register_book {refresh, program?}` (level read) lists the controller-scope tags, and with `program` (or `*` for all) the program-scope tags, by Get Instance Attribute List (0x55) on the Symbol object (0x6B), attributes name and type, in pages. System tags (bit 12 of the type, names starting `__`) are left out. A tag of a UDT is expanded into its members by the Template object (0x6C: Get Attribute List of attributes 1, 2, 4, 5, then Read Template in pieces), to a depth of 4; a structure the template shows as a STRING (`LEN` DINT + `DATA` SINT[n]) is one row of type `string`. An array of atomics up to 1000 elements is one row read as an array; a larger array, an array of structures and a member of an array of structures are rows that make no point (`point: false`). Rows have the ADR 0059 columns (`id`, `address`, `name`, `type`, `unit`, `access`, `point`) plus `dtype` and `count`; `id` is the tag path made a key segment (`program_main_motor_speed`). `create_from_book {select, folder, merge, overwrite, poll_s, refresh}` (level config, `reads_folder`) makes the folder of points, as in the other links. The book is bounded by 10 000 rows and 10 000 symbols.

### Other actions

- Connection `connection_info` (read): the session handle, and per device route the connection ids, its size, whether it is connected, late replies.
- Device `identity` (read): Get Attribute All of the Identity object (vendor, device type, product code, revision, status, serial number, product name).
- Device `read_tag {tag, dtype?, count?}` (config, as S7's `read_address`): one value, unscaled, with the type the controller answered.

### Errors

Encapsulation status ≠ 0, a broken or garbled stream → `Transport`. A Forward Open the target refuses (other than the fallback cases above) and an Unconnected Send that cannot reach its route (`0x01` from the Connection Manager, as a missing slot answers) → `Device`: the route is the device's, so the other devices of the session go on. No reply in time → `Device` (quality ladder). A CIP general status of a service → `Point` with its text and extended status (`0x04 path segment error: no such tag`, `0x05 path destination unknown`, `0x08 service not supported`, `0x0E attribute not settable`, `0x13`/`0x15` not enough / too much data, `0xFF` with the Logix extended codes 0x2105 (out of range), 0x2107 (wrong type), …). A ping is Get Attribute Single of the Identity's status (`ping: identity`, every `ping_s`); any CIP answer is alive.

### Simulator

`wyrm_link_enip::sim` (feature `sim`) is a Logix-like target on TCP: encapsulation (RegisterSession, UnRegisterSession, NOP, SendRRData, SendUnitData), Connection Manager (Forward Open, Large Forward Open with a switch to refuse it, Forward Close, Unconnected Send with route checking), Message Router (Multiple Service Packet with a switch to refuse it), Read/Write Tag and their fragmented forms, Read-Modify-Write Tag, Identity attributes, Symbol and Template objects (instance attribute list in pages, template attributes, Read Template), controller and program scopes, UDTs, STRINGs, BOOL arrays, and failure modes (silence, closing the connection, a late reply). Tests in `links/enip/tests/sim.rs` go through the real wire format.

## Consequences

- Logix controllers join the list of PLCs WYRM reads, by their tag names, with the tag list in the platform and points made from it.
- Generic EtherNet/IP devices (drives, I/O adapters, scanners) can be read by attribute, one value at a time; their assemblies (I/O) are not.
- Tested against the simulator only (ADR 0029 (5)); no real controller yet. The register book of a real Logix may hold types the simulator does not (motion axes, `MESSAGE` and `ALARM_*` structures): those are rows without a point.

## Amendment 2026-12-17: the gaps closed

Owner's request of 2026-12-17: close the gaps the first version left.

### Register book: arrays of structures and BOOL arrays

- An array of structures (a tag, or a member of a structure) is expanded element by element in row-major order: `Motors[0].Speed`, `Grid[1,2].Run`, ids `motors_0_speed`, `grid_1_2_run`. The first 100 elements (`book::MAX_STRUCT_ELEMENTS`) make rows; one row without a point (`Motors[100]..`) names the rest. Elements do not count as a nesting level (the depth of 4 counts structures in structures).
- A BOOL array, which Logix lists as DWORD with its size in 32-bit words (libplctag notes the same of hardware), is one `bool` row per bit `Flags[n]`, the first 256 bits (`book::MAX_BOOL_BITS`), and a row without a point for the rest. A BOOL array is told by its declaration (`dims > 0`), so a `BOOL[32]` (one word) is bits too.
- One book looks at 200 000 members at most, hidden ones counted (`book::MAX_MEMBERS`; `truncated` beyond), and a template definition over 1 MiB is not read (its tag is a row without a point).
- A read plan answers points whose request is byte for byte the same (the bits of one BOOL array word, the bits of one integer) from one reply: the first of them is read, the others decode the same reply (`Plan::dups`). 64 bit points of a `BOOL[64]` are two services per poll.

### Whole structures

- Data type `struct`: a structure tag read in one Read Tag and published as a map of its members, decoded by its template's layout (`layout::Layout`: offsets, atomic members and arrays, BOOL members by their bit of a host byte, BOOL array members as the bools of their words, STRING-like members as text, nested structures and arrays of them to a depth of 4; hidden members left out). The layout is found through the tag's symbol and the templates of its path, read once per session (the symbol lists kept per route); a reply whose structure handle is not the template's is the point's error. `auto` still refuses a structure, now pointing at `struct`.
- A `struct` point is written whole: the value is a map of every visible member (names without case) and of no other; a missing or unknown member, a wrong type or a text longer than its `DATA` is refused before anything is sent. Members are encoded at their offsets into zeros (padding zero, BOOL bits set in their host bytes; a bit of 8 to 31 is in a later byte of its DINT host, as a TIMER's `EN`, `TT`, `DN`) and the structure is written by Write Tag (Fragmented) with `A0 02` + the structure handle. Starting from zeros, not from a read, keeps the write one request and its result determined by the value alone. A structure with a hidden member that hosts no visible BOOL is refused: the map does not show what the zeros would replace.
- Points of type `struct` are never answered from another point's reply (`Plan::dups`), and a plan with one adds 128 requests to its poll bound, a write 128 to its own, for the symbol list and templates of a first layout.

### PCCC: SLC 500, MicroLogix, PLC-5

- A device option `protocol: logix | pccc` (default `logix`) and, for `pccc`, `pccc_commands: slc | plc5` (default `slc`). A `pccc` device's points are data table addresses (`pccc::Addr`): `N7:0`, `F8:1`, `L10:2`, `B3:0/5`, `B3/37` (bit of a word file from its start), `T4:0.ACC`/`.PRE`, `C5:0/DN`, `R6:0.LEN`, `ST9:0`, `O:0`, `I:1/3`, `S:1`. The address kind is told by its text (file letters, optional number, then `:` or `/`, which no Logix tag holds), so it is checked at `add`/`edit`; a Logix tag on a `pccc` device and an address on a `logix` device fail their point only; attributes work on both.
- Commands go as Execute PCCC (0x4B) to the PCCC object (class 0x67, instance 1) with a requester id (vendor `0x1337`, serial `WYRM`) and a TNS counted by the session; a reply with another requester id or TNS is a broken session (`Transport`), a PCCC STS (and EXT STS) is the point's error with its text. SLC 500 / MicroLogix: protected typed logical read 0xA2, write 0xAA, masked write 0xAB (three address fields: file, type, element, sub-element). PLC-5: word range read 0x01, write 0x00, read-modify-write 0x26 with its level-encoded address. Field orders were read from libplctag's `pccc.c` and checked against the DF1 reference; the simulator implements the same reading; the opt-in test against libplctag's `ab_server` (below) checks it against an implementation written apart, not yet against a controller.
- Reads: the points of a poll group with addresses in one file are read in runs from an element start, at most 236 bytes (`pccc::MAX_DATA`), spanning gaps of at most 32 bytes (an O or I element, a slot of as many words as its module has, always by its own command); one point per word, bit or ST element decodes its part of the run. PCCC reads are not packed into Multiple Service Packets (an SLC behind an ENI does not take them).
- Writes in the address's type (INT, REAL with the high word first on a PLC-5, 32-bit, ST as length word + 82 characters with each pair of bytes swapped, as the controllers store them); a bit by the masked write (`slc`) or read-modify-write (`plc5`), so the word's other bits are the controller's. An O or I address on a `plc5` device is refused, read and written: its numbers are octal. The register book is refused on a `pccc` device.

### Interop with libplctag's `ab_server` (opt-in)

- `links/enip/tests/interop.rs` starts `ab_server` (the path in `ENIP_INTEROP_SERVER`; unset = the tests print `skipped` and pass, so CI does not need it) on a free port, as the DNP3 link's opendnp3 test does. ControlLogix, connected and unconnected: atomics and arrays, STRING, BOOL array bits by RMW Tag, a whole UDT by its template and structure handle, the tag list and `create_from_book`. SLC 500 and MicroLogix with `slc`, PLC-5 with `plc5`: N, F, B bits, ST, L. All of it passed on 2026-12-17 without a change to the link.
- What `ab_server` cannot check: member paths (it reads a top-level tag with indexes only), programs, fragmented reads past its size, PLC-5 sub-elements (T/C/R), Large Forward Open refusal. A `BOOL[n]` there is `n` DWORDs.

### CIP I/O, class 1 (planned, not built)

Measured against the time this round had, implicit messaging is more than a gap: a second transport (UDP 2222), a device kind with its own life cycle and a simulator that produces. It is designed here and left for its own round.

- **Kind.** A device kind `io_connection` beside today's device (the device level becomes an enum of kinds, ADR 0004 allows several per level): `route`, `rpi_ms` (2…3200, default 100; the target may answer another API, which is shown), `timeout_multiplier` (×4…×512, default ×16), assembly instances `config_instance` (with optional `config_data` hex), `output_instance` + `output_size` (O→T bytes, 0 = listen only / input only), `input_instance` + `input_size` (T→O bytes), `run_idle` (O→T 32-bit run/idle header, default on), `exclusive_owner | input_only | listen_only`, `unicast` T→O (default on; multicast with `multicast: true` joins the group the Forward Open reply names).
- **Connection.** A Forward Open (Large when a size is over 505) with transport class 1, trigger cyclic (`0x01`), fixed sizes (+2 for the sequence count, +4 for run/idle), RPIs in µs, the connection path `route` + `20 04 24 <config> 2C <output> 2C <input>` (+ config data segment `80 …`), and a T→O sockaddr item (0x8001) naming the link's UDP port, so the target does not need port 2222 on our side to be free; the O→T sockaddr of the reply is used when the target gives one. The class 3 session stays the control channel (Forward Open/Close, identity).
- **Data.** One UDP socket per connection's owner (bound to `udp_port`, default 2222 on the host's address toward the target). Received T→O packets are CPF: a sequenced address item (0x8002: connection id + 32-bit sequence) and a connected data item (16-bit sequence count + data); a packet of another connection id, an older sequence or the wrong size is dropped and counted (`io_dropped`). The input image is kept with its arrival time; O→T is produced at the RPI from the output image (sequence counts per packet, the count incremented only when the data changes, as CIP Vol 1 3-4.4 asks) by a timer task, never by the poll.
- **Points.** A point of an `io_connection` is a byte offset into the input or the output assembly (`image: input | output`, `offset`, `bit` 0…7, `dtype` of the elementary types; `count` for arrays), read from the kept image by the framework's poll (no network traffic, as the KNX link's event table) and written into the output image (output points only; read back from the image). A consumed image older than RPI × multiplier makes its points `bad/comm_fail` and the device `failed`; the framework reopens it with back-off (Forward Close first).
- **Simulator.** `wyrm-enip-sim` grows an adapter side: assemblies by instance, Forward Open class 1 that starts a producer task to the originator's sockaddr, a consumer that keeps the O→T data and times out, and failure switches (stop producing, wrong sequence).
- **Tests.** Against the simulator over loopback UDP: data both ways, a stopped producer → bad quality after the timeout and reconnect, a Forward Open refused for a wrong size, run/idle. Interop: `libplctag` has no class 1; OpENer (EPL-2.0, an adapter) is the reference to try, opt-in like the `ab_server` test.
