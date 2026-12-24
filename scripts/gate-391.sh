#!/bin/sh
# Spec 391, slice 1a: the owner's gate for the native bubble (AC-23, R-33 to R-36, R-50). One
# short test copy of a measuring build, stopped by its own pid; the owner's installed HyperMe keeps
# running (and keeps dictating: the copy's own hotkey presses go nowhere). About 8 minutes:
# 20 hotkey taps in the app (`HYPERME_PERF_TAPS`), 100 s idle, 100 s idle with the ring on, then
# 3 minutes of gestures by the owner with TextEdit in front (a notification says when to start and
# stop): hover the bubble, click it, drag it, and one long drag of about 30 s.
#
# The 0.1 bead is no longer measured here: it ran with the 0.2 preview switch off, and that
# switch was removed on 4 December 2026 (#497). The reference is the bead row recorded in
# docs/results/2026-12-04-hyper-gate-3.md (per process, the corrected method): the copy 26.0 MB, the copy
# and its new WebKit helpers 66.4 MB, idle CPU 2.02%; tap to recording 60.3 ms and to the pill's
# first frame 87.0 ms (medians). Not gate 1 or 2's totals, which counted every new WebKit process.
#
# Memory is the physical footprint (`footprint`) of the copy and the WebKit helpers new since it
# started; CPU is the CPU time they used over each 100 s, from `ps`. Key-down to recording and to
# the pill's first frame come from the perf marks (`HYPERME_PERF_LOG`, as scripts/measure-pill.sh).
# Focus and drag steps come from the gate's own log (app/src-tauri/src/gate391.rs).
#
#   cargo build --release -p hyperme-app --features custom-protocol,gate391
#   scripts/gate-391.sh [--out FILE] [--only native|gestures|hyper|sheet] [--watch] [path/to/hyperme]
#
# `--only hyper` is the owner's gate for Hyper in the native bubble (Hyper.swift, the gate plan of
# `HyperSpike`): one copy, the bubble in the middle of the main screen, about 6 minutes measured
# with nothing to do (20 taps, then 100 s of Hyper still, 80 s alive, 80 s listening with a
# made-up voice level), then the owner's gestures with the live count, stopping once all are done
# (6 minutes at most). It reports idle memory and CPU per mode, key-down to recording, to Hyper's
# first listening frame and to the pill's first frame, and the focus and drag tables. Hyper's
# small movements while waiting are on (one every 20 to 60 s), and the report counts those that
# fell in each window. With `--watch` the copy stops after the listening window, with no gestures
# to do (about 6 minutes, nothing to do but look).
#
# `--only sheet` is slice 3's live check of the quick sheet: one copy, the bubble in the middle of
# the main screen, clicks that open the sheet (`HYPERME_GATE_391_SHEET`). The person follows the
# steps the terminal prints (spec 1049, slice 0: 55 s untouched, 20 opens each closed by a click outside;
# a click on the terminal, a 21st open, Return, 100 s untouched; a click outside, Return, 60 s untouched;
# about 7 minutes). It reports click to the sheet's first frame with content (R-32), memory and CPU
# with Hyper alone, with the panel open (over 100 s, R-21) and after it closed, each close cause seen
# (R-26) and the focus table. A reading taken while the panel was not in the state it names is n/a.
#
# `--only gestures` runs the native copy for the owner's gestures alone: no taps, no idle
# windows, the bubble in the middle of the main screen (away from the owner's own HyperMe), a live
# count of hovers, clicks, drags and the slow drag on the terminal, and it stops once all are
# done (6 minutes at most). It prints only the focus and drag tables and sends no notification.
#
# Local only, never in CI: it needs a display and the Microphone permission. Numbers only.
# It keeps a copy of the test copies' config ("HyperMe Dev") and puts it back at the end. Stopped early (Ctrl-C or TERM), it stops the copy, writes the
# report with what it measured so far (marked as stopped), puts the config back and exits.
set -eu
# Numbers with a decimal point whatever the Mac's language: under es_ES awk printed "1,50", which
# bc refused ("Parse error"), and read ps's "0:01.50" as 1 s (run A on the owner's Mac, 20 Dec).
unset LC_ALL
export LC_NUMERIC=C
# An installed HyperMe this script reaches by any path refuses to start (#820); a test copy starts.
export HYPERME_REQUIRE_TEST_COPY=1

