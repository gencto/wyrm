# crates/wyrm-link-guest

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

`export!(App)` → a wasm32 component of world `wyrm:app@0.3.0` (ADR 0030; manifest `world: "wyrm:app@0.3.0"` from `wyr link pack`, plain `app` still taken); run by `links/wasm` driver `app` (and `pkg:<name>` of an app package); `wyr new link --app` scaffolds, `wyr link pack` (`kind = "wasm"` or process, `capabilities`) packs; reference app `examples/links/portable` (Echo in three modes, embedded driver `portable-echo`)
