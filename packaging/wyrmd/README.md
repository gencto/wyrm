# wyrmd releases (ADR 0048 §2.3)

`release-workflow.yml` builds, packs and signs a `wyrmd` release. It is not
enabled: copy it to `.github/workflows/wyrmd-release.yml` when the project
has a release key. Until then a broker updates from a signed archive that
is brought to it (`docs/operations.md` §2, "A broker that updates itself").

## What a release is

| File | What |
|---|---|
| `wyrmd-<version>-<target>.tar.gz` | the binary `wyrmd` and the packages of the broker's own apps beside it (`scheduler.zip`, `dql.zip`, `alarm.zip`, ADR 0083); `<target>` is the Rust target triple the binary was built for, as it says (`wyrmd release-info`) |
| `wyrmd-<version>.release.json` | the release document: version, date, notes URL, `min_from`, the SCHEMA of each control-plane store, the replication protocol, and per target the archive's name, size, SHA-256 and URL, and the SHA-256 of the binary in it (`bin_sha256`: what a host checks before every start) |
| `wyrmd-<version>.release.json.sig` | Ed25519 signature (hex) over `wyrmd-release-v1\n` + the document's bytes |
| `NOTICE-glibc-<target>.txt`, `glibc-copyright-<target>.txt` | for each static glibc build (every Linux target but `arm-unknown-linux-musleabihf`): which glibc the runner linked in, where its source is, how to link the binary again, and the copyright file of the glibc package ("The C library's licence" below) |
| `LGPL-2.1.txt` | the GNU Lesser General Public License 2.1, once |
| `releases.json` | the channel file (`updates.channel` is its URL): `{wyrmd_channel, index, signature}`. `index` is the text of the index: `wyrmd_releases`, `sequence` (one higher with every index published), `created`, and the entries `{release, signature}`, each a release document as text with its own signature. `signature` signs that text (over `wyrmd-releases-v1\n` + the bytes). One file: a reader never has the index without its signature |

## Targets

| Target | Hosts | Built on |
|---|---|---|
| `x86_64-unknown-linux-gnu` | Linux x86-64 | `ubuntu-latest`, cargo |
| `aarch64-unknown-linux-gnu` | Linux ARM64 (Raspberry Pi 3/4/5 with a 64-bit OS, OpenWrt boards, most boards) | `ubuntu-24.04-arm`, cargo |
| `armv7-unknown-linux-gnueabihf` | Linux 32-bit ARMv7 with VFP (Cortex-A7/A9/A15: Allwinner A40i, i.MX6, Pi 2, a Pi with a 32-bit OS) | `ubuntu-24.04`, cargo with `gcc-arm-linux-gnueabihf`, linked by lld |
| `arm-unknown-linux-musleabihf` | Linux ARMv6 with VFP (Raspberry Pi Zero/Zero W/1) | `ubuntu-24.04`, cargo-zigbuild |
| `aarch64-apple-darwin` | macOS on Apple silicon | `macos-latest`, cargo |
| `x86_64-apple-darwin` | macOS on Intel | `macos-latest`, cargo (cross; the checks run under Rosetta 2) |