out=""
only=""
watch=""
raw=""
check_numbers=""
app="target/release/hyperme"
while [ $# -gt 0 ]; do
  case "$1" in
    --out) out="$2"; shift 2 ;;
    --only) only="$2"; shift 2 ;;
    # Spec 1364, slice 0 (scripts/pill-spike.sh): the way the pill is shown, and a folder that
    # keeps the run's raw files.
    --pill) export HYPERME_PILL_WAY="$2"; shift 2 ;;
    --raw) raw="$2"; shift 2 ;;
    --watch) watch=1; shift ;;
    --check-numbers) check_numbers=1; shift ;;
    *) app="$1"; shift ;;
  esac
done
# to_secs: ps times on stdin, their sum in seconds with two decimals.
to_secs() {
  awk '{ n=split($1, a, ":"); s=0; for (i=1; i<=n; i++) s=s*60+a[i]; t+=s } END { printf "%.2f", t }'
}
# --check-numbers (offline, scripts/test-gate-391.sh): the arithmetic the run uses, on fixed
# inputs, with no app or display.
if [ -n "$check_numbers" ]; then
  c=$(printf '0:01.50\n1:00.25\n' | to_secs)
  echo "cpu $c"
  echo "percent $(echo "scale=2; ($c - 0.25) * 100 / 30" | bc)"
  exit 0
fi
[ -x "$app" ] || { echo "No app at $app: build it with --features custom-protocol,gate391." >&2; exit 1; }
# Signed with the local Team ID identity, so the copy reads the provider keys without a
# keychain dialog that would block its main thread (issue 522); otherwise one line says so.
# shellcheck source=scripts/signing.sh
. "$(dirname "$0")/signing.sh"
sign_test_binary "$app" || true

