## What

<!-- What this pull request changes, in a few lines. Link the issue it closes ("Closes #123"). -->

## Why

<!-- The problem it solves, or the decision it follows (ADR, spec part, issue). -->

## How it was verified

<!-- The commands you ran and what they showed; tests added; a run against the demo or a link simulator. -->

## Checklist

<!-- Tick what applies; strike out or delete what does not. CONTRIBUTING.md has the rules. -->

- [ ] `cargo fmt --all --check`
- [ ] `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- [ ] `cargo test --workspace --all-features`
- [ ] `python3 tool/check_rust_rules.py`
- [ ] `spec/` changed: `spec/fixtures/gen.py` updated, fixtures regenerated, every SDK's fixture test passes, a line in `spec/CHANGELOG.md`
- [ ] A new architecture decision has its file in `docs/adr/`
- [ ] The guides in `docs/` say what changed for a user
- [ ] Code, comments, docs and commit messages are in English
- [ ] No secrets, and no security weakness described in public text (report it privately: `SECURITY.md`)
