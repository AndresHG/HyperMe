#!/bin/sh
# Tests rig/clip/verdict.sh, the verdict of spec 1192 slice 0b (b), offline on the stored samples
# in rig/clip/samples (the harness itself runs only on a hosted Mac). The costly mistakes: a run
# called clean when the capture saw an unpainted strip, a misaligned frame or a resize, or when a
# frame came too late to say (the spec's thresholds, "Slice 0b", (b)); and a real strip hidden
# because its frame was late.
#
#   sh rig/clip/test-verdict.sh
set -eu

here=$(cd "$(dirname "$0")" && pwd -P)
# shellcheck source=rig/clip/verdict.sh
. "$here/verdict.sh"
failures=0

# expect <sample> <want: clean|fail|inconclusive> <words the report must hold, or "">
expect() {
  out=$(clip_verdict "$here/samples/$1" 2>&1) && code=0 || code=$?
  got=$(printf '%s\n' "$out" | sed -n 's/^overall \([a-z]*\).*/\1/p')
  case "$got:$code" in clean:0 | fail:1 | inconclusive:2) ok=1 ;; *) ok=0 ;; esac
  if [ "$got" = "$2" ] && [ "$ok" = 1 ] && { [ -z "$3" ] || printf '%s\n' "$out" | grep -qF "$3"; }; then
    echo "ok $1: $2"
  else
    echo "not ok $1 (wanted $2${3:+ with \"$3\"}, got $got, exit $code)"
    printf '%s\n' "$out" | sed 's/^/#   /'
    failures=$((failures + 1))
  fi
}

expect clean.tsv clean "case drag clean"
expect strip.tsv fail "case switch fail: step 3 unpainted strip"
expect unreadable.tsv fail "case clamp fail: step 1 unpainted strip"
expect misaligned.tsv fail "case end fail: step 2 misaligned"
expect late.tsv inconclusive "case centre inconclusive: step 2 frame 34.0 ms after the block"
expect late-strip.tsv fail "case centre fail: step 2 unpainted strip"
expect no-frame.tsv inconclusive "case drag inconclusive: step 4 no frame"
expect other-size.tsv inconclusive "case centre inconclusive: step 3 shows another size"
expect old-frame-clean.tsv inconclusive "case centre inconclusive: step 3 shows the old frame"
expect resize.tsv fail "case drag fail: resize"
expect resize-before.tsv clean ""
expect inner-change.tsv fail "case switch fail: innerWidth or innerHeight changed"
expect no-end.tsv inconclusive "the harness did not finish"
expect strip-no-end.tsv fail "case switch fail: step 3 unpainted strip"
expect missing-case.tsv inconclusive "case drag inconclusive: 0 of 4 steps"
expect bad-baseline.tsv inconclusive "the baseline frame does not read the pattern"
expect refused.tsv inconclusive "refused"
# Review of PR 1220: a tick out of range, unreadable page sizes, a guessed offset, a frame shown
# before its block, and the edges of the counts.
expect tick-1000.tsv inconclusive "display tick 1000.00 ms is out of range"
expect no-inner-before.tsv inconclusive "no page size before the first case"
expect no-inner.tsv inconclusive "no page size before the first case"
expect inner-case-unread.tsv inconclusive "case switch inconclusive: page size not read"
expect other-misaligned.tsv inconclusive "case centre inconclusive: step 3 shows another size"
expect other-strip.tsv fail "case centre fail: step 3 unpainted strip"
expect frame-before.tsv inconclusive "case end inconclusive: step 1 frame -5.0 ms after the block"
expect misaligned-one.tsv fail "case end fail: step 2 misaligned (1 points"
expect no-header.tsv inconclusive "no display tick in the header"
expect no-baseline.tsv inconclusive "no baseline frame"
# Re-review of PR 1220 (the reviewer's samples, copied unchanged): a first page size that came
# late, malformed lines, a step twice, a frame before its block that also looks misaligned, and a
# frame of the right size whose place on screen could not be told.
expect late-inner0.tsv inconclusive "the page size before the first case came late"
expect late-inner0b.tsv inconclusive "the page size before the first case came late"
expect trunc.tsv inconclusive "case end inconclusive: a malformed step line"
expect nan.tsv inconclusive "case end inconclusive: a malformed step line"
expect dup.tsv inconclusive "case end inconclusive: step 1 twice"
expect base-trunc.tsv inconclusive "the baseline frame does not read the pattern"
expect before-mis.tsv inconclusive "case end inconclusive: step 1 frame -5.0 ms after the block"
expect unplaced.tsv inconclusive "case drag inconclusive: step 1 shows a frame whose place was not read"
# Third review of PR 1220: the display rate that the tick came from, a stream that stopped, inner
# lines of the wrong shape, a frame shown during its block, and the screenrect evidence lines.
expect fps0.tsv inconclusive "display rate 0 a second is under 24"
expect no-fps.tsv inconclusive "no display rate in the header"
expect stopped.tsv inconclusive "the stream stopped"
expect innerx.tsv inconclusive "case clamp inconclusive: page size not read"
expect innerx-before.tsv inconclusive "no page size before the first case"
# A frame shown during a block is evidence for the gates, never judged: the spec's fixed rule reads
# the first frame after each block.
expect during-strip.tsv clean "evidence: strip seen during the block in case centre step 2"
expect tick-mismatch.tsv inconclusive "display tick 20.00 ms is not 1000 / 60"
expect screenrect-lines.tsv clean "case drag clean"
# Fifth review of PR 1220: the first frame after a block that the harness could not read, a strip
# of a few points, misalignment during a block, and screen rects matched in two coordinate systems.
expect unread.tsv inconclusive "case drag inconclusive: step 2 first frame after the block not read"
expect small-strip.tsv fail "case clamp fail: step 3 unpainted strip (3 transparent"
expect during-mis.tsv clean "evidence: misaligned frame seen during the block in case end step 3"
expect mixed-readings.tsv inconclusive "the screen rect readings mix kinds"
# Idle frames (the stream's "nothing changed") are evidence only: a clean run with idle lines,
# during and after a block, stays clean.
expect idle-lines.tsv clean "overall clean"
# A malformed screenrect line (7 fields) in a clean run with tl-pt readings holds no reading:
# the run stays clean, never "mix kinds".
expect screenrect-short.tsv clean "overall clean"
if clip_verdict "$here/samples/none.tsv" > /dev/null 2>&1; then
  echo "not ok a missing file is not clean"; failures=$((failures + 1))
else
  echo "ok a missing file is not clean"
fi

[ "$failures" = 0 ] || { echo "$failures failed"; exit 1; }
echo "all passed"
