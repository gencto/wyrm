# EtherNet/IP link (`enip`)

The `enip` link reads and writes the tags of Allen-Bradley Logix
controllers (ControlLogix, CompactLogix, GuardLogix, and the
Logix-compatible families) over EtherNet/IP explicit messaging (CIP over
TCP port 44818). Tags are reached by name (`Motor1.Speed`,
`Program:Main.Count[3]`), and the controller's own tag list, with its
user-defined types, becomes a register book that makes points. Any other
EtherNet/IP device (drives, I/O adapters) can be read by CIP attribute.

It runs on the driver framework (ADR 0004), so the tree, the `add_*` /
`edit` / `remove` / `restart` / `stop` / `start` actions, the states,
polling, read-back writes and the quality ladder work as in the other
framework links (see [links.md](links.md)). Design: ADR 0067.

Install it with Install Link ▸ *from Driver*, driver `enip` (embedded or
process), or as the package `enip` (`wyr link pack`, binary
`wyrm-link-enip`). The package `enip-wasm` is the same driver as a
component that runs inside the broker, in a sandbox (ADR 0086, 64-bit
boards): it needs no process of its own. `sys/links/<id>` ▸ Use package
moves a link between the two; its tree and grants stay. A new link gets
the process package. See "As a component" for what the component may
reach.

The codec is part of the crate (`links/enip/src/{encap,cip,path}.rs`):
the encapsulation layer, the Common Packet Format, CIP requests and
replies, the Connection Manager and the Logix tag services. The link uses
no third-party CIP library.

## Prepare the controller

- The controller (or its Ethernet module: ENBT, EN2T, EN4T…) needs an IP
  address that the broker reaches on TCP 44818.
- Nothing has to be turned on for explicit messaging. External access of
  each tag (*Read/Write*, *Read Only*, *None*) is set in Studio 5000; a
  write to a *Read Only* tag is refused by the controller (CIP status
  0x0F or 0x10) and shows as the point's write error.
- A program-scope tag is reached as `Program:<program>.<tag>`.

## Tree

```
<link>/
  <connection>/          one Ethernet module (Add Connection)
    status, error        framework leaves
    requests, errors, timeouts, exceptions, late_replies, last_rtt_ms, avg_rtt_ms
    <device>/            one CIP target behind it, by route (Add Device)
      status, error, diagnostics leaves as on the connection
      <folder>/…         optional folders (add_folder, create_from_book)
      <point>            one tag, element, member, bit or attribute (Add Point)
```

A connection is one encapsulation session (one TCP connection). A device
is a controller reached through it by its route: several devices on one
connection reach several controllers in one chassis through one Ethernet
module.

## Connection parameters

| Param | Display | Default | Bounds | Meaning |
|---|---|---|---|---|
| `host` | Host | (required) | | IP address or host name of the controller or its Ethernet module |
| `port` | Port | 44818 | 1…65535 | EtherNet/IP port |
| `timeout_ms` | Timeout (ms) | 3000 | 100…30000 | bound on each request and on each step of connecting |

## Device parameters

