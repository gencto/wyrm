# Minimal container images

One static build per platform (glibc linked in, musl on linux/arm/v6, ADR 0055; the release
profile: thin LTO, one codegen unit, stripped), then one `scratch` image per binary: the binary, the CA roots, `/etc/passwd` with
an unprivileged user (65532) and empty directories that user owns. No shell, no libc, no
package manager: nothing in an image but what the program reads.

| Image | Dockerfile target | What runs |
|---|---|---|
| `<ns>/wyrmd` | `wyrmd` | the broker (router, admin, flow engine, gateway, embedded links; process links as `wyrmd link <driver>` from the same binary) |
| `<ns>/wyrm-link-<name>` | `link`, `--build-arg LINK=<name>` | one link as an `external` link: `WYRM_*` environment, mTLS to the broker |
| `<ns>/wyrm-sim-<name>` | `sim`, `--build-arg SIM=<name>` | a device simulator (examples) |
| `<ns>/wyrm-tools` | `tools` | `wyr` and `wyrm-agent` on Alpine, with a shell (not minimal: an operator's box) |

`<ns>` is `genctouk` for the images on Docker Hub and `wyrm` for images built on this host
(tag `local`). The links with an image are the `LINKS` of `docker-bake.hcl`: alarm, bacnet, cloudflare,
dql, dynamodb, gdrive, http, influxdb, knx, localfs, mikrotik, modbus, mongodb, mqtt, mysql,
enip, opcua, postgres, prometheus, s3, s7, scheduler, snmp, uplink-mqtt, uplink-sparkplug,
uplink-thingsboard, uplink-azure, uplink-aws, uplink-homeassistant, webdav. The simulators: mikrotik,
modbus, snmp.

## On Docker Hub

| | |
|---|---|
| Namespace | [`genctouk`](https://hub.docker.com/u/genctouk): `genctouk/wyrmd`, `genctouk/wyrm-link-<name>`, `genctouk/wyrm-sim-<name>`, `genctouk/wyrm-tools` |
| Platforms | `linux/amd64`, `linux/arm64`, `linux/arm/v7`, `linux/arm/v6`: one manifest list per image, Docker pulls the host's |
| Tags | `<version>` (for example `0.1.0`), `<major>.<minor>` (`0.1`) and `latest`; a pre-release version (`0.2.0-rc.1`) gets its own tag only |
| Attestations | SLSA provenance (`mode=max`) and an SPDX SBOM per platform: `docker buildx imagetools inspect genctouk/wyrmd:<version> --format '{{json .Provenance}}'` |

Release `0.5.1` is published (tag `docker-v0.5.1`; `0.5.0`, `0.4.3`, `0.4.2`, `0.4.1`, `0.4.0`, `0.3.0`, `0.2.0` and `0.1.0` before it). Pull it, or build the images here (below):

```sh
docker pull genctouk/wyrmd:0.5.1
docker run --rm genctouk/wyrmd:0.5.1 --version
# the example below with the published images, without a build:
export WYRM_GATEWAY_ADMIN_PASSWORD='<a password>'
WYRM_NAMESPACE=genctouk WYRM_TAG=0.5.1 docker compose -f deploy/docker/compose.yaml up -d
```

Every image of a platform comes from one build of that platform, so `wyrmd`, the links and
`wyr` of one tag are the same source. `linux/riscv64` is not a platform: wasmtime 50 does not
build for `riscv64gc-unknown-linux-musl` (packaging/wyrmd/README.md). On 32-bit ARM the WASM
links and the `wasm` flow node run on an interpreter, about 10 times slower.

### How a release is made

The workflow `.github/workflows/docker-images.yml` builds and pushes; nobody pushes from a
laptop.

1. Once: in Docker Hub, make an access token for `genctouk` with **Read & Write**
   (Account settings ▸ Personal access tokens). The first push creates each repository with
   the account's default visibility: keep it public.
2. Once: in GitHub, add the repository secret `DOCKERHUB_TOKEN` (the token) under
   Settings ▸ Secrets and variables ▸ Actions. The account name is `NAMESPACE` in the workflow,
   not a secret: GitHub masks a secret's value in the whole log of a job that reads it, so with
   the name as a secret every image showed as `***/wyrmd`. A `DOCKERHUB_USERNAME` secret is no
   longer read.
3. Tag the commit with the workspace version (`version` in `Cargo.toml`, what
   `wyrmd --version` says) and push the tag:
   ```sh
   git tag docker-v0.1.0 && git push origin docker-v0.1.0
   ```
4. When `merge` has published every image, record the tag for the install page
   (`site/install/docker.json`, the command is in site/README.md) and merge that: the page pulls
   the images of the tag recorded there, so until then it keeps the version before.

A run without the secret, or with a tag that is not the workspace version, fails in its first
job and pushes nothing. Actions ▸ docker-images ▸ Run workflow builds every platform and pushes
nothing (push off); a pull request that changes `deploy/docker/**` builds `linux/arm/v7` only.

The shape of the run: one job per platform (`linux/amd64` on an x86-64 runner, the three ARM
platforms on Arm runners) runs `docker buildx bake` once, which compiles once and makes every
image of that platform, and pushes each image by digest with its attestations; one job then
puts the four digests of each image into one manifest list and tags it. The compile runs on the
runner's own architecture in every job (cargo-zigbuild for arm/v7 and arm/v6, no emulation);
only `apk add` of the tools image runs under QEMU. The GitHub Actions cache keeps the final
layers of every image, per platform and image (`mode=min`). It keeps neither the toolchain nor
the build stage: those of four platforms (`mode=max`) were several GB, and the repository has
10 GB of Actions cache in all, which CI's own caches share. A run on the same sources (a
re-run, or a tag on a commit that a build-only run on `main` built) is expected to take every
image from it without compiling; the first tag run after this change (2026-12-01) is to
confirm that. Cargo's own cache mounts do not outlive a runner, so changed
sources compile from the start.

The pull rate limit. Docker Hub counts every manifest GET as a pull, and a personal account
has a limit per time window (the `ratelimit-limit` header of a registry answer; anonymous reads
showed `100;w=3600`, 100 per hour). Making one
manifest list reads the per-platform manifests of its sources, so the 26 images of a run can
reach the limit: the first run of `docker-v0.1.0` got `429 toomanyrequests` after 24 images.
The `merge` job (`deploy/docker/merge-images.sh`) therefore:

- merges `wyrmd` first, then `wyrm-tools`, the links, the simulators;
- skips an image whose `<version>` tag exists, checked with a HEAD, which Docker Hub does not
  count. The version tag is immutable: a re-run of a tag publishes the same version. It is
  given last to `imagetools create`, after `<major>.<minor>` and `latest`, so its presence
  means the whole tag set is there. `<major>.<minor>` and `latest` move only for an image made
  in this run;
- on a 429 waits 2, 5, 10 and 20 minutes (90 minutes in all per run) and tries again; the log
  shows each wait and the limit left before each image;
- checks each new image with a HEAD of its version tag, and the platform list of `wyrmd`
  alone with one GET;
- stops at the first image it still cannot publish, fails the run and names the images not
  reached.

What still reads manifests with GET: `imagetools create` reads the manifest of each of its
sources (one per platform digest: four per image, about 100 for a whole release), and the
platform check of `wyrmd` reads one more. A manifest list names the media type, size and
platform of each entry, and `imagetools create` reads them from the registry; writing the list
by hand from the build metadata would avoid those reads, at the cost of a second manifest
writer to keep right. They stay: the skips and the waits keep a run within the limit.

So when `merge` fails on the limit, re-run it later (Actions ▸ the run ▸ Re-run failed jobs):
it skips what is already published and goes on. The per-platform digests are kept for 7 days;
after that, re-run all jobs (the build is then from the GitHub Actions cache, and the new
digests replace the old ones under the same artifact names). A re-run
runs the workflow file of the run's own commit, so a run started before this behaviour
(`docker-v0.1.0`, run 46093973426) re-runs the old `merge`.

## Updating the broker's container

CAUTION: make a backup of the data volume before you change the tag. The first start of an
image after `0.4.3` writes records that `0.4.3` cannot read: without the backup there is no
way back.

CAUTION: images after `0.4.3` carry no links (ADR 0083). A link that the broker runs itself
needs its package; without it the link does not run after the update. The links of the example
below are `external` and run in containers of their own: they need none. `scheduler`, `dql` and
`alarm` are in the image.

1. Download the packages into a directory `package-files` on this host
   ([operations.md](../../docs/operations.md) §2, "The packages of an update": `<link>-<version>-linux-<arch>.zip`).
   A broker with internet access fetches them by itself once the index of the links is signed.
2. Stop the broker, and copy its volume (`docker volume ls` gives the name, here `docker_wyrm-data`):
   ```sh
   docker compose -f deploy/docker/compose.yaml stop wyrmd
   docker run --rm -v docker_wyrm-data:/data:ro -v "$PWD:/out" alpine:3.24 \
     tar -czpf /out/wyrm-data.tar.gz -C /data .
   ```
   The file holds the keys of the site: keep it as you keep them.
3. Put the packages into the volume, for the image's user:
   ```sh
   docker run --rm -v docker_wyrm-data:/data -v "$PWD/package-files:/in:ro" alpine:3.24 \
     sh -c 'mkdir -p /data/package-files && cp /in/*.zip /data/package-files/ && chown -R 65532:65532 /data/package-files'
   ```
4. Change the tag, then `docker compose pull && docker compose up -d`.
5. Read `sys/not_running`: it names each link without its package, and is empty when all is well.

To go back, stop the broker, empty the volume, unpack the backup into it
(`tar -xzpf /out/wyrm-data.tar.gz -C /data`) and start the old tag.

## Building here

```sh
docker buildx bake -f deploy/docker/docker-bake.hcl --load        # every image: wyrm/*:local
docker build -f deploy/docker/Dockerfile --target wyrmd -t wyrm/wyrmd:local .
docker build -f deploy/docker/Dockerfile --target link --build-arg LINK=modbus -t wyrm/wyrm-link-modbus:local .
```

The build stage compiles every binary once (`LINKS`, `SIMS` build args); each image then
copies one. `JOBS` (default 2) bounds parallel jobs; `wyrmd`'s link alone takes about 3 GB.
A fat-LTO link of `wyrmd` did not fit in 8 GB (killed after 19 min), so the images use the
release profile. A cold build of everything takes about 90 min on 2 jobs (Apple M4 Max, 8 GB
for Docker); `--build-arg LINKS="modbus snmp"` (or `LINKS="modbus snmp"` in the environment of
`bake`) builds only those.

Another platform: add `--platform linux/arm/v7` to `docker build`, or
`--set '*.platform=linux/arm/v7'` to `bake` (with `--load`, one platform at a time). The Rust
build runs on the build host (`$BUILDPLATFORM`): a target of the host's architecture is built
with cargo and the host's gcc, another one with Debian's cross gcc (`gcc-<triple>` and
`libc6-dev-<arch>-cross`) and lld, each with `-C target-feature=+crt-static`; linux/arm/v6 has no glibc
toolchain of its level and is built for musl with cargo-zigbuild (zig 0.17.1, cargo-zigbuild
0.24.1), as in the wyrmd release. The `tools` stage needs QEMU for a foreign platform (Docker Desktop has
it; on Linux, `docker run --privileged --rm tonistiigi/binfmt --install all`). The compiler is
the image's (`RUST` build arg, 1.100): `RUSTUP_TOOLCHAIN` overrides the repository's
`rust-toolchain.toml`, which names `stable`.

`NAMESPACE` and `TAG` of `bake` name the images (`wyrm` and `local` by default); the compose
file reads `WYRM_NAMESPACE` and `WYRM_TAG`.

Runtime notes:
- The allocator is glibc's own, linked into the binary (musl's on linux/arm/v6). mimalloc was
  tried and dropped: it reserves a 1 GiB arena at start, so a process link under its
  `RLIMIT_DATA` (`link_limits.memory_mb`, 1024 by default) could not start a single thread
  (Linux CI). The measurements below were taken with the mimalloc builds: binary and image
  sizes differ by a few hundred KiB at most; idle memory was not measured again.
