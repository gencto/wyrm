# crates/wyrm-backup

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

- Cut out of `wyrm-admin` (ADR 0084), which re-exports the modules under their old names.
- `backup`: the format alone (sections, seals, the authenticated manifest, limits). Taking a backup and applying one are `wyrm-admin` (`control/{backups,restore,restore_broker}.rs`). `restore_point`: the directory of a link's restore points. `stores::ControlStore`: which stores the control plane has, by name; a release and a backup both name them.
