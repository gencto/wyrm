# syntax=docker/dockerfile:1.29
#
# Minimal container images of WYRM (deploy/docker/README.md): one static build per platform
# (glibc linked in, ADR 0055; musl on linux/arm/v6; the release profile: thin LTO, one codegen
# unit, stripped), then one `scratch` image per binary: no shell, no libc, no package manager.
# Each image carries the notice of the glibc linked into its binaries in
# /usr/share/licenses/wyrm (ADR 0055: NOTICE-glibc.txt, LGPL-2.1.txt, glibc-copyright.txt;
# empty on linux/arm/v6, which links musl).
#
#   docker build -f deploy/docker/Dockerfile --target wyrmd -t wyrm/wyrmd:local .
#   docker build -f deploy/docker/Dockerfile --target link --build-arg LINK=modbus -t wyrm/wyrm-link-modbus:local .
#   docker buildx bake -f deploy/docker/docker-bake.hcl        # every image, one build stage
#
# Platforms: linux/amd64, linux/arm64, linux/arm/v7, linux/arm/v6. The Rust build runs on the
# build host ($BUILDPLATFORM, no emulation): with cargo and the host's gcc for its own
# architecture, Debian's cross gcc for another one, cargo-zigbuild for ARMv6 (musl: no glibc
# toolchain of that level), as the wyrmd release workflow does. Only
# the `tools` stage runs a command on the target platform (apk, under QEMU elsewhere).
#
# The build context is the repository root (.dockerignore keeps it to the sources).

ARG RUST=1.100
ARG DEBIAN=trixie
ARG ALPINE=3.24

