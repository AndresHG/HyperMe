#!/bin/bash
# Issue 507: the made-up burst of run-claude-code.sh alone, with its recording and its judgement (record-lib.sh,
# claude-code-verdict.sh), to see without Claude Code whether tcpdump loses nothing on GitHub's Mac. It runs
# tcpdump as root, so rig/probe/guard.sh stops it anywhere else.
#
#   rig/probe/run-burst.sh OUT
#
# Says only numbers, and ends red unless the burst holds.
set -uo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=rig/probe/guard.sh
. "$here/guard.sh" || exit 2
rig_hosted_guard run-burst.sh
# shellcheck source=rig/probe/claude-code-verdict.sh
. "$here/claude-code-verdict.sh"
# shellcheck source=rig/probe/record-lib.sh
. "$here/record-lib.sh"

out="${1:?usage: run-burst.sh OUT}"
# A recording of an earlier run would count as this one's.
if [ -n "$(ls -A "$out" 2> /dev/null)" ]; then echo "$out is not empty" >&2; exit 2; fi
mkdir -p "$out"
trap watch_ends EXIT

word=void
if whole_burst; then word=holds; fi
printf 'The burst: %s. Needed: %s packets in %s s, and 0 dropped.\n\nVerdict: **%s**\n' \
  "$burst_found" "$burst_least" "$burst_seconds" "$word" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
[ "$word" = holds ]
