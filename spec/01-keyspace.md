# 01 — Key-space

## Grammar
```
key        = "wy/" site "/" branch
site       = seg
branch     = "downstream/" link ("/" path)? ("/" suffix)?
           | "downstream/" site ("/connected")? ("/" suffix)?  ; downstream broker node
           | "upstream/" site ("/connected")? ("/" suffix)?    ; upstream broker node
           | "dataflows/" flowid ("/" ("~def" | "~meta" | "~val" | "~act/" name | "nodes/" seg "/" suffix | "progress/" seg "/" suffix))?
           | "storage" ("/" path)? ("/" suffix)?                ; broker storage (0.2.2)
           | "pub/" profile "/~meta"
           | "sys/" syspath
path       = seg ("/" seg)*
suffix     = "~meta" | "~val" | "~set" | "~act/" name | "~state" | "~busy"
seg        = 1*( ALPHA / DIGIT / "_" / "-" / "." )     ; no "/", no spaces, does not start with "~"
link       = seg ; = Link id, = cert CN
profile    = "wy:" seg ; or "<vendor>:" seg
```

## Reserved
- Suffixes `~meta ~val ~set ~act ~state ~def ~busy`; any segment that starts with `~` is a validation error in the SDK.
- The Zenoh special characters `* ** $* ? # @` are not allowed in segments; protocol names that have them are percent-encoded (`%2A`), and the SDK decodes them into `display`.
- `wy/<site>/downstream/<link>/~busy` (0.2.53) is a question of the broker to a link in a process of its own, never of a requester: which points does it put often? The answer is a value (03) with the array of their node paths, relative to the link, and `t` = the number of this list; `?rev=<t>` answers `status=ok` without a body when the list is the same. `t` is 0 until the link has told a point, and `rev=0` always gets the list. It has at most 10 000 paths of at most 512 bytes in 1 000 folders, whole folders only, the first by name. Restricted nodes are not named. A link that does not know the question answers `not_supported`, and nothing changes for it.
- The action `~remove` in `~act/` is reserved (removal of a node or an attribute).
- Only `wyrm-admin` writes the prefixes `wy/<site>/sys/` and `wy/<site>/pub/`.

## Full names
There are no virtual prefixes (`remote/`): a key has one name on every broker of the mesh and in the UI.

The sections of a site have full names, no abbreviations: `downstream`, `upstream`, `dataflows`, `sys`, `pub` (0.2.0; before it `down`, `up`, `flows`). The broker moves stored keys with the old names (grants, history watches) to the new ones; stored flows must be deployed again, because their proofs are signed for the old keys.

## Broker storage
`wy/<site>/storage/**` holds nodes and values that people create (as `/data` of a DSA broker, ADR 0017): folders, values of type `string`, `number`, `bool`, `array`, `map`, `binary`, `dynamic` with `~set`, and the actions `add_node`, `add_value`, `publish`, `delete`, `rename`, `duplicate`, `export`, `import`. Every action and `~set` needs `write`. The broker keeps the tree and the last values over restarts. The link id `storage` is reserved (0.2.2).

## Neighbour brokers
Downstream is what connects to the broker: links and the brokers of lower sites; their nodes are side by side in `downstream/`. The broker of a site `d` that connects to us is the node `wy/<site>/downstream/<d>`. Upstream are the brokers ours connects to: `wy/<site>/upstream/<u>`. These nodes are references, not copies: `is = wy:broker`, `attr.site`, `attr.root = "wy/<peer>"` and the bool point `connected` (liveliness `wy/<peer>/sys/broker`). The keys of a neighbour stay under its own name (`wy/<peer>/…`); a client follows `attr.root`. A link id cannot be the name of a downstream site.

