# links/wasm

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

- Three drivers on components of one store: `wasm` (`wyrm:link` points, ADR 0011, 0012), `app` (`wyrm:app`, ADR 0023) and `driver` (`wyrm:driver`, a driver of the framework, ADR 0086, `src/driver`).
- `driver`: the component is not trusted. `env.rs` checks all it says of nodes, `conn.rs` what it answers. A name is kept only through `Names`: it leaks, and is charged to the package for the life of the process.
- A connection is one instance on one OS thread, kept 90 s after a close for the next open. Never join that thread on an async worker. A dropped call is cut, a dropped `idle` is asked.
- `prepare`d answers may hold secrets: `settle` drops them after each load, on every way out.
- An update of the package restarts a `driver` link: only `app` links swap code.
- `tests/driver.rs` runs `testdev` (`tests/driver_fixture`) in both forms; its feature `wild` is a driver that lies. `tests/driver_cpu.rs` measures the process, so it is a binary of its own.
