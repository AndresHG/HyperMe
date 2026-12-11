#!/bin/sh
# Tests rig/probe/verdict.sh, the verdict of scripts/rig-app-start.sh (issue 867). The costly
# mistake: a green app-start run in which a check did not run, ran twice, or the script stopped
# with an error. Only the verdict runs here, on made-up result files; the start script itself
# refuses to run anywhere but a hosted runner.
#
#   sh rig/probe/test-verdict.sh
set -eu

here=$(cd "$(dirname "$0")" && pwd -P)
# shellcheck source=rig/probe/verdict.sh
. "$here/verdict.sh"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT INT TERM
failures=0
CHECKS="first-start alive no-crash"

# expect <case> <want: green|red> <script status> <result lines (pass|fail check), ';'-separated>
expect() {
  name=$1 want=$2 status=$3
  printf '%s' "$4" | tr ';' '\n' | sed '/^$/d' | awk '{ printf "%s\t%s\twords\n", $1, $2 }' > "$work/checks.tsv"
  if rig_verdict "$CHECKS" "$work/checks.tsv" "$status" "$work/report.tap" > "$work/out" 2>&1; then got=green; else got=red; fi
  if [ "$got" = "$want" ]; then
    echo "ok $name"
  else
    echo "not ok $name (wanted $want, got $got)"
    sed 's/^/#   /' "$work/out"
    failures=$((failures + 1))
  fi
}

expect "every check passed once, status 0: green" green 0 "pass first-start;pass alive;pass no-crash"
expect "a check that did not run: red" red 0 "pass first-start;pass alive"
expect "a check that passed twice: red" red 0 "pass first-start;pass alive;pass alive;pass no-crash"
expect "a check that passed and failed: red" red 0 "pass first-start;pass alive;fail alive;pass no-crash"
expect "a failed check: red" red 0 "pass first-start;fail alive;pass no-crash"
expect "every check passed but the script stopped with an error: red" red 1 "pass first-start;pass alive;pass no-crash"
expect "an empty results file: red" red 0 ""
expect "a result for a check not in the list: red" red 0 "pass first-start;pass alive;pass no-crash;fail misspelt"
if rig_verdict "$CHECKS" "$work/none" 0 > /dev/null 2>&1; then
  echo "not ok no results file: red"
  failures=$((failures + 1))
else
  echo "ok no results file: red"
fi

# The report for the ledger: a case per check, and the verdict as its exit line.
expect "the report of a green run" green 0 "pass first-start;pass alive;pass no-crash"
if [ "$(cat "$work/report.tap")" = "$(printf '# scripts/rig-app-start.sh\nok first-start\nok alive\nok no-crash\n# exit 0')" ]; then
  echo "ok a green run's report: every case ok, exit 0"
else
  echo "not ok a green run's report: every case ok, exit 0"; sed 's/^/#   /' "$work/report.tap"; failures=$((failures + 1))
fi
expect "the report of a red run" red 1 "pass first-start;pass alive;pass alive"
if [ "$(cat "$work/report.tap")" = "$(printf '# scripts/rig-app-start.sh\nok first-start\nnot ok alive\nnot ok no-crash\n# exit 1')" ]; then
  echo "ok a red run's report: cases not run are not ok, exit 1"
else
  echo "not ok a red run's report: cases not run are not ok, exit 1"; sed 's/^/#   /' "$work/report.tap"; failures=$((failures + 1))
fi
expect "the report when only the script failed" red 2 "pass first-start;pass alive;pass no-crash"
if tail -1 "$work/report.tap" | grep -qx '# exit 1'; then
  echo "ok a run whose script failed reports exit 1, though every case is ok"
else
  echo "not ok a run whose script failed reports exit 1, though every case is ok"; failures=$((failures + 1))
fi

# A result for no check of the list must not change whose report it is: the report and the
# heading keep the script's name (T-8 shares this verdict; a loop once reused its variable).
for script in "" scripts/update-test.sh; do
  printf 'pass\tfirst-start\tw\npass\talive\tw\npass\tno-crash\tw\nfail\tmisspelt\tw\n' > "$work/checks.tsv"
  rig_verdict "$CHECKS" "$work/checks.tsv" 0 "$work/report.tap" ${script:+"$script"} > "$work/out" 2>&1 || true
  want=${script:-scripts/rig-app-start.sh}
  heading=$(grep '^Checks (' "$work/out")
  if [ "$(head -1 "$work/report.tap")" = "# $want" ] && { [ -n "$script" ] || [ "$heading" = "Checks (issue 848):" ]; } \
    && { [ -z "$script" ] || [ "$heading" = "Checks ($want):" ]; }; then
    echo "ok a stray result leaves the report under $want"
  else
    echo "not ok a stray result leaves the report under $want"; sed 's/^/#   /' "$work/report.tap"; failures=$((failures + 1))
  fi
done

if [ "$failures" -gt 0 ]; then
  echo "# $failures case(s) failed" >&2
  exit 1
fi
