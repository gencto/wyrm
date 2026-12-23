# 03 — `~val`

```
{ 0: v, 1: q, 2: t }
```
| Key | CBOR type | Description |
|---|---|---|
| 0 `v` | by `~meta.type`: float64/int → number; tstr → string; bool; uint → enum index; map; array; bstr → binary; any → dynamic; null | the value |
| 1 `q` | uint | 0 good, 1 uncertain, 2 bad |
| 2 `t` | uint | uhlc timestamp of the source, Unix microseconds |

The extended quality code (`bad/disconnected`, `uncertain/stale`, …) is **not here** but in the attachment, key 1 (`qual`), because it is rarely needed.

## Rules
- `t` is the time of the **measurement**, not of the publication. If the source has no time, it is the time on the connector's side.
- Numbers: an encoder writes the shortest form (int if whole; float32 if it is exact, option `cfg.precision`; else float64). A decoder accepts any.
- An empty `~val` (a node without a value) is not published.
- Containers have no `~val`.

## History
`get ~val?history=...` (parameters in 01) → a CBOR array of rows `[t, v, q]` in time order (an array, not a map: more compact for thousands of points); with `agg` or `window` → `[t_start, value]` (without `q`; a rollup skips `bad`).
- The historian of the broker answers (`sys/history`, ADR 0014), only for points it records. The owner of the value (since 0.2.40, ADR 0054) or the broker's storage answers the same request with the last value (a map): a client takes only the arrays (`ConsolidationMode::None`).
- The answer is one or more replies, each an array (≤ 5000 rows); the client joins them by the time of their first row. The point is recorded but the range has no rows → one empty array. Nobody records the point → no array at all.
- An error (the range, `agg`, `window`, a wildcard in the key, a range for which the historian would have to read more than 5 000 000 units (a decoded sample or a block header counts as one; a block folded from its header without decoding counts as one), a busy historian) → a reply without a payload, with the attachment `status` (04).
- The rights are as for `subscribe`: the ACL of the session on the point's `~val`; no `ptok` is needed (05).

Fixtures: `val_*`, `hist_raw`, `hist_agg`.
