#!/bin/bash
# The spike's analysis (analyse.sh), offline, on made-up sampler files: the conclusive rule, the
# counts apart from it, every hole the reviews of 1eface2 and 511dcda built, and run 1's own
# files (still inconclusive). Starts nothing.
#   bash spikes/pill-setframe/test-analyse.sh [run 1's artifact folder]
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

# make <spoil> [B ms] [phase ms]: the end pin, eight steps at 500, 1000, ... 4000 ms (grow,
# shrink, ...; the window 200 <-> 320 wide, its right edge still at 612, so the pinned point is
# 448,364), each `stepped` B ms after it (0.5 by default) with no frame in that time (the main
# thread, and the marker, blocked), a 60 Hz display with a tick and a complete frame every period
# from the phase (3 ms by default) to 4600 ms, an idle line 4 ms after each, the screen rect on
# the window frame, the capsule where the pin puts it, and the spike exited 0.
#   good       as above
#   late3      after each step only idle lines for 28 ms, then complete frames at +30, +37, +44
#   hz599      a 59.9 Hz display
#   jitter     the frames 3 ms early and late in turn (gaps of 10.7 and 22.7 ms)
#   steps3     three steps
#   order      every step a grow
#   nostepped  no stepped lines
#   hz120      a 120 Hz display, the first frame after each step dropped
#   drop2      the second frame after step 2's stepped dropped (a 33 ms gap)
#   commitM    the resize commit misses every tick under M ms after stepped (no frame there)
#   tickout    one 35 ms gap between ticks at 250 ms, outside every window
#   tickin     one 35 ms gap between ticks 20 ms into step 3's window
#   lagright   the first frame after the 1000 ms shrink is the old 320 image where it was on screen
#   lagwrong   the same image drawn at the new window's x (120 pt off on screen)
#   lagnorect  the same image without a screen rect
#   midway     the first frame after the 500 ms grow: the new origin with the old size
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
#   noticks    no # vsync_ms line
make() {
  awk -v spoil="$1" -v B="${2:-0.5}" -v PH="${3:-3}" -v d="$scratch" 'BEGIN {
    f = d "/end.tsv"; s = d "/end.steps"
    nsteps = (spoil == "steps3") ? 3 : 8
    printf "# pixels window=5 mode=%s alpha=32 sides=lrtb start_ns=1000000000 display=1920x1080 scale=1.00 fps=60 refresh=60.0 interval=1/240%s\n", \
      (spoil == "fallback" ? "screencapture" : "sck"), (spoil == "stopped" ? " stopped=\"the stream stopped\"" : "") > f
    for (k = 1; k <= nsteps; k++) {
      st[k] = k * 500
      printf "step %d %s 0 0 0 0\n", 1000000000 + k * 500000000, (spoil == "order" || k % 2) ? "grow" : "shrink" > s
      if (spoil != "nostepped") printf "stepped %d\n", 1000000000 + k * 500000000 + B * 1e6 > s
    }
    print "exit " (spoil == "exit1" ? 1 : 0) > s
    hz = (spoil == "hz599") ? 59.9 : (spoil == "hz120") ? 119.9 : 60
    period = 1000 / hz
    end = (spoil == "early") ? 4050 : (spoil == "tail") ? 4150 : 4600
    n = 0; ticks = ""
    for (i = 0; PH + i * period <= 4600; i++) {
      t = PH + i * period
      if (!((spoil == "tickout" && t > 240 && t < 270) || (spoil == "tickin" && t > 1520 && t < 1550))) ticks = ticks sprintf(" %.1f", t)
      if (t > end) continue
      if (spoil == "jitter") t += (i % 2) ? 3 : -3
      k = 0; for (j = 1; j <= nsteps; j++) if (t > st[j]) k = j
      dt = k ? t - st[k] : 1e9
      if (k && dt <= B) continue
      if (spoil == "hz120" && k && dt < period) continue
      if (spoil ~ /^commit/ && k && dt > B && dt - B < substr(spoil, 7) + 0) continue
      if (spoil == "drop2" && k == 2 && dt > B + period && dt < B + 2 * period) continue
      status = (spoil == "late3" && k && dt < 28) ? "idle" : "complete"
      if (spoil == "late3" && k && dt >= 28 && dt < 46) continue
      frame(t, status, k)
      if (spoil == "late3" && k && dt < 28 && t + period - st[k] >= 28) { frame(st[k] + 30, "complete", k); frame(st[k] + 37, "complete", k); frame(st[k] + 44, "complete", k) }
      frame(t + 4, "idle", k)
    }
    if (spoil != "novsync") printf "# vsync ticks=%d seconds=4.60 per_second=%.1f longest_gap_ms=%.1f\n", 4.6 * hz, hz, period + 0.4 > f
    if (spoil != "noticks") print "# vsync_ms" ticks > f
    printf "# cost frames=%d complete=%d seconds=%.3f cpu_ms=40\n", n, n, end / 1000 > f
  }
  function frame(t, status, k,    w, wx, cw, sx, sy, bx, box, rect, first) {
    n++
    w = (k && k % 2) ? 320 : 200
    if (spoil == "order" && k) w = 320
    wx = 612 - w; cw = w; sx = wx; sy = 354
    bx = cw - 164
    first = k && t - st[k] < B + period
    if (k == 2 && first && (spoil == "lagright" || spoil == "lagwrong" || spoil == "lagnorect")) {
      cw = 320; bx = 156; sx = (spoil == "lagright") ? 292 : 412
    }
    if (k == 1 && first && spoil == "midway") { cw = 200; bx = 36 }
    if (spoil == "disagree") sy = 454
    if (spoil == "displaced" && k == 2 && first) bx = 156
    box = sprintf("%.1f\t10.0\t160.0\t40.0", bx)
    if ((spoil == "blank" && k == 1 && first) || (spoil == "before" && t > 95 && t < 105)) box = "-\t-\t-\t-"
    rect = (spoil == "lagnorect" && k == 2 && first) ? "-\t-\t-\t-" : sprintf("%.1f\t%.1f\t%d\t60", sx, sy, cw)
    if (status == "idle") printf "%.1f\tidle\t%.1f\t354.0\t%d\t60\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t%s\n", t, wx, w, rect > f
    else printf "%.1f\tcomplete\t%.1f\t354.0\t%d\t60\t%d\t60\t1.00\t%s\t0\t0\t0\t0\t0\t%s\n", t, wx, w, cw, box, rect > f
  }'
  spike_pin end "$scratch/end.tsv" "$scratch/end.steps" 2> "$scratch/detail.txt"
}
row() { make "$@"; }
# The counts: displaced, worst, blank, cut, misplaced, blocked.
clean='\| 0 \| 0\.0 \| 0 \| 0 \| 0 \| 0 \|'
counts() { printf '\\| %s \\| [0-9.]+ \\| %s \\| %s \\| %s \\| %s \\|' "$1" "$2" "$3" "$4" "$5"; }
conclusive='\| conclusive \|$'

