# crates/wyrm-history-sync

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

ADR 0026: `Target` trait (check, connect with the secret, prepare, write, ping, limits; `TargetError` Retry/Reconnect/Fatal; a target reads its params through `params::Params`, refusals are `ParamError`) and `SyncApp<T>` (portable App: `next` from the sink, write, confirm with `after`; Set Password in the sealed store, Test Connection, Pause/Resume); HTTP/1.1, SCRAM, SigV4 and the test host are `crates/wyrm-link-net` (ADR 0082); builds for wasm32; TLS and SCRAM nonces from `Host::random_bytes` in WASM too since world 0.3.0 (ADR 0030; clock-hash nonce only without a random source)
