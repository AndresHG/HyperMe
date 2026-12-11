#!/bin/sh
# Holds what the native bubble's render tests compared (spec 671 slice 4, AC-24; design 5.3).
# XCTest reports methods, not renders, and a count would not do: some of Hyper's cases compare
# with another case's file. So each render prints one line, `look-render: <render> <reference> <difference>`,
# and this reads the test log and fails when:
#   - HYPER_RECORD is set (a comparison run with recording on compares nothing);
#   - no render was compared;
#   - a render name appears twice;
#   - the renders differ from `renders.txt`, the list kept beside the references (deleting or
#     adding a case then needs an edit to that list, which the pull request shows);
#   - a render was compared with a file that is not in the folder;
#   - a reference file in the folder was compared by no render.
#
#   sh scripts/look-renders.sh <swift-test-log> <references-folder>
# Tested by scripts/test-look-renders.sh.
set -eu

log=${1:?usage: look-renders.sh <swift-test-log> <references-folder>}
refs=${2:?usage: look-renders.sh <swift-test-log> <references-folder>}

if [ -n "${HYPER_RECORD:-}" ]; then
  echo "look-renders: HYPER_RECORD is set: a run that records compares nothing; record in the approve images workflow" >&2
  exit 1
fi
[ -f "$refs/renders.txt" ] || { echo "look-renders: no renders.txt in $refs" >&2; exit 1; }

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
problems=0
problem() {
  echo "look-renders: $1" >&2
  problems=$((problems + 1))
}

sed -n 's/^look-render: \([^ ]*\) \([^ ]*\)\( [^ ]*\)\{0,1\}$/\1 \2/p' "$log" > "$work/pairs"
if [ ! -s "$work/pairs" ]; then
  echo "look-renders: no render was compared in $log" >&2
  exit 1
fi

cut -d' ' -f1 "$work/pairs" | LC_ALL=C sort > "$work/ran"
LC_ALL=C uniq -d "$work/ran" > "$work/twice"
while IFS= read -r name; do problem "render printed more than once: $name"; done < "$work/twice"

grep -v '^[[:space:]]*$' "$refs/renders.txt" | LC_ALL=C sort -u > "$work/listed"
LC_ALL=C uniq "$work/ran" > "$work/ran-once"
LC_ALL=C comm -23 "$work/listed" "$work/ran-once" > "$work/missing"
LC_ALL=C comm -13 "$work/listed" "$work/ran-once" > "$work/extra"
while IFS= read -r name; do problem "listed in renders.txt but not rendered: $name"; done < "$work/missing"
while IFS= read -r name; do problem "rendered but not in renders.txt: $name"; done < "$work/extra"

cut -d' ' -f2 "$work/pairs" | LC_ALL=C sort -u > "$work/compared"
while IFS= read -r file; do
  [ -f "$refs/$file" ] || problem "compared with a file that is not in the folder: $file"
done < "$work/compared"
(cd "$refs" && for f in *.png; do [ -f "$f" ] && echo "$f"; done) | LC_ALL=C sort > "$work/files"
LC_ALL=C comm -23 "$work/files" "$work/compared" > "$work/unchecked"
while IFS= read -r file; do problem "reference compared by no render: $file"; done < "$work/unchecked"

if [ "$problems" -ne 0 ]; then
  echo "look-renders: $problems problem(s)" >&2
  exit 1
fi
echo "look-renders: $(wc -l < "$work/ran-once" | tr -d ' ') renders, as listed; $(wc -l < "$work/files" | tr -d ' ') reference files, each compared"
