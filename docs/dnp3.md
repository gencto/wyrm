# DNP3 link

`links/dnp3` is a DNP3 master (IEEE 1815-2012) on the driver framework
(ADR 0004, ADR 0059 part 3). The codec is in the crate: FT3 link frames with
CRC-16/DNP, the transport function, the application layer and the objects a
master reads and commands. No DNP3 library is used.

It reads outstations over TCP or a serial line, takes outstations that dial
in to a listener, writes binary and analog outputs, and reads an
outstation's register book (ADR 0059 part 2). A `tcp_server` connection is
the other side: an outstation that serves values from the tree to DNP3
masters and takes their commands (section 11).

## 1. Run it

* Embedded in `wyrmd` as the driver `dnp3`, or as a process link: binary
  `wyrm-link-dnp3` (feature `process`).
* Simulator: `wyrm-dnp3-sim` (feature `bin`), section 9.

## 2. Tree

```
<connection>/                tcp_client | serial_connection | tcp_listener | tcp_server
  <outstation>/              one outstation by its link address
    [<folder>/…]<point>      one value: type + index
```

A connection is one channel. Over one `tcp_client` or `serial_connection`
the master can talk to several outstations (a terminal server, a multidrop
line), each a device by its `outstation_address`. A `tcp_listener` is a
port that outstations dial in to; each TCP session is a channel of its own.

## 3. Parameters

### TCP client (`tcp_client`)

| Param | Default | |
|---|---|---|
| `host` | | outstation or terminal server |
| `port` | 20000 | |
| `master_address` | 1 | 0–65519 |
| `timeout_ms` | 3000 | per request (100–60 000); also the TLS handshake |
| `tls` | false | DNP3 over TLS (section 8) |
| `ca_pem` | | with `tls`: CA certificates the outstation's certificate must chain to (required) |
| `server_name` | | with `tls`: the name checked in the outstation's certificate; empty: `host` |
| `cert_pem`, `key_pem` | | with `tls`: the master's certificate and its key (secret); IEC 62351-3 asks for one |

### Serial connection (`serial_connection`)

| Param | Default | |
|---|---|---|
| `serial_port` | | `/dev/ttyUSB0`, `COM3`; "Rescan for serial ports" lists them |
| `baud` | 9600 | 300–1 000 000 |
| `data_bits` | 8 | 5–8 |
| `parity` | `none` | `none`, `odd`, `even` |
| `stop_bits` | 1 | 1–2 |
| `master_address` | 1 | |
| `timeout_ms` | 3000 | |

The serial port is named `serial_port`, not `port`: the framework offers
choices by parameter name across connection kinds, and the TCP kinds have a
numeric `port`.

### TCP listener (`tcp_listener`)

| Param | Default | |
|---|---|---|
| `listen_host` | `127.0.0.1` | see section 8 |
| `listen_port` | 20000 | |
| `master_address` | 1 | |
| `identify_by` | `link_address` | `link_address` or `peer_ip` |
| `identify_s` | 10 | 1–600 s |
| `allowed_peers` | empty | IPs or networks, comma-separated (`10.0.0.0/8, 192.168.1.7`); empty = any |
| `auto_add` | true | an outstation that dials in appears as a device by itself |
| `max_devices` | 100 | 1–10 000 |
| `timeout_ms` | 3000 | also each session's TLS handshake |
| `tls` | false | outstations dial in over TLS (section 8) |
| `cert_pem`, `key_pem` | | with `tls`: the master's certificate (with its chain) and key (secret); required |
| `client_ca_pem` | | with `tls`: only outstations whose certificate these CAs signed; empty: any (warned off loopback) |

`allowed_peers` is parsed when the connection is added or edited: a bad
entry refuses the edit. An IPv4 peer seen on an IPv6 socket
(`::ffff:a.b.c.d`) matches its IPv4 network. Sessions open at once are
bounded by `max_devices` + 16; more are closed.

### Outstation (device)

