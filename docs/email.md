# Email link

`links/email`, packages `email` (WASM) and `email-process`; bots, recipients and templates as
in [messenger.md](messenger.md). ADR 0069.

## Server and network

A bot is one account on an SMTP server:

- `api_url`: `smtps://smtp.example.com` (TLS from the start, port 465) or
  `smtp://smtp.example.com` (port 587, then STARTTLS). Off loopback STARTTLS is required: a
  server that does not offer it makes the bot `failed` instead of getting the password in clear.
  Plain `smtp://127.0.0.1:25` works only to loopback (a local relay). `ca_pem` pins the CA.
- `from` (required): the sender's address. `user`: the login, when it is not `from`.
- `auth`: how the bot signs in — `password` (default), `xoauth2` or `none` (below).
- ▸ Set Token: the password (or an app password), or with `xoauth2` the client secret. Sealed,
  never shown.
- `net`: the server's `host:465` or `host:587` (and with `xoauth2` the token endpoint's
  `host:443`).

▸ Test Connection signs in and quits, sending nothing; `username` shows `<login> at <server>`.

### Password

AUTH PLAIN, or AUTH LOGIN when that is all the server offers; a server that offers neither makes
the bot `failed`.

### XOAUTH2 (Microsoft 365, Gmail)

`auth: xoauth2` signs in with `AUTH XOAUTH2` and an OAuth 2.0 access token the link fetches from
`token_url` with `client_id` and the client secret (Set Token), keeps in memory and fetches
again two minutes before it expires (at most a day). A refused client or grant (400/401/403 of
the token endpoint) or a server without `AUTH XOAUTH2` makes the bot `failed`; a refused token
that was kept is forgotten and the message waits for a new one. The identity provider is
trusted through the system roots (`ca_pem` is the SMTP server's alone).

- **Microsoft 365, app access** (`grant: client_credentials`): an Entra app registration with
  the application permission *Office 365 Exchange Online › SMTP.SendAsApp*, admin consent, the
  app's service principal registered in Exchange (`New-ServicePrincipal`) with mailbox
  permission on the `from` mailbox, SMTP AUTH allowed for that mailbox.
  `api_url smtp://smtp.office365.com`, `token_url
  https://login.microsoftonline.com/<tenant>/oauth2/v2.0/token`, `scope
  https://outlook.office365.com/.default`, `user` = the mailbox.
- **Gmail / Google Workspace** (`grant: refresh_token`): an OAuth client (with its secret) and a
  refresh token for the scope `https://mail.google.com/`, got once with a consent in a browser
  (any OAuth tool; WYRM has no browser flow). Set Token takes the client secret in `token` and
  the refresh token in `refresh_token` (one form, or two calls: each keeps the other).
  `api_url smtps://smtp.gmail.com`, `token_url https://oauth2.googleapis.com/token`, `scope`
  empty or `https://mail.google.com/`. A refresh token the server rotates is sealed in place of
  the old one. An app in Google's *testing* status gets refresh tokens that end after 7 days.

### Relay without a login

`auth: none` sends without AUTH, only to a relay the link's params name — `relays:
["mail.plant.local:25"]` (`host:port`, a list or one comma-separated text; bootstrap params,
admin only) — checked at Add and Edit and again before each connection. The rules of the
connection stay: STARTTLS off loopback (a relay that offers none makes the bot `failed`), plain
SMTP to loopback only. The bot is `ready` without Set Token.

## Recipients

`chat`: one address or several, comma separated (≤ 10): `ops@example.com, lead@example.com,
cc:boss@example.com, bcc:audit@example.com`. Plain addresses go in `To`, `cc:` in `Cc`, `bcc:`
in no header at all; with no plain address the `To` header is `undisclosed-recipients:;`. One
message per recipient, one `RCPT TO` per address: one refused address refuses the whole message
(its error names the address). No threads. A template's `to` names several recipients; each gets
a message of its own.

## Templates

- `title` is the subject (placeholders as in the text, one line); without one the subject is the
  text's first line (HTML tags taken out), cut to 78 characters.
- Formats `plain` (default) and `html` (values escaped for HTML, the template's own markup kept).
- `photo`: the caption and the image (`<img>` in HTML, the URL in plain text); `document`: the
  caption and a link; `location`: an OpenStreetMap link. Link `buttons` become links after the
  text. No `blocks`, no raw requests.
- Files ([messenger.md](messenger.md#files)): `attach` lines (`report.csv = report`, a value of
  `values`) and a send's `file`/`file_name` become MIME parts (`multipart/mixed`, base64,
  `Content-Disposition: attachment`, the type from the name's extension). A `photo` or
  `document` given a `file` needs no `media`.

```text
name     boiler_hot
format   html
title    Boiler {{n}}: {{temp:.1}} °C
text     <p><b>{{who}}</b> is at {{temp:.1}} °C (limit {{limit}}).</p>
values   temp = wy/plant/downstream/plc1/boiler/temp
         who  = wy/plant/downstream/plc1/boiler/name
buttons  Trend | https://grafana.example/d/boiler
to       ops, shift_lead
```

Each message is `text/plain` or `text/html` in UTF-8, with `Auto-Submitted: auto-generated`
(RFC 3834: auto-replies and out-of-office answers stay away) and a `Message-ID` on the sender's
domain.

## Errors

One connection per message. A refused login (530, 534, 535, 538) makes the bot `failed` until
Set Token, and `error` says the server's codes without its words; 421 and other 4xx answers back off up to a minute and keep the message (5 attempts);
any other 5xx (an unknown recipient, a sender the server does not allow) drops that message and
counts it `failed`, with the server's answer in `error`.
