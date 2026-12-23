# Data storage and history

This page tells you where WYRM keeps point values, how to record history in
the broker, how to read it back, and what the limits are. Decision: ADR 0014.

## 1. What the broker keeps

| What | Where | How long | Who reads it |
|---|---|---|---|
| The **last value** of every point (`~val`) | the point's owner (its link, the flow engine, broker storage) in RAM; a Zenoh `memory` storage only for `sys`, each flow's state and external links (ADR 0054) | while the owner runs | every `subscribe` (the last value first, then live), `get ~val` |
| **History** of the points you watch | `data_dir/history/v2`, one file per UTC day (section 4a) | until `retention_days` or `auto_purge` deletes the day | `sys/history/<group>/<watch>` ▸ Get History |
| Control-plane state (links, ACL, flows, settings) | `data_dir/state` (WAL + snapshot) | always | the admin |

The last values are not saved: after a restart a point has a value again when
its link publishes one. History is recorded only for points in a watch group.

Broker storage (`wy/<site>/storage`, values that people create) is kept in
`data_dir/storage/storage.redb`. To change a storage value in the explorer,
click it in Metrics and type the new value:

| Type | Type it as | Example |
|---|---|---|
| `number` | a number; a unit after it is ignored | `21.5` |
| `bool` | choose `true` or `false` | |
| `string` | text | `north wing` |
| `map` | a JSON object | `{"mode": "eco", "limit": 40}` |
| `array` | a JSON array | `[1, 2, 3]` |
| `binary` | hex bytes, `0x` before them is optional | `0x0a1b` |
| `dynamic` | JSON, or else text | `{"on": true}` or `hello` |

The explorer does not send text that is not of the value's type. It shows
why under the value, for example "a JSON object".

## 2. Record history

Open `wy/<site>/sys/history`.

1. ▸ **Add Watch Group**: Name, Logging Type, Interval, Buffer Flush Time.
2. Open the group ▸ **Add Watch Path**: Path. Write `downstream/<link>/<point>`
   (this site), or the full key `wy/<site>/downstream/…` (this site or a
   downstream site). Flow outputs (`dataflows/<flow>/…`) work too.
3. The watch appears as `w1`, `w2`, … with the point key as its name.
4. The point itself shows that it is recorded: its `~meta` gets
   `attr.history` (the watch keys), its row in the tree and in Metrics a
   history mark; a click on the mark opens its history (ADR 0016). A
   downstream site's point recorded here gets the mark as seen through
   this site's gateway (`sys/overlays/.sites`, ADR 0020), not on the
   downstream site itself.

| Logging Type | Records |
|---|---|
| None | nothing (the group is paused) |
| Interval | the last value of each point every Interval seconds, changed or not |
| All Data | every update |
| Point Change | an update whose value or quality differs from the last one recorded |