| Param | Default | |
|---|---|---|
| `outstation_address` | 1024 | 0–65519 |
| `peer_ip` | empty | on a listener that identifies by peer IP: the outstation's IP (checked as an IP address) |
| `integrity_s` | 300 | class 0 read this often; 0 = only after a (re)connect or a restart |
| `event_s` | 5 | classes 1–3 read this often; 0 = only when IIN says events wait |
| `unsolicited` | false | enable unsolicited responses of classes 1–3 (else disabled at start) |
| `time_sync` | `none` | `none`, `lan` (record current time + g50 v3), `non_lan` (delay measure + g50 v1) |
| `select_before_operate` | true | false = direct operate |
| `event_time` | true | a value from an event carries the outstation's time of the event; false = the time it was read |
| `freeze_s` | 0 | freeze the counters this often, then read the frozen counters; 0 = never |
| `freeze_clear` | false | the periodic freeze clears the counters (FREEZE_CLEAR instead of IMMED_FREEZE) |
| `ping_s` | 30 | a REQUEST_LINK_STATUS this often; 0 = none |
| `sav5` | false | Secure Authentication v5 with this outstation (section 12) |
| `sav5_user` | 1 | the SAv5 user number |
| `update_key` | empty | secret: the user's update key, 32 hex digits (AES-128) or 64 (AES-256); required with `sav5` |
| `sav5_allow_sha1` | false | take HMAC-SHA-1 when the outstation asks for it (old devices) |
| `sav5_key_change_s` | 900 | new session keys this often (10–7200) |
| `sav5_key_change_count` | 1000 | new session keys after this many authentications |
| `sav5_aggressive` | false | aggressive mode: critical requests carry their MAC once a challenge was answered |

### Point

| Param | Default | |
|---|---|---|
| `type` | `binary_input` | `binary_input`, `double_bit_input`, `binary_output`, `counter`, `frozen_counter`, `analog_input`, `analog_output` |
| `index` | | the point index in the outstation |
| `poll_s` | 1 | how often the framework reads it from the image |
| `scale`, `offset` | 1, 0 | value = raw × scale + offset |
| `unit` | | |
| `writable` | false | binary and analog outputs only |
| `command` | `latch` | binary outputs: `latch`, `pulse`, `close_trip` |
| `on_ms`, `off_ms` | 1000, 0 | pulse times of the CROB |
| `ao_variation` | `int32` | analog outputs: `int32`, `int16`, `float32`, `float64` (g41 v1–v4); on a `tcp_server` also the variation an analog input or output is served in |
| `writable_by_master` | false | on a `tcp_server`: a master's commands set this output (section 11) |
| `event_class` | 1 | on a `tcp_server`: a change is an event of this class (1–3); 0 = no events |

## 4. Values

Values are events. Each channel's task keeps one measurement image per
outstation, filled by:

* the **integrity poll** (class 0, plus classes 1–3): at the start of each
  session, after a restart, and every `integrity_s`;
* the **event poll** (classes 1–3): every `event_s`, and at once when IIN
  says class events wait;
* **unsolicited responses**, confirmed when the outstation asks.

A framework poll sends the read that is due and answers the planned points
from the image; a point the outstation never reported after an integrity
poll is an error ("the outstation reports no analog input 7").

**Events and their times.** Every event of a point since its last poll is
a sample of its own, in the order the outstation sent them, so a burst
between two polls (on, off, on) shows each change. Up to 32 events per
point wait for the poll; beyond that the oldest go (the last value is
always kept). The sample's time is the outstation's time of the event
(absolute, or relative to a common time object) with `event_time` on; a
time before 2000 (an outstation whose clock was never set) or ahead of the
broker's clock is replaced by the time it was read, as is the time of a
static value. A point's time only grows: an event of before the point's last
sample (an outstation whose clock is behind, or an event that happened
before the value the master read last) also gets the time it was read, and
events of one millisecond follow each other by 1 µs. Set `time_sync` so the
outstation's clock is right. A point starts keeping events at its first poll.

