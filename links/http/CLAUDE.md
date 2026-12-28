# links/http

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

HTTP/REST JSON poller on the driver framework: connection = base URL + auth (basic/bearer/API key, secrets) + TLS (ring) + rate limit, device = one request, point = JSONPath-subset selector (filters, `[*]` + aggregate), JSON write templates, `try_request`/`test_selector` (level config), echoed secrets masked in what is shown; sim `wyrm-http-sim`; guide `docs/http.md`
