#!/bin/sh
# Spec 1049 AC-14, its half on a hosted Mac (#1458; R-20, R-21): the memory and processor time of
# the app with the quick panel open and after it closes, the web panel (HYPERME_NATIVE_PANEL=0)
# and the native one in turns, in one sitting on one machine.
#
#   scripts/panel-idle.sh [--rounds N] [--seconds N] [--settle N] [--out FILE] RIG_BINARY WORK_DIR
#   scripts/panel-idle.sh --reopen [--settle N] [--out FILE] RIG_BINARY WORK_DIR
#
# It is a rig build of the commit, not the released app, so Hyper alone, the web panel and the native
# panel are all read from that one build and compared with each other only.
#
# Each round has its own data folder and starts the app twice in it. The first start only writes the
# config; then the morning card is moved to a weekday two days off, because on a workday from 06:00 it
# rises by itself in a fresh folder, stays through "alone" and goes at the first click: the panel
# would look cheaper by the card's cost (review of 25 December 2026). The second start is measured, and
# the panel's first opening is in it.
#
# Each round measures one rig build (`--features rig`), with one task and no pointer or key event
# posted: the panel is opened and closed by the rig's click on Hyper (POST /rig/bubble-click, rig.rs).
#   1. alone: --settle seconds (30), then the processor time over --seconds (100) and the footprint;
#   2. open: the click, 10 s for the motion, then the same over --seconds;
#   3. after: the click again, 30 s, then the footprint.
# The footprint is the app's and its WebKit helpers' together (scripts/sample-lib.sh): the web
# panel lives in a helper. The perf marks (HYPERME_PERF_LOG) say whether the panel is open, before and
# after each reading; a reading in another state than the one it names is not measured, never 0.
#
# Verdict, on each side's median round. Red (exit 1) when the native panel, open, grows the app by
# more than the web panel does or by more than 12 MB; when it leaves more than 2 MB behind 30 s after
# it closes (R-20); or when the processor time with it open is over 0.02 points above Hyper alone's
# (R-21). Exit 2 is a refusal or a round not measured, never green.
#
# Not here: "never opened, within 1 MB of today's" (idle-check.yml compares two builds for that), and
# the owner's display, whose pixels are twice as dense each way. A rig build runs only on a
# GitHub-hosted Mac, and so does this script.
#
# --reopen asks another question: does what the native panel leaves grow with each opening? One start,
# made as above: the footprint of Hyper alone, then the panel opened and closed 100 times by the same
# click, a second open and a second closed each time, and the footprint 30 s after closes 1, 10, 50 and
# 100. The rule, written before the first run (the coordinator, 25 December 2026): a leak (exit 1) is
# over 1 MB of growth from close 10 to close 100, or a rise at every reading. Exit 2, not measured,
# when a reading is missing, was not of the same processes, or the app's own marks do not count as many
# openings and closes. It says nothing of R-20's 2 MB. The rig itself keeps about five notes an opening
# (`PANEL_NOTES`, rig.rs), which the released app does not: by reading the code, some 0.3 to 0.4 MB from
# close 10 to close 100. It is said in the report, never taken off a number.
#
# HM_PANEL_SAMPLER (scripts/test-panel-idle.sh) stands in for a round: called with SIDE and N, it
# prints what one round prints: "alone_kib open_kib after_kib alone_cpu_pct open_cpu_pct". With --reopen
# it is called with "reopen 1" and prints "alone_kib close1_kib close10_kib close50_kib close100_kib".
set -eu
export LC_ALL=C
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=scripts/sample-lib.sh
. "$here/sample-lib.sh"
# shellcheck source=rig/probe/guard.sh
. "$here/../rig/probe/guard.sh"

export HYPERME_REQUIRE_TEST_COPY=1

rounds=3
seconds=100
settle=30
out=""
reopen=0
while [ $# -gt 0 ]; do
  case "$1" in
    --rounds) rounds="$2"; shift 2 ;;
    --seconds) seconds="$2"; shift 2 ;;
    --settle) settle="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    --reopen) reopen=1; shift ;;
    -*) echo "unknown option: $1" >&2; exit 2 ;;
    *) break ;;
  esac