r=$(row good)
check "every frame after every step, a 60 Hz display: conclusive and clean, B and the limits named" "^\| end \| sck \| [0-9]+ \| [0-9]+ $clean 0 \| 0 \| 8 \| 0\.5,0\.5,0\.5,0\.5,0\.5,0\.5,0\.5,0\.5 \| 0\.5 \| 1,1,1,1,1,1,1,1 \| 2\.5 \| 16\.7 \| 16\.7 \| 20\.8 \| 60\.0 \| 16\.7 $conclusive" "$r"
for b in 2 5 10; do
  check "the main thread blocked $b ms a step, every frame after it seen: conclusive and clean" "$clean .*$conclusive" "$(row good "$b")"
done
p=$(awk 'BEGIN { printf "%.3f", 1000 / 60 }')
check "blocked one period less 0.5 ms (16.2 ms): conclusive and clean" "$clean .*\| 16\.2 \| .*$conclusive" "$(row good "$(awk -v p="$p" 'BEGIN { print p - 0.5 }')")"
check "blocked one period and 0.5 ms (17.2 ms): conclusive, every step blocked, not clean" "$(counts 0 0 0 0 8) .*\| 17\.2 \| .*$conclusive" "$(row good "$(awk -v p="$p" 'BEGIN { print p + 0.5 }')")"
check "the blocked step is named with B and P" 'blocked: step 1 blocked 17\.2 ms > P 16\.7' "$(cat "$scratch/detail.txt")"
check "blocked 20 ms: not clean (blocked), still conclusive" "$(counts 0 0 0 0 8) .*$conclusive" "$(row good 20)"
check "blocked 5 ms and a frame dropped after it: inconclusive, the stream's" 'inconclusive \(stream: step 2, a gap between complete frames of 33\.3 ms' "$(row drop2 5)"
for m in 2 5 8 12; do
  check "the resize misses the ticks under $m ms after stepped: conclusive and clean, each first frame on tick 1 or 2" "$clean .*\| 8 \| [0-9.,]+ \| [0-9.]+ \| [12](,[12]){7} \| .*$conclusive" "$(row "commit$m")"
