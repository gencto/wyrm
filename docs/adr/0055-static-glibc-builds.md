# ADR 0055 — Linux builds link glibc in statically; musl only for ARMv6

**Status:** accepted (owner decision 2026-12-03, issue #254: "if everything works, we migrate") · 2026-12-03. Amends the targets of ADR 0048 §2 and the broker binary of ADR 0051 §1.

## Context

Every Linux build of `wyrmd`, of the links and of the container images was a static musl binary (`*-unknown-linux-musl*`). Static binaries matter: one file runs on any board of its architecture, on OpenWrt (whose C library is musl), in a `scratch` container and on Debian or Ubuntu.

On the reference board (Raspberry Pi 4, Ubuntu 26.10, kernel 7.3, `docs/backlog.md` §14) the musl broker took about 1.7 times the CPU of a glibc build of the same commit. A profile showed two causes:

1. **The clock is a system call.** musl 1.2.5 finds `__kernel_clock_gettime` in the vDSO only through the SysV hash table (`DT_HASH`). The vDSO of this kernel has only a GNU hash table, so musl falls back to the system call: 1 083 ns a call against 68 ns with glibc (a C test on the board). Tokio, Zenoh's timestamps and our own code read the clock for every sample. musl 1.2.6 reads a GNU hash table ("vdso with missing sysv hash table (only gnu hash) is now supported"); Rust moved its bundled musl to 1.2.6 on 2026-11-07 (`rust-lang/rust` 44a7763b66), after 1.101 branched: the first stable with it is 1.102 (about February 2027).
2. **mallocng takes one global lock** (`__lock`/`__unlock`, `alloc_slot`, `free`): about 18 % of the broker's CPU in the profile. musl 1.2.6 does not change that.

A static glibc binary (`-gnu` target with `-C target-feature=+crt-static`, a `static-pie` with no program interpreter) needs no C library on the host either. It was measured before the decision:

| Where | Result |
|---|---|
| Alpine container (only musl, no `ld-linux`, no `libc.so.6`) | a test program resolves `localhost`, `example.com`, `openwrt.org`; the clock 19.6 ns a call |
| OpenWrt 25.12.6 `qemu-armsr` (no `nsswitch.conf`, `resolv.conf` → `/tmp`) | the image smoke test (`packaging/images/smoke.sh`) passes with this `wyrmd`: first boot, setup, login, NTP, second boot; in the guest the test program resolves names, the clock is 21 ns a call, the broker idles at 38 MiB RSS with 15 threads |
| Raspberry Pi 4, broker + mock at 50 000 samples/s + one subscriber (`ab.sh`, three builds of one commit, runs interleaved) | static glibc 60–62 % of a core (vcs 345/s, nvcs ~800/s, RSS 43.5 MiB, subscriber p99 12 ms on two runs); musl 117–119 % (nvcs ~3 200/s, RSS 38.9 MiB, subscriber p99 297–402 ms); dynamic glibc 59 % (RSS 56 MiB) |
| Raspberry Pi 4, idle broker (`base.json5`, 30 s) | musl 33 MiB, static glibc 37 MiB, dynamic glibc 51 MiB |
| arm64 container, static glibc test binaries (release, LTO off) | `wyrmd` (e2e, `update`, `standby`, `peers` included), `wyrm-admin`, `wyrm-link-sdk`, `wyrm-link-portable`, `wyrm-wasm-host`, `wyrm-link-wasm`, `wyrm-flow`, `wyrm-core`, `wyrm-state` pass. Two tests failed in the full run and not for the C library: `e2e_packages::package_update_that_changes_the_store_format` under the parallel load only (3 of 3 alone pass), and `driver_busy::read_actions_in_a_loop_cannot_lock_out_a_set`, which fails in every release build (dynamic glibc and macOS too) and passes in the debug build that CI runs (#255) |

For ARMv7 the CI job was run in an arm64 container (armhf cross toolchain, `qemu-arm -cpu cortex-a7`): `wyrmd release-info` and the tests of `wyrm-core`, `wyrm-state` and `wyrm-flow` (doctests too) pass, and `cargo check --workspace --all-features --all-targets --target armv7-unknown-linux-gnueabihf` is clean, once two things are in place (decision 2 and Consequences): lld as the linker, and `rlim_t` taken from the platform.

`GLIBC_TUNABLES=glibc.malloc.arena_max=2` changed nothing measurable (RSS 43.0 against 43.5 MiB), so no allocator tuning is set.

## Decision

1. The Linux builds of `wyrmd`, of the links (`wyr repo build`, release `links-v*`) and of the container images are `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` and `armv7-unknown-linux-gnueabihf`, built with `-C target-feature=+crt-static`. The flag is given for the target only (`CARGO_TARGET_<TRIPLE>_RUSTFLAGS` with `--target`), never in `.cargo/config.toml`: a host build and its proc-macros must stay dynamic.
2. ARMv7 is built with Ubuntu's or Debian's armhf cross toolchain (`gcc-arm-linux-gnueabihf`, `libc6-dev-armhf-cross`), which is also the C compiler of `ring`, and linked by lld (`-C link-arg=-fuse-ld=lld`; Ubuntu's cross gcc finds it only as `arm-linux-gnueabihf-ld.lld`, so the build links that name to `ld.lld`): the static ARMv7 `wyrmd` that GNU ld links (68 MB of code) dies with SIGSEGV before its first system call, while the lld one runs; small test binaries run either way. cargo-zigbuild cannot link glibc statically.
3. ARMv6 (`arm-unknown-linux-musleabihf`, Raspberry Pi Zero/1) stays musl and keeps cargo-zigbuild: Debian's armhf `libc.a` is ARMv7 code, and no glibc toolchain of ARMv6 is at hand.
4. Every Linux release binary is checked to have no program interpreter (`readelf -l`, no `INTERP`) besides the checks it had.
5. A release target stays the Rust target triple of the build (ADR 0048 §2). A Linux host takes the archive of its own target, else the one of the same target with the other C library (`release::libc_twin`, `Release::asset_for`), and the staged binary may name either (`release::same_host`). A host of a musl build so updates to a glibc release with no step by hand; both are static.
6. The board images (ADR 0051) carry the static `aarch64-unknown-linux-gnu` `wyrmd`; the system's musl is not used by it.

## Consequences

- The broker on the reference board needs about half the CPU of the musl build at 50 000 samples/s, and its subscribers see the samples sooner (p99 12 ms against 300–400 ms in the same runs). The musl item of #254 is closed by this change, not by waiting for Rust 1.102.
- Memory: 4 MiB more RSS than musl when idle, 5 MiB more under that load; 14 MiB less than a dynamic glibc build.
- Name lookups go through glibc's built-in `files` and `dns` sources. A static binary cannot load other NSS modules (`mdns`, `resolve`, `ldap`): a `.local` name is not resolved through nss-mdns. A musl build never could either. The linker warns about `getaddrinfo` in a static binary for this reason; the warning is expected.
- glibc is under the LGPL 2.1 (or later). A static binary carries glibc's code. WYRM's own source is public (Apache-2.0), so a user can link it again against another glibc. Every glibc artifact carries the notice of its glibc or is published beside it (amendment 2026-12-21, #256).
- RISC-V 64 failed only because the `libc` crate lacks wasmtime's register constants for riscv64 musl (packaging/wyrmd/README.md). For riscv64 glibc it has them, so a static glibc build may now compile. It was not tried.
- On 32-bit glibc `rlim_t` is 32 bits (64 on musl): `wyrm_link_sdk::limits` converts a limit to the platform's `rlim_t` (a larger value is no limit, then the hard limit caps it). Time values come from Rust's `std`, which uses the 64-bit time calls of 32-bit glibc.
- The binaries are a little larger (aarch64 `wyrmd`: 71.4 MB against 68.2 MB).

*If wrong:* the musl targets still build (`armv7`/`aarch64`/`x86_64` `-musl` and `CC_<triple>=musl-gcc`), and a host of either C library takes either release (decision 5). Moving back is a change of the build matrices only.

## Amendment 2026-12-21 — the notice of glibc (#256)

A program linked statically with glibc is a "work that uses the Library" of LGPL 2.1 §6. What WYRM ships with each one:

1. **A prominent notice and the licence.** `NOTICE-glibc.txt` says that the programs are linked statically with glibc, under the LGPL 2.1 or later. `LGPL-2.1.txt` is the licence text; its one copy in the repository is `packaging/licenses/LGPL-2.1.txt`, the text of gnu.org byte for byte. `glibc-copyright.txt` is the copyright file of the glibc package the build took.
2. **Which glibc, and where its source is.** The notice names the package of the host that linked the binary as dpkg names it: `libc6-dev` (native) or `libc6-dev-<arch>-cross` (a cross build), its version, its source package, and the page of that source package in the distribution's archive, which keeps every version (Launchpad for Ubuntu, snapshot.debian.org for Debian). A cross package is built from `cross-toolchain-base`; the notice then also names glibc's own source package at the version the cross package's version starts with. As #256 decided, the glibc source is offered by this pointer to the distribution's permanent archive; WYRM does not publish it. The stricter way (the glibc source tarball as an asset of each release, from the same place as the binaries) is not done; it is the step to take if that is ever wanted.
3. **The means to link again.** WYRM's source at the version (and commit, where the job knows it) is public under Apache-2.0, with `Cargo.lock`; the notice gives the build command. Built against another glibc, or without `+crt-static`, it is the same program with another C library. No object files are published: the source of the program is what a user links again from.

One script writes the three files on the host that links the binary: `packaging/licenses/glibc-notice.sh <target> <dir>`. It writes nothing for a target that is not `*-linux-gnu*` (ARMv6 musl, macOS), and it fails when it cannot name a value, so a job that runs it cannot ship a glibc build without its notice. Where each artifact carries it:

| Artifact | Notice |
|---|---|
| `links-v*` packages of `linux-x86_64`, `linux-aarch64`, `linux-armv7` | `licenses/*` in each zip (`wyr link pack` / `wyr repo build --licenses <dir>`), and `NOTICE-glibc-<host>.txt`, `glibc-copyright-<host>.txt`, `LGPL-2.1.txt` as release assets; the job `publish` refuses a zip without them |
| `wyrmd-v*` (not enabled yet) | release assets `NOTICE-glibc-<target>.txt`, `glibc-copyright-<target>.txt`, `LGPL-2.1.txt`; the job `sign` refuses a glibc archive without them. The archive keeps only the binary (ADR 0048 §2.3): a host that updates itself takes it from the release that offers the notice |
| `images-v*` board images | `/usr/share/licenses/wyrmd/` in every image, installed by the OpenWrt package from `WYRMD_LICENSES` (`wyr image base --licenses <dir>`, required; a missing file fails the staging), and the three files as release assets |
| `docker-v*` images `genctouk/*` (wyrmd, links, simulators, tools) | `/usr/share/licenses/wyrm/` in every image, from the stage `licenses` (the toolchain's package database); empty on linux/arm/v6 |

The CI job `armv7` runs the script on each pull request for the native and the armhf cross package of an Ubuntu runner. The musl of ARMv6 (MIT) is not covered by this amendment.
