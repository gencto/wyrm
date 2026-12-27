# Cloudflare Tunnel

Reach the gateway of a plant by a public name, without a public address and
without an open port. `cloudflared` on the gateway's host connects out to
Cloudflare; Cloudflare hands it the requests for the name. The link
`cloudflare` sets this up and shows the state of the tunnels as points.
Decisions and limits: [ADR 0080](adr/0080-gateway-behind-a-tunnel.md).

**Read this first.** TLS ends at Cloudflare: Cloudflare can read the
passwords, session tokens and values that go through the tunnel. If that is
not acceptable, use a VPN. The link and the gateway's side are tested against
simulators, not yet with a real account.

You need a domain on Cloudflare and a host that can reach the internet on
port 7844 (UDP, or TCP).

## 1. Which clients work

Access is a log-in page of Cloudflare in front of the name.

| client | how it passes Access |
|---|---|
| a browser (published views) | the person logs in at Access |
| Studio, `wyr probe`, `wyrm-mcp`, `wyrm-agent`, the Claude Desktop extension | a service token (section 3) |
| Claude's cloud connector (`/mcp`) | it cannot: its paths are let past Access (section 4) |

Without Access (`without_access: true`) every client works, and anyone on the
internet reaches the gateway's log-in. Then use long passwords or company
sign-in with a second factor ([operations.md](operations.md), "Company
sign-in"), and `gateway.devices.step_up: "config"`.

## 2. Open the gateway's listener

With Access: in the Zero Trust dashboard make a *self-hosted* application for
the public name, with a policy that says who may pass. Copy its **AUD tag**.
Then in `wyrmd.json5`:

```json5
gateway: {
  listen: "0.0.0.0:8445", tls: "site_ca",
  tunnel: {
    hostname: "plant.example.com",
    access: {
      team_url: "https://acme.cloudflareaccess.com",
      audiences: ["<AUD tag>"],
    },
  },
}
```

Without Access: `tunnel: { hostname: "plant.example.com", without_access: true }`.

| field | default | meaning |
|---|---|---|
| `listen` | `127.0.0.1:8446` | plain HTTP for `cloudflared`; a loopback address only |
| `hostname` | | the public name |
| `access.team_url` | | `https://<team>.cloudflareaccess.com` |
| `access.audiences` | | AUD tags that may pass, 1 to 8 |
| `access.mcp_without_access` | `false` | let Claude's cloud connector past Access (section 4) |
| `without_access` | `false` | needed when `access` is absent |

Restart `wyrmd`. The gateway checks the signed assertion of Access on every
request itself, so an Access application deleted by mistake closes the way in
instead of opening it. The first admin of a new board cannot be made through
the tunnel.

## 3. Let programs through Access: a service token

1. In the Zero Trust dashboard open *Access controls ▸ Service credentials ▸
   Service Tokens* and make a token, one for each person or program.
   Cloudflare shows the client ID and the client secret; the secret only once.
2. Add a policy with the action **Service Auth** to the application of the
   public name, and include that token. An *Allow* policy does not take one.
3. Give it to the program:

| program | where |
|---|---|
| Studio | the log-in page asks for it when Access answers in the gateway's place |
| `wyr probe`, `wyrm-mcp`, `wyrm-agent` | `WYR_ACCESS_ID` and `WYR_ACCESS_SECRET` in the environment |
| Claude Desktop extension | *Cloudflare Access client ID* and *client secret* in its settings |

The token opens the door only. Each person still logs in at the gateway with
their own account. It is sent over `https` to the gateway's own address and
nowhere else. Studio keeps it in a file that only its user can read, not in
its settings. A company sign-in opens in the browser, and there the person
passes Access's own page.

A token expires, after a year unless you chose otherwise. Renew it in the
dashboard, or make a new one and enter it again. To shut one computer out,
delete its token.

## 4. Claude's cloud connector

Anthropic's servers call the connector, and they cannot send a service token.
Let the paths they call past Access, at both ends:

1. In `wyrmd.json5` set `mcp_without_access: true` inside `tunnel.access`, and
   turn the connector on with the public name ([claude.md](claude.md)):

   ```json5
   mcp: { public_url: "https://plant.example.com" },
   ```
2. In the Zero Trust dashboard make a second *self-hosted* application on the
   same name for these paths alone, with one policy: action **Bypass**,
   include *Everyone*. The more specific path wins over the first application.
   If one application does not take them all, make another.

   ```
   /.well-known/oauth-protected-resource
   /.well-known/oauth-protected-resource/mcp
   /.well-known/oauth-authorization-server
   /oauth/register
   /oauth/token
   /mcp
   ```

Do not add `/oauth/authorize` or a pattern such as `/oauth/*`: that is the
sign-in page. It opens in your browser and stays behind Access. Do not turn on
Cloudflare's *Managed OAuth* for the name either: the gateway has an OAuth
server of its own.

`/mcp` answers only to a token that the gateway gave after a sign-in, and
`/oauth/token` only to a code from it. The gateway lets exactly these six
paths through; every other one still needs Access.

## 5. Publish it with the link

Make an API token in the dashboard (*My Profile ▸ API Tokens*), limited to one
account and one zone, with:

- Account ▸ Cloudflare Tunnel ▸ Edit
- Zone ▸ DNS ▸ Edit

Install the package `cloudflare` (`wyr link pack links/cloudflare`, or from
the official repository once it is released; [links.md](links.md)) and:

1. *Add connection* with the account ID and the token. The token is sealed and
   never shown again.
2. On the connection run *Publish gateway* with the public name and the zone
   ID. It makes a tunnel `wyrm-<name>`, its route to `http://127.0.0.1:8446`
   and the DNS record. The tunnel appears as a device.
3. On the device run *Show connector token*.

On the gateway's host install `cloudflared` from Cloudflare (packages for
amd64, x86, ARM and ARM64) and start it as a service with that token:

