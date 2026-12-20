# ADR 0071 — Wireless M-Bus: a receiver link for EN 13757-4 meters

**Status:** proposed, built · 2026-12-16. Asked by the owner on 2026-12-16 as the next item of the links roadmap ("двигаємось далі по списку"): wireless M-Bus (EN 13757-4) in modes T1, C1 and S1 through the usual USB receivers (IMST iM871A, Amber AMB8465), telegrams decoded with AES modes 5 and 7 and a key per meter, meters heard found and added. Touches ADR 0004 (driver framework), ADR 0059 (dial-in path, register books, the wired `mbus` link), ADR 0043 (official links), `docs/links.md`.

## Context

Most water meters, heat cost allocators and many heat and gas meters in Europe do not hang on a wired M-Bus line: they send a telegram by radio every few seconds to a few minutes (walk-by, drive-by and fixed networks, OMS). The application layer is the one of wired M-Bus (EN 13757-3 data records), which `links/mbus` already reads. What differs:

1. **Nobody asks.** A meter sends on its own; the receiver only listens. There is no request, no address to poll, no answer to wait for.
2. **Encryption is the rule.** Telegrams are encrypted with a key per meter that the utility or the manufacturer hands over: TPL security mode 5 (AES-128-CBC, IV of the meter's address and access number), mode 7 of OMS 4 (AES-128-CBC with a key derived per message by AES-CMAC, the AFL carrying a counter and a MAC), and the ELL's AES-128-CTR (Kamstrup and others).
3. **The receiver is a stick with its own host protocol.** The iM871A speaks WiMOD HCI (SOF `A5`, endpoint and message ids, optional RSSI and CRC-16/CCITT); the AMB8465 speaks its command mode (`FF cmd len payload xor`) or hands telegrams over plain. A software radio (`rtl_wmbus`) prints telegrams as lines of hex.
4. **The operator does not know what is on the air.** A receiver hears every meter in range, also the neighbours'.

## Decision

A new framework link **`wmbus`** (`links/wmbus`, crate `wyrm-link-wmbus`), embedded in `wyrmd` and as a process package, next to `mbus` and reusing its application layer (records, units, header fields, register book, the cycle index) as a library. The wired link is not changed.

**Tree.** `<connection>/<meter>/[<folder>/…]<point>`.

- Connection kinds: `im871a_connection` and `amb8465_connection` (`serial_port`, `link_mode` `t1 | c1 | c1_t1 | s1`, `auto_add`, `timeout_ms`; the serial port may be `tcp://host:port` of a serial-to-TCP bridge), `hex_tcp_connection` (`host`, `port`, `auto_add`: lines of hex, `rtl_wmbus` output or one telegram per line).
- Device: one meter by `id` (8 digits) and optional `manufacturer` (3 letters), `key` (secret, 32 hex digits, empty when the meter does not encrypt), `stale_s` (default 3600).
- Point: `record` (DIB+VIB in hex as in `mbus`, `hdr.<field>`, or `radio.rssi` / `radio.telegrams`), `occurrence`, `poll_s` (default 10), `scale`, `unit`. Read only.

**Receiving.** Opening a stick sets it up as its manual says (iM871A: ping, device information, link mode with RSSI, in RAM; C1+T1 refused below firmware 1.4. AMB8465: read its parameters for the RSSI flag, set the receive mode, in RAM) and starts a task that reads every telegram into a table of meters heard (last 8 telegrams per meter, at most 5000 meters). Frames come with or without the link layer CRCs (formats A and B are told apart and checked). Nothing is ever sent to a meter.

**Reading.** A poll decrypts the device's telegrams it has not read yet with the device's key, keeps the last telegram of each kind (by its record addresses, at most 4) and answers its points from them (`STALE_WHILE_WAITING = false`: a late poll loses nothing). Two devices of one meter with different keys read apart. Each kept telegram lasts `stale_s` from its own arrival, whatever else is heard of the meter: a record no longer sent goes bad, and a device whose meter sends only telegrams it cannot read fails after that time; single unreadable telegrams between good ones (a compact frame) do not. TCP receivers are probed by keepalive (30 s idle, every 10 s), since the link itself sends nothing. A meter not heard for `stale_s`, a missing key, a wrong key (no `2F 2F` after mode 5/7, a bad ELL payload CRC) or a bad AFL MAC fail the device with that reason; a wrong key never yields values.

**Security.** TPL modes 0, 5 and 7 (KDF 0 and 1, AFL MAC checked when present), ELL I–IV, ELL AES-CTR. Refused with a reason: compact frames (CI 79), TPL mode 10 (AES-CCM) and the others, fragmented AFL, manufacturer application layers.

**Meters heard.** `heard_meters` (read) lists every meter in the table (number, manufacturer, medium, version, security, RSSI, telegrams, age, whether a device reads it). `take_heard {select, key?}` (config; names starting `add_` are the framework's) adds the picked meters as devices `meter_<id>` through the dial-in path of ADR 0059 (`Driver::listens`, `Driver::arrivals`), with the key given for all of them; with `auto_add` every meter heard for the first time is added by itself (without a key). A meter some device of the connection reads is never added again.

**Register book.** `read_register_book` (read) is one row per record of the meter's kept telegrams (ADR 0059 part 2, `mbus` rows); `create_from_book` (config) imports the rows picked as a folder of points, live. `last_telegram` (read) shows the last frame in hex, its security, RSSI, age and why it could not be read.

## Consequences

- The radio side needs no framework change: the dial-in hooks of ADR 0059 carry the meters heard.
- Verified against real telegrams with published keys (wmbusmeters' test vectors: Qundis Caltos mode 5 short header, Aventies mode 5 long header, Ebeco ELL + mode 5, Kamstrup Multical 21 ELL AES-CTR, its format B CRCs too), RFC 4493 and NIST SP 800-38A vectors for the ciphers, and the simulator `wyrm-wmbus-sim` (the three receivers, meters in modes 0, 5 and 7). Mode 7 is checked only against our own encoder (no published mode 7 telegram with its key was found), and no real stick has been run yet: both are the first things to check on hardware.
- Values carry the time of the poll, not of the telegram (a per-value time hook is on the DNP3 work, PR #280; `wmbus` can take it once it lands).
- Not built: sending (S2/T2/C2 requests, installation confirmations), compact frames and their format signatures, mode 10 (OMS 5), modes N and F, other receivers (CUL, RC1180, an SDR directly), manufacturer decoders (values in records beyond EN 13757-3).
