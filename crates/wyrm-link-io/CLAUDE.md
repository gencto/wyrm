# crates/wyrm-link-io

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

- What a driver uses in place of tokio (ADR 0086). Native: tokio's own items, re-exported. wasm32: `guest`, an executor on one thread over `poll.wait` of the host.
- `guest::run` ends at the driver's own bound, when the host cuts the call, or when it is asked (`idle` only). Tasks of `spawn` run only while a call runs.
- `guest_net`: `UdpSocket` and `lookup_host` over the `Datagrams` that `export_driver!(…, udp)` installs. No TCP and no serial port yet: a driver that names one does not build for wasm32.
- The host tells a component nothing of ICMP errors: a `recv` of a connected socket never fails with `ConnectionRefused` there.
- `guest` builds natively under `test`, so its tests need no wasm32 target.
