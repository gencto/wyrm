# crates/wyrm-client

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

List()/subscribe()/set()/invoke() as Streams

## First plan

3. `wyrm-client`: `list()` = subscribe `*/~meta` + liveliness `*` BEFORE `get ~meta?view=list` (no lost-update window), emit `Refreshed/Added/Changed/Removed/Disconnected`; `subscribe()` = `get ~val` (storage) + subscribe; `set/invoke` = `get` with payload + attachment.

## No reply: `timeout` or `disconnected`

A read under a link that has no reply asks for the link's token (`no_reply`, a liveliness get of 1 s). Three answers: the token (`timeout`), the end without it (`disconnected`), and no answer of the get itself, which Zenoh ends with its own `"Timeout"` reply: that is `timeout` too, never `disconnected`. A list of the links root stops reading a link only on `disconnected` (`LinkMeta::Gone`), and then nothing reads it again until its token changes (`docs/backlog.md` §6, 2026-12-31). Tests: `tests/route_gap.rs`; `testkit::tokens_unanswered` makes the next gets unanswered.
