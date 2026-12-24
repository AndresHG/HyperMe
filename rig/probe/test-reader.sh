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
. "$here/guard.sh" || exit 2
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
# Spec 1049 AC-10a, Q-8: a row built as the panel's rows are reads selected from another process
# (CI run 50734727779 read it so; the panel's rows read not selected in the e2e only because the
# rig's keys go around the key holder, so nothing is drawn selected there).
has "a row built as the panel's rows are reads selected" '[.[] | select(.id == "probe:panel-row") | [.role, .selected]] == [["AXGroup", true]]'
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

# 4. Spec 1049 slice 3: the menu the app shows now (the panel's ⋯), read and chosen from. With no
# menu open it is an error and exit 1; once the fixture pops one up, its items are read in order,
# and --choose presses one, which the fixture hears as a click on it.
if [ -n "$pid" ]; then
  "$reader" menu "$pid" > "$out/no-menu.jsonl" 2>&1
  status=$?
  if [ "$status" = 1 ] && jq -e '.error == "no menu is open"' "$out/no-menu.jsonl" > /dev/null 2>&1; then
    ok "no menu open is an error, exit 1"
  else
    not_ok "no menu open is an error, exit 1" "exit $status: $(cat "$out/no-menu.jsonl")"
  fi
  touch "$out/fixture.log.menu"
  for _ in $(seq 1 20); do "$reader" menu "$pid" > "$out/menu.jsonl" 2> /dev/null && break; sleep 0.25; done
  if jq -se -e '.[0].role == "AXMenu" and ([.[] | select(.role == "AXMenuItem") | .title] == ["Alpha", "Beta"])' "$out/menu.jsonl" > /dev/null 2>&1; then
    ok "an open menu and its items, in order"
  else
    not_ok "an open menu and its items, in order" "$(head -c 600 "$out/menu.jsonl")"
  fi
  "$reader" menu "$pid" --choose Beta > "$out/chose.json" 2>&1
  for _ in $(seq 1 20); do grep -qx 'chose Beta' "$out/fixture.log" 2> /dev/null && break; sleep 0.25; done
  if jq -e '.chose == "Beta"' "$out/chose.json" > /dev/null 2>&1 && grep -qx 'chose Beta' "$out/fixture.log"; then
    ok "--choose presses the item, as a click on it does"
  else
    not_ok "--choose presses the item, as a click on it does" "$(cat "$out/chose.json"); log: $(tr '\n' ' ' < "$out/fixture.log")"
  fi
fi

# 5. Issue 1261: the app's menu-bar icon and its menu. Closed, the icon alone is read, with a frame
# to click; open, on screen with a size (the fixture attaches the menu only while it shows, as Tauri's tray does), its items
# with whether each can be chosen, and --choose presses one, which closes it: choosing again is an error, though macOS may still list
# the closed menu's items (run 51188668284). An app with no icon is an error.
if [ -n "$pid" ]; then
  "$reader" tray "$pid" > "$out/tray-closed.jsonl" 2>&1
  if jq -se -e '.[0].role == "AXMenuBarItem" and (.[0].frame | length) == 4 and .[0].frame[2] > 0 and all(.[]; .role != "AXMenuItem")' "$out/tray-closed.jsonl" > /dev/null 2>&1; then
    ok "a closed menu-bar menu reads as its icon alone, with a frame"
  else
    not_ok "a closed menu-bar menu reads as its icon alone, with a frame" "$(head -c 600 "$out/tray-closed.jsonl")"
  fi
  touch "$out/fixture.log.tray"
  for _ in $(seq 1 20); do
    "$reader" tray "$pid" > "$out/tray.jsonl" 2>&1
    jq -se -e 'any(.[]; .role == "AXMenu" and (.frame[2] // 0) > 0)' "$out/tray.jsonl" > /dev/null 2>&1 && break
    sleep 0.25
  done
  if jq -se -e 'any(.[]; .role == "AXMenu" and .frame[2] > 0) and [.[] | select(.role == "AXMenuItem") | [.title, .enabled]] == [["Can", true], ["Cannot", false]]' "$out/tray.jsonl" > /dev/null 2>&1; then
    ok "an open menu-bar menu's items, each with whether it can be chosen"
  else
    not_ok "an open menu-bar menu's items, each with whether it can be chosen" "$(head -c 600 "$out/tray.jsonl")"
  fi
  "$reader" tray "$pid" --choose Can > "$out/tray-chose.json" 2>&1
  for _ in $(seq 1 20); do grep -qx 'chose Can' "$out/fixture.log" 2> /dev/null && break; sleep 0.25; done
  if jq -e '.chose == "Can"' "$out/tray-chose.json" > /dev/null 2>&1 && grep -qx 'chose Can' "$out/fixture.log"; then
    ok "--choose presses the menu-bar menu's item, as a click on it does"
  else
    not_ok "--choose presses the menu-bar menu's item, as a click on it does" "$(cat "$out/tray-chose.json"); log: $(tr '\n' ' ' < "$out/fixture.log")"
  fi
  # The menu fades out: wait for it to have no size, then choose.
  closed=no
  for _ in $(seq 1 20); do
    "$reader" tray "$pid" > "$out/tray-after.jsonl" 2>&1
    if jq -se -e '.[0].role == "AXMenuBarItem" and all(.[]; .role != "AXMenu" or .frame[2] == 0)' "$out/tray-after.jsonl" > /dev/null 2>&1; then
      closed=yes
      break
    fi
    sleep 0.25
  done
  "$reader" tray "$pid" --choose Can > "$out/tray-again.json" 2>&1
  status=$?
  if [ "$closed" = yes ] && [ "$status" = 1 ] \
    && jq -e '.error == "the menu-bar menu is not open"' "$out/tray-again.json" > /dev/null 2>&1; then
    ok "a menu closed again is not open: no size, and --choose is an error"
  else
    not_ok "a menu closed again is not open: no size, and --choose is an error" "exit $status: $(cat "$out/tray-again.json") $(head -c 400 "$out/tray-after.jsonl")"
  fi
fi
"$reader" tray $$ > "$out/no-tray.jsonl" 2>&1
status=$?
if [ "$status" = 1 ] && jq -e '.error == "the app has no menu-bar icon"' "$out/no-tray.jsonl" > /dev/null 2>&1; then
  ok "an app with no menu-bar icon is an error, exit 1"
else
  not_ok "an app with no menu-bar icon is an error, exit 1" "exit $status: $(cat "$out/no-tray.jsonl")"
fi

echo "# exit $failures"
[ "$failures" = 0 ]