The image is per outstation and per session: a new session of an
outstation (a reconnect, a new dial-in) starts it empty, with the register
book, and the integrity poll fills it again; a listener's image goes when
its session ends. One image holds 10 000 points at most (a register book's
bound): a point beyond them is not kept (logged at debug), the points in it
are still updated.

| Type | Static group | Value |
|---|---|---|
| binary input / output | g1 / g10 | bool |
| double-bit input | g3 | 0 intermediate, 1 off, 2 on, 3 indeterminate |
| counter / frozen counter | g20 / g21 | uint (float when scaled) |
| analog input / output | g30 / g40 | float |

All variations a master meets are decoded (with and without flags, 16/32
bit, float, double, events with and without time, packed binaries).

## 5. Quality, IIN and restarts

* A point whose flags lack ONLINE or carry COMM_LOST is a point error with
  its flag names (`bad/device_error`, value kept), e.g. `flags COMM_LOST`.
* No answer within `timeout_ms`: the device goes stale, then bad
  (`comm_fail`); a closed session fails the connection and stops its
  children.
* A response with another application sequence than the request's is
  dropped and counted (`dropped`).
* A channel takes frames only from the outstations the link sent a
  request or a link status to on it, and on a listener from the
  outstation the session was identified with. Frames from any other
  source address are dropped and counted (`dropped`) before they make any
  state (no image, no reassembly), so a stranger on a shared line or a
  dial-in session cannot fill the master's memory. An outstation's
  unsolicited response that comes before the master's first request to it
  is dropped too; the integrity poll reads what it said.
* A transport segment out of sequence drops the fragment being joined and
  is counted (`dropped`).
* IIN DEVICE_RESTART: the restart bit is cleared (write g80 v1 index 7),
  an integrity poll follows, and the time is set when the device asks.
* IIN NEED_TIME: the time is set by `time_sync` (`lan` when `none`).
* The connection's diagnostics count `unsolicited` responses and `dropped`
  frames and fragments beside the framework's counts.

## 6. Writes

* **Binary output**: a CROB (g12 v1). `latch`: LATCH_ON for true, LATCH_OFF
  for false; `pulse`: PULSE_ON for true (false refused); `close_trip`: CLOSE
  for true, TRIP for false (pulse, `on_ms`/`off_ms`).
* **Analog output**: g41 in `ao_variation`; a value that does not fit it
  (a fraction for an integer variation, out of range) is refused.
* By SELECT then OPERATE (`select_before_operate`), else DIRECT_OPERATE.
* A command whose status is not SUCCESS is a point error with the status's
  name (`NOT_SUPPORTED`, `LOCAL`, …). Nothing is shown before the
  read-back: the output's static object is read at once, then the
  framework reads the point.

## 7. Actions

| Where | Action | Level | |
|---|---|---|---|
| `tcp_listener` | `sessions` | read | the open sessions: identity, peer, outstation address, since, frames in/out |
| device | `read_register_book {refresh}` | read | the book as a table (below) |
| device | `create_from_book {select, folder, merge, overwrite, poll_s, refresh}` | config | a folder of points of the rows picked |
| device | `integrity_poll` | read | IIN, object count, count per type |
| device | `read_attributes` | read | device attributes (g0, all variations) by name |
| device | `time_sync {method}` | write | `lan` or `non_lan`; empty = the device's `time_sync` |
| device | `enable_unsolicited` / `disable_unsolicited` | write | classes 1–3 |
| device | `freeze {start, stop}` | write | IMMED_FREEZE of the counters (empty: every one; `stop` empty: `start` only), then the frozen counters are read |
| device | `freeze_and_clear {start, stop}` | config | FREEZE_CLEAR: as `freeze`, and the counters go to 0 |
| device | `freeze_at_time {at_ms, interval_s, start, stop}` | write | FREEZE_AT_TIME: the outstation freezes at `at_ms` (empty or 0: now) and every `interval_s` after it (0: once) |
| device | `cold_restart` / `warm_restart` | config | the outstation's answer (time to wait) |

### Register book

`read_register_book` runs an integrity poll and reads the device
attributes (g0 v254) and answers a table value `{columns, rows}` with the
columns `id, address, name, type, unit, access, value, flags, variation,
point`:

* one row per point: `id` = `<prefix>_<index>` (`bi`, `dbi`, `bo`, `cnt`,
  `fcnt`, `ai`, `ao`), `address` = `g30v1:7`, `access` `r` or `rw`
  (outputs);
* one row per attribute: `id` = `attr_<variation>`, `point` false.

The book read last is kept for the session; `refresh: false` answers it.
At most 10 000 rows.

`create_from_book` picks rows by `select` (ids, comma-separated, each may
end in `*`: `ai_*`; `*` = every point row) and makes the points in
`folder`. With `merge` only points the device lacks are added; with
`overwrite` a folder of that name is replaced. Created points are read
only: set `writable` on outputs to command them. Ids that match nothing
are answered as `unmatched`.

## 8. Dial-in and security

A `tcp_listener` identifies each session:

* `link_address`: by the source address of the first frame the
  outstation sends (most send a null unsolicited response or a link status
  request at once); no frame within `identify_s` closes the session.
* `peer_ip`: by the peer's IP address, matched against devices'
  `peer_ip`; the link address is taken from the first frame, or 1024 when
  none came within `identify_s`. Two outstations with the same link
  address behind two IPs are two devices, each with its own image and
  schedule. A device of such a listener without `peer_ip` fails ("peer_ip
  is empty"); on a listener by `link_address` a device's `peer_ip` is not
  used.

With `auto_add` the outstation is reported to the framework, which adds a
device `outstation_<address>` (or `ip_<address>` by peer IP) with
`outstation_address` / `peer_ip` set (ADR 0059). A device whose session is
gone fails with "not connected" until it dials in again; a new session
starts its schedule again (integrity poll first).

DNP3 without Secure Authentication (section 12) or TLS has no
authentication. Therefore:

* the listener binds to `127.0.0.1` by default;
* bound elsewhere, the connection's status note (`attr.warning`) says so,
  and names an empty `allowed_peers`;
* `allowed_peers` closes every other peer before a byte is read;
* run DNP3 over a VPN or a closed network, or use TLS (below).

### TLS

With `tls` the TCP kinds speak DNP3 over TLS (IEC 62351-3, as IEEE 1815
profiles it): TLS 1.2 or 1.3 (rustls with the workspace's ring provider;
nothing older is offered) under the DNP3 frames, often on port 19999. The
params and their checks are those of the IEC 104 link. Certificates are
given as PEM text; a private key is a secret (sealed, never shown in
`~meta.cfg` or echoed in an error). A form that takes a secret on one
line drops its line ends; the link puts them back.

* A `tcp_client` trusts only `ca_pem` and checks `server_name` (else
  `host`) in the outstation's certificate; with `cert_pem` + `key_pem` it
  shows the master's certificate, which an outstation with mutual TLS
  requires. A refused handshake ends the connection with `TLS: …` in
  `error` (with TLS 1.3 an outstation that refuses the master's
  certificate is seen at the first read: `read: invalid data`) and the
  usual back-off.
* A `tcp_listener` is the TLS server: it shows `cert_pem` + `key_pem` and,
  with `client_ca_pem`, takes only outstations whose certificate those
  CAs signed. Each handshake runs in the session's own task under
  `timeout_ms`, after `allowed_peers`; a peer refused there is logged at
  info and never becomes a session or a device. Without `client_ca_pem`
  any peer is taken; off loopback, `attr.warning` says so.
* The params are checked at Add/Edit: a certificate or key without
  `tls`, `tls` without `ca_pem` (client) or `cert_pem` + `key_pem`
  (listener), a text that is no PEM, a key that does not fit its
  certificate.
* Not done: revocation lists, the renegotiation rules of IEC 62351-3
  edition 1 (rustls has none). Secure Authentication is section 12; TLS
  and SAv5 may run together.

## 9. Simulator

```sh
cargo run -p wyrm-link-dnp3 --features bin --bin wyrm-dnp3-sim -- \
  --listen 127.0.0.1:20000 --address 1024 --master 1 --points 10
# or dial a master's listener:
cargo run -p wyrm-link-dnp3 --features bin --bin wyrm-dnp3-sim -- --dial 127.0.0.1:20001
```

The outstation has `--points` points of every type. Analog input 0 moves
between 18 and 26 once per second and binary input 0 turns every 10 s,
each change an event of class 1 (sent unsolicited when enabled). It
answers reads by class and by range, CROB and analog output commands
(select/operate/direct), counter freezes (with and without clear;
FREEZE_AT_TIME is only recorded), restarts (with the restart bit), time
sync, and the device attributes. Events carry their time. The test suite (`tests/sim.rs`) also uses it to
make points go offline, to stay silent and to answer with a wrong sequence.

`--sav5-key-file <file>` makes it ask the master for Secure Authentication
(user 1, HMAC-SHA-256/16) with the update key in that file (32 or 64 hex
digits; a key is never an argument); `--sav5-aggressive` also takes
aggressive mode.

## 10. Known limits

* Secure Authentication: symmetric update keys only (section 12). The
  simulator binary has no TLS flags (the tests run it over TLS in
  process: `sim::listen_tls`, `sim::dial_tls`).
* The outstation side (`tcp_server`) has the limits of section 11.
* No file transfer, data sets, or octet strings as points. Freezes are
  the acknowledged forms; a periodic freeze runs on the master's clock
  from the session's start (for freezes on the quarter hour use
  `freeze_at_time`).
