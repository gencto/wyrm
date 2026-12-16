#!/bin/sh
# Builds open62541 (a pinned commit) and the interop client of the `opcua`
# link's opt-in test (links/opcua/tests/interop.rs, docs/opcua.md section
# 8) into $OUT (default ./target/opcua-interop):
#
#   $OUT/tutorial_server_variable   open62541's tutorial server on 4840
#   $OUT/ua_client                  ua_client.c against the link's server
#
# Needs git, cmake, ninja, a C compiler and OpenSSL headers. Then:
#
#   OPCUA_INTEROP_SERVER=opc.tcp://127.0.0.1:4840/ (with the server running)
#   OPCUA_INTEROP_CLIENT=$OUT/ua_client
#   cargo test -p wyrm-link-opcua --test interop
set -eu
here=$(cd "$(dirname "$0")" && pwd)
OUT=${OUT:-$PWD/target/opcua-interop}
SRC=${SRC:-$OUT/open62541}
# open62541 master as tested on 2026-12-16
REV=${REV:-cfc741d}
mkdir -p "$OUT"
if [ ! -d "$SRC/.git" ]; then
    git clone https://github.com/open62541/open62541.git "$SRC"
fi
git -C "$SRC" checkout --quiet "$REV" 2>/dev/null || {
    git -C "$SRC" fetch --quiet --depth 1 origin "$REV"
    git -C "$SRC" checkout --quiet FETCH_HEAD
}
cmake -S "$SRC" -B "$SRC/build" -G Ninja -DCMAKE_BUILD_TYPE=Release \
    -DUA_BUILD_EXAMPLES=ON -DUA_NAMESPACE_ZERO=REDUCED -DUA_ENABLE_ENCRYPTION=OPENSSL
ninja -C "$SRC/build" open62541 tutorial_server_variable
cp "$SRC/build/bin/examples/tutorial_server_variable" "$OUT/"
cc -O2 -o "$OUT/ua_client" "$here/ua_client.c" \
    -I "$SRC/include" -I "$SRC/plugins/include" -I "$SRC/build/src_generated" -I "$SRC/arch" \
    "$SRC/build/bin/libopen62541.a" -lssl -lcrypto -lpthread -lm
echo "built $OUT/tutorial_server_variable and $OUT/ua_client"