# ---- toolchain: the Rust target of $TARGETPLATFORM and its C toolchain ----------------------
# hadolint ignore=DL3029
FROM --platform=$BUILDPLATFORM rust:${RUST}-${DEBIAN} AS toolchain
ARG TARGETPLATFORM
# zig and cargo-zigbuild as in packaging/wyrmd/release-workflow.yml (ARMv6 only)
ARG ZIG=0.17.1
ARG ZIGBUILD=0.24.1
SHELL ["/bin/bash", "-o", "pipefail", "-c"]
# /etc/wyrm-build names the target (TRIPLE), the cargo subcommand (CARGO_BUILD) and the toolchain
# of this image: RUSTUP_TOOLCHAIN overrides the repository's rust-toolchain.toml ("stable"), which
# would otherwise download the newest stable at every build, without the target added here.
# A cross build links with lld: GNU ld's static ARMv7 binary of this size dies at start (ADR 0055);
# the cross gcc looks for it under its target prefix (`<triple>-ld.lld`).
# hadolint ignore=DL3008
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    set -eu; \
    case "$TARGETPLATFORM" in \
      linux/amd64) t=x86_64-unknown-linux-gnu; deb=amd64; cc=x86_64-linux-gnu ;; \
      linux/arm64|linux/arm64/v8) t=aarch64-unknown-linux-gnu; deb=arm64; cc=aarch64-linux-gnu ;; \
      linux/arm/v7) t=armv7-unknown-linux-gnueabihf; deb=armhf; cc=arm-linux-gnueabihf ;; \
      linux/arm/v6) t=arm-unknown-linux-musleabihf ;; \
      *) echo "unsupported platform: $TARGETPLATFORM (linux/amd64, linux/arm64, linux/arm/v7, linux/arm/v6)" >&2; exit 1 ;; \
    esac; \
    host="$(rustc -vV | sed -n 's/^host: //p')"; \
    toolchain="$(rustup default | cut -d' ' -f1)"; \
    rustup target add "$t"; \
    printf 'TRIPLE=%s\nexport RUSTUP_TOOLCHAIN=%s\n' "$t" "$toolchain" > /etc/wyrm-build; \
    apt-get update -q; \
    u="$(echo "$t" | tr - _)"; U="$(echo "$t" | tr 'a-z-' 'A-Z_')"; \
    if [ "$t" != arm-unknown-linux-musleabihf ]; then \
      printf 'CARGO_BUILD=build\nexport CARGO_TARGET_%s_RUSTFLAGS="-C target-feature=+crt-static"\n' "$U" >> /etc/wyrm-build; \
      if [ "${t%%-*}" != "${host%%-*}" ]; then \
        apt-get install -y -q --no-install-recommends "gcc-$cc" "libc6-dev-$deb-cross" lld; \
        ln -sf "$(command -v ld.lld)" "/usr/local/bin/$cc-ld.lld"; \
        printf 'export CARGO_TARGET_%s_LINKER=%s-gcc CC_%s=%s-gcc AR_%s=%s-ar\n' "$U" "$cc" "$u" "$cc" "$u" "$cc" >> /etc/wyrm-build; \
        printf 'export CARGO_TARGET_%s_RUSTFLAGS="-C target-feature=+crt-static -C link-arg=-fuse-ld=lld"\n' "$U" >> /etc/wyrm-build; \
      fi; \
    else \
      apt-get install -y -q --no-install-recommends python3-pip; \
      pip3 install --no-cache-dir --break-system-packages "ziglang==$ZIG"; \
      cargo install --locked cargo-zigbuild --version "$ZIGBUILD"; \
      printf 'CARGO_BUILD=zigbuild\n' >> /etc/wyrm-build; \
    fi; \
    rm -rf /var/lib/apt/lists/*; \
    cat /etc/wyrm-build

# ---- the broker's own apps as WASM packages (ADR 0083): the same files for every platform ------
# hadolint ignore=DL3029
FROM --platform=$BUILDPLATFORM rust:${RUST}-${DEBIAN} AS apps
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/target,id=wyrm-apps,sharing=locked \
    set -eu; \
    RUSTUP_TOOLCHAIN="$(cd / && rustup default | cut -d' ' -f1)"; export RUSTUP_TOOLCHAIN; \
    rustup target add wasm32-unknown-unknown; \
    CARGO_TARGET_DIR=/target cargo run --locked --release -p wyr -- repo build --form wasm --out /out \
      --only scheduler --only dql --only alarm; \
    ls -l /out

# ---- build: every binary in one stage, so dependencies compile once per platform ----------------
FROM toolchain AS build
WORKDIR /src
COPY . .
# The links built as their own binaries (process / external mode), by package suffix.
ARG LINKS="modbus snmp mikrotik s7 enip lorawan bacnet knx opcua http prometheus mqtt postgres mysql mongodb influxdb dynamodb s3 gdrive webdav localfs uplink-mqtt uplink-sparkplug uplink-thingsboard uplink-azure uplink-aws uplink-homeassistant alarm dql scheduler"
# Device simulators for the compose example.
ARG SIMS="modbus snmp mikrotik"
# Jobs at a time; wyrmd's link alone takes about 3 GB (fat LTO would need more than 8 GB).
ARG JOBS=2
# One target directory for every platform: cargo keeps each target apart under it and shares
# the build scripts and proc-macros of the host; `locked` runs one platform's build at a time.
# wyrmd goes to /out before the next cargo call, which might build another one in its place; it says
# in its text what build it is (`BUILD` in crates/wyrmd/src/embedded.rs).
# LINKS and SIMS may be empty: `process` and `bin` are features of the links and the simulators, and
# cargo refuses a feature that no chosen package has.
# Features by their plain names: `wyrm-link-x/process` means the dev-dependency that a link has on
# itself, and its binary is then refused.
# hadolint ignore=SC1091,SC2086
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/target,id=wyrm-target,sharing=locked \
    set -eu; \
    . /etc/wyrm-build; \
    CARGO_TARGET_DIR=/target cargo "$CARGO_BUILD" --locked --release --target "$TRIPLE" -j "$JOBS" \
      -p wyrmd --bin wyrmd --no-default-features --features release; \
    o="/target/$TRIPLE/release"; \
    mkdir -p /out; \
    cp "$o/wyrmd" /out/; \
    grep -aq "wyrmd build: links from packages" /out/wyrmd || \
      { echo "wyrmd has links built in: not the released build (ADR 0083)"; exit 1; }; \
    pkgs="-p wyr -p wyrm-link-agent"; bins="--bin wyr --bin wyrm-agent"; feats=cli; \
    for l in $LINKS; do pkgs="$pkgs -p wyrm-link-$l"; bins="$bins --bin wyrm-link-$l"; feats=cli,process; done; \
    CARGO_TARGET_DIR=/target cargo "$CARGO_BUILD" --locked --release --target "$TRIPLE" -j "$JOBS" \
      $pkgs $bins --features "$feats"; \
    pkgs=""; bins=""; \
    for s in $SIMS; do pkgs="$pkgs -p wyrm-link-$s"; bins="$bins --bin wyrm-$s-sim"; done; \
    [ -z "$pkgs" ] || CARGO_TARGET_DIR=/target cargo "$CARGO_BUILD" --locked --release --target "$TRIPLE" -j "$JOBS" \
      $pkgs $bins --features bin; \
    cp "$o/wyr" "$o/wyrm-agent" /out/; \
    for l in $LINKS; do cp "$o/wyrm-link-$l" /out/; done; \
    for s in $SIMS; do cp "$o/wyrm-$s-sim" /out/; done; \
    ls -l /out

# ---- the notice of the glibc in the binaries (ADR 0055, amendment 2026-12-21) ----------------
# Which glibc the build took (`libc6-dev`, or `libc6-dev-<arch>-cross` of a cross build: the
# toolchain's package database), where its source is, the LGPL text and the package's
# copyright file. The script fails when it cannot name them, so no glibc image is built
# without them. A stage of its own: the binaries' build does not wait on it.
FROM toolchain AS licenses
COPY Cargo.toml /src/Cargo.toml
COPY packaging/licenses/ /src/packaging/licenses/
# the commit the notice names (docker-bake.hcl; empty: the version only)
ARG REVISION=""
# hadolint ignore=SC1091
RUN set -eu; . /etc/wyrm-build; mkdir -p /out/licenses; \
    WYRM_REVISION="$REVISION" sh /src/packaging/licenses/glibc-notice.sh "$TRIPLE" /out/licenses; \
    ls -l /out/licenses

# ---- what every image needs besides its binary -----------------------------------------------
# The CA roots (TLS to platforms and repositories), an unprivileged user, and writable
# directories owned by it (a named volume mounted there takes their owner). Nothing here
# depends on the platform, so it is made once on the build host.
# hadolint ignore=DL3029
FROM --platform=$BUILDPLATFORM alpine:${ALPINE} AS rootfs
RUN set -eu; mkdir -p /rootfs/etc/ssl/certs /rootfs/data /rootfs/state /rootfs/tmp; \
    cp /etc/ssl/certs/ca-certificates.crt /rootfs/etc/ssl/certs/; \
    echo 'wyrm:x:65532:65532:wyrm:/data:/sbin/nologin' > /rootfs/etc/passwd; \
    echo 'wyrm:x:65532:' > /rootfs/etc/group; \
    chown 65532:65532 /rootfs/data /rootfs/state; chmod 1777 /rootfs/tmp

# ---- the broker -----------------------------------------------------------------------------
FROM scratch AS wyrmd
COPY --from=rootfs /rootfs/ /
COPY --from=licenses /out/licenses/ /usr/share/licenses/wyrm/
COPY --from=build /out/wyrmd /wyrmd
# beside the binary, where it looks for the packages of its own apps
COPY --from=apps /out/*.zip /
USER 65532:65532
ENV TZ=UTC
VOLUME /data
# 7448 TLS for links and operators; 7449/7450 QUIC for peer brokers (when configured)
EXPOSE 7448 7449/udp 7450/udp
ENTRYPOINT ["/wyrmd"]
CMD ["-c", "/etc/wyrm/wyrmd.json5"]

# ---- one link, external mode (WYRM_* environment, mTLS to the broker) -----------------------
FROM scratch AS link
ARG LINK=modbus
COPY --from=rootfs /rootfs/ /
COPY --from=licenses /out/licenses/ /usr/share/licenses/wyrm/
COPY --from=build /out/wyrm-link-${LINK} /wyrm-link
USER 65532:65532
ENV TZ=UTC WYRM_DATA_DIR=/state
VOLUME /state
ENTRYPOINT ["/wyrm-link"]

# ---- a device simulator (examples only) -----------------------------------------------------
FROM scratch AS sim
ARG SIM=modbus
COPY --from=rootfs /rootfs/ /
COPY --from=licenses /out/licenses/ /usr/share/licenses/wyrm/
COPY --from=build /out/wyrm-${SIM}-sim /wyrm-sim
USER 65532:65532
ENTRYPOINT ["/wyrm-sim"]

# ---- tools: wyr and wyrm-agent with a shell, for the broker's loopback gateway --------------
FROM alpine:${ALPINE} AS tools
# hadolint ignore=DL3018
RUN apk add --no-cache jq ca-certificates
COPY --from=licenses /out/licenses/ /usr/share/licenses/wyrm/
COPY --from=build /out/wyr /out/wyrm-agent /usr/local/bin/
USER 65532:65532
ENTRYPOINT ["/bin/sh"]