Requests from above (0.2.3, ADR 0018; 0.2.9): an upstream may always send `~set` and `~act` to `downstream`, `dataflows`, `storage` of the lower site, and to `sys` only when the lower site has allowed it for this upstream (`allow_config`). The level on `downstream`, `dataflows`, `storage` is `write`; with `allow_config` it is `config` (link actions Export, Edit, Stop and so on), as on `sys`. The `ptok` of such a request has the `site` of the lower site and is signed by a key of the upstream. A broker publishes the keys that sign requests to lower sites in `wy/<site>/sys/signing_keys` (`{write: {<site>: [hex…]}, config: {…}}`: its own and those it took from its upstreams; in `config` only those from upstreams it has allowed `config`); the lower site trusts them only within their scopes and at their levels. The ACL does not let the action `hello` (link key, no `ptok`) through from above.

Flows from above (0.2.41, ADR 0075): a lower site may allow the flows of an upstream `config` actions on its `sys`, `downstream`, `storage` and `dataflows` (the last two since 0.2.48) with the switch `allow_flow_config` of that upstream (`peers.upstream[].allow_flow_config` in `wyrmd.json5`, `sys/upstream/<u>/allow_flow_config`, default false). It works only together with `allow_config`, and it is set only on the lower site itself, not by a request from above. `sys/signing_keys` has a third set `flow_config: {<site>: [hex…]}`: the flow key of the broker itself while it has a flow with targets on sites below, and the flow keys taken from upstreams the broker has allowed `allow_flow_config` (so each site in between decides for itself). The lower site trusts `flow_config` keys only from an upstream with both switches, at level `config`, within `wy/<site>/sys`, `wy/<site>/downstream`, `wy/<site>/storage` and `wy/<site>/dataflows` (`storage` and `dataflows` since 0.2.48, ADR 0075 amendment 2026-12-21), not in `upstream` and not in `pub`. In `dataflows` a flow from above only starts, stops, reloads or removes a flow (`<id>/~act/{start,stop,reload,remove}`) and, since 0.2.51, deploys one (`~act/deploy`, within the bounds of spec 06 "A deploy from above"); the engine refuses any other action (`permission_denied`). Since 0.2.51 such a flow also sets values there (`~set` in `sys`, `downstream` and `storage`). A flow key from above is never a proof key for a deploy and gives no `auth`. An answer without `flow_config` (a broker before 0.2.41) means an empty set.

## Selectors
`key?param=value&...`: parameters do **not** affect routing. Defined:
| Parameter | Where | Value |
|---|---|---|
| `view` | `~meta` | `list` \| `keys` \| `full` (default `full`) |
| `from`, `limit` | `~meta?view=list` | pagination; `limit` ≤ 1000 |
| `match` | `~meta?view=keys` | `is:<code>;type:<code>;unit:<str>;tag:<str>` (AND) |
| `depth` | `~meta?view=keys` | 1..∞ (default ∞) |
| `rev` | `~meta` | answer `status=ok,rev` without a body when nothing changed |
| `field` | `~set` | `cfg.<name>` \| `attr.<name>`: write metadata instead of the value |
| `history`, `since` | `~val` | `history=<from>..<to>` RFC 3339 (a date is its midnight UTC; an empty `<to>` is now) or `since=<from>` |
| `agg`, `window` | `~val?history` | `avg|min|max|sum|count|first|last|delta|and|or`; window `<n>s|m|h|d|w` (`5m`, `1h`) from `<from>`; `agg` without `window` gives one row for the whole range, `window` without `agg` gives the first value of each window |
| `limit` | `~val?history` | rows of the answer, 1..100 000 (default 10 000) |
| `close` | `~act/<a>` | `<rid>`: close the stream |
| `check` | `~act/<a>` | no value (0.2.33): check the call, do nothing (05 `check`) |
| `dry_run` | `sys/**/~act/*` | `true` |

History request (0.2.35): a `~val` selector with `history` or `since` has each parameter at most once and only these: `history` or `since` (not both), `agg`, `window`, `limit`. Parameters whose name starts with `_` belong to Zenoh, and the historian does not read them. A repeated or any other parameter is `invalid_parameter`: so the text of a value cannot add its own `limit` (review 2026-11-15, S2). The requester builds the selector from parsed values (time, rollup name, window in seconds, number), not from the text of the request.