- Why glibc and not musl (ADR 0055): musl 1.2.5, which Rust bundles, reads the clock by a
  system call on kernels whose vDSO has no SysV hash table (about 1 µs a call instead of
  70 ns), and its allocator takes one global lock. On a Raspberry Pi 4 the broker at 50 000
  samples/s took 118 % of a core as musl and 61 % as static glibc.
- glibc is under the LGPL 2.1 or later. Every image carries the notice of the glibc linked
  into its binaries in `/usr/share/licenses/wyrm/` (ADR 0055): `NOTICE-glibc.txt` names the
  package of the build stage (`libc6-dev`, or `libc6-dev-<arch>-cross`), its source package
  and where that source is, and how to link the programs again; beside it `LGPL-2.1.txt` and
  the package's `glibc-copyright.txt`. The stage `licenses` writes it with
  `packaging/licenses/glibc-notice.sh` and fails when it cannot name the glibc. On
  linux/arm/v6 (musl) the directory is empty.
- The runtime runs on a thread with an 8 MiB stack (`wyrm_link_sdk::process::run_on_big_stack`):
  with musl (linux/arm/v6) `stacker` cannot tell the main thread's stack bounds, and the JSON5
  parser of the Zenoh config then refuses every input ("stack limit reached").

## The example: a broker and two links

