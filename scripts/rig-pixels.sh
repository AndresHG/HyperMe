#!/bin/bash
# Spec 1192, slice 0 (issue 1200): the pixel sampler (`rig-windows pixels`) against its own
# fixture (rig/fixture/Capsule.swift), for live::pixel_sampler. Four runs, each a fixture window
# sampled into <work>/<case>.tsv; the verdict is pixels_verdict in scripts/rig-live-lib.sh.
#
#   bash scripts/rig-pixels.sh <rig-windows> <capsule fixture> <work folder>
#
#   inset     the capsule PIXELS_INSET pt inside every edge: never cut, its box where it is drawn
#   overflow  drawn past every edge: cut in every frame
#   slide     half as wide, sliding right at PIXELS_SLIDE pt a second: every display frame, the box
#             moving, and cut only once it reaches the right edge
#   fallback  as inset, with --fallback: the `screencapture -l` path a refused grant would take
#
# Opens windows: refuses to run anywhere but a GitHub-hosted macOS runner (rig/probe/guard.sh), as
# the fixture does on its own. Stops only the fixtures it started, by their pid.
set -uo pipefail

root=$(cd "$(dirname "$0")/.." && pwd -P)
# shellcheck source=rig/probe/guard.sh
. "$root/rig/probe/guard.sh"
rig_hosted_guard scripts/rig-pixels.sh

if [ $# -ne 3 ]; then
  echo "usage: bash scripts/rig-pixels.sh <rig-windows> <capsule fixture> <work folder>" >&2
  exit 2
fi
rw=$1
capsule=$2
mkdir -p "$3"
work=$(cd "$3" && pwd -P)
# shellcheck source=scripts/rig-live-lib.sh
. "$root/scripts/rig-live-lib.sh"

# sample <case> <inset> <fixture seconds> <sample seconds> [slide] [-- sampler flags...]
sample() {
  local name=$1 inset=$2 alive=$3 seconds=$4 slide="" fixture id=""
  shift 4
  if [ "${1:-}" != -- ] && [ $# -gt 0 ]; then slide=$1; shift; fi
  [ "${1:-}" = -- ] && shift
  "$capsule" "$PIXELS_W" "$PIXELS_H" "$inset" "$alive" ${slide:+"$slide"} > "$work/$name.fixture" 2>&1 &
  fixture=$!
  for _ in $(seq 1 50); do
    id=$(sed -n 's/^window \([0-9][0-9]*\)$/\1/p' "$work/$name.fixture")
    [ -n "$id" ] && break
    sleep 0.1
  done
  if [ -n "$id" ]; then
    "$rw" pixels "$id" "$seconds" "$work/$name.tsv" "$@" > "$work/$name.out" 2>&1 \
      || echo "# $name: the sampler exited $?: $(head -c 300 "$work/$name.out" | tr '\n' ' ')"
  else
    echo "# $name: the fixture showed no window in 5 s: $(head -c 300 "$work/$name.fixture" | tr '\n' ' ')"
  fi
  kill "$fixture" 2> /dev/null
  wait "$fixture" 2> /dev/null
}

sample inset "$PIXELS_INSET" 4 2
sample overflow -4 4 2
# From the first draw the capsule's right edge starts at INSET + W/2 (126 pt), reaches W (240 pt)
# after 1.9 s, and the capsule has left the window after 3.9 s; 2.5 s of samples from about 0.4 s
# end well before that.
sample slide "$PIXELS_INSET" 5 2.5 "$PIXELS_SLIDE"
sample fallback "$PIXELS_INSET" 4 2 -- --fallback