* Tested against the in-crate simulator and against opendnp3 3.1.2 as
  the outstation (`tests/interop.rs`, opt-in, see
  `tool/dnp3-interop/README.md`): polls, events with their times,
  CROB and analog output select/operate, freeze and freeze-and-clear,
  time sync, the book, unsolicited on/off, mutual TLS with OpenSSL, and
  an opendnp3 outstation dialing in to `tcp_listener`. opendnp3 has no
  group 0 attributes and no FREEZE_AT_TIME: `read_attributes` and
  `freeze_at_time` return its refusal. Not yet run against a real
  outstation.

## 11. Outstation side (`tcp_server`)

A `tcp_server` connection serves the tree to DNP3 masters (a SCADA, a
gateway): its devices are the outstation addresses it serves, its points the
objects by type and index (ADR 0024 server kind, ADR 0059 amendment
2026-12-16). Points are not polled and take `~set` at level write whatever
`writable` says: the value set is the value served.

| Param | Default | |
|---|---|---|
| `listen_host` | `127.0.0.1` | another address is warned (`attr.warning`) unless TLS with `client_ca_pem` |
| `listen_port` | 20000 | |
| `master_address` | 1 | frames from another source address are dropped |
| `allowed_peers` | empty | as on `tcp_listener` |
| `max_clients` | 1 | 1–16 masters at once; one more is closed at once |
| `unsolicited` | true | a null unsolicited response at the start of each session, then events of the classes a master enables; false = ENABLE_UNSOLICITED is refused |
| `event_buffer` | 1000 | events kept per master session and outstation; the oldest go when it is full (IIN2.3) |
| `select_s` | 10 | an OPERATE must follow its SELECT within this time |
| `timeout_ms` | 5000 | a confirm waited for (an unsolicited response is sent again after it, with the same sequence, until confirmed), and a master's TLS handshake |
| `keep_alive_s` | 60 | a master quiet this long is asked for its link status; its session ends, and its place is free, when nothing comes within `timeout_ms`; 0 = never asked |
| `tls`, `cert_pem`, `key_pem`, `client_ca_pem` | | as on `tcp_listener`: the outstation's certificate, masters whose certificate these CAs signed |

Of the device params only `outstation_address` counts. Two devices with
one address: the first by name serves it, the other fails. Within a device
a type and index is served once.

