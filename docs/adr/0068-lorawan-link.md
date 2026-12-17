# ADR 0068 — LoRaWAN link through the network server's MQTT integration

**Status:** proposed, built · 2026-12-16. Item 4b of the links roadmap the owner approved on 2026-12-16 ("Запускаємо в роботу по порядку потрібні і нові рішення"): LoRaWAN through ChirpStack and The Things Network, uplinks to points, downlinks. Touches ADR 0004 (driver framework), ADR 0059 (devices that arrive by themselves, folders from a device's answer), ADR 0043 (official links), `docs/links.md`. Changes nothing in the framework.

## Context

LoRaWAN sensors (temperature, humidity, meters, contacts, tracking) talk to gateways over radio; the gateways forward the frames to a **network server** (LNS), which owns everything LoRaWAN is made of: joins and session keys, frame counters, MAC commands, ADR, deduplication of the same frame heard by several gateways, the device queue for Class A receive windows, and usually the payload codec that turns a frame's bytes into fields. A site that has LoRaWAN devices already runs one: ChirpStack (open source, often on the gateway or a small server on the plant network) or The Things Stack (The Things Network community, The Things Industries Cloud/Enterprise, or self-hosted).

Both servers publish the application's traffic on an MQTT integration and take downlinks the same way:

| | ChirpStack v4 | The Things Stack v3 |
|---|---|---|
| events | `<prefix>/<application id>/device/<DevEUI>/event/<up \| status \| join \| ack \| txack \| log \| …>` | `v3/<app>@<tenant>/devices/<device id>/<up \| join \| down/queued \| down/sent \| down/ack \| down/nack \| down/failed \| …>` |
| downlink | `…/device/<DevEUI>/command/down` `{devEui, confirmed, fPort, data \| object}` | `…/devices/<device id>/down/push` (or `down/replace`) `{downlinks: [{f_port, frm_payload \| decoded_payload, priority, confirmed}]}` |
| login | MQTT user and password of the server's broker, or a client certificate ChirpStack makes per application | `<app>@<tenant>` (the application id alone on an open source server) and an API key of the application |
| encoding | JSON (default; protobuf optional) | JSON |

Sources: ChirpStack's MQTT integration and event types (chirpstack.io docs), The Things Stack's MQTT server (thethingsindustries.com docs), checked 2026-12-16.

## Decision

### WYRM is a client of the network server, not one

The link `lorawan` (`links/lorawan`, crate `wyrm-link-lorawan`) speaks to the server's MQTT integration only. It does not run a network server, does not take gateway traffic (Semtech UDP packet forwarder, LoRa Basics Station) and never holds a session key: a LoRaWAN stack in WYRM would duplicate ChirpStack badly and would be a second place for the keys of every device. Device provisioning (registering a DevEUI with its keys) stays in the server's own UI or API.

### Tree on the driver framework

- **Connection** = one MQTT session (rumqttc, as `links/mqtt`; TLS with ring only) with one of two kinds, each its own `add_*`:
  - `chirpstack_connection`: `host`, `port` (1883), `tls` (off), `ca_pem`, `cert_pem` + `key_pem` (secret), `username`, `password` (secret), `application_id` (empty: every application the user may read), `topic_prefix` (`application`);
  - `ttn_connection`: the same MQTT fields with `port` 8883 and `tls` on, `username` = `<app>@<tenant>` (required, the topics' second level) and `password` = the API key (secret);
  - both: `client_id`, `keepalive_s`, `timeout_ms`, `add_devices` (off), `max_devices` (1000).
  The secrets are kept sealed by the framework (ADR 0004); `host`, `port`, `tls` and `ca_pem` are the destination fields, so an edit that moves them drops the secrets unless it gives them again. A password goes in plaintext only to loopback. The session is opened only after CONNACK and every SUBACK: a refused login or topic fails the connection with the reason.
- **Device** = one end device: `device` is its DevEUI (16 hex digits; `-`, `:` and upper case accepted, kept as lower case) or its device id on The Things Stack. `expect_s` (0: off) is how often it should be heard.
- **Point** = one field, by `field`:
  - `decoded.<path>` (or `decoded`): the server's decoded payload (ChirpStack `object`, The Things Stack `decoded_payload`), keys and array indexes split by `.`, at most 16 deep; `value_type` `auto | number | string | bool`;
  - `bytes`: a number in the frame at `byte` as `dtype` (`u8`, `i8`, `u16`, `i16`, `u24`, `i24`, `u32`, `i32`, `f32`, big-endian, and the same with `le`): for devices whose codec is not on the server;
  - `payload` (the frame's bytes), `rssi` and `snr` (of the gateway with the best RSSI), `gateways`, `f_cnt`, `f_port`, `dr`, `spreading_factor`, `frequency`, `received` (µs since the epoch, when the link got it), `uplinks` (since the session opened);
  - `battery` (%, ChirpStack's device status, or The Things Stack's `last_battery_percentage`), `margin`, `downlink_state` (enum: queued, sent, acknowledged, not acknowledged, failed), `last_error` (the server's last warning or error about the device);
  - `downlink`: the one writable kind (see below).
  `f_port` (0: any) limits a point to the uplinks of one port; `scale` and `offset` apply to numbers (`raw × scale + offset`); `unit`.

### Values are events

The session's task keeps, per device, the last uplink, the last uplink of each port and the other events; the framework's poll reads that table every 200 ms with no traffic to the server (`STALE_WHILE_WAITING = false`, as KNX). A point has no value until its device's first uplink on the session: neither server retains its events. A device's ping only checks the session.

Silence is not an error by itself (a sensor may report once an hour), so it is the operator's `expect_s` that says when it is one: past one interval without an uplink every point of the device is told once (`uncertain/stale`, value kept); past two, every poll tells it (`bad/comm_fail`, device `Failed` with `no uplink for N s`), until the next uplink. A lost session is `Transport`: connection `failed`, children `stopped_by_parent`, reconnect with the framework's backoff. A field the frame does not hold (a `bytes` point past a short frame, a decoded value of the wrong type) is that point's error alone.

### Downlinks

A write to a `downlink` point publishes one downlink to the point's `f_port` (1–223) with its `confirmed`. Its `format` says what the value is: `hex` (text, spaces and `:` allowed, or bytes; at most 242 bytes), `json` (an object, or its text, for the server's codec) or `number` (laid out as `dtype` at `byte`, `scale` and `offset` undone, refused when it does not fit). The point takes the value once the publish is handed to the session (no optimistic update before that; the network sends it at the device's next receive window, which may be hours for Class A), and `downlink_state` follows the server's events from `queued`. A ChirpStack downlink needs the application id (the connection's, or the one the device's uplinks carry); a The Things Stack downlink needs the device id (the device's name, or learnt from its uplinks): without them the write is refused, never guessed. The device action `send_downlink {f_port, hex | json, confirmed, replace}` (level `write`) does the same without a point; `replace` replaces The Things Stack's queue.

### Devices that arrive, points from an uplink

With `add_devices` on, the connection listens (ADR 0059): a device first heard on the session is added as `<device id>` (The Things Stack) or `eui-<DevEUI>` (ChirpStack), display = the server's device name, at most `max_devices`. A device the tree has already (by DevEUI or id, whatever its name) is not added again: the tree's devices claim their names on their first polls, and devices heard are told to the framework only one second after the session opened. `create_points {folder (uplink), f_port, radio, merge, overwrite}` (level `config`, `reads_folder`) turns the device's last uplink into a folder of points: one per leaf of the decoded payload (≤ 200; ids from the path, lower case, `_` for anything else), plus `rssi`, `snr`, `f_cnt`, `received` with `radio`, or `payload` when nothing was decoded; `merge` (default) adds only the ids the device lacks.

### Other actions

Connection: `seen_devices` (config: every device of the application heard on the session, in the tree or not: ids, name, uplinks, last port/counter/RSSI/SNR, battery, downlink state, last error), `recent_events {max}` (config: the last 100 messages with topic, size, text up to 8 KiB, and why the link did not read one), `connection_info` (read: server, subscriptions, devices heard, unreadable messages). Device: `last_uplink` (read).

### Bounds

MQTT packets ≤ 256 KiB; ≤ 10 000 devices kept per session (the one heard from longest ago goes first); 100 recent messages; a frame ≤ 242 bytes; decoded paths ≤ 16 deep; `create_points` ≤ 200 points. `serde_json` reads and writes the servers' JSON at this edge only, as in `links/mqtt`; the WYRM wire stays CBOR.

### Simulator and tests

`wyrm-lorawan-sim` (feature `bin`) runs rumqttd and plays ChirpStack (application `demo`) or, with `--ttn`, The Things Stack (`demo@ttn`): two devices send uplinks, downlinks are answered as sent and, when confirmed, acknowledged. `src/sim.rs` (feature `sim`) is the same for tests: uplinks, device status, log events, raw messages, and the downlinks the link sent. Tests over a real broker on loopback (`tests/sim.rs`): decoded fields, bytes, metadata and ports; device status and logs; an unreadable message; downlinks of all three formats with their states and refusals; The Things Stack by device id and by DevEUI; a silent device stale then bad then back; devices that add themselves, not twice, and `create_points` with merge; a refused login. Unit tests read the servers' documented JSON examples.

## Not in this step

- A LoRaWAN network server or gateway bridge in WYRM (refused above). Provisioning through the servers' APIs: amendment 3.
- ChirpStack's integrations other than MQTT (its protobuf encoding: amendment 2) (HTTP, …); The Things Stack webhooks and Pub/Subs; `location/solved`, `service/data`; multicast groups; FUOTA.
- Other network servers (Kerlink, Milesight's embedded one): a connection kind when one is asked for. Helium, ThingPark and Loriot: amendment 1 below.
- No run against a real ChirpStack or The Things Stack yet: the formats are taken from their documentation and checked against the simulator only.

## Consequences

- Any LoRaWAN device a site's network server knows becomes points without a line of code; the codec stays where the operator keeps it (the server's device profile), and a frame without one is still readable with `bytes`.
- History, alarms, flows and the uplink of these values are the usual ones; `received` and `f_cnt` show when a device last spoke.
- Downlinks go through the tree's rights (`write`), the audit of every `~set`/`~act`, and the server's own queue.

## Amendment 1 — 2026-12-17: Helium, ThingPark, Loriot

Owner's follow-up of item 4b: more network servers on the same pipeline (one uplink shape, one table of what was heard, the same points, downlinks and states). Three connection kinds join the two:

- `helium_connection`: the Helium Console's MQTT integration (JSON schema of the Console's integrations: `dev_eui`, `id`, `name`, `fcnt`, `port`, base64 `payload`, `hotspots[]` with `rssi`/`snr`/`frequency` in MHz/`spreading`, `decoded {payload, status}`); downlink `{payload_raw, port, confirmed}`. Consoles on ChirpStack (the Helium Foundation's since 2023) are ChirpStack connections. The Console tells no downlink state over MQTT and has no downlink codec: an object is refused.
- `thingpark_connection`: ThingPark (Actility) IoT Flow's MQTT connector: `DevEUI_uplink` (`FPort`, `FCntUp`, `payload_hex`, `payload` decoded by the device's driver, `LrrRSSI`/`LrrSNR` of the best base station, `DevLrrCnt`, `SpFact`, `Frequency` in MHz, `CustomerData.name`, `points.batteryLevel.record`), `DevEUI_downlink_Sent` (`DeliveryStatus` 1 = sent, else failed with `DeliveryFailedCause1`), `DevEUI_join`; downlink `{"DevEUI_downlink": {DevEUI, FPort, payload_hex | payload, Confirmed 0/1, FlushDownlinkQueue 0/1}}` (`replace` flushes).
- Both have the MQTT fields of the others plus `uplink_topic` (an MQTT filter, checked) and `downlink_topic` (a topic with `{device_id}`, `{dev_eui}`, `{DevEUI}`; the ids from the device's name or learnt from its uplinks, never guessed). Defaults: Helium `helium/+/rx` and `helium/{device_id}/tx` (the Console's), ThingPark `mqtt/things/+/uplink` and `mqtt/things/{DevEUI}/downlink`.
- `loriot_connection`: a Loriot application server's WebSocket (`host`, `port` 443, `tls` on, `ca_pem`, `path` `/app`, `token` secret, `keepalive_s`, `timeout_ms`, `add_devices`, `max_devices`). Loriot takes the token in the query (`?token=`): it goes in plaintext only to loopback and never into an error (an HTTP refusal shows its status only). `tokio-tungstenite` (already in the workspace, `wyrm-gateway-client`) over `tokio-rustls` with ring and the same CA rules as MQTT; TCP, TLS and the upgrade each under `timeout_ms`; frames ≤ 256 KiB; a ping every `keepalive_s`, nothing heard for three of them ends the session. Frames `rx` (hex `data`, `decoded`, `rssi`, `snr`, `freq`, `dr` text, `bat` as LoRaWAN's 1–254, `ack` → `acknowledged`), `gw` (the gateways of an uplink: best RSSI/SNR and the count, folded into the last uplink of that `fcnt`), `tx` answers (`queued`, or `failed` with `error`), `txd` (`sent`); downlink `{cmd: "tx", EUI, port, confirmed, data}`; no object.

A device that arrives by itself is named by its DevEUI (`eui-<DevEUI>`) on every server but The Things Stack, whose device ids people choose. The simulator plays all five (`--server`), tests run each new kind through the link (uplink fields, radio, battery, a downlink and its state, the codec refusal) and a refused Loriot token; unit tests read the vendors' documented examples. Not built: ThingPark's HTTP push (it needs a listener), Loriot's other outputs; no run against a real server of any of the three.

## Amendment 2 — 2026-12-17: ChirpStack's protobuf marshaler

`chirpstack_connection` takes `marshaler` (`json`, the default, or `protobuf`), as the integration's encoding in `chirpstack.toml`. With `protobuf` the link reads `integration.UplinkEvent`, `JoinEvent`, `StatusEvent`, `AckEvent`, `TxAckEvent` and `LogEvent` (INFO left, as with JSON) and writes `integration.DownlinkCommand` (`data`, or `object` as a `google.protobuf.Struct`). The messages are hand-written for `prost` in `src/proto.rs` (as the Sparkplug payload of `links/mqtt`: no `protoc` in the build), only the fields the link reads, with the tags of ChirpStack's `api/proto` (MIT); `google.protobuf.Struct` ↔ JSON in `src/decode.rs` (a whole double becomes an integer, as a decoder wrote it). Test vectors were made from the official `.proto` files with python `protobuf`/`grpcio-tools`: uplink with tags, nested object, two gateways and modulation; status, ack, txack, log, join; both downlink forms byte for byte. The simulator speaks either encoding (`Sim::set_protobuf`), and a sim test runs uplinks, a confirmed downlink and its acknowledgement in protobuf.

## Amendment 3 — 2026-12-17: devices from the server's API

`chirpstack_connection` and `ttn_connection` take `api_url` (empty: off) and `api_key` (secret; plaintext only to loopback, as the MQTT password). With them the connection has three `config` actions (group "Server API"), run off the owner task (`Driver::invoke_later`, 120 s), so polls go on:

- `lns_devices {application_id?}`: ChirpStack v4's REST API (the gRPC gateway `chirpstack-rest-api`: `GET /api/devices?limit=&offset=&applicationId=`, `Authorization` and `Grpc-Metadata-Authorization: Bearer`) or The Things Stack v3 (`GET /api/v3/applications/<app>/devices?field_mask=name,description&limit=&page=`, `X-Total-Count`); the application is the connection's (ChirpStack `application_id`, The Things Stack the part of `username` before `@`) or the one named; pages of 100, at most 10 000.
- `import_devices {application_id?, expect_s}`: the listed devices the tree does not claim go through the arrivals path of ADR 0059 (a queue in the transport beside the heard devices; `listens` is now `add_devices` or an API; `max_devices` bounds both), named as arrivals are, a The Things Stack device by its id.
- `create_lns_device {dev_eui, name, device_profile_id, application_id?, app_key?, description, add, expect_s}`, ChirpStack only: `POST /api/devices`, then `POST /api/devices/<DevEUI>/keys {deviceKeys: {nwkKey}}`; the key is checked (32 hex digits) before anything is sent, passed on and kept nowhere. Creating a device on The Things Stack takes four servers (identity, join, network, application) with their own registries: not built.

Client in `src/api.rs`: hyper http1 over tokio-rustls (ring; system roots + the connection's `ca_pem`), one connection per request with `Connection: close`, the host through `wyrm_link_sdk::outbound::resolve` (link-local and metadata addresses refused), the whole request within `timeout_ms`, answers ≤ 4 MiB; errors carry the method, path and status, never a header, body or query. JSON in `src/decode.rs` (`chirpstack_devices`, `ttn_devices`, `chirpstack_new_device`, `chirpstack_keys`). Tests: a fake API (`src/sim_api.rs`, feature `sim`: both servers' paths on one loopback HTTP/1.1 listener, bearer checked, created devices and keys recorded) with list, import with merge, create with key and its 409, a key refused before any request, The Things Stack's two pages and ids, a wrong key (`permission_denied`, the key in no error), plaintext refused off loopback. Not run against a real server.
