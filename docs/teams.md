# Microsoft Teams link

`links/teams`, packages `teams` (WASM) and `teams-process`; bots, recipients and templates as in
[messenger.md](messenger.md). ADR 0069.

A bot posts Adaptive Cards to a Teams channel or chat through a **workflow** (Power Automate),
which replaced the retired Office 365 incoming webhooks. Send only.

## The workflow

1. In Teams, on the channel: ••• ▸ Workflows ▸ *Post to a channel when a webhook request is
   received* (or the chat's equivalent); pick the team and channel; copy the URL it shows
   (`https://….logic.azure.com/workflows/…/invoke?…&sig=…` or
   `https://….environment.api.powerplatform.com/…&sig=…`).
2. `downstream/<link>` ▸ Add Teams bot {name, `api_url`: the URL's origin,
   `https://prod-12.westeurope.logic.azure.com`}.
3. On the bot ▸ Set Token: the whole URL. Its `sig` is the only credential: sealed, never shown.
   It must be on the bot's `api_url`.
4. `net`: the URL's `host:443`.

The workflow decides where messages go, so one bot is one channel or chat; a recipient's `chat`
is just a name for it (`plant-channel`), and there are no threads. No call proves the URL without
posting: the bot is `ready` once it has one, and Test Connection sends nothing.

## Templates

Each message is one Adaptive Card 1.4, full width:

- `title`: a large bold heading.
- `text`: a wrapped `TextBlock`. Teams renders its markdown subset (`**bold**`, `_italic_`, lists,
  `[link](https://…)`); the format is `plain` and values are not escaped.
- `photo`: an `Image` and the caption; `document`: the caption and an *Open document* button;
  `location`: the coordinates and an *Open map* button.
- `blocks`: Adaptive Card body elements (a JSON array) after the text, placeholders inside JSON
  strings (escaped as JSON string content): a `FactSet` of values, a `ColumnSet`, …
- Link `buttons` become `Action.OpenUrl` buttons.

```text
name     state
title    Boiler {{n}}
text     Temperature **{{temp:.1}} °C**
blocks   [{"type": "FactSet", "facts": [
           {"title": "Quality", "value": "{{temp.q}}"},
           {"title": "Updated", "value": "{{temp.t}}"}]}]
values   temp = wy/plant/downstream/plc1/boiler/temp
buttons  Trend | https://grafana.example/d/boiler
to       plant
```

`send_raw {method: "post", params}` (config) posts a message of one's own, as the workflow takes
it (`{"type": "message", "attachments": [...]}`).

## Answers

Workflows answer `202 Accepted`. 401, 403, 404 and 410 make the bot `failed` until a new Set
Token (the workflow is off, deleted or its URL changed); 429 holds it 30 s; 408 and 5xx back off
and keep the message; 400 (a card Teams cannot take) drops that message, with Power Automate's
`error.message` in `error`; other text of an answer is not shown, only its status.

## Commands from Teams

Not yet: Teams users cannot give `/get`, `/set`, `/do` (Telegram users can). The way planned —
Graph polling as a delegated service account, since a Bot Framework bot needs an inbound endpoint
on the internet and app-only Graph may not post chat messages — and what the core must change
first are in ADR 0069, amendment of 2026-12-17.
