# crates/wyrm-state

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

WAL (CBOR, HMAC-chain, CRC/record) + postcard snapshot; `apply_batch` = group commit (same bytes, one `fsync` per batch; the anchor announces a batch as `<lsn> <mac> +<n>`; a failed write is cut back or the store refuses writes, `StateError::Broken`; `Store::with_probe` under feature `testkit`); the audit journal is written by one thread through it (`wyrm_admin::journal`: bounded queue 1024, batch ≤ 256, `Control::record` returns after the `fsync`, link records queued unacknowledged; record by record with the plain anchor while the previous version may start next (`UpdateFile::previous_may_start`: trial, rollback asked, not settled), ADR 0048; `wyrmd user …` through `audit::AuditJournal`; `docs/operations.md` §1)
