# M-Bus link

The `mbus` link reads wired M-Bus meters (EN 13757-2/-3): heat, water,
gas, electricity meters and heat cost allocators on an M-Bus line, through
a serial level converter, an RS-485 bus or a transparent TCP gateway. It is the bus
master. It runs on the driver framework (ADR 0004), so connections, devices
and points have the same actions, states and quality as every framework
link ([`docs/links.md`](links.md)). Design: ADR 0059 parts 2 and 5.

Code: `links/mbus` (`wyrm-link-mbus`). The codec is in the crate: frames
(`src/frame.rs`), the fixed data header and the data records
(`src/records.rs`), the VIF tables (`src/units.rs`), the master with read
cycles and scans (`src/bus.rs`) and the register book (`src/book.rs`).

## 1. Run it

| Mode | How |
|---|---|
| Built in | *Install Link ▸ from Driver*, driver `mbus`; or `wyrmd link mbus` as a process link. |
| Package | `mbus` (`wyr link pack --manifest-path links/mbus/Cargo.toml`), binary `wyrm-link-mbus` (feature `process`). |
| Component | `mbus-wasm` (`wyr link pack --kind wasm --manifest-path links/mbus/Cargo.toml`): the same driver in the broker's sandbox, for serial lines, on 64-bit boards (ADR 0086). `sys/links/<id>` ▸ Use package moves a link between the two. See section 9. |
| Simulator | `cargo run -p wyrm-link-mbus --features bin --bin wyrm-mbus-sim -- --listen 127.0.0.1:10001` |

## 2. Tree

```
<connection>            one M-Bus line: a serial port, an RS-485 bus or a TCP gateway
  status, error, diagnostics
  scan_primary, scan_secondary
  <meter>               a device: one meter, by primary or secondary address
    status, error, diagnostics
    read_register_book, create_from_book, read_now,
    application_reset, set_primary_address
    [<folder>/…]        up to 4 folders deep (`book` for points from the book)
      <point>           one record of the meter's answer, or a header field
```

## 3. Parameters

### Serial connection (`add_serial_connection`)

| Param | Default | Meaning |
|---|---|---|
| `port` | — | Serial device (`/dev/ttyUSB0`, `/dev/serial/by-id/…`, `COM3`). Another name is refused (below). |
| `baud` | 2400 | 300–38400. Most meters speak 2400 Bd. |
| `parity` | `even` | `none`, `odd`, `even` (M-Bus is 8E1). |
| `data_bits` | 8 | 7 or 8. |
| `stop_bits` | 1 | 1 or 2. |
| `timeout_ms` | 1500 | Bound on each answer (50–30 000). |
| `retries` | 2 | Requests again after a broken answer (0–5). Silence is not repeated. |

The link opens a path with the name of a serial device only: `/dev/ttyUSB*`, `ttyACM*`, `ttyS*`,
`ttyAMA*` and the other names of `serial_path_ok` (`crates/wyrm-link-api/src/serial.rs`), `/dev/cu.*`,
`/dev/tty.*`, `/dev/serial0` and `/dev/serial1` (Raspberry Pi), `/dev/serial/by-id/*`, `/dev/serial/by-path/*`, `COMn`. A symbolic link among them must lead
to such a device. A udev name of your own (`/dev/meter`) and a pseudo-terminal are refused: use the
`by-id` name.

### RS-485 connection (`add_rs485_connection`)

M-Bus telegrams on an RS-485 bus: meters with an RS-485 interface (many
heat and electricity meters offer one beside or instead of the M-Bus
two-wire line), or an M-Bus level converter that speaks RS-485 to the
host. Frames, addressing, scans and the register book are those of M-Bus;
only the line differs. RS-485 is half duplex: the master sends, then turns
the line around to listen.

