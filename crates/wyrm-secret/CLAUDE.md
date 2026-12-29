# crates/wyrm-secret

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

- Cut out of `wyrm-admin` (ADR 0084), which re-exports the modules under their old names. The lowest of the four: it depends on none of the others.
- `secret`: the site CA and its certificates, tokens (argon2id), private directories and files (0700/0600). `eckey`: one EC key type. `keys`: a bundle of keys sealed by a passphrase. `nofollow`: every access to a link's private data (`O_NOFOLLOW`, one handle per entry).
- An error here never carries key text, also not through the text of a library's error.
