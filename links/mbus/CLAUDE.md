# links/mbus

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

Wired M-Bus (EN 13757-2/-3) master on the driver framework (ADR 0059): in-crate frames, fixed header, DIF/DIFE/VIF/VIFE (FB/FD), BCD/int/real/date data, units; kinds `serial_connection`, `rs485_connection` (half duplex: `direction` `auto | rts | rts_inverted` timed by the link, `echo` dropped, `before_ms`/`after_ms`; no `TIOCSRS485`), `tcp_connection`; primary/secondary addressing, multi-telegram cycles; `scan_primary`/`scan_secondary` (collisions split; `add: true` adds meters through the dial-in path); points by DIB+VIB hex + occurrence/telegram or `hdr.*`, read only; register book → `create_from_book` (merge); sim `wyrm-mbus-sim`; guide `docs/mbus.md`

## Two forms (ADR 0086)

- One source: `native` (default: in the broker or `process`) and `wasm` (`--no-default-features --features wasm`), a component with `export_driver!(MbusDriver, serial)`. Time and the port come from `wyrm_link_io`, never from tokio (`tokio::sync` and the `AsyncRead`/`AsyncWrite` traits are fine).
- `port` of both serial kinds is marked `reach = "serial"`: the path that a person enters is the grant of the component. A new kind with a port needs the mark too.
- TCP is the native form's: `Gateway` parses a `tcp_connection` in both forms and refuses it in the component, so the tree keeps it. `links/official.json` says so in `wasm_lacks`, and `the_component_lacks_what_the_manifest_says` compares the two.
- RTS is turned by the host for a component (`Rs485Conn::line(host_turns)`, `SerialPort::KEEPS_LINE`) and by `Bus` natively, never by both. The echo is `Bus`'s in both: it tells a missing echo from a second sender.
- The native port opens only what `wyrm_link_api::serial::device_of` takes, as the component's. Tests put a pseudo-terminal behind a device name with `wyrm_link_io::stand_in` (feature `stand-in`, dev-dependencies only).
- `tests/sim.rs` runs every scenario on TCP, on a serial line and as a component (`forms!`). The serial simulator has a thread of its own: `flush` of a pseudo-terminal waits until the far end reads, and would hold a tokio worker of the test.
- `examples/mbus_forms.rs` measures embedded, process and component side by side.
