# Webhook link

`links/webhook`, packages `webhook` (WASM) and `webhook-process`; bots, recipients and templates
as in [messenger.md](messenger.md). ADR 0069.

A bot posts JSON to one webhook: n8n, Node-RED, Home Assistant, Zapier, Power Automate, an own
service — anything that takes an HTTPS `POST`.

## URL and network

- `api_url`: the webhook's origin, `https://hooks.example.com` (plain `http` only to loopback).
- ▸ Set Token: the webhook's **whole URL**, `https://hooks.example.com/webhook/7f3c…`. Its path or
  query is often the only secret, so it is sealed and never shown; it must be on the bot's
  `api_url` (same scheme, host and port, below its path). Edit the `api_url` first to move a bot;
  that deletes the URL.
- `net`: `hooks.example.com:443`.

No call proves a webhook without sending: the bot is `ready` once it has a URL, and Test
Connection sends nothing. The first message proves it.

## Recipients

`chat`: a name the receiver routes by, sent as `to` (`plant-1/ops`, `alerts`); `thread`: a name
sent as `thread`. Every recipient of a bot goes to the same URL.

## What the webhook gets

One `POST` per message, `Content-Type: application/json`:

```json
{
  "schema": "wyrm-message/1",
  "to": "plant-1/ops",
  "title": "Boiler 2 is hot",
  "text": "Boiler 2: 91.4 °C",
  "format": "plain",
  "kind": "text",
  "buttons": [{"label": "Trend", "url": "https://grafana.example/d/boiler"}],
  "silent": false,
  "data": {"who": "Boiler 2", "temp": "91.4"},
  "origin": "template hot → ops"
}
```

`thread` when the recipient has one; `media` for a photo or a document; `lat`, `lon` for a
location; `data` is the template's `blocks`: any JSON object or array with placeholders inside
its strings (values escaped as JSON string content), for receivers that want fields rather than
text. Formats `plain` (default) and `html` (values escaped for HTML).

`send_raw {method: "post", params}` (config) posts `params` as they are.

## Answers

Any 2xx is delivered. 401, 403, 404 and 410 make the bot `failed` until a new Set Token (the URL
is refused or gone); 429 holds it 30 s; 408 and 5xx back off and keep the message; any other 4xx
drops that message (`failed`). `error` gives the status only, not the answer's text (it may
repeat the secret URL): look in the receiver's log for the reason. The receiver authenticates by the secret
URL over TLS; signed requests (Standard Webhooks HMAC) are not sent yet.
