#!/bin/bash
# The spike's analysis (analyse.sh), offline, on made-up sampler files: the conclusive rule and
# its verdict apart from the counts. Starts nothing.
#   bash spikes/pill-setframe/test-analyse.sh
set -u
here=$(cd "$(dirname "$0")" && pwd -P)
# shellcheck source=spikes/pill-setframe/analyse.sh
. "$here/analyse.sh"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
failures=0
check() { # <case> <want regex> <row>
  if grep -qE "$2" <<< "$3"; then echo "ok $1"; else echo "not ok $1: $3"; failures=$((failures + 1)); fi
}

# make <spoil>: the end pin, 2 s at 60 Hz with every frame complete (the marker), steps at 500,
# 1000 and 1500 ms (grow, shrink, grow; 200 <-> 320 wide), the capsule where the pin puts it.
#   good      as above
#   gap       no line from 1200 to 1240 ms
#   tail      no line after 1900 ms
#   sparse    idle frames but for one complete frame after each step
#   displaced the frame after the 1000 ms step shows the old layout's box in the new image
#   blank     the frame after the 500 ms step has no capsule
#   fallback  the mode is screencapture
make() {
  awk -v spoil="$1" -v d="$scratch" 'BEGIN {
    f = d "/end.tsv"; s = d "/end.steps"
    printf "# pixels window=5 mode=%s alpha=32 sides=lrtb start_ns=1000000000 display=1920x1080 scale=1.00 fps=60 refresh=60.0\n", (spoil == "fallback" ? "screencapture" : "sck") > f
    for (k = 1; k <= 3; k++) printf "step %d %s 0 0 0 0\n", 1000000000 + k * 500000000, k % 2 ? "grow" : "shrink" > s
    w = 200
    for (i = 0; i <= 120; i++) {
      t = i * 16.7
      if (spoil == "gap" && t > 1200 && t < 1240) continue
      if (spoil == "tail" && t > 1900) continue
      if (t > 500) w = 320
      if (t > 1000) w = 200
      if (t > 1500) w = 320
      bx = w - 164
      status = "complete"
      if (spoil == "sparse" && !(t > 500 && t < 517) && !(t > 1000 && t < 1017) && !(t > 1500 && t < 1517)) status = "idle"
      if (spoil == "displaced" && t > 1000 && t < 1017) bx = 156
      box = sprintf("%.1f\t10.0\t160.0\t40.0", bx)
      if (spoil == "blank" && t > 500 && t < 517) box = "-\t-\t-\t-"
      if (status == "idle") printf "%.1f\tidle\t0\t0\t%d\t60\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\n", t, w > f
      else printf "%.1f\tcomplete\t0\t0\t%d\t60\t%d\t60\t1.00\t%s\t0\t0\t0\t0\t0\t0\t0\t%d\t60\n", t, w, w, box, w > f
    }
    print "# vsync ticks=120 seconds=2.00 per_second=59.9 longest_gap_ms=17.1" > f
    print "# cost frames=121 complete=121 seconds=2.0 cpu_ms=40" > f
  }'
  spike_pin end "$scratch/end.tsv" "$scratch/end.steps" 2> "$scratch/detail.txt"
}
check "every frame seen after every step, no gap: conclusive and clean" '\| 0 \| 0\.0 \| 0 \| 0 \| 0 \| 3 \| 3 \| 16\.7 \| 59\.9 \| 17\.1 \| conclusive \|$' "$(make good)"
check "a 67 ms gap between lines: inconclusive" 'inconclusive \(a gap of 66\.8 ms between lines, over 20\)' "$(make gap)"
check "a stream quiet before the end: inconclusive" 'inconclusive \(a gap of 112\.9 ms' "$(make tail)"
check "one complete frame after each step: inconclusive, whatever it saw" 'inconclusive \(a step with 1 consecutive complete frames in 50 ms, under 3\)' "$(make sparse)"
row=$(make displaced)
check "a displaced frame is counted, apart from the verdict" '^\| end \| sck \| 121 \| 121 \| 1 \| 120\.0 \| 0 .* conclusive \|$' "$row"
check "a displaced frame is named with its time" 'displaced 120\.0 pt' "$(cat "$scratch/detail.txt")"
check "a blank frame is counted" '^\| end \| sck \| 121 \| 121 \| 0 \| 0\.0 \| 1 \|' "$(make blank)"
check "the fallback is never conclusive" 'inconclusive \(mode screencapture\)' "$(make fallback)"
good=$(make good)
dirty=$(make displaced)
check "five conclusive clean pins: conclusive, clean" '^conclusive: clean' "$(printf '%s\n' "$good" "$good" "$good" "$good" "$good" | spike_overall)"
check "one displaced pin: conclusive, not clean" '^conclusive: not clean' "$(printf '%s\n' "$good" "$good" "$dirty" "$good" "$good" | spike_overall)"
check "one inconclusive pin: inconclusive" '^inconclusive: 4 of 5' "$(printf '%s\n' "$good" "$good" "$(make sparse)" "$good" "$good" | spike_overall)"
check "a missing pin: inconclusive" '^inconclusive' "$(printf '%s\n' "$good" "$good" "$good" "$good" | spike_overall)"
echo "# $failures failed"
[ "$failures" -eq 0 ]
