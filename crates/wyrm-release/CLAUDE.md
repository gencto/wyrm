# crates/wyrm-release

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

- Cut out of `wyrm-admin` (ADR 0084); `wyrm_admin::release` re-exports it and adds `built` and `identity`, which read the SCHEMA of the admin's stores.
- Signed release documents and index, archives, the install layout, the update guard (ADR 0048, `docs/operations.md` §2, release side `packaging/wyrmd`). The guard runs before a broker does: nothing here may need a running one.
- Feature `testkit`: archives of any shape for the update tests of `wyrmd`.
