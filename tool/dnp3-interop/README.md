# DNP3 interop with opendnp3

`outstation.cpp` is an opendnp3 3.1 outstation that `links/dnp3/tests/interop.rs`
runs against the `dnp3` link's master, and `master.cpp` an opendnp3 master
run against the link's outstation side (`tcp_server`). Those tests are
`#[ignore]` and run only when `DNP3_INTEROP_OUTSTATION` and
`DNP3_INTEROP_MASTER` name the built binaries. CI does not build opendnp3.

## What the tests cover

| Test | Against opendnp3 |
|---|---|
| `the_master_works_with_an_opendnp3_outstation` | integrity poll of all seven point types; a burst of g32v7 events, each one a sample at the outstation's own time; CROB and g41v3 select-before-operate with read-back; immediate freeze (g21v5) and freeze-and-clear; time sync (LAN); register book; enable and disable unsolicited; refusals that opendnp3 sends (`read_attributes`: no group 0 objects, `freeze_at_time`: no function code 11), which come back as the outstation's answer, not a timeout |
| `tls_with_an_opendnp3_outstation` | the same master over mutual TLS (rustls client, OpenSSL server), certificates from a test CA |
| `an_opendnp3_master_reads_and_commands_the_outstation_side` | opendnp3 master against `tcp_server`: startup integrity poll of every type (a point never set comes as RESTART without ONLINE), an event sent unsolicited, CROB and g41 select/operate and direct operate published to the tree, NOT_SUPPORTED for an output without `writable_by_master`, IMMED_FREEZE, a refused cold restart |
| `an_opendnp3_master_reads_the_outstation_side_over_tls` | the same over mutual TLS (OpenSSL client, rustls server) |
| `an_opendnp3_outstation_dials_in` | `tcp_listener`: an opendnp3 TCP-client outstation dials in, appears as `outstation_1024`, `create_from_book` makes its point, an event reaches it |

Last run: 2026-12-16, opendnp3 `release` at c1dc716 (3.1.2), Ubuntu x86_64, OpenSSL 3.0.13.

## Build

opendnp3 is archived (2022) and fetches its dependencies with CMake
`FetchContent`. Where GitHub archive downloads are refused, clone the three
dependencies yourself and hand them in:

```sh
git clone --depth 1 -b release https://github.com/dnp3/opendnp3 /tmp/opendnp3
mkdir -p /tmp/odeps && cd /tmp/odeps
git clone https://github.com/chriskohlhoff/asio && git -C asio checkout asio-1-16-0
git clone https://github.com/automatak/exe4cpp && git -C exe4cpp checkout fb878a4de598ba9d6e4338afebf83f96e03af1b8
git clone https://github.com/automatak/ser4cpp && git -C ser4cpp checkout 3c449734dc530a8f465eb0982de29165cc4e23d5

cmake -S /tmp/opendnp3 -B /tmp/opendnp3/build -DDNP3_TLS=ON \
  -DFETCHCONTENT_SOURCE_DIR_ASIO=/tmp/odeps/asio \
  -DFETCHCONTENT_SOURCE_DIR_EXE4CPP=/tmp/odeps/exe4cpp \
  -DFETCHCONTENT_SOURCE_DIR_SER4CPP=/tmp/odeps/ser4cpp
cmake --build /tmp/opendnp3/build -j

g++ -std=c++17 -O1 -include cstdint -w -I/tmp/opendnp3/cpp/lib/include \
  tool/dnp3-interop/outstation.cpp -L/tmp/opendnp3/build/cpp/lib \
  -lopendnp3 -lpthread -lssl -lcrypto -o /tmp/dnp3-outstation
g++ -std=c++17 -O1 -include cstdint -w -I/tmp/opendnp3/cpp/lib/include \
  tool/dnp3-interop/master.cpp -L/tmp/opendnp3/build/cpp/lib \
  -lopendnp3 -lpthread -lssl -lcrypto -o /tmp/dnp3-master
```

`-include cstdint` is needed with GCC 13 and later (opendnp3 headers miss it).
TLS needs the OpenSSL headers (`libssl-dev`).

## Run

```sh
LD_LIBRARY_PATH=/tmp/opendnp3/build/cpp/lib \
DNP3_INTEROP_OUTSTATION=/tmp/dnp3-outstation \
DNP3_INTEROP_MASTER=/tmp/dnp3-master \
cargo test -p wyrm-link-dnp3 --test interop -- --ignored
```

On a timeout a test prints what the outstation logged (every frame, at
`levels::ALL_COMMS`).

## Notes on opendnp3

- Its points start with the `RESTART` flag, which the link rightly shows as
  bad: the outstation sets every point `ONLINE` with a first value at start.
- Analog output status defaults to g40v1 (32-bit integer); the outstation
  reports g40v3 so that a written 12.5 reads back as 12.5.
- opendnp3's master shows the flags of binaries with their state bit
  (129 = ONLINE + on).
- OpenSSL takes a certificate whose subject equals its issuer as self-signed,
  so every test certificate has a common name of its own (rcgen's default
  subject is the same for all).
