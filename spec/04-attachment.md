# 04 — Attachment

A CBOR map with integer keys. A missing attachment = `{}`.

| Key | Name | Type | Direction | Description |
|---|---|---|---|---|
| 0 | `status` | uint | reply | the code; **required in every answer** to `~set`, `~act`, `~meta` get |
| 1 | `qual` | tstr | both | extended quality code `bad/disconnected` |
| 2 | `ts` | uint | both | for a raw payload without `{v,q,t}` |
| 3 | `refreshed` | bool | reply | |
| 4 | `ptok` | bstr | request | see below |
| 5 | `maxperm` | uint | request | 0..4 |
| 6 | `audit` | tstr | reply | |
| 7 | `err` | tstr | reply | |
| 8 | `rev` | uint | both | |
| 9 | `rid` | uint | both | correlates a stream |
| 10 | `seq` | uint | reply | |
| 11 | `last` | bool | reply | |
| 12 | `origin` | tstr | both | `user:<id>` \| `flow:<id>` \| `link:<id>` \| `svc:<id>` \| `broker:<site>`: trusted only with a valid `ptok` or a CN session; with a `ptok` the responder accepts only `origin == sub` or `<sub>/...`, else it puts `sub` in its place |
| 13 | `trace` | bstr(16) | both | |
| 14 | `enc` | tstr | reply | `zstd`: the payload is compressed |

## Statuses
| Code | Name | Code | Name |
|---|---|---|---|
| 0x00 | ok | 0x24 | busy |
| 0x01 | initializing | 0x25 | internal_error |
| 0x02 | refreshed | 0x26 | not_supported |
| 0x08 | not_available | 0x27 | not_found |
| 0x10 | closed | 0x28 | timeout |
| 0x20 | disconnected | 0x29 | out_of_range |
| 0x21 | permission_denied | 0x2A | rate_limited |
| 0x22 | invalid_message | 0x40–0x4F | user-defined |
| 0x23 | invalid_parameter | 0x2B | resource_exhausted |
`resource_exhausted`: a limit of the executor is reached (nodes, timers, subscriptions, requests in flight, commands per event, storage quota; ADR 0023); a retry does not help until something is freed. `rate_limited`: a later retry helps.

Group: `< 0x10` is success or progress; `0x10–0x1F` is closing; `≥ 0x20` is an error.

## `ptok v1`
```
ptok = version(1 byte = 0x01) || claims(CBOR) || sig(64 bytes, Ed25519 over version||claims)
claims = { "sub": tstr, "roles": [tstr], "grants": [ {"k": key_expr, "p": perm} ],
           "max": perm, "iat": uint, "exp": uint, "jti": bstr(16), "site": tstr,
           ? "auth": [ {"k": key_expr, "p": perm} ], ? "args": bstr(32) }
```
`auth` (optional, since 0.2.10): all grants of the caller on this site. Only tokens for actions (`~act/*`) carry it. It **never** gives a right to the request itself: only `grants` does. A responder that acts in the name of the caller (DQL, scheduler) checks against it the keys the caller named in the arguments. The SDK bounds each grant of `auth` as it bounds the effective level: `min(p, max, attachment.maxperm, cap of the key)`, and for a limited key (`LimitedKey`) it keeps only the keys within its scopes. A token without `auth` means that the rights of the caller are unknown; a responder that needs them refuses.

`args` (optional, since 0.2.14): SHA-256 of the request body (the payload of `~set` or `~act/*`, byte for byte as sent). A token with `args` is valid only for this body: the responder's SDK computes the SHA-256 of the payload it received and answers another body with `permission_denied`; such a token is then used up (its `jti` is remembered), and a second try with it is refused too. So a person approves exactly the arguments a dry run showed, not what the client sends later (`wyrm-mcp` accepts an approval only with `args`; `wyr token --args-sha256`). Without `args`: any body.
The check by the responder, in this order: version == 1 → sig by a public key of the admin (no kid is needed: one active key + one previous key) → `exp > now` → `site` == its own → the first `grants[i].k` that matches the key of the request (Zenoh key-expr intersect) → `jti` not in the replay cache → `effective = min(p, max, attachment.maxperm)` → `effective ≥ required`. Any refusal → `permission_denied`, without details in `err` (the responder may write the reason to its own log). A refusal the responder gives after this check by a rule of its own (a key outside the link's grants, a key outside the author's rights, an action that writes outside the node the right was given for; 0.2.32) says in `err` what it is: so a person can correct the request.

A responder without a list of trusted keys (0.2.50): a responder that takes the list of trusted keys from the broker (a process link) has no list from the moment the broker is gone (liveliness `wy/<site>/sys/broker`) until the answer to its next `hello`. In this time it checks no token at all. A request with a `ptok` gets `busy` with the reason in `err`, not `permission_denied`: the refusal says nothing about the token. The responder does not run the request and does not remember the `jti`. The requester repeats the request with the same token or a new one. The responder serves a request without a `ptok` as always.

`jti` (0.2.11): a token is single-use for each responder. The responder remembers the `jti` until `exp` and refuses it the second time. The memory is in the process: after a restart of the responder a token it has seen passes again until its `exp`. So `exp` cannot be further than 15 min from `now` (else `permission_denied`). When the cache is full (65 536 tokens that have not expired), the responder refuses new tokens and does not forget old ones.

`jti` (0.2.12): the responder remembers the `jti` only after it has found a grant for the key of the request. A token without such a grant is refused and takes no place in the cache. One `sub` takes at most a quarter of the cache (16 384 tokens that have not expired). When its share is full, the responder refuses new tokens of this `sub`, and other `sub`s pass.

Length (0.2.36): a `ptok` (version, claims and sig together) has at most 65 536 bytes. The responder refuses a longer token (`permission_denied`) before it checks the signature: each step of the check costs in proportion to the length, and the signature of an unnamed key is checked with every trusted key. Whoever makes tokens does not make a longer one.

Fixtures: `att_*`, `ptok_claims_v1`, `ptok_claims_auth`.