done
[ $# -eq 2 ] || { echo "usage: panel-idle.sh [options] RIG_BINARY WORK_DIR" >&2; exit 2; }
binary="$1"; work="$2"
for v in "$rounds" "$seconds" "$settle"; do
  case "$v" in "" | *[!0-9]* | 0) echo "REFUSED: '$v' is not a whole number of at least 1" >&2; exit 2 ;; esac
done
if [ -z "${HM_PANEL_SAMPLER:-}" ]; then
  rig_hosted_guard "scripts/panel-idle.sh"
  [ -x "$binary" ] || { echo "REFUSED: no rig build at $binary" >&2; exit 2; }
fi
mkdir -p "$work"
pid=""

# Stops the process this script started, by its pid.
stop() {
  [ -n "$pid" ] || return 0
  kill "$pid" 2> /dev/null || true
  n=0
  while kill -0 "$pid" 2> /dev/null && [ $n -lt 20 ]; do sleep 0.5; n=$((n + 1)); done
  kill -9 "$pid" 2> /dev/null || true
  wait "$pid" 2> /dev/null || true
  pid=""
}
trap stop EXIT

# is_open MARKS SIDE: the side's panel is open: its last "drawn" mark came after the last "closed".
is_open() {
  name="drawn panel"; [ "$2" = native ] || name="drawn sheet"
  awk -F'\t' -v name="$name" '$1 == name { o = 1 } $1 ~ /^closed / { o = 0 } END { exit !o }' "$1" 2> /dev/null
}
# wait_until open|shut MARKS SIDE: up to 10 s.
wait_until() {
  n=0
  while [ $n -lt 20 ]; do
    if is_open "$2" "$3"; then now=open; else now=shut; fi
    [ "$now" != "$1" ] || return 0
    sleep 0.5; n=$((n + 1))
  done
  return 1
}
click() { curl -s -o /dev/null -w '%{http_code}' --max-time 5 -X POST "$1/rig/bubble-click" 2> /dev/null; }
# The app and the helpers macOS holds it responsible for, on one line; nothing without a helper.
processes() {
  helpers=$(hm_responsible_pids "$pid" | tr '\n' ' ')
  [ -z "${helpers# }" ] || echo "$pid $helpers"
}
footprint_now() {
  total=0
  for p in $1; do
    k=$(hm_footprint_exact_kib "$p")
    case "$k" in "" | *[!0-9]*) return 0 ;; esac
    total=$((total + k))
  done
  [ "$total" = 0 ] || echo "$total"
}
# reading: "cpu_pct kib" over --seconds; nothing when a process came, went or could not be read.
reading() {
  before=$(processes)
  [ -n "$before" ] || return 0
  # shellcheck disable=SC2086 # one argument per pid
  c0=$(hm_cpu_seconds $before)
  sleep "$seconds"
  # shellcheck disable=SC2086
  c1=$(hm_cpu_seconds $before)
  [ "$(processes)" = "$before" ] || return 0
  k=$(footprint_now "$before")
  [ -n "$c0" ] && [ -n "$c1" ] && [ -n "$k" ] || return 0
  awk -v a="$c0" -v b="$c1" -v s="$seconds" -v k="$k" 'BEGIN { if (b >= a) printf "%.3f %d\n", (b - a) * 100 / s, k }'
}

# no_card CONFIG: the only workday is two days from now, whatever day the run ends on.
no_card() {
  day=$(date -v+2d +%a | tr '[:upper:]' '[:lower:]')
  sed "s/^workdays = .*/workdays = [\"$day\"]/" "$1" > "$1.new" 2> /dev/null || return 1
  mv "$1.new" "$1"
  [ "$(grep -c '^workdays = ' "$1")" = 1 ] && grep -qxF "workdays = [\"$day\"]" "$1"
}

