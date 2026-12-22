#!/bin/sh
# Spec 1192, slice 0b (b): runs the clip harness (rig/clip/Clip.swift, built by the workflow) and
# writes its verdict (rig/clip/verdict.sh) and numbers to <work>/report.md, for
# docs/results/<date>-pill-clip-slice-0b.md. Numbers only.
#
#   sh rig/clip/run.sh <clip binary> <work folder>
#
# Refuses to run anywhere but a GitHub-hosted macOS runner (rig/probe/guard.sh); so does the
# harness, on its own. Exit: the verdict's (0 clean, 1 fail, 2 inconclusive).
set -u

root=$(cd "$(dirname "$0")/../.." && pwd -P)
# shellcheck source=rig/probe/guard.sh
. "$root/rig/probe/guard.sh"
rig_hosted_guard rig/clip/run.sh
[ $# -eq 2 ] || { echo "usage: run.sh <clip binary> <work folder>" >&2; exit 2; }
# shellcheck source=rig/clip/verdict.sh
. "$root/rig/clip/verdict.sh"
mkdir -p "$2"
work=$(cd "$2" && pwd -P)

"$1" "$work/clip.tsv" > "$work/clip.out" 2>&1
echo "harness exit $?" >> "$work/clip.out"
verdict=$(clip_verdict "$work/clip.tsv")
code=$?

{
  echo "## (b) The native layer lands with the window"
  echo
  echo "Runner: macOS $(sw_vers -productVersion) ($(sw_vers -buildVersion)), image ${ImageOS:-?} ${ImageVersion:-?}."
  echo "Harness: $(sed -n 's/^# clip //p' "$work/clip.tsv" | head -1)."
  echo
  echo '```'
  echo "$verdict"
  echo '```'
  echo
  echo "| Case | Step | Block (ms) | First frame after (ms) | Shown | Transparent | Not the pattern | Misaligned | Worst (pt) |"
  echo "| --- | --- | --- | --- | --- | --- | --- | --- | --- |"
  awk -F '\t' '$1 == "step" { printf "| %s | %s | %s | %s | %s | %s | %s | %s | %s |\n", $2, $3, $4, $5, $6, $7, $8, $9, $10 }' "$work/clip.tsv"
  echo
  # Which reading of each frame's screenRect was the window it shows (Clip.swift's `placed`), for
  # the results file's "Screen rects matched" line.
  # A run whose matched readings mix kinds is flagged: the window was found in one coordinate
  # system at one step and another at the next, so at least one match is a coincidence.
  echo "Screen rects matched (reading: steps): $(awk -F '\t' '$1 == "screenrect" { n[$8]++; if ($8 != "none") kinds[$8] = 1 } END { for (k in n) printf "%s%s: %d", (s++ ? ", " : ""), k, n[k]; if (!s) printf "no screenrect lines"; for (k in kinds) m++; if (m > 1) printf "; MIXED: the matched readings are of %d kinds", m }' "$work/clip.tsv")."
  echo
  # Frames shown during a block (after its start, at or before its end): evidence for the gates,
  # not judged (verdict.sh prints an `evidence:` line for a strip or misalignment in one).
  echo "Frames during the block: $(awk -F '\t' '$1 == "during" { n++; if ($6 + $7 > 0) strip++; if ($8 > 0) mis++ } END { printf "%d, %d with a strip, %d misaligned", n, strip, mis }' "$work/clip.tsv")."
  echo
  # Idle frames (the stream's "nothing changed") after a block's start, split by the block's end
  # on its step line: an idle frame after the end while `during` holds the only complete image is
  # the case the review flagged (the step's frame then was never delivered as complete).
  echo "Idle frames: $(awk -F '\t' 'NR == FNR { if ($1 == "step") end[$2, $3] = $4; next } $1 == "idle" { n++; if (($2, $3) in end && $4 + 0 > end[$2, $3] + 0) after++; else if (($2, $3) in end) during++; else nostep++ } END { printf "%d in all, %d after the end of a block, %d during a block, %d with no step line", n, after, during, nostep }' "$work/clip.tsv" "$work/clip.tsv")."
  echo
  echo "Baseline, page sizes and events:"
  echo
  echo '```'
  grep -E '^(baseline|inner|resize|screenrect|during|idle|# refused|# stopped)' "$work/clip.tsv"
  cat "$work/clip.out"
  echo '```'
} > "$work/report.md"
cat "$work/report.md"
exit "$code"
