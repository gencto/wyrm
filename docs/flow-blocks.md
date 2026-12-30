# Logic blocks in dataflows

Logic blocks are node types of a dataflow (`dataflows/<id>/~def`, spec 06) for
small calculations: variables, arithmetic, comparisons, a hub, a stopwatch and
text. They sit beside `expression`, `scale`, `window` and the other node types,
and the editor shows them in its palette (`dataflows/~act/node_types`).
ADR 0032 records the rules below.

## How a block works

1. A block keeps the last sample of each input port.
2. A parameter has a value from the node's config (or its default). Where the
   block has the port `in.<parameter>`, a sample there replaces that value.
3. Blocks with variable inputs take the config list `inputs` (default
   `["0", "1"]`, at most 64 names `[A-Za-z0-9_]+`). Each name is a port
   `in.<name>`. A name may not be a parameter's name.
4. Any sample on an input calculates the block.
5. An operand input (`in`, `in.<name>`) can hold a constant: the config key
   `values: {"in.0": 5}` (spec 06 0.2.19). The constant is the input's value
   until a sample on that input replaces it. A parameter's port, `reset` and
   the variables take no constant (a parameter's config is its constant).
   `now` takes none either: its `in` is only a trigger (spec 06 0.2.30).
   When a block calculates from its constants alone, see "What calculates at
   start".
6. An output is sent only when its value or its quality changed. Events
   (`on_change`, `on_loop`) are always sent: `{event: <port>, id: <n>}`.
7. Quality is the worst quality among the inputs that have a sample. The time
   is the latest of their times.

## What calculates at start (spec 06 0.2.30)

A block that has only typed values must show a result: `add` with 2 and 3
shows 5, a CSV typed into `table_from_csv` shows its table. The rule
(2026-11-11, it narrows ADR 0032 §5):

1. The variables (`number`, `string`, `bool`, `table`) and `constant` send
   their value at start, as `const` does.
2. A **pure** block with **no wired input** calculates once at start from its
   constants and its parameters. "No wired input" means no edge into any of
   its ports: an operand, a parameter's port and `reset` count.
3. A block with at least one wired input waits for its first sample, as
   before. Its constants are used when that sample comes. A sample from a
   block of rule 2 is such a sample: the blocks after it calculate from it.
4. `now` gives the time at start when its `interval_ms` is above 0 (see
   "Date and time").
5. Every other block waits for its first sample, wired or not.

A pure block is a function of its inputs and parameters only: no state, no
events, no clock of its own. These 81 types are pure:

| Section | Types |
|---|---|
| Math | `add`, `subtract`, `multiply`, `divide`, `max`, `min`, `abs`, `round`, `modulo`, `stats`, `factorial`, `log`, `power`, `root`, `bound`, `round_up`, `round_down` |
| Trigonometry | `sin`, `cos`, `tan`, `cot`, `asin`, `acos`, `atan`, `to_degrees`, `to_radians` |
| Statistics | `average`, `median`, `mode`, `std_deviation`, `variance` |
| Logic | `not`, `if`, `case`, `select` |
| Text | `concat`, `length`, `substring`, `replace`, `split`, `join`, `format_number`, `parse_number`, `left`, `right`, `trim` |
| Codecs | `base64_encode`, `base64_decode`, `url_encode`, `url_decode`, `to_camel_case`, `from_camel_case`, `hash`, `json_parse`, `json_stringify` |
| Data | `make_object`, `make_array`, `get` |
| Date and time | `date_time`, `date_format`, `date_parse`, `date_math`, `date_range` |
| Tables | `table_from_csv`, `table_to_csv`, `table_from_json`, `table_to_json`, `table_map_columns`, `table_sort`, `table_filter`, `table_group_by`, `table_join`, `table_append`, `table_rollup`, `table_aggregate`, `table_select_rows`, `table_select_columns`, `table_columns`, `table_row_cells`, `table_transpose`, `table_from_map` |

These never calculate at start by rule 2, because they keep state, fire
events, keep time or route: `counter`, `toggle`, `changed`, `rising_edge`,
`falling_edge`, `event_gate`, `sample_and_hold`, `debounce`, `throttle`,
`stopwatch`, `hub`, `trace`, `catch_error`, `router`, `table_recorder`,
`table_page`, the table editors (`table_add_row`, `table_edit_rows`,
`table_remove_rows`), and `now` (rule 4). Node types that are not logic blocks
(sources, readers, `expression`, `filter`, `scale`, `deadband`, `latch`,
`delay`, `window`, `publish`, `set`, `invoke`, `wasm`) take no
operand constants and keep their own rules.

`date_range` with a relative range (`today`) reads the clock, as it does on
its own tick: when the day changes, its new range is an ordinary sample.

A sample of rules 2 and 4 is **made of constants** (`Msg::constant` in the
engine). It is also born at the start (ADR 0040 §2), and so is everything a
node sends while it handles it: the runtime carries both marks on. Such a
sample runs no command. It only gives the field its value: `trigger`,
`auto_run`, `arg.<name>`, and also `in` of `set` and `invoke`.

A block fed at start by a pure block and by a read or a variable calculates
twice, in the order the two samples come. Only the read's or the variable's
result can write through `in` of a command, so the value written at deploy may
lack the constant. The next real sample writes the right value.

WARNING: a variable's start value is born at the start, but it is not made of
constants. Wired to `in` of a `set` or an `invoke`, it still writes at
deploy, at a hot swap and at a restart (ADR 0038 §6), and so does the first
value of a `subscribe`. A pure block with no wired input never does: put the
value in the block, not in a variable, when the flow must not act at deploy.

## Numbers and conversions

- A number stays an integer while the result fits: `add`, `subtract`,
  `multiply`, `abs`, `round` to 0 places and `modulo`'s quotient. On an
  overflow the result is a float.
- `divide` always gives a float.
- A result that is not finite (a division by 0, an overflow of a float) is
  `null`.
- Text that parses is a number (`" 5 "` → 5, `"2.5"` → 2.5). `true` is 1 and
  `false` is 0. Other values are not numbers and are left out of a sum or a
  product.
- As a bool: a number is true unless it is 0. Text is false when it is
  `false`, empty or `0`, else true. `null` is false. A list or a map is true.

## The blocks

Parameter names are snake_case, as every other node type's.

### Variables

| Type | Inputs | Outputs | Parameters |
|---|---|---|---|
| `number` | `in` | `out` | `value` (default 0) |
| `string` | `in` | `out` | `value` (default empty) |
| `bool` | `in` | `out` | `value` (default false) |

A variable sends `value` at start. A sample on `in` replaces it, converted to
the variable's type, and goes out when it differs. A `string` longer than 4 KiB
is `null`.

### Math

| Type | Inputs | Outputs | What it gives |
|---|---|---|---|
| `add` | `in.<inputs>` | `out` | The sum; no number at all gives 0. |
| `subtract` | `in.<inputs>` | `out` | The first minus the others; no number gives `null`. |
| `multiply` | `in.<inputs>` | `out` | The product; no number gives `null`. |
| `divide` | `in.<inputs>` | `out` | The first divided by the others, as a float. |
| `max`, `min` | `in.<inputs>` | `out` | The largest or the smallest number. |
| `abs` | `in` | `out` | The absolute value. |
| `round` | `in`, `in.precision`, `in.min_precision` | `out`, `text` | Rounded to `precision` places (0 to 20, default 0: an integer). Halves round away from 0. `text` (spec 06 0.2.21): the same number as text with `precision` places, its trailing zeros trimmed down to `min_precision` places (default: `precision`). |
| `modulo` | `in`, `in.modulo` | `quotient`, `remainder` | The quotient as a whole number toward 0, and a remainder that is never negative (`-7` by `3`: `-2` and `2`). By 0: both `null`. |
| `scale` | `in`, `in.input_min`, `in.input_max`, `in.output_min`, `in.output_max` | `out`, `input_out_of_range` | See below. |

`scale` is `k × in + b` (defaults 1 and 0). When one of `input_min`,
`input_max`, `output_min`, `output_max` is set in the config or arrives on its
port, `in` is first mapped from `input_min`…`input_max` to
`output_min`…`output_max` (defaults 0, 1, 0, 100), and `input_out_of_range`
says whether `in` was outside the input range. A `scale` without them stays
linear, as before.

### Logic

| Type | Inputs | Outputs | Parameters |
|---|---|---|---|
| `not` | `in` | `out` | — |
| `if` | `in.op`, `in.then`, `in.else`, `in.<inputs>` | `out` | `op`, `then` (default true), `else` (default false), `inputs` |
| `hub` | `in.ignore_null`, `in.<inputs>` | `out`, `index`, `on_change` | `ignore_null` (default true), `inputs` |
| `stopwatch` | `reset`, `in.enabled`, `in.interval`, `in.step`, `in.modulo`, `in.loop`, `in.reset_value` | `out`, `on_loop` | the same names |
| `trace` | `in.tracing`, `in.msg`, `in.<inputs>` | — | `tracing` (default true), `msg` (default `trace`), `inputs` |
| `case` | `in`, `in.op`, `in.else`, `in.<inputs>` (pairs) | `out` | `op` (default `=`), `else` (default null), `inputs` |

`if` sends `then` when the inputs pass `op`, else `else`:

- `=` (default): all inputs are equal; the same number in another form counts
  (`"5"` and `5`);
- `and`, `or`: of the inputs as bools;
- `>`, `<`, `>=`, `<=`: between each input and the next (`in.0 > in.1 > in.2`);
  fewer than two inputs do not pass;
- `!=` (spec 06 0.2.21): the first input equals none of the others;
- `contains`, `starts_with`, `ends_with`: the first input as text with any of
  the others as text (a `null` other never matches).

`case` (spec 06 0.2.21) compares `in` with case values and
sends the value paired with the first case that matches, else `else`
(default `null`). Its variable inputs come in pairs: the first of a pair is a
case, the second what it gives. Give them constants in `values`:

```json5
{ type: "case", op: ">=", inputs: ["c1", "v1", "c2", "v2"],
  values: { "in.c1": 90, "in.v1": "high", "in.c2": 10, "in.v2": "normal" },
  else: "low" }
```

`op` is `=`, `!=`, `>`, `<`, `>=`, `<=` (as numbers; `=` and `!=` as `if`'s
`=`), or `contains`, `starts_with`, `ends_with` (as text; an empty case text
matches nothing), or `regexp` (spec 06 0.2.29: a bounded pattern, see "Text
and codecs"). An input left without a pair is not used.

`hub` sends the input that changed last: its value on `out` (also when it is
the same value as before), its place in `inputs` on `index`, and an event on
`on_change`. With `ignore_null`, a `null` is not passed.

`stopwatch` counts while `enabled`:

1. Every `interval` seconds (at least 0.05; its clock ticks every 50 ms) it
   adds `step` to the count and sends it on `out`.
2. With `modulo` above 0, a count that reaches `modulo` starts again from the
   remainder and sends an event on `on_loop`. With `loop` false it stops at
   `modulo` and switches itself off until `enabled` comes again.
3. Any sample on `reset` sets the count to `reset_value` and sends it at once.
4. A hot swap keeps the count.

`trace` writes `msg` and the values of its inputs to the broker log.

CAUTION: `trace` writes at the level `trace` only, as every log line that
holds values. Set the broker's `sys/log_level` to `trace` to see its lines,
and set it back after.

### Text

| Type | Inputs | Outputs | What it gives |
|---|---|---|---|
| `concat` | `in.strict`, `in.<inputs>` | `out` | The inputs as one text; a missing input is empty text, or with `strict` the result is `null`. A text longer than 4 KiB is `null` with quality `bad`. |
| `length` | `in` | `out` | The characters of a text, the items of a list, the entries of a map or the bytes of binary; else `null`. |

### The second set (spec 06 0.2.25, ADR 0040 §4)

Every parameter below has the port `in.<parameter>`.

| Type | Inputs | Outputs | Parameters and what it gives |
|---|---|---|---|
| `substring` | `in` | `out` | `start` (default 0), `length` (default: to the end), counted in characters. |
| `replace` | `in` | `out` | `from`, `to`: every `from` in the text becomes `to`. Plain text, no pattern. An empty `from` replaces nothing. |
| `split` | `in` | `out` | `separator` (default `,`): a list of texts, at most 1000. An empty separator gives one item. |
| `join` | `in` (a list) | `out` | `separator` (default `,`): the items as one text. |
| `make_object` | `in.<inputs>` | `out` | A map: each input's name is a key. Use it for a map argument of an action. |
| `make_array` | `in.<inputs>` | `out` | A list of the inputs, in their order. |
| `get` | `in` | `out` | `path` (default empty): the value at `a.b.0` inside a map or a list; a number is an index. `null` when it is not there. |
| `stats` | `in` (a list) | `min`, `max`, `avg`, `sum`, `count` | The numbers of the list. An empty list gives `count` 0 and `null` for the others. |
| `changed` | `in` | `on_change` | An event when `in` differs from the sample before. The first sample only starts it. |
| `rising_edge` | `in` | `on_edge` | An event when `in` becomes true. Nothing before counts as false. |
| `falling_edge` | `in` | `on_edge` | An event when `in` becomes false after it was true. |
| `counter` | `in`, `reset` | `out` | `step` (default 1), `initial` (default 0): each sample on `in` adds `step`; `reset` (a trigger port) goes back to `initial`. |
| `toggle` | `in`, `reset` | `out` | `initial` (default false): each sample on `in` flips the bool. |
| `sample_and_hold` | `in`, `trigger` | `out` | The value `in` has when `trigger` fires (a trigger port). |
| `select` | `in.<inputs>` | `out` | `index` (default 0): the input at that position, from 0; `null` when there is none. |
| `debounce` | `in` | `out` | `ms` (default 500): the last value, once `ms` passed without another. |
| `throttle` | `in` | `out` | `ms` (default 500): the first value at once, then the latest at the end of each period. |

- A text result longer than 4 KiB, and a `split` of more than 1000 parts, is
  `null` with quality `bad`.
- `changed`, `rising_edge`, `falling_edge`, `counter`, `toggle` and
  `sample_and_hold` do not act on a value that exists because the flow started
  (a variable's start value, the first sample of a `subscribe`). Such a value
  only gives the block where it starts from. So these blocks are safe in front
  of a `trigger`.
- `counter` and `toggle` keep their state across a hot swap.
- `reset` and `trigger` of these blocks are trigger ports: see "Trigger ports".
- A number that is not finite (NaN, infinity) is no number for a block. On a
  parameter's port it is ignored, and the last good value stays.
- `debounce` and `throttle` send their value at most a quarter of `ms` late
  (5 to 50 ms).

Readers:

| Type | Inputs | Outputs | Parameters |
|---|---|---|---|
| `load_value` | `trigger`, `in.key`, `in.interval_ms`, `in.auto_run`, `in.enabled` | `out`, `ok`, `error`, `running`, `last_run` | `key`, `key_scope`, `interval_ms` (default 0), `auto_run` (default true), `enabled` (default true) |
| `list_children` | `trigger`, `in.path`, `in.interval_ms`, `in.auto_run`, `in.enabled` | `out`, `ok`, `error`, `running`, `last_run` | `path`, `path_scope`, `interval_ms`, `auto_run`, `enabled` |

- `load_value` reads the stored value of a point once. `out` carries it with
  its quality and time. A point without a stored value gives `error` with
  `not_found`.
- `list_children` gives a list of rows, one per child:
  `{name, path, type, display, is, unit, writable, has_children}` (`type`,
  `display`, `is` and `unit` only where the child has them). At most 1000 rows.
  The deployer, and whoever watches the flow, must read the children
  (`<path>/*`) as well as the node: one child that is denied refuses the block.
- `auto_run` reads at the start and when the key changes. A read is no command,
  so it may run at deploy. `trigger` reads on an event or a changed value;
  `interval_ms` reads every period.
- `key` and `path` take another key on their port inside `key_scope` or
  `path_scope`, as `subscribe` does (see "A key from a port"). A refused key is
  an `error` event with `invalid_parameter`.

## The third set (spec 06 0.2.29, ADR 0044)

These blocks add math, text, time, events, tables and two readers (70 types,
125 in all). Every parameter has the port `in.<parameter>`, except `inputs`, a scope and a rhai
script. The rules of "How a block works" apply: change-only outputs, the worst
quality, and "What calculates at start": a pure block of this set with no
wired input calculates at start, the others wait for a sample.

### Math, rounding and number formatting

| Type | Inputs | Outputs | Parameters and what it gives |
|---|---|---|---|
| `constant` | — | `out` | `name` (default `pi`; `e`, `sqrt2`, `ln2`, `ln10`, `log2e`, `log10e`). Sent at start, as a variable. |
| `factorial` | `in` | `out` | `n!` of the whole part of `in`. Below 1: 1. An integer up to 20!, a float up to 170!, above that `null`. |
| `log` | `in` | `out` | `base` (default 10). `in` at most 0: `null`. |
| `power` | `in` | `out` | `exponent` (default 2). An integer stays an integer while it fits. |
| `root` | `in` | `out` | `degree` (default 2). A negative `in` has a root for an odd whole degree (−8, 3: −2); else `null`. An exact root is a whole number (27, 3: 3). |
| `bound` | `in` | `input_out_of_range`, `out` | `min`, `max` (none: that side is open). `max` applies first, then `min`, so `min` wins when it is above `max`. |
| `round_up`, `round_down` | `in` | `out`, `text` | `precision` (0…20, default 0). `text` has exactly `precision` places. |
| `format_number` | `in` | `out` | `format` (default `#,##0.###`), `decimal_separator` (default `.`), `group_separator` (default `,`). |
| `parse_number` | `in` | `out` | The first number in a text: `abc12.5kg` → 12.5, `1,234.5` → 1234.5 (commas dropped), `#ff` and `0xff` → 255. A number passes as it is. |

`format_number` patterns:

- `0` is a digit that is always shown; `#` a digit shown only when it is not a
  leading or a trailing zero. `0.5` with `#.##` is `.5`, with `0.00` `0.50`.
- A comma in the whole part sets the group size: the digits after the last
  comma (`#,##0` groups by 3).
- `%` in the text around the number multiplies by 100: `0.0%` gives `25.6%`
  for 0.256.
- Text before and after the number part stays as it is: `€ #,##0.00`.
- A pattern is at most 64 bytes, a separator at most 8. An empty
  `group_separator` gives no groups. A pattern without `#` or `0` gives
  `null`.

### Trigonometry (degrees)

| Type | What it gives |
|---|---|
| `sin`, `cos`, `tan`, `cot` | The function of `in` degrees. `cot 0` is `null`. |
| `asin`, `acos` | The angle in degrees; outside −1…1 `null`. |
| `atan` | The angle in degrees of the point (`x`, `in`); `x` defaults to 1, so it is the arc tangent of `in`. |
| `to_degrees`, `to_radians` | The conversion. |

The degree factors are written out: `57.29577951308232 × asin(x)` and
`cos(0.017453292519943295 × x)`, to the last digit.

The blocks compute logarithms, powers, roots and trigonometry with the
pure-Rust `libm` crate, not with the libm of the platform (decided
2026-11-27). The libms of musl, glibc and Apple differ in the last digit
(`asin 0.5` is 29.999999999999996 on one and 30.000000000000004 on
another), so a block gives the same number on every target the broker
ships for (Linux x86-64, ARM64, ARMv7 and ARMv6, macOS). Arithmetic and
`sqrt` are exact by IEEE 754. The math functions of a `script` node (rhai)
still use the platform's libm and can differ in the last digit.

### Statistics

`average`, `median`, `mode`, `std_deviation` and `variance` take the variable
inputs (`inputs`, default `in.0`, `in.1`). An input that holds a list gives its
numbers, so one wire from a `split` or a history column is enough. At most 1000
numbers count.

- `median` of an even count is the mean of the two middle numbers.
- `variance` and `std_deviation` are of the population (÷ n).
- `mode` is the value that occurs most often, compared as text; `null`, empty
  text, lists and maps do not count. A tie goes to the value that got there
  first.
- No number at all gives `null`.

### Text and codecs

| Type | Inputs | Outputs | Parameters and what it gives |
|---|---|---|---|
| `left`, `right` | `in` | `out` | `length` (default 0): the first or the last characters of `in` as text. |
| `trim` | `in` | `out` | The text without spaces at its start and end. `null` gives empty text. |
| `base64_encode` | `in` | `out` | A text (as UTF-8) or bytes as Base64. Another value gives `null`. |
| `base64_decode` | `in` | `out`, `bytes` | Base64 (standard or URL alphabet, padding optional): `out` as text (UTF-8; a bad sequence is U+FFFD), `bytes` as bytes. No Base64: `null`. |
| `url_encode` | `in` | `out` | A URL component: every byte but `A–Z a–z 0–9 - _ . ! ~ * ' ( )` as `%XX`. |
| `url_decode` | `in` | `out` | `+` is a space, `%XX` a byte, a bad or cut `%` stays as it is (`100%` → `100%`). |
| `to_camel_case` | `in` | `out` | `Hello World-foo` → `helloWorldFoo`; `abc 2nd` → `abc2Nd`. |
| `from_camel_case` | `in` | `out` | `HelloWorld` → ` hello world` (each capital becomes a space and the small letter). |
| `hash` | `in` | `out` | `algorithm` (`sha256` default, `sha1`, `md5`): the digest of a text (as UTF-8) or of bytes in lower-case hex. |
| `json_parse` | `in` | `out`, `parse_error` | A JSON text as a value. A value that is no text passes as it is. No JSON: `out` `null`, `parse_error` true. |
| `json_stringify` | `in` | `out` | `pretty` (default false): a value as JSON text. Bytes become Base64 text. |

- Text results are at most 4 KiB, as every text block: a longer one is `null`
  with quality `bad`. JSON texts (`json_parse` in, `json_stringify` out) are
  at most 256 KiB, a parsed value at most 32 levels deep.
- `md5` and `sha1` are check sums a device or a service may ask for. Do not
  use them for a secret.

Older text blocks, changed by this set (a config without the new field gives
what it gave before):

- `substring` takes `end`: without `length`, the part ends before the
  character `end`; below 0 counts from the end (`start 1`, `end -1` on
  `[abc]` gives `abc`). `length` wins over `end`. An overrun still clamps.
- `replace` takes `regexp` (default false): `from` is then a pattern. `to` is
  taken as it is: `$1` is no group.
- `case` takes the operator `regexp`: `in` as text has a match of the case.

CAUTION: a pattern is at most 256 bytes and 64 KiB compiled. The engine
(the `regex` crate) has linear time and no backreferences, so a pattern from a
port cannot hang the flow. A pattern that does not compile matches nothing
and replaces nothing.

### Date and time

A date value is a number of **microseconds** since the Unix epoch, as the time
`t` of every sample, a history row and `last_run`. A date input also takes
text: RFC 3339 (`2026-10-29T13:00:00Z`, `…+02:00`), a date and time without an
offset (`2026-10-29T13:00:00`, read in `time_zone`), `yyyy-M-d`, `yyyy/M/d` and
`M/d/yyyy`, each with an optional `H:mm[:ss[.fff]]` and `am`/`pm`.

`time_zone` (default `UTC`) is an IANA name (`Europe/Kyiv`), `UTC` or an offset
`±HH:MM`. A wall time in a DST gap moves forward; a time that occurs twice
takes the earlier instant.

WARNING: the default zone is `UTC`, not the broker host's zone. Set `time_zone`
on every date block that shows or counts wall time.

| Type | Inputs | Outputs | Parameters and what it gives |
|---|---|---|---|
| `now` | `in`, `in.interval_ms` | `out` | The current time: at start, every `interval_ms` (default 1000; 0: only on samples of `in`; else 100 … 86 400 000), and on each sample of `in`. `in` is only a trigger: it takes no constant, and its value means nothing. A `now` stored before spec 06 0.2.30 also ticks every second: set `interval_ms: 0` for the old behaviour. |
| `date_time` | the parameter ports | `out` | `year` (default 1970), `month`, `day` (default 1), `hour`, `minute`, `second`, `millisecond` (default 0), `time_zone`. Parts overflow as a calendar counts: month 13 is January of the next year, day 0 the last day of the month before. A part that is not whole is cut. |
| `date_format` | `in` | `out` | `format` (default `yyyy-MM-dd'T'HH:mm:ss`), `time_zone` (also `auto`: the offset written in the input text). |
| `date_parse` | `in` | `time`, `year`, `month`, `day`, `hour`, `minute`, `second`, `millisecond`, `weekday` | `time_zone`. `weekday` 1 is Monday, 7 Sunday. A text that is no date gives `null` on every output. |
| `date_math` | `in` | `out` | `op` (`after` default, `before`), `year`, `month`, `day`, `hour`, `minute`, `second`, `millisecond`, `time_zone`. |
| `date_range` | `in`, `next`, `previous` | `start`, `end`, `this_range`, `next_range`, `previous_range`, `formatted`, `duration` | `format`, `range_delimiter` (default `/`), `keep_special` (`none`, `raw`, `formatted`), `week_start` (default `monday`), `time_zone`. |

Pattern letters of `date_format` and `date_range.format`: `yyyy` (`yy` two
digits), `M`/`MM`, `MMM` (`Oct`), `MMMM` (`October`), `d`/`dd`, `D` (day of the
year), `E` (`Thu`), `EEEE` (`Thursday`), `H`/`HH`, `h`/`hh` with `a`
(`AM`/`PM`), `k`, `K`, `m`/`mm`, `s`/`ss`, `S`… (fraction digits), `Z`
(`+0200`), `xxx` (`+02:00`), `XXX` (as `xxx`, `Z` for UTC). Text in single
quotes stays as it is; `''` is a quote. A letter is always a pattern letter:
quote words (`'at'`). A pattern is at most 128 bytes. Names are English.

`date_math`:

- Years, months and days count on the calendar of `time_zone`. Jan 31 + 1
  month is the last day of February. A day over a DST change keeps the wall
  time (it lasts 23 or 25 hours).
- Hours, minutes, seconds and milliseconds are elapsed time.

`date_range` reads a range text:

| Text | Range |
|---|---|
| `today`, `yesterday` | the day, from 00:00 to 23:59:59.999999 |
| `thisWeek`, `lastWeek` | seven days from `week_start` |
| `thisMonth`, `lastMonth`, `thisYear`, `lastYear` | the calendar month or year |
| `current<N><unit>` | the last N units up to now (`current3days`) |
| `previous<N><unit>` | the N units before `current<N><unit>` |
| `2026`, `2026-10`, `2026-10-29` | the year, the month, the day |
| `<a>/<b>` | from `a` to `b`; an end written to the second takes the whole second |

- Units: `seconds`, `minutes`, `hours`, `days`, `weeks`, `months`, `years`;
  N is 1 … 100 000. A name may also be written in snake case (`this_week`).
- `start` and `end` are microseconds, `end` inclusive. `duration` is
  `end − start + 1`. `this_range` is `start/end` as
  `yyyy-MM-ddTHH:mm:ss` in `time_zone`.
- `next_range` and `previous_range` are the texts of the neighbours: `today`
  ↔ `yesterday`, `thisX` ↔ `lastX`, `currentN` ↔ `previousN`, the next and
  the previous year, month or day, an `a/b` range shifted by its length.
- A sample on `next` or `previous` (not one born at the start) moves the block
  to that neighbour. A new value on `in` drops the move.
- A named or a relative range is calculated again every second, so `today`
  rolls over at midnight and `current1hours` moves with the clock. A change
  goes out only when an output changed.

### Logic and events

| Type | Inputs | Outputs | Parameters and what it gives |
|---|---|---|---|
| `router` | `in`, `condition`, `in.<inputs>` (the cases) | `out.<inputs>`, `else` | `op` (as `case`, default `=`), `single_output` (default false), `inputs`. `in` goes out on `out.<name>` of the first case that `condition` matches, else on `else`. |
| `event_gate` | `reset`, `in.<inputs>` | `on_finish`, `order` | `log_order` (`none` default, `first_occurrence`, `last_occurrence`, `all`), `inputs`. An event once every input changed at least once since the last reset. |
| `catch_error` | `in.<inputs>` | `out`, `code`, `source`, `on_error` | `inputs`. Wire the `error` outputs of readers and commands into it: `out` is the message, `code` the status code, `source` the input's name, `on_error` an event for each error. |

`router`:

```json5
{ type: "router", inputs: ["high", "low"], op: ">=",
  values: { "in.high": 90, "in.low": 0 } }
// edges: ["level.out", "r.condition"], ["text.out", "r.in"],
//        ["r.out.high", "notify.trigger"], ["r.out.low", "log.trigger"]
```

- A case value is the input `in.<name>`; give it a constant in `values`.
- `single_output: true` sets the output routed before back to `null` when the
  route changes. Without it each output keeps its last value.
- `router` routes on any sample on `in`, `condition` or a case.

`event_gate`:

- A sample born at the start does not count, and the gate fires once. A
  sample on `reset` (not one born at the start) opens it again.
- `order` lists the input names joined with commas; with `all` it keeps the
  last 1000 changes. `order` names the inputs, it does not number them.

`catch_error` takes only wired errors: there are no error groups that route an
error to a catcher without a wire. A wire keeps the cycle check, `watch` and
`preview` true to the graph (ADR 0044 §7).

### Readers: history and node

| Type | Inputs | Outputs | Parameters |
|---|---|---|---|
| `load_history` | `trigger`, `in.key`, `in.interval_ms`, `in.auto_run`, `in.enabled`, `in.time_range`, `in.rollup`, `in.window`, `in.limit`, `in.time_zone` | `out`, `ok`, `error`, `running`, `last_run` | `key`, `key_scope`, `interval_ms`, `auto_run` (default true), `enabled`, `time_range` (default `today`), `rollup` (default `none`), `window`, `limit` (default 10 000), `time_zone` (default `UTC`) |
| `get_node` | `trigger`, `in.key`, `in.interval_ms`, `in.auto_run`, `in.enabled` | `out`, `actions`, `ok`, `error`, `running`, `last_run` | `key`, `key_scope`, `interval_ms`, `auto_run` (default true), `enabled` |

`load_history` reads the historian (`~val?history=`, `docs/history.md`):

- `time_range` is a range text as `date_range` reads it: `today`,
  `lastWeek`, `current24hours`, `2026-10`, `<a>/<b>`. Wire
  `date_range.this_range` into `in.time_range` for a fixed or a named range a
  user moves with `next` and `previous`.
- For a sliding range (`current24hours`), write the text itself into
  `time_range` and set `interval_ms`. `this_range` of a sliding range changes
  every second: wired into `in.time_range`, it asks the historian once a
  second. A change while a read runs reads again after it.
- `window` (`5m`, `1h`, `1d`, `1w`; empty: none) and `rollup` (`avg`, `min`,
  `max`, `sum`, `count`, `first`, `last`, `delta`, `and`, `or`) give one row
  per window.
- `out` is a table (ADR 0044 §2) with the columns `t` (microseconds), `v` and
  `q` (the quality code; `null` for a rollup row).
- `limit` is 1 … 10 000. An answer that reached the limit may have more rows:
  the `ok` event then carries `truncated: true` and `rows`. A table larger than
  512 KiB is an `error` with `resource_exhausted`.
- A changed query field (`in.time_range`, …) reads again when `auto_run` is
  true. A history read has 30 s to answer.

`get_node` reads a node's `~meta`:

- `out` is its summary: `{name, display, type, unit, enum, writable, is,
  has_children}`.
- `actions` is a table `{name, display, group, level, params}`; `params` is a
  list of `{name, type, default, required, display, description, unit,
  enum}`. It gives an action's default arguments.

Both read inside a scope as `load_value` does: the deployer, every watcher and
every previewer must read the key and all of `key_scope`.

Every reader (`load_value`, `list_children`, `load_history`, `get_node`) also
runs on `dataflows/<id>/~act/trigger {node}` (the editor's `Run` button). The
caller then needs read on the reader's key and all of its scope (for
`list_children` also on the children), not a command's level.

WARNING: a run that a trigger starts flows on along the edges. When a `set` or an
`invoke` is downstream of the triggered node (directly, through other blocks
or inside a custom block), the caller also needs that block's level on its
target: `write` on the flow's own site, `config` on a site below (ADR 0075). A reader with no command downstream needs read
alone. The same holds for a command block whose answer runs another command.

### Tables

A table is a value (ADR 0044 §2):

```json
{"columns": ["name", "kw"], "rows": [{"name": "pump", "kw": 3}, {"name": "fan", "kw": 7}]}
```

- `columns` gives the order; each row is a map. A cell a row lacks is `null`.
- Every table input also takes a list of maps, as `list_children` and
  `load_history` give them; its columns are the keys in the order they first
  appear. Rows given as lists (`{"columns": [...], "rows": [[...]]}`) are taken
  by position.
- There is no index column: a row's index is its place, from 0.
- Bounds: 10 000 rows, 128 columns, a column name of 256 bytes, 512 KiB of
  cells, a cell 29 levels deep. A larger result is `null` with quality `bad`.
- The parsers check their bounds while they read, not after:
  `table_from_csv` refuses (`parse_error` true) a text past 512 KiB, a row of
  more than 128 fields (a header too: it is not cut) and a field past 64 KiB;
  a row map of more than 128 keys is no table; `table_from_json` and
  `json_parse` read at most 256 KiB and 32 levels; a list of names
  (`columns`, `ignore_columns`) counts its first 512 items. An equal header
  name gets `_2`, `_3`, … in one pass (`a`, `a_2`); an empty header name, a
  column past the header's last name and every column of a CSV read without a
  header are named by their column number from 1 (`v3`).
- A table block takes a table on `in` and gives a new one. To keep a table and
  change it step by step, use a `table` variable and the table editors (see
  "A table the flow edits"). A `table_recorder` keeps rows of samples.

Per-row scripts (`expr` of `table_filter`, `table_edit_rows` and
`table_remove_rows`; `table_map_columns`) are rhai, with two variables: `row` (the row as a map:
`row.kw`, `row["kw rate"]`) and `index` (from 0). A column name is not a
variable: names come from the data, and the compiler checks a script when the
flow is deployed. `state` is a map that lives for one table. A missing cell is
`()`: write `row.kw != () && row.kw > 5`. All the scripts of one table have
100 ms; past that the block gives `null` and the reason on `error`. The 100 ms
are CPU time of the thread that runs them: time the host keeps that thread off
a core does not count (the wall clock only where the platform has no thread CPU
clock: NetBSD, illumos, Windows, wasm32).

| Type | Inputs | Outputs | Parameters and what it gives |
|---|---|---|---|
| `table` | `in` | `out` | `value`: a table, sent at start as a variable. With `in` not wired, the table editors change it and it keeps the edited table (see below). |
| `table_recorder` | `reset`, `in.<inputs>` | `out` | `enabled`, `buffer_size` (default 1024, at most 10 000), `time_window_s`, `ignore_null`, `inputs`. A row `{t, <input>…}` for each sample on an input (`t`: the sample's time, µs); `reset` (a trigger port) clears it (a table on `reset` replaces the rows). |
| `table_from_csv` | `in` | `out`, `parse_error` | `with_header` (default true), `delimiter` (default `,`). Cells are texts. |
| `table_to_csv` | `in` | `out` | `with_header`, `delimiter`. |
| `table_from_json` | `in` | `out`, `parse_error` | `selector` (`data.items`, `a[0].b`). A list of objects (nested keys as `a/b`), one object, or `{columns, rows}`. |
| `table_to_json` | `in` | `out` | `pretty`. The rows as JSON objects. |
| `table_map_columns` | `in` | `out`, `error` | `retain_columns`, `mapping`: `[{name, from}]`; `from` is a column, `= expr` (a value), `+ expr` (a number), `& expr` (a bool). |
| `table_sort` | `in` | `out`, `error` | `column`, `method` (`number`, `string`, `natural`), `order`. No value sorts last either way; equal keys keep their order. |
| `table_filter` | `in`, `value.<n>` | `out`, `rest`, `count`, `total`, `error` | `conditions`, `match`, `mode`, `expr`: see "Filter with conditions". |
| `table_group_by` | `in` | `out`, `error` | `column`, `include_blank`, `nested` (a column `rows` with each group's table), `aggregates`. |
| `table_join` | `left`, `right` | `out`, `error` | `left_column`, `right_column` (default: `left_column`), `join` (`left`, `right`, `inner`, `full`, `exclude`), `rename` (`[{from, to}]`). |
| `table_append` | `in.<inputs>` | `out` | `inputs` (default `0`, `1`; at most 64): the rows of each table one after another, in input order; the columns in the order they first appear; a cell a table lacks is `null`. |
| `table_page` | `in`, `next`, `previous`, `first`, `last` | `out`, `current_page`, `total_pages` | `page_size` (default 10; below 0: all), `page` (from 0). The four are trigger ports. |
| `table_rollup` | `in` | `out` | `time_column` (default `t`), `interval` (default `1h`), `round_time` (default true), `method`, `aggregates`, `week_start`, `time_zone`. |
| `table_aggregate` | `in` | `out`, `error` | `column`, `method`. One value. |
| `table_select_rows` | `in` | `out` | `indexes`: `0,2,5`, a list or a number. |
| `table_select_columns` | `in` | `out` | `columns`: `name,zone` or a list. |
| `table_columns` | `in` | `out` | A table `{name, type}`; `type` is `number`, `string`, `bool`, `map`, `list`, `bytes`, `mixed` or `null`. |
| `table_row_cells` | `in` | `out`, `count` | `row`: that row as a map; `count`: the rows. Wire `get` for one cell. |
| `table_transpose` | `in` | `out` | `header_column`, `include_headers`, `header_prefix` (default `c`), `ignore_columns`. |
| `table_from_map` | `in` | `out` | A map as a one-row table; a table passes. |
| `table_add_row` | `trigger`, `in.row`, `in.enabled` | `ok`, `error` | `table`, `row`: on a trigger, appends the row to a table variable. |
| `table_edit_rows` | `trigger`, `cell.<column>`, `value.<n>`, `in.match`, `in.enabled` | `ok`, `error` | `table`, `cells`, `conditions`, `match`, `expr`: on a trigger, sets the cells in the rows that pass. |
| `table_remove_rows` | `trigger`, `value.<n>`, `in.match`, `in.enabled` | `ok`, `error` | `table`, `conditions`, `match`, `expr`: on a trigger, removes the rows that pass. |

`table_sort`, `table_group_by`, `table_aggregate`, `table_join` and
`table_filter` send a text on `error` when a parameter names a column the
table lacks (`no column kw`); the result is then `null`. Otherwise `error` is
`null`.

`aggregates` (of `table_group_by` and `table_rollup`) is a list
`[{column, method, as}]`; `as` names the result (default: the column). The
methods: `first`, `last`, `count` (cells with a value), `sum`, `average`,
`min`, `max`, `median` (of the sorted cells), `mode`, `std_deviation`, `variance`, `concat`, `concat_unique` (texts
joined with commas, at most 4 KiB).

`table_join` is one to one: the first row of the other table
with the key counts; keys compare as text (`1` matches `"1"`). `left` keeps
every row of `left` and adds the columns of `right`; `inner` only the rows
with a match; `right` every row of `right`; `full` the rows of `left` with a
key, once each, then the rows of `right` none of them has; `exclude` the rows
of `left` that `right` lacks. The key column keeps its left name. Another
column of `right` whose name `left` has is left out, unless `rename` gives it a
new name: `rename: [{"from": "kw", "to": "kw_plan"}]`. This holds for every
kind of join: a cell of `left` is never replaced, and in a row that only
`right` has such a column is `null`. To put tables one after
another, use `table_append` (there is no `union` join).

#### Filter with conditions (spec 06 0.2.46, ADR 0077 §3)

`table_filter` picks rows by conditions a person fills in; no script is needed.

```json
{"type": "table_filter", "match": "all", "conditions": [
  {"column": "kw", "op": "gt", "value": 5},
  {"match": "any", "conditions": [
    {"column": "zone", "op": "equals", "value": "A"},
    {"column": "zone", "op": "equals", "value": "B"}]}]}
```

- An item of `conditions` is a condition `{column, op, value}` or a group
  `{match, conditions}`. A group holds conditions only (one level).
- `match` is `all` (default) or `any`; it joins the items of its list.
- `mode`: `keep` (default) puts the rows that pass on `out` and the others on
  `rest`; `remove` swaps them. `count` is the number of rows on `out`, `total`
  the number of rows that came.
- A condition's `value` is a constant. The port `value.<n>` replaces it with
  its last sample. `n` counts the conditions from 0 through the whole list; a
  group's conditions count in place (above: `value.0` is `kw`, `value.1` and
  `value.2` are the two zones).
- At most 32 conditions. They run natively, so the 100 ms script budget does
  not apply.
- Every value is read once per table, not once per row, and is bounded. The
  list of `in` has at most 256 items; as a text (`a,b,c`) it has at most
  4 KiB; an item is a text of at most 4 KiB. A larger constant is refused at
  deploy. A larger value from a port gives `error`
  (`value.0: in takes at most 256 items, got 300`) and no result. The other
  operators take one value: a pattern of at most 256 bytes for `matches`, one
  text of at most 4 KiB for the text operators (a longer one matches no row).
- `between` takes `[low, high]`, two numbers. A constant that is no such pair
  is refused at deploy (`conditions[0].value: between takes [low, high], two
  numbers`). Such a value from a port gives `error` and no result. `null` means
  "no value yet": no row matches.
- `expr` (rhai over `row` and `index`) is the advanced form. When it is
  present, it picks the rows and the conditions are not used.

| Column type | Operators |
|---|---|
| number | `eq`, `ne`, `lt`, `le`, `gt`, `ge`, `between` (`value`: `[low, high]`, both included) |
| text | `equals`, `contains`, `starts_with`, `ends_with`, `matches` (a pattern, bounded as in `replace`), `in` (a list, or a text `a,b,c`) |
| bool | `is_true`, `is_false` (a `null` cell is neither) |
| any | `is_empty` (`null` or an empty text), `has_value` |
| time | `before`, `after` (µs or a date text) |

An operator is false for a cell it cannot read (`gt` on a text that is no
number). Numbers compare as numbers also when a cell holds them as text.

#### A table the flow edits (spec 06 0.2.46, ADR 0077 §1)

A `table` variable whose `in` is not wired owns its table. The three table
editors change it. They are trigger blocks: each one acts when its `trigger`
fires, as the action block does.

```json
{"nodes": {
  "plan":   {"type": "table", "value": {"columns": ["name", "kw"], "rows": []}},
  "add":    {"type": "table_add_row", "table": "plan", "row": {"name": "fan", "kw": 7}},
  "set_kw": {"type": "table_edit_rows", "table": "plan", "cells": {"kw": 0},
             "conditions": [{"column": "name", "op": "equals", "value": "fan"}]},
  "drop":   {"type": "table_remove_rows", "table": "plan",
             "conditions": [{"column": "kw", "op": "lt", "value": 1}]}}}
```

- `table` names the variable by its node id. There is no wire between an
  editor and its variable. `table` is an id, not a path: an editor cannot name
  a variable inside a custom block (`inst/t`).
- `table_add_row`: `row` is a map `{<column>: <cell>}`; a map on `in.row`
  replaces it. A new key adds its column.
- `table_edit_rows`: `cells` is `{<column>: <value>}`. Each key has the port
  `cell.<column>`; its last sample replaces the constant. Every row that passes
  gets the cells.
- `table_edit_rows` and `table_remove_rows` pick rows as `table_filter` does
  (`conditions`, `match`, ports `value.<n>`, or `expr`). With no condition and
  no `expr` they take every row.
- The data inputs are passive: a sample on them only gives a value. Only
  `trigger` (and `dataflows/<id>/~act/trigger {node}`) runs the block.
  `in.enabled: false` stops it.
- `ok` is an event `{event, id, rows}` (`rows`: how many rows the operation
  touched). `error` is an event `{event, id, code, message}`.
- The variable applies the operations in the order they arrive and sends the
  new table on its `out`, once for a batch. At most 256 operations wait in one
  variable. An operation that is refused changes nothing; the operations after
  it still run.
- Operations that still wait when the flow stops (a `stop`, a deploy, a reload)
  are dropped. They get no `ok` and no `error`. The table holds the operations
  that got `ok`.
- The variable keeps the edited table over a restart of the broker, a `stop`
  and `start` and a deploy that does not change its `value`. A deploy with
  another `value` starts from that value.

CAUTION: the engine saves the table every `state_flush_s` (30 s at most) and at
a stop. After a crash the edits of the last period are lost.

The engine writes the table only when it changed. A counter or another block
with state beside the variable does not write the table again.

Refusals (`error.code`):

| Cause | Code |
|---|---|
| the variable's `in` is wired (a live table): disconnect it to edit | `not_supported` |
| 256 operations wait | `busy` |
| the table would pass 10 000 rows, 128 columns or 512 KiB | `resource_exhausted` |
| a condition names a column the table lacks, a value of `in` is past its bound, a row script fails, `row` is empty | `invalid_parameter` |

Rules of the compiler:

- `table` must name a `table` node of the flow. Inside a custom block the
  nearest variable of that id counts, the block's own first.
- A wire from the variable's `out` to a passive input of its editor is allowed
  (a cell calculated from the table). A path from the variable's `out` into the
  editor's `trigger` is a loop: put a `delay` in it.
- A variable inside a repeated block is edited only from inside that block; an
  instance's variable is not saved over a restart.

`table_rollup`:

- `interval` is a number and a unit: `s`, `m` (minutes), `h`, `d`, `w`, `M`
  (months), `y`. The names `fiveMinutes`, `oneHour`, `day`, … are taken
  too.
- `round_time: true` starts the buckets on round times in `time_zone`
  (`15m`: :00, :15, …; `1d`: midnight; `1w`: `week_start`); `false` starts
  them at the first row's time.
- A bucket without rows gives no row. The time cell is the bucket's start in
  microseconds.
- Without `aggregates`, every other column is reduced by `method`.

```json5
// the hourly maximum of a day of history
{ h: { type: "load_history", key: "downstream/plc/t1", time_range: "yesterday" },
  r: { type: "table_rollup", interval: "1h",
       aggregates: [{ column: "v", method: "max", as: "t_max" }] } }
// edges: ["h.out", "r.in"]
```

## Parameter ports of the other node types

The older node types take the parameters an editor binds on a port
`in.<parameter>` too (spec 06 0.2.17), with the rule of the blocks: the config
value (or the default) at start, then the last good sample.

| Type | Parameter ports |
|---|---|
| `scale` | `in.k`, `in.b` (and the range ports `in.input_min` … `in.output_max`) |
| `delay` | `in.ms` |
| `window` | `in.size_s` |
| `deadband` | `in.abs`, `in.pct` |
| `timer` | `in.period_ms` |

- Every one of these ports takes a number. A sample that is not a finite
  number, or that is outside the parameter's bounds (`period_ms` at least 10,
  `size_s` above 0, `ms` at least 0), is
  ignored: the last good value stays.
- The config rules stay: `deadband` still needs `abs` or `pct` in its
  config. The config gives the start value.
- A new `period_ms`, `ms` or `size_s` takes effect at once. The
  node's clock starts again one period after the change. A sample that a
  `delay` already holds keeps its time.

## Alarms: the alarm link, not a block

There is no `alarm` block since spec 06 0.2.45 (owner decision 2026-12-20):
alarms are the work of the alarm link (`docs/alarm.md`, ADR 0034). It keeps
the records, the acknowledgements and the notes; a block could only give a
bool.

- For a limit on a point, add a watch `out_of_range` to a class of the alarm
  link: `min`/`max`, `deadband` (the hysteresis), `to_alarm_s` and
  `to_normal_s` (the delays). The watch reads flow values too
  (`dataflows/<id>/nodes/<node>`).
- For a condition that only a flow can calculate, call the alarm link's
  `raise` from an action block: the condition through a `rising_edge` into
  `trigger` of an `invoke` with `path: "downstream/alarm"`, `action: "raise"`
  and `args: {class, source, type?, message?}`. The flow needs
  `maxperm: "write"`.
- For a plain bool above or below a limit, use `if` with `op: ">"` or `"<"`.

A stored flow with an `alarm` node does not compile any more (`unknown node
type`) and does not start. There is no migration: remove the node and deploy
the flow again.

## Quality and status codes from a value

A node reads a quality or a status code from a value in four places: the
result of an `expression` with `quality: custom`, the answer of a reader, the
answer of a command, and a saved state. Spec 06 does not say what a missing
or a wrong code means, so these rules apply (ADR 0029, decided 2026-11-15;
`crates/wyrm-flow/src/codes.rs`):

1. A code is valid when it is an unsigned integer in the code table
   (`spec/tables.json`), or the wire name of an entry as a text (`"good"`,
   `"uncertain"`, `"bad"`; `"timeout"`, `"busy"`, …). A fraction, a float with
   no fraction (`2.0`), a negative number, NaN, a number out of the table, an
   unknown name, `null` and a missing field are not valid.
2. A quality that is not valid is `bad`. It is never `good`.
3. `expression` with `quality: custom`: the result must be a map `{v, q}`.
   The output is `v` with the quality of `q` (rule 2). A missing `q`, and a
   result that is not a map with `v`, give `bad`.
4. A reader or a command whose answer failed gives the event `error` with an
   error code (spec 04 status group error, `0x20` and above). A code that is
   not valid, or that is not in the error group (`ok`, a progress or a closed
   code), is `internal_error` (`0x25`). A failure never reads as a success.
5. A command passes a user-defined error code (`0x40` … `0x4F`) and an
   unknown error-group code in the event `error` as it is (CONTRIBUTING
   "Wire enums" rule 3). A reader gives `internal_error` for them, as it
   always did.

## A key from a port

`subscribe` and `liveliness` read the key of their config. Their port `in.key`
takes another key while the flow runs (spec 06 0.2.22, ADR 0040 §1): a text
block builds a path, and the path drives the source.

| Type | Inputs | Outputs | Parameters |
|---|---|---|---|
| `subscribe` | `in.key` | `out`, `error` | `key` (the start key; may be absent with a scope), `key_scope` |
| `liveliness` | `in.key` | `out`, `error` | `key`, `key_scope` |

1. Give the node `key_scope`, a key expression of the keys the port may name:
   `downstream/modbus/line1/**`. The compiler refuses an edge into `in.key`
   without it.
2. Deploy. The deployer must read all of the scope. `watch`, `ports` and
   `preview` ask the same of their caller.
3. Send a key to `in.key`: a text, one concrete key inside the scope
   (`downstream/modbus/line1/t1`). A wildcard, a key of another site, a key
   under `sys` and a value that is not a text are refused.

- A new key ends the old read first. `out` is `null` with quality `uncertain`
  until the new key's first sample.
- A refused value reads nothing. `error` carries the reason as a text and goes
  back to `null` with the next good key.
- `null` on the port reads nothing and is no error.
- Two changes are at least 100 ms apart. The latest value wins.
- The output `key` (the parameter's echo) is the key in use.
- `liveliness` sends nothing for a node that has no token, as before.

`subscribe` and `liveliness` look alike in the editor, but they read two
different things. `subscribe` reads a point's value (`~val`) as it changes:
a number, a text, any value. `liveliness` reads whether a node is there: `true`
while its liveliness token is present (a link, a device or a broker that is up),
`false` when the token goes. The editor names the field `Node` and the output
`Alive`.

WARNING: the targets of `set` and `invoke` have no port. A flow changes what it
writes and the arguments of an action, never where it writes (ADR 0040 §1a).

## The action block and the command behaviours

`invoke` is the action block: an action of a node, dropped from the tree. `set`
writes a point. Both are commands, and both have the same behaviour fields
(spec 06 0.2.23, ADR 0040 §2).

| Type | Inputs | Outputs | Parameters |
|---|---|---|---|
| `invoke` | `in`, `trigger`, `in.interval_ms`, `in.auto_run`, `in.enabled`, `arg.<name>` | `out`, `result`, `sent`, `ok`, `error`, `running`, `last_run` | `path`, `action`, `args`, `on`, `allow_bad`, `interval_ms` (default 0), `auto_run` (default false), `enabled` (default true), `run_on_start` (default false), `step` (default none) |
| `set` | `in`, `trigger`, `in.interval_ms`, `in.auto_run`, `in.enabled` | `sent`, `ok`, `error`, `running`, `last_run` | `path`, `on`, `deadband`, `allow_bad`, `interval_ms` (default 0), `auto_run` (default true), `enabled` (default true), `run_on_start` (default false), `step` (default none) |

Arguments of `invoke`:

1. Each key of `args` is one argument. Its value is the argument's constant:
   `args: {setpoint: 21.5, mode: "auto"}`.
2. Each argument has the port `arg.<name>`. A sample there replaces the
   constant. Use `null` as the constant of an argument that only a wire gives.
3. `"$in"` as a constant stands for the last value on `in`.

What runs a command:

| Cause | `invoke` | `set` |
|---|---|---|
| a sample on `in` | every sample that passes `on` | the value, when `auto_run` is true and it passes `on`/`deadband` |
| `trigger` | an event, or a value that differs from the last one | the same: it writes the value that `in` holds |
| `auto_run` | a sample on `arg.<name>` that changes the argument | see `in` |
| `interval_ms` above 0 | every period | every period: the held value again |
| the action `dataflows/<id>/~act/trigger {node}` | one run | one write of the held value |
| `run_on_start: true` | one run, 250 ms after each start of the flow | one write of the value `in` got by then |

- `enabled: false` stops every cause.
- `interval_ms` is 0 (off) or 100 … 86 400 000. A period is skipped while the
  run before it has not answered.
- `sent` fires when the request leaves, `ok` when the target answered, `error`
  when it refused: `{event: "error", id, code, message}` with the status code
  of spec 04. `running` is true between the two. `last_run` is the time of the
  last `sent` in microseconds.
- `invoke.result` is the last result. `invoke.out` stays: the result, or the
  error text with quality `bad`.

WARNING: a deploy, a hot swap, a reload and a restart never run a command through
`trigger`, `auto_run` or `interval_ms`. A value that exists because the flow
started (a variable's start value, a `const`, a parameter's echo, a timer's
first tick, the first sample of a `subscribe`) only fills the field. The first
run of `interval_ms` is one full period after the start. `in` does not have
this rule: a variable wired to `in` of a `set` or an `invoke` still acts at
deploy. Wire `trigger` where a deploy must do nothing.

There is one action block. A block that runs on a trigger, a block that runs
at deploy and a periodic block are the same `invoke` with other fields; there
is no block type per behaviour. The older `on` of `invoke` still works for
`in`: `change` is what `trigger` does, and `rising` or `falling` is a
`rising_edge` or `falling_edge` block wired into `trigger`.

CAUTION: `run_on_start: true` is the one exception to the rule above. The
block then runs once at every start of the flow: each deploy, each hot swap,
each reload and each broker restart. Set it only on a command that is safe to
repeat.

The `trigger` action is the block's button in the editor. It needs level
`write` on the flow, and the caller needs `write` on the block's own target
(the flow's `maxperm` when that is higher).
It works on a deployed flow that runs. In a preview a command block shows what
it would send (`sinks`), fires `sent`, and never `ok` or `error`.

## Trigger ports (spec 06 0.2.46, ADR 0077 §2)

A trigger port runs a block's work. Every other input is a binding: it gives
the block a value.

| Blocks | Trigger ports |
|---|---|
| `invoke`, `set`, `load_value`, `list_children`, `load_history`, `get_node`, `sample_and_hold`, `table_add_row`, `table_edit_rows`, `table_remove_rows` | `trigger` |
| `counter`, `toggle`, `stopwatch`, `event_gate`, `table_recorder` | `reset` |
| `table_page` | `next`, `previous`, `first`, `last` |
| `date_range` | `next`, `previous` |
| `run` | `start` |

One rule holds for all of them. A sample on a trigger port fires when:

1. it was not born at the start of the flow and is not made of constants;
2. it is not `null`, and its quality is not `bad` (only the action block with
   `allow_bad: true` runs on a bad sample);
3. it is an event `{event, id}`, or its value differs from the sample before
   it on that port.

So a `true` that comes again does not fire again. Wire an event (`on_change`,
`on_edge`, `ok`, …) or a value that changes.

- `latch.reset` is a level, not a trigger: it holds the latch down while true.
- `now.in` gives the time on every sample.
- The state inputs of `step` and `step_report` follow the progress rules.
- `dataflows/<id>/~act/trigger {node, port}` puts an event on one trigger port
  (level `write`; the caller also needs the level of every command downstream).
  A `run` block starts this way: `{"node": "<id>", "port": "start"}`.
- The catalog says how a type works: `kind` is `trigger` (only a trigger port
  runs it), `binding` (it calculates from its inputs) or `mixed`. `roles` names
  the trigger inputs (`"trigger"`) and the event outputs (`"event"`).

## Progress steps (spec 06 0.2.42, ADR 0076)

Steps are the chain of stages Studio draws for a flow: "back up the config",
"copy the files", "notify". A step runs nothing. The flow's own blocks do the
work, and they report into a step by its id.

| Block | Inputs | Outputs | Parameters |
|---|---|---|---|
| `step` | `running`, `done`, `failed`, `cancelled`, `message` | `state`, `changed` | `id` (required), `title`, `stage`, `total`, `pipeline` (default `main`) |
| `step_report` | `running`, `done`, `failed`, `cancelled`, `message` | — | `step` (required) |
| `run` | `start` | `state`, `done`, `failed` | `pipeline` (default `main`) |

- `id` is letters, digits and `_`, unique in the flow. The editor makes it from
  the title (`back_up_config`). `title` and `stage` are for Studio only.
- The shortest way: give an action block (`invoke`, `set`) the field `step`.
  Its `sent` sets the step `running`, `ok` sets it `done`, `error` sets it
  `failed` with the error's message. No wires are needed.
- A sample on `running`, `done`, `failed` or `cancelled` reports when it is an
  event (`{event, id}`, as an action block's `ok`) or a true value that was not
  born at the start. `null` never reports. `message` takes a text (`null`
  clears it); a map gives its field `message`. A message has at most 256
  characters; a longer one is cut.
- `total`: the step repeats. Each `done` adds 1 to `count`; the step is `done`
  when `count` reaches `total`, and `running` until then.
- `step.state` is the step's state as a name; `step.changed` is an event
  `{event: "changed", id, state, run}` on each change, whoever reported it.
  `run.state` is `idle`, `running`, `done` or `failed`; `run.done` and
  `run.failed` are events when the run ends.
- `pipeline`: a flow can have more than one chain of steps. `step_report` and
  the `step` field take the pipeline of the step they name.

A run:
- A run starts with every step `pending`. With a `run` block, only its `start`
  starts a run. Without one, the first `running` report after the last run
  ended (or the first ever) starts a run, and so does an action block's
  `error` through its `step` field: a command refused before it was sent
  (`busy`, or the check before a config command of ADR 0075) has no `sent`.
- A report of a state counts only while the run is open. A report while no run
  is open is dropped (but the `running` that starts a run without a `run`
  block).
- A run is `failed` when a step failed and no step is running. It is `done`
  when every step is `done` or `cancelled`. A step the flow's logic cancelled
  counts as finished, not as a failure. Steps the run never reached stay
  `pending`, and the run stays `running`.
- Every sample carries the run it was made in. Wire the run's work from the
  echo of `run.start`: then a late answer of an action from an older run is
  dropped, and it cannot change the new run. A pipeline without a `run` block
  reads no run number.

Inside a custom block, a step is named `<instance>/<id>` (`j1/copy`), so two
copies of a block are two steps. A reference (`step_report.step`, the `step`
field) finds the nearest step: first on its own level, then outwards. A
block's input wired to `<inner>.step` passes the id of a step of the flow that
uses the block.

A report is a link too, though no wire shows it: from the reporter to the
outputs of its step (`state`, `changed`) and of its pipeline's `run` (`state`,
`done`, `failed`); and from `run.start` to the outputs of every step of the
pipeline. A loop through such a link needs a `delay`, as a wired loop does: a
step's `changed` wired back into a reporter of the same step is refused.

The compiler refuses a flow when a step id is not a name, when two steps have
one full name, when a reference names no step, or when a pipeline has two `run`
blocks.

The engine publishes each pipeline at `dataflows/<id>/progress/<pipeline>`:
the last run, its state, start and end, and each step's state, message, start,
end and `count`/`total`. It publishes at once on a change and at most 10 times
a second. A deploy, `start` and `reload` start it over at `idle`; `stop` and a
restart after a panic keep it. Every change of a step is also a log line
(`info`, target `wyrm_flow::progress`).

### Repeat (spec 06 0.2.43, a loop since 0.2.44, ADR 0076 §1)

`repeat` is a loop: it runs one copy of a custom block of the flow for each
row of a table, and every table runs every row again.

| Block | Inputs | Outputs | Parameters |
|---|---|---|---|
| `repeat` | `in`, `shared.<input>` | `out`, `count` | `block` (required), `key` (label column, no default), `columns`, `values` |
| `map` | — | `row`, `index`, `label`, `column.<c>` | `columns` (names, at most 64) |

**Use it to follow the main stages of a pipeline, not to make endless columns
of data.** Each copy adds its own steps to the pipeline. With a large or
fast-changing table the pipeline becomes large and hard to read. There is no
row limit to set: how many rows a repeat gets is the flow author's choice.

- `in` takes a table (`{columns, rows}`) or an array of maps.
- A copy is its row number, from 0. Row `n` of each table goes to copy `n`.
- Every table runs every row, changed or not. Equal rows run too. To drop
  them, put a table aggregation (`table_group_by` or `table_rollup`) before
  `repeat`. The same table twice runs the commands twice.
- A shorter table stops the copies past its end. A copy keeps its state from
  one table to the next.
- `key` names a column that labels a copy: a text (cut to 128 characters) or
  a whole number. The label is only a name: equal labels and empty cells
  refuse nothing.
- A copy gets its row in two ways, both at once:
  1. `columns` binds block inputs to columns: `{<block input>: <column>}`.
     Each bound cell that is not `null` is fed with every table.
  2. A `map` block inside the block sends the row (below).
- A block input without a column is shared by all copies. Give it on the
  input `shared.<input>`, or as a constant in `values`.
- `out` is a table: one row per copy, in row order, with the column `index`,
  the label column (when `key` is set) and each output of the block (`null`
  until the copy sent one). `count` is the number of copies that run.
- Command targets do not change per row: every copy commands the keys written
  in the block, with values from its row. The deploy proofs cover those keys
  once.
- A copy's nodes are `<repeat>/<row>/<inner>` and its steps
  `<repeat>/<row>/<id>` (`r/0/work`). The progress map has a field
  `repeated`: per repeated step, `state`, `instances`, `done`, `failed`,
  `running`, and `rows` (`[{row, step, label?}]`, in row order). The steps of
  a stopped copy leave the map.
- `watch` and `ports` show a copy's nodes as `<repeat>/<row>/<inner>`.
  `nodes` takes `r/3` (all nodes of copy 3), `r/3/call` (one node) or the
  block's node `r/call` (that node in every copy). A row of changes names the
  nodes of stopped copies in `gone`. Studio will use this to open the block of
  one row (planned).
- The copies count against the flow's limits of 1000 nodes, 4000 edges and
  100 000 window samples, less what the other nodes take. A row past the
  limit gets no copy and is counted in `~val.stats.rows_refused`.
- The compiler refuses `run`, `publish`, `wasm` and `repeat` inside the block,
  and a reference from outside to a step inside it. `~act/trigger` refuses a
  node inside the block.

`map` gives a block its row. Inside a copy it sends, with every table:
`column.<c>` for each name of `columns` (the cell, or `null`), `index` (the row
number), `label` (the label, or `null`) and `row` (the cells as a map,
`{<column>: <cell>}`). Outside a repeat each output sends `null` once,
at the start; that sample runs no command.

## Custom blocks

A custom block is a sub-flow that a flow uses as one block (spec 06 0.2.24,
ADR 0040 §3). The definition carries it in `blocks`; a node of type
`block:<name>` is an instance.

```json
{
  "blocks": {
    "mean": {
      "inputs": [
        {"name": "a", "to": "sum.in.0"},
        {"name": "b", "to": "sum.in.1"},
        {"name": "k", "to": "div.in.1", "default": 2}
      ],
      "outputs": [{"name": "out", "from": "div.out"}],
      "nodes": {"sum": {"type": "add"}, "div": {"type": "divide"}},
      "edges": [["sum.out", "div.in.0"]]
    }
  },
  "nodes": {"m1": {"type": "block:mean", "values": {"k": 4}}},
  "edges": [["x.out", "m1.a"], ["y.out", "m1.b"], ["m1.out", "r.in"]]
}
```

- The fields of an instance are the block's inputs and outputs, in their
  order. A parameter is an input with a `default`.
- `values` gives an input its constant for this instance. A wire replaces it.
- `read_only: true` on an input (default false, spec 06 0.2.44): only the
  block itself gives the input a value, from its `default` or from an inner
  node (a `map` block's output, for example). The compiler refuses a value
  from outside: a wire from the flow, `values` of an instance, a repeat's
  `columns` or `values`, an outer block's input that leads into it. A repeat
  has no `shared.<input>` for it. `list_blocks` lists such inputs in
  `read_only`, so the editor shows them as not bindable.
- The compiler replaces the instance by the inner nodes `m1/sum` and `m1/div`.
  `watch`, `ports` and `preview` show them under these ids; `nodes: ["m1"]`
  asks for all of them.
- A block may hold other blocks, at most 4 deep and at most 64 instances in
  one block. A block may not contain itself. The 1000 nodes of a flow count
  every inner node and every instance; a flow has at most 4000 edges with its
  blocks expanded.
- A constant goes only to an inner input that keeps one: a parameter's port,
  an operand of a logic block, an argument of `invoke`, `in` of a variable.
- A block with a `publish` inside can be used once in a flow.

### One copy per item: `each` (spec 06 0.2.47, ADR 0076 §1)

A job whose targets differ per item (one broker below per item, one device
per item) is an instance with `each`. The compiler makes one copy of the
block per item and writes the item into the copies' command paths. Every
copy then has static targets, as if you wrote each copy by hand.

```json
{
  "blocks": {
    "install": {
      "inputs": [{"name": "site", "to": "go.arg.site"}],
      "nodes": {
        "work": {"type": "step", "id": "work", "title": "Install the link"},
        "go": {"type": "invoke", "path": "wy/{item}/sys/links",
               "action": "install", "args": {"accept": true}, "step": "work"}
      }
    }
  },
  "nodes": {
    "fleet": {"type": "block:install",
              "each": {"items": ["edge", "plant-1"], "input": "site"}}
  },
  "permissions": {"maxperm": "config"}
}
```

- `accept` gives the link what its package asks for. A driver that runs from a
  package needs it when the package asks for anything: read the asks first,
  with one call of `install` without it.
- `items`: 0 to 1000 texts, each one key segment (`[A-Za-z0-9_.-]`, not
  starting with `~`, 1 to 128 bytes), unique in the list.
- `input` (optional): the block input that gets the item as its constant in
  each copy (here the argument `site`). It may not be `read_only` or be in
  `values` too.
- `{item}` is a whole segment of the `path` of an `invoke` or `set` in the
  block (also in blocks and repeats inside it). Nothing else is filled: not
  `action`, not a source key, not `key_scope`. The compiler refuses a
  `{item}` that is left over (outside a copy, or inside a segment such as
  `plc_{item}`).
- Copy `n` (the item's position, from 0) is `fleet/<n>`: its nodes are
  `fleet/0/go`, `fleet/1/go`, its steps `fleet/0/work`, `fleet/1/work`.
- A wire into `fleet.<input>` feeds every copy. `fleet/1.<port>` is one
  copy's port. A wire from `fleet.<output>` is refused: follow the copies by
  their steps (the `run` block's `done`), or wire one copy.
- `watch` and `ports` take `fleet` (all copies), `fleet/1` (one copy) and
  `fleet/1/go`. `~act/trigger` takes a copy's node.
- Deploy needs a proof for the target of every copy, and a target on a site
  below follows the rules of step 7b for every copy (spec 06 0.2.41).
  `wyrm_flow::command_targets` and the gateway list every copy's target. To
  add or remove an item, deploy again with the new proofs.
- Every copy counts against the 1000 nodes and 4000 edges of a flow; a list
  whose copies cannot fit is refused before the first copy is made. A copy
  is one block level (at most 4). `each` inside a copy, or inside a block that
  a `repeat` runs, is refused; a `repeat` inside a copy is allowed.
- On a hot swap a copy keeps its state while its position and item stay. Add
  new items at the end.

The library keeps blocks for every flow of the site:

1. Store a block: `dataflows/~act/put_block {name, def}` (level `config`).
2. Read it: `get_block {name}` gives `{name, version, def, requires}`.
3. Copy `def` and every block of `requires` into `blocks` of the flow.
4. Deploy the flow.

`list_blocks` lists them; `remove_block {name}` removes one. A flow holds its
own copy: a change in the library reaches a flow when the block is copied and
the flow is deployed again.

## Fields as outputs

Every field of a node is also an output (ADR 0038, spec 06 0.2.15). This
applies to every node type, not only to the blocks.

- A parameter `p` is an output `p`. It sends the parameter's effective value:
  the config value or the default, replaced by the last sample on `in.<p>`
  where that port exists. It sends once when the node starts and then on every
  change. A `stopwatch` that stops at `modulo` sends `enabled` false.
- An input `x` that is not a parameter's port is an output `x`. It repeats every
  sample on `x`, before the node handles it.
- The output has the field's name: `["scale1.input_min", "add1.in.0"]` reads the
  parameter `input_min` of `scale1`; `["if1.in.0", "show.in"]` repeats the
  input `in.0` of `if1`.
- A declared output keeps its name. An input's echo comes before a parameter's:
  `latch` has the input `reset` and the parameter `reset`, so its parameter has
  no output.
- Types: an input's echo has the input's type. A parameter's echo is `number`,
  `bool` or `map` as the parameter, else `any`.
- An echo output with no edge is never built and costs nothing.

WARNING: a parameter's echo sends at start. An edge from it to an `invoke` or a
`set` runs that command when the flow is deployed, restarted or hot-swapped.
This is the one way a block fires a command by itself.

The catalog (`dataflows/~act/node_types`) tells an editor which field is
which: per parameter `port` (`in.<p>` when it has one), `default` (typed: a
number stays a number) and `echo`; per type `port_types` and `echo_inputs`.

An editor shows the live values of a deployed flow with
`dataflows/<id>/~act/watch` (spec 06, "Live values"). The engine keeps the
last sample of every port from the start (spec 06 0.2.18), so a variable that
sent its value once at deploy shows in every later snapshot and in `ports`.

An editor shows the live values of a draft that is not deployed with
`dataflows/~act/preview {def}` (spec 06 0.2.16, ADR 0038 §5). The draft runs
in a sandbox: nothing is stored, and `set`, `invoke` and `publish` write
nothing. The rows are those of a watch, plus `sinks`: what each of these nodes
would write, and where. The first row already has the variables' start values.
A preview ends after 10 minutes; the editor opens it again with its latest
draft.

## Does a deployed flow work (spec 06 0.2.31, ADR 0045)

`dataflows/<id>/~val` shows the state of the flow (`state`, `error`,
`version`, `since`, `deployed_by`) and its counters in `stats`. You need only
read rights on the flow to see them:

| Key | What it counts |
|---|---|
| `nodes`, `edges` | the size of the compiled flow, custom blocks expanded |
| `samples_in` | samples the nodes took in from an edge or from their own source (`subscribe`, `liveliness`, `const`) |
| `samples_out` | samples the nodes sent on a wired output |
| `dropped` | samples the node queues dropped (`policy.queue`, `policy.overflow`) |
| `restarts` | restarts after a node panic |
| `commands.sent`, `.ok`, `.error` | the events of the `invoke` and `set` blocks; `error` also counts a run refused as `busy` |
| `last_sample_t` | when a node last took in a sample (µs); absent before the first one |

How to read them:
- `samples_in` stands still while the flow runs: no source sends. Check the
  source keys and the links behind them.
- `dropped` grows: a node is slower than its input. Make `policy.queue`
  bigger, or reduce the input with `throttle`, `deadband` or `window`. A
  queue also holds at most 16 MiB of values (spec 06 0.2.39): with large
  tables (10 000 rows take a few MiB each), a bigger `policy.queue` does not
  help. Send fewer tables, or smaller ones.
- `commands.error` grows: open a watch on the command block. Its `error`
  output has the code and the message.

The counters start from 0 at each deploy, `start` and `reload`, and at every
broker start (the engine deploys its stored flows again). A restart after a
panic keeps them and adds 1 to `restarts`. A stopped flow keeps its last
totals. A state change publishes `~val` at once. Between state changes,
`~val` goes out again only when a counter moved, at most once per
`metrics_interval_ms` of `wyrmd.json5` (default 10 s, never below 5 s). For
totals over a longer time, record `dataflows/<id>` with a historian watch.

## Example

A tank level in percent, on a flow value, and a state text that says `high` above 90 %:

```json5
{
  id: "tank", version: 1,
  nodes: {
    raw:   { type: "subscribe", key: "downstream/plc/tank/level_raw" },
    pct:   { type: "scale", input_max: 4095 },
    whole: { type: "round" },
    high:  { type: "if", op: ">", then: "high", else: "ok" },
    limit: { type: "number", value: 90 },
    show:  { type: "publish", node: "level" },
    state: { type: "publish", node: "state" },
  },
  edges: [
    ["raw.out", "pct.in"], ["pct.out", "whole.in"], ["whole.out", "show.in"],
    ["whole.out", "high.in.0"], ["limit.out", "high.in.1"], ["high.out", "state.in"],
  ],
}
```

## How the editor shows each block

WYRM Studio's flow editor draws a block as **fields**, one row each
(`studio/docs/design/specs/flow-editor.md` §3). It builds them from the
catalog (`dataflows/~act/node_types`) in `studio/business/lib/wyrm/mappers/flow_fields.dart`
(`fieldsOf`, `fieldLabel`, `isVariable`, `tailParams`).

**Pins (owner decision 2026-11-09).** The rows below are a
type's defaults: a block draws its *pinned* fields, and the inspector lists
every field with a pin to put it on the block or take it off. A field with a
wire is always a row. The user's choices travel in the definition's `layout`
(`flow-editor.md` §12).

**One field = one entity (owner decision 2026-11-08).** A field's
value, its binding and what it feeds are one row, never three:

- a field `p` of a block is the parameter `p` ∪ its input `in.<p>` ∪ its
  echo output `p` (ADR 0038 §1);
- the main value of a variable block (`number`, `string`, `bool`, `const`:
  input `in`, parameter `value`, output `out`) is ONE field `Value`;
- an operand (`in`, `in.0`, `in.1`, … that is no parameter's port) is a field
  with both ports: its input and its echo;
- a result (`out`, `quotient`, `remainder`, …) is a field with a right port
  only.

Binding INTO a field is an edge to its engine input (`in.<p>`; `in` for a
variable's `Value`, an operand's own port); binding OUT of a field is an edge
from its echo or output (`out` for a variable's `Value`, `p` for a
parameter). Older definitions that wired a variable's echoes `value` or `in`
still draw on the `Value` row; a new binding uses `out`.

Rules:

1. A row reads a human label: the catalog's `display`, else an override,
   else sentence case with a unit suffix in brackets. Numbered inputs `in.0`,
   `in.1` read `Input 1`, `Input 2`. Names a user or a device gave (points,
   `expression` variables, `wasm` ports, `invoke` arguments) stay as given.
   The engine name is the row's tooltip and stands under the label in the
   inspector.
2. Ports: `⇄` a left port (the engine has an input for the field) and a
   right port (its echo or output); `→` a right port only; `←` a left port
   only.
3. Order: fixed operands, then the parameters, then the variable inputs,
   then the parameters drawn after them (`tailParams`: `if` then,
   else; `concat` strict; `hub` ignore null), then the results. A sink names
   what it writes before the value.
4. A parameter is a row of the block when it has a port, belongs to the form
   in use, is set, has a default, is required, or is one of a pair the engine
   needs one of (`deadband` `abs`/`pct`). Maps, lists
   and the list of variable inputs (`inputs`) are edited in the inspector
   only.
5. In the inspector a parameter with `choices` is a dropdown, a `bool` a
   toggle, anything else a text field typed as the parameter's type (a
   number, text, JSON).
6. **A bound field shows the value that comes in along its wire, never the
   path** (accent colour on the block; read only, framed, with a `bound` mark
   in the inspector). The wire and the source row light when the pointer is
   over the field; the inspector's link menu has `Go to source` and
   `Unbind`. A bound field with nothing known yet shows nothing, not the
   typed value the binding replaces.
7. An operand of a type with catalog `values: true` holds a typed value:
   the node's config `values: {"<port>": <value>}` (spec 06 0.2.19). A
   binding replaces it; the typed value stays in the config and returns on
   unbind. Never on a parameter's port, `stopwatch.reset` or a variable's
   `in`. `case` reads its variable inputs as pairs: `Case 1`, `Then 1`, …
   A typed value is read as JSON (`5` is a number), except the text
   operands `in` of `table_from_csv`, `split`, `replace` and `json_parse`
   and a range text: they stay the text typed. A text of several lines (a
   CSV needs a header and a row) is typed in the value viewer: the eye of
   the row, then Edit; Enter starts a new line, ⌘/Ctrl+Enter saves. The
   inspector's row then grows to show the lines and keeps them.
8. Values are live. A draft that runs otherwise than the deployed version
   (its layout aside) runs as a preview (`dataflows/~act/preview`): the
   blocks show its values and each sink what it would write (`would write
   70.7`, a `preview` tag; nothing is written). A draft equal to the
   deployed version shows the watch's values (`dataflows/<id>/~act/watch`).
   Where neither has a sample the editor follows the wire back to its
   source field: a variable's or a parameter's typed value, a point's tree
   value.
9. Sinks (`publish`, `set`, `invoke`) show no echo outputs of their
   parameters (the engine has them; the editor leaves them out so a sink
   stays a sink). A `set` repeats what it writes on its point's row.
10. A key field takes a wire inside a scope (ADR 0040 §1; the catalog's
    `params[].scope`). When `Point` (`subscribe`, `liveliness`,
    `load_value`) or `Node` (`list_children`) gets a wire and the block has
    no scope, the editor asks for it on the field: `This block may read
    keys under`, with the key's parent and all below it proposed
    (`downstream/modbus/line1/**`), the site's sections as chips, and the
    engine's rule checked as it is typed (inside `downstream`, `dataflows`
    or `storage` of this site). Save writes `key_scope`; Cancel takes the
    wire away. The scope then shows as the row `Scope`; unbinding keeps it.
    The deployer's and the watcher's rights on the scope (for
    `list_children` also on its children, `<scope>/*`) are checked by the
    engine, not by the editor.
11. A block with behaviours (`invoke`, `set`, `load_value`, `list_children`:
    a `trigger` input and the event outputs) lists its fields in groups in
    the inspector: Target, Arguments, Behaviour, Events, State. On the
    block only what the user set or wired shows beyond the defaults in the
    table. An unbound `Trigger` of a command block is a `Run` button: the
    engine's `dataflows/<id>/~act/trigger {node}` on the DEPLOYED flow, off
    with the reason while the draft differs from the deployed version. An
    event output reads when it last fired, `error` with its code and
    message. In a preview the block's trigger row reads `would send …`.
12. An action dragged from the Tree tab becomes an `invoke` with `path`,
    `action` and one argument per parameter of the action (its default,
    else nothing yet); required arguments are rows of the block. The
    action's own parameter types come from the node's `~meta` and choose
    each argument's editor.
13. A custom block (ADR 0040 §3) is made from a selection (`Create custom
    block…`: a name, and a name per port; an input may get a default), kept
    in the definition's `blocks`, and drawn as one block per instance. Its
    inside opens on the canvas (`Open inside`, `Edit custom block`) with an
    `Inputs` block and an `Outputs` block: a wire from `Inputs.<a>` to an
    inner field is the `to` of input `a`, a wire from an inner output into
    `Outputs.<x>` the `from` of output `x`. The My blocks tab lists the
    flow's blocks and the site's library (`list_blocks`); a library block
    placed is copied into the flow with the blocks it uses (`get_block`).
14. On a broker without ADR 0040 (no `scope` in the catalog, no type with
    `trigger: true`, `list_blocks` not answered) the editor draws the
    older shape and says why a thing is off: a key field takes no wire
    (`This broker cannot bind …`), `Run` is off, My blocks and the
    custom-block items of the menu are off.

| Type | Fields on the block, in order | Field ← engine | Inspector only | Editors |
|---|---|---|---|---|
| `number`, `string`, `bool` | Value ⇄ | Value = `in` → `value` → `out` | — | number box; text; toggle |
| `const` | Value → | Value = `value` → `out` | — | JSON or text |
| `subscribe` | Point ⇄ · Scope (once a wire feeds Point, or a scope is written; a pencil opens its prompt) · `<point>` → · Error → (once a wire feeds Point) | `in.key` → `key`; `key_scope`; the point's value on `out`; `error` | — | Point: a text, or a wire; Scope: the prompt on the field, or a text field that says why a scope is refused |
| `liveliness` | Node ⇄ · Scope · Alive → · Error → (as `subscribe`) | `in.key` → `key`; `key_scope`; `out` (true while the node is there); `error` | — | as `subscribe` |
| `timer` | Period (ms) ⇄ · Count → | `in.period_ms` → `period_ms`; `out` | — | — |
| `expression` | Expression → · Trigger → · Quality → · `<name>` ⇄ … · Output → | `in.<name>` ⇄ | Inputs (list) | Trigger, Quality dropdowns |
| `filter` | Input ⇄ · Expression → · Output → | `in`; `expr` | — | — |
| `latch` | Input ⇄ · Reset ⇄ · Reset mode · Output → | `in`, `reset` (operands); `reset` parameter (no echo: the input took the name) | — | Reset mode dropdown |
| `delay` | Input ⇄ · Delay (ms) ⇄ · Output → | `in`; `in.ms` → `ms` | — | — |
| `scale`, form `k × in + b` | Input ⇄ · Factor ⇄ · Offset ⇄ · Output → | `in`; `in.k` → `k`, `in.b` → `b`; `out` | Form | Form dropdown |
| `scale`, form `Range` | Input ⇄ · Input min ⇄ · Input max ⇄ · Output min ⇄ · Output max ⇄ · Output → · Input out of range → | `in.input_min` → `input_min`, … | Form | Form dropdown |
| `deadband` | Input ⇄ · Absolute change ⇄ · Percent change ⇄ · Output → | `in`; `in.abs` → `abs`, `in.pct` → `pct` | — | — |
| `window` | Input ⇄ · Size (s) ⇄ · Kind → · Function → · Max samples → · Output → | `in`; `in.size_s` → `size_s`; the others config only | — | Kind, Function dropdowns |
| `publish` | Value name · Value ← | `in` | Meta | — |
| `set` | `<point>` ⇄ (a behaviour that is set shows too) | `in` → its echo `in` | Target: Point (`path`) · Behaviour: Trigger (unbound: `Run`) · Auto run · Every · Enabled · Run on start · Write on · Deadband · Allow bad quality · Events: Sent, Ok, Error · State: Running, Last run | Run button (`~act/trigger`); toggles; Every: a number and its unit; Run on start asks first with the catalog's warning |
| `invoke` | header `<node> · <action>` · `<required argument>` ⇄ … · Trigger ⇄ · Ok → · Error → (a behaviour that is set shows too) | `arg.<name>` ⇄ (constant in `args`); `trigger`; `ok`, `error` | Target: Node (`path`), Action · Arguments: the action's other parameters · Behaviour: Run when (`in`), Auto run, Every, Enabled, Run on start, Run on, Allow bad quality · Events: Sent · State: Output (`out`), Result, Running, Last run | an argument as its action types it (choices, toggle, number, text); Run button; Every: a number and its unit; Run on start asks first |
| `wasm` | Artifact → · `<input>` ⇄ … · `<output>` → … | ports named by `inputs`/`outputs` | Config, Fuel, Memory (MB) | — |
| `add`, `subtract`, `multiply`, `divide`, `max`, `min` | Input 1 ⇄ · Input 2 ⇄ · … · Output → (− / +, at least 2) | `in.0`, `in.1`, …; `out` | — | operands typed (`values`) |
| `abs`, `not`, `length` | Input ⇄ · Output → | `in`; `out` | — | `in` typed (`values`) |
| `round` | Input ⇄ · Precision ⇄ · Min precision ⇄ · Output → · Text → | `in`; `in.precision` → `precision`, `in.min_precision` → `min_precision`; `out`, `text` | — | `in` typed (`values`) |
| `modulo` | Input ⇄ · Modulo ⇄ · Quotient → · Remainder → | `in`; `in.modulo` → `modulo` | — | — |
| `if` | Operation ⇄ · Input 1 ⇄ · Input 2 ⇄ · … · Then ⇄ · Else ⇄ · Output → | `in.op` → `op`; `in.<n>`; `in.then` → `then`, `in.else` → `else` | — | Operation dropdown (`=`, `!=`, `and`, `or`, `>`, `<`, `>=`, `<=`, `contains`, `starts_with`, `ends_with`); operands typed |
| `case` | Input ⇄ · Operation ⇄ · Case 1 ⇄ · Then 1 ⇄ · … · Else ⇄ · Output → (− / + by a pair, at least one) | `in`; `in.op` → `op`; pairs `in.<n>` by position; `in.else` → `else`; `out` | — | Operation dropdown; cases and thens typed (`values`) |
| `hub` | Input 1 ⇄ · Input 2 ⇄ · … · Ignore null ⇄ · Output → · Index → · On change → | `in.<n>`; `in.ignore_null` → `ignore_null`; outputs | — | Ignore null toggle; operands typed |
| `stopwatch` | Reset ⇄ · Enabled ⇄ · Interval (s) ⇄ · Step ⇄ · Modulo ⇄ · Loop ⇄ · Reset value ⇄ · Output → · On loop → | `reset`; `in.<p>` → `p` | — | Enabled, Loop toggles |
| `trace` | Tracing ⇄ · Message ⇄ · Input 1 ⇄ · Input 2 ⇄ · … | `in.tracing` → `tracing`, `in.msg` → `msg`; `in.<n>` | — | Tracing toggle; operands typed |
| `concat` | Input 1 ⇄ · Input 2 ⇄ · … · Strict ⇄ · Output → | `in.<n>`; `in.strict` → `strict`; `out` | — | Strict toggle; inputs typed (`values`) |
| `load_value` | Point ⇄ · Scope · Trigger ⇄ · Error → · Output → | `in.key` → `key`; `key_scope`; `trigger`; `error`, `out` | Behaviour: Auto run, Every, Enabled · Events: Ok · State: Running, Last run | as `subscribe` for Point and Scope; Run button (`~act/trigger`, the caller reads the key and the scope) |
| `list_children` | Node ⇄ · Scope · Trigger ⇄ · Error → · Output → | `in.path` → `path`; `path_scope`; `trigger`; `error`, `out` | as `load_value` | as `load_value` |
| `substring`, `replace`, `split`, `join`, `get` | Input ⇄ · `<parameter>` ⇄ … · Output → | `in`; `in.<p>` → `<p>`; `out` | — | a parameter typed as the catalog says |
| `make_object`, `make_array`, `select` | `<input>` ⇄ … (`select`: Index ⇄ first) · Output → (− / +) | `in.<name>` (named inputs keep their names); `in.index` → `index`; `out` | Inputs (list) | inputs typed (`values`) |
| `stats` | Input ⇄ · Min → · Max → · Average → · Sum → · Count → | `in`; `min`, `max`, `avg`, `sum`, `count` | — | — |
| `changed`, `rising_edge`, `falling_edge` | Input ⇄ · On change → / On edge → | `in`; `on_change` / `on_edge` (an event: the row reads when it fired) | — | — |
| `counter`, `toggle` | Input ⇄ · Reset ⇄ · Step ⇄ · Initial ⇄ · Output → | `in`, `reset`; `in.<p>` → `<p>`; `out` | — | Initial: a number / a toggle |
| `sample_and_hold` | Input ⇄ · Trigger ⇄ · Output → | `in`, `trigger`; `out` | — | — |
| `debounce`, `throttle` | Input ⇄ · Quiet time (ms) ⇄ / Period (ms) ⇄ · Output → | `in`; `in.ms` → `ms`; `out` | — | — |
| `block:<name>` (an instance of a custom block) | header `MY` · `<input>` ⇄ … · `<output>` → … · `Open inside` | an input: the inner input its `to[0]` names (its constant in `values`, else the block's `default`); an output: the inner output `from`; live values from the rows `<instance>/<inner>` | — | an input typed as any value (`2` is a number, `AHU-` a text) |
| `constant` | Name ⇄ · Value → | `in.name` → `name`; `out` | — | Name dropdown |
| `factorial`, `parse_number`, `sin`, `cos`, `tan`, `cot`, `asin`, `acos`, `to_degrees`, `to_radians` | Input ⇄ · Output → | `in`; `out` | — | `in` typed (`values`) |
| `log`, `power`, `root`, `atan` | Input ⇄ · Base / Exponent / Degree / X ⇄ · Output → | `in`; `in.<p>` → `<p>`; `out` | — | — |
| `bound` | Input ⇄ · Min ⇄ · Max ⇄ · Input out of range → · Output → | `in`; `in.min`, `in.max`; outputs | — | — |
| `round_up`, `round_down` | Input ⇄ · Precision ⇄ · Output → · Text → | `in`; `in.precision`; `out`, `text` | — | — |
| `format_number` | Input ⇄ · Format ⇄ · Decimal separator ⇄ · Group separator ⇄ · Output → | `in`; `in.<p>`; `out` | — | — |
| `average`, `median`, `mode`, `std_deviation`, `variance` | Input 1 ⇄ · Input 2 ⇄ · … · Output → (− / +) | `in.<n>`; `out` | — | operands typed (`values`) |
| `left`, `right` | Input ⇄ · Length ⇄ · Output → | `in`; `in.length`; `out` | — | — |
| `trim`, `base64_encode`, `url_encode`, `url_decode`, `to_camel_case`, `from_camel_case` | Input ⇄ · Output → | `in`; `out` | — | `in` typed (`values`) |
| `base64_decode` | Input ⇄ · Output → · Bytes → | `in`; `out`, `bytes` | — | — |
| `hash` | Input ⇄ · Algorithm ⇄ · Output → | `in`; `in.algorithm`; `out` | — | Algorithm dropdown |
| `json_parse` | Input ⇄ · Output → · Parse error → | `in`; `out`, `parse_error` | — | — |
| `json_stringify` | Input ⇄ · Pretty ⇄ · Output → | `in`; `in.pretty`; `out` | — | Pretty toggle |
| `now` | Input ⇄ (a trigger: a wire, no typed value) · Every ⇄ · Output → (a date and time) | `in`; `in.interval_ms` → `interval_ms`; `out` | — | Every: a period in a unit; the viewer: the local date, UTC and the µs |
| `date_time` | Year ⇄ · Month ⇄ · Day ⇄ · Hour ⇄ · Minute ⇄ · Second ⇄ · Millisecond ⇄ · Time zone ⇄ · Output → (a date and time) | `in.<p>` → `<p>`; `out` | — | Time zone: a text with a menu of zones (`UTC`, IANA names, `±HH:MM`) |
| `date_format` | Input ⇄ (a µs value as a date and time) · Format ⇄ · Time zone ⇄ · Output → | `in`; `in.format`, `in.time_zone`; `out` | — | Time zone: the zone menu with `auto` first |
| `date_parse` | Input ⇄ · Time zone ⇄ · Time → (a date and time) · Year → · … · Weekday → | `in`; `in.time_zone`; the parts | — | Time zone: the zone menu |
| `date_math` | Input ⇄ · Operation ⇄ · Year ⇄ · … · Millisecond ⇄ · Time zone ⇄ · Output → (Input and Output as a date and time) | `in`; `in.<p>`; `out` | — | Operation dropdown; Time zone: the zone menu |
| `date_range` | Input ⇄ · ▸ Next ← · ▸ Previous ← (buttons: a sample on the wire presses them) · Format ⇄ · Delimiter ⇄ · Keep special ⇄ · Week start ⇄ · Time zone ⇄ · Start → · End → (dates and times) · This range → · Next range → · Previous range → · Formatted → · Duration → | `in`, `next`, `previous`; `in.<p>`; outputs | — | Input: a text with a menu of range texts (`today`, `lastWeek`, `current24hours`, …); Keep special, Week start dropdowns; Time zone: the zone menu; Next, Previous: an off button that says a wire presses it |
| `router` | Input ⇄ · Condition ⇄ · Operation ⇄ · Case 1 ⇄ · Case 2 ⇄ · … · Single output ⇄ · Else → (− / + adds a case with its output, removes both with their wires) | `in`, `condition`; `in.op`, `in.single_output`; a case row is one field: `in.<case>` on the left, `out.<case>` on the right (a named case reads its name); `else` | Inputs (list) | Operation dropdown; cases typed (`values`) |
| `event_gate` | Reset ⇄ · Log order ⇄ · Input 1 ⇄ · … · On finish → · Order → | `reset`; `in.log_order`; `in.<n>`; outputs | — | Log order dropdown |
| `catch_error` | Input 1 ⇄ · … · Output → · Code → · Source → · On error → | `in.<n>`; outputs | — | — |
| `load_history` | Point ⇄ · Scope · Time range ⇄ · Rollup ⇄ · Window ⇄ · Trigger ⇄ · Error → · Output → | `in.key` → `key`; `in.<p>`; `trigger`; `error`, `out` | Behaviour: Auto run, Every, Enabled · Limit, Time zone · Events: Ok · State: Running, Last run | as `load_value`; Time range: a text with the range menu; Rollup dropdown; Time zone: the zone menu; Run button (a refusal shows the broker's words); the viewer shows `out` as a table, `t` as dates |
| `get_node` | Node ⇄ · Scope · Trigger ⇄ · Error → · Output → · Actions → | `in.key` → `key`; `trigger`; `error`, `out`, `actions` | as `load_value` | as `load_value` |
| `table` | Value ⇄ | Value = `in` → `value` → `out` | — | typed in the viewer's grid (cells, rows, columns; Edit as JSON too); the viewer shows every row, the counts, a filter, Copy CSV and Copy JSON |
| `table_recorder` | Reset ⇄ · Input 1 ⇄ · … · Enabled ⇄ · Buffer size ⇄ · Time window (s) ⇄ · Ignore null ⇄ · Output → | `reset`; `in.<n>`; `in.<p>`; `out` | Inputs (list) | — |
| `table_from_csv`, `table_to_csv`, `table_from_json`, `table_to_json` | Input ⇄ · `<parameter>` ⇄ … · Output → (· Parse error →) | `in`; `in.<p>`; outputs | — | `table_from_csv` Input: a text of several lines (its first line and `↲ +N` on a row); the viewer's "As table" tab reads it by the block's `delimiter` and `with_header` and writes edits back as CSV |
| `table_map_columns` | Input ⇄ · Retain columns ⇄ · Output → · Error → | `in`; `in.retain_columns`; outputs | Mapping (list of name/from) | Mapping: rows of name and from |
| `table_sort`, `table_aggregate`, `table_select_rows`, `table_select_columns`, `table_row_cells`, `table_transpose`, `table_columns`, `table_from_map` | Input ⇄ · `<parameter>` ⇄ … · Output → | `in`; `in.<p>`; outputs | — | Method / Order dropdowns |
| `table_filter`, `table_remove_rows`, `table_edit_rows` | Input ⇄ · (Cells ⇄) · Output → · Error → | `in`; (`in.cells`); outputs | Expression | Expression: multi-line |
| `table_group_by`, `table_rollup` | Input ⇄ · `<parameter>` ⇄ … · Output → | `in`; `in.<p>`; `out` | Aggregates (list of column/method/as) | Aggregates: rows of column, method, as |
| `table_join` | Input ⇄ · Right ⇄ · Column ⇄ · Right column ⇄ · Join ⇄ · Output → | `in`, `right`; `in.<p>`; `out` | — | Join dropdown |
| `table_page` | Input ⇄ · ▸ Next ← · ▸ Previous ← · ▸ First ← · ▸ Last ← (buttons, as `date_range`) · Page size ⇄ · Page ⇄ · Output → · Current page → · Total pages → | `in`, triggers; `in.<p>`; outputs | — | the four buttons: off, a wire presses them |

Limits of single types that the table does not show:

- `const` has no input: it sends its value once, at the start.
- `delay` has no mode: for a window or a wait use `throttle` or `debounce`.
- `concat` has no separator.
- An instance of a custom block has no row of its own in `watch` (ADR 0040,
  deferred).
- `load_history` gives `t` in microseconds and fixed column names; a
  `table_map_columns` renames them.
- `table_from_json` keeps a nested list as one cell.
- The rows of `table_filter`, `table_join` and the table editors above describe the editor before spec 06 0.2.46; the editor follows ADR 0077 in its own change (ports and hints come from the catalog).

The editor takes the ports from the catalog (a parameter's `port`), so a
port the engine adds shows without an editor change. Parameters the engine
has no input for show no left port, and a wire dragged onto them is refused
with `<field> takes no input: type its value`. Today these are `expression`
`expr`, `trigger`, `quality`; `filter` `expr`; `latch` its
parameter `reset`; `window` `kind`, `fn`, `max_samples`;
a scope (`key_scope`, `path_scope`); the command targets (`set.path`,
`invoke.path`, `invoke.action`, ADR 0040 §1a) and `run_on_start`
(`crates/wyrm-flow/src/catalog.rs`).
