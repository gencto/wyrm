# links/snmp

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

SNMP v2c/v3 poller on the driver framework: own BER/USM codec (HMAC-SHA-1/-256, AES-128 via RustCrypto), batched GET, GETBULK columns, SET, `walk`, `rate_per_s`; agent simulator `wyrm-snmp-sim`; guide `docs/snmp.md`

## Two forms (ADR 0086)

- One source: `native` (default: in the broker or `process`) and `wasm` (`--no-default-features --features wasm`), a component with `export_driver!(SnmpDriver, udp)`. Time, tasks, sockets and random bytes come from `wyrm_link_io`, never from tokio (`tokio::sync` is fine). `Cargo.toml` says in `[package.metadata.wyrm-link.wasm]` how `wyr` builds it.
- `host` of both connection kinds is marked `reach = "udp"`: what a person enters is the grant of the component. A new param that holds an address needs the mark too, else the component cannot send there.
- `tests/sim.rs` runs every scenario in both forms (`both_forms!`). They differ in one thing (`Form::REFUSED`): the host does not tell a component of ICMP "port unreachable", so a dead agent is a silent one.
- `examples/snmp_forms.rs` measures embedded, process and component side by side.
