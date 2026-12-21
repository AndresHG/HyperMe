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
# "Displaced" is a box more than 1 pt from that; "blank" a complete frame with no capsule. "Lag" is
# an image whose size differs from the window server's frame when the frame reached the sampler. Runs only on a GitHub-hosted macOS runner.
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
  "$spike" "$pin" > "$work/$pin.steps" 2> "$work/$pin.err" &
  sp=$!
  id="" painted=""
  # The window, then the page's first paint (WebKit's first paint took up to 2 s in run 50878297073).
  for _ in $(seq 1 150); do
    id=$(sed -n 's/^window \([0-9][0-9]*\)$/\1/p' "$work/$pin.steps")
    painted=$(sed -n 's/^painted //p' "$work/$pin.steps")
    [ -n "$id" ] && [ -n "$painted" ] && break
    sleep 0.1
  done
  if [ -n "$id" ] && [ -n "$painted" ]; then
    # From just after the paint to past the eighth step (4 s after it).
    "$rw" pixels "$id" 4.6 "$work/$pin.tsv" > "$work/$pin.out" 2>&1 || echo "$pin: the sampler exited $?" >> "$work/detail.txt"
  else
    echo "$pin: window '${id}', painted '${painted}' after 15 s: $(head -c 200 "$work/$pin.err")" >> "$work/detail.txt"
  fi
  wait "$sp" 2> /dev/null
  [ -r "$work/$pin.tsv" ] || { echo "| $pin | - | 0 | 0 | 0 | 0.0 | 0 | 0 | 0 | 0 | 0 | 0.0 | - | - | inconclusive (no samples) |" >> "$rows"; continue; }
  [ -n "$display" ] || display=$(head -1 "$work/$pin.tsv" | grep -o 'display=.*' | sed 's/ reason=.*//; s/ stopped=.*//')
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
  echo "Rule, fixed before the run: a pin is conclusive only with at least $SPIKE_RUN consecutive complete frames within $SPIKE_AFTER_MS ms after every step, and no gap over $SPIKE_GAP_MS ms between any two lines, idle included, from the stream's first line to the end of the sample. The counts below answer R-7 only when every pin is conclusive."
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
  echo "| Pin | Mode | Lines | Complete | Displaced | Worst (pt) | Blank | Cut | Lag | Steps | Fewest consecutive complete after a step | Longest gap between lines (ms) | Display ticks a second | Display's longest gap (ms) | Sample |"
  echo "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
  cat "$rows"
  echo
  echo "Displaced or blank frames and other notes (pin, ms, detail):"
  echo
  echo '```'
  cat "$work/detail.txt"
  echo '```'
} > "$report"
cat "$report"
