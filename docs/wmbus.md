# Wireless M-Bus link

The `wmbus` link reads wireless M-Bus meters (EN 13757-4, OMS): water
meters, heat cost allocators, heat, gas and electricity meters that send a
telegram by radio every few seconds or minutes. It is a **receiver**: it
listens through a USB stick (IMST iM871A, Amber / Würth AMB8465) or takes
telegrams as lines of hex from a TCP server (`rtl_wmbus`, a gateway), and
sends nothing to a meter. It runs on the driver framework (ADR 0004), so
connections, devices and points have the same actions, states and quality
as every framework link ([`docs/links.md`](links.md)). Design: ADR 0071.

Code: `links/wmbus` (`wyrm-link-wmbus`): the link layer and its CRCs
(`src/frame.rs`), ELL, AFL and TPL with the security modes
(`src/telegram.rs`), the ciphers (`src/crypto.rs`), the sticks' host
protocols (`src/stick.rs`) and the receiver's task with the table of meters
heard (`src/radio.rs`). The data records, units, header fields and register
book are those of the wired link (`links/mbus`, [`docs/mbus.md`](mbus.md)).

## 1. Run it

| Mode | How |
|---|---|
| Built in | *Install Link ▸ from Driver*, driver `wmbus`; or `wyrmd link wmbus` as a process link. |
| Package | `wmbus` (`wyr link pack --manifest-path links/wmbus/Cargo.toml`), binary `wyrm-link-wmbus` (feature `process`). |
| Simulator | `cargo run -p wyrm-link-wmbus --features bin --bin wyrm-wmbus-sim -- --listen 127.0.0.1:10002 --stick im871a` |

The simulator is a receiver on TCP (`--stick im871a | amb8465 | hex`) with
three meters: water `11223344` in mode 5 (key
`000102030405060708090A0B0C0D0E0F`), heat `55667788` in mode 7 (key
`F0E0D0C0B0A090807060504030201000`) and electricity `99000011` in plain.
Point a stick connection at it with `serial_port: "tcp://127.0.0.1:10002"`,
a hex connection with `host`/`port`.

## 2. Tree

```
<connection>            one receiver: a stick, or a TCP server of hex lines
  status, error
  heard_meters, take_heard
  <meter>               a device: one meter, by its identification number
    status, error
    read_register_book, create_from_book, last_telegram
    [<folder>/…]        up to 4 folders deep (`book` for points from the book)
      <point>           one record of the meter's telegrams, a header or radio field
```

## 3. Parameters

### iM871A and AMB8465 sticks (`add_im871a_connection`, `add_amb8465_connection`)

| Param | Default | Meaning |
|---|---|---|
| `serial_port` | — | The stick's serial port (`/dev/ttyUSB0`, `COM3`; the form lists the host's ports, *Rescan for serial ports* reads them again), or `tcp://host:port` of a serial-to-TCP bridge (`ser2net`) that has the stick. The iM871A runs at 57 600 Bd, the AMB8465 at 9 600 Bd, 8N1. |
| `link_mode` | `c1_t1` | What the radio hears: `t1`, `c1`, `c1_t1` (both at once), `s1`. The iM871A hears C1 and T1 at once from firmware 1.4; an older stick refuses it at open with its firmware in the error. The AMB8465 hears T1 in its mode T2-other, C1 and C1+T1 in C2/T2-other, S1 in S2. |
| `auto_add` | false | Add every meter heard for the first time as a device (§6). |
| `timeout_ms` | 3000 | Bound on each answer of the stick while it is set up. |

At open the link sets the stick up and waits for each answer: the iM871A
gets a ping, a request for its device information and its link mode with
the RSSI on; the AMB8465 is asked for its parameters (whether it appends
the RSSI) and gets its receive mode. Both settings go to the stick's RAM:
nothing is written to its flash, and a stick re-plugged is set up again
when the link reconnects.

### Hex telegrams over TCP (`add_hex_tcp_connection`)

| Param | Default | Meaning |
|---|---|---|
| `host` | — | The server. |
| `port` | 2000 | Its TCP port. |
| `auto_add` | false | As for a stick. |
| `timeout_ms` | 3000 | Bound on the connect. |

Each line is a telegram: `rtl_wmbus` output
(`T1;1;1;<time>;<rssi>;<rssi>;<id>;0x<frame>`) or the frame's hex alone
(spaces allowed). A frame may carry its link layer CRCs (format A or B) or
not; lines that hold no telegram are skipped. `rtl_wmbus` gives no RSSI in
dBm, so `radio.rssi` reads nothing there. With `rtl_sdr … | rtl_wmbus |
nc -l 2000` (or `socat`) on the radio's host the link reads it over TCP.

### Meter (`add_device`)

| Param | Default | Meaning |
|---|---|---|
| `id` | — (required) | The eight digits of the meter's identification number (printed on the meter, the A field of its telegrams). |
| `manufacturer` | `""` | Its three letters (`KAM`, `QDS`, `APA`, …). Empty: any meter with that number (the one heard last when two share it). |
| `key` | `""` | The meter's AES-128 key: 32 hex digits, from the utility or the manufacturer. Secret: kept sealed, never shown. Empty for a meter that does not encrypt. |
| `stale_s` | 3600 | How long a value lasts after the telegram it came in: a record not sent again for this long goes bad, and the meter's device fails when no telegram of it was read for this long (10 s – 7 days). Most meters send every 8 s to 15 min. |
| `accept_plain` | false | With a `key`: also take telegrams of the meter that are not encrypted. For a meter that sends some of them (installation, short telegrams) in plain. |