Every Linux build is static: it needs no C library on the host and runs
on glibc and musl systems alike (OpenWrt, Alpine, `scratch` containers).
glibc is linked in (`-C target-feature=+crt-static`, ADR 0055); ARMv6 is
the one musl build, since no glibc toolchain of its level is at hand
(Debian's armhf `libc.a` is ARMv7 code). The job checks that a Linux
binary has no program interpreter (`readelf -l`: no `INTERP`), then runs `wyrmd --version` and
`wyrmd release-info` of each binary before it packs it; a binary for
another architecture runs under `qemu-user` with a CPU of its level
(`-cpu arm1176` for ARMv6, `cortex-a7` for ARMv7), so an instruction above
that level fails the build. ARMv7 is built for generic ARMv7, not for one
core (`-C target-cpu=cortex-a7` is not set): `ring` finds NEON at run time.
On 32-bit ARM, WASM links and the `wasm` flow node run on wasmtime's
interpreter (Pulley), about 10 times slower than the native compiler of the
other targets; everything else is native.

Not built:

- RISC-V 64 (`riscv64gc-unknown-linux-musl`): wasmtime does not compile
  for it. Its trap handler reads the registers through `libc::REG_PC`,
  `REG_SP`, `REG_S0` and `REG_A0`, and the `libc` crate defines them for
  riscv64 glibc only, not for musl (measured 2026-11-27: wasmtime 50.0.3,
  libc 0.2.191, the newest 0.2; cargo-zigbuild 0.24.1, zig 0.17.1, Rust
  1.100.1; wasmtime 51 was not tried). `linux-riscv64` stays a host name a package
  can carry (`wyrm_link_sdk::package::host_of_triple`).
- Windows: `wyrmd` compiles for it (`cargo zigbuild check -p wyrmd
  --target x86_64-pc-windows-gnu` passes, 2026-11-27), but its tests have
  never run there, and parts are Unix only behind `cfg(unix)`: the update
  layout and guard (ADR 0048 §2), file modes of keys and data, the
  `O_NOFOLLOW` copy of a link's data, stop on SIGTERM. It becomes a target
  when a Windows CI job runs `cargo test -p wyrmd`; it is not ported here.

Until 2026-12-03 every Linux build was musl (`x86_64-unknown-linux-musl`,
`aarch64-unknown-linux-musl`, `armv7-unknown-linux-musleabihf`). A host
built so takes the static glibc build of its architecture, and a glibc
host a musl one: `Release::asset_for` looks for the host's own target,
then for the same target with the other C library (`release::libc_twin`),
and the staged binary may name either (`release::same_host`). Both are
static, so either runs on the host (ADR 0055). No step by hand.

The target key was `<arch>-<os>[-musl]` until 2026-11-27 (ADR 0048,
"Decided 2026-11-27"): `arm` was ARMv6 and ARMv7 alike. No release was
published under that key. A broker built before that day with
`updates.mode: "self"` and keys of its own in `updates.keys` still asks
for the old key: it refuses every new release (`no build for
x86_64-linux-musl`, for example) before it stages anything, and a new
guard cannot verify a release document of the old form that is kept
beside a version. Such a host crosses the change by hand, once. As root,
with the broker stopped and not during a trial:

1. Unpack the whole archive and run `<new binary> install-layout <prefix>`
   from there. It puts the new version with its app packages in
   `versions/`, makes it current and the guard, and names its binary in
   `bin/trusted.json`.
2. Set the owners of the layout again (`docs/operations.md` §2, "A broker
   that updates itself", step 2) and start the broker.

An older version kept in `versions/` that came from a signed release is
not verified any more, so the guard does not start it. To keep it as a way
back, run `<prefix>/versions/<v>/wyrmd install-layout <prefix>` for it
before step 1: the version that must be current runs last.

## The C library's licence

A static glibc build carries code of glibc, which is under the GNU LGPL 2.1
or later. WYRM's own source is public (Apache-2.0), so a user can link the
program again against another glibc. The ARMv6 build carries musl (MIT).

`packaging/licenses/glibc-notice.sh <target> <dir>`, run on the host that
links the binary, writes the notice (ADR 0055, amendment 2026-12-21):
`NOTICE-glibc.txt` names the glibc package of that host as dpkg names it
(`libc6-dev`, or `libc6-dev-armhf-cross` of a cross build, with its
version), its source package and the page of that source in the
distribution's archive (Launchpad for Ubuntu, snapshot.debian.org for
Debian), and the source of WYRM and the build command to link again;
beside it `LGPL-2.1.txt` (the one copy is `packaging/licenses/LGPL-2.1.txt`)
and the package's copyright file. The script fails when it cannot name a
value, so a release job cannot publish a glibc build without its notice.
The glibc source is offered by that pointer to the distribution's archive
(#256); the releases do not carry it.

| Artifact | Where the notice is |
|---|---|
| `wyrmd-v*` | release assets `NOTICE-glibc-<target>.txt`, `glibc-copyright-<target>.txt`, `LGPL-2.1.txt`; the job `sign` refuses a glibc archive without them. The archive holds the binary and the app packages, not the notice |
| `links-v*` | in each package of `linux-x86_64`, `linux-aarch64`, `linux-armv7` as `licenses/*` (`wyr repo build --licenses`), and release assets `NOTICE-glibc-<host>.txt`, `glibc-copyright-<host>.txt`, `LGPL-2.1.txt`; the job `publish` checks every such zip |
| `images-v*` | in every image at `/usr/share/licenses/wyrmd/` (the OpenWrt package, `WYRMD_LICENSES`; `wyr image base --licenses` is required), and release assets `NOTICE-glibc.txt`, `LGPL-2.1.txt`, `glibc-copyright.txt` |
| `docker-v*` (`genctouk/*`) | in every image at `/usr/share/licenses/wyrm/` (stage `licenses` of `deploy/docker/Dockerfile`; empty on linux/arm/v6) |

The CI job `armv7` runs the script on every pull request for the native
and the armhf cross package of an Ubuntu runner.

## Checks

A broker checks the signature against the keys pinned in its binary
(`wyrm_admin::release::RELEASE_KEYS`) and in `updates.keys`, then the
archive's SHA-256 against the signed document, before it unpacks anything.
No key comes from a release file. An index entry is trusted only by its
own signature, which covers the version, the SCHEMA numbers and each
archive's size and SHA-256: a signed list does not make an unsigned entry
good, and one bad entry refuses the whole index.

`wyrmd release index --from <channel file>` writes the next index only
when the release, the published channel file and every entry of it verify
(`--key` adds keys to the built-in ones) and when the published index
holds every version given with `--have` (the release tags that exist): an
older index that was put back is refused. The sequence goes up by one.
`--new` starts an index and refuses to replace one. `release doc` checks
each archive against its description and the binary in it against the
hash that will be signed. `release bundle` makes the channel file from an
index and its signature, after checking both. The workflow therefore
never signs an index it did not check, and a broker refuses an index with
a lower sequence than it has read.

The workflow signs in a job of its own (`sign`): it builds the tool from
the tagged source without a build cache, has no write access to the
repository and is the only job with the key (environment
`wyrmd-release`: require a reviewer). The job that publishes has no key.

## Links first

A released broker carries no links (ADR 0083): an update fetches the packages
of the links a site has from `links-index`. So release the links of a version
(`links-v…`, `packaging/links`) before its broker.

A broker that fetches a package by itself reads the index with its signature:
`links-index.json.sig` beside `links-index.json`. The index stays the array
that brokers of 0.4.3 read, so the signature file holds what orders it:
`{statement, signature}`. `statement` is the text `{wyrm_links_index,
sequence, created, sha256, tag}` with the SHA-256 of the index and the tag of
its release, `signature` is
Ed25519 (hex) over `wyrm-links-index-v1\n` and that text, by the release key.
A broker keeps the highest `sequence` it has read (`data_dir/links.seen`) and
takes no index with a lower one. `release sign --links-index --from <index>`
gives the next number: it checks the index that is published now against its
signature and refuses to sign when a package of it would get a lower version,
or is gone without being named with `--drop <package>`.
`--from-tag` names the release that index must be of, `--above` a number the
new sequence must be above. `--new` signs the first index. Until a signed index is published, that fetch is off: an update from 0.4.3 then needs
the package files in place first (`docs/operations.md` §2, "The packages of an
update").

The job `sign` of `packaging/links/release-workflow.yml` makes the signature.
It runs in the environment `wyrmd-release` with the secret
`WYRMD_RELEASE_KEY`, as the job `sign` of the broker's release does: it makes
the index again from the packages that were built, compares it, signs it as the
next one after the index of the newest earlier tag `links-v*`, and checks the
signature. It does not sign when a newer tag is there, or when the release of
that earlier tag has no signed index ("A links tag without a signed index"
below). Once, by hand:

1. Copy `packaging/links/release-workflow.yml` over
   `.github/workflows/release-workflow.yml`, the live workflow of the links
   release. Add no second file: both would run for a tag `links-v*`.
2. Limit the environment `wyrmd-release` to the tags `links-v*` and `wyrmd-v*`
   (Settings ▸ Environments ▸ Deployment branches and tags ▸ Selected).
3. Add a ruleset for tags (Settings ▸ Rules ▸ Rulesets ▸ New tag ruleset) with
   the targets `links-v*` and `wyrmd-v*` and the rules *Restrict deletions*,
   *Restrict updates* and *Block force pushes*: a tag of a release stays where
   it is.
4. Set the first two of these variables in the environment `wyrmd-release` (Settings ▸
   Environments ▸ `wyrmd-release` ▸ Environment variables). They live there and
   nowhere else, and they are never deleted, only changed. Where the environment
   has no variable GitHub gives the job the repository's one of that name: so
   the workflow stops when the repository or the organization has one, and when
   a variable it needs is empty.
   - `LINKS_INDEX_MIN_SEQUENCE`: a number; the job signs only a sequence above
     it. Set it to the sequence of the last signed index after each links
     release (`wyrmd release verify --links-index` prints it). This is the last
     step of every links release: do it before the next tag.
   - `LINKS_INDEX_FIRST`: `none`, or the exact tag whose index starts the
     sequence. It starts one only when there is no earlier tag `links-v*` and no
     signed index. This repository has earlier tags: keep `none` and sign the
     first index by hand, as below.
   - `LINKS_INDEX_AFTER`: empty; for one release the tag to go on from ("A links
     tag without a signed index" below).
   - `LINKS_INDEX_DROPS`: empty; for one release the packages, with spaces
     between them, that the index has no more. The job signs only when exactly
     these are gone. Empty it after that release.

The jobs `sign` and `publish` run for a pushed tag `links-v*` only, and that
tag names the release; a run started by hand builds the packages and keeps
them as artifacts. A tag run restores no build cache.

The first index of a repository that has links releases is signed by hand, for
the newest release that is published. Then set `LINKS_INDEX_MIN_SEQUENCE` to 1.
The next run reads the
signature in the `links-v*` release, a broker in `links-index`:

```bash
gh release download links-v<version> --pattern links-index.json
WYRMD_RELEASE_KEY=<seed> wyrmd release sign --links-index --new --tag links-v<version> links-index.json
wyrmd release verify --links-index links-index.json --key <public key>
gh release upload links-v<version> links-index.json.sig
gh release upload links-index links-index.json links-index.json.sig --clobber
```

### A links tag without a signed index

A tag whose build failed has no signed index. While it is the newest tag, run
its workflow again. When a newer tag is wanted, go past it. The tag stays:

1. In the environment `wyrmd-release` set `LINKS_INDEX_AFTER` to the newest tag
   whose release has `links-index.json.sig`. When no tag has one, sign the first
   index by hand instead (above).
2. Push the new tag, or run its workflow again, and approve the job `sign`. It
   goes on from the index of the named tag. It stops when a tag after that one
   has a signed index.
3. Set `LINKS_INDEX_MIN_SEQUENCE` as after each links release, and empty
   `LINKS_INDEX_AFTER`.

## The release key

1. Make it once, on a computer that is not a build host:
   ```bash
   wyrmd release keygen
   ```
   It prints the secret seed and the public key.
2. Keep the seed in the repository's environment `wyrmd-release` as the
   secret `WYRMD_RELEASE_KEY` (require a reviewer for that environment), and
   a copy offline. Whoever holds it can make every broker in
   `updates.mode: "self"` run their binary.
3. Pin the public key: add it to `RELEASE_KEYS` in
   `crates/wyrm-release/src/lib.rs` (the first key is there since
   2026-12-22). A broker built before that release trusts only its
   `updates.keys`: such a site puts the public key there.
4. To replace a key, ship one release that pins both keys, signed by the
   old one; sign the releases after it with the new one. A signature file
   may hold several signatures, one a line: one good one is enough.

## By hand (no workflow)

```bash
cargo build --release -p wyrmd --no-default-features --features release
# the broker's own apps travel in the archive (ADR 0083)
cargo run --release -p wyr -- repo build --form wasm --out apps --only scheduler --only dql --only alarm
target/release/wyrmd release pack dist $(printf -- '--with %s ' apps/*.zip)   # the archive and what it is
target/release/wyrmd release doc dist --date 2026-11-13
WYRMD_RELEASE_KEY=<seed> target/release/wyrmd release sign dist/wyrmd-0.2.0.release.json
target/release/wyrmd release verify dist/wyrmd-0.2.0.release.json --key <public key>
# a channel file for a mirror: --new the first time, then --from releases.json
target/release/wyrmd release index --new dist/wyrmd-0.2.0.release.json index.json --key <public key>
WYRMD_RELEASE_KEY=<seed> target/release/wyrmd release sign --index index.json
target/release/wyrmd release bundle index.json releases.json --key <public key>
```

Bring the archive, the release document and its signature to the broker:
upload the archive in parts (`sys/backups/~act/restore_begin`,
`restore_part`), then `sys/~act/update {upload, release, signature,
confirm_site}`.
