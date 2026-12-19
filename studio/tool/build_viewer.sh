#!/bin/sh
# Builds the viewer of published views (ADR 0057) and, with a target, packs
# it where Studio looks for it (app/lib/common/viewer_root.dart).
#
#   tool/build_viewer.sh                      build only: app/build/web
#   tool/build_viewer.sh <Studio.app>         macOS bundle: Contents/Resources/viewer
#   tool/build_viewer.sh <bundle directory>   Linux, Windows: data/viewer
#
# A development run needs no packing:
#   WYRM_VIEWER_ROOT=$PWD/app/build/web flutter run -t lib/dev.dart
set -eu

studio=$(cd "$(dirname "$0")/.." && pwd)
cd "$studio/app"

# Flutter's web build rewrites the ignore file of a project without a web
# platform; keep the one in git.
ignore=$(mktemp)
cp .gitignore "$ignore"
trap 'cp "$ignore" .gitignore; rm -f "$ignore"' EXIT

flutter build web --wasm --release -t lib/viewer_main.dart --base-href /viewer/ \
  --no-web-resources-cdn

[ $# -eq 0 ] && exit 0

case "$1" in
  *.app) into="$1/Contents/Resources/viewer" ;;
  *) into="$1/data/viewer" ;;
esac
[ -d "$(dirname "$into")" ] || {
  echo "build_viewer: $(dirname "$into") is not there: build Studio first" >&2
  exit 1
}
rm -rf "$into"
mkdir -p "$into"
cp -R build/web/. "$into/"
# The service worker would keep an old viewer in a browser.
rm -f "$into/flutter_service_worker.js"
echo "viewer packed into $into ($(du -sh "$into" | cut -f1))"
