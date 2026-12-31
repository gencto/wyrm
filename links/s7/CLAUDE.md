# links/s7

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

Siemens S7 (S7comm over ISO-on-TCP) on the driver framework: in-crate TPKT/COTP/S7 codec, Siemens addresses (`DB10.DBX4.3`, `DB10.DBD8:REAL`, `MW20`, `T5`, `C3`), Read Var batched to the negotiated PDU, Write Var per point (BIT for bools), PDU-ref matching, simulator `wyrm-s7-sim`; guide `docs/s7.md`

## Two forms (ADR 0086)

- One source: `native` (default: in the broker or `process`) and `wasm` (`--no-default-features --features wasm`), a component with `export_driver!(S7Driver, tcp)`. The clock, the timers and the socket come from `wyrm_link_io`, never from tokio; of tokio the crate has the stream traits (`io-util`) alone. `Cargo.toml` says in `[package.metadata.wyrm-link.wasm]` how `wyr` builds it.
- `host` is marked `reach = "tcp"` with its `port`: what a person enters is the grant of the component. A new param that holds an address needs the mark too (test `only_the_host_of_a_connection_opens_the_network`). The simulator suite does not see a lost mark, because loopback is open there by `net`.
- `tests/sim.rs` runs every scenario of the link in both forms (`both_forms!`); no scenario differs.
- `examples/s7_forms.rs` measures embedded, process and component side by side. Its shape `apart` has no two points in one read item.