Only if more than 4096 updates of a point wait for the historian
(overflow) does it keep the newest one until it has caught up; the lost
updates are counted (`EventStream::dropped`, see `docs/links.md` "Streams
and a slow consumer").

- **Buffer Flush Time** (seconds, 0.1 to 600): rows wait in memory, then go
  to disk in one write. A longer time writes less often; a crash loses the
  rows in memory.
- **Interval** (seconds, 0.1 to 86 400): Interval logging only.
- Change them with the group's ▸ **Edit**. A watch's `enabled` pauses one
  point.
- After a restart or a router rebuild the group goes on; the first value it
  sees is not stored again if it is the one already stored.

## 3. Read history

The watch ▸ **Get History** (needs `config` on `sys/**`, as every action
here: the rows are point values):

| Field | Meaning |
|---|---|
| Timerange | `<from>/<to>` in RFC 3339: `2026-10-22T08:00:00Z/2026-10-22T12:00:00Z`. A date alone is its midnight UTC; an offset (`+03:00`) is allowed; an empty end is now: `2026-10-22/`. |
| Interval | `none`, or a number and `s`, `m`, `h`, `d`, `w`: `5m`, `1h`, `1d`. One row per interval, starting at `from`. |
| Rollup | how the samples of one interval become one value: `none` (the first), `first`, `last`, `avg`, `min`, `max`, `sum`, `count`, `delta` (last − first), `and`, `or` (booleans). A Rollup without an Interval gives one row for the whole range. |
| Rows | at most this many rows: 1 000 by default, at most 10 000. |

The answer is a table (in the explorer: output ▸ **Table..**):

- raw rows: `time`, `value`, `quality` (`good`, `uncertain`, `bad`);
- with an Interval or a Rollup: `time` (the interval start) and `value`.
  Rollups skip `bad` samples; intervals without samples give no row.

Each watch also shows `start_date` and `end_date`. It does not show
its last value (DSA's Last Written Value): the point itself has it.

### Without `sys`: the point's own history

Everyone who may read a point's value may read its history; no `sys` rights
are needed (spec 05 0.1.10):

| Where | How |
|---|---|
| Explorer | the history mark after a recorded point's name, or right-click a recorded point (in Data or Metrics; `attr.history`, as DSA's `@@getHistory`) ▸ **View History**: presets 1 h, 24 h, 7 d, 30 d, or From/To, Interval, Rollup ▸ Load; a chart of the numeric values (bad samples as red dots) and the rows; the store that records it at the top (a choice when there are several) |
| Zenoh | `get wy/<site>/downstream/<link>/<point>/~val?history=2026-10-22T08:00:00Z..&agg=avg&window=5m` (spec 01/03): one or more replies, each a CBOR array of `[t, v, q]` (or `[t_start, v]`) |
| Rust | `WyrmClient::history(node, &HistoryQuery::from_text(from, to, agg, window, limit)?)`; `HistoryQuery` holds parsed values (`TimeUs`, `Rollup`, `Window`, `NonZeroUsize`) |
| Dart | `api.history(key, from: …, to: …, agg: …, window: …)` (gateway and FFI) |
| CLI | `wyr values wy/<site>/downstream/mock/g0/p0 --from 2026-10-22 --agg avg --window 1h` |
| Gateway WS | op `history`, `args {from, to, agg, window, limit}`; needs `read` on the point |

- Parameters: `history=<from>..<to>` (an empty end is now) or `since=<from>`;
  `agg` and `window` as Rollup and Interval above; `limit` rows (10 000 by
  default, at most 100 000; the gateway gives at most 10 000). Each parameter
  at most once and no other (spec 01 0.2.35): a repeated or unknown one is
  `invalid_parameter`.
- This site's broker answers for its points; a downstream site's broker
  answers for the points it records.
- Every watch also answers at its own key
  (`wy/<site>/sys/history/<group>/<watch>/~val?history=`): that is where a
  downstream site's point recorded here is read (ADR 0020). Through the
  gateway it needs read on the point itself.
- A point nobody records has no history: the answer is empty. A wrong
  parameter or a wildcard in the key is an error.

## 4. Space and purging

`sys/history` shows `rows_written`, `writes_per_second`, `rows_pending`,
`rows_dropped`, `last_flush`, `database_size`, `space_available`, `series`,
`day_files` and `oldest_day`. A group shows its `logging_type`, `interval`
and `buffer_flush_time`.

| Setting | Default | Effect |
|---|---|---|
| `auto_purge` | on | Every minute: while the disk has less free space than `disk_space_remaining`, delete the oldest day. |
| `disk_space_remaining` | 1024 MiB | The free space `auto_purge` keeps. |
| `retention_days` | 0 (keep) | Every minute: delete days older than this. |
| `keep_after_sync_days` | 90 | With at least one sink (section 6): delete a day once every sink confirmed it and it is older than this; 0 keeps only what is not sent; empty: off. |

- The current day is never deleted by these rules.
- `retention_days` and `auto_purge` never wait for a sink: the equipment
  keeps recording while the cloud may be down. Rows a sink had not confirmed
  are counted in its `rows_dropped_unsent`.
- ▸ **Purge** {Timerange} on `sys/history` deletes every point's rows in the
  range; on a watch, that point's rows only.
- ▸ **Unsubscribe** stops recording a point and keeps its rows; ▸
  **Unsubscribe and Purge** deletes them too. A group's ▸ **Delete** with
  Purge deletes the rows of all its watches.
- Every change, purge and automatic deletion is in the audit journal
  (`history_group`, `history_watch`, `history_options`, `history_purge`,
  `history_format_reset` for the removal of the old store format).

## 4a. How the history is stored (ADR 0053)

The store is in `data_dir/history/v2`: `index.redb` (series names, journal
numbers, the format) and `days/<UTC day>.redb`. Retention and Auto Purge still
delete whole day files. Inside a day file:

| Table | Holds |
|---|---|
| `blocks` | sealed samples: one block per series and 15-minute span (UTC, aligned), columns of time, value and quality |
| `heads` | a copy of each block's header: count, first and last time, first, last, min, max and sum of the good samples |
| `tail` | samples not sealed yet, one row each (`[value, quality]` in CBOR) |
| `journal` | sealed change journal for sinks (section 6): packed blocks of up to 4096 entries |
| `changes` | journal entries not sealed yet |

- The historian writes every sample into `tail` (and `changes`) at each flush.
  It **seals** after each flush and once a minute: a span that ended more than
  60 s ago becomes one block, and its tail rows are removed. A late sample (up
  to 31 days back) is sealed with its span's block, which is then written
  again. One seal does at most `SEAL_BUDGET` (200 000) rows of work and goes on
  at its next call; a span or a journal block is never split by the budget.
- A rollup is answered from the heads of the blocks that lie whole inside one
  window, and decodes only the blocks at the edges of the range or of a
  window. A window of 1 h, 1 d or any other length is allowed: the header path
  needs no alignment. Sums and averages add in one order on every path, so a
  query gives the same bits before and after a seal.
- A row or block that does not decode (a newer broker's, or a damaged one) is
  kept on disk: the seal leaves it as it is, and reads (Get History,
  `~val?history=`, start and end dates, a watch group's start, and the
  sinks' feed for a data block) pass over it with one warning per read and
  go on. A journal block that does not decode stops the sinks' feed and the
  standby's history at its first number: its entries are unknown. A head that does
  not decode has its block read in its place. A rollup over whole blocks
  reads only their heads, so a block whose head reads and whose columns do
  not is still folded from its head there, while a raw read passes over it
  (ADR 0053). An explicit purge, Auto Purge and Retention Days delete what
  their range covers, whether it decodes or not.
- One span of one point is sealed as one block, whole: the seal holds it in
  memory, about 120–200 B per sample at its peak (measured 2026-11-30:
  `crates/wyrm-history/tests/seal_peak.rs`). At 1 Hz that is 0.1 MiB, at 10
  Hz 1.7 MiB, at 100 Hz 11 MiB, at 1 kHz 100 MiB. Record a point at **100 Hz
  at most** (Interval logging stops at 10 Hz; All Data and Point Change
  record what the point publishes): a faster point is not refused, but on the
  2 GB board one seal of it takes a large part of the memory.
- Old format (`data_dir/history/index.redb`, `days/`): the broker does not
  read it and deletes it at start, with a log line and the audit record
  `history_format_reset`. It does not delete it while an update of the broker is
  on trial (`update.json` says `trial`, ADR 0048): a rollback then finds its
  old history. The first start after the update is confirmed deletes it. A
  backup with a history section of the old format is not restored for
  `history` (`history_format`, `docs/backups.md` section 4); a `replace`
  restores its other sections.

## 5. Limits

| What | Limit |
|---|---|
| Watch groups | 64 |
| Watches | 10 000 in all, one point each (no wildcards), never `sys` |
| Rows in memory | 200 000 for all groups; more are dropped (Rows Dropped) |
| Sample time | the source's time; more than 5 min ahead of the broker's clock or more than 31 days back: dropped (Rows Dropped) |
| Get History | 10 000 rows per call (`~val?history=`: 100 000) |
| One read | at most 5 000 000 units read (`MAX_SCAN`): a sample decoded, a tail row, or a block header read each count 1. A longer range is refused: ask for a shorter one. A year of 1 Hz at an interval of 1 h is about 35 000 headers. 4 reads at a time, others wait up to 5 s |
| Recording rate | 100 Hz per point at most (one span sealed whole: about 11 MiB at 100 Hz, 100 MiB at 1 kHz); not enforced |
| Gap at a router rebuild | about a second: samples then are not recorded |
| Sinks | 16; a batch at most 5 000 rows and 1 MiB |

## 6. Sending the history on: sinks (ADR 0026)

A sink lets one link read what the historian writes, in batches, and send it
on to another database (InfluxDB, PostgreSQL, MySQL, MongoDB, DynamoDB). The
historian stays the store on the site; only it deletes.

1. Install the link that sends the rows.
2. On `sys/history/sinks` ▸ **Add Sink** {Name, Link, Groups, From}: the
   watch groups it takes, comma separated (empty: all); From `start` sends
   everything on disk, `now` only what is written from now on. The link gets
   a requester key and, if it runs as a process, starts again; the broker
   rebuilds once.
3. The link asks ▸ **Next Batch** {After, Max} on its sink and gets
   `{rows: [{seq, key, t, v, q}], next, last}` (`last`: the journal's last
   entry when read, so `last − next` bounds what still waits; the sync links
   show it as `backlog`, ADR 0056); it stores the rows, then asks again
   with `after` = `next`. That `after` confirms every row up to it (at least
   once: a lost reply sends the batch again, so the database must replace on
   `(key, t)`). At most 5 000 rows and 1 MiB per batch.

Only the sink's link may ask (it signs as `link:<id>`); a person who ran
Next Batch would confirm rows the database never got, so it is refused.
A sink shows `link`, `groups`, `confirmed_seq`, `lag_entries` (journal
entries after the cursor; rows of other groups count too), `rows_sent`,
`rows_dropped_unsent` and `last_request`; actions Edit, Reset Cursor {start |
now} and Remove. Every row written gets a journal number, so a late row or a
row written again is sent again. Rows recorded before this version have no
number and are not sent.

### Sink links

Each database is a link package of its own (ADR 0026), built on
`wyrm-history-sync`: a WASM package by default, a process package from the
same code. Install it, then:

1. Give it the params: `sink` (the sink's key, `wy/<site>/sys/history/sinks/<name>`:
   Copy Path on the sink), `batch` (rows per batch, default 500, at most 5 000),
   `idle_s` (wait when nothing is new, default 5), `retry_s` (longest wait after
   an error, default 60), and the database's own params (below). Put the
   database's host in the link's `net` list (a host name is allowed:
   `db.example.com:443`; a name reaches public addresses only, so a database on
   the LAN needs its address too: `db.lan:5432, 10.0.5.20:5432`). A WASM package reaches TLS only when it is built for
   the world `wyrm:app@0.3.0` (every `wyr link pack` since 2026-11-01, ADR
   0030); one built for 0.2.0 answers `not_supported` to TLS: rebuild it or
   use the process package.
2. ▸ **Set Password**: the password or token, kept in the link's sealed store
   (never a param: the registry keeps params in the clear).
3. Add the sink for this link (section above), then ▸ **Test Connection**.

The link shows `status` (connecting, reading, idle, waiting after an error,
failed, paused), `error`, `rows_sent`, `rows_refused`, `last_batch` and
`cursor`; ▸ Pause and ▸ Resume (kept across restarts). A failed link (wrong
token, a missing table, no rights) waits for a change: Set Password, Resume
or new params.

A row the database refuses for its data (a value too long or too large, a
type it cannot take) does not stop the link (security review HS-1, ADR 0031):

1. The link writes that batch again one row at a time.
2. It skips each row the database refuses alone, logs its key and time
   (never the value) at `warn`, and counts it in `rows_refused`; `error`
   names the reason.
3. It confirms the batch, so the cursor moves past the skipped rows.
4. When the very first rows since the link started are all refused, the link
   stops as `failed` instead: the database refuses everything, not one row.
   Link params that do not do (no `sink`, an unknown field) are `failed` too, with the
   reason in `error`, until you edit them.

CAUTION: a skipped row is not sent again. Read `rows_refused` and `error`
after a change of schema or of a point's type.

| Link | Params | Writes |
|---|---|---|
| `influxdb` | `url` (`https://host[:port][/base]`; `http://` only to loopback unless `insecure_plaintext`), `org`, `bucket`, `measurement` (default `wyrm`), `ca_pem`, `timeout_ms` | v2 write API (InfluxDB 2.x and 3.x), line protocol at µs: tags `site`, `key`; fields `value` (float: every number, and a bool as `1.0`/`0.0`), `value_text` (text) and `quality`, so a series never changes a field's type. Integers beyond 2^53 lose precision. A row that is not a number, a bool or text is skipped. `measurement` may not start with `#` or `_`. WARNING: links before 2026-11-01 wrote integers as integer fields, bools as bool fields and text in `value`; InfluxDB refuses a float `value` for such a series until the next shard group (2.x) or for good (3.x). Give the link a new `measurement` after the upgrade, or such rows count in `rows_refused`. |

| `postgres` | `host`, `port` (5432), `database`, `user`, `table` (`wyrm_history` or `schema.table`), `sslmode` (`require`, default, or `disable`: loopback only unless `insecure_plaintext`), `ca_pem`, `timeout_ms`, `create_table` (true) | One table `site, key, t timestamptz, value double precision, value_text text, quality smallint`, primary key `(key, t)`, upsert. TLS by `SSLRequest`; SCRAM-SHA-256, or a cleartext password over TLS or to loopback; MD5 is refused. TimescaleDB too (make the table a hypertable yourself). |

| `dynamodb` | `region`, `table`, `access_key_id`, `endpoint` (default the region's; `http://` only to loopback, for DynamoDB Local, unless `insecure_plaintext`), `ttl_days` (0: none), `create_table` (false), `ca_pem`, `timeout_ms` | BatchWriteItem, 25 puts per request, SigV4; partition key `key`, sort key `t` (µs), `site`, `value` (N, BOOL, S or NULL), `quality`, `expiration` (epoch s) with `ttl_days`: switch the table's TTL on in AWS. The secret access key with Set Password. |

| `mysql` | `host`, `port` (3306), `database`, `user`, `table` (`wyrm_history`), `ssl` (`require`, default, or `disable`: loopback only unless `insecure_plaintext`), `ca_pem`, `timeout_ms`, `create_table` (true) | MySQL and MariaDB. One table `` site, `key` VARCHAR(700), t DATETIME(6), value DOUBLE, value_text TEXT, quality `` (utf8mb4), primary key `` (`key`, t) ``, `INSERT … ON DUPLICATE KEY UPDATE`; text as hex literals. TLS by `SSLRequest`; `caching_sha2_password` (the full login only over TLS: no RSA) or `mysql_native_password`. A key over 700 characters is skipped. |

| `mongodb` | `host` (the primary or a mongos; `mongodb+srv` is not resolved), `port` (27017), `database`, `collection` (`wyrm_history`), `user`, `auth_source` (`admin`), `tls` (true; false only to loopback unless `insecure_plaintext`), `ca_pem`, `timeout_ms`, `ttl_days` (0: no TTL index) | OP_MSG; one document per row, `_id: {k, t}`, with `site`, `key`, `t` (µs), `ts` (a date), `value`, `quality`; a batch is one `update` of replace-upserts, `ordered: false`. SCRAM-SHA-256 (an ASCII password: it is not SASLprep-normalised). With `ttl_days`, a TTL index on `ts`. |

## 7. Other historians

A link can record history itself (another database, a cloud service): give
it a `read` grant on the points (`requester` in its package, or `sys/links/<id>`
▸ Grant Access, ADR 0013). `examples/links/requester` records
`wy/<site>/downstream/mock` to a CSV file this way.

## 8. Not yet

- A watch for a whole subtree (`downstream/<link>/**`): today one watch is one
  point.
- MCP tool `history` (`tools/wyrm-mcp`).
