# tools/wyr

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

CLI ops part (dev commands: iteration 9); `wyr probe` runs links/probe scenarios through a gateway; `wyr link pack` / `wyr repo add` build link packages from `[package.metadata.wyrm-link]` and repositories with per-host `assets` (ADR 0021; format in `wyrm-link-sdk` feature `package`); `wyr setup --gateway https://wyrm-<site>.local:8445 [--user] [--ca-out]` makes the first admin of a board from its setup code (ADR 0051 §3: code and password from the terminal with echo off or two stdin lines, never argv; `setup_proof` checked before anything is sent, the CA of `/api/info` pinned alone, `POST /api/setup` CBOR, login check, `ca_fp` printed; logic `wyrm_gateway_client::setup`, test `crates/wyrm-gateway/tests/tls.rs`, run by `smoke.sh`)

## First plan

5. `tools/wyr`: `list`, `sub`, `set`, `invoke`, `bench` (p50/p95/p99 on subscribe and list-1000).
