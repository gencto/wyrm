# Operations: run, restart, back up and restore a broker

This page is for whoever keeps a `wyrmd` running: how to run it under a
supervisor, what a restart recovers on its own and how long that takes, and
what to copy for a backup. Design: ADR 0003 (the broker owns only itself),
ADR 0036 (fault tolerance; this page is its option 1, "supervised restart").

## 1. What a restart recovers

A broker that stops, for any reason, and starts again comes back whole from
its `data_dir` and from its links:

| What | Where it comes from after a start | Lost by a kill (SIGKILL, power) |
|---|---|---|
| Links, ACL, PKI, tokens, peers, profiles, flow definitions, users, history settings | the control-plane WAL (`state/`, `flows/`, `gateway/`, `audit/`), every append `fsync`ed; a snapshot only speeds the start up | nothing; a record cut off at the end (a crash while it was written) is dropped, `wyrmd verify` shows it as a torn last record |
| The node tree and `~val` | the links: each one re-declares its subtree and its last values when it sees the broker's liveliness token `wy/<site>/sys/broker` again | nothing; values are back as soon as each link polls again |
| Values of `storage`, scheduler events, alarm records, DQL queries, the platform links' upstreams, runtime edits of drivers | their redb files and sealed stores in `data_dir` (every write is synced) | nothing |
| History rows | `history/days/*.redb` | the rows still in the write buffer: up to `buffer_flush_time` of each watch group (5 s by default) |
| Gateway sessions | nothing: users log in again (the explorer's client reconnects and reopens its streams) | all |
| A `set` or an action in flight | nothing: the caller gets an error and repeats it | that one request |
| The audit journal | `audit/` | nothing already written; a link's records that the broker had received and not yet written (at most 1024, about one `fsync` of time); records a link put while the broker was away are not sent again (ADR 0029, decision 7) |

**The audit journal: what is durable when.** One thread writes the journal.
It takes the records that wait (at most 256) and writes them as one batch:
one write, one `fsync`, then the anchor (`state_anchor_dir`). The records,
their order, their CRC and their HMAC chain are the ones a write per record
makes; only the number of `fsync`s differs.

- A record the broker makes itself (an admin action, a login, a change of
  role, an update: everything but the next item) is on disk before the
  operation goes on. The caller waits for the `fsync` that covers its record;
  a failed write is logged as `audit write failed`.
- A record a link reports for its own `set`/`invoke` was never acknowledged:
  the link puts it after the command and does not wait (ADR 0029, decision
  7). The broker queues it in the order it arrived and writes it with the
  next batch. A failed write is logged.
- The queue holds 1024 records. When it is full, who adds a record waits;
  nothing is dropped to make room. (The limit of 50 records per second for a
  link over the network, ADR 0031 ADM-3, is apart and is itself audited as
  `audit_dropped`.)
- A stop (SIGTERM) writes the whole queue before the store closes. A kill
  loses only link records that were still in the queue.
- With `state_anchor_dir`, a batch of two or more records first writes the
  anchor as `<lsn> <mac> +<n>`: "`n` records follow this head". After the
  batch the anchor is the plain head again. A start after a kill inside a
  batch finds that announcement and accepts any whole prefix of the batch;
  no caller had an answer for those records. Without the announcement the
  rule is as before: at most one record after the anchor.
- **While the broker's own update is in its trial** (`update.json` says
  `trial`, §2: from the moment the update is staged until
  `update_confirmed`), the journal writes record by record: one write, one
  `fsync`, the anchor at the plain head, exactly as every earlier version
  did. A kill in a trial is followed by the previous version (the guard goes
  back), and that version must open what this one left; a version from
  before group commit does not read an announcement. So in a trial the
  files never hold one. This is a rule, not a case for one version: what a
  version in its trial leaves on disk is what the version before it opens.
  The journal takes about one `fsync` per record for those minutes (the
  rate of before); after the confirmation it writes batches again. The
  same holds from the moment `rollback_update` is asked for a confirmed
  update (`update.json` names who asked): the guard starts the previous
  version next, however this process ends. The action answers only after
  the switch holds: a batch that was being written is on disk and the
  anchor is the plain head. And after a rollback, or a rollback that could
  not be done whole (`rolled_back`, `failed`), until the version it left
  current came up once (`settled`): until then the guard may switch again,
  to the older version too (#153, 2026-11-30). The switch answers an error
  when the anchor cannot be written at the plain head; `update.json` is
  then not written. Every change of `update.json` while the broker runs is
  made under one lock, and the journal follows each change in its order.
- A downgrade by hand, outside a trial, to a version from before group
  commit: stop the broker first (a stop leaves the plain head). Only after
  a kill inside a batch can such a version refuse the anchor (`records
  behind the WAL`): start the newer version once, or run `wyrmd verify`
  and then `wyrmd init-anchors`.
- A write to a control-plane WAL that fails (all stores: registry, flows,
  users, audit) leaves no bytes behind: the file is cut back to the length
  it had, and the store goes on. If the cut fails too, or if it was the
  `fsync` that failed (what the disk holds is then not known), the store
  takes no more writes until the broker starts again: every later change
  is refused with `the store takes no more writes until it is opened
  again`, an audit record is logged as `audit write failed`. A start reads
  the file, drops a torn record and goes on. Nothing is appended after
  bytes the store does not know (before: the next record followed them,
  and the next start read a broken log).
- If the journal's writer thread ever ends by a panic, the queue is closed:
  every caller that waits, and every later one, gets an error (logged as
  `audit write failed`); nobody waits for ever. The broker's operations go
  on unaudited until a restart, and the log says so (`the audit writer
  ended by a panic`).

So the broker needs no cluster to survive its own crash: it needs to be
started again, quickly, with the same `data_dir`. That is the supervisor's
job.

## 2. Run under a supervisor

### Platforms

`wyrmd` is built for Linux x86-64, ARM64, 32-bit ARMv7 (Cortex-A7 and
up), ARMv6 with VFP (Raspberry Pi Zero/1), all static (glibc linked in; musl on ARMv6, ADR
0055), and for macOS on Apple silicon and Intel
(`packaging/wyrmd/README.md`). Windows is not a target. On 32-bit ARM,
WASM links and the `wasm` flow node run on wasmtime's interpreter, about
10 times slower than on the other targets; process links and everything
else are native. Prefer the ARM64 build on a board that can run a 64-bit
OS.

### systemd

```ini
# /etc/systemd/system/wyrmd.service
[Unit]
Description=WYRM broker
After=network-online.target
Wants=network-online.target

[Service]
User=wyrm
Group=wyrm
ExecStart=/usr/local/bin/wyrmd -c /etc/wyrm/wyrmd.json5
WorkingDirectory=/var/lib/wyrm
# First start only: creates the gateway's first admin; remove the file after.
EnvironmentFile=-/etc/wyrm/first-admin.env
# A crash, a kill or an exit code: start again after one second.
Restart=always
RestartSec=1
# SIGTERM ends the broker cleanly (history flushed, links told to stop);
# the process links are in the same control group and die with it.
KillSignal=SIGTERM
KillMode=control-group
TimeoutStopSec=20
LimitNOFILE=16384
# data_dir holds the keys of the site: nobody else reads it.
UMask=0077
ProtectSystem=strict
ProtectHome=yes
ReadWritePaths=/var/lib/wyrm
PrivateTmp=yes
NoNewPrivileges=yes

[Install]
WantedBy=multi-user.target
```

Notes:
- `data_dir` must belong to the user the broker runs as. The broker makes
  it 0700 when `wyrmd keys import` writes `state.key` and the other key
  files into it, and a standby does the same when it copies `secrets.bin`
  and the replicated files; `data_dir/pki`, `links/<id>`, `links/<id>/data`,
  `operators`, the backups' and restore points' directories are made 0700
  too. Each of them must be a real directory owned by that user: one that
  is a symlink (below `data_dir`), or that another user owns, is refused
  with its path, and the broker does not write keys into it. `data_dir`
  itself may be a symlink the operator set up (`/var/lib/wyrm` →
  `/srv/wyrm`).
- `wyrmd` stops cleanly on SIGINT and SIGTERM. A clean stop flushes the
  historian's buffers and gives each process link its SIGTERM (10 s, then
  a kill). A process link whose broker vanished without a signal sees its
  parent go and exits by itself within a second, so a `KillMode` of
  `control-group` is a belt on top of braces.
- `Restart=always` with `RestartSec=1`: the broker refuses to start on a
  bad configuration or a port in use, and systemd will then retry for ever
  at that pace; `StartLimitIntervalSec`/`StartLimitBurst` in `[Unit]` stop
  that if you prefer a loud failure. `wyrmd -c … check` validates a
  configuration before a restart.
- `WYRM_GATEWAY_ADMIN_PASSWORD` is read once and cleared from the process
  environment; the file it came from is still on disk, so delete it after
  the first start (`EnvironmentFile=-` tolerates a missing file).
- A listener port still held by something else ends the broker with that
  error (Zenoh tries a listener once); with `Restart=always` the next
  attempt comes a second later, which covers a port the kernel releases
  late after a kill. A port held by another program stays an error in the
  journal. The QUIC ports of `peers.listen` and `peers.enroll` are the
  exception: after 30 s of waiting the broker serves without that listener
  (a warning in the journal), checks the port after 1 s, 2 s … 60 s, and
  rebuilds its router once it is free (`the QUIC listener is open again`).
  With a `standby` section a busy `peers.listen` still ends the broker: the
  other host hears it only there.
- `wyrmd` as a container: one container per broker, `data_dir` on a volume,
  `restart: unless-stopped` (compose) or a restart policy of the orchestrator,
  `stop_grace_period` of 20 s so SIGTERM has time to flush. The process
  links run inside the same container. The image is `genctouk/wyrmd:<version>`
  on Docker Hub (linux/amd64, linux/arm64, linux/arm/v7, linux/arm/v6; from
  the first `docker-v<version>` release), or `wyrm/wyrmd:local` built from the
  repository; a link in its own container is `genctouk/wyrm-link-<name>`
  (`deploy/docker/README.md`). To update, change the tag and run
  `docker compose pull && docker compose up -d` (updates mode `external`,
  "A broker that updates itself" below). CAUTION: first make a backup and put
  the link packages in place ("An update by hand, and in a container" below);
  0.4.3 cannot read what a later version wrote. The image carries no links (ADR
  0083): the first start of a new version fetches the packages of the links
  that are there, or takes them from `data_dir/package-files`; until then
  those links do not run, and `sys/not_running` and the log name each package.
  A package file whose install stopped half way is not tried again until another
  file is there or the broker starts again; the same text says so.

### The self-check (exit code 70)

A process that lives is not a broker that serves: a panic inside Zenoh on the
live router poisons its routing tables, and nothing restarts a process that
stays up. So `wyrmd` reads one own value (`wy/<site>/sys/version`) through its
router every 10 s. A round has 5 s; three rounds in a row without an answer
end the process with **exit code 70**, and the supervisor starts it again. The
journal has a warning for each round and one error at the end.

- A supervisor that restarts on failure is required (`Restart=always` above,
  `respawn` of procd, `restart: unless-stopped`). Nothing is flushed: the
  start recovers as after a kill (§1).
- A slow host is not a dead one. A read that does not come back is waited for,
  not asked again, so one read has 35 s. In six runs of the peer e2e tests at
  low priority (Apple M4 Max) 100 of 100 reads took 1 ms or less; a loaded
  4-core board is not measured yet.
- Nothing counts while the router is rebuilt (each router has a check of its
  own, from zero), while the broker is replaced by an update or a restore, on
  a standby, which has no router, and before the first answer.
- In the trial of an update (below) the guard reads no exit code but 76: an
  exit 70 is one more start that did not end the trial, and after three of
  them it goes back to the old version. Outside a trial it does nothing.

### Certificate keys and TLS key exchange

The site CA (`data_dir/pki`) of a new site, and every certificate it issues
or renews, has an ECDSA P-384 key (CNSA 2.0). A CA made before keeps its
P-256 key and signs the new P-384 certificates; every leaf moves to P-384 at
its yearly renewal. The TLS configurations the broker, the gateway and the
links build themselves offer P-384 first for the key exchange, then X25519
and P-256.

### Gateway TLS from the site CA (ADR 0051 §3)

A gateway that listens beyond loopback needs TLS. Without a certificate of
your own, let the broker issue one from its site CA:

```json5
gateway: { listen: "0.0.0.0:8445", tls: "site_ca" },
```

- At each start, before the gateway opens, the broker asks its site CA
  (`data_dir/pki`, made on the first start) for a server certificate with
  CN `gateway:<site>` and writes it to `data_dir/gateway/tls.pem` and
  `tls.key` (0600).
- The certificate names `<hostname>.local`, `wyrm-<site>.local` (the name
  the DNS-SD announce gives; one DNS label: at most 63 characters, no `-`
  at the end) and the addresses clients use: every non-loopback address of
  the host when `listen` is unspecified (IPv4 and IPv6 except link-local for
  `[::]`, IPv4 only for `0.0.0.0`), else only the listen address. On Linux
  (OpenWrt too) the broker reads `/proc/net/if_inet6` and leaves out IPv6
  addresses that are temporary (privacy addresses, RFC 8981), deprecated,
  tentative or failed their duplicate check. On macOS and BSD the address
  list gives no such flags (they need an `ioctl` that the broker does not
  make), so every global IPv6 address is named, and a
  host with privacy addresses gets a new certificate each time one
  rotates; to avoid that, set `listen` to one address. The host
  name is cut at its first dot; a host whose name cannot be read uses
  `wyrm-<site>`. While the host has no usable address (before DHCP), the
  certificate names only the `.local` names; it is issued again when an
  address comes.
