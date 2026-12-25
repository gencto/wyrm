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
| `core` | broker `pi` (the released `wyrmd`, every link), 19 simulators, mosquitto, PostgreSQL, the feeder, Caddy with Studio as a page |
| `tree` | eleven brokers in five levels above and beside `pi` |
| `db` | MariaDB and InfluxDB 2 for the history sync links |
| `ai` | llama.cpp with Qwen2.5 1.5B and broker `ai` (a build from main) whose assistant asks it |

The budgets of the profiles that are up must fit the memory less the reserve: `standctl up`
refuses a profile that does not fit until another one is stopped. The board has 1.8 GB of
compressed swap (zram) for the peaks.

## Commands (on the board, as root)

```
standctl status [--json]     # unit state, memory now / budget, check; exit 1 when one fails
standctl budget              # budgets per profile against the limit
standctl up <profile>        # enable and start; refused over the limit (--force to pass)
standctl down <profile>      # disable and stop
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
| admin password of every gateway | `/etc/wyrm-stand/admin.env` |

Secrets stay on the board in files only root reads; none is in this directory.

## Adding a component

1. Install it on the board as a systemd unit that listens on loopback and has `MemoryMax`.
2. Measure its memory under its usual load.
3. Add its row to `stand.json` with a check, and copy the manifest to the board.
4. Run `standctl status`: the row must read `active` and `ok`.

## Not on the stand yet

- No peer: MongoDB (its ARM64 builds need ARMv8.2; the board is ARMv8.0), DynamoDB,
  ThingsBoard, Azure IoT Hub, AWS IoT Core, Telegram, Slack, Teams, an OIDC provider, an LDAP directory.
- No catalogue of test cases with recorded results: the scenarios of `links/probe/scenarios` and
  the plans of the first set-up are run by hand.
