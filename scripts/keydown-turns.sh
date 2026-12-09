#!/bin/sh
# Spec 671 AC-7 (issue 702): key-down on the built-in microphone, before and after a change,
# taken in turns in one sitting. Each round starts one test copy of each build with
# `HYPERME_PERF_TAPS` (the app taps its own hotkey, each tap held 100 ms and cancelled, no audio
# sent) and `HYPERME_PERF_LOG`, then stops it by its own pid. The measure is `first sample` less
# `press` per tap; the report gives each round's median, each build's median over all its taps,
# the difference, whether it is within 5 ms, and the load average before each run. Numbers only.
#
#   scripts/keydown-turns.sh [--rounds 3] [--taps 20] [--out FILE] BEFORE_APP AFTER_APP
#   scripts/keydown-turns.sh --report DIR     # the report alone, from a folder of marks (tests)
#
# Local only, never in CI: macOS, a display, the Microphone permission for the app that runs it,
# and the built-in microphone as the input (no headset connected: a build before #645's fix
# would record from it). A copy run from a build folder is a test copy: it keeps "HyperMe Dev"
# and opens no window. The owner's installed HyperMe keeps running; it is never quit by name.
set -eu

rounds=3
taps=20
out=""
report_only=""
while [ $# -gt 0 ]; do
  case "$1" in
    --rounds) rounds="$2"; shift 2 ;;
    --taps) taps="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    --report) report_only="$2"; shift 2 ;;
    *) break ;;
  esac
done

# `first sample` less `press`, in ms, one line per tap, from one marks file.
taps_ms() {
  sort -t "$(printf '\t')" -k2,2n "$1" | awk -F '\t' '
    $1=="press" { press=$2; open=1; next }
    $1=="first sample" && open { printf "%.1f\n", ($2-press)/1e6; open=0 }'
}

# The median of the numbers on stdin, or "-" for none.
median() {
  sort -n | awk '{ a[NR]=$1 } END {
    if (NR==0) { print "-"; exit }
    if (NR%2) printf "%.1f\n", a[(NR+1)/2]; else printf "%.1f\n", (a[NR/2]+a[NR/2+1])/2 }'
}

# The report from DIR, which holds <side>-<round>.marks and <side>-<round>.load.
report() {
  dir=$1
  echo "| Round | Before: median, taps | After: median, taps | Load before (before / after) |"
  echo "| --- | --- | --- | --- |"
  r=1
  while [ -f "$dir/before-$r.marks" ] || [ -f "$dir/after-$r.marks" ]; do
    row="| $r"
    for side in before after; do
      f="$dir/$side-$r.marks"
      if [ -f "$f" ]; then
        row="$row | $(taps_ms "$f" | median) ms, $(taps_ms "$f" | wc -l | tr -d ' ')"
      else
        row="$row | -"
      fi
    done
    echo "$row | $(cat "$dir/before-$r.load" 2>/dev/null || echo -) / $(cat "$dir/after-$r.load" 2>/dev/null || echo -) |"
    r=$((r + 1))
  done
  b=$(for f in "$dir"/before-*.marks; do [ -f "$f" ] && taps_ms "$f"; done | median)
  a=$(for f in "$dir"/after-*.marks; do [ -f "$f" ] && taps_ms "$f"; done | median)
  echo
  echo "Before: $b ms. After: $a ms."
  if [ "$b" = "-" ] || [ "$a" = "-" ]; then
    echo "AC-7: not measured (no tap with a first sample on one side)."
    return 1
  fi
  awk -v b="$b" -v a="$a" 'BEGIN { d=a-b; s=(d<0)?-d:d
    printf "Difference: %+.1f ms. AC-7 (within 5 ms): %s\n", d, (s<=5)?"passed":"failed"
    exit (s<=5)?0:1 }'
}

if [ -n "$report_only" ]; then
  report "$report_only"
  exit $?
fi

[ $# -eq 2 ] || { echo "usage: scripts/keydown-turns.sh [--rounds N] [--taps N] [--out FILE] BEFORE_APP AFTER_APP" >&2; exit 2; }
before=$1
after=$2
for app in "$before" "$after"; do
  [ -x "$app" ] || { echo "No app at $app: build it with 'cargo build --release -p hyperme-app --features custom-protocol'." >&2; exit 1; }
done

work=$(mktemp -d)
app_pid=""
trap '[ -n "$app_pid" ] && kill "$app_pid" 2>/dev/null; rm -rf "$work"' EXIT

# The taps start 10 s after launch and come every 1.6 s; then a few seconds for the last stop.
hold=$((10 + (taps * 16 + 9) / 10 + 5))

# One run of one build: writes $work/<side>-<round>.marks and .load.
run() {
  side=$1 round=$2 app=$3
  sysctl -n vm.loadavg | awk '{ print $2 }' > "$work/$side-$round.load"
  env HYPERME_NO_WALKTHROUGH=1 HYPERME_PERF_LOG="$work/$side-$round.marks" \
    HYPERME_PERF_TAPS="$taps" "$app" >/dev/null 2>&1 &
  app_pid=$!
  echo "round $round, $side: pid $app_pid, $hold s" >&2
  sleep 5
  kill -0 "$app_pid" 2>/dev/null || { echo "$side: the copy stopped at launch." >&2; app_pid=""; exit 1; }
  sleep $((hold - 5))
  kill "$app_pid" 2>/dev/null || true
  wait "$app_pid" 2>/dev/null || true
  app_pid=""
  sleep 2
}

r=1
while [ "$r" -le "$rounds" ]; do
  run before "$r" "$before"
  run after "$r" "$after"
  r=$((r + 1))
done

{
  echo "Key-down on the built-in microphone, \`first sample\` less \`press\`, $taps taps per run, $rounds rounds in turns."
  echo "Machine: $(sysctl -n hw.model), macOS $(sw_vers -productVersion). Load: the one-minute average."
  echo
  report "$work" || true
} | tee "$work/report.md"
[ -n "$out" ] && cp "$work/report.md" "$out"
grep -q "AC-7 (within 5 ms): passed" "$work/report.md"
