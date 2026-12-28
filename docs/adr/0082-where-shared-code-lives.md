# ADR 0082 — Where shared code lives

- **Status:** accepted, built · 2026-12-28
- **Asked by:** the owner, 2026-12-27 and 2026-12-28: an audit of the modularity ("the solution gets heavier and bigger"), then "let us fix all of this".
- **Touches:** ADR 0004 and 0023 (the two kinds of links), ADR 0026 (history sync), ADR 0033 and 0041 (agent, MCP), ADR 0073 (what a build carries).

## Context

The crates of the workspace have no cycles and no part of the core depends on
a protocol link. The audit found shared code in three wrong places:

- **The same client written again.** Eleven crates had their own copy of root
  stores, a client certificate from PEM, TCP and TLS, one HTTP/1.1 exchange and
  a bounded body. A fix of one had to be found and repeated in ten others.
- **A feature used as a library.** The messengers, the platform links and
  `email` took their HTTP client, SCRAM and SigV4 from `wyrm-history-sync`,
  the core of the database links.
- **A tool used as a library.** The gateway and the agent link depended on
  `tools/wyrm-mcp`, a program.

`CLAUDE.md` was the same problem in text: 122 KB of every crate's detail,
read in every session.

## Decision

### 1. A client below its protocol is one crate per kind of link

| Crate | For | Holds |
|---|---|---|
| `wyrm-net` | native code (tokio) | `outbound` (addresses a link may reach), `tls`, `dial`, `http` |
| `wyrm-link-net` | portable links (`wyrm-link-api`, also WASM) | `http`, `scram`, `sigv4` over the connections of the host |

They stay two crates: a WASM component has no sockets, no tokio and no
rustls, so a common client would be an interface with two implementations and
no shared code behind it.

Both hold mechanism only. URL rules, redirects, retries, keep-alive, rate and
time limits and the words of an error stay with the client that has them: they
differ for a reason (a messenger follows no redirect, a package download
follows three).

`wyrm-link-sdk` re-exports `wyrm_net::outbound`, so a driver's path to it did
not change.

Three clients keep their own TLS set-up, because what they check is their own:
`links/mikrotik` (a pinned fingerprint), `wyrm_link_sdk::tls62351`
(IEC 62351-3) and the lease arbiter of a standby pair.

### 2. A tool is a program, never a dependency

`wyrm-mcp-core` holds what the MCP servers, the gateway and the agent share:
the JSON of the wire types, the checks before a request, the spec as text and
the operations over a user gateway. `tools/wyrm-mcp` keeps its command line,
the server over a router and the tools of a WYRM Studio.

### 3. The rules

- `crates/*` and `links/*` do not depend on `tools/*`.
- A crate that is one feature's core (`wyrm-history-sync`, `wyrm-messenger`,
  `wyrm-uplink`, `wyrm-filestore`) is a dependency of that feature's links
  only.
- A detail of one directory is written in that directory's `CLAUDE.md`; the
  root file holds only what every change needs.

`tool/check_rust_rules.py` checks the first two as **D1** (docs/rust-rules.md).

## Consequences

- Nothing changes on the wire, in the tree or on disk.
- One place to fix a client's TLS or a body's limit.
- A `key_pem` that does not parse is reported in the same words by every
  native link.
- A native client reads the host's CA certificates once per process: a CA added
  to the host later needs a restart of the broker or of the link's process.

*If wrong:* a client that needs something of its own takes `wyrm_net::dial`
or `tls` without `http`, or sets up its own as the three above.
