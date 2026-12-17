# LoRaWAN link

The `lorawan` link brings LoRaWAN sensors and actuators into the tree
through the **network server** a site runs: ChirpStack v4, The Things
Stack v3 (The Things Network, The Things Industries Cloud or Enterprise,
self-hosted), the Helium Console, Actility ThingPark or Loriot. It is a
client of the server's MQTT integration (Loriot: its application
WebSocket): uplinks become point values, writes become downlinks. Joins, keys, ADR,
deduplication and payload codecs stay with the server. It runs on the
driver framework (ADR 0004), so connections, devices and points have the
same actions, states and quality as every framework link
([`docs/links.md`](links.md)). Design: ADR 0068.

Code: `links/lorawan` (`wyrm-link-lorawan`): the servers' messages in
`src/decode.rs`, the MQTT and WebSocket sessions in `src/net.rs`, fields
and byte layouts in `src/field.rs`.

## 1. Run it

| Mode | How |
|---|---|
| Built in | *Install Link ▸ from Driver*, driver `lorawan`; or `wyrmd link lorawan` as a process link. |
| Package | `lorawan` (`wyr link pack --manifest-path links/lorawan/Cargo.toml`), binary `wyrm-link-lorawan`. |

What the server needs:

- **ChirpStack v4**: the MQTT integration is on by default (`[integration.mqtt]`
  in `chirpstack.toml`, JSON; set `marshaler` to `protobuf` when it sends
  protobuf). Give the link the MQTT broker ChirpStack
  publishes to (often Mosquitto on the same host) and a user that may read
  `application/<id>/device/+/event/+` and write
  `application/<id>/device/+/command/down`. ChirpStack can also make a
  client certificate per application (*Application ▸ Integrations ▸ MQTT ▸
  Get certificate*): put it in `cert_pem`/`key_pem`.
- **The Things Stack**: *Applications ▸ `<app>` ▸ Integrations ▸ MQTT* shows
  the server address and the username (`<app>@ttn` on The Things Network);
  generate an API key there and give it as the password.
- **Helium**: a console on ChirpStack (the Helium Foundation's and most
  consoles since 2023) is a ChirpStack connection. The original Helium
  Console's MQTT integration is `helium_connection`: give it the broker the
  integration publishes to; its topics are the Console's defaults
  (`helium/<device id>/rx`, `…/tx`), change them if the integration's were.
- **ThingPark** (Actility, ThingPark Enterprise or Community): an IoT Flow
  connection with an MQTT connector whose uplink and downlink topics are
  `mqtt/things/{DevEUI}/uplink` and `mqtt/things/{DevEUI}/downlink` (or set
  the link's to the connector's); JSON messages `DevEUI_uplink`,
  `DevEUI_downlink_Sent`, `DevEUI_join`.
- **Loriot**: *Applications ▸ `<app>` ▸ Access Tokens* gives a token; the
  link opens `wss://<server>/app?token=<token>` (the application's
  WebSocket output) and reads `rx`, `gw`, `tx` and `txd` frames.

## 2. Tree

```
<connection>            one MQTT session with the network server
  <device>              one end device, by DevEUI or device id
    [<folder>/…]        up to 4 folders deep
      <point>           one field of the device's messages
```

The framework adds to each connection and device the `status` and `error`
leaves and the actions `add_*`, `edit`, `remove`, `restart`, `stop`/`start`,
`copy`, `export` and `import`.

## 3. Parameters

### ChirpStack connection (`add_chirpstack_connection`)

| Param | Default | Meaning |
|---|---|---|
| `host`, `port` | –, 1883 | The MQTT broker of ChirpStack's integration. |
| `tls`, `ca_pem` | off, empty | TLS; the CA (empty: the system's roots). |
| `cert_pem`, `key_pem` | empty | Client certificate for mutual TLS; the key is secret. |
| `username`, `password` | empty | The broker's login; the password is secret and goes in plaintext only to loopback. |
| `application_id` | empty | The application (a UUID); empty: every application the user may read. |
| `topic_prefix` | `application` | The first topic level, if ChirpStack's `event_topic` was changed. |
| `marshaler` | `json` | The integration's encoding: `json` or `protobuf` (`[integration.mqtt] json = false` in `chirpstack.toml`, ChirpStack's `integration.proto` messages). |
| `client_id`, `keepalive_s`, `timeout_ms` | `wyrm-<random>`, 30, 5000 | MQTT session. |
| `add_devices`, `max_devices` | off, 1000 | Add devices heard for the first time (section 6). |
| `api_url`, `api_key` | empty | ChirpStack's REST API (`chirpstack-rest-api`, e.g. `https://lns:8090`) and an API key, for the provisioning actions (section 6a); the key is secret and goes in plaintext only to loopback. |