config="$HOME/Library/Application Support/HyperMe Dev/config.toml"
[ -f "$config" ] || { echo "No test-copy config at $config: run a test copy once first." >&2; exit 1; }
# One test copy at a time: they all keep the "HyperMe Dev" folder. The installed app keeps its own.
beside=$(ps -Ao pid=,comm= | awk '/\/hyperme$/ && !/\/Applications\/HyperMe\.app\/Contents\/MacOS\/hyperme$/ { print $1 }')
[ -z "$beside" ] || { echo "Another test copy runs (pid $(echo "$beside" | tr '\n' ' ')): not starting." >&2; exit 1; }
users=$(lsof -t +d "$(dirname "$config")" 2>/dev/null || true)
[ -z "$users" ] || { echo "\"HyperMe Dev\" is in use (pid $(echo "$users" | tr '\n' ' ')): not starting." >&2; exit 1; }
work=$(mktemp -d)
cp "$config" "$work/config.backup"
app_pid=""
stopped=""
reported=""
# Puts the config back (atomically: a copy renamed over it, so it is never left half-written)
# and removes the work folder. Signals are ignored from here on.
# shellcheck disable=SC2329 # called by the trap below
cleanup() {
  trap '' INT TERM
  [ -n "$app_pid" ] && kill "$app_pid" 2>/dev/null
  cp "$work/config.backup" "$config.restore" && mv "$config.restore" "$config"
  [ -n "$raw" ] && mkdir -p "$raw" && cp "$work"/*.marks "$work"/*.idle "$work"/pill.log "$raw"/ 2>/dev/null
  rm -rf "$work"
}
# Whether $app_pid still names the binary under test (a pid can be reused once it exits).
# shellcheck disable=SC2329 # called by stop(), which the traps call
is_copy() {
  [ -n "$app_pid" ] && [ "$(basename "$(ps -o comm= -p "$app_pid" 2>/dev/null)")" = "$(basename "$app")" ]
}
# Ctrl-C (130) or TERM (143): stop the copy, report what was measured, then exit; the EXIT trap
# puts the config back.
# shellcheck disable=SC2329 # called by the traps below
stop() {
  trap '' INT TERM
  set +e
  stopped=1
  if is_copy; then
    kill "$app_pid" 2>/dev/null
    n=0
    while [ "$n" -lt 50 ] && kill -0 "$app_pid" 2>/dev/null; do sleep 0.1; n=$((n + 1)); done
    is_copy && kill -9 "$app_pid" 2>/dev/null
    wait "$app_pid" 2>/dev/null
  fi
  app_pid=""
  if [ -z "$reported" ]; then
    echo "Stopped before the end: writing what was measured." >&2
    report_all
  fi
  exit "$1"
}
# The watcher: a kill -9 runs no trap, so it waits, asleep, for this script to be gone (the end of
# its pipe, which only the script holds) and then stops the copy, by its pid while it still names
# the binary, and puts the config back. After a normal end the work folder is gone: nothing to do.
mkfifo "$work/alive"
# shellcheck disable=SC2094 # opened by both ends, not read and written
(
  trap '' INT TERM HUP
  cat "$work/alive" >/dev/null
  [ -d "$work" ] || exit 0
  app_pid=$(cat "$work/pid" 2>/dev/null || true)
  is_copy && kill "$app_pid" 2>/dev/null
  n=0
  while [ "$n" -lt 50 ] && is_copy; do sleep 0.1; n=$((n + 1)); done
  is_copy && kill -9 "$app_pid" 2>/dev/null
  cp "$work/config.backup" "$config.restore" && mv "$config.restore" "$config"
  rm -rf "$work"
) </dev/null >/dev/null 2>&1 &
exec 9>"$work/alive"
trap cleanup EXIT
trap 'stop 130' INT
trap 'stop 143' TERM

# Spec 1364, slice 0: no dictation sound in any run, and the Mac's own sound is left alone.
if [ -n "${HYPERME_PILL_WAY-}" ]; then
  export HYPERME_PILL_LOG="$work/pill.log"
  awk '/^\[/ { d = ($0 == "[dictation]") }
    d && /^(sounds|mute_while_dictating)[ =]/ { next } { print }
    $0 == "[dictation]" { print "sounds = false"; print "mute_while_dictating = false"; seen = 1 }
    END { if (!seen) print "\n[dictation]\nsounds = false\nmute_while_dictating = false" }' \
    "$work/config.backup" > "$config.restore" && mv "$config.restore" "$config"
fi

webkit() { pgrep -f 'com.apple.WebKit' | sort; }
# Each pid with the process macOS holds responsible for it (Activity Monitor's "HyperMe Web
# Content"): WebKit's helpers are XPC services, not children, so this is how they are told apart
# from other apps' (gate 2 of 4 December 2026 counted every WebKit process new on the Mac).
responsible() {
  [ $# -gt 0 ] || return 0
  /usr/bin/python3 -I -c 'import ctypes, sys
f = ctypes.CDLL(None).responsibility_get_pid_responsible_for_pid
f.restype, f.argtypes = ctypes.c_int, [ctypes.c_int]
for p in sys.argv[1:]: print(p, f(int(p)))' "$@"
}
# shellcheck disable=SC2046 # one pid per word
new_webkit() { responsible $(webkit | comm -13 "$work/before" -); }
# A copy started from a terminal is the terminal's responsibility, and so are its helpers (gate 3
# of 4 December 2026 listed them as another app's): a helper is the copy's when it shares the
# copy's responsible process, or names the copy itself.
own() { responsible "$app_pid" | awk '{ print $2 }'; }
pids() {
  { echo "$app_pid"; pgrep -P "$app_pid" || true
    new_webkit | awk -v a="$app_pid" -v o="$(own)" '$2 == a || $2 == o { print $1 }'; } | sort -u
}
# New WebKit processes that belong to other apps: left out of the totals, listed in the report.
others() { new_webkit | awk -v a="$app_pid" -v o="$(own)" '$2 != a && $2 != o { print $1 }'; }
kib() {
  footprint -p "$1" 2>/dev/null | awk '/Footprint:/ {
    v=$0; sub(/.*Footprint: /, "", v); split(v, a, " ");
    n=a[1]; u=a[2]; if (u=="MB") n*=1024; else if (u=="GB") n*=1048576; else if (u=="B") n/=1024;
    printf "%d", n; exit }'
}
# The copy's footprint in MB; with a label, each process (the copy's and others') goes to
# $work/procs as "<label> <copy|other> <pid> <name> <KiB>".
memory() {
  t=0
  for p in $(pids); do
    k=$(kib "$p"); t=$((t + ${k:-0}))
    [ -n "${1:-}" ] && echo "$1 copy $p $(ps -o comm= -p "$p" | sed 's|.*/||') ${k:-0}" >> "$work/procs"
  done
  if [ -n "${1:-}" ]; then
    for p in $(others); do echo "$1 other $p $(ps -o comm= -p "$p" | sed 's|.*/||') $(kib "$p")" >> "$work/procs"; done
  fi
  echo "scale=1; $t / 1024" | bc
}
# CPU seconds used so far by the copy and its helpers (ps prints [[dd-]hh:]mm:ss.cc).
cpu() {
  for p in $(pids); do ps -o time= -p "$p" 2>/dev/null; done | to_secs
}
since() { echo $(( $(date +%s) - started )); }
until_s() { while [ "$(since)" -lt "$1" ]; do sleep 1; done; }
notify() { osascript -e "display notification \"$1\" with title \"HyperMe gate\"" >/dev/null 2>&1 || true; }