### Point (`add_point`)

| Param | Default | Meaning |
|---|---|---|
| `record` | — (required) | The record's DIB+VIB in hex (`0413`, `0C13`, `426C`), as the register book's `address` column shows it; a header field `hdr.id`, `hdr.manufacturer`, `hdr.version`, `hdr.medium`, `hdr.access_number`, `hdr.status`; or a radio field `radio.rssi` (dBm of the last telegram, when the stick gives it) or `radio.telegrams` (count). |
| `occurrence` | 1 | The n-th record with that DIB+VIB in the meter's kept telegrams. |
| `poll_s` | 10 | How often the point reads the meter's last telegrams. Nothing is sent: a poll only reads what the receiver heard. |
| `scale` | 1 | Multiplies the value. |
| `unit` | `""` | Empty: the record's unit. |

Values and units are those of the wired link ([`docs/mbus.md`](mbus.md)
§4): VIF `13` (volume, litres) gives m³ / 1000, VIF `06` (energy, kWh)
gives Wh × 1000, and so on. Points are read only.

## 4. Telegrams and keys

The receiver's task takes every telegram it hears into a table of meters
(the last 8 telegrams of each, at most 5000 meters). A poll of a device
decrypts the telegrams of its meter it has not read yet with the device's
key and keeps the last telegram of each kind (meters often alternate a
short and a long telegram; up to 4 kinds by their record addresses). Its
points answer from those, the newest first. A kept telegram is forgotten
`stale_s` after it came, though the meter is still heard with others.

| Security | |
|---|---|
| none | TPL security mode 0, CI `7A`, `72` or `78`. |
| `mode_5` | AES-128-CBC, IV = manufacturer, address (of the long header when there is one) and access number × 8. The decrypted payload must start `2F 2F`. |
| `mode_7` | AES-128-CBC with IV 0 and the key derived per message (OMS 4: AES-CMAC of the key over the AFL's message counter and the meter's number); the AFL's MAC is checked with the derived MAC key. |
| `ell_ctr` | the extended link layer's AES-128-CTR (Kamstrup and others); the payload CRC must check. |

A meter whose telegrams the link cannot read fails its device with the
reason, which `last_telegram` also shows: no key, a wrong key, a bad MAC,
or a telegram the link does not read: compact frames (CI `79`, they need
the meter's format frame), TPL mode 10 (AES-CCM, OMS 5), fragmented AFL
messages, manufacturer application layers. A wrong key is never read as
values. A device with a key takes encrypted telegrams only; `accept_plain`
takes both.

## 5. Errors and quality

| What | Result |
|---|---|
| The meter is not heard yet, or not for `stale_s` | `DriverError::Device`: every point `uncertain/stale`, then `bad/comm_fail`; the meter `Failed` with the reason. |
| No key, wrong key, bad MAC, a plain telegram for a device with a key, unsupported layer | the same, with that reason, once no telegram of the meter was read for `stale_s` (at once when none was read before). One telegram that cannot be read between good ones changes nothing; `last_telegram` shows its `error`. |
| The record is not in the meter's telegrams | that point only: `bad`, with the record in the message. |
| The stick does not answer its set-up, the port or the TCP connection breaks | `Transport`: the connection `Failed`, its meters `stopped_by_parent`, reconnect with backoff. A TCP peer silent for 30 s is probed every 10 s (keepalive), so one that went away without a word breaks the connection after about two minutes. |

## 6. Meters heard

| Node | Action | Level | What it does |
|---|---|---|---|
| connection | `heard_meters {only_new = false}` | read | Every meter the receiver hears: `id`, `manufacturer`, `medium`, `version`, `security`, `rssi`, `telegrams`, `age_s`, `known` (a device of this connection reads it) and `note` (a meter behind a radio converter, or why its layers are not read); with `receiver` (what the stick said of itself), `telegrams` and `bad` counts. `only_new`: only the meters no device reads. |
| connection | `take_heard {select = "*", key}` | config | Adds the picked meters (`*`, or numbers separated by commas) as devices `meter_<id>` with their manufacturer and, if given, the key (for all of them). A meter a device reads already is skipped; the answer lists the names in `adding`. |
| meter | `read_register_book` | read | The book of the meter's kept telegrams (the wired link's columns, [`docs/mbus.md`](mbus.md) §7). |
| meter | `create_from_book {select = "*", folder = "book", merge = true, overwrite = false, poll_s}` | config | Points from the rows picked, imported live. |
| meter | `last_telegram` | read | The last frame in hex, its `security`, `rssi`, `age_s`, `received_us` and `error` (why it could not be read, if so). |

With `auto_add` on a connection every meter heard for the first time is
added by itself, without a key: an encrypted one fails with "no key" until
the device's `key` is set (Edit). In a block of flats a receiver hears the
neighbours' meters too; `take_heard` with the numbers you need is the
usual way.

## 7. Not supported

Sending (S2/T2/C2 requests, installation confirmations), compact frames,
TPL mode 10 and other modes, modes N (169 MHz) and F, other receivers (CUL,
RC1180, an SDR without `rtl_wmbus`), manufacturer-specific decoding of
values beyond EN 13757-3 records. Values carry the time of the poll, not of
the telegram. Checked against real telegrams with published keys (mode 5,
ELL AES-CTR) and the simulator; mode 7 only against the link's own encoder,
and no real stick has been run yet.
