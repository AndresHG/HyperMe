#!/bin/sh
# #1224 AC-6: the first captured sample on a microphone left idle, the run of
# docs/research/2026-12-22-mic-start.md, section 5, item 1. One test copy sends itself 20 taps of
# the hotkey, at least 90 s apart (`HYPERME_PERF_TAPS`, `HYPERME_PERF_TAP_GAP_MS`; each tap held
# 100 ms and cancelled, no audio sent), and is then stopped by its own pid. About 31 minutes.
#
# Per tap it reports:
# - `first sample` less `press`, from the perf marks (`HYPERME_PERF_LOG`, the microphone's clock);
# - the trace's first sample, from the press too (`press_wait_us`, then the `mic_start` span's end
#   less `first_sample_ago_us`), and its first frame (that end, from when the engine took the
#   key-down), from the test copy's trace store.
#
# The report gives the median and 90th percentile of each, the framing between them, and
# whether the trace's first sample agrees with the marks within 2 ms at the median: the two
# clocks lined up. Numbers only: no audio is kept and nothing is sent.
#
#   scripts/mic-first-sample.sh [--taps 20] [--gap 90] [--out FILE] APP
#   scripts/mic-first-sample.sh [--taps N] --report DIR   # the report alone (tests)
#
# APP must be a test copy (a build under target/ or a temporary folder), checked by
# scripts/keydown-turns.sh's own admission; the installed HyperMe is refused, and the app itself
# refuses to start from an installed place (`HYPERME_REQUIRE_TEST_COPY`). The owner's running
# HyperMe is never quit: only the pid this script started is stopped.
#
# Local only, never in CI: macOS, a display, the Microphone permission for the test copy, the
# built-in microphone as the input, and traces kept in the test copies' config ("HyperMe Dev",
# History on, the default). The coordinator starts it while the owner is away from the Mac.
set -eu
# Numbers with a decimal point whatever the Mac's language (see scripts/gate-391.sh).
unset LC_ALL
export LC_NUMERIC=C
# An installed HyperMe this script reaches by any path refuses to start (#820); a test copy starts.
export HYPERME_REQUIRE_TEST_COPY=1

here=$(cd "$(dirname "$0")" && pwd)
taps=20
gap=90
out=""
report_only=""
while [ $# -gt 0 ]; do
  case "$1" in
    --taps | --gap | --out | --report)
      [ $# -ge 2 ] || { echo "$1 needs a value." >&2; exit 2; } ;;
  esac
  case "$1" in
    --taps) taps="$2"; shift 2 ;;
    --gap) gap="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    --report) report_only="$2"; shift 2 ;;
    *) break ;;
  esac
done
case "$taps$gap" in
  *[!0-9]* | "") echo "--taps and --gap take whole numbers." >&2; exit 2 ;;
esac
[ "$taps" -ge 1 ] || { echo "--taps must be 1 or more." >&2; exit 2; }
# The point of the run is a microphone left idle: never less than 90 s between taps.
[ "$gap" -ge 90 ] || { echo "--gap must be 90 s or more." >&2; exit 2; }

# `first sample` less `press`, in ms, one line per tap, from one marks file.
marks_ms() {
  sort -t "$(printf '\t')" -k2,2n "$1" | awk -F '\t' '
    $1=="press" { press=$2; open=1; next }
    $1=="first sample" && open { printf "%.1f\n", ($2-press)/1e6; open=0 }'
}

# The trace store's rows, one per tap, in us: column 1 of traces.tsv is the `mic_start` span's end,
# column 2 the age it recorded ("-" when the microphone could not tell) and column 3 the press's
# wait for the engine ("-" when the trace has none).
frame_ms() { awk -F '\t' '{ printf "%.1f\n", $1/1000 }' "$1"; }
trace_sample_ms() { awk -F '\t' '$2!="-" && $3!="-" { printf "%.1f\n", ($3+$1-$2)/1000 }' "$1"; }

# The median and the 90th percentile (nearest rank) of the numbers on stdin, or "-".
quantiles() {
  sort -n | awk '{ a[NR]=$1 } END {
    if (NR==0) { print "- / -"; exit }
    m=(NR%2) ? a[(NR+1)/2] : (a[NR/2]+a[NR/2+1])/2
    r=int(0.9*NR); if (r<0.9*NR) r++; if (r<1) r=1
    printf "%.1f / %.1f\n", m, a[r] }'
}