# The native copy; writes "$work/<name>.*".
run() {
  name=$1
  webkit > "$work/before"
  env HYPERME_NO_WALKTHROUGH=1 HYPERME_PERF_LOG="$work/$name.marks" HYPERME_PERF_TAPS=20 \
    HYPERME_GATE_391="$work/$name.gate" "$app" >/dev/null 2>&1 9>&- &
  app_pid=$!; echo "$app_pid" > "$work/pid"
  started=$(date +%s)
  echo "$name: pid $app_pid" >&2
  sleep 5
  kill -0 "$app_pid" 2>/dev/null || { echo "$name: the copy stopped at launch (see ~/Library/Logs/DiagnosticReports)." >&2; app_pid=""; exit 1; }
  until_s 60
  c0=$(cpu); until_s 160; c1=$(cpu)
  echo "idle $(memory "$name-idle") $(echo "scale=3; ($c1 - $c0)" | bc)" > "$work/$name.idle"
  # gate391.rs turns the ring on at 170 s and off at 290 s.
  until_s 180; c0=$(cpu); until_s 280; c1=$(cpu)
  echo "ringed $(memory "$name-ringed") $(echo "scale=3; ($c1 - $c0)" | bc)" >> "$work/$name.idle"
  until_s 300
  notify "Start: hover, click and drag the bubble, with one long drag of about 30 s. 3 minutes."
  echo "$name: gestures for 3 minutes" >&2
  until_s 480
  notify "Done, thank you. The test copy stops now."
  kill "$app_pid" 2>/dev/null || { echo "$name: the copy stopped before the end of its run." >&2; app_pid=""; exit 1; }
  wait "$app_pid" 2>/dev/null || true; app_pid=""
  sleep 2
}

# The owner's gestures alone: the bubble in the middle of the main screen, a live count of each
# step on this terminal, and the copy stopped once every count is reached (or after 6 minutes).
count() {
  /usr/bin/python3 -I - "$work/native.gate" <<'PY2'
import json, sys
n = {"entered": 0, "click": 0, "drag_ended": 0}
longest, start, prev = 0.0, None, None
try:
    for line in open(sys.argv[1]):
        o = json.loads(line)
        if o.get("after_ms") == 0 and o.get("event") in n: n[o["event"]] += 1
        if "drag" in o:
            m = o["drag"][5]
            if prev is None or m - prev > 0.1: start = m
            prev = m; longest = max(longest, m - start)
except FileNotFoundError:
    pass
print(f"{min(n['entered'], 10)}/10 {min(n['click'], 10)}/10 {min(n['drag_ended'], 10)}/10 {min(longest, 30):.0f}/30",
      "done" if n["entered"] >= 10 and n["click"] >= 10 and n["drag_ended"] >= 10 and longest >= 25 else "")
PY2
}
gestures() {
  env HYPERME_NO_WALKTHROUGH=1 HYPERME_GATE_391="$work/native.gate" HYPERME_GATE_391_CENTRE=1 \
    "$app" >/dev/null 2>&1 9>&- &
  app_pid=$!; echo "$app_pid" > "$work/pid"
  started=$(date +%s)
  sleep 5
  kill -0 "$app_pid" 2>/dev/null || { echo "gestures: the copy stopped at launch." >&2; app_pid=""; exit 1; }
  echo "gestures: pid $app_pid. Hyper, the test bubble, is in the middle of the screen." >&2
  live_count 360
  kill "$app_pid" 2>/dev/null || { echo "gestures: the copy stopped before the end." >&2; app_pid=""; exit 1; }
  wait "$app_pid" 2>/dev/null || true; app_pid=""
  echo "All done, thank you. The test copy is gone." >&2
}

# The live count on this terminal until every count is reached or `since` passes $1.
live_count() {
  echo "Live count: hovers  clicks  drags  slow drag (seconds)" >&2
  while [ "$(since)" -lt "$1" ]; do
    line=$(count)
    printf '\r%s   ' "$line" >&2
    case "$line" in *done*) break ;; esac
    sleep 1
  done
  echo >&2
}

