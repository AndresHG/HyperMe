#!/bin/bash
# Spec 1192, slice 0, the spike's job (never merged). First the pixel sampler's own check
# (scripts/rig-pixels.sh, pixels_verdict), then for each pin the spike's panel sampled at every
# frame across its four `setFrame:display:` steps, and a report of numbers only.
#
#   bash spikes/pill-setframe/run.sh <rig-windows> <capsule fixture> <spike> <work folder>
#
# Per frame the capsule's box is compared with where the pin puts it in a frame of that image's
# own size (160 x 40 pt, 4 pt margin): x 4, (w - 160) / 2 or w - 164; y 4, (h - 40) / 2 or h - 44.
# "Displaced" is a box more than 1 pt from that. "Lag" is an image whose size differs from the
# window server's frame at that moment. Runs only on a GitHub-hosted macOS runner.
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

bash "$root/scripts/rig-pixels.sh" "$rw" "$capsule" "$work/pixels"
status=0
why=$(pixels_verdict "$work/pixels") || status=$?
{
  echo "# Pill setFrame spike (spec 1192, slice 0)"
  echo
  echo "Runner: $(sw_vers -productVersion) ($(sw_vers -buildVersion)), $(sysctl -n machdep.cpu.brand_string 2> /dev/null), image ${ImageOS:-?} ${ImageVersion:-?}."
  echo "Display: $(system_profiler SPDisplaysDataType 2> /dev/null | grep -E 'Resolution|Refresh' | sed 's/^ *//' | tr '\n' ' ')"
  echo
  echo "## The sampler on its fixture (live::pixel_sampler)"
  echo
  echo "Verdict: $([ "$status" = 0 ] && echo green || echo "red ($status)")."
  echo
  echo '```'
  echo "$why"
  echo '```'
  echo
  echo "## One setFrame:display: per step"
  echo
  echo "| Pin | Mode | Frames | Complete | Displaced | Worst (pt) | Cut | Lag | Steps | Complete frames within 50 ms after a step |"
  echo "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
} > "$report"

for pin in start centre end top bottom; do
  "$spike" "$pin" > "$work/$pin.steps" 2> "$work/$pin.err" &
  sp=$!
  id=""
  for _ in $(seq 1 50); do
    id=$(sed -n 's/^window \([0-9][0-9]*\)$/\1/p' "$work/$pin.steps")
    [ -n "$id" ] && break
    sleep 0.1
  done
  if [ -n "$id" ]; then
    # From about 0.6 s to 4.8 s: the four steps fall at 1, 2, 3 and 4 s.
    "$rw" pixels "$id" 4.2 "$work/$pin.tsv" > "$work/$pin.out" 2>&1 || echo "# $pin: the sampler exited $?" >> "$report"
  else
    echo "# $pin: no window in 5 s: $(head -c 200 "$work/$pin.err")" >> "$report"
  fi
  wait "$sp" 2> /dev/null
  [ -r "$work/$pin.tsv" ] || continue
  awk -F'\t' -v pin="$pin" -v steps="$work/$pin.steps" '
    function abs(v) { return v < 0 ? -v : v }
    BEGIN {
      while ((getline l < steps) > 0) if (l ~ /^step /) { split(l, a, " "); stepns[++ns] = a[2] }
    }
    /^# pixels / {
      m = $0; sub(/.* mode=/, "", m); sub(/ .*/, "", m)
      s = $0; sub(/.* start_ns=/, "", s); sub(/ .*/, "", s); start = s + 0
      next
    }
    /^#/ { next }
    { frames++ }
    $2 != "complete" || NF < 18 { next }
    {
      complete++
      t = $1; ww = $5; wh = $6; cw = $7; ch = $8; bx = $10; by = $11; bw = $12; bh = $13; cut = $18
      if (abs(ww - cw) > 0.5 || abs(wh - ch) > 0.5) lag++
      if (cut == 1) cuts++
      if (bx == "-") { nobox++; next }
      ex = (pin == "start") ? 4 : (pin == "end") ? cw - 164 : (cw - 160) / 2
      ey = (pin == "top") ? 4 : (pin == "bottom") ? ch - 44 : (ch - 40) / 2
      d = abs(bx - ex) > abs(by - ey) ? abs(bx - ex) : abs(by - ey)
      if (d > 1) { displaced++; printf "%s\t%.1f\tdisplaced %.1f pt: box %s,%s %sx%s in a %sx%s image (window %sx%s)\n", pin, t, d, bx, by, bw, bh, cw, ch, ww, wh > "/dev/stderr" }
      if (d > worst) worst = d
      for (i = 1; i <= ns; i++) { dt = t - (stepns[i] - start) / 1e6; if (dt >= 0 && dt <= 50) after++ }
    }
    END {
      printf "| %s | %s | %d | %d | %d | %.1f | %d | %d | %d | %d |\n", pin, m, frames, complete, displaced, worst, cuts, lag, ns, after
    }' "$work/$pin.tsv" >> "$report" 2>> "$work/displaced.txt"
done
{
  echo
  echo "Displaced frames, if any (pin, ms, detail):"
  echo
  echo '```'
  cat "$work/displaced.txt" 2> /dev/null
  echo '```'
} >> "$report"
cat "$report"
