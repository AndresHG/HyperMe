#!/bin/sh
# Holds the CI wiring together (issue 977 AC-4). Fails, with one line per gap, when:
#   - a workflow that runs on push to master is missing from master-report.yml's list (its red
#     runs would reach no tracking issue), or that list names a workflow that does not exist;
#   - a workflow that runs on a schedule (GitHub runs it on master) is followed by neither
#     master-report.yml nor scripts/nightly-jobs.txt;
#   - either kind has a macOS job and is missing from rerun-cancelled.yml's list or from
#     RERUN_WORKFLOWS in scripts/ci-runs-lib.sh (a lost Mac runner would leave it cancelled: the
#     nightly App start, 14 December 2026);
#   - a draft would start a Mac job, or marking it ready would not (issue 1240): a workflow with a
#     Mac job on pull requests must list opened, synchronize, reopened and ready_for_review, and
#     each Mac job must be skipped for a draft, by its own `if` or by needing a job that is.
#     converted_to_draft is refused: the run it starts would cancel the one under way;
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

# linux_files: the workflows whose every job plainly runs on Linux or Windows, " a.yml b.yml ".
# A job that calls any other workflow is taken as a Mac job.
linux_files=" $(for f in "$wf"/*.yml; do
  if ! grep -v '^[[:space:]]*#' "$f" | grep -E '(^|[[:space:]])(runs-on|uses):' \
    | grep -vE 'runs-on: *(ubuntu|windows)-[a-z0-9.-]+ *(#.*)?$' | grep -qE 'runs-on:|/workflows/'; then printf '%s ' "$(basename "$f")"; fi
done)"