**Values.** A value set in the tree is what a master reads, in the point's
variation: binary g1 v2, double bit g3 v2, binary output g10 v2, counter
g20 v1, frozen counter g21 v1, analog input g30 v1/v2/v5/v6 and analog
output g40 v1/v2/v3/v4 by `ao_variation` (`int32` rounds: 21.5 is served
as 22, and the tree shows 22). Raw = (value − offset) / scale. A value the
variation cannot hold is refused (`out of the variation's range`). A point
the tree never set is served with the RESTART flag and without ONLINE
(value 0), which masters show as not valid.

**Events.** A change of a point with `event_class` 1–3 is an event of that
class, with the host's time: g2 v2, g4 v2, g11 v2, g22 v5, g23 v5, g32 and
g42 v3/v4/v7/v8. Each master session keeps its own events; they go out on
a class read (or a read of the event group) or unsolicited once the master
enabled the class, and are dropped when the fragment that carried them is
confirmed. IIN1.1–1.3 say which classes wait.

**Commands.** CROB (g12 v1) on a binary output and g41 v1–v4 on an analog
output with `writable_by_master`, by SELECT then OPERATE (same objects, the
next sequence number, within `select_s`), DIRECT_OPERATE or
DIRECT_OPERATE_NR. A CROB sets true for LATCH_ON, PULSE_ON and CLOSE, false
otherwise; an analog command sets raw × scale + offset. The value is
published to the tree first, then the echo is sent with SUCCESS. A request
whose objects are not all SUCCESS changes nothing: NOT_SUPPORTED (no such
point, or not `writable_by_master`), NO_SELECT, TIMEOUT, FORMAT_ERROR (a
value the point's variation cannot hold); the objects beside the refused one
are answered NON_PARTICIPATING. A master's command is logged at
info by point, never the value.

**Also answered.** Integrity and class reads; reads of one type, every
index or a range (any variation asked is answered in the point's own);
IMMED_FREEZE and IMMED_FREEZE_NR of g20 (each frozen counter takes its
counter's value of the same index); WRITE of IIN1.7 (clears
DEVICE_RESTART) and of the time (confirmed, not applied to the host
clock); RECORD_CURRENT_TIME; DELAY_MEASURE (0 ms); ENABLE and
DISABLE_UNSOLICITED by class. Responses longer than one fragment (2048
octets) go out in fragments, each but the last confirmed.

**Refused.** COLD_RESTART, WARM_RESTART, FREEZE_CLEAR, FREEZE_AT_TIME and
other functions: NO_FUNC_CODE_SUPPORT. Device attributes (g0), g80 reads
and other objects: OBJECT_UNKNOWN. Broadcast addresses are not answered. A
request that came while the tree was being re-planned: IIN2.4 (busy, ADR
0024), nothing applied.

The connection's action `sessions` (read) lists the masters connected.

Secure Authentication: `sav5` and the params of section 12 on the
connection.

Limits: no analog deadbands (every change is an
event); no event times of the source (the host's time when the tree set
it); no time sync of the host; values are in memory (a restarted link
serves what the tree sets again). Tested with the link's own master
(`tests/outstation.rs`, `tests/tls.rs`) and with an opendnp3 3.1.2 master
(`tests/interop.rs`, TCP and mutual TLS).

## 12. Secure Authentication (SAv5)

IEEE 1815-2012 clause 7, version 5, with symmetric update keys: each
side is given the user's update key; it never goes over the wire. The
code is `src/sav5.rs`; the master side runs in the channel task
(`src/channel.rs`), the outstation side in each master's session
(`src/session.rs`) and in the simulator.

**Master** (the `tcp_client`, `serial_connection` and `tcp_listener`
kinds; params per outstation device, section 3):

1. **Session keys.** Before the first request, and again every
   `sav5_key_change_s`, after `sav5_key_change_count` authentications
   (never between a SELECT and its OPERATE: the change waits for the next
   request) and after any refusal, the master asks the key status of its user
   (AUTH_REQUEST g120v4). From the answer (g120v5 with challenge data)
   it makes two random session keys (control and monitoring direction,
   16 octets with an AES-128 update key, 32 with AES-256) and sends them
   wrapped under the update key (AES key wrap, RFC 3394) with that key
   status (g120v6). The outstation answers g120v5 status OK with the
   MAC of the whole key change under the new monitoring key; the master
   takes the keys only when that MAC is right.
2. **Challenge.** An outstation answers a critical request with a
   challenge (AUTH_RESPONSE g120v1). The master answers AUTH_REQUEST
   g120v2 with the MAC, under the control key, of the challenge fragment
   followed by the request fragment, both exactly as sent, with the
   request's sequence number; the outstation then runs the request and
   answers it as usual. A second challenge of the same request ends it.
3. **Aggressive mode** (`sav5_aggressive`, optional): once a challenge
   was answered with the current keys, a critical request carries g120v3
   (the challenge sequence + 1) first and g120v9 (the MAC of the last
   challenge followed by the request up to the MAC value) last, and
   needs no round trip. A refusal changes the keys and the next request
   is challenged again.
4. **MACs**: the outstation names the algorithm. HMAC-SHA-256 truncated
   to 16 (network) or 8 (serial) octets is taken; HMAC-SHA-1 (10 or 8)
   only with `sav5_allow_sha1`. AES-GMAC is not done.

A refusal (g120v7 with its code, a wrong MAC, a key status other than OK,
an outstation that answers AUTH_REQUEST without SAv5) fails the request
with an error that says why, e.g. `outstation 1024: the outstation
refused authentication: AUTHENTICATION_FAILED`; the device fails and its
points go bad like any other device error, and the next request starts
with new keys. An outstation that challenges a request of a device
without `sav5` gets the error "Secure Authentication is off for it". The
keys live in memory for one channel session; a new session changes them
first. The update key is a secret: sealed by the framework, never shown
in `~meta.cfg`, never logged.

**Outstation side** (`tcp_server`, params on the connection: `sav5`,
`sav5_user`, `update_key`, `sav5_mac` (`hmac_sha256_16` default,
`hmac_sha256_8`, `hmac_sha1_10`, `hmac_sha1_8`), `sav5_key_change_s`,
`sav5_key_change_count`, `sav5_aggressive`): every critical request
(every function but READ, CONFIRM and DELAY_MEASURE: operate, write,
freezes, restarts, (dis)able unsolicited, record current time) is
challenged and runs only after a good reply, or arrives as a good
aggressive mode request when `sav5_aggressive` is on. A reply with
another sequence or MAC, a reply to a challenge a newer request replaced,
a replayed aggressive request (its sequence already used) or a key change
under another update key is refused with g120v7 AUTHENTICATION_FAILED and
nothing runs; a reply with no challenge waiting (a replay) is dropped.
Session keys expire after twice the key change interval or count. The
challenge waits `timeout_ms` for its reply. AUTH_RESPONSE carries no IIN
bits of the outstation (IIN is 0 there).

**Diagnostics** (connection and device): `auth_challenges` (answered by
the master, sent by the outstation), `auth_key_changes`,
`auth_aggressive`, `auth_failures`.

**Not done**: asymmetric and authority-based update key changes
(g120v8, g120v10–v15: no user status change, no remote update key
distribution), several users per association, AES-GMAC, the master
challenging the outstation's critical responses, AUTH_REQUEST_NO_ACK,
security statistics as objects (g121/g122). One edge: a session key
change between a SELECT and its OPERATE moves the sequence numbers, and
an outstation that wants the OPERATE at the next sequence refuses it;
select again.

**Tested**: RFC 3394 and HMAC (RFC 4231, RFC 2202) vectors; unit tests of
both sides (key change, challenge, aggressive mode, replayed and stale
replies, another update key, SHA-1 only when allowed); end to end
(`tests/sav5.rs`): the master against the simulator (challenges, key
change, aggressive mode, another key refused with the device failed and
nothing operated, a master without SAv5 refused) and the link's master
against the link's own `tcp_server` both ways. There is no public set of
SAv5 message vectors and no interop run: opendnp3 removed SAv5 in 3.x
and its 2.x `secauth` (which the wire layouts here follow) was not built.
Not yet run against a real outstation.
