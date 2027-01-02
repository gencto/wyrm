# crates/wyrm-link-io

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

- What a driver uses in place of tokio (ADR 0086). Native: tokio's own items, re-exported. wasm32: `guest`, an executor on one thread over `poll.wait` of the host.
- `guest::run` ends at the driver's own bound, when the host cuts the call, or when it is asked (`idle` only). Tasks of `spawn` run only while a call runs.
- `guest_net`: `UdpSocket` and `lookup_host` over the `Datagrams` that `export_driver!(…, udp)` installs.
- `bind_broadcast` (wasm32 only) makes a socket that may send broadcasts: an option of the bind, because the host decides on it there. `PermissionDenied`: no `udp:broadcast` entry. A native driver calls `set_broadcast` of tokio.
- `TcpStream` (feature `net`) is tokio's own natively. `guest_tcp` has `connect("<host>:<port>")`, `set_nodelay`, `AsyncRead` and `AsyncWrite`. The host resolves the name: never call `lookup_host` before it, that imports `wyrm:io/udp`. A connect holds the instance until the next timer and tries again; a write holds it 5 s at most; `shutdown` closes both ways. There is no listener.
- A driver that loops over reads (it drops stray packets, or puts fragments together) must check its own deadline in the loop: `timeout_at` does not fire while reads are ready. Natively tokio may still come to its timer; do not rely on it. `UdpSocket::recv` of a connected socket drops what others send and waits once after each, so a `timeout` around it does fire.
- `SerialPort` (feature `serial`) has one interface in both forms, `AsyncRead` and `AsyncWrite` included. `KEEPS_LINE` says who turns an RS-485 line: the host for a component, the driver natively. A silent port is no end of the stream.
- `serial_ports()` is the only list of the host's serial ports (never call `available_ports` of `serialport` or `tokio-serial` beside it): without libudev the library panics when it cannot read `/sys/class/tty`, which a process link without the grant of the serial ports cannot (#353).
- The native port takes a path through `wyrm_link_api::serial::device_of`, as the host does for a component: never open a path beside it. Feature `stand-in` (tests and benches, a dev-dependency only) lets Rust code put a pseudo-terminal behind a device name; no param reaches it.
- The host tells a component nothing of ICMP errors: a `recv` of a connected socket never fails with `ConnectionRefused` there.
- `guest` builds natively under `test`, so its tests need no wasm32 target.
