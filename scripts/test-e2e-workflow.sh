#!/bin/sh
# Tests .github/workflows/e2e.yml (issue 999), offline. The costly failure is an end-to-end run
# that is green while a test never ran, or a red one that cannot be read afterwards.
#   - AC-1: a pull request that changes only the Google stand-in's seed (rig/google/**) runs it;
#   - AC-2: the step "End to end" checks every test scripts/rig-e2e-lib.sh lists ($tests), not a
#     copy of the names, so a test the script adds is checked without a change to the workflow:
#     the step itself is run here against a stand-in scripts/rig-e2e.sh, and it is red when a
#     listed test is missing or reported twice, and when no list can be read;
#   - AC-3: the evidence keeps the stand-in's record and the packet capture;
#   - spec 1049, slice 1: a test on rig/awaiting-checks.txt must report not ok exactly once, which
#     is green; its ok is red, and so is its not ok when only the tally wrote it (not reported);
#   - issue 1496: the job runs once per half, each asks the script for its own half, is judged by
#     that half's tests, and leaves reports of its own name.
#
#   sh scripts/test-e2e-workflow.sh
set -eu
# Nothing here reaches this Mac's windows, clipboard, keys or other apps.
# shellcheck source=scripts/offline-guard.sh
. "$(dirname "$0")/offline-guard.sh"

root=$(cd "$(dirname "$0")/.." && pwd -P)
wf="$root/.github/workflows/e2e.yml"
work=$(mktemp -d)
trap 'rm -rf "$work" "$offline_dir"' EXIT
failures=0
ok() { echo "ok $1"; }
not_ok() {
  echo "not ok $1"
  failures=$((failures + 1))
}

# AC-1: under pull_request's paths.
if awk '/^  pull_request:/ { p = 1; next } p && /^  [a-z_]/ { p = 0 } p' "$wf" | grep -qF -- '- "rig/google/**"'; then
  ok "AC-1 a change to rig/google/** runs the end-to-end job"
else
  not_ok "AC-1 a change to rig/google/** runs the end-to-end job"
fi

# AC-2: the step's own script, dedented, from its `run: |` to the next step.
awk '/^      - name: End to end \(spec 671, AC-28\)/ { s = 1; next }
  s && /^      - / { exit }
  s && /^        run: \|/ { r = 1; next }
  s && r { sub(/^          /, ""); print }' "$wf" > "$work/step.sh"
[ -s "$work/step.sh" ] || not_ok "AC-2 the step 'End to end (spec 671, AC-28)' is found"
# The step runs as the job of half 2; half 1 has a case of its own below.
half=2
in_half() { bash -c '. "$1/scripts/rig-e2e-lib.sh" && tests_of "$2"' tests_of "$root" "$1"; }
listed=$(in_half 2)
# step <case> <lines of e2e.tap> [<lib that lists no test>]: runs the step in a throwaway copy, with
# a stand-in scripts/rig-e2e.sh that writes those lines and exits 0, as a run whose own tally
# went wrong would. Its rig/awaiting-checks.txt is $step_list (`real` for the repository's).
# Prints the step's exit status and its output.
step_list='# nothing awaits'
step() {
  d="$work/$1"
  mkdir -p "$d/scripts" "$d/rig" "$d/target/rig-reports/e2e-${half}of5" "$d/tmp"
  if [ "$step_list" = real ]; then
    cp "$root/rig/awaiting-checks.txt" "$d/rig/awaiting-checks.txt"
  else
    printf '%s\n' "$step_list" > "$d/rig/awaiting-checks.txt"
  fi
  printf '%b' "$2" > "$d/tap.in"
  # shellcheck disable=SC2016 # $2 and $3 are the stand-in's own arguments
  printf '#!/bin/bash\nmkdir -p "$2"\ncp "%s" "$2/e2e.tap"\necho "$3" > "%s/half"\n' "$d/tap.in" "$d" > "$d/scripts/rig-e2e.sh"
  if [ "${3:-}" = empty ]; then
    printf 'tests=""\n' > "$d/scripts/rig-e2e-lib.sh"
  else
    cp "$root/scripts/rig-e2e-lib.sh" "$d/scripts/rig-e2e-lib.sh"
  fi
  (cd "$d" && HALF=$half REPORTS="e2e-${half}of5" RUNNER_TEMP="$d/tmp" GITHUB_STEP_SUMMARY="$d/summary" bash -eo pipefail "$work/step.sh" > "$d/out" 2>&1) \
    && echo 0 || echo $?
}
# every <word> [<after>]: every listed test ok once, but each of $awaiting as `<word> <test>`, then
# <after> (lines for printf %b).
awaiting=""
every() {
  for t in $listed; do
    if printf '%s\n' "$awaiting" | grep -qx "$t"; then printf '%s %s%s\\n' "$1" "$t" "${2:-}"; else printf 'ok %s\\n' "$t"; fi
  done
}
all_ok=$(every 'not ok')

if [ "$(step all "$all_ok")" = 0 ]; then
  ok "AC-2 every listed test ok once is green"
else
  not_ok "AC-2 every listed test ok once is green: $(cat "$work/all/out")"
fi

if [ "$(cat "$work/all/half")" = 2 ] && [ -s "$work/all/target/rig-reports/e2e-2of5/e2e.tap" ]; then
  ok "1496 AC-3 the step asks the script for its half and keeps that half's report"
else
  not_ok "1496 AC-3 the step asks the script for its half and keeps that half's report"
