# Messenger links: bots, recipients, templates

The messenger links send messages from the site to chat platforms — alarms, reports, values —
and, where the platform allows, let paired chat users ask for values or switch things. Each
platform is a link of its own on one shared core (`crates/wyrm-messenger`); this page is what
they share. Design and reasoning: ADR 0039.

| Link | Packages | Guide | Can |
|---|---|---|---|
| `telegram` | `telegram` (WASM), `telegram-process` | [telegram.md](telegram.md) | send; chat users with `/get`, `/set`, `/do`; command buttons |
| `slack` | `slack` (WASM), `slack-process` | [slack.md](slack.md) | send; mrkdwn and Block Kit |
| `email` | `email` (WASM), `email-process` | [email.md](email.md) | send over SMTP (password, XOAUTH2 or a named relay); plain or HTML, subject from `title`; To/Cc/Bcc; files |
| `webhook` | `webhook` (WASM), `webhook-process` | [webhook.md](webhook.md) | send JSON `wyrm-message/1` to a secret URL |
| `teams` | `teams` (WASM), `teams-process` | [teams.md](teams.md) | send Adaptive Cards through a Teams workflow |

## Install

A messenger link is a package, not built into `wyrmd` (it reaches the internet with a
third-party token, so a site installs it on purpose):

1. `sys/links` ▸ Install Link ▸ from Repository: `telegram`, `slack`, `email`, `webhook` or
   `teams` (WASM) or the `-process` package.
2. Give it network: `api.telegram.org:443`, `slack.com:443`, the SMTP server's `host:465`, the
   webhook's or workflow's `host:443` in the link's `net`.
3. Grant what templates (and chat users) may name (`sys/links/<id>/~act/grant`): `read` on,
   say, `wy/<site>/downstream/**`; `write` on the points chat users may `/set` or `/do`.

## A bot

`downstream/<link>` ▸ **Add … Bot** {name}, then on the bot ▸ **Set Token** (the platform's
guide says which token).

`status` goes `no_token → checking → ready`; `username` shows whose bot it is. ▸ Test Connection
checks again. The token is kept in the link's sealed store, never shown. Edit fields: `api_url`, `ca_pem`, `timeout_ms`, `format` (the default markup),
`queue_max`, on platforms that read updates `commands`, `poll_s`, `leave_unknown`,
`rate_per_min`, and on email `from`, `user` and the sign-in fields (`auth`, `token_url`,
`client_id`, `scope`, `grant`). On webhook and Teams the token is the whole webhook URL, on
email the password or the client secret. Some platforms take more secrets in the same Set Token
form (email's `refresh_token`); a Set Token that gives only one of them keeps the others. An
Edit that moves `api_url` or `ca_pem`, or changes a platform's own field, deletes the token and
those secrets: set them again.

## Recipients

The bot writes only to recipients. ▸ **Add Recipient** {name, chat, thread, silent} (and
`commands` where the platform reads updates); the platform's guide gives the forms of `chat`
and `thread`.

## Templates

▸ **Add Template** turns a message into a node with its own Send form:

```text
name     high_temp
kind     text                     (text | photo | document | location)
format   html                     (Telegram html | markdown | plain; Slack mrkdwn | plain)
text     🔥 <b>{{who}}</b>: {{temp:.1}} °C (limit {{limit}}) at {{now}}
values   temp = wy/plant/downstream/plc1/boiler/temp
         who  = wy/plant/downstream/plc1/boiler/name
buttons  Trend | https://grafana.example/d/boiler ;; Ack | /do downstream/alarm/boiler acknowledge
to       ops_group
silent   false   protect false   preview false
```

- `{{name}}` — a variable of the send (`limit` above): the Send form has a field for it; one
  the send leaves out shows as `n/a` (Preview shows it so too).
- `{{alias}}` — a live value from `values` (`{{alias:.1}}` decimals, `{{alias.q}}` quality,
  `{{alias.t}}` time); `n/a` until it has one, and for a key the template's author may not read
  (`.q` then says `bad`). Up to 32 values per template; the link watches each distinct key once,
  at most 1000 keys in all.
- `{{site}}`, `{{bot}}`, `{{now}}`.
- `title` (email, webhook, Teams): the subject or heading, one line, placeholders as in the text
  (not escaped). The ad hoc `send` takes it too.
- A value map after `|` turns the text into another: `{{state|NORMAL=🟢,UNSTABLE=🟡,*=⚪}}`,
  `{{temp.q|good=,bad=❗}}`. It looks up the text the placeholder gives without it (after
  `:.N`, `.q`, `.t`); `*` is what any other text becomes, and without `*` the text stays. Up to
  16 pairs in 256 bytes; a key or a value holds no `,`, `=`, `|` or braces. What it gives is
  escaped as any value.
- Values are **escaped for the format**: a device named `<Boiler & Co>` shows as such and never
  breaks the HTML, also inside a quoted attribute (`href="…{{id}}"`). MarkdownV2 is strict: if Telegram cannot parse a message it is sent once more
  as plain text (the log says so).
- `buttons`: a row per line, `;;` between buttons. `https://…` opens a link; `/command` runs a
  chat command for whoever presses it, within that person's own pairing.
- Slack: `blocks` takes Block Kit JSON; put placeholders inside JSON strings
  (`"text": "*{{who}}* is at {{temp:.1}}"`). `text` is the notification fallback.
- `photo` / `document`: `media` is an `https://` URL (Telegram also takes a `file_id`); `text` is
  the caption. `location`: `lat`, `lon` (numbers or placeholders).

Send it: `templates/high_temp ▸ send {limit: 80}` (write) — from a flow `invoke` node, the alarm
link or by hand; `to` overrides the template's recipients. ▸ **Preview** returns the request it
would make, without sending.

**One message kept up to date.** `send {…, update: "return"}` posts the message the first time
and edits it in place every later time it is sent with the same `update` name, at each recipient
(a progress line, a state card): text, a photo's or document's caption, Block Kit. An edit that
changes nothing is done, not failed; a message deleted in the chat is posted again and edited
from then on. A location is always a new message. `update` is a name of a-z, 0-9 and `_`; a
bot keeps the 64 used last (an older one is forgotten: its next send posts a new message), and
`<bot> ▸ forget_update {update}` (write) forgets one at once. The ids are kept in the link's
store, so a restart goes on editing the same messages. It needs only `write`, so a flow can do it (no `send_raw`). Every recipient shows
`recipients/<r>/last_message_id`, the platform's id of the last message it got (Telegram
`message_id`, Slack `ts`). `to`, `update` and `vars` are the Send form's own fields: a template
cannot use them as variables.

