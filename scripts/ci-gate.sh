#!/bin/sh
# The decision of the `CI gate` job in .github/workflows/ci.yml: is this run good to merge on?
# Reads the job's `needs` context as JSON from $NEEDS and exits 0 only when
#
#   - the plan and the workflow lint passed,
#   - the plan answered `code` and `mac` with true or false,
#   - the script, page and Linux Rust jobs passed (code) or were skipped (documentation only),
#   - the two Mac jobs passed (code, and the plan chose the Mac) or were skipped (otherwise).
#
# A failed or cancelled job, a job skipped although it had to run, and a job that ran although
# it had to be skipped all exit 1 (issues 672 and 678). Needs jq.
#
#   NEEDS='{"plan": {"result": "success", "outputs": {"code": "true", "mac": "true"}}, ...}' sh scripts/ci-gate.sh
set -eu

: "${NEEDS:?NEEDS must hold the needs context as JSON}"

echo "$NEEDS" | jq -r 'to_entries[] | "\(.key): \(.value.result)"'

result() {
  echo "$NEEDS" | jq -r --arg job "$1" '.[$job].result // "missing"'
}

fail() {
  echo "CI gate: $1" >&2
  exit 1
}

[ "$(result plan)" = success ] || fail "the plan did not pass."
[ "$(result lint-workflows)" = success ] || fail "the workflow lint did not pass."

code=$(echo "$NEEDS" | jq -r '.plan.outputs.code // ""')
mac=$(echo "$NEEDS" | jq -r '.plan.outputs.mac // ""')
case "$code" in
  true) want=success ;;
  false) want=skipped ;;
  *) fail "the plan gave no answer on code ('$code')." ;;
esac
case "$code $mac" in
  "true true") want_mac=success ;;
  "true false" | "false true" | "false false") want_mac=skipped ;;
  *) fail "the plan gave no answer on the Mac ('$mac')." ;;
esac

for job in scripts pages rust-linux; do
  [ "$(result "$job")" = "$want" ] || fail "code=$code, so $job must be '$want'; it is '$(result "$job")'."
done
for job in rust-macos swift-macos; do
  [ "$(result "$job")" = "$want_mac" ] \
    || fail "code=$code and mac=$mac, so $job must be '$want_mac'; it is '$(result "$job")'."
done
echo "Good to merge on: code=$code, mac=$mac."
