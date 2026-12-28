# crates/wyrm-link-portable

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

An App as a link: `Runtime<E>`, `Portable<A>` (native engine), sealed store, timers, subscriptions, restarts with backoff + re-declare sweep, hot start; event queue 256 + overflow 16 384 values per (sub, key), a subscription that lost values opened again (≤ 3); `PortableConfig` (params, net, store_mb, call_ms, memory_mb)
