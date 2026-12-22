# DLMS/COSEM link

The `dlms` link reads and writes electricity, gas, water and heat meters
that speak DLMS/COSEM (IEC 62056): over TCP with the IEC 62056-47 wrapper
or HDLC, over a serial line or an optical probe with HDLC (IEC 62056-46,
mode E of IEC 62056-21), and from meters that dial in to a TCP listener of
the link (a GPRS/LTE modem calling home). It runs on the driver framework
(ADR 0004, ADR 0059), so connections, devices and points have the same
actions, states and quality as every framework link
([`docs/links.md`](links.md)).

Code: `links/dlms` (`wyrm-link-dlms`). The codec is in the crate: A-XDR
data (`src/axdr.rs`), OBIS codes and units (`src/obis.rs`), HDLC frames
(`src/hdlc.rs`), the wrapper (`src/wrapper.rs`), the association
(`src/acse.rs`), the xDLMS services Get, Set and Action (`src/xdlms.rs`),
security suite 0 of HLS GMAC (`src/cipher.rs`, AES-GCM-128 of RustCrypto
`aes-gcm`) and one session of associations over one stream
(`src/session.rs`).

## 1. Run it

| Mode | How |
|---|---|
| Built in | *Install Link ▸ from Driver*, driver `dlms`; or `wyrmd link dlms` as a process link. |
| Package | `dlms` (`wyr link pack --manifest-path links/dlms/Cargo.toml`), binary `wyrm-link-dlms` (feature `process`). |
| Simulator | `cargo run -p wyrm-link-dlms --features bin --bin wyrm-dlms-sim` (section 9). |

## 2. Tree

```
<connection>            a TCP connection, a serial line, or a TCP listener meters dial in to
  <meter>               one logical device of one meter (its addresses and credentials)
    [<folder>/…]        up to 4 folders deep (`book` holds what create_from_book made)
      <point>           one attribute of one COSEM object
```

A point's id is free; the points made from the register book are named by
their OBIS code with dots (`1.0.1.8.0.255`), and `.a<n>` is added for an
attribute other than the value (`1.0.1.8.0.255.a5`).

The usual way to set a meter up is the register book (ADR 0059 part 2):
add the connection and the meter, run **Read register book** to see what
the meter has, then **Create from book** to make points of the rows you
pick. Points can also be added by hand with their OBIS code, class and
attribute.

## 3. Parameters

### TCP connection (`add_tcp_connection`)

| Param | Default | |
|---|---|---|
| `host`, `port` | —, 4059 | The meter, a data concentrator or a terminal server. |
| `framing` | `wrapper` | `wrapper` (IEC 62056-47) or `hdlc` (HDLC over TCP, as most terminal servers carry it). |
| `timeout_ms` | 5000 | One request and its answer (and the connect). |

### Serial connection (`add_serial_connection`)

| Param | Default | |
|---|---|---|
| `serial_port` | — | `/dev/ttyUSB0`, `COM3`; *Rescan for serial ports* lists them. Named `serial_port` (not `port`) because the list of choices is per parameter name and a TCP connection has a `port`. |
| `baud`, `data_bits`, `parity`, `stop_bits` | 9600, 8, none, 1 | The line. |
| `optical` | false | An optical probe: the IEC 62056-21 opening (`/?!`, identification, ACK for mode E) at 300 baud, then HDLC at the rate the meter offers, at most `baud`. |
| `timeout_ms` | 5000 | |

A serial line always carries HDLC. Several meters on one line (RS-485) are
several meter nodes with their own `physical_address`.

### TCP listener (`add_tcp_listener`)

Meters dial in to it; each one that associates and tells its identity
becomes a meter node `meter_<identity>` (lower case, other characters
`_`), with `identity`, `server_address`, `client_address` and `auth` set
from the listener. The node keeps no password of its own: an empty password
of a meter of a listener is the listener's.

