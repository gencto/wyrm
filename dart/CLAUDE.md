# dart

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

Wyrm_core (fixtures), wyrm_client (gateway WS), wyrm_ffi

## The dataflow editor

dataflow editor (was `dart/wyrm_flutter`, removed by ADR 0037; Studio rebuilds it) ADR 0019: Edit/New Dataflow window (palette from `dataflows/~act/node_types`, blocks with port rows, S-curve wires, drag out→in links, double-click unlinks, properties, validate as you edit, Deploy = version+1 with `layout`)

## Iteration 7

Iteration 7 (first version): Dart packages and the Flutter tree widget work through the gateway (WS; `WyrmGateway.client()` reconnects after a rebuild closes the socket and reopens its streams, ADR 0006) and directly (FFI: `wyrm_open` plaintext on loopback only, `wyrm_open_tls` mTLS with a broker-CA client certificate; endpoint config shared with `wyr` in `wyrm_client::endpoint`); CI runs the Dart fixture test.
