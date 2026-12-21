#!/bin/bash
# The spike's analysis (analyse.sh), offline, on made-up sampler files: the conclusive rule, the
# counts apart from it, and every hole the review of 1eface2 built (late frames, 59.9 Hz, three
# steps, 120 Hz with a dropped frame, lag at the wrong screen x, an early stop, duplicate pins).
# Starts nothing.
#   bash spikes/pill-setframe/test-analyse.sh
set -u
here=$(cd "$(dirname "$0")" && pwd -P)
# shellcheck source=spikes/pill-setframe/analyse.sh
. "$here/analyse.sh"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
failures=0
check() { # <case> <want regex> <text>
  if grep -qE -- "$2" <<< "$3"; then echo "ok $1"; else echo "not ok $1: $3"; failures=$((failures + 1)); fi
}

# make <spoil>: the end pin, eight steps at 500, 1000, ... 4000 ms (grow, shrink, ...; the window
# 200 <-> 320 wide, its right edge still at 612), a 60 Hz display, every frame complete (the
# marker) from 3 ms to 4600 ms, the screen rect on the window frame, the capsule where the pin
# puts it, and the spike exited 0.
#   good       as above
#   late3      after each step only idle lines for 28 ms, then complete frames at +30, +37, +44
#   hz599      a 59.9 Hz display, a frame every 16.69 ms
#   jitter     the 60 Hz frames 3 ms early and late in turn (gaps of 10.7 and 22.7 ms)
#   steps3     three steps
#   order      every step a grow
#   hz120      a 120 Hz display, the first frame after each step dropped
#   drop       the first frame after the second step (3 ms after it) dropped: the next is 19.7 ms
#              after the step, within 1.25 periods, but 33.3 ms after the last frame before it
#   lagright   the first frame after the 1000 ms shrink is the old 320 image where it was on screen
#   lagwrong   the same image drawn at the new window's x (120 pt off on screen)
#   lagnorect  the same image without a screen rect
#   displaced  the first frame after the 1000 ms step has the old layout's box in the new image
#   blank      the first frame after the 500 ms step has no capsule
#   before     a blank frame at 100 ms, before the first step
#   early      the stream ends at 4050 ms, inside the last step's window
#   tail       the stream ends at 4150 ms, after the last step's window
#   stopped    the mode line has stopped=
#   exit1      the spike exited 1
#   fallback   the mode is screencapture
#   disagree   the screen rect 100 pt below the window frame throughout (other coordinates)
#   novsync    no # vsync line
make() {
  awk -v spoil="$1" -v d="$scratch" 'BEGIN {
    f = d "/end.tsv"; s = d "/end.steps"
    nsteps = (spoil == "steps3") ? 3 : 8
    printf "# pixels window=5 mode=%s alpha=32 sides=lrtb start_ns=1000000000 display=1920x1080 scale=1.00 fps=60 refresh=60.0 interval=1/240%s\n", \
      (spoil == "fallback" ? "screencapture" : "sck"), (spoil == "stopped" ? " stopped=\"the stream stopped\"" : "") > f
    for (k = 1; k <= nsteps; k++) {
      st[k] = k * 500
      printf "step %d %s 0 0 0 0\n", 1000000000 + k * 500000000, (spoil == "order" || k % 2) ? "grow" : "shrink" > s
    }
    print "exit " (spoil == "exit1" ? 1 : 0) > s
    hz = (spoil == "hz599") ? 59.9 : (spoil == "hz120") ? 119.9 : 60
    period = 1000 / hz
    end = (spoil == "early") ? 4050 : (spoil == "tail") ? 4150 : 4600
    n = 0
    for (i = 0; 3 + i * period <= end; i++) {
      t = 3 + i * period
      if (spoil == "jitter") t += (i % 2) ? 3 : -3
      k = 0; for (j = 1; j <= nsteps; j++) if (t > st[j]) k = j
      dt = k ? t - st[k] : 1e9
      if ((spoil == "hz120" && k && dt < period) || (spoil == "drop" && k == 2 && dt < period)) continue
      status = (spoil == "late3" && k && dt < 28) ? "idle" : "complete"
      if (spoil == "late3" && k && dt >= 28 && dt < 46) continue
      frame(t, status, k)
      if (spoil == "late3" && k && dt < 28 && t + period - st[k] >= 28) { frame(st[k] + 30, "complete", k); frame(st[k] + 37, "complete", k); frame(st[k] + 44, "complete", k) }
    }
    printf "# vsync ticks=%d seconds=4.60 per_second=%.1f longest_gap_ms=%.1f\n", 4.6 * hz, hz, period + 0.4 > (spoil == "novsync" ? "/dev/null" : f)
    printf "# cost frames=%d complete=%d seconds=%.3f cpu_ms=40\n", n, n, end / 1000 > f
  }
  function frame(t, status, k,    w, wx, cw, sx, sy, bx, box) {
    n++
    w = (k && k % 2) ? 320 : 200
    if (spoil == "order" && k) w = 320
    wx = 612 - w; cw = w; sx = wx; sy = 354
    bx = cw - 164
    if (k == 2 && t - st[2] < period && (spoil == "lagright" || spoil == "lagwrong" || spoil == "lagnorect")) {
      cw = 320; bx = 156; sx = (spoil == "lagright") ? 292 : 412
    }
    if (spoil == "disagree") sy = 454
    if (spoil == "displaced" && k == 2 && t - st[2] < period) bx = 156
    box = sprintf("%.1f\t10.0\t160.0\t40.0", bx)
    if ((spoil == "blank" && k == 1 && t - st[1] < period) || (spoil == "before" && t > 95 && t < 105)) box = "-\t-\t-\t-"
    rect = (spoil == "lagnorect" && k == 2 && t - st[2] < period) ? "-\t-\t-\t-" : sprintf("%.1f\t%.1f\t%d\t60", sx, sy, cw)
    if (status == "idle") printf "%.1f\tidle\t%.1f\t354.0\t%d\t60\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t%s\n", t, wx, w, rect > f
    else printf "%.1f\tcomplete\t%.1f\t354.0\t%d\t60\t%d\t60\t1.00\t%s\t0\t0\t0\t0\t0\t%s\n", t, wx, w, cw, box, rect > f
  }'
  spike_pin end "$scratch/end.tsv" "$scratch/end.steps" 2> "$scratch/detail.txt"
}
row() { make "$1"; }
clean='\| 0 \| 0\.0 \| 0 \| 0 \| 0 \|'