done
check "a margin of 5 ms (the first tick 2.5 ms after stepped): every first frame on the second tick" '\| 2,2,2,2,2,2,2,2 \|' "$(row commit5)"
check "the first frame after the second tick (a 20 ms margin): inconclusive" 'inconclusive \(stream: step 1, its first complete frame at 35\.8 ms after setFrame returned \(B 0\.5\), after the second tick \(19\.2\)\)' "$(row commit20)"
check "late 3: idle lines then complete frames 30 ms after a step: inconclusive" 'inconclusive \(.*stream: step 1, its first complete frame at 29\.5 ms after setFrame returned \(B 0\.5\), after the second tick \(19\.2\)\)' "$(row late3)"
check "a 59.9 Hz display, every frame seen: conclusive" '\| 20\.9 \| 59\.9 \| [0-9.]+ \| conclusive \|$' "$(row hz599)"
check "jitter: a 22.7 ms gap between complete frames: inconclusive" 'inconclusive \(stream: step 1, (its first complete frame|a gap between complete frames of 22\.7 ms)' "$(row jitter)"
check "three steps: inconclusive" 'inconclusive \(3 steps, not 8\)' "$(row steps3)"
check "steps not grow and shrink in turn: inconclusive" 'inconclusive \(steps not grow and shrink in turn \(2:grow 4:grow 6:grow 8:grow\)\)' "$(row order)"
check "no stepped lines: inconclusive" 'inconclusive \(8 of 8 steps without a stepped line\)' "$(row nostepped)"
check "a 120 Hz display with the first frame after each step dropped: inconclusive, the display's (the frame on the second tick is allowed)" 'inconclusive \(display: 119\.9 ticks a second \(needs 55 to 65\)\) \|$' "$(row hz120)"
check "one 35 ms tick gap outside every window: conclusive" "$clean .*$conclusive" "$(row tickout)"
check "one 35 ms tick gap inside a window: inconclusive, the display's" 'inconclusive \(display: step 3, a tick gap of 33\.3 ms in its window, over 20\)' "$(row tickin)"
check "no tick times: inconclusive" 'inconclusive \(display: no # vsync_ms line; stream: step 1, no second tick' "$(row noticks)"
check "a lag frame on the pinned point: clean, counted as lag" "$clean 1 \| 0 \| 8 .*$conclusive" "$(row lagright)"
check "lag at the wrong screen x: misplaced, not clean" "$(counts 0 0 0 1 0) 1 \| 0 \| 8 .*$conclusive" "$(row lagwrong)"
check "the misplaced frame is named against the pinned point" 'misplaced: 120\.0 pt on screen: capsule at 568\.0,364\.0, the pinned point is 448\.0,364\.0' "$(cat "$scratch/detail.txt")"
check "a lag frame without a screen rect: misplaced" "$(counts 0 0 0 1 0) 1 \| 0 \| 8 .*$conclusive" "$(row lagnorect)"
check "mid-transition: the new origin with the old size: misplaced, not clean" "$(counts 0 0 0 1 0) 1 \| 0 \| 8 .*$conclusive" "$(row midway)"
check "the mid-transition frame is 120 pt off the pinned point" 'misplaced: 120\.0 pt on screen: capsule at 328\.0,364\.0' "$(cat "$scratch/detail.txt")"
check "a displaced frame is counted (and is off on screen too), apart from the verdict" "$(counts 1 0 0 1 0) .*$conclusive" "$(row displaced)"
check "a displaced frame is named with its size" 'displaced: 120\.0 pt' "$(cat "$scratch/detail.txt")"
check "a blank frame is counted" "$(counts 0 1 0 0 0) .*$conclusive" "$(row blank)"
check "a blank frame before the first step is counted apart, not in the counts" "$clean 0 \| 1 \| 8 .*$conclusive" "$(row before)"
check "the frame before the first step is named so" 'before step 1: blank' "$(cat "$scratch/detail.txt")"
check "early stop: the stream ends inside the last step's window: inconclusive" 'inconclusive \(stream: step 8, no complete frame 100 ms after setFrame returned\)' "$(row early)"
check "a stream that ends after the last step's window: conclusive" "$conclusive" "$(row tail)"
check "stopped= in the mode line: inconclusive" 'inconclusive \(the stream stopped \(stopped=\)\)' "$(row stopped)"
check "the spike exited 1: inconclusive" 'inconclusive \(the spike exited 1\)' "$(row exit1)"
check "the fallback is never conclusive" 'inconclusive \(mode screencapture\)' "$(row fallback)"
check "a screen rect off the window frame before any step: inconclusive" 'inconclusive \([0-9]+ of [0-9]+ frames before the first step off the pinned point on screen' "$(row disagree)"
check "no # vsync line: inconclusive, the display's" 'inconclusive \(display: no # vsync line\)' "$(row novsync)"