# start_measured SIDE NAME: the measured start of the app, in WORK_DIR/NAME, settled; sets `pid`, `marks`
# and `url`. Fails with the reason printed.
start_measured() {
  side=$1
  d="$work/$2"
  mkdir -p "$d"
  d=$(cd "$d" && pwd)
  marks="$d/marks.tsv"
  : > "$marks"
  cat > "$d/scenario.toml" <<TOML
data_dir = "$d/data"
logs_dir = "$d/logs"
[speech]
transcript = "unused"
[cleanup]
text = "Unused."
[[tasks]]
title = "Water the plants"
TOML
  native=1; [ "$side" = native ] || native=0
  # Twice: the config, then the reading, with no morning card (see the header).
  HYPERME_NATIVE_PANEL=$native HYPERME_NO_WALKTHROUGH=1 HYPERME_RIG="$d/scenario.toml" \
    "$binary" > "$d/first.out" 2>&1 &
  pid=$!
  n=0
  while [ ! -s "$d/data/config.toml" ] && [ $n -lt 40 ]; do sleep 0.5; n=$((n + 1)); done
  sleep 5
  stop
  no_card "$d/data/config.toml" || { echo "the morning card could not be moved off today"; return 1; }
  # The panel's two quiet minutes (R-8) would end inside the reading: ten here.
  HYPERME_NATIVE_PANEL=$native HYPERME_RIG_SHEET_IDLE_MS=600000 HYPERME_NO_WALKTHROUGH=1 \
    HYPERME_PERF_LOG="$marks" HYPERME_RIG="$d/scenario.toml" "$binary" > "$d/app.out" 2>&1 &
  pid=$!
  sleep "$settle"
  port=$(sed -n 's|^endpoint = "http://127.0.0.1:\([0-9]*\)/v1"$|\1|p' "$d/data/config.toml" 2> /dev/null | head -1)
  [ -n "$port" ] || { stop; echo "the rig did not answer"; return 1; }
  url="http://127.0.0.1:$port"
}

# real_round SIDE N: one measured start, in WORK_DIR/SIDE-N. Prints the five numbers, or the reason it
# was not measured.
real_round() {
  start_measured "$1" "$1-$2" || return 0
  alone=$(reading)
  if is_open "$marks" "$side"; then alone=""; fi
  [ -n "$alone" ] || { stop; echo "no reading of Hyper alone"; return 0; }
  code=$(click "$url") || true
  wait_until open "$marks" "$side" || { stop; echo "the panel did not open (the click answered ${code:-nothing})"; return 0; }
  sleep 10
  open=$(reading)
  is_open "$marks" "$side" || { stop; echo "the panel closed during its reading"; return 0; }
  [ -n "$open" ] || { stop; echo "no reading with the panel open"; return 0; }
  code=$(click "$url") || true
  wait_until shut "$marks" "$side" || { stop; echo "the panel did not close (the click answered ${code:-nothing})"; return 0; }
  sleep 30
  after=$(footprint_now "$(processes)")
  if is_open "$marks" "$side"; then after=""; fi
  stop
  [ -n "$after" ] || { echo "no reading after the close"; return 0; }
  echo "${alone#* } ${open#* } $after ${alone% *} ${open% *}"
}

# reopen_reading CLOSES: adds the footprint now to `line`, and a row to readings.tsv and to stderr: the
# closes the app itself marked, then the app's KiB, its helpers' and both. Fails when the app did not
# open and close the panel exactly CLOSES times, with no reading, or with other processes than the first.
reopen_reading() {
  opened=$(grep -c '^drawn panel' "$marks") || true
  closed=$(grep -c '^closed ' "$marks") || true
  [ "$opened" = "$1" ] && [ "$closed" = "$1" ] || { echo "the app marked $opened openings and $closed closes, not $1"; return 1; }
  now_pids=$(processes)
  [ -n "$now_pids" ] || { echo "no reading after $1 closes"; return 1; }
  [ "${first_pids:=$now_pids}" = "$now_pids" ] || { echo "other processes after $1 closes: '$now_pids', not '$first_pids'"; return 1; }
  app_k=$(footprint_now "$pid")
  helpers_k=$(footprint_now "${now_pids#"$pid" }")
  [ -n "$app_k" ] && [ -n "$helpers_k" ] || { echo "no reading after $1 closes"; return 1; }
  k=$((app_k + helpers_k))
  printf '%s\t%s\t%s\t%s\n' "$closed" "$app_k" "$helpers_k" "$k" >> "$d/readings.tsv"
  echo "After $closed closes, KiB: app $app_k, its WebKit helpers $helpers_k, together $k" >&2
  line="$line $k"
}

