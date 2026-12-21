#!/bin/bash
# Spec 1192, slice 0, the spike's job (never merged). First the pixel sampler's own check
# (scripts/rig-pixels.sh, pixels_verdict), then for each pin the spike's panel sampled at every
# frame across its eight `setFrame:display:` steps, and a report of numbers only. The analysis,
# and the rule that says whether a sample is conclusive, are in analyse.sh.
#
#   bash spikes/pill-setframe/run.sh <rig-windows> <capsule fixture> <spike> <work folder>
#
# Per frame the capsule's box is compared with where the pin puts it in a frame of that image's
# own size (160 x 40 pt, 4 pt margin): x 4, (w - 160) / 2 or w - 164; y 4, (h - 40) / 2 or h - 44.
# The rule and what counts as not clean are in analyse.sh. Runs only on a GitHub-hosted macOS
# runner.
set -uo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd -P)
# shellcheck source=rig/probe/guard.sh
. "$root/rig/probe/guard.sh"
rig_hosted_guard spikes/pill-setframe/run.sh
[ $# -eq 4 ] || { echo "usage: run.sh <rig-windows> <capsule> <spike> <work>" >&2; exit 2; }
rw=$1 capsule=$2 spike=$3
mkdir -p "$4"
work=$(cd "$4" && pwd -P)
tap="$work/spike.tap"
echo "# spike" > "$tap"
# shellcheck source=scripts/rig-e2e-lib.sh
. "$root/scripts/rig-e2e-lib.sh"
# shellcheck source=scripts/rig-live-lib.sh
. "$root/scripts/rig-live-lib.sh"
report="$work/report.md"
# shellcheck source=spikes/pill-setframe/analyse.sh
. "$root/spikes/pill-setframe/analyse.sh"

bash "$root/scripts/rig-pixels.sh" "$rw" "$capsule" "$work/pixels"
status=0
why=$(pixels_verdict "$work/pixels") || status=$?
rows="$work/rows.md"
: > "$rows"
: > "$work/detail.txt"
display=""

for pin in start centre end top bottom; do
  rm -f "$work/$pin.go" "$work/$pin.stop"
  "$spike" "$pin" "$work/$pin" > "$work/$pin.steps" 2> "$work/$pin.err" &
  sp=$!
  id=""
  for _ in $(seq 1 150); do
    id=$(sed -n 's/^window \([0-9][0-9]*\)$/\1/p' "$work/$pin.steps")
    [ -n "$id" ] && break
    sleep 0.1
  done
  if [ -n "$id" ]; then
    # The sampler first; the spike's go once its first line has arrived (it waits for the page's
    # paint after that, then steps from 0.5 to 4 s). 8 s leaves 3.5 s for the paint; a stream that
    # ends before the last step's window is seen makes the pin inconclusive, never a pass.
    "$rw" pixels "$id" 8 "$work/$pin.tsv" > "$work/$pin.out" 2>&1 &
    rp=$!
    for _ in $(seq 1 100); do [ -s "$work/$pin.tsv" ] && break; sleep 0.05; done
    [ -s "$work/$pin.tsv" ] || echo "$pin: no line from the sampler in 5 s; go anyway" >> "$work/detail.txt"
    touch "$work/$pin.go"
    wait "$rp" || echo "$pin: the sampler exited $?" >> "$work/detail.txt"
  else
    echo "$pin: no window after 15 s: $(head -c 200 "$work/$pin.err")" >> "$work/detail.txt"
  fi
  # Only now may the window close; the spike's own exit status goes in its steps file.
  touch "$work/$pin.stop"
  wait "$sp"
  echo "exit $?" >> "$work/$pin.steps"
  [ -r "$work/$pin.tsv" ] || { echo "| $pin | - | 0 | 0 | 0 | 0.0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | - | 0.0 | - | 0.0 | 0.0 | 0.0 | 0.0 | - | 0.0 | inconclusive (no samples) |" >> "$rows"; continue; }
  [ -n "$display" ] || display="$(head -1 "$work/$pin.tsv" | grep -o 'display=.*' | sed 's/ reason=.*//; s/ stopped=.*//'); $(grep -h '^# vsync ' "$work/$pin.tsv" | sed 's/^# //')"
  spike_pin "$pin" "$work/$pin.tsv" "$work/$pin.steps" >> "$rows" 2>> "$work/detail.txt"
done
overall=$(spike_overall < "$rows")

{
  echo "# Pill setFrame spike (spec 1192, slice 0)"
  echo
  echo "Runner: $(sw_vers -productVersion) ($(sw_vers -buildVersion)), $(sysctl -n machdep.cpu.brand_string 2> /dev/null), image ${ImageOS:-?} ${ImageVersion:-?}."
  echo "Display (the sampler's mode line): ${display:-not read}."
  echo
  echo "**Spike: $overall.**"
  echo
  echo "Rule, fixed before the run (spikes/pill-setframe/analyse.sh, where it is written in full). B is the time setFrame:display: blocked the main thread, from \`step\` to \`stepped\`; P the display's period; a step's window runs from the step to $SPIKE_WINDOW_MS ms after \`stepped\`. A pin is conclusive only when: the display ticks $SPIKE_HZ_MIN to $SPIKE_HZ_MAX times a second, with no tick gap over $SPIKE_TICK_GAP_MS ms inside any window; after each of exactly $SPIKE_STEPS steps, grow and shrink in turn, the first complete frame comes at or before the second display tick after \`stepped\` (plus 0.5 ms for rounding) and no gap between complete frames exceeds 1.25 P to the end of the window (idle lines never count); the stream is ScreenCaptureKit's and never stopped; the spike exited 0; and before the first step every frame's capsule on screen is on the pinned point, measured once from the window frame. The counts (from the first step on) answer R-7 only when every pin is conclusive. A frame is not clean when displaced, misplaced (off the pinned point on screen; lag frames too), blank or cut, and a step is not clean when its B is over P."
  echo
  echo "A frame composed and dropped within B, or at the first tick after it, cannot be seen."
  echo
  echo "## The sampler on its fixture (live::pixel_sampler)"
  echo
  echo "Verdict: $([ "$status" = 0 ] && echo green || echo "red ($status)")."
  echo
  echo '```'
  echo "$why"
  echo '```'
  echo
  echo "## One setFrame:display: per step, eight steps a pin"
  echo
  echo "| Pin | Mode | Lines | Complete | Displaced | Worst (pt) | Blank | Cut | Misplaced | Blocked (B > P) | Lag | Not clean before step 1 | Steps | B of each step (ms) | Largest B (ms) | Tick of the first frame after stepped, each step | Slowest first complete after stepped (ms) | Longest gap between complete frames in a window (ms) | Longest gap outside the windows (ms, not judged) | Limit 1.25 P (ms) | Display ticks a second | Longest tick gap in a window (ms) | Sample |"
  echo "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
  cat "$rows"
  echo
  echo "Frames and steps that are not clean, and other notes (pin, ms, detail):"
  echo
  echo '```'
  cat "$work/detail.txt"
  echo '```'
} > "$report"
cat "$report"
