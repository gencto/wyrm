# 02 — `~meta`

## Keys (CBOR map, integer keys)
| Key | Name | CBOR type | Required | Description |
|---|---|---|---|---|
| 0 | `is` | uint (is_code) or tstr | yes | the profile; uint is a code from `sys/codes`, tstr the full name (for codes the client does not know) |
| 1 | `type` | uint (type_code) | leaf | 0 null, 1 number, 2 string, 3 bool, 4 enum, 5 map, 6 array, 7 binary, 8 dynamic |
| 2 | `unit` | tstr or uint (unit_code) | no; also in `view=list` | the unit; a UI writes it after a numeric value (`21.5 °C`), not after an enum, bool or text |
| 3 | `enum` | array of tstr | type=4 | the enum values; `~val.v` = the index |
| 4 | `writable` | uint | no, default 0 | 0 never, 1 config, 2 write |
| 5 | `invokable` | uint | no, default 0 | lowest level for the actions: 0 never, 2 read, 3 write, 4 config |
| 6 | `cfg` | map (tstr keys) | no | system parameters: `precision min max interval_ms deadband retention_days restricted auto_group enabled` |
| 7 | `attr` | map (tstr keys) | no | user attributes |
| 8 | `actions` | map name → action | no | see below |
| 9 | `children` | array of tstr | container | ordered list of the children (only `view=full`) |
| 10 | `rev` | uint | yes | version of the meta, monotonic |
| 11 | `has_children` | bool | `view=list` | there are children now (of any kind) |
| 12 | `display` | tstr | no; also in `view=list` | = `attr.display`, repeated for `view=list`: the node's name for people (see "Names for people") |
| 13 | `has_override` | bool | `view=list/keys` | there are differences from the profile → `full` is worth fetching |
| 14 | `children_count` | uint | container | |
| 15 | `q` | uint | `view=list` | the current quality (so a UI shows the state without `subscribe`) |
| 16 | `has_history` | bool | `view=list` | `attr.history` is not empty: the node is recorded (a UI shows the history mark without a `~meta` per row) |
| 17 | `has_nodes` | bool | container; also in `view=list` | there is a child without `type` (a node, not a value) that this requester sees: only then the tree of a UI draws a triangle. The responder publishes the `~meta` of the container again when the field changes (a child added or removed, a value that became a node), so the parent's `list` gives `Changed` |

### action
```
{ "params": { <name>: <param-meta> }, "result": type_code | "stream" | "void", "stream": bool, "level": perm,
  "timeout_ms": uint, "display": tstr, "group": tstr }
param-meta = { 1: type_code, 3: [enum...], 2: unit, "default": any, "required": bool,
               "display": tstr, "description": tstr, "placeholder": tstr, "editor": tstr, "clears": bool }
```
Fields for a UI (as `$name`, `$actionGroup`, `$params` in DSA), all optional:
- `display` of an action is its name for people (`"Add device"`); the key in `actions` stays the key segment (`add_device`, spec 01).
- `group` is the menu in which a UI shows the action: `"new"` for actions that add children; `"edit"` for actions that change or remove the node itself; any other name is a submenu of its own; without `group` the action is at the top level of the menu.
- `display` of a parameter is the label of the field; the key of the parameter stays the name in `args`.
- `description` is a hint; `placeholder` is an example value in an empty field.
- `clears` (0.2.38): an explicit `null` of this parameter clears the field: a field of `edit` that can be removed, or a field whose `null` means "none" (the bounds of `add_watch` of the alarm link); spec 05, "Arguments of `invoke`". It is present only as `true`; without it `null` means "not given". A UI offers "Clear" only here.
- `editor`: `"password"`: the value is hidden, a UI does not show it and does not fill it in (a secret); `"textarea"`: multi-line text; `"file"`: a parameter of type `binary` whose value is the content of a local file the user picks (a UI may send such a call outside a WebSocket frame, ADR 0011); `"daterange"`: text `<from>/<to>` in RFC 3339, a UI offers ready ranges (today, yesterday, the last 7 days, …) and a choice of date and time (0.2.4); `"date"`: one moment in RFC 3339, a choice of date and time (0.2.4; also `attr.editor` of a storage value, ADR 0017); `"duration"`: a number of seconds, a UI lets people enter it with a unit beside it (s, min, h, d) and sends seconds (0.2.4). A UI ignores an unknown `editor`.

