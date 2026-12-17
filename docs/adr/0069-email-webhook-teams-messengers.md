# ADR 0069 — Email, webhooks and Microsoft Teams on the messenger core

**Status:** proposed · 2026-12-16 (owner approved the links roadmap of 2026-12-16 in order:
"email/webhook/Teams on the existing messenger core").

## Context
ADR 0039 put Telegram and Slack on one core (`crates/wyrm-messenger`): bots, recipients,
templates with live values escaped for the markup, a paced queue with back-off, rights kept with
every definition. It said another messenger is "one more crate with one `Platform`". Sites keep
asking for three more ways out of the broker:

- **Email**: the one channel every plant has, often the only one a customer's IT allows; an
  SMTP server (their own relay, Microsoft 365, Google Workspace, a mail provider).
- **Generic webhooks**: n8n, Node-RED, Home Assistant, Zapier, Power Automate, an own service
  — anything that takes an HTTPS `POST`. Today a flow can only reach them through `links/http`,
  which polls and has no templates, recipients or queue.
- **Microsoft Teams**: the chat of most industrial customers. Office 365 connectors (incoming
  webhooks) are retired; Teams posts what a *workflow* ("Post to a channel when a webhook request
  is received", Power Automate) gets, as an Adaptive Card. A real bot (Bot Framework, Graph) needs
  an Entra app registration and an inbound endpoint: later work.

Three things the core could not do:
1. The secret of a webhook is its **URL** (Teams `sig=`, a Home Assistant webhook id, an n8n
   path), not a token beside a public URL. Telegram's token is in the path but the rest of the
   path is the core's.
2. **SMTP is no HTTPS API**: the core sent every request through its HTTP client.
3. Email needs a **subject** and a **sender**; Teams cards look better with a heading.

## Decision
- **Three links, three crates, one `Platform` each** (ADR 0039's rule: no branch on a platform's
  name in the core): `links/email` (`Messenger<Email>`, packages `email` and `email-process`),
  `links/webhook` (`webhook`, `webhook-process`), `links/teams` (`teams`, `teams-process`). Not
  embedded (they reach the internet with a site's secret). All send only.
- **`Platform` gains what they need, as fields** (the existing two set them off):
  - `url_token`: Set Token takes the webhook's whole URL. Its scheme, host and port must be the
    bot's `api_url` (so `net` and `ca_pem` keep covering where it goes) and its path below the
    `api_url`'s; no fragment; ≤ 2048 bytes. Sealed like any token, never shown or logged, and an
    Edit that moves the API deletes it. Requests go to its path and query.
  - `identify` may be empty: no call proves a webhook without sending, so the bot is `ready` once
    it has a token, and Test Connection sends nothing. The first message proves the URL; 401, 403,
    404 and 410 stop the bot (`failed`) until a new Set Token.
  - `titles`: templates and sends take `title` (one line, placeholders, control characters
    dropped, ≤ 256 bytes): the email subject, the card's heading, `title` of the webhook JSON.
  - `sender`: bots have `from` (required, one address) and `user` (the login, when it is not
    `from`).
  - `deliver`: a platform's own transport instead of the core's HTTPS client, with the bot's
    endpoint, CA, timeout, secret, `user` and `from` (`api::Session`). Email's is SMTP.
  - `parse_api`, `api_about`: an `api_url` that is no HTTPS URL (`smtps://`, `smtp://`).
  - `blocks_about`, `blocks_escape`, `blocks_shape`: what a template's `blocks` are on the
    platform (Slack Block Kit; Teams card body elements; a webhook's `data`, any JSON object or
    array), how values are escaped in them (JSON string content; mrkdwn first on Slack).
  - Tokens of a platform with its own transport may hold a space (passwords); a token in a path
    still may not hold `/`, `?`, `#`.
  - The tree shows no Send Raw form where a platform offers no raw method (email).
- **Email**: `smtps://host` (TLS from the first byte, 465) or `smtp://host` (587): STARTTLS is
  required off loopback — a server that does not offer it stops the bot rather than receive the
  password in clear; plain SMTP only to loopback (a local relay). AUTH PLAIN, else LOGIN; a
  server that offers neither is refused (an open relay without a login is later work). One
  connection per message (EHLO, STARTTLS, EHLO, AUTH, MAIL, RCPT, DATA, QUIT); Test Connection
  signs in and quits. A recipient is one address (printable ASCII, nothing that could end a
  header or a command). The message: `text/plain` or `text/html`, UTF-8 in base64, the subject
  RFC 2047-encoded when not ASCII, `Auto-Submitted: auto-generated` (RFC 3834), a random
  `Message-ID` on the sender's domain. Subject: the `title`, else the text's first line (tags
  taken out) cut to 78. Replies: 530/534/535/538 stop the bot, 421 and 4xx back off and keep the
  message, any other 5xx drops it (`failed`).
- **Webhook**: one `POST` of JSON `wyrm-message/1` per message: `schema`, `to` (the recipient's
  chat, a label the receiver routes by), `thread`, `title`, `text`, `format`, `kind`, `media`,
  `lat`/`lon`, `buttons` (links), `silent`, `data` (the template's `blocks`), `origin`. Formats
  `plain` and `html` (values escaped for HTML). `send_raw {method: "post", params}` (config)
  posts the JSON as given.
- **Teams**: one `POST` of a `message` with one Adaptive Card 1.4: the title as a large bold
  `TextBlock`, the text as a wrapped `TextBlock` (Teams renders its markdown subset; values are
  not escaped, format `plain` only), a photo as an `Image`, `blocks` as more body elements, link
  buttons, a document and a place as `Action.OpenUrl`. The URL must carry `sig=`. The workflow
  decides the channel, so a recipient's chat is a label and there are no threads; one bot per
  workflow. `send_raw {method: "post"}` posts a card of one's own.
- Webhook and Teams replies: 2xx delivered; 429 holds the bot 30 s; 408 and 5xx back off; any
  other 4xx drops that message.

## Consequences
- A flow, the alarm link or the scheduler sends an email, a Teams card or a webhook call the way
  it sends a Telegram message: `templates/<t> ▸ send` at `write`, with the template's author's
  rights on its values.
- Email adds no dependency beyond `base64`; all three build for wasm32 and run as WASM
  components, processes or embedded.
- The core's `Platform` has 10 more fields; Telegram and Slack set them off. A messenger that
  needs none of them is unchanged.
- Not covered: email to several addresses in one message (one recipient each; a template's `to`
  names several), attachments, an SMTP relay without AUTH, OAuth2 (XOAUTH2) for Microsoft 365 and
  Gmail (an app password or a relay works), signed webhooks (Standard Webhooks HMAC), Teams bots
  that read messages, edits in place on these three.
- Tested against a fake SMTP server and a fake webhook on loopback only; no real Microsoft 365,
  Gmail or Teams tenant yet.

## Alternatives
- **Email through an HTTP mail API** (SendGrid, Mailgun, Graph `sendMail`) on the webhook link.
  Refused as the email link: every site has SMTP, few have an account of one provider. A
  provider's HTTPS API is still reachable through the webhook link with `send_raw`.
- **The webhook as a mode of `links/http`.** Refused: `http` is a poller on the driver framework
  (connections, devices, points); notifications need recipients, templates, rights kept with
  them and a queue, which is the messenger core.
- **Teams through Microsoft Graph or the Bot Framework.** Needs an Entra app, admin consent and,
  for a bot, an inbound endpoint; a workflow needs neither. Kept for when Teams users should
  give commands as Telegram users do.
- **A token beside a public webhook URL** (`api_url` = the whole URL). Refused: the URL is the
  secret on most receivers; in `api_url` it would be shown to everyone who reads the tree.

## Amendment 2026-12-17: email sign-in, several addresses, files

Three of the "not covered" items are built (owner's follow-up list of 2026-12-16).

- **The core gains `Platform::extra` (`api::Extra`)**, one struct so that a platform that needs
  none of it writes `extra: Extra::NONE`: `attachments`, `bot_fields` (more fields of the bot's
  forms, kept in `BotDef::more`, given to the transport as `Session::fields`), `secrets` (more
  secrets Set Token takes beside `token`, sealed as `secret/<bot>/<name>`; a Set Token with only
  some of them keeps the rest), `link_params` (bootstrap params the platform reads, passed
  through), `check_bot` (checks across the bot's fields, `net` and the params, at Add and Edit),
  `needs_token` (a bot that needs no token is ready without one) and `headers` (see the next
  amendment). `Session` also carries `memo` (memory the transport keeps between calls, emptied
  by Set Token, Edit and enable) and `renew` (secrets the transport got anew, sealed in place of
  the old ones). An Edit that changes a platform's own field deletes the bot's secrets, as one
  that moves `api_url` does: they may now go to another host.
- **Email sign-in** (`auth` field): `password` as before; `xoauth2` — `AUTH XOAUTH2` with an
  access token from `token_url` (client credentials for Microsoft 365 app access, a refresh token
  for Gmail), the client secret in `token`, the refresh token in the secret `refresh_token`,
  the access token in `memo` until two minutes before it expires, the token endpoint in `net`;
  `none` — no AUTH, only to a relay the link param `relays` names (`host:port`; checked at Add,
  Edit and before each connection). The rules of the connection do not change: STARTTLS off
  loopback, plain only to loopback.
- **Several addresses per recipient**: `chat` is a comma-separated list (≤ 10) of addresses,
  `cc:` and `bcc:` marking the copies; Bcc goes in no header. One refused `RCPT` refuses the
  message (all or none: a half-delivered alarm is worse than a clear error).
- **Files**: templates' `attach` lines (`file name = alias` of a bound value, read with the
  author's rights) and a send's `file` (binary, the Studio file picker) + `file_name` become
  `Outgoing::attachments`; email sends them as `multipart/mixed` base64 parts. Bounds: 4 files,
  2 MiB each, 5 MiB per message, 16 MiB of files in a bot's queue, plain file names. Telegram,
  Slack, webhook and Teams refuse `attach` (their uploads are multipart requests the core's JSON
  client does not make; later work if asked).
- Tested against a fake SMTP server (XOAUTH2, no AUTH) and a fake token endpoint on loopback; no
  real Microsoft 365 or Gmail tenant yet.

## Amendment 2026-12-17: signed webhooks

The webhook link signs its requests when asked (`signature` field, secret `signing_secret` in
Set Token, both through `api::Extra`; the core's HTTPS client adds what `Extra::headers` returns
for the exact body bytes it sends): `hmac` — one header (`X-Wyrm-Signature` or
`signature_header`) `t=<unix>,v1=<hex HMAC-SHA-256(secret, "<t>.<body>")>`, the Stripe form most
receivers can check in a few lines; `standard` — Standard Webhooks (`webhook-id`,
`webhook-timestamp`, `webhook-signature: v1,<base64>`, `whsec_` secret), for receivers with
its libraries. A signing bot without a secret fails its first message (`Fail::Auth`: `failed`,
the message kept) rather than send it unsigned. Headers the client writes itself, `Authorization`,
`Cookie` and `webhook-*` cannot be the signature header. The message id of `standard` is new
for each attempt (it hashes the timestamp): a receiver that de-duplicates by it sees a retry as
a new message. Fixed vectors: an own HMAC vector and the Standard Webhooks specification's
example. Teams workflows check no signature: not offered there.

## Amendment 2026-12-17: Teams commands — planned, not built

**Status of this part: planned.** Teams users giving `/get`, `/set`, `/do` as Telegram users do
was looked at (time-boxed, 2026-12-17) and is not built: it needs a change of the core that is
larger than a new connection mode, and Microsoft's terms push it to a delegated account. The
design, so the next step starts from it:

- **Not the Bot Framework.** A Teams bot gets messages as HTTPS `POST`s from the Bot Connector
  to a public messaging endpoint (JWT-signed by Microsoft). A broker on a plant network has no
  inbound path from the internet and must not grow one (principle 6, ADR 0039: the messenger
  links only call out). It would need a relay in the cloud (Azure Relay, a function that queues
  activities for the link to poll): a separate product decision.
- **Not app-only Graph.** With application permissions Graph lets an app *read* chat and channel
  messages (`Chat.Read.All`, `ChannelMessage.Read.All`) only after Microsoft approves a request
  for those protected APIs, and *posting* a `chatMessage` with application permissions is allowed
  only for migration. An app-only bot could read commands but not answer them in the chat.
- **The plan: Graph polling as a delegated service account.** A new connection mode of
  `links/teams` (`mode: graph`, beside the workflow URL): an Entra app with delegated
  `Chat.ReadWrite`, `ChannelMessage.Read.All`, `ChannelMessage.Send`, `offline_access`, a
  dedicated user (licensed, MFA-exempt by a conditional-access rule or a certificate) whose
  refresh token goes in Set Token's secrets, the access token kept in `Session::memo` as email's
  XOAUTH2 does (`links/email/src/oauth.rs` moves to the core for both). Recipients are chats
  (`19:…@thread.v2`) and channels (`<team id>/<channel id>`); the link polls
  `GET /v1.0/chats/{id}/messages?$top=50&$orderby=lastModifiedDateTime desc` and, for channels,
  `…/channels/{id}/messages/delta`, ≥ 10 s apart (Graph throttling), messages' HTML bodies taken
  to text, replies `POST …/messages` as that user. Pairing as on Telegram: `/start <code>` in a
  1:1 chat with the service account binds the Entra user id; group chats and channels take
  commands only from paired users, as Telegram groups do.
- **What the core must change first** (and Telegram with it, as one step): chat and account ids
  as text, not `i64` (`Update::{chat_id, from_id}`, `User::chat_id` — stored users read both
  forms), the update cursor as opaque text (Graph's `@odata.deltaLink` or a timestamp, not
  `max(update_id) + 1`), `poll` per recipient chat rather than one call per bot, and `GET`
  requests on the core's HTTPS client (today every call is a JSON `POST`). A fake Graph server
  in the testkit then tests pairing, commands and replies as the Telegram tests do.
- Until then commands stay with Telegram; Teams stays send only.
