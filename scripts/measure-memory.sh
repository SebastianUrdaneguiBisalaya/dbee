#!/bin/sh
# Measures the memory of dbee on macOS, as Activity Monitor counts it (physical
# footprint): the app plus the WebKit processes that draw its interface. WebKit
# runs them as system services, not as children of the app, so they are found
# as the ones that appear when the script opens dbee.
#
# Usage: scripts/measure-memory.sh [path to dbee.app]
set -eu

app="${1:-/Applications/dbee.app}"
target_mb=150

if [ "$(uname)" != "Darwin" ]; then
  echo "This script measures the macOS app only." >&2
  exit 1
fi
if [ ! -d "$app" ]; then
  echo "dbee not found at $app. Pass the path to dbee.app." >&2
  exit 1
fi
if pgrep -f "$app/Contents/MacOS/" >/dev/null; then
  echo "Quit dbee first, so the script can tell its WebKit processes apart." >&2
  exit 1
fi

webkit() { pgrep -f 'com\.apple\.WebKit\.' | sort || true; }
before=$(mktemp)
trap 'rm -f "$before"' EXIT
webkit >"$before"

open -n "$app"
pid=""
for _ in 1 2 3 4 5 6 7 8 9 10; do
  sleep 1
  pid=$(pgrep -n -f "$app/Contents/MacOS/" || true)
  [ -n "$pid" ] && break
done
if [ -z "$pid" ]; then
  echo "dbee did not start." >&2
  exit 1
fi
# Gives WebKit time to start the processes of the window.
sleep 3

echo "dbee is open. Bring it to the state to measure, leave it idle for a few"
echo "seconds, then press Enter here. Press Ctrl-C when done."

while read -r _; do
  if ! kill -0 "$pid" 2>/dev/null; then
    echo "dbee is no longer running." >&2
    exit 1
  fi
  # The WebKit processes that were not running before dbee opened.
  pids="$pid $(webkit | comm -13 "$before" -)"
  args=""
  for p in $pids; do args="$args -p $p"; done
  # shellcheck disable=SC2086 # one -p flag per process.
  footprint --noCategories -f bytes $args 2>/dev/null | awk -v target="$target_mb" '
    /Footprint: [0-9]+ B/ && !/Summary/ {
      name = $1
      for (i = 1; i <= NF; i++) if ($i == "Footprint:") bytes = $(i + 1)
      printf "  %-40s %8.1f MB\n", name, bytes / 1048576
      total += bytes
    }
    END {
      mb = total / 1048576
      printf "  %-40s %8.1f MB  (target: under %d MB) %s\n", "Total", mb, target, (mb < target ? "OK" : "OVER")
    }'
  echo "Press Enter to measure again, or Ctrl-C to stop."
done