# Hyper in the native bubble: measured modes, then the owner's gestures (see the header).
hyper() {
  nm "$app" 2>/dev/null | grep -q HyperSpike ||
    { echo "hyper: $app has no Hyper spike: build it with --features custom-protocol,gate391." >&2; exit 1; }
  webkit > "$work/before"
  env HYPERME_NO_WALKTHROUGH=1 HYPERME_PERF_LOG="$work/native.marks" HYPERME_PERF_TAPS=20 \
    HYPERME_GATE_391="$work/native.gate" HYPERME_GATE_391_CENTRE=1 \
    HYPERME_HYPER_SPIKE="$work/hyper.phases" HYPERME_HYPER_SPIKE_PLAN=gate "$app" >/dev/null 2>&1 9>&- &
  app_pid=$!; echo "$app_pid" > "$work/pid"
  started=$(date +%s)
  echo "hyper: pid $app_pid. Hyper is in the middle of the screen; nothing to do for 6 minutes." >&2
  [ -n "$watch" ] && echo "hyper: from about 4 min 20 s Hyper dictates with bars for 1 min 40 s; then the copy stops." >&2
  sleep 5
  kill -0 "$app_pid" 2>/dev/null || { echo "hyper: the copy stopped at launch." >&2; app_pid=""; exit 1; }
  : > "$work/native.idle"
  app_cpu() { ps -o time= -p "$app_pid" | to_secs; }
  printf 'still 60 160\nalive 180 260\nlistening 280 360\n' > "$work/windows"
  while read -r mode from to; do
    until_s "$from"; c0=$(cpu); a0=$(app_cpu)
    until_s "$to"; c1=$(cpu); a1=$(app_cpu)
    secs=$((to - from))
    echo "$mode $(memory "hyper-$mode") $(echo "scale=3; ($c1 - $c0) * 100 / $secs" | bc) $(echo "scale=1; $(kib "$app_pid") / 1024" | bc) $(echo "scale=3; ($a1 - $a0) * 100 / $secs" | bc) $secs" >> "$work/native.idle"
    echo "hyper: $mode measured" >&2
  done < "$work/windows"
  if [ -z "$watch" ]; then
    echo "hyper: your turn. Follow the checklist; the copy stops by itself when every count is done." >&2
    live_count 720
  fi
  kill "$app_pid" 2>/dev/null || { echo "hyper: the copy stopped before the end." >&2; app_pid=""; exit 1; }
  wait "$app_pid" 2>/dev/null || true; app_pid=""
  echo "All done, thank you. The test copy is gone." >&2
}

# Spec 1364, slice 0: 40 taps and nothing else, about 80 s.
taps() {
  env HYPERME_NO_WALKTHROUGH=1 HYPERME_PERF_LOG="$work/native.marks" HYPERME_PERF_TAPS=40 \
    HYPERME_GATE_391="$work/native.gate" HYPERME_GATE_391_CENTRE=1 "$app" >/dev/null 2>&1 9>&- &
  app_pid=$!; echo "$app_pid" > "$work/pid"
  started=$(date +%s)
  until_s 78
  kill "$app_pid" 2>/dev/null || { echo "taps: the copy stopped before the end." >&2; app_pid=""; exit 1; }
  wait "$app_pid" 2>/dev/null || true; app_pid=""
}

# Slice 3's quick sheet, by the owner (see the header).
# The copy's memory with its helpers; n/a when no WebKit helper was found, since the copy alone is
# not the measure (spec 1049, slice 0: the first runner pass counted the copy alone, 19 MB).
sheet_memory() { if [ "$(pids | wc -l)" -gt 1 ]; then memory "$1"; else echo n/a; fi; }
# Whether the panel is open now, from the marks: its last "drawn sheet" after its last "closed …".
sheet_is_open() {
  sort -t "$(printf '\t')" -k2,2n "$work/sheet.marks" 2>/dev/null | awk -F '\t' '
    $1 == "drawn sheet" { o = 1 } $1 ~ /^closed / { o = 0 } END { exit !o }'
}
sheet() {
  webkit > "$work/before"
  env HYPERME_NO_WALKTHROUGH=1 HYPERME_PERF_LOG="$work/sheet.marks" \
    HYPERME_GATE_391="$work/native.gate" HYPERME_GATE_391_CENTRE=1 HYPERME_GATE_391_SHEET=1 \
    "$app" >/dev/null 2>&1 9>&- &
  app_pid=$!; echo "$app_pid" > "$work/pid"
  started=$(date +%s)
  sleep 5
  kill -0 "$app_pid" 2>/dev/null || { echo "sheet: the copy stopped at launch." >&2; app_pid=""; exit 1; }
  # Spec 1049, slice 0: memory and CPU with Hyper alone (30 s), with the panel open (100 s, R-21)
  # and after it closed (30 s), with the person's steps in between.
  echo "sheet: pid $app_pid. Hyper, the test bubble, is in the middle of the screen. Touch nothing for 55 s." >&2
  sleep 25
  sheet_mem_idle=$(sheet_memory sheet-idle); c0=$(cpu); sleep 30; sheet_cpu_idle=$(echo "scale=2; ($(cpu) - $c0) * 100 / 30" | bc)
  notify "Your turn: open and close the panel"
  # A test copy holds no Esc without HYPERME_DEV_KEYS (#845): a click outside closes the panel.
  # The terminal is clicked before the 21st open: a click in another app closes the panel.
  echo "sheet: now click Hyper 20 times, closing the panel each time with a click on an empty part of the desktop. Then click this terminal window, click Hyper once more, and press Return here without clicking anything else; touch nothing for 100 s." >&2
  read -r _ || true
  sleep 1
  if sheet_is_open; then
    sheet_mem_open=$(sheet_memory sheet-open); c0=$(cpu); sleep 100
    if sheet_is_open; then
      sheet_cpu_open=$(echo "scale=2; ($(cpu) - $c0) * 100 / 100" | bc)
    else
      sheet_mem_open=n/a; echo "sheet: the panel closed during the 100 s; the open row is n/a." >&2
    fi
  else
    echo "sheet: the panel was not open when Return came; the open row is n/a." >&2
  fi
  notify "Close the panel"
  echo "sheet: close the panel with a click on an empty part of the desktop, then press Return here and touch nothing for 60 s." >&2
  read -r _ || true
  sleep 30
  if sheet_is_open; then
    echo "sheet: the panel is still open; the after row is n/a." >&2
  else
    sheet_mem_after=$(sheet_memory sheet-after); c0=$(cpu); sleep 30; sheet_cpu_after=$(echo "scale=2; ($(cpu) - $c0) * 100 / 30" | bc)
  fi
  kill "$app_pid" 2>/dev/null || { echo "sheet: the copy stopped before the end." >&2; app_pid=""; exit 1; }
  wait "$app_pid" 2>/dev/null || true; app_pid=""
  echo "All done, thank you. The test copy is gone." >&2
}

