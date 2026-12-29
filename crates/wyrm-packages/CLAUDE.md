# crates/wyrm-packages

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

- Cut out of `wyrm-admin` (ADR 0084), which re-exports the modules under their old names.
- `link`: ids of links, the broker's own links (`OwnLink`), what a package may reach (`Section`, `LinkGrant`). `def`: what the registry keeps of a package; it is on disk, so a new field takes the next CBOR key and a `Registry::SCHEMA` step in `wyrm-admin`. `packages`: a zip checked and unpacked. `fetch`, `git`, `official`: where one comes from.
- No registry, no session, nothing that runs a link: installing one is `wyrm-admin` (`control/install.rs`).
- Feature `testkit`: `packages::testkit::zip_of`.
- `capabilities.serial` is a number, never a path (ADR 0086). `wasm_world` refuses a component that imports `wyrm:io/serial` when the manifest asks for none; that is in `unpack`, so it holds for installs, updates and backups.
