# OPC UA link

The `opcua` link is an **OPC UA client** and an **OPC UA server** (ADR
0066). As a client (connection kind `connection`) it reads, by Read
requests or by subscriptions, and writes the Value attribute of nodes on
OPC UA servers (PLCs, SCADA servers, machines) and shows them as points in
the WYRM tree. As a server (connection kind `server`, section 10) it serves
values of the tree to OPC UA clients (SCADA, HMI, historians). It runs on the driver framework
(ADR 0004): the framework gives the tree, the `add_*` / `edit` / `remove` /
`restart` / `stop` / `start` actions, the states, polling, read-back writes
and the quality ladder. The link does the OPC UA part.

Code: `links/opcua` (`wyrm-link-opcua`), on `async-opcua` 0.19 (MPL-2.0;
its crypto is RustCrypto, so no OpenSSL). Driver name: `opcua`, embedded in
`wyrmd` or as a process (`wyrmd link opcua`, package `opcua`).

## 1. Tree

```
wy/<site>/downstream/<link>/
  <connection>/            one session to one endpoint
    status, error          (framework) state and error text
    requests, errors, …    (framework) diagnostics
    ~act/get_endpoints
    <device>/              a group of nodes, optional namespace URI
      status, error, requests, …
      ~act/browse
      <point>              the Value attribute of one node
```

## 2. Parameters

### Connection (`add_connection`)

| Param | Default | Bounds | Meaning |
|---|---|---|---|
| `endpoint` | required | `opc.tcp://host:port/path`; no user info, query or fragment | The endpoint URL. The link connects to this URL even when the server advertises another host or port (NAT, relays). |
| `security_policy` | `None` | `None`, `Basic256Sha256`, `Aes128_Sha256_RsaOaep`, `Aes256_Sha256_RsaPss` | Security policy of the secure channel. |
| `security_mode` | `none` | `none`, `sign`, `sign_and_encrypt` | `none` goes only with policy `None`; `sign`/`sign_and_encrypt` only with the others. |
| `identity` | `anonymous` | `anonymous`, `username`, `certificate` | The user identity token. |
| `username` | `""` | required for `username` | A user identity to another host needs security mode `sign` or `sign_and_encrypt` (section 5). |
| `password` | `""` | **secret** | |
| `user_cert_pem` | `""` | PEM | The X.509 user certificate (`certificate`). |
| `user_key_pem` | `""` | **secret**, PEM | Its RSA key. Sealed by the framework like every secret; the link gives it to the library in memory and never writes it to a file. |
| `cert_pem` | `""` | PEM | The application instance certificate. Empty: the link makes a self-signed one (section 5). |
| `key_pem` | `""` | **secret**, PEM | Its RSA key. With `cert_pem` or not at all. Written to a plain-text file while the connection opens (section 5). |
| `server_cert_pem` | `""` | PEM | Pin: only this server certificate is trusted. |
| `trust_on_first_use` | `false` | | Trust the first server certificate seen, then only that one. |
| `application_uri` | `urn:wyrm:opcua:client` | a URI | The client's application URI (in the certificate it makes). |
| `session_timeout_ms` | 60000 | 10000…3600000 | Requested session timeout. Keep-alive reads run every third of it (1…30 s). |
| `request_timeout_ms` | 5000 | 100…60000 | Bound on each service request (Read, Write, Browse). |
| `connect_timeout_ms` | 15000 | 1000…120000 | Bound on one open (GetEndpoints, CreateSession, ActivateSession) and on one ping. |

Secret params are entered in `add_connection` and `edit`, kept sealed by
the framework in the link's `data_dir`, and never shown in `~meta`,
`export`, replies or logs. `endpoint`, `security_policy`, `security_mode`,
`server_cert_pem` and `trust_on_first_use` are destinations: an `edit` that
changes one drops the stored secrets unless it gives them again.

### Device (`add_device`)

| Param | Default | Bounds | Meaning |
|---|---|---|---|
| `namespace_uri` | `""` | | Points without `ns=`/`nsu=` are in this namespace. The link finds its index by URI on every connect, so a server restart that reorders its namespaces does not break the points. Empty: namespace 0. |
| `max_nodes_per_read` | 500 | 1…10000 | Nodes per Read request. The link lowers it to the server's `MaxNodesPerRead` (read at connect, i=11705). |
| `ping_s` | 5.0 | 0.1…3600 | Ping period: a Read of `Server_ServerStatus_State` (i=2259). |
| `subscribe` | `false` | | Values by an OPC UA subscription instead of reads (section 3a). |
| `publish_ms` | 1000 | 50…60000 | With `subscribe`: the subscription's publishing interval. |
| `node_check_s` | 30.0 | 0…3600 | With `subscribe`: how often the items' nodes are read again (NodeClass) to find nodes deleted on the server; 0: never (section 3a). |
| `mirror`, `mirror_writable`, `mirror_max_nodes`, `mirror_max_monitored` | | | A server's mirror devices only (section 10); a client ignores them. |

