#!/bin/sh
# T-10 AC-4 and issue 920: brings the record lines of a release rehearsal run
# (.github/workflows/release-rehearsal.yml: `rehearsal` and `update-test`) into the candidate
# record docs/results/candidates/<commit>.md that scripts/version-gate.sh reads (R-5), after
# checking the run itself, so no line is copied by hand and none says passed without a green run.
#
#   sh scripts/candidate-record.sh fetch <run link or id> [--candidates <dir>] [--repo owner/name]
#   sh scripts/candidate-record.sh check <commit> <run link>
#   sh scripts/candidate-record.sh check-idle <commit> <run link> <previous release commit>
#
# fetch reads the run with gh and refuses (exit 1, nothing written) a run that is not of
# release-rehearsal.yml, not started by hand (workflow_dispatch: a pull request's run tests a
# merge commit, not a candidate), or not finished; a line of another shape, kind, run or commit.
# The commit is the run's head. A line `passed` is written only when the run concluded success;
# from any other run it is written `not run`, and a part that wrote no line is `not run` too.
# check answers whether a link is a successful rehearsal of that commit: what the version gate
# can ask of a passed line's evidence (#920).
# check-idle answers whether a link is the runner's idle check that stands for the candidate's
# `idle-compare` line (#958, #973): a hand-started .github/workflows/idle-check.yml run, finished,
# concluded success, whose report (artifact idle-pull-request, report.md, written by
# scripts/idle-compare.sh) measured <commit> (After) against <previous release commit> (Before)
# and reads GREEN. A run from another commit than <commit> counts only when its scripts/ and
# .github/ are <commit>'s, as the run measures with its own tools. Its artifact is kept 14 days: after that the run cannot be checked, and the
# idle check is run again.
set -eu

WORKFLOW=.github/workflows/release-rehearsal.yml
IDLE_WORKFLOW=.github/workflows/idle-check.yml
IDLE_ARTIFACT=idle-pull-request
KINDS="rehearsal:rehearsal-evidence update-test:update-test-evidence"
repo=AndresHG/hyperme
root=$(cd "$(dirname "$0")/.." && pwd -P)
candidates="$root/docs/results/candidates"

die() { echo "candidate-record: $*" >&2; exit 1; }
# gh, or the stand-in the version gate's tests name (CANDIDATE_RECORD_GH, a command line).
gh_() {
  if [ -n "${CANDIDATE_RECORD_GH:-}" ]; then
    # shellcheck disable=SC2086 # a command line, split on purpose
    $CANDIDATE_RECORD_GH "$@"
  else
    gh "$@"
  fi
}

# The run's fields, tab-separated: path, event, head commit, status, conclusion, link.
read_run() { # id
  gh_ api "repos/$repo/actions/runs/$1" --jq '[.path, .event, .head_sha, .status, .conclusion, .html_url] | @tsv'
}
run_id() { # link or id
  case "$1" in
    *[!0-9]*) echo "$1" | sed -n 's|^https://github.com/[^/]*/[^/]*/actions/runs/\([0-9][0-9]*\)/*$|\1|p' ;;
    *) echo "$1" ;;
  esac
}
# Sets path, event, head, status, conclusion, link; refuses a run that cannot be a candidate's.
candidate_run() { # id [workflow]
  fields=$(read_run "$1") || die "gh could not read run $1"
  tab=$(printf '\t')
  IFS=$tab read -r path event head status conclusion link <<EOF
$fields
EOF
  [ "${path%%@*}" = "${2:-$WORKFLOW}" ] || die "run $1 is of $path, not ${2:-$WORKFLOW}"
  [ "$event" = workflow_dispatch ] || die "run $1 was started by $event; a candidate's rehearsal is started by hand (workflow_dispatch)"
  [ "$status" = completed ] || die "run $1 is not finished ($status)"
  echo "$head" | grep -Eq '^[0-9a-f]{40}$' || die "run $1 names no commit"
}

