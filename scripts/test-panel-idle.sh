#!/bin/sh
# #1458 (spec 1049 AC-14, R-20, R-21): scripts/panel-idle.sh, given stand-in rounds, is red over
# each limit and never green on a round that was not measured. Starts no app; Linux and macOS.
#
#   sh scripts/test-panel-idle.sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0

# The stand-in round: line N of $SAMPLES/SIDE, "alone open after cpu_alone cpu_open".
cat > "$work/sampler" <<'SH'
#!/bin/sh
sed -n "${2}p" "$SAMPLES/$1"
SH
chmod +x "$work/sampler"
export SAMPLES="$work"

# expect NAME EXIT WORDS: runs the script on the two sides' files; its exit and its words.
expect() {
  code=0
  HM_PANEL_SAMPLER="$work/sampler" sh "$here/panel-idle.sh" --out "$work/report.md" none "$work/run" > "$work/out" 2>&1 || code=$?
  if [ "$code" = "$2" ] && grep -qF -- "$3" "$work/out"; then echo "ok: $1"
  else echo "FAIL: $1 (exit $code, not $2 with '$3')" >&2; cat "$work/out" >&2; failures=$((failures + 1)); fi
}
web() { printf '%s\n' "$@" > "$work/web"; }
native() { printf '%s\n' "$@" > "$work/native"; }

web "60000 90000 80000 0.01 0.04" "60000 91000 80000 0.01 0.04" "60000 90500 80000 0.01 0.04"
good="60000 68000 61000 0.01 0.02"
native "$good" "$good" "$good"
expect "within every limit" 0 "verdict: GREEN"
grep -q "one rig build of commit" "$work/report.md" || { echo "FAIL: the report does not say what it measured" >&2; failures=$((failures + 1)); }
grep -q "verdict: GREEN" "$work/report.md" || { echo "FAIL: --out has no verdict" >&2; failures=$((failures + 1)); }

native "$good" "60000 99000 70000 0.01 0.90" "$good"
expect "one bad round does not decide: the median does" 0 "verdict: GREEN"

bad="60000 72289 61000 0.01 0.02"
native "$bad" "$bad" "$bad"
expect "1 KiB over 12 MB" 1 "over 12 MB"
at="60000 72288 62048 0.01 0.03"
native "$at" "$at" "$at"
expect "exactly at each limit" 0 "verdict: GREEN"

web "60000 65000 61000 0.01 0.04" "60000 65000 61000 0.01 0.04" "60000 65000 61000 0.01 0.04"
native "$good" "$good" "$good"
expect "the spread of CPU alone is said" 1 "CPU alone read from 0.010% to 0.010%"
expect "more than the web panel" 1 "more than the web panel"
web "60000 90000 80000 0.01 0.04" "60000 91000 80000 0.01 0.04" "60000 90500 80000 0.01 0.04"

bad="60000 68000 62049 0.01 0.02"
native "$bad" "$bad" "$bad"
expect "1 KiB over 2 MB left after the close" 1 "over 2 MB left"
bad="60000 68000 61000 0.01 0.04"
native "$bad" "$bad" "$bad"
expect "0.03 points of CPU" 1 "over 0.02 points"

native "$good" "the panel did not open (the click answered 503)" "$good"
expect "a panel that did not open is not measured" 2 "NOT MEASURED: round 2, native: the panel did not open"
native "$good" "$good"
expect "a missing round is not measured" 2 "NOT MEASURED: round 3, native: no reading"
native "60000 68000 0.01 0.02" "$good" "$good"
expect "four numbers are not a round" 2 "NOT MEASURED: round 1, native"

# Without stand-in rounds it starts a rig build, so it refuses anywhere but a hosted Mac.
code=0
env -u HM_PANEL_SAMPLER -u GITHUB_ACTIONS sh "$here/panel-idle.sh" none "$work/run" > "$work/out" 2>&1 || code=$?
if [ "$code" = 2 ] && grep -q REFUSED "$work/out"; then echo "ok: refused off a hosted Mac"
else echo "FAIL: not refused off a hosted Mac (exit $code)" >&2; failures=$((failures + 1)); fi

[ "$failures" = 0 ] || { echo "$failures failed" >&2; exit 1; }
echo "all passed"
