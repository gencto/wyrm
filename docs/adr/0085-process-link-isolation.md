# ADR 0085 — A process link reaches only its own files

- **Status:** accepted · 2026-12-29. Steps 1 to 4 of the build plan are built (see "Differences of the build"); steps 5 to 7 are open.
- **Asked by:** the owner, 2026-12-28: process links must be separated from the broker and from each other. Open since the security review of 2026-10-31 as ADM-1 (ADR 0031).
- **Touches:** ADR 0006 (process links), ADR 0011, 0012 and 0043 (packages, rights asked at install, official links), ADR 0027 (file stores), ADR 0048 (package updates), ADR 0051 (board images), ADR 0083 (links are packages).

File and line references are to commit 24bce645, before the build.

## Context

### How a process link starts today

1. `Control::proc_spec` (`crates/wyrm-admin/src/control/runtime.rs:331`) makes
   the command: the package's entry `data_dir/packages/<name>/<version>/<entry>`
   (line 352), or `wyrmd link <driver>` for a driver of the build (line 355).
2. `monitor` (`crates/wyrm-admin/src/supervisor.rs:241-257`) clears the
   environment, passes six variables of its own (`INHERITED_ENV`, line 229) and
   the link's `WYRM_*`, closes stdin, pipes stdout and stderr, and spawns. It
   sets no user, no working directory and no restriction.
3. The link's own code then sets the resource limits and `no_new_privs`
   (`crates/wyrm-link-sdk/src/limits.rs`). A package that does not use our SDK
   can leave that out.

What a link needs:

| What | Access |
|---|---|
| its package directory | read, execute |
| `data_dir/links/<id>/token`, `link.pem`, `link.key` | read |
| `data_dir/pki/ca.pem` | read |
| `data_dir/links/<id>/data` | read, write |
| the broker's `tls/` endpoint on loopback, and its devices over the network | connect |
| host name lookup, CA certificates, time zones | read |
| `/proc/self` (our SDK checks its threads there, `limits.rs:121`, and stops if it cannot) | read |
| for some links: serial ports, a listening TCP port, a directory of files | see "Grants" |

### What else it can reach

The link runs as the broker's OS user, so file permissions do not separate
them. With the unit of `docs/operations.md` §2 that is:

- **Read, in `data_dir`:** `pki/ca.key` and the broker's own keys in `pki/`;
  `secrets.key` with `secrets.bin` (all device passwords and signing keys);
  `state.key` and `state/`; `flows.key` and `flows/`; `audit/`; `gateway/`;
  `operators/`; `links/*/` of every other link; `history/`, `storage/`,
  `backups/`.
- **Read, outside it:** `wyrmd.json5` and the files it names: the gateway's TLS
  key, `client_secret_file`, `bind_password_file`, `setup_file`,
  `state_anchor_dir`.
- **Write:** all of `data_dir`, so also `packages/` (the programs of other
  links), `packages/.wasm` (components the broker loads into itself) and
  `package-files/`; and `/opt/wyrm/versions` where the broker updates itself.
  The guard's signature check (ADR 0048) covers the last one at a start.
- **Processes:** the broker and the other links, as far as the kernel lets one
  user's processes act on each other.

The mTLS identity and the router's ACL (ADR 0006) do not help here: none of
this goes through the router.

### What a WASM link already has

A WASM link runs in the broker's process, but it has no files, no processes
and no devices: its only imports are the ones of its world, and its network is
a list of addresses and ports that a person confirmed (ADR 0012, 0023). That is
stronger than anything below. Where a link has both forms, prefer WASM.

A driver compiled into the broker (`agent`, everything in a board image) has no
isolation at all: it is the broker. This ADR does not change that.

## Options

"Unprivileged" means: works for a broker that runs as `wyrm` with
`NoNewPrivileges=yes`.