```sh
sudo cloudflared service install <token>
```

The token lets its holder take the requests of the tunnel, so keep it out of
notes and tickets. To replace it, refresh the token in the dashboard.

*Publish gateway* can be run again: it keeps what is there and finishes what
was cut. It refuses a name that has another DNS record and a tunnel that has
other routes, and changes neither.

## 6. The tree

```
downstream/<link>/
  <connection>              Add Connection   (one account)
    ▸ Publish gateway, ▸ List tunnels        (config)
    <device>                Add Device       (one tunnel)
      ▸ Show connector token (config), ▸ Read routes (read)
      ▸ Create points (config)   adds the folder `tunnel` with every point
      <point>               Add Point
```

| connection | default | meaning |
|---|---|---|
| `account_id` | | 32 hex digits |
| `api_token` | | secret |
| `api_url` | Cloudflare's | `https` only, or this host (the simulator) |
| `timeout_ms` | 10000 | of one request |

A device has `tunnel_id` and `ping_s` (60). A point has `field` and `poll_s`
(30, at least 10):

| `field` | value |
|---|---|
| `tunnel_status` | `inactive` (nothing runs it), `degraded`, `healthy`, `down` |
| `connections` | open connections of the connector, 4 when healthy |
| `locations` | the Cloudflare locations they end at |
| `connected_since` | time in UTC, empty without a connection |
| `origin_ip` | the public address `cloudflared` comes from |
| `connector_version` | the version of `cloudflared` |

An alarm on `tunnel_status` ([alarm.md](alarm.md)) says when the way in is
gone. A poll of a tunnel takes at most two requests, whatever its points: one
for the tunnel, one for its connections (`connections`, `locations`,
`origin_ip`, `connector_version`); Cloudflare allows an API token 1200 requests
in 5 minutes.

## 7. When it does not work

| what you see | why |
|---|---|
| `403` `access_required` | no assertion of Access: no application for this name, another AUD tag, or a path let past Access at Cloudflare and not here |
| Studio asks for a service token, or a program says `Cloudflare Access is in front of this gateway` | give it one (section 3) |
| `Cloudflare Access refused the service token` | it expired, was mistyped, or the application has no *Service Auth* policy with it |
| Claude cannot connect, and `/mcp` shows a log-in page of Cloudflare | the *Bypass* application of section 4 is missing or has another path |
| `503` `access_unreachable` | the gateway cannot read `<team_url>/cdn-cgi/access/certs`: DNS, firewall or a wrong team |
| `403` `setup_local_only` | make the first admin on the plant network |
| Cloudflare's error 502 | `cloudflared` runs, and nothing listens on the port: is `gateway.tunnel` set |
| Cloudflare's error 1033 | the tunnel has no connector: start `cloudflared` |
| the connection's `HTTP 403` | the API token's rights, its account or zone |

People's own addresses are in the audit (` via=tunnel` at the end) and in the
log-in limit.

## 8. End it

Stop `cloudflared` or take `gateway.tunnel` out of `wyrmd.json5`: either
closes the way in at once (the second with a restart). Then delete the DNS
record, the tunnel and the API token in the dashboard. Removing the device or
the link in WYRM changes nothing at Cloudflare.

## 9. Try it without an account

```sh
cargo run -p wyrm-link-cloudflare --features bin --bin wyrm-cloudflare-sim
```

It prints an account ID, a zone ID, a token and a URL for `api_url`. No
request gets through it: only the API is simulated.
