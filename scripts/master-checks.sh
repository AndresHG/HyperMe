#!/bin/sh
# Master's health beyond the nightly jobs (issue 977; the audit of PR 972, items 2 and 3).
#
#   REPO=owner/name sh scripts/master-checks.sh report
#     The morning report's section on master's head commit (AC-1): every workflow run on it
#     started by push or schedule, the newest of each workflow, with its conclusion, attempt, a
#     word (green, running or red) and its link; then the open tracking issue, if any; then one
#     line, `Master: green`, `Master: running` or `Master: red (<every red thing>)`. A failed,
#     timed out, unstarted or cancelled run is red: cancelled is never green. An open tracking
#     issue is red too: a workflow whose paths the head did not touch has no run on it, and its
#     red run would otherwise read green (review of PR 981). Exit 1 when anything is red, when the
#     head has no run, or when GitHub does not answer.
#
#   REPO=owner/name sh scripts/master-checks.sh track <run id>
#     Run by .github/workflows/master-report.yml when a run of a workflow that runs on push to
#     master finishes (AC-2). For a push run on master of this repository it reads that run and
#     the newest finished push run on master of every workflow, so a report run that GitHub
#     dropped from its queue costs nothing (review of PR 981). Each of those runs that failed,
#     timed out or did not start, or was cancelled while still the newest run of its workflow (in
#     a later attempt, or in the first with anything but Mac jobs no runner took, which
#     scripts/ci-rerun-cancelled.sh re-runs), is a line; the lines the one issue titled "Master
#     checks are red" (label harness) does not hold yet open it or are added to it. A cancel a
#     newer run replaced is no line. With no line, the issue is closed once every workflow's
#     newest finished push run on master is green. Every other branch, event or repository
#     writes nothing. The nightly jobs keep their own issues (scripts/nightly-jobs.txt).
#
# Lines hold workflow names, files, conclusions, short commits and links only. Anything it cannot
# read fails it (exit 1), never a silent pass. GH names the `gh` command (tests give a fake);
# REPO defaults to the repository of the folder it runs in. Needs jq.
set -u

here=$(cd "$(dirname "$0")" && pwd -P)
# shellcheck source=scripts/ci-runs-lib.sh
. "$here/ci-runs-lib.sh"

GH=${GH:-gh}
repo=${REPO:-"{owner}/{repo}"}
title="Master checks are red"

wrong() {
  echo "master-checks: $1" >&2
  exit 2
}
broken() {
  echo "master-checks: $1" >&2
  exit 1
}

# word <status> <conclusion>: green, running or red.
word() {
  if [ "$1" != completed ]; then
    echo running
    return
  fi
  case "$2" in
    success | skipped | neutral) echo green ;;
    *) echo red ;;
  esac
}

# open_issue: the open tracking issue as one line of JSON ({number, body}), or nothing.
open_issue() {
  list=$("$GH" api "repos/$repo/issues?state=open&labels=harness&per_page=100") || return 1
  printf '%s' "$list" | jq -c --arg t "$title" '[.[] | select(.title == $t) | {number, body: (.body // "")}] | first // empty'
}

report() {
  head=$("$GH" api "repos/$repo/commits/master" 2> /dev/null | jq -r '.sha // empty' 2> /dev/null)
  if [ -z "$head" ]; then
    echo "Master: red (could not ask GitHub for master's head)"
    exit 1
  fi
  echo "Master's head $(printf '%s' "$head" | cut -c1-7): every run started by push or schedule"
  runs=$("$GH" api "repos/$repo/actions/runs?branch=master&head_sha=$head&per_page=100") || {
    echo "Master: red (could not ask GitHub for the runs on master's head)"
    exit 1
  }
  # The newest run of each workflow on the head, by push or schedule: a re-run or a later night
  # replaces the earlier one. Tab-separated: name, file, status, conclusion, attempt, link.
  lines=$(printf '%s' "$runs" | jq -r '[.workflow_runs[] | select(.event == "push" or .event == "schedule")]
      | group_by(.path) | map(max_by(.id)) | sort_by(.name) | .[]
      | [(.name | gsub("[\t\n\r]"; " ")), (.path | sub("^\\.github/workflows/"; "")), .status,
         (.conclusion // "none"), (.run_attempt | tostring), .html_url] | join("\t")') || {
    echo "Master: red (the runs on master's head are not what was expected)"
    exit 1
  }
  if [ -z "$lines" ]; then
    echo "Master: red (no run on master's head started by push or schedule)"
    exit 1
  fi
  red=""
  running=""
  tab=$(printf '\t')
  while IFS="$tab" read -r name file status conclusion attempt url; do
    w=$(word "$status" "$conclusion")
    shown=$conclusion
    [ "$status" = completed ] || shown=$status
    echo "$name ($file): $shown, attempt $attempt, $w, $url"
    case "$w" in
      red) red="$red${red:+; }$name: $conclusion" ;;
      running) running=yes ;;
    esac
  done << EOF
$lines
EOF
  if ! found=$(open_issue); then
    echo "Master: red (could not ask GitHub for the tracking issue)"
    exit 1
  fi
  if [ -n "$found" ]; then
    issue=$(printf '%s' "$found" | jq -r .number)
    echo "Tracking issue: #$issue $title"
    red="$red${red:+; }tracking issue #$issue open"
  else
    echo "Tracking issue: none open"
  fi
  if [ -n "$red" ]; then
    echo "Master: red ($red)"
    exit 1
  fi
  if [ -n "$running" ]; then echo "Master: running"; else echo "Master: green"; fi
}