A template keeps the rights of whoever added or last edited it: `values` must be readable by
them.

### Files

On platforms that carry files (email today) a template's `attach` lines send values as files,
`file name = alias` (an alias of its `values`: bytes as they are, text as UTF-8, other values as
JSON; read with the template's rights, so a value it may not read refuses the send), and every
Send form takes `file` (a file picked in Studio, or bytes from a flow) and `file_name`. A
`photo` or `document` may then have no `media`: the file is the photo or document. Bounds: 4
files of ≤ 2 MiB, ≤ 5 MiB per message; file names of letters, digits, `.`, `_`, `-`; a bot's
queue holds ≤ 16 MiB of files (a send beyond it is refused until the queue drains). Files are
held in memory only: a restart loses those still queued.

### Ad hoc and raw

- `<bot> ▸ send {to, text, format, kind, media, lat, lon, silent}` and
  `recipients/<r> ▸ send {text}` (write): a one-off message; only `{{site}}`, `{{bot}}`,
  `{{now}}` are filled in.
- `<bot> ▸ send_raw {method, params}` (config): any other method of the platform's API the
  link offers, by exact name (its guide lists them); every param that names a chat or an
  account must name a recipient's chat or a paired user's, and a request whose chat cannot be
  checked is refused.

## Who may talk to a bot

Nobody, until an operator invites them, on platforms that read updates (Telegram today): see
[telegram.md](telegram.md#chat-users). Unknown chats and accounts are ignored and counted in
`<bot>/rejected`.

## Status and limits

`<bot>/{status, error, sent, failed, dropped, queued, rejected, last_sent}`, totals in `stats/`.
`sent`, `failed` and `dropped` count the queue (templates, `send`); `send_raw` goes out at once,
outside it: its answer is the action's result, and the audit names it.
`429 Too Many Requests` holds the bot as long as the platform asks; network errors back off up to
a minute and keep the message (5 attempts); refused messages are dropped and counted `failed`.
Pacing per chat is the platform's (Telegram: one message per chat per second). Up to 8 bots, 64 recipients, 64 templates
and 100 users per bot.
