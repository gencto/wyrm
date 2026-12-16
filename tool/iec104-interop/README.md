# iec104 interop: lib60870-C as the other side

`links/iec104/tests/interop.rs` runs the `iec104` link against
[lib60870-C](https://github.com/mz-automation/lib60870) 2.4, through
`peer.c` in this directory: one small program that is a CS104 server, a
CS104 client or a CS101 slave, prints one line per event and takes
commands on stdin.

**License.** lib60870 is GPLv3 (or commercial from MZ Automation). It is a
test tool here: never a dependency of WYRM, never vendored into this
repository, and the `iec-peer` binary built from `peer.c` is never
distributed. Build it in a directory outside the repository.

## Build

```sh
mkdir -p ~/ext && cd ~/ext
git clone https://github.com/mz-automation/lib60870
# TLS (optional): mbedtls 3.6 in lib60870-C/dependencies, found by CMake
curl -LO https://github.com/Mbed-TLS/mbedtls/releases/download/mbedtls-3.6.6/mbedtls-3.6.6.tar.bz2
tar -xjf mbedtls-3.6.6.tar.bz2 -C lib60870/lib60870-C/dependencies
cmake -S lib60870/lib60870-C -B build -DCMAKE_BUILD_TYPE=Release
cmake --build build -j
L=lib60870/lib60870-C
gcc -O1 -DWITH_TLS -I $L/src/inc/api -I $L/src/hal/inc -I $L/src/common/inc \
    -o iec-peer <repo>/tool/iec104-interop/peer.c build/src/liblib60870.a -lpthread
```

Without mbedtls, leave out `-DWITH_TLS`; the TLS tests then fail (the peer
exits with code 3 on `--tls`). The IEC 101 tests also need `socat`
(`apt install socat`, or `IEC104_INTEROP_SOCAT=<path>`).

## Run

```sh
IEC104_INTEROP_PEER=~/ext/iec-peer cargo test -p wyrm-link-iec104 --test interop -- --ignored
```

Without `IEC104_INTEROP_PEER` the tests are ignored (and pass as skipped
under `--ignored`).

| Test | Our side | lib60870 side |
|---|---|---|
| `our_client_reads_and_commands_a_lib60870_server` | `tcp_client` | CS104 server |
| `our_client_reads_a_lib60870_server_over_tls` | `tcp_client`, TLS with a client certificate | CS104 server, mbedtls |
| `our_redundancy_group_switches_over_on_a_lib60870_server` | `tcp_client` + `backup_hosts`, one path through a `socat` relay that dies | CS104 server, single redundancy group |
| `a_lib60870_client_reads_and_commands_our_server` | `tcp_server` | CS104 client |
| `a_lib60870_client_reaches_our_server_over_mutual_tls` | `tcp_server`, `client_ca_pem` | CS104 client, mbedtls (and one of another CA, refused) |
| `iec101_unbalanced_against_a_lib60870_slave` | `serial_101` over `tcp://` | CS101 slave on a pty, 1-octet link address, COT 1, CA 1, IOA 2 |
| `iec101_unbalanced_with_wide_fields_against_a_lib60870_slave` | same, 2/2/2/3 | same |
| `iec101_balanced_against_a_lib60870_slave` | `serial_101`, `link_mode: balanced` | CS101 slave, balanced |
| `iec101_balanced_with_two_link_addresses_and_wide_fields` | balanced, station 773, CA 300 | balanced, sends its own frames to address 9 |
| `iec101_on_a_tty_against_a_lib60870_slave` | `serial_101` on a pty path (termios 9600 8E1) | CS101 slave on the other pty |

Each client test reads every monitor type by interrogation, totals by
counter interrogation, spontaneous data plain and with CP56 time tags,
runs single, double, float and scaled set point commands (select then
execute) with their feedback, and the device actions `read_object`,
`clock_sync` and `general_interrogation`. The server tests check what a
lib60870 client receives (interrogation, counters, read, spontaneous,
clock sync, commands into the tree, negative confirmations 7/44/46/47).

## Peer

```
iec-peer server <port> [--ca N] [--single-group] [--tls ca.pem cert.pem key.pem]
iec-peer client <host> <port> [--tls ca.pem cert.pem key.pem]
iec-peer slave101 <tty> unbalanced|balanced <link_addr> <link_addr_size> <cot> <ca> <ioa> [--ca N] [--other N]
```

Station points (CA 1): single 1001, double 2001, step 3001, bitstring
3501, normalized 4001, scaled 4101, float 4201, totals 5001; commands
6001 (single → 1001), 6002 (double → 2001), 6101 (float set point →
4201), 6102 (scaled set point → 4101). Station stdin: `set <ioa> <v>`,
`sett <ioa> <v> <ms>` (CP56 time tag; single and float). Client stdin:
`gi`, `ci`, `read`, `sync`, `sc`, `dc`, `sf`, `sn`, `startdt`, `stopdt`,
`quit` (see `client_line`).

## Notes

- lib60870's TLS holds every key to `minKeyLengthInBits` (1024 by
  default), EC keys too, and refuses a P-256 certificate with "insufficient
  key length". `peer.c` lowers it to 256; a real lib60870-based station
  needs RSA certificates or the same change.
- Results on 2026-12-16 (lib60870 7a388e3, mbedtls 3.6.6, socat 1.8.0.0):
  all ten pass with no change to the link.