# Press to "recording" and to "drawn recording", in ms, per run: median, 90th, slowest, timed.
presses() {
  [ -f "$work/$1.marks" ] || { echo "- | - | - | 0"; return; }
  sort -t "$(printf '\t')" -k2,2n "$work/$1.marks" | awk -F '\t' -v want="$2" '
    $1=="press" { press=$2; open=1; next }
    $1==want && open { printf "%.1f\n", ($2-press)/1e6; open=0 }' | sort -n | awk '
    { a[NR]=$1 } END { if (NR==0) { print "- | - | - | 0"; exit }
      printf "%s | %s | %s | %d\n", a[int((NR-1)*0.5+0.5)+1], a[int((NR-1)*0.9+0.5)+1], a[NR], NR }'
}
idle_row() { awk -v w="$2" '$1==w { printf "%s MB | %.2f s (%.3f%%)", $2, $3, $3 }' "$work/$1.idle" 2>/dev/null; }

# Prints the report, and writes it to --out; a stopped run's report says so at the top.
emit() {
  if [ -n "$stopped" ]; then
    report="$(printf '%s\n' "$report" | awk 'NR == 1 { print $0 " (stopped before the end)"
      print ""; print "> Stopped before the end: the numbers measured so far; windows not reached are empty."
      next } { print }')
"
  fi
  printf '%s' "$report"
  if [ -n "$out" ]; then printf '%s' "$report" > "$out"; fi
  reported=1
}