| Param | Display | Default | Bounds | Meaning |
|---|---|---|---|---|
| `route` | Route | `1,0` | port,link pairs | the path from the module at `host` to the target: `1,0` = backplane (port 1), slot 0. Empty = the module itself (a CompactLogix's built-in port, Micro800). Pairs can chain: `1,2,2,192.168.5.10,1,0` |
| `messaging` | Messaging | `connected` | `connected`, `unconnected` | how requests travel, see below |
| `connection_size` | Connection size (bytes) | 4002 | 504…4002 | the size asked for in a Large Forward Open |
| `ping` | Ping | `identity` | `identity`, `none` | `identity`: Get Attribute Single of the Identity object's status; any CIP answer is alive |
| `ping_s` | Ping rate (s) | 5 | 0.1…3600 | time between pings |
| `max_services` | Services per packet | 50 | 1…200 | reads in one Multiple Service Packet |
| `republish_s` | Republish unchanged values (s) | 0 | 0…3600 | publish an unchanged value again after this time; 0 = only on a change |
| `protocol` | Protocol | `logix` | `logix`, `pccc` | `logix`: tags by name; `pccc`: data table addresses of an SLC 500, MicroLogix or PLC-5, see [PCCC](#pccc-slc-500-micrologix-plc-5) |
| `pccc_commands` | PCCC commands | `slc` | `slc`, `plc5` | the command set of a `pccc` device: `slc` for SLC 500 and MicroLogix, `plc5` for PLC-5 |

**Connected** messaging (the default) opens one class 3 connection per
device: a Large Forward Open of `connection_size` bytes, and a Forward Open
of 504 bytes when the target does not take it (older firmware, a
CompactLogix L3x). The connection is opened at the device's first request.
A device idle for more than 30 s opens it again before its next request.
When the connection is stopped or lost, the link closes its connections
(Forward Close) and the session, so the controller's connection slots are
free again at once.

**Unconnected** messaging sends every request as an Unconnected Send along
the route (504 bytes). It uses no connection slot of the controller and is
slower; use it for a controller whose connections are all used, or a
device that has no Connection Manager (then with an empty route).

## Point parameters

| Param | Display | Default | Bounds | Meaning |
|---|---|---|---|---|
| `tag` | Tag | (required) | see below | a tag path or `@class/instance/attribute` |
| `dtype` | Data type | `auto` | see below | the data type |
| `count` | Elements | 1 | 1…1000 | more than 1 reads that many elements from the given one, as an array |
| `poll_s` | Poll rate (s) | 1 | 0.01…86400 | time between reads |
| `scale` | Scaling | 1 | not 0 | published = raw × scale + offset (numbers only) |
| `offset` | Scaling offset | 0 | | |
| `writable` | Writable | false | | the point takes `~set` |
| `unit` | Unit | "" | | shown in `~meta.unit` |

The link checks the tag and the data type when you add or edit a point;
text that is no tag path is refused there with what is wrong (`tag: …
an empty name` for `Motor..Speed`).

### Tags

| Form | Example | Meaning |
|---|---|---|
| controller tag | `Counter` | a controller-scope tag |
| program tag | `Program:MainProgram.Count` | a tag of a program |
| element | `Levels[3]`, `Grid[1,2]`, `Cube[0,1,2]` | an element of an array (up to 3 dimensions) |
| member | `Motor.Speed`, `Line[2].Motor.Run` | a member of a structure (UDT or built-in) |
| bit | `Flags.5`, `Status[2].31` | one bit of an integer (a final number after a dot) |
| attribute | `@1/1/7`, `@0x01/1/0x07` | CIP attribute: class / instance / attribute, decimal or `0x` hex |

Names are letters, digits and `_`, at most 82 characters per segment.

### Data types

| `dtype` | CIP type | Published as |
|---|---|---|
| `auto` | the type the controller answers with | (tags only) |
| `bool` | BOOL | bool |
| `sint`, `int`, `dint`, `lint` | SINT, INT, DINT, LINT | number |
| `usint`, `uint`, `udint`, `ulint` | USINT, UINT, UDINT, ULINT | number |
| `real`, `lreal` | REAL, LREAL | number (REAL as the shortest decimal of the float) |
| `string` | Logix STRING or any STRING-like UDT (`LEN` DINT + `DATA` SINT[n]) | text |
| `short_string` | CIP SHORT_STRING | text (attributes, such as the identity's product name) |
| `struct` | a whole structure (UDT or built-in) | map of its members, see below |

- An attribute has no type on the wire: it needs a `dtype` other than
  `auto` and `string`.
- With `auto` a tag is published as the controller answers: an atomic
  type as a number or bool, a STRING-like structure as text, another
  structure is refused (`the tag is a structure …: set the data type to
  struct …`).
- A `dtype` that differs from the controller's type is an error of that
  point (`the tag is DINT; the data type says REAL`).
- `scale` and `offset` apply to number types only. An unscaled integer is
  published as an integer, a scaled one as a float.
- **BOOL arrays**: Logix keeps `BOOL[n]` in 32-bit words and answers an
  element read with the word. Set `dtype: bool` on `Flags[37]`: the link
  reads word 1 and takes bit 5. With `auto` the link refuses the answer, and
  a write, and asks for `bool`. `bool` on an element of an array of another
  type (`Counts[37]` of a `DINT[]`), and a bit the integer does not have
  (`Status.20` of an INT), are the point's error, read and written.

## PCCC (SLC 500, MicroLogix, PLC-5)

A device with `protocol: pccc` speaks PCCC, the command set of the older
Allen-Bradley controllers, carried over EtherNet/IP by Execute PCCC
(service 0x4B to the PCCC object, class 0x67). An SLC 5/05, a MicroLogix
1100/1400 or a PLC-5/xxE is reached directly: route empty. An SLC behind a
1761-NET-ENI or a ControlLogix gateway takes its route as usual.
Unconnected messaging is the safe choice for these controllers; a
connected device falls back to a Forward Open of 504 bytes when the Large
Forward Open is refused.

The point's `tag` is a data table address:

| Form | Example | Meaning |
|---|---|---|
| word | `N7:0`, `B3:2`, `S:1`, `O:0`, `I:1` | an INT word (N, B, S, O, I files; O, I and S default to files 0, 1 and 2) |
| float | `F8:12` | a REAL (a PLC-5 keeps its high word first, an SLC its low word; the link swaps by `pccc_commands`) |
| long | `L10:3` | a 32-bit integer (MicroLogix) |
| bit | `B3:0/5`, `N7:4/15`, `L10:0/31` | a bit of a word or long |
| bit of a file | `B3/37` | bit 37 counted from the file's first word (= `B3:2/5`); B, N and S files |
| timer, counter, control word | `T4:0.ACC`, `T4:0.PRE`, `C5:1.ACC`, `R6:0.LEN`, `R6:0.POS` | a word of a structured element |
| timer, counter, control bit | `T4:0/DN`, `T4:0.EN`, `C5:0/CU`, `C5:0/OV`, `R6:0/FD` | a status bit (`.` or `/`) |
| string | `ST9:0` | an ST element: text of at most 82 characters |

`dtype` stays `auto` (or names the address's own type: `int`, `real`,
`dint`, `bool`, `string`). `count` > 1 reads that many whole words, floats
or longs from the address as an array, at most 236 bytes. `scale` and
`offset` apply to numbers.

- **Reads** (`slc`: protected typed logical read, FNC 0xA2; `plc5`: word
  range read, 0x01): the points of one poll group in one file are read in
  runs: from an element start up to 236 bytes, a gap of at most 32 unused
  bytes spanned. `N7:0`, `N7:1` and `N7:4` are one read; `N7:200` is
  another. The elements of an O or I file are slots of as many words as
  their modules have, so each is read by its own command.
- **Writes** (`slc`: typed logical write 0xAA; `plc5`: word range write
  0x00) in the address's type, refused before sending when out of range;
  a bit by a masked write (`slc` 0xAB, `plc5` read-modify-write 0x26),
  so the other bits of the word stay as the controller has them; an ST
  element as its length word and the characters (pairs of bytes swapped,
  as the controller stores them).
- A PCCC status is the point's error with its text (`PCCC status 0x70:
  processor is in program mode`, `PCCC status 0xF0 EXT 0x06: the address
  does not point to something usable`); a reply whose requester id or TNS
  is not ours is a broken session.
- A Logix tag on a `pccc` device, and a data table address on a `logix`
  device, fail their point only. Attributes (`@1/1/7`) work on both.
- `read_tag` reads a data table address once; the register book is a
  Logix tag list and is refused on a `pccc` device.
- PLC-5 I/O addresses are octal (`I:001/07`): an O or I address on a
  `plc5` device is refused, read and written. The A, D, MG, PD, BT files
  are not read.

## Reads

The framework polls each group of points with the same device and poll
rate. The link packs the group's reads into Multiple Service Packets of at
most `max_services` services whose request and estimated reply fit the
connection's size (each point's reply size is learned from its first
answer). A service's own status fails its point only. A value too large for
one reply (a long array, a large string) is read with Read Tag Fragmented,
at most 64 KiB. A target without the Multiple Service Packet is read one
service per request from then on. Points whose request is the same (the bits
of one BOOL array word, of one integer) are read once and answered from
that one reply.

### Whole structures

A point with `dtype: struct` on a structure tag (`Motor`, `Line[2].Motor`,
`Program:Main.Recipe`) reads it in one Read Tag and publishes a map of its
members by the controller's template: numbers and bools as such, arrays
as arrays, a BOOL member as a bool, a BOOL array member as the bools of
its words, a STRING-like member as text, a nested structure as a map (four
levels deep). Hidden members (the host bytes of BOOLs, `__…`) are left
out. The template is read once per session, with the tag list it is found
by (the first poll of such a point takes that much longer).

Writing it takes a map of **every** member (names compared without case)
and no other name: the link encodes each member at its offset (BOOLs
into their host bytes, padding as zeros) and writes the whole structure
with Write Tag and its structure handle, in fragments when it is long. A
missing member, an unknown name, a value of the wrong type or a text too
long is refused before anything is sent. A structure with a hidden member
that is not the host of a visible BOOL (the inner state of an Add-On
Instruction) is read, but not written whole: write its members. The point
has no `scale` and a `count` of 1. A structure may have at most 64 KiB.

## Writes

A write is not shown before the framework reads the point back.

- A tag is written with Write Tag in the controller's type (an `auto`
  point not read yet is read first), in fragments when it does not fit one
  request.
- A bit of an integer and an element of a BOOL array are written by
  Read-Modify-Write Tag: the controller changes that bit only, in one
  service.
- A STRING is written as `LEN` + the characters + zeros. A text longer
  than the structure's `DATA` array (82 characters for STRING, the
  template's length for a STRING-like UDT) is refused before anything is
  sent; so are characters outside Latin-1.
- An attribute is written with Set Attribute Single.
- A `struct` point is written whole, see [Whole structures](#whole-structures).
- A value out of range for its type, or a fraction for an integer type, is
  refused and nothing is sent. A point that is not `writable` refuses
  `~set`.

## Register book

`read_register_book` reads the controller's tag list (the Symbol object)
and the layout of each structure (the Template object) and keeps it as the
device's book (ADR 0059 part 2):

- the controller-scope tags; with `program` also the tags of that program,
  or of every program with `*`;
- system tags (`__…`, reserved types) are left out;
- a structure is expanded into its members, four levels deep; a STRING-like
  structure is one row of type `string`;
- an array of atomics of at most 1000 elements is one row read as an
  array; a larger one is a row that makes no point (`point: false`): it
  shows in the book but `create_from_book` skips it;
- an array of structures is expanded element by element
  (`Motors[0].Speed`, `Grid[1,2].Run`), the first 100 elements; a row
  without a point names the rest;
- a BOOL array is one `bool` row per bit (`Flags[37]`, id `flags_37`),
  the first 256 bits; Logix lists it as DWORDs, so the bits of one word
  are read by one service per poll, whatever the number of points on it;
- at most 10 000 rows (`truncated: true` beyond).

`create_from_book` makes a folder of points from the rows that `select`
names (`*`, ids separated by commas, an id may end in `*`). Each point has
the row's tag, type and count, poll rate `poll_s` (default 1 s) and is not
writable. With `merge` (the default) the points the device already has are
kept as they are.

## Errors and quality

| What happens | Error class | Result |
|---|---|---|
| I/O error, closed socket, encapsulation error, garbled frame | transport | the connection goes to `failed` with its `error` leaf; its devices go to `stopped_by_parent`; the framework reconnects with backoff |
| a refused Forward Open, a route that leads nowhere (Unconnected Send status 0x01) | device | that device's points go `uncertain/stale`, then `bad/comm_fail`; the other devices of the connection go on |
| no reply within `timeout_ms` | device | the points of that request and the ones after it in the poll go `uncertain/stale`, after 3 misses `bad/comm_fail`; the last value stays |
| a CIP status of a service | point | that point only is `bad`, with the text of the status |

The common CIP statuses: `0x04` path segment error (no such tag), `0x05`
path destination unknown (no such member or element), `0x08` service not
supported, `0x0E` attribute not settable, `0x13` / `0x15` not enough / too
much data, `0xFF` general error with the Logix code (`0x2105` out of range,
`0x2107` type mismatch). The error text names the code and its meaning.

Every request carries a sequence number (connected) or a sender context
(unconnected). A reply that comes after its timeout has an older number, or
the id of a connection closed since; the link drops it and counts it in
`late_replies`.

## Actions

Driver actions run on the connection's owner task, between polls.

| Node | Action | Level | Arguments | Result |
|---|---|---|---|---|
| connection | `connection_info` (Connection info) | read | | `{session, routes: [{route, connected, connection_size, large_forward_open, o_t_id, t_o_id}], late_replies}` |
| device | `identity` (Identity) | read | | `{vendor, device_type, product_code, revision, status, serial, product_name}` |
| device | `read_register_book` (Read register book) | read | `refresh` (true), `program` (optional) | the book: `{rows, truncated}` |
| device | `create_from_book` (Create points from book) | config | `select` (`*`), `folder` (`tags`), `merge` (true), `overwrite` (false), `poll_s`, `refresh` (false), `program` | the folder, merged into the device |
| device | `read_tag` (Read tag) | config | `tag`, `dtype` (optional), `count` (optional) | `{value, dtype}`, unscaled |

`read_tag` reads any tag or attribute once without adding a point: use it
to check a tag name or what type the controller has.

## Simulator

`wyrm-enip-sim` is a Logix-like controller for tests and demos (feature
`bin`). It answers the encapsulation commands, the Connection Manager
(Forward Open, Large Forward Open, Forward Close, Unconnected Send with
the route checked), Multiple Service Packets, Read/Write Tag and their
fragmented forms, Read-Modify-Write Tag, the Identity object, the
Symbol and Template objects, and PCCC data files (Execute PCCC with the
SLC and PLC-5 commands).

```
cargo run -p wyrm-link-enip --features bin --bin wyrm-enip-sim -- --listen 127.0.0.1:44818
cargo run -p wyrm-link-enip --features bin --bin wyrm-enip-sim -- --no-large-forward-open
```

Its tags: `Counter` (DINT, counts up once per second), `Temperature`
(REAL 21.5), `Running` (BOOL, toggles), `Name` (STRING "WYRM"),
`Levels` (REAL[10]), `Motor` (UDT with `Speed` REAL, `Run` BOOL,
`Faults` DINT[4]) and `Program:MainProgram.Count` (DINT), and the PCCC files `B3` (4 words),
`T4` (2 timers), `N7` (100 words, `N7:0` counting up) and `F8` (10
floats) for a device with `protocol: pccc`. The route is
`1,0` or empty. Then add a link with driver `enip` and this tree:

```json5
{
  connections: {
    plc1: {
      host: "127.0.0.1", port: 44818,
      devices: {
        cpu: {
          route: "1,0",
          points: {
            counter: { tag: "Counter" },
            temp:    { tag: "Temperature", unit: "°C" },
            speed:   { tag: "Motor.Speed", writable: true },
            name:    { tag: "Name", writable: true },
            product: { tag: "@1/1/7", dtype: "short_string" },
          },
        },
      },
    },
  },
}
```

Or run **Read register book** and **Create points from book** on the
device.

The tests (`links/enip/tests/sim.rs`) use the simulator in process
(`wyrm_link_enip::sim`, feature `sim`) with its failure modes: no Large
Forward Open, no Multiple Service Packet, a missing slot, silence, a
closed connection and one late reply.

### Interop with libplctag's `ab_server`

`links/enip/tests/interop.rs` runs the link against `ab_server`, the
emulator of [libplctag](https://github.com/libplctag/libplctag) (an
implementation written apart from this link). It is opt-in: without
`ENIP_INTEROP_SERVER` the tests print `skipped` and pass.

```sh
git clone https://github.com/libplctag/libplctag && cd libplctag
mkdir build && cd build && cmake .. -DCMAKE_BUILD_TYPE=Release && make ab_server
ENIP_INTEROP_SERVER=$PWD/bin_dist/ab_server \
  cargo test -p wyrm-link-enip --test interop -- --nocapture
```

The test starts `ab_server` on a free port for each case:

- `--plc=ControlLogix`, both connected and unconnected: DINT and REAL
  arrays (whole and one element), STRING, a bit of a BOOL array (by RMW
  Tag), a whole UDT (`dtype: struct`, read by its template, written with
  its structure handle), the tag list (Symbol object and templates) and
  points made from it.
- `--plc=SLC500`, `--plc=Micrologix` (also `L` files) with
  `pccc_commands: slc`, and `--plc=PLC/5` with `plc5`: words, runs of
  words, REAL, a bit by masked write or read-modify-write with the bit
  beside left alone, and ST strings.

`ab_server` serves top-level tags with indexes only, so member points
(`P.y`, `Ps[1].x`) are not part of it. It gives a `BOOL[n]` tag `n`
DWORDs, so its tag list holds 32 × `n` bits (rows stop at 256).

## As a component

The package `enip-wasm` has every connection, device and point parameter,
every action and the register book of the process package: the two are
one source. These things differ:

- **What it may dial.** The component connects only to the `host` and
  `port` that a person entered in a connection, or to an entry of the
  link's `net`. The install, an update and ▸ Use package name the param
  (`host (tcp to the port in port, default 44818)`) and ask for it. A
  controller on loopback or on another special address needs an entry in
  `net` too (`127.0.0.1:44818`). The host of a connection that came with
  an import opens nothing until you enter it with ▸ Edit.
- **Routes go on from there.** The grant is the module at `host`, and
  with it everything that this module routes to: a `route` may name an
  address in another network (`1,2,2,192.168.5.10,1,0`), and the
  controller opens that connection itself. The broker sees and limits
  only the connection to `host`, and the component, not the broker,
  writes the route into its messages.
- **A host name** is resolved by the broker, once for each connect, and
  the component gets no address of it.
- **Closing.** A stopped connection sends Forward Close and ends the
  session, as the process does. The component has 250 ms for it and does
  not wait for the answers.
- **One thread and one instance for each connection.** A site with very
  many controllers on one broker keeps the process package.
- **32-bit boards** (ARMv7) run a component in an interpreter: keep the
  process package there.

The component needs a broker of version 0.5.0 or later. The way back
(▸ Use package with `enip`) always asks: a process is not limited by a
`net` list.

## Limits

What this link does not do:

- **CIP I/O** (implicit messaging, class 1 UDP connections: produced and
  consumed tags, the scanner role) and the adapter (server) side.
- PCCC beyond the data files above (PLC-5 octal I/O, MG/PD/BT files, the
  file directory of an SLC as a register book), and DH+ bridging.
- **Finding devices** (ListIdentity over UDP) in either form: you enter
  the address of the module.
- **CIP Security** (TLS on port 2221).
- Alarms and events of the controller (`ALARM_DIGITAL`, `ALARM_ANALOG`).
- Elements of an array of structures past the 100th and bits of a BOOL
  array past the 256th are not made rows: add those points by hand
  (`Line[120].Motor.Speed`, `Flags[300]` with `bool`).
- **Not run against a real controller yet**: tested against the simulator
  (ADR 0029 (5)) and, opt-in, against libplctag's `ab_server`. The tag list of a real Logix may hold types the
  simulator does not (motion axes, `MESSAGE`); those are rows without a
  point.