| Option | Unprivileged | Needs | Stops | Does not stop | Cost |
|---|---|---|---|---|---|
| **Landlock** | yes | Linux 5.13 or later, built in and active | file reads and writes outside a list; ptrace and `/proc/<pid>/mem` of the broker and of other links; from 6.2 truncation; from 6.12 signals and abstract sockets | changes of mode, owner and times of a file; network by address | small: one crate, a launcher |
| **User + mount namespace** | yes, where the system allows it | `CONFIG_USER_NS`; refused by Docker's default profile and restricted by AppArmor on Ubuntu since 24.04 | hides directories entirely; ptrace of the broker | signals | medium: mounts, a uid map, more ways to fail |
| **seccomp** | yes | `CONFIG_SECCOMP_FILTER` | whole system calls | cannot see paths, so it cannot tell `ca.key` from the link's own file | medium; the crate `seccompiler` has no 32-bit ARM |
| **One uid per link, by a privileged helper** | no: a helper with `CAP_SETUID`, `CAP_SETGID`, `CAP_CHOWN` | root at install, a pool of uids | files, ptrace and signals, on every kernel | network | high: a second service on each platform, ownership in backups and restores; a mistake in the helper is worth root |
| **systemd: a unit per link, `systemd-run`, `DynamicUser=`** | no: `wyrm` needs a polkit rule to start units | systemd | as above, and more | network, unless configured | high; does nothing for Docker and OpenWrt, so a second way is needed anyway |
| **A container per link (`mode: external`)** | yes, exists today | Docker | everything the container stops | | the operator runs one container per link |
| **Nothing** | | | | | none |

`PR_SET_NO_NEW_PRIVS` is a condition of Landlock and of seccomp, not an option
of its own. A **non-dumpable broker** (`PR_SET_DUMPABLE` 0) closes the broker's
memory to its own user on every kernel, for one line of code. Both are taken.

### Landlock per kernel

Read in the kernel sources (`security/landlock/syscalls.c` of each tag):

| ABI | Since | Adds |
|---|---|---|
| 1 | 5.13 | files and directories; ptrace only inside the own domain |
| 2 | 5.19 | rename and link between directories (`REFER`) |
| 3 | 6.2 | truncation |
| 4 | 6.7 | TCP bind and connect, by port |
| 5 | 6.10 | `ioctl` of devices |
| 6 | 6.12 | signals and abstract UNIX sockets |
| 7, 8 | 6.15, 7.0 | audit messages; all threads at once |
| 9 | 7.1 | UNIX sockets by path |
| 10, 11 | 7.2, 7.3 | UDP by port; `no_new_privs` in the same call |

No ABI covers `chmod`, `chown`, `utime` or extended attributes.

### What our platforms have

| Platform | Kernel | Landlock | Source |
|---|---|---|---|
| Ubuntu 26.10, Raspberry Pi 4 (arm64) | 7.3 | built in and active: ABI 11 | `config` in the published packages `linux-buildinfo-7.3.0-{1003,1004,1009}-raspi`: `CONFIG_LSM="landlock,yama,integrity,apparmor"` |
| Ubuntu 26.04, Raspberry Pi (arm64) | 7.0 | active: ABI 8 | the same package, `7.0.0-{1009,1024}` |
| Ubuntu 24.04, 26.04, generic (all architectures) | 6.8, 7.0 | active: ABI 4, 8 | `debian.master/config/annotations`; the packages were not opened |
| Raspberry Pi OS | 6.12, 6.18 | **not built** | `bcm2711_defconfig` names no Landlock; user namespaces are on |
| OpenWrt 24.10, 25.12 (board images) | 6.6, 6.12 | **not built** (`CONFIG_SECURITY` is off); the ImageBuilder takes the kernel as published | `target/linux/generic/config-6.6`, `config-6.12`; user namespaces and seccomp are on by default (`config/Config-kernel.in`) |
| Docker, amd64, arm64, arm/v7 | the host's | the host's; Docker's default profile allows the calls in 23.0.0 and not in 20.10.10 | `profiles/seccomp/default.json` of those tags |
| 32-bit ARM boards | the vendor's | not known; ask the board | |
| macOS | | none (development only) | |

A scratch image needs nothing for it: the calls go to the kernel, no library
or tool is used.

## Decision

