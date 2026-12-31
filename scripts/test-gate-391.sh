#!/usr/bin/env bash
# Offline checks of scripts/gate-391.sh: no app, no display.
# Its numbers hold under a language whose decimal mark is a comma (es_ES): run A on the owner's
# Mac stopped at "Parse error: bad expression" from bc, because awk printed "1,50" (20 Dec 2026).
set -u
# Nothing here reaches this Mac's windows, clipboard, keys or other apps.
# shellcheck source=scripts/offline-guard.sh
. "$(dirname "$0")/offline-guard.sh"
root=$(cd "$(dirname "$0")/.." && pwd)
fail=0
check() { # <name> <want> <got>
  if [ "$2" = "$3" ]; then echo "ok $1"; else echo "not ok $1: want '$2', got '$3'"; fail=1; fi
}
# A Mac without es_ES would fall back to C and pass without testing anything (review of PR 1152).
[ "$(LC_ALL=es_ES.UTF-8 awk 'BEGIN { printf "%.1f", 1.5 }')" = "1,5" ] ||
  { echo "not ok es_ES: this machine has no es_ES locale with a decimal comma"; exit 1; }
for loc in C en_US.UTF-8 es_ES.UTF-8; do
  got=$(LC_ALL=$loc sh "$root/scripts/gate-391.sh" --check-numbers --only sheet 2>&1)
  check "numbers under $loc" "cpu 61.75
percent 205.00" "$got"
done
exit "$fail"
