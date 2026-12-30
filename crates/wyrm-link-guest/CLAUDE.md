# crates/wyrm-link-guest

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

`export!(App)` → a wasm32 component of world `wyrm:app@0.4.0` (ADR 0086; manifest `world: "wyrm:app@0.4.0"` from `wyr link pack`, plain `app` still taken); run by `links/wasm` driver `app` (and `pkg:<name>` of an app package); `wyr new link --app` scaffolds, `wyr link pack` (`kind = "wasm"` or process, `capabilities`) packs; reference app `examples/links/portable` (Echo in three modes, embedded driver `portable-echo`)

`GuestHost<A>` holds every host function in one `dyn Host`, so each function of `wyrm:io/udp` and `wyrm:io/serial` is behind `if A::UDP` / `if A::SERIAL`: without it every component would import them and the install would refuse it (test `a_component_imports_only_what_its_app_uses` in `links/wasm/tests/app.rs`).

`export_driver!(Driver)` (`src/driver.rs`, ADR 0086) → a component of world `wyrm:driver@0.1.0`, run by `links/wasm` driver `driver`. The driver's own `poll_timeout` and `write_timeout` are applied here, in the guest: they need its types. `open` drops the plans of the connection before; the host sends them again. `export_driver!(Driver, udp)` is for a driver with sockets: without the word the component does not import `wyrm:io/udp`. The same holds for `serial`.