r=$(row good)
check "every frame after every step, a 60 Hz display: conclusive and clean" "^\| end \| sck \| [0-9]+ \| [0-9]+ $clean 0 \| 0 \| 8 \| 3\.0 \| 16\.7 \| 20\.8 \| 60\.0 \| 17\.1 \| conclusive \|$" "$r"
check "late 3: idle lines then complete frames 30 ms after a step: inconclusive, the stream's" 'inconclusive \(stream: step 1, its first complete frame at 30\.0 ms, over 20\.8\)' "$(row late3)"
check "a 59.9 Hz display, every frame seen: conclusive (the period is the display's own)" '\| 20\.9 \| 59\.9 \| 17\.1 \| conclusive \|$' "$(row hz599)"
check "jitter: a 22.7 ms gap between complete frames, over 1.25 periods: inconclusive" 'inconclusive \(stream: step 1, (its first complete frame at 22\.7 ms|a gap between complete frames of 22\.7 ms \([-0-9.]+ to [0-9.]+ ms after it\)), over 20\.8\)' "$(row jitter)"
check "three steps: inconclusive" 'inconclusive \(3 steps, not 8\)' "$(row steps3)"
check "steps not grow and shrink in turn: inconclusive" 'inconclusive \(steps not grow and shrink in turn \(2:grow 4:grow 6:grow 8:grow\)\)' "$(row order)"
check "a 120 Hz display with the first frame after each step dropped: inconclusive, the display's" 'inconclusive \(display: 119\.9 ticks a second, longest gap 8\.7 ms \(needs 55 to 65, gap at most 20\); stream: step 1' "$(row hz120)"
check "the first frame after a step dropped at 60 Hz (3 ms after it): inconclusive, the gap across the step" 'inconclusive \(stream: step 2, a gap between complete frames of 33\.[34] ms \(-13\.7 to 19\.7 ms after it\), over 20\.8\)' "$(row drop)"
check "a lag frame where the screen rect puts it right: clean, counted as lag" "$clean 1 \| 0 \| 8 .* conclusive \|$" "$(row lagright)"
r=$(row lagwrong)
check "lag at the wrong screen x: misplaced, not clean" '\| 0 \| 0\.0 \| 0 \| 0 \| 1 \| 1 \| 0 \| 8 .* conclusive \|$' "$r"
check "the misplaced frame is named with where it was on screen" 'misplaced: 120\.0 pt on screen: capsule at 568\.0,364\.0, the window frame puts it at 448\.0,364\.0' "$(cat "$scratch/detail.txt")"
check "a lag frame without a screen rect: misplaced" '\| 0 \| 0\.0 \| 0 \| 0 \| 1 \| 1 \| 0 \| 8 .* conclusive \|$' "$(row lagnorect)"
check "a displaced frame is counted (and is off on screen too), apart from the verdict" '\| 1 \| 120\.0 \| 0 \| 0 \| 1 \| 0 \| 0 \| 8 .* conclusive \|$' "$(row displaced)"
check "a displaced frame is named with its time" 'displaced: 120\.0 pt' "$(cat "$scratch/detail.txt")"
check "a blank frame is counted" '\| 0 \| 0\.0 \| 1 \| 0 \| 0 \| 0 \| 0 \| 8 .* conclusive \|$' "$(row blank)"
r=$(row before)
check "a blank frame before the first step is counted apart, not in the counts" "$clean 0 \| 1 \| 8 .* conclusive \|$" "$r"
check "the frame before the first step is named so" 'before step 1: blank' "$(cat "$scratch/detail.txt")"
check "early stop: the stream ends inside the last step's window: inconclusive" 'inconclusive \(stream: step 8, no complete frame 100 ms after it' "$(row early)"
check "a stream that ends after the last step's window: conclusive" '\| conclusive \|$' "$(row tail)"
check "stopped= in the mode line: inconclusive" 'inconclusive \(the stream stopped \(stopped=\)\)' "$(row stopped)"
check "the spike exited 1: inconclusive" 'inconclusive \(the spike exited 1\)' "$(row exit1)"
check "the fallback is never conclusive" 'inconclusive \(mode screencapture\)' "$(row fallback)"
check "a screen rect off the window frame before any step: inconclusive" 'inconclusive \([0-9]+ of [0-9]+ frames before the first step off the window frame on screen' "$(row disagree)"
check "no # vsync line: inconclusive, the display's" 'inconclusive \(display: no # vsync line\)' "$(row novsync)"