| Param | Default | |
|---|---|---|
| `listen_host`, `listen_port` | 127.0.0.1, 4059 | Where it listens. Off loopback the connection's `status` shows a warning (the wrapper and LLS travel in clear: put it behind a VPN or a firewall). |
| `framing` | `wrapper` | |
| `identify_by` | `logical_device_name` | What names a meter: its logical device name (`0.0.42.0.0.255`), its serial number (`0.0.96.1.0.255`), its IP address (`peer_ip`), or `system_title`: the system title (16 hex digits) of the first ciphered data notification it sends, for a meter that only pushes and takes no association (§4.1). |
| `server_address`, `client_address`, `auth`, `password` | 1, 16, none, "" | The association the identity is read with, and the one of the meters it adds. `none` or `low` only: a listener refuses `hls_gmac`. Give a meter of a listener `hls_gmac` and its own keys (§3.1): the identity is read with the listener's association, the polls with the meter's. |
| `allowed_peers` | "" | IP addresses or CIDR blocks, comma-separated; another peer is closed at once. Empty: any. |
| `auto_add` | true | Add a meter that dials in; when false only meters already in the tree (by `identity`) are served. |
| `max_devices` | 1000 | Meters it adds at most, and sessions it keeps at most. |
| `identify_s` | 30 | A session not associated and identified by then is closed; at most 64 sessions wait to be identified. |
| `timeout_ms` | 5000 | |

The action **Sessions** (`sessions`, read) answers the table of the meters
connected now: `identity`, `device`, `peer`, `since` (µs), `frames_in`,
`frames_out`, `connected`. A meter that dials in again replaces its old
session. A request to a meter that is not connected fails with
`disconnected`; the meter node shows it as failed until the meter calls
again.

The sessions kept are bounded. There is one per identity and at most
`max_devices`: beyond, the least used one is closed (one that no meter
node asked for first). A session whose stream broke is closed when the
next meter comes or the next request is counted, and so is one that no
meter node asked for within `identify_s` of its coming (with `auto_add`
off and no node of that `identity`, a full listener, a stopped node). A
meter node asks for its identity at its first poll or ping, so a meter
that dials in again under the identity of a node is kept at once; a node
without points and with `ping_s` 0 never asks.

### Meter (`add_device`)