**Landlock is the mechanism. The broker applies it to every process link before
the link's program starts. Where the kernel has none, the link runs as before,
and the tree, the log and `wyrmd check` say so. `link_isolation.mode:
"required"` turns that into a refusal.**

### 1. A launcher, not code between fork and exec

Between `fork` and `exec` of a program with threads only async-signal-safe
calls are allowed: no allocation, no locks. Opening paths and building rules
there would need prepared descriptors and `unsafe`, which the workspace denies
(`Cargo.toml:220`; `wyrm-admin`, `wyrmd` and the SDK forbid it).

So the supervisor starts **its own binary**, `wyrmd link-exec`, and that
process becomes the link:

1. `crates/wyrmd/src/cli.rs` handles `link-exec` first, before logs, the
   runtime and any thread. It reads the policy from one environment variable
   (`WYRM_ISOLATION`, JSON: paths and an ABI, no secret).
2. It sets the resource limits and `no_new_privs`. They now hold for every
   package, also one without our SDK. The SDK keeps its own check.
3. It makes the working directory `links/<id>/data`, builds the rules and
   restricts itself with the crate `landlock` (safe code; 0.4.8 knows ABI 10).
4. It calls `exec` (`std::os::unix::process::CommandExt`, safe) on the link's
   program, without `WYRM_ISOLATION`.

The process id and the parent stay the same, so `WYRM_PARENT_PID`, the stop
signal, the log pipes and the back-off work as they do now. The restriction is
inherited by everything the link starts and cannot be lifted.

On Linux the supervisor starts `/proc/self/exe`, not a path: that stays the
program that runs, also when an operator has already replaced the file for the
next start. An old broker's policy therefore never meets a new launcher.

**The crate must not downgrade silently.** By default it drops what the kernel
lacks. The broker asks the kernel once at its start: `wyrmd link-exec --probe`
restricts itself and reads `RestrictionStatus.landlock` (a `LandlockStatus`,
public in 0.4.8), so no system call of our own is needed. The enforced ABI is the
lowest of three: the kernel's, the crate's, and the highest the policy uses (9).
The launcher demands exactly that one (`CompatLevel::HardRequirement`).

If a kernel that has Landlock refuses a rule, the launcher ends with code 78 and
the link does not start, in every mode except `off`. The supervisor does not try
again after a 78 (today every exit counts as a crash and backs off,
`supervisor.rs:293-308`): the link is `failed` at once, with the launcher's line
in its log. The state an operator reads comes from the probe, never from the
link's output.

The crate tells two reasons apart: `NotEnabled` (built, but not in the active
list; `lsm=` of the kernel command line) and `NotImplemented` (everything else:
not built, or refused by a container's profile). The texts say no more than that.

### 2. What every process link gets

Rules only allow. What is not in this list is refused.

| Path | Rights |
|---|---|
| `packages/<name>/<version>/` (or the `wyrmd` binary for `wyrmd link <driver>`) | read, execute |
| `links/<id>/` | read |
| `links/<id>/data/`, `links/<id>/tmp/` | read, write, make and remove files and directories, rename (`REFER`), truncate; no execute, no symlink, FIFO, socket or device node |
| `/usr`, `/lib`, `/lib64`, `/bin` | read, execute (a package may be dynamically linked) |
| `/etc/ssl`, `/etc/pki`, `/etc/ca-certificates`, `/etc/localtime`, `/etc/hosts`, `/etc/nsswitch.conf`, `/etc/gai.conf`, `/etc/services`, `/etc/passwd`, `/etc/group`, `/etc/ld.so.cache` | read |
| `/etc/resolv.conf` | read; see below |
| `/proc`, `/sys/devices/system/cpu`, `/sys/fs/cgroup`, `/sys/class/net` | read |
| `/dev/null`, `/dev/zero`, `/dev/urandom`, `/dev/random` | read; `/dev/null` also write |

A path of the host that is missing is skipped. A path of `data_dir` that is
missing is an error.

Notes the implementer needs:

- **A rule holds the file (inode), not its name.** A file that is replaced by a
  rename is a new file without a rule. Therefore the rules name directories
  wherever the broker replaces files. The certificate is renewed by a rename
  inside `links/<id>/`, and the directory's rule covers the new one.
- **`ca.pem` lies beside `ca.key`.** The broker writes a copy to
  `links/<id>/ca.pem` at each start of the link, and `WYRM_CA` names the copy.
  No link gets a rule for `pki/`.
- **`/etc/resolv.conf`.** If it is a symbolic link out of `/etc` (systemd:
  `/run/systemd/resolve/`), the target's directory gets the rule. If it is a
  plain file in `/etc`, or the target's directory is a broad one (`/`, `/etc`,
  `/run`, `/tmp`, `/var`), the file gets it, and the broker compares its inode
  every 30 s and restarts the process links when it changed. All of `/etc`
  cannot be given: `/etc/wyrm` is there, and rules cannot subtract.
