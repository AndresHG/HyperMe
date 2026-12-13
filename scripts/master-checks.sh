#!/bin/sh
# Master's health beyond the nightly jobs (issue 977; the audit of PR 972, items 2 and 3).
#
#   REPO=owner/name sh scripts/master-checks.sh report
#     The morning report's section on master's head commit (AC-1): every workflow run on it
#     started by push or schedule, the newest of each workflow, with its conclusion, attempt, a
#     word (green, running or red) and its link; then the open tracking issue, if any; then one
#     line, `Master: green`, `Master: running` or `Master: red (<every red run>)`. A failed, timed
#     out, unstarted or cancelled run is red: cancelled is never green. Exit 1 when anything is
#     red, when the head has no run, or when GitHub does not answer.
#
#   REPO=owner/name sh scripts/master-checks.sh track <run id>
#     Run by .github/workflows/master-report.yml when a run of a workflow that runs on push to
#     master finishes (AC-2). For a push run on master of this repository: a failed, timed out or
#     unstarted run, a cancel in an attempt after the first, or a first cancel that nothing will
#     re-run while it is still the newest run of its workflow, opens the one issue titled "Master
#     checks are red" (label harness) or adds to it. A first cancel of Mac jobs no runner took, in
#     a workflow scripts/ci-rerun-cancelled.sh re-runs, waits for that re-run; a cancel a newer
#     push replaced says nothing. A green run closes the issue when the newest finished push run
#     on master of every workflow is green. Anything else, and every other branch, event or
#     repository, writes nothing. The nightly jobs keep their own issues (scripts/nightly-jobs.txt).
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

# open_issue: the number of the open tracking issue, or nothing.
open_issue() {
  list=$("$GH" api "repos/$repo/issues?state=open&labels=harness&per_page=100") || return 1
  printf '%s' "$list" | jq -r --arg t "$title" '[.[] | select(.title == $t) | .number] | first // empty'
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
  if ! issue=$(open_issue); then
    echo "Master: red (could not ask GitHub for the tracking issue)"
    exit 1
  fi
  if [ -n "$issue" ]; then echo "Tracking issue: #$issue $title"; else echo "Tracking issue: none open"; fi
  if [ -n "$red" ]; then
    echo "Master: red ($red)"
    exit 1
  fi
  if [ -n "$running" ]; then echo "Master: running"; else echo "Master: green"; fi
}

# write <line>: opens the tracking issue with that line, or adds it to the open one.
write() {
  issue=$(open_issue) || broken "the tracking issue cannot be read"
  if [ -n "$issue" ]; then
    "$GH" api -X POST "repos/$repo/issues/$issue/comments" -f "body=$1" > /dev/null \
      || broken "GitHub refused the comment on issue #$issue"
    echo "master-checks: added to issue #$issue: $1"
  else
    "$GH" api -X POST "repos/$repo/issues" -f "title=$title" -f "labels[]=harness" -f "body=$1" > /dev/null \
      || broken "GitHub refused to open the tracking issue"
    echo "master-checks: opened the tracking issue: $1"
  fi
}

track() {
  id=$1
  run=$("$GH" api "repos/$repo/actions/runs/$id") || broken "run $id cannot be read"
  fields=$(printf '%s' "$run" | jq -r '[(.repository.full_name // ""), .head_branch, .event, .status,
      (.conclusion // "none"), (.run_attempt | tostring), (.name | gsub("[\t\n\r]"; " ")), .path,
      (.head_sha // ""), .html_url] | join("\n")') || broken "run $id is not what was expected"
  owner=$(printf '%s\n' "$fields" | sed -n 1p)
  branch=$(printf '%s\n' "$fields" | sed -n 2p)
  event=$(printf '%s\n' "$fields" | sed -n 3p)
  status=$(printf '%s\n' "$fields" | sed -n 4p)
  conclusion=$(printf '%s\n' "$fields" | sed -n 5p)
  attempt=$(printf '%s\n' "$fields" | sed -n 6p)
  name=$(printf '%s\n' "$fields" | sed -n 7p)
  path=$(printf '%s\n' "$fields" | sed -n 8p)
  sha=$(printf '%s\n' "$fields" | sed -n 9p | cut -c1-7)
  url=$(printf '%s\n' "$fields" | sed -n 10p)
  file=${path#.github/workflows/}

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
  case "$attempt" in "" | *[!0-9]*) broken "run $id has no attempt number ('$attempt')" ;; esac
  line="$name ($file): $conclusion on master at $sha, attempt $attempt: $url"

  case "$conclusion" in
    success | skipped | neutral)
      issue=$(open_issue) || broken "the tracking issue cannot be read"
      if [ -z "$issue" ]; then
        echo "master-checks: run $id is green and no tracking issue is open."
        exit 0
      fi
      pushed=$("$GH" api "repos/$repo/actions/runs?branch=master&event=push&status=completed&per_page=100") \
        || broken "the finished push runs on master cannot be read"
      reds=$(printf '%s' "$pushed" | jq -r '.workflow_runs | group_by(.path) | map(max_by(.id))
          | map(select(.conclusion != "success" and .conclusion != "skipped" and .conclusion != "neutral"))
          | map(.name) | join("; ")') || broken "the finished push runs on master are not what was expected"
      if [ -n "$reds" ]; then
        echo "master-checks: run $id is green; the issue stays open for: $reds"
        exit 0
      fi
      "$GH" api -X POST "repos/$repo/issues/$issue/comments" -f "body=$line" > /dev/null \
        || broken "GitHub refused the comment on issue #$issue"
      "$GH" api -X PATCH "repos/$repo/issues/$issue" -f state=closed > /dev/null \
        || broken "GitHub refused to close issue #$issue"
      echo "master-checks: every workflow's newest push run on master is green; closed issue #$issue."
      ;;
    cancelled)
      if [ "$attempt" -gt 1 ]; then
        write "$name ($file): cancelled twice on master at $sha, attempt $attempt: $url"
        exit 0
      fi
      newest=$("$GH" api "repos/$repo/actions/workflows/$file/runs?branch=master&event=push&per_page=1") \
        || broken "the newest $file run on master cannot be read"
      newest_id=$(printf '%s' "$newest" | jq -r '.workflow_runs[0].id // empty') \
        || broken "the newest $file run on master is not what was expected"
      if [ -n "$newest_id" ] && [ "$newest_id" != "$id" ]; then
        echo "master-checks: run $newest_id replaced run $id on master; nothing to do."
        exit 0
      fi
      case " $RERUN_WORKFLOWS " in
        *" $file "*)
          jobs=$("$GH" api --paginate "repos/$repo/actions/runs/$id/attempts/$attempt/jobs?per_page=100") \
            || broken "the jobs of run $id cannot be read"
          kinds=$(printf '%s' "$jobs" | job_kinds) || broken "the jobs of run $id are not what was expected"
          if [ -n "$(kind_names unrun)" ] && [ -z "$(kind_names other)" ]; then
            echo "master-checks: run $id holds only Mac jobs no runner took; rerun-cancelled.yml re-runs it once."
            exit 0
          fi
          ;;
      esac
      write "$line"
      ;;
    *) write "$line" ;;
  esac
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