good=$(row good)
dirty=$(row lagwrong)
pins() { # <row> x5 in order start centre end top bottom: the rows renamed to each pin
  local p v i=0
  for p in start centre end top bottom; do
    i=$((i + 1))
    [ "$i" -le $# ] || continue
    v=${!i}
    printf '%s\n' "${v/#| end /| $p }"
  done
}
check "five conclusive clean pins: conclusive, clean" '^conclusive: clean' "$(pins "$good" "$good" "$good" "$good" "$good" | spike_overall)"
check "one misplaced pin: conclusive, not clean" '^conclusive: not clean' "$(pins "$good" "$good" "$dirty" "$good" "$good" | spike_overall)"
check "one inconclusive pin: inconclusive" '^inconclusive: 4 of 5 pins conclusive \(top inconclusive\)' "$(pins "$good" "$good" "$good" "$(row late3)" "$good" | spike_overall)"
check "a missing pin: inconclusive" '^inconclusive: 4 of 5 pins conclusive \(bottom missing\)' "$(pins "$good" "$good" "$good" "$good" | spike_overall)"
check "the same pin five times: inconclusive" '^inconclusive: 0 of 5 pins conclusive \(start reported 5 times, centre missing' "$(for _ in 1 2 3 4 5; do printf '%s\n' "${good/#| end /| start }"; done | spike_overall)"
echo "# $failures failed"
[ "$failures" -eq 0 ]