- **The finished policy is checked for overlap.** No rule of any kind (this list,
  a grant, `extra`) may contain a protected place: `data_dir` outside the link's
  own directories and its package, `wyrmd.json5`, a key or secret file it names,
  `state_anchor_dir`, the update prefix. The program file for
  `wyrmd link <driver>` is the one exception, as a single file. A `data_dir` below
  `/usr`, for example, would be open to every link. On a conflict the
  rules are still applied, but the level is `none` with both paths as the reason,
  `check` names them, and `required` refuses the link.
- **`/proc` stays readable.** What is sensitive in `/proc/<pid>` (memory,
  environment, open files) needs ptrace rights, and Landlock denies those for
  every process outside the link's own domain. The broker also makes itself
  non-dumpable at its start.
- **All paths are absolute.** `data_dir` may be `./data`; it is resolved
  before the policy is made.
- `TMPDIR` is `links/<id>/tmp`. The broker empties it at each start with
  `wyrm_secret::nofollow::remove_any`, since the link controls what is in it.
  Backups hold `data`, so temporary files do not belong there.
- From ABI 6 signals and abstract sockets are limited to the link's own domain.
  The broker can still stop the link. From ABI 9 sockets by path are refused.

### 3. Three levels, one switch

`sys/links/<id>/isolation` is an enum on every process link:

| Value | Means |
|---|---|
| `confined` | ABI 6 or later: files, truncation, processes, signals |
| `files` | ABI 3 to 5: as above without signals and abstract sockets; the TCP bind rule (`listen`) holds from ABI 4 |
| `partial` | ABI 1 or 2: reads and writes are limited; a file can still be cut to zero length. With ABI 1 a rename from one directory to another fails, also inside `data` |
| `none` | the kernel offers nothing, the policy overlaps a protected place, or `mode: "off"` |

The node's attributes say the enforced ABI, the reason for a lower level and the grants
of the link. `sys/link_isolation` has the value of the host. Embedded links and
external links have no such node: `mode` already says what they are.

```json5
link_isolation: {
  mode: "best_effort",          // default | "required" | "off"
  extra: { plc: ["/srv/plc"] }, // more directories (read, write) for one link
},
```

| Mode | `confined`, `files` | `partial`, `none` |
|---|---|---|
| `best_effort` | enforced | the link runs with what there is; one warning at the broker's start, the state in the tree |
| `required` | enforced | the broker does not spawn the link; its state is `failed` with the reason; the broker and its other links run |
| `off` | not applied | not applied |

The default is `best_effort`. A broker always starts, on every kernel, and an
update to this version stops no link on a board without Landlock. `required`
is for a site that would rather lose a link than run it open.

The section is in `wyrmd.json5` only. No action changes it: a person with
`config` in the tree must not be able to switch the isolation off.

`wyrmd check` prints one line, and one per link that asks for something the
host cannot give:

```
link isolation: confined (Landlock ABI 9 enforced, the kernel has 11)
link isolation: none: this kernel or container offers no Landlock; process links run as the broker's user
link isolation: none: Landlock is built in but not active; add it to lsm= on the kernel command line
```

With `mode: "required"` and too low a level, `check` ends with an error.
`check --state` of a self-update (ADR 0048) prints the line and does not refuse.

