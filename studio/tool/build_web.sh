#!/bin/sh
# Builds one of Studio's web pages as WebAssembly into app/build/web, which it
# replaces.
#
#   tool/build_web.sh                                  Studio itself, served at /
#   tool/build_web.sh lib/viewer_main.dart /viewer/    the viewer (build_viewer.sh)
set -eu

target=${1:-lib/main.dart}
base=${2:-/}
studio=$(cd "$(dirname "$0")/.." && pwd)
cd "$studio/app"

# Flutter's web build rewrites the ignore file of a project without a web
# platform; keep the one in git.
ignore=$(mktemp)
cp .gitignore "$ignore"
trap 'cp "$ignore" .gitignore; rm -f "$ignore"' EXIT

flutter build web --wasm --release -t "$target" --base-href "$base" \
  --no-web-resources-cdn

# The service worker would keep an old page in a browser; the symbols of the
# engine are for its debugging.
rm -f build/web/flutter_service_worker.js
find build/web/canvaskit -name '*.symbols' -exec rm -f {} +