- A restart keeps the certificate as it is while it names exactly the same
  names and has more than 30 days left; otherwise the broker issues a new
  one from the same CA. A certificate that names more (an address the host
  no longer has) is issued again too. Clients pin the CA, not the
  certificate, so a new one needs nothing on their side.
- While the gateway serves, the broker reads the host's addresses every
  30 s. When the names differ from the names of the certificate it serves
  (an address from DHCP after the start, a new or lost address), or that
  certificate has less than 30 days left, it issues a certificate for the
  names and serves it from the next connection on, without a restart. A key
  that is not the certificate's (a power cut between the two writes) also
  makes a new pair. Open connections keep the old one. The log says
  `gateway: certificate issued for <n> names`. `GET /api/info` `names` and
  the device-key origins follow the new certificate at the same time.
- Clients trust `data_dir/pki/ca.pem`. `ca_fp` in `GET /api/info`, the
  `fp` key of the DNS-SD announce and `wyrmd ca fingerprint` are the code
  of that CA.
- Files of your own (`tls_cert`/`tls_key`) are read at the start and again
  at each router rebuild (an ACL change): a renewed pair is served from
  then on. At the start, a pair that cannot be read or does not match
  stops the broker: `wyrmd` does not start, and the error names the
  gateway. Fix the files and start again. At a rebuild, such a pair leaves
  the certificate in force, with a warning in the log.
- A key restore from another site's backup (other keys, ADR 0048) sets
  aside `data_dir/gateway/tls.{pem,key}` with everything else the replaced
  CA issued, and the site CA issues the gateway's certificate again at the
  next start. A certificate that the site CA did not sign is never kept.
- `tls` excludes `tls_cert`/`tls_key`. A certificate from a public CA (for
  the remote MCP connector, [claude.md](claude.md)) still goes in
  `tls_cert`/`tls_key`.

### First admin from a setup code (ADR 0051 §3)

A broker made from an image carries no password. Its first admin comes
from a one-time setup code; the image holds only the code's hash.

1. Make a code on any machine: `wyrmd setup-code`. It prints the code on
   the first line (`ABCD-EFGH-…`, 26 base32 characters) and its hash (64
   hex digits) on the second. It needs no `wyrmd.json5`.
2. Write the hash line into a file and name it in the configuration:

   ```json5
   gateway: { listen: "0.0.0.0:8445", tls: "site_ca", setup_file: "/etc/wyrm/setup" },
   ```

3. Give the code to the person who sets the broker up, apart from the
   image. Keep it secret: whoever has it makes the first admin. Keep the
   hash like a secret of the image too (the file, the image, the build
   service): whoever holds it can prove a CA to a client that has the code.
4. Start the broker. While no user exists, it moves the hash into
   `data_dir/gateway/setup.hash` (0600) and deletes `setup_file`. The log
   says `gateway: setup code taken in`.
5. The person runs `wyr setup` on a computer in the same network (Studio's
   screen for the code is planned, not built). `wyr` is not published as a
   binary yet; `cargo install --locked --git https://github.com/gencto/wyrm wyr`
   builds it (Rust needed), or `cargo install --locked --path tools/wyr` in a
   clone:

   ```sh
   wyr setup --gateway https://wyrm-<site>.local:8445 --ca-out site-ca.pem
   ```

   `wyrm-<site>.local` is the name the broker announces and its
   certificate carries (the site in lower case, each character other than
   a letter or a digit a `-`, cut to 63 characters with no `-` at the end);
   where it does not resolve, use the device's
   IP address. `wyr setup` asks for the code (echo off on Linux and macOS;
   elsewhere the input shows; Ctrl-C there ends `wyr setup` with exit code
   130 and the echo back on), checks the
   gateway's proof with it as the steps below say, then asks for the
   admin's password twice (`--user` names the admin, `admin` by default).
   The right code makes that admin, and the setup is over: the code cannot
   be used again. `wyr setup` logs in as the new admin to check it, and
   prints the code of the device's CA (32 hex digits in groups of four):
   keep it, Studio and `wyrmd ca fingerprint` show the same one.
   `--ca-out` writes that CA as PEM, the `--gateway-ca` of `wyrm-mcp` and
   `wyrm-agent`. When stdin is no terminal, the code is its first line and
   the password its second. Neither is ever taken from the command line.

The first contact is how the client learns which CA to trust (owner's
answer 3 of ADR 0051), so the code proves the server to the client before
the client proves the code to the server. A client (`wyr setup`, through
`wyrm_gateway_client::setup`) does this, in this order:

1. Read `GET /api/info` over TLS, accepting the certificate for now. With a
   setup pending and TLS on, the answer holds `ca` (the DER of the CA) and
   `setup_proof`: HMAC-SHA-256 keyed with the setup hash over
   `"wyrm-setup-proof-v1\n"` and the bytes of `ca`.
2. Compute the hash from the typed code and verify `setup_proof` against
   the `ca` it was shown (`wyrm_core::setup::verify_setup_proof`). Check
   that the certificate of the connection chains to that `ca`. If the proof
   is missing or does not verify, stop: send nothing, and say that the
   device is not the one the code belongs to.
3. Only then send `POST /api/setup {code, user, password}` on a connection
   that trusts that `ca` alone and whose certificate names the host of the
   URL or `wyrm-<site>.local`. `wyr setup` takes no other name: with a
   gateway certificate of your own, use an address the certificate carries.
4. Pin that `ca` for every later connection.

Without the hash, nobody can make a proof for a CA of their own, so a
device that answers in place of the broker gets neither the code nor the
new admin's password. Over plain HTTP (loopback) there is no `ca` and no
proof. With TLS files of your own, the gateway must know the CA that
issued its certificate: set `gateway.tls_ca`, or put the chain into
`tls_cert`. One certificate with no `tls_ca` gives no proof, so the
broker does not start while a setup can still happen with it: a
`setup_file` is there and no user exists, or `data_dir/gateway/setup.hash`
is pending. Set `tls_ca`, put the chain into `tls_cert`, or remove
`setup_file` and `setup.hash`. Once the setup is over, a `setup_file` left
in `wyrmd.json5` (a board image keeps it) is only a warning in the log.

- The code may be typed in lower case, with spaces or `-` between the
  groups, or with none. Its last character must be the one `wyrmd
  setup-code` printed: another one that differs only in the 2 unused bits
  of base32 is refused as a wrong code, so a code has one text.
- Wrong codes count against the failed-login limits, as wrong passwords
  do: 5 failures per 60 s for one user name from one address, and 20
  failures per 60 s from one address over all user names (an IPv6 address
  counts by its /64). Logins and setup attempts share both budgets; past
  them the gateway answers `429`. They are audited as
  failed logins with the reason `setup_code_wrong`; the first admin as a
  user added by `setup`. Neither the code nor its hash is logged.
- Once a user exists, a setup is void. A `setup_file` is then ignored and
  deleted, and a `setup.hash` (a restored backup, a crash between the new
  admin and the removal) is deleted at the next start. `/api/setup`
  answers `409 no_setup`.
- A `setup_file` that is not 64 hex digits (white space around them aside)
  stays where it is, with a warning in the log that names it. A
  `setup_file` that cannot be deleted is a warning too; it is void once a
  user exists.
- A damaged `data_dir/gateway/setup.hash` with no user is logged at start
  with its path and reason, and `/api/info` shows no `setup`. To recover,
  stop the broker, make a new code with `wyrmd setup-code`, write its hash
  into `setup_file`, and start again: the new hash replaces the damaged
  file.
- `WYRM_GATEWAY_ADMIN_PASSWORD` still works. When it creates an admin, a
  setup file of the same start is void.
- A warm standby (ADR 0036) does not receive `data_dir/gateway/setup.hash`:
  a pending setup belongs to its host. Make each host of a pair from an
  image with its own `setup_file`. Users replicate, so once the first admin
  exists on the active, the setup of the other host is void. A following
  standby does not read its `setup_file`; the file is dropped when that
  host's broker opens as an active (at its promotion), as above.

### Company sign-in: OpenID Connect and LDAP (ADR 0060)

People can sign in to the gateway with a company account. The methods live in
the gateway's users store (so a standby has them) and are edited in Studio
(Access › Sign-in) or through `/api/sign-in/methods`; an automated install
seeds them from `wyrmd.json5`:

```json5
gateway: {
  listen: "0.0.0.0:8445", tls: "site_ca",
  // the address people's browsers reach the gateway at (default: mcp.public_url)
  public_url: "https://plant.example:8445",
  sign_in: {
    // "on" | "admins_only" | "off". Absent: on, and admins_only once a method exists
    local: "admins_only",
    methods: [
      { id: "entra", kind: "oidc", label: "Microsoft",
        issuer: "https://login.microsoftonline.com/<tenant>/v2.0",
        client_id: "<application id>",
        client_secret_file: "/etc/wyrm/entra.secret",
        // defaults: scopes [openid, profile, offline_access],
        // name_claim preferred_username, groups_claim groups,
        // recheck_h 4, reauth_days 30
        role_map: [{ group: "<group id>", role: "operator" }] },
      { id: "corp", kind: "ldap", label: "CORP",
        urls: ["ldaps://dc1.corp.example", "ldaps://dc2.corp.example"],
        // tls: "ldaps" (default) | "starttls"; ca_file for a private CA
        ca_file: "/etc/wyrm/corp-ca.pem",
        bind_dn: "CN=wyrm,OU=Service,DC=corp,DC=example",
        bind_password_file: "/etc/wyrm/corp.secret",
        user_base: "OU=People,DC=corp,DC=example",
        // nested: true (default) reads groups in groups (Active Directory
        // only: on OpenLDAP set groups: "member", nested: false)
        // enabled: false keeps the method and offers it to nobody
        role_map: [{ group: "OT-Engineers", role: "engineer" },
                   { group: "OT-Admins", role: "admin" }] },
    ],
  },
},
```

- **Secrets are files** (one line, 0600, readable by the broker's user). They
  are read at start and sealed in the users store; no call returns them. A
  method of the file is applied when the file adds it or changed it since the
  last start; otherwise what was edited in Studio stays.
- **Taking a method out of the file does not remove it.** The file only adds
  and replaces: the method stays in the users store, its button stays and its
  people keep signing in. To stop it, remove it in Studio (the method ›
  *Remove*), or first set `enabled: false` in the file and start `wyrmd`, then
  take it out of the file.
- **Register with the IdP** the redirect URI
  `<public_url>/api/sso/<id>/callback` as a confidential (web) client with the
  authorization-code grant. Ask for a refresh token (`offline_access`): the
  gateway uses it every `recheck_h` hours to ask whether the person is still
  there, and ends their sessions when the IdP says no. Without one, a session
  ends `recheck_h` after the sign-in.
- **Roles** come from the groups (`role_map`) at every sign-in, plus roles an
  admin gives by hand (with an optional end). A person whose groups give no
  role is signed in and can only ask for access; admins answer in Studio
  (Access › Sign-in › Requests).
- **LDAP** is checked when the person signs in: the service account searches
  under `user_base`, then the gateway binds as the person. A group in
  `role_map` is a DN or the group's name (its first RDN value).
- **Local accounts.** `admins_only` keeps a break-glass administrator for the
  day the IdP or the internet is away. `off` is accepted only with an LDAP
  method that maps a group to an administrator role, because a directory on
  the plant network keeps working without the internet.
- **Turn a method off** (Studio: the method › *Turn the method off*, or
  `enabled: false`) to stop it without losing its map and secret: its button
  goes, its people's sessions end, and an administrator can still test it.
  Turning it on again brings no session back.
- **Device keys.** A device key of a company account needs a full sign-in
  every `reauth_days` of its method (default 30), not every
  `devices.password_every_days`. `GET /api/info` names that number in each row
  of `sign_in` (`{id, kind, label, icon, reauth_days}`), before login, so a
  client shows the days the gateway counts; the row carries nothing else of
  the method.
- **Standby.** Nothing to set: the methods, the sealed secrets and the people
  are in the replicated users store, and both hosts hold the state key. Give
  the IdP the redirect URIs of both hosts if they have different public names.
- **Audit**: `sign_in` (every change and test, never a secret),
  `access_requested`, `access_given`, `access_declined`, `sessions_ended`.

#### Identity attributes (ADR 0061)

A method can also read attributes of the person (a display name, a
department, a phone number, a photo) for pages to show. Nothing is read until
a method maps it; the gateway has no default mapping. Studio suggests the
usual rows of Entra ID, Google, Keycloak, Okta, Active Directory and OpenLDAP
(the method › *Suggest for a provider*); remove the rows you do not want.

```json5
{ id: "entra", kind: "oidc", /* … */
  // "id_token" (default) or "userinfo" (an Okta org server needs it)
  attributes_from: "id_token",
  // hosts a picture URL may be fetched from; none (default): no picture
  picture_hosts: ["lh3.googleusercontent.com"],
  attributes: [
    { name: "display_name", from: "name" },
    { name: "country", from: "address", field: "country" },
    { name: "photo", from: "picture", type: "image" },
  ] },
{ id: "corp", kind: "ldap", /* … */
  attributes: [
    { name: "department", from: "department" },
    { name: "manager", from: "manager", transform: "rdn" },  // the manager's cn
    { name: "photo", from: "thumbnailPhoto", type: "image" },
  ] },
```

- **Rows.** `name` is `[a-z][a-z0-9_]`, at most 32 characters; `type` is
  `text` (default), `list`, `bool`, `number` or `image` (one per method);
  at most 32 rows. Claims about the token (`sub`, `nonce`, …) and LDAP
  attributes that can hold a secret (`userPassword`, `unicodePwd`, the LAPS
  attributes, …) are refused when the method is saved.
- **Values are kept in memory only**, never in the users store, the standby
  or a backup, and never in a log or the audit (which names the mapped
  attributes only). They are read at a sign-in and at the OIDC re-check, and
  again on the person's next `/api/me` after a restart (LDAP: by the entry's
  `objectGUID`/`entryUUID`/DN, with the service account; OIDC: with the
  refresh token). LDAP values are read again after 24 h.