### 4. Grants: what a link needs beyond its own directory

The manifest `wyrm-link.json` gets one optional field for process packages:

```json
"host": { "serial_ports": true, "listen": true, "paths_param": "allowed_roots" }
```

It is not part of `capabilities`: that field marks a portable app and becomes
parameters of the link (`crates/wyrm-link-sdk/src/package.rs`).

A grant is a class, not a port or a device name. Serial ports, listeners and
connections are added later, inside the link's own tree, where the broker does
not see them.

| Grant | Gives | Official links that ask |
|---|---|---|
| `serial_ports` | `/dev`: read, write, `ioctl`; nothing made or removed | modbus, mbus, wmbus, dlms, dnp3, iec104 |
| `listen` | binding a TCP port, any (without it refused from ABI 4) | modbus, opcua, dnp3, iec104, dlms |
| `paths_param` | read and write below the directories in that parameter of the link | localfs |
| none | the list of §2 | all others |

- **Serial is all of `/dev`,** because an adapter that is plugged in again is a
  new inode. File permissions still decide what the user `wyrm` may open: in
  practice the group `dialout`. `/dev/shm` is below `/dev` too, so two links that
  both have `serial_ports` can reach each other's files there; ours put none there.
  The links' own check of port names
  (`links/modbus/src/lib.rs`, `serial_path_ok`) stays.
- **CAN needs no grant.** SocketCAN is a socket, and Landlock has no rule for
  it. The manifest names only what is enforced. The same is true for UDP:
  KNX, BACnet, LoRaWAN and SNMP traps work without a grant.
- **localfs.** The broker reads `allowed_roots` from the link's parameters
  (`links/localfs/src/lib.rs:340`; only `config` on `sys/links` edits it). A
  change restarts the link. A root that overlaps `data_dir`, the directory of
  `wyrmd.json5`, the update prefix, `state_anchor_dir` or a key file named in
  the configuration is refused with its path, in both directions. A root that
  does not exist yet gets no rule: the node says so, and the link must be
  restarted after the directory is made or a disk is mounted there. So
  `create_root` works below an allowed root and no longer makes the allowed root
  itself.
- **Certificates.** No link of ours reads a certificate by path: `ca_pem`,
  `cert_pem` and the keys are values of parameters and secrets. No grant.

**A grant belongs to a link,** as the `requester` grants do, not to the package.
The registry keeps it with the link.

**Who confirms.** The install already refuses a package that asks for rights
and lists them, until the person repeats it with `accept: true` (WASM-1;
`crates/wyrm-admin/src/control/install.rs:469-490`). The host grants join that
list: `… asks for: serial ports of this host; binding a TCP port`. An update that
asks for more than a link has needs `accept` again (ADR 0048).

| Case | Grants of the link |
|---|---|
| New link by an install from a zip, URL, Git or repository | what `host` asks for, after `accept` |
| Another link with `install {driver}` on a package that is installed | the same question again, with all that a new link of the package gets (ADR 0087) |
| Official package, no person present: a link that ADR 0083 moves, a link of `wyrmd.json5` | what `links/official.json`, compiled into the broker, lists for it |
| `wyrmd link <driver>`: a driver of the build in process mode, no package | the same list, by driver |
| Seed package of an image | what `host` asks for: the person who made the image chose it. The same person answers for the params of a component in which an address is a grant (ADR 0086) |
| A package without `host` | none; `link_isolation.extra` is the way out for directories |
| **A process link that is there when this version first starts** | what `links/official.json` lists for its package name or driver, given once and written to the audit journal; any other package: none |

The last row goes by the name alone. That gives nothing new: the link ran without
any limit until then. It is needed because the packages installed before have no
`host` in their manifest, and a Modbus RTU link must not stop at the update.

**After that, "official" is never the name alone.** ADR 0043 §5 has the rule for
the repository: the configured repository is the official index, and the
compiled-in manifest lists the name, the form and the version. The bytes are
checked against the index's SHA-256. Package files need a rule of their own:

- a file beside the broker's binary counts as official: who can write there can
  replace the broker;
- a file in `data_dir/package-files` counts as official when the broker fetched it
  from the official index itself (the registry keeps its SHA-256). One that a
  person put there gets the list of §2 only; the link says which grants wait, and
  the action `accept_grants` on `sys/links/<id>` (`config`, audited) gives them.
  This is the price of an installation without internet;
- a mirror is not the official index, so its packages need `accept`.

Every start writes the level to the log. Every change of the grants is in the
audit journal.

### 5. What this does not stop

- **Changes of mode, owner and times** of files of the same user. Landlock has
  no rule for them. A link cannot read a key, but it could make a file of the
  broker unreadable. The broker sets its private directories back to 0700 when
  it uses them. Step 6 of the plan closes this on 64-bit.
- **The network.** The rules know ports, not addresses, and a link must reach
  its devices. This ADR does not change what a link can ask the broker for.
- **Load.** A link can still use processor time and, within its limits, memory.
  That is for cgroups.
- **A fault in the kernel,** which all links and the broker share.

## Cost

| | Expected | Known from |
|---|---|---|
| Code | about 600 lines and tests; one crate (`landlock`, with `enumflags2`) | estimate |
| Start of a link | one more `exec` of `wyrmd` and about 30 rules | to measure |
| Memory | a few KiB of kernel memory per link; the launcher is replaced by the link | to measure |
| Running link | a check at each file open; none for sockets and open files | to measure |

## Build plan

Each step is one change that can be merged.

**Step 1. The launcher, without a restriction.**
`crates/wyrmd/src/cli.rs` (`link-exec`, `--probe`), a new `crates/wyrmd/src/cli/link_exec.rs`,
`crates/wyrm-admin/src/supervisor.rs` (`ProcSpec` carries the policy and the
launcher), `crates/wyrm-link-sdk/src/limits.rs` (the launcher calls
`Limits::apply`), `crates/wyrmd/src/daemon.rs` (non-dumpable). Nothing the
broker does may read its own `/proc/self/environ` or `/proc/self/io` after that;
today it reads `status` only (`sys_values.rs:347`).
*Tests:* the limits and `no_new_privs` hold in a program that is not ours
(`/bin/sh`); the pid the supervisor holds is the link's; `stop_sends_sigterm`
and `crash_loop_gives_up` unchanged; a child has no descriptor above 2.

**Step 2. The base policy.**
A new `crates/wyrm-admin/src/isolation.rs` (levels as a `name_enum!`, the
policy from a `LinkDef`), `crates/wyrm-admin/src/control/runtime.rs`
(`proc_spec`, `links/<id>/ca.pem`, `TMPDIR`, absolute paths),
`crates/wyrm-admin/src/control/link_keys.rs` (`tmp`), `Cargo.toml`.
*Tests, on Linux in CI (`cargo test -p wyrmd`, new `crates/wyrmd/tests/e2e_isolation.rs`):*
a small probe binary, installed as a process package in a real broker, tries
and reports:

- read `secrets.key`, `pki/ca.key`, `state.key`, `wyrmd.json5` and the token and
  data of a second link: refused;
- write to `packages/`, to `packages/.wasm` and to the second link's `data`: refused;
- make a symbolic link in its own `data`: refused;
- open the memory of the broker and of the second link: refused;
- read its token and certificate, write, rename and truncate in its `data`,
  look up a host name, connect to the broker and say `hello`: works;
- the overlap: a `data_dir` below a directory of §2 gives `none`, not `confined`;
- **the control:** the same binary with `mode: "off"` reads `secrets.key`. Without
  it a broken probe would pass the test.

In CI a missing Landlock fails the job (`WYRM_TEST_REQUIRE_LANDLOCK=1`); on a
developer's machine the tests say that they were skipped. The job prints
`/sys/kernel/security/lsm` and the ABI. That GitHub's runner has Landlock active
is expected, not checked. qemu-user does not stand in for a kernel, so the
armv7 job does not run them.

Also: a certificate renewed while the link runs is used at its next connection;
a package built before this version starts and serves.

