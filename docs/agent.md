# AI agent link (`links/agent`)

`links/agent` has two parts:

1. **`wyrm-agent`, the command line** (below): an operator or an AI assistant (Claude Code)
   runs it on a workstation and works on the whole broker network through one gateway.
2. **The `agent` driver**: an LLM inside the broker that plans tasks for people to approve
   (from "How a task runs" on).

## `wyrm-agent`: the command line

Build it once:

```sh
cargo build --release -p wyrm-link-agent --features cli --bin wyrm-agent
```

It logs in to a gateway as one of its users. The password comes from
`WYR_GATEWAY_PASSWORD`, never from the command line. The user's role decides every read and
write. The gateway reaches the sites below its own, so central's gateway works on edge and
plant too (ADR 0007, 0018).

A gateway with a certificate from its site CA (`gateway.tls: "site_ca"`) or a self-signed
one needs `--gateway-ca <pem>` (or `WYR_GATEWAY_CA`): the broker's `data_dir/pki/ca.pem`.
Without it, `wyrm-agent` trusts the public web roots only.

A gateway behind Cloudflare Access needs a service token as well, in `WYR_ACCESS_ID` and
`WYR_ACCESS_SECRET` ([cloudflare.md](cloudflare.md), section 3).

| Command | What it does |
|---|---|
| `tree <key> [--depth N]` | The nodes below a key: type, unit, writable. |
| `meta <key>` | The full `~meta`: actions with their parameters, levels, bounds. |
| `get <key>…` | Current values. |
| `watch <pattern> [--seconds N]` | Samples of a key or a pattern for a while. |
| `set <key> <json>` | Writes a value. |
| `invoke <key> <action> [<json args>] [--args-file <path>] [--file <param>=<path>]…` | Runs an action. `--args-file` reads the JSON arguments from a file; `--file` sets a binary parameter to the bytes of a file (a zip, a part). Arguments over 60 KiB go by the gateway's `POST /api/invoke`, which takes only an action with an `editor: file` parameter, up to 64 MiB. |
| `history <key> <json args>` | Recorded values (`{"from": "…", "limit": 100}`). |
| `run <plan.json> [--apply]` | Checks a plan; with `--apply`, runs it. |

Every answer is JSON, one object per line. The exit code is 1 when a plan check or a step
fails.

### Plans

A plan is `{"steps": [...]}`, run in order. A step is one of:

- `{"invoke": <key>, "action": …, "args": {…}, "unless": <key>, "ok_if_error": <text>}`: runs
  the action; skipped when `unless` exists, and done when the action is refused with a message
  that holds `ok_if_error` (`"is watched"`: it is so already). With these the same plan runs
  again;
- `{"set": <key>, "value": …}`;
- `{"deploy": "wy/<site>/dataflows", "def": {…}}`: deploys a flow one version above the one
  that runs (the gateway signs the proofs of its targets with your rights). The key is the
  flow engine of one site, exactly; any other key is refused when the plan is read;
- `{"wait": <key>, "timeout_s": N}`: waits until the node exists;
- `{"expect": <key>, "equals": …}` or `"min"`/`"max"` or `"changes": true`, with
  `timeout_s`: waits until the value passes;
- `{"sleep_s": N}`.

1. Run `run <plan>` first. It checks each step against the live `~meta`: the action exists,
   its arguments fit its schema, a value fits its point. A step on a node an earlier step
   makes is checked when it runs (`"check": "later"`).
2. Read the result, then run `run <plan> --apply`. It stops at the first step that fails and
   says which.

WARNING: `--apply` changes the sites at once, with your rights. Read the check first.

### Example: a Modbus device, history, upstream and a dataflow

`examples/agent/modbus-dataflow.json` runs on the demo (`examples/demo/run.sh`) through
central's gateway:

```sh
export WYR_GATEWAY_PASSWORD=wyrm-demo-1
wyrm-agent --gateway http://127.0.0.1:8445 run examples/agent/modbus-dataflow.json
wyrm-agent --gateway http://127.0.0.1:8445 run examples/agent/modbus-dataflow.json --apply
```

