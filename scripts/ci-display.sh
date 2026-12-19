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
#          display is awake, 10 when none is, anything else when it cannot tell. Tests give a
#          stand-in.
#
#   sh scripts/ci-display.sh >> "$GITHUB_OUTPUT"
set -u

here=$(cd "$(dirname "$0")" && pwd -P)
if [ -n "${PROBE:-}" ]; then
  # shellcheck disable=SC2086  # a stand-in command with its arguments
  said=$($PROBE 2>&1)
else
  said=$(swift "$here/ci-display.swift" 2>&1)
fi
status=$?
# Shown on the run's page: after a handoff the Swift job is green without having run a test.
handoff() {
  echo "::notice title=Swift tests handed over::$1; Native bubble (Swift, hosted Mac) runs them (issue 1111)." >&2
  echo "handoff=true"
}
case $status in
  0)
    echo "Display: awake ($said); the tests run here" >&2
    echo "handoff=false"
    ;;
  10)
    handoff "no display awake on the owner's Mac ($said)"
    ;;
  *)
    handoff "cannot tell whether a display is awake on the owner's Mac ($said)"
    ;;
esac
