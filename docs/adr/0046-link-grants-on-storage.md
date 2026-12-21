# ADR 0046 — Link grants on the site's storage

Status: accepted (2026-11-13; decisions delegated under ADR 0029).

## Context

A link gets rights on other parts of its site through grants (`sys/links/<id>`
▸ Grant Access, a package's `requester`; ADR 0013): a path under
`wy/{site}/downstream` (any level up to `write`) or `wy/{site}/dataflows` (at
most `read`). `check_grant` refused every other root, `storage` included.

The demo bot of 2026-11-13 (DVPSM, `links/telegram`) needed storage: its
buttons and `/set` from the chat write the points of `storage/dvpsm/cmd`, and
its templates and chat users read `storage/dvpsm/**`. A flow reads and writes
storage with its deployer's rights; a link could not, so the buttons did
nothing and Invite User with a storage key failed with an empty
`PermissionDenied`. The only way round was a register link in `downstream`
mirrored into storage by a flow.

Storage (ADR 0017) is the site's shared folder tree, not one link's branch:
several flows, users and links keep values there side by side.

## Decision

1. `check_grant` takes `wy/{site}/storage[/…]` as a third root.
   - `list` and `read` on any path in it, the root included.
   - `write` only on a folder below the root (`wy/{site}/storage/<folder>[/…]`):
     one grant never lets a link write the whole of the site's storage. A link
     that writes several folders gets one grant each.
   - `config` stays for people, as everywhere.
2. The router ACL needs no change: grant rules are built from the path
   (`grant-<id>-*`).
3. The embedded storage link trusts a link's requester key (subject
   `link:<id>`) at the grant's level and only under the grant's path, beside
   the admin keys, the gateway, the flow key and upstream sites
   (`Control::requester_keys_under`). A grant change rebuilds the router, and
   the storage link starts again with the new keys.
4. A package may ask for storage in `requester` with the same rules.

## Consequences

- A chat bot, a report link or any requester can keep its working values in
  storage without a mirror flow.
- An operator who grants `write` on a folder lets that link change every value
  under it; the grant shows in Get Permissions and in the audit
  (`link_grant`) as before.
- Not changed: a link still never reaches `sys/**` and never writes flows.
- Tests: `registry::tests::link_grants` (paths and levels), e2e
  `link_grant_on_a_storage_folder` (writes its folder, refused in another,
  refused on all of storage).

## Amendment 2026-12-21: a limited key signs only for its subjects

A hardening of the limited keys (decided under ADR 0029). A `LimitedKey` had a
cap, scopes and, for a requester link's key, one exact subject. Every other
limited key signed for any subject. Each key now signs only for the subjects
its holder mints, so the audit and every responder read a `sub` the trust
list allowed.

1. `LimitedKey::subject` is a `Subject`: `Any`, `Is(<subject>)` or
   `Prefix(<text>)`. The SDK verifier counts an entry of the signing key only
   when it takes the token's `sub` (the cap, the signer's scopes and the cap
   of `auth` alike). A token whose key covers the request but signs for other
   subjects is refused with `permission_denied` (`Denied::Subject`) before
   any responder code runs; nothing of it is remembered.
2. `Caller::signer` is a `Signer`: the scopes as before, and `subjects`, the
   bindings of the entries that took the token. `Signer::bound_to(prefix)`
   tells a responder the caller's kind by the trust list, not by the token.
3. Bindings of the broker's keys:

   | Key | Trusted by | Subject |
   |---|---|---|
   | flow keys of upstream sites (`Control::upstream_flow_trust`) | admin, links, storage, flow engine | `Prefix("flow:")` |
   | this site's flow key | links, storage | `Prefix("flow:")` |
   | this site's gateway key, as a limited key | links, storage, the readers of `auth` (`section_keys`) | `Prefix("user:")` |
   | agent link key | links | `Is("ai:<link>")` |
   | requester keys, scheduler, DQL, history sinks | links, storage, admin (sinks) | `Is("link:<id>")` (as before) |
   | backup sender key | the host's file-store links | `Is("broker:backup")` (as before) |
   | admin and gateway keys of upstream sites (`Control::upstream_trust`) | admin, links, storage, flow engine | `Any` |

   The last row stays unbound: `sys/signing_keys` gives an upstream's admin
   and gateway keys in one set, and an admin key signs for any subject (an
   operator's `wyr token --subject`, an MCP server's agent subject). The
   gateway key where it is an admin key (the admin responder, the flow
   engine: ADR 0009) is not a limited key and is not bound either.
4. `hello` (process links): a key bound to a prefix goes in a new field
   `prefix_keys` as `[key, cap, scopes, prefix]`, and once more in
   `limited_keys` without its prefix. A link built before the field trusts
   the key as it did (for any subject); a link that knows the field drops one
   equal `limited_keys` entry per `prefix_keys` entry and trusts the key for
   its subjects alone. `bound_keys` is unchanged; the agent key moved into it.
   `hello` is not part of `spec/`: no spec version changes.

Consequences: the flow engine's rule for flows of upstream sites (ADR 0075,
amendment 2026-12-21, item 5) reads the signer's binding. A process link
built before this amendment keeps working and keeps the old behaviour for
prefix-bound keys (any subject, same cap and scopes) until it is rebuilt; it
no longer trusts an agent key if it was also built before `bound_keys`
(ADR 0013). Tests: `a_bound_key_signs_only_for_its_subjects`,
`auth_follows_the_entries_that_take_the_subject`, the verifier's oracle test,
`hello_keeps_key_prefixes`, `prefix_bound_keys_sign_only_their_kind_of_subject`
(wyrm-link-sdk), `hello_sorts_keys_by_their_binding`,
`flow_keys_from_above_need_both_switches` (wyrm-admin),
`flows_from_above_only_start_stop_reload_remove`,
`a_flow_key_from_above_signs_only_for_flows` (wyrm-flow).
