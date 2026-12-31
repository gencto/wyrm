# links/wasm

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

- Three drivers on components of one store: `wasm` (`wyrm:link` points, ADR 0011, 0012), `app` (`wyrm:app`, ADR 0023) and `driver` (`wyrm:driver`, a driver of the framework, ADR 0086, `src/driver`).
- `driver`: the component is not trusted. `env.rs` checks all it says of nodes, `conn.rs` what it answers. A name is kept only through `Names`: it leaks, and is charged to the package for the life of the process.
- A connection is one instance on one OS thread, kept 90 s after a close for the next open. Never join that thread on an async worker. A dropped call is cut, a dropped `idle` is asked.
- `prepare`d answers may hold secrets: `settle` drops them after each load, on every way out.
- No call of a component on an async worker: the thread of a connection (`conn.rs`), or `off_worker` in `shim.rs` for the config instance. `Env` blocks.
- A `check` that ran out of time says nothing of its configs: `Env::verdicts` asks again in halves, and `Refused::NoAnswer` is never kept as a node's error. The fixture's feature `slow` tests it.
- A list that a component sends has its largest count in `wire` (`few`, `decode_list`), checked before it is read. What each node gets a copy of (defaults, action tables) is checked in `env.rs`.
- An update of the package restarts a `driver` link: only `app` links swap code.
- `tests/driver.rs` runs `testdev` (`tests/driver_fixture`) in both forms; its feature `wild` is a driver that lies. `tests/driver_cpu.rs` measures the process, so it is a binary of its own.
- Grants of a `driver` (`src/driver/net.rs`): the link's `net`, and `peers`, the addresses in params marked with `reach` (`tcp` or `udp`, each for its transport only), read from the stored params by the host. `peers` is the one reader: `typed_addresses` gives the admin the same answer for `ParamsReach`. Each open makes a new `Sockets`, so nothing of the address before an edit is left.
- A default is no grant in any version: `Erased::stores_defaults` is `false` here, so the stored tree has no text of a connection that equals its default, the names of an enum included. `marks` names the defaults of an address and of its port, so an update with others asks.
- An address that came with an import (the text of a file, or what `convert` of the component returned) is no grant until a person enters it with `edit`: `ConnEntry::imported` of the framework, the third way in beside add and edit is closed. `imported` is therefore no name for a param of a component, and `kind` is none for one of a connection, also when there is one kind.
- TCP of a connection (step 5): `tcp_connect` dials what `IoTable::tcp_addresses` answers and nothing else. Its connections count with the sockets and the port (`Sockets::others`), and go with the `Sockets`.
- The serial port of a connection (`net.rs`, step 4): `serial_open(name)` takes the one path that a person entered in a param with `reach = "serial"`, and nothing else; the rules of an address hold (no default, no import, or the exact path in the link's `serial`). One port for a connection. The path rule is `device_of`, before and after symbolic links. `DriverConfig::opener` is the seam for tests; it comes from Rust code only.
- `describe` gives the same answer in each instance: `DriverRunner` holds the clocks and the random bytes at 0 until the first other call. The marks shown at an install are those that run, and nothing compares them later. A new import of the driver world that can differ from call to call needs the same.
- Data from a component is decoded only through a `DecodeBudget` (`wyrm-core`): the answer of an app (`app.rs`), the readings of one poll together (`read_all` in `lib.rs`), the CBOR of the driver world through `wire::decode`, `decode_list` and `decode_of_point` (an action table of `describe` too), the branch texts of one `convert` through `branch::parse_within`. Never `codec::from_slice` on its bytes.
