# MQTT link

The `mqtt` link is a client of an MQTT 3.1.1 broker. It makes points of topics
(plain text or JSON) and of the metrics of Sparkplug B edge nodes, and it
publishes writes as commands. It runs on the driver framework (ADR 0004), so
connections, devices and points have the same actions, states and quality as
every framework link ([links.md](links.md)).

It brings data **in** from MQTT. To send the values of a site **out** to an
MQTT broker (a unified namespace, Sparkplug B, Home Assistant), use a platform
link ([uplink.md](uplink.md)).

Code: `links/mqtt` (`wyrm-link-mqtt`, on `rumqttc` with rustls).

## 1. Run it

| Mode | How |
|---|---|
| Built in | *Install Link ▸ from Driver*, driver `mqtt`; or `wyrmd link mqtt` as a process link. |
| Package | `mqtt` (`wyr link pack --manifest-path links/mqtt/Cargo.toml`), binary `wyrm-link-mqtt`. |

## 2. Tree

```
<connection>            one client of one MQTT broker
  <device>              kind plain: a group of topics
                        kind sparkplug: one edge node, or one device under it
    <point>             a topic (plain) or a metric (sparkplug)
```

The framework adds the `status` and `error` leaves and the actions `add_*`,
`edit`, `remove`, `restart`, `stop`/`start`, `copy`, `export` and `import`.

## 3. Parameters

### Connection (`add_connection`)

