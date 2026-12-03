# MikroTik link

The `mikrotik` link reads and writes MikroTik routers over the RouterOS API:
API-SSL on TCP 8729, or the plain API on 8728. Any menu of the router is a
device. Any property of the menu's items is a point. It runs on the driver
framework (ADR 0004): the tree, the `add_*` / `edit` / `remove` / `restart`
/ `stop` / `start` actions, states, scheduling, read-back writes and the
quality ladder are the framework's, as in every framework link
([links.md](links.md)).

Install it with Install Link ▸ *from Driver*, driver `mikrotik` (embedded,
process or external), or as the package `mikrotik` (`wyr link pack`, binary
`wyrm-link-mikrotik`, image `wyrm-link-mikrotik`).

The link speaks the API itself (`links/mikrotik/src/api.rs`). It needs no
REST service and no SNMP on the router. It works with RouterOS 6.43 and
later. Older versions ask for a login challenge, and the link refuses them.

## 1. The tree

```
downstream/<link>/
  ▸ Add router (usual points)     new_router (config; §6)
  <connection>        Add Connection   (one router)
    status, error     the framework's state leaves
    requests, errors, timeouts, exceptions, late_answers, last_rtt_ms, avg_rtt_ms
    ▸ Run command, ▸ Browse menu   (config; §7)
    <device>          Add Device       (one menu with a filter)
      status, error, diagnostics as above
      <point>         Add Point        (one property)
```

A connection is one router and one API session. A device is one menu
(`/system/resource`, `/interface`, `/ip/dhcp-server/lease`). Its filter
keeps some of the menu's items (`name=ether1`). A point is one property of
those items (`cpu-load`, `rx-byte`): the property of the first item, or an
aggregate of all of them (count, sum, min, max, avg).

## 2. Parameters

### Connection

| Parameter | Default | Meaning |
|---|---|---|
| `host` | | The router's address. |
| `port` | 8729 | 8729: API-SSL. 8728: the plain API. |
| `tls` | true | API-SSL. Off: the plain API. |
| `fingerprint` | | Trust the router's certificate by its SHA-256 (64 hex digits, `:` allowed). |
| `ca_pem` | | Trust the certificates these CAs signed. |
| `server_name` | | The name in the certificate, when it is not `host` (CA checks only). |
| `insecure_skip_verify` | false | Accept any certificate. |
| `insecure_plaintext` | false | Allow the plain API to a router that is not loopback. |
| `user` | | An API user (§8). |
| `password` | | Secret: entered in Add/Edit, kept sealed, never shown. |
| `timeout_ms` | 3000 | Bound on each request. |

Give at most one of `fingerprint`, `ca_pem` and `insecure_skip_verify`. With
`tls` off, none of them, and no `server_name`.

### Device

| Parameter | Default | Meaning |
|---|---|---|
| `menu` | | The menu to print: `/word/word…` (lower-case letters, digits, `-`). |
| `filter` | | One query per line, without `?`: `name=value`, `name` (has it), `-name` (lacks it), `<name=value`, `>name=value`. Every line must hold. |
| `max_items` | 1000 | The most items one print reads (1…10000). |
| `ping` | true | Ping the router with `/system/identity/print`. |
| `ping_s` | 10 | Ping period. |
| `republish_s` | 0 | Publish an unchanged value again after this long. |

### Point

| Parameter | Default | Meaning |
|---|---|---|
| `property` | | The property as `print` names it (`cpu-load`). Empty only for `count`. |
| `aggregate` | `first` | `first` (the first item), `count`, `sum`, `min`, `max`, `avg`. |
| `conv` | `auto` | §3. |
| `scale`, `offset` | 1, 0 | `value × scale + offset` (numbers only). |
| `unit` | | Shown in `~meta.unit`. |
| `poll_s` | 5 | Poll period (0.1…86400 s). |
| `writable` | false | §5. |

The rules across the fields: `sum`, `min`, `max` and `avg` need a numeric
`conv`; `rate_per_s` goes with `first` or `sum`; a writable point has
`aggregate first`, is not `rate_per_s` and has no `.` property.

## 3. Conversions