**Step 3. The switch and the state.**
`crates/wyrmd/src/config.rs`, `crates/wyrm-admin/src/control/declare.rs`
(`isolation`), `sys_values.rs`, `cli.rs` (`check`), `docs/operations.md`,
`docs/security/threats.md` (T8), `docs/adr/0031-*` (ADM-1). `spec/` names no
nodes below `sys/links/<id>`, so no fixture changes.
*Tests:* the table of modes with a pretended probe result; `required` holds
one link and not the broker; no action changes the mode.

**Step 4. Grants.**
`crates/wyrm-link-sdk/src/package.rs` (`Manifest::host`), `official.rs`,
`links/official.json`, `crates/wyrm-packages/src/def.rs`, the registry (a new
schema number), `install.rs`, the update path, `providers.rs`, `seed.rs`,
`tools/wyr` (`link pack`, `repo check`), each `links/*/Cargo.toml` that asks,
`docs/links.md`. The list reaches a person as the text of the refused install, as
for network rights today; how Studio shows it is to be looked at.
*Tests:* a registry of the version before, with a serial Modbus package, keeps its
port after the update; a zip that is only called `modbus` gets no grant without
`accept`; a file put into `package-files` by hand waits for `accept_grants`;
install without `accept` lists the grants and installs nothing; an
update that asks for more; a moved link gets the manifest's grants; a root that
overlaps `data_dir` is refused; every official link that opens a serial port or
a TCP listener asks for it (a test over the sources, as
`official_manifest_matches_the_workspace`); a pseudo-terminal opens only with
`serial_ports`.

"Official links offline" in `docs/operations.md` gets the `accept_grants` step.

Steps 2 to 4 are released together: without step 4, serial links and localfs
would stop.

**Step 5. Measure on a board** (Raspberry Pi 4 with Ubuntu 26.10; one armv7
board; one container on each):

- the level each host reports, and `wyrmd check`;
- start of 1 and of 16 process links, before and after;
- a Modbus RTU adapter unplugged and plugged in again;
- a poll of 1000 points: processor time before and after;
- a DHCP change of `resolv.conf`, then a device by host name;
- a self-update and a rollback with process links running.

**Step 6. Later, optional: seccomp** for what Landlock leaves (changes of mode,
owner, times and attributes by path; namespaces, `ptrace`, `bpf`, keyrings),
in the same launcher with `seccompiler`, on x86-64 and arm64. `localfs` sets a
mode by path today (`links/localfs/src/lib.rs:503`) and must use the open file.

**Step 7. Later: namespaces for kernels without Landlock** (OpenWrt, Raspberry
Pi OS) as a second way of the same launcher: a user and a mount namespace in
which `data_dir`, `/etc/wyrm` and the update prefix are covered and only the
link's own directories are put back. Two traps: a non-dumpable process cannot
write its own uid map, so this belongs after the `exec` of the launcher; and a
pid namespace would break `WYRM_PARENT_PID`, so none is used.

### What changes for an existing installation

- A package of a third party that reads files outside its own directory gets
  "permission denied". The operator adds the directory to
  `link_isolation.extra`, or asks the author for the grant.

- The working directory of a link was the broker's; it is now its `data`.
- A symbolic link that an operator made inside `links/<id>/data` leads nowhere
  unless its target is granted.
- An official link that exists keeps working: it gets its grants at the first start.
- An installed package of a third party gets none. Its serial port or TCP listener
  stops until there is a version with `host`.
- `localfs` as a process package needs a restart after a disk is mounted, and
  `create_root` no longer makes an allowed root that is missing.
- An installation whose `data_dir` or configuration lies below `/usr` or another
  directory of §2 shows `none` until it is moved.
- A broker older than this one refuses a package with `host` (unknown fields
  are refused) and a configuration with `link_isolation`. Official packages that
  ask raise `min_broker`; for a downgrade take the section out first.

## Differences of the build

What the code does otherwise than the plan above, and why.

- **The supervisor sets the working directory**, not the launcher: one place for
  every way a link is started.
