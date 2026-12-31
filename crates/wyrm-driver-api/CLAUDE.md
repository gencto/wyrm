# crates/wyrm-driver-api

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

- What a protocol driver is written against (ADR 0004, 0086): `Driver`, `Params`, `LinkError`, branches. Moved out of `wyrm-link-sdk`, which re-exports it. It builds for wasm32: no tokio, no Zenoh.
- `wire`: what crosses the boundary of a driver component, and every bound of it. A side that reads what a component wrote uses `wire::decode` with a bound. A new field takes the next CBOR key.
- `branch::parse` reads JSON into `Value` directly and charges a `DecodeBudget` (64 MiB for a file that a person imports, the budget of one answer for what a component builds); the nodes are counted while they are read. No `serde_json::Value` on that path. `tests/branch_memory.rs` holds it to the real heap.
- Time and tasks of a driver come from `wyrm-link-io`, never from tokio, or the driver has no component form.
- `Outcomes` is where a transport keeps what `take_outcomes` gives: one entry with a number for each counter (`u32`, saturating), one entry for each request (65 536 at most, the oldest go). Never a `Vec<Outcome>` in a driver (rule C15): it grows with each message that is dropped.
- `ParamSpec::reach` marks a param whose text is a grant of the component: `tcp` or `udp` (an address, for that transport only) or `serial` (the path of a port), on a connection only.
