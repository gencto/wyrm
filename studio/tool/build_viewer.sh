#!/bin/sh
# Builds the viewer of published views (ADR 0057) and, with a target, packs
# it where Studio looks for it (app/lib/common/viewer_root.dart).
#
#   tool/build_viewer.sh                      build only: app/build/web
#   tool/build_viewer.sh <Studio.app>         macOS bundle: Contents/Resources/viewer
#   tool/build_viewer.sh <bundle directory>   Linux, Windows: data/viewer
#
# With WYRM_VIEWER_BUILT=<directory> it packs that build instead of making one
# (the release workflow builds the viewer once for every platform).
#
# A development run needs no packing:
#   WYRM_VIEWER_ROOT=$PWD/app/build/web flutter run -t lib/dev.dart
set -eu

studio=$(cd "$(dirname "$0")/.." && pwd)

built=${WYRM_VIEWER_BUILT:-}
if [ -n "$built" ]; then
  [ -f "$built/index.html" ] || {
    echo "build_viewer: no viewer in $built" >&2
    exit 1
  }
else
  "$studio/tool/build_web.sh" lib/viewer_main.dart /viewer/
  built="$studio/app/build/web"
fi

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
cp -R "$built/." "$into/"
echo "viewer packed into $into ($(du -sh "$into" | cut -f1))"
