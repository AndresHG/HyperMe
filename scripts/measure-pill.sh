#!/bin/sh
# The pill's first frame and HyperMe's memory, three ways, in one run (V0.1 harness):
#   1. idle: the app launched and settled, pill hidden;
#   2. after the pill: PRESSES taps of the hotkey, each timed from the key event to the pill's
#      first drawn frame;
#   3. Home with Settings open: the app relaunched with the Settings sheet open.
# Memory is the physical footprint (`footprint`, Activity Monitor's Memory) of the app and the
# WebKit helpers it started, plus any "CG image" region among them (`vmmap --summary`).
#
#   scripts/measure-pill.sh [--presses N] [--build SHA] [--out FILE] [path/to/hyperme]
#
# How the first frame is timed: with HYPERME_PERF_TAPS the app sends itself hotkey taps where
# the hotkey listener sends them, stamping each "press"; the pill page asks Rust to stamp the
# second animation frame after it shows "recording" (the frame on screen). Both stamps go to
# the HYPERME_PERF_LOG file on CLOCK_UPTIME_RAW, so first frame = drawn - press. It covers the
# state machine, the microphone start, the panel and WebKit's paint; only the OS's event-tap
# delivery is left out. Each tap is cancelled before any audio is sent.
#
# Local only, never in CI: it needs a display, the release app and the Microphone permission
# (run it from a terminal that has it, or point it at a bundled build). Numbers only. macOS only.
set -eu
# An installed HyperMe this script reaches by any path refuses to start (#820); a test copy starts.
export HYPERME_REQUIRE_TEST_COPY=1

presses=20
out=""
build=""
app="target/release/hyperme"
while [ $# -gt 0 ]; do
  case "$1" in
    --presses) presses="$2"; shift 2 ;;
    --build) build="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    *) app="$1"; shift ;;
  esac
done
[ -x "$app" ] || { echo "No app at $app: run 'cargo build --release -p hyperme-app --features custom-protocol' first." >&2; exit 1; }
if pgrep -x hyperme >/dev/null; then
  echo "HyperMe is already running; quit it first so its WebKit processes can be told apart." >&2
  exit 1
fi
if [ -z "$build" ]; then
  dir=$(dirname "$app")
  build=$(git -C "$dir" rev-parse --short HEAD 2>/dev/null || echo "unknown (pass --build)")
fi

work=$(mktemp -d)
app_pid=""
trap '[ -n "$app_pid" ] && kill "$app_pid" 2>/dev/null; rm -rf "$work"' EXIT
marks="$work/marks.tsv"
webkit() { pgrep -f 'com.apple.WebKit' | sort; }

# Starts the app with extra environment ($@ as NAME=value), waits for it to settle.
launch() {
  webkit > "$work/before"
  env HYPERME_NO_WALKTHROUGH=1 HYPERME_PERF_LOG="$marks" "$@" \
    "$app" >/dev/null 2>&1 &
  app_pid=$!
  sleep 15
}
quit() { kill "$app_pid" 2>/dev/null; wait "$app_pid" 2>/dev/null || true; app_pid=""; sleep 2; }

kib() { # footprint in KiB for one pid
  footprint -p "$1" 2>/dev/null | awk '/Footprint:/ {
    v=$0; sub(/.*Footprint: /, "", v); split(v, a, " ");
    n=a[1]; u=a[2]; if (u=="MB") n*=1024; else if (u=="GB") n*=1048576; else if (u=="B") n/=1024;
    printf "%d", n; exit }'
}
mb() { echo "scale=1; $1 / 1024" | bc; }
# Footprint of the app, its children and the WebKit helpers new since launch, in MB. `|| true`:
# under set -e a pgrep with no match would end the group before the helpers are listed.
memory() {
  total=0
  for pid in $( { echo "$app_pid"; pgrep -P "$app_pid" || true; webkit | comm -13 "$work/before" -; } | sort -u); do
    k=$(kib "$pid"); total=$((total + ${k:-0}))
  done
  mb "$total"
}
# The "CG image" regions (resident size) of the app and its helpers, as "process size", or
# "none". The app showed one of about 8 MB in a manual check; this says where and when.
cg_image() {
  found=""
  for pid in $( { echo "$app_pid"; pgrep -P "$app_pid" || true; webkit | comm -13 "$work/before" -; } | sort -u); do
    size=$(vmmap --summary "$pid" 2>/dev/null | awk '$1=="CG" && $2=="image" {print $4; exit}')
    [ -n "$size" ] && found="$found$(ps -o comm= -p "$pid" | sed 's#.*/##') $size, "
  done
  [ -n "$found" ] && printf '%s' "${found%, }" || echo none
}

echo "1/3 idle…" >&2
launch
idle=$(memory); idle_cg=$(cg_image)
quit

echo "2/3 $presses hotkey taps…" >&2
launch HYPERME_PERF_TAPS="$presses"
# The taps start 10 s after launch (inside launch's wait) and take 1.6 s each.
sleep $(( presses * 2 ))
pill=$(memory); pill_cg=$(cg_image)
quit

echo "3/3 Home with Settings open…" >&2
launch HYPERME_OPEN_SETTINGS=general
home=$(memory); home_cg=$(cg_image)
quit

# Each press with the first "drawn recording" after it, in ms; a press with none is missed.
frames=$(sort -t "$(printf '\t')" -k2,2n "$marks" | awk -F '\t' '
  $1=="press" { if (open) missed++; press=$2; open=1; next }
  $1=="drawn recording" && open { printf "%.1f\n", ($2-press)/1e6; open=0 }
  END { if (open) missed++; print "missed " (missed+0) > "/dev/stderr" }' 2>"$work/missed" | sort -n)
missed=$(sed 's/missed //' "$work/missed")
count=$(printf '%s\n' "$frames" | grep -c . || true)
[ "$count" -gt 0 ] || { echo "No pill frame was recorded: check the permissions above." >&2; exit 1; }
pct() { printf '%s\n' "$frames" | awk -v p="$1" -v n="$count" '{a[NR]=$1} END {i=int((n-1)*p+0.5)+1; print a[i]}'; }

report="# Pill first frame and memory, $(date +%Y-%m-%d)

- Machine: $(sysctl -n hw.model), $(sysctl -n machdep.cpu.brand_string), macOS $(sw_vers -productVersion)
- Build: $build, release
- Tool: \`scripts/measure-pill.sh\` ($presses hotkey taps in the app; \`footprint\`, \`vmmap --summary\`)

| Hotkey press to first pill frame | ms |
| --- | --- |
| Median | $(pct 0.5) |
| 90th percentile | $(pct 0.9) |
| Slowest | $(printf '%s\n' "$frames" | tail -1) |
| Taps timed / missed | $count / $missed |

| Memory (app and its WebKit helpers) | Footprint | CG image regions |
| --- | --- | --- |
| Idle, pill hidden | $idle MB | $idle_cg |
| After the pill showed | $pill MB | $pill_cg |
| Home with Settings open | $home MB | $home_cg |

Budgets: idle under 100 MB, Home open up to 130 MB.
"
printf '%s' "$report"
[ -n "$out" ] && printf '%s' "$report" > "$out"
exit 0