### Point (`add_point`)

| Param | Default | Bounds | Meaning |
|---|---|---|---|
| `node_id` | required | | `ns=2;s=Line1.Temp`, `ns=3;i=1001`, `nsu=<uri>;s=…`, `g=<guid>`, `b=<base64>`, or `s=…` / `i=…` in the device's namespace. |
| `poll_s` | 1.0 | 0.01…86400 | Poll period. Points with one period on one device are read together. |
| `writable` | `false` | | `~set` allowed. |
| `scale` | 1.0 | not 0 | Value = raw × `scale` + `offset` (numbers and arrays of numbers). |
| `offset` | 0.0 | | |
| `unit` | `""` | | `~meta.unit`. |
| `deadband` | 0.0 | ≥ 0 | With `subscribe`: a change smaller than this (absolute, on the raw value) is not sent. 0: every change. |
| `data_type` | `auto` | | Server only (section 10): the variable's DataType. |
| `array` | `false` | | Server only: a one-dimensional array of `data_type`. |

A point without a namespace part uses the device's `namespace_uri`; give
`ns=0;i=…` for a standard node on such a device. `nsu=<uri>;…` is always
found by URI; `ns=<n>;…` is taken as it is.

## 3. Values

Reads ask for the Value attribute with `maxAge` 0. The type comes from the
server; `~meta.type` is `dynamic`, or `number` when `scale`/`offset` is set.

| OPC UA | WYRM |
|---|---|
| Boolean | bool |
| SByte, Int16, Int32, Int64 | integer (`Int`, or `UInt` when ≥ 0) |
| Byte, UInt16, UInt32, UInt64 | `UInt` |
| Float, Double | float |
| String | string (null string → null) |
| DateTime | RFC 3339 string |
| ByteString | bytes |
| LocalizedText | its text |
| NodeId, ExpandedNodeId, QualifiedName, Guid | their text form |
| StatusCode | `UInt` (the code) |
| arrays of these | array (a matrix is flattened) |
| empty | null |
| ExtensionObject, XmlElement, DataValue, DiagnosticInfo | point error ("not supported") |

With `scale`/`offset` a number becomes a float. Without them integers stay
integers.

## 3a. Subscriptions

With `subscribe: true` on a device, its points are monitored items of an
OPC UA subscription instead of Read requests:

- One subscription per publishing interval (`publish_ms`) per session; the
  server sends the changes at that interval, a keep-alive about every 10 s,
  and keeps the subscription ten keep-alives without a Publish request.
- Each point is a monitored item sampled at its `poll_s` (the sampling
  interval), queue size 1, with an absolute `deadband` filter when it is
  above 0.
- The framework still polls by its plans; a poll creates the items it
  lacks (CreateMonitoredItems in requests of `max_nodes_per_read`) and
  answers each point with the item's last notification, with the quality
  rules of a read (only Good gives a value). A point whose item has sent
  nothing yet is read once, so a new item has its value at once.
- An item the server refuses (an unknown node) fails its point with the
  status; it is asked for again after 30 s.
- Items that no poll asked for in three sampling periods (at least 60 s:
  a point removed or edited) are deleted, and a subscription without items.
- A subscription the server ends (its lifetime ran out) fails the
  connection with `subscription lost`; the framework reopens the session
  and the next polls make the subscriptions again.
- A node deleted on the server: a notification with `BadNodeIdUnknown` or
  `BadNodeIdInvalid` says so, and since many servers send nothing (the
  item just falls silent, its last value would stay good), every
  `node_check_s` (default 30 s; 0: never) one Read of the NodeClass of the
  device's items (in requests of `max_nodes_per_read`) asks. A node gone
  either way: its item is deleted and its point fails with "the node is
  gone from the server (…)", logged once at warn; it is asked for again
  after 30 s, so a node that comes back is monitored again.

## 4. Writes

`~set` on a point with `writable: true`:

