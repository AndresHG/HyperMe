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

# expect NAME EXIT WORDS [OPTION]: runs the script on the sides' files; its exit and its words.
expect() {
  code=0
  # shellcheck disable=SC2086 # no option, or one
  HM_PANEL_SAMPLER="$work/sampler" sh "$here/panel-idle.sh" ${4:-} --out "$work/report.md" none "$work/run" > "$work/out" 2>&1 || code=$?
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

# --reopen: "alone close1 close10 close50 close100", in KiB.
reopened() { rm -f "$work/report.md"; printf '%s\n' "$1" > "$work/reopen"; }
reopened "52000 55200 55300 55280 55310"
expect "the same few MB after 100 openings are flat" 0 "verdict: FLAT" --reopen
grep -q "verdict: FLAT" "$work/report.md" || { echo "FAIL: --reopen --out has no verdict" >&2; failures=$((failures + 1)); }
reopened "52000 55200 55300 56400 56324"
expect "exactly 1 MB from close 10 to close 100" 0 "verdict: FLAT" --reopen
reopened "52000 55200 55300 56400 56325"
expect "1 KiB over 1 MB" 1 "verdict: RISING (over 1 MB from close 10 to close 100)" --reopen
reopened "52000 55200 55216 55232 55248"
expect "a small rise at every reading" 1 "verdict: RISING (a rise at every reading)" --reopen
reopened "52000 58000 55300 55400 55500"
expect "a first close above the rest is no rise at every reading" 0 "verdict: FLAT" --reopen
reopened "opening 37: the panel did not open (the click answered 503)"
expect "an opening that failed is not measured" 2 "NOT MEASURED: opening 37" --reopen
reopened "52000 55200 55300 55400"
expect "a missing reading is not measured" 2 "NOT MEASURED: 52000" --reopen

# The real loop of --reopen, before it costs a hosted Mac: a copy of the script beside a guard that lets
# it run, with stand-ins for the app, the rig's click, footprint, the helpers and the waits. Each click
# writes the app's own mark; the click numbered $MISS does nothing.
tree="$work/tree"
mkdir -p "$tree/scripts" "$tree/rig/probe" "$tree/bin"
cp "$here/panel-idle.sh" "$here/sample-lib.sh" "$tree/scripts/"
echo 'rig_hosted_guard() { :; }' > "$tree/rig/probe/guard.sh"
cat > "$tree/bin/app" <<'SH'
#!/bin/sh
data=$(sed -n 's/^data_dir = "\(.*\)"$/\1/p' "$HYPERME_RIG")
mkdir -p "$data"
[ -s "$data/config.toml" ] || printf 'workdays = ["mon"]\nendpoint = "http://127.0.0.1:4100/v1"\n' > "$data/config.toml"
exec /bin/sleep 300
SH
cat > "$tree/bin/curl" <<'SH'
#!/bin/sh
n=$(($(cat "$CLICKS") + 1)); echo "$n" > "$CLICKS"
if [ "$n" != "${MISS:-}" ]; then
  if [ $((n % 2)) = 1 ]; then printf 'drawn panel\t%s\n' "$n"; else printf 'closed Bubble\t%s\n' "$n"; fi >> "$MARKS"
fi
printf 200
SH
cat > "$tree/bin/footprint" <<'SH'
#!/bin/sh
kib=20000
case "$4" in 99000[12]) ;; *) kib=30000; [ ! -s "$MARKS" ] || kib=33200 ;; esac
echo "app [$4]: 64-bit    Footprint: $((kib * 1024)) B (16384 bytes per page)"
SH
printf '#!/bin/sh\necho 990001\necho 990002\n' > "$tree/bin/pgrep"
cat > "$tree/bin/responsible" <<'SH'
#!/bin/sh
app=$1
for p in "$@"; do echo "$p $app"; done
SH
printf '#!/bin/sh\n/bin/sleep 0.02\n' > "$tree/bin/sleep"
cat > "$tree/bin/date" <<'SH'
#!/bin/sh
case "$1" in -v*) echo Sun ;; *) exec /bin/date "$@" ;; esac
SH
chmod +x "$tree"/bin/*
# loop NAME EXIT WORDS [MISSED CLICK]
loop() {
  rm -rf "$work/loop"; echo 0 > "$work/clicks"
  code=0
  env -u HM_PANEL_SAMPLER PATH="$tree/bin:$PATH" CLICKS="$work/clicks" MARKS="$work/loop/reopen/marks.tsv" MISS="${4:-}" \
    HM_RESPONSIBLE_PID="$tree/bin/responsible" sh "$tree/scripts/panel-idle.sh" --reopen "$tree/bin/app" "$work/loop" > "$work/out" 2>&1 || code=$?
  if [ "$code" = "$2" ] && grep -qF -- "$3" "$work/out"; then echo "ok: $1"
  else echo "FAIL: $1 (exit $code, not $2 with '$3')" >&2; cat "$work/out" >&2; failures=$((failures + 1)); fi
}
loop "the real loop opens and closes 100 times" 0 "verdict: FLAT"
printf '0 30000 40000 70000\n1 33200 40000 73200\n10 33200 40000 73200\n50 33200 40000 73200\n100 33200 40000 73200\n' > "$work/want"
if tail -n +2 "$work/loop/reopen/readings.tsv" | tr '\t' ' ' | cmp -s - "$work/want" && [ "$(cat "$work/clicks")" = 200 ]; then
  echo "ok: five readings, of the app and its helpers, from 200 clicks"
else
  echo "FAIL: the loop's readings or clicks" >&2; cat "$work/loop/reopen/readings.tsv" "$work/clicks" >&2; failures=$((failures + 1))
fi
loop "an opening the app never made is not measured" 2 "NOT MEASURED: opening 37: the panel did not open" 73
loop "a close the app never made is not measured" 2 "NOT MEASURED: opening 37: the panel did not close" 74
grep -q '^10	' "$work/loop/reopen/readings.tsv" || { echo "FAIL: the readings before the miss are lost" >&2; failures=$((failures + 1)); }

# Without stand-in rounds it starts a rig build, so it refuses anywhere but a hosted Mac.
code=0
env -u HM_PANEL_SAMPLER -u GITHUB_ACTIONS sh "$here/panel-idle.sh" none "$work/run" > "$work/out" 2>&1 || code=$?
if [ "$code" = 2 ] && grep -q REFUSED "$work/out"; then echo "ok: refused off a hosted Mac"
else echo "FAIL: not refused off a hosted Mac (exit $code)" >&2; failures=$((failures + 1)); fi

[ "$failures" = 0 ] || { echo "$failures failed" >&2; exit 1; }
echo "all passed"