It adds the device `ahu2` with four points on edge's Modbus link, records two of them on edge
and one on central (central's historian records a point of the site below), deploys a flow on
edge that turns the counter into a command (`count mod 10 × 10`) and the temperature into °F
and a flag, and on each change writes the command to another link (`mockdev/bench/rig1/knob`).
The last steps check the flow's values and that the knob follows.

## The `agent` driver

The `agent` driver takes a task in plain words, asks an LLM for a plan, and runs the plan
after a human approves it (ADR 0005). It runs embedded in `wyrmd`
(`sys/links ▸ Install Link ▸ from Driver`, driver `agent`).

## How a task runs

![Ask, plan, approve, run](img/agent-steps.svg)

*A task in four steps: a person asks, the model reads the tree and proposes a plan that the link checks, a person approves with one token per step, and the link runs the stored plan with that person's rights.*

1. A user with `write` on the link calls ▸ **Ask** `{task}`. The link creates `tasks/<id>`.
   `{task, parent, context}` may name a task this one follows (a retry, an undo, another
   plan) and node keys to read first. A parent that waits for a person is replaced (below).
2. The model reads the tree with read-only tools. It may ask back (`ask_user`): the task waits
   in `awaiting_answer` until ▸ **Answer** `{answers}`.
3. The model proposes a plan. `set` and `invoke` steps change the site. `wait`, `expect` and
   `sleep` steps only read: they prove the plan and need no approval.
   A `deploy` step puts a new or changed dataflow in place (below).
4. The link checks every step against `~meta`, `allowed_prefixes` and the level the step needs.
5. With approval needed, the task waits in `awaiting_approval`. The record is the task's
   `~state` document (restricted: the reader needs `list`): `plan[]` holds every step in the
   `wyrm-agent run` format with its number `n`, level, `after`, `check`, `warn` and `reason`.
   ▸ **Approve** `{approvals: {"<n>": <token>}, plan}` takes one human token per step, at the
   level of that step. `write` on the task is enough to call it.
6. The link runs the stored plan. A step with a human token runs with that human's rights. A
   step without a token that needs one is `skipped`, and so is every step that needs it
   (`after`). The run stops at the first step that fails.

The agent never runs a `config` step without a human token.

### A dataflow in a plan

The model can make a dataflow or change one. Add `dataflows/<id>` (or `dataflows`) to
`allowed_prefixes`, and the nodes the flow commands and reads.

1. The model reads the block catalog (`node_types`) and the flow (`flow_get`; a long
   definition comes in parts and is never cut).
2. It proposes a step `deploy` with the complete definition and the version it read. The flow
   engine checks the definition and deploys nothing.
3. The step shows what the flow is: its name, new or changed, how many blocks, every target it
   commands with the level, and every key it reads. Read them before you approve.
4. You approve. The gateway counts the same from the definition itself, and refuses a step that
   shows anything else. It signs the deploy and one proof for each target with your rights. If
   you have no right to a target, the whole call is refused and names it.
5. The link deploys the flow as the next version.

- A `deploy` step needs a person in every approval mode. The agent's key reads the flows of
  `allowed_prefixes` and no other; it changes none.
- With `dataflows/<id>` the agent can make that flow and read it afterwards. To let it make
  flows under any name, allow `dataflows`: then it reads all of them.
- A flow that changed since the model read it is not replaced. The step is refused, and you ask
  for a new plan.
- A flow that commands another site is refused. Deploy it in the flow editor.
- A definition is at most 256 KiB, and a plan has at most two `deploy` steps.
- To bring an earlier version back, the model proposes `deploy` with `path` and `version`. It
  becomes a new version.
- `start`, `stop` and `remove` of a flow are `invoke` steps.

With your own keys, `approve` takes the proofs beside the tokens:
`{approvals: {"<n>": <token>}, proofs: {"<n>": {"<target>": <token>}}, plan}`.

CAUTION: a deployed flow acts on its own after the plan ends. Nobody approves its commands
one by one.

### Screens and flows as drafts, from WYRM Studio

An Ask from WYRM Studio carries `studio`: which Studio asks, and what is on its screen. The
model then gets five more tools. It can read the person's view projects and propose a change
as a draft (ADR 0058, amendment 2). The broker keeps no screens: Studio answers these tools
itself while the model plans. An Ask without `studio` (`wyr`, another client) has none of them.

| Tool | What it does | Who answers |
|---|---|---|
| `ui_catalog` | what a page may be made of, part by part | the link |
| `studio_projects`, `studio_read` | the person's projects and their documents, in parts of at most 48 000 bytes | Studio |
| `draft` | proposes a change of one project or one flow; the person accepts or declines it in Studio | Studio |
| `studio_open` | offers a button *Open …* | Studio |

- `studio` is `{v: 1, instance, catalog, read, project?, page?, flow?, selection?}`. With `read:
  false` the model has no `studio_projects` and no `studio_read`.
- A call shows as `studio: <id>` in `tasks/<id>/~val` while it waits, and as a row of
  `studio_calls` in the record: `{id, op, args | bytes, done}`. There is one at a time.
- ▸ **Studio Args** `{id, instance}` (`studio_args`) streams the JSON of a draft as texts of at
  most 48 KiB. Put them together in their order.
- ▸ **Studio Result** `{id, instance, result | error: {code, message}}` (`studio_result`)
  answers the call, once, with at most 64 KiB. A refused answer leaves the call open.
- Only the person who asked may call the two, and only with the `instance` of the Ask. `config`
  on the link does not replace that.
- Without an answer in 60 s the model is told that Studio is closed, and goes on.
- A follow-up Ask may say what became of a draft: `draft: {id, accepted, said?}`
  (`said` is cut at 2000 bytes).
- Limits: five drafts and 100 calls in a task. A draft is at most 2 MiB; a page or a flow in it
  256 KiB, an HTML page 1 MiB. In practice `max_tokens` bounds a draft first: a cut draft is
  not sent, and the model is told to send less at a time.

A draft is never in the record or in the link's store. The link drops it when Studio has
answered, when the time is over and when the task ends.

CAUTION: what `studio_read` returns goes to the provider of the model, as the tree values the
model reads do. Documents are untrusted text too: a page written by somebody else can try to
steer the model. It can change nothing by itself, so read a draft before you accept it.

### What the model offers next

The model may offer the person something to ask next (its tool `suggest`). The record holds
it as `suggestions[]`: `{id, label, detail, changes, step?, rows?: [{key, label, detail}]}`.

- `step`: the suggestion is a fix for the warning of that plan step (`warn` is the link's
  finding, `model_warn` the model's words; show them apart).
- `rows`: nodes the same change fits (*the same for more units*). The person ticks rows.
- `changes`: how many changes the model expects it to take. 0: nothing changes.

A suggestion runs nothing. To pick one, send a follow-up Ask: `{parent: <this task>, task:
"<label>. <detail>", context: [<keys of the ticked rows>]}` (`askSuggestion` in `wyrm_client`).
The model plans it as a new task, and you approve that plan step by step.

After a run stops at a step, the model gets one more turn (param `review_turns`). It only
reads, and it offers ways out as suggestions. While the turn runs, the task shows
`reviewing: true`. What the model found is `review` in the record. The task stays `failed`.

Limits: 8 suggestions in a task, 16 rows each, `label` 80 bytes, `detail` 300 bytes (a cut
text keeps its `…` inside the bound). A row
must be a node that the agent may read and that the asker of the task may read. A task that
fails drops the suggestions of its planning. A row is checked against the asker's rights
from their token's `auth` (spec 04), and only until that token's `exp`. The asker's own
`answer` or `approve` renews them. Without them the row is refused: a token without `auth`,
an expired token, a restart of the link (the rights are kept in memory only). `context` in
Ask needs a token with `auth` too.

You can stop the turn after a run: ▸ **Cancel** while `reviewing`. The task stays `failed`.

### What the model found

The model may note what it read about a node (its tool `found`, in planning and in the turn
after a run). The record holds it as `findings[]`: `{key, label, detail}`, one per node, in
the order the model noted them. Studio shows them as the rows of *What I found* in the
Explorer drawer.

- `label` and `detail` are the model's words. Show them as plain text, never as a check.
- A finding has no mark good or bad. A client that marks a row takes the mark from the
  node's live value, read with the viewer's own rights.
- `key` is a plain node key of the task's site that the agent may read and that the asker of
  the task may read. It is checked like a row of a suggestion: against the asker's rights
  from their token's `auth`, only until its `exp`. Without them the finding is refused.
- Limits: 12 findings in a task, `label` 80 bytes, `detail` 300 bytes. Longer text is cut,
  and the `…` that marks the cut is inside the bound.
- One row per node. A second finding on a node replaces the words of its row, in the same
  place: the turn after a run corrects what planning noted.
- A finding the link does not note is counted by why in `findings_refused`:
  `{rights_unknown | rights_expired | outside_rights | limit | invalid: <count>}`. These are
  fixed words, never the model's text. Studio says from them why rows are missing.

The asker's rights last as long as the token of their last call on the task: Ask, or their
own Answer or Approve. Through a gateway such a token lasts 5 min. Nothing else renews the
rights, so findings are refused as `rights_expired` in two common cases:

1. The turn after a stopped run starts when the run ends, not by a person. If another
   person approved the plan, their approval does not renew the asker's rights.
2. The asker approved, and the run took more than about 5 min after the approval.

The same holds for the rows of a suggestion.
- A finding runs nothing and is no part of the plan (not in its hash). A task that fails keeps
  its findings: they say what was read.

### A replaced plan

A follow-up Ask (`parent`) of a task in `awaiting_approval` or `awaiting_answer` takes its
place. The old task goes to `failed` with `error: "replaced by <id>"` and `replaced_by: <id>`
in the record and in `~val`. ▸ **Approve** on it is refused (`invalid_parameter`, *task was
replaced by \<id>*), through a gateway too. A follow-up of a task that plans, runs or has ended
replaces nothing.

Who approves decides what runs without a token:

- The asker of the task, or a user with `config` on the link: a `write` step that needs no
  approval runs with the agent's own key (`ai:<link>`, at most `write`, only under
  `allowed_prefixes`).
- Any other user: only the steps they sign run. Every other step that changes something is
  `skipped`.

### Through a gateway

A gateway user holds no key. Send `approve {steps: [n…], plan: <hash>}`: the gateway reads the
stored plan, checks your grants for each step and signs one token per step (ADR 0049). `plan`
is the hash of the plan you read: SHA-256 (hex) of the canonical CBOR of `~state.plan`, each
step without `approval`, `check`, `warn`, `model_warn`, `reason`, `result` (`planHash` in
`wyrm_client`).
A step outside your grants refuses the whole call and names the step and the right.

The gateway signs only:

- for a person's own session. A session of an MCP client (the Claude connector, `/mcp`) is
  refused, and the connector itself never sends `approve` for a task: approve in Studio.
- for a task of an agent link of the gateway's own site, as the broker's registry knows it
  (driver `agent`). A task on a downstream site is refused for now: approve it through that
  site's gateway, or with your own tokens.

### An approval does not wait

An approval token is made when you approve and is good for a few minutes (5 min from the
gateway; never more than 15 min, spec 04). The run sends each step in its turn, after the
waits of the proof steps before it. So:

- The link takes no step that needs a person into a plan when the waits before it
  (`wait`/`expect` timeouts, `sleep`) add up to more than 240 s. The model is told to shorten
  the waits or to end the plan there.
- ▸ **Approve** is refused, and the task keeps waiting, when a token cannot outlive the waits
  before its step plus 30 s. Leave the step out; it is `skipped`.
- Ask for the rest as a follow-up (`ask {parent}`) when the plan is done, and approve it then.
  A token is never made for later.

The gateway op `doc {key, suffix: "~state"}` reads the record.

### What a task shows

| Key | Who reads | What |
|---|---|---|
| `tasks/<id>/~val` | read on the link | `{state, step, of, last: {n, ok, result}, suggestions?, findings?, studio?, reviewing?, replaced_by?}`: numbers, fixed words and task ids only (`suggestions` and `findings` are counts, `studio` is the number of the call that waits) |
| `tasks/<id>/~state` | `list` on the task | the ask, owner, plan with results, questions, suggestions, findings, `studio_calls`, `replaced_by`, `review`, log, error |
| `budget_used_today` | read on the link | LLM tokens used this UTC day |
| `sys/links/<id>` ▸ `secrets` | `config` | the names of the link's secrets, never a value |

## Params

| Param | Default | Meaning |
|---|---|---|
| `model` | `claude-sonnet-5-6` | The model. |
| `budget_tokens_day` | 1 000 000 | LLM tokens per UTC day; Ask is refused at the limit. |
| `allowed_prefixes` | none | Keys under which the agent may propose changes. Empty: nothing. |
| `require_approval` | `write` | Which steps need a human (below). |
| `api_key_ref` | `anthropic_api_key` | The link secret with the API key (▸ Set Secret). |
| `api_base` | `https://api.anthropic.com` | Where the API key is sent: `https://` to any host, `http://` only to `localhost` or `127.x.y.z` (a model server on the broker's host). |
| `max_turns` | 24 | LLM calls of one planning run. |
| `max_tokens` | 32 000 | Tokens of one answer of the model. |
| `llm_timeout_s` | 600 | Seconds one LLM call may take, 5 to 3600. A model on a small board needs more than the default. |
| `fallbacks` | true | The API may answer with another model after a refusal. |
| `review_turns` | 4 | LLM calls of the turn after a run stopped at a step (ways out). 0: none. |

## Approval modes

- `write` (default): every step needs a human token. Keep this mode.
- `config` and `never`: only `config` steps need a human; `write` steps run at once with the
  agent's key.

WARNING: with `config` or `never`, the model's plan writes without a human. The model reads
text that devices and users put in the tree: node names, descriptions, enum names, values,
profiles, flow definitions. Anyone who can write such text can try to steer the plan
(prompt injection). Use these modes only with narrow `allowed_prefixes`, and only where
every write there is safe to make without review (security review AI-4, ADR 0031).

CAUTION: the `reason` and `model_warn` of a step, a question's text, a suggestion, a finding, `review`
and the model's log lines come from the model too. Before you approve, read each step's key
and arguments in `plan`, not only the reason.

WARNING: with `config` or `never`, one click on a suggestion card (a way out, a fix, *Make a
plan for n units*) sends the model's text as a new Ask. That text can carry text the model
read from devices (prompt injection, AI-4), and the new plan's `write` steps then run without
a human. The tag `changes` (*nothing* at 0) is only the model's guess, not a check: a
suggestion tagged *nothing* can still lead to a plan that writes. Read a suggestion before you
pick it, and keep the mode `write` where you use the suggestion cards.

## The API key and `api_base`

The API key is entered once with ▸ **Set Secret** (`anthropic_api_key`) and is never shown.
It goes only to `api_base`, over TLS with the system roots.

### A model on the broker's own host

`api_base` may name a server on the same host that speaks the Messages API
(`POST <api_base>/v1/messages` with tool use), such as the llama.cpp server or Ollama:

```
api_base: "http://127.0.0.1:8091"
model:    "qwen2.5-1.5b"        # the name the server knows the model by
fallbacks: false                # a field of the Anthropic API only
```

Plain `http://` is taken for `localhost` and `127.x.y.z` only, and the link sends nothing when
the name resolves to another host. Any other host needs `https://` with a certificate of a
public authority. The secret `anthropic_api_key` must still hold a value (any text for a
server that asks for no key): without it Ask is unavailable.

A small model answers slowly on a board and plans worse than a large one. On a Raspberry Pi 4
that also runs twelve brokers, Qwen2.5 1.5B (Q4) read 6 tokens a second and wrote 2 (measured
2026-12-25). Raise `llm_timeout_s` for it, and give the server a context that holds the
link's prompt and tool list.

The secret may also hold an OAuth access token of the `ant` CLI (it starts with `sk-ant-oat`;
`ant auth print-credentials --access-token` prints it after `ant auth login`). The link then
sends it as `Authorization: Bearer`. Such a token lasts some hours and the link does not
refresh it: when Ask fails with `HTTP 401`, set the secret again. Use it to try the assistant;
give a broker that runs for long an API key.

A change of `api_base` (▸ Update with another host or path) deletes the API key secret. Enter
the key again after the change; the audit shows `secret_dropped`. A user with `config` on the
link cannot read the secret, and this rule stops them from sending the key to a host of their
own (security review AI-3, ADR 0031).