## Names for people (0.2.28, ADR 0042)
A key (of a node, an action, a parameter) is the name on the wire: a path segment or a name in `args`; it is not changed for its looks. People see `display`:
- **Node.** `attr.display` (and key 12 in `view=list`) is the optional name of a node for people (`t1` → `"Supply temperature"`). It is never part of a path: the path, the keys of `view=keys`, grants and references take only the key. The responder sets it at declare; in the driver framework the user can too: the optional parameter `display` in `add_*` and `edit` of a connection, a device and a point (`edit` without `display` keeps the name, `null` or `""` removes it; `edit` with `display` alone is a rename, the parameters stay; ≤ 128 bytes; the key `display` is reserved at these levels). A UI shows `display`, and without it the key.
- **Action and parameter.** `display` of the action and of the parameter. The responder SDK fills a missing `display` from the key by the rule below, so it is always there in `~meta`; an explicit `display` stays as it is. For a `~meta` of an older responder without `display` a client may derive the name from the key (the exact rule is `wyrm_core::display`).
- **The rule from the key** (`wyrm_core::display::humanize`): tokens between `_`, `-`, `.`; the first word with a capital, the rest in lower case; acronyms and names as in the list (`url` → `URL`, `id` → `ID`, `mqtt` → `MQTT`); a last token that is a unit (`ms`, `s`, `hz`, `mb`, `mib`, `kib`, `pct`, `days`, `us`) goes in brackets: `timeout_ms` → `Timeout (ms)`, `unit_id` → `Unit ID`, `add_device` → `Add device`.
- **The style of an explicit `display`**: sentence case, short, no full stop at the end, acronyms in capitals, units in brackets; an action starts with a verb (`Add connection`, `Read registers`), a parameter is a noun (`Poll rate (s)`). The values of an enum (`3`) and `group` are values on the wire, not names: a UI shows them as they are or by the same rule.

## Inheritance
A missing field is taken from the profile `is` (recursively through `extends` in the profile). A profile (`pub/<profile>/~meta`) is the same map as `~meta` plus the text key `"extends": tstr` (the name of the parent profile); the chain is ≤ 8, without cycles. `cfg`, `attr`, `actions` are merged by key (the node's own win); `is`, `rev`, `children` and the fields of `view=list` are not inherited. Only `wyrm-admin` writes `pub/**`; `?expand=true` gives a profile with its chain already merged. The responder's SDK answers with an **expanded** `~meta` in `view=full` only on `?expand=true`; by default only the own fields (to save bytes).

## `view=list`
The answer is a **CBOR array** of maps of the children with the keys `{0,1,2?,4?,10,11,12?,13?,15?,16?,17?}` (the child's own fields, without the profile); the order is that of `children`. Pagination by `from/limit`.

## `attr.history`
An array of the keys of the stores that record this point (as `@@getHistory` in DSA). A key under `wy/<site>/sys/history/` is the historian of the site's broker: for a point of its own site it answers on the keys of the point itself (`<point>/~val?history=`, spec 01/03; rights as for reading the value), and on the key of the watch (`<store>/~val?history=`) for any point it records; a point of a site below is read only there (ADR 0020). Such an `attr.history` is laid not by the link's broker but by the site that records: its gateway merges `sys/overlays/.sites` into the `meta`/`list` of the nodes of other sites. Any other store answers on `<store>/~val?history=` itself. The broker lays `attr.history` over the link's `~meta` (an overlay, ADR 0016); the link's own `attr.history` is merged with it (union).

## `view=keys`
The answer is a CBOR array of tstr with prefix compression: an element that ends with `/` pushes a prefix, an empty `""` pops one, any other is a full key under the current prefix. The responder applies the `match` filter.

## Patch
A `put ~meta` on a change is `{10: rev, "patch": {<key>: <value>, ...}}`; without `"patch"` it is the full `~meta`. A requester that sees `rev` ≠ `last_rev+1` does `get ~meta`.

Fixtures: `meta_number_full`, `meta_folder_full`, `meta_action_ui`, `meta_profile_only`, `meta_view_list`, `meta_view_keys`, `meta_patch`, `profile_extends`.
