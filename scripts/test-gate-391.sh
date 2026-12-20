#!/usr/bin/env bash
# Offline checks of scripts/gate-391.sh: no app, no display.
# Its numbers hold under a language whose decimal mark is a comma (es_ES): run A on the owner's
# Mac stopped at "Parse error: bad expression" from bc, because awk printed "1,50" (20 Dec 2026).
set -u
root=$(cd "$(dirname "$0")/.." && pwd)
fail=0
check() { # <name> <want> <got>
  if [ "$2" = "$3" ]; then echo "ok $1"; else echo "not ok $1: want '$2', got '$3'"; fail=1; fi
}
for loc in C en_US.UTF-8 es_ES.UTF-8; do
  got=$(LC_ALL=$loc sh "$root/scripts/gate-391.sh" --check-numbers 2>&1)
  check "numbers under $loc" "cpu 61.75
percent 205.00" "$got"
done
exit "$fail"
