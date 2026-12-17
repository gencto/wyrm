# Uplink: platform upstreams

The uplink sends a site's **live values** to the platforms the rest of the plant uses: an MQTT
broker as a Unified Namespace (HiveMQ, EMQX, Mosquitto, …), a Sparkplug B host (Ignition's MQTT
Engine and others), ThingsBoard, Azure IoT Hub, AWS IoT Core and Home Assistant (MQTT discovery,
with commands back to writable points if asked). An upstream is added with one
action, as an upstream broker is added on `sys/upstream`, and shows as a node with its status
and counters. Design: ADR 0035; Home Assistant: ADR 0070.

For complete, ordered data (every row, replayed after an outage) use a history sink instead
(ADR 0026, [`history.md`](history.md) §6): the uplink is live and at most once.

## Where it runs

| Mode | What | Rights and network |
|---|---|---|
| Embedded (default) | `wy/<site>/downstream/uplink` in every `wyrmd` | reads this site's `downstream`, `dataflows`, `storage` and the readable sections of downstream sites; writes this site's `downstream` only for Home Assistant commands (links trust its key at `write` there); network from `uplink.net` |
| WASM package `uplink` | the same link, installed from a repository or zip | what an operator grants (`sys/links/<id>/~act/grant`): `read` on each root an upstream selects (`write` too where Home Assistant commands should land); `net` from the package's capabilities or the link's params |
| Process package `uplink-process` | the same link as a process | as the WASM package |

`wyrmd.json5`:

```json5
uplink: {
  enabled: true,            // default
  store_mb: 2,              // definitions and secrets
  // the platforms it may reach (ADR 0012 syntax, host names allowed); empty = none
  net: "broker.plant.example:8883, *.azure-devices.net:8883, *.iot.eu-central-1.amazonaws.com:8443",
  // upstreams fixed here (origin: config): the Add fields plus kind and name
  upstreams: [
    { name: "uns", kind: "mqtt", url: "mqtts://broker.plant.example", topic_prefix: "plant" },
  ],
}
```

The id `uplink` is reserved. A host that `net` does not cover is refused at Add, with the entry
to add; the secret of a config-file upstream still goes in with Set Password.

## The link's tree

```
uplink/
  add_mqtt, add_sparkplug, add_thingsboard, add_azure, add_aws,
  add_homeassistant                                              config
  stats/upstreams, connected, published, dropped
  <name>/                attrs: kind, origin (runtime | config), select
    status               connecting | connected | waiting | failed | disabled
    error                the last error
    url, connected_since, published, dropped, queued, last_publish
    enabled              writable at config (not for a config-file upstream)
    set_password         the one secret, kept in the link's sealed store
    test_connection      a whole handshake now → {success, message}; a connected MQTT
                         upstream answers from its live session (a second CONNECT with
                         its client id would close it and send its will)
    edit, remove         not for a config-file upstream
    entities, commands, commands_refused   Home Assistant only
```

- **`failed`** means the platform refused the credentials (or a secret is missing): nothing is
  tried again until Edit, Set Password or Enable. **`waiting`** means a network error: the
  link connects again after a back-off (1 s, ×2, up to `retry_s`). The queue stays through both.
- Every upstream has its own subscriptions: an Add, and every Edit, sends the current value of
  each selected point first, then the changes, also when another upstream selects the same keys.
- Definitions come back after a restart; secrets with them.

## Fields every kind takes

| Field | Meaning |
|---|---|
| `name` | one key segment: the upstream's node |
| `url` | `mqtt://host:1883`, `mqtts://host:8883` (Azure: made from `hub` when empty; AWS: `https://<endpoint>:8443`) |
| `select` | full node keys whose values go up, one per line or comma: everything under each; default `wy/<site>/downstream`; the link's own subtree never goes |
| `max_hz` | at most this many values per point per second, the latest kept while over; 0 = every change |
| `queue_max` | values held while the platform is slower than the site (10 000; up to 100 000); the oldest go, counted in `dropped` |
| `flush_ms` | how often queued values are sent (250) |
| `ca_pem` | trust only this CA (TLS) |
| `timeout_ms`, `retry_s` | a connect or request; the longest wait between attempts |
| `insecure_plaintext` | send the secret over `mqtt://` or `http://` to a host that is not loopback |
| `enabled` | |