# The report from the files in $work, whatever was reached: defined before the run starts, so a
# stopped run can report part of it. (The body is not indented: it holds a here-document.)
report_all() {
# Footprint per process at the end of each window: the copy's, then other apps' new WebKit ones.
procs_table=$( [ -f "$work/procs" ] && awk '
  BEGIN { print "| Window | Whose | Process (pid) | Footprint |"; print "| --- | --- | --- | --- |" }
  { printf "| %s | %s | %s (%s) | %.1f MB |\n", $1, ($2 == "copy" ? "the copy" : "another app"), $4, $3, $5 / 1024 }' "$work/procs" || echo "No per-process footprints.")

gate="$work/native.gate"
analysis=$( [ -f "$gate" ] && /usr/bin/python3 -I - "$gate" <<'PY' || echo "No gate log."
import json, statistics, sys
events, drags = [], []
for line in open(sys.argv[1]):
    o = json.loads(line)
    if "event" in o: events.append(o)
    elif "drag" in o: drags.append(o["drag"])
checks = len(events)
bad = [e for e in events if e["app_active"] or e["bubble_key"] or e["any_key"]]
names = {}
for e in events:
    if e["after_ms"] == 0: names[e["event"]] = names.get(e["event"], 0) + 1
lat = sorted((m - ev) * 1000 for *_, ev, m in drags if m > ev)
gaps, runs, start, prev = [], [], None, None
for *_, ev, m in drags:
    if prev is None or m - prev > 0.1:
        if start is not None: runs.append(prev - start)
        start = m
    else:
        gaps.append((m - prev) * 1000)
    prev = m
if start is not None: runs.append(prev - start)
q = lambda xs, p: sorted(xs)[min(len(xs) - 1, int((len(xs) - 1) * p + 0.5))] if xs else float("nan")
print("| Focus | |\n| --- | --- |")
print(f"| Gestures | {', '.join(f'{k} {v}' for k, v in sorted(names.items()))} |")
print(f"| Focus checks (at once and 300 ms later) | {checks} |")
print(f"| HyperMe active, bubble key or any HyperMe window key | {len(bad)} |")
print(f"| Drags started / ended | {names.get('drag_started', 0)} / {names.get('drag_ended', 0)} |")
print()
print("| Drag | ms |\n| --- | --- |")
print(f"| Pointer event to bubble moved, median / 95th / slowest | {q(lat, .5):.2f} / {q(lat, .95):.2f} / {q(lat, 1):.2f} |")
print(f"| Between moves, median / 95th | {q(gaps, .5):.2f} / {q(gaps, .95):.2f} |")
print(f"| Steps / drags / longest drag | {len(drags)} / {len(runs)} / {max(runs, default=0):.1f} s |")
PY
)

# Hyper's side in the native copy, in points. The hyper run reads it from the first line of the
# spike's log ("size-<points> <time>", written by Hyper.swift's HyperSpike); the other runs have no
# such log and follow HyperSpike.size: HYPERME_HYPER_SIZE when it is whole points from 40 to 240,
# else the 96 pt cell (60 pt before D-15). Since 4 December 2026 the native bubble draws Hyper,
# not the dot, so its rows are labelled with Hyper and its size and are not compared with the
# dot's rows of 3 December.
native_size() {
  case "${HYPERME_HYPER_SIZE-}" in
    '' | *[!0-9]*) echo 96 ;;
    *) if [ "$HYPERME_HYPER_SIZE" -ge 40 ] && [ "$HYPERME_HYPER_SIZE" -le 240 ]; then echo "$HYPERME_HYPER_SIZE"; else echo 96; fi ;;
  esac
}
native_label="native bubble with Hyper (size $(native_size))"

if [ "$only" = hyper ]; then
  hyper_size=$(awk 'NR==1 && /^size-/ { sub(/^size-/, "", $1); print $1 }' "$work/hyper.phases" 2>/dev/null || true)
  hyper_size=${hyper_size:-unknown}
  hyper_rows=$(awk -v size="$hyper_size" '{ printf "| Hyper %s (size %s) | %s MB | %s MB | %s%% | %s%% | %s s |\n", $1, size, $2, $4, $3, $5, $6 }' "$work/native.idle" 2>/dev/null || true)
  report="# Hyper in the native bubble: the owner's gate (spec 391), $(date +%Y-%m-%d)

