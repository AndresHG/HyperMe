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

# R-10: a check unreliable on a second night within seven days is due for the quarantine. Its
# earlier night may be on this issue or on one closed since, so every issue with the title is read.
flaky=$(sed -n 's/^- live::\([a-z_]*\): unreliable (red, then ok on the retry)$/\1/p' <<< "$body")
if [ -n "$flaky" ]; then
  now=${LIVE_REPORT_NOW:-$(date -u +%Y-%m-%dT%H:%M:%SZ)}
  earlier=$("$gh" issue list --state all --label harness --limit 30 --json number,title,createdAt,body,comments \
    | jq -r --arg t "$title" --arg now "$now" '
        ($now | fromdateiso8601) as $n
        | [.[] | select(.title == $t)
           | ({createdAt, body}), (.comments[]? | {createdAt, body})]
        | .[] | select(($n - (.createdAt | fromdateiso8601)) <= 7 * 86400) | .body') || earlier=""
  while read -r c; do
    [ -n "$c" ] || continue
    if grep -qxF -- "- live::$c: unreliable (red, then ok on the retry)" <<< "$earlier"; then
      body=$(printf '%s\n- live::%s: unreliable twice in 7 days: quarantine due (spec 671 R-10)' "$body" "$c")
    fi
  done <<< "$flaky"
fi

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
