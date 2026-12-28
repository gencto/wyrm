# links/localfs

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

A host directory (disk, USB/SD, NFS/SMB/sshfs mount) on `std::fs` only (Linux/macOS/Windows/BSD): blocking calls under `timeout_ms`, confined to the resolved root (symlinks out never shown, swapped folders refused), portable names, atomic overwrite, `fsync`, `read_only`, root must be below the link's `allowed_roots` (bootstrap params, admin only; empty = none; never `/proc`, `/sys`, `/dev`), resolved through its existing part (`localfs::resolve`) and pinned by the probe and may not overlap the broker's `data_dir` (`Backend::check_place`, also before every probe); one hung call per directory (`Gate::for_root`), `check_place` async on the blocking pool