- Machine: $(sysctl -n hw.model), $(sysctl -n machdep.cpu.brand_string), macOS $(sw_vers -productVersion)
- Build: $(git rev-parse --short HEAD 2>/dev/null || echo unknown), release with \`gate391\`
- Tool: \`scripts/gate-391.sh --only hyper\`
- Hyper's size: $hyper_size pt (from the spike's log; the bubble that ships is 96 pt)
- Phases logged: $(grep -v '^gesture' "$work/hyper.phases" 2>/dev/null | tr '\n' ' ')
- Small movements in each window (one every 20 to 60 s while waiting, none while listening): $(awk '
    NR==1 { t0=$2 } /^gesture/ { r=$2-t0; if (r>=60&&r<160) s++; else if (r>=180&&r<260) a++; else if (r>=280&&r<360) l++ }
    END { printf "still %d, alive %d, listening %d", s, a, l }' "$work/hyper.phases" 2>/dev/null)

| Idle (app and its new WebKit helpers) | Footprint | Footprint, app | CPU (share of one core) | CPU, app | Window |
| --- | --- | --- | --- | --- | --- |
$hyper_rows

| Hotkey tap to | Median | 90th | Slowest | Timed |
| --- | --- | --- | --- | --- |
| Recording | $(presses native recording) |
| Hyper's first listening frame | $(presses native 'hyper listening') |
| Pill's first frame | $(presses native 'drawn recording') |

$analysis

Footprint per process (the totals above count only the copy's; WebKit processes of other apps
that started during the run are listed but left out):

$procs_table

Budgets: idle within 2 MB of the 0.1 bead (the copy 26.0 MB, with its new WebKit helpers
66.4 MB, per process, docs/results/2026-12-04-hyper-gate-3.md) and 0.0% CPU (R-34, R-35); key-down to recording
under 50 ms and the first listening frame no slower than 0.1's pill (87.0 ms median, same file)
(R-50, R-52); never active or key (R-2).
"
  emit
  return 0
fi

if [ "$only" = sheet ]; then
  clicks=$( [ -f "$work/sheet.marks" ] && sort -t "$(printf '\t')" -k2,2n "$work/sheet.marks" | awk -F '\t' '
    $1=="click" { click=$2; open=1; next }
    $1=="drawn sheet" && open { printf "%.1f\n", ($2-click)/1e6; open=0 }' | sort -n | awk '
    { a[NR]=$1 } END { if (NR==0) { print "- | - | - | 0"; exit }
      printf "%s | %s | %s | %d\n", a[int((NR-1)*0.5+0.5)+1], a[int((NR-1)*0.9+0.5)+1], a[NR], NR }' || true)
  closes=$( [ -f "$work/sheet.marks" ] && awk -F '\t' '$1 ~ /^closed / { sub(/^closed /, "", $1); n[$1]++ }
    END { for (c in n) printf "| %s | %d |\n", c, n[c] }' "$work/sheet.marks" | sort || true)
  report="# Quick sheet live check (spec 391, slice 3), $(date +%Y-%m-%d)

- Machine: $(sysctl -n hw.model), macOS $(sw_vers -productVersion)
- Build: $(git rev-parse --short HEAD 2>/dev/null || echo unknown), release with \`gate391\`
- Tool: \`scripts/gate-391.sh --only sheet\`

| Click on the bubble to the sheet's first frame | Median | 90th | Slowest | Timed |
| --- | --- | --- | --- | --- |
| Opened | $clicks |

| Copy and its WebKit helpers (spec 1049, slice 0) | Memory (MB) | CPU over 30 s (% of one core) |
| --- | --- | --- |
| Hyper alone, settled | ${sheet_mem_idle:-n/a} | ${sheet_cpu_idle:-n/a} |
| Panel open (over 100 s) | ${sheet_mem_open:-n/a} | ${sheet_cpu_open:-n/a} |
| 30 s after it closed | ${sheet_mem_after:-n/a} | ${sheet_cpu_after:-n/a} |

| Closed by | Times |
| --- | --- |
${closes:-| none | 0 |}

$analysis

Budget: click to first frame with content under 100 ms at the median (R-32); never active or key
(R-2).
"
  emit
  return 0
fi

if [ "$only" = gestures ]; then
  report="$analysis
"
  emit
  return 0
fi

report="# Native bubble gate (spec 391, slice 1a), $(date +%Y-%m-%d)

- Machine: $(sysctl -n hw.model), $(sysctl -n machdep.cpu.brand_string), macOS $(sw_vers -productVersion)
- Build: $(git rev-parse --short HEAD 2>/dev/null || echo unknown), release with \`gate391\`
- Tool: \`scripts/gate-391.sh\` (\`footprint\`, \`ps\`, perf marks, the gate's log)

| Idle, 100 s (app and its new WebKit helpers) | Footprint | CPU time (share) |
| --- | --- | --- |
| 0.1 bead, recorded (docs/results/2026-12-04-hyper-gate-3.md) | 66.4 MB (the copy 26.0 MB) | 2.020% |
| Native bubble with Hyper (size $(native_size)) | $(idle_row native idle) |
| Native bubble with Hyper (size $(native_size)), ringed | $(idle_row native ringed) |

| Hotkey tap to | Median | 90th | Slowest | Timed |
| --- | --- | --- | --- | --- |
| Recording, 0.1 bead (recorded) | 60.3 | - | - | - |
| Recording, $native_label | $(presses native recording) |
| Pill's first frame, 0.1 bead (recorded) | 87.0 | - | - | - |
| Pill's first frame, $native_label | $(presses native 'drawn recording') |

$analysis

Footprint per process (the totals above count only each copy's; WebKit processes of other apps
that started during the run are listed but left out):

$procs_table

Budgets: idle within 2 MB of the recorded 0.1 bead (per process, docs/results/2026-12-04-hyper-gate-3.md) and 0.0%
CPU (R-34, R-35); key-down to recording under
50 ms and the pill's first frame no slower than 0.1 (R-50, R-52); the bubble under the pointer at
the display's rate (R-33); never active or key (R-2).
"
emit
}

case "$only" in
  sheet) sheet ;;
  gestures) gestures ;;
  hyper) hyper ;;
  taps) taps; exit 0 ;;
  bead) echo "The bead run is gone with the 0.2 preview switch (#497): compare against docs/results/2026-12-04-hyper-gate-3.md." >&2; exit 1 ;;
  *) run native ;;
esac

report_all
exit 0
