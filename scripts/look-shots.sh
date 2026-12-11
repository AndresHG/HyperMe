#!/bin/sh
# Fails when an approved page image was compared by no test (spec 671 slice 4, AC-22): Playwright
# fails on a missing approved image but never on an unused one, so a deleted test, a loop entry
# taken out or a screenshot skipped would leave its image unchecked and the job green. The page
# reporter (app/ui-tests/shots-reporter.mjs) lists the images a run compared, one per line
# (`<name>-<project>.png`).
#
#   sh scripts/look-shots.sh <compared-list> <approved-folder>
# Tested by scripts/test-look-renders.sh.
set -eu

list=${1:?usage: look-shots.sh <compared-list> <approved-folder>}
approved=${2:?usage: look-shots.sh <compared-list> <approved-folder>}

[ -f "$list" ] || { echo "look-shots: no list of compared images at $list" >&2; exit 1; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

grep -v '^[[:space:]]*$' "$list" | LC_ALL=C sort -u > "$work/compared" || true
if [ ! -s "$work/compared" ]; then
  echo "look-shots: the run compared no page image" >&2
  exit 1
fi
(cd "$approved" && for f in *.png; do [ -f "$f" ] && echo "$f"; done) | LC_ALL=C sort > "$work/files"
LC_ALL=C comm -23 "$work/files" "$work/compared" > "$work/unchecked"
if [ -s "$work/unchecked" ]; then
  while IFS= read -r f; do echo "look-shots: approved image compared by no test: $f" >&2; done < "$work/unchecked"
  echo "look-shots: delete the image with its test, or bring its comparison back" >&2
  exit 1
fi
echo "look-shots: $(wc -l < "$work/files" | tr -d ' ') approved page images, each compared"
