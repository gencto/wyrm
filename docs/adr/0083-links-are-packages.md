# ADR 0083 — A released broker carries no links

- **Status:** accepted, built for the release and the Docker images; board images keep their build (see "Not done here") · 2026-12-28
- **Asked by:** the owner, 2026-12-28: how a new link joins the broker without making it bigger; all links leave the broker; each protocol is a package of its own.
- **Touches:** ADR 0073 (what a build carries; this replaces its decision that the release is `full`), ADR 0011, 0012 and 0043 (packages, official links), ADR 0022, 0025 and 0034 (scheduler, DQL, alarm), ADR 0048 (the broker's update), ADR 0074 (platform links).

## Context

ADR 0073 let a build choose its links, but the release still had all of them:
104 MB, of which about 40 MB were links, and every new link added to every
broker. A package was the second way to run a link, not the way.

## Decision

**A link is a package.** The released `wyrmd` is built with
`--no-default-features --features release`: the core and `agent`. A new link
adds nothing to it. The tests and the development build keep `full`.

`agent` stays built in. Its key is trusted by every link of the site (ADR
0033), so it is part of the broker's trust and has no package form.

### 1. An existing link moves onto its package by itself

A stored link names a driver (`modbus`). When this build does not have it, the
official manifest (`links/official.json`, compiled in) names the package of
that driver: its component where it has one (the platform links), else its
process package. At a start, before `wyrmd.json5` is applied
(`crates/wyrm-admin/src/control/providers.rs`):

1. the package is installed from a file when it is not installed, or is older
   than the manifest names: beside the broker's binary, then
   `data_dir/package-files`;
2. the stored link becomes a link of the package (`Op::SetLinkPackage`,
   registry SCHEMA 23). Its id, params, secrets, grants, history of params and
   data directory stay, so the tree, the watches and the rights do too. A link
   that ran inside the broker and has a process package gets a token and a
   certificate;
3. a link of `wyrmd.json5` is read as a link of the package. The file is not
   changed, and `driver: "modbus"` stays the way to write it.

`install {driver: "modbus"}` installs a link on the package where the package
is installed.

A package that is nowhere stops only its links. The log names the package and
where its file goes, and the broker fetches it from the repository in the
background (an index with its signature, "Amended 2026-12-28"), then moves the
link and builds the router again.

### 2. An update asks before it switches

The running broker already lets the new binary check a copy of the control
plane before the switch (`wyrmd check --state`, ADR 0048). That check now
finds the packages the new version needs, fetches the missing ones into
`data_dir/package-files`, and refuses the update with their names when one
cannot be had. The version that runs stays.

### 3. The broker's own apps travel beside it

`scheduler`, `dql` and `alarm` keep their ids, sections, keys and grants. The
release archive and the Docker image carry them as WASM packages beside the
binary (0.3 to 0.9 MB each); a start installs the one that is newer than what
is installed. They start in the background, since a component is compiled
first. `wyrmd release pack` refuses to pack without them.

### 4. Process links always have a listener

A process link connects over mTLS, and the default `listen` has no `tls/`
endpoint. The broker adds one on loopback, on a free port from 17447 to
27446, when the config has none.

### 5. The official repository is the default

A released broker with no `packages.repository` reads the official index:
without it there would be nothing to install. `repository: ""` turns every
fetch off; then packages come from files.

## Cost

| | Before | After |
|---|---|---|
| Release binary, Linux x86-64 | 104 MB | 64 MB |
| A new link adds to every broker | 0.25 to 11 MB | 0 |
| Private memory of one idle process link | (in the broker) 0.1 MB | 3.9 MB |
| Disk of one installed process package | 0 | about 14 MB |

A site with many protocols pays more in total. One program with all protocols
would have paid it once; the owner chose a package per protocol, so a site
installs only what it needs.

Process links also made the broker itself grow: glibc kept the 19 MiB buffer of
each token check in a thread's arena, 122 MB after 16 links. `wyrm-malloc` fixes the
`mmap` threshold, and the same broker holds 10.5 MB.

## Not done here

- **Board images** keep the build `board` (ADR 0073 §5): the image builder
  offers links that must work without a download, and an image needs room for
  their packages first.
- **A bridge for an update from a version before this one without internet:**
  put the package files into `data_dir/package-files` first
  (`docs/operations.md` §2).
- **The least sequence of the links index** is raised by hand after each links
  release (`packaging/wyrmd/README.md`).

## Amended 2026-12-28

Rules added in the review of the change, before its first release.

### Which version of a package replaces a driver

The official manifest compiled into the broker names one version of each
package. A link moves onto that version or a newer one. An older package that
is installed already does not count, and neither does an older file or an
older entry of a repository: the link would lose what the driver of the broker
before could do. The newer file then replaces the installed package, also for
the links that run from it already. The directory of the version it replaced
stays, since an update of the broker back may name it again. As with an update
by a person, each link gets a restore point first, the kept version says whether
the store format changes, and a process that runs is started again.

A link that is on its package keeps the version it has, whatever the manifest
says: an operator who went back to an older package is not overruled at the
next start. Of several files of one package the newest is taken, by the
numbers of the version in its manifest.

### What the broker fetches by itself

A package can come in three ways: a person installs it, a person puts its file
beside the binary or into `data_dir/package-files`, or the broker fetches it by
itself (at a start, in the background, in `wyrmd check --state`). The first two
are as before. For the third the broker reads the index with its signature:
`<index>.sig`, by a key of `RELEASE_KEYS` or `updates.keys`, over a domain of
its own (`wyrm-links-index-v1`). Without a valid signature it fetches nothing by
itself, and the log, `sys/not_running` and `wyrmd check` name the
package files to put into `data_dir/package-files`.

Every package is installed, and its links moved, as it comes: at the start of
each router for the files that are there, then with each download. The router is
built again for what changed, at most every ten seconds while a round runs. A
package that this broker cannot run (`min_broker`, `wyrm_link`) is not
downloaded. A try that failed is repeated after 5 s, and ever later up to 5 min;
a rebuild of the router does not start that again. A zip is removed from
`package-files` once its package is installed from it.

A backup that names a driver which was built in (`modbus`) is restored onto the
package of that driver, as a new link is.

The links release signs its index in the environment `wyrmd-release`
(`packaging/links/release-workflow.yml`). Until a signed index is published, an
update from 0.4.3 needs the package files in place.

**What does not run is said.** `sys/not_running` names each link and each app
(`scheduler`, `dql`, `alarm`) that should run and has no package, with the file
to bring; such a link has the state `failed`. An app that is on is fetched as
the package of a link is. An app that is off in `wyrmd.json5` is no fault, also
when it has stored state: the state stays. The trial of an update is healthy
only when the apps that ran before are back. `update.json` notes them (`apps`);
0.4.3 does not, so after an update from it every app that is on must be back.
`install-layout` takes the app packages beside the binary along, and refuses
when one is absent.

A link whose driver is in nothing, neither in this build nor in an official
package (`mock`), is held alone, too: the broker starts, and `sys/not_running`
and `wyrmd check` name the link. The check before an update (`check --state`)
refuses for such a link that is not stopped: the trial would lose it.

**What a process link connects to.** The certificate the broker issues for its
`tls/` listeners always names `127.0.0.1` and the host of the listener that
process links use, besides `tls_names`; one that lacks a name is issued again at
the start. A listener with a certificate of its own
(`#listen_certificate_file=…`) is not used for process links, as they trust the
site CA alone: the broker opens one on loopback for them.

**The index has an order.** The index is an array that brokers of 0.4.3 read,
so its format stays, and the signature file carries the order: a signed
statement with the SHA-256 of the index, its date and a `sequence`. A broker
keeps the highest sequence it has read in `data_dir/links.seen` and takes no
index with a lower one, as it does with the index of its own releases
(`update.seen`). The number travels as that one does: the registry page of the
active carries it to the standby, and the `control` section of a broker backup
to a restore. Both raise the number of the host and never lower it.

The sequence belongs to the content. `wyrmd release sign --links-index --from
<index>` checks the index that is published now against its signature, refuses
an index that has a lower version of any package, and signs the next number.
`--new` starts at 1. The statement also names the tag of the release. The
links workflow takes the index of the newest earlier tag `links-v*`, which must
be signed for that tag, and does not sign when a newer tag is there. Two
variables of the environment `wyrmd-release` are the owner's:
`LINKS_INDEX_FIRST` is the one tag that may start the sequence (`none`
otherwise), and `LINKS_INDEX_MIN_SEQUENCE` is a number the next sequence must
be above. The job ends when one it needs is empty. An index that has a package
no more is signed only when `--drop` names it. A tag whose build failed has no
signed index: `LINKS_INDEX_AFTER` names the older tag to go on from, and the job
ends when a tag that is passed over has one.

**One key for both.** The links index is signed by the release key, not by a
key of its own. Both are signed in the same environment by the same reviewer,
so a second key would be kept in the same place, and a site with keys of its
own would have to keep two lists. The domains keep the documents apart: a
signature of one kind is none of another. A second list can be added without a
change of the format.

**Only a pushed tag signs.** The links workflow signs and publishes for a
pushed tag `links-v*`; a run started by hand builds only. A tag run compiles
without a restored build cache.

The check of an update has 100 s: the broker that asks (0.4.3 too) ends it after
120 s. Four packages are fetched at a time. What is not whole by then stays in
`package-files` as a `.part` file named by the SHA-256 it will have, and the
next update, or the background fetch, asks for the rest only. So an update over
a slow line may be refused some times, and each time it is nearer.

**What breaks for a broker of 0.4.3.** The first start writes the registry in a
new SCHEMA with operations that 0.4.3 does not know, so the way back needs a
backup. `updates.mode: "self"` makes one and restores it. An update by hand or
of a container has neither the check nor the trial: the guides ask for a backup
and for the packages first. The start does not hold back the links that have
their packages until every package is here: one missing file would then stop
all of them.

**Values cost the broker the same.** Zenoh keeps a route only for a key that a
session of the broker declared, and the declaration of a link in a process of
its own does not leave that process. So the broker asks such a link for the
points it puts often (`~busy`, spec 01 0.2.53) and declares them itself; the
link applies the rule of an embedded one (docs/backlog.md §14). The broker
bounds what it declares: 10 000 points in 1 000 folders for one link, 40 000 for
all, first come. A folder has all of its keys or none. The keys of a link that
starts again stay for 5 minutes, and keys are taken back in small lots, so other
links go on. The links of one session share the 16-bit numbers of its
declarations; past their share values go by the key's text.

### Values of process links under a wide pattern

- A process link is asked for its values also with a pattern above it
  (`wy/<site>/**/~val`, rule `values-out` of the generated access control). A
  subscriber of `wy/<site>/downstream/**` gets the values that do not change
  from a process link as from an embedded one, by the read that every
  subscription starts with (ADR 0054).
- The rule is for `~val` queries only. A link answers and publishes only below
  its own branch, as before.
- An external link needs no such rule: the router's storage answers for it.

### An install by the broker itself

- A version with another store format stops every link of its package for the
  restore points, those in the broker too, as an update by a person does.
- A version the registry does not take leaves the one before as it was, its
  published component too.
- An install that fails after it stopped or copied links is not tried again with
  the same file until the broker starts again. `sys/not_running` says why. Other
  failures are tried again as before.
- An install that takes longer than a rebuild of the router waits (180 s) has
  its own rebuild when it ends.

**Not done here.** An expiry of the signed statement, and the port race of the
loopback listener (its port is looked for before the router opens it).

*If wrong:* a link goes back into the release by one name in the feature
`release`; a link that has moved stays on its package and works with either
build.
