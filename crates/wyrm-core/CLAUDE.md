# crates/wyrm-core

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

Types + codec + fixture test

## Iteration 0

Iteration 0 done (2026-10-20): spec v0.1 (now 0.2.53), `wyrm-core`, 26 fixtures green (30 today). CI in `.github/workflows/ci.yml`.

## Decode budget

- `codec::from_slice` is for input of a trusted party. Data from a component (WASM link, flow node) is decoded only through a `DecodeBudget` (`src/budget.rs`): memory, items, nesting. One decoder serves both: the budget is minicbor's context, `()` costs nothing (`benches/decode.rs`).
- A `Decode` that makes a list or a map asks its context first: `Charge::room` before a `push`, `Charge::entry` before an `insert`. minicbor's own `Vec<T>` and `BTreeMap` do not ask: never decode them from a component. Texts, bytes, items and nesting are charged by `walk` before the decode, which refuses a break in the place of an item (`skip` of minicbor passes it and ends elsewhere). A reader of another format charges through `DecodeBudget::charged`. `ProfileDef` and `PtokClaims` take no budget, so they do not compile with one.
- `tests/budget_memory.rs` compares the charge with the real heap. A new type with a map or a list joins it. It reads the counts of its own thread (`wyrm_bench::Allocs::thread`): the test harness allocates on its main thread just after it starts a test, and the count of the process put that into a measure now and then (`texts: 144 of 98` on armv7 = 72 held + 24 + 48 of the harness).