### The Things Stack connection (`add_ttn_connection`)

The same fields, with `port` 8883 and `tls` on, and no `application_id` or
`topic_prefix`: `username` is `<application id>@<tenant id>` (the
application id alone on an open source server) and `password` an API key.
`api_url` (the cluster, e.g. `https://eu1.cloud.thethings.network`) and
`api_key` (one with the right to read the application's devices; the
MQTT password's key may have it) turn on the device list of section 6a.

### Helium connection (`add_helium_connection`) and ThingPark connection (`add_thingpark_connection`)

The MQTT fields of a ChirpStack connection (`port` 8883 and `tls` on), and:

| Param | Default | Meaning |
|---|---|---|
| `uplink_topic` | Helium `helium/+/rx`, ThingPark `mqtt/things/+/uplink` | The MQTT filter the integration publishes on. |
| `downlink_topic` | Helium `helium/{device_id}/tx`, ThingPark `mqtt/things/{DevEUI}/downlink` | Where a downlink goes; `{device_id}` (Helium's device UUID), `{dev_eui}` and `{DevEUI}` (upper case) are the device's. |

### Loriot connection (`add_loriot_connection`)

| Param | Default | Meaning |
|---|---|---|
| `host`, `port`, `tls`, `ca_pem` | –, 443, on, empty | The Loriot server (`eu1.loriot.io`, …). |
| `path` | `/app` | The WebSocket's path. |
| `token` | – | An application token (secret); sent in the URL's query as Loriot asks, so only over TLS off loopback, and never shown in an error. |
| `keepalive_s` | 30 | A ping this often; nothing heard for three of them ends the session. |
| `timeout_ms`, `add_devices`, `max_devices` | 5000, off, 1000 | As above. |

### Device (`add_device`)

| Param | Default | Meaning |
|---|---|---|
| `device` | – | The DevEUI (16 hex digits; `-`, `:` and upper case are fine) or, on The Things Stack and Helium, the device id. |
| `expect_s` | 0 | How often the device should be heard; 0: no check (section 5). |

### Point (`add_point`)

| Param | Default | Meaning |
|---|---|---|
| `field` | – | What the point shows (below). |
| `f_port` | 0 | Only uplinks on this port (0: any). For a `downlink` point: the port it goes to (1–223). |
| `byte`, `dtype` | 0, `u8` | A number in the frame: where it starts and its type: `u8`, `i8`, `u16`, `i16`, `u24`, `i24`, `u32`, `i32`, `f32`, big-endian, or the same ending in `le`. |
| `scale`, `offset` | 1, 0 | Numbers shown as `raw × scale + offset`. |
| `value_type` | `auto` | A decoded field as written (`auto`), or as `number`, `string`, `bool`. |
| `unit` | empty | The unit; empty: the field's own (dBm, dB, Hz, %, µs). |
| `format`, `confirmed` | `hex`, off | For a `downlink` point (section 4). |

Fields:

| `field` | Value |
|---|---|
| `decoded.<path>` | A field of the payload the server's codec decoded (ChirpStack `object`, The Things Stack `decoded_payload`): `decoded.temperature`, `decoded.sensors.0.value`. `decoded` alone: the whole object. |
| `bytes` | The number at `byte` as `dtype`, for devices without a codec on the server. |
| `payload` | The frame's application payload, bytes. |
| `rssi`, `snr` | Of the gateway that heard the last uplink best (dBm, dB). |
| `gateways`, `f_cnt`, `f_port`, `dr`, `spreading_factor`, `frequency` | Of the last uplink. |
| `received`, `uplinks` | When the link got the last uplink (µs since the epoch); uplinks since the session opened. |
| `battery`, `margin` | ChirpStack's device status (%, dB); The Things Stack's battery when it sends one; ThingPark's `points.batteryLevel`; Loriot's `bat` (LoRaWAN 1–254 as %). |
| `downlink_state` | `queued`, `sent`, `acknowledged`, `not_acknowledged`, `failed` (an enum). |
| `last_error` | The server's last warning or error about the device (a codec error, a downlink too large, a failed downlink). |
| `downlink` | Writable: a value written is a downlink (section 4). |

Example: a temperature/humidity sensor whose codec is on the server, and
one whose codec is not (21.5 °C as `i16` hundredths at byte 0, humidity `u8`
at byte 2, on port 2):

```json5
temp:      { field: "decoded.temperature", unit: "°C" },
temp_raw:  { field: "bytes", f_port: 2, dtype: "i16", scale: 0.01, unit: "°C" },
humidity:  { field: "bytes", f_port: 2, byte: 2, unit: "%" },
rssi:      { field: "rssi" },
interval:  { field: "downlink", f_port: 10, format: "number", dtype: "u16", confirmed: true },
```

## 4. Values and downlinks

The link reads nothing on demand: the server publishes each uplink once,
the link keeps the last one of each device (and of each port), and the
framework's poll reads that every 200 ms. So a point has **no value until
the device's first uplink** after the connection opened, and a value that
repeats is not published again. `f_cnt` and `received` change with every
uplink.

A write to a `downlink` point sends one downlink:

| `format` | The value written |
|---|---|
| `hex` | Text of hex bytes (`01 0a ff`, `01:0A:FF`) or bytes; ≤ 242 bytes. |
| `json` | An object (or its JSON text) for the server's downlink codec. |
| `number` | A number, written as `dtype` at `byte` (zeros before it), after `(value − offset) / scale`; refused when it does not fit. |

The write answers once the downlink is handed to the server; the point
then shows the value. The server queues it for the device's next receive
window (a Class A device only listens right after its own uplink, so this
may take until its next report). `downlink_state` follows: `queued` →
`sent` (a gateway sent it) → `acknowledged` / `not_acknowledged` (only for
`confirmed`), or `failed` with `last_error`.

What each server takes:

| Server | Bytes | An object (`json`) | `replace` |
|---|---|---|---|
| ChirpStack | `data` | `object` (the device profile's codec) | – |
| The Things Stack | `frm_payload` | `decoded_payload` | `down/replace` |
| Helium | `payload_raw` | refused: no downlink codec | – |
| ThingPark | `payload_hex` | `payload` (the device's driver) | `FlushDownlinkQueue` |
| Loriot | `data` (hex) | refused: no downlink codec | – |

`downlink_state` follows the events each server sends: ChirpStack `txack`
and `ack`, The Things Stack `down/*`, ThingPark `DevEUI_downlink_Sent`
(`DeliveryStatus`, else `failed` with `DeliveryFailedCause1`), Loriot's
answer to `tx` (`queued`, or `failed` with its `error`), `txd` (`sent`) and
an uplink with `ack` (`acknowledged`). Helium's MQTT integration tells
nothing back: the state stays `queued`.

A ChirpStack downlink needs the application id: the connection's, or the
one the device's uplinks carry. A Helium downlink with `{device_id}` in its
topic needs the device's UUID: name the device by it, or wait for an uplink. A The Things Stack downlink needs the
device id: name the device by it, or wait for an uplink of a device named
by DevEUI. Until then the write is refused.

## 5. Errors and quality

| What | Shows as |
|---|---|
| The MQTT server refuses the login or a topic | connection `failed` with the reason; devices `stopped_by_parent`. |
| The session breaks | the same; the framework reconnects with backoff. |
| A device sends nothing for `expect_s` | its points `uncertain/stale` (value kept). |
| … for twice `expect_s` | its points `bad/comm_fail`, the device `failed`: `no uplink for N s`. The next uplink makes it good. |
| A field the frame does not hold, or of the wrong type | that point `bad/device_error`, the others go on. |
| A message the link cannot read | counted (`connection_info` `unreadable`), shown in `recent_events`. |

Without `expect_s` a silent device keeps its last values as good: say how
often each device reports.

## 6. Devices that add themselves, points from an uplink

With `add_devices` on, a device first heard on the connection is added by
itself: named by its device id (The Things Stack) or `eui-<DevEUI>`
(the others), shown with the server's device name, at most `max_devices`.
A device already in the tree, by DevEUI or id, is not added again under
another name. Removing an added device is fine: it comes back at its next
uplink after a reconnect.

**Create points from last uplink** (`create_points`, level `config`) on a
device makes a folder (`uplink` by default) with one point per field of
its last decoded uplink (on `f_port`, or any port), plus `rssi`, `snr`,
`f_cnt` and `received` (`radio`), or a `payload` point when the server
decoded nothing. With `merge` (the default) only the ids the device does
not have are added; the reply names the others as `skipped`.

## 6a. Devices from the server's API

With `api_url` and `api_key` set (ChirpStack and The Things Stack), the
connection reads the application's devices from the server's management
API, whether they have spoken or not:

- **Devices on the server** (`lns_devices {application_id?}`, level
  `config`): every device of the application (ChirpStack: the connection's
  `application_id`, or the one named; The Things Stack: the application of
  `username`): DevEUI, device id, name, description, profile, last seen. At
  most 10 000, in pages of 100.
- **Add devices from the server** (`import_devices {application_id?,
  expect_s}`): adds every listed device the tree does not have, named and
  shown as in section 6 (on The Things Stack the device goes by its id, so
  a downlink works before its first uplink), each with `expect_s`. The
  reply counts `found`, `queued`, `skipped` (in the tree already) and
  `without_id`. A device of the tree is known by the DevEUI or id it polls
  under: one with no point is not, and may come twice.
- **Create device on the server** (`create_lns_device {dev_eui, name,
  device_profile_id, application_id?, app_key?, description, add,
  expect_s}`, ChirpStack only): `POST /api/devices`, then its root key
  (`app_key`, 32 hex digits, OTAA; ChirpStack's `nwkKey`) by
  `POST /api/devices/<DevEUI>/keys`; with `add` (the default) the device
  is added to the tree too. The key is passed on and kept nowhere: not in
  the tree, the link's store, a reply or a log. On The Things Stack a
  device is registered in its console or CLI (four servers take part).

Each call is one HTTPS request (hyper over rustls with ring; the system's
roots and the connection's `ca_pem`), all of it within `timeout_ms`; an
answer is read up to 4 MiB. The actions run beside the connection's polls
and answer within 120 s. A refusal shows the HTTP status (`401` →
`permission_denied`, `404` → `not_found`, `409`: it exists), never the key.

## 7. Actions

| Node | Action | Level | What |
|---|---|---|---|
| connection | `seen_devices` | config | Every device heard on the session, in the tree or not: ids, name, uplinks, last port/counter/RSSI/SNR, battery, downlink state, last error. |
| connection | `recent_events {max}` | config | The last messages (≤ 100): time, topic, size, text (≤ 8 KiB), why one was not read. |
| connection | `connection_info` | read | Server, subscriptions, devices heard, unreadable messages. |
| connection | `lns_devices {application_id}` | config | Section 6a. |
| connection | `import_devices {application_id, expect_s}` | config | Section 6a. |
| connection (ChirpStack) | `create_lns_device {dev_eui, name, device_profile_id, …}` | config | Section 6a. |
| device | `last_uplink` | read | The last uplink: port, counter, payload, decoded, radio. |
| device | `send_downlink {f_port, hex \| json, confirmed, replace}` | write | A downlink without a point; `replace` replaces The Things Stack's queue. |
| device | `create_points {folder, f_port, radio, merge, overwrite}` | config | Section 6. |

## 8. Simulator

```
cargo run -p wyrm-link-lorawan --features bin --bin wyrm-lorawan-sim -- \
    [--server chirpstack|ttn|helium|thingpark|loriot] [--every-s 10]
```

It runs an MQTT broker on a free port of 127.0.0.1 (printed) with
ChirpStack's integration for application `demo` (or The Things Stack's for
`demo@ttn`, Helium's or ThingPark's with their default topics), or for
`loriot` a WebSocket server on `/app` that takes the token `demo`: `0101010101010101` / `sensor-1` sends a temperature and a
humidity (decoded, and as `i16` hundredths + `u8` on port 2),
`0202020202020202` / `meter-1` a counter on port 1. Downlinks are answered
as sent and, when confirmed, acknowledged. No MQTT login: leave `username` and
`password` empty.

## 9. Known limits

- Tested against the simulator only, not yet against a real network
  server; the message formats follow the vendors' documentation.
- Other integrations (HTTP, webhooks,
  Pub/Subs; ThingPark's HTTP push), multicast and FUOTA are not supported.
- Helium tells no downlink state over MQTT; Loriot and Helium take no object
  for a codec; Loriot frames with `encdata` (the server has no AppSKey)
  carry no payload the link can read.
- Devices are created through the API on ChirpStack only (section 6a);
  on The Things Stack and the others register them in the server.
- `received` is when the link got the message, not the gateway's time.