# line_of <run json>: the issue's line for a run.
line_of() {
  printf '%s' "$1" | jq -r --arg what "$2" '"\(.name | gsub("[\t\n\r]"; " ")) (\(.path | sub("^\\.github/workflows/"; ""))): \($what) on master at \((.head_sha // "") | .[0:7]), attempt \(.run_attempt): \(.html_url)"'
}

# red_line <run json>: the issue's line for a finished push run on master, or nothing when it is
# green, was replaced by a newer run of its workflow, or is a cancel ci-rerun-cancelled.sh re-runs.
red_line() {
  f=$(printf '%s' "$1" | jq -r '[(.id | tostring), (.conclusion // "none"), (.run_attempt | tostring),
      (.path | sub("^\\.github/workflows/"; ""))] | join("\n")') || broken "a run is not what was expected"
  rid=$(printf '%s\n' "$f" | sed -n 1p)
  rc=$(printf '%s\n' "$f" | sed -n 2p)
  ra=$(printf '%s\n' "$f" | sed -n 3p)
  rf=$(printf '%s\n' "$f" | sed -n 4p)
  case "$ra" in "" | *[!0-9]*) broken "run $rid has no attempt number ('$ra')" ;; esac
  # GitHub ends a run `failure` when it gave a Mac job no runner, `cancelled` when a person or a
  # newer push stopped it (scripts/ci-rerun-cancelled.sh re-runs only the first kind).
  lost=""
  case "$rc" in
    success | skipped | neutral) return 0 ;;
    cancelled) ;;
    *)
      if [ "$rc" = failure ]; then
        case " $RERUN_WORKFLOWS " in *" $rf "*)
          # Jobs that cannot be read leave it a failure, which is written.
          if kinds=$("$GH" api --paginate "repos/$repo/actions/runs/$rid/attempts/$ra/jobs?per_page=100" 2> /dev/null | job_kinds 2> /dev/null) \
            && [ -n "$(kind_names unrun)" ] && [ -z "$(kind_names other)" ]; then lost=1; fi
          ;;
        esac
      fi
      if [ -z "$lost" ]; then
        line_of "$1" "$rc"
        return 0
      fi
      ;;
  esac
  # A cancel: asked as scripts/ci-rerun-cancelled.sh asks it, the newest run of any event.
  # A workflow file deleted since its run answers 404: nothing on master runs it any more.
  if ! newest=$("$GH" api "repos/$repo/actions/workflows/$rf/runs?branch=master&per_page=1" 2>&1); then
    case "$newest" in
      *"HTTP 404"*)
        echo "master-checks: $rf is gone from master; cancelled run $rid is not tracked." >&2
        return 0
        ;;
    esac
    broken "the newest $rf run on master cannot be read"
  fi
  newest_id=$(printf '%s' "$newest" | jq -r '.workflow_runs[0].id // empty') \
    || broken "the newest $rf run on master is not what was expected"
  if [ -n "$newest_id" ] && [ "$newest_id" != "$rid" ]; then
    # Only push runs are tracked, so a lost run that a run by hand replaced is written here.
    if [ -n "$lost" ] && [ "$(printf '%s' "$newest" | jq -r '.workflow_runs[0].event // empty')" != push ]; then
      line_of "$1" "$rc"
      return 0
    fi
    echo "master-checks: run $newest_id replaced run $rid on master." >&2
    return 0
  fi
  if [ "$ra" -gt 1 ]; then
    line_of "$1" "cancelled twice"
    return 0
  fi
  if [ -n "$lost" ]; then
    echo "master-checks: run $rid failed only on Mac jobs no runner took; rerun-cancelled.yml re-runs it once." >&2
    return 0
  fi
  line_of "$1" cancelled
}

