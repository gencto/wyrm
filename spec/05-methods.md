# 05 — Methods

| Method | Zenoh | Request payload | Answer | `ptok` |
|---|---|---|---|---|
| `list(path, from, limit)` | `get path/~meta?view=list` + `subscribe path/*/~meta` + liveliness-subscribe `path/*` | — | array (02-meta) + events after it | only `cfg.restricted` |
| `meta(path)` | `get path/~meta[?rev=]` | — | map or `status=ok,rev` without a body | only `cfg.restricted` |
| `resolve(path, match, depth)` | `get path/~meta?view=keys&match=&depth=` | — | array of tstr (compressed) | only `cfg.restricted` |
| `subscribe(pattern, qos)` | `get pattern/~val` (the owner of the value or the broker's storage, 0.2.40) + `subscribe pattern/~val` | — | `Stream<Sample{key, v, q, t}>` | no (ACL of the session) |
| `history(path, from, to, agg?)` | `get path/~val?history=` | — | array (one or more replies, 03) | no (ACL of the session on `~val`, as `subscribe`) |
| `set(path, v)` | `get path/~set` | `{0: v}` | attachment `status` | yes |
| `set_meta(path, field, v)` | `get path/~set?field=` | `{0: v}` | `status` | yes (config) |
| `invoke(path, action, args)` | `get path/~act/<a>` | map args (tstr keys) | one answer or a stream | yes |
| `close(path, action, rid)` | `get path/~act/<a>?close=<rid>` | — | `status=closed` | yes |
| `check(path, action, args)` | `get path/~act/<a>?check` | map args, as `invoke` | `status=ok` without a body, or the refusal the action would give | yes |

## Arguments of `invoke` (0.2.38)
The responder checks the arguments against the action's `~meta` (`actions.<a>.params`) before the driver sees them: there is no name the action does not declare (`unknown param <name>`); every `required` one is there (`missing <name>`); every value has the declared type. A `null` of an optional parameter passes without a type check, and the action says what it means: a parameter with `"clears": true` (spec 02: a field of `edit` that can be removed, or a field whose `null` means "none") is cleared by it (a missing field stays as it is); for every other parameter `null` means "not given", as if it were missing. A `null` of a required parameter is checked against its type (`dynamic` takes it as a value).

## `check` (0.2.33)
The responder checks the call as the action would take it: `ptok` and level, the arguments against the action's `~meta`, and then the driver's own reading of the arguments (their form, the author's rights, the recipients). It does nothing: no write, no command, no change of state; whatever the driver asked of its host during the check is dropped. A refusal is the one the action would give (the same status and text); success is `status=ok` without a body. The audit has a record of its own, `check`.

A responder that answers `check` has `attr.check = true` in the `~meta` of its root (`wy/<site>/downstream/<link>`, `sys`, `dataflows`, `storage`). A requester sends `?check` only to such a responder: an older one does not know the parameter and would run the action. Without `attr.check` the check ends at the action's `~meta`, on the requester's side.

A WASM component of the world `wyrm:app` 0.3.0 has no check call: its check ends at the action's `~meta` (the host does it); its own reading comes with the next world.

## Streams (`actions.*.stream = true`)
- `mode="reply"` (default): N answers to one query, the same `rid`, `seq` grows from 0, the last one has `last=true`. Each answer resets the query timeout on the requester's side.
- `mode="topic"`: the first answer is `{status: initializing}` with the payload `{"stream": key}`; the requester subscribes; the responder publishes on `key`; `close` stops it; the responder deletes the key.

## Timeouts
The default of `get` is 10 s; `initializing` extends it; `invoke` with `actions.*.timeout_ms` overrides it. No answer at all → the SDK maps it to `disconnected` **only if** the owner's liveliness is absent, else to `timeout`.

## QoS
| Zenoh | `~val` | `~meta` | `~set/~act` | audit/metrics |
|---|---|---|---|---|
| Priority | Data | DataHigh | InteractiveHigh | Background |
| CongestionControl | Drop | Block | Block | Drop |
| Reliability | per `cfg.qos` (default BestEffort) | Reliable | Reliable | BestEffort |
| express | false | false | true | false |

## Transport errors and application errors
Application: `status ≥ 0x20` in the attachment. Transport: no reply or a broken session → the SDK, not the responder.