# reopen_round: one start, 100 openings. Prints the five footprints, or the reason it was not measured.
reopen_round() {
  start_measured native reopen || return 0
  line=""
  first_pids=""
  printf 'closes\tapp_kib\thelpers_kib\ttogether_kib\n' > "$d/readings.tsv"
  reopen_reading 0 || { stop; return 0; }
  closes=0
  while [ $closes -lt 100 ]; do
    code=$(click "$url") || true
    wait_until open "$marks" native || { stop; echo "opening $((closes + 1)): the panel did not open (the click answered ${code:-nothing})"; return 0; }
    sleep 1
    code=$(click "$url") || true
    wait_until shut "$marks" native || { stop; echo "opening $((closes + 1)): the panel did not close (the click answered ${code:-nothing})"; return 0; }
    closes=$((closes + 1))
    case $closes in
      1 | 10 | 50 | 100)
        sleep 30
        reopen_reading "$closes" || { stop; return 0; }
        if is_open "$marks" native; then stop; echo "the panel opened during the reading of close $closes"; return 0; fi ;;
      *) sleep 1 ;;
    esac
  done
  stop
  echo "${line# }"
}

if [ "$reopen" = 1 ]; then
  if [ -n "${HM_PANEL_SAMPLER:-}" ]; then
    line=$("$HM_PANEL_SAMPLER" reopen 1)
  else
    # Not in a subshell: `pid` must reach the trap.
    reopen_round > "$work/round.txt"
    line=$(cat "$work/round.txt")
  fi
  if ! echo "$line" | awk 'NF != 5 { exit 1 } { for (i = 1; i <= 5; i++) if ($i !~ /^[0-9]+$/) exit 1 }'; then
    echo "NOT MEASURED: ${line:-no reading}" >&2
    exit 2
  fi
  report=$(echo "$line" | awk '
    function mb(k) { return sprintf("%.2f MB", k / 1024) }
    {
      split("- 1 10 50 100", at, " ")
      print "| Closes | Memory | Over Hyper alone | Since the reading before |"
      print "| --- | --- | --- | --- |"
      printf "| none yet (Hyper alone) | %s | | |\n", mb($1)
      rises = 1
      for (i = 2; i <= 5; i++) {
        printf "| %s | %s | %+.2f MB | %+d KiB |\n", at[i], mb($i), ($i - $1) / 1024, $i - $(i - 1)
        if (i > 2 && $i <= $(i - 1)) rises = 0
      }
      grew = $5 - $3
      printf "\nFrom close 1 to close 100: %+.2f MB. From close 10 to close 100: %+.2f MB (%+d KiB)\n\n", ($5 - $2) / 1024, grew / 1024, grew
      if (grew > 1024) why = "; over 1 MB from close 10 to close 100"
      if (rises) why = why "; a rise at every reading"
      print (why == "" ? "verdict: FLAT" : "verdict: RISING (" substr(why, 3) ")")
    }')
  full="# The quick panel opened 100 times: does its memory grow? (#1458), $(date +%Y-%m-%d)

- Machine: $(sysctl -n hw.model 2> /dev/null || uname -m), macOS $(sw_vers -productVersion 2> /dev/null || uname -r), GitHub-hosted
- Build: one rig build of commit ${GITHUB_SHA:-unknown}, not the released app
- One start, the native panel; $settle s to settle, 30 s before each reading; no pointer or key event posted; the morning card moved to another day
- Memory: the footprint of the app and its WebKit helpers together
- A leak, by the rule written before the run: over 1 MB from close 10 to close 100, or a rise at every reading
- The rig build's own notes grow with each opening, which the released app's do not: an estimated 0.3 to 0.4 MB from close 10 to close 100, not taken off below

$report"
  if [ -s "$work/reopen/readings.tsv" ]; then
    full="$full

Each reading, with the closes the app itself marked (KiB):

$(cat "$work/reopen/readings.tsv")"
  fi
  printf '%s\n' "$full"
  if [ -n "$out" ]; then mkdir -p "$(dirname "$out")"; printf '%s\n' "$full" > "$out"; fi
  case "$report" in *"verdict: FLAT"*) exit 0 ;; esac
  exit 1
fi