good=$(row good)
dirty=$(row lagwrong)
blocked=$(row good 20)
pins() { # <row>...: the rows renamed to start, centre, end, top, bottom in turn
  local p v i=0
  for p in start centre end top bottom; do
    i=$((i + 1))
    [ "$i" -le $# ] || continue
    v=${!i}
    printf '%s\n' "${v/#| end /| $p }"
  done
}
check "five conclusive clean pins: conclusive, clean" '^conclusive: clean' "$(pins "$good" "$good" "$good" "$good" "$good" | spike_overall)"
check "one misplaced pin: conclusive, not clean, named" '^conclusive: not clean \(frames: end: 1 misplaced; steps blocked over a display period: none\)' "$(pins "$good" "$good" "$dirty" "$good" "$good" | spike_overall)"
check "one pin blocked over a period: conclusive, not clean, named" '^conclusive: not clean \(frames: none; steps blocked over a display period: top: 8\)' "$(pins "$good" "$good" "$good" "$blocked" "$good" | spike_overall)"
check "one inconclusive pin: inconclusive" '^inconclusive: 4 of 5 pins conclusive \(top inconclusive\)' "$(pins "$good" "$good" "$good" "$(row late3)" "$good" | spike_overall)"
check "a missing pin: inconclusive" '^inconclusive: 4 of 5 pins conclusive \(bottom missing\)' "$(pins "$good" "$good" "$good" "$good" | spike_overall)"
check "the same pin five times: inconclusive" '^inconclusive: 0 of 5 pins conclusive \(start reported 5 times, centre missing' "$(for _ in 1 2 3 4 5; do printf '%s\n' "${good/#| end /| start }"; done | spike_overall)"

# Run 50878297073's own files, when given: every pin still inconclusive.
if [ $# -ge 1 ]; then
  for pin in start centre end top bottom; do
    check "run 1, $pin: inconclusive" 'inconclusive \(' "$(spike_pin "$pin" "$1/$pin.tsv" "$1/$pin.steps" 2> /dev/null)"
  done
fi
echo "# $failures failed"
[ "$failures" -eq 0 ]
