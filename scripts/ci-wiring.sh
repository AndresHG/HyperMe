#!/bin/sh
# Holds the CI wiring together (issue 977 AC-4). Fails, with one line per gap, when:
#   - a workflow that runs on push to master is missing from master-report.yml's list (its red
#     runs would reach no tracking issue), or that list names a workflow that does not exist;
#   - a workflow that runs on a schedule (GitHub runs it on master) is followed by neither
#     master-report.yml nor scripts/nightly-jobs.txt;
#   - either kind has a macOS job and is missing from rerun-cancelled.yml's list or from
#     RERUN_WORKFLOWS in scripts/ci-runs-lib.sh (a lost Mac runner would leave it cancelled: the
#     nightly App start, 14 December 2026);
#   - a scripts/test-*.sh is run by no workflow (its script would be tested by nobody).
#
#   sh scripts/ci-wiring.sh [--root <dir>]
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
if [ "${1:-}" = --root ]; then root=$2; fi
wf="$root/.github/workflows"
gaps=0
gap() {
  echo "ci-wiring: $1"
  gaps=$((gaps + 1))
}

# listed <workflow file>: the names in its `workflows: [...]` line, one per line.
listed() { sed -n 's/^ *workflows: *\[\(.*\)\] *$/\1/p' "$wf/$1" | tr ',' '\n' | sed 's/^ *//; s/ *$//'; }
# on_master_push <file>: true when its `on:` runs it on a push to master. Read in every shape
# GitHub takes (`on: push`, `on: [push, ...]`, a `push:` block with `branches` inline or as a
# list, quoted or not) and failing closed: a push with no branch filter, with `branches-ignore`,
# or with a branch pattern of `*` or `**`, counts as master's; only `branches` without master,
# or tags alone, does not (review of PR 981).
on_master_push() {
  awk '
    function unq(v) { gsub(/["'"'"' \t]/, "", v); return v }
    function take(list,   n, i, a) {
      n = split(list, a, ",")
      for (i = 1; i <= n; i++) { v = unq(a[i]); if (v != "") { has_list = 1; if (v == "master" || v == "*" || v == "**") hit = 1 } }
    }
    /^[ \t]*#/ { next }
    /^on:[ \t]*[^ \t#]/ {
      if ($0 ~ /^on:[ \t]*\[?[^]]*push/) { push = 1; nofilter = 1 }
      on = 0; next
    }
    /^on:/ { on = 1; next }
    on && /^[^ ]/ { on = 0 }
    on && /^  [a-z_-]+:/ {
      inpush = ($0 ~ /^  push:/); key = ""
      if (inpush) { push = 1; seen = 1 }
      next
    }
    on && inpush && /^    [a-z_-]+:/ {
      key = $0; sub(/^ +/, "", key); sub(/:.*/, "", key)
      if (key == "branches") { bkey = 1; rest = $0; sub(/^[^:]*:/, "", rest); gsub(/[][]/, "", rest); take(rest) }
      else if (key == "branches-ignore") ignore = 1
      else if (key == "tags") tags = 1
      next
    }
    on && inpush && key == "branches" && /^ +- / { v = $0; sub(/^ +- /, "", v); take(v); next }
    END {
      if (!push) exit 1
      if (nofilter || ignore || hit) exit 0
      if (!bkey && !tags) exit 0
      exit 1
    }' "$1"
}

# on_schedule <file>: true when its `on:` has a schedule, inline or as a key.
on_schedule() {
  awk '
    /^[ \t]*#/ { next }
    /^on:[ \t]*[^ \t#]/ { if ($0 ~ /schedule/) found = 1; on = 0; next }
    /^on:/ { on = 1; next }
    on && /^[^ ]/ { on = 0 }
    on && /^  schedule:/ { found = 1 }
    END { exit !found }' "$1"
}

# shellcheck source=scripts/ci-runs-lib.sh
. "$root/scripts/ci-runs-lib.sh"
report=$(listed master-report.yml 2> /dev/null || true)
rerun=$(listed rerun-cancelled.yml 2> /dev/null || true)
names=""
for f in "$wf"/*.yml; do
  name=$(sed -n 's/^name: *//p' "$f" | head -1)
  file=$(basename "$f")
  names="$names$name
"
  if on_master_push "$f"; then
    printf '%s\n' "$report" | grep -qxF -- "$name" \
      || gap "$file ('$name') runs on push to master but master-report.yml does not follow it"
  elif on_schedule "$f"; then
    printf '%s\n' "$report" | grep -qxF -- "$name" || grep -q "^$file " "$root/scripts/nightly-jobs.txt" 2> /dev/null \
      || gap "$file ('$name') runs on a schedule on master but neither master-report.yml nor scripts/nightly-jobs.txt follows it"
  else
    continue
  fi
  # Any macOS label on a line that is not a comment: runs-on, a list or a matrix.
  if grep -v '^[[:space:]]*#' "$f" | grep -qE 'macos-(latest|[0-9]+)'; then
    printf '%s\n' "$rerun" | grep -qxF -- "$name" \
      || gap "$file ('$name') has a macOS job but rerun-cancelled.yml does not follow it"
    case " $RERUN_WORKFLOWS " in
      *" $file "*) ;;
      *) gap "$file has a macOS job but RERUN_WORKFLOWS in scripts/ci-runs-lib.sh does not name it" ;;
    esac
  fi
done
printf '%s\n' "$report" | while IFS= read -r n; do
  [ -z "$n" ] || printf '%s' "$names" | grep -qxF -- "$n" || echo "ci-wiring: master-report.yml follows '$n', which no workflow is named"
done | grep . && gaps=$((gaps + 1))

for t in "$root"/scripts/test-*.sh; do
  b=$(basename "$t")
  # Named on a line that is not a comment (a comment runs nothing).
  cat "$wf"/*.yml | grep -v '^[[:space:]]*#' | grep -qF -- "scripts/$b" || gap "scripts/$b is run by no workflow"
done

if [ "$gaps" -gt 0 ]; then exit 1; fi
echo "ci-wiring: every master and nightly workflow is followed, and every test script is run"
