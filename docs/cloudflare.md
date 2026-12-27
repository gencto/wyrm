# Cloudflare Tunnel and Mesh

Two ways to reach a plant without a public address and without an open port.
The link `cloudflare` sets up both and shows their state as points.

| | Tunnel (sections 1 to 5) | Mesh (section 6) |
|---|---|---|
| what for | the gateway on a public name | brokers with each other, people with a plant |
| who gets in | anyone who passes Access | devices enrolled in your organisation |
| needs a program at the client | no | yes, the Cloudflare One Client |
| Cloudflare can read what passes | **yes** | no: WYRM's own TLS goes through it |
| needs a domain | yes | none named in Cloudflare's documentation |


Reach the gateway of a plant by a public name, without a public address and
without an open port. `cloudflared` on the gateway's host connects out to
Cloudflare; Cloudflare hands it the requests for the name. Decisions and
limits: [ADR 0080](adr/0080-gateway-behind-a-tunnel.md).

**Read this first.** TLS ends at Cloudflare: Cloudflare can read the
passwords, session tokens and values that go through the tunnel. If that is
not acceptable, use Mesh (section 6) or a VPN. The link and the gateway's side are tested against
simulators, and on 2026-12-27 with a real account, a real `cloudflared`, and Studio and
`wyr` through Access with a service token, Claude's connector (section 4) too.
Two brokers ran over a real Mesh (section 6) on 2026-12-28.

For the tunnel you need a domain on Cloudflare and a host that can reach the internet on
port 7844 (UDP, or TCP). The zone needs a certificate at Cloudflare for the name: *SSL/TLS ▸
Edge Certificates ▸ Universal SSL* covers the domain and one level below it
(`plant.example.com`, not `a.plant.example.com`).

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

### People sign in with Cloudflare too

Access can be the OpenID Connect provider of the gateway's company sign-in
([operations.md](operations.md), "Company sign-in"). The person then proves who
they are once: Access keeps that sign-in in the browser, and the return to the
gateway passes the application on the public name without another question.

1. Give the *self-hosted* application on the public name a second policy: action
   *Allow*, with the people who may sign in. The browser comes back through this
   name, and a *Service Auth* policy lets no person through.
2. Make a *SaaS* application of the kind *OIDC* with the same *Allow* policy.
   Turn PKCE and refresh tokens on, take the scopes `openid`, `email` and
   `profile` (`groups` too when your identity provider sends them), and add the
   redirect URL `https://<public name>/api/sso/access/callback`.
3. Add the method:

   ```json5
   gateway: {
     public_url: "https://plant.example.com",
     sign_in: { methods: [
       { id: "access", kind: "oidc", label: "Cloudflare",
         issuer: "https://<team>.cloudflareaccess.com/cdn-cgi/access/sso/oidc/<client id>",
         client_id: "<client id>", client_secret_file: "/etc/wyrm/access.secret",
         scopes: ["openid", "email", "profile"], name_claim: "email" },
     ] },
   }
   ```

The user's name is the part of the address before `@`. A one-time code by e-mail
gives no groups, so a new person has no role: they ask for access, and an
administrator gives one. A new OIDC application answers after a minute or so;
until then its discovery address says `invalid_client`. Studio still needs the
service token of section 3 for its own requests.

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

A new application reaches all of Cloudflare after a minute or so. Until then
some of the paths still answer with the log-in page, now and then: wait before
you add the connector in Claude.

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

## 6. Connect sites and people with Mesh

Every host and laptop in a Cloudflare Mesh has an address of its own
(`100.96.0.0/12`) and reaches the others by it, also behind NAT and 4G. The
free plan takes 50 nodes and 50 people. Mesh is a beta of Cloudflare.
Decisions and limits: [ADR 0081](adr/0081-brokers-over-cloudflare-mesh.md).

**Before you start.** A node needs Debian 12+, Ubuntu 22.04+, RHEL 9+ or
Fedora 43+ on amd64 or arm64, or a container; not an OpenWrt board image. Its
client takes over the host's DNS and clashes with Tailscale, WireGuard or a
DNS server on the same host. Everyone enrolled in your organisation reaches
every node, so set a Gateway network policy when not all of them may.

