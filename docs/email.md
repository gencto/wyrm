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
- ▸ Set Token: the password (or an app password: Microsoft 365 and Google Workspace ask for one
  or for an SMTP relay; OAuth2 is not supported yet). Sealed, never shown.
- `net`: the server's `host:465` or `host:587`.

The login is AUTH PLAIN, or AUTH LOGIN when that is all the server offers; a server that needs
no login (an open relay) is not supported yet. ▸ Test Connection signs in and quits, sending
nothing; `username` shows `<login> at <server>`.

## Recipients

`chat`: one address (`ops@example.com`). No threads. A template's `to` names several recipients;
each gets a message of its own.

## Templates

- `title` is the subject (placeholders as in the text, one line); without one the subject is the
  text's first line (HTML tags taken out), cut to 78 characters.
- Formats `plain` (default) and `html` (values escaped for HTML, the template's own markup kept).
- `photo`: the caption and the image (`<img>` in HTML, the URL in plain text); `document`: the
  caption and a link; `location`: an OpenStreetMap link. Link `buttons` become links after the
  text. No `blocks`, no raw requests.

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
Set Token; 421 and other 4xx answers back off up to a minute and keep the message (5 attempts);
any other 5xx (an unknown recipient, a sender the server does not allow) drops that message and
counts it `failed`, with the server's answer in `error`.
