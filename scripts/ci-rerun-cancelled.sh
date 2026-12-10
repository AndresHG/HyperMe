#!/bin/sh
# Re-runs, once, the Mac jobs of a CI run that were cancelled before a runner took them (test
# system T-2, AC-7). Hosted Mac runners are sometimes not given at all, and the job is then
# cancelled with no runner and no step; that says nothing about the code. Run by
# .github/workflows/rerun-cancelled.yml when a CI run finishes, or by hand with a run id.
#
#   REPO=owner/name sh scripts/ci-rerun-cancelled.sh <run id>
#
# It re-runs (`gh run rerun <id> --failed`) only when all of these hold:
# - the run is a finished run of this repository's .github/workflows/ci.yml, and the newest CI
#   run of its branch. The branch name, which a fork chooses, is only ever passed as an argument
#   (encoded for the URL), never read by a shell;
# - every job that did not pass or was not skipped is a Mac job (a `macos` label) that was
#   cancelled with no runner and no step, or the CI gate, which fails on such a job. A real failure beside it is never re-run: `--failed`
#   would re-run that too, and a second try could turn it green;
# - it is the run's first attempt. In a later attempt the same cancel fails this script with the
#   job named, and the CI run stays red (cancelled is never green) for the morning report.
# Anything it cannot read fails it (exit 1), so a broken look-up is seen, never a silent pass.
# GH names the `gh` command (tests give a fake). Needs jq, and a token that can re-run actions.
set -u

GH=${GH:-gh}
repo=${REPO:-}
id=${1:-}

case "$id" in "" | *[!0-9]*)
  echo "ci-rerun-cancelled: give a run id (a number), not '$id'" >&2
  exit 2
  ;;
esac
[ -n "$repo" ] || { echo "ci-rerun-cancelled: set REPO=owner/name" >&2; exit 2; }

broken() {
  echo "ci-rerun-cancelled: $1" >&2
  exit 1
}

run=$("$GH" api "repos/$repo/actions/runs/$id") || broken "run $id cannot be read"
fields=$(printf '%s' "$run" | jq -r '[.path, .status, (.run_attempt | tostring), .head_branch, .html_url, (.repository.full_name // ""), (.conclusion // "")] | join("\n")') \
  || broken "run $id is not what was expected"
path=$(printf '%s\n' "$fields" | sed -n 1p)
state=$(printf '%s\n' "$fields" | sed -n 2p)
attempt=$(printf '%s\n' "$fields" | sed -n 3p)
branch=$(printf '%s\n' "$fields" | sed -n 4p)
url=$(printf '%s\n' "$fields" | sed -n 5p)
owner=$(printf '%s\n' "$fields" | sed -n 6p)
conclusion=$(printf '%s\n' "$fields" | sed -n 7p)

[ "$owner" = "$repo" ] || broken "run $id is a run of '$owner', not of $repo"
[ "$path" = .github/workflows/ci.yml ] || broken "run $id is a run of '$path', not of CI"
case "$attempt" in "" | *[!0-9]*) broken "run $id has no attempt number ('$attempt')" ;; esac
if [ "$state" != completed ]; then
  echo "ci-rerun-cancelled: run $id has not finished ($state); nothing to do."
  exit 0
fi

jobs=$("$GH" api --paginate "repos/$repo/actions/runs/$id/attempts/$attempt/jobs?per_page=100") \
  || broken "the jobs of run $id, attempt $attempt, cannot be read"
# Each job: `unrun` (a Mac job cancelled with no runner and no step), `ok` (passed, skipped or
# neutral), `gate` (the CI gate failed: it judges the jobs it needs, and `--failed` re-runs it
# after them) or `other`, then its name, with any tab or line break made a space so that no
# name can pass for a line of its own. Pages of the list come as separate objects.
kinds=$(printf '%s' "$jobs" | jq -r -s '.[].jobs[]
  | (if (.conclusion == "success" or .conclusion == "skipped" or .conclusion == "neutral") then "ok"
     elif (.conclusion == "cancelled" and ((.runner_name // "") == "") and ((.steps // []) | length) == 0
           and any(.labels[]?; test("macos"))) then "unrun"
     elif (.name == "CI gate" and .conclusion == "failure") then "gate"
     else "other" end) + "\t" + (.name | gsub("[\t\n\r]"; " "))') \
  || broken "the jobs of run $id are not what was expected"
if [ -z "$kinds" ]; then
  case "$conclusion" in
    startup_failure | action_required)
      echo "ci-rerun-cancelled: run $id started no job ($conclusion); nothing to re-run."
      exit 0
      ;;
  esac
  broken "run $id has no jobs"
fi

# names <kind>: the names of the jobs of that kind, joined by "; " (a job's name may hold commas).
names() { printf '%s\n' "$kinds" | awk -F '\t' -v k="$1" '$1 == k { printf "%s%s", sep, $2; sep = "; " }'; }
unrun=$(names unrun)
other=$(names other)

if [ -z "$unrun" ]; then
  echo "ci-rerun-cancelled: run $id has no Mac job cancelled before a runner took it; nothing to do."
  exit 0
fi
if [ -n "$other" ]; then
  echo "ci-rerun-cancelled: run $id also has jobs that did not pass ($other); it stays red and is not re-run."
  exit 0
fi

encoded=$(printf '%s' "$branch" | jq -sRr @uri)
# still_newest: exits when a newer CI run of the branch exists. Asked again right before the
# re-run, since a re-run of an older run would cancel a newer one (CI cancels in progress).
still_newest() {
  newest=$("$GH" api "repos/$repo/actions/workflows/ci.yml/runs?branch=$encoded&per_page=1") \
    || broken "the newest CI run of '$branch' cannot be read"
  newest_id=$(printf '%s' "$newest" | jq -r '.workflow_runs[0].id // empty') \
    || broken "the newest CI run of '$branch' is not what was expected"
  if [ "$newest_id" != "$id" ]; then
    echo "ci-rerun-cancelled: run $newest_id is newer than run $id on '$branch'; nothing to re-run."
    exit 0
  fi
}
still_newest

if [ "$attempt" -gt 1 ]; then
  echo "::error::$unrun cancelled before a runner took it, in attempt $attempt of run $id (an attempt after the first is never re-run); the run stays red: $url"
  exit 1
fi
still_newest
"$GH" run rerun "$id" --failed --repo "$repo" || broken "GitHub refused to re-run run $id"
echo "ci-rerun-cancelled: re-ran $unrun of run $id (cancelled before a runner took it): $url"