fetch() {
  given=$1
  shift
  while [ $# -gt 0 ]; do
    case "$1" in
      --candidates) candidates=$2; shift 2 ;;
      --repo) repo=$2; shift 2 ;;
      *) die "unknown option: $1" ;;
    esac
  done
  id=$(run_id "$given")
  [ -n "$id" ] || die "not a run link or id: $given"
  candidate_run "$id"
  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  : > "$work/lines"
  for pair in $KINDS; do
    kind=${pair%%:*} artifact=${pair#*:}
    line=""
    if gh_ run download "$id" --repo "$repo" -n "$artifact" -D "$work/$artifact" > /dev/null 2>&1; then
      for file in "$work/$artifact"/record/*.md; do
        [ -f "$file" ] || continue
        [ "$(basename "$file" .md)" = "$head" ] || die "$artifact holds a record of another commit ($(basename "$file" .md)), not the run's $head"
        while IFS= read -r got; do
          [ -n "$got" ] || continue
          echo "$got" | grep -Eq '^[a-z-]+ (passed|failed|not run) [^ ]+$' || die "a line of another shape in $artifact: $got"
          [ "${got%% *}" = "$kind" ] || die "$artifact holds a line of the kind ${got%% *}, not $kind"
          [ "${got##* }" = "$link" ] || die "a $kind line names another run (${got##* }), not $link"
          line=$got
        done < "$file"
      done
      # A green run's artifact always holds its line; none means the artifact's layout moved,
      # and writing "not run" would hide a green rehearsal (PR 952 review).
      if [ -z "$line" ] && [ "$conclusion" = success ]; then
        die "$artifact holds no record/$head.md: the artifact's layout changed"
      fi
    fi
    if [ -z "$line" ]; then
      line="$kind not run $link"
    elif [ "$conclusion" != success ] && [ "${line#"$kind" }" = "passed $link" ]; then
      echo "the run concluded $conclusion: its $kind line is recorded as not run" >&2
      line="$kind not run $link"
    fi
    echo "$line" >> "$work/lines"
  done
  mkdir -p "$candidates"
  cat "$work/lines" >> "$candidates/$head.md"
  echo "docs/results/candidates/$head.md:"
  cat "$work/lines"
}

check() { # commit, link
  id=$(run_id "$2")
  [ -n "$id" ] || die "not a run link: $2"
  candidate_run "$id"
  [ "$2" = "$link" ] || die "run $id is $link, not $2"
  [ "$head" = "$1" ] || die "run $id rehearsed $head, not $1"
  [ "$conclusion" = success ] || die "run $id concluded $conclusion"
  echo "run $id: a successful rehearsal of $1"
}

# The short commit a line `- <Before|After>: <hex> (...)` of the report names.
report_commit() { # field, report file
  sed -n "s/^- $1: \([0-9a-f]\{7,40\}\) .*/\1/p" "$2" | head -1
}
# Whether a short commit names the full one: at least 7 characters, a prefix of it.
names() { # short, full
  [ ${#1} -ge 7 ] && case "$2" in "$1"*) true ;; *) false ;; esac
}

check_idle() { # commit, link, previous release commit
  id=$(run_id "$2")
  [ -n "$id" ] || die "not a run link: $2"
  candidate_run "$id" "$IDLE_WORKFLOW"
  [ "$2" = "$link" ] || die "run $id is $link, not $2"
  [ "$conclusion" = success ] || die "run $id concluded $conclusion"
  # The run measured with its own commit's tools: they must be the candidate's (#973 review).
  if [ "$head" != "$1" ]; then
    git cat-file -e "$head^{commit}" 2> /dev/null || die "run $id ran from $head, which this checkout lacks: fetch it, then check again"
    git diff --quiet "$head" "$1" -- scripts .github \
      || die "run $id ran from $head, whose scripts/ or .github/ differ from $1's: start it from the candidate"
  fi
  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  gh_ run download "$id" --repo "$repo" -n "$IDLE_ARTIFACT" -D "$work/a" > /dev/null 2>&1 \
    || die "run $id's report cannot be read (its artifact is kept 14 days): run the idle check again"
  [ -f "$work/a/report.md" ] || die "run $id's artifact holds no report.md"
  after=$(report_commit After "$work/a/report.md")
  before=$(report_commit Before "$work/a/report.md")
  names "$after" "$1" || die "run $id measured ${after:-no commit}, not $1"
  names "$before" "$3" || die "run $id compared against ${before:-no commit}, not the previous release $3"
  grep -qx 'verdict: GREEN' "$work/a/report.md" || die "run $id's report does not read GREEN"
  echo "run $id: a green idle check of $1 against the previous release $3"
}

case "${1:-}" in
  check-idle) [ $# -eq 4 ] || die "check-idle <commit> <run link> <previous release commit>"; check_idle "$2" "$3" "$4" ;;
  fetch) [ $# -ge 2 ] || die "fetch <run link or id>"; shift; fetch "$@" ;;
  check) [ $# -eq 3 ] || die "check <commit> <run link>"; check "$2" "$3" ;;
  *) echo "usage: sh scripts/candidate-record.sh fetch <run> | check <commit> <run link> | check-idle <commit> <run link> <previous release commit>" >&2; exit 2 ;;
esac