- **A person gone from the directory.** When that read finds no entry for a
  stable id (`objectGUID`, `entryUUID`), or a disabled one, the person's
  sessions end. An entry known only by its DN loses its values and keeps its
  sessions: a renamed entry has a new DN.
- **Photos.** LDAP binary photos are read as bytes. An OIDC `picture` is a
  URL: the gateway fetches it only from a host in `picture_hosts`, over
  https, with no credentials and no redirect, within 5 s. Both must be a
  JPEG, PNG or WebP of at most 64 KiB.
- **Limits.** 256 characters per text, 32 values per list, 4 KiB per person
  (photo aside), 32 MiB in all; the person read longest ago goes first and is
  read again on use.
- **Where they show.** `/api/me` (`attrs`, `attrs_at`, `attrs_state`) for the
  person's own session; Studio shows them in Account › Security, and an
  admin sees them in Access › Sign-in › Check a person. Local accounts have
  none. The MCP connector's `whoami` never shows them. Attributes never give
  a role or a right.
- **Test.** The method's test shows each mapped row with its value or why it
  has none; the LDAP test also lists the attribute names of the entry.

Tested against an IdP and a directory simulated in the test process
(`crates/wyrm-gateway/tests/signin.rs`), and live (2026-12-07) against Keycloak
26 and OpenLDAP over LDAPS with methods set up in Studio, on a Raspberry Pi
gateway. Not yet run against Entra ID, Google or Active Directory.

### Viewer servers (ADR 0078)

A viewer server is a computer that shows published views to browsers and passes their requests on to the gateway (Studio does this). It works without the gateway knowing it: browsers then warn about its certificate, and the gateway counts and audits all its viewers as one address. A record changes that.

What an administrator does:

1. Open the viewer server's settings in Studio and add it to the broker (`POST /api/viewers`). This needs the `admin` role, and a confirmation where `gateway.devices.step_up` is `config`.
2. Give every name and address browsers use for that computer. The names cannot be changed later: for a new address, add a new record and remove the old one. The broker's own names and addresses are refused.
3. Install the site's CA on the computers that open the views, the one `POST /api/viewers` answers as `ca`. It is the gateway's CA too, unless the gateway has a certificate of your own (`tls_cert`): then the computers need both.

What the record gives:

- A certificate from the site's CA for these names, for 90 days. The viewer server renews it by itself; no person is needed.
- The address of each browser in the log-in limit and in the audit. The audit detail then ends with ` via=viewer:<id>`.
- Company sign-in from the page of a published view. Nothing is registered at the IdP for it: the redirect URI stays the gateway's.

To end it, disable or remove the record (`POST /api/viewers/<id>/enabled`, `DELETE /api/viewers/<id>`). Its headers, its return address and its renewals stop at once. A certificate it already has stays valid to its end: when the computer was taken over, tell the people who use it as well.

`GET /api/viewers` lists the records with the SHA-256 of each key. The audit has `viewer_server` for each change and `viewer_session` for each session that *Open in browser* makes for one project. Such a session reads the keys of the project (and writes them when the project allows it), never more than its person may, and ends with that person's session or when the broker stops.

**Upgrade:** the users store goes to SCHEMA 9. Existing accounts are kept. An older `wyrmd` does not open the store afterwards, so take a backup before the update if you may go back.

### Reached through Cloudflare Tunnel (ADR 0080)

`gateway.tunnel` opens a second listener, plain HTTP on a loopback address (default `127.0.0.1:8446`), for a `cloudflared` on this host. Point `cloudflared` there and not at 8445: only this listener checks Cloudflare Access, counts people at their own addresses and refuses the setup of a first admin from outside. It needs `access` (the Access application in front of the name) or, on purpose, `without_access: true`. Cloudflare can read what goes through. Setup, the link `cloudflare` and the clients that work: [cloudflare.md](cloudflare.md).

### HTML pages of views (ADR 0058)

A view of WYRM Studio may hold HTML pages. Such a page sets a value or runs an action only when a person allowed it for that page, and each time only after a person confirmed it. To forbid it on the whole site:

```json5
gateway: { listen: "0.0.0.0:8445", tls: "site_ca", artifacts: { writes: false } }
```

`GET /api/info` then tells `artifact_writes: false`, and Studio, its preview windows and the viewer refuse every write of an HTML page. The switch binds the program that shows the page, not the gateway: it does not change what a person may set in Studio itself. That is what roles are for.

### Seed packages (ADR 0051 §1)

A broker made from an image can install link packages on its first start.
The image cannot put them into `data_dir/packages`: `data_dir` is made at
the first start, and the broker removes a package directory that its
registry does not know. So the image carries the packages in a read-only
directory with a list:

```json5
packages: { seed_dir: "/usr/share/wyrm/seed" },
```

`/usr/share/wyrm/seed/seed.json`:

```json
{
  "format": "wyrm-seed/1",
  "links": [
    { "link": "modbus", "file": "modbus.zip", "accept": true },
    { "link": "mqtt", "file": "mqtt.zip" }
  ]
}
```

- `format` must be `wyrm-seed/1`. An unknown field is an error. `link` is
  the id of the new link. `file` is a package zip (as for `install_zip`) in the
  same directory. `accept` (default `false`) is the
  *Accept requested rights* of `install_zip`: without it, a package that
  asks for a network allowlist or grants is not installed. A link of
  `wyrmd.json5` that names the component of the package already needs no
  `accept`: the image has both files. For a stored link that names it, the
  package is not installed without `accept`.
- `file` is a plain name: no `/` or `\`, no leading `.`, not empty. The
  broker opens it without following a symlink. The seed directory itself
  may be a symlink. A zip is bounded as for `install_zip` (64 MiB).
- On the first start, once the router listens, the broker installs each
  entry as `sys/links ▸ install_zip` does, with the same checks, as the
  subject `broker:seed` (in the audit journal). An entry whose link exists
  already (a restored backup) is skipped before its file is read: the seed
  never changes that link or updates its package. A new link of a package
  that is installed at another version is an update, as with
  `install_zip`: the package moves to the seed's version, with every link
  that runs it ([links.md](links.md) §5a). The seed's version may be the
  older one: then the shared package goes back to it. Keep the seed's
  packages at the versions the image is made for.
- One entry that fails does not stop the others. When every entry was
  tried, the broker writes `data_dir/seed.done` (0600, written whole) and
  never runs the seed again. The file holds the time and, per link, `ok`,
  `skipped: the link exists`, `started and not finished: …` (below), or
  the message of the failure. The log says `seed: link <id> installed`,
  `… skipped (exists)`, or a warning with the message.
- The seed runs at the first start that finds `seed.json` and no
  `seed.done`. Normally that is the first start. A broker that has run
  for a long time without a seed (a `seed_dir` with no `seed.json`) also
  installs the links of a `seed.json` that an image update adds, at its
  next start.
- To run the seed again, delete both `data_dir/seed.done` and
  `data_dir/seed.progress.json` and restart. Links that exist are skipped,
  failed entries are tried again. With `seed.progress.json` left in place
  (only `seed.done` deleted), entries that have an outcome in it are not
  tried again, and the new `seed.done` repeats their old outcomes.
- Each install is one operation of its own: a router rebuild (an ACL
  change, a process link that the seed installed) waits for the install in
  progress, not for the whole seed. While a rebuild holds the broker, the
  seed waits (up to 60 s). If the broker closes meanwhile, the seed stops
  without `seed.done` and goes on when the admin starts again.
- `data_dir/seed.progress.json` (written whole) records, per link, when its
  install started and its outcome; it goes when `seed.done` is written. A
  run that stops before `seed.done` (a rebuild, a stop, a power cut) goes
  on at the next start from this file:
  - an entry with an outcome keeps it and is not tried again;
  - an entry that started and has no outcome was cut short during its
    install. Its link or package may be half made (a link without its
    grants), so this holds also when its link exists: it is not reported
    as skipped. The broker logs a warning, writes `started and not finished: …`
    in `seed.done` and does not install it again. Check the link and its
    package: install it again with `install_zip`, or remove it;
  - the other entries are tried.
- A warm standby (ADR 0036) receives `seed.done` and `seed.progress.json`
  with the other replicated files. A promoted standby never runs a
  finished seed again, so links that the operator removed do not come back;
  an unfinished seed goes on where the active stopped. The standby copies
  the files and the registry WAL in separate polls, so the two can differ
  by a poll at a failover. A link the active was installing just before
  the failover can then show as `skipped: the link exists` (the registry
  has the link, the copied progress file does not) or as `started and not
  finished` on the promoted host. Check such a link as above.
- An entry whose install succeeded but whose outcome could not be written
  to `seed.progress.json` (a full disk) shows as `started and not finished`
  at the next run. The link is there; check it as above.
- A `seed.json` that is missing or cannot be read (bad JSON, another
  `format`, a link listed twice, more than 256 links) installs nothing and
  writes no `seed.done`. The broker logs a warning and tries again at every
  start. A `seed.progress.json` that cannot be read does the same.

### Board images (ADR 0051 §4)

A board's **base image** is OpenWrt with `wyrmd` and an empty 4 MiB config
region. `wyr image build` writes your configuration into that region, on
your machine: nothing of it goes to a server. The device reads the region
at its first boot and wipes it. The image builder of the install page
(https://wyrm.gencto.uk/install/, path "USB or SD image"; "The image
builder" below) does the same in a browser, with the same code.

You need three files: the base image of the board (`.img`, or `.img.gz` as
downloaded), the index it was published with (`index.json`, format
`wyrm-images/1`) and your `wyrmd.json5`.

```
wyr image build --image wyrm-rpi4-0.9.0-openwrt-25.12.6.img.gz --index index.json --board rpi4 \
    --config wyrmd.json5 --new-setup-code --out plant-rpi4.img
