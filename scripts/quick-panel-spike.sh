#!/bin/bash
# Spec 1049, slice 0: measure today's web quick panel and run the native child-window spike, on a
# GitHub-hosted macOS runner (.github/workflows/quick-panel-spike.yml). No product code; numbers
# only, written to <work>/report.md for docs/results/.
#
#   bash scripts/quick-panel-spike.sh <rig build> <gesture helper> <spike> <idle-appkit> <idle-swiftui> <gate391 build> <work folder>
#
# 1. The web panel (AC-13's and AC-14's baseline): the rig build started with no scenario presses,
#    Hyper found on screen, then 20 real clicks on Hyper (the gesture helper), each followed by
#    Escape. Click to the panel's first frame with content from the perf marks (`click`, then
#    `drawn sheet`, as scripts/gate-391.sh reads them), the first open apart. Memory (the app and
#    the WebKit helpers it is responsible for) with Hyper alone, with the panel open, and 30 s after
#    it closed; processor time over 30 s alone and after, over 100 s open (spec 1049 R-21).
# 2. The spike (spikes/quickpanel-child/Spike.swift): 7.4 risk 1's three questions and risk 2's
#    text field; its summary is copied into the report.
# 3. SwiftUI linked and never opened (7.3, risk 4): the idle program built with and without
#    SwiftUI, each one's footprint after 20 s.
# 4. The owner's by-hand run, first by a machine (CLAUDE.md, "what reaches the owner is already
#    tested"): scripts/gate-391.sh --only sheet on a release build with `gate391`, its steps played
#    by the gesture helper exactly as the terminal prints them for a person (clicks on Hyper, a
#    click on the empty desktop to close, Return), its report kept as gate-sheet.md.
#
# Refuses to run anywhere but a GitHub-hosted macOS runner (rig/probe/guard.sh); so do the rig
# build, the gesture helper, the spike and the idle programs, each on its own.
set -uo pipefail

root=$(cd "$(dirname "$0")/.." && pwd -P)
# shellcheck source=rig/probe/guard.sh
. "$root/rig/probe/guard.sh"
rig_hosted_guard scripts/quick-panel-spike.sh

