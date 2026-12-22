# ADR 0078 — Viewer servers the gateway knows

**Status:** proposed · 2026-12-22, not built. Touches ADR 0057 (published views), ADR 0009 (gateway trust), ADR 0050 (public `/api/info`, device keys), ADR 0051 (site CA for the gateway), ADR 0060 (company sign-in).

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