| Param | Default | Bounds | Meaning |
|---|---|---|---|
| `host` | — (required) | | Name or address of the MQTT broker. |
| `port` | 1883 | 1…65535 | TCP port. It does not change with `tls`: give 8883 yourself. |
| `client_id` | empty | ≤ 64 bytes | Empty: a random `wyrm-<hex>` on each connect. |
| `keepalive_s` | 30 | 5…3600 | MQTT keep-alive. |
| `timeout_ms` | 3000 | 100…60000 | Bound on the connect (up to the broker's CONNACK) and on each subscribe and publish. |
| `tls` | `false` | | TLS to the broker. |
| `ca_file`, `ca_pem` | empty | | CA certificates in PEM, as a file on the link's host or as text. Give one of them. Both empty: the system's roots. |
| `cert_pem`, `key_pem` | empty | | Client certificate and its key for mutual TLS. Give both. `key_pem` is a secret. |
| `username` | empty | | Required with a password. |
| `password` | empty | secret | Kept sealed by the link, never shown. |
| `auth_ref` | empty | `[A-Za-z0-9_-]`, ≤ 64 | Name of a link secret that holds the password, in place of `password` (section 7). |

### Device (`add_device`)

| Param | Default | Bounds | Meaning |
|---|---|---|---|
| `kind` | `plain` | `plain`, `sparkplug` | What the points of the device are. |
| `group`, `edge` | empty | one topic level | Sparkplug group id and edge node id; required for `sparkplug`, refused for `plain`. |
| `device` | empty | one topic level | Sparkplug device id. Empty: the metrics of the edge node itself. |
| `rebirth` | `true` | | Ask the edge node for its birth certificates when they are needed (section 5). |
| `ping_s` | 1 | 0.1…3600 | How often the link checks the connection and the Sparkplug state of the device. It sends no MQTT message for it. |

### Point (`add_point`)

Give exactly one of `topic` and `metric`.

| Param | Default | Bounds | Meaning |
|---|---|---|---|
| `topic` | empty | ≤ 1024 bytes, no `+` or `#` | State topic of a point on a `plain` device. |
| `metric` | empty | | Metric name of a point on a `sparkplug` device. |
| `format` | `raw` | `raw`, `json` | How the payload of a topic is read and written. |
| `pointer` | empty | | JSON pointer (RFC 6901) into the document, for example `/data/temp`. Only with `format: json`. Empty: the whole document. |
| `kind` | `number` | `number`, `string`, `bool` | Type of the value. |
| `writable` | `false` | | The point takes `~set`. |
| `cmd_topic` | empty | no wildcards | Topic that writes go to. Required for a writable topic. |
| `qos` | 1 | 0…2 | QoS of the subscription and of the writes of a topic. |
| `retain` | `false` | | Publish writes with the retain flag. |
| `poll_s` | 0.5 | 0.01…86400 | How often the last received value goes into the tree. |
| `unit` | empty | | Unit shown beside the value. |

## 4. Topics and payloads

MQTT pushes and the tree is read by polls. The link keeps the last payload of
each topic, and every `poll_s` the point takes that payload. Two messages
within one `poll_s` give one value, the last one. A topic with no message yet
has no value and no error: a broker sends a message at once only when it was
retained.

| `kind` | Accepted |
|---|---|
| `number` | A number, a text that is a number, or a boolean (1 or 0). |
| `bool` | A boolean, `true`/`1`/`on`/`yes` and `false`/`0`/`off`/`no` in any case, or a whole number (not 0 is true). |
| `string` | Any scalar as text. With `format: json` also an object or an array, as JSON text. |

A payload that does not fit (not a number, not JSON, no value at `pointer`)
is an error of that point alone. The other points go on.

Several points can read one topic, each with its own `pointer`. A message is
at most 256 KiB.

## 5. Sparkplug B

A `sparkplug` device follows one edge node, `spBv1.0/<group>/+/<edge>/#`, and
shows the metrics of the node itself or of one device under it.

- Metric names, aliases and data types come from the birth certificates
  (NBIRTH, DBIRTH). Birth certificates are not retained. So the link asks the
  edge node for them after it subscribes, with `Node Control/Rebirth`, and
  again when data arrives that it cannot match, at most once in 5 s. With
  `rebirth: false` it sends no request and waits for the next birth.
- NDEATH takes the edge node and all its devices offline, DDEATH one device.
  An NDEATH of an older session (another `bdSeq`) is ignored.
- Scalar metrics are read. Datasets, templates, arrays and metric properties
  are not.

## 6. Writes

| Device | What `~set` sends |
|---|---|
| `plain`, `raw` | The value as text to `cmd_topic`. |
| `plain`, `json` | JSON to `cmd_topic`. With `pointer: /a/b` the payload is `{"a": {"b": <value>}}`. |
| `sparkplug` | NCMD or DCMD with the metric, in the data type of its birth certificate. QoS 0, never retained. |

There is no optimistic update: the point shows the new value when the device
reports it on its state topic or in its data. Only scalar values can be
written. A Sparkplug metric of a whole-number type refuses a value with a
fraction or out of its range.

## 7. Credentials and TLS

- A password goes in plaintext only to loopback. To every other host it needs
  `tls: true`; the link refuses the connection parameters else.
- `password` and `key_pem` stay sealed in the link's `data_dir`. An `edit`
  that changes `host`, `port`, `tls`, `ca_file` or `ca_pem` drops them unless
  you enter them again, so an edit cannot send them to another broker.
- `auth_ref` takes the password from a link secret
  (`sys/links/<id>` ▸ `set_secret`). Such a secret is bound to the
  destinations in the link's install parameters: a connection added or edited
  in the tree can use it only for one of those.

## 8. States and errors

| What happens | Effect |
|---|---|
| The broker cannot be reached, refuses the login or closes the connection | The connection fails, its points are `bad`. The framework connects again with backoff and subscribes again. |
| NDEATH or DDEATH | Points of the device are `uncertain/stale`, then `bad/comm_fail`, until its next birth certificate. |
| A payload that does not convert | An error of that point. |
| A device behind a plain topic goes silent | Nothing: MQTT does not tell. The point keeps its last value with quality `good`. Watch it with a staleness alarm ([alarm.md](alarm.md)) on a topic that changes, or read the device's own status topic as a point. |

## 9. Limits

- MQTT 3.1.1 only; no MQTT 5, no WebSocket transport.
- No topic discovery and no wildcard points: each point names its topic.
- Tested against an MQTT broker that runs inside the tests (`rumqttd`), not
  against a real Sparkplug edge node.