if [ $# -ne 7 ]; then
  echo "usage: bash scripts/quick-panel-spike.sh <rig build> <gesture helper> <spike> <idle-appkit> <idle-swiftui> <gate391 build> <work folder>" >&2
  exit 2
fi
binary="$(cd "$(dirname "$1")" && pwd -P)/$(basename "$1")"
gesture=$2
spike=$3
idle_appkit=$4
idle_swiftui=$5
gate_bin="$(cd "$(dirname "$6")" && pwd -P)/$(basename "$6")"
mkdir -p "$7"
work=$(cd "$7" && pwd -P)
export HYPERME_REQUIRE_TEST_COPY=1

port=$((20000 + RANDOM % 20000))
base="http://127.0.0.1:$port" # read by rig-e2e-lib.sh's wd
export base
tap="$work/spike.tap"
pid=""
session=""
export session
# shellcheck source=scripts/rig-e2e-lib.sh
. "$root/scripts/rig-e2e-lib.sh"
# shellcheck source=scripts/rig-live-lib.sh
. "$root/scripts/rig-live-lib.sh"
# shellcheck source=scripts/sample-lib.sh
. "$root/scripts/sample-lib.sh"
: > "$tap"
trap 'stop' EXIT

swiftc -O "$root/scripts/rig-windows.swift" -o "$work/rig-windows" 2> "$work/rig-windows-build.txt"
swiftc -O "$root/scripts/responsible-pid.swift" -o "$work/responsible-pid" 2> "$work/responsible-pid-build.txt"
export HM_RESPONSIBLE_PID="$work/responsible-pid"

marks="$work/marks.tsv"
report="$work/report.md"
mem="$work/memory.txt"
: > "$mem"

# The app and its helpers, footprint in MB (one decimal), each reading kept in memory.txt.
app_mb() {
  local p readings="" total
  for p in $pid $(hm_responsible_pids "$pid" || true); do
    readings="$readings$p $(hm_footprint_exact_kib "$p")
"
  done
  printf '# %s\n%s' "$1" "$readings" >> "$mem"
  local own total
  total=$(printf '%s' "$readings" | memory_total "$pid")
  own=$(printf '%s' "$readings" | awk -v app="$pid" '$1 == app && $2 ~ /^[0-9]+$/ { print $2 }')
  # A reading that failed is n/a, never 0; the run fails on it.
  printf '%s %s' "$(mb "$own")" "$(mb "$total")"
}
mb() { if [ -n "$1" ]; then echo "scale=1; $1 / 1024" | bc; else echo n/a; fi; }
# Processor time of the app and its helpers over <seconds>, as a share of one core. The helpers are
# those alive at the start.
cpu_over() {
  local pids a b
  pids="$pid $(hm_responsible_pids "$pid" | tr '\n' ' ')"
  # shellcheck disable=SC2086 # one argument per pid
  a=$(hm_cpu_seconds $pids)
  sleep "$1"
  # shellcheck disable=SC2086
  b=$(hm_cpu_seconds $pids)
  echo "scale=2; ($b - $a) * 100 / $1" | bc
}
# shellcheck disable=SC2329 # called through until_n
sheet_open() { [ "$(js pill "return !!document.getElementById('sheet')")" = true ]; }
# shellcheck disable=SC2329
sheet_closed() { ! sheet_open; }

# --- 1. The web panel ------------------------------------------------------------------------

# No presses: speech and cleanup are required fields, never reached.
echo "data_dir = \"$work/data\"
logs_dir = \"$work/logs\"
[speech]
transcript = \"unused\"
[cleanup]
text = \"Unused.\"" > "$work/web.toml"
# HYPERME_DEV_KEYS=1: a test copy closes the panel on Escape only with it (#845).
HYPERME_DEV_KEYS=1 HYPERME_PERF_LOG="$marks" HYPERME_RIG="$work/web.toml" TAURI_WEBDRIVER_PORT=$port "$binary" > "$work/app-web.out" 2>&1 &
pid=$!
# shellcheck disable=SC2329
ready() { wd GET /status | jq -e '.value.ready == true' > /dev/null 2>&1; }
web_ok=1
if until_n 60 ready; then
  session=$(wd POST /session '{"capabilities":{}}' | jq -r '.value.sessionId // empty')
else
  web_ok=0
  say "# web: the rig build's driver did not answer in 60 s"
fi
# shellcheck disable=SC2329
bubble_up() {
  "$work/rig-windows" list > "$work/windows.tsv" 2> /dev/null
  bubble_centre "$work/windows.tsv" "$pid" > /dev/null
}
bubble=""
if [ "$web_ok" = 1 ] && until_n 30 bubble_up; then
  bubble=$(bubble_centre "$work/windows.tsv" "$pid")
else
  web_ok=0
  say "# web: Hyper did not show in 30 s"
fi

opened=0
if [ "$web_ok" = 1 ]; then
  sleep 30
  read -r idle_own idle_all <<< "$(app_mb idle)"
  idle_cpu=$(cpu_over 30)
  for i in $(seq 1 20); do
    # shellcheck disable=SC2086 # two numbers
    "$gesture" click $bubble
    if until_n 10 sheet_open; then
      opened=$((opened + 1))
    else
      say "# web: open $i: no panel 10 s after the click"
    fi
    sleep 2
    if [ "$i" = 20 ]; then
      read -r open_own open_all <<< "$(app_mb open)"
      open_cpu=$(cpu_over 100)
    fi
    "$gesture" key escape hid
    until_n 10 sheet_closed || say "# web: open $i: the panel still open 10 s after Escape"
    sleep 2
  done
  sleep 28
  read -r after_own after_all <<< "$(app_mb after)"
  after_cpu=$(cpu_over 30)
fi
stop

# Click to the first frame with content, per open, in ms.
times=$( [ -f "$marks" ] && sort -t "$(printf '\t')" -k2,2n "$marks" | awk -F '\t' '
  $1 == "click" { click = $2; open = 1 }
  $1 == "drawn sheet" && open { printf "%.1f\n", ($2 - click) / 1e6; open = 0 }')
first=$(echo "$times" | sed -n 1p)
rest=$(echo "$times" | sed 1d | sort -n)
n_rest=$(echo "$rest" | grep -c . || true)
pick() { echo "$rest" | awk -v q="$1" -v n="$n_rest" 'NR == int((n - 1) * q) + 1 { print; exit }'; }

# --- 2. The spike ----------------------------------------------------------------------------

"$spike" "$work/spike" > "$work/spike.out" 2>&1
spike_exit=$?

# --- 3. SwiftUI linked, never opened ----------------------------------------------------------

idle_mb() {
  local p kib
  "$1" > /dev/null 2>&1 &
  p=$!
  sleep 20
  kib=$(hm_footprint_exact_kib "$p")
  kill "$p" 2> /dev/null
  wait "$p" 2> /dev/null
  if [ -n "$kib" ]; then echo "scale=2; $kib / 1024" | bc; else echo n/a; fi
}
appkit_mb=$(idle_mb "$idle_appkit")
swiftui_mb=$(idle_mb "$idle_swiftui")
appkit_mb2=$(idle_mb "$idle_appkit")
swiftui_mb2=$(idle_mb "$idle_swiftui")

# --- 4. The by-hand run of the owner's slot, played by the gesture helper ---------------------

gate_err="$work/gate.err"
gate_in="$work/gate.in"
gate_ok=0
# A point on the empty desktop, away from the centred Hyper and the panel beside it.
outside="120 400"
# The test copies' config must exist (gate-391.sh refuses otherwise); the runner has none yet.
mkdir -p "$HOME/Library/Application Support/HyperMe Dev"
[ -f "$HOME/Library/Application Support/HyperMe Dev/config.toml" ] ||
  : > "$HOME/Library/Application Support/HyperMe Dev/config.toml"
mkfifo "$gate_in"
# Under the owner's language (es_ES, a comma decimal mark): run A failed there at once.
LC_ALL=es_ES.UTF-8 sh "$root/scripts/gate-391.sh" --only sheet --out "$work/gate-sheet.md" "$gate_bin" < "$gate_in" > "$work/gate.out" 2> "$gate_err" &
gate_pid=$!
exec 3> "$gate_in"
# shellcheck disable=SC2329 # called through until_n
said() { grep -q "$1" "$gate_err"; }
gate_copy=""
if until_n 60 said "sheet: pid"; then
  gate_copy=$(sed -n 's/^sheet: pid \([0-9]*\).*/\1/p' "$gate_err" | head -1)
fi
# shellcheck disable=SC2329
gate_bubble_up() {
  "$work/rig-windows" list > "$work/gate-windows.tsv" 2> /dev/null
  bubble_centre "$work/gate-windows.tsv" "$gate_copy" > /dev/null
}
if [ -n "$gate_copy" ] && until_n 90 said "now click Hyper" && until_n 10 gate_bubble_up; then
  gate_hyper=$(bubble_centre "$work/gate-windows.tsv" "$gate_copy")
  for _ in $(seq 1 20); do
    # shellcheck disable=SC2086 # two numbers
    "$gesture" click $gate_hyper
    sleep 2
    # shellcheck disable=SC2086
    "$gesture" click $outside
    sleep 2
  done
  # The owner clicks the terminal before this open; here stdin is a pipe, so there is no window
  # to click, and gate-391.sh's own check (the panel open at Return and through the 100 s) holds.
  # shellcheck disable=SC2086
  "$gesture" click $gate_hyper
  sleep 3
  echo >&3
  if until_n 130 said "close the panel with a click"; then
    # shellcheck disable=SC2086
    "$gesture" click $outside
    sleep 1
    echo >&3
    gate_ok=1
  fi
else
  say "# gate: the by-hand run's copy or Hyper was not found (pid '${gate_copy}')"
fi
exec 3>&-
# At most 3 minutes for its last minute of readings and its report; then stopped by its pid.
for _ in $(seq 1 180); do kill -0 "$gate_pid" 2> /dev/null || break; sleep 1; done
if kill -0 "$gate_pid" 2> /dev/null; then
  kill "$gate_pid" 2> /dev/null
  gate_ok=0
  say "# gate: gate-391.sh still running after its steps; stopped"
fi
wait "$gate_pid" 2> /dev/null
gate_exit=$?
[ "$gate_exit" = 0 ] || gate_ok=0
# Its numbers must be there: 21 timed opens and the three memory readings.
grep -q '| Opened | .* | 21 |' "$work/gate-sheet.md" 2> /dev/null || gate_ok=0
grep -q '| Outside | 21 |' "$work/gate-sheet.md" 2> /dev/null || gate_ok=0
grep -q 'n/a' "$work/gate-sheet.md" 2> /dev/null && gate_ok=0
# The web panel's and the idle programs' readings: none may be n/a.
mem_ok=1
case " $idle_own $idle_all $open_own $open_all $after_own $after_all $appkit_mb $swiftui_mb $appkit_mb2 $swiftui_mb2 " in
  *" n/a "* | *"  "*) mem_ok=0; say "# a memory reading failed (n/a)" ;;
esac

# --- The report -------------------------------------------------------------------------------

{
  echo "# Quick panel, slice 0 (spec 1049): the web panel's baseline and the child-window spike"
  echo
  echo "- Machine: GitHub-hosted runner, $(sw_vers -productName) $(sw_vers -productVersion) ($(sw_vers -buildVersion)), $(sysctl -n machdep.cpu.brand_string), $(system_profiler SPDisplaysDataType 2> /dev/null | awk -F': ' '/Resolution/ { print $2; exit }')"
  echo "- Build: ${RIG_HEAD:-unknown}, the rig build in release (\`--features rig,custom-protocol\`)"
  echo "- Tool: \`scripts/quick-panel-spike.sh\` (\`.github/workflows/quick-panel-spike.yml\`)"
  echo
  echo "## The web panel today"
  echo
  echo "Opens that showed the panel: $opened of 20. Clicks are real (the gesture helper), each closed with Escape."
  echo
  echo "| Click on Hyper to the panel's first frame with content | First open | Median | 90th | Slowest | Timed (after the first) |"
  echo "| --- | --- | --- | --- | --- | --- |"
  echo "| ms | ${first:-n/a} | $(pick 0.5) | $(pick 0.9) | $(echo "$rest" | tail -1) | $n_rest |"
  echo
  echo "| State | App (MB) | App and WebKit helpers (MB) | Processor, app and helpers (% of one core) |"
  echo "| --- | --- | --- | --- |"
  echo "| Hyper alone, settled (CPU over 30 s) | ${idle_own:-n/a} | ${idle_all:-n/a} | ${idle_cpu:-n/a} |"
  echo "| Panel open (20th open, 2 s after; CPU over 100 s) | ${open_own:-n/a} | ${open_all:-n/a} | ${open_cpu:-n/a} |"
  echo "| 30 s after it closed (CPU over 30 s) | ${after_own:-n/a} | ${after_all:-n/a} | ${after_cpu:-n/a} |"
  echo
  echo "## The child-window spike (7.4, risks 1 and 2)"
  echo
  echo "Exit status: $spike_exit."
  echo
  echo '```'
  cat "$work/spike/summary.txt" 2> /dev/null || tail -20 "$work/spike.out"
  echo '```'
  echo
  echo "## SwiftUI linked and never opened (7.3, risk 4)"
  echo
  echo "| Idle program | Footprint, run 1 (MB) | Run 2 (MB) |"
  echo "| --- | --- | --- |"
  echo "| AppKit only | $appkit_mb | $appkit_mb2 |"
  echo "| SwiftUI linked | $swiftui_mb | $swiftui_mb2 |"
  echo
  echo "## The owner's by-hand run, played by the gesture helper"
  echo
  echo "\`scripts/gate-391.sh --only sheet\`: exit $gate_exit, passed: $gate_ok."
  echo
  sed 's/^# /### /' "$work/gate-sheet.md" 2> /dev/null || echo "(no report)"
} > "$report"
cat "$report"
cat "$tap"
[ "$web_ok" = 1 ] && [ "$opened" -gt 0 ] && [ "$mem_ok" = 1 ] && [ "$spike_exit" = 0 ] && [ "$gate_ok" = 1 ]
