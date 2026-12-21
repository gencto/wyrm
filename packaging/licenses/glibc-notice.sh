#!/bin/sh
# The notice of the GNU C Library for a static glibc build (ADR 0055, amendment 2026-12-21).
#
#   packaging/licenses/glibc-notice.sh <rust target triple> <out dir>
#
# Run it on the host that links the binary, before or after the build (nothing installs a
# package in between): it reads the glibc of that host's package database (dpkg; Debian or Ubuntu), the one the `-gnu` target with
# `+crt-static` took its `libc.a` from (`libc6-dev`, or `libc6-dev-<arch>-cross` for a cross
# build). It writes three files into <out dir>:
#
#   NOTICE-glibc.txt     that the program is linked statically with glibc, which glibc (the
#                        package, its version and its source package as dpkg names them),
#                        where that source is, and how to link the program again
#   LGPL-2.1.txt         the GNU Lesser General Public License 2.1 (packaging/licenses)
#   glibc-copyright.txt  the copyright file of the glibc package
#
# A target that is not `*-linux-gnu*` (musl, macOS) links no glibc: nothing is written and the
# script says so. Any value it cannot find fails it, so a release job that runs it cannot ship
# a glibc build without its notice.
#
# Environment: WYRM_REVISION (the commit; else GITHUB_SHA, else `git rev-parse HEAD` when the
# tree is a checkout), WYRM_SOURCE (default https://github.com/gencto/wyrm).
set -eu

die() {
    echo "glibc-notice: $*" >&2
    exit 1
}

[ $# -eq 2 ] || die "usage: glibc-notice.sh <rust target triple> <out dir>"
triple=$1
out=$2
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)

case $triple in
*-linux-gnu*) ;;
*)
    echo "glibc-notice: $triple links no glibc: no notice"
    exit 0
    ;;
esac

case $triple in
x86_64-*) arch=amd64 ;;
aarch64-*) arch=arm64 ;;
armv7-*-gnueabihf | arm-*-gnueabihf) arch=armhf ;;
i686-* | i586-*) arch=i386 ;;
riscv64gc-*) arch=riscv64 ;;
*) die "$triple: no Debian architecture known for it" ;;
esac

command -v dpkg-query >/dev/null 2>&1 || die "no dpkg-query: run it on the Debian or Ubuntu host of the build"
host=$(dpkg --print-architecture)

installed() {
    dpkg-query -W -f='${db:Status-Status}' "$1" 2>/dev/null | grep -qx installed
}

# the package whose libc.a the linker took
if [ "$arch" = "$host" ]; then
    pkg="libc6-dev:$arch"
elif installed "libc6-dev-$arch-cross"; then
    pkg="libc6-dev-$arch-cross"
else
    pkg="libc6-dev:$arch"
fi
installed "$pkg" || die "$pkg is not installed: is this the host that linked the $triple build?"

field() { dpkg-query -W -f="\${$1}" "$pkg"; }
name=$(field binary:Package)
version=$(field Version)
source=$(field source:Package)
source_version=$(field source:Version)
for v in "$name" "$version" "$source" "$source_version"; do
    [ -n "$v" ] || die "$pkg: dpkg names no package, version or source package"
done

# the distribution and its archive of source packages (every version is kept there)
[ -r /etc/os-release ] || die "no /etc/os-release"
# shellcheck source=/dev/null
os_id=$(. /etc/os-release && echo "${ID:-}")
# shellcheck source=/dev/null
os_name=$(. /etc/os-release && echo "${PRETTY_NAME:-${ID:-}}")
source_url() {
    case $os_id in
    ubuntu) echo "https://launchpad.net/ubuntu/+source/$1/$2" ;;
    debian) echo "https://snapshot.debian.org/package/$1/$2/" ;;
    *) die "distribution '$os_id': no archive of source packages known for it" ;;
    esac
}
url=$(source_url "$source" "$source_version")
# a cross package (`libc6-dev-armhf-cross`) is built from `cross-toolchain-base`, which takes
# glibc's own source package at the version its own version starts with (`2.39-0ubuntu8.6cross1`)
glibc_line=""
if [ "$source" != glibc ]; then
    glibc_version=$(echo "$version" | sed 's/cross[0-9]*$//')
    [ -n "$glibc_version" ] && [ "$glibc_version" != "$version" ] ||
        die "$pkg $version: built from $source, and its version names no glibc version"
    glibc_line="  glibc source  glibc $glibc_version, $(source_url glibc "$glibc_version")
                (the source package $source builds $name from it)
"
fi

# the copyright file of the package (each Debian package has one)
copyright=""
for f in "/usr/share/doc/${name%%:*}/copyright" $(dpkg-query -L "$pkg" 2>/dev/null | grep '/copyright$' || true) \
    /usr/share/doc/libc6/copyright; do
    if [ -s "$f" ]; then
        copyright=$f
        break
    fi
done
[ -n "$copyright" ] || die "$pkg: no copyright file"

wyrm_source=${WYRM_SOURCE:-https://github.com/gencto/wyrm}
revision=${WYRM_REVISION:-${GITHUB_SHA:-}}
if [ -z "$revision" ] && command -v git >/dev/null 2>&1; then
    revision=$(git -C "$root" rev-parse HEAD 2>/dev/null || true)
fi
wyrm_version=""
if [ -r "$root/Cargo.toml" ]; then
    wyrm_version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version *= *"\([^"]*\)".*/\1/p' "$root/Cargo.toml")
fi
at="${wyrm_version:+version $wyrm_version}${revision:+${wyrm_version:+, }commit $revision}"
flags=$(echo "$triple" | tr 'a-z-' 'A-Z_')

[ -s "$here/LGPL-2.1.txt" ] || die "no $here/LGPL-2.1.txt"
mkdir -p "$out"
cp "$here/LGPL-2.1.txt" "$out/LGPL-2.1.txt"
cp "$copyright" "$out/glibc-copyright.txt"
cat > "$out/NOTICE-glibc.txt" <<EOF
WYRM for $triple and the GNU C Library

The WYRM programs of this build ($triple) are linked
statically with the GNU C Library (glibc). glibc is free software under the
GNU Lesser General Public License, version 2.1 or (at your option) any later
version. LGPL-2.1.txt beside this file holds that licence, and
glibc-copyright.txt the copyright file of the glibc package the build took.

The glibc of this build (as the build host's package database names it):

  package       $name $version ($os_name)
  source        $source $source_version, $url
${glibc_line}
To use another glibc, or a changed one, link the programs again from their
source. WYRM's own source is public under the Apache License 2.0:
$wyrm_source${at:+ ($at)}. The same build:

  CARGO_TARGET_${flags}_RUSTFLAGS="-C target-feature=+crt-static" \\
    cargo build --locked --release --target $triple -p <package>

takes the libc.a of the glibc installed on the host; without the flag the
programs are linked dynamically against the glibc of the system that runs
them (ADR 0055 in the source tree says what each build uses).
EOF
for f in NOTICE-glibc.txt LGPL-2.1.txt glibc-copyright.txt; do
    [ -s "$out/$f" ] || die "$out/$f is empty"
done
echo "glibc-notice: $triple: $name $version (source $source $source_version) -> $out"
