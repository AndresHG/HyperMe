#!/bin/sh
# Re-runs, once, the Mac jobs that were cancelled before a runner took them, in a run of one of the
# workflows of RERUN_WORKFLOWS in scripts/ci-runs-lib.sh (test system T-2, AC-7; issue 964, issue
# 977 AC-3, issue 1008). Hosted Mac runners are sometimes not given at all,
# and the job is then cancelled with no runner and no step; that says nothing about the code. Run
# by .github/workflows/rerun-cancelled.yml when such a run finishes, or by hand with a run id.
#
#   REPO=owner/name sh scripts/ci-rerun-cancelled.sh <run id>
#
# It re-runs (`gh run rerun <id> --failed`) only when all of these hold:
# - the run is a finished run of one of those workflows in this repository, from a head in this
#   repository (never a fork's pull request), and the newest run of that workflow on its branch. The branch name, which a fork chooses, is only ever passed as an argument
#   (encoded for the URL), never read by a shell;
# - the run did not end `cancelled`. GitHub ends a run `failure` when it gave a job no runner, and
#   `cancelled` when a person or a newer push cancelled the run; the jobs look the same in both, so
#   this is what keeps a run someone stopped on purpose stopped;
# - every job that did not pass or was not skipped is a Mac job (a `macos` label) that was
#   cancelled with no runner and no step, or the CI gate, which fails on such a job. A real failure beside it is never re-run: `--failed`
#   would re-run that too, and a second try could turn it green;
# - it is the run's first attempt. In a later attempt the same cancel fails this script with the
#   job named, and the run stays red (cancelled is never green): on master the morning report
#   names it (scripts/master-checks.sh report) and the tracking issue "Master checks are red"
#   gets it (master-report.yml), issue 977 AC-1 and AC-2.
# Anything it cannot read fails it (exit 1), so a broken look-up is seen, never a silent pass.
# GH names the `gh` command (tests give a fake). Needs jq, and a token that can re-run actions.
set -u

here=$(cd "$(dirname "$0")" && pwd -P)
# shellcheck source=scripts/ci-runs-lib.sh
. "$here/ci-runs-lib.sh"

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
fields=$(printf '%s' "$run" | jq -r '[.path, .status, (.run_attempt | tostring), .head_branch, .html_url, (.repository.full_name // ""), (.conclusion // ""), (.head_repository.full_name // "")] | join("\n")') \
  || broken "run $id is not what was expected"
path=$(printf '%s\n' "$fields" | sed -n 1p)
state=$(printf '%s\n' "$fields" | sed -n 2p)
attempt=$(printf '%s\n' "$fields" | sed -n 3p)
branch=$(printf '%s\n' "$fields" | sed -n 4p)
url=$(printf '%s\n' "$fields" | sed -n 5p)
owner=$(printf '%s\n' "$fields" | sed -n 6p)
conclusion=$(printf '%s\n' "$fields" | sed -n 7p)
head_owner=$(printf '%s\n' "$fields" | sed -n 8p)

[ "$owner" = "$repo" ] || broken "run $id is a run of '$owner', not of $repo"
# A fork's pull request runs here as a run of this repository: its head is someone else's, and
# its Mac minutes are not this script's to spend again (issue 977, review of PR 981).
if [ "$head_owner" != "$repo" ]; then
  echo "ci-rerun-cancelled: run $id is from '$head_owner', not from $repo; it is not re-run."
  exit 0
fi
file=${path#.github/workflows/}
case " $RERUN_WORKFLOWS " in
  *" $file "*) [ "$path" = ".github/workflows/$file" ] || broken "run $id is a run of '$path'" ;;
  *) broken "run $id is a run of '$path', not of a workflow in RERUN_WORKFLOWS ($RERUN_WORKFLOWS)" ;;
esac
case "$attempt" in "" | *[!0-9]*) broken "run $id has no attempt number ('$attempt')" ;; esac
if [ "$state" != completed ]; then
  echo "ci-rerun-cancelled: run $id has not finished ($state); nothing to do."
  exit 0
fi

# Before the jobs are read: a run cancelled at once has none.
if [ "$conclusion" = cancelled ]; then
  echo "ci-rerun-cancelled: run $id was cancelled as a whole, by a person or by a newer run; it is not re-run."
  exit 0
fi

jobs=$("$GH" api --paginate "repos/$repo/actions/runs/$id/attempts/$attempt/jobs?per_page=100") \
  || broken "the jobs of run $id, attempt $attempt, cannot be read"
kinds=$(printf '%s' "$jobs" | job_kinds) || broken "the jobs of run $id are not what was expected"
if [ -z "$kinds" ]; then
  case "$conclusion" in
    startup_failure | action_required)
      echo "ci-rerun-cancelled: run $id started no job ($conclusion); nothing to re-run."
      exit 0
      ;;
  esac
  broken "run $id has no jobs"
fi

unrun=$(kind_names unrun)
other=$(kind_names other)

if [ -z "$unrun" ]; then
  echo "ci-rerun-cancelled: run $id has no Mac job cancelled before a runner took it; nothing to do."
  exit 0
fi
if [ -n "$other" ]; then
  echo "ci-rerun-cancelled: run $id also has jobs that did not pass ($other); it stays red and is not re-run."
  exit 0
fi

encoded=$(printf '%s' "$branch" | jq -sRr @uri)
# still_newest: exits when a newer run of the same workflow on the branch exists. Asked again right before the
# re-run, since a re-run of an older run would cancel a newer one (CI cancels in progress).
still_newest() {
  newest=$("$GH" api "repos/$repo/actions/workflows/$file/runs?branch=$encoded&per_page=1") \
    || broken "the newest $file run of '$branch' cannot be read"
  newest_id=$(printf '%s' "$newest" | jq -r '.workflow_runs[0].id // empty') \
    || broken "the newest $file run of '$branch' is not what was expected"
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