Every value of the API is text. `conv` says how a point reads it:

| `conv` | Reads | Example |
|---|---|---|
| `auto` | A number, a boolean, a duration with a unit or a clock, else the text. | `3` → 3, `true` → true, `1d2h` → 93600, `ether1` → "ether1" |
| `number` | An integer (up to 2^64) or a decimal. | `54177792` |
| `bool` | `true`/`yes`, `false`/`no`. | `running` |
| `text` | The text. A property the router leaves out (an empty `comment`) is empty text. | `version` |
| `duration_s` | A duration in seconds: `1w2d3h4m5s`, `500ms`, `01:22:53`, `2d01:22:53`. | `uptime` |
| `rate_per_s` | A counter's change per second between two polls. | `rx-byte` with `scale 8`: bit/s |

`rate_per_s` has no value at its first poll. A counter that goes down (a
reboot, a reset) starts again without a value.

## 4. Reads

The link reads each device with one `print` per poll period. The print
names the properties of the device's points (`=.proplist=`) and carries the
filter as queries. So a device of ten points costs one request.

Every request carries a `.tag` that the session never uses twice. An answer
that comes after its request timed out is skipped by its tag and counted in
`late_answers`. It is never taken for the answer of the next request.

## 5. Writes

A writable point sets its property on the one item that the device's filter
keeps. The link first prints the item's `.id`, then sends
`<menu>/set =.id=<id> =<property>=<value>`. A menu of one item without an id
(`/system/identity`) is set without it. The framework then reads the point
back. There is no optimistic update.

A write is refused when the filter keeps no item or more than one. A
boolean is written as `yes`/`no`. A number is written with the point's scale
and offset undone.

> **CAUTION:** A write changes the running router. Before a write test,
> choose a property that cannot cut you off (a `comment`, the identity).
> Never disable an interface that carries your own connection.

## 6. Add router (usual points)

The root action `new_router` (config) adds a connection with the usual
devices and points of a router. It makes no request. The connection starts
stopped and without its password: set the password with Edit, then Start it.

| Device | Menu, filter | Points |
|---|---|---|
| `system` | `/system/resource` | `uptime` (s), `cpu_load` (%), `free_memory`, `total_memory`, `free_hdd_space` (B), `version`, `board_name` |
| `identity` | `/system/identity` | `name` (writable) |
| `routerboard` | `/system/routerboard` | `model`, `serial_number`, `firmware` (at most once a minute) |
| `interfaces` | `/interface`, `running=true` | `running` (count) |
| `dhcp` | `/ip/dhcp-server/lease`, `status=bound` | `bound_leases` (count) |
| `if_<name>` | `/interface`, `name=<name>` | `running`, `disabled`, `rx_bps`, `tx_bps` (bit/s), `rx_bytes`, `tx_bytes` (B), `link_downs` |
| `wireless` | the menu given | `clients` (count) |

Arguments: `name`, `host`, `port` (8729), `tls` (true), `fingerprint`,
`user` (`wyrm`), `interfaces` (comma-separated; `ether1` to `ether5`),
`wireless_menu` (`/interface/wireless/registration-table` for the old
wireless package, `/interface/wifi/registration-table` for the new one;
empty: none), `poll_s` (5).

## 7. Run command and Browse menu

Both are connection actions at level `config`. They act with the link's
credentials, beyond the configured points.

- **Run command** `{command, attributes, queries, max_rows}`: any command of
  the API. `attributes` has one `name=value` per line (a name alone is an
  empty value: `once`). `queries` has one query per line. A command that
  does not end by itself (`/interface/monitor-traffic` without `once`) is
  cancelled at `max_rows` rows or after 55 s, and the answer says `cut`.
- **Browse menu** `{menu, filter, max_rows}`: every item of the menu, with
  every property. Use it to find the properties to read.

The answer is `{rows, truncated, cut, ret}`. A row is the item's properties
with its `.id`. `ret` is what `!done` carried (the id an `add` made). A
`!trap` of the router is the action's error, with the router's message.

## 8. Security

