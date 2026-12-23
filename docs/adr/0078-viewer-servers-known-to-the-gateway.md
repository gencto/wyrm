# ADR 0078 — Viewer servers the gateway knows

**Status:** proposed · 2026-12-22, gateway and Studio built 2026-12-23 (amendment 1 is the contract; tested against each other's fakes only, not yet with a real gateway, browser and identity provider together). Touches ADR 0057 (published views), ADR 0009 (gateway trust), ADR 0050 (public `/api/info`, device keys), ADR 0051 (site CA for the gateway), ADR 0060 (company sign-in).

## Context

Studio serves published views to browsers (ADR 0057): the viewer's page, the project, and `/api/*` passed on to the gateway. The gateway was built for clients that reach it themselves and knows nothing of this server. Four things follow:

1. **Certificate.** Off loopback Studio serves HTTPS with a certificate it signed itself. A browser warns, and the person compares a fingerprint by hand.
2. **Address.** The gateway sees every viewer at Studio's address. The log-in limiter counts all of them as one address, and the audit names Studio's computer.
3. **Session.** *Open in browser* gives the tab Studio's own session, with all of its rights, for a page that shows one project.
4. **Company sign-in.** An SSO attempt returns to `wyrm-studio://sso` or to `http://127.0.0.1:<port>/sso` only. A viewer on another computer can use neither, so there it logs in with a password.

1, 2 and 4 need the same thing: the gateway must be able to tell a viewer server it was told about from any other client.

## Decision

### 1. A viewer server is a record an administrator makes

`viewers/<id>` in the users store: `{id, name, names: [host or address], port, key: SPKI of a P-256 key, by, at, enabled}`, at most 32. Studio makes the key pair (the private key stays in the computer's key store, as a device key) and asks `POST /api/viewers {name, names, port, csr}` with the person's session. It needs the `admin` role, and the step-up of ADR 0050 where that is on. The record lives until it is removed; removing it ends points 2 to 4 at once.

Without a record everything works as today. The record adds comfort, it is no condition for sharing.

### 2. A certificate from the site's CA

The answer to `POST /api/viewers` carries a certificate for the record's `names`: `serverAuth` only, CN `viewer:<id>`, 90 days, made from fresh parameters (nothing of the request but its key, as `sign_broker_csr`). `POST /api/viewers/<id>/certificate {csr}` renews it, signed by the record's key.

- `names` may not hold a name or address of the gateway itself, `*`, or a loopback name. They are checked against the gateway's own list at each issue.
- A `serverAuth` certificate opens no session on the router: the listeners ask for `clientAuth`, and no ACL subject begins with `viewer:`. Both get a test.
- A browser accepts it only where the site's CA is installed, as for the gateway itself. Studio offers the CA for download with its fingerprint; until it is installed the browser warns as today.

### 3. The viewer's address, only from a known server

A viewer server adds `Wyrm-Viewer: <id>.<time>.<signature>` and `Wyrm-Client: <address>` to what it passes on. The signature is made with the record's key over `<site> <id> <time> <address> <method> <path>`; `time` may differ by 60 s. The two headers from anyone else are ignored, never an error, and `X-Forwarded-For` is never read.

- The limiter counts the named address *and* the server's own address, the second with a higher bound (`IP_FACTOR` × 8). A viewer server that names invented addresses is held by the second count.
- The audit records `ip: <address>, via: viewer:<id>`.
- A WebSocket is told apart at its upgrade request, once.

### 4. A session for one project

`POST /api/viewer-session {project, keys, write}` with a full session answers a session of its own: the person's roles cut to `keys` (at most 512 keys or `<prefix>/**`), level `read`, or `write` where the project allows writes; never `config`, no `/api/*` but `/api/me`, `/api/ws` and sign-out. It ends with the session it came from and lasts 12 h at most. *Open in browser* hands this one over. The cut is made where the gateway mints a request's token, so a link sees no difference.

A person who logs in on the viewer's own page keeps a full session of their own: they typed their own password, and cutting it would only be a promise made by the page.

### 5. Return address of a sign-in

`Return::Viewer(<id>)` beside the two of today: `https://<name>:<port>/viewer/sso`, taken from the record, never from the request. The start names `viewer:<id>` and the name the browser is on, which must be one of the record's `names`. PKCE, the one-time code (60 s, single use) and the binding to the client's verifier stay as they are.

## Rejected

- **Trusting `X-Forwarded-For` from a configured address.** An address is no identity on a plant network, and a wrong setting makes every limit void.
- **A list of allowed return URLs in `wyrmd.json5`.** It would need a person at the broker's host for every computer that shares a view.
- **CORS on the gateway and no proxy.** Every page of any site could then speak to the gateway; the one origin of ADR 0057 is simpler to hold.
- **A certificate for everyone with a session.** The site's CA vouches for a name; who may ask is an administrator's decision.

## Consequences

- Users store: one new record kind, a new SCHEMA. Replicated to the standby with the store.
- Threat model (`docs/security/threats.md`): a taken viewer server can show its viewers a false page and take the passwords typed there. This is true today; the record gives the administrator one place to end it.
- Steps: (1) records + certificate, (2) signed headers, limiter and audit, (3) the session for one project, (4) the return address. Each works alone; 3 needs none of the others.

## Open

- A kiosk without a log-in (ADR 0057 "Open"): a viewer session bound to a record instead of a person would fit here. Not decided.

## Amendment 1 (2026-12-23): the wire contract

What a client (Studio) builds against. Bodies and answers are canonical CBOR (`application/cbor`) as on every `/api/*` route; a refusal is `{status, message, code?}` and a client acts on `code`. Times are Unix seconds. Where this text and the decision above differ, this text holds; the differences are listed at the end.

### What `GET /api/info` tells

`features` gains two flags. A gateway without the flag does not have the routes (`404`).

| flag | `true` when |
|---|---|
| `viewers` | the routes `/api/viewers…`, the signed headers and `return: "viewer:<id>"` work: the broker gave the gateway its site CA |
| `viewer_session` | `POST /api/viewer-session` works |

### Records

| route | who | body → answer |
|---|---|---|
| `GET /api/viewers` | admin | → `[viewer]`, by `at` |
| `POST /api/viewers` | admin + step-up | `{name: text, names: [text], port: uint, csr: text}` → `{viewer, certificate: text, ca: bytes, not_after: uint}` |
| `POST /api/viewers/<id>/enabled` | admin + step-up | `{enabled: bool}` → `{ok: true}` |
| `DELETE /api/viewers/<id>` | admin + step-up | → `{ok: true}` |
| `POST /api/viewers/<id>/certificate` | no session: the CSR is signed by the record's key | `{csr: text}` → `{certificate, ca, not_after}` |

`viewer` = `{id: text, name: text, names: [text], port: uint, by: text ("user:<name>"), at: uint, enabled: bool, key_sha256: text}`. `id` is 32 lower-case hex digits, made by the gateway. `key_sha256` is the SHA-256 (hex) of the key's SPKI DER. `certificate` is one PEM certificate, `ca` the DER of the site CA it chains to (what a person installs), `not_after` the certificate's end.

- `csr`: one PEM PKCS #10 request, at most 16 KiB, signed by its own key. The key must be P-256. The request's subject, names and extensions are not read.
- `name`: 1 to 64 characters, no control characters. `port`: 1 to 65535. At most 32 records; one record per key.
- `names`: 1 to 16. Each is an IP address or a DNS name (letters, digits, `-`; labels of 1 to 63, 253 in all; the last label not a number). The gateway lower-cases them, drops a trailing dot, unwraps an IPv4-mapped address and drops repeats: the record's `names` are the form that counts.
- Refused names: a wildcard; `localhost` and names below it; loopback, unspecified, multicast, broadcast and IPv6 link-local addresses; every name or address of the broker's own host: what the gateway's certificate names (a wildcard there covers one label), its listen address, every address of the host's interfaces, the host's name (its short form alone and as the first label of any name: `<short>`, `<short>.local`, `<short>.<domain>`), `wyrm-<site>.local`, `tls_names`, and the hosts of `public_url`, `peers.enroll` and the standby. So a viewer server on the broker's own computer gets no record for that computer's address or name. A browser there uses loopback; others reach it by a DNS name of its own that points to the computer (an alias such as `views.<domain>`), and the record holds that name.
- The certificate: `serverAuth` only, CN `viewer:<id>`, `names` as its subject alternative names, valid from one day before to 90 days after the issue. Renew it when less than 30 days are left. Names cannot be edited: a computer with a new address gets a new record.
- A removed or disabled record gets no certificate and its headers and return address stop at once. A certificate already issued stays valid to its end: nothing revokes it.

Refusals:

| http | `code` | when |
|---|---|---|
| 401 / 403 | – | no session / not an admin |
| 403 | `confirm_required` (and the other codes of ADR 0050) | the step-up |
| 400 | `name_refused` + `name: text` | a name the gateway does not vouch for; also at a renewal, when the name has become the broker's own since |
| 400 | `csr_refused` | not a request, a wrong signature, not a P-256 key |
| 400 | – | another field is wrong |
| 503 | `own_names_unknown` | the host's own name or addresses cannot be read: nothing is issued, at a renewal neither; try again |
| 409 | `viewer_exists` | a record with this key exists |
| 409 | `too_many_viewers` | 32 records |
| 404 | – | no such record (admin routes) |
| 403 | `viewer_refused` | a renewal: no such record, a disabled one, or a request by another key; one answer for all three |
| 429 | – | renewals share the limit of device challenges |
| 404 | `viewers_off` | `features.viewers` is not `true` |

A request replayed to the renewal route gives the sender a public certificate for a key it does not have.

### The signed headers

On every request a viewer server passes on, the WebSocket upgrade included, it removes any `Wyrm-Viewer` and `Wyrm-Client` header of the browser and sets its own, each exactly once:

```
Wyrm-Viewer: <id>.<time>.<signature>
Wyrm-Client: <address>
```

- `<time>`: Unix seconds, decimal, no leading zero. The gateway takes a difference of at most 60 s either way.
- `<signature>`: base64url without padding of the ECDSA P-256 / SHA-256 signature in ASN.1 DER (the form of ADR 0050 device signatures).
- `<address>`: the browser's IP address as text, no port, no brackets, no zone.
- Signed input: the canonical CBOR of the array

```
["wyrm-viewer-request/1", <site>, <id>, <time>, <address>, <method>, <target>]
```

  all text but `<time>`, an unsigned integer. `<site>` is `site` of `/api/info`; `<address>` is the header's text byte for byte; `<method>` is upper case; `<target>` is the request target of the request the gateway gets, path and query as sent (`/api/ws?ticket=…`), without scheme and host. In bytes: `87`, then per item a CBOR head and the content; for `["wyrm-viewer-request/1", "s", "00112233445566778899aabbccddeeff", 1766448000, "10.0.0.7", "GET", "/api/me"]`:

```
87 75 7779726d2d7669657765722d726571756573742f31
61 73
7820 3030313132323333343435353636373738383939616162626363646465656666
1a 6949db80
68 31302e302e302e37
63 474554
67 2f6170692f6d65
```

A header pair that does not hold (unknown, removed or disabled record, wrong key, stale time, an altered address, method or target, a header given twice, an address that is none) is ignored: the request goes on and counts at the address of its connection. The gateway never answers an error for it, so a viewer server cannot tell; `X-Forwarded-For` and `Forwarded` are never read.

- A named loopback or unspecified address means the viewer server's own computer: the address of the connection is counted and audited.
- The headers say whose address a request has and nothing else: no right, no session and no body depends on them. A pair replayed within its 60 s on the same method and target therefore only counts once more at the same address, and is accepted. The body is not signed.
- Limits (failed log-ins, `/api/info`, challenges, renewals, sign-in starts): the named address as any address, and the record with 32 times the bound of an address (failed log-ins: 32 × 5 in 60 s). A log-in counts at both. Of the other requests, one that the address's bound refuses does not count at the record (one browser does not use up the budget of the rest), and one that the record's bound refuses does not count at the address.
- Audit: the address first as today, ` via=viewer:<id>` at the end of the detail.

### A session for one project

`POST /api/viewer-session`, with a full session of a person (password, device or company sign-in):

`{project: text, keys: [text], write?: bool}` → `{session: text, exp: uint}`

- `project`: 1 to 128 characters, no control characters; shown in `/api/me` and the audit, checked against nothing.
- `keys`: 1 to 512, each at most 512 bytes, the body at most 128 KiB. A key is a node, `wy/<site>/<section>/…` with `<site>` this site or a site below it, or `<node>/**` for the node and all below it. `<node>` holds no `*`, no `$` and no `~` segment; `wy/<site>/**` is refused (name the section).
- A node key covers the node itself: its meta, value, history, `~set`, its actions. It covers no child. `list` and `children` answer only children that are covered; the meta of a covered node still names its children, as it does for any role.
- `write` (default `false`): `true` = up to `write`, else `read`. Never `config`. Keys in the section `sys` stay at `read`.
- The rights at each request are the lower of the person's roles now and this cut, on the real key: a cut on a site below gives nothing on this site. Roles taken away shrink the session, roles given later widen it only inside the cut.
- `exp` = the earlier of 12 h from now and the end of the session it came from. It also ends with that session: password changed, signed out everywhere, account disabled or removed, device removed. A stop of the gateway ends it too (it is kept in memory only): the tab is opened again.
- At most 8 per person (a new one ends the person's oldest) and 256 in all.

`session` is `viewer.` and 43 characters of base64url: opaque, sent as `Authorization: Bearer` like any session. It opens:

| route | |
|---|---|
| `GET /api/me` | as today without identity attributes; `admin: false`; `grants` = the cut's keys with the highest level held there; `reach` for the cut; and `viewer: {project: text, write: bool}`, which no other session has |
| `POST /api/ws-ticket`, `GET /api/ws` | the socket; every op within the cut |
| `POST /api/me/sign-out` | ends this session only, not the person's others |
| `GET /api/info` | public |

Every other path answers `403` with code `viewer_session` when it carries such a session, whatever the session's state: `/api/invoke`, `/api/confirm`, devices, users, sign-in, `/api/viewer-session` itself, `/oauth/*`, `/mcp`. A session that has ended answers `401` on the four routes and closes its socket with `4001`.

- The answer to a request for a project the person has no right on is not a refusal: the session is made and reads nothing.
- **Actions run without the person's wider rights.** An action's token tells the responder the caller's rights on other keys (`auth`, spec 04), and an app may read them for any site. Here it says "none". An action that works on its own node runs as always, and what it does may reach below the node (`remove` of a storage folder takes its children): list the key of a node with `write` only where that is meant. One that reads or writes other keys for its caller is refused: `get_alarms` and `acknowledge` of the alarm link, `run` of DQL, scheduler targets, `watch` and `trigger` of a flow, rename and duplicate in the broker storage (they write beside the node). Values such apps publish (an alarm table as a value) are read as any value. A page that needs those actions is opened with a log-in on the page.
- No approval of an agent's plan, no device key and no step-up from it.

Refusals of `POST /api/viewer-session`: `401`; `403` `person_required` (an MCP token); `403` `viewer_session`; `403` `no_role`; `400` for a field; `503` at 256 sessions.

### The return address of a sign-in

`POST /api/sso/<id>/start` takes `return: "viewer:<viewer id>"` with one more field, `viewer_name: text`: the host name or address the browser is on. It must be one of the record's `names` after the same normalising (brackets of an IPv6 address are taken off). `purpose` is `login` (default) or `confirm`; `test` is refused. All else is as in ADR 0060.

The browser comes back to `https://<viewer_name>:<port>/viewer/sso?attempt=…&code=…`, the port and the name from the record as it is at that moment. A record removed or disabled in the meantime ends the attempt: the browser gets the gateway's own page, and the exchange gives `401`.

- The page keeps the attempt and the verifier over the redirect (`sessionStorage`) and drops an answer whose `attempt` it did not start.
- Refused at the start: `400` code `viewer_return` for an unknown or disabled record or a name that is not one of its names (one answer for all).

### Differences to the decision above

- Signature input: canonical CBOR with a label, not text joined by spaces, and the path with its query.
- The second count is per record, not per address: a viewer server with several addresses has one budget.
- `/api/ws-ticket` belongs to `/api/ws`: a browser cannot set a header on a WebSocket.
- The record keeps no private data and no end of the certificate; `POST /api/viewers` answers the CA too.
- Names cannot be edited; `enabled` can.

### What breaks

The users store goes to SCHEMA 9: accounts, devices and sign-in methods are kept, and an older broker does not open the store afterwards. In a standby pair both hosts take the new version. `wyrm_gateway::Principal` has `rights` in place of `grants`.
