#!/bin/sh
# Decides whether the Swift job on the owner's Mac hands its tests to a hosted Mac (issue 1111):
# AppKit runs no window animation while every display sleeps, so on a Mac whose display is asleep
# the bubble's glide test (testARealGlideEndsThroughItsCompletion) can never pass. Prints
# `handoff=false` when a display is awake and `handoff=true` otherwise, for $GITHUB_OUTPUT, and
# why on stderr. Anything it cannot tell hands off: the hosted Mac always has a display awake.
# It never fails.
#
# Reads:
#   PROBE  the command that answers (default `swift scripts/ci-display.swift`): exit 0 when a
#          display is awake, 1 when none is, anything else when it cannot tell. Tests give a
#          stand-in.
#
#   sh scripts/ci-display.sh >> "$GITHUB_OUTPUT"
set -u

here=$(cd "$(dirname "$0")" && pwd -P)
said=$(${PROBE:-swift "$here/ci-display.swift"} 2>&1)
case $? in
  0)
    echo "Display: awake ($said); the tests run here" >&2
    echo "handoff=false"
    ;;
  1)
    echo "Display: asleep ($said); the tests go to a hosted Mac" >&2
    echo "handoff=true"
    ;;
  *)
    echo "Display: cannot tell ($said); the tests go to a hosted Mac" >&2
    echo "handoff=true"
    ;;
esac
