# The test stand on a board

One Raspberry Pi 4B (4 GB) holds the whole stand: brokers, simulators, the peers of the links and a
local language model. Nothing of it runs on another machine. `stand.json` names every component;
`standctl.py` reads it on the board. What is not in the manifest is not part of the stand.

## The manifest

`stand.json` (`wyrm-stand/1`): `host.reserve_mb` (memory left to the system), `profiles` (name →
what it is) and `components`, each with

| Field | Meaning |
|---|---|
| `id` | the name in reports |
| `unit` | its systemd unit |
| `profile` | the profile that starts and stops it |
| `mem_mb` | its memory budget: a ceiling for planning, measured use and a third |
| `check` | `{tcp: "host:port"}`, `{http: url}` or `{https: url, ca: file}` (the chain is checked against the site CA) |
| `what` | one line for a person |

## Profiles

| Profile | Holds |
|---|---|
| `core` | broker `pi` (`wyrmd` from main 5b2c65eb since 2026-12-28, every link), 19 simulators, mosquitto, PostgreSQL, the feeder, Caddy with Studio as a page |
| `tree` | eleven brokers in five levels above and beside `pi` |
| `db` | MariaDB and InfluxDB 2 for the history sync links |
| `ai` | llama.cpp with Qwen2.5 1.5B and broker `ai` (a build from main) whose assistant asks it |
| `idp` | OpenLDAP with five people and two groups, dex (OpenID Connect) over it, and broker `signin` with both sign-in methods |

The budgets of the profiles that are up must fit the memory less the reserve: `standctl up`
refuses a profile that does not fit until another one is stopped. The board has 1.8 GB of
compressed swap (zram) for the peaks.

## Commands (on the board, as root)

```
standctl status [--json]     # unit state, memory now / budget, check; exit 1 when one fails
standctl budget              # budgets per profile against the limit
standctl up <profile>        # enable and start; refused over the limit (--force to pass)
standctl down <profile>      # disable and stop
standctl test [case…]        # run test cases (none named: all), record each result
standctl results             # the last result of every case, the broker it ran on, the counts
```

Install or update: copy `standctl.py` and `stand.json` to `/opt/wyrm-stand/ctl/`; `/usr/local/sbin/standctl`
is a link to the script.

## Where things are on the board

| What | Where |
|---|---|
| broker `pi` | `/opt/wyrm` (release layout), `/etc/wyrm/wyrmd.json5`, `/var/lib/wyrm`, unit `wyrmd` |
| tree brokers | `/etc/wyrm-stand/<site>.json5`, `/var/lib/wyrm-stand/<site>`, units `wyrmd@<site>` |
| broker `ai` | `/opt/wyrm-stand/main/wyrmd`, `/etc/wyrm-stand/ai.json5`, unit `wyrmd-ai`, gateway `:8460` |
| simulators | `/opt/wyrm-stand/bin`, units `wyrm-sim@<name>` |
| model | `/opt/llama`, `/var/lib/llama`, unit `llama`, `127.0.0.1:8091` |
| MariaDB | database and user `wyrm`, `127.0.0.1:3306`, password in `/root/stand-mysql.pass` |
| InfluxDB 2 | `/opt/influxdb`, org and bucket `wyrm`, `127.0.0.1:8086`, token in `/root/stand-influx.token` |
| PostgreSQL | database and user `wyrm`, password in `/root/stand-pg.pass` |
| OpenLDAP | `dc=stand,dc=wyrm`, `ldap://127.0.0.1:389`; passwords in `/root/stand-ldap*.pass`, the service account's also in `/etc/wyrm-stand/ldap.secret` |
| dex | `/opt/dex` (binary and pages of the image `ghcr.io/dexidp/dex`), `/etc/dex/config.yaml`, secrets in `/etc/dex/dex.env`, issuer `http://127.0.0.1:5556/dex` |
| broker `signin` | `/etc/wyrm-stand/signin.json5`, unit `wyrmd@signin`, gateway `:8470`; methods `stand` (LDAP) and `dex` (OIDC, client secret in `/etc/wyrm-stand/dex.secret`) |
| admin password of every gateway | `/etc/wyrm-stand/admin.env` |

Secrets stay on the board in files only root reads; none is in this directory.
`standctl` runs as root and never runs a file another user may write: a broker binary is hashed,
not started. A case passes a secret to a program on its standard input, never in its arguments.

## Test cases

