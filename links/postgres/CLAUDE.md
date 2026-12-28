# links/postgres

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

History sync to PostgreSQL/TimescaleDB on `wyrm-history-sync`: v3 wire protocol, TLS by SSLRequest (`tls_upgrade`), SCRAM-SHA-256 (RFC 7677 vector), one upsert per batch (dedup of `(key, t)`), SQLSTATE classes; WASM package `postgres`, same code as a process
