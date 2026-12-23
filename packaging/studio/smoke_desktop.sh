#!/usr/bin/env bash
# Starts a packed Studio and checks that it still runs after 15 s: a missing
# library or a broken signature ends it at once.
#
#   smoke_desktop.sh <program>
set -eu
log=$(mktemp)
"$1" > "$log" 2>&1 &
pid=$!
sleep 15
if kill -0 "$pid" 2> /dev/null; then
  kill "$pid" 2> /dev/null || true
  echo "$1 runs"
  exit 0
fi
code=0
wait "$pid" || code=$?
echo "$1 ended with $code:" >&2
cat "$log" >&2
exit 1
