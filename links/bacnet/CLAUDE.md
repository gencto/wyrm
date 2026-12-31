# links/bacnet

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

BACnet/IP client on the driver framework: Who-Is/I-Am, RPM batched to the max APDU (split on abort, RP fallback), WriteProperty with priority, relinquish, BBMD foreign device, routed devices; in-crate codec, simulator `wyrm-bacnet-sim`; guide `docs/bacnet.md`

## Two forms (ADR 0086)

- One source: `native` (default: in the broker or `process`) and `wasm` (`--no-default-features --features wasm`), a component with `export_driver!(BacnetDriver, udp)`. Time and sockets come from `wyrm_link_io`, never from tokio.
- `broadcast` and `bbmd` of a connection are marked `reach = "udp"`. The address of a device cannot be: marks are for params of a connection. So the devices of a component need a `udp:<network>:47808` entry in the link's `net`, and `Cargo.toml` asks for `udp:bind:47808` and `udp:broadcast:47808` only.
- Every receive goes through `Transport::recv_until`: it reads the clock before each datagram, because `timeout_at` alone never ends while datagrams keep coming.
- `bind_port()` of the component binds again without broadcasts when the host refuses them (natively a refusal is the error it always was): a link without a `udp:broadcast` entry still serves its BBMD and the devices with an address.
- The first invoke id to a peer is random: `INVOKE_IDS` is empty in each new instance.
- `tests/sim.rs` runs every scenario in both forms (`both_forms!`). `net()` there makes the list from the addresses of the tree. Never send to 255.255.255.255 in a test or a bench: it is a real Who-Is on the network of the machine.
- `examples/bacnet_forms.rs` measures embedded, process and component side by side.
