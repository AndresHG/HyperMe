#!/bin/sh
# Tests scripts/look-shots.sh, the step of the `pages-look` job that fails when an approved page
# image was compared by no test (spec 671 slice 4, AC-22), and scripts/look-renders.sh, the step of
# the `bubble-references` job (AC-24)
# that holds what the bubble's render tests compared: every reference file compared by at least
# one render, the list of renders equal to the list kept beside the references, and no comparison
# run with recording on. The costly mistake is a green job after a case was deleted or a reference
# went unchecked, so most cases here must fail.
#
#   sh scripts/test-look-renders.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
check="$root/scripts/look-renders.sh"
failures=0
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

fail() {
  echo "FAIL: $1" >&2
  failures=$((failures + 1))
}

# A references folder with two files and a list of three renders: two compare with their own
# file, the third with another case's file (as Hyper's `sameAs` cases do).
setup() {
  rm -rf "$work/refs" "$work/log"
  mkdir -p "$work/refs"
  : > "$work/refs/hyper-rest-72-light.png"
  : > "$work/refs/hyper-working-72-light.png"
  printf '%s\n' hyper-rest-72-light.png hyper-working-72-light.png hyper-reduce-working-72-light.png \
    > "$work/refs/renders.txt"
  {
    echo "Test Case '-[HyperMeBubbleTests.HyperRenderTests testEachStateMatchesItsReference]' started."
    echo "look-render: hyper-rest-72-light.png hyper-rest-72-light.png 0.0"
    echo "look-render: hyper-working-72-light.png hyper-working-72-light.png 0.0"
    echo "look-render: hyper-reduce-working-72-light.png hyper-working-72-light.png 2.5e-05"
    echo "Test Case '-[HyperMeBubbleTests.HyperRenderTests testEachStateMatchesItsReference]' passed (1.2 seconds)."
  } > "$work/log"
}

# expect <0|1> <name>: runs the check on the folder and log as they are now.
expect() {
  want=$1 name=$2
  if env -u HYPER_RECORD sh "$check" "$work/log" "$work/refs" > "$work/out" 2>&1; then got=0; else got=1; fi
  [ "$got" = "$want" ] || { fail "$name: expected exit $want, got $got"; sed 's/^/  /' "$work/out" >&2; }
}

# AC-24: the renders as listed, every reference compared, one through another case's file.
setup
expect 0 "every render listed and every reference compared"

# AC-24: a reference file that no render compared (its case deleted, the file left behind).
setup
: > "$work/refs/hyper-done-72-light.png"
expect 1 "a reference file compared by no render"
grep -q "hyper-done-72-light.png" "$work/out" || fail "the unchecked reference is not named"

# AC-24: a render in the list that did not run (a case deleted, the list not edited).
setup
grep -v reduce "$work/log" > "$work/log.new" && mv "$work/log.new" "$work/log"
expect 1 "a listed render that did not run"
grep -q "hyper-reduce-working-72-light.png" "$work/out" || fail "the missing render is not named"

# AC-24: a render that ran but is not in the list (a case added, the list not edited).
setup
echo "look-render: hyper-done-72-light.png hyper-rest-72-light.png" >> "$work/log"
expect 1 "a render not in the list"

# AC-24: the same render twice (two cases with one name, one hiding the other).
setup
echo "look-render: hyper-rest-72-light.png hyper-rest-72-light.png" >> "$work/log"
expect 1 "a render printed twice"

# AC-24: a render compared with a file that is not in the folder.
setup
sed 's/^look-render: hyper-reduce-working-72-light.png .*/look-render: hyper-reduce-working-72-light.png hyper-gone-72-light.png/' \
  "$work/log" > "$work/log.new" && mv "$work/log.new" "$work/log"
expect 1 "a render compared with a missing file"

# AC-24: a log with no render at all (the tests did not run, or ran in recording mode).
setup
grep -v look-render "$work/log" > "$work/log.new" && mv "$work/log.new" "$work/log"
expect 1 "no render compared"