# draft_gaps <file>: what issue 1240 finds wrong in a workflow, one line each. Only workflows that
# run when a pull request is opened, pushed to or marked ready are read, so one started by a label
# is left alone. A job's `if` skips a draft only when one of its `&&` parts, outside any
# parenthesis and with no `||` beside it, is the draft condition (in ci.yml, also the plan's Mac
# answer, which is false for a draft). It fails closed: a job not plainly on Linux or Windows is a
# Mac job, and a pull request trigger or jobs it cannot read are a gap. Text outside `${{ }}` in an
# `if`, which GitHub reads as true, is left to actionlint (the lint-workflows job).
draft_gaps() {
  awk -v file="$(basename "$1")" -v linux_files="$linux_files" '
    function add_type(v) { gsub(/["'"'"' \t]/, "", v); if (v != "") { types[v] = 1; typed = 1 } }
    function add_types(v,   n, i, a) { gsub(/[][]/, "", v); n = split(v, a, ","); for (i = 1; i <= n; i++) add_type(a[i]) }
    function add_needs(v,   n, i, a) { gsub(/[][ "'"'"']/, "", v); n = split(v, a, ","); for (i = 1; i <= n; i++) if (a[i] != "") needs[job] = needs[job] " " a[i] }
    # skips(<condition>): true when the condition is false for every draft.
    function skips(c,   n, i, a) {
      gsub(/\$\{\{|\}\}/, "", c)
      while (c ~ /\([^()]*\)/) sub(/\([^()]*\)/, "<>", c)
      if (c ~ /\|\|/) return 0
      n = split(c, a, "&&")
      for (i = 1; i <= n; i++) {
        gsub(/^[ \t]+|[ \t]+$/, "", a[i])
        if (a[i] == "github.event.pull_request.draft != true") return 1
        if (file == "ci.yml" && a[i] == "needs.plan.outputs.mac == '"'"'true'"'"'") return 1
      }
      return 0
    }
    { sub(/\r$/, "") }
    /^[ \t]*#/ || /^[ \t]*$/ { next }
    { sub(/[ \t]+#.*$/, "") }
    /^["'"'"']on["'"'"']:/ { gsub(/^["'"'"']on["'"'"']/, "on") }
    /^on:/ && /pull_request/ { named = 1 }
    /^on:[ \t]*[^ \t]/ { if ($0 ~ /pull_request([^_]|$)/) pr = 1; section = ""; next }
    section == "on" && /^(  )?- / { if ($0 ~ /pull_request/) named = 1; if ($0 ~ /pull_request["'"'"']?[ \t]*$/) pr = 1; next }
    section == "on" && /^ +["'"'"']?pull_request/ { named = 1 }
    /^[^ ]/ { section = $0; sub(/:.*/, "", section); next }
    section == "on" && /^  [^ ]/ { inpr = ($0 ~ /^  pull_request:/); intypes = 0; if (inpr) pr = 1; next }
    section == "on" && inpr && /^    types:/ { intypes = 1; v = $0; sub(/^[^:]*:/, "", v); add_types(v); next }
    section == "on" && inpr && intypes && /^ +- / { v = $0; sub(/^ +- /, "", v); add_type(v); next }
    section == "on" && /^    [^ -]/ { intypes = 0; next }
    section != "jobs" { next }
    /^  [^ ]/ { job = $0; sub(/^  /, "", job); sub(/:.*/, "", job); jobs[++count] = job; key = ""; next }
    /^    [^ -]/ {
      key = $0; sub(/^    /, "", key); sub(/:.*/, "", key)
      v = $0; sub(/^[^:]*:[ \t]*/, "", v)
      if (key == "if") { if (v !~ /^[>|][-+]?$/) cond[job] = v; next }
      if (key == "needs") { add_needs(v); next }
      if (key == "runs-on" && v ~ /^(ubuntu|windows)-[a-z0-9.-]+[ \t]*$/) linux[job] = 1
      if (key == "uses") {
        called = v; gsub(/["'"'"' \t]/, "", called)
        if (sub(/^\.\/\.github\/workflows\//, "", called) && index(linux_files, " " called " ")) linux[job] = 1
      }
    }
    key == "if" { cond[job] = cond[job] " " $0; next }
    key == "needs" { v = $0; sub(/^ +- /, "", v); add_needs(v); next }
    END {
      if ((named && !pr) || (pr && !count)) print file ": cannot read its pull request trigger or its jobs (issue 1240)"
      if (!pr) exit
      if (!typed) { types["opened"] = types["synchronize"] = types["reopened"] = 1 }
      if ("converted_to_draft" in types)
        print file " runs on '"'"'converted_to_draft'"'"': that run would cancel the one under way (issue 1240)"
      if (!("opened" in types) && !("synchronize" in types) && !("reopened" in types) && !("ready_for_review" in types)) exit
      for (i = 1; i <= count; i++) {
        any = any || !linux[jobs[i]]
        off[jobs[i]] = skips(cond[jobs[i]])
      }
      if (!any) exit
      n = split("opened synchronize reopened ready_for_review", want, " ")
      for (i = 1; i <= n; i++) if (!(want[i] in types))
        print file " starts a Mac for a pull request but does not run on '"'"'" want[i] "'"'"' (issue 1240)"
      # A job is skipped with a job it needs, unless its condition holds a status function.
      do {
        changed = 0
        for (i = 1; i <= count; i++) {
          j = jobs[i]
          if (off[j] || cond[j] ~ /(always|cancelled|failure)\(/) continue
          n = split(needs[j], a, " ")
          for (k = 1; k <= n; k++) if (off[a[k]]) { off[j] = 1; changed = 1 }
        }
      } while (changed)
      for (i = 1; i <= count; i++) if (!linux[jobs[i]] && !off[jobs[i]])
        print file ": a draft would start the Mac job '"'"'" jobs[i] "'"'"' (issue 1240)"
    }' "$1"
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
  found=$(draft_gaps "$f")
  if [ -n "$found" ]; then
    while IFS= read -r line; do gap "$line"; done << EOF
$found
EOF
  fi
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
for f in "$wf"/*.yaml; do
  [ ! -e "$f" ] || gap "$(basename "$f"): name it .yml; no check here reads a .yaml workflow"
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
echo "ci-wiring: every master and nightly workflow is followed, a draft starts no Mac job, and every test script is run"
