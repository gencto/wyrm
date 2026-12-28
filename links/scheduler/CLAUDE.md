# links/scheduler

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

Scheduler link (ADR 0022) as a portable App: embedded in every `wyrmd` at `downstream/scheduler` (`scheduler: {enabled, store_mb}`, id reserved, own key `link:scheduler` at write on `downstream`), packages `scheduler` (WASM) and `scheduler-process` (operator grants per target link); one wake heap + 30 s clock watchdog, ≤ 800 commands per event, node budget 9 500; targets (`read_back`/`feedback`/`ack`, write queue ≤ 50, retries, override until the next transition, restart records) are `config` actions and write only within their author's rights (`auth` kept with the target, `wyrm_link_api::Rights`, ADR 0029); guide `docs/scheduler.md`, demo load `examples/demo/scheduler-load.sh`
