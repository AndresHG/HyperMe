#!/bin/sh
# Spec 1364, slice 0: which way of showing the black pill is as soon and as light as today's. Not
# merged. On the maintainer's Mac, with nothing else running, on a lit and unlocked screen.
#
#   cargo build --release -p hyperme-app --features custom-protocol,gate391
#   scripts/pill-spike.sh --out DIR [--part time|cost] [path/to/hyperme]
#
# `time`: 4 blocks of the three ways, 40 taps each, about 17 minutes. `cost`: 2 of the gate's
# six-minute runs per way, about 37 minutes. Each run is one copy, started and stopped by its pid in
# scripts/gate-391.sh. A run that does not count is repeated once. A part can be run another day
# into the same folder; the report reads what is there.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=""
part="time cost"
app="target/release/hyperme"
while [ $# -gt 0 ]; do
  case "$1" in
    --out) out="$2"; shift 2 ;;
    --part) part="$2"; shift 2 ;;
    *) app="$1"; shift ;;
  esac
done
[ -n "$out" ] || { echo "Say where the numbers go: --out DIR." >&2; exit 1; }
[ -x "$app" ] || { echo "No app at $app." >&2; exit 1; }
mkdir -p "$out"

# Behind the lock, or with the display asleep, nothing is drawn as the owner sees it.
lit() {
  ! ioreg -n Root -d1 -a | grep -A1 CGSSessionScreenIsLocked | grep -q '<true/>' &&
    /usr/bin/python3 -I -c 'import ctypes, sys
cg = ctypes.CDLL("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics")
sys.exit(1 if cg.CGDisplayIsAsleep(cg.CGMainDisplayID()) else 0)'
}
load() { sysctl -n vm.loadavg | awk '{ print $2 }'; }

child=""
# shellcheck disable=SC2329 # called by the traps below
stop() {
  trap '' INT TERM
  # The gate's own trap stops the copy by its pid and puts the config back; so does its watcher
  # when the gate itself is killed.
  [ -n "$child" ] && kill "$child" 2>/dev/null && wait "$child" 2>/dev/null
  exit "$1"
}
trap 'stop 130' INT
trap 'stop 143' TERM
# Killed with -9, this script runs no trap: a sleeping watcher then stops the gate, by its pid.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkfifo "$work/alive"
# shellcheck disable=SC2094 # opened by both ends, not read and written
(
  trap '' INT TERM HUP
  cat "$work/alive" >/dev/null
  [ -d "$work" ] || exit 0
  gate=$(cat "$work/pid" 2>/dev/null || true)
  case "$(ps -o args= -p "${gate:-0}" 2>/dev/null)" in *gate-391.sh*) kill "$gate" ;; esac
  rm -rf "$work"
) </dev/null >/dev/null 2>&1 &
exec 8>"$work/alive"

once() {
  run="$out/$1"
  rm -rf "$run"; mkdir -p "$run"
  lit || { echo "The screen is locked or asleep: stopped before $1." >&2; exit 1; }
  before=$(load)
  case "$1" in
    time-*) "$here/gate-391.sh" --only taps --pill "$2" --raw "$run" "$app" >/dev/null 8>&- & ;;
    *) "$here/gate-391.sh" --only hyper --watch --pill "$2" --raw "$run" "$app" >/dev/null 8>&- & ;;
  esac
  child=$!; echo "$child" > "$work/pid"
  wait "$child" || { child=""; echo "$1: the copy stopped early." >&2; return 1; }
  child=""
  lit || { echo "The screen was locked or slept during $1: stopped." >&2; rm -rf "$run"; exit 1; }
  echo "$before $(load) $(sysctl -n hw.logicalcpu)" > "$run/load"
  /usr/bin/python3 -I "$here/pill-spike.py" run "$run" >&2
}
run() {
  echo "$1" >&2
  once "$1" "$2" || { echo "$1: once more" >&2; once "$1" "$2" || true; }
}

printf -- '- Machine: %s, %s, macOS %s\n- Build: %s, release with gate391\n- Date: %s\n' \
  "$(sysctl -n hw.model)" "$(sysctl -n machdep.cpu.brand_string)" "$(sw_vers -productVersion)" \
  "$(git rev-parse --short HEAD)" "$(date +%Y-%m-%d)" > "$out/machine"
for p in $part; do
  if [ "$p" = time ]; then
    block=1
    for order in "today child wide" "child wide today" "wide today child" "today wide child"; do
      for way in $order; do run "time-$way-$block" "$way"; done
      block=$((block + 1))
    done
  else
    for way in today child wide; do run "cost-$way-1" "$way"; done
    for way in wide child today; do run "cost-$way-2" "$way"; done
  fi
done
/usr/bin/python3 -I "$here/pill-spike.py" report "$out" | tee "$out/report.md"
