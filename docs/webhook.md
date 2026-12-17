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
repeat the secret URL): look in the receiver's log for the reason.

## Signed requests

Beside the secret URL a bot can sign every request with HMAC-SHA-256 over a timestamp and the
exact body, so a receiver knows who sent it and can refuse a replayed one. Edit fields
`signature` and `signature_header`; the secret goes in ▸ Set Token's `signing_secret` (sealed,
never shown; a Set Token with only the secret keeps the URL, and the other way round). A signing
bot without a secret stops (`failed`) at its first message instead of sending it unsigned.

- `signature: hmac` — one header, `X-Wyrm-Signature` unless `signature_header` names another:

  ```text
  X-Wyrm-Signature: t=1800000000,v1=9521bffe9d4f8aa59b6e210a0ebe82864f661522be46e090b0ea38e422be22e4
  ```

  `t` is the Unix time in seconds, `v1` the lowercase hex of HMAC-SHA-256 with the secret's
  bytes as the key over `<t>.<body>` (the form Stripe uses). The example is the body
  `{"schema":"wyrm-message/1","text":"hi"}` signed with `whsec-test`.
- `signature: standard` — [Standard Webhooks](https://www.standardwebhooks.com/): headers
  `webhook-id` (`msg_<hex>`, new for each attempt), `webhook-timestamp` (Unix seconds) and
  `webhook-signature: v1,<base64 HMAC-SHA-256 over "<id>.<timestamp>.<body>">`; the secret is
  `whsec_<base64 of the key>` and the key is its decoded bytes. Their libraries (Svix, `standardwebhooks`
  for Python, JavaScript, Go, …) verify it as is.

### Checking a signature on the receiver

Take the body **as received** (bytes, before any JSON parsing), recompute, compare in constant
time, and refuse a timestamp more than five minutes from your clock:

```python
import hmac, hashlib, time

def verify(body: bytes, header: str, secret: bytes, tolerance=300) -> bool:
    parts = dict(p.split("=", 1) for p in header.split(","))
    t = int(parts["t"])
    if abs(time.time() - t) > tolerance:
        return False
    want = hmac.new(secret, f"{t}.".encode() + body, hashlib.sha256).hexdigest()
    return hmac.compare_digest(want, parts["v1"])
```

n8n (Webhook node › *Raw body* + a Code node), Node-RED (`http in` with the raw body + a
function node) and an own service do the same; Home Assistant webhooks have no signature check,
so there the secret URL stays the only credential. The signature proves the sender, TLS keeps the
body private; neither replaces the other.