1. In the Cloudflare dashboard open *Networking ▸ Mesh* once and follow its
   wizard. For an account that has Zero Trust already, check by hand that
   devices get a unique address, that Cloudflare One traffic may reach
   enrolled devices, that the proxy is on for TCP **and UDP**, and that
   `100.96.0.0/12` goes through the client (split tunnels).
2. Give the link's API token these rights besides Cloudflare Tunnel:
   Account ▸ Cloudflare One Connectors ▸ Edit and Account ▸ Cloudflare One
   Networks ▸ Edit.
3. On the connection run *Create mesh node* with a name for each host. It
   appears as a device. On the device run *Show connector token*.
4. On the host install the package `cloudflare-mesh` from Cloudflare
   ([steps](https://developers.cloudflare.com/mesh/guides/run-mesh-on-linux/)) and start it:

   ```sh
   sudo warp-cli --accept-tos connector new <token> && sudo warp-cli --accept-tos connect
   ip -4 addr show CloudflareWARP     # the host's address in the Mesh
   ```

**Take the smallest network in the split tunnels.** `100.96.0.0/12` ends at
`100.111.255.255`. Some providers have their DNS in it (`100.100.0.1`), and
Tailscale its own (`100.100.100.100`): with the whole range in the profile those
names stop resolving. Our nodes got addresses in `100.96.0.0/16`, and a profile
in Include mode with that network alone was enough.

**In a container** the host keeps its DNS and routes, also beside Tailscale, and
a distribution without a package can be a node (Ubuntu 26.10 could not install
`cloudflare-mesh`). The image is `cloudflare/mesh`, with `NET_ADMIN`, `NET_RAW`,
`/dev/net/tun` and the token in `MESH_NODE_TOKEN`. Only the container is in the
Mesh, so the broker shares its network:
`--network container:<the node>` in Docker and Podman.

**Two brokers.** On the upper broker (say `100.96.0.7`) in `wyrmd.json5`:

```json5
tls_names: ["127.0.0.1", "localhost", "100.96.0.7"],   // and the names it had
peers: { listen: "quic/0.0.0.0:7449", enroll: "quic/0.0.0.0:7450" },
```

On the lower one *Add Upstream Connection* with the URL
`quic/100.96.0.7:7450`, as in [broker.md](broker.md), "Two brokers". Nothing
else differs from a local network.

**Studio** on a laptop with the Cloudflare One Client opens
`https://100.96.0.7:8445`. With `gateway.tls: "site_ca"` the certificate takes
the new address by itself within half a minute; with a certificate of your own
it must name it. Search in the network does not find the broker there: type
the address, and compare the code Studio shows (`wyrmd ca fingerprint` on the host).

**A network behind a node.** *Open route* on the node with a private IPv4
network (`192.168.10.0/24`) or one address (`192.168.10.5`) lets everyone in the
Mesh reach the devices of the plant. A PLC asks nobody for a password, so give
the smallest network that does, and *Close route* when it is done. The node's
host must forward (`net.ipv4.ip_forward = 1`), the plant's router needs a route
for `100.96.0.0/12` to it unless the node is the router, and the network must be in
the split tunnels of the clients. Two sites with the same network cannot both
be led there.

## 7. Open the way to one device for a while

For a vendor's program (a PLC, a drive, a panel) that must reach the device
itself. It works through a tunnel or a Mesh node, whose host must reach the
device.

Once, in the Cloudflare dashboard: the engineer is enrolled and has the
Cloudflare One Client, the proxy is on for TCP and UDP, and the split tunnels
send the plant's addresses to the client. They lead nowhere until a way is
open. The API token needs Account ▸ Cloudflare One Networks ▸ Edit.

1. On the device (tunnel or node) run *Open access* with the address
   (`192.168.10.5`) and the minutes, 5 to 1440.
2. The engineer connects to that address as on the plant network.
3. The way closes at the end of the time, at most half a minute later. *Open
   access* again sets a new end from now, *Close access* ends it at once.

The point `open_access` shows what is open and until when; the audit has who
opened it. While it is open, everyone enrolled in your organisation can reach
the address, unless a Gateway network policy says who may.

The end stands in the route's comment in the dashboard (`WYRM access until
…`). Change that comment and WYRM no longer closes the route. WYRM closes it
only while a link `cloudflare` of this account runs: do not stop the link or
remove the connection while a way is open.

## 8. The tree

```
downstream/<link>/
  <connection>              Add Connection   (one account)
    ▸ Publish gateway, ▸ List tunnels        (config)
    ▸ Create mesh node, ▸ List mesh nodes    (config)
    <device>                Add Tunnel, or Add Mesh node
      ▸ Show connector token (config), ▸ Read routes (read)
      ▸ Open access, ▸ Close access (config) one address for a while
      ▸ Open route, ▸ Close route (config)   a Mesh node's
      ▸ Create points (config)   adds the folder `tunnel` with every point
      <point>               Add Point
```

| connection | default | meaning |
|---|---|---|
| `account_id` | | 32 hex digits |
| `api_token` | | secret |
| `api_url` | Cloudflare's | `https` only, or this host (the simulator) |
| `timeout_ms` | 10000 | of one request |

A tunnel has `tunnel_id`, a Mesh node `node_id`, and both `ping_s` (60). A point has `field` and `poll_s`
(30, at least 10):

| `field` | value |
|---|---|
| `tunnel_status` | `inactive` (nothing runs it), `degraded`, `healthy`, `down` |
| `connections` | open connections of the connector, 4 when healthy |
| `locations` | the Cloudflare locations they end at |
| `connected_since` | time in UTC, empty without a connection |
| `origin_ip` | the public address `cloudflared` or the node comes from |
| `connector_version` | the version of `cloudflared` or of the node's client |
| `open_access` | addresses open for a while, each with its end; empty when none is |

An alarm on `tunnel_status` ([alarm.md](alarm.md)) says when the way in is
gone. A poll of a tunnel takes at most three requests, whatever its points: one
for the tunnel, one for its connections (`connections`, `locations`,
`origin_ip`, `connector_version`), one for `open_access`; Cloudflare allows an API token 1200 requests
in 5 minutes.

## 9. When it does not work

| what you see | why |
|---|---|
| `403` `access_required` | no assertion of Access: no application for this name, another AUD tag, or a path let past Access at Cloudflare and not here |
| Studio asks for a service token, or a program says `Cloudflare Access is in front of this gateway` | give it one (section 3) |
| `Cloudflare Access refused the service token` | it expired, was mistyped, or the application has no *Service Auth* policy with it |
| Claude cannot connect, and `/mcp` shows a log-in page of Cloudflare | the *Bypass* application of section 4 is missing or has another path |
| `503` `access_unreachable` | the gateway cannot read `<team_url>/cdn-cgi/access/certs`: DNS, firewall or a wrong team |
| `403` `setup_local_only` | make the first admin on the plant network |
| the TLS handshake fails while the tunnel is `healthy` | Cloudflare has no certificate for the name: Universal SSL is off in the zone, not issued yet, or the name is more than one level below the domain |
| Cloudflare's error 502 | `cloudflared` runs, and nothing listens on the port: is `gateway.tunnel` set |
| Cloudflare's error 1033 | the tunnel has no connector: start `cloudflared` |
| a Mesh node is `healthy` and its address does not answer | the settings of section 6 step 1, UDP in the proxy, or the host's firewall |
| a peer over Mesh fails with a certificate error | the address is not in `tls_names` of the upper broker, or the account decrypts TLS (Gateway): exclude these addresses |
| the connection's `HTTP 403` | the API token's rights, its account or zone |

People's own addresses are in the audit (` via=tunnel` at the end) and in the
log-in limit.

## 10. End it

Stop `cloudflared` or take `gateway.tunnel` out of `wyrmd.json5`: either
closes the tunnel at once (the second with a restart). A Mesh node ends with
`sudo warp-cli registration delete` on its host. Then delete the DNS
record, the tunnel or node and the API token in the dashboard. Removing the device or
the link in WYRM changes nothing at Cloudflare.

## 9. Try it without an account

```sh
cargo run -p wyrm-link-cloudflare --features bin --bin wyrm-cloudflare-sim
```

It prints an account ID, a zone ID, a token and a URL for `api_url`. No
request gets through it: only the API is simulated.
