# links/prometheus

Detail for this directory; the root `CLAUDE.md` holds the rules of the whole repository.

## What it is

Prometheus / OpenMetrics scrape link on the driver framework: connection = one HTTP(S) endpoint (one scrape per `scrape_s` shared by all its devices; points evaluated every 1 s on the last scrape), device = label filter, point = selector + `aggregate` / `rate_per_s` / `histogram_quantile`; in-crate parser (0.0.4 + OpenMetrics 1.0), `wyrm-net` (hyper, rustls ring), gzip, `list_series`; simulator `wyrm-prometheus-sim`; guide `docs/prometheus.md`