- **`mode: "off"` still starts a link through the launcher.** The resource limits,
  `no_new_privs`, the working directory and `TMPDIR` are then the same in every
  mode, and only the rules are missing.
- **`/etc/hosts` is watched** like `/etc/resolv.conf`: its rule holds one file, too.
- **`serial_ports` also reads `/sys/class/tty` and `/sys/devices`.** Links list the ports
  of the host with their adapters from there.
- **A directory of a link's parameter that overlaps a protected place gets no
  rule**, and the node names it in `left_out`; installs, edits and restores refuse
  it before. Only `extra` and the base list lead to the level `none`: there the
  rule is given, as §2 says.
- **What the broker fetched from the official index is marked by a file**
  (`<zip>.official` with the SHA-256) beside the zip, not in the registry. The check
  of a self-update fetches packages in another process, for a registry that is not
  there yet.
- **A driver of the build in process mode has what the list of the broker names,
  at each start.** The registry's record counts for package links only.
- **A restore asks, too.** The plan names installs and updates. The parameters of a
  backup are not written by the person who restores it, so each directory is shown
  by its path, for one link and for a whole broker. The words are computed from
  what the next start will enforce.
- **`host` of a link's record gives nothing by itself.** A package link has what its
  record and its package's manifest both name; a driver of the build has the list; a
  link that moves onto a package starts from nothing.
- **A restored registry is not believed.** Before it is in place, every package record
  in it loses `official`, and every link's `host` is cut to what the versions of its
  package ask for. A link that needs more waits for `accept_grants`, or for a package
  file of the project. The restore shows all that a later start or rollback can give.
- **`packages` alone brings no version with other files.** The registry stays then, and
  its record of a version is of the files that are here. Restore `control` with it, or
  install the package.
- **A directory that does not answer** (a mount without its server) is left out after 2 s
  and named in `left_out`. The preparation of a start has 60 s, and a stop does not wait
  for it longer than for a process.
- **Each start notes the files its rules hold**, and the watcher compares each link with
  its own. It takes a link as an update or a restore does, so only one of them stops and
  starts it.
- **A link leads a process group.** What it started ends with it, when it is stopped and
  when it ends by itself. A program that makes a session of its own is not in the group.
- **The files of a removed link or package** leave their place in the step that removes
  the entry (into `data_dir/.trash`), and are deleted there later. The rights go first.
- **A person who installs an official package from the repository still confirms**
  what it asks for, as the first row of the table says.
- **An official package that a file replaces while nobody is there** gives its
  links what the list names for the new version.
- **`min_broker` is not raised yet.** The version that has `host` is not released
  and has no number. A test in `wyrm-packages` fails from version 0.4.4 on until
  the packages with `host` name it.
- **Steps 2 and 4 were built in the other order**, so that no commit takes a serial
  port away.

## Not done here

- **Board images.** Their kernel has no Landlock, and their links are compiled
  in, so they have no isolation as links. A package installed later runs with
  `none` until step 7.
- **Built-in drivers.** They are the broker's process.
- **External links.** The operator separates them: one container
  (`genctouk/wyrm-link-<name>`) or one systemd unit per link. That is the
  stronger choice for a link that is not trusted, and it exists today.
- **One user per link.** It would work on every kernel, but needs a privileged
  service beside the broker on every platform.
- **Network rules and cgroups.**
- **Signed packages** (owner decision 2026-10-22).

*If wrong:* `link_isolation.mode: "off"` gives today's behaviour at the next
start. The launcher, the grants in the registry and the state node stay useful
for any other mechanism: only `isolation.rs` and the launcher know the word
Landlock.

## Decided

The owner answered the open questions on 2026-12-29:

1. The default mode is `best_effort`.
2. An official package gets its grants without a question when ADR 0083 moves a
   link, and a link that exists gets them once at the update.
3. `serial_ports` gives all of `/dev` that the broker's user may open.
4. Namespaces for kernels without Landlock (step 7) come before board images
   install links as packages, and not before that is planned.
5. ADR 0083 did not wait for this one.