```sh
export WYRM_GATEWAY_ADMIN_PASSWORD='<a password>'   # required: no default
docker compose -f deploy/docker/compose.yaml up -d --build
docker compose -f deploy/docker/compose.yaml run --rm tools
$ wyr probe --gateway http://127.0.0.1:8445 --site site1
$ wyrm-agent tree wy/site1/downstream --depth 1
```

- `wyrmd` (`wyrmd.json5`): site `site1`, TLS for links on `tls/0.0.0.0:7448` (the server
  certificate names `wyrmd`), two `external` links: `modbus` and `snmp`, each against a
  simulator container.
- `provision` waits until the broker has issued each link's certificate and token
  (`/data/links/<id>`) and copies only that link's files and the CA *certificate* into its
  own sub-volume; the link containers mount that, read-only, and never see the broker's
  volume or its CA key. Run it again after the broker renews a link certificate.
- Every WYRM container runs read-only, as user 65532, with no capabilities and
  `no-new-privileges`.
- The gateway listens on the broker's loopback (it requires TLS elsewhere). `tools` runs in
  the broker's network namespace. For the Flutter app on this host, `--profile dev` adds
  `gateway-port`, a plaintext forward to `127.0.0.1:8445`; the other containers of the network
  reach that forward too, so it is for development only. In production give the gateway a
  certificate (`gateway.tls_cert`, `tls_key`) instead.