# AC-24: a missing list.
setup
rm "$work/refs/renders.txt"
expect 1 "no list beside the references"

# AC-24: the comparison run with recording on fails at once, whatever the log says.
setup
if HYPER_RECORD=1 sh "$check" "$work/log" "$work/refs" > "$work/out" 2>&1; then
  fail "recording on: expected exit 1, got 0"
fi
grep -q HYPER_RECORD "$work/out" || fail "recording on: the message does not name HYPER_RECORD"

# AC-22: every approved page image compared. The page reporter lists the images a run compared
# (`<name>-<project>.png`, one per line); an approved file no test compared fails the step.
shots="$root/scripts/look-shots.sh"
pages_setup() {
  rm -rf "$work/approved" "$work/shots"
  mkdir -p "$work/approved"
  : > "$work/approved/home-light.png"
  : > "$work/approved/home-dark.png"
  printf '%s\n' home-light.png home-dark.png home-light.png > "$work/shots"
}
pages_expect() {
  want=$1 name=$2
  if sh "$shots" "$work/shots" "$work/approved" > "$work/out" 2>&1; then got=0; else got=1; fi
  [ "$got" = "$want" ] || { fail "$name: expected exit $want, got $got"; sed 's/^/  /' "$work/out" >&2; }
}
pages_setup
pages_expect 0 "every approved page image compared (one twice)"
pages_setup
: > "$work/approved/gone-light.png"
pages_expect 1 "an approved page image no test compared"
grep -q "gone-light.png" "$work/out" || fail "the uncompared page image is not named"
pages_setup
: > "$work/shots"
pages_expect 1 "a run that compared no page image"
pages_setup
rm "$work/shots"
pages_expect 1 "no list of compared page images"

# AC-24: the wiring. The comparison job runs this check on the render tests' log, and never
# records; the approve job records and never runs this check as a comparison.
look="$root/.github/workflows/pages-look.yml"
approve="$root/.github/workflows/approve-images.yml"
grep -q 'sh scripts/look-renders.sh' "$look" || fail "pages-look.yml does not run scripts/look-renders.sh"
grep -q 'sh scripts/look-shots.sh' "$look" || fail "pages-look.yml does not run scripts/look-shots.sh"
grep -Eq 'HYPER_RECORD[:=]' "$look" && fail "pages-look.yml sets HYPER_RECORD"
grep -q 'HYPER_RECORD: "1"' "$approve" || fail "approve-images.yml does not record the bubble's references"

# AC-22: the page comparison itself. ssim-cie94 at 0 pixels, set once in the config, never
# loosened by a test or put in an update mode, and the Look job runs the plain test script.
# Without this, `maxDiffPixels: 100000` or `updateSnapshots: 'all'` keeps every check green.
ui="$root/app/ui-tests"
config="$ui/playwright.config.mjs"
[ "$(grep -c "toHaveScreenshot: { comparator: 'ssim-cie94', maxDiffPixels: 0," "$config")" = 1 ] ||
  fail "playwright.config.mjs does not compare with ssim-cie94 at 0 pixels"
for f in "$config" "$ui"/*.spec.mjs "$ui"/*.test.mjs; do
  [ -f "$f" ] || continue
  grep -nE 'updateSnapshots|ignoreSnapshots|maxDiffPixelRatio|threshold' "$f" |
    grep -v '^[0-9]*: *//' && fail "$(basename "$f") loosens or skips the page comparison"
  [ "$f" = "$config" ] && continue
  grep -nE 'maxDiffPixels|comparator' "$f" && fail "$(basename "$f") sets its own image comparison"
done
grep -q '"test": "playwright test",' "$ui/package.json" || fail "app/ui-tests' test script is not plain playwright test"
grep -Eq -- '--update-snapshots|--ignore-snapshots|(^|[[:space:]])-u([[:space:]]|$)' "$look" &&
  fail "pages-look.yml updates or skips the page images"

if [ "$failures" -ne 0 ]; then
  echo "$failures failure(s)" >&2
  exit 1
fi
echo "test-look-renders: all passed"
