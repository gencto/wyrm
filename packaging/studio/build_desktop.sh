#!/usr/bin/env bash
# Builds Studio for this computer's platform, packs the viewer in, starts it
# once and leaves one archive in a directory.
#
#   build_desktop.sh <platform> <name> <out>
#
#   platform   macos-universal | windows-x64 | linux-x64 | linux-arm64
#   name       the archive's name without its extension, and its folder's
#   out        where the archive goes
#
# WYRM_VIEWER_BUILT names a viewer that is built already (studio/tool/build_viewer.sh).
set -eu
platform=$1 name=$2
mkdir -p "$3"
out=$(cd "$3" && pwd)
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
cd "$repo/studio/app"

case "$platform" in
  macos-universal)
    flutter build macos --release
    app="$stage/WYRM Studio.app"
    ditto "build/macos/Build/Products/Release/WYRM Studio.app" "$app"
    "$repo/studio/tool/build_viewer.sh" "$app"
    # The viewer is a new file under the seal, so the app is signed again: ad hoc,
    # with the entitlements of a release (Xcode's ad-hoc build adds a debugger's).
    codesign --force --sign - --entitlements macos/Runner/Release.entitlements "$app"
    codesign --verify --deep --strict "$app"
    [ "$(lipo -archs "$app/Contents/MacOS/WYRM Studio")" = "x86_64 arm64" ]
    "$here/smoke_desktop.sh" "$app/Contents/MacOS/WYRM Studio"
    ditto -c -k --keepParent "$app" "$out/$name.zip"
    ;;
  windows-x64)
    flutter build windows --release
    mkdir "$stage/$name"
    cp -R build/windows/x64/runner/Release/. "$stage/$name/"
    "$repo/studio/tool/build_viewer.sh" "$stage/$name"
    # The C++ runtime beside the program: a fresh Windows has none.
    vs=$(cygpath -u "$("$(cygpath -u "${PROGRAMFILES:-C:\\Program Files} (x86)")/Microsoft Visual Studio/Installer/vswhere.exe" -latest -products '*' -property installationPath | tr -d '\r')")
    crt=$(ls -d "$vs"/VC/Redist/MSVC/*/x64/Microsoft.VC*.CRT | sort -V | tail -1)
    cp "$crt/msvcp140.dll" "$crt/vcruntime140.dll" "$crt/vcruntime140_1.dll" "$stage/$name/"
    cp "$repo/LICENSE" "$stage/$name/LICENSE.txt"
    "$here/smoke_desktop.sh" "$stage/$name/wyrm_studio.exe"
    (cd "$stage" && 7z a -bso0 -tzip "$(cygpath -w "$out")\\$name.zip" "$name")
    ;;
  linux-x64 | linux-arm64)
    flutter build linux --release
    cp -R "build/linux/${platform#linux-}/release/bundle" "$stage/$name"
    "$repo/studio/tool/build_viewer.sh" "$stage/$name"
    cp "$repo/LICENSE" "$stage/$name/"
    LIBGL_ALWAYS_SOFTWARE=1 xvfb-run -a "$here/smoke_desktop.sh" "$stage/$name/wyrm_studio"
    tar -C "$stage" --owner=0 --group=0 -czf "$out/$name.tar.gz" "$name"
    ;;
  *)
    echo "build_desktop: unknown platform $platform" >&2
    exit 1
    ;;
esac
ls -l "$out"
