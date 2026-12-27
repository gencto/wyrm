# ADR 0081 — Brokers and people over Cloudflare Mesh

**Status:** proposed · 2026-12-27, link `cloudflare` built 2026-12-27 (tested against a simulated API, never yet with a real account). Follows ADR 0080 (the tunnel) and ADR 0007/0015 (peer brokers over QUIC).

## Context

The owner asked for free network solutions of Cloudflare before more ways to publish data. The tunnel of ADR 0080 leads one public name to one gateway, needs a domain, and lets Cloudflare read what passes. It does not connect brokers: an upstream site still needs an address that the plant can reach.

[Cloudflare Mesh](https://developers.cloudflare.com/mesh/) (the former WARP Connector) is a private network through Cloudflare: each node and each person's device gets an address of its own (`100.96.0.0/12` by default), and any of them can open TCP, UDP and ICMP to any other. Everyone connects **out**, so NAT and 4G are no obstacle. A node can also lead to the network behind it. The free plan takes 50 nodes and 50 people.

What passes is our own TLS: brokers speak QUIC with mTLS, Studio and the other clients TLS with the site's CA pinned. Cloudflare sees who talks to whom and how much, not what.

## Decision

1. **Mesh is a network, not a transport of WYRM.** Nothing in the broker knows of it. A peer or gateway is reached at its Mesh address as at any other, with the same certificates and the same rules. `tls_names` names the address, and `gateway.tls: "site_ca"` takes it up by itself.
2. **The link `cloudflare` keeps the account's side.** A second device kind, `mesh_node`, beside `tunnel` (the first kind, so devices kept before need no change), with the same points. Actions:
   - connection: `create_mesh_node {name}`, `list_mesh_nodes`;
   - node: `connector_token`, `read_routes`, `open_route {network, comment}`, `close_route {network}`.
3. **A route is a private IPv4 network only**, at most a /8 inside the three private blocks. A public one or `0.0.0.0/0` would pull the traffic of everyone in the Mesh to this plant. A network that leads elsewhere is not taken over: Cloudflare refuses it, and a node's `close_route` touches its own routes only.
4. **The link does not run or configure Cloudflare's client.** The person starts it with the token, as `cloudflared` in ADR 0080. It needs root and takes over routes and DNS of its host; a link process has neither the rights nor the business.
5. **The link does not change settings of the account** (enrolment, device profile, proxy). They hold for everyone in the organisation. The dashboard's own wizard sets them; the guide says which.

## Rejected

- **Zenoh through `cloudflared`.** Its private networks are opened from a person's device towards the site, never from the site, and each side would need the client anyway.
- **An own relay (rendezvous, TURN) for brokers.** A service to run and pay for, for what Mesh gives.
- **A Mesh address as a point.** Cloudflare's API tells it to a person's log-in, not to an API token. The guide says where the host shows it.

## Consequences

- Everyone enrolled in the organisation reaches every node and every network behind it, unless a Gateway network policy says otherwise. Our own ports still ask for a certificate or a log-in; a PLC behind a route asks for nothing.
- Without Cloudflare the sites do not reach each other. Each broker goes on alone, as with any broken peer link.
- All traffic goes through Cloudflare, also between two hosts of one room. Hosts of one network use their local addresses.
- Nodes run on Debian, Ubuntu, RHEL and Fedora (amd64, arm64) or as a container. Our OpenWrt board images and armv7 cannot be one; another host of the plant can, with a route.
- Mesh is a beta of Cloudflare.
- Threats: T18 in `docs/security/threats.md`.

## Open

- Two sites behind two mobile networks, and days instead of minutes: one node was at home in what follows.

## Tried on 2026-12-28

Two `wyrmd` of one build, each in the network of a `cloudflare/mesh` container: the upper on a Raspberry Pi 4, the lower on a Mac, both in one home network (Wi-Fi). Enrolment on 7450 and the peer connection on 7449 went over the Mesh addresses with no change of the broker; `gateway.tls: "site_ca"` took the address up by itself.

- Interface MTU 1300; QUIC held.
- `ping` 31–37 ms on average, none of 35 lost; to the same Pi in the local network 24 ms on average (5 pings).
- 1000 points at 1 Hz read from above for 11 s: every point gave the same count, none missing.
- `wyr bench list` of a small node of the lower site: p50 45 ms, p95 133 ms, p99 209 ms (100 times).
- The lower node taken off the Mesh for 16 s: values stopped above, the lower broker ran on, and they were back 4 s after the node was.

Then the Mac moved to a phone's 4G, the Pi stayed at home with no port open. The Mesh and the peer connection came back by themselves. A client on the Mac used the gateway on the Pi over the Mesh, so a value of the lower site went Mac → Pi → Mac:

| | home Wi-Fi | 4G |
|---|---|---|
| `ping` to the Pi, average | 31–37 ms | 183–374 ms |
| new TLS connection and `/api/info`, p50 / max | 410 / 431 ms | 934 / 989 ms |
| `meta` of the upper site | 81 / 117 ms | 171 / 228 ms |
| `meta` of the lower site | 170 / 351 ms | 361 / 526 ms |
| `set` on the lower site | 168 / 285 ms | 396 / 523 ms |
| age of a value, p50 / p95 / max | 0.19 / 0.37 / 0.42 s | 0.37 / 0.65 / 0.90 s |

1000 points at 1 Hz for 25 s came whole in both: every point 25–26 times at home and 26–27 on 4G, the longest silence 0.9 s.

## Amendment 2026-12-27 — access for a limited time

An engineer needs a PLC with the vendor's program for two hours, not a plant network for good. `open_access {address, minutes}` on a tunnel or a Mesh node leads **one private IPv4 address** to it for 5 minutes to a day and closes the way by itself. `close_access` ends it earlier. The point `open_access` says what is open and until when, so the history and an alarm have it.

- **The end is kept at Cloudflare**, in the route's comment (`WYRM access until 2026-12-27T10:00:00Z`), not in a store of the link. It outlives a restart, people read it in the dashboard, and every WYRM link of the account closes what is due, not only the one that opened it. Each looks at the start of its connection and every 30 s.
- **Only routes with this mark are ever closed.** A route without an end is refused by `open_access`, one with an end by `open_route`. Somebody who changes the comment in the dashboard keeps the route.
- **The end needs a running link.** With every WYRM link of the account stopped, the way stays open until one is back. A site whose host is off cannot be reached meanwhile either.
- What a closed route does to a connection that is already open is not in Cloudflare's documentation, and not tried.
- The person's device needs the Cloudflare One Client, and its split tunnels must send the address there.

Rejected: Access or Gateway policies made by the link (they hold for the whole organisation, and a mistake there opens or closes more than one address); a timer in the link's memory (a restart would leave the way open).
