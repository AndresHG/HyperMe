#!/bin/sh
# Tests rig/probe/children-verdict.sh (issue 507). The costly mistake: "a program does not get the
# app's permissions", said by a run that could not have seen it.
#
#   sh rig/probe/test-children-verdict.sh
set -eu
# shellcheck source=rig/probe/children-verdict.sh
. "$(dirname "$0")/children-verdict.sh"
failures=0
expect() { # want why arguments...
  want="$1" why="$2"
  shift 2
  got=$(children_verdict "$@")
  if [ "$got" = "$want" ]; then echo "ok $why"; else
    echo "not ok $why (wanted $want, got $got)"
    failures=$((failures + 1))
  fi
}
expect way-out "it gets them, and one let go does not" yes - patm patm - -
expect void "an ordinary start passes on the microphone only" yes - patm m - -
expect void "only the one behind the agent gets them" yes - - patm - -
expect no-way-out "one let go still hears" yes - patm patm m -
expect no-way-out "one behind an agent let go still reads" yes - patm patm - a
expect separate "it never gets them" yes - - - - -
expect void "the app held none, so nothing could be passed on" no - - - - -
expect void "a program of an app without them has some" yes pa patm patm - -
expect void "a check that gave no answer" yes - patm patm '?' -
[ "$failures" -eq 0 ]