| Param | Default | Meaning |
|---|---|---|
| `port` | — | Serial device of the RS-485 adapter (`/dev/ttyUSB0`, `/dev/ttyAMA0`, `COM3`). |
| `baud` | 2400 | 300–115 200. Meters on RS-485 often speak 2400 or 9600 Bd. |
| `parity` | `even` | `none`, `odd`, `even`. |
| `data_bits` | 8 | 7 or 8. |
| `stop_bits` | 1 | 1 or 2. |
| `direction` | `auto` | Who switches the transceiver between send and listen. `auto`: the adapter does (most USB adapters, and UARTs with the kernel's RS-485 mode set up by the system); `rts`: the link drives RTS high while it sends, low while it listens (a transceiver whose DE/RE is wired to RTS); `rts_inverted`: the other way round. |
| `echo` | false | The adapter hears its own request (two-wire adapters whose receiver stays on). The link reads those bytes back and drops them before it looks for the answer; an echo that differs from the request is reported as another sender on the line. Without it, the echo would be taken for a broken answer. |
| `before_ms` | 0 | With `rts`: wait between RTS to send and the first byte (0–100), for slow transceivers. |
| `after_ms` | 0 | With `rts`: wait after the last byte has left before RTS back to listen (0–100). |
| `timeout_ms` | 1500 | Bound on each answer, counted after the request has left the line. |
| `retries` | 2 | As for a serial line. |

With `rts` the link holds the line in send for the time the request takes
on the wire (bytes × (start + data + parity + stop bits) / baud) and then
`after_ms`: a flush only hands bytes to the driver, so RTS is not dropped
at the flush. The timing is the process's own (a sleep, not the UART's
transmitter-empty interrupt), so a meter that answers within a few
milliseconds may lose the first bytes on a loaded host: use an adapter with
automatic direction control (`auto`) there, or the kernel's RS-485 mode of
the UART (`TIOCSRS485`, set up outside the link, e.g. by a device-tree
overlay), which also is `auto` here. Opening a port with `rts` on a stream
without RTS fails the connection with the reason.

### TCP connection (`add_tcp_connection`)

A transparent M-Bus gateway (the bytes of the line over TCP).

| Param | Default | Meaning |
|---|---|---|
| `host` | — | The gateway. |
| `port` | 10001 | Its TCP port. |
| `timeout_ms` | 3000 | Bound on each answer. A gateway adds its own delay. |
| `retries` | 2 | As for a serial line. |

### Meter (`add_device`)

| Param | Default | Meaning |
|---|---|---|
| `addressing` | `primary` | `primary` or `secondary`. |
| `primary` | 1 | Primary address 0–250. |
| `secondary` | `""` | With `secondary`: eight digits of the identification (`12345678`), or the whole secondary address `id.mmmm.vv.mm` (identification, manufacturer code, version and medium in hex, as a scan shows it: `12345678.2C2D.1B.04`). `F` is a wildcard digit; a mask that selects two meters is a collision. |
| `reset` | `snd_nke` | What a read cycle sends first: `snd_nke` (the meter starts again with its first telegram; with secondary addressing it is sent to address 253 before the selection), `application_reset` (SND_UD CI 50), `none`. |
| `max_telegrams` | 8 | `REQ_UD2` per read cycle at most (1–64). |
| `ping_s` | 300 | Liveness check: `SND_NKE` (primary) or a selection (secondary). |

### Point (`add_point`)

