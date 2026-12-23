#!/usr/bin/env bash
# Build the Claude Desktop extension (`.mcpb`) of wyrm-mcp for this machine (ADR 0041).
#
#   packaging/claude-desktop/build.sh              # this OS and CPU
#   packaging/claude-desktop/build.sh --universal  # macOS: one arm64 + x86_64 binary
#
# Output: dist/claude-desktop/wyrm-mcp-<version>-<system>.mcpb, where <system> is `macos-universal`,
# `macos-arm64`, `macos-x64`, `windows-x64`, `linux-x64` or `linux-arm64`. Open it with Claude
# Desktop (double-click, or Settings → Extensions → Install Extension…).
#
# The Linux binary is static glibc (ADR 0055) and the Windows one carries its C runtime, so neither
# asks anything of the computer. WYRM_LICENSES: a directory of licence texts to pack (the release
# gives the notice of the linked glibc there, packaging/licenses/glibc-notice.sh).
set -euo pipefail
cd "$(dirname "$0")/../.."

universal=0
[[ "${1:-}" == "--universal" ]] && universal=1

case "$(uname -m)" in
  arm64 | aarch64) cpu=aarch64 arch=arm64 ;;
  x86_64 | AMD64) cpu=x86_64 arch=x64 ;;
  *) echo "unknown CPU $(uname -m)" >&2; exit 1 ;;
esac
case "$(uname -s)" in
  Darwin) platform=darwin system=macos target="$cpu-apple-darwin" ;;
  MINGW* | MSYS* | CYGWIN* | Windows_NT) platform=win32 system=windows target="$cpu-pc-windows-msvc" ;;
  Linux) platform=linux system=linux target="$cpu-unknown-linux-gnu" ;;
  *) echo "unknown OS $(uname -s)" >&2; exit 1 ;;
esac

# Only what the connector needs: stdio, the gateway client and the way to Studio, which the
# settings `studio_url` and `studio_token` of the manifest turn on (no HTTP transport).
build=(cargo build --locked --release -p wyrm-mcp --no-default-features --features "gateway studio")

if [[ $universal == 1 ]]; then
  [[ $platform == darwin ]] || { echo "--universal is for macOS" >&2; exit 1; }
  arch=universal
  for t in aarch64-apple-darwin x86_64-apple-darwin; do
    rustup target add "$t" >/dev/null
    "${build[@]}" --target "$t"
  done
  mkdir -p target/universal-apple-darwin/release
  bin=target/universal-apple-darwin/release/wyrm-mcp
  lipo -create -output "$bin" \
    target/aarch64-apple-darwin/release/wyrm-mcp \
    target/x86_64-apple-darwin/release/wyrm-mcp
else
  # the C library goes into the binary; only the target gets the flag (proc-macros stay dynamic)
  if [[ $platform != darwin ]]; then
    var="CARGO_TARGET_$(echo "$target" | tr 'a-z-' 'A-Z_')_RUSTFLAGS"
    export "$var=-C target-feature=+crt-static"
  fi
  "${build[@]}" --target "$target"
  bin="target/$target/release/wyrm-mcp"
  [[ $platform == win32 ]] && bin="$bin.exe"
fi

"${PYTHON:-python3}" packaging/claude-desktop/pack.py --binary "$bin" --platform "$platform" \
  --system "$system-$arch" ${WYRM_LICENSES:+--licenses "$WYRM_LICENSES"}
