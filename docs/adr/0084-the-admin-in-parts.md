# ADR 0084 — The admin's files and formats are crates of their own

- **Status:** accepted, built · 2026-12-28
- **Asked by:** the owner, 2026-12-28: fix what the modularity audit found.
- **Touches:** ADR 0002 and 0009 (the control plane), ADR 0011 and 0043 (packages), ADR 0048 (updates and backups), ADR 0082 (where shared code lives).

## Context

`wyrm-admin` was the largest crate of the broker, about 57 000 lines with its
tests. It held two kinds of code: the control plane (`Control`, the registry,
the supervisor, the ACL), and formats and files that know nothing of a running
broker: a CA, a package zip, a backup archive, a release. A change of a backup
section rebuilt and retested the supervisor.

## Decision

| Crate | Holds | Depends on |
|---|---|---|
| `wyrm-secret` | the site CA, tokens and passwords, EC keys, passphrase keys, reads that follow no symlink | |
| `wyrm-packages` | names of links and the broker's own links, what a package may reach, a zip checked and unpacked, download, git, the official manifest | `wyrm-secret` |
| `wyrm-backup` | the format of `.wyrm-backup` and `.wyrm-link`, the directory of restore points, the names of the control-plane stores | `wyrm-packages` |
| `wyrm-release` | release documents and index, archives, the install layout, the update guard | `wyrm-backup` |
| `wyrm-admin` | the control plane | all four |

The arrows go one way. A crate below the admin takes paths, bytes and plain
values, never `Control`, the registry or a Zenoh session. When one needs such
a thing, the admin reads it and passes the value: the SCHEMA numbers in a
release's identity are read by `wyrm_admin::release::built`, not by
`wyrm-release`.

The admin re-exports the modules under their old names
(`wyrm_admin::packages`, `wyrm_admin::release`), so the code above it sees one
control plane.

## Not done here

`Control` stays one type. Its `control/*.rs` files share its locks and its
order of steps (a restore stops links, writes the registry and starts them
again), so a cut there would replace methods with an interface that has one
implementation.

## Consequences

- Nothing changes on the wire, in the tree or on disk.
- A new part of the admin that is a format or a file goes into one of the four
  crates; a part that needs the registry or a session goes into the admin.
- 107 of the 322 tests run without building the control plane.

*If wrong:* the re-exports make it cheap to move a module back.
