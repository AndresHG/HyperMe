#!/bin/bash
# Spec 671 AC-32 (slice 8b): the tracking issue of the nightly live job. Run by
# .github/workflows/live-report.yml after a scheduled "Live rig" run on master, with that run's
# `live-verdict` artifact (night.txt: red, green or unreliable; body.md: check names and numbers
# only, from scripts/rig-live-lib.sh's tracking_body). One issue with this exact title: a red or
# unreliable night opens it, or adds to it when it is open; a green night closes it. A run that
# left no verdict is a red night.
#
#   bash scripts/live-report.sh <verdict folder>
#
# GH names the gh command (a stand-in in scripts/test-rig-live.sh); RUN_URL is the run's page.
# scripts/nightly-jobs.txt names the same title, which the version gate's R-3 and the morning
# report read. Posts nothing to any app, starts nothing; reads and writes GitHub issues only.
set -uo pipefail

root=$(cd "$(dirname "$0")/.." && pwd -P)
title="Nightly rig is red"
gh=${GH:-gh}
v=$1
run=${RUN_URL:-}

# shellcheck source=scripts/rig-e2e-lib.sh
. "$root/scripts/rig-e2e-lib.sh"
# shellcheck source=scripts/rig-live-lib.sh
. "$root/scripts/rig-live-lib.sh"

word=$(cat "$v/night.txt" 2> /dev/null)
case "$word" in
  red | green | unreliable) body=$(cat "$v/body.md" 2> /dev/null) ;;
  *)
    word=red
    body="The run left no verdict: it stopped before its checks were judged."
    ;;
esac

open=$("$gh" issue list --state open --label harness --limit 100 --json number,title \
  | jq -r --arg t "$title" '[.[] | select(.title == $t) | .number] | first // empty') || {
  echo "could not list the open issues" >&2
  exit 1
}
action=$(tracking_action "$word" "$open") || exit 1

case "$word" in
  red) head="A red night." ;;
  unreliable) head="Green, but only on the retry: these checks are unreliable (spec 671 R-10)." ;;
  green) head="Green at the first try." ;;
esac
text=$(printf '%s Run: %s\n\n%s\n' "$head" "$run" "$body")

case "$action" in
  open) "$gh" issue create --title "$title" --label harness --body "$text" ;;
  comment\ *) "$gh" issue comment "${action#comment }" --body "$text" ;;
  close\ *) "$gh" issue close "${action#close }" --comment "$text" ;;
  nothing) echo "green, and no tracking issue is open" ;;
esac