`cases.json` (`wyrm-stand-cases/1`) is the catalogue. A case has an `id`, the profiles it
`needs`, `writes` (true: it changes the tree and removes what it made) and one of two kinds:

| Kind | Runs | Passes when |
|---|---|---|
| `probe` | `wyr probe` through the gateway of `site`: a built-in `scenario` or a `file` of `scenarios/` | every step is ok and none is skipped |
| `cmd` | a shell command on the board | it ends with 0 within `timeout_s` |

A case whose profile is down is `skipped`, and so is a scenario whose first `require` is absent
on the site: nothing was tested, so it is no pass. Every run adds one line to
`/var/lib/stand-results/<UTC day>.jsonl`: time, case, result, seconds, the broker's version with
the first 12 hex digits of its binary's SHA-256, and the last lines of the output. `standctl test`
ends with 1 when a case failed; `standctl results` when the last run of any case failed.

The `link-*` cases come from the table in `link_cases.py`: per link the connections and devices
that must be connected, a point that must have a value, and the writable points with the value
written and where it is read back. `python3 tool/stand/link_cases.py` writes
`scenarios/link-<id>.json` and their rows of `cases.json` again.

The `signin-oidc-*` cases run `sso_case.py`: it is the native client and the browser of the
gateway's browser flow at once (start, the provider's login form, the callback, the exchange of
the one-time code, `/api/me`). People of the directory: `alice` and `dave` (group `ot-engineers`),
`bob` (`ot-operators`), `carol` and `erin` (no group). The LDAP cases sign in `alice`, `bob`,
`carol`; the OIDC cases `dave` and `erin`, because a name belongs to the method that signed it
in first.

A new case: add its row to `cases.json` (and its scenario file), copy both to the board, run it
by name.

## How much one broker carries

`max_load.py` gives every polled link its hardest settings and measures the broker:

```
cd /opt/wyrm-stand/ctl
systemd-run --unit wyrm-max --collect -p ExecStopPost='/bin/systemctl start wyrmd' \
  -p WorkingDirectory=$PWD python3 max_load.py run /opt/wyrm/current/wyrmd [case…]
```

It stops broker `pi`, runs a broker of its own per case (site `max`, data removed afterwards)
and starts `pi` again. Cases: `mock-1k`, `mock-10k`, `mock-20k`, `mock-50k`, `mock-wide`, one per link,
`a+b` for links together, `+dql` for a DQL query beside them, `all`. The columns are explained in the script; the figures of
2026-12-28 are in `docs/backlog.md` §14.

Broker `pi` itself holds the largest point sets of seven links beside its 41 links (connections
`max0`…`max3` of `modbus`, `s7`, `snmp`, `enip`, `http`, `prometheus`, `opcua`: 6 000 points)
at a period of 5 s: about 180 % of the board's 400 %, so the other test cases have room.
`probe-dql` fails at this load (`busy`: the values of a poll come in one burst and fill the DQL
link's event queue). At the periods of `max_load.py` the broker took 357 %.

Those of `modbus` and `opcua` were added with the links' `import` action, the others are in
`wyrmd.json5`. Do not edit the section of `modbus`, `opcua`, `mikrotik` or `wmbus` in that file: a
changed section replaces the link's kept tree, and with it what was added at run time (the
`served_back/mirror` device that `link-opcua` checks).

## Adding a component

1. Install it on the board as a systemd unit that listens on loopback and has `MemoryMax`.
2. Measure its memory under its usual load.
3. Add its row to `stand.json` with a check, and copy the manifest to the board.
4. Run `standctl status`: the row must read `active` and `ok`.

## Not on the stand yet

- No peer: MongoDB (its ARM64 builds need ARMv8.2; the board is ARMv8.0), DynamoDB,
  ThingsBoard, Azure IoT Hub, AWS IoT Core, Telegram, Slack, Teams.
- The catalogue holds 48 cases: 8 scenarios of the broker's own functions, 28 links against their
  peers (`link_cases.py` writes them from one table), 3 history targets, the local model, 4 of
  sign-in with the directory and 4 with the OpenID Connect provider. Not in
  it: the tree of sites (commands and values across brokers), sending by the messengers, file
  transfers of the file stores, backups, the broker's own update.
- `/opt/wyrm-stand/main/wyr` is a build from main (`wyr probe --gateway-ca`); the released
  0.4.3 `wyr` cannot log in to a gateway on its site CA.
