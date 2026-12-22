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
  echo "Screen rects matched (reading: steps): $(awk -F '\t' '$1 == "screenrect" { n[$8]++ } END { for (k in n) printf "%s%s: %d", (s++ ? ", " : ""), k, n[k]; if (!s) printf "no screenrect lines" }' "$work/clip.tsv")."
  echo
  echo "Baseline, page sizes and events:"
  echo
  echo '```'
  grep -E '^(baseline|inner|resize|screenrect|# refused|# stopped)' "$work/clip.tsv"
  cat "$work/clip.out"
  echo '```'
} > "$work/report.md"
cat "$work/report.md"
exit "$code"
