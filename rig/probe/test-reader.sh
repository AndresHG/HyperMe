#!/bin/bash
# Spec 1049, slice 1 (section 9): the accessibility reader (rig/probe/Reader.swift) against its
# own fixture window, whose tree is known, on a GitHub-hosted Mac runner. Run by e2e.yml before
# the end to end run, so it is also the proof that the e2e job may use accessibility: its first
# case is `reader trust` from the job's shell. The costly failure: an end to end check of the
# native panel that reads nothing, or reads the wrong state, and is taken for the panel's fault.
#
#   bash rig/probe/test-reader.sh <reader> <out folder>
#
# Opens one window (the fixture) and stops it by its pid; posts nothing. Refuses to run anywhere
# but a GitHub-hosted macOS runner (rig/probe/guard.sh); so does the reader.
set -uo pipefail

here=$(cd "$(dirname "$0")" && pwd -P)
# shellcheck source=rig/probe/guard.sh
. "$here/guard.sh"
rig_hosted_guard rig/probe/test-reader.sh

if [ $# -ne 2 ]; then
  echo "usage: bash rig/probe/test-reader.sh <reader> <out folder>" >&2
  exit 2
fi
reader=$1
mkdir -p "$2"
out=$(cd "$2" && pwd -P)
failures=0
fixture_pid=""
trap '[ -n "$fixture_pid" ] && kill "$fixture_pid" 2> /dev/null' EXIT
ok() { echo "ok $1"; }
not_ok() {
  echo "not ok $1"
  [ -z "${2:-}" ] || echo "#   $2"
  failures=$((failures + 1))
}

# 1. The job's shell may use accessibility (the image grants bash; docs/results/2026-12-09-rig-probe.md).
"$reader" trust > "$out/trust.json" 2>&1
if jq -e '.ax_trusted == true' "$out/trust.json" > /dev/null 2>&1; then
  ok "the e2e job may use accessibility (AXIsProcessTrusted from the job's shell)"
else
  not_ok "the e2e job may use accessibility (AXIsProcessTrusted from the job's shell)" "$(cat "$out/trust.json")"
fi

# 2. The fixture's tree, as the reader prints it.
"$reader" fixture "$out/fixture.log" > "$out/fixture.out" 2>&1 &
fixture_pid=$!
for _ in $(seq 1 40); do grep -q '^ready ' "$out/fixture.log" 2> /dev/null && break; sleep 0.25; done
pid=$(sed -n 's/^ready pid=\([0-9]*\)$/\1/p' "$out/fixture.log" 2> /dev/null)
lines="$out/tree.jsonl"
if [ -z "$pid" ]; then
  not_ok "the fixture window opened" "no ready line in 10 s: $(cat "$out/fixture.out")"
  : > "$lines"
else
  "$reader" tree "$pid" --window "Reader fixture" > "$lines" 2> "$out/tree.err"
fi

# has <case> <jq filter over all lines as one array>
has() {
  if jq -se -e "$2" "$lines" > /dev/null 2>&1; then ok "$1"; else not_ok "$1" "$(head -c 600 "$lines")"; fi
}
has "the window comes first, at depth 0, with its title" '.[0].depth == 0 and .[0].role == "AXWindow" and .[0].title == "Reader fixture"'
has "the three tabs, in order, by id and title" '[.[] | select((.id // "") | startswith("tab:")) | [.id, .title]] == [["tab:todo", "To do"], ["tab:chat", "Chat"], ["tab:dictations", "Dictations"]]'
has "the tab that is on reads 1, the others 0" '[.[] | select((.id // "") | startswith("tab:")) | .value] == [1, 0, 0]'
has "each row with its label and whether it is selected" '[.[] | select((.id // "") | startswith("row:")) | [.id, .label, .selected]] == [["row:task:1", "Call the bank", true], ["row:task:2", "Water the plants", false]]'
has "the field's text" '[.[] | select(.id == "ask") | .value] == ["rig"]'
has "each element has a frame of four numbers" 'all(.[]; (.frame | type) == "array" and (.frame | length) == 4)'

# 3. A window that is not there is an error line and exit 1, never an empty pass.
if [ -n "$pid" ]; then
  "$reader" tree "$pid" --window "Quick panel" > "$out/none.jsonl" 2>&1
  status=$?
  if [ "$status" = 1 ] && jq -e '.error == "no window titled Quick panel" and (.windows | index("Reader fixture"))' "$out/none.jsonl" > /dev/null 2>&1; then
    ok "a window not there is an error with the windows there, exit 1"
  else
    not_ok "a window not there is an error with the windows there, exit 1" "exit $status: $(cat "$out/none.jsonl")"
  fi
fi

echo "# exit $failures"
[ "$failures" = 0 ]
