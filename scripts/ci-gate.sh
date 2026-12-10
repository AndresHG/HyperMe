#!/bin/sh
# The decision of the `CI gate` job in .github/workflows/ci.yml: is this run good to merge on?
# Reads the job's `needs` context as JSON from $NEEDS and exits 0 only when
#
#   - the plan and the workflow lint passed,
#   - the plan answered `code`, `mac` and `swift` with true or false,
#   - the script, page and Linux Rust jobs passed (code) or were skipped (documentation only),
#   - the Mac Rust job passed (code, and the plan chose the Mac) or was skipped (otherwise),
#   - the Swift job passed (code, the Mac, and a change that can affect the Swift package) or
#     was skipped (otherwise; issue 708).
#
# A failed or cancelled job, a job skipped although it had to run, and a job that ran although
# it had to be skipped all exit 1 (issues 672, 678 and 708). Needs jq.
#
#   NEEDS='{"plan": {"result": "success", "outputs": {"code": "true", "mac": "true", "swift": "true"}}, ...}' sh scripts/ci-gate.sh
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
swift=$(echo "$NEEDS" | jq -r '.plan.outputs.swift // ""')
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
case "$swift" in
  true | false) ;;
  *) fail "the plan gave no answer on the Swift package ('$swift')." ;;
esac
want_swift=skipped
[ "$want_mac $swift" = "success true" ] && want_swift=success

for job in scripts pages rust-linux; do
  [ "$(result "$job")" = "$want" ] || fail "code=$code, so $job must be '$want'; it is '$(result "$job")'."
done
[ "$(result rust-macos)" = "$want_mac" ] \
  || fail "code=$code and mac=$mac, so rust-macos must be '$want_mac'; it is '$(result rust-macos)'."
[ "$(result swift-macos)" = "$want_swift" ] \
  || fail "code=$code, mac=$mac and swift=$swift, so swift-macos must be '$want_swift'; it is '$(result swift-macos)'."
echo "Good to merge on: code=$code, mac=$mac, swift=$swift."