results="$work/rounds.tsv"
: > "$results"
i=1
while [ "$i" -le "$rounds" ]; do
  # In turns, so a drift of the machine falls on both sides.
  if [ $((i % 2)) = 1 ]; then order="web native"; else order="native web"; fi
  for side in $order; do
    echo "Round $i, $side" >&2
    if [ -n "${HM_PANEL_SAMPLER:-}" ]; then
      line=$("$HM_PANEL_SAMPLER" "$side" "$i")
    else
      # Not in a subshell: `pid` must reach the trap.
      real_round "$side" "$i" > "$work/round.txt"
      line=$(cat "$work/round.txt")
    fi
    if ! echo "$line" | awk 'NF != 5 { exit 1 } { for (i = 1; i <= 5; i++) if ($i !~ /^[0-9]+(\.[0-9]+)?$/) exit 1 }'; then
      echo "NOT MEASURED: round $i, $side: ${line:-no reading}" >&2
      exit 2
    fi
    echo "$side $i $line" >> "$results"
  done
  i=$((i + 1))
done

report=$(awk '
  function mid(side, what,   n, i, j, t, a) {
    n = count[side]
    for (i = 1; i <= n; i++) a[i] = value[side, what, i]
    for (i = 2; i <= n; i++) { t = a[i]; for (j = i - 1; j > 0 && a[j] > t; j--) a[j + 1] = a[j]; a[j + 1] = t }
    return n % 2 ? a[(n + 1) / 2] : (a[n / 2] + a[n / 2 + 1]) / 2
  }
  function mb(k) { return sprintf("%.1f MB", k / 1024) }
  {
    n = ++count[$1]
    if (NR == 1 || $6 < low) low = $6
    if (NR == 1 || $6 > high) high = $6
    value[$1, "grew", n] = $4 - $3; value[$1, "left", n] = $5 - $3; value[$1, "cpu", n] = $7 - $6
    rows = rows sprintf("| %s | %d | %s | %s | %s | %.3f%% | %.3f%% |\n", $1, $2, mb($3), mb($4), mb($5), $6, $7)
  }
  END {
    print "| Panel | Round | Hyper alone | Open | 30 s after it closed | CPU alone | CPU open |"
    print "| --- | --- | --- | --- | --- | --- | --- |"
    print rows
    split("web native", side, " ")
    for (i = 1; i <= 2; i++) {
      s = side[i]
      printf "%s, median: open grows the app by %s, %s left 30 s after it closes, CPU %+.3f points\n", s, mb(mid(s, "grew")), mb(mid(s, "left")), mid(s, "cpu")
    }
    printf "CPU alone read from %.3f%% to %.3f%% over the rounds: a CPU verdict within that spread may be chance\n", low, high
    print ""
    grew = mid("native", "grew"); web = mid("web", "grew"); left = mid("native", "left"); cpu = mid("native", "cpu")
    if (grew > web) why = why "; open, it grows the app by more than the web panel"
    if (grew > 12288) why = why "; open, it grows the app by over 12 MB"
    if (left > 2048) why = why "; over 2 MB left 30 s after it closes"
    if (cpu > 0.02 + 1e-9) why = why "; CPU with it open over 0.02 points above Hyper alone"
    print (why == "" ? "verdict: GREEN" : "verdict: RED (" substr(why, 3) ")")
  }' "$results")
full="# The quick panel's memory and CPU (spec 1049 AC-14, #1458), $(date +%Y-%m-%d)

- Machine: $(sysctl -n hw.model 2> /dev/null || uname -m), macOS $(sw_vers -productVersion 2> /dev/null || uname -r), GitHub-hosted
- Build: one rig build of commit ${GITHUB_SHA:-unknown}, not the released app; every column is from it
- Rounds: $rounds a side, $seconds s a reading, $settle s to settle; no pointer or key event posted; the morning card moved to another day
- Not here: never opened, against the previous release (idle-check.yml, on normal builds)
- Memory: the footprint of the app and its WebKit helpers together

$report"
printf '%s\n' "$full"
if [ -n "$out" ]; then mkdir -p "$(dirname "$out")"; printf '%s\n' "$full" > "$out"; fi
case "$report" in *"verdict: GREEN"*) exit 0 ;; esac
exit 1