```

It prints the output path and, with `--new-setup-code`, one more line:
`setup code: ABCD-EFGH-…`. That is the only time the code is shown; the
image holds its hash, which is printed nowhere. Give the code to the person
who sets the broker up, apart from the image (see "First admin from a setup
code" above). Then write `plant-rpi4.img` to the card.

| Option | File in the region | Meaning |
|---|---|---|
| `--config <file>` | `wyrmd.json5` | the broker's configuration; required |
| `--network <file>` | `network` | the device's network as a UCI file; without it the device is a DHCP client |
| `--seed <file>` | `seed.json` | which of the carried links are installed at the first start (`wyrm-seed/1`) |
| `--new-setup-code` | `setup` | make a setup code, store its hash, print the code once |
| `--setup-hash-file <file>` | `setup` | a file with the hash of a code made before (the second line of `wyrmd setup-code`: 64 hex digits, white space around them ignored); not with `--new-setup-code` |
| `--authorized-keys <file>` | `authorized_keys` | SSH public keys for `root`; without it the device has no SSH login |
| `--timezone <tz>` | `timezone` | one IANA name, for example `Europe/Kyiv`: `A-Z a-z 0-9 _ + / -`, not starting with `/`, without `..` |
| `--ntp <servers>` | `ntp` | NTP servers separated by commas, at most 16; each a host name or an address of `A-Z a-z 0-9 . : _ -`, not starting with `-` (an IPv6 address without brackets: `2001:db8::1`) |
| `--choices <file>` | all of them | what a person chose (`wyrm-choices/1`, as the image builder of the install page makes it): site, DHCP or a static IPv4 address, links, time zone, NTP, SSH keys; the files are made from it (`wyrm_image::Choices::files`, the page's own code). Not with `--config`, `--network`, `--seed`, `--authorized-keys`, `--timezone`, `--ntp`; needs `--catalog` and `--new-setup-code` or `--setup-hash-file` |
| `--catalog <file>` | | the links the image offers (built-in drivers, the broker's own links, packages of its seed directory), for `--choices` |
| `--out <file>` | | the image to write, raw; an existing file is replaced only with `--force` |

What the command checks, in this order:

1. The index has the board, and the files fit the region and are text.
   The configuration is one the device takes ("On the device" below): the
   site, `data_dir`, the time zone and the NTP servers. This is refused
   before the image is read.
2. The region at the index's `config_offset` does not hold a configuration
   already. **An image is assembled only from a base image**: an assembled
   image is refused, so take the base image as it was published.
3. The image has the size and the SHA-256 of its index entry. Any other
   file is refused (a broken download, another board, another release):
   the offset is right for those bytes only.
4. The region is the empty one a base image carries (`WYRMCFG0` and zeros).

- The image is read once: it is copied, unpacked when it is gzip (told by
  its first two bytes, not by its name) and hashed in the same pass.
- The output is written as a temporary file beside `--out`
  (`<name>.<pid>.tmp`) and renamed at the end. A refused or failed run
  leaves no output and no temporary file, and an existing `--out` stays as
  it was. A run that is interrupted (a kill, a power loss) can leave that
  temporary file (0600): remove it. It holds what the output would.
- `--out` is never the base image itself, also with `--force`.
- A gzip image may have several members (as `pigz` writes it). The
  published `.img.gz` is one gzip member, a normal gzip file: `gunzip`,
  `zcat`, Raspberry Pi Imager, `balenaEtcher` and `bmaptool` read it, and
  Raspberry Pi Imager estimates the image's size right from its last four
  bytes.
- The output is readable by its owner only (0600 on Unix). It holds the
  setup hash and your configuration: keep it like a secret, as the hash
  itself (whoever holds the hash can prove a CA to a client that has the
  code).
- The hash of a code made before is read from a file, never from the
  command line (other users of the machine see a command line, and the
  shell keeps it). Keep the hash file private (0600) and delete it after
  the build.
- Without `--new-setup-code` and `--setup-hash-file` the image has no setup
  hash: nobody can make the first admin from the network.

`wyr image inspect --image <file> --index index.json --board <id>` shows
what the region of an image holds, raw or gzip:

```
board: rpi4
region: assembled
wyrmd.json5 412
setup 64
authorized_keys 96
```

`region: empty` is a base image. Each line after it is a file name and its
size in bytes. No content is shown, of `setup` and `authorized_keys` least
of all. A raw file of another size than the index says is refused. A
gzip file is unpacked only up to the end of the region: it is refused when
it ends before that, and a longer one is not told (`wyr image build`
refuses it by its SHA-256). A file with no region at the offset is
refused. A line `WARNING: …` after the files tells of a setup hash or a
seed that the image's `wyrmd.json5` does not name (the broker of that
device will never read it), or of a configuration the device refuses (the
rules in "On the device" below). `wyr image build` does not write such an
image.

#### The image builder

The install page https://wyrm.gencto.uk/install/ builds the card in your
browser on its path "USB or SD image", from the base images of the latest
images release (`images-v*`) that the site carries. The path then offers the
boards that `packaging/images/boards.json` marks `listed`; with no image on
the site it is marked planned. The address https://wyrm.gencto.uk/start/,
where the builder had a page of its own until 2026-11-29, sends to
`/install/#image`, which opens the page on that path. You choose, on the
install page:

- the board (step 1, "Where it runs");
- the links (step 2): the built-in drivers (the platform links among them),
  the broker's own links (the scheduler, alarms and DQL), and the packages
  the image carries. A
  link the image does not carry is left out of the image and named beside
  Build: install it from Studio once the broker runs. An image runs every
  link inside the broker;
- the site name (step 3);

and in the builder, under step 4:

- DHCP or a static IPv4 address (address, prefix, gateway, DNS), on the
  board's LAN ports. The address and the gateway may not be a network,
  broadcast, loopback, multicast, link-local (169.254.0.0/16) or reserved
  (240.0.0.0/4) address. There is no Wi-Fi: the device is a plain host on a
  wire;