| Param | Default | Meaning |
|---|---|---|
| `record` | — (required) | The record's DIB+VIB in hex without its data (`0C13`, `841006`, `02FD48`), as the register book's `address` column shows it; or a header field: `hdr.id`, `hdr.manufacturer`, `hdr.version`, `hdr.medium`, `hdr.access_number`, `hdr.status`. Checked when the point is added: the hex must be one whole DIB+VIB. |
| `occurrence` | 1 | The n-th record with that DIB+VIB in the read cycle (meters repeat a DIB+VIB, e.g. for historic values without a storage number). |
| `telegram` | 0 | Only records of the n-th telegram of the cycle; 0 = any. |
| `poll_s` | 900 | Poll period. Every poll is a read cycle of the meter. |
| `scale` | 1 | Multiplies the value (already in the record's unit). |
| `unit` | `""` | Empty: the record's unit (`Wh`, `m³`, `°C`, …). |

Points are read only: M-Bus has no standard write of a value, so a `~set`
is refused. Changing a meter is done by the actions `application_reset` and
`set_primary_address`.

## 4. Values

A poll is one **read cycle** of the meter: the reset or selection, then
`REQ_UD2` with the FCB toggled for each next telegram while the meter says
that more records follow (`DIF 1F`), at most `max_telegrams`. All points of
the poll group answer from that cycle; a second poll group of the same
meter within 0.5 s uses the same cycle.

Values are given in the base unit of the VIF table, with the VIF's power
of ten applied: VIF `06` (energy, kWh) gives Wh × 1000, VIF `13` (volume,
litres) gives m³ / 1000, VIF `5A` (flow temperature, 0.1 °C) gives °C / 10.
Units: Wh, J, m³, kg, s/min/h/d, W, J/h, m³/h, m³/min, m³/s, kg/h, °C, K,
bar, HCA, V, A, and the °F and imperial units of table FB; a plain text VIF
(`7C`) gives its own unit. Orthogonal VIFEs for corrections (×10ⁿ⁻⁶, ×1000)
are applied, "per hour" and the like are added to the unit.

| Data | Value |
|---|---|
| Integers of 8–64 bits (type B) | a number |
| BCD of 2–12 digits (type A, `F` as minus) | a number; digits A–E give the bytes in hex |
| Real (type H) | a number |
| Date (type G), date and time (type F, type I) | text, ISO 8601 (`2026-12-05T13:45`); a time the meter marks invalid is a point error |
| Variable length | text (characters, or a BCD or binary number as text) |
| Fabrication number, bus address, error flags (identities) | an unsigned number, not scaled |
| Manufacturer data (`DIF 0F/1F`) | hex text (no point is made of it from a book) |

Header fields: `hdr.id` (the eight digits, text), `hdr.manufacturer` (the
three letters, `KAM`), `hdr.medium` (`Water`, `Heat (outlet)`, …),
`hdr.version`, `hdr.access_number`, `hdr.status` (numbers). A short header
(CI `7A`) has only the access number and status.

## 5. Errors and quality

| What | Result |
|---|---|
| No answer to the reset, selection or `REQ_UD2` | `DriverError::Device`: every point of the poll `uncertain/stale`, then `bad/comm_fail`; the meter `Failed` with the error. |
| A broken answer (checksum, stop byte, cut short) | asked for again `retries` times with the same FCB (the meter repeats the same telegram), then `Device`. Counted as `errors` in the diagnostics. |
| A selection that two meters answer | `Device`: "several meters answered at once". |
| The record is not in the answer | that point only: `bad`, with the record and occurrence in the message. |
| The TCP connection or serial port breaks | `Transport`: the connection `Failed`, its meters `stopped_by_parent`, reconnect with backoff. |

M-Bus has no transaction ids. Every request first drops whatever waits on
the line, so an answer that came too late is never taken for the next one.

## 6. Actions

| Node | Action | Level | What it does |
|---|---|---|---|
| connection | `scan_primary {from = 0, to = 250, add = false}` | config | `SND_NKE` then `REQ_UD2` to each primary address. |
| connection | `scan_secondary {mask = "FFFFFFFF", add = false}` | config | Wildcard selections; a collision is split by the next digit of the identification. |
| meter | `read_register_book {refresh = true}` | read | The book (§7) as a table; `refresh: false` answers the book kept from the last read, if any. |
| meter | `create_from_book {select = "*", folder = "book", merge = true, overwrite = false, poll_s, refresh = false}` | config | Points from the book (§7). |
| meter | `read_now` | read | A read cycle now: the header and every record, as the book (and kept as the book). |
| meter | `application_reset` | write | `SND_UD` CI 50 (after the selection). |
| meter | `set_primary_address {address}` | config | `SND_UD` CI 51 with the record `01 7A <address>`. A meter with primary addressing answers at the new address afterwards: edit the device's `primary`. |

A scan answers a table `{columns, rows}` with `address` (the primary
address, or the secondary address `id.mmmm.vv.mm`), `name` (the device it
would become), `id`, `manufacturer`, `medium`, `version`, `status`,
`primary` (the A field of its answer) and `error` (e.g. two meters on one
primary address). With `add: true` every meter found without an error is
added as a device by itself (the framework's dial-in path, ADR 0059 part 1):
`meter_p<address>` with primary addressing, `meter_<identification>` with
secondary addressing; the answer lists them in `adding`. A device of that
name that is there already is left as it is. A scan holds the connection
while it runs: a scan of 250 silent addresses takes 250 × `timeout_ms`, and
a secondary scan about ten selections per digit along each collision.

## 7. Register book

`read_register_book` reads every telegram of the meter and answers one row
per record, plus one row per header field:

| Column | |
|---|---|
| `id` | the point id it makes: what is measured and its unit (`energy_wh`, `volume_m3`, `flow_temperature_c`, `on_time_h`), then `_s<storage>`, `_t<tariff>`, `_u<subunit>` when not 0, then `_max`, `_min`, `_err` for a function other than instantaneous; a second row with the same id gains `_2`; header fields `hdr_<field>` |
| `address` | the DIB+VIB in hex (`hdr.<field>` for a header field): a point's `record` |
| `name` | for people: `Energy, storage 1, tariff 2` |
| `function`, `storage`, `tariff`, `subunit` | from the DIB |
| `telegram`, `occurrence` | where it came, and the n-th record with this address |
| `type`, `unit`, `value` | `number` or `string`, the unit, the value as read |
| `access` | `r` |
| `point` | `false` for manufacturer data |

The table also says `truncated: true` when the meter had more telegrams than
`max_telegrams`. The book is kept on the connection until it closes.

`create_from_book` picks rows of the kept book (it reads the book first when
`refresh` is set or none is kept) and imports them as one folder of points,
live: nothing reconnects, the new points are polled at once. `select` is
`*` (every row that makes a point) or ids separated by commas, each may end
in `*` (`energy_*, flow_temperature_c, hdr_id`). With `merge` (default) only
the ids the meter does not have yet are added and the others keep their
params, values and history; the answer lists them as `skipped`. `overwrite`
replaces the folder. `poll_s` sets the new points' period (default 900 s).
Since the ids are made from the records, a second book read makes the same
ids, and a merge adds only what is new.

## 8. Simulator

`wyrm-mbus-sim` (feature `bin`; `wyrm_link_mbus::sim` with feature `sim`)
is a transparent TCP gateway with four meters:

| Meter | Primary | Secondary | Records |
|---|---|---|---|
| heat (KAM) | 1 | `12345678.2C2D.1B.04` | two telegrams: energy, volume, temperatures, power, flow, date and time, storage 1, tariffs 1 and 2, fabrication number, error flags, manufacturer data |
| water (SEN) | 2 | `12345699.4CAE.10.07` | BCD volume, storage 1 volume and date, model version text |
| electricity (ABB) | 0 | `87654321.0442.02.02` | energy, tariff 1, voltage, current, real power |
| cold water (SEN) | 0 | `12345611.4CAE.10.16` | BCD volume |

The two meters on primary 0 collide on a primary request and are reached by
secondary address; the three identifications that start with `123456`
collide on a wildcard selection. A meter can be made `silent` or send
`broken` answers (tests). The demo binary counts the heat meter's energy up
by 1 kWh every 10 s.

## 9. Known limits

* **As a component** (`mbus-wasm`) the link has the serial kinds only. A TCP connection stays in the
  tree and says that it runs in the process package `mbus`. A connection opens the one port that a
  person entered in it. The port of an imported connection opens nothing until you enter it with
  ▸ Edit. With `rts` the broker turns the line, not the link's code; the echo is dropped by the
  link in both forms.

- Wireless M-Bus (EN 13757-4) and encrypted telegrams (security modes 5
  and 7) are not supported.
- M-Bus slave mode (serving the tree to another master) is not supported.
- No writes of records (SND_UD with data) other than the primary address.
- Fixed data structure answers (CI 73/77) are not read.
- Serial ports are not listed in the add form (`port` is a name of every
  connection kind, and the form's list of found values goes by the name).
- RS-485 direction control by RTS is timed by the process; the link does
  not set the kernel's RS-485 mode itself (no `ioctl`: the workspace has no
  `unsafe` code). Tested with a stand-in line that records RTS and echoes
  requests, not yet on a real RS-485 adapter.
- Tested against the simulator and the example telegram of the M-Bus
  documentation; not yet against a real meter or gateway.
