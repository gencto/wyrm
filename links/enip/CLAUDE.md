# links/enip

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

EtherNet/IP (CIP explicit messaging) client on the driver framework (ADR 0067): in-crate encapsulation/CPF/CIP codec, Logix tags by symbolic path (`Program:Main.Motor.Speed[3]`, bits, BOOL arrays as DWORD + RMW Tag 0x4E) and CIP attributes `@class/inst/attr`; connection = encapsulation session, device = target by route (`1,0`), connected (Large Forward Open 4002 → Forward Open 504, renewed after 30 s idle, Forward Close on drop) or unconnected (Unconnected Send); Multiple Service Packet reads sized by learned replies, Read/Write Tag Fragmented, STRING and STRING-like UDTs (DATA room from the template); register book from the Symbol/Template objects (UDT members, programs, arrays of structures by element ≤ 100, BOOL arrays by bit ≤ 256; points with one request share one read) → `create_from_book`; `dtype: struct` = a whole UDT as a map by its template (`src/layout.rs`), written whole with its structure handle (every member, no other); PCCC (`protocol: pccc`, `pccc_commands: slc | plc5`, `src/pccc.rs`): data table addresses `N7:0`, `B3/37`, `T4:0.ACC`, `C5:0/DN`, `ST9:0`, `L10:1` over Execute PCCC 0x4B/0x67, reads in runs of a file ≤ 236 B (SLC 0xA2, PLC-5 0x01), typed writes (0xAA / 0x00), bits by masked write (0xAB / RMW 0x26); actions `connection_info`, `identity`, `read_tag`; sim `wyrm-enip-sim` (PCCC files too); opt-in interop with libplctag's `ab_server` (`tests/interop.rs`, `ENIP_INTEROP_SERVER`: Logix tags, UDTs, tag list; SLC/MicroLogix/PLC-5 PCCC); guide `docs/enip.md`; no CIP I/O or CIP Security, not run on a real controller

## Two forms (ADR 0086)

- One source: `native` (default: in the broker or `process`) and `wasm` (`--no-default-features --features wasm`), a component with `export_driver!(EnipDriver, tcp)`. Time and the stream come from `wyrm_link_io`, never from tokio (`tokio::io` traits are fine). `Cargo.toml` says in `[package.metadata.wyrm-link.wasm]` how `wyr` builds it.
- `host` of a connection is marked `reach = "tcp", port = "port"`: what a person enters is the grant of the component (`the_host_of_a_connection_is_its_grant`). A new param that holds an address needs the mark too, else the component cannot dial it.
- The component has every kind: `wasm_lacks` in `links/official.json` is empty (`the_manifest_names_both_forms`). A kind that listens or uses UDP (CIP I/O) would be the process form's alone and go there.
- `Drop for Session` sends Forward Close and UnregisterSession: natively in a tokio task, in a component with one poll of the write, since no task runs after `close` and the host gives it 250 ms. Never `wyrm_link_io::spawn` there.
- The reply loops (`unconnected`, `connected`) check their deadline after each dropped packet: `timeout_at` reads no clock while a packet is ready at once, natively and in a component.
- `seed()` takes the process id natively and random bytes of the host in a component (`std::process::id` panics on wasm32-unknown-unknown).
- `tests/sim.rs` runs every scenario in both forms (`both_forms!`). A value is compared as it is on the wire (`on_wire`): the driver compiled in may hold a non-negative `Int` in memory, a component's answer has crossed CBOR and is `UInt`.
- `examples/enip_forms.rs` measures embedded, process and component side by side.