- the time zone (your browser's by default) and NTP servers;
- SSH public keys for `root` (optional).

**Build** checks the choices with the device's rules, in the
WebAssembly of `crates/wyrm-image-web`: the code of `wyr image build
--choices`. A refusal is shown at its field (at Build for the site and the
links). A site name the install page refuses holds Build. Then it makes a one-time setup
code. The code is shown once, with a QR code; the image holds only its
hash. **Download** stays off until you tick "I wrote it down". It fetches
the base image from the site, checks its size and SHA-256 against the index
and writes your region into it as it streams through the browser. It saves
`wyrm-<board>-<site>.img.gz`: one gzip member, which the imagers read as
they read the published base image. A change of any choice voids the build
and its code, and a download in progress stops; the same choice made again
(the page drawn again, another path and back) keeps them.

- The page asks only its own origin: the index, the catalog of links, the
  image, the page's files. Your choices, the code and its hash stay in the
  browser. The page writes nothing to `localStorage`, cookies or the URL.
  The base image is kept in the browser's Cache API, so a second build does
  not download it again.
- The page trusts the index because it comes from the site over HTTPS. A
  signature over the index waits for the release key (ADR 0051).
- The browser holds the compressed base image and the finished file, about
  3 to 4 times the size of the download (about 130 MiB for a 35 MiB
  download), never the raw image.
- Without JavaScript, or with no image on the site yet, use `wyr image
  build` as above. The page then says so.
- Studio does not ask for the setup code yet. Make the first admin with
  `wyr setup`, as "First admin from a setup code" above shows; the page
  names the command with your site's `wyrm-<site>.local`.
- The time zones offered are your browser's list as the device's zoneinfo
  names them: the image carries every IANA name, the old ones too, but
  none under `Etc/` (`Etc/UTC` is offered as `UTC`). A name the device does
  not have would leave its clock on UTC (the first boot logs a warning).
- With a static address, give DNS servers, or NTP servers by their
  addresses: without DNS the device cannot resolve the names of the OpenWrt
  pool.
- The page links the source of the release its images came from: the site's
  index names its tag (`release`, written by `tool/site/fetch_images.py`).
- GitHub Pages sends a `.img.gz` as `application/gzip` without a
  `Content-Encoding`, so the browser hands the page the published bytes. A
  server that sent it as `Content-Encoding: gzip` of the raw image would
  have the browser unpack it on the way; the page sees that the bytes are
  no gzip and says so instead of a hash error.

The site's `install/images/index.json` is a filtered copy of the release's
`index.json`: the entries of the listed boards only
(`tool/site/fetch_images.py`), each entry unchanged, so its SHA-256 is not the
one in the release's `SHA256SUMS`. `wyr image build` takes either for a
listed board; the release's file also has the boards that are not listed.

#### Write the card

Write the assembled image whole to the card with `dd` or an imager
(Raspberry Pi Imager, `balenaEtcher`). Use a card at least 34 MiB larger than
the image: the rest becomes the data partition at the first boot ("On the
device" below). If Raspberry Pi Imager offers OS customisation, choose No: it
does not apply to this image (the configuration is in its config region). The rows of `packaging/images/boards.json` carry these
notes:

| Board | `--board` | How it boots |
|---|---|---|
| Raspberry Pi 4 B / 400 / CM4 | `rpi4` | from the microSD card. A board that boots from a USB stick finds its partitions there by itself; not tried on a board yet. |
| Raspberry Pi 5 / 500 / CM5 | `rpi5` | from the microSD card. A board that boots from a USB stick or an NVMe disk finds its partitions there by itself; not tried on a board yet. |
| Banana Pi BPI-R4 (4 GB) | `bpi-r4` | **from the SD card only**: set the boot switch to SD and leave the card in. With a static address, connect the board through a LAN port (lan1–lan3 or the LAN SFP cage); the WAN ports are not configured. Do not install onto the eMMC: OpenWrt's install writes its own partition table there, without the config region and the data partition, and the configuration does not go with it. |
| Banana Pi BPI-R4 (8 GB) | `bpi-r4-8g` | not built: OpenWrt 25.12.6 publishes no image for the 8 GB board. |
| QEMU `virt` (arm64) | `qemu-armsr` | tests only: `qemu-system-aarch64 -M virt` with UEFI firmware, the image as a virtio disk grown before the first boot (`qemu-img resize -f raw plant.img 1G`; `packaging/images/README.md`, "Boards"). |

No image has been booted on a real board yet: the boards were built and
their partition tables checked, and the `qemu-armsr` image boots in the
smoke test.

#### A base image of your own

The project publishes base images; `wyr image base` makes one locally with
OpenWrt's ImageBuilder in a container (`docker` or `podman`, no root), for
a board of `packaging/images/boards.json`:

```
wyr image base --board rpi4 --wyrmd <wyrmd for aarch64, static> \
    --wyrmd-version 0.9.0 --licenses <its glibc notice> --out dist/images
```

`--licenses` is the notice of the glibc in that binary (ADR 0055): run
`packaging/licenses/glibc-notice.sh aarch64-unknown-linux-gnu <dir>` on the
Debian or Ubuntu host that built it; the image carries it in
`/usr/share/licenses/wyrmd`.

It leaves the raw image, its gzip (one member, as published), the package
manifest and `index.json` in `--out`: `wyr image build` takes the image and
the index. The index entry
records the image's size, SHA-256 and `config_offset`, the version and the
SHA-256 of the `wyrmd` binary, and the SHA-256 of the manifest. The OpenWrt
release, the ImageBuilder archive (by SHA-256) and the build container (by
digest) are pinned in `boards.json`; the packages the ImageBuilder fetches
are signed by the release, not pinned, so two builds of one release can
differ in them, and the manifest's hash tells them apart.

The layout of a board never changes: the root partition has one size for
the life of the board, and `boards.json` records where the config region
lies (`config_offset`); a build that puts it elsewhere is refused. An image
ends at most 1 MiB after its config region, where the data partition of a
card starts. An image with another layout, written over a device, loses
that device's data. `packaging/images/README.md` has the details;
`packaging/images/verify-table.sh <image>` checks a built image's partition
table with `sfdisk` and `sgdisk`.

#### On the device (OpenWrt)

The image runs the broker as the procd service `wyrmd` (`logread -e wyrm`,
`/etc/init.d/wyrmd restart`). `packaging/openwrt/README.md` describes the
package; what an operator meets:

- **First boot.** Before the network starts, the device reads the config
  region, checks it (magic, length, SHA-256, the file names, each file),
  puts the files in place and wipes the region. A region that is damaged
  or holds anything else is refused as a whole and nothing is applied; the
  console and the log say why. A power loss while the files are put or the
  region is wiped is safe: the next boot applies the region again, or
  wipes it again. A power loss while the data partition is made (between
  `sfdisk --append` and the label `wyrm-data`) is not: it leaves a
  partition without the label, the next boot formats nothing and starts
  no broker, and the console says so. Then write the image to the card
  again (`packaging/openwrt/README.md`, "The data partition").
- **An image without a configuration** (a base image written to the card
  as it is) does not start the broker: nothing listens and nothing is
  written to the data partition. The console says so and names `wyr image
  build`. Assemble an image and write the card again.
- **What your `wyrmd.json5` must say** on a board: `site: "<name>"` in
  the outermost object, once (1 to 64 of `A-Z a-z 0-9 _ . -`, not starting
  with `.`: it names a directory on the data partition), `data_dir:
  "/srv/wyrm"` in the outermost object (the data partition; a relative or
  another path is refused), `gateway: { listen: "0.0.0.0:8445", tls:
  "site_ca", setup_file: "/etc/wyrm/setup.d/setup" }` for a setup code,
  and `packages: { seed_dir: "/usr/share/wyrm/seed" }` with `--seed`.
  `wyr image build` refuses a setup code or a seed whose path the
  configuration does not name (the broker would never read the file), and
  a site, a `data_dir`, a time zone or NTP servers the device does not
  take. The rules are those of the device's scripts (`site.sh`,
  `first-boot.sh`), one set: the crate `wyrm-image` checks them
  (`ConfigFiles::check_device`), and its tests read the scripts. The
  device checks the site again before it applies anything.
- **The data partition.** At the first boot with a configuration the
  device adds an ext4 partition (label `wyrm-data`) in the rest of the
  card, 1 MiB after the config region, and mounts it at every boot before
  the broker starts: the partition at `/srv/wyrm-part` (root's), its
  directory `broker` at `/srv/wyrm`, the broker's `data_dir`. The
  partition ends at least 1 MiB before the end of the card: imagers zero
  the first and the last MiB of a drive when they write it (Raspberry Pi
  Imager does on every write; `balenaEtcher` and `bmaptool` may too). The
  card must be at least 34 MiB larger than the image. A partition that was there before the boot is
  never formatted. Without a mounted data partition the broker does not
  start, and the console says why.
- **Writing the card again** with a newer image of the same board keeps the
  data partition: the first boot finds the label and formats nothing. With
  the same site in the new configuration the broker goes on with its data
  (its CA, users, links, history). With another site, the old data is
  renamed to `/srv/wyrm-part/.replaced-<old site>-<n>` and the broker
  starts as a new site; that directory is never merged and never
  deleted. A `broker` directory whose site cannot be read is set aside the
  same way, as `.replaced-unknown-<n>`. Copy out what you need from it (as
  root) and remove it yourself. The data partition belongs to the card; to
  start clean, wipe the card before you write the image. With the same
  site, the new image's **setup code is void**: a user exists, so the
  broker offers no setup (`POST /api/setup` answers 409); log in as
  before. Its **`seed.json` is not applied again**: `data_dir/seed.done`
  of the first start is kept, so install the links of the new seed by
  hand (or delete `seed.done` and `seed.progress.json`, "Seed packages"
  above). An image with
  another layout (a board whose `config_offset` changed, which `boards.json`
  forbids) would add the data partition at another place and not find the
  data.
- **`sysupgrade` is not tried.** The project publishes no sysupgrade image,
  and updating the system in the field is not decided (ADR 0051). Write the
  card again instead. What the package declares for a `sysupgrade`
  (`/lib/upgrade/keep.d/wyrm`): it keeps `wyrmd.json5` and the markers of
  the first boot and of the host role, never the setup hash. With those
  markers kept, the first boot and the host role do not run again, so a
  configuration in the new image's config region is not read.
- **The broker runs as the user `wyrm`**, as under systemd. It may open
  serial ports (group `dialout`).
- **The device is a plain host**: a DHCP client, no DHCP server, the
  firewall closed except 8445/tcp (gateway), 7448/tcp+udp (peers and TLS
  listeners) and 5353/udp (mDNS: how Studio finds the device). Another port needs a firewall rule on the device.
  A `--network` file replaces `/etc/config/network`; keep the interface
  names `lan`, `wan`, `wan6`.
- **No login** without `--authorized-keys`: SSH is off and `root` has no
  password. With keys, SSH takes those keys only.
- **Time.** The first start waits up to 120 s for NTP before the broker
  makes the site's CA, then goes on with the clock as it is. With a
  network that reaches an NTP server the wait is short (in QEMU the clock
  is set about 19 s after the boot); the log says `no NTP answer` when the
  wait ran out.
- **The host name** becomes `wyrm-<site>` (when the site is a valid host
  name), so the gateway's certificate names `wyrm-<site>.local`. A name you
  gave the device yourself is kept.
- **`/etc/init.d/wyrmd reload` is a restart**: the broker reads its
  configuration only when it starts.

### Recovery time

The recovery time (RTO) of a restart is the sum of:

1. the supervisor's delay (`RestartSec`);
2. the router build: the state is read from the snapshot and the WAL tail,
   the ACL generated, the listeners opened — one to three seconds;
3. embedded links: the ones built into the broker start with the router,
   several at a time, and the gateway answers when they are up. A WASM link
   (a `wasm` package, the drivers `wasm`, `app` and `driver`) compiles its component
   first, some seconds of one core on a small board, and the broker waits
   for all of them together 2 s at most: the rest start behind the running
   gateway, show `state` `starting` in `sys/links` and connect one after
   another. One core stays free meanwhile. A flow or a schedule that
   commands such a link in the first seconds is refused, as with a process
   link that is not back yet. A rebuild of the router finds the components
   compiled, so they start with it. With `wasm_cache` (below) the compiled code
   is kept on disk, and only the first start after an install or an update compiles. On a board with little
   memory and many WASM links set `MALLOC_ARENA_MAX=2` in the broker's
   environment (`Environment=` of its unit): it held 90 MB less on a
   Raspberry Pi 4 with ten of them;
4. process links: spawned by the supervisor when the admin attaches, which
   is before the listeners open, so a link's first connect is usually
   refused (one `cannot connect` warning per start) and its next one comes
   1 s later; then it opens its mTLS session and sends `hello`. A refused
   connect and `hello` are retried with a back-off of 1 s, ×2, capped at
   5 s, which matters more for a link that starts before the broker
   answers (a link under its own supervisor, or on another host);
5. the first poll of every device, at that device's poll rate.

The e2e test `broker_restart_rto` measures 2–5 for one embedded and one
process mock link: a real `wyrmd` process is killed with SIGKILL and started
again at once; the clock stops when both links show `state` connected in
`sys/links` and each has published a live sample to a subscriber opened
after the restart. It also prints the resident memory of a broker that runs
no link. A failed wait names its phase (first start or start after
SIGKILL) and shows what the test's session and a new session see, the link
processes and the last output of the link process. Run it on the target
hardware:

```bash
cargo test --release -p wyrmd --test e2e_standby broker_restart_rto -- --nocapture
```

Measured figures live in `docs/backlog.md` item 13 beside the `wyr bench`
numbers (first figure: 1.6 s from the start command to both links live, in
a debug build on an x86_64 container). Without a figure from the reference
board (4-core ARM64, 2 GB) assume ten seconds for the broker and add the
slowest device's poll period.

### Several endpoints (ADR 0036, option 2)

A client or a link may name several broker endpoints, comma-separated, in
the order to try. Today a site has one broker, so the list is the one
broker's addresses; with a standby broker (option 3, "Warm standby"
below) it is both brokers, and nothing on the client side changes at a
failover.

- `wyr --connect tls/a:7448,tls/b:7448`, `wyrm_open("tcp/…,tcp/…")` in the
  C API and Dart FFI: Zenoh's client mode connects to the first endpoint it
  reaches and tries the list again when the connection drops.
- Links run by hand (external links, a package on another host):
  `WYRM_ENDPOINT` takes the list. The link opens one session per endpoint
  and serves a router only while the site's broker is behind it, told by
  the liveliness token `wy/<site>/sys/broker`: a router without the token,
  or whose token has been gone for `WYRM_BROKER_WAIT_S` (15 s), is left for
  the next endpoint. The token is one key, so two brokers that claim one
  site are never both served by a link. The link also remembers the
  highest broker term it served (`hello` carries it; "Warm standby"
  below) and passes over a broker with a lower one, a former active that
  has not stepped down yet, at most once per endpoint in a row. Links the broker supervises get
  the broker's own endpoint and die with it, so they need no list.
- Gateway clients: the Dart `WyrmGateway.loginAny([url1, url2], …)` logs
  in on the first gateway that answers and keeps the credentials, so its
  `client()` logs in again on the next gateway when the one in use is gone
  or does not know the session (each broker holds its own sessions).

### Warm standby (ADR 0036, option 3)

Two brokers of one site on two hosts, one active, one following. The
standby copies the control plane (the registry, flow definitions, gateway
users), `secrets.bin`, the link tokens, the links' private data (the
sealed stores of the scheduler, alarm, DQL and platform links, runtime edits
of drivers, the agent's store), the installed packages, the seed's
`seed.done` and `seed.progress.json`, and the broker storage and the
historian's rows as they change, and takes over when
the active is away. It runs no router and polls no device until then.
A poll the active answers `busy` (its queue of replication queries is
full) counts as an answer: the active is not away. It answers `busy` only
while its serve loop took a query in the last 6 s (twice the standby's
wait for one answer); a full queue that does not move answers nothing, and
the standby counts the active as away as before.
What it does not copy: files over 64 MiB in a link's data or a package
(they are logged and skipped), the audit journal (it stays on the
host that wrote it), and a pending setup code (`gateway/setup.hash`,
"First admin from a setup code" above).

Set it up once:

1. Both `wyrmd.json5` files are the same but for the addresses, and both
   have a QUIC peer listener and a `standby` section naming the other host
   (`tls_names` must contain the host name or address the other side uses):
   ```json5
   peers: { listen: "quic/0.0.0.0:7449" },
   // host A
   standby: { peer: "quic/10.0.0.2:7449", takeover_s: 10, primary: true,
              witness: ["10.0.0.254:443", "10.0.1.10:502"] },
   // host B
   standby: { peer: "quic/10.0.0.1:7449", takeover_s: 10, primary: false,
              witness: ["10.0.0.254:443", "10.0.1.10:502"] },
   ```
   `primary: true` on one host only: it takes over after `takeover_s`,
   the other after three times that, and when both are active after a
   network split, the other steps down.

   `witness` is required: TCP addresses on the plant network that each
   host must reach to be active, typically the network gateway and one or
   two PLCs the site polls (any port that accepts a connection: 443 of a
   router, 502 of a Modbus device). Any one answering is enough. A host
   that reaches none of them is the side that is cut off: it does not take
   over, and an active broker that reaches none and no longer hears its
   standby steps down after half of `takeover_s`, before the other side
   can take over. Keep `takeover_s` at 10 or more, so that both sides see
   the split in time. List more than one witness: if every witness is down
   while the standby is down too, the active steps down and the site has
   no broker until a witness answers again.

   A witness cannot tell a host whether the other host is active. When
   both hosts reach a witness but not each other (a firewall between
   them, a hung process), both would be active. A lease arbiter on a
   third host closes that case (section "Lease arbiter" below), and a
   pair needs one:
   ```json5
   standby: { peer: "quic/10.0.0.2:7449", takeover_s: 10, primary: true,
              witness: ["10.0.0.254:443"], arbiter: ["10.0.0.3:7450"] },
   ```
   A pair without `arbiter` is refused at start. To run one all the same
   (a test bench, a site that accepts two active brokers until the hosts
   see each other again), say so: `unsafe_without_arbiter: true` in the
   `standby` section; the broker then logs a warning at start.
2. On the broker that has run (host A), export the site's keys with a
   passphrase of at least 12 characters, and carry the file to host B:
   ```bash
   WYRM_KEYS_PASSPHRASE='…' wyrmd -c wyrmd.json5 keys export site-keys.wykb
   ```
3. On host B, with an empty `data_dir`:
   ```bash
   WYRM_KEYS_PASSPHRASE='…' wyrmd -c wyrmd.json5 keys import site-keys.wykb
   ```
   then delete the file on both hosts: it is the site.
4. Start `wyrmd` on host B as on host A (section 2). It logs
   `standby: following`; host A shows `sys/standby_connected` 1 and
   `sys/standby_lag` 0 once it has caught up.

What happens at a failover: host A goes; after `takeover_s` (three
times that for a host that is not primary), and while a witness answers
and the arbiters grant it the lease, host B logs `standby: promoted`,
opens the broker on the followed `data_dir`, and the links, gateway
clients and upstream brokers that know both addresses (section "Several
endpoints") come to it. Count on the longer wait: when the primary is
the one that fails, the other host takes over after three times
`takeover_s` (30 s with the default 10), plus a few seconds for the
router and the links (measured: `docs/backlog.md` §13,
test `standby_cost_and_takeover`).

Every promotion takes the next *term*: one more than the highest term the
host knows (its own, or the one the active's pages carried), kept in
`data_dir/standby/term` before the broker opens. The active shows it as
`sys/broker_term` (0 for a broker without a standby) and puts it in the
`promoted` audit record. A process link with several endpoints remembers
the highest term it served and passes over a broker with a lower one (a
former active that has not stepped down yet), at most once per endpoint
in a row; then it serves it with a warning.

There is no automatic failback. When host A comes back it finds host B
active, follows it (`standby: following`) and stays the standby, primary
or not: a switch back would cost another gap. To make host A active
again, stop `wyrmd` on host B at a quiet moment; host A takes over after
`takeover_s` and host B, started again, follows it.

When both hosts are active (a split that has healed, or a host that hung
and resumed after the other took over), each asks the other for its term
every 5 s: the one with the lower term steps down and follows the other,
and on equal terms the one that is not primary does. The broker promoted
later stays: the links went to it. (A peer that runs a version before
terms is ranked by the primary rule alone.) What the one that steps down
wrote while it was active is moved aside on that host, not merged:
- registry, flow and user records: as `state.stale.<n>` (and
  `flows/state.stale.<n>`, `gateway/users.stale.<n>`);
- files the active does not hold or holds otherwise (sealed stores of the
  scheduler, alarm, DQL and platform links, driver edits, packages): into
  `standby/stale/<t_ms>/files/`;
- a broker storage tree that differs from the active's: exported as
  `standby/stale/<t_ms>/storage.json` (the format of the storage's
  `export` action, for `import`).

The active writes one audit record `standby_forked` per set (the detail
names the place on the other host) and counts them in
`sys/standby_forks`. A value above 0 means: look at what the other host
moved aside, and enter again what must stay.

History-sync links (ADR 0026) go on from where they were after a
failover: the standby carries each sink's confirmed cursor over in its own
journal numbers. A sink sends again at most the last page it had not
confirmed (≤ 2 000 rows); the targets replace on `(key, t)`. A former
active whose sinks had not confirmed all of its own rows keeps their
cursors until it is active again: then it sends those rows, and the rows
it copied after them, again.

A router rebuild on the active (a link installed, a peer added, new
signing keys) closes its listeners for a moment; the active first tells
its standby to wait (up to 60 s, released as soon as the router is up),
so a rebuild never looks like a failure. With a standby connected each
rebuild starts 2.5 s later, for the standby to read that.

Each change of role is an audit record by `system`: `promoted` with the
term, or `demoted` with the reason (the other broker is active with a
newer term, or the primary with the same term; cut off; another broker
holds the arbiters' lease; the lease ran out and the standby is quiet).

What a pair costs: the standby runs no router and no link; it polls the
active once a second (three WALs, the storage journal, the history
journal; the file list every fifth poll). Without a `standby` section
none of this runs and the active answers no replication query: a single
broker pays nothing for the feature. Measured on an x86_64 container
(debug build, an embedded mock link of 8 points at 20 Hz, no history
watched): the standby 0.8 % of one core and 90 MiB RSS, the active
+1.1 % CPU and +2 MiB with its standby, the peer link about 1.3 kB/s in
all; the history rows the active records go over it as well. Run
`cargo test --release -p wyrmd --test e2e_standby standby_cost_and_takeover
-- --ignored --nocapture` on the target board for its own figures.

#### Lease arbiter

An arbiter is `wyrmd` in a mode of its own on a third host (any small
machine on the network of both brokers: the upstream site's host, a
gateway PC). It holds one lease per site in memory and grants it to one
broker at a time:
- the standby takes over only once a majority of `standby.arbiter` grants
  it the lease, so a running active keeps the role however the two hosts
  see each other;
- the active renews the lease every second; told that another host holds
  it, it steps down at once; when it cannot reach the arbiters, it runs
  on while its standby still follows it, and steps down when the lease
  has run out and the standby is quiet;
- the lease lasts half of `takeover_s` (3 s at least, 30 s at most); a
  started arbiter grants nothing for 30 s, since a lease it forgot may
  still run on a broker.

Set it up:
1. On a broker of the pair, write the arbiter's files (the site CA, a
   certificate `arbiter:<site>` for the address the brokers dial, the site
   name):
   ```bash
   wyrmd -c wyrmd.json5 arbiter issue --host 10.0.0.3 --out arbiter-demo
   ```
2. Copy the directory to the third host and run the arbiter under a
   supervisor, as `wyrmd` itself:
   ```bash
   wyrmd arbiter serve --dir arbiter-demo --listen 0.0.0.0:7450
   ```
3. Add `arbiter: ["10.0.0.3:7450"]` to the `standby` section on both
   hosts and start them again, one after the other.

The arbiter checks that a broker's certificate is `standby:<site>` from
the site's CA, and the brokers check that the arbiter's is
`arbiter:<site>`; nobody else (links, downstream brokers) can take or
grant the lease. Its directory holds no private key of the site, only its
own; its certificate lasts 20 years. The active shows the seconds left of
its lease as `sys/arbiter_lease_s` (0: none) and logs a warning when no
arbiter answers.

Caution: one arbiter is a single point: when it is down while the
standby is down too, the active steps down. Run three arbiters on three
hosts for a site that must ride out that (a majority of two decides).
With one arbiter down the pair keeps working, and a failover still needs
a majority.

Rules of thumb:
- Keep the two `wyrmd.json5` files the same. A link named in host A's
  `links` and not in host B's is gone after a failover.
- The standby's `data_dir` is as sensitive as the active's: it holds the
  site's keys.
- The standby follows asynchronously: the operation made in the second the
  active died may be lost; the administrator sees it missing.
- The links the broker supervises (`mode: "process"`) die with it and are
  started again by the new active; links run by hand and external links
  need both addresses in `WYRM_ENDPOINT`.
- With `state_anchor_dir` on the standby, the follower keeps the anchors
  at its head; a history that forked (a record the standby never got) is
  moved aside as `state.stale.<n>` and copied again from the active.

### Process links and their files (ADR 0085)

Each process link is held to its own files with Landlock, a part of the Linux
kernel. `wyrmd check`, the log and `sys/link_isolation` say what the host offers:

| Level | Kernel | What holds |
|---|---|---|
| `confined` | ABI 6 or later (Linux 6.12) | files, truncation, other processes, signals |
| `files` | ABI 3 to 5 (Linux 6.2) | the same without signals and abstract sockets |
| `partial` | ABI 1 and 2 (Linux 5.13) | reads and writes; a file can still be cut |
| `none` | no Landlock, or not in `lsm=` | nothing: the link runs as the broker's user |

`sys/links/<id>/isolation` is the level of one link, with its grants and the
reason of a lower level. The network is not limited.

```json5
link_isolation: {
  mode: "best_effort",          // default; "required", "off"
  extra: { plc: ["/srv/plc"] }, // more directories (read, write) for one link
},
```

- `best_effort`: a link runs with what the kernel has.
- `required`: a link that would run at `partial` or `none` does not start. Its
  state is `failed`, `sys/not_running` says why, and the broker runs.
  `wyrmd check` ends with an error.
- `off`: nothing is refused.

The section is in `wyrmd.json5` only; no action changes it. Restart the broker
after a change.

A level of `none` on a kernel with Landlock means that a rule opens one of the
broker's own places. The reason names both: a `data_dir` or `wyrmd.json5` below
`/usr`, or a directory of `extra` that holds one of them. Move one of the two.

- **Containers.** The container's profile must allow the Landlock calls; the
  default one of a recent Docker does. Look at `sys/link_isolation`.
- **DNS.** When the host replaces `/etc/resolv.conf` or `/etc/hosts`, the broker
  starts the process links again within 30 s, so they read the new file.
- **A directory of `localfs` that is not there** at the start of the link is
  left out (`left_out` of the node), and so is one on a mount that does not answer
  within 2 s. Restart the link when it is there.
- **No core dumps.** The broker is not dumpable on Linux: another process of its
  user cannot read its memory, and it leaves no core file. To debug it with
  `gdb` or `strace`, use root.
- **Backup.** A restore shows the serial ports, the listener and each directory
  that the links of the backup reach and the links here do not, and needs
  *Accept Requested Rights*.

### Compiled code of WASM components (ADR 0086)

The broker can keep the compiled code of `wasm` packages and of the flow node `wasm` in
`data_dir/wasm-cache`, so that a start does not compile them again. It is off by default,
because it needs a key that the user of the broker cannot open. Only the
service manager can give it one:

1. When this broker was just updated by `update`, restart it once first. The guard of
   the update is one start behind: it reads `wyrmd.json5` before the broker does, and
   an older one refuses the new section.
2. Make the key, as root, in a directory of root alone:
   ```bash
   install -d -m 0700 -o root -g root /etc/wyrm-keys
   (umask 077; { echo wyrm-wasm-cache-key/1; head -c 32 /dev/urandom; } > /etc/wyrm-keys/wasm-cache.key)
   ```
   The first line says what the file is; without it the file is refused.
3. Add to the unit, under `[Service]`:
   ```ini
   StandardInput=file:/etc/wyrm-keys/wasm-cache.key
   ```
4. Add to `wyrmd.json5`:
   ```json5
   wasm_cache: { key_on_stdin: true },   // max_mb: 128 is the default, 1 to 4096
   ```
5. Run `systemctl daemon-reload` and restart the broker.

**What must hold.** The broker checks these, and when one does not hold it runs without the
cache, removes the directory, and the log says `compiled components are not kept on disk`
and why:

- The file belongs to root, has the mode 0600 and starts with the line above.
- `wyrmd` runs as a user of its own, not as root.
- Every process link is held to its own files (the section above).

The broker cannot check these:

- Only root may write to the directory of the key and to every directory above it. So the key
  is not in `/etc/wyrm`: the broker may need to write there (it deletes `setup_file`).
- When the broker starts, no other process runs as its user: no link started by hand, no
  other unit with the same `User=`, no cron job, and none left from the last run (do not set
  `KillMode=process`).

The other commands of the unit (`ExecStartPre`) get the same standard input. `update-guard` and
`guard-refresh` let go of it before they read anything. Add no command of the broker's user
that keeps it or passes it on.

- **To turn it off**, take `StandardInput=` out of the unit first, then delete the key. While the unit names a
  file that is not there, systemd does not start the broker (`status=208/STDIN`).
- **Disk.** At most `max_mb`, 256 files, and none when less than 64 MiB would stay free. The
  compiled code is about three times as long as the component.
- You can delete the directory at any time. It is in no backup and is not copied to a standby. A new key makes
  every file of the old one void.
- With a key, a process link that is not held to its files does not start while the broker cannot
  remove the directory (`what only the broker may write is not removed`).
- **Before a downgrade** to a version without it, by hand or with `rollback_update`, take `wasm_cache` out of `wyrmd.json5` (the
  older broker and its guard refuse a section they do not know) and `StandardInput=` out of the unit. Make a new key when you turn it on again.

### A broker that updates itself (ADR 0048 §2)

By default a broker is updated by hand: replace the binary, restart
(`updates.mode: "off"`). Two other modes are set on the host, in
`wyrmd.json5`:

```json5
updates: {
  mode: "self",                       // "off" (default), "external", "self"
  channel: "https://…/releases.json", // the signed channel file; optional for "self"
  keys: ["<Ed25519 public key, hex>"],// release keys trusted besides the built-in ones
  trial_s: 180,                       // 10 to 3600: how long a new version has to prove itself
  keep_days: 7,                       // 1 to 90: how long a confirmed update can be rolled back
}
```

- `external` (a container, a distribution package): the broker reads the
  index and shows `sys/latest`, `sys/update_available` and, in
  `sys/update_hint`, what to run. It never replaces itself: `update` is
  refused with that text. Change the image tag where the container is
  defined and run `docker compose pull && docker compose up -d`, or install
  the new package and `systemctl restart wyrmd`. **Before that** make a backup
  and put the link packages in place ("An update by hand, and in a container"
  below).
- `self`: `sys/~act/update` replaces the broker and takes the new version
  back when it does not prove itself. It needs the layout and the unit
  below. Linux and macOS only.

`updates.channel` is a public URL: `https://` (plain `http://` only to a
loopback address, for a mirror on the broker host). A URL with a user or
password, a query string or a fragment is refused when the configuration
is read: the channel is shown in `sys` and in the config copy of a
backup, so it must hold no credential. A private mirror is reached
through the network (a VPN, a mirror on the plant network), not through a
token in the URL.

The release key: `wyrmd` has one built in (since 0.4.2), and trusts the keys in
`updates.keys` besides it. A release that none of them signed is refused. `packaging/wyrmd/README.md` says how a key is made.

#### Layout and unit

```
/opt/wyrm/versions/0.1.0/wyrmd       one directory per version
/opt/wyrm/versions/0.2.0/release.json, release.sig   the signed release a version came from
/opt/wyrm/current -> versions/0.1.0  a symbolic link, switched by one rename
/opt/wyrm/bin/wyrmd-guard            a copy of the previous version's binary
/opt/wyrm/bin/trusted.json           versions put there by hand, with the SHA-256 of each binary
```

1. As root, unpack the whole release archive into a directory and make the
   layout from there: `<dir>/wyrmd install-layout /opt/wyrm`. The archive
   carries the packages of the broker's own apps beside the binary
   (`scheduler.zip`, `dql.zip`, `alarm.zip`); the command takes them along
   and refuses when one is absent. It prints the unit lines and names the
   binary in `bin/trusted.json`.
2. Set the owners. The broker writes new versions and switches `current`;
   it must not be able to change the guard:
   ```bash
   chown root:wyrm /opt/wyrm && chmod 1775 /opt/wyrm     # sticky: the broker cannot move bin/ away
   chown -R root:root /opt/wyrm/bin && chmod 755 /opt/wyrm/bin
   chown -R wyrm:wyrm /opt/wyrm/versions
   chown -h wyrm:wyrm /opt/wyrm/current
   chown root:wyrm /etc/wyrm/wyrmd.json5 && chmod 640 /etc/wyrm/wyrmd.json5
   ```
3. Change the unit of section 2:
   ```ini
   # as root: wyrmd up to 0.4.3 leaves the guard 0700 after an update (see below)
   ExecStartPre=+/bin/chmod 0755 /opt/wyrm/bin/wyrmd-guard
   # as the broker's user: takes a failed update back, verifies what starts
   ExecStartPre=/opt/wyrm/bin/wyrmd-guard -c /etc/wyrm/wyrmd.json5 update-guard
   # as root ("+"): keeps the guard the verified binary of the current version
   ExecStartPre=+/opt/wyrm/bin/wyrmd-guard -c /etc/wyrm/wyrmd.json5 guard-refresh
   ExecStart=/opt/wyrm/current/wyrmd -c /etc/wyrm/wyrmd.json5
   ReadWritePaths=/var/lib/wyrm /opt/wyrm
   Restart=always
   ```
   `Restart=always` is needed: a new version that gives its trial up ends
   with code 76, and the guard acts at the next start. Do not list 76 in
   `RestartPreventExitStatus`, and do not set a start limit
   (`StartLimitBurst`) below 8 starts: an update that fails uses up to
   three starts of the new version and three of the old one.
4. `systemctl daemon-reload && systemctl restart wyrmd`. `sys/update_hint`
   is empty when the layout and the guard are in place; else it says what
   is missing, and `update` is refused with the same text.

CAUTION: add the `chmod` line before you update a broker of version 0.4.3 or
older. With `UMask=0077` such a version writes the new guard with mode 0700,
owned by root. The broker comes up after the update, and the next start fails
with `status=203/EXEC` on `wyrmd-guard`. The new version cannot prevent it: the
old guard writes the file. To repair a broker that does not start, as root:
`chmod 0755 /opt/wyrm/bin/wyrmd-guard && systemctl restart wyrmd`. A broker
installed with a version after 0.4.3 does not need the line; it does no harm.

CAUTION: after an update, restart the broker once before you add a section or a
field to `wyrmd.json5` that the version before did not have. This holds for
every new one, not for one feature: with this unit the guard is one start
behind, it reads the whole file, and it refuses what it does not know. The
broker then does not start until the section is taken out. For the same reason
take it out before you go back to an older version.

CAUTION: without `ExecStartPre` a failed update is not taken back. The
broker checks that the guard ran before it started and refuses `update`
when it did not.

A simpler unit (one `ExecStartPre`, everything under `/opt/wyrm` owned by
the broker's user) works too: the broker then replaces the guard itself.
It gives up the protection of the next section.

#### What is verified, and what that does not stop

With `updates.mode: "self"` the guard verifies the version that `current`
names before every start, and the broker verifies its own binary when it
starts: the SHA-256 of `versions/<v>/wyrmd` must be the one a release
document names that a key of `updates.keys` (or the built-in key) signed
and that is kept beside the binary, or the one `bin/trusted.json` names
for a version put there by hand. A binary that fails is never started.
The guard makes the other version of the update current if that one
verifies and opens the files as they are: the newer version (`to`) always,
the older one (`from`) only while that version may start next (a trial, a
rollback asked, a rollback that has not settled; §1, the audit journal).
Else it ends with code 1 and the journal says why. So for a confirmed
update, or one whose rollback settled, a binary that fails the check is
not replaced by an older version: put a verified binary back (#153,
2026-11-30). As root, with the unit stopped, take `wyrmd` from that
version's release archive (`wyrmd-<v>-<target>.tar.gz` of the channel;
the binary and the app packages are at its root):
```bash
mkdir -p /tmp/w && tar -xzf wyrmd-<v>-<target>.tar.gz -C /tmp/w
install -m 0755 -o wyrm -g wyrm /tmp/w/wyrmd <prefix>/versions/<v>/wyrmd
# versions after 0.4.3: scheduler, dql and alarm are packages beside the binary
for z in /tmp/w/*.zip; do [ -e "$z" ] && install -m 0644 -o wyrm -g wyrm "$z" <prefix>/versions/<v>/; done
```
Then start the unit; the guard checks it again. A version put there by hand
(no signed release) is put back from the binary `bin/trusted.json` names.

A `bin/trusted.json` that cannot be read (damaged, not a plain file, more
than 1 MiB) trusts nothing: a version put there by hand is then not
verified, the refusal names the file, and the log has an error line with
it. `wyrmd install-layout` refuses to write such a file again, because it
would lose the versions the file named. To recover, as root: look at the
file; put it back from a copy, or remove it and run
`<prefix>/versions/<v>/wyrmd install-layout <prefix>` with the binary of
each version that was put there by hand (a version with a signed release
needs no entry).

CAUTION: each such run also makes its own version the current one and
puts its own binary in place of the guard. Do it with the broker stopped
and not during a trial. Run the version that must stay current last. If
the current version has a signed release and so needs no entry, note
where `current` points before you start and put it back afterwards
(`ln -sfn versions/<v> <prefix>/current.new && mv -T <prefix>/current.new
<prefix>/current`); the unit's `guard-refresh` step then makes the guard
the binary of that version again at the next start. A wrong order starts
an older binary on the data of a newer one at the next restart. In the
layout of step 2, set the owners again afterwards (`chown -R wyrm:wyrm
<prefix>/versions`, `chown -h wyrm:wyrm <prefix>/current`): what root made
the broker cannot replace at its next update.

The pre-update backup is sealed for this broker (`how: broker`): the guard
checks its manifest with the key of `secrets.key`, every file against the
manifest, and the file's SHA-256 against `update.json`.

What this stops, with the owners of step 2: a process that runs as the
broker's user (a process link, a package) cannot make the host run a
binary of its own by replacing `versions/<v>/wyrmd` or by pointing
`current` at a directory it made. It cannot replace the guard,
`bin/trusted.json` or the configuration with its keys.

What it does not stop:
- Without the owners of step 2 (everything owned by the broker's user),
  the same process can replace the guard or `bin/trusted.json`, and then
  nothing is verified.
- It can point `current` at another release that the key did sign and
  that is still in `versions/` (an older one, with a known fault). The
  check proves that a binary is a signed release, not which one.
- It owns `data_dir`: the keys of the site, the control plane, the
  backups. It needs no binary to change a link or a user.
- A process link runs under the broker's uid. Where the kernel has Landlock
  it is held to its own files (§ "Process links and their files"); where
  `sys/link_isolation` is `none` it is inside the trust boundary. Install
  packages you trust.

#### What `update` does

`sys/~act/update {version, confirm_site}` (config; `confirm_site` is the
site name). It answers at once; follow `sys/update_state` and
`sys/update_last`.

1. The release document is checked against the pinned keys. A version
   that is not newer, that needs a newer starting version (`min_from`),
   that has no build for this host, that writes an older SCHEMA than
   `data_dir` holds or that names a store this version does not know is
   refused.
2. The archive is fetched (https only; plain http only to loopback) and
   its size and SHA-256 are compared with the signed document. Then it is
   unpacked into `versions/<v>`: plain files only, the broker's own modes.
   The binary's own SHA-256 must be the one the document names. The
   document and its signature are kept beside it.
3. The new binary is asked what it is (`wyrmd release-info`) and run
   against a copy of the control plane
   (`wyrmd -c <config> check --state <copy>`). It runs with an empty
   environment, and it does not open the stores of the live `data_dir`. It
   writes two things there: `package-files/` and `links.seen`. The new binary also
   looks for the packages it needs: a released broker carries no links, so
   each link whose driver was built in runs from its package (ADR 0083).
   Missing ones are fetched from `packages.repository` (the official
   index when it is not set) into `data_dir/package-files` and checked
   against their SHA-256. When one cannot be had, the update is refused
   and names it; the running version stays. "The packages of an update"
   below says how to put the files there first.
4. A backup of the control plane is made (`sys/backups`, kind
   `pre-update`, sealed for this broker, kept while a rollback is
   possible).
5. `data_dir/update.json` is written, `current` is switched, the broker
   stops with code 0, and systemd starts the new version.
6. The trial lasts `trial_s` seconds of **run time** of the new version.
   The version writes how long it has run every 5 s. Time the host is
   off, or the broker is down, is not part of a trial: a host that was
   off for a day comes back into the trial it left. At its end the
   version is confirmed when the admin answers, the gateway listens and
   every link that was connected before is connected again.
   `sys/update_state` is then `confirmed`.
7. Else the new version ends with code 76 and the guard, at the next
   start, restores the control plane from the pre-update backup where the
   update moved a SCHEMA, points `current` back, and the old version
   serves: `sys/update_state` is `rolled_back`, `sys/update_last.reason`
   says why. The same happens after three starts that did not end the
   trial. The clock is not asked.

CAUTION: where an update moved a SCHEMA, a rollback restores the control
plane of the moment before the update. Changes made under the new version
(links, users, flows, tokens) are lost; the directories it replaced stay
in `data_dir/update.aside` until the next rollback. A store that did not
exist before the update (the gateway's users on a broker that had no
gateway) is moved there too.

The guard does not leave the broker without a version to start:
- When the control plane cannot be restored (the backup is gone or was
  changed, a file cannot be written), the old version is started on the
  state as it is. `sys/update_state` is `failed`, the reason is in
  `sys/update_last.reason` and in the audit (`update_rollback` with an
  error status).
- When the version that a rollback made current does not come up in three
  starts, the guard makes the other version current, and so on, until one
  comes up.
- When the old version's directory is gone, the new version stays
  (`failed`).
- The one case in which nothing starts: no binary that verifies (the
  section above). The guard ends with code 1; read
  `journalctl -u wyrmd`.

A new version that hangs without ending (no exit, no restart) is not seen
by the guard. Add `WatchdogSec=` to the unit only if you also accept a
kill of a slow start; the broker sends no watchdog pings.

`sys/~act/rollback_update {confirm_site}` goes back on purpose, while the
old version and the backup are kept: `keep_days` after the update was
confirmed. A host without a clock battery may start with a wrong time, so
one reading of the clock removes nothing: the time must be past
`keep_until` at two starts of the broker, or for a full hour of one run.
The older version checks `wyrmd.json5` first (`check`): when it refuses the file, for
example for a section that it does not know, `rollback_update` is refused with its text and
nothing changes. Take the section out, then ask again. There is no way around this
refusal: the older version reads the same file at its start and would not start.
When the check gives no answer (`did not run to its end`), nothing changes either: ask again,
or go back by hand (below).
`rollback_update` is refused for a session that reaches the site through
an upstream. `update` itself is allowed through an upstream with
`allow_config`: what may run is decided by the keys this host pinned.

**A rollback by hand.** For a broker whose `rollback_update` is refused though the older version
is kept, for example on a slow host where its check takes too long. The guard does the same as
after `rollback_update`, the control plane from the pre-update backup included.

CAUTION: do step 1 to its end. When the older version refuses the file, it does not start, and
the guard is then that version too.

1. Run the check as the user of the broker: `sudo -u wyrm <prefix>/versions/<old>/wyrmd -c
   /etc/wyrm/wyrmd.json5 check`. It must say `ok`. If it refuses the file, take out what it names.
2. Stop the broker: `systemctl stop wyrmd`. Let it end by itself; do not kill it.
3. In `data_dir/update.json`, `state` must be `confirmed` and `from` the older version. Write who
   asks into `rollback`, which is empty:
   `sudo -u wyrm sed -i 's/"rollback": ""/"rollback": "by hand"/' <data_dir>/update.json`.
4. Start the broker: `systemctl start wyrmd`. `sys/update_state` shows `rolled_back`; with
   `failed`, `sys/update_last` says why.

An update is refused with `busy` while a backup is made or sent, a
restore is staged, a package or a link is being installed, updated or
restored, or another update runs. With `state_anchor_dir` set, a release
that moves a SCHEMA is refused: update that broker by hand, then run
`wyrmd init-anchors`.

The channel file holds the releases index and its signature. Each entry
of the index is a release document with its own signature, and the index
carries a sequence number: a broker refuses an index older than one it
has read (`data_dir/update.seen`), so an old index that is put back hides
no release. A standby takes that number over from the active, and a broker
backup carries it: a takeover or a restore raises it, never lowers it. A
read that fails is tried again after 5 minutes; the index read before stays
in use.

`update.seen` holds that sequence as one decimal number. A host that has
no such file starts at 0. A file that is there and cannot be told (not
readable by the broker's user, not a plain file, more than 32 bytes, not
a number) refuses every index: the broker does not guess 0, because then
any old index would pass. `sys/update_hint` and the answer of
`check_updates` name the file (`releases index: … update.seen …`). The
broker runs on, an index read before in this run stays in use, and a
signed archive brought by hand is still taken. To recover:

1. Look at the file: `ls -l <data_dir>/update.seen` and its content. It
   must be a plain file of the broker's user, mode 0600, with one number.
2. If only the owner or the mode is wrong, set them right.
3. If the content is lost, write the sequence of the index that the
   channel serves now (the `sequence` in its `index` text), when you
   trust that the channel is current. Then run `check_updates`.
4. Or remove the file. **Removing it drops this guard once:** the next
   index that verifies is taken whatever its sequence, also an old one
   that was put back, and the broker counts from there. Before you
   remove it, check that the channel serves the newest index.

`links.seen` is the same for the index of the link packages that a broker
fetches by itself (§ "Official links offline"), and it is recovered in the
same way; `links index: …` or the log names it. The sequence of an index
belongs to who signs it: when you move a broker from the official index to a
mirror of your own, or back, remove `links.seen` once.

#### The packages of an update (ADR 0083)

A released broker after 0.4.3 carries no links. Before the update to such a
version each link whose driver the broker had built in needs its package.
The new binary fetches the missing ones by itself when the index of the links
is signed. **Until a signed index is published, an update from 0.4.3 needs the
package files in place first.**

The check of an update takes at most 100 s. What is not whole by then stays,
and the same update again goes on from there. After a refused update the old
version runs on. The answer ends with the names of the packages:

```
… Files: modbus-0.4.4-linux-aarch64.zip, snmp-0.4.4-linux-aarch64.zip. Why:
repository index: its signature (.sig): HTTP 404. What came is kept: the same
update again goes on. Or put the files into /var/lib/wyrm/package-files (their
full names: wyrmd check --state). Missing for linux-aarch64: modbus snmp
```

An update shows the last 800 characters of this text: with many packages the
file names before them are cut off. The file of a package is
`<package>-<version>-<host>.zip`, or `<package>-<version>.zip` for a component
that runs on every host. The next step prints the full list.

1. Get the names. For the full list, and for an update by hand, ask the new
   binary, as the broker's user (`$D` is `data_dir`):
   ```bash
   mkdir /var/tmp/wyrm-copy && cp -a "$D/state" "$D/state.key" /var/tmp/wyrm-copy/
   <new>/wyrmd -c /etc/wyrm/wyrmd.json5 check --state /var/tmp/wyrm-copy
   rm -r /var/tmp/wyrm-copy
   ```
   It fetches what it can into `$D/package-files` and names the rest.
   `scheduler`, `dql` and `alarm` come with the release archive.
2. On a computer with internet access, take the files from the release
   `links-v…` that has these versions
   (`https://github.com/gencto/wyrm/releases`), and check them:
   ```bash
   R=https://github.com/gencto/wyrm/releases/download/links-v<date>
   curl -fLO "$R/SHA256SUMS"
   for f in modbus-0.4.4-linux-aarch64.zip snmp-0.4.4-linux-aarch64.zip; do curl -fLO "$R/$f"; done
   sha256sum -c --ignore-missing SHA256SUMS
   ```
3. Copy them to the broker's host. As root, with the broker's user as owner:
   ```bash
   install -d -m 0700 -o wyrm -g wyrm /var/lib/wyrm/package-files
   install -m 0600 -o wyrm -g wyrm *.zip /var/lib/wyrm/package-files/
   ```
4. Run the update again.

A link that is stopped needs its package for the update, too: it is moved like
the others, so that it can be started later. Only a stopped link whose driver
is in nothing does not hold up the update.

CAUTION: a broker of version 0.4.3 or older does not keep the `stop` of a link
that `wyrmd.json5` defines, so its update is refused as before
(`this version has no driver for these links`), and `remove` is refused for such
a link. Take the link's section out of `wyrmd.json5` and restart the broker,
then run the update. The demo link `mock` is the one official driver without a
package (seen on a Raspberry Pi 4, 0.4.3 to 0.5.0, 2027-01-02).

A file that a person put there is not taken for the project's by its name. A
link that needs serial ports, a TCP listener or directories starts without
them (`grants_waiting` of `sys/links/<id>/isolation` names them). Give them
with `sys/links/<id> ▸ Accept host grants`, once for each such link. Until then
a serial connection of the link answers `permission denied`, and the link lists
no serial ports. A link whose process ends soon after each start is named in
`sys/not_running`, with the grants it waits for (the `modbus`, `dnp3`, `dlms`,
`iec104` and `wmbus` packages of 0.5.0 end so without the grant of the serial
ports, #353: give the grants, or install a newer package).

A standby pair needs the files on **both** hosts: `package-files` is not
replicated, and each host checks its own update. Put them on the standby first,
as it is updated first.

A link runs from its package from then on. When the file replaces an older
installed version, each link of it gets a restore point, and a process that runs
is started again on the new version, as with an update by a person.

The broker removes a zip from `package-files` once its package is installed,
and a download that nobody went on with after seven days. Keep your copy of the
files: when the update is rolled back, by its trial or by you, or when you go
back to a backup of the older version, put them there again before the next
update. After the start `sys/not_running` names what still has no package; it
is empty when nothing is missing.

#### An update by hand, and in a container

Nothing checks the state before such an update, and no trial takes it back.

CAUTION: the first start of a version after 0.4.3 writes records into the
control plane that 0.4.3 cannot read. Without a backup there is no way back to
0.4.3.

CAUTION: a link whose package is missing does not run after the start.

1. Put the packages in place ("The packages of an update"). For a container see
   `deploy/docker/README.md`.
2. Stop the broker and copy `data_dir` whole (section 3, "Stopped broker").
3. Unpack the whole release archive over the old binary's directory: the
   binary and the app packages (`scheduler.zip`, `dql.zip`, `alarm.zip`) stay
   beside each other. For a container change the image tag.
4. Start the broker, and read `sys/not_running`.
5. To go back: stop the broker, put the copy of `data_dir` back in place of the
   new one, and start the old version. What was written since the copy is lost.

#### Without a releases index

There is no published index yet. Bring a signed archive:

1. Upload `wyrmd-<v>-<target>.tar.gz` in parts. `<target>` is the Rust
   target triple the running broker was built for: `wyrmd release-info`
   prints it (`armv7-unknown-linux-gnueabihf` on a 32-bit ARMv7 board,
   `arm-unknown-linux-musleabihf` on ARMv6; `packaging/wyrmd/README.md`
   lists all targets). An archive of another target is refused, but a
   Linux host takes the build of its architecture with the other C library
   (`aarch64-unknown-linux-musl` takes `aarch64-unknown-linux-gnu`, ADR 0055).
   `sys/backups/~act/restore_begin {size}`, then `restore_part {upload,
   offset, data}`.
2. Call `sys/~act/update {upload, release, signature, confirm_site}` with
   the text of `wyrmd-<v>.release.json` and of its `.sig` file.

#### A standby pair

The standby goes first. It runs no router, so the active carries the
order:

1. Set `updates.mode: "self"`, the same `updates.keys`, the layout and
   the unit on both hosts. Before the update from 0.4.3 put the link packages
   into `package-files` on both ("The packages of an update").
2. On the active, call `update {target: "standby", upload, release,
   signature, confirm_site}`. The standby fetches the archive from the
   active, checks the signature with its own keys, proves the binary and
   restarts on it. `sys/standby_update` shows `ordered <v>`, then
   `<v> trial`, then `<v> confirmed` (or `rolled_back` / `failed`), and
   `sys/standby_version` the version it runs.
3. When the standby is confirmed, call `update` for the active (the same
   arguments without `target`). It is refused while the standby runs
   another version or is not confirmed. `without_standby: true` updates
   the active alone when the standby is not connected.

While the active restarts, the standby waits up to 120 s. If the new
version does not come up in that time the standby, already on it, takes
over. A release that changes the replication protocol cannot be done this
way: stop the standby, update both hosts by hand, start the active first.

### Several sites

A site does not depend on its upstream: it keeps polling, recording and
alarming while the upstream is away, and the upstream catches up through the
history and alarm sinks (`next {after, max}`) when the link is back. A
restart of the upstream therefore costs the downstream nothing but a gap in
what the upstream saw live. The same holds the other way round: the upstream
shows the downstream site as not connected and serves everything else.

`downstream/<d>/connected` (and `upstream/<u>/connected` on the other side)
is true when queries reach the peer, not only when its broker token
`wy/<peer>/sys/broker` is there. After the token comes, the broker sends a
probe to the peer's `sys/signing_keys` (3 s timeout; 50 ms between probes,
doubled up to 5 s) and sets `connected` when a probe has an answer. A router
that has just connected has its token routed before queries to it are, so
the token alone can be true up to about 100 ms before any query answers
(`docs/backlog.md` §6). When the token goes, `connected` is false at once.

## 3. Back up and restore

Everything the broker owns is under `data_dir`. What cannot be regenerated:

| Path | What it is | Without it |
|---|---|---|
| `state/`, `state.key` | the control-plane WAL and the key of its HMAC chain | no links, ACL, peers, tokens, history settings; the WAL of a backup is refused with another `state.key` |
| `pki/` | the site CA and its key, the broker's certificates | every link, operator, downstream broker and process link needs a new certificate; upstreams must trust the new CA |
| `secrets.bin`, `secrets.key` | link secrets, store keys of every link, the keys of sealed peers | links lose their credentials; the sealed stores of links and runtime driver edits cannot be opened |
| `gateway/` | users, roles, the gateway's signing key | users gone; whoever holds `gateway.key` is an administrator, so the backup is as sensitive as `data_dir` |
| `flows/`, `flows.key` | flow definitions and their signing key | flows gone |
| `links/<id>/` | each link's certificate, token and private data (`data/`: runtime edits, portable stores) | the link starts from its registry parameters |
| `history/`, `storage/` | the historian's day files and index, broker storage | history and stored values gone |
| `audit/` | the audit journal | the record of who did what |
| `packages/`, `peers/`, `operators/` | installed link packages (and the previous version of an updated one), certificates issued for downstream brokers, operator certificates | reinstall, reissue |
| `update.json`, `update.guard`, `update.seen`, `links.seen`, `update.aside/` | the state of the broker's own update (ADR 0048 §2), when the guard ran last, the highest sequence of a releases index and of a links index read, and the control-plane directories a rollback replaced | a rollback of a confirmed update is not possible |
| `restore/<link>/` | restore points of links taken before a package update or a restore from a backup (docs/links.md §5a): link backups (`.wyrm-link`) sealed with a key derived from `secrets.key`, and their `.meta` | a rollback of an update restores no private data |

How to take a backup:
- **Online, from the broker itself (ADR 0048).** `sys/backups/~act/create
  {sections, passphrase}` makes a `.wyrm-backup` while the broker runs: the
  WALs as of one sequence number, the storage at one revision, each history
  file inside one read transaction, keys and secrets sealed with the
  passphrase. Read it with `download_part`, or let the broker write it into
  a file store with `send` (the host names the link and the folder in
  `backups.send_links`). One link goes with `sys/links/<id>/~act/backup`.
  The keys section and a passphrase need `backups.export_secrets: true` on
  the host; without it a backup holds no keys and its link secrets open
  only on a broker with this site's keys. Restore with
  `sys/backups/~act/restore_check` and `restore_apply`: `mode: add` works
  live; `mode: replace` restarts the broker once, is refused for a caller
  that comes through an upstream, and restores keys only with
  `export_secrets`, the passphrase and, for keys that differ from this
  broker's, `replace_keys`. Sections, limits and the restore of a link are
  in [backups.md](backups.md). This is the way for a broker that runs; the
  two ways below stay for a broker that does not start.
- **Stopped broker (simplest, consistent).** `systemctl stop wyrmd`, copy
  `data_dir` whole, keep its modes (`cp -a`, `tar --same-permissions`), start
  again. `wyrmd -c … verify` on the copy checks the WALs (CRC, HMAC chain,
  anchors) offline.
- **Running broker.** Take a filesystem snapshot (LVM, btrfs, ZFS, a cloud
  volume snapshot) and copy from the snapshot. The WALs are append-only and
  a torn last record is dropped at open; the redb files are transactional and
  a snapshot sees a committed state. A plain `cp` of a running `data_dir`
  may copy a redb file in the middle of a write: do not restore from such a
  copy without `verify` and a look at the history.
- The backup holds the site's keys: encrypt it and keep it where only the
  broker's administrators can read it.

How to restore:
1. Stop the broker; move the damaged `data_dir` aside.
2. Copy the backup to the configured `data_dir`, owner the broker's user,
   mode 0700 for the directory and the key files.
3. `wyrmd -c … verify`. With `state_anchor_dir` set (the WAL head anchors on
   another medium), a backup older than the anchors is refused at start as a
   rolled-back WAL, which is what the anchors are for; if the older state is
   what you want, run `wyrmd -c … init-anchors` once, with the broker
   stopped, on a store you trust.
4. Start the broker. Links that were installed after the backup are not in
   the registry and do not come back: the links re-declare only what the
   registry starts. Runtime driver edits made after the backup are gone with
   `links/<id>/data`.

What a backup does not replace: a second host that holds the same keys and
follows the WAL while the first one runs. That is option 3 of ADR 0036, the
warm standby: see "Warm standby" in section 2.

### Official links offline

`packages: { repository: "official" }` (ADR 0043, docs/links.md §12a) makes
the broker fetch the official index from github.com at each start and
rebuild, and then every hour. A released broker does so without the setting (ADR 0083: its
links are packages); `packages: { repository: "" }` turns it off, and
packages then come from files. A broker that cannot reach github.com logs
`repository index: …` and starts as usual. For a site without internet
access, mirror one release on a host that the broker reaches:

1. On a computer with internet access, download all assets of one release
   `links-v…` (the zips, `official.json`, `SHA256SUMS`):
   `gh release download links-v… --repo gencto/wyrm --dir mirror`.
2. Check the files: `(cd mirror && sha256sum -c SHA256SUMS)`.
3. Write an index with relative URLs:
   `wyr repo index --manifest mirror/official.json --zips mirror --out mirror/index.json`.
4. Sign the index, so that brokers fetch from it by themselves too (a link
   or an app whose package is missing, an update). Make a key once with
   `wyrmd release keygen` and put its public key into `updates.keys` of each
   broker. Then:
   `WYRMD_RELEASE_KEY=<seed> wyrmd release sign --links-index --new mirror/index.json`.
   It writes `mirror/index.json.sig`. For the next mirror keep both files and
   sign with `--from <old index.json> --key <public key>` in place of `--new`:
   the index gets the next sequence, and a package never a lower version. Without it the mirror serves *Install
   Link ▸ from Repository* only.
5. Copy `mirror/` to a web server on the plant network. Serve it over HTTPS,
   or over HTTP on the broker host itself (plain HTTP only to loopback).
6. Set `packages: { repository: "https://<mirror>/index.json" }` and restart
   the broker.
7. An install of a link that needs serial ports, a TCP listener or directories
   asks for *Accept Requested Rights*. A mirror is not the official index, so a
   link that the broker brought by itself waits for `sys/links/<id> ▸ Accept
   host grants` (ADR 0085).

The broker checks every zip against the SHA-256 of the mirror's index, as
it does for the official one.

## 4. Checks

- `wyrmd -c … check`: the configuration parses and validates, with the params
  of its links as a start checks them (a secret among them); exit code 1
  otherwise. A connection, device or point whose params are wrong, a link that
  would not start, a driver that is nowhere, or a link or app whose package is
  not here does not stop the broker: it is a line `warning: …`, exit code 0. Run
  it before a restart with a changed file. With
  `--state <dir>` it also opens every control-plane store of a copy of a
  `data_dir` with this binary (what a broker does with a newer version
  before it updates to it), and fetches missing packages: one that stays
  missing, or a link that is not stopped and whose driver is nowhere, is an
  error there (exit code 1). It never opens the stores of the live
  `data_dir`.
- `wyrmd release-info`: what this binary is (version, target, the SCHEMA
  of each store, the replication protocol).
- `wyrmd -c … verify`: every control-plane store offline (broker stopped).
- Running: `wy/<site>/sys/uptime`, `links_total`, `links_connected`,
  `quarantined`, `acl_denied`, `cpu`, `memory`, `disk_free`, `data_size`
  (`wyr list wy/<site>/sys`), `sys/links/<id>/state` per link,
  `sys/not_running` (links and apps that should run and have no package or
  driver, and process links that end soon after each start, one a line with
  what to do; empty: none),
  `sys/history/disk_space_remaining`; per flow `dataflows/<id>` (`~val`:
  `state` and the counters `stats.samples_in`, `dropped`, `commands.error`,
  ADR 0045, [flow-blocks.md](flow-blocks.md)). The liveliness token
  `wy/<site>/sys/broker` is what links and peers watch; a monitor can watch
  it too (`wyr sub`).
- `sys/~act/get_log` and per-link `get_log` hold the recent log ring; the
  level is `sys/log_level` (`RUST_LOG` at start).