track() {
  id=$1
  run=$("$GH" api "repos/$repo/actions/runs/$id") || broken "run $id cannot be read"
  fields=$(printf '%s' "$run" | jq -r '[(.repository.full_name // ""), .head_branch, .event, .status]
      | join("\n")') || broken "run $id is not what was expected"
  owner=$(printf '%s\n' "$fields" | sed -n 1p)
  branch=$(printf '%s\n' "$fields" | sed -n 2p)
  event=$(printf '%s\n' "$fields" | sed -n 3p)
  status=$(printf '%s\n' "$fields" | sed -n 4p)
  if [ "$repo" != "{owner}/{repo}" ] && [ "$owner" != "$repo" ]; then
    echo "master-checks: run $id is a run of '$owner'; nothing to do."
    exit 0
  fi
  if [ "$branch" != master ] || [ "$event" != push ]; then
    echo "master-checks: run $id is not a push run on master; nothing to do."
    exit 0
  fi
  if [ "$status" != completed ]; then
    echo "master-checks: run $id has not finished ($status); nothing to do."
    exit 0
  fi

  found=$(open_issue) || broken "the tracking issue cannot be read"
  issue=""
  known=""
  if [ -n "$found" ]; then
    issue=$(printf '%s' "$found" | jq -r .number)
    # Every page: past 100 comments a red line already written must still be found.
    comments=$("$GH" api --paginate "repos/$repo/issues/$issue/comments?per_page=100") \
      || broken "the comments of issue #$issue cannot be read"
    known=$(printf '%s' "$found" | jq -r .body; printf '%s' "$comments" | jq -r -s '.[][].body // ""') \
      || broken "the comments of issue #$issue are not what was expected"
  fi
  pushed=$("$GH" api "repos/$repo/actions/runs?branch=master&event=push&status=completed&per_page=100") \
    || broken "the finished push runs on master cannot be read"
  newest=$(printf '%s' "$pushed" | jq -c '.workflow_runs | group_by(.path) | map(max_by(.id))') \
    || broken "the finished push runs on master are not what was expected"

  # This run, then the newest finished push run on master of every other workflow.
  lines=$(red_line "$run") || exit 1
  others=$(printf '%s' "$newest" | jq -c --argjson id "$id" '.[] | select(.id != $id)')
  if [ -n "$others" ]; then
    while IFS= read -r other; do
      l=$(red_line "$other") || exit 1
      [ -z "$l" ] || lines="$lines${lines:+
}$l"
    done << EOF
$others
EOF
  fi

  if [ -z "$lines" ]; then
    if [ -z "$issue" ]; then
      echo "master-checks: nothing red on master, and no tracking issue is open."
      exit 0
    fi
    not_green=$(printf '%s' "$newest" | jq -r 'map(select(.conclusion != "success" and .conclusion != "skipped"
        and .conclusion != "neutral") | .name) | join("; ")')
    if [ -n "$not_green" ]; then
      echo "master-checks: issue #$issue stays open until these are green on master: $not_green"
      exit 0
    fi
    "$GH" api -X POST "repos/$repo/issues/$issue/comments" -f "body=$(line_of "$run" "$(printf '%s' "$run" | jq -r .conclusion)")" > /dev/null \
      || broken "GitHub refused the comment on issue #$issue"
    "$GH" api -X PATCH "repos/$repo/issues/$issue" -f state=closed > /dev/null \
      || broken "GitHub refused to close issue #$issue"
    echo "master-checks: every workflow's newest push run on master is green; closed issue #$issue."
    exit 0
  fi

  # Only the lines the issue does not hold yet, each known by its attempt and link.
  todo=""
  while IFS= read -r l; do
    if printf '%s\n' "$known" | grep -qF -- "attempt ${l##*, attempt }"; then continue; fi
    todo="$todo${todo:+
}$l"
  done << EOF
$lines
EOF
  if [ -z "$todo" ]; then
    echo "master-checks: issue #$issue already holds every red run on master."
    exit 0
  fi
  if [ -n "$issue" ]; then
    "$GH" api -X POST "repos/$repo/issues/$issue/comments" -f "body=$todo" > /dev/null \
      || broken "GitHub refused the comment on issue #$issue"
    echo "master-checks: added to issue #$issue:"
  else
    "$GH" api -X POST "repos/$repo/issues" -f "title=$title" -f "labels[]=harness" -f "body=$todo" > /dev/null \
      || broken "GitHub refused to open the tracking issue"
    echo "master-checks: opened the tracking issue:"
  fi
  printf '%s\n' "$todo"
}

case "${1:-}" in
  report)
    [ $# = 1 ] || wrong "report takes no argument"
    report
    ;;
  track)
    [ $# = 2 ] || wrong "give a run id: track <run id>"
    case "$2" in "" | *[!0-9]*) wrong "give a run id (a number), not '$2'" ;; esac
    track "$2"
    ;;
  *) wrong "say report or track <run id>" ;;
esac
