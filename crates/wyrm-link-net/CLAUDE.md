# crates/wyrm-link-net

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

- What portable links share below their protocol (ADR 0082): `http` (a bounded HTTP/1.1 client that follows no redirect), `scram`, `sigv4`, the error class `TargetError`, and `testkit::TcpHost` (feature `testkit`). Everything goes through `wyrm_link_api::Host`; the crate must build for `wasm32-unknown-unknown`.
- The native twin is `crates/wyrm-net`. They share no code on purpose: there is no socket, tokio or rustls in a component.
- `scram::nonce`: a clock nonce only where the host has no random source at all; a source that fails fails the log-in.