1. The link reads the node's DataType and ValueRank once per session (and
   the current value when the DataType is not a built-in type). The target
   type is that DataType (Duration → Double, UtcTime → DateTime), else the
   type of the current value; ValueRank 0 or 1 means an array, and
   ValueRank 2 or more (a matrix) is refused: multi-dimensional writes are
   not supported.
2. It undoes `scale`/`offset`: raw = (value − `offset`) / `scale`.
3. It converts and **refuses lossy conversions** with `invalid_parameter`
   and a clear text: a fraction to an integer type (only rounding noise of
   a few ulps, relative to the number, counts as a whole number, so that
   the scaled write 21.5 / 0.1 = 214.99999999999997 lands on 215; a real
   fraction such as 600000000.4 is refused at any size), a number out of
   the type's range, an integer above 2^53 to Double or above 2^24 to
   Float, a nonzero number too small for Float (it would become 0), a
   number to Boolean or String, a text that is not RFC 3339 to DateTime.
   Other numbers to Float are rounded to f32 precision (0.1 is not exact
   in either type, so an exact round trip cannot be the rule).
4. It sends one Write. A non-Good result (BadNotWritable,
   BadUserAccessDenied, BadTypeMismatch, …) is the write's error. There is
   no optimistic update: the framework reads the point back.

A point with `writable: false` refuses `~set` before any request.

## 5. Security and certificates

The link's PKI is in its `data_dir`, in `opcua-pki/`:

