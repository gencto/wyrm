# crates/wyrm-schedule

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

Schedule model (ADR 0022): events (windows, moments), RRULE subset, priorities, special days; `state_at`/`next_transition`/`occurrences` in local wall time per IANA zone (bundled tzdb, DST gap → after, fold → earlier); export `wyrm-schedule/1`, DSA localschedule import; pure, no clock, builds for wasm32
