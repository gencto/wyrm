# crates/wyrm-client

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

List()/subscribe()/set()/invoke() as Streams

## First plan

3. `wyrm-client`: `list()` = subscribe `*/~meta` + liveliness `*` BEFORE `get ~meta?view=list` (no lost-update window), emit `Refreshed/Added/Changed/Removed/Disconnected`; `subscribe()` = `get ~val` (storage) + subscribe; `set/invoke` = `get` with payload + attachment.

## No reply: `timeout` or `disconnected`

A read under a link that has no reply asks for the link's token (`no_reply`, a liveliness get of 1 s). Three answers: the token (`timeout`), the end without it (`disconnected`), and no answer of the get itself, which Zenoh ends with its own `"Timeout"` reply: that is `timeout` too, never `disconnected`. A list of the links root stops reading a link only on `disconnected` (`LinkMeta::Gone`), and then nothing reads it again until its token changes (`docs/backlog.md` §6, 2026-12-31). Tests: `tests/route_gap.rs`; `testkit::tokens_unanswered` makes the next gets unanswered.

A router that answers nothing (measured through a relay that holds its bytes, `tests/route_gap.rs`): a `meta` under a link ends with `timeout` after the whole timeout plus the ask of 1 s (9.0 s of 8 s; 11 s of the default), whether the link is there or not. Before the rule above it ended with `disconnected` after half the timeout plus 1 s (5.0 s of 8 s), which was a guess. A router that answers says `disconnected` for a link that is not there in under 1 ms, and so does a client whose own router is gone. Not bounded on purpose: the caller's timeout is the bound.