| Param | Default | |
|---|---|---|
| `server_address` | 1 | The logical device: the wrapper's server wPort, the HDLC upper address. 1 is the management logical device. |
| `physical_address` | 0 | The HDLC lower address (often from the serial number); 0: none (one-byte server address). |
| `client_address` | 16 | 16 is the public client (no password); meters give other clients (1, 2, 3 …) other rights. |
| `auth`, `password` | none, "" | `low` is LLS: the password goes in clear in the AARQ. `hls_gmac` is HLS mechanism 5 with a ciphered association (§3.1). The password is a secret: sealed with the tree, never shown or logged. |
| `block_key`, `auth_key` | "", "" | `hls_gmac`: the global unicast encryption key (EK) and the authentication key (AK), 32 hex digits each (spaces allowed). Secrets like the password. |
| `system_title` | `5759524D00000001` | `hls_gmac`: the client's system title, 16 hex digits. |
| `security` | `authenticated_encrypted` | `hls_gmac`: what every APDU protects: `authenticated_encrypted`, `authenticated` or `encrypted` (the meter's security policy for this client). |
| `invocation_counter` | `0.0.43.1.0.255` | `hls_gmac`: the meter's counter of this client (class 1), read through the public client before each association. Empty: the link keeps the counter itself, from the clock (§3.1; for a meter whose counter the public client cannot read). |
| `identity` | "" | On a TCP listener: the identity the meter dials in with. |
| `max_pdu` | 1024 | The longest APDU the link takes; a longer answer comes in blocks. |
| `max_list` | 10 | Attributes of one `Get-Request-With-List`. |
| `keep_open` | true | Keep the association between polls; false releases it after each poll and action (RLRQ over the wrapper, DISC over HDLC; a ciphered association with a protected RLRQ first, §3.1). |
| `ping_s` | 60 | A read of the clock; 0: none (a meter that only pushes). |
| `push_timeout_s` | 0 | Points of pushes (§4.1) go `bad` when no data notification came for this long; 0: never. |

### 3.1 HLS GMAC (`auth = hls_gmac`)

High level security with GMAC, security suite 0 (Green Book 9.2.7): AES-GCM
with 128-bit keys and 12-octet tags, the global unicast key, no dedicated
key. The association goes like this:

1. The invocation counter: the link reads `invocation_counter`
   (attribute 2) through the public client (16) of the same logical
   device and goes on from that value plus one. A meter takes a ciphered
   APDU only with a counter above the last it took. The public client's
   association is one of the connection like any other: when a meter of
   the same connection holds it open (a meter with `client_address` 16 on
   that logical device), the read uses it and leaves it open; else the
   link opens it for the read and releases it after. A shared one the
   meter no longer holds (it answers with an exception) is opened again
   once.
2. AARQ: the context LN with ciphering, the client's `system_title`, the
   mechanism 2.16.756.5.8.2.5, a random challenge of 16 octets (CtoS) and
   the InitiateRequest as a `glo-initiateRequest`.
3. AARE: the meter's system title, its challenge (StoC) and the
   InitiateResponse as a `glo-initiateResponse`, opened with the meter's
   title.
4. Pass 3 and 4: the link calls `reply_to_HLS_authentication` (method 1 of
   `0.0.40.0.0.255`) with `0x10 ‖ IC ‖ GMAC(StoC)`; the meter answers with
   its own `GMAC(CtoS)`, which the link checks. A meter that cannot answer
   it does not hold the keys: the association is not established and the
   link releases it (below).

From then on every request is a glo APDU (`glo-get/set/action-request`)
with the next counter, and every answer is checked before it is read: its
tag, the agreed `security`, and a counter of the meter above its last (a
late or replayed answer is refused). A plain exception response is taken
as it is; any other plain answer is an error. The keys never leave the
sealed tree and the link logs neither them nor the plain text of a
ciphered APDU.

**Release.** The release of a ciphered association is protected: the
RLRQ carries, as its user information, the InitiateRequest of the AARQ
again as a `glo-initiateRequest`, sealed with the client's keys, its
system title and the next counter (the Green Book's "RLRQ APDU carrying a
ciphered xDLMS InitiateRequest APDU"; a meter that requires it discards a
plain RLRQ, so that nobody without the keys can end the association). The
link checks the RLRE: it must be an RLRE, and its user information, when
it has one, must be the meter's `glo-initiateResponse` with the agreed
`security` and a counter above the meter's last. An RLRE without user
information is taken. Over the wrapper the release is this exchange; over
HDLC the link sends it and then closes the link with DISC, whatever the
RLRE said. A release that fails (no RLRE within `timeout_ms`, an RLRE
that is not the meter's) leaves the association forgotten on the link's
side; the next request opens a new one. Associations without ciphering
are released as before: the five octets `62 03 80 01 00` over the
wrapper, DISC alone over HDLC.

**A failed authentication.** An HLS association is established only when
pass 4 has passed; between its AARE and pass 3 the meter holds it as
pending (`association_status` of the association object) and takes
nothing but `reply_to_HLS_authentication`. The rule of the link: when an
association fails after the meter accepted its AARQ — pass 3 refused, the
meter's answer of pass 4 wrong, a reflected title or challenge, an AARE
whose InitiateResponse the link cannot open, an exception to pass 3 — the
link ends what the meter holds before it reports the failure: the
protected RLRQ over the wrapper, the protected RLRQ (while the HDLC link
is up) and DISC over HDLC, one try, bounded by `timeout_ms`. It closes
the association, not the connection: other meters share the stream. The
RLRE is checked only when the meter's system title is known, and its
failure is logged, not reported (the first failure is the meter's error).
Nothing is sent when the meter refused the AARQ (it holds nothing), when
it did not answer, or when the stream is gone. The next attempt is a new
AARQ with a new challenge and a counter above every one used.

**An association in doubt.** When a request of an open association gets
no answer within `timeout_ms`, or an answer that does not fit (a ciphered
answer that fails its checks, an answer of another kind, a block out of
order), the link no longer knows what the meter holds: the meter may
still hold the association, and an AARQ for it would find it open. The
DLMS model ends such an association by a release or by disconnecting the
layer below it. The rule of the link, for every association (without
ciphering, LLS, HLS, and the public client's that reads the counter,
shared or not):

- Over the wrapper the link sends one release before it forgets the
  association and reports the failure: the five octets for an
  association without ciphering, the protected RLRQ for a ciphered one.
  One try, bounded by `timeout_ms`; its failure is logged, not reported
  (the request's failure is the meter's error). So a request that goes
  unanswered takes up to twice `timeout_ms`.
- Over HDLC nothing is sent: the SNRM of the next request resets the
  link, and that ends the association on the meter.
- The connection stays open either way: other meters share it. A meter
  that answers neither the request nor the release is left; it may hold
  the association until its own inactivity timeout or until the next
  AARQ.
- Nothing is sent for an AARQ that got no answer: no association was
  open, and a meter that is away is asked once a poll, not twice.

An answer that comes late (after its request timed out) is told by what
it is, because the wrapper carries only the addresses: only an RLRE
answers a release, only an AARE an AARQ, and a request takes only the
answer with its invoke id. Anything else is skipped and counted (`late`
of the session). A meter that answers an AARQ with something else and no
AARE within `timeout_ms` fails with `AARE: …` as before, after that time.

The counter is the IV of AES-GCM together with the system title, so the
link goes on above every counter it has used with a key. It keeps them in
`dlms.counters` in its private directory (a hash of the key and the title
with a counter, no key), written ahead: a restart passes over at most 4096.
When the file cannot be read or written (a full disk, a missing directory),
the link logs a warning, reads on, and tries the write again. Until it
succeeds the counters are in memory only, and a restart starts from the
meter's value or the clock, which can be below what was used. Free the disk
or put the directory right before you restart the link; when it restarted
before that, or the file was lost, give the meter new keys.
Each counter is given once, also when several meters share keys; still,
give each meter its own. A counter that is read starts at the meter's
value plus one, and not below what the link has used. The value must be
at most 67 108 864 (2^26, two years of one a second) above the last
counter an association was opened with, or at most 3 221 225 472 (three
quarters of the range) while none was. One above that is refused with
`the meter names invocation counter …`, and nothing is stored: the next
association reads it again. When the meter's value is right (another client
used its keys for years), or the range has ended, give the meter new keys;
they start their own count. The bound moves with each association that
opens, so steps within it can still use up the range early. A step of more
than 1 048 576 (12 days of one a second) is a warning in the log, `a meter
names invocation counter …`: find out which client uses the meter's keys,
and give the meter new ones when none should. A counter
the link keeps (`invocation_counter` empty) follows the clock: 8 for each
second since 2026-01-01 UTC, and never below a counter the process has
used, so a new connection or a restart goes on above the last one, also at
a higher rate or with a clock that was set back. It needs a clock that is
set (before 2026 the association is refused) and runs out in 2043 (new keys, or a counter that is read). Give two clients
with the same keys different system titles.

The link also refuses an AARE that carries its own system title or its own
challenge (its answer would prove nothing), and an InitiateResponse of
another protection than `security`.

Point a meter with `client_address` at the client the keys belong to
(usually 1, the management client); 16 is the public client and needs
none.

### Point (`add_point`)

| Param | Default | |
|---|---|---|
| `obis` | — | `1.0.1.8.0.255` or `1-0:1.8.0*255`; five groups take 255 as the sixth. |
| `class_id` | 3 | 1 data, 3 register, 4 extended register, 5 demand register, 8 clock, 70 disconnect control, … |
| `attribute` | 2 | The value of classes 1, 3, 4, 8 and 70 (the current average of class 5). |
| `element` | "" | A path into a structure or an array (`0`, `1.2`); empty: the whole value. |
| `scaler` | `auto` | `auto` reads the register's `scaler_unit` (attribute 3 of classes 3 and 4, attribute 4 of class 5) once per plan and applies `10^scaler`; `none` takes the number as sent. |
| `unit` | "" | The unit shown; create_from_book fills it from the book. |
| `poll_s` | 60 | With `source` push: how often the point takes the last notification (no request to the meter). |
| `writable` | false | |
| `source` | `poll` | `poll`: read from the meter at each poll; `push`: taken from the meter's data notifications (§4.1). |
| `push_index` | 0 | `source` push: the element of the notification, its place in the push object list from 0. |
| `push_setup` | "" | `source` push: only notifications of this push setup (`0.0.25.9.0.255`); empty: the latest of any. |

## 4. Values

| A-XDR | Value |
|---|---|
| integers, enum | `uint`/`int`; with a scaler other than 0 a float (`2301` × 10⁻¹ = `230.1`) |
| float32, float64 | float |
| boolean | bool |
| visible-string, utf8-string | text |
| octet-string | an ISO 8601 date-time when it is one (12 octets), else lower-case hex |
| date-time, date, time | ISO 8601 text: `Z` when the meter gives its deviation, else the meter's wall time without a zone |
| bit-string | text of `0`/`1` |
| array, structure | array |

DLMS writes the deviation as UTC = local time + deviation (minutes):
a meter on UTC+1 sends -60.

The points of one meter are read in lists of `max_list` (when the meter
offers `multiple-references` in the association). A meter that answers a
list with an exception is asked one attribute at a time from then on (in
that association). The scalers are read once per plan in the same way.

### 4.1 Pushes (data notifications)

A meter with a push setup (class 40) sends the values of its push object
list unasked: a `DataNotification`, plain or ciphered as a
`general-glo-ciphering` APDU (security suite 0). The link takes one on
every stream it holds, between and during requests, to any client
address: a TCP connection or a serial line (wrapper frames from the
meter's logical device; HDLC UI frames), and a meter that dialled in to a
TCP listener, including one that only opens a session to push and hangs
up. Each stream keeps at most 64 notifications until a poll takes them.

A point with `source` push takes element `push_index` of the last
notification (of its `push_setup`, else the latest of any) at each of its
polls; the meter is not asked, so `poll_s` only says how soon a new push
shows. The body of a notification is usually a structure of the push
object list's values in order, its element 0 the push setup's own logical
name; a body of one value is its element 0. `element`, `scaler` and `unit`
work as for polled points; `scaler` auto reads the register's
`scaler_unit` once through an association, so give `scaler` none to a
meter that takes no association. Until the first notification the point is
`bad` (`no data notification yet`); with `push_timeout_s` it goes `bad`
again when none came for that long. The meter's time of the values
(`date-time`) is shown by **Recent pushes**, not used as the values'
time.

A ciphered notification is opened with the meter's `block_key` and
`auth_key` (both given, whatever `auth`); its counter must grow. A meter
with `auth` hls_gmac must cipher its notifications with at least its
`security`. Any other meter that has both keys, or that is known by its
system title (`identify_by` `system_title`), must send them at least
authenticated; in the second case with that title. Other ones, and plain
ones, are refused. A refused notification is counted and
its reason is the point's error and **Recent pushes**' `last_error`.

On a connection, a notification belongs to the meter whose
`server_address` (wrapper source port) or HDLC address (`server_address`,
`physical_address`) sent it; on a listener, to the meter of its
`identity`. A meter that only pushes: a TCP listener with `identify_by`
`system_title`, ciphered pushes, `ping_s` 0 (set by the listener on the
meters it adds), the keys and points given by hand (**Read push setup**
needs an association). While such a meter is connected, a later session
with its system title takes its place only once the meter's keys opened a
notification of it with a counter that grew; any other is closed. A meter
without keys keeps the later session.

## 5. Writes

A write sends a Set of the point's attribute with the A-XDR type of the
last value a poll read of it (a point is written after it was polled
once), the point's scaler undone (`230.5` V with scaler -1 is `2305`).
Only writable points keep a type, and only the type: an array with its
first element, strings empty, at most 256 nodes (a larger value is not
written as a point: use **Write object**), at most 4096 attributes per
session. The value
comes back by the next poll (no optimistic update). A point of an
`element` is read-only; write the whole attribute with **Write object**.

## 6. Errors and quality

| What | Node |
|---|---|
| A refusal of one attribute (`object-undefined`, `read-write-denied`, …) | that point `bad`, the meter stays connected |
| No answer within `timeout_ms` | the meter's values `uncertain/stale`, then `bad/comm_fail`; the meter fails; over the wrapper the link releases the association first (§3.1, an association in doubt) |
| The association refused (a wrong password or wrong HLS keys: `authentication-failure`) | the meter fails with the AARE's diagnostic in `error` |
| HLS pass 3 refused, or the meter's answer to the challenge does not match | the meter fails (`HLS: …`); the link releases the pending association (§3.1) and the next attempt associates anew |
| A ciphered answer whose tag does not match, of another protection or with an old counter | the meter fails; over the wrapper the link releases the association (§3.1); the next request associates again |
| The stream closed, an I/O error | the connection fails, its meters `stopped_by_parent`; the framework reconnects with back-off |
| An answer that does not parse | the meter fails; HDLC frames with a bad check sequence are skipped and counted |

Diagnostics (ruling 12) are on: `requests`, `errors`, `timeouts`,
`exceptions`, `last_rtt_ms`, `avg_rtt_ms` on connections and meters.

Action errors: a refusal of the meter (of a Get or a Set) is `not_found`
(object undefined or unavailable), `invalid_parameter` (type unmatched),
`busy` (temporary failure) or `not_supported` (any other); an exception,
a service error or a refused method is `not_supported`; an association
refused for its credentials (`authentication-failure`,
`authentication-required`, a mechanism the meter does not take, HLS pass 3
or 4) `permission_denied`, refused for another reason `not_supported`; no
answer `timeout`; a lost stream, a meter of a listener that is not
connected or a DM to the SNRM `disconnected`.

## 7. Actions

### Meter

| Action | Level | Arguments | Answer |
|---|---|---|---|
| `read_register_book` | read | `refresh` (false), `with_values` (200) | the book table |
| `create_from_book` | config | `select` (`*`), `folder` (`book`), `merge` (true), `overwrite` (false), `poll_s` (60), `refresh` (false) | the import report |
| `read_object` | read | `obis`, `class_id`, `attribute`, `element`? | `{value, type, data}` |
| `write_object` | config | `obis`, `class_id`, `attribute`, `value` | `{type}` |
| `invoke_method` | config | `obis`, `class_id`, `method`, `args`?, `args_type`? | `{result, data?}` |
| `read_clock` | read | — | `{time, deviation, status}` |
| `set_clock` | write | — | the time sent |
| `read_profile` | read | `obis`, `from`?, `to`?, `max_rows` (1000) | `{columns, rows, truncated}` |
| `recent_pushes` | read | — | `{columns, rows, received, refused, last_error}` |
| `read_push_setup` | read | `setup` (`0.0.25.9.0.255`) | `{columns, rows}` |
| `create_from_push` | config | `setup` (`0.0.25.9.0.255`), `folder` (`push`), `merge` (true), `overwrite` (false), `poll_s` (10) | the import report |

`read_register_book`, `create_from_book` and `read_profile` may take up to
120 s.

**Read register book** reads the object list of the association
(`0.0.40.0.0.255`, class 15, attribute 2; long lists come in blocks), then
the value and the scaler and unit of the first `with_values` objects of
classes 1, 3, 4, 5 and 8, in lists. It answers a table value (rows ≤
10 000) of `id`, `address` (`3/1.0.1.8.0.255/2`), `name` (the OBIS name
when the link knows it, else the class), `class_id`, `version`, `type`,
`unit`, `access` (`r`, `w`, `rw`, `-` of attribute 2 for this client),
`value` (scaled) and `point` (a point can be made of it: classes 1, 3, 4,
5, 8 and 70). The book is kept per meter until the link restarts; without
`refresh` the kept book is answered and the meter is not asked.

**Create from book** picks rows of the book (reading it first when there is
none or with `refresh`): `*` for every row with `point`, or row ids
separated by commas, each may end in `*` (`1.0.1.8.*`). It makes one point
per row in `folder` (id = row id, class, attribute 2, the book's unit,
`scaler` auto, not writable). With `merge` (the default) only the ids the
meter does not have are added; the others keep their settings and
history, and the answer lists them in `skipped`. `overwrite` replaces a
folder of that name with everything in it. A selection that picks nothing
is `invalid_parameter`. The new points are polled at once.

**Write object** reads the attribute first and writes the value with that
type. **Invoke method** sends `args` with the A-XDR type `args_type`
(`integer` when not given; `null` or none: no argument), e.g. method 1
(remote disconnect) or 2 (remote reconnect) of the disconnect control
`0.0.96.3.10.255`, class 70, with `args` 0.

**Set clock** writes the host's time with the meter's deviation (from the
clock's time, else its `time_zone`, attribute 3), so the meter's wall time
stays local.

**Read profile** reads a profile generic (class 7): its capture objects
(attribute 3) name the columns (the OBIS code, `.a<n>` for another
attribute), its buffer (attribute 2) gives the rows. With `from` and/or
`to` (ISO 8601; with `Z` UTC, without it the meter's wall time) the buffer
is read with a range selection on the clock column (selective access 1).
At most `max_rows` rows; `truncated` tells whether the meter sent more.

**Recent pushes** reads what the meter pushed since the last poll and
answers the last notification of each push setup, one row per element:
`setup`, `received` (µs), `time` (the meter's, ISO 8601), `index`, `type`,
`value`; with the counts `received`, `refused` and the `last_error`.

**Read push setup** reads the push object list (class 40, attribute 2) of
`setup`: rows `index`, `class_id`, `obis`, `attribute`, `data_index`,
`name`. **Create from push** makes one point per entry in `folder`, live
like **Create from book**: `source` push, `push_index` its place,
`push_setup` the setup, the unit of a register read from its
`scaler_unit`; ids are the OBIS code (`.a<n>` for another attribute,
`.e<n>` for one element of it). The setup's own logical name makes no
point.

### TCP listener

`sessions` (read): section 3.

## 8. Wire details

- Association: logical name referencing, conformance proposed `00 7E 1F`
  (get, set, action, selective access, multiple references, block
  transfer with get, set and action), the link's `max_pdu`; the meter's answer decides
  what is used.
- HDLC: SNRM with information fields of 2030 octets and windows of 1; the
  sizes the meter answers in its UA are used, APDUs longer than them are
  segmented both ways and each segment acknowledged (RR). DM to an SNRM
  is a refused connection; DM, DISC or FRMR later drops the link and its
  association.
- Every request has its invoke id; an answer with another id is late and
  skipped (counted in the session, not an error).
- Blocks of one answer at most 10 000, an answer at most 16 MiB.
- A Set or Action request longer than the meter's PDU (its `max_pdu` of
  the AARE) goes in blocks when the meter agreed to block transfer with
  set or action: `Set-Request-With-First-Datablock` / `-With-Datablock`
  (each block acknowledged by `Set-Response-Datablock`, the last answered
  by `Set-Response-Last-Datablock`), `Action-Request-With-First-Pblock` /
  `-With-Pblock` (acknowledged by `Action-Response-Next-Pblock`, the last
  answered as a normal action). The blocks carry the A-XDR value or
  argument, cut so each ciphered request still fits; all blocks of a
  request share its invoke id. A wrong block number or answer ends the
  association. A meter that did not agree to blocks is not sent a request
  longer than its PDU: the write or call fails with "longer than the meter
  takes". The request frames match those of Gurux DLMS.
- HLS GMAC: security control `0x30`, `0x10` or `0x20` of suite 0 (no
  broadcast or dedicated key, no compression); IV = sender's system title
  ‖ counter; the tag over `SC ‖ AK` and the cipher text (or `SC ‖ AK ‖
  plain` when only authenticated). Checked against the worked example of
  the Green Book (`cipher::tests::green_book_vectors`). The client's
  counter is used once: the f(StoC) of pass 3, each APDU and the
  InitiateRequest of a release take their own. `f(StoC)` and `f(CtoS)`
  are checked against the Green Book's "HLS example using
  authentication-mechanism 5 with GMAC" (`green_book_hls_vectors`: CtoS
  `K56iVagY`, StoC `P6wRJ21F`, tags `1A52FE7DD3E72748973C1E28` and
  `FE1466AFB3DBCD4F9389E2B7`).
- Release of a ciphered association: `62 len 80 01 00 BE len 04 len
  <glo-initiateRequest>`, answered by `63 len 80 01 00 BE len 04 len
  <glo-initiateResponse>` (reason normal, the user information an octet
  string as in the AARQ). Checked against the RLRQ and RLRE of the Green
  Book's examples with a ciphered application context
  (`acse::tests::protected_release_vectors`) and built as Gurux DLMS
  builds it (`useProtectedRelease`, its default).

## 9. Simulator

`wyrm-dlms-sim` (feature `bin`) is a meter with a clock (UTC+1), its
logical device name `WYR0012345678`, serial `12345678`, a writable tariff
(`0.0.96.14.0.255`), voltage, current, frequency and energy registers with
scalers and units, an extended register, a demand register, a disconnect
control and a load profile of 96 quarter hours from 2026-12-01T00:00Z. The
voltage moves between 225.0 and 235.0 V and the energy grows once per
second.

```
wyrm-dlms-sim --listen 127.0.0.1:4059            # wrapper
wyrm-dlms-sim --listen 127.0.0.1:4060 --hdlc     # HDLC over TCP
wyrm-dlms-sim --dial 127.0.0.1:4061              # dials a TCP listener of the link
wyrm-dlms-sim --password 12345678                # LLS
DLMS_SIM_EK=<32 hex> DLMS_SIM_AK=<32 hex> wyrm-dlms-sim --hls   # HLS GMAC
DLMS_SIM_EK=… DLMS_SIM_AK=… wyrm-dlms-sim --hls --strict-release # takes only a protected release
wyrm-dlms-sim --push-every 10                    # a data notification every 10 s
DLMS_SIM_EK=… DLMS_SIM_AK=… wyrm-dlms-sim --hls --dial 127.0.0.1:4061 \
  --push-every 10 --push-only                    # a meter that only pushes
```

Its push setup `0.0.25.9.0.255` lists its own logical name, the logical
device name, the energy `1.0.1.8.0.255`, the voltage `1.0.32.7.0.255` and
the clock; notifications go to client 102 (wrapper port, HDLC address),
ciphered (`authenticated_encrypted`, system title `5759520012345678`)
with `--hls`.

A writable octet string `0.0.128.0.0.255` (class 1) whose method 1
stores its argument takes long Set and Action requests in blocks (up to
64 KiB); a request longer than its PDU sent whole is refused
(`pdu-too-long`), and `Meter::blocks = false` makes it a meter without
block transfer for set and action.

It sends answers longer than its PDU (512) in blocks and HDLC information
fields of 128 octets, so blocks and segmentation are exercised. In tests
(`wyrm_link_dlms::sim`, feature `sim`) its `Meter` also refuses lists,
stops answering, or stops altogether. With `Meter::with_hls` (the binary's
`--hls`) it takes HLS GMAC associations as the management client (system
title `5759520012345678`), counts the client's invocation counter in
`0.0.43.1.0.255` (the public client may read only that), refuses an old
counter, and can answer the client's challenge wrongly
(`forge_hls_answer`) or break one rule of a ciphered answer (`hls_fault`).

It keeps one association for each client and server address of a
connection (wrapper ports, HDLC addresses), as a meter does, so the
public client and a management client are open side by side. A ciphered
association, open or pending, is released by a protected RLRQ (the
InitiateRequest checked as the AARQ's: keys, title, protection, a counter
above the last) and answers with its ciphered InitiateResponse; one that
does not pass is discarded and the association stays. With
`Meter::strict_release` (`--strict-release`) a plain RLRQ of a ciphered
association is discarded too; without it the plain RLRQ releases it. It
counts `releases`, `protected_releases`, `releases_refused`,
`reassociations` (an AARQ for an association that was open or pending: a
client that did not release it) and `disconnects` (HDLC DISC). Two
faults for the tests of an association in doubt: `Meter::lose_answers`
(the answers to the next requests are lost) and `Meter::hold_answers`
(they come late, just before the answer to the next APDU of the
association; wrapper only). The tests in `links/dlms/tests/sim.rs` run
the link against it.

## 10. Known limits

- HLS: mechanism 5 (GMAC) with security suite 0 and the global unicast
  key only. Not here: a dedicated key, the broadcast key, suites 1 and 2
  (ECDSA, ECDH), mechanisms 2–4 and 6/7, key transfer (`key_transfer` of
  the security setup), general-glo and general-ded ciphering.
- The release of a ciphered association is always protected (no param
  for a plain one): a meter that takes only the plain RLRQ of a ciphered
  association leaves the release unanswered for `timeout_ms`; the link
  then goes on as after any failed release. A plain RLRE to a protected
  RLRQ is taken (its user information is optional), so the RLRE proves
  the meter only when it carries the InitiateResponse.
- HLS checked against the Green Book examples (ciphering, `f(StoC)` and
  `f(CtoS)`, the protected RLRQ and RLRE) and the simulator; not yet
  against a running implementation (Gurux) or a real meter. The release
  after a failed authentication and the shared public client are checked
  against the simulator only: what a real meter does with a pending
  association (how long it holds it, whether it answers the RLRQ) is not
  known from a device.
- The release of an association in doubt (§3.1) is checked against the
  simulator only. Not known from a device: whether a meter answers an
  RLRQ while it still works on the request that timed out, and what it
  does with an AARQ for an association it holds. A ciphered answer that
  comes later than the release (after the next association is open)
  fails the request it arrives in (its counter is old), and that
  association is released in turn. The count of these releases
  (`Stats::doubt_releases`) is in the session only, not in the tree.
- Short name referencing is not supported (logical names only).
- Pushes: over TCP and serial only (not UDP), security suite 0 with the
  global unicast key, `general-glo-ciphering` (not general-ciphering or a
  dedicated key); the notification's time is not the values' time; a
  meter is not told to push (its push setup is configured with **Write
  object** or by its maker). The highest counter of a meter's
  notifications is kept in memory only: after the connection opens again
  or the link restarts, the first ciphered notification that comes is
  taken whatever its counter. Checked against notifications of Gurux DLMS
  (plain and ciphered) and the simulator, not yet a real meter.
- Set and Action with blocks: checked against request frames of Gurux
  DLMS and the simulator, not yet a real meter. A meter that answers a
  block with an error before the last one ends that request only.
- The meter's unit is shown for points made from the book (their `unit`
  param); a point added by hand shows the `unit` it is given.
- Tested against the simulator only, not yet against a real meter.