A plaintext URL to a host that is not loopback is refused without `insecure_plaintext`: the
secret would go in the clear.

## The kinds

### `mqtt` — a Unified Namespace

One topic per point: `<topic_prefix>/<site>/<path>` (the key below `wy/`), e.g.
`plant/edge1/downstream/plc1/d0/temp`. Payload `json` (default): `{"v": 21.5, "q": "good",
"t": 1700000000000000}` (`t` in UTC µs, as the tree has it); `payload: value` sends the value
alone (`21.5`, `true`, `hot`). `retain` is on by default so a consumer reads the last value at
once; `qos` 0 (default) or 1. Fields: `topic_prefix` (`wyrm`), `qos`, `retain`, `payload`,
`client_id` (`wyrm-<site>-<name>`), `username` (the password with Set Password),
`keep_alive_s` (60).

### `sparkplug` — Sparkplug B 3.0

The site is the edge node (`edge_node_id`, default the site's name) in `group_id` (`wyrm`); a
link under `downstream` is a device (`<link>`; another site's `<site>.<link>`); `dataflows` and
`storage` are devices of their own; a metric is the path below the device (`d0/temp`).
Numbers are `Double`, bools `Boolean`, text `String`, so a metric's type never changes between
an integer and a float. On every connect: `NBIRTH` (with `bdSeq` from the store and `Node
Control/Rebirth`), then a `DBIRTH` per device with every metric seen so far; changes are
`DDATA`; a device that shows a new metric (or a metric whose type changed) is born again;
`NDEATH` is the will. `Node Control/Rebirth` on `NCMD` (and `Device Control/Rebirth` on
`DCMD`) answers with a full rebirth. Same MQTT fields as `mqtt`.

### `thingsboard` — the gateway API

The link is a ThingsBoard **gateway**; `username` is the gateway's access token (Set Password).
A link is a device named `<device_prefix>-<link>` (`device_prefix` defaults to the site's
name), announced with `v1/gateway/connect` once per session and fed with
`v1/gateway/telemetry` `{"<device>": [{"ts": <ms>, "values": {"<path>": v}}]}` per flush,
QoS 1. Devices are created on first sight.

### `azure` — IoT Hub

Fields `hub` (`myhub` or `myhub.azure-devices.net`), `device_id`, `sas_ttl_s` (3600). The
device key (base64, from the hub) goes in with Set Password; the link makes a SAS token from it
and connects again with a new one before it runs out. Username `<hub>/<device>/?api-version=…`,
topic `devices/<device>/messages/events/$.ct=application%2Fjson&$.ce=utf-8`, payload a JSON
array of `{"key", "v", "q", "t"}` per flush (`key` below `wy/`), QoS 1. X.509 devices are not
supported (no client certificates in the host yet).

### `aws` — IoT Core over HTTPS

Fields `url` (`https://<endpoint>-ats.iot.<region>.amazonaws.com:8443`, the account's data
endpoint), `region`, `access_key_id`, `topic` (`wyrm/<site>`); the secret access key goes in
with Set Password. Every flush is one `POST /topics/<topic>?qos=1` signed with Signature V4
(service `iotdata`) with a JSON array of samples. The IAM policy needs `iot:Publish` on the
topic. MQTT with mTLS is not supported (no client certificates in the host yet).

### `homeassistant` — MQTT discovery

An MQTT upstream whose points appear in Home Assistant by themselves (its MQTT integration with
discovery on, the default). Fields `discovery_prefix` (`homeassistant`), `topic_prefix`
(`wyrm`), `qos` (0), `commands` (off), plus `client_id`, `username`, `keep_alive_s`; the MQTT
password goes in with Set Password.

- **Entities from the meta.** For each point it sends the uplink lists the point's folder (one
  reactive list per folder, shared by every Home Assistant upstream) and announces, retained, one
  config per point on `<discovery_prefix>/<component>/<unique_id>/config`: a number is a
  `sensor` (`unit_of_measurement` from `unit`, `state_class: measurement`, display precision
  from `cfg.precision`), a bool a `binary_sensor`, an enum a `sensor` with `device_class: enum`
  and its options, text a `sensor`. Maps, arrays and binary values are sent but make no entity.
  The entity's name is the point's `display`, else its path below the device. A **device** is a
  link (`downstream/<link>`), `dataflows` and `storage` are devices of their own, another site's
  link is `<site>.<link>` (as Sparkplug names them). `unique_id` is `wyrm_<path>_<8 hex of the
  key's SHA-256>`, stable across restarts, so renames and areas made in Home Assistant stay.
- **Values** go retained to `<topic_prefix>/<site>/<path>` as `{"v", "q", "t"}` (an enum's `v` is
  the option's name, not its index). The entity shows `quality` and `t` as attributes.
- **Availability.** `<topic_prefix>/<site>/downstream/uplink/<name>/availability` is `online`
  (retained) while the upstream is connected and `offline` by its will; an entity is also
  unavailable while its point's quality is `bad`.
- **Changes.** A changed meta (a new unit, a point renamed, writable now) announces the entity
  again; a point removed from its link clears its config (an empty retained message), and Home
  Assistant drops it. When Home Assistant restarts (`online` on `<discovery_prefix>/status`),
  and on every connect, all configs go again. Remove clears every config and sends `offline`; an
  Edit clears the entities it no longer selects (all of them when the broker or a prefix moves).
- **Commands** (`commands: true`). A point with `writable: write` (spec 02) becomes a `number`
  (`min`/`max` from `cfg`, else ±10¹²; step from `cfg.precision`), `switch`, `select` or `text`
  with a command topic `<topic_prefix>/~set/<site>/<path>`. The uplink subscribes to
  `<topic_prefix>/~set/#` and sets the point (`ON`/`OFF` for a bool, an option's name for an
  enum, at most 255 bytes of text). A command goes only to a point of **this site's
  `downstream`** that the upstream selects and announced as such an entity, within its
  **author's `write`**; a retained command (left on the broker) is never replayed; at most 64 wait
  per upstream and 64 are in flight. A refused command counts in `commands_refused` and the log
  says why (never the value).

```json5
// wyrmd.json5: Home Assistant's Mosquitto add-on on the LAN, read-only entities
uplink: {
  net: "homeassistant.local:8883",
  upstreams: [
    { name: "ha", kind: "homeassistant", url: "mqtts://homeassistant.local:8883",
      username: "wyrm", select: ["wy/plant/downstream/modbus"] },
  ],
}
```

**Security.** With `commands` on, whoever may publish on `<topic_prefix>/~set/#` on that MQTT
broker can set those points: give the uplink its own broker user, limit `~set` topics to Home
Assistant's user in the broker's ACL, and use TLS off loopback. Leave `commands` off where Home
Assistant only watches.

## Rights

Every action and the `enabled` leaf are `config` on the uplink (the built-in roles `engineer`
and `admin`). The link writes to other links only for Home Assistant commands, with its own key,
which links trust at `write` on this site's `downstream` alone (subject `link:uplink`); its
other key is its store key.

- **An upstream sends with its author's rights** (ADR 0029), as a DQL query or an alarm watch
  reads: the link itself reads the whole site, config on the uplink alone does not. Add and Edit
  need the caller's `auth` (the gateway, `wyr` and `wyrm-agent` give it); a `select` key the
  caller may not `read` is refused; under a selected root, points the author may not read never
  go up. An Edit takes the editor's rights. Entries of `wyrmd.json5` send what they select (the
  operator wrote them). An upstream kept without rights (made before 2026-11-05) is `failed`
  until an Edit.
- **A command writes with its author's rights too**: a Home Assistant command goes only to a
  point the upstream's author may `write` (an entry of `wyrmd.json5`: the operator's), checked
  for every command.
- **The secret stays with its endpoint.** An Edit that changes the host, the port, TLS,
  `insecure_plaintext` or `ca_pem` deletes the secret: Set Password again. So a caller with
  config cannot send the password to a host of its own.

## Limits

16 upstreams per link; `select` ≤ 32 keys per upstream; one `tcp_send` ≤ 64 KiB and at most 8
per flush; 32 unacknowledged QoS 1 packets; a `CONNACK` within 10 s; a `PUBACK` within 30 s;
MQTT 3.1.1, QoS 0 and 1. Counters reset when the link starts. Home Assistant: 5 000 entities per
upstream; 1 000 folders listed for meta in all (points of further ones are sent without an
entity, logged once); 16 commands sent per flush.