| Path | Content |
|---|---|
| `own/app-<hash>.der`, `private/app-<hash>.pem` | The generated application certificate (self-signed, RSA 2048, 10 years, SAN: `application_uri` and this host's names) and its key (mode 0600). Made on the first open of a connection without `cert_pem` when the link has a `data_dir` (also for policy `None`, which does not use it), then reused. One per `application_uri`. |
| `own/user-<hash>.der`, `private/user-<hash>.pem` | `cert_pem` and `key_pem` as files, named by a hash of both: the library reads its certificate and key from files when it builds the client and the secure channel and for ActivateSession; it keeps the key in memory for channel renewals. The key file is **plain text** (not sealed), mode 0600 in the 0700 `private/` inside the 0700 `data_dir`. The files exist only while a connection that uses them opens (seconds): they are removed once the session is active or the open failed or was cut, and at link start the link removes any that a stopped process left. The sealed secret stays the only lasting copy. |
| `servers/<url hash>-<trust>/trusted`, `…/rejected` | Server certificates per endpoint and trust mode. `<url hash>` is of the endpoint with a lower-case host, the port (4840 when absent) and the path (`/` when empty), so `opc.tcp://PLC1:4840` and `opc.tcp://plc1/` are one endpoint; `localhost` and `127.0.0.1` are two. `<trust>` is `pin-<hash>`, `tofu` or `strict`. |
| `servers/<url hash>-tofu/tofu-ok` | Marks that a session was made with the certificate in `trusted/` (first use done). |

The **thumbprint** (SHA-1, hex, as server trust lists show it) of the
application certificate is logged at `info` when the certificate is made
and on every secured open that fails (with the server's thumbprint), and
it is in the connection's `error` leaf when a secured open fails. The
advice in `error` comes from the server certificate of GetEndpoints and
the link's trust store, so it stays the same on every retry:

- The link does not trust the server certificate (and, with
  `trust_on_first_use`, it is not a first use any more): `… the server
  certificate (thumbprint 9C02…) is not trusted: pin it (server_cert_pem)
  or set trust_on_first_use`. Before the first session with
  `trust_on_first_use`, the link would trust the server, so a refusal
  gets the advice for the client certificate (the last item).
- The link trusts it, but a host name, application URI or validity check
  failed (BadCertificateHostNameInvalid, …): both thumbprints.
- Otherwise the server refused this client, for example: `connect to
  opc.tcp://plc1:4840/: BadSecurityChecksFailed; if the server does not
  trust this client yet, trust its application certificate (thumbprint
  5A1F…) on the server`. Trust that certificate on the server (most
  servers put it in a "rejected" list) and the next attempt connects.

**Server certificate trust** (for policies other than `None`; the library
always checks the certificate's validity time, host name and application
URI):

| Setting | What is trusted |
|---|---|
| `server_cert_pem` (pin) | Only that certificate. |
| `trust_on_first_use: true` | The first certificate with which a session was made at that endpoint, then only it. |
| neither (the default) | Nothing: the open fails with the server certificate's thumbprint in `error` (`… is not trusted: pin it (server_cert_pem) or set trust_on_first_use`). |

Trust on first use:

- First use counts only after a session was made. The library stores an
  unknown certificate in `trusted/` before it checks its host name,
  validity and application URI; until the store has `tofu-ok`, the link
  empties `trusted/` before each attempt, so a refused (or cut) first
  attempt does not pin a certificate that never validates.
- To reset it (the server got a new certificate), delete the directory
  `<data_dir>/opcua-pki/servers/<url hash>-tofu/` while the link runs or
  is stopped; the next open is a first use again. Or set a pin. A failed
  secured open logs the store's path at `info` (`store=…`).
- The first answer at the endpoint is trusted without a check of who
  sent it. Until a session was made, every attempt is a first use: also
  every retry while the server still refuses this client during
  commissioning. With a `username` or `certificate` identity, each such
  attempt sends that identity to whoever answers (a man in the middle at
  any time before the first session gets the password). Pin the server
  certificate for a connection with a user identity on a network you do
  not control.

Rules:

- A secured connection needs the link's `data_dir`. Without one only policy
  `None` works (the error says so).
- A user identity (`username` or `certificate`) to another host needs
  security mode `sign` or `sign_and_encrypt`; `add_connection`/`edit`
  refuse it with mode `none`, and only loopback takes one without. The
  link does not trust a server's user token policy that says it encrypts
  the password on a channel without security: that policy comes from
  GetEndpoints, before any checked channel, so a man in the middle could
  name its own certificate.
- On a `sign` channel (signed, not encrypted) to another host, the user
  token policy protects the identity. Before ActivateSession the link
  refuses a token policy with security policy None (a password in clear
  text, an X.509 token without a signature) or a deprecated or unknown
  one; it takes an empty one (it means the channel's policy, OPC UA Part
  4, 7.41) and Basic256Sha256, Aes128_Sha256_RsaOaep,
  Aes256_Sha256_RsaPss. On every secured channel the link writes the
  channel's policy into an empty token policy before the open: the
  library would read an empty one as None for an X.509 token and send it
  without a signature (a password it encrypts either way). The token policy comes from GetEndpoints (the
  library offers no hook between CreateSession and ActivateSession), so
  whatever a man in the middle writes there ends in a refusal or in a
  password encrypted with a strong policy to the server certificate that
  CreateSession checked. `sign_and_encrypt` has no such limit: the channel
  encrypts the token.
- `key_pem` must be the key of `cert_pem`, and `user_key_pem` the key of
  `user_cert_pem` (a test signature must verify with the certificate);
  `add_connection`/`edit` refuse another key.
- `endpoint` is parsed with the URL parser the library connects with, and
  a URL with user info (`opc.tcp://a@b/`), a query or a fragment is
  refused, so the host the link checks (loopback rules above) is the host
  it connects to.
- Keys are written only into `private/`, created with mode 0700; a key
  file is created with mode 0600 (the generated key is made in memory and
  written by the link, never by the library with default permissions).
- A connection with security mode `none` to another host shows a warning
  on its `status` leaf (`attr.warning`): values travel unsigned and
  unencrypted.

## 6. Errors and quality

| What happens | Result |
|---|---|
| The item's status is Good | the value, quality `good` |
| The item's status is Uncertain or Bad (BadNodeIdUnknown, BadSensorFailure, UncertainLastUsableValue, …) | that point `bad/device_error`, its last value kept; other points and the device are not affected |
| The namespace URI of a point is not on the server | that point `bad/device_error` |
| One Read request of a poll times out (`request_timeout_ms`) while another answers | the points of that request `uncertain/stale`, then after 3 misses in a row `bad/comm_fail`, last value kept; the device stays `connected` and its other points `good` |
| Every Read request of a poll times out | device miss: `uncertain/stale`, then after 3 misses the device `failed` and its points `bad/comm_fail` |
| The session or connection is lost (closed socket, BadSessionIdInvalid, BadSecureChannelClosed, …) | the connection `failed` with `error`, its devices `stopped_by_parent`, points `bad/disconnected`; the framework reopens with backoff (1 s … 60 s, ±20 %) |
| A whole Read answers BadTooManyOperations (the server enforces a lower limit than it publishes, or publishes none) | the link halves the nodes per Read for this session and reads that batch again in halves; a single node that still gets it fails `bad/device_error` with the remedy in the text (lower `max_nodes_per_read`) |
| Another service fault for a whole Read | those points `bad/device_error` |

**Uncertain** values: the framework has no `uncertain` quality for a fresh
value from a driver, so an Uncertain status fails the point like a Bad one.
The link never shows a non-Good status as `good`.

Late replies: the library matches replies to requests by request handle,
so a reply that comes after its timeout is dropped and never taken for a
later request.

Reconnect: the library's own reconnect is off. A lost session ends the
session's event loop; the next call answers "transport", and the framework
opens a new session, which reads the namespace array and `MaxNodesPerRead`
again. Secure channel renewals run inside the session and do not drop
values.

## 7. Actions

| Node | Action | Level | Args | Result |
|---|---|---|---|---|
| device | `browse` | config | `node` (default `i=85`, the Objects folder; without `ns=` it is namespace 0), `depth` 1…5 (default 1), `limit` 1…5000 (default 500) | `[{node_id, namespace_uri, browse_name, display_name, node_class, data_type}]`, hierarchical references forward, breadth first, each node once; `data_type` for variables (built-in name or node id) |
| connection | `get_endpoints` | config | — | `[{endpoint_url, security_policy, security_mode, security_level, user_tokens, server_certificate_thumbprint}]` |

Both are commissioning actions at level `config`: `browse` walks the
server's address space (not only the configured points) on the
connection's owner task, so polls of that connection wait behind it (at
most 30 s); `get_endpoints` opens a second TCP connection.

## 8. Simulator

`wyrm-opcua-sim` (feature `bin`) is an OPC UA server made with the same
library:

```
cargo run -p wyrm-link-opcua --features bin --bin wyrm-opcua-sim -- --port 4840
```

It serves, in namespace `urn:wyrm:opcua-sim:data`, folder `Line1` under
Objects: `Double` (counts up every 100 ms), `Int32` (42), `Boolean`,
`String`, `Array` (Double[]), `Time`, `Bytes`, writable `Setpoint`
(Double), `Small` (Int16), `Text` and `Flags` (Int32[]), `Locked`
(read-only on the server), `Bad` (BadSensorFailure), `Uncertain`
(UncertainLastUsableValue), `Slow` (7.0; tests make its reads wait) and
writable `Matrix` (ValueRank 2). `Line1` also has a second reference to
`Int32`. Endpoints at `/`: None, Basic256Sha256 Sign and
SignAndEncrypt; users anonymous and `operator` / `sim-password`. Its
certificate is made in `--pki` (default `opcua-sim-pki`) on the first start.
`--strict-clients` makes it refuse client certificates it does not know.

A link on it (`wyrmd.json5` link params):

```json5
{
  connections: {
    sim: {
      endpoint: "opc.tcp://127.0.0.1:4840/",
      devices: {
        line1: {
          namespace_uri: "urn:wyrm:opcua-sim:data",
          points: {
            counter: { node_id: "s=Line1.Double" },
            setpoint: { node_id: "s=Line1.Setpoint", writable: true },
          },
        },
      },
    },
  },
}
```

The tests (`links/opcua/tests/sim.rs`) also use `sim::relay`, a TCP relay
in front of the server that goes silent, slow or drops connections, or
(security None only) hides the server's `MaxNodesPerRead` from the client
while the server still enforces it.

**Interop with open62541.** An opt-in test runs the link against another
OPC UA stack (open62541, C), skipped unless its variables are set:

```
tool/opcua-interop/build.sh          # open62541 (pinned commit, OpenSSL) into target/opcua-interop
target/opcua-interop/tutorial_server_variable &      # listens on 4840
OPCUA_INTEROP_SERVER=opc.tcp://127.0.0.1:4840/ \
OPCUA_INTEROP_CLIENT=$PWD/target/opcua-interop/ua_client \
  cargo test -p wyrm-link-opcua --test interop
```

`OPCUA_INTEROP_SERVER`: the link's client reads `ns=1;s=the.answer`
(Int32) of open62541's tutorial server by reads and by subscription,
writes it, sees the write in both, and refuses 0.5 for the Int32 before
sending it. `OPCUA_INTEROP_CLIENT`: `tool/opcua-interop/ua_client.c`
connects to the link's server over Basic256Sha256 SignAndEncrypt with a
certificate made for the run, logs in as the writer, reads, writes and
reads back a Double point and browses Objects. Run on 2026-12-16 against
open62541 master `cfc741d`: both pass. Over security None, open62541 ≥ 1.5
refuses to activate a session on the link's server ("nonce that is too
short"): async-opcua answers ActivateSession with an empty server nonce on
the None policy, while open62541 asks for 32 bytes on every policy. Use a
signed endpoint for such clients (the server's default); open62541 1.4 and
the link's own client do not check it.

## 9. Known limits

- Subscriptions are of data changes only (no events); a node deleted on
  a server that says nothing is noticed within `node_check_s` (section 3a).
- **Uncertain is shown as bad** (section 6). (Framework hook needed: a
  quality with a fresh value.)
- **No certificate leaf.** The thumbprint is in the `error` leaf, the log
  and the PKI files, not in a leaf of its own: the framework has no
  driver-owned leaf on a connection. (Framework hook needed.)
- Only the Value attribute; no other attributes as points, no `IndexRange`.
- No Method calls, History Read, events and alarms, or node management.
- Structured values (ExtensionObject) and XmlElement are not decoded.
- Writes to other than built-in types (an enumeration DataType with no
  current value, structures) are refused.
- No reverse connect, no discovery server (FindServers), no `opc.https` or
  WebSockets transports, only `opc.tcp`.
- Security policies Basic128Rsa15 and Basic256 (deprecated) are not
  offered; CA-signed trust chains and CRLs are not checked beyond the
  library (a pin or trust on first use trusts one certificate).
- The application certificate is not renewed before it expires (10 years).
- **RUSTSEC-2023-0071 ("Marvin", `rsa` 0.9 under `async-opcua`)**: a
  timing side channel in RSA decryption; no 0.9 release fixes it. `rsa`
  0.10 (2026-11-08) fixes it, but `async-opcua` 0.19 has no release on
  it yet. Where
  the link uses its private key:
  - Decryption (the exposed operation): the response to every
    OpenSecureChannel, on the first open and on every token renewal, in
    both `sign` and `sign_and_encrypt` (the library decrypts before it
    checks the signature). Anyone who answers at the endpoint, or a man in
    the middle, can send ciphertexts, before the server certificate is
    checked in CreateSession, at one per open (the framework's backoff
    limits the rate). A trusted server also sets the renewal rate through
    the token lifetime it grants.
  - Signatures (not exposed by this advisory): the OpenSecureChannel
    request, the client signature of CreateSession/ActivateSession, the
    X.509 user token signature.
  - Not on the client: the decryption of user tokens is server side (the
    simulator only).

  What is at stake is the application key, which every connection with
  the same `application_uri` shares; with it an attacker can act as this
  client to every server that trusts it. The practical risk is low (remote
  timing, one query per handshake). Give each trust domain its own
  `application_uri` (so its own key), or its own `cert_pem`/`key_pem`.
  Basic128Rsa15 (PKCS#1 v1.5 padding, the classic padding oracle) is not
  offered. When `cargo audit` or `cargo deny` runs in CI, this advisory
  needs a tracked ignore with this rationale (neither runs in CI today).
- The bound on one poll is (`request_timeout_ms` + 1 s) per Read request.
  It counts the requests with the server's `MaxNodesPerRead` as the last
  open of that endpoint read it (the framework's `poll_timeout` gets no
  transport, so the link keeps that limit per endpoint in the process).

## 10. Server

A connection of kind `server` (`add_server` at the link root) is an OPC UA
server. It follows the server kinds of the driver framework (ADR 0024, as
the Modbus slave): its devices are folders, its points are variables, and
**their values come from the tree**: a `~set` of a point (by an operator, a
data flow, the scheduler) is the value served, and what an OPC UA client
writes comes back to the tree as the point's value. To serve values that
other links read, copy them with a data flow (`subscribe` → `set`), or
serve their subtree as it is with a mirror device (below).

```
Objects/<root_name>/<device>/<point>     in namespace namespace_uri
```

### Server parameters (`add_server`)

| Param | Default | Bounds | Meaning |
|---|---|---|---|
| `listen_host` | `127.0.0.1` | | Address to listen on; `0.0.0.0` or `::` for every address (clients are told the host name). |
| `listen_port` | 4840 | 1…65535 | |
| `security_mode` | `sign_and_encrypt` | `none`, `sign`, `sign_and_encrypt` | The minimum. `sign_and_encrypt`: Basic256Sha256, Aes128_Sha256_RsaOaep, Aes256_Sha256_RsaPss with SignAndEncrypt; `sign` adds Sign; `none`: one plain endpoint, **only on a loopback `listen_host`**. |
| `allow_anonymous` | `false` | | Anonymous sessions read and subscribe, never write. |
| `username` | `""` | | The writer: the only user that writes (points with `writable`). |
| `password` | `""` | **secret** | With `username`. A wrong login answers after one second. |
| `user_certs_pem` | `""` | PEM blocks | X.509 user identities: a client that signs its token with the key of one of these certificates logs in with the writer's rights (the token policy is the endpoint's security policy, Basic256Sha256 on a `none` endpoint). Another certificate is refused after one second. |
| `client_certs_pem` | `""` | PEM blocks | Application certificates of the clients that may use the secured endpoints. |
| `trust_all_clients` | `false` | | Commissioning: any client certificate is taken (and kept as trusted). Shown as `attr.warning`. |
| `application_uri` | `urn:wyrm:opcua:server` | a URI | The server's application URI (in its certificate). |
| `namespace_uri` | `urn:wyrm:opcua:server:data` | a URI | The namespace of the served variables. |
| `root_name` | `WYRM` | | The folder under Objects. |
| `max_sessions` | 20 | 1…1000 | |

A username, `user_certs_pem` or `allow_anonymous` is required (else no client could open a
session). `listen_host`, `listen_port`, `security_mode`, `client_certs_pem`
and `trust_all_clients` are destinations: an `edit` that changes one drops
the stored password unless it gives it again.

### Served points

A device of points needs no params (`namespace_uri`, `max_nodes_per_read`,
`ping_s`, `subscribe` are a client's; `mirror…` makes a mirror device,
below). A point:

| Param | Used as |
|---|---|
| `node_id` | The variable's node id in the server's namespace: `s=Line1.Temp`, `i=1001`, `g=…`, `b=…`, or `nsu=<namespace_uri>;…`. `ns=<n>` and other namespaces are refused: the device fails with why. A node id served twice fails the later device. |
| `data_type` | `auto`: DataType BaseDataType and the variant follows the value (bool → Boolean, a negative integer → Int64, another → UInt64, float → Double, text → String, bytes → ByteString, an array of one of these; integers and floats mixed → Double; a map is refused). Or one of `Boolean`, `SByte`, `Byte`, `Int16`, `UInt16`, `Int32`, `UInt32`, `Int64`, `UInt64`, `Float`, `Double`, `String`, `DateTime`, `ByteString`: the tree's value is converted with the rules of section 4 (lossy conversions refused). |
| `array` | With a `data_type`: a one-dimensional array (ValueRank 1). |
| `scale`, `offset` | The server serves `(v − offset) / scale`; a client's raw value comes back as `raw × scale + offset`. |
| `writable` | The writer may write it (AccessLevel CurrentWrite). Every served point takes `~set` from the tree at level write. |
| `unit` | `~meta.unit` and the variable's description. |
| `poll_s`, `deadband` | Not used. |

A point the tree never set reads `BadWaitingForInitialData`. The tree
publishes what a client reads, seen through the scaling: a set of 1.2 into
an `Int16` with scale 0.1 serves 12 and publishes 1.2000000000000002.

A client's Write: only the Value attribute, no IndexRange, only the
writer, only a `writable` point. It goes to the connection's owner task in
one order with the tree's sets; the framework publishes the new value, then
the client gets `Good`. A value that does not fit answers
`BadTypeMismatch`, a write that waited 5 s `BadTimeout`. Each write is
logged at info by device and point (never the value) and counted in the
diagnostics. Reads and subscriptions are answered by the server from its
address space.

### Mirror devices

A device of a server with `mirror` serves a subtree of this broker's tree
as it is, without a point per value: the points of other links (Modbus,
BACnet, meters), data flows. The link reads that subtree as a requester
(ADR 0013), through `list` and `subscribe` like any client of the tree, so
it needs a grant: `sys/links/<id>/~act/grant {path, level}` with level
`read` on the prefix (or above it), `write` to take writes.

| Device param | Default | Bounds | Meaning |
|---|---|---|---|
| `mirror` | `""` | a tree key | `wy/{site}/downstream/<link>[/<path>]` (or `wy/{site}/dataflows/…`); a trailing `/**` is the same. `{site}` is this broker's site. Plain segments, never `sys`, never the link's own subtree. |
| `mirror_writable` | `false` | | The writer's Writes go out as `~set`. |
| `mirror_max_nodes` | 1000 | 1…10 000 | Folders and variables served; more are left out (counted). |
| `mirror_max_monitored` | 500 | 1…10 000 | Variables followed at once. |

```
Objects/<root_name>/<device>/<child>/<grandchild>…     node ids: s=<tree key>
```

- **Structure.** The device's folder is the prefix. Every node below it is
  listed one level at a time (`~meta?view=list` and the list's live
  events): a node with a value type is a variable, one without is a folder,
  and a node with children is listed in turn (16 levels at most). A node
  added in the tree appears, a removed one goes (a variable reads
  `BadNodeIdUnknown` first, so a client that monitors it is told). A
  variable's node id is its tree key in the server's namespace
  (`nsu=urn:wyrm:opcua:server:data;s=wy/plant/downstream/modbus/plc1/temp`),
  so served points may not use string ids that start with `wy/`. DataType
  from `~meta.type`: `number` → Double, `bool` → Boolean, `string` →
  String, `binary` → ByteString, others BaseDataType (the variant follows
  the value as `auto`; a map reads `BadTypeMismatch`). `~meta.unit` is the
  description.
- **Values, lazily.** A variable is subscribed in the tree only while a
  client monitors it, or for 30 s after a Read; a new monitored item or a
  Read waits up to 2 s for the first value. Unmonitored variables cost one
  node and nothing else. One more variable than `mirror_max_monitored`
  answers `BadTooManyMonitoredItems` (monitored item) or
  `BadResourceUnavailable` (Read).
- **Quality.** `good` → Good; `uncertain/stale` →
  UncertainLastUsableValue, other uncertain → Uncertain; `bad/comm_fail` →
  BadCommunicationError, `bad/disconnected` → BadNotConnected,
  `bad/device_error` → BadDeviceFailure, `bad/config_error` →
  BadConfigurationError, other bad → Bad. The source timestamp is the
  sample's. A link that went away reads BadNoCommunication.
- **Writes.** Only with `mirror_writable`, only to a node whose
  `~meta.writable` is `write`, only from the writer (`username`), only
  within a `write` grant: the variable is writable (AccessLevel
  CurrentWrite) only then, and the `~set` is signed with the link's
  requester key (subject `link:<id>`), so the target link checks the grant
  again and its audit names the opcua link. Otherwise `BadNotWritable` or
  `BadUserAccessDenied`. The answer waits for the target link's reply (at
  most 5 s: `BadTimeout`); a refusal maps to `BadUserAccessDenied`
  (permission), `BadTypeMismatch` (a value it refused), `BadNodeIdUnknown`,
  `BadResourceUnavailable` (busy), else `BadCommunicationError`. Logged at
  info by key, never the value.
- A mirror device has no points (one with points is refused), and two
  mirrors of one server may not overlap. Without a read grant the device
  fails with why.
- Device action `mirror_status` (read): `{prefix, nodes, left_out,
  monitored, refused, writable, error?}`.

```json5
devices: {
  plant: { mirror: "wy/{site}/downstream/modbus", mirror_writable: true },
}
// and: sys/links/opcua/~act/grant {path: "wy/{site}/downstream/modbus", level: "write"}
```

### Certificates

The server's certificate is made on its first open in the link's
`data_dir`: `opcua-pki/server-<hash>/own/cert.der` (self-signed, RSA 2048,
10 years, SAN the application URI, the host's names and the listen
address) with its key in `private/private.pem` (0600); the log shows its
thumbprint. Trust it on each client.

A client certificate the server does not know is refused and kept in
`rejected/`:

| Node | Action | Level | Args | Result |
|---|---|---|---|---|
| server connection | `rejected_clients` | config | — | `[{file, thumbprint}]` |
| server connection | `trust_client` | config | `thumbprint` (SHA-1 hex) | `{trusted: true}`; the client connects on its next try, no restart |

An example (`wyrmd.json5` link params): a server on every address with the
writer and a device of two points, one a flow keeps up to date.

```json5
{
  connections: {
    scada: {
      kind: "server",
      listen_host: "0.0.0.0",
      username: "scada",
      password: "…",
      devices: {
        boiler: {
          points: {
            temp: { node_id: "s=Boiler.Temp", data_type: "Double", unit: "°C" },
            setpoint: { node_id: "s=Boiler.Setpoint", data_type: "Double", writable: true },
          },
        },
      },
    },
  },
}
```

Not served: methods, events and alarms, history, per-user rights
beyond reader and writer (X.509 users are writers), reverse connect, discovery
registration.
