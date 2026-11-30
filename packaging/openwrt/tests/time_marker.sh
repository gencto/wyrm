#!/bin/sh
# Tests of the NTP hotplug script `20-wyrm-time` (ADR 0051 §3): it writes the time marker
# that the first start of the broker waits for, once NTP set the clock, and never again.
#
#   SH=dash packaging/openwrt/tests/time_marker.sh                    # a developer's machine
#   SH="busybox sh" packaging/openwrt/tests/time_marker.sh            # CI, as on the device
#
# SH   the shell that sources the script (default: sh), as hotplug-call does
#
# The script writes /var/run/wyrm/time-synced; the test runs a copy whose only change is
# that directory, moved below a temporary one.

set -u
LC_ALL=C
export LC_ALL

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
script=$root/packaging/openwrt/wyrmd/files/etc/hotplug.d/ntp/20-wyrm-time
SH=${SH:-sh}

work=$(mktemp -d "${TMPDIR:-/tmp}/wyrm-time.XXXXXX") || exit 1
trap 'rm -rf "$work"' EXIT

run=$work/run/wyrm
marker=$run/time-synced
sed "s|/var/run/wyrm|$run|g" "$script" > "$work/20-wyrm-time"
if grep -q /var/run/wyrm "$work/20-wyrm-time" || ! grep -q "$run" "$work/20-wyrm-time"; then
    echo "the copy of 20-wyrm-time does not write below $run" >&2
    exit 1
fi

failed=0
fail() {
    echo "  $*"
    failed=1
}

# event ACTION STRATUM: hotplug-call sources the script with the event in its
# environment (STRATUM `-`: not set); prints `after` when the script returned.
# shellcheck disable=SC2016 # "$1" is the script, expanded by the shell that sources it
source_it='. "$1"; echo after'
event() {
    if [ "$2" = - ]; then
        unset stratum
        ACTION="$1" $SH -c "$source_it" sh "$work/20-wyrm-time"
    else
        ACTION="$1" stratum="$2" $SH -c "$source_it" sh "$work/20-wyrm-time"
    fi
}

no_marker() { # no_marker WHAT
    [ ! -e "$marker" ] || fail "$1: the marker was written"
}

fresh() {
    rm -rf "$work/run"
}

while_the_clock_is_not_set_no_marker() {
    fresh
    out=$(event stratum 16)
    [ "$out" = after ] || fail "the script did not return: $out"
    no_marker "stratum 16"
    event periodic 16 > /dev/null
    no_marker "periodic, stratum 16"
    event step - > /dev/null
    no_marker "no stratum"
    event step abc > /dev/null 2>&1
    no_marker "stratum not a number"
    event unsync 2 > /dev/null
    no_marker "unsync"
}

the_first_set_clock_writes_the_marker() {
    fresh
    out=$(event step 2)
    [ "$out" = after ] || fail "the script did not return: $out"
    [ -f "$marker" ] || fail "no marker after a step to stratum 2"
}

the_marker_is_written_once() {
    fresh
    event stratum 3 > /dev/null
    [ -f "$marker" ] || { fail "no marker"; return; }
    # what the first event wrote stays: a later event neither rewrites nor empties it
    echo first > "$marker"
    for e in "stratum 1" "periodic 2" "step 4" "unsync 16" "stratum 16"; do
        # shellcheck disable=SC2086 # two words: the action and the stratum
        event $e > /dev/null
        [ "$(cat "$marker" 2> /dev/null)" = first ] || fail "rewritten by $e"
    done
}

for test in while_the_clock_is_not_set_no_marker the_first_set_clock_writes_the_marker \
    the_marker_is_written_once; do
    failed=0
    $test
    if [ "$failed" -eq 0 ]; then
        echo "ok   $test"
    else
        echo "FAIL $test"
        failures="${failures:-} $test"
    fi
done
if [ -n "${failures:-}" ]; then
    echo "failed:$failures" >&2
    exit 1
fi
echo "all tests passed ($SH)"
