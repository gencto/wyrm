# crates/wyrm-client

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

List()/subscribe()/set()/invoke() as Streams

## First plan

3. `wyrm-client`: `list()` = subscribe `*/~meta` + liveliness `*` BEFORE `get ~meta?view=list` (no lost-update window), emit `Refreshed/Added/Changed/Removed/Disconnected`; `subscribe()` = `get ~val` (storage) + subscribe; `set/invoke` = `get` with payload + attachment.