fi
# The same report on the other job: none of half 1's tests is in it, and none of half 2's is its own.
half=1
if [ "$(step other "$all_ok")" != 0 ] && grep -q "home_opens_once did not report ok exactly once" "$work/other/out" \
  && grep -q "restart_quits_a_test_copy reported, but it is not a test of this run" "$work/other/out"; then
  ok "1496 AC-1 a job is judged by its own half's tests"
else
  not_ok "1496 AC-1 a job is judged by its own half's tests: $(cat "$work/other/out")"
fi
half=2

# The job itself, read as GitHub reads it (Ruby's YAML, as scripts/ci-wiring.sh does).
job() { ruby -ryaml -rjson -e 't = File.read(ARGV[0]); d = YAML.respond_to?(:unsafe_load) ? YAML.unsafe_load(t) : YAML.load(t)
  puts JSON.generate(d["jobs"]["e2e"])' "$wf" | jq -r "$1"; }
# is <case> <jq filter that must say true>
is() { if [ "$(job "$2")" = true ]; then ok "$1"; else not_ok "$1"; fi; }
is "1496 AC-3 a red or lost half leaves the other running" '.strategy["fail-fast"] == false'
# shellcheck disable=SC2016 # the workflow's own expressions, matched as text
{
  is "1496 AC-3 each half has a name of its own" '.name | contains("${{ matrix.half }}")'
  is "1496 AC-3 the step's half and folder are the job's" \
    '.env == {"HALF": "${{ matrix.half }}", "REPORTS": "e2e-${{ matrix.half }}of5"}'
  is "1496 AC-3 each half's artifacts have names of their own" \
    '[.steps[] | select(.uses // "" | startswith("actions/upload-artifact")) | .with.name] == ["e2e-evidence-${{ matrix.half }}of5", "rig-reports-e2e-${{ matrix.half }}of5"]'
  is "1496 AC-2 HyperMe opens itself again in the first half only" \
    '[.steps[] | select(.run // "" | contains("update-test.sh reopen")) | .if] | length == 1 and (.[0] | contains("&& matrix.half == 1"))'
}

# The repository's own list: it reads, and each test on it is a listed test, whose not ok is green.
real_awaiting=$(bash -c ". '$root/scripts/rig-e2e-lib.sh' && awaiting_names e2e")
step_list=real
awaiting=$real_awaiting
real_ok=$(step real "$(every 'not ok')")
step_list='# nothing awaits'
awaiting=""
if [ "$real_ok" = 0 ]; then
  ok "spec 1049: rig/awaiting-checks.txt reads, and names only listed tests"
else
  not_ok "spec 1049: rig/awaiting-checks.txt reads, and names only listed tests: $(cat "$work/real/out")"
fi

without=$(for t in $listed; do [ "$t" = panel_join_refused_says_why ] || printf 'ok %s\\n' "$t"; done)
if [ "$(step missing "$without")" != 0 ] && grep -q "panel_join_refused_says_why did not report ok exactly once" "$work/missing/out"; then
  ok "AC-2 a Google test that never reported is red, by name"
else
  not_ok "AC-2 a Google test that never reported is red, by name: $(cat "$work/missing/out")"
fi

twice="${all_ok}\\nok restart_quits_a_test_copy"
if [ "$(step twice "$twice")" != 0 ] && grep -q "restart_quits_a_test_copy did not report ok exactly once" "$work/twice/out"; then
  ok "AC-2 a test reported twice is red"
else
  not_ok "AC-2 a test reported twice is red: $(cat "$work/twice/out")"
fi

# A made-up list: the first listed test awaits a slice.
first=${listed%% *}
step_list="e2e::$first 1/1"
awaiting=$first
if [ "$(step awaited "$(every 'not ok')")" = 0 ]; then
  ok "spec 1049: an awaiting test that reports not ok once is green"
else
  not_ok "spec 1049: an awaiting test that reports not ok once is green: $(cat "$work/awaited/out")"
fi
if [ "$(step passes "$(every ok)")" != 0 ] && grep -q "$first passes now: take it off rig/awaiting-checks.txt" "$work/passes/out"; then
  ok "spec 1049: an awaiting test that reports ok is red, by name"
else
  not_ok "spec 1049: an awaiting test that reports ok is red, by name: $(cat "$work/passes/out")"
fi
if [ "$(step unreported "$(every 'not ok' '\\n#   reported 0 times, not once')")" != 0 ] \
  && grep -q "$first awaits a slice, but did not report not ok exactly once" "$work/unreported/out"; then
  ok "spec 1049: an awaiting test whose only not ok is the tally's is red"
else
  not_ok "spec 1049: an awaiting test whose only not ok is the tally's is red: $(cat "$work/unreported/out")"
fi
step_list='# nothing awaits'
awaiting=""

if [ "$(step empty "$all_ok" empty)" != 0 ] && grep -q "no test list" "$work/empty/out"; then
  ok "AC-2 a list that cannot be read is red, never an empty pass"
else
  not_ok "AC-2 a list that cannot be read is red, never an empty pass: $(cat "$work/empty/out")"
fi

# AC-3: in the evidence upload's paths.
evidence=$(awk '/^      - name: Keep the run.s evidence/ { s = 1; next } s && /^      - / { exit } s' "$wf")
for f in 'e2e/data/google-calls.jsonl' 'e2e/*/data/google-calls.jsonl' 'e2e/packets.txt' 'e2e/tcpdump.err'; do
  if printf '%s\n' "$evidence" | grep -qF -- "\${{ runner.temp }}/$f"; then
    ok "AC-3 the evidence keeps $f"
  else
    not_ok "AC-3 the evidence keeps $f"
  fi
done

if [ "$failures" -gt 0 ]; then
  echo "# $failures case(s) failed"
  exit 1
fi
echo "# all cases passed"
