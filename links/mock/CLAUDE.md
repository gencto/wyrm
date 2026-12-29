# links/mock

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## First plan

2. `links/mock`: first framework driver — N points × F Hz, configurable tree depth, injectable failures (timeouts, exception replies) — needed for every later test and for `wyr bench`.

## Two forms (ADR 0086)

`src/df.rs` (`mockdev`) uses `wyrm-driver-api` and `wyrm-link-io` only and builds native and as a component (`--no-default-features --features wasm --lib --target wasm32-unknown-unknown`); everything else is behind `native`. `tests/df.rs` runs each test in both forms from one body. `examples/driver_boundary.rs` is the bench of the boundary: how to run it, also on a board, is in ADR 0086, "Step 2 as built". Values are kept by point name per connection, so a bench gives points of two devices different names.