## Measured

Measured 2026-11-05: linux/arm64, Docker Desktop on Apple M4 Max; idle, two links connected,
the probe run once. Image sizes are compressed layers (what a registry stores and a host pulls).

| Image | Binary (MiB) | Image, compressed (MiB) | Idle memory | Threads |
|---|---|---|---|---|
| `wyrmd` | 61.1 | 26.6 | 91 MiB | 28 |
| `wyrm-link-modbus` | 14.2 | 6.7 | 28 MiB | 21 |
| `wyrm-link-snmp` | 13.9 | 6.6 | 24 MiB | 21 |
| `wyrm-sim-modbus` | 1.3 | 0.7 | 9 MiB | 15 |
| `wyrm-sim-snmp` | 1.2 | 0.7 | 10 MiB | 15 |
| `wyrm-tools` (Alpine) | | 18 | | |

Every link binary of the full build (stripped, static; built before the stack fix, which adds
nothing measurable):

| Link | Binary (MiB) | Link | Binary (MiB) |
|---|---|---|---|
| alarm | 14.4 | mysql | 13.9 |
| bacnet | 13.9 | opcua | 18.6 |
| dql | 15.9 | postgres | 13.9 |
| dynamodb | 13.9 | prometheus | 14.8 |
| gdrive | 14.2 | s3 | 14.2 |
| http | 14.4 | s7 | 13.9 |
| influxdb | 13.9 | scheduler | 14.7 |
| knx | 14.0 ¹ | snmp | 13.9 |
| localfs | 13.7 | uplink ² | 14.2 |
| modbus | 14.2 | webdav | 14.2 |
| mongodb | 13.9 | `wyrm-agent` | 2.0 |
| mqtt | 14.1 | | |

² The one `uplink` link, before it became one link per platform (ADR 0074). The six
`uplink-<platform>` binaries are not measured yet.

¹ Measured 2026-12-01, after the others, the same way: `docker buildx build -f deploy/docker/Dockerfile
--platform linux/arm64 --target link --build-arg LINK=knx --build-arg SIMS= --build-arg JOBS=2`
(every link of `LINKS` in one build, Rust 1.100), the size of `/wyrm-link` in the image. In that build
modbus was 14.3, s7 13.9 and snmp 14.0 MiB.

About 13.5 MiB of every link is the shared base: Zenoh with TLS and QUIC, tokio, rustls/ring
and the link SDK; a protocol adds 0.2-5 MiB (OPC UA the most). The broker carries the WASM
runtime (wasmtime), the flow engine and the gateway; its links are packages (ADR 0083), and
`scheduler`, `dql` and `alarm` lie beside it as WASM packages.