# The report from DIR, which holds run.marks, traces.tsv and load.
report() {
  dir=$1
  n_marks=$(marks_ms "$dir/run.marks" 2>/dev/null | wc -l | tr -d ' ')
  n_traces=$(wc -l < "$dir/traces.tsv" 2>/dev/null | tr -d ' ' || echo 0)
  n_aged=$(trace_sample_ms "$dir/traces.tsv" 2>/dev/null | wc -l | tr -d ' ')
  echo "| Measure | Taps | Median / 90th, ms |"
  echo "| --- | --- | --- |"
  echo "| Press to first sample, perf marks (\`first sample\` less \`press\`) | $n_marks | $(marks_ms "$dir/run.marks" 2>/dev/null | quantiles) |"
  echo "| Press to first sample, trace (\`first_sample_ms\`) | $n_aged | $(trace_sample_ms "$dir/traces.tsv" 2>/dev/null | quantiles) |"
  echo "| Engine to first frame, trace (\`first_audio_ms\`) | $n_traces | $(frame_ms "$dir/traces.tsv" 2>/dev/null | quantiles) |"
  echo "| Framing and loop (first frame less first sample, trace) | $n_aged | $(awk -F '\t' '$2!="-" { printf "%.1f\n", $2/1000 }' "$dir/traces.tsv" 2>/dev/null | quantiles) |"
  echo
  echo "Load before the run (one-minute average): $(cat "$dir/load" 2>/dev/null || echo -)."
  if [ "$n_marks" -ne "$taps" ] || [ "$n_traces" -ne "$taps" ] || [ "$n_aged" -ne "$taps" ]; then
    echo "Verdict: not measured ($taps taps asked; $n_marks in the marks, $n_traces traces, $n_aged with a first sample)."
    return 1
  fi
  # Tap by tap, in order: the trace's first sample less the marks', both from the press.
  marks_ms "$dir/run.marks" > "$dir/a"
  trace_sample_ms "$dir/traces.tsv" > "$dir/b"
  paste "$dir/a" "$dir/b" | awk '{ d=$2-$1; print (d<0)?-d:d }' | sort -n | awk -v t="$taps" '
    { a[NR]=$1 } END {
      m=(NR%2) ? a[(NR+1)/2] : (a[NR/2]+a[NR/2+1])/2
      printf "Clocks: the trace and the marks differ by %.1f ms at the median, %.1f ms at most. Within 2 ms: %s\n", m, a[NR], (m<=2)?"passed":"failed"
      exit (m<=2)?0:1 }'
}

if [ -n "$report_only" ]; then
  report "$report_only"
  exit $?
fi

[ $# -eq 1 ] || { echo "usage: scripts/mic-first-sample.sh [--taps N] [--gap S] [--out FILE] APP" >&2; exit 2; }
app=$(sh "$here/keydown-turns.sh" --admit "$1")
if [ "$app" = refused ] || [ -z "$app" ]; then
  echo "$1 does not resolve to a test copy: give a build under target/ or a temporary folder." >&2
  exit 2
fi
[ -x "$app" ] || { echo "No app at $app: build it with 'cargo build --release -p hyperme-app --features custom-protocol'." >&2; exit 1; }
command -v sqlite3 >/dev/null 2>&1 || { echo "sqlite3 is needed to read the trace store." >&2; exit 1; }
store="$HOME/Library/Application Support/HyperMe Dev/history/history.sqlite3"

work=$(mktemp -d)
app_pid=""
sleeper=""
# The copy runs in the background, where Ctrl-C does not reach it: stop it on any way out.
trap '[ -n "$app_pid" ] && kill -9 "$app_pid" 2>/dev/null; [ -n "$sleeper" ] && kill "$sleeper" 2>/dev/null; rm -rf "$work"' EXIT
trap 'exit 130' INT TERM HUP

# A wait that a TERM or HUP ends at once (a plain `sleep` holds the trap until it ends).
pause() {
  sleep "$1" &
  sleeper=$!
  wait "$sleeper" || true
  sleeper=""
}

# The first tap 10 s after the app starts its taps (after its own start-up), the rest `gap`
# apart, then 30 s of margin for a slow start and for the last tap to end.
hold=$((10 + (taps - 1) * gap + 30))
sysctl -n vm.loadavg | awk '{ print $2 }' > "$work/load"
since=$(($(date +%s) * 1000))
env HYPERME_NO_WALKTHROUGH=1 HYPERME_PERF_LOG="$work/run.marks" HYPERME_PERF_TAPS="$taps" \
  HYPERME_PERF_TAP_GAP_MS=$((gap * 1000)) "$app" >/dev/null 2>&1 &
app_pid=$!
echo "Test copy pid $app_pid: $taps taps $gap s apart, about $((hold / 60 + 1)) minutes." >&2
pause 5
kill -0 "$app_pid" 2>/dev/null || { echo "The copy stopped at launch." >&2; app_pid=""; exit 1; }
pause $((hold - 5))
kill "$app_pid" 2>/dev/null || true
# Up to 10 s to quit, then it is stopped hard; only this pid, never by name.
n=0
while kill -0 "$app_pid" 2>/dev/null && [ "$n" -lt 10 ]; do sleep 1; n=$((n + 1)); done
kill -9 "$app_pid" 2>/dev/null || true
wait "$app_pid" 2>/dev/null || true
app_pid=""
until=$(($(date +%s) * 1000))

# Read only: the dictation traces written between the launch and the stop, in order. Another test
# copy dictating in that window would add traces; the count check then says "not measured".
if [ -f "$store" ]; then
  sqlite3 -readonly -separator "$(printf '\t')" "$store" \
    "SELECT s.start_us + s.duration_us, COALESCE(json_extract(s.fields, '\$.first_sample_ago_us'), '-'),
            COALESCE(json_extract(d.fields, '\$.press_wait_us'), '-')
       FROM trace t JOIN span s ON s.trace_id = t.id JOIN span d ON d.trace_id = t.id AND d.idx = 0
      WHERE t.kind = 'dictation' AND s.name = 'mic_start' AND t.started_ms >= $since AND t.started_ms <= $until
      ORDER BY t.started_ms" > "$work/traces.tsv"
else
  : > "$work/traces.tsv"
fi

status=0
{
  echo "The first captured sample on an idle microphone (#1224), $taps taps $gap s apart."
  echo "Machine: $(sysctl -n hw.model), macOS $(sw_vers -productVersion)."
  echo
  report "$work" || status=1
} > "$work/report.md"
cat "$work/report.md"
[ -n "$out" ] && cp "$work/report.md" "$out"
exit "$status"
