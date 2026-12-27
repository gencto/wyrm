# ADR 0080 — The gateway behind a tunnel

**Status:** proposed · 2026-12-25, gateway and link `cloudflare` built 2026-12-25 (tested against a team of Cloudflare Access and a Cloudflare API simulated in the test process, never yet with a real account); amendment 2026-12-26 (clients pass Access). Touches ADR 0009 (gateway trust), ADR 0050 (device keys, `/api/info`), ADR 0051 (setup code), ADR 0060 (company sign-in), ADR 0078 (addresses named by a known server).

## Context

A plant without a public address, or behind a provider's NAT, can be reached from outside through Cloudflare Tunnel: `cloudflared` on the gateway's host opens connections **out** to Cloudflare, and Cloudflare hands it the requests for a public name. No port is opened.

The gateway can be put behind it today (`cloudflared` takes `https://127.0.0.1:8445` as its origin), and four things are then wrong:

1. **Address.** Every person comes from `127.0.0.1`. The log-in limiter counts the whole internet as one address: one guesser locks everybody out, the plant network included. The audit names nobody.
2. **Exposure.** The log-in page is open to the internet. Nothing in the gateway can tell a request that came through Cloudflare from one of the plant network, so nothing can be asked of the first only.
3. **Setup.** `POST /api/setup` (ADR 0051 §3) of a new board would be open to the internet too.
4. **Names.** A device key signs for an origin (ADR 0050), and the public name is none of the certificate's names. `/api/info` tells a CA and names that are not those of the certificate the client sees.

TLS ends at Cloudflare. That cannot be changed by us, and it is the price of this way in: **Cloudflare can read passwords, session tokens and values that go through the tunnel.** Whoever cannot accept that uses a VPN.

## Decision

### 1. A listener of its own

`gateway.tunnel` opens a second listener: plain HTTP, **a loopback address only** (default `127.0.0.1:8446`), the same routes. What comes in there is a request of the tunnel. The socket decides that, never a header. Without the section there is no such listener and nothing changes.

```json5
gateway: {
  listen: "0.0.0.0:8445", tls: "site_ca",
  tunnel: {
    hostname: "plant.example.com",
    access: { team_url: "https://acme.cloudflareaccess.com", audiences: ["<AUD tag>"] },
  },
}
```

Plain HTTP because it never leaves the host. A listener that cannot be bound stops the gateway's start, as the first one does.

### 2. Cloudflare Access, checked by the gateway

With `access`, **every** request of the tunnel's listener needs a valid `Cf-Access-Jwt-Assertion`, before any route is looked at: signed (RS256 or ES256) with a key the team publishes, `iss` = the team, one of `audiences` in `aud`, `exp` (required) and `nbf` with 60 s of clock skew. Otherwise `403` `access_required`.

We check it although Cloudflare does so already: an Access application that is deleted or set to the wrong name leaves the tunnel open, and nobody notices. Then the gateway refuses.

The assertion only opens the door. It names a person, and the gateway makes nothing of that: people log in as before. Access as a sign-in method already works as an OIDC method of ADR 0060.

The keys are read from `<team_url>/cdn-cgi/access/certs`, kept one hour, read again for an unknown `kid`, at most every 10 s, one read at a time. When they cannot be read, the last ones hold for 24 hours, then `503` `access_unreachable`.

Leaving `access` out is refused at start unless `without_access: true` stands there. That is for clients that cannot pass Access (below).

### 3. The client's address

On this listener the address is `Cf-Connecting-IP`, when there is exactly one and it is an address that is not loopback; else the connection's own. `X-Forwarded-For` is never read. The audit adds ` via=tunnel`.

A process on the gateway's host could write that header too. So, as for a viewer server (ADR 0078 §3), all the tunnel's addresses together have a bound of their own (× 32). The plant network's listener has none of this: there the header means nothing, and a flood through the tunnel uses up nobody's limit there. Many guessers together can use up the tunnel's bound: then nobody logs in through the tunnel until the window is over, and sessions that are open go on. `access` keeps strangers from getting that far.

### 4. What the tunnel does not do

- `POST /api/setup` answers `403` `setup_local_only`: the first admin is made on the plant network.
- `GET /api/info` leaves out `ca`, `ca_fp`, `names`, `setup` and `setup_proof`, and tells `tls: true`.
- A device key may sign for `https://<hostname>`, also where `gateway.devices.origins` lists others.

### 5. The link `cloudflare`

A driver-framework link: connection = account (API token as a sealed secret), device = tunnel, points = its state (read only). `publish_gateway` (config) makes the tunnel, its one route and the DNS record.

- **It publishes this host's loopback only.** The action takes a port, not a URL: with a URL, `config` on a link would mean putting any machine of the plant network on the internet.
- **It never changes what it did not make.** A name with another DNS record, a tunnel with other routes or one run from a local file is refused before anything is made. What is there as wanted is kept, so a run that was cut is finished by the next.
- **The DNS record comes last**, so the name leads nowhere until all else is there.
- **The connector's token is shown, not kept.** `connector_token` (config) asks Cloudflare for it each time. It is in no point, log or audit (the audit has a hash of the arguments only).
- **The link never runs `cloudflared`.** It is a service of its own: a broker that starts and updates a foreign binary would answer for its updates, and the tunnel would end with each restart of the link.

It ships as a package (ADR 0073); a place in the feature set `full` is a decision of its own.

## What passes Access, and what does not

