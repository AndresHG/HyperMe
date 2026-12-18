#!/bin/sh
# Holds every workflow's concurrency and the master paths of the costly Mac workflows (issue 1058).
# The costly failures: hosted Mac minutes spent on a pull request's superseded runs, a master or
# nightly run cancelled while it runs (its result lost), and a merge that touches nothing of End
# to end, Look or Rig build still starting their hosted Macs.
#   - AC-1: a workflow that runs on pull_request has a top-level concurrency group keyed on the
#     pull request's number, and a new push cancels the superseded run;
#   - AC-2: one that also runs on push or schedule cancels only for pull_request events, and one
#     that runs on both push and schedule keeps them in different groups;
#   - AC-5: End to end, Look and Rig build run on a push to master only for the paths of their
#     pull request filter: the same list, by a YAML anchor.
#
#   sh scripts/test-ci-concurrency.sh [--root <dir>]
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
if [ "${1:-}" = --root ]; then root=$2; fi
wf="$root/.github/workflows"
failures=0
ok() { echo "ok $1"; }
not_ok() {
  echo "not ok $1"
  failures=$((failures + 1))
}

# triggers <file>: the keys of its top-level `on:` block, one per line (or the inline list).
triggers() {
  awk '
    /^[ \t]*#/ { next }
    /^on:[ \t]*[^ \t#]/ { v = $0; sub(/^on:[ \t]*/, "", v); gsub(/[][ ]/, "", v); n = split(v, a, ","); for (i = 1; i <= n; i++) print a[i]; exit }
    /^on:/ { on = 1; next }
    on && /^[^ ]/ { exit }
    on && /^  [a-z_]+:/ { k = $0; sub(/^  /, "", k); sub(/:.*/, "", k); print k }' "$1"
}
# concurrency <file> <key>: the value of group or cancel-in-progress in the top-level block.
concurrency() {
  awk -v key="$2" '
    /^concurrency:/ { c = 1; next }
    c && /^[^ ]/ { exit }
    c && /^[ \t]*#/ { next }
    c && $0 ~ "^  " key ":" { v = $0; sub("^  " key ":[ \t]*", "", v); print v; exit }' "$1"
}

# shellcheck disable=SC2016 # the workflow's own expression, matched as text
pr_cancel='${{ github.event_name == '"'"'pull_request'"'"' }}'
for f in "$wf"/*.yml; do
  name=$(basename "$f")
  t=$(triggers "$f")
  has() { printf '%s\n' "$t" | grep -qx -- "$1"; }
  group=$(concurrency "$f" group)
  cancel=$(concurrency "$f" cancel-in-progress)
  if has pull_request; then
    case "$group" in
      *github.event.pull_request.number*) ok "AC-1 $name: one group per pull request" ;;
      *) not_ok "AC-1 $name: one group per pull request (group '$group')" ;;
    esac
    case "$cancel" in
      true | "$pr_cancel") ok "AC-1 $name: a new push cancels the superseded run" ;;
      *) not_ok "AC-1 $name: a new push cancels the superseded run (cancel-in-progress '$cancel')" ;;
    esac
  fi
  if has push || has schedule; then
    if [ "$cancel" = true ]; then
      not_ok "AC-2 $name: a master or scheduled run is never cancelled while it runs (cancel-in-progress: true)"
    else
      ok "AC-2 $name: a master or scheduled run is never cancelled while it runs"
    fi
  fi
  if has push && has schedule && [ -n "$group" ]; then
    case "$group" in
      *github.event_name*) ok "AC-2 $name: the schedule and the pushes are in different groups" ;;
      *) not_ok "AC-2 $name: the schedule and the pushes are in different groups (group '$group')" ;;
    esac
  fi
done

# AC-5: the pull request's paths carry the anchor and the push to master uses it.
for name in e2e.yml pages-look.yml rig-build.yml; do
  f="$wf/$name"
  block() { awk -v k="  $1:" '$0 == k { s = 1; next } s && /^  [a-z_]+:/ { exit } s && /^[^ ]/ { exit } s' "$f"; }
  if block pull_request | grep -qx '    paths: &paths' && block push | grep -qx '    paths: \*paths' \
    && block push | grep -qx '    branches: \[master\]'; then
    ok "AC-5 $name: a push to master runs only for the pull request's paths"
  else
    not_ok "AC-5 $name: a push to master runs only for the pull request's paths"
  fi
done

if [ "$failures" -gt 0 ]; then
  echo "# $failures case(s) failed"
  exit 1
fi
echo "# all cases passed"
