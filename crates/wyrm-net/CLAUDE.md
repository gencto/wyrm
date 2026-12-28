# crates/wyrm-net

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

- What every native client shares below its own protocol (ADR 0082 §2): `outbound` (addresses a link may reach), `tls` (roots, client certificate, config), `dial` (TCP + TLS as one `Stream`), `http` (one HTTP/1.1 `Conn`, bounded body, one `exchange`). `wyrm-link-sdk` re-exports `outbound`.
- Mechanism only: URL rules, redirects, retries, keep-alive, rate and time limits and the words of an error stay with the client that has them.
- `Reach::Link` for a URL that a `config` user of a link picks; `Reach::Any` for the broker's own and a tool's.
- No `rustls::ClientConfig::builder` outside this crate, but for the two that need their own certificate check or client: `links/mikrotik` (fingerprint pin), `crates/wyrmd/src/arbiter.rs`, and `wyrm_link_sdk::tls62351` (IEC 62351-3).
- `wyrm_net::tls::pem_why` is the only way a PEM error of a private key is shown: the library's own text can carry a line of the key.