| client | through Access | without Access |
|---|---|---|
| a browser (a published view, OAuth pages) | yes, after the team's log-in | yes |
| Studio, `wyr`, `wyrm-mcp`, `wyrm-agent` | yes, with a service token (amendment 2026-12-26) | yes |
| Claude's cloud connector (`/mcp`) | **no**; its paths can be let past (amendment 2026-12-26) | yes |

With `without_access: true` the gateway's own log-in is what stands against the internet: the limiter, `gateway.devices.step_up`, and company sign-in with a second factor.

## Rejected

- **Trusting `Cf-Connecting-IP` on the one listener, from loopback.** A viewer server on the same host comes from loopback as well, and nothing could be asked of the internet alone.
- **A shared secret header set by `cloudflared`.** One more secret to keep, and it says no more than the socket.
- **`noTLSVerify` to port 8445.** It works and has all four faults above.
- **Access people as gateway users.** ADR 0060 does that with an OIDC method, with roles from groups.

## Consequences

- An open WebSocket outlives the assertion it was opened with. It ends with its session, as elsewhere; ending a person at Access alone does not end their session at the gateway.
- The Zenoh ports are not in the tunnel: brokers still reach each other over QUIC (ADR 0007).
- Threats: T17 in `docs/security/threats.md`.

## Open

- Claude's cloud connector past Access on a real account, a browser through Access's own log-in page, and a session of days. Run on a real account on 2026-12-27: what the link asks of the API (`links/cloudflare/tests/live.rs`), `cloudflared` 2026.12.2 on a Raspberry Pi 4 with a broker's tunnel, and `wyr` and Studio through Access with a service token. That run found two faults, both corrected: `wyr` took the page of Access for a wrong password, and Studio's WebSocket went without the token at an address without a port.

## Amendment 2026-12-26 — clients pass Access

**Service tokens.** A program shows Access a service token: `CF-Access-Client-Id` and `CF-Access-Client-Secret` on every request, the WebSocket's upgrade included. Access lets it through under a *Service Auth* policy and the gateway gets the usual signed assertion, so §2 stays as it is. The token opens the door; who somebody is, the gateway asks as before.

- `wyrm-gateway-client` (`access.rs`) for `wyr probe`, `wyrm-mcp` and `wyrm-agent`: `WYR_ACCESS_ID` and `WYR_ACCESS_SECRET`, never an argument. The Claude Desktop extension has two settings for them.
- Studio (`business/lib/wyrm/access_token.dart`): the log-in page's probe tells Access's answer from the gateway's (a redirect to `/cdn-cgi/access/`, or a refusal by Cloudflare without the CBOR of ours) and asks for the token. It is kept per gateway in a file only the person can read, as Studio's other keys are, and never in the state or the settings. A preview window gets it with the session.
- It is sent over `https` to its own origin only, and a request that carries it follows no redirect: Dart's client would take the headers along.

**Claude's cloud connector** cannot send headers of our choosing. `access.mcp_without_access: true` (off by default, refused without `gateway.mcp`) lets exactly what Anthropic's servers call through without an assertion: the three metadata documents, `/oauth/register`, `/oauth/token` and `/mcp`. Each checks what it needs itself (a bearer per request, a single-use code with PKCE). `/oauth/authorize` and the company sign-in pages stay behind Access, since the person opens them in a browser: so nobody gets a token without passing Access once. The same paths need a *Bypass* application at Cloudflare.

Rejected: a list of open paths in the configuration (one wrong entry opens `/api/login`); Cloudflare's *Managed OAuth*, which would stand in for the gateway's own OAuth server and does not know its users.

## Amendment 2026-12-27 — one broker, two addresses

Owner decision: in Studio a broker is one card, and Studio picks the local address or Cloudflare by itself, with one device key for both.

**The gateway tells its second address.** `GET /api/me` of a person's session carries `tunnel: "https://<gateway.tunnel.hostname>"`, and with TLS on `ca_fp`, the code of the CA of its certificate. `/api/info` does not: whoever finds a gateway on a network has no use for its public name before a log-in, and an unauthenticated answer must not make Studio send a password to a name it did not know.

**Studio joins them after a log-in.** It learns the tunnel's address only from a logged-in session at an address it already holds for that broker, and takes only one `https` origin without credentials in it. A session that came through the tunnel adds no local address. The records of the broker (the CA pin, the device key, the Access token, the recent list) are kept under its main address; those made earlier at the tunnel's address move there once the address is proven.

**The proof.** A gateway may name an address that is another's, by mistake too. So Studio shows the session just opened on the main address to the tunnel's address: the same gateway knows it, and answers `/api/me` with the same user, the same site, that address, and the `ca_fp` of the CA Studio pinned for the main address. The session alone is no proof: a gateway in between that was given the password can log in at the other broker itself and pass that session on. It cannot have the other broker's CA pinned for its own address, since its certificate does not chain to it. An address without a pinned CA, and a gateway that tells no `ca_fp`, prove nothing. Until then the tunnel's address is only one more way to this broker: nothing kept under that address moves, and typing it picks no other card. The proof is asked for at a log-in on the main address until it is given (two requests, 2 s each at most), and then kept with the broker.

**Device keys.** The signed message names an origin. A gateway with a tunnel accepts its main origins and the tunnel's for the same device record, so a key made at home signs through Cloudflare. A key is still good for this gateway alone.

**What a person should know.** All addresses are asked at once, in the order main, standby, tunnel. Away from the plant the password therefore passes through Cloudflare, which can read it (§ Consequences). The card says `through Cloudflare` before anything is typed; a device key or the company sign-in gives Cloudflare no password.

Rejected: matching the two addresses by the CA before a log-in (Cloudflare ends the TLS, so nothing proves it); the tunnel's address in `/api/info` or in the DNS-SD record.