**The user.** Make an API user of its own on the router. Give it the group
`read` for reads alone. Give it a group with `write` only for points you
write. Let it log in only from the broker's address:

```
/user group add name=wyrm-read policy=read,api,!local,!telnet,!ssh,!ftp,!reboot,!write,!policy,!test,!winbox,!password,!web,!sniff,!sensitive,!romon,!rest-api
/user add name=wyrm group=wyrm-read address=<broker address>/32
```

**API-SSL.** The service needs a certificate. Without one, API-SSL offers
anonymous ciphers only, which the link refuses (the error says so):

```
/certificate add name=api common-name=router days-valid=3650
/certificate sign api
/ip service set api-ssl certificate=api disabled=no
/ip service set api disabled=yes
```

**The password from a shell.** `wyr invoke` takes it from stdin, never from
the command line:

```bash
printf '%s\n' "$ROUTER_PASSWORD" | wyr --key admin.key invoke wy/<site>/downstream/<link>/<conn> \
  edit host=192.168.1.20 port=8729 tls=true user=wyrm fingerprint=<hex> --stdin-arg password
```

`edit` takes the whole connection: give every field that is not its default.
A change of `host`, `port`, `tls`, `fingerprint`, `ca_pem` or the other
fields that say where the password goes drops the stored password, so give it
again.

**Trust.** Connect once without `fingerprint`. The connection fails, and its
`error` names the SHA-256 fingerprint the router showed. Compare it with
`/certificate print detail` on the router. Then set `fingerprint` to it.
After that, a certificate with another fingerprint is refused. With a CA of
your own, give `ca_pem` (and `server_name` when the certificate does not
name the host).

**The plain API** (`tls` off, 8728) sends the password in clear text at
login. The link refuses it to a router that is not loopback unless
`insecure_plaintext` is set, and its `status` then says so.

## 9. Errors and quality

| What happens | Effect |
|---|---|
| Connect, TLS or login fails | The connection is `failed` with the reason in `error`; reconnect with backoff. |
| No answer within `timeout_ms` | A device miss: `uncertain/stale`, then `bad/comm_fail`. |
| `!trap` on a print (no such menu, no right) | The device's points are bad with the router's message; the device stays connected. |
| The item lacks the property | That point is bad. |
| `!fatal`, a closed connection, a write that was cut off | The connection opens again. |

## 10. Try it with the simulator

`wyrm-mikrotik-sim` (feature `bin`) is a small hAP on the plain API: user
`wyrm`, password `wyrm-pass`. Its interface counters grow while they run.

```bash
cargo run -p wyrm-link-mikrotik --features bin --bin wyrm-mikrotik-sim -- --listen 127.0.0.1:8728
```

In Studio, use *Add router (usual points)* with host `127.0.0.1`, port
8728 and `tls` off; then Edit the connection, set the password and Start it.

## 11. Measured

On the Raspberry Pi 4 (2026-12-03), against `wyrm-mikrotik-sim`, ten points
in four devices polled every second:

| Build | Binary | RSS of the link process |
|---|---|---|
| armv7 (static glibc) | 11.4 MiB | 11.2 MiB |
| aarch64 (static glibc) | 12.4 MiB | 11.8 MiB |

The same tree ran embedded in `wyrmd` and as an `external` link; both served
the values. An external link fits a small router (a hAP ac² has about 50 MiB
free under RouterOS); the broker itself (40–90 MiB) does not.

## 12. Known limits

- No `/listen` or `follow` subscriptions yet: every value is polled.
- No login for RouterOS before 6.43 (MD5 challenge).
- The filter takes plain queries only (no `?#` stack operations).
- Run against one real router so far (2026-12-04): a hAP ac (RB962UiGS,
  MIPS 74Kc, RouterOS 7.25.2) over API-SSL with an RSA 4096 certificate pinned
  by its fingerprint, from a broker on a Raspberry Pi: `new_router`, every
  device connected, rates in bit/s, `browse`, a `monitor-traffic` stream
  cancelled at `max_rows`. The router's handshake for RSA 4096 takes about 3 s
  on that CPU. A MIPS router cannot run the link itself: RouterOS containers
  are for arm, arm64 and x86 only.
