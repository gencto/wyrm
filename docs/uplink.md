# Platform links: live values to the platforms

A platform link sends a site's **live values** to a platform the rest of the plant uses. There
is one link per platform (ADR 0074), each on the same core (`crates/wyrm-uplink`):

| Link (driver, WASM package) | Platform | Process package |
|---|---|---|
| `uplink-mqtt` | an MQTT broker as a Unified Namespace (HiveMQ, EMQX, Mosquitto, …) | `uplink-mqtt-process` |
| `uplink-sparkplug` | a Sparkplug B host (Ignition's MQTT Engine and others) | `uplink-sparkplug-process` |
| `uplink-thingsboard` | ThingsBoard (gateway API) | `uplink-thingsboard-process` |
| `uplink-azure` | Azure IoT Hub | `uplink-azure-process` |
| `uplink-aws` | AWS IoT Core | `uplink-aws-process` |
| `uplink-homeassistant` | Home Assistant (MQTT discovery, with commands back to writable points if asked) | `uplink-homeassistant-process` |

A link holds up to 16 **upstreams** of its platform. An upstream is added with one action
(`add_upstream`), as an upstream broker is added on `sys/upstream`, and shows as a node with
its status and counters. Design: ADR 0035 (the upstreams), ADR 0074 (one link per platform);
Home Assistant: ADR 0070.

For complete, ordered data (every row, replayed after an outage) use a history sink instead
(ADR 0026, [`history.md`](history.md) §6): a platform link is live and at most once.

## Add a platform link

A platform link is a link as any other: no section of `wyrmd.json5`, no reserved id, nothing
runs until you add one. The six drivers are in the default build of `wyrmd` (cargo features
`uplink-<platform>`, or `uplink` for all six; ADR 0073); the same links are WASM packages and
process packages of the official repository.

1. Add the link: `sys/upstream ▸ add_output {name, driver: "uplink-mqtt", params: {net: "broker.plant.example:8883"}}`
   (Studio: Sites › Up › Add output), or `sys/links ▸ install`, or an entry of `links` in
   `wyrmd.json5`. `net` is the link's allowlist (ADR 0012 syntax, host names allowed); empty =
   no platform is reachable.
2. Grant it what it may read: `sys/links/<id> ▸ grant {path: "wy/{site}/downstream", level: "read"}`
   (also `dataflows`, `storage`, or a narrower node). A link without a grant reads nothing.
3. Add an upstream on the link: `downstream/<id> ▸ add_upstream {name, url, …}`.
4. Give its secret, if the platform asks for one: `downstream/<id>/<name> ▸ set_password`.

```json5
// wyrmd.json5: a link with one upstream fixed in the file (origin: config)
links: {
  uns: { driver: "uplink-mqtt", params: {
    // the platforms it may reach; a host that `net` does not cover is refused at Add
    net: "broker.plant.example:8883",
    store_mb: 2,              // definitions and secrets (default 1)
    // upstreams fixed here: the Add fields with `name`
    upstreams: [
      { name: "plant", url: "mqtts://broker.plant.example", topic_prefix: "plant" },
    ],
  } },
}
```

The grant of step 2 is still needed for a link of the file. The secret of a config-file
upstream goes in with Set Password too.

| Form | Rights and network |
|---|---|
| Driver `uplink-<platform>` (in `wyrmd`, or `wyrmd link uplink-<platform>` as a process) | reads what its grants name; `net` from the link's params; the host tells the app its site, its own key and its allowlist |
| WASM package `uplink-<platform>` | as the driver; `net` from the package's capabilities or the link's params. A WASM component is not told its place: put `site` and `own` (`wy/<site>/downstream/<id>`) into the link's params (`sys/links/<id> ▸ update`) |
| Process package `uplink-<platform>-process` | as the driver |

**A platform link reads its own site.** A grant names `wy/{site}/downstream`, `dataflows` or
`storage` (or a node under them); it does not reach a downstream site. Run the link on the
site whose values go up.

## The link's tree

```
<link>/
  add_upstream                                                   config
  status                 idle | connecting | connected | waiting | failed | disabled
  error                  the first upstream's error, as "<name>: <error>"
  last_sent              when a value last went to any upstream (UTC)
  backlog                values waiting in all the queues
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
    entities, commands, commands_refused   uplink-homeassistant only
```

- The root's `status`, `error`, `last_sent` and `backlog` say what the link does as one output
  (ADR 0056 §4): `failed` if an upstream is, else `waiting`, `connecting`, `connected`;
  `disabled` when every upstream is off; `idle` with no upstream. An upstream cannot be named
  `status`, `error`, `last_sent`, `backlog` or `stats`.
- **`failed`** means the platform refused the credentials (or a secret is missing): nothing is
  tried again until Edit, Set Password or Enable. **`waiting`** means a network error: the
  link connects again after a back-off (1 s, ×2, up to `retry_s`). The queue stays through both.
- Every upstream has its own subscriptions: an Add, and every Edit, sends the current value of
  each selected point first, then the changes, also when another upstream selects the same keys.
- Definitions come back after a restart; secrets with them.

## Fields every upstream takes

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

## The platforms

### `uplink-mqtt` — a Unified Namespace

One topic per point: `<topic_prefix>/<site>/<path>` (the key below `wy/`), e.g.
`plant/edge1/downstream/plc1/d0/temp`. Payload `json` (default): `{"v": 21.5, "q": "good",
"t": 1700000000000000}` (`t` in UTC µs, as the tree has it); `payload: value` sends the value
alone (`21.5`, `true`, `hot`). `retain` is on by default so a consumer reads the last value at
once; `qos` 0 (default) or 1. Fields: `topic_prefix` (`wyrm`), `qos`, `retain`, `payload`,
`client_id` (`wyrm-<site>-<name>`), `username` (the password with Set Password),
`keep_alive_s` (60).

### `uplink-sparkplug` — Sparkplug B 3.0

The site is the edge node (`edge_node_id`, default the site's name) in `group_id` (`wyrm`); a
link under `downstream` is a device (`<link>`; another site's `<site>.<link>`); `dataflows` and
`storage` are devices of their own; a metric is the path below the device (`d0/temp`).
Numbers are `Double`, bools `Boolean`, text `String`, so a metric's type never changes between
an integer and a float. On every connect: `NBIRTH` (with `bdSeq` from the store and `Node
Control/Rebirth`), then a `DBIRTH` per device with every metric seen so far; changes are
`DDATA`; a device that shows a new metric (or a metric whose type changed) is born again;
`NDEATH` is the will. `Node Control/Rebirth` on `NCMD` (and `Device Control/Rebirth` on
`DCMD`) answers with a full rebirth. Same MQTT fields as `uplink-mqtt`.

### `uplink-thingsboard` — the gateway API

The link is a ThingsBoard **gateway**; `username` is the gateway's access token (Set Password).
A link is a device named `<device_prefix>-<link>` (`device_prefix` defaults to the site's
name), announced with `v1/gateway/connect` once per session and fed with
`v1/gateway/telemetry` `{"<device>": [{"ts": <ms>, "values": {"<path>": v}}]}` per flush,
QoS 1. Devices are created on first sight.

### `uplink-azure` — IoT Hub

Fields `hub` (`myhub` or `myhub.azure-devices.net`), `device_id`, `sas_ttl_s` (3600). The
device key (base64, from the hub) goes in with Set Password; the link makes a SAS token from it
and connects again with a new one before it runs out. Username `<hub>/<device>/?api-version=…`,
topic `devices/<device>/messages/events/$.ct=application%2Fjson&$.ce=utf-8`, payload a JSON
array of `{"key", "v", "q", "t"}` per flush (`key` below `wy/`), QoS 1. X.509 devices are not
supported (no client certificates in the host yet).

### `uplink-aws` — IoT Core over HTTPS

Fields `url` (`https://<endpoint>-ats.iot.<region>.amazonaws.com:8443`, the account's data
endpoint), `region`, `access_key_id`, `topic` (`wyrm/<site>`); the secret access key goes in
with Set Password. Every flush is one `POST /topics/<topic>?qos=1` signed with Signature V4
(service `iotdata`) with a JSON array of samples. The IAM policy needs `iot:Publish` on the
topic. MQTT with mTLS is not supported (no client certificates in the host yet).

### `uplink-homeassistant` — MQTT discovery

An MQTT upstream whose points appear in Home Assistant by themselves (its MQTT integration with
discovery on, the default). Fields `discovery_prefix` (`homeassistant`), `topic_prefix`
(`wyrm`), `qos` (0), `commands` (off), plus `client_id`, `username`, `keep_alive_s`; the MQTT
password goes in with Set Password.

- **Entities from the meta.** For each point it sends the link lists the point's folder (one
  reactive list per folder, shared by every upstream of the link) and announces, retained, one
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
- **Availability.** `<topic_prefix>/<site>/downstream/<link>/<name>/availability` is `online`
  (retained) while the upstream is connected and `offline` by its will; an entity is also
  unavailable while its point's quality is `bad`.
- **Changes.** A changed meta (a new unit, a point renamed, writable now) announces the entity
  again; a point removed from its link clears its config (an empty retained message), and Home
  Assistant drops it. When Home Assistant restarts (`online` on `<discovery_prefix>/status`),
  and on every connect, all configs go again. Remove clears every config and sends `offline`; an
  Edit clears the entities it no longer selects (all of them when the broker or a prefix moves).
- **Commands** (`commands: true`). A point with `writable: write` (spec 02) becomes a `number`
  (`min`/`max` from `cfg`, else ±10¹²; step from `cfg.precision`), `switch`, `select` or `text`
  with a command topic `<topic_prefix>/~set/<site>/<path>`. The link subscribes to
  `<topic_prefix>/~set/#` and sets the point (`ON`/`OFF` for a bool, an option's name for an
  enum, at most 255 bytes of text). A command goes only to a point of **this site's
  `downstream`** that the upstream selects and announced as such an entity, within its
  **author's `write`** and the link's **`write` grant**; a retained command (left on the broker) is never replayed; at most 64 wait
  per upstream and 64 are in flight. A refused command counts in `commands_refused` and the log
  says why (never the value).

```json5
// wyrmd.json5: Home Assistant's Mosquitto add-on on the LAN, read-only entities
links: {
  ha: { driver: "uplink-homeassistant", params: {
    net: "homeassistant.local:8883",
    upstreams: [
      { name: "home", url: "mqtts://homeassistant.local:8883",
        username: "wyrm", select: ["wy/plant/downstream/modbus"] },
    ],
  } },
}
// then: sys/links/ha ▸ grant {path: "wy/{site}/downstream/modbus", level: "read"}
// for commands: level "write" on the nodes Home Assistant may set
```

**Security.** With `commands` on, whoever may publish on `<topic_prefix>/~set/#` on that MQTT
broker can set those points: give the link its own broker user, limit `~set` topics to Home
Assistant's user in the broker's ACL, and use TLS off loopback. Leave `commands` off where Home
Assistant only watches.

## Rights

Every action and the `enabled` leaf are `config` on the link (the built-in roles `engineer`
and `admin`).

- **A platform link has no rights of its own.** It reads what an operator grants it
  (`sys/links/<id> ▸ grant`, ADR 0013), and nothing else. Five of the six links only read. The
  Home Assistant link writes, and only where it has a `write` grant: its key is trusted by the
  links of that grant alone (subject `link:<id>`), at `write`. Give it `write` on the nodes Home
  Assistant may set, not on the whole of `downstream`, and `read` on the rest. A link with no
  grant has no key.
- **An upstream sends with its author's rights** (ADR 0029), as a DQL query or an alarm watch
  reads: the link itself may read more than the caller, config on the link alone does not. Add and Edit
  need the caller's `auth` (the gateway, `wyr` and `wyrm-agent` give it); a `select` key the
  caller may not `read` is refused; under a selected root, points the author may not read never
  go up. An Edit takes the editor's rights. Entries of the link's params send what they select
  (the operator wrote them). An upstream kept without rights (made before 2026-11-05) is `failed`
  until an Edit.
- **A command writes with its author's rights too**: a Home Assistant command goes only to a
  point the upstream's author may `write` (an entry of the link's params: the operator's),
  checked for every command, and the point's link takes it only within the grant above.
- **The secret stays with its endpoint.** An Edit that changes the host, the port, TLS,
  `insecure_plaintext` or `ca_pem` deletes the secret: Set Password again. So a caller with
  config cannot send the password to a host of its own.

## Limits

16 upstreams per link (add another link of the same driver for more); `select` ≤ 32 keys per upstream; one `tcp_send` ≤ 64 KiB and at most 8
per flush; 32 unacknowledged QoS 1 packets; a `CONNACK` within 10 s; a `PUBACK` within 30 s;
MQTT 3.1.1, QoS 0 and 1. Counters reset when the link starts. Home Assistant: 5 000 entities per
upstream; 1 000 folders listed for meta in all (points of further ones are sent without an
entity, logged once); 16 commands sent per flush.
